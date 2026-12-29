use super::{render_material_swatch_combo, win_group_box, win_panel_header, WinPalette};
use crate::core::custom_solid::{build_filleted_polygon, polygon_area_mm2, polygon_bounds, solid_preset};
use crate::core::i18n::{is_en, tr};
use crate::core::types::*;
use crate::ui::app_state::AppState;
use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Pos2, Sense, Stroke, StrokeKind, Vec2};

pub fn render_custom_cad(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    let pal = WinPalette::from_dark(ui.visuals().dark_mode);

    win_panel_header(
        ui,
        &pal,
        tr(
            "Özel Parça CAD (2D → 3D Masa / Sandalye / Başlık)",
            "Custom Part CAD (2D → 3D Table / Chair / Headboard)",
        ),
        |_| {},
    );
    ui.add_space(5.0);

    egui::Frame::new()
        .fill(pal.ribbon_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                for (i, lbl) in [
                    (0, tr("Organik Ada Masa", "Organic Island Table")),
                    (1, tr("Elips Sehpa", "Ellipse Coffee Table")),
                    (2, tr("Kavisli Sandalye", "Curved Chair")),
                    (3, tr("Kemerli Başlık", "Arched Headboard")),
                ] {
                    let btn = egui::Button::new(egui::RichText::new(format!("+ {}", lbl)).size(11.5).color(pal.text_primary))
                        .fill(pal.btn_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3));
                    if ui.add(btn).clicked() {
                        st.push_undo_named(format!("{}: {}", tr("Özel Parça", "Custom Part"), lbl));
                        if let Some(p) = st.active_project_mut() {
                            let item = solid_preset(&gen_id("sol"), i, "mat_masif_mese");
                            p.design.solids.push(item);
                            st.selected_solid_idx = p.design.solids.len().saturating_sub(1);
                        }
                        st.save_active_project();
                        st.notify(
                            if is_en() {
                                format!("Added {}.", lbl)
                            } else {
                                format!("{} eklendi.", lbl)
                            },
                            now,
                        );
                    }
                }
            });
        });

    ui.add_space(6.0);

    let solid_count = st.active_project().map(|p| p.design.solids.len()).unwrap_or(0);
    if solid_count == 0 {
        win_group_box(ui, &pal, tr("Özel 2D → 3D Parçalar", "Custom 2D → 3D Parts"), |ui| {
            ui.label(
                egui::RichText::new(tr(
                    "Henüz özel 2D→3D parça yok. Yukarıdaki hazır formlardan ekleyebilirsiniz.",
                    "No custom 2D→3D parts yet. Add one from the presets above.",
                ))
                .color(pal.text_muted),
            );
        });
        return;
    }
    if st.selected_solid_idx >= solid_count {
        st.selected_solid_idx = 0;
    }
    let mats = st.db.materials.clone();
    let sel_idx = st.selected_solid_idx;
    let mut new_sel = sel_idx;
    let mut changed = false;
    let mut del_idx = None;
    let Some(p) = st.active_project_mut() else { return };

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_min_width(215.0);
            ui.set_max_width(225.0);
            win_group_box(ui, &pal, tr("Parça Listesi", "Part List"), |ui| {
                for (i, s) in p.design.solids.iter().enumerate() {
                    let active = new_sel == i;
                    let bg = if active {
                        pal.active_bg
                    } else if i % 2 == 1 {
                        pal.row_alt
                    } else {
                        pal.group_bg
                    };
                    let resp = egui::Frame::new()
                        .fill(bg)
                        .stroke(Stroke::new(
                            1.0_f32,
                            if active { pal.accent } else { Color32::TRANSPARENT },
                        ))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(format!("{} ({:.0}mm)", s.name, s.thickness))
                                    .size(11.5)
                                    .color(if active { pal.accent } else { pal.text_primary }),
                            );
                        })
                        .response
                        .interact(Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        new_sel = i;
                    }
                }
            });
        });

        ui.add_space(6.0);

        let sol = &p.design.solids[sel_idx];
        let sm = build_filleted_polygon(&sol.profile, sol.fillet_radius, 5);
        let (x0, y0, x1, y1) = polygon_bounds(&sm);
        let area_m2 = polygon_area_mm2(&sm) / 1_000_000.0;
        let preview_size = Vec2::new((ui.available_width() - 285.0).max(260.0), 400.0);
        let (rect, _) = ui.allocate_exact_size(preview_size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3.0_f32, pal.paper_bg);
        painter.rect_stroke(rect, 3.0_f32, Stroke::new(1.0_f32, pal.border), StrokeKind::Inside);

        // Subtle CAD paper grid
        let gstep = 24.0_f32;
        let mut gx = rect.left();
        while gx < rect.right() {
            painter.line_segment([Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())], Stroke::new(1.0_f32, pal.paper_grid));
            gx += gstep;
        }
        let mut gy = rect.top();
        while gy < rect.bottom() {
            painter.line_segment([Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)], Stroke::new(1.0_f32, pal.paper_grid));
            gy += gstep;
        }

        let pw = (x1 - x0).max(1.0);
        let ph = (y1 - y0).max(1.0);
        let sc = ((rect.width() - 60.0) / pw).min((rect.height() - 60.0) / ph);
        let cx = rect.center().x - pw * 0.5 * sc;
        let cy = rect.center().y + ph * 0.5 * sc;
        let pts: Vec<Pos2> = sm.iter().map(|pt| Pos2::new(cx + (pt.x - x0) * sc, cy - (pt.y - y0) * sc)).collect();
        if pts.len() >= 3 {
            painter.add(egui::Shape::convex_polygon(
                pts,
                pal.solid_fill,
                Stroke::new(2.0_f32, pal.solid_stroke),
            ));
        }
        painter.text(
            rect.left_top() + Vec2::new(12.0, 14.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "{}: {:.0} × {:.0} mm | {}: {:.2} m² | {}: {}",
                tr("Ölçü", "Size"),
                pw,
                ph,
                tr("Alan", "Area"),
                area_m2,
                tr("Köşe", "Vertices"),
                sm.len()
            ),
            FontId::proportional(11.5),
            pal.cad_ink,
        );

        ui.add_space(6.0);

        let sol_m = &mut p.design.solids[sel_idx];
        ui.vertical(|ui| {
            ui.set_min_width(255.0);
            win_group_box(ui, &pal, tr("Parça Özellikleri", "Part Properties"), |ui| {
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut sol_m.name).desired_width(ui.available_width()))
                    .changed();
                ui.add_space(5.0);
                egui::Grid::new("sol_props")
                    .num_columns(2)
                    .striped(true)
                    .spacing([8.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(tr("Kalınlık (mm)", "Thickness (mm)")).color(pal.text_primary));
                        changed |= ui.add(egui::DragValue::new(&mut sol_m.thickness).range(8.0..=80.0)).changed();
                        ui.end_row();
                        ui.label(egui::RichText::new(tr("Köşe Radyus", "Corner Radius")).color(pal.text_primary));
                        changed |= ui.add(egui::DragValue::new(&mut sol_m.fillet_radius).range(0.0..=150.0)).changed();
                        ui.end_row();
                        ui.label(egui::RichText::new(tr("Pah (mm)", "Chamfer (mm)")).color(pal.text_primary));
                        changed |= ui.add(egui::DragValue::new(&mut sol_m.chamfer_size).range(0.0..=15.0)).changed();
                        ui.end_row();
                        ui.label(egui::RichText::new(tr("Adet", "Quantity")).color(pal.text_primary));
                        changed |= ui.add(egui::DragValue::new(&mut sol_m.quantity).range(1..=20)).changed();
                        ui.end_row();
                        ui.label(egui::RichText::new(tr("Konum X/Y/Z", "Position X/Y/Z")).color(pal.text_primary));
                        ui.horizontal(|ui| {
                            changed |= ui.add(egui::DragValue::new(&mut sol_m.x).speed(10.0)).changed();
                            changed |= ui.add(egui::DragValue::new(&mut sol_m.y).speed(10.0)).changed();
                            changed |= ui.add(egui::DragValue::new(&mut sol_m.z).speed(10.0)).changed();
                        });
                        ui.end_row();
                    });
                ui.add_space(5.0);
                changed |= render_material_swatch_combo(
                    ui,
                    &pal,
                    "sol_mat_sw",
                    tr("Malzeme", "Material"),
                    &mut sol_m.material_id,
                    &mats,
                );
                ui.add_space(7.0);
                let del_btn = egui::Button::new(
                    egui::RichText::new(tr("× Parçayı Sil", "× Delete Part"))
                        .size(11.5)
                        .color(pal.danger),
                )
                .fill(pal.danger_bg)
                .stroke(Stroke::new(1.0_f32, pal.danger_border))
                .corner_radius(CornerRadius::same(3));
                if ui.add(del_btn).clicked() {
                    del_idx = Some(sel_idx);
                }
            });
        });
    });

    st.selected_solid_idx = new_sel;
    if let Some(di) = del_idx {
        if let Some(p) = st.active_project_mut() {
            p.design.solids.remove(di);
        }
        st.selected_solid_idx = 0;
        st.save_active_project();
    } else if changed {
        st.save_active_project();
    }
}
