use super::app_state::{AppState, AppTab};
use crate::core::i18n::{is_en, tr};
use crate::core::material_resolver::MaterialStatus;
use crate::core::room_engine::{placement_reconcile_notice, reconcile_cabinet_after_edit};
use eframe::egui::{self, Color32, CornerRadius, Margin, Pos2, Sense, Stroke, Vec2};

fn format_grouped_int(val: f32) -> String {
    let rounded = val.round() as i64;
    let negative = rounded < 0;
    let digits = rounded.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if negative {
        out.push('-');
    }
    let len = digits.len();
    for (idx, ch) in digits.chars().enumerate() {
        if idx > 0 && (len - idx) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// Classic Win32 etched vertical separator inside the status strip.
fn etched_vsep(ui: &mut egui::Ui, dark: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 18.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let x = rect.center().x;
        let (shadow, hilite) = if dark {
            (Color32::from_rgb(20, 22, 26), Color32::from_rgb(64, 70, 82))
        } else {
            (Color32::from_rgb(196, 202, 212), Color32::from_rgb(255, 255, 255))
        };
        p.line_segment(
            [Pos2::new(x - 0.5, rect.top() + 1.0), Pos2::new(x - 0.5, rect.bottom() - 1.0)],
            Stroke::new(1.0_f32, shadow),
        );
        p.line_segment(
            [Pos2::new(x + 0.5, rect.top() + 1.0), Pos2::new(x + 0.5, rect.bottom() - 1.0)],
            Stroke::new(1.0_f32, hilite),
        );
    }
}

fn toggle_btn(ui: &mut egui::Ui, active: bool, label: &str, tooltip: &str, dark: bool) -> bool {
    let (fg, bg, brd) = if active {
        if dark {
            (
                Color32::WHITE,
                Color32::from_rgb(0, 103, 192),
                Color32::from_rgb(76, 194, 255),
            )
        } else {
            (
                Color32::WHITE,
                Color32::from_rgb(0, 103, 192),
                Color32::from_rgb(0, 90, 158),
            )
        }
    } else if dark {
        (
            Color32::from_rgb(186, 196, 210),
            Color32::from_rgb(41, 44, 51),
            Color32::from_rgb(63, 70, 82),
        )
    } else {
        (
            Color32::from_rgb(45, 55, 72),
            Color32::WHITE,
            Color32::from_rgb(196, 202, 212),
        )
    };
    let btn = egui::Button::new(egui::RichText::new(label).size(11.5).strong().color(fg))
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, brd))
        .corner_radius(CornerRadius::same(3));
    ui.add(btn)
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn status_cell(
    ui: &mut egui::Ui,
    fill: Color32,
    border: Color32,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, add_contents)
        .response
}

/// Persistent Classic Windows Bottom CAD Precision, Snap, Quick-Dimension & Live BOM/Cost Status Bar.
pub fn render_bottom_status_bar(ui: &mut egui::Ui, st: &mut AppState) {
    let dark = ui.visuals().dark_mode;

    let cell_bg = if dark { Color32::from_rgb(38, 41, 48) } else { Color32::WHITE };
    let cell_brd = if dark { Color32::from_rgb(63, 70, 82) } else { Color32::from_rgb(200, 205, 213) };
    let text_primary = if dark { Color32::from_rgb(232, 236, 242) } else { Color32::from_rgb(26, 29, 33) };
    let text_muted = if dark { Color32::from_rgb(154, 165, 180) } else { Color32::from_rgb(90, 101, 119) };

    let x_col = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
    let z_col = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) };

    let sel_fg = if dark { Color32::from_rgb(125, 211, 252) } else { Color32::from_rgb(0, 90, 158) };
    let sel_bg = if dark { Color32::from_rgba_unmultiplied(0, 103, 192, 48) } else { Color32::from_rgb(220, 235, 250) };
    let sel_brd = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(138, 188, 232) };

    let cost_fg = if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) };
    let cost_bg = if dark { Color32::from_rgba_unmultiplied(16, 185, 129, 28) } else { Color32::from_rgb(230, 244, 234) };
    let cost_brd = if dark { Color32::from_rgba_unmultiplied(52, 211, 153, 105) } else { Color32::from_rgb(134, 199, 147) };

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;

        if st.active_tab == AppTab::Designer {
            // 1. Live cursor coordinates cell (mm)
            status_cell(ui, cell_bg, cell_brd, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (x_txt, z_txt) = match st.cursor_world_mm {
                        Some((x, z)) => (format!("{:>4.0}", x), format!("{:>4.0}", z)),
                        None => ("   —".into(), "   —".into()),
                    };
                    ui.label(
                        egui::RichText::new("X")
                            .monospace()
                            .size(11.0)
                            .strong()
                            .color(x_col),
                    );
                    ui.label(
                        egui::RichText::new(x_txt)
                            .monospace()
                            .size(11.5)
                            .color(text_primary),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("Z")
                            .monospace()
                            .size(11.0)
                            .strong()
                            .color(z_col),
                    );
                    ui.label(
                        egui::RichText::new(format!("{} mm", z_txt))
                            .monospace()
                            .size(11.5)
                            .color(text_primary),
                    );
                });
            })
            .on_hover_text(tr(
                "Canlı 2D/3D imleç dünya koordinatları (milimetre)",
                "Live 2D/3D cursor world coordinates (millimeters)",
            ));

            etched_vsep(ui, dark);

            // 2. Active Selection metrics + inline quick W/H/D dimension edit
            let sel_cnt = st.selected_cabinet_count();
            if sel_cnt == 1 {
                if let Some(cid) = st.selected_cabinet_id().map(|s| s.to_string()) {
                    let mut dim_changed = false;
                    let mut old_pos = (0.0, 0.0, 0.0);
                    if let Some(prj) = st.active_project_mut() {
                        if let Some(c) = prj.design.cabinets.iter_mut().find(|x| x.id == cid) {
                            old_pos = (c.x, c.y, c.z);
                            status_cell(ui, sel_bg, sel_brd, |ui| {
                                ui.label(
                                    egui::RichText::new(tr("Seçili", "Selected"))
                                        .size(11.0)
                                        .strong()
                                        .color(sel_fg),
                                );
                            })
                            .on_hover_text(tr(
                                "Seçili modülün hızlı ölçü düzenleyicisi",
                                "Quick dimension editor for selected module",
                            ));

                            let is_filler = c.category == crate::core::types::CabinetCategory::FillerStrip;
                            let min_w = if is_filler { 10.0 } else { 50.0 };
                            let min_d = if is_filler { 18.0 } else { 180.0 };
                            let w_speed = if is_filler { 1.0 } else { 10.0 };

                            ui.label(egui::RichText::new(tr("G", "W")).size(11.0).strong().color(text_muted));
                            dim_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.width)
                                        .range(min_w..=3600.0)
                                        .speed(w_speed)
                                        .suffix("mm"),
                                )
                                .on_hover_text(tr(
                                    "Seçili modül genişliği (mm)",
                                    "Selected module width (mm)",
                                ))
                                .changed();

                            ui.label(egui::RichText::new(tr("Y", "H")).size(11.0).strong().color(text_muted));
                            dim_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.height)
                                        .range(200.0..=3200.0)
                                        .speed(10.0)
                                        .suffix("mm"),
                                )
                                .on_hover_text(tr(
                                    "Seçili modül yüksekliği (mm)",
                                    "Selected module height (mm)",
                                ))
                                .changed();

                            ui.label(egui::RichText::new(tr("D", "D")).size(11.0).strong().color(text_muted));
                            dim_changed |= ui
                                .add(
                                    egui::DragValue::new(&mut c.depth)
                                        .range(min_d..=1200.0)
                                        .speed(10.0)
                                        .suffix("mm"),
                                )
                                .on_hover_text(tr(
                                    "Seçili modül derinliği (mm)",
                                    "Selected module depth (mm)",
                                ))
                                .changed();
                        }
                    }
                    if dim_changed {
                        let mut notice = None;
                        if let Some(prj) = st.active_project_mut() {
                            if let Some(res) = reconcile_cabinet_after_edit(&mut prj.design, &cid) {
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
                }
            } else if sel_cnt > 1 {
                let total_w: f32 = st
                    .active_project()
                    .map(|p| {
                        p.design
                            .cabinets
                            .iter()
                            .filter(|c| st.is_cabinet_selected(&c.id))
                            .map(|c| c.width)
                            .sum()
                    })
                    .unwrap_or(0.0);
                status_cell(ui, sel_bg, sel_brd, |ui| {
                    let multi_lbl = if is_en() {
                        format!("{} modules · Total W: {:.0} mm", sel_cnt, total_w)
                    } else {
                        format!("{} modül · Toplam G: {:.0} mm", sel_cnt, total_w)
                    };
                    ui.label(
                        egui::RichText::new(multi_lbl)
                            .size(11.5)
                            .strong()
                            .color(sel_fg),
                    );
                })
                .on_hover_text(tr(
                    "Çoklu modül seçimi aktif — toplu taşıma, hizalama veya döndürme yapabilirsiniz",
                    "Multi-module selection active — batch move, align, or rotate",
                ));
            } else {
                let cab_n = st.active_project().map(|p| p.design.cabinets.len()).unwrap_or(0);
                status_cell(ui, cell_bg, cell_brd, |ui| {
                    let scene_lbl = if is_en() {
                        format!("Modules: {}", cab_n)
                    } else {
                        format!("Modül: {}", cab_n)
                    };
                    ui.label(
                        egui::RichText::new(scene_lbl)
                            .size(11.5)
                            .color(text_muted),
                    );
                })
                .on_hover_text(tr(
                    "Aktif projedeki toplam mobilya modülü sayısı",
                    "Total cabinet modules in active project",
                ));
            }

            etched_vsep(ui, dark);

            // 3. Classic Windows Blue Active Toggle Buttons (Designer-only)
            if toggle_btn(
                ui,
                st.snap_enabled,
                tr("Snap", "Snap"),
                tr(
                    "Duvar, köşe ve komşu dolap mıknatısını aç/kapat (S)",
                    "Toggle wall, corner, and neighbor cabinet snap (S)",
                ),
                dark,
            ) {
                st.snap_enabled = !st.snap_enabled;
            }

            let grid_active = st.grid_snap_mm > 0.0;
            let grid_lbl = if grid_active {
                if is_en() {
                    format!("Grid {:.0}mm", st.grid_snap_mm)
                } else {
                    format!("Izgara {:.0}mm", st.grid_snap_mm)
                }
            } else {
                tr("Izgara: Serbest", "Grid: Free").into()
            };
            if toggle_btn(
                ui,
                grid_active,
                &grid_lbl,
                tr(
                    "Izgara adımını değiştir (10 / 25 / 50 mm / Serbest)",
                    "Cycle grid step (10 / 25 / 50 mm / Free)",
                ),
                dark,
            ) {
                st.grid_snap_mm = match st.grid_snap_mm as i32 {
                    50 => 25.0,
                    25 => 10.0,
                    10 => 0.0,
                    _ => 50.0,
                };
            }

            if toggle_btn(
                ui,
                st.xray_doors,
                tr("Röntgen", "X-Ray"),
                tr(
                    "Kapakları yarı saydam yaparak dolap içini incele (X)",
                    "Make doors translucent to inspect cabinet interiors (X)",
                ),
                dark,
            ) {
                st.xray_doors = !st.xray_doors;
            }

            if toggle_btn(
                ui,
                st.show_3d_gizmo,
                tr("Gizmo", "Gizmo"),
                tr(
                    "3D sahnede seçili mobilya üzerinde X/Y/Z taşıma oklarını göster",
                    "Show X/Y/Z move arrows on selected cabinet in 3D",
                ),
                dark,
            ) {
                st.show_3d_gizmo = !st.show_3d_gizmo;
            }

            if st.explode_pct > 0.0 {
                let (fg, bg, brd) = if dark {
                    (
                        Color32::from_rgb(251, 191, 36),
                        Color32::from_rgba_unmultiplied(245, 158, 11, 32),
                        Color32::from_rgba_unmultiplied(251, 191, 36, 120),
                    )
                } else {
                    (
                        Color32::from_rgb(180, 83, 9),
                        Color32::from_rgb(255, 248, 230),
                        Color32::from_rgb(217, 119, 6),
                    )
                };
                let exp_lbl = if is_en() {
                    format!("Explode: {:.0}%", st.explode_pct)
                } else {
                    format!("Patlat: %{:.0}", st.explode_pct)
                };
                let exp_btn = egui::Button::new(
                    egui::RichText::new(exp_lbl)
                        .size(11.0)
                        .strong()
                        .color(fg),
                )
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, brd))
                .corner_radius(CornerRadius::same(3));
                if ui
                    .add(exp_btn)
                    .on_hover_text(tr(
                        "Patlatılmış Montaj Görünümü aktif — sıfırlamak için tıklayın",
                        "Exploded Assembly View active — click to reset",
                    ))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    st.explode_pct = 0.0;
                }
            }
        } else {
            // Non-Designer tabs: clean project & module summary without 3D/2D canvas toggles
            let (prj_code, cab_n) = st
                .active_project()
                .map(|p| (p.code.clone(), p.design.cabinets.len()))
                .unwrap_or_else(|| (tr("Proje Yok", "No Project").into(), 0));
            status_cell(ui, cell_bg, cell_brd, |ui| {
                let sum_lbl = if is_en() {
                    format!("{} · {} modules", prj_code, cab_n)
                } else {
                    format!("{} · {} modül", prj_code, cab_n)
                };
                ui.label(
                    egui::RichText::new(sum_lbl)
                        .size(11.5)
                        .color(text_muted),
                );
            })
            .on_hover_text(tr(
                "Aktif proje ve toplam mobilya modülü sayısı",
                "Active project and total cabinet module count",
            ));
        }

        // 4. Right-aligned Live Cost, BOM/Nesting & Material Warning buttons
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            let total_parts: usize = st.bundle.parts.iter().map(|p| p.quantity).sum();
            let sheets = st.bundle.nesting.sheets.len();
            let eff = st.bundle.nesting.avg_utilization_pct;
            let grand = st.bundle.cost.grand_total;
            let cur = match st.db.settings.currency.as_str() {
                "USD" => "$",
                "EUR" => "€",
                _ => "₺",
            };

            let cost_btn = egui::Button::new(
                egui::RichText::new(format!("{} {}", cur, format_grouped_int(grand)))
                    .size(12.0)
                    .strong()
                    .color(cost_fg),
            )
            .fill(cost_bg)
            .stroke(Stroke::new(1.0_f32, cost_brd))
            .corner_radius(CornerRadius::same(3));
            if ui
                .add(cost_btn)
                .on_hover_text(tr(
                    "Canlı toplam proje tutarı — Teklif & Onay sekmesine git",
                    "Live total project cost — go to Quote & Approval",
                ))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                st.active_tab = AppTab::Quoting;
            }

            let bom_lbl = if is_en() {
                format!("{} parts · {} sheets ({:.0}%)", total_parts, sheets, eff)
            } else {
                format!("{} parça · {} plaka (%{:.0})", total_parts, sheets, eff)
            };
            let bom_btn = egui::Button::new(
                egui::RichText::new(bom_lbl)
                    .size(11.5)
                    .color(text_primary),
            )
            .fill(cell_bg)
            .stroke(Stroke::new(1.0_f32, cell_brd))
            .corner_radius(CornerRadius::same(3));
            if ui
                .add(bom_btn)
                .on_hover_text(tr(
                    "Canlı kesim listesi ve plaka verimliliği — İmalat & CNC sekmesine git",
                    "Live cutlist & sheet yield — go to Manufacturing & CNC",
                ))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                st.active_tab = AppTab::Manufacturing;
            }

            if st.solver_busy {
                let (fg, bg, brd) = if dark {
                    (
                        Color32::from_rgb(125, 211, 252),
                        Color32::from_rgba_unmultiplied(56, 189, 248, 26),
                        Color32::from_rgba_unmultiplied(56, 189, 248, 95),
                    )
                } else {
                    (
                        Color32::from_rgb(0, 90, 158),
                        Color32::from_rgb(232, 244, 253),
                        Color32::from_rgb(138, 188, 232),
                    )
                };
                status_cell(ui, bg, brd, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Hesaplanıyor...", "Calculating..."))
                            .size(11.0)
                            .strong()
                            .color(fg),
                    );
                })
                .on_hover_text(tr(
                    "Arka planda kesim listesi, plaka yerleşimi ve maliyet güncelleniyor",
                    "Updating cutlist, sheet nesting, and cost in background",
                ));
            }

            // Missing / Low-Stock Material Warning Button
            let issue_cnt = st.material_diagnostics.len();
            if issue_cnt > 0 {
                let has_critical = st.material_diagnostics.iter().any(|d| {
                    matches!(
                        d.status,
                        MaterialStatus::Unmapped { .. } | MaterialStatus::OutOfStock { .. }
                    )
                });
                let (fg, bg, brd) = if has_critical {
                    if dark {
                        (
                            Color32::from_rgb(248, 113, 113),
                            Color32::from_rgba_unmultiplied(239, 68, 68, 30),
                            Color32::from_rgba_unmultiplied(248, 113, 113, 110),
                        )
                    } else {
                        (
                            Color32::from_rgb(196, 43, 28),
                            Color32::from_rgb(253, 236, 234),
                            Color32::from_rgb(229, 115, 115),
                        )
                    }
                } else if dark {
                    (
                        Color32::from_rgb(251, 191, 36),
                        Color32::from_rgba_unmultiplied(245, 158, 11, 28),
                        Color32::from_rgba_unmultiplied(245, 158, 11, 105),
                    )
                } else {
                    (
                        Color32::from_rgb(180, 83, 9),
                        Color32::from_rgb(255, 248, 230),
                        Color32::from_rgb(217, 119, 6),
                    )
                };
                let warn_lbl = if is_en() {
                    format!("! {} Material Alert(s)", issue_cnt)
                } else {
                    format!("! {} Malzeme Uyarısı", issue_cnt)
                };
                let warn_btn = egui::Button::new(
                    egui::RichText::new(warn_lbl)
                        .size(11.5)
                        .strong()
                        .color(fg),
                )
                .fill(bg)
                .stroke(Stroke::new(1.0_f32, brd))
                .corner_radius(CornerRadius::same(3));
                if ui
                    .add(warn_btn)
                    .on_hover_text(tr(
                        "Eksik veya stoksuz malzemeleri çözümleme çekmecesini aç",
                        "Open material reconciliation drawer for missing/out-of-stock items",
                    ))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    st.show_material_drawer = !st.show_material_drawer;
                }
            }
        });
    });
}
