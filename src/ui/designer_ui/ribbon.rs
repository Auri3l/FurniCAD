use super::{win_choice_button, win_ribbon_group, win_ribbon_separator, WinPalette};
use crate::core::cabinet_engine::apply_global_style;
use crate::core::copilot::execute_copilot_command;
use crate::core::i18n::{is_en, tr};
use crate::core::material_resolver::{
    apply_tier_style, remap_material_in_design, MaterialStatus, StyleTier,
};
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use crate::ui::app_state::AppState;
use eframe::egui::{self, Color32, CornerRadius, Margin, Sense, Stroke, StrokeKind, Vec2};

pub(super) fn render_top_ribbon(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    st: &mut AppState,
    now: f64,
) {
    // ---------------- WINDOWS ADeko / OFFICE-CAD RIBBON TOOLBAR ----------------
    egui::Frame::new()
        .fill(pal.ribbon_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);

                // Group 1: Oda Şablonu
                win_ribbon_group(ui, pal, tr("Oda Şablonu", "Room Template"), |ui| {
                    for (sh, lbl) in [
                        (RoomShape::I, "I"),
                        (RoomShape::L, "L"),
                        (RoomShape::U, "U"),
                        (RoomShape::Angled, "45°"),
                    ] {
                        let btn = egui::Button::new(
                            egui::RichText::new(lbl).size(11.5).strong().color(pal.text_primary),
                        )
                        .fill(pal.btn_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3))
                        .min_size(Vec2::new(26.0, 22.0));
                        let tip = if is_en() {
                            format!("Apply {} Room Template", lbl)
                        } else {
                            format!("{} Oda Şablonu Uygula", lbl)
                        };
                        if ui
                            .add(btn)
                            .on_hover_text(tip)
                            .clicked()
                        {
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
                        }
                    }
                });

                win_ribbon_separator(ui, pal);

                // Group 2: Düzenle (Undo / Redo / Collision)
                win_ribbon_group(ui, pal, tr("Düzenle", "Edit"), |ui| {
                    let undo_tip = st
                        .undo_stack
                        .last()
                        .map(|e| format!("{}: {} (Ctrl+Z)", tr("Geri Al", "Undo"), e.label))
                        .unwrap_or_else(|| tr("Geri alınacak işlem yok", "Nothing to undo").into());
                    let undo_btn = egui::Button::new(
                        egui::RichText::new(tr("← Geri Al", "← Undo")).size(11.5).color(pal.text_primary),
                    )
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(58.0, 22.0));
                    if ui
                        .add_enabled(!st.undo_stack.is_empty(), undo_btn)
                        .on_hover_text(undo_tip)
                        .clicked()
                    {
                        st.undo(now);
                    }
                    let redo_btn = egui::Button::new(
                        egui::RichText::new(tr("Yinele →", "Redo →")).size(11.5).color(pal.text_primary),
                    )
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(56.0, 22.0));
                    if ui
                        .add_enabled(!st.redo_stack.is_empty(), redo_btn)
                        .on_hover_text(tr("İleri Al (Ctrl+Y)", "Redo (Ctrl+Y)"))
                        .clicked()
                    {
                        st.redo(now);
                    }
                    let mut col_toggled = None;
                    if let Some(p) = st.active_project_mut() {
                        let mut col_on = p.design.collision_enabled;
                        if ui
                            .checkbox(
                                &mut col_on,
                                egui::RichText::new(tr("Çarpışma Kilidi", "Clash Lock"))
                                    .size(11.5)
                                    .color(pal.text_primary),
                            )
                            .on_hover_text(tr("Katı çarpışma kilidi", "Solid collision lock"))
                            .changed()
                        {
                            p.design.collision_enabled = col_on;
                            col_toggled = Some(col_on);
                        }
                    }
                    if let Some(col_on) = col_toggled {
                        st.save_active_project();
                        st.notify(
                            if col_on {
                                tr("Katı çarpışma kilidi AKTİF.", "Solid clash lock ACTIVE.")
                            } else {
                                tr("Çarpışma kilidi kapatıldı.", "Clash lock disabled.")
                            },
                            now,
                        );
                    }
                });

                win_ribbon_separator(ui, pal);

                // Group 3: Tasarım Araçları
                win_ribbon_group(ui, pal, tr("Tasarım Araçları", "Design Tools"), |ui| {
                    let custom_active = st.left_tab == 1;
                    let custom_btn = egui::Button::new(
                        egui::RichText::new(tr("+ Özel Dolap", "+ Custom Cab."))
                            .strong()
                            .size(11.5)
                            .color(if custom_active { pal.text_on_accent } else { pal.accent }),
                    )
                    .fill(if custom_active { pal.accent } else { pal.active_bg })
                    .stroke(Stroke::new(1.0_f32, pal.accent))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(82.0, 22.0));
                    if ui
                        .add(custom_btn)
                        .on_hover_text(tr(
                            "Özel Parametrik Dolap Tasarımcısı (kapak, cam raf, yan kapama...)",
                            "Custom Parametric Cabinet Builder (doors, glass shelves, end panels...)",
                        ))
                        .clicked()
                    {
                        st.left_tab = 1;
                    }

                    let auto_active = st.left_tab == 2;
                    let auto_btn = egui::Button::new(
                        egui::RichText::new(tr("Oto Yerleşim", "Auto-Layout"))
                            .size(11.5)
                            .color(if auto_active { pal.accent } else { pal.text_primary }),
                    )
                    .fill(if auto_active { pal.active_bg } else { pal.btn_bg })
                    .stroke(Stroke::new(1.0_f32, if auto_active { pal.accent } else { pal.border }))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(82.0, 22.0));
                    if ui
                        .add(auto_btn)
                        .on_hover_text(tr(
                            "Otomatik Mutfak ve Gardırop / Giyinme Odası Yerleşimi",
                            "Automatic Kitchen & Wardrobe / Dressing Room Layout",
                        ))
                        .clicked()
                    {
                        st.left_tab = 2;
                    }

                    let style_btn = egui::Button::new(
                        egui::RichText::new(tr("Stil Giydir", "Apply Style"))
                            .size(11.5)
                            .color(if st.show_dress_modal { pal.accent } else { pal.text_primary }),
                    )
                    .fill(if st.show_dress_modal { pal.active_bg } else { pal.btn_bg })
                    .stroke(Stroke::new(
                        1.0_f32,
                        if st.show_dress_modal { pal.accent } else { pal.border },
                    ))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(78.0, 22.0));
                    if ui.add(style_btn).clicked() {
                        st.show_dress_modal = !st.show_dress_modal;
                    }
                });

                win_ribbon_separator(ui, pal);

                // Group 4: Görünüm Düzeni
                win_ribbon_group(ui, pal, tr("Görünüm Düzeni", "Viewport Layout"), |ui| {
                    for (m, lbl) in [
                        (0, tr("Tam 3D", "Full 3D")),
                        (1, "3D + 2D"),
                        (2, tr("Tam 2D", "Full 2D")),
                        (3, tr("2D Cephe", "2D Elevation")),
                    ] {
                        let active = st.view_mode == m;
                        let btn = egui::Button::new(
                            egui::RichText::new(lbl)
                                .size(11.5)
                                .strong()
                                .color(if active { pal.text_on_accent } else { pal.text_primary }),
                        )
                        .fill(if active { pal.accent } else { pal.btn_bg })
                        .stroke(Stroke::new(1.0_f32, if active { pal.accent } else { pal.border }))
                        .corner_radius(CornerRadius::same(3))
                        .min_size(Vec2::new(46.0, 22.0));
                        if ui.add(btn).clicked() {
                            st.view_mode = m;
                        }
                    }
                });
            });

            // ---------------- SLEEK IN-APP DESIGN COPILOT BAR ----------------
            ui.add_space(4.0);
            let (div_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(div_rect, 0.0_f32, pal.border_subtle);
            ui.add_space(4.0);

            let mut run_cmd: Option<String> = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 3.0);
                ui.label(
                    egui::RichText::new(tr("Asistan:", "Copilot:"))
                        .strong()
                        .size(11.5)
                        .color(pal.accent),
                );
                let hint = tr(
                    "135° oda yap, blum uygula, ada ekle...",
                    "135° room, apply blum, add island...",
                );
                let input_w = (ui.available_width() * 0.34).clamp(180.0, 360.0);
                let te_resp = ui.add(
                    egui::TextEdit::singleline(&mut st.copilot_input)
                        .desired_width(input_w)
                        .hint_text(hint),
                );
                let enter_pressed =
                    te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let run_btn = egui::Button::new(
                    egui::RichText::new(tr("Uygula", "Run"))
                        .size(11.5)
                        .strong()
                        .color(pal.text_on_accent),
                )
                .fill(pal.accent)
                .stroke(Stroke::new(1.0_f32, pal.accent))
                .corner_radius(CornerRadius::same(3))
                .min_size(Vec2::new(54.0, 22.0));
                if (ui.add(run_btn).clicked() || enter_pressed)
                    && !st.copilot_input.trim().is_empty()
                {
                    run_cmd = Some(st.copilot_input.trim().to_string());
                }

                // Quick bilingual action chips
                for (chip_lbl, chip_cmd) in [
                    ("Blum", "blum uygula"),
                    ("Gola", "gola uygula"),
                    ("LED", "led aç"),
                    (tr("Krom Ayak", "Chrome Legs"), "krom ayak"),
                    (tr("Ergonomi", "Ergonomics"), "ergonomi"),
                ] {
                    let cbtn = egui::Button::new(
                        egui::RichText::new(chip_lbl)
                            .size(11.0)
                            .color(pal.text_primary),
                    )
                    .fill(pal.btn_bg)
                    .stroke(Stroke::new(1.0_f32, pal.border))
                    .corner_radius(CornerRadius::same(3))
                    .min_size(Vec2::new(36.0, 21.0));
                    if ui.add(cbtn).clicked() {
                        run_cmd = Some(chip_cmd.to_string());
                    }
                }

                if !st.copilot_last_reply.is_empty() {
                    let reply_preview: String = st.copilot_last_reply.chars().take(72).collect();
                    let suffix = if st.copilot_last_reply.chars().count() > 72 {
                        "..."
                    } else {
                        ""
                    };
                    egui::Frame::new()
                        .fill(pal.active_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{}{}", reply_preview, suffix))
                                    .size(10.5)
                                    .color(pal.accent),
                            )
                            .on_hover_text(&st.copilot_last_reply);
                        });
                }
            });

            if let Some(cmd) = run_cmd {
                run_copilot_bar_command(st, &cmd, now);
            }
        });
}

fn run_copilot_bar_command(st: &mut AppState, cmd: &str, now: f64) {
    let mats = st.db.materials.clone();
    let Some(mut design_draft) = st.active_project().map(|p| p.design.clone()) else {
        return;
    };
    let res = execute_copilot_command(cmd, &mut design_draft, &mats);
    st.copilot_last_reply = res.summary.clone();
    if res.modified_design {
        st.push_undo_named(format!("{}: {}", tr("Asistan", "Copilot"), cmd));
        if let Some(p) = st.active_project_mut() {
            p.design = design_draft;
        }
        st.gen_preview = None;
        st.save_active_project();
    }
    st.notify(res.summary, now);
}

fn update_style_palette_tier(
    palette: &mut ProjectStylePalette,
    tier: StyleTier,
    body_mat: Option<&str>,
    front_mat: Option<&str>,
    band_id: Option<&str>,
    door_profile: Option<DoorProfile>,
    handle_style: Option<HandleStyle>,
    clear_sub_tiers_on_global: bool,
) {
    let apply_fields = |dst: &mut TierStyleDef| {
        if let Some(m) = body_mat {
            dst.body_material_id = m.to_string();
        }
        if let Some(m) = front_mat {
            dst.front_material_id = m.to_string();
        }
        if let Some(b) = band_id {
            dst.edge_band_id = b.to_string();
        }
        if let Some(p) = door_profile {
            dst.door_profile = p;
        }
        if let Some(h) = handle_style {
            dst.handle_style = h;
        }
    };
    match tier {
        StyleTier::Global => {
            apply_fields(&mut palette.global);
            if clear_sub_tiers_on_global {
                palette.base = None;
                palette.upper = None;
                palette.tall = None;
            } else {
                for sub in [&mut palette.base, &mut palette.upper, &mut palette.tall] {
                    if let Some(ref mut s) = sub {
                        apply_fields(s);
                    }
                }
            }
        }
        StyleTier::Base => {
            let slot = palette.base.get_or_insert_with(|| palette.global.clone());
            apply_fields(slot);
        }
        StyleTier::Upper => {
            let slot = palette.upper.get_or_insert_with(|| palette.global.clone());
            apply_fields(slot);
        }
        StyleTier::Tall => {
            let slot = palette.tall.get_or_insert_with(|| palette.global.clone());
            apply_fields(slot);
        }
    }
}


pub(super) fn render_finishes_tier_bar(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let mats = st.db.materials.clone();
    let has_tier_override = st
        .active_project()
        .map(|p| match st.style_tier {
            StyleTier::Global => false,
            StyleTier::Base => p.design.style_palette.base.is_some(),
            StyleTier::Upper => p.design.style_palette.upper.is_some(),
            StyleTier::Tall => p.design.style_palette.tall.is_some(),
        })
        .unwrap_or(false);

    egui::Frame::new()
        .fill(pal.group_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                ui.label(
                    egui::RichText::new(tr("Katman / Stil Giydirme:", "Tier / Style Finishes:"))
                        .strong()
                        .size(11.5)
                        .color(pal.text_primary),
                );
                for tier in StyleTier::ALL {
                    let active = st.style_tier == tier;
                    if win_choice_button(ui, pal, tier.label(), active, false).clicked() {
                        st.style_tier = tier;
                    }
                }
                ui.separator();
                let cur_tier = st.style_tier;
                if ui.small_button(tr("Modern Antrasit", "Modern Anthracite")).clicked() {
                    st.push_undo_named(tr("Tema: Modern Antrasit", "Theme: Modern Anthracite"));
                    if let Some(p) = st.active_project_mut() {
                        if cur_tier == StyleTier::Global {
                            apply_global_style(&mut p.design, Some("mat_beyaz_sunta"), Some("mat_antrasit_mdf"), Some("band_antrasit_08"), Some(DoorProfile::Flat), Some(HandleStyle::Bar160), Some([212, 208, 200, 255]), Some(3200.0));
                            update_style_palette_tier(&mut p.design.style_palette, StyleTier::Global, Some("mat_beyaz_sunta"), Some("mat_antrasit_mdf"), Some("band_antrasit_08"), Some(DoorProfile::Flat), Some(HandleStyle::Bar160), true);
                        } else {
                            apply_tier_style(&mut p.design, cur_tier, None, Some("mat_antrasit_mdf"), Some("band_antrasit_08"), Some(DoorProfile::Flat), Some(HandleStyle::Bar160));
                            update_style_palette_tier(&mut p.design.style_palette, cur_tier, None, Some("mat_antrasit_mdf"), Some("band_antrasit_08"), Some(DoorProfile::Flat), Some(HandleStyle::Bar160), false);
                        }
                    }
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("{} -> Modern Anthracite applied.", cur_tier.label())
                        } else {
                            format!("{} -> Modern Antrasit uygulandı.", cur_tier.label())
                        },
                        now,
                    );
                }
                if ui.small_button(tr("Shaker Beyaz", "Shaker White")).clicked() {
                    st.push_undo_named(tr("Tema: Shaker Beyaz", "Theme: Shaker White"));
                    if let Some(p) = st.active_project_mut() {
                        if cur_tier == StyleTier::Global {
                            apply_global_style(&mut p.design, Some("mat_beyaz_sunta"), Some("mat_beyaz_sunta"), Some("band_beyaz_04"), Some(DoorProfile::Shaker), Some(HandleStyle::Knob), Some([68, 72, 80, 255]), Some(3900.0));
                            update_style_palette_tier(&mut p.design.style_palette, StyleTier::Global, Some("mat_beyaz_sunta"), Some("mat_beyaz_sunta"), Some("band_beyaz_04"), Some(DoorProfile::Shaker), Some(HandleStyle::Knob), true);
                        } else {
                            apply_tier_style(&mut p.design, cur_tier, None, Some("mat_beyaz_sunta"), Some("band_beyaz_04"), Some(DoorProfile::Shaker), Some(HandleStyle::Knob));
                            update_style_palette_tier(&mut p.design.style_palette, cur_tier, None, Some("mat_beyaz_sunta"), Some("band_beyaz_04"), Some(DoorProfile::Shaker), Some(HandleStyle::Knob), false);
                        }
                    }
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("{} -> Shaker White applied.", cur_tier.label())
                        } else {
                            format!("{} -> Shaker Beyaz uygulandı.", cur_tier.label())
                        },
                        now,
                    );
                }
                if ui.small_button(tr("Gola Meşe", "Gola Oak")).clicked() {
                    st.push_undo_named(tr("Tema: Gola Meşe", "Theme: Gola Oak"));
                    if let Some(p) = st.active_project_mut() {
                        if cur_tier == StyleTier::Global {
                            apply_global_style(&mut p.design, Some("mat_beyaz_sunta"), Some("mat_mese_mdf"), Some("band_mese_08"), Some(DoorProfile::Gola), Some(HandleStyle::Gola), Some([232, 230, 224, 255]), Some(4400.0));
                            update_style_palette_tier(&mut p.design.style_palette, StyleTier::Global, Some("mat_beyaz_sunta"), Some("mat_mese_mdf"), Some("band_mese_08"), Some(DoorProfile::Gola), Some(HandleStyle::Gola), true);
                        } else {
                            apply_tier_style(&mut p.design, cur_tier, None, Some("mat_mese_mdf"), Some("band_mese_08"), Some(DoorProfile::Gola), Some(HandleStyle::Gola));
                            update_style_palette_tier(&mut p.design.style_palette, cur_tier, None, Some("mat_mese_mdf"), Some("band_mese_08"), Some(DoorProfile::Gola), Some(HandleStyle::Gola), false);
                        }
                    }
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("{} -> Gola Oak applied.", cur_tier.label())
                        } else {
                            format!("{} -> Gola Meşe uygulandı.", cur_tier.label())
                        },
                        now,
                    );
                }
                if has_tier_override
                    && ui
                        .small_button(tr("← Katmanı Sıfırla", "← Reset Tier"))
                        .on_hover_text(tr(
                            "Bu katmanın özel stilini kaldırıp Genel Stil'e döndürür",
                            "Clears this tier's override and resets it to Global Style",
                        ))
                        .clicked()
                {
                    st.push_undo_named(format!(
                        "{} {}",
                        cur_tier.label(),
                        tr("Stili Sıfırlandı", "Style Reset")
                    ));
                    if let Some(p) = st.active_project_mut() {
                        match cur_tier {
                            StyleTier::Base => p.design.style_palette.base = None,
                            StyleTier::Upper => p.design.style_palette.upper = None,
                            StyleTier::Tall => p.design.style_palette.tall = None,
                            StyleTier::Global => {}
                        }
                        let g = p.design.style_palette.global.clone();
                        apply_tier_style(
                            &mut p.design,
                            cur_tier,
                            Some(&g.body_material_id),
                            Some(&g.front_material_id),
                            Some(&g.edge_band_id),
                            Some(g.door_profile),
                            Some(g.handle_style),
                        );
                    }
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("{} reset to Global Style.", cur_tier.label())
                        } else {
                            format!("{} Genel Stil'e sıfırlandı.", cur_tier.label())
                        },
                        now,
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(tr("Kapat", "Close")).clicked() {
                        st.show_dress_modal = false;
                    }
                });
            });
            ui.add_space(4.0);
            // Direct visual swatch buttons for fast 1-click front finish on selected tier
            let cur_tier = st.style_tier;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} {}:",
                        cur_tier.label(),
                        tr("Kapak Rengi", "Front Color")
                    ))
                    .size(11.0)
                    .color(pal.text_muted),
                );
                for m in mats.iter().filter(|x| x.thickness >= 16.0 && x.category != "arkalik") {
                    let sw_col = Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], 255);
                    let resp = egui::Frame::new()
                        .fill(pal.btn_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(6, 3))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 5.0;
                                let (sq, _) = ui.allocate_exact_size(Vec2::new(12.0, 12.0), Sense::hover());
                                ui.painter().rect_filled(sq, 2.0_f32, sw_col);
                                ui.painter().rect_stroke(
                                    sq,
                                    2.0_f32,
                                    Stroke::new(1.0_f32, pal.border),
                                    StrokeKind::Inside,
                                );
                                ui.label(egui::RichText::new(&m.name).size(11.0).color(pal.text_primary));
                            });
                        })
                        .response
                        .interact(Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        st.push_undo_named(format!(
                            "{} {}: {}",
                            cur_tier.label(),
                            tr("Kapak", "Front"),
                            m.name
                        ));
                        let n = st
                            .active_project_mut()
                            .map(|p| {
                                update_style_palette_tier(
                                    &mut p.design.style_palette,
                                    cur_tier,
                                    None,
                                    Some(&m.id),
                                    None,
                                    None,
                                    None,
                                    false,
                                );
                                apply_tier_style(&mut p.design, cur_tier, None, Some(&m.id), None, None, None)
                            })
                            .unwrap_or(0);
                        st.save_active_project();
                        st.notify(
                            if is_en() {
                                format!("Updated front material for {} modules: {}", n, m.name)
                            } else {
                                format!("{} modülün kapak malzemesi güncellendi: {}", n, m.name)
                            },
                            now,
                        );
                    }
                }
            });
        });
}


pub(super) fn render_material_reconciliation_drawer(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let diags = st.material_diagnostics.clone();
    let mats = st.db.materials.clone();
    // Classic Windows InfoBar (`#FFF8E6` pale amber fill + `#D97706` border + crisp dark text in Light mode)
    egui::Frame::new()
        .fill(pal.info_bg)
        .stroke(Stroke::new(1.2_f32, pal.info_border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(tr(
                        "! Malzeme & Stok Çözümleme",
                        "! Material & Stock Reconciliation",
                    ))
                    .strong()
                    .size(12.0)
                    .color(pal.warning),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(tr("Kapat", "Close")).clicked() {
                        st.show_material_drawer = false;
                    }
                });
            });
            if diags.is_empty() {
                ui.label(
                    egui::RichText::new(tr(
                        "Tüm malzemeler stok kataloğu ile eşleşiyor (OK)",
                        "All materials match stock catalog (OK)",
                    ))
                    .strong()
                    .color(pal.success),
                );
                return;
            }
            for d in &diags {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    let (badge, col) = match &d.status {
                        MaterialStatus::Unmapped { .. } => (tr("KATALOGDA YOK", "UNMAPPED"), pal.danger),
                        MaterialStatus::OutOfStock { required_sheets, .. } => {
                            let _ = required_sheets;
                            (tr("STOK TÜKENDİ", "OUT OF STOCK"), pal.danger)
                        }
                        MaterialStatus::LowStock { .. } => (tr("DÜŞÜK STOK", "LOW STOCK"), pal.warning),
                        MaterialStatus::Ok => ("OK", pal.success),
                    };
                    ui.label(egui::RichText::new(format!("[{}]", badge)).strong().size(11.0).color(col));
                    ui.label(egui::RichText::new(&d.display_name).strong().color(pal.text_primary));
                    ui.label(
                        egui::RichText::new(format!(
                            "({} {} · {} {})",
                            d.affected_cabinet_ids.len(),
                            tr("modül", "modules"),
                            d.affected_part_count,
                            tr("parça", "parts")
                        ))
                        .color(pal.text_muted),
                    );
                    if !d.affected_cabinet_ids.is_empty()
                        && ui.small_button(tr("Modülleri Seç", "Select Modules")).clicked()
                    {
                        st.set_cabinet_selection(d.affected_cabinet_ids.clone());
                    }
                    // 1-click Create Stock SKU for unmapped material
                    if matches!(d.status, MaterialStatus::Unmapped { .. })
                        && ui
                            .small_button(tr("+ Yeni Stok Kartı Oluştur", "+ Create Stock SKU"))
                            .clicked()
                    {
                        let new_mat = MaterialItem {
                            id: d.material_id.clone(),
                            code: d.material_id.to_uppercase(),
                            name: format!("{} ({})", tr("Özel Plaka", "Custom Sheet"), d.material_id),
                            category: "mdflam".into(),
                            thickness: 18.0,
                            sheet_width: 2100.0,
                            sheet_height: 2800.0,
                            has_grain: false,
                            color: [180, 185, 192, 255],
                            purchase_price: 1400.0,
                            sale_price: 1950.0,
                            stock_qty: 20.0,
                            min_stock_qty: 5.0,
                            currency: String::new(),
                            texture_path: String::new(),
                            tile_scale_mm: 600.0,
                            gloss_level: 0.25,
                            matched_edge_band_id: String::new(),
                        };
                        st.db.upsert_material(&new_mat);
                        st.mark_dirty();
                        st.ensure_bundle();
                        st.notify(
                            if is_en() {
                                format!("New stock SKU created: {}", new_mat.name)
                            } else {
                                format!("Yeni stok kartı oluşturuldu: {}", new_mat.name)
                            },
                            now,
                        );
                    }
                    // 1-click Restock (+10 sheets) for Low/OutOfStock
                    if matches!(d.status, MaterialStatus::OutOfStock { .. } | MaterialStatus::LowStock { .. })
                        && ui
                            .small_button(tr("+10 Plaka Stok Ekle", "+10 Sheets Stock"))
                            .clicked()
                    {
                        if let Some(mut m) = mats.iter().find(|x| x.id == d.material_id).cloned() {
                            m.stock_qty += 10.0;
                            st.db.upsert_material(&m);
                            st.mark_dirty();
                            st.ensure_bundle();
                            st.notify(
                                if is_en() {
                                    format!("Added +10 sheets to {} stock.", m.name)
                                } else {
                                    format!("{} stoğu +10 plaka artırıldı.", m.name)
                                },
                                now,
                            );
                        }
                    }
                });
                // Ranked 1-click Remap suggestions
                if !d.suggested_replacements.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(tr("Önerilen Değişim:", "Suggested Remap:"))
                                .size(11.0)
                                .color(pal.text_muted),
                        );
                        for rep_id in &d.suggested_replacements {
                            if let Some(rm) = mats.iter().find(|x| &x.id == rep_id) {
                                if ui
                                    .small_button(format!(
                                        "→ {} ({:.0}mm · {}:{:.0})",
                                        rm.name,
                                        rm.thickness,
                                        tr("Stok", "Stock"),
                                        rm.stock_qty
                                    ))
                                    .clicked()
                                {
                                    st.push_undo_named(format!(
                                        "{}: {} → {}",
                                        tr("Malzeme Eşle", "Remap Material"),
                                        d.material_id,
                                        rm.name
                                    ));
                                    let updated = st
                                        .active_project_mut()
                                        .map(|p| remap_material_in_design(&mut p.design, &d.material_id, &rm.id))
                                        .unwrap_or(0);
                                    st.save_active_project();
                                    st.notify(
                                        if is_en() {
                                            format!("{} references remapped to '{}'.", updated, rm.name)
                                        } else {
                                            format!("{} referans '{}' ile eşlendi.", updated, rm.name)
                                        },
                                        now,
                                    );
                                }
                            }
                        }
                    });
                }
            }
        });
}

