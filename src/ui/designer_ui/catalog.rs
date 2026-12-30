use super::{align_hood_over_hob, win_tab_button, WinPalette};
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::{find_available_corner, resolve_cabinet_placement};
use crate::core::types::*;
use crate::ui::app_state::AppState;
use eframe::egui::{self, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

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

pub(super) fn render_left_catalog_tab(ui: &mut egui::Ui, pal: &WinPalette, st: &mut AppState, now: f64) {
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
                let hub_w = 38.0;
                let edit_w = (ui.available_width() - hub_w - if has_query { 26.0 } else { 8.0 }).max(60.0);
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
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Hub")
                                .size(10.5)
                                .strong()
                                .color(pal.text_on_accent),
                        )
                        .fill(pal.accent)
                        .stroke(Stroke::new(1.0_f32, pal.accent))
                        .corner_radius(CornerRadius::same(2))
                        .min_size(Vec2::new(32.0, 18.0)),
                    )
                    .on_hover_text(tr(
                        "Topluluk & Üretici Kütüphanesi (Egger, Kastamonu, Blum, Hazır Şablonlar)",
                        "Community & Manufacturer Library Hub (Egger, Kastamonu, Blum, Templates)",
                    ))
                    .clicked()
                {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(egui::Id::new("open_community_hub_req"), true));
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

    // User Saved Cabinet Templates collapsible section (when any user templates exist)
    if !st.db.user_templates.is_empty() {
        let mut place_tpl: Option<UserCabinetTemplate> = None;
        let mut delete_tpl_id: Option<String> = None;
        let tpls = st.db.user_templates.clone();
        let tpl_hdr = egui::RichText::new(format!(
            "{}  ({})",
            tr("Kayıtlı Şablonlarım", "My Saved Templates"),
            tpls.len()
        ))
        .strong()
        .size(11.0)
        .color(pal.accent);
        egui::CollapsingHeader::new(tpl_hdr)
            .id_salt("catalog_user_templates")
            .default_open(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                for tpl in &tpls {
                    if !query.is_empty()
                        && !tpl.name.to_lowercase().contains(&query)
                        && !tpl.category_label.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    egui::Frame::new()
                        .fill(pal.group_bg)
                        .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                let main_btn = egui::Button::new(
                                    egui::RichText::new(format!(
                                        "+ {} ({:.0}×{:.0}×{:.0})",
                                        tpl.name,
                                        tpl.cabinet.width,
                                        tpl.cabinet.height,
                                        tpl.cabinet.depth
                                    ))
                                    .size(11.0)
                                    .color(pal.text_primary),
                                )
                                .frame(false);
                                if ui
                                    .add(main_btn)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(format!(
                                        "{} · {}\n{}",
                                        tpl.category_label,
                                        tpl.notes,
                                        tr("Sahneye eklemek için tıklayın", "Click to place in room")
                                    ))
                                    .clicked()
                                {
                                    place_tpl = Some(tpl.clone());
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new("×")
                                                        .size(11.5)
                                                        .strong()
                                                        .color(pal.danger),
                                                )
                                                .frame(false)
                                                .min_size(Vec2::new(18.0, 18.0)),
                                            )
                                            .on_hover_text(tr("Şablonu sil", "Delete template"))
                                            .clicked()
                                        {
                                            delete_tpl_id = Some(tpl.id.clone());
                                        }
                                    },
                                );
                            });
                        });
                }
            });
        ui.add_space(5.0);

        if let Some(tid) = delete_tpl_id {
            st.db.delete_user_template(&tid);
            st.notify(tr("Şablon silindi.", "Template deleted."), now);
        } else if let Some(tpl) = place_tpl {
            st.push_undo_named(format!("{}: {}", tr("Şablon Eklendi", "Template Added"), tpl.name));
            let new_id = gen_id("cab");
            if let Some(prj) = st.active_project_mut() {
                let mut cab = tpl.cabinet.clone();
                cab.id = new_id.clone();
                let count = prj.design.cabinets.len() as f32;
                cab.x = (120.0 + (count * 180.0) % (prj.design.width - 700.0).max(400.0)).round();
                cab.z = 120.0;
                let res = resolve_cabinet_placement(&cab, &prj.design, 200.0);
                cab.x = res.x;
                cab.y = res.y;
                cab.z = res.z;
                cab.rotation_y = res.rotation_y;
                if let Some(ang) = res.snapped_corner_angle_deg {
                    cab.corner_angle_deg = ang;
                }
                prj.design.cabinets.push(cab);
            }
            st.select_single_cabinet(new_id);
            st.save_active_project();
            let msg = if is_en() {
                format!("Placed template: {}", tpl.name)
            } else {
                format!("Şablon eklendi: {}", tpl.name)
            };
            st.notify(msg, now);
            return;
        }
    }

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
    let mut picked_divider: Option<(&'static str, DividerMode, f32, f32, f32)> = None;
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
                    if cat == CabinetCategory::FillerStrip {
                        let presets: [(&'static str, DividerMode, f32, f32, f32); 3] = [
                            (tr("18mm Tam Derinlik Ara Dikme", "18mm Full-Depth Divider"), DividerMode::FullDepthPanel, 18.0, 2400.0, 580.0),
                            (tr("36mm Çift Katmanlı Yan Dikme", "36mm Doubled End Divider"), DividerMode::Doubled36Panel, 36.0, 2400.0, 585.0),
                            (tr("110mm Kapalı Dekoratif Sütun", "110mm Closed Decorative Pillar"), DividerMode::ClosedPillar, 110.0, 2400.0, 630.0),
                        ];
                        for (lbl, dm, pw, ph, pd) in presets {
                            if ui
                                .add_sized(
                                    [row_w, 24.0],
                                    egui::Button::new(
                                        egui::RichText::new(format!("+ {} ({:.0}×{:.0})", lbl, pw, pd))
                                            .size(10.5)
                                            .color(pal.text_primary),
                                    )
                                    .fill(pal.row_alt)
                                    .stroke(Stroke::new(1.0_f32, pal.border_subtle))
                                    .corner_radius(CornerRadius::same(3)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                picked_divider = Some((lbl, dm, pw, ph, pd));
                            }
                        }
                    }
                }
            });
    }

    if let Some((lbl, dm, pw, ph, pd)) = picked_divider {
        st.module_group = PresetGroup::Kose;
        st.push_undo_named(format!("{}: {}", tr("Eklendi", "Added"), lbl));
        let new_id = gen_id("cab");
        if let Some(prj) = st.active_project_mut() {
            let mut cab = create_cabinet_from_preset(
                &new_id,
                CabinetCategory::FillerStrip,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_mese_mdf",
                "mat_arkalik_8",
                "band_mese_08",
            );
            cab.name = lbl.to_string();
            cab.width = pw;
            cab.height = (prj.design.height - 20.0).clamp(600.0, ph.max(2540.0));
            cab.depth = pd;
            cab.plinth_height = 0.0;
            cab.base_support = BaseSupportMode::None;
            cab.divider_mode = dm;
            cab.floor_clearance_mm = 5.0;
            let count = prj.design.cabinets.len() as f32;
            cab.x = (120.0 + (count * 180.0) % (prj.design.width - 400.0).max(300.0)).round();
            cab.z = 120.0;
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
                format!("Divider/Pillar added: {}", lbl)
            } else {
                format!("Dikme/Sütun eklendi: {}", lbl)
            },
            now,
        );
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

