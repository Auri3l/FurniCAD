use super::app_state::{AppState, RenderMode3D, Selection};
use super::cad_camera::{
    render_viewcube_gizmo, screen_to_ray_mat, CadCamera, CadNavPreset, ProjectionMode, Ray3D,
};
use super::gl3d::{capture_viewport_png, GlRenderer, GlSceneData, MatProps, Vert};
use crate::core::cabinet_engine::{convert_cabinet_category, generate_cabinet_parts};
use crate::core::custom_solid::{build_filleted_polygon, polygon_bounds};
use crate::core::i18n::{is_en, tr};
use crate::core::room_engine::*;
use crate::core::types::*;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
use eframe::egui_glow;
use glam::{Mat4, Vec3};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
enum DragTarget {
    None,
    Orbit,
    Pan,
    Cabinet { id: String, grab_offset_x: f32, grab_offset_z: f32, grab_offset_y: f32, start_y_px: f32 },
    GizmoAxis {
        id: String,
        axis: u8, // 0=X, 1=Y, 2=Z
        start_cab_pos: Vec3,
        start_pointer: Pos2,
        screen_dir: Vec2,
        mm_per_px: f32,
    },
    GizmoRotate {
        id: String,
        start_rot: f32,
        center_scr: Pos2,
        start_angle: f32,
    },
    HoodFasciaHandle {
        id: String,
        handle_kind: u8, // 0=TopHeight, 1=BottomOffset, 2=FrontOffset
        start_val: f32,
        start_pointer: Pos2,
        screen_dir: Vec2,
        mm_per_px: f32,
    },
    Fixture { id: String, wall_id: String },
    Structure {
        id: String,
        grab_offset_x: f32,
        grab_offset_z: f32,
        grab_offset_y: f32,
        start_y_px: f32,
    },
}

/// Snaps and clamps a RoomStructure's (x, z) inside room bounds `[0 .. width - w] × [0 .. depth - d]`.
/// When `snap_enabled` is true, snaps to `grid_step_mm` (default 50mm) and to nearby wall inner faces
/// or room boundaries within `wall_snap_mm`.
pub(crate) fn snap_structure_xz(
    raw_x: f32,
    raw_z: f32,
    width: f32,
    depth: f32,
    design: &RoomDesign,
    snap_enabled: bool,
    grid_step_mm: f32,
    wall_snap_mm: f32,
) -> (f32, f32) {
    let max_x = (design.width - width).max(0.0);
    let max_z = (design.depth - depth).max(0.0);
    let mut nx = raw_x;
    let mut nz = raw_z;

    if snap_enabled {
        let step = if grid_step_mm > 0.0 { grid_step_mm } else { 50.0 };
        nx = (nx / step).round() * step;
        nz = (nz / step).round() * step;

        let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
        let mut x_cands = vec![0.0_f32, max_x];
        let mut z_cands = vec![0.0_f32, max_z];
        for w in &design.walls {
            let info = wall_geom_info(w, rcx, rcz);
            let half_t = w.thickness * 0.5;
            if (w.x1 - w.x2).abs() < 1.0 {
                let inner_x = w.x1 + info.nx * half_t;
                if info.nx > 0.5 {
                    x_cands.push(inner_x);
                } else if info.nx < -0.5 {
                    x_cands.push(inner_x - width);
                }
            } else if (w.y1 - w.y2).abs() < 1.0 {
                let inner_z = w.y1 + info.ny * half_t;
                if info.ny > 0.5 {
                    z_cands.push(inner_z);
                } else if info.ny < -0.5 {
                    z_cands.push(inner_z - depth);
                }
            }
        }

        let mut best_dx = wall_snap_mm + 0.001;
        let mut snapped_x = nx;
        for cx in x_cands {
            let clamped = cx.clamp(0.0, max_x);
            let d = (raw_x - clamped).abs();
            if d < best_dx {
                best_dx = d;
                snapped_x = clamped;
            }
        }
        nx = snapped_x;

        let mut best_dz = wall_snap_mm + 0.001;
        let mut snapped_z = nz;
        for cz in z_cands {
            let clamped = cz.clamp(0.0, max_z);
            let d = (raw_z - clamped).abs();
            if d < best_dz {
                best_dz = d;
                snapped_z = clamped;
            }
        }
        nz = snapped_z;
    }

    (nx.clamp(0.0, max_x).round(), nz.clamp(0.0, max_z).round())
}

pub struct Viewport3DState {
    pub cam: CadCamera,
    drag: DragTarget,
    right_down_pos: Option<Pos2>,
    context_menu_open: bool,
    context_menu_pos: Pos2,
    context_target: Selection,
    context_subpart: Option<Part3DRole>,
    context_subpart_is_left: Option<bool>,
    hood_bar_rect: Option<Rect>,
    renderer: Option<Arc<Mutex<GlRenderer>>>,
    pending_screenshot: Option<PathBuf>,
    screenshot_result: Arc<Mutex<Option<Result<String, String>>>>,
}

impl Default for Viewport3DState {
    fn default() -> Self {
        Self {
            cam: CadCamera::default(),
            drag: DragTarget::None,
            right_down_pos: None,
            context_menu_open: false,
            context_menu_pos: Pos2::ZERO,
            context_target: Selection::None,
            context_subpart: None,
            context_subpart_is_left: None,
            hood_bar_rect: None,
            renderer: None,
            pending_screenshot: None,
            screenshot_result: Arc::new(Mutex::new(None)),
        }
    }
}

pub fn screen_to_ray(pos: Pos2, rect: Rect, inv_vp: Mat4) -> Ray3D {
    screen_to_ray_mat(pos, rect, inv_vp)
}

pub fn ray_aabb_intersect(ray: &Ray3D, aabb: &Aabb3D) -> Option<f32> {
    let s = 0.001_f32;
    let bmin = [aabb.min_x * s, aabb.min_y * s, aabb.min_z * s];
    let bmax = [aabb.max_x * s, aabb.max_y * s, aabb.max_z * s];
    let ro = ray.origin.to_array();
    let rd = ray.dir.to_array();
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;
    for i in 0..3 {
        if rd[i].abs() < 1e-6 {
            if ro[i] < bmin[i] || ro[i] > bmax[i] {
                return None;
            }
        } else {
            let t1 = (bmin[i] - ro[i]) / rd[i];
            let t2 = (bmax[i] - ro[i]) / rd[i];
            tmin = tmin.max(t1.min(t2));
            tmax = tmax.min(t1.max(t2));
        }
    }
    if tmax >= tmin.max(0.0) { Some(tmin.max(0.0)) } else { None }
}

fn ray_plane_y(ray: &Ray3D, plane_y_m: f32) -> Option<Vec3> {
    if ray.dir.y.abs() < 1e-5 { return None; }
    let t = (plane_y_m - ray.origin.y) / ray.dir.y;
    if t < 0.0 { return None; }
    Some(ray.origin + ray.dir * t)
}

fn rgba_f(c: [u8; 4], alpha_override: Option<f32>) -> [f32; 4] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, alpha_override.unwrap_or(c[3] as f32 / 255.0)]
}

fn mat_color(
    mats: &[MaterialItem],
    snapshots: &std::collections::HashMap<String, MaterialSnapshot>,
    id: &str,
) -> [f32; 4] {
    match id {
        "metal_chrome" => [0.84, 0.87, 0.92, 1.0],
        "leg_chrome" => [0.84, 0.86, 0.90, 1.0],
        "leg_black" => [0.12, 0.13, 0.15, 1.0],
        "leg_wood" => [0.72, 0.56, 0.38, 1.0],
        "leg_brass" => [0.82, 0.68, 0.34, 1.0],
        "app_dark" => [0.09, 0.11, 0.15, 1.0],
        "app_inox" => [0.76, 0.79, 0.83, 1.0],
        "app_white" => [0.95, 0.96, 0.98, 1.0],
        "glass_clear" => [0.62, 0.86, 0.98, 0.34],
        "glass_smoked" => [0.24, 0.30, 0.38, 0.48],
        _ => mats
            .iter()
            .find(|m| m.id == id)
            .map(|m| rgba_f(m.color, None))
            .or_else(|| snapshots.get(id).map(|s| rgba_f(s.color, None)))
            .unwrap_or([0.82, 0.84, 0.88, 1.0]),
    }
}

fn hood_finish_visual(finish: HoodFinish) -> ([f32; 4], MatProps) {
    match finish {
        HoodFinish::Inox => ([0.76, 0.79, 0.83, 1.0], MatProps::metal()),
        HoodFinish::MatteBlack => ([0.10, 0.11, 0.13, 1.0], MatProps::new(0.40, 0.14, 0.0)),
        HoodFinish::WhiteGlass => ([0.95, 0.96, 0.98, 1.0], MatProps::lacquer()),
    }
}

fn signed_area_2d(pts: &[(f32, f32)]) -> f32 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut sum = 0.0_f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        sum += a.0 * b.1 - b.0 * a.1;
    }
    sum * 0.5
}

fn ensure_pos_winding_2d(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = pts.to_vec();
    if signed_area_2d(&out) < 0.0 {
        out.reverse();
    }
    out
}

fn cross2d(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn point_in_tri_2d(p: (f32, f32), a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    cross2d(a, b, p) >= -1e-6 && cross2d(b, c, p) >= -1e-6 && cross2d(c, a, p) >= -1e-6
}

fn point_in_poly_2d(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersects = ((yi > p.1) != (yj > p.1))
            && (p.0 < (xj - xi) * (p.1 - yi) / (yj - yi + 1e-12) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Ear-clipping triangulation for any simple convex or concave 2D polygon with positive signed area.
fn triangulate_polygon_2d(pts: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = n * n + 8;

    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let m = idx.len();
        let mut clipped = false;

        for pass in 0..2 {
            for i in 0..m {
                let ip = idx[(i + m - 1) % m];
                let ic = idx[i];
                let inx = idx[(i + 1) % m];
                let (a, b, c) = (pts[ip], pts[ic], pts[inx]);
                let cr = cross2d(a, b, c);
                let ok_angle = if pass == 0 { cr > 1e-7 } else { cr >= -1e-6 };
                if !ok_angle {
                    continue;
                }
                let mut any_inside = false;
                for (k, &ik) in idx.iter().enumerate() {
                    if k == i || k == (i + m - 1) % m || k == (i + 1) % m {
                        continue;
                    }
                    if point_in_tri_2d(pts[ik], a, b, c) {
                        any_inside = true;
                        break;
                    }
                }
                if !any_inside {
                    tris.push([ip, ic, inx]);
                    idx.remove(i);
                    clipped = true;
                    break;
                }
            }
            if clipped {
                break;
            }
        }
        if !clipped {
            break;
        }
    }

    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    } else if idx.len() > 3 {
        for i in 1..(idx.len() - 1) {
            tris.push([idx[0], idx[i], idx[i + 1]]);
        }
    }
    tris
}

fn offset_poly_outward_2d(pts: &[(f32, f32)], offset: f32) -> Vec<(f32, f32)> {
    let pos = ensure_pos_winding_2d(pts);
    let n = pos.len();
    if n < 3 {
        return pos;
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let prev = pos[(i + n - 1) % n];
        let cur = pos[i];
        let next = pos[(i + 1) % n];
        let d1x = cur.0 - prev.0;
        let d1y = cur.1 - prev.1;
        let l1 = d1x.hypot(d1y).max(1e-6);
        let n1 = (d1y / l1, -d1x / l1);

        let d2x = next.0 - cur.0;
        let d2y = next.1 - cur.1;
        let l2 = d2x.hypot(d2y).max(1e-6);
        let n2 = (d2y / l2, -d2x / l2);

        let bx = n1.0 + n2.0;
        let by = n1.1 + n2.1;
        let bl = bx.hypot(by);
        if bl < 1e-4 {
            out.push((cur.0 + n1.0 * offset, cur.1 + n1.1 * offset));
        } else {
            let ux = bx / bl;
            let uy = by / bl;
            let denom = (ux * n1.0 + uy * n1.1).abs().max(0.45);
            let dist = (offset / denom).min(offset * 2.2);
            out.push((cur.0 + ux * dist, cur.1 + uy * dist));
        }
    }
    out
}

/// Emits a vertical-axis (Y) extruded prism using ear-clipping triangulation so BOTH convex and
/// concave polygons (L-shaped corners, 5-pt/6-pt countertops, angled/custom room floors) render cleanly.
#[allow(clippy::too_many_arguments)]
fn add_prism_y_triangulated(
    scene: &mut GlSceneData,
    xform: Mat4,
    pts_2d: &[(f32, f32)],
    y_top: f32,
    depth: f32,
    fill: [f32; 4],
    edge: [f32; 4],
    mat: MatProps,
    draw_fill: bool,
    draw_edges: bool,
) {
    if pts_2d.len() < 3 {
        return;
    }
    let pts = ensure_pos_winding_2d(pts_2d);
    let n = pts.len();
    let y_bot = y_top - depth;
    let n_up = xform.transform_vector3(Vec3::Y).normalize_or_zero();
    let n_dn = -n_up;
    let m = [mat.roughness, mat.metallic, mat.pattern, mat.edge_seam];

    let push_tri = |scene: &mut GlSceneData,
                    a: Vec3,
                    b: Vec3,
                    c: Vec3,
                    uva: [f32; 2],
                    uvb: [f32; 2],
                    uvc: [f32; 2],
                    norm: Vec3| {
        let nv = norm.to_array();
        let target = if fill[3] < 0.99 {
            &mut scene.transparent_verts
        } else {
            &mut scene.opaque_verts
        };
        target.push(Vert { pos: a.to_array(), normal: nv, color: fill, mat: m, uv: uva });
        target.push(Vert { pos: b.to_array(), normal: nv, color: fill, mat: m, uv: uvb });
        target.push(Vert { pos: c.to_array(), normal: nv, color: fill, mat: m, uv: uvc });
    };

    if draw_fill {
        let tris = triangulate_polygon_2d(&pts);
        for [i0, i1, i2] in tris {
            let p0 = pts[i0];
            let p1 = pts[i1];
            let p2 = pts[i2];
            let t0 = xform.transform_point3(Vec3::new(p0.0, y_top, p0.1));
            let t1 = xform.transform_point3(Vec3::new(p1.0, y_top, p1.1));
            let t2 = xform.transform_point3(Vec3::new(p2.0, y_top, p2.1));
            push_tri(scene, t0, t2, t1, [0.5, 0.5], [0.5, 0.5], [0.5, 0.5], n_up);

            let b0 = xform.transform_point3(Vec3::new(p0.0, y_bot, p0.1));
            let b1 = xform.transform_point3(Vec3::new(p1.0, y_bot, p1.1));
            let b2 = xform.transform_point3(Vec3::new(p2.0, y_bot, p2.1));
            push_tri(scene, b0, b1, b2, [0.5, 0.5], [0.5, 0.5], [0.5, 0.5], n_dn);
        }
    }

    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let ta = xform.transform_point3(Vec3::new(a.0, y_top, a.1));
        let tb = xform.transform_point3(Vec3::new(b.0, y_top, b.1));
        let ba = xform.transform_point3(Vec3::new(a.0, y_bot, a.1));
        let bb = xform.transform_point3(Vec3::new(b.0, y_bot, b.1));
        if draw_fill {
            let sn = (tb - ta).cross(bb - ta).normalize_or_zero();
            push_tri(scene, ta, tb, bb, [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], sn);
            push_tri(scene, ta, bb, ba, [0.0, 0.0], [1.0, 1.0], [0.0, 1.0], sn);
        }
        if draw_edges {
            scene.add_line(ta, tb, edge);
            scene.add_line(ba, bb, edge);
            scene.add_line(ta, ba, edge);
        }
    }
}

/// Emits a smooth 2-ring feathered contact shadow on the floor for any arbitrary-angle polygon footprint.
fn add_poly_floor_shadow(scene: &mut GlSceneData, xform: Mat4, pts_2d: &[(f32, f32)], alpha: f32) {
    if pts_2d.len() < 3 {
        return;
    }
    let inner = ensure_pos_winding_2d(pts_2d);
    let mid = offset_poly_outward_2d(&inner, 0.055);
    let outer = offset_poly_outward_2d(&inner, 0.14);
    let tris = triangulate_polygon_2d(&inner);

    let y = 0.0025_f32;
    let to_world = |p: (f32, f32)| {
        let mut w = xform.transform_point3(Vec3::new(p.0, 0.0, p.1));
        w.y = y;
        w
    };
    let in_w: Vec<Vec3> = inner.iter().copied().map(to_world).collect();
    let mid_w: Vec<Vec3> = mid.iter().copied().map(to_world).collect();
    let out_w: Vec<Vec3> = outer.iter().copied().map(to_world).collect();

    let c_in = [0.06, 0.07, 0.10, alpha];
    let c_mid = [0.06, 0.07, 0.10, alpha * 0.42];
    let c_out = [0.06, 0.07, 0.10, 0.0];
    let norm = [0.0, 1.0, 0.0];
    let mat = [1.0, 0.0, 0.0, 0.0];
    let mut push_v = |p: Vec3, col: [f32; 4]| {
        scene.shadow_verts.push(Vert { pos: p.to_array(), normal: norm, color: col, mat, uv: [0.5, 0.5] });
    };

    for [i0, i1, i2] in tris {
        push_v(in_w[i0], c_in);
        push_v(in_w[i2], c_in);
        push_v(in_w[i1], c_in);
    }

    let n = inner.len();
    for i in 0..n {
        let j = (i + 1) % n;
        // Ring 1: inner -> mid
        push_v(in_w[i], c_in);
        push_v(mid_w[i], c_mid);
        push_v(mid_w[j], c_mid);
        push_v(in_w[i], c_in);
        push_v(mid_w[j], c_mid);
        push_v(in_w[j], c_in);
        // Ring 2: mid -> outer
        push_v(mid_w[i], c_mid);
        push_v(out_w[i], c_out);
        push_v(out_w[j], c_out);
        push_v(mid_w[i], c_mid);
        push_v(out_w[j], c_out);
        push_v(mid_w[j], c_mid);
    }
}

/// Exact ray vs vertical-axis extruded polygon prism intersection (prevents false AABB hits in front
/// of concave/diagonal corner cabinets).
fn ray_prism_y_intersect(
    ray: &Ray3D,
    prism_xf: Mat4,
    pts_m: &[(f32, f32)],
    y_top: f32,
    depth: f32,
) -> Option<f32> {
    if pts_m.len() < 3 {
        return None;
    }
    let inv = prism_xf.inverse();
    let ro = inv.transform_point3(ray.origin);
    let rd = inv.transform_vector3(ray.dir);
    let y_bot = y_top - depth.max(0.004);
    let mut best_t = f32::INFINITY;

    if rd.y.abs() > 1e-6 {
        for plane_y in [y_top, y_bot] {
            let t = (plane_y - ro.y) / rd.y;
            if t >= 0.0 && t < best_t {
                let hx = ro.x + t * rd.x;
                let hz = ro.z + t * rd.z;
                if point_in_poly_2d((hx, hz), pts_m) {
                    best_t = t;
                }
            }
        }
    }

    let n = pts_m.len();
    for i in 0..n {
        let a = pts_m[i];
        let b = pts_m[(i + 1) % n];
        let ex = b.0 - a.0;
        let ez = b.1 - a.1;
        let denom = rd.x * ez - rd.z * ex;
        if denom.abs() < 1e-7 {
            continue;
        }
        let qx = a.0 - ro.x;
        let qz = a.1 - ro.z;
        let t = (qx * ez - qz * ex) / denom;
        if t < 0.0 || t >= best_t {
            continue;
        }
        let u = (qx * rd.z - qz * rd.x) / denom;
        if !(-1e-4..=1.0 + 1e-4).contains(&u) {
            continue;
        }
        let hy = ro.y + t * rd.y;
        if hy >= y_bot - 1e-4 && hy <= y_top + 1e-4 {
            best_t = t;
        }
    }

    if best_t.is_finite() { Some(best_t) } else { None }
}

/// Computes local cabinet-space exploded-view displacement (in meters) for a 3D part box.
pub fn exploded_part_offset_m(b: &Part3DBox, cab: &CabinetModule, explode_pct: f32) -> Vec3 {
    if explode_pct <= 0.0 {
        return Vec3::ZERO;
    }
    let ex = (explode_pct.clamp(0.0, 100.0) / 100.0) * 0.24;
    if is_glass_side_panel_box(b, cab.width) {
        let sx = if b.cx < cab.width * 0.5 { -1.0 } else { 1.0 };
        return Vec3::new(sx * ex * 1.8, 0.0, 0.0);
    }
    match b.role {
        Part3DRole::SideLeft => Vec3::new(-ex, 0.0, 0.0),
        Part3DRole::SideRight => Vec3::new(ex, 0.0, 0.0),
        Part3DRole::EndPanel => {
            let sx = if b.cx < cab.width * 0.5 { -1.0 } else { 1.0 };
            Vec3::new(sx * ex * 1.8, 0.0, 0.0)
        }
        Part3DRole::Door | Part3DRole::Drawer | Part3DRole::Glass => {
            let v = Vec3::new(0.0, 0.0, ex * 1.4);
            if b.rot_y_deg.abs() > 1e-4 {
                Mat4::from_rotation_y(b.rot_y_deg.to_radians()).transform_vector3(v)
            } else {
                v
            }
        }
        Part3DRole::Back => {
            let v = Vec3::new(0.0, 0.0, -ex * 1.2);
            if b.rot_y_deg.abs() > 1e-4 {
                Mat4::from_rotation_y(b.rot_y_deg.to_radians()).transform_vector3(v)
            } else {
                v
            }
        }
        Part3DRole::Plinth | Part3DRole::Leg => Vec3::new(0.0, -ex, 0.0),
        Part3DRole::Crown => Vec3::new(0.0, ex * 0.9, 0.0),
        Part3DRole::LightRail => Vec3::new(0.0, -ex * 0.5, 0.0),
        Part3DRole::HoodFascia => Vec3::new(0.0, 0.0, ex * 1.3),
        Part3DRole::HoodRail => Vec3::new(0.0, 0.0, ex * 0.6),
        Part3DRole::HoodDuct => Vec3::new(0.0, ex * 0.8, 0.0),
        Part3DRole::Shelf | Part3DRole::GlassShelf => Vec3::new(0.0, 0.0, ex * 0.6),
        Part3DRole::Body => {
            if b.poly.len() >= 3 && b.poly_plane == 1 {
                if b.poly_origin[1] >= cab.height * 0.5 {
                    Vec3::new(0.0, ex, 0.0)
                } else {
                    Vec3::new(0.0, -ex * 0.5, 0.0)
                }
            } else if b.h <= 60.0 && b.h < b.w {
                if b.cy >= cab.height * 0.5 {
                    Vec3::new(0.0, ex, 0.0)
                } else {
                    Vec3::new(0.0, -ex * 0.5, 0.0)
                }
            } else if b.d <= 30.0 && b.h <= 120.0 && b.cy >= cab.height * 0.5 {
                // Upright 100mm vertical top connecting rails (Sink)
                Vec3::new(0.0, ex, 0.0)
            } else {
                Vec3::ZERO
            }
        }
        Part3DRole::Rod | Part3DRole::Appliance => Vec3::new(0.0, 0.0, ex * 0.4),
    }
}

#[derive(Clone, Copy)]
struct VpChromePalette {
    dark: bool,
    toolbar_bg: Color32,
    toolbar_border: Color32,
    popup_bg: Color32,
    popup_border: Color32,
    card_bg: Color32,
    card_border: Color32,
    badge_bg: Color32,
    chip_bg: Color32,
    chip_border: Color32,
    chip_text: Color32,
    text_primary: Color32,
    text_muted: Color32,
    accent: Color32,
    cyan: Color32,
    emerald: Color32,
    indigo: Color32,
    danger: Color32,
    status_bg: Color32,
    status_border: Color32,
    status_text: Color32,
    warn_text: Color32,
    canvas_cad_bg: Color32,
}

impl VpChromePalette {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                toolbar_bg: Color32::from_rgb(20, 27, 40),
                toolbar_border: Color32::from_rgb(42, 54, 74),
                popup_bg: Color32::from_rgb(16, 22, 33),
                popup_border: Color32::from_rgb(56, 72, 98),
                card_bg: Color32::from_rgb(23, 31, 46),
                card_border: Color32::from_rgb(44, 57, 78),
                badge_bg: Color32::from_rgb(30, 41, 59),
                chip_bg: Color32::from_rgb(30, 41, 59),
                chip_border: Color32::from_rgb(56, 70, 94),
                chip_text: Color32::from_rgb(203, 213, 225),
                text_primary: Color32::from_rgb(241, 245, 249),
                text_muted: Color32::from_rgb(148, 163, 184),
                accent: Color32::from_rgb(245, 158, 11),
                cyan: Color32::from_rgb(56, 189, 248),
                emerald: Color32::from_rgb(16, 185, 129),
                indigo: Color32::from_rgb(129, 140, 248),
                danger: Color32::from_rgb(239, 68, 68),
                status_bg: Color32::from_black_alpha(188),
                status_border: Color32::from_rgb(42, 54, 74),
                status_text: Color32::from_rgb(185, 197, 214),
                warn_text: Color32::from_rgb(251, 191, 36),
                canvas_cad_bg: Color32::from_rgb(13, 18, 28),
            }
        } else {
            Self {
                dark: false,
                toolbar_bg: Color32::from_rgb(244, 246, 249),
                toolbar_border: Color32::from_rgb(200, 205, 213),
                popup_bg: Color32::from_rgb(252, 253, 255),
                popup_border: Color32::from_rgb(176, 185, 198),
                card_bg: Color32::from_rgb(245, 247, 250),
                card_border: Color32::from_rgb(206, 213, 224),
                badge_bg: Color32::from_rgb(232, 236, 242),
                chip_bg: Color32::from_rgb(255, 255, 255),
                chip_border: Color32::from_rgb(196, 203, 214),
                chip_text: Color32::from_rgb(26, 29, 33),
                text_primary: Color32::from_rgb(26, 29, 33),
                text_muted: Color32::from_rgb(90, 101, 119),
                accent: Color32::from_rgb(0, 103, 192),
                cyan: Color32::from_rgb(2, 132, 199),
                emerald: Color32::from_rgb(16, 124, 16),
                indigo: Color32::from_rgb(79, 70, 229),
                danger: Color32::from_rgb(196, 43, 28),
                status_bg: Color32::from_rgba_unmultiplied(248, 250, 252, 232),
                status_border: Color32::from_rgb(196, 203, 214),
                status_text: Color32::from_rgb(42, 50, 64),
                warn_text: Color32::from_rgb(180, 83, 9),
                canvas_cad_bg: Color32::from_rgb(24, 32, 44),
            }
        }
    }
}

fn mat_props_for(mats: &[MaterialItem], id: &str) -> MatProps {
    match id {
        "metal_chrome" | "app_inox" | "leg_chrome" | "leg_brass" => MatProps::metal(),
        "leg_black" => MatProps::new(0.45, 0.25, 0.0),
        "leg_wood" => MatProps::grain_wood(),
        "app_dark" => MatProps::glossy_dark(),
        "app_white" => MatProps::lacquer(),
        "glass_clear" | "glass_smoked" | "mat_cam_6" | "mat_cam_fume_6" => MatProps::glass(),
        _ => {
            if mats.iter().find(|m| m.id == id).map(|m| m.has_grain).unwrap_or(false) {
                MatProps::grain_wood()
            } else {
                MatProps::lacquer()
            }
        }
    }
}

fn is_glass_side_panel_box(b: &Part3DBox, cab_width: f32) -> bool {
    b.role == Part3DRole::Glass && (b.cx < 0.0 || b.cx > cab_width)
}

fn ray_obb_intersect(ray: &Ray3D, box_xf: Mat4, half: Vec3) -> Option<f32> {
    let inv = box_xf.inverse();
    let ro = inv.transform_point3(ray.origin).to_array();
    let rd = inv.transform_vector3(ray.dir).to_array();
    let bmin = [-half.x, -half.y, -half.z];
    let bmax = [half.x, half.y, half.z];
    let mut tmin = f32::NEG_INFINITY;
    let mut tmax = f32::INFINITY;
    for i in 0..3 {
        if rd[i].abs() < 1e-6 {
            if ro[i] < bmin[i] || ro[i] > bmax[i] {
                return None;
            }
        } else {
            let t1 = (bmin[i] - ro[i]) / rd[i];
            let t2 = (bmax[i] - ro[i]) / rd[i];
            tmin = tmin.max(t1.min(t2));
            tmax = tmax.min(t1.max(t2));
        }
    }
    if tmax >= tmin.max(0.0) { Some(tmin.max(0.0)) } else { None }
}

fn cabinet_pick_aabb(c: &CabinetModule) -> Aabb3D {
    let mut bb = cabinet_world_aabb(c);
    if c.left_end_panel != EndPanelMode::None || c.right_end_panel != EndPanelMode::None {
        let pad = c.board_thickness.max(18.0) + 6.0;
        bb.min_x -= pad;
        bb.max_x += pad;
        bb.min_z -= pad;
        bb.max_z += pad;
    }
    if c.crown_mode != TrimJoinMode::None {
        bb.max_y += c.crown_height_mm.clamp(30.0, 120.0) + 6.0;
    }
    if c.light_rail_mode != TrimJoinMode::None {
        bb.min_y -= 32.0;
    }
    if c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood {
        let extra_f = c.hood_config.fascia_front_offset_mm.max(0.0)
            + c.board_thickness.max(18.0)
            + if matches!(c.hood_config.style, HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass) {
                160.0
            } else {
                30.0
            };
        bb.min_x -= extra_f;
        bb.max_x += extra_f;
        bb.min_z -= extra_f;
        bb.max_z += extra_f;
        bb.min_y += c.hood_config.fascia_bottom_offset_mm.min(-25.0);
        bb.max_y += 265.0;
    }
    bb
}

pub fn pick_3d_subpart(
    ray: &Ray3D,
    cab: &CabinetModule,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    design: &RoomDesign,
    door_open_pct: f32,
    xray_doors: bool,
) -> Option<(Part3DRole, Option<bool>)> {
    const S: f32 = 0.001;
    let (_p, _h, boxes, _n) = generate_cabinet_parts(cab, mats, hw, 0, Some(design));
    let cab_xf = Mat4::from_translation(Vec3::new(cab.x * S, cab.y * S, cab.z * S))
        * Mat4::from_rotation_y(cab.rotation_y.to_radians());
    let open_r = door_open_pct / 100.0;

    let test_pass = |skip_fronts: bool| -> Option<(Part3DRole, Option<bool>)> {
        let mut best_t = f32::INFINITY;
        let mut best: Option<(Part3DRole, Option<bool>)> = None;
        for b in &boxes {
            let glass_side = is_glass_side_panel_box(b, cab.width);
            // Skip inner-wall hardware brackets/rails/pins during sub-part picking (keep wardrobe hanging rods along X or Z)
            if b.role == Part3DRole::Rod
                && !(b.h <= 30.0 && ((b.w >= 100.0 && b.d <= 30.0) || (b.d >= 100.0 && b.w <= 30.0)))
            {
                continue;
            }
            if skip_fronts
                && ((matches!(b.role, Part3DRole::Door | Part3DRole::Glass) && !glass_side)
                    || b.role == Part3DRole::Drawer)
            {
                continue;
            }

            let box_rot = if b.rot_y_deg.abs() > 1e-4 {
                Mat4::from_rotation_y(b.rot_y_deg.to_radians())
            } else {
                Mat4::IDENTITY
            };

            let hit_t = if b.poly.len() >= 3 && b.poly_plane > 0 {
                let po = Mat4::from_translation(Vec3::new(
                    b.poly_origin[0] * S,
                    b.poly_origin[1] * S,
                    b.poly_origin[2] * S,
                ));
                if b.poly_plane == 1 {
                    let pts_m: Vec<(f32, f32)> = b.poly.iter().map(|pt| (pt.x * S, pt.y * S)).collect();
                    ray_prism_y_intersect(ray, cab_xf * po, &pts_m, 0.0, b.extrude_depth * S)
                } else {
                    let mut x0 = f32::MAX;
                    let mut x1 = f32::MIN;
                    let mut y0 = f32::MAX;
                    let mut y1 = f32::MIN;
                    for pt in &b.poly {
                        x0 = x0.min(pt.x);
                        x1 = x1.max(pt.x);
                        y0 = y0.min(pt.y);
                        y1 = y1.max(pt.y);
                    }
                    let lc = Vec3::new((x0 + x1) * 0.5 * S, (y0 + y1) * 0.5 * S, b.extrude_depth * 0.5 * S);
                    let h = Vec3::new(((x1 - x0) * 0.5 * S).max(0.003), ((y1 - y0) * 0.5 * S).max(0.003), (b.extrude_depth * 0.5 * S).max(0.003));
                    ray_obb_intersect(ray, cab_xf * po * Mat4::from_translation(lc), h)
                }
            } else if b.role == Part3DRole::Drawer {
                let slide = open_r * (cab.depth * 0.65).min(380.0) * S;
                let xf = cab_xf
                    * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S))
                    * box_rot
                    * Mat4::from_translation(Vec3::new(0.0, 0.0, slide));
                ray_obb_intersect(ray, xf, Vec3::new(b.w * 0.5 * S, b.h * 0.5 * S, b.d * 0.5 * S))
            } else if matches!(b.role, Part3DRole::Door | Part3DRole::Glass) && !glass_side {
                let door_xf = if b.door_swing == DoorSwing::Sliding {
                    let sh = if b.cx < cab.width * 0.5 { 1.0 } else { -1.0 } * open_r * b.w * 0.6 * S;
                    cab_xf
                        * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S))
                        * box_rot
                        * Mat4::from_translation(Vec3::new(sh, 0.0, 0.0))
                } else if b.door_swing == DoorSwing::Lift {
                    let py = b.hinge_pivot[1] * S;
                    cab_xf
                        * Mat4::from_translation(Vec3::new(b.cx * S, py, b.cz * S))
                        * box_rot
                        * Mat4::from_rotation_x(-open_r * 1.25)
                        * Mat4::from_translation(Vec3::new(0.0, b.cy * S - py, 0.0))
                } else {
                    let px = b.hinge_pivot[0] * S;
                    let pz = b.hinge_pivot[2] * S;
                    let ang = if b.door_swing == DoorSwing::Right { 1.0 } else { -1.0 } * open_r * 1.48;
                    cab_xf
                        * Mat4::from_translation(Vec3::new(px, b.cy * S, pz))
                        * Mat4::from_rotation_y(ang)
                        * Mat4::from_translation(Vec3::new(b.cx * S - px, 0.0, b.cz * S - pz))
                        * box_rot
                };
                ray_obb_intersect(ray, door_xf, Vec3::new(b.w * 0.5 * S, b.h * 0.5 * S, b.d * 0.5 * S))
            } else {
                let xf = cab_xf * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S)) * box_rot;
                ray_obb_intersect(
                    ray,
                    xf,
                    Vec3::new((b.w * 0.5 * S).max(0.003), (b.h * 0.5 * S).max(0.003), (b.d * 0.5 * S).max(0.003)),
                )
            };

            if let Some(t) = hit_t {
                if t < best_t {
                    best_t = t;
                    let eff_role = if glass_side { Part3DRole::EndPanel } else { b.role };
                    let is_left = match eff_role {
                        Part3DRole::EndPanel => Some(b.cx < cab.width * 0.5),
                        Part3DRole::SideLeft => Some(true),
                        Part3DRole::SideRight => Some(false),
                        _ => None,
                    };
                    best = Some((eff_role, is_left));
                }
            }
        }
        best
    };

    if xray_doors {
        test_pass(true).or_else(|| test_pass(false))
    } else {
        test_pass(false)
    }
}

pub fn subpart_role_label(role: Part3DRole, is_left: Option<bool>) -> &'static str {
    match role {
        Part3DRole::Door => tr("Kapak", "Door"),
        Part3DRole::Glass => tr("Cam Kapak", "Glass Door"),
        Part3DRole::Shelf => tr("Raf", "Shelf"),
        Part3DRole::GlassShelf => tr("Cam Raf", "Glass Shelf"),
        Part3DRole::Drawer => tr("Çekmece", "Drawer"),
        Part3DRole::EndPanel => match is_left {
            Some(true) => tr("Sol Yan Kapama", "Left End Panel"),
            Some(false) => tr("Sağ Yan Kapama", "Right End Panel"),
            None => tr("Yan Kapama", "End Panel"),
        },
        Part3DRole::SideLeft => tr("Sol Yan Dikme", "Left Side Panel"),
        Part3DRole::SideRight => tr("Sağ Yan Dikme", "Right Side Panel"),
        Part3DRole::Back => tr("Arkalık", "Back Panel"),
        Part3DRole::Plinth => tr("Baza", "Plinth"),
        Part3DRole::Leg => tr("Mobilya Ayağı", "Furniture Leg"),
        Part3DRole::Crown => tr("Üst Taç Profili", "Crown Molding"),
        Part3DRole::LightRail => tr("Alt Işık Bandı", "Light Rail"),
        Part3DRole::HoodFascia => tr("Davlumbaz Ön Ahşap Klapa", "Hood Front Wood Fascia"),
        Part3DRole::HoodRail => tr("Davlumbaz Bağlantı Kaydı", "Hood Mounting Rail"),
        Part3DRole::HoodDuct => tr("Davlumbaz Bacası", "Hood Duct"),
        Part3DRole::Rod => tr("Askı Borusu", "Hanging Rod"),
        Part3DRole::Appliance => tr("Davlumbaz / Ankastre", "Hood / Built-In"),
        Part3DRole::Body => tr("Gövde", "Carcass"),
    }
}

pub fn pick_3d_with_t(ray: &Ray3D, design: &RoomDesign) -> (Selection, Option<f32>) {
    let mut best_t = f32::INFINITY;
    let mut best = Selection::None;
    for c in &design.cabinets {
        let bb = cabinet_pick_aabb(c);
        if let Some(t) = ray_aabb_intersect(ray, &bb) {
            if t < best_t { best_t = t; best = Selection::Cabinet(c.id.clone()); }
        }
    }
    let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
    for fx in &design.fixtures {
        if let Some(w) = design.walls.iter().find(|w| w.id == fx.wall_id) {
            let fb = wall_fixture_world_box(fx, w, rcx, rcz);
            if let Some(t) = ray_aabb_intersect(ray, &fb.aabb) {
                if t < best_t { best_t = t; best = Selection::Fixture(fx.id.clone()); }
            }
        }
    }
    for cs in &design.structures {
        let sbb = Aabb3D {
            min_x: cs.x,
            min_y: cs.y,
            min_z: cs.z,
            max_x: cs.x + cs.width,
            max_y: cs.y + cs.height,
            max_z: cs.z + cs.depth,
        };
        if let Some(t) = ray_aabb_intersect(ray, &sbb) {
            if t < best_t {
                best_t = t;
                best = Selection::Structure(cs.id.clone());
            }
        }
    }
    (best, if best_t.is_finite() { Some(best_t) } else { None })
}

pub fn pick_3d(ray: &Ray3D, design: &RoomDesign) -> Selection {
    pick_3d_with_t(ray, design).0
}

#[allow(dead_code, clippy::too_many_arguments)]
pub fn build_gl_scene(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    vp_mat: Mat4,
    eye: Vec3,
    mode: RenderMode3D,
    studio_light_deg: f32,
    door_open_pct: f32,
    xray_doors: bool,
    show_walls: bool,
    show_fixtures: bool,
    selection: &Selection,
    selected_cabinets: &[String],
    unmapped_cab_ids: &[String],
    ghost_cabinets: Option<&[CabinetModule]>,
    hovered: &Selection,
    hide_selection_for_render: bool,
) -> GlSceneData {
    build_gl_scene_ex(
        design,
        mats,
        hw,
        vp_mat,
        eye,
        mode,
        studio_light_deg,
        door_open_pct,
        xray_doors,
        show_walls,
        show_fixtures,
        selection,
        selected_cabinets,
        unmapped_cab_ids,
        ghost_cabinets,
        hovered,
        hide_selection_for_render,
        0.0,
        None,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_gl_scene_ex(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    vp_mat: Mat4,
    eye: Vec3,
    mode: RenderMode3D,
    studio_light_deg: f32,
    door_open_pct: f32,
    xray_doors: bool,
    show_walls: bool,
    show_fixtures: bool,
    selection: &Selection,
    selected_cabinets: &[String],
    unmapped_cab_ids: &[String],
    ghost_cabinets: Option<&[CabinetModule]>,
    hovered: &Selection,
    hide_selection_for_render: bool,
    explode_pct: f32,
    highlight_module_id: Option<&str>,
    show_countertop: bool,
) -> GlSceneData {
    const S: f32 = 0.001;
    let is_wire = mode == RenderMode3D::Wireframe;
    let is_studio = mode == RenderMode3D::StudioRender;
    let draw_fill = !is_wire;
    let base_edges = matches!(mode, RenderMode3D::Wireframe | RenderMode3D::ShadedEdges);

    let shader_mode = match mode {
        RenderMode3D::Wireframe => 0,
        RenderMode3D::ShadedEdges | RenderMode3D::Solid => 1,
        RenderMode3D::StudioRender => 2,
    };

    let light_rad = studio_light_deg.to_radians();
    let light_dir = if is_studio {
        Vec3::new(light_rad.sin() * 0.72, 0.85, light_rad.cos() * 0.72).normalize()
    } else {
        Vec3::new(0.45, 0.80, 0.55).normalize()
    };

    let mut scene = GlSceneData::new(vp_mat, eye, light_dir, shader_mode, design.height * S);
    if is_studio {
        scene.sky_top = Some([0.80, 0.85, 0.92, 1.0]);
        scene.sky_bottom = Some([0.94, 0.92, 0.88, 1.0]);
    }

    // Floor Grid (visible in Wireframe / CAD / Solid, hidden in Studio Render)
    if !is_studio {
        for i in -2..=12 {
            let v = i as f32 * 0.5;
            let col = if i == 0 {
                [0.36, 0.44, 0.56, 0.78]
            } else if is_wire {
                [0.20, 0.27, 0.36, 0.85]
            } else {
                [0.18, 0.23, 0.31, 0.55]
            };
            scene.add_line(Vec3::new(v, 0.0, -1.0), Vec3::new(v, 0.0, 6.0), col);
            scene.add_line(Vec3::new(-1.0, 0.0, v), Vec3::new(6.0, 0.0, v), col);
        }
    }

    let wire_line_col = [0.46, 0.74, 0.96, 0.92];
    let cad_edge_col = [0.06, 0.09, 0.14, 0.76];
    let def_edge = if is_wire { wire_line_col } else { cad_edge_col };
    let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);

    // Walls, floor & structures
    if show_walls {
        let floor_poly = compute_room_floor_polygon(design);
        let floor_pts: Vec<(f32, f32)> = floor_poly.iter().map(|p| (p.x * S, p.y * S)).collect();
        let (floor_col, floor_mat, floor_edge) = if is_studio {
            ([0.83, 0.80, 0.75, 1.0], MatProps::floor_tile(), [0.65, 0.62, 0.57, 1.0])
        } else {
            ([0.12, 0.15, 0.21, 1.0], MatProps::matte_wood(), [0.28, 0.36, 0.48, 0.9])
        };
        add_prism_y_triangulated(
            &mut scene,
            Mat4::IDENTITY,
            &floor_pts,
            0.0,
            0.016,
            floor_col,
            floor_edge,
            floor_mat,
            draw_fill,
            base_edges,
        );

        let (wall_col, wall_mat, wall_edge) = if is_studio {
            ([0.92, 0.90, 0.86, 1.0], MatProps::plaster(), [0.76, 0.74, 0.70, 1.0])
        } else if is_wire {
            ([0.24, 0.29, 0.37, 1.0], MatProps::plaster(), [0.36, 0.48, 0.62, 0.9])
        } else {
            ([0.24, 0.29, 0.37, 1.0], MatProps::plaster(), [0.38, 0.46, 0.58, 0.85])
        };
        for w in &design.walls {
            let len = wall_length(w);
            let ang = -(w.y2 - w.y1).atan2(w.x2 - w.x1);
            let xf = Mat4::from_translation(Vec3::new((w.x1 + w.x2) * 0.5 * S, w.height * 0.5 * S, (w.y1 + w.y2) * 0.5 * S)) * Mat4::from_rotation_y(ang);
            scene.add_box_ex(xf, Vec3::new(len * S, w.height * S, w.thickness * S), wall_col, wall_edge, wall_mat, draw_fill, base_edges);
        }
    }

    // Structural Columns & Beams (selectable & draggable in 3D, with amber/cyan selection outline)
    for cs in &design.structures {
        let is_sel = !hide_selection_for_render && matches!(selection, Selection::Structure(s) if s == &cs.id);
        let is_hov = !hide_selection_for_render && matches!(hovered, Selection::Structure(h) if h == &cs.id);
        let hl_edge = if is_sel {
            Some([0.98, 0.72, 0.08, 1.0])
        } else if is_hov {
            Some([0.35, 0.85, 1.0, 1.0])
        } else {
            None
        };
        let edge = hl_edge.unwrap_or(def_edge);
        let draw_struct_edges = base_edges || hl_edge.is_some();
        let xf = Mat4::from_translation(Vec3::new(
            (cs.x + cs.width * 0.5) * S,
            (cs.y + cs.height * 0.5) * S,
            (cs.z + cs.depth * 0.5) * S,
        ));
        let col = if is_studio {
            [0.86, 0.84, 0.80, 1.0]
        } else if cs.struct_type == StructureType::Column {
            [0.42, 0.47, 0.55, 1.0]
        } else {
            [0.34, 0.39, 0.47, 1.0]
        };
        scene.add_box_ex(
            xf,
            Vec3::new(cs.width * S, cs.height * S, cs.depth * S),
            col,
            edge,
            MatProps::plaster(),
            draw_fill,
            draw_struct_edges,
        );
        if let Some(hc) = hl_edge {
            scene.add_box_outline(
                xf,
                Vec3::new(cs.width * S + 0.016, cs.height * S + 0.016, cs.depth * S + 0.016),
                hc,
            );
        }
        if is_studio && show_walls && cs.struct_type == StructureType::Column && cs.y < 150.0 {
            scene.add_floor_shadow(
                (cs.x + cs.width * 0.5) * S,
                (cs.z + cs.depth * 0.5) * S,
                cs.width * S,
                cs.depth * S,
                0.0,
                0.24,
            );
        }
    }

    // Wall Fixtures: Window (4-sided PVC frame + translucent glass), Door, Gas Pipe/Valve, Water, Outlet, Combi
    if show_fixtures {
        for fx in &design.fixtures {
            let Some(w) = design.walls.iter().find(|x| x.id == fx.wall_id) else { continue };
            let fb = wall_fixture_world_box(fx, w, rcx, rcz);
            let is_sel = !hide_selection_for_render && matches!(selection, Selection::Fixture(s) if s == &fx.id);
            let is_hov = !hide_selection_for_render && matches!(hovered, Selection::Fixture(h) if h == &fx.id);
            let hl_edge = if is_sel {
                Some([0.96, 0.62, 0.04, 1.0])
            } else if is_hov {
                Some([0.35, 0.85, 1.0, 1.0])
            } else {
                None
            };
            let edge = hl_edge.unwrap_or(def_edge);
            let draw_fx_edges = base_edges || hl_edge.is_some();
            let rot = fb.rotation_y_deg.to_radians();
            let xf = Mat4::from_translation(Vec3::new(fb.center[0] * S, fb.center[1] * S, fb.center[2] * S)) * Mat4::from_rotation_y(rot);

            match fx.kind {
                WallFixtureKind::Window => {
                    let fw = fx.width_mm * S;
                    let fh = fx.height_mm * S;
                    let fd = fb.size[2] * S;
                    let rail = 0.055_f32;
                    let frame_col = [0.94, 0.95, 0.97, 1.0];
                    // Glass pane (transparent pass)
                    let glass_col = if is_studio { [0.68, 0.84, 0.96, 0.34] } else { [0.22, 0.74, 0.97, 0.36] };
                    scene.add_box_ex(xf, Vec3::new((fw - rail * 1.2).max(0.05), (fh - rail * 1.2).max(0.05), 0.018), glass_col, edge, MatProps::glass(), draw_fill, is_wire);
                    // 4-sided PVC frame + center mullion
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, (fh - rail) * 0.5, 0.0)), Vec3::new(fw, rail, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, -(fh - rail) * 0.5, 0.0)), Vec3::new(fw, rail, fd + 0.016), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(-(fw - rail) * 0.5, 0.0, 0.0)), Vec3::new(rail, fh, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new((fw - rail) * 0.5, 0.0, 0.0)), Vec3::new(rail, fh, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf, Vec3::new(0.044, fh - rail, fd + 0.008), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::Door => {
                    scene.add_box_ex(xf, Vec3::new(fx.width_mm * S, fx.height_mm * S, fb.size[2] * S), [0.54, 0.34, 0.18, 1.0], edge, MatProps::grain_wood(), draw_fill, draw_fx_edges);
                    // Simple metallic door handle
                    let hxf = xf * Mat4::from_translation(Vec3::new(fx.width_mm * 0.36 * S, -0.05, fb.size[2] * 0.5 * S + 0.025));
                    scene.add_box_ex(hxf, Vec3::new(0.12, 0.022, 0.04), [0.85, 0.87, 0.90, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::GasPipeValve => {
                    let pipe_h = (design.height - fx.elevation_mm).max(300.0) * S;
                    let pipe_xf = Mat4::from_translation(Vec3::new(fb.center[0] * S, (fx.elevation_mm + (design.height - fx.elevation_mm) * 0.5) * S, fb.center[2] * S)) * Mat4::from_rotation_y(rot);
                    scene.add_box_ex(pipe_xf, Vec3::new(0.036, pipe_h, 0.036), [0.98, 0.80, 0.08, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf, Vec3::new(0.11, 0.14, 0.10), [0.98, 0.80, 0.08, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    let lever_xf = xf * Mat4::from_translation(Vec3::new(0.05, 0.03, 0.055));
                    scene.add_box_ex(lever_xf, Vec3::new(0.13, 0.025, 0.022), [0.92, 0.18, 0.18, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::WaterValve => {
                    let cold_xf = xf * Mat4::from_translation(Vec3::new(-0.08, 0.04, 0.0));
                    let hot_xf = xf * Mat4::from_translation(Vec3::new(0.08, 0.04, 0.0));
                    let drn_xf = xf * Mat4::from_translation(Vec3::new(0.0, -0.05, 0.0));
                    scene.add_box_ex(cold_xf, Vec3::new(0.06, 0.06, 0.09), [0.15, 0.55, 0.96, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(hot_xf, Vec3::new(0.06, 0.06, 0.09), [0.93, 0.25, 0.25, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(drn_xf, Vec3::new(0.085, 0.085, 0.11), [0.58, 0.64, 0.72, 1.0], edge, MatProps::matte_wood(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::ElectricalOutlet => {
                    scene.add_box_ex(xf, Vec3::new(0.11, 0.11, 0.035), [0.95, 0.96, 0.98, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    let inner_xf = xf * Mat4::from_translation(Vec3::new(0.0, 0.0, 0.019));
                    scene.add_box_ex(inner_xf, Vec3::new(0.06, 0.06, 0.01), [0.18, 0.22, 0.28, 1.0], edge, MatProps::glossy_dark(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::CombiBoiler => {
                    scene.add_box_ex(xf, Vec3::new(fx.width_mm * S, fx.height_mm * S, fx.depth_mm * S), [0.93, 0.95, 0.97, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    let disp = xf * Mat4::from_translation(Vec3::new(0.0, -fx.height_mm * 0.28 * S, fx.depth_mm * 0.5 * S + 0.008));
                    scene.add_box_ex(disp, Vec3::new(0.18, 0.08, 0.01), [0.12, 0.16, 0.22, 1.0], edge, MatProps::glossy_dark(), draw_fill, draw_fx_edges);
                    let flue = xf * Mat4::from_translation(Vec3::new(0.0, fx.height_mm * 0.5 * S + 0.24, 0.0));
                    scene.add_box_ex(flue, Vec3::new(0.09, 0.48, 0.09), [0.82, 0.85, 0.89, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                    let gp = xf * Mat4::from_translation(Vec3::new(-0.10, -fx.height_mm * 0.5 * S - 0.18, 0.0));
                    scene.add_box_ex(gp, Vec3::new(0.03, 0.36, 0.03), [0.98, 0.80, 0.08, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                }
            }

            if let Some(hc) = hl_edge {
                scene.add_box_outline(xf, Vec3::new(fb.size[0] * S + 0.012, fb.size[1] * S + 0.012, fb.size[2] * S + 0.012), hc);
            }
        }
    }

    // Parametric Cabinets + Animation + Shaker Trim + Appliances
    let open_r = door_open_pct / 100.0;
    for (i, cab) in design.cabinets.iter().enumerate() {
        let (_p, _h, boxes, _n) = generate_cabinet_parts(cab, mats, hw, i, Some(design));
        let is_cutlist_hl = !hide_selection_for_render && highlight_module_id == Some(cab.id.as_str());
        let is_primary = !hide_selection_for_render && matches!(selection, Selection::Cabinet(s) if s == &cab.id);
        let is_multi = !hide_selection_for_render && selected_cabinets.iter().any(|s| s == &cab.id);
        let is_unmapped = !hide_selection_for_render && unmapped_cab_ids.iter().any(|s| s == &cab.id);
        let is_hov = !hide_selection_for_render && matches!(hovered, Selection::Cabinet(h) if h == &cab.id);
        let hl_edge = if is_cutlist_hl {
            Some([0.0, 0.82, 0.98, 1.0])
        } else if is_primary {
            Some([0.98, 0.72, 0.08, 1.0])
        } else if is_multi {
            Some([0.97, 0.45, 0.09, 1.0])
        } else if is_unmapped {
            Some([0.96, 0.25, 0.56, 1.0])
        } else if is_hov {
            Some([0.35, 0.85, 1.0, 1.0])
        } else {
            None
        };
        let edge = hl_edge.unwrap_or(def_edge);
        let draw_cab_edges = base_edges || hl_edge.is_some();
        let panel_seam = match mode {
            RenderMode3D::StudioRender => 0.22,
            RenderMode3D::Solid => 0.28,
            _ => 0.0,
        };
        let cab_rot = cab.rotation_y.to_radians();
        let cab_xf = Mat4::from_translation(Vec3::new(cab.x * S, cab.y * S, cab.z * S)) * Mat4::from_rotation_y(cab_rot);

        if is_studio && cab.y < 150.0 {
            if cab.category.is_l_corner() {
                let cg = corner_local_geometry(cab);
                let pts: Vec<(f32, f32)> = cg.footprint_poly.iter().map(|p| (p.x * S, p.y * S)).collect();
                add_poly_floor_shadow(&mut scene, cab_xf, &pts, 0.28);
            } else {
                let center = cab_xf.transform_point3(Vec3::new(cab.width * 0.5 * S, 0.0, cab.depth * 0.5 * S));
                scene.add_floor_shadow(center.x, center.z, cab.width * S, cab.depth * S, cab_rot, 0.28);
            }
        }

        for b in boxes {
            let exp_off = exploded_part_offset_m(&b, cab, explode_pct);
            let exp_xf = if explode_pct > 0.0 {
                cab_xf * Mat4::from_translation(exp_off)
            } else {
                cab_xf
            };
            let glass_side_panel = is_glass_side_panel_box(&b, cab.width);
            let col = if b.role == Part3DRole::GlassShelf {
                if b.material_id == "glass_smoked" || b.material_id == "mat_cam_fume_6" {
                    [0.24, 0.30, 0.38, 0.48]
                } else {
                    [0.62, 0.86, 0.98, 0.34]
                }
            } else if b.role == Part3DRole::Glass {
                if glass_side_panel {
                    [0.62, 0.86, 0.98, 0.34]
                } else {
                    [0.64, 0.82, 0.98, 0.38]
                }
            } else {
                mat_color(mats, &design.material_snapshots, &b.material_id)
            };
            let mprop = if matches!(b.role, Part3DRole::Glass | Part3DRole::GlassShelf) {
                MatProps::glass()
            } else if b.role == Part3DRole::Rod {
                MatProps::metal()
            } else {
                mat_props_for(mats, &b.material_id).with_seam(panel_seam)
            };

            let box_rot = if b.rot_y_deg.abs() > 1e-4 {
                Mat4::from_rotation_y(b.rot_y_deg.to_radians())
            } else {
                Mat4::IDENTITY
            };

            if b.poly.len() >= 3 && b.poly_plane > 0 {
                let pts: Vec<(f32, f32)> = b.poly.iter().map(|p| (p.x * S, p.y * S)).collect();
                let po = Mat4::from_translation(Vec3::new(b.poly_origin[0] * S, b.poly_origin[1] * S, b.poly_origin[2] * S));
                let xf = exp_xf * po;
                if b.poly_plane == 1 {
                    add_prism_y_triangulated(&mut scene, xf, &pts, 0.0, b.extrude_depth * S, col, edge, mprop, draw_fill, draw_cab_edges);
                } else {
                    scene.add_prism_xy_ex(xf, &pts, b.extrude_depth * S, col, edge, mprop, draw_fill, draw_cab_edges);
                }
                continue;
            }

            if b.role == Part3DRole::GlassShelf {
                let is_smoked = b.material_id == "glass_smoked" || b.material_id == "mat_cam_fume_6";
                let glass_edge = hl_edge.unwrap_or_else(|| {
                    if is_smoked {
                        [0.46, 0.56, 0.68, 0.72]
                    } else {
                        [0.74, 0.94, 1.0, 0.80]
                    }
                });
                let xf = exp_xf * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S)) * box_rot;
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    col,
                    glass_edge,
                    MatProps::glass(),
                    draw_fill,
                    true,
                );
                if draw_fill {
                    // Subtle polished glass front-edge highlight gleam
                    let gleam = if is_smoked {
                        [0.62, 0.74, 0.88, 0.86]
                    } else {
                        [0.88, 0.98, 1.0, 0.92]
                    };
                    let fy = (b.h * 0.5) * S;
                    let fz = (b.d * 0.5) * S;
                    let x0 = (-b.w * 0.5) * S;
                    let x1 = (b.w * 0.5) * S;
                    scene.add_line(
                        xf.transform_point3(Vec3::new(x0, fy, fz)),
                        xf.transform_point3(Vec3::new(x1, fy, fz)),
                        gleam,
                    );
                }
                continue;
            }

            if glass_side_panel {
                let glass_edge = hl_edge.unwrap_or([0.74, 0.94, 1.0, 0.82]);
                let xf = exp_xf * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S)) * box_rot;
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    col,
                    glass_edge,
                    MatProps::glass(),
                    draw_fill,
                    true,
                );
                continue;
            }

            if b.role == Part3DRole::EndPanel {
                let xf = exp_xf * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S)) * box_rot;
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    col,
                    edge,
                    mprop,
                    draw_fill,
                    draw_cab_edges,
                );
                let is_left_ep = b.cx < cab.width * 0.5;
                let is_shaker_ep = if is_left_ep {
                    cab.left_end_panel == EndPanelMode::ShakerMatch
                } else {
                    cab.right_end_panel == EndPanelMode::ShakerMatch
                };
                if is_shaker_ep && b.d > 140.0 && b.h > 160.0 {
                    let rot_y = if is_left_ep {
                        -std::f32::consts::FRAC_PI_2
                    } else {
                        std::f32::consts::FRAC_PI_2
                    };
                    let trim_xf = xf * Mat4::from_rotation_y(rot_y);
                    add_shaker_trim(
                        &mut scene,
                        trim_xf,
                        b.d * S,
                        b.h * S,
                        b.w * S,
                        col,
                        edge,
                        mprop,
                        draw_fill,
                        base_edges,
                    );
                }
                continue;
            }

            if b.role == Part3DRole::Drawer {
                let slide = open_r * (cab.depth * 0.65).min(380.0) * S;
                let xf = exp_xf
                    * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S))
                    * box_rot
                    * Mat4::from_translation(Vec3::new(0.0, 0.0, slide));
                let is_ext_front = b.cz >= cab.depth - 2.0
                    && b.d <= cab.board_thickness.max(18.0) + 4.0
                    && b.h > 40.0;
                let mut dcol = col;
                if is_ext_front && xray_doors && !hide_selection_for_render { dcol[3] = 0.22; }
                scene.add_box_ex(xf, Vec3::new(b.w * S, b.h * S, b.d * S), dcol, edge, mprop, draw_fill, draw_cab_edges);
                if is_ext_front && !xray_doors && matches!(cab.door_profile, DoorProfile::Shaker | DoorProfile::CncFramed) && b.w > 120.0 && b.h > 90.0 {
                    add_shaker_trim(&mut scene, xf, b.w * S, b.h * S, b.d * S, col, edge, mprop, draw_fill, base_edges);
                }
                if is_ext_front && cab.handle_style != HandleStyle::Gola {
                    let hf = xf * Mat4::from_translation(Vec3::new(0.0, b.h * 0.16 * S, b.d * 0.5 * S + 0.012));
                    let hcol = if is_studio { [0.16, 0.18, 0.22, 1.0] } else { [0.06, 0.08, 0.12, 1.0] };
                    scene.add_box_ex(hf, Vec3::new((b.w * 0.4 * S).min(0.18), 0.014, 0.022), hcol, edge, MatProps::metal(), draw_fill, base_edges);
                }
                continue;
            }

            if matches!(b.role, Part3DRole::Door | Part3DRole::Glass) {
                let door_xf = if b.door_swing == DoorSwing::Sliding {
                    let sh = if b.cx < cab.width * 0.5 { 1.0 } else { -1.0 } * open_r * b.w * 0.6 * S;
                    exp_xf
                        * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S))
                        * box_rot
                        * Mat4::from_translation(Vec3::new(sh, 0.0, 0.0))
                } else if b.door_swing == DoorSwing::Lift {
                    let py = b.hinge_pivot[1] * S;
                    exp_xf
                        * Mat4::from_translation(Vec3::new(b.cx * S, py, b.cz * S))
                        * box_rot
                        * Mat4::from_rotation_x(-open_r * 1.25)
                        * Mat4::from_translation(Vec3::new(0.0, b.cy * S - py, 0.0))
                } else {
                    let px = b.hinge_pivot[0] * S;
                    let pz = b.hinge_pivot[2] * S;
                    let ang = if b.door_swing == DoorSwing::Right { 1.0 } else { -1.0 } * open_r * 1.48;
                    exp_xf
                        * Mat4::from_translation(Vec3::new(px, b.cy * S, pz))
                        * Mat4::from_rotation_y(ang)
                        * Mat4::from_translation(Vec3::new(b.cx * S - px, 0.0, b.cz * S - pz))
                        * box_rot
                };
                let mut dcol = col;
                if xray_doors && !hide_selection_for_render { dcol[3] = 0.20; }
                scene.add_box_ex(door_xf, Vec3::new(b.w * S, b.h * S, b.d * S), dcol, edge, mprop, draw_fill, draw_cab_edges);
                let is_x_facing_door = b.d > b.w * 2.0;
                if !xray_doors && b.role == Part3DRole::Door && matches!(cab.door_profile, DoorProfile::Shaker | DoorProfile::CncFramed) && b.h > 160.0 {
                    if is_x_facing_door && b.d > 140.0 {
                        let trim_xf = door_xf * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
                        add_shaker_trim(&mut scene, trim_xf, b.d * S, b.h * S, b.w * S, col, edge, mprop, draw_fill, base_edges);
                    } else if b.w > 140.0 {
                        add_shaker_trim(&mut scene, door_xf, b.w * S, b.h * S, b.d * S, col, edge, mprop, draw_fill, base_edges);
                    }
                }
                // Metallic Ø35mm Tas Menteşe Hinge Cups + Knuckles mounted on back face of every hinged door (move WITH door!)
                if matches!(b.door_swing, DoorSwing::Left | DoorSwing::Right) && b.h > 120.0 && (b.w > 80.0 || (is_x_facing_door && b.d > 80.0)) {
                    let hinges = if b.h >= 1500.0 { 4 } else if b.h >= 1000.0 { 3 } else { 2 };
                    let em = (b.h * 0.18).clamp(55.0, 100.0);
                    let cup_col = [0.84, 0.87, 0.92, 1.0];
                    let knuckle_col = [0.64, 0.69, 0.76, 1.0];
                    for hi in 0..hinges {
                        let hy_from_bot = em + if hinges > 1 {
                            hi as f32 * (b.h - 2.0 * em) / (hinges - 1) as f32
                        } else {
                            0.0
                        };
                        let cup_y = (-b.h * 0.5 + hy_from_bot) * S;
                        if is_x_facing_door {
                            let cup_x = (-b.w * 0.5 - 5.0) * S;
                            let cup_z = (b.d * 0.5 - 21.5) * S;
                            let cup_xf = door_xf * Mat4::from_translation(Vec3::new(cup_x, cup_y, cup_z));
                            scene.add_box_ex(cup_xf, Vec3::new(0.010, 0.035, 0.035), cup_col, edge, MatProps::metal(), draw_fill, base_edges);
                            let k_xf = door_xf * Mat4::from_translation(Vec3::new(cup_x - 0.008, cup_y, cup_z + 0.014));
                            scene.add_box_ex(k_xf, Vec3::new(0.016, 0.014, 0.020), knuckle_col, edge, MatProps::metal(), draw_fill, base_edges);
                        } else {
                            let cup_x = if b.door_swing == DoorSwing::Right {
                                (b.w * 0.5 - 21.5) * S
                            } else {
                                (-b.w * 0.5 + 21.5) * S
                            };
                            let cup_z = (-b.d * 0.5 - 5.0) * S;
                            let cup_xf = door_xf * Mat4::from_translation(Vec3::new(cup_x, cup_y, cup_z));
                            scene.add_box_ex(
                                cup_xf,
                                Vec3::new(0.035, 0.035, 0.010),
                                cup_col,
                                edge,
                                MatProps::metal(),
                                draw_fill,
                                base_edges,
                            );
                            let kx = if b.door_swing == DoorSwing::Right { cup_x + 0.014 } else { cup_x - 0.014 };
                            let k_xf = door_xf * Mat4::from_translation(Vec3::new(kx, cup_y, cup_z - 0.008));
                            scene.add_box_ex(
                                k_xf,
                                Vec3::new(0.020, 0.014, 0.016),
                                knuckle_col,
                                edge,
                                MatProps::metal(),
                                draw_fill,
                                base_edges,
                            );
                        }
                    }
                }
                if cab.handle_style != HandleStyle::Gola && cab.door_profile != DoorProfile::Gola {
                    let hy = if cab.y > 1000.0 {
                        -b.h * 0.5 + 120.0
                    } else if b.h > 1400.0 {
                        (1050.0 - b.cy).clamp(-b.h * 0.35, b.h * 0.35)
                    } else {
                        b.h * 0.5 - 140.0
                    } * S;
                    let hcol = if is_studio { [0.16, 0.18, 0.22, 1.0] } else { [0.06, 0.08, 0.12, 1.0] };
                    if is_x_facing_door {
                        let hz = (-b.d * 0.5 + 42.0) * S;
                        let hf = door_xf * Mat4::from_translation(Vec3::new(b.w * 0.5 * S + 0.012, hy, hz));
                        scene.add_box_ex(hf, Vec3::new(0.022, 0.14, 0.014), hcol, edge, MatProps::metal(), draw_fill, base_edges);
                    } else {
                        let hx = if b.door_swing == DoorSwing::Right { -b.w * 0.5 + 42.0 } else { b.w * 0.5 - 42.0 } * S;
                        let hf = door_xf * Mat4::from_translation(Vec3::new(hx, hy, b.d * 0.5 * S + 0.012));
                        scene.add_box_ex(hf, Vec3::new(0.014, 0.14, 0.022), hcol, edge, MatProps::metal(), draw_fill, base_edges);
                    }
                }
                continue;
            }

            let xf = exp_xf * Mat4::from_translation(Vec3::new(b.cx * S, b.cy * S, b.cz * S)) * box_rot;

            if b.role == Part3DRole::Leg {
                let leg_col = col;
                let leg_mat = mprop;
                scene.add_box_ex(xf, Vec3::new(b.w * S, b.h * S, b.d * S), leg_col, edge, leg_mat, draw_fill, draw_cab_edges);
                // Crisp floor foot pad (+6mm wider, 8mm tall at bottom)
                let pad_h = (8.0_f32).min(b.h * 0.45) * S;
                let pad_y = (-b.h * 0.5) * S + pad_h * 0.5;
                let pad_xf = xf * Mat4::from_translation(Vec3::new(0.0, pad_y, 0.0));
                let pad_col = if b.material_id == "leg_wood" {
                    [0.16, 0.17, 0.19, 1.0]
                } else {
                    [
                        (leg_col[0] * 0.72).clamp(0.06, 1.0),
                        (leg_col[1] * 0.72).clamp(0.06, 1.0),
                        (leg_col[2] * 0.72).clamp(0.06, 1.0),
                        1.0,
                    ]
                };
                scene.add_box_ex(
                    pad_xf,
                    Vec3::new((b.w + 6.0) * S, pad_h, (b.d + 6.0) * S),
                    pad_col,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    draw_cab_edges,
                );
                continue;
            }

            if b.role == Part3DRole::Crown {
                add_stepped_crown(
                    &mut scene,
                    xf,
                    b.w * S,
                    b.h * S,
                    b.d * S,
                    col,
                    edge,
                    mprop,
                    draw_fill,
                    draw_cab_edges,
                );
                continue;
            }

            if b.role == Part3DRole::LightRail {
                scene.add_box_ex(xf, Vec3::new(b.w * S, b.h * S, b.d * S), col, edge, mprop, draw_fill, draw_cab_edges);
                if b.w > 80.0 {
                    let led_xf = xf * Mat4::from_translation(Vec3::new(0.0, -b.h * 0.5 * S - 0.001, -b.d * 0.15 * S));
                    scene.add_box_ex(
                        led_xf,
                        Vec3::new((b.w * 0.84) * S, 0.004, 0.008),
                        [1.0, 0.96, 0.84, 1.0],
                        edge,
                        MatProps::lacquer(),
                        draw_fill,
                        false,
                    );
                }
                continue;
            }

            if b.role == Part3DRole::HoodFascia {
                let fascia_edge = hl_edge.unwrap_or(if is_wire { wire_line_col } else { [0.10, 0.13, 0.18, 0.88] });
                let draw_fascia_edges = draw_cab_edges || !is_studio;
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    col,
                    fascia_edge,
                    mprop,
                    draw_fill,
                    draw_fascia_edges,
                );
                if draw_fill && matches!(cab.door_profile, DoorProfile::Shaker | DoorProfile::CncFramed) && b.w > 160.0 && b.h > 110.0 {
                    add_shaker_trim(&mut scene, xf, b.w * S, b.h * S, b.d * S, col, fascia_edge, mprop, draw_fill, base_edges);
                }
                continue;
            }

            if b.role == Part3DRole::HoodRail {
                let rail_edges = draw_cab_edges || is_primary || is_multi || is_cutlist_hl;
                let rail_edge = hl_edge.unwrap_or(def_edge);
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    col,
                    rail_edge,
                    mprop,
                    draw_fill,
                    rail_edges,
                );
                continue;
            }

            if b.role == Part3DRole::HoodDuct {
                let duct_col = if matches!(cab.hood_config.style, HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass) {
                    hood_finish_visual(cab.hood_config.finish).0
                } else {
                    [0.76, 0.79, 0.83, 1.0]
                };
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, b.h * S, b.d * S),
                    duct_col,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    draw_cab_edges,
                );
                continue;
            }

            if b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood {
                let (hood_col, hood_mat) = hood_finish_visual(cab.hood_config.finish);
                if cab.hood_config.style == HoodStyle::SlopedGlass {
                    let bw = b.w * S;
                    let bh = b.h * S;
                    let bd = b.d * S;
                    // Slim metallic rear chassis attached to wall/flue
                    let rear_xf = xf * Mat4::from_translation(Vec3::new(0.0, bh * 0.04, -bd * 0.25));
                    scene.add_box_ex(
                        rear_xf,
                        Vec3::new(bw * 0.84, bh * 0.62, bd * 0.44),
                        hood_col,
                        edge,
                        MatProps::metal(),
                        draw_fill,
                        draw_cab_edges,
                    );
                    // Angled tempered-glass front visor panel tilted ~32° toward user
                    let (visor_col, visor_mat) = if cab.hood_config.finish == HoodFinish::WhiteGlass {
                        ([0.96, 0.97, 0.99, 1.0], MatProps::lacquer())
                    } else {
                        ([0.07, 0.09, 0.12, 1.0], MatProps::glossy_dark())
                    };
                    let visor_xf = xf
                        * Mat4::from_translation(Vec3::new(0.0, 0.012, bd * 0.14))
                        * Mat4::from_rotation_x(-32.0_f32.to_radians());
                    scene.add_box_ex(
                        visor_xf,
                        Vec3::new(bw, bh * 1.02, 0.022),
                        visor_col,
                        edge,
                        visor_mat,
                        draw_fill,
                        draw_cab_edges,
                    );
                    // Secondary decorative upper flap seam on sloped glass
                    let flap_xf = visor_xf * Mat4::from_translation(Vec3::new(0.0, bh * 0.18, 0.013));
                    scene.add_box_ex(
                        flap_xf,
                        Vec3::new(bw * 0.96, bh * 0.44, 0.008),
                        visor_col,
                        edge,
                        visor_mat,
                        draw_fill,
                        draw_cab_edges,
                    );
                    // Metallic lower intake trim bar + warm LED strip
                    let intake_xf = xf * Mat4::from_translation(Vec3::new(0.0, -bh * 0.46, bd * 0.16));
                    scene.add_box_ex(
                        intake_xf,
                        Vec3::new(bw * 0.92, 0.020, 0.060),
                        [0.76, 0.79, 0.83, 1.0],
                        edge,
                        MatProps::metal(),
                        draw_fill,
                        base_edges,
                    );
                    let led_xf = xf * Mat4::from_translation(Vec3::new(0.0, -bh * 0.49, bd * 0.04));
                    scene.add_box_ex(
                        led_xf,
                        Vec3::new(bw * 0.62, 0.007, 0.022),
                        [1.0, 0.96, 0.84, 1.0],
                        edge,
                        MatProps::lacquer(),
                        draw_fill,
                        false,
                    );
                    // Sleek touch control bar on lower center of sloped glass
                    let ctrl_xf = visor_xf * Mat4::from_translation(Vec3::new(0.0, -bh * 0.30, 0.014));
                    let ctrl_w = (bw * 0.34).min(0.19);
                    scene.add_box_ex(
                        ctrl_xf,
                        Vec3::new(ctrl_w, 0.024, 0.006),
                        [0.04, 0.06, 0.09, 1.0],
                        edge,
                        MatProps::glossy_dark(),
                        draw_fill,
                        base_edges,
                    );
                    for bi in 0..4 {
                        let bx = (-0.36 + bi as f32 * 0.24) * ctrl_w;
                        let b_xf = ctrl_xf * Mat4::from_translation(Vec3::new(bx, 0.0, 0.004));
                        let bcol = if bi == 0 { [0.22, 0.80, 0.98, 1.0] } else { [0.92, 0.95, 0.98, 1.0] };
                        scene.add_box_ex(b_xf, Vec3::new(0.012, 0.009, 0.003), bcol, edge, MatProps::lacquer(), draw_fill, false);
                    }
                } else {
                    // BuiltInCabinet, FrontWoodFascia, ChimneyExposed: canopy + mesh grease filters + warm LED bar + front control strip
                    let bw = b.w * S;
                    let bh = b.h * S;
                    let bd = b.d * S;
                    scene.add_box_ex(xf, Vec3::new(bw, bh, bd), hood_col, edge, hood_mat, draw_fill, draw_cab_edges);

                    // 2 or 3 recessed aluminum mesh grease-filter panels on underside (y - h/2 + 2mm)
                    let filter_cnt = if b.w >= 750.0 { 3 } else { 2 };
                    let margin_x = 0.028_f32.min(bw * 0.08);
                    let gap_x = 0.014_f32;
                    let usable_w = (bw - margin_x * 2.0 - gap_x * (filter_cnt as f32 - 1.0)).max(0.08);
                    let fw = usable_w / filter_cnt as f32;
                    let fd = (bd * 0.62).clamp(0.12, bd - 0.06);
                    let fy = -bh * 0.5 + 0.002;
                    let fz = bd * 0.05;
                    let mesh_col = [0.64, 0.68, 0.73, 1.0];
                    let rib_col = [0.42, 0.46, 0.52, 0.88];
                    for fi in 0..filter_cnt {
                        let fx = -bw * 0.5 + margin_x + fw * 0.5 + fi as f32 * (fw + gap_x);
                        let f_xf = xf * Mat4::from_translation(Vec3::new(fx, fy, fz));
                        scene.add_box_ex(
                            f_xf,
                            Vec3::new(fw, 0.006, fd),
                            mesh_col,
                            edge,
                            MatProps::metal(),
                            draw_fill,
                            draw_cab_edges,
                        );
                        if draw_fill {
                            let rib_y = fy - 0.0035;
                            for r in 1..=4 {
                                let t_r = r as f32 / 5.0 - 0.5;
                                let rz = fz + t_r * fd;
                                if is_studio {
                                    let r_xf = xf * Mat4::from_translation(Vec3::new(fx, rib_y, rz));
                                    scene.add_box_ex(
                                        r_xf,
                                        Vec3::new(fw * 0.92, 0.002, 0.004),
                                        rib_col,
                                        edge,
                                        MatProps::metal(),
                                        true,
                                        false,
                                    );
                                } else {
                                    scene.add_line(
                                        xf.transform_point3(Vec3::new(fx - fw * 0.46, rib_y, rz)),
                                        xf.transform_point3(Vec3::new(fx + fw * 0.46, rib_y, rz)),
                                        rib_col,
                                    );
                                }
                            }
                        }
                    }

                    // Warm-white LED light bar along underside
                    let led_xf = xf * Mat4::from_translation(Vec3::new(0.0, -bh * 0.5 - 0.001, -bd * 0.34));
                    scene.add_box_ex(
                        led_xf,
                        Vec3::new(bw * 0.66, 0.007, 0.024),
                        [1.0, 0.96, 0.84, 1.0],
                        edge,
                        MatProps::lacquer(),
                        draw_fill,
                        false,
                    );

                    // Sleek front control button strip
                    let ctrl_w = (bw * 0.34).min(0.18);
                    let ctrl_h = (bh * 0.36).min(0.024);
                    let ctrl_xf = xf * Mat4::from_translation(Vec3::new(0.0, 0.0, bd * 0.5 + 0.004));
                    scene.add_box_ex(
                        ctrl_xf,
                        Vec3::new(ctrl_w, ctrl_h, 0.007),
                        [0.06, 0.08, 0.11, 1.0],
                        edge,
                        MatProps::glossy_dark(),
                        draw_fill,
                        base_edges,
                    );
                    for bi in 0..4 {
                        let bx = (-0.36 + bi as f32 * 0.24) * ctrl_w;
                        let b_xf = ctrl_xf * Mat4::from_translation(Vec3::new(bx, 0.0, 0.004));
                        let bcol = if bi == 3 { [1.0, 0.94, 0.72, 1.0] } else { [0.84, 0.88, 0.93, 1.0] };
                        scene.add_box_ex(b_xf, Vec3::new(0.011, 0.009, 0.004), bcol, edge, MatProps::metal(), draw_fill, false);
                    }
                }
                continue;
            }

            // Sink aluminum protective bottom tray highlight
            if cab.category == CabinetCategory::Sink
                && cab.sink_alu_tray
                && b.role == Part3DRole::Rod
                && b.h <= 6.0
            {
                let alu_col = [0.84, 0.87, 0.91, 1.0];
                let alu_rib = [0.70, 0.74, 0.80, 1.0];
                scene.add_box_ex(
                    xf,
                    Vec3::new(b.w * S, (b.h.max(3.5)) * S, b.d * S),
                    alu_col,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    draw_cab_edges,
                );
                if draw_fill && b.w > 200.0 && b.d > 200.0 {
                    // Subtle embossed protective liner ribs on top face
                    for ri in 0..3 {
                        let rz = (-0.28 + ri as f32 * 0.28) * b.d * S;
                        let r_xf = xf * Mat4::from_translation(Vec3::new(0.0, b.h * 0.5 * S + 0.001, rz));
                        scene.add_box_ex(
                            r_xf,
                            Vec3::new(b.w * 0.90 * S, 0.002, 0.008),
                            alu_rib,
                            edge,
                            MatProps::metal(),
                            true,
                            false,
                        );
                    }
                }
                continue;
            }

            if b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Microwave {
                let bw = b.w * S;
                let bh = b.h * S;
                let bd = b.d * S;
                let fz = bd * 0.5;
                // Dark glossy body
                scene.add_box_ex(
                    xf,
                    Vec3::new(bw, bh, bd),
                    [0.10, 0.12, 0.16, 1.0],
                    edge,
                    MatProps::glossy_dark(),
                    draw_fill,
                    draw_cab_edges,
                );
                // Subtle brushed stainless outer bezel strips
                let bz_t = 0.014_f32;
                let inox = [0.78, 0.81, 0.85, 1.0];
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(0.0, bh * 0.5 - bz_t * 0.5, fz + 0.003)),
                    Vec3::new(bw, bz_t, 0.008),
                    inox,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(0.0, -bh * 0.5 + bz_t * 0.5, fz + 0.003)),
                    Vec3::new(bw, bz_t, 0.008),
                    inox,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(-bw * 0.5 + bz_t * 0.5, 0.0, fz + 0.003)),
                    Vec3::new(bz_t, bh, 0.008),
                    inox,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(bw * 0.5 - bz_t * 0.5, 0.0, fz + 0.003)),
                    Vec3::new(bz_t, bh, 0.008),
                    inox,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                // Dark glossy viewing glass door on left 70%
                let gw = bw * 0.66;
                let gh = bh * 0.74;
                let gx = -bw * 0.11;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(gx, 0.0, fz + 0.005)),
                    Vec3::new(gw, gh, 0.008),
                    [0.03, 0.04, 0.07, 1.0],
                    edge,
                    MatProps::glossy_dark(),
                    draw_fill,
                    base_edges,
                );
                // Digital clock LED strip + control panel on right side
                let cx = bw * 0.34;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(cx, bh * 0.22, fz + 0.006)),
                    Vec3::new(bw * 0.16, 0.022, 0.005),
                    [0.04, 0.06, 0.09, 1.0],
                    edge,
                    MatProps::glossy_dark(),
                    draw_fill,
                    false,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(cx, bh * 0.22, fz + 0.009)),
                    Vec3::new(bw * 0.11, 0.008, 0.003),
                    [0.24, 0.88, 0.96, 1.0],
                    edge,
                    MatProps::lacquer(),
                    draw_fill,
                    false,
                );
                // Vertical subtle stainless door handle
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(gx + gw * 0.5 + 0.012, 0.0, fz + 0.012)),
                    Vec3::new(0.010, gh * 0.65, 0.012),
                    inox,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                continue;
            }

            if b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Fridge {
                let bw = b.w * S;
                let bh = b.h * S;
                let bd = b.d * S;
                let fz = bd * 0.5;
                let inox_body = [0.79, 0.82, 0.86, 1.0];
                let inox_trim = [0.88, 0.90, 0.93, 1.0];
                let seam_dark = [0.10, 0.12, 0.16, 1.0];
                // Main crisp inox refrigerator body
                scene.add_box_ex(
                    xf,
                    Vec3::new(bw, bh, bd),
                    inox_body,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    draw_cab_edges,
                );
                // Horizontal upper fresh-food / lower freezer door seam (~36% from bottom)
                let seam_y = -bh * 0.14;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(0.0, seam_y, fz + 0.003)),
                    Vec3::new(bw * 0.985, 0.012, 0.008),
                    seam_dark,
                    edge,
                    MatProps::glossy_dark(),
                    draw_fill,
                    false,
                );
                // Subtle vertical stainless pocket handles (upper & lower doors, left side)
                let hx = -bw * 0.42;
                let upper_hy = seam_y + 0.18;
                let lower_hy = seam_y - 0.15;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(hx, upper_hy, fz + 0.012)),
                    Vec3::new(0.016, 0.24, 0.020),
                    inox_trim,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(hx, lower_hy, fz + 0.012)),
                    Vec3::new(0.016, 0.18, 0.020),
                    inox_trim,
                    edge,
                    MatProps::metal(),
                    draw_fill,
                    base_edges,
                );
                // Subtle digital temperature display near top-center of upper door
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(0.0, bh * 0.30, fz + 0.004)),
                    Vec3::new((bw * 0.20).min(0.14), 0.042, 0.006),
                    [0.05, 0.07, 0.10, 1.0],
                    edge,
                    MatProps::glossy_dark(),
                    draw_fill,
                    false,
                );
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(0.0, bh * 0.30, fz + 0.008)),
                    Vec3::new((bw * 0.10).min(0.07), 0.008, 0.002),
                    [0.32, 0.85, 0.98, 1.0],
                    edge,
                    MatProps::lacquer(),
                    draw_fill,
                    false,
                );
                continue;
            }

            if b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Dishwasher {
                let bw = b.w * S;
                let bh = b.h * S;
                let bd = b.d * S;
                if b.h <= 180.0 {
                    // Semi-integrated top brushed-inox control panel strip
                    let inox_strip = [0.81, 0.84, 0.88, 1.0];
                    scene.add_box_ex(
                        xf,
                        Vec3::new(bw, bh, bd),
                        inox_strip,
                        edge,
                        MatProps::metal(),
                        draw_fill,
                        draw_cab_edges,
                    );
                    let fz = bd * 0.5;
                    // Recessed pocket handle in center
                    scene.add_box_ex(
                        xf * Mat4::from_translation(Vec3::new(0.0, 0.0, fz + 0.003)),
                        Vec3::new((bw * 0.28).min(0.17), (bh * 0.34).min(0.036), 0.008),
                        [0.14, 0.16, 0.20, 1.0],
                        edge,
                        MatProps::glossy_dark(),
                        draw_fill,
                        base_edges,
                    );
                    // Digital LED window + indicator buttons on right
                    scene.add_box_ex(
                        xf * Mat4::from_translation(Vec3::new(bw * 0.28, 0.0, fz + 0.004)),
                        Vec3::new((bw * 0.14).min(0.08), (bh * 0.28).min(0.026), 0.006),
                        [0.04, 0.06, 0.09, 1.0],
                        edge,
                        MatProps::glossy_dark(),
                        draw_fill,
                        false,
                    );
                    scene.add_box_ex(
                        xf * Mat4::from_translation(Vec3::new(bw * 0.28, 0.0, fz + 0.008)),
                        Vec3::new((bw * 0.08).min(0.048), 0.007, 0.002),
                        [0.25, 0.86, 0.96, 1.0],
                        edge,
                        MatProps::lacquer(),
                        draw_fill,
                        false,
                    );
                    for bi in 0..3 {
                        let bx = -bw * 0.34 + bi as f32 * 0.028;
                        scene.add_box_ex(
                            xf * Mat4::from_translation(Vec3::new(bx, 0.0, fz + 0.004)),
                            Vec3::new(0.014, 0.010, 0.004),
                            [0.42, 0.46, 0.52, 1.0],
                            edge,
                            MatProps::metal(),
                            draw_fill,
                            false,
                        );
                    }
                } else {
                    // Main recessed dishwasher chassis
                    scene.add_box_ex(
                        xf,
                        Vec3::new(bw, bh, bd),
                        [0.72, 0.75, 0.80, 1.0],
                        edge,
                        MatProps::metal(),
                        draw_fill,
                        draw_cab_edges,
                    );
                }
                continue;
            }

            scene.add_box_ex(xf, Vec3::new(b.w * S, b.h * S, b.d * S), col, edge, mprop, draw_fill, draw_cab_edges);
            if b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Oven {
                let gf = xf * Mat4::from_translation(Vec3::new(0.0, -0.02, b.d * 0.5 * S + 0.006));
                scene.add_box_ex(gf, Vec3::new(b.w * 0.78 * S, b.h * 0.55 * S, 0.01), [0.03, 0.05, 0.08, 1.0], edge, MatProps::glossy_dark(), draw_fill, base_edges);
            }
        }

        if let Some(hc) = hl_edge {
            let pad = if is_cutlist_hl { 0.026 } else { 0.014 };
            if cab.category.is_l_corner() {
                let cg = corner_local_geometry(cab);
                let hp = pad * 0.5;
                let base_pts: Vec<(f32, f32)> = cg.footprint_poly.iter().map(|p| (p.x * S, p.y * S)).collect();
                let l_pts = offset_poly_outward_2d(&base_pts, hp);
                add_prism_y_triangulated(
                    &mut scene,
                    cab_xf,
                    &l_pts,
                    cab.height * S + hp,
                    cab.height * S + pad,
                    hc,
                    hc,
                    MatProps::matte_wood(),
                    false,
                    true,
                );
            } else {
                let ob_xf = cab_xf * Mat4::from_translation(Vec3::new(cab.width * 0.5 * S, cab.height * 0.5 * S, cab.depth * 0.5 * S));
                scene.add_box_outline(ob_xf, Vec3::new(cab.width * S + pad, cab.height * S + pad, cab.depth * S + pad), hc);
            }
        }
    }

    // Auto Trim (countertop, backsplash, stepped crown, light rail, continuous plinth) + sink/faucet & hob/burners
    let trim = generate_auto_trim(design);
    let nearest_trim_front = |tx: f32, tz: f32, is_crown: bool| -> Option<([f32; 4], MatProps)> {
        let mut best_d = f32::INFINITY;
        let mut best_id: Option<&str> = None;
        for c in &design.cabinets {
            let matched = if is_crown {
                c.crown_mode == TrimJoinMode::JoinedRun
            } else {
                c.light_rail_mode == TrimJoinMode::JoinedRun
            };
            if !matched {
                continue;
            }
            let d2 = (c.x + c.width * 0.5 - tx).powi(2) + (c.z + c.depth * 0.5 - tz).powi(2);
            if d2 < best_d {
                best_d = d2;
                best_id = Some(c.front_material_id.as_str());
            }
        }
        best_id.map(|id| (mat_color(mats, &design.material_snapshots, id), mat_props_for(mats, id)))
    };
    for tb in trim.boxes {
        if !show_countertop && (tb.kind == 0 || tb.kind == 1) {
            continue;
        }
        if !tb.poly.is_empty() {
            let poly_xf = Mat4::from_translation(Vec3::new(tb.x * S, 0.0, tb.z * S))
                * Mat4::from_rotation_y(tb.rotation_y.to_radians());
            let pts: Vec<(f32, f32)> = tb.poly.iter().map(|p| (p.x * S, p.y * S)).collect();
            let t_mat = if tb.kind == 0 || tb.kind == 1 {
                MatProps::countertop()
            } else {
                MatProps::matte_wood()
            };
            add_prism_y_triangulated(
                &mut scene,
                poly_xf,
                &pts,
                (tb.cy + tb.h * 0.5) * S,
                tb.h * S,
                rgba_f(tb.color, None),
                def_edge,
                t_mat,
                draw_fill,
                base_edges,
            );
            continue;
        }
        let xf = Mat4::from_translation(Vec3::new(tb.x * S, 0.0, tb.z * S)) * Mat4::from_rotation_y(tb.rotation_y.to_radians()) * Mat4::from_translation(Vec3::new(tb.cx * S, tb.cy * S, tb.cz * S));
        if tb.kind == 2 {
            let (c_col, c_mat) = nearest_trim_front(tb.x, tb.z, true)
                .unwrap_or_else(|| (rgba_f(tb.color, None), MatProps::lacquer()));
            add_stepped_crown(
                &mut scene,
                xf,
                tb.w * S,
                tb.h * S,
                tb.d * S,
                c_col,
                def_edge,
                c_mat,
                draw_fill,
                base_edges,
            );
            continue;
        }
        if tb.kind == 3 {
            let (lr_col, lr_mat) = nearest_trim_front(tb.x, tb.z, false)
                .unwrap_or_else(|| (rgba_f(tb.color, None), MatProps::lacquer()));
            scene.add_box_ex(xf, Vec3::new(tb.w * S, tb.h * S, tb.d * S), lr_col, def_edge, lr_mat, draw_fill, base_edges);
            if tb.w > 80.0 {
                let led_xf = xf * Mat4::from_translation(Vec3::new(0.0, -tb.h * 0.5 * S - 0.001, -tb.d * 0.15 * S));
                scene.add_box_ex(
                    led_xf,
                    Vec3::new((tb.w * 0.88) * S, 0.004, 0.008),
                    [1.0, 0.96, 0.84, 1.0],
                    def_edge,
                    MatProps::lacquer(),
                    draw_fill,
                    false,
                );
            }
            continue;
        }
        let t_mat = if tb.kind == 0 || tb.kind == 1 { MatProps::countertop() } else { MatProps::matte_wood() };
        scene.add_box_ex(xf, Vec3::new(tb.w * S, tb.h * S, tb.d * S), rgba_f(tb.color, None), def_edge, t_mat, draw_fill, base_edges);

        if tb.cutout == ApplianceType::Sink {
            let sw = (tb.w * 0.68 * S).min(0.54);
            let sd = (tb.d * 0.62 * S).min(0.40);
            // Stainless steel basin rim + recessed inner bowl
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.004, 0.0)), Vec3::new(sw, 0.010, sd), [0.76, 0.79, 0.83, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.009, 0.0)), Vec3::new(sw - 0.04, 0.006, sd - 0.04), [0.42, 0.45, 0.50, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            // Faucet vertical stem + gooseneck horizontal spout
            let stem_xf = xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.13, -sd * 0.5 - 0.025));
            scene.add_box_ex(stem_xf, Vec3::new(0.024, 0.25, 0.024), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            let spout_xf = xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.255, -sd * 0.5 + 0.065));
            scene.add_box_ex(spout_xf, Vec3::new(0.020, 0.020, 0.19), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
        } else if tb.cutout == ApplianceType::Hob {
            let hw_m = (tb.w * 0.75 * S).min(0.58);
            let hd_m = (tb.d * 0.75 * S).min(0.48);
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.006, 0.0)), Vec3::new(hw_m, 0.012, hd_m), [0.06, 0.08, 0.11, 1.0], def_edge, MatProps::glossy_dark(), draw_fill, base_edges);
            // 4 burner discs
            for (bx, bz, bs) in [(-0.24, -0.22, 0.15), (0.24, -0.22, 0.12), (-0.24, 0.22, 0.11), (0.24, 0.22, 0.17)] {
                let bxf = xf * Mat4::from_translation(Vec3::new(bx * hw_m, tb.h * 0.5 * S + 0.014, bz * hd_m));
                scene.add_box_ex(bxf, Vec3::new(bs, 0.005, bs), [0.16, 0.18, 0.22, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            }
        }
    }

    // Custom Solids + 4 legs for Tables
    for sol in &design.solids {
        let sm = build_filleted_polygon(&sol.profile, sol.fillet_radius, 4);
        let pts: Vec<(f32, f32)> = sm.iter().map(|p| (p.x * S, p.y * S)).collect();
        let sol_rot = sol.rotation_y.to_radians();
        let xf = Mat4::from_translation(Vec3::new(sol.x * S, sol.y * S, sol.z * S)) * Mat4::from_rotation_y(sol_rot);
        let col = mat_color(mats, &design.material_snapshots, &sol.material_id);
        let mprop = mat_props_for(mats, &sol.material_id);
        let s_edge = if is_wire { wire_line_col } else { [0.96, 0.62, 0.04, 0.85] };
        if sol.kind == SolidKind::Table {
            scene.add_prism_y_ex(xf, &pts, 0.0, sol.thickness * S, col, s_edge, mprop, draw_fill, base_edges);
            let (x0, y0, x1, y1) = polygon_bounds(&sm);
            let tw = (x1 - x0) * S;
            let td = (y1 - y0) * S;
            let leg_h = (sol.y - sol.thickness).max(100.0) * S;
            let inset_x = (tw * 0.14).min(0.14);
            let inset_z = (td * 0.14).min(0.14);
            let leg_col = [0.14, 0.16, 0.20, 1.0];
            for (lx, lz) in [
                (x0 * S + inset_x, y0 * S + inset_z),
                (x1 * S - inset_x, y0 * S + inset_z),
                (x0 * S + inset_x, y1 * S - inset_z),
                (x1 * S - inset_x, y1 * S - inset_z),
            ] {
                let leg_xf = xf * Mat4::from_translation(Vec3::new(lx, -sol.thickness * S - leg_h * 0.5, lz));
                scene.add_box_ex(leg_xf, Vec3::new(0.055, leg_h, 0.055), leg_col, s_edge, MatProps::metal(), draw_fill, base_edges);
            }
            if is_studio {
                let center = xf.transform_point3(Vec3::new((x0 + x1) * 0.5 * S, 0.0, (y0 + y1) * 0.5 * S));
                scene.add_floor_shadow(center.x, center.z, tw * 0.92, td * 0.92, sol_rot, 0.22);
            }
        } else {
            scene.add_prism_xy_ex(xf, &pts, sol.thickness * S, col, s_edge, mprop, draw_fill, base_edges);
        }
    }

    // Auto-Kitchen / Auto-Wardrobe Generator Ghost Preview in 3D (translucent cyan holograms)
    if let Some(ghosts) = ghost_cabinets {
        let gcol = [0.16, 0.78, 0.96, 0.32];
        let gedge = [0.22, 0.88, 0.98, 0.95];
        for g in ghosts {
            let base_xf = Mat4::from_translation(Vec3::new(g.x * S, g.y * S, g.z * S))
                * Mat4::from_rotation_y(g.rotation_y.to_radians());
            if g.category.is_l_corner() {
                let cg = corner_local_geometry(g);
                let l_pts: Vec<(f32, f32)> = cg.footprint_poly.iter().map(|p| (p.x * S, p.y * S)).collect();
                add_prism_y_triangulated(
                    &mut scene,
                    base_xf,
                    &l_pts,
                    g.height * S,
                    g.height * S,
                    gcol,
                    gedge,
                    MatProps::glass(),
                    true,
                    true,
                );
            } else {
                let g_xf = base_xf
                    * Mat4::from_translation(Vec3::new(g.width * 0.5 * S, g.height * 0.5 * S, g.depth * 0.5 * S));
                scene.add_box_ex(
                    g_xf,
                    Vec3::new(g.width * S, g.height * S, g.depth * S),
                    gcol,
                    gedge,
                    MatProps::glass(),
                    true,
                    true,
                );
            }
        }
    }

    scene
}

fn project_to_screen(p_world: Vec3, vp_mat: Mat4, rect: Rect) -> Option<Pos2> {
    let clip = vp_mat * p_world.extend(1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some(Pos2::new(
        rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(),
        rect.top() + (0.5 - ndc.y * 0.5) * rect.height(),
    ))
}

fn dist_point_to_seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-4 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn min_dist_to_ring(p: Pos2, ring_pts: &[Pos2]) -> f32 {
    let mut best = f32::INFINITY;
    for seg in ring_pts.windows(2) {
        let d = dist_point_to_seg(p, seg[0], seg[1]);
        if d < best {
            best = d;
        }
    }
    best
}

#[allow(clippy::too_many_arguments)]
fn add_stepped_crown(
    scene: &mut GlSceneData,
    xf: Mat4,
    w: f32,
    h: f32,
    d: f32,
    base_col: [f32; 4],
    edge: [f32; 4],
    mat: MatProps,
    draw_fill: bool,
    draw_edges: bool,
) {
    let h1 = h * 0.55;
    let h2 = h - h1;
    let y1 = -h * 0.5 + h1 * 0.5;
    let y2 = h * 0.5 - h2 * 0.5;
    let lower_col = [
        (base_col[0] * 0.90).clamp(0.0, 1.0),
        (base_col[1] * 0.90).clamp(0.0, 1.0),
        (base_col[2] * 0.90).clamp(0.0, 1.0),
        base_col[3],
    ];
    let upper_col = [
        (base_col[0] * 1.04).clamp(0.0, 1.0),
        (base_col[1] * 1.04).clamp(0.0, 1.0),
        (base_col[2] * 1.04).clamp(0.0, 1.0),
        base_col[3],
    ];
    if w >= d {
        // Front crown molding: lower recessed cove band + upper projecting lip (+Z forward)
        let d1 = (d * 0.64).max(0.014);
        let z1 = -(d - d1) * 0.5;
        let w1 = if w > 0.08 { w - 0.010 } else { w };
        scene.add_box_ex(
            xf * Mat4::from_translation(Vec3::new(0.0, y1, z1)),
            Vec3::new(w1, h1, d1),
            lower_col,
            edge,
            mat,
            draw_fill,
            draw_edges,
        );
        let d2 = d + 0.010;
        let z2 = 0.005;
        scene.add_box_ex(
            xf * Mat4::from_translation(Vec3::new(0.0, y2, z2)),
            Vec3::new(w + 0.008, h2, d2),
            upper_col,
            edge,
            mat,
            draw_fill,
            draw_edges,
        );
    } else {
        // Side-return crown molding: lower recessed cove + upper projecting lip
        let w1 = (w * 0.68).max(0.014);
        scene.add_box_ex(
            xf * Mat4::from_translation(Vec3::new(0.0, y1, 0.0)),
            Vec3::new(w1, h1, d * 0.98),
            lower_col,
            edge,
            mat,
            draw_fill,
            draw_edges,
        );
        scene.add_box_ex(
            xf * Mat4::from_translation(Vec3::new(0.0, y2, 0.004)),
            Vec3::new(w + 0.008, h2, d + 0.008),
            upper_col,
            edge,
            mat,
            draw_fill,
            draw_edges,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn add_shaker_trim(
    scene: &mut GlSceneData,
    door_xf: Mat4,
    w: f32,
    h: f32,
    d: f32,
    base_col: [f32; 4],
    edge: [f32; 4],
    mat: MatProps,
    draw_fill: bool,
    draw_edges: bool,
) {
    let rail = 0.045_f32.min(w * 0.22).min(h * 0.22);
    let proud = 0.0045_f32;
    let z = d * 0.5 + proud * 0.5;
    let c = [
        (base_col[0] * 1.04).min(1.0),
        (base_col[1] * 1.04).min(1.0),
        (base_col[2] * 1.04).min(1.0),
        base_col[3],
    ];
    scene.add_box_ex(door_xf * Mat4::from_translation(Vec3::new(0.0, (h - rail) * 0.5, z)), Vec3::new(w, rail, proud), c, edge, mat, draw_fill, draw_edges);
    scene.add_box_ex(door_xf * Mat4::from_translation(Vec3::new(0.0, -(h - rail) * 0.5, z)), Vec3::new(w, rail, proud), c, edge, mat, draw_fill, draw_edges);
    scene.add_box_ex(door_xf * Mat4::from_translation(Vec3::new(-(w - rail) * 0.5, 0.0, z)), Vec3::new(rail, h - rail * 2.0, proud), c, edge, mat, draw_fill, draw_edges);
    scene.add_box_ex(door_xf * Mat4::from_translation(Vec3::new((w - rail) * 0.5, 0.0, z)), Vec3::new(rail, h - rail * 2.0, proud), c, edge, mat, draw_fill, draw_edges);
}

pub fn fit_camera_to_scene(vp: &mut Viewport3DState, st: &AppState, aspect: f32) {
    const S: f32 = 0.001;
    let Some(prj) = st.active_project() else { return };
    let d = &prj.design;
    // If specific cabinets are selected, zoom to selection bounds; else fit entire room
    if !st.selected_cabinets.is_empty() {
        let mut min_v = Vec3::splat(f32::MAX);
        let mut max_v = Vec3::splat(f32::MIN);
        let mut any = false;
        for c in &d.cabinets {
            if st.is_cabinet_selected(&c.id) {
                let bb = cabinet_world_aabb(c);
                min_v = min_v.min(Vec3::new(bb.min_x * S, bb.min_y * S, bb.min_z * S));
                max_v = max_v.max(Vec3::new(bb.max_x * S, bb.max_y * S, bb.max_z * S));
                any = true;
            }
        }
        if any {
            vp.cam.fit_bounds(min_v, max_v, aspect);
            return;
        }
    }
    vp.cam.fit_bounds(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(d.width * S, (d.height * 0.85).max(1800.0) * S, d.depth * S),
        aspect,
    );
}

pub fn render_viewport_3d(ui: &mut egui::Ui, vp: &mut Viewport3DState, st: &mut AppState, now: f64, _avail: Vec2) {
    // Poll async screenshot result from previous paint callback
    let taken_res = vp.screenshot_result.lock().unwrap().take();
    if let Some(res) = taken_res {
        match res {
            Ok(msg) => st.notify(msg, now),
            Err(err) => st.notify(
                if is_en() {
                    format!("Render PNG error: {}", err)
                } else {
                    format!("Render PNG hatası: {}", err)
                },
                now,
            ),
        }
    }

    let pal = VpChromePalette::from_dark(ui.visuals().dark_mode);
    let mut fit_requested = false;

    // Native Windows Grouped CAD Viewport Toolbar (laid out FIRST before measuring canvas height)
    let grp_frame = || {
        egui::Frame::new()
            .fill(pal.toolbar_bg)
            .stroke(egui::Stroke::new(1.0_f32, pal.toolbar_border))
            .corner_radius(3.0)
            .inner_margin(egui::Margin::symmetric(6, 3))
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);

        // Group 1: Camera Views
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            if ui.small_button(tr("İzo", "Iso")).on_hover_text(tr("İzometrik kamera görünümü", "Isometric camera view")).clicked() { vp.cam.set_iso(); }
            if ui.small_button(tr("Üst", "Top")).on_hover_text(tr("Üstten bakış", "Top view")).clicked() { vp.cam.set_top(); }
            if ui.small_button(tr("Ön", "Front")).on_hover_text(tr("Önden bakış", "Front view")).clicked() { vp.cam.set_front(); }
            if ui.small_button(tr("Yan", "Side")).on_hover_text(tr("Yandan bakış", "Side view")).clicked() { vp.cam.set_right(); }
            if ui.small_button(tr("Sığdır", "Fit")).on_hover_text(tr("Seçimi veya sahneyi ekrana sığdır (F)", "Fit selection or scene to view (F)")).clicked() {
                fit_requested = true;
            }
        });

        // Group 2: Projection & Navigation
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let proj_lbl = if is_en() {
                match vp.cam.projection {
                    ProjectionMode::Perspective => "Perspective",
                    ProjectionMode::Orthographic => "Ortho",
                }
            } else {
                vp.cam.projection.label()
            };
            if ui.small_button(proj_lbl).on_hover_text(tr("Perspektif / Ortografik (CAD) projeksiyon geçişi", "Toggle Perspective / Orthographic (CAD) projection")).clicked() {
                vp.cam.projection = match vp.cam.projection {
                    ProjectionMode::Perspective => ProjectionMode::Orthographic,
                    ProjectionMode::Orthographic => ProjectionMode::Perspective,
                };
            }
            let preset_lbl = if is_en() {
                match vp.cam.preset {
                    CadNavPreset::CadStandard => "CAD (Mid:Pan)",
                    CadNavPreset::BlenderSolidWorks => "Blender (Mid:Orbit)",
                }
            } else {
                vp.cam.preset.label()
            };
            if ui.small_button(preset_lbl).on_hover_text(tr("Orta tuş davranışını değiştir (CAD Pan / Blender Orbit)", "Switch middle-button navigation (CAD Pan / Blender Orbit)")).clicked() {
                vp.cam.preset = match vp.cam.preset {
                    CadNavPreset::CadStandard => CadNavPreset::BlenderSolidWorks,
                    CadNavPreset::BlenderSolidWorks => CadNavPreset::CadStandard,
                };
            }
            ui.toggle_value(&mut vp.cam.invert_zoom, tr("Ters Zoom", "Invert Zoom"))
                .on_hover_text(tr("Fare tekerleği yakınlaşma/uzaklaşma yönünü tersine çevir", "Invert mouse wheel zoom direction"));
        });

        // Group 3: Render Mode
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            for m in RenderMode3D::ALL {
                let short_lbl = match m {
                    RenderMode3D::Wireframe => tr("Tel", "Wire"),
                    RenderMode3D::ShadedEdges => "CAD",
                    RenderMode3D::Solid => tr("Tam 3D", "Full 3D"),
                    RenderMode3D::StudioRender => tr("Stüdyo", "Studio"),
                };
                let tip = if is_en() {
                    match m {
                        RenderMode3D::Wireframe => "Wireframe",
                        RenderMode3D::ShadedEdges => "CAD Shaded",
                        RenderMode3D::Solid => "Full 3D Solid",
                        RenderMode3D::StudioRender => "Studio Render",
                    }
                } else {
                    m.label()
                };
                ui.selectable_value(&mut st.render_mode, m, short_lbl)
                    .on_hover_text(tip);
            }
            if st.render_mode == RenderMode3D::StudioRender {
                ui.add(
                    egui::DragValue::new(&mut st.studio_light_deg)
                        .range(0.0..=360.0)
                        .speed(2.0)
                        .prefix(tr("Işık ", "Light "))
                        .suffix("°"),
                )
                .on_hover_text(tr("Stüdyo ışık açısı", "Studio light angle"));
            }
        });

        // Group 4: Scene Toggles
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.toggle_value(&mut st.show_walls, tr("Duvar", "Walls")).on_hover_text(tr("Duvarları ve zemini göster/gizle", "Show/hide walls and floor"));
            ui.toggle_value(&mut st.show_fixtures, tr("Tesisat", "MEP")).on_hover_text(tr("Pencere, kapı ve tesisatları göster/gizle", "Show/hide windows, doors, and utilities"));
            ui.checkbox(&mut st.show_countertop, tr("Tezgah", "Countertop"))
                .on_hover_text(tr("Tezgah ve süpürgeliği göster/gizle (üst 10cm kayıtları görmek için kapatabilirsiniz)", "Show/hide countertop and backsplash (toggle off to inspect top 100mm rails)"));
            ui.toggle_value(&mut st.xray_doors, tr("Röntgen", "X-Ray")).on_hover_text(tr("Kapakları şeffaf yap (iç rafları ve bölmeleri gör)", "Make doors transparent (inspect interior shelves & compartments)"));
        });
    });

    ui.add_space(2.0);
    // Row 2: Door Open, Exploded Assembly & PNG Render (dedicated row so sliders & % readouts never clip)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().slider_width = 72.0;
                ui.label(egui::RichText::new(tr("Kapak:", "Doors:")).size(11.0).color(pal.text_muted));
                ui.add(
                    egui::Slider::new(&mut st.door_open_pct, 0.0..=100.0)
                        .max_decimals(0)
                        .suffix("%")
                        .show_value(true),
                )
                .on_hover_text(tr("Kapak ve çekmece açılma yüzdesi", "Door & drawer opening percentage"));
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.spacing_mut().slider_width = 72.0;
                ui.label(egui::RichText::new(tr("Patlat:", "Explode:")).size(11.0).color(pal.text_muted));
                ui.add(
                    egui::Slider::new(&mut st.explode_pct, 0.0..=100.0)
                        .max_decimals(0)
                        .suffix("%")
                        .show_value(true),
                )
                .on_hover_text(tr("Patlatılmış Montaj Görünümü — tüm parçaları ayırarak birleşimleri incele", "Exploded Assembly View — separate all parts to inspect joints"));
            });
            if ui.small_button("PNG").on_hover_text(tr("Yüksek kaliteli 3D Render PNG kaydet", "Save high-quality 3D Render PNG")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("atolyecad_render.png")
                    .add_filter(tr("PNG Görüntü", "PNG Image"), &["png"])
                    .save_file()
                {
                    vp.pending_screenshot = Some(path);
                    ui.ctx().request_repaint();
                }
            }
        });
    });

    // Compute remaining space AFTER the toolbar has wrapped & laid out, reserving exact height for bottom hint bar
    let rem = ui.available_size();
    let hint_h = 20.0_f32;
    let canvas_size = Vec2::new(rem.x.max(200.0), (rem.y - hint_h - 4.0).max(160.0));
    let aspect = (canvas_size.x / canvas_size.y.max(1.0)).max(0.1);
    if fit_requested {
        fit_camera_to_scene(vp, st, aspect);
    }

    let (rect, resp) = ui.allocate_exact_size(canvas_size, Sense::click_and_drag());

    let vp_mat = vp.cam.vp_matrix(aspect);
    let inv_vp = vp_mat.inverse();

    // Handle 3D Hover, Direct 3D Dragging, Solid Collision & Right-Click Interchangeable Context Menu
    let pointer_pos = resp.hover_pos().or_else(|| ui.input(|i| i.pointer.interact_pos()));
    let shift_down = ui.input(|i| i.modifiers.shift);
    let ctrl_down = ui.input(|i| i.modifiers.ctrl);

    // Check if pointer is over top-right ViewCube gizmo area or floating 3D Hood quick-bar
    let gizmo_guard = Rect::from_min_size(
        Pos2::new(rect.right() - 92.0, rect.top() + 4.0),
        Vec2::splat(88.0),
    );
    let over_hood_bar = pointer_pos
        .and_then(|p| vp.hood_bar_rect.map(|r| r.contains(p)))
        .unwrap_or(false);
    let over_gizmo = over_hood_bar || pointer_pos.map(|p| gizmo_guard.contains(p)).unwrap_or(false);

    // Precompute interactive 3D Direct-Manipulation Handles on selected Hood (FrontWoodFascia)
    struct HoodHandleItem {
        kind: u8, // 0=TopHeight, 1=BottomOffset, 2=FrontOffset
        pos_scr: Pos2,
        screen_dir: Vec2,
        mm_per_px: f32,
        cur_val: f32,
        col: Color32,
        tag: &'static str,
    }
    struct HoodFasciaHandlesLayout {
        cab_id: String,
        handles: [HoodHandleItem; 3],
    }
    let hood_handles: Option<HoodFasciaHandlesLayout> = if st.selected_cabinet_count() == 1 {
        st.selected_cabinet_id().and_then(|sid| {
            st.active_project().and_then(|p| {
                p.design.cabinets.iter().find(|c| c.id == sid).and_then(|c| {
                    let is_hood = c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood;
                    if !is_hood || c.hood_config.style != HoodStyle::FrontWoodFascia {
                        return None;
                    }
                    const S: f32 = 0.001;
                    let t = if c.board_thickness > 4.0 { c.board_thickness } else { 18.0 };
                    let hc = &c.hood_config;
                    let fh = hc.fascia_height_mm.clamp(60.0, 650.0);
                    let f_bot = hc.fascia_bottom_offset_mm;
                    let f_top = f_bot + fh;
                    let f_mid = f_bot + fh * 0.5;
                    let f_front_z = c.depth + t + 2.0 + hc.fascia_front_offset_mm;
                    let cab_xf = Mat4::from_translation(Vec3::new(c.x * S, c.y * S, c.z * S))
                        * Mat4::from_rotation_y(c.rotation_y.to_radians());
                    let front_n = cab_xf.transform_vector3(Vec3::Z).normalize_or_zero();

                    let mk_handle = |kind: u8, local_pt: Vec3, world_dir: Vec3, cur_val: f32, col: Color32, tag: &'static str| -> Option<HoodHandleItem> {
                        let wp = cab_xf.transform_point3(local_pt * S);
                        let p0 = project_to_screen(wp, vp_mat, rect)?;
                        let ref_m = 0.20_f32;
                        let p1 = project_to_screen(wp + world_dir * ref_m, vp_mat, rect)?;
                        let v = p1 - p0;
                        let px_len = v.length();
                        let (sdir, mm_per_px) = if px_len >= 4.0 {
                            (v / px_len, (ref_m * 1000.0) / px_len)
                        } else {
                            // Fallback when axis points almost directly toward camera
                            (Vec2::new(0.0, 1.0), 3.0)
                        };
                        Some(HoodHandleItem {
                            kind,
                            pos_scr: p0,
                            screen_dir: sdir,
                            mm_per_px: mm_per_px.clamp(0.4, 14.0),
                            cur_val,
                            col,
                            tag,
                        })
                    };

                    let h_top = mk_handle(
                        0,
                        Vec3::new(c.width * 0.5, f_top, f_front_z),
                        Vec3::Y,
                        hc.fascia_height_mm,
                        Color32::from_rgb(245, 158, 11),
                        tr("↑↓ Yükseklik", "↑↓ Height"),
                    )?;
                    let h_bot = mk_handle(
                        1,
                        Vec3::new(c.width * 0.5, f_bot, f_front_z),
                        Vec3::Y,
                        hc.fascia_bottom_offset_mm,
                        Color32::from_rgb(16, 185, 129),
                        tr("↑↓ Alt Kot", "↑↓ Bottom Offset"),
                    )?;
                    let h_front = mk_handle(
                        2,
                        Vec3::new(c.width * 0.5, f_mid, f_front_z),
                        front_n,
                        hc.fascia_front_offset_mm,
                        Color32::from_rgb(56, 189, 248),
                        tr("↔ Ön Mesafe", "↔ Front Offset"),
                    )?;
                    Some(HoodFasciaHandlesLayout {
                        cab_id: c.id.clone(),
                        handles: [h_top, h_bot, h_front],
                    })
                })
            })
        })
    } else {
        None
    };

    // Precompute 3D Transform Gizmo geometry for single selected cabinet (X/Y/Z axes + XZ Y-rotation ring)
    struct Gizmo3DLayout {
        cab_id: String,
        cab_pos_mm: Vec3,
        cab_rot_y: f32,
        origin_scr: Pos2,
        axes: [(u8, Pos2, Vec2, f32, Color32, &'static str); 3], // (axis, end_scr, screen_dir, mm_per_px, col, lbl)
        ring_pts: Vec<Pos2>,
    }
    let gizmo_3d: Option<Gizmo3DLayout> = if st.show_3d_gizmo && st.selected_cabinet_count() == 1 {
        st.selected_cabinet_id().and_then(|sid| {
            st.active_project().and_then(|p| {
                p.design.cabinets.iter().find(|c| c.id == sid).and_then(|c| {
                    let bb = cabinet_world_aabb(c);
                    let center_m = Vec3::new(
                        (bb.min_x + bb.max_x) * 0.5 * 0.001,
                        (bb.min_y + bb.max_y) * 0.5 * 0.001,
                        (bb.min_z + bb.max_z) * 0.5 * 0.001,
                    );
                    let arm_m = (vp.cam.distance * 0.16).clamp(0.32, 0.90);
                    let o_scr = project_to_screen(center_m, vp_mat, rect)?;
                    let ex = project_to_screen(center_m + Vec3::X * arm_m, vp_mat, rect)?;
                    let ey = project_to_screen(center_m + Vec3::Y * arm_m, vp_mat, rect)?;
                    let ez = project_to_screen(center_m + Vec3::Z * arm_m, vp_mat, rect)?;
                    let mk = |axis: u8, end: Pos2, col: Color32, lbl: &'static str| {
                        let v = end - o_scr;
                        let px_len = v.length().max(12.0);
                        let dir = v / px_len;
                        let mm_per_px = (arm_m * 1000.0) / px_len;
                        (axis, end, dir, mm_per_px, col, lbl)
                    };
                    let ring_r = arm_m * 0.72;
                    let mut ring_pts = Vec::with_capacity(25);
                    for seg_i in 0..=24 {
                        let theta = (seg_i as f32 / 24.0) * std::f32::consts::TAU;
                        let wp = center_m + Vec3::new(theta.cos() * ring_r, 0.0, theta.sin() * ring_r);
                        if let Some(sp) = project_to_screen(wp, vp_mat, rect) {
                            ring_pts.push(sp);
                        }
                    }
                    Some(Gizmo3DLayout {
                        cab_id: c.id.clone(),
                        cab_pos_mm: Vec3::new(c.x, c.y, c.z),
                        cab_rot_y: c.rotation_y,
                        origin_scr: o_scr,
                        axes: [
                            mk(0, ex, Color32::from_rgb(239, 68, 68), "X"),
                            mk(1, ey, Color32::from_rgb(34, 197, 94), "Y"),
                            mk(2, ez, Color32::from_rgb(59, 130, 246), "Z"),
                        ],
                        ring_pts,
                    })
                })
            })
        })
    } else {
        None
    };

    if let Some(pp) = pointer_pos {
        if rect.contains(pp) && !over_gizmo && matches!(vp.drag, DragTarget::None) {
            let ray = screen_to_ray(pp, rect, inv_vp);
            if let Some(hit) = ray_plane_y(&ray, 0.0) {
                st.cursor_world_mm = Some((hit.x * 1000.0, hit.z * 1000.0));
            }
            if let Some(p) = st.active_project() {
                st.hovered = pick_3d(&ray, &p.design);
            }
        }
    }

    // Single left-click selection (supports Ctrl/Shift multi-select in 3D too!)
    if !over_gizmo && resp.clicked_by(egui::PointerButton::Primary) {
        vp.context_menu_open = false;
        if let Some(pp) = resp.interact_pointer_pos() {
            let ray = screen_to_ray(pp, rect, inv_vp);
            let picked = st.active_project().map(|p| pick_3d(&ray, &p.design)).unwrap_or(Selection::None);
            match picked {
                Selection::Cabinet(id) => {
                    if ctrl_down || shift_down {
                        st.toggle_cabinet_selection(id);
                    } else {
                        st.select_single_cabinet(id);
                    }
                }
                Selection::Fixture(id) => st.select_fixture(id),
                Selection::Structure(id) => st.select_structure(id),
                Selection::None => {
                    if !ctrl_down && !shift_down {
                        st.clear_selection();
                    }
                }
            }
        }
    }

    if !over_gizmo && resp.drag_started_by(egui::PointerButton::Primary) {
        vp.context_menu_open = false;
        if let Some(pp) = pointer_pos {
            // Check 3D Hood FrontWoodFascia direct handles FIRST (before 3D gizmo / cabinet drag / orbit)!
            let mut hit_gizmo = false;
            if let Some(ref hh) = hood_handles {
                let mut best_d = 14.0_f32;
                let mut chosen: Option<&HoodHandleItem> = None;
                for h in &hh.handles {
                    let d = pp.distance(h.pos_scr);
                    if d < best_d {
                        best_d = d;
                        chosen = Some(h);
                    }
                }
                if let Some(h) = chosen {
                    st.push_undo_coalesced(
                        "hood_fascia_3d",
                        tr("Davlumbaz Ön Ahşap 3D Düzenlendi", "Hood Front Wood 3D Edited"),
                        now,
                    );
                    vp.drag = DragTarget::HoodFasciaHandle {
                        id: hh.cab_id.clone(),
                        handle_kind: h.kind,
                        start_val: h.cur_val,
                        start_pointer: pp,
                        screen_dir: h.screen_dir,
                        mm_per_px: h.mm_per_px,
                    };
                    hit_gizmo = true;
                }
            }

            // Check 3D Transform Gizmo axis arrows & Y-rotation ring next!
            if !hit_gizmo {
            if let Some(ref g) = gizmo_3d {
                let mut best_d = 12.0_f32;
                let mut chosen = None;
                for &(axis, end, sdir, mm_per_px, _col, _lbl) in &g.axes {
                    let d = dist_point_to_seg(pp, g.origin_scr, end);
                    if d < best_d {
                        best_d = d;
                        chosen = Some((axis, sdir, mm_per_px));
                    }
                }
                let ring_d = min_dist_to_ring(pp, &g.ring_pts);
                if ring_d <= 9.0 && (chosen.is_none() || ring_d < best_d) {
                    let start_angle = (pp.y - g.origin_scr.y).atan2(pp.x - g.origin_scr.x);
                    st.push_undo_named(tr("3D Gizmo Döndürme", "3D Gizmo Rotate"));
                    vp.drag = DragTarget::GizmoRotate {
                        id: g.cab_id.clone(),
                        start_rot: g.cab_rot_y,
                        center_scr: g.origin_scr,
                        start_angle,
                    };
                    hit_gizmo = true;
                } else if let Some((axis, sdir, mm_per_px)) = chosen {
                    let ax = match axis { 0 => "X", 1 => "Y", _ => "Z" };
                    st.push_undo_named(if is_en() {
                        format!("3D Gizmo {} Move", ax)
                    } else {
                        format!("3D Gizmo {} Taşıma", ax)
                    });
                    vp.drag = DragTarget::GizmoAxis {
                        id: g.cab_id.clone(),
                        axis,
                        start_cab_pos: g.cab_pos_mm,
                        start_pointer: pp,
                        screen_dir: sdir,
                        mm_per_px,
                    };
                    hit_gizmo = true;
                }
            }
            }

            if !hit_gizmo {
            let ray = screen_to_ray(pp, rect, inv_vp);
            let picked = st.active_project().map(|p| pick_3d(&ray, &p.design)).unwrap_or(Selection::None);
            match picked {
                Selection::Cabinet(id) => {
                    if !ctrl_down {
                        st.select_single_cabinet(id.clone());
                        st.push_undo_named(tr("3D Mobilya Taşıma", "3D Move Cabinet"));
                        if let Some(cab) = st.active_project().and_then(|p| p.design.cabinets.iter().find(|c| c.id == id)) {
                            let hit_pt = ray_plane_y(&ray, cab.y * 0.001).unwrap_or(Vec3::new(cab.x * 0.001, 0.0, cab.z * 0.001));
                            vp.drag = DragTarget::Cabinet {
                                id,
                                grab_offset_x: cab.x - hit_pt.x * 1000.0,
                                grab_offset_z: cab.z - hit_pt.z * 1000.0,
                                grab_offset_y: cab.y,
                                start_y_px: pp.y,
                            };
                        }
                    }
                }
                Selection::Fixture(id) => {
                    st.select_fixture(id.clone());
                    st.push_undo_named(tr("3D Tesisat Taşıma", "3D Move Fixture"));
                    let wall_id = st.active_project().and_then(|p| p.design.fixtures.iter().find(|f| f.id == id).map(|f| f.wall_id.clone())).unwrap_or_default();
                    vp.drag = DragTarget::Fixture { id, wall_id };
                }
                Selection::Structure(id) => {
                    st.select_structure(id.clone());
                    st.push_undo_named(tr("3D Kolon/Kiriş Taşıma", "3D Move Column/Beam"));
                    if let Some(cs) = st.active_project().and_then(|p| p.design.structures.iter().find(|s| s.id == id)) {
                        let hit_pt = ray_plane_y(&ray, (cs.y + cs.height * 0.5) * 0.001)
                            .or_else(|| ray_plane_y(&ray, cs.y * 0.001))
                            .unwrap_or(Vec3::new(cs.x * 0.001, cs.y * 0.001, cs.z * 0.001));
                        vp.drag = DragTarget::Structure {
                            id,
                            grab_offset_x: cs.x - hit_pt.x * 1000.0,
                            grab_offset_z: cs.z - hit_pt.z * 1000.0,
                            grab_offset_y: cs.y,
                            start_y_px: pp.y,
                        };
                    }
                }
                Selection::None => {
                    vp.drag = DragTarget::Orbit;
                }
            }
            }
        }
    }

    // Middle mouse button: CAD Standard (Middle=Pan, Shift+Middle=Orbit) or Blender (Middle=Orbit, Shift+Middle=Pan)
    if !over_gizmo && resp.drag_started_by(egui::PointerButton::Middle) {
        vp.drag = match (vp.cam.preset, shift_down) {
            (CadNavPreset::CadStandard, false) | (CadNavPreset::BlenderSolidWorks, true) => DragTarget::Pan,
            (CadNavPreset::CadStandard, true) | (CadNavPreset::BlenderSolidWorks, false) => DragTarget::Orbit,
        };
    }
    if !over_gizmo && resp.double_clicked_by(egui::PointerButton::Middle) {
        fit_camera_to_scene(vp, st, aspect);
    }
    if !over_gizmo && resp.drag_started_by(egui::PointerButton::Secondary) {
        vp.drag = DragTarget::Orbit;
    }

    // Track short right-click for Sub-Part Context Menu
    if !over_gizmo && resp.hovered() && ui.input(|i| i.pointer.secondary_pressed()) {
        vp.right_down_pos = pointer_pos;
    }
    if ui.input(|i| i.pointer.secondary_released()) {
        if let (Some(down), Some(up)) = (vp.right_down_pos.take(), pointer_pos) {
            if down.distance(up) < 6.0 && rect.contains(up) && !over_gizmo {
                let ray = screen_to_ray(up, rect, inv_vp);
                let picked = st.active_project().map(|p| pick_3d(&ray, &p.design)).unwrap_or(Selection::None);
                match picked {
                    Selection::Cabinet(id) => {
                        let subpart_hit = st.active_project().and_then(|p| {
                            p.design.cabinets.iter().find(|c| c.id == id).and_then(|cab| {
                                pick_3d_subpart(
                                    &ray,
                                    cab,
                                    &st.db.materials,
                                    &st.db.hardware,
                                    &p.design,
                                    st.door_open_pct,
                                    st.xray_doors,
                                )
                            })
                        });
                        st.select_single_cabinet(id.clone());
                        vp.context_target = Selection::Cabinet(id);
                        vp.context_subpart = subpart_hit.map(|(r, _)| r);
                        vp.context_subpart_is_left = subpart_hit.and_then(|(_, l)| l);
                        vp.context_menu_pos = up;
                        vp.context_menu_open = true;
                    }
                    Selection::Fixture(id) => {
                        st.select_fixture(id.clone());
                        vp.context_target = Selection::Fixture(id);
                        vp.context_subpart = None;
                        vp.context_subpart_is_left = None;
                        vp.context_menu_pos = up;
                        vp.context_menu_open = true;
                    }
                    Selection::Structure(id) => {
                        st.select_structure(id.clone());
                        vp.context_target = Selection::Structure(id);
                        vp.context_subpart = None;
                        vp.context_subpart_is_left = None;
                        vp.context_menu_pos = up;
                        vp.context_menu_open = true;
                    }
                    Selection::None => {
                        vp.context_menu_open = false;
                    }
                }
            }
        }
    }

    let delta = resp.drag_delta();
    match vp.drag.clone() {
        DragTarget::Orbit => {
            vp.cam.orbit_px(delta);
        }
        DragTarget::Pan => {
            vp.cam.pan_px(delta, rect.height());
        }
        DragTarget::GizmoAxis { id, axis, start_cab_pos, start_pointer, screen_dir, mm_per_px } => {
            if let Some(pp) = pointer_pos {
                let d_px = (pp - start_pointer).dot(screen_dir);
                let step = if st.grid_snap_mm > 0.0 && !ui.input(|i| i.modifiers.alt) { st.grid_snap_mm } else { 10.0 };
                let d_mm = ((d_px * mm_per_px) / step).round() * step;
                let ax = match axis { 0 => "X", 1 => "Y", _ => "Z" };
                let mut warn_text = if is_en() {
                    format!("3D Axis Lock Δ{}: {:+.0} mm", ax, d_mm)
                } else {
                    format!("3D Eksen Kilidi Δ{}: {:+.0} mm", ax, d_mm)
                };
                let gizmo_snap_th = if st.snap_enabled { 90.0 } else { 0.0 };
                if let Some(prj) = st.active_project_mut() {
                    if let Some(idx) = prj.design.cabinets.iter().position(|c| c.id == id) {
                        let mut cand = prj.design.cabinets[idx].clone();
                        match axis {
                            0 => cand.x = (start_cab_pos.x + d_mm).clamp(0.0, prj.design.width),
                            1 => cand.y = (start_cab_pos.y + d_mm).clamp(0.0, (prj.design.height - cand.height).max(0.0)),
                            _ => cand.z = (start_cab_pos.z + d_mm).clamp(0.0, prj.design.depth),
                        }
                        if axis == 1 {
                            prj.design.cabinets[idx].y = cand.y;
                        } else {
                            let res = resolve_cabinet_placement(&cand, &prj.design, gizmo_snap_th);
                            let c = &mut prj.design.cabinets[idx];
                            c.x = res.x;
                            c.z = res.z;
                            if let Some(ang) = res.snapped_corner_angle_deg {
                                c.rotation_y = res.rotation_y;
                                c.corner_angle_deg = ang;
                            }
                            if !res.collided_with.is_empty() {
                                warn_text = if is_en() {
                                    format!("Collision Blocked: {}", res.collided_with.join(", "))
                                } else {
                                    format!("Çarpışma Engellendi: {}", res.collided_with.join(", "))
                                };
                            }
                        }
                    }
                }
                st.status_warning = warn_text;
                st.mark_dirty();
            }
        }
        DragTarget::GizmoRotate { id, start_rot, center_scr, start_angle } => {
            if let Some(pp) = pointer_pos {
                let cur_angle = (pp.y - center_scr.y).atan2(pp.x - center_scr.x);
                let delta_deg = -(cur_angle - start_angle).to_degrees();
                let step = if shift_down { 90.0_f32 } else { 15.0_f32 };
                let new_rot = (((start_rot + delta_deg) / step).round() * step).rem_euclid(360.0);
                if let Some(prj) = st.active_project_mut() {
                    if let Some(c) = prj.design.cabinets.iter_mut().find(|c| c.id == id) {
                        c.rotation_y = new_rot;
                    }
                }
                st.status_warning = if is_en() {
                    format!("Angle: {:.0}° (Shift: 90° snap)", new_rot)
                } else {
                    format!("Açı: {:.0}° (Shift: 90° kilidi)", new_rot)
                };
                st.mark_dirty();
            }
        }
        DragTarget::HoodFasciaHandle { id, handle_kind, start_val, start_pointer, screen_dir, mm_per_px } => {
            if let Some(pp) = pointer_pos {
                let d_px = (pp - start_pointer).dot(screen_dir);
                let step = if shift_down { 1.0_f32 } else { 5.0_f32 };
                let snapped = ((start_val + d_px * mm_per_px) / step).round() * step;
                st.push_undo_coalesced(
                    "hood_fascia_3d",
                    tr("Davlumbaz Ön Ahşap 3D Düzenlendi", "Hood Front Wood 3D Edited"),
                    now,
                );
                let mut badge_msg = String::new();
                if let Some(prj) = st.active_project_mut() {
                    if let Some(c) = prj.design.cabinets.iter_mut().find(|c| c.id == id) {
                        match handle_kind {
                            0 => {
                                c.hood_config.fascia_height_mm = snapped.clamp(60.0, 650.0);
                                badge_msg = if is_en() {
                                    format!("Front Wood Height: {:.0} mm", c.hood_config.fascia_height_mm)
                                } else {
                                    format!("Ön Ahşap Yükseklik: {:.0} mm", c.hood_config.fascia_height_mm)
                                };
                            }
                            1 => {
                                c.hood_config.fascia_bottom_offset_mm = snapped.clamp(-80.0, 300.0);
                                badge_msg = if is_en() {
                                    format!("Bottom Offset: {:+.0} mm", c.hood_config.fascia_bottom_offset_mm)
                                } else {
                                    format!("Ön Ahşap Alt Kot: {:+.0} mm", c.hood_config.fascia_bottom_offset_mm)
                                };
                            }
                            _ => {
                                c.hood_config.fascia_front_offset_mm = snapped.clamp(-120.0, 80.0);
                                badge_msg = if is_en() {
                                    format!("Front Offset: {:+.0} mm", c.hood_config.fascia_front_offset_mm)
                                } else {
                                    format!("Ön Mesafe: {:+.0} mm", c.hood_config.fascia_front_offset_mm)
                                };
                            }
                        }
                    }
                }
                st.status_warning = badge_msg;
                st.mark_dirty();
            }
        }
        DragTarget::Cabinet { id, grab_offset_x, grab_offset_z, grab_offset_y, start_y_px } => {
            if let Some(pp) = pointer_pos {
                let ray = screen_to_ray(pp, rect, inv_vp);
                let mut warn_text = String::new();
                let snap_th = if st.snap_enabled { 150.0 } else { 0.0 };
                if let Some(prj) = st.active_project_mut() {
                    if let Some(idx) = prj.design.cabinets.iter().position(|c| c.id == id) {
                        let mut cand = prj.design.cabinets[idx].clone();
                        if shift_down {
                            cand.y = (grab_offset_y + (start_y_px - pp.y) * 5.0).max(0.0).min((prj.design.height - cand.height).max(0.0));
                        } else if let Some(hit) = ray_plane_y(&ray, cand.y * 0.001) {
                            cand.x = hit.x * 1000.0 + grab_offset_x;
                            cand.z = hit.z * 1000.0 + grab_offset_z;
                        }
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
                            warn_text = ch;
                        } else if res.snapped_corner_id.is_some() {
                            if let Some(ang) = res.snapped_corner_angle_deg {
                                warn_text = if is_en() {
                                    format!("Snapped to wall corner ({:.1}° corner lock).", ang)
                                } else {
                                    format!("Duvar köşesine tam oturdu ({:.1}° köşe kilidi).", ang)
                                };
                            } else {
                                warn_text = tr(
                                    "Duvar köşesine tam oturdu (L-Köşe kilidi).",
                                    "Snapped to wall corner (L-Corner lock).",
                                )
                                .into();
                            }
                        } else if !res.collided_with.is_empty() {
                            warn_text = if is_en() {
                                format!("Collision Blocked: {}", res.collided_with.join(", "))
                            } else {
                                format!("Çarpışma Engellendi: {}", res.collided_with.join(", "))
                            };
                        } else if !res.utility_warnings.is_empty() {
                            warn_text = if is_en() {
                                format!("Utility Warning: {}", res.utility_warnings.join(" | "))
                            } else {
                                format!("Tesisat Uyarısı: {}", res.utility_warnings.join(" | "))
                            };
                        }
                    }
                }
                st.status_warning = warn_text;
                st.mark_dirty();
            }
        }
        DragTarget::Fixture { id, wall_id } => {
            if let Some(pp) = pointer_pos {
                let ray = screen_to_ray(pp, rect, inv_vp);
                if let Some(prj) = st.active_project_mut() {
                    let (rcx, rcz) = (prj.design.width * 0.5, prj.design.depth * 0.5);
                    if let Some(wall) = prj.design.walls.iter().find(|w| w.id == wall_id).cloned() {
                        let info = wall_geom_info(&wall, rcx, rcz);
                        if let Some(fx) = prj.design.fixtures.iter_mut().find(|f| f.id == id) {
                            if shift_down {
                                fx.elevation_mm = (fx.elevation_mm - delta.y * 4.0).clamp(0.0, (wall.height - fx.height_mm).max(0.0));
                            } else if let Some(hit) = ray_plane_y(&ray, (fx.elevation_mm + fx.height_mm * 0.5) * 0.001) {
                                let wx = hit.x * 1000.0;
                                let wz = hit.z * 1000.0;
                                let proj_mm = (wx - wall.x1) * info.tx + (wz - wall.y1) * info.ty;
                                fx.offset_mm = (proj_mm - fx.width_mm * 0.5).clamp(20.0, (info.length - fx.width_mm - 20.0).max(20.0));
                            }
                        }
                    }
                }
            }
        }
        DragTarget::Structure { id, grab_offset_x, grab_offset_z, grab_offset_y, start_y_px } => {
            if let Some(pp) = pointer_pos {
                let ray = screen_to_ray(pp, rect, inv_vp);
                let snap_on = st.snap_enabled;
                let mut status = String::new();
                if let Some(prj) = st.active_project_mut() {
                    if let Some(idx) = prj.design.structures.iter().position(|s| s.id == id) {
                        let s_w = prj.design.structures[idx].width;
                        let s_h = prj.design.structures[idx].height;
                        let s_d = prj.design.structures[idx].depth;
                        let s_y = prj.design.structures[idx].y;
                        let s_name = prj.design.structures[idx].name.clone();
                        let room_h = prj.design.height;
                        if shift_down {
                            let max_y = (room_h - s_h).max(0.0);
                            let mut ny = (grab_offset_y + (start_y_px - pp.y) * 5.0).clamp(0.0, max_y);
                            if snap_on {
                                ny = (ny / 50.0).round() * 50.0;
                                if ny <= 60.0 {
                                    ny = 0.0;
                                } else if (max_y - ny).abs() <= 60.0 {
                                    ny = max_y;
                                }
                            }
                            prj.design.structures[idx].y = ny.clamp(0.0, max_y).round();
                        } else if let Some(hit) = ray_plane_y(&ray, (s_y + s_h * 0.5) * 0.001)
                            .or_else(|| ray_plane_y(&ray, s_y * 0.001))
                        {
                            let raw_x = hit.x * 1000.0 + grab_offset_x;
                            let raw_z = hit.z * 1000.0 + grab_offset_z;
                            let (nx, nz) = snap_structure_xz(
                                raw_x,
                                raw_z,
                                s_w,
                                s_d,
                                &prj.design,
                                snap_on,
                                50.0,
                                80.0,
                            );
                            prj.design.structures[idx].x = nx;
                            prj.design.structures[idx].z = nz;
                        }
                        let cs = &prj.design.structures[idx];
                        status = if is_en() {
                            format!(
                                "{} — X: {:.0} mm, Y: {:.0} mm, Z: {:.0} mm (Shift: Elevation)",
                                s_name, cs.x, cs.y, cs.z
                            )
                        } else {
                            format!(
                                "{} — X: {:.0} mm, Y: {:.0} mm, Z: {:.0} mm (Shift: Yükseklik)",
                                s_name, cs.x, cs.y, cs.z
                            )
                        };
                    }
                }
                st.status_warning = status;
                st.mark_dirty();
            }
        }
        DragTarget::None => {}
    }

    if resp.drag_stopped() {
        let finished_drag = std::mem::replace(&mut vp.drag, DragTarget::None);
        match finished_drag {
            DragTarget::GizmoRotate { id, .. } => {
                if let Some(prj) = st.active_project_mut() {
                    reconcile_cabinet_after_edit(&mut prj.design, &id);
                }
                st.status_warning.clear();
                st.save_active_project();
            }
            DragTarget::Cabinet { .. }
            | DragTarget::GizmoAxis { .. }
            | DragTarget::HoodFasciaHandle { .. }
            | DragTarget::Fixture { .. }
            | DragTarget::Structure { .. } => {
                st.status_warning.clear();
                st.save_active_project();
            }
            DragTarget::Orbit | DragTarget::Pan | DragTarget::None => {}
        }
    }

    // Real CAD Cursor-Centered Exponential Scroll Zoom
    if resp.hovered() && !over_gizmo {
        let raw_scroll = ui.input(|i| i.raw_scroll_delta.y);
        let smooth_scroll = ui.input(|i| i.smooth_scroll_delta.y);
        let scroll = if raw_scroll.abs() > 0.01 { raw_scroll } else { smooth_scroll };
        if scroll.abs() > 0.1 {
            let ticks = scroll / 48.0;
            let cursor_hit = pointer_pos.and_then(|pp| {
                let ray = screen_to_ray(pp, rect, inv_vp);
                if let Some(p) = st.active_project() {
                    if let (_, Some(t)) = pick_3d_with_t(&ray, &p.design) {
                        return Some(ray.origin + ray.dir * t);
                    }
                }
                ray_plane_y(&ray, vp.cam.target.y).or_else(|| ray_plane_y(&ray, 0.0))
            });
            vp.cam.zoom_toward_point(ticks, cursor_hit);
        }
    }

    // Refresh camera matrices after interactive input so this frame renders with zero lag
    let eye = vp.cam.eye();
    let vp_mat = vp.cam.vp_matrix(aspect);

    let pending_shot = vp.pending_screenshot.take();
    let hide_sel = pending_shot.is_some();

    let unmapped_ids: Vec<String> = st
        .material_diagnostics
        .iter()
        .flat_map(|d| d.affected_cabinet_ids.iter().cloned())
        .collect();

    let scene = if let Some(prj) = st.active_project() {
        build_gl_scene_ex(
            &prj.design,
            &st.db.materials,
            &st.db.hardware,
            vp_mat,
            eye,
            st.render_mode,
            st.studio_light_deg,
            st.door_open_pct,
            st.xray_doors,
            st.show_walls,
            st.show_fixtures,
            &st.selection,
            &st.selected_cabinets,
            &unmapped_ids,
            st.gen_preview.as_deref(),
            &st.hovered,
            hide_sel,
            st.explode_pct,
            st.highlight_part_module_id.as_deref(),
            st.show_countertop,
        )
    } else {
        GlSceneData::new(vp_mat, eye, Vec3::new(0.45, 0.8, 0.55), 1, 2.7)
    };

    let renderer_opt = vp.renderer.clone();
    let scene_arc = Arc::new(scene);
    let shot_out = vp.screenshot_result.clone();
    let saved_prefix = tr("3D Render PNG kaydedildi", "3D Render PNG saved");
    let cb = egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        if let Some(r) = &renderer_opt {
            r.lock().unwrap().paint(gl, &scene_arc);
        } else {
            let r = GlRenderer::new(gl);
            r.paint(gl, &scene_arc);
        }
        if let Some(path) = &pending_shot {
            let vp_px = info.viewport_in_pixels();
            let res = capture_viewport_png(gl, vp_px.left_px, vp_px.from_bottom_px, vp_px.width_px, vp_px.height_px, path)
                .map(|_| format!("{}: {}", saved_prefix, path.file_name().and_then(|n| n.to_str()).unwrap_or("render.png")));
            *shot_out.lock().unwrap() = Some(res);
        }
    });

    let bg_col = if st.render_mode == RenderMode3D::StudioRender {
        Color32::from_rgb(225, 229, 235)
    } else {
        pal.canvas_cad_bg
    };
    ui.painter().rect_filled(rect, 3.0, bg_col);
    ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(cb) });

    // Paint Interactive 3D Transform Gizmo Overlay (X/Y/Z Axis Arrows + XZ Y-Rotation Ring)
    if let Some(ref g) = gizmo_3d {
        let gp = ui.painter_at(rect);
        if g.ring_pts.len() >= 2 {
            let rot_active = matches!(vp.drag, DragTarget::GizmoRotate { .. });
            let rot_hovered = pointer_pos.map(|p| min_dist_to_ring(p, &g.ring_pts) <= 9.0).unwrap_or(false);
            let ring_col = if rot_active {
                Color32::from_rgb(251, 191, 36)
            } else if rot_hovered {
                Color32::from_rgb(56, 189, 248)
            } else if pal.dark {
                Color32::from_rgba_unmultiplied(245, 158, 11, 215)
            } else {
                Color32::from_rgba_unmultiplied(0, 103, 192, 215)
            };
            let ring_w = if rot_active || rot_hovered { 3.0_f32 } else { 2.0_f32 };
            for seg in g.ring_pts.windows(2) {
                gp.line_segment([seg[0], seg[1]], egui::Stroke::new(ring_w, ring_col));
            }
            if rot_active {
                let cur_rot = st
                    .active_project()
                    .and_then(|p| p.design.cabinets.iter().find(|c| c.id == g.cab_id))
                    .map(|c| c.rotation_y)
                    .unwrap_or(g.cab_rot_y);
                let callout = format!("{:.0}°", cur_rot);
                let pill_pos = g.origin_scr + Vec2::new(0.0, -28.0);
                let pill = Rect::from_center_size(pill_pos, Vec2::new(56.0, 20.0));
                gp.rect(
                    pill,
                    4.0,
                    Color32::from_rgba_unmultiplied(15, 23, 42, 228),
                    egui::Stroke::new(1.2_f32, Color32::from_rgb(251, 191, 36)),
                    egui::StrokeKind::Inside,
                );
                gp.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    callout,
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(251, 191, 36),
                );
            }
        }
        for &(axis, end, sdir, _mm_per_px, col, lbl) in &g.axes {
            let active = matches!(vp.drag, DragTarget::GizmoAxis { axis: a, .. } if a == axis);
            let hovered = pointer_pos.map(|p| dist_point_to_seg(p, g.origin_scr, end) <= 10.0).unwrap_or(false);
            let w = if active || hovered { 3.5_f32 } else { 2.4_f32 };
            let draw_col = if active { Color32::WHITE } else { col };
            gp.line_segment([g.origin_scr, end], egui::Stroke::new(w, draw_col));
            // Arrowhead triangle
            let perp = Vec2::new(-sdir.y, sdir.x);
            let tip = end + sdir * 6.0;
            let b1 = end - sdir * 6.0 + perp * 4.5;
            let b2 = end - sdir * 6.0 - perp * 4.5;
            gp.add(egui::Shape::convex_polygon(vec![tip, b1, b2], draw_col, egui::Stroke::NONE));
            gp.text(
                tip + sdir * 9.0,
                egui::Align2::CENTER_CENTER,
                lbl,
                egui::FontId::proportional(10.5),
                draw_col,
            );
        }
        gp.circle_filled(g.origin_scr, 4.5, Color32::from_rgb(251, 191, 36));
    }

    // Paint Interactive 3D Direct-Manipulation Handles on Selected Hood FrontWoodFascia
    if let Some(ref hh) = hood_handles {
        let hp = ui.painter_at(rect);
        let mut any_hov = false;
        for h in &hh.handles {
            let active = matches!(vp.drag, DragTarget::HoodFasciaHandle { handle_kind, .. } if handle_kind == h.kind);
            let hovered = !over_hood_bar
                && pointer_pos.map(|p| p.distance(h.pos_scr) <= 13.0).unwrap_or(false);
            if hovered || active {
                any_hov = true;
            }
            let r = if active { 8.5_f32 } else if hovered { 7.5_f32 } else { 6.2_f32 };
            let diamond = vec![
                h.pos_scr + Vec2::new(0.0, -r),
                h.pos_scr + Vec2::new(r, 0.0),
                h.pos_scr + Vec2::new(0.0, r),
                h.pos_scr + Vec2::new(-r, 0.0),
            ];
            let fill = if active { Color32::WHITE } else { h.col };
            let stroke_col = if active { h.col } else { Color32::from_rgb(15, 23, 42) };
            hp.add(egui::Shape::convex_polygon(
                diamond,
                fill,
                egui::Stroke::new(1.6_f32, stroke_col),
            ));

            if active || hovered {
                let live_val = st
                    .active_project()
                    .and_then(|p| p.design.cabinets.iter().find(|c| c.id == hh.cab_id))
                    .map(|c| match h.kind {
                        0 => if is_en() {
                            format!("Front Wood Height: {:.0} mm", c.hood_config.fascia_height_mm)
                        } else {
                            format!("Ön Ahşap Yükseklik: {:.0} mm", c.hood_config.fascia_height_mm)
                        },
                        1 => if is_en() {
                            format!("Bottom Offset: {:+.0} mm", c.hood_config.fascia_bottom_offset_mm)
                        } else {
                            format!("Ön Ahşap Alt Kot: {:+.0} mm", c.hood_config.fascia_bottom_offset_mm)
                        },
                        _ => if is_en() {
                            format!("Front Offset: {:+.0} mm", c.hood_config.fascia_front_offset_mm)
                        } else {
                            format!("Ön Mesafe: {:+.0} mm", c.hood_config.fascia_front_offset_mm)
                        },
                    })
                    .unwrap_or_else(|| h.tag.to_string());
                let lbl = if active { live_val } else { format!("{} · {}", h.tag, live_val) };
                let pill_w = (lbl.len() as f32 * 5.8 + 16.0).max(96.0);
                let pill_offset = match h.kind {
                    0 => Vec2::new(0.0, -22.0),
                    1 => Vec2::new(0.0, 22.0),
                    _ => Vec2::new(pill_w * 0.5 + 14.0, 0.0),
                };
                let pill = Rect::from_center_size(h.pos_scr + pill_offset, Vec2::new(pill_w, 20.0));
                hp.rect(
                    pill,
                    4.0,
                    Color32::from_rgba_unmultiplied(15, 23, 42, 235),
                    egui::Stroke::new(1.2_f32, h.col),
                    egui::StrokeKind::Inside,
                );
                hp.text(
                    pill.center(),
                    egui::Align2::CENTER_CENTER,
                    lbl,
                    egui::FontId::proportional(11.0),
                    Color32::WHITE,
                );
            }
        }
        if any_hov {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }

    // Compact Floating 3D Hood Quick-Bar (whenever ANY single Hood cabinet is selected)
    let selected_hood_snap: Option<(String, HoodConfig)> = if st.selected_cabinet_count() == 1 {
        st.selected_cabinet_id().and_then(|sid| {
            st.active_project().and_then(|p| {
                p.design.cabinets.iter().find(|c| c.id == sid).and_then(|c| {
                    if c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood {
                        Some((c.id.clone(), c.hood_config.clone()))
                    } else {
                        None
                    }
                })
            })
        })
    } else {
        None
    };

    if let Some((hood_id, hc)) = selected_hood_snap {
        let bar_anchor = Pos2::new(rect.left() + 8.0, rect.bottom() - 8.0);
        let area_resp = egui::Area::new(egui::Id::new("hood_quick_bar_3d"))
            .fixed_pos(bar_anchor)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .constrain_to(rect.shrink(4.0))
            .order(egui::Order::Middle)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(pal.popup_bg)
                    .stroke(egui::Stroke::new(1.1_f32, pal.popup_border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 2],
                        blur: 8,
                        spread: 0,
                        color: Color32::from_black_alpha(if pal.dark { 96 } else { 32 }),
                    })
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        let mut changed = false;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            ui.label(
                                egui::RichText::new(tr("Davlumbaz:", "Hood:"))
                                    .strong()
                                    .size(11.0)
                                    .color(pal.text_primary),
                            );
                            for (style, lbl) in [
                                (HoodStyle::BuiltInCabinet, tr("Gömme", "Built-In")),
                                (HoodStyle::FrontWoodFascia, tr("Ön Ahşap (2 Kayıt)", "Front Wood (2 Rails)")),
                                (HoodStyle::ChimneyExposed, tr("Açık Baca", "Chimney")),
                                (HoodStyle::SlopedGlass, tr("Eğik Cam", "Sloped Glass")),
                            ] {
                                if ctx_chip_btn(ui, pal, lbl, hc.style == style, pal.accent).clicked() {
                                    st.push_undo_named(if is_en() {
                                        format!("Hood Style: {}", lbl)
                                    } else {
                                        format!("Davlumbaz Tipi: {}", lbl)
                                    });
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == hood_id) {
                                            c.hood_config.style = style;
                                        }
                                    }
                                    changed = true;
                                }
                            }
                            if hc.style == HoodStyle::FrontWoodFascia {
                                ui.separator();
                                if ctx_chip_btn(ui, pal, tr("Yan Gövde", "Side Panels"), hc.include_side_panels, pal.emerald).clicked() {
                                    st.push_undo_named(tr("Davlumbaz Yan Gövde", "Hood Side Panels"));
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == hood_id) {
                                            c.hood_config.include_side_panels = !c.hood_config.include_side_panels;
                                        }
                                    }
                                    changed = true;
                                }
                                if ctx_chip_btn(ui, pal, tr("Baca Kutusu", "Chimney Box"), hc.show_chimney_box, pal.cyan).clicked() {
                                    st.push_undo_named(tr("Davlumbaz Baca Kutusu", "Hood Chimney Box"));
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == hood_id) {
                                            c.hood_config.show_chimney_box = !c.hood_config.show_chimney_box;
                                        }
                                    }
                                    changed = true;
                                }
                                ui.label(egui::RichText::new(tr("Kayıt:", "Rail:")).size(10.5).color(pal.text_muted));
                                for rw in [80.0_f32, 100.0, 120.0] {
                                    let active = (hc.rail_width_mm - rw).abs() < 1.0;
                                    if ctx_chip_btn(ui, pal, &format!("{:.0} mm", rw), active, pal.indigo).clicked() {
                                        st.push_undo_named(if is_en() {
                                            format!("Hood Rail: {:.0} mm", rw)
                                        } else {
                                            format!("Davlumbaz Kayıt: {:.0} mm", rw)
                                        });
                                        if let Some(p) = st.active_project_mut() {
                                            if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == hood_id) {
                                                c.hood_config.rail_width_mm = rw;
                                            }
                                        }
                                        changed = true;
                                    }
                                }
                            }
                        });
                        if changed {
                            st.mark_dirty();
                            st.save_active_project();
                        }
                    });
            });
        vp.hood_bar_rect = Some(area_resp.response.rect);
    } else {
        vp.hood_bar_rect = None;
    }

    // Interactive CAD 3D ViewCube / Orientation Axis Triad
    let _ = render_viewcube_gizmo(ui, &mut vp.cam, rect);

    // Dedicated bottom status hint strip below the 3D GL canvas (never clipped by split pane!)
    ui.add_space(2.0);
    let (hint_rect, _) = ui.allocate_exact_size(Vec2::new(canvas_size.x, hint_h), Sense::hover());
    let default_hint = match vp.cam.preset {
        CadNavPreset::CadStandard => tr(
            "Orta Sürükle: Pan | Shift+Orta / Sağ Sürükle: Orbit | Tekerlek: İmleç Zoom | Çift Orta/F: Sığdır | Sol Sürükle: Taşı",
            "Middle Drag: Pan | Shift+Mid / Right Drag: Orbit | Wheel: Cursor Zoom | Dbl-Mid/F: Fit | Left Drag: Move",
        ),
        CadNavPreset::BlenderSolidWorks => tr(
            "Orta / Sağ Sürükle: Orbit | Shift+Orta: Pan | Tekerlek: İmleç Zoom | Çift Orta/F: Sığdır | Sol Sürükle: Taşı",
            "Mid / Right Drag: Orbit | Shift+Mid: Pan | Wheel: Cursor Zoom | Dbl-Mid/F: Fit | Left Drag: Move",
        ),
    };
    let hint = if !st.status_warning.is_empty() {
        st.status_warning.as_str()
    } else {
        default_hint
    };
    let hint_col = if !st.status_warning.is_empty() { pal.warn_text } else { pal.status_text };
    let hint_painter = ui.painter_at(hint_rect);
    hint_painter.rect(
        hint_rect,
        3.0,
        pal.status_bg,
        egui::Stroke::new(1.0_f32, pal.status_border),
        egui::StrokeKind::Inside,
    );
    hint_painter.text(
        hint_rect.left_center() + Vec2::new(8.0, 0.0),
        egui::Align2::LEFT_CENTER,
        hint,
        egui::FontId::proportional(10.5),
        hint_col,
    );

    // RIGHT-CLICK SUB-PART CONTEXT MENU (smart screen-constrained Windows popup)
    if vp.context_menu_open {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            vp.context_menu_open = false;
        }
    }
    if vp.context_menu_open {
        let area_id = egui::Id::new("ctx_interchange_3d");
        let full_screen = ui.ctx().screen_rect();
        let safe_screen = full_screen.shrink(8.0);
        let menu_w = if matches!(vp.context_target, Selection::Cabinet(_)) {
            344.0_f32.min(safe_screen.width().max(240.0))
        } else {
            240.0_f32.min(safe_screen.width().max(200.0))
        };
        let max_scroll_h = (full_screen.height() - 48.0).clamp(240.0, 560.0);
        let est_h = if matches!(vp.context_target, Selection::Cabinet(_)) {
            (max_scroll_h + 68.0).min(safe_screen.height())
        } else {
            190.0_f32.min(safe_screen.height())
        };
        let anchor_x = if vp.context_menu_pos.x + menu_w > safe_screen.right() {
            (vp.context_menu_pos.x - menu_w).max(safe_screen.left())
        } else {
            vp.context_menu_pos.x.max(safe_screen.left())
        };
        let anchor_y = if vp.context_menu_pos.y + est_h > safe_screen.bottom() {
            (safe_screen.bottom() - est_h).max(safe_screen.top())
        } else {
            vp.context_menu_pos.y.max(safe_screen.top())
        };
        let anchor_pos = Pos2::new(anchor_x, anchor_y);

        let area_resp = egui::Area::new(area_id)
            .fixed_pos(anchor_pos)
            .constrain(true)
            .constrain_to(safe_screen)
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(pal.popup_bg)
                    .stroke(egui::Stroke::new(1.0_f32, pal.popup_border))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 14,
                        spread: 1,
                        color: Color32::from_black_alpha(if pal.dark { 110 } else { 42 }),
                    })
                    .corner_radius(5.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        match vp.context_target.clone() {
                            Selection::Cabinet(id) => {
                                if render_cabinet_subpart_context_menu(
                                    ui,
                                    st,
                                    &id,
                                    vp.context_subpart,
                                    vp.context_subpart_is_left,
                                    now,
                                ) {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::Fixture(id) => {
                                ui.set_min_width(220.0);
                                ui.label(
                                    egui::RichText::new(tr("Tesisat / Pencere İşlemleri", "Fixture / Window Actions"))
                                        .strong()
                                        .color(pal.text_primary),
                                );
                                ui.separator();
                                if ui.button(tr("Bu Elemanı Sil", "Delete This Fixture")).clicked() {
                                    st.push_undo_named(tr("Tesisat Silindi", "Fixture Deleted"));
                                    if let Some(p) = st.active_project_mut() {
                                        p.design.fixtures.retain(|x| x.id != id);
                                    }
                                    st.clear_selection();
                                    st.save_active_project();
                                    vp.context_menu_open = false;
                                }
                                if ui.small_button(tr("Kapat", "Close")).clicked() {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::Structure(id) => {
                                ui.set_min_width(220.0);
                                let info = st.active_project().and_then(|p| {
                                    p.design.structures.iter().find(|s| s.id == id).map(|s| {
                                        (s.name.clone(), s.struct_type, s.width, s.height, s.depth, p.design.height)
                                    })
                                });
                                if let Some((sname, stype, sw, sh, sd, room_h)) = info {
                                    let tlbl = if stype == StructureType::Column {
                                        tr("Kolon", "Column")
                                    } else {
                                        tr("Kiriş", "Beam")
                                    };
                                    ui.label(
                                        egui::RichText::new(format!("{} ({})", sname, tlbl))
                                            .strong()
                                            .color(pal.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{:.0}×{:.0}×{:.0} mm", sw, sh, sd))
                                            .size(10.5)
                                            .color(pal.text_muted),
                                    );
                                    ui.separator();
                                    if ui.button(tr("Kolon ↔ Kiriş Değiştir", "Toggle Column ↔ Beam")).clicked() {
                                        st.push_undo_named(tr("Kolon/Kiriş Tipi Değiştirildi", "Column/Beam Type Changed"));
                                        if let Some(p) = st.active_project_mut() {
                                            if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                if cs.struct_type == StructureType::Column {
                                                    cs.struct_type = StructureType::Beam;
                                                    cs.height = 350.0_f32.min(room_h);
                                                    cs.y = (room_h - cs.height).max(0.0).round();
                                                    if cs.name.starts_with("Kolon") {
                                                        cs.name = cs.name.replacen("Kolon", "Kiriş", 1);
                                                    } else if cs.name.starts_with("Column") {
                                                        cs.name = cs.name.replacen("Column", "Beam", 1);
                                                    }
                                                } else {
                                                    cs.struct_type = StructureType::Column;
                                                    cs.y = 0.0;
                                                    cs.height = room_h;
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
                                        vp.context_menu_open = false;
                                    }
                                    if ui.button(tr("Tavana Yasla", "Snap to Ceiling")).clicked() {
                                        st.push_undo_named(tr("Tavana Yaslandı", "Snapped to Ceiling"));
                                        if let Some(p) = st.active_project_mut() {
                                            if let Some(cs) = p.design.structures.iter_mut().find(|x| x.id == id) {
                                                cs.y = (room_h - cs.height).max(0.0).round();
                                            }
                                        }
                                        st.mark_dirty();
                                        st.save_active_project();
                                        st.notify(tr("Yapı elemanı tavana yaslandı.", "Structural element snapped to ceiling."), now);
                                        vp.context_menu_open = false;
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
                                        vp.context_menu_open = false;
                                    }
                                    if ui.small_button(tr("Kapat", "Close")).clicked() {
                                        vp.context_menu_open = false;
                                    }
                                } else {
                                    vp.context_menu_open = false;
                                }
                            }
                            Selection::None => {
                                vp.context_menu_open = false;
                            }
                        }
                    });
            });

        // Click outside the popup closes it cleanly
        let popup_rect = area_resp.response.rect;
        let clicked_outside = ui.input(|i| {
            if i.pointer.primary_pressed() || i.pointer.button_pressed(egui::PointerButton::Middle) {
                i.pointer
                    .interact_pos()
                    .map(|p| !popup_rect.contains(p))
                    .unwrap_or(false)
            } else {
                false
            }
        });
        if clicked_outside {
            vp.context_menu_open = false;
        }
    }
}

fn ctx_card_frame(pal: VpChromePalette, highlighted: bool) -> egui::Frame {
    egui::Frame::new()
        .fill(pal.card_bg)
        .stroke(egui::Stroke::new(
            if highlighted { 1.4_f32 } else { 1.0_f32 },
            if highlighted { pal.accent } else { pal.card_border },
        ))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
}

fn ctx_chip_btn(ui: &mut egui::Ui, pal: VpChromePalette, label: &str, active: bool, accent: Color32) -> egui::Response {
    let (fill, stroke_col, text_col) = if active {
        if pal.dark {
            (
                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 48),
                accent,
                Color32::WHITE,
            )
        } else {
            // Soft Windows tinted highlight with crisp dark-accent label
            let r = ((accent.r() as u16 + 255 * 4) / 5) as u8;
            let g = ((accent.g() as u16 + 255 * 4) / 5) as u8;
            let b = ((accent.b() as u16 + 255 * 4) / 5) as u8;
            (Color32::from_rgb(r, g, b), accent, pal.text_primary)
        }
    } else {
        (pal.chip_bg, pal.chip_border, pal.chip_text)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(label).size(11.0).color(text_col))
            .fill(fill)
            .stroke(egui::Stroke::new(if active { 1.2_f32 } else { 1.0_f32 }, stroke_col))
            .corner_radius(3.0)
            .min_size(Vec2::new(0.0, 22.0)),
    )
}

pub(crate) fn render_cabinet_subpart_context_menu(
    ui: &mut egui::Ui,
    st: &mut AppState,
    cab_id: &str,
    subpart: Option<Part3DRole>,
    subpart_is_left: Option<bool>,
    now: f64,
) -> bool {
    let Some(cab_snap) = st
        .active_project()
        .and_then(|p| p.design.cabinets.iter().find(|c| c.id == cab_id).cloned())
    else {
        return true;
    };

    let pal = VpChromePalette::from_dark(ui.visuals().dark_mode);
    ui.set_min_width(320.0);
    ui.set_max_width(356.0);
    let mut should_close = false;
    let mut edited_cab = false;
    let old_pos = (cab_snap.x, cab_snap.y, cab_snap.z);

    let amber = pal.accent;
    let cyan = pal.cyan;
    let emerald = pal.emerald;
    let slate_blue = pal.indigo;

    // Header: Cabinet Name + Dimensions + Close button
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(&cab_snap.name)
                .strong()
                .size(13.0)
                .color(pal.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("×").size(12.5).color(pal.text_muted))
                        .frame(false),
                )
                .clicked()
            {
                should_close = true;
            }
            egui::Frame::new()
                .fill(pal.badge_bg)
                .stroke(egui::Stroke::new(1.0_f32, pal.card_border))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::symmetric(5, 2))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{:.0}×{:.0}×{:.0}",
                            cab_snap.width, cab_snap.height, cab_snap.depth
                        ))
                        .size(10.0)
                        .color(pal.text_muted),
                    );
                });
        });
    });

    // Highlighted Sub-Part Badge (when triggered from 3D raycast)
    if let Some(role) = subpart {
        let is_glass = matches!(role, Part3DRole::GlassShelf | Part3DRole::Glass);
        let badge_col = if is_glass { cyan } else { amber };
        let badge_fill = if pal.dark {
            Color32::from_rgba_unmultiplied(badge_col.r(), badge_col.g(), badge_col.b(), 36)
        } else {
            let r = ((badge_col.r() as u16 + 255 * 4) / 5) as u8;
            let g = ((badge_col.g() as u16 + 255 * 4) / 5) as u8;
            let b = ((badge_col.b() as u16 + 255 * 4) / 5) as u8;
            Color32::from_rgb(r, g, b)
        };
        let badge_text = if pal.dark {
            if is_glass { Color32::from_rgb(186, 230, 253) } else { Color32::from_rgb(253, 230, 138) }
        } else {
            pal.text_primary
        };
        ui.add_space(2.0);
        egui::Frame::new()
            .fill(badge_fill)
            .stroke(egui::Stroke::new(1.0_f32, badge_col))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(7, 3))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new(if is_en() {
                        format!("Sub-Part: {}", subpart_role_label(role, subpart_is_left))
                    } else {
                        format!("Alt Birim: {}", subpart_role_label(role, subpart_is_left))
                    })
                    .strong()
                    .size(11.0)
                    .color(badge_text),
                );
            });
    }

    ui.add_space(5.0);

    let max_scroll_h = (ui.ctx().screen_rect().height() - 48.0).clamp(240.0, 560.0);
    egui::ScrollArea::vertical()
        .max_height(max_scroll_h)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;

            // 0. KÖŞE GEOMETRİSİ Card (for arbitrary-angle L-corner cabinets)
            if cab_snap.category.is_l_corner() {
                ctx_card_frame(pal, true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr("Köşe Açısı & Ön Form", "Corner Angle & Front Style"))
                                .strong()
                                .size(11.5)
                                .color(pal.text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:.1}°", cab_snap.corner_angle_deg))
                                    .strong()
                                    .size(11.0)
                                    .color(amber),
                            );
                        });
                    });
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for ang in [60.0_f32, 90.0, 120.0, 135.0, 150.0] {
                            let active = (cab_snap.corner_angle_deg - ang).abs() < 0.6;
                            if ctx_chip_btn(ui, pal, &format!("{:.0}°", ang), active, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Corner Angle: {:.0}°", ang)
                                } else {
                                    format!("Köşe Açısı: {:.0}°", ang)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.corner_angle_deg = ang;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    ui.add_space(3.0);
                    if ctx_chip_btn(
                        ui,
                        pal,
                        tr("Çapraz Ön Kapak", "Diagonal Front Door"),
                        cab_snap.corner_diagonal_front,
                        cyan,
                    )
                    .clicked()
                    {
                        st.push_undo_named(tr("Çapraz Ön Kapak Değiştirildi", "Diagonal Front Door Toggled"));
                        if let Some(p) = st.active_project_mut() {
                            if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                c.corner_diagonal_front = !c.corner_diagonal_front;
                            }
                        }
                        edited_cab = true;
                    }
                });
            }

            // 1. RAFLAR (Shelves) Card
            let hl_shelf = matches!(subpart, Some(Part3DRole::Shelf | Part3DRole::GlassShelf));
            ctx_card_frame(pal, hl_shelf).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Raflar", "Shelves"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ctx_chip_btn(ui, pal, "+", false, amber).clicked() {
                            st.push_undo_named(tr("Raf Eklendi", "Shelf Added"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count + 1).clamp(0, 12);
                                }
                            }
                            edited_cab = true;
                        }
                        ui.label(
                            egui::RichText::new(format!(" {} ", cab_snap.shelf_count))
                                .strong()
                                .size(12.0)
                                .color(pal.text_primary),
                        );
                        if ctx_chip_btn(ui, pal, "−", false, amber).clicked() {
                            st.push_undo_named(tr("Raf Azaltıldı", "Shelf Removed"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_count = (c.shelf_count - 1).clamp(0, 12);
                                }
                            }
                            edited_cab = true;
                        }
                    });
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let shelf_modes = [
                        (ShelfMaterialMode::Body, tr("Gövde", "Body"), amber),
                        (ShelfMaterialMode::Front, tr("Kapak Rengi", "Front Color"), amber),
                        (ShelfMaterialMode::ClearGlass, tr("Cam Raf", "Clear Glass"), cyan),
                        (ShelfMaterialMode::SmokedGlass, tr("Füme Cam", "Smoked Glass"), slate_blue),
                    ];
                    for (mode, lbl, col) in shelf_modes {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.shelf_mode == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Shelf Type: {}", lbl)
                            } else {
                                format!("Raf Tipi: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.shelf_mode = mode;
                                    if matches!(mode, ShelfMaterialMode::ClearGlass | ShelfMaterialMode::SmokedGlass)
                                        && c.shelf_count == 0
                                    {
                                        c.shelf_count = 1;
                                    }
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 2. KAPAKLAR (Doors) Card
            let hl_door = matches!(subpart, Some(Part3DRole::Door | Part3DRole::Glass | Part3DRole::Drawer));
            ctx_card_frame(pal, hl_door).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Kapaklar", "Doors"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for n in (0..=6).rev() {
                            if ctx_chip_btn(ui, pal, &n.to_string(), cab_snap.door_count == n, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Door Count: {}", n)
                                } else {
                                    format!("Kapak Sayısı: {}", n)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.door_count = n;
                                        c.per_door_swings.clear();
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                });
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (prof, lbl, col) in [
                        (DoorProfile::Flat, tr("Düz", "Flat"), amber),
                        (DoorProfile::Shaker, "Shaker", amber),
                        (DoorProfile::Glass, tr("Camlı", "Glass"), cyan),
                        (DoorProfile::Gola, "Gola", amber),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.door_profile == prof, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Door Profile: {}", lbl)
                            } else {
                                format!("Kapak Profili: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.door_profile = prof;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (sw, lbl) in [
                        (DoorSwing::Left, tr("Sol", "Left")),
                        (DoorSwing::Right, tr("Sağ", "Right")),
                        (DoorSwing::Double, tr("Çift", "Double")),
                        (DoorSwing::Lift, tr("Kalkar", "Lift")),
                        (DoorSwing::Sliding, tr("Sürgü", "Sliding")),
                    ] {
                        let active = if sw == DoorSwing::Sliding {
                            cab_snap.door_swing == DoorSwing::Sliding || cab_snap.door_style == DoorStyle::Sliding
                        } else {
                            cab_snap.door_swing == sw && cab_snap.door_style != DoorStyle::Sliding
                        };
                        if ctx_chip_btn(ui, pal, lbl, active, slate_blue).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Door Swing: {}", lbl)
                            } else {
                                format!("Açılış Yönü: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.door_swing = sw;
                                    c.per_door_swings.clear();
                                    if sw == DoorSwing::Sliding {
                                        c.door_style = DoorStyle::Sliding;
                                    } else if c.door_style == DoorStyle::Sliding {
                                        c.door_style = DoorStyle::Overlay;
                                    }
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 3. YAN KAPAMALAR (End Panels) Card
            let hl_side = matches!(
                subpart,
                Some(Part3DRole::EndPanel | Part3DRole::SideLeft | Part3DRole::SideRight)
            );
            ctx_card_frame(pal, hl_side).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(tr("Yan Kapamalar", "End Panels"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let both_on = cab_snap.left_end_panel != EndPanelMode::None
                            && cab_snap.right_end_panel != EndPanelMode::None;
                        if both_on {
                            if ctx_chip_btn(ui, pal, tr("Kaldır", "Remove"), false, pal.danger).clicked() {
                                st.push_undo_named(tr("Yan Kapamalar Kaldırıldı", "End Panels Removed"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.left_end_panel = EndPanelMode::None;
                                        c.right_end_panel = EndPanelMode::None;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                        if ctx_chip_btn(ui, pal, tr("Her İki Yana Kapama", "Both Sides"), both_on, emerald).clicked() {
                            st.push_undo_named(tr("Her İki Yana Kapama", "Both End Panels"));
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.left_end_panel = EndPanelMode::FrontMatch;
                                    c.right_end_panel = EndPanelMode::FrontMatch;
                                }
                            }
                            edited_cab = true;
                        }
                    });
                });
                ui.add_space(3.0);
                let ep_opts = [
                    (EndPanelMode::None, tr("Yok", "None"), amber),
                    (EndPanelMode::FrontMatch, tr("Kapak", "Front"), emerald),
                    (EndPanelMode::FullToFloor, tr("Yere Kadar", "To Floor"), amber),
                    (EndPanelMode::ShakerMatch, "Shaker", Color32::from_rgb(217, 119, 6)),
                    (EndPanelMode::GlassSide, tr("Cam", "Glass"), cyan),
                ];
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    ui.label(egui::RichText::new(tr("Sol:", "Left:")).size(10.5).color(pal.text_muted));
                    for &(mode, lbl, col) in &ep_opts {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.left_end_panel == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Left End Panel: {}", lbl)
                            } else {
                                format!("Sol Yan Kapama: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.left_end_panel = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    ui.label(egui::RichText::new(tr("Sağ:", "Right:")).size(10.5).color(pal.text_muted));
                    for &(mode, lbl, col) in &ep_opts {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.right_end_panel == mode, col).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Right End Panel: {}", lbl)
                            } else {
                                format!("Sağ Yan Kapama: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.right_end_panel = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 4. GÖVDE (Üst Tabla & Arkalık) Card
            let hl_body = matches!(subpart, Some(Part3DRole::Body | Part3DRole::Back));
            ctx_card_frame(pal, hl_body).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(tr("Gövde (Üst Tabla & Arkalık)", "Carcass (Top Panel & Back)"))
                        .strong()
                        .size(11.5)
                        .color(pal.text_primary),
                );
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    let eff_top = match cab_snap.top_panel_mode {
                        TopPanelMode::Auto => {
                            if cab_snap.category.is_base_countertop() || cab_snap.category == CabinetCategory::Vanity {
                                TopPanelMode::Stretchers
                            } else {
                                TopPanelMode::SolidTop
                            }
                        }
                        m => m,
                    };
                    for (mode, lbl) in [
                        (TopPanelMode::SolidTop, tr("Tam Üst Tabla", "Solid Top")),
                        (TopPanelMode::Stretchers, tr("Kayıtlı", "Stretchers")),
                        (TopPanelMode::Open, tr("Üstü Açık", "Open Top")),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, eff_top == mode, amber).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Top Panel: {}", lbl)
                            } else {
                                format!("Üst Tabla: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.top_panel_mode = mode;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                    for (bt, lbl) in [
                        (BackType::Groove, tr("Kanallı", "Grooved")),
                        (BackType::Overlay, tr("Bindirme", "Overlay")),
                        (BackType::None, tr("Arkalıksız", "No Back")),
                    ] {
                        if ctx_chip_btn(ui, pal, lbl, cab_snap.back_type == bt, slate_blue).clicked() {
                            st.push_undo_named(if is_en() {
                                format!("Back Panel: {}", lbl)
                            } else {
                                format!("Arkalık: {}", lbl)
                            });
                            if let Some(p) = st.active_project_mut() {
                                if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                    c.back_type = bt;
                                }
                            }
                            edited_cab = true;
                        }
                    }
                });
            });

            // 4B. BAZA & AYAK Card (Base/Tall/Wardrobe or when right-clicking Plinth/Leg)
            let show_base_card = !cab_snap.category.is_wall_hung()
                || cab_snap.plinth_height > 0.0
                || matches!(subpart, Some(Part3DRole::Plinth | Part3DRole::Leg));
            if show_base_card {
                let hl_base = matches!(subpart, Some(Part3DRole::Plinth | Part3DRole::Leg));
                ctx_card_frame(pal, hl_base).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Baza & Ayak", "Plinth & Legs"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (mode, lbl) in [
                            (BaseSupportMode::ContinuousPlinth, tr("Birleşik Baza", "Continuous Plinth")),
                            (BaseSupportMode::PlinthBoard, tr("Tekil Baza", "Module Plinth")),
                            (BaseSupportMode::VisibleLegs, tr("Görünür Ayak", "Visible Legs")),
                            (BaseSupportMode::None, tr("Ayaksız", "No Base")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.base_support == mode, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Base Support: {}", lbl)
                                } else {
                                    format!("Alt Destek: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.base_support = mode;
                                        if mode == BaseSupportMode::VisibleLegs && c.plinth_height <= 0.0 {
                                            c.plinth_height = 100.0;
                                        }
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    if cab_snap.base_support == BaseSupportMode::VisibleLegs {
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            for (ls, lbl) in [
                                (LegStyle::ChromeRound, tr("Krom", "Chrome")),
                                (LegStyle::MatteBlackSquare, tr("Mat Siyah", "Matte Black")),
                                (LegStyle::WoodTapered, tr("Ahşap", "Wood")),
                                (LegStyle::BrushedBrass, tr("Pirinç", "Brass")),
                            ] {
                                if ctx_chip_btn(ui, pal, lbl, cab_snap.leg_style == ls, cyan).clicked() {
                                    st.push_undo_named(if is_en() {
                                        format!("Leg Style: {}", lbl)
                                    } else {
                                        format!("Ayak Tipi: {}", lbl)
                                    });
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                            c.leg_style = ls;
                                        }
                                    }
                                    edited_cab = true;
                                }
                            }
                        });
                    }
                });
            }

            // 4C. TAÇ & IŞIK BANDI Card (Upper / Tall / Wardrobe)
            let show_trim_card = cab_snap.category.is_wall_hung()
                || cab_snap.height >= 1600.0
                || cab_snap.category.domain() == CatalogDomain::Wardrobe
                || matches!(subpart, Some(Part3DRole::Crown | Part3DRole::LightRail));
            if show_trim_card {
                let hl_trim = matches!(subpart, Some(Part3DRole::Crown | Part3DRole::LightRail));
                ctx_card_frame(pal, hl_trim).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Taç & Işık Bandı", "Crown & Light Rail"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(egui::RichText::new(tr("Üst Taç:", "Crown:")).size(10.5).color(pal.text_muted));
                        for (mode, lbl) in [
                            (TrimJoinMode::None, tr("Yok", "None")),
                            (TrimJoinMode::PerModule, tr("Tekil", "Per Module")),
                            (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.crown_mode == mode, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Crown Molding: {}", lbl)
                                } else {
                                    format!("Üst Taç: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.crown_mode = mode;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(egui::RichText::new(tr("Işık Bandı:", "Light Rail:")).size(10.5).color(pal.text_muted));
                        for (mode, lbl) in [
                            (TrimJoinMode::None, tr("Yok", "None")),
                            (TrimJoinMode::PerModule, tr("Tekil", "Per Module")),
                            (TrimJoinMode::JoinedRun, tr("Birleşik Sıra", "Joined Run")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.light_rail_mode == mode, cyan).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Light Rail: {}", lbl)
                                } else {
                                    format!("Alt Işık Bandı: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.light_rail_mode = mode;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                });
            }

            // 4D. DAVLUMBAZ & ÖN AHŞAP Card (when Hood cabinet or right-clicking Hood parts)
            let is_hood_cab = cab_snap.category == CabinetCategory::Hood
                || cab_snap.appliance == ApplianceType::Hood
                || matches!(
                    subpart,
                    Some(Part3DRole::HoodFascia | Part3DRole::HoodRail | Part3DRole::HoodDuct | Part3DRole::Appliance)
                );
            if is_hood_cab {
                let hl_hood = matches!(
                    subpart,
                    Some(Part3DRole::HoodFascia | Part3DRole::HoodRail | Part3DRole::HoodDuct | Part3DRole::Appliance)
                );
                ctx_card_frame(pal, hl_hood).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(tr("Davlumbaz & Ön Ahşap", "Hood & Front Wood"))
                            .strong()
                            .size(11.5)
                            .color(pal.text_primary),
                    );
                    ui.add_space(3.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                        for (style, lbl) in [
                            (HoodStyle::BuiltInCabinet, tr("Gömme", "Built-In")),
                            (HoodStyle::FrontWoodFascia, tr("Ön Ahşap (2 Kayıt)", "Front Wood (2 Rails)")),
                            (HoodStyle::ChimneyExposed, tr("Açık Baca", "Chimney")),
                            (HoodStyle::SlopedGlass, tr("Eğik Cam", "Sloped Glass")),
                        ] {
                            if ctx_chip_btn(ui, pal, lbl, cab_snap.hood_config.style == style, amber).clicked() {
                                st.push_undo_named(if is_en() {
                                    format!("Hood Style: {}", lbl)
                                } else {
                                    format!("Davlumbaz Tipi: {}", lbl)
                                });
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.style = style;
                                    }
                                }
                                edited_cab = true;
                            }
                        }
                    });
                    if cab_snap.hood_config.style == HoodStyle::FrontWoodFascia {
                        ui.add_space(3.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                            if ctx_chip_btn(ui, pal, tr("Yan Gövde", "Side Panels"), cab_snap.hood_config.include_side_panels, emerald).clicked() {
                                st.push_undo_named(tr("Davlumbaz Yan Gövde", "Hood Side Panels"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.include_side_panels = !c.hood_config.include_side_panels;
                                    }
                                }
                                edited_cab = true;
                            }
                            if ctx_chip_btn(ui, pal, tr("Baca Kutusu", "Chimney Box"), cab_snap.hood_config.show_chimney_box, cyan).clicked() {
                                st.push_undo_named(tr("Davlumbaz Baca Kutusu", "Hood Chimney Box"));
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        c.hood_config.show_chimney_box = !c.hood_config.show_chimney_box;
                                    }
                                }
                                edited_cab = true;
                            }
                        });
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            ui.label(egui::RichText::new(tr("Klapa H:", "Fascia H:")).size(10.5).color(pal.text_muted));
                            for fh in [160.0_f32, 220.0, 320.0, 450.0] {
                                let act = (cab_snap.hood_config.fascia_height_mm - fh).abs() < 1.0;
                                if ctx_chip_btn(ui, pal, &format!("{:.0}", fh), act, slate_blue).clicked() {
                                    st.push_undo_named(if is_en() {
                                        format!("Front Wood Height: {:.0} mm", fh)
                                    } else {
                                        format!("Ön Ahşap Yükseklik: {:.0} mm", fh)
                                    });
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                            c.hood_config.fascia_height_mm = fh;
                                        }
                                    }
                                    edited_cab = true;
                                }
                            }
                        });
                    }
                });
            }

            // 5. ACTION STRIP
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                if ctx_chip_btn(ui, pal, tr("Çoğalt (Kopyala)", "Duplicate"), false, cyan).clicked() {
                    st.push_undo_named(tr("Modül Çoğaltıldı", "Module Duplicated"));
                    let new_id = gen_id("cab");
                    let mut created = false;
                    let mut dup_notice = None;
                    if let Some(p) = st.active_project_mut() {
                        if let Some(orig) = p.design.cabinets.iter().find(|x| x.id == cab_id).cloned() {
                            let mut dup = orig.clone();
                            dup.id = new_id.clone();
                            dup.name = format!("{} ({})", orig.name, tr("Kopya", "Copy"));
                            let rad = orig.rotation_y.to_radians();
                            dup.x = (orig.x + orig.width * rad.cos()).round();
                            dup.z = (orig.z - orig.width * rad.sin()).round();
                            let spawn_pos = (dup.x, dup.y, dup.z);
                            let res = resolve_cabinet_placement(&dup, &p.design, 180.0);
                            dup.x = res.x;
                            dup.y = res.y;
                            dup.z = res.z;
                            dup.rotation_y = res.rotation_y;
                            if let Some(ang) = res.snapped_corner_angle_deg {
                                dup.corner_angle_deg = ang;
                            }
                            dup_notice = placement_reconcile_notice(spawn_pos, &res);
                            p.design.cabinets.push(dup);
                            created = true;
                        }
                    }
                    if created {
                        if let Some(msg) = dup_notice {
                            st.status_warning = msg;
                        }
                        st.select_single_cabinet(new_id);
                        st.save_active_project();
                        st.notify(tr("Modül çoğaltıldı.", "Module duplicated."), now);
                    }
                    should_close = true;
                }
                if ctx_chip_btn(ui, pal, tr("+90° Döndür", "Rotate +90°"), false, amber).clicked() {
                    st.push_undo_named(tr("Modül +90° Döndürüldü", "Module Rotated +90°"));
                    if let Some(p) = st.active_project_mut() {
                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                            c.rotation_y = (c.rotation_y + 90.0).rem_euclid(360.0);
                        }
                    }
                    edited_cab = true;
                }
                if ctx_chip_btn(ui, pal, tr("Sil", "Delete"), false, pal.danger).clicked() {
                    st.push_undo_named(tr("Modül Silindi", "Module Deleted"));
                    if let Some(p) = st.active_project_mut() {
                        p.design.cabinets.retain(|x| x.id != cab_id);
                    }
                    st.clear_selection();
                    st.save_active_project();
                    st.notify(tr("Modül silindi.", "Module deleted."), now);
                    should_close = true;
                }
            });

            // 6. COLLAPSIBLE INTERCHANGEABLE CONVERT LIST
            ui.add_space(2.0);
            egui::CollapsingHeader::new(
                egui::RichText::new(tr("Modül Tipini Dönüştür", "Convert Module Type"))
                    .size(11.5)
                    .color(pal.text_primary),
            )
            .id_salt(("ctx_swap", cab_id))
            .default_open(false)
            .show(ui, |ui| {
                let swaps: &[(CabinetCategory, Option<i32>, &str)] = &[
                    (CabinetCategory::Custom, None, tr("Özel Parametrik Dolap", "Custom Parametric")),
                    (CabinetCategory::Base, None, tr("Alt Dolap (Çift Kapak)", "Base Cabinet (Double)")),
                    (CabinetCategory::Drawer, Some(2), tr("2 Çekmeceli Alt", "2-Drawer Base")),
                    (CabinetCategory::Drawer, Some(3), tr("3 Çekmeceli Alt", "3-Drawer Base")),
                    (CabinetCategory::Drawer, Some(4), tr("4 Çekmeceli Alt", "4-Drawer Base")),
                    (CabinetCategory::Sink, None, tr("Evye Alt Dolabı", "Sink Base Cabinet")),
                    (CabinetCategory::Hob, None, tr("Ocak Altı Dolap", "Hob Base Cabinet")),
                    (CabinetCategory::Dishwasher, None, tr("Bulaşık Makinesi Nişi", "Dishwasher Niche")),
                    (CabinetCategory::Island, None, tr("Mutfak Adası", "Kitchen Island")),
                    (CabinetCategory::CornerLBase, None, tr("L-Köşe Alt Dolap", "L-Corner Base")),
                    (CabinetCategory::Wall, None, tr("Üst Dolap (Standart)", "Wall Cabinet (Std)")),
                    (CabinetCategory::LiftWall, None, tr("Kalkar Kapaklı Üst", "Lift-Up Wall")),
                    (CabinetCategory::Hood, None, tr("Davlumbaz Dolabı", "Hood Cabinet")),
                    (CabinetCategory::OvenTall, None, tr("Ankastre Fırın Boy", "Built-In Oven Tall")),
                    (CabinetCategory::Fridge, None, tr("Buzdolabı Kabini", "Fridge Housing")),
                    (CabinetCategory::HingedWardrobe, None, tr("Menteşeli Gardırop", "Hinged Wardrobe")),
                    (CabinetCategory::Wardrobe, None, tr("Sürgülü Raydolap", "Sliding Wardrobe")),
                    (CabinetCategory::DressingOpen, None, tr("Açık Giyinme Modülü", "Open Dressing Unit")),
                    (CabinetCategory::CornerWardrobe, None, tr("L-Köşe Gardırop", "L-Corner Wardrobe")),
                    (CabinetCategory::TopBridgeCabinet, None, tr("Yüklük Üst Dolap", "Top Bridge Cabinet")),
                    (CabinetCategory::SlopedWardrobe, None, tr("Eğimli Tavan Dolabı", "Sloped Ceiling Unit")),
                    (CabinetCategory::Bookshelf, None, tr("Kitaplık / Açık Raf", "Bookshelf / Open")),
                ];
                egui::Grid::new(("ctx_swap_grid", cab_id))
                    .num_columns(2)
                    .spacing(Vec2::new(4.0, 4.0))
                    .show(ui, |ui| {
                        for (idx, &(cat, drw, lbl)) in swaps.iter().enumerate() {
                            let is_cur = cab_snap.category == cat
                                && (drw.is_none() || Some(cab_snap.drawer_count) == drw);
                            if ctx_chip_btn(ui, pal, lbl, is_cur, amber).clicked() {
                                let msg = if is_en() {
                                    format!("Converted to: {}", lbl)
                                } else {
                                    format!("Dönüştürüldü: {}", lbl)
                                };
                                st.push_undo_named(msg.clone());
                                if let Some(p) = st.active_project_mut() {
                                    if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == cab_id) {
                                        convert_cabinet_category(c, cat, drw);
                                    }
                                }
                                edited_cab = true;
                                st.notify(msg, now);
                                should_close = true;
                            }
                            if idx % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });

    if edited_cab {
        let mut notice = None;
        if let Some(p) = st.active_project_mut() {
            if let Some(res) = reconcile_cabinet_after_edit(&mut p.design, cab_id) {
                notice = placement_reconcile_notice(old_pos, &res);
            }
        }
        if let Some(msg) = notice {
            st.status_warning = msg;
        } else {
            st.status_warning.clear();
        }
        st.save_active_project();
    }

    should_close
}

pub fn init_gl_renderer(vp: &mut Viewport3DState, gl: &eframe::glow::Context) {
    if vp.renderer.is_none() {
        vp.renderer = Some(Arc::new(Mutex::new(GlRenderer::new(gl))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_custom_cabinet_preset;

    fn dummy_design() -> RoomDesign {
        RoomDesign {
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
        }
    }

    #[test]
    fn pick_3d_subpart_hits_door_end_panel_and_glass_shelf() {
        let design = dummy_design();
        // Preset 0: 1200x820x560, 3 doors, 1 shelf, FrontMatch left/right end panels
        let mut cab = create_custom_cabinet_preset(
            "c_test",
            0,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );

        // Front ray aimed at center of middle door (x=0.6m, y=0.46m, z from +2.0m toward -Z)
        let ray_front = Ray3D {
            origin: Vec3::new(0.60, 0.46, 2.0),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d_subpart(&ray_front, &cab, &[], &[], &design, 0.0, false).map(|(r, _)| r),
            Some(Part3DRole::Door)
        );

        // Side ray aimed from left (-X toward +X) at left decorative end panel (y=0.46m, z=0.28m)
        let ray_left = Ray3D {
            origin: Vec3::new(-1.0, 0.46, 0.28),
            dir: Vec3::new(1.0, 0.0, 0.0),
        };
        assert_eq!(
            pick_3d_subpart(&ray_left, &cab, &[], &[], &design, 0.0, false),
            Some((Part3DRole::EndPanel, Some(true)))
        );

        // Side ray aimed from right (+X toward -X) at right decorative end panel
        let ray_right = Ray3D {
            origin: Vec3::new(2.2, 0.46, 0.28),
            dir: Vec3::new(-1.0, 0.0, 0.0),
        };
        assert_eq!(
            pick_3d_subpart(&ray_right, &cab, &[], &[], &design, 0.0, false),
            Some((Part3DRole::EndPanel, Some(false)))
        );

        // Front ray at plinth (y=0.05m)
        let ray_plinth = Ray3D {
            origin: Vec3::new(0.60, 0.05, 2.0),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d_subpart(&ray_plinth, &cab, &[], &[], &design, 0.0, false).map(|(r, _)| r),
            Some(Part3DRole::Plinth)
        );

        // Switch to 0 doors + ClearGlass shelf -> front ray aimed at middle shelf hits GlassShelf!
        cab.door_count = 0;
        cab.shelf_mode = ShelfMaterialMode::ClearGlass;
        cab.shelf_count = 1;
        // shelf y = plinth(100) + t(18) + inner_h(684)/2 = 460mm = 0.46m
        let ray_shelf = Ray3D {
            origin: Vec3::new(0.60, 0.46, 2.0),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d_subpart(&ray_shelf, &cab, &[], &[], &design, 0.0, false).map(|(r, _)| r),
            Some(Part3DRole::GlassShelf)
        );
    }

    #[test]
    fn mat_color_handles_clear_and_smoked_glass() {
        let empty = std::collections::HashMap::new();
        let clear = mat_color(&[], &empty, "glass_clear");
        let smoked = mat_color(&[], &empty, "glass_smoked");
        assert!((clear[3] - 0.34).abs() < 0.01);
        assert!((smoked[3] - 0.48).abs() < 0.01);
        assert!(clear[2] > smoked[2]);

        // Fallback to MaterialSnapshot when material ID is missing from inventory
        let mut snaps = std::collections::HashMap::new();
        snaps.insert(
            "mat_removed_walnut".to_string(),
            MaterialSnapshot {
                name: "Eski Ceviz".into(),
                color: [120, 72, 40, 255],
                thickness: 18.0,
                has_grain: true,
                sale_price: 900.0,
            },
        );
        let snap_col = mat_color(&[], &snaps, "mat_removed_walnut");
        assert!((snap_col[0] - 120.0 / 255.0).abs() < 0.01);
        assert!((snap_col[1] - 72.0 / 255.0).abs() < 0.01);
        assert!((snap_col[2] - 40.0 / 255.0).abs() < 0.01);
    }

    #[test]
    fn exploded_assembly_offsets_vertices_outward_and_highlights_module() {
        let mut design = dummy_design();
        let cab = create_custom_cabinet_preset(
            "c_exp",
            0,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets.push(cab.clone());

        let base_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.0, 1.5, 3.0),
            RenderMode3D::ShadedEdges,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            true,
        );
        let exp_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.0, 1.5, 3.0),
            RenderMode3D::ShadedEdges,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            100.0,
            Some("c_exp"),
            true,
        );

        let x_span = |s: &GlSceneData| -> f32 {
            let min_x = s.opaque_verts.iter().map(|v| v.pos[0]).fold(f32::INFINITY, f32::min);
            let max_x = s.opaque_verts.iter().map(|v| v.pos[0]).fold(f32::NEG_INFINITY, f32::max);
            max_x - min_x
        };
        let z_span = |s: &GlSceneData| -> f32 {
            let min_z = s.opaque_verts.iter().map(|v| v.pos[2]).fold(f32::INFINITY, f32::min);
            let max_z = s.opaque_verts.iter().map(|v| v.pos[2]).fold(f32::NEG_INFINITY, f32::max);
            max_z - min_z
        };
        // EndPanel offsets ±0.24*1.8 m on each side -> X span grows by > 0.7 m
        assert!(
            x_span(&exp_scene) > x_span(&base_scene) + 0.7,
            "exploded X span {} should exceed base {} by >0.7m",
            x_span(&exp_scene),
            x_span(&base_scene)
        );
        // Back (-1.2*0.24) and Door (+1.4*0.24) -> Z span grows by > 0.5 m
        assert!(
            z_span(&exp_scene) > z_span(&base_scene) + 0.5,
            "exploded Z span {} should exceed base {} by >0.5m",
            z_span(&exp_scene),
            z_span(&base_scene)
        );
        // Cutlist cross-highlight emits bright cyan line vertices ([0.0, 0.82, 0.98, 1.0])
        let cyan_lines = exp_scene
            .line_verts
            .iter()
            .filter(|v| v.color[0] < 0.05 && v.color[1] > 0.8 && v.color[2] > 0.95)
            .count();
        assert!(cyan_lines >= 24, "expected cyan outline verts for highlighted cabinet, got {}", cyan_lines);
    }

    #[test]
    fn build_gl_scene_emits_open_drawer_box_and_door_hinge_geometry() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        design.cabinets.push(create_cabinet_from_preset(
            "c_drw",
            CabinetCategory::Drawer,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "c_wall",
            CabinetCategory::Wall,
            900.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        let scene = build_gl_scene(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.0, 1.5, 3.0),
            RenderMode3D::ShadedEdges,
            45.0,
            85.0, // doors & drawers open!
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
        );
        // Must contain substantial opaque geometry (carcasses + full 3D drawer boxes + rails + hinge plates + cups + pins + minifix + wall brackets)
        assert!(scene.opaque_verts.len() > 2000);
        // Must include metallic vertices (mat[1] > 0.5) for chrome rails, hinges, shelf pins, minifix, and handles
        let metal_verts = scene.opaque_verts.iter().filter(|v| v.mat[1] > 0.5).count();
        assert!(metal_verts > 400, "expected metallic interior hardware verts, got {}", metal_verts);
    }

    #[test]
    fn pick_3d_hits_structure_and_scene_highlights_and_toggles_countertop() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        design.structures.push(RoomStructure {
            id: "col_pick".into(),
            struct_type: StructureType::Column,
            name: "Kolon 1".into(),
            x: 1500.0,
            y: 0.0,
            z: 1000.0,
            width: 300.0,
            height: 2600.0,
            depth: 300.0,
        });
        design.cabinets.push(create_cabinet_from_preset(
            "cab_base",
            CabinetCategory::Base,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));

        // Ray directly into center of column (x=1.65m, y=1.3m, z from 3.0m toward -Z)
        let ray = Ray3D {
            origin: Vec3::new(1.65, 1.30, 3.0),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        let (picked, t) = pick_3d_with_t(&ray, &design);
        assert_eq!(picked, Selection::Structure("col_pick".into()));
        assert!(t.is_some());

        // Selected structure emits amber outline ([0.98, 0.72, 0.08, 1.0])
        let with_ct = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.0, 4.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::Structure("col_pick".into()),
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            true,
        );
        let without_ct = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.0, 4.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::Structure("col_pick".into()),
            false,
            0.0,
            None,
            false,
        );

        let amber_lines = with_ct
            .line_verts
            .iter()
            .filter(|v| v.color[0] > 0.95 && v.color[1] > 0.70 && v.color[2] < 0.12)
            .count();
        assert!(amber_lines >= 24, "expected amber outline on selected structure, got {}", amber_lines);

        let cyan_lines = without_ct
            .line_verts
            .iter()
            .filter(|v| v.color[0] > 0.30 && v.color[0] < 0.40 && v.color[1] > 0.80 && v.color[2] > 0.95)
            .count();
        assert!(cyan_lines >= 24, "expected cyan outline on hovered structure, got {}", cyan_lines);

        // Hiding countertop removes countertop box vertices (36 verts per box) while keeping continuous plinth
        assert!(
            with_ct.opaque_verts.len() > without_ct.opaque_verts.len(),
            "show_countertop=false should emit fewer opaque verts ({} vs {})",
            without_ct.opaque_verts.len(),
            with_ct.opaque_verts.len()
        );
    }

    #[test]
    fn corner_wardrobe_and_sink_vertical_rails_render_cleanly_in_3d() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        let cw = create_cabinet_from_preset(
            "cw_1",
            CabinetCategory::CornerWardrobe,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let sink = create_cabinet_from_preset(
            "sink_1",
            CabinetCategory::Sink,
            1500.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets.push(cw);
        design.cabinets.push(sink);

        // StudioRender with selected CornerWardrobe, doors 75% open, countertop hidden
        let scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.0, 4.0),
            RenderMode3D::StudioRender,
            45.0,
            75.0,
            false,
            true,
            false,
            &Selection::Cabinet("cw_1".into()),
            &["cw_1".into()],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );

        // True 6-point L-prism selection outline emits 18 line segments (36 amber line verts) extending into arm B (z > 1.0m)
        let amber_verts: Vec<_> = scene
            .line_verts
            .iter()
            .filter(|v| v.color[0] > 0.95 && v.color[1] > 0.70 && v.color[2] < 0.12)
            .collect();
        assert!(amber_verts.len() >= 36, "expected >= 36 amber L-prism outline verts, got {}", amber_verts.len());
        let max_amber_z = amber_verts.iter().map(|v| v.pos[2]).fold(f32::NEG_INFINITY, f32::max);
        assert!(max_amber_z > 1.15, "L-prism outline must cover arm B up to z=1.175m, got {max_amber_z}");

        // L-corner studio shadow emits 2 shadow footprints (2*30 = 60 verts) + Sink shadow (30 verts) = 90 shadow verts
        assert!(scene.shadow_verts.len() >= 90, "expected L-corner + sink shadow verts >= 90, got {}", scene.shadow_verts.len());

        // Sink vertical 100mm top rails are present in opaque geometry near y = 0.72..0.82m at x in [1.5..2.3]m
        let sink_top_rail_verts = scene
            .opaque_verts
            .iter()
            .filter(|v| v.pos[0] > 1.50 && v.pos[0] < 2.30 && v.pos[1] >= 0.719 && v.pos[1] <= 0.821)
            .count();
        assert!(sink_top_rail_verts >= 72, "expected Sink vertical 100mm top rail verts, got {}", sink_top_rail_verts);
    }

    #[test]
    fn visible_legs_render_legs_without_plinth_and_legacy_cornice_flag_ignored() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        design.auto_trim.enabled = true;
        design.auto_trim.cornice_enabled = true;
        design.auto_trim.light_rail_enabled = true;

        let mut base = create_cabinet_from_preset(
            "base_legs",
            CabinetCategory::Base,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        base.base_support = BaseSupportMode::VisibleLegs;
        base.leg_style = LegStyle::BrushedBrass;
        base.plinth_height = 120.0;

        let mut wall = create_cabinet_from_preset(
            "wall_no_crown",
            CabinetCategory::Wall,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        wall.y = 1460.0;
        wall.crown_mode = TrimJoinMode::None;
        wall.light_rail_mode = TrimJoinMode::None;

        design.cabinets.push(base.clone());
        design.cabinets.push(wall.clone());

        // Base cabinet with VisibleLegs must emit Leg boxes and ZERO plinth boxes
        let (_, _, base_boxes, _) = generate_cabinet_parts(&base, &[], &[], 0, Some(&design));
        assert_eq!(base_boxes.iter().filter(|b| b.role == Part3DRole::Leg).count(), 4);
        assert_eq!(base_boxes.iter().filter(|b| b.role == Part3DRole::Plinth).count(), 0);

        // AutoTrim must emit ZERO continuous plinth (kind 4), ZERO crown (kind 2), ZERO light rail (kind 3)
        let trim = generate_auto_trim(&design);
        assert_eq!(trim.boxes.iter().filter(|b| b.kind == 4).count(), 0);
        assert_eq!(trim.boxes.iter().filter(|b| b.kind == 2).count(), 0);
        assert_eq!(trim.boxes.iter().filter(|b| b.kind == 3).count(), 0);

        // Build scene with legacy cornice_enabled=true vs false -> identical opaque vertex count!
        let scene_legacy_on = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.5, 1.5, 3.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );
        design.auto_trim.cornice_enabled = false;
        design.auto_trim.light_rail_enabled = false;
        let scene_legacy_off = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.5, 1.5, 3.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );
        assert_eq!(
            scene_legacy_on.opaque_verts.len(),
            scene_legacy_off.opaque_verts.len(),
            "legacy cornice_enabled / light_rail_enabled flags must emit zero extra vertices"
        );
        // No mystery slab above upper cabinet top (y = 1460 + 720 = 2180mm = 2.18m)
        let max_y = scene_legacy_on
            .opaque_verts
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(max_y <= 2.185, "upper cabinet with crown_mode=None must have no vertices above 2.185m, got {max_y}");
        // Visible leg + foot pad geometry is present near floor y <= 0.01m (4 legs * (36 shaft + 36 foot pad) -> at least 4*24 bottom-zone verts)
        let leg_foot_verts = scene_legacy_on
            .opaque_verts
            .iter()
            .filter(|v| v.pos[1] >= -0.002 && v.pos[1] <= 0.012 && v.mat[1] > 0.5)
            .count();
        assert!(leg_foot_verts >= 48, "expected metallic leg + foot pad verts near floor, got {leg_foot_verts}");
    }

    #[test]
    fn hood_front_wood_fascia_renders_canopy_two_rails_fascia_and_picks_in_3d() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        let mut hood = create_cabinet_from_preset(
            "hood_fw",
            CabinetCategory::Hood,
            500.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        hood.y = 1460.0;
        hood.hood_config.style = HoodStyle::FrontWoodFascia;
        hood.hood_config.finish = HoodFinish::Inox;
        hood.hood_config.fascia_height_mm = 240.0;
        hood.hood_config.fascia_bottom_offset_mm = 10.0;
        hood.hood_config.fascia_front_offset_mm = 15.0;
        design.cabinets.push(hood.clone());

        let (_, _, boxes, _) = generate_cabinet_parts(&hood, &[], &[], 0, Some(&design));
        assert!(boxes.iter().any(|b| b.role == Part3DRole::Appliance && b.appliance == ApplianceType::Hood));
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::HoodRail).count(), 2);
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::HoodFascia).count(), 1);
        assert_eq!(boxes.iter().filter(|b| b.role == Part3DRole::HoodDuct).count(), 1);

        // Build 3D scene and verify canopy + mesh filters + LED light bar + fascia + rails + duct render cleanly
        let scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(0.8, 1.6, 2.5),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::Cabinet("hood_fw".into()),
            &["hood_fw".into()],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );
        // Canopy + 2 grease filters + LED bar + control strip + 4 buttons + 2 rails + fascia + duct = >= 400 opaque verts
        assert!(scene.opaque_verts.len() >= 400, "expected detailed hood geometry >= 400 verts, got {}", scene.opaque_verts.len());
        // Warm-white LED bar emits bright warm-white vertices ([1.0, 0.96, 0.84, 1.0])
        let led_verts = scene
            .opaque_verts
            .iter()
            .filter(|v| v.color[0] > 0.98 && v.color[1] > 0.93 && v.color[2] > 0.80 && v.color[2] < 0.88)
            .count();
        assert!(led_verts >= 36, "expected warm-white LED light bar verts >= 36, got {led_verts}");

        // Front ray aimed at center of FrontWoodFascia (x = 500 + 300 = 800mm = 0.8m, y = 1460 + 10 + 120 = 1590mm = 1.59m)
        let ray_fascia = Ray3D {
            origin: Vec3::new(0.80, 1.59, 2.50),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(pick_3d(&ray_fascia, &design), Selection::Cabinet("hood_fw".into()));
        assert_eq!(
            pick_3d_subpart(&ray_fascia, &hood, &[], &[], &design, 0.0, false),
            Some((Part3DRole::HoodFascia, None))
        );
    }

    #[test]
    fn studio_render_and_solid_emit_subtle_architectural_seam_edges() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        design.cabinets.push(create_cabinet_from_preset(
            "fridge_1",
            CabinetCategory::Fridge,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_beyaz_sunta",
            "mat_arkalik_8",
            "band_beyaz_08",
        ));

        let studio = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.5, 1.5, 3.0),
            RenderMode3D::StudioRender,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );
        // Subtle shader-driven architectural seam weight (mat[3] ~0.22) with ZERO wireframe line_verts
        assert!(
            studio.line_verts.is_empty(),
            "StudioRender must keep zero wireframe line_verts when unselected, got {}",
            studio.line_verts.len()
        );
        let studio_seams = studio
            .opaque_verts
            .iter()
            .filter(|v| v.mat[3] > 0.18 && v.mat[3] < 0.26)
            .count();
        assert!(
            studio_seams >= 36,
            "StudioRender should enable subtle architectural seam bevels on cabinet panels, got {studio_seams}"
        );

        let solid = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.5, 1.5, 3.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );
        let solid_seams = solid
            .opaque_verts
            .iter()
            .filter(|v| v.mat[3] > 0.24 && v.mat[3] < 0.32)
            .count();
        assert!(
            solid_seams >= 36,
            "Solid (Tam 3D) should enable crisp architectural seam bevels on cabinet panels, got {solid_seams}"
        );
    }

    #[test]
    fn standard_appliances_microwave_fridge_dishwasher_and_sink_tray_render_in_3d() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = RoomDesign {
            width: 4500.0,
            depth: 3000.0,
            height: 2700.0,
            collision_enabled: true,
            ..RoomDesign::default()
        };

        let fridge = create_cabinet_from_preset(
            "fr_1",
            CabinetCategory::Fridge,
            100.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );

        let mut oven_mw = create_cabinet_from_preset(
            "ov_1",
            CabinetCategory::OvenTall,
            900.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        oven_mw.has_microwave_niche = true;

        let mut dw_semi = create_cabinet_from_preset(
            "dw_1",
            CabinetCategory::Dishwasher,
            1600.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        dw_semi.dishwasher_fully_integrated = false;

        let mut sink = create_cabinet_from_preset(
            "sk_1",
            CabinetCategory::Sink,
            2300.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        sink.sink_alu_tray = true;

        design.cabinets.extend([fridge, oven_mw, dw_semi, sink]);

        let scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 1.8, 4.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            false,
            false,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
        );

        // Must emit rich geometry including metallic appliance details & LED indicators
        assert!(
            scene.opaque_verts.len() > 1500,
            "Expected detailed 3D appliance geometry (Fridge+Oven+Microwave+SemiDW+SinkTray), got {}",
            scene.opaque_verts.len()
        );
        // Cyan/blue LED indicator strips exist on Fridge display, Microwave clock, and Semi-DW panel
        let led_verts = scene
            .opaque_verts
            .iter()
            .filter(|v| v.color[2] > 0.90 && v.color[1] > 0.80 && v.color[0] < 0.40)
            .count();
        assert!(
            led_verts >= 36,
            "Expected digital LED strip vertices on Microwave/Fridge/Dishwasher, got {led_verts}"
        );
    }

    #[test]
    fn angled_135_and_diagonal_corner_cabinet_renders_and_picks_in_3d() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        const S: f32 = 0.001;

        let mut design = dummy_design();
        create_room_template(&mut design, RoomShape::Angled, 4000.0, 3200.0, 2700.0);
        design.auto_trim.enabled = true;
        design.auto_trim.countertop_thickness = 38.0;

        // 1. 135° CornerLBase with mitered bi-fold doors + polygon countertop
        let mut cb135 = create_cabinet_from_preset(
            "cb_135",
            CabinetCategory::CornerLBase,
            1200.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cb135.width = 950.0;
        cb135.corner_width_b = 950.0;
        cb135.depth = 560.0;
        cb135.corner_depth_b = 560.0;
        cb135.corner_angle_deg = 135.0;
        cb135.corner_diagonal_front = false;
        cb135.shelf_count = 1;
        cb135.door_profile = DoorProfile::Shaker;

        // 2. 120° diagonal-front CornerWardrobe
        let mut cw120 = create_cabinet_from_preset(
            "cw_120_diag",
            CabinetCategory::CornerWardrobe,
            2400.0,
            900.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cw120.width = 1100.0;
        cw120.corner_width_b = 1100.0;
        cw120.depth = 600.0;
        cw120.corner_depth_b = 600.0;
        cw120.corner_angle_deg = 120.0;
        cw120.corner_diagonal_front = true;
        cw120.door_count = 1;
        cw120.shelf_count = 2;

        design.cabinets.push(cb135.clone());
        design.cabinets.push(cw120.clone());

        let scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.2, 4.5),
            RenderMode3D::StudioRender,
            45.0,
            0.0,
            false,
            true,
            false,
            &Selection::Cabinet("cb_135".into()),
            &["cb_135".into()],
            &[],
            Some(&[cw120.clone()]),
            &Selection::None,
            false,
            0.0,
            None,
            true,
        );

        // Verify true 5-point angled 3D floor polygon has NO protruding vertex at (0, 0)
        let floor_origin_verts = scene
            .opaque_verts
            .iter()
            .filter(|v| v.pos[1] <= 0.001 && v.pos[1] >= -0.020 && v.pos[0].hypot(v.pos[2]) < 0.05)
            .count();
        assert_eq!(
            floor_origin_verts, 0,
            "RoomShape::Angled 3D floor slab must not protrude to (0,0)"
        );

        // Verify polygon countertop (TrimBox3D.poly) emitted at y = 0.820..0.858m over cb_135
        let ct_verts = scene
            .opaque_verts
            .iter()
            .filter(|v| v.pos[1] >= 0.855 && v.pos[1] <= 0.862 && v.pos[0] > 0.3 && v.pos[0] < 2.3)
            .count();
        assert!(
            ct_verts >= 12,
            "Expected triangulated 135° polygon countertop top vertices, got {ct_verts}"
        );

        // Verify ghost preview emitted transparent 5-point prism for cw_120_diag
        assert!(
            scene.transparent_verts.len() >= 18,
            "Expected transparent diagonal-corner ghost prism verts, got {}",
            scene.transparent_verts.len()
        );

        // Helper to raycast directly at an angled door box (works for both closed and swung states)
        let cast_at_door = |cab: &CabinetModule, b: &Part3DBox, open_pct: f32| -> Ray3D {
            let open_r = open_pct / 100.0;
            let cab_xf = Mat4::from_translation(Vec3::new(cab.x * S, cab.y * S, cab.z * S))
                * Mat4::from_rotation_y(cab.rotation_y.to_radians());
            let px = b.hinge_pivot[0] * S;
            let pz = b.hinge_pivot[2] * S;
            let ang = if b.door_swing == DoorSwing::Right { 1.0 } else { -1.0 } * open_r * 1.48;
            let door_xf = cab_xf
                * Mat4::from_translation(Vec3::new(px, b.cy * S, pz))
                * Mat4::from_rotation_y(ang)
                * Mat4::from_translation(Vec3::new(b.cx * S - px, 0.0, b.cz * S - pz))
                * Mat4::from_rotation_y(b.rot_y_deg.to_radians());
            let center = door_xf.transform_point3(Vec3::ZERO);
            let out_n = door_xf.transform_vector3(Vec3::Z).normalize();
            Ray3D { origin: center + out_n * 0.45, dir: -out_n }
        };

        // Pick angled Arm B door (rot_y_deg != 0) on 135° CornerLBase (both closed and 45% open)
        let (_p1, _h1, boxes_135, _n1) = generate_cabinet_parts(&cb135, &[], &[], 0, Some(&design));
        let door_b_135 = boxes_135
            .iter()
            .find(|b| b.role == Part3DRole::Door && b.rot_y_deg.abs() > 1.0)
            .expect("135° CornerLBase must emit rotated Arm B door");
        for open_pct in [0.0_f32, 45.0] {
            let ray = cast_at_door(&cb135, door_b_135, open_pct);
            let hit = pick_3d_subpart(&ray, &cb135, &[], &[], &design, open_pct, false);
            assert_eq!(
                hit.map(|(r, _)| r),
                Some(Part3DRole::Door),
                "pick_3d_subpart must hit rotated 135° Arm B door at open_pct={open_pct}"
            );
        }

        // Pick diagonal front door on 120° CornerWardrobe (both closed and 45% open)
        let (_p2, _h2, boxes_120, _n2) = generate_cabinet_parts(&cw120, &[], &[], 1, Some(&design));
        let door_diag_120 = boxes_120
            .iter()
            .find(|b| b.role == Part3DRole::Door && b.rot_y_deg.abs() > 1.0)
            .expect("120° diagonal CornerWardrobe must emit rotated diagonal front door");
        for open_pct in [0.0_f32, 45.0] {
            let ray = cast_at_door(&cw120, door_diag_120, open_pct);
            let hit = pick_3d_subpart(&ray, &cw120, &[], &[], &design, open_pct, false);
            assert_eq!(
                hit.map(|(r, _)| r),
                Some(Part3DRole::Door),
                "pick_3d_subpart must hit 120° diagonal front door at open_pct={open_pct}"
            );
        }
    }
}
