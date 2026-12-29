use super::i18n::{is_en, tr};
use super::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomShape {
    I,
    L,
    U,
    Angled,
}

#[derive(Clone, Copy, Debug)]
pub struct Aabb3D {
    pub min_x: f32,
    pub max_x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub min_z: f32,
    pub max_z: f32,
}

impl Aabb3D {
    pub fn intersects(&self, other: &Aabb3D, tol: f32) -> bool {
        !(self.max_x <= other.min_x + tol
            || self.min_x >= other.max_x - tol
            || self.max_y <= other.min_y + tol
            || self.min_y >= other.max_y - tol
            || self.max_z <= other.min_z + tol
            || self.min_z >= other.max_z - tol)
    }

    pub fn from_center_size(c: [f32; 3], s: [f32; 3]) -> Self {
        Self {
            min_x: c[0] - s[0] * 0.5,
            max_x: c[0] + s[0] * 0.5,
            min_y: c[1] - s[1] * 0.5,
            max_y: c[1] + s[1] * 0.5,
            min_z: c[2] - s[2] * 0.5,
            max_z: c[2] + s[2] * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WallGeomInfo {
    pub length: f32,
    pub tx: f32,
    pub ty: f32,
    pub nx: f32,
    pub ny: f32,
    pub rotation_y_deg: f32,
    /// Canonical cabinet-width tangent matching cabinet local `+X` at `rotation_y_deg` (= (ny, -nx)).
    pub cab_tx: f32,
    pub cab_ty: f32,
    /// Wall endpoint where canonical cabinet parameter `t = 0` begins.
    pub cab_origin_x: f32,
    pub cab_origin_y: f32,
}

#[derive(Clone, Debug)]
pub struct WallCorner {
    pub id: String,
    pub wall_a_id: String,
    pub wall_b_id: String,
    #[allow(dead_code)]
    pub centerline_pt: Point2D,
    pub inner_pt: Point2D,
    pub angle_deg: f32,
    pub is_inner_corner: bool,
    /// Exact `rotation_y` (degrees) for `CornerLBase` / `CornerLWall` so both arms hug the two walls.
    pub corner_rotation_y: f32,
    pub arm_a_dir: Point2D,
    pub arm_b_dir: Point2D,
}

#[derive(Clone, Debug, Default)]
pub struct PlacementResolution {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rotation_y: f32,
    pub snapped_wall_id: Option<String>,
    pub snapped_corner_id: Option<String>,
    pub snapped_corner_angle_deg: Option<f32>,
    pub snapped_cabinet_id: Option<String>,
    pub collided_with: Vec<String>,
    pub utility_warnings: Vec<String>,
    pub corner_hint: Option<String>,
}

/// Canonical arbitrary-angle corner cabinet geometry in cabinet-local XZ space
/// (`Point2D.x` = local `+X`, `Point2D.y` = local `+Z`, origin `p0 = (0, 0)` is inner wall apex).
#[derive(Clone, Debug)]
pub struct CornerLocalGeom {
    pub p0: Point2D,
    pub p1: Point2D,
    pub p2: Point2D,
    pub p3: Point2D,
    pub p4: Point2D,
    pub p5: Point2D,
    pub eff_wa: f32,
    pub eff_wb: f32,
    pub da: f32,
    pub db: f32,
    pub t_miter: f32,
    pub u_miter: f32,
    pub angle_deg: f32,
    pub is_diagonal: bool,
    pub u_a: Point2D,
    pub n_a: Point2D,
    pub u_b: Point2D,
    pub n_b: Point2D,
    pub footprint_poly: Vec<Point2D>,
}

/// Returns the Y-rotation angle (degrees) that aligns local `+X` with the 2D segment `a -> b`,
/// matching `glam::Mat4::from_rotation_y` and `cab_local_to_world`:
/// `local +X -> (cos, -sin) = (dx/L, dy/L)`, `local +Z -> (sin, cos) = (-dy/L, dx/L)`.
pub fn segment_rot_y_deg(a: Point2D, b: Point2D) -> f32 {
    (-(b.y - a.y)).atan2(b.x - a.x).to_degrees()
}

/// Computes the exact local-space corner geometry for any `is_l_corner()` cabinet at any
/// interior wall angle `45°..=175°`, either as a 6-point mitered bi-fold corner or a 5-point
/// diagonal/chamfered front corner (never self-intersecting).
pub fn corner_local_geometry(cab: &CabinetModule) -> CornerLocalGeom {
    let wa = cab.width.max(300.0);
    let wb = (if cab.corner_width_b > 100.0 {
        cab.corner_width_b
    } else if cab.category == CabinetCategory::CornerWardrobe {
        1100.0
    } else if cab.category == CabinetCategory::CornerLBase {
        900.0
    } else {
        650.0
    })
    .max(300.0);
    let da = cab.depth.max(200.0);
    let db = (if cab.corner_depth_b > 100.0 {
        cab.corner_depth_b
    } else {
        cab.depth
    })
    .max(200.0);

    let angle_deg = if cab.corner_angle_deg.is_finite() && cab.corner_angle_deg > 1.0 {
        cab.corner_angle_deg.clamp(45.0, 175.0)
    } else {
        90.0
    };
    let theta = angle_deg.to_radians();
    let c = theta.cos();
    let s = theta.sin().max(1e-4);

    let u_a = Point2D { x: 1.0, y: 0.0 };
    let n_a = Point2D { x: 0.0, y: 1.0 };
    let u_b = Point2D { x: c, y: s };
    let n_b = Point2D { x: s, y: -c };

    let t_miter = (db + da * c) / s;
    let u_miter = (da + db * c) / s;

    let use_diagonal = cab.corner_diagonal_front || (wa < t_miter + 90.0) || (wb < u_miter + 90.0);

    let (eff_wa, eff_wb) = if use_diagonal {
        let min_wing = (110.0 / (theta * 0.5).sin().max(0.2)).clamp(110.0, 220.0);
        (
            wa.max(da * 0.65 + 120.0).max(t_miter + min_wing),
            wb.max(db * 0.65 + 120.0).max(u_miter + min_wing),
        )
    } else {
        (wa, wb)
    };

    let p0 = Point2D { x: 0.0, y: 0.0 };
    let p1 = Point2D {
        x: eff_wa * u_a.x,
        y: eff_wa * u_a.y,
    };
    let p2 = Point2D {
        x: eff_wa * u_a.x + da * n_a.x,
        y: eff_wa * u_a.y + da * n_a.y,
    };
    let p3 = Point2D {
        x: t_miter,
        y: da,
    };
    let p4 = Point2D {
        x: eff_wb * u_b.x + db * n_b.x,
        y: eff_wb * u_b.y + db * n_b.y,
    };
    let p5 = Point2D {
        x: eff_wb * u_b.x,
        y: eff_wb * u_b.y,
    };

    let footprint_poly = if use_diagonal {
        vec![p0, p1, p2, p4, p5]
    } else {
        vec![p0, p1, p2, p3, p4, p5]
    };

    CornerLocalGeom {
        p0,
        p1,
        p2,
        p3,
        p4,
        p5,
        eff_wa,
        eff_wb,
        da,
        db,
        t_miter,
        u_miter,
        angle_deg,
        is_diagonal: use_diagonal,
        u_a,
        n_a,
        u_b,
        n_b,
        footprint_poly,
    }
}

/// Computes the exact local-space countertop polygon for a corner base cabinet with front `overhang`.
pub fn corner_countertop_poly(cab: &CabinetModule, overhang: f32) -> Vec<Point2D> {
    let cg = corner_local_geometry(cab);
    let oh = overhang.max(0.0);
    let da_ct = cg.da + oh;
    let db_ct = cg.db + oh;
    let theta = cg.angle_deg.to_radians();
    let c = theta.cos();
    let s = theta.sin().max(1e-4);

    let p0 = cg.p0;
    let p1 = cg.p1;
    let p2 = Point2D {
        x: cg.eff_wa * cg.u_a.x + da_ct * cg.n_a.x,
        y: cg.eff_wa * cg.u_a.y + da_ct * cg.n_a.y,
    };
    let p4 = Point2D {
        x: cg.eff_wb * cg.u_b.x + db_ct * cg.n_b.x,
        y: cg.eff_wb * cg.u_b.y + db_ct * cg.n_b.y,
    };
    let p5 = cg.p5;

    let t_ct = (db_ct + da_ct * c) / s;
    let u_ct = (da_ct + db_ct * c) / s;
    if cg.is_diagonal || cg.eff_wa < t_ct + 40.0 || cg.eff_wb < u_ct + 40.0 {
        vec![p0, p1, p2, p4, p5]
    } else {
        let p3 = Point2D { x: t_ct, y: da_ct };
        vec![p0, p1, p2, p3, p4, p5]
    }
}

#[derive(Clone, Debug)]
pub struct WallGapInfo {
    #[allow(dead_code)]
    pub wall_id: String,
    pub width_mm: f32,
    pub world_x: f32,
    pub world_z: f32,
    pub rotation_y: f32,
}

#[derive(Clone, Debug)]
pub struct FixtureWorldBox {
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub rotation_y_deg: f32,
    pub aabb: Aabb3D,
    #[allow(dead_code)]
    pub wall_normal: [f32; 2],
    #[allow(dead_code)]
    pub wall_tangent: [f32; 2],
}

pub fn create_room_template(design: &mut RoomDesign, shape: RoomShape, w: f32, d: f32, h: f32) {
    let t = 150.0;
    let w = w.max(1800.0);
    let d = d.max(1800.0);
    let h = h.max(2200.0);
    design.width = w;
    design.depth = d;
    design.height = h;
    design.walls.clear();
    design.fixtures.clear();

    match shape {
        RoomShape::I => {
            design.walls.push(RoomWall { id: "w1".into(), x1: 0.0, y1: 0.0, x2: w, y2: 0.0, height: h, thickness: t });
        }
        RoomShape::L => {
            design.walls.push(RoomWall { id: "w1".into(), x1: 0.0, y1: 0.0, x2: w, y2: 0.0, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w2".into(), x1: 0.0, y1: 0.0, x2: 0.0, y2: d, height: h, thickness: t });
        }
        RoomShape::Angled => {
            let ch = (w.min(d) * 0.26).round();
            design.walls.push(RoomWall { id: "w1".into(), x1: ch, y1: 0.0, x2: w, y2: 0.0, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w2".into(), x1: 0.0, y1: ch, x2: ch, y2: 0.0, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w3".into(), x1: 0.0, y1: ch, x2: 0.0, y2: d, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w4".into(), x1: w, y1: 0.0, x2: w, y2: d, height: h, thickness: t });
        }
        RoomShape::U => {
            design.walls.push(RoomWall { id: "w1".into(), x1: 0.0, y1: 0.0, x2: w, y2: 0.0, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w2".into(), x1: w, y1: 0.0, x2: w, y2: d, height: h, thickness: t });
            design.walls.push(RoomWall { id: "w3".into(), x1: 0.0, y1: 0.0, x2: 0.0, y2: d, height: h, thickness: t });
        }
    }

    // Default realistic kitchen MEP fixtures (window, gas pipe+valve, water valve, outlet, combi)
    if let Some(w_win) = design.walls.iter().find(|x| x.id == "w2").or_else(|| design.walls.first()) {
        let len = wall_length(w_win);
        design.fixtures.push(WallFixture {
            id: "fx_win_1".into(),
            wall_id: w_win.id.clone(),
            kind: WallFixtureKind::Window,
            name: tr("Mutfak Penceresi", "Kitchen Window").into(),
            offset_mm: ((len - 1300.0) * 0.5).max(300.0),
            elevation_mm: 950.0,
            width_mm: 1300.0_f32.min(len - 400.0).max(600.0),
            height_mm: 1250.0,
            depth_mm: 180.0,
            has_vertical_riser: false,
        });
    }
    if let Some(w1) = design.walls.first() {
        design.fixtures.push(WallFixture {
            id: "fx_water_1".into(),
            wall_id: w1.id.clone(),
            kind: WallFixtureKind::WaterValve,
            name: tr("Evye Su & Gider Çıkışı", "Sink Water & Drain Outlet").into(),
            offset_mm: 340.0,
            elevation_mm: 520.0,
            width_mm: 280.0,
            height_mm: 160.0,
            depth_mm: 85.0,
            has_vertical_riser: false,
        });
        design.fixtures.push(WallFixture {
            id: "fx_gas_1".into(),
            wall_id: w1.id.clone(),
            kind: WallFixtureKind::GasPipeValve,
            name: tr("Doğalgaz Borusu & Sarı Vana", "Gas Pipe & Yellow Shutoff Valve").into(),
            offset_mm: 1240.0,
            elevation_mm: 1120.0,
            width_mm: 120.0,
            height_mm: 220.0,
            depth_mm: 95.0,
            has_vertical_riser: true,
        });
        design.fixtures.push(WallFixture {
            id: "fx_el_1".into(),
            wall_id: w1.id.clone(),
            kind: WallFixtureKind::ElectricalOutlet,
            name: tr("Tezgah Üstü Priz", "Countertop Electrical Outlet").into(),
            offset_mm: 1520.0,
            elevation_mm: 1080.0,
            width_mm: 90.0,
            height_mm: 90.0,
            depth_mm: 40.0,
            has_vertical_riser: false,
        });
        if design.width >= 3000.0 {
            design.fixtures.push(WallFixture {
                id: "fx_combi_1".into(),
                wall_id: w1.id.clone(),
                kind: WallFixtureKind::CombiBoiler,
                name: tr("Yoğuşmalı Kombi", "Condensing Combi Boiler").into(),
                offset_mm: design.width - 620.0,
                elevation_mm: 1320.0,
                width_mm: 440.0,
                height_mm: 740.0,
                depth_mm: 320.0,
                has_vertical_riser: true,
            });
        }
    }
}

pub fn wall_length(w: &RoomWall) -> f32 {
    (w.x2 - w.x1).hypot(w.y2 - w.y1).max(1.0)
}

pub fn wall_geom_info(wall: &RoomWall, room_cx: f32, room_cz: f32) -> WallGeomInfo {
    let dx = wall.x2 - wall.x1;
    let dy = wall.y2 - wall.y1;
    let len = dx.hypot(dy).max(1.0);
    let tx = dx / len;
    let ty = dy / len;
    let mut nx = -ty;
    let mut ny = tx;
    let mx = (wall.x1 + wall.x2) * 0.5;
    let my = (wall.y1 + wall.y2) * 0.5;
    if (room_cx - mx) * nx + (room_cz - my) * ny < 0.0 {
        nx = -nx;
        ny = -ny;
    }
    let mut deg = nx.atan2(ny).to_degrees();
    while deg < 0.0 {
        deg += 360.0;
    }
    while deg >= 360.0 {
        deg -= 360.0;
    }
    // Canonical cabinet local +X direction for rotation_y = atan2(nx, ny):
    // cos(deg) = ny, sin(deg) = nx => local +X = (cos, -sin) = (ny, -nx).
    let cab_tx = ny;
    let cab_ty = -nx;
    let (cab_origin_x, cab_origin_y) = if tx * cab_tx + ty * cab_ty >= 0.0 {
        (wall.x1, wall.y1)
    } else {
        (wall.x2, wall.y2)
    };
    WallGeomInfo {
        length: len,
        tx,
        ty,
        nx,
        ny,
        rotation_y_deg: (deg * 10.0).round() / 10.0,
        cab_tx,
        cab_ty,
        cab_origin_x,
        cab_origin_y,
    }
}

fn polygon_signed_area_2d(pts: &[Point2D]) -> f32 {
    if pts.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0_f32;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum * 0.5
}

/// Computes the exact 2D room floor polygon matching `design.walls` in world `(x, z)` coordinates
/// (positive signed area in screen Y-down coordinates, same winding as `[(0,0), (w,0), (w,d), (0,d)]`).
pub fn compute_room_floor_polygon(design: &RoomDesign) -> Vec<Point2D> {
    let w = design.width.max(100.0);
    let d = design.depth.max(100.0);
    let fallback_rect = || {
        vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: w, y: 0.0 },
            Point2D { x: w, y: d },
            Point2D { x: 0.0, y: d },
        ]
    };

    if design.walls.len() < 2 {
        return fallback_rect();
    }

    // Fast path: if all walls are strictly orthogonal axis-aligned along outer [0..w] x [0..d], return exact rect
    let all_outer_rect = design.walls.iter().all(|wl| {
        let dx = (wl.x2 - wl.x1).abs();
        let dy = (wl.y2 - wl.y1).abs();
        let horiz = dy < 2.0 && (wl.y1.abs() < 2.0 || (wl.y1 - d).abs() < 2.0);
        let vert = dx < 2.0 && (wl.x1.abs() < 2.0 || (wl.x1 - w).abs() < 2.0);
        horiz || vert
    });
    if all_outer_rect && design.walls.len() <= 4 {
        return fallback_rect();
    }

    // 1. Snap/merge endpoints within 25mm (or at crossing wall-wall centerline intersections near endpoints)
    let mut segs: Vec<(Point2D, Point2D)> = design
        .walls
        .iter()
        .filter(|wl| wall_length(wl) > 5.0)
        .map(|wl| (Point2D { x: wl.x1, y: wl.y1 }, Point2D { x: wl.x2, y: wl.y2 }))
        .collect();
    if segs.len() < 2 {
        return fallback_rect();
    }

    let n_segs = segs.len();
    for i in 0..n_segs {
        for j in (i + 1)..n_segs {
            let (a0, a1) = segs[i];
            let (b0, b1) = segs[j];
            let la = (a1.x - a0.x).hypot(a1.y - a0.y).max(1.0);
            let lb = (b1.x - b0.x).hypot(b1.y - b0.y).max(1.0);
            let da = Point2D { x: (a1.x - a0.x) / la, y: (a1.y - a0.y) / la };
            let db = Point2D { x: (b1.x - b0.x) / lb, y: (b1.y - b0.y) / lb };
            if let Some((sa, sb, ipt)) = line_intersect_2d(a0, da, b0, db) {
                let near_a0 = sa.abs() <= 25.0;
                let near_a1 = (sa - la).abs() <= 25.0;
                let near_b0 = sb.abs() <= 25.0;
                let near_b1 = (sb - lb).abs() <= 25.0;
                if (near_a0 || near_a1) && (near_b0 || near_b1) {
                    if near_a0 { segs[i].0 = ipt; } else { segs[i].1 = ipt; }
                    if near_b0 { segs[j].0 = ipt; } else { segs[j].1 = ipt; }
                }
            }
        }
    }

    // 2. Build merged vertex graph
    let mut verts: Vec<Point2D> = Vec::new();
    let mut adj: Vec<Vec<usize>> = Vec::new();
    let find_or_add = |verts: &mut Vec<Point2D>, adj: &mut Vec<Vec<usize>>, pt: Point2D| -> usize {
        for (idx, v) in verts.iter().enumerate() {
            if (v.x - pt.x).hypot(v.y - pt.y) <= 25.0 {
                return idx;
            }
        }
        let idx = verts.len();
        verts.push(pt);
        adj.push(Vec::new());
        idx
    };

    for (p0, p1) in segs {
        let u = find_or_add(&mut verts, &mut adj, p0);
        let v = find_or_add(&mut verts, &mut adj, p1);
        if u == v {
            continue;
        }
        if !adj[u].contains(&v) {
            adj[u].push(v);
        }
        if !adj[v].contains(&u) {
            adj[v].push(u);
        }
    }
    if verts.len() < 3 {
        return fallback_rect();
    }

    // 3. Extract longest connected wall chain or closed cycle
    let mut visited = vec![false; verts.len()];
    let mut best_chain: Vec<usize> = Vec::new();
    let mut best_is_cycle = false;

    // Prefer starting from degree-1 endpoints (open perimeter chain like Angled/U/L)
    let degree1: Vec<usize> = (0..verts.len()).filter(|&i| adj[i].len() == 1).collect();
    for &start in &degree1 {
        if visited[start] {
            continue;
        }
        let mut chain = vec![start];
        visited[start] = true;
        let mut cur = start;
        loop {
            let next = adj[cur].iter().copied().find(|&nb| !visited[nb]);
            if let Some(nb) = next {
                visited[nb] = true;
                chain.push(nb);
                cur = nb;
            } else {
                break;
            }
        }
        if chain.len() > best_chain.len() {
            best_chain = chain;
            best_is_cycle = false;
        }
    }

    // Also check closed cycles (all vertices degree >= 2)
    for start in 0..verts.len() {
        if visited[start] || adj[start].is_empty() {
            continue;
        }
        let mut chain = vec![start];
        visited[start] = true;
        let mut cur = start;
        let mut is_cycle = false;
        loop {
            let next = adj[cur].iter().copied().find(|&nb| !visited[nb]);
            if let Some(nb) = next {
                visited[nb] = true;
                chain.push(nb);
                cur = nb;
            } else {
                if chain.len() >= 3 && adj[cur].contains(&start) {
                    is_cycle = true;
                }
                break;
            }
        }
        if chain.len() > best_chain.len() || (is_cycle && !best_is_cycle && chain.len() >= 3) {
            best_chain = chain;
            best_is_cycle = is_cycle;
        }
    }

    if best_chain.len() < 3 {
        return fallback_rect();
    }

    let mut poly: Vec<Point2D> = best_chain.iter().map(|&i| verts[i]).collect();

    // If open 2-wall corner (3 vertices: v0 - v1 - v2), complete the room opposite corner cleanly
    if !best_is_cycle && poly.len() == 3 {
        let v0 = poly[0];
        let v1 = poly[1];
        let v2 = poly[2];
        let opp = Point2D {
            x: (v0.x + v2.x - v1.x).clamp(0.0, w.max(v0.x.max(v2.x))),
            y: (v0.y + v2.y - v1.y).clamp(0.0, d.max(v0.y.max(v2.y))),
        };
        poly.push(opp);
    }

    // Deduplicate consecutive near-identical vertices
    let mut cleaned: Vec<Point2D> = Vec::with_capacity(poly.len());
    for pt in poly {
        if cleaned
            .last()
            .map(|prev| (prev.x - pt.x).hypot(prev.y - pt.y) > 1.0)
            .unwrap_or(true)
        {
            cleaned.push(pt);
        }
    }
    if cleaned.len() >= 2 {
        let first = cleaned[0];
        if let Some(last) = cleaned.last() {
            if (first.x - last.x).hypot(first.y - last.y) <= 1.0 {
                cleaned.pop();
            }
        }
    }
    if cleaned.len() < 3 {
        return fallback_rect();
    }

    let area = polygon_signed_area_2d(&cleaned);
    if area.abs() < 1000.0 {
        return fallback_rect();
    }
    if area < 0.0 {
        cleaned.reverse();
    }
    cleaned
}

/// Builds a clean multi-wall room whose primary inner corner (`w1`–`w2`) has the exact interior
/// angle `corner_angle_deg.clamp(45.0, 170.0)`, with realistic room bounds and valid MEP fixtures.
pub fn create_room_with_corner_angle(
    design: &mut RoomDesign,
    w: f32,
    d: f32,
    h: f32,
    corner_angle_deg: f32,
) {
    let ang = corner_angle_deg.clamp(45.0, 170.0);
    if (ang - 90.0).abs() < 0.5 {
        create_room_template(design, RoomShape::L, w, d, h);
        return;
    }
    if (ang - 135.0).abs() < 0.5 {
        create_room_template(design, RoomShape::Angled, w, d, h);
        return;
    }

    let t = 150.0;
    let w = w.max(2400.0);
    let d = d.max(2200.0);
    let h = h.max(2200.0);
    design.width = w;
    design.depth = d;
    design.height = h;
    design.walls.clear();
    design.fixtures.clear();

    let theta = ang.to_radians();
    let c = theta.cos();
    let s = theta.sin().max(1e-4);

    if ang > 90.0 {
        // Obtuse inner corner (e.g. 105°, 120°, 150°, 165°):
        // w1: (x0, 0) -> (w, 0), w2: (x0, 0) -> (0, y_b), w3: (0, y_b) -> (0, d), w4: (w, 0) -> (w, d)
        let abs_c = (-c).max(1e-4);
        let max_len_x = (w - 1400.0).max(600.0) / abs_c;
        let max_len_y = (d - 600.0).max(600.0) / s;
        let desired_len = (w.min(d) * 0.55).clamp(1100.0, 2200.0);
        let len_b = desired_len.min(max_len_x).min(max_len_y).max(600.0);
        let x0 = (len_b * abs_c).round().clamp(150.0, (w - 1200.0).max(200.0));
        // Recompute exact len_b from rounded x0 so angle(w1, w2) == ang to < 0.1°
        let exact_len_b = x0 / abs_c;
        let y_b = (exact_len_b * s).round().clamp(200.0, d - 200.0);
        // Recompute exact x0 from rounded y_b if clamped
        let x0_final = (y_b / s * abs_c).round().clamp(150.0, (w - 1000.0).max(200.0));

        design.walls.push(RoomWall {
            id: "w1".into(),
            x1: x0_final,
            y1: 0.0,
            x2: w,
            y2: 0.0,
            height: h,
            thickness: t,
        });
        design.walls.push(RoomWall {
            id: "w2".into(),
            x1: 0.0,
            y1: y_b,
            x2: x0_final,
            y2: 0.0,
            height: h,
            thickness: t,
        });
        design.walls.push(RoomWall {
            id: "w3".into(),
            x1: 0.0,
            y1: y_b,
            x2: 0.0,
            y2: d,
            height: h,
            thickness: t,
        });
        design.walls.push(RoomWall {
            id: "w4".into(),
            x1: w,
            y1: 0.0,
            x2: w,
            y2: d,
            height: h,
            thickness: t,
        });
    } else {
        // Acute inner corner (45°..89.5°, e.g. 60°, 75°):
        // w1: (0, 0) -> (w, 0), w2: (0, 0) -> (x_b, y_b), w3: (w, 0) -> (w, d)
        let max_len_y = d / s;
        let max_len_x = (w - 900.0).max(800.0) / c.max(1e-4);
        let len_b = max_len_y.min(max_len_x).max(1100.0);
        let x_b = (len_b * c).round();
        let y_b = (len_b * s).round().min(d);

        design.walls.push(RoomWall {
            id: "w1".into(),
            x1: 0.0,
            y1: 0.0,
            x2: w,
            y2: 0.0,
            height: h,
            thickness: t,
        });
        design.walls.push(RoomWall {
            id: "w2".into(),
            x1: 0.0,
            y1: 0.0,
            x2: x_b,
            y2: y_b,
            height: h,
            thickness: t,
        });
        design.walls.push(RoomWall {
            id: "w3".into(),
            x1: w,
            y1: 0.0,
            x2: w,
            y2: d,
            height: h,
            thickness: t,
        });
    }

    // Add valid MEP fixtures scaled safely to actual wall lengths
    if let Some(w1) = design.walls.first() {
        let len1 = wall_length(w1);
        if len1 >= 1200.0 {
            design.fixtures.push(WallFixture {
                id: "fx_water_1".into(),
                wall_id: w1.id.clone(),
                kind: WallFixtureKind::WaterValve,
                name: tr("Evye Su & Gider Çıkışı", "Sink Water & Drain Outlet").into(),
                offset_mm: (len1 * 0.28).clamp(250.0, (len1 - 400.0).max(250.0)).round(),
                elevation_mm: 520.0,
                width_mm: 280.0,
                height_mm: 160.0,
                depth_mm: 85.0,
                has_vertical_riser: false,
            });
            design.fixtures.push(WallFixture {
                id: "fx_el_1".into(),
                wall_id: w1.id.clone(),
                kind: WallFixtureKind::ElectricalOutlet,
                name: tr("Tezgah Üstü Priz", "Countertop Electrical Outlet").into(),
                offset_mm: (len1 * 0.62).clamp(400.0, (len1 - 200.0).max(400.0)).round(),
                elevation_mm: 1080.0,
                width_mm: 90.0,
                height_mm: 90.0,
                depth_mm: 40.0,
                has_vertical_riser: false,
            });
        }
    }
    if let Some(w_side) = design.walls.last() {
        let len_s = wall_length(w_side);
        if len_s >= 1400.0 {
            let win_w = 1200.0_f32.min(len_s - 400.0).max(600.0);
            design.fixtures.push(WallFixture {
                id: "fx_win_1".into(),
                wall_id: w_side.id.clone(),
                kind: WallFixtureKind::Window,
                name: tr("Mutfak Penceresi", "Kitchen Window").into(),
                offset_mm: ((len_s - win_w) * 0.5).max(200.0).round(),
                elevation_mm: 950.0,
                width_mm: win_w,
                height_mm: 1250.0,
                depth_mm: 180.0,
                has_vertical_riser: false,
            });
        }
    }
}

/// Edits a detected wall corner (`corner_id`) to achieve `new_angle_deg.clamp(45.0, 170.0)`
/// by keeping Wall A fixed, pivoting Wall B around their shared `centerline_pt` while preserving
/// Wall B's length, dragging any coincident endpoint of adjoining walls, normalizing non-negative
/// coordinates, and updating `design.width` / `design.depth`.
pub fn set_wall_corner_angle(design: &mut RoomDesign, corner_id: &str, new_angle_deg: f32) -> bool {
    let corners = detect_wall_corners(design);
    let Some(corner) = corners.into_iter().find(|c| c.id == corner_id) else {
        return false;
    };
    let Some(ia) = design.walls.iter().position(|w| w.id == corner.wall_a_id) else {
        return false;
    };
    let Some(ib) = design.walls.iter().position(|w| w.id == corner.wall_b_id) else {
        return false;
    };

    let target_deg = new_angle_deg.clamp(45.0, 170.0);
    let pivot = corner.centerline_pt;

    let wa = &design.walls[ia];
    let la = wall_length(wa);
    let txa = (wa.x2 - wa.x1) / la;
    let tya = (wa.y2 - wa.y1) / la;
    let mida = Point2D { x: (wa.x1 + wa.x2) * 0.5, y: (wa.y1 + wa.y2) * 0.5 };
    let sign_a = if (mida.x - pivot.x) * txa + (mida.y - pivot.y) * tya >= 0.0 { 1.0 } else { -1.0 };
    let ua = Point2D { x: txa * sign_a, y: tya * sign_a };

    let wb = &design.walls[ib];
    let lb = wall_length(wb);
    let txb = (wb.x2 - wb.x1) / lb;
    let tyb = (wb.y2 - wb.y1) / lb;
    let midb = Point2D { x: (wb.x1 + wb.x2) * 0.5, y: (wb.y1 + wb.y2) * 0.5 };
    let sign_b = if (midb.x - pivot.x) * txb + (midb.y - pivot.y) * tyb >= 0.0 { 1.0 } else { -1.0 };
    let ub_old = Point2D { x: txb * sign_b, y: tyb * sign_b };

    let cross = ua.x * ub_old.y - ua.y * ub_old.x;
    let rot_sign = if cross >= 0.0 { 1.0 } else { -1.0 };
    let rad = target_deg.to_radians() * rot_sign;
    let cs = rad.cos();
    let sn = rad.sin();
    let ub_new = Point2D {
        x: ua.x * cs - ua.y * sn,
        y: ua.x * sn + ua.y * cs,
    };

    let d1 = (wb.x1 - pivot.x).hypot(wb.y1 - pivot.y);
    let d2 = (wb.x2 - pivot.x).hypot(wb.y2 - pivot.y);
    let p1_is_near = d1 <= d2;
    let old_far = if p1_is_near {
        Point2D { x: wb.x2, y: wb.y2 }
    } else {
        Point2D { x: wb.x1, y: wb.y1 }
    };
    let new_far = Point2D {
        x: (pivot.x + ub_new.x * lb).round(),
        y: (pivot.y + ub_new.y * lb).round(),
    };

    if p1_is_near {
        design.walls[ib].x1 = pivot.x.round();
        design.walls[ib].y1 = pivot.y.round();
        design.walls[ib].x2 = new_far.x;
        design.walls[ib].y2 = new_far.y;
    } else {
        design.walls[ib].x2 = pivot.x.round();
        design.walls[ib].y2 = pivot.y.round();
        design.walls[ib].x1 = new_far.x;
        design.walls[ib].y1 = new_far.y;
    }

    // Drag any other wall endpoint that was coincident with Wall B's moved far endpoint
    for (k, wk) in design.walls.iter_mut().enumerate() {
        if k == ia || k == ib {
            continue;
        }
        if (wk.x1 - old_far.x).hypot(wk.y1 - old_far.y) <= 25.0 {
            wk.x1 = new_far.x;
            wk.y1 = new_far.y;
        }
        if (wk.x2 - old_far.x).hypot(wk.y2 - old_far.y) <= 25.0 {
            wk.x2 = new_far.x;
            wk.y2 = new_far.y;
        }
    }

    // Keep all wall coordinates non-negative by shifting room uniformly if needed
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    for wk in &design.walls {
        min_x = min_x.min(wk.x1).min(wk.x2);
        min_y = min_y.min(wk.y1).min(wk.y2);
        max_x = max_x.max(wk.x1).max(wk.x2);
        max_y = max_y.max(wk.y1).max(wk.y2);
    }
    let shift_x = if min_x < 0.0 { -min_x.floor() } else { 0.0 };
    let shift_y = if min_y < 0.0 { -min_y.floor() } else { 0.0 };
    if shift_x > 0.0 || shift_y > 0.0 {
        for wk in &mut design.walls {
            wk.x1 = (wk.x1 + shift_x).round();
            wk.y1 = (wk.y1 + shift_y).round();
            wk.x2 = (wk.x2 + shift_x).round();
            wk.y2 = (wk.y2 + shift_y).round();
        }
        for cab in &mut design.cabinets {
            cab.x = (cab.x + shift_x).round();
            cab.z = (cab.z + shift_y).round();
        }
        for st in &mut design.structures {
            st.x = (st.x + shift_x).round();
            st.z = (st.z + shift_y).round();
        }
        max_x += shift_x;
        max_y += shift_y;
    }

    design.width = max_x.max(1800.0).round();
    design.depth = max_y.max(1800.0).round();
    true
}

fn line_intersect_2d(
    p1: Point2D,
    d1: Point2D,
    p2: Point2D,
    d2: Point2D,
) -> Option<(f32, f32, Point2D)> {
    let det = d1.x * d2.y - d1.y * d2.x;
    if det.abs() < 0.05 {
        return None;
    }
    let rx = p2.x - p1.x;
    let ry = p2.y - p1.y;
    let s = (rx * d2.y - ry * d2.x) / det;
    let u = (rx * d1.y - ry * d1.x) / det;
    Some((
        s,
        u,
        Point2D {
            x: p1.x + s * d1.x,
            y: p1.y + s * d1.y,
        },
    ))
}

/// Detects all wall-to-wall corners (inner L-corners, angled corners, T-junctions)
/// and computes each corner's exact inner plaster intersection point and L-corner cabinet orientation.
pub fn detect_wall_corners(design: &RoomDesign) -> Vec<WallCorner> {
    let mut corners = Vec::new();
    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    let n = design.walls.len();
    for i in 0..n {
        for j in (i + 1)..n {
            let wi = &design.walls[i];
            let wj = &design.walls[j];
            let ii = wall_geom_info(wi, rcx, rcz);
            let ij = wall_geom_info(wj, rcx, rcz);

            let Some((sc, uc, c_pt)) = line_intersect_2d(
                Point2D { x: wi.x1, y: wi.y1 },
                Point2D { x: ii.tx, y: ii.ty },
                Point2D { x: wj.x1, y: wj.y1 },
                Point2D { x: ij.tx, y: ij.ty },
            ) else {
                continue;
            };

            let tol = (wi.thickness.max(wj.thickness) * 1.25).max(180.0);
            if sc < -tol || sc > ii.length + tol || uc < -tol || uc > ij.length + tol {
                continue;
            }

            // Inner face lines (shifted along inward normal by half wall thickness)
            let pi_in = Point2D {
                x: wi.x1 + ii.nx * (wi.thickness * 0.5),
                y: wi.y1 + ii.ny * (wi.thickness * 0.5),
            };
            let pj_in = Point2D {
                x: wj.x1 + ij.nx * (wj.thickness * 0.5),
                y: wj.y1 + ij.ny * (wj.thickness * 0.5),
            };
            let Some((_si, _ui, inner_pt)) = line_intersect_2d(
                pi_in,
                Point2D { x: ii.tx, y: ii.ty },
                pj_in,
                Point2D { x: ij.tx, y: ij.ty },
            ) else {
                continue;
            };

            // Unit direction vectors going AWAY from corner along each wall toward wall midpoint
            let mid_i = Point2D { x: (wi.x1 + wi.x2) * 0.5, y: (wi.y1 + wi.y2) * 0.5 };
            let mid_j = Point2D { x: (wj.x1 + wj.x2) * 0.5, y: (wj.y1 + wj.y2) * 0.5 };
            let sign_i = if (mid_i.x - c_pt.x) * ii.tx + (mid_i.y - c_pt.y) * ii.ty >= 0.0 { 1.0 } else { -1.0 };
            let sign_j = if (mid_j.x - c_pt.x) * ij.tx + (mid_j.y - c_pt.y) * ij.ty >= 0.0 { 1.0 } else { -1.0 };
            let ui = Point2D { x: ii.tx * sign_i, y: ii.ty * sign_i };
            let uj = Point2D { x: ij.tx * sign_j, y: ij.ty * sign_j };

            let dot_u = (ui.x * uj.x + ui.y * uj.y).clamp(-1.0, 1.0);
            let angle_deg = dot_u.acos().to_degrees();
            let is_inner_corner = angle_deg >= 35.0
                && angle_deg <= 176.0
                && (ii.nx * uj.x + ii.ny * uj.y) > 0.03
                && (ij.nx * ui.x + ij.ny * ui.y) > 0.03;

            // Order (arm_a, arm_b) so cross(arm_a, arm_b) > 0, matching cabinet local (+X, +Z) right-hand basis
            let cross = ui.x * uj.y - ui.y * uj.x;
            let (arm_a_dir, arm_b_dir) = if cross >= 0.0 { (ui, uj) } else { (uj, ui) };
            let mut rot = (-arm_a_dir.y).atan2(arm_a_dir.x).to_degrees();
            while rot < 0.0 {
                rot += 360.0;
            }
            while rot >= 360.0 {
                rot -= 360.0;
            }

            corners.push(WallCorner {
                id: format!("corner_{}_{}", wi.id, wj.id),
                wall_a_id: wi.id.clone(),
                wall_b_id: wj.id.clone(),
                centerline_pt: c_pt,
                inner_pt,
                angle_deg: (angle_deg * 10.0).round() / 10.0,
                is_inner_corner,
                corner_rotation_y: (rot * 10.0).round() / 10.0,
                arm_a_dir,
                arm_b_dir,
            });
        }
    }
    corners
}

/// Computes the usable inner span `[t_min, t_max]` along a wall's canonical cabinet axis
/// (`cab_origin`, `cab_tx`, `cab_ty`), trimmed by any intersecting inner corner walls so cabinets
/// stop flush at perpendicular walls instead of clipping into them.
pub fn wall_inner_span(wall: &RoomWall, info: &WallGeomInfo, corners: &[WallCorner]) -> (f32, f32) {
    let mut t_min = 0.0_f32;
    let mut t_max = info.length;
    for c in corners {
        if !c.is_inner_corner {
            continue;
        }
        if c.wall_a_id != wall.id && c.wall_b_id != wall.id {
            continue;
        }
        let tc = (c.inner_pt.x - info.cab_origin_x) * info.cab_tx
            + (c.inner_pt.y - info.cab_origin_y) * info.cab_ty;
        if tc < info.length * 0.45 {
            t_min = t_min.max(tc.clamp(0.0, info.length * 0.45));
        } else if tc > info.length * 0.55 {
            t_max = t_max.min(tc.clamp(info.length * 0.55, info.length));
        }
    }
    if t_max < t_min {
        (0.0, info.length)
    } else {
        (t_min, t_max)
    }
}

/// Returns whether a detected inner corner already has a cabinet occupying it at the given elevation tier.
pub fn is_corner_occupied(corner: &WallCorner, design: &RoomDesign, is_wall_hung: bool) -> bool {
    let y_check = if is_wall_hung { 1500.0 } else { 300.0 };
    let bx = corner.arm_a_dir.x + corner.arm_b_dir.x;
    let by = corner.arm_a_dir.y + corner.arm_b_dir.y;
    let blen = bx.hypot(by).max(1e-3);
    let probe = Point2D {
        x: corner.inner_pt.x + (bx / blen) * 220.0,
        y: corner.inner_pt.y + (by / blen) * 220.0,
    };
    for c in &design.cabinets {
        if y_check < c.y - 20.0 || y_check > c.y + c.height + 20.0 {
            continue;
        }
        let bb = cabinet_world_aabb(c);
        if probe.x >= bb.min_x - 30.0
            && probe.x <= bb.max_x + 30.0
            && probe.y >= bb.min_z - 30.0
            && probe.y <= bb.max_z + 30.0
        {
            return true;
        }
    }
    false
}

/// Finds the best unoccupied inner wall corner (`45°..=175°`) for placing a corner cabinet from the catalog.
pub fn find_available_corner(design: &RoomDesign, is_wall_hung: bool) -> Option<WallCorner> {
    let corners = detect_wall_corners(design);
    corners
        .iter()
        .find(|c| {
            c.is_inner_corner
                && (45.0..=175.0).contains(&c.angle_deg)
                && !is_corner_occupied(c, design, is_wall_hung)
        })
        .cloned()
        .or_else(|| {
            corners
                .into_iter()
                .find(|c| c.is_inner_corner && (45.0..=175.0).contains(&c.angle_deg))
        })
}

pub fn cabinet_end_panel_thicknesses(cab: &CabinetModule) -> (f32, f32) {
    if cab.category.is_l_corner() {
        return (0.0, 0.0);
    }
    let wood_t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let map = |mode: EndPanelMode| match mode {
        EndPanelMode::None => 0.0,
        EndPanelMode::GlassSide => 6.0,
        EndPanelMode::FrontMatch | EndPanelMode::FullToFloor | EndPanelMode::ShakerMatch => wood_t,
    };
    (map(cab.left_end_panel), map(cab.right_end_panel))
}

pub fn cabinet_world_corners(cab: &CabinetModule) -> Vec<Point2D> {
    let rad = cab.rotation_y.to_radians();
    let c = rad.cos();
    let s = rad.sin();
    let xform = |p: Point2D| Point2D {
        x: cab.x + p.x * c + p.y * s,
        y: cab.z - p.x * s + p.y * c,
    };
    if cab.category.is_l_corner() {
        return corner_local_geometry(cab)
            .footprint_poly
            .into_iter()
            .map(xform)
            .collect();
    }
    let (lep, rep) = cabinet_end_panel_thicknesses(cab);
    let back_ext = if cab.category == CabinetCategory::Island {
        let bt = if cab.board_thickness > 4.0 {
            cab.board_thickness
        } else {
            18.0
        };
        cab.bar_overhang_mm.max(bt)
    } else {
        0.0
    };
    vec![
        xform(Point2D { x: -lep, y: -back_ext }),
        xform(Point2D { x: cab.width + rep, y: -back_ext }),
        xform(Point2D { x: cab.width + rep, y: cab.depth }),
        xform(Point2D { x: -lep, y: cab.depth }),
    ]
}

pub fn cabinet_world_aabb(cab: &CabinetModule) -> Aabb3D {
    let cs = cabinet_world_corners(cab);
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_z = f32::MAX;
    let mut max_z = f32::MIN;
    for c in cs {
        min_x = min_x.min(c.x);
        max_x = max_x.max(c.x);
        min_z = min_z.min(c.y);
        max_z = max_z.max(c.y);
    }
    Aabb3D {
        min_x,
        max_x,
        min_y: cab.y,
        max_y: cab.y + cab.height,
        min_z,
        max_z,
    }
}

pub fn wall_fixture_world_box(fx: &WallFixture, wall: &RoomWall, room_cx: f32, room_cz: f32) -> FixtureWorldBox {
    let info = wall_geom_info(wall, room_cx, room_cz);
    let t_center = (fx.offset_mm + fx.width_mm * 0.5).clamp(fx.width_mm * 0.5, (info.length - fx.width_mm * 0.5).max(fx.width_mm * 0.5));
    let protrude = if matches!(fx.kind, WallFixtureKind::Window | WallFixtureKind::Door) {
        0.0
    } else {
        wall.thickness * 0.5 + fx.depth_mm * 0.5
    };
    let cx = wall.x1 + info.tx * t_center + info.nx * protrude;
    let cz = wall.y1 + info.ty * t_center + info.ny * protrude;
    let cy = fx.elevation_mm + fx.height_mm * 0.5;
    let d_eff = if matches!(fx.kind, WallFixtureKind::Window | WallFixtureKind::Door) {
        wall.thickness + 16.0
    } else {
        fx.depth_mm
    };
    let rot_q = ((info.rotation_y_deg / 90.0).round() as i32).rem_euclid(4);
    let (sx, sz) = if rot_q % 2 == 1 { (d_eff, fx.width_mm) } else { (fx.width_mm, d_eff) };
    let aabb = Aabb3D::from_center_size([cx, cy, cz], [sx, fx.height_mm, sz]);
    FixtureWorldBox {
        center: [cx, cy, cz],
        size: [fx.width_mm, fx.height_mm, d_eff],
        rotation_y_deg: info.rotation_y_deg,
        aabb,
        wall_normal: [info.nx, info.ny],
        wall_tangent: [info.tx, info.ty],
    }
}

/// Resolves cabinet placement with:
/// 1. Inner wall-corner magnetic snap for L-Corner cabinets (`CornerLBase` / `CornerLWall`)
/// 2. Magnetic wall snap along canonical wall axis + inner corner span trimming (never clips into perpendicular walls!)
/// 3. Wall-tangent adjacent cabinet edge snap (0mm, works at ALL wall angles and against corner cabinets!)
/// 4. Solid 3D AABB collision resolution (slides cleanly along snapped wall first, cabinets NEVER pass through each other!)
/// 5. Utility fixture overlap warnings (gas valve, water valve, outlet, window)
pub fn resolve_cabinet_placement(
    cab: &CabinetModule,
    design: &RoomDesign,
    snap_threshold_mm: f32,
) -> PlacementResolution {
    let mut res = PlacementResolution {
        x: cab.x,
        y: cab.y.max(0.0).min((design.height - cab.height).max(0.0)),
        z: cab.z,
        rotation_y: cab.rotation_y,
        ..Default::default()
    };

    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    let corners = detect_wall_corners(design);
    let is_l_corner = cab.category.is_l_corner();
    let is_island = cab.category == CabinetCategory::Island;
    let (lep, rep) = cabinet_end_panel_thicknesses(cab);
    let total_w = cab.width + lep + rep;

    let clamp_to_room = |x: &mut f32, z: &mut f32, rot_y: f32| {
        if is_island {
            let mut probe = cab.clone();
            probe.x = *x;
            probe.z = *z;
            probe.rotation_y = rot_y;
            let bb = cabinet_world_aabb(&probe);
            if bb.min_x < 0.0 {
                *x -= bb.min_x;
            }
            if bb.max_x > design.width {
                *x -= bb.max_x - design.width;
            }
            if bb.min_z < 0.0 {
                *z -= bb.min_z;
            }
            if bb.max_z > design.depth {
                *z -= bb.max_z - design.depth;
            }
            *x = x.round();
            *z = z.round();
        } else {
            *x = x.clamp(0.0, design.width.max(0.0));
            *z = z.clamp(0.0, design.depth.max(0.0));
        }
    };

    let init_bb = cabinet_world_aabb(cab);
    let cab_cx = (init_bb.min_x + init_bb.max_x) * 0.5;
    let cab_cz = (init_bb.min_z + init_bb.max_z) * 0.5;

    // 1A. Corner-cabinet magnetic snap to ANY detected inner wall corner (45°..=175°)
    if is_l_corner {
        let corner_thresh = (snap_threshold_mm * 2.5).max(340.0);
        let mut best_d = corner_thresh;
        let mut best_corner: Option<&WallCorner> = None;
        for c in &corners {
            if !c.is_inner_corner || !(45.0..=175.0).contains(&c.angle_deg) {
                continue;
            }
            let d_origin = (res.x - c.inner_pt.x).hypot(res.z - c.inner_pt.y);
            // Distance from corner inner point to cabinet AABB
            let dx_bb = (c.inner_pt.x - init_bb.max_x).max(init_bb.min_x - c.inner_pt.x).max(0.0);
            let dz_bb = (c.inner_pt.y - init_bb.max_z).max(init_bb.min_z - c.inner_pt.y).max(0.0);
            let d_bb = dx_bb.hypot(dz_bb);
            let eff_d = d_origin.min(d_bb + 40.0);
            if eff_d < best_d {
                best_d = eff_d;
                best_corner = Some(c);
            }
        }
        if let Some(c) = best_corner {
            res.x = c.inner_pt.x.round();
            res.z = c.inner_pt.y.round();
            res.rotation_y = c.corner_rotation_y;
            res.snapped_corner_id = Some(c.id.clone());
            res.snapped_corner_angle_deg = Some(c.angle_deg);
        }
    }

    // 1B. Magnetic wall snap (with canonical wall axis, inner corner span trimming & end-panel envelope)
    // Skip magnetic wall snapping for free-standing Island cabinets!
    // Context: (wall_id, info, t_min, t_max, half_thick, orig_ct)
    let mut snapped_wall_ctx: Option<(String, WallGeomInfo, f32, f32, f32, f32)> = None;
    if !is_island && res.snapped_corner_id.is_none() && snap_threshold_mm > 0.0 {
        let mut best_score = snap_threshold_mm + 60.0;
        let mut best_wall: Option<(&RoomWall, WallGeomInfo, f32, f32, f32)> = None;
        for w in &design.walls {
            let info = wall_geom_info(w, rcx, rcz);
            let (t_min, t_max) = wall_inner_span(w, &info, &corners);
            let px = cab_cx - info.cab_origin_x;
            let pz = cab_cz - info.cab_origin_y;
            let proj_center = px * info.cab_tx + pz * info.cab_ty;
            if proj_center < t_min - total_w * 0.5 || proj_center > t_max + total_w * 0.5 {
                continue;
            }
            let perp_center = px * info.nx + pz * info.ny;
            let rdiff = ((cab.rotation_y - info.rotation_y_deg + 540.0) % 360.0 - 180.0).abs();
            let aligned = rdiff <= 45.0;
            // Distance from cabinet's back face to wall's inner face
            let back_offset = if aligned {
                cab.depth * 0.5
            } else {
                total_w.min(cab.depth) * 0.5
            };
            let inner_dist = (perp_center - back_offset - w.thickness * 0.5).abs();
            if inner_dist < snap_threshold_mm {
                let score = inner_dist + if aligned { 0.0 } else { 45.0 };
                if score < best_score {
                    best_score = score;
                    best_wall = Some((w, info, proj_center, t_min, t_max));
                }
            }
        }
        if let Some((w, info, proj_center, t_min, t_max)) = best_wall {
            let min_start = t_min + lep;
            let max_start = (t_max - cab.width - rep).max(min_start);
            let ct = (proj_center - (cab.width + rep - lep) * 0.5).clamp(min_start, max_start);
            res.x = (info.cab_origin_x + info.cab_tx * ct + info.nx * (w.thickness * 0.5)).round();
            res.z = (info.cab_origin_y + info.cab_ty * ct + info.ny * (w.thickness * 0.5)).round();
            res.rotation_y = info.rotation_y_deg;
            res.snapped_wall_id = Some(w.id.clone());
            snapped_wall_ctx = Some((w.id.clone(), info, t_min, t_max, w.thickness * 0.5, ct));
        }
    }

    // 2. Adjacent cabinet edge snap (works on ALL wall angles & against perpendicular/corner cabinets!)
    let mut cand = cab.clone();
    cand.x = res.x;
    cand.y = res.y;
    cand.z = res.z;
    cand.rotation_y = res.rotation_y;

    if let Some((_, info, t_min, t_max, half_t, _)) = snapped_wall_ctx.as_ref().map(|(_, i, a, b, h, c)| ((), *i, *a, *b, *h, *c)) {
        let ct0 = (res.x - info.cab_origin_x) * info.cab_tx + (res.z - info.cab_origin_y) * info.cab_ty;
        let my_t0 = ct0 - lep;
        let my_t1 = ct0 + cab.width + rep;
        let min_start = t_min + lep;
        let max_start = (t_max - cab.width - rep).max(min_start);
        let mut best_dt = 75.0_f32;
        let mut snap_dt = 0.0_f32;
        let mut snap_id: Option<String> = None;

        for other in &design.cabinets {
            if other.id == cab.id {
                continue;
            }
            if is_island && other.category != CabinetCategory::Island {
                continue;
            }
            if other.y + other.height <= res.y + 10.0 || other.y >= res.y + cab.height - 10.0 {
                continue;
            }
            let ocs = cabinet_world_corners(other);
            let mut o_tmin = f32::MAX;
            let mut o_tmax = f32::MIN;
            let mut o_pmin = f32::MAX;
            let mut o_pmax = f32::MIN;
            for pt in ocs {
                let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
                let p = (pt.x - info.cab_origin_x) * info.nx + (pt.y - info.cab_origin_y) * info.ny - half_t;
                o_tmin = o_tmin.min(t);
                o_tmax = o_tmax.max(t);
                o_pmin = o_pmin.min(p);
                o_pmax = o_pmax.max(p);
            }
            // Must overlap our depth band along this wall
            if o_pmax < 20.0 || o_pmin > cab.depth - 20.0 {
                continue;
            }
            let d1 = o_tmax - my_t0;
            if d1.abs() < best_dt.abs() {
                best_dt = d1;
                snap_dt = d1;
                snap_id = Some(other.id.clone());
            }
            let d2 = o_tmin - my_t1;
            if d2.abs() < best_dt.abs() {
                best_dt = d2;
                snap_dt = d2;
                snap_id = Some(other.id.clone());
            }
        }

        // If removing an end panel leaves a small gap (<= 28mm) from t_min or t_max, pull flush back to wall corner!
        let gap_left = my_t0 - t_min;
        let gap_right = t_max - my_t1;
        let mut pulled_to_corner = false;
        if gap_left > 0.5 && gap_left <= 28.0 && (snap_id.is_none() || gap_left < best_dt.abs()) {
            snap_dt = -gap_left;
            snap_id = None;
            pulled_to_corner = true;
        } else if gap_right > 0.5 && gap_right <= 28.0 && (snap_id.is_none() || gap_right < best_dt.abs()) {
            snap_dt = gap_right;
            snap_id = None;
            pulled_to_corner = true;
        }

        if snap_id.is_some() || pulled_to_corner {
            let new_t = (ct0 + snap_dt).clamp(min_start, max_start);
            res.x = (info.cab_origin_x + info.cab_tx * new_t + info.nx * half_t).round();
            res.z = (info.cab_origin_y + info.cab_ty * new_t + info.ny * half_t).round();
            if let Some(sid) = snap_id {
                res.snapped_cabinet_id = Some(sid);
            }
        }
    } else if res.snapped_corner_id.is_none() {
        let cand_bb = cabinet_world_aabb(&cand);
        let mut best_delta = 70.0_f32;
        let mut best_dx = 0.0_f32;
        let mut best_dz = 0.0_f32;
        for other in &design.cabinets {
            if other.id == cab.id {
                continue;
            }
            if is_island && other.category != CabinetCategory::Island {
                continue;
            }
            let rdiff = ((other.rotation_y - res.rotation_y + 540.0) % 360.0 - 180.0).abs();
            if rdiff > 10.0 {
                continue;
            }
            if other.y + other.height <= res.y + 10.0 || other.y >= res.y + cab.height - 10.0 {
                continue;
            }
            let obb = cabinet_world_aabb(other);
            if (obb.min_z - cand_bb.min_z).abs() < 120.0 {
                let d1 = obb.max_x - cand_bb.min_x;
                if d1.abs() < best_delta.abs() {
                    best_delta = d1;
                    best_dx = d1;
                    best_dz = obb.min_z - cand_bb.min_z;
                    res.snapped_cabinet_id = Some(other.id.clone());
                }
                let d2 = obb.min_x - cand_bb.max_x;
                if d2.abs() < best_delta.abs() {
                    best_delta = d2;
                    best_dx = d2;
                    best_dz = obb.min_z - cand_bb.min_z;
                    res.snapped_cabinet_id = Some(other.id.clone());
                }
            }
        }
        if res.snapped_cabinet_id.is_some() {
            res.x = (res.x + best_dx).round();
            res.z = (res.z + best_dz).round();
        }
    }

    // 3. Solid 3D Collision Resolution (10 iterations along wall + fallback clash-free slot search!)
    if design.collision_enabled {
        let mut obstacles: Vec<(String, Aabb3D, Option<f32>)> = design
            .cabinets
            .iter()
            .filter(|o| o.id != cab.id)
            .map(|o| (o.name.clone(), cabinet_world_aabb(o), Some(o.rotation_y)))
            .collect();

        if !cab.auto_notch || is_island {
            for st in &design.structures {
                if st.struct_type == StructureType::Column {
                    obstacles.push((
                        st.name.clone(),
                        Aabb3D {
                            min_x: st.x,
                            max_x: st.x + st.width,
                            min_y: st.y,
                            max_y: st.y + st.height,
                            min_z: st.z,
                            max_z: st.z + st.depth,
                        },
                        None,
                    ));
                }
            }
        }

        for _iter in 0..10 {
            cand.x = res.x;
            cand.y = res.y;
            cand.z = res.z;
            cand.rotation_y = res.rotation_y;
            let mut my_bb = cabinet_world_aabb(&cand);
            let mut pushed = false;

            for (obs_name, obb, obs_rot) in &obstacles {
                if !my_bb.intersects(obb, 1.5) {
                    continue;
                }
                if !res.collided_with.contains(obs_name) {
                    res.collided_with.push(obs_name.clone());
                }
                if let Some(orot) = *obs_rot {
                    let rdiff = ((orot - res.rotation_y + 540.0) % 360.0 - 180.0).abs();
                    if rdiff > 45.0 && res.corner_hint.is_none() {
                        res.corner_hint = Some(
                            tr(
                                "Köşe teması algılandı — bu köşeye L-Köşe dolap ekleyebilirsiniz.",
                                "Corner contact detected — you can place an L-Corner cabinet in this corner.",
                            )
                            .into(),
                        );
                    }
                }

                // Prefer sliding along snapped wall tangent when snapped to a wall
                let prev_x = res.x;
                let prev_z = res.z;
                if let Some((_, info, t_min, t_max, half_t, _)) = snapped_wall_ctx.as_ref().map(|(_, i, a, b, h, c)| ((), *i, *a, *b, *h, *c)) {
                    let obs_pts = [
                        Point2D { x: obb.min_x, y: obb.min_z },
                        Point2D { x: obb.max_x, y: obb.min_z },
                        Point2D { x: obb.max_x, y: obb.max_z },
                        Point2D { x: obb.min_x, y: obb.max_z },
                    ];
                    let mut o_tmin = f32::MAX;
                    let mut o_tmax = f32::MIN;
                    for pt in obs_pts {
                        let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
                        o_tmin = o_tmin.min(t);
                        o_tmax = o_tmax.max(t);
                    }
                    let ct_cur = (res.x - info.cab_origin_x) * info.cab_tx + (res.z - info.cab_origin_y) * info.cab_ty;
                    let my_t0 = ct_cur - lep;
                    let my_t1 = ct_cur + cab.width + rep;
                    let push_neg = o_tmin - my_t1; // slide toward t_min
                    let push_pos = o_tmax - my_t0; // slide toward t_max
                    let min_start = t_min + lep;
                    let max_start = (t_max - cab.width - rep).max(min_start);
                    let cand_neg = ct_cur + push_neg;
                    let cand_pos = ct_cur + push_pos;
                    let neg_ok = cand_neg >= min_start - 2.0 && cand_neg <= max_start + 2.0;
                    let pos_ok = cand_pos >= min_start - 2.0 && cand_pos <= max_start + 2.0;
                    let chosen_t = match (neg_ok, pos_ok) {
                        (true, true) => {
                            if push_neg.abs() <= push_pos.abs() { cand_neg } else { cand_pos }
                        }
                        (true, false) => cand_neg,
                        (false, true) => cand_pos,
                        (false, false) => ct_cur,
                    };
                    if neg_ok || pos_ok {
                        let clamped_t = chosen_t.clamp(min_start, max_start);
                        res.x = (info.cab_origin_x + info.cab_tx * clamped_t + info.nx * half_t).round();
                        res.z = (info.cab_origin_y + info.cab_ty * clamped_t + info.ny * half_t).round();
                    }
                } else {
                    let push_left = obb.min_x - my_bb.max_x;
                    let push_right = obb.max_x - my_bb.min_x;
                    let dx = if push_left.abs() < push_right.abs() { push_left } else { push_right };

                    let push_back = obb.min_z - my_bb.max_z;
                    let push_fwd = obb.max_z - my_bb.min_z;
                    let dz = if push_back.abs() < push_fwd.abs() { push_back } else { push_fwd };

                    if dx.abs() <= dz.abs() {
                        res.x = (res.x + dx).round();
                    } else {
                        res.z = (res.z + dz).round();
                    }
                }

                if (res.x - prev_x).abs() > 0.5 || (res.z - prev_z).abs() > 0.5 {
                    cand.x = res.x;
                    cand.z = res.z;
                    my_bb = cabinet_world_aabb(&cand);
                    pushed = true;
                }
            }
            if !pushed {
                break;
            }
        }

        // Clamp inside room floor extents before verifying collision-free status
        clamp_to_room(&mut res.x, &mut res.z, res.rotation_y);
        cand.x = res.x;
        cand.y = res.y;
        cand.z = res.z;
        cand.rotation_y = res.rotation_y;

        let is_free = |probe: &CabinetModule| -> bool {
            let bb = cabinet_world_aabb(probe);
            !obstacles.iter().any(|(_, obb, _)| bb.intersects(obb, 1.5))
        };

        // Fallback Clash-Free Slot Search: if still colliding after iterative push,
        // scan snapped wall -> other walls -> open floor for the closest 100% non-overlapping slot!
        if !is_free(&cand) {
            let mut found_slot = false;

            let build_wall_candidates = |info: &WallGeomInfo, min_s: f32, max_s: f32| -> Vec<f32> {
                let mut ts = Vec::new();
                if max_s < min_s - 0.5 {
                    return ts;
                }
                let mut t = min_s;
                while t <= max_s + 0.1 {
                    ts.push(t.min(max_s));
                    t += 25.0;
                }
                ts.push(max_s);
                for (_, obb, _) in &obstacles {
                    let obs_pts = [
                        Point2D { x: obb.min_x, y: obb.min_z },
                        Point2D { x: obb.max_x, y: obb.min_z },
                        Point2D { x: obb.max_x, y: obb.max_z },
                        Point2D { x: obb.min_x, y: obb.max_z },
                    ];
                    let mut o_tmin = f32::MAX;
                    let mut o_tmax = f32::MIN;
                    for pt in obs_pts {
                        let p = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
                        o_tmin = o_tmin.min(p);
                        o_tmax = o_tmax.max(p);
                    }
                    let c_left = o_tmin - cab.width - rep;
                    if c_left >= min_s - 1.0 && c_left <= max_s + 1.0 {
                        ts.push(c_left.clamp(min_s, max_s));
                    }
                    let c_right = o_tmax + lep;
                    if c_right >= min_s - 1.0 && c_right <= max_s + 1.0 {
                        ts.push(c_right.clamp(min_s, max_s));
                    }
                }
                ts
            };

            // 3A. Scan snapped wall in 25mm steps (+ exact obstacle edges), nearest to original ct
            if let Some((_, info, t_min, t_max, half_t, orig_ct)) = snapped_wall_ctx.as_ref().map(|(_, i, a, b, h, c)| ((), *i, *a, *b, *h, *c)) {
                if t_max - t_min >= total_w - 2.0 {
                    let min_s = t_min + lep;
                    let max_s = (t_max - cab.width - rep).max(min_s);
                    let mut ts = build_wall_candidates(&info, min_s, max_s);
                    ts.sort_by(|a, b| (a - orig_ct).abs().total_cmp(&(b - orig_ct).abs()));
                    for t in ts {
                        let mut probe = cand.clone();
                        probe.x = (info.cab_origin_x + info.cab_tx * t + info.nx * half_t).round();
                        probe.z = (info.cab_origin_y + info.cab_ty * t + info.ny * half_t).round();
                        probe.rotation_y = info.rotation_y_deg;
                        if probe.x >= -0.5
                            && probe.x <= design.width + 0.5
                            && probe.z >= -0.5
                            && probe.z <= design.depth + 0.5
                            && is_free(&probe)
                        {
                            res.x = probe.x.clamp(0.0, design.width.max(0.0));
                            res.z = probe.z.clamp(0.0, design.depth.max(0.0));
                            res.rotation_y = probe.rotation_y;
                            found_slot = true;
                            break;
                        }
                    }
                }
            }

            // 3B. Scan other walls in 25mm steps, picking closest non-overlapping position
            if !found_slot && !is_l_corner && !is_island {
                let skip_wid = snapped_wall_ctx.as_ref().map(|x| x.0.as_str());
                let mut best_other: Option<(f32, f32, f32, f32, String)> = None;
                for w in &design.walls {
                    if skip_wid == Some(w.id.as_str()) {
                        continue;
                    }
                    let info = wall_geom_info(w, rcx, rcz);
                    let (wt_min, wt_max) = wall_inner_span(w, &info, &corners);
                    if wt_max - wt_min < total_w - 2.0 {
                        continue;
                    }
                    let half_t = w.thickness * 0.5;
                    let min_s = wt_min + lep;
                    let max_s = (wt_max - cab.width - rep).max(min_s);
                    for t in build_wall_candidates(&info, min_s, max_s) {
                        let mut probe = cand.clone();
                        probe.x = (info.cab_origin_x + info.cab_tx * t + info.nx * half_t).round();
                        probe.z = (info.cab_origin_y + info.cab_ty * t + info.ny * half_t).round();
                        probe.rotation_y = info.rotation_y_deg;
                        if probe.x < -0.5
                            || probe.x > design.width + 0.5
                            || probe.z < -0.5
                            || probe.z > design.depth + 0.5
                        {
                            continue;
                        }
                        if is_free(&probe) {
                            let d = (probe.x - cab.x).hypot(probe.z - cab.z);
                            if best_other.as_ref().map(|b| d < b.0).unwrap_or(true) {
                                best_other = Some((d, probe.x, probe.z, probe.rotation_y, w.id.clone()));
                            }
                        }
                    }
                }
                if let Some((_, nx, nz, nrot, wid)) = best_other {
                    res.x = nx.clamp(0.0, design.width.max(0.0));
                    res.z = nz.clamp(0.0, design.depth.max(0.0));
                    res.rotation_y = nrot;
                    res.snapped_wall_id = Some(wid);
                    found_slot = true;
                }
            }

            // 3C. Scan open floor grid in 50mm steps if all walls are blocked
            if !found_slot {
                let mut best_floor: Option<(f32, f32, f32, f32)> = None;
                let probe_rot = if is_island { res.rotation_y } else { 0.0 };
                let fx_min = if is_island { 0.0 } else { lep.max(0.0) };
                let fx_max = if is_island {
                    design.width.max(0.0)
                } else {
                    (design.width - cab.width - rep).max(fx_min)
                };
                let fz_max = if is_island {
                    design.depth.max(0.0)
                } else {
                    (design.depth - cab.depth).max(0.0)
                };
                let mut fz = 0.0_f32;
                while fz <= fz_max + 0.1 {
                    let mut fx = fx_min;
                    while fx <= fx_max + 0.1 {
                        let mut probe = cand.clone();
                        probe.x = fx.min(fx_max).round();
                        probe.z = fz.min(fz_max).round();
                        probe.rotation_y = probe_rot;
                        if is_island {
                            clamp_to_room(&mut probe.x, &mut probe.z, probe.rotation_y);
                        }
                        if is_free(&probe) {
                            let d = (probe.x - cab.x).hypot(probe.z - cab.z);
                            if best_floor.as_ref().map(|b| d < b.0).unwrap_or(true) {
                                best_floor = Some((d, probe.x, probe.z, probe.rotation_y));
                            }
                        }
                        fx += 50.0;
                    }
                    fz += 50.0;
                }
                if let Some((_, nx, nz, nrot)) = best_floor {
                    res.x = nx;
                    res.z = nz;
                    res.rotation_y = nrot;
                    clamp_to_room(&mut res.x, &mut res.z, res.rotation_y);
                    res.snapped_wall_id = None;
                }
            }
        }
    }

    // Clamp cleanly inside room floor extents (including bar overhang & end panels for Islands!)
    clamp_to_room(&mut res.x, &mut res.z, res.rotation_y);

    // 4. Check utility/window overlap warnings
    cand.x = res.x;
    cand.y = res.y;
    cand.z = res.z;
    cand.rotation_y = res.rotation_y;
    let final_bb = cabinet_world_aabb(&cand);
    for fx in &design.fixtures {
        if let Some(wall) = design.walls.iter().find(|w| w.id == fx.wall_id) {
            let fbox = wall_fixture_world_box(fx, wall, rcx, rcz);
            if final_bb.intersects(&fbox.aabb, 4.0) {
                let msg = if is_en() {
                    match fx.kind {
                        WallFixtureKind::GasPipeValve => format!("In front of {} (check gas valve access!)", fx.name),
                        WallFixtureKind::WaterValve => format!("In front of {} (plumbing alignment)", fx.name),
                        WallFixtureKind::Window => format!("Blocking {}!", fx.name),
                        WallFixtureKind::Door => format!("Blocking {} clearance!", fx.name),
                        WallFixtureKind::CombiBoiler => format!("Clashing with {}!", fx.name),
                        WallFixtureKind::ElectricalOutlet => format!("Covering {}", fx.name),
                    }
                } else {
                    match fx.kind {
                        WallFixtureKind::GasPipeValve => format!("{} önünde (erişim/vana dikkat!)", fx.name),
                        WallFixtureKind::WaterValve => format!("{} önünde (tesisat uyumu)", fx.name),
                        WallFixtureKind::Window => format!("{} önünü kapatıyor!", fx.name),
                        WallFixtureKind::Door => format!("{} geçişini kapatıyor!", fx.name),
                        WallFixtureKind::CombiBoiler => format!("{} ile çakışıyor!", fx.name),
                        WallFixtureKind::ElectricalOutlet => format!("{} arkasında kalıyor", fx.name),
                    }
                };
                res.utility_warnings.push(msg);
            }
        }
    }

    res
}

/// Re-runs clash detection & wall/end-panel placement reconciliation immediately after
/// ANY feature/property is added to or removed from a cabinet, updating its position in place.
pub fn reconcile_cabinet_after_edit(
    design: &mut RoomDesign,
    edited_id: &str,
) -> Option<PlacementResolution> {
    let idx = design.cabinets.iter().position(|c| c.id == edited_id)?;
    let cand = design.cabinets[idx].clone();
    let res = resolve_cabinet_placement(&cand, design, 180.0);
    let c = &mut design.cabinets[idx];
    c.x = res.x;
    c.y = res.y;
    c.z = res.z;
    c.rotation_y = res.rotation_y;
    Some(res)
}

/// Builds a localized status notice when `reconcile_cabinet_after_edit` automatically
/// repositions a cabinet or resolves a clash / utility overlap.
pub fn placement_reconcile_notice(
    old_pos: (f32, f32, f32),
    res: &PlacementResolution,
) -> Option<String> {
    let moved = (res.x - old_pos.0).abs() > 0.5
        || (res.y - old_pos.1).abs() > 0.5
        || (res.z - old_pos.2).abs() > 0.5;
    if !res.collided_with.is_empty() {
        Some(if is_en() {
            format!(
                "Clash resolved ({}) — cabinet moved to ({:.0}, {:.0}).",
                res.collided_with.join(", "),
                res.x,
                res.z
            )
        } else {
            format!(
                "Çarpışma çözüldü ({}) — mobilya yeni konumuna taşındı ({:.0}, {:.0}).",
                res.collided_with.join(", "),
                res.x,
                res.z
            )
        })
    } else if moved {
        Some(if is_en() {
            format!(
                "Placement updated — cabinet moved to ({:.0}, {:.0}).",
                res.x, res.z
            )
        } else {
            format!(
                "Yerleşim güncellendi — mobilya yeni konumuna taşındı ({:.0}, {:.0}).",
                res.x, res.z
            )
        })
    } else if !res.utility_warnings.is_empty() {
        Some(if is_en() {
            format!("Utility Warning: {}", res.utility_warnings.join(" | "))
        } else {
            format!("Tesisat Uyarısı: {}", res.utility_warnings.join(" | "))
        })
    } else {
        None
    }
}

/// Moves a rigid group of multi-selected cabinets by `(dx, dz)` while preventing
/// room-bounds escape and collision with non-selected cabinets (if collision lock is enabled).
pub fn resolve_multi_cabinet_move(
    design: &RoomDesign,
    selected_ids: &[String],
    base_positions: &[(String, f32, f32)],
    dx: f32,
    dz: f32,
) -> (Vec<(String, f32, f32)>, Option<String>) {
    let mut eff_dx = dx.round();
    let mut eff_dz = dz.round();

    // Clamp group delta so no cabinet leaves room bounds
    for (id, bx, bz) in base_positions {
        if let Some(orig) = design.cabinets.iter().find(|c| &c.id == id) {
            let mut probe = orig.clone();
            probe.x = *bx + eff_dx;
            probe.z = *bz + eff_dz;
            let bb = cabinet_world_aabb(&probe);
            if bb.min_x < 0.0 { eff_dx -= bb.min_x; }
            if bb.max_x > design.width { eff_dx -= bb.max_x - design.width; }
            if bb.min_z < 0.0 { eff_dz -= bb.min_z; }
            if bb.max_z > design.depth { eff_dz -= bb.max_z - design.depth; }
        }
    }

    let mut warning = None;
    if design.collision_enabled {
        let non_selected: Vec<(&str, Aabb3D)> = design
            .cabinets
            .iter()
            .filter(|c| !selected_ids.iter().any(|s| s == &c.id))
            .map(|c| (c.name.as_str(), cabinet_world_aabb(c)))
            .collect();

        let mut blocked = false;
        for (id, bx, bz) in base_positions {
            if let Some(orig) = design.cabinets.iter().find(|c| &c.id == id) {
                let mut probe = orig.clone();
                probe.x = (*bx + eff_dx).round();
                probe.z = (*bz + eff_dz).round();
                let bb = cabinet_world_aabb(&probe);
                for (oname, obb) in &non_selected {
                    if bb.intersects(obb, 1.5) {
                        blocked = true;
                        warning = Some(if is_en() {
                            format!("Multi-move collision: {}", oname)
                        } else {
                            format!("Toplu taşıma çarpışması: {}", oname)
                        });
                        break;
                    }
                }
                if blocked { break; }
            }
        }
        if blocked {
            // Keep current positions when colliding with unselected solid cabinet
            let cur = base_positions
                .iter()
                .map(|(id, bx, bz)| {
                    if let Some(c) = design.cabinets.iter().find(|x| &x.id == id) {
                        (id.clone(), c.x, c.z)
                    } else {
                        (id.clone(), *bx, *bz)
                    }
                })
                .collect();
            return (cur, warning);
        }
    }

    let out = base_positions
        .iter()
        .map(|(id, bx, bz)| (id.clone(), (*bx + eff_dx).round(), (*bz + eff_dz).round()))
        .collect();
    (out, warning)
}

pub fn compute_cabinet_notches(cab: &CabinetModule, design: &RoomDesign) -> Vec<CabinetNotch> {
    if !cab.auto_notch || design.structures.is_empty() {
        return Vec::new();
    }
    let cab_bb = cabinet_world_aabb(cab);
    let rad = cab.rotation_y.to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    let mut out = Vec::new();

    for st in &design.structures {
        let st_bb = Aabb3D {
            min_x: st.x,
            max_x: st.x + st.width,
            min_y: st.y,
            max_y: st.y + st.height,
            min_z: st.z,
            max_z: st.z + st.depth,
        };
        if !cab_bb.intersects(&st_bb, 4.0) {
            continue;
        }
        let dx = st.x + st.width * 0.5 - cab.x;
        let dz = st.z + st.depth * 0.5 - cab.z;
        let local_cx = dx * cs - dz * sn;
        let ox = cab_bb.max_x.min(st_bb.max_x) - cab_bb.min_x.max(st_bb.min_x);
        let oy = cab_bb.max_y.min(st_bb.max_y) - cab_bb.min_y.max(st_bb.min_y);
        let oz = cab_bb.max_z.min(st_bb.max_z) - cab_bb.min_z.max(st_bb.min_z);
        let rot_q = ((cab.rotation_y / 90.0).round() as i32).rem_euclid(4);
        let nw = (if rot_q % 2 == 1 { oz } else { ox }).min(cab.width - 40.0);
        let nd = (if rot_q % 2 == 1 { ox } else { oz }).min(cab.depth - 40.0);
        let nh = oy.min(cab.height - 40.0);
        if nw < 15.0 || nd < 15.0 || nh < 15.0 {
            continue;
        }
        out.push(CabinetNotch {
            corner: if st.struct_type == StructureType::Beam {
                2
            } else if local_cx < cab.width * 0.5 {
                0
            } else {
                1
            },
            notch_w: nw.round(),
            notch_d: nd.round(),
            notch_h: nh.round(),
            structure_id: st.id.clone(),
            structure_name: st.name.clone(),
        });
    }
    out
}

pub fn detect_wall_gaps(wall: &RoomWall, design: &RoomDesign) -> Vec<WallGapInfo> {
    let info = wall_geom_info(wall, design.width * 0.5, design.depth * 0.5);
    let corners = detect_wall_corners(design);
    let (t_min, t_max) = wall_inner_span(wall, &info, &corners);
    let half_t = wall.thickness * 0.5;
    let mut intervals: Vec<(f32, f32)> = Vec::new();
    for c in &design.cabinets {
        if c.y >= 1100.0 {
            continue;
        }
        let cs = cabinet_world_corners(c);
        let mut min_t = f32::MAX;
        let mut max_t = f32::MIN;
        let mut min_p = f32::MAX;
        let mut max_p = f32::MIN;
        for pt in cs {
            let t = (pt.x - info.cab_origin_x) * info.cab_tx + (pt.y - info.cab_origin_y) * info.cab_ty;
            let p = (pt.x - info.cab_origin_x) * info.nx + (pt.y - info.cab_origin_y) * info.ny - half_t;
            min_t = min_t.min(t);
            max_t = max_t.max(t);
            min_p = min_p.min(p);
            max_p = max_p.max(p);
        }
        // Any base/tall/corner cabinet sitting within this wall's depth zone occupies that wall span
        if max_p < 40.0 || min_p > 380.0 {
            continue;
        }
        let a = min_t.max(t_min);
        let b = max_t.min(t_max);
        if b > a + 10.0 {
            intervals.push((a, b));
        }
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut gaps = Vec::new();
    let mut cursor = t_min;
    for (s, e) in intervals {
        if s - cursor >= 30.0 {
            gaps.push(WallGapInfo {
                wall_id: wall.id.clone(),
                width_mm: (s - cursor).round(),
                world_x: (info.cab_origin_x + info.cab_tx * cursor + info.nx * half_t).round(),
                world_z: (info.cab_origin_y + info.cab_ty * cursor + info.ny * half_t).round(),
                rotation_y: info.rotation_y_deg,
            });
        }
        cursor = cursor.max(e);
    }
    if t_max - cursor >= 30.0 {
        gaps.push(WallGapInfo {
            wall_id: wall.id.clone(),
            width_mm: (t_max - cursor).round(),
            world_x: (info.cab_origin_x + info.cab_tx * cursor + info.nx * half_t).round(),
            world_z: (info.cab_origin_y + info.cab_ty * cursor + info.ny * half_t).round(),
            rotation_y: info.rotation_y_deg,
        });
    }
    gaps
}

fn normalize_deg(deg: f32) -> f32 {
    let mut a = deg % 360.0;
    if a < 0.0 {
        a += 360.0;
    }
    a
}

fn angle_diff_deg(a: f32, b: f32) -> f32 {
    ((a - b + 540.0) % 360.0 - 180.0).abs()
}

fn cab_local_to_world(cab: &CabinetModule, lx: f32, lz: f32) -> (f32, f32) {
    let rad = cab.rotation_y.to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    (cab.x + lx * cs + lz * sn, cab.z - lx * sn + lz * cs)
}

fn frame_axes(rot_deg: f32) -> (f32, f32, f32, f32) {
    let rad = rot_deg.to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    (cs, -sn, sn, cs)
}

fn poly_bounds_2d(pts: &[Point2D]) -> (f32, f32, f32, f32) {
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    if min_x > max_x {
        (0.0, 0.0, 0.0, 0.0)
    } else {
        (min_x, max_x, min_y, max_y)
    }
}

struct TrimSeg {
    rot_deg: f32,
    p0: (f32, f32),
    p1: (f32, f32),
    elev_y: f32,
    height: f32,
    depth: f32,
    allow_p0_return: bool,
    allow_p1_return: bool,
}

struct MergedRun {
    rot_deg: f32,
    tx: f32,
    tz: f32,
    nx: f32,
    nz: f32,
    u_start: f32,
    u_end: f32,
    v_avg: f32,
    elev_y: f32,
    height: f32,
    depth_left: f32,
    depth_right: f32,
    allow_left_return: bool,
    allow_right_return: bool,
}

fn merge_trim_segments(segs: Vec<TrimSeg>, elev_tol: f32, height_tol: f32) -> Vec<MergedRun> {
    struct Group {
        rot_deg: f32,
        tx: f32,
        tz: f32,
        nx: f32,
        nz: f32,
        v_ref: f32,
        elev_y: f32,
        height: f32,
        // (u_min, u_max, v_mid, height, depth, allow_l, allow_r)
        items: Vec<(f32, f32, f32, f32, f32, bool, bool)>,
    }

    let mut groups: Vec<Group> = Vec::new();
    for seg in segs {
        let mut placed = false;
        for g in &mut groups {
            if angle_diff_deg(seg.rot_deg, g.rot_deg) > 2.0 {
                continue;
            }
            if (seg.elev_y - g.elev_y).abs() > elev_tol {
                continue;
            }
            if (seg.height - g.height).abs() > height_tol {
                continue;
            }
            let u0 = seg.p0.0 * g.tx + seg.p0.1 * g.tz;
            let u1 = seg.p1.0 * g.tx + seg.p1.1 * g.tz;
            let v0 = seg.p0.0 * g.nx + seg.p0.1 * g.nz;
            let v1 = seg.p1.0 * g.nx + seg.p1.1 * g.nz;
            let v_mid = (v0 + v1) * 0.5;
            if (v_mid - g.v_ref).abs() <= 40.0 {
                let (umin, umax, allow_l, allow_r) = if u0 <= u1 {
                    (u0, u1, seg.allow_p0_return, seg.allow_p1_return)
                } else {
                    (u1, u0, seg.allow_p1_return, seg.allow_p0_return)
                };
                g.items.push((umin, umax, v_mid, seg.height, seg.depth, allow_l, allow_r));
                placed = true;
                break;
            }
        }
        if !placed {
            let (tx, tz, nx, nz) = frame_axes(seg.rot_deg);
            let u0 = seg.p0.0 * tx + seg.p0.1 * tz;
            let u1 = seg.p1.0 * tx + seg.p1.1 * tz;
            let v0 = seg.p0.0 * nx + seg.p0.1 * nz;
            let v1 = seg.p1.0 * nx + seg.p1.1 * nz;
            let v_mid = (v0 + v1) * 0.5;
            let (umin, umax, allow_l, allow_r) = if u0 <= u1 {
                (u0, u1, seg.allow_p0_return, seg.allow_p1_return)
            } else {
                (u1, u0, seg.allow_p1_return, seg.allow_p0_return)
            };
            groups.push(Group {
                rot_deg: seg.rot_deg,
                tx,
                tz,
                nx,
                nz,
                v_ref: v_mid,
                elev_y: seg.elev_y,
                height: seg.height,
                items: vec![(umin, umax, v_mid, seg.height, seg.depth, allow_l, allow_r)],
            });
        }
    }

    let mut runs = Vec::new();
    for mut g in groups {
        g.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut iter = g.items.into_iter();
        let Some((mut u_s, mut u_e, v0, mut h_max, d_l, allow_l, mut allow_r)) = iter.next() else {
            continue;
        };
        let mut v_sum = v0;
        let mut cnt = 1usize;
        let mut cur_d_l = d_l;
        let mut cur_d_r = d_l;
        let mut cur_allow_l = allow_l;

        for (umin, umax, vm, h, d, al, ar) in iter {
            if umin <= u_e + 15.0 {
                if umax > u_e {
                    u_e = umax;
                    cur_d_r = d;
                    allow_r = ar;
                }
                v_sum += vm;
                cnt += 1;
                h_max = h_max.max(h);
            } else {
                runs.push(MergedRun {
                    rot_deg: g.rot_deg,
                    tx: g.tx,
                    tz: g.tz,
                    nx: g.nx,
                    nz: g.nz,
                    u_start: u_s,
                    u_end: u_e,
                    v_avg: v_sum / cnt as f32,
                    elev_y: g.elev_y,
                    height: h_max,
                    depth_left: cur_d_l,
                    depth_right: cur_d_r,
                    allow_left_return: cur_allow_l,
                    allow_right_return: allow_r,
                });
                u_s = umin;
                u_e = umax;
                v_sum = vm;
                cnt = 1;
                h_max = h;
                cur_d_l = d;
                cur_d_r = d;
                cur_allow_l = al;
                allow_r = ar;
            }
        }
        runs.push(MergedRun {
            rot_deg: g.rot_deg,
            tx: g.tx,
            tz: g.tz,
            nx: g.nx,
            nz: g.nz,
            u_start: u_s,
            u_end: u_e,
            v_avg: v_sum / cnt as f32,
            elev_y: g.elev_y,
            height: h_max,
            depth_left: cur_d_l,
            depth_right: cur_d_r,
            allow_left_return: cur_allow_l,
            allow_right_return: allow_r,
        });
    }
    runs
}

fn is_crown_end_exposed(
    design: &RoomDesign,
    run: &MergedRun,
    u_edge: f32,
    outward_sign: f32,
) -> bool {
    let probe_u = u_edge + outward_sign * 22.0;
    let probe_v = run.v_avg - 45.0;
    let px = probe_u * run.tx + probe_v * run.nx;
    let pz = probe_u * run.tz + probe_v * run.nz;
    let py = run.elev_y - 25.0;

    // Blocked by another cabinet at the same upper elevation?
    for c in &design.cabinets {
        if py < c.y - 5.0 || py > c.y + c.height + 5.0 {
            continue;
        }
        let bb = cabinet_world_aabb(c);
        if px >= bb.min_x - 4.0
            && px <= bb.max_x + 4.0
            && pz >= bb.min_z - 4.0
            && pz <= bb.max_z + 4.0
        {
            return false;
        }
    }

    // Blocked by a perpendicular room wall right at this outer end?
    let ex = u_edge * run.tx + probe_v * run.nx;
    let ez = u_edge * run.tz + probe_v * run.nz;
    for w in &design.walls {
        let dx = w.x2 - w.x1;
        let dz = w.y2 - w.y1;
        let len = dx.hypot(dz).max(1.0);
        let wtx = dx / len;
        let wtz = dz / len;
        // Only check walls roughly perpendicular to the run axis
        if (wtx * run.tx + wtz * run.tz).abs() > 0.4 {
            continue;
        }
        let proj = (ex - w.x1) * wtx + (ez - w.y1) * wtz;
        if proj < -w.thickness || proj > len + w.thickness {
            continue;
        }
        let perp = ((ex - w.x1) * (-wtz) + (ez - w.y1) * wtx).abs();
        if perp <= w.thickness * 0.5 + 24.0 {
            return false;
        }
    }

    true
}

pub fn generate_auto_trim(design: &RoomDesign) -> AutoTrimResult {
    let cfg = &design.auto_trim;
    let mut res = AutoTrimResult::default();
    let mut total_mm = 0.0_f32;

    // 1. Countertop (kind: 0) & Backsplash (kind: 1) — ONLY when cfg.enabled == true.
    //    NEVER reads legacy cfg.cornice_enabled / cfg.light_rail_enabled / cfg.continuous_plinth!
    if cfg.enabled {
        for c in &design.cabinets {
            if !c.category.is_base_countertop() {
                continue;
            }
            let ct_h = cfg.countertop_thickness;
            let top_y = c.y + c.height;
            let cutout = if c.category == CabinetCategory::Sink || c.appliance == ApplianceType::Sink {
                ApplianceType::Sink
            } else if c.category == CabinetCategory::Hob || c.appliance == ApplianceType::Hob {
                ApplianceType::Hob
            } else {
                ApplianceType::None
            };

            if c.category == CabinetCategory::CornerLBase {
                let cg = corner_local_geometry(c);
                let ct_poly = corner_countertop_poly(c, cfg.countertop_overhang);
                let (min_x, max_x, min_z, max_z) = poly_bounds_2d(&ct_poly);
                res.boxes.push(TrimBox3D {
                    kind: 0,
                    w: (max_x - min_x).max(100.0),
                    h: ct_h,
                    d: (max_z - min_z).max(100.0),
                    cx: (min_x + max_x) * 0.5,
                    cy: top_y + ct_h * 0.5,
                    cz: (min_z + max_z) * 0.5,
                    x: c.x,
                    z: c.z,
                    rotation_y: c.rotation_y,
                    color: cfg.countertop_color_rgba,
                    cutout,
                    poly: ct_poly,
                    cutout_rect: None,
                });
                let wing_b_extra = (cg.eff_wb - (cg.da + cfg.countertop_overhang)).max(100.0);
                total_mm += cg.eff_wa + wing_b_extra;

                if cfg.backsplash_height > 0.0 {
                    res.boxes.push(TrimBox3D {
                        kind: 1,
                        w: cg.eff_wa,
                        h: cfg.backsplash_height,
                        d: 18.0,
                        cx: cg.eff_wa * 0.5,
                        cy: top_y + ct_h + cfg.backsplash_height * 0.5,
                        cz: 9.0,
                        x: c.x,
                        z: c.z,
                        rotation_y: c.rotation_y,
                        color: cfg.countertop_color_rgba,
                        cutout: ApplianceType::None,
                        poly: Vec::new(),
                        cutout_rect: None,
                    });
                    let bs_b_mid_x = cg.u_b.x * (cg.eff_wb * 0.5) + cg.n_b.x * 9.0;
                    let bs_b_mid_z = cg.u_b.y * (cg.eff_wb * 0.5) + cg.n_b.y * 9.0;
                    let (bwx, bwz) = cab_local_to_world(c, bs_b_mid_x, bs_b_mid_z);
                    res.boxes.push(TrimBox3D {
                        kind: 1,
                        w: cg.eff_wb,
                        h: cfg.backsplash_height,
                        d: 18.0,
                        cx: 0.0,
                        cy: top_y + ct_h + cfg.backsplash_height * 0.5,
                        cz: 0.0,
                        x: bwx,
                        z: bwz,
                        rotation_y: normalize_deg(c.rotation_y + segment_rot_y_deg(cg.p0, cg.p5)),
                        color: cfg.countertop_color_rgba,
                        cutout: ApplianceType::None,
                        poly: Vec::new(),
                        cutout_rect: None,
                    });
                }
                continue;
            }

            let is_island = c.category == CabinetCategory::Island;
            let (lep, rep) = if is_island {
                cabinet_end_panel_thicknesses(c)
            } else {
                (0.0, 0.0)
            };
            let bar_oh = if is_island { c.bar_overhang_mm.max(0.0) } else { 0.0 };
            let ct_w = c.width + lep + rep;
            let ct_cx = (c.width + rep - lep) * 0.5;
            let ct_d = c.depth + cfg.countertop_overhang + bar_oh;
            let ct_cz = if is_island {
                (c.depth + cfg.countertop_overhang - bar_oh) * 0.5
            } else {
                ct_d * 0.5
            };
            let cutout_rect = match cutout {
                ApplianceType::Sink => Some([
                    0.0,
                    0.0,
                    (ct_w * 0.66).min(560.0),
                    (ct_d * 0.60).min(410.0),
                ]),
                ApplianceType::Hob => Some([
                    0.0,
                    0.0,
                    (ct_w * 0.72).min(560.0),
                    (ct_d * 0.72).min(480.0),
                ]),
                _ => None,
            };
            res.boxes.push(TrimBox3D {
                kind: 0,
                w: ct_w,
                h: ct_h,
                d: ct_d,
                cx: ct_cx,
                cy: top_y + ct_h * 0.5,
                cz: ct_cz,
                x: c.x,
                z: c.z,
                rotation_y: c.rotation_y,
                color: cfg.countertop_color_rgba,
                cutout,
                poly: Vec::new(),
                cutout_rect,
            });
            total_mm += ct_w;
            if cfg.backsplash_height > 0.0 && !is_island {
                res.boxes.push(TrimBox3D {
                    kind: 1,
                    w: c.width,
                    h: cfg.backsplash_height,
                    d: 18.0,
                    cx: c.width * 0.5,
                    cy: top_y + ct_h + cfg.backsplash_height * 0.5,
                    cz: 9.0,
                    x: c.x,
                    z: c.z,
                    rotation_y: c.rotation_y,
                    color: cfg.countertop_color_rgba,
                    cutout: ApplianceType::None,
                    poly: Vec::new(),
                    cutout_rect: None,
                });
            }
        }
    }

    // 2. Module/Run Trim — ALWAYS independent of cfg.enabled (hiding Countertop NEVER hides Plinth/Crown/LightRail!)
    let mut plinth_segs: Vec<TrimSeg> = Vec::new();
    let mut crown_segs: Vec<TrimSeg> = Vec::new();
    let mut light_segs: Vec<TrimSeg> = Vec::new();

    for c in &design.cabinets {
        let rot_a = normalize_deg(c.rotation_y);
        let (lep, rep) = cabinet_end_panel_thicknesses(c);

        // Helper for arbitrary-angle corner front trim segments (offset > 0 moves outward, < 0 recesses inward)
        let push_corner_trim = |segs: &mut Vec<TrimSeg>,
                                offset_n: f32,
                                miter_half_t: f32,
                                elev_y: f32,
                                height: f32,
                                allow_outer_ret: bool| {
            let cg = corner_local_geometry(c);
            let theta = cg.angle_deg.to_radians();
            let cs = theta.cos();
            let sn = theta.sin().max(1e-4);
            let da_o = (cg.da + offset_n).max(40.0);
            let db_o = (cg.db + offset_n).max(40.0);
            if cg.is_diagonal {
                let dx = cg.p2.x - cg.p4.x;
                let dy = cg.p2.y - cg.p4.y;
                let dlen = dx.hypot(dy).max(40.0);
                let nx = -dy / dlen;
                let ny = dx / dlen;
                let q0 = Point2D { x: cg.p4.x + nx * offset_n, y: cg.p4.y + ny * offset_n };
                let q1 = Point2D { x: cg.p2.x + nx * offset_n, y: cg.p2.y + ny * offset_n };
                segs.push(TrimSeg {
                    rot_deg: normalize_deg(c.rotation_y + segment_rot_y_deg(cg.p4, cg.p2)),
                    p0: cab_local_to_world(c, q0.x, q0.y),
                    p1: cab_local_to_world(c, q1.x, q1.y),
                    elev_y,
                    height,
                    depth: cg.da,
                    allow_p0_return: allow_outer_ret,
                    allow_p1_return: allow_outer_ret,
                });
            } else {
                let t_m = (db_o + da_o * cs) / sn;
                let u_m = (da_o + db_o * cs) / sn;
                let t0 = (t_m - miter_half_t).clamp(0.0, cg.eff_wa);
                let u0 = (u_m + miter_half_t).clamp(0.0, cg.eff_wb);
                let rot_b = normalize_deg(c.rotation_y + segment_rot_y_deg(cg.p4, cg.p3));
                segs.push(TrimSeg {
                    rot_deg: rot_a,
                    p0: cab_local_to_world(c, t0, da_o),
                    p1: cab_local_to_world(c, cg.eff_wa, da_o),
                    elev_y,
                    height,
                    depth: cg.da,
                    allow_p0_return: false,
                    allow_p1_return: allow_outer_ret,
                });
                let b0x = cg.u_b.x * u0 + cg.n_b.x * db_o;
                let b0z = cg.u_b.y * u0 + cg.n_b.y * db_o;
                let b1x = cg.u_b.x * cg.eff_wb + cg.n_b.x * db_o;
                let b1z = cg.u_b.y * cg.eff_wb + cg.n_b.y * db_o;
                segs.push(TrimSeg {
                    rot_deg: rot_b,
                    p0: cab_local_to_world(c, b0x, b0z),
                    p1: cab_local_to_world(c, b1x, b1z),
                    elev_y,
                    height,
                    depth: cg.db,
                    allow_p0_return: false,
                    allow_p1_return: allow_outer_ret,
                });
            }
        };

        // 2A. Joined Continuous Plinth (kind: 4)
        if c.plinth_height > 0.0 && c.base_support == BaseSupportMode::ContinuousPlinth {
            if c.category.is_l_corner() {
                push_corner_trim(&mut plinth_segs, -45.0, 9.0, c.y, c.plinth_height, false);
            } else {
                let zp = (c.depth - 45.0).max(40.0);
                let x0 = if c.left_end_panel == EndPanelMode::FullToFloor { 0.0 } else { -lep };
                let x1 = if c.right_end_panel == EndPanelMode::FullToFloor { c.width } else { c.width + rep };
                plinth_segs.push(TrimSeg {
                    rot_deg: rot_a,
                    p0: cab_local_to_world(c, x0, zp),
                    p1: cab_local_to_world(c, x1, zp),
                    elev_y: c.y,
                    height: c.plinth_height,
                    depth: c.depth,
                    allow_p0_return: false,
                    allow_p1_return: false,
                });
            }
        }

        // 2B. Joined Crown Molding (kind: 2)
        if c.crown_mode == TrimJoinMode::JoinedRun {
            let ch = c.crown_height_mm.clamp(30.0, 120.0);
            let top_y = c.y + c.height;
            if c.category.is_l_corner() {
                push_corner_trim(&mut crown_segs, 8.0, 19.0, top_y, ch, true);
            } else {
                let zc = c.depth + 8.0;
                crown_segs.push(TrimSeg {
                    rot_deg: rot_a,
                    p0: cab_local_to_world(c, -lep, zc),
                    p1: cab_local_to_world(c, c.width + rep, zc),
                    elev_y: top_y,
                    height: ch,
                    depth: c.depth,
                    allow_p0_return: true,
                    allow_p1_return: true,
                });
            }
        }

        // 2C. Joined Light Rail (kind: 3)
        if c.light_rail_mode == TrimJoinMode::JoinedRun {
            if c.category.is_l_corner() {
                push_corner_trim(&mut light_segs, 4.0, 12.0, c.y, 30.0, false);
            } else {
                let zl = c.depth + 4.0;
                light_segs.push(TrimSeg {
                    rot_deg: rot_a,
                    p0: cab_local_to_world(c, -lep, zl),
                    p1: cab_local_to_world(c, c.width + rep, zl),
                    elev_y: c.y,
                    height: 30.0,
                    depth: c.depth,
                    allow_p0_return: false,
                    allow_p1_return: false,
                });
            }
        }
    }

    // Emit merged Continuous Plinth runs (kind: 4)
    let mut plinth_mm = 0.0_f32;
    for run in merge_trim_segments(plinth_segs, 2.0, 2.0) {
        let span = (run.u_end - run.u_start).max(10.0);
        let u_mid = (run.u_start + run.u_end) * 0.5;
        let wx = u_mid * run.tx + run.v_avg * run.nx;
        let wz = u_mid * run.tz + run.v_avg * run.nz;
        res.boxes.push(TrimBox3D {
            kind: 4,
            w: span,
            h: run.height,
            d: 18.0,
            cx: 0.0,
            cy: run.elev_y + run.height * 0.5,
            cz: 0.0,
            x: wx,
            z: wz,
            rotation_y: run.rot_deg,
            color: [52, 58, 68, 255],
            cutout: ApplianceType::None,
            poly: Vec::new(),
            cutout_rect: None,
        });
        plinth_mm += span;
    }

    // Emit merged Joined Crown Molding runs (kind: 2) + exposed side returns
    let mut crown_mm = 0.0_f32;
    for run in merge_trim_segments(crown_segs, 5.0, 2.0) {
        let left_exposed = run.allow_left_return && is_crown_end_exposed(design, &run, run.u_start, -1.0);
        let right_exposed = run.allow_right_return && is_crown_end_exposed(design, &run, run.u_end, 1.0);
        let ext_l = if left_exposed { 8.0 } else { 0.0 };
        let ext_r = if right_exposed { 8.0 } else { 0.0 };
        let u0 = run.u_start - ext_l;
        let u1 = run.u_end + ext_r;
        let span = (u1 - u0).max(20.0);
        let u_mid = (u0 + u1) * 0.5;
        let wx = u_mid * run.tx + run.v_avg * run.nx;
        let wz = u_mid * run.tz + run.v_avg * run.nz;
        res.boxes.push(TrimBox3D {
            kind: 2,
            w: span,
            h: run.height,
            d: 38.0,
            cx: 0.0,
            cy: run.elev_y + run.height * 0.5,
            cz: 0.0,
            x: wx,
            z: wz,
            rotation_y: run.rot_deg,
            color: [62, 70, 84, 255],
            cutout: ApplianceType::None,
            poly: Vec::new(),
            cutout_rect: None,
        });
        crown_mm += span;

        let ret_h = (run.height - 0.4).max(20.0);
        if left_exposed {
            let ret_d = (run.depth_left - 11.0).max(60.0);
            let ret_u = u0 + 16.0;
            let ret_v = run.v_avg - 19.0 - ret_d * 0.5;
            res.boxes.push(TrimBox3D {
                kind: 2,
                w: 32.0,
                h: ret_h,
                d: ret_d,
                cx: 0.0,
                cy: run.elev_y + ret_h * 0.5,
                cz: 0.0,
                x: ret_u * run.tx + ret_v * run.nx,
                z: ret_u * run.tz + ret_v * run.nz,
                rotation_y: run.rot_deg,
                color: [62, 70, 84, 255],
                cutout: ApplianceType::None,
                poly: Vec::new(),
                cutout_rect: None,
            });
            crown_mm += ret_d;
        }
        if right_exposed {
            let ret_d = (run.depth_right - 11.0).max(60.0);
            let ret_u = u1 - 16.0;
            let ret_v = run.v_avg - 19.0 - ret_d * 0.5;
            res.boxes.push(TrimBox3D {
                kind: 2,
                w: 32.0,
                h: ret_h,
                d: ret_d,
                cx: 0.0,
                cy: run.elev_y + ret_h * 0.5,
                cz: 0.0,
                x: ret_u * run.tx + ret_v * run.nx,
                z: ret_u * run.tz + ret_v * run.nz,
                rotation_y: run.rot_deg,
                color: [62, 70, 84, 255],
                cutout: ApplianceType::None,
                poly: Vec::new(),
                cutout_rect: None,
            });
            crown_mm += ret_d;
        }
    }

    // Emit merged Joined Light Rail runs (kind: 3)
    for run in merge_trim_segments(light_segs, 5.0, 5.0) {
        let span = (run.u_end - run.u_start).max(10.0);
        let u_mid = (run.u_start + run.u_end) * 0.5;
        let wx = u_mid * run.tx + run.v_avg * run.nx;
        let wz = u_mid * run.tz + run.v_avg * run.nz;
        res.boxes.push(TrimBox3D {
            kind: 3,
            w: span,
            h: 30.0,
            d: 24.0,
            cx: 0.0,
            cy: run.elev_y - 15.0,
            cz: 0.0,
            x: wx,
            z: wz,
            rotation_y: run.rot_deg,
            color: [64, 72, 86, 255],
            cutout: ApplianceType::None,
            poly: Vec::new(),
            cutout_rect: None,
        });
    }

    res.total_countertop_meters = (total_mm / 1000.0 * 100.0).round() / 100.0;
    res.countertop_cost = (res.total_countertop_meters * cfg.countertop_price_per_m * 100.0).round() / 100.0;
    res.joined_plinth_meters = (plinth_mm / 1000.0 * 100.0).round() / 100.0;
    res.joined_crown_meters = (crown_mm / 1000.0 * 100.0).round() / 100.0;
    res
}

/// Exports a clean AutoCAD R12 DXF countertop fabrication sheet for marble/quartz stone fabricators
/// with dedicated layers `TEZGAH_DIS`, `EVYE_KESIM`, `OCAK_KESIM`, `BATARYA_DELIK`, and `OLCU`.
pub fn export_countertop_fabricator_dxf(design: &RoomDesign) -> String {
    let mut temp_design = design.clone();
    temp_design.auto_trim.enabled = true;
    let trim = generate_auto_trim(&temp_design);

    let mut dxf = String::with_capacity(8192);
    // HEADER (AutoCAD R12 AC1009, mm)
    dxf.push_str(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n",
    );
    // TABLES -> LAYER
    dxf.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n5\n");
    for (name, color) in [
        ("TEZGAH_DIS", 7),
        ("EVYE_KESIM", 5),
        ("OCAK_KESIM", 1),
        ("BATARYA_DELIK", 3),
        ("OLCU", 2),
    ] {
        dxf.push_str(&format!(
            "0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\nCONTINUOUS\n",
            name, color
        ));
    }
    dxf.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");

    let push_line = |out: &mut String, layer: &str, x1: f32, y1: f32, x2: f32, y2: f32| {
        out.push_str(&format!(
            "0\nLINE\n8\n{}\n10\n{:.2}\n20\n{:.2}\n11\n{:.2}\n21\n{:.2}\n",
            layer, x1, y1, x2, y2
        ));
    };
    let push_circle = |out: &mut String, layer: &str, cx: f32, cy: f32, r: f32| {
        out.push_str(&format!(
            "0\nCIRCLE\n8\n{}\n10\n{:.2}\n20\n{:.2}\n40\n{:.2}\n",
            layer, cx, cy, r
        ));
    };
    let push_text = |out: &mut String, layer: &str, x: f32, y: f32, h: f32, txt: &str| {
        out.push_str(&format!(
            "0\nTEXT\n8\n{}\n10\n{:.2}\n20\n{:.2}\n40\n{:.1}\n1\n{}\n",
            layer, x, y, h, txt
        ));
    };

    let to_world = |tb: &TrimBox3D, lx: f32, lz: f32| -> (f32, f32) {
        let rad = tb.rotation_y.to_radians();
        let cs = rad.cos();
        let sn = rad.sin();
        (tb.x + lx * cs + lz * sn, tb.z - lx * sn + lz * cs)
    };

    for tb in trim.boxes.iter().filter(|b| b.kind == 0) {
        if !tb.poly.is_empty() {
            let n = tb.poly.len();
            for i in 0..n {
                let a = to_world(tb, tb.poly[i].x, tb.poly[i].y);
                let b = to_world(tb, tb.poly[(i + 1) % n].x, tb.poly[(i + 1) % n].y);
                push_line(&mut dxf, "TEZGAH_DIS", a.0, a.1, b.0, b.1);
            }
            let mid = to_world(tb, tb.cx, tb.cz);
            push_text(
                &mut dxf,
                "OLCU",
                mid.0 - 120.0,
                mid.1,
                32.0,
                &format!("KOSE {:.0}x{:.0}mm", tb.w, tb.d),
            );
        } else {
            let hw = tb.w * 0.5;
            let hd = tb.d * 0.5;
            let corners = [
                to_world(tb, tb.cx - hw, tb.cz - hd),
                to_world(tb, tb.cx + hw, tb.cz - hd),
                to_world(tb, tb.cx + hw, tb.cz + hd),
                to_world(tb, tb.cx - hw, tb.cz + hd),
            ];
            for i in 0..4 {
                let a = corners[i];
                let b = corners[(i + 1) % 4];
                push_line(&mut dxf, "TEZGAH_DIS", a.0, a.1, b.0, b.1);
            }
            let lbl_pt = to_world(tb, tb.cx, tb.cz + hd + 45.0);
            push_text(
                &mut dxf,
                "OLCU",
                lbl_pt.0 - 90.0,
                lbl_pt.1,
                30.0,
                &format!("{:.0}x{:.0}mm", tb.w, tb.d),
            );
        }

        if let Some([rcx, rcz, cw, cd]) = tb.cutout_rect {
            let layer = match tb.cutout {
                ApplianceType::Sink => "EVYE_KESIM",
                ApplianceType::Hob => "OCAK_KESIM",
                _ => "TEZGAH_DIS",
            };
            let cx = tb.cx + rcx;
            let cz = tb.cz + rcz;
            let hw = cw * 0.5;
            let hd = cd * 0.5;
            let pts = [
                to_world(tb, cx - hw, cz - hd),
                to_world(tb, cx + hw, cz - hd),
                to_world(tb, cx + hw, cz + hd),
                to_world(tb, cx - hw, cz + hd),
            ];
            for i in 0..4 {
                let a = pts[i];
                let b = pts[(i + 1) % 4];
                push_line(&mut dxf, layer, a.0, a.1, b.0, b.1);
            }
            let mid = to_world(tb, cx, cz);
            let tag = match tb.cutout {
                ApplianceType::Sink => "EVYE",
                ApplianceType::Hob => "OCAK",
                _ => "KESIM",
            };
            push_text(
                &mut dxf,
                "OLCU",
                mid.0 - 110.0,
                mid.1,
                28.0,
                &format!("{} {:.0}x{:.0}", tag, cw, cd),
            );

            // Standard Ø35mm faucet hole centered 45mm behind rear edge of Sink cutout
            if tb.cutout == ApplianceType::Sink {
                let tap_lz = (cz - hd - 45.0).max(tb.cz - tb.d * 0.5 + 35.0);
                let tap_w = to_world(tb, cx, tap_lz);
                push_circle(&mut dxf, "BATARYA_DELIK", tap_w.0, tap_w.1, 17.5);
                push_text(&mut dxf, "OLCU", tap_w.0 + 25.0, tap_w.1, 22.0, "D35 BATARYA");
            }
        }
    }

    push_text(
        &mut dxf,
        "OLCU",
        0.0,
        -120.0,
        40.0,
        &format!(
            "TEZGAH TOPLAM: {:.2} mt | KALINLIK: {:.0}mm",
            trim.total_countertop_meters, design.auto_trim.countertop_thickness
        ),
    );
    dxf.push_str("0\nENDSEC\n0\nEOF\n");
    dxf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::{convert_cabinet_category, create_cabinet_from_preset};

    fn make_l_room() -> RoomDesign {
        let mut design = RoomDesign {
            width: 3800.0,
            depth: 3200.0,
            height: 2700.0,
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.fixtures.clear();
        design
    }

    #[test]
    fn test_adding_and_removing_end_panel_repositions_cabinet() {
        let mut design = make_l_room();
        let cab = create_cabinet_from_preset(
            "cab_a",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets.push(cab);

        // Flush at inner wall corner (75, 75)
        reconcile_cabinet_after_edit(&mut design, "cab_a");
        assert!((design.cabinets[0].x - 75.0).abs() < 1.0);
        assert!((design.cabinets[0].z - 75.0).abs() < 1.0);

        // Add 18mm Left End Panel -> shifts cab.x to 93.0 so outer face sits flush at 75.0 (zero wall clip!)
        design.cabinets[0].left_end_panel = EndPanelMode::FrontMatch;
        reconcile_cabinet_after_edit(&mut design, "cab_a");
        assert!(
            (design.cabinets[0].x - 93.0).abs() < 1.0,
            "expected x=93.0 after adding 18mm left end panel, got {}",
            design.cabinets[0].x
        );
        let bb = cabinet_world_aabb(&design.cabinets[0]);
        assert!(
            (bb.min_x - 75.0).abs() < 1.0,
            "expected outer left face flush at 75.0, got {}",
            bb.min_x
        );

        // Remove Left End Panel -> pulls cab.x cleanly back to 75.0!
        design.cabinets[0].left_end_panel = EndPanelMode::None;
        reconcile_cabinet_after_edit(&mut design, "cab_a");
        assert!(
            (design.cabinets[0].x - 75.0).abs() < 1.0,
            "expected x=75.0 after removing left end panel, got {}",
            design.cabinets[0].x
        );
    }

    #[test]
    fn test_growing_width_or_converting_to_tall_resolves_clash() {
        // Case 1: Two adjacent base cabinets A (75..875) and B (875..1675); widen A to 1000mm -> zero 3D AABB overlap!
        let mut design = make_l_room();
        let mut cab_a = create_cabinet_from_preset(
            "cab_a",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab_a.width = 800.0;
        let mut cab_b = create_cabinet_from_preset(
            "cab_b",
            CabinetCategory::Base,
            875.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab_b.width = 800.0;
        design.cabinets.push(cab_a);
        design.cabinets.push(cab_b);

        design.cabinets[0].width = 1000.0;
        let res1 = reconcile_cabinet_after_edit(&mut design, "cab_a").expect("reconcile A");
        assert!(!res1.collided_with.is_empty(), "expected collision detection when widening A into B");
        let bb_a = cabinet_world_aabb(&design.cabinets[0]);
        let bb_b = cabinet_world_aabb(&design.cabinets[1]);
        assert!(
            !bb_a.intersects(&bb_b, 1.5),
            "expected ZERO 3D AABB overlap after widening A: A={:?}, B={:?}",
            bb_a,
            bb_b
        );

        // Case 2: Base cabinet under Upper Wall cabinet (y=1460), convert Base to OvenTall (h=2180) -> resolves 3D clash!
        let mut design2 = make_l_room();
        let mut base = create_cabinet_from_preset(
            "cab_base",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        base.width = 600.0;
        let mut upper = create_cabinet_from_preset(
            "cab_wall",
            CabinetCategory::Wall,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        upper.width = 600.0;
        upper.y = 1460.0;
        design2.cabinets.push(base);
        design2.cabinets.push(upper);

        // Verify initially no overlap
        assert!(!cabinet_world_aabb(&design2.cabinets[0]).intersects(&cabinet_world_aabb(&design2.cabinets[1]), 1.5));

        // Convert Base to OvenTall (h=2180)
        convert_cabinet_category(&mut design2.cabinets[0], CabinetCategory::OvenTall, None);
        assert!(design2.cabinets[0].height >= 2000.0);

        let res2 = reconcile_cabinet_after_edit(&mut design2, "cab_base").expect("reconcile OvenTall");
        assert!(!res2.collided_with.is_empty(), "expected 3D clash with upper wall cabinet");
        let bb_tall = cabinet_world_aabb(&design2.cabinets[0]);
        let bb_upper = cabinet_world_aabb(&design2.cabinets[1]);
        assert!(
            !bb_tall.intersects(&bb_upper, 1.5),
            "expected ZERO 3D AABB overlap after converting to OvenTall: tall={:?}, upper={:?}",
            bb_tall,
            bb_upper
        );
    }

    #[test]
    fn test_full_wall_clash_relocates_to_other_wall() {
        let mut design = make_l_room();
        // Fill wall w1 with upper cabinets across entire span (75..3800)
        let mut x = 75.0_f32;
        let mut i = 0;
        while x + 600.0 <= 3800.0 {
            let mut u = create_cabinet_from_preset(
                &format!("u_{}", i),
                CabinetCategory::Wall,
                x,
                75.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            u.width = 600.0;
            u.y = 1460.0;
            design.cabinets.push(u);
            x += 600.0;
            i += 1;
        }
        // Place base cabinet under u_0 and convert to OvenTall -> w1 has no room, must relocate to w2!
        let mut base = create_cabinet_from_preset(
            "tall_1",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        base.width = 600.0;
        design.cabinets.push(base);

        let last_idx = design.cabinets.len() - 1;
        convert_cabinet_category(&mut design.cabinets[last_idx], CabinetCategory::OvenTall, None);
        let res = reconcile_cabinet_after_edit(&mut design, "tall_1").expect("reconcile full wall");
        assert!(!res.collided_with.is_empty());
        let tall_bb = cabinet_world_aabb(&design.cabinets[last_idx]);
        for (idx, other) in design.cabinets.iter().enumerate() {
            if idx == last_idx {
                continue;
            }
            assert!(
                !tall_bb.intersects(&cabinet_world_aabb(other), 1.5),
                "tall cabinet still overlaps {}: tall={:?}, other={:?}",
                other.id,
                tall_bb,
                cabinet_world_aabb(other)
            );
        }
    }

    #[test]
    fn test_island_free_standing_placement_clamping_and_column_collision() {
        let mut design = make_l_room(); // 3800 x 3200, walls w1 (z=0) and w2 (x=0)
        // 1. Place Island close to wall w1 (within 180mm snap threshold): must NOT snap to wall!
        let isl = create_cabinet_from_preset(
            "isl_1",
            CabinetCategory::Island,
            1000.0,
            400.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let res = resolve_cabinet_placement(&isl, &design, 180.0);
        assert!(res.snapped_wall_id.is_none(), "Island must NEVER magnetically snap to a wall");
        assert!((res.x - 1000.0).abs() < 1.0 && (res.z - 400.0).abs() < 1.0);

        // 2. Room boundary clamping including bar_overhang_mm (250mm) and 18mm end panels
        let mut isl_oob = isl.clone();
        isl_oob.x = 5.0; // left end panel at -13mm -> must clamp x to 18.0
        isl_oob.z = 100.0; // bar overhang at -150mm -> must clamp z to 250.0
        let res_oob = resolve_cabinet_placement(&isl_oob, &design, 180.0);
        assert!(res_oob.snapped_wall_id.is_none());
        assert!((res_oob.x - 18.0).abs() < 1.0, "expected x=18.0, got {}", res_oob.x);
        assert!((res_oob.z - 250.0).abs() < 1.0, "expected z=250.0, got {}", res_oob.z);

        // 3. Solid 3D collision resolution against a room column
        design.structures.push(RoomStructure {
            id: "col_1".into(),
            struct_type: StructureType::Column,
            name: "Orta Kolon".into(),
            x: 1600.0,
            y: 0.0,
            z: 1400.0,
            width: 300.0,
            height: 2700.0,
            depth: 300.0,
        });
        let mut isl_col = isl.clone();
        isl_col.x = 1000.0;
        isl_col.z = 1200.0; // overlaps column at [1600..1900, 1400..1700]
        let res_col = resolve_cabinet_placement(&isl_col, &design, 180.0);
        assert!(res_col.snapped_wall_id.is_none());
        assert!(!res_col.collided_with.is_empty(), "Island must detect collision with column");
        let mut resolved_isl = isl_col.clone();
        resolved_isl.x = res_col.x;
        resolved_isl.z = res_col.z;
        let col_bb = Aabb3D {
            min_x: 1600.0,
            max_x: 1900.0,
            min_y: 0.0,
            max_y: 2700.0,
            min_z: 1400.0,
            max_z: 1700.0,
        };
        assert!(
            !cabinet_world_aabb(&resolved_isl).intersects(&col_bb, 1.5),
            "Resolved Island must not overlap column"
        );
    }

    #[test]
    fn test_island_bar_overhang_countertop_and_clean_auto_trim_defaults() {
        let mut design = make_l_room();
        // Verify AutoTrimConfig::default() flags directly
        let def_trim = AutoTrimConfig::default();
        assert!(def_trim.enabled);
        assert!((def_trim.countertop_thickness - 38.0).abs() < 0.01);
        assert!((def_trim.countertop_overhang - 30.0).abs() < 0.01);
        assert!(def_trim.continuous_plinth);
        assert_eq!(def_trim.backsplash_height, 0.0);
        assert!(!def_trim.cornice_enabled);
        assert!(!def_trim.light_rail_enabled);

        design.cabinets.push(create_cabinet_from_preset(
            "b1",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "u1",
            CabinetCategory::Wall,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "isl_1",
            CabinetCategory::Island,
            1000.0,
            1400.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));

        let trim = generate_auto_trim(&design);
        assert_eq!(
            trim.boxes.iter().filter(|b| b.kind == 1).count(),
            0,
            "AutoTrimConfig::default() must emit zero backsplash (kind: 1)"
        );
        assert_eq!(
            trim.boxes.iter().filter(|b| b.kind == 2).count(),
            0,
            "AutoTrimConfig::default() must emit zero cornices (kind: 2)"
        );
        assert_eq!(
            trim.boxes.iter().filter(|b| b.kind == 3).count(),
            0,
            "AutoTrimConfig::default() must emit zero light rails (kind: 3)"
        );

        // Verify Island countertop bar overhang math:
        // d = 900 + 30 + 250 = 1180, cz = (900 + 30 - 250) * 0.5 = 340
        let isl_ct = trim
            .boxes
            .iter()
            .find(|b| b.kind == 0 && (b.x - 1000.0).abs() < 0.1)
            .expect("Island countertop TrimBox3D");
        assert!((isl_ct.d - 1180.0).abs() < 0.1, "expected ct_d=1180, got {}", isl_ct.d);
        assert!((isl_ct.cz - 340.0).abs() < 0.1, "expected cz=340, got {}", isl_ct.cz);

        // Even when backsplash_height > 0, Island must NEVER emit backsplash (kind: 1)
        design.auto_trim.backsplash_height = 50.0;
        let trim_bs = generate_auto_trim(&design);
        let bs_boxes: Vec<&TrimBox3D> = trim_bs.boxes.iter().filter(|b| b.kind == 1).collect();
        assert_eq!(bs_boxes.len(), 1, "only wall base cabinet gets backsplash, not free-standing Island");
        assert!((bs_boxes[0].x - 75.0).abs() < 0.1);
    }

    #[test]
    fn test_corner_wardrobe_magnetic_90_corner_snap() {
        let design = make_l_room();
        let mut cw = create_cabinet_from_preset(
            "cw_snap",
            CabinetCategory::CornerWardrobe,
            180.0,
            160.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cw.rotation_y = 45.0;
        let res = resolve_cabinet_placement(&cw, &design, 180.0);
        assert!(res.snapped_corner_id.is_some(), "CornerWardrobe must magnetically snap to 90° inner corner");
        assert!((res.x - 75.0).abs() < 1.0, "expected x=75.0, got {}", res.x);
        assert!((res.z - 75.0).abs() < 1.0, "expected z=75.0, got {}", res.z);
        assert_eq!(cabinet_end_panel_thicknesses(&cw), (0.0, 0.0));

        // Verify fallback corner_width_b = 1100.0 when corner_width_b == 0.0
        cw.x = res.x;
        cw.z = res.z;
        cw.rotation_y = res.rotation_y;
        cw.corner_width_b = 0.0;
        let bb = cabinet_world_aabb(&cw);
        assert!(((bb.max_x - bb.min_x) - 1100.0).abs() < 1.0);
        assert!(((bb.max_z - bb.min_z) - 1100.0).abs() < 1.0);
    }

    #[test]
    fn test_legacy_auto_trim_cornice_flag_does_not_emit_mystery_upper_slab() {
        let mut design = make_l_room();
        // Simulate legacy SQLite project with cornice_enabled & light_rail_enabled = true
        design.auto_trim.enabled = true;
        design.auto_trim.cornice_enabled = true;
        design.auto_trim.light_rail_enabled = true;
        design.auto_trim.continuous_plinth = true;

        let u1 = create_cabinet_from_preset(
            "u_leg",
            CabinetCategory::Wall,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        assert_eq!(u1.crown_mode, TrimJoinMode::None);
        assert_eq!(u1.light_rail_mode, TrimJoinMode::None);
        design.cabinets.push(u1);

        let trim = generate_auto_trim(&design);
        assert_eq!(
            trim.boxes.iter().filter(|b| b.kind == 2).count(),
            0,
            "Legacy cornice_enabled=true must emit ZERO crown boxes when cab.crown_mode == None"
        );
        assert_eq!(
            trim.boxes.iter().filter(|b| b.kind == 3).count(),
            0,
            "Legacy light_rail_enabled=true must emit ZERO light-rail boxes when cab.light_rail_mode == None"
        );

        // Also verify disabling Countertop (enabled=false) does NOT delete joined plinth or joined crown
        let b1 = create_cabinet_from_preset(
            "b_leg",
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets[0].crown_mode = TrimJoinMode::JoinedRun;
        design.cabinets.push(b1);
        design.auto_trim.enabled = false;

        let trim_no_ct = generate_auto_trim(&design);
        assert_eq!(trim_no_ct.boxes.iter().filter(|b| b.kind == 0 || b.kind == 1).count(), 0);
        assert_eq!(
            trim_no_ct.boxes.iter().filter(|b| b.kind == 4).count(),
            1,
            "Joined continuous plinth must still emit when Countertop is disabled"
        );
        assert!(
            trim_no_ct.boxes.iter().any(|b| b.kind == 2),
            "Joined crown must still emit when Countertop is disabled"
        );
    }

    #[test]
    fn test_joined_continuous_plinth_and_crown_runs_merge_adjacent_cabinets() {
        let mut design = make_l_room();

        // 1. Two adjacent Base cabinets (800mm + 600mm) + CornerLBase (900x900) on L-wall
        let mut corner = create_cabinet_from_preset(
            "c_l",
            CabinetCategory::CornerLBase,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        corner.rotation_y = 0.0;
        let b1 = create_cabinet_from_preset(
            "b1",
            CabinetCategory::Base,
            975.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let mut b2 = create_cabinet_from_preset(
            "b2",
            CabinetCategory::Drawer,
            1775.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        b2.width = 600.0;
        // Cabinet on Wall 2 (rot=90°, adjacent to CornerLBase Arm B at z=975)
        let mut b_w2 = create_cabinet_from_preset(
            "bw2",
            CabinetCategory::Base,
            75.0,
            1775.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        b_w2.width = 800.0;
        b_w2.rotation_y = 90.0;
        design.cabinets.extend([corner, b1, b2, b_w2]);

        // 2. Two adjacent upper Wall cabinets (800mm + 800mm) with JoinedRun crown + light rail
        let mut u1 = create_cabinet_from_preset(
            "u1",
            CabinetCategory::Wall,
            975.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        u1.crown_mode = TrimJoinMode::JoinedRun;
        u1.crown_height_mm = 60.0;
        u1.light_rail_mode = TrimJoinMode::JoinedRun;

        let mut u2 = create_cabinet_from_preset(
            "u2",
            CabinetCategory::Wall,
            1775.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        u2.crown_mode = TrimJoinMode::JoinedRun;
        u2.crown_height_mm = 60.0;
        u2.light_rail_mode = TrimJoinMode::JoinedRun;
        design.cabinets.extend([u1, u2]);

        let trim = generate_auto_trim(&design);

        // Plinth: Wall 1 (Corner Arm A + b1 + b2) merges into ONE plinth box; Wall 2 (Corner Arm B + bw2) merges into ONE plinth box!
        let plinths: Vec<&TrimBox3D> = trim.boxes.iter().filter(|b| b.kind == 4).collect();
        assert_eq!(plinths.len(), 2, "Expected 2 unified continuous plinth runs (Wall 1 + Wall 2), got {}", plinths.len());
        let w1_plinth = plinths.iter().find(|p| p.rotation_y.abs() < 2.0).expect("Wall 1 plinth");
        // Arm A starts at 560-45-9 = 506, runs to 900 (394mm) + 800 + 600 = 1794mm
        assert!((w1_plinth.w - 1794.0).abs() < 2.0, "Expected merged Wall 1 plinth w≈1794mm, got {}", w1_plinth.w);
        let w2_plinth = plinths.iter().find(|p| (p.rotation_y - 90.0).abs() < 2.0).expect("Wall 2 plinth");
        // Arm B starts at 560-45+9 = 524, runs to 900 (376mm) + 800 = 1176mm
        assert!((w2_plinth.w - 1176.0).abs() < 2.0, "Expected merged Wall 2 plinth w≈1176mm, got {}", w2_plinth.w);
        assert!(trim.joined_plinth_meters > 2.9 && trim.joined_plinth_meters < 3.1);

        // Crown: u1 + u2 merge into ONE front crown molding strip (d == 38.0, w >= 1600.0, NOT full-depth slab!)
        let crowns: Vec<&TrimBox3D> = trim.boxes.iter().filter(|b| b.kind == 2).collect();
        let front_crowns: Vec<&&TrimBox3D> = crowns.iter().filter(|c| (c.d - 38.0).abs() < 0.5).collect();
        assert_eq!(front_crowns.len(), 1, "Expected 1 merged front crown strip");
        assert!(front_crowns[0].w >= 1600.0 && front_crowns[0].w <= 1618.0, "Expected merged crown w≈1616, got {}", front_crowns[0].w);
        assert!((front_crowns[0].h - 60.0).abs() < 0.1);
        // Both outer ends of u1+u2 are exposed -> 2 side-return strips
        assert_eq!(crowns.len(), 3, "Expected 1 front crown strip + 2 exposed side returns");
        assert!(trim.joined_crown_meters > 2.0);

        // Light rail: u1 + u2 merge into ONE continuous front light rail (w == 1600.0, h == 30.0, d == 24.0)
        let lights: Vec<&TrimBox3D> = trim.boxes.iter().filter(|b| b.kind == 3).collect();
        assert_eq!(lights.len(), 1, "Expected 1 merged light rail strip");
        assert!((lights[0].w - 1600.0).abs() < 1.0);
        assert!((lights[0].h - 30.0).abs() < 0.1);
        assert!((lights[0].d - 24.0).abs() < 0.1);
    }

    #[test]
    fn test_corner_local_geometry_all_angles_and_diagonal_front() {
        let mut cab = create_cabinet_from_preset(
            "crn_geom",
            CabinetCategory::CornerLBase,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );

        // 1. Exact 90° backward-compatibility check
        let g90 = corner_local_geometry(&cab);
        assert!(!g90.is_diagonal);
        assert_eq!(g90.footprint_poly.len(), 6);
        assert!((g90.p0.x).abs() < 0.01 && (g90.p0.y).abs() < 0.01);
        assert!((g90.p1.x - 900.0).abs() < 0.01 && (g90.p1.y).abs() < 0.01);
        assert!((g90.p2.x - 900.0).abs() < 0.01 && (g90.p2.y - 560.0).abs() < 0.01);
        assert!((g90.p3.x - 560.0).abs() < 0.01 && (g90.p3.y - 560.0).abs() < 0.01);
        assert!((g90.p4.x - 560.0).abs() < 0.01 && (g90.p4.y - 900.0).abs() < 0.01);
        assert!((g90.p5.x).abs() < 0.01 && (g90.p5.y - 900.0).abs() < 0.01);
        assert!((segment_rot_y_deg(g90.p4, g90.p3) - 90.0).abs() < 0.05);

        // 2. Sweep 60°, 75°, 90°, 105°, 120°, 135°, 150° (both mitered and diagonal_front)
        for &ang in &[60.0_f32, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0] {
            for &diag in &[false, true] {
                cab.corner_angle_deg = ang;
                cab.corner_diagonal_front = diag;
                let g = corner_local_geometry(&cab);
                let expected_len = if g.is_diagonal { 5 } else { 6 };
                assert_eq!(g.footprint_poly.len(), expected_len, "angle={} diag={}", ang, diag);
                if diag {
                    assert!(g.is_diagonal, "explicit diagonal must be 5-point at angle={}", ang);
                }
                let area = polygon_signed_area_2d(&g.footprint_poly);
                assert!(
                    area > 100_000.0,
                    "footprint must have positive non-degenerate area at angle={} diag={}: area={}",
                    ang,
                    diag,
                    area
                );
                // Verify p2->p4 cross product > 0 (outward normal points away from p0)
                let cross24 = g.p2.x * g.p4.y - g.p2.y * g.p4.x;
                assert!(
                    cross24 > 1000.0,
                    "p2/p4 must not cross at angle={} diag={}: cross={}",
                    ang,
                    diag,
                    cross24
                );
                let ct = corner_countertop_poly(&cab, 30.0);
                assert!(ct.len() == 5 || ct.len() == 6);
                assert!(polygon_signed_area_2d(&ct) > area);
            }
        }
    }

    #[test]
    fn test_compute_room_floor_polygon_and_custom_corner_angles() {
        // 1. RoomShape::Angled (45° chamfered corner -> two 135° inner corners, 5-point pentagon floor!)
        let mut angled = RoomDesign::default();
        create_room_template(&mut angled, RoomShape::Angled, 4000.0, 3200.0, 2700.0);
        let poly = compute_room_floor_polygon(&angled);
        assert_eq!(poly.len(), 5, "Angled 45° room must have 5-point pentagon floor, got {:?}", poly);
        // Chamfered corner (0, 0) must NOT be a vertex of the floor polygon
        assert!(
            !poly.iter().any(|p| p.x.abs() < 10.0 && p.y.abs() < 10.0),
            "Chamfered (0,0) triangle must be excluded from floor polygon: {:?}",
            poly
        );
        let ch = (4000.0_f32.min(3200.0) * 0.26).round();
        let expected_area = 4000.0 * 3200.0 - 0.5 * ch * ch;
        let actual_area = polygon_signed_area_2d(&poly);
        assert!(
            (actual_area - expected_area).abs() < 50.0,
            "Expected area {}, got {}",
            expected_area,
            actual_area
        );

        // Verify detect_wall_corners finds both 135° inner corners + 90° corner
        let corners = detect_wall_corners(&angled);
        let c135: Vec<&WallCorner> = corners
            .iter()
            .filter(|c| c.is_inner_corner && (c.angle_deg - 135.0).abs() < 0.5)
            .collect();
        assert_eq!(c135.len(), 2, "Expected 2 inner 135° corners in Angled room, got {:?}", corners);

        // Verify magnetic corner snap adapts corner angle to 135°!
        let mut cb = create_cabinet_from_preset(
            "cb_135",
            CabinetCategory::CornerLBase,
            c135[0].inner_pt.x + 60.0,
            c135[0].inner_pt.y + 60.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let snap_res = resolve_cabinet_placement(&cb, &angled, 180.0);
        assert!(snap_res.snapped_corner_id.is_some());
        assert!(
            (snap_res.snapped_corner_angle_deg.unwrap_or(0.0) - 135.0).abs() < 0.5,
            "Expected snapped_corner_angle_deg ≈ 135.0, got {:?}",
            snap_res.snapped_corner_angle_deg
        );
        cb.x = snap_res.x;
        cb.z = snap_res.z;
        cb.rotation_y = snap_res.rotation_y;
        cb.corner_angle_deg = snap_res.snapped_corner_angle_deg.unwrap();

        // Verify generate_auto_trim emits ONE single polygon countertop for CornerLBase at 135°
        angled.cabinets.push(cb);
        let trim = generate_auto_trim(&angled);
        let cts: Vec<&TrimBox3D> = trim.boxes.iter().filter(|b| b.kind == 0).collect();
        assert_eq!(cts.len(), 1, "CornerLBase must emit 1 unified polygon countertop");
        assert_eq!(cts[0].poly.len(), 6, "135° CornerLBase countertop must have 6 polygon vertices");

        // 2. create_room_with_corner_angle for 60°, 75°, 120°, 150°
        for &target_ang in &[60.0_f32, 75.0, 120.0, 150.0] {
            let mut custom = RoomDesign::default();
            create_room_with_corner_angle(&mut custom, 4000.0, 3200.0, 2700.0, target_ang);
            let cs = detect_wall_corners(&custom);
            assert!(
                cs.iter().any(|c| c.is_inner_corner && (c.angle_deg - target_ang).abs() < 0.6),
                "create_room_with_corner_angle({}) did not produce matching inner corner: {:?}",
                target_ang,
                cs
            );
            let fp = compute_room_floor_polygon(&custom);
            assert!(fp.len() >= 4 && polygon_signed_area_2d(&fp) > 1_000_000.0);
        }

        // 3. set_wall_corner_angle dynamically edits corner angle from 90° -> 120° -> 75°
        let mut editable = make_l_room();
        let init_c = detect_wall_corners(&editable);
        assert_eq!(init_c.len(), 1);
        let cid = init_c[0].id.clone();
        assert!(set_wall_corner_angle(&mut editable, &cid, 120.0));
        let after_120 = detect_wall_corners(&editable);
        assert!(
            (after_120[0].angle_deg - 120.0).abs() < 0.6,
            "Expected 120° after edit, got {}",
            after_120[0].angle_deg
        );
        assert!(set_wall_corner_angle(&mut editable, &cid, 75.0));
        let after_75 = detect_wall_corners(&editable);
        assert!(
            (after_75[0].angle_deg - 75.0).abs() < 0.6,
            "Expected 75° after edit, got {}",
            after_75[0].angle_deg
        );
    }

    #[test]
    fn test_countertop_cutout_rect_and_stone_fabricator_dxf() {
        let mut design = make_l_room();
        let sink = create_cabinet_from_preset(
            "s1",
            CabinetCategory::Sink,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let hob = create_cabinet_from_preset(
            "h1",
            CabinetCategory::Hob,
            875.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let base = create_cabinet_from_preset(
            "b1",
            CabinetCategory::Base,
            1675.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets = vec![sink, hob, base];

        let trim = generate_auto_trim(&design);
        let cts: Vec<&TrimBox3D> = trim.boxes.iter().filter(|b| b.kind == 0).collect();
        assert_eq!(cts.len(), 3);

        let sink_ct = cts.iter().find(|b| b.cutout == ApplianceType::Sink).expect("sink ct");
        let [scx, scz, scw, scd] = sink_ct.cutout_rect.expect("sink cutout_rect");
        assert!(scx.abs() < 0.01 && scz.abs() < 0.01);
        assert!((scw - 528.0).abs() < 1.0 && (scd - 354.0).abs() < 1.0);

        let hob_ct = cts.iter().find(|b| b.cutout == ApplianceType::Hob).expect("hob ct");
        let [_, _, hcw, hcd] = hob_ct.cutout_rect.expect("hob cutout_rect");
        assert!((hcw - 560.0).abs() < 1.0 && (hcd - 424.8).abs() < 1.0);

        let base_ct = cts.iter().find(|b| b.cutout == ApplianceType::None).expect("base ct");
        assert!(base_ct.cutout_rect.is_none());

        let dxf = export_countertop_fabricator_dxf(&design);
        assert!(dxf.contains("AC1009"));
        assert!(dxf.contains("TEZGAH_DIS"));
        assert!(dxf.contains("EVYE_KESIM"));
        assert!(dxf.contains("OCAK_KESIM"));
        assert!(dxf.contains("BATARYA_DELIK"));
        assert!(dxf.contains("OLCU"));
        assert!(dxf.contains("CIRCLE"));
        assert!(dxf.contains("EOF"));
    }
}
