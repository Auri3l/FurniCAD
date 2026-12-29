use super::{
    align_hood_over_hob, door_swing_label, int_stepper, render_material_swatch_combo,
    win_choice_button, win_group_box, WinPalette,
};
use crate::core::cabinet_engine::{create_cabinet_from_preset, create_custom_cabinet_preset};
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::resolve_cabinet_placement;
use crate::core::types::*;
use crate::ui::app_state::{AppState, CustomCabinetDraft};
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

fn mat_color_preview(mats: &[MaterialItem], id: &str, fallback: Color32) -> Color32 {
    mats.iter()
        .find(|m| m.id == id)
        .map(|m| Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], 255))
        .unwrap_or(fallback)
}


fn render_custom_cabinet_preview(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    draft: &CustomCabinetDraft,
    mats: &[MaterialItem],
) {
    let front_col = mat_color_preview(mats, &draft.front_material_id, pal.cad_carcass);
    let body_col = mat_color_preview(mats, &draft.body_material_id, pal.cad_carcass);

    // Technical White Blueprint Paper (`#FAFBFD`) with crisp `#1E293B` / `#0067C0` CAD lines
    egui::Frame::new()
        .fill(pal.paper_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(5))
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(180.0);
            let preview_h = 160.0_f32;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(avail_w, preview_h), Sense::hover());
            let painter = ui.painter_at(rect);

            // Fine technical CAD paper grid
            let step = 16.0_f32;
            let mut gx = rect.left();
            while gx < rect.right() {
                painter.line_segment(
                    [Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())],
                    Stroke::new(1.0_f32, pal.paper_grid),
                );
                gx += step;
            }
            let mut gy = rect.top();
            while gy < rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), gy), Pos2::new(rect.right(), gy)],
                    Stroke::new(1.0_f32, pal.paper_grid),
                );
                gy += step;
            }

            let left_ep_mm = match draft.left_end_panel {
                EndPanelMode::None => 0.0_f32,
                EndPanelMode::GlassSide => 10.0_f32,
                _ => 22.0_f32,
            };
            let right_ep_mm = match draft.right_end_panel {
                EndPanelMode::None => 0.0_f32,
                EndPanelMode::GlassSide => 10.0_f32,
                _ => 22.0_f32,
            };

            let cab_w = draft.width.max(150.0);
            let cab_h = draft.height.max(200.0);
            let plinth_h = draft.plinth_height.clamp(0.0, cab_h * 0.45);
            let total_w = cab_w + left_ep_mm + right_ep_mm;

            let pad_x = 18.0_f32;
            let pad_top = 22.0_f32;
            let pad_bot = 22.0_f32;
            let draw_w = (rect.width() - pad_x * 2.0).max(40.0);
            let draw_h = (rect.height() - pad_top - pad_bot).max(40.0);
            let scale = (draw_w / total_w).min(draw_h / cab_h);

            let px_total_w = total_w * scale;
            let px_h = cab_h * scale;
            let px_left_ep = left_ep_mm * scale;
            let px_right_ep = right_ep_mm * scale;
            let px_cab_w = cab_w * scale;
            let px_plinth = plinth_h * scale;
            let px_box_h = (px_h - px_plinth).max(4.0);

            let origin_x = rect.center().x - px_total_w * 0.5;
            let floor_y = rect.bottom() - pad_bot;
            let top_y = floor_y - px_h;
            let body_left = origin_x + px_left_ep;
            let body_right = body_left + px_cab_w;
            let body_bot = floor_y - px_plinth;

            // Floor baseline
            painter.line_segment(
                [Pos2::new(rect.left() + 8.0, floor_y), Pos2::new(rect.right() - 8.0, floor_y)],
                Stroke::new(1.2_f32, pal.text_muted),
            );

            // Plinth recessed strip
            if px_plinth >= 1.5 {
                let p_rect = Rect::from_min_max(Pos2::new(body_left + 2.0, body_bot), Pos2::new(body_right - 2.0, floor_y));
                painter.rect_filled(p_rect, 1.0_f32, pal.cad_plinth);
                painter.rect_stroke(p_rect, 1.0_f32, Stroke::new(1.0_f32, pal.cad_ink), StrokeKind::Inside);
            }

            // Carcass body background
            let body_rect = Rect::from_min_max(Pos2::new(body_left, top_y), Pos2::new(body_right, body_bot));
            let back_fill = if draft.back_type == BackType::None {
                pal.paper_bg
            } else {
                Color32::from_rgba_unmultiplied(body_col.r(), body_col.g(), body_col.b(), 52)
            };
            painter.rect_filled(body_rect, 1.0_f32, back_fill);

            // Diagonal hatch hint when BackType::None (open back)
            if draft.back_type == BackType::None {
                let hcol = Color32::from_rgba_unmultiplied(pal.text_muted.r(), pal.text_muted.g(), pal.text_muted.b(), 64);
                let step_h = 12.0_f32;
                let mut x = body_rect.left();
                while x < body_rect.right() {
                    let p0 = Pos2::new(x, body_rect.top());
                    let dx = (body_rect.right() - x).min(body_rect.height());
                    painter.line_segment([p0, Pos2::new(x + dx, body_rect.top() + dx)], Stroke::new(1.0_f32, hcol));
                    x += step_h;
                }
            }

            // Carcass frame walls (18mm scaled, min 2.2px) with crisp CAD ink outline
            let board_px = (18.0_f32 * scale).clamp(2.2, 5.0);
            let carcass_col = Color32::from_rgba_unmultiplied(body_col.r(), body_col.g(), body_col.b(), 215);
            let ink_stroke = Stroke::new(1.0_f32, pal.cad_ink);

            let left_wall = Rect::from_min_max(Pos2::new(body_left, top_y), Pos2::new(body_left + board_px, body_bot));
            let right_wall = Rect::from_min_max(Pos2::new(body_right - board_px, top_y), Pos2::new(body_right, body_bot));
            let bot_wall = Rect::from_min_max(Pos2::new(body_left, body_bot - board_px), Pos2::new(body_right, body_bot));
            for wrect in [left_wall, right_wall, bot_wall] {
                painter.rect_filled(wrect, 0.0_f32, carcass_col);
                painter.rect_stroke(wrect, 0.0_f32, ink_stroke, StrokeKind::Inside);
            }

            // Top panel according to TopPanelMode
            match draft.top_panel_mode {
                TopPanelMode::Open => {
                    let mut dx = body_left + 3.0;
                    while dx < body_right - 4.0 {
                        painter.line_segment(
                            [Pos2::new(dx, top_y), Pos2::new((dx + 5.0).min(body_right - 2.0), top_y)],
                            Stroke::new(1.1_f32, pal.text_muted),
                        );
                        dx += 9.0;
                    }
                }
                TopPanelMode::Stretchers => {
                    let srect = Rect::from_min_max(
                        Pos2::new(body_left + board_px, top_y),
                        Pos2::new(body_right - board_px, top_y + board_px * 0.85),
                    );
                    painter.rect_filled(srect, 0.0_f32, pal.cad_carcass);
                    painter.rect_stroke(srect, 0.0_f32, Stroke::new(0.8_f32, pal.cad_ink), StrokeKind::Inside);
                }
                TopPanelMode::SolidTop | TopPanelMode::Auto => {
                    let trect = Rect::from_min_max(Pos2::new(body_left, top_y), Pos2::new(body_right, top_y + board_px));
                    painter.rect_filled(trect, 0.0_f32, carcass_col);
                    painter.rect_stroke(trect, 0.0_f32, ink_stroke, StrokeKind::Inside);
                }
            }

            let inner_l = body_left + board_px;
            let inner_r = body_right - board_px;
            let inner_t = top_y + board_px;
            let inner_b = body_bot - board_px;
            let inner_w = (inner_r - inner_l).max(2.0);
            let inner_h = (inner_b - inner_t).max(2.0);

            // Internal vertical dividers (section_count: 1..=6)
            let sections = draft.section_count.clamp(1, 6);
            for s in 1..sections {
                let div_x = inner_l + inner_w * (s as f32 / sections as f32);
                let drect = Rect::from_min_max(
                    Pos2::new(div_x - board_px * 0.45, inner_t),
                    Pos2::new(div_x + board_px * 0.45, inner_b),
                );
                painter.rect_filled(drect, 0.0_f32, carcass_col);
                painter.rect_stroke(drect, 0.0_f32, Stroke::new(0.8_f32, pal.cad_ink), StrokeKind::Inside);
            }

            // Shelves (0..=12) across each section
            let shelves = draft.shelf_count.clamp(0, 12);
            if shelves > 0 {
                let (sh_col, sh_thick, is_glass) = match draft.shelf_mode {
                    ShelfMaterialMode::ClearGlass => (pal.glass_accent, 2.2_f32, true),
                    ShelfMaterialMode::SmokedGlass => (Color32::from_rgb(51, 114, 148), 2.2_f32, true),
                    ShelfMaterialMode::Front => (front_col, (board_px * 0.85).max(1.8), false),
                    _ => (pal.cad_ink, (board_px * 0.8).max(1.6), false),
                };
                for i in 1..=shelves {
                    let sy = inner_t + inner_h * (i as f32 / (shelves + 1) as f32);
                    painter.line_segment(
                        [Pos2::new(inner_l + 1.0, sy), Pos2::new(inner_r - 1.0, sy)],
                        Stroke::new(sh_thick, sh_col),
                    );
                    if is_glass {
                        painter.line_segment(
                            [Pos2::new(inner_l + 4.0, sy - 1.2), Pos2::new(inner_r - 4.0, sy - 1.2)],
                            Stroke::new(0.9_f32, pal.glass_bg),
                        );
                    }
                }
            }

            // Drawers (0..=8)
            let drawers = draft.drawer_count.clamp(0, 8);
            let doors = draft.door_count.clamp(0, 6);
            let drawer_top_y = if drawers > 0 && doors > 0 {
                top_y + px_box_h * 0.55
            } else if drawers > 0 {
                top_y
            } else {
                body_bot
            };
            if drawers > 0 {
                let dh = ((body_bot - drawer_top_y) / drawers as f32).max(4.0);
                let drw_fill = Color32::from_rgba_unmultiplied(front_col.r(), front_col.g(), front_col.b(), 105);
                for d_idx in 0..drawers {
                    let dy0 = drawer_top_y + d_idx as f32 * dh + 1.0;
                    let dy1 = (drawer_top_y + (d_idx + 1) as f32 * dh - 1.0).max(dy0 + 1.0);
                    let dr = Rect::from_min_max(Pos2::new(body_left + 1.5, dy0), Pos2::new(body_right - 1.5, dy1));
                    painter.rect_filled(dr, 1.0_f32, drw_fill);
                    painter.rect_stroke(dr, 1.0_f32, Stroke::new(1.0_f32, pal.cad_ink), StrokeKind::Inside);
                    let hw = (dr.width() * 0.24).clamp(8.0, 26.0);
                    let hy = dr.center().y;
                    painter.line_segment(
                        [Pos2::new(dr.center().x - hw * 0.5, hy), Pos2::new(dr.center().x + hw * 0.5, hy)],
                        Stroke::new(1.6_f32, pal.cad_ink),
                    );
                }
            }

            // Doors (0..=6) — translucent schematic overlay so shelves & dividers remain visible
            if doors > 0 {
                let door_bot_y = if drawers > 0 { drawer_top_y - 1.0 } else { body_bot };
                let dw = px_cab_w / doors as f32;
                let door_alpha = if draft.door_profile == DoorProfile::Glass { 22 } else { 68 };
                let door_fill = Color32::from_rgba_unmultiplied(front_col.r(), front_col.g(), front_col.b(), door_alpha);
                for i in 0..doors {
                    let dx0 = body_left + i as f32 * dw + 1.0;
                    let dx1 = (body_left + (i + 1) as f32 * dw - 1.0).max(dx0 + 2.0);
                    let dr = Rect::from_min_max(Pos2::new(dx0, top_y + 1.0), Pos2::new(dx1, door_bot_y - 1.0));
                    painter.rect_filled(dr, 1.0_f32, door_fill);
                    painter.rect_stroke(dr, 1.0_f32, Stroke::new(1.1_f32, pal.cad_ink), StrokeKind::Inside);

                    if draft.door_profile == DoorProfile::Glass {
                        let inset = (dr.width() * 0.16).clamp(3.0, 7.0);
                        let gr = dr.shrink(inset);
                        if gr.width() > 3.0 && gr.height() > 4.0 {
                            painter.rect_filled(gr, 1.0_f32, Color32::from_rgba_unmultiplied(2, 132, 199, 44));
                            painter.rect_stroke(gr, 1.0_f32, Stroke::new(0.9_f32, pal.glass_accent), StrokeKind::Inside);
                        }
                    } else if matches!(draft.door_profile, DoorProfile::Shaker | DoorProfile::CncFramed) {
                        let inset = (dr.width() * 0.15).clamp(3.0, 6.0);
                        let sr = dr.shrink(inset);
                        if sr.width() > 3.0 && sr.height() > 4.0 {
                            painter.rect_stroke(
                                sr,
                                1.0_f32,
                                Stroke::new(0.85_f32, pal.text_muted),
                                StrokeKind::Inside,
                            );
                        }
                    }

                    // Swing indicator lines in crisp Windows Blue & handle tick in CAD ink
                    let swing_col = Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), 175);
                    if draft.door_swing == DoorSwing::Lift {
                        painter.line_segment([dr.left_bottom(), Pos2::new(dr.center().x, dr.top() + 2.0)], Stroke::new(0.9_f32, swing_col));
                        painter.line_segment([dr.right_bottom(), Pos2::new(dr.center().x, dr.top() + 2.0)], Stroke::new(0.9_f32, swing_col));
                    } else if draft.door_swing == DoorSwing::Sliding {
                        let mid = dr.center();
                        painter.line_segment([Pos2::new(mid.x - 6.0, mid.y), Pos2::new(mid.x + 6.0, mid.y)], Stroke::new(1.1_f32, swing_col));
                    } else {
                        let hinge_left = match draft.door_swing {
                            DoorSwing::Left => true,
                            DoorSwing::Right => false,
                            _ => {
                                if doors == 3 {
                                    i == 0
                                } else {
                                    i % 2 == 0
                                }
                            }
                        };
                        let hx = if hinge_left { dr.right() - 3.5 } else { dr.left() + 3.5 };
                        let hy = dr.center().y;
                        let hlen = (dr.height() * 0.16).clamp(5.0, 14.0);
                        painter.line_segment(
                            [Pos2::new(hx, hy - hlen * 0.5), Pos2::new(hx, hy + hlen * 0.5)],
                            Stroke::new(1.6_f32, pal.cad_ink),
                        );
                        if hinge_left {
                            painter.line_segment([dr.left_top(), Pos2::new(dr.right() - 1.0, hy)], Stroke::new(0.8_f32, swing_col));
                            painter.line_segment([dr.left_bottom(), Pos2::new(dr.right() - 1.0, hy)], Stroke::new(0.8_f32, swing_col));
                        } else {
                            painter.line_segment([dr.right_top(), Pos2::new(dr.left() + 1.0, hy)], Stroke::new(0.8_f32, swing_col));
                            painter.line_segment([dr.right_bottom(), Pos2::new(dr.left() + 1.0, hy)], Stroke::new(0.8_f32, swing_col));
                        }
                    }
                }
            }

            // Decorative Left & Right End Panels (Yan Kapamalar)
            let draw_end_panel = |mode: EndPanelMode, x0: f32, x1: f32, tag: &str| {
                if mode == EndPanelMode::None {
                    return;
                }
                let ep_bot = if mode == EndPanelMode::FullToFloor { floor_y } else { body_bot };
                let ep_rect = Rect::from_min_max(Pos2::new(x0, top_y), Pos2::new(x1, ep_bot));
                let (fill, stroke_col) = match mode {
                    EndPanelMode::GlassSide => (Color32::from_rgba_unmultiplied(2, 132, 199, 95), pal.glass_accent),
                    EndPanelMode::ShakerMatch => (front_col, pal.accent),
                    EndPanelMode::FullToFloor => (front_col, pal.accent),
                    _ => (front_col, pal.accent),
                };
                painter.rect_filled(ep_rect, 1.0_f32, fill);
                painter.rect_stroke(ep_rect, 1.0_f32, Stroke::new(1.4_f32, stroke_col), StrokeKind::Inside);
                painter.text(
                    Pos2::new(ep_rect.center().x, floor_y + 9.0),
                    egui::Align2::CENTER_CENTER,
                    tag,
                    FontId::proportional(9.5),
                    stroke_col,
                );
            };
            draw_end_panel(draft.left_end_panel, origin_x, body_left, tr("SOL", "L"));
            draw_end_panel(
                draft.right_end_panel,
                body_right,
                body_right + px_right_ep,
                tr("SAĞ", "R"),
            );

            // Top dimension readout & summary tags
            let dim_txt = format!("{:.0} × {:.0} × {:.0} mm", draft.width, draft.height, draft.depth);
            painter.text(
                Pos2::new(rect.left() + 6.0, rect.top() + 9.0),
                egui::Align2::LEFT_CENTER,
                dim_txt,
                FontId::proportional(10.5),
                pal.cad_ink,
            );
            let mut tags = vec![
                format!("{}{}", draft.door_count, tr("K", "D")),
                format!("{}{}", draft.shelf_count, tr("R", "S")),
            ];
            if draft.drawer_count > 0 {
                tags.push(format!("{}{}", draft.drawer_count, tr("Ç", "Dr")));
            }
            if draft.section_count > 1 {
                tags.push(format!("{}{}", draft.section_count, tr("B", "Sec")));
            }
            if matches!(draft.shelf_mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass) {
                tags.push(tr("Cam", "Glass").into());
            }
            let side_tag = match (draft.left_end_panel != EndPanelMode::None, draft.right_end_panel != EndPanelMode::None) {
                (true, true) => Some(tr("Sol+Sağ Yan", "L+R End")),
                (true, false) => Some(tr("Sol Yan", "L End")),
                (false, true) => Some(tr("Sağ Yan", "R End")),
                (false, false) => None,
            };
            if let Some(st_txt) = side_tag {
                tags.push(st_txt.into());
            }
            painter.text(
                Pos2::new(rect.right() - 6.0, rect.top() + 9.0),
                egui::Align2::RIGHT_CENTER,
                tags.join(" · "),
                FontId::proportional(10.0),
                pal.accent,
            );
        });
}

pub(super) fn render_left_custom_builder_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    let mats = st.db.materials.clone();

    // Quick-preset chips in Windows GroupBox
    win_group_box(ui, pal, tr("Hızlı Şablonlar", "Quick Presets"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (idx, lbl) in [
                (0usize, tr("3 Kapaklı 1 Raflı", "3-Door 1-Shelf")),
                (1usize, tr("Cam Raflı Vitrin", "Glass Shelf Vitrine")),
                (2usize, tr("Yan Kapamalı Konsol", "End-Panel Console")),
                (3usize, tr("Açık Kitaplık", "Open Bookshelf")),
            ] {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(lbl).size(11.0).color(pal.text_primary))
                            .fill(pal.btn_bg)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(3)),
                    )
                    .clicked()
                {
                    let bm = st.custom_builder.body_material_id.clone();
                    let fm = st.custom_builder.front_material_id.clone();
                    let preset = create_custom_cabinet_preset(
                        "draft",
                        idx,
                        0.0,
                        0.0,
                        &bm,
                        &fm,
                        "mat_arkalik_8",
                        "band_antrasit_08",
                    );
                    st.custom_builder.apply_from_cabinet(&preset);
                }
            }
            for (cat, lbl) in [
                (
                    CabinetCategory::HingedWardrobe,
                    tr("3 Kapaklı Gardırop (1200×2400)", "3-Door Wardrobe (1200×2400)"),
                ),
                (
                    CabinetCategory::DressingOpen,
                    tr("Açık Giyinme (900×2400)", "Open Dressing (900×2400)"),
                ),
            ] {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(lbl).size(11.0).color(pal.text_primary))
                            .fill(pal.btn_bg)
                            .stroke(Stroke::new(1.0_f32, pal.border))
                            .corner_radius(CornerRadius::same(3)),
                    )
                    .clicked()
                {
                    let bm = st.custom_builder.body_material_id.clone();
                    let fm = st.custom_builder.front_material_id.clone();
                    let mut preset = create_cabinet_from_preset(
                        "draft",
                        cat,
                        0.0,
                        0.0,
                        &bm,
                        &fm,
                        "mat_arkalik_8",
                        "band_antrasit_08",
                    );
                    preset.name = lbl.to_string();
                    preset.top_panel_mode = TopPanelMode::SolidTop;
                    preset.left_end_panel = EndPanelMode::FrontMatch;
                    preset.right_end_panel = EndPanelMode::FrontMatch;
                    st.custom_builder.apply_from_cabinet(&preset);
                }
            }
            let hood_btn = egui::Button::new(
                egui::RichText::new(tr("Önden Ahşaplı Davlumbaz (600)", "Front Wood Hood (600)"))
                    .size(11.0)
                    .strong()
                    .color(pal.accent),
            )
            .fill(pal.active_bg)
            .stroke(Stroke::new(1.0_f32, pal.accent))
            .corner_radius(CornerRadius::same(3));
            if ui
                .add(hood_btn)
                .on_hover_text(tr(
                    "Önden ahşap alınlıklı, 2 bağlantı kayıtlı (yan gövdesiz) 600 mm davlumbazı tek tıkla sahneye ekler",
                    "Adds a 600 mm front wood fascia range hood with 2 mounting rails (no side panels) in one click",
                ))
                .clicked()
            {
                let bm = st.custom_builder.body_material_id.clone();
                let fm = st.custom_builder.front_material_id.clone();
                st.push_undo_named(tr(
                    "Önden Ahşaplı Davlumbaz (600) Eklendi",
                    "Added Front Wood Hood (600)",
                ));
                let new_id = gen_id("cab");
                let mut aligned_to_hob = false;
                if let Some(prj) = st.active_project_mut() {
                    let count = prj.design.cabinets.len() as f32;
                    let init_x = (120.0 + (count * 220.0) % (prj.design.width - 600.0).max(300.0)).round();
                    let mut cab = create_cabinet_from_preset(
                        &new_id,
                        CabinetCategory::Hood,
                        init_x,
                        120.0,
                        &bm,
                        &fm,
                        "mat_arkalik_8",
                        "band_antrasit_08",
                    );
                    cab.name = tr("Önden Ahşaplı Davlumbaz (600)", "Front Wood Hood (600)").to_string();
                    cab.width = 600.0;
                    cab.hood_config.style = HoodStyle::FrontWoodFascia;
                    cab.hood_config.include_side_panels = false;
                    cab.hood_config.fascia_height_mm = 220.0;
                    cab.hood_config.rail_width_mm = 100.0;
                    if align_hood_over_hob(&mut cab, &prj.design) {
                        aligned_to_hob = true;
                    } else {
                        let res = resolve_cabinet_placement(&cab, &prj.design, 200.0);
                        cab.x = res.x;
                        cab.y = res.y;
                        cab.z = res.z;
                        cab.rotation_y = res.rotation_y;
                    }
                    prj.design.cabinets.push(cab);
                }
                st.select_single_cabinet(new_id);
                st.save_active_project();
                if aligned_to_hob {
                    st.notify(
                        tr(
                            "Önden Ahşaplı Davlumbaz ocağın üzerine hizalandı.",
                            "Front Wood Hood aligned above hob.",
                        ),
                        now,
                    );
                } else {
                    st.notify(
                        tr(
                            "Önden Ahşaplı Davlumbaz (600) sahneye eklendi.",
                            "Front Wood Hood (600) added to room.",
                        ),
                        now,
                    );
                }
            }
        });
    });

    ui.add_space(5.0);

    // Live interactive 2D front schematic preview on white blueprint paper
    render_custom_cabinet_preview(ui, pal, &st.custom_builder, &mats);
    ui.add_space(6.0);

    // GroupBox 1: Ölçü & İsim
    win_group_box(ui, pal, tr("Ölçü & İsim", "Dimensions & Name"), |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut st.custom_builder.name)
                .desired_width(ui.available_width())
                .hint_text(tr("Özel dolap adı...", "Custom cabinet name...")),
        );
        ui.add_space(5.0);
        egui::Grid::new("custom_dims_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Genişlik", "Width")).size(11.5).color(pal.text_muted));
                ui.add(egui::DragValue::new(&mut st.custom_builder.width).range(200.0..=3600.0).speed(10.0).suffix(" mm"));
                ui.end_row();
                ui.label(egui::RichText::new(tr("Yükseklik", "Height")).size(11.5).color(pal.text_muted));
                ui.add(egui::DragValue::new(&mut st.custom_builder.height).range(250.0..=2800.0).speed(10.0).suffix(" mm"));
                ui.end_row();
                ui.label(egui::RichText::new(tr("Derinlik", "Depth")).size(11.5).color(pal.text_muted));
                ui.add(egui::DragValue::new(&mut st.custom_builder.depth).range(200.0..=900.0).speed(10.0).suffix(" mm"));
                ui.end_row();
                ui.label(egui::RichText::new(tr("Baza", "Plinth")).size(11.5).color(pal.text_muted));
                ui.add(egui::DragValue::new(&mut st.custom_builder.plinth_height).range(0.0..=250.0).speed(5.0).suffix(" mm"));
                ui.end_row();
            });
    });

    ui.add_space(5.0);

    // GroupBox 2: Kapak, Raf & Bölme
    win_group_box(ui, pal, tr("Kapak, Raf & Bölme", "Doors, Shelves & Sections"), |ui| {
        egui::Grid::new("custom_parts_grid")
            .num_columns(2)
            .striped(true)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Kapak (0..6)", "Doors (0..6)")).color(pal.text_primary));
                int_stepper(ui, pal, &mut st.custom_builder.door_count, 0, 6);
                ui.end_row();

                ui.label(egui::RichText::new(tr("Raf (0..12)", "Shelves (0..12)")).color(pal.text_primary));
                int_stepper(ui, pal, &mut st.custom_builder.shelf_count, 0, 12);
                ui.end_row();

                ui.label(egui::RichText::new(tr("Çekmece (0..8)", "Drawers (0..8)")).color(pal.text_primary));
                int_stepper(ui, pal, &mut st.custom_builder.drawer_count, 0, 8);
                ui.end_row();

                ui.label(egui::RichText::new(tr("Bölme (1..6)", "Sections (1..6)")).color(pal.text_primary));
                int_stepper(ui, pal, &mut st.custom_builder.section_count, 1, 6);
                ui.end_row();
            });

        ui.add_space(5.0);
        ui.label(egui::RichText::new(tr("Raf Tipi:", "Shelf Material:")).size(11.0).color(pal.text_muted));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for (mode, lbl) in [
                (ShelfMaterialMode::Body, tr("Ahşap", "Wood")),
                (ShelfMaterialMode::Front, tr("Kapak Rengi", "Front Color")),
                (ShelfMaterialMode::ClearGlass, tr("Şeffaf Cam", "Clear Glass")),
                (ShelfMaterialMode::SmokedGlass, tr("Füme Cam", "Smoked Glass")),
            ] {
                let active = st.custom_builder.shelf_mode == mode;
                let is_glass = matches!(mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass);
                if win_choice_button(ui, pal, lbl, active, is_glass).clicked() {
                    st.custom_builder.shelf_mode = mode;
                }
            }
        });

        if st.custom_builder.door_count > 0 {
            ui.add_space(5.0);
            egui::Grid::new("custom_door_meta")
                .num_columns(2)
                .striped(true)
                .spacing([6.0, 4.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(tr("Profil", "Profile")).color(pal.text_muted));
                    egui::ComboBox::from_id_salt("cb_door_prof")
                        .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                        .truncate()
                        .selected_text(st.custom_builder.door_profile.label())
                        .show_ui(ui, |ui| {
                            for pr in DoorProfile::ALL {
                                ui.selectable_value(&mut st.custom_builder.door_profile, pr, pr.label());
                            }
                        });
                    ui.end_row();
                    ui.label(egui::RichText::new(tr("Açılış", "Swing")).color(pal.text_muted));
                    egui::ComboBox::from_id_salt("cb_door_sw")
                        .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                        .truncate()
                        .selected_text(door_swing_label(st.custom_builder.door_swing))
                        .show_ui(ui, |ui| {
                            for sw in [DoorSwing::Double, DoorSwing::Left, DoorSwing::Right, DoorSwing::Lift, DoorSwing::Sliding] {
                                ui.selectable_value(&mut st.custom_builder.door_swing, sw, door_swing_label(sw));
                            }
                        });
                    ui.end_row();
                });
        }
    });

    ui.add_space(5.0);

    // GroupBox 3: Yan Kapama & Gövde
    win_group_box(ui, pal, tr("Yan Kapama & Gövde", "End Panels & Carcass"), |ui| {
        egui::Grid::new("custom_carcass_grid")
            .num_columns(2)
            .striped(true)
            .spacing([6.0, 5.0])
            .show(ui, |ui| {
                ui.label(egui::RichText::new(tr("Sol Yan", "Left End")).color(pal.text_primary));
                egui::ComboBox::from_id_salt("cb_left_ep")
                    .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                    .truncate()
                    .selected_text(st.custom_builder.left_end_panel.label())
                    .show_ui(ui, |ui| {
                        for ep in EndPanelMode::ALL {
                            ui.selectable_value(&mut st.custom_builder.left_end_panel, ep, ep.label());
                        }
                    });
                ui.end_row();

                ui.label(egui::RichText::new(tr("Sağ Yan", "Right End")).color(pal.text_primary));
                egui::ComboBox::from_id_salt("cb_right_ep")
                    .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                    .truncate()
                    .selected_text(st.custom_builder.right_end_panel.label())
                    .show_ui(ui, |ui| {
                        for ep in EndPanelMode::ALL {
                            ui.selectable_value(&mut st.custom_builder.right_end_panel, ep, ep.label());
                        }
                    });
                ui.end_row();

                ui.label(egui::RichText::new(tr("Üst Tabla", "Top Panel")).color(pal.text_primary));
                egui::ComboBox::from_id_salt("cb_top_mode")
                    .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                    .truncate()
                    .selected_text(st.custom_builder.top_panel_mode.label())
                    .show_ui(ui, |ui| {
                        for tm in TopPanelMode::ALL {
                            ui.selectable_value(&mut st.custom_builder.top_panel_mode, tm, tm.label());
                        }
                    });
                ui.end_row();

                ui.label(egui::RichText::new(tr("Arkalık", "Back Panel")).color(pal.text_primary));
                egui::ComboBox::from_id_salt("cb_back_type")
                    .width((ui.available_width() - 4.0).clamp(100.0, 145.0))
                    .truncate()
                    .selected_text(st.custom_builder.back_type.label())
                    .show_ui(ui, |ui| {
                        for bt in BackType::ALL {
                            ui.selectable_value(&mut st.custom_builder.back_type, bt, bt.label());
                        }
                    });
                ui.end_row();
            });

        ui.add_space(5.0);
        ui.horizontal(|ui| {
            if ui.small_button(tr("İki Yana Kapama", "Both End Panels")).clicked() {
                st.custom_builder.left_end_panel = EndPanelMode::FrontMatch;
                st.custom_builder.right_end_panel = EndPanelMode::FrontMatch;
            }
            if ui.small_button(tr("Kaldır", "Clear")).clicked() {
                st.custom_builder.left_end_panel = EndPanelMode::None;
                st.custom_builder.right_end_panel = EndPanelMode::None;
            }
        });
    });

    ui.add_space(5.0);

    // GroupBox 4: Malzeme
    win_group_box(ui, pal, tr("Malzeme", "Materials"), |ui| {
        render_material_swatch_combo(
            ui,
            pal,
            "cb_front_mat",
            tr("Kapak", "Front"),
            &mut st.custom_builder.front_material_id,
            &mats,
        );
        ui.add_space(4.0);
        render_material_swatch_combo(
            ui,
            pal,
            "cb_body_mat",
            tr("Gövde", "Body"),
            &mut st.custom_builder.body_material_id,
            &mats,
        );
    });

    ui.add_space(7.0);

    // Primary Windows Blue Action Button
    let avail_w = ui.available_width().max(160.0);
    let add_btn = egui::Button::new(
        egui::RichText::new(tr("+ Özel Dolabı Sahneye Ekle", "+ Add Custom Cabinet"))
            .strong()
            .size(12.5)
            .color(pal.text_on_accent),
    )
    .fill(pal.accent)
    .stroke(Stroke::new(1.0_f32, pal.accent))
    .corner_radius(CornerRadius::same(3));

    if ui.add_sized([avail_w, 32.0], add_btn).clicked() {
        let draft = st.custom_builder.clone();
        let cab_name = if draft.name.trim().is_empty() {
            tr("Özel Parametrik Dolap", "Custom Parametric Cabinet").to_string()
        } else {
            draft.name.clone()
        };
        st.push_undo_named(format!(
            "{}: {}",
            tr("Özel Dolap Eklendi", "Added Custom Cabinet"),
            cab_name
        ));
        let new_id = gen_id("cab");
        if let Some(prj) = st.active_project_mut() {
            let count = prj.design.cabinets.len() as f32;
            let init_x = (120.0 + (count * 220.0) % (prj.design.width - draft.width).max(300.0)).round();
            let mut cab = create_cabinet_from_preset(
                &new_id,
                CabinetCategory::Custom,
                init_x,
                120.0,
                &draft.body_material_id,
                &draft.front_material_id,
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            cab.name = cab_name.clone();
            cab.width = draft.width;
            cab.height = draft.height;
            cab.depth = draft.depth;
            cab.plinth_height = draft.plinth_height;
            if cab.plinth_height <= 0.1 {
                cab.base_support = BaseSupportMode::None;
            }
            cab.door_count = draft.door_count.clamp(0, 6);
            cab.shelf_count = draft.shelf_count.clamp(0, 12);
            cab.drawer_count = draft.drawer_count.clamp(0, 8);
            cab.section_count = draft.section_count.clamp(1, 6);
            cab.door_profile = draft.door_profile;
            cab.door_swing = draft.door_swing;
            if draft.door_swing == DoorSwing::Sliding {
                cab.door_style = DoorStyle::Sliding;
            }
            cab.shelf_mode = draft.shelf_mode;
            cab.left_end_panel = draft.left_end_panel;
            cab.right_end_panel = draft.right_end_panel;
            cab.top_panel_mode = draft.top_panel_mode;
            cab.back_type = draft.back_type;

            let res = resolve_cabinet_placement(&cab, &prj.design, 200.0);
            cab.x = res.x;
            cab.y = res.y;
            cab.z = res.z;
            cab.rotation_y = res.rotation_y;
            prj.design.cabinets.push(cab);
        }
        st.select_single_cabinet(new_id);
        st.save_active_project();
        st.notify(
            if is_en() {
                format!("Custom cabinet added: {}", cab_name)
            } else {
                format!("Özel dolap eklendi: {}", cab_name)
            },
            now,
        );
    }
}

