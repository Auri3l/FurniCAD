use super::hardware_profiles::profile_for;
use super::i18n::{is_en, tr};
use super::room_engine::{compute_cabinet_notches, corner_local_geometry, segment_rot_y_deg};
use super::types::*;

fn is_wardrobe_led_cat(cat: CabinetCategory) -> bool {
    matches!(
        cat,
        CabinetCategory::Wardrobe
            | CabinetCategory::HingedWardrobe
            | CabinetCategory::CornerWardrobe
            | CabinetCategory::SlopedWardrobe
            | CabinetCategory::DressingOpen
            | CabinetCategory::ShoeWardrobe
            | CabinetCategory::Hallway
            | CabinetCategory::Tall
            | CabinetCategory::Bookshelf
    )
}

pub fn preset_defaults(cat: CabinetCategory) -> (f32, f32, f32, f32, i32, i32, i32, f32, DoorStyle, DoorSwing, f32, i32, bool, i32, i32, f32, ApplianceType) {
    // (w, h, d, plinth, shelves, doors, drawers, y, style, swing, corner_b, sections, rod, inner_drw, slope_side, slope_end, app)
    match cat {
        CabinetCategory::Base => (800.0, 820.0, 560.0, 100.0, 1, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Sink => (800.0, 820.0, 560.0, 100.0, 0, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Sink),
        CabinetCategory::Hob => (800.0, 820.0, 560.0, 100.0, 0, 0, 3, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Hob),
        CabinetCategory::Drawer => (600.0, 820.0, 560.0, 100.0, 0, 0, 3, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Dishwasher => (600.0, 820.0, 560.0, 100.0, 0, 1, 0, 0.0, DoorStyle::Overlay, DoorSwing::Left, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Dishwasher),
        CabinetCategory::Island => (1800.0, 820.0, 900.0, 100.0, 1, 3, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::CornerLBase => (900.0, 820.0, 560.0, 100.0, 1, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 900.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::BlindCornerBase => (1000.0, 820.0, 560.0, 100.0, 1, 1, 0, 0.0, DoorStyle::Overlay, DoorSwing::Right, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::FillerStrip => (100.0, 820.0, 560.0, 100.0, 0, 0, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Wall => (800.0, 720.0, 330.0, 0.0, 2, 2, 0, 1460.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::CornerLWall => (650.0, 720.0, 330.0, 0.0, 2, 2, 0, 1460.0, DoorStyle::Overlay, DoorSwing::Double, 650.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Hood => (600.0, 520.0, 330.0, 0.0, 0, 2, 0, 1660.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Hood),
        CabinetCategory::LiftWall => (800.0, 420.0, 330.0, 0.0, 1, 1, 0, 1760.0, DoorStyle::Overlay, DoorSwing::Lift, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Tall => (600.0, 2180.0, 580.0, 100.0, 5, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::OvenTall => (600.0, 2180.0, 580.0, 100.0, 2, 2, 2, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Oven),
        CabinetCategory::Fridge => (780.0, 2180.0, 620.0, 0.0, 1, 1, 0, 0.0, DoorStyle::Overlay, DoorSwing::Lift, 0.0, 1, false, 0, 0, 0.0, ApplianceType::Fridge),
        CabinetCategory::Wardrobe => (1800.0, 2400.0, 620.0, 80.0, 4, 2, 0, 0.0, DoorStyle::Sliding, DoorSwing::Sliding, 0.0, 3, true, 2, 0, 0.0, ApplianceType::None),
        CabinetCategory::HingedWardrobe => (1200.0, 2400.0, 600.0, 80.0, 2, 3, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 3, true, 2, 0, 0.0, ApplianceType::None),
        CabinetCategory::CornerWardrobe => (1100.0, 2400.0, 600.0, 80.0, 3, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 1100.0, 1, true, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::SlopedWardrobe => (1600.0, 2400.0, 580.0, 80.0, 3, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 2, false, 0, 2, 1200.0, ApplianceType::None),
        CabinetCategory::DressingOpen => (900.0, 2400.0, 550.0, 80.0, 3, 0, 2, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 2, true, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::ShoeWardrobe => (800.0, 2400.0, 550.0, 80.0, 5, 2, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 3, 0, 0.0, ApplianceType::None),
        CabinetCategory::TopBridgeCabinet => (1200.0, 500.0, 600.0, 0.0, 1, 2, 0, 1900.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Vanity => (900.0, 600.0, 460.0, 0.0, 1, 2, 0, 250.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Hallway => (1200.0, 2300.0, 420.0, 80.0, 5, 2, 1, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, true, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::TvUnit => (1800.0, 500.0, 420.0, 120.0, 2, 2, 1, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Bookshelf => (900.0, 2100.0, 320.0, 60.0, 5, 0, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
        CabinetCategory::Custom => (1200.0, 820.0, 560.0, 100.0, 1, 3, 0, 0.0, DoorStyle::Overlay, DoorSwing::Double, 0.0, 1, false, 0, 0, 0.0, ApplianceType::None),
    }
}

pub fn default_base_support(cat: CabinetCategory, plinth_height: f32) -> BaseSupportMode {
    if cat.is_wall_hung()
        || plinth_height <= 0.0
        || matches!(cat, CabinetCategory::Vanity | CabinetCategory::TopBridgeCabinet)
    {
        return BaseSupportMode::None;
    }
    match cat {
        CabinetCategory::Base
        | CabinetCategory::Sink
        | CabinetCategory::Hob
        | CabinetCategory::Drawer
        | CabinetCategory::Dishwasher
        | CabinetCategory::CornerLBase
        | CabinetCategory::BlindCornerBase
        | CabinetCategory::FillerStrip
        | CabinetCategory::Tall
        | CabinetCategory::OvenTall
        | CabinetCategory::Fridge => BaseSupportMode::ContinuousPlinth,
        CabinetCategory::Island
        | CabinetCategory::TvUnit
        | CabinetCategory::Bookshelf
        | CabinetCategory::Wardrobe
        | CabinetCategory::HingedWardrobe
        | CabinetCategory::CornerWardrobe
        | CabinetCategory::SlopedWardrobe
        | CabinetCategory::DressingOpen
        | CabinetCategory::ShoeWardrobe
        | CabinetCategory::Hallway
        | CabinetCategory::Custom => BaseSupportMode::PlinthBoard,
        _ => BaseSupportMode::None,
    }
}

pub fn create_cabinet_from_preset(
    id: &str,
    cat: CabinetCategory,
    x: f32,
    z: f32,
    body_mat: &str,
    front_mat: &str,
    back_mat: &str,
    band_id: &str,
) -> CabinetModule {
    let (w, h, d, plinth, shelves, doors, drawers, y, style, swing, corner_b, sections, rod, inner_drw, slope_side, slope_end, app) = preset_defaults(cat);
    let is_custom = cat == CabinetCategory::Custom;
    let is_island = cat == CabinetCategory::Island;
    CabinetModule {
        id: id.to_string(),
        name: cat.label().to_string(),
        category: cat,
        width: w,
        height: h,
        depth: d,
        x,
        y,
        z,
        rotation_y: 0.0,
        board_thickness: 18.0,
        back_thickness: 8.0,
        back_type: BackType::Groove,
        plinth_height: plinth,
        shelf_count: shelves,
        door_count: doors,
        door_style: style,
        door_swing: swing,
        door_profile: DoorProfile::Flat,
        handle_style: HandleStyle::Bar160,
        drawer_count: drawers,
        door_gap: 2.0,
        corner_width_b: corner_b,
        corner_depth_b: if corner_b > 0.0 { d } else { 0.0 },
        section_count: sections,
        has_hanging_rod: rod,
        inner_drawer_count: inner_drw,
        slope_side,
        slope_end_height: slope_end,
        auto_notch: true,
        appliance: app,
        body_material_id: body_mat.to_string(),
        front_material_id: front_mat.to_string(),
        back_material_id: back_mat.to_string(),
        edge_band_id: band_id.to_string(),
        body_band_thickness: 0.4,
        front_band_thickness: 0.8,
        use_minifix: true,
        use_dowels: true,
        use_shelf_pins: true,
        shelf_mode: ShelfMaterialMode::Body,
        shelf_material_id: String::new(),
        shelf_thickness: 0.0,
        left_end_panel: if is_custom || is_island { EndPanelMode::FrontMatch } else { EndPanelMode::None },
        right_end_panel: if is_custom || is_island { EndPanelMode::FrontMatch } else { EndPanelMode::None },
        top_panel_mode: if is_custom || cat == CabinetCategory::TopBridgeCabinet {
            TopPanelMode::SolidTop
        } else if is_island {
            TopPanelMode::Stretchers
        } else {
            TopPanelMode::Auto
        },
        per_door_swings: Vec::new(),
        bar_overhang_mm: if is_island { 250.0 } else { 0.0 },
        base_support: default_base_support(cat, plinth),
        leg_style: LegStyle::ChromeRound,
        crown_mode: TrimJoinMode::None,
        crown_height_mm: 55.0,
        light_rail_mode: TrimJoinMode::None,
        hood_config: HoodConfig::default(),
        fridge_niche_height_mm: 1860.0,
        fridge_vent_gap_mm: 50.0,
        fridge_top_door_swing: DoorSwing::Lift,
        has_microwave_niche: false,
        oven_base_height_mm: 720.0,
        dishwasher_fully_integrated: true,
        sink_alu_tray: true,
        sink_plumbing_open_back: true,
        blind_corner_side_right: true,
        corner_angle_deg: 90.0,
        corner_diagonal_front: false,
        hardware_brand: HardwareBrand::Generic,
        led_channel_enabled: false,
        curved_radius_mm: 0.0,
        waterfall_sides: false,
        gola_mode: GolaSystemMode::AluminumProfile,
        gola_overhang_mm: 20.0,
        divider_mode: DividerMode::FrontStrip,
        divider_inner_strip_mm: 250.0,
        floor_clearance_mm: 0.0,
        fridge_full_side_panels: true,
        island_open_wing_mm: 0.0,
        island_open_wing_left: true,
        sliding_mirror_panel: false,
        drawer_box_system: DrawerBoxSystem::Wooden16mm,
        island_back_to_back: false,
        bar_overhang_bracing: true,
    }
}

#[allow(dead_code)]
pub fn create_custom_cabinet_preset(
    id: &str,
    preset_idx: usize,
    x: f32,
    z: f32,
    body_mat: &str,
    front_mat: &str,
    back_mat: &str,
    band_id: &str,
) -> CabinetModule {
    let mut cab = create_cabinet_from_preset(
        id,
        CabinetCategory::Custom,
        x,
        z,
        body_mat,
        front_mat,
        back_mat,
        band_id,
    );
    cab.top_panel_mode = TopPanelMode::SolidTop;
    match preset_idx {
        0 => {
            cab.name = tr("3 Kapaklı Tek Raflı Dolap", "3-Door Single-Shelf Cabinet").to_string();
            cab.width = 1200.0;
            cab.height = 820.0;
            cab.depth = 560.0;
            cab.plinth_height = 100.0;
            cab.door_count = 3;
            cab.shelf_count = 1;
            cab.section_count = 1;
            cab.left_end_panel = EndPanelMode::FrontMatch;
            cab.right_end_panel = EndPanelMode::FrontMatch;
        }
        1 => {
            cab.name = tr("Cam Raflı Vitrin Dolabı", "Glass-Shelf Display Cabinet").to_string();
            cab.width = 900.0;
            cab.height = 2000.0;
            cab.depth = 420.0;
            cab.plinth_height = 100.0;
            cab.door_count = 2;
            cab.door_profile = DoorProfile::Glass;
            cab.shelf_count = 4;
            cab.section_count = 1;
            cab.shelf_mode = ShelfMaterialMode::ClearGlass;
            cab.left_end_panel = EndPanelMode::FrontMatch;
            cab.right_end_panel = EndPanelMode::FrontMatch;
        }
        2 => {
            cab.name = tr("Yan Kapamalı Konsol / Ada", "End-Panel Console / Island").to_string();
            cab.width = 1500.0;
            cab.height = 850.0;
            cab.depth = 580.0;
            cab.plinth_height = 100.0;
            cab.door_count = 3;
            cab.shelf_count = 1;
            cab.section_count = 1;
            cab.left_end_panel = EndPanelMode::FullToFloor;
            cab.right_end_panel = EndPanelMode::FullToFloor;
        }
        _ => {
            cab.name = tr("Açık Bölmeli Özel Kitaplık", "Open-Bay Custom Bookshelf").to_string();
            cab.width = 1200.0;
            cab.height = 2100.0;
            cab.depth = 350.0;
            cab.plinth_height = 60.0;
            cab.door_count = 0;
            cab.section_count = 3;
            cab.shelf_count = 4;
            cab.left_end_panel = EndPanelMode::FrontMatch;
            cab.right_end_panel = EndPanelMode::FrontMatch;
        }
    }
    cab
}

/// Interchangeable cabinet converter — preserves id, exact X/Y/Z/rotation, width/depth, and all materials/banding!
pub fn convert_cabinet_category(cab: &mut CabinetModule, target: CabinetCategory, override_drawers: Option<i32>) {
    let (_w, h, d, plinth, shelves, doors, drawers, _y, style, swing, corner_b, sections, rod, inner_drw, slope_side, slope_end, app) = preset_defaults(target);
    cab.category = target;
    cab.name = match override_drawers {
        Some(n) if target == CabinetCategory::Drawer => {
            if is_en() {
                format!("{}-Drawer Base ({:.0})", n, cab.width)
            } else {
                format!("{} Çekmeceli Alt ({:.0})", n, cab.width)
            }
        }
        _ => format!("{} ({:.0})", target.label(), cab.width),
    };
    // Preserve width, depth, x, y, z, rotation_y and materials! Adjust height/plinth only if changing tier (base <-> tall <-> wall)
    let target_is_tall = matches!(
        target,
        CabinetCategory::Tall
            | CabinetCategory::OvenTall
            | CabinetCategory::Fridge
            | CabinetCategory::Wardrobe
            | CabinetCategory::HingedWardrobe
            | CabinetCategory::CornerWardrobe
            | CabinetCategory::SlopedWardrobe
            | CabinetCategory::DressingOpen
            | CabinetCategory::ShoeWardrobe
            | CabinetCategory::Hallway
            | CabinetCategory::Bookshelf
    );
    let target_is_wall = target.is_wall_hung();
    if target == CabinetCategory::TopBridgeCabinet {
        cab.height = h;
        cab.y = 1900.0;
        cab.depth = d;
        cab.top_panel_mode = TopPanelMode::SolidTop;
    } else if target_is_tall && cab.height < 1600.0 {
        cab.height = h;
        cab.y = 0.0;
    } else if target_is_wall && cab.y < 800.0 {
        cab.height = h;
        cab.y = 1460.0;
        cab.depth = 330.0;
    } else if target.is_base_countertop() && (cab.height > 1200.0 || cab.y > 400.0) {
        cab.height = h;
        cab.y = 0.0;
        cab.depth = d;
    }

    cab.plinth_height = plinth;
    cab.base_support = default_base_support(target, plinth);
    cab.shelf_count = shelves;
    cab.door_count = doors;
    cab.drawer_count = override_drawers.unwrap_or(drawers);
    cab.door_style = style;
    cab.door_swing = swing;
    cab.appliance = app;
    if corner_b > 0.0 {
        cab.corner_width_b = corner_b;
        cab.corner_depth_b = cab.depth;
    }
    cab.section_count = sections;
    cab.has_hanging_rod = rod;
    cab.inner_drawer_count = inner_drw;
    cab.slope_side = slope_side;
    cab.slope_end_height = slope_end;
    cab.per_door_swings.clear();
    if target == CabinetCategory::Custom && cab.top_panel_mode == TopPanelMode::Auto {
        cab.top_panel_mode = TopPanelMode::SolidTop;
    } else if target == CabinetCategory::Island {
        if cab.bar_overhang_mm <= 0.0 {
            cab.bar_overhang_mm = 250.0;
        }
        if cab.left_end_panel == EndPanelMode::None {
            cab.left_end_panel = EndPanelMode::FrontMatch;
        }
        if cab.right_end_panel == EndPanelMode::None {
            cab.right_end_panel = EndPanelMode::FrontMatch;
        }
        if cab.top_panel_mode == TopPanelMode::Auto {
            cab.top_panel_mode = TopPanelMode::Stretchers;
        }
    } else {
        cab.bar_overhang_mm = 0.0;
    }
}

pub fn apply_global_style(
    design: &mut RoomDesign,
    body_mat: Option<&str>,
    front_mat: Option<&str>,
    band_id: Option<&str>,
    door_profile: Option<DoorProfile>,
    handle_style: Option<HandleStyle>,
    ct_color: Option<[u8; 4]>,
    ct_price: Option<f32>,
) {
    for c in &mut design.cabinets {
        if let Some(m) = body_mat { c.body_material_id = m.to_string(); }
        if let Some(m) = front_mat { c.front_material_id = m.to_string(); }
        if let Some(b) = band_id { c.edge_band_id = b.to_string(); }
        if let Some(p) = door_profile { c.door_profile = p; }
        if let Some(h) = handle_style { c.handle_style = h; }
    }
    if let Some(col) = ct_color { design.auto_trim.countertop_color_rgba = col; }
    if let Some(pr) = ct_price { design.auto_trim.countertop_price_per_m = pr; }
}

fn find_mat<'a>(mats: &'a [MaterialItem], id: &str) -> Option<&'a MaterialItem> {
    mats.iter().find(|m| m.id == id).or_else(|| mats.first())
}

fn build_notched_rect(w: f32, d: f32, corner: u8, nw: f32, nd: f32) -> Vec<Point2D> {
    let cw = nw.clamp(20.0, (w - 30.0).max(20.0));
    let cd = nd.clamp(20.0, (d - 30.0).max(20.0));
    if corner == 0 {
        vec![
            Point2D { x: cw, y: 0.0 },
            Point2D { x: w, y: 0.0 },
            Point2D { x: w, y: d },
            Point2D { x: 0.0, y: d },
            Point2D { x: 0.0, y: cd },
            Point2D { x: cw, y: cd },
        ]
    } else {
        vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: w - cw, y: 0.0 },
            Point2D { x: w - cw, y: cd },
            Point2D { x: w, y: cd },
            Point2D { x: w, y: d },
            Point2D { x: 0.0, y: d },
        ]
    }
}

fn side_ops(cab: &CabinetModule, side_h: f32, side_d: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    let t = cab.board_thickness;
    let mut idx = 1;
    // Local CutPart convention: X ∈ [0..side_h] (cut_length), Y ∈ [0..side_d] (cut_width)
    let has_back_groove = cab.back_type == BackType::Groove
        && !(cab.category == CabinetCategory::Sink && cab.sink_plumbing_open_back);
    if has_back_groove {
        ops.push(DrillingOperation {
            id: format!("{}_{}_grv", cab.id, tag),
            op_type: DrillingType::Groove,
            face: DrillingFace::Top,
            x: t * 0.5,
            y: 16.0,
            x2: (side_h - t * 0.5).max(t + 10.0),
            y2: 16.0,
            diameter: 0.0,
            width: cab.back_thickness + 0.5,
            depth: 8.0,
            label: tr("Arkalık Kanalı", "Back Groove").into(),
        });
    }
    let x_levels: Vec<f32> = if cab.top_panel_mode == TopPanelMode::Open {
        vec![t * 0.5]
    } else {
        vec![t * 0.5, (side_h - t * 0.5).max(t)]
    };
    for x in x_levels {
        for y in [64.0, (side_d - 64.0).max(100.0)] {
            if cab.use_minifix {
                ops.push(DrillingOperation { id: format!("{}_{}_m{}", cab.id, tag, idx), op_type: DrillingType::MinifixPin, face: DrillingFace::Top, x, y, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 11.0, label: tr("Minifix Pim Ø8", "Minifix Bolt Ø8").into() });
                idx += 1;
            }
            if cab.use_dowels {
                let dy = if y < side_d * 0.5 { y + 32.0 } else { y - 32.0 };
                ops.push(DrillingOperation { id: format!("{}_{}_d{}", cab.id, tag, idx), op_type: DrillingType::Dowel, face: DrillingFace::Top, x, y: dy, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 12.0, label: tr("Kavela Ø8", "Dowel Ø8").into() });
                idx += 1;
            }
        }
    }
    if cab.use_shelf_pins && cab.shelf_count > 0 {
        let ih = side_h - 2.0 * t;
        let step = ih / (cab.shelf_count as f32 + 1.0);
        for s in 1..=cab.shelf_count {
            let cx = t + step * s as f32;
            ops.push(DrillingOperation { id: format!("{}_{}_sp{}", cab.id, tag, idx), op_type: DrillingType::ShelfPin, face: DrillingFace::Top, x: cx, y: 50.0, x2: 0.0, y2: 0.0, diameter: 5.0, width: 0.0, depth: 10.0, label: tr("Raf Pimi Ø5", "Shelf Pin Ø5").into() });
            idx += 1;
            ops.push(DrillingOperation { id: format!("{}_{}_sp{}", cab.id, tag, idx), op_type: DrillingType::ShelfPin, face: DrillingFace::Top, x: cx, y: (side_d - 50.0).max(100.0), x2: 0.0, y2: 0.0, diameter: 5.0, width: 0.0, depth: 10.0, label: tr("Raf Pimi Ø5", "Shelf Pin Ø5").into() });
            idx += 1;
        }
    }
    if cab.led_channel_enabled && is_wardrobe_led_cat(cab.category) {
        let led_y = (side_d - 45.0).clamp(24.0, (side_d - 24.0).max(24.0));
        let led_x1 = (t + 20.0).min((side_h - 10.0).max(10.0));
        let led_x2 = (side_h - t - 20.0).max((led_x1 + 20.0).min(side_h));
        ops.push(DrillingOperation {
            id: format!("{}_{}_led", cab.id, tag),
            op_type: DrillingType::Groove,
            face: DrillingFace::Top,
            x: led_x1,
            y: led_y,
            x2: led_x2,
            y2: led_y,
            diameter: 0.0,
            width: 16.0,
            depth: 8.0,
            label: tr("LED Kanalı 16x8mm", "LED Channel 16x8mm").into(),
        });
    }
    ops
}

fn horiz_ops(cab: &CabinetModule, inner_w: f32, panel_d: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    if cab.back_type == BackType::Groove {
        ops.push(DrillingOperation { id: format!("{}_{}_grv", cab.id, tag), op_type: DrillingType::Groove, face: DrillingFace::Top, x: 0.0, y: 16.0, x2: inner_w, y2: 16.0, diameter: 0.0, width: cab.back_thickness + 0.5, depth: 8.0, label: tr("Arkalık Kanalı", "Back Groove").into() });
    }
    let y_positions = if panel_d >= 160.0 {
        [64.0, (panel_d - 64.0).max(96.0)]
    } else {
        let y1 = (panel_d * 0.25).clamp(16.0, (panel_d - 16.0).max(16.0));
        let y2 = (panel_d * 0.75).clamp(y1, (panel_d - 16.0).max(y1));
        [y1, y2]
    };
    if cab.use_minifix {
        for (i, &dy) in y_positions.iter().enumerate() {
            // Vertical Minifix cam pockets on Top face (Ø15mm)
            ops.push(DrillingOperation { id: format!("{}_{}_mc1_{}", cab.id, tag, i), op_type: DrillingType::MinifixCam, face: DrillingFace::Top, x: 34.0, y: dy, x2: 0.0, y2: 0.0, diameter: 15.0, width: 0.0, depth: 13.5, label: "Minifix Ø15".into() });
            ops.push(DrillingOperation { id: format!("{}_{}_mc2_{}", cab.id, tag, i), op_type: DrillingType::MinifixCam, face: DrillingFace::Top, x: (inner_w - 34.0).max(40.0), y: dy, x2: 0.0, y2: 0.0, diameter: 15.0, width: 0.0, depth: 13.5, label: "Minifix Ø15".into() });
            // 5-Face horizontal edge Minifix bolt bores (Ø8mm at edge midplane z = t * 0.5)
            ops.push(DrillingOperation { id: format!("{}_{}_hml_{}", cab.id, tag, i), op_type: DrillingType::MinifixPin, face: DrillingFace::LeftEdge, x: 0.0, y: dy, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 34.0, label: tr("Minifix Mil Ø8 (Sol Kenar)", "Minifix Bolt Ø8 (Left Edge)").into() });
            ops.push(DrillingOperation { id: format!("{}_{}_hmr_{}", cab.id, tag, i), op_type: DrillingType::MinifixPin, face: DrillingFace::RightEdge, x: inner_w, y: dy, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 34.0, label: tr("Minifix Mil Ø8 (Sağ Kenar)", "Minifix Bolt Ø8 (Right Edge)").into() });
        }
    }
    if cab.use_dowels {
        for (i, &dy) in y_positions.iter().enumerate() {
            let dow_y = if panel_d >= 160.0 {
                if dy < panel_d * 0.5 { dy + 32.0 } else { (dy - 32.0).max(16.0) }
            } else {
                let shift = 16.0_f32.min((panel_d * 0.18).max(8.0));
                if dy < panel_d * 0.5 { (dy + shift).min(panel_d - 12.0) } else { (dy - shift).max(12.0) }
            };
            // 5-Face horizontal edge Dowel bores (Ø8mm at edge midplane z = t * 0.5)
            ops.push(DrillingOperation { id: format!("{}_{}_hdl_{}", cab.id, tag, i), op_type: DrillingType::Dowel, face: DrillingFace::LeftEdge, x: 0.0, y: dow_y, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 24.0, label: tr("Kavela Ø8 (Sol Kenar)", "Dowel Ø8 (Left Edge)").into() });
            ops.push(DrillingOperation { id: format!("{}_{}_hdr_{}", cab.id, tag, i), op_type: DrillingType::Dowel, face: DrillingFace::RightEdge, x: inner_w, y: dow_y, x2: 0.0, y2: 0.0, diameter: 8.0, width: 0.0, depth: 24.0, label: tr("Kavela Ø8 (Sağ Kenar)", "Dowel Ø8 (Right Edge)").into() });
        }
    }
    ops
}

fn sink_vertical_rail_ops(cab: &CabinetModule, inner_w: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    let ys = [25.0_f32, 75.0_f32];
    if cab.use_minifix {
        let x_right = (inner_w - 34.0).max(40.0);
        for (i, &dy) in ys.iter().enumerate() {
            ops.push(DrillingOperation {
                id: format!("{}_{}_mc1_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixCam,
                face: DrillingFace::Top,
                x: 34.0,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 15.0,
                width: 0.0,
                depth: 13.5,
                label: "Minifix Ø15".into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_mc2_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixCam,
                face: DrillingFace::Top,
                x: x_right,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 15.0,
                width: 0.0,
                depth: 13.5,
                label: "Minifix Ø15".into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_hml_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixPin,
                face: DrillingFace::LeftEdge,
                x: 0.0,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 8.0,
                width: 0.0,
                depth: 34.0,
                label: tr("Minifix Mil Ø8 (Sol Kenar)", "Minifix Bolt Ø8 (Left Edge)").into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_hmr_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixPin,
                face: DrillingFace::RightEdge,
                x: inner_w,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 8.0,
                width: 0.0,
                depth: 34.0,
                label: tr("Minifix Mil Ø8 (Sağ Kenar)", "Minifix Bolt Ø8 (Right Edge)").into(),
            });
        }
    }
    if cab.use_dowels {
        ops.push(DrillingOperation {
            id: format!("{}_{}_hdl_0", cab.id, tag),
            op_type: DrillingType::Dowel,
            face: DrillingFace::LeftEdge,
            x: 0.0,
            y: 50.0,
            x2: 0.0,
            y2: 0.0,
            diameter: 8.0,
            width: 0.0,
            depth: 24.0,
            label: tr("Kavela Ø8 (Sol Kenar)", "Dowel Ø8 (Left Edge)").into(),
        });
        ops.push(DrillingOperation {
            id: format!("{}_{}_hdr_0", cab.id, tag),
            op_type: DrillingType::Dowel,
            face: DrillingFace::RightEdge,
            x: inner_w,
            y: 50.0,
            x2: 0.0,
            y2: 0.0,
            diameter: 8.0,
            width: 0.0,
            depth: 24.0,
            label: tr("Kavela Ø8 (Sağ Kenar)", "Dowel Ø8 (Right Edge)").into(),
        });
    }
    ops
}

fn hood_rail_ops(cab: &CabinetModule, rail_span: f32, rail_w: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    let y_low = (rail_w * 0.25).clamp(18.0, (rail_w - 18.0).max(18.0));
    let y_high = (rail_w * 0.75).clamp(y_low, (rail_w - 18.0).max(y_low));
    if cab.use_minifix {
        let x_left = 34.0_f32.min((rail_span * 0.25).max(16.0));
        let x_right = (rail_span - 34.0).max((rail_span * 0.75).min((rail_span - 16.0).max(x_left)));
        for (i, &dy) in [y_low, y_high].iter().enumerate() {
            ops.push(DrillingOperation {
                id: format!("{}_{}_mc1_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixCam,
                face: DrillingFace::Top,
                x: x_left,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 15.0,
                width: 0.0,
                depth: 13.5,
                label: "Minifix Ø15".into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_mc2_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixCam,
                face: DrillingFace::Top,
                x: x_right,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 15.0,
                width: 0.0,
                depth: 13.5,
                label: "Minifix Ø15".into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_hml_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixPin,
                face: DrillingFace::LeftEdge,
                x: 0.0,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 8.0,
                width: 0.0,
                depth: 34.0,
                label: tr("Minifix Mil Ø8 (Sol Kenar)", "Minifix Bolt Ø8 (Left Edge)").into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_hmr_{}", cab.id, tag, i),
                op_type: DrillingType::MinifixPin,
                face: DrillingFace::RightEdge,
                x: rail_span,
                y: dy,
                x2: 0.0,
                y2: 0.0,
                diameter: 8.0,
                width: 0.0,
                depth: 34.0,
                label: tr("Minifix Mil Ø8 (Sağ Kenar)", "Minifix Bolt Ø8 (Right Edge)").into(),
            });
        }
    }
    if cab.use_dowels {
        let y_mid = (rail_w * 0.5).clamp(16.0, (rail_w - 16.0).max(16.0));
        ops.push(DrillingOperation {
            id: format!("{}_{}_hdl_0", cab.id, tag),
            op_type: DrillingType::Dowel,
            face: DrillingFace::LeftEdge,
            x: 0.0,
            y: y_mid,
            x2: 0.0,
            y2: 0.0,
            diameter: 8.0,
            width: 0.0,
            depth: 24.0,
            label: tr("Kavela Ø8 (Sol Kenar)", "Dowel Ø8 (Left Edge)").into(),
        });
        ops.push(DrillingOperation {
            id: format!("{}_{}_hdr_0", cab.id, tag),
            op_type: DrillingType::Dowel,
            face: DrillingFace::RightEdge,
            x: rail_span,
            y: y_mid,
            x2: 0.0,
            y2: 0.0,
            diameter: 8.0,
            width: 0.0,
            depth: 24.0,
            label: tr("Kavela Ø8 (Sağ Kenar)", "Dowel Ø8 (Right Edge)").into(),
        });
    }
    ops
}

fn leg_style_spec(style: LegStyle) -> (&'static str, &'static str, &'static str, f32) {
    match style {
        LegStyle::ChromeRound => ("leg_chrome", "hw_ayak_krom", tr("Krom Yuvarlak Mobilya Ayağı", "Chrome Round Furniture Leg"), 85.0),
        LegStyle::MatteBlackSquare => ("leg_black", "hw_ayak_siyah", tr("Mat Siyah Kare Mobilya Ayağı", "Matte Black Square Furniture Leg"), 95.0),
        LegStyle::WoodTapered => ("leg_wood", "hw_ayak_ahsap", tr("Ahşap Konik Mobilya Ayağı", "Tapered Wood Furniture Leg"), 120.0),
        LegStyle::BrushedBrass => ("leg_brass", "hw_ayak_pirinc", tr("Fırçalı Pirinç Mobilya Ayağı", "Brushed Brass Furniture Leg"), 145.0),
    }
}

fn hood_finish_mat_id(finish: HoodFinish) -> &'static str {
    match finish {
        HoodFinish::Inox => "app_inox",
        HoodFinish::MatteBlack => "app_dark",
        HoodFinish::WhiteGlass => "app_white",
    }
}

fn handle_only_ops(cab: &CabinetModule, dw: f32, dh: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
        let hx = (dh - 55.0).max(40.0);
        let hy = (dw * 0.5).clamp(40.0, (dw - 40.0).max(40.0));
        if cab.handle_style == HandleStyle::Knob {
            ops.push(DrillingOperation {
                id: format!("{}_{}_hd1", cab.id, tag),
                op_type: DrillingType::Handle,
                face: DrillingFace::Top,
                x: hx,
                y: hy,
                x2: 0.0,
                y2: 0.0,
                diameter: 5.0,
                width: 0.0,
                depth: cab.board_thickness,
                label: tr("Kulp Ø5", "Handle Ø5").into(),
            });
        } else {
            let half_span = 80.0_f32.min((dw * 0.5 - 30.0).max(20.0));
            ops.push(DrillingOperation {
                id: format!("{}_{}_hd1", cab.id, tag),
                op_type: DrillingType::Handle,
                face: DrillingFace::Top,
                x: hx,
                y: (hy - half_span).max(20.0),
                x2: 0.0,
                y2: 0.0,
                diameter: 5.0,
                width: 0.0,
                depth: cab.board_thickness,
                label: tr("Kulp Ø5", "Handle Ø5").into(),
            });
            ops.push(DrillingOperation {
                id: format!("{}_{}_hd2", cab.id, tag),
                op_type: DrillingType::Handle,
                face: DrillingFace::Top,
                x: hx,
                y: (hy + half_span).min((dw - 20.0).max(20.0)),
                x2: 0.0,
                y2: 0.0,
                diameter: 5.0,
                width: 0.0,
                depth: cab.board_thickness,
                label: tr("Kulp Ø5", "Handle Ø5").into(),
            });
        }
    }
    ops
}

fn door_ops(cab: &CabinetModule, dw: f32, dh: f32, tag: &str) -> Vec<DrillingOperation> {
    let mut ops = Vec::new();
    if cab.door_style == DoorStyle::Sliding || cab.door_swing == DoorSwing::Sliding {
        return ops;
    }
    // Local CutPart convention: X ∈ [0..dh] (cut_length), Y ∈ [0..dw] (cut_width)
    let hp = profile_for(cab.hardware_brand);
    let cup_y = hp.hinge_cup_setback_mm;
    let screw_half = hp.hinge_screw_spacing_mm * 0.5;
    let screw_y = cup_y + hp.hinge_screw_offset_mm;
    let hinges = if dh >= 1500.0 { 4 } else if dh >= 1000.0 { 3 } else { 2 };
    let em = (dh * 0.18).clamp(55.0, 100.0);
    for i in 0..hinges {
        let hx = em + if hinges > 1 { i as f32 * (dh - 2.0 * em) / (hinges - 1) as f32 } else { 0.0 };
        ops.push(DrillingOperation { id: format!("{}_{}_h{}", cab.id, tag, i), op_type: DrillingType::HingeCup, face: DrillingFace::Top, x: hx, y: cup_y, x2: 0.0, y2: 0.0, diameter: 35.0, width: 0.0, depth: 13.0, label: tr("Tas Menteşe Ø35", "Hinge Cup Ø35").into() });
        ops.push(DrillingOperation { id: format!("{}_{}_hs1_{}", cab.id, tag, i), op_type: DrillingType::HingeScrew, face: DrillingFace::Top, x: (hx - screw_half).max(10.0), y: screw_y, x2: 0.0, y2: 0.0, diameter: 3.0, width: 0.0, depth: 10.0, label: tr("Vida Ø3", "Screw Ø3").into() });
        ops.push(DrillingOperation { id: format!("{}_{}_hs2_{}", cab.id, tag, i), op_type: DrillingType::HingeScrew, face: DrillingFace::Top, x: (hx + screw_half).min((dh - 10.0).max(10.0)), y: screw_y, x2: 0.0, y2: 0.0, diameter: 3.0, width: 0.0, depth: 10.0, label: tr("Vida Ø3", "Screw Ø3").into() });
    }
    if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
        let hx = if cab.category.is_wall_hung() || cab.category == CabinetCategory::TopBridgeCabinet { 80.0 } else { (dh - 220.0).max(80.0) };
        let hy = (dw - 45.0).max(40.0);
        ops.push(DrillingOperation { id: format!("{}_{}_hd1", cab.id, tag), op_type: DrillingType::Handle, face: DrillingFace::Top, x: hx, y: hy, x2: 0.0, y2: 0.0, diameter: 5.0, width: 0.0, depth: cab.board_thickness, label: tr("Kulp Ø5", "Handle Ø5").into() });
        if cab.handle_style != HandleStyle::Knob {
            ops.push(DrillingOperation { id: format!("{}_{}_hd2", cab.id, tag), op_type: DrillingType::Handle, face: DrillingFace::Top, x: (hx + 160.0).min((dh - 40.0).max(40.0)), y: hy, x2: 0.0, y2: 0.0, diameter: 5.0, width: 0.0, depth: cab.board_thickness, label: tr("Kulp Ø5", "Handle Ø5").into() });
        }
    }
    ops
}

pub fn generate_cabinet_parts(
    cab: &CabinetModule,
    materials: &[MaterialItem],
    hw_catalog: &[HardwareItem],
    mod_idx: usize,
    design_opt: Option<&RoomDesign>,
) -> (Vec<CutPart>, Vec<HardwareReq>, Vec<Part3DBox>, Vec<CabinetNotch>) {
    let notches = design_opt.map(|d| compute_cabinet_notches(cab, d)).unwrap_or_default();
    let notch_note = if notches.is_empty() {
        String::new()
    } else if is_en() {
        format!("Column Notch: {} ({:.0}x{:.0}mm)", notches[0].structure_name, notches[0].notch_w, notches[0].notch_d)
    } else {
        format!("Kolon Kertmesi: {} ({:.0}x{:.0}mm)", notches[0].structure_name, notches[0].notch_w, notches[0].notch_d)
    };

    let body_mat = find_mat(materials, &cab.body_material_id);
    let front_mat = find_mat(materials, &cab.front_material_id);
    let back_mat = find_mat(materials, &cab.back_material_id);
    let bm_id = body_mat.map(|m| m.id.as_str()).unwrap_or("mat_beyaz_sunta");
    let bm_nm = body_mat.map(|m| m.name.as_str()).unwrap_or(tr("18mm Suntalam", "18mm Melamine Chipboard"));
    let fm_id = front_mat.map(|m| m.id.as_str()).unwrap_or(bm_id);
    let fm_nm = front_mat.map(|m| m.name.as_str()).unwrap_or(bm_nm);
    let km_id = back_mat.map(|m| m.id.as_str()).unwrap_or("mat_arkalik_8");
    let km_nm = back_mat.map(|m| m.name.as_str()).unwrap_or(tr("8mm Arkalık", "8mm Back Panel"));

    let t = if cab.board_thickness > 4.0 { cab.board_thickness } else { 18.0 };
    let bt = if cab.back_thickness > 2.0 { cab.back_thickness } else { 8.0 };
    let box_h = (cab.height - cab.plinth_height).max(150.0);
    let inner_w = (cab.width - 2.0 * t).max(40.0);
    let body_d = cab.depth;
    let bgrain = if body_mat.map(|m| m.has_grain).unwrap_or(false) { GrainDirection::Length } else { GrainDirection::None };
    let fgrain = if front_mat.map(|m| m.has_grain).unwrap_or(false) { GrainDirection::Length } else { GrainDirection::None };

    let bfront = EdgeBandingSpec { top: cab.body_band_thickness, bottom: 0.0, left: 0.0, right: 0.0 };
    let fall = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: cab.front_band_thickness, right: cab.front_band_thickness };
    let noband = EdgeBandingSpec::default();

    let mut parts = Vec::new();
    let mut hw = Vec::new();
    let mut boxes = Vec::new();
    let mut pno = 1usize;
    let hp = profile_for(cab.hardware_brand);
    let is_gola = cab.handle_style == HandleStyle::Gola || cab.door_profile == DoorProfile::Gola;
    let gola_base_tall = is_gola
        && !cab.category.is_wall_hung()
        && !matches!(
            cab.category,
            CabinetCategory::TopBridgeCabinet | CabinetCategory::FillerStrip
        );

    let mut push_part = |name: &str, mid: &str, mnm: &str, thick: f32, nl: f32, nw: f32, qty: usize, grain: GrainDirection, band: EdgeBandingSpec, mut ops: Vec<DrillingOperation>, notes: &str, mut contour: Vec<Point2D>| {
        let code = format!("M{}-P{}", mod_idx + 1, pno);
        pno += 1;
        let cl = ((nl - band.left - band.right).max(20.0) * 10.0).round() / 10.0;
        let cw = ((nw - band.top - band.bottom).max(20.0) * 10.0).round() / 10.0;
        // Clamp every CNC op & contour vertex strictly inside [0..cut_length] × [0..cut_width]
        for op in &mut ops {
            op.x = op.x.clamp(0.0, cl);
            op.y = op.y.clamp(0.0, cw);
            if op.op_type == DrillingType::Groove {
                op.x2 = op.x2.clamp(0.0, cl);
                op.y2 = op.y2.clamp(0.0, cw);
            }
        }
        for pt in &mut contour {
            pt.x = pt.x.clamp(0.0, cl);
            pt.y = pt.y.clamp(0.0, cw);
        }
        // Tag matching door & drawer-front panels with a shared grain_group when front material has grain
        let is_front_panel = fgrain != GrainDirection::None
            && mid == fm_id
            && grain == fgrain
            && !name.contains("Raf")
            && !name.contains("Shelf")
            && (name.contains("Kapak")
                || name.contains("Kapağı")
                || name.contains("Door")
                || name.contains("Çekmece Klapa")
                || name.contains("Drawer Front"));
        let grain_group = if is_front_panel {
            Some(format!("{}_fronts", cab.id))
        } else {
            None
        };
        parts.push(CutPart {
            id: format!("{}_{}", cab.id, code),
            code,
            module_id: cab.id.clone(),
            module_name: cab.name.clone(),
            name: name.to_string(),
            material_id: mid.to_string(),
            material_name: mnm.to_string(),
            thickness: thick,
            net_length: (nl * 10.0).round() / 10.0,
            net_width: (nw * 10.0).round() / 10.0,
            cut_length: cl,
            cut_width: cw,
            quantity: qty,
            grain,
            grain_group,
            edge_banding: band,
            edge_band_id: cab.edge_band_id.clone(),
            ops,
            contour,
            is_custom_solid: false,
            notes: notes.to_string(),
        });
    };

    let mut add_hw = |id: &str, fallback_name: &str, unit: &str, qty: f32, fallback_price: f32| {
        if qty <= 0.0 { return; }
        let loc_unit = |u: &str| -> String {
            if is_en() {
                match u {
                    "adet" => "pcs".to_string(),
                    "takim" => "set".to_string(),
                    "metre" => "m".to_string(),
                    other => other.to_string(),
                }
            } else {
                u.to_string()
            }
        };
        if let Some(found) = hw_catalog.iter().find(|h| h.id == id) {
            let name = if is_en() && !fallback_name.is_empty() {
                fallback_name.to_string()
            } else {
                found.name.clone()
            };
            hw.push(HardwareReq { hardware_id: found.id.clone(), name, unit: loc_unit(&found.unit), quantity: qty, unit_price: found.sale_price });
        } else {
            hw.push(HardwareReq { hardware_id: id.to_string(), name: fallback_name.to_string(), unit: loc_unit(unit), quantity: qty, unit_price: fallback_price });
        }
    };

    let rect_box = |w: f32, h: f32, d: f32, cx: f32, cy: f32, cz: f32, mid: &str, role: Part3DRole| Part3DBox {
        w, h, d, cx, cy, cz, material_id: mid.to_string(), role, door_swing: DoorSwing::Double,
        hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: Vec::new(), poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
    };

    // FILLER STRIP / STRUCTURAL SIDE DIVIDER / BOXED PILLAR
    if cab.category == CabinetCategory::FillerStrip {
        let fc = cab.floor_clearance_mm.clamp(0.0, 50.0);
        let eff_y0 = cab.plinth_height + fc;
        let eff_h = (box_h - fc).max(80.0);
        let eff_cy = eff_y0 + eff_h * 0.5;
        let fc_note = if fc > 0.1 {
            if is_en() {
                format!("Floor clearance {:.0}mm", fc)
            } else {
                format!("Zemin payı {:.0}mm", fc)
            }
        } else {
            String::new()
        };
        match cab.divider_mode {
            DividerMode::FrontStrip => {
                push_part(tr("Kör Parça Ön Yüz", "Filler Strip Front"), fm_id, fm_nm, t, eff_h, cab.width, 1, fgrain, fall, vec![], &fc_note, vec![]);
                boxes.push(rect_box(cab.width, eff_h, t, cab.width * 0.5, eff_cy, body_d - t * 0.5, fm_id, Part3DRole::Body));
            }
            DividerMode::FullDepthPanel => {
                let panel_t = cab.width.clamp(12.0, t * 2.0);
                push_part(
                    tr("Tam Derinlik Ara Dikme", "Full-Depth Divider Panel"),
                    fm_id,
                    fm_nm,
                    t,
                    eff_h,
                    body_d,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    if fc_note.is_empty() { tr("Tam derinlik bölme dikmesi", "Full-depth divider panel") } else { &fc_note },
                    vec![],
                );
                boxes.push(rect_box(panel_t, eff_h, body_d, cab.width * 0.5, eff_cy, body_d * 0.5, fm_id, Part3DRole::EndPanel));
            }
            DividerMode::Doubled36Panel => {
                let strip_d = cab.divider_inner_strip_mm.clamp(80.0, body_d);
                push_part(
                    tr("Ana Yan Dikme (Dış)", "Main Side Divider (Outer)"),
                    fm_id,
                    fm_nm,
                    t,
                    eff_h,
                    body_d,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    if fc_note.is_empty() { tr("36mm çift katmanlı yan dikme — ana parça", "36mm doubled divider — main panel") } else { &fc_note },
                    vec![],
                );
                push_part(
                    tr("Kalınlaştırma Yan Dikme (İç Ön)", "Thickening Side Strip (Inner Front)"),
                    fm_id,
                    fm_nm,
                    t,
                    eff_h,
                    strip_d,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    tr("36mm çift katmanlı yan dikme — ön kalınlaştırma", "36mm doubled divider — front thickening strip"),
                    vec![],
                );
                let half_w = (cab.width * 0.5).max(t * 0.5);
                boxes.push(rect_box(t.min(half_w), eff_h, body_d, t.min(half_w) * 0.5, eff_cy, body_d * 0.5, fm_id, Part3DRole::EndPanel));
                boxes.push(rect_box(t.min(half_w), eff_h, strip_d, cab.width - t.min(half_w) * 0.5, eff_cy, body_d - strip_d * 0.5, fm_id, Part3DRole::EndPanel));
            }
            DividerMode::ClosedPillar => {
                let pw = cab.width.max(2.0 * t + 10.0);
                let inner_pw = (pw - 2.0 * t).max(20.0);
                let rail_d = (body_d - t).max(40.0);
                let side_band = EdgeBandingSpec {
                    top: cab.front_band_thickness,
                    bottom: cab.front_band_thickness,
                    left: 0.0,
                    right: cab.front_band_thickness,
                };
                push_part(
                    tr("Sütun Yan Paneli", "Pillar Side Panel"),
                    fm_id,
                    fm_nm,
                    t,
                    eff_h,
                    body_d,
                    2,
                    fgrain,
                    side_band,
                    vec![],
                    tr("Kapaksız dekoratif sütun yanları", "Closed decorative pillar sides"),
                    vec![],
                );
                push_part(
                    tr("Sütun Ön Kapama", "Pillar Front Face"),
                    fm_id,
                    fm_nm,
                    t,
                    eff_h,
                    pw,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    tr("Kapaksız dekoratif sütun ön yüzü", "Closed decorative pillar front face"),
                    vec![],
                );
                push_part(
                    tr("Sütun Alt/Üst İç Kayıt", "Pillar Top/Bottom Internal Brace"),
                    bm_id,
                    bm_nm,
                    t,
                    rail_d,
                    inner_pw,
                    2,
                    bgrain,
                    noband,
                    vec![],
                    "",
                    vec![],
                );
                boxes.push(rect_box(t, eff_h, body_d, t * 0.5, eff_cy, body_d * 0.5, fm_id, Part3DRole::EndPanel));
                boxes.push(rect_box(t, eff_h, body_d, pw - t * 0.5, eff_cy, body_d * 0.5, fm_id, Part3DRole::EndPanel));
                boxes.push(rect_box(pw, eff_h, t, pw * 0.5, eff_cy, body_d - t * 0.5, fm_id, Part3DRole::EndPanel));
                boxes.push(rect_box(inner_pw, t, rail_d, pw * 0.5, eff_y0 + t * 0.5, rail_d * 0.5, bm_id, Part3DRole::Body));
                boxes.push(rect_box(inner_pw, t, rail_d, pw * 0.5, eff_y0 + eff_h - t * 0.5, rail_d * 0.5, bm_id, Part3DRole::Body));
            }
        }
        return (parts, hw, boxes, notches);
    }

    // PARAMETRIC ARBITRARY-ANGLE CORNER (CornerLBase, CornerLWall, CornerWardrobe)
    // Supports ALL interior angles 45°..=175° (6-point mitered bi-fold OR 5-point diagonal front)!
    if cab.category.is_l_corner() {
        let cg = corner_local_geometry(cab);
        let wa = cg.eff_wa;
        let wb = cg.eff_wb;
        let da = cg.da;
        let db = cg.db;
        let theta = cg.angle_deg.to_radians();
        let cs = theta.cos();
        let sn = theta.sin().max(1e-4);

        let rot_box = |w: f32, h: f32, d: f32, cx: f32, cy: f32, cz: f32, rot_y_deg: f32, mid: &str, role: Part3DRole| Part3DBox {
            rot_y_deg,
            ..rect_box(w, h, d, cx, cy, cz, mid, role)
        };

        // Shift polygon into positive [0..cut_l] x [0..cut_w] CNC bounding box
        let normalize_contour = |poly: &[Point2D]| -> (f32, f32, Vec<Point2D>) {
            let mut min_x = f32::MAX;
            let mut max_x = f32::MIN;
            let mut min_y = f32::MAX;
            let mut max_y = f32::MIN;
            for p in poly {
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y);
                max_y = max_y.max(p.y);
            }
            let span_x = (max_x - min_x).max(60.0);
            let span_y = (max_y - min_y).max(60.0);
            let shifted = poly
                .iter()
                .map(|p| Point2D { x: p.x - min_x, y: p.y - min_y })
                .collect();
            (span_x, span_y, shifted)
        };

        let angle_note = if cg.is_diagonal {
            if is_en() {
                format!("{:.0}° Diagonal-Front Corner CNC contour", cg.angle_deg)
            } else {
                format!("{:.0}° Çapraz Ön Köşe CNC kontur", cg.angle_deg)
            }
        } else if is_en() {
            format!("{:.0}° L-Corner CNC contour", cg.angle_deg)
        } else {
            format!("{:.0}° L-Köşe CNC kontur", cg.angle_deg)
        };

        let (bot_l, bot_w, bot_contour) = normalize_contour(&cg.footprint_poly);
        let poly_mid = {
            let mut min_x = f32::MAX;
            let mut max_x = f32::MIN;
            let mut min_y = f32::MAX;
            let mut max_y = f32::MIN;
            for p in &cg.footprint_poly {
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y);
                max_y = max_y.max(p.y);
            }
            ((min_x + max_x) * 0.5, (min_y + max_y) * 0.5)
        };

        // 1. Bottom Panel
        push_part(tr("L-Köşe Alt Tabla", "L-Corner Bottom Panel"), bm_id, bm_nm, t, bot_l, bot_w, 1, bgrain, bfront, vec![], &angle_note, bot_contour.clone());
        boxes.push(Part3DBox {
            w: bot_l, h: t, d: bot_w, cx: poly_mid.0, cy: cab.plinth_height + t * 0.5, cz: poly_mid.1,
            material_id: bm_id.into(), role: Part3DRole::Body, door_swing: DoorSwing::Double,
            hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: cg.footprint_poly.clone(),
            poly_plane: 1, extrude_depth: t, poly_origin: [0.0, cab.plinth_height + t, 0.0], rot_y_deg: 0.0,
        });

        // Diagonal front vector (p4 -> p2) and outward normal (pointing away from p0 into room)
        let diag_dx = cg.p2.x - cg.p4.x;
        let diag_dy = cg.p2.y - cg.p4.y;
        let diag_len = diag_dx.hypot(diag_dy).max(120.0);
        let t_diag = Point2D { x: diag_dx / diag_len, y: diag_dy / diag_len };
        let n_diag = Point2D { x: -t_diag.y, y: t_diag.x };
        let rot_diag = segment_rot_y_deg(cg.p4, cg.p2);
        let rot_arm_b_back = segment_rot_y_deg(cg.p0, cg.p5);
        let rot_door_b = segment_rot_y_deg(cg.p4, cg.p3);
        let rot_side_l = segment_rot_y_deg(cg.p5, cg.p4);

        // 2. Top Panel or Connecting Stretchers
        let eff_corner_top = match cab.top_panel_mode {
            TopPanelMode::Auto => {
                if cab.category == CabinetCategory::CornerLBase {
                    TopPanelMode::Stretchers
                } else {
                    TopPanelMode::SolidTop
                }
            }
            other => other,
        };
        match eff_corner_top {
            TopPanelMode::Stretchers => {
                let str_w = 100.0_f32;
                let top_cy = cab.height - t * 0.5;
                // Back A stretcher along p0 -> p1
                let back_a_len = (wa - t).max(str_w);
                push_part(tr("L-Köşe Üst Kayıt (100mm)", "L-Corner Top Stretcher (100mm)"), bm_id, bm_nm, t, back_a_len, str_w, 1, bgrain, bfront, vec![], tr("100mm tezgah altı arka bağlantı kaydı A", "100mm under-counter rear stretcher A"), vec![]);
                boxes.push(rot_box(back_a_len, t, str_w, back_a_len * 0.5, top_cy, str_w * 0.5, 0.0, bm_id, Part3DRole::Body));

                // Back B stretcher along p0 -> p5 (starts past Back A cleanly)
                let back_b_start = (str_w / sn).min((wb - t - 80.0).max(0.0));
                let back_b_len = (wb - t - back_b_start).max(str_w);
                let bb_u_mid = back_b_start + back_b_len * 0.5;
                let bb_cx = cg.u_b.x * bb_u_mid + cg.n_b.x * (str_w * 0.5);
                let bb_cz = cg.u_b.y * bb_u_mid + cg.n_b.y * (str_w * 0.5);
                push_part(tr("L-Köşe Üst Kayıt (100mm)", "L-Corner Top Stretcher (100mm)"), bm_id, bm_nm, t, back_b_len, str_w, 1, bgrain, bfront, vec![], tr("100mm tezgah altı arka bağlantı kaydı B", "100mm under-counter rear stretcher B"), vec![]);
                boxes.push(rot_box(back_b_len, t, str_w, bb_cx, top_cy, bb_cz, rot_arm_b_back, bm_id, Part3DRole::Body));

                if cg.is_diagonal {
                    let fd_len = (diag_len - 2.0 * t).max(80.0);
                    let fd_cx = (cg.p4.x + cg.p2.x) * 0.5 - n_diag.x * (str_w * 0.5);
                    let fd_cz = (cg.p4.y + cg.p2.y) * 0.5 - n_diag.y * (str_w * 0.5);
                    push_part(tr("L-Köşe Üst Kayıt (100mm)", "L-Corner Top Stretcher (100mm)"), bm_id, bm_nm, t, fd_len, str_w, 1, bgrain, bfront, vec![], tr("100mm çapraz ön bağlantı kaydı", "100mm diagonal front stretcher"), vec![]);
                    boxes.push(rot_box(fd_len, t, str_w, fd_cx, top_cy, fd_cz, rot_diag, bm_id, Part3DRole::Body));
                } else {
                    let fa_x0 = (cg.t_miter - str_w).clamp(0.0, (wa - t - 40.0).max(0.0));
                    let front_a_len = (wa - t - fa_x0).max(40.0);
                    push_part(tr("L-Köşe Üst Kayıt (100mm)", "L-Corner Top Stretcher (100mm)"), bm_id, bm_nm, t, front_a_len, str_w, 1, bgrain, bfront, vec![], tr("100mm tezgah altı ön bağlantı kaydı A", "100mm under-counter front stretcher A"), vec![]);
                    boxes.push(rot_box(front_a_len, t, str_w, fa_x0 + front_a_len * 0.5, top_cy, (da - str_w * 0.5).max(str_w * 0.5), 0.0, bm_id, Part3DRole::Body));

                    let fb_u0 = cg.u_miter.clamp(0.0, (wb - t - 40.0).max(0.0));
                    let front_b_len = (wb - t - fb_u0).max(40.0);
                    let fb_u_mid = fb_u0 + front_b_len * 0.5;
                    let fb_n = (db - str_w * 0.5).max(str_w * 0.5);
                    let fb_cx = cg.u_b.x * fb_u_mid + cg.n_b.x * fb_n;
                    let fb_cz = cg.u_b.y * fb_u_mid + cg.n_b.y * fb_n;
                    push_part(tr("L-Köşe Üst Kayıt (100mm)", "L-Corner Top Stretcher (100mm)"), bm_id, bm_nm, t, front_b_len, str_w, 1, bgrain, bfront, vec![], tr("100mm tezgah altı ön bağlantı kaydı B", "100mm under-counter front stretcher B"), vec![]);
                    boxes.push(rot_box(front_b_len, t, str_w, fb_cx, top_cy, fb_cz, rot_door_b, bm_id, Part3DRole::Body));
                }
            }
            TopPanelMode::SolidTop | TopPanelMode::Auto => {
                push_part(tr("L-Köşe Üst Tabla", "L-Corner Top Panel"), bm_id, bm_nm, t, bot_l, bot_w, 1, bgrain, bfront, vec![], &angle_note, bot_contour.clone());
                boxes.push(Part3DBox {
                    w: bot_l, h: t, d: bot_w, cx: poly_mid.0, cy: cab.height - t * 0.5, cz: poly_mid.1,
                    material_id: bm_id.into(), role: Part3DRole::Body, door_swing: DoorSwing::Double,
                    hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: cg.footprint_poly.clone(),
                    poly_plane: 1, extrude_depth: t, poly_origin: [0.0, cab.height, 0.0], rot_y_deg: 0.0,
                });
            }
            TopPanelMode::Open => {}
        }

        // 3. Outer Side Panels: SideRight (p1 -> p2, rot 0) & SideLeft (p5 -> p4, rot_side_l)
        let box_cy = cab.plinth_height + box_h * 0.5;
        push_part(tr("L-Köşe Sağ Yan Dikme", "L-Corner Right Side"), bm_id, bm_nm, t, box_h, da, 1, bgrain, bfront, side_ops(cab, box_h, da, "cR"), "", vec![]);
        push_part(tr("L-Köşe Sol Yan Dikme", "L-Corner Left Side"), bm_id, bm_nm, t, box_h, db, 1, bgrain, bfront, side_ops(cab, box_h, db, "cL"), "", vec![]);
        boxes.push(rot_box(t, box_h, da, wa - t * 0.5, box_cy, da * 0.5, 0.0, bm_id, Part3DRole::SideRight));
        let sl_cx = cg.p5.x + cg.n_b.x * (db * 0.5) - cg.u_b.x * (t * 0.5);
        let sl_cz = cg.p5.y + cg.n_b.y * (db * 0.5) - cg.u_b.y * (t * 0.5);
        boxes.push(rot_box(db, box_h, t, sl_cx, box_cy, sl_cz, rot_side_l, bm_id, Part3DRole::SideLeft));

        // 4. Back Panels A (p0 -> p1) & B (p0 -> p5)
        if cab.back_type != BackType::None {
            let back_a_w = (wa - t).max(100.0);
            let back_b_w = (wb - t).max(100.0);
            push_part(tr("L-Köşe Arkalık A", "L-Corner Back Panel A"), km_id, km_nm, bt, box_h, back_a_w, 1, GrainDirection::None, noband, vec![], "", vec![]);
            push_part(tr("L-Köşe Arkalık B", "L-Corner Back Panel B"), km_id, km_nm, bt, box_h, back_b_w, 1, GrainDirection::None, noband, vec![], "", vec![]);
            boxes.push(rot_box(back_a_w, box_h, bt, back_a_w * 0.5, box_cy, bt * 0.5, 0.0, km_id, Part3DRole::Back));
            let bk_b_cx = cg.u_b.x * (back_b_w * 0.5) + cg.n_b.x * (bt * 0.5);
            let bk_b_cz = cg.u_b.y * (back_b_w * 0.5) + cg.n_b.y * (bt * 0.5);
            boxes.push(rot_box(back_b_w, box_h, bt, bk_b_cx, box_cy, bk_b_cz, rot_arm_b_back, km_id, Part3DRole::Back));
        }

        // 5. Plinth Board / Continuous Plinth / Visible Legs
        if cab.plinth_height > 0.0 {
            let pb = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: 0.0, right: 0.0 };
            match cab.base_support {
                BaseSupportMode::PlinthBoard => {
                    if cg.is_diagonal {
                        let p_len = (diag_len - 30.0).max(120.0);
                        let p_cx = (cg.p4.x + cg.p2.x) * 0.5 - n_diag.x * 45.0;
                        let p_cz = (cg.p4.y + cg.p2.y) * 0.5 - n_diag.y * 45.0;
                        push_part(tr("L-Köşe Çapraz Ön Baza", "L-Corner Diagonal Front Plinth"), fm_id, fm_nm, t, p_len, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
                        boxes.push(rot_box(p_len, cab.plinth_height, t, p_cx, cab.plinth_height * 0.5, p_cz, rot_diag, fm_id, Part3DRole::Plinth));
                    } else {
                        let da_rec = (da - 45.0).max(40.0);
                        let db_rec = (db - 45.0).max(40.0);
                        let t_rec = ((db_rec + da_rec * cs) / sn).clamp(0.0, (wa - 120.0).max(0.0));
                        let u_rec = ((da_rec + db_rec * cs) / sn).clamp(0.0, (wb - 120.0).max(0.0));
                        let pa_w = (wa - t_rec).max(120.0);
                        let pb_w = (wb - u_rec).max(120.0);
                        push_part(tr("L-Köşe Ön Baza A", "L-Corner Front Plinth A"), fm_id, fm_nm, t, pa_w, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
                        push_part(tr("L-Köşe Ön Baza B", "L-Corner Front Plinth B"), fm_id, fm_nm, t, pb_w, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
                        boxes.push(rot_box(pa_w, cab.plinth_height, t, wa - pa_w * 0.5, cab.plinth_height * 0.5, da_rec, 0.0, fm_id, Part3DRole::Plinth));
                        let pb_u_mid = wb - pb_w * 0.5;
                        let pb_cx = cg.u_b.x * pb_u_mid + cg.n_b.x * db_rec;
                        let pb_cz = cg.u_b.y * pb_u_mid + cg.n_b.y * db_rec;
                        boxes.push(rot_box(pb_w, cab.plinth_height, t, pb_cx, cab.plinth_height * 0.5, pb_cz, rot_door_b, fm_id, Part3DRole::Plinth));
                    }
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", 6.0, 25.0);
                }
                BaseSupportMode::ContinuousPlinth => {
                    if cg.is_diagonal {
                        let p_len = (diag_len - 30.0).max(120.0);
                        push_part(tr("L-Köşe Çapraz Ön Baza (Birleşik Sıra)", "L-Corner Diagonal Plinth (Continuous Run)"), fm_id, fm_nm, t, p_len, cab.plinth_height, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                    } else {
                        let da_rec = (da - 45.0).max(40.0);
                        let db_rec = (db - 45.0).max(40.0);
                        let t_rec = ((db_rec + da_rec * cs) / sn).clamp(0.0, (wa - 120.0).max(0.0));
                        let u_rec = ((da_rec + db_rec * cs) / sn).clamp(0.0, (wb - 120.0).max(0.0));
                        let pa_w = (wa - t_rec).max(120.0);
                        let pb_w = (wb - u_rec).max(120.0);
                        push_part(tr("L-Köşe Ön Baza A (Birleşik Sıra)", "L-Corner Front Plinth A (Continuous Run)"), fm_id, fm_nm, t, pa_w, cab.plinth_height, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                        push_part(tr("L-Köşe Ön Baza B (Birleşik Sıra)", "L-Corner Front Plinth B (Continuous Run)"), fm_id, fm_nm, t, pb_w, cab.plinth_height, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                    }
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", 6.0, 25.0);
                }
                BaseSupportMode::VisibleLegs => {
                    let (lmat, lhw_id, lhw_name, lhw_price) = leg_style_spec(cab.leg_style);
                    let bx = cg.u_a.x + cg.u_b.x;
                    let by = cg.u_a.y + cg.u_b.y;
                    let blen = bx.hypot(by).max(1e-3);
                    let bis = Point2D { x: bx / blen, y: by / blen };
                    let half_sin = (theta * 0.5).sin().max(0.25);
                    let d_apex = (50.0 / half_sin).clamp(50.0, 120.0);
                    let front_leg = if cg.is_diagonal {
                        Point2D {
                            x: (cg.p2.x + cg.p4.x) * 0.5 - n_diag.x * 55.0,
                            y: (cg.p2.y + cg.p4.y) * 0.5 - n_diag.y * 55.0,
                        }
                    } else {
                        let d_in = (50.0 / half_sin).clamp(45.0, 95.0);
                        Point2D {
                            x: cg.p3.x - bis.x * d_in,
                            y: cg.p3.y - bis.y * d_in,
                        }
                    };
                    let leg_pts = [
                        Point2D { x: cg.p0.x + bis.x * d_apex, y: cg.p0.y + bis.y * d_apex },
                        Point2D { x: cg.p1.x - cg.u_a.x * 50.0 + cg.n_a.x * 50.0, y: cg.p1.y - cg.u_a.y * 50.0 + cg.n_a.y * 50.0 },
                        Point2D { x: cg.p2.x - cg.u_a.x * 50.0 - cg.n_a.x * 50.0, y: cg.p2.y - cg.u_a.y * 50.0 - cg.n_a.y * 50.0 },
                        front_leg,
                        Point2D { x: cg.p4.x - cg.u_b.x * 50.0 - cg.n_b.x * 50.0, y: cg.p4.y - cg.u_b.y * 50.0 - cg.n_b.y * 50.0 },
                        Point2D { x: cg.p5.x - cg.u_b.x * 50.0 + cg.n_b.x * 50.0, y: cg.p5.y - cg.u_b.y * 50.0 + cg.n_b.y * 50.0 },
                    ];
                    for lp in leg_pts {
                        boxes.push(rect_box(34.0, cab.plinth_height, 34.0, lp.x, cab.plinth_height * 0.5, lp.y, lmat, Part3DRole::Leg));
                    }
                    add_hw(lhw_id, lhw_name, "adet", 6.0, lhw_price);
                }
                BaseSupportMode::None => {}
            }
        }

        // 6. Parametric Corner Shelves (for ALL is_l_corner() categories when shelf_count > 0)
        if cab.shelf_count > 0 {
            let inner_h = (box_h - 2.0 * t).max(120.0);
            let (sh_l, sh_w, sh_contour) = normalize_contour(&cg.footprint_poly);
            let shelf_role = if matches!(cab.shelf_mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass) {
                Part3DRole::GlassShelf
            } else {
                Part3DRole::Shelf
            };
            let sh_t = if shelf_role == Part3DRole::GlassShelf { 6.0 } else { t };
            let (sh_mid, sh_mnm) = match cab.shelf_mode {
                ShelfMaterialMode::Front => (fm_id, fm_nm),
                ShelfMaterialMode::ClearGlass => ("glass_clear", tr("6mm Şeffaf Cam Raf", "6mm Clear Glass Shelf")),
                ShelfMaterialMode::SmokedGlass => ("glass_smoked", tr("6mm Füme Cam Raf", "6mm Smoked Glass Shelf")),
                _ => (bm_id, bm_nm),
            };
            push_part(
                tr("L-Köşe Hareketli Raf", "L-Corner Adjustable Shelf"),
                sh_mid,
                sh_mnm,
                sh_t,
                sh_l,
                sh_w,
                cab.shelf_count as usize,
                if shelf_role == Part3DRole::GlassShelf { GrainDirection::None } else { bgrain },
                if shelf_role == Part3DRole::GlassShelf { noband } else { bfront },
                vec![],
                &angle_note,
                sh_contour,
            );
            let mut shelf_ys = Vec::new();
            if cab.category == CabinetCategory::CornerWardrobe && cab.has_hanging_rod {
                let top_shelf_y = cab.plinth_height + t + inner_h * 0.80;
                shelf_ys.push(top_shelf_y);
                let lower_cnt = cab.shelf_count - 1;
                for k in 1..=lower_cnt {
                    let sy = cab.plinth_height + t + (inner_h * 0.38) * (k as f32) / (lower_cnt as f32 + 0.5);
                    shelf_ys.push(sy);
                }
            } else {
                let step = inner_h / (cab.shelf_count as f32 + 1.0);
                for k in 1..=cab.shelf_count {
                    shelf_ys.push(cab.plinth_height + t + step * k as f32);
                }
            }
            for sy in shelf_ys {
                boxes.push(Part3DBox {
                    w: sh_l, h: sh_t, d: sh_w, cx: poly_mid.0, cy: sy, cz: poly_mid.1,
                    material_id: sh_mid.into(), role: shelf_role,
                    door_swing: DoorSwing::Double, hinge_pivot: [0.0; 3],
                    appliance: ApplianceType::None, poly: cg.footprint_poly.clone(),
                    poly_plane: 1, extrude_depth: sh_t, poly_origin: [0.0, sy + sh_t * 0.5, 0.0], rot_y_deg: 0.0,
                });
            }
            add_hw("hw_raf_pimi", tr("Metal Raf Pimi", "Metal Shelf Pin"), "adet", (cab.shelf_count * 6) as f32, 4.0);
        }

        // 7. CornerWardrobe Hanging Rods (Arm A & angled Arm B)
        if cab.has_hanging_rod && cab.category == CabinetCategory::CornerWardrobe {
            let inner_h = (box_h - 2.0 * t).max(120.0);
            let rod_y = cab.plinth_height + t + inner_h * 0.74;
            let rod_a_start = (cg.t_miter.max(0.0) * 0.5).clamp(da * 0.30, (wa - t - 216.0).max(da * 0.30));
            let rod_a_len = (wa - t - 16.0 - rod_a_start).max(180.0);
            boxes.push(rot_box(rod_a_len, 24.0, 24.0, rod_a_start + rod_a_len * 0.5, rod_y, da * 0.52, 0.0, "metal_chrome", Part3DRole::Rod));

            let rod_b_start = (cg.u_miter.max(0.0) * 0.5).clamp(db * 0.30, (wb - t - 216.0).max(db * 0.30));
            let rod_b_len = (wb - t - 16.0 - rod_b_start).max(180.0);
            let rb_u_mid = rod_b_start + rod_b_len * 0.5;
            let rb_cx = cg.u_b.x * rb_u_mid + cg.n_b.x * (db * 0.52);
            let rb_cz = cg.u_b.y * rb_u_mid + cg.n_b.y * (db * 0.52);
            boxes.push(rot_box(rod_b_len, 24.0, 24.0, rb_cx, rod_y, rb_cz, rot_arm_b_back, "metal_chrome", Part3DRole::Rod));
            add_hw("hw_aski_borusu", tr("Krom Askı Borusu", "Chrome Hanging Rod"), "metre", (rod_a_len + rod_b_len) / 1000.0, 180.0);
        }

        // 8. Doors (5-point Diagonal Front OR 6-point Mitered Bi-Fold at ANY angle 45°..175°)
        let gap = cab.door_gap.max(2.0);
        let dh = (box_h - 2.0 * gap).max(120.0);
        let door_role = if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door };
        let front_off = t * 0.5 + 2.0;
        let hinges_per_door = if dh >= 1500.0 { 4 } else if dh >= 1000.0 { 3 } else { 2 };

        if cg.is_diagonal {
            let dcnt = cab.door_count.clamp(1, 2);
            if dcnt == 1 {
                let dw = (diag_len - 2.0 * gap).max(120.0);
                let swing = if cab.door_swing == DoorSwing::Right { DoorSwing::Right } else { DoorSwing::Left };
                let mid_s = diag_len * 0.5;
                let hinge_s = if swing == DoorSwing::Right { diag_len - gap } else { gap };
                let cx = cg.p4.x + t_diag.x * mid_s + n_diag.x * front_off;
                let cz = cg.p4.y + t_diag.y * mid_s + n_diag.y * front_off;
                let hx = cg.p4.x + t_diag.x * hinge_s + n_diag.x * front_off;
                let hz = cg.p4.y + t_diag.y * hinge_s + n_diag.y * front_off;
                push_part(tr("Çapraz Köşe Kapak", "Diagonal Corner Door"), fm_id, fm_nm, t, dh, dw, 1, fgrain, fall, door_ops(cab, dw, dh, "cD"), tr("Çapraz ön köşe kapağı", "Diagonal front corner door"), vec![]);
                boxes.push(Part3DBox {
                    w: dw, h: dh, d: t, cx, cy: box_cy, cz,
                    material_id: fm_id.into(), role: door_role, door_swing: swing,
                    hinge_pivot: [hx, box_cy, hz], appliance: ApplianceType::None,
                    poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: rot_diag,
                });
            } else {
                let dw = ((diag_len - 3.0 * gap) * 0.5).max(110.0);
                for (idx, (tag, label, swing, s_mid, s_hinge)) in [
                    ("cDL", tr("Çapraz Köşe Kapak Sol", "Diagonal Corner Door Left"), DoorSwing::Left, gap + dw * 0.5, gap),
                    ("cDR", tr("Çapraz Köşe Kapak Sağ", "Diagonal Corner Door Right"), DoorSwing::Right, diag_len - gap - dw * 0.5, diag_len - gap),
                ]
                .into_iter()
                .enumerate()
                {
                    let _ = idx;
                    let cx = cg.p4.x + t_diag.x * s_mid + n_diag.x * front_off;
                    let cz = cg.p4.y + t_diag.y * s_mid + n_diag.y * front_off;
                    let hx = cg.p4.x + t_diag.x * s_hinge + n_diag.x * front_off;
                    let hz = cg.p4.y + t_diag.y * s_hinge + n_diag.y * front_off;
                    push_part(label, fm_id, fm_nm, t, dh, dw, 1, fgrain, fall, door_ops(cab, dw, dh, tag), tr("Çapraz ön köşe kapağı", "Diagonal front corner door"), vec![]);
                    boxes.push(Part3DBox {
                        w: dw, h: dh, d: t, cx, cy: box_cy, cz,
                        material_id: fm_id.into(), role: door_role, door_swing: swing,
                        hinge_pivot: [hx, box_cy, hz], appliance: ApplianceType::None,
                        poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: rot_diag,
                    });
                }
            }
            add_hw("hw_mentese_acili", tr("135° / Açılı Köşe Menteşe", "135° / Angled Corner Hinge"), "adet", (dcnt * hinges_per_door) as f32, 125.0);
            add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", 12.0, 12.0);
            if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", dcnt as f32, 110.0);
            }
        } else {
            let dwa = (wa - cg.t_miter - gap * 2.0).max(120.0);
            let dwb = (wb - cg.u_miter - gap * 2.0).max(120.0);
            push_part(tr("Köşe Kapak A", "Corner Door A"), fm_id, fm_nm, t, dh, dwa, 1, fgrain, fall, door_ops(cab, dwa, dh, "cA"), "", vec![]);
            push_part(tr("Köşe Kapak B", "Corner Door B"), fm_id, fm_nm, t, dh, dwb, 1, fgrain, fall, door_ops(cab, dwb, dh, "cB"), "", vec![]);

            // Door A (p3 -> p2, rot_y_deg = 0.0, outward normal = +n_a, hinged at p2)
            let da_cx = wa - gap - dwa * 0.5;
            let da_cz = da + front_off;
            boxes.push(Part3DBox {
                w: dwa, h: dh, d: t, cx: da_cx, cy: box_cy, cz: da_cz,
                material_id: fm_id.into(), role: door_role, door_swing: DoorSwing::Right,
                hinge_pivot: [wa - gap, box_cy, da_cz], appliance: ApplianceType::None,
                poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
            });

            // Door B (p4 -> p3, rot_y_deg = rot_door_b so local +Z faces outward along +n_b, hinged at p4)
            let db_u_mid = wb - gap - dwb * 0.5;
            let db_n_off = db + front_off;
            let db_cx = cg.u_b.x * db_u_mid + cg.n_b.x * db_n_off;
            let db_cz = cg.u_b.y * db_u_mid + cg.n_b.y * db_n_off;
            let db_hx = cg.u_b.x * (wb - gap) + cg.n_b.x * db_n_off;
            let db_hz = cg.u_b.y * (wb - gap) + cg.n_b.y * db_n_off;
            boxes.push(Part3DBox {
                w: dwb, h: dh, d: t, cx: db_cx, cy: box_cy, cz: db_cz,
                material_id: fm_id.into(), role: door_role, door_swing: DoorSwing::Left,
                hinge_pivot: [db_hx, box_cy, db_hz], appliance: ApplianceType::None,
                poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: rot_door_b,
            });

            let corner_hinges = (hinges_per_door * 2) as f32;
            if (cg.angle_deg - 90.0).abs() > 3.0 {
                add_hw("hw_mentese_acili", tr("135° / Açılı Köşe Menteşe", "135° / Angled Corner Hinge"), "adet", corner_hinges, 125.0);
            } else {
                add_hw("hw_mentese_kose_165", tr("Köşe / Katlanır Menteşe (165°)", "Corner / Bi-Fold Hinge (165°)"), "adet", corner_hinges, 110.0);
            }
            add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", 12.0, 12.0);
            if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", 2.0, 110.0);
            }
        }

        // 9. Optional Per-Module Crown & Light Rail
        if cab.crown_mode == TrimJoinMode::PerModule {
            let ch = cab.crown_height_mm.clamp(30.0, 120.0);
            if cg.is_diagonal {
                let cw = diag_len + 16.0;
                let cx = (cg.p4.x + cg.p2.x) * 0.5 + n_diag.x * 8.0;
                let cz = (cg.p4.y + cg.p2.y) * 0.5 + n_diag.y * 8.0;
                push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, cw, ch, 1, fgrain, fall, vec![], tr("Çapraz köşe üst taç", "Diagonal corner crown molding"), vec![]);
                boxes.push(rot_box(cw, ch, 38.0, cx, cab.height + ch * 0.5, cz, rot_diag, fm_id, Part3DRole::Crown));
            } else {
                let da_c = da + 8.0;
                let db_c = db + 8.0;
                let tc = ((db_c + da_c * cs) / sn - 19.0).clamp(0.0, wa);
                let uc = ((da_c + db_c * cs) / sn - 19.0).clamp(0.0, wb);
                let ca_w = (wa + 8.0 - tc).max(120.0);
                let cb_w = (wb + 8.0 - uc).max(120.0);
                push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, ca_w, ch, 1, fgrain, fall, vec![], tr("L-Köşe üst taç A", "L-Corner crown molding A"), vec![]);
                push_part(tr("Üst Taç Profili (Kol B)", "Top Crown Molding (Arm B)"), fm_id, fm_nm, t, cb_w, ch, 1, fgrain, fall, vec![], tr("L-Köşe üst taç B", "L-Corner crown molding B"), vec![]);
                boxes.push(rot_box(ca_w, ch, 38.0, wa + 8.0 - ca_w * 0.5, cab.height + ch * 0.5, da_c, 0.0, fm_id, Part3DRole::Crown));
                let cb_u_mid = wb + 8.0 - cb_w * 0.5;
                boxes.push(rot_box(cb_w, ch, 38.0, cg.u_b.x * cb_u_mid + cg.n_b.x * db_c, cab.height + ch * 0.5, cg.u_b.y * cb_u_mid + cg.n_b.y * db_c, rot_door_b, fm_id, Part3DRole::Crown));
            }
            add_hw("hw_tac_profili", tr("Üst Taç Profili Bağlantısı", "Crown Molding Mounting Kit"), "takim", 1.0, 65.0);
        }
        if cab.light_rail_mode == TrimJoinMode::PerModule {
            if cg.is_diagonal {
                let lw = diag_len + 8.0;
                let lx = (cg.p4.x + cg.p2.x) * 0.5 + n_diag.x * 4.0;
                let lz = (cg.p4.y + cg.p2.y) * 0.5 + n_diag.y * 4.0;
                push_part(tr("Alt Işık Bandı", "Under-Cabinet Light Rail"), fm_id, fm_nm, t, lw, 30.0, 1, fgrain, fall, vec![], tr("Çapraz köşe alt ışık bandı", "Diagonal corner light rail"), vec![]);
                boxes.push(rot_box(lw, 30.0, 24.0, lx, -15.0, lz, rot_diag, fm_id, Part3DRole::LightRail));
            } else {
                let da_l = da + 4.0;
                let db_l = db + 4.0;
                let tl = ((db_l + da_l * cs) / sn - 12.0).clamp(0.0, wa);
                let ul = ((da_l + db_l * cs) / sn - 12.0).clamp(0.0, wb);
                let la_w = (wa - tl).max(100.0);
                let lb_w = (wb - ul).max(100.0);
                push_part(tr("Alt Işık Bandı", "Under-Cabinet Light Rail"), fm_id, fm_nm, t, la_w, 30.0, 1, fgrain, fall, vec![], tr("L-Köşe alt ışık bandı A", "L-Corner light rail A"), vec![]);
                push_part(tr("Alt Işık Bandı (Kol B)", "Under-Cabinet Light Rail (Arm B)"), fm_id, fm_nm, t, lb_w, 30.0, 1, fgrain, fall, vec![], tr("L-Köşe alt ışık bandı B", "L-Corner light rail B"), vec![]);
                boxes.push(rot_box(la_w, 30.0, 24.0, wa - la_w * 0.5, -15.0, da_l, 0.0, fm_id, Part3DRole::LightRail));
                let lb_u_mid = wb - lb_w * 0.5;
                boxes.push(rot_box(lb_w, 30.0, 24.0, cg.u_b.x * lb_u_mid + cg.n_b.x * db_l, -15.0, cg.u_b.y * lb_u_mid + cg.n_b.y * db_l, rot_door_b, fm_id, Part3DRole::LightRail));
            }
        }
        return (parts, hw, boxes, notches);
    }

    // SLOPED WARDROBE
    if cab.category == CabinetCategory::SlopedWardrobe {
        let slope_left = cab.slope_side == 1;
        let high_h = box_h;
        let low_h = (cab.slope_end_height - cab.plinth_height).clamp(400.0, (box_h - 120.0).max(400.0));
        let back_pts = if !slope_left {
            vec![Point2D { x: 0.0, y: 0.0 }, Point2D { x: cab.width, y: 0.0 }, Point2D { x: cab.width, y: low_h }, Point2D { x: 0.0, y: high_h }]
        } else {
            vec![Point2D { x: 0.0, y: 0.0 }, Point2D { x: cab.width, y: 0.0 }, Point2D { x: cab.width, y: high_h }, Point2D { x: 0.0, y: low_h }]
        };
        let (lh, rh) = if slope_left { (low_h, high_h) } else { (high_h, low_h) };
        push_part(tr("Eğimli Sol Yan", "Sloped Left Side"), bm_id, bm_nm, t, lh, body_d, 1, bgrain, bfront, side_ops(cab, lh, body_d, "L"), "", vec![]);
        push_part(tr("Eğimli Sağ Yan", "Sloped Right Side"), bm_id, bm_nm, t, rh, body_d, 1, bgrain, bfront, side_ops(cab, rh, body_d, "R"), "", vec![]);
        boxes.push(rect_box(t, lh, body_d, t * 0.5, cab.plinth_height + lh * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
        boxes.push(rect_box(t, rh, body_d, cab.width - t * 0.5, cab.plinth_height + rh * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));
        boxes.push(rect_box(inner_w, t, body_d, cab.width * 0.5, cab.plinth_height + t * 0.5, body_d * 0.5, bm_id, Part3DRole::Body));
        if cab.back_type != BackType::None {
            let back_contour: Vec<Point2D> = back_pts.iter().map(|pt| Point2D { x: pt.y, y: pt.x }).collect();
            push_part(tr("Eğimli Arkalık (CNC)", "Sloped Back Panel (CNC)"), km_id, km_nm, bt, high_h, cab.width, 1, GrainDirection::None, noband, vec![], tr("Eğimli CNC kontur", "Sloped CNC contour"), back_contour);
            boxes.push(Part3DBox { w: cab.width, h: high_h, d: bt, cx: 0.0, cy: cab.plinth_height, cz: 0.0, material_id: km_id.into(), role: Part3DRole::Back, door_swing: DoorSwing::Double, hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: back_pts, poly_plane: 2, extrude_depth: bt, poly_origin: [0.0, cab.plinth_height, 0.0], rot_y_deg: 0.0 });
        }
        let dcnt = cab.door_count.max(1);
        let gap = cab.door_gap.max(2.0);
        let dw = (cab.width - (dcnt + 1) as f32 * gap) / dcnt as f32;
        for i in 0..dcnt {
            let dx0 = gap + i as f32 * (dw + gap);
            let h0 = (if slope_left { low_h + (high_h - low_h) * dx0 / cab.width } else { high_h - (high_h - low_h) * dx0 / cab.width } - 2.0 * gap).max(300.0);
            let h1 = (if slope_left { low_h + (high_h - low_h) * (dx0 + dw) / cab.width } else { high_h - (high_h - low_h) * (dx0 + dw) / cab.width } - 2.0 * gap).max(300.0);
            let dpts = vec![Point2D { x: 0.0, y: 0.0 }, Point2D { x: dw, y: 0.0 }, Point2D { x: dw, y: h1 }, Point2D { x: 0.0, y: h0 }];
            let door_contour = vec![Point2D { x: 0.0, y: 0.0 }, Point2D { x: h0, y: 0.0 }, Point2D { x: h1, y: dw }, Point2D { x: 0.0, y: dw }];
            let sdoor_lbl = if is_en() { format!("Sloped Door {}", i + 1) } else { format!("Eğimli Kapak {}", i + 1) };
            push_part(&sdoor_lbl, fm_id, fm_nm, t, h0.max(h1), dw, 1, fgrain, fall, door_ops(cab, dw, h0.min(h1), &format!("s{}", i)), tr("Eğimli üst CNC", "Sloped top CNC"), door_contour);
            boxes.push(Part3DBox { w: dw, h: h0.max(h1), d: t, cx: dx0 + dw * 0.5, cy: cab.plinth_height + h0.max(h1) * 0.5, cz: body_d + t * 0.5, material_id: fm_id.into(), role: Part3DRole::Door, door_swing: if i == 0 { DoorSwing::Left } else { DoorSwing::Right }, hinge_pivot: [if i == 0 { dx0 } else { dx0 + dw }, cab.plinth_height + h0 * 0.5, body_d + t * 0.5], appliance: ApplianceType::None, poly: dpts, poly_plane: 2, extrude_depth: t, poly_origin: [dx0, cab.plinth_height + gap, body_d + 2.0], rot_y_deg: 0.0 });
        }
        add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", (dcnt * 3) as f32, hp.hinge_unit_price);
        if cab.plinth_height > 0.0 {
            let pb = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: 0.0, right: 0.0 };
            let leg_qty = if cab.width >= 1000.0 { 6.0 } else { 4.0 };
            match cab.base_support {
                BaseSupportMode::PlinthBoard => {
                    push_part(tr("Ön Baza", "Front Plinth"), fm_id, fm_nm, t, cab.width, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
                    boxes.push(rect_box(cab.width, cab.plinth_height, t, cab.width * 0.5, cab.plinth_height * 0.5, (body_d - 45.0).max(40.0), fm_id, Part3DRole::Plinth));
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
                }
                BaseSupportMode::ContinuousPlinth => {
                    push_part(tr("Ön Baza (Birleşik Sıra)", "Front Plinth (Continuous Run)"), fm_id, fm_nm, t, cab.width, cab.plinth_height, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
                }
                BaseSupportMode::VisibleLegs => {
                    let (lmat, lhw_id, lhw_name, lhw_price) = leg_style_spec(cab.leg_style);
                    let ix = 50.0_f32.min(cab.width * 0.25);
                    let iz = 50.0_f32.min(body_d * 0.25);
                    let xs: Vec<f32> = if cab.width >= 1000.0 {
                        vec![ix, cab.width * 0.5, cab.width - ix]
                    } else {
                        vec![ix, cab.width - ix]
                    };
                    for &lx in &xs {
                        for &lz in &[iz, body_d - iz] {
                            boxes.push(rect_box(34.0, cab.plinth_height, 34.0, lx, cab.plinth_height * 0.5, lz, lmat, Part3DRole::Leg));
                        }
                    }
                    add_hw(lhw_id, lhw_name, "adet", leg_qty, lhw_price);
                }
                BaseSupportMode::None => {}
            }
        }
        return (parts, hw, boxes, notches);
    }

    // DETAILED HOOD (DAVLUMBAZ) MANUFACTURING — FrontWoodFascia, ChimneyExposed, SlopedGlass
    let is_hood_module = cab.category == CabinetCategory::Hood || cab.appliance == ApplianceType::Hood;
    if is_hood_module && cab.hood_config.style != HoodStyle::BuiltInCabinet {
        let hc = &cab.hood_config;
        let duct_d = hc.duct_diameter_mm.clamp(100.0, 220.0);
        let hood_mat = hood_finish_mat_id(hc.finish);
        match hc.style {
            HoodStyle::FrontWoodFascia => {
                let rw = hc.rail_width_mm.clamp(60.0, 180.0);
                let fh = hc.fascia_height_mm.clamp(60.0, 650.0);
                let rail_span = if hc.include_side_panels { inner_w } else { cab.width };
                let rail_band = EdgeBandingSpec {
                    top: cab.body_band_thickness,
                    bottom: cab.body_band_thickness,
                    left: 0.0,
                    right: 0.0,
                };

                // Optional side panels (off by default so 2 rails bridge cleanly between adjacent cabinets)
                if hc.include_side_panels {
                    let side_band = EdgeBandingSpec { top: 0.0, bottom: 0.0, left: 0.0, right: cab.body_band_thickness };
                    push_part(tr("Sol Yan Dikme", "Left Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, side_ops(cab, box_h, body_d, "hL"), &notch_note, vec![]);
                    push_part(tr("Sağ Yan Dikme", "Right Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, side_ops(cab, box_h, body_d, "hR"), &notch_note, vec![]);
                    boxes.push(rect_box(t, box_h, body_d, t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
                    boxes.push(rect_box(t, box_h, body_d, cab.width - t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));
                }

                // 2 Connecting Rails (Part3DRole::HoodRail)
                let top_rail_cy = (cab.height - rw * 0.5).max(rw);
                let bot_rail_cy = (hc.fascia_bottom_offset_mm + rw * 0.5 + 10.0)
                    .min(cab.height - rw * 1.5)
                    .max(rw * 0.5);
                push_part(
                    tr("Davlumbaz Üst Bağlantı Kaydı", "Hood Top Mounting Rail"),
                    bm_id,
                    bm_nm,
                    t,
                    rail_span,
                    rw,
                    1,
                    bgrain,
                    rail_band,
                    hood_rail_ops(cab, rail_span, rw, "hrt"),
                    tr("Ön ahşap davlumbaz üst bağlantı kaydı", "Front wood hood top mounting rail"),
                    vec![],
                );
                boxes.push(rect_box(rail_span, rw, t, cab.width * 0.5, top_rail_cy, body_d - t * 0.5, bm_id, Part3DRole::HoodRail));

                push_part(
                    tr("Davlumbaz Alt Bağlantı Kaydı", "Hood Bottom Mounting Rail"),
                    bm_id,
                    bm_nm,
                    t,
                    rail_span,
                    rw,
                    1,
                    bgrain,
                    rail_band,
                    hood_rail_ops(cab, rail_span, rw, "hrb"),
                    tr("Ön ahşap davlumbaz alt bağlantı kaydı", "Front wood hood bottom mounting rail"),
                    vec![],
                );
                boxes.push(rect_box(rail_span, rw, t, cab.width * 0.5, bot_rail_cy, body_d - t * 0.5, bm_id, Part3DRole::HoodRail));

                // Front Wooden Fascia (Part3DRole::HoodFascia, 4-edge PVC banding)
                let fascia_cy = hc.fascia_bottom_offset_mm + fh * 0.5;
                let fascia_cz = body_d + t * 0.5 + 2.0 + hc.fascia_front_offset_mm;
                push_part(
                    tr("Davlumbaz Ön Ahşap Klapa", "Hood Front Wood Fascia"),
                    fm_id,
                    fm_nm,
                    t,
                    cab.width,
                    fh,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    tr("Davlumbaz ön ahşap klapa (4 kenar PVC)", "Hood front wood fascia (4-edge PVC)"),
                    vec![],
                );
                boxes.push(rect_box(cab.width, fh, t, cab.width * 0.5, fascia_cy, fascia_cz, fm_id, Part3DRole::HoodFascia));

                // Optional Wooden Chimney Cladding Box around the exhaust duct (Front + Left + Right)
                if hc.show_chimney_box {
                    let chim_w = (duct_d + 90.0).clamp(240.0, cab.width.max(240.0));
                    let chim_d = (duct_d + 70.0).clamp(200.0, body_d.max(200.0));
                    let chim_bot_y = (hc.fascia_bottom_offset_mm + fh).max(70.0);
                    let chim_top_y = (cab.height + 260.0).max(chim_bot_y + 160.0);
                    let chim_h = (chim_top_y - chim_bot_y).max(160.0);
                    let chim_cy = chim_bot_y + chim_h * 0.5;
                    let chim_side_d = (chim_d - t).max(80.0);

                    push_part(tr("Davlumbaz Baca Kapatma Ön", "Hood Chimney Box Front"), fm_id, fm_nm, t, chim_h, chim_w, 1, fgrain, fall, vec![], tr("Ahşap baca kapatma ön panel", "Wood chimney cladding front panel"), vec![]);
                    boxes.push(rect_box(chim_w, chim_h, t, cab.width * 0.5, chim_cy, chim_d - t * 0.5, fm_id, Part3DRole::Body));

                    push_part(tr("Davlumbaz Baca Kapatma Sol", "Hood Chimney Box Left"), fm_id, fm_nm, t, chim_h, chim_side_d, 1, fgrain, fall, vec![], tr("Ahşap baca kapatma sol panel", "Wood chimney cladding left panel"), vec![]);
                    boxes.push(rect_box(t, chim_h, chim_side_d, cab.width * 0.5 - chim_w * 0.5 + t * 0.5, chim_cy, chim_side_d * 0.5, fm_id, Part3DRole::Body));

                    push_part(tr("Davlumbaz Baca Kapatma Sağ", "Hood Chimney Box Right"), fm_id, fm_nm, t, chim_h, chim_side_d, 1, fgrain, fall, vec![], tr("Ahşap baca kapatma sağ panel", "Wood chimney cladding right panel"), vec![]);
                    boxes.push(rect_box(t, chim_h, chim_side_d, cab.width * 0.5 + chim_w * 0.5 - t * 0.5, chim_cy, chim_side_d * 0.5, fm_id, Part3DRole::Body));
                }

                // Visible Extractor Hood Unit (bottom sits at -21mm right under fascia)
                let hood_w = (cab.width - 12.0).max(460.0);
                let hood_d = body_d + 24.0;
                boxes.push(Part3DBox {
                    appliance: ApplianceType::Hood,
                    ..rect_box(hood_w, 74.0, hood_d, cab.width * 0.5, 16.0, hood_d * 0.5, hood_mat, Part3DRole::Appliance)
                });

                // Vertical Exhaust Duct
                let duct_top = cab.height + 260.0;
                let duct_h = (duct_top - 52.0).max(160.0);
                let duct_cz = (duct_d * 0.5 + 24.0).min(body_d * 0.5);
                boxes.push(rect_box(duct_d, duct_h, duct_d, cab.width * 0.5, 52.0 + duct_h * 0.5, duct_cz, "app_inox", Part3DRole::HoodDuct));

                // BOM
                add_hw("hw_davlumbaz_on_ahsap", tr("Gömme Davlumbaz (Ön Ahşap Uygulamalı)", "Built-In Range Hood (Front Wood Fascia)"), "adet", 1.0, 5400.0);
                add_hw("hw_baca_borusu", tr("Davlumbaz Baca Borusu", "Range Hood Exhaust Duct"), "metre", (duct_h / 1000.0).max(0.5), 180.0);
                if cab.use_minifix {
                    add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", 8.0, 12.0);
                }
                add_hw("hw_l_baglanti", tr("L-Bağlantı Köşebendi (Davlumbaz Kaydı)", "L-Bracket Connector (Hood Rail)"), "adet", 4.0, 18.0);

                // Optional Per-Module Crown / LightRail
                if cab.crown_mode == TrimJoinMode::PerModule {
                    let ch = cab.crown_height_mm.clamp(30.0, 120.0);
                    let ret_h = (ch - 0.4).max(20.0);
                    push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, cab.width + 16.0, ch, 1, fgrain, fall, vec![], tr("Modül bazlı üst taç profili", "Per-module top crown molding"), vec![]);
                    push_part(tr("Üst Taç Profili (Yan)", "Top Crown Molding (Side Return)"), fm_id, fm_nm, t, body_d + 16.0, ch, 2, fgrain, fall, vec![], tr("Modül bazlı üst taç yan dönüş", "Per-module crown side return"), vec![]);
                    boxes.push(rect_box(cab.width + 16.0, ch, 38.0, cab.width * 0.5, cab.height + ch * 0.5, body_d + 8.0, fm_id, Part3DRole::Crown));
                    boxes.push(rect_box(32.0, ret_h, body_d + 16.0, 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
                    boxes.push(rect_box(32.0, ret_h, body_d + 16.0, cab.width - 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
                    add_hw("hw_tac_profili", tr("Üst Taç Profili Bağlantısı", "Crown Molding Mounting Kit"), "takim", 1.0, 65.0);
                }
                if cab.light_rail_mode == TrimJoinMode::PerModule {
                    push_part(tr("Alt Işık Bandı", "Under-Cabinet Light Rail"), fm_id, fm_nm, t, cab.width, 30.0, 1, fgrain, fall, vec![], tr("Modül bazlı alt ışık bandı", "Per-module under-cabinet light rail"), vec![]);
                    boxes.push(rect_box(cab.width, 30.0, 24.0, cab.width * 0.5, -15.0, body_d + 4.0, fm_id, Part3DRole::LightRail));
                }
            }
            HoodStyle::ChimneyExposed => {
                // Zero wood carcass; wide T-canopy + vertical chimney flue
                let canopy_d = (body_d + 140.0).max(460.0);
                boxes.push(Part3DBox {
                    appliance: ApplianceType::Hood,
                    ..rect_box(cab.width, 72.0, canopy_d, cab.width * 0.5, 36.0, canopy_d * 0.5, hood_mat, Part3DRole::Appliance)
                });
                let flue_top = (cab.height + 260.0).max(650.0);
                let flue_h = (flue_top - 72.0).max(200.0);
                boxes.push(rect_box(240.0, flue_h, 220.0, cab.width * 0.5, 72.0 + flue_h * 0.5, 110.0, hood_mat, Part3DRole::HoodDuct));
                add_hw("hw_davlumbaz_t_tipi", tr("Duvar Tipi T-Davlumbaz", "Wall-Mount T-Type Range Hood"), "adet", 1.0, 7500.0);
                add_hw("hw_baca_borusu", tr("Alüminyum Baca Borusu", "Aluminum Exhaust Duct"), "metre", (flue_h / 1000.0).max(0.6), 180.0);
            }
            HoodStyle::SlopedGlass => {
                // Zero wood carcass; sloped glass hood body + vertical chimney flue
                let body_hood_d = (body_d + 60.0).max(380.0);
                boxes.push(Part3DBox {
                    appliance: ApplianceType::Hood,
                    ..rect_box(cab.width, 340.0, body_hood_d, cab.width * 0.5, 170.0, body_hood_d * 0.5, hood_mat, Part3DRole::Appliance)
                });
                let flue_top = (cab.height + 260.0).max(680.0);
                let flue_h = (flue_top - 260.0).max(200.0);
                boxes.push(rect_box(230.0, flue_h, 210.0, cab.width * 0.5, 260.0 + flue_h * 0.5, 105.0, hood_mat, Part3DRole::HoodDuct));
                add_hw("hw_davlumbaz_egik_cam", tr("Eğik Camlı Duvar Davlumbazı", "Sloped Glass Wall Range Hood"), "adet", 1.0, 8200.0);
                add_hw("hw_baca_borusu", tr("Alüminyum Baca Borusu", "Aluminum Exhaust Duct"), "metre", (flue_h / 1000.0).max(0.6), 180.0);
            }
            HoodStyle::BuiltInCabinet => {}
        }
        return (parts, hw, boxes, notches);
    }

    // =========================================================================
    // A. FRIDGE HOUSING + INTEGRATED OVER-FRIDGE TOP CABINET (Buzdolabı Kabini)
    // =========================================================================
    if cab.category == CabinetCategory::Fridge {
        let side_h = cab.height.max(1750.0);
        let niche_h = cab.fridge_niche_height_mm.clamp(1500.0, (side_h - 220.0).max(1500.0));
        let full_sides = cab.fridge_full_side_panels;
        let vent_gap = if full_sides {
            cab.fridge_vent_gap_mm.clamp(20.0, 100.0)
        } else {
            cab.fridge_vent_gap_mm.clamp(0.0, 100.0)
        };
        let top_cab_h = (side_h - niche_h).max(200.0);
        let top_d = (body_d - vent_gap).max(220.0);
        let top_cz = vent_gap + top_d * 0.5;
        let is_short_back = cab.back_type == BackType::RebatedShort;
        let top_horz_d = if is_short_back { (top_d - 15.0).max(120.0) } else { top_d };
        let top_horz_cz = if is_short_back { vent_gap + 15.0 + top_horz_d * 0.5 } else { top_cz };

        // CNC side ops ONLY for the over-fridge top cabinet zone [niche_h .. side_h]
        let make_fridge_side_ops = |tag: &str| -> Vec<DrillingOperation> {
            let mut ops = Vec::new();
            let mut idx = 1usize;
            if cab.back_type == BackType::Groove && vent_gap + 16.0 < body_d - 20.0 {
                ops.push(DrillingOperation {
                    id: format!("{}_{}_fgrv", cab.id, tag),
                    op_type: DrillingType::Groove,
                    face: DrillingFace::Top,
                    x: niche_h + t * 0.5,
                    y: vent_gap + 16.0,
                    x2: (side_h - t * 0.5).max(niche_h + t + 10.0),
                    y2: vent_gap + 16.0,
                    diameter: 0.0,
                    width: cab.back_thickness + 0.5,
                    depth: 8.0,
                    label: tr("Üst Dolap Arkalık Kanalı", "Top Cabinet Back Groove").into(),
                });
            }
            let y_rear = (vent_gap + 64.0).min((body_d - 64.0).max(vent_gap + 32.0));
            let y_front = (body_d - 64.0).max(y_rear + 32.0).min((body_d - 20.0).max(y_rear));
            for x in [niche_h + t * 0.5, (side_h - t * 0.5).max(niche_h + t)] {
                for y in [y_rear, y_front] {
                    if cab.use_minifix {
                        ops.push(DrillingOperation {
                            id: format!("{}_{}_fm{}", cab.id, tag, idx),
                            op_type: DrillingType::MinifixPin,
                            face: DrillingFace::Top,
                            x,
                            y,
                            x2: 0.0,
                            y2: 0.0,
                            diameter: 8.0,
                            width: 0.0,
                            depth: 11.0,
                            label: tr("Minifix Pim Ø8", "Minifix Bolt Ø8").into(),
                        });
                        idx += 1;
                    }
                    if cab.use_dowels {
                        let dy = if y < (y_rear + y_front) * 0.5 { y + 32.0 } else { y - 32.0 };
                        ops.push(DrillingOperation {
                            id: format!("{}_{}_fd{}", cab.id, tag, idx),
                            op_type: DrillingType::Dowel,
                            face: DrillingFace::Top,
                            x,
                            y: dy.clamp(16.0, (body_d - 16.0).max(16.0)),
                            x2: 0.0,
                            y2: 0.0,
                            diameter: 8.0,
                            width: 0.0,
                            depth: 12.0,
                            label: tr("Kavela Ø8", "Dowel Ø8").into(),
                        });
                        idx += 1;
                    }
                }
            }
            ops
        };

        let side_band = EdgeBandingSpec {
            top: 0.0,
            bottom: cab.body_band_thickness,
            left: 0.0,
            right: cab.body_band_thickness,
        };

        if full_sides {
            // Full-height carcass enclosure side panels sitting directly on floor (plinth_height = 0)
            push_part(tr("Sol Yan Dikme", "Left Side Panel"), bm_id, bm_nm, t, side_h, body_d, 1, bgrain, side_band, make_fridge_side_ops("fL"), tr("Buzdolabı kabini tam boy yan dikme", "Full-height fridge housing side panel"), vec![]);
            push_part(tr("Sağ Yan Dikme", "Right Side Panel"), bm_id, bm_nm, t, side_h, body_d, 1, bgrain, side_band, make_fridge_side_ops("fR"), tr("Buzdolabı kabini tam boy yan dikme", "Full-height fridge housing side panel"), vec![]);
            boxes.push(rect_box(t, side_h, body_d, t * 0.5, side_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
            boxes.push(rect_box(t, side_h, body_d, cab.width - t * 0.5, side_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));
        } else {
            // Wall-hung / bridge over-fridge box only: bottom panel passes full-width underneath the upper side panels
            let upper_side_h = (top_cab_h - t).max(120.0);
            let upper_side_cy = niche_h + t + upper_side_h * 0.5;
            push_part(
                tr("Buzdolabı Üst Dolap Yan Dikme", "Over-Fridge Upper Box Side"),
                bm_id,
                bm_nm,
                t,
                upper_side_h,
                top_d,
                2,
                bgrain,
                side_band,
                vec![],
                tr("Yalnızca üst köprü kutusu yan dikmesi (tam boy yansız)", "Upper bridge box side only (no full-height sides)"),
                vec![],
            );
            boxes.push(rect_box(t, upper_side_h, top_d, t * 0.5, upper_side_cy, top_cz, bm_id, Part3DRole::SideLeft));
            boxes.push(rect_box(t, upper_side_h, top_d, cab.width - t * 0.5, upper_side_cy, top_cz, bm_id, Part3DRole::SideRight));
        }

        // Lower Open Refrigerator Niche (NO floor board, NO back panel — compressor airflow!)
        let app_w = (inner_w - 24.0).max(520.0);
        let app_h = (niche_h - vent_gap.max(30.0)).max(1450.0);
        let app_d = (body_d - vent_gap).max(500.0);
        boxes.push(Part3DBox {
            appliance: ApplianceType::Fridge,
            ..rect_box(app_w, app_h, app_d, cab.width * 0.5, app_h * 0.5, vent_gap + app_d * 0.5 + 24.0, "app_inox", Part3DRole::Appliance)
        });

        // Integrated Over-Fridge Top Cabinet [niche_h .. side_h]
        let bot_w = if full_sides { inner_w } else { cab.width };
        let bot_d = if full_sides { top_horz_d } else { top_d };
        let bot_cz = if full_sides { top_horz_cz } else { top_cz };
        push_part(
            tr("Buzdolabı Üst Dolap Alt Tablası", "Over-Fridge Top Cabinet Bottom"),
            bm_id,
            bm_nm,
            t,
            bot_w,
            bot_d,
            1,
            bgrain,
            bfront,
            horiz_ops(cab, bot_w, bot_d, "fbot"),
            if full_sides {
                tr("Arka havalandırma bacası boşluklu üst dolap tabanı", "Top cabinet bottom with rear ventilation gap")
            } else {
                tr("Yan dikmelerin altından geçen tam genişlik üst dolap tabanı", "Full-width bottom passing under upper side panels")
            },
            vec![],
        );
        boxes.push(rect_box(bot_w, t, bot_d, cab.width * 0.5, niche_h + t * 0.5, bot_cz, bm_id, Part3DRole::Body));

        push_part(
            tr("Buzdolabı Üst Dolap Tavan Tablası", "Over-Fridge Top Cabinet Ceiling"),
            bm_id,
            bm_nm,
            t,
            inner_w,
            top_horz_d,
            1,
            bgrain,
            bfront,
            horiz_ops(cab, inner_w, top_horz_d, "ftop"),
            if is_short_back {
                tr("Arkalık bindirme (D-15mm) üst dolap tavanı", "Short rebated back (D-15mm) top cabinet ceiling")
            } else {
                tr("Arka havalandırma bacası boşluklu üst dolap tavanı", "Top cabinet ceiling with rear ventilation gap")
            },
            vec![],
        );
        boxes.push(rect_box(inner_w, t, top_horz_d, cab.width * 0.5, side_h - t * 0.5, top_horz_cz, bm_id, Part3DRole::Body));

        if cab.back_type != BackType::None {
            let bw = if matches!(cab.back_type, BackType::Groove | BackType::RebatedShort) { inner_w + 14.0 } else { cab.width - 4.0 };
            let bh = if cab.back_type == BackType::Groove { (top_cab_h - 2.0 * t + 14.0).max(80.0) } else { (top_cab_h - 4.0).max(80.0) };
            let back_z = vent_gap + match cab.back_type {
                BackType::Groove => 16.0,
                BackType::RebatedShort => 15.0 - bt * 0.5,
                _ => bt * 0.5,
            };
            push_part(
                tr("Buzdolabı Üst Dolap Arkalık", "Over-Fridge Top Cabinet Back"),
                km_id,
                km_nm,
                bt,
                bh,
                bw,
                1,
                GrainDirection::None,
                noband,
                vec![],
                tr("Sadece üst dolap arkalığı (buzdolabı arkası açık)", "Upper cabinet back only (open behind fridge)"),
                vec![],
            );
            boxes.push(rect_box(bw, bh, bt, cab.width * 0.5, niche_h + top_cab_h * 0.5, back_z, km_id, Part3DRole::Back));
        }

        // Optional internal shelf inside top cabinet when top_cab_h >= 460mm
        let mut top_shelves = 0i32;
        if top_cab_h >= 460.0 && cab.shelf_count > 0 {
            top_shelves = cab.shelf_count.min(2);
            let sd = if is_short_back { (top_d - 25.0).max(120.0) } else { (top_d - 36.0).max(120.0) };
            let sw = if is_short_back { inner_w } else { (inner_w - 2.0).max(80.0) };
            let top_inner_h = (top_cab_h - 2.0 * t).max(120.0);
            let step = top_inner_h / (top_shelves as f32 + 1.0);
            push_part(tr("Buzdolabı Üst Dolap Rafı", "Over-Fridge Top Cabinet Shelf"), bm_id, bm_nm, t, sw, sd, top_shelves as usize, bgrain, bfront, vec![], "", vec![]);
            for s in 1..=top_shelves {
                let sy = niche_h + t + step * s as f32;
                boxes.push(rect_box(sw, t, sd, cab.width * 0.5, sy, vent_gap + (top_d - sd) * 0.5 + sd * 0.5, bm_id, Part3DRole::Shelf));
            }
        }

        // Over-Fridge Door(s) spanning y ∈ [niche_h + gap - wood_drop .. side_h - gap]
        let gap = cab.door_gap.max(2.0);
        let wood_drop = if is_gola && cab.gola_mode == GolaSystemMode::WoodOverhang {
            cab.gola_overhang_mm.clamp(0.0, 40.0)
        } else {
            0.0
        };
        let dh = (top_cab_h - 2.0 * gap + wood_drop).max(120.0);
        let door_cy = niche_h + top_cab_h * 0.5 - wood_drop * 0.5;
        let door_cz = body_d + t * 0.5 + 2.0;
        let is_double = cab.fridge_top_door_swing == DoorSwing::Double;
        let is_lift = cab.fridge_top_door_swing == DoorSwing::Lift;
        let top_door_cnt: i32 = if is_double { 2 } else { 1 };
        let dw = (cab.width - (top_door_cnt + 1) as f32 * gap) / top_door_cnt as f32;
        let top_door_ops = door_ops(cab, dw, dh, "fdr");
        let f_door_note = if wood_drop > 0.1 {
            if is_en() {
                format!("Wood Gola overhang (+{:.0}mm drop)", wood_drop)
            } else {
                format!("Ahşap Gola alt çıkıntılı (+{:.0}mm)", wood_drop)
            }
        } else if is_lift {
            tr("Kalkar kapak (Aventos)", "Lift-up door (Aventos)").to_string()
        } else {
            tr("Üst dolap kapağı", "Over-fridge top door").to_string()
        };
        push_part(
            tr("Buzdolabı Üst Dolap Kapağı", "Over-Fridge Top Door"),
            fm_id,
            fm_nm,
            t,
            dh,
            dw,
            top_door_cnt as usize,
            fgrain,
            fall,
            top_door_ops,
            &f_door_note,
            vec![],
        );

        for i in 0..top_door_cnt {
            let cx = gap + dw * 0.5 + i as f32 * (dw + gap);
            let swing = if is_lift {
                DoorSwing::Lift
            } else if is_double {
                if i == 0 { DoorSwing::Left } else { DoorSwing::Right }
            } else if cab.fridge_top_door_swing == DoorSwing::Right {
                DoorSwing::Right
            } else {
                DoorSwing::Left
            };
            let px = if swing == DoorSwing::Lift {
                cx
            } else if swing == DoorSwing::Right {
                cx + dw * 0.5
            } else {
                cx - dw * 0.5
            };
            let py = if swing == DoorSwing::Lift { side_h - gap } else { side_h };
            boxes.push(Part3DBox {
                w: dw,
                h: dh,
                d: t,
                cx,
                cy: door_cy,
                cz: door_cz,
                material_id: fm_id.into(),
                role: if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door },
                door_swing: swing,
                hinge_pivot: [px, py, door_cz],
                appliance: ApplianceType::None,
                poly: vec![],
                poly_plane: 0,
                extrude_depth: 0.0,
                poly_origin: [0.0; 3],
                rot_y_deg: 0.0,
            });
        }
        if is_lift {
            let lift_y = (side_h - t - 42.0).max(niche_h + t + 40.0);
            let lift_z = (body_d - 78.0).max(vent_gap + 40.0);
            boxes.push(rect_box(22.0, 68.0, 120.0, t + 11.0, lift_y, lift_z, "metal_chrome", Part3DRole::Rod));
            boxes.push(rect_box(22.0, 68.0, 120.0, cab.width - t - 11.0, lift_y, lift_z, "metal_chrome", Part3DRole::Rod));
        }

        // Optional Decorative End Panels
        let ep_d = body_d + t + 2.0;
        let ep_h_val = if full_sides { side_h } else { top_cab_h };
        let ep_cy_val = if full_sides { side_h * 0.5 } else { niche_h + top_cab_h * 0.5 };
        for (is_left, ep_mode) in [(true, cab.left_end_panel), (false, cab.right_end_panel)] {
            if ep_mode == EndPanelMode::None { continue; }
            let ep_t = if ep_mode == EndPanelMode::GlassSide { 6.0 } else { t };
            let ep_cx = if is_left { -ep_t * 0.5 } else { cab.width + ep_t * 0.5 };
            let part_label = if is_left { tr("Sol Dekoratif Yan Kapama", "Left Decorative End Panel") } else { tr("Sağ Dekoratif Yan Kapama", "Right Decorative End Panel") };
            if ep_mode == EndPanelMode::GlassSide {
                let (cmid, cmnm) = materials.iter().find(|m| m.id == "mat_cam_6").map(|m| (m.id.as_str(), m.name.as_str())).unwrap_or(("glass_clear", tr("6mm Temperli Şeffaf Cam", "6mm Tempered Clear Glass")));
                push_part(part_label, cmid, cmnm, ep_t, ep_h_val, ep_d, 1, GrainDirection::None, noband, vec![], tr("Camlı yan panel", "Glass side panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h_val, ep_d, ep_cx, ep_cy_val, ep_d * 0.5, "glass_clear", Part3DRole::Glass));
            } else {
                push_part(part_label, fm_id, fm_nm, ep_t, ep_h_val, ep_d, 1, fgrain, fall, vec![], tr("Buzdolabı yan kapama", "Fridge housing end panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h_val, ep_d, ep_cx, ep_cy_val, ep_d * 0.5, fm_id, Part3DRole::EndPanel));
            }
        }

        // Hardware BOM
        if full_sides {
            add_hw("hw_buzdolabi_menfez", tr("Buzdolabı Havalandırma Menfezi", "Fridge Ventilation Grille"), "adet", 1.0, 240.0);
        }
        if is_lift {
            add_hw(hp.brand.lift_hw_id(), hp.lift_label(), "takim", 1.0, hp.lift_unit_price);
        } else {
            add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", (top_door_cnt * 2) as f32, hp.hinge_unit_price);
        }
        if cab.use_minifix { add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", 8.0, 12.0); }
        if cab.use_dowels { add_hw("hw_kavela", tr("Ahşap Kavela (8×35mm)", "Wood Dowel (8×35mm)"), "adet", 8.0, 2.5); }
        if cab.use_shelf_pins && top_shelves > 0 { add_hw("hw_raf_pimi", tr("Metal Raf Pimi", "Metal Shelf Pin"), "adet", (top_shelves * 4) as f32, 4.0); }
        if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
            add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", top_door_cnt as f32, 110.0);
        }

        if cab.crown_mode == TrimJoinMode::PerModule {
            let ch = cab.crown_height_mm.clamp(30.0, 120.0);
            let ret_h = (ch - 0.4).max(20.0);
            push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, cab.width + 16.0, ch, 1, fgrain, fall, vec![], tr("Modül bazlı üst taç profili", "Per-module top crown molding"), vec![]);
            push_part(tr("Üst Taç Profili (Yan)", "Top Crown Molding (Side Return)"), fm_id, fm_nm, t, body_d + 16.0, ch, 2, fgrain, fall, vec![], tr("Modül bazlı üst taç yan dönüş", "Per-module crown side return"), vec![]);
            boxes.push(rect_box(cab.width + 16.0, ch, 38.0, cab.width * 0.5, side_h + ch * 0.5, body_d + 8.0, fm_id, Part3DRole::Crown));
            boxes.push(rect_box(32.0, ret_h, body_d + 16.0, 8.0, side_h + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
            boxes.push(rect_box(32.0, ret_h, body_d + 16.0, cab.width - 8.0, side_h + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
            add_hw("hw_tac_profili", tr("Üst Taç Profili Bağlantısı", "Crown Molding Mounting Kit"), "takim", 1.0, 65.0);
        }

        return (parts, hw, boxes, notches);
    }

    // =========================================================================
    // A2. ASYMMETRIC ISLAND WITH OPEN SEATING/TABLE WING (Yarım Dolap + Yarım Masa Ada)
    // =========================================================================
    if cab.category == CabinetCategory::Island && cab.island_open_wing_mm >= 200.0 && cab.width >= 900.0 {
        let open_w = cab.island_open_wing_mm.clamp(200.0, (cab.width - 450.0).max(200.0));
        let cab_w = (cab.width - open_w).max(450.0);
        let leg_outer_t = if cab.waterfall_sides { 70.0_f32 } else { 2.0 * t };
        let open_x0 = if cab.island_open_wing_left { 0.0 } else { cab_w };
        let cab_x0 = if cab.island_open_wing_left { open_w } else { 0.0 };
        let cab_box_w = if cab.waterfall_sides { (cab_w - leg_outer_t).max(360.0) } else { cab_w };
        let cab_box_x0 = if cab.island_open_wing_left {
            cab_x0
        } else if cab.waterfall_sides {
            cab_x0 + leg_outer_t
        } else {
            cab_x0
        };
        let cab_inner_w = (cab_box_w - 2.0 * t).max(200.0);
        let cab_cx = cab_box_x0 + cab_box_w * 0.5;
        let is_short_back = cab.back_type == BackType::RebatedShort;
        let horz_d = if is_short_back { (body_d - 15.0).max(120.0) } else { body_d };
        let horz_cz = if is_short_back { 15.0 + horz_d * 0.5 } else { body_d * 0.5 };

        // 1. Open Seating Wing: Thickened outer leg (2x18mm boxed leg) + 2 structural apron rails under countertop
        let open_leg_cx = if cab.island_open_wing_left {
            open_x0 + leg_outer_t * 0.5
        } else {
            cab.width - leg_outer_t * 0.5
        };
        let rail_len = (open_w - leg_outer_t).max(120.0);
        let rail_cx = if cab.island_open_wing_left {
            open_x0 + leg_outer_t + rail_len * 0.5
        } else {
            open_x0 + rail_len * 0.5
        };
        push_part(
            tr("Ada Açık Kanat Yan Ayağı (2×18mm)", "Island Open Wing Side Leg (2×18mm)"),
            fm_id,
            fm_nm,
            t,
            cab.height,
            body_d,
            2,
            fgrain,
            fall,
            vec![],
            tr("Açık oturma/masa bölümü kalınlaştırılmış yan ayağı", "Thickened end leg for open island seating wing"),
            vec![],
        );
        boxes.push(rect_box(leg_outer_t, cab.height, body_d, open_leg_cx, cab.height * 0.5, body_d * 0.5, fm_id, Part3DRole::EndPanel));

        push_part(
            tr("Ada Masa Alt Travers Kaydı", "Island Table Under-Counter Apron Rail"),
            fm_id,
            fm_nm,
            t,
            rail_len,
            65.0,
            2,
            fgrain,
            fall,
            vec![],
            tr("Tezgah altı taşıyıcı travers (ön + arka)", "Under-counter structural apron rail (front + rear)"),
            vec![],
        );
        boxes.push(rect_box(rail_len, 65.0, t, rail_cx, cab.height - 32.5, 95.0, fm_id, Part3DRole::Body));
        boxes.push(rect_box(rail_len, 65.0, t, rail_cx, cab.height - 32.5, body_d - 95.0, fm_id, Part3DRole::Body));

        // 2. Closed Cabinet Section (cab_box_w)
        let side_band = EdgeBandingSpec { top: 0.0, bottom: cab.body_band_thickness, left: 0.0, right: cab.body_band_thickness };
        push_part(tr("Ada Dolap Sol Yan Dikme", "Island Cabinet Left Side"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, vec![], "", vec![]);
        push_part(tr("Ada Dolap Sağ Yan Dikme", "Island Cabinet Right Side"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, vec![], "", vec![]);
        boxes.push(rect_box(t, box_h, body_d, cab_box_x0 + t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
        boxes.push(rect_box(t, box_h, body_d, cab_box_x0 + cab_box_w - t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));

        push_part(tr("Ada Dolap Alt Tabla", "Island Cabinet Bottom"), bm_id, bm_nm, t, cab_inner_w, horz_d, 1, bgrain, bfront, horiz_ops(cab, cab_inner_w, horz_d, "ibot"), "", vec![]);
        boxes.push(rect_box(cab_inner_w, t, horz_d, cab_cx, cab.plinth_height + t * 0.5, horz_cz, bm_id, Part3DRole::Body));

        push_part(tr("Ada Dolap Üst Kayıt (Ön + Arka)", "Island Cabinet Top Stretchers"), bm_id, bm_nm, t, cab_inner_w, 100.0, 2, bgrain, bfront, horiz_ops(cab, cab_inner_w, 100.0, "istr"), "", vec![]);
        boxes.push(rect_box(cab_inner_w, t, 100.0, cab_cx, cab.height - t * 0.5, 70.0, bm_id, Part3DRole::Body));
        boxes.push(rect_box(cab_inner_w, t, 100.0, cab_cx, cab.height - t * 0.5, body_d - 50.0, bm_id, Part3DRole::Body));

        if cab.back_type != BackType::None {
            let bw = if matches!(cab.back_type, BackType::Groove | BackType::RebatedShort) { cab_inner_w + 14.0 } else { cab_box_w - 4.0 };
            let bh = if cab.back_type == BackType::Groove { box_h - 2.0 * t + 14.0 } else { box_h - 4.0 };
            let bz = match cab.back_type {
                BackType::Groove => 16.0,
                BackType::RebatedShort => 15.0 - bt * 0.5,
                _ => bt * 0.5,
            };
            push_part(tr("Ada Dolap Arkalık", "Island Cabinet Back"), km_id, km_nm, bt, bh, bw, 1, GrainDirection::None, noband, vec![], "", vec![]);
            boxes.push(rect_box(bw, bh, bt, cab_cx, cab.plinth_height + box_h * 0.5, bz, km_id, Part3DRole::Back));
        }

        // Decorative back cladding for closed cabinet section
        push_part(
            tr("Ada Dolap Arka Dekoratif Kaplama", "Island Cabinet Decorative Back"),
            fm_id,
            fm_nm,
            t,
            cab_box_w,
            cab.height,
            1,
            fgrain,
            fall,
            vec![],
            tr("Ada dolap bölümü arka kaplama", "Closed island cabinet rear cladding"),
            vec![],
        );
        boxes.push(rect_box(cab_box_w, cab.height, t, cab_cx, cab.height * 0.5, -t * 0.5, fm_id, Part3DRole::EndPanel));

        // Optional outer waterfall leg on the cabinet side
        if cab.waterfall_sides {
            let cab_leg_cx = if cab.island_open_wing_left {
                cab.width - leg_outer_t * 0.5
            } else {
                leg_outer_t * 0.5
            };
            push_part(
                tr("Ada Dolap Yan Ayağı (2×18mm)", "Island Cabinet Outer Leg (2×18mm)"),
                fm_id,
                fm_nm,
                t,
                cab.height,
                body_d,
                2,
                fgrain,
                fall,
                vec![],
                tr("Ada dolap tarafı kalınlaştırılmış dış ayak", "Thickened outer leg on cabinet side"),
                vec![],
            );
            boxes.push(rect_box(leg_outer_t, cab.height, body_d, cab_leg_cx, cab.height * 0.5, body_d * 0.5, fm_id, Part3DRole::EndPanel));
            add_hw("hw_selale_gonye_civata", tr("45° Şelale Gönye Birleştirme Cıvatası", "45° Waterfall Miter Bolt"), "adet", 8.0, 95.0);
        }

        if cab.plinth_height > 0.0 && cab.base_support != BaseSupportMode::None {
            let pb = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: 0.0, right: 0.0 };
            push_part(tr("Ada Ön Baza", "Island Front Plinth"), fm_id, fm_nm, t, cab_box_w, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
            boxes.push(rect_box(cab_box_w, cab.plinth_height, t, cab_cx, cab.plinth_height * 0.5, (body_d - 45.0).max(40.0), fm_id, Part3DRole::Plinth));
            add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", 4.0, 25.0);
        }

        // Drawers or Doors on the closed cabinet section (real cab_box_w width!)
        let gap = cab.door_gap.max(2.0);
        let eff_drw = cab.drawer_count.clamp(0, 5);
        let eff_drs = if eff_drw > 0 { 0 } else { cab.door_count.clamp(0, 4) };
        let front_cz = body_d + t * 0.5 + 2.0;

        if eff_drw > 0 {
            let fh = (box_h - (eff_drw + 1) as f32 * gap) / eff_drw as f32;
            let fh_top = if gola_base_tall { (fh - 28.0).max(80.0) } else { fh };
            let fw = (cab_box_w - 2.0 * gap).max(200.0);
            let sd_h = (fh - 45.0).clamp(80.0, 170.0);
            let dr_d = (body_d - 60.0).clamp(250.0, 500.0);
            let slide_gap = hp.slide_clearance_per_side_mm;
            let dr_iw = (cab_inner_w - 2.0 * slide_gap - 2.0 * t).max(100.0);
            if gola_base_tall {
                if eff_drw > 1 {
                    push_part(tr("Ada Çekmece Klapa", "Island Drawer Front"), fm_id, fm_nm, t, fw, fh, (eff_drw - 1) as usize, fgrain, fall, vec![], "", vec![]);
                }
                push_part(tr("Ada Üst Çekmece Klapa (Gola)", "Island Top Drawer Front (Gola)"), fm_id, fm_nm, t, fw, fh_top, 1, fgrain, fall, vec![], "", vec![]);
            } else {
                push_part(tr("Ada Çekmece Klapa", "Island Drawer Front"), fm_id, fm_nm, t, fw, fh, eff_drw as usize, fgrain, fall, vec![], "", vec![]);
            }
            push_part(tr("Ada Çekmece Yanı", "Island Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h, (eff_drw * 2) as usize, bgrain, bfront, vec![], "", vec![]);
            push_part(tr("Ada Çekmece Ön/Arka", "Island Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h, (eff_drw * 2) as usize, bgrain, bfront, vec![], "", vec![]);
            push_part(tr("Ada Çekmece Tabanı", "Island Drawer Bottom"), km_id, km_nm, bt, dr_d - 20.0, dr_iw + 10.0, eff_drw as usize, GrainDirection::None, noband, vec![], "", vec![]);
            add_hw(hp.brand.slide_hw_id(), hp.slide_label(), "takim", eff_drw as f32, hp.slide_unit_price);
            if !is_gola {
                add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", eff_drw as f32, 110.0);
            }
            for d in 0..eff_drw {
                let cur_fh = if gola_base_tall && d == eff_drw - 1 { fh_top } else { fh };
                let cy = cab.plinth_height + gap + d as f32 * (fh + gap) + cur_fh * 0.5;
                boxes.push(rect_box(fw, cur_fh, t, cab_cx, cy, front_cz, fm_id, Part3DRole::Drawer));
            }
        } else if eff_drs > 0 {
            let gola_deduct = if gola_base_tall { 28.0 } else { 0.0 };
            let dh = (box_h - 2.0 * gap - gola_deduct).max(120.0);
            let dw = (cab_box_w - (eff_drs + 1) as f32 * gap) / eff_drs as f32;
            push_part(tr("Ada Kapak", "Island Door"), fm_id, fm_nm, t, dh, dw, eff_drs as usize, fgrain, fall, door_ops(cab, dw, dh, "idr"), "", vec![]);
            add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", (eff_drs * 2) as f32, hp.hinge_unit_price);
            if !is_gola {
                add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", eff_drs as f32, 110.0);
            }
            for i in 0..eff_drs {
                let cx = cab_box_x0 + gap + dw * 0.5 + i as f32 * (dw + gap);
                let swing = if i % 2 == 0 { DoorSwing::Left } else { DoorSwing::Right };
                let px = if swing == DoorSwing::Right { cx + dw * 0.5 } else { cx - dw * 0.5 };
                boxes.push(Part3DBox {
                    w: dw, h: dh, d: t, cx, cy: cab.plinth_height + box_h * 0.5 - gola_deduct * 0.5, cz: front_cz,
                    material_id: fm_id.into(), role: Part3DRole::Door, door_swing: swing,
                    hinge_pivot: [px, cab.plinth_height + box_h - gola_deduct, front_cz],
                    appliance: ApplianceType::None, poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
                });
            }
        }

        // Gola channel on closed island cabinet section (Aluminum vs Wood)
        if gola_base_tall && (eff_drw > 0 || eff_drs > 0) {
            match cab.gola_mode {
                GolaSystemMode::AluminumProfile => {
                    boxes.push(rect_box(cab_box_w, 26.0, 24.0, cab_cx, cab.height - 14.0, body_d - 10.0, "gola_alu", Part3DRole::Rod));
                    add_hw("hw_gola_l_profil", tr("Gola L-Profil Alüminyum (mt)", "Gola L-Profile Aluminum (m)"), "metre", ((cab_box_w / 1000.0) * 100.0).round() / 100.0, 420.0);
                    add_hw("hw_gola_tapa", tr("Gola Köşe/Uç Tapası", "Gola Corner/End Cap"), "adet", 2.0, 35.0);
                }
                GolaSystemMode::WoodOverhang => {
                    push_part(
                        tr("Ahşap Gola Kanal Çıtası", "Wood/MDF Gola Channel Strip"),
                        fm_id,
                        fm_nm,
                        t,
                        cab_inner_w,
                        65.0,
                        1,
                        fgrain,
                        fall,
                        vec![],
                        tr("Alüminyum profilsiz ahşap Gola kanal arkası", "Wood/MDF recessed Gola channel backing"),
                        vec![],
                    );
                    boxes.push(rect_box(cab_inner_w, 65.0, t, cab_cx, cab.height - 32.5, body_d - 26.0 - t * 0.5, fm_id, Part3DRole::EndPanel));
                }
            }
        }

        if cab.use_minifix { add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", 12.0, 12.0); }
        if cab.use_dowels { add_hw("hw_kavela", tr("Ahşap Kavela (8×35mm)", "Wood Dowel (8×35mm)"), "adet", 12.0, 2.5); }

        return (parts, hw, boxes, notches);
    }

    // =========================================================================
    // B. OVEN TALL (4-Bölgeli Ankastre Fırın & Mikrodalga Boy Dolabı)
    // =========================================================================
    if cab.category == CabinetCategory::OvenTall {
        let plinth = cab.plinth_height.max(0.0);
        let oven_h = 595.0_f32;
        let mw_h = 380.0_f32;
        let base_h = cab.oven_base_height_mm.clamp(450.0, 900.0).min((box_h - oven_h - 2.0 * t).max(450.0));
        let base_top_y = plinth + base_h;
        let oven_y0 = base_top_y;
        let oven_y1 = oven_y0 + oven_h;
        let after_oven_y = oven_y1 + t;
        let rem_above_oven = cab.height - after_oven_y;
        let mw_active = cab.has_microwave_niche && rem_above_oven >= 560.0;
        let (mw_y0, mw_y1, upper_y0) = if mw_active {
            (after_oven_y, after_oven_y + mw_h, after_oven_y + mw_h + t)
        } else {
            (after_oven_y, after_oven_y, after_oven_y)
        };
        let upper_h = (cab.height - upper_y0).max(0.0);
        let vent_d = (body_d - 50.0).max(280.0);
        let vent_cz = 50.0 + vent_d * 0.5;

        // Side CNC ops: Minifix/Dowels at bottom, oven bottom shelf, oven top shelf, optional MW top shelf, ceiling
        let make_oven_side_ops = |tag: &str| -> Vec<DrillingOperation> {
            let mut ops = Vec::new();
            let mut idx = 1usize;
            let mut x_levels = vec![
                t * 0.5,
                (base_top_y - plinth - t * 0.5).clamp(t, box_h - t),
                (oven_y1 - plinth + t * 0.5).clamp(t, box_h - t),
                (box_h - t * 0.5).max(t),
            ];
            if mw_active {
                x_levels.push((mw_y1 - plinth + t * 0.5).clamp(t, box_h - t));
            }
            for x in x_levels {
                for y in [64.0_f32.min(body_d * 0.4), (body_d - 64.0).max(body_d * 0.6)] {
                    if cab.use_minifix {
                        ops.push(DrillingOperation {
                            id: format!("{}_{}_om{}", cab.id, tag, idx),
                            op_type: DrillingType::MinifixPin,
                            face: DrillingFace::Top,
                            x,
                            y,
                            x2: 0.0,
                            y2: 0.0,
                            diameter: 8.0,
                            width: 0.0,
                            depth: 11.0,
                            label: tr("Minifix Pim Ø8", "Minifix Bolt Ø8").into(),
                        });
                        idx += 1;
                    }
                    if cab.use_dowels {
                        let dy = if y < body_d * 0.5 { y + 32.0 } else { y - 32.0 };
                        ops.push(DrillingOperation {
                            id: format!("{}_{}_od{}", cab.id, tag, idx),
                            op_type: DrillingType::Dowel,
                            face: DrillingFace::Top,
                            x,
                            y: dy.clamp(16.0, (body_d - 16.0).max(16.0)),
                            x2: 0.0,
                            y2: 0.0,
                            diameter: 8.0,
                            width: 0.0,
                            depth: 12.0,
                            label: tr("Kavela Ø8", "Dowel Ø8").into(),
                        });
                        idx += 1;
                    }
                }
            }
            ops
        };

        // Full-height carcass sides, bottom, top
        let side_band = EdgeBandingSpec {
            top: 0.0,
            bottom: if plinth > 0.0 { cab.body_band_thickness } else { 0.0 },
            left: 0.0,
            right: cab.body_band_thickness,
        };
        push_part(tr("Sol Yan Dikme", "Left Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, make_oven_side_ops("oL"), &notch_note, vec![]);
        push_part(tr("Sağ Yan Dikme", "Right Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, make_oven_side_ops("oR"), &notch_note, vec![]);
        boxes.push(rect_box(t, box_h, body_d, t * 0.5, plinth + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
        boxes.push(rect_box(t, box_h, body_d, cab.width - t * 0.5, plinth + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));

        push_part(tr("Alt Tabla", "Bottom Panel"), bm_id, bm_nm, t, inner_w, body_d, 1, bgrain, bfront, horiz_ops(cab, inner_w, body_d, "obot"), &notch_note, vec![]);
        boxes.push(rect_box(inner_w, t, body_d, cab.width * 0.5, plinth + t * 0.5, body_d * 0.5, bm_id, Part3DRole::Body));

        push_part(tr("Üst Tabla", "Top Panel"), bm_id, bm_nm, t, inner_w, body_d, 1, bgrain, bfront, horiz_ops(cab, inner_w, body_d, "otop"), &notch_note, vec![]);
        boxes.push(rect_box(inner_w, t, body_d, cab.width * 0.5, cab.height - t * 0.5, body_d * 0.5, bm_id, Part3DRole::Body));

        // Plinth / Legs
        if plinth > 0.0 {
            let pb = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: 0.0, right: 0.0 };
            let leg_qty = if cab.width >= 1000.0 { 6.0 } else { 4.0 };
            match cab.base_support {
                BaseSupportMode::PlinthBoard => {
                    push_part(tr("Ön Baza", "Front Plinth"), fm_id, fm_nm, t, cab.width, plinth, 1, fgrain, pb, vec![], "", vec![]);
                    boxes.push(rect_box(cab.width, plinth, t, cab.width * 0.5, plinth * 0.5, (body_d - 45.0).max(40.0), fm_id, Part3DRole::Plinth));
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
                }
                BaseSupportMode::ContinuousPlinth => {
                    push_part(tr("Ön Baza (Birleşik Sıra)", "Front Plinth (Continuous Run)"), fm_id, fm_nm, t, cab.width, plinth, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                    add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
                }
                BaseSupportMode::VisibleLegs => {
                    let (lmat, lhw_id, lhw_name, lhw_price) = leg_style_spec(cab.leg_style);
                    let ix = 50.0_f32.min(cab.width * 0.25);
                    let iz = 50.0_f32.min(body_d * 0.25);
                    for &lx in &[ix, cab.width - ix] {
                        for &lz in &[iz, body_d - iz] {
                            boxes.push(rect_box(34.0, plinth, 34.0, lx, plinth * 0.5, lz, lmat, Part3DRole::Leg));
                        }
                    }
                    add_hw(lhw_id, lhw_name, "adet", leg_qty, lhw_price);
                }
                BaseSupportMode::None => {}
            }
        }

        // Zone 1 & Zone 2 ventilated dividers (50mm rear airflow chimney!)
        push_part(
            tr("Fırın Alt Tablası (Havalandırmalı)", "Oven Support Shelf (Ventilated)"),
            bm_id,
            bm_nm,
            t,
            inner_w,
            vent_d,
            1,
            bgrain,
            bfront,
            horiz_ops(cab, inner_w, vent_d, "ovb"),
            tr("50mm arka havalandırma boşluklu fırın taşıyıcı tabla", "Oven support shelf with 50mm rear ventilation gap"),
            vec![],
        );
        boxes.push(rect_box(inner_w, t, vent_d, cab.width * 0.5, base_top_y - t * 0.5, vent_cz, bm_id, Part3DRole::Body));

        push_part(
            tr("Fırın Üst Tablası (Havalandırmalı)", "Oven Top Shelf (Ventilated)"),
            bm_id,
            bm_nm,
            t,
            inner_w,
            vent_d,
            1,
            bgrain,
            bfront,
            horiz_ops(cab, inner_w, vent_d, "ovt"),
            tr("50mm arka havalandırma boşluklu fırın üst tablası", "Oven top shelf with 50mm rear ventilation gap"),
            vec![],
        );
        boxes.push(rect_box(inner_w, t, vent_d, cab.width * 0.5, oven_y1 + t * 0.5, vent_cz, bm_id, Part3DRole::Body));

        // Zone 1 Back Panel ONLY covering [plinth .. base_top_y]
        if cab.back_type != BackType::None {
            let bw = if cab.back_type == BackType::Groove { inner_w + 14.0 } else { cab.width - 4.0 };
            let bh = (base_h - 2.0 * t + if cab.back_type == BackType::Groove { 14.0 } else { 0.0 }).max(100.0);
            let back_z = 50.0 + if cab.back_type == BackType::Groove { 16.0 } else { bt * 0.5 };
            push_part(tr("Fırın Alt Bölme Arkalığı", "Oven Lower Compartment Back"), km_id, km_nm, bt, bh, bw, 1, GrainDirection::None, noband, vec![], tr("Alt bölme arkalığı (50mm hava bacalı)", "Lower compartment back (50mm air chimney)"), vec![]);
            boxes.push(rect_box(bw, bh, bt, cab.width * 0.5, plinth + base_h * 0.5, back_z, km_id, Part3DRole::Back));
        }

        // Zone 1 Fronts: Lower drawers (default 2 pot drawers) OR hinged doors spanning [plinth .. base_top_y]
        let gap = cab.door_gap.max(2.0);
        let mut total_hinges = 0i32;
        let mut total_handles = 0i32;
        let low_drawers = cab.drawer_count.clamp(0, 4);
        if low_drawers > 0 {
            let fh = ((base_h - (low_drawers + 1) as f32 * gap) / low_drawers as f32).max(110.0);
            let fw = (cab.width - 2.0 * gap).max(200.0);
            let sd_h = (fh - 45.0).clamp(80.0, 180.0);
            let dr_d = (vent_d - 40.0).clamp(250.0, 500.0);
            let dr_iw = (inner_w - 26.0 - 2.0 * t).max(100.0);
            push_part(tr("Fırın Alt Çekmece Klapa", "Oven Lower Drawer Front"), fm_id, fm_nm, t, fw, fh, low_drawers as usize, fgrain, fall, vec![], "", vec![]);
            push_part(tr("Çekmece Yanı", "Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h, (low_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
            push_part(tr("Çekmece Ön/Arka", "Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h, (low_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
            push_part(tr("Çekmece Tabanı", "Drawer Bottom"), km_id, km_nm, bt, dr_d - 20.0, dr_iw + 10.0, low_drawers as usize, GrainDirection::None, noband, vec![], "", vec![]);
            if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                total_handles += low_drawers;
            }
            let reg_left = t;
            let reg_right = cab.width - t;
            let reg_cx = cab.width * 0.5;
            let slide_gap = 13.0_f32;
            let dr_t = 16.0_f32.min(t);
            let dr_box_w = (inner_w - 2.0 * slide_gap).max(100.0);
            let dr_box_iw = (dr_box_w - 2.0 * dr_t).max(60.0);
            let front_cz = body_d + t * 0.5 + 2.0;
            let dr_front_z = front_cz - t * 0.5;
            let dr_actual_d = dr_d.min((dr_front_z - 64.0).max(140.0));
            let dr_cz = dr_front_z - dr_actual_d * 0.5;
            let dr_back_z = dr_front_z - dr_actual_d + dr_t * 0.5;
            let rail_cz = (body_d - 16.0 - dr_actual_d * 0.5).max(dr_actual_d * 0.5 + 56.0);
            for d in 0..low_drawers {
                let cy = plinth + gap + fh * 0.5 + d as f32 * (fh + gap);
                let klapa_bot = cy - fh * 0.5;
                let box_bot_y = (klapa_bot + 16.0)
                    .max(plinth + t + 12.0)
                    .min((base_top_y - t - sd_h - 8.0).max(plinth + t + 12.0));
                let box_cy = box_bot_y + sd_h * 0.5;
                boxes.push(rect_box(fw, fh, t, reg_cx, cy, front_cz, fm_id, Part3DRole::Drawer));
                boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_left + slide_gap + dr_t * 0.5, box_cy, dr_cz, bm_id, Part3DRole::Drawer));
                boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_right - slide_gap - dr_t * 0.5, box_cy, dr_cz, bm_id, Part3DRole::Drawer));
                boxes.push(rect_box(dr_box_iw, sd_h, dr_t, reg_cx, box_cy, dr_back_z, bm_id, Part3DRole::Drawer));
                let bot_d = (dr_actual_d - dr_t).max(80.0);
                boxes.push(rect_box(dr_box_iw + 8.0, bt, bot_d, reg_cx, box_bot_y + 12.0 + bt * 0.5, dr_front_z - bot_d * 0.5, km_id, Part3DRole::Drawer));
                let rail_y = box_bot_y + 18.0;
                boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_left + 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
                boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_right - 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
            }
        } else {
            let low_dcnt = cab.door_count.clamp(1, 2);
            let ldh = (base_h - 2.0 * gap).max(200.0);
            let ldw = (cab.width - (low_dcnt + 1) as f32 * gap) / low_dcnt as f32;
            let door_cz = body_d + t * 0.5 + 2.0;
            push_part(tr("Fırın Alt Dolap Kapağı", "Oven Lower Door"), fm_id, fm_nm, t, ldh, ldw, low_dcnt as usize, fgrain, fall, door_ops(cab, ldw, ldh, "oldr"), "", vec![]);
            total_hinges += low_dcnt * 2;
            if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                total_handles += low_dcnt;
            }
            for i in 0..low_dcnt {
                let cx = gap + ldw * 0.5 + i as f32 * (ldw + gap);
                let swing = if low_dcnt == 1 {
                    if cab.door_swing == DoorSwing::Right { DoorSwing::Right } else { DoorSwing::Left }
                } else if i == 0 {
                    DoorSwing::Left
                } else {
                    DoorSwing::Right
                };
                let px = if swing == DoorSwing::Right { cx + ldw * 0.5 } else { cx - ldw * 0.5 };
                boxes.push(Part3DBox {
                    w: ldw, h: ldh, d: t, cx, cy: plinth + base_h * 0.5, cz: door_cz,
                    material_id: fm_id.into(),
                    role: if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door },
                    door_swing: swing,
                    hinge_pivot: [px, base_top_y, door_cz],
                    appliance: ApplianceType::None, poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
                });
            }
        }

        // Zone 2 — Built-In Oven Niche (exact 595mm clear height, NO back panel!)
        let ov_d = (body_d - 50.0).clamp(420.0, 560.0);
        let ov_cz = (body_d - ov_d * 0.5 + 16.0).max(50.0 + ov_d * 0.5);
        boxes.push(Part3DBox {
            appliance: ApplianceType::Oven,
            ..rect_box((inner_w - 4.0).max(400.0), oven_h, ov_d, cab.width * 0.5, oven_y0 + oven_h * 0.5, ov_cz, "app_dark", Part3DRole::Appliance)
        });

        // Zone 3 — Optional Built-In Microwave Niche (exact 380mm clear height, NO back panel!)
        if mw_active {
            push_part(
                tr("Mikrodalga Üst Tablası (Havalandırmalı)", "Microwave Top Shelf (Ventilated)"),
                bm_id,
                bm_nm,
                t,
                inner_w,
                vent_d,
                1,
                bgrain,
                bfront,
                horiz_ops(cab, inner_w, vent_d, "mwt"),
                tr("50mm arka havalandırma boşluklu mikrodalga üst tablası", "Microwave top shelf with 50mm rear ventilation gap"),
                vec![],
            );
            boxes.push(rect_box(inner_w, t, vent_d, cab.width * 0.5, mw_y1 + t * 0.5, vent_cz, bm_id, Part3DRole::Body));

            let mw_d = (body_d - 120.0).clamp(320.0, 440.0);
            let mw_cz = (body_d - mw_d * 0.5 + 16.0).max(50.0 + mw_d * 0.5);
            boxes.push(Part3DBox {
                appliance: ApplianceType::Microwave,
                ..rect_box((inner_w - 4.0).max(400.0), mw_h, mw_d, cab.width * 0.5, mw_y0 + mw_h * 0.5, mw_cz, "app_dark", Part3DRole::Appliance)
            });
        }

        // Zone 4 — Upper Storage Cabinet [upper_y0 .. cab.height]
        let mut upper_shelves = 0i32;
        if upper_h >= 160.0 {
            if cab.back_type != BackType::None {
                let bw = if cab.back_type == BackType::Groove { inner_w + 14.0 } else { cab.width - 4.0 };
                let bh = (upper_h - t + if cab.back_type == BackType::Groove { 14.0 } else { -4.0 }).max(80.0);
                let back_z = 50.0 + if cab.back_type == BackType::Groove { 16.0 } else { bt * 0.5 };
                push_part(tr("Fırın Üst Dolap Arkalığı", "Oven Upper Cabinet Back"), km_id, km_nm, bt, bh, bw, 1, GrainDirection::None, noband, vec![], tr("Üst dolap arkalığı (50mm hava bacalı)", "Upper cabinet back (50mm air chimney)"), vec![]);
                boxes.push(rect_box(bw, bh, bt, cab.width * 0.5, upper_y0 + upper_h * 0.5, back_z, km_id, Part3DRole::Back));
            }
            let max_sh = if upper_h < 420.0 { 0 } else if upper_h < 680.0 { 1 } else { 2 };
            upper_shelves = cab.shelf_count.clamp(0, max_sh);
            if upper_shelves > 0 {
                let sd = (vent_d - 36.0).max(160.0);
                let sw = (inner_w - 2.0).max(80.0);
                let u_inner_h = (upper_h - t).max(120.0);
                let step = u_inner_h / (upper_shelves as f32 + 1.0);
                push_part(tr("Üst Bölme Rafı", "Upper Compartment Shelf"), bm_id, bm_nm, t, sw, sd, upper_shelves as usize, bgrain, bfront, vec![], "", vec![]);
                for s in 1..=upper_shelves {
                    let sy = upper_y0 + step * s as f32;
                    boxes.push(rect_box(sw, t, sd, cab.width * 0.5, sy, 50.0 + 24.0 + sd * 0.5, bm_id, Part3DRole::Shelf));
                }
            }
            let u_dcnt = cab.door_count.clamp(0, 2);
            if u_dcnt > 0 {
                let udh = (upper_h - 2.0 * gap).max(120.0);
                let udw = (cab.width - (u_dcnt + 1) as f32 * gap) / u_dcnt as f32;
                let door_cz = body_d + t * 0.5 + 2.0;
                let u_is_lift = u_dcnt == 1 && (cab.door_swing == DoorSwing::Lift || upper_h <= 420.0);
                push_part(
                    tr("Fırın Üst Dolap Kapağı", "Oven Upper Cabinet Door"),
                    fm_id,
                    fm_nm,
                    t,
                    udh,
                    udw,
                    u_dcnt as usize,
                    fgrain,
                    fall,
                    door_ops(cab, udw, udh, "oudr"),
                    tr("Üst depolama kapağı", "Upper storage door"),
                    vec![],
                );
                total_hinges += u_dcnt * if udh >= 1000.0 { 3 } else { 2 };
                if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                    total_handles += u_dcnt;
                }
                for i in 0..u_dcnt {
                    let cx = gap + udw * 0.5 + i as f32 * (udw + gap);
                    let swing = if u_is_lift {
                        DoorSwing::Lift
                    } else if u_dcnt == 1 {
                        if cab.door_swing == DoorSwing::Right { DoorSwing::Right } else { DoorSwing::Left }
                    } else if i == 0 {
                        DoorSwing::Left
                    } else {
                        DoorSwing::Right
                    };
                    let px = if swing == DoorSwing::Lift { cx } else if swing == DoorSwing::Right { cx + udw * 0.5 } else { cx - udw * 0.5 };
                    boxes.push(Part3DBox {
                        w: udw, h: udh, d: t, cx, cy: upper_y0 + upper_h * 0.5, cz: door_cz,
                        material_id: fm_id.into(),
                        role: if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door },
                        door_swing: swing,
                        hinge_pivot: [px, cab.height - gap, door_cz],
                        appliance: ApplianceType::None, poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
                    });
                }
            }
        }

        // Optional Decorative End Panels
        let ep_d = body_d + t + 2.0;
        for (is_left, ep_mode) in [(true, cab.left_end_panel), (false, cab.right_end_panel)] {
            if ep_mode == EndPanelMode::None { continue; }
            let ep_t = if ep_mode == EndPanelMode::GlassSide { 6.0 } else { t };
            let (ep_h, ep_cy) = if ep_mode == EndPanelMode::FullToFloor { (cab.height, cab.height * 0.5) } else { (box_h, plinth + box_h * 0.5) };
            let ep_cx = if is_left { -ep_t * 0.5 } else { cab.width + ep_t * 0.5 };
            let part_label = if is_left { tr("Sol Dekoratif Yan Kapama", "Left Decorative End Panel") } else { tr("Sağ Dekoratif Yan Kapama", "Right Decorative End Panel") };
            if ep_mode == EndPanelMode::GlassSide {
                let (cmid, cmnm) = materials.iter().find(|m| m.id == "mat_cam_6").map(|m| (m.id.as_str(), m.name.as_str())).unwrap_or(("glass_clear", tr("6mm Temperli Şeffaf Cam", "6mm Tempered Clear Glass")));
                push_part(part_label, cmid, cmnm, ep_t, ep_h, ep_d, 1, GrainDirection::None, noband, vec![], tr("Camlı yan panel", "Glass side panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_d * 0.5, "glass_clear", Part3DRole::Glass));
            } else {
                push_part(part_label, fm_id, fm_nm, ep_t, ep_h, ep_d, 1, fgrain, fall, vec![], tr("Boy dolap yan kapama", "Tall cabinet end panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_d * 0.5, fm_id, Part3DRole::EndPanel));
            }
        }

        // Hardware BOM
        add_hw("hw_firin_havalandirma", tr("Ankastre Fırın Havalandırma Kanalı", "Built-In Oven Ventilation Duct"), "adet", 1.0, 195.0);
        if low_drawers > 0 { add_hw(hp.brand.slide_hw_id(), hp.slide_label(), "takim", low_drawers as f32, hp.slide_unit_price); }
        if total_hinges > 0 { add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", total_hinges as f32, hp.hinge_unit_price); }
        if cab.use_minifix { add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", if mw_active { 20.0 } else { 16.0 }, 12.0); }
        if cab.use_dowels { add_hw("hw_kavela", tr("Ahşap Kavela (8×35mm)", "Wood Dowel (8×35mm)"), "adet", if mw_active { 20.0 } else { 16.0 }, 2.5); }
        if cab.use_shelf_pins && upper_shelves > 0 { add_hw("hw_raf_pimi", tr("Metal Raf Pimi", "Metal Shelf Pin"), "adet", (upper_shelves * 4) as f32, 4.0); }
        if total_handles > 0 { add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", total_handles as f32, 110.0); }

        if cab.crown_mode == TrimJoinMode::PerModule {
            let ch = cab.crown_height_mm.clamp(30.0, 120.0);
            let ret_h = (ch - 0.4).max(20.0);
            push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, cab.width + 16.0, ch, 1, fgrain, fall, vec![], tr("Modül bazlı üst taç profili", "Per-module top crown molding"), vec![]);
            push_part(tr("Üst Taç Profili (Yan)", "Top Crown Molding (Side Return)"), fm_id, fm_nm, t, body_d + 16.0, ch, 2, fgrain, fall, vec![], tr("Modül bazlı üst taç yan dönüş", "Per-module crown side return"), vec![]);
            boxes.push(rect_box(cab.width + 16.0, ch, 38.0, cab.width * 0.5, cab.height + ch * 0.5, body_d + 8.0, fm_id, Part3DRole::Crown));
            boxes.push(rect_box(32.0, ret_h, body_d + 16.0, 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
            boxes.push(rect_box(32.0, ret_h, body_d + 16.0, cab.width - 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
            add_hw("hw_tac_profili", tr("Üst Taç Profili Bağlantısı", "Crown Molding Mounting Kit"), "takim", 1.0, 65.0);
        }

        return (parts, hw, boxes, notches);
    }

    // =========================================================================
    // C. DISHWASHER (Gerçek Ankastre Bulaşık Makinesi Nişi — NO Carcass Box!)
    // =========================================================================
    if cab.category == CabinetCategory::Dishwasher {
        let gap = cab.door_gap.max(2.0);
        let dw = (cab.width - 2.0 * gap).max(300.0);
        let dh = if cab.dishwasher_fully_integrated {
            (box_h - 2.0 * gap).max(400.0)
        } else {
            (box_h - 140.0).max(400.0)
        };
        let door_cy = cab.plinth_height + gap + dh * 0.5;
        let door_cz = body_d + t * 0.5 + 2.0;

        // 1 Front Appliance Door Panel ONLY (4-edge PVC, ZERO cup hinges!)
        push_part(
            tr("Bulaşık Makinesi Ankastre Kapağı", "Integrated Dishwasher Door Panel"),
            fm_id,
            fm_nm,
            t,
            dh,
            dw,
            1,
            fgrain,
            fall,
            handle_only_ops(cab, dw, dh, "dw"),
            tr("Ankastre bulaşık makinesi ön kapağı (menteşesiz montaj)", "Built-in dishwasher front panel (no cup hinges)"),
            vec![],
        );
        boxes.push(Part3DBox {
            w: dw,
            h: dh,
            d: t,
            cx: cab.width * 0.5,
            cy: door_cy,
            cz: door_cz,
            material_id: fm_id.into(),
            role: Part3DRole::Door,
            door_swing: cab.door_swing,
            hinge_pivot: [cab.width * 0.5, cab.plinth_height + gap, door_cz],
            appliance: ApplianceType::None,
            poly: vec![],
            poly_plane: 0,
            extrude_depth: 0.0,
            poly_origin: [0.0; 3],
            rot_y_deg: 0.0,
        });

        // 3D Dishwasher unit recessed directly on the floor inside the niche
        let app_d = (body_d - 16.0).max(420.0);
        let app_h = (cab.height - 8.0).max(600.0);
        boxes.push(Part3DBox {
            appliance: ApplianceType::Dishwasher,
            ..rect_box((cab.width - 6.0).max(400.0), app_h, app_d, cab.width * 0.5, app_h * 0.5, app_d * 0.5, "app_inox", Part3DRole::Appliance)
        });

        // Visible inox control panel strip at top when semi-integrated (!dishwasher_fully_integrated)
        if !cab.dishwasher_fully_integrated {
            let ctrl_h = (cab.height - (cab.plinth_height + gap + dh) - gap).clamp(90.0, 140.0);
            let ctrl_cy = cab.height - gap - ctrl_h * 0.5;
            boxes.push(Part3DBox {
                appliance: ApplianceType::Dishwasher,
                ..rect_box(dw, ctrl_h, t, cab.width * 0.5, ctrl_cy, door_cz, "app_inox", Part3DRole::Appliance)
            });
        }

        // Decorative End Support Panels ONLY when explicitly set (e.g. exposed end countertop support!)
        let ep_d = body_d + t + 2.0;
        for (is_left, ep_mode) in [(true, cab.left_end_panel), (false, cab.right_end_panel)] {
            if ep_mode == EndPanelMode::None { continue; }
            let ep_t = if ep_mode == EndPanelMode::GlassSide { 6.0 } else { t };
            // On Dishwasher, support end panels extend to floor (cab.height) to physically carry the countertop
            let ep_h = cab.height;
            let ep_cy = cab.height * 0.5;
            let ep_cx = if is_left { -ep_t * 0.5 } else { cab.width + ep_t * 0.5 };
            let part_label = if is_left { tr("Sol Dekoratif Yan Kapama", "Left Decorative End Panel") } else { tr("Sağ Dekoratif Yan Kapama", "Right Decorative End Panel") };
            if ep_mode == EndPanelMode::GlassSide {
                let (cmid, cmnm) = materials.iter().find(|m| m.id == "mat_cam_6").map(|m| (m.id.as_str(), m.name.as_str())).unwrap_or(("glass_clear", tr("6mm Temperli Şeffaf Cam", "6mm Tempered Clear Glass")));
                push_part(part_label, cmid, cmnm, ep_t, ep_h, ep_d, 1, GrainDirection::None, noband, vec![], tr("Camlı yan panel", "Glass side panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_d * 0.5, "glass_clear", Part3DRole::Glass));
            } else {
                push_part(part_label, fm_id, fm_nm, ep_t, ep_h, ep_d, 1, fgrain, fall, vec![], tr("Bulaşık makinesi tezgah destek yan paneli", "Dishwasher countertop support end panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_d * 0.5, fm_id, Part3DRole::EndPanel));
            }
        }

        // Hardware BOM: mounting kit + handle (ZERO cup hinges, ZERO Minifix!)
        add_hw("hw_bm_montaj", tr("Ankastre Bulaşık Makinesi Kapak Montaj Kiti", "Integrated Dishwasher Door Mounting Kit"), "takim", 1.0, 180.0);
        if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
            add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", 1.0, 110.0);
        }

        return (parts, hw, boxes, notches);
    }

    // STANDARD / INTERCHANGEABLE / APPLIANCE / WARDROBE / CUSTOM / NOTCHED
    let side_band = EdgeBandingSpec { top: 0.0, bottom: if cab.plinth_height > 0.0 { cab.body_band_thickness } else { 0.0 }, left: 0.0, right: cab.body_band_thickness };
    let side_note = if gola_base_tall {
        let gtxt = tr("Gola L-Profil Kertmesi 56x26mm", "Gola L-Profile Notch 56x26mm");
        if notch_note.is_empty() {
            gtxt.to_string()
        } else {
            format!("{} · {}", notch_note, gtxt)
        }
    } else {
        notch_note.clone()
    };
    push_part(tr("Sol Yan Dikme", "Left Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, side_ops(cab, box_h, body_d, "L"), &side_note, vec![]);
    push_part(tr("Sağ Yan Dikme", "Right Side Panel"), bm_id, bm_nm, t, box_h, body_d, 1, bgrain, side_band, side_ops(cab, box_h, body_d, "R"), &side_note, vec![]);
    boxes.push(rect_box(t, box_h, body_d, t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideLeft));
    boxes.push(rect_box(t, box_h, body_d, cab.width - t * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, bm_id, Part3DRole::SideRight));

    let is_short_back = cab.back_type == BackType::RebatedShort
        && !(cab.category == CabinetCategory::Sink && cab.sink_plumbing_open_back);
    let horz_d = if is_short_back { (body_d - 15.0).max(120.0) } else { body_d };
    let horz_cz = if is_short_back { 15.0 + horz_d * 0.5 } else { body_d * 0.5 };

    let h_contour = notches.iter().find(|n| n.corner == 0 || n.corner == 1).map(|n| build_notched_rect(inner_w, horz_d, n.corner, n.notch_w, n.notch_d)).unwrap_or_default();
    if is_hood_module {
        let cut_note = if is_en() {
            format!(
                "Hood cutout: {:.0}×{:.0}mm",
                (cab.width - 80.0).max(200.0),
                (body_d - 60.0).max(150.0)
            )
        } else {
            format!(
                "Davlumbaz kesimi: {:.0}×{:.0}mm",
                (cab.width - 80.0).max(200.0),
                (body_d - 60.0).max(150.0)
            )
        };
        let mut hbot_ops = horiz_ops(cab, inner_w, body_d, "hbot");
        if cab.led_channel_enabled {
            let led_y = (body_d - 55.0).clamp(24.0, (body_d - 24.0).max(24.0));
            hbot_ops.push(DrillingOperation {
                id: format!("{}_hbot_led", cab.id),
                op_type: DrillingType::Groove,
                face: DrillingFace::Top,
                x: 12.0_f32.min(inner_w * 0.25),
                y: led_y,
                x2: (inner_w - 12.0).max(20.0),
                y2: led_y,
                diameter: 0.0,
                width: 16.0,
                depth: 8.0,
                label: tr("LED Kanalı 16x8mm", "LED Channel 16x8mm").into(),
            });
        }
        push_part(tr("Davlumbaz Alt Tablası (Kesimli)", "Hood Bottom Panel (Cutout)"), bm_id, bm_nm, t, inner_w, body_d, 1, bgrain, bfront, hbot_ops, &cut_note, h_contour.clone());
        let bot_y = cab.plinth_height + 48.0 + t * 0.5;
        if !h_contour.is_empty() {
            boxes.push(Part3DBox { w: inner_w, h: t, d: body_d, cx: 0.0, cy: bot_y + t * 0.5, cz: 0.0, material_id: bm_id.into(), role: Part3DRole::Body, door_swing: DoorSwing::Double, hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: h_contour.clone(), poly_plane: 1, extrude_depth: t, poly_origin: [t, bot_y + t * 0.5, 0.0], rot_y_deg: 0.0 });
        } else {
            boxes.push(rect_box(inner_w, t, body_d, cab.width * 0.5, bot_y, body_d * 0.5, bm_id, Part3DRole::Body));
        }
    } else {
        let bot_note = if cab.category == CabinetCategory::Sink && cab.sink_alu_tray {
            let tray_txt = tr("Alüminyum evye taban koruyucu tepsi", "Aluminum sink base drip tray");
            if notch_note.is_empty() {
                tray_txt.to_string()
            } else {
                format!("{} · {}", notch_note, tray_txt)
            }
        } else {
            notch_note.clone()
        };
        let mut bot_ops = horiz_ops(cab, inner_w, body_d, "bot");
        if cab.led_channel_enabled && !is_wardrobe_led_cat(cab.category) {
            let led_y = (body_d - 55.0).clamp(24.0, (body_d - 24.0).max(24.0));
            bot_ops.push(DrillingOperation {
                id: format!("{}_bot_led", cab.id),
                op_type: DrillingType::Groove,
                face: DrillingFace::Top,
                x: 12.0_f32.min(inner_w * 0.25),
                y: led_y,
                x2: (inner_w - 12.0).max(20.0),
                y2: led_y,
                diameter: 0.0,
                width: 16.0,
                depth: 8.0,
                label: tr("LED Kanalı 16x8mm", "LED Channel 16x8mm").into(),
            });
        }
        push_part(tr("Alt Tabla", "Bottom Panel"), bm_id, bm_nm, t, inner_w, horz_d, 1, bgrain, bfront, bot_ops, &bot_note, h_contour.clone());
        if !h_contour.is_empty() {
            boxes.push(Part3DBox { w: inner_w, h: t, d: horz_d, cx: 0.0, cy: cab.plinth_height + t, cz: if is_short_back { 15.0 } else { 0.0 }, material_id: bm_id.into(), role: Part3DRole::Body, door_swing: DoorSwing::Double, hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: h_contour.clone(), poly_plane: 1, extrude_depth: t, poly_origin: [t, cab.plinth_height + t, if is_short_back { 15.0 } else { 0.0 }], rot_y_deg: 0.0 });
        } else {
            boxes.push(rect_box(inner_w, t, horz_d, cab.width * 0.5, cab.plinth_height + t * 0.5, horz_cz, bm_id, Part3DRole::Body));
        }
        if cab.category == CabinetCategory::Sink && cab.sink_alu_tray {
            add_hw("hw_evye_alu_tepsi", tr("Alüminyum Evye Taban Koruyucu", "Aluminum Sink Base Liner Tray"), "adet", 1.0, 480.0);
            boxes.push(rect_box((inner_w - 4.0).max(80.0), 3.0, (body_d - 24.0).max(120.0), cab.width * 0.5, cab.plinth_height + t + 1.5, body_d * 0.5 + 4.0, "app_inox", Part3DRole::Rod));
        }
    }

    let is_sink_vertical_rails = (cab.category == CabinetCategory::Sink
        || cab.appliance == ApplianceType::Sink)
        && matches!(cab.top_panel_mode, TopPanelMode::Auto | TopPanelMode::Stretchers);

    let eff_top_mode = if is_sink_vertical_rails {
        TopPanelMode::Stretchers
    } else {
        match cab.top_panel_mode {
            TopPanelMode::Auto => {
                if cab.category.is_base_countertop() || cab.category == CabinetCategory::Vanity {
                    TopPanelMode::Stretchers
                } else {
                    TopPanelMode::SolidTop
                }
            }
            other => other,
        }
    };

    match eff_top_mode {
        TopPanelMode::Stretchers => {
            if is_sink_vertical_rails {
                let sink_rail_band = EdgeBandingSpec {
                    top: cab.body_band_thickness,
                    bottom: cab.body_band_thickness,
                    left: 0.0,
                    right: 0.0,
                };
                push_part(
                    tr("Evye Ön/Arka Düşey Kayıt (100mm)", "Sink Front/Rear Vertical Rail (100mm)"),
                    bm_id,
                    bm_nm,
                    t,
                    inner_w,
                    100.0,
                    2,
                    bgrain,
                    sink_rail_band,
                    sink_vertical_rail_ops(cab, inner_w, "svr"),
                    tr("Evye haznesi için düşey (dik) üst bağlantı kayıdı", "Upright vertical top connecting rail for sink basin clearance"),
                    vec![],
                );
                // 2 upright vertical rails (w = inner_w, h = 100mm, d = t) under top edge
                boxes.push(rect_box(inner_w, 100.0, t, cab.width * 0.5, cab.height - 50.0, t * 0.5, bm_id, Part3DRole::Body));
                boxes.push(rect_box(inner_w, 100.0, t, cab.width * 0.5, cab.height - 50.0, body_d - t * 0.5, bm_id, Part3DRole::Body));
            } else {
                push_part(tr("Üst Kayıt (Ön + Arka)", "Top Stretcher (Front + Rear)"), bm_id, bm_nm, t, inner_w, 100.0, 2, bgrain, bfront, horiz_ops(cab, inner_w, 100.0, "str"), "", vec![]);
                boxes.push(rect_box(inner_w, t, 100.0, cab.width * 0.5, cab.height - t * 0.5, 70.0, bm_id, Part3DRole::Body));
                boxes.push(rect_box(inner_w, t, 100.0, cab.width * 0.5, cab.height - t * 0.5, body_d - 50.0, bm_id, Part3DRole::Body));
            }
        }
        TopPanelMode::SolidTop | TopPanelMode::Auto => {
            push_part(tr("Üst Tabla", "Top Panel"), bm_id, bm_nm, t, inner_w, horz_d, 1, bgrain, bfront, horiz_ops(cab, inner_w, horz_d, "top"), &notch_note, h_contour.clone());
            if !h_contour.is_empty() {
                boxes.push(Part3DBox { w: inner_w, h: t, d: horz_d, cx: 0.0, cy: cab.height, cz: if is_short_back { 15.0 } else { 0.0 }, material_id: bm_id.into(), role: Part3DRole::Body, door_swing: DoorSwing::Double, hinge_pivot: [0.0; 3], appliance: ApplianceType::None, poly: h_contour, poly_plane: 1, extrude_depth: t, poly_origin: [t, cab.height, if is_short_back { 15.0 } else { 0.0 }], rot_y_deg: 0.0 });
            } else {
                boxes.push(rect_box(inner_w, t, horz_d, cab.width * 0.5, cab.height - t * 0.5, horz_cz, bm_id, Part3DRole::Body));
            }
        }
        TopPanelMode::Open => {}
    }

    if cab.category == CabinetCategory::Sink && cab.sink_plumbing_open_back {
        // Plumbing open back: replace full back panel with a 140mm lower rear connecting rail
        let rail_h = 140.0_f32;
        let rail_band = EdgeBandingSpec {
            top: cab.body_band_thickness,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
        };
        push_part(
            tr("Evye Arka Tesisat Alt Kaydı", "Sink Rear Lower Plumbing Rail"),
            bm_id,
            bm_nm,
            t,
            inner_w,
            rail_h,
            1,
            bgrain,
            rail_band,
            hood_rail_ops(cab, inner_w, rail_h, "spr"),
            tr("Açık tesisat arkası (sıcak/soğuk su vanaları ve sifon erişimi için)", "Open plumbing back for hot/cold water valves and trap access"),
            vec![],
        );
        boxes.push(rect_box(inner_w, rail_h, t, cab.width * 0.5, cab.plinth_height + t + rail_h * 0.5, t * 0.5, bm_id, Part3DRole::Body));
    } else if cab.back_type != BackType::None && cab.category != CabinetCategory::Fridge {
        let bw = if matches!(cab.back_type, BackType::Groove | BackType::RebatedShort) { inner_w + 14.0 } else { cab.width - 4.0 };
        let bh = if cab.back_type == BackType::Groove { box_h - 2.0 * t + 14.0 } else { box_h - 4.0 };
        let back_z = match cab.back_type {
            BackType::Groove => 16.0,
            BackType::RebatedShort => 15.0 - bt * 0.5,
            _ => bt * 0.5,
        };
        push_part(tr("Arkalık Paneli", "Back Panel"), km_id, km_nm, bt, bh, bw, 1, GrainDirection::None, noband, vec![], "", vec![]);
        boxes.push(rect_box(bw, bh, bt, cab.width * 0.5, cab.plinth_height + box_h * 0.5, back_z, km_id, Part3DRole::Back));
    }

    if cab.plinth_height > 0.0 {
        let pb = EdgeBandingSpec { top: cab.front_band_thickness, bottom: cab.front_band_thickness, left: 0.0, right: 0.0 };
        let leg_qty = if cab.width >= 1000.0 { 6.0 } else { 4.0 };
        match cab.base_support {
            BaseSupportMode::PlinthBoard => {
                push_part(tr("Ön Baza", "Front Plinth"), fm_id, fm_nm, t, cab.width, cab.plinth_height, 1, fgrain, pb, vec![], "", vec![]);
                boxes.push(rect_box(cab.width, cab.plinth_height, t, cab.width * 0.5, cab.plinth_height * 0.5, (body_d - 45.0).max(40.0), fm_id, Part3DRole::Plinth));
                add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
            }
            BaseSupportMode::ContinuousPlinth => {
                push_part(tr("Ön Baza (Birleşik Sıra)", "Front Plinth (Continuous Run)"), fm_id, fm_nm, t, cab.width, cab.plinth_height, 1, fgrain, pb, vec![], tr("Birleşik sıra baza", "Continuous run plinth"), vec![]);
                add_hw("hw_baza_ayagi", tr("Ayarlı Baza Ayağı", "Adjustable Plinth Foot"), "adet", leg_qty, 25.0);
            }
            BaseSupportMode::VisibleLegs => {
                let (lmat, lhw_id, lhw_name, lhw_price) = leg_style_spec(cab.leg_style);
                let ix = 50.0_f32.min(cab.width * 0.25);
                let iz = 50.0_f32.min(body_d * 0.25);
                let xs: Vec<f32> = if cab.width >= 1000.0 {
                    vec![ix, cab.width * 0.5, cab.width - ix]
                } else {
                    vec![ix, cab.width - ix]
                };
                for &lx in &xs {
                    for &lz in &[iz, body_d - iz] {
                        boxes.push(rect_box(34.0, cab.plinth_height, 34.0, lx, cab.plinth_height * 0.5, lz, lmat, Part3DRole::Leg));
                    }
                }
                add_hw(lhw_id, lhw_name, "adet", leg_qty, lhw_price);
            }
            BaseSupportMode::None => {}
        }
    }

    let sections = cab.section_count.clamp(1, 6);
    let inner_h = if eff_top_mode == TopPanelMode::Open {
        (box_h - t).max(80.0)
    } else {
        (box_h - 2.0 * t).max(80.0)
    };
    let sec_w = ((inner_w - (sections - 1) as f32 * t) / sections as f32).max(40.0);
    if sections > 1 {
        let div_d = (body_d - 40.0).max(80.0);
        push_part(tr("İç Bölme Dikme", "Internal Divider"), bm_id, bm_nm, t, inner_h, div_d, (sections - 1) as usize, bgrain, bfront, vec![], "", vec![]);
        for i in 1..sections {
            let cx = t + i as f32 * sec_w + (i as f32 - 0.5) * t;
            boxes.push(rect_box(t, inner_h, div_d, cx, cab.plinth_height + t + inner_h * 0.5, div_d * 0.5 + 20.0, bm_id, Part3DRole::Body));
        }
    }
    if cab.has_hanging_rod {
        let rl = (if sections > 1 { sec_w } else { inner_w }) - 6.0;
        boxes.push(rect_box(rl, 24.0, 24.0, t + sec_w * 0.5, cab.plinth_height + box_h - 180.0, body_d * 0.52, "metal_chrome", Part3DRole::Rod));
        add_hw("hw_aski_borusu", tr("Krom Askı Borusu", "Chrome Hanging Rod"), "metre", rl / 1000.0, 180.0);
    }

    let total_shelves = if cab.shelf_count > 0 { cab.shelf_count * sections } else { 0 };
    let is_glass_shelf = matches!(cab.shelf_mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass);
    if total_shelves > 0 {
        let sd = if is_short_back { (body_d - 25.0).max(120.0) } else { (body_d - 36.0).max(120.0) };
        let sw = if is_short_back { sec_w.max(80.0) } else { (sec_w - 2.0).max(80.0) };
        let (part_name, cut_mid, cut_mnm, box_mid, sh_t, sh_grain, sh_band, sh_role) = match cab.shelf_mode {
            ShelfMaterialMode::Body => {
                let st = if cab.shelf_thickness > 2.0 { cab.shelf_thickness } else { t };
                (tr("Hareketli Raf", "Adjustable Shelf"), bm_id, bm_nm, bm_id, st, bgrain, bfront, Part3DRole::Shelf)
            }
            ShelfMaterialMode::Front => {
                let st = if cab.shelf_thickness > 2.0 { cab.shelf_thickness } else { t };
                let front_edge = EdgeBandingSpec { top: cab.front_band_thickness, bottom: 0.0, left: 0.0, right: 0.0 };
                (tr("Hareketli Raf (Kapak Rengi)", "Adjustable Shelf (Front Match)"), fm_id, fm_nm, fm_id, st, fgrain, front_edge, Part3DRole::Shelf)
            }
            ShelfMaterialMode::ClearGlass => {
                let st = if cab.shelf_thickness > 2.0 { cab.shelf_thickness } else { 6.0 };
                let (cmid, cmnm) = materials
                    .iter()
                    .find(|m| m.id == "mat_cam_6")
                    .map(|m| (m.id.as_str(), m.name.as_str()))
                    .unwrap_or(("glass_clear", tr("6mm Temperli Şeffaf Cam", "6mm Tempered Clear Glass")));
                (tr("Temperli Cam Raf (6mm)", "Tempered Glass Shelf (6mm)"), cmid, cmnm, "glass_clear", st, GrainDirection::None, noband, Part3DRole::GlassShelf)
            }
            ShelfMaterialMode::SmokedGlass => {
                let st = if cab.shelf_thickness > 2.0 { cab.shelf_thickness } else { 6.0 };
                let (cmid, cmnm) = materials
                    .iter()
                    .find(|m| m.id == "mat_cam_fume_6")
                    .map(|m| (m.id.as_str(), m.name.as_str()))
                    .unwrap_or(("glass_smoked", tr("6mm Füme Temperli Cam", "6mm Smoked Tempered Glass")));
                (tr("Füme Cam Raf (6mm)", "Smoked Glass Shelf (6mm)"), cmid, cmnm, "glass_smoked", st, GrainDirection::None, noband, Part3DRole::GlassShelf)
            }
            ShelfMaterialMode::Custom => {
                let custom_mat = if !cab.shelf_material_id.is_empty() {
                    materials.iter().find(|m| m.id == cab.shelf_material_id)
                } else {
                    None
                };
                let (cmid, cmnm, cgrain, cthick) = match custom_mat {
                    Some(m) => (
                        m.id.as_str(),
                        m.name.as_str(),
                        if m.has_grain { GrainDirection::Length } else { GrainDirection::None },
                        if m.thickness > 2.0 { m.thickness } else { t },
                    ),
                    None => (bm_id, bm_nm, bgrain, t),
                };
                let st = if cab.shelf_thickness > 2.0 { cab.shelf_thickness } else { cthick };
                (tr("Özel Hareketli Raf", "Custom Adjustable Shelf"), cmid, cmnm, cmid, st, cgrain, bfront, Part3DRole::Shelf)
            }
        };

        push_part(part_name, cut_mid, cut_mnm, sh_t, sw, sd, total_shelves as usize, sh_grain, sh_band, vec![], "", vec![]);
        let step = inner_h / (cab.shelf_count as f32 + 1.0);
        let pin_z_rear = (24.0_f32 + 46.0).min(24.0 + sd * 0.3);
        let pin_z_front = (24.0 + sd - 46.0).max(pin_z_rear + 40.0);
        for sec_idx in 0..sections {
            let sec_left_x = t + sec_idx as f32 * (sec_w + t);
            let sec_right_x = sec_left_x + sec_w;
            let scx = sec_left_x + sec_w * 0.5;
            for s in 1..=cab.shelf_count {
                let shelf_cy = cab.plinth_height + t + step * s as f32;
                boxes.push(rect_box(sw, sh_t, sd, scx, shelf_cy, 24.0 + sd * 0.5, box_mid, sh_role));
                if is_glass_shelf {
                    // Sleek chrome clamp brackets on both inner side walls gripping the glass shelf
                    for pz in [pin_z_rear, pin_z_front] {
                        boxes.push(rect_box(14.0, 14.0, 22.0, sec_left_x + 7.0, shelf_cy, pz, "metal_chrome", Part3DRole::Rod));
                        boxes.push(rect_box(14.0, 14.0, 22.0, sec_right_x - 7.0, shelf_cy, pz, "metal_chrome", Part3DRole::Rod));
                    }
                } else if cab.use_shelf_pins {
                    // Metallic shelf support pins right underneath each shelf on both inner carcass walls
                    let pin_y = shelf_cy - sh_t * 0.5 - 5.0;
                    for pz in [pin_z_rear, pin_z_front] {
                        boxes.push(rect_box(10.0, 10.0, 14.0, sec_left_x + 5.0, pin_y, pz, "metal_chrome", Part3DRole::Rod));
                        boxes.push(rect_box(10.0, 10.0, 14.0, sec_right_x - 5.0, pin_y, pz, "metal_chrome", Part3DRole::Rod));
                    }
                }
            }
        }
        if is_glass_shelf {
            add_hw("hw_cam_raf_tutucu", tr("Cam Raf Tutucu Pimi", "Glass Shelf Support Pin"), "adet", (total_shelves * 4) as f32, 18.0);
        }
    }

    // Inner Carcass Side Wall (cidar) Minifix Cams & Connecting Pins (3D metallic blocks)
    if cab.use_minifix {
        let mf_z_rear = 64.0_f32.min(body_d * 0.35);
        let mf_z_front = (body_d - 64.0).max(mf_z_rear + 40.0);
        let bot_mf_y = cab.plinth_height + t + 7.0;
        for mz in [mf_z_rear, mf_z_front] {
            boxes.push(rect_box(16.0, 14.0, 16.0, t + 8.0, bot_mf_y, mz, "metal_chrome", Part3DRole::Rod));
            boxes.push(rect_box(16.0, 14.0, 16.0, cab.width - t - 8.0, bot_mf_y, mz, "metal_chrome", Part3DRole::Rod));
        }
        if eff_top_mode != TopPanelMode::Open {
            let (top_mf_y, top_zs) = if is_sink_vertical_rails {
                (cab.height - 50.0, [t + 8.0, (body_d - t - 8.0).max(t + 40.0)])
            } else {
                let top_front_z = if eff_top_mode == TopPanelMode::Stretchers {
                    (body_d - 50.0).max(mf_z_rear + 40.0)
                } else {
                    mf_z_front
                };
                (cab.height - t - 7.0, [mf_z_rear, top_front_z])
            };
            for mz in top_zs {
                boxes.push(rect_box(16.0, 14.0, 16.0, t + 8.0, top_mf_y, mz, "metal_chrome", Part3DRole::Rod));
                boxes.push(rect_box(16.0, 14.0, 16.0, cab.width - t - 8.0, top_mf_y, mz, "metal_chrome", Part3DRole::Rod));
            }
        }
    }

    // Wall-Hung Cabinet Corner Mounting Brackets (Askı Elemanı) at top-rear inner corners
    if cab.category.is_wall_hung() {
        let back_inner_z = match cab.back_type {
            BackType::Groove => 16.0 + bt * 0.5,
            BackType::RebatedShort => 15.0,
            BackType::Overlay => bt,
            BackType::None => 0.0,
        };
        let brk_y = cab.height - t - 22.0;
        let brk_z = back_inner_z + 19.0;
        boxes.push(rect_box(32.0, 44.0, 38.0, t + 16.0, brk_y, brk_z, "metal_chrome", Part3DRole::Rod));
        boxes.push(rect_box(32.0, 44.0, 38.0, cab.width - t - 16.0, brk_y, brk_z, "metal_chrome", Part3DRole::Rod));
    }

    // Decorative Left & Right End Panels (Yan Kapamalar)
    let has_overlay_front = (cab.door_count > 0 && cab.door_style != DoorStyle::Inset) || cab.drawer_count > 0;
    let ep_d = if has_overlay_front { body_d + t + 2.0 } else { body_d };
    for (is_left, ep_mode) in [(true, cab.left_end_panel), (false, cab.right_end_panel)] {
        if ep_mode == EndPanelMode::None {
            continue;
        }
        let ep_t = if ep_mode == EndPanelMode::GlassSide { 6.0 } else { t };
        let (ep_h, ep_cy) = if ep_mode == EndPanelMode::FullToFloor {
            (cab.height, cab.height * 0.5)
        } else {
            (box_h, cab.plinth_height + box_h * 0.5)
        };
        let ep_cx = if is_left { -ep_t * 0.5 } else { cab.width + ep_t * 0.5 };
        let ep_cz = ep_d * 0.5;
        let part_label = if is_left { tr("Sol Dekoratif Yan Kapama", "Left Decorative End Panel") } else { tr("Sağ Dekoratif Yan Kapama", "Right Decorative End Panel") };

        match ep_mode {
            EndPanelMode::GlassSide => {
                let (cmid, cmnm) = materials
                    .iter()
                    .find(|m| m.id == "mat_cam_6")
                    .map(|m| (m.id.as_str(), m.name.as_str()))
                    .unwrap_or(("glass_clear", tr("6mm Temperli Şeffaf Cam", "6mm Tempered Clear Glass")));
                push_part(part_label, cmid, cmnm, ep_t, ep_h, ep_d, 1, GrainDirection::None, noband, vec![], tr("Camlı yan panel", "Glass side panel"), vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_cz, "glass_clear", Part3DRole::Glass));
            }
            EndPanelMode::FrontMatch | EndPanelMode::FullToFloor | EndPanelMode::ShakerMatch => {
                let note = match ep_mode {
                    EndPanelMode::FullToFloor => tr("Yere kadar yan kapama", "Full-to-floor end panel"),
                    EndPanelMode::ShakerMatch => tr("Shaker çerçeveli yan kapama", "Shaker framed end panel"),
                    _ => tr("Kapak rengi yan kapama", "Front-matched end panel"),
                };
                push_part(part_label, fm_id, fm_nm, ep_t, ep_h, ep_d, 1, fgrain, fall, vec![], note, vec![]);
                boxes.push(rect_box(ep_t, ep_h, ep_d, ep_cx, ep_cy, ep_cz, fm_id, Part3DRole::EndPanel));
            }
            EndPanelMode::None => {}
        }
    }

    // Island Rear Configuration: Back-to-Back Shallow Storage Doors OR Decorative 18mm Back Cladding + Bar Overhang Steel Bracing
    if cab.category == CabinetCategory::Island {
        let lep_t = match cab.left_end_panel {
            EndPanelMode::None => 0.0,
            EndPanelMode::GlassSide => 6.0,
            _ => t,
        };
        let rep_t = match cab.right_end_panel {
            EndPanelMode::None => 0.0,
            EndPanelMode::GlassSide => 6.0,
            _ => t,
        };
        if cab.island_back_to_back {
            // Center structural divider splitting front and rear shallow storage zones
            let div_h = (box_h - 2.0 * t).max(100.0);
            let div_cy = cab.plinth_height + t + div_h * 0.5;
            let div_cz = (body_d * 0.5).clamp(t + 40.0, (body_d - t - 40.0).max(t + 40.0));
            push_part(
                tr("Ada Çift Yönlü Orta Bölme Paneli", "Island Back-to-Back Center Divider"),
                bm_id,
                bm_nm,
                t,
                inner_w,
                div_h,
                1,
                bgrain,
                bfront,
                vec![],
                tr("Çift yönlü ada ön/arka dolap bölmesi", "Back-to-back island front/rear storage divider"),
                vec![],
            );
            boxes.push(rect_box(
                inner_w,
                div_h,
                t,
                cab.width * 0.5,
                div_cy,
                div_cz,
                bm_id,
                Part3DRole::Body,
            ));

            // Rear shallow storage doors facing -Z (rot_y_deg = 180.0)
            let rear_doors = cab.door_count.max(2);
            let gap = cab.door_gap.max(2.0);
            let rear_dh = (box_h - 2.0 * gap).max(100.0);
            let rear_dw = ((cab.width - (rear_doors + 1) as f32 * gap) / rear_doors as f32).max(150.0);
            push_part(
                tr("Ada Arka Kapak (Çift Yönlü)", "Island Rear Storage Door (Back-to-Back)"),
                fm_id,
                fm_nm,
                t,
                rear_dh,
                rear_dw,
                rear_doors as usize,
                fgrain,
                fall,
                door_ops(cab, rear_dw, rear_dh, "ird"),
                tr("Ada arka taraf sığ depolama kapağı (-Z)", "Island rear shallow storage door (-Z)"),
                vec![],
            );
            let rear_hinges = rear_doors * if rear_dh >= 1500.0 { 4 } else if rear_dh >= 1000.0 { 3 } else { 2 };
            add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", rear_hinges as f32, hp.hinge_unit_price);
            if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", rear_doors as f32, 110.0);
            }
            let rear_cy = cab.plinth_height + box_h * 0.5;
            let rear_cz = -t * 0.5 - 2.0;
            for ri in 0..rear_doors {
                let rcx = gap + rear_dw * 0.5 + ri as f32 * (rear_dw + gap);
                let rswing = if ri % 2 == 0 { DoorSwing::Left } else { DoorSwing::Right };
                let rpx = if rswing == DoorSwing::Right { rcx + rear_dw * 0.5 } else { rcx - rear_dw * 0.5 };
                boxes.push(Part3DBox {
                    w: rear_dw,
                    h: rear_dh,
                    d: t,
                    cx: rcx,
                    cy: rear_cy,
                    cz: rear_cz,
                    material_id: fm_id.into(),
                    role: Part3DRole::Door,
                    door_swing: rswing,
                    hinge_pivot: [rpx, cab.plinth_height + box_h, rear_cz],
                    appliance: ApplianceType::None,
                    poly: vec![],
                    poly_plane: 0,
                    extrude_depth: 0.0,
                    poly_origin: [0.0; 3],
                    rot_y_deg: 180.0,
                });
            }
        } else {
            let full_floor = cab.left_end_panel == EndPanelMode::FullToFloor
                || cab.right_end_panel == EndPanelMode::FullToFloor;
            let back_w = cab.width + lep_t + rep_t;
            let (back_h, back_cy) = if full_floor {
                (cab.height, cab.height * 0.5)
            } else {
                (box_h, cab.plinth_height + box_h * 0.5)
            };
            let back_cx = (cab.width + rep_t - lep_t) * 0.5;
            push_part(
                tr("Ada Arka Dekoratif Kaplama", "Island Decorative Back Cladding"),
                fm_id,
                fm_nm,
                t,
                back_w,
                back_h,
                1,
                fgrain,
                fall,
                vec![],
                tr("Ada arka dekoratif kaplama (4 kenar PVC)", "Island decorative back panel (4-edge PVC)"),
                vec![],
            );
            boxes.push(rect_box(
                back_w,
                back_h,
                t,
                back_cx,
                back_cy,
                -t * 0.5,
                fm_id,
                Part3DRole::EndPanel,
            ));
        }

        // Concealed steel overhang support brackets under breakfast bar (>= 250mm overhang)
        if cab.bar_overhang_bracing && cab.bar_overhang_mm >= 250.0 {
            let brace_count = ((cab.width / 600.0).ceil() as usize).max(2);
            let brace_d = (cab.bar_overhang_mm - 30.0).clamp(180.0, 520.0);
            let brace_cz = -brace_d * 0.5;
            let brace_cy = cab.height - 16.0;
            let margin = (cab.width * 0.12).clamp(90.0, 220.0);
            let span = (cab.width - 2.0 * margin).max(120.0);
            for bi in 0..brace_count {
                let bx = if brace_count == 1 {
                    cab.width * 0.5
                } else {
                    margin + bi as f32 * (span / (brace_count - 1) as f32)
                };
                // Horizontal concealed steel cantilever bar under overhang
                boxes.push(rect_box(
                    40.0,
                    12.0,
                    brace_d,
                    bx,
                    brace_cy,
                    brace_cz,
                    "leg_black",
                    Part3DRole::Rod,
                ));
                // Vertical steel mounting flange against rear carcass rail
                boxes.push(rect_box(
                    40.0,
                    110.0,
                    8.0,
                    bx,
                    cab.height - 65.0,
                    -4.0,
                    "leg_black",
                    Part3DRole::Rod,
                ));
            }
            add_hw(
                "hw_bar_destek_konsol",
                tr(
                    "Tezgah Çıkıntı Çelik Destek Konsolu",
                    "Countertop Overhang Steel Support Bracket",
                ),
                "adet",
                brace_count as f32,
                240.0,
            );
        }
    }

    // 45° Waterfall Island Side Countertop Panels (Full Height to Floor + Miter Bolts BOM)
    if cab.category == CabinetCategory::Island && cab.waterfall_sides {
        let lep_t = match cab.left_end_panel {
            EndPanelMode::None => 0.0,
            EndPanelMode::GlassSide => 6.0,
            _ => t,
        };
        let rep_t = match cab.right_end_panel {
            EndPanelMode::None => 0.0,
            EndPanelMode::GlassSide => 6.0,
            _ => t,
        };
        let wf_ct_t = design_opt
            .map(|d| d.auto_trim.countertop_thickness)
            .unwrap_or(38.0)
            .clamp(20.0, 60.0);
        let ct_oh = design_opt
            .map(|d| d.auto_trim.countertop_overhang)
            .unwrap_or(30.0)
            .max(0.0);
        let bar_oh = cab.bar_overhang_mm.max(0.0);
        let wf_h = (cab.height + wf_ct_t).round();
        let wf_d = (body_d + ct_oh + bar_oh).round().min(2000.0);
        let wf_cz = (body_d + ct_oh - bar_oh) * 0.5;
        let wf_cy = wf_h * 0.5;

        push_part(
            tr("45° Şelale Yan Tezgah Paneli", "45° Waterfall Countertop Side"),
            fm_id,
            fm_nm,
            t,
            wf_d,
            wf_h,
            1,
            fgrain,
            fall,
            vec![],
            tr(
                "Sol yan — yere kadar, üstte 45° gönye tezgah birleşimi",
                "Left side — full height to floor, 45° miter countertop join",
            ),
            vec![],
        );
        push_part(
            tr("45° Şelale Yan Tezgah Paneli", "45° Waterfall Countertop Side"),
            fm_id,
            fm_nm,
            t,
            wf_d,
            wf_h,
            1,
            fgrain,
            fall,
            vec![],
            tr(
                "Sağ yan — yere kadar, üstte 45° gönye tezgah birleşimi",
                "Right side — full height to floor, 45° miter countertop join",
            ),
            vec![],
        );
        boxes.push(rect_box(
            wf_ct_t,
            wf_h,
            wf_d,
            -lep_t - wf_ct_t * 0.5,
            wf_cy,
            wf_cz,
            fm_id,
            Part3DRole::EndPanel,
        ));
        boxes.push(rect_box(
            wf_ct_t,
            wf_h,
            wf_d,
            cab.width + rep_t + wf_ct_t * 0.5,
            wf_cy,
            wf_cz,
            fm_id,
            Part3DRole::EndPanel,
        ));
        add_hw(
            "hw_selale_gonye_civata",
            tr("45° Şelale Gönye Birleştirme Cıvatası", "45° Waterfall Miter Bolt"),
            "adet",
            8.0,
            95.0,
        );
    }

    // Curved Kerf-Bending Front/Side Panel (parallel 16mm-pitch, 15mm-depth CNC kerf grooves + faceted 3D arc)
    if cab.curved_radius_mm >= 40.0 {
        let rad = cab.curved_radius_mm.clamp(40.0, 350.0);
        let arc_len = std::f32::consts::FRAC_PI_2 * rad;
        let dev_len = (arc_len + 60.0).round().max(120.0);
        let cl_est = ((dev_len - fall.left - fall.right).max(20.0) * 10.0).round() / 10.0;
        let cw_est = ((box_h - fall.top - fall.bottom).max(20.0) * 10.0).round() / 10.0;
        let kerf_depth = 15.0_f32.min((t - 2.0).max(3.0));
        let mut kerf_ops = Vec::new();
        let mut gx = 24.0_f32;
        let mut ki = 0usize;
        while gx <= (cl_est - 24.0) {
            kerf_ops.push(DrillingOperation {
                id: format!("{}_kerf_{}", cab.id, ki),
                op_type: DrillingType::Groove,
                face: DrillingFace::Top,
                x: gx,
                y: 4.0,
                x2: gx,
                y2: (cw_est - 4.0).max(8.0),
                diameter: 0.0,
                width: 3.5,
                depth: kerf_depth,
                label: tr("Kerf Büküm Kanalı (16mm)", "Kerf Bending Groove (16mm)").into(),
            });
            gx += 16.0;
            ki += 1;
        }
        let kerf_note = if is_en() {
            format!(
                "R{:.0}mm kerf bending ({} parallel grooves @ 16mm pitch, {:.0}mm depth)",
                rad,
                kerf_ops.len(),
                kerf_depth
            )
        } else {
            format!(
                "R{:.0}mm kerf büküm ({} paralel kanal, 16mm ara, {:.0}mm derinlik)",
                rad,
                kerf_ops.len(),
                kerf_depth
            )
        };
        push_part(
            tr("Kavisli Ön / Yan Panel (Kerf Büküm)", "Curved Panel (Kerf Bending)"),
            fm_id,
            fm_nm,
            t,
            dev_len,
            box_h,
            1,
            fgrain,
            fall,
            kerf_ops,
            &kerf_note,
            vec![],
        );

        // 8 faceted 3D visualization panels sweeping a smooth 90° quarter-circle around the outer front-right corner
        let segs = 8usize;
        let r_mid = rad + t * 0.5;
        let seg_w = (std::f32::consts::FRAC_PI_2 * r_mid / segs as f32) + 2.0;
        let arc_cx = (cab.width - rad).max(0.0);
        let arc_cz = (body_d - rad).max(0.0);
        let arc_cy = cab.plinth_height + box_h * 0.5;
        for si in 0..segs {
            let theta = (si as f32 + 0.5) * (std::f32::consts::FRAC_PI_2 / segs as f32);
            let fx = arc_cx + r_mid * theta.sin();
            let fz = arc_cz + r_mid * theta.cos();
            boxes.push(Part3DBox {
                rot_y_deg: theta.to_degrees(),
                ..rect_box(seg_w, box_h, t, fx, arc_cy, fz, fm_id, Part3DRole::EndPanel)
            });
        }
    }

    // Appliances
    match cab.appliance {
        ApplianceType::Oven => boxes.push(Part3DBox { appliance: ApplianceType::Oven, ..rect_box(inner_w - 4.0, 595.0, 550.0, cab.width * 0.5, cab.plinth_height + 900.0, body_d - 259.0, "app_dark", Part3DRole::Appliance) }),
        ApplianceType::Fridge => boxes.push(Part3DBox { appliance: ApplianceType::Fridge, ..rect_box(inner_w - 20.0, 1780.0, 580.0, cab.width * 0.5, 900.0, body_d * 0.5 + 12.0, "app_inox", Part3DRole::Appliance) }),
        ApplianceType::Dishwasher => boxes.push(Part3DBox { appliance: ApplianceType::Dishwasher, ..rect_box(cab.width - 8.0, box_h - 10.0, body_d - 20.0, cab.width * 0.5, cab.plinth_height + box_h * 0.5, body_d * 0.5, "app_inox", Part3DRole::Appliance) }),
        _ => {}
    }
    if is_hood_module {
        let hood_mat = hood_finish_mat_id(cab.hood_config.finish);
        let hood_w = (cab.width - 20.0).max(450.0);
        let hood_d = body_d + 18.0;
        boxes.push(Part3DBox {
            appliance: ApplianceType::Hood,
            ..rect_box(hood_w, 68.0, hood_d, cab.width * 0.5, 14.0, hood_d * 0.5, hood_mat, Part3DRole::Appliance)
        });
        let duct_d = cab.hood_config.duct_diameter_mm.clamp(100.0, 220.0);
        let duct_top = cab.height + 240.0;
        let duct_h = (duct_top - 48.0).max(120.0);
        let duct_cz = (duct_d * 0.5 + 24.0).min(body_d * 0.5);
        boxes.push(rect_box(duct_d, duct_h, duct_d, cab.width * 0.5, 48.0 + duct_h * 0.5, duct_cz, "app_inox", Part3DRole::HoodDuct));
        add_hw("hw_davlumbaz_gomme", tr("Gömme Aspiratör / Davlumbaz", "Built-In Range Hood"), "adet", 1.0, 4800.0);
        add_hw("hw_baca_borusu", tr("Alüminyum Baca Borusu", "Aluminum Exhaust Duct"), "metre", (duct_h / 1000.0).max(0.5), 180.0);
    }

    // Doors (0..=6) — with dedicated BlindCornerBase front assembly (blind panel + 50mm handle clearance post + active door)
    let mut total_hinges = 0i32;
    let mut total_handles = 0i32;
    let mut has_lift_mech = false;
    let door_count = cab.door_count.clamp(0, 6);
    if cab.category == CabinetCategory::BlindCornerBase {
        let gap = cab.door_gap.max(2.0);
        let post_w = 50.0_f32;
        let blind_w = (cab.width * 0.52).clamp(240.0, (cab.width - post_w - 220.0).max(240.0)).round();
        let active_dw = (cab.width - blind_w - post_w - 3.0 * gap).max(180.0).round();
        let gola_deduct = if gola_base_tall { 28.0 } else { 0.0 };
        let dh = (box_h - 2.0 * gap - gola_deduct).max(180.0);
        let front_cy = cab.plinth_height + box_h * 0.5;
        let active_cy = front_cy - gola_deduct * 0.5;
        let front_cz = body_d + t * 0.5 + 2.0;

        let (blind_cx, post_cx, active_cx, active_swing) = if cab.blind_corner_side_right {
            (
                cab.width - blind_w * 0.5,
                gap + active_dw + gap + post_w * 0.5,
                gap + active_dw * 0.5,
                DoorSwing::Left,
            )
        } else {
            (
                blind_w * 0.5,
                blind_w + gap + post_w * 0.5,
                cab.width - gap - active_dw * 0.5,
                DoorSwing::Right,
            )
        };

        // 1. Fixed Blind Panel (~52% width)
        push_part(
            tr("Kör Köşe Sabit Kapama Paneli", "Blind Corner Fixed Panel"),
            fm_id,
            fm_nm,
            t,
            box_h,
            blind_w,
            1,
            fgrain,
            fall,
            vec![],
            tr("Kör köşe sabit kapama paneli", "Blind corner fixed filler panel"),
            vec![],
        );
        boxes.push(rect_box(blind_w, box_h, t, blind_cx, front_cy, body_d + t * 0.5, fm_id, Part3DRole::Body));

        // 2. 50mm Handle Clearance Corner Post (prevents adjacent drawer handle collisions!)
        push_part(
            tr("Köşe Kulp Payı Dikmesi (50mm)", "Corner Handle Clearance Post (50mm)"),
            fm_id,
            fm_nm,
            t,
            box_h,
            post_w,
            1,
            fgrain,
            fall,
            vec![],
            tr("50mm köşe kulp çarpma önleyici dikme", "50mm corner post preventing adjacent handle collisions"),
            vec![],
        );
        boxes.push(rect_box(post_w, box_h, t, post_cx, front_cy, front_cz, fm_id, Part3DRole::Body));

        // 3. Active Hinged Door (~43% width)
        push_part(
            tr("Kör Köşe Aktif Kapak", "Blind Corner Active Door"),
            fm_id,
            fm_nm,
            t,
            dh,
            active_dw,
            1,
            fgrain,
            fall,
            door_ops(cab, active_dw, dh, "bcd"),
            tr("Kör köşe erişim kapağı", "Blind corner access door"),
            vec![],
        );
        let px = if active_swing == DoorSwing::Right { active_cx + active_dw * 0.5 } else { active_cx - active_dw * 0.5 };
        boxes.push(Part3DBox {
            w: active_dw,
            h: dh,
            d: t,
            cx: active_cx,
            cy: active_cy,
            cz: front_cz,
            material_id: fm_id.into(),
            role: if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door },
            door_swing: active_swing,
            hinge_pivot: [px, cab.plinth_height + box_h - gola_deduct, front_cz],
            appliance: ApplianceType::None,
            poly: vec![],
            poly_plane: 0,
            extrude_depth: 0.0,
            poly_origin: [0.0; 3],
            rot_y_deg: 0.0,
        });
        total_hinges = if dh >= 1500.0 { 4 } else if dh >= 1000.0 { 3 } else { 2 };
        if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
            total_handles += 1;
        }
    } else if door_count > 0 && cab.category != CabinetCategory::Fridge {
        let gap = cab.door_gap.max(2.0);
        let is_lift = cab.door_swing == DoorSwing::Lift || cab.category == CabinetCategory::LiftWall;
        let is_sliding = cab.door_style == DoorStyle::Sliding || cab.door_swing == DoorSwing::Sliding;
        if is_lift {
            has_lift_mech = true;
        }
        let gola_deduct = if gola_base_tall && !is_sliding { 28.0 } else { 0.0 };
        let gola_wall_drop = if is_gola
            && cab.gola_mode == GolaSystemMode::WoodOverhang
            && cab.category.is_wall_hung()
            && !is_sliding
        {
            cab.gola_overhang_mm.clamp(0.0, 40.0)
        } else {
            0.0
        };
        let base_dh = if cab.door_style == DoorStyle::Inset { box_h - 2.0 * t - 2.0 * gap } else { box_h - 2.0 * gap };
        let dh = (base_dh - gola_deduct + gola_wall_drop).max(100.0);
        let avail_w = if cab.door_style == DoorStyle::Inset { inner_w } else { cab.width };
        let overlap = 26.0_f32;
        let dw = if is_sliding {
            ((avail_w + (door_count - 1).max(0) as f32 * overlap) / door_count as f32).max(200.0)
        } else {
            (avail_w - (door_count + 1) as f32 * gap) / door_count as f32
        };
        let door_note = if gola_wall_drop > 0.1 {
            if is_en() {
                format!("Wood Gola bottom overhang (+{:.0}mm)", gola_wall_drop)
            } else {
                format!("Ahşap Gola alt çıkıntılı (+{:.0}mm)", gola_wall_drop)
            }
        } else if is_sliding {
            if is_en() {
                format!("Sliding door (26mm overlap, {} tracks)", door_count)
            } else {
                format!("Sürgü kapak (26mm bini payı, {} kapak)", door_count)
            }
        } else {
            String::new()
        };
        push_part(
            if is_sliding {
                tr("Sürgü Kapak", "Sliding Door")
            } else if is_lift {
                tr("Kalkar Kapak", "Lift-Up Door")
            } else {
                tr("Kapak", "Door")
            },
            fm_id,
            fm_nm,
            t,
            dh,
            dw,
            door_count as usize,
            fgrain,
            fall,
            door_ops(cab, dw, dh, "dr"),
            &door_note,
            vec![],
        );
        total_hinges = if is_sliding { 0 } else { door_count * if dh >= 1500.0 { 4 } else if dh >= 1000.0 { 3 } else { 2 } };
        if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola { total_handles += door_count; }

        // Top & Bottom Brushed-Aluminum Sliding Tracks + Hardware BOM
        if is_sliding {
            let track_cz = body_d + 22.0;
            // Bottom aluminum sliding track (w = inner_w, h = 28.0, d = 54.0)
            boxes.push(rect_box(
                inner_w,
                28.0,
                54.0,
                cab.width * 0.5,
                cab.plinth_height + 14.0,
                track_cz,
                "gola_alu",
                Part3DRole::Rod,
            ));
            // Top aluminum sliding track (w = inner_w, h = 28.0, d = 54.0)
            boxes.push(rect_box(
                inner_w,
                28.0,
                54.0,
                cab.width * 0.5,
                cab.plinth_height + box_h - 14.0,
                track_cz,
                "gola_alu",
                Part3DRole::Rod,
            ));
            add_hw(
                "hw_surgu_ray_set",
                tr("Alüminyum Sürgü Ray Seti (Üst+Alt)", "Aluminum Sliding Track Set (Top+Bottom)"),
                "takim",
                1.0,
                1450.0,
            );
            add_hw(
                "hw_surgu_fren",
                tr("Sürgü Yavaşlatıcı Fren Takımı", "Sliding Door Soft-Close Damper Kit"),
                "takim",
                door_count as f32,
                340.0,
            );
            if cab.sliding_mirror_panel {
                let mir_w = (dw - 20.0).max(80.0);
                let mir_h = (dh * 0.42).clamp(240.0, 900.0);
                let mir_area_m2 = (((mir_w * mir_h * door_count as f32) / 1_000_000.0) * 100.0).round() / 100.0;
                push_part(
                    tr("Sürgü Kapak Ayna / Cam Şeridi (4mm)", "Sliding Door Mirror / Glass Strip (4mm)"),
                    "mat_cam_6",
                    tr("4mm Dekoratif Ayna / Cam", "4mm Decorative Mirror / Glass"),
                    4.0,
                    mir_w,
                    mir_h,
                    door_count as usize,
                    GrainDirection::None,
                    noband,
                    vec![],
                    tr("Sürgü kapak dekoratif orta ayna/cam bandı", "Sliding door decorative center mirror/glass strip"),
                    vec![],
                );
                add_hw(
                    "hw_surgu_ayna_cam",
                    tr("Sürgü Kapak Dekoratif Ayna Camı (4mm)", "Sliding Door Mirror Glass Panel (4mm)"),
                    "m2",
                    mir_area_m2.max(0.1),
                    1250.0,
                );
            }
        }

        let door_cy = cab.plinth_height + box_h * 0.5 - gola_deduct * 0.5 - gola_wall_drop * 0.5;
        let sliding_step = if door_count > 1 { (avail_w - dw) / (door_count - 1) as f32 } else { 0.0 };
        for i in 0..door_count {
            let sx = if cab.door_style == DoorStyle::Inset { t } else { 0.0 };
            let cx = if is_sliding { sx + dw * 0.5 + i as f32 * sliding_step } else { sx + gap + dw * 0.5 + i as f32 * (dw + gap) };
            let cz = if is_sliding { body_d + t * 0.5 + if i % 2 == 0 { 0.0 } else { t + 6.0 } } else if cab.door_style == DoorStyle::Inset { body_d - t * 0.5 } else { body_d + t * 0.5 + 2.0 };
            let default_multi_swing = if door_count == 3 {
                if i == 0 { DoorSwing::Left } else { DoorSwing::Right }
            } else if i % 2 == 0 {
                DoorSwing::Left
            } else {
                DoorSwing::Right
            };
            let swing = if is_sliding {
                DoorSwing::Sliding
            } else if let Some(&custom_s) = cab.per_door_swings.get(i as usize) {
                if custom_s == DoorSwing::Double { default_multi_swing } else { custom_s }
            } else if is_lift {
                DoorSwing::Lift
            } else if cab.door_swing == DoorSwing::Left {
                DoorSwing::Left
            } else if cab.door_swing == DoorSwing::Right {
                DoorSwing::Right
            } else {
                default_multi_swing
            };
            let px = if swing == DoorSwing::Right { cx + dw * 0.5 } else { cx - dw * 0.5 };
            boxes.push(Part3DBox {
                w: dw, h: dh, d: t, cx, cy: door_cy, cz,
                material_id: fm_id.into(),
                role: if cab.door_profile == DoorProfile::Glass { Part3DRole::Glass } else { Part3DRole::Door },
                door_swing: swing,
                hinge_pivot: [px, cab.plinth_height + box_h - gola_deduct, cz],
                appliance: ApplianceType::None, poly: vec![], poly_plane: 0, extrude_depth: 0.0, poly_origin: [0.0; 3], rot_y_deg: 0.0,
            });
            // Decorative center mirror/glass strip on each sliding door
            if is_sliding && cab.sliding_mirror_panel {
                let mir_w = (dw - 20.0).max(80.0);
                let mir_h = (dh * 0.42).clamp(240.0, 900.0);
                boxes.push(Part3DBox {
                    w: mir_w,
                    h: mir_h,
                    d: 4.0,
                    cx,
                    cy: door_cy,
                    cz: cz + t * 0.5 + 2.5,
                    material_id: "mat_cam_6".into(),
                    role: Part3DRole::Glass,
                    door_swing: DoorSwing::Sliding,
                    hinge_pivot: [px, cab.plinth_height + box_h - gola_deduct, cz],
                    appliance: ApplianceType::None,
                    poly: vec![],
                    poly_plane: 0,
                    extrude_depth: 0.0,
                    poly_origin: [0.0; 3],
                    rot_y_deg: 0.0,
                });
            }

            // Inner carcass side wall (cidar) hinge mounting plates / lift mechanisms
            if !is_sliding {
                if swing == DoorSwing::Lift {
                    if i == 0 {
                        let lift_y = (cab.height - t - 42.0).max(cab.plinth_height + t + 40.0);
                        let lift_z = (body_d - 78.0).max(40.0);
                        // Blum Aventos-style lift mechanism housings + telescopic arms on both inner side walls
                        boxes.push(rect_box(22.0, 68.0, 120.0, t + 11.0, lift_y, lift_z, "metal_chrome", Part3DRole::Rod));
                        boxes.push(rect_box(22.0, 68.0, 120.0, cab.width - t - 11.0, lift_y, lift_z, "metal_chrome", Part3DRole::Rod));
                        let arm_d = (body_d - 42.0).clamp(100.0, 190.0);
                        let arm_z = (body_d - arm_d * 0.5 - 6.0).max(24.0);
                        boxes.push(rect_box(10.0, 14.0, arm_d, t + 20.0, lift_y - 24.0, arm_z, "app_inox", Part3DRole::Rod));
                        boxes.push(rect_box(10.0, 14.0, arm_d, cab.width - t - 20.0, lift_y - 24.0, arm_z, "app_inox", Part3DRole::Rod));
                    }
                } else {
                    let hinges_per_door = if dh >= 1500.0 { 4 } else if dh >= 1000.0 { 3 } else { 2 };
                    let em = (dh * 0.18).clamp(55.0, 100.0);
                    let door_bot_y = cab.plinth_height + box_h * 0.5 - dh * 0.5;
                    let inward = if swing == DoorSwing::Right { -1.0_f32 } else { 1.0_f32 };
                    // Pick the inner carcass wall or internal divider face nearest to hinge pivot X
                    let mut wall_faces: Vec<(f32, f32)> = vec![(t, 1.0), (cab.width - t, -1.0)];
                    for div_i in 1..sections {
                        let div_cx = t + div_i as f32 * sec_w + (div_i as f32 - 0.5) * t;
                        wall_faces.push((div_cx - t * 0.5, -1.0));
                        wall_faces.push((div_cx + t * 0.5, 1.0));
                    }
                    let (mount_x, mount_inward) = wall_faces
                        .iter()
                        .filter(|&&(_, sign)| (sign - inward).abs() < 0.1)
                        .min_by(|a, b| (a.0 - px).abs().partial_cmp(&(b.0 - px).abs()).unwrap_or(std::cmp::Ordering::Equal))
                        .copied()
                        .unwrap_or((if inward > 0.0 { t } else { cab.width - t }, inward));
                    // Only attach to wall/divider if within reasonable distance of pivot (or single-section outer doors)
                    if (mount_x - px).abs() <= t + 36.0 {
                        let plate_z = (body_d - 37.0).max(26.0);
                        let arm_z = (body_d - 20.0).max(26.0);
                        for hi in 0..hinges_per_door {
                            let hy = door_bot_y + em + if hinges_per_door > 1 {
                                hi as f32 * (dh - 2.0 * em) / (hinges_per_door - 1) as f32
                            } else {
                                0.0
                            };
                            // Cruciform hinge mounting plate on inner carcass wall (12x42x36mm)
                            boxes.push(rect_box(12.0, 42.0, 36.0, mount_x + mount_inward * 6.0, hy, plate_z, "metal_chrome", Part3DRole::Rod));
                            // Hinge bridge arm extending toward door front
                            boxes.push(rect_box(14.0, 16.0, 34.0, mount_x + mount_inward * 12.0, hy, arm_z, "app_inox", Part3DRole::Rod));
                        }
                    }
                }
            }
        }
    }

    // Drawers (Complete 3D Drawer Boxes + Stationary Tandem Slide Rails on Inner Carcass Walls)
    let eff_drawers = if cab.drawer_count > 0 { cab.drawer_count } else { cab.inner_drawer_count };
    let is_inner = cab.drawer_count == 0 && cab.inner_drawer_count > 0;
    let is_section_drawer = is_inner || (sections > 1 && cab.category == CabinetCategory::DressingOpen);
    let is_lower_zone_drawer = is_inner || (box_h > 1100.0 && (cab.shelf_count > 0 || cab.has_hanging_rod || cab.appliance != ApplianceType::None));
    if eff_drawers > 0 && cab.category == CabinetCategory::Hob && eff_drawers == 3 && !is_inner {
        // Hob 3-Drawer Standard: top 140mm shallow cutlery drawer (recessed for 55mm hob heat clearance)
        // + 2 deep Tandembox pot drawers below!
        let gap = cab.door_gap.max(2.0);
        let fw = (cab.width - 2.0 * gap).max(200.0);
        let base_fh_top = 140.0_f32.min(box_h * 0.25);
        let fh_deep = ((box_h - base_fh_top - 4.0 * gap) * 0.5).max(160.0);
        let fh_top = (base_fh_top - if gola_base_tall { 28.0 } else { 0.0 }).max(80.0);
        let sd_h_top = 75.0_f32;
        let sd_h_deep = (fh_deep - 45.0).clamp(110.0, 185.0);
        let dr_d = (body_d - 60.0).clamp(250.0, 500.0);
        let slide_gap = hp.slide_clearance_per_side_mm;
        let dr_iw = (inner_w - 2.0 * slide_gap - 2.0 * t).max(100.0);

        push_part(tr("Ocak Altı Üst Çekmece Klapa (Sığ)", "Hob Top Drawer Front (Shallow)"), fm_id, fm_nm, t, fw, fh_top, 1, fgrain, fall, vec![], tr("Ocak ısı boşluğu (55mm) için sığ kaşıklık çekmecesi", "Shallow cutlery drawer with 55mm hob heat clearance"), vec![]);
        push_part(tr("Ocak Altı Alt Çekmece Klapa (Derin)", "Hob Lower Drawer Front (Deep)"), fm_id, fm_nm, t, fw, fh_deep, 2, fgrain, fall, vec![], tr("Derin tencere çekmecesi", "Deep pot drawer"), vec![]);
        match cab.drawer_box_system {
            DrawerBoxSystem::TandemboxMetal | DrawerBoxSystem::LegraboxSlim => {
                let deduct = if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim { 41.0 } else { 75.0 };
                let metal_back_w = (inner_w - deduct).max(80.0);
                let sys_note = if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim {
                    tr("Legrabox Slim ince metal yan sistem (LWK-41mm)", "Legrabox Slim metal side system (LWK-41mm)")
                } else {
                    tr("Tandembox metal yan sistem (LWK-75mm)", "Tandembox metal side system (LWK-75mm)")
                };
                push_part(tr("Çekmece Arka Panel (Metal Sistem)", "Drawer Back Panel (Metal System)"), bm_id, bm_nm, 16.0, metal_back_w, sd_h_top, 1, bgrain, bfront, vec![], sys_note, vec![]);
                push_part(tr("Çekmece Arka Panel (Metal Sistem)", "Drawer Back Panel (Metal System)"), bm_id, bm_nm, 16.0, metal_back_w, sd_h_deep, 2, bgrain, bfront, vec![], sys_note, vec![]);
                push_part(tr("Çekmece Tabanı (16mm)", "Drawer Bottom (16mm)"), bm_id, bm_nm, 16.0, (dr_d - 24.0).max(120.0), metal_back_w, 3, bgrain, noband, vec![], sys_note, vec![]);
                add_hw(
                    "hw_metal_cekmece_yan",
                    tr("Metal Çekmece Yan Duvar Seti (Tandembox/Legrabox)", "Metal Drawer Side Wall Set (Tandembox/Legrabox)"),
                    "takim",
                    3.0,
                    if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim { 1450.0 } else { 980.0 },
                );
            }
            DrawerBoxSystem::SinkUCutout => {
                push_part(tr("Ocak Altı Üst Çekmece Yanı", "Hob Top Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h_top, 2, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Alt Çekmece Yanı", "Hob Lower Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h_deep, 4, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Üst Çekmece Ön/Arka", "Hob Top Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h_top, 2, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Alt Çekmece Ön/Arka", "Hob Lower Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h_deep, 4, bgrain, bfront, vec![], "", vec![]);
                let bot_l = (dr_iw + 10.0).max(240.0);
                let bot_w = (dr_d - 20.0).max(240.0);
                let notch_w = 160.0_f32.min((bot_l - 80.0).max(40.0));
                let notch_d = 180.0_f32.min((bot_w - 60.0).max(40.0));
                let nx1 = ((bot_l - notch_w) * 0.5).clamp(20.0, bot_l - 20.0);
                let nx2 = (nx1 + notch_w).clamp(nx1 + 20.0, bot_l - 20.0);
                let ny = (bot_w - notch_d).clamp(20.0, bot_w - 20.0);
                let u_contour = vec![
                    Point2D { x: 0.0, y: 0.0 },
                    Point2D { x: bot_l, y: 0.0 },
                    Point2D { x: bot_l, y: bot_w },
                    Point2D { x: nx2, y: bot_w },
                    Point2D { x: nx2, y: ny },
                    Point2D { x: nx1, y: ny },
                    Point2D { x: nx1, y: bot_w },
                    Point2D { x: 0.0, y: bot_w },
                ];
                push_part(tr("Sifon U-Kesimli Çekmece Tabanı", "Sink U-Cutout Drawer Bottom"), km_id, km_nm, bt, bot_l, bot_w, 3, GrainDirection::None, noband, vec![], tr("Arka merkez 160×180mm sifon U-kesimi CNC konturu", "Rear-center 160×180mm siphon U-cutout CNC contour"), u_contour);
                push_part(tr("Sifon U-Kutu İç Bölme Çıtası", "Sink U-Box Inner Divider Strip"), bm_id, bm_nm, 16.0_f32.min(t), notch_d, sd_h_deep, 6, bgrain, bfront, vec![], tr("Sifon U-kesimi iç bölme çıtaları", "Inner divider strips flanking siphon U-cutout"), vec![]);
            }
            DrawerBoxSystem::Wooden16mm => {
                push_part(tr("Ocak Altı Üst Çekmece Yanı", "Hob Top Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h_top, 2, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Alt Çekmece Yanı", "Hob Lower Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h_deep, 4, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Üst Çekmece Ön/Arka", "Hob Top Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h_top, 2, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Ocak Altı Alt Çekmece Ön/Arka", "Hob Lower Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h_deep, 4, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Çekmece Tabanı", "Drawer Bottom"), km_id, km_nm, bt, dr_d - 20.0, dr_iw + 10.0, 3, GrainDirection::None, noband, vec![], "", vec![]);
            }
        }
        if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
            total_handles += 3;
        }
        add_hw("hw_ocak_isi_bariyeri", tr("Ocak Altı Isı Bariyeri / Koruyucu", "Under-Hob Heat Shield Barrier"), "adet", 1.0, 320.0);

        let reg_left = t;
        let reg_right = cab.width - t;
        let reg_cx = cab.width * 0.5;
        let dr_t = match cab.drawer_box_system {
            DrawerBoxSystem::LegraboxSlim => 12.8,
            DrawerBoxSystem::TandemboxMetal => 14.0,
            _ => 16.0_f32.min(t),
        };
        let side_mat = match cab.drawer_box_system {
            DrawerBoxSystem::TandemboxMetal => "app_inox",
            DrawerBoxSystem::LegraboxSlim => "app_dark",
            _ => bm_id,
        };
        let dr_box_w = (inner_w - 2.0 * slide_gap).max(100.0);
        let dr_box_iw = (dr_box_w - 2.0 * dr_t).max(60.0);
        let front_cz = body_d + t * 0.5 + 2.0;
        let dr_front_z = front_cz - t * 0.5;
        let dr_actual_d = dr_d.min((dr_front_z - 26.0).max(140.0));
        let dr_cz = dr_front_z - dr_actual_d * 0.5;
        let dr_back_z = dr_front_z - dr_actual_d + dr_t * 0.5;
        let rail_cz = (body_d - 16.0 - dr_actual_d * 0.5).max(dr_actual_d * 0.5 + 20.0);

        let rows: [(f32, f32, f32, bool); 3] = [
            (cab.plinth_height + gap + fh_deep * 0.5, fh_deep, sd_h_deep, false),
            (cab.plinth_height + 2.0 * gap + fh_deep + fh_deep * 0.5, fh_deep, sd_h_deep, false),
            (cab.plinth_height + 3.0 * gap + 2.0 * fh_deep + fh_top * 0.5, fh_top, sd_h_top, true),
        ];
        for (cy, fh, sd_h, is_top_cutlery) in rows {
            let klapa_bot = cy - fh * 0.5;
            let max_bot = if is_top_cutlery {
                (cab.height - 55.0 - sd_h).max(cab.plinth_height + t + 12.0)
            } else {
                (cab.height - t - sd_h - 8.0).max(cab.plinth_height + t + 12.0)
            };
            let box_bot_y = (klapa_bot + if is_top_cutlery { 8.0 } else { 16.0 })
                .max(cab.plinth_height + t + 12.0)
                .min(max_bot);
            let box_cy = box_bot_y + sd_h * 0.5;

            boxes.push(rect_box(fw, fh, t, reg_cx, cy, front_cz, fm_id, Part3DRole::Drawer));
            boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_left + slide_gap + dr_t * 0.5, box_cy, dr_cz, side_mat, Part3DRole::Drawer));
            boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_right - slide_gap - dr_t * 0.5, box_cy, dr_cz, side_mat, Part3DRole::Drawer));
            boxes.push(rect_box(dr_box_iw, sd_h, dr_t, reg_cx, box_cy, dr_back_z, bm_id, Part3DRole::Drawer));
            let bot_d = (dr_actual_d - dr_t).max(80.0);
            boxes.push(rect_box(dr_box_iw + 8.0, bt, bot_d, reg_cx, box_bot_y + 12.0 + bt * 0.5, dr_front_z - bot_d * 0.5, km_id, Part3DRole::Drawer));

            let rail_y = box_bot_y + 18.0;
            boxes.push(rect_box(4.0, 40.0, dr_actual_d, reg_left + 2.0, rail_y, rail_cz, "app_inox", Part3DRole::Rod));
            boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_left + 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
            boxes.push(rect_box(4.0, 40.0, dr_actual_d, reg_right - 2.0, rail_y, rail_cz, "app_inox", Part3DRole::Rod));
            boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_right - 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
        }
    } else if eff_drawers > 0 {
        let gap = cab.door_gap.max(2.0);
        let stack_h = if is_lower_zone_drawer {
            (box_h * 0.35).min((eff_drawers as f32 * 210.0).max(240.0)).min(540.0)
        } else {
            box_h
        };
        let fh = (stack_h - (eff_drawers + 1) as f32 * gap) / eff_drawers as f32;
        let gola_top_drw = gola_base_tall && !is_inner && !is_lower_zone_drawer;
        let fh_top = if gola_top_drw { (fh - 28.0).max(80.0) } else { fh };
        let fw = if is_inner {
            sec_w - 26.0
        } else if is_section_drawer {
            sec_w - 2.0 * gap
        } else {
            cab.width - 2.0 * gap
        };
        let sd_h = (fh - 45.0).clamp(80.0, 170.0);
        let dr_d = (body_d - 60.0).clamp(250.0, 500.0);
        let slide_gap = hp.slide_clearance_per_side_mm;
        let ref_w = if is_section_drawer { sec_w } else { inner_w };
        let dr_iw = (ref_w - 2.0 * slide_gap - 2.0 * t).max(100.0);
        if gola_top_drw {
            if eff_drawers > 1 {
                push_part(tr("Çekmece Klapa", "Drawer Front"), fm_id, fm_nm, t, fw, fh, (eff_drawers - 1) as usize, fgrain, fall, vec![], "", vec![]);
            }
            push_part(tr("Üst Çekmece Klapa (Gola)", "Top Drawer Front (Gola)"), fm_id, fm_nm, t, fw, fh_top, 1, fgrain, fall, vec![], tr("28mm Gola el boşluğu düşülmüş", "28mm Gola finger-pull deduction"), vec![]);
        } else {
            push_part(if is_inner { tr("İç Çekmece Klapa", "Inner Drawer Front") } else { tr("Çekmece Klapa", "Drawer Front") }, fm_id, fm_nm, t, fw, fh, eff_drawers as usize, fgrain, fall, vec![], "", vec![]);
        }
        match cab.drawer_box_system {
            DrawerBoxSystem::TandemboxMetal | DrawerBoxSystem::LegraboxSlim => {
                let deduct = if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim { 41.0 } else { 75.0 };
                let metal_back_w = (ref_w - deduct).max(80.0);
                let sys_note = if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim {
                    tr("Legrabox Slim ince metal yan sistem (LWK-41mm)", "Legrabox Slim metal side system (LWK-41mm)")
                } else {
                    tr("Tandembox metal yan sistem (LWK-75mm)", "Tandembox metal side system (LWK-75mm)")
                };
                push_part(tr("Çekmece Arka Panel (Metal Sistem)", "Drawer Back Panel (Metal System)"), bm_id, bm_nm, 16.0, metal_back_w, sd_h, eff_drawers as usize, bgrain, bfront, vec![], sys_note, vec![]);
                push_part(tr("Çekmece Tabanı (16mm)", "Drawer Bottom (16mm)"), bm_id, bm_nm, 16.0, (dr_d - 24.0).max(120.0), metal_back_w, eff_drawers as usize, bgrain, noband, vec![], sys_note, vec![]);
                add_hw(
                    "hw_metal_cekmece_yan",
                    tr("Metal Çekmece Yan Duvar Seti (Tandembox/Legrabox)", "Metal Drawer Side Wall Set (Tandembox/Legrabox)"),
                    "takim",
                    eff_drawers as f32,
                    if cab.drawer_box_system == DrawerBoxSystem::LegraboxSlim { 1450.0 } else { 980.0 },
                );
            }
            DrawerBoxSystem::SinkUCutout => {
                push_part(tr("Çekmece Yanı", "Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h, (eff_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Çekmece Ön/Arka", "Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h, (eff_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
                let bot_l = (dr_iw + 10.0).max(240.0);
                let bot_w = (dr_d - 20.0).max(240.0);
                let notch_w = 160.0_f32.min((bot_l - 80.0).max(40.0));
                let notch_d = 180.0_f32.min((bot_w - 60.0).max(40.0));
                let nx1 = ((bot_l - notch_w) * 0.5).clamp(20.0, bot_l - 20.0);
                let nx2 = (nx1 + notch_w).clamp(nx1 + 20.0, bot_l - 20.0);
                let ny = (bot_w - notch_d).clamp(20.0, bot_w - 20.0);
                let u_contour = vec![
                    Point2D { x: 0.0, y: 0.0 },
                    Point2D { x: bot_l, y: 0.0 },
                    Point2D { x: bot_l, y: bot_w },
                    Point2D { x: nx2, y: bot_w },
                    Point2D { x: nx2, y: ny },
                    Point2D { x: nx1, y: ny },
                    Point2D { x: nx1, y: bot_w },
                    Point2D { x: 0.0, y: bot_w },
                ];
                push_part(
                    tr("Sifon U-Kesimli Çekmece Tabanı", "Sink U-Cutout Drawer Bottom"),
                    km_id,
                    km_nm,
                    bt,
                    bot_l,
                    bot_w,
                    eff_drawers as usize,
                    GrainDirection::None,
                    noband,
                    vec![],
                    tr("Arka merkez 160×180mm sifon U-kesimi CNC konturu", "Rear-center 160×180mm siphon U-cutout CNC contour"),
                    u_contour,
                );
                push_part(
                    tr("Sifon U-Kutu İç Bölme Çıtası", "Sink U-Box Inner Divider Strip"),
                    bm_id,
                    bm_nm,
                    16.0_f32.min(t),
                    notch_d,
                    sd_h,
                    (eff_drawers * 2) as usize,
                    bgrain,
                    bfront,
                    vec![],
                    tr("Sifon U-kesimi sol/sağ iç bölme çıtası", "Left/right inner divider strips flanking siphon U-cutout"),
                    vec![],
                );
            }
            DrawerBoxSystem::Wooden16mm => {
                push_part(tr("Çekmece Yanı", "Drawer Side"), bm_id, bm_nm, t, dr_d, sd_h, (eff_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Çekmece Ön/Arka", "Drawer Front/Back"), bm_id, bm_nm, t, dr_iw, sd_h, (eff_drawers * 2) as usize, bgrain, bfront, vec![], "", vec![]);
                push_part(tr("Çekmece Tabanı", "Drawer Bottom"), km_id, km_nm, bt, dr_d - 20.0, dr_iw + 10.0, eff_drawers as usize, GrainDirection::None, noband, vec![], "", vec![]);
            }
        }
        if !is_inner && cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola { total_handles += eff_drawers; }

        let reg_left = t;
        let reg_right = if is_section_drawer { t + sec_w } else { cab.width - t };
        let reg_cx = (reg_left + reg_right) * 0.5;
        let dr_t = match cab.drawer_box_system {
            DrawerBoxSystem::LegraboxSlim => 12.8,
            DrawerBoxSystem::TandemboxMetal => 14.0,
            _ => 16.0_f32.min(t),
        };
        let side_mat = match cab.drawer_box_system {
            DrawerBoxSystem::TandemboxMetal => "app_inox",
            DrawerBoxSystem::LegraboxSlim => "app_dark",
            _ => bm_id,
        };
        let dr_box_w = ((reg_right - reg_left) - 2.0 * slide_gap).max(100.0);
        let dr_box_iw = (dr_box_w - 2.0 * dr_t).max(60.0);
        let front_cz = if is_inner { body_d - 28.0 - t * 0.5 } else { body_d + t * 0.5 + 2.0 };
        let dr_front_z = front_cz - t * 0.5;
        let dr_actual_d = dr_d.min((dr_front_z - 26.0).max(140.0));
        let dr_cz = dr_front_z - dr_actual_d * 0.5;
        let dr_back_z = dr_front_z - dr_actual_d + dr_t * 0.5;
        let rail_cz = (body_d - 16.0 - dr_actual_d * 0.5).max(dr_actual_d * 0.5 + 20.0);

        for d in 0..eff_drawers {
            let cur_fh = if gola_top_drw && d == eff_drawers - 1 { fh_top } else { fh };
            let cy = cab.plinth_height + gap + d as f32 * (fh + gap) + cur_fh * 0.5;
            let klapa_bot = cy - cur_fh * 0.5;
            let box_bot_y = (klapa_bot + 16.0)
                .max(cab.plinth_height + t + 12.0)
                .min((cab.height - t - sd_h - 8.0).max(cab.plinth_height + t + 12.0));
            let box_cy = box_bot_y + sd_h * 0.5;

            // 1. Drawer Front Klapa (slides out with Part3DRole::Drawer)
            boxes.push(rect_box(fw, cur_fh, t, reg_cx, cy, front_cz, fm_id, Part3DRole::Drawer));
            // 2. Left Drawer Side (wood 16mm or Tandembox/Legrabox metal wall)
            boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_left + slide_gap + dr_t * 0.5, box_cy, dr_cz, side_mat, Part3DRole::Drawer));
            // 3. Right Drawer Side
            boxes.push(rect_box(dr_t, sd_h, dr_actual_d, reg_right - slide_gap - dr_t * 0.5, box_cy, dr_cz, side_mat, Part3DRole::Drawer));
            // 4. Drawer Back Panel
            boxes.push(rect_box(dr_box_iw, sd_h, dr_t, reg_cx, box_cy, dr_back_z, bm_id, Part3DRole::Drawer));
            // 5. Drawer Bottom Panel (standard or U-cutout wings + inner dividers)
            let bot_d = (dr_actual_d - dr_t).max(80.0);
            if cab.drawer_box_system == DrawerBoxSystem::SinkUCutout {
                let u_w = 160.0_f32.min((dr_box_iw - 80.0).max(40.0));
                let u_d = 180.0_f32.min((bot_d - 60.0).max(40.0));
                let wing_w = ((dr_box_iw - u_w) * 0.5).max(30.0);
                // Front continuous bottom strip + left/right U-wings
                let front_d = (bot_d - u_d).max(40.0);
                boxes.push(rect_box(dr_box_iw + 8.0, bt, front_d, reg_cx, box_bot_y + 12.0 + bt * 0.5, dr_front_z - front_d * 0.5, km_id, Part3DRole::Drawer));
                let rear_z = dr_front_z - front_d - u_d * 0.5;
                boxes.push(rect_box(wing_w, bt, u_d, reg_cx - u_w * 0.5 - wing_w * 0.5, box_bot_y + 12.0 + bt * 0.5, rear_z, km_id, Part3DRole::Drawer));
                boxes.push(rect_box(wing_w, bt, u_d, reg_cx + u_w * 0.5 + wing_w * 0.5, box_bot_y + 12.0 + bt * 0.5, rear_z, km_id, Part3DRole::Drawer));
                // Two inner U-box divider walls framing the siphon cutout
                boxes.push(rect_box(dr_t, sd_h, u_d, reg_cx - u_w * 0.5, box_cy, rear_z, bm_id, Part3DRole::Drawer));
                boxes.push(rect_box(dr_t, sd_h, u_d, reg_cx + u_w * 0.5, box_cy, rear_z, bm_id, Part3DRole::Drawer));
            } else {
                boxes.push(rect_box(dr_box_iw + 8.0, bt, bot_d, reg_cx, box_bot_y + 12.0 + bt * 0.5, dr_front_z - bot_d * 0.5, km_id, Part3DRole::Drawer));
            }

            // 6. Stationary Metallic Tandem Drawer Slide Rails mounted along BOTH inner carcass side walls
            let rail_y = box_bot_y + 18.0;
            // Left wall flange + chrome runner rail (x = t + 6mm)
            boxes.push(rect_box(4.0, 40.0, dr_actual_d, reg_left + 2.0, rail_y, rail_cz, "app_inox", Part3DRole::Rod));
            boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_left + 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
            // Right wall flange + chrome runner rail (x = cab.width - t - 6mm)
            boxes.push(rect_box(4.0, 40.0, dr_actual_d, reg_right - 2.0, rail_y, rail_cz, "app_inox", Part3DRole::Rod));
            boxes.push(rect_box(10.0, 26.0, dr_actual_d, reg_right - 7.0, rail_y, rail_cz, "metal_chrome", Part3DRole::Rod));
        }
    }

    // Dual-Mode Gola Channel: Option 1 Aluminum L-Profile vs Option 2 Wood/MDF Recessed Strip
    if gola_base_tall && (door_count > 0 || eff_drawers > 0 || cab.category == CabinetCategory::BlindCornerBase) {
        match cab.gola_mode {
            GolaSystemMode::AluminumProfile => {
                boxes.push(rect_box(
                    cab.width,
                    26.0,
                    24.0,
                    cab.width * 0.5,
                    cab.height - 14.0,
                    body_d - 10.0,
                    "gola_alu",
                    Part3DRole::Rod,
                ));
                let gola_m = ((cab.width / 1000.0) * 100.0).round() / 100.0;
                add_hw(
                    "hw_gola_l_profil",
                    tr("Gola L-Profil Alüminyum (mt)", "Gola L-Profile Aluminum (m)"),
                    "metre",
                    gola_m.max(0.1),
                    420.0,
                );
                add_hw(
                    "hw_gola_tapa",
                    tr("Gola Köşe/Uç Tapası", "Gola Corner/End Cap"),
                    "adet",
                    2.0,
                    35.0,
                );
            }
            GolaSystemMode::WoodOverhang => {
                // Wood/MDF recessed Gola channel backing strip (no aluminum profile in BOM!)
                let strip_h = 65.0_f32;
                let recess_z = (body_d - 26.0 - t * 0.5).max(40.0);
                push_part(
                    tr("Ahşap Gola Kanal Çıtası (Üst)", "Wood/MDF Gola Channel Strip (Top)"),
                    fm_id,
                    fm_nm,
                    t,
                    inner_w,
                    strip_h,
                    1,
                    fgrain,
                    fall,
                    vec![],
                    tr("Alüminyum profilsiz ahşap/MDF Gola el kanalı", "Handleless wood/MDF recessed Gola finger channel"),
                    vec![],
                );
                boxes.push(rect_box(
                    inner_w,
                    strip_h,
                    t,
                    cab.width * 0.5,
                    cab.height - strip_h * 0.5,
                    recess_z,
                    fm_id,
                    Part3DRole::EndPanel,
                ));
                // Additional mid wood Gola strip between stacked drawers when >= 2 drawers
                if eff_drawers >= 2 && !is_inner {
                    let mid_count = (eff_drawers - 1) as usize;
                    push_part(
                        tr("Ahşap Gola Ara Çıtası (Çekmece)", "Wood/MDF Gola Mid Strip (Drawer)"),
                        fm_id,
                        fm_nm,
                        t,
                        inner_w,
                        55.0,
                        mid_count,
                        fgrain,
                        fall,
                        vec![],
                        tr("Çekmeceler arası ahşap Gola kanalı", "Intermediate wood/MDF Gola strip between drawers"),
                        vec![],
                    );
                }
            }
        }
    }

    // Real CNC LED Channel 3D warm-white strip + Driver-sized BOM
    if cab.led_channel_enabled {
        let led_m = if is_wardrobe_led_cat(cab.category) {
            let led_h = (box_h - 2.0 * t - 40.0).max(120.0);
            let led_z = (body_d - 45.0).clamp(24.0, (body_d - 24.0).max(24.0));
            let led_cy = cab.plinth_height + box_h * 0.5;
            boxes.push(rect_box(8.0, led_h, 16.0, t + 4.0, led_cy, led_z, "led_warm", Part3DRole::LightRail));
            boxes.push(rect_box(8.0, led_h, 16.0, cab.width - t - 4.0, led_cy, led_z, "led_warm", Part3DRole::LightRail));
            (((led_h * 2.0) / 1000.0) * 100.0).round() / 100.0
        } else {
            let strip_w = (inner_w - 24.0).max(40.0);
            let led_z = (body_d - 55.0).clamp(24.0, (body_d - 24.0).max(24.0));
            boxes.push(rect_box(strip_w, 8.0, 16.0, cab.width * 0.5, cab.plinth_height + 2.0, led_z, "led_warm", Part3DRole::LightRail));
            ((strip_w / 1000.0) * 100.0).round() / 100.0
        };
        let req_w = led_m * 12.0 * 1.25;
        let driver_w = if req_w <= 24.0 { 24 } else if req_w <= 36.0 { 36 } else if req_w <= 60.0 { 60 } else { 100 };
        add_hw(
            "hw_led_kanal",
            tr("LED Alüminyum Kanal + Difüzör (mt)", "LED Aluminum Channel + Diffuser (m)"),
            "metre",
            led_m.max(0.2),
            185.0,
        );
        add_hw(
            "hw_led_serit",
            tr("12V/24V LED Şerit (12W/m)", "12V/24V LED Strip (12W/m)"),
            "metre",
            led_m.max(0.2),
            140.0,
        );
        let driver_lbl = if is_en() {
            format!("LED Transformer / Driver ({}W)", driver_w)
        } else {
            format!("LED Trafo / Sürücü ({}W)", driver_w)
        };
        add_hw(
            "hw_led_trafo",
            &driver_lbl,
            "adet",
            1.0,
            if driver_w <= 36 { 380.0 } else { 540.0 },
        );
    }

    if total_hinges > 0 { add_hw(hp.brand.hinge_hw_id(), hp.hinge_label(), "adet", total_hinges as f32, hp.hinge_unit_price); }
    if has_lift_mech { add_hw(hp.brand.lift_hw_id(), hp.lift_label(), "takim", 1.0, hp.lift_unit_price); }
    if eff_drawers > 0 { add_hw(hp.brand.slide_hw_id(), hp.slide_label(), "takim", eff_drawers as f32, hp.slide_unit_price); }
    if cab.use_minifix { add_hw("hw_minifix", tr("Minifix Bağlantı Takımı", "Minifix Cam & Bolt Set"), "adet", (8 * sections) as f32, 12.0); }
    if cab.use_dowels { add_hw("hw_kavela", tr("Ahşap Kavela (8×35mm)", "Wood Dowel (8×35mm)"), "adet", (8 * sections) as f32, 2.5); }
    if cab.use_shelf_pins && total_shelves > 0 && !is_glass_shelf { add_hw("hw_raf_pimi", tr("Metal Raf Pimi", "Metal Shelf Pin"), "adet", (total_shelves * 4) as f32, 4.0); }
    if total_handles > 0 { add_hw("hw_kulp_160", tr("Profil Kulp (160mm)", "Bar Handle (160mm)"), "adet", total_handles as f32, 110.0); }

    // Per-Module Crown Molding & Under-Cabinet Light Rail
    if cab.crown_mode == TrimJoinMode::PerModule {
        let ch = cab.crown_height_mm.clamp(30.0, 120.0);
        let ret_h = (ch - 0.4).max(20.0);
        push_part(tr("Üst Taç Profili", "Top Crown Molding"), fm_id, fm_nm, t, cab.width + 16.0, ch, 1, fgrain, fall, vec![], tr("Modül bazlı üst taç profili", "Per-module top crown molding"), vec![]);
        push_part(tr("Üst Taç Profili (Yan)", "Top Crown Molding (Side Return)"), fm_id, fm_nm, t, body_d + 16.0, ch, 2, fgrain, fall, vec![], tr("Modül bazlı üst taç yan dönüş", "Per-module crown side return"), vec![]);
        boxes.push(rect_box(cab.width + 16.0, ch, 38.0, cab.width * 0.5, cab.height + ch * 0.5, body_d + 8.0, fm_id, Part3DRole::Crown));
        boxes.push(rect_box(32.0, ret_h, body_d + 16.0, 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
        boxes.push(rect_box(32.0, ret_h, body_d + 16.0, cab.width - 8.0, cab.height + ret_h * 0.5, (body_d + 16.0) * 0.5, fm_id, Part3DRole::Crown));
        add_hw("hw_tac_profili", tr("Üst Taç Profili Bağlantısı", "Crown Molding Mounting Kit"), "takim", 1.0, 65.0);
    }
    if cab.light_rail_mode == TrimJoinMode::PerModule {
        push_part(tr("Alt Işık Bandı", "Under-Cabinet Light Rail"), fm_id, fm_nm, t, cab.width, 30.0, 1, fgrain, fall, vec![], tr("Modül bazlı alt ışık bandı", "Per-module under-cabinet light rail"), vec![]);
        boxes.push(rect_box(cab.width, 30.0, 24.0, cab.width * 0.5, -15.0, body_d + 4.0, fm_id, Part3DRole::LightRail));
    }

    (parts, hw, boxes, notches)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_materials(include_glass: bool) -> Vec<MaterialItem> {
        let mut mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "SNT-18-BYZ".into(), name: "18mm Parlak Beyaz Suntalam".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1350.0, sale_price: 1650.0, stock_qty: 28.0, min_stock_qty: 10.0, color: [232, 234, 238, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_antrasit_mdf".into(), code: "MDF-18-ANT".into(), name: "18mm Mat Antrasit MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2100.0, sale_price: 2550.0, stock_qty: 16.0, min_stock_qty: 6.0, color: [60, 68, 80, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "MDF-08-ARK".into(), name: "8mm Beyaz MDFLAM Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 820.0, sale_price: 1050.0, stock_qty: 22.0, min_stock_qty: 8.0, color: [217, 220, 226, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
        ];
        if include_glass {
            mats.push(MaterialItem { id: "mat_cam_6".into(), code: "CAM-06-SEF".into(), name: "6mm Temperli Şeffaf Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2400.0, sale_price: 3100.0, stock_qty: 10.0, min_stock_qty: 3.0, color: [175, 220, 238, 120], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.9, matched_edge_band_id: String::new() });
            mats.push(MaterialItem { id: "mat_cam_fume_6".into(), code: "CAM-06-FME".into(), name: "6mm Füme Temperli Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2850.0, sale_price: 3650.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [80, 92, 108, 145], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.9, matched_edge_band_id: String::new() });
        }
        mats
    }

    #[test]
    fn test_custom_3_door_1_shelf_cabinet() {
        let cab = create_custom_cabinet_preset("c1", 0, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        assert_eq!(cab.category, CabinetCategory::Custom);
        assert_eq!(cab.width, 1200.0);
        assert_eq!(cab.height, 820.0);
        assert_eq!(cab.depth, 560.0);
        assert_eq!(cab.door_count, 3);
        assert_eq!(cab.shelf_count, 1);
        assert_eq!(cab.top_panel_mode, TopPanelMode::SolidTop);
        assert_eq!(cab.left_end_panel, EndPanelMode::FrontMatch);
        assert_eq!(cab.right_end_panel, EndPanelMode::FrontMatch);

        let mats = test_materials(true);
        let (parts, hw, boxes, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);

        let doors: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Door).collect();
        assert_eq!(doors.len(), 3);
        assert_eq!(doors[0].door_swing, DoorSwing::Left);
        assert_eq!(doors[1].door_swing, DoorSwing::Right);
        assert_eq!(doors[2].door_swing, DoorSwing::Right);

        let shelves: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Shelf).collect();
        assert_eq!(shelves.len(), 1);
        assert!((shelves[0].w - (1200.0 - 36.0 - 2.0)).abs() < 0.5);

        assert!(parts.iter().any(|p| p.name == "Üst Tabla"));
        assert!(boxes.iter().any(|b| b.role == Part3DRole::SideLeft));
        assert!(boxes.iter().any(|b| b.role == Part3DRole::SideRight));
        assert!(boxes.iter().any(|b| b.role == Part3DRole::Back));
        assert!(boxes.iter().any(|b| b.role == Part3DRole::Plinth));
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::EndPanel).count(), 2);
        assert!(hw.iter().any(|h| h.hardware_id == "hw_kulp_160" && (h.quantity - 3.0).abs() < 0.01));
    }

    #[test]
    fn test_clear_and_smoked_glass_shelves() {
        let mut cab = create_custom_cabinet_preset("c2", 1, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        assert_eq!(cab.shelf_mode, ShelfMaterialMode::ClearGlass);
        assert_eq!(cab.shelf_count, 4);

        let mats = test_materials(true);
        let (parts, hw, boxes, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);
        let glass_boxes: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::GlassShelf).collect();
        assert_eq!(glass_boxes.len(), 4);
        assert!(glass_boxes.iter().all(|b| (b.h - 6.0).abs() < 0.01 && b.material_id == "glass_clear"));

        let glass_part = parts.iter().find(|p| p.name == "Temperli Cam Raf (6mm)").expect("ClearGlass cut part");
        assert_eq!(glass_part.material_id, "mat_cam_6");
        assert_eq!(glass_part.quantity, 4);
        assert!((glass_part.thickness - 6.0).abs() < 0.01);

        let pin_hw = hw.iter().find(|h| h.hardware_id == "hw_cam_raf_tutucu").expect("Glass shelf pin hardware");
        assert!((pin_hw.quantity - 16.0).abs() < 0.01);

        // Fallback when catalog has no mat_cam_6
        let mats_no_glass = test_materials(false);
        let (parts_fb, _, _, _) = generate_cabinet_parts(&cab, &mats_no_glass, &[], 0, None);
        let glass_part_fb = parts_fb.iter().find(|p| p.name == "Temperli Cam Raf (6mm)").expect("Fallback glass part");
        assert_eq!(glass_part_fb.material_id, "glass_clear");

        // Smoked glass
        cab.shelf_mode = ShelfMaterialMode::SmokedGlass;
        let (parts_sm, _, boxes_sm, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);
        let sm_part = parts_sm.iter().find(|p| p.name == "Füme Cam Raf (6mm)").expect("Smoked glass cut part");
        assert_eq!(sm_part.material_id, "mat_cam_fume_6");
        assert!(boxes_sm.iter().filter(|b| b.role == Part3DRole::GlassShelf).all(|b| b.material_id == "glass_smoked"));
    }

    #[test]
    fn test_end_panels_front_match_and_full_to_floor() {
        let mats = test_materials(true);

        let cab_fm = create_custom_cabinet_preset("c_fm", 0, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let (parts_fm, _, boxes_fm, _) = generate_cabinet_parts(&cab_fm, &mats, &[], 0, None);
        let ep_boxes_fm: Vec<&Part3DBox> = boxes_fm.iter().filter(|b| b.role == Part3DRole::EndPanel).collect();
        assert_eq!(ep_boxes_fm.len(), 2);
        assert!((ep_boxes_fm[0].h - 720.0).abs() < 0.01);
        assert!((ep_boxes_fm[0].cx - (-9.0)).abs() < 0.01);
        assert!((ep_boxes_fm[1].cx - (1200.0 + 9.0)).abs() < 0.01);
        let left_cp = parts_fm.iter().find(|p| p.name == "Sol Dekoratif Yan Kapama").expect("left end panel cut part");
        let right_cp = parts_fm.iter().find(|p| p.name == "Sağ Dekoratif Yan Kapama").expect("right end panel cut part");
        assert!(left_cp.edge_banding.top > 0.0 && left_cp.edge_banding.bottom > 0.0 && left_cp.edge_banding.left > 0.0 && left_cp.edge_banding.right > 0.0);
        assert_eq!(right_cp.material_id, "mat_antrasit_mdf");

        let cab_ftf = create_custom_cabinet_preset("c_ftf", 2, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let (_, _, boxes_ftf, _) = generate_cabinet_parts(&cab_ftf, &mats, &[], 0, None);
        let ep_boxes_ftf: Vec<&Part3DBox> = boxes_ftf.iter().filter(|b| b.role == Part3DRole::EndPanel).collect();
        assert_eq!(ep_boxes_ftf.len(), 2);
        assert!((ep_boxes_ftf[0].h - 850.0).abs() < 0.01);
        assert!((ep_boxes_ftf[0].cy - 425.0).abs() < 0.01);
    }

    #[test]
    fn test_multi_section_open_top_and_open_back() {
        let mats = test_materials(true);
        let mut cab = create_custom_cabinet_preset("c_bk", 3, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        cab.back_type = BackType::None;
        cab.top_panel_mode = TopPanelMode::Open;

        let (parts, _, boxes, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::Shelf).count(), 12);
        assert!(parts.iter().any(|p| p.name == "İç Bölme Dikme" && p.quantity == 2));
        assert!(!parts.iter().any(|p| p.name == "Arkalık Paneli"));
        assert!(!boxes.iter().any(|b| b.role == Part3DRole::Back));
        assert!(!parts.iter().any(|p| p.ops.iter().any(|op| op.op_type == DrillingType::Groove)));
        assert!(!parts.iter().any(|p| p.name == "Üst Tabla" || p.name == "Üst Kayıt (Ön + Arka)"));
    }

    #[test]
    fn test_backward_compatible_json_deserialization() {
        let old_json = r#"{
            "id": "cab_legacy",
            "name": "Eski Alt Dolap",
            "category": "Base",
            "width": 800.0,
            "height": 820.0,
            "depth": 560.0,
            "x": 100.0,
            "y": 0.0,
            "z": 75.0,
            "rotation_y": 0.0,
            "board_thickness": 18.0,
            "back_thickness": 8.0,
            "back_type": "Groove",
            "plinth_height": 100.0,
            "shelf_count": 1,
            "door_count": 2,
            "door_style": "Overlay",
            "door_swing": "Double",
            "door_profile": "Flat",
            "handle_style": "Bar160",
            "drawer_count": 0,
            "door_gap": 2.0,
            "corner_width_b": 0.0,
            "corner_depth_b": 0.0,
            "section_count": 1,
            "has_hanging_rod": false,
            "inner_drawer_count": 0,
            "slope_side": 0,
            "slope_end_height": 0.0,
            "auto_notch": true,
            "appliance": "None",
            "body_material_id": "mat_beyaz_sunta",
            "front_material_id": "mat_antrasit_mdf",
            "back_material_id": "mat_arkalik_8",
            "edge_band_id": "band_antrasit_08",
            "body_band_thickness": 0.4,
            "front_band_thickness": 0.8,
            "use_minifix": true,
            "use_dowels": true,
            "use_shelf_pins": true
        }"#;

        let parsed: CabinetModule = serde_json::from_str(old_json).expect("legacy JSON must deserialize");
        assert_eq!(parsed.id, "cab_legacy");
        assert_eq!(parsed.shelf_mode, ShelfMaterialMode::Body);
        assert!(parsed.shelf_material_id.is_empty());
        assert_eq!(parsed.shelf_thickness, 0.0);
        assert_eq!(parsed.left_end_panel, EndPanelMode::None);
        assert_eq!(parsed.right_end_panel, EndPanelMode::None);
        assert_eq!(parsed.top_panel_mode, TopPanelMode::Auto);
        assert!(parsed.per_door_swings.is_empty());
        assert_eq!(parsed.bar_overhang_mm, 0.0);
        assert_eq!(parsed.base_support, BaseSupportMode::ContinuousPlinth);
        assert_eq!(parsed.leg_style, LegStyle::ChromeRound);
        assert_eq!(parsed.crown_mode, TrimJoinMode::None);
        assert!((parsed.crown_height_mm - 55.0).abs() < 0.01);
        assert_eq!(parsed.light_rail_mode, TrimJoinMode::None);
        assert_eq!(parsed.hood_config, HoodConfig::default());
        assert!((parsed.fridge_niche_height_mm - 1860.0).abs() < 0.01);
        assert!((parsed.fridge_vent_gap_mm - 50.0).abs() < 0.01);
        assert_eq!(parsed.fridge_top_door_swing, DoorSwing::Lift);
        assert!(!parsed.has_microwave_niche);
        assert!((parsed.oven_base_height_mm - 720.0).abs() < 0.01);
        assert!(parsed.dishwasher_fully_integrated);
        assert!(parsed.sink_alu_tray);
        assert!(parsed.sink_plumbing_open_back);
        assert!(parsed.blind_corner_side_right);
        assert!((parsed.corner_angle_deg - 90.0).abs() < 0.01);
        assert!(!parsed.corner_diagonal_front);

        // Verify ALL arrays and labels on new enums
        assert_eq!(CabinetCategory::ALL.len(), 28);
        assert_eq!(CatalogDomain::ALL.len(), 3);
        assert_eq!(CabinetCategory::Island.group(), PresetGroup::Alt);
        assert!(CabinetCategory::Island.is_base_countertop());
        assert_eq!(CabinetCategory::Custom.group(), PresetGroup::Diger);
        assert_eq!(PresetGroup::Raydolap.label(), "Gardırop");
        assert_eq!(
            CabinetCategory::ALL.iter().filter(|c| c.domain() == CatalogDomain::Wardrobe).count(),
            7
        );
        assert!(CabinetCategory::CornerWardrobe.is_l_corner());
        assert_eq!(BackType::ALL.len(), 4);
        assert_eq!(GolaSystemMode::ALL.len(), 2);
        assert_eq!(DividerMode::ALL.len(), 4);
        assert_eq!(ShelfMaterialMode::ALL.len(), 5);
        assert_eq!(EndPanelMode::ALL.len(), 5);
        assert_eq!(TopPanelMode::ALL.len(), 4);
        assert_eq!(BaseSupportMode::ALL.len(), 4);
        assert_eq!(LegStyle::ALL.len(), 4);
        assert_eq!(TrimJoinMode::ALL.len(), 3);
        assert_eq!(HoodStyle::ALL.len(), 4);
        assert_eq!(HoodFinish::ALL.len(), 3);
        for d in CatalogDomain::ALL { assert!(!d.label().is_empty()); }
        for c in CabinetCategory::ALL {
            assert!(!c.label().is_empty());
            assert!(!c.sub_group_label().is_empty());
            assert!(!c.short_spec().is_empty());
        }
        for b in BackType::ALL { assert!(!b.label().is_empty()); }
        for s in ShelfMaterialMode::ALL { assert!(!s.label().is_empty()); }
        for e in EndPanelMode::ALL { assert!(!e.label().is_empty()); }
        for t in TopPanelMode::ALL { assert!(!t.label().is_empty()); }
        for m in BaseSupportMode::ALL { assert!(!m.label().is_empty()); }
        for l in LegStyle::ALL { assert!(!l.label().is_empty()); }
        for j in TrimJoinMode::ALL { assert!(!j.label().is_empty()); }
        for h in HoodStyle::ALL { assert!(!h.label().is_empty()); }
        for f in HoodFinish::ALL { assert!(!f.label().is_empty()); }
    }

    #[test]
    fn test_interior_drawer_boxes_and_cidar_hardware() {
        let mats = test_materials(true);

        // 1. 3-Drawer Base Cabinet: must emit complete 3D drawer boxes (5 parts x 3 = 15 Drawer boxes)
        //    + stationary Tandem rails on both inner side walls + Minifix blocks
        let drw_cab = create_cabinet_from_preset(
            "c_drw",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (_, _, drw_boxes, _) = generate_cabinet_parts(&drw_cab, &mats, &[], 0, None);
        let drawer_parts: Vec<&Part3DBox> = drw_boxes.iter().filter(|b| b.role == Part3DRole::Drawer).collect();
        // 3 drawers * (Front Klapa + Left Side + Right Side + Back + Bottom) = 15 boxes
        assert_eq!(drawer_parts.len(), 15);
        // Verify drawer sides (depth >= 250mm, thin width <= 18mm)
        let drawer_sides: Vec<&&Part3DBox> = drawer_parts.iter().filter(|b| b.w <= 18.0 && b.d >= 250.0).collect();
        assert_eq!(drawer_sides.len(), 6);
        // Verify drawer bottoms (8mm thick)
        let drawer_bottoms: Vec<&&Part3DBox> = drawer_parts.iter().filter(|b| (b.h - 8.0).abs() < 0.1 && b.d >= 200.0).collect();
        assert_eq!(drawer_bottoms.len(), 3);
        // Verify drawer backs (seated behind front klapa)
        let drawer_backs: Vec<&&Part3DBox> = drawer_parts.iter().filter(|b| b.d <= 18.0 && b.cz < drw_cab.depth * 0.5).collect();
        assert_eq!(drawer_backs.len(), 3);
        // Verify stationary chrome Tandem rails mounted on BOTH left (x ≈ t + 7) & right (x ≈ W - t - 7) inner carcass walls
        let chrome_rails: Vec<&Part3DBox> = drw_boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "metal_chrome" && b.d >= 250.0)
            .collect();
        assert_eq!(chrome_rails.len(), 6); // 3 drawers * 2 side walls
        assert!(chrome_rails.iter().any(|r| (r.cx - (18.0 + 7.0)).abs() < 2.0));
        assert!(chrome_rails.iter().any(|r| (r.cx - (drw_cab.width - 18.0 - 7.0)).abs() < 2.0));
        // Verify Minifix metallic blocks on inner walls
        let minifix_blocks: Vec<&Part3DBox> = drw_boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "metal_chrome" && (b.w - 16.0).abs() < 0.1 && (b.h - 14.0).abs() < 0.1)
            .collect();
        assert_eq!(minifix_blocks.len(), 8);

        // 2. Wall-Hung Hinged Cabinet (2 doors, 2 shelves): must emit hinge mounting plates,
        //    shelf support pins, minifix blocks, AND top-rear wall mounting brackets!
        let wall_cab = create_cabinet_from_preset(
            "c_wall",
            CabinetCategory::Wall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (_, _, wall_boxes, _) = generate_cabinet_parts(&wall_cab, &mats, &[], 0, None);
        // Hinge mounting plates (12x42x36mm chrome): 2 doors * 2 hinges = 4 plates
        let hinge_plates: Vec<&Part3DBox> = wall_boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "metal_chrome" && (b.w - 12.0).abs() < 0.1 && (b.h - 42.0).abs() < 0.1)
            .collect();
        assert_eq!(hinge_plates.len(), 4);
        // Shelf support pins (10x10x14mm chrome): 2 shelves * 4 pins = 8 pins
        let shelf_pins: Vec<&Part3DBox> = wall_boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "metal_chrome" && (b.w - 10.0).abs() < 0.1 && (b.h - 10.0).abs() < 0.1)
            .collect();
        assert_eq!(shelf_pins.len(), 8);
        // Wall-hung suspension brackets (32x44x38mm chrome): 2 top-rear corners
        let wall_brackets: Vec<&Part3DBox> = wall_boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "metal_chrome" && (b.w - 32.0).abs() < 0.1 && (b.h - 44.0).abs() < 0.1)
            .collect();
        assert_eq!(wall_brackets.len(), 2);
    }

    #[test]
    fn test_all_nested_ops_and_contours_stay_inside_placed_parts() {
        use crate::core::nesting::run_nesting;

        // Test BOTH grain-free (free rotation) AND grain-locked (sheet grain alignment) materials,
        // plus portrait (2100x2800) AND landscape (2800x2100) sheets.
        let scenarios: [(&str, bool, f32, f32); 3] = [
            ("grain_free_portrait", false, 2100.0, 2800.0),
            ("grain_locked_portrait", true, 2100.0, 2800.0),
            ("grain_locked_landscape", true, 2800.0, 2100.0),
        ];

        let mut total_checked_parts = 0usize;
        let mut total_checked_ops = 0usize;
        let mut total_checked_contours = 0usize;
        let mut saw_rotated = false;
        let mut saw_unrotated = false;

        for (label, has_grain, sw, sh) in scenarios {
            let mut mats = test_materials(true);
            for m in &mut mats {
                m.has_grain = has_grain && m.category != "arkalik" && m.category != "cam";
                if m.category != "cam" {
                    m.sheet_width = sw;
                    m.sheet_height = sh;
                }
            }

            let mut all_parts: Vec<CutPart> = Vec::new();
            for (idx, &cat) in CabinetCategory::ALL.iter().enumerate() {
                let cab = create_cabinet_from_preset(
                    &format!("cat_{}", idx),
                    cat,
                    0.0,
                    0.0,
                    "mat_beyaz_sunta",
                    "mat_antrasit_mdf",
                    "mat_arkalik_8",
                    "band_antrasit_08",
                );
                let (mut parts, _, _, _) = generate_cabinet_parts(&cab, &mats, &[], idx, None);
                all_parts.append(&mut parts);
            }

            // Extra edge cases: asymmetric CornerLBase (wb > wa) & left-sloped SlopedWardrobe
            let mut asym_corner = create_cabinet_from_preset(
                "asym_corner",
                CabinetCategory::CornerLBase,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            asym_corner.width = 750.0;
            asym_corner.corner_width_b = 1100.0;
            let (mut ac_parts, _, _, _) = generate_cabinet_parts(&asym_corner, &mats, &[], 30, None);
            all_parts.append(&mut ac_parts);

            let mut left_slope = create_cabinet_from_preset(
                "left_slope",
                CabinetCategory::SlopedWardrobe,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            left_slope.slope_side = 1;
            let (mut ls_parts, _, _, _) = generate_cabinet_parts(&left_slope, &mats, &[], 31, None);
            all_parts.append(&mut ls_parts);

            // All 4 HoodStyle variants + FrontWoodFascia with chimney box & side panels + PerModule Crown/LightRail
            for (h_idx, h_style) in HoodStyle::ALL.iter().enumerate() {
                let mut hcab = create_cabinet_from_preset(
                    &format!("hood_style_{}", h_idx),
                    CabinetCategory::Hood,
                    0.0,
                    0.0,
                    "mat_beyaz_sunta",
                    "mat_antrasit_mdf",
                    "mat_arkalik_8",
                    "band_antrasit_08",
                );
                hcab.hood_config.style = *h_style;
                if *h_style == HoodStyle::FrontWoodFascia {
                    hcab.hood_config.show_chimney_box = true;
                    hcab.hood_config.include_side_panels = true;
                    hcab.crown_mode = TrimJoinMode::PerModule;
                    hcab.light_rail_mode = TrimJoinMode::PerModule;
                }
                let (mut hp, _, _, _) = generate_cabinet_parts(&hcab, &mats, &[], 32 + h_idx, None);
                all_parts.append(&mut hp);
            }

            // OvenTall with built-in Microwave niche enabled + Fridge Double doors + BlindCornerBase left + Semi-integrated Dishwasher
            let mut oven_mw = create_cabinet_from_preset(
                "oven_mw_nest",
                CabinetCategory::OvenTall,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            oven_mw.has_microwave_niche = true;
            let (mut omw_parts, _, _, _) = generate_cabinet_parts(&oven_mw, &mats, &[], 36, None);
            all_parts.append(&mut omw_parts);

            let mut fridge_dbl = create_cabinet_from_preset(
                "fridge_dbl_nest",
                CabinetCategory::Fridge,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            fridge_dbl.fridge_top_door_swing = DoorSwing::Double;
            fridge_dbl.height = 2400.0;
            let (mut fd_parts, _, _, _) = generate_cabinet_parts(&fridge_dbl, &mats, &[], 37, None);
            all_parts.append(&mut fd_parts);

            let mut bc_left = create_cabinet_from_preset(
                "bc_left_nest",
                CabinetCategory::BlindCornerBase,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            bc_left.blind_corner_side_right = false;
            let (mut bcl_parts, _, _, _) = generate_cabinet_parts(&bc_left, &mats, &[], 38, None);
            all_parts.append(&mut bcl_parts);

            // Curved kerf-bending base cabinet + 45° waterfall island
            let mut curved_base = create_cabinet_from_preset(
                "curved_base_nest",
                CabinetCategory::Base,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            curved_base.curved_radius_mm = 180.0;
            let (mut cb_parts, _, _, _) = generate_cabinet_parts(&curved_base, &mats, &[], 39, None);
            all_parts.append(&mut cb_parts);

            let mut wf_island = create_cabinet_from_preset(
                "wf_island_nest",
                CabinetCategory::Island,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            wf_island.waterfall_sides = true;
            wf_island.curved_radius_mm = 120.0;
            let (mut wfi_parts, _, _, _) = generate_cabinet_parts(&wf_island, &mats, &[], 40, None);
            all_parts.append(&mut wfi_parts);

            // Verify CutPart local invariants before nesting
            for cp in &all_parts {
                for op in &cp.ops {
                    assert!(
                        op.x >= -0.05 && op.x <= cp.cut_length + 0.05 && op.y >= -0.05 && op.y <= cp.cut_width + 0.05,
                        "[{}] CutPart {} ({}) op {} ({:.2},{:.2}) outside cut dims {:.2}x{:.2}",
                        label, cp.code, cp.name, op.id, op.x, op.y, cp.cut_length, cp.cut_width
                    );
                    if op.op_type == DrillingType::Groove {
                        assert!(
                            op.x2 >= -0.05 && op.x2 <= cp.cut_length + 0.05 && op.y2 >= -0.05 && op.y2 <= cp.cut_width + 0.05,
                            "[{}] CutPart {} ({}) groove end ({:.2},{:.2}) outside cut dims {:.2}x{:.2}",
                            label, cp.code, cp.name, op.x2, op.y2, cp.cut_length, cp.cut_width
                        );
                    }
                }
                for pt in &cp.contour {
                    assert!(
                        pt.x >= -0.5 && pt.x <= cp.cut_length + 0.5 && pt.y >= -0.5 && pt.y <= cp.cut_width + 0.5,
                        "[{}] CutPart {} ({}) contour pt ({:.2},{:.2}) outside cut dims {:.2}x{:.2}",
                        label, cp.code, cp.name, pt.x, pt.y, cp.cut_length, cp.cut_width
                    );
                }
            }

            // Run BOTH MaxRects and Guillotine nesting modes
            for mode in [NestingMode::MaxRects, NestingMode::Guillotine] {
                let res = run_nesting(&all_parts, &mats, mode, 4.0, 10.0);
                assert!(!res.sheets.is_empty(), "[{}] {:?} produced no sheets", label, mode);
                for sh_item in &res.sheets {
                    for p in &sh_item.placements {
                        total_checked_parts += 1;
                        if p.rotated { saw_rotated = true; } else { saw_unrotated = true; }

                        let min_x = p.x - 0.1;
                        let max_x = p.x + p.width + 0.1;
                        let min_y = p.y - 0.1;
                        let max_y = p.y + p.height + 0.1;

                        for op in &p.ops {
                            total_checked_ops += 1;
                            let (wx, wy) = if p.rotated {
                                (p.x + op.y, p.y + op.x)
                            } else {
                                (p.x + op.x, p.y + op.y)
                            };
                            assert!(
                                wx >= min_x && wx <= max_x && wy >= min_y && wy <= max_y,
                                "[{}] {:?} sheet #{} part {} ({}, rot={}) rect=({:.1}..{:.1}, {:.1}..{:.1}) op {} ({:.1},{:.1}) -> sheet ({:.1},{:.1}) OUT OF BOUNDS",
                                label, mode, sh_item.sheet_index, p.part_code, p.part_name, p.rotated,
                                p.x, p.x + p.width, p.y, p.y + p.height, op.id, op.x, op.y, wx, wy
                            );
                            if op.op_type == DrillingType::Groove {
                                let (wx2, wy2) = if p.rotated {
                                    (p.x + op.y2, p.y + op.x2)
                                } else {
                                    (p.x + op.x2, p.y + op.y2)
                                };
                                assert!(
                                    wx2 >= min_x && wx2 <= max_x && wy2 >= min_y && wy2 <= max_y,
                                    "[{}] {:?} sheet #{} part {} ({}, rot={}) rect=({:.1}..{:.1}, {:.1}..{:.1}) groove2 ({:.1},{:.1}) -> sheet ({:.1},{:.1}) OUT OF BOUNDS",
                                    label, mode, sh_item.sheet_index, p.part_code, p.part_name, p.rotated,
                                    p.x, p.x + p.width, p.y, p.y + p.height, op.x2, op.y2, wx2, wy2
                                );
                            }
                        }

                        let c_min_x = p.x - 1.0;
                        let c_max_x = p.x + p.width + 1.0;
                        let c_min_y = p.y - 1.0;
                        let c_max_y = p.y + p.height + 1.0;
                        for pt in &p.contour {
                            total_checked_contours += 1;
                            let (wx, wy) = if p.rotated {
                                (p.x + pt.y, p.y + pt.x)
                            } else {
                                (p.x + pt.x, p.y + pt.y)
                            };
                            assert!(
                                wx >= c_min_x && wx <= c_max_x && wy >= c_min_y && wy <= c_max_y,
                                "[{}] {:?} sheet #{} part {} ({}, rot={}) rect=({:.1}..{:.1}, {:.1}..{:.1}) contour ({:.1},{:.1}) -> sheet ({:.1},{:.1}) OUT OF BOUNDS",
                                label, mode, sh_item.sheet_index, p.part_code, p.part_name, p.rotated,
                                p.x, p.x + p.width, p.y, p.y + p.height, pt.x, pt.y, wx, wy
                            );
                        }
                    }
                }
            }
        }

        assert!(total_checked_parts > 100, "expected many placed parts, got {}", total_checked_parts);
        assert!(total_checked_ops > 500, "expected many CNC ops, got {}", total_checked_ops);
        assert!(total_checked_contours > 20, "expected non-empty CNC contours, got {}", total_checked_contours);
        assert!(saw_rotated && saw_unrotated, "expected both rotated and unrotated placements");
    }

    #[test]
    fn test_corner_l_base_default_100mm_stretchers_and_all_base_stretchers() {
        let mats = test_materials(true);

        // 1. CornerLBase default (TopPanelMode::Auto) emits 100mm connecting stretchers, NO full L-top plate!
        let cl_base = create_cabinet_from_preset(
            "cl_b",
            CabinetCategory::CornerLBase,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (parts, _, _, _) = generate_cabinet_parts(&cl_base, &mats, &[], 0, None);
        assert!(
            !parts.iter().any(|p| p.name == "L-Köşe Üst Tabla"),
            "CornerLBase default must NOT emit full L-top plate"
        );
        let stretchers: Vec<&CutPart> = parts
            .iter()
            .filter(|p| p.name == "L-Köşe Üst Kayıt (100mm)")
            .collect();
        assert!(
            stretchers.len() >= 2,
            "CornerLBase default must emit 100mm connecting stretchers"
        );
        assert!(stretchers.iter().all(|p| (p.net_width - 100.0).abs() < 0.1));

        // Explicit TopPanelMode::SolidTop on CornerLBase still emits full L-top plate
        let mut cl_solid = cl_base.clone();
        cl_solid.top_panel_mode = TopPanelMode::SolidTop;
        let (solid_parts, _, _, _) = generate_cabinet_parts(&cl_solid, &mats, &[], 0, None);
        assert!(solid_parts.iter().any(|p| p.name == "L-Köşe Üst Tabla"));

        // CornerLWall keeps full L-top plate by default
        let cl_wall = create_cabinet_from_preset(
            "cl_w",
            CabinetCategory::CornerLWall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (wall_parts, _, _, _) = generate_cabinet_parts(&cl_wall, &mats, &[], 0, None);
        assert!(wall_parts.iter().any(|p| p.name == "L-Köşe Üst Tabla"));

        // 2. All standard non-sink, non-dishwasher kitchen base cabinets emit 2x100mm flat stretchers
        //    (NEVER full Üst Tabla); Sink emits 2x100mm VERTICAL top connecting rails; Dishwasher has NO carcass!
        for cat in [
            CabinetCategory::Base,
            CabinetCategory::Hob,
            CabinetCategory::Drawer,
            CabinetCategory::BlindCornerBase,
            CabinetCategory::Island,
        ] {
            let cab = create_cabinet_from_preset(
                "b_test",
                cat,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            let (bparts, _, _, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);
            assert!(
                !bparts.iter().any(|p| p.name == "Üst Tabla"),
                "{:?} must NOT emit full Üst Tabla by default",
                cat
            );
            assert!(
                bparts.iter().any(|p| p.name == "Üst Kayıt (Ön + Arka)" && p.quantity == 2 && (p.net_width - 100.0).abs() < 0.1),
                "{:?} must emit 2x100mm top stretchers by default",
                cat
            );
        }
    }

    #[test]
    fn test_sink_vertical_top_connecting_rails() {
        let mats = test_materials(true);
        let sink = create_cabinet_from_preset(
            "sink_1",
            CabinetCategory::Sink,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (parts, _, boxes, _) = generate_cabinet_parts(&sink, &mats, &[], 0, None);

        // Must NOT emit flat horizontal stretchers or full top plate
        assert!(!parts.iter().any(|p| p.name == "Üst Kayıt (Ön + Arka)"));
        assert!(!parts.iter().any(|p| p.name == "Üst Tabla"));

        // Must emit 2x 100mm vertical rails CutPart with top+bottom edge banding and valid Minifix ops
        let rail_cp = parts
            .iter()
            .find(|p| p.name == "Evye Ön/Arka Düşey Kayıt (100mm)")
            .expect("Sink must emit vertical rail CutPart");
        assert_eq!(rail_cp.quantity, 2);
        assert!((rail_cp.net_length - (sink.width - 36.0)).abs() < 0.1);
        assert!((rail_cp.net_width - 100.0).abs() < 0.1);
        assert_eq!(rail_cp.notes, "Evye haznesi için düşey (dik) üst bağlantı kayıdı");
        assert!((rail_cp.edge_banding.top - sink.body_band_thickness).abs() < 0.01);
        assert!((rail_cp.edge_banding.bottom - sink.body_band_thickness).abs() < 0.01);
        assert_eq!(rail_cp.edge_banding.left, 0.0);
        assert_eq!(rail_cp.edge_banding.right, 0.0);
        let top_ops: Vec<&DrillingOperation> = rail_cp.ops.iter().filter(|o| o.face == DrillingFace::Top).collect();
        let edge_ops: Vec<&DrillingOperation> = rail_cp.ops.iter().filter(|o| o.face != DrillingFace::Top).collect();
        assert_eq!(top_ops.len(), 4);
        assert!(edge_ops.len() >= 4, "sink vertical rail must emit 5-face horizontal edge ops");
        for op in &top_ops {
            assert_eq!(op.op_type, DrillingType::MinifixCam);
        }
        for op in &rail_cp.ops {
            assert!(op.x >= 0.0 && op.x <= rail_cp.cut_length);
            assert!(op.y >= 0.0 && op.y <= rail_cp.cut_width);
        }

        // Verify 3D boxes: 2 upright vertical rails (h == 100.0, d == 18.0, cy == height - 50.0)
        // at rear (cz == 9.0) and front (cz == depth - 9.0), and ZERO flat 100mm-deep stretchers!
        let vertical_rails: Vec<&Part3DBox> = boxes
            .iter()
            .filter(|b| {
                b.role == Part3DRole::Body
                    && (b.h - 100.0).abs() < 0.1
                    && (b.d - 18.0).abs() < 0.1
                    && (b.cy - (sink.height - 50.0)).abs() < 0.1
            })
            .collect();
        assert_eq!(vertical_rails.len(), 2, "Expected 2 vertical 100mm x 18mm rails on Sink");
        assert!(vertical_rails.iter().any(|b| (b.cz - 9.0).abs() < 0.1), "Expected rear vertical rail at cz=9");
        assert!(vertical_rails.iter().any(|b| (b.cz - (sink.depth - 9.0)).abs() < 0.1), "Expected front vertical rail at cz=depth-9");

        let flat_stretchers: Vec<&Part3DBox> = boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Body && (b.h - 18.0).abs() < 0.1 && (b.d - 100.0).abs() < 0.1)
            .collect();
        assert!(flat_stretchers.is_empty(), "Sink must NOT emit flat horizontal stretchers");

        // Explicit TopPanelMode::Stretchers on Sink also emits vertical rails; SolidTop overrides to full top
        let mut sink_str = sink.clone();
        sink_str.top_panel_mode = TopPanelMode::Stretchers;
        let (sp, _, _, _) = generate_cabinet_parts(&sink_str, &mats, &[], 0, None);
        assert!(sp.iter().any(|p| p.name == "Evye Ön/Arka Düşey Kayıt (100mm)"));

        let mut sink_solid = sink;
        sink_solid.top_panel_mode = TopPanelMode::SolidTop;
        let (solid_p, _, _, _) = generate_cabinet_parts(&sink_solid, &mats, &[], 0, None);
        assert!(solid_p.iter().any(|p| p.name == "Üst Tabla"));
        assert!(!solid_p.iter().any(|p| p.name == "Evye Ön/Arka Düşey Kayıt (100mm)"));
    }

    #[test]
    fn test_corner_wardrobe_parts_shelves_rod_and_contours() {
        let mats = test_materials(true);
        let cw = create_cabinet_from_preset(
            "cw_1",
            CabinetCategory::CornerWardrobe,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(cw.width, 1100.0);
        assert_eq!(cw.height, 2400.0);
        assert_eq!(cw.depth, 600.0);
        assert_eq!(cw.corner_width_b, 1100.0);
        assert_eq!(cw.shelf_count, 3);
        assert!(cw.has_hanging_rod);

        let (parts, hw, boxes, _) = generate_cabinet_parts(&cw, &mats, &[], 0, None);
        assert!(parts.iter().any(|p| p.name == "L-Köşe Alt Tabla" && !p.contour.is_empty()));
        assert!(parts.iter().any(|p| p.name == "L-Köşe Üst Tabla" && !p.contour.is_empty()));
        assert!(parts.iter().any(|p| p.name == "L-Köşe Hareketli Raf" && p.quantity == 3 && !p.contour.is_empty()));
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::Shelf).count(), 3);
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::Rod).count(), 2);
        assert!(hw.iter().any(|h| h.hardware_id == "hw_aski_borusu"));
        for p in &parts {
            for pt in &p.contour {
                assert!(pt.x >= -0.05 && pt.x <= p.cut_length + 0.05 && pt.y >= -0.05 && pt.y <= p.cut_width + 0.05);
            }
        }
    }

    #[test]
    fn test_island_back_cladding_and_100mm_stretchers() {
        let mats = test_materials(true);
        let isl = create_cabinet_from_preset(
            "isl_1",
            CabinetCategory::Island,
            1000.0,
            1200.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(isl.width, 1800.0);
        assert_eq!(isl.height, 820.0);
        assert_eq!(isl.depth, 900.0);
        assert_eq!(isl.plinth_height, 100.0);
        assert_eq!(isl.shelf_count, 1);
        assert_eq!(isl.door_count, 3);
        assert_eq!(isl.drawer_count, 0);
        assert_eq!(isl.left_end_panel, EndPanelMode::FrontMatch);
        assert_eq!(isl.right_end_panel, EndPanelMode::FrontMatch);
        assert_eq!(isl.top_panel_mode, TopPanelMode::Stretchers);
        assert!((isl.bar_overhang_mm - 250.0).abs() < 0.01);

        let (parts, _, boxes, _) = generate_cabinet_parts(&isl, &mats, &[], 0, None);

        // 100mm front + rear stretchers
        assert!(parts.iter().any(|p| p.name == "Üst Kayıt (Ön + Arka)" && p.quantity == 2 && (p.net_width - 100.0).abs() < 0.1));
        assert!(!parts.iter().any(|p| p.name == "Üst Tabla"));

        // 18mm Decorative Back Cladding Panel CutPart with 4-edge front PVC banding
        let back_cp = parts
            .iter()
            .find(|p| p.name == "Ada Arka Dekoratif Kaplama")
            .expect("Island must emit Ada Arka Dekoratif Kaplama CutPart");
        assert_eq!(back_cp.material_id, "mat_antrasit_mdf");
        assert!((back_cp.thickness - 18.0).abs() < 0.01);
        assert!(
            back_cp.edge_banding.top > 0.0
                && back_cp.edge_banding.bottom > 0.0
                && back_cp.edge_banding.left > 0.0
                && back_cp.edge_banding.right > 0.0
        );

        // 3D EndPanel boxes: Left + Right + Back Cladding at cz = -t * 0.5 (-9.0)
        let end_panels: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::EndPanel).collect();
        assert_eq!(end_panels.len(), 3);
        let back_box = end_panels
            .iter()
            .find(|b| (b.cz - (-9.0)).abs() < 0.1)
            .expect("Island must have back cladding 3D box at cz = -t * 0.5");
        assert_eq!(back_box.material_id, "mat_antrasit_mdf");
        assert!((back_box.d - 18.0).abs() < 0.1);
    }

    #[test]
    fn test_visible_legs_emit_4_or_6_legs_and_zero_plinth_parts() {
        let mats = test_materials(true);

        // 1. Standard 800mm Base cabinet with VisibleLegs -> 4 legs, ZERO plinth CutPart/3DBox, matching leg hardware
        let mut base = create_cabinet_from_preset(
            "leg_b1",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(base.base_support, BaseSupportMode::ContinuousPlinth);
        // ContinuousPlinth emits ZERO per-module Part3DRole::Plinth boxes (rendered by generate_auto_trim)
        let (cp_parts, _, cp_boxes, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
        assert!(!cp_boxes.iter().any(|b| b.role == Part3DRole::Plinth));
        assert!(cp_parts.iter().any(|p| p.name.contains("Ön Baza")));

        // Switch to VisibleLegs across all 4 LegStyle finishes
        base.base_support = BaseSupportMode::VisibleLegs;
        let expected = [
            (LegStyle::ChromeRound, "leg_chrome", "hw_ayak_krom"),
            (LegStyle::MatteBlackSquare, "leg_black", "hw_ayak_siyah"),
            (LegStyle::WoodTapered, "leg_wood", "hw_ayak_ahsap"),
            (LegStyle::BrushedBrass, "leg_brass", "hw_ayak_pirinc"),
        ];
        for (style, exp_mat, exp_hw) in expected {
            base.leg_style = style;
            let (parts, hw, boxes, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
            assert!(!parts.iter().any(|p| p.name.contains("Baza")), "VisibleLegs must emit ZERO plinth cut parts");
            assert!(!boxes.iter().any(|b| b.role == Part3DRole::Plinth), "VisibleLegs must emit ZERO plinth 3D boxes");
            let legs: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Leg).collect();
            assert_eq!(legs.len(), 4, "800mm cabinet must emit 4 legs");
            assert!(legs.iter().all(|l| l.material_id == exp_mat && (l.h - base.plinth_height).abs() < 0.1));
            assert!(hw.iter().any(|h| h.hardware_id == exp_hw && (h.quantity - 4.0).abs() < 0.01));
            assert!(!hw.iter().any(|h| h.hardware_id == "hw_baza_ayagi"));
        }

        // 2. Wide >= 1000mm cabinet with VisibleLegs -> 6 legs + hw qty 6
        base.width = 1200.0;
        base.leg_style = LegStyle::MatteBlackSquare;
        let (_, hw6, boxes6, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
        assert_eq!(boxes6.iter().filter(|b| b.role == Part3DRole::Leg).count(), 6);
        assert!(hw6.iter().any(|h| h.hardware_id == "hw_ayak_siyah" && (h.quantity - 6.0).abs() < 0.01));

        // 3. L-Corner cabinet with VisibleLegs -> 6 legs + ZERO plinth
        let mut corner = create_cabinet_from_preset(
            "leg_c1",
            CabinetCategory::CornerLBase,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        corner.base_support = BaseSupportMode::VisibleLegs;
        corner.leg_style = LegStyle::BrushedBrass;
        let (cparts, chw, cboxes, _) = generate_cabinet_parts(&corner, &mats, &[], 0, None);
        assert!(!cparts.iter().any(|p| p.name.contains("Baza")));
        assert!(!cboxes.iter().any(|b| b.role == Part3DRole::Plinth));
        assert_eq!(cboxes.iter().filter(|b| b.role == Part3DRole::Leg && b.material_id == "leg_brass").count(), 6);
        assert!(chw.iter().any(|h| h.hardware_id == "hw_ayak_pirinc" && (h.quantity - 6.0).abs() < 0.01));

        // 4. BaseSupportMode::None -> ZERO plinth AND ZERO legs
        base.base_support = BaseSupportMode::None;
        let (nparts, nhw, nboxes, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
        assert!(!nparts.iter().any(|p| p.name.contains("Baza")));
        assert!(!nboxes.iter().any(|b| matches!(b.role, Part3DRole::Plinth | Part3DRole::Leg)));
        assert!(!nhw.iter().any(|h| h.hardware_id.starts_with("hw_ayak_") || h.hardware_id == "hw_baza_ayagi"));
    }

    #[test]
    fn test_hood_styles_and_front_wood_fascia_two_rails_cutlist_and_cnc_bounds() {
        let mats = test_materials(true);

        // 1. BuiltInCabinet (default Hood)
        let mut hood = create_cabinet_from_preset(
            "hood_1",
            CabinetCategory::Hood,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(hood.base_support, BaseSupportMode::None);
        assert_eq!(hood.hood_config.style, HoodStyle::BuiltInCabinet);
        let (p_bi, hw_bi, b_bi, _) = generate_cabinet_parts(&hood, &mats, &[], 0, None);
        assert!(p_bi.iter().any(|p| p.name == "Davlumbaz Alt Tablası (Kesimli)" && p.notes.contains("Davlumbaz kesimi:")));
        let app_bi = b_bi.iter().find(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood).expect("BuiltIn hood appliance");
        assert!((app_bi.cy - 14.0).abs() < 0.1 && (app_bi.h - 68.0).abs() < 0.1);
        assert!(b_bi.iter().any(|b| b.role == Part3DRole::HoodDuct));
        assert!(hw_bi.iter().any(|h| h.name.contains("Gömme Aspiratör")));
        assert!(hw_bi.iter().any(|h| h.name.contains("Baca Borusu")));

        // 2. FrontWoodFascia (Önden Ahşap Geçirmeli — 2 Bağlantı Kayıtlı, include_side_panels=false)
        hood.hood_config.style = HoodStyle::FrontWoodFascia;
        hood.hood_config.fascia_height_mm = 220.0;
        hood.hood_config.rail_width_mm = 100.0;
        hood.hood_config.include_side_panels = false;
        hood.hood_config.show_chimney_box = false;
        let (p_fw, hw_fw, b_fw, _) = generate_cabinet_parts(&hood, &mats, &[], 0, None);
        assert!(!b_fw.iter().any(|b| matches!(b.role, Part3DRole::Door | Part3DRole::SideLeft | Part3DRole::SideRight)));
        assert_eq!(b_fw.iter().filter(|b| b.role == Part3DRole::HoodRail).count(), 2, "Must emit 2 connecting rails");
        assert_eq!(b_fw.iter().filter(|b| b.role == Part3DRole::HoodFascia).count(), 1, "Must emit 1 front wood fascia");
        assert_eq!(b_fw.iter().filter(|b| b.role == Part3DRole::HoodDuct).count(), 1, "Must emit vertical exhaust duct");
        let app_fw = b_fw.iter().find(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood).expect("FrontWoodFascia hood unit");
        assert!((app_fw.cy - 16.0).abs() < 0.1 && (app_fw.h - 74.0).abs() < 0.1);
        let top_rail_cp = p_fw.iter().find(|p| p.name == "Davlumbaz Üst Bağlantı Kaydı").expect("top rail cutpart");
        let bot_rail_cp = p_fw.iter().find(|p| p.name == "Davlumbaz Alt Bağlantı Kaydı").expect("bottom rail cutpart");
        let fascia_cp = p_fw.iter().find(|p| p.name == "Davlumbaz Ön Ahşap Klapa").expect("fascia cutpart");
        assert!((top_rail_cp.net_length - hood.width).abs() < 0.1);
        assert!((bot_rail_cp.net_width - 100.0).abs() < 0.1);
        assert!((fascia_cp.net_length - hood.width).abs() < 0.1 && (fascia_cp.net_width - 220.0).abs() < 0.1);
        assert!(fascia_cp.edge_banding.top > 0.0 && fascia_cp.edge_banding.bottom > 0.0 && fascia_cp.edge_banding.left > 0.0 && fascia_cp.edge_banding.right > 0.0);
        // Verify valid Minifix + 5-face edge CNC ops inside bounds on both connecting rails
        for rail_cp in [top_rail_cp, bot_rail_cp] {
            let top_ops: Vec<&DrillingOperation> = rail_cp.ops.iter().filter(|o| o.face == DrillingFace::Top).collect();
            let edge_ops: Vec<&DrillingOperation> = rail_cp.ops.iter().filter(|o| o.face != DrillingFace::Top).collect();
            assert_eq!(top_ops.len(), 4);
            assert!(edge_ops.len() >= 4, "hood rail must emit 5-face horizontal edge ops");
            for op in &top_ops {
                assert_eq!(op.op_type, DrillingType::MinifixCam);
            }
            for op in &rail_cp.ops {
                assert!(op.x >= 0.0 && op.x <= rail_cp.cut_length && op.y >= 0.0 && op.y <= rail_cp.cut_width);
            }
        }
        assert!(hw_fw.iter().any(|h| h.name.contains("Ön Ahşap Uygulamalı")));

        // Toggle include_side_panels = true & show_chimney_box = true
        hood.hood_config.include_side_panels = true;
        hood.hood_config.show_chimney_box = true;
        let (p_fw2, _, b_fw2, _) = generate_cabinet_parts(&hood, &mats, &[], 0, None);
        assert!(b_fw2.iter().any(|b| b.role == Part3DRole::SideLeft));
        assert!(b_fw2.iter().any(|b| b.role == Part3DRole::SideRight));
        assert!(p_fw2.iter().any(|p| p.name == "Davlumbaz Baca Kapatma Ön"));
        assert!(p_fw2.iter().any(|p| p.name == "Davlumbaz Baca Kapatma Sol"));
        assert!(p_fw2.iter().any(|p| p.name == "Davlumbaz Baca Kapatma Sağ"));

        // 3. ChimneyExposed (Açık Bacalı T-Tipi) -> zero wood carcass
        hood.hood_config.style = HoodStyle::ChimneyExposed;
        let (p_ce, hw_ce, b_ce, _) = generate_cabinet_parts(&hood, &mats, &[], 0, None);
        assert!(p_ce.is_empty(), "ChimneyExposed must emit zero wood cut parts");
        assert!(b_ce.iter().any(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood && (b.h - 72.0).abs() < 0.1));
        assert!(b_ce.iter().any(|b| b.role == Part3DRole::HoodDuct && (b.w - 240.0).abs() < 0.1));
        assert!(hw_ce.iter().any(|h| h.name == "Duvar Tipi T-Davlumbaz"));

        // 4. SlopedGlass (Eğik Camlı) -> zero wood carcass
        hood.hood_config.style = HoodStyle::SlopedGlass;
        let (p_sg, hw_sg, b_sg, _) = generate_cabinet_parts(&hood, &mats, &[], 0, None);
        assert!(p_sg.is_empty(), "SlopedGlass must emit zero wood cut parts");
        assert!(b_sg.iter().any(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood && (b.h - 340.0).abs() < 0.1));
        assert!(b_sg.iter().any(|b| b.role == Part3DRole::HoodDuct && (b.w - 230.0).abs() < 0.1));
        assert!(hw_sg.iter().any(|h| h.name == "Eğik Camlı Duvar Davlumbazı"));

        // 5. Per-Module Crown & LightRail on standard Wall cabinet
        let mut wall = create_cabinet_from_preset(
            "wall_tr",
            CabinetCategory::Wall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        wall.crown_mode = TrimJoinMode::PerModule;
        wall.crown_height_mm = 65.0;
        wall.light_rail_mode = TrimJoinMode::PerModule;
        let (pw, _, bw, _) = generate_cabinet_parts(&wall, &mats, &[], 0, None);
        assert_eq!(bw.iter().filter(|b| b.role == Part3DRole::Crown).count(), 3);
        assert_eq!(bw.iter().filter(|b| b.role == Part3DRole::LightRail).count(), 1);
        assert!(pw.iter().any(|p| p.name == "Üst Taç Profili"));
        assert!(pw.iter().any(|p| p.name == "Alt Işık Bandı"));
    }

    #[test]
    fn test_fridge_has_open_niche_vent_gap_and_over_fridge_top_cabinet() {
        let mats = test_materials(true);
        let mut fridge = create_cabinet_from_preset(
            "fr_1",
            CabinetCategory::Fridge,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(fridge.plinth_height, 0.0);
        assert!((fridge.fridge_niche_height_mm - 1860.0).abs() < 0.1);
        assert!((fridge.fridge_vent_gap_mm - 50.0).abs() < 0.1);
        assert_eq!(fridge.fridge_top_door_swing, DoorSwing::Lift);

        let (parts, hw, boxes, _) = generate_cabinet_parts(&fridge, &mats, &[], 0, None);

        // Full-height carcass side panels sitting directly on floor
        let side_l = boxes.iter().find(|b| b.role == Part3DRole::SideLeft).expect("Fridge left side");
        let side_r = boxes.iter().find(|b| b.role == Part3DRole::SideRight).expect("Fridge right side");
        assert!((side_l.h - fridge.height).abs() < 0.1 && (side_l.cy - fridge.height * 0.5).abs() < 0.1);
        assert!((side_r.h - fridge.height).abs() < 0.1);

        // NO bottom floor board and NO full-height back panel
        assert!(!parts.iter().any(|p| p.name == "Alt Tabla"), "Fridge must NOT have bottom floor board");
        assert!(!parts.iter().any(|p| p.name == "Arkalık Paneli"), "Fridge must NOT have full-height back panel");

        // Integrated over-fridge top cabinet parts shifted forward by vent_gap (50mm)
        let top_bot = parts.iter().find(|p| p.name == "Buzdolabı Üst Dolap Alt Tablası").expect("top cab bottom");
        let top_ceil = parts.iter().find(|p| p.name == "Buzdolabı Üst Dolap Tavan Tablası").expect("top cab top");
        let top_back = parts.iter().find(|p| p.name == "Buzdolabı Üst Dolap Arkalık").expect("top cab back");
        assert!((top_bot.net_width - (fridge.depth - 50.0)).abs() < 0.1);
        assert!((top_ceil.net_width - (fridge.depth - 50.0)).abs() < 0.1);
        assert!(top_back.net_length < 360.0, "Top back panel must cover ONLY upper cabinet");

        // Back 3D box must sit strictly above niche_h and forward of vent_gap
        let back_box = boxes.iter().find(|b| b.role == Part3DRole::Back).expect("top cabinet 3D back");
        assert!(back_box.cy - back_box.h * 0.5 >= 1860.0 - 2.0);
        assert!(back_box.cz >= 50.0);

        // Appliance box inside lower open niche with real top & rear vent clearance
        let app = boxes.iter().find(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Fridge).expect("Fridge 3D appliance");
        assert!((app.h - (1860.0 - 50.0)).abs() < 0.1);
        assert!((app.cy + app.h * 0.5) <= 1860.0 - 49.0, "Fridge top vent clearance >= 50mm");
        assert!((app.cz - app.d * 0.5) >= 50.0, "Fridge rear vent clearance >= 50mm");

        // Over-fridge door spans ONLY y ∈ [1862 .. 2178] (NEVER covers fridge niche!)
        let doors: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Door).collect();
        assert_eq!(doors.len(), 1);
        assert_eq!(doors[0].door_swing, DoorSwing::Lift);
        assert!((doors[0].h - (320.0 - 4.0)).abs() < 0.1);
        assert!(doors[0].cy - doors[0].h * 0.5 >= 1860.0);
        assert!(hw.iter().any(|h| h.name.contains("Havalandırma Menfezi")));
        assert!(hw.iter().any(|h| h.name.contains("Aventos")));

        // Double-door mode + taller top cabinet (>= 460mm) emits 2 doors + internal shelf
        fridge.height = 2360.0;
        fridge.fridge_top_door_swing = DoorSwing::Double;
        let (p2, hw2, b2, _) = generate_cabinet_parts(&fridge, &mats, &[], 1, None);
        assert_eq!(b2.iter().filter(|b| b.role == Part3DRole::Door).count(), 2);
        assert!(p2.iter().any(|p| p.name == "Buzdolabı Üst Dolap Rafı"));
        assert!(hw2.iter().any(|h| h.hardware_id == "hw_mentese_frenli"));
    }

    #[test]
    fn test_oven_tall_four_zones_with_optional_microwave_and_no_door_overlap() {
        let mats = test_materials(true);
        let mut oven = create_cabinet_from_preset(
            "ov_1",
            CabinetCategory::OvenTall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(oven.drawer_count, 2);
        assert!((oven.oven_base_height_mm - 720.0).abs() < 0.1);
        assert!(!oven.has_microwave_niche);

        // 1. Without microwave niche
        let (p1, hw1, b1, _) = generate_cabinet_parts(&oven, &mats, &[], 0, None);
        assert!(p1.iter().any(|p| p.name == "Fırın Alt Tablası (Havalandırmalı)" && (p.net_width - (oven.depth - 50.0)).abs() < 0.1));
        assert!(p1.iter().any(|p| p.name == "Fırın Üst Tablası (Havalandırmalı)" && (p.net_width - (oven.depth - 50.0)).abs() < 0.1));
        assert!(!p1.iter().any(|p| p.name == "Mikrodalga Üst Tablası (Havalandırmalı)"));
        assert!(hw1.iter().any(|h| h.name.contains("Havalandırma Kanalı")));
        assert!(hw1.iter().any(|h| h.hardware_id == "hw_tandem_ray" && (h.quantity - 2.0).abs() < 0.01));

        let ov_app = b1.iter().find(|b| b.appliance == ApplianceType::Oven).expect("Oven 3D appliance");
        let ov_y0 = ov_app.cy - ov_app.h * 0.5;
        let ov_y1 = ov_app.cy + ov_app.h * 0.5;
        assert!((ov_app.h - 595.0).abs() < 0.1);
        assert!((ov_y0 - 820.0).abs() < 0.1);
        // Zero overlap between doors/drawers and oven!
        for door in b1.iter().filter(|b| b.role == Part3DRole::Door) {
            let dy0 = door.cy - door.h * 0.5;
            assert!(dy0 >= ov_y1 + 18.0, "Upper door overlaps oven niche: door_y0={} vs ov_y1={}", dy0, ov_y1);
        }
        for drw in b1.iter().filter(|b| b.role == Part3DRole::Drawer) {
            let dry1 = drw.cy + drw.h * 0.5;
            assert!(dry1 <= ov_y0 + 0.1, "Lower drawer overlaps oven niche: drw_y1={} vs ov_y0={}", dry1, ov_y0);
        }
        // NO back panel covering oven height range!
        for back in b1.iter().filter(|b| b.role == Part3DRole::Back) {
            let by0 = back.cy - back.h * 0.5;
            let by1 = back.cy + back.h * 0.5;
            assert!(by1 <= ov_y0 + 10.0 || by0 >= ov_y1 - 10.0, "Back panel must NOT block oven niche!");
        }

        // 2. With built-in Microwave niche enabled
        oven.has_microwave_niche = true;
        let (p2, _, b2, _) = generate_cabinet_parts(&oven, &mats, &[], 1, None);
        assert!(p2.iter().any(|p| p.name == "Mikrodalga Üst Tablası (Havalandırmalı)"));
        let mw_app = b2.iter().find(|b| b.appliance == ApplianceType::Microwave).expect("Microwave 3D appliance");
        let mw_y0 = mw_app.cy - mw_app.h * 0.5;
        let mw_y1 = mw_app.cy + mw_app.h * 0.5;
        assert!((mw_app.h - 380.0).abs() < 0.1);
        assert!(mw_y0 >= ov_y1 + 17.5);
        for door in b2.iter().filter(|b| b.role == Part3DRole::Door) {
            let dy0 = door.cy - door.h * 0.5;
            assert!(dy0 >= mw_y1 + 18.0, "Upper door overlaps microwave niche: door_y0={} vs mw_y1={}", dy0, mw_y1);
        }
        for back in b2.iter().filter(|b| b.role == Part3DRole::Back) {
            let by0 = back.cy - back.h * 0.5;
            let by1 = back.cy + back.h * 0.5;
            assert!(by1 <= ov_y0 + 10.0 || by0 >= mw_y1 - 10.0, "Back panel must NOT block oven or microwave niche!");
        }
    }

    #[test]
    fn test_dishwasher_has_no_carcass_box_and_front_door_only() {
        let mats = test_materials(true);
        let mut dw = create_cabinet_from_preset(
            "dw_1",
            CabinetCategory::Dishwasher,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert!(dw.dishwasher_fully_integrated);
        assert_eq!(dw.left_end_panel, EndPanelMode::None);
        assert_eq!(dw.right_end_panel, EndPanelMode::None);

        let (parts, hw, boxes, _) = generate_cabinet_parts(&dw, &mats, &[], 0, None);
        // NO carcass sides, bottom, top, stretchers, or back wood panels — ONLY 1 front appliance door!
        assert_eq!(parts.len(), 1, "Fully integrated Dishwasher without end panels must emit ONLY 1 cut part");
        assert_eq!(parts[0].name, "Bulaşık Makinesi Ankastre Kapağı");
        assert!((parts[0].net_width - (dw.width - 4.0)).abs() < 0.1);
        assert!((parts[0].net_length - ((dw.height - dw.plinth_height) - 4.0)).abs() < 0.1);
        assert!(!parts[0].ops.iter().any(|op| matches!(op.op_type, DrillingType::HingeCup | DrillingType::HingeScrew)), "Dishwasher panel must have ZERO cup hinge holes");
        assert!(!hw.iter().any(|h| h.hardware_id == "hw_mentese_frenli"), "Dishwasher must have ZERO cup hinges in BOM");
        assert!(hw.iter().any(|h| h.hardware_id == "hw_kulp_160"));
        assert!(!boxes.iter().any(|b| matches!(b.role, Part3DRole::SideLeft | Part3DRole::SideRight | Part3DRole::Back | Part3DRole::Body)));
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::Door).count(), 1);
        assert_eq!(boxes.iter().filter(|b| b.appliance == ApplianceType::Dishwasher).count(), 1);

        // Semi-integrated mode: shorter door + visible top stainless control strip + exposed support end panel
        dw.dishwasher_fully_integrated = false;
        dw.right_end_panel = EndPanelMode::FrontMatch;
        let (p2, _, b2, _) = generate_cabinet_parts(&dw, &mats, &[], 1, None);
        assert_eq!(p2.len(), 2, "Semi-integrated DW with right end panel emits door + right end panel");
        let door_cp = p2.iter().find(|p| p.name == "Bulaşık Makinesi Ankastre Kapağı").unwrap();
        assert!((door_cp.net_length - ((dw.height - dw.plinth_height) - 140.0)).abs() < 0.1);
        assert_eq!(b2.iter().filter(|b| b.appliance == ApplianceType::Dishwasher).count(), 2, "Semi-integrated DW emits main body + visible inox top control panel");
        assert_eq!(b2.iter().filter(|b| b.role == Part3DRole::EndPanel).count(), 1);
    }

    #[test]
    fn test_blind_corner_emits_blind_panel_and_handle_clearance_post() {
        let mats = test_materials(true);
        let mut bc = create_cabinet_from_preset(
            "bc_1",
            CabinetCategory::BlindCornerBase,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert!(bc.blind_corner_side_right);

        let (parts, _, boxes, _) = generate_cabinet_parts(&bc, &mats, &[], 0, None);
        let blind = parts.iter().find(|p| p.name == "Kör Köşe Sabit Kapama Paneli").expect("blind fixed panel");
        let post = parts.iter().find(|p| p.name == "Köşe Kulp Payı Dikmesi (50mm)").expect("50mm handle clearance post");
        let active = parts.iter().find(|p| p.name == "Kör Köşe Aktif Kapak").expect("active door");
        assert!((blind.net_width - 520.0).abs() < 1.0);
        assert!((post.net_width - 50.0).abs() < 0.1);
        assert!((active.net_width - 424.0).abs() < 1.0);
        let doors: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Door).collect();
        assert_eq!(doors.len(), 1);
        assert_eq!(doors[0].door_swing, DoorSwing::Left);

        // Flip blind side to left -> active door moves right and swings Right
        bc.blind_corner_side_right = false;
        let (_, _, b2, _) = generate_cabinet_parts(&bc, &mats, &[], 1, None);
        let doors2: Vec<&Part3DBox> = b2.iter().filter(|b| b.role == Part3DRole::Door).collect();
        assert_eq!(doors2.len(), 1);
        assert_eq!(doors2[0].door_swing, DoorSwing::Right);
        assert!(doors2[0].cx > bc.width * 0.5);

        // Also verify Sink open-back plumbing rail + alu tray AND Hob 3-drawer 55mm clearance
        let sink = create_cabinet_from_preset("sk_std", CabinetCategory::Sink, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let (sp, shw, _, _) = generate_cabinet_parts(&sink, &mats, &[], 2, None);
        assert!(sp.iter().any(|p| p.name == "Evye Arka Tesisat Alt Kaydı" && (p.net_width - 140.0).abs() < 0.1));
        assert!(sp.iter().any(|p| p.name == "Alt Tabla" && p.notes.contains("Alüminyum")));
        assert!(shw.iter().any(|h| h.name.contains("Alüminyum Evye Taban Koruyucu")));

        let hob = create_cabinet_from_preset("hb_std", CabinetCategory::Hob, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        assert_eq!(hob.drawer_count, 3);
        let (hp, hhw, hb, _) = generate_cabinet_parts(&hob, &mats, &[], 3, None);
        assert!(hp.iter().any(|p| p.name.contains("Sığ") && (p.net_width - 140.0).abs() < 0.1));
        assert!(hp.iter().any(|p| p.name.contains("Derin") && p.quantity == 2));
        assert!(hhw.iter().any(|h| h.hardware_id == "hw_tandem_ray" && (h.quantity - 3.0).abs() < 0.01));
        // Top cutlery drawer side boxes must stay >= 55mm below hob top edge (820 - 55 = 765mm)
        let max_side_top = hb.iter()
            .filter(|b| b.role == Part3DRole::Drawer && b.w <= 18.0 && b.d >= 250.0)
            .map(|b| b.cy + b.h * 0.5)
            .fold(0.0_f32, f32::max);
        assert!(max_side_top <= hob.height - 55.0 + 0.1, "Top hob drawer box top {} exceeds 55mm clearance {}", max_side_top, hob.height - 55.0);
    }

    #[test]
    fn test_arbitrary_angle_and_diagonal_corner_manufacturing_and_cnc_nesting_bounds() {
        use crate::core::nesting::run_nesting;

        let mats = test_materials(true);
        let angles = [60.0_f32, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0];
        let mut all_parts: Vec<CutPart> = Vec::new();
        let mut idx = 0usize;

        for cat in [
            CabinetCategory::CornerLBase,
            CabinetCategory::CornerLWall,
            CabinetCategory::CornerWardrobe,
        ] {
            for &ang in &angles {
                for &diag in &[false, true] {
                    let mut cab = create_cabinet_from_preset(
                        &format!("crn_{:?}_{:.0}_{}", cat, ang, diag),
                        cat,
                        0.0,
                        0.0,
                        "mat_beyaz_sunta",
                        "mat_antrasit_mdf",
                        "mat_arkalik_8",
                        "band_antrasit_08",
                    );
                    cab.corner_angle_deg = ang;
                    cab.corner_diagonal_front = diag;
                    let (mut parts, hw, boxes, _) = generate_cabinet_parts(&cab, &mats, &[], idx, None);
                    idx += 1;

                    // Verify bottom panel & contour bounds strictly inside [0..cut_length] x [0..cut_width]
                    let bot = parts.iter().find(|p| p.name == "L-Köşe Alt Tabla").expect("bottom panel");
                    assert!(bot.contour.len() == 5 || bot.contour.len() == 6);
                    for pt in &bot.contour {
                        assert!(
                            pt.x >= -0.01 && pt.x <= bot.cut_length + 0.01
                                && pt.y >= -0.01 && pt.y <= bot.cut_width + 0.01,
                            "contour out of bounds for {:?} angle={} diag={}: {:?} not in [0..{}]x[0..{}]",
                            cat, ang, diag, pt, bot.cut_length, bot.cut_width
                        );
                    }

                    // Verify doors emitted with valid dimensions & rot_y_deg
                    let doors: Vec<&Part3DBox> = boxes.iter().filter(|b| b.role == Part3DRole::Door).collect();
                    assert!(!doors.is_empty(), "Expected corner doors for {:?} angle={} diag={}", cat, ang, diag);
                    if diag {
                        assert!(
                            doors.iter().all(|d| d.rot_y_deg.abs() > 1.0),
                            "Diagonal front door must have non-zero rot_y_deg at angle={}",
                            ang
                        );
                    } else if (ang - 90.0).abs() > 3.0 {
                        assert!(
                            hw.iter().any(|h| h.hardware_id == "hw_mentese_acili"),
                            "Non-90° corner must include angled corner hinge BOM at angle={}",
                            ang
                        );
                    }

                    // Verify shelves emitted for all corner categories with shelf_count > 0
                    if cab.shelf_count > 0 {
                        assert!(
                            boxes.iter().any(|b| b.role == Part3DRole::Shelf),
                            "Expected corner shelves for {:?} angle={}",
                            cat, ang
                        );
                    }

                    all_parts.append(&mut parts);
                }
            }
        }

        // Run full CNC nesting on ALL generated arbitrary-angle corner parts and verify 100% bounds
        let nesting = run_nesting(&all_parts, &mats, NestingMode::MaxRects, 4.0, 10.0);
        assert_eq!(nesting.unplaced_count, 0, "All arbitrary-angle corner parts must nest cleanly");
        for sheet in &nesting.sheets {
            for pp in &sheet.placements {
                for pt in &pp.contour {
                    let (wx, wy) = if pp.rotated {
                        (pp.x + pt.y, pp.y + pt.x)
                    } else {
                        (pp.x + pt.x, pp.y + pt.y)
                    };
                    assert!(
                        wx >= pp.x - 0.1 && wx <= pp.x + pp.width + 0.1
                            && wy >= pp.y - 0.1 && wy <= pp.y + pp.height + 0.1,
                        "Nested contour point out of placed part bounds on {} (rot={}): {:?} -> ({:.1},{:.1}) vs ({:.1}..{:.1}, {:.1}..{:.1})",
                        pp.part_name, pp.rotated, pt, wx, wy, pp.x, pp.x + pp.width, pp.y, pp.y + pp.height
                    );
                }
            }
        }
    }

    #[test]
    fn test_5face_horizontal_edge_drilling_and_grain_group_fronts() {
        let mut mats = test_materials(false);
        // Enable wood grain on front material
        mats[1].has_grain = true;

        // 1. Base cabinet with Minifix + Dowels -> bottom panel & top stretchers emit LeftEdge + RightEdge ops,
        //    and doors carry grain_group = Some("cab_g1_fronts")
        let base = create_cabinet_from_preset(
            "cab_g1",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (parts, _, _, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);

        let bot = parts.iter().find(|p| p.name == "Alt Tabla").expect("bottom panel");
        let left_edge_ops: Vec<&DrillingOperation> = bot.ops.iter().filter(|o| o.face == DrillingFace::LeftEdge).collect();
        let right_edge_ops: Vec<&DrillingOperation> = bot.ops.iter().filter(|o| o.face == DrillingFace::RightEdge).collect();
        assert!(left_edge_ops.len() >= 4, "bottom panel must have LeftEdge Minifix + Dowel ops");
        assert!(right_edge_ops.len() >= 4, "bottom panel must have RightEdge Minifix + Dowel ops");
        assert!(left_edge_ops.iter().all(|o| o.x.abs() < 0.01 && (o.diameter - 8.0).abs() < 0.01));
        assert!(right_edge_ops.iter().all(|o| (o.x - bot.cut_length).abs() < 0.05 && (o.diameter - 8.0).abs() < 0.01));
        assert!(left_edge_ops.iter().any(|o| o.op_type == DrillingType::Dowel));
        assert!(left_edge_ops.iter().any(|o| o.op_type == DrillingType::MinifixPin));

        let stretcher = parts.iter().find(|p| p.name == "Üst Kayıt (Ön + Arka)").expect("top stretcher");
        assert!(stretcher.ops.iter().any(|o| o.face == DrillingFace::LeftEdge));
        assert!(stretcher.ops.iter().any(|o| o.face == DrillingFace::RightEdge));

        let door = parts.iter().find(|p| p.name == "Kapak").expect("door");
        assert_eq!(door.grain_group.as_deref(), Some("cab_g1_fronts"));
        // Body panels must NOT have front grain_group
        assert!(bot.grain_group.is_none());

        // 2. Drawer cabinet with grained front -> drawer fronts also carry grain_group
        let drw = create_cabinet_from_preset(
            "cab_d1",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (dparts, _, _, _) = generate_cabinet_parts(&drw, &mats, &[], 1, None);
        let drw_front = dparts.iter().find(|p| p.name == "Çekmece Klapa").expect("drawer front");
        assert_eq!(drw_front.grain_group.as_deref(), Some("cab_d1_fronts"));

        // 3. Wall cabinet (solid top panel) -> Top panel also emits LeftEdge + RightEdge ops
        let wall = create_cabinet_from_preset(
            "cab_w1",
            CabinetCategory::Wall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (wparts, _, _, _) = generate_cabinet_parts(&wall, &mats, &[], 2, None);
        let top = wparts.iter().find(|p| p.name == "Üst Tabla").expect("wall top panel");
        assert!(top.ops.iter().any(|o| o.face == DrillingFace::LeftEdge));
        assert!(top.ops.iter().any(|o| o.face == DrillingFace::RightEdge));

        // 4. Non-grained front material -> grain_group must remain None
        mats[1].has_grain = false;
        let (nograin_parts, _, _, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
        let ng_door = nograin_parts.iter().find(|p| p.name == "Kapak").unwrap();
        assert!(ng_door.grain_group.is_none());
    }

    #[test]
    fn test_v34_brand_hardware_gola_deduction_and_led_cnc_channels() {
        let mats = test_materials(false);

        // 1. Hettich & Blum brand-specific CNC hinge drilling & BOM pricing
        let mut blum_cab = create_cabinet_from_preset(
            "cab_blum",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        blum_cab.hardware_brand = HardwareBrand::Blum;
        let (b_parts, b_hw, _, _) = generate_cabinet_parts(&blum_cab, &mats, &[], 0, None);
        let b_door = b_parts.iter().find(|p| p.name == "Kapak").expect("blum door");
        let b_cup = b_door.ops.iter().find(|o| o.op_type == DrillingType::HingeCup).expect("blum cup");
        let b_screws: Vec<&DrillingOperation> = b_door.ops.iter().filter(|o| o.op_type == DrillingType::HingeScrew).collect();
        assert!((b_cup.y - 21.5).abs() < 0.05);
        assert!(((b_screws[1].x - b_screws[0].x).abs() - 45.0).abs() < 0.1);
        assert!(b_hw.iter().any(|h| h.name.contains("Blum") && (h.unit_price - 165.0).abs() < 0.1));

        let mut het_cab = blum_cab.clone();
        het_cab.id = "cab_het".into();
        het_cab.hardware_brand = HardwareBrand::Hettich;
        let (h_parts, h_hw, _, _) = generate_cabinet_parts(&het_cab, &mats, &[], 1, None);
        let h_door = h_parts.iter().find(|p| p.name == "Kapak").expect("hettich door");
        let h_cup = h_door.ops.iter().find(|o| o.op_type == DrillingType::HingeCup).expect("hettich cup");
        let h_screws: Vec<&DrillingOperation> = h_door.ops.iter().filter(|o| o.op_type == DrillingType::HingeScrew).collect();
        assert!((h_cup.y - 22.0).abs() < 0.05);
        assert!(((h_screws[1].x - h_screws[0].x).abs() - 52.0).abs() < 0.1);
        assert!(h_hw.iter().any(|h| h.name.contains("Hettich") && (h.unit_price - 150.0).abs() < 0.1));

        // 2. Real Gola 28mm door & top-drawer deduction + 3D gola_alu box + side note + BOM
        let normal_base = create_cabinet_from_preset(
            "cab_norm",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let (norm_parts, _, _, _) = generate_cabinet_parts(&normal_base, &mats, &[], 0, None);
        let norm_dh = norm_parts.iter().find(|p| p.name == "Kapak").unwrap().net_length;

        let mut gola_base = normal_base.clone();
        gola_base.handle_style = HandleStyle::Gola;
        let (g_parts, g_hw, g_boxes, _) = generate_cabinet_parts(&gola_base, &mats, &[], 0, None);
        let gola_dh = g_parts.iter().find(|p| p.name == "Kapak").unwrap().net_length;
        assert!(
            ((norm_dh - gola_dh) - 28.0).abs() < 0.2,
            "Gola door height must be 28mm shorter: norm={} vs gola={}",
            norm_dh,
            gola_dh
        );
        assert!(
            g_boxes.iter().any(|b| b.material_id == "gola_alu" && b.role == Part3DRole::Rod && (b.h - 26.0).abs() < 0.1),
            "Gola must emit 3D gola_alu aluminum extrusion box"
        );
        let left_side = g_parts.iter().find(|p| p.name == "Sol Yan Dikme").unwrap();
        assert!(left_side.notes.contains("Gola L-Profil Kertmesi 56x26mm"));
        assert!(g_hw.iter().any(|h| h.name.contains("Gola L-Profil")));
        assert!(g_hw.iter().any(|h| h.name.contains("Gola Köşe/Uç Tapası")));

        // Gola on Drawer cabinet deducts 28mm from top drawer front
        let mut gola_drw = create_cabinet_from_preset(
            "cab_gdrw",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        gola_drw.door_profile = DoorProfile::Gola;
        let (gd_parts, gd_hw, gd_boxes, _) = generate_cabinet_parts(&gola_drw, &mats, &[], 0, None);
        let low_drw = gd_parts.iter().find(|p| p.name == "Çekmece Klapa").unwrap();
        let top_drw = gd_parts.iter().find(|p| p.name == "Üst Çekmece Klapa (Gola)").unwrap();
        assert!(((low_drw.net_width - top_drw.net_width) - 28.0).abs() < 0.2);
        assert!(gd_boxes.iter().any(|b| b.material_id == "gola_alu"));
        assert!(gd_hw.iter().any(|h| h.name.contains("Gola L-Profil")));

        // 3. Real CNC LED Channel on Wall cabinet (bottom groove) & Wardrobe (side grooves) + CNC bounds invariant
        let mut wall_led = create_cabinet_from_preset(
            "cab_wled",
            CabinetCategory::Wall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        wall_led.led_channel_enabled = true;
        let (wl_parts, wl_hw, wl_boxes, _) = generate_cabinet_parts(&wall_led, &mats, &[], 0, None);
        let wl_bot = wl_parts.iter().find(|p| p.name == "Alt Tabla").unwrap();
        let wl_grv = wl_bot
            .ops
            .iter()
            .find(|o| o.op_type == DrillingType::Groove && o.label.contains("LED"))
            .expect("wall bottom must have 16x8 LED CNC groove");
        assert!((wl_grv.width - 16.0).abs() < 0.01 && (wl_grv.depth - 8.0).abs() < 0.01);
        assert!(wl_grv.x >= 0.0 && wl_grv.x <= wl_bot.cut_length && wl_grv.x2 >= 0.0 && wl_grv.x2 <= wl_bot.cut_length);
        assert!(wl_grv.y >= 0.0 && wl_grv.y <= wl_bot.cut_width && wl_grv.y2 >= 0.0 && wl_grv.y2 <= wl_bot.cut_width);
        assert!(wl_boxes.iter().any(|b| b.material_id == "led_warm" && b.role == Part3DRole::LightRail));
        assert!(wl_hw.iter().any(|h| h.name.contains("LED Alüminyum Kanal")));
        assert!(wl_hw.iter().any(|h| h.name.contains("LED Şerit")));
        assert!(wl_hw.iter().any(|h| h.name.contains("LED Trafo")));

        let mut wrd_led = create_cabinet_from_preset(
            "cab_wrdled",
            CabinetCategory::HingedWardrobe,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        wrd_led.led_channel_enabled = true;
        let (wrd_parts, wrd_hw, wrd_boxes, _) = generate_cabinet_parts(&wrd_led, &mats, &[], 0, None);
        for side_name in ["Sol Yan Dikme", "Sağ Yan Dikme"] {
            let side = wrd_parts.iter().find(|p| p.name == side_name).unwrap();
            let grv = side
                .ops
                .iter()
                .find(|o| o.op_type == DrillingType::Groove && o.label.contains("LED"))
                .expect("wardrobe side must have 16x8 LED CNC groove");
            assert!((grv.width - 16.0).abs() < 0.01 && (grv.depth - 8.0).abs() < 0.01);
            assert!(grv.x >= 0.0 && grv.x <= side.cut_length && grv.x2 >= 0.0 && grv.x2 <= side.cut_length);
            assert!(grv.y >= 0.0 && grv.y <= side.cut_width && grv.y2 >= 0.0 && grv.y2 <= side.cut_width);
        }
        assert_eq!(
            wrd_boxes.iter().filter(|b| b.material_id == "led_warm" && b.role == Part3DRole::LightRail).count(),
            2
        );
        assert!(wrd_hw.iter().any(|h| h.name.contains("LED Trafo")));
    }

    #[test]
    fn test_curved_kerf_bending_and_waterfall_island() {
        let mats = test_materials(true);

        // 1. Curved Kerf-Bending panel (R=160mm -> parallel 16mm-spaced 15mm-deep grooves + 8 faceted 3D boxes)
        let mut cab = create_cabinet_from_preset(
            "cab_curved",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab.curved_radius_mm = 160.0;
        let (parts, _, boxes, _) = generate_cabinet_parts(&cab, &mats, &[], 0, None);
        let curved_part = parts
            .iter()
            .find(|p| p.name.contains("Kerf"))
            .expect("curved kerf-bending CutPart must be emitted");
        let grooves: Vec<&DrillingOperation> = curved_part
            .ops
            .iter()
            .filter(|o| o.op_type == DrillingType::Groove)
            .collect();
        assert!(grooves.len() >= 10, "R160mm must emit >= 10 parallel 16mm grooves, got {}", grooves.len());
        for (idx, g) in grooves.iter().enumerate() {
            assert!((g.depth - 15.0).abs() < 0.01);
            assert!(g.x >= 0.0 && g.x <= curved_part.cut_length);
            assert!(g.x2 >= 0.0 && g.x2 <= curved_part.cut_length);
            assert!(g.y >= 0.0 && g.y <= curved_part.cut_width);
            assert!(g.y2 >= 0.0 && g.y2 <= curved_part.cut_width);
            if idx > 0 {
                assert!(((g.x - grooves[idx - 1].x) - 16.0).abs() < 0.01);
            }
        }
        let faceted_3d = boxes.iter().filter(|b| b.role == Part3DRole::EndPanel && b.rot_y_deg > 0.1).count();
        assert_eq!(faceted_3d, 8, "curved panel must emit 8 faceted 3D arc boxes");

        // 2. 45° Waterfall Island
        let mut isl = create_cabinet_from_preset(
            "cab_wf_island",
            CabinetCategory::Island,
            1200.0,
            1200.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        isl.waterfall_sides = true;
        let (iparts, ihw, iboxes, _) = generate_cabinet_parts(&isl, &mats, &[], 1, None);
        let wf_parts: Vec<&CutPart> = iparts
            .iter()
            .filter(|p| p.name.contains("Şelale") || p.name.contains("Waterfall"))
            .collect();
        assert_eq!(wf_parts.len(), 2, "waterfall island must emit left & right side panels");
        assert!(wf_parts.iter().all(|p| p.notes.contains("45°")));
        assert!(wf_parts.iter().all(|p| p.net_width >= isl.height));
        assert!(ihw.iter().any(|h| h.hardware_id == "hw_selale_gonye_civata" && (h.quantity - 8.0).abs() < 0.01));
        assert!(iboxes.iter().filter(|b| b.role == Part3DRole::EndPanel && b.h >= isl.height + 30.0).count() == 2);
    }

    #[test]
    fn test_workshop_gola_wood_rebated_back_dividers_bridge_fridge_and_asymmetric_island() {
        let mats = test_materials(true);

        // 1. Dual Gola Mode: Wood/MDF Gola emits wood channel strip & NO aluminum profile; Wall cab drops by gola_overhang_mm
        let mut base = create_cabinet_from_preset("g_base", CabinetCategory::Base, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        base.handle_style = HandleStyle::Gola;
        base.gola_mode = GolaSystemMode::WoodOverhang;
        let (bp, bhw, _, _) = generate_cabinet_parts(&base, &mats, &[], 0, None);
        assert!(bp.iter().any(|p| p.name.contains("Ahşap Gola") || p.name.contains("Wood/MDF Gola")));
        assert!(!bhw.iter().any(|h| h.hardware_id == "hw_gola_l_profil"), "Wood Gola must NOT emit aluminum L-profile");

        let mut wall = create_cabinet_from_preset("g_wall", CabinetCategory::Wall, 0.0, 0.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08");
        wall.height = 720.0;
        wall.handle_style = HandleStyle::Gola;
        wall.gola_mode = GolaSystemMode::WoodOverhang;
        wall.gola_overhang_mm = 20.0;
        let (wp, _, _, _) = generate_cabinet_parts(&wall, &mats, &[], 1, None);
        let wdoor = wp.iter().find(|p| p.name.contains("Kapak") || p.name.contains("Door")).unwrap();
        assert!((wdoor.net_length - 736.0).abs() < 0.1, "720 - 4 gap + 20 overhang = 736mm, got {}", wdoor.net_length);

        // 2. BackType::RebatedShort (D-15mm bottom/top, D-25mm shelves)
        let mut tall = create_cabinet_from_preset("m1", CabinetCategory::Tall, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        tall.width = 900.0;
        tall.height = 2540.0;
        tall.depth = 380.0;
        tall.plinth_height = 100.0;
        tall.shelf_count = 5;
        tall.back_type = BackType::RebatedShort;
        let (tp, _, _, _) = generate_cabinet_parts(&tall, &mats, &[], 2, None);
        let tbot = tp.iter().find(|p| p.name.contains("Alt Tabla") || p.name.contains("Bottom")).unwrap();
        assert!((tbot.net_length - 864.0).abs() < 0.1 && (tbot.net_width - 365.0).abs() < 0.1);
        let traf = tp.iter().find(|p| p.name.contains("Raf") || p.name.contains("Shelf")).unwrap();
        assert!((traf.net_length - 864.0).abs() < 0.1 && (traf.net_width - 355.0).abs() < 0.1);

        // 3. Doubled 36mm Divider + Closed Pillar with 5mm floor clearance
        let mut div = create_cabinet_from_preset("d36", CabinetCategory::FillerStrip, 0.0, 0.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08");
        div.width = 36.0;
        div.height = 2540.0;
        div.depth = 585.0;
        div.plinth_height = 0.0;
        div.divider_mode = DividerMode::Doubled36Panel;
        div.divider_inner_strip_mm = 250.0;
        div.floor_clearance_mm = 5.0;
        let (dp, _, _, _) = generate_cabinet_parts(&div, &mats, &[], 3, None);
        assert_eq!(dp.len(), 2);
        assert!((dp[0].net_length - 2535.0).abs() < 0.1 && (dp[0].net_width - 585.0).abs() < 0.1);
        assert!((dp[1].net_length - 2535.0).abs() < 0.1 && (dp[1].net_width - 250.0).abs() < 0.1);

        let mut pil = create_cabinet_from_preset("p110", CabinetCategory::FillerStrip, 0.0, 0.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08");
        pil.width = 110.0;
        pil.height = 2540.0;
        pil.depth = 630.0;
        pil.plinth_height = 0.0;
        pil.divider_mode = DividerMode::ClosedPillar;
        pil.floor_clearance_mm = 5.0;
        let (pp, _, _, _) = generate_cabinet_parts(&pil, &mats, &[], 4, None);
        assert!(!pp.iter().any(|p| p.name.contains("Kapak") || p.name.contains("Door")));
        assert!(pp.iter().any(|p| (p.net_length - 2535.0).abs() < 0.1 && (p.net_width - 630.0).abs() < 0.1 && p.quantity == 2));

        // 4. Bridge-only Fridge (no full-height side panels)
        let mut fr = create_cabinet_from_preset("m5", CabinetCategory::Fridge, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        fr.width = 980.0;
        fr.height = 2540.0;
        fr.depth = 450.0;
        fr.fridge_niche_height_mm = 1950.0;
        fr.fridge_vent_gap_mm = 0.0;
        fr.fridge_full_side_panels = false;
        fr.back_type = BackType::RebatedShort;
        let (fp, _, _, _) = generate_cabinet_parts(&fr, &mats, &[], 5, None);
        let fside = fp.iter().find(|p| p.name.contains("Yan Dikme") || p.name.contains("Box Side")).unwrap();
        assert!((fside.net_length - 572.0).abs() < 0.1 && (fside.net_width - 450.0).abs() < 0.1 && fside.quantity == 2);
        let fbot = fp.iter().find(|p| p.name.contains("Alt Tablası") || p.name.contains("Bottom")).unwrap();
        assert!((fbot.net_length - 980.0).abs() < 0.1 && (fbot.net_width - 450.0).abs() < 0.1);
        let ftop = fp.iter().find(|p| p.name.contains("Tavan Tablası") || p.name.contains("Ceiling")).unwrap();
        assert!((ftop.net_length - 944.0).abs() < 0.1 && (ftop.net_width - 435.0).abs() < 0.1);

        // 5. Asymmetric Island (2200 = 1112 open seating wing + 1088 cabinet with real ~1014mm drawers!)
        let mut isl = create_cabinet_from_preset("ada", CabinetCategory::Island, 0.0, 0.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08");
        isl.width = 2200.0;
        isl.height = 732.0;
        isl.depth = 700.0;
        isl.drawer_count = 2;
        isl.door_count = 0;
        isl.waterfall_sides = true;
        isl.island_open_wing_mm = 1112.0;
        isl.island_open_wing_left = true;
        isl.handle_style = HandleStyle::Gola;
        isl.gola_mode = GolaSystemMode::WoodOverhang;
        let (ip, ihw, _, _) = generate_cabinet_parts(&isl, &mats, &[], 6, None);
        let drw_front = ip.iter().find(|p| p.name.contains("Klapa") || p.name.contains("Drawer Front")).unwrap();
        assert!(drw_front.net_length < 1100.0, "Asymmetric island drawer front must fit cabinet section, got {}", drw_front.net_length);
        assert!(ip.iter().any(|p| p.name.contains("Travers") || p.name.contains("Apron")));
        assert!(!ihw.iter().any(|h| h.hardware_id == "hw_gola_l_profil"));
    }

    #[test]
    fn test_v51_sliding_wardrobe_tracks_overlap_and_mirror_panel() {
        let mats = test_materials(true);
        let mut w = create_cabinet_from_preset(
            "sl_ward",
            CabinetCategory::Wardrobe,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        w.width = 2400.0;
        w.door_count = 3;
        w.door_style = DoorStyle::Sliding;
        w.door_swing = DoorSwing::Sliding;
        w.sliding_mirror_panel = true;

        let (parts, hw, boxes, _) = generate_cabinet_parts(&w, &mats, &[], 0, None);
        // Exact overlap math: dw = (2400 + 2*26) / 3 = 817.333...
        let expected_dw = (2400.0 + 2.0 * 26.0) / 3.0;
        let door_part = parts
            .iter()
            .find(|p| p.name.contains("Sürgü Kapak") && p.thickness > 10.0)
            .expect("sliding door CutPart");
        assert!(
            (door_part.net_width - expected_dw).abs() < 0.2,
            "expected dw={}, got {}",
            expected_dw,
            door_part.net_width
        );
        assert_eq!(door_part.quantity, 3);

        // Top & bottom brushed-aluminum sliding tracks (Part3DRole::Rod, gola_alu, h=28, d=54)
        let tracks: Vec<&Part3DBox> = boxes
            .iter()
            .filter(|b| {
                b.role == Part3DRole::Rod
                    && b.material_id == "gola_alu"
                    && (b.h - 28.0).abs() < 0.1
                    && (b.d - 54.0).abs() < 0.1
            })
            .collect();
        assert_eq!(tracks.len(), 2, "must emit top and bottom aluminum sliding tracks");

        // Staggered front/rear door tracks
        let door_boxes: Vec<&Part3DBox> = boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Door && b.door_swing == DoorSwing::Sliding)
            .collect();
        assert_eq!(door_boxes.len(), 3);
        assert!((door_boxes[1].cz - door_boxes[0].cz).abs() > 15.0, "sliding doors must stagger front/rear");

        // Mirror glass strips (3 doors -> 3 Glass boxes) + BOM
        let mirror_boxes = boxes.iter().filter(|b| b.role == Part3DRole::Glass).count();
        assert_eq!(mirror_boxes, 3);
        assert!(hw.iter().any(|h| h.hardware_id == "hw_surgu_ray_set"));
        assert!(hw.iter().any(|h| h.hardware_id == "hw_surgu_fren" && (h.quantity - 3.0).abs() < 0.01));
        assert!(hw.iter().any(|h| h.hardware_id == "hw_surgu_ayna_cam"));
    }

    #[test]
    fn test_v51_parametric_drawer_box_systems_and_sink_u_cutout() {
        assert_eq!(DrawerBoxSystem::ALL.len(), 4);
        for sys in DrawerBoxSystem::ALL {
            assert!(!sys.label().is_empty());
        }
        let mats = test_materials(false);

        // 1. TandemboxMetal: omit wooden sides, inner_w - 75.0 back panel, 16mm bottom, metal side BOM
        let mut tb = create_cabinet_from_preset(
            "dr_tb",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        tb.width = 600.0; // inner_w = 564.0
        tb.drawer_box_system = DrawerBoxSystem::TandemboxMetal;
        let (tb_parts, tb_hw, _, _) = generate_cabinet_parts(&tb, &mats, &[], 0, None);
        assert!(!tb_parts.iter().any(|p| p.name.contains("Çekmece Yanı") || p.name.contains("Drawer Side")));
        let tb_back = tb_parts
            .iter()
            .find(|p| p.name.contains("Metal Sistem") || p.name.contains("Metal System"))
            .expect("Tandembox back panel");
        assert!((tb_back.net_length - (564.0 - 75.0)).abs() < 0.2);
        assert!(tb_parts.iter().any(|p| p.name.contains("16mm") && (p.thickness - 16.0).abs() < 0.1));
        assert!(tb_hw.iter().any(|h| h.hardware_id == "hw_metal_cekmece_yan"));

        // 2. LegraboxSlim: inner_w - 41.0 back panel
        let mut lg = tb.clone();
        lg.id = "dr_lg".into();
        lg.drawer_box_system = DrawerBoxSystem::LegraboxSlim;
        let (lg_parts, lg_hw, _, _) = generate_cabinet_parts(&lg, &mats, &[], 1, None);
        let lg_back = lg_parts
            .iter()
            .find(|p| p.name.contains("Metal Sistem") || p.name.contains("Metal System"))
            .expect("Legrabox back panel");
        assert!((lg_back.net_length - (564.0 - 41.0)).abs() < 0.2);
        assert!(lg_hw.iter().any(|h| h.hardware_id == "hw_metal_cekmece_yan"));

        // 3. SinkUCutout: 8-point valid CNC contour strictly inside [0..cut_length] x [0..cut_width] + 2 inner divider strips
        let mut u = create_cabinet_from_preset(
            "dr_u",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        u.width = 800.0;
        u.drawer_count = 2;
        u.drawer_box_system = DrawerBoxSystem::SinkUCutout;
        let (u_parts, _, _, _) = generate_cabinet_parts(&u, &mats, &[], 2, None);
        let u_bot = u_parts
            .iter()
            .find(|p| p.name.contains("Sifon U-Kesimli") || p.name.contains("Sink U-Cutout"))
            .expect("U-cutout drawer bottom");
        assert_eq!(u_bot.contour.len(), 8, "U-cutout must have exactly 8 CNC contour vertices");
        for pt in &u_bot.contour {
            assert!(pt.x >= 0.0 && pt.x <= u_bot.cut_length + 0.01);
            assert!(pt.y >= 0.0 && pt.y <= u_bot.cut_width + 0.01);
        }
        let div_strip = u_parts
            .iter()
            .find(|p| p.name.contains("U-Kutu") || p.name.contains("U-Box"))
            .expect("U-box inner divider strips");
        assert_eq!(div_strip.quantity, 4, "2 inner U-box divider strips per drawer (2 drawers = 4)");
    }

    #[test]
    fn test_v51_island_back_to_back_and_overhang_steel_bracing() {
        let mats = test_materials(false);
        let mut isl = create_cabinet_from_preset(
            "isl_b2b",
            CabinetCategory::Island,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        isl.width = 1800.0;
        isl.bar_overhang_mm = 300.0;
        isl.island_back_to_back = true;
        isl.bar_overhang_bracing = true;

        let (parts, hw, boxes, _) = generate_cabinet_parts(&isl, &mats, &[], 0, None);
        // Must emit rear center divider + rear doors facing -Z (rot_y_deg = 180.0), and omit single closed rear cladding
        assert!(!parts.iter().any(|p| p.name.contains("Arka Dekoratif Kaplama") || p.name.contains("Decorative Back Cladding")));
        assert!(parts.iter().any(|p| p.name.contains("Orta Bölme") || p.name.contains("Center Divider")));
        let rear_doors: Vec<&Part3DBox> = boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Door && (b.rot_y_deg - 180.0).abs() < 0.1)
            .collect();
        assert_eq!(rear_doors.len(), 3, "back-to-back island must emit 3 rear doors facing -Z");

        // Bar overhang steel bracing (1800 / 600 = 3 brackets)
        let brace_hw = hw
            .iter()
            .find(|h| h.hardware_id == "hw_bar_destek_konsol")
            .expect("overhang steel support bracket hardware");
        assert!((brace_hw.quantity - 3.0).abs() < 0.01);
        let brace_rods = boxes
            .iter()
            .filter(|b| b.role == Part3DRole::Rod && b.material_id == "leg_black")
            .count();
        assert!(brace_rods >= 3, "must emit concealed steel overhang support rods");
    }
}
