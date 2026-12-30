use crate::core::cabinet_engine::generate_cabinet_parts;
use crate::core::i18n::tr;
use crate::core::room_engine::*;
use crate::core::types::*;
use crate::ui::app_state::{Selection, WallDisplayMode};
use crate::ui::cad_camera::{screen_to_ray_mat, Ray3D};
use eframe::egui::{Pos2, Rect};
use glam::{Mat4, Vec3};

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

pub(super) fn ray_plane_y(ray: &Ray3D, plane_y_m: f32) -> Option<Vec3> {
    if ray.dir.y.abs() < 1e-5 { return None; }
    let t = (plane_y_m - ray.origin.y) / ray.dir.y;
    if t < 0.0 { return None; }
    Some(ray.origin + ray.dir * t)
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


pub(super) fn is_glass_side_panel_box(b: &Part3DBox, cab_width: f32) -> bool {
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

pub fn pick_3d_with_wall_mode(
    ray: &Ray3D,
    design: &RoomDesign,
    wall_mode: WallDisplayMode,
    isolate_cab_id: Option<&str>,
) -> (Selection, Option<f32>) {
    if let Some(cid) = isolate_cab_id {
        for c in &design.cabinets {
            if c.id == cid {
                let bb = cabinet_pick_aabb(c);
                if let Some(t) = ray_aabb_intersect(ray, &bb) {
                    return (Selection::Cabinet(c.id.clone()), Some(t));
                }
                break;
            }
        }
        return (Selection::None, None);
    }

    let mut best_t = f32::INFINITY;
    let mut best = Selection::None;
    for c in &design.cabinets {
        let bb = cabinet_pick_aabb(c);
        if let Some(t) = ray_aabb_intersect(ray, &bb) {
            if t < best_t {
                best_t = t;
                best = Selection::Cabinet(c.id.clone());
            }
        }
    }
    let (rcx, rcz) = (design.width * 0.5, design.depth * 0.5);
    let is_half = wall_mode == WallDisplayMode::HalfHeight;
    for fx in &design.fixtures {
        if let Some(w) = design.walls.iter().find(|w| w.id == fx.wall_id) {
            if is_half && fx.elevation_mm >= w.height * 0.5 {
                continue;
            }
            let mut fb = wall_fixture_world_box(fx, w, rcx, rcz);
            if is_half {
                let cap_y = w.height * 0.5;
                if fb.aabb.min_y >= cap_y {
                    continue;
                }
                fb.aabb.max_y = fb.aabb.max_y.min(cap_y);
            }
            if let Some(t) = ray_aabb_intersect(ray, &fb.aabb) {
                if t < best_t {
                    best_t = t;
                    best = Selection::Fixture(fx.id.clone());
                }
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
    if wall_mode != WallDisplayMode::Hidden {
        const S: f32 = 0.001;
        for w in &design.walls {
            let eff_h = if is_half { w.height * 0.5 } else { w.height };
            let len = wall_length(w);
            let ang = -(w.y2 - w.y1).atan2(w.x2 - w.x1);
            let xf = Mat4::from_translation(Vec3::new(
                (w.x1 + w.x2) * 0.5 * S,
                eff_h * 0.5 * S,
                (w.y1 + w.y2) * 0.5 * S,
            )) * Mat4::from_rotation_y(ang);
            let half = Vec3::new(
                (len * 0.5 * S).max(0.01),
                (eff_h * 0.5 * S).max(0.01),
                (w.thickness.max(40.0) * 0.5 * S).max(0.01),
            );
            if let Some(t) = ray_obb_intersect(ray, xf, half) {
                let wall_t = if best != Selection::None { t + 0.008 } else { t };
                if wall_t < best_t {
                    best_t = t;
                    best = Selection::Wall(w.id.clone());
                }
            }
        }
    }
    (best, if best_t.is_finite() { Some(best_t) } else { None })
}

#[allow(dead_code)]
pub fn pick_3d_with_t(ray: &Ray3D, design: &RoomDesign) -> (Selection, Option<f32>) {
    pick_3d_with_wall_mode(ray, design, WallDisplayMode::Full, None)
}

#[allow(dead_code)]
pub fn pick_3d(ray: &Ray3D, design: &RoomDesign) -> Selection {
    pick_3d_with_t(ray, design).0
}

