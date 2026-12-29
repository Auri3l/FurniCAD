use super::{win_choice_button, win_group_box, WinPalette};
use crate::core::dxf_import::parse_dxf_room_plan;
use crate::core::ergonomics::audit_room_ergonomics;
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::{
    create_room_template, create_room_with_corner_angle, detect_wall_corners,
    set_wall_corner_angle, wall_length, RoomShape,
};
use crate::core::types::*;
use crate::ui::app_state::AppState;
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, Vec2};

pub(super) fn render_left_room_mep_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let Some(mut room_vals) = st.active_project().map(|p| {
        (
            p.design.width,
            p.design.depth,
            p.design.height,
            p.design.auto_trim.clone(),
        )
    }) else {
        return;
    };
    let mut changed = false;
    let mut drag_active = false;
    let mut drag_stopped = false;
    let mut undo_key: Option<(&'static str, &'static str)> = None;

    // 0. Oda Şablonu & Özel Köşe Açılı Oda
    let custom_ang_id = egui::Id::new("room_custom_corner_angle_deg");
    let mut custom_angle_deg = ui.data_mut(|d| *d.get_temp_mut_or(custom_ang_id, 135.0_f32));
    let mut apply_template: Option<(RoomShape, &'static str)> = None;
    let mut create_custom_angle: Option<f32> = None;
    let mut import_dxf_clicked = false;

    win_group_box(
        ui,
        pal,
        tr("Oda Şablonu & Köşe Açısı", "Room Template & Corner Angle"),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (sh, lbl) in [
                    (RoomShape::I, "I"),
                    (RoomShape::L, "L"),
                    (RoomShape::U, "U"),
                    (RoomShape::Angled, tr("45° Köşe", "45° Angled")),
                ] {
                    if win_choice_button(ui, pal, lbl, false, false).clicked() {
                        apply_template = Some((sh, lbl));
                    }
                }
            });

            ui.add_space(5.0);
            let dxf_btn = egui::Button::new(
                egui::RichText::new(tr(
                    "DXF Oda Planı İçe Aktar",
                    "Import DXF Room Plan",
                ))
                .size(11.0)
                .strong()
                .color(pal.accent),
            )
            .fill(pal.active_bg)
            .stroke(Stroke::new(1.0_f32, pal.accent))
            .corner_radius(CornerRadius::same(3));
            if ui
                .add_sized([ui.available_width().max(150.0), 24.0], dxf_btn)
                .on_hover_text(tr(
                    "AutoCAD .dxf oda planından duvarları (LINE / LWPOLYLINE) içe aktar",
                    "Import room walls (LINE / LWPOLYLINE) from an AutoCAD .dxf floor plan",
                ))
                .clicked()
            {
                import_dxf_clicked = true;
            }

            ui.add_space(5.0);
            ui.separator();
            ui.add_space(4.0);

            ui.label(
                egui::RichText::new(tr("Özel Köşe Açılı Oda", "Custom Corner Angle Room"))
                    .size(11.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(
                    egui::RichText::new(tr("Köşe Açısı:", "Corner Angle:"))
                        .size(11.0)
                        .color(pal.text_muted),
                );
                ui.add(
                    egui::DragValue::new(&mut custom_angle_deg)
                        .range(45.0..=170.0)
                        .speed(1.0)
                        .max_decimals(1)
                        .suffix("°"),
                );
                let create_btn = egui::Button::new(
                    egui::RichText::new(tr("Oluştur", "Create"))
                        .size(11.0)
                        .strong()
                        .color(pal.text_on_accent),
                )
                .fill(pal.accent)
                .stroke(Stroke::new(1.0_f32, pal.accent))
                .corner_radius(CornerRadius::same(3))
                .min_size(Vec2::new(56.0, 22.0));
                if ui.add(create_btn).clicked() {
                    create_custom_angle = Some(custom_angle_deg);
                }
            });
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                for ang in [60.0_f32, 90.0, 120.0, 135.0, 150.0] {
                    let active = (custom_angle_deg - ang).abs() < 0.6;
                    if win_choice_button(ui, pal, &format!("{:.0}°", ang), active, false).clicked() {
                        custom_angle_deg = ang;
                    }
                }
            });
        },
    );
    ui.data_mut(|d| d.insert_temp(custom_ang_id, custom_angle_deg));

    if let Some((sh, lbl)) = apply_template {
        st.push_undo_named(format!("{}: {}", tr("Oda Şablonu", "Room Template"), lbl));
        if let Some(p) = st.active_project_mut() {
            let (w, d, h) = (p.design.width, p.design.depth, p.design.height);
            create_room_template(&mut p.design, sh, w, d, h);
        }
        st.gen_preview = None;
        st.save_active_project();
        st.notify(
            if is_en() {
                format!("Room template applied: {}", lbl)
            } else {
                format!("Oda şablonu uygulandı: {}", lbl)
            },
            now,
        );
    } else if let Some(ang) = create_custom_angle {
        st.push_undo_named(if is_en() {
            format!("Custom Angled Room ({:.0}°)", ang)
        } else {
            format!("Özel Açılı Oda ({:.0}°)", ang)
        });
        if let Some(p) = st.active_project_mut() {
            let (w, d, h) = (p.design.width, p.design.depth, p.design.height);
            create_room_with_corner_angle(&mut p.design, w, d, h, ang);
        }
        st.gen_preview = None;
        st.save_active_project();
        st.notify(
            if is_en() {
                format!("Created room with {:.1}° corner angle.", ang)
            } else {
                format!("{:.1}° köşe açılı oda oluşturuldu.", ang)
            },
            now,
        );
    } else if import_dxf_clicked {
        if let Some(path) = rfd::FileDialog::new()
            .set_title(tr("DXF Oda Planı Seçin", "Select DXF Room Plan"))
            .add_filter("AutoCAD DXF", &["dxf", "DXF"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let def_h = st
                        .active_project()
                        .map(|p| p.design.height)
                        .unwrap_or(2700.0);
                    match parse_dxf_room_plan(&text, def_h, 150.0) {
                        Ok(imp) => {
                            let w_cnt = imp.walls.len();
                            let w_mm = imp.width;
                            let d_mm = imp.depth;
                            st.push_undo_named(tr(
                                "DXF Oda Planı İçe Aktarıldı",
                                "Imported DXF Room Plan",
                            ));
                            if let Some(p) = st.active_project_mut() {
                                p.design.walls = imp.walls;
                                p.design.width = imp.width;
                                p.design.depth = imp.depth;
                            }
                            st.gen_preview = None;
                            st.save_active_project();
                            st.notify(
                                if is_en() {
                                    format!(
                                        "Imported {} wall(s) from DXF ({:.0}×{:.0} mm).",
                                        w_cnt, w_mm, d_mm
                                    )
                                } else {
                                    format!(
                                        "DXF planından {} duvar içe aktarıldı ({:.0}×{:.0} mm).",
                                        w_cnt, w_mm, d_mm
                                    )
                                },
                                now,
                            );
                        }
                        Err(err) => {
                            st.notify(
                                format!("{}: {}", tr("DXF hatası", "DXF error"), err),
                                now,
                            );
                        }
                    }
                }
                Err(e) => {
                    st.notify(
                        format!("{}: {}", tr("DXF okunamadı", "Failed to read DXF"), e),
                        now,
                    );
                }
            }
        }
    }

    ui.add_space(6.0);

    // 0A. Ergonomi & İş Üçgeni Denetimi (NKBA)
    if let Some(ergo) = st.active_project().map(|p| audit_room_ergonomics(&p.design)) {
        let dark = ui.visuals().dark_mode;
        let (badge_bg, badge_fg, badge_brd) = if ergo.score >= 85 {
            if dark {
                (
                    Color32::from_rgb(20, 56, 38),
                    Color32::from_rgb(74, 222, 128),
                    Color32::from_rgb(34, 197, 94),
                )
            } else {
                (
                    Color32::from_rgb(232, 248, 238),
                    Color32::from_rgb(16, 124, 16),
                    Color32::from_rgb(34, 197, 94),
                )
            }
        } else if ergo.score >= 60 {
            if dark {
                (
                    Color32::from_rgb(66, 48, 16),
                    Color32::from_rgb(251, 191, 36),
                    Color32::from_rgb(245, 158, 11),
                )
            } else {
                (
                    Color32::from_rgb(255, 248, 230),
                    Color32::from_rgb(180, 83, 9),
                    Color32::from_rgb(217, 119, 6),
                )
            }
        } else if dark {
            (
                Color32::from_rgb(68, 24, 24),
                Color32::from_rgb(248, 113, 113),
                Color32::from_rgb(239, 68, 68),
            )
        } else {
            (
                Color32::from_rgb(254, 242, 242),
                Color32::from_rgb(196, 43, 28),
                Color32::from_rgb(220, 38, 38),
            )
        };
        let ok_col = if dark {
            Color32::from_rgb(74, 222, 128)
        } else {
            Color32::from_rgb(16, 124, 16)
        };

        win_group_box(
            ui,
            pal,
            tr(
                "Ergonomi & İş Üçgeni Denetimi",
                "Ergonomics & Work-Triangle Audit",
            ),
            |ui| {
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(badge_bg)
                        .stroke(Stroke::new(1.0_f32, badge_brd))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(7, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{}/100", ergo.score))
                                    .monospace()
                                    .size(12.0)
                                    .strong()
                                    .color(badge_fg),
                            );
                        });
                    if let Some(perim) = ergo.work_triangle_perimeter_mm {
                        ui.label(
                            egui::RichText::new(format!(
                                "{}: {:.0} mm",
                                tr("İş Üçgeni", "Triangle"),
                                perim
                            ))
                            .size(11.0)
                            .strong()
                            .color(pal.text_primary),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(tr("NKBA Mutfak Skoru", "NKBA Kitchen Score"))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                    }
                });

                if let Some([d_sh, d_hf, d_fs]) = ergo.work_triangle_legs_mm {
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(if is_en() {
                            format!(
                                "Sink-Hob {:.0} · Hob-Fridge {:.0} · Fridge-Sink {:.0} mm",
                                d_sh, d_hf, d_fs
                            )
                        } else {
                            format!(
                                "Evye-Ocak {:.0} · Ocak-Buzd. {:.0} · Buzd.-Evye {:.0} mm",
                                d_sh, d_hf, d_fs
                            )
                        })
                        .size(10.0)
                        .color(pal.text_muted),
                    );
                }

                if !ergo.issues.is_empty() {
                    ui.add_space(4.0);
                    for iss in ergo.issues.iter().take(4) {
                        let (pfx, col) = match iss.severity.as_str() {
                            "error" => ("×", pal.danger),
                            "warning" => ("!", pal.warning),
                            _ => ("•", pal.text_muted),
                        };
                        ui.label(
                            egui::RichText::new(format!("{} {}", pfx, iss.message))
                                .size(10.5)
                                .color(col),
                        );
                    }
                }
                if !ergo.passed_checks.is_empty() {
                    ui.add_space(3.0);
                    for ok_msg in ergo.passed_checks.iter().take(3) {
                        ui.label(
                            egui::RichText::new(format!("+ {}", ok_msg))
                                .size(10.5)
                                .color(ok_col),
                        );
                    }
                }
            },
        );
    }

    ui.add_space(6.0);

    // 0B. Duvar Köşeleri (Açı Düzenle)
    let inner_corners: Vec<(String, String, String, f32)> = st
        .active_project()
        .map(|p| {
            detect_wall_corners(&p.design)
                .into_iter()
                .filter(|c| c.is_inner_corner)
                .map(|c| (c.id, c.wall_a_id, c.wall_b_id, c.angle_deg))
                .collect()
        })
        .unwrap_or_default();
    let mut corner_edit: Option<(String, f32, bool)> = None;
    let mut corner_drag_stopped = false;

    win_group_box(
        ui,
        pal,
        tr("Duvar Köşeleri (Açı Düzenle)", "Wall Corners (Edit Angle)"),
        |ui| {
            if inner_corners.is_empty() {
                ui.label(
                    egui::RichText::new(tr(
                        "İç duvar köşesi algılanmadı.",
                        "No inner wall corners detected.",
                    ))
                    .size(10.5)
                    .color(pal.text_muted),
                );
            } else {
                egui::Grid::new("room_wall_corners_grid")
                    .num_columns(2)
                    .striped(true)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for (cid, wa, wb, ang) in &inner_corners {
                            let mut val = *ang;
                            ui.label(
                                egui::RichText::new(format!("{}-{}:", wa, wb))
                                    .size(11.0)
                                    .strong()
                                    .color(pal.text_primary),
                            );
                            let r = ui.add(
                                egui::DragValue::new(&mut val)
                                    .range(45.0..=170.0)
                                    .speed(0.5)
                                    .max_decimals(1)
                                    .suffix("°"),
                            );
                            if r.changed() {
                                corner_edit = Some((cid.clone(), val, r.dragged()));
                            }
                            if r.drag_stopped() {
                                corner_drag_stopped = true;
                            }
                            ui.end_row();
                        }
                    });
            }
        },
    );

    if let Some((cid, new_ang, is_drag)) = corner_edit {
        st.push_undo_coalesced(
            "wall_corner_angle",
            tr("Duvar Köşe Açısı Düzenlendi", "Wall Corner Angle Edited"),
            now,
        );
        let mut applied = false;
        if let Some(p) = st.active_project_mut() {
            applied = set_wall_corner_angle(&mut p.design, &cid, new_ang);
        }
        if applied {
            if is_drag {
                st.mark_dirty();
            } else {
                st.save_active_project();
            }
        }
    } else if corner_drag_stopped {
        st.save_active_project();
    }

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Oda Ölçüleri (mm)", "Room Dimensions (mm)"), |ui| {
        egui::Grid::new("room_dims_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Genişlik", "Width")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut room_vals.0).range(1800.0..=12000.0).speed(50.0).suffix(" mm"));
                if r.changed() { changed = true; undo_key = Some(("room_w", tr("Oda Eni Düzenlendi", "Room Width Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Derinlik", "Depth")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut room_vals.1).range(1800.0..=12000.0).speed(50.0).suffix(" mm"));
                if r.changed() { changed = true; undo_key = Some(("room_d", tr("Oda Derinliği Düzenlendi", "Room Depth Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
                ui.label(egui::RichText::new(tr("Tavan Yüksekliği", "Ceiling Height")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut room_vals.2).range(2200.0..=4500.0).speed(25.0).suffix(" mm"));
                if r.changed() { changed = true; undo_key = Some(("room_h", tr("Tavan Yüksekliği Düzenlendi", "Ceiling Height Edited"))); }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
            });
    });

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Tezgah & Süpürgelik", "Countertop & Backsplash"), |ui| {
        if ui
            .checkbox(&mut room_vals.3.enabled, tr("Tezgah Otomatik", "Auto Countertop"))
            .changed()
        {
            changed = true;
            undo_key = Some(("room_trim", tr("Tezgah Ayarı Düzenlendi", "Countertop Settings Edited")));
        }
        ui.add_space(4.0);
        egui::Grid::new("room_trim_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Tezgah Kalınlığı", "Countertop Thick.")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut room_vals.3.countertop_thickness)
                        .range(18.0..=80.0)
                        .speed(2.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("room_ct_thick", tr("Tezgah Kalınlığı Düzenlendi", "Countertop Thickness Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Tezgah Taşması", "Overhang")).color(pal.text_primary));
                let r = ui.add(
                    egui::DragValue::new(&mut room_vals.3.countertop_overhang)
                        .range(0.0..=100.0)
                        .speed(2.0)
                        .suffix(" mm"),
                );
                if r.changed() {
                    changed = true;
                    undo_key = Some(("room_ct_overhang", tr("Tezgah Taşması Düzenlendi", "Countertop Overhang Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Süpürgelik", "Backsplash")).color(pal.text_primary));
                let r = ui
                    .add(
                        egui::DragValue::new(&mut room_vals.3.backsplash_height)
                            .range(0.0..=150.0)
                            .speed(5.0)
                            .suffix(" mm"),
                    )
                    .on_hover_text(tr(
                        "0 mm = Modern düz tezgah (süpürgeliksiz)",
                        "0 mm = Modern flat countertop (no backsplash)",
                    ));
                if r.changed() {
                    changed = true;
                    undo_key = Some(("room_backsplash", tr("Tezgah Süpürgeliği Düzenlendi", "Backsplash Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();

                ui.label(egui::RichText::new(tr("Tezgah ₺/mt", "Price ₺/m")).color(pal.text_primary));
                let r = ui.add(egui::DragValue::new(&mut room_vals.3.countertop_price_per_m).range(0.0..=25000.0).speed(100.0));
                if r.changed() {
                    changed = true;
                    undo_key = Some(("room_ct_price", tr("Tezgah Fiyatı Düzenlendi", "Countertop Price Edited")));
                }
                drag_active |= r.dragged();
                drag_stopped |= r.drag_stopped();
                ui.end_row();
            });
    });
    if changed {
        let (k, lbl) = undo_key.unwrap_or(("room_edit", tr("Oda Ayarları Düzenlendi", "Room Settings Edited")));
        st.push_undo_coalesced(k, lbl, now);
        if let Some(p) = st.active_project_mut() {
            p.design.width = room_vals.0;
            p.design.depth = room_vals.1;
            p.design.height = room_vals.2;
            p.design.auto_trim = room_vals.3;
        }
        if drag_active {
            st.mark_dirty();
        } else {
            st.save_active_project();
        }
    } else if drag_stopped {
        st.save_active_project();
    }

    ui.add_space(6.0);

    let mut apply_bulk_base = false;
    let mut apply_bulk_crown = false;
    let mut apply_bulk_light_rail = false;

    win_group_box(
        ui,
        pal,
        tr(
            "Modül & Sıra Elemanları (Baza, Ayak & Taç)",
            "Module & Run Trim (Plinth, Legs & Crown)",
        ),
        |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "Baza, ayak ve taç modüllere veya birleşik sıralara aittir.",
                    "Plinths, legs, and crown moldings belong to individual modules or joined runs.",
                ))
                .size(10.5)
                .color(pal.text_muted),
            );
            ui.add_space(5.0);

            // 1. Alt Dolap Baza / Ayak (Toplu Uygula)
            ui.label(
                egui::RichText::new(tr(
                    "Alt Dolap Baza / Ayak (Toplu Uygula)",
                    "Base Plinth / Legs (Bulk Apply)",
                ))
                .size(11.0)
                .strong()
                .color(pal.text_primary),
            );
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (mode, lbl) in [
                    (BaseSupportMode::ContinuousPlinth, tr("Birleşik Baza", "Joined Plinth")),
                    (BaseSupportMode::PlinthBoard, tr("Tekil Baza", "Single Plinth")),
                    (BaseSupportMode::VisibleLegs, tr("Görünür Ayak", "Visible Legs")),
                ] {
                    if win_choice_button(ui, pal, lbl, st.bulk_base_support == mode, false).clicked() {
                        st.bulk_base_support = mode;
                    }
                }
            });
            if st.bulk_base_support == BaseSupportMode::VisibleLegs {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Ayak Tipi", "Leg Style"))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                    egui::ComboBox::from_id_salt("room_bulk_leg_style")
                        .width((ui.available_width() - 4.0).clamp(100.0, 155.0))
                        .truncate()
                        .selected_text(st.bulk_leg_style.label())
                        .show_ui(ui, |ui| {
                            for ls in LegStyle::ALL {
                                ui.selectable_value(&mut st.bulk_leg_style, ls, ls.label());
                            }
                        });
                });
            }
            ui.add_space(4.0);
            let avail_w = ui.available_width().max(150.0);
            if ui
                .add_sized(
                    [avail_w, 24.0],
                    egui::Button::new(
                        egui::RichText::new(tr("Tüm Alt Modüllere Uygula", "Apply to All Base Modules"))
                            .size(11.0)
                            .color(pal.text_primary),
                    )
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3)),
                )
                .clicked()
            {
                apply_bulk_base = true;
            }

            ui.add_space(7.0);
            ui.separator();
            ui.add_space(4.0);

            // 2. Üst Dolap Taç Profili (Toplu Uygula)
            ui.label(
                egui::RichText::new(tr(
                    "Üst Dolap Taç Profili (Toplu Uygula)",
                    "Wall Crown Molding (Bulk Apply)",
                ))
                .size(11.0)
                .strong()
                .color(pal.text_primary),
            );
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (mode, lbl) in [
                    (TrimJoinMode::None, tr("Yok", "None")),
                    (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                    (TrimJoinMode::PerModule, tr("Tekil Modül", "Per Module")),
                ] {
                    if win_choice_button(ui, pal, lbl, st.bulk_crown_mode == mode, false).clicked() {
                        st.bulk_crown_mode = mode;
                    }
                }
            });
            ui.add_space(4.0);
            if ui
                .add_sized(
                    [avail_w, 24.0],
                    egui::Button::new(
                        egui::RichText::new(tr("Tüm Üst Dolaplara Uygula", "Apply to All Wall Cabinets"))
                            .size(11.0)
                            .color(pal.text_primary),
                    )
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3)),
                )
                .clicked()
            {
                apply_bulk_crown = true;
            }

            ui.add_space(7.0);
            ui.separator();
            ui.add_space(4.0);

            // 3. Alt Işık Bandı (Toplu Uygula)
            ui.label(
                egui::RichText::new(tr(
                    "Alt Işık Bandı (Toplu Uygula)",
                    "Under-Cabinet Light Rail (Bulk Apply)",
                ))
                .size(11.0)
                .strong()
                .color(pal.text_primary),
            );
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for (mode, lbl) in [
                    (TrimJoinMode::None, tr("Yok", "None")),
                    (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                    (TrimJoinMode::PerModule, tr("Tekil Modül", "Per Module")),
                ] {
                    if win_choice_button(ui, pal, lbl, st.bulk_light_rail_mode == mode, false).clicked() {
                        st.bulk_light_rail_mode = mode;
                    }
                }
            });
            ui.add_space(4.0);
            ui.push_id("bulk_light_rail_apply_btn", |ui| {
                if ui
                    .add_sized(
                        [avail_w, 24.0],
                        egui::Button::new(
                            egui::RichText::new(tr(
                                "Tüm Üst Dolaplara Uygula",
                                "Apply to All Wall Cabinets",
                            ))
                            .size(11.0)
                            .color(pal.text_primary),
                        )
                        .fill(pal.btn_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3)),
                    )
                    .clicked()
                {
                    apply_bulk_light_rail = true;
                }
            });
        },
    );

    if apply_bulk_base {
        let mode = st.bulk_base_support;
        let leg_style = st.bulk_leg_style;
        let count = st
            .active_project()
            .map(|p| {
                p.design
                    .cabinets
                    .iter()
                    .filter(|c| {
                        !c.category.is_wall_hung()
                            && (c.plinth_height > 0.0
                                || c.category.is_base_countertop()
                                || matches!(
                                    c.category,
                                    CabinetCategory::Tall | CabinetCategory::OvenTall | CabinetCategory::Fridge
                                ))
                    })
                    .count()
            })
            .unwrap_or(0);
        if count > 0 {
            st.push_undo_named(format!("{}: {}", tr("Toplu Baza/Ayak", "Bulk Plinth/Legs"), mode.label()));
            if let Some(p) = st.active_project_mut() {
                for c in &mut p.design.cabinets {
                    if !c.category.is_wall_hung()
                        && (c.plinth_height > 0.0
                            || c.category.is_base_countertop()
                            || matches!(
                                c.category,
                                CabinetCategory::Tall | CabinetCategory::OvenTall | CabinetCategory::Fridge
                            ))
                    {
                        c.base_support = mode;
                        if mode == BaseSupportMode::VisibleLegs {
                            c.leg_style = leg_style;
                        }
                        if mode == BaseSupportMode::None {
                            c.plinth_height = 0.0;
                        } else if c.plinth_height <= 0.1 {
                            c.plinth_height = 100.0;
                        }
                    }
                }
            }
            st.save_active_project();
            st.notify(
                if is_en() {
                    format!("Applied '{}' to {} base modules.", mode.label(), count)
                } else {
                    format!("{} alt modüle '{}' uygulandı.", count, mode.label())
                },
                now,
            );
        } else {
            st.notify(
                tr(
                    "Odada güncellenecek alt modül bulunamadı.",
                    "No base modules found in room to update.",
                ),
                now,
            );
        }
    } else if apply_bulk_crown {
        let mode = st.bulk_crown_mode;
        let count = st
            .active_project()
            .map(|p| p.design.cabinets.iter().filter(|c| c.category.is_wall_hung()).count())
            .unwrap_or(0);
        if count > 0 {
            st.push_undo_named(format!("{}: {}", tr("Toplu Üst Taç", "Bulk Crown"), mode.label()));
            if let Some(p) = st.active_project_mut() {
                for c in &mut p.design.cabinets {
                    if c.category.is_wall_hung() {
                        c.crown_mode = mode;
                    }
                }
            }
            st.save_active_project();
            st.notify(
                if is_en() {
                    format!("Applied crown '{}' to {} wall cabinets.", mode.label(), count)
                } else {
                    format!("{} üst dolaba taç profili '{}' uygulandı.", count, mode.label())
                },
                now,
            );
        } else {
            st.notify(
                tr("Odada üst dolap bulunamadı.", "No wall cabinets found in room."),
                now,
            );
        }
    } else if apply_bulk_light_rail {
        let mode = st.bulk_light_rail_mode;
        let count = st
            .active_project()
            .map(|p| p.design.cabinets.iter().filter(|c| c.category.is_wall_hung()).count())
            .unwrap_or(0);
        if count > 0 {
            st.push_undo_named(format!("{}: {}", tr("Toplu Alt Işık Bandı", "Bulk Light Rail"), mode.label()));
            if let Some(p) = st.active_project_mut() {
                for c in &mut p.design.cabinets {
                    if c.category.is_wall_hung() {
                        c.light_rail_mode = mode;
                    }
                }
            }
            st.save_active_project();
            st.notify(
                if is_en() {
                    format!("Applied light rail '{}' to {} wall cabinets.", mode.label(), count)
                } else {
                    format!("{} üst dolaba alt ışık bandı '{}' uygulandı.", count, mode.label())
                },
                now,
            );
        } else {
            st.notify(
                tr("Odada üst dolap bulunamadı.", "No wall cabinets found in room."),
                now,
            );
        }
    }

    ui.add_space(6.0);

    win_group_box(
        ui,
        pal,
        tr("Duvara Tesisat / Pencere Ekle", "Add Wall Fixture / Window"),
        |ui| {
            let wall_ids: Vec<(String, String)> = st
                .active_project()
                .map(|p| p.design.walls.iter().map(|w| (w.id.clone(), format!("{} ({:.0}mm)", w.id.to_uppercase(), wall_length(w)))).collect())
                .unwrap_or_default();
            let avail_w = ui.available_width().max(150.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for kind in WallFixtureKind::ALL {
                let btn = egui::Button::new(egui::RichText::new(format!("+  {}", kind.label())).size(11.5).color(pal.text_primary))
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3));
                if ui.add_sized([avail_w, 25.0], btn).clicked() {
                    if let Some((wid, _)) = wall_ids.first() {
                        let (fw, fh, fd, felev, riser) = kind.default_dims();
                        let fid = gen_id("fx");
                        st.push_undo_named(format!("{}: {}", tr("Tesisat Eklendi", "Added Fixture"), kind.label()));
                        if let Some(p) = st.active_project_mut() {
                            p.design.fixtures.push(WallFixture {
                                id: fid.clone(),
                                wall_id: wid.clone(),
                                kind,
                                name: kind.label().to_string(),
                                offset_mm: 500.0,
                                elevation_mm: felev,
                                width_mm: fw,
                                height_mm: fh,
                                depth_mm: fd,
                                has_vertical_riser: riser,
                            });
                        }
                        st.select_fixture(fid);
                        st.save_active_project();
                        st.notify(
                            if is_en() {
                                format!("Added {} ({}).", kind.label(), wid.to_uppercase())
                            } else {
                                format!("{} eklendi ({}).", kind.label(), wid.to_uppercase())
                            },
                            now,
                        );
                    }
                }
            }
        },
    );

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Kolon & Kiriş Ekle", "Add Column & Beam"), |ui| {
        let avail_w = ui.available_width().max(150.0);
        if ui
            .add_sized(
                [avail_w, 26.0],
                egui::Button::new(
                    egui::RichText::new(tr("+ Kolon (300×300)", "+ Column (300×300)"))
                        .size(11.5)
                        .color(pal.text_primary),
                )
                .fill(pal.btn_bg)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(3)),
            )
            .clicked()
        {
            let sid = gen_id("col");
            st.push_undo_named(tr("Kolon Eklendi", "Added Column"));
            if let Some(p) = st.active_project_mut() {
                let h = p.design.height;
                p.design.structures.push(RoomStructure {
                    id: sid.clone(),
                    struct_type: StructureType::Column,
                    name: format!("{} {}", tr("Kolon", "Column"), p.design.structures.len() + 1),
                    x: 75.0,
                    y: 0.0,
                    z: 75.0,
                    width: 300.0,
                    height: h,
                    depth: 300.0,
                });
            }
            st.select_structure(sid);
            st.save_active_project();
            st.notify(tr("Kolon eklendi.", "Column added."), now);
        }
        ui.add_space(4.0);
        if ui
            .add_sized(
                [avail_w, 26.0],
                egui::Button::new(
                    egui::RichText::new(tr("+ Kiriş (Üstten Sarkık)", "+ Beam (Ceiling Drop)"))
                        .size(11.5)
                        .color(pal.text_primary),
                )
                .fill(pal.btn_bg)
                .stroke(Stroke::new(1.0_f32, pal.border))
                .corner_radius(CornerRadius::same(3)),
            )
            .clicked()
        {
            let sid = gen_id("bm");
            st.push_undo_named(tr("Kiriş Eklendi", "Added Beam"));
            if let Some(p) = st.active_project_mut() {
                let w = p.design.width;
                let h = p.design.height;
                p.design.structures.push(RoomStructure {
                    id: sid.clone(),
                    struct_type: StructureType::Beam,
                    name: format!("{} {}", tr("Kiriş", "Beam"), p.design.structures.len() + 1),
                    x: 0.0,
                    y: (h - 320.0).max(0.0),
                    z: 0.0,
                    width: w,
                    height: 320.0,
                    depth: 250.0,
                });
            }
            st.select_structure(sid);
            st.save_active_project();
            st.notify(tr("Kiriş eklendi.", "Beam added."), now);
        }
    });
}

pub(super) fn render_left_scene_tree_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState) {
    let multi_mod = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
    let mut pick_cab: Option<String> = None;
    let mut pick_fx: Option<String> = None;
    let mut pick_st: Option<String> = None;
    let unmapped_ids: Vec<String> = st
        .material_diagnostics
        .iter()
        .flat_map(|d| d.affected_cabinet_ids.iter().cloned())
        .collect();

    if let Some(p) = st.active_project() {
        win_group_box(
            ui,
            pal,
            &format!("{} ({})", tr("Modüller", "Modules"), p.design.cabinets.len()),
            |ui| {
                if p.design.cabinets.is_empty() {
                    ui.label(
                        egui::RichText::new(tr("Sahnede henüz modül yok.", "No modules in room yet."))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                }
            for (idx, c) in p.design.cabinets.iter().enumerate() {
                let is_sel = st.is_cabinet_selected(&c.id);
                let has_warn = unmapped_ids.contains(&c.id);
                let row_bg = if is_sel {
                    pal.active_bg
                } else if idx % 2 == 1 {
                    pal.row_alt
                } else {
                    pal.group_bg
                };
                let resp = egui::Frame::new()
                    .fill(row_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_sel { pal.accent } else { Color32::TRANSPARENT },
                    ))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if has_warn {
                                ui.label(egui::RichText::new("!").size(11.0).strong().color(pal.warning));
                            }
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&c.name)
                                        .size(11.5)
                                        .color(if is_sel { pal.accent } else { pal.text_primary }),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{:.0}mm", c.width))
                                        .monospace()
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    pick_cab = Some(c.id.clone());
                }
            }
        });

        ui.add_space(6.0);

        win_group_box(
            ui,
            pal,
            &format!(
                "{} ({})",
                tr("Tesisat & Pencere", "Fixtures & Windows"),
                p.design.fixtures.len()
            ),
            |ui| {
                if p.design.fixtures.is_empty() {
                    ui.label(
                        egui::RichText::new(tr("Duvar elemanı yok.", "No wall fixtures."))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                }
            for (idx, fx) in p.design.fixtures.iter().enumerate() {
                let is_sel = st.selected_fixture_id() == Some(fx.id.as_str());
                let row_bg = if is_sel {
                    pal.active_bg
                } else if idx % 2 == 1 {
                    pal.row_alt
                } else {
                    pal.group_bg
                };
                let resp = egui::Frame::new()
                    .fill(row_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_sel { pal.accent } else { Color32::TRANSPARENT },
                    ))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&fx.name)
                                        .size(11.5)
                                        .color(if is_sel { pal.accent } else { pal.text_primary }),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("[{}]", fx.wall_id))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    pick_fx = Some(fx.id.clone());
                }
            }
        });

        ui.add_space(6.0);

        win_group_box(
            ui,
            pal,
            &format!(
                "{} ({})",
                tr("Kolon & Kirişler", "Columns & Beams"),
                p.design.structures.len()
            ),
            |ui| {
                if p.design.structures.is_empty() {
                    ui.label(
                        egui::RichText::new(tr("Kolon veya kiriş yok.", "No columns or beams."))
                            .size(11.0)
                            .color(pal.text_muted),
                    );
                }
                for (idx, s) in p.design.structures.iter().enumerate() {
                    let is_sel = st.selected_structure_id() == Some(s.id.as_str());
                    let row_bg = if is_sel {
                        pal.active_bg
                    } else if idx % 2 == 1 {
                        pal.row_alt
                    } else {
                        pal.group_bg
                    };
                    let type_tag = match s.struct_type {
                        StructureType::Column => tr("Kolon", "Column"),
                        StructureType::Beam => tr("Kiriş", "Beam"),
                    };
                let resp = egui::Frame::new()
                    .fill(row_bg)
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_sel { pal.accent } else { Color32::TRANSPARENT },
                    ))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(Margin::symmetric(6, 3))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&s.name)
                                        .size(11.5)
                                        .color(if is_sel { pal.accent } else { pal.text_primary }),
                                )
                                .truncate(),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("[{}] {:.0}×{:.0}", type_tag, s.width, s.depth))
                                        .monospace()
                                        .size(10.0)
                                        .color(pal.text_muted),
                                );
                            });
                        });
                    })
                    .response
                    .interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    pick_st = Some(s.id.clone());
                }
            }
        });
    }
    if let Some(cid) = pick_cab {
        if multi_mod {
            st.toggle_cabinet_selection(cid);
        } else {
            st.select_single_cabinet(cid);
        }
    } else if let Some(fid) = pick_fx {
        st.select_fixture(fid);
    } else if let Some(sid) = pick_st {
        st.select_structure(sid);
    }
}

pub(super) fn render_left_history_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let mut jump_to: Option<usize> = None;
    win_group_box(ui, pal, tr("İşlem Geçmişi (Undo Stack)", "History (Undo Stack)"), |ui| {
        ui.label(
            egui::RichText::new(tr(
                "Herhangi bir adıma tıklayarak o duruma geri dönebilirsiniz.",
                "Click any step to restore the design to that state.",
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
        ui.add_space(5.0);
        if st.undo_stack.is_empty() {
            ui.label(
                egui::RichText::new(tr("Henüz kayıtlı işlem yok.", "No recorded actions yet."))
                    .size(11.5)
                    .color(pal.text_muted),
            );
            return;
        }
        let labels: Vec<(usize, String)> = st
            .undo_stack
            .iter()
            .enumerate()
            .rev()
            .map(|(i, e)| (i, e.label.clone()))
            .collect();
        for (row, (idx, lbl)) in labels.into_iter().enumerate() {
            let bg = if row % 2 == 1 { pal.row_alt } else { pal.group_bg };
            let resp = egui::Frame::new()
                .fill(bg)
                .corner_radius(CornerRadius::same(2))
                .inner_margin(Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(format!("#{}: {}", idx + 1, lbl))
                                .size(11.5)
                                .color(pal.text_primary),
                        )
                        .truncate(),
                    );
                })
                .response
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                jump_to = Some(idx);
            }
        }
    });
    if let Some(idx) = jump_to {
        st.restore_history_index(idx, now);
    }
}

