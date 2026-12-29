use super::app_state::{AppState, AppTab, CustomCabinetDraft, Selection};
use super::plan2d::{
    align_selected_cabinets_row, render_elevation_2d, render_plan_2d, rotate_selected_cabinets,
    snap_selected_cabinets_to_wall, Plan2DState,
};
use super::viewport3d::{render_viewport_3d, Viewport3DState};
use crate::core::cabinet_engine::{
    apply_global_style, convert_cabinet_category, create_cabinet_from_preset,
    create_custom_cabinet_preset,
};
use crate::core::custom_solid::{build_filleted_polygon, polygon_area_mm2, polygon_bounds, solid_preset};
use crate::core::i18n::{is_en, tr};
use crate::core::kitchen_generator::{
    generate_kitchen_layout, generate_wardrobe_layout, CornerStrategy, TallPlacement,
    WardrobeDoorMode,
};
use crate::core::material_resolver::{
    apply_tier_style, effective_tier_style, remap_material_in_design, MaterialStatus, StyleTier,
};
use crate::core::room_engine::{
    cabinet_world_aabb, create_room_template, create_room_with_corner_angle, detect_wall_corners,
    find_available_corner, placement_reconcile_notice, reconcile_cabinet_after_edit,
    resolve_cabinet_placement, set_wall_corner_angle, wall_length, RoomShape,
};
use crate::core::types::*;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

#[derive(Clone, Copy)]
struct WinPalette {
    ribbon_bg: Color32,
    group_bg: Color32,
    header_bar: Color32,
    section_strip: Color32,
    tab_strip_bg: Color32,
    row_alt: Color32,
    border: Color32,
    border_subtle: Color32,
    accent: Color32,
    active_bg: Color32,
    text_primary: Color32,
    text_muted: Color32,
    text_on_accent: Color32,
    warning: Color32,
    info_bg: Color32,
    info_border: Color32,
    danger: Color32,
    danger_bg: Color32,
    danger_border: Color32,
    success: Color32,
    glass_accent: Color32,
    glass_bg: Color32,
    paper_bg: Color32,
    paper_grid: Color32,
    cad_ink: Color32,
    cad_carcass: Color32,
    cad_plinth: Color32,
    input_bg: Color32,
    btn_bg: Color32,
    solid_fill: Color32,
    solid_stroke: Color32,
}

impl WinPalette {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                ribbon_bg: Color32::from_rgb(30, 34, 42),
                group_bg: Color32::from_rgb(37, 42, 52),
                header_bar: Color32::from_rgb(42, 48, 60),
                section_strip: Color32::from_rgb(45, 52, 64),
                tab_strip_bg: Color32::from_rgb(26, 30, 38),
                row_alt: Color32::from_rgb(33, 38, 47),
                border: Color32::from_rgb(62, 70, 84),
                border_subtle: Color32::from_rgb(50, 58, 70),
                accent: Color32::from_rgb(76, 166, 255),
                active_bg: Color32::from_rgb(30, 58, 92),
                text_primary: Color32::from_rgb(232, 236, 242),
                text_muted: Color32::from_rgb(154, 166, 184),
                text_on_accent: Color32::from_rgb(15, 23, 42),
                warning: Color32::from_rgb(251, 191, 36),
                info_bg: Color32::from_rgb(54, 43, 20),
                info_border: Color32::from_rgb(217, 119, 6),
                danger: Color32::from_rgb(248, 113, 113),
                danger_bg: Color32::from_rgb(68, 28, 32),
                danger_border: Color32::from_rgb(153, 56, 62),
                success: Color32::from_rgb(74, 222, 128),
                glass_accent: Color32::from_rgb(56, 189, 248),
                glass_bg: Color32::from_rgb(20, 56, 78),
                paper_bg: Color32::from_rgb(20, 25, 34),
                paper_grid: Color32::from_rgb(38, 46, 60),
                cad_ink: Color32::from_rgb(214, 222, 235),
                cad_carcass: Color32::from_rgb(120, 134, 154),
                cad_plinth: Color32::from_rgb(68, 78, 94),
                input_bg: Color32::from_rgb(24, 28, 36),
                btn_bg: Color32::from_rgb(44, 50, 62),
                solid_fill: Color32::from_rgba_unmultiplied(76, 166, 255, 55),
                solid_stroke: Color32::from_rgb(125, 195, 255),
            }
        } else {
            Self {
                ribbon_bg: Color32::from_rgb(243, 243, 243),      // #F3F3F3
                group_bg: Color32::from_rgb(255, 255, 255),       // #FFFFFF
                header_bar: Color32::from_rgb(232, 236, 239),     // #E8ECEF
                section_strip: Color32::from_rgb(237, 241, 245),  // #EDF1F5
                tab_strip_bg: Color32::from_rgb(234, 236, 239),   // #EAECEF
                row_alt: Color32::from_rgb(245, 247, 250),        // #F5F7FA
                border: Color32::from_rgb(200, 205, 213),         // #C8CDD5
                border_subtle: Color32::from_rgb(220, 225, 232),  // #DCE1E8
                accent: Color32::from_rgb(0, 103, 192),           // #0067C0 Windows Blue
                active_bg: Color32::from_rgb(220, 235, 250),      // #DCEBFA
                text_primary: Color32::from_rgb(26, 29, 33),      // #1A1D21
                text_muted: Color32::from_rgb(90, 101, 119),      // #5A6577
                text_on_accent: Color32::WHITE,
                warning: Color32::from_rgb(180, 83, 9),           // #B45309
                info_bg: Color32::from_rgb(255, 248, 230),        // #FFF8E6
                info_border: Color32::from_rgb(217, 119, 6),      // #D97706
                danger: Color32::from_rgb(196, 43, 28),           // #C42B1C
                danger_bg: Color32::from_rgb(253, 231, 233),      // #FDE7E9
                danger_border: Color32::from_rgb(229, 161, 166),  // #E5A1A6
                success: Color32::from_rgb(16, 124, 16),          // #107C10
                glass_accent: Color32::from_rgb(2, 132, 199),     // #0284C7
                glass_bg: Color32::from_rgb(224, 242, 254),       // #E0F2FE
                paper_bg: Color32::from_rgb(250, 251, 253),       // #FAFBFD
                paper_grid: Color32::from_rgb(228, 233, 240),     // #E4E9F0
                cad_ink: Color32::from_rgb(30, 41, 59),           // #1E293B
                cad_carcass: Color32::from_rgb(203, 213, 225),    // #CBD5E1
                cad_plinth: Color32::from_rgb(148, 163, 184),     // #94A3B8
                input_bg: Color32::from_rgb(255, 255, 255),
                btn_bg: Color32::from_rgb(251, 251, 253),
                solid_fill: Color32::from_rgba_unmultiplied(0, 103, 192, 42),
                solid_stroke: Color32::from_rgb(0, 103, 192),
            }
        }
    }
}

/// Classic Windows bordered GroupBox with a crisp `#EDF1F5` section title strip.
fn win_group_box(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    title: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(pal.group_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Section title strip
            egui::Frame::new()
                .fill(pal.section_strip)
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        egui::RichText::new(title)
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                });
            let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(sep_rect, 0.0_f32, pal.border_subtle);
            // Body
            egui::Frame::new()
                .fill(pal.group_bg)
                .inner_margin(Margin::symmetric(8, 7))
                .show(ui, |ui| {
                    ui.visuals_mut().faint_bg_color = pal.row_alt;
                    add_contents(ui);
                });
        });
}

/// Windows docked panel header strip (`#E8ECEF`).
fn win_panel_header(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    title: &str,
    right_ui: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(pal.header_bar)
        .inner_margin(Margin::symmetric(9, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .strong()
                        .size(12.0)
                        .color(pal.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right_ui);
            });
        });
    let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(sep_rect, 0.0_f32, pal.border);
}

/// Windows ADeko / Office-CAD Ribbon group box with compact bottom micro-label.
fn win_ribbon_group(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    caption: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(pal.group_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    add_contents(ui);
                });
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(caption)
                            .size(9.5)
                            .color(pal.text_muted),
                    );
                });
            });
        });
}

/// Vertical Win32 ribbon separator line.
fn win_ribbon_separator(ui: &mut egui::Ui, pal: &WinPalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 38.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [Pos2::new(x, rect.top() + 3.0), Pos2::new(x, rect.bottom() - 3.0)],
        Stroke::new(1.0_f32, pal.border),
    );
}

/// Sharp Windows tab button (`#FFFFFF` active tab with `#0067C0` top accent bar on `#EAECEF` tab strip).
fn win_tab_button(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    label: &str,
    active: bool,
    accent_hint: bool,
    desired_w: f32,
    height: f32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(desired_w.max(36.0), height), Sense::click());
    let hovered = resp.hovered();
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = if active {
            pal.group_bg
        } else if hovered {
            pal.active_bg
        } else {
            pal.tab_strip_bg
        };
        painter.rect_filled(rect, CornerRadius::same(2), bg);
        if active {
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, pal.border),
                StrokeKind::Inside,
            );
            // Crisp Windows Blue top accent line
            let top_bar = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top()),
                Pos2::new(rect.right() - 1.0, rect.top() + 2.5),
            );
            painter.rect_filled(top_bar, 0.0_f32, pal.accent);
        } else {
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, pal.border_subtle),
                StrokeKind::Inside,
            );
        }
        let text_col = if active {
            pal.accent
        } else if accent_hint {
            pal.accent
        } else if hovered {
            pal.text_primary
        } else {
            pal.text_muted
        };
        let clip = rect.shrink2(Vec2::new(2.0, 0.0));
        painter.with_clip_rect(clip).text(
            rect.center() + Vec2::new(0.0, if active { 1.0 } else { 0.0 }),
            egui::Align2::CENTER_CENTER,
            label,
            FontId::proportional(if active { 10.5 } else { 10.2 }),
            text_col,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn win_choice_button(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    label: &str,
    active: bool,
    glass_accent: bool,
) -> egui::Response {
    let fill = if active {
        if glass_accent { pal.glass_accent } else { pal.accent }
    } else {
        pal.btn_bg
    };
    let text_col = if active { pal.text_on_accent } else { pal.text_primary };
    let stroke_col = if active {
        if glass_accent { pal.glass_accent } else { pal.accent }
    } else {
        pal.border
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.0).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, stroke_col))
            .corner_radius(CornerRadius::same(3)),
    )
}

fn int_stepper(ui: &mut egui::Ui, pal: &WinPalette, val: &mut i32, min: i32, max: i32) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let dec_btn = egui::Button::new(egui::RichText::new("-").size(12.0).color(pal.text_primary))
            .fill(pal.btn_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .min_size(Vec2::new(22.0, 21.0));
        if ui.add_enabled(*val > min, dec_btn).clicked() {
            *val = (*val - 1).max(min);
            changed = true;
        }
        egui::Frame::new()
            .fill(pal.input_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::symmetric(6, 2))
            .show(ui, |ui| {
                if ui
                    .add(
                        egui::DragValue::new(val)
                            .range(min..=max)
                            .speed(0.1)
                            .custom_formatter(|v, _| format!("{:.0}", v)),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        let inc_btn = egui::Button::new(egui::RichText::new("+").size(12.0).color(pal.text_primary))
            .fill(pal.btn_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .min_size(Vec2::new(22.0, 21.0));
        if ui.add_enabled(*val < max, inc_btn).clicked() {
            *val = (*val + 1).min(max);
            changed = true;
        }
    });
    changed
}

fn door_style_label(s: DoorStyle) -> &'static str {
    match s {
        DoorStyle::Overlay => tr("Bindirme", "Overlay"),
        DoorStyle::Inset => tr("İçeriden (Gömme)", "Inset"),
        DoorStyle::Sliding => tr("Sürgü", "Sliding"),
    }
}

fn door_swing_label(s: DoorSwing) -> &'static str {
    match s {
        DoorSwing::Double => tr("Çift / Çoklu Kapak", "Double / Multi Door"),
        DoorSwing::Left => tr("Sola Açılır", "Left Hinged"),
        DoorSwing::Right => tr("Sağa Açılır", "Right Hinged"),
        DoorSwing::Lift => tr("Yukarı Kalkar", "Lift-Up"),
        DoorSwing::Sliding => tr("Sürgü", "Sliding"),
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

fn mat_color_preview(mats: &[MaterialItem], id: &str, fallback: Color32) -> Color32 {
    mats.iter()
        .find(|m| m.id == id)
        .map(|m| Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], 255))
        .unwrap_or(fallback)
}

/// Draws a visual material swatch picker with color square, wood-grain stripes, thickness, stock badge, and price.
fn render_material_swatch_combo(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    id_salt: &str,
    label_prefix: &str,
    current_id: &mut String,
    materials: &[MaterialItem],
) -> bool {
    let mut changed = false;
    let cur = materials.iter().find(|m| m.id == *current_id);
    let cur_text = cur
        .map(|m| format!("{}: {} ({:.0}mm)", label_prefix, m.name, m.thickness))
        .unwrap_or_else(|| {
            format!(
                "{}: ! {} ({})",
                label_prefix,
                tr("Eksik", "Missing"),
                current_id
            )
        });

    egui::ComboBox::from_id_salt(id_salt)
        .width((ui.available_width() - 2.0).clamp(110.0, 250.0))
        .truncate()
        .selected_text(cur_text)
        .show_ui(ui, |ui| {
            for m in materials {
                ui.horizontal(|ui| {
                    let (srect, _) = ui.allocate_exact_size(Vec2::new(20.0, 16.0), Sense::hover());
                    let sw_col = Color32::from_rgba_unmultiplied(m.color[0], m.color[1], m.color[2], 255);
                    ui.painter().rect_filled(srect, 2.0_f32, sw_col);
                    if m.has_grain {
                        let gcol = Color32::from_rgba_unmultiplied(0, 0, 0, 55);
                        for k in 1..=3 {
                            let y = srect.top() + srect.height() * (k as f32 / 4.0);
                            ui.painter().line_segment(
                                [Pos2::new(srect.left() + 2.0, y), Pos2::new(srect.right() - 2.0, y)],
                                Stroke::new(1.0_f32, gcol),
                            );
                        }
                    }
                    ui.painter().rect_stroke(
                        srect,
                        2.0_f32,
                        Stroke::new(1.0_f32, pal.border),
                        StrokeKind::Inside,
                    );
                    let grain_tag = if m.has_grain { "↑↓" } else { "•" };
                    let stock_tag = if m.stock_qty <= 0.0 {
                        tr("Stok:0!", "Stock:0!")
                    } else if m.stock_qty < 5.0 {
                        tr("Az", "Low")
                    } else {
                        "OK"
                    };
                    let txt = format!(
                        "{} · {:.0}mm {} [{}] ₺{:.0}",
                        m.name, m.thickness, grain_tag, stock_tag, m.sale_price
                    );
                    if ui.selectable_value(current_id, m.id.clone(), txt).changed() {
                        changed = true;
                    }
                });
            }
        });
    changed
}

pub fn render_designer(ui: &mut egui::Ui, vp: &mut Viewport3DState, p2: &mut Plan2DState, st: &mut AppState, now: f64) {
    let pal = WinPalette::from_dark(ui.visuals().dark_mode);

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
                win_ribbon_group(ui, &pal, tr("Oda Şablonu", "Room Template"), |ui| {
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

                win_ribbon_separator(ui, &pal);

                // Group 2: Düzenle (Undo / Redo / Collision)
                win_ribbon_group(ui, &pal, tr("Düzenle", "Edit"), |ui| {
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

                win_ribbon_separator(ui, &pal);

                // Group 3: Tasarım Araçları
                win_ribbon_group(ui, &pal, tr("Tasarım Araçları", "Design Tools"), |ui| {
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

                win_ribbon_separator(ui, &pal);

                // Group 4: Görünüm Düzeni
                win_ribbon_group(ui, &pal, tr("Görünüm Düzeni", "Viewport Layout"), |ui| {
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
        });
    ui.add_space(4.0);

    // 3-Tier Cascading Finishes / Global Dress Bar
    if st.show_dress_modal {
        render_finishes_tier_bar(ui, &pal, st, now);
        ui.add_space(4.0);
    }

    // Non-blocking Slide-out Material Reconciliation InfoBar
    if st.show_material_drawer {
        render_material_reconciliation_drawer(ui, &pal, st, now);
        ui.add_space(4.0);
    }

    // ---------------- CLASSIC WINDOWS DOCKED LEFT PANEL ----------------
    let dock_frame = egui::Frame::new()
        .fill(pal.ribbon_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .inner_margin(Margin::same(0));

    egui::SidePanel::left("designer_left_dock")
        .resizable(true)
        .default_width(296.0)
        .width_range(240.0..=340.0)
        .frame(dock_frame)
        .show_inside(ui, |ui| {
            let panel_inner_w = ui.available_width();
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            let left_title = match st.left_tab {
                0 => tr("Modül Kataloğu", "Module Catalog"),
                1 => tr("Özel Parametrik Dolap", "Custom Parametric Cabinet"),
                2 => tr("Otomatik Yerleşim", "Auto-Layout"),
                3 => tr("Oda & Tesisat", "Room & MEP"),
                4 => tr("Sahne Ağacı", "Scene Tree"),
                _ => tr("İşlem Geçmişi", "History"),
            };
            win_panel_header(ui, &pal, left_title, |ui| {
                if let Some(p) = st.active_project() {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} {}",
                            p.design.cabinets.len(),
                            tr("modül", "modules")
                        ))
                        .size(10.5)
                        .color(pal.text_muted),
                    );
                }
            });

            // Classic Windows Sharp 2x3 Tab Strip
            egui::Frame::new()
                .fill(pal.tab_strip_bg)
                .inner_margin(Margin::symmetric(5, 4))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let hist_lbl = if st.undo_stack.is_empty() {
                        tr("Geçmiş", "History").to_string()
                    } else {
                        format!("{} ({})", tr("Geçmiş", "History"), st.undo_stack.len())
                    };
                    let row1: [(usize, &str, bool); 3] = [
                        (0, tr("Katalog", "Catalog"), false),
                        (1, tr("Özel", "Custom"), true),
                        (2, tr("Oto", "Auto"), false),
                    ];
                    let row2: [(usize, String, bool); 3] = [
                        (3, tr("Oda", "Room").into(), false),
                        (4, tr("Sahne", "Scene").into(), false),
                        (5, hist_lbl, false),
                    ];
                    ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
                    let col_w = ((ui.available_width() - 6.0) / 3.0).max(52.0);
                    ui.horizontal(|ui| {
                        for (idx, lbl, hint) in row1 {
                            if win_tab_button(ui, &pal, lbl, st.left_tab == idx, hint, col_w, 24.0).clicked() {
                                st.left_tab = idx;
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        for (idx, lbl, hint) in row2 {
                            if win_tab_button(ui, &pal, &lbl, st.left_tab == idx, hint, col_w, 24.0).clicked() {
                                st.left_tab = idx;
                            }
                        }
                    });
                });
            let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(sep_rect, 0.0_f32, pal.border);

            egui::ScrollArea::vertical()
                .id_salt("designer_left_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let body_max_w = (panel_inner_w - 14.0).max(200.0);
                    ui.set_max_width(body_max_w);
                    egui::Frame::new().inner_margin(Margin::same(6)).show(ui, |ui| {
                        ui.set_max_width((body_max_w - 12.0).max(188.0));
                        match st.left_tab {
                            0 => render_left_catalog_tab(ui, &pal, st, now),
                            1 => render_left_custom_builder_tab(ui, &pal, st, now),
                            2 => render_left_auto_kitchen_tab(ui, &pal, st, now),
                            3 => render_left_room_mep_tab(ui, &pal, st, now),
                            4 => render_left_scene_tree_tab(ui, &pal, st),
                            _ => render_left_history_tab(ui, &pal, st, now),
                        }
                    });
                });
        });

    // ---------------- CLASSIC WINDOWS PROPERTYGRID RIGHT INSPECTOR ----------------
    egui::SidePanel::right("designer_right_dock")
        .resizable(true)
        .default_width(348.0)
        .width_range(286.0..=460.0)
        .frame(dock_frame)
        .show_inside(ui, |ui| {
            win_panel_header(ui, &pal, tr("Özellikler", "Properties"), |ui| {
                if !st.material_diagnostics.is_empty() {
                    let warn_btn = egui::Button::new(
                        egui::RichText::new(format!(
                            "! {} {}",
                            st.material_diagnostics.len(),
                            tr("Malz.", "Mat.")
                        ))
                        .size(10.5)
                        .strong()
                        .color(pal.warning),
                    )
                    .fill(pal.info_bg)
                    .stroke(Stroke::new(1.0_f32, pal.info_border))
                    .corner_radius(CornerRadius::same(3));
                    if ui.add(warn_btn).clicked() {
                        st.show_material_drawer = !st.show_material_drawer;
                    }
                }
            });

            egui::ScrollArea::vertical().id_salt("designer_right_scroll").show(ui, |ui| {
                egui::Frame::new().inner_margin(Margin::same(6)).show(ui, |ui| {
                    if st.selected_cabinet_count() > 1 {
                        render_multi_cabinet_inspector(ui, &pal, st, now);
                    } else {
                        match st.selection.clone() {
                            Selection::Cabinet(id) => render_cabinet_inspector(ui, &pal, st, &id, now),
                            Selection::Fixture(id) => render_fixture_inspector(ui, &pal, st, &id, now),
                            Selection::Structure(id) => render_structure_inspector(ui, &pal, st, &id, now),
                            Selection::None => {
                                win_group_box(ui, &pal, tr("Hızlı Başlangıç", "Quick Start"), |ui| {
                                    ui.label(
                                        egui::RichText::new(tr(
                                            "• Sol panelden Özel sekmesiyle istediğiniz kapak, cam raf ve yan kapamalı dolabı oluşturun.\n\
                                             • 3D veya 2D'de herhangi bir dolaba sağ tıklayıp kapak, raf ve yan kapamaları anında düzenleyin.\n\
                                             • 2D Plan boş alanda sürükleyerek çoklu seçim yapın.\n\
                                             • Seçili dolabın kenar tutamacından sürükleyip canlı boyutlandırın.\n\
                                             • Oto Yerleşim sekmesinden kural tabanlı otomatik mutfak veya gardırop üretin.",
                                            "• Use the Custom tab on the left to build any cabinet with doors, glass shelves, and end panels.\n\
                                             • Right-click any cabinet in 3D or 2D to quickly edit doors, shelves, and end panels.\n\
                                             • Drag across empty space in 2D Plan to marquee multi-select cabinets.\n\
                                             • Drag the side handles of a selected cabinet to resize it live.\n\
                                             • Use Auto-Layout to generate rule-based kitchens or wardrobes.",
                                        ))
                                        .size(11.5)
                                        .color(pal.text_muted),
                                    );
                                    ui.add_space(8.0);
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 28.0],
                                            egui::Button::new(
                                                egui::RichText::new(tr(
                                                    "+ Özel Dolap Tasarımcısını Aç",
                                                    "+ Open Custom Cabinet Builder",
                                                ))
                                                .strong()
                                                .size(12.0)
                                                .color(pal.text_on_accent),
                                            )
                                            .fill(pal.accent)
                                            .stroke(Stroke::new(1.0_f32, pal.accent))
                                            .corner_radius(CornerRadius::same(3)),
                                        )
                                        .clicked()
                                    {
                                        st.left_tab = 1;
                                    }
                                });
                            }
                        }
                    }
                });
            });
        });

    // ---------------- CENTER MULTI-VIEWPORT DOCK ----------------
    egui::CentralPanel::default().show_inside(ui, |ui| {
        let inv_zoom = vp.cam.invert_zoom;
        match st.view_mode {
            0 => {
                let avail = ui.available_size();
                render_viewport_3d(ui, vp, st, now, avail);
            }
            1 => {
                let total_h = ui.available_height().max(340.0);
                egui::TopBottomPanel::bottom("designer_plan_split")
                    .resizable(true)
                    .default_height((total_h * 0.44).clamp(180.0, 420.0))
                    .height_range(150.0..=(total_h - 170.0).max(160.0))
                    .show_inside(ui, |ui| {
                        let avail = ui.available_size();
                        render_plan_2d(ui, p2, st, inv_zoom, now, avail);
                    });
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    let avail = ui.available_size();
                    render_viewport_3d(ui, vp, st, now, avail);
                });
            }
            2 => {
                let avail = ui.available_size();
                render_plan_2d(ui, p2, st, inv_zoom, now, avail);
            }
            _ => {
                let avail = ui.available_size();
                render_elevation_2d(ui, st, avail);
            }
        }
    });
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

fn render_finishes_tier_bar(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_material_reconciliation_drawer(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn draw_catalog_module_icon(
    painter: &egui::Painter,
    rect: Rect,
    cat: CabinetCategory,
    pal: &WinPalette,
    hovered: bool,
) {
    let ink = if hovered { pal.accent } else { pal.cad_ink };
    let fill = if hovered { pal.active_bg } else { pal.row_alt };
    let muted = pal.text_muted;
    let s1 = Stroke::new(1.1_f32, ink);
    let s_thin = Stroke::new(0.85_f32, muted);
    let r = rect.shrink(1.5);
    let w = r.width();
    let h = r.height();

    match cat {
        CabinetCategory::Base | CabinetCategory::BlindCornerBase => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + h * 0.25),
                Pos2::new(r.right() - 1.0, r.bottom() - 2.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            // Plinth strip
            painter.line_segment(
                [Pos2::new(box_r.left() + 1.0, box_r.bottom() + 1.5), Pos2::new(box_r.right() - 1.0, box_r.bottom() + 1.5)],
                s_thin,
            );
            let mx = box_r.center().x;
            painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            if cat == CabinetCategory::BlindCornerBase {
                // Hatched blind half on left
                painter.line_segment([box_r.left_top(), Pos2::new(mx, box_r.bottom())], s_thin);
                painter.line_segment([Pos2::new(mx, box_r.top()), box_r.left_bottom()], s_thin);
            } else {
                // Two small vertical handles near center split
                let hy0 = box_r.top() + 3.0;
                let hy1 = box_r.top() + 6.5;
                painter.line_segment([Pos2::new(mx - 2.2, hy0), Pos2::new(mx - 2.2, hy1)], s1);
                painter.line_segment([Pos2::new(mx + 2.2, hy0), Pos2::new(mx + 2.2, hy1)], s1);
            }
        }
        CabinetCategory::Drawer | CabinetCategory::Hob => {
            let top_off = if cat == CabinetCategory::Hob { h * 0.28 } else { h * 0.22 };
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + top_off),
                Pos2::new(r.right() - 1.0, r.bottom() - 2.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let rows = if cat == CabinetCategory::Hob { 2 } else { 3 };
            for i in 1..rows {
                let y = box_r.top() + box_r.height() * (i as f32 / rows as f32);
                painter.line_segment([Pos2::new(box_r.left(), y), Pos2::new(box_r.right(), y)], s1);
            }
            for i in 0..rows {
                let y = box_r.top() + box_r.height() * ((i as f32 + 0.5) / rows as f32);
                painter.line_segment([Pos2::new(box_r.center().x - 2.5, y), Pos2::new(box_r.center().x + 2.5, y)], s1);
            }
            if cat == CabinetCategory::Hob {
                // Burner rings on top
                let by = box_r.top() - 2.2;
                painter.circle_stroke(Pos2::new(box_r.left() + 4.5, by), 1.6, s1);
                painter.circle_stroke(Pos2::new(box_r.right() - 4.5, by), 1.6, s1);
            }
        }
        CabinetCategory::Sink => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + h * 0.30),
                Pos2::new(r.right() - 1.0, r.bottom() - 2.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            // Recessed sink basin & faucet spout
            let basin = Rect::from_min_max(
                Pos2::new(box_r.left() + 3.0, box_r.top()),
                Pos2::new(box_r.right() - 3.0, box_r.top() + 4.5),
            );
            painter.rect_filled(basin, 1.0, pal.glass_bg);
            painter.rect_stroke(basin, 1.0, Stroke::new(1.0_f32, pal.glass_accent), StrokeKind::Inside);
            let fx = box_r.center().x;
            painter.line_segment([Pos2::new(fx, box_r.top()), Pos2::new(fx, r.top() + 1.5)], s1);
            painter.line_segment([Pos2::new(fx, r.top() + 1.5), Pos2::new(fx + 3.0, r.top() + 2.5)], s1);
            // Center door split below basin
            painter.line_segment([Pos2::new(fx, basin.bottom()), Pos2::new(fx, box_r.bottom())], s_thin);
        }
        CabinetCategory::Dishwasher => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.5, r.top() + h * 0.22),
                Pos2::new(r.right() - 1.5, r.bottom() - 2.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let ctrl_y = box_r.top() + 3.5;
            painter.line_segment([Pos2::new(box_r.left(), ctrl_y), Pos2::new(box_r.right(), ctrl_y)], s1);
            painter.circle_filled(Pos2::new(box_r.right() - 3.0, box_r.top() + 1.8), 1.0, ink);
            // Subtle water wave tick inside
            let cy = (ctrl_y + box_r.bottom()) * 0.5;
            painter.line_segment([Pos2::new(box_r.left() + 3.5, cy), Pos2::new(box_r.right() - 3.5, cy)], s_thin);
        }
        CabinetCategory::Island => {
            // Wide island with overhanging bar top + two stool dots
            let cap_r = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + h * 0.30),
                Pos2::new(r.right(), r.top() + h * 0.44),
            );
            let body_r = Rect::from_min_max(
                Pos2::new(r.left() + 2.0, cap_r.bottom()),
                Pos2::new(r.right() - 2.0, r.bottom() - 3.0),
            );
            painter.rect_filled(body_r, 1.0, fill);
            painter.rect_stroke(body_r, 1.0, s1, StrokeKind::Inside);
            painter.rect_filled(cap_r, 1.0, if hovered { pal.accent } else { pal.cad_carcass });
            painter.rect_stroke(cap_r, 1.0, s1, StrokeKind::Inside);
            let x1 = body_r.left() + body_r.width() / 3.0;
            let x2 = body_r.left() + body_r.width() * 2.0 / 3.0;
            painter.line_segment([Pos2::new(x1, body_r.top()), Pos2::new(x1, body_r.bottom())], s_thin);
            painter.line_segment([Pos2::new(x2, body_r.top()), Pos2::new(x2, body_r.bottom())], s_thin);
        }
        CabinetCategory::CornerLBase | CabinetCategory::CornerLWall | CabinetCategory::CornerWardrobe => {
            // Crisp 6-point 90-degree L-corner plan silhouette
            let arm = if cat == CabinetCategory::CornerLWall { w * 0.36 } else { w * 0.48 };
            let pts = vec![
                Pos2::new(r.left() + 1.0, r.top() + 1.0),
                Pos2::new(r.right() - 1.0, r.top() + 1.0),
                Pos2::new(r.right() - 1.0, r.top() + 1.0 + arm),
                Pos2::new(r.left() + 1.0 + arm, r.top() + 1.0 + arm),
                Pos2::new(r.left() + 1.0 + arm, r.bottom() - 1.0),
                Pos2::new(r.left() + 1.0, r.bottom() - 1.0),
            ];
            // Fill as two overlapping rects for exact L fill
            painter.rect_filled(
                Rect::from_min_max(pts[0], Pos2::new(pts[1].x, pts[2].y)),
                0.0,
                fill,
            );
            painter.rect_filled(
                Rect::from_min_max(pts[0], Pos2::new(pts[4].x, pts[4].y)),
                0.0,
                fill,
            );
            for i in 0..pts.len() {
                painter.line_segment([pts[i], pts[(i + 1) % pts.len()]], s1);
            }
            if cat == CabinetCategory::CornerWardrobe {
                // Hanging rod dot in corner
                painter.circle_filled(Pos2::new(r.left() + 5.0, r.top() + 5.0), 1.6, ink);
            }
        }
        CabinetCategory::FillerStrip => {
            let bar = Rect::from_min_max(
                Pos2::new(r.center().x - 3.5, r.top() + 2.0),
                Pos2::new(r.center().x + 3.5, r.bottom() - 2.0),
            );
            painter.rect_filled(bar, 1.0, fill);
            painter.rect_stroke(bar, 1.0, s1, StrokeKind::Inside);
            for k in 0..4 {
                let y = bar.top() + 3.0 + k as f32 * 3.5;
                if y + 2.0 < bar.bottom() {
                    painter.line_segment([Pos2::new(bar.left() + 1.0, y), Pos2::new(bar.right() - 1.0, y + 2.0)], s_thin);
                }
            }
        }
        CabinetCategory::Wall | CabinetCategory::LiftWall => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + 1.5),
                Pos2::new(r.right() - 1.0, r.top() + h * 0.62),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            if cat == CabinetCategory::LiftWall {
                // Upward lift chevron
                let c = box_r.center();
                painter.line_segment([Pos2::new(c.x - 3.5, c.y + 1.5), Pos2::new(c.x, c.y - 2.0)], s1);
                painter.line_segment([Pos2::new(c.x, c.y - 2.0), Pos2::new(c.x + 3.5, c.y + 1.5)], s1);
            } else {
                let mx = box_r.center().x;
                painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            }
        }
        CabinetCategory::Hood => {
            // Chimney flue + tapered hood canopy
            let flue = Rect::from_min_max(
                Pos2::new(r.center().x - 3.0, r.top() + 1.0),
                Pos2::new(r.center().x + 3.0, r.top() + h * 0.45),
            );
            painter.rect_filled(flue, 0.0, fill);
            painter.rect_stroke(flue, 0.0, s1, StrokeKind::Inside);
            let p0 = Pos2::new(flue.left(), flue.bottom());
            let p1 = Pos2::new(flue.right(), flue.bottom());
            let p2 = Pos2::new(r.right() - 1.0, r.top() + h * 0.72);
            let p3 = Pos2::new(r.left() + 1.0, r.top() + h * 0.72);
            painter.add(egui::Shape::convex_polygon(vec![p0, p1, p2, p3], fill, s1));
        }
        CabinetCategory::Tall | CabinetCategory::OvenTall | CabinetCategory::Fridge => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 3.0, r.top() + 1.0),
                Pos2::new(r.right() - 3.0, r.bottom() - 1.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            match cat {
                CabinetCategory::OvenTall => {
                    let ov = Rect::from_min_max(
                        Pos2::new(box_r.left() + 2.0, box_r.top() + box_r.height() * 0.34),
                        Pos2::new(box_r.right() - 2.0, box_r.top() + box_r.height() * 0.66),
                    );
                    painter.rect_filled(ov, 1.0, ink);
                }
                CabinetCategory::Fridge => {
                    let sy = box_r.top() + box_r.height() * 0.64;
                    painter.line_segment([Pos2::new(box_r.left(), sy), Pos2::new(box_r.right(), sy)], s1);
                    painter.line_segment([Pos2::new(box_r.left() + 2.2, sy - 5.0), Pos2::new(box_r.left() + 2.2, sy - 1.5)], s1);
                    painter.line_segment([Pos2::new(box_r.left() + 2.2, sy + 1.5), Pos2::new(box_r.left() + 2.2, sy + 4.5)], s1);
                }
                _ => {
                    let sy = box_r.center().y;
                    painter.line_segment([Pos2::new(box_r.left(), sy), Pos2::new(box_r.right(), sy)], s1);
                    painter.line_segment([Pos2::new(box_r.center().x, box_r.top()), Pos2::new(box_r.center().x, box_r.bottom())], s_thin);
                }
            }
        }
        CabinetCategory::Wardrobe => {
            // Wide sliding wardrobe (2 sliding panels + arrow)
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 0.5, r.top() + 1.0),
                Pos2::new(r.right() - 0.5, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let mx = box_r.center().x;
            painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            // Slide rail ticks
            let cy = box_r.center().y;
            painter.line_segment([Pos2::new(mx - 5.5, cy), Pos2::new(mx - 2.0, cy)], s1);
            painter.line_segment([Pos2::new(mx + 2.0, cy), Pos2::new(mx + 5.5, cy)], s1);
            // Bottom track
            painter.line_segment([Pos2::new(box_r.left() + 1.0, box_r.bottom() - 2.0), Pos2::new(box_r.right() - 1.0, box_r.bottom() - 2.0)], s_thin);
        }
        CabinetCategory::HingedWardrobe => {
            // Wide 3-door hinged wardrobe
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 0.5, r.top() + 1.0),
                Pos2::new(r.right() - 0.5, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let x1 = box_r.left() + box_r.width() / 3.0;
            let x2 = box_r.left() + box_r.width() * 2.0 / 3.0;
            painter.line_segment([Pos2::new(x1, box_r.top()), Pos2::new(x1, box_r.bottom())], s1);
            painter.line_segment([Pos2::new(x2, box_r.top()), Pos2::new(x2, box_r.bottom())], s1);
            let cy = box_r.center().y;
            for hx in [x1 - 1.8, x1 + 1.8, x2 + 1.8] {
                painter.line_segment([Pos2::new(hx, cy - 2.0), Pos2::new(hx, cy + 2.0)], s1);
            }
        }
        CabinetCategory::DressingOpen => {
            // Open dressing module: hanging rod on left, shelves + drawers on right
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + 1.0),
                Pos2::new(r.right() - 1.0, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, pal.paper_bg);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let mx = box_r.center().x;
            painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            // Left: hanging rod + hanger triangle
            let ry = box_r.top() + 4.5;
            painter.line_segment([Pos2::new(box_r.left() + 1.5, ry), Pos2::new(mx - 1.5, ry)], s1);
            let hx = (box_r.left() + mx) * 0.5;
            painter.line_segment([Pos2::new(hx, ry), Pos2::new(hx - 2.2, ry + 3.2)], s_thin);
            painter.line_segment([Pos2::new(hx, ry), Pos2::new(hx + 2.2, ry + 3.2)], s_thin);
            // Right: 3 shelves/drawers
            for k in 1..=3 {
                let sy = box_r.top() + box_r.height() * (k as f32 / 4.0);
                painter.line_segment([Pos2::new(mx, sy), Pos2::new(box_r.right(), sy)], s_thin);
            }
        }
        CabinetCategory::ShoeWardrobe => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 2.5, r.top() + 1.0),
                Pos2::new(r.right() - 2.5, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            for k in 1..=4 {
                let sy = box_r.top() + box_r.height() * (k as f32 / 5.0);
                painter.line_segment([Pos2::new(box_r.left() + 1.5, sy), Pos2::new(box_r.right() - 1.5, sy - 1.2)], s_thin);
            }
        }
        CabinetCategory::SlopedWardrobe => {
            let pts = vec![
                Pos2::new(r.left() + 1.0, r.top() + 1.5),
                Pos2::new(r.right() - 1.0, r.top() + h * 0.42),
                Pos2::new(r.right() - 1.0, r.bottom() - 1.5),
                Pos2::new(r.left() + 1.0, r.bottom() - 1.5),
            ];
            painter.add(egui::Shape::convex_polygon(pts, fill, s1));
            let mx = r.center().x;
            painter.line_segment([Pos2::new(mx, r.top() + h * 0.24), Pos2::new(mx, r.bottom() - 1.5)], s_thin);
        }
        CabinetCategory::TopBridgeCabinet => {
            // Wide top bridge box with subtle doorway posts beneath
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 0.5, r.top() + 1.5),
                Pos2::new(r.right() - 0.5, r.top() + h * 0.44),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let mx = box_r.center().x;
            painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            // Doorway jamb hints below
            painter.line_segment([Pos2::new(box_r.left() + 2.5, box_r.bottom() + 2.0), Pos2::new(box_r.left() + 2.5, r.bottom() - 1.0)], s_thin);
            painter.line_segment([Pos2::new(box_r.right() - 2.5, box_r.bottom() + 2.0), Pos2::new(box_r.right() - 2.5, r.bottom() - 1.0)], s_thin);
        }
        CabinetCategory::Vanity => {
            // Mirror oval above + wall-hung vanity box
            painter.circle_stroke(Pos2::new(r.center().x, r.top() + 4.5), 3.2, s_thin);
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.5, r.top() + h * 0.48),
                Pos2::new(r.right() - 1.5, r.bottom() - 3.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            painter.line_segment([Pos2::new(box_r.center().x, box_r.top()), Pos2::new(box_r.center().x, box_r.bottom())], s_thin);
        }
        CabinetCategory::Hallway => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.0, r.top() + 1.0),
                Pos2::new(r.right() - 1.0, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            let mx = box_r.center().x;
            painter.line_segment([Pos2::new(mx, box_r.top()), Pos2::new(mx, box_r.bottom())], s1);
            // Bench seat line on right + coat hook dots
            let bench_y = box_r.bottom() - 5.0;
            painter.line_segment([Pos2::new(mx, bench_y), Pos2::new(box_r.right(), bench_y)], s1);
            painter.circle_filled(Pos2::new(mx + 3.0, box_r.top() + 5.0), 1.1, ink);
            painter.circle_filled(Pos2::new(mx + 6.0, box_r.top() + 5.0), 1.1, ink);
        }
        CabinetCategory::TvUnit => {
            let tv_r = Rect::from_min_max(
                Pos2::new(r.left() + 3.0, r.top() + 2.0),
                Pos2::new(r.right() - 3.0, r.top() + h * 0.52),
            );
            painter.rect_stroke(tv_r, 1.0, s1, StrokeKind::Inside);
            let console = Rect::from_min_max(
                Pos2::new(r.left() + 0.5, r.top() + h * 0.64),
                Pos2::new(r.right() - 0.5, r.bottom() - 2.0),
            );
            painter.rect_filled(console, 1.0, fill);
            painter.rect_stroke(console, 1.0, s1, StrokeKind::Inside);
        }
        CabinetCategory::Bookshelf => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 2.5, r.top() + 1.0),
                Pos2::new(r.right() - 2.5, r.bottom() - 1.5),
            );
            painter.rect_filled(box_r, 1.0, pal.paper_bg);
            painter.rect_stroke(box_r, 1.0, s1, StrokeKind::Inside);
            for k in 1..=3 {
                let sy = box_r.top() + box_r.height() * (k as f32 / 4.0);
                painter.line_segment([Pos2::new(box_r.left(), sy), Pos2::new(box_r.right(), sy)], s1);
            }
        }
        CabinetCategory::Custom => {
            let box_r = Rect::from_min_max(
                Pos2::new(r.left() + 1.5, r.top() + 2.0),
                Pos2::new(r.right() - 1.5, r.bottom() - 2.0),
            );
            painter.rect_filled(box_r, 1.0, fill);
            painter.rect_stroke(box_r, 1.0, Stroke::new(1.2_f32, pal.accent), StrokeKind::Inside);
            painter.text(
                box_r.center(),
                egui::Align2::CENTER_CENTER,
                "+",
                FontId::proportional(11.5),
                pal.accent,
            );
        }
    }
}

fn render_catalog_module_row(
    ui: &mut egui::Ui,
    pal: &WinPalette,
    cat: CabinetCategory,
    avail_w: f32,
) -> egui::Response {
    let desired = Vec2::new(avail_w.max(150.0), 38.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = resp.hovered();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = if hovered { pal.active_bg } else { pal.group_bg };
        let border = if hovered { pal.accent } else { pal.border_subtle };
        painter.rect_filled(rect, CornerRadius::same(3), bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );

        // Left: crisp 22x22 vector CAD schematic icon
        let icon_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 7.0, rect.center().y - 11.0),
            Vec2::new(22.0, 22.0),
        );
        draw_catalog_module_icon(painter, icon_rect, cat, pal, hovered);

        // Right: clean `+` hover indicator
        let plus_rect = Rect::from_center_size(
            Pos2::new(rect.right() - 14.0, rect.center().y),
            Vec2::new(18.0, 18.0),
        );
        if hovered {
            painter.rect_filled(plus_rect, CornerRadius::same(3), pal.accent);
            painter.text(
                plus_rect.center() - Vec2::new(0.0, 0.5),
                egui::Align2::CENTER_CENTER,
                "+",
                FontId::proportional(13.0),
                pal.text_on_accent,
            );
        } else {
            painter.text(
                plus_rect.center() - Vec2::new(0.0, 0.5),
                egui::Align2::CENTER_CENTER,
                "+",
                FontId::proportional(12.5),
                pal.text_muted,
            );
        }

        // Middle: Bold module name + muted 1-line short_spec()
        let text_left = icon_rect.right() + 8.0;
        let text_right = plus_rect.left() - 6.0;
        let clip_rect = Rect::from_min_max(
            Pos2::new(text_left, rect.top() + 2.0),
            Pos2::new(text_right.max(text_left + 20.0), rect.bottom() - 2.0),
        );
        let text_painter = painter.with_clip_rect(clip_rect);
        text_painter.text(
            Pos2::new(text_left, rect.top() + 12.5),
            egui::Align2::LEFT_CENTER,
            cat.label(),
            FontId::proportional(11.5),
            if hovered { pal.accent } else { pal.text_primary },
        );
        text_painter.text(
            Pos2::new(text_left, rect.top() + 26.5),
            egui::Align2::LEFT_CENTER,
            cat.short_spec(),
            FontId::proportional(9.8),
            pal.text_muted,
        );
    }

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{}\n{} · {}\n{}",
            cat.label(),
            cat.short_spec(),
            cat.group().label(),
            tr("Sahneye eklemek için tıklayın", "Click to add to room")
        ))
}

fn render_left_catalog_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
    // Single clean top Search input — no redundant outer titled GroupBox
    egui::Frame::new()
        .fill(pal.input_bg)
        .stroke(Stroke::new(1.0_f32, pal.border))
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(egui::RichText::new(tr("Ara:", "Find:")).size(11.0).color(pal.text_muted));
                let has_query = !st.module_search.is_empty();
                let edit_w = (ui.available_width() - if has_query { 22.0 } else { 4.0 }).max(80.0);
                ui.add(
                    egui::TextEdit::singleline(&mut st.module_search)
                        .frame(false)
                        .desired_width(edit_w)
                        .hint_text(tr(
                            "Ara (evye, ada, gardırop, köşe...)",
                            "Search (sink, island, wardrobe, corner...)",
                        )),
                );
                if has_query
                    && ui
                        .add(
                            egui::Button::new(egui::RichText::new("×").size(12.0).color(pal.text_muted))
                                .frame(false)
                                .min_size(Vec2::new(18.0, 18.0)),
                        )
                        .on_hover_text(tr("Aramayı temizle", "Clear search"))
                        .clicked()
                {
                    st.module_search.clear();
                }
            });
        });

    let query = st.module_search.trim().to_lowercase();

    // Right below Search (when search is empty): 3 crisp Domain tabs (Mutfak | Gardırop | Diğer)
    if query.is_empty() {
        ui.add_space(5.0);
        egui::Frame::new()
            .fill(pal.tab_strip_bg)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::same(3))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.x = 3.0;
                let tab_w = ((ui.available_width() - 6.0) / 3.0).max(52.0);
                ui.horizontal(|ui| {
                    for dom in CatalogDomain::ALL {
                        let short_lbl = match dom {
                            CatalogDomain::Kitchen => tr("Mutfak", "Kitchen"),
                            CatalogDomain::Wardrobe => tr("Gardırop", "Wardrobe"),
                            CatalogDomain::LivingOther => tr("Diğer", "Other"),
                        };
                        let active = st.catalog_domain == dom;
                        let resp = win_tab_button(ui, pal, short_lbl, active, false, tab_w, 24.0)
                            .on_hover_text(dom.label());
                        if resp.clicked() {
                            st.catalog_domain = dom;
                            let target_grp = match dom {
                                CatalogDomain::Kitchen => PresetGroup::Alt,
                                CatalogDomain::Wardrobe => PresetGroup::Raydolap,
                                CatalogDomain::LivingOther => PresetGroup::Diger,
                            };
                            if st.module_group != target_grp {
                                st.module_group = target_grp;
                            }
                        }
                    }
                });
            });
    }

    ui.add_space(6.0);

    // Filter matching categories in canonical order
    let matched: Vec<CabinetCategory> = CabinetCategory::ALL
        .into_iter()
        .filter(|&c| {
            if query.is_empty() {
                c.domain() == st.catalog_domain
            } else {
                let grp_hit = PresetGroup::ALL
                    .iter()
                    .any(|&g| g == c.group() && g.label().to_lowercase().contains(&query));
                c.label().to_lowercase().contains(&query)
                    || c.short_spec().to_lowercase().contains(&query)
                    || c.sub_group_label().to_lowercase().contains(&query)
                    || grp_hit
            }
        })
        .collect();

    if matched.is_empty() {
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(tr("Eşleşen modül bulunamadı.", "No matching modules found."))
                    .size(11.5)
                    .color(pal.text_muted),
            );
            ui.add_space(4.0);
            if ui.small_button(tr("Aramayı Temizle", "Clear Search")).clicked() {
                st.module_search.clear();
            }
        });
        return;
    }

    // Collect distinct subgroups preserving canonical ordering
    let mut subgroups: Vec<&'static str> = Vec::new();
    for &c in &matched {
        let sg = c.sub_group_label();
        if !subgroups.contains(&sg) {
            subgroups.push(sg);
        }
    }

    let mut picked_cat: Option<CabinetCategory> = None;
    let avail_w = ui.available_width().max(150.0);

    for (sg_idx, sg) in subgroups.into_iter().enumerate() {
        if sg_idx > 0 {
            ui.add_space(5.0);
        }
        let items: Vec<CabinetCategory> = matched
            .iter()
            .copied()
            .filter(|c| c.sub_group_label() == sg)
            .collect();
        let hdr = egui::RichText::new(format!("{}  ({})", sg, items.len()))
            .strong()
            .size(11.0)
            .color(pal.text_primary);
        egui::CollapsingHeader::new(hdr)
            .id_salt(("catalog_sg", sg, !query.is_empty()))
            .default_open(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let row_w = ui.available_width().min(avail_w);
                for cat in items {
                    if render_catalog_module_row(ui, pal, cat, row_w).clicked() {
                        picked_cat = Some(cat);
                    }
                }
            });
    }

    if let Some(cat) = picked_cat {
        st.module_group = cat.group();
        st.push_undo_named(format!("{}: {}", tr("Eklendi", "Added"), cat.label()));
        let new_id = gen_id("cab");
        let mut placed_corner_angle: Option<f32> = None;
        let mut aligned_to_hob = false;
        if let Some(prj) = st.active_project_mut() {
            if cat.is_l_corner() {
                if let Some(corner) = find_available_corner(&prj.design, cat.is_wall_hung()) {
                    let mut cab = create_cabinet_from_preset(
                        &new_id,
                        cat,
                        corner.inner_pt.x.round(),
                        corner.inner_pt.y.round(),
                        "mat_beyaz_sunta",
                        "mat_antrasit_mdf",
                        "mat_arkalik_8",
                        "band_antrasit_08",
                    );
                    cab.rotation_y = corner.corner_rotation_y;
                    cab.corner_angle_deg = corner.angle_deg;
                    prj.design.cabinets.push(cab);
                    placed_corner_angle = Some(corner.angle_deg);
                }
            }
            if placed_corner_angle.is_none() {
                let mut cab = create_cabinet_from_preset(
                    &new_id,
                    cat,
                    0.0,
                    0.0,
                    "mat_beyaz_sunta",
                    "mat_antrasit_mdf",
                    "mat_arkalik_8",
                    "band_antrasit_08",
                );
                if cat == CabinetCategory::Hood && align_hood_over_hob(&mut cab, &prj.design) {
                    aligned_to_hob = true;
                } else {
                    if cat == CabinetCategory::Island {
                        cab.x = ((prj.design.width - cab.width) * 0.5).max(0.0).round();
                        cab.z = ((prj.design.depth - cab.depth) * 0.5).max(0.0).round();
                    } else {
                        let count = prj.design.cabinets.len() as f32;
                        cab.x = (120.0 + (count * 180.0) % (prj.design.width - 700.0).max(400.0)).round();
                        cab.z = 120.0;
                    }
                    let res = resolve_cabinet_placement(&cab, &prj.design, 200.0);
                    cab.x = res.x;
                    cab.y = res.y;
                    cab.z = res.z;
                    cab.rotation_y = res.rotation_y;
                    if let Some(ang) = res.snapped_corner_angle_deg {
                        cab.corner_angle_deg = ang;
                    }
                }
                prj.design.cabinets.push(cab);
            }
        }
        st.select_single_cabinet(new_id);
        st.save_active_project();
        if let Some(ang) = placed_corner_angle {
            st.notify(
                if is_en() {
                    format!("{} auto-placed in wall corner ({:.1}°).", cat.label(), ang)
                } else {
                    format!("{} otomatik duvar köşesine yerleştirildi ({:.1}°).", cat.label(), ang)
                },
                now,
            );
        } else if aligned_to_hob {
            st.notify(
                if is_en() {
                    format!("{} auto-aligned above hob.", cat.label())
                } else {
                    format!("{} ocağın üzerine otomatik hizalandı.", cat.label())
                },
                now,
            );
        } else {
            st.notify(
                if is_en() {
                    format!("Module added: {}", cat.label())
                } else {
                    format!("Modül eklendi: {}", cat.label())
                },
                now,
            );
        }
    }
}

/// Aligns a newly added `CabinetCategory::Hood` directly above an existing `Hob`
/// (`CabinetCategory::Hob` or `ApplianceType::Hob`) in the room, matching `x`, `z`,
/// `rotation_y`, and `width`, and aligning its top elevation to existing upper cabinets
/// (or `hob.y + hob.height + 680mm`). Returns `true` if a Hob was found and aligned.
fn align_hood_over_hob(cab: &mut CabinetModule, design: &RoomDesign) -> bool {
    let hobs: Vec<&CabinetModule> = design
        .cabinets
        .iter()
        .filter(|c| c.category == CabinetCategory::Hob || c.appliance == ApplianceType::Hob)
        .collect();
    if hobs.is_empty() {
        return false;
    }

    // Prefer a Hob that does not already have a Hood directly above it
    let target_hob = hobs
        .iter()
        .copied()
        .find(|hob| {
            let hbb = cabinet_world_aabb(hob);
            !design.cabinets.iter().any(|other| {
                if other.category != CabinetCategory::Hood && other.appliance != ApplianceType::Hood {
                    return false;
                }
                let obb = cabinet_world_aabb(other);
                obb.min_x < hbb.max_x - 20.0
                    && obb.max_x > hbb.min_x + 20.0
                    && obb.min_z < hbb.max_z - 20.0
                    && obb.max_z > hbb.min_z + 20.0
            })
        })
        .unwrap_or(hobs[0]);

    cab.width = target_hob.width;
    cab.x = target_hob.x;
    cab.z = target_hob.z;
    cab.rotation_y = if target_hob.rotation_y.abs() < 0.05 {
        0.0
    } else {
        target_hob.rotation_y
    };

    let min_hood_y = (target_hob.y + target_hob.height + 680.0).max(1500.0);
    // Align top elevation to existing upper cabinets (preferring same wall orientation)
    let upper_top = design
        .cabinets
        .iter()
        .filter(|c| {
            c.category.is_wall_hung()
                && c.category != CabinetCategory::Hood
                && (c.rotation_y - cab.rotation_y).abs() < 5.0
        })
        .map(|c| c.y + c.height)
        .next()
        .or_else(|| {
            design
                .cabinets
                .iter()
                .filter(|c| c.category.is_wall_hung() && c.category != CabinetCategory::Hood)
                .map(|c| c.y + c.height)
                .next()
        });

    let desired_y = if let Some(top_y) = upper_top {
        let aligned_y = top_y - cab.height;
        if aligned_y >= target_hob.y + target_hob.height + 600.0 {
            aligned_y
        } else {
            min_hood_y
        }
    } else {
        min_hood_y
    };
    cab.y = desired_y
        .clamp(0.0, (design.height - cab.height).max(0.0))
        .round();

    // If the aligned slot is clear of other cabinets, keep exact Hob alignment;
    // otherwise resolve collision safely.
    let bb = cabinet_world_aabb(cab);
    let collides = design
        .cabinets
        .iter()
        .any(|other| cabinet_world_aabb(other).intersects(&bb, 2.0));
    if collides {
        let res = resolve_cabinet_placement(cab, design, 200.0);
        cab.x = res.x;
        cab.y = res.y;
        cab.z = res.z;
        cab.rotation_y = if res.rotation_y.abs() < 0.05 {
            0.0
        } else {
            res.rotation_y
        };
    }
    true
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

fn render_left_custom_builder_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_left_auto_kitchen_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_left_room_mep_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_left_scene_tree_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState) {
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

fn render_left_history_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_multi_cabinet_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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

fn render_cabinet_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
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
    let mut goto_module_drawing = false;
    let mut swap_to: Option<(CabinetCategory, Option<i32>)> = None;

    let mut cur_tab = st.inspector_tab.min(3);
    let (Some(mut cab), palette) = (
        st.active_project()
            .and_then(|p| p.design.cabinets.iter().find(|x| x.id == id).cloned()),
        st.active_project()
            .map(|p| p.design.style_palette.clone())
            .unwrap_or_default(),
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
                if ui
                    .add_sized(
                        [ui.available_width(), 24.0],
                        egui::Button::new(
                            egui::RichText::new(tr("Bu Modülün İmalat Resmi ->", "Module Blueprint ->"))
                                .size(11.0)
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
                win_group_box(ui, pal, tr("Boyutlar (mm)", "Dimensions (mm)"), |ui| {
                    egui::Grid::new("ins_dims_grid")
                        .num_columns(2)
                        .striped(true)
                        .spacing([10.0, 5.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(tr("Genişlik", "Width")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.width).range(50.0..=3600.0).speed(10.0).suffix(" mm"));
                            mark_drag!(&r, "cab_width", tr("Genişlik Düzenlendi", "Width Edited"), false);
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("Yükseklik", "Height")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.height).range(200.0..=3200.0).speed(10.0).suffix(" mm"));
                            mark_drag!(&r, "cab_height", tr("Yükseklik Düzenlendi", "Height Edited"), false);
                            ui.end_row();
                            ui.label(egui::RichText::new(tr("Derinlik", "Depth")).color(pal.text_primary));
                            let r = ui.add(egui::DragValue::new(&mut c.depth).range(180.0..=1200.0).speed(10.0).suffix(" mm"));
                            mark_drag!(&r, "cab_depth", tr("Derinlik Düzenlendi", "Depth Edited"), false);
                            ui.end_row();
                        });

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(tr("Hızlı Genişlik (mm):", "Quick Width (mm):")).size(10.5).color(pal.text_muted));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for w in [350.0_f32, 450.0, 600.0, 800.0, 900.0, 1000.0, 1200.0] {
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
                                    let r = ui.add(
                                        egui::DragValue::new(&mut c.fridge_vent_gap_mm)
                                            .range(20.0..=100.0)
                                            .speed(2.0)
                                            .suffix(" mm"),
                                    );
                                    mark_drag!(&r, "cab_fridge_vent", tr("Buzdolabı Havalandırma Kanalı Düzenlendi", "Fridge Vent Gap Edited"), false);
                                    ui.end_row();
                                });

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
                            });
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
                        });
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

fn render_fixture_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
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

fn render_structure_inspector(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, id: &str, now: f64) {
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
