use super::app_state::{AppState, Selection, WallDisplayMode};
use super::viewport3d::{render_cabinet_subpart_context_menu, snap_structure_xz};
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::*;
use crate::core::types::*;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};

#[derive(Clone, Debug)]
pub struct MultiDragState {
    pub anchor_world: (f32, f32),
    pub base_positions: Vec<(String, f32, f32)>,
}

#[derive(Clone, Debug)]
pub struct ResizeDragState {
    pub id: String,
    pub side: i8, // -1 = left edge, +1 = right edge
    pub anchor_world: (f32, f32),
    pub start_x: f32,
    pub start_z: f32,
    pub start_width: f32,
    pub rot_y: f32,
}

#[derive(Clone, Debug)]
pub struct WallVertexDragState {
    /// List of `(wall_id, is_end_p2)` pairs coincident at the dragged vertex.
    pub endpoints: Vec<(String, bool)>,
    pub cur_world: (f32, f32),
}

#[derive(Default)]
pub struct Plan2DState {
    pub zoom: f32,
    pub pan: Vec2,
    pub last_canvas_size: Vec2,
    pub wall_start: Option<(f32, f32)>,
    pub ruler_start: Option<(f32, f32)>,
    pub ruler_end: Option<(f32, f32)>,
    pub dragging_cab: Option<(String, f32, f32)>,
    pub dragging_multi: Option<MultiDragState>,
    pub resizing_cab: Option<ResizeDragState>,
    pub dragging_fx: Option<(String, String)>,
    pub dragging_struct: Option<(String, f32, f32)>,
    pub dragging_wall_vertex: Option<WallVertexDragState>,
    pub marquee_start: Option<Pos2>,
    pub marquee_end: Option<Pos2>,
    pub right_down_pos: Option<Pos2>,
    pub panning_right: bool,
    pub ctx_open: bool,
    pub ctx_pos: Pos2,
    pub ctx_target: Selection,
    pub ctx_multi_count: usize,
    pub corner_popup: Option<(WallCorner, Pos2)>,
    pub corner_popup_angle: f32,
    pub editing_wall_len: Option<(String, String, Pos2)>,
    pub editing_wall_focus_req: bool,
}

impl Plan2DState {
    pub fn ensure_init(&mut self) {
        if self.zoom <= 0.001 {
            self.zoom = 0.14;
            self.pan = Vec2::new(40.0, 40.0);
        }
    }

    pub fn fit_room(&mut self, design: &RoomDesign, canvas_size: Vec2) {
        let pad = 64.0_f32;
        let zx = (canvas_size.x - pad * 2.0).max(80.0) / design.width.max(1000.0);
        let zy = (canvas_size.y - pad * 2.0).max(80.0) / design.depth.max(1000.0);
        self.zoom = zx.min(zy).clamp(0.03, 0.65);
        let rw = design.width * self.zoom;
        let rh = design.depth * self.zoom;
        self.pan = Vec2::new(
            ((canvas_size.x - rw) * 0.5).max(20.0),
            ((canvas_size.y - rh) * 0.5).max(20.0),
        );
    }

    /// Shifts `pan` by half the canvas size delta when the 2D pane is resized so the world center
    /// stays locked smoothly without jumping or resetting zoom.
    pub fn on_canvas_resize(&mut self, canvas_size: Vec2) {
        if self.last_canvas_size.x > 10.0 && self.last_canvas_size.y > 10.0 {
            let delta = canvas_size - self.last_canvas_size;
            if delta.length() > 0.5 {
                self.pan += delta * 0.5;
            }
        }
        self.last_canvas_size = canvas_size;
    }
}

fn find_nearest_wall(design: &RoomDesign, wx: f32, wz: f32, max_dist: f32) -> Option<(String, f32)> {
    let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
    let mut best = max_dist;
    let mut found = None;
    for w in &design.walls {
        let info = wall_geom_info(w, rcx, rcz);
        let proj = (wx - w.x1) * info.tx + (wz - w.y1) * info.ty;
        if proj < -150.0 || proj > info.length + 150.0 {
            continue;
        }
        let perp = ((wx - w.x1) * info.nx + (wz - w.y1) * info.ny).abs();
        if perp < best {
            best = perp;
            found = Some((w.id.clone(), proj.clamp(40.0, (info.length - 40.0).max(40.0))));
        }
    }
    found
}

struct Cad2DPalette {
    dark: bool,
    paper_bg: Color32,
    room_floor_fill: Color32,
    room_floor_stroke: Color32,
    canvas_border: Color32,
    grid_minor: Color32,
    grid_major: Color32,
    wall_plan: Color32,
    wall_vertex_fill: Color32,
    wall_vertex_hover: Color32,
    wall_elev_bg: Color32,
    wall_elev_border: Color32,
    dim_primary: Color32,
    dim_secondary: Color32,
    dim_pill_bg: Color32,
    datum_line: Color32,
    datum_text: Color32,
    col_fill: Color32,
    beam_fill: Color32,
    col_stroke: Color32,
    col_text: Color32,
    cab_base_fill: Color32,
    cab_base_sel: Color32,
    cab_wall_fill: Color32,
    cab_wall_sel: Color32,
    cab_tall_fill: Color32,
    cab_tall_sel: Color32,
    cab_wardrobe_fill: Color32,
    cab_wardrobe_sel: Color32,
    cab_bridge_fill: Color32,
    cab_bridge_sel: Color32,
    cab_stroke: Color32,
    cab_primary_sel: Color32,
    cab_multi_sel: Color32,
    cab_hover: Color32,
    cab_label: Color32,
    cab_label_pill: Color32,
    elev_plinth_fill: Color32,
    elev_plinth_line: Color32,
    elev_seam: Color32,
    elev_swing: Color32,
    elev_handle: Color32,
    elev_shelf: Color32,
    elev_shelf_hidden: Color32,
    elev_rod: Color32,
    elev_glass_tint: Color32,
    elev_glass_line: Color32,
    elev_shaker_line: Color32,
    elev_sliding_arrow: Color32,
    clearance_col: Color32,
    upper_dim_col: Color32,
    lower_dim_col: Color32,
    inner_span_col: Color32,
    corner_free: Color32,
    corner_occ: Color32,
    hint_bg: Color32,
    hint_border: Color32,
    hint_text: Color32,
    hint_warn: Color32,
    popup_bg: Color32,
    popup_border: Color32,
    sel_badge_col: Color32,
}

impl Cad2DPalette {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                paper_bg: Color32::from_rgb(11, 16, 25),
                room_floor_fill: Color32::from_rgb(22, 31, 46),
                room_floor_stroke: Color32::from_rgb(56, 72, 98),
                canvas_border: Color32::from_rgb(45, 58, 78),
                grid_minor: Color32::from_rgba_unmultiplied(148, 163, 184, 22),
                grid_major: Color32::from_rgba_unmultiplied(148, 163, 184, 44),
                wall_plan: Color32::from_rgb(71, 85, 105),
                wall_vertex_fill: Color32::from_rgb(148, 163, 184),
                wall_vertex_hover: Color32::from_rgb(56, 189, 248),
                wall_elev_bg: Color32::from_rgb(24, 32, 46),
                wall_elev_border: Color32::from_rgb(71, 85, 105),
                dim_primary: Color32::from_rgb(226, 232, 240),
                dim_secondary: Color32::from_rgb(148, 163, 184),
                dim_pill_bg: Color32::from_rgba_unmultiplied(13, 18, 28, 215),
                datum_line: Color32::from_rgba_unmultiplied(100, 116, 139, 95),
                datum_text: Color32::from_rgb(148, 163, 184),
                col_fill: Color32::from_rgba_unmultiplied(148, 163, 184, 190),
                beam_fill: Color32::from_rgba_unmultiplied(100, 116, 139, 95),
                col_stroke: Color32::from_rgb(226, 232, 240),
                col_text: Color32::from_rgb(15, 23, 42),
                cab_base_fill: Color32::from_rgba_unmultiplied(148, 163, 184, 115),
                cab_base_sel: Color32::from_rgba_unmultiplied(148, 163, 184, 155),
                cab_wall_fill: Color32::from_rgba_unmultiplied(56, 189, 248, 85),
                cab_wall_sel: Color32::from_rgba_unmultiplied(56, 189, 248, 130),
                cab_tall_fill: Color32::from_rgba_unmultiplied(245, 158, 11, 115),
                cab_tall_sel: Color32::from_rgba_unmultiplied(245, 158, 11, 155),
                cab_wardrobe_fill: Color32::from_rgba_unmultiplied(129, 140, 248, 118),
                cab_wardrobe_sel: Color32::from_rgba_unmultiplied(129, 140, 248, 165),
                cab_bridge_fill: Color32::from_rgba_unmultiplied(45, 212, 191, 92),
                cab_bridge_sel: Color32::from_rgba_unmultiplied(45, 212, 191, 142),
                cab_stroke: Color32::from_rgb(226, 232, 240),
                cab_primary_sel: Color32::from_rgb(251, 191, 36),
                cab_multi_sel: Color32::from_rgb(249, 115, 22),
                cab_hover: Color32::from_rgb(56, 189, 248),
                cab_label: Color32::WHITE,
                cab_label_pill: Color32::from_rgba_unmultiplied(15, 23, 42, 175),
                elev_plinth_fill: Color32::from_rgba_unmultiplied(15, 23, 42, 175),
                elev_plinth_line: Color32::from_rgb(148, 163, 184),
                elev_seam: Color32::from_rgb(226, 232, 240),
                elev_swing: Color32::from_rgba_unmultiplied(241, 245, 249, 140),
                elev_handle: Color32::from_rgba_unmultiplied(226, 232, 240, 205),
                elev_shelf: Color32::from_rgba_unmultiplied(203, 213, 225, 185),
                elev_shelf_hidden: Color32::from_rgba_unmultiplied(148, 163, 184, 75),
                elev_rod: Color32::from_rgb(203, 213, 225),
                elev_glass_tint: Color32::from_rgba_unmultiplied(56, 189, 248, 36),
                elev_glass_line: Color32::from_rgba_unmultiplied(125, 211, 252, 160),
                elev_shaker_line: Color32::from_rgba_unmultiplied(226, 232, 240, 110),
                elev_sliding_arrow: Color32::from_rgb(125, 211, 252),
                clearance_col: Color32::from_rgb(52, 211, 153),
                upper_dim_col: Color32::from_rgb(52, 211, 153),
                lower_dim_col: Color32::from_rgb(251, 191, 36),
                inner_span_col: Color32::from_rgb(56, 189, 248),
                corner_free: Color32::from_rgb(56, 189, 248),
                corner_occ: Color32::from_rgb(52, 211, 153),
                hint_bg: Color32::from_black_alpha(185),
                hint_border: Color32::from_rgb(45, 58, 78),
                hint_text: Color32::from_rgb(168, 182, 202),
                hint_warn: Color32::from_rgb(251, 191, 36),
                popup_bg: Color32::from_rgb(36, 40, 48),
                popup_border: Color32::from_rgb(66, 76, 92),
                sel_badge_col: Color32::from_rgb(251, 191, 36),
            }
        } else {
            // Native Windows Architectural / ADeko / AutoCAD Technical Print Sheet Palette
            Self {
                dark: false,
                paper_bg: Color32::from_rgb(238, 242, 247),       // #EEF2F7 drafting sheet outside room
                room_floor_fill: Color32::from_rgb(255, 255, 255), // Crisp white interior floor polygon
                room_floor_stroke: Color32::from_rgb(148, 163, 184),
                canvas_border: Color32::from_rgb(196, 202, 212),  // #C4CAD4
                grid_minor: Color32::from_rgba_unmultiplied(100, 116, 139, 32),
                grid_major: Color32::from_rgba_unmultiplied(100, 116, 139, 58),
                wall_plan: Color32::from_rgb(51, 65, 85),         // #334155
                wall_vertex_fill: Color32::from_rgb(100, 116, 139),
                wall_vertex_hover: Color32::from_rgb(0, 103, 192),
                wall_elev_bg: Color32::from_rgb(241, 245, 249),   // #F1F5F9
                wall_elev_border: Color32::from_rgb(71, 85, 105), // #475569
                dim_primary: Color32::from_rgb(30, 41, 59),       // #1E293B
                dim_secondary: Color32::from_rgb(90, 101, 119),   // #5A6577
                dim_pill_bg: Color32::from_rgba_unmultiplied(250, 251, 253, 235),
                datum_line: Color32::from_rgba_unmultiplied(148, 163, 184, 125),
                datum_text: Color32::from_rgb(71, 85, 105),
                col_fill: Color32::from_rgba_unmultiplied(148, 163, 184, 165),
                beam_fill: Color32::from_rgba_unmultiplied(148, 163, 184, 95),
                col_stroke: Color32::from_rgb(51, 65, 85),
                col_text: Color32::from_rgb(15, 23, 42),
                cab_base_fill: Color32::from_rgba_unmultiplied(186, 204, 224, 165),
                cab_base_sel: Color32::from_rgba_unmultiplied(0, 103, 192, 85),
                cab_wall_fill: Color32::from_rgba_unmultiplied(125, 200, 242, 115),
                cab_wall_sel: Color32::from_rgba_unmultiplied(0, 120, 215, 115),
                cab_tall_fill: Color32::from_rgba_unmultiplied(238, 186, 105, 155),
                cab_tall_sel: Color32::from_rgba_unmultiplied(217, 119, 6, 155),
                cab_wardrobe_fill: Color32::from_rgba_unmultiplied(165, 180, 252, 145),
                cab_wardrobe_sel: Color32::from_rgba_unmultiplied(99, 102, 241, 130),
                cab_bridge_fill: Color32::from_rgba_unmultiplied(94, 234, 212, 112),
                cab_bridge_sel: Color32::from_rgba_unmultiplied(13, 148, 136, 128),
                cab_stroke: Color32::from_rgb(30, 41, 59),        // Crisp #1E293B drafting stroke
                cab_primary_sel: Color32::from_rgb(0, 103, 192),  // Windows Blue #0067C0
                cab_multi_sel: Color32::from_rgb(217, 119, 6),    // Amber
                cab_hover: Color32::from_rgb(0, 120, 215),        // #0078D7
                cab_label: Color32::from_rgb(15, 23, 42),         // Crisp dark ink
                cab_label_pill: Color32::from_rgba_unmultiplied(255, 255, 255, 225),
                elev_plinth_fill: Color32::from_rgba_unmultiplied(148, 163, 184, 130),
                elev_plinth_line: Color32::from_rgb(71, 85, 105),
                elev_seam: Color32::from_rgb(30, 41, 59),
                elev_swing: Color32::from_rgba_unmultiplied(51, 65, 85, 155),
                elev_handle: Color32::from_rgb(30, 41, 59),
                elev_shelf: Color32::from_rgba_unmultiplied(51, 65, 85, 190),
                elev_shelf_hidden: Color32::from_rgba_unmultiplied(100, 116, 139, 115),
                elev_rod: Color32::from_rgb(71, 85, 105),
                elev_glass_tint: Color32::from_rgba_unmultiplied(14, 165, 233, 42),
                elev_glass_line: Color32::from_rgba_unmultiplied(2, 132, 199, 175),
                elev_shaker_line: Color32::from_rgba_unmultiplied(71, 85, 105, 125),
                elev_sliding_arrow: Color32::from_rgb(0, 103, 192),
                clearance_col: Color32::from_rgb(15, 118, 110),
                upper_dim_col: Color32::from_rgb(15, 118, 110),
                lower_dim_col: Color32::from_rgb(180, 83, 9),
                inner_span_col: Color32::from_rgb(0, 103, 192),
                corner_free: Color32::from_rgb(0, 103, 192),
                corner_occ: Color32::from_rgb(16, 124, 16),
                hint_bg: Color32::from_rgba_unmultiplied(243, 245, 248, 240),
                hint_border: Color32::from_rgb(196, 202, 212),
                hint_text: Color32::from_rgb(51, 65, 85),
                hint_warn: Color32::from_rgb(180, 83, 9),
                popup_bg: Color32::WHITE,
                popup_border: Color32::from_rgb(196, 202, 212),
                sel_badge_col: Color32::from_rgb(0, 103, 192),
            }
        }
    }
}

fn fixture_color(kind: WallFixtureKind, dark: bool) -> Color32 {
    if dark {
        match kind {
            WallFixtureKind::Window => Color32::from_rgb(56, 189, 248),
            WallFixtureKind::Door => Color32::from_rgb(180, 100, 45),
            WallFixtureKind::GasPipeValve => Color32::from_rgb(250, 204, 21),
            WallFixtureKind::WaterValve => Color32::from_rgb(59, 130, 246),
            WallFixtureKind::ElectricalOutlet => Color32::from_rgb(226, 232, 240),
            WallFixtureKind::CombiBoiler => Color32::from_rgb(34, 211, 238),
        }
    } else {
        match kind {
            WallFixtureKind::Window => Color32::from_rgb(2, 132, 199),
            WallFixtureKind::Door => Color32::from_rgb(154, 52, 18),
            WallFixtureKind::GasPipeValve => Color32::from_rgb(180, 118, 0),
            WallFixtureKind::WaterValve => Color32::from_rgb(29, 78, 216),
            WallFixtureKind::ElectricalOutlet => Color32::from_rgb(71, 85, 105),
            WallFixtureKind::CombiBoiler => Color32::from_rgb(14, 116, 144),
        }
    }
}

/// High-contrast badge `(fill, border, text)` colors for 2D plan wall fixture pills.
fn fixture_badge_style(kind: WallFixtureKind, pal: &Cad2DPalette) -> (Color32, Color32, Color32) {
    if kind == WallFixtureKind::CombiBoiler {
        // Deep teal fill (#0E7490) with crisp white text: high contrast in both Light and Dark themes
        (
            Color32::from_rgb(14, 116, 144),
            Color32::from_rgb(8, 145, 178),
            Color32::WHITE,
        )
    } else {
        let fg = fixture_color(kind, pal.dark);
        (pal.dim_pill_bg, fg.gamma_multiply(0.55), fg)
    }
}

/// Computes the world-space `(x, z)` label anchor for a cabinet in 2D Plan so upper/wall-hung
/// labels sit in the back ~28% depth band near the wall and base/floor labels sit in the
/// exposed front ~75% depth band (completely clear of 330mm upper cabinet overlap).
pub(crate) fn cabinet_2d_label_world_pos(
    cab: &CabinetModule,
    overlaps_other_tier: bool,
) -> (f32, f32) {
    let rad = cab.rotation_y.to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    let xf = |lx: f32, lz: f32| (cab.x + lx * cs + lz * sn, cab.z - lx * sn + lz * cs);

    let is_upper = cab.category.is_wall_hung() || is_overhead_bridge_cabinet(cab.category, cab.y);
    let is_tall_or_island = !is_upper
        && (cab.height > 1500.0 || cab.category == CabinetCategory::Island);

    if cab.category.is_l_corner() {
        let cg = corner_local_geometry(cab);
        let front_anchor = if cg.is_diagonal {
            Point2D {
                x: (cg.p2.x + cg.p4.x) * 0.5,
                y: (cg.p2.y + cg.p4.y) * 0.5,
            }
        } else {
            cg.p3
        };
        let alpha = if is_upper {
            0.34
        } else if is_tall_or_island {
            0.52
        } else {
            0.70
        };
        return xf(front_anchor.x * alpha, front_anchor.y * alpha);
    }

    let is_vertical_wall = sn.abs() > 0.5;
    let local_z = if is_upper {
        cab.depth * 0.28
    } else if is_tall_or_island {
        cab.depth * 0.50
    } else {
        cab.depth * 0.74
    };
    let local_x = if is_vertical_wall && overlaps_other_tier && !is_tall_or_island {
        if is_upper {
            cab.width * 0.38
        } else {
            cab.width * 0.62
        }
    } else {
        cab.width * 0.50
    };

    xf(local_x, local_z)
}

fn fixture_short(kind: WallFixtureKind) -> &'static str {
    match kind {
        WallFixtureKind::Window => tr("PEN", "WIN"),
        WallFixtureKind::Door => tr("KAPI", "DOOR"),
        WallFixtureKind::GasPipeValve => tr("GAZ", "GAS"),
        WallFixtureKind::WaterValve => tr("SU", "WATER"),
        WallFixtureKind::ElectricalOutlet => tr("PRİZ", "OUTLET"),
        WallFixtureKind::CombiBoiler => tr("KOMBİ", "BOILER"),
    }
}

fn end_panel_2d_colors(mode: EndPanelMode) -> (Color32, Color32) {
    match mode {
        EndPanelMode::FrontMatch => (
            Color32::from_rgb(16, 185, 129),
            Color32::from_rgb(110, 231, 183),
        ),
        EndPanelMode::FullToFloor => (
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(253, 224, 71),
        ),
        EndPanelMode::ShakerMatch => (
            Color32::from_rgb(249, 115, 22),
            Color32::from_rgb(253, 186, 116),
        ),
        EndPanelMode::GlassSide => (
            Color32::from_rgba_unmultiplied(56, 189, 248, 210),
            Color32::from_rgb(186, 230, 253),
        ),
        EndPanelMode::None => (Color32::TRANSPARENT, Color32::TRANSPARENT),
    }
}

fn is_overhead_bridge_cabinet(cat: CabinetCategory, y_mm: f32) -> bool {
    cat == CabinetCategory::TopBridgeCabinet || (!cat.is_wall_hung() && y_mm >= 1100.0)
}

fn cabinet_2d_fill(
    cat: CabinetCategory,
    y_mm: f32,
    height_mm: f32,
    is_sel: bool,
    pal: &Cad2DPalette,
) -> Color32 {
    if is_overhead_bridge_cabinet(cat, y_mm) {
        if is_sel { pal.cab_bridge_sel } else { pal.cab_bridge_fill }
    } else if cat.is_wall_hung() {
        if is_sel { pal.cab_wall_sel } else { pal.cab_wall_fill }
    } else if cat.domain() == CatalogDomain::Wardrobe {
        if is_sel { pal.cab_wardrobe_sel } else { pal.cab_wardrobe_fill }
    } else if height_mm > 1600.0 {
        if is_sel { pal.cab_tall_sel } else { pal.cab_tall_fill }
    } else if is_sel {
        pal.cab_base_sel
    } else {
        pal.cab_base_fill
    }
}

fn cabinet_2d_short_label(cat: CabinetCategory) -> &'static str {
    match cat {
        CabinetCategory::Base => tr("Alt", "Base"),
        CabinetCategory::Drawer => tr("Çekm.", "Drawer"),
        CabinetCategory::Sink => tr("Evye", "Sink"),
        CabinetCategory::Hob => tr("Ocak", "Hob"),
        CabinetCategory::Dishwasher => tr("Bulaşık", "DW"),
        CabinetCategory::Wall => tr("Üst", "Wall"),
        CabinetCategory::LiftWall => tr("Kalkar", "Lift"),
        CabinetCategory::Hood => tr("Davl.", "Hood"),
        CabinetCategory::Fridge => tr("Buzdolabı", "Fridge"),
        CabinetCategory::OvenTall => tr("Fırın", "Oven"),
        CabinetCategory::Island => tr("Ada", "Island"),
        CabinetCategory::CornerLBase => tr("L-Alt", "L-Base"),
        CabinetCategory::CornerLWall => tr("L-Üst", "L-Wall"),
        CabinetCategory::BlindCornerBase => tr("Kör", "Blind"),
        CabinetCategory::Wardrobe => tr("Raydolap", "Sliding"),
        CabinetCategory::HingedWardrobe => tr("Gardırop", "Wardrobe"),
        CabinetCategory::CornerWardrobe => tr("Köşe Gard.", "Corner W."),
        CabinetCategory::SlopedWardrobe => tr("Eğimli", "Sloped"),
        CabinetCategory::DressingOpen => tr("Giyinme", "Dressing"),
        CabinetCategory::ShoeWardrobe => tr("Ayakkabılık", "Shoe"),
        CabinetCategory::TopBridgeCabinet => tr("Yüklük", "Bridge"),
        CabinetCategory::FillerStrip => tr("Dolgu", "Filler"),
        _ => cat.label().split(' ').next().unwrap_or("Mod"),
    }
}

/// Ray-casting point-in-polygon check for 2D simple polygons (convex or concave).
pub(crate) fn point_in_polygon_2d(pt: Point2D, poly: &[Point2D]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let pi = poly[i];
        let pj = poly[j];
        let intersects = ((pi.y > pt.y) != (pj.y > pt.y))
            && (pt.x < (pj.x - pi.x) * (pt.y - pi.y) / ((pj.y - pi.y) + 1e-12) + pi.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Ear-clipping triangulator for any simple 2D polygon (convex or concave: 45°/120°/135° rooms,
/// L/U rooms, 5-point diagonal-front corner pentagons, and 6-point arbitrary-angle corner polygons).
pub(crate) fn triangulate_polygon_2d(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }

    let mut signed_area2 = 0.0_f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        signed_area2 += a.x * b.y - b.x * a.y;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area2 < 0.0 {
        idx.reverse();
    }

    let cross2 = |a: Pos2, b: Pos2, c: Pos2| -> f32 {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let pt_in_tri = |p: Pos2, a: Pos2, b: Pos2, c: Pos2| -> bool {
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        c1 >= -1e-3 && c2 >= -1e-3 && c3 >= -1e-3
    };

    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = 0usize;
    let max_iters = n * n + 8;
    while idx.len() > 3 && guard < max_iters {
        guard += 1;
        let m = idx.len();
        let mut ear_found = false;
        for i in 0..m {
            let i_prev = idx[(i + m - 1) % m];
            let i_curr = idx[i];
            let i_next = idx[(i + 1) % m];
            let a = pts[i_prev];
            let b = pts[i_curr];
            let c = pts[i_next];
            if cross2(a, b, c) <= 1e-3 {
                continue;
            }
            let mut has_inner = false;
            for &k in &idx {
                if k == i_prev || k == i_curr || k == i_next {
                    continue;
                }
                if pt_in_tri(pts[k], a, b, c) {
                    has_inner = true;
                    break;
                }
            }
            if !has_inner {
                tris.push([i_prev, i_curr, i_next]);
                idx.remove(i);
                ear_found = true;
                break;
            }
        }
        if !ear_found {
            // Fallback for nearly-collinear vertices: clip the sharpest convex vertex
            let mut best_i = 0usize;
            let mut best_area = f32::NEG_INFINITY;
            for i in 0..m {
                let a = pts[idx[(i + m - 1) % m]];
                let b = pts[idx[i]];
                let c = pts[idx[(i + 1) % m]];
                let ar = cross2(a, b, c);
                if ar > best_area {
                    best_area = ar;
                    best_i = i;
                }
            }
            let i_prev = idx[(best_i + m - 1) % m];
            let i_curr = idx[best_i];
            let i_next = idx[(best_i + 1) % m];
            if best_area.abs() > 1e-4 {
                tris.push([i_prev, i_curr, i_next]);
            }
            idx.remove(best_i);
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

/// Fills any simple 2D polygon (convex or concave) as a single seam-free `egui::Mesh`.
fn fill_polygon_2d(painter: &egui::Painter, pts: &[Pos2], fill: Color32) {
    if pts.len() < 3 || fill == Color32::TRANSPARENT {
        return;
    }
    let tris = triangulate_polygon_2d(pts);
    if tris.is_empty() {
        return;
    }
    let mut mesh = egui::Mesh::default();
    for &p in pts {
        mesh.colored_vertex(p, fill);
    }
    for [a, b, c] in tris {
        mesh.add_triangle(a as u32, b as u32, c as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Draws a dashed CAD interior angle arc sweeping positively from `start_rad` by `sweep_rad`.
fn draw_dashed_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    start_rad: f32,
    sweep_rad: f32,
    stroke: Stroke,
) {
    if radius < 2.0 || sweep_rad.abs() < 0.02 {
        return;
    }
    let segs = ((sweep_rad.abs() * radius / 5.0).round() as usize).clamp(8, 36);
    for i in 0..segs {
        if i % 2 == 1 && segs >= 10 {
            continue;
        }
        let t0 = i as f32 / segs as f32;
        let t1 = (i + 1) as f32 / segs as f32;
        let a0 = start_rad + sweep_rad * t0;
        let a1 = start_rad + sweep_rad * t1;
        let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
        let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
        painter.line_segment([p0, p1], stroke);
    }
}

/// Collects unique wall vertex clusters (merging endpoints within `25 mm`) for interactive dragging.
fn collect_wall_vertices(walls: &[RoomWall]) -> Vec<(Point2D, Vec<(String, bool)>)> {
    let mut clusters: Vec<(Point2D, Vec<(String, bool)>)> = Vec::new();
    let mut add_ep = |pt: Point2D, wall_id: &str, is_p2: bool| {
        for (cpt, eps) in &mut clusters {
            if (cpt.x - pt.x).hypot(cpt.y - pt.y) <= 25.0 {
                eps.push((wall_id.to_string(), is_p2));
                return;
            }
        }
        clusters.push((pt, vec![(wall_id.to_string(), is_p2)]));
    };
    for w in walls {
        add_ep(Point2D { x: w.x1, y: w.y1 }, &w.id, false);
        add_ep(Point2D { x: w.x2, y: w.y2 }, &w.id, true);
    }
    clusters
}

/// Draws all room walls as solid quads plus crisp miter joins at every wall intersection.
/// When `selected_wall_id` matches a wall, highlights it cleanly in crisp selection blue.
fn draw_walls_with_miters(
    painter: &egui::Painter,
    design: &RoomDesign,
    corners: &[WallCorner],
    zoom: f32,
    selected_wall_id: Option<&str>,
    to_scr: &impl Fn(f32, f32) -> Pos2,
    pal: &Cad2DPalette,
) {
    let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
    let min_half_w = 2.0 / zoom.max(0.01);

    for w in &design.walls {
        let info = wall_geom_info(w, rcx, rcz);
        let half_t = (w.thickness * 0.5).max(min_half_w);
        let quad = [
            to_scr(w.x1 + info.nx * half_t, w.y1 + info.ny * half_t),
            to_scr(w.x2 + info.nx * half_t, w.y2 + info.ny * half_t),
            to_scr(w.x2 - info.nx * half_t, w.y2 - info.ny * half_t),
            to_scr(w.x1 - info.nx * half_t, w.y1 - info.ny * half_t),
        ];
        fill_polygon_2d(painter, &quad, pal.wall_plan);
    }

    // Fill exact diagonal/angled miter wedges at every wall intersection (outer + inner faces)
    for c in corners {
        let Some(wa) = design.walls.iter().find(|w| w.id == c.wall_a_id) else {
            continue;
        };
        let Some(wb) = design.walls.iter().find(|w| w.id == c.wall_b_id) else {
            continue;
        };
        let ia = wall_geom_info(wa, rcx, rcz);
        let ib = wall_geom_info(wb, rcx, rcz);
        let ha = (wa.thickness * 0.5).max(min_half_w);
        let hb = (wb.thickness * 0.5).max(min_half_w);
        let max_h = ha.max(hb);
        let det = ia.tx * ib.ty - ia.ty * ib.tx;

        // Outer face miter wedge
        let oa = Point2D {
            x: c.centerline_pt.x - ia.nx * ha,
            y: c.centerline_pt.y - ia.ny * ha,
        };
        let ob = Point2D {
            x: c.centerline_pt.x - ib.nx * hb,
            y: c.centerline_pt.y - ib.ny * hb,
        };
        if det.abs() > 0.05 {
            let rx = ob.x - oa.x;
            let ry = ob.y - oa.y;
            let s = (rx * ib.ty - ry * ib.tx) / det;
            let outer_pt = Point2D {
                x: oa.x + s * ia.tx,
                y: oa.y + s * ia.ty,
            };
            let miter_dist = (outer_pt.x - c.centerline_pt.x).hypot(outer_pt.y - c.centerline_pt.y);
            if miter_dist <= max_h * 2.8 {
                let wedge = [
                    to_scr(c.centerline_pt.x, c.centerline_pt.y),
                    to_scr(oa.x, oa.y),
                    to_scr(outer_pt.x, outer_pt.y),
                    to_scr(ob.x, ob.y),
                ];
                fill_polygon_2d(painter, &wedge, pal.wall_plan);
            } else {
                let bevel = [
                    to_scr(c.centerline_pt.x, c.centerline_pt.y),
                    to_scr(oa.x, oa.y),
                    to_scr(ob.x, ob.y),
                ];
                fill_polygon_2d(painter, &bevel, pal.wall_plan);
            }
        }

        // Inner face wedge (prevents tiny inner notch on shallow/obtuse wall joints)
        let in_a = Point2D {
            x: c.centerline_pt.x + ia.nx * ha,
            y: c.centerline_pt.y + ia.ny * ha,
        };
        let in_b = Point2D {
            x: c.centerline_pt.x + ib.nx * hb,
            y: c.centerline_pt.y + ib.ny * hb,
        };
        let in_dist = (c.inner_pt.x - c.centerline_pt.x).hypot(c.inner_pt.y - c.centerline_pt.y);
        if in_dist <= max_h * 2.8 {
            let in_wedge = [
                to_scr(c.centerline_pt.x, c.centerline_pt.y),
                to_scr(in_a.x, in_a.y),
                to_scr(c.inner_pt.x, c.inner_pt.y),
                to_scr(in_b.x, in_b.y),
            ];
            fill_polygon_2d(painter, &in_wedge, pal.wall_plan);
        }
    }

    // Crisp blue selection highlight drawn on top of wall & miters
    if let Some(sel_id) = selected_wall_id {
        if let Some(w) = design.walls.iter().find(|wl| wl.id == sel_id) {
            let info = wall_geom_info(w, rcx, rcz);
            let half_t = (w.thickness * 0.5).max(min_half_w);
            let quad = vec![
                to_scr(w.x1 + info.nx * half_t, w.y1 + info.ny * half_t),
                to_scr(w.x2 + info.nx * half_t, w.y2 + info.ny * half_t),
                to_scr(w.x2 - info.nx * half_t, w.y2 - info.ny * half_t),
                to_scr(w.x1 - info.nx * half_t, w.y1 - info.ny * half_t),
            ];
            let (sel_fill, sel_stroke) = if pal.dark {
                (
                    Color32::from_rgba_unmultiplied(56, 152, 255, 165),
                    Color32::from_rgb(102, 194, 255),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(0, 103, 192, 185),
                    Color32::from_rgb(0, 120, 215),
                )
            };
            fill_polygon_2d(painter, &quad, sel_fill);
            painter.add(egui::Shape::closed_line(quad, Stroke::new(2.4_f32, sel_stroke)));
        }
    }
}

/// Returns world-space polygon for a cabinet (exact 5-point diagonal or 6-point arbitrary-angle
/// polygon from `corner_local_geometry` for corner cabinets, 4-point rect otherwise).
fn cabinet_footprint_world(cab: &CabinetModule) -> Vec<Point2D> {
    let rad = cab.rotation_y.to_radians();
    let c = rad.cos();
    let s = rad.sin();
    let xf = |lx: f32, lz: f32| Point2D {
        x: cab.x + lx * c + lz * s,
        y: cab.z - lx * s + lz * c,
    };
    if cab.category.is_l_corner() {
        return corner_local_geometry(cab)
            .footprint_poly
            .into_iter()
            .map(|p| xf(p.x, p.y))
            .collect();
    }
    vec![
        xf(0.0, 0.0),
        xf(cab.width, 0.0),
        xf(cab.width, cab.depth),
        xf(0.0, cab.depth),
    ]
}

/// Evaluates which cabinet IDs match a 2D world selection box.
/// If `crossing == false` (AutoCAD left-to-right Window select): cabinet AABB must be fully inside box.
/// If `crossing == true` (AutoCAD right-to-left Crossing select): cabinet AABB only needs to intersect box.
pub fn select_cabinets_in_box(
    design: &RoomDesign,
    min_x: f32,
    min_z: f32,
    max_x: f32,
    max_z: f32,
    crossing: bool,
) -> Vec<String> {
    let mut ids = Vec::new();
    for c in &design.cabinets {
        let bb = cabinet_world_aabb(c);
        let matched = if crossing {
            !(bb.max_x < min_x || bb.min_x > max_x || bb.max_z < min_z || bb.min_z > max_z)
        } else {
            bb.min_x >= min_x && bb.max_x <= max_x && bb.min_z >= min_z && bb.max_z <= max_z
        };
        if matched {
            ids.push(c.id.clone());
        }
    }
    ids
}

pub fn render_plan_2d(
    ui: &mut egui::Ui,
    p2: &mut Plan2DState,
    st: &mut AppState,
    invert_zoom: bool,
    now: f64,
    avail: Vec2,
) {
    p2.ensure_init();
    let pal = Cad2DPalette::from_dark(ui.visuals().dark_mode);
    let mut fit_requested = false;

    // Tool strip (laid out FIRST before measuring canvas height)
    ui.horizontal_wrapped(|ui| {
        let tools = [
            (0, tr("Seç/Sürükle", "Select/Drag")),
            (1, tr("Duvar", "Wall")),
            (2, tr("Pencere", "Window")),
            (3, tr("Kapı", "Door")),
            (4, tr("Doğalgaz", "Gas")),
            (5, tr("Su Vanası", "Water")),
            (6, tr("Priz", "Outlet")),
            (7, tr("Kombi", "Boiler")),
            (8, tr("Kolon", "Column")),
            (9, tr("Cetvel", "Measure")),
        ];
        for (idx, lbl) in tools {
            if ui.selectable_label(st.plan_tool == idx, lbl).clicked() {
                st.plan_tool = idx;
                p2.wall_start = None;
                p2.ruler_start = None;
                p2.ruler_end = None;
                p2.marquee_start = None;
                p2.marquee_end = None;
            }
        }
        ui.separator();
        if ui.small_button(tr("Sığdır", "Fit")).clicked() {
            fit_requested = true;
        }
        if ui.small_button(tr("Tümünü Seç", "Select All")).clicked() {
            st.select_all_cabinets();
        }
        let sel_cnt = st.selected_cabinet_count();
        if sel_cnt > 0 {
            ui.colored_label(
                pal.sel_badge_col,
                if is_en() {
                    format!("Selected: {} mod", sel_cnt)
                } else {
                    format!("Seçili: {} modül", sel_cnt)
                },
            );
            if ui.small_button(tr("Temizle", "Clear")).clicked() {
                st.clear_selection();
            }
        }
    });

    let rem = ui.available_size();
    let max_w = if avail.x > 10.0 { avail.x } else { rem.x };
    let canvas_size = Vec2::new(rem.x.min(max_w).max(80.0), (rem.y - 2.0).max(60.0));
    p2.on_canvas_resize(canvas_size);
    if fit_requested {
        if let Some(p) = st.active_project() {
            p2.fit_room(&p.design, canvas_size);
        }
    }

    let (rect, resp) = ui.allocate_exact_size(canvas_size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, pal.paper_bg);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0_f32, pal.canvas_border),
        StrokeKind::Inside,
    );

    // CAD 2D Zoom-to-Cursor (exponential, locked to exact world mm under pointer!)
    if resp.hovered() {
        let raw_scroll = ui.input(|i| i.raw_scroll_delta.y);
        let smooth_scroll = ui.input(|i| i.smooth_scroll_delta.y);
        let scroll = if raw_scroll.abs() > 0.01 { raw_scroll } else { smooth_scroll };
        if scroll.abs() > 0.1 {
            let ticks = (scroll / 48.0).clamp(-3.5, 3.5);
            let dir_sign = if invert_zoom { -1.0_f32 } else { 1.0_f32 };
            let factor = 1.15_f32.powf(ticks * dir_sign);
            let old_zoom = p2.zoom;
            let new_zoom = (old_zoom * factor).clamp(0.025, 1.25);
            if let Some(hp) = resp.hover_pos() {
                let wx = (hp.x - (rect.min.x + p2.pan.x)) / old_zoom;
                let wz = (hp.y - (rect.min.y + p2.pan.y)) / old_zoom;
                p2.pan.x = (hp.x - rect.min.x) - wx * new_zoom;
                p2.pan.y = (hp.y - rect.min.y) - wz * new_zoom;
            }
            p2.zoom = new_zoom;
        }
    }

    // Middle-button pan & Middle double-click Zoom Extents
    if resp.dragged_by(egui::PointerButton::Middle) {
        p2.pan += resp.drag_delta();
    }
    if resp.double_clicked_by(egui::PointerButton::Middle) {
        if let Some(p) = st.active_project() {
            p2.fit_room(&p.design, canvas_size);
        }
    }

    // Right-button: drag = CAD pan, short click = context menu
    let pointer_pos = resp.hover_pos().or_else(|| ui.input(|i| i.pointer.interact_pos()));
    if resp.hovered() && ui.input(|i| i.pointer.secondary_pressed()) {
        p2.right_down_pos = pointer_pos;
        p2.panning_right = false;
    }
    if resp.dragged_by(egui::PointerButton::Secondary) {
        let d = resp.drag_delta();
        if let (Some(down), Some(cur)) = (p2.right_down_pos, pointer_pos) {
            if down.distance(cur) > 5.0 {
                p2.panning_right = true;
            }
        }
        if p2.panning_right {
            p2.pan += d;
        }
    }

    let zoom = p2.zoom;
    let origin = rect.min + p2.pan;
    let to_scr = |wx: f32, wz: f32| Pos2::new(origin.x + wx * zoom, origin.y + wz * zoom);
    let to_wld = |pos: Pos2| ((pos.x - origin.x) / zoom, (pos.y - origin.y) / zoom);

    if let Some(hp) = resp.hover_pos() {
        if rect.contains(hp) {
            st.cursor_world_mm = Some(to_wld(hp));
        }
    }

    // Compute edge-resize handle positions for single selected non-corner cabinet
    let active_resize_handles: Option<(String, Pos2, Pos2, f32, f32, f32, f32)> =
        if st.plan_tool == 0 && st.selected_cabinet_count() == 1 {
            st.selected_cabinet_id().and_then(|sid| {
                st.active_project().and_then(|p| {
                    p.design.cabinets.iter().find(|c| c.id == sid).and_then(|c| {
                        if c.category.is_l_corner() {
                            return None;
                        }
                        let rad = c.rotation_y.to_radians();
                        let cs = rad.cos();
                        let sn = rad.sin();
                        let mid_d = c.depth * 0.5;
                        let lx = c.x + mid_d * sn;
                        let lz = c.z + mid_d * cs;
                        let rx = c.x + c.width * cs + mid_d * sn;
                        let rz = c.z - c.width * sn + mid_d * cs;
                        Some((c.id.clone(), to_scr(lx, lz), to_scr(rx, rz), c.x, c.z, c.width, c.rotation_y))
                    })
                })
            })
        } else {
            None
        };

    // 1. True Room Floor Polygon (exact angled/45°/arbitrary-angle polygon via ear-clipping Mesh, ZERO protruding rect!)
    if let Some(prj) = st.active_project() {
        let floor_poly = compute_room_floor_polygon(&prj.design);
        let floor_spts: Vec<Pos2> = floor_poly.iter().map(|pt| to_scr(pt.x, pt.y)).collect();
        fill_polygon_2d(&painter, &floor_spts, pal.room_floor_fill);
        if floor_spts.len() >= 3 {
            painter.add(egui::Shape::closed_line(
                floor_spts,
                Stroke::new(1.2_f32, pal.room_floor_stroke),
            ));
        }

        // Dynamic CAD Grid (500mm minor, 1000mm major)
        let max_x = prj.design.width + 1000.0;
        let max_z = prj.design.depth + 1000.0;
        let mut x = 0.0_f32;
        while x <= max_x {
            let p0 = to_scr(x, 0.0);
            let p1 = to_scr(x, max_z);
            let col = if (x as i32) % 1000 == 0 {
                pal.grid_major
            } else {
                pal.grid_minor
            };
            painter.line_segment([p0, p1], Stroke::new(1.0_f32, col));
            x += 500.0;
        }
        let mut z = 0.0_f32;
        while z <= max_z {
            let p0 = to_scr(0.0, z);
            let p1 = to_scr(max_x, z);
            let col = if (z as i32) % 1000 == 0 {
                pal.grid_major
            } else {
                pal.grid_minor
            };
            painter.line_segment([p0, p1], Stroke::new(1.0_f32, col));
            z += 500.0;
        }
    }

    // Hit test helper
    let pick_item_2d = |pos: Pos2, design: &RoomDesign| -> Selection {
        let (wx, wz) = to_wld(pos);
        let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
        for fx in &design.fixtures {
            if let Some(w) = design.walls.iter().find(|w| w.id == fx.wall_id) {
                let fb = wall_fixture_world_box(fx, w, rcx, rcz);
                let pad = 35.0;
                if wx >= fb.aabb.min_x - pad
                    && wx <= fb.aabb.max_x + pad
                    && wz >= fb.aabb.min_z - pad
                    && wz <= fb.aabb.max_z + pad
                {
                    return Selection::Fixture(fx.id.clone());
                }
            }
        }
        for cs in design.structures.iter().rev() {
            let pad = 8.0;
            if wx >= cs.x - pad
                && wx <= cs.x + cs.width + pad
                && wz >= cs.z - pad
                && wz <= cs.z + cs.depth + pad
            {
                return Selection::Structure(cs.id.clone());
            }
        }
        for c in design.cabinets.iter().rev() {
            let bb = cabinet_world_aabb(c);
            let ep_pad = if c.left_end_panel != EndPanelMode::None || c.right_end_panel != EndPanelMode::None {
                c.board_thickness.max(18.0) + 6.0
            } else {
                0.0
            };
            if wx >= bb.min_x - ep_pad
                && wx <= bb.max_x + ep_pad
                && wz >= bb.min_z - ep_pad
                && wz <= bb.max_z + ep_pad
            {
                if c.category.is_l_corner() {
                    let fp = cabinet_footprint_world(c);
                    if !point_in_polygon_2d(Point2D { x: wx, y: wz }, &fp) {
                        continue;
                    }
                }
                return Selection::Cabinet(c.id.clone());
            }
        }
        // Empty wall hit-test (only when no fixture, structure, cabinet, or wall vertex is hit)
        let verts = collect_wall_vertices(&design.walls);
        let on_vertex = verts
            .iter()
            .any(|(vpt, _)| to_scr(vpt.x, vpt.y).distance(pos) <= 10.0);
        if !on_vertex {
            let mut best_wall: Option<(String, f32)> = None;
            let min_half_w = 8.0 / zoom.max(0.01);
            for w in &design.walls {
                let info = wall_geom_info(w, rcx, rcz);
                if info.length < 1.0 {
                    continue;
                }
                let proj = (wx - w.x1) * info.tx + (wz - w.y1) * info.ty;
                if proj < -15.0 || proj > info.length + 15.0 {
                    continue;
                }
                let perp = ((wx - w.x1) * info.nx + (wz - w.y1) * info.ny).abs();
                let hit_half = (w.thickness * 0.5).max(min_half_w) + 12.0;
                if perp <= hit_half && best_wall.as_ref().map(|(_, d)| perp < *d).unwrap_or(true) {
                    best_wall = Some((w.id.clone(), perp));
                }
            }
            if let Some((wid, _)) = best_wall {
                return Selection::Wall(wid);
            }
        }
        Selection::None
    };

    let multi_mod = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);

    // Handle pointer clicks & tool placement
    if resp.clicked_by(egui::PointerButton::Primary) {
        p2.ctx_open = false;
        p2.corner_popup = None;
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let swx = (wx / 50.0).round() * 50.0;
            let swz = (wz / 50.0).round() * 50.0;
            match st.plan_tool {
                0 => {
                    let hit = st
                        .active_project()
                        .map(|p| pick_item_2d(pos, &p.design))
                        .unwrap_or(Selection::None);
                    match hit {
                        Selection::Cabinet(id) => {
                            if multi_mod {
                                st.toggle_cabinet_selection(id);
                            } else {
                                st.select_single_cabinet(id);
                            }
                        }
                        Selection::Fixture(id) => {
                            st.select_fixture(id);
                        }
                        Selection::Structure(id) => {
                            st.select_structure(id);
                        }
                        Selection::Wall(id) => {
                            st.select_wall(id);
                        }
                        Selection::None => {
                            if !multi_mod {
                                st.clear_selection();
                            }
                        }
                    }
                }
                1 => {
                    if let Some((sx, sy)) = p2.wall_start.take() {
                        if (swx - sx).hypot(swz - sy) > 200.0 {
                            st.push_undo();
                            if let Some(prj) = st.active_project_mut() {
                                let h = prj.design.height;
                                prj.design.walls.push(RoomWall {
                                    id: gen_id("w"),
                                    x1: sx,
                                    y1: sy,
                                    x2: swx,
                                    y2: swz,
                                    height: h,
                                    thickness: 150.0,
                                });
                            }
                            st.save_active_project();
                            st.notify(tr("Yeni duvar eklendi (köşeler otomatik algılandı).", "New wall added (corners auto-detected)."), now);
                        }
                    } else {
                        p2.wall_start = Some((swx, swz));
                    }
                }
                2..=7 => {
                    let kind = match st.plan_tool {
                        2 => WallFixtureKind::Window,
                        3 => WallFixtureKind::Door,
                        4 => WallFixtureKind::GasPipeValve,
                        5 => WallFixtureKind::WaterValve,
                        6 => WallFixtureKind::ElectricalOutlet,
                        _ => WallFixtureKind::CombiBoiler,
                    };
                    let hit_wall = st
                        .active_project()
                        .and_then(|p| find_nearest_wall(&p.design, wx, wz, 420.0));
                    if let Some((wid, proj)) = hit_wall {
                        let (fw, fh, fd, felev, riser) = kind.default_dims();
                        st.push_undo();
                        let fid = gen_id("fx");
                        if let Some(prj) = st.active_project_mut() {
                            let wlen = prj
                                .design
                                .walls
                                .iter()
                                .find(|w| w.id == wid)
                                .map(wall_length)
                                .unwrap_or(2000.0);
                            let off = (proj - fw * 0.5).clamp(20.0, (wlen - fw - 20.0).max(20.0));
                            prj.design.fixtures.push(WallFixture {
                                id: fid.clone(),
                                wall_id: wid,
                                kind,
                                name: kind.label().to_string(),
                                offset_mm: off.round(),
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
                                format!("Placed on wall: {}", kind.label())
                            } else {
                                format!("Duvara yerleştirildi: {}", kind.label())
                            },
                            now,
                        );
                    } else {
                        st.notify(tr("Lütfen bir duvarın yakınına tıklayın.", "Please click near a wall."), now);
                    }
                }
                8 => {
                    st.push_undo_named(tr("Kolon Eklendi", "Column Added"));
                    let cid = gen_id("col");
                    if let Some(prj) = st.active_project_mut() {
                        let h = prj.design.height;
                        let x = (swx - 150.0).clamp(0.0, (prj.design.width - 300.0).max(0.0));
                        let z = (swz - 150.0).clamp(0.0, (prj.design.depth - 300.0).max(0.0));
                        prj.design.structures.push(RoomStructure {
                            id: cid.clone(),
                            struct_type: StructureType::Column,
                            name: if is_en() {
                                format!("Column {}", prj.design.structures.len() + 1)
                            } else {
                                format!("Kolon {}", prj.design.structures.len() + 1)
                            },
                            x,
                            y: 0.0,
                            z,
                            width: 300.0,
                            height: h,
                            depth: 300.0,
                        });
                    }
                    st.select_structure(cid);
                    st.save_active_project();
                    st.notify(tr("300×300mm kolon eklendi.", "300×300mm column added."), now);
                }
                9 => {
                    if p2.ruler_start.is_none() {
                        p2.ruler_start = Some((wx, wz));
                        p2.ruler_end = Some((wx, wz));
                    } else {
                        p2.ruler_end = Some((wx, wz));
                    }
                }
                _ => {}
            }
        }
    }

    // Short right-click interchangeable / multi-select context menu
    if ui.input(|i| i.pointer.secondary_released()) {
        let was_pan = p2.panning_right;
        p2.panning_right = false;
        if let (Some(down), Some(up)) = (p2.right_down_pos.take(), pointer_pos) {
            if !was_pan && down.distance(up) < 6.0 && rect.contains(up) {
                let hit = st
                    .active_project()
                    .map(|p| pick_item_2d(up, &p.design))
                    .unwrap_or(Selection::None);
                match hit {
                    Selection::Cabinet(id) => {
                        if !st.is_cabinet_selected(&id) {
                            st.select_single_cabinet(id.clone());
                        }
                        p2.ctx_target = Selection::Cabinet(id);
                        p2.ctx_multi_count = st.selected_cabinet_count();
                        p2.ctx_pos = up;
                        p2.ctx_open = true;
                    }
                    Selection::Fixture(id) => {
                        st.select_fixture(id.clone());
                        p2.ctx_target = Selection::Fixture(id);
                        p2.ctx_multi_count = 0;
                        p2.ctx_pos = up;
                        p2.ctx_open = true;
                    }
                    Selection::Structure(id) => {
                        st.select_structure(id.clone());
                        p2.ctx_target = Selection::Structure(id);
                        p2.ctx_multi_count = 0;
                        p2.ctx_pos = up;
                        p2.ctx_open = true;
                    }
                    Selection::Wall(id) => {
                        st.select_wall(id.clone());
                        p2.ctx_target = Selection::Wall(id);
                        p2.ctx_multi_count = 0;
                        p2.ctx_pos = up;
                        p2.ctx_open = true;
                    }
                    Selection::None => {
                        if st.selected_cabinet_count() > 1 {
                            p2.ctx_target = Selection::None;
                            p2.ctx_multi_count = st.selected_cabinet_count();
                            p2.ctx_pos = up;
                            p2.ctx_open = true;
                        }
                    }
                }
            }
        }
    }

    // Drag start & update for resize handles / cabinets / multi-drag / marquee box select / fixtures in Select mode
    if st.plan_tool == 0 && resp.drag_started_by(egui::PointerButton::Primary) {
        p2.ctx_open = false;
        p2.corner_popup = None;
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);

            // Check direct edge resize handles first!
            let mut started_resize = false;
            if let Some((ref rid, lp, rp, sx, sz, sw, rot)) = active_resize_handles {
                if pos.distance(lp) <= 10.0 {
                    st.push_undo_named(tr("Modül Genişliği Değiştirildi", "Module Width Resized"));
                    p2.resizing_cab = Some(ResizeDragState {
                        id: rid.clone(),
                        side: -1,
                        anchor_world: (wx, wz),
                        start_x: sx,
                        start_z: sz,
                        start_width: sw,
                        rot_y: rot,
                    });
                    started_resize = true;
                } else if pos.distance(rp) <= 10.0 {
                    st.push_undo_named(tr("Modül Genişliği Değiştirildi", "Module Width Resized"));
                    p2.resizing_cab = Some(ResizeDragState {
                        id: rid.clone(),
                        side: 1,
                        anchor_world: (wx, wz),
                        start_x: sx,
                        start_z: sz,
                        start_width: sw,
                        rot_y: rot,
                    });
                    started_resize = true;
                }
            }

            if !started_resize {
            let hit = st
                .active_project()
                .map(|p| pick_item_2d(pos, &p.design))
                .unwrap_or(Selection::None);
            match hit {
                Selection::Cabinet(id) => {
                    // If clicking a cabinet that is already in a multi-selection (and not holding Ctrl/Shift),
                    // start rigid multi-drag for ALL selected cabinets!
                    if st.is_cabinet_selected(&id) && st.selected_cabinet_count() > 1 && !multi_mod {
                        st.push_undo_named(if is_en() {
                            format!("Moved {} Cabinets", st.selected_cabinet_count())
                        } else {
                            format!("{} Mobilya Taşındı", st.selected_cabinet_count())
                        });
                        let base_positions: Vec<(String, f32, f32)> = st
                            .active_project()
                            .map(|p| {
                                p.design
                                    .cabinets
                                    .iter()
                                    .filter(|c| st.is_cabinet_selected(&c.id))
                                    .map(|c| (c.id.clone(), c.x, c.z))
                                    .collect()
                            })
                            .unwrap_or_default();
                        p2.dragging_multi = Some(MultiDragState {
                            anchor_world: (wx, wz),
                            base_positions,
                        });
                    } else {
                        if multi_mod {
                            st.toggle_cabinet_selection(id.clone());
                        } else {
                            st.select_single_cabinet(id.clone());
                        }
                        if st.is_cabinet_selected(&id) && st.selected_cabinet_count() == 1 {
                            st.push_undo_named(tr("Mobilya Taşındı", "Cabinet Moved"));
                            if let Some(c) = st
                                .active_project()
                                .and_then(|p| p.design.cabinets.iter().find(|x| x.id == id))
                            {
                                p2.dragging_cab = Some((id, c.x - wx, c.z - wz));
                            }
                        }
                    }
                }
                Selection::Fixture(id) => {
                    st.select_fixture(id.clone());
                    st.push_undo_named(tr("Tesisat Taşındı", "Fixture Moved"));
                    let wid = st
                        .active_project()
                        .and_then(|p| p.design.fixtures.iter().find(|x| x.id == id).map(|x| x.wall_id.clone()))
                        .unwrap_or_default();
                    p2.dragging_fx = Some((id, wid));
                }
                Selection::Structure(id) => {
                    st.select_structure(id.clone());
                    st.push_undo_named(tr("Kolon/Kiriş Taşındı", "Column/Beam Moved"));
                    if let Some(cs) = st
                        .active_project()
                        .and_then(|p| p.design.structures.iter().find(|s| s.id == id))
                    {
                        p2.dragging_struct = Some((id, cs.x - wx, cs.z - wz));
                    }
                }
                Selection::Wall(_) | Selection::None => {
                    // Check interactive wall vertex handles before starting Marquee Box Selection
                    let hit_vertex = st.active_project().and_then(|p| {
                        let verts = collect_wall_vertices(&p.design.walls);
                        verts.into_iter().find(|(vpt, _)| {
                            to_scr(vpt.x, vpt.y).distance(pos) <= 11.0
                        })
                    });
                    if let Some((vpt, endpoints)) = hit_vertex {
                        st.push_undo_named(tr("Duvar Köşesi Taşındı", "Wall Corner Moved"));
                        p2.dragging_wall_vertex = Some(WallVertexDragState {
                            endpoints,
                            cur_world: (vpt.x, vpt.y),
                        });
                    } else {
                        // Start AutoCAD-style Marquee Box Selection!
                        p2.marquee_start = Some(pos);
                        p2.marquee_end = Some(pos);
                    }
                }
            }
            }
        }
    }

    // Active direct edge-resize drag update
    if let Some(rs) = p2.resizing_cab.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let dx = wx - rs.anchor_world.0;
            let dz = wz - rs.anchor_world.1;
            let rad = rs.rot_y.to_radians();
            let ux = rad.cos();
            let uz = -rad.sin();
            let proj = dx * ux + dz * uz;
            let step = if ui.input(|i| i.modifiers.alt) {
                10.0_f32
            } else if st.grid_snap_mm > 0.0 {
                st.grid_snap_mm
            } else {
                10.0_f32
            };
            let raw_w = if rs.side > 0 { rs.start_width + proj } else { rs.start_width - proj };
            let new_w = ((raw_w / step).round() * step).clamp(100.0, 3600.0);
            let mut warn_msg = if is_en() {
                format!("Resizing Width: {:.0} mm (Alt: 10mm fine)", new_w)
            } else {
                format!("Genişlik Yeniden Boyutlandırılıyor: {:.0} mm (Alt: 10mm hassas)", new_w)
            };
            if let Some(prj) = st.active_project_mut() {
                let mut old_pos = (0.0, 0.0, 0.0);
                if let Some(c) = prj.design.cabinets.iter_mut().find(|x| x.id == rs.id) {
                    old_pos = (c.x, c.y, c.z);
                    c.width = new_w;
                    if rs.side < 0 {
                        let shift = rs.start_width - new_w;
                        c.x = (rs.start_x + ux * shift).round();
                        c.z = (rs.start_z + uz * shift).round();
                    }
                }
                if let Some(res) = reconcile_cabinet_after_edit(&mut prj.design, &rs.id) {
                    if !res.collided_with.is_empty() {
                        if let Some(msg) = placement_reconcile_notice(old_pos, &res) {
                            warn_msg = msg;
                        }
                    }
                }
            }
            st.status_warning = warn_msg;
            st.mark_dirty();
        }
    }

    // Active marquee box drag update
    if p2.marquee_start.is_some() && resp.dragged_by(egui::PointerButton::Primary) {
        if let Some(pos) = resp.interact_pointer_pos().or(pointer_pos) {
            p2.marquee_end = Some(pos);
        }
    }

    // Active rigid multi-drag update
    if let Some(md) = p2.dragging_multi.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let mut dx = wx - md.anchor_world.0;
            let mut dz = wz - md.anchor_world.1;
            if ui.input(|i| i.modifiers.shift) {
                dx = (dx / 50.0).round() * 50.0;
                dz = (dz / 50.0).round() * 50.0;
            }
            let sel_ids = st.selected_cabinets.clone();
            let mut warn_out = String::new();
            if let Some(prj) = st.active_project_mut() {
                let (new_pos, warn) =
                    resolve_multi_cabinet_move(&prj.design, &sel_ids, &md.base_positions, dx, dz);
                for (cid, nx, nz) in new_pos {
                    if let Some(c) = prj.design.cabinets.iter_mut().find(|x| x.id == cid) {
                        c.x = nx;
                        c.z = nz;
                    }
                }
                if let Some(w) = warn {
                    warn_out = w;
                }
            }
            st.status_warning = warn_out;
            st.mark_dirty();
        }
    }

    // Active single-cabinet drag update (with corner-aware & wall-trimmed placement!)
    if let Some((cid, ox, oz)) = p2.dragging_cab.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let mut warn = String::new();
            let snap_on = st.snap_enabled;
            let snap_th = if snap_on { 150.0 } else { 0.0 };
            let grid_step = st.grid_snap_mm;
            if let Some(prj) = st.active_project_mut() {
                if let Some(idx) = prj.design.cabinets.iter().position(|c| c.id == cid) {
                    let mut cand = prj.design.cabinets[idx].clone();
                    let mut nx = wx + ox;
                    let mut nz = wz + oz;
                    if !snap_on && grid_step > 0.0 {
                        nx = (nx / grid_step).round() * grid_step;
                        nz = (nz / grid_step).round() * grid_step;
                    }
                    cand.x = nx;
                    cand.z = nz;
                    let res = resolve_cabinet_placement(&cand, &prj.design, snap_th);
                    let c = &mut prj.design.cabinets[idx];
                    c.x = res.x;
                    c.y = res.y;
                    c.z = res.z;
                    c.rotation_y = res.rotation_y;
                    if let Some(ang) = res.snapped_corner_angle_deg {
                        c.corner_angle_deg = ang;
                    }
                    if let Some(ch) = res.corner_hint {
                        warn = ch;
                    } else if let Some(ang) = res.snapped_corner_angle_deg {
                        warn = if is_en() {
                            format!("Snapped to wall corner ({:.0}° corner lock).", ang)
                        } else {
                            format!("Duvar köşesine tam oturdu ({:.0}° Köşe kilidi).", ang)
                        };
                    } else if res.snapped_corner_id.is_some() {
                        warn = tr(
                            "Duvar köşesine tam oturdu (L-Köşe kilidi).",
                            "Snapped to wall corner (L-Corner lock).",
                        )
                        .into();
                    } else if !res.collided_with.is_empty() {
                        warn = if is_en() {
                            format!("Collision Blocked: {}", res.collided_with.join(", "))
                        } else {
                            format!("Çarpışma Engellendi: {}", res.collided_with.join(", "))
                        };
                    } else if !res.utility_warnings.is_empty() {
                        warn = if is_en() {
                            format!("Utility Warning: {}", res.utility_warnings.join(" | "))
                        } else {
                            format!("Tesisat Uyarısı: {}", res.utility_warnings.join(" | "))
                        };
                    }
                }
            }
            st.status_warning = warn;
            st.mark_dirty();
        }
    }

    // Active fixture drag update
    if let Some((fid, wid)) = p2.dragging_fx.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            if let Some(prj) = st.active_project_mut() {
                let (rcx, rcz) = (prj.design.width * 0.5, prj.design.depth * 0.5);
                if let Some(wall) = prj.design.walls.iter().find(|w| w.id == wid).cloned() {
                    let info = wall_geom_info(&wall, rcx, rcz);
                    if let Some(fx) = prj.design.fixtures.iter_mut().find(|f| f.id == fid) {
                        let proj = (wx - wall.x1) * info.tx + (wz - wall.y1) * info.ty;
                        fx.offset_mm = (proj - fx.width_mm * 0.5)
                            .clamp(20.0, (info.length - fx.width_mm - 20.0).max(20.0))
                            .round();
                    }
                }
            }
        }
    }

    // Active structure (Column/Beam) drag update — moves smoothly inside room bounds & recalculates cabinet notches live
    if let Some((sid, ox, oz)) = p2.dragging_struct.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let snap_on = st.snap_enabled;
            let grid_step = st.grid_snap_mm;
            let mut status = String::new();
            if let Some(prj) = st.active_project_mut() {
                if let Some(idx) = prj.design.structures.iter().position(|s| s.id == sid) {
                    let s_w = prj.design.structures[idx].width;
                    let s_d = prj.design.structures[idx].depth;
                    let s_name = prj.design.structures[idx].name.clone();
                    let (nx, nz) = snap_structure_xz(
                        wx + ox,
                        wz + oz,
                        s_w,
                        s_d,
                        &prj.design,
                        snap_on,
                        grid_step,
                        80.0,
                    );
                    prj.design.structures[idx].x = nx;
                    prj.design.structures[idx].z = nz;
                    status = format!("{} — X: {:.0} mm, Z: {:.0} mm", s_name, nx, nz);
                }
            }
            st.status_warning = status;
            st.mark_dirty();
        }
    }

    // Active interactive wall corner / endpoint drag update
    if let Some(mut vdrag) = p2.dragging_wall_vertex.clone() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let (wx, wz) = to_wld(pos);
            let step = if ui.input(|i| i.modifiers.alt) {
                10.0_f32
            } else if st.snap_enabled {
                if st.grid_snap_mm > 0.0 { st.grid_snap_mm } else { 50.0 }
            } else {
                1.0_f32
            };
            let nx = ((wx / step).round() * step).clamp(0.0, 15000.0);
            let nz = ((wz / step).round() * step).clamp(0.0, 15000.0);
            let mut status = String::new();
            if let Some(prj) = st.active_project_mut() {
                // Prevent collapsing any attached wall shorter than 300 mm
                let valid_move = vdrag.endpoints.iter().all(|(wid, is_p2)| {
                    if let Some(w) = prj.design.walls.iter().find(|wl| &wl.id == wid) {
                        let (ox, oy) = if *is_p2 { (w.x1, w.y1) } else { (w.x2, w.y2) };
                        (nx - ox).hypot(nz - oy) >= 300.0
                    } else {
                        true
                    }
                });
                if valid_move {
                    for (wid, is_p2) in &vdrag.endpoints {
                        if let Some(w) = prj.design.walls.iter_mut().find(|wl| &wl.id == wid) {
                            if *is_p2 {
                                w.x2 = nx;
                                w.y2 = nz;
                            } else {
                                w.x1 = nx;
                                w.y1 = nz;
                            }
                        }
                    }
                    vdrag.cur_world = (nx, nz);

                    // Update room bounds & clamp fixtures on moved walls
                    let mut max_x = 1800.0_f32;
                    let mut max_y = 1800.0_f32;
                    for w in &prj.design.walls {
                        max_x = max_x.max(w.x1).max(w.x2);
                        max_y = max_y.max(w.y1).max(w.y2);
                    }
                    prj.design.width = max_x.round();
                    prj.design.depth = max_y.round();

                    for (wid, _) in &vdrag.endpoints {
                        if let Some(wlen) = prj.design.walls.iter().find(|w| &w.id == wid).map(wall_length) {
                            for fx in &mut prj.design.fixtures {
                                if &fx.wall_id == wid {
                                    fx.width_mm = fx.width_mm.min((wlen - 40.0).max(80.0));
                                    fx.offset_mm = fx
                                        .offset_mm
                                        .clamp(20.0, (wlen - fx.width_mm - 20.0).max(20.0))
                                        .round();
                                }
                            }
                        }
                    }

                    // Build live CAD status readout (angles + adjoining wall lengths)
                    let moved_ids: Vec<&str> = vdrag.endpoints.iter().map(|(id, _)| id.as_str()).collect();
                    let live_corners = detect_wall_corners(&prj.design);
                    let ang_parts: Vec<String> = live_corners
                        .iter()
                        .filter(|c| {
                            c.is_inner_corner
                                && (moved_ids.contains(&c.wall_a_id.as_str())
                                    || moved_ids.contains(&c.wall_b_id.as_str()))
                        })
                        .map(|c| format!("{:.0}°", c.angle_deg))
                        .collect();
                    let len_parts: Vec<String> = vdrag
                        .endpoints
                        .iter()
                        .filter_map(|(wid, _)| {
                            prj.design
                                .walls
                                .iter()
                                .find(|w| &w.id == wid)
                                .map(|w| format!("{:.0} mm", wall_length(w)))
                        })
                        .collect();
                    if !ang_parts.is_empty() {
                        status = if is_en() {
                            format!(
                                "Wall Corner — Angle: {} | Walls: {}",
                                ang_parts.join(" / "),
                                len_parts.join(" / ")
                            )
                        } else {
                            format!(
                                "Duvar Köşesi — Açı: {} | Duvarlar: {}",
                                ang_parts.join(" / "),
                                len_parts.join(" / ")
                            )
                        };
                    } else {
                        status = if is_en() {
                            format!("Wall End — {}", len_parts.join(" / "))
                        } else {
                            format!("Duvar Ucu — {}", len_parts.join(" / "))
                        };
                    }
                }
            }
            p2.dragging_wall_vertex = Some(vdrag);
            st.status_warning = status;
            st.mark_dirty();
        }
    }

    // Drag stop finalization (marquee selection commit OR save dragged items)
    if resp.drag_stopped() {
        if let (Some(ms), Some(me)) = (p2.marquee_start.take(), p2.marquee_end.take()) {
            if ms.distance(me) > 6.0 {
                let (wx1, wz1) = to_wld(ms);
                let (wx2, wz2) = to_wld(me);
                let crossing = me.x < ms.x; // Right-to-Left = Crossing (AutoCAD), Left-to-Right = Window
                let matched = st
                    .active_project()
                    .map(|p| {
                        select_cabinets_in_box(
                            &p.design,
                            wx1.min(wx2),
                            wz1.min(wz2),
                            wx1.max(wx2),
                            wz1.max(wz2),
                            crossing,
                        )
                    })
                    .unwrap_or_default();
                let cnt = matched.len();
                if multi_mod {
                    st.add_cabinets_to_selection(matched);
                } else {
                    st.set_cabinet_selection(matched);
                }
                if cnt > 0 {
                    st.notify(
                        if is_en() {
                            format!(
                                "{} module(s) selected ({}).",
                                st.selected_cabinet_count(),
                                if crossing { "Crossing Select" } else { "Window Select" }
                            )
                        } else {
                            format!(
                                "{} mobilya seçildi ({}).",
                                st.selected_cabinet_count(),
                                if crossing { "Kesişim Seçimi" } else { "Pencere Seçimi" }
                            )
                        },
                        now,
                    );
                }
            }
        }
        let finished_resize = p2.resizing_cab.take();
        if let Some(ref rs) = finished_resize {
            if let Some(prj) = st.active_project_mut() {
                reconcile_cabinet_after_edit(&mut prj.design, &rs.id);
            }
        }
        let had_move = p2.dragging_cab.take().is_some()
            || p2.dragging_multi.take().is_some()
            || finished_resize.is_some()
            || p2.dragging_fx.take().is_some()
            || p2.dragging_struct.take().is_some()
            || p2.dragging_wall_vertex.take().is_some();
        if had_move {
            st.status_warning.clear();
            st.save_active_project();
        }
    }

    // Draw room, walls, corners, gaps, structures, fixtures, cabinets
    let mut pending_gap_fill: Option<(WallGapInfo, bool)> = None;
    let mut pending_corner_click: Option<(WallCorner, Pos2)> = None;
    let mut pending_wall_dim_click: Option<(String, String, Pos2)> = None;
    if let Some(prj) = st.active_project() {
        let d = &prj.design;
        let (rcx, rcz) = (d.width * 0.5, d.depth * 0.5);
        let corners = detect_wall_corners(d);
        let click_pos = if resp.clicked_by(egui::PointerButton::Primary) && st.plan_tool == 0 {
            resp.interact_pointer_pos()
        } else {
            None
        };

        // 1. Draw wall segments with crisp diagonal/angled miter joins at wall intersections
        draw_walls_with_miters(&painter, d, &corners, zoom, st.selected_wall_id(), &to_scr, &pal);

        // Subtle interactive wall corner / endpoint handles in Select mode (`plan_tool == 0`)
        if st.plan_tool == 0 {
            let wall_verts = collect_wall_vertices(&d.walls);
            let mut any_v_hov = false;
            for (vpt, _) in &wall_verts {
                let sp = to_scr(vpt.x, vpt.y);
                let is_active = p2
                    .dragging_wall_vertex
                    .as_ref()
                    .map(|vd| (vd.cur_world.0 - vpt.x).hypot(vd.cur_world.1 - vpt.y) <= 25.0)
                    .unwrap_or(false);
                let is_hov = !is_active
                    && resp.hover_pos().map(|hp| sp.distance(hp) <= 10.0).unwrap_or(false);
                if is_hov {
                    any_v_hov = true;
                }
                let r_px = if is_active || is_hov { 5.8_f32 } else { 3.6_f32 };
                let fill = if is_active || is_hov {
                    pal.wall_vertex_hover
                } else {
                    pal.wall_vertex_fill
                };
                let brd = if pal.dark { Color32::from_rgb(15, 23, 42) } else { Color32::WHITE };
                painter.rect_filled(
                    Rect::from_center_size(sp, Vec2::splat(r_px * 2.0)),
                    1.5,
                    fill,
                );
                painter.rect_stroke(
                    Rect::from_center_size(sp, Vec2::splat(r_px * 2.0)),
                    1.5,
                    Stroke::new(1.1_f32, brd),
                    StrokeKind::Outside,
                );
            }
            if p2.dragging_wall_vertex.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            } else if any_v_hov {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        }

        // Columns / beams (with selection highlight + 4 corner grip squares)
        for cs in &d.structures {
            let r = Rect::from_min_max(to_scr(cs.x, cs.z), to_scr(cs.x + cs.width, cs.z + cs.depth));
            let is_sel = st.selected_structure_id() == Some(cs.id.as_str());
            let fill = if cs.struct_type == StructureType::Column {
                pal.col_fill
            } else {
                pal.beam_fill
            };
            let stroke_col = if is_sel {
                pal.cab_primary_sel
            } else {
                pal.col_stroke
            };
            let stroke_w = if is_sel { 2.5_f32 } else { 1.5_f32 };
            painter.rect_filled(r, 1.0, fill);
            if cs.struct_type == StructureType::Beam {
                let dash_stroke = Stroke::new(stroke_w, stroke_col);
                draw_dashed_line(&painter, r.left_top(), r.right_top(), 5.0, 3.0, dash_stroke);
                draw_dashed_line(&painter, r.right_top(), r.right_bottom(), 5.0, 3.0, dash_stroke);
                draw_dashed_line(&painter, r.right_bottom(), r.left_bottom(), 5.0, 3.0, dash_stroke);
                draw_dashed_line(&painter, r.left_bottom(), r.left_top(), 5.0, 3.0, dash_stroke);
            } else {
                painter.rect_stroke(
                    r,
                    1.0,
                    Stroke::new(stroke_w, stroke_col),
                    StrokeKind::Inside,
                );
            }
            if is_sel {
                let g = 3.2_f32;
                for corner_p in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
                    painter.rect_filled(
                        Rect::from_center_size(corner_p, Vec2::splat(g * 2.0)),
                        1.0,
                        stroke_col,
                    );
                }
            }
            painter.text(
                r.center(),
                Align2::CENTER_CENTER,
                &cs.name,
                FontId::proportional(9.5),
                pal.col_text,
            );
        }

        // Wall fixture bodies (badges are drawn on top of cabinets below so upper fills never wash out KOMBI/GAZ/SU)
        struct FixtureBadgePlan {
            pill: Rect,
            text: String,
            kind: WallFixtureKind,
        }
        let mut fixture_badges: Vec<FixtureBadgePlan> = Vec::new();
        if st.show_fixtures {
            for fx in &d.fixtures {
                let Some(w) = d.walls.iter().find(|x| x.id == fx.wall_id) else { continue };
                let info = wall_geom_info(w, rcx, rcz);
                let fb = wall_fixture_world_box(fx, w, rcx, rcz);
                let r = Rect::from_min_max(
                    to_scr(fb.aabb.min_x, fb.aabb.min_z),
                    to_scr(fb.aabb.max_x, fb.aabb.max_z),
                );
                let is_sel = st.selected_fixture_id() == Some(fx.id.as_str());
                let col = fixture_color(fx.kind, pal.dark);
                painter.rect_filled(r.expand(2.0), 2.0, col);
                painter.rect_stroke(
                    r.expand(2.0),
                    2.0,
                    Stroke::new(
                        if is_sel { 2.5_f32 } else { 1.0_f32 },
                        if is_sel {
                            pal.cab_primary_sel
                        } else {
                            Color32::from_rgb(15, 23, 42)
                        },
                    ),
                    StrokeKind::Outside,
                );

                // Anchor fixture badge along the wall's outward normal so it stays clear of cabinets
                let fx_txt = format!("{} +{:.0}", fixture_short(fx.kind), fx.elevation_mm);
                let pill_w = (fx_txt.len() as f32 * 5.4 + 8.0).max(40.0);
                let pill_h = 13.5_f32;
                let out_dir = Vec2::new(-info.nx, -info.ny);
                let wall_half_px = (w.thickness * zoom * 0.5).max(2.0);
                let fx_mid_t = fx.offset_mm + fx.width_mm * 0.5;
                let wall_pt = to_scr(w.x1 + info.tx * fx_mid_t, w.y1 + info.ty * fx_mid_t);
                let half_proj = out_dir.x.abs() * (pill_w * 0.5) + out_dir.y.abs() * (pill_h * 0.5);
                let mut fx_pos = wall_pt + out_dir * (wall_half_px + 4.0 + half_proj);
                let mut fx_pill = Rect::from_center_size(fx_pos, Vec2::new(pill_w, pill_h));
                for _ in 0..3 {
                    if fixture_badges.iter().any(|b| b.pill.expand(2.0).intersects(fx_pill)) {
                        fx_pos += out_dir * 15.0;
                        fx_pill = Rect::from_center_size(fx_pos, Vec2::new(pill_w, pill_h));
                    } else {
                        break;
                    }
                }
                fixture_badges.push(FixtureBadgePlan {
                    pill: fx_pill,
                    text: fx_txt,
                    kind: fx.kind,
                });
            }
        }

        // Cabinets: draw base/tall cabinets first, then upper/wall-hung/bridge cabinets on top,
        // then draw all cabinet labels in a top pass separated along each cabinet's local depth axis!
        let mut cab_indices: Vec<usize> = (0..d.cabinets.len()).collect();
        cab_indices.sort_by_key(|&idx| {
            let c = &d.cabinets[idx];
            if c.category.is_wall_hung() || is_overhead_bridge_cabinet(c.category, c.y) {
                1u8
            } else {
                0u8
            }
        });
        let cab_aabbs: Vec<Aabb3D> = d.cabinets.iter().map(cabinet_world_aabb).collect();
        let mut cab_labels: Vec<(Pos2, String, Rect, bool)> = Vec::with_capacity(d.cabinets.len());

        for idx in cab_indices {
            let c = &d.cabinets[idx];
            let bb = &cab_aabbs[idx];
            let r = Rect::from_min_max(to_scr(bb.min_x, bb.min_z), to_scr(bb.max_x, bb.max_z));
            let is_sel = st.is_cabinet_selected(&c.id);
            let is_primary = st.selected_cabinet_id() == Some(c.id.as_str());
            let is_bridge = is_overhead_bridge_cabinet(c.category, c.y);
            let is_upper = c.category.is_wall_hung() || is_bridge;
            let base_fill = cabinet_2d_fill(c.category, c.y, c.height, is_sel, &pal);
            let stroke_col = if is_primary {
                pal.cab_primary_sel
            } else if is_sel {
                pal.cab_multi_sel
            } else {
                pal.cab_stroke
            };
            let stroke_w = if is_sel { 2.5_f32 } else { 1.2_f32 };

            let mut body_rect = r;
            if c.category.is_l_corner() {
                let cg = corner_local_geometry(c);
                let fp = cabinet_footprint_world(c);
                let spts: Vec<Pos2> = fp.iter().map(|pt| to_scr(pt.x, pt.y)).collect();
                if spts.len() >= 5 {
                    let min_sx = spts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                    let max_sx = spts.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                    let min_sy = spts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                    let max_sy = spts.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                    body_rect = Rect::from_min_max(Pos2::new(min_sx, min_sy), Pos2::new(max_sx, max_sy));

                    // Seam-free ear-clipped fill for both 5-point diagonal pentagons & 6-point concave corner polygons
                    fill_polygon_2d(&painter, &spts, base_fill);
                    painter.add(egui::Shape::closed_line(spts.clone(), Stroke::new(stroke_w, stroke_col)));

                    // Door-front indicator line(s) along the true corner front edge(s)
                    let rad = c.rotation_y.to_radians();
                    let cs = rad.cos();
                    let sn = rad.sin();
                    let xf_scr = |p: Point2D| to_scr(c.x + p.x * cs + p.y * sn, c.z - p.x * sn + p.y * cs);
                    let door_col = if is_sel { stroke_col } else { pal.elev_seam };
                    let inset_mm = (c.board_thickness.max(18.0) * 1.4).min(38.0);
                    if cg.is_diagonal && spts.len() == 5 {
                        // Diagonal front door spans p2 -> p4 (spts[2] -> spts[3])
                        painter.line_segment(
                            [spts[2], spts[3]],
                            Stroke::new(stroke_w + 1.1_f32, door_col),
                        );
                        let dx = cg.p4.x - cg.p2.x;
                        let dy = cg.p4.y - cg.p2.y;
                        let dlen = dx.hypot(dy).max(1.0);
                        let mut nx = -dy / dlen;
                        let mut ny = dx / dlen;
                        if nx * cg.p2.x + ny * cg.p2.y < 0.0 {
                            nx = -nx;
                            ny = -ny;
                        }
                        let i2 = Point2D { x: cg.p2.x - nx * inset_mm, y: cg.p2.y - ny * inset_mm };
                        let i4 = Point2D { x: cg.p4.x - nx * inset_mm, y: cg.p4.y - ny * inset_mm };
                        painter.line_segment(
                            [xf_scr(i2), xf_scr(i4)],
                            Stroke::new(0.95_f32, door_col.gamma_multiply(0.75)),
                        );
                    } else if spts.len() == 6 {
                        // Bi-fold mitered front doors span p2 -> p3 (Arm A) and p3 -> p4 (Arm B)
                        painter.line_segment(
                            [spts[2], spts[3]],
                            Stroke::new(stroke_w + 0.9_f32, door_col),
                        );
                        painter.line_segment(
                            [spts[3], spts[4]],
                            Stroke::new(stroke_w + 0.9_f32, door_col),
                        );
                        let a2 = Point2D { x: cg.p2.x - cg.n_a.x * inset_mm, y: cg.p2.y - cg.n_a.y * inset_mm };
                        let a3 = Point2D { x: cg.p3.x - cg.n_a.x * inset_mm, y: cg.p3.y - cg.n_a.y * inset_mm };
                        let b3 = Point2D { x: cg.p3.x - cg.n_b.x * inset_mm, y: cg.p3.y - cg.n_b.y * inset_mm };
                        let b4 = Point2D { x: cg.p4.x - cg.n_b.x * inset_mm, y: cg.p4.y - cg.n_b.y * inset_mm };
                        painter.line_segment(
                            [xf_scr(a2), xf_scr(a3)],
                            Stroke::new(0.9_f32, door_col.gamma_multiply(0.7)),
                        );
                        painter.line_segment(
                            [xf_scr(b3), xf_scr(b4)],
                            Stroke::new(0.9_f32, door_col.gamma_multiply(0.7)),
                        );
                    }
                }
            } else if c.category == CabinetCategory::Island {
                let fp = cabinet_footprint_world(c);
                let spts: Vec<Pos2> = fp.iter().map(|pt| to_scr(pt.x, pt.y)).collect();
                if spts.len() == 4 {
                    let min_sx = spts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                    let max_sx = spts.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                    let min_sy = spts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                    let max_sy = spts.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                    body_rect = Rect::from_min_max(Pos2::new(min_sx, min_sy), Pos2::new(max_sx, max_sy));

                    // Subtle back bar-overhang dashed zone (-Z in local space)
                    if c.bar_overhang_mm > 0.0 {
                        let rad = c.rotation_y.to_radians();
                        let cs = rad.cos();
                        let sn = rad.sin();
                        let xf_scr = |lx: f32, lz: f32| {
                            to_scr(c.x + lx * cs + lz * sn, c.z - lx * sn + lz * cs)
                        };
                        let ov = c.bar_overhang_mm;
                        let p_bl = xf_scr(0.0, 0.0);
                        let p_br = xf_scr(c.width, 0.0);
                        let p_ol = xf_scr(0.0, -ov);
                        let p_or = xf_scr(c.width, -ov);
                        let ov_fill = if pal.dark {
                            Color32::from_rgba_unmultiplied(245, 158, 11, 28)
                        } else {
                            Color32::from_rgba_unmultiplied(180, 120, 40, 26)
                        };
                        let ov_stroke = Stroke::new(
                            1.2_f32,
                            if is_sel {
                                stroke_col
                            } else if pal.dark {
                                Color32::from_rgba_unmultiplied(251, 191, 36, 175)
                            } else {
                                Color32::from_rgba_unmultiplied(146, 94, 24, 175)
                            },
                        );
                        painter.add(egui::Shape::convex_polygon(
                            vec![p_ol, p_or, p_br, p_bl],
                            ov_fill,
                            Stroke::NONE,
                        ));
                        draw_dashed_line(&painter, p_bl, p_ol, 5.0, 3.0, ov_stroke);
                        draw_dashed_line(&painter, p_ol, p_or, 5.0, 3.0, ov_stroke);
                        draw_dashed_line(&painter, p_or, p_br, 5.0, 3.0, ov_stroke);
                        let ov_mid = Pos2::new(
                            (p_ol.x + p_or.x + p_bl.x + p_br.x) * 0.25,
                            (p_ol.y + p_or.y + p_bl.y + p_br.y) * 0.25,
                        );
                        if p_ol.distance(p_bl) >= 12.0 && p_ol.distance(p_or) >= 36.0 {
                            painter.text(
                                ov_mid,
                                Align2::CENTER_CENTER,
                                format!("BAR +{:.0}", ov),
                                FontId::proportional(8.5),
                                if pal.dark {
                                    Color32::from_rgb(253, 224, 71)
                                } else {
                                    Color32::from_rgb(120, 72, 15)
                                },
                            );
                        }
                    }

                    painter.add(egui::Shape::convex_polygon(spts.clone(), base_fill, Stroke::NONE));
                    painter.add(egui::Shape::closed_line(spts, Stroke::new(stroke_w, stroke_col)));
                }
            } else if is_bridge {
                painter.rect_filled(r, 1.5, base_fill);
                let b_stroke = Stroke::new(stroke_w, stroke_col);
                draw_dashed_line(&painter, r.left_top(), r.right_top(), 6.0, 3.5, b_stroke);
                draw_dashed_line(&painter, r.right_top(), r.right_bottom(), 6.0, 3.5, b_stroke);
                draw_dashed_line(&painter, r.right_bottom(), r.left_bottom(), 6.0, 3.5, b_stroke);
                draw_dashed_line(&painter, r.left_bottom(), r.left_top(), 6.0, 3.5, b_stroke);
            } else {
                painter.rect_filled(r, 1.5, base_fill);
                painter.rect_stroke(r, 1.5, Stroke::new(stroke_w, stroke_col), StrokeKind::Inside);
            }

            // Visually draw attached Left & Right Decorative End Panels (Yan Kapama strips)
            if c.left_end_panel != EndPanelMode::None || c.right_end_panel != EndPanelMode::None {
                let rad = c.rotation_y.to_radians();
                let cs = rad.cos();
                let sn = rad.sin();
                let xf_scr = |lx: f32, lz: f32| {
                    to_scr(c.x + lx * cs + lz * sn, c.z - lx * sn + lz * cs)
                };
                let t = if c.board_thickness > 4.0 { c.board_thickness } else { 18.0 };
                let has_overlay_front =
                    (c.door_count > 0 && c.door_style != DoorStyle::Inset) || c.drawer_count > 0;
                let ep_d = if has_overlay_front { c.depth + t + 2.0 } else { c.depth };
                for (is_left, ep_mode) in [(true, c.left_end_panel), (false, c.right_end_panel)] {
                    if ep_mode == EndPanelMode::None {
                        continue;
                    }
                    let raw_t = if ep_mode == EndPanelMode::GlassSide { 8.0 } else { t };
                    let vis_t = raw_t.max(4.5 / zoom.max(0.02));
                    let (x0, x1) = if is_left { (-vis_t, 0.0) } else { (c.width, c.width + vis_t) };
                    let quad = vec![
                        xf_scr(x0, 0.0),
                        xf_scr(x1, 0.0),
                        xf_scr(x1, ep_d),
                        xf_scr(x0, ep_d),
                    ];
                    let (ep_fill, ep_stroke) = end_panel_2d_colors(ep_mode);
                    painter.add(egui::Shape::convex_polygon(
                        quad,
                        ep_fill,
                        Stroke::new(1.1_f32, ep_stroke),
                    ));
                }
            }

            if is_sel {
                // CAD selection grip squares at the 4 corners
                let g = 3.2_f32;
                for corner_p in [body_rect.left_top(), body_rect.right_top(), body_rect.right_bottom(), body_rect.left_bottom()] {
                    painter.rect_filled(
                        Rect::from_center_size(corner_p, Vec2::splat(g * 2.0)),
                        1.0,
                        stroke_col,
                    );
                }
            }

            let overlaps_other_tier = d.cabinets.iter().enumerate().any(|(oi, o)| {
                if oi == idx {
                    return false;
                }
                let o_upper = o.category.is_wall_hung() || is_overhead_bridge_cabinet(o.category, o.y);
                if o_upper == is_upper {
                    return false;
                }
                let obb = &cab_aabbs[oi];
                !(obb.max_x <= bb.min_x + 10.0
                    || obb.min_x >= bb.max_x - 10.0
                    || obb.max_z <= bb.min_z + 10.0
                    || obb.min_z >= bb.max_z - 10.0)
            });
            let (lx_w, lz_w) = cabinet_2d_label_world_pos(c, overlaps_other_tier);
            let short_name = cabinet_2d_short_label(c.category);
            let lbl = if is_bridge {
                format!("{}\n{:.0}×{:.0} +{:.0}", short_name, c.width, c.depth, c.y)
            } else {
                format!("{}\n{:.0}×{:.0}", short_name, c.width, c.depth)
            };
            let has_notch = !compute_cabinet_notches(c, d).is_empty();
            cab_labels.push((to_scr(lx_w, lz_w), lbl, body_rect, has_notch));
        }

        // Top cabinet label pass (cleanly separated along local depth axis, never dimmed by upper fills)
        for (lbl_pos, lbl, body_rect, has_notch) in cab_labels {
            painter.text(
                lbl_pos,
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(9.0),
                pal.cab_label,
            );
            if has_notch {
                painter.rect_filled(
                    Rect::from_min_size(body_rect.left_top() + Vec2::new(2.0, 2.0), Vec2::new(44.0, 13.0)),
                    2.0,
                    Color32::from_rgb(220, 38, 38),
                );
                painter.text(
                    body_rect.left_top() + Vec2::new(24.0, 8.5),
                    Align2::CENTER_CENTER,
                    tr("KERTME", "NOTCH"),
                    FontId::proportional(8.5),
                    Color32::WHITE,
                );
            }
        }

        // Fixture badges on top of cabinets (high-contrast KOMBİ badge + outward-aligned wall pills)
        for fb in &fixture_badges {
            let (bg, brd, fg) = fixture_badge_style(fb.kind, &pal);
            painter.rect_filled(fb.pill, 2.5, bg);
            painter.rect_stroke(fb.pill, 2.5, Stroke::new(0.9_f32, brd), StrokeKind::Inside);
            painter.text(
                fb.pill.center(),
                Align2::CENTER_CENTER,
                &fb.text,
                FontId::proportional(9.0),
                fg,
            );
        }

        // ALL Inner Wall Corners (40°..175°): crisp CAD interior angle arc + clickable `{:.0}°` badge (45°..175°)
        for corner in &corners {
            if !corner.is_inner_corner || !(40.0..=175.0).contains(&corner.angle_deg) {
                continue;
            }
            let ip = to_scr(corner.inner_pt.x, corner.inner_pt.y);
            let occupied = is_corner_occupied(corner, d, false);
            let col = if occupied { pal.corner_occ } else { pal.corner_free };
            let arm_len = 20.0_f32;
            let pa = Pos2::new(
                ip.x + corner.arm_a_dir.x * arm_len,
                ip.y + corner.arm_a_dir.y * arm_len,
            );
            let pb = Pos2::new(
                ip.x + corner.arm_b_dir.x * arm_len,
                ip.y + corner.arm_b_dir.y * arm_len,
            );
            painter.line_segment([ip, pa], Stroke::new(1.5_f32, col.gamma_multiply(0.85)));
            painter.line_segment([ip, pb], Stroke::new(1.5_f32, col.gamma_multiply(0.85)));
            painter.circle_filled(ip, 3.0, col);

            // Crisp dashed CAD interior angle arc from arm_a to arm_b
            let start_ang = corner.arm_a_dir.y.atan2(corner.arm_a_dir.x);
            let sweep_rad = corner.angle_deg.to_radians();
            draw_dashed_arc(
                &painter,
                ip,
                21.0_f32,
                start_ang,
                sweep_rad,
                Stroke::new(1.25_f32, col.gamma_multiply(0.88)),
            );

            // Unit bisector for angle badge placement
            let bx_raw = corner.arm_a_dir.x + corner.arm_b_dir.x;
            let by_raw = corner.arm_a_dir.y + corner.arm_b_dir.y;
            let blen = bx_raw.hypot(by_raw).max(1e-3);
            let bis_x = bx_raw / blen;
            let bis_y = by_raw / blen;
            let badge_dist = if corner.angle_deg < 65.0 { 42.0 } else { 33.0 };
            let badge_center = Pos2::new(ip.x + bis_x * badge_dist, ip.y + bis_y * badge_dist);
            let lbl = format!("{:.0}°", corner.angle_deg);
            let badge_w = (lbl.len() as f32 * 6.0 + 12.0).max(36.0);
            let badge = Rect::from_center_size(badge_center, Vec2::new(badge_w, 16.0));

            let is_clickable = st.plan_tool == 0 && (45.0..=175.0).contains(&corner.angle_deg);
            let is_hov = is_clickable
                && resp.hover_pos().map(|hp| badge.contains(hp)).unwrap_or(false);
            let badge_bg = if is_hov {
                Color32::from_rgb(2, 132, 199)
            } else if occupied {
                if pal.dark {
                    Color32::from_rgba_unmultiplied(15, 118, 110, 215)
                } else {
                    Color32::from_rgba_unmultiplied(16, 124, 16, 225)
                }
            } else if pal.dark {
                Color32::from_rgba_unmultiplied(14, 116, 144, 220)
            } else {
                Color32::from_rgb(0, 103, 192)
            };
            painter.rect_filled(badge, 3.0, badge_bg);
            painter.rect_stroke(
                badge,
                3.0,
                Stroke::new(if is_hov { 1.5_f32 } else { 1.0_f32 }, col),
                StrokeKind::Inside,
            );
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(9.5),
                Color32::WHITE,
            );
            if is_hov {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if is_clickable {
                if let Some(cp) = click_pos {
                    if badge.contains(cp) {
                        pending_corner_click = Some((corner.clone(), cp));
                    }
                }
            }
        }

        // Live HUD callout badge when interactively dragging a wall vertex
        if let Some(ref vd) = p2.dragging_wall_vertex {
            let vscr = to_scr(vd.cur_world.0, vd.cur_world.1);
            if !st.status_warning.is_empty() {
                let hud_txt = st.status_warning.as_str();
                let hw = (hud_txt.len() as f32 * 5.6 + 14.0).clamp(110.0, 340.0);
                let hud_rect = Rect::from_center_size(
                    vscr + Vec2::new(0.0, -24.0),
                    Vec2::new(hw, 18.0),
                );
                painter.rect_filled(hud_rect, 3.0, pal.popup_bg);
                painter.rect_stroke(
                    hud_rect,
                    3.0,
                    Stroke::new(1.2_f32, pal.wall_vertex_hover),
                    StrokeKind::Inside,
                );
                painter.text(
                    hud_rect.center(),
                    Align2::CENTER_CENTER,
                    hud_txt,
                    FontId::proportional(9.5),
                    pal.dim_primary,
                );
            }
        }

        // Clickable inline wall length dimensions — pushed cleanly outward along each wall's outward normal
        // and nudged further outward whenever any fixture badge sits nearby!
        for w in &d.walls {
            let info = wall_geom_info(w, rcx, rcz);
            let a = to_scr(w.x1, w.y1);
            let b = to_scr(w.x2, w.y2);
            let len = wall_length(w);
            let dim_txt = format!("{:.0} mm", len);
            let pill_w = (dim_txt.len() as f32 * 6.4 + 12.0).max(52.0);
            let pill_h = 16.0_f32;
            let out_dir = Vec2::new(-info.nx, -info.ny);
            let wall_half_px = (w.thickness * zoom * 0.5).max(2.5);
            let half_proj = out_dir.x.abs() * (pill_w * 0.5) + out_dir.y.abs() * (pill_h * 0.5);
            let wall_mid = Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            let mut mid = wall_mid + out_dir * (wall_half_px + 7.0 + half_proj);
            let mut pill = Rect::from_center_size(mid, Vec2::new(pill_w, pill_h));
            for _ in 0..3 {
                if fixture_badges.iter().any(|fb| fb.pill.expand(4.0).intersects(pill)) {
                    mid += out_dir * 18.0;
                    pill = Rect::from_center_size(mid, Vec2::new(pill_w, pill_h));
                } else {
                    break;
                }
            }
            let is_editing_this = p2
                .editing_wall_len
                .as_ref()
                .map(|(id, _, _)| id == &w.id)
                .unwrap_or(false);
            let is_hov_dim = st.plan_tool == 0
                && resp.hover_pos().map(|hp| pill.contains(hp)).unwrap_or(false);
            let (pill_bg, pill_brd, txt_col) = if is_editing_this || is_hov_dim {
                if pal.dark {
                    (
                        Color32::from_rgba_unmultiplied(0, 103, 192, 95),
                        Some(Color32::from_rgb(76, 194, 255)),
                        Color32::WHITE,
                    )
                } else {
                    (
                        Color32::from_rgb(220, 235, 250),
                        Some(Color32::from_rgb(0, 103, 192)),
                        Color32::from_rgb(0, 90, 158),
                    )
                }
            } else {
                (pal.dim_pill_bg, None, pal.dim_primary)
            };
            painter.rect_filled(pill, 3.0, pill_bg);
            if let Some(brd) = pill_brd {
                painter.rect_stroke(pill, 3.0, Stroke::new(1.1_f32, brd), StrokeKind::Inside);
            }
            painter.text(
                mid,
                Align2::CENTER_CENTER,
                dim_txt,
                FontId::proportional(11.0),
                txt_col,
            );
            if is_hov_dim {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if let Some(cp) = click_pos {
                if pill.contains(cp) {
                    pending_wall_dim_click = Some((w.id.clone(), format!("{:.0}", len), mid));
                }
            }
        }

        // Custom solids footprint
        let solid_txt_col = if pal.dark { Color32::from_rgb(216, 180, 254) } else { Color32::from_rgb(107, 33, 168) };
        for sol in &d.solids {
            let p = to_scr(sol.x, sol.z);
            painter.circle_filled(p, 8.0, Color32::from_rgb(147, 51, 234));
            painter.text(
                p + Vec2::new(0.0, 14.0),
                Align2::CENTER_CENTER,
                &sol.name,
                FontId::proportional(9.5),
                solid_txt_col,
            );
        }

        // Auto-Kitchen Generator Ghost Preview (non-destructive cyan overlay)
        if let Some(ref ghosts) = st.gen_preview {
            let (g_stroke, g_txt) = if pal.dark {
                (Color32::from_rgb(34, 211, 238), Color32::from_rgb(165, 243, 252))
            } else {
                (Color32::from_rgb(2, 132, 199), Color32::from_rgb(3, 105, 161))
            };
            for g in ghosts {
                let bb = cabinet_world_aabb(g);
                let gr = Rect::from_min_max(to_scr(bb.min_x, bb.min_z), to_scr(bb.max_x, bb.max_z));
                let gfill = if g.category.is_wall_hung() || is_overhead_bridge_cabinet(g.category, g.y) {
                    Color32::from_rgba_unmultiplied(14, 165, 233, 45)
                } else {
                    Color32::from_rgba_unmultiplied(14, 165, 233, 80)
                };
                if g.category.is_l_corner() {
                    let fp = cabinet_footprint_world(g);
                    let spts: Vec<Pos2> = fp.iter().map(|pt| to_scr(pt.x, pt.y)).collect();
                    if spts.len() >= 5 {
                        fill_polygon_2d(&painter, &spts, gfill);
                        painter.add(egui::Shape::closed_line(spts, Stroke::new(1.5_f32, g_stroke)));
                    }
                    let (glx, glz) = cabinet_2d_label_world_pos(g, false);
                    painter.text(
                        to_scr(glx, glz),
                        Align2::CENTER_CENTER,
                        format!("{:.0}°", g.corner_angle_deg),
                        FontId::proportional(9.0),
                        g_txt,
                    );
                } else {
                    painter.rect_filled(gr, 2.0, gfill);
                    painter.rect_stroke(gr, 2.0, Stroke::new(1.5_f32, g_stroke), StrokeKind::Inside);
                    painter.text(
                        gr.center(),
                        Align2::CENTER_CENTER,
                        format!("{:.0}", g.width),
                        FontId::proportional(9.0),
                        g_txt,
                    );
                }
            }
        }

        // Live CAD Wall Clearance Snap Guides & Direct Edge Resize Handles for single selected cabinet
        if let Some((ref rid, lp, rp, _sx, _sz, _sw, _rot)) = active_resize_handles {
            let handle_fill = if pal.dark { Color32::from_rgb(34, 211, 238) } else { Color32::from_rgb(0, 103, 192) };
            let handle_brd = if pal.dark { Color32::from_rgb(15, 23, 42) } else { Color32::WHITE };
            // Draw resize handles on Left & Right edges
            for hp in [lp, rp] {
                let hov = resp.hover_pos().map(|p| p.distance(hp) <= 10.0).unwrap_or(false);
                painter.circle_filled(hp, if hov { 6.5 } else { 5.0 }, handle_fill);
                painter.circle_stroke(hp, if hov { 6.5 } else { 5.0 }, Stroke::new(1.5_f32, handle_brd));
            }

            // Compute left/right wall clearance dimension callouts along the wall this cabinet sits on
            if let Some(sel_cab) = d.cabinets.iter().find(|c| &c.id == rid) {
                for w in &d.walls {
                    let info = wall_geom_info(w, rcx, rcz);
                    let rdiff = ((sel_cab.rotation_y - info.rotation_y_deg + 540.0) % 360.0 - 180.0).abs();
                    if rdiff > 15.0 {
                        continue;
                    }
                    let half_t = w.thickness * 0.5;
                    let perp = ((sel_cab.x - info.cab_origin_x) * info.nx + (sel_cab.z - info.cab_origin_y) * info.ny - half_t).abs();
                    if perp > 120.0 {
                        continue;
                    }
                    let (t_min, t_max) = wall_inner_span(w, &info, &corners);
                    let my_t0 = (sel_cab.x - info.cab_origin_x) * info.cab_tx + (sel_cab.z - info.cab_origin_y) * info.cab_ty;
                    let my_t1 = my_t0 + sel_cab.width;
                    let mut left_bound = t_min;
                    let mut right_bound = t_max;
                    for other in &d.cabinets {
                        if other.id == sel_cab.id { continue; }
                        if other.y + other.height <= sel_cab.y + 10.0 || other.y >= sel_cab.y + sel_cab.height - 10.0 { continue; }
                        let ocs = cabinet_world_corners(other);
                        let mut o0 = f32::MAX;
                        let mut o1 = f32::MIN;
                        let mut op0 = f32::MAX;
                        let mut op1 = f32::MIN;
                        for pt in ocs {
                            let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
                            let p = (pt.x - info.cab_origin_x) * info.nx + (pt.y - info.cab_origin_y) * info.ny - half_t;
                            o0 = o0.min(t); o1 = o1.max(t);
                            op0 = op0.min(p); op1 = op1.max(p);
                        }
                        if op1 < 20.0 || op0 > sel_cab.depth - 20.0 { continue; }
                        if o1 <= my_t0 + 2.0 { left_bound = left_bound.max(o1); }
                        if o0 >= my_t1 - 2.0 { right_bound = right_bound.min(o0); }
                    }
                    let dim_off = sel_cab.depth + 140.0;
                    let dim_col = pal.clearance_col;
                    if my_t0 - left_bound >= 25.0 {
                        let a = to_scr(info.cab_origin_x + info.cab_tx * left_bound + info.nx * (half_t + dim_off), info.cab_origin_y + info.cab_ty * left_bound + info.ny * (half_t + dim_off));
                        let b = to_scr(info.cab_origin_x + info.cab_tx * my_t0 + info.nx * (half_t + dim_off), info.cab_origin_y + info.cab_ty * my_t0 + info.ny * (half_t + dim_off));
                        painter.line_segment([a, b], Stroke::new(1.2_f32, dim_col));
                        painter.text(Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5 - 8.0), Align2::CENTER_CENTER, format!("{:.0}", my_t0 - left_bound), FontId::proportional(9.5), dim_col);
                    }
                    if right_bound - my_t1 >= 25.0 {
                        let a = to_scr(info.cab_origin_x + info.cab_tx * my_t1 + info.nx * (half_t + dim_off), info.cab_origin_y + info.cab_ty * my_t1 + info.ny * (half_t + dim_off));
                        let b = to_scr(info.cab_origin_x + info.cab_tx * right_bound + info.nx * (half_t + dim_off), info.cab_origin_y + info.cab_ty * right_bound + info.ny * (half_t + dim_off));
                        painter.line_segment([a, b], Stroke::new(1.2_f32, dim_col));
                        painter.text(Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5 - 8.0), Align2::CENTER_CENTER, format!("{:.0}", right_bound - my_t1), FontId::proportional(9.5), dim_col);
                    }
                    break;
                }
            }
        }

        // Wall gap chips (clickable fill!)
        let gap_bg = if pal.dark { Color32::from_rgba_unmultiplied(16, 185, 129, 200) } else { Color32::from_rgb(16, 124, 16) };
        let gap_fg = if pal.dark { Color32::BLACK } else { Color32::WHITE };
        for w in &d.walls {
            for gap in detect_wall_gaps(w, d) {
                if gap.width_mm < 60.0 || gap.width_mm > 1200.0 {
                    continue;
                }
                let p = to_scr(gap.world_x, gap.world_z);
                let chip = Rect::from_center_size(p + Vec2::new(0.0, 18.0), Vec2::new(66.0, 18.0));
                painter.rect_filled(chip, 3.0, gap_bg);
                painter.text(
                    chip.center(),
                    Align2::CENTER_CENTER,
                    format!("+{:.0}mm", gap.width_mm),
                    FontId::proportional(9.5),
                    gap_fg,
                );
                if let Some(cp) = click_pos {
                    if chip.contains(cp) {
                        pending_gap_fill = Some((gap, false));
                    }
                }
            }
        }
    }

    if let Some((wid, cur_str, pos)) = pending_wall_dim_click {
        p2.editing_wall_len = Some((wid, cur_str, pos));
        p2.editing_wall_focus_req = true;
        p2.corner_popup = None;
        p2.ctx_open = false;
    }

    if let Some((corner, pos)) = pending_corner_click {
        p2.corner_popup_angle = corner.angle_deg;
        p2.corner_popup = Some((corner, pos));
        p2.editing_wall_len = None;
    }

    if let Some((gap, as_filler)) = pending_gap_fill {
        st.push_undo();
        let new_id = gen_id("cab");
        if let Some(prj) = st.active_project_mut() {
            let cat = if as_filler || gap.width_mm < 220.0 {
                CabinetCategory::FillerStrip
            } else {
                CabinetCategory::Base
            };
            let mut cab = create_cabinet_from_preset(
                &new_id,
                cat,
                gap.world_x,
                gap.world_z,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            cab.width = gap.width_mm.max(60.0);
            cab.rotation_y = gap.rotation_y;
            cab.name = if is_en() {
                format!("Filler/Gap Module ({:.0})", cab.width)
            } else {
                format!("Dolgu/Boşluk Modülü ({:.0})", cab.width)
            };
            prj.design.cabinets.push(cab);
        }
        st.select_single_cabinet(new_id);
        st.save_active_project();
        st.notify(
            if is_en() {
                format!("Filled {:.0}mm gap.", gap.width_mm)
            } else {
                format!("{:.0}mm boşluk dolduruldu.", gap.width_mm)
            },
            now,
        );
    }

    // Active Marquee Selection Box preview (AutoCAD Window vs Crossing)
    if let (Some(ms), Some(me)) = (p2.marquee_start, p2.marquee_end) {
        if ms.distance(me) > 4.0 {
            let crossing = me.x < ms.x;
            let mrect = Rect::from_two_pos(ms, me);
            let (fill, stroke, label) = if crossing {
                (
                    Color32::from_rgba_unmultiplied(34, 197, 94, 42),
                    Color32::from_rgb(34, 197, 94),
                    tr("Kesişim Seçimi", "Crossing Select"),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(59, 130, 246, 48),
                    Color32::from_rgb(59, 130, 246),
                    tr("Pencere Seçimi", "Window Select"),
                )
            };
            painter.rect_filled(mrect, 0.0, fill);
            painter.rect_stroke(mrect, 0.0, Stroke::new(1.5_f32, stroke), StrokeKind::Inside);

            let (wx1, wz1) = to_wld(ms);
            let (wx2, wz2) = to_wld(me);
            let preview_cnt = st
                .active_project()
                .map(|p| {
                    select_cabinets_in_box(
                        &p.design,
                        wx1.min(wx2),
                        wz1.min(wz2),
                        wx1.max(wx2),
                        wz1.max(wz2),
                        crossing,
                    )
                    .len()
                })
                .unwrap_or(0);
            painter.text(
                mrect.left_top() + Vec2::new(6.0, -8.0),
                Align2::LEFT_BOTTOM,
                format!("{} ({})", label, preview_cnt),
                FontId::proportional(10.5),
                stroke,
            );
        }
    }

    // Active wall preview
    if let Some((sx, sy)) = p2.wall_start {
        if let Some(hp) = resp.hover_pos() {
            painter.line_segment([to_scr(sx, sy), hp], Stroke::new(2.0_f32, Color32::from_rgb(217, 119, 6)));
        }
    }
    // Active ruler preview
    if let (Some((x1, z1)), Some((x2, z2))) = (p2.ruler_start, p2.ruler_end) {
        let a = to_scr(x1, z1);
        let b = to_scr(x2, z2);
        let ruler_col = pal.inner_span_col;
        painter.line_segment([a, b], Stroke::new(2.0_f32, ruler_col));
        let dist = (x2 - x1).hypot(z2 - z1);
        let mid = Pos2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5 - 10.0);
        let rtxt = format!("{:.0} mm", dist);
        let rpill = Rect::from_center_size(mid, Vec2::new((rtxt.len() as f32 * 6.4 + 8.0).max(48.0), 15.0));
        painter.rect_filled(rpill, 2.0, pal.dim_pill_bg);
        painter.text(
            mid,
            Align2::CENTER_CENTER,
            rtxt,
            FontId::proportional(11.5),
            ruler_col,
        );
    }

    // Bottom CAD status hint bar
    let hint_txt = if !st.status_warning.is_empty() {
        st.status_warning.clone()
    } else {
        tr(
            "Boş Alan Sürükle: Kutu Seçimi (Sağa:Pencere / Sola:Kesişim) | Ctrl+Tık: Çoklu Seç | Tekerlek: İmleç Zoom | Orta/Sağ Sürükle: Pan",
            "Drag Empty: Box Select (Right:Window / Left:Crossing) | Ctrl+Click: Multi-Select | Wheel: Cursor Zoom | Mid/Right Drag: Pan",
        )
        .into()
    };
    let hint_col = if !st.status_warning.is_empty() {
        pal.hint_warn
    } else {
        pal.hint_text
    };
    let bar = Rect::from_min_size(
        rect.left_bottom() + Vec2::new(8.0, -22.0),
        Vec2::new((rect.width() - 16.0).min(760.0), 18.0),
    );
    painter.rect_filled(bar, 3.0, pal.hint_bg);
    painter.rect_stroke(bar, 3.0, Stroke::new(1.0_f32, pal.hint_border), StrokeKind::Inside);
    painter.text(
        bar.left_center() + Vec2::new(6.0, 0.0),
        Align2::LEFT_CENTER,
        hint_txt,
        FontId::proportional(10.5),
        hint_col,
    );

    let screen_rect = ui.ctx().screen_rect();
    let safe_rect = screen_rect.shrink(8.0);
    let max_popup_h = (screen_rect.height() - 48.0).clamp(240.0, 560.0);
    let any_ptr_pressed = ui.input(|i| i.pointer.any_pressed());
    let ptr_press_pos = ui.input(|i| i.pointer.interact_pos());

    // Inline Wall Length Editor Popover (Select mode click on wall mm dimension pill)
    if p2.editing_wall_len.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        p2.editing_wall_len = None;
        p2.editing_wall_focus_req = false;
    }
    if let Some((wid, mut buf, wpos)) = p2.editing_wall_len.clone() {
        let est_w = 216.0_f32;
        let est_h = 86.0_f32;
        let fx = (wpos.x - est_w * 0.5)
            .clamp(safe_rect.left(), (safe_rect.right() - est_w).max(safe_rect.left()));
        let fy = if wpos.y + 14.0 + est_h > safe_rect.bottom() {
            (wpos.y - 14.0 - est_h).max(safe_rect.top())
        } else {
            (wpos.y + 14.0).max(safe_rect.top())
        };
        let mut submit = false;
        let mut cancel = false;
        let area_resp = egui::Area::new(egui::Id::new("inline_wall_len_2d"))
            .fixed_pos(Pos2::new(fx, fy))
            .constrain(true)
            .constrain_to(safe_rect)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(pal.popup_bg)
                    .stroke(Stroke::new(
                        1.2_f32,
                        if pal.dark {
                            Color32::from_rgb(76, 194, 255)
                        } else {
                            Color32::from_rgb(0, 103, 192)
                        },
                    ))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_width(196.0);
                        ui.label(
                            egui::RichText::new(tr("Duvar Boyu Düzenle (mm)", "Edit Wall Length (mm)"))
                                .size(11.5)
                                .strong()
                                .color(if pal.dark {
                                    Color32::from_rgb(232, 236, 242)
                                } else {
                                    Color32::from_rgb(26, 29, 33)
                                }),
                        );
                        ui.add_space(4.0);
                        let te_resp = ui.add(
                            egui::TextEdit::singleline(&mut buf)
                                .desired_width(180.0)
                                .hint_text("600 - 15000 mm"),
                        );
                        if p2.editing_wall_focus_req {
                            te_resp.request_focus();
                            p2.editing_wall_focus_req = false;
                        }
                        if (te_resp.has_focus() || te_resp.lost_focus())
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                        {
                            submit = true;
                        }
                        ui.add_space(5.0);
                        ui.horizontal(|ui| {
                            let ok_btn = egui::Button::new(
                                egui::RichText::new(tr("Uygula", "Apply"))
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(0, 103, 192))
                            .corner_radius(3.0);
                            if ui.add(ok_btn).clicked() {
                                submit = true;
                            }
                            if ui.button(tr("İptal", "Cancel")).clicked() {
                                cancel = true;
                            }
                        });
                    });
            });

        if submit {
            if let Ok(val) = buf.trim().replace(',', ".").parse::<f32>() {
                if val.is_finite() && val > 0.0 {
                    let clamped = val.clamp(600.0, 15000.0).round();
                    st.push_undo_named(tr("Duvar Boyu Değiştirildi", "Wall Length Resized"));
                    let resized = st
                        .active_project_mut()
                        .map(|prj| resize_wall_length(&mut prj.design, &wid, clamped))
                        .unwrap_or(false);
                    if resized {
                        st.save_active_project();
                        st.notify(
                            if is_en() {
                                format!("Wall length updated to {:.0} mm.", clamped)
                            } else {
                                format!("Duvar boyu {:.0} mm olarak güncellendi.", clamped)
                            },
                            now,
                        );
                    }
                }
            }
            p2.editing_wall_len = None;
            p2.editing_wall_focus_req = false;
        } else if cancel {
            p2.editing_wall_len = None;
            p2.editing_wall_focus_req = false;
        } else if any_ptr_pressed
            && ptr_press_pos
                .map(|p| !area_resp.response.rect.contains(p))
                .unwrap_or(false)
            && !resp.clicked_by(egui::PointerButton::Primary)
        {
            p2.editing_wall_len = None;
            p2.editing_wall_focus_req = false;
        } else {
            p2.editing_wall_len = Some((wid, buf, wpos));
        }
    }

    // Corner quick-place & angle-edit popup (constrained, upward-flipped, scrollable, Esc + click-outside-to-close)
    if p2.corner_popup.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        p2.corner_popup = None;
    }
    if let Some((corner, cpos)) = p2.corner_popup.clone() {
        let est_w = 272.0_f32;
        let est_h = 285.0_f32.min(max_popup_h);
        let fx = cpos.x.min((safe_rect.right() - est_w).max(safe_rect.left())).max(safe_rect.left());
        let fy = if cpos.y + est_h > safe_rect.bottom() {
            (cpos.y - est_h).max(safe_rect.top())
        } else {
            cpos.y.max(safe_rect.top())
        };
        let mut apply_corner_angle: Option<(f32, bool, bool)> = None; // (target_deg, push_undo, save_now)
        let mut edit_ang = p2.corner_popup_angle.clamp(45.0, 170.0);
        let area_resp = egui::Area::new(egui::Id::new("ctx_corner_place_2d"))
            .fixed_pos(Pos2::new(fx, fy))
            .constrain(true)
            .constrain_to(safe_rect)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(pal.popup_bg)
                    .stroke(Stroke::new(1.0_f32, pal.popup_border))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("ctx_corner_2d_scroll")
                            .max_height(max_popup_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.set_min_width(248.0);
                                ui.strong(if is_en() {
                                    format!("Wall Corner ({:.1}°)", corner.angle_deg)
                                } else {
                                    format!("Duvar Köşesi ({:.1}°)", corner.angle_deg)
                                });
                                ui.separator();
                                let deg_lbl = format!("{:.0}°", corner.angle_deg);
                                for (cat, diag, lbl) in [
                                    (
                                        CabinetCategory::CornerLBase,
                                        false,
                                        if is_en() {
                                            format!("+ Corner Base ({})", deg_lbl)
                                        } else {
                                            format!("+ Köşe Alt Dolap ({})", deg_lbl)
                                        },
                                    ),
                                    (
                                        CabinetCategory::CornerLWall,
                                        false,
                                        if is_en() {
                                            format!("+ Corner Wall ({})", deg_lbl)
                                        } else {
                                            format!("+ Köşe Üst Dolap ({})", deg_lbl)
                                        },
                                    ),
                                    (
                                        CabinetCategory::CornerWardrobe,
                                        false,
                                        if is_en() {
                                            format!("+ Corner Wardrobe ({})", deg_lbl)
                                        } else {
                                            format!("+ Köşe Gardırop ({})", deg_lbl)
                                        },
                                    ),
                                    (
                                        CabinetCategory::CornerLBase,
                                        true,
                                        if is_en() {
                                            format!("+ Diagonal Front Corner ({})", deg_lbl)
                                        } else {
                                            format!("+ Çapraz Ön Kapaklı Köşe ({})", deg_lbl)
                                        },
                                    ),
                                ] {
                                    if ui.button(lbl).clicked() {
                                        st.push_undo_named(tr("Parametrik Köşe Modülü Eklendi", "Parametric Corner Module Added"));
                                        let new_id = gen_id("cab");
                                        if let Some(prj) = st.active_project_mut() {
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
                                            cab.corner_diagonal_front = diag;
                                            if diag {
                                                cab.name = if is_en() {
                                                    format!("Diagonal Corner Base ({:.0}°)", corner.angle_deg)
                                                } else {
                                                    format!("Çapraz Köşe Alt Dolap ({:.0}°)", corner.angle_deg)
                                                };
                                            }
                                            prj.design.cabinets.push(cab);
                                        }
                                        st.select_single_cabinet(new_id);
                                        st.save_active_project();
                                        st.notify(
                                            if is_en() {
                                                format!(
                                                    "Placed at corner ({:.0}°): {}",
                                                    corner.angle_deg,
                                                    cat.label()
                                                )
                                            } else {
                                                format!(
                                                    "Köşeye yerleştirildi ({:.0}°): {}",
                                                    corner.angle_deg,
                                                    cat.label()
                                                )
                                            },
                                            now,
                                        );
                                        p2.corner_popup = None;
                                    }
                                }
                                ui.separator();
                                ui.small(tr("Köşe Açısını Düzenle (45°..170°):", "Edit Corner Angle (45°..170°):"));
                                ui.horizontal(|ui| {
                                    let dv_resp = ui.add(
                                        egui::DragValue::new(&mut edit_ang)
                                            .range(45.0..=170.0)
                                            .speed(0.5)
                                            .suffix("°"),
                                    );
                                    if dv_resp.drag_started() {
                                        st.push_undo_named(tr("Duvar Köşe Açısı Değiştirildi", "Wall Corner Angle Edited"));
                                    }
                                    if dv_resp.changed() {
                                        let push_u = !dv_resp.dragged();
                                        apply_corner_angle = Some((edit_ang, push_u, !dv_resp.dragged()));
                                    }
                                    if dv_resp.drag_stopped() {
                                        apply_corner_angle = Some((edit_ang, false, true));
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    for preset in [60.0_f32, 90.0, 120.0, 135.0, 150.0] {
                                        let active = (corner.angle_deg - preset).abs() < 0.8;
                                        if ui
                                            .selectable_label(active, format!("{:.0}°", preset))
                                            .clicked()
                                        {
                                            edit_ang = preset;
                                            apply_corner_angle = Some((preset, true, true));
                                        }
                                    }
                                });
                                ui.separator();
                                if ui.small_button(tr("Kapat", "Close")).clicked() {
                                    p2.corner_popup = None;
                                }
                            });
                    });
            });
        p2.corner_popup_angle = edit_ang;
        if let Some((target_ang, push_undo, save_now)) = apply_corner_angle {
            if push_undo {
                st.push_undo_named(tr("Duvar Köşe Açısı Değiştirildi", "Wall Corner Angle Edited"));
            }
            let updated_corner = st.active_project_mut().and_then(|prj| {
                // Remember any corner cabinets currently anchored at this corner
                let anchored_ids: Vec<String> = prj
                    .design
                    .cabinets
                    .iter()
                    .filter(|c| {
                        c.category.is_l_corner()
                            && (c.x - corner.inner_pt.x).hypot(c.z - corner.inner_pt.y) <= 140.0
                    })
                    .map(|c| c.id.clone())
                    .collect();
                if !set_wall_corner_angle(&mut prj.design, &corner.id, target_ang) {
                    return None;
                }
                let next_corner = detect_wall_corners(&prj.design)
                    .into_iter()
                    .find(|nc| nc.id == corner.id);
                if let Some(ref nc) = next_corner {
                    for cid in anchored_ids {
                        if let Some(cab) = prj.design.cabinets.iter_mut().find(|c| c.id == cid) {
                            cab.x = nc.inner_pt.x.round();
                            cab.z = nc.inner_pt.y.round();
                            cab.rotation_y = nc.corner_rotation_y;
                            cab.corner_angle_deg = nc.angle_deg;
                        }
                    }
                }
                next_corner
            });
            if let Some(nc) = updated_corner {
                p2.corner_popup_angle = nc.angle_deg;
                if p2.corner_popup.is_some() {
                    p2.corner_popup = Some((nc.clone(), cpos));
                }
                st.mark_dirty();
                if save_now {
                    st.save_active_project();
                    st.notify(
                        if is_en() {
                            format!("Wall corner angle updated to {:.1}°.", nc.angle_deg)
                        } else {
                            format!("Duvar köşe açısı {:.1}° olarak güncellendi.", nc.angle_deg)
                        },
                        now,
                    );
                }
            }
        }
        if any_ptr_pressed {
            if let Some(pos) = ptr_press_pos {
                if !area_resp.response.rect.contains(pos) {
                    p2.corner_popup = None;
                }
            }
        }
    }

    // Right-click Sub-Part / Multi-Select popup in 2D Plan (constrained, smart upward flip, ScrollArea, click-outside + Esc)
    if p2.ctx_open && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        p2.ctx_open = false;
    }
    if p2.ctx_open {
        let (est_w, est_h) = if p2.ctx_multi_count > 1 {
            (240.0_f32, 200.0_f32.min(max_popup_h))
        } else if matches!(p2.ctx_target, Selection::Cabinet(_)) {
            (330.0_f32, 460.0_f32.min(max_popup_h))
        } else if matches!(p2.ctx_target, Selection::Structure(_)) {
            (230.0_f32, 205.0_f32.min(max_popup_h))
        } else if matches!(p2.ctx_target, Selection::Wall(_)) {
            (225.0_f32, 185.0_f32.min(max_popup_h))
        } else {
            (215.0_f32, 130.0_f32.min(max_popup_h))
        };
        let px = p2
            .ctx_pos
            .x
            .min((safe_rect.right() - est_w).max(safe_rect.left()))
            .max(safe_rect.left());
        let py = if p2.ctx_pos.y + est_h > safe_rect.bottom() {
            (p2.ctx_pos.y - est_h).max(safe_rect.top())
        } else {
            p2.ctx_pos.y.max(safe_rect.top())
        };

        let area_resp = egui::Area::new(egui::Id::new("ctx_interchange_2d"))
            .fixed_pos(Pos2::new(px, py))
            .constrain(true)
            .constrain_to(safe_rect)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(pal.popup_bg)
                    .stroke(Stroke::new(1.0_f32, pal.popup_border))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("ctx_interchange_2d_scroll")
                            .max_height(max_popup_h)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                if p2.ctx_multi_count > 1 {
                                    ui.set_min_width(210.0);
                                    ui.strong(if is_en() {
                                        format!("Multi-Select ({} Modules)", p2.ctx_multi_count)
                                    } else {
                                        format!("Çoklu Seçim ({} Modül)", p2.ctx_multi_count)
                                    });
                                    ui.separator();
                                    if ui.button(tr("↔ Yan Yana Diz (0mm)", "↔ Align Side-by-Side (0mm)")).clicked() {
                                        align_selected_cabinets_row(st, now);
                                        p2.ctx_open = false;
                                    }
                                    if ui.button(tr("+90° Seçilileri Döndür", "Rotate Selected +90°")).clicked() {
                                        rotate_selected_cabinets(st, 90.0, now);
                                        p2.ctx_open = false;
                                    }
                                    if ui.button(tr("Seçilileri Duvara Yasla", "Snap Selected to Wall")).clicked() {
                                        snap_selected_cabinets_to_wall(st, now);
                                        p2.ctx_open = false;
                                    }
                                    ui.separator();
                                    if ui.button(if is_en() {
                                        format!("Delete {} Selected Modules", p2.ctx_multi_count)
                                    } else {
                                        format!("Seçili {} Modülü Sil", p2.ctx_multi_count)
                                    }).clicked() {
                                        st.delete_selected_items(now);
                                        p2.ctx_open = false;
                                    }
                                    if ui.small_button(tr("Kapat", "Close")).clicked() {
                                        p2.ctx_open = false;
                                    }
                                } else {
                                    match p2.ctx_target.clone() {
                                        Selection::Cabinet(id) => {
                                            if render_cabinet_subpart_context_menu(ui, st, &id, None, None, now) {
                                                p2.ctx_open = false;
                                            }
                                        }
                                        Selection::Fixture(id) => {
                                            ui.set_min_width(190.0);
                                            ui.strong(tr("Tesisat / Pencere", "Fixture / Window"));
                                            ui.separator();
                                            if ui.button(tr("Sil", "Delete")).clicked() {
                                                st.push_undo_named(tr("Tesisat Silindi", "Fixture Deleted"));
                                                if let Some(p) = st.active_project_mut() {
                                                    p.design.fixtures.retain(|x| x.id != id);
                                                }
                                                st.clear_selection();
                                                st.save_active_project();
                                                p2.ctx_open = false;
                                            }
                                            if ui.small_button(tr("Kapat", "Close")).clicked() {
                                                p2.ctx_open = false;
                                            }
                                        }
                                        Selection::Structure(id) => {
                                            ui.set_min_width(205.0);
                                            let info = st.active_project().and_then(|p| {
                                                p.design.structures.iter().find(|s| s.id == id).map(|s| {
                                                    (
                                                        s.name.clone(),
                                                        s.struct_type,
                                                        s.width,
                                                        s.height,
                                                        s.depth,
                                                        p.design.width,
                                                        p.design.depth,
                                                        p.design.height,
                                                    )
                                                })
                                            });
                                            if let Some((sname, stype, sw, sh, sd, rw, rd, rh)) = info {
                                                let tlbl = if stype == StructureType::Column {
                                                    tr("Kolon", "Column")
                                                } else {
                                                    tr("Kiriş", "Beam")
                                                };
                                                ui.strong(format!("{} ({})", sname, tlbl));
                                                ui.small(format!("{:.0}×{:.0}×{:.0} mm", sw, sh, sd));
                                                ui.separator();
                                                if ui.button(tr("Kolon ↔ Kiriş Değiştir", "Toggle Column ↔ Beam")).clicked() {
                                                    st.push_undo_named(tr("Kolon/Kiriş Tipi Değiştirildi", "Column/Beam Type Changed"));
                                                    if let Some(p) = st.active_project_mut() {
                                                        if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                            if cs.struct_type == StructureType::Column {
                                                                cs.struct_type = StructureType::Beam;
                                                                cs.height = 350.0_f32.min(rh);
                                                                cs.y = (rh - cs.height).max(0.0).round();
                                                                if cs.name.starts_with("Kolon") {
                                                                    cs.name = cs.name.replacen("Kolon", "Kiriş", 1);
                                                                } else if cs.name.starts_with("Column") {
                                                                    cs.name = cs.name.replacen("Column", "Beam", 1);
                                                                }
                                                            } else {
                                                                cs.struct_type = StructureType::Column;
                                                                cs.y = 0.0;
                                                                cs.height = rh;
                                                                if cs.name.starts_with("Kiriş") {
                                                                    cs.name = cs.name.replacen("Kiriş", "Kolon", 1);
                                                                } else if cs.name.starts_with("Beam") {
                                                                    cs.name = cs.name.replacen("Beam", "Column", 1);
                                                                }
                                                            }
                                                        }
                                                    }
                                                    st.mark_dirty();
                                                    st.save_active_project();
                                                    st.notify(tr("Yapı elemanı tipi değiştirildi.", "Structural element type changed."), now);
                                                    p2.ctx_open = false;
                                                }
                                                if ui.button(tr("Oda Ortasına Al", "Center in Room")).clicked() {
                                                    st.push_undo_named(tr("Kolon/Kiriş Ortalandı", "Column/Beam Centered"));
                                                    if let Some(p) = st.active_project_mut() {
                                                        if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                            cs.x = ((rw - cs.width) * 0.5).max(0.0).round();
                                                            cs.z = ((rd - cs.depth) * 0.5).max(0.0).round();
                                                        }
                                                    }
                                                    st.mark_dirty();
                                                    st.save_active_project();
                                                    st.notify(tr("Yapı elemanı oda ortasına alındı.", "Structural element centered in room."), now);
                                                    p2.ctx_open = false;
                                                }
                                                if ui.button(tr("Sol Üst Köşeye Al", "Move to Top-Left Corner")).clicked() {
                                                    st.push_undo_named(tr("Kolon/Kiriş Köşeye Alındı", "Column/Beam Moved to Corner"));
                                                    if let Some(p) = st.active_project_mut() {
                                                        if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                            cs.x = 0.0;
                                                            cs.z = 0.0;
                                                        }
                                                    }
                                                    st.mark_dirty();
                                                    st.save_active_project();
                                                    st.notify(tr("Yapı elemanı sol üst köşeye alındı.", "Structural element moved to top-left corner."), now);
                                                    p2.ctx_open = false;
                                                }
                                                ui.separator();
                                                if ui.button(tr("Sil", "Delete")).clicked() {
                                                    st.push_undo_named(tr("Kolon/Kiriş Silindi", "Column/Beam Deleted"));
                                                    if let Some(p) = st.active_project_mut() {
                                                        p.design.structures.retain(|x| x.id != id);
                                                    }
                                                    st.clear_selection();
                                                    st.save_active_project();
                                                    st.notify(tr("Kolon/Kiriş silindi.", "Column/Beam deleted."), now);
                                                    p2.ctx_open = false;
                                                }
                                                if ui.small_button(tr("Kapat", "Close")).clicked() {
                                                    p2.ctx_open = false;
                                                }
                                            } else {
                                                p2.ctx_open = false;
                                            }
                                        }
                                        Selection::Wall(id) => {
                                            ui.set_min_width(205.0);
                                            let w_info = st.active_project().and_then(|p| {
                                                let w_count = p.design.walls.len();
                                                p.design.walls.iter().enumerate().find(|(_, w)| w.id == id).map(|(idx, w)| {
                                                    (idx, w.id.to_uppercase(), wall_length(w), w.height, w_count)
                                                })
                                            });
                                            if let Some((w_idx, w_tag, w_len, w_h, w_count)) = w_info {
                                                ui.strong(if is_en() {
                                                    format!("Wall: {} ({:.0}×{:.0} mm)", w_tag, w_len, w_h)
                                                } else {
                                                    format!("Duvar: {} ({:.0}×{:.0} mm)", w_tag, w_len, w_h)
                                                });
                                                ui.separator();
                                                if ui.button(tr("2D Cepheyi Aç", "Open 2D Elevation")).clicked() {
                                                    st.view_mode = 3;
                                                    st.elev_wall_idx = w_idx;
                                                    p2.ctx_open = false;
                                                }
                                                let next_mode = if st.wall_display_mode == WallDisplayMode::HalfHeight {
                                                    WallDisplayMode::Full
                                                } else {
                                                    WallDisplayMode::HalfHeight
                                                };
                                                let mode_lbl = if st.wall_display_mode == WallDisplayMode::HalfHeight {
                                                    tr("3D: Tam Duvar", "3D: Full Walls")
                                                } else {
                                                    tr("3D: Yarım Duvar (½)", "3D: Half Walls (½)")
                                                };
                                                if ui.button(mode_lbl).clicked() {
                                                    st.set_wall_display_mode(next_mode);
                                                    p2.ctx_open = false;
                                                }
                                                if w_count > 1 {
                                                    ui.separator();
                                                    if ui.button(tr("Duvarı Sil", "Delete Wall")).clicked() {
                                                        st.delete_selected_items(now);
                                                        p2.ctx_open = false;
                                                    }
                                                }
                                                if ui.small_button(tr("Kapat", "Close")).clicked() {
                                                    p2.ctx_open = false;
                                                }
                                            } else {
                                                p2.ctx_open = false;
                                            }
                                        }
                                        Selection::None => {
                                            p2.ctx_open = false;
                                        }
                                    }
                                }
                            });
                    });
            });
        if any_ptr_pressed {
            if let Some(pos) = ptr_press_pos {
                if !area_resp.response.rect.contains(pos) {
                    p2.ctx_open = false;
                }
            }
        }
    }
}

/// Resizes a wall's `(x2, y2)` along its unit tangent to `new_len_mm` (clamped `600..=15000 mm`),
/// updates `design.width` / `design.depth` when needed, clamps fixtures mounted on that wall,
/// and reconciles all cabinets cleanly.
pub fn resize_wall_length(design: &mut RoomDesign, wall_id: &str, new_len_mm: f32) -> bool {
    let clamped = new_len_mm.clamp(600.0, 15000.0).round();
    let Some(w_idx) = design.walls.iter().position(|w| w.id == wall_id) else {
        return false;
    };
    let old_len = wall_length(&design.walls[w_idx]);
    if old_len < 1.0 {
        return false;
    }
    let ux = (design.walls[w_idx].x2 - design.walls[w_idx].x1) / old_len;
    let uy = (design.walls[w_idx].y2 - design.walls[w_idx].y1) / old_len;
    design.walls[w_idx].x2 = (design.walls[w_idx].x1 + ux * clamped).round();
    design.walls[w_idx].y2 = (design.walls[w_idx].y1 + uy * clamped).round();

    let max_x = design.walls.iter().fold(0.0_f32, |acc, wl| acc.max(wl.x1).max(wl.x2));
    let max_y = design.walls.iter().fold(0.0_f32, |acc, wl| acc.max(wl.y1).max(wl.y2));
    if ux.abs() >= 0.7 && max_x >= 600.0 {
        design.width = max_x;
    } else if max_x > design.width {
        design.width = max_x;
    }
    if uy.abs() >= 0.7 && max_y >= 600.0 {
        design.depth = max_y;
    } else if max_y > design.depth {
        design.depth = max_y;
    }

    for fx in &mut design.fixtures {
        if fx.wall_id == wall_id {
            fx.width_mm = fx.width_mm.min((clamped - 40.0).max(80.0));
            fx.offset_mm = fx
                .offset_mm
                .clamp(20.0, (clamped - fx.width_mm - 20.0).max(20.0))
                .round();
        }
    }

    let cab_ids: Vec<String> = design.cabinets.iter().map(|c| c.id.clone()).collect();
    for cid in cab_ids {
        reconcile_cabinet_after_edit(design, &cid);
    }
    true
}

pub fn align_selected_cabinets_row(st: &mut AppState, now: f64) {
    let ids = st.selected_cabinets.clone();
    if ids.len() < 2 {
        return;
    }
    st.push_undo();
    if let Some(p) = st.active_project_mut() {
        let mut selected: Vec<usize> = p
            .design
            .cabinets
            .iter()
            .enumerate()
            .filter(|(_, c)| ids.contains(&c.id))
            .map(|(i, _)| i)
            .collect();
        selected.sort_by(|&a, &b| p.design.cabinets[a].x.total_cmp(&p.design.cabinets[b].x));
        if let Some(&first) = selected.first() {
            let ref_z = p.design.cabinets[first].z;
            let ref_rot = p.design.cabinets[first].rotation_y;
            let (first_lep, _) = cabinet_end_panel_thicknesses(&p.design.cabinets[first]);
            let mut cursor_x = p.design.cabinets[first].x - first_lep;
            for idx in selected {
                let (lep, rep) = cabinet_end_panel_thicknesses(&p.design.cabinets[idx]);
                let c = &mut p.design.cabinets[idx];
                c.x = (cursor_x + lep).round();
                c.z = ref_z;
                c.rotation_y = ref_rot;
                cursor_x += lep + c.width + rep;
            }
            for id in &ids {
                reconcile_cabinet_after_edit(&mut p.design, id);
            }
        }
    }
    st.save_active_project();
    st.notify(tr("Seçili mobilyalar yan yana (0mm) dizildi.", "Selected modules aligned side-by-side (0mm)."), now);
}

pub fn rotate_selected_cabinets(st: &mut AppState, deg: f32, now: f64) {
    let ids = st.selected_cabinets.clone();
    if ids.is_empty() {
        return;
    }
    st.push_undo();
    if let Some(p) = st.active_project_mut() {
        for c in &mut p.design.cabinets {
            if ids.contains(&c.id) {
                c.rotation_y = (c.rotation_y + deg).rem_euclid(360.0);
            }
        }
        for id in &ids {
            reconcile_cabinet_after_edit(&mut p.design, id);
        }
    }
    st.save_active_project();
    st.notify(
        if is_en() {
            format!("Rotated {} module(s) by +{:.0}°.", ids.len(), deg)
        } else {
            format!("{} mobilya +{:.0}° döndürüldü.", ids.len(), deg)
        },
        now,
    );
}

pub fn snap_selected_cabinets_to_wall(st: &mut AppState, now: f64) {
    let ids = st.selected_cabinets.clone();
    if ids.is_empty() {
        return;
    }
    st.push_undo();
    if let Some(p) = st.active_project_mut() {
        for id in &ids {
            if let Some(idx) = p.design.cabinets.iter().position(|c| &c.id == id) {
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
    }
    st.save_active_project();
    st.notify(
        if is_en() {
            format!("Snapped {} module(s) to nearest wall/corner.", ids.len())
        } else {
            format!("{} mobilya en yakın duvara/köşeye yaslandı.", ids.len())
        },
        now,
    );
}

/// Projects a cabinet onto an elevation wall's canonical viewer-facing axis
/// (`info.cab_origin_x/y`, `info.cab_tx/ty`), returning `Some((t0, t1))` in mm
/// if the cabinet belongs to this wall (including the B-arm of an L-corner cabinet).
fn project_cabinet_to_elevation_wall(
    cab: &CabinetModule,
    wall: &RoomWall,
    info: &WallGeomInfo,
) -> Option<(f32, f32)> {
    let rdiff = ((cab.rotation_y - info.rotation_y_deg + 180.0_f32).rem_euclid(360.0_f32) - 180.0_f32).abs();
    let is_l_corner = cab.category.is_l_corner();
    let corner_ang = if cab.corner_angle_deg.is_finite() && cab.corner_angle_deg > 1.0 {
        cab.corner_angle_deg.clamp(45.0, 175.0)
    } else {
        90.0
    };
    let expected_b_offset = 180.0_f32 - corner_ang;
    let rdiff_corner_b =
        ((cab.rotation_y - (info.rotation_y_deg - expected_b_offset) + 180.0_f32).rem_euclid(360.0_f32) - 180.0_f32)
            .abs();

    let matches_primary = rdiff <= 25.0_f32;
    let matches_corner_b = is_l_corner && rdiff_corner_b <= 25.0_f32;
    if !matches_primary && !matches_corner_b {
        return None;
    }

    let perp = ((cab.x - info.cab_origin_x) * info.nx
        + (cab.z - info.cab_origin_y) * info.ny
        - wall.thickness * 0.5_f32)
        .abs();
    let max_perp = if matches_primary { 320.0_f32 } else { 140.0_f32 };
    if perp > max_perp {
        return None;
    }

    let fp = cabinet_footprint_world(cab);
    let mut t0 = f32::MAX;
    let mut t1 = f32::MIN;
    for pt in &fp {
        let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
        t0 = t0.min(t);
        t1 = t1.max(t);
    }
    if t1 < -200.0_f32 || t0 > info.length + 200.0_f32 || (t1 - t0) < 10.0_f32 {
        return None;
    }
    Some((t0, t1))
}

/// Projects a wall fixture onto an elevation wall's canonical viewer-facing axis
/// (`info.cab_origin_x/y`, `info.cab_tx/ty`), returning `(t0, t1)` in mm from wall left start.
fn project_fixture_to_elevation_wall(
    fx: &WallFixture,
    wall: &RoomWall,
    info: &WallGeomInfo,
) -> (f32, f32) {
    let p0x = wall.x1 + info.tx * fx.offset_mm;
    let p0y = wall.y1 + info.ty * fx.offset_mm;
    let p1x = wall.x1 + info.tx * (fx.offset_mm + fx.width_mm);
    let p1y = wall.y1 + info.ty * (fx.offset_mm + fx.width_mm);
    let raw_t0 = (p0x - info.cab_origin_x) * info.cab_tx + (p0y - info.cab_origin_y) * info.cab_ty;
    let raw_t1 = (p1x - info.cab_origin_x) * info.cab_tx + (p1y - info.cab_origin_y) * info.cab_ty;
    let t0 = raw_t0.min(raw_t1).clamp(0.0_f32, info.length);
    let t1 = raw_t0.max(raw_t1).clamp(0.0_f32, info.length);
    (t0, t1)
}

fn draw_dashed_line(
    painter: &egui::Painter,
    a: Pos2,
    b: Pos2,
    dash: f32,
    gap: f32,
    stroke: Stroke,
) {
    let delta = b - a;
    let len = delta.length();
    if len < 0.5_f32 {
        return;
    }
    let dir = delta / len;
    let step = (dash + gap).max(1.0_f32);
    let mut dist = 0.0_f32;
    while dist < len {
        let end = (dist + dash).min(len);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += step;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cad_dim_h(
    painter: &egui::Painter,
    x0: f32,
    x1: f32,
    dim_y: f32,
    ext_from_y: f32,
    label: &str,
    col: Color32,
    pill_bg: Color32,
    font_size: f32,
    label_below: bool,
) {
    let left = x0.min(x1);
    let right = x0.max(x1);
    if right - left < 2.0_f32 {
        return;
    }
    let ext_col = col.gamma_multiply(0.45_f32);
    let dir_y = if dim_y >= ext_from_y { 1.0_f32 } else { -1.0_f32 };
    let ext_end_y = dim_y + dir_y * 4.5_f32;
    painter.line_segment(
        [Pos2::new(left, ext_from_y), Pos2::new(left, ext_end_y)],
        Stroke::new(0.8_f32, ext_col),
    );
    painter.line_segment(
        [Pos2::new(right, ext_from_y), Pos2::new(right, ext_end_y)],
        Stroke::new(0.8_f32, ext_col),
    );
    painter.line_segment(
        [Pos2::new(left, dim_y), Pos2::new(right, dim_y)],
        Stroke::new(1.0_f32, col),
    );
    let tk = 3.2_f32;
    for tx in [left, right] {
        painter.line_segment(
            [Pos2::new(tx - tk, dim_y + tk), Pos2::new(tx + tk, dim_y - tk)],
            Stroke::new(1.4_f32, col),
        );
    }
    let mid_x = (left + right) * 0.5_f32;
    let text_y = if label_below {
        dim_y + 8.5_f32
    } else {
        dim_y - 7.5_f32
    };
    let approx_w = (label.len() as f32 * font_size * 0.58_f32 + 6.0_f32).max(18.0_f32);
    let pill = Rect::from_center_size(
        Pos2::new(mid_x, text_y),
        Vec2::new(approx_w, font_size + 3.0_f32),
    );
    painter.rect_filled(pill, 2.0_f32, pill_bg);
    painter.text(
        Pos2::new(mid_x, text_y),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(font_size),
        col,
    );
}

fn draw_sliding_arrow(painter: &egui::Painter, center: Pos2, half_len: f32, dir: f32, stroke: Stroke) {
    let a = Pos2::new(center.x - half_len * dir, center.y);
    let b = Pos2::new(center.x + half_len * dir, center.y);
    painter.line_segment([a, b], stroke);
    let ah = 4.0_f32;
    painter.line_segment(
        [b, Pos2::new(b.x - ah * dir, b.y - ah * 0.65_f32)],
        stroke,
    );
    painter.line_segment(
        [b, Pos2::new(b.x - ah * dir, b.y + ah * 0.65_f32)],
        stroke,
    );
}

struct ElevFixtureItem {
    id: String,
    kind: WallFixtureKind,
    t0: f32,
    elevation_mm: f32,
    width_mm: f32,
    height_mm: f32,
    rect: Rect,
    is_utility: bool,
}

struct ElevCabinetItem {
    id: String,
    category: CabinetCategory,
    y: f32,
    display_width: f32,
    height: f32,
    plinth_height: f32,
    board_thickness: f32,
    door_count: i32,
    drawer_count: i32,
    shelf_count: i32,
    shelf_mode: ShelfMaterialMode,
    section_count: i32,
    has_hanging_rod: bool,
    inner_drawer_count: i32,
    door_style: DoorStyle,
    door_swing: DoorSwing,
    door_profile: DoorProfile,
    per_door_swings: Vec<DoorSwing>,
    left_end_panel: EndPanelMode,
    right_end_panel: EndPanelMode,
    base_support: BaseSupportMode,
    leg_style: LegStyle,
    crown_mode: TrimJoinMode,
    crown_height_mm: f32,
    light_rail_mode: TrimJoinMode,
    appliance: ApplianceType,
    hood_config: HoodConfig,
    fridge_niche_height_mm: f32,
    fridge_top_door_swing: DoorSwing,
    has_microwave_niche: bool,
    oven_base_height_mm: f32,
    dishwasher_fully_integrated: bool,
    blind_corner_side_right: bool,
    has_notch: bool,
    t0: f32,
    t1: f32,
    is_upper: bool,
    rect: Rect,
    front_rect: Rect,
}

#[allow(clippy::too_many_arguments)]
fn draw_elevation_door_leaves(
    painter: &egui::Painter,
    door_rect: Rect,
    door_count: i32,
    door_style: DoorStyle,
    door_swing: DoorSwing,
    door_profile: DoorProfile,
    per_door_swings: &[DoorSwing],
    pal: &Cad2DPalette,
) {
    if door_rect.width() < 4.0_f32 || door_rect.height() < 4.0_f32 {
        return;
    }
    let seam_stroke = Stroke::new(1.1_f32, pal.elev_seam);
    let swing_stroke = Stroke::new(0.9_f32, pal.elev_swing);
    let handle_stroke = Stroke::new(1.6_f32, pal.elev_handle);
    let is_glass_door = door_profile == DoorProfile::Glass;
    let is_shaker_door = matches!(door_profile, DoorProfile::Shaker | DoorProfile::CncFramed);

    if door_style == DoorStyle::Sliding || door_swing == DoorSwing::Sliding {
        let leaves = door_count.clamp(2, 6);
        let lw = door_rect.width() / leaves as f32;
        let arrow_half = (lw * 0.24_f32).clamp(4.0_f32, 18.0_f32);
        let arrow_stroke = Stroke::new(1.3_f32, pal.elev_sliding_arrow);
        for i in 0..leaves {
            let x0 = door_rect.left() + lw * i as f32;
            let x1 = x0 + lw;
            let lrect = Rect::from_min_max(Pos2::new(x0, door_rect.top()), Pos2::new(x1, door_rect.bottom()));
            if is_glass_door {
                painter.rect_filled(lrect.shrink(2.0), 1.0, pal.elev_glass_tint);
                painter.rect_stroke(lrect.shrink(3.5), 1.0, Stroke::new(0.9_f32, pal.elev_glass_line), StrokeKind::Inside);
            }
            if i > 0 {
                painter.line_segment(
                    [Pos2::new(x0, door_rect.top()), Pos2::new(x0, door_rect.bottom())],
                    seam_stroke,
                );
            }
            let dir = if i % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
            let cy = door_rect.center().y + if i % 2 == 0 { -5.0_f32 } else { 5.0_f32 };
            draw_sliding_arrow(painter, Pos2::new((x0 + x1) * 0.5_f32, cy), arrow_half, dir, arrow_stroke);
        }
        return;
    }

    let leaves = door_count.clamp(1, 6);
    let lw = door_rect.width() / leaves as f32;
    let cy = door_rect.center().y;
    for i in 0..leaves {
        let lx0 = door_rect.left() + lw * i as f32;
        let lx1 = lx0 + lw;
        let lrect = Rect::from_min_max(Pos2::new(lx0, door_rect.top()), Pos2::new(lx1, door_rect.bottom()));

        if is_glass_door {
            painter.rect_filled(lrect.shrink(2.0), 1.0, pal.elev_glass_tint);
            if lrect.width() > 10.0 && lrect.height() > 10.0 {
                painter.rect_stroke(
                    lrect.shrink(4.0),
                    1.0,
                    Stroke::new(0.9_f32, pal.elev_glass_line),
                    StrokeKind::Inside,
                );
            }
        } else if is_shaker_door && lrect.width() > 12.0 && lrect.height() > 12.0 {
            painter.rect_stroke(
                lrect.shrink(4.0),
                1.0,
                Stroke::new(0.8_f32, pal.elev_shaker_line),
                StrokeKind::Inside,
            );
        }

        if i > 0 {
            painter.line_segment(
                [Pos2::new(lx0, door_rect.top()), Pos2::new(lx0, door_rect.bottom())],
                seam_stroke,
            );
        }

        let default_multi = if leaves == 3 {
            if i == 0 { DoorSwing::Left } else { DoorSwing::Right }
        } else if i % 2 == 0 {
            DoorSwing::Left
        } else {
            DoorSwing::Right
        };
        let leaf_swing = if let Some(&cs) = per_door_swings.get(i as usize) {
            if cs == DoorSwing::Double { default_multi } else { cs }
        } else {
            match door_swing {
                DoorSwing::Lift => DoorSwing::Lift,
                DoorSwing::Left => DoorSwing::Left,
                DoorSwing::Right => DoorSwing::Right,
                DoorSwing::Double | DoorSwing::Sliding => default_multi,
            }
        };

        match leaf_swing {
            DoorSwing::Lift => {
                let apex = Pos2::new(lrect.center().x, lrect.top());
                draw_dashed_line(painter, lrect.left_bottom(), apex, 5.0_f32, 3.0_f32, swing_stroke);
                draw_dashed_line(painter, lrect.right_bottom(), apex, 5.0_f32, 3.0_f32, swing_stroke);
                let hw = (lrect.width() * 0.16_f32).clamp(3.0_f32, 14.0_f32);
                let hy = (lrect.bottom() - 5.0_f32).max(lrect.center().y);
                painter.line_segment(
                    [Pos2::new(lrect.center().x - hw, hy), Pos2::new(lrect.center().x + hw, hy)],
                    handle_stroke,
                );
            }
            DoorSwing::Right => {
                let tip = Pos2::new(lx0, cy);
                painter.line_segment([Pos2::new(lx1, lrect.top()), tip], swing_stroke);
                painter.line_segment([Pos2::new(lx1, lrect.bottom()), tip], swing_stroke);
                let hh = (lrect.height() * 0.12_f32).clamp(3.0_f32, 12.0_f32);
                let hx = (lx0 + 4.0_f32).min(lrect.center().x);
                painter.line_segment(
                    [Pos2::new(hx, cy - hh), Pos2::new(hx, cy + hh)],
                    handle_stroke,
                );
            }
            _ => {
                let tip = Pos2::new(lx1, cy);
                painter.line_segment([Pos2::new(lx0, lrect.top()), tip], swing_stroke);
                painter.line_segment([Pos2::new(lx0, lrect.bottom()), tip], swing_stroke);
                let hh = (lrect.height() * 0.12_f32).clamp(3.0_f32, 12.0_f32);
                let hx = (lx1 - 4.0_f32).max(lrect.center().x);
                painter.line_segment(
                    [Pos2::new(hx, cy - hh), Pos2::new(hx, cy + hh)],
                    handle_stroke,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_elevation_shelves(
    painter: &egui::Painter,
    area: Rect,
    shelf_count: i32,
    shelf_mode: ShelfMaterialMode,
    section_count: i32,
    has_hanging_rod: bool,
    inner_drawer_count: i32,
    fully_visible: bool,
    pal: &Cad2DPalette,
) {
    if area.width() < 4.0_f32 || area.height() < 4.0_f32 {
        return;
    }
    let sections = section_count.clamp(1, 6);
    let sw = area.width() / sections as f32;
    if sections > 1 {
        let div_col = if fully_visible { pal.elev_shelf } else { pal.elev_shelf_hidden };
        for s in 1..sections {
            let x = area.left() + sw * s as f32;
            if fully_visible {
                painter.line_segment([Pos2::new(x, area.top()), Pos2::new(x, area.bottom())], Stroke::new(1.2_f32, div_col));
            } else {
                draw_dashed_line(painter, Pos2::new(x, area.top()), Pos2::new(x, area.bottom()), 3.5, 3.5, Stroke::new(0.8_f32, div_col));
            }
        }
    }

    // Reserve lower zone for interior drawers (e.g. DressingOpen / Wardrobe inner drawer stack)
    let idrw = inner_drawer_count.clamp(0, 6);
    let mut shelf_area = area;
    if idrw > 0 && area.height() >= 24.0_f32 {
        let idrw_h = (area.height() * (idrw as f32 * 0.095_f32)).clamp(12.0_f32, area.height() * 0.44_f32);
        let split_y = area.bottom() - idrw_h;
        let drw_x0 = area.left() + 2.0_f32;
        let drw_x1 = if sections > 1 { area.left() + sw - 2.0_f32 } else { area.right() - 2.0_f32 };
        let drw_col = if fully_visible { pal.elev_seam } else { pal.elev_shelf_hidden };
        let h_col = if fully_visible { pal.elev_handle } else { pal.elev_shelf_hidden };
        let hw = ((drw_x1 - drw_x0) * 0.16_f32).clamp(3.0_f32, 12.0_f32);
        let drw_cx = (drw_x0 + drw_x1) * 0.5_f32;
        for k in 0..idrw {
            let y0 = split_y + idrw_h * (k as f32 / idrw as f32);
            let y1 = split_y + idrw_h * ((k + 1) as f32 / idrw as f32);
            if fully_visible {
                painter.line_segment([Pos2::new(drw_x0, y0), Pos2::new(drw_x1, y0)], Stroke::new(1.0_f32, drw_col));
                let hy = (y0 + y1) * 0.5_f32;
                painter.line_segment([Pos2::new(drw_cx - hw, hy), Pos2::new(drw_cx + hw, hy)], Stroke::new(1.3_f32, h_col));
            } else {
                draw_dashed_line(painter, Pos2::new(drw_x0, y0), Pos2::new(drw_x1, y0), 4.0_f32, 3.0_f32, Stroke::new(0.9_f32, drw_col));
            }
        }
        if sections == 1 {
            shelf_area = Rect::from_min_max(area.left_top(), Pos2::new(area.right(), split_y));
        }
    }

    // Hanging rod graphic in first section (solid metallic bar when open/X-ray, dashed behind closed doors)
    if has_hanging_rod && area.height() >= 22.0_f32 {
        let rod_y = area.top() + (area.height() * 0.16_f32).clamp(7.0_f32, 24.0_f32);
        let rx0 = area.left() + 3.0_f32;
        let rx1 = (area.left() + sw - 3.0_f32).max(rx0 + 2.0_f32);
        if fully_visible {
            let rod_stroke = Stroke::new(2.0_f32, pal.elev_rod);
            painter.line_segment([Pos2::new(rx0, rod_y), Pos2::new(rx1, rod_y)], rod_stroke);
            painter.line_segment([Pos2::new(rx0, rod_y - 3.0_f32), Pos2::new(rx0, rod_y + 3.0_f32)], Stroke::new(1.4_f32, pal.elev_rod));
            painter.line_segment([Pos2::new(rx1, rod_y - 3.0_f32), Pos2::new(rx1, rod_y + 3.0_f32)], Stroke::new(1.4_f32, pal.elev_rod));
        } else {
            draw_dashed_line(
                painter,
                Pos2::new(rx0, rod_y),
                Pos2::new(rx1, rod_y),
                4.5_f32,
                3.0_f32,
                Stroke::new(1.2_f32, pal.elev_shelf_hidden),
            );
        }
    }

    if shelf_count <= 0 {
        return;
    }
    let is_clear_glass = shelf_mode == ShelfMaterialMode::ClearGlass;
    let is_smoked_glass = shelf_mode == ShelfMaterialMode::SmokedGlass;
    let is_glass = is_clear_glass || is_smoked_glass;

    let n = shelf_count + 1;
    let shelf_x0 = if has_hanging_rod && sections > 1 {
        area.left() + sw + 2.0_f32
    } else {
        shelf_area.left() + 2.0_f32
    };
    let shelf_x1 = shelf_area.right() - 2.0_f32;
    if shelf_x1 <= shelf_x0 + 2.0_f32 {
        return;
    }
    for k in 1..n {
        let yy = shelf_area.top() + shelf_area.height() * (k as f32 / n as f32);
        let p0 = Pos2::new(shelf_x0, yy);
        let p1 = Pos2::new(shelf_x1, yy);
        if fully_visible {
            if is_glass {
                let main_col = if is_smoked_glass {
                    if pal.dark { Color32::from_rgb(125, 175, 210) } else { Color32::from_rgb(71, 118, 158) }
                } else if pal.dark {
                    Color32::from_rgb(56, 216, 255)
                } else {
                    Color32::from_rgb(2, 132, 199)
                };
                let glow_col = if is_smoked_glass {
                    Color32::from_rgba_unmultiplied(148, 184, 216, 110)
                } else {
                    Color32::from_rgba_unmultiplied(125, 211, 252, 145)
                };
                painter.line_segment([p0, p1], Stroke::new(2.0_f32, main_col));
                painter.line_segment(
                    [Pos2::new(p0.x, yy - 1.2_f32), Pos2::new(p1.x, yy - 1.2_f32)],
                    Stroke::new(0.8_f32, glow_col),
                );
            } else {
                painter.line_segment([p0, p1], Stroke::new(1.3_f32, pal.elev_shelf));
            }
        } else {
            let dash_col = if is_clear_glass {
                Color32::from_rgba_unmultiplied(2, 132, 199, 150)
            } else if is_smoked_glass {
                Color32::from_rgba_unmultiplied(71, 118, 158, 140)
            } else {
                pal.elev_shelf_hidden
            };
            draw_dashed_line(painter, p0, p1, 4.0_f32, 3.0_f32, Stroke::new(1.0_f32, dash_col));
        }
    }
}

fn draw_elevation_cabinet_front(
    painter: &egui::Painter,
    cab: &ElevCabinetItem,
    door_open_pct: f32,
    xray_doors: bool,
    pal: &Cad2DPalette,
) {
    let fr = cab.front_rect;
    if fr.width() < 3.0_f32 || fr.height() < 3.0_f32 {
        return;
    }
    let seam_stroke = Stroke::new(1.0_f32, pal.elev_seam);
    let handle_stroke = Stroke::new(1.5_f32, pal.elev_handle);

    if cab.category == CabinetCategory::FillerStrip {
        let h_stroke = Stroke::new(0.8_f32, pal.elev_swing);
        painter.line_segment([fr.left_top(), fr.right_bottom()], h_stroke);
        painter.line_segment([fr.right_top(), fr.left_bottom()], h_stroke);
        return;
    }

    // Standard Cabinetry 2D Elevation: Fridge (over-fridge cabinet divider & dashed lift-up triangle)
    if cab.category == CabinetCategory::Fridge {
        let full = cab.rect;
        let cab_h = cab.height.max(100.0_f32);
        let niche_h = cab.fridge_niche_height_mm.clamp(1500.0_f32, (cab_h - 220.0_f32).max(1500.0_f32));
        let top_frac = ((cab_h - niche_h) / cab_h).clamp(0.08_f32, 0.45_f32);
        let div_y = full.top() + full.height() * top_frac;
        let top_cab_r = Rect::from_min_max(full.left_top(), Pos2::new(full.right(), div_y));
        let fridge_r = Rect::from_min_max(Pos2::new(full.left(), div_y), full.right_bottom());

        // Lower open fridge niche + brushed inox fridge body & freezer seam
        let fridge_inset = (fridge_r.width() * 0.06_f32).clamp(2.0_f32, 6.0_f32);
        let app_r = Rect::from_min_max(
            Pos2::new(fridge_r.left() + fridge_inset, fridge_r.top() + 3.0_f32),
            Pos2::new(fridge_r.right() - fridge_inset, fridge_r.bottom() - 1.0_f32),
        );
        let inox_fill = if pal.dark {
            Color32::from_rgba_unmultiplied(148, 163, 184, 95)
        } else {
            Color32::from_rgb(214, 222, 232)
        };
        if app_r.width() > 4.0_f32 && app_r.height() > 10.0_f32 {
            painter.rect_filled(app_r, 1.0_f32, inox_fill);
            painter.rect_stroke(app_r, 1.0_f32, Stroke::new(1.0_f32, pal.elev_seam), StrokeKind::Inside);
            let seam_y = app_r.bottom() - app_r.height() * 0.36_f32;
            painter.line_segment(
                [Pos2::new(app_r.left(), seam_y), Pos2::new(app_r.right(), seam_y)],
                seam_stroke,
            );
            let hx = app_r.left() + (app_r.width() * 0.12_f32).clamp(3.0_f32, 8.0_f32);
            painter.line_segment(
                [Pos2::new(hx, seam_y - 12.0_f32), Pos2::new(hx, seam_y - 3.0_f32)],
                handle_stroke,
            );
            painter.line_segment(
                [Pos2::new(hx, seam_y + 3.0_f32), Pos2::new(hx, seam_y + 11.0_f32)],
                handle_stroke,
            );
        }

        // Horizontal divider separating fridge niche and over-fridge top cabinet
        painter.line_segment(
            [Pos2::new(full.left(), div_y), Pos2::new(full.right(), div_y)],
            Stroke::new(1.4_f32, pal.elev_seam),
        );

        // Over-fridge top cabinet door (dashed lift-up triangle or double doors)
        if cab.fridge_top_door_swing == DoorSwing::Lift {
            let swing_stroke = Stroke::new(0.95_f32, pal.elev_swing);
            let apex = Pos2::new(top_cab_r.center().x, top_cab_r.top() + 1.0_f32);
            draw_dashed_line(
                painter,
                Pos2::new(top_cab_r.left() + 1.5_f32, top_cab_r.bottom() - 1.5_f32),
                apex,
                4.0_f32,
                3.0_f32,
                swing_stroke,
            );
            draw_dashed_line(
                painter,
                Pos2::new(top_cab_r.right() - 1.5_f32, top_cab_r.bottom() - 1.5_f32),
                apex,
                4.0_f32,
                3.0_f32,
                swing_stroke,
            );
            let hw = (top_cab_r.width() * 0.16_f32).clamp(4.0_f32, 14.0_f32);
            let hy = top_cab_r.bottom() - 5.0_f32;
            painter.line_segment(
                [Pos2::new(top_cab_r.center().x - hw, hy), Pos2::new(top_cab_r.center().x + hw, hy)],
                handle_stroke,
            );
        } else {
            draw_elevation_door_leaves(
                painter,
                top_cab_r,
                2,
                cab.door_style,
                DoorSwing::Double,
                cab.door_profile,
                &[],
                pal,
            );
        }
        return;
    }

    // Standard Cabinetry 2D Elevation: OvenTall (4-zone tower with dark Oven 595mm + optional Microwave 380mm)
    if cab.category == CabinetCategory::OvenTall {
        let cab_h = cab.height.max(200.0_f32);
        let box_h = (cab_h - cab.plinth_height).max(100.0_f32);
        let y_to_px = |y_from_floor: f32| -> f32 {
            let rel = ((y_from_floor - cab.plinth_height) / box_h).clamp(0.0_f32, 1.0_f32);
            fr.bottom() - rel * fr.height()
        };
        let t = cab.board_thickness.max(18.0_f32);
        let base_top_y = cab.oven_base_height_mm.clamp(450.0_f32, (cab_h - 900.0_f32).max(450.0_f32));
        let oven_y0 = base_top_y + t;
        let oven_y1 = (oven_y0 + 595.0_f32).min(cab_h - t);
        let mw_y0 = oven_y1 + t;
        let mw_y1 = if cab.has_microwave_niche {
            (mw_y0 + 380.0_f32).min(cab_h - t)
        } else {
            oven_y1
        };
        let upper_y0 = if cab.has_microwave_niche { mw_y1 + t } else { oven_y1 + t };

        // Zone 1: Base drawers or doors
        let base_r = Rect::from_min_max(
            Pos2::new(fr.left(), y_to_px(base_top_y)),
            fr.right_bottom(),
        );
        if base_r.height() > 6.0_f32 {
            painter.line_segment([base_r.left_top(), base_r.right_top()], seam_stroke);
            if cab.drawer_count > 0 {
                let n = cab.drawer_count.clamp(1, 4);
                let hw = (base_r.width() * 0.16_f32).clamp(3.0_f32, 14.0_f32);
                for k in 0..n {
                    let y0 = base_r.top() + base_r.height() * (k as f32 / n as f32);
                    let y1 = base_r.top() + base_r.height() * ((k + 1) as f32 / n as f32);
                    if k > 0 {
                        painter.line_segment([Pos2::new(base_r.left(), y0), Pos2::new(base_r.right(), y0)], seam_stroke);
                    }
                    let hy = (y0 + y1) * 0.5_f32;
                    painter.line_segment(
                        [Pos2::new(base_r.center().x - hw, hy), Pos2::new(base_r.center().x + hw, hy)],
                        handle_stroke,
                    );
                }
            } else {
                draw_elevation_door_leaves(
                    painter,
                    base_r,
                    cab.door_count.clamp(1, 2),
                    cab.door_style,
                    cab.door_swing,
                    cab.door_profile,
                    &[],
                    pal,
                );
            }
        }

        // Zone 2: Dark framed Oven (595mm) cutout
        let oven_r = Rect::from_min_max(
            Pos2::new(fr.left() + 2.5_f32, y_to_px(oven_y1)),
            Pos2::new(fr.right() - 2.5_f32, y_to_px(oven_y0)),
        );
        if oven_r.width() > 6.0_f32 && oven_r.height() > 8.0_f32 {
            painter.rect_filled(oven_r, 1.5_f32, Color32::from_rgb(24, 30, 42));
            painter.rect_stroke(oven_r, 1.5_f32, Stroke::new(1.3_f32, Color32::from_rgb(148, 163, 184)), StrokeKind::Inside);
            let glass_r = oven_r.shrink2(Vec2::new(oven_r.width() * 0.12_f32, oven_r.height() * 0.18_f32));
            if glass_r.width() > 4.0_f32 && glass_r.height() > 4.0_f32 {
                painter.rect_filled(glass_r, 1.0_f32, Color32::from_rgb(10, 14, 22));
                painter.rect_stroke(glass_r, 1.0_f32, Stroke::new(0.8_f32, Color32::from_rgb(100, 116, 139)), StrokeKind::Inside);
            }
            let bar_y = oven_r.top() + oven_r.height() * 0.18_f32;
            painter.line_segment(
                [Pos2::new(oven_r.left() + 5.0_f32, bar_y), Pos2::new(oven_r.right() - 5.0_f32, bar_y)],
                Stroke::new(1.5_f32, Color32::from_rgb(214, 222, 232)),
            );
            if oven_r.width() >= 38.0_f32 && oven_r.height() >= 22.0_f32 {
                painter.text(
                    oven_r.center(),
                    Align2::CENTER_CENTER,
                    tr("Fırın", "Oven"),
                    FontId::proportional(8.5_f32),
                    Color32::from_rgb(226, 232, 240),
                );
            }
        }

        // Zone 3: Optional Dark framed Microwave (380mm) cutout
        if cab.has_microwave_niche {
            let mw_r = Rect::from_min_max(
                Pos2::new(fr.left() + 2.5_f32, y_to_px(mw_y1)),
                Pos2::new(fr.right() - 2.5_f32, y_to_px(mw_y0)),
            );
            if mw_r.width() > 6.0_f32 && mw_r.height() > 6.0_f32 {
                painter.rect_filled(mw_r, 1.5_f32, Color32::from_rgb(28, 34, 46));
                painter.rect_stroke(mw_r, 1.5_f32, Stroke::new(1.2_f32, Color32::from_rgb(168, 178, 192)), StrokeKind::Inside);
                let gw = mw_r.width() * 0.66_f32;
                let glass_r = Rect::from_min_max(
                    Pos2::new(mw_r.left() + 3.0_f32, mw_r.top() + 3.0_f32),
                    Pos2::new((mw_r.left() + 3.0_f32 + gw).min(mw_r.right() - 4.0_f32), mw_r.bottom() - 3.0_f32),
                );
                if glass_r.width() > 3.0_f32 && glass_r.height() > 3.0_f32 {
                    painter.rect_filled(glass_r, 0.5_f32, Color32::from_rgb(10, 14, 22));
                }
                if mw_r.width() >= 42.0_f32 && mw_r.height() >= 18.0_f32 {
                    painter.text(
                        glass_r.center(),
                        Align2::CENTER_CENTER,
                        "MW",
                        FontId::proportional(8.0_f32),
                        Color32::from_rgb(125, 211, 252),
                    );
                }
            }
        }

        // Zone 4: Upper storage cabinet above niches
        let upper_r = Rect::from_min_max(
            fr.left_top(),
            Pos2::new(fr.right(), y_to_px(upper_y0)),
        );
        if upper_r.height() > 8.0_f32 {
            painter.line_segment([upper_r.left_bottom(), upper_r.right_bottom()], seam_stroke);
            draw_elevation_door_leaves(
                painter,
                upper_r,
                cab.door_count.clamp(1, 2),
                cab.door_style,
                cab.door_swing,
                cab.door_profile,
                &[],
                pal,
            );
        }
        return;
    }

    // Standard Cabinetry 2D Elevation: BlindCornerBase (diagonal hatch on blind side + 50mm post + active door)
    if cab.category == CabinetCategory::BlindCornerBase {
        let blind_w = fr.width() * 0.52_f32;
        let post_w = (fr.width() * 0.05_f32).clamp(2.5_f32, 6.0_f32);
        let (blind_r, post_r, active_r, active_swing) = if cab.blind_corner_side_right {
            let act = Rect::from_min_max(fr.left_top(), Pos2::new(fr.right() - blind_w - post_w, fr.bottom()));
            let pst = Rect::from_min_max(Pos2::new(act.right(), fr.top()), Pos2::new(act.right() + post_w, fr.bottom()));
            let bld = Rect::from_min_max(Pos2::new(pst.right(), fr.top()), fr.right_bottom());
            (bld, pst, act, DoorSwing::Left)
        } else {
            let bld = Rect::from_min_max(fr.left_top(), Pos2::new(fr.left() + blind_w, fr.bottom()));
            let pst = Rect::from_min_max(Pos2::new(bld.right(), fr.top()), Pos2::new(bld.right() + post_w, fr.bottom()));
            let act = Rect::from_min_max(Pos2::new(pst.right(), fr.top()), fr.right_bottom());
            (bld, pst, act, DoorSwing::Right)
        };

        // Diagonal hatch lines on blind panel side
        let hatch_col = if pal.dark {
            Color32::from_rgba_unmultiplied(148, 163, 184, 120)
        } else {
            Color32::from_rgba_unmultiplied(71, 85, 105, 130)
        };
        let hatch_stroke = Stroke::new(0.85_f32, hatch_col);
        let step = 8.0_f32;
        let mut d = step * 0.5_f32;
        let max_d = blind_r.width() + blind_r.height();
        while d < max_d {
            let x1 = blind_r.left() + (d - blind_r.height()).max(0.0_f32);
            let y1 = blind_r.top() + d.min(blind_r.height());
            let x2 = blind_r.left() + d.min(blind_r.width());
            let y2 = blind_r.top() + (d - blind_r.width()).max(0.0_f32);
            painter.line_segment([Pos2::new(x1, y1), Pos2::new(x2, y2)], hatch_stroke);
            d += step;
        }
        painter.rect_stroke(blind_r, 0.0_f32, seam_stroke, StrokeKind::Inside);
        painter.rect_filled(post_r, 0.0_f32, pal.elev_plinth_fill);
        painter.rect_stroke(post_r, 0.0_f32, seam_stroke, StrokeKind::Inside);
        draw_elevation_door_leaves(
            painter,
            active_r,
            1,
            cab.door_style,
            active_swing,
            cab.door_profile,
            &[],
            pal,
        );
        return;
    }

    // Standard Cabinetry 2D Elevation: Semi-integrated Dishwasher top inox control strip
    if cab.category == CabinetCategory::Dishwasher && !cab.dishwasher_fully_integrated {
        let strip_h = (fr.height() * 0.16_f32).clamp(6.0_f32, 16.0_f32);
        let strip_r = Rect::from_min_max(fr.left_top(), Pos2::new(fr.right(), fr.top() + strip_h));
        let door_r = Rect::from_min_max(Pos2::new(fr.left(), strip_r.bottom()), fr.right_bottom());
        painter.rect_filled(strip_r, 0.0_f32, Color32::from_rgb(186, 194, 206));
        painter.rect_stroke(strip_r, 0.0_f32, seam_stroke, StrokeKind::Inside);
        let hw = (strip_r.width() * 0.18_f32).clamp(4.0_f32, 14.0_f32);
        painter.line_segment(
            [
                Pos2::new(strip_r.center().x - hw, strip_r.center().y),
                Pos2::new(strip_r.center().x + hw, strip_r.center().y),
            ],
            handle_stroke,
        );
        draw_elevation_door_leaves(
            painter,
            door_r,
            1,
            cab.door_style,
            DoorSwing::Lift,
            cab.door_profile,
            &[],
            pal,
        );
        return;
    }

    let shelves_visible = cab.door_count <= 0
        || cab.door_profile == DoorProfile::Glass
        || door_open_pct > 5.0_f32
        || xray_doors;

    if cab.door_count <= 0 && cab.drawer_count <= 0 {
        draw_elevation_shelves(
            painter,
            fr,
            cab.shelf_count,
            cab.shelf_mode,
            cab.section_count,
            cab.has_hanging_rod,
            cab.inner_drawer_count,
            true,
            pal,
        );
        return;
    }

    if cab.drawer_count > 0 && cab.door_count <= 0 {
        let n = cab.drawer_count;
        let hw = (fr.width() * 0.16_f32).clamp(3.0_f32, 16.0_f32);
        for k in 0..n {
            let y0 = fr.top() + fr.height() * (k as f32 / n as f32);
            let y1 = fr.top() + fr.height() * ((k + 1) as f32 / n as f32);
            if k > 0 {
                painter.line_segment([Pos2::new(fr.left(), y0), Pos2::new(fr.right(), y0)], seam_stroke);
            }
            let hy = (y0 + y1) * 0.5_f32;
            painter.line_segment(
                [Pos2::new(fr.center().x - hw, hy), Pos2::new(fr.center().x + hw, hy)],
                handle_stroke,
            );
        }
    } else if cab.drawer_count > 0 && cab.door_count > 0 {
        let drw_h = (fr.height() * 0.28_f32).clamp(14.0_f32, fr.height() * 0.45_f32);
        let split_y = fr.bottom() - drw_h;
        let door_rect = Rect::from_min_max(fr.left_top(), Pos2::new(fr.right(), split_y));
        let drw_rect = Rect::from_min_max(Pos2::new(fr.left(), split_y), fr.right_bottom());
        draw_elevation_shelves(
            painter,
            door_rect,
            cab.shelf_count,
            cab.shelf_mode,
            cab.section_count,
            cab.has_hanging_rod,
            0,
            shelves_visible,
            pal,
        );
        painter.line_segment(
            [Pos2::new(fr.left(), split_y), Pos2::new(fr.right(), split_y)],
            seam_stroke,
        );
        draw_elevation_door_leaves(
            painter,
            door_rect,
            cab.door_count,
            cab.door_style,
            cab.door_swing,
            cab.door_profile,
            &cab.per_door_swings,
            pal,
        );
        let hw = (drw_rect.width() * 0.16_f32).clamp(3.0_f32, 14.0_f32);
        for k in 0..cab.drawer_count {
            let y0 = drw_rect.top() + drw_rect.height() * (k as f32 / cab.drawer_count as f32);
            let y1 = drw_rect.top() + drw_rect.height() * ((k + 1) as f32 / cab.drawer_count as f32);
            if k > 0 {
                painter.line_segment(
                    [Pos2::new(drw_rect.left(), y0), Pos2::new(drw_rect.right(), y0)],
                    seam_stroke,
                );
            }
            let hy = (y0 + y1) * 0.5_f32;
            painter.line_segment(
                [Pos2::new(drw_rect.center().x - hw, hy), Pos2::new(drw_rect.center().x + hw, hy)],
                handle_stroke,
            );
        }
    } else {
        draw_elevation_shelves(
            painter,
            fr,
            cab.shelf_count,
            cab.shelf_mode,
            cab.section_count,
            cab.has_hanging_rod,
            cab.inner_drawer_count,
            shelves_visible,
            pal,
        );
        draw_elevation_door_leaves(
            painter,
            fr,
            cab.door_count,
            cab.door_style,
            cab.door_swing,
            cab.door_profile,
            &cab.per_door_swings,
            pal,
        );
    }
}

fn draw_elevation_fixture_body(
    painter: &egui::Painter,
    fx: &ElevFixtureItem,
    wrect: Rect,
    is_sel: bool,
    is_hov: bool,
    pal: &Cad2DPalette,
) {
    let frect = fx.rect;
    let col = fixture_color(fx.kind, pal.dark);
    match fx.kind {
        WallFixtureKind::GasPipeValve => {
            let px = frect.center().x;
            painter.line_segment(
                [Pos2::new(px, wrect.top()), Pos2::new(px, frect.center().y)],
                Stroke::new(3.5_f32, col),
            );
            painter.rect_filled(frect, 2.0_f32, col);
            painter.line_segment(
                [frect.center(), frect.center() + Vec2::new(14.0_f32, 0.0_f32)],
                Stroke::new(3.5_f32, Color32::from_rgb(220, 38, 38)),
            );
        }
        WallFixtureKind::WaterValve => {
            painter.rect_filled(frect, 2.0_f32, Color32::from_rgba_unmultiplied(59, 130, 246, 110));
            painter.circle_filled(
                frect.center() + Vec2::new(-7.0_f32, -3.5_f32),
                4.5_f32,
                Color32::from_rgb(37, 99, 235),
            );
            painter.circle_filled(
                frect.center() + Vec2::new(7.0_f32, -3.5_f32),
                4.5_f32,
                Color32::from_rgb(220, 38, 38),
            );
            painter.circle_filled(
                frect.center() + Vec2::new(0.0_f32, 7.0_f32),
                5.0_f32,
                Color32::from_rgb(100, 116, 139),
            );
        }
        WallFixtureKind::CombiBoiler => {
            let px = frect.center().x;
            let flue_col = if pal.dark { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(100, 116, 139) };
            painter.line_segment(
                [Pos2::new(px, wrect.top()), Pos2::new(px, frect.top())],
                Stroke::new(7.0_f32, flue_col),
            );
            painter.line_segment(
                [
                    Pos2::new(px - 10.0_f32, frect.bottom()),
                    Pos2::new(px - 10.0_f32, frect.bottom() + 24.0_f32),
                ],
                Stroke::new(2.8_f32, Color32::from_rgb(217, 155, 0)),
            );
            painter.rect_filled(frect, 3.0_f32, Color32::from_rgb(236, 240, 245));
            painter.rect_stroke(
                frect,
                3.0_f32,
                Stroke::new(1.5_f32, Color32::from_rgb(51, 65, 85)),
                StrokeKind::Inside,
            );
        }
        WallFixtureKind::Window => {
            painter.rect_filled(frect, 2.0_f32, col.gamma_multiply(0.22_f32));
            painter.rect_stroke(frect, 2.0_f32, Stroke::new(1.8_f32, col), StrokeKind::Inside);
            let mx = frect.center().x;
            painter.line_segment(
                [Pos2::new(mx, frect.top()), Pos2::new(mx, frect.bottom())],
                Stroke::new(1.2_f32, col.gamma_multiply(0.85_f32)),
            );
        }
        _ => {
            painter.rect_filled(frect, 2.0_f32, col.gamma_multiply(0.28_f32));
            painter.rect_stroke(frect, 2.0_f32, Stroke::new(1.5_f32, col), StrokeKind::Inside);
        }
    }

    if is_sel || is_hov {
        let hl_col = if is_sel { pal.cab_primary_sel } else { pal.cab_hover };
        let hl_w = if is_sel { 2.5_f32 } else { 1.6_f32 };
        painter.rect_stroke(
            frect.expand(2.0_f32),
            2.0_f32,
            Stroke::new(hl_w, hl_col),
            StrokeKind::Outside,
        );
        if is_sel {
            let g = 3.0_f32;
            for cp in [frect.left_top(), frect.right_top(), frect.right_bottom(), frect.left_bottom()] {
                painter.rect_filled(Rect::from_center_size(cp, Vec2::splat(g * 2.0_f32)), 1.0_f32, hl_col);
            }
        }
    }
}

pub fn render_elevation_2d(ui: &mut egui::Ui, st: &mut AppState, avail: Vec2) {
    let pal = Cad2DPalette::from_dark(ui.visuals().dark_mode);
    let wall_count = st.active_project().map(|p| p.design.walls.len()).unwrap_or(0);
    if wall_count == 0 {
        ui.label(tr("Duvar bulunamadı.", "No walls found."));
        return;
    }
    if st.elev_wall_idx >= wall_count {
        st.elev_wall_idx = 0;
    }

    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Cephe Duvarı:", "Wall:"));
        let wall_tabs: Vec<String> = st
            .active_project()
            .map(|p| {
                p.design
                    .walls
                    .iter()
                    .map(|w| format!("{} ({:.0}mm)", w.id.to_uppercase(), wall_length(w)))
                    .collect()
            })
            .unwrap_or_default();
        for (i, lbl) in wall_tabs.iter().enumerate() {
            if ui.selectable_label(st.elev_wall_idx == i, lbl).clicked() {
                st.elev_wall_idx = i;
            }
        }
        ui.separator();
        let sel_cnt = st.selected_cabinet_count();
        if sel_cnt > 0 {
            ui.colored_label(
                pal.sel_badge_col,
                if is_en() {
                    format!("Selected: {} mod", sel_cnt)
                } else {
                    format!("Seçili: {} modül", sel_cnt)
                },
            );
            if ui.small_button(tr("Temizle", "Clear")).clicked() {
                st.clear_selection();
            }
        } else if st.selected_fixture_id().is_some() {
            ui.colored_label(pal.inner_span_col, tr("Seçili: Tesisat/Açıklık", "Selected: Fixture/Opening"));
            if ui.small_button(tr("Temizle", "Clear")).clicked() {
                st.clear_selection();
            }
        }
    });

    let canvas_size = Vec2::new(avail.x.max(200.0_f32), (avail.y - 36.0_f32).max(160.0_f32));
    let (rect, resp) = ui.allocate_exact_size(canvas_size, Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0_f32, pal.paper_bg);
    painter.rect_stroke(
        rect,
        3.0_f32,
        Stroke::new(1.0_f32, pal.canvas_border),
        StrokeKind::Inside,
    );

    let multi_mod = ui.input(|i| i.modifiers.ctrl || i.modifiers.shift);
    let hover_pos = resp.hover_pos();
    let click_pos = if resp.clicked_by(egui::PointerButton::Primary) {
        resp.interact_pointer_pos()
    } else {
        None
    };

    // Snapshot wall geometry, structures, fixtures, and cabinets in canonical elevation coordinates
    let show_fixtures = st.show_fixtures;
    let elev_data = st.active_project().map(|prj| {
        let d = &prj.design;
        let wall = &d.walls[st.elev_wall_idx];
        let info = wall_geom_info(wall, d.width * 0.5_f32, d.depth * 0.5_f32);
        let corners = detect_wall_corners(d);
        let total_len = wall_length(wall);
        let (inner_t_min, inner_t_max) = wall_inner_span(wall, &info, &corners);

        let pad_l = 74.0_f32;
        let pad_r = 32.0_f32;
        let pad_t = 76.0_f32;
        let pad_b = 58.0_f32;
        let scale = ((rect.width() - pad_l - pad_r).max(80.0_f32) / total_len.max(1000.0_f32))
            .min((rect.height() - pad_t - pad_b).max(80.0_f32) / wall.height.max(2000.0_f32))
            .max(0.04_f32);
        let drawn_w = total_len * scale;
        let start_x = rect.left() + pad_l + ((rect.width() - pad_l - pad_r - drawn_w) * 0.5_f32).max(0.0_f32);
        let floor_y = rect.bottom() - pad_b;
        let to_e = |t: f32, y: f32| Pos2::new(start_x + t * scale, floor_y - y * scale);

        // Columns / beams adjacent to this wall
        let mut structures: Vec<(String, Rect, String, StructureType)> = Vec::new();
        for cs in &d.structures {
            let pts = [
                (cs.x, cs.z),
                (cs.x + cs.width, cs.z),
                (cs.x + cs.width, cs.z + cs.depth),
                (cs.x, cs.z + cs.depth),
            ];
            let mut st0 = f32::MAX;
            let mut st1 = f32::MIN;
            let mut pmin = f32::MAX;
            let mut pmax = f32::MIN;
            for (px, pz) in pts {
                let t = (px - info.cab_origin_x) * info.cab_tx + (pz - info.cab_origin_y) * info.cab_ty;
                let p = (px - info.cab_origin_x) * info.nx + (pz - info.cab_origin_y) * info.ny;
                st0 = st0.min(t);
                st1 = st1.max(t);
                pmin = pmin.min(p);
                pmax = pmax.max(p);
            }
            if pmin <= wall.thickness * 0.5_f32 + 320.0_f32
                && pmax >= -wall.thickness * 0.5_f32
                && st1 > 0.0_f32
                && st0 < total_len
            {
                let c0 = st0.clamp(0.0_f32, total_len);
                let c1 = st1.clamp(0.0_f32, total_len);
                if c1 - c0 > 10.0_f32 {
                    let srect = Rect::from_min_max(to_e(c0, cs.y + cs.height), to_e(c1, cs.y));
                    structures.push((cs.id.clone(), srect, cs.name.clone(), cs.struct_type));
                }
            }
        }

        // Fixtures on this wall projected canonically
        let mut fixtures: Vec<ElevFixtureItem> = Vec::new();
        if show_fixtures {
            for fx in d.fixtures.iter().filter(|f| f.wall_id == wall.id) {
                let (ft0, ft1) = project_fixture_to_elevation_wall(fx, wall, &info);
                let frect = Rect::from_min_max(
                    to_e(ft0, fx.elevation_mm + fx.height_mm),
                    to_e(ft1, fx.elevation_mm),
                );
                fixtures.push(ElevFixtureItem {
                    id: fx.id.clone(),
                    kind: fx.kind,
                    t0: ft0,
                    elevation_mm: fx.elevation_mm,
                    width_mm: fx.width_mm,
                    height_mm: fx.height_mm,
                    rect: frect,
                    is_utility: fx.kind.is_utility(),
                });
            }
        }

        // Cabinets on this wall projected canonically via cab_origin + cab_tx/ty
        let mut cabinets: Vec<ElevCabinetItem> = Vec::new();
        for c in &d.cabinets {
            let Some((t0, t1)) = project_cabinet_to_elevation_wall(c, wall, &info) else {
                continue;
            };
            let crect = Rect::from_min_max(to_e(t0, c.y + c.height), to_e(t1, c.y));
            let eff_plinth = c.plinth_height.clamp(0.0_f32, (c.height - 40.0_f32).max(0.0_f32));
            let front_rect = Rect::from_min_max(to_e(t0, c.y + c.height), to_e(t1, c.y + eff_plinth));
            let has_notch = !compute_cabinet_notches(c, d).is_empty();
            let is_upper = c.category.is_wall_hung()
                || is_overhead_bridge_cabinet(c.category, c.y)
                || c.y >= 1000.0_f32;
            cabinets.push(ElevCabinetItem {
                id: c.id.clone(),
                category: c.category,
                y: c.y,
                display_width: (t1 - t0).round(),
                height: c.height,
                plinth_height: eff_plinth,
                board_thickness: if c.board_thickness > 4.0 { c.board_thickness } else { 18.0 },
                door_count: c.door_count,
                drawer_count: c.drawer_count,
                shelf_count: c.shelf_count,
                shelf_mode: c.shelf_mode,
                section_count: c.section_count,
                has_hanging_rod: c.has_hanging_rod,
                inner_drawer_count: c.inner_drawer_count,
                door_style: c.door_style,
                door_swing: c.door_swing,
                door_profile: c.door_profile,
                per_door_swings: c.per_door_swings.clone(),
                left_end_panel: c.left_end_panel,
                right_end_panel: c.right_end_panel,
                base_support: c.base_support,
                leg_style: c.leg_style,
                crown_mode: c.crown_mode,
                crown_height_mm: c.crown_height_mm,
                light_rail_mode: c.light_rail_mode,
                appliance: c.appliance,
                hood_config: c.hood_config.clone(),
                fridge_niche_height_mm: c.fridge_niche_height_mm,
                fridge_top_door_swing: c.fridge_top_door_swing,
                has_microwave_niche: c.has_microwave_niche,
                oven_base_height_mm: c.oven_base_height_mm,
                dishwasher_fully_integrated: c.dishwasher_fully_integrated,
                blind_corner_side_right: c.blind_corner_side_right,
                has_notch,
                t0,
                t1,
                is_upper,
                rect: crect,
                front_rect,
            });
        }

        (
            wall.height,
            total_len,
            inner_t_min,
            inner_t_max,
            scale,
            start_x,
            floor_y,
            structures,
            fixtures,
            cabinets,
        )
    });

    let Some((
        wall_height,
        total_len,
        inner_t_min,
        inner_t_max,
        scale,
        start_x,
        floor_y,
        structures,
        fixtures,
        cabinets,
    )) = elev_data
    else {
        return;
    };

    let to_e = |t: f32, y: f32| Pos2::new(start_x + t * scale, floor_y - y * scale);

    // Hit-test helper (utility fixtures -> structures -> cabinets -> architectural openings)
    let pick_elev_item = |pos: Pos2| -> Selection {
        for fx in fixtures.iter().rev() {
            if fx.is_utility && fx.rect.expand(5.0_f32).contains(pos) {
                return Selection::Fixture(fx.id.clone());
            }
        }
        for (sid, srect, _, _) in structures.iter().rev() {
            if srect.contains(pos) {
                return Selection::Structure(sid.clone());
            }
        }
        for c in cabinets.iter().rev() {
            if c.rect.contains(pos) {
                return Selection::Cabinet(c.id.clone());
            }
        }
        for fx in fixtures.iter().rev() {
            if !fx.is_utility && fx.rect.expand(3.0_f32).contains(pos) {
                return Selection::Fixture(fx.id.clone());
            }
        }
        Selection::None
    };

    // Interactive click selection (synced immediately with 3D & Right Inspector)
    if let Some(cp) = click_pos {
        match pick_elev_item(cp) {
            Selection::Cabinet(id) => {
                if multi_mod {
                    st.toggle_cabinet_selection(id);
                } else {
                    st.select_single_cabinet(id);
                }
            }
            Selection::Fixture(id) => {
                st.select_fixture(id);
            }
            Selection::Structure(id) => {
                st.select_structure(id);
            }
            Selection::Wall(id) => {
                st.select_wall(id);
            }
            Selection::None => {
                if !multi_mod {
                    st.clear_selection();
                }
            }
        }
    }

    let hovered_item = hover_pos
        .filter(|p| rect.contains(*p))
        .map(pick_elev_item)
        .unwrap_or(Selection::None);
    if hovered_item != Selection::None {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // 1. Wall backdrop & datum kot lines
    let wrect = Rect::from_min_max(to_e(0.0_f32, wall_height), to_e(total_len, 0.0_f32));
    painter.rect_filled(wrect, 0.0_f32, pal.wall_elev_bg);
    painter.rect_stroke(
        wrect,
        0.0_f32,
        Stroke::new(1.5_f32, pal.wall_elev_border),
        StrokeKind::Inside,
    );

    // Inner corner boundary guides (dashed vertical lines when corners trim wall ends)
    let corner_guide_stroke = Stroke::new(1.0_f32, pal.inner_span_col.gamma_multiply(0.65));
    if inner_t_min > 1.0_f32 {
        let cx = start_x + inner_t_min * scale;
        draw_dashed_line(
            &painter,
            Pos2::new(cx, wrect.top()),
            Pos2::new(cx, wrect.bottom()),
            5.0_f32,
            4.0_f32,
            corner_guide_stroke,
        );
    }
    if total_len - inner_t_max > 1.0_f32 {
        let cx = start_x + inner_t_max * scale;
        draw_dashed_line(
            &painter,
            Pos2::new(cx, wrect.top()),
            Pos2::new(cx, wrect.bottom()),
            5.0_f32,
            4.0_f32,
            corner_guide_stroke,
        );
    }

    // Standard Turkish datum kot lines
    for (y, lbl) in [
        (0.0_f32, "+0"),
        (100.0_f32, "+100"),
        (858.0_f32, "+858"),
        (1460.0_f32, "+1460"),
        (2180.0_f32, "+2180"),
        (wall_height, tr("Tavan", "Ceiling")),
    ] {
        if y > wall_height + 1.0_f32 {
            continue;
        }
        let py = floor_y - y * scale;
        painter.line_segment(
            [Pos2::new(start_x - 4.0_f32, py), Pos2::new(start_x + total_len * scale, py)],
            Stroke::new(1.0_f32, pal.datum_line),
        );
        painter.text(
            Pos2::new(start_x - 8.0_f32, py),
            Align2::RIGHT_CENTER,
            lbl,
            FontId::proportional(9.5_f32),
            pal.datum_text,
        );
    }

    // 2. Columns / Beams touching this wall
    for (sid, srect, sname, stype) in &structures {
        let is_sel = st.selected_structure_id() == Some(sid.as_str());
        let is_hov = matches!(&hovered_item, Selection::Structure(h) if h == sid);
        let fill = if *stype == StructureType::Column {
            pal.col_fill
        } else {
            pal.beam_fill
        };
        let stroke_col = if is_sel {
            pal.cab_primary_sel
        } else if is_hov {
            pal.cab_hover
        } else {
            pal.col_stroke
        };
        let stroke_w = if is_sel { 2.4_f32 } else if is_hov { 1.8_f32 } else { 1.2_f32 };
        painter.rect_filled(*srect, 0.0_f32, fill);
        painter.rect_stroke(
            *srect,
            0.0_f32,
            Stroke::new(stroke_w, stroke_col),
            StrokeKind::Inside,
        );
        painter.text(
            srect.center_top() + Vec2::new(0.0_f32, 10.0_f32),
            Align2::CENTER_CENTER,
            sname,
            FontId::proportional(8.5_f32),
            pal.dim_primary,
        );
    }

    // 3. Architectural fixtures (Window, Door) behind cabinets
    for fx in fixtures.iter().filter(|f| !f.is_utility) {
        let is_sel = st.selected_fixture_id() == Some(fx.id.as_str());
        let is_hov = matches!(&hovered_item, Selection::Fixture(h) if h == &fx.id);
        draw_elevation_fixture_body(&painter, fx, wrect, is_sel, is_hov, &pal);
    }

    // 4. Cabinets (with plinth/legs, stepped crown, hood details, door swing symbols, selection grips, and KERTME notch badge)
    for c in &cabinets {
        let is_sel = st.is_cabinet_selected(&c.id);
        let is_primary = st.selected_cabinet_id() == Some(c.id.as_str());
        let is_hov = matches!(&hovered_item, Selection::Cabinet(h) if h == &c.id);

        let body_fill = cabinet_2d_fill(c.category, c.y, c.height, is_sel, &pal);
        let stroke_col = if is_primary {
            pal.cab_primary_sel
        } else if is_sel {
            pal.cab_multi_sel
        } else if is_hov {
            pal.cab_hover
        } else {
            pal.cab_stroke
        };
        let stroke_w = if is_sel {
            2.5_f32
        } else if is_hov {
            1.8_f32
        } else {
            1.2_f32
        };

        let is_hood = c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood;
        let is_visible_legs = c.base_support == BaseSupportMode::VisibleLegs && c.plinth_height > 1.0_f32;
        let is_exposed_hood = is_hood
            && matches!(c.hood_config.style, HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass);
        let is_fascia_hood = is_hood && c.hood_config.style == HoodStyle::FrontWoodFascia;

        if is_exposed_hood {
            // ChimneyExposed / SlopedGlass: zero wood carcass; draw hood body + rising chimney flue
            let hood_fill = match c.hood_config.finish {
                HoodFinish::Inox => Color32::from_rgb(186, 194, 204),
                HoodFinish::MatteBlack => Color32::from_rgb(38, 42, 48),
                HoodFinish::WhiteGlass => Color32::from_rgb(240, 243, 248),
            };
            let flue_w_px = (230.0_f32 * scale).clamp(14.0_f32, c.rect.width() * 0.55_f32);
            let flue_top_y = (to_e(c.t0, c.y + c.height + 260.0_f32).y).max(wrect.top());
            if c.hood_config.style == HoodStyle::SlopedGlass {
                let body_h_px = (340.0_f32 * scale).clamp(16.0_f32, c.rect.height());
                let body_r = Rect::from_min_max(
                    Pos2::new(c.rect.left(), c.rect.bottom() - body_h_px),
                    c.rect.right_bottom(),
                );
                let flue_r = Rect::from_min_max(
                    Pos2::new(c.rect.center().x - flue_w_px * 0.5, flue_top_y),
                    Pos2::new(c.rect.center().x + flue_w_px * 0.5, body_r.top() + body_h_px * 0.25),
                );
                painter.rect_filled(flue_r, 0.5_f32, Color32::from_rgb(168, 176, 188));
                painter.rect_stroke(flue_r, 0.5_f32, Stroke::new(1.1_f32, stroke_col), StrokeKind::Inside);
                // Sloped glass trapezoid silhouette
                let inset = (body_r.width() * 0.08_f32).min(10.0_f32);
                let trap = vec![
                    Pos2::new(body_r.left() + inset, body_r.top()),
                    Pos2::new(body_r.right() - inset, body_r.top()),
                    body_r.right_bottom(),
                    body_r.left_bottom(),
                ];
                painter.add(egui::Shape::convex_polygon(trap, hood_fill, Stroke::new(stroke_w, stroke_col)));
                // Glass seam line
                let mid_y = body_r.center().y;
                painter.line_segment(
                    [Pos2::new(body_r.left() + inset * 0.5, mid_y), Pos2::new(body_r.right() - inset * 0.5, mid_y)],
                    Stroke::new(0.9_f32, pal.elev_glass_line),
                );
            } else {
                // T-Type ChimneyExposed canopy + flue
                let canopy_h_px = (72.0_f32 * scale).clamp(8.0_f32, c.rect.height() * 0.45_f32);
                let canopy_r = Rect::from_min_max(
                    Pos2::new(c.rect.left(), c.rect.bottom() - canopy_h_px),
                    c.rect.right_bottom(),
                );
                let flue_r = Rect::from_min_max(
                    Pos2::new(c.rect.center().x - flue_w_px * 0.5, flue_top_y),
                    Pos2::new(c.rect.center().x + flue_w_px * 0.5, canopy_r.top()),
                );
                painter.rect_filled(flue_r, 0.5_f32, hood_fill);
                painter.rect_stroke(flue_r, 0.5_f32, Stroke::new(1.1_f32, stroke_col), StrokeKind::Inside);
                painter.rect_filled(canopy_r, 1.0_f32, hood_fill);
                painter.rect_stroke(canopy_r, 1.0_f32, Stroke::new(stroke_w, stroke_col), StrokeKind::Inside);
            }
        } else if is_fascia_hood {
            // FrontWoodFascia: optional side panels, 2 dashed connecting rails, visible hood canopy at bottom, rising duct, and front wood fascia rect
            let duct_w_px = (c.hood_config.duct_diameter_mm.clamp(100.0, 220.0) * scale).max(8.0_f32);
            let duct_top_y = (to_e(c.t0, c.y + c.height + 260.0_f32).y).max(wrect.top());
            let duct_r = Rect::from_min_max(
                Pos2::new(c.rect.center().x - duct_w_px * 0.5, duct_top_y),
                Pos2::new(c.rect.center().x + duct_w_px * 0.5, c.rect.bottom()),
            );
            let duct_col = if pal.dark { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) };
            painter.rect_filled(duct_r, 0.0_f32, duct_col.gamma_multiply(0.32));
            draw_dashed_line(&painter, duct_r.left_top(), duct_r.left_bottom(), 4.0_f32, 3.0_f32, Stroke::new(1.1_f32, duct_col));
            draw_dashed_line(&painter, duct_r.right_top(), duct_r.right_bottom(), 4.0_f32, 3.0_f32, Stroke::new(1.1_f32, duct_col));

            // Optional wood chimney cladding box
            if c.hood_config.show_chimney_box {
                let cw_px = ((c.hood_config.duct_diameter_mm + 90.0).clamp(240.0, c.display_width) * scale)
                    .min(c.rect.width());
                let fh = c.hood_config.fascia_height_mm.clamp(60.0, 650.0);
                let chim_bot_y = to_e(c.t0, c.y + (c.hood_config.fascia_bottom_offset_mm + fh).max(70.0)).y;
                let chim_r = Rect::from_min_max(
                    Pos2::new(c.rect.center().x - cw_px * 0.5, duct_top_y),
                    Pos2::new(c.rect.center().x + cw_px * 0.5, chim_bot_y),
                );
                painter.rect_filled(chim_r, 0.5_f32, body_fill);
                painter.rect_stroke(chim_r, 0.5_f32, Stroke::new(1.1_f32, stroke_col), StrokeKind::Inside);
            }

            // Optional side panels outline when include_side_panels is true
            if c.hood_config.include_side_panels {
                painter.rect_filled(c.rect, 1.0_f32, body_fill.gamma_multiply(0.45));
                painter.rect_stroke(c.rect, 1.0_f32, Stroke::new(1.0_f32, stroke_col), StrokeKind::Inside);
            } else {
                // Light dashed module boundary so user sees the opening span
                let dash_b = Stroke::new(0.9_f32, stroke_col.gamma_multiply(0.55));
                draw_dashed_line(&painter, c.rect.left_top(), c.rect.right_top(), 4.0, 3.0, dash_b);
                draw_dashed_line(&painter, c.rect.left_top(), c.rect.left_bottom(), 4.0, 3.0, dash_b);
                draw_dashed_line(&painter, c.rect.right_top(), c.rect.right_bottom(), 4.0, 3.0, dash_b);
            }

            // 2 dashed horizontal connecting rail indicators (Üst & Alt Kayıt)
            let rw = c.hood_config.rail_width_mm.clamp(60.0, 180.0);
            let top_rail_cy = (c.height - rw * 0.5).max(rw);
            let bot_rail_cy = (c.hood_config.fascia_bottom_offset_mm + rw * 0.5 + 10.0)
                .min(c.height - rw * 1.5)
                .max(rw * 0.5);
            let rail_stroke = Stroke::new(1.0_f32, pal.elev_shelf);
            for r_cy in [top_rail_cy, bot_rail_cy] {
                let ry0 = to_e(c.t0, c.y + r_cy + rw * 0.5).y;
                let ry1 = to_e(c.t0, c.y + r_cy - rw * 0.5).y;
                draw_dashed_line(&painter, Pos2::new(c.rect.left() + 1.0, ry0), Pos2::new(c.rect.right() - 1.0, ry0), 5.0, 3.0, rail_stroke);
                draw_dashed_line(&painter, Pos2::new(c.rect.left() + 1.0, ry1), Pos2::new(c.rect.right() - 1.0, ry1), 5.0, 3.0, rail_stroke);
            }

            // Visible hood canopy strip at bottom (-21mm .. +53mm)
            let hood_strip = Rect::from_min_max(
                Pos2::new(c.rect.left() + 1.0, to_e(c.t0, c.y + 53.0).y),
                Pos2::new(c.rect.right() - 1.0, to_e(c.t0, c.y - 21.0).y),
            );
            let hood_fill = match c.hood_config.finish {
                HoodFinish::Inox => Color32::from_rgb(176, 185, 198),
                HoodFinish::MatteBlack => Color32::from_rgb(38, 42, 48),
                HoodFinish::WhiteGlass => Color32::from_rgb(238, 242, 247),
            };
            painter.rect_filled(hood_strip, 0.5_f32, hood_fill);
            painter.rect_stroke(hood_strip, 0.5_f32, Stroke::new(1.0_f32, pal.cab_stroke), StrokeKind::Inside);

            // Front Wooden Fascia rectangle
            let fh = c.hood_config.fascia_height_mm.clamp(60.0, 650.0);
            let f_bot = c.hood_config.fascia_bottom_offset_mm;
            let fascia_r = Rect::from_min_max(
                Pos2::new(c.rect.left(), to_e(c.t0, c.y + f_bot + fh).y),
                Pos2::new(c.rect.right(), to_e(c.t0, c.y + f_bot).y),
            );
            painter.rect_filled(fascia_r, 1.0_f32, body_fill);
            painter.rect_stroke(fascia_r, 1.0_f32, Stroke::new(stroke_w, stroke_col), StrokeKind::Inside);
        } else {
            // Standard / BuiltInCabinet / VisibleLegs cabinet body
            let carcass_rect = if is_visible_legs { c.front_rect } else { c.rect };
            painter.rect_filled(carcass_rect, 1.0_f32, body_fill);

            if is_visible_legs {
                // Crisp 2D leg rectangles at left/right (+ center if width >= 1000mm) instead of solid plinth bar
                let leg_col = match c.leg_style {
                    LegStyle::ChromeRound => Color32::from_rgb(180, 188, 198),
                    LegStyle::MatteBlackSquare => Color32::from_rgb(34, 38, 46),
                    LegStyle::WoodTapered => Color32::from_rgb(176, 134, 88),
                    LegStyle::BrushedBrass => Color32::from_rgb(198, 162, 76),
                };
                let leg_w_px = (34.0_f32 * scale).clamp(4.0_f32, 12.0_f32);
                let inset_px = (50.0_f32 * scale).min(c.rect.width() * 0.22_f32);
                let mut leg_xs = vec![c.rect.left() + inset_px, c.rect.right() - inset_px];
                if c.display_width >= 1000.0_f32 {
                    leg_xs.push(c.rect.center().x);
                }
                let leg_top = c.front_rect.bottom();
                let leg_bot = c.rect.bottom();
                for lx in leg_xs {
                    let lr = Rect::from_min_max(
                        Pos2::new(lx - leg_w_px * 0.5_f32, leg_top),
                        Pos2::new(lx + leg_w_px * 0.5_f32, leg_bot),
                    );
                    painter.rect_filled(lr, 0.5_f32, leg_col);
                    painter.rect_stroke(lr, 0.5_f32, Stroke::new(0.9_f32, pal.cab_stroke), StrokeKind::Inside);
                    // Small floor foot pad line at bottom
                    let pad_r = Rect::from_min_max(
                        Pos2::new(lx - leg_w_px * 0.65_f32, (leg_bot - 2.5_f32).max(leg_top)),
                        Pos2::new(lx + leg_w_px * 0.65_f32, leg_bot),
                    );
                    painter.rect_filled(pad_r, 0.0_f32, pal.cab_stroke);
                }
            } else if c.plinth_height > 1.0_f32 && c.base_support != BaseSupportMode::None {
                // Recessed plinth strip at bottom of cabinet
                let plinth_rect = Rect::from_min_max(
                    Pos2::new(c.rect.left(), c.front_rect.bottom()),
                    c.rect.right_bottom(),
                );
                painter.rect_filled(plinth_rect, 0.0_f32, pal.elev_plinth_fill);
                painter.line_segment(
                    [plinth_rect.left_top(), plinth_rect.right_top()],
                    Stroke::new(1.0_f32, pal.elev_plinth_line),
                );
            }

            draw_elevation_cabinet_front(&painter, c, st.door_open_pct, st.xray_doors, &pal);

            // BuiltInCabinet Hood: visible hood canopy strip at bottom + rising chimney duct lines above
            if is_hood {
                let canopy_h_px = (26.0_f32 * scale).max(5.0_f32);
                let hood_strip = Rect::from_min_max(
                    Pos2::new(c.rect.left() + 1.5, c.rect.bottom() - canopy_h_px * 0.4),
                    Pos2::new(c.rect.right() - 1.5, c.rect.bottom() + canopy_h_px * 0.6),
                );
                let hood_fill = match c.hood_config.finish {
                    HoodFinish::Inox => Color32::from_rgb(176, 185, 198),
                    HoodFinish::MatteBlack => Color32::from_rgb(38, 42, 48),
                    HoodFinish::WhiteGlass => Color32::from_rgb(238, 242, 247),
                };
                painter.rect_filled(hood_strip, 0.5_f32, hood_fill);
                painter.rect_stroke(hood_strip, 0.5_f32, Stroke::new(1.0_f32, pal.cab_stroke), StrokeKind::Inside);

                let duct_w_px = (c.hood_config.duct_diameter_mm.clamp(100.0, 220.0) * scale).max(8.0_f32);
                let duct_top_y = (to_e(c.t0, c.y + c.height + 240.0_f32).y).max(wrect.top());
                let duct_r = Rect::from_min_max(
                    Pos2::new(c.rect.center().x - duct_w_px * 0.5, duct_top_y),
                    Pos2::new(c.rect.center().x + duct_w_px * 0.5, c.rect.top()),
                );
                let duct_col = if pal.dark { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(100, 116, 139) };
                painter.rect_filled(duct_r, 0.0_f32, duct_col.gamma_multiply(0.32));
                draw_dashed_line(&painter, duct_r.left_top(), duct_r.left_bottom(), 4.0_f32, 3.0_f32, Stroke::new(1.1_f32, duct_col));
                draw_dashed_line(&painter, duct_r.right_top(), duct_r.right_bottom(), 4.0_f32, 3.0_f32, Stroke::new(1.1_f32, duct_col));
            }
        }

        // Stepped Crown Molding Strip above cabinet when crown_mode != TrimJoinMode::None
        if c.crown_mode != TrimJoinMode::None && !is_exposed_hood {
            let crown_h_px = (c.crown_height_mm.clamp(30.0, 120.0) * scale).max(4.5_f32);
            let h1 = crown_h_px * 0.52_f32;
            let lower_r = Rect::from_min_max(
                Pos2::new(c.rect.left(), c.rect.top() - h1),
                Pos2::new(c.rect.right(), c.rect.top()),
            );
            let lip_ext = if c.crown_mode == TrimJoinMode::PerModule { 2.5_f32 } else { 0.5_f32 };
            let upper_r = Rect::from_min_max(
                Pos2::new(c.rect.left() - lip_ext, c.rect.top() - crown_h_px),
                Pos2::new(c.rect.right() + lip_ext, c.rect.top() - h1),
            );
            let crown_fill_lo = pal.elev_plinth_fill;
            let crown_fill_hi = body_fill;
            painter.rect_filled(lower_r, 0.0_f32, crown_fill_lo);
            painter.rect_stroke(lower_r, 0.0_f32, Stroke::new(0.9_f32, stroke_col), StrokeKind::Inside);
            painter.rect_filled(upper_r, 0.5_f32, crown_fill_hi);
            painter.rect_stroke(upper_r, 0.5_f32, Stroke::new(1.0_f32, stroke_col), StrokeKind::Inside);
        }

        // Light Rail Strip below cabinet when light_rail_mode != TrimJoinMode::None
        if c.light_rail_mode != TrimJoinMode::None && !is_exposed_hood {
            let lr_h_px = (30.0_f32 * scale).max(3.0_f32);
            let lr_r = Rect::from_min_max(
                Pos2::new(c.rect.left(), c.rect.bottom()),
                Pos2::new(c.rect.right(), c.rect.bottom() + lr_h_px),
            );
            painter.rect_filled(lr_r, 0.0_f32, pal.elev_plinth_fill);
            painter.rect_stroke(lr_r, 0.0_f32, Stroke::new(0.9_f32, stroke_col), StrokeKind::Inside);
        }

        // Draw Left & Right Decorative End Panels (Yan Kapamalar) on cabinet elevation
        for (is_left, ep_mode) in [(true, c.left_end_panel), (false, c.right_end_panel)] {
            if ep_mode == EndPanelMode::None {
                continue;
            }
            let ep_w_px = if ep_mode == EndPanelMode::GlassSide {
                (6.0_f32 * scale).max(3.5_f32)
            } else {
                (c.board_thickness * scale).max(4.5_f32)
            };
            let ep_top = c.rect.top();
            let ep_bot = if ep_mode == EndPanelMode::FullToFloor {
                c.rect.bottom()
            } else {
                c.front_rect.bottom()
            };
            let ep_rect = if is_left {
                Rect::from_min_max(Pos2::new(c.rect.left() - ep_w_px, ep_top), Pos2::new(c.rect.left(), ep_bot))
            } else {
                Rect::from_min_max(Pos2::new(c.rect.right(), ep_top), Pos2::new(c.rect.right() + ep_w_px, ep_bot))
            };
            let (ep_fill, ep_stroke) = end_panel_2d_colors(ep_mode);
            painter.rect_filled(ep_rect, 0.5_f32, ep_fill);
            painter.rect_stroke(ep_rect, 0.5_f32, Stroke::new(1.1_f32, ep_stroke), StrokeKind::Inside);
        }

        if !is_exposed_hood && !is_fascia_hood {
            let stroke_rect = if is_visible_legs { c.front_rect } else { c.rect };
            painter.rect_stroke(stroke_rect, 1.0_f32, Stroke::new(stroke_w, stroke_col), StrokeKind::Inside);
        }

        if is_sel {
            let g = 3.0_f32;
            for cp in [c.rect.left_top(), c.rect.right_top(), c.rect.right_bottom(), c.rect.left_bottom()] {
                painter.rect_filled(
                    Rect::from_center_size(cp, Vec2::splat(g * 2.0_f32)),
                    1.0_f32,
                    stroke_col,
                );
            }
        }

        // Cabinet label pill
        let lbl = if c.front_rect.width() >= 48.0_f32 && c.front_rect.height() >= 34.0_f32 {
            format!(
                "{}\n{:.0}",
                cabinet_2d_short_label(c.category),
                c.display_width
            )
        } else {
            format!("{:.0}", c.display_width)
        };
        let pill_sz = if lbl.contains('\n') {
            Vec2::new((c.front_rect.width() - 6.0_f32).clamp(24.0_f32, 56.0_f32), 24.0_f32)
        } else {
            Vec2::new(28.0_f32, 13.0_f32)
        };
        painter.rect_filled(
            Rect::from_center_size(c.front_rect.center(), pill_sz),
            2.0_f32,
            pal.cab_label_pill,
        );
        painter.text(
            c.front_rect.center(),
            Align2::CENTER_CENTER,
            lbl,
            FontId::proportional(9.5_f32),
            pal.cab_label,
        );

        // Column notch badge ("KERTME") when cabinet intersects a column/beam
        if c.has_notch {
            let badge_rect = if c.rect.width() >= 48.0_f32 {
                Rect::from_min_size(
                    c.rect.left_top() + Vec2::new(2.0_f32, 2.0_f32),
                    Vec2::new(44.0_f32, 13.0_f32),
                )
            } else {
                Rect::from_center_size(
                    c.rect.center_top() + Vec2::new(0.0_f32, 8.0_f32),
                    Vec2::new(42.0_f32, 13.0_f32),
                )
            };
            painter.rect_filled(badge_rect, 2.0_f32, Color32::from_rgb(220, 38, 38));
            painter.text(
                badge_rect.center(),
                Align2::CENTER_CENTER,
                tr("KERTME", "NOTCH"),
                FontId::proportional(8.5_f32),
                Color32::WHITE,
            );
        }
    }

    // 5. Utility fixtures (Gas, Water, Outlet, Combi) on top for visibility & clicking
    for fx in fixtures.iter().filter(|f| f.is_utility) {
        let is_sel = st.selected_fixture_id() == Some(fx.id.as_str());
        let is_hov = matches!(&hovered_item, Selection::Fixture(h) if h == &fx.id);
        draw_elevation_fixture_body(&painter, fx, wrect, is_sel, is_hov, &pal);
    }

    // 6. Tier-3 Fixture Offset & Kot Annotations (distance from wall start + elevation +mm)
    for fx in &fixtures {
        let is_sel = st.selected_fixture_id() == Some(fx.id.as_str());
        let col = if is_sel {
            pal.cab_primary_sel
        } else {
            fixture_color(fx.kind, pal.dark)
        };
        let frect = fx.rect;

        // Horizontal offset leader from wall start (t=0) to fixture start (t=fx.t0)
        if fx.t0 >= 25.0_f32 {
            let leader_y = if fx.elevation_mm < 40.0_f32 {
                frect.bottom() - 10.0_f32
            } else {
                frect.bottom()
            };
            let lead_stroke = Stroke::new(
                if is_sel { 1.3_f32 } else { 0.9_f32 },
                col.gamma_multiply(if is_sel { 0.95_f32 } else { 0.6_f32 }),
            );
            draw_dashed_line(
                &painter,
                Pos2::new(start_x, leader_y),
                Pos2::new(frect.left(), leader_y),
                4.0_f32,
                3.0_f32,
                lead_stroke,
            );
            let tk = 3.0_f32;
            painter.line_segment(
                [Pos2::new(frect.left(), leader_y - tk), Pos2::new(frect.left(), leader_y + tk)],
                lead_stroke,
            );
            if frect.left() - start_x >= 36.0_f32 {
                let off_txt = format!("X:{:.0}", fx.t0);
                let ox = (start_x + frect.left()) * 0.5_f32;
                let pill = Rect::from_center_size(
                    Pos2::new(ox, leader_y - 7.0_f32),
                    Vec2::new((off_txt.len() as f32 * 5.4_f32 + 6.0_f32).max(26.0_f32), 12.0_f32),
                );
                painter.rect_filled(pill, 2.0_f32, pal.dim_pill_bg);
                painter.text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    off_txt,
                    FontId::proportional(8.5_f32),
                    col,
                );
            }
        }

        // Compact fixture header annotation (short code + wall offset + kot +mm)
        let tag = format!(
            "{} X:{:.0} +{:.0}",
            fixture_short(fx.kind),
            fx.t0,
            fx.elevation_mm
        );
        let tag_pos = Pos2::new(frect.center().x, (frect.top() - 9.0_f32).max(wrect.top() + 8.0_f32));
        let tag_w = (tag.len() as f32 * 5.2_f32 + 8.0_f32).max(46.0_f32);
        let tag_pill = Rect::from_center_size(tag_pos, Vec2::new(tag_w, 13.0_f32));
        painter.rect_filled(tag_pill, 2.0_f32, pal.dim_pill_bg);
        painter.text(
            tag_pos,
            Align2::CENTER_CENTER,
            tag,
            FontId::proportional(8.8_f32),
            col,
        );

        // Inside W×H dimensions for large fixtures (Windows / Doors / Combi)
        if frect.width() >= 52.0_f32 && frect.height() >= 28.0_f32 {
            painter.text(
                frect.center(),
                Align2::CENTER_CENTER,
                format!("{:.0}×{:.0}", fx.width_mm, fx.height_mm),
                FontId::proportional(9.0_f32),
                col,
            );
        }
    }

    // 7. 3-Tier Automatic CAD Dimension Chains
    // Tier 1 (Top Outer Chain): Total wall length (`wall_length`)
    let y_dim_outer = wrect.top() - 56.0_f32;
    let total_wall_lbl = if is_en() {
        format!("Total Wall: {:.0} mm", total_len)
    } else {
        format!("Toplam Duvar: {:.0} mm", total_len)
    };
    draw_cad_dim_h(
        &painter,
        wrect.left(),
        wrect.right(),
        y_dim_outer,
        wrect.top(),
        &total_wall_lbl,
        pal.dim_primary,
        pal.dim_pill_bg,
        10.0_f32,
        false,
    );

    // Tier 1B (Top Inner Corner Span): Usable inner span (`wall_inner_span`) + corner trims
    let y_dim_inner = wrect.top() - 36.0_f32;
    let ix0 = start_x + inner_t_min * scale;
    let ix1 = start_x + inner_t_max * scale;
    let usable_span = (inner_t_max - inner_t_min).max(0.0_f32);
    let inner_net_lbl = if is_en() {
        format!("Inner Net: {:.0} mm", usable_span)
    } else {
        format!("İç Net: {:.0} mm", usable_span)
    };
    draw_cad_dim_h(
        &painter,
        ix0,
        ix1,
        y_dim_inner,
        wrect.top(),
        &inner_net_lbl,
        pal.inner_span_col,
        pal.dim_pill_bg,
        9.5_f32,
        false,
    );
    let trim_col = pal.dim_secondary;
    if inner_t_min > 1.0_f32 {
        draw_cad_dim_h(
            &painter,
            wrect.left(),
            ix0,
            y_dim_inner,
            wrect.top(),
            &format!("{:.0}", inner_t_min),
            trim_col,
            pal.dim_pill_bg,
            8.5_f32,
            false,
        );
    }
    if total_len - inner_t_max > 1.0_f32 {
        draw_cad_dim_h(
            &painter,
            ix1,
            wrect.right(),
            y_dim_inner,
            wrect.top(),
            &format!("{:.0}", total_len - inner_t_max),
            trim_col,
            pal.dim_pill_bg,
            8.5_f32,
            false,
        );
    }

    // Tier 2 (Middle Chain): Individual module widths aligned above upper modules & below base/tall modules
    let mut upper_cabs: Vec<&ElevCabinetItem> = cabinets.iter().filter(|c| c.is_upper).collect();
    upper_cabs.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    let y_dim_upper = wrect.top() - 16.0_f32;
    for c in upper_cabs {
        let cx0 = start_x + c.t0 * scale;
        let cx1 = start_x + c.t1 * scale;
        let fsz = if cx1 - cx0 < 24.0_f32 { 8.0_f32 } else { 9.0_f32 };
        draw_cad_dim_h(
            &painter,
            cx0,
            cx1,
            y_dim_upper,
            c.rect.top(),
            &format!("{:.0}", c.display_width),
            pal.upper_dim_col,
            pal.dim_pill_bg,
            fsz,
            false,
        );
    }

    let mut lower_cabs: Vec<&ElevCabinetItem> = cabinets.iter().filter(|c| !c.is_upper).collect();
    lower_cabs.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    let y_dim_lower = floor_y + 15.0_f32;
    for c in lower_cabs {
        let cx0 = start_x + c.t0 * scale;
        let cx1 = start_x + c.t1 * scale;
        let fsz = if cx1 - cx0 < 24.0_f32 { 8.0_f32 } else { 9.0_f32 };
        draw_cad_dim_h(
            &painter,
            cx0,
            cx1,
            y_dim_lower,
            floor_y,
            &format!("{:.0}", c.display_width),
            pal.lower_dim_col,
            pal.dim_pill_bg,
            fsz,
            true,
        );
    }

    // Bottom CAD elevation status hint bar
    let bar = Rect::from_min_size(
        rect.left_bottom() + Vec2::new(8.0_f32, -21.0_f32),
        Vec2::new((rect.width() - 16.0_f32).min(720.0_f32), 17.0_f32),
    );
    painter.rect_filled(bar, 3.0_f32, pal.hint_bg);
    painter.rect_stroke(bar, 3.0_f32, Stroke::new(1.0_f32, pal.hint_border), StrokeKind::Inside);
    painter.text(
        bar.left_center() + Vec2::new(6.0_f32, 0.0_f32),
        Align2::LEFT_CENTER,
        tr(
            "Tık: Modül / Tesisat Seç | Ctrl/Shift+Tık: Çoklu Modül Seçimi | 3D & Sağ Panel ile Canlı Senkron",
            "Click: Select Module / Fixture | Ctrl/Shift+Click: Multi-Select | Live Sync with 3D & Inspector",
        ),
        FontId::proportional(10.0_f32),
        pal.hint_text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_u_room_design() -> RoomDesign {
        let mut design = RoomDesign {
            width: 3600.0,
            depth: 3000.0,
            height: 2600.0,
            collision_enabled: true,
            walls: Vec::new(),
            fixtures: Vec::new(),
            structures: Vec::new(),
            cabinets: Vec::new(),
            solids: Vec::new(),
            imports: Vec::new(),
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::U, 3600.0, 3000.0, 2600.0);
        design
    }

    #[test]
    fn inline_wall_length_resize_updates_endpoint_room_bounds_and_clamps_fixtures() {
        let mut d = test_u_room_design();
        // Add a window near the far end of top wall w1 (3600mm)
        d.fixtures.push(WallFixture {
            id: "fx_win".into(),
            wall_id: "w1".into(),
            kind: WallFixtureKind::Window,
            name: "Pencere".into(),
            offset_mm: 2400.0,
            elevation_mm: 950.0,
            width_mm: 1000.0,
            height_mm: 1200.0,
            depth_mm: 180.0,
            has_vertical_riser: false,
        });

        // Grow top wall w1 from 3600 -> 4800mm
        assert!(resize_wall_length(&mut d, "w1", 4800.0));
        let w1 = d.walls.iter().find(|w| w.id == "w1").unwrap();
        assert!((wall_length(w1) - 4800.0).abs() < 0.5);
        assert!((w1.x2 - 4800.0).abs() < 0.5);
        assert!((d.width - 4800.0).abs() < 0.5);

        // Shrink top wall w1 to 2000mm -> fixture at offset 2400 must clamp inside [20..980]
        assert!(resize_wall_length(&mut d, "w1", 2000.0));
        let w1_shrunk = d.walls.iter().find(|w| w.id == "w1").unwrap();
        assert!((wall_length(w1_shrunk) - 2000.0).abs() < 0.5);
        let fx = d.fixtures.iter().find(|f| f.id == "fx_win").unwrap();
        assert!(
            fx.offset_mm + fx.width_mm <= 2000.0 - 19.0,
            "fixture should be clamped within resized wall: offset={}, w={}",
            fx.offset_mm,
            fx.width_mm
        );

        // Extreme values clamp to [600..15000]
        assert!(resize_wall_length(&mut d, "w1", 100.0));
        assert!((wall_length(d.walls.iter().find(|w| w.id == "w1").unwrap()) - 600.0).abs() < 0.5);
        assert!(resize_wall_length(&mut d, "w1", 25000.0));
        assert!((wall_length(d.walls.iter().find(|w| w.id == "w1").unwrap()) - 15000.0).abs() < 0.5);
    }

    #[test]
    fn elevation_canonical_projection_left_and_right_walls_no_mirror() {
        let d = test_u_room_design();
        let (rcx, rcz) = (d.width * 0.5, d.depth * 0.5);

        // Left wall (w3: (0,0) -> (0,3000)): cab_origin=(0,3000), cab_tx=0, cab_ty=-1, rot=90
        let left_wall = d.walls.iter().find(|w| w.id == "w3").unwrap();
        let l_info = wall_geom_info(left_wall, rcx, rcz);
        let mut cab_left = create_cabinet_from_preset(
            "c_left",
            CabinetCategory::Base,
            75.0,
            2500.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab_left.width = 600.0;
        cab_left.rotation_y = l_info.rotation_y_deg;
        let (lt0, lt1) = project_cabinet_to_elevation_wall(&cab_left, left_wall, &l_info).unwrap();
        assert!((lt0 - 500.0).abs() < 1.0, "expected lt0=500, got {lt0}");
        assert!((lt1 - 1100.0).abs() < 1.0, "expected lt1=1100, got {lt1}");

        // Right wall (w2: (3600,0) -> (3600,3000)): cab_origin=(3600,0), cab_tx=0, cab_ty=1, rot=270
        let right_wall = d.walls.iter().find(|w| w.id == "w2").unwrap();
        let r_info = wall_geom_info(right_wall, rcx, rcz);
        let mut cab_right = create_cabinet_from_preset(
            "c_right",
            CabinetCategory::Base,
            3525.0,
            500.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab_right.width = 600.0;
        cab_right.rotation_y = r_info.rotation_y_deg;
        let (rt0, rt1) = project_cabinet_to_elevation_wall(&cab_right, right_wall, &r_info).unwrap();
        assert!((rt0 - 500.0).abs() < 1.0, "expected rt0=500, got {rt0}");
        assert!((rt1 - 1100.0).abs() < 1.0, "expected rt1=1100, got {rt1}");

        // Fixture on Left wall at offset_mm=300, width=600 -> world Z [300..900] -> elevation [2100..2700]
        let fx_left = WallFixture {
            id: "fx_l".into(),
            wall_id: left_wall.id.clone(),
            kind: WallFixtureKind::Window,
            name: "Sol Pencere".into(),
            offset_mm: 300.0,
            elevation_mm: 950.0,
            width_mm: 600.0,
            height_mm: 1200.0,
            depth_mm: 180.0,
            has_vertical_riser: false,
        };
        let (ft0, ft1) = project_fixture_to_elevation_wall(&fx_left, left_wall, &l_info);
        assert!((ft0 - 2100.0).abs() < 1.0, "expected ft0=2100, got {ft0}");
        assert!((ft1 - 2700.0).abs() < 1.0, "expected ft1=2700, got {ft1}");
    }

    #[test]
    fn elevation_projects_l_corner_cabinet_on_both_walls() {
        let d = test_u_room_design();
        let (rcx, rcz) = (d.width * 0.5, d.depth * 0.5);
        let top_wall = d.walls.iter().find(|w| w.id == "w1").unwrap();
        let left_wall = d.walls.iter().find(|w| w.id == "w3").unwrap();
        let t_info = wall_geom_info(top_wall, rcx, rcz);
        let l_info = wall_geom_info(left_wall, rcx, rcz);

        let mut corner_cab = create_cabinet_from_preset(
            "c_corner",
            CabinetCategory::CornerLBase,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        corner_cab.rotation_y = 0.0;

        let (tt0, tt1) = project_cabinet_to_elevation_wall(&corner_cab, top_wall, &t_info).unwrap();
        assert!((tt0 - 75.0).abs() < 1.0);
        assert!((tt1 - 975.0).abs() < 1.0);

        let (lt0, lt1) = project_cabinet_to_elevation_wall(&corner_cab, left_wall, &l_info).unwrap();
        assert!((lt0 - 2025.0).abs() < 1.0);
        assert!((lt1 - 2925.0).abs() < 1.0);
    }

    #[test]
    fn structure_snap_xz_clamps_to_room_and_snaps_to_wall_or_grid() {
        let d = test_u_room_design(); // 3600 x 3000 with 150mm walls (inner faces at x=75, x=3525, z=75)
        // Near left wall inner face (x=75) -> snaps to 75
        let (sx, sz) = snap_structure_xz(88.0, 90.0, 300.0, 300.0, &d, true, 50.0, 80.0);
        assert!((sx - 75.0).abs() < 0.5, "expected snap to left wall inner face 75, got {sx}");
        assert!((sz - 75.0).abs() < 0.5, "expected snap to top wall inner face 75, got {sz}");

        // Out of bounds clamps strictly inside [0 .. width-w] x [0 .. depth-d]
        let (cx, cz) = snap_structure_xz(-200.0, 5000.0, 300.0, 300.0, &d, false, 50.0, 80.0);
        assert_eq!(cx, 0.0);
        assert_eq!(cz, 2700.0);

        // Middle of room snaps to 50mm grid
        let (gx, gz) = snap_structure_xz(1518.0, 1236.0, 300.0, 300.0, &d, true, 50.0, 80.0);
        assert_eq!(gx, 1500.0);
        assert_eq!(gz, 1250.0);
    }

    #[test]
    fn corner_wardrobe_footprint_is_6_point_l_polygon_and_projects_on_both_walls() {
        let d = test_u_room_design();
        let (rcx, rcz) = (d.width * 0.5, d.depth * 0.5);
        let top_wall = d.walls.iter().find(|w| w.id == "w1").unwrap();
        let left_wall = d.walls.iter().find(|w| w.id == "w3").unwrap();
        let t_info = wall_geom_info(top_wall, rcx, rcz);
        let l_info = wall_geom_info(left_wall, rcx, rcz);

        let mut cw = create_cabinet_from_preset(
            "c_wardrobe_l",
            CabinetCategory::CornerWardrobe,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cw.rotation_y = 0.0;

        let fp = cabinet_footprint_world(&cw);
        assert_eq!(fp.len(), 6, "CornerWardrobe must generate 6-point L-polygon footprint");
        assert!((fp[1].x - (75.0 + 1100.0)).abs() < 1.0);
        assert!((fp[5].y - (75.0 + 1100.0)).abs() < 1.0);

        let (tt0, tt1) = project_cabinet_to_elevation_wall(&cw, top_wall, &t_info).unwrap();
        assert!((tt0 - 75.0).abs() < 1.0);
        assert!((tt1 - 1175.0).abs() < 1.0);

        let (lt0, lt1) = project_cabinet_to_elevation_wall(&cw, left_wall, &l_info).unwrap();
        assert!((lt0 - 1825.0).abs() < 1.0);
        assert!((lt1 - 2925.0).abs() < 1.0);

        // TopBridgeCabinet & wardrobe palette tint classification
        let pal = Cad2DPalette::from_dark(false);
        assert_eq!(
            cabinet_2d_fill(CabinetCategory::TopBridgeCabinet, 1900.0, 500.0, false, &pal),
            pal.cab_bridge_fill
        );
        assert_eq!(
            cabinet_2d_fill(CabinetCategory::HingedWardrobe, 0.0, 2400.0, false, &pal),
            pal.cab_wardrobe_fill
        );
        assert_ne!(pal.cab_wardrobe_fill, pal.cab_tall_fill);
        assert_ne!(pal.cab_bridge_fill, pal.cab_base_fill);
    }

    #[test]
    fn upper_and_base_2d_labels_separate_along_depth_and_combi_badge_has_high_contrast() {
        // Top wall (rot=0°): base (depth=560) vs upper (depth=330) at same (x, z)
        let mut base = create_cabinet_from_preset(
            "b1",
            CabinetCategory::Base,
            1000.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        base.width = 800.0;
        base.depth = 560.0;
        base.rotation_y = 0.0;

        let mut upper = create_cabinet_from_preset(
            "u1",
            CabinetCategory::Wall,
            1000.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        upper.width = 800.0;
        upper.depth = 330.0;
        upper.rotation_y = 0.0;

        let (bx, bz) = cabinet_2d_label_world_pos(&base, true);
        let (ux, uz) = cabinet_2d_label_world_pos(&upper, true);
        assert!((bx - ux).abs() < 1.0);
        // Upper label sits near wall (~0.28*330 = 92mm), base sits in exposed front (~0.74*560 = 414mm) -> >300mm apart!
        assert!(
            (bz - uz) > 300.0,
            "base label z ({bz}) must be >300mm in front of upper label z ({uz})"
        );
        assert!(bz > 75.0 + 330.0, "base label z ({bz}) must clear 330mm upper cabinet edge");

        // Left wall (rot=90°): depth runs along +X, width runs along -Z -> both X depth and Z stagger separate cleanly
        base.rotation_y = 90.0;
        upper.rotation_y = 90.0;
        let (bx_l, bz_l) = cabinet_2d_label_world_pos(&base, true);
        let (ux_l, uz_l) = cabinet_2d_label_world_pos(&upper, true);
        assert!(
            (bx_l - ux_l) > 300.0,
            "on left wall, base label x ({bx_l}) must be >300mm clear of upper label x ({ux_l})"
        );
        assert!(
            (bz_l - uz_l).abs() > 150.0,
            "on vertical walls with overlap, base & upper labels should also stagger vertically"
        );

        // CombiBoiler badge must have crisp white text on deep teal fill in BOTH Light and Dark palettes
        for dark in [false, true] {
            let pal = Cad2DPalette::from_dark(dark);
            let (bg, _brd, fg) = fixture_badge_style(WallFixtureKind::CombiBoiler, &pal);
            assert_eq!(bg, Color32::from_rgb(14, 116, 144));
            assert_eq!(fg, Color32::WHITE);
        }
    }

    #[test]
    fn angled_45_room_floor_polygon_excludes_chamfered_corner() {
        let mut d = test_u_room_design();
        create_room_template(&mut d, RoomShape::Angled, 3600.0, 3000.0, 2600.0);

        let poly = compute_room_floor_polygon(&d);
        assert_eq!(poly.len(), 5, "RoomShape::Angled must return 5-point pentagon floor polygon");

        // Chamfered top-left corner (0,0) and (150,150) must lie strictly OUTSIDE the room floor polygon
        assert!(
            !point_in_polygon_2d(Point2D { x: 0.0, y: 0.0 }, &poly),
            "chamfered origin (0,0) must be outside angled floor polygon"
        );
        assert!(
            !point_in_polygon_2d(Point2D { x: 150.0, y: 150.0 }, &poly),
            "chamfered corner cutout (150,150) must be outside angled floor polygon"
        );
        // Room center must lie strictly INSIDE the room floor polygon
        assert!(
            point_in_polygon_2d(Point2D { x: 1800.0, y: 1500.0 }, &poly),
            "room center must be inside angled floor polygon"
        );

        // Ear-clipping triangulation must produce 3 valid triangles matching exact pentagon area
        let screen_pts: Vec<Pos2> = poly.iter().map(|p| Pos2::new(p.x, p.y)).collect();
        let tris = triangulate_polygon_2d(&screen_pts);
        assert_eq!(tris.len(), 3, "5-point pentagon must triangulate into 3 triangles");
        let tri_area: f32 = tris
            .iter()
            .map(|&[a, b, c]| {
                let (pa, pb, pc) = (screen_pts[a], screen_pts[b], screen_pts[c]);
                ((pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x)).abs() * 0.5
            })
            .sum();
        let ch = (3600.0_f32.min(3000.0) * 0.26).round();
        let expected_area = 3600.0 * 3000.0 - 0.5 * ch * ch;
        assert!(
            (tri_area - expected_area).abs() < 2.0,
            "triangulated area ({tri_area}) must match exact chamfered room area ({expected_area})"
        );

        // Also verify custom 120° room produces an exact non-rectangular floor polygon & clean triangulation
        let mut d120 = test_u_room_design();
        create_room_with_corner_angle(&mut d120, 3600.0, 3000.0, 2600.0, 120.0);
        let poly120 = compute_room_floor_polygon(&d120);
        assert_eq!(poly120.len(), 5, "120° room must produce 5-point floor polygon");
        assert!(
            !point_in_polygon_2d(Point2D { x: 20.0, y: 20.0 }, &poly120),
            "120° room must exclude cut-off top-left corner"
        );
        let pts120: Vec<Pos2> = poly120.iter().map(|p| Pos2::new(p.x, p.y)).collect();
        assert_eq!(triangulate_polygon_2d(&pts120).len(), 3);
    }

    #[test]
    fn cabinet_footprint_world_matches_135_120_and_diagonal_corner_angles() {
        let mut base = create_cabinet_from_preset(
            "c_ang",
            CabinetCategory::CornerLBase,
            800.0,
            200.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        base.width = 950.0;
        base.corner_width_b = 950.0;
        base.depth = 560.0;
        base.corner_depth_b = 560.0;
        base.rotation_y = 25.0;

        // 1. 135° & 120° mitered bi-fold corners -> 6-point concave polygon, exact match & label inside
        for ang in [90.0_f32, 120.0, 135.0, 150.0] {
            let mut cab = base.clone();
            cab.corner_angle_deg = ang;
            cab.corner_diagonal_front = false;
            let cg = corner_local_geometry(&cab);
            assert!(!cg.is_diagonal, "angle {ang}° with 950mm arms should be 6-point mitered");
            let fp = cabinet_footprint_world(&cab);
            assert_eq!(fp.len(), 6, "angle {ang}° mitered corner must have 6 world vertices");

            let spts: Vec<Pos2> = fp.iter().map(|p| Pos2::new(p.x, p.y)).collect();
            let tris = triangulate_polygon_2d(&spts);
            assert_eq!(tris.len(), 4, "6-point polygon at {ang}° must triangulate into 4 triangles");

            let (lx, lz) = cabinet_2d_label_world_pos(&cab, false);
            assert!(
                point_in_polygon_2d(Point2D { x: lx, y: lz }, &fp),
                "label ({lx}, {lz}) must sit strictly inside {ang}° corner footprint"
            );
        }

        // 2. Diagonal-front 5-point pentagon (explicit diagonal_front=true at 90°/135° + auto-diagonal at 60°)
        for (ang, force_diag) in [(90.0_f32, true), (135.0, true), (60.0, false)] {
            let mut cab = base.clone();
            cab.corner_angle_deg = ang;
            cab.corner_diagonal_front = force_diag;
            let cg = corner_local_geometry(&cab);
            assert!(cg.is_diagonal, "angle {ang}° (diag={force_diag}) must use 5-point diagonal geometry");
            let fp = cabinet_footprint_world(&cab);
            assert_eq!(fp.len(), 5, "diagonal corner at {ang}° must have 5 world vertices");

            let spts: Vec<Pos2> = fp.iter().map(|p| Pos2::new(p.x, p.y)).collect();
            let tris = triangulate_polygon_2d(&spts);
            assert_eq!(tris.len(), 3, "5-point pentagon at {ang}° must triangulate into 3 triangles");

            let (lx, lz) = cabinet_2d_label_world_pos(&cab, false);
            assert!(
                point_in_polygon_2d(Point2D { x: lx, y: lz }, &fp),
                "label ({lx}, {lz}) must sit strictly inside diagonal {ang}° pentagon"
            );
        }
    }

    #[test]
    fn canvas_resize_preserves_world_center_without_resetting_zoom() {
        let mut p2 = Plan2DState::default();
        p2.zoom = 0.23;
        p2.pan = Vec2::new(115.0, -42.0);

        // First call initializes last_canvas_size without shifting pan or zoom
        let init_sz = Vec2::new(800.0, 360.0);
        p2.on_canvas_resize(init_sz);
        assert_eq!(p2.last_canvas_size, init_sz);
        assert!((p2.zoom - 0.23).abs() < 1e-6);
        assert!((p2.pan.x - 115.0).abs() < 1e-6);
        assert!((p2.pan.y - (-42.0)).abs() < 1e-6);

        let world_center = |st: &Plan2DState, sz: Vec2| -> Vec2 {
            (sz * 0.5 - st.pan) / st.zoom
        };
        let orig_center = world_center(&p2, init_sz);

        // Simulate user dragging 2D splitter taller, then resizing window wider, then smaller
        for new_sz in [
            Vec2::new(800.0, 580.0),
            Vec2::new(1140.0, 580.0),
            Vec2::new(640.0, 210.0),
            Vec2::new(920.0, 440.0),
        ] {
            p2.on_canvas_resize(new_sz);
            assert!(
                (p2.zoom - 0.23).abs() < 1e-6,
                "zoom must never reset on canvas resize (got {})",
                p2.zoom
            );
            let cur_center = world_center(&p2, new_sz);
            assert!(
                (cur_center - orig_center).length() < 1e-3,
                "world center drifted on resize to {:?}: orig={:?}, cur={:?}",
                new_sz,
                orig_center,
                cur_center
            );
        }
    }
}
