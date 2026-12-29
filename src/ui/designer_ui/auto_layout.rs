use super::{int_stepper, win_choice_button, win_group_box, win_tab_button, WinPalette};
use crate::core::i18n::{is_en, tr};
use crate::core::kitchen_generator::{
    generate_kitchen_layout, generate_wardrobe_layout, CornerStrategy, TallPlacement,
    WardrobeDoorMode,
};
use crate::ui::app_state::AppState;
use eframe::egui::{self, CornerRadius, Margin, Stroke, Vec2};

pub(super) fn render_left_auto_kitchen_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    // Crisp 2-button mode bar at top: Mutfak | Gardırop / Giyinme
    let mut mode_switched = false;
    egui::Frame::new()
        .fill(pal.tab_strip_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = 3.0;
            let btn_w = ((ui.available_width() - 3.0) * 0.5).max(70.0);
            ui.horizontal(|ui| {
                if win_tab_button(
                    ui,
                    pal,
                    tr("Mutfak", "Kitchen"),
                    st.auto_gen_mode == 0,
                    false,
                    btn_w,
                    25.0,
                )
                .clicked()
                    && st.auto_gen_mode != 0
                {
                    st.auto_gen_mode = 0;
                    mode_switched = true;
                }
                if win_tab_button(
                    ui,
                    pal,
                    tr("Gardırop / Giyinme", "Wardrobe / Dressing"),
                    st.auto_gen_mode == 1,
                    false,
                    btn_w,
                    25.0,
                )
                .clicked()
                    && st.auto_gen_mode != 1
                {
                    st.auto_gen_mode = 1;
                    mode_switched = true;
                }
            });
        });

    ui.add_space(6.0);

    if st.auto_gen_mode == 1 {
        let mut cfg_changed = mode_switched;

        win_group_box(
            ui,
            pal,
            tr("Gardırop / Giyinme Odası Üretici", "Wardrobe / Dressing Generator"),
            |ui| {
                ui.label(
                    egui::RichText::new(tr(
                        "Duvar köşelerini, kapı ve pencereleri okuyarak sıfır çakışmalı I/L/U gardırop ve giyinme odası yerleşimi üretir.",
                        "Reads wall corners, doors, and windows to generate clash-free I/L/U wardrobe and dressing room layouts.",
                    ))
                    .size(11.0)
                    .color(pal.text_muted),
                );
                ui.add_space(6.0);

                ui.label(
                    egui::RichText::new(tr("Kapak Tipi:", "Door Type:"))
                        .size(11.0)
                        .color(pal.text_primary),
                );
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for mode in WardrobeDoorMode::ALL {
                        let short_lbl = match mode {
                            WardrobeDoorMode::Hinged => tr("Menteşeli", "Hinged"),
                            WardrobeDoorMode::Sliding => tr("Sürgülü", "Sliding"),
                            WardrobeDoorMode::OpenDressing => tr("Açık Giyinme", "Open Dressing"),
                        };
                        let active = st.wardrobe_gen_config.door_mode == mode;
                        if win_choice_button(ui, pal, short_lbl, active, false)
                            .on_hover_text(mode.label())
                            .clicked()
                        {
                            st.wardrobe_gen_config.door_mode = mode;
                            cfg_changed = true;
                        }
                    }
                });

                ui.add_space(6.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 140.0).clamp(64.0, 108.0);
                cfg_changed |= ui
                    .add(
                        egui::Slider::new(&mut st.wardrobe_gen_config.height, 2100.0..=2650.0)
                            .step_by(10.0)
                            .suffix(" mm")
                            .text(tr("Yükseklik", "Height")),
                    )
                    .changed();
                cfg_changed |= ui
                    .add(
                        egui::Slider::new(&mut st.wardrobe_gen_config.depth, 520.0..=680.0)
                            .step_by(10.0)
                            .suffix(" mm")
                            .text(tr("Derinlik", "Depth")),
                    )
                    .changed();

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    ui.label(egui::RichText::new(tr("Modül Genişliği:", "Module Width:")).color(pal.text_primary));
                    for w in [900.0_f32, 1200.0, 1500.0, 1800.0] {
                        let active = (st.wardrobe_gen_config.preferred_width - w).abs() < 1.0;
                        if win_choice_button(ui, pal, &format!("{:.0}", w), active, false).clicked() {
                            st.wardrobe_gen_config.preferred_width = w;
                            cfg_changed = true;
                        }
                    }
                });
                cfg_changed |= ui
                    .add(
                        egui::Slider::new(&mut st.wardrobe_gen_config.preferred_width, 600.0..=1800.0)
                            .step_by(50.0)
                            .suffix(" mm")
                            .text(tr("Özel En", "Custom W")),
                    )
                    .changed();

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("İç Çekmece (0..4):", "Inner Drawers (0..4):"))
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if int_stepper(ui, pal, &mut st.wardrobe_gen_config.inner_drawers, 0, 4) {
                            cfg_changed = true;
                        }
                    });
                });

                ui.add_space(4.0);
                cfg_changed |= ui
                    .checkbox(&mut st.wardrobe_gen_config.has_rod, tr("Askı Borusu", "Hanging Rod"))
                    .changed();
                cfg_changed |= ui
                    .checkbox(
                        &mut st.wardrobe_gen_config.include_top_bridge,
                        tr("Kapı Üstü Yüklük Ekle", "Add Over-Door Top Bridge"),
                    )
                    .changed();
            },
        );

        ui.add_space(6.0);

        win_group_box(ui, pal, tr("Canlı Önizleme & Uygula", "Live Preview & Apply"), |ui| {
            let mut preview_on = st.gen_preview.is_some();
            if ui
                .checkbox(&mut preview_on, tr("Canlı 3D/2D Önizleme", "Live 3D/2D Preview"))
                .changed()
            {
                if preview_on {
                    if let Some(p) = st.active_project() {
                        st.gen_preview = Some(generate_wardrobe_layout(&p.design, &st.wardrobe_gen_config));
                    }
                } else {
                    st.gen_preview = None;
                }
            }
            if cfg_changed && st.gen_preview.is_some() {
                if let Some(p) = st.active_project() {
                    st.gen_preview = Some(generate_wardrobe_layout(&p.design, &st.wardrobe_gen_config));
                }
            }

            if let Some(ref prev) = st.gen_preview {
                ui.label(
                    egui::RichText::new(if is_en() {
                        format!("Preview: {} wardrobe modules ready", prev.len())
                    } else {
                        format!("Önizleme: {} gardırop modülü hazır", prev.len())
                    })
                    .strong()
                    .color(pal.accent),
                );
            }

            ui.add_space(6.0);
            let avail_w = ui.available_width().max(150.0);
            let apply_btn = egui::Button::new(
                egui::RichText::new(tr("Gardırop Yerleşimini Uygula", "Apply Wardrobe Layout"))
                    .strong()
                    .size(12.0)
                    .color(pal.text_on_accent),
            )
            .fill(pal.accent)
            .stroke(Stroke::new(1.0_f32, pal.accent))
            .corner_radius(CornerRadius::same(3));
            if ui.add_sized([avail_w, 30.0], apply_btn).clicked() {
                let generated = st
                    .gen_preview
                    .take()
                    .or_else(|| st.active_project().map(|p| generate_wardrobe_layout(&p.design, &st.wardrobe_gen_config)));
                if let Some(cabs) = generated {
                    let n = cabs.len();
                    st.push_undo_named(if is_en() {
                        format!("Auto Wardrobe ({} modules)", n)
                    } else {
                        format!("Otomatik Gardırop ({} modül)", n)
                    });
                    if let Some(p) = st.active_project_mut() {
                        p.design.cabinets = cabs;
                    }
                    st.clear_selection();
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("Auto wardrobe layout applied: {} modules.", n)
                        } else {
                            format!("Otomatik gardırop yerleşimi uygulandı: {} modül.", n)
                        },
                        now,
                    );
                }
            }
            if st.gen_preview.is_some() {
                ui.add_space(4.0);
                if ui.small_button(tr("Önizlemeyi İptal Et", "Clear Preview")).clicked() {
                    st.gen_preview = None;
                }
            }
        });
        return;
    }

    let mut cfg_changed = mode_switched;

    win_group_box(ui, pal, tr("Kural Tabanlı Mutfak Üretici", "Rule-Based Kitchen Generator"), |ui| {
        ui.label(
            egui::RichText::new(tr(
                "Duvar köşelerini, su vanasını, pencereyi ve kapıyı okuyarak sıfır çakışmalı I/L/U mutfak yerleşimi üretir.",
                "Reads wall corners, water lines, windows, and doors to generate clash-free I/L/U kitchen layouts.",
            ))
            .size(11.0)
            .color(pal.text_muted),
        );
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("Modül Adımı:", "Module Step:")).color(pal.text_primary));
            if win_choice_button(ui, pal, "600mm", (st.gen_config.preferred_module_width - 600.0).abs() < 1.0, false).clicked() {
                st.gen_config.preferred_module_width = 600.0;
                cfg_changed = true;
            }
            if win_choice_button(ui, pal, "800mm", (st.gen_config.preferred_module_width - 800.0).abs() < 1.0, false).clicked() {
                st.gen_config.preferred_module_width = 800.0;
                cfg_changed = true;
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr("Köşe Tipi:", "Corner Type:")).color(pal.text_primary));
            if win_choice_button(
                ui,
                pal,
                tr("L-Köşe", "L-Corner"),
                st.gen_config.corner_strategy == CornerStrategy::LCorner900,
                false,
            )
            .clicked()
            {
                st.gen_config.corner_strategy = CornerStrategy::LCorner900;
                cfg_changed = true;
            }
            if win_choice_button(
                ui,
                pal,
                tr("Kör", "Blind"),
                st.gen_config.corner_strategy == CornerStrategy::BlindCorner,
                false,
            )
            .clicked()
            {
                st.gen_config.corner_strategy = CornerStrategy::BlindCorner;
                cfg_changed = true;
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(tr("Boy Dolap:", "Tall Unit:")).color(pal.text_primary));
            for tp in [TallPlacement::AutoEnd, TallPlacement::RightEnd, TallPlacement::LeftEnd, TallPlacement::None] {
                if win_choice_button(ui, pal, tp.label(), st.gen_config.tall_placement == tp, false).clicked() {
                    st.gen_config.tall_placement = tp;
                    cfg_changed = true;
                }
            }
        });
        ui.add_space(6.0);
        ui.spacing_mut().slider_width = (ui.available_width() - 140.0).clamp(64.0, 108.0);
        cfg_changed |= ui
            .add(
                egui::Slider::new(&mut st.gen_config.base_depth, 480.0..=650.0)
                    .text(tr("Alt Derinlik", "Base Depth")),
            )
            .changed();
        cfg_changed |= ui
            .add(
                egui::Slider::new(&mut st.gen_config.upper_elevation, 1360.0..=1620.0)
                    .text(tr("Üst Kot", "Wall Elev.")),
            )
            .changed();
        cfg_changed |= ui
            .add(
                egui::Slider::new(&mut st.gen_config.upper_height, 540.0..=960.0)
                    .text(tr("Üst Yükseklik", "Wall Height")),
            )
            .changed();
        cfg_changed |= ui
            .add(
                egui::Slider::new(&mut st.gen_config.drawer_ratio, 0.0..=1.0)
                    .text(tr("Çekmece Oranı", "Drawer Ratio")),
            )
            .changed();

        ui.add_space(4.0);
        cfg_changed |= ui
            .checkbox(
                &mut st.gen_config.include_upper,
                tr("Üst Dolaplar & Davlumbaz", "Wall Cabinets & Hood"),
            )
            .changed();
        cfg_changed |= ui
            .checkbox(
                &mut st.gen_config.include_dishwasher,
                tr("Bulaşık Makinesi (Evye Yanı)", "Dishwasher (Next to Sink)"),
            )
            .changed();
        cfg_changed |= ui
            .checkbox(&mut st.gen_config.include_fridge, tr("Buzdolabı Kabini", "Fridge Housing"))
            .changed();
        cfg_changed |= ui
            .checkbox(&mut st.gen_config.include_oven_tall, tr("Ankastre Fırın Boy", "Built-In Oven Tower"))
            .changed();
        cfg_changed |= ui
            .checkbox(
                &mut st.gen_config.include_island,
                tr("Mutfak Adası Ekle (Oda Ortası)", "Add Kitchen Island (Center)"),
            )
            .changed();
    });

    ui.add_space(6.0);

    win_group_box(ui, pal, tr("Canlı Önizleme & Uygula", "Live Preview & Apply"), |ui| {
        let mut preview_on = st.gen_preview.is_some();
        if ui
            .checkbox(&mut preview_on, tr("Canlı 3D/2D Önizleme", "Live 3D/2D Preview"))
            .on_hover_text(tr(
                "Sürgü ve seçenekler değiştikçe 3D/2D önizlemeyi anında günceller",
                "Updates 3D/2D preview live as sliders and options change",
            ))
            .changed()
        {
            if preview_on {
                if let Some(p) = st.active_project() {
                    st.gen_preview = Some(generate_kitchen_layout(&p.design, &st.gen_config));
                }
            } else {
                st.gen_preview = None;
            }
        }
        if cfg_changed && st.gen_preview.is_some() {
            if let Some(p) = st.active_project() {
                st.gen_preview = Some(generate_kitchen_layout(&p.design, &st.gen_config));
            }
        }

        if let Some(ref prev) = st.gen_preview {
            ui.label(
                egui::RichText::new(if is_en() {
                    format!("Preview: {} modules ready", prev.len())
                } else {
                    format!("Önizleme: {} modül hazır", prev.len())
                })
                .strong()
                .color(pal.accent),
            );
        }

        ui.add_space(6.0);
        let avail_w = ui.available_width().max(150.0);
        let apply_btn = egui::Button::new(
            egui::RichText::new(tr("Mutfağı Sahneye Uygula", "Apply Kitchen Layout"))
                .strong()
                .size(12.0)
                .color(pal.text_on_accent),
        )
        .fill(pal.accent)
        .stroke(Stroke::new(1.0_f32, pal.accent))
        .corner_radius(CornerRadius::same(3));
        if ui.add_sized([avail_w, 30.0], apply_btn).clicked() {
            let generated = st
                .gen_preview
                .take()
                .or_else(|| st.active_project().map(|p| generate_kitchen_layout(&p.design, &st.gen_config)));
            if let Some(cabs) = generated {
                let n = cabs.len();
                st.push_undo_named(if is_en() {
                    format!("Auto Kitchen ({} modules)", n)
                } else {
                    format!("Otomatik Mutfak ({} modül)", n)
                });
                if let Some(p) = st.active_project_mut() {
                    p.design.cabinets = cabs;
                }
                st.clear_selection();
                st.save_active_project();
                st.notify(
                    if is_en() {
                        format!("Auto kitchen layout applied: {} modules.", n)
                    } else {
                        format!("Otomatik mutfak yerleşimi uygulandı: {} modül.", n)
                    },
                    now,
                );
            }
        }
        if st.gen_preview.is_some() {
            ui.add_space(4.0);
            if ui.small_button(tr("Önizlemeyi İptal Et", "Clear Preview")).clicked() {
                st.gen_preview = None;
            }
        }
    });
}

