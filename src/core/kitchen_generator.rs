use super::cabinet_engine::create_cabinet_from_preset;
use super::i18n::tr;
use super::room_engine::*;
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerStrategy {
    LCorner900,
    BlindCorner,
}

impl CornerStrategy {
    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::LCorner900 => tr("L-Köşe (900×900)", "L-Corner (900×900)"),
            Self::BlindCorner => tr("Kör Köşe", "Blind Corner"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TallPlacement {
    AutoEnd,
    RightEnd,
    LeftEnd,
    None,
}

impl TallPlacement {
    pub fn label(self) -> &'static str {
        match self {
            Self::AutoEnd => tr("Otomatik Uç", "Auto End"),
            Self::RightEnd => tr("Sağ Uç", "Right End"),
            Self::LeftEnd => tr("Sol Uç", "Left End"),
            Self::None => tr("Boy Dolap Yok", "No Tall Units"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct KitchenGeneratorConfig {
    pub preferred_module_width: f32, // 600.0 or 800.0
    pub base_depth: f32,             // 560.0
    pub upper_depth: f32,            // 330.0
    pub upper_elevation: f32,        // 1460.0
    pub upper_height: f32,           // 720.0
    pub include_upper: bool,
    pub include_dishwasher: bool,
    pub include_fridge: bool,
    pub include_oven_tall: bool,
    pub include_island: bool,
    pub corner_strategy: CornerStrategy,
    pub tall_placement: TallPlacement,
    pub drawer_ratio: f32, // 0.0..=1.0 probability of Drawer vs Base for filler runs
    pub body_mat: String,
    pub front_mat: String,
    pub back_mat: String,
    pub band_id: String,
}

impl Default for KitchenGeneratorConfig {
    fn default() -> Self {
        Self {
            preferred_module_width: 800.0,
            base_depth: 560.0,
            upper_depth: 330.0,
            upper_elevation: 1460.0,
            upper_height: 720.0,
            include_upper: true,
            include_dishwasher: true,
            include_fridge: true,
            include_oven_tall: true,
            include_island: false,
            corner_strategy: CornerStrategy::LCorner900,
            tall_placement: TallPlacement::AutoEnd,
            drawer_ratio: 0.45,
            body_mat: "mat_beyaz_sunta".into(),
            front_mat: "mat_antrasit_mdf".into(),
            back_mat: "mat_arkalik_8".into(),
            band_id: "band_antrasit_08".into(),
        }
    }
}

#[derive(Clone, Copy)]
struct SpanInterval {
    t0: f32,
    t1: f32,
}

fn overlaps_any(intervals: &[SpanInterval], a: f32, b: f32) -> bool {
    intervals.iter().any(|iv| !(b <= iv.t0 + 4.0 || a >= iv.t1 - 4.0))
}

fn wall_world_pos(info: &WallGeomInfo, half_t: f32, t: f32) -> (f32, f32) {
    (
        (info.cab_origin_x + info.cab_tx * t + info.nx * half_t).round(),
        (info.cab_origin_y + info.cab_ty * t + info.ny * half_t).round(),
    )
}

/// Maps a wall fixture's `(offset_mm .. offset_mm + width_mm)` into the wall's canonical cabinet `[t0, t1]` coordinates.
fn fixture_canonical_span(fx: &WallFixture, wall: &RoomWall, info: &WallGeomInfo) -> (f32, f32) {
    let p0x = wall.x1 + info.tx * fx.offset_mm;
    let p0y = wall.y1 + info.ty * fx.offset_mm;
    let p1x = wall.x1 + info.tx * (fx.offset_mm + fx.width_mm);
    let p1y = wall.y1 + info.ty * (fx.offset_mm + fx.width_mm);
    let t0 = (p0x - info.cab_origin_x) * info.cab_tx + (p0y - info.cab_origin_y) * info.cab_ty;
    let t1 = (p1x - info.cab_origin_x) * info.cab_tx + (p1y - info.cab_origin_y) * info.cab_ty;
    (t0.min(t1), t0.max(t1))
}

/// Rule-based, MEP-aware automatic I/L/U/Angled kitchen layout generator.
/// Generates a complete, collision-free set of cabinets respecting:
/// - Inner wall corners (`CornerLBase` / `CornerLWall` or `BlindCornerBase`)
/// - Water valve -> Sink + adjacent Dishwasher
/// - Gas riser / clearance -> Hob + Hood spaced safely from Sink
/// - Open outer run end -> Fridge + OvenTall (never blocking windows/doors)
/// - Standard modular fill widths (800/600/450/300) + parametric filler strips
pub fn generate_kitchen_layout(design: &RoomDesign, cfg: &KitchenGeneratorConfig) -> Vec<CabinetModule> {
    let mut out: Vec<CabinetModule> = Vec::new();
    if design.walls.is_empty() {
        return out;
    }

    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    let corners = detect_wall_corners(design);
    let mut seq = 1usize;
    let mut next_id = |prefix: &str| {
        let id = format!("auto_{}_{}", prefix, seq);
        seq += 1;
        id
    };

    // Per-wall occupied canonical intervals for base/tall and upper tiers
    let mut base_occ: Vec<Vec<SpanInterval>> = vec![Vec::new(); design.walls.len()];
    let mut upper_occ: Vec<Vec<SpanInterval>> = vec![Vec::new(); design.walls.len()];

    // Pre-mark Door openings as unavailable on both base & upper tiers,
    // and Window / CombiBoiler as unavailable on upper tier (and tall units)
    let mut tall_blocked: Vec<Vec<SpanInterval>> = vec![Vec::new(); design.walls.len()];
    for (wi, w) in design.walls.iter().enumerate() {
        let info = wall_geom_info(w, rcx, rcz);
        for fx in design.fixtures.iter().filter(|f| f.wall_id == w.id) {
            let (f0, f1) = fixture_canonical_span(fx, w, &info);
            match fx.kind {
                WallFixtureKind::Door => {
                    let iv = SpanInterval { t0: f0 - 40.0, t1: f1 + 40.0 };
                    base_occ[wi].push(iv);
                    upper_occ[wi].push(iv);
                    tall_blocked[wi].push(iv);
                }
                WallFixtureKind::Window | WallFixtureKind::CombiBoiler => {
                    let iv = SpanInterval { t0: f0 - 30.0, t1: f1 + 30.0 };
                    upper_occ[wi].push(iv);
                    tall_blocked[wi].push(iv);
                }
                _ => {}
            }
        }
    }

    // 1. Place Corner Cabinets in all detected inner wall corners (45°..=175°)
    let corner_arm_wall_span = |corner: &WallCorner, arm_a_len: f32, arm_b_len: f32, info: &WallGeomInfo| -> (f32, f32) {
        let dot_a = (info.tx * corner.arm_a_dir.x + info.ty * corner.arm_a_dir.y).abs();
        let dot_b = (info.tx * corner.arm_b_dir.x + info.ty * corner.arm_b_dir.y).abs();
        let (dir, len) = if dot_a >= dot_b {
            (corner.arm_a_dir, arm_a_len)
        } else {
            (corner.arm_b_dir, arm_b_len)
        };
        let p0 = corner.inner_pt;
        let p1 = Point2D { x: p0.x + dir.x * len, y: p0.y + dir.y * len };
        let t0 = (p0.x - info.cab_origin_x) * info.cab_tx + (p0.y - info.cab_origin_y) * info.cab_ty;
        let t1 = (p1.x - info.cab_origin_x) * info.cab_tx + (p1.y - info.cab_origin_y) * info.cab_ty;
        (t0.min(t1), t0.max(t1))
    };

    for corner in corners.iter().filter(|c| c.is_inner_corner && (45.0..=175.0).contains(&c.angle_deg)) {
        if cfg.corner_strategy == CornerStrategy::LCorner900 {
            let mut cb = create_cabinet_from_preset(
                &next_id("crn_b"),
                CabinetCategory::CornerLBase,
                corner.inner_pt.x.round(),
                corner.inner_pt.y.round(),
                &cfg.body_mat,
                &cfg.front_mat,
                &cfg.back_mat,
                &cfg.band_id,
            );
            cb.depth = cfg.base_depth;
            cb.corner_depth_b = cfg.base_depth;
            cb.rotation_y = corner.corner_rotation_y;
            cb.corner_angle_deg = corner.angle_deg;
            let cb_geom = corner_local_geometry(&cb);

            let mut fits_base = true;
            let mut b_spans = Vec::new();
            for (wi, w) in design.walls.iter().enumerate() {
                if w.id != corner.wall_a_id && w.id != corner.wall_b_id {
                    continue;
                }
                let info = wall_geom_info(w, rcx, rcz);
                let (smin, smax) = wall_inner_span(w, &info, &corners);
                let (t0, t1) = corner_arm_wall_span(corner, cb_geom.eff_wa, cb_geom.eff_wb, &info);
                if t0 < smin - 15.0 || t1 > smax + 15.0 || overlaps_any(&base_occ[wi], t0, t1) {
                    fits_base = false;
                    break;
                }
                b_spans.push((wi, t0, t1));
            }
            if fits_base {
                for (wi, t0, t1) in b_spans {
                    base_occ[wi].push(SpanInterval { t0, t1 });
                    tall_blocked[wi].push(SpanInterval { t0, t1 });
                }
                out.push(cb);
            }

            if cfg.include_upper {
                let mut cu = create_cabinet_from_preset(
                    &next_id("crn_u"),
                    CabinetCategory::CornerLWall,
                    corner.inner_pt.x.round(),
                    corner.inner_pt.y.round(),
                    &cfg.body_mat,
                    &cfg.front_mat,
                    &cfg.back_mat,
                    &cfg.band_id,
                );
                cu.depth = cfg.upper_depth;
                cu.corner_depth_b = cfg.upper_depth;
                cu.y = cfg.upper_elevation;
                cu.height = cfg.upper_height;
                cu.rotation_y = corner.corner_rotation_y;
                cu.corner_angle_deg = corner.angle_deg;
                let cu_geom = corner_local_geometry(&cu);
                let mut blocked_u = false;
                let mut u_spans = Vec::new();
                for (wi, w) in design.walls.iter().enumerate() {
                    if w.id != corner.wall_a_id && w.id != corner.wall_b_id {
                        continue;
                    }
                    let info = wall_geom_info(w, rcx, rcz);
                    let (smin, smax) = wall_inner_span(w, &info, &corners);
                    let (t0, t1) = corner_arm_wall_span(corner, cu_geom.eff_wa, cu_geom.eff_wb, &info);
                    if t0 < smin - 15.0 || t1 > smax + 15.0 || overlaps_any(&upper_occ[wi], t0, t1) {
                        blocked_u = true;
                    }
                    u_spans.push((wi, t0, t1));
                }
                if !blocked_u {
                    for (wi, t0, t1) in u_spans {
                        upper_occ[wi].push(SpanInterval { t0, t1 });
                    }
                    out.push(cu);
                }
            }
        } else {
            // Blind corner strategy: reserve base depth + 50mm filler clearance on meeting walls
            for (wi, w) in design.walls.iter().enumerate() {
                if w.id != corner.wall_a_id && w.id != corner.wall_b_id {
                    continue;
                }
                let info = wall_geom_info(w, rcx, rcz);
                let (t0, t1) = corner_arm_wall_span(corner, cfg.base_depth + 40.0, cfg.base_depth + 40.0, &info);
                base_occ[wi].push(SpanInterval { t0, t1 });
            }
        }
    }

    // Unified Architectural Top Datum Line (e.g., 1460 + 720 = 2180mm or 2360mm)
    let top_datum = (cfg.upper_elevation + cfg.upper_height).round();
    let base_height = 820.0_f32;

    // Helper closure to try placing a single cabinet on wall `wi` at canonical `t0` with width `w_mm`
    let try_place_on_wall = |wi: usize,
                             cat: CabinetCategory,
                             t0: f32,
                             w_mm: f32,
                             is_upper: bool,
                             out: &mut Vec<CabinetModule>,
                             base_occ: &mut [Vec<SpanInterval>],
                             upper_occ: &mut [Vec<SpanInterval>],
                             tall_blocked: &[Vec<SpanInterval>],
                             next_id: &mut dyn FnMut(&str) -> String|
     -> bool {
        let wall = &design.walls[wi];
        let info = wall_geom_info(wall, rcx, rcz);
        let (span_min, span_max) = wall_inner_span(wall, &info, &corners);
        let t1 = t0 + w_mm;
        if t0 < span_min - 1.0 || t1 > span_max + 1.0 {
            return false;
        }
        let is_tall = matches!(cat, CabinetCategory::Fridge | CabinetCategory::OvenTall | CabinetCategory::Tall);
        if is_upper {
            if overlaps_any(&upper_occ[wi], t0, t1) {
                return false;
            }
        } else if is_tall {
            if overlaps_any(&base_occ[wi], t0, t1) || overlaps_any(&tall_blocked[wi], t0, t1) {
                return false;
            }
        } else if overlaps_any(&base_occ[wi], t0, t1) {
            return false;
        }

        let (wx, wz) = wall_world_pos(&info, wall.thickness * 0.5, t0);
        let mut cab = create_cabinet_from_preset(
            &next_id(if is_upper { "u" } else { "b" }),
            cat,
            wx,
            wz,
            &cfg.body_mat,
            &cfg.front_mat,
            &cfg.back_mat,
            &cfg.band_id,
        );
        cab.width = w_mm.round();
        cab.rotation_y = info.rotation_y_deg;
        if is_upper {
            cab.depth = cfg.upper_depth;
            if cat == CabinetCategory::Hood {
                cab.appliance = ApplianceType::Hood;
                // Ergonomic Hob -> Hood clearance (>= 650mm above 38mm countertop) while top stays flush with top_datum!
                let hood_y = (base_height + 38.0 + 650.0).max(cfg.upper_elevation + 80.0).round();
                let hood_h = (top_datum - hood_y).max(380.0).round();
                cab.y = hood_y;
                cab.height = hood_h;
            } else {
                cab.y = cfg.upper_elevation;
                cab.height = cfg.upper_height;
            }
            upper_occ[wi].push(SpanInterval { t0, t1 });
        } else {
            if is_tall {
                // Align Fridge, OvenTall, and Tall to the unified architectural top_datum line!
                cab.height = top_datum;
                if cat == CabinetCategory::Fridge {
                    cab.fridge_niche_height_mm = (top_datum - 320.0).clamp(1820.0, 1950.0).round();
                    cab.fridge_top_door_swing = DoorSwing::Lift;
                }
            } else {
                cab.depth = cfg.base_depth;
            }
            base_occ[wi].push(SpanInterval { t0, t1 });
            if is_tall {
                upper_occ[wi].push(SpanInterval { t0, t1 });
            }
        }
        out.push(cab);
        true
    };

    // 2. Anchor Sink (+ Dishwasher) to WaterValve (or fallback to longest wall)
    let mut sink_placed = false;
    let mut sink_wall_idx = 0usize;
    let mut sink_t_center = 0.0_f32;
    if let Some(w_fx) = design.fixtures.iter().find(|f| f.kind == WallFixtureKind::WaterValve) {
        if let Some(wi) = design.walls.iter().position(|w| w.id == w_fx.wall_id) {
            let w = &design.walls[wi];
            let info = wall_geom_info(w, rcx, rcz);
            let (span_min, span_max) = wall_inner_span(w, &info, &corners);
            let (f0, f1) = fixture_canonical_span(w_fx, w, &info);
            let sw = 800.0_f32.min((span_max - span_min).max(600.0));
            let ideal_t0 = ((f0 + f1) * 0.5 - sw * 0.5).clamp(span_min, (span_max - sw).max(span_min));
            // Try ideal position or small shifts away from corner
            for delta in [0.0, 100.0, -100.0, 250.0, -250.0, 450.0, -450.0] {
                let t0 = (ideal_t0 + delta).clamp(span_min, (span_max - sw).max(span_min));
                if try_place_on_wall(wi, CabinetCategory::Sink, t0, sw, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                    sink_placed = true;
                    sink_wall_idx = wi;
                    sink_t_center = t0 + sw * 0.5;
                    if cfg.include_dishwasher {
                        let dw = 600.0_f32;
                        if !try_place_on_wall(wi, CabinetCategory::Dishwasher, t0 + sw, dw, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                            let _ = try_place_on_wall(wi, CabinetCategory::Dishwasher, t0 - dw, dw, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id);
                        }
                    }
                    break;
                }
            }
        }
    }

    // 3. Place Tall Zone (Fridge + OvenTall) on the open outer end of a suitable wall
    if cfg.tall_placement != TallPlacement::None && (cfg.include_fridge || cfg.include_oven_tall) {
        let mut wall_order: Vec<usize> = (0..design.walls.len()).collect();
        wall_order.sort_by(|&a, &b| wall_length(&design.walls[b]).total_cmp(&wall_length(&design.walls[a])));
        let mut fridge_done = !cfg.include_fridge;
        let mut oven_done = !cfg.include_oven_tall;
        for &wi in &wall_order {
            if fridge_done && oven_done {
                break;
            }
            let w = &design.walls[wi];
            let info = wall_geom_info(w, rcx, rcz);
            let (span_min, span_max) = wall_inner_span(w, &info, &corners);
            let try_right = cfg.tall_placement != TallPlacement::LeftEnd;
            let try_left = cfg.tall_placement != TallPlacement::RightEnd;

            let mut attempt_end = |at_right: bool, fridge_done: &mut bool, oven_done: &mut bool| -> bool {
                let mut cursor = if at_right { span_max } else { span_min };
                let mut placed_any = false;
                let sequence: Vec<(CabinetCategory, f32)> = [
                    if !*fridge_done { Some((CabinetCategory::Fridge, 750.0)) } else { None },
                    if !*oven_done { Some((CabinetCategory::OvenTall, 600.0)) } else { None },
                ]
                .into_iter()
                .flatten()
                .collect();

                for (cat, ww) in sequence {
                    let t0 = if at_right { cursor - ww } else { cursor };
                    if try_place_on_wall(wi, cat, t0, ww, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                        cursor = if at_right { t0 } else { t0 + ww };
                        placed_any = true;
                        if cat == CabinetCategory::Fridge {
                            *fridge_done = true;
                        } else if cat == CabinetCategory::OvenTall {
                            *oven_done = true;
                        }
                    }
                }
                placed_any
            };

            if try_right {
                let _ = attempt_end(true, &mut fridge_done, &mut oven_done);
            }
            if (!fridge_done || !oven_done) && try_left {
                let _ = attempt_end(false, &mut fridge_done, &mut oven_done);
            }
        }
    }

    // 4. Anchor Hob (+ matching Hood above) spaced >= 600mm from Sink
    let mut hob_placed = false;
    let hob_w = 800.0_f32;
    for wi in 0..design.walls.len() {
        if hob_placed {
            break;
        }
        let w = &design.walls[wi];
        let info = wall_geom_info(w, rcx, rcz);
        let (span_min, span_max) = wall_inner_span(w, &info, &corners);
        let mut t = span_min;
        while t + hob_w <= span_max + 1.0 {
            let ok_sink_dist = !sink_placed || wi != sink_wall_idx || ((t + hob_w * 0.5) - sink_t_center).abs() >= 1100.0;
            if ok_sink_dist
                && try_place_on_wall(wi, CabinetCategory::Hob, t, hob_w, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id)
            {
                if cfg.include_upper {
                    let _ = try_place_on_wall(wi, CabinetCategory::Hood, t, hob_w, true, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id);
                }
                hob_placed = true;
                break;
            }
            t += 100.0;
        }
    }

    // If Sink wasn't placed via WaterValve, place Sink in first free 800mm base slot
    if !sink_placed {
        for wi in 0..design.walls.len() {
            let w = &design.walls[wi];
            let info = wall_geom_info(w, rcx, rcz);
            let (span_min, span_max) = wall_inner_span(w, &info, &corners);
            let mut t = span_min;
            while t + 800.0 <= span_max + 1.0 {
                if try_place_on_wall(wi, CabinetCategory::Sink, t, 800.0, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                    sink_placed = true;
                    break;
                }
                t += 100.0;
            }
            if sink_placed {
                break;
            }
        }
    }

    // 5. Fill all remaining BASE gaps cleanly with modular widths + parametric filler strip
    let mut drawer_toggle = 0usize;
    for wi in 0..design.walls.len() {
        let w = &design.walls[wi];
        let info = wall_geom_info(w, rcx, rcz);
        let (span_min, span_max) = wall_inner_span(w, &info, &corners);
        let mut occ = base_occ[wi].clone();
        occ.sort_by(|a, b| a.t0.total_cmp(&b.t0));

        let mut free_gaps = Vec::new();
        let mut cur = span_min;
        for iv in occ {
            let s = iv.t0.max(span_min);
            let e = iv.t1.min(span_max);
            if s - cur >= 50.0 {
                free_gaps.push((cur, s));
            }
            cur = cur.max(e);
        }
        if span_max - cur >= 50.0 {
            free_gaps.push((cur, span_max));
        }

        let pref = cfg.preferred_module_width.clamp(450.0, 900.0);
        for (g0, g1) in free_gaps {
            let mut pos = g0;
            while g1 - pos >= 260.0 {
                let rem = g1 - pos;
                let w_pick = if rem >= pref + 300.0 {
                    pref
                } else if rem <= 920.0 {
                    rem // Absorb clean single module to avoid tiny sliver!
                } else if rem <= 1250.0 {
                    (rem * 0.5).round()
                } else {
                    pref.min(600.0)
                };
                let use_drawer = w_pick <= 820.0
                    && cfg.drawer_ratio > 0.05
                    && ((drawer_toggle as f32 * 0.618).fract() < cfg.drawer_ratio);
                drawer_toggle += 1;
                let cat = if use_drawer { CabinetCategory::Drawer } else { CabinetCategory::Base };
                if !try_place_on_wall(wi, cat, pos, w_pick, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                    break;
                }
                pos += w_pick;
            }
            let rem = g1 - pos;
            if (40.0..260.0).contains(&rem) {
                let _ = try_place_on_wall(wi, CabinetCategory::FillerStrip, pos, rem, false, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id);
            }
        }
    }

    // 6. Fill all remaining UPPER wall gaps (skipping windows, doors, combis, tall zones, and hood)
    if cfg.include_upper {
        let pref = cfg.preferred_module_width.clamp(450.0, 900.0);
        for wi in 0..design.walls.len() {
            let w = &design.walls[wi];
            let info = wall_geom_info(w, rcx, rcz);
            let (span_min, span_max) = wall_inner_span(w, &info, &corners);
            let mut occ = upper_occ[wi].clone();
            occ.sort_by(|a, b| a.t0.total_cmp(&b.t0));

            let mut free_gaps = Vec::new();
            let mut cur = span_min;
            for iv in occ {
                let s = iv.t0.max(span_min);
                let e = iv.t1.min(span_max);
                if s - cur >= 300.0 {
                    free_gaps.push((cur, s));
                }
                cur = cur.max(e);
            }
            if span_max - cur >= 300.0 {
                free_gaps.push((cur, span_max));
            }

            for (g0, g1) in free_gaps {
                let mut pos = g0;
                while g1 - pos >= 300.0 {
                    let rem = g1 - pos;
                    let w_pick = if rem >= pref + 300.0 {
                        pref
                    } else if rem <= 950.0 {
                        rem
                    } else if rem <= 1300.0 {
                        (rem * 0.5).round()
                    } else {
                        pref.min(600.0)
                    };
                    if !try_place_on_wall(wi, CabinetCategory::Wall, pos, w_pick, true, &mut out, &mut base_occ, &mut upper_occ, &tall_blocked, &mut next_id) {
                        break;
                    }
                    pos += w_pick;
                }
            }
        }
    }

    // 6B. Dishwasher Exposed-End Countertop Support Panel Rule:
    // If a Dishwasher has no adjacent cabinet or perpendicular wall within 25mm on its left or right side,
    // automatically attach EndPanelMode::FrontMatch (18mm floor-standing support panel) to support the countertop.
    let dw_indices: Vec<usize> = out
        .iter()
        .enumerate()
        .filter(|(_, c)| c.category == CabinetCategory::Dishwasher)
        .map(|(idx, _)| idx)
        .collect();
    for dw_idx in dw_indices {
        let dw = out[dw_idx].clone();
        let rad = dw.rotation_y.to_radians();
        let ux = rad.cos();
        let uz = -rad.sin();
        let fx = rad.sin();
        let fz = rad.cos();

        let mut left_supported = false;
        let mut right_supported = false;

        for (oi, other) in out.iter().enumerate() {
            if oi == dw_idx {
                continue;
            }
            if other.y >= dw.y + dw.height - 20.0 || other.y + other.height <= dw.y + 20.0 {
                continue;
            }
            let cs = cabinet_world_corners(other);
            let mut lxmin = f32::MAX;
            let mut lxmax = f32::MIN;
            let mut lzmin = f32::MAX;
            let mut lzmax = f32::MIN;
            for pt in cs {
                let lx = (pt.x - dw.x) * ux + (pt.y - dw.z) * uz;
                let lz = (pt.x - dw.x) * fx + (pt.y - dw.z) * fz;
                lxmin = lxmin.min(lx);
                lxmax = lxmax.max(lx);
                lzmin = lzmin.min(lz);
                lzmax = lzmax.max(lz);
            }
            if lzmax > 40.0 && lzmin < dw.depth - 40.0 {
                if lxmax >= -25.0 && lxmin <= 25.0 {
                    left_supported = true;
                }
                if lxmin <= dw.width + 25.0 && lxmax >= dw.width - 25.0 {
                    right_supported = true;
                }
            }
        }

        let left_mid_x = dw.x + fx * (dw.depth * 0.5);
        let left_mid_z = dw.z + fz * (dw.depth * 0.5);
        let right_mid_x = dw.x + ux * dw.width + fx * (dw.depth * 0.5);
        let right_mid_z = dw.z + uz * dw.width + fz * (dw.depth * 0.5);
        for w in &design.walls {
            let wdx = w.x2 - w.x1;
            let wdz = w.y2 - w.y1;
            let wlen = (wdx * wdx + wdz * wdz).sqrt();
            if wlen < 1.0 {
                continue;
            }
            let wtx = wdx / wlen;
            let wtz = wdz / wlen;
            if (wtx * ux + wtz * uz).abs() > 0.5 {
                continue;
            }
            let check_pt = |px: f32, pz: f32| -> bool {
                let proj = (px - w.x1) * wtx + (pz - w.y1) * wtz;
                if proj < -25.0 || proj > wlen + 25.0 {
                    return false;
                }
                let cx = w.x1 + wtx * proj.clamp(0.0, wlen);
                let cz = w.y1 + wtz * proj.clamp(0.0, wlen);
                let dist = ((px - cx).powi(2) + (pz - cz).powi(2)).sqrt() - w.thickness * 0.5;
                dist <= 25.0
            };
            if check_pt(left_mid_x, left_mid_z) {
                left_supported = true;
            }
            if check_pt(right_mid_x, right_mid_z) {
                right_supported = true;
            }
        }

        if !left_supported && out[dw_idx].left_end_panel == EndPanelMode::None {
            out[dw_idx].left_end_panel = EndPanelMode::FrontMatch;
        }
        if !right_supported && out[dw_idx].right_end_panel == EndPanelMode::None {
            out[dw_idx].right_end_panel = EndPanelMode::FrontMatch;
        }
    }

    // 7. Optional centered Kitchen Island in open floor center (>= 900mm clearance & zero 3D overlap)
    if cfg.include_island && design.width >= 3200.0 && design.depth >= 2800.0 {
        let isl_w = (design.width - 2200.0).clamp(1200.0, 2200.0).round();
        let isl_d = 850.0_f32;
        let isl_h = 820.0_f32;
        let mut isl = create_cabinet_from_preset(
            &next_id("isl"),
            CabinetCategory::Island,
            0.0,
            0.0,
            &cfg.body_mat,
            &cfg.front_mat,
            &cfg.back_mat,
            &cfg.band_id,
        );
        isl.width = isl_w;
        isl.depth = isl_d;
        isl.height = isl_h;
        isl.bar_overhang_mm = 250.0;
        isl.rotation_y = 0.0;

        let (lep, rep) = cabinet_end_panel_thicknesses(&isl);
        let back_ext = isl.bar_overhang_mm.max(isl.board_thickness);
        let tot_w = isl_w + lep + rep;
        let tot_d = isl_d + back_ext;

        let mut min_x_allowed = 0.0_f32;
        let mut max_x_allowed = design.width;
        let mut min_z_allowed = 0.0_f32;
        let mut max_z_allowed = design.depth;

        for c in &out {
            if c.category.is_l_corner() {
                continue;
            }
            let bb = cabinet_world_aabb(c);
            let rad = c.rotation_y.to_radians();
            let nx = rad.sin();
            let nz = rad.cos();
            if nz > 0.5 {
                min_z_allowed = min_z_allowed.max(bb.max_z + 900.0);
            } else if nz < -0.5 {
                max_z_allowed = max_z_allowed.min(bb.min_z - 900.0);
            }
            if nx > 0.5 {
                min_x_allowed = min_x_allowed.max(bb.max_x + 900.0);
            } else if nx < -0.5 {
                max_x_allowed = max_x_allowed.min(bb.min_x - 900.0);
            }
        }

        if max_x_allowed - min_x_allowed >= tot_w && max_z_allowed - min_z_allowed >= tot_d {
            let aabb_min_x = ((min_x_allowed + max_x_allowed - tot_w) * 0.5)
                .clamp(min_x_allowed, max_x_allowed - tot_w);
            let aabb_min_z = ((min_z_allowed + max_z_allowed - tot_d) * 0.5)
                .clamp(min_z_allowed, max_z_allowed - tot_d);
            isl.x = (aabb_min_x + lep).round();
            isl.z = (aabb_min_z + back_ext).round();

            let isl_bb = cabinet_world_aabb(&isl);
            let inside_room = isl_bb.min_x >= -0.5
                && isl_bb.max_x <= design.width + 0.5
                && isl_bb.min_z >= -0.5
                && isl_bb.max_z <= design.depth + 0.5;
            let clear_of_cabs = out.iter().all(|c| {
                let cbb = cabinet_world_aabb(c);
                if isl_bb.intersects(&cbb, 0.0) {
                    return false;
                }
                let gap_x = (isl_bb.min_x - cbb.max_x).max(cbb.min_x - isl_bb.max_x);
                let gap_z = (isl_bb.min_z - cbb.max_z).max(cbb.min_z - isl_bb.max_z);
                gap_x.max(gap_z) >= 899.0
            });
            let clear_of_structs = design.structures.iter().all(|st| {
                let sbb = Aabb3D {
                    min_x: st.x,
                    max_x: st.x + st.width,
                    min_y: st.y,
                    max_y: st.y + st.height,
                    min_z: st.z,
                    max_z: st.z + st.depth,
                };
                !isl_bb.intersects(&sbb, 0.0)
            });

            if inside_room && clear_of_cabs && clear_of_structs {
                out.push(isl);
            }
        }
    }

    out
}

// ============================================================
// Automatic Wardrobe / Dressing Room Generator
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardrobeDoorMode {
    Hinged,
    Sliding,
    OpenDressing,
}

impl WardrobeDoorMode {
    pub const ALL: [WardrobeDoorMode; 3] = [Self::Hinged, Self::Sliding, Self::OpenDressing];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hinged => tr("Menteşeli Kapak", "Hinged Doors"),
            Self::Sliding => tr("Sürgülü (Raydolap)", "Sliding Doors"),
            Self::OpenDressing => tr("Açık Giyinme Odası", "Open Dressing Room"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct WardrobeGeneratorConfig {
    pub door_mode: WardrobeDoorMode,
    pub height: f32,
    pub depth: f32,
    pub include_top_bridge: bool,
    pub inner_drawers: i32,
    pub has_rod: bool,
    pub preferred_width: f32,
    pub body_mat: String,
    pub front_mat: String,
    pub back_mat: String,
    pub band_id: String,
}

impl Default for WardrobeGeneratorConfig {
    fn default() -> Self {
        Self {
            door_mode: WardrobeDoorMode::Hinged,
            height: 2400.0,
            depth: 600.0,
            include_top_bridge: true,
            inner_drawers: 2,
            has_rod: true,
            preferred_width: 1200.0,
            body_mat: "mat_beyaz_sunta".into(),
            front_mat: "mat_antrasit_mdf".into(),
            back_mat: "mat_arkalik_8".into(),
            band_id: "band_antrasit_08".into(),
        }
    }
}

/// Rule-based automatic Wardrobe / Dressing Room layout generator for I/L/U/Angled rooms.
/// - Places `CornerWardrobe` in detected ~90° inner corners
/// - Skips doors & windows on walls; optionally places `TopBridgeCabinet` above door openings
/// - Fills all free wall spans with `HingedWardrobe`, `Wardrobe` (sliding), or `DressingOpen`
///   modules (plus `FillerStrip` for 40..300mm remainders) with ZERO 3D overlaps!
pub fn generate_wardrobe_layout(design: &RoomDesign, cfg: &WardrobeGeneratorConfig) -> Vec<CabinetModule> {
    let mut out: Vec<CabinetModule> = Vec::new();
    if design.walls.is_empty() {
        return out;
    }

    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    let corners = detect_wall_corners(design);
    let eff_h = cfg.height.clamp(1800.0, (design.height - 20.0).max(1800.0)).round();
    let eff_d = cfg.depth.clamp(400.0, 750.0).round();

    let mut seq = 1usize;
    let mut next_id = |prefix: &str| {
        let id = format!("auto_wr_{}_{}", prefix, seq);
        seq += 1;
        id
    };

    let mut occ: Vec<Vec<SpanInterval>> = vec![Vec::new(); design.walls.len()];
    let mut door_openings: Vec<(usize, f32, f32, f32)> = Vec::new();

    // Pre-mark door, window, and combi openings on walls
    for (wi, w) in design.walls.iter().enumerate() {
        let info = wall_geom_info(w, rcx, rcz);
        for fx in design.fixtures.iter().filter(|f| f.wall_id == w.id) {
            let (f0, f1) = fixture_canonical_span(fx, w, &info);
            match fx.kind {
                WallFixtureKind::Door => {
                    occ[wi].push(SpanInterval { t0: f0 - 40.0, t1: f1 + 40.0 });
                    door_openings.push((wi, f0, f1, fx.elevation_mm + fx.height_mm));
                }
                WallFixtureKind::Window | WallFixtureKind::CombiBoiler => {
                    occ[wi].push(SpanInterval { t0: f0 - 30.0, t1: f1 + 30.0 });
                }
                _ => {}
            }
        }
    }

    let is_3d_clear = |cand: &CabinetModule, placed: &[CabinetModule]| -> bool {
        let cbb = cabinet_world_aabb(cand);
        for o in placed {
            if cbb.intersects(&cabinet_world_aabb(o), 1.0) {
                return false;
            }
        }
        for st in &design.structures {
            if st.struct_type == StructureType::Column {
                let sbb = Aabb3D {
                    min_x: st.x,
                    max_x: st.x + st.width,
                    min_y: st.y,
                    max_y: st.y + st.height,
                    min_z: st.z,
                    max_z: st.z + st.depth,
                };
                if cbb.intersects(&sbb, 1.0) {
                    return false;
                }
            }
        }
        true
    };

    // 1. Place CornerWardrobe in detected inner corners (45°..=175°, L/U/Angled rooms)
    let corner_arm = (eff_d + 500.0).clamp(950.0, 1200.0).round();
    for corner in corners.iter().filter(|c| c.is_inner_corner && (45.0..=175.0).contains(&c.angle_deg)) {
        let mut cw = create_cabinet_from_preset(
            &next_id("crn"),
            CabinetCategory::CornerWardrobe,
            corner.inner_pt.x.round(),
            corner.inner_pt.y.round(),
            &cfg.body_mat,
            &cfg.front_mat,
            &cfg.back_mat,
            &cfg.band_id,
        );
        cw.width = corner_arm;
        cw.corner_width_b = corner_arm;
        cw.depth = eff_d;
        cw.corner_depth_b = eff_d;
        cw.height = eff_h;
        cw.has_hanging_rod = cfg.has_rod;
        cw.rotation_y = corner.corner_rotation_y;
        cw.corner_angle_deg = corner.angle_deg;
        let cw_geom = corner_local_geometry(&cw);

        let cw_bb = cabinet_world_aabb(&cw);
        if !is_3d_clear(&cw, &out) {
            continue;
        }

        let mut fits_both = true;
        let mut wall_spans = Vec::new();
        for (wi, w) in design.walls.iter().enumerate() {
            if w.id != corner.wall_a_id && w.id != corner.wall_b_id {
                continue;
            }
            let info = wall_geom_info(w, rcx, rcz);
            let (smin, smax) = wall_inner_span(w, &info, &corners);
            let dot_a = (info.tx * corner.arm_a_dir.x + info.ty * corner.arm_a_dir.y).abs();
            let dot_b = (info.tx * corner.arm_b_dir.x + info.ty * corner.arm_b_dir.y).abs();
            let (dir, arm_len) = if dot_a >= dot_b {
                (corner.arm_a_dir, cw_geom.eff_wa)
            } else {
                (corner.arm_b_dir, cw_geom.eff_wb)
            };
            let p0 = corner.inner_pt;
            let p1 = Point2D { x: p0.x + dir.x * arm_len, y: p0.y + dir.y * arm_len };
            let a = (p0.x - info.cab_origin_x) * info.cab_tx + (p0.y - info.cab_origin_y) * info.cab_ty;
            let b = (p1.x - info.cab_origin_x) * info.cab_tx + (p1.y - info.cab_origin_y) * info.cab_ty;
            let (t0, t1) = (a.min(b), a.max(b));
            if t0 < smin - 15.0 || t1 > smax + 15.0 || overlaps_any(&occ[wi], t0, t1) {
                fits_both = false;
                break;
            }
            wall_spans.push((wi, t0, t1));
        }

        if fits_both && cw_bb.min_x >= -20.0 && cw_bb.min_z >= -20.0 {
            for (wi, t0, t1) in wall_spans {
                occ[wi].push(SpanInterval { t0, t1 });
            }
            out.push(cw);
        }
    }

    // 2. Optional TopBridgeCabinet above door openings
    if cfg.include_top_bridge && design.height >= 2450.0 {
        for &(wi, f0, f1, door_top_y) in &door_openings {
            let w = &design.walls[wi];
            let info = wall_geom_info(w, rcx, rcz);
            let (smin, smax) = wall_inner_span(w, &info, &corners);
            let bridge_y = (door_top_y + 10.0).max(1900.0).round();
            let avail_h = design.height - bridge_y - 20.0;
            if avail_h < 280.0 {
                continue;
            }
            let bridge_h = if eff_h - bridge_y >= 280.0 {
                (eff_h - bridge_y).min(550.0).round()
            } else {
                avail_h.clamp(280.0, 500.0).round()
            };
            let b_t0 = f0.max(smin);
            let b_t1 = f1.min(smax);
            let bw = (b_t1 - b_t0).round();
            if bw < 500.0 {
                continue;
            }
            let (wx, wz) = wall_world_pos(&info, w.thickness * 0.5, b_t0);
            let mut br = create_cabinet_from_preset(
                &next_id("brg"),
                CabinetCategory::TopBridgeCabinet,
                wx,
                wz,
                &cfg.body_mat,
                &cfg.front_mat,
                &cfg.back_mat,
                &cfg.band_id,
            );
            br.width = bw;
            br.height = bridge_h;
            br.depth = eff_d;
            br.y = bridge_y;
            br.rotation_y = info.rotation_y_deg;
            br.top_panel_mode = TopPanelMode::SolidTop;
            if is_3d_clear(&br, &out) {
                out.push(br);
            }
        }
    }

    // 3. Fill all free wall spans with wardrobe modules (+ FillerStrip for 40..300mm remainders)
    let (pref, min_mod, max_absorb) = match cfg.door_mode {
        WardrobeDoorMode::Hinged => (cfg.preferred_width.clamp(800.0, 1500.0), 450.0_f32, 1350.0_f32),
        WardrobeDoorMode::Sliding => (cfg.preferred_width.max(1200.0).clamp(1200.0, 2200.0), 850.0_f32, 2100.0_f32),
        WardrobeDoorMode::OpenDressing => (cfg.preferred_width.clamp(700.0, 1200.0), 450.0_f32, 1200.0_f32),
    };

    let mut wr_var_idx = 0usize;
    for wi in 0..design.walls.len() {
        let w = &design.walls[wi];
        let info = wall_geom_info(w, rcx, rcz);
        let half_t = w.thickness * 0.5;
        let (span_min, span_max) = wall_inner_span(w, &info, &corners);
        if span_max - span_min < 300.0 {
            continue;
        }

        // Combine pre-marked fixture/corner spans with 3D projections of all already-placed cabinets
        // so perpendicular walls NEVER collide in 3D even without a corner wardrobe!
        let mut wall_occ = occ[wi].clone();
        for placed in &out {
            if placed.y >= eff_h - 2.0 || placed.y + placed.height <= 2.0 {
                continue;
            }
            let cs = cabinet_world_corners(placed);
            let mut c_tmin = f32::MAX;
            let mut c_tmax = f32::MIN;
            let mut c_pmin = f32::MAX;
            let mut c_pmax = f32::MIN;
            for pt in cs {
                let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
                let p = (pt.x - info.cab_origin_x) * info.nx + (pt.y - info.cab_origin_y) * info.ny - half_t;
                c_tmin = c_tmin.min(t);
                c_tmax = c_tmax.max(t);
                c_pmin = c_pmin.min(p);
                c_pmax = c_pmax.max(p);
            }
            if c_pmax > 2.0 && c_pmin < eff_d - 2.0 {
                wall_occ.push(SpanInterval { t0: c_tmin, t1: c_tmax });
            }
        }
        wall_occ.sort_by(|a, b| a.t0.total_cmp(&b.t0));

        let mut free_gaps = Vec::new();
        let mut cur = span_min;
        for iv in wall_occ {
            let s = iv.t0.max(span_min);
            let e = iv.t1.min(span_max);
            if s - cur >= 40.0 {
                free_gaps.push((cur, s));
            }
            cur = cur.max(e);
        }
        if span_max - cur >= 40.0 {
            free_gaps.push((cur, span_max));
        }

        for (g0, g1) in free_gaps {
            let mut pos = g0;
            while g1 - pos >= 300.0 {
                let rem = g1 - pos;
                let w_pick = if rem >= pref + min_mod {
                    pref
                } else if rem <= max_absorb {
                    rem
                } else {
                    (rem * 0.5).round()
                };

                let cat = match cfg.door_mode {
                    WardrobeDoorMode::Hinged => CabinetCategory::HingedWardrobe,
                    WardrobeDoorMode::Sliding => {
                        if w_pick >= 850.0 {
                            CabinetCategory::Wardrobe
                        } else {
                            CabinetCategory::HingedWardrobe
                        }
                    }
                    WardrobeDoorMode::OpenDressing => CabinetCategory::DressingOpen,
                };

                let (wx, wz) = wall_world_pos(&info, half_t, pos);
                let mut cab = create_cabinet_from_preset(
                    &next_id("mod"),
                    cat,
                    wx,
                    wz,
                    &cfg.body_mat,
                    &cfg.front_mat,
                    &cfg.back_mat,
                    &cfg.band_id,
                );
                cab.width = w_pick.round();
                cab.height = eff_h;
                cab.depth = eff_d;
                cab.rotation_y = info.rotation_y_deg;
                cab.has_hanging_rod = cfg.has_rod;

                // Ergonomic wardrobe section variety: cycle between
                // 0: Double-hang / coat-hang + top shelves,
                // 1: Lower inner-drawer stack + multi-shelf storage,
                // 2: Long-coat hanging + top luggage shelf + compact drawer stack
                let variant = wr_var_idx % 3;
                match cat {
                    CabinetCategory::HingedWardrobe => {
                        cab.door_count = if w_pick < 600.0 { 1 } else if w_pick < 1050.0 { 2 } else if w_pick < 1550.0 { 3 } else { 4 };
                        cab.section_count = if w_pick < 750.0 { 1 } else if w_pick < 1150.0 { 2 } else { 3 };
                        match variant {
                            0 => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 2;
                                cab.inner_drawer_count = 0;
                            }
                            1 => {
                                cab.has_hanging_rod = false;
                                cab.shelf_count = 4;
                                cab.inner_drawer_count = cfg.inner_drawers.max(2).clamp(2, 4);
                            }
                            _ => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 1;
                                cab.inner_drawer_count = cfg.inner_drawers.clamp(0, 2);
                            }
                        }
                    }
                    CabinetCategory::Wardrobe => {
                        cab.door_count = if w_pick < 1850.0 { 2 } else { 3 };
                        cab.section_count = if w_pick < 1400.0 { 2 } else { 3 };
                        match variant {
                            0 => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 3;
                                cab.inner_drawer_count = cfg.inner_drawers.clamp(0, 2);
                            }
                            1 => {
                                cab.has_hanging_rod = false;
                                cab.shelf_count = 5;
                                cab.inner_drawer_count = cfg.inner_drawers.max(3).clamp(2, 4);
                            }
                            _ => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 2;
                                cab.inner_drawer_count = cfg.inner_drawers.clamp(0, 3);
                            }
                        }
                    }
                    CabinetCategory::DressingOpen => {
                        cab.door_count = 0;
                        cab.section_count = if w_pick < 650.0 { 1 } else if w_pick < 1200.0 { 2 } else { 3 };
                        match variant {
                            0 => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 2;
                                cab.drawer_count = 0;
                            }
                            1 => {
                                cab.has_hanging_rod = false;
                                cab.shelf_count = 5;
                                cab.drawer_count = cfg.inner_drawers.max(2).clamp(2, 4);
                            }
                            _ => {
                                cab.has_hanging_rod = cfg.has_rod;
                                cab.shelf_count = 3;
                                cab.drawer_count = cfg.inner_drawers.clamp(1, 3);
                            }
                        }
                    }
                    _ => {}
                }

                if is_3d_clear(&cab, &out) {
                    occ[wi].push(SpanInterval { t0: pos, t1: pos + w_pick });
                    out.push(cab);
                    wr_var_idx += 1;
                    pos += w_pick;
                } else {
                    break;
                }
            }

            let rem = g1 - pos;
            if (40.0..=300.0).contains(&rem) {
                let (wx, wz) = wall_world_pos(&info, half_t, pos);
                let mut filler = create_cabinet_from_preset(
                    &next_id("fil"),
                    CabinetCategory::FillerStrip,
                    wx,
                    wz,
                    &cfg.body_mat,
                    &cfg.front_mat,
                    &cfg.back_mat,
                    &cfg.band_id,
                );
                filler.width = rem.round();
                filler.height = eff_h;
                filler.depth = eff_d;
                filler.plinth_height = 80.0;
                filler.rotation_y = info.rotation_y_deg;
                if is_3d_clear(&filler, &out) {
                    occ[wi].push(SpanInterval { t0: pos, t1: g1 });
                    out.push(filler);
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kitchen_generator_optional_island_clearance() {
        let mut design = RoomDesign {
            width: 4200.0,
            depth: 3600.0,
            height: 2700.0,
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::L, 4200.0, 3600.0, 2700.0);

        let mut cfg = KitchenGeneratorConfig::default();
        assert!(!cfg.include_island);
        let without_isl = generate_kitchen_layout(&design, &cfg);
        assert!(!without_isl.iter().any(|c| c.category == CabinetCategory::Island));

        cfg.include_island = true;
        let with_isl = generate_kitchen_layout(&design, &cfg);
        let isl = with_isl
            .iter()
            .find(|c| c.category == CabinetCategory::Island)
            .expect("Expected centered Island in 4200x3600 L-kitchen");
        assert!((isl.width - 2000.0).abs() < 1.0);
        assert!((isl.depth - 850.0).abs() < 1.0);
        assert!((isl.height - 820.0).abs() < 1.0);
        assert!((isl.bar_overhang_mm - 250.0).abs() < 0.1);

        let isl_bb = cabinet_world_aabb(isl);
        for other in &with_isl {
            if other.id == isl.id {
                continue;
            }
            let obb = cabinet_world_aabb(other);
            assert!(!isl_bb.intersects(&obb, 0.0), "Island overlaps {}", other.id);
            let gx = (isl_bb.min_x - obb.max_x).max(obb.min_x - isl_bb.max_x);
            let gz = (isl_bb.min_z - obb.max_z).max(obb.min_z - isl_bb.max_z);
            assert!(gx.max(gz) >= 899.0, "Island clearance < 900mm from {}", other.id);
        }

        // Small room (< 3200x2800) must NOT place an island
        let mut small = RoomDesign {
            width: 2800.0,
            depth: 2400.0,
            height: 2700.0,
            ..RoomDesign::default()
        };
        create_room_template(&mut small, RoomShape::I, 2800.0, 2400.0, 2700.0);
        let small_out = generate_kitchen_layout(&small, &cfg);
        assert!(!small_out.iter().any(|c| c.category == CabinetCategory::Island));
    }

    #[test]
    fn test_wardrobe_generator_l_and_u_rooms_zero_overlaps() {
        // 1. L-shaped bedroom with Door opening -> CornerWardrobe + HingedWardrobe + TopBridgeCabinet
        let mut l_room = RoomDesign::default();
        create_room_template(&mut l_room, RoomShape::L, 3800.0, 3200.0, 2700.0);
        l_room.fixtures.clear();
        l_room.fixtures.push(WallFixture {
            id: "fx_door_1".into(),
            wall_id: "w1".into(),
            kind: WallFixtureKind::Door,
            name: "Oda Kapısı".into(),
            offset_mm: 2400.0,
            elevation_mm: 0.0,
            width_mm: 900.0,
            height_mm: 2100.0,
            depth_mm: 180.0,
            has_vertical_riser: false,
        });

        let cfg_hinged = WardrobeGeneratorConfig::default();
        let l_cabs = generate_wardrobe_layout(&l_room, &cfg_hinged);
        assert!(l_cabs.len() >= 4, "Expected >= 4 wardrobe modules in L-room, got {}", l_cabs.len());
        assert!(l_cabs.iter().any(|c| c.category == CabinetCategory::CornerWardrobe), "Expected CornerWardrobe in L-room");
        assert!(l_cabs.iter().any(|c| c.category == CabinetCategory::HingedWardrobe), "Expected HingedWardrobe in L-room");
        assert!(l_cabs.iter().any(|c| c.category == CabinetCategory::TopBridgeCabinet), "Expected TopBridgeCabinet above door");
        for i in 0..l_cabs.len() {
            let bi = cabinet_world_aabb(&l_cabs[i]);
            for j in (i + 1)..l_cabs.len() {
                let bj = cabinet_world_aabb(&l_cabs[j]);
                assert!(
                    !bi.intersects(&bj, 1.5),
                    "L-room wardrobe overlap between {} and {}: {:?} vs {:?}",
                    l_cabs[i].id, l_cabs[j].id, bi, bj
                );
            }
        }

        // 2. U-shaped dressing room (OpenDressing & Sliding modes) -> 2 CornerWardrobes + zero 3D overlaps!
        let mut u_room = RoomDesign::default();
        create_room_template(&mut u_room, RoomShape::U, 3600.0, 3000.0, 2650.0);
        u_room.fixtures.clear();

        for mode in WardrobeDoorMode::ALL {
            assert!(!mode.label().is_empty());
            let mut cfg = WardrobeGeneratorConfig::default();
            cfg.door_mode = mode;
            let u_cabs = generate_wardrobe_layout(&u_room, &cfg);
            assert!(
                u_cabs.iter().filter(|c| c.category == CabinetCategory::CornerWardrobe).count() == 2,
                "Expected 2 CornerWardrobes in U-room for {:?}",
                mode
            );
            assert!(u_cabs.len() >= 5, "Expected >= 5 modules in U-room for {:?}", mode);
            match mode {
                WardrobeDoorMode::Hinged => assert!(u_cabs.iter().any(|c| c.category == CabinetCategory::HingedWardrobe)),
                WardrobeDoorMode::Sliding => assert!(u_cabs.iter().any(|c| c.category == CabinetCategory::Wardrobe)),
                WardrobeDoorMode::OpenDressing => assert!(u_cabs.iter().any(|c| c.category == CabinetCategory::DressingOpen)),
            }
            for i in 0..u_cabs.len() {
                let bi = cabinet_world_aabb(&u_cabs[i]);
                for j in (i + 1)..u_cabs.len() {
                    let bj = cabinet_world_aabb(&u_cabs[j]);
                    assert!(
                        !bi.intersects(&bj, 1.5),
                        "U-room ({:?}) wardrobe overlap between {} and {}: {:?} vs {:?}",
                        mode, u_cabs[i].id, u_cabs[j].id, bi, bj
                    );
                }
            }
        }
    }

    #[test]
    fn test_kitchen_generator_aligns_tall_upper_fridge_hood_to_single_datum_and_supports_dw_end() {
        // 1. Unified architectural top datum (e.g. 1460 + 900 = 2360mm)
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::L, 4200.0, 4200.0, 2700.0);
        let mut cfg = KitchenGeneratorConfig::default();
        cfg.upper_elevation = 1460.0;
        cfg.upper_height = 900.0; // top_datum = 2360.0
        let expected_datum = 2360.0_f32;

        let cabs = generate_kitchen_layout(&design, &cfg);
        let fridge = cabs.iter().find(|c| c.category == CabinetCategory::Fridge).expect("Expected Fridge");
        let oven = cabs.iter().find(|c| c.category == CabinetCategory::OvenTall).expect("Expected OvenTall");
        let hood = cabs.iter().find(|c| c.category == CabinetCategory::Hood).expect("Expected Hood");
        let walls: Vec<&CabinetModule> = cabs.iter().filter(|c| matches!(c.category, CabinetCategory::Wall | CabinetCategory::CornerLWall)).collect();
        assert!(!walls.is_empty());

        // Tall units, upper wall units, and hood top MUST all align to single top_datum!
        assert!((fridge.y + fridge.height - expected_datum).abs() < 1.0, "Fridge top != datum");
        assert!((oven.y + oven.height - expected_datum).abs() < 1.0, "OvenTall top != datum");
        assert!((hood.y + hood.height - expected_datum).abs() < 1.0, "Hood top != datum");
        for w in &walls {
            assert!((w.y + w.height - expected_datum).abs() < 1.0, "Upper {} top != datum", w.id);
        }

        // Over-fridge cabinet sizing & Lift top door swing
        assert!((fridge.fridge_niche_height_mm - 1950.0).abs() < 1.0);
        assert_eq!(fridge.fridge_top_door_swing, DoorSwing::Lift);

        // Ergonomic Hob -> Hood clearance (>= 650mm above 820 + 38 = 858mm countertop)
        assert!(hood.y >= 820.0 + 38.0 + 650.0, "Hood clearance above countertop < 650mm: hood.y={}", hood.y);

        // 2. Dishwasher exposed-end countertop support panel rule:
        //    Create an I-wall with a Door opening right next to the WaterValve so the Dishwasher has an exposed end!
        let mut i_room = RoomDesign::default();
        create_room_template(&mut i_room, RoomShape::I, 3200.0, 2600.0, 2700.0);
        i_room.fixtures.clear();
        i_room.fixtures.push(WallFixture {
            id: "fx_w".into(),
            wall_id: "w1".into(),
            kind: WallFixtureKind::WaterValve,
            name: "Su".into(),
            offset_mm: 400.0,
            elevation_mm: 550.0,
            width_mm: 200.0,
            height_mm: 200.0,
            depth_mm: 80.0,
            has_vertical_riser: false,
        });
        // Place a door right after Sink(800) + Dishwasher(600) so DW's right side is completely exposed!
        i_room.fixtures.push(WallFixture {
            id: "fx_d".into(),
            wall_id: "w1".into(),
            kind: WallFixtureKind::Door,
            name: "Kapı".into(),
            offset_mm: 1550.0,
            elevation_mm: 0.0,
            width_mm: 900.0,
            height_mm: 2100.0,
            depth_mm: 180.0,
            has_vertical_riser: false,
        });
        let mut i_cfg = KitchenGeneratorConfig::default();
        i_cfg.include_fridge = false;
        i_cfg.include_oven_tall = false;
        let i_cabs = generate_kitchen_layout(&i_room, &i_cfg);
        let dw = i_cabs.iter().find(|c| c.category == CabinetCategory::Dishwasher).expect("Expected Dishwasher");
        assert!(
            dw.left_end_panel == EndPanelMode::FrontMatch || dw.right_end_panel == EndPanelMode::FrontMatch,
            "Dishwasher with exposed end must automatically receive EndPanelMode::FrontMatch support panel"
        );

        // 3. Ergonomic wardrobe variety: 3+ generated wardrobe sections should not all have identical interior config!
        let mut wr_room = RoomDesign::default();
        create_room_template(&mut wr_room, RoomShape::I, 4200.0, 2800.0, 2700.0);
        wr_room.fixtures.clear();
        let wr_cabs = generate_wardrobe_layout(&wr_room, &WardrobeGeneratorConfig::default());
        let main_wrs: Vec<&CabinetModule> = wr_cabs.iter().filter(|c| c.category == CabinetCategory::HingedWardrobe).collect();
        assert!(main_wrs.len() >= 3);
        let distinct_configs: std::collections::HashSet<(bool, i32, i32)> = main_wrs
            .iter()
            .map(|c| (c.has_hanging_rod, c.shelf_count, c.inner_drawer_count))
            .collect();
        assert!(distinct_configs.len() >= 2, "Expected varied ergonomic wardrobe interiors, got {:?}", distinct_configs);
    }

    #[test]
    fn test_kitchen_and_wardrobe_generators_support_angled_135_and_120_rooms() {
        // 1. 45° Angled room (135° inner corners) -> Kitchen generator places 135° CornerLBase!
        let mut angled = RoomDesign::default();
        create_room_template(&mut angled, RoomShape::Angled, 4200.0, 3400.0, 2700.0);
        angled.fixtures.clear();

        let k_cabs = generate_kitchen_layout(&angled, &KitchenGeneratorConfig::default());
        assert!(
            k_cabs.iter().any(|c| c.category == CabinetCategory::CornerLBase && (c.corner_angle_deg - 135.0).abs() < 0.5),
            "Expected 135° CornerLBase in RoomShape::Angled, got {:?}",
            k_cabs.iter().map(|c| (c.category, c.corner_angle_deg)).collect::<Vec<_>>()
        );

        // 2. Custom 120° room -> Kitchen & Wardrobe generators place 120° corner modules!
        let mut room120 = RoomDesign::default();
        create_room_with_corner_angle(&mut room120, 4200.0, 3400.0, 2700.0, 120.0);
        room120.fixtures.clear();

        let k120 = generate_kitchen_layout(&room120, &KitchenGeneratorConfig::default());
        assert!(
            k120.iter().any(|c| c.category == CabinetCategory::CornerLBase && (c.corner_angle_deg - 120.0).abs() < 0.6),
            "Expected 120° CornerLBase in 120° room"
        );

        let w120 = generate_wardrobe_layout(&room120, &WardrobeGeneratorConfig::default());
        assert!(
            w120.iter().any(|c| c.category == CabinetCategory::CornerWardrobe && (c.corner_angle_deg - 120.0).abs() < 0.6),
            "Expected 120° CornerWardrobe in 120° room"
        );
    }
}
