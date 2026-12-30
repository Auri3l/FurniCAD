use super::picking::subpart_role_label;
use super::{Viewport3DState, VpChromePalette};
use crate::core::cabinet_engine::{convert_cabinet_category, create_cabinet_from_preset};
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::*;
use crate::core::types::*;
use crate::ui::app_state::{AppState, Selection, WallDisplayMode};
use eframe::egui::{self, Color32, Pos2, Vec2};

fn place_cabinet_on_wall(st: &mut AppState, wall_id: &str, cat: CabinetCategory, now: f64) {
    let Some((wall, design_snap, body_m, front_m, back_m, band_m)) = st.active_project().and_then(|p| {
        let w = p.design.walls.iter().find(|w| w.id == wall_id)?.clone();
        let (bm, fm, bkm, bnd) = p
            .design
            .cabinets
            .first()
            .map(|c| {
                (
                    c.body_material_id.clone(),
                    c.front_material_id.clone(),
                    c.back_material_id.clone(),
                    c.edge_band_id.clone(),
                )
            })
            .unwrap_or_else(|| {
                (
                    "mat_beyaz_sunta".to_string(),
                    "mat_antrasit_mdf".to_string(),
                    "mat_arkalik_8".to_string(),
                    "band_antrasit_08".to_string(),
                )
            });
        Some((w, p.design.clone(), bm, fm, bkm, bnd))
    }) else {
        return;
    };

    let new_id = gen_id("cab");
    let mut cab = create_cabinet_from_preset(&new_id, cat, 0.0, 0.0, &body_m, &front_m, &back_m, &band_m);
    let (rcx, rcz) = (design_snap.width * 0.5, design_snap.depth * 0.5);
    let info = wall_geom_info(&wall, rcx, rcz);
    let min_u = 80.0_f32;
    let max_u = (info.length - cab.width - 80.0).max(min_u);
    let mid_u = ((info.length - cab.width) * 0.5).clamp(min_u, max_u);

    let mut candidates = vec![mid_u];
    let mut step_off = 120.0_f32;
    while mid_u - step_off >= min_u || mid_u + step_off <= max_u {
        if mid_u - step_off >= min_u {
            candidates.push(mid_u - step_off);
        }
        if mid_u + step_off <= max_u {
            candidates.push(mid_u + step_off);
        }
        step_off += 120.0;
    }

    let mut chosen: Option<CabinetModule> = None;
    for u in candidates {
        let mut cand = cab.clone();
        cand.x = (info.cab_origin_x + info.cab_tx * u + info.nx * (wall.thickness * 0.5)).round();
        cand.z = (info.cab_origin_y + info.cab_ty * u + info.ny * (wall.thickness * 0.5)).round();
        cand.rotation_y = info.rotation_y_deg;
        let res = resolve_cabinet_placement(&cand, &design_snap, 180.0);
        cand.x = res.x;
        cand.y = res.y;
        cand.z = res.z;
        cand.rotation_y = res.rotation_y;
        if let Some(ang) = res.snapped_corner_angle_deg {
            cand.corner_angle_deg = ang;
        }
        if res.collided_with.is_empty() {
            chosen = Some(cand);
            break;
        }
        if chosen.is_none() {
            chosen = Some(cand);
        }
    }
    if let Some(c) = chosen {
        cab = c;
    }

    let label = match cat {
        CabinetCategory::Wall => tr("Duvara Üst Dolap Eklendi", "Wall Cabinet Added to Wall"),
        _ => tr("Duvara Alt Dolap Eklendi", "Base Cabinet Added to Wall"),
    };
    st.push_undo_named(label);
    if let Some(p) = st.active_project_mut() {
        p.design.cabinets.push(cab);
    }
    st.select_single_cabinet(new_id);
    st.save_active_project();
    st.notify(label, now);
}

fn add_window_on_wall(st: &mut AppState, wall_id: &str, now: f64) {
    let Some(wall) = st
        .active_project()
        .and_then(|p| p.design.walls.iter().find(|w| w.id == wall_id).cloned())
    else {
        return;
    };
    let len = wall_length(&wall);
    let win_w = 1200.0_f32.min((len - 200.0).max(400.0)).round();
    let offset_mm = ((len - win_w) * 0.5).max(40.0).round();
    let win_h = 1200.0_f32.min((wall.height - 1050.0).max(600.0)).round();
    let fx_id = gen_id("fx");
    let fx = WallFixture {
        id: fx_id.clone(),
        wall_id: wall.id.clone(),
        kind: WallFixtureKind::Window,
        name: tr("Pencere", "Window").to_string(),
        offset_mm,
        elevation_mm: 950.0_f32.min((wall.height - win_h - 100.0).max(400.0)),
        width_mm: win_w,
        height_mm: win_h,
        depth_mm: wall.thickness + 30.0,
        has_vertical_riser: false,
    };
    st.push_undo_named(tr("Duvara Pencere Eklendi", "Window Added to Wall"));
    if let Some(p) = st.active_project_mut() {
        p.design.fixtures.push(fx);
    }
    st.select_fixture(fx_id);
    st.save_active_project();
    st.notify(tr("Duvara pencere eklendi.", "Window added to wall."), now);
}

fn ctx_card_frame(pal: VpChromePalette, highlighted: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(
            if highlighted { 1.4_f32 } else { 1.0_f32 },
            if highlighted { pal.accent } else { pal.card_border },
        ))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
}

pub(super) fn ctx_chip_btn(ui: &mut egui::Ui, pal: VpChromePalette, label: &str, active: bool, accent: Color32) -> egui::Response {
    let (fill, stroke_col, text_col) = if active {
        if pal.dark {
            (
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 48),
                accent,
                Color32::WHITE,
            )
        } else {
            // Soft Windows tinted highlight with crisp dark-accent label
            let r = ((accent.r() as u16 + 255 * 4) / 5) as u8;
            let g = ((accent.g() as u16 + 255 * 4) / 5) as u8;
            let b = ((accent.b() as u16 + 255 * 4) / 5) as u8;
            (Color32::from_rgb(r, g, b), accent, pal.text_primary)
        }
    } else {
        (pal.chip_bg, pal.chip_border, pal.chip_text)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.0).color(text_col))
            .fill(fill)
            .stroke(egui::Stroke::new(if active { 1.2_f32 } else { 1.0_f32 }, stroke_col))
            .corner_radius(3.0)
            .min_size(Vec2::new(0.0, 22.0)),
    )
}

pub(crate) fn render_cabinet_subpart_context_menu(
    ui: &mut egui::Ui,
    st: &mut AppState,
    cab_id: &str,
    subpart: Option<Part3DRole>,
    subpart_is_left: Option<bool>,
    now: f64,
) -> bool {
    let Some(cab_snap) = st
        .active_project()
        .and_then(|p| p.design.cabinets.iter().find(|c| c.id == cab_id).cloned())
    else {
        return true;
    };

    let pal = VpChromePalette::from_dark(ui.visuals().dark_mode);
    ui.set_min_width(320.0);
    ui.set_max_width(356.0);
    let mut should_close = false;
    let mut edited_cab = false;
    let old_pos = (cab_snap.x, cab_snap.y, cab_snap.z);

    let amber = pal.accent;
    let cyan = pal.cyan;
    let emerald = pal.emerald;
    let slate_blue = pal.indigo;

    // Header: Cabinet Name + Dimensions + Close button
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(&cab_snap.name)
                .strong()
                .size(13.0)
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("×").size(12.5).color(pal.text_muted))
                        .frame(false),
                )
                .clicked()
            {
                should_close = true;
            }
            egui::Frame::new()
                .fill(pal.badge_bg)
                .stroke(egui::Stroke::new(1.0_f32, pal.card_border))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::symmetric(5, 2))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.0}×{:.0}×{:.0}",
                            cab_snap.width, cab_snap.height, cab_snap.depth
                        ))
                        .size(10.0)
                        .color(pal.text_muted),
                    );
                });
        });
    });

    // Highlighted Sub-Part Badge (when triggered from 3D raycast)
    if let Some(role) = subpart {
        let is_glass = matches!(role, Part3DRole::GlassShelf | Part3DRole::Glass);
        let badge_col = if is_glass { cyan } else { amber };
        let badge_fill = if pal.dark {
            Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 36)
        } else {
            let r = ((badge_col.r() as u16 + 255 * 4) / 5) as u8;
            let g = ((badge_col.g() as u16 + 255 * 4) / 5) as u8;
            let b = ((badge_col.b() as u16 + 255 * 4) / 5) as u8;
            Color32::from_rgb(r, g, b)
        };
        let badge_text = if pal.dark {
            if is_glass { Color32::from_rgb(186, 230, 253) } else { Color32::from_rgb(253, 230, 138) }
        } else {
            pal.text_primary
        };
        ui.add_space(2.0);
        egui::Frame::new()
            .fill(badge_fill)
            .stroke(egui::Stroke::new(1.0_f32, badge_col))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(if is_en() {
                        format!("Sub-Part: {}", subpart_role_label(role, subpart_is_left))
                    } else {
                        format!("Alt Birim: {}", subpart_role_label(role, subpart_is_left))
                    })
                    .strong()
                    .size(11.0)
                    .color(badge_text),
                );
            });
    }

    // Prominent Single Module Analysis (Isolate) Toggle Button
    let is_iso_this = st.isolate_selected_module && st.selected_cabinet_id() == Some(cab_id);
    let iso_lbl = if is_iso_this {
        tr("Tekil Modül Analizinden Çık", "Exit Single Module Analysis")
    } else {
        tr("Tekil Modül Analizi (İzole Et)", "Single Module Analysis (Isolate)")
    };
    ui.add_space(4.0);
    let iso_fill = if is_iso_this {
        cyan
    } else if pal.dark {
        Color32::from_rgba_unmultiplied(cyan.r(), cyan.g(), cyan.b(), 44)
    } else {
        Color32::from_rgb(224, 242, 254)
    };
    let iso_text_col = if is_iso_this || pal.dark {
        Color32::WHITE
    } else {
        pal.text_primary
    };
    if ui
        .add_sized(
            Vec2::new(ui.available_width(), 26.0),
            egui::Button::new(egui::RichText::new(iso_lbl).strong().size(11.5).color(iso_text_col))
                .fill(iso_fill)
                .stroke(egui::Stroke::new(1.2_f32, cyan))
                .corner_radius(4.0),
        )
        .clicked()
    {
        st.select_single_cabinet(cab_id.to_string());
        st.isolate_selected_module = !is_iso_this;
        should_close = true;
    }

    ui.add_space(5.0);

    let max_scroll_h = (ui.ctx().screen_rect().height() - 78.0).clamp(220.0, 530.0);
    egui::ScrollArea::vertical()
        .max_height(max_scroll_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;

            // 0A. BOŞ İÇ BÖLME İŞLEMLERİ (Interior Bay Quick Actions when clicking Back / Body / SideLeft / SideRight / Empty Interior)
            let show_interior_bay_card = matches!(
                subpart,
                None | Some(
                    Part3DRole::Back
                        | Part3DRole::Body
                        | Part3DRole::SideLeft
                        | Part3DRole::SideRight
                )
            );
            if show_interior_bay_card {
                ctx_card_frame(pal, true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr("Boş İç Bölme İşlemleri", "Interior Bay Actions"))
                                .strong()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} {} · {} {}",
                                    cab_snap.section_count.max(1),
                                    tr("Bölme", "Bay"),
                                    cab_snap.shelf_count,
                                    tr("Raf", "Shf")
                                ))
                                .size(10.0)
                                .color(pal.text_muted),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        if ctx_chip_btn(ui, pal, tr("+1 Raf", "+1 Shelf"), false, amber).clicked() {
                            st.push_undo_named(tr("İç Bölmeye +1 Raf", "+1 Shelf in Bay"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count + 1).clamp(0, 12);
                                }
                            }
                            edited_cab = true;
                        }
                        if ctx_chip_btn(ui, pal, tr("+1 Cam Raf", "+1 Glass Shelf"), false, cyan).clicked() {
                            st.push_undo_named(tr("İç Bölmeye +1 Cam Raf", "+1 Glass Shelf in Bay"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count + 1).clamp(0, 12);
                                    c.shelf_mode = ShelfMaterialMode::ClearGlass;
                                }
                            }
                            edited_cab = true;
                        }
                        if ctx_chip_btn(ui, pal, tr("+1 İç Çekmece", "+1 Inner Drawer"), false, emerald).clicked() {
                            st.push_undo_named(tr("İç Bölmeye +1 İç Çekmece", "+1 Inner Drawer in Bay"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.inner_drawer_count = (c.inner_drawer_count + 1).clamp(0, 6);
                                }
                            }
                            edited_cab = true;
                        }
                        let rod_lbl = if cab_snap.has_hanging_rod {
                            tr("Askı Borusu (Açık)", "Hanging Rod (On)")
                        } else {
                            tr("Askı Borusu Aç", "Enable Hanging Rod")
                        };
                        if ctx_chip_btn(ui, pal, rod_lbl, cab_snap.has_hanging_rod, slate_blue).clicked() {
                            st.push_undo_named(tr("Askı Borusu Değiştirildi", "Hanging Rod Toggled"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.has_hanging_rod = !c.has_hanging_rod;
                                }
                            }
                            edited_cab = true;
                        }
                        if ctx_chip_btn(ui, pal, tr("+1 Dikme Bölme", "+1 Vertical Divider"), false, amber).clicked() {
                            st.push_undo_named(tr("+1 Ara Dikme Bölme", "+1 Vertical Divider"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.section_count = (c.section_count.max(1) + 1).clamp(1, 6);
                                }
                            }
                            edited_cab = true;
                        }
                    });
                });
            }

            // 0. KÖŞE GEOMETRİSİ Card (for arbitrary-angle L-corner cabinets)
            if cab_snap.category.is_l_corner() {
                ctx_card_frame(pal, true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr("Köşe Açısı & Ön Form", "Corner Angle & Front Style"))
                                .strong()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.1}°", cab_snap.corner_angle_deg))
                                    .strong()
                                    .size(11.0)
                                    .color(amber),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for ang in [60.0_f32, 90.0, 120.0, 135.0, 150.0] {
                            let active = (cab_snap.corner_angle_deg - ang).abs() < 0.6;
                            if ctx_chip_btn(ui, pal, &format!("{:.0}°", ang), active, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Corner Angle: {:.0}°", ang)
                                } else {
                                    format!("Köşe Açısı: {:.0}°", ang)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.corner_angle_deg = ang;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    if ctx_chip_btn(
                        ui,
                        pal,
                        tr("Çapraz Ön Kapak", "Diagonal Front Door"),
                        cab_snap.corner_diagonal_front,
                        cyan,
                    )
                    .clicked()
                    {
                        st.push_undo_named(tr("Çapraz Ön Kapak Değiştirildi", "Diagonal Front Door Toggled"));
                        if let Some(p) = st.active_project_mut() {
                            if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                c.corner_diagonal_front = !c.corner_diagonal_front;
                            }
                        }
                        edited_cab = true;
                    }
                });
            }

            // 1. RAFLAR (Shelves) Card
            let hl_shelf = matches!(subpart, Some(Part3DRole::Shelf | Part3DRole::GlassShelf));
            ctx_card_frame(pal, hl_shelf).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Raflar", "Shelves"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ctx_chip_btn(ui, pal, "+", false, amber).clicked() {
                            st.push_undo_named(tr("Raf Eklendi", "Shelf Added"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count + 1).clamp(0, 12);
                                }
                            }
                            edited_cab = true;
                        }
                        ui.label(
                            egui::RichText::new(format!(" {} ", cab_snap.shelf_count))
                                .strong()
                                .size(12.0)
                                .color(pal.text_primary),
                        );
                        if ctx_chip_btn(ui, pal, "−", false, amber).clicked() {
                            st.push_undo_named(tr("Raf Azaltıldı", "Shelf Removed"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count - 1).clamp(0, 12);
                                }
                            }
                            edited_cab = true;
                        }
                    });
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let shelf_modes = [
                        (ShelfMaterialMode::Body, tr("Gövde", "Body"), amber),
                        (ShelfMaterialMode::Front, tr("Kapak Rengi", "Front Color"), amber),
                        (ShelfMaterialMode::ClearGlass, tr("Cam Raf", "Clear Glass"), cyan),
                        (ShelfMaterialMode::SmokedGlass, tr("Füme Cam", "Smoked Glass"), slate_blue),
                    ];
                    for (mode, lbl, col) in shelf_modes {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.shelf_mode == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Shelf Type: {}", lbl)
                            } else {
                                format!("Raf Tipi: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_mode = mode;
                                    if matches!(mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass)
                                        && c.shelf_count == 0
                                    {
                                        c.shelf_count = 1;
                                    }
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 2. KAPAKLAR (Doors) Card
            let hl_door = matches!(subpart, Some(Part3DRole::Door | Part3DRole::Glass | Part3DRole::Drawer));
            ctx_card_frame(pal, hl_door).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Kapaklar", "Doors"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for n in (0..=6).rev() {
                            if ctx_chip_btn(ui, pal, &n.to_string(), cab_snap.door_count == n, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Door Count: {}", n)
                                } else {
                                    format!("Kapak Sayısı: {}", n)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.door_count = n;
                                        c.per_door_swings.clear();
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (prof, lbl, col) in [
                        (DoorProfile::Flat, tr("Düz", "Flat"), amber),
                        (DoorProfile::Shaker, "Shaker", amber),
                        (DoorProfile::Glass, tr("Camlı", "Glass"), cyan),
                        (DoorProfile::Gola, "Gola", amber),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.door_profile == prof, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Door Profile: {}", lbl)
                            } else {
                                format!("Kapak Profili: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.door_profile = prof;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (sw, lbl) in [
                        (DoorSwing::Left, tr("Sol", "Left")),
                        (DoorSwing::Right, tr("Sağ", "Right")),
                        (DoorSwing::Double, tr("Çift", "Double")),
                        (DoorSwing::Lift, tr("Kalkar", "Lift")),
                        (DoorSwing::Sliding, tr("Sürgü", "Sliding")),
                    ] {
                        let active = if sw == DoorSwing::Sliding {
                            cab_snap.door_swing == DoorSwing::Sliding || cab_snap.door_style == DoorStyle::Sliding
                        } else {
                            cab_snap.door_swing == sw && cab_snap.door_style != DoorStyle::Sliding
                        };
                        if ctx_chip_btn(ui, pal, lbl, active, slate_blue).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Door Swing: {}", lbl)
                            } else {
                                format!("Açılış Yönü: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.door_swing = sw;
                                    c.per_door_swings.clear();
                                    if sw == DoorSwing::Sliding {
                                        c.door_style = DoorStyle::Sliding;
                                    } else if c.door_style == DoorStyle::Sliding {
                                        c.door_style = DoorStyle::Overlay;
                                    }
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 3. YAN KAPAMALAR (End Panels) Card
            let hl_side = matches!(
                subpart,
                Some(Part3DRole::EndPanel | Part3DRole::SideLeft | Part3DRole::SideRight)
            );
            ctx_card_frame(pal, hl_side).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Yan Kapamalar", "End Panels"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let both_on = cab_snap.left_end_panel != EndPanelMode::None
                            && cab_snap.right_end_panel != EndPanelMode::None;
                        if both_on {
                            if ctx_chip_btn(ui, pal, tr("Kaldır", "Remove"), false, pal.danger).clicked() {
                                st.push_undo_named(tr("Yan Kapamalar Kaldırıldı", "End Panels Removed"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.left_end_panel = EndPanelMode::None;
                                        c.right_end_panel = EndPanelMode::None;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                        if ctx_chip_btn(ui, pal, tr("Her İki Yana Kapama", "Both Sides"), both_on, emerald).clicked() {
                            st.push_undo_named(tr("Her İki Yana Kapama", "Both End Panels"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.left_end_panel = EndPanelMode::FrontMatch;
                                    c.right_end_panel = EndPanelMode::FrontMatch;
                                }
                            }
                            edited_cab = true;
                        }
                    });
                });
                ui.add_space(3.0);
                let ep_opts = [
                    (EndPanelMode::None, tr("Yok", "None"), amber),
                    (EndPanelMode::FrontMatch, tr("Kapak", "Front"), emerald),
                    (EndPanelMode::FullToFloor, tr("Yere Kadar", "To Floor"), amber),
                    (EndPanelMode::ShakerMatch, "Shaker", Color32::from_rgb(217, 119, 6)),
                    (EndPanelMode::GlassSide, tr("Cam", "Glass"), cyan),
                ];
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    ui.label(egui::RichText::new(tr("Sol:", "Left:")).size(10.5).color(pal.text_muted));
                    for &(mode, lbl, col) in &ep_opts {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.left_end_panel == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Left End Panel: {}", lbl)
                            } else {
                                format!("Sol Yan Kapama: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.left_end_panel = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    ui.label(egui::RichText::new(tr("Sağ:", "Right:")).size(10.5).color(pal.text_muted));
                    for &(mode, lbl, col) in &ep_opts {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.right_end_panel == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Right End Panel: {}", lbl)
                            } else {
                                format!("Sağ Yan Kapama: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.right_end_panel = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 4. GÖVDE (Üst Tabla & Arkalık) Card
            let hl_body = matches!(subpart, Some(Part3DRole::Body | Part3DRole::Back));
            ctx_card_frame(pal, hl_body).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(tr("Gövde (Üst Tabla & Arkalık)", "Carcass (Top Panel & Back)"))
                        .strong()
                        .size(11.5)
                        .color(pal.text_primary),
                );
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let eff_top = match cab_snap.top_panel_mode {
                        TopPanelMode::Auto => {
                            if cab_snap.category.is_base_countertop() || cab_snap.category == CabinetCategory::Vanity {
                                TopPanelMode::Stretchers
                            } else {
                                TopPanelMode::SolidTop
                            }
                        }
                        m => m,
                    };
                    for (mode, lbl) in [
                        (TopPanelMode::SolidTop, tr("Tam Üst Tabla", "Solid Top")),
                        (TopPanelMode::Stretchers, tr("Kayıtlı", "Stretchers")),
                        (TopPanelMode::Open, tr("Üstü Açık", "Open Top")),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, eff_top == mode, amber).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Top Panel: {}", lbl)
                            } else {
                                format!("Üst Tabla: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.top_panel_mode = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (bt, lbl) in [
                        (BackType::Groove, tr("Kanallı", "Grooved")),
                        (BackType::Overlay, tr("Bindirme", "Overlay")),
                        (BackType::None, tr("Arkalıksız", "No Back")),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.back_type == bt, slate_blue).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Back Panel: {}", lbl)
                            } else {
                                format!("Arkalık: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.back_type = bt;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 4B. BAZA & AYAK Card (Base/Tall/Wardrobe or when right-clicking Plinth/Leg)
            let show_base_card = !cab_snap.category.is_wall_hung()
                || cab_snap.plinth_height > 0.0
                || matches!(subpart, Some(Part3DRole::Plinth | Part3DRole::Leg));
            if show_base_card {
                let hl_base = matches!(subpart, Some(Part3DRole::Plinth | Part3DRole::Leg));
                ctx_card_frame(pal, hl_base).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Baza & Ayak", "Plinth & Legs"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (mode, lbl) in [
                            (BaseSupportMode::ContinuousPlinth, tr("Birleşik Baza", "Continuous Plinth")),
                            (BaseSupportMode::PlinthBoard, tr("Tekil Baza", "Module Plinth")),
                            (BaseSupportMode::VisibleLegs, tr("Görünür Ayak", "Visible Legs")),
                            (BaseSupportMode::None, tr("Ayaksız", "No Base")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.base_support == mode, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Base Support: {}", lbl)
                                } else {
                                    format!("Alt Destek: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.base_support = mode;
                                        if mode == BaseSupportMode::VisibleLegs && c.plinth_height <= 0.0 {
                                            c.plinth_height = 100.0;
                                        }
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    if cab_snap.base_support == BaseSupportMode::VisibleLegs {
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for (ls, lbl) in [
                                (LegStyle::ChromeRound, tr("Krom", "Chrome")),
                                (LegStyle::MatteBlackSquare, tr("Mat Siyah", "Matte Black")),
                                (LegStyle::WoodTapered, tr("Ahşap", "Wood")),
                                (LegStyle::BrushedBrass, tr("Pirinç", "Brass")),
                            ] {
                                if ctx_chip_btn(ui, pal, lbl, cab_snap.leg_style == ls, cyan).clicked() {
                                    st.push_undo_named(if is_en() {
                                        format!("Leg Style: {}", lbl)
                                    } else {
                                        format!("Ayak Tipi: {}", lbl)
                                    });
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                            c.leg_style = ls;
                                        }
                                    }
                                    edited_cab = true;
                                }
                            }
                        });
                    }
                });
            }

            // 4C. TAÇ & IŞIK BANDI Card (Upper / Tall / Wardrobe)
            let show_trim_card = cab_snap.category.is_wall_hung()
                || cab_snap.height >= 1600.0
                || cab_snap.category.domain() == CatalogDomain::Wardrobe
                || matches!(subpart, Some(Part3DRole::Crown | Part3DRole::LightRail));
            if show_trim_card {
                let hl_trim = matches!(subpart, Some(Part3DRole::Crown | Part3DRole::LightRail));
                ctx_card_frame(pal, hl_trim).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Taç & Işık Bandı", "Crown & Light Rail"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(egui::RichText::new(tr("Üst Taç:", "Crown:")).size(10.5).color(pal.text_muted));
                        for (mode, lbl) in [
                            (TrimJoinMode::None, tr("Yok", "None")),
                            (TrimJoinMode::PerModule, tr("Tekil", "Per Module")),
                            (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.crown_mode == mode, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Crown Molding: {}", lbl)
                                } else {
                                    format!("Üst Taç: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.crown_mode = mode;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(egui::RichText::new(tr("Işık Bandı:", "Light Rail:")).size(10.5).color(pal.text_muted));
                        for (mode, lbl) in [
                            (TrimJoinMode::None, tr("Yok", "None")),
                            (TrimJoinMode::PerModule, tr("Tekil", "Per Module")),
                            (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.light_rail_mode == mode, cyan).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Light Rail: {}", lbl)
                                } else {
                                    format!("Alt Işık Bandı: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.light_rail_mode = mode;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                });
            }

            // 4D. DAVLUMBAZ & ÖN AHŞAP Card (when Hood cabinet or right-clicking Hood parts)
            let is_hood_cab = cab_snap.category == CabinetCategory::Hood
                || cab_snap.appliance == ApplianceType::Hood
                || matches!(
                    subpart,
                    Some(Part3DRole::HoodFascia | Part3DRole::HoodRail | Part3DRole::HoodDuct | Part3DRole::Appliance)
                );
            if is_hood_cab {
                let hl_hood = matches!(
                    subpart,
                    Some(Part3DRole::HoodFascia | Part3DRole::HoodRail | Part3DRole::HoodDuct | Part3DRole::Appliance)
                );
                ctx_card_frame(pal, hl_hood).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Davlumbaz & Ön Ahşap", "Hood & Front Wood"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (style, lbl) in [
                            (HoodStyle::BuiltInCabinet, tr("Gömme", "Built-In")),
                            (HoodStyle::FrontWoodFascia, tr("Ön Ahşap (2 Kayıt)", "Front Wood (2 Rails)")),
                            (HoodStyle::ChimneyExposed, tr("Açık Baca", "Chimney")),
                            (HoodStyle::SlopedGlass, tr("Eğik Cam", "Sloped Glass")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.hood_config.style == style, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Hood Style: {}", lbl)
                                } else {
                                    format!("Davlumbaz Tipi: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.style = style;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    if cab_snap.hood_config.style == HoodStyle::FrontWoodFascia {
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            if ctx_chip_btn(ui, pal, tr("Yan Gövde", "Side Panels"), cab_snap.hood_config.include_side_panels, emerald).clicked() {
                                st.push_undo_named(tr("Davlumbaz Yan Gövde", "Hood Side Panels"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.include_side_panels = !c.hood_config.include_side_panels;
                                    }
                                }
                                edited_cab = true;
                            }
                            if ctx_chip_btn(ui, pal, tr("Baca Kutusu", "Chimney Box"), cab_snap.hood_config.show_chimney_box, cyan).clicked() {
                                st.push_undo_named(tr("Davlumbaz Baca Kutusu", "Hood Chimney Box"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.show_chimney_box = !c.hood_config.show_chimney_box;
                                    }
                                }
                                edited_cab = true;
                            }
                        });
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            ui.label(egui::RichText::new(tr("Klapa H:", "Fascia H:")).size(10.5).color(pal.text_muted));
                            for fh in [160.0_f32, 220.0, 320.0, 450.0] {
                                let act = (cab_snap.hood_config.fascia_height_mm - fh).abs() < 1.0;
                                if ctx_chip_btn(ui, pal, &format!("{:.0}", fh), act, slate_blue).clicked() {
                                    st.push_undo_named(if is_en() {
                                        format!("Front Wood Height: {:.0} mm", fh)
                                    } else {
                                        format!("Ön Ahşap Yükseklik: {:.0} mm", fh)
                                    });
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                            c.hood_config.fascia_height_mm = fh;
                                        }
                                    }
                                    edited_cab = true;
                                }
                            }
                        });
                    }
                });
            }

            // 5. ACTION STRIP
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if ctx_chip_btn(ui, pal, tr("Çoğalt (Kopyala)", "Duplicate"), false, cyan).clicked() {
                    st.push_undo_named(tr("Modül Çoğaltıldı", "Module Duplicated"));
                    let new_id = gen_id("cab");
                    let mut created = false;
                    let mut dup_notice = None;
                    if let Some(p) = st.active_project_mut() {
                        if let Some(orig) = p.design.cabinets.iter().find(|x| x.id == cab_id).cloned() {
                            let mut dup = orig.clone();
                            dup.id = new_id.clone();
                            dup.name = format!("{} ({})", orig.name, tr("Kopya", "Copy"));
                            let rad = orig.rotation_y.to_radians();
                            dup.x = (orig.x + orig.width * rad.cos()).round();
                            dup.z = (orig.z - orig.width * rad.sin()).round();
                            let spawn_pos = (dup.x, dup.y, dup.z);
                            let res = resolve_cabinet_placement(&dup, &p.design, 180.0);
                            dup.x = res.x;
                            dup.y = res.y;
                            dup.z = res.z;
                            dup.rotation_y = res.rotation_y;
                            if let Some(ang) = res.snapped_corner_angle_deg {
                                dup.corner_angle_deg = ang;
                            }
                            dup_notice = placement_reconcile_notice(spawn_pos, &res);
                            p.design.cabinets.push(dup);
                            created = true;
                        }
                    }
                    if created {
                        if let Some(msg) = dup_notice {
                            st.status_warning = msg;
                        }
                        st.select_single_cabinet(new_id);
                        st.save_active_project();
                        st.notify(tr("Modül çoğaltıldı.", "Module duplicated."), now);
                    }
                    should_close = true;
                }
                if ctx_chip_btn(ui, pal, tr("+90° Döndür", "Rotate +90°"), false, amber).clicked() {
                    st.push_undo_named(tr("Modül +90° Döndürüldü", "Module Rotated +90°"));
                    if let Some(p) = st.active_project_mut() {
                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                            c.rotation_y = (c.rotation_y + 90.0).rem_euclid(360.0);
                        }
                    }
                    edited_cab = true;
                }
                if ctx_chip_btn(ui, pal, tr("Sil", "Delete"), false, pal.danger).clicked() {
                    st.push_undo_named(tr("Modül Silindi", "Module Deleted"));
                    if let Some(p) = st.active_project_mut() {
                        p.design.cabinets.retain(|x| x.id != cab_id);
                    }
                    st.clear_selection();
                    st.save_active_project();
                    st.notify(tr("Modül silindi.", "Module deleted."), now);
                    should_close = true;
                }
            });

            // 6. COLLAPSIBLE INTERCHANGEABLE CONVERT LIST
            ui.add_space(2.0);
            egui::CollapsingHeader::new(
                egui::RichText::new(tr("Modül Tipini Dönüştür", "Convert Module Type"))
                    .size(11.5)
                    .color(pal.text_primary),
            )
            .id_salt(("ctx_swap", cab_id))
            .default_open(false)
            .show(ui, |ui| {
                let swaps: &[(CabinetCategory, Option<i32>, &str)] = &[
                    (CabinetCategory::Custom, None, tr("Özel Parametrik Dolap", "Custom Parametric")),
                    (CabinetCategory::Base, None, tr("Alt Dolap (Çift Kapak)", "Base Cabinet (Double)")),
                    (CabinetCategory::Drawer, Some(2), tr("2 Çekmeceli Alt", "2-Drawer Base")),
                    (CabinetCategory::Drawer, Some(3), tr("3 Çekmeceli Alt", "3-Drawer Base")),
                    (CabinetCategory::Drawer, Some(4), tr("4 Çekmeceli Alt", "4-Drawer Base")),
                    (CabinetCategory::Sink, None, tr("Evye Alt Dolabı", "Sink Base Cabinet")),
                    (CabinetCategory::Hob, None, tr("Ocak Altı Dolap", "Hob Base Cabinet")),
                    (CabinetCategory::Dishwasher, None, tr("Bulaşık Makinesi Nişi", "Dishwasher Niche")),
                    (CabinetCategory::Island, None, tr("Mutfak Adası", "Kitchen Island")),
                    (CabinetCategory::CornerLBase, None, tr("L-Köşe Alt Dolap", "L-Corner Base")),
                    (CabinetCategory::Wall, None, tr("Üst Dolap (Standart)", "Wall Cabinet (Std)")),
                    (CabinetCategory::LiftWall, None, tr("Kalkar Kapaklı Üst", "Lift-Up Wall")),
                    (CabinetCategory::Hood, None, tr("Davlumbaz Dolabı", "Hood Cabinet")),
                    (CabinetCategory::OvenTall, None, tr("Ankastre Fırın Boy", "Built-In Oven Tall")),
                    (CabinetCategory::Fridge, None, tr("Buzdolabı Kabini", "Fridge Housing")),
                    (CabinetCategory::HingedWardrobe, None, tr("Menteşeli Gardırop", "Hinged Wardrobe")),
                    (CabinetCategory::Wardrobe, None, tr("Sürgülü Raydolap", "Sliding Wardrobe")),
                    (CabinetCategory::DressingOpen, None, tr("Açık Giyinme Modülü", "Open Dressing Unit")),
                    (CabinetCategory::CornerWardrobe, None, tr("L-Köşe Gardırop", "L-Corner Wardrobe")),
                    (CabinetCategory::TopBridgeCabinet, None, tr("Yüklük Üst Dolap", "Top Bridge Cabinet")),
                    (CabinetCategory::SlopedWardrobe, None, tr("Eğimli Tavan Dolabı", "Sloped Ceiling Unit")),
                    (CabinetCategory::Bookshelf, None, tr("Kitaplık / Açık Raf", "Bookshelf / Open")),
                ];
                egui::Grid::new(("ctx_swap_grid", cab_id))
                    .num_columns(2)
                    .spacing(Vec2::new(4.0, 4.0))
                    .show(ui, |ui| {
                        for (idx, &(cat, drw, lbl)) in swaps.iter().enumerate() {
                            let is_cur = cab_snap.category == cat
                                && (drw.is_none() || Some(cab_snap.drawer_count) == drw);
                            if ctx_chip_btn(ui, pal, lbl, is_cur, amber).clicked() {
                                let msg = if is_en() {
                                    format!("Converted to: {}", lbl)
                                } else {
                                    format!("Dönüştürüldü: {}", lbl)
                                };
                                st.push_undo_named(msg.clone());
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        convert_cabinet_category(c, cat, drw);
                                    }
                                }
                                edited_cab = true;
                                st.notify(msg, now);
                                should_close = true;
                            }
                            if idx % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });

    if edited_cab {
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(res) = reconcile_cabinet_after_edit(&mut p.design, cab_id) {
                notice = placement_reconcile_notice(old_pos, &res);
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        st.save_active_project();
    }

    should_close
}


pub(super) fn render_viewport_context_menu(
    ui: &mut egui::Ui,
    vp: &mut Viewport3DState,
    pal: VpChromePalette,
    st: &mut AppState,
    now: f64,
) {
    if vp.context_menu_open {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            vp.context_menu_open = false;
        }
    }
    if vp.context_menu_open {
        let area_id = egui::Id::new("ctx_interchange_3d");
        let full_screen = ui.ctx().screen_rect();
        let safe_screen = full_screen.shrink(8.0);
        let menu_w = if matches!(vp.context_target, Selection::Cabinet(_)) {
            344.0_f32.min(safe_screen.width().max(240.0))
        } else if matches!(vp.context_target, Selection::Wall(_)) {
            280.0_f32.min(safe_screen.width().max(220.0))
        } else {
            240.0_f32.min(safe_screen.width().max(200.0))
        };
        let max_scroll_h = (full_screen.height() - 48.0).clamp(240.0, 560.0);
        let est_h = if matches!(vp.context_target, Selection::Cabinet(_)) {
            (max_scroll_h + 68.0).min(safe_screen.height())
        } else if matches!(vp.context_target, Selection::Wall(_)) {
            270.0_f32.min(safe_screen.height())
        } else {
            190.0_f32.min(safe_screen.height())
        };
        let anchor_x = if vp.context_menu_pos.x + menu_w > safe_screen.right() {
            (vp.context_menu_pos.x - menu_w).max(safe_screen.left())
        } else {
            vp.context_menu_pos.x.max(safe_screen.left())
        };
        let anchor_y = if vp.context_menu_pos.y + est_h > safe_screen.bottom() {
            (safe_screen.bottom() - est_h).max(safe_screen.top())
        } else {
            vp.context_menu_pos.y.max(safe_screen.top())
        };
        let anchor_pos = Pos2::new(anchor_x, anchor_y);

        let area_resp = egui::Area::new(area_id)
            .fixed_pos(anchor_pos)
            .constrain(true)
            .constrain_to(safe_screen)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(pal.popup_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.popup_border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 1,
                        color: Color32::from_black_alpha(if pal.dark { 110 } else { 42 }),
                    })
                    .corner_radius(5.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        match vp.context_target.clone() {
                            Selection::Cabinet(id) => {
                                if render_cabinet_subpart_context_menu(
                                    ui,
                                    st,
                                    &id,
                                    vp.context_subpart,
                                    vp.context_subpart_is_left,
                                    now,
                                ) {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::Fixture(id) => {
                                ui.set_min_width(220.0);
                                ui.label(
                                    egui::RichText::new(tr("Tesisat / Pencere İşlemleri", "Fixture / Window Actions"))
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.separator();
                                if ui.button(tr("Bu Elemanı Sil", "Delete This Fixture")).clicked() {
                                    st.push_undo_named(tr("Tesisat Silindi", "Fixture Deleted"));
                                    if let Some(p) = st.active_project_mut() {
                                        p.design.fixtures.retain(|x| x.id != id);
                                    }
                                    st.clear_selection();
                                    st.save_active_project();
                                    vp.context_menu_open = false;
                                }
                                if ui.small_button(tr("Kapat", "Close")).clicked() {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::Structure(id) => {
                                ui.set_min_width(220.0);
                                let info = st.active_project().and_then(|p| {
                                    p.design.structures.iter().find(|s| s.id == id).map(|s| {
                                        (s.name.clone(), s.struct_type, s.width, s.height, s.depth, p.design.height)
                                    })
                                });
                                if let Some((sname, stype, sw, sh, sd, room_h)) = info {
                                    let tlbl = if stype == StructureType::Column {
                                        tr("Kolon", "Column")
                                    } else {
                                        tr("Kiriş", "Beam")
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("{} ({})", sname, tlbl))
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{:.0}×{:.0}×{:.0} mm", sw, sh, sd))
                                            .size(10.5)
                                            .color(pal.text_muted),
                                    );
                                    ui.separator();
                                    if ui.button(tr("Kolon ↔ Kiriş Değiştir", "Toggle Column ↔ Beam")).clicked() {
                                        st.push_undo_named(tr("Kolon/Kiriş Tipi Değiştirildi", "Column/Beam Type Changed"));
                                        if let Some(p) = st.active_project_mut() {
                                            if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                if cs.struct_type == StructureType::Column {
                                                    cs.struct_type = StructureType::Beam;
                                                    cs.height = 350.0_f32.min(room_h);
                                                    cs.y = (room_h - cs.height).max(0.0).round();
                                                    if cs.name.starts_with("Kolon") {
                                                        cs.name = cs.name.replacen("Kolon", "Kiriş", 1);
                                                    } else if cs.name.starts_with("Column") {
                                                        cs.name = cs.name.replacen("Column", "Beam", 1);
                                                    }
                                                } else {
                                                    cs.struct_type = StructureType::Column;
                                                    cs.y = 0.0;
                                                    cs.height = room_h;
                                                    if cs.name.starts_with("Kiriş") {
                                                        cs.name = cs.name.replacen("Kiriş", "Kolon", 1);
                                                    } else if cs.name.starts_with("Beam") {
                                                        cs.name = cs.name.replacen("Beam", "Column", 1);
                                                    }
                                                }
                                            }
                                        }
                                        st.mark_dirty();
                                        st.save_active_project();
                                        st.notify(tr("Yapı elemanı tipi değiştirildi.", "Structural element type changed."), now);
                                        vp.context_menu_open = false;
                                    }
                                    if ui.button(tr("Tavana Yasla", "Snap to Ceiling")).clicked() {
                                        st.push_undo_named(tr("Tavana Yaslandı", "Snapped to Ceiling"));
                                        if let Some(p) = st.active_project_mut() {
                                            if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                cs.y = (room_h - cs.height).max(0.0).round();
                                            }
                                        }
                                        st.mark_dirty();
                                        st.save_active_project();
                                        st.notify(tr("Yapı elemanı tavana yaslandı.", "Structural element snapped to ceiling."), now);
                                        vp.context_menu_open = false;
                                    }
                                    ui.separator();
                                    if ui.button(tr("Sil", "Delete")).clicked() {
                                        st.push_undo_named(tr("Kolon/Kiriş Silindi", "Column/Beam Deleted"));
                                        if let Some(p) = st.active_project_mut() {
                                            p.design.structures.retain(|x| x.id != id);
                                        }
                                        st.clear_selection();
                                        st.save_active_project();
                                        st.notify(tr("Kolon/Kiriş silindi.", "Column/Beam deleted."), now);
                                        vp.context_menu_open = false;
                                    }
                                    if ui.small_button(tr("Kapat", "Close")).clicked() {
                                        vp.context_menu_open = false;
                                    }
                                } else {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::Wall(id) => {
                                ui.set_min_width(256.0);
                                let wall_info = st.active_project().and_then(|p| {
                                    let idx = p.design.walls.iter().position(|w| w.id == id)?;
                                    let w = &p.design.walls[idx];
                                    Some((
                                        idx,
                                        wall_length(w),
                                        w.height,
                                        w.thickness,
                                        p.design.walls.len(),
                                    ))
                                });
                                if let Some((wall_idx, w_len, w_h, w_t, wall_count)) = wall_info {
                                    let w_code = format!("W{}", wall_idx + 1);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(if is_en() {
                                                format!("Wall: {} ({:.0}×{:.0} mm)", w_code, w_len, w_h)
                                            } else {
                                                format!("Duvar: {} ({:.0}×{:.0} mm)", w_code, w_len, w_h)
                                            })
                                            .strong()
                                            .size(12.5)
                                            .color(pal.text_primary),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        egui::RichText::new("×").size(12.0).color(pal.text_muted),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                vp.context_menu_open = false;
                                            }
                                        });
                                    });
                                    ui.label(
                                        egui::RichText::new(if is_en() {
                                            format!("Thickness: {:.0} mm", w_t)
                                        } else {
                                            format!("Kalınlık: {:.0} mm", w_t)
                                        })
                                        .size(10.5)
                                        .color(pal.text_muted),
                                    );
                                    ui.separator();

                                    ui.spacing_mut().item_spacing.y = 4.0;
                                    if ctx_chip_btn(ui, pal, tr("+ Alt Dolap Ekle", "+ Add Base Cabinet"), false, pal.accent).clicked() {
                                        place_cabinet_on_wall(st, &id, CabinetCategory::Base, now);
                                        vp.context_menu_open = false;
                                    }
                                    if ctx_chip_btn(ui, pal, tr("+ Üst Dolap Ekle", "+ Add Wall Cabinet"), false, pal.cyan).clicked() {
                                        place_cabinet_on_wall(st, &id, CabinetCategory::Wall, now);
                                        vp.context_menu_open = false;
                                    }
                                    if ctx_chip_btn(ui, pal, tr("+ Pencere Ekle", "+ Add Window"), false, pal.emerald).clicked() {
                                        add_window_on_wall(st, &id, now);
                                        vp.context_menu_open = false;
                                    }

                                    ui.separator();
                                    let is_half = st.wall_display_mode == WallDisplayMode::HalfHeight;
                                    let half_lbl = if is_half {
                                        tr("Tam Duvar Moduna Geç", "Switch to Full Walls")
                                    } else {
                                        tr("Yarım Duvar (½) Kesit Modu", "Half-Height (½) Cutaway")
                                    };
                                    if ctx_chip_btn(ui, pal, half_lbl, is_half, pal.indigo).clicked() {
                                        st.set_wall_display_mode(if is_half {
                                            WallDisplayMode::Full
                                        } else {
                                            WallDisplayMode::HalfHeight
                                        });
                                        vp.context_menu_open = false;
                                    }
                                    if ctx_chip_btn(ui, pal, tr("2D Cephesini Aç", "Open 2D Elevation"), false, pal.cyan).clicked() {
                                        st.view_mode = 3;
                                        st.elev_wall_idx = wall_idx;
                                        vp.context_menu_open = false;
                                    }

                                    if wall_count > 1 {
                                        ui.separator();
                                        if ctx_chip_btn(ui, pal, tr("Duvarı Sil", "Delete Wall"), false, pal.danger).clicked() {
                                            st.push_undo_named(tr("Duvar Silindi", "Wall Deleted"));
                                            if let Some(p) = st.active_project_mut() {
                                                if p.design.walls.len() > 1 {
                                                    p.design.walls.retain(|w| w.id != id);
                                                    p.design.fixtures.retain(|f| f.wall_id != id);
                                                }
                                            }
                                            st.clear_selection();
                                            st.save_active_project();
                                            st.notify(tr("Duvar silindi.", "Wall deleted."), now);
                                            vp.context_menu_open = false;
                                        }
                                    }
                                } else {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::None => {
                                vp.context_menu_open = false;
                            }
                        }
                    });
            });

        // Click outside the popup closes it cleanly
        let popup_rect = area_resp.response.rect;
        let clicked_outside = ui.input(|i| {
            if i.pointer.primary_pressed() || i.pointer.button_pressed(egui::PointerButton::Middle) {
                i.pointer
                    .interact_pos()
                    .map(|p| !popup_rect.contains(p))
                    .unwrap_or(false)
            } else {
                false
            }
        });
        if clicked_outside {
            vp.context_menu_open = false;
        }
    }
}
