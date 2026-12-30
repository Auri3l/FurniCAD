mod auto_layout;
mod catalog;
mod custom_builder;
mod custom_cad;
mod inspector;
mod ribbon;
mod room_panel;

pub use custom_cad::render_custom_cad;

use super::app_state::{AppState, Selection};
use super::plan2d::{render_elevation_2d, render_plan_2d, Plan2DState};
use super::viewport3d::{render_viewport_3d, Viewport3DState};
use crate::core::i18n::tr;
use crate::core::room_engine::{cabinet_world_aabb, resolve_cabinet_placement};
use crate::core::types::*;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};

#[derive(Clone, Copy)]
pub(super) struct WinPalette {
    pub(super) ribbon_bg: Color32,
    pub(super) group_bg: Color32,
    pub(super) header_bar: Color32,
    pub(super) section_strip: Color32,
    pub(super) tab_strip_bg: Color32,
    pub(super) row_alt: Color32,
    pub(super) border: Color32,
    pub(super) border_subtle: Color32,
    pub(super) accent: Color32,
    pub(super) active_bg: Color32,
    pub(super) text_primary: Color32,
    pub(super) text_muted: Color32,
    pub(super) text_on_accent: Color32,
    pub(super) warning: Color32,
    pub(super) info_bg: Color32,
    pub(super) info_border: Color32,
    pub(super) danger: Color32,
    pub(super) danger_bg: Color32,
    pub(super) danger_border: Color32,
    pub(super) success: Color32,
    pub(super) glass_accent: Color32,
    pub(super) glass_bg: Color32,
    pub(super) paper_bg: Color32,
    pub(super) paper_grid: Color32,
    pub(super) cad_ink: Color32,
    pub(super) cad_carcass: Color32,
    pub(super) cad_plinth: Color32,
    pub(super) input_bg: Color32,
    pub(super) btn_bg: Color32,
    pub(super) solid_fill: Color32,
    pub(super) solid_stroke: Color32,
}

impl WinPalette {
    pub(super) fn from_dark(dark: bool) -> Self {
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
pub(super) fn win_group_box(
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
pub(super) fn win_panel_header(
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
pub(super) fn win_ribbon_group(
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
pub(super) fn win_ribbon_separator(ui: &mut egui::Ui, pal: &WinPalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(3.0, 38.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [Pos2::new(x, rect.top() + 3.0), Pos2::new(x, rect.bottom() - 3.0)],
        Stroke::new(1.0_f32, pal.border),
    );
}

/// Sharp Windows tab button (`#FFFFFF` active tab with `#0067C0` top accent bar on `#EAECEF` tab strip).
pub(super) fn win_tab_button(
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

pub(super) fn win_choice_button(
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

pub(super) fn int_stepper(ui: &mut egui::Ui, pal: &WinPalette, val: &mut i32, min: i32, max: i32) -> bool {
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


pub(super) fn door_swing_label(s: DoorSwing) -> &'static str {
    match s {
        DoorSwing::Double => tr("Çift / Çoklu Kapak", "Double / Multi Door"),
        DoorSwing::Left => tr("Sola Açılır", "Left Hinged"),
        DoorSwing::Right => tr("Sağa Açılır", "Right Hinged"),
        DoorSwing::Lift => tr("Yukarı Kalkar", "Lift-Up"),
        DoorSwing::Sliding => tr("Sürgü", "Sliding"),
    }
}


/// Draws a visual material swatch picker with color square, wood-grain stripes, thickness, stock badge, and price.
pub(super) fn render_material_swatch_combo(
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


/// Aligns a newly added `CabinetCategory::Hood` directly above an existing `Hob`
/// (`CabinetCategory::Hob` or `ApplianceType::Hob`) in the room, matching `x`, `z`,
/// `rotation_y`, and `width`, and aligning its top elevation to existing upper cabinets
/// (or `hob.y + hob.height + 680mm`). Returns `true` if a Hob was found and aligned.
pub(super) fn align_hood_over_hob(cab: &mut CabinetModule, design: &RoomDesign) -> bool {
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


pub fn render_designer(ui: &mut egui::Ui, vp: &mut Viewport3DState, p2: &mut Plan2DState, st: &mut AppState, now: f64) {
    let pal = WinPalette::from_dark(ui.visuals().dark_mode);

    ribbon::render_top_ribbon(ui, &pal, st, now);
    ui.add_space(4.0);

    // 3-Tier Cascading Finishes / Global Dress Bar
    if st.show_dress_modal {
        ribbon::render_finishes_tier_bar(ui, &pal, st, now);
        ui.add_space(4.0);
    }

    // Non-blocking Slide-out Material Reconciliation InfoBar
    if st.show_material_drawer {
        ribbon::render_material_reconciliation_drawer(ui, &pal, st, now);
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
                            0 => catalog::render_left_catalog_tab(ui, &pal, st, now),
                            1 => custom_builder::render_left_custom_builder_tab(ui, &pal, st, now),
                            2 => auto_layout::render_left_auto_kitchen_tab(ui, &pal, st, now),
                            3 => room_panel::render_left_room_mep_tab(ui, &pal, st, now),
                            4 => room_panel::render_left_scene_tree_tab(ui, &pal, st),
                            _ => room_panel::render_left_history_tab(ui, &pal, st, now),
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
                        inspector::render_multi_cabinet_inspector(ui, &pal, st, now);
                    } else {
                        match st.selection.clone() {
                            Selection::Cabinet(id) => inspector::render_cabinet_inspector(ui, &pal, st, &id, now),
                            Selection::Fixture(id) => inspector::render_fixture_inspector(ui, &pal, st, &id, now),
                            Selection::Structure(id) => inspector::render_structure_inspector(ui, &pal, st, &id, now),
                            Selection::Wall(id) => inspector::render_wall_inspector(ui, &pal, st, &id, now),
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
                let full_rect = ui.available_rect_before_wrap();
                let split_h = 6.0_f32;
                let usable_h = (full_rect.height() - split_h).max(260.0);
                let h_2d = (usable_h * st.plan_split_ratio.clamp(0.18, 0.78))
                    .clamp(140.0, (usable_h - 140.0).max(150.0));
                let h_3d = (usable_h - h_2d).max(140.0);
                let top_rect = Rect::from_min_size(full_rect.min, Vec2::new(full_rect.width(), h_3d));
                let split_rect = Rect::from_min_size(
                    Pos2::new(full_rect.min.x, top_rect.max.y),
                    Vec2::new(full_rect.width(), split_h),
                );
                let bot_rect = Rect::from_min_size(
                    Pos2::new(full_rect.min.x, split_rect.max.y),
                    Vec2::new(full_rect.width(), h_2d),
                );

                ui.scope_builder(egui::UiBuilder::new().max_rect(top_rect), |ui| {
                    ui.set_clip_rect(top_rect);
                    render_viewport_3d(ui, vp, st, now, top_rect.size());
                });

                let split_resp = ui.interact(
                    split_rect,
                    ui.id().with("plan_split_drag"),
                    Sense::click_and_drag(),
                );
                if split_resp.hovered() || split_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                }
                if split_resp.dragged() {
                    let dy = split_resp.drag_delta().y;
                    if dy.abs() > 0.0 {
                        st.plan_split_ratio = ((h_2d - dy) / usable_h).clamp(0.18, 0.78);
                    }
                }
                if split_resp.double_clicked() {
                    st.plan_split_ratio = 0.42;
                }
                {
                    let painter = ui.painter();
                    let active = split_resp.hovered() || split_resp.dragged();
                    let bar_bg = if split_resp.dragged() {
                        pal.accent.gamma_multiply(0.30)
                    } else if active {
                        pal.active_bg
                    } else {
                        pal.header_bar
                    };
                    painter.rect_filled(split_rect, 0.0_f32, bar_bg);
                    let border_col = if active { pal.accent } else { pal.border };
                    painter.line_segment(
                        [
                            Pos2::new(split_rect.left(), split_rect.top() + 0.5),
                            Pos2::new(split_rect.right(), split_rect.top() + 0.5),
                        ],
                        Stroke::new(1.0_f32, border_col),
                    );
                    painter.line_segment(
                        [
                            Pos2::new(split_rect.left(), split_rect.bottom() - 0.5),
                            Pos2::new(split_rect.right(), split_rect.bottom() - 0.5),
                        ],
                        Stroke::new(1.0_f32, border_col),
                    );
                    let cx = split_rect.center().x;
                    let cy = split_rect.center().y;
                    let grip_col = if active { pal.accent } else { pal.text_muted };
                    for off in [-16.0_f32, -8.0, 0.0, 8.0, 16.0] {
                        painter.line_segment(
                            [Pos2::new(cx + off - 2.0, cy), Pos2::new(cx + off + 2.0, cy)],
                            Stroke::new(1.6_f32, grip_col),
                        );
                    }
                }
                split_resp.on_hover_text(tr(
                    "2D/3D yüksekliğini ayarlamak için sürükleyin (çift tık: varsayılan)",
                    "Drag to resize 2D/3D split (double-click: reset)",
                ));

                ui.scope_builder(egui::UiBuilder::new().max_rect(bot_rect), |ui| {
                    ui.set_clip_rect(bot_rect);
                    render_plan_2d(ui, p2, st, inv_zoom, now, bot_rect.size());
                });

                ui.advance_cursor_after_rect(full_rect);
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

