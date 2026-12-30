use super::{
    door_swing_label, int_stepper, render_material_swatch_combo, win_choice_button,
    win_group_box, win_tab_button, WinPalette,
};
use crate::core::cabinet_engine::{convert_cabinet_category, create_cabinet_from_preset};
use crate::core::hardware_profiles::profile_for;
use crate::core::i18n::{is_en, tr};
use crate::core::material_resolver::effective_tier_style;
use crate::core::module_analysis::analyze_single_module;
use crate::core::room_engine::{
    cabinet_world_corners, detect_wall_corners, placement_reconcile_notice,
    reconcile_cabinet_after_edit, resolve_cabinet_placement, wall_geom_info, wall_inner_span,
    wall_length,
};
use crate::core::types::*;
use crate::ui::app_state::{AppState, AppTab, WallDisplayMode};
use crate::ui::plan2d::{
    align_selected_cabinets_row, resize_wall_length, rotate_selected_cabinets,
    snap_selected_cabinets_to_wall,
};
use eframe::egui::{
    self, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

fn door_style_label(s: DoorStyle) -> &'static str {
    match s {
        DoorStyle::Overlay => tr("Bindirme", "Overlay"),
        DoorStyle::Inset => tr("İçeriden (Gömme)", "Inset"),
        DoorStyle::Sliding => tr("Sürgü", "Sliding"),
    }
}


fn end_panel_short_badge(m: EndPanelMode) -> &'static str {
    match m {
        EndPanelMode::None => tr("Yok", "None"),
        EndPanelMode::FrontMatch => tr("Kapak 18mm", "Front 18mm"),
        EndPanelMode::FullToFloor => tr("Yere Kadar", "To Floor"),
        EndPanelMode::ShakerMatch => "Shaker",
        EndPanelMode::GlassSide => tr("Camlı", "Glass"),
    }
}

fn supports_upper_crown(cat: CabinetCategory) -> bool {
    cat.is_wall_hung()
        || matches!(
            cat,
            CabinetCategory::Tall
                | CabinetCategory::OvenTall
                | CabinetCategory::Fridge
                | CabinetCategory::Wardrobe
                | CabinetCategory::HingedWardrobe
                | CabinetCategory::CornerWardrobe
                | CabinetCategory::SlopedWardrobe
                | CabinetCategory::DressingOpen
                | CabinetCategory::ShoeWardrobe
                | CabinetCategory::TopBridgeCabinet
                | CabinetCategory::Hallway
                | CabinetCategory::Bookshelf
                | CabinetCategory::Custom
        )
}


/// Renders a subtle muted `Miras (<Katman>)` pill when `inherited` is true, or a crisp
/// Windows amber `Özel` badge + tiny reset button when overridden.
fn render_style_inheritance_badge(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    inherited: bool,
    tier_label: &str,
    reset_tooltip: &str,
) -> bool {
    let mut reset_clicked = false;
    if inherited {
        egui::Frame::new()
            .fill(pal.row_alt)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(2))
            .inner_margin(Margin::symmetric(5, 1))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("{} ({})", tr("Miras", "Inherit"), tier_label))
                        .size(9.5)
                        .color(pal.text_muted),
                );
            });
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            egui::Frame::new()
                .fill(pal.info_bg)
                .stroke(Stroke::new(1.0_f32, pal.info_border))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(Margin::symmetric(5, 1))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Özel", "Custom"))
                            .size(9.5)
                            .strong()
                            .color(pal.warning),
                    );
                });
            let rst = egui::Button::new(
                egui::RichText::new("←")
                    .size(10.5)
                    .strong()
                    .color(pal.warning),
            )
            .fill(pal.btn_bg)
            .stroke(Stroke::new(1.0_f32, pal.info_border))
            .corner_radius(CornerRadius::same(2))
            .min_size(Vec2::new(19.0, 17.0));
            if ui.add(rst).on_hover_text(reset_tooltip).clicked() {
                reset_clicked = true;
            }
        });
    }
    reset_clicked
}

fn edge_band_stroke(mm: f32, pal: &WinPalette) -> Stroke {
    if mm >= 0.8 {
        Stroke::new(2.8_f32, pal.info_border)
    } else if mm > 0.05 {
        Stroke::new(2.0_f32, pal.accent)
    } else {
        Stroke::new(1.0_f32, pal.border)
    }
}

/// Visual 4-Edge Banding schematic widget in Inspector (`Malzeme & CNC` tab) showing
/// `front_band_thickness` (4 edges) and `body_band_thickness` (front edge) with editable DragValues.
/// Returns `(changed, drag_active, drag_stopped)`.
fn render_edge_banding_preview_widget(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    front_band: &mut f32,
    body_band: &mut f32,
) -> (bool, bool, bool) {
    let mut changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Crisp schematic panel canvas
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(108.0, 74.0), Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0_f32, pal.paper_bg);
        painter.rect_stroke(
            rect,
            3.0_f32,
            Stroke::new(1.0_f32, pal.border),
            StrokeKind::Inside,
        );

        // Left sub-schematic: Door panel (4 edges = front_band_thickness)
        let door_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 8.0, rect.top() + 18.0),
            Vec2::new(42.0, 44.0),
        );
        painter.rect_filled(door_rect, 1.0_f32, pal.group_bg);
        let f_stroke = edge_band_stroke(*front_band, pal);
        painter.line_segment([door_rect.left_top(), door_rect.right_top()], f_stroke);
        painter.line_segment([door_rect.left_bottom(), door_rect.right_bottom()], f_stroke);
        painter.line_segment([door_rect.left_top(), door_rect.left_bottom()], f_stroke);
        painter.line_segment([door_rect.right_top(), door_rect.right_bottom()], f_stroke);
        painter.text(
            Pos2::new(door_rect.center().x, rect.top() + 9.0),
            egui::Align2::CENTER_CENTER,
            tr("Kapak 4K", "Front 4E"),
            FontId::proportional(9.0),
            pal.text_muted,
        );
        painter.text(
            door_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:.1}", *front_band),
            FontId::monospace(9.5),
            pal.cad_ink,
        );

        // Right sub-schematic: Body side panel (front edge = body_band_thickness)
        let body_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 60.0, rect.top() + 18.0),
            Vec2::new(38.0, 44.0),
        );
        painter.rect_filled(body_rect, 1.0_f32, pal.group_bg);
        let muted_s = Stroke::new(1.0_f32, pal.border);
        let b_stroke = edge_band_stroke(*body_band, pal);
        painter.line_segment([body_rect.left_top(), body_rect.right_top()], muted_s);
        painter.line_segment([body_rect.left_bottom(), body_rect.right_bottom()], muted_s);
        painter.line_segment([body_rect.right_top(), body_rect.right_bottom()], muted_s);
        // Front edge highlighted on left edge of side panel
        painter.line_segment([body_rect.left_top(), body_rect.left_bottom()], b_stroke);
        painter.text(
            Pos2::new(body_rect.center().x, rect.top() + 9.0),
            egui::Align2::CENTER_CENTER,
            tr("Gövde Ön", "Body Fr."),
            FontId::proportional(9.0),
            pal.text_muted,
        );
        painter.text(
            body_rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("{:.1}", *body_band),
            FontId::monospace(9.5),
            pal.cad_ink,
        );

        resp.on_hover_text(if is_en() {
            format!(
                "Front (4 Edges): {:.1} mm\nBody (Front Edge): {:.1} mm\nBlue: 0.4mm | Amber: >=0.8mm",
                *front_band, *body_band
            )
        } else {
            format!(
                "Kapak (4 Kenar): {:.1} mm\nGövde (Ön Kenar): {:.1} mm\nMavi: 0.4mm | Amber: >=0.8mm",
                *front_band, *body_band
            )
        });

        // Right: Editable DragValues & quick presets
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            egui::Grid::new("ins_band_thick_grid")
                .num_columns(2)
                .spacing([6.0, 4.0])
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Kapak (4K):", "Front (4E):"))
                            .size(11.0)
                            .color(pal.text_primary),
                    );
                    let r1 = ui.add(
                        egui::DragValue::new(front_band)
                            .range(0.0..=3.0)
                            .speed(0.1)
                            .fixed_decimals(1)
                            .suffix(" mm"),
                    );
                    if r1.changed() {
                        changed = true;
                    }
                    drag_active |= r1.dragged();
                    drag_stopped |= r1.drag_stopped();
                    ui.end_row();

                    ui.label(
                        egui::RichText::new(tr("Gövde (Ön):", "Body (Fr.):"))
                            .size(11.0)
                            .color(pal.text_primary),
                    );
                    let r2 = ui.add(
                        egui::DragValue::new(body_band)
                            .range(0.0..=3.0)
                            .speed(0.1)
                            .fixed_decimals(1)
                            .suffix(" mm"),
                    );
                    if r2.changed() {
                        changed = true;
                    }
                    drag_active |= r2.dragged();
                    drag_stopped |= r2.drag_stopped();
                    ui.end_row();
                });

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for (f_mm, b_mm, lbl) in [
                    (0.4_f32, 0.4_f32, "0.4"),
                    (0.8_f32, 0.4_f32, "0.8"),
                    (2.0_f32, 0.8_f32, "2.0"),
                ] {
                    let active = (*front_band - f_mm).abs() < 0.05;
                    let tip = if is_en() {
                        format!("Front {:.1}mm / Body {:.1}mm", f_mm, b_mm)
                    } else {
                        format!("Kapak {:.1}mm / Gövde {:.1}mm", f_mm, b_mm)
                    };
                    if win_choice_button(ui, pal, lbl, active, false)
                        .on_hover_text(tip)
                        .clicked()
                    {
                        *front_band = f_mm;
                        *body_band = b_mm;
                        changed = true;
                    }
                }
            });
        });
    });

    (changed, drag_active, drag_stopped)
}


pub(super) fn render_multi_cabinet_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let ids = st.selected_cabinets.clone();
    let count = ids.len();

    let mut remove_id: Option<String> = None;
    win_group_box(
        ui,
        pal,
        &if is_en() {
            format!("Multi-Select — {} Modules", count)
        } else {
            format!("Çoklu Seçim — {} Mobilya", count)
        },
        |ui| {
            if let Some(p) = st.active_project() {
                for (idx, id) in ids.iter().enumerate() {
                    if let Some(c) = p.design.cabinets.iter().find(|x| &x.id == id) {
                        let bg = if idx % 2 == 1 { pal.row_alt } else { pal.group_bg };
                        egui::Frame::new()
                            .fill(bg)
                            .inner_margin(Margin::symmetric(4, 2))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    if ui
                                        .small_button("×")
                                        .on_hover_text(tr("Seçimden çıkar", "Remove from selection"))
                                        .clicked()
                                    {
                                        remove_id = Some(id.clone());
                                    }
                                    ui.label(
                                        egui::RichText::new(format!("{} ({:.0}×{:.0})", c.name, c.width, c.depth))
                                            .size(11.5)
                                            .color(pal.text_primary),
                                    );
                                });
                            });
                    }
                }
            }
        },
    );
    if let Some(rid) = remove_id {
        st.toggle_cabinet_selection(rid);
        return;
    }

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Toplu Yerleşim & Hizalama", "Bulk Layout & Alignment"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            if ui.button(tr("↔ Yan Yana Diz", "↔ Align Row")).clicked() {
                align_selected_cabinets_row(st, now);
            }
            if ui.button(tr("› Duvara Yasla", "› Snap to Wall")).clicked() {
                snap_selected_cabinets_to_wall(st, now);
            }
            if ui.button(tr("+90° Döndür", "Rotate +90°")).clicked() {
                rotate_selected_cabinets(st, 90.0, now);
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(tr("X Hizala (Sol)", "Align X (Left)")).clicked() {
                st.push_undo_named(tr("Toplu X Hizalama", "Bulk Align X"));
                if let Some(p) = st.active_project_mut() {
                    let min_x = p.design.cabinets.iter().filter(|c| ids.contains(&c.id)).map(|c| c.x).fold(f32::MAX, f32::min);
                    if min_x.is_finite() {
                        for c in &mut p.design.cabinets {
                            if ids.contains(&c.id) { c.x = min_x; }
                        }
                        for cid in &ids {
                            reconcile_cabinet_after_edit(&mut p.design, cid);
                        }
                    }
                }
                st.save_active_project();
                st.notify(
                    tr(
                        "Seçili mobilyalar X ekseninde hizalandı.",
                        "Selected modules aligned along X axis.",
                    ),
                    now,
                );
            }
            if ui.small_button(tr("Z Hizala (Üst)", "Align Z (Top)")).clicked() {
                st.push_undo_named(tr("Toplu Z Hizalama", "Bulk Align Z"));
                if let Some(p) = st.active_project_mut() {
                    let min_z = p.design.cabinets.iter().filter(|c| ids.contains(&c.id)).map(|c| c.z).fold(f32::MAX, f32::min);
                    if min_z.is_finite() {
                        for c in &mut p.design.cabinets {
                            if ids.contains(&c.id) { c.z = min_z; }
                        }
                        for cid in &ids {
                            reconcile_cabinet_after_edit(&mut p.design, cid);
                        }
                    }
                }
                st.save_active_project();
                st.notify(
                    tr(
                        "Seçili mobilyalar Z ekseninde hizalandı.",
                        "Selected modules aligned along Z axis.",
                    ),
                    now,
                );
            }
        });
    });

    ui.add_space(6.0);

    let mats = st.db.materials.clone();
    let bands: Vec<(String, String)> = st.db.bands.iter().map(|b| (b.id.clone(), b.name.clone())).collect();

    let mut front_pick = String::new();
    let mut body_pick = String::new();
    let mut apply_front = false;
    let mut apply_body = false;
    let mut apply_band: Option<String> = None;
    let mut apply_profile: Option<DoorProfile> = None;
    let mut apply_handle: Option<HandleStyle> = None;

    win_group_box(ui, pal, tr("Toplu Stil & Malzeme Uygula", "Bulk Apply Style & Materials"), |ui| {
        apply_front = render_material_swatch_combo(ui, pal, "multi_front_sw", tr("Kapak", "Front"), &mut front_pick, &mats);
        ui.add_space(4.0);
        apply_body = render_material_swatch_combo(ui, pal, "multi_body_sw", tr("Gövde", "Body"), &mut body_pick, &mats);
        ui.add_space(4.0);

        egui::ComboBox::from_id_salt("multi_band")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("PVC Kenar Bandı Değiştir...", "Change PVC Edge Band..."))
            .show_ui(ui, |ui| {
                for (bid, bn) in &bands {
                    if ui.selectable_label(false, bn).clicked() {
                        apply_band = Some(bid.clone());
                    }
                }
            });
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("multi_profile")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Kapak Profili Değiştir...", "Change Door Profile..."))
            .show_ui(ui, |ui| {
                for pr in DoorProfile::ALL {
                    if ui.selectable_label(false, pr.label()).clicked() {
                        apply_profile = Some(pr);
                    }
                }
            });
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("multi_handle")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Kulp Tipi Değiştir...", "Change Handle Style..."))
            .show_ui(ui, |ui| {
                for hs in HandleStyle::ALL {
                    if ui.selectable_label(false, hs.label()).clicked() {
                        apply_handle = Some(hs);
                    }
                }
            });
    });

    if apply_front || apply_body || apply_band.is_some() || apply_profile.is_some() || apply_handle.is_some() {
        st.push_undo_named(if is_en() {
            format!("Bulk Style ({} Modules)", count)
        } else {
            format!("{} Mobilya Toplu Stil", count)
        });
        if let Some(p) = st.active_project_mut() {
            for c in &mut p.design.cabinets {
                if ids.contains(&c.id) {
                    if apply_front && !front_pick.is_empty() { c.front_material_id = front_pick.clone(); }
                    if apply_body && !body_pick.is_empty() { c.body_material_id = body_pick.clone(); }
                    if let Some(ref b) = apply_band { c.edge_band_id = b.clone(); }
                    if let Some(pr) = apply_profile { c.door_profile = pr; }
                    if let Some(hs) = apply_handle { c.handle_style = hs; }
                }
            }
        }
        st.save_active_project();
        st.notify(
            if is_en() {
                format!("Bulk style applied to {} selected modules.", count)
            } else {
                format!("{} seçili mobilyaya toplu stil uygulandı.", count)
            },
            now,
        );
    }

    ui.add_space(6.0);

    let mut apply_base_support: Option<BaseSupportMode> = None;
    let mut apply_leg_style: Option<LegStyle> = None;
    let mut apply_crown_mode: Option<TrimJoinMode> = None;
    let mut apply_light_rail_mode: Option<TrimJoinMode> = None;

    win_group_box(ui, pal, tr("Toplu Baza, Ayak & Taç Uygula", "Bulk Apply Plinth, Legs & Crown"), |ui| {
        egui::ComboBox::from_id_salt("multi_base_support")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Alt Destek (Baza / Ayak) Seç...", "Select Base Support (Plinth / Legs)..."))
            .show_ui(ui, |ui| {
                for bs in BaseSupportMode::ALL {
                    if ui.selectable_label(false, bs.label()).clicked() {
                        apply_base_support = Some(bs);
                    }
                }
            });
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("multi_leg_style")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Ayak Tipi Seç (Görünür Ayak)...", "Select Leg Style (Visible Legs)..."))
            .show_ui(ui, |ui| {
                for ls in LegStyle::ALL {
                    if ui.selectable_label(false, ls.label()).clicked() {
                        apply_leg_style = Some(ls);
                    }
                }
            });
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("multi_crown_mode")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Üst Taç Profili Seç...", "Select Crown Molding..."))
            .show_ui(ui, |ui| {
                for cm in TrimJoinMode::ALL {
                    if ui.selectable_label(false, cm.label()).clicked() {
                        apply_crown_mode = Some(cm);
                    }
                }
            });
        ui.add_space(4.0);
        egui::ComboBox::from_id_salt("multi_light_rail_mode")
            .width(ui.available_width().min(250.0))
            .selected_text(tr("Alt Işık Bandı Seç...", "Select Light Rail..."))
            .show_ui(ui, |ui| {
                for lr in TrimJoinMode::ALL {
                    if ui.selectable_label(false, lr.label()).clicked() {
                        apply_light_rail_mode = Some(lr);
                    }
                }
            });
    });

    if apply_base_support.is_some()
        || apply_leg_style.is_some()
        || apply_crown_mode.is_some()
        || apply_light_rail_mode.is_some()
    {
        st.push_undo_named(if is_en() {
            format!("Bulk Plinth/Crown ({} Modules)", count)
        } else {
            format!("{} Mobilya Toplu Baza/Taç", count)
        });
        let mut touched = 0usize;
        if let Some(p) = st.active_project_mut() {
            for c in &mut p.design.cabinets {
                if !ids.contains(&c.id) {
                    continue;
                }
                if let Some(bs) = apply_base_support {
                    if !c.category.is_wall_hung() {
                        let prev = c.base_support;
                        c.base_support = bs;
                        if bs == BaseSupportMode::None {
                            c.plinth_height = 0.0;
                        } else if (prev == BaseSupportMode::None || c.plinth_height <= 0.1)
                            && c.plinth_height <= 0.1
                        {
                            c.plinth_height = 100.0;
                        }
                        touched += 1;
                    }
                }
                if let Some(ls) = apply_leg_style {
                    if !c.category.is_wall_hung() {
                        c.leg_style = ls;
                        c.base_support = BaseSupportMode::VisibleLegs;
                        if c.plinth_height <= 0.1 {
                            c.plinth_height = 100.0;
                        }
                        touched += 1;
                    }
                }
                if let Some(cm) = apply_crown_mode {
                    if supports_upper_crown(c.category) {
                        c.crown_mode = cm;
                        touched += 1;
                    }
                }
                if let Some(lr) = apply_light_rail_mode {
                    if c.category.is_wall_hung() {
                        c.light_rail_mode = lr;
                        touched += 1;
                    }
                }
            }
        }
        st.save_active_project();
        if touched > 0 {
            st.notify(
                if is_en() {
                    format!("Applied bulk plinth/crown setting to {} compatible modules.", touched)
                } else {
                    format!("{} uygun modüle toplu baza/taç ayarı uygulandı.", touched)
                },
                now,
            );
        } else {
            st.notify(
                tr(
                    "Seçili modüller arasında bu ayar için uygun tip bulunamadı.",
                    "No compatible module types found among selection.",
                ),
                now,
            );
        }
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button(tr("Seçimi Temizle (Esc)", "Clear Selection (Esc)")).clicked() {
            st.clear_selection();
        }
        let del_btn = egui::Button::new(
            egui::RichText::new(if is_en() {
                format!("× Delete {} Modules", count)
            } else {
                format!("× {} Modülü Sil", count)
            })
            .size(11.5)
            .color(pal.danger),
        )
        .fill(pal.danger_bg)
        .stroke(Stroke::new(1.0_f32, pal.danger_border))
        .corner_radius(CornerRadius::same(3));
        if ui.add(del_btn).clicked() {
            st.delete_selected_items(now);
        }
    });
}

pub(super) fn render_cabinet_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
    let mats = st.db.materials.clone();
    let bands: Vec<(String, String)> = st.db.bands.iter().map(|b| (b.id.clone(), b.name.clone())).collect();
    let mut changed = false;
    let mut pos_drag_changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;
    let mut undo_key: Option<(&'static str, &'static str)> = None;
    let mut delete_me = false;
    let mut snap_me = false;
    let mut duplicate_me = false;
    let mut rotate_90 = false;
    let mut save_template_me = false;
    let mut goto_module_drawing = false;
    let mut toggle_isolate = false;
    let mut swap_to: Option<(CabinetCategory, Option<i32>)> = None;

    let mut cur_tab = st.inspector_tab.min(3);
    let is_isolated = st.isolate_selected_module;
    let (Some(mut cab), palette, design_snapshot) = (
        st.active_project()
            .and_then(|p| p.design.cabinets.iter().find(|x| x.id == id).cloned()),
        st.active_project()
            .map(|p| p.design.style_palette.clone())
            .unwrap_or_default(),
        st.active_project().map(|p| p.design.clone()),
    ) else {
        return;
    };
    let old_pos = (cab.x, cab.y, cab.z);
    let (tier_label, tier_style) = effective_tier_style(&palette, &cab);

    {
        let c = &mut cab;
        macro_rules! mark_drag {
            ($resp:expr, $key:expr, $lbl:expr, $is_pos:expr) => {{
                let r = $resp;
                if r.changed() {
                    if $is_pos {
                        pos_drag_changed = true;
                    } else {
                        changed = true;
                    }
                    undo_key = Some(($key, $lbl));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
            }};
        }

        // ---------------- SELECTED MODULE HEADER BOX ----------------
        egui::Frame::new()
            .fill(pal.group_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut c.name)
                            .desired_width(ui.available_width())
                            .font(FontId::proportional(13.0)),
                    )
                    .changed()
                {
                    changed = true;
                    undo_key = Some(("cab_name", tr("Dolap Adı Düzenlendi", "Cabinet Name Edited")));
                }
                ui.add_space(5.0);

                // Dimensions pill + status badges
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    egui::Frame::new()
                        .fill(pal.row_alt)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.0} × {:.0} × {:.0} mm", c.width, c.height, c.depth))
                                    .monospace()
                                    .size(11.0)
                                    .strong()
                                    .color(pal.accent),
                            );
                        });
                    if matches!(c.shelf_mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass) {
                        egui::Frame::new()
                            .fill(pal.glass_bg)
                            .stroke(Stroke::new(1.0_f32, pal.glass_accent))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Cam Raf", "Glass Shelf"))
                                        .size(10.5)
                                        .strong()
                                        .color(pal.glass_accent),
                                );
                            });
                    }
                    if c.left_end_panel != EndPanelMode::None || c.right_end_panel != EndPanelMode::None {
                        let lbl = match (c.left_end_panel != EndPanelMode::None, c.right_end_panel != EndPanelMode::None) {
                            (true, true) => tr("Sol+Sağ Yan", "L+R End"),
                            (true, false) => tr("Sol Yan", "L End"),
                            _ => tr("Sağ Yan", "R End"),
                        };
                        egui::Frame::new()
                            .fill(pal.active_bg)
                            .stroke(Stroke::new(1.0_f32, pal.accent))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(lbl).size(10.5).strong().color(pal.accent));
                            });
                    }
                });

                ui.add_space(6.0);

                // Quick Action Strip
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let mk_btn = |lbl: &str| {
                        egui::Button::new(egui::RichText::new(lbl).size(11.0).color(pal.text_primary))
                            .fill(pal.btn_bg)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(3))
                            .min_size(Vec2::new(56.0, 23.0))
                    };
                    if ui
                        .add(mk_btn(tr("+ Çoğalt", "+ Clone")))
                        .on_hover_text(tr("Bu dolabın kopyasını yanına ekle", "Duplicate this cabinet next to it"))
                        .clicked()
                    {
                        duplicate_me = true;
                    }
                    if ui
                        .add(mk_btn(tr("› Yasla", "› Snap")))
                        .on_hover_text(tr("En yakın duvara veya köşeye yasla", "Snap to nearest wall or corner"))
                        .clicked()
                    {
                        snap_me = true;
                    }
                    if ui
                        .add(mk_btn("+90°"))
                        .on_hover_text(tr("90° döndür", "Rotate 90°"))
                        .clicked()
                    {
                        rotate_90 = true;
                    }
                    if ui
                        .add(mk_btn(tr("Şablon Kaydet", "Save Template")))
                        .on_hover_text(tr(
                            "Bu dolabı kişisel şablon kütüphanenize kaydedin",
                            "Save this cabinet into your personal template library",
                        ))
                        .clicked()
                    {
                        save_template_me = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr("× Sil", "× Delete")).size(11.0).strong().color(pal.danger),
                            )
                            .fill(pal.danger_bg)
                            .stroke(Stroke::new(1.0_f32, pal.danger_border))
                            .corner_radius(CornerRadius::same(3))
                            .min_size(Vec2::new(52.0, 23.0)),
                        )
                        .clicked()
                    {
                        delete_me = true;
                    }
                });

                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let half_w = ((ui.available_width() - 4.0) * 0.5).max(90.0);
                    let iso_lbl = if is_isolated {
                        tr("Tekil Analiz: Açık", "Isolated: On")
                    } else {
                        tr("Tekil Analiz (İzole Et)", "Analyze (Isolate)")
                    };
                    let iso_fill = if is_isolated { pal.accent } else { pal.btn_bg };
                    let iso_fg = if is_isolated { pal.text_on_accent } else { pal.text_primary };
                    let iso_stroke = if is_isolated { pal.accent } else { pal.border };
                    if ui
                        .add_sized(
                            [half_w, 24.0],
                            egui::Button::new(
                                egui::RichText::new(iso_lbl)
                                    .size(10.5)
                                    .strong()
                                    .color(iso_fg),
                            )
                            .fill(iso_fill)
                            .stroke(Stroke::new(1.0_f32, iso_stroke))
                            .corner_radius(CornerRadius::same(3)),
                        )
                        .on_hover_text(tr(
                            "Seçili modülü 3D sahnede tek başına izole ederek mühendislik analizi yap",
                            "Isolate this module alone in 3D view for single-module engineering analysis",
                        ))
                        .clicked()
                    {
                        toggle_isolate = true;
                    }
                    if ui
                        .add_sized(
                            [half_w, 24.0],
                            egui::Button::new(
                                egui::RichText::new(tr("İmalat Resmi ->", "Blueprint ->"))
                                    .size(10.5)
                                    .strong()
                                    .color(pal.accent),
                            )
                            .fill(pal.active_bg)
                            .stroke(Stroke::new(1.0_f32, pal.accent))
                            .corner_radius(CornerRadius::same(3)),
                        )
                        .on_hover_text(tr(
                            "Seçili modülün 4 görünüşlü teknik imalat paftasını aç",
                            "Open the 4-view technical manufacturing blueprint for this module",
                        ))
                        .clicked()
                    {
                        goto_module_drawing = true;
                    }
                });
            });

        // ---------------- COLLAPSIBLE SINGLE MODULE ENGINEERING ANALYSIS CARD ----------------
        if let Some(ref design_ref) = design_snapshot {
            let report = analyze_single_module(
                c,
                design_ref,
                &st.db.materials,
                &st.db.bands,
                &st.db.hardware,
                &st.db.settings,
            );
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(pal.group_bg)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::symmetric(8, 5))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let header_title = if report.warnings.is_empty() {
                        tr(
                            "Tekil Modül Mühendislik Analizi",
                            "Single Module Engineering Analysis",
                        )
                        .to_string()
                    } else if is_en() {
                        format!(
                            "Single Module Engineering Analysis (! {})",
                            report.warnings.len()
                        )
                    } else {
                        format!(
                            "Tekil Modül Mühendislik Analizi (! {})",
                            report.warnings.len()
                        )
                    };
                    egui::CollapsingHeader::new(
                        egui::RichText::new(header_title)
                            .strong()
                            .size(11.0)
                            .color(if report.warnings.is_empty() {
                                pal.text_primary
                            } else {
                                pal.warning
                            }),
                    )
                    .id_salt(("ins_single_mod_analysis", id))
                    .default_open(is_isolated || !report.warnings.is_empty())
                    .show(ui, |ui| {
                        ui.add_space(3.0);
                        egui::Grid::new("ins_mod_analysis_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 3.0])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Tahmini Ağırlık", "Est. Weight"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{:.1} kg", report.est_weight_kg))
                                        .monospace()
                                        .strong()
                                        .size(10.8)
                                        .color(pal.text_primary),
                                );
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("Net Levha Alanı", "Board Area"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{:.2} m²", report.total_board_area_m2))
                                        .monospace()
                                        .size(10.8)
                                        .color(pal.text_primary),
                                );
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("İç Hacim", "Internal Volume"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{:.1} L", report.internal_volume_liters))
                                        .monospace()
                                        .size(10.8)
                                        .color(pal.text_primary),
                                );
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("PVC Kenar Bandı", "PVC Band"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!("{:.2} m", report.total_pvc_band_m))
                                        .monospace()
                                        .size(10.8)
                                        .color(pal.text_primary),
                                );
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("CNC Delik / Kanal", "CNC Drills / Grooves"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} / {}",
                                        report.drill_count, report.groove_count
                                    ))
                                    .monospace()
                                    .size(10.8)
                                    .color(pal.text_primary),
                                );
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("Tahmini Maliyet", "Est. Cost"))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{:.2} {}",
                                        report.est_total_cost, report.currency
                                    ))
                                    .monospace()
                                    .strong()
                                    .size(11.0)
                                    .color(pal.accent),
                                )
                                .on_hover_text(if is_en() {
                                    format!(
                                        "Material: {:.2} {} | Hardware: {:.2} {} | Parts: {} ({} pcs)",
                                        report.est_material_cost,
                                        report.currency,
                                        report.est_hardware_cost,
                                        report.currency,
                                        report.part_count,
                                        report.total_piece_qty
                                    )
                                } else {
                                    format!(
                                        "Malzeme: {:.2} {} | Hırdavat: {:.2} {} | Parça: {} ({} ad.)",
                                        report.est_material_cost,
                                        report.currency,
                                        report.est_hardware_cost,
                                        report.currency,
                                        report.part_count,
                                        report.total_piece_qty
                                    )
                                });
                                ui.end_row();
                            });

                        if !report.warnings.is_empty() {
                            ui.add_space(5.0);
                            egui::Frame::new()
                                .fill(pal.info_bg)
                                .stroke(Stroke::new(1.0_f32, pal.info_border))
                                .corner_radius(CornerRadius::same(3))
                                .inner_margin(Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    for w in &report.warnings {
                                        ui.label(
                                            egui::RichText::new(format!("! {}", w))
                                                .size(10.2)
                                                .color(pal.warning),
                                        );
                                    }
                                });
                        } else {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(tr(
                                    "OK · Yapısal mühendislik uyarısı yok.",
                                    "OK · No structural engineering warnings.",
                                ))
                                .size(10.2)
                                .color(pal.success),
                            );
                        }

                        if !report.highlights.is_empty() {
                            ui.add_space(3.0);
                            for h in report.highlights.iter().take(3) {
                                ui.label(
                                    egui::RichText::new(format!("• {}", h))
                                        .size(10.0)
                                        .color(pal.text_muted),
                                );
                            }
                        }
                    });
                });
        }

        ui.add_space(6.0);

        // ---------------- SLEEK 4-TAB WINDOWS PROPERTY STRIP ----------------
        egui::Frame::new()
            .fill(pal.tab_strip_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.x = 3.0;
                let col_w = ((ui.available_width() - 9.0) / 4.0).max(52.0);
                let tab_specs = [
                    (0usize, tr("Ölçü", "Dims"), tr("Boyut, konum, baza ve üst taç", "Dimensions, position, plinth, and crown")),
                    (1usize, tr("Kapak/Raf", "Door/Shelf"), tr("Kapak, raf, çekmece ve iç bölmeler", "Doors, shelves, drawers, and sections")),
                    (2usize, tr("Gövde/Yan", "Body/Side"), tr("Yan kapamalar, üst tabla ve arkalık", "End panels, top panel, and back")),
                    (3usize, tr("Malz./CNC", "Mat./CNC"), tr("Malzeme, PVC bant ve CNC ayarları", "Materials, PVC banding, and CNC settings")),
                ];
                ui.horizontal(|ui| {
                    for (idx, lbl, tip) in tab_specs {
                        if win_tab_button(ui, pal, lbl, cur_tab == idx, false, col_w, 25.0)
                            .on_hover_text(tip)
                            .clicked()
                        {
                            cur_tab = idx;
                        }
                    }
                });
            });

        ui.add_space(6.0);

        // ---------------- PROPERTYGRID TAB CONTENT ----------------
        match cur_tab {
            0 => {
                // ÖLÇÜ TAB
                let is_filler_cat = c.category == CabinetCategory::FillerStrip;
                win_group_box(ui, pal, tr("Boyutlar (mm)", "Dimensions (mm)"), |ui| {
                    egui::Grid::new("ins_dims_grid")
                        .num_columns(2)
                        .striped(true)
                        .spacing([10.0, 5.0])
                        .show(ui, |ui| {
                            let min_w = if is_filler_cat { 10.0 } else { 50.0 };
                            let min_d = if is_filler_cat { 18.0 } else { 180.0 };
                            let w_spd = if is_filler_cat { 1.0 } else { 10.0 };
                            ui.label(egui::RichText::new(tr("Genişlik", "Width")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.width).range(min_w..=3600.0).speed(w_spd).suffix(" mm"));
                            mark_drag!(&r, "cab_width", tr("Genişlik Düzenlendi", "Width Edited"), false);
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("Yükseklik", "Height")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.height).range(200.0..=3200.0).speed(10.0).suffix(" mm"));
                            mark_drag!(&r, "cab_height", tr("Yükseklik Düzenlendi", "Height Edited"), false);
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("Derinlik", "Depth")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.depth).range(min_d..=1200.0).speed(10.0).suffix(" mm"));
                            mark_drag!(&r, "cab_depth", tr("Derinlik Düzenlendi", "Depth Edited"), false);
                            ui.end_row();
                            if matches!(
                                c.category,
                                CabinetCategory::Base
                                    | CabinetCategory::Drawer
                                    | CabinetCategory::Wall
                                    | CabinetCategory::Island
                                    | CabinetCategory::Custom
                                    | CabinetCategory::Tall
                                    | CabinetCategory::Bookshelf
                                    | CabinetCategory::TvUnit
                                    | CabinetCategory::Vanity
                                    | CabinetCategory::Hallway
                            ) {
                                ui.label(
                                    egui::RichText::new(tr("Kavisli Yan Radüsü (mm)", "Curved Radius (mm)"))
                                        .color(pal.text_primary),
                                );
                                let r = ui
                                    .add(
                                        egui::DragValue::new(&mut c.curved_radius_mm)
                                            .range(0.0..=350.0)
                                            .speed(5.0)
                                            .suffix(" mm"),
                                    )
                                    .on_hover_text(tr(
                                        "40-350mm arası değerlerde CNC 16mm kerf büküm kanallı kavisli yan panel üretilir",
                                        "Values 40-350mm generate a curved kerf-bending side panel with 16mm CNC grooves",
                                    ));
                                mark_drag!(
                                    &r,
                                    "cab_curved_rad",
                                    tr("Kavisli Yan Radüsü Düzenlendi", "Curved Radius Edited"),
                                    false
                                );
                                ui.end_row();
                            }
                        });

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(tr("Hızlı Genişlik (mm):", "Quick Width (mm):")).size(10.5).color(pal.text_muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        let presets: &[f32] = if is_filler_cat {
                            &[18.0, 30.0, 36.0, 50.0, 80.0, 100.0, 110.0]
                        } else {
                            &[350.0, 450.0, 600.0, 800.0, 900.0, 1000.0, 1200.0]
                        };
                        for &w in presets {
                            let active = (c.width - w).abs() < 1.0;
                            if win_choice_button(ui, pal, &format!("{:.0}", w), active, false).clicked() {
                                c.width = w;
                                changed = true;
                                undo_key = Some(("cab_width_preset", tr("Genişlik Seçildi", "Width Preset Selected")));
                            }
                        }
                    });
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(tr(
                            "Standart Derinlik (Üst/Kombi/Alt):",
                            "Standard Depth (Wall/Mid/Base):",
                        ))
                        .size(10.5)
                        .color(pal.text_muted),
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for d in [330.0_f32, 400.0, 450.0, 560.0] {
                            let active = (c.depth - d).abs() < 1.0;
                            if win_choice_button(ui, pal, &format!("{:.0}", d), active, false).clicked() {
                                c.depth = d;
                                changed = true;
                                undo_key = Some(("cab_depth_preset", tr("Derinlik Seçildi", "Depth Preset Selected")));
                            }
                        }
                    });
                });

                if is_filler_cat {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Dikme / Sütun / Dolgu Tipi", "Divider / Pillar / Filler Type"), |ui| {
                        egui::Grid::new("ins_divider_mode_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(tr("Yapı Tipi", "Structure Mode")).color(pal.text_primary));
                                egui::ComboBox::from_id_salt("ins_divider_mode")
                                    .width(ui.available_width().min(175.0))
                                    .selected_text(c.divider_mode.label())
                                    .show_ui(ui, |ui| {
                                        for dm in DividerMode::ALL {
                                            if ui.selectable_value(&mut c.divider_mode, dm, dm.label()).changed() {
                                                changed = true;
                                                undo_key = Some(("cab_div_mode", tr("Dikme Yapı Tipi Değiştirildi", "Divider Mode Changed")));
                                            }
                                        }
                                    });
                                ui.end_row();

                                if c.divider_mode == DividerMode::Doubled36Panel {
                                    ui.label(egui::RichText::new(tr("İç Kalınlaştırma (mm)", "Inner Strip Depth (mm)")).color(pal.text_primary));
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.divider_inner_strip_mm)
                                            .range(80.0..=c.depth.max(100.0))
                                            .speed(5.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_div_strip", tr("İç Dikme Derinliği Düzenlendi", "Inner Strip Depth Edited"), false);
                                    ui.end_row();
                                }

                                ui.label(egui::RichText::new(tr("Zemin Payı (mm)", "Floor Clearance (mm)")).color(pal.text_primary));
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.floor_clearance_mm)
                                        .range(0.0..=50.0)
                                        .speed(1.0)
                                        .suffix(" mm"),
                                );
                                mark_drag!(&r, "cab_floor_clr", tr("Dikme Zemin Payı Düzenlendi", "Divider Floor Clearance Edited"), false);
                                ui.end_row();
                            });
                    });
                }

                if c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood {
                    ui.add_space(6.0);
                    win_group_box(
                        ui,
                        pal,
                        tr("Davlumbaz & Ön Ahşap İmalatı", "Range Hood & Front Wood Fascia"),
                        |ui| {
                            ui.label(
                                egui::RichText::new(tr("Davlumbaz Tipi", "Hood Style"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                for hs in HoodStyle::ALL {
                                    if win_choice_button(ui, pal, hs.label(), c.hood_config.style == hs, false).clicked() {
                                        c.hood_config.style = hs;
                                        changed = true;
                                        undo_key = Some(("cab_hood_style", tr("Davlumbaz Tipi Düzenlendi", "Hood Style Edited")));
                                    }
                                }
                            });

                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(tr("Cihaz Kaplaması", "Appliance Finish"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                for hf in HoodFinish::ALL {
                                    if win_choice_button(ui, pal, hf.label(), c.hood_config.finish == hf, false).clicked() {
                                        c.hood_config.finish = hf;
                                        changed = true;
                                        undo_key = Some(("cab_hood_finish", tr("Davlumbaz Kaplaması Düzenlendi", "Hood Finish Edited")));
                                    }
                                }
                            });

                            if c.hood_config.style == HoodStyle::FrontWoodFascia {
                                ui.add_space(6.0);
                                egui::Grid::new("ins_hood_fascia_grid")
                                    .num_columns(2)
                                    .striped(true)
                                    .spacing([8.0, 5.0])
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(tr("Ön Ahşap Yükseklik (mm)", "Front Wood Height (mm)"))
                                                .color(pal.text_primary),
                                        );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut c.hood_config.fascia_height_mm)
                                                .range(60.0..=650.0)
                                                .speed(5.0)
                                                .suffix(" mm"),
                                        );
                                        mark_drag!(&r, "cab_hood_fh", tr("Ön Ahşap Yüksekliği Düzenlendi", "Front Fascia Height Edited"), false);
                                        ui.end_row();

                                        ui.label(
                                            egui::RichText::new(tr("Alt Kot Kaydırma (mm)", "Bottom Offset (mm)"))
                                                .color(pal.text_primary),
                                        );
                                        let r = ui
                                            .add(
                                                egui::DragValue::new(&mut c.hood_config.fascia_bottom_offset_mm)
                                                    .range(-80.0..=300.0)
                                                    .speed(5.0)
                                                    .suffix(" mm"),
                                            )
                                            .on_hover_text(tr(
                                                "Ahşap alınlığın davlumbaz önünden geçiş yüksekliği",
                                                "Vertical offset of the wood fascia relative to the hood bottom",
                                            ));
                                        mark_drag!(&r, "cab_hood_fb", tr("Ön Ahşap Alt Kotu Düzenlendi", "Front Fascia Offset Edited"), false);
                                        ui.end_row();

                                        ui.label(
                                            egui::RichText::new(tr("Ön Çıkıntı / Mesafe (mm)", "Front Offset (mm)"))
                                                .color(pal.text_primary),
                                        );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut c.hood_config.fascia_front_offset_mm)
                                                .range(-120.0..=80.0)
                                                .speed(2.0)
                                                .suffix(" mm"),
                                        );
                                        mark_drag!(&r, "cab_hood_ff", tr("Ön Ahşap Mesafesi Düzenlendi", "Front Fascia Depth Edited"), false);
                                        ui.end_row();

                                        ui.label(
                                            egui::RichText::new(tr("Bağlantı Kaydı Genişliği (mm)", "Mounting Rail Width (mm)"))
                                                .color(pal.text_primary),
                                        );
                                        let r = ui.add(
                                            egui::DragValue::new(&mut c.hood_config.rail_width_mm)
                                                .range(60.0..=180.0)
                                                .speed(5.0)
                                                .suffix(" mm"),
                                        );
                                        mark_drag!(&r, "cab_hood_rw", tr("Bağlantı Kaydı Genişliği Düzenlendi", "Mounting Rail Width Edited"), false);
                                        ui.end_row();
                                    });

                                ui.add_space(5.0);
                                if ui
                                    .checkbox(
                                        &mut c.hood_config.include_side_panels,
                                        tr("Yan Gövde Panelleri (Kapalı Yan)", "Side Carcass Panels (Closed Sides)"),
                                    )
                                    .on_hover_text(tr(
                                        "Kapalı bırakırsanız 2 bağlantı kaydı doğrudan komşu dolaplar arasına atılır",
                                        "Leave unchecked to mount 2 rails directly between neighboring wall cabinets",
                                    ))
                                    .changed()
                                {
                                    changed = true;
                                    undo_key = Some(("cab_hood_sides", tr("Davlumbaz Yan Panelleri Düzenlendi", "Hood Side Panels Edited")));
                                }
                                if ui
                                    .checkbox(
                                        &mut c.hood_config.show_chimney_box,
                                        tr("Ahşap Baca Kapatma Kutusu", "Wood Chimney Enclosure Box"),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                    undo_key = Some(("cab_hood_chimney", tr("Davlumbaz Baca Kutusu Düzenlendi", "Hood Chimney Box Edited")));
                                }
                                ui.add_space(4.0);
                                egui::Frame::new()
                                    .fill(pal.active_bg)
                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(3))
                                    .inner_margin(Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(tr(
                                                "3D görünümde ön ahşap tutamaçlarını sürükleyerek canlı ayarlayabilirsiniz.",
                                                "Drag the front wood fascia handles directly in 3D view for live adjustments.",
                                            ))
                                            .size(10.5)
                                            .color(pal.accent),
                                        );
                                    });
                            }
                        },
                    );
                }

                if c.category == CabinetCategory::Fridge {
                    ui.add_space(6.0);
                    win_group_box(
                        ui,
                        pal,
                        tr("Buzdolabı Kabini & Üst Dolap", "Fridge Housing & Top Cabinet"),
                        |ui| {
                            let max_niche = (c.height - 220.0).max(1500.0);
                            egui::Grid::new("ins_fridge_std_grid")
                                .num_columns(2)
                                .striped(true)
                                .spacing([8.0, 5.0])
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(tr("Buzdolabı Niş Yüksekliği (mm)", "Fridge Niche Height (mm)"))
                                            .color(pal.text_primary),
                                    );
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.fridge_niche_height_mm)
                                            .range(1500.0..=max_niche)
                                            .speed(5.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_fridge_niche", tr("Buzdolabı Niş Yüksekliği Düzenlendi", "Fridge Niche Height Edited"), false);
                                    ui.end_row();

                                    ui.label(
                                        egui::RichText::new(tr("Havalandırma Kanalı (mm)", "Ventilation Gap (mm)"))
                                            .color(pal.text_primary),
                                    );
                                    let min_vent = if c.fridge_full_side_panels { 20.0 } else { 0.0 };
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.fridge_vent_gap_mm)
                                            .range(min_vent..=100.0)
                                            .speed(2.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_fridge_vent", tr("Buzdolabı Havalandırma Kanalı Düzenlendi", "Fridge Vent Gap Edited"), false);
                                    ui.end_row();
                                });
                            ui.add_space(4.0);
                            if ui
                                .checkbox(
                                    &mut c.fridge_full_side_panels,
                                    tr("Tam Boy Yan Dikmeler (Yere Kadar)", "Full-Height Side Panels (To Floor)"),
                                )
                                .on_hover_text(tr(
                                    "Kapalıyken sadece buzdolabı üstü köprü dolap üretilir (yanlarda zaten dikme/duvar varsa ekstra dikme kesmez).",
                                    "When off, generates only the over-fridge bridge box without full-height side panels.",
                                ))
                                .changed()
                            {
                                changed = true;
                                undo_key = Some(("cab_fridge_sides", tr("Buzdolabı Yan Dikme Modu Değiştirildi", "Fridge Side Panel Mode Toggled")));
                            }

                            ui.add_space(5.0);
                            ui.label(
                                egui::RichText::new(tr("Üst Dolap Kapak", "Top Cabinet Door"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                if win_choice_button(
                                    ui,
                                    pal,
                                    tr("Kalkar Kapak", "Lift-Up Door"),
                                    c.fridge_top_door_swing == DoorSwing::Lift,
                                    false,
                                )
                                .clicked()
                                {
                                    c.fridge_top_door_swing = DoorSwing::Lift;
                                    c.door_swing = DoorSwing::Lift;
                                    c.door_count = 1;
                                    changed = true;
                                    undo_key = Some(("cab_fridge_top_swing", tr("Üst Dolap Kapak Tipi Düzenlendi", "Top Cabinet Door Edited")));
                                }
                                if win_choice_button(
                                    ui,
                                    pal,
                                    tr("Çift Kapak", "Double Door"),
                                    c.fridge_top_door_swing == DoorSwing::Double,
                                    false,
                                )
                                .clicked()
                                {
                                    c.fridge_top_door_swing = DoorSwing::Double;
                                    c.door_swing = DoorSwing::Double;
                                    c.door_count = 2;
                                    changed = true;
                                    undo_key = Some(("cab_fridge_top_swing", tr("Üst Dolap Kapak Tipi Düzenlendi", "Top Cabinet Door Edited")));
                                }
                            });
                        },
                    );
                }

                if c.category == CabinetCategory::OvenTall {
                    ui.add_space(6.0);
                    win_group_box(
                        ui,
                        pal,
                        tr("Ankastre Fırın & Mikrodalga Kulesi", "Oven & Microwave Tower"),
                        |ui| {
                            egui::Grid::new("ins_oven_tall_grid")
                                .num_columns(2)
                                .striped(true)
                                .spacing([8.0, 5.0])
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(tr("Alt Bölge Yüksekliği (mm)", "Lower Section Height (mm)"))
                                            .color(pal.text_primary),
                                    );
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.oven_base_height_mm)
                                            .range(450.0..=900.0)
                                            .speed(5.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_oven_base_h", tr("Fırın Alt Bölge Yüksekliği Düzenlendi", "Oven Lower Height Edited"), false);
                                    ui.end_row();
                                });
                            ui.add_space(5.0);
                            if ui
                                .checkbox(
                                    &mut c.has_microwave_niche,
                                    tr("Mikrodalga Nişi (380mm) Ekle", "Add Microwave Niche (380mm)"),
                                )
                                .changed()
                            {
                                changed = true;
                                undo_key = Some(("cab_oven_mw", tr("Mikrodalga Nişi Düzenlendi", "Microwave Niche Edited")));
                            }
                        },
                    );
                }

                if c.category == CabinetCategory::Dishwasher {
                    ui.add_space(6.0);
                    win_group_box(
                        ui,
                        pal,
                        tr("Ankastre Bulaşık Makinesi", "Built-In Dishwasher"),
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                if win_choice_button(
                                    ui,
                                    pal,
                                    tr("Tam Ankastre (Gizli Ön Panel)", "Fully Integrated (Hidden Panel)"),
                                    c.dishwasher_fully_integrated,
                                    false,
                                )
                                .clicked()
                                {
                                    c.dishwasher_fully_integrated = true;
                                    changed = true;
                                    undo_key = Some(("cab_dw_integ", tr("Bulaşık Makinesi Tipi Düzenlendi", "Dishwasher Type Edited")));
                                }
                                if win_choice_button(
                                    ui,
                                    pal,
                                    tr("Yarı Ankastre (Üst İnox Panel)", "Semi-Integrated (Top Inox Panel)"),
                                    !c.dishwasher_fully_integrated,
                                    false,
                                )
                                .clicked()
                                {
                                    c.dishwasher_fully_integrated = false;
                                    changed = true;
                                    undo_key = Some(("cab_dw_integ", tr("Bulaşık Makinesi Tipi Düzenlendi", "Dishwasher Type Edited")));
                                }
                            });
                        },
                    );
                }

                if c.category == CabinetCategory::Sink {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Evye Altı İmalat", "Sink Base Manufacturing"), |ui| {
                        if ui
                            .checkbox(
                                &mut c.sink_plumbing_open_back,
                                tr("Tesisat İçin Açık Arkalık", "Open Back for Plumbing"),
                            )
                            .changed()
                        {
                            changed = true;
                            undo_key = Some(("cab_sink_back", tr("Evye Açık Arkalık Düzenlendi", "Sink Open Back Edited")));
                        }
                        if ui
                            .checkbox(
                                &mut c.sink_alu_tray,
                                tr("Alüminyum Taban Koruyucu", "Aluminum Drip Tray"),
                            )
                            .changed()
                        {
                            changed = true;
                            undo_key = Some(("cab_sink_alu", tr("Alüminyum Taban Koruyucu Düzenlendi", "Aluminum Tray Edited")));
                        }
                    });
                }

                if c.category == CabinetCategory::BlindCornerBase {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Kör Köşe Yönü", "Blind Corner Side"), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("Kör Taraf:", "Blind Side:"))
                                    .size(11.0)
                                    .color(pal.text_primary),
                            );
                            if win_choice_button(ui, pal, tr("Sağ", "Right"), c.blind_corner_side_right, false).clicked() {
                                c.blind_corner_side_right = true;
                                changed = true;
                                undo_key = Some(("cab_blind_side", tr("Kör Köşe Yönü Düzenlendi", "Blind Corner Side Edited")));
                            }
                            if win_choice_button(ui, pal, tr("Sol", "Left"), !c.blind_corner_side_right, false).clicked() {
                                c.blind_corner_side_right = false;
                                changed = true;
                                undo_key = Some(("cab_blind_side", tr("Kör Köşe Yönü Düzenlendi", "Blind Corner Side Edited")));
                            }
                        });
                    });
                }

                if !c.category.is_wall_hung() {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Baza & Ayak", "Plinth & Legs"), |ui| {
                        ui.label(
                            egui::RichText::new(tr("Alt Destek", "Base Support"))
                                .size(11.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for bs in BaseSupportMode::ALL {
                                let short_lbl = match bs {
                                    BaseSupportMode::ContinuousPlinth => tr("Birleşik Baza", "Joined Plinth"),
                                    BaseSupportMode::PlinthBoard => tr("Tekil Baza", "Single Plinth"),
                                    BaseSupportMode::VisibleLegs => tr("Görünür Ayak", "Visible Legs"),
                                    BaseSupportMode::None => tr("Ayaksız", "None"),
                                };
                                if win_choice_button(ui, pal, short_lbl, c.base_support == bs, false)
                                    .on_hover_text(bs.label())
                                    .clicked()
                                {
                                    let prev = c.base_support;
                                    c.base_support = bs;
                                    if bs == BaseSupportMode::None {
                                        c.plinth_height = 0.0;
                                    } else if (prev == BaseSupportMode::None || c.plinth_height <= 0.1)
                                        && c.plinth_height <= 0.1
                                    {
                                        c.plinth_height = 100.0;
                                    }
                                    changed = true;
                                    undo_key = Some(("cab_base_support", tr("Alt Destek Tipi Düzenlendi", "Base Support Edited")));
                                }
                            }
                        });
                        ui.add_space(5.0);
                        egui::Grid::new("ins_base_support_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Baza / Ayak Yüksekliği (mm)", "Plinth / Leg Height (mm)"))
                                        .color(pal.text_primary),
                                );
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.plinth_height)
                                        .range(0.0..=250.0)
                                        .speed(5.0)
                                        .suffix(" mm"),
                                );
                                mark_drag!(&r, "cab_plinth", tr("Baza / Ayak Yüksekliği Düzenlendi", "Plinth Height Edited"), false);
                                ui.end_row();

                                if c.base_support == BaseSupportMode::VisibleLegs {
                                    ui.label(egui::RichText::new(tr("Ayak Tipi", "Leg Style")).color(pal.text_primary));
                                    egui::ComboBox::from_id_salt("ins_leg_style")
                                        .width(ui.available_width().min(165.0))
                                        .selected_text(c.leg_style.label())
                                        .show_ui(ui, |ui| {
                                            for ls in LegStyle::ALL {
                                                if ui.selectable_value(&mut c.leg_style, ls, ls.label()).changed() {
                                                    changed = true;
                                                    undo_key = Some(("cab_leg_style", tr("Ayak Tipi Düzenlendi", "Leg Style Edited")));
                                                }
                                            }
                                        });
                                    ui.end_row();
                                }
                            });
                    });
                }

                if supports_upper_crown(c.category) {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Üst Taç & Işık Bandı", "Crown & Light Rail"), |ui| {
                        egui::Grid::new("ins_crown_light_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(tr("Üst Taç Profili", "Crown Molding")).color(pal.text_primary));
                                egui::ComboBox::from_id_salt("ins_crown_mode")
                                    .width(ui.available_width().min(165.0))
                                    .selected_text(c.crown_mode.label())
                                    .show_ui(ui, |ui| {
                                        for tm in TrimJoinMode::ALL {
                                            if ui.selectable_value(&mut c.crown_mode, tm, tm.label()).changed() {
                                                changed = true;
                                                undo_key = Some(("cab_crown_mode", tr("Üst Taç Profili Düzenlendi", "Crown Molding Edited")));
                                            }
                                        }
                                    });
                                ui.end_row();

                                if c.crown_mode != TrimJoinMode::None {
                                    ui.label(egui::RichText::new(tr("Taç Yüksekliği (mm)", "Crown Height (mm)")).color(pal.text_primary));
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.crown_height_mm)
                                            .range(30.0..=120.0)
                                            .speed(5.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_crown_h", tr("Taç Yüksekliği Düzenlendi", "Crown Height Edited"), false);
                                    ui.end_row();
                                }

                                if c.category.is_wall_hung() {
                                    ui.label(egui::RichText::new(tr("Alt Işık Bandı", "Light Rail")).color(pal.text_primary));
                                    egui::ComboBox::from_id_salt("ins_light_rail_mode")
                                        .width(ui.available_width().min(165.0))
                                        .selected_text(c.light_rail_mode.label())
                                        .show_ui(ui, |ui| {
                                            for tm in TrimJoinMode::ALL {
                                                if ui
                                                    .selectable_value(&mut c.light_rail_mode, tm, tm.label())
                                                    .changed()
                                                {
                                                    changed = true;
                                                    undo_key = Some((
                                                        "cab_light_rail_mode",
                                                        tr("Alt Işık Bandı Düzenlendi", "Light Rail Edited"),
                                                    ));
                                                }
                                            }
                                        });
                                    ui.end_row();
                                }
                            });
                    });
                }

                ui.add_space(6.0);

                win_group_box(ui, pal, tr("Konum & Yön", "Position & Rotation"), |ui| {
                    egui::Grid::new("ins_pos_grid")
                        .num_columns(4)
                        .striped(true)
                        .spacing([6.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("X").color(pal.text_muted));
                            let r = ui.add(egui::DragValue::new(&mut c.x).speed(10.0));
                            mark_drag!(&r, "cab_x", tr("Konum X Düzenlendi", "Position X Edited"), true);
                            ui.label(egui::RichText::new(tr("Y (Kot)", "Y (Elev)")).color(pal.text_muted));
                            let r = ui.add(egui::DragValue::new(&mut c.y).range(0.0..=2600.0).speed(10.0));
                            mark_drag!(&r, "cab_y", tr("Konum Y Düzenlendi", "Position Y Edited"), true);
                            ui.end_row();
                            ui.label(egui::RichText::new("Z").color(pal.text_muted));
                            let r = ui.add(egui::DragValue::new(&mut c.z).speed(10.0));
                            mark_drag!(&r, "cab_z", tr("Konum Z Düzenlendi", "Position Z Edited"), true);
                            ui.label(egui::RichText::new(tr("Açı (°)", "Rot (°)")).color(pal.text_muted));
                            if c.rotation_y.abs() < 0.05 {
                                c.rotation_y = 0.0;
                            }
                            let r = ui.add(
                                egui::DragValue::new(&mut c.rotation_y)
                                    .speed(5.0)
                                    .custom_formatter(|v, _| {
                                        let deg = if v.abs() < 0.05 { 0.0 } else { v };
                                        format!("{:.0}°", deg)
                                    })
                                    .custom_parser(|s| {
                                        s.trim()
                                            .trim_end_matches('°')
                                            .trim()
                                            .parse::<f64>()
                                            .ok()
                                    }),
                            );
                            if c.rotation_y.abs() < 0.05 {
                                c.rotation_y = 0.0;
                            }
                            mark_drag!(&r, "cab_rot", tr("Açı Düzenlendi", "Rotation Edited"), false);
                            ui.end_row();
                        });
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for deg in [0.0_f32, 90.0, 180.0, 270.0] {
                            let norm = ((c.rotation_y % 360.0) + 360.0) % 360.0;
                            let active = (norm - deg).abs() < 1.0;
                            if win_choice_button(ui, pal, &format!("{:.0}°", deg), active, false).clicked() {
                                c.rotation_y = deg;
                                changed = true;
                                undo_key = Some(("cab_rot_preset", tr("Açı Seçildi", "Rotation Preset Selected")));
                            }
                        }
                    });
                });

                if c.category == CabinetCategory::Island {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Mutfak Adası Parametreleri", "Kitchen Island Parameters"), |ui| {
                        egui::Grid::new("ins_island_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Bar Oturma Çıkıntısı (mm)", "Bar Overhang (mm)"))
                                        .color(pal.text_primary),
                                );
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.bar_overhang_mm)
                                        .range(0.0..=450.0)
                                        .speed(10.0)
                                        .suffix(" mm"),
                                );
                                mark_drag!(&r, "cab_bar_overhang", tr("Bar Oturma Çıkıntısı Düzenlendi", "Bar Overhang Edited"), false);
                                ui.end_row();

                                ui.label(
                                    egui::RichText::new(tr("Açık Masa Kanadı (mm)", "Open Table Wing (mm)"))
                                        .color(pal.text_primary),
                                );
                                let max_wing = (c.width - 450.0).max(0.0);
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.island_open_wing_mm)
                                        .range(0.0..=max_wing)
                                        .speed(10.0)
                                        .suffix(" mm"),
                                );
                                mark_drag!(&r, "cab_island_wing", tr("Ada Açık Masa Kanadı Düzenlendi", "Island Open Wing Edited"), false);
                                ui.end_row();
                            });
                        if c.island_open_wing_mm >= 200.0 {
                            ui.add_space(4.0);
                            if ui
                                .checkbox(
                                    &mut c.island_open_wing_left,
                                    tr("Açık Masa Kanadı Sol Tarafta", "Open Table Wing on Left"),
                                )
                                .changed()
                            {
                                changed = true;
                                undo_key = Some(("cab_island_wing_side", tr("Ada Masa Kanat Yönü Değiştirildi", "Island Wing Side Toggled")));
                            }
                        }
                        ui.add_space(5.0);
                        if ui
                            .checkbox(
                                &mut c.waterfall_sides,
                                tr("45° Şelale Yan Tezgah", "45° Waterfall Sides"),
                            )
                            .on_hover_text(tr(
                                "Adanın sol ve sağ yanlarına 45° gönye birleşimli şelale tezgah panelleri + gönye cıvata ekler",
                                "Adds 45° mitered waterfall countertop side panels + miter bolts on both island ends",
                            ))
                            .changed()
                        {
                            changed = true;
                            undo_key = Some((
                                "cab_waterfall_sides",
                                tr("45° Şelale Yan Tezgah Değiştirildi", "45° Waterfall Sides Toggled"),
                            ));
                        }
                        if ui
                            .checkbox(
                                &mut c.island_back_to_back,
                                tr("Çift Yönlü (Arka Dolaplı)", "Back-to-Back Rear Doors"),
                            )
                            .on_hover_text(tr(
                                "Adanın arka yüzüne orta bölme dikmesi ve çift yönlü arka kapaklar ekler",
                                "Adds a center divider panel and rear-facing doors on the back side of the island",
                            ))
                            .changed()
                        {
                            changed = true;
                            undo_key = Some((
                                "cab_island_b2b",
                                tr("Çift Yönlü Ada Değiştirildi", "Back-to-Back Island Toggled"),
                            ));
                        }
                        if ui
                            .checkbox(
                                &mut c.bar_overhang_bracing,
                                tr("Bar Çıkıntı Destek Konsolu", "Overhang Steel Bracing"),
                            )
                            .on_hover_text(tr(
                                "250 mm ve üzeri bar çıkıntılarında gizli çelik destek konsolları üretir ve BOM'a ekler",
                                "Adds concealed cantilever steel support brackets to 3D & BOM when overhang >= 250 mm",
                            ))
                            .changed()
                        {
                            changed = true;
                            undo_key = Some((
                                "cab_bar_bracing",
                                tr("Bar Destek Konsolu Değiştirildi", "Overhang Steel Bracing Toggled"),
                            ));
                        }
                        ui.add_space(5.0);
                        ui.label(
                            egui::RichText::new(tr("Ada Yüksekliği (mm):", "Island Height (mm):"))
                                .size(10.5)
                                .color(pal.text_muted),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for h in [770.0_f32, 820.0, 900.0] {
                                let active = (c.height - h).abs() < 1.0;
                                if win_choice_button(ui, pal, &format!("{:.0} mm", h), active, false).clicked() {
                                    c.height = h;
                                    changed = true;
                                    undo_key = Some(("cab_island_height", tr("Ada Yüksekliği Seçildi", "Island Height Selected")));
                                }
                            }
                        });
                    });
                }
                if c.category.is_l_corner() {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Parametrik Köşe Geometrisi", "Parametric Corner Geometry"), |ui| {
                        egui::Grid::new("ins_corner_geom_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(tr("Köşe Açısı (°)", "Corner Angle (°)")).color(pal.text_primary));
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.corner_angle_deg)
                                        .range(45.0..=175.0)
                                        .speed(1.0)
                                        .max_decimals(1)
                                        .suffix("°"),
                                );
                                mark_drag!(&r, "cab_corner_angle", tr("Köşe Açısı Düzenlendi", "Corner Angle Edited"), false);
                                ui.end_row();

                                ui.label(egui::RichText::new(tr("Kol B Genişliği (mm)", "Arm B Width (mm)")).color(pal.text_primary));
                                let r = ui.add(
                                    egui::DragValue::new(&mut c.corner_width_b)
                                        .range(400.0..=1800.0)
                                        .speed(10.0)
                                        .suffix(" mm"),
                                );
                                mark_drag!(&r, "cab_corner_b", tr("L-Köşe Kol B Genişliği Düzenlendi", "Corner Arm B Width Edited"), false);
                                ui.end_row();

                                ui.label(egui::RichText::new(tr("Kol B Derinliği (mm)", "Arm B Depth (mm)")).color(pal.text_primary));
                                let mut eff_db = if c.corner_depth_b > 100.0 {
                                    c.corner_depth_b
                                } else {
                                    c.depth
                                };
                                let r = ui.add(
                                    egui::DragValue::new(&mut eff_db)
                                        .range(250.0..=1000.0)
                                        .speed(10.0)
                                        .suffix(" mm"),
                                );
                                if r.changed() {
                                    c.corner_depth_b = eff_db;
                                }
                                mark_drag!(&r, "cab_corner_db", tr("L-Köşe Kol B Derinliği Düzenlendi", "Corner Arm B Depth Edited"), false);
                                ui.end_row();
                            });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                            for ang in [60.0_f32, 90.0, 120.0, 135.0, 150.0] {
                                let active = (c.corner_angle_deg - ang).abs() < 0.6;
                                if win_choice_button(ui, pal, &format!("{:.0}°", ang), active, false).clicked() {
                                    c.corner_angle_deg = ang;
                                    changed = true;
                                    undo_key = Some(("cab_corner_angle", tr("Köşe Açısı Seçildi", "Corner Angle Selected")));
                                }
                            }
                        });

                        ui.add_space(4.0);
                        if ui
                            .checkbox(
                                &mut c.corner_diagonal_front,
                                tr("Çapraz Ön Kapak (45° / Düz Kesim)", "Diagonal Front Door (45° Cut)"),
                            )
                            .changed()
                        {
                            changed = true;
                            undo_key = Some(("cab_corner_diag", tr("Çapraz Ön Kapak Değiştirildi", "Diagonal Front Toggled")));
                        }
                    });
                }
                if matches!(
                    c.category,
                    CabinetCategory::Wardrobe
                        | CabinetCategory::HingedWardrobe
                        | CabinetCategory::CornerWardrobe
                        | CabinetCategory::DressingOpen
                        | CabinetCategory::ShoeWardrobe
                        | CabinetCategory::SlopedWardrobe
                ) {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Gardırop / Raydolap İç Düzeni", "Wardrobe Interior"), |ui| {
                        egui::Grid::new("ins_wardrobe_inner_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 5.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(tr("İç Bölme (1..6)", "Sections (1..6)")).color(pal.text_primary));
                                if int_stepper(ui, pal, &mut c.section_count, 1, 6) {
                                    changed = true;
                                    undo_key = Some(("cab_sections", tr("İç Bölme Sayısı Düzenlendi", "Section Count Edited")));
                                }
                                ui.end_row();
                                ui.label(egui::RichText::new(tr("İç Çekmece (0..6)", "Inner Drawers (0..6)")).color(pal.text_primary));
                                if int_stepper(ui, pal, &mut c.inner_drawer_count, 0, 6) {
                                    changed = true;
                                    undo_key = Some(("cab_inner_drw", tr("İç Çekmece Düzenlendi", "Inner Drawers Edited")));
                                }
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        if ui
                            .checkbox(&mut c.has_hanging_rod, tr("Askı Borusu Ekle", "Include Hanging Rod"))
                            .changed()
                        {
                            changed = true;
                            undo_key = Some(("cab_rod", tr("Askı Borusu Düzenlendi", "Hanging Rod Toggled")));
                        }
                    });
                }
                if c.category == CabinetCategory::SlopedWardrobe {
                    ui.add_space(6.0);
                    win_group_box(ui, pal, tr("Eğimli Tavan", "Sloped Ceiling"), |ui| {
                        let r = ui.add(
                            egui::DragValue::new(&mut c.slope_end_height)
                                .range(400.0..=2400.0)
                                .prefix(tr("Alçak Kot: ", "Low Side: "))
                                .suffix(" mm"),
                        );
                        mark_drag!(&r, "cab_slope", tr("Eğimli Tavan Kotu Düzenlendi", "Slope End Height Edited"), false);
                    });
                }
            }
            1 => {
                // KAPAK & RAF TAB
                win_group_box(ui, pal, tr("Kapaklar", "Doors"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Kapak Sayısı", "Door Count")).color(pal.text_primary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if int_stepper(ui, pal, &mut c.door_count, 0, 6) {
                                c.per_door_swings.clear();
                                changed = true;
                                undo_key = Some(("cab_doors", tr("Kapak Sayısı Düzenlendi", "Door Count Edited")));
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for n in 0..=6 {
                            let active = c.door_count == n;
                            let btn = egui::Button::new(
                                egui::RichText::new(format!("{}", n))
                                    .size(11.0)
                                    .strong()
                                    .color(if active { pal.text_on_accent } else { pal.text_primary }),
                            )
                            .fill(if active { pal.accent } else { pal.btn_bg })
                            .stroke(Stroke::new(1.0_f32, if active { pal.accent } else { pal.border }))
                            .corner_radius(CornerRadius::same(3))
                            .min_size(Vec2::new(28.0, 22.0));
                            if ui.add(btn).clicked() {
                                c.door_count = n;
                                c.per_door_swings.clear();
                                changed = true;
                                undo_key = Some(("cab_doors", tr("Kapak Sayısı Düzenlendi", "Door Count Edited")));
                            }
                        }
                    });

                    ui.add_space(6.0);
                    egui::Grid::new("ins_doors_grid")
                        .num_columns(2)
                        .striped(true)
                        .spacing([8.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(tr("Kapak Profili", "Door Profile")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_profile")
                                .width(ui.available_width().min(165.0))
                                .selected_text(c.door_profile.label())
                                .show_ui(ui, |ui| {
                                    for pr in DoorProfile::ALL {
                                        if ui.selectable_value(&mut c.door_profile, pr, pr.label()).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_profile", tr("Kapak Profili Düzenlendi", "Door Profile Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new(tr("Kapak Stili", "Door Style")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_door_style")
                                .width(ui.available_width().min(165.0))
                                .selected_text(door_style_label(c.door_style))
                                .show_ui(ui, |ui| {
                                    for ds in [DoorStyle::Overlay, DoorStyle::Inset, DoorStyle::Sliding] {
                                        if ui.selectable_value(&mut c.door_style, ds, door_style_label(ds)).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_door_style", tr("Kapak Stili Düzenlendi", "Door Style Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new(tr("Açılış Yönü", "Door Swing")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_door_swing")
                                .width(ui.available_width().min(165.0))
                                .selected_text(door_swing_label(c.door_swing))
                                .show_ui(ui, |ui| {
                                    for sw in [DoorSwing::Double, DoorSwing::Left, DoorSwing::Right, DoorSwing::Lift, DoorSwing::Sliding] {
                                        if ui.selectable_value(&mut c.door_swing, sw, door_swing_label(sw)).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_swing", tr("Kapak Açılış Yönü Düzenlendi", "Door Swing Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new(tr("Kulp Tipi", "Handle Style")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_handle")
                                .width(ui.available_width().min(165.0))
                                .selected_text(c.handle_style.label())
                                .show_ui(ui, |ui| {
                                    for hs in HandleStyle::ALL {
                                        if ui.selectable_value(&mut c.handle_style, hs, hs.label()).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_handle", tr("Kulp Tipi Düzenlendi", "Handle Style Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            if c.handle_style == HandleStyle::Gola || c.door_profile == DoorProfile::Gola {
                                ui.label(egui::RichText::new(tr("Gola Sistemi", "Gola System")).color(pal.text_primary));
                                egui::ComboBox::from_id_salt("ins_gola_mode")
                                    .width(ui.available_width().min(165.0))
                                    .selected_text(c.gola_mode.label())
                                    .show_ui(ui, |ui| {
                                        for gm in GolaSystemMode::ALL {
                                            if ui.selectable_value(&mut c.gola_mode, gm, gm.label()).changed() {
                                                changed = true;
                                                undo_key = Some(("cab_gola_mode", tr("Gola Sistemi Değiştirildi", "Gola System Changed")));
                                            }
                                        }
                                    });
                                ui.end_row();

                                if c.gola_mode == GolaSystemMode::WoodOverhang {
                                    ui.label(egui::RichText::new(tr("Ahşap Gola Çıkıntısı", "Wood Gola Overhang")).color(pal.text_primary));
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.gola_overhang_mm)
                                            .range(0.0..=40.0)
                                            .speed(1.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_gola_oh", tr("Ahşap Gola Çıkıntısı Düzenlendi", "Wood Gola Overhang Edited"), false);
                                    ui.end_row();
                                }
                            }
                        });

                    if c.door_style == DoorStyle::Sliding || c.door_swing == DoorSwing::Sliding {
                        ui.add_space(5.0);
                        if ui
                            .checkbox(
                                &mut c.sliding_mirror_panel,
                                tr("Ayna / Cam Bölme", "Mirror / Glass Insert"),
                            )
                            .on_hover_text(tr(
                                "Sürgü kapaklara 4mm ayna / cam dekoratif bölme ekler ve kesim/BOM listesine işler",
                                "Adds decorative 4mm mirror / glass insert panels onto sliding doors and BOM",
                            ))
                            .changed()
                        {
                            changed = true;
                            undo_key = Some((
                                "cab_sliding_mirror",
                                tr("Sürgü Ayna / Cam Bölme Değiştirildi", "Sliding Mirror / Glass Insert Toggled"),
                            ));
                        }
                    }
                });

                ui.add_space(6.0);

                // Raflar & Cam Raf GroupBox
                win_group_box(ui, pal, tr("Raflar & Cam Raf", "Shelves & Glass Shelf"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Raf Sayısı", "Shelf Count")).color(pal.text_primary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if int_stepper(ui, pal, &mut c.shelf_count, 0, 12) {
                                changed = true;
                                undo_key = Some(("cab_shelves", tr("Raf Sayısı Düzenlendi", "Shelf Count Edited")));
                            }
                        });
                    });
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Raf Tipi", "Shelf Type")).color(pal.text_primary));
                        egui::ComboBox::from_id_salt("ins_shelf_mode")
                            .width(ui.available_width().min(195.0))
                            .selected_text(c.shelf_mode.label())
                            .show_ui(ui, |ui| {
                                for sm in ShelfMaterialMode::ALL {
                                    if ui.selectable_value(&mut c.shelf_mode, sm, sm.label()).changed() {
                                        changed = true;
                                        undo_key = Some(("cab_shelf_mode", tr("Raf Tipi Düzenlendi", "Shelf Type Edited")));
                                    }
                                }
                            });
                    });
                    ui.add_space(5.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (sm, lbl) in [
                            (ShelfMaterialMode::Body, tr("Gövde", "Body")),
                            (ShelfMaterialMode::Front, tr("Kapak", "Front")),
                            (ShelfMaterialMode::ClearGlass, tr("Şeffaf Cam", "Clear Glass")),
                            (ShelfMaterialMode::SmokedGlass, tr("Füme Cam", "Smoked Glass")),
                        ] {
                            let active = c.shelf_mode == sm;
                            let is_glass = matches!(sm, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass);
                            if win_choice_button(ui, pal, lbl, active, is_glass).clicked() {
                                c.shelf_mode = sm;
                                changed = true;
                                undo_key = Some(("cab_shelf_mode", tr("Raf Tipi Düzenlendi", "Shelf Type Edited")));
                            }
                        }
                    });

                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(tr("Raf Kalınlığı", "Shelf Thick.")).color(pal.text_primary));
                        let r = ui
                            .add(
                                egui::DragValue::new(&mut c.shelf_thickness)
                                    .range(0.0..=40.0)
                                    .speed(1.0)
                                    .suffix(" mm"),
                            )
                            .on_hover_text(tr(
                                "0 = Otomatik (Cam 6mm, Ahşap gövde kalınlığı)",
                                "0 = Auto (Glass 6mm, Wood matches body thickness)",
                            ));
                        mark_drag!(&r, "cab_shelf_thick", tr("Raf Kalınlığı Düzenlendi", "Shelf Thickness Edited"), false);
                        if c.shelf_thickness <= 0.1 {
                            let auto_mm = if matches!(c.shelf_mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass) {
                                tr("Oto: 6mm", "Auto: 6mm")
                            } else {
                                tr("Oto: Gövde", "Auto: Body")
                            };
                            ui.label(egui::RichText::new(auto_mm).size(11.0).color(pal.text_muted));
                        }
                    });

                    if c.shelf_mode == ShelfMaterialMode::Custom {
                        if c.shelf_material_id.is_empty() {
                            c.shelf_material_id = c.body_material_id.clone();
                            changed = true;
                        }
                        ui.add_space(4.0);
                        if render_material_swatch_combo(
                            ui,
                            pal,
                            "ins_shelf_custom_sw",
                            tr("Raf Malz.", "Shelf Mat."),
                            &mut c.shelf_material_id,
                            &mats,
                        ) {
                            changed = true;
                            undo_key = Some(("cab_shelf_mat", tr("Raf Malzemesi Düzenlendi", "Shelf Material Edited")));
                        }
                    }
                });

                ui.add_space(6.0);

                // Çekmece & İç Bölmeler GroupBox
                win_group_box(ui, pal, tr("Çekmece & İç Bölmeler", "Drawers & Sections"), |ui| {
                    egui::Grid::new("ins_drw_sec_grid")
                        .num_columns(2)
                        .striped(true)
                        .spacing([8.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(tr("Çekmece (0..8)", "Drawers (0..8)")).color(pal.text_primary));
                            if int_stepper(ui, pal, &mut c.drawer_count, 0, 8) {
                                changed = true;
                                undo_key = Some(("cab_drawers", tr("Çekmece Sayısı Düzenlendi", "Drawer Count Edited")));
                            }
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("İç Bölme (1..6)", "Sections (1..6)")).color(pal.text_primary));
                            if int_stepper(ui, pal, &mut c.section_count, 1, 6) {
                                changed = true;
                                undo_key = Some(("cab_sections", tr("İç Bölme Sayısı Düzenlendi", "Section Count Edited")));
                            }
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("İç Çekmece (0..6)", "Inner Drawers (0..6)")).color(pal.text_primary));
                            if int_stepper(ui, pal, &mut c.inner_drawer_count, 0, 6) {
                                changed = true;
                                undo_key = Some(("cab_inner_drw", tr("İç Çekmece Düzenlendi", "Inner Drawers Edited")));
                            }
                            ui.end_row();
                            if c.drawer_count > 0 || c.inner_drawer_count > 0 {
                                ui.label(
                                    egui::RichText::new(tr("Çekmece Kasası", "Drawer Box"))
                                        .color(pal.text_primary),
                                );
                                egui::ComboBox::from_id_salt("ins_drawer_box_sys")
                                    .width(ui.available_width().min(168.0))
                                    .selected_text(c.drawer_box_system.label())
                                    .show_ui(ui, |ui| {
                                        for dbs in DrawerBoxSystem::ALL {
                                            if ui
                                                .selectable_value(&mut c.drawer_box_system, dbs, dbs.label())
                                                .changed()
                                            {
                                                changed = true;
                                                undo_key = Some((
                                                    "cab_drawer_box_sys",
                                                    tr("Çekmece Kasası Değiştirildi", "Drawer Box System Changed"),
                                                ));
                                            }
                                        }
                                    });
                                ui.end_row();
                            }
                        });
                    ui.add_space(4.0);
                    if ui
                        .checkbox(&mut c.has_hanging_rod, tr("Askı Borusu Ekle", "Include Hanging Rod"))
                        .changed()
                    {
                        changed = true;
                        undo_key = Some(("cab_rod", tr("Askı Borusu Düzenlendi", "Hanging Rod Toggled")));
                    }
                });
            }
            2 => {
                // GÖVDE & YAN TAB
                win_group_box(
                    ui,
                    pal,
                    tr("Sol / Sağ Yan Kapamalar (Yan Kapaklar)", "Left / Right End Panels"),
                    |ui| {
                        ui.label(
                            egui::RichText::new(tr(
                                "Dolabın görünür yan yüzeylerine dekoratif yan kapama paneli ekleyin (kesim listesi + 4 kenar PVC dahil).",
                                "Add decorative end panels to exposed cabinet sides (included in cutlist + 4-edge PVC).",
                            ))
                            .size(11.0)
                            .color(pal.text_muted),
                        );
                        ui.add_space(6.0);

                        egui::Grid::new("ins_end_panels_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([8.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(tr("Sol Yan Kapama", "Left End Panel")).strong().color(pal.text_primary));
                                egui::ComboBox::from_id_salt("ins_left_ep")
                                    .width(ui.available_width().min(170.0))
                                    .selected_text(c.left_end_panel.label())
                                    .show_ui(ui, |ui| {
                                        for ep in EndPanelMode::ALL {
                                            if ui.selectable_value(&mut c.left_end_panel, ep, ep.label()).changed() {
                                                changed = true;
                                                undo_key = Some(("cab_ep", tr("Yan Kapama Düzenlendi", "End Panel Edited")));
                                            }
                                        }
                                    });
                                ui.end_row();

                                ui.label(egui::RichText::new(tr("Sağ Yan Kapama", "Right End Panel")).strong().color(pal.text_primary));
                                egui::ComboBox::from_id_salt("ins_right_ep")
                                    .width(ui.available_width().min(170.0))
                                    .selected_text(c.right_end_panel.label())
                                    .show_ui(ui, |ui| {
                                        for ep in EndPanelMode::ALL {
                                            if ui.selectable_value(&mut c.right_end_panel, ep, ep.label()).changed() {
                                                changed = true;
                                                undo_key = Some(("cab_ep", tr("Yan Kapama Düzenlendi", "End Panel Edited")));
                                            }
                                        }
                                    });
                                ui.end_row();
                            });

                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tr("Her İki Yana Kapama", "Both End Panels"))
                                            .size(11.0)
                                            .strong()
                                            .color(pal.text_on_accent),
                                    )
                                    .fill(pal.accent)
                                    .stroke(Stroke::new(1.0_f32, pal.accent))
                                    .corner_radius(CornerRadius::same(3)),
                                )
                                .clicked()
                            {
                                c.left_end_panel = EndPanelMode::FrontMatch;
                                c.right_end_panel = EndPanelMode::FrontMatch;
                                changed = true;
                                undo_key = Some(("cab_ep", tr("Yan Kapama Düzenlendi", "End Panel Edited")));
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tr("Yere Kadar (İki Yan)", "Full-to-Floor (Both)"))
                                            .size(11.0)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.btn_bg)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(3)),
                                )
                                .clicked()
                            {
                                c.left_end_panel = EndPanelMode::FullToFloor;
                                c.right_end_panel = EndPanelMode::FullToFloor;
                                changed = true;
                                undo_key = Some(("cab_ep", tr("Yan Kapama Düzenlendi", "End Panel Edited")));
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tr("Yan Kapamaları Kaldır", "Clear End Panels"))
                                            .size(11.0)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.btn_bg)
                                    .stroke(Stroke::new(1.0_f32, pal.border))
                                    .corner_radius(CornerRadius::same(3)),
                                )
                                .clicked()
                            {
                                c.left_end_panel = EndPanelMode::None;
                                c.right_end_panel = EndPanelMode::None;
                                changed = true;
                                undo_key = Some(("cab_ep", tr("Yan Kapama Kaldırıldı", "End Panels Cleared")));
                            }
                        });

                        ui.add_space(5.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {} [{}] · {} [{}]",
                                tr("Aktif", "Active"),
                                tr("Sol", "Left"),
                                end_panel_short_badge(c.left_end_panel),
                                tr("Sağ", "Right"),
                                end_panel_short_badge(c.right_end_panel)
                            ))
                            .size(11.0)
                            .strong()
                            .color(pal.accent),
                        );
                    },
                );

                ui.add_space(6.0);

                win_group_box(ui, pal, tr("Üst Tabla & Arkalık", "Top Panel & Back"), |ui| {
                    egui::Grid::new("ins_carcass_grid")
                        .num_columns(2)
                        .striped(true)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(tr("Üst Tabla", "Top Panel")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_top_mode")
                                .width(ui.available_width().min(175.0))
                                .selected_text(c.top_panel_mode.label())
                                .show_ui(ui, |ui| {
                                    for tm in TopPanelMode::ALL {
                                        if ui.selectable_value(&mut c.top_panel_mode, tm, tm.label()).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_top", tr("Üst Tabla Düzenlendi", "Top Panel Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new(tr("Arkalık", "Back Panel")).color(pal.text_primary));
                            egui::ComboBox::from_id_salt("ins_back_type")
                                .width(ui.available_width().min(175.0))
                                .selected_text(c.back_type.label())
                                .show_ui(ui, |ui| {
                                    for bt in BackType::ALL {
                                        if ui.selectable_value(&mut c.back_type, bt, bt.label()).changed() {
                                            changed = true;
                                            undo_key = Some(("cab_back", tr("Arkalık Tipi Düzenlendi", "Back Panel Edited")));
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new(tr("Gövde Kalınlığı", "Board Thickness")).color(pal.text_primary));
                            let r = ui.add(
                                egui::DragValue::new(&mut c.board_thickness)
                                    .range(12.0..=36.0)
                                    .speed(1.0)
                                    .suffix(" mm"),
                            );
                            mark_drag!(&r, "cab_board_thick", tr("Gövde Kalınlığı Düzenlendi", "Board Thickness Edited"), false);
                            ui.end_row();
                        });
                    ui.add_space(5.0);
                    if ui
                        .checkbox(
                            &mut c.led_channel_enabled,
                            tr(
                                "LED Alüminyum Kanal (16x8 CNC)",
                                "LED Aluminum Channel (16x8 CNC)",
                            ),
                        )
                        .on_hover_text(tr(
                            "Alt tabla veya iç yanlara 16×8 mm CNC LED kanalı açar; alüminyum profil, sıcak LED şerit ve trafo BOM'a eklenir.",
                            "Mills a 16×8 mm CNC LED channel into bottom or wardrobe side panels; adds aluminum channel, warm LED strip & driver to BOM.",
                        ))
                        .changed()
                    {
                        changed = true;
                        undo_key = Some((
                            "cab_led_channel",
                            tr("LED Kanalı Değiştirildi", "LED Channel Toggled"),
                        ));
                    }
                });
            }
            _ => {
                // MALZEME & CNC TAB — 3-Tier Cascading Style Inheritance + 4-Edge Banding Widget
                win_group_box(
                    ui,
                    pal,
                    &format!("{} ({})", tr("Stil Mirası & Malzeme", "Style Inheritance & Materials"), tier_label),
                    |ui| {
                        // 1. Kapak Malzemesi
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("Kapak Malzemesi", "Front Material"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_tip = if is_en() {
                                    format!("Reset front material to '{}' default", tier_label)
                                } else {
                                    format!("Kapak malzemesini '{}' varsayılanına sıfırla", tier_label)
                                };
                                if render_style_inheritance_badge(
                                    ui,
                                    pal,
                                    c.front_material_id == tier_style.front_material_id,
                                    tier_label,
                                    &reset_tip,
                                ) {
                                    c.front_material_id = tier_style.front_material_id.clone();
                                    changed = true;
                                    undo_key = Some((
                                        "cab_reset_front",
                                        tr("Kapak Malzemesi Mirasa Sıfırlandı", "Front Material Reset to Inherit"),
                                    ));
                                }
                            });
                        });
                        if render_material_swatch_combo(
                            ui,
                            pal,
                            "ins_front_sw",
                            tr("Kapak", "Front"),
                            &mut c.front_material_id,
                            &mats,
                        ) {
                            changed = true;
                            undo_key = Some(("cab_front_mat", tr("Kapak Malzemesi Düzenlendi", "Front Material Edited")));
                        }
                        ui.add_space(5.0);

                        // 2. Gövde Malzemesi
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("Gövde Malzemesi", "Body Material"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_tip = if is_en() {
                                    format!("Reset body material to '{}' default", tier_label)
                                } else {
                                    format!("Gövde malzemesini '{}' varsayılanına sıfırla", tier_label)
                                };
                                if render_style_inheritance_badge(
                                    ui,
                                    pal,
                                    c.body_material_id == tier_style.body_material_id,
                                    tier_label,
                                    &reset_tip,
                                ) {
                                    c.body_material_id = tier_style.body_material_id.clone();
                                    changed = true;
                                    undo_key = Some((
                                        "cab_reset_body",
                                        tr("Gövde Malzemesi Mirasa Sıfırlandı", "Body Material Reset to Inherit"),
                                    ));
                                }
                            });
                        });
                        if render_material_swatch_combo(
                            ui,
                            pal,
                            "ins_body_sw",
                            tr("Gövde", "Body"),
                            &mut c.body_material_id,
                            &mats,
                        ) {
                            changed = true;
                            undo_key = Some(("cab_body_mat", tr("Gövde Malzemesi Düzenlendi", "Body Material Edited")));
                        }
                        ui.add_space(5.0);

                        // Arkalık Malzemesi
                        if render_material_swatch_combo(
                            ui,
                            pal,
                            "ins_back_sw",
                            tr("Arkalık", "Back"),
                            &mut c.back_material_id,
                            &mats,
                        ) {
                            changed = true;
                            undo_key = Some(("cab_back_mat", tr("Arkalık Malzemesi Düzenlendi", "Back Material Edited")));
                        }
                        ui.add_space(5.0);

                        // 3. PVC Bant
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("PVC Bant", "Edge Band"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_tip = if is_en() {
                                    format!("Reset PVC edge band to '{}' default", tier_label)
                                } else {
                                    format!("PVC bandı '{}' varsayılanına sıfırla", tier_label)
                                };
                                if render_style_inheritance_badge(
                                    ui,
                                    pal,
                                    c.edge_band_id == tier_style.edge_band_id,
                                    tier_label,
                                    &reset_tip,
                                ) {
                                    c.edge_band_id = tier_style.edge_band_id.clone();
                                    changed = true;
                                    undo_key = Some((
                                        "cab_reset_band",
                                        tr("PVC Bant Mirasa Sıfırlandı", "Edge Band Reset to Inherit"),
                                    ));
                                }
                            });
                        });
                        let band_lbl = bands
                            .iter()
                            .find(|b| b.0 == c.edge_band_id)
                            .map(|b| b.1.as_str())
                            .unwrap_or(tr("PVC Bant", "Edge Band"));
                        egui::ComboBox::from_id_salt("ins_band")
                            .width(ui.available_width().min(250.0))
                            .selected_text(format!("PVC: {}", band_lbl))
                            .show_ui(ui, |ui| {
                                for (bid, bn) in &bands {
                                    if ui.selectable_value(&mut c.edge_band_id, bid.clone(), bn).changed() {
                                        changed = true;
                                        undo_key = Some(("cab_band_id", tr("PVC Bant Düzenlendi", "Edge Band Edited")));
                                    }
                                }
                            });
                        ui.add_space(5.0);

                        // 4. Kapak Profili
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("Kapak Profili", "Door Profile"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_tip = if is_en() {
                                    format!("Reset door profile to '{}' default", tier_label)
                                } else {
                                    format!("Kapak profilini '{}' varsayılanına sıfırla", tier_label)
                                };
                                if render_style_inheritance_badge(
                                    ui,
                                    pal,
                                    c.door_profile == tier_style.door_profile,
                                    tier_label,
                                    &reset_tip,
                                ) {
                                    c.door_profile = tier_style.door_profile;
                                    changed = true;
                                    undo_key = Some((
                                        "cab_reset_profile",
                                        tr("Kapak Profili Mirasa Sıfırlandı", "Door Profile Reset to Inherit"),
                                    ));
                                }
                            });
                        });
                        egui::ComboBox::from_id_salt("ins_mat_profile")
                            .width(ui.available_width().min(250.0))
                            .selected_text(c.door_profile.label())
                            .show_ui(ui, |ui| {
                                for pr in DoorProfile::ALL {
                                    if ui.selectable_value(&mut c.door_profile, pr, pr.label()).changed() {
                                        changed = true;
                                        undo_key = Some(("cab_profile", tr("Kapak Profili Düzenlendi", "Door Profile Edited")));
                                    }
                                }
                            });
                        ui.add_space(5.0);

                        // 5. Kulp Tipi
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(tr("Kulp Tipi", "Handle Style"))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_tip = if is_en() {
                                    format!("Reset handle style to '{}' default", tier_label)
                                } else {
                                    format!("Kulp tipini '{}' varsayılanına sıfırla", tier_label)
                                };
                                if render_style_inheritance_badge(
                                    ui,
                                    pal,
                                    c.handle_style == tier_style.handle_style,
                                    tier_label,
                                    &reset_tip,
                                ) {
                                    c.handle_style = tier_style.handle_style;
                                    changed = true;
                                    undo_key = Some((
                                        "cab_reset_handle",
                                        tr("Kulp Tipi Mirasa Sıfırlandı", "Handle Style Reset to Inherit"),
                                    ));
                                }
                            });
                        });
                        egui::ComboBox::from_id_salt("ins_mat_handle")
                            .width(ui.available_width().min(250.0))
                            .selected_text(c.handle_style.label())
                            .show_ui(ui, |ui| {
                                for hs in HandleStyle::ALL {
                                    if ui.selectable_value(&mut c.handle_style, hs, hs.label()).changed() {
                                        changed = true;
                                        undo_key = Some(("cab_handle", tr("Kulp Tipi Düzenlendi", "Handle Style Edited")));
                                    }
                                }
                            });
                    },
                );

                ui.add_space(6.0);

                // Visual 4-Edge Banding Preview Widget
                win_group_box(
                    ui,
                    pal,
                    tr("PVC Kenar Bandı (4 Kenar Önizleme)", "PVC Edge Banding (4-Edge Preview)"),
                    |ui| {
                        let (b_chg, b_drag, b_stop) = render_edge_banding_preview_widget(
                            ui,
                            pal,
                            &mut c.front_band_thickness,
                            &mut c.body_band_thickness,
                        );
                        if b_chg {
                            changed = true;
                            undo_key = Some(("cab_band_thick", tr("PVC Bant Kalınlığı Düzenlendi", "Edge Band Thickness Edited")));
                        }
                        drag_active |= b_drag;
                        drag_stopped |= b_stop;
                    },
                );

                ui.add_space(6.0);

                win_group_box(ui, pal, tr("CNC & Donanım", "CNC & Hardware"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr("Hırdavat Markası", "Hardware Brand"))
                                .size(11.0)
                                .strong()
                                .color(pal.text_primary),
                        );
                        egui::ComboBox::from_id_salt("ins_hw_brand")
                            .width(ui.available_width().min(165.0))
                            .selected_text(c.hardware_brand.label())
                            .show_ui(ui, |ui| {
                                for brand in HardwareBrand::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut c.hardware_brand,
                                            brand,
                                            brand.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                        undo_key = Some((
                                            "cab_hw_brand",
                                            tr(
                                                "Hırdavat Markası Düzenlendi",
                                                "Hardware Brand Edited",
                                            ),
                                        ));
                                    }
                                }
                            });
                    });
                    let hp = profile_for(c.hardware_brand);
                    ui.label(
                        egui::RichText::new(format!(
                            "Ø35mm {:.1}mm · {:.0}/{:.1}mm · {} {:.1}mm",
                            hp.hinge_cup_setback_mm,
                            hp.hinge_screw_spacing_mm,
                            hp.hinge_screw_offset_mm,
                            tr("Ray boşluğu", "Slide clr."),
                            hp.slide_clearance_per_side_mm
                        ))
                        .size(10.0)
                        .color(pal.text_muted),
                    );
                    ui.add_space(4.0);
                    if ui
                        .checkbox(
                            &mut c.auto_notch,
                            tr("Otomatik Kolon/Kiriş Kertme", "Auto Column/Beam Notching"),
                        )
                        .changed()
                    {
                        changed = true;
                        undo_key = Some(("cab_cnc", tr("CNC Ayarı Düzenlendi", "CNC Settings Edited")));
                    }
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut c.use_minifix, "Minifix").changed() {
                            changed = true;
                            undo_key = Some(("cab_cnc", tr("CNC Ayarı Düzenlendi", "CNC Settings Edited")));
                        }
                        if ui.checkbox(&mut c.use_dowels, tr("Kavela", "Dowels")).changed() {
                            changed = true;
                            undo_key = Some(("cab_cnc", tr("CNC Ayarı Düzenlendi", "CNC Settings Edited")));
                        }
                        if ui.checkbox(&mut c.use_shelf_pins, tr("Raf Pimi", "Shelf Pins")).changed() {
                            changed = true;
                            undo_key = Some(("cab_cnc", tr("CNC Ayarı Düzenlendi", "CNC Settings Edited")));
                        }
                    });
                });

                ui.add_space(6.0);

                win_group_box(
                    ui,
                    pal,
                    tr("Hızlı Dönüştür (Interchangeable)", "Quick Convert (Interchangeable)"),
                    |ui| {
                        egui::CollapsingHeader::new(tr("Modül Tipini Dönüştür", "Convert Module Type"))
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                                    for &(cat, drw, lbl) in &[
                                        (CabinetCategory::Base, None, tr("Kapak", "Door")),
                                        (CabinetCategory::Drawer, Some(2), tr("2 Çek", "2 Drw")),
                                        (CabinetCategory::Drawer, Some(3), tr("3 Çek", "3 Drw")),
                                        (CabinetCategory::Drawer, Some(4), tr("4 Çek", "4 Drw")),
                                        (CabinetCategory::Sink, None, tr("Evye", "Sink")),
                                        (CabinetCategory::Hob, None, tr("Ocak", "Hob")),
                                        (CabinetCategory::Dishwasher, None, tr("Bulaşık", "Dishwasher")),
                                        (CabinetCategory::OvenTall, None, tr("Fırın", "Oven")),
                                        (CabinetCategory::Island, None, tr("Ada", "Island")),
                                        (CabinetCategory::HingedWardrobe, None, tr("Menteşeli Gard.", "Hinged Ward.")),
                                        (CabinetCategory::Wardrobe, None, tr("Raydolap", "Sliding Ward.")),
                                        (CabinetCategory::DressingOpen, None, tr("Açık Giyinme", "Open Dressing")),
                                        (CabinetCategory::CornerWardrobe, None, tr("L-Köşe Gard.", "Corner Ward.")),
                                        (CabinetCategory::TopBridgeCabinet, None, tr("Yüklük", "Top Bridge")),
                                        (CabinetCategory::Custom, None, tr("Özel Dolap", "Custom")),
                                    ] {
                                        if ui.small_button(lbl).clicked() {
                                            swap_to = Some((cat, drw));
                                        }
                                    }
                                });
                            });
                    },
                );
            }
        }
    }

    st.inspector_tab = cur_tab;

    if toggle_isolate {
        st.isolate_selected_module = !st.isolate_selected_module;
        st.notify(
            if st.isolate_selected_module {
                tr(
                    "Tekil modül analiz modu açıldı (çıkmak için Esc).",
                    "Single module analysis isolation enabled (press Esc to exit).",
                )
            } else {
                tr(
                    "Tekil modül analiz modu kapatıldı.",
                    "Single module analysis isolation disabled.",
                )
            },
            now,
        );
        return;
    }

    if goto_module_drawing {
        let cab_idx = st
            .active_project()
            .and_then(|p| p.design.cabinets.iter().position(|x| x.id == id))
            .unwrap_or(0);
        st.selected_drawing_cab_idx = cab_idx;
        st.mfg_subtab = 3;
        st.active_tab = AppTab::Manufacturing;
        return;
    }

    if let Some((cat, drw)) = swap_to {
        st.push_undo_named(format!("{}: {}", tr("Dönüştür", "Convert"), cat.label()));
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == id) {
                convert_cabinet_category(c, cat, drw);
            }
            if let Some(res) = reconcile_cabinet_after_edit(&mut p.design, id) {
                notice = placement_reconcile_notice(old_pos, &res);
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        st.save_active_project();
        st.notify(format!("{}: {}", tr("Dönüştürüldü", "Converted"), cat.label()), now);
    } else if duplicate_me {
        st.push_undo_named(tr("Modül Çoğaltıldı", "Module Duplicated"));
        let new_id = gen_id("cab");
        let mut dup_name = String::new();
        if let Some(p) = st.active_project_mut() {
            if let Some(orig) = p.design.cabinets.iter().find(|x| x.id == id).cloned() {
                let mut copy = orig.clone();
                copy.id = new_id.clone();
                copy.name = format!("{} ({})", orig.name, tr("Kopya", "Copy"));
                dup_name = copy.name.clone();
                let rad = orig.rotation_y.to_radians();
                copy.x = (orig.x + orig.width * rad.cos()).round();
                copy.z = (orig.z - orig.width * rad.sin()).round();
                let res = resolve_cabinet_placement(&copy, &p.design, 200.0);
                copy.x = res.x;
                copy.y = res.y;
                copy.z = res.z;
                copy.rotation_y = res.rotation_y;
                if let Some(ang) = res.snapped_corner_angle_deg {
                    copy.corner_angle_deg = ang;
                }
                p.design.cabinets.push(copy);
            }
        }
        if !dup_name.is_empty() {
            st.select_single_cabinet(new_id);
            st.save_active_project();
            st.notify(format!("{}: {}", tr("Çoğaltıldı", "Duplicated"), dup_name), now);
        }
    } else if rotate_90 {
        st.push_undo_named(tr("Modül +90° Döndürüldü", "Module Rotated +90°"));
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == id) {
                c.rotation_y = (c.rotation_y + 90.0).rem_euclid(360.0);
            }
            if let Some(res) = reconcile_cabinet_after_edit(&mut p.design, id) {
                notice = placement_reconcile_notice(old_pos, &res);
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        st.save_active_project();
    } else if snap_me {
        st.push_undo_named(tr("Duvara/Köşeye Yaslandı", "Snapped to Wall/Corner"));
        if let Some(p) = st.active_project_mut() {
            if let Some(idx) = p.design.cabinets.iter().position(|x| x.id == id) {
                let cand = p.design.cabinets[idx].clone();
                let res = resolve_cabinet_placement(&cand, &p.design, 2000.0);
                let c = &mut p.design.cabinets[idx];
                c.x = res.x;
                c.y = res.y;
                c.z = res.z;
                c.rotation_y = res.rotation_y;
                if let Some(ang) = res.snapped_corner_angle_deg {
                    c.corner_angle_deg = ang;
                }
            }
        }
        st.save_active_project();
        st.notify(
            tr(
                "Modül en yakın duvara/köşeye yaslandı.",
                "Module snapped to nearest wall/corner.",
            ),
            now,
        );
    } else if save_template_me {
        let tpl = UserCabinetTemplate {
            id: gen_id("utpl"),
            name: cab.name.clone(),
            category_label: cab.category.label().to_string(),
            notes: format!("{:.0}×{:.0}×{:.0} mm", cab.width, cab.height, cab.depth),
            cabinet: cab.clone(),
            created_at: today_iso(),
        };
        let tpl_name = tpl.name.clone();
        st.db.upsert_user_template(&tpl);
        let msg = if is_en() {
            format!("Saved template: {}", tpl_name)
        } else {
            format!("Şablon kaydedildi: {}", tpl_name)
        };
        st.notify(msg, now);
    } else if delete_me {
        st.push_undo_named(tr("Modül Silindi", "Module Deleted"));
        if let Some(p) = st.active_project_mut() {
            p.design.cabinets.retain(|x| x.id != id);
        }
        st.clear_selection();
        st.save_active_project();
    } else if changed {
        let (k, lbl) = undo_key.unwrap_or(("cab_edit", tr("Dolap Özelliği Düzenlendi", "Cabinet Property Edited")));
        st.push_undo_coalesced(k, lbl, now);
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(slot) = p.design.cabinets.iter_mut().find(|x| x.id == id) {
                *slot = cab;
            }
            if let Some(res) = reconcile_cabinet_after_edit(&mut p.design, id) {
                notice = placement_reconcile_notice(old_pos, &res);
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if pos_drag_changed {
        let (k, lbl) = undo_key.unwrap_or(("cab_pos", tr("Konum Düzenlendi", "Position Edited")));
        st.push_undo_coalesced(k, lbl, now);
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(idx) = p.design.cabinets.iter().position(|x| x.id == id) {
                p.design.cabinets[idx] = cab;
                let cand = p.design.cabinets[idx].clone();
                let res = resolve_cabinet_placement(&cand, &p.design, 0.0);
                let c = &mut p.design.cabinets[idx];
                c.x = res.x;
                c.y = res.y;
                c.z = res.z;
                c.rotation_y = res.rotation_y;
                if !res.collided_with.is_empty() {
                    notice = placement_reconcile_notice(old_pos, &res);
                } else if !res.utility_warnings.is_empty() {
                    notice = Some(format!(
                        "{}: {}",
                        tr("Tesisat Uyarısı", "Utility Warning"),
                        res.utility_warnings.join(" | ")
                    ));
                }
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if drag_stopped {
        st.save_active_project();
    }
}

pub(super) fn render_fixture_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
    let walls: Vec<(String, String)> = st
        .active_project()
        .map(|p| p.design.walls.iter().map(|w| (w.id.clone(), format!("{} ({:.0}mm)", w.id.to_uppercase(), wall_length(w)))).collect())
        .unwrap_or_default();
    let Some(mut fx) = st
        .active_project()
        .and_then(|p| p.design.fixtures.iter().find(|x| x.id == id).cloned())
    else {
        return;
    };
    let mut changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;
    let mut undo_key: Option<(&'static str, &'static str)> = None;
    let mut delete_me = false;

    win_group_box(ui, pal, fx.kind.label(), |ui| {
        if ui
            .add(egui::TextEdit::singleline(&mut fx.name).desired_width(ui.available_width()))
            .changed()
        {
            changed = true;
            undo_key = Some(("fx_name", tr("Tesisat Adı Düzenlendi", "Fixture Name Edited")));
        }
        ui.add_space(5.0);
        let cur_wall = walls
            .iter()
            .find(|w| w.0 == fx.wall_id)
            .map(|w| w.1.as_str())
            .unwrap_or(tr("Duvar", "Wall"));
        egui::ComboBox::from_id_salt("fx_wall_cb")
            .width(ui.available_width())
            .selected_text(cur_wall)
            .show_ui(ui, |ui| {
                for (wid, wl) in &walls {
                    if ui.selectable_value(&mut fx.wall_id, wid.clone(), wl).changed() {
                        changed = true;
                        undo_key = Some(("fx_wall", tr("Tesisat Duvarı Değiştirildi", "Fixture Wall Changed")));
                    }
                }
            });
        ui.add_space(5.0);
        egui::Grid::new("fx_dims")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Duvar Ofset (mm)", "Wall Offset (mm)")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut fx.offset_mm).range(0.0..=8000.0).speed(10.0));
                if r.changed() { changed = true; undo_key = Some(("fx_off", tr("Tesisat Ofseti Düzenlendi", "Fixture Offset Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Yerden Kot (mm)", "Elevation (mm)")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut fx.elevation_mm).range(0.0..=2600.0).speed(10.0));
                if r.changed() { changed = true; undo_key = Some(("fx_elev", tr("Tesisat Kotu Düzenlendi", "Fixture Elevation Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Genişlik (mm)", "Width (mm)")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut fx.width_mm).range(40.0..=3000.0).speed(10.0));
                if r.changed() { changed = true; undo_key = Some(("fx_w", tr("Tesisat Genişliği Düzenlendi", "Fixture Width Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Yükseklik (mm)", "Height (mm)")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut fx.height_mm).range(40.0..=2500.0).speed(10.0));
                if r.changed() { changed = true; undo_key = Some(("fx_h", tr("Tesisat Yüksekliği Düzenlendi", "Fixture Height Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Derinlik (mm)", "Depth (mm)")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut fx.depth_mm).range(20.0..=500.0).speed(5.0));
                if r.changed() { changed = true; undo_key = Some(("fx_d", tr("Tesisat Derinliği Düzenlendi", "Fixture Depth Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
            });
        ui.add_space(5.0);
        if ui
            .checkbox(&mut fx.has_vertical_riser, tr("Dikey Boru / Baca", "Vertical Riser / Flue"))
            .changed()
        {
            changed = true;
            undo_key = Some(("fx_riser", tr("Dikey Boru Ayarı", "Vertical Riser Edited")));
        }
        ui.add_space(6.0);
        let del_btn = egui::Button::new(
            egui::RichText::new(tr("× Bu Elemanı Sil", "× Delete Fixture"))
                .size(11.5)
                .color(pal.danger),
        )
        .fill(pal.danger_bg)
        .stroke(Stroke::new(1.0_f32, pal.danger_border))
        .corner_radius(CornerRadius::same(3));
        if ui.add(del_btn).clicked() {
            delete_me = true;
        }
    });
    if delete_me {
        st.push_undo_named(tr("Duvar Elemanı Silindi", "Wall Fixture Deleted"));
        if let Some(p) = st.active_project_mut() {
            p.design.fixtures.retain(|x| x.id != id);
        }
        st.clear_selection();
        st.save_active_project();
        st.notify(tr("Duvar elemanı silindi.", "Wall fixture deleted."), now);
    } else if changed {
        let (k, lbl) = undo_key.unwrap_or(("fx_edit", tr("Tesisat Düzenlendi", "Fixture Edited")));
        st.push_undo_coalesced(k, lbl, now);
        if let Some(p) = st.active_project_mut() {
            if let Some(slot) = p.design.fixtures.iter_mut().find(|x| x.id == id) {
                *slot = fx;
            }
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if drag_stopped {
        st.save_active_project();
    }
}

pub(super) fn render_structure_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
    let Some((room_w, room_d, room_h, mut s)) = st.active_project().and_then(|p| {
        p.design
            .structures
            .iter()
            .find(|x| x.id == id)
            .cloned()
            .map(|st_item| (p.design.width, p.design.depth, p.design.height, st_item))
    }) else {
        return;
    };

    let mut changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;
    let mut undo_key: Option<(&'static str, &'static str)> = None;
    let mut delete_me = false;

    let box_title = match s.struct_type {
        StructureType::Column => tr("Kolon Özellikleri", "Column Properties"),
        StructureType::Beam => tr("Kiriş Özellikleri", "Beam Properties"),
    };

    win_group_box(ui, pal, box_title, |ui| {
        egui::Grid::new("struct_meta_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Ad", "Name")).color(pal.text_primary));
                if ui
                    .add(egui::TextEdit::singleline(&mut s.name).desired_width(ui.available_width()))
                    .changed()
                {
                    changed = true;
                    undo_key = Some(("st_name", tr("Kolon/Kiriş Adı Düzenlendi", "Column/Beam Name Edited")));
                }
                ui.end_row();

                ui.label(egui::RichText::new(tr("Tip", "Type")).color(pal.text_primary));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if win_choice_button(ui, pal, tr("Kolon", "Column"), s.struct_type == StructureType::Column, false).clicked() {
                        s.struct_type = StructureType::Column;
                        changed = true;
                        undo_key = Some(("st_type", tr("Yapı Tipi Değiştirildi", "Structure Type Changed")));
                    }
                    if win_choice_button(ui, pal, tr("Kiriş", "Beam"), s.struct_type == StructureType::Beam, false).clicked() {
                        s.struct_type = StructureType::Beam;
                        changed = true;
                        undo_key = Some(("st_type", tr("Yapı Tipi Değiştirildi", "Structure Type Changed")));
                    }
                });
                ui.end_row();

                ui.label(egui::RichText::new(tr("Genişlik (W)", "Width (W)")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut s.width)
                        .range(50.0..=12000.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_w", tr("Kolon/Kiriş Genişliği Düzenlendi", "Column/Beam Width Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Yükseklik (H)", "Height (H)")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut s.height)
                        .range(50.0..=4500.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_h", tr("Kolon/Kiriş Yüksekliği Düzenlendi", "Column/Beam Height Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Derinlik (D)", "Depth (D)")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut s.depth)
                        .range(50.0..=12000.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_d", tr("Kolon/Kiriş Derinliği Düzenlendi", "Column/Beam Depth Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Konum X", "Position X")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut s.x).speed(10.0).suffix(" mm"));
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_x", tr("Kolon/Kiriş X Düzenlendi", "Column/Beam X Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Konum Y (Kot)", "Position Y (Elev)")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut s.y)
                        .range(0.0..=4500.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_y", tr("Kolon/Kiriş Y Düzenlendi", "Column/Beam Y Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Konum Z", "Position Z")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut s.z).speed(10.0).suffix(" mm"));
                if r.changed() {
                    changed = true;
                    undo_key = Some(("st_z", tr("Kolon/Kiriş Z Düzenlendi", "Column/Beam Z Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
            });
    });

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Hızlı Konumlandırma", "Quick Placement"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            let mk_btn = |lbl: &str| {
                egui::Button::new(egui::RichText::new(lbl).size(11.0).color(pal.text_primary))
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3))
            };
            if ui.add(mk_btn(tr("Sol Üst Köşe", "Top-Left Corner"))).clicked() {
                s.x = 75.0;
                s.z = 75.0;
                changed = true;
                undo_key = Some(("st_place", tr("Kolon/Kiriş Konumlandırıldı", "Column/Beam Placed")));
            }
            if ui.add(mk_btn(tr("Sağ Üst Köşe", "Top-Right Corner"))).clicked() {
                s.x = (room_w - 75.0 - s.width).max(0.0).round();
                s.z = 75.0;
                changed = true;
                undo_key = Some(("st_place", tr("Kolon/Kiriş Konumlandırıldı", "Column/Beam Placed")));
            }
            if ui.add(mk_btn(tr("Oda Ortası", "Room Center"))).clicked() {
                s.x = ((room_w - s.width) * 0.5).max(0.0).round();
                s.z = ((room_d - s.depth) * 0.5).max(0.0).round();
                changed = true;
                undo_key = Some(("st_place", tr("Kolon/Kiriş Konumlandırıldı", "Column/Beam Placed")));
            }
            if ui
                .add(mk_btn(tr("Tavana Yasla", "Snap to Ceiling")))
                .on_hover_text(tr(
                    "Y kotunu (Oda Yüksekliği - Eleman Yüksekliği) olarak ayarlar",
                    "Sets Y elevation to (Room Height - Element Height)",
                ))
                .clicked()
            {
                s.y = (room_h - s.height).max(0.0).round();
                changed = true;
                undo_key = Some(("st_place_ceil", tr("Tavana Yaslandı", "Snapped to Ceiling")));
            }
        });
        ui.add_space(6.0);
        let del_btn = egui::Button::new(
            egui::RichText::new(tr("× Sil", "× Delete")).size(11.5).strong().color(pal.danger),
        )
        .fill(pal.danger_bg)
        .stroke(Stroke::new(1.0_f32, pal.danger_border))
        .corner_radius(CornerRadius::same(3));
        if ui.add(del_btn).clicked() {
            delete_me = true;
        }
    });

    if delete_me {
        st.push_undo_named(tr("Kolon/Kiriş Silindi", "Column/Beam Deleted"));
        if let Some(p) = st.active_project_mut() {
            p.design.structures.retain(|x| x.id != id);
        }
        st.clear_selection();
        st.save_active_project();
        st.notify(tr("Kolon/Kiriş silindi.", "Column/Beam deleted."), now);
    } else if changed {
        let (k, lbl) = undo_key.unwrap_or(("st_edit", tr("Kolon/Kiriş Düzenlendi", "Column/Beam Edited")));
        st.push_undo_coalesced(k, lbl, now);
        if let Some(p) = st.active_project_mut() {
            if let Some(slot) = p.design.structures.iter_mut().find(|x| x.id == id) {
                *slot = s;
            }
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if drag_stopped {
        st.save_active_project();
    }
}

/// Finds an open span along `wall` for placing a cabinet (base or wall-hung) of width `desired_w`.
/// Returns `(world_x, world_z, rotation_y_deg)`.
fn find_open_cabinet_slot_on_wall(
    design: &RoomDesign,
    wall: &RoomWall,
    is_upper: bool,
    desired_w: f32,
) -> (f32, f32, f32) {
    let info = wall_geom_info(wall, design.width * 0.5, design.depth * 0.5);
    let corners = detect_wall_corners(design);
    let (t_min, t_max) = wall_inner_span(wall, &info, &corners);
    let half_t = wall.thickness * 0.5;

    let mut intervals: Vec<(f32, f32)> = Vec::new();
    for c in &design.cabinets {
        let overlaps_tier = if is_upper {
            c.y + c.height > 1200.0
        } else {
            c.y < 1100.0
        };
        if !overlaps_tier {
            continue;
        }
        let cs = cabinet_world_corners(c);
        let mut min_t = f32::MAX;
        let mut max_t = f32::MIN;
        let mut min_p = f32::MAX;
        let mut max_p = f32::MIN;
        for pt in cs {
            let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
            let p = (pt.x - info.cab_origin_x) * info.nx + (pt.y - info.cab_origin_y) * info.ny - half_t;
            min_t = min_t.min(t);
            max_t = max_t.max(t);
            min_p = min_p.min(p);
            max_p = max_p.max(p);
        }
        if max_p < 40.0 || min_p > 380.0 {
            continue;
        }
        let a = min_t.max(t_min);
        let b = max_t.min(t_max);
        if b > a + 10.0 {
            intervals.push((a, b));
        }
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut gaps: Vec<(f32, f32)> = Vec::new();
    let mut cursor = t_min;
    for (s, e) in intervals {
        if s - cursor >= 60.0 {
            gaps.push((cursor, s - cursor));
        }
        cursor = cursor.max(e);
    }
    if t_max - cursor >= 60.0 {
        gaps.push((cursor, t_max - cursor));
    }

    let chosen_t = gaps
        .iter()
        .find(|&&(_, w)| w >= desired_w)
        .or_else(|| gaps.iter().max_by(|a, b| a.1.total_cmp(&b.1)))
        .map(|&(t, _)| t)
        .unwrap_or(t_min);

    let wx = (info.cab_origin_x + info.cab_tx * chosen_t + info.nx * half_t).round();
    let wz = (info.cab_origin_y + info.cab_ty * chosen_t + info.ny * half_t).round();
    (wx, wz, info.rotation_y_deg)
}

/// Finds an open offset along `wall` for placing a `WallFixture` of width `fw`.
fn find_open_fixture_offset_on_wall(design: &RoomDesign, wall: &RoomWall, fw: f32) -> f32 {
    let wlen = wall_length(wall);
    let max_off = (wlen - fw - 20.0).max(20.0);
    let mut intervals: Vec<(f32, f32)> = design
        .fixtures
        .iter()
        .filter(|f| f.wall_id == wall.id)
        .map(|f| (f.offset_mm, f.offset_mm + f.width_mm))
        .collect();
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));

    let margin = 60.0_f32.min((wlen - fw) * 0.25).max(20.0);
    let mut cursor = margin;
    for (s, e) in intervals {
        if s - cursor >= fw + 20.0 {
            return cursor.clamp(20.0, max_off).round();
        }
        cursor = cursor.max(e + 40.0);
    }
    if wlen - margin - cursor >= fw {
        return cursor.clamp(20.0, max_off).round();
    }
    ((wlen - fw) * 0.5).clamp(20.0, max_off).round()
}

pub(super) fn render_wall_inspector(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    st: &mut AppState,
    id: &str,
    now: f64,
) {
    let Some((wall_idx, walls_len, mut wall, fixture_count)) = st.active_project().and_then(|p| {
        let total = p.design.walls.len();
        p.design
            .walls
            .iter()
            .enumerate()
            .find(|(_, w)| w.id == id)
            .map(|(idx, w)| {
                let fx_cnt = p.design.fixtures.iter().filter(|f| f.wall_id == w.id).count();
                (idx, total, w.clone(), fx_cnt)
            })
    }) else {
        return;
    };

    let wall_tag = wall.id.to_uppercase();
    let orig_len = wall_length(&wall).round();
    let mut len_mm = orig_len;
    let mut len_changed = false;
    let mut props_changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;
    let mut undo_key: Option<(&'static str, &'static str)> = None;
    let mut quick_add_cab: Option<CabinetCategory> = None;
    let mut quick_add_fx: Option<WallFixtureKind> = None;
    let mut open_elevation = false;
    let mut delete_me = false;

    let title = if is_en() {
        format!("Wall Properties: {}", wall_tag)
    } else {
        format!("Duvar Özellikleri: {}", wall_tag)
    };

    win_group_box(ui, pal, &title, |ui| {
        egui::Grid::new("wall_props_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(tr("Uzunluk (mm)", "Length (mm)")).color(pal.text_primary),
                );
                let r_len = ui.add(
                    egui::DragValue::new(&mut len_mm)
                        .range(600.0..=15000.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r_len.changed() {
                    len_changed = true;
                    undo_key = Some(("wall_len", tr("Duvar Uzunluğu Düzenlendi", "Wall Length Edited")));
                }
                drag_active |= r_len.dragged();
                drag_stopped |= r_len.drag_stopped();
                ui.end_row();

                ui.label(
                    egui::RichText::new(tr("Yükseklik (mm)", "Height (mm)")).color(pal.text_primary),
                );
                let r_h = ui.add(
                    egui::DragValue::new(&mut wall.height)
                        .range(800.0..=4500.0)
                        .speed(10.0)
                        .suffix(" mm"),
                );
                if r_h.changed() {
                    props_changed = true;
                    undo_key = Some(("wall_h", tr("Duvar Yüksekliği Düzenlendi", "Wall Height Edited")));
                }
                drag_active |= r_h.dragged();
                drag_stopped |= r_h.drag_stopped();
                ui.end_row();

                ui.label(
                    egui::RichText::new(tr("Kalınlık (mm)", "Thickness (mm)")).color(pal.text_primary),
                );
                let r_t = ui.add(
                    egui::DragValue::new(&mut wall.thickness)
                        .range(60.0..=600.0)
                        .speed(5.0)
                        .suffix(" mm"),
                );
                if r_t.changed() {
                    props_changed = true;
                    undo_key = Some(("wall_t", tr("Duvar Kalınlığı Düzenlendi", "Wall Thickness Edited")));
                }
                drag_active |= r_t.dragged();
                drag_stopped |= r_t.drag_stopped();
                ui.end_row();
            });

        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!(
                "({:.0}, {:.0}) -> ({:.0}, {:.0}) mm · {} {}",
                wall.x1,
                wall.y1,
                wall.x2,
                wall.y2,
                fixture_count,
                tr("eleman", "fixture(s)")
            ))
            .monospace()
            .size(10.0)
            .color(pal.text_muted),
        );
    });

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("3D Duvar Görünümü", "3D Wall Mode"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (mode, lbl) in [
                (WallDisplayMode::Full, tr("Tam", "Full")),
                (WallDisplayMode::HalfHeight, tr("½ Duvar", "½ Wall")),
                (WallDisplayMode::Hidden, tr("Gizle", "Hide")),
            ] {
                if win_choice_button(ui, pal, lbl, st.wall_display_mode == mode, false)
                    .on_hover_text(mode.label())
                    .clicked()
                {
                    st.set_wall_display_mode(mode);
                }
            }
        });
    });

    ui.add_space(6.0);

    win_group_box(
        ui,
        pal,
        tr("Hızlı Ekle (Bu Duvara)", "Quick Place on This Wall"),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                let mk_btn = |lbl: &str| {
                    egui::Button::new(egui::RichText::new(lbl).size(11.0).color(pal.text_primary))
                        .fill(pal.btn_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3))
                        .min_size(Vec2::new(72.0, 24.0))
                };
                if ui.add(mk_btn(tr("+ Alt Dolap", "+ Base Cab"))).clicked() {
                    quick_add_cab = Some(CabinetCategory::Base);
                }
                if ui.add(mk_btn(tr("+ Üst Dolap", "+ Wall Cab"))).clicked() {
                    quick_add_cab = Some(CabinetCategory::Wall);
                }
                if ui.add(mk_btn(tr("+ Pencere", "+ Window"))).clicked() {
                    quick_add_fx = Some(WallFixtureKind::Window);
                }
                if ui.add(mk_btn(tr("+ Priz", "+ Outlet"))).clicked() {
                    quick_add_fx = Some(WallFixtureKind::ElectricalOutlet);
                }
            });
        },
    );

    ui.add_space(6.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let elev_btn = egui::Button::new(
            egui::RichText::new(tr("2D Cepheyi Aç", "Open 2D Elevation"))
                .size(11.2)
                .strong()
                .color(pal.accent),
        )
        .fill(pal.active_bg)
        .stroke(Stroke::new(1.0_f32, pal.accent))
        .corner_radius(CornerRadius::same(3))
        .min_size(Vec2::new(118.0, 26.0));
        if ui.add(elev_btn).clicked() {
            open_elevation = true;
        }

        if walls_len > 1 {
            let del_btn = egui::Button::new(
                egui::RichText::new(tr("× Duvarı Sil", "× Delete Wall"))
                    .size(11.2)
                    .strong()
                    .color(pal.danger),
            )
            .fill(pal.danger_bg)
            .stroke(Stroke::new(1.0_f32, pal.danger_border))
            .corner_radius(CornerRadius::same(3))
            .min_size(Vec2::new(92.0, 26.0));
            if ui.add(del_btn).clicked() {
                delete_me = true;
            }
        }
    });

    if open_elevation {
        st.view_mode = 3;
        st.elev_wall_idx = wall_idx;
        return;
    }

    if delete_me && walls_len > 1 {
        st.delete_selected_items(now);
        return;
    }

    if let Some(cat) = quick_add_cab {
        st.push_undo_named(format!("{}: {}", tr("Duvara Eklendi", "Placed on Wall"), cat.label()));
        let new_id = gen_id("cab");
        let mut added = false;
        if let Some(p) = st.active_project_mut() {
            if let Some(w_clone) = p.design.walls.iter().find(|w| w.id == id).cloned() {
                let desired_w = 600.0_f32;
                let (wx, wz, rot) =
                    find_open_cabinet_slot_on_wall(&p.design, &w_clone, cat.is_wall_hung(), desired_w);
                let pal_ref = &p.design.style_palette;
                let body_mat = if !pal_ref.global.body_material_id.is_empty() {
                    pal_ref.global.body_material_id.as_str()
                } else {
                    "mat_beyaz_sunta"
                };
                let front_mat = if cat.is_wall_hung() {
                    pal_ref
                        .upper
                        .as_ref()
                        .map(|t| t.front_material_id.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| {
                            (!pal_ref.global.front_material_id.is_empty())
                                .then_some(pal_ref.global.front_material_id.as_str())
                        })
                        .unwrap_or("mat_antrasit_mdf")
                } else {
                    pal_ref
                        .base
                        .as_ref()
                        .map(|t| t.front_material_id.as_str())
                        .filter(|s| !s.is_empty())
                        .or_else(|| {
                            (!pal_ref.global.front_material_id.is_empty())
                                .then_some(pal_ref.global.front_material_id.as_str())
                        })
                        .unwrap_or("mat_antrasit_mdf")
                };
                let band_id = if !pal_ref.global.edge_band_id.is_empty() {
                    pal_ref.global.edge_band_id.as_str()
                } else {
                    "band_antrasit_08"
                };
                let mut cab = create_cabinet_from_preset(
                    &new_id,
                    cat,
                    wx,
                    wz,
                    body_mat,
                    front_mat,
                    "mat_arkalik_8",
                    band_id,
                );
                cab.rotation_y = rot;
                let res = resolve_cabinet_placement(&cab, &p.design, 150.0);
                cab.x = res.x;
                cab.y = res.y;
                cab.z = res.z;
                cab.rotation_y = res.rotation_y;
                p.design.cabinets.push(cab);
                added = true;
            }
        }
        if added {
            st.select_single_cabinet(new_id);
            st.save_active_project();
            st.notify(
                if is_en() {
                    format!("Placed {} on wall {}.", cat.label(), wall_tag)
                } else {
                    format!("{} duvarına {} eklendi.", wall_tag, cat.label())
                },
                now,
            );
        }
        return;
    }

    if let Some(kind) = quick_add_fx {
        st.push_undo_named(format!("{}: {}", tr("Duvara Eklendi", "Placed on Wall"), kind.label()));
        let fid = gen_id("fx");
        let mut added = false;
        if let Some(p) = st.active_project_mut() {
            if let Some(w_clone) = p.design.walls.iter().find(|w| w.id == id).cloned() {
                let (fw, fh, fd, felev, riser) = kind.default_dims();
                let wlen = wall_length(&w_clone);
                let eff_w = fw.min((wlen - 40.0).max(80.0));
                let off = find_open_fixture_offset_on_wall(&p.design, &w_clone, eff_w);
                p.design.fixtures.push(WallFixture {
                    id: fid.clone(),
                    wall_id: w_clone.id,
                    kind,
                    name: kind.label().to_string(),
                    offset_mm: off,
                    elevation_mm: felev,
                    width_mm: eff_w,
                    height_mm: fh,
                    depth_mm: fd,
                    has_vertical_riser: riser,
                });
                added = true;
            }
        }
        if added {
            st.select_fixture(fid);
            st.save_active_project();
            st.notify(
                if is_en() {
                    format!("Placed {} on wall {}.", kind.label(), wall_tag)
                } else {
                    format!("{} duvarına {} eklendi.", wall_tag, kind.label())
                },
                now,
            );
        }
        return;
    }

    if len_changed || props_changed {
        let (k, lbl) = undo_key.unwrap_or(("wall_edit", tr("Duvar Düzenlendi", "Wall Edited")));
        st.push_undo_coalesced(k, lbl, now);
        if let Some(p) = st.active_project_mut() {
            if props_changed {
                if let Some(slot) = p.design.walls.iter_mut().find(|w| w.id == id) {
                    slot.height = wall.height;
                    slot.thickness = wall.thickness;
                }
            }
            if len_changed {
                resize_wall_length(&mut p.design, id, len_mm);
            } else if props_changed {
                let cab_ids: Vec<String> = p.design.cabinets.iter().map(|c| c.id.clone()).collect();
                for cid in cab_ids {
                    reconcile_cabinet_after_edit(&mut p.design, &cid);
                }
            }
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if drag_stopped {
        st.save_active_project();
    }
}

