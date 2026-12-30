use super::picking::{exploded_part_offset_m, is_glass_side_panel_box};
use crate::core::cabinet_engine::generate_cabinet_parts;
use crate::core::custom_solid::{build_filleted_polygon, polygon_bounds};
use crate::core::i18n::tr;
use crate::core::room_engine::*;
use crate::core::types::*;
use crate::ui::app_state::{RenderMode3D, Selection, WallDisplayMode};
use crate::ui::gl3d::{capture_viewport_png, GlRenderer, GlSceneData, MatProps, Vert};
use eframe::egui_glow;
use glam::{Mat4, Vec3};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn rgba_f(c: [u8; 4], alpha_override: Option<f32>) -> [f32; 4] {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, alpha_override.unwrap_or(c[3] as f32 / 255.0)]
}

pub(super) fn mat_color(
    mats: &[MaterialItem],
    snapshots: &std::collections::HashMap<String, MaterialSnapshot>,
    id: &str,
) -> [f32; 4] {
    match id {
        "metal_chrome" => [0.84, 0.87, 0.92, 1.0],
        "gola_alu" => [0.42, 0.46, 0.52, 1.0],
        "led_warm" => [1.0, 0.96, 0.82, 1.0],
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


fn mat_props_for(mats: &[MaterialItem], id: &str) -> MatProps {
    match id {
        "metal_chrome" | "gola_alu" | "app_inox" | "leg_chrome" | "leg_brass" => MatProps::metal(),
        "led_warm" => MatProps::new(0.08, 0.0, 4.0),
        "leg_black" => MatProps::new(0.45, 0.25, 0.0),
        "leg_wood" => MatProps::grain_wood(),
        "app_dark" => MatProps::glossy_dark(),
        "app_white" => MatProps::lacquer(),
        "glass_clear" | "glass_smoked" | "mat_cam_6" | "mat_cam_fume_6" => MatProps::glass(),
        _ => {
            if let Some(m) = mats.iter().find(|m| m.id == id) {
                let rough = (1.0 - m.gloss_level.clamp(0.0, 0.92)).clamp(0.12, 0.88);
                if m.has_grain {
                    MatProps::new(rough.min(0.62), 0.0, 1.0)
                } else {
                    MatProps::new(rough, 0.04, 0.0)
                }
            } else {
                MatProps::lacquer()
            }
        }
    }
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
    let wall_mode = if show_walls {
        WallDisplayMode::Full
    } else {
        WallDisplayMode::Hidden
    };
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
        wall_mode,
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
        None,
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
    wall_display_mode: WallDisplayMode,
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
    isolate_cab_id: Option<&str>,
) -> GlSceneData {
    const S: f32 = 0.001;
    let is_wire = mode == RenderMode3D::Wireframe;
    let is_studio = mode == RenderMode3D::StudioRender;
    let draw_fill = !is_wire;
    let base_edges = matches!(mode, RenderMode3D::Wireframe | RenderMode3D::ShadedEdges);
    let is_isolated = isolate_cab_id.is_some();
    let show_walls = !is_isolated && wall_display_mode != WallDisplayMode::Hidden;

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

    // Floor Grid: clean centered studio analysis floor grid in Isolation mode, or standard room grid
    if let Some(iso_id) = isolate_cab_id {
        let (gx, gz, half_span) = design
            .cabinets
            .iter()
            .find(|c| c.id == iso_id)
            .map(|c| {
                let bb = cabinet_world_aabb(c);
                let cx = (bb.min_x + bb.max_x) * 0.5 * S;
                let cz = (bb.min_z + bb.max_z) * 0.5 * S;
                let span = ((bb.max_x - bb.min_x).max(bb.max_z - bb.min_z) * S * 1.15).clamp(1.25, 3.0);
                (cx, cz, span)
            })
            .unwrap_or((0.0, 0.0, 1.5));
        let step = 0.25_f32;
        let count = (half_span / step).ceil() as i32;
        let ext = count as f32 * step;
        for i in -count..=count {
            let off = i as f32 * step;
            let is_axis = i == 0;
            let is_major = i % 2 == 0;
            let col = if is_studio {
                if is_axis {
                    [0.52, 0.60, 0.70, 0.75]
                } else if is_major {
                    [0.68, 0.73, 0.80, 0.55]
                } else {
                    [0.78, 0.82, 0.87, 0.38]
                }
            } else if is_axis {
                [0.34, 0.66, 0.88, 0.85]
            } else if is_major {
                [0.26, 0.35, 0.48, 0.68]
            } else {
                [0.18, 0.24, 0.33, 0.45]
            };
            scene.add_line(Vec3::new(gx + off, 0.0, gz - ext), Vec3::new(gx + off, 0.0, gz + ext), col);
            scene.add_line(Vec3::new(gx - ext, 0.0, gz + off), Vec3::new(gx + ext, 0.0, gz + off), col);
        }
    } else if !is_studio {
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
        let is_half = wall_display_mode == WallDisplayMode::HalfHeight;
        for w in &design.walls {
            let len = wall_length(w);
            let eff_h = if is_half { w.height * 0.5 } else { w.height };
            let ang = -(w.y2 - w.y1).atan2(w.x2 - w.x1);
            let is_wall_sel = !hide_selection_for_render && matches!(selection, Selection::Wall(s) if s == &w.id);
            let is_wall_hov = !hide_selection_for_render && matches!(hovered, Selection::Wall(h) if h == &w.id);
            let wall_hl = if is_wall_sel {
                Some([0.22, 0.74, 0.97, 1.0])
            } else if is_wall_hov {
                Some([0.45, 0.85, 1.0, 0.85])
            } else {
                None
            };
            let eff_edge = wall_hl.unwrap_or(wall_edge);
            let draw_wall_edges = base_edges || wall_hl.is_some();

            if is_half {
                let cap_h_mm = (eff_h * 0.04).clamp(6.0, 14.0).min(eff_h * 0.25);
                let body_h_mm = (eff_h - cap_h_mm).max(1.0);
                let body_xf = Mat4::from_translation(Vec3::new(
                    (w.x1 + w.x2) * 0.5 * S,
                    body_h_mm * 0.5 * S,
                    (w.y1 + w.y2) * 0.5 * S,
                )) * Mat4::from_rotation_y(ang);
                scene.add_box_ex(
                    body_xf,
                    Vec3::new(len * S, body_h_mm * S, w.thickness * S),
                    wall_col,
                    eff_edge,
                    wall_mat,
                    draw_fill,
                    draw_wall_edges,
                );
                let cap_xf = Mat4::from_translation(Vec3::new(
                    (w.x1 + w.x2) * 0.5 * S,
                    (eff_h - cap_h_mm * 0.5) * S,
                    (w.y1 + w.y2) * 0.5 * S,
                )) * Mat4::from_rotation_y(ang);
                let (cap_col, cap_edge, cap_draw_edges) = if is_studio {
                    ([0.68, 0.72, 0.78, 1.0], wall_hl.unwrap_or([0.52, 0.57, 0.65, 1.0]), wall_hl.is_some())
                } else {
                    ([0.36, 0.43, 0.54, 1.0], wall_hl.unwrap_or([0.54, 0.64, 0.78, 0.92]), true)
                };
                scene.add_box_ex(
                    cap_xf,
                    Vec3::new(len * S, cap_h_mm * S, w.thickness * S),
                    cap_col,
                    cap_edge,
                    MatProps::plaster().with_seam(if is_studio { 0.25 } else { 0.0 }),
                    draw_fill,
                    cap_draw_edges,
                );
            } else {
                let xf = Mat4::from_translation(Vec3::new(
                    (w.x1 + w.x2) * 0.5 * S,
                    eff_h * 0.5 * S,
                    (w.y1 + w.y2) * 0.5 * S,
                )) * Mat4::from_rotation_y(ang);
                scene.add_box_ex(
                    xf,
                    Vec3::new(len * S, eff_h * S, w.thickness * S),
                    wall_col,
                    eff_edge,
                    wall_mat,
                    draw_fill,
                    draw_wall_edges,
                );
            }

            if let Some(hc) = wall_hl {
                let outline_xf = Mat4::from_translation(Vec3::new(
                    (w.x1 + w.x2) * 0.5 * S,
                    eff_h * 0.5 * S,
                    (w.y1 + w.y2) * 0.5 * S,
                )) * Mat4::from_rotation_y(ang);
                scene.add_box_outline(
                    outline_xf,
                    Vec3::new(len * S + 0.014, eff_h * S + 0.014, w.thickness * S + 0.014),
                    hc,
                );
            }
        }
    }

    // Structural Columns & Beams (hidden in single-module isolation mode)
    if !is_isolated {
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
    }

    // Wall Fixtures: Window (4-sided PVC frame + translucent glass), Door, Gas Pipe/Valve, Water, Outlet, Combi
    if show_fixtures && !is_isolated {
        let is_half_walls = wall_display_mode == WallDisplayMode::HalfHeight;
        for fx in &design.fixtures {
            let Some(w) = design.walls.iter().find(|x| x.id == fx.wall_id) else { continue };
            let wall_cap_mm = if is_half_walls { w.height * 0.5 } else { w.height };
            if is_half_walls && fx.elevation_mm >= wall_cap_mm {
                continue;
            }
            let fb = wall_fixture_world_box(fx, w, rcx, rcz);
            let eff_fx_h_mm = if is_half_walls {
                (fx.elevation_mm + fx.height_mm).min(wall_cap_mm) - fx.elevation_mm
            } else {
                fx.height_mm
            };
            if is_half_walls && eff_fx_h_mm < 40.0 {
                continue;
            }
            let eff_cy_mm = if is_half_walls {
                fx.elevation_mm + eff_fx_h_mm * 0.5
            } else {
                fb.center[1]
            };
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
            let xf = Mat4::from_translation(Vec3::new(fb.center[0] * S, eff_cy_mm * S, fb.center[2] * S)) * Mat4::from_rotation_y(rot);

            match fx.kind {
                WallFixtureKind::Window => {
                    let fw = fx.width_mm * S;
                    let fh = eff_fx_h_mm * S;
                    let fd = fb.size[2] * S;
                    let rail = 0.055_f32.min(fh * 0.35);
                    let frame_col = [0.94, 0.95, 0.97, 1.0];
                    // Glass pane (transparent pass)
                    let glass_col = if is_studio { [0.68, 0.84, 0.96, 0.34] } else { [0.22, 0.74, 0.97, 0.36] };
                    scene.add_box_ex(xf, Vec3::new((fw - rail * 1.2).max(0.05), (fh - rail * 1.2).max(0.04), 0.018), glass_col, edge, MatProps::glass(), draw_fill, is_wire);
                    // 4-sided PVC frame + center mullion
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, (fh - rail) * 0.5, 0.0)), Vec3::new(fw, rail, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, -(fh - rail) * 0.5, 0.0)), Vec3::new(fw, rail, fd + 0.016), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(-(fw - rail) * 0.5, 0.0, 0.0)), Vec3::new(rail, fh, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf * Mat4::from_translation(Vec3::new((fw - rail) * 0.5, 0.0, 0.0)), Vec3::new(rail, fh, fd + 0.012), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    scene.add_box_ex(xf, Vec3::new(0.044, (fh - rail).max(0.04), fd + 0.008), frame_col, edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                }
                WallFixtureKind::Door => {
                    scene.add_box_ex(xf, Vec3::new(fx.width_mm * S, eff_fx_h_mm * S, fb.size[2] * S), [0.54, 0.34, 0.18, 1.0], edge, MatProps::grain_wood(), draw_fill, draw_fx_edges);
                    // Simple metallic door handle (if within clipped door height)
                    let handle_y_mm = fx.elevation_mm + 1000.0;
                    if handle_y_mm <= fx.elevation_mm + eff_fx_h_mm - 50.0 {
                        let hxf = xf * Mat4::from_translation(Vec3::new(fx.width_mm * 0.36 * S, (handle_y_mm - eff_cy_mm) * S, fb.size[2] * 0.5 * S + 0.025));
                        scene.add_box_ex(hxf, Vec3::new(0.12, 0.022, 0.04), [0.85, 0.87, 0.90, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                    }
                }
                WallFixtureKind::GasPipeValve => {
                    let top_mm = if is_half_walls { wall_cap_mm } else { design.height };
                    let pipe_h = (top_mm - fx.elevation_mm).max(60.0) * S;
                    let pipe_xf = Mat4::from_translation(Vec3::new(fb.center[0] * S, (fx.elevation_mm + (top_mm - fx.elevation_mm) * 0.5) * S, fb.center[2] * S)) * Mat4::from_rotation_y(rot);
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
                    scene.add_box_ex(xf, Vec3::new(fx.width_mm * S, eff_fx_h_mm * S, fx.depth_mm * S), [0.93, 0.95, 0.97, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                    let disp = xf * Mat4::from_translation(Vec3::new(0.0, -eff_fx_h_mm * 0.28 * S, fx.depth_mm * 0.5 * S + 0.008));
                    scene.add_box_ex(disp, Vec3::new(0.18, 0.08, 0.01), [0.12, 0.16, 0.22, 1.0], edge, MatProps::glossy_dark(), draw_fill, draw_fx_edges);
                    if !is_half_walls {
                        let flue = xf * Mat4::from_translation(Vec3::new(0.0, eff_fx_h_mm * 0.5 * S + 0.24, 0.0));
                        scene.add_box_ex(flue, Vec3::new(0.09, 0.48, 0.09), [0.82, 0.85, 0.89, 1.0], edge, MatProps::metal(), draw_fill, draw_fx_edges);
                    }
                    let gp = xf * Mat4::from_translation(Vec3::new(-0.10, -eff_fx_h_mm * 0.5 * S - 0.18, 0.0));
                    scene.add_box_ex(gp, Vec3::new(0.03, 0.36, 0.03), [0.98, 0.80, 0.08, 1.0], edge, MatProps::lacquer(), draw_fill, draw_fx_edges);
                }
            }

            if let Some(hc) = hl_edge {
                scene.add_box_outline(xf, Vec3::new(fb.size[0] * S + 0.012, eff_fx_h_mm * S + 0.012, fb.size[2] * S + 0.012), hc);
            }
        }
    }

    // Parametric Cabinets + Animation + Shaker Trim + Appliances
    let open_r = door_open_pct / 100.0;
    for (i, cab) in design.cabinets.iter().enumerate() {
        if let Some(iso_id) = isolate_cab_id {
            if cab.id != iso_id {
                continue;
            }
        }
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
                if b.material_id == "led_warm" {
                    // Recessed 16x8 aluminum channel backing + bright warm-white glowing LED diffuser
                    let alu_xf = xf * Mat4::from_translation(Vec3::new(0.0, 0.0025, 0.0));
                    scene.add_box_ex(
                        alu_xf,
                        Vec3::new((b.w + 2.0) * S, (b.h * 0.5).max(3.0) * S, (b.d + 2.0) * S),
                        [0.44, 0.48, 0.54, 1.0],
                        edge,
                        MatProps::metal(),
                        draw_fill,
                        is_wire,
                    );
                    scene.add_box_ex(
                        xf,
                        Vec3::new(b.w * S, b.h * S, b.d * S),
                        [1.0, 0.96, 0.82, 1.0],
                        edge,
                        MatProps::new(0.05, 0.0, 0.0),
                        draw_fill,
                        is_wire,
                    );
                    continue;
                }
                scene.add_box_ex(xf, Vec3::new(b.w * S, b.h * S, b.d * S), col, edge, mprop, draw_fill, draw_cab_edges);
                if b.w > 80.0 {
                    let led_xf = xf * Mat4::from_translation(Vec3::new(0.0, -b.h * 0.5 * S - 0.001, -b.d * 0.15 * S));
                    scene.add_box_ex(
                        led_xf,
                        Vec3::new((b.w * 0.84) * S, 0.004, 0.008),
                        [1.0, 0.96, 0.82, 1.0],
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
    let trim_boxes = if let Some(iso_id) = isolate_cab_id {
        if let Some(iso_cab) = design.cabinets.iter().find(|c| c.id == iso_id) {
            let mut iso_design = RoomDesign {
                width: design.width,
                depth: design.depth,
                height: design.height,
                walls: design.walls.clone(),
                auto_trim: design.auto_trim.clone(),
                cabinets: vec![iso_cab.clone()],
                ..RoomDesign::default()
            };
            iso_design.collision_enabled = design.collision_enabled;
            generate_auto_trim(&iso_design).boxes
        } else {
            Vec::new()
        }
    } else {
        generate_auto_trim(design).boxes
    };
    let nearest_trim_front = |tx: f32, tz: f32, is_crown: bool| -> Option<([f32; 4], MatProps)> {
        let mut best_d = f32::INFINITY;
        let mut best_id: Option<&str> = None;
        for c in &design.cabinets {
            if let Some(iso_id) = isolate_cab_id {
                if c.id != iso_id {
                    continue;
                }
            }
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
    for tb in trim_boxes {
        if !show_countertop && (tb.kind == 0 || tb.kind == 1) {
            continue;
        }
        if is_isolated && tb.kind == 1 {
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
                    MatProps::new(0.08, 0.0, 4.0),
                    draw_fill,
                    false,
                );
            }
            continue;
        }
        let t_mat = if tb.kind == 0 || tb.kind == 1 { MatProps::countertop() } else { MatProps::matte_wood() };
        let slab_col = rgba_f(tb.color, None);
        if tb.kind == 0 {
            if let Some([rcx, rcz, cw, cd]) = tb.cutout_rect {
                // True physical countertop cutout: split the slab into 4 solid perimeter strips
                // (Left, Right, Rear, Front) around the opening [x0..x1] x [z0..z1]!
                let hw = tb.w * 0.5;
                let hd = tb.d * 0.5;
                let min_rim = 24.0_f32;
                let x0 = (rcx - cw * 0.5).clamp(-hw + min_rim, hw - min_rim);
                let x1 = (rcx + cw * 0.5).clamp(x0 + 20.0, hw - min_rim);
                let z0 = (rcz - cd * 0.5).clamp(-hd + min_rim, hd - min_rim);
                let z1 = (rcz + cd * 0.5).clamp(z0 + 20.0, hd - min_rim);
                let hole_w = (x1 - x0).max(20.0);
                let hole_d = (z1 - z0).max(20.0);
                let hole_cx = (x0 + x1) * 0.5;
                let hole_cz = (z0 + z1) * 0.5;

                // 1. Left strip: [-hw .. x0], full depth
                let left_w = (x0 + hw).max(1.0);
                let left_cx = (-hw + x0) * 0.5;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(left_cx * S, 0.0, 0.0)),
                    Vec3::new(left_w * S, tb.h * S, tb.d * S),
                    slab_col,
                    def_edge,
                    t_mat,
                    draw_fill,
                    base_edges,
                );
                // 2. Right strip: [x1 .. +hw], full depth
                let right_w = (hw - x1).max(1.0);
                let right_cx = (x1 + hw) * 0.5;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(right_cx * S, 0.0, 0.0)),
                    Vec3::new(right_w * S, tb.h * S, tb.d * S),
                    slab_col,
                    def_edge,
                    t_mat,
                    draw_fill,
                    base_edges,
                );
                // 3. Rear strip: [x0 .. x1], [-hd .. z0]
                let rear_d = (z0 + hd).max(1.0);
                let rear_cz = (-hd + z0) * 0.5;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(hole_cx * S, 0.0, rear_cz * S)),
                    Vec3::new(hole_w * S, tb.h * S, rear_d * S),
                    slab_col,
                    def_edge,
                    t_mat,
                    draw_fill,
                    base_edges,
                );
                // 4. Front strip: [x0 .. x1], [z1 .. +hd]
                let front_d = (hd - z1).max(1.0);
                let front_cz = (z1 + hd) * 0.5;
                scene.add_box_ex(
                    xf * Mat4::from_translation(Vec3::new(hole_cx * S, 0.0, front_cz * S)),
                    Vec3::new(hole_w * S, tb.h * S, front_d * S),
                    slab_col,
                    def_edge,
                    t_mat,
                    draw_fill,
                    base_edges,
                );

                // Seat the appliance cleanly inside the real cutout opening!
                let cut_xf = xf * Mat4::from_translation(Vec3::new(hole_cx * S, 0.0, hole_cz * S));
                let sw = hole_w * S;
                let sd = hole_d * S;
                let top_s = tb.h * 0.5 * S;

                if tb.cutout == ApplianceType::Sink {
                    let basin_depth = 0.165_f32;
                    let wall_t = 0.010_f32;
                    let rim_w = 0.018_f32;
                    let rim_col = [0.80, 0.83, 0.87, 1.0];
                    let bowl_col = [0.62, 0.66, 0.71, 1.0];
                    let floor_col = [0.52, 0.56, 0.62, 1.0];

                    // 4 thin stainless top flange rim bars around opening
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s + 0.003, -(sd + rim_w) * 0.5 + 0.004)),
                        Vec3::new(sw + rim_w * 2.0, 0.006, rim_w),
                        rim_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s + 0.003, (sd + rim_w) * 0.5 - 0.004)),
                        Vec3::new(sw + rim_w * 2.0, 0.006, rim_w),
                        rim_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(-(sw + rim_w) * 0.5 + 0.004, top_s + 0.003, 0.0)),
                        Vec3::new(rim_w, 0.006, sd),
                        rim_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new((sw + rim_w) * 0.5 - 0.004, top_s + 0.003, 0.0)),
                        Vec3::new(rim_w, 0.006, sd),
                        rim_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );

                    // 4 recessed vertical stainless basin walls dropping down into the sink cabinet!
                    let wall_cy = top_s - basin_depth * 0.5;
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, wall_cy, -sd * 0.5 + wall_t * 0.5)),
                        Vec3::new(sw, basin_depth, wall_t),
                        bowl_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, wall_cy, sd * 0.5 - wall_t * 0.5)),
                        Vec3::new(sw, basin_depth, wall_t),
                        bowl_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(-sw * 0.5 + wall_t * 0.5, wall_cy, 0.0)),
                        Vec3::new(wall_t, basin_depth, sd),
                        bowl_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(sw * 0.5 - wall_t * 0.5, wall_cy, 0.0)),
                        Vec3::new(wall_t, basin_depth, sd),
                        bowl_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    // Recessed basin bottom floor + stainless drain strainer
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s - basin_depth, 0.0)),
                        Vec3::new(sw, 0.010, sd),
                        floor_col, def_edge, MatProps::metal(), draw_fill, base_edges,
                    );
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s - basin_depth + 0.008, -sd * 0.14)),
                        Vec3::new(0.072, 0.005, 0.072),
                        [0.24, 0.27, 0.32, 1.0], def_edge, MatProps::metal(), draw_fill, false,
                    );
                    // Chrome gooseneck faucet mounted on rear countertop strip
                    let faucet_z = (-sd * 0.5 - 0.042).max(-hd * S + 0.025);
                    let stem_xf = cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s + 0.13, faucet_z));
                    scene.add_box_ex(stem_xf, Vec3::new(0.024, 0.26, 0.024), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
                    let spout_xf = cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s + 0.255, faucet_z + 0.095));
                    scene.add_box_ex(spout_xf, Vec3::new(0.020, 0.020, 0.20), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
                } else if tb.cutout == ApplianceType::Hob {
                    // Recessed underside chassis inside the opening + flush black glass hob top
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, -0.012, 0.0)),
                        Vec3::new((sw - 0.006).max(0.05), 0.046, (sd - 0.006).max(0.05)),
                        [0.18, 0.20, 0.24, 1.0],
                        def_edge,
                        MatProps::metal(),
                        draw_fill,
                        base_edges,
                    );
                    let hw_m = sw + 0.024;
                    let hd_m = sd + 0.024;
                    scene.add_box_ex(
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, top_s + 0.005, 0.0)),
                        Vec3::new(hw_m, 0.010, hd_m),
                        [0.06, 0.08, 0.11, 1.0],
                        def_edge,
                        MatProps::glossy_dark(),
                        draw_fill,
                        base_edges,
                    );
                    for (bx, bz, bs) in [(-0.24, -0.22, 0.15), (0.24, -0.22, 0.12), (-0.24, 0.22, 0.11), (0.24, 0.22, 0.17)] {
                        let bxf = cut_xf * Mat4::from_translation(Vec3::new(bx * hw_m, top_s + 0.012, bz * hd_m));
                        scene.add_box_ex(bxf, Vec3::new(bs, 0.005, bs), [0.16, 0.18, 0.22, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
                    }
                }
                continue;
            }
        }
        scene.add_box_ex(xf, Vec3::new(tb.w * S, tb.h * S, tb.d * S), slab_col, def_edge, t_mat, draw_fill, base_edges);

        if tb.cutout == ApplianceType::Sink {
            let sw = (tb.w * 0.68 * S).min(0.54);
            let sd = (tb.d * 0.62 * S).min(0.40);
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.004, 0.0)), Vec3::new(sw, 0.010, sd), [0.76, 0.79, 0.83, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.009, 0.0)), Vec3::new(sw - 0.04, 0.006, sd - 0.04), [0.42, 0.45, 0.50, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            let stem_xf = xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.13, -sd * 0.5 - 0.025));
            scene.add_box_ex(stem_xf, Vec3::new(0.024, 0.25, 0.024), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            let spout_xf = xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.255, -sd * 0.5 + 0.065));
            scene.add_box_ex(spout_xf, Vec3::new(0.020, 0.020, 0.19), [0.88, 0.90, 0.94, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
        } else if tb.cutout == ApplianceType::Hob {
            let hw_m = (tb.w * 0.75 * S).min(0.58);
            let hd_m = (tb.d * 0.75 * S).min(0.48);
            scene.add_box_ex(xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 * S + 0.006, 0.0)), Vec3::new(hw_m, 0.012, hd_m), [0.06, 0.08, 0.11, 1.0], def_edge, MatProps::glossy_dark(), draw_fill, base_edges);
            for (bx, bz, bs) in [(-0.24, -0.22, 0.15), (0.24, -0.22, 0.12), (-0.24, 0.22, 0.11), (0.24, 0.22, 0.17)] {
                let bxf = xf * Mat4::from_translation(Vec3::new(bx * hw_m, tb.h * 0.5 * S + 0.014, bz * hd_m));
                scene.add_box_ex(bxf, Vec3::new(bs, 0.005, bs), [0.16, 0.18, 0.22, 1.0], def_edge, MatProps::metal(), draw_fill, base_edges);
            }
        }
    }

    // Custom Solids + 4 legs for Tables (hidden in isolation mode)
    if !is_isolated {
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
    }

    // Auto-Kitchen / Auto-Wardrobe Generator Ghost Preview in 3D (translucent cyan holograms)
    if !is_isolated {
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
    }

    scene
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


pub(super) fn create_gl_paint_callback(
    renderer_opt: Option<Arc<Mutex<GlRenderer>>>,
    scene: GlSceneData,
    pending_shot: Option<PathBuf>,
    shot_out: Arc<Mutex<Option<Result<String, String>>>>,
) -> egui_glow::CallbackFn {
    let scene_arc = Arc::new(scene);
    let saved_prefix = tr("3D Render PNG kaydedildi", "3D Render PNG saved");
    egui_glow::CallbackFn::new(move |info, painter| {
        let gl = painter.gl();
        if let Some(r) = &renderer_opt {
            r.lock().unwrap_or_else(|e| e.into_inner()).paint(gl, &scene_arc);
        } else {
            let r = GlRenderer::new(gl);
            r.paint(gl, &scene_arc);
        }
        if let Some(path) = &pending_shot {
            let vp_px = info.viewport_in_pixels();
            let res = capture_viewport_png(
                gl,
                vp_px.left_px,
                vp_px.from_bottom_px,
                vp_px.width_px,
                vp_px.height_px,
                path,
            )
            .map(|_| {
                format!(
                    "{}: {}",
                    saved_prefix,
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("render.png")
                )
            });
            *shot_out.lock().unwrap_or_else(|e| e.into_inner()) = Some(res);
        }
    })
}
