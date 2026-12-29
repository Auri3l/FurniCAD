#![cfg_attr(not(test), allow(dead_code))]

use super::cabinet_engine::generate_cabinet_parts;
use super::room_engine::generate_auto_trim;
use super::types::*;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    #[inline]
    fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
    #[inline]
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
    #[inline]
    fn mul_v(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    #[inline]
    fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    #[inline]
    fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    #[inline]
    fn len_sq(self) -> f32 {
        self.dot(self)
    }
    #[inline]
    fn normalize(self) -> Self {
        let l = self.len_sq().sqrt();
        if l > 1e-7 {
            self.mul(1.0 / l)
        } else {
            Self::new(0.0, 1.0, 0.0)
        }
    }
    #[inline]
    fn min(self, o: Self) -> Self {
        Self::new(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }
    #[inline]
    fn max(self, o: Self) -> Self {
        Self::new(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }
}

#[inline]
fn rot_y_vec(v: Vec3, cos_a: f32, sin_a: f32) -> Vec3 {
    Vec3::new(v.x * cos_a + v.z * sin_a, v.y, -v.x * sin_a + v.z * cos_a)
}

#[derive(Clone, Copy)]
struct RtMaterial {
    albedo: Vec3,
    gloss: f32,      // 0..1 specular/Fresnel reflection strength
    roughness: f32,  // controls specular sharpness
    metallic: f32,
    is_floor: bool,
}

#[derive(Clone, Copy)]
struct SceneBox {
    center: Vec3,
    half: Vec3,
    cos_y: f32,
    sin_y: f32,
    is_rotated: bool,
    aabb_min: Vec3,
    aabb_max: Vec3,
    mat: RtMaterial,
}

impl SceneBox {
    fn new(center: Vec3, size: Vec3, rot_y_rad: f32, mat: RtMaterial) -> Self {
        let half = Vec3::new(
            (size.x * 0.5).max(0.5),
            (size.y * 0.5).max(0.5),
            (size.z * 0.5).max(0.5),
        );
        let is_rotated = rot_y_rad.abs() > 1e-4;
        let (cos_y, sin_y) = if is_rotated {
            (rot_y_rad.cos(), rot_y_rad.sin())
        } else {
            (1.0, 0.0)
        };
        let (ex, ez) = if is_rotated {
            (
                half.x * cos_y.abs() + half.z * sin_y.abs(),
                half.x * sin_y.abs() + half.z * cos_y.abs(),
            )
        } else {
            (half.x, half.z)
        };
        let aabb_min = Vec3::new(center.x - ex, center.y - half.y, center.z - ez);
        let aabb_max = Vec3::new(center.x + ex, center.y + half.y, center.z + ez);
        Self {
            center,
            half,
            cos_y,
            sin_y,
            is_rotated,
            aabb_min,
            aabb_max,
            mat,
        }
    }

    #[inline]
    fn intersect(&self, ro: Vec3, rd: Vec3, t_max: f32) -> Option<(f32, Vec3)> {
        let (lo, ld) = if self.is_rotated {
            let rel = ro.sub(self.center);
            // Inverse Y-rotation (-rot_y): cos(-a)=cos_y, sin(-a)=-sin_y
            (
                rot_y_vec(rel, self.cos_y, -self.sin_y),
                rot_y_vec(rd, self.cos_y, -self.sin_y),
            )
        } else {
            (ro.sub(self.center), rd)
        };

        let mut tmin = 0.001_f32;
        let mut tmax = t_max;
        let mut hit_axis = 0u8;
        let mut hit_sign = 1.0_f32;

        // X slab
        if ld.x.abs() < 1e-7 {
            if lo.x < -self.half.x || lo.x > self.half.x {
                return None;
            }
        } else {
            let inv = 1.0 / ld.x;
            let mut t1 = (-self.half.x - lo.x) * inv;
            let mut t2 = (self.half.x - lo.x) * inv;
            let mut s = -1.0_f32;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                s = 1.0;
            }
            if t1 > tmin {
                tmin = t1;
                hit_axis = 0;
                hit_sign = s;
            }
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        // Y slab
        if ld.y.abs() < 1e-7 {
            if lo.y < -self.half.y || lo.y > self.half.y {
                return None;
            }
        } else {
            let inv = 1.0 / ld.y;
            let mut t1 = (-self.half.y - lo.y) * inv;
            let mut t2 = (self.half.y - lo.y) * inv;
            let mut s = -1.0_f32;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                s = 1.0;
            }
            if t1 > tmin {
                tmin = t1;
                hit_axis = 1;
                hit_sign = s;
            }
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        // Z slab
        if ld.z.abs() < 1e-7 {
            if lo.z < -self.half.z || lo.z > self.half.z {
                return None;
            }
        } else {
            let inv = 1.0 / ld.z;
            let mut t1 = (-self.half.z - lo.z) * inv;
            let mut t2 = (self.half.z - lo.z) * inv;
            let mut s = -1.0_f32;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                s = 1.0;
            }
            if t1 > tmin {
                tmin = t1;
                hit_axis = 2;
                hit_sign = s;
            }
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        let local_n = match hit_axis {
            0 => Vec3::new(hit_sign, 0.0, 0.0),
            1 => Vec3::new(0.0, hit_sign, 0.0),
            _ => Vec3::new(0.0, 0.0, hit_sign),
        };
        let world_n = if self.is_rotated {
            rot_y_vec(local_n, self.cos_y, self.sin_y)
        } else {
            local_n
        };
        Some((tmin, world_n))
    }
}

#[inline]
fn hit_aabb_fast(bmin: Vec3, bmax: Vec3, ro: Vec3, inv_rd: Vec3, t_max: f32) -> bool {
    let tx1 = (bmin.x - ro.x) * inv_rd.x;
    let tx2 = (bmax.x - ro.x) * inv_rd.x;
    let mut tmin = tx1.min(tx2);
    let mut tmax = tx1.max(tx2);

    let ty1 = (bmin.y - ro.y) * inv_rd.y;
    let ty2 = (bmax.y - ro.y) * inv_rd.y;
    tmin = tmin.max(ty1.min(ty2));
    tmax = tmax.min(ty1.max(ty2));

    let tz1 = (bmin.z - ro.z) * inv_rd.z;
    let tz2 = (bmax.z - ro.z) * inv_rd.z;
    tmin = tmin.max(tz1.min(tz2));
    tmax = tmax.min(tz1.max(tz2));

    tmax >= tmin.max(0.001) && tmin <= t_max
}

struct BvhNode {
    bmin: Vec3,
    bmax: Vec3,
    left: usize,
    right: usize,
    start: usize,
    count: usize,
}

struct SceneBvh {
    boxes: Vec<SceneBox>,
    nodes: Vec<BvhNode>,
}

impl SceneBvh {
    fn build(mut boxes: Vec<SceneBox>) -> Self {
        let mut nodes = Vec::with_capacity(boxes.len() * 2 + 1);
        if !boxes.is_empty() {
            let n = boxes.len();
            Self::build_node(&mut boxes, &mut nodes, 0, n);
        }
        Self { boxes, nodes }
    }

    fn build_node(
        boxes: &mut [SceneBox],
        nodes: &mut Vec<BvhNode>,
        start: usize,
        count: usize,
    ) -> usize {
        let mut bmin = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
        let mut bmax = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
        for b in &boxes[start..start + count] {
            bmin = bmin.min(b.aabb_min);
            bmax = bmax.max(b.aabb_max);
        }
        let node_idx = nodes.len();
        nodes.push(BvhNode {
            bmin,
            bmax,
            left: 0,
            right: 0,
            start,
            count,
        });
        if count <= 4 {
            return node_idx;
        }
        let ext = bmax.sub(bmin);
        let axis = if ext.x >= ext.y && ext.x >= ext.z {
            0
        } else if ext.y >= ext.z {
            1
        } else {
            2
        };
        let slice = &mut boxes[start..start + count];
        slice.sort_by(|a, b| {
            let ca = match axis {
                0 => a.center.x,
                1 => a.center.y,
                _ => a.center.z,
            };
            let cb = match axis {
                0 => b.center.x,
                1 => b.center.y,
                _ => b.center.z,
            };
            ca.total_cmp(&cb)
        });
        let mid = count / 2;
        let left = Self::build_node(boxes, nodes, start, mid);
        let right = Self::build_node(boxes, nodes, start + mid, count - mid);
        nodes[node_idx].left = left;
        nodes[node_idx].right = right;
        nodes[node_idx].count = 0;
        node_idx
    }

    fn intersect(&self, ro: Vec3, rd: Vec3, max_t: f32) -> Option<(f32, Vec3, RtMaterial)> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv_rd = Vec3::new(
            if rd.x.abs() > 1e-8 { 1.0 / rd.x } else { 1e12 },
            if rd.y.abs() > 1e-8 { 1.0 / rd.y } else { 1e12 },
            if rd.z.abs() > 1e-8 { 1.0 / rd.z } else { 1e12 },
        );
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;

        let mut best_t = max_t;
        let mut best_n = Vec3::new(0.0, 1.0, 0.0);
        let mut best_mat: Option<RtMaterial> = None;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !hit_aabb_fast(node.bmin, node.bmax, ro, inv_rd, best_t) {
                continue;
            }
            if node.count > 0 {
                for b in &self.boxes[node.start..node.start + node.count] {
                    if let Some((t, n)) = b.intersect(ro, rd, best_t) {
                        if t < best_t {
                            best_t = t;
                            best_n = n;
                            best_mat = Some(b.mat);
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        best_mat.map(|m| (best_t, best_n, m))
    }

    fn occluded(&self, ro: Vec3, rd: Vec3, max_t: f32) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv_rd = Vec3::new(
            if rd.x.abs() > 1e-8 { 1.0 / rd.x } else { 1e12 },
            if rd.y.abs() > 1e-8 { 1.0 / rd.y } else { 1e12 },
            if rd.z.abs() > 1e-8 { 1.0 / rd.z } else { 1e12 },
        );
        let mut stack = [0usize; 64];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let node = &self.nodes[stack[sp]];
            if !hit_aabb_fast(node.bmin, node.bmax, ro, inv_rd, max_t) {
                continue;
            }
            if node.count > 0 {
                for b in &self.boxes[node.start..node.start + node.count] {
                    if b.intersect(ro, rd, max_t).is_some() {
                        return true;
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left;
                stack[sp + 1] = node.right;
                sp += 2;
            }
        }
        false
    }
}

fn srgb_to_lin(c: u8) -> f32 {
    (c as f32 / 255.0).powf(2.2)
}

fn resolve_rt_material(
    mats: &[MaterialItem],
    snaps: &HashMap<String, MaterialSnapshot>,
    mat_id: &str,
    role: Part3DRole,
) -> RtMaterial {
    match role {
        Part3DRole::Glass | Part3DRole::GlassShelf => {
            return RtMaterial {
                albedo: Vec3::new(0.45, 0.68, 0.78),
                gloss: 0.55,
                roughness: 0.08,
                metallic: 0.1,
                is_floor: false,
            };
        }
        Part3DRole::Rod | Part3DRole::HoodDuct => {
            return RtMaterial {
                albedo: Vec3::new(0.75, 0.78, 0.82),
                gloss: 0.50,
                roughness: 0.18,
                metallic: 0.85,
                is_floor: false,
            };
        }
        Part3DRole::Appliance => {
            let dark = mat_id == "app_dark" || mat_id == "hood_black";
            let c = if dark { 0.05 } else { 0.45 };
            return RtMaterial {
                albedo: Vec3::new(c, c * 1.02, c * 1.06),
                gloss: 0.38,
                roughness: 0.22,
                metallic: 0.65,
                is_floor: false,
            };
        }
        _ => {}
    }

    let rgba = if let Some(m) = mats.iter().find(|x| x.id == mat_id) {
        m.color
    } else if let Some(s) = snaps.get(mat_id) {
        s.color
    } else if mat_id == "metal_chrome" || mat_id == "gola_alu" {
        [192, 198, 206, 255]
    } else if mat_id == "leg_black" {
        [40, 44, 50, 255]
    } else {
        [224, 226, 230, 255]
    };

    let is_glossy_front = matches!(
        role,
        Part3DRole::Door | Part3DRole::Drawer | Part3DRole::EndPanel | Part3DRole::HoodFascia
    );
    RtMaterial {
        albedo: Vec3::new(srgb_to_lin(rgba[0]), srgb_to_lin(rgba[1]), srgb_to_lin(rgba[2])),
        gloss: if is_glossy_front { 0.28 } else { 0.06 },
        roughness: if is_glossy_front { 0.24 } else { 0.65 },
        metallic: 0.02,
        is_floor: false,
    }
}

fn sky_color(rd: Vec3) -> Vec3 {
    let t = (rd.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let horizon = Vec3::new(0.86, 0.88, 0.92);
    let zenith = Vec3::new(0.55, 0.68, 0.86);
    horizon.mul(1.0 - t).add(zenith.mul(t))
}

#[inline]
fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

fn shade_hit(
    scene: &SceneBvh,
    ro: Vec3,
    rd: Vec3,
    t: f32,
    n: Vec3,
    mat: RtMaterial,
    key_dir: Vec3,
    depth: u8,
) -> Vec3 {
    let p = ro.add(rd.mul(t));
    let mut albedo = mat.albedo;
    if mat.is_floor {
        // Subtle architectural studio plank/tile grid on floor
        let gx = ((p.x / 600.0).floor() as i32) & 1;
        let gz = ((p.z / 600.0).floor() as i32) & 1;
        let tile_mod = if (gx ^ gz) == 0 { 1.0 } else { 0.94 };
        albedo = albedo.mul(tile_mod);
    }

    let n = if n.dot(rd) > 0.0 { n.mul(-1.0) } else { n };
    let v = rd.mul(-1.0);

    // Key studio directional light with true BVH shadow ray
    let shadow_origin = p.add(n.mul(1.5));
    let n_dot_l = n.dot(key_dir).max(0.0);
    let in_shadow = if n_dot_l > 0.0 {
        scene.occluded(shadow_origin, key_dir, 18000.0)
    } else {
        true
    };
    let key_vis = if in_shadow { 0.14 } else { 1.0 };
    let key_col = Vec3::new(1.05, 0.98, 0.90);

    // Secondary soft cool fill light (from opposite side)
    let fill_dir = Vec3::new(-0.55, 0.65, 0.52).normalize();
    let fill_ndotl = n.dot(fill_dir).max(0.0);
    let fill_col = Vec3::new(0.28, 0.34, 0.42);

    // Hemisphere Sky-Ground GI + subtle floor/corner AO
    let hemi = (n.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let sky_amb = Vec3::new(0.32, 0.36, 0.42);
    let gnd_amb = Vec3::new(0.18, 0.16, 0.14);
    let mut ao = 1.0_f32;
    if p.y < 140.0 && !mat.is_floor {
        ao = 0.72 + 0.28 * (p.y / 140.0).clamp(0.0, 1.0);
    }
    let ambient = gnd_amb.mul(1.0 - hemi).add(sky_amb.mul(hemi)).mul(ao);

    let diffuse = albedo.mul_v(
        ambient
            .add(key_col.mul(n_dot_l * key_vis * 0.92))
            .add(fill_col.mul(fill_ndotl * 0.45)),
    );

    // Blinn-Phong specular highlight
    let h_vec = key_dir.add(v).normalize();
    let spec_pow = (2.0 / (mat.roughness * mat.roughness + 0.02)).clamp(8.0, 160.0);
    let spec_term = n.dot(h_vec).max(0.0).powf(spec_pow) * key_vis * (0.15 + mat.gloss * 0.85);
    let spec_col = Vec3::new(1.0, 0.98, 0.95)
        .mul(1.0 - mat.metallic)
        .add(albedo.mul(mat.metallic))
        .mul(spec_term);

    let mut color = diffuse.add(spec_col);

    // Glossy Fresnel 1-bounce reflection on doors, countertops, glass & appliances
    if depth == 0 && mat.gloss > 0.12 {
        let cos_theta = v.dot(n).clamp(0.0, 1.0);
        let f0 = 0.04 + mat.gloss * 0.35;
        let fresnel = f0 + (1.0 - f0) * (1.0 - cos_theta).powi(5);
        let refl_strength = (fresnel * mat.gloss * 1.4).clamp(0.0, 0.65);
        if refl_strength > 0.03 {
            let refl_dir = rd.sub(n.mul(2.0 * rd.dot(n))).normalize();
            let refl_col = if let Some((rt, rn, rmat)) = scene.intersect(shadow_origin, refl_dir, 14000.0) {
                shade_hit(scene, shadow_origin, refl_dir, rt, rn, rmat, key_dir, 1)
            } else {
                sky_color(refl_dir)
            };
            color = color.mul(1.0 - refl_strength).add(refl_col.mul(refl_strength));
        }
    }

    color
}

/// Pure-Rust offline software studio raytracer producing a PNG image of the 3D room,
/// walls, countertops, and every cabinet's `Part3DBox` with BVH-accelerated raytraced shadows,
/// sky-ground GI, glossy Fresnel reflections, and ACES filmic tone mapping.
pub fn render_studio_raytrace_png(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    width: u32,
    height: u32,
    samples: u32,
) -> Result<Vec<u8>, String> {
    let w = width.clamp(16, 2048);
    let h = height.clamp(16, 2048);
    let spp = samples.clamp(1, 16);

    let mut boxes: Vec<SceneBox> = Vec::with_capacity(256);

    let room_w = design.width.max(3000.0);
    let room_d = design.depth.max(2600.0);
    let room_h = design.height.max(2500.0);

    // 1. Studio Floor
    let floor_mat = RtMaterial {
        albedo: Vec3::new(0.56, 0.50, 0.43),
        gloss: 0.14,
        roughness: 0.42,
        metallic: 0.0,
        is_floor: true,
    };
    boxes.push(SceneBox::new(
        Vec3::new(room_w * 0.5, -15.0, room_d * 0.5),
        Vec3::new(room_w + 3000.0, 30.0, room_d + 3000.0),
        0.0,
        floor_mat,
    ));

    // 2. Room Walls & Structures
    let wall_mat = RtMaterial {
        albedo: Vec3::new(0.76, 0.77, 0.79),
        gloss: 0.04,
        roughness: 0.85,
        metallic: 0.0,
        is_floor: false,
    };
    for wall in &design.walls {
        let dx = wall.x2 - wall.x1;
        let dz = wall.y2 - wall.y1;
        let len = dx.hypot(dz);
        if len < 1.0 {
            continue;
        }
        let cx = (wall.x1 + wall.x2) * 0.5;
        let cz = (wall.y1 + wall.y2) * 0.5;
        let wh = wall.height.max(200.0);
        let wt = wall.thickness.max(40.0);
        let rot = (-dz).atan2(dx);
        boxes.push(SceneBox::new(
            Vec3::new(cx, wh * 0.5, cz),
            Vec3::new(len, wh, wt),
            rot,
            wall_mat,
        ));
    }
    for st in &design.structures {
        boxes.push(SceneBox::new(
            Vec3::new(st.x + st.width * 0.5, st.y + st.height * 0.5, st.z + st.depth * 0.5),
            Vec3::new(st.width, st.height, st.depth),
            0.0,
            wall_mat,
        ));
    }

    // 3. Auto-Trim (Countertops, Backsplashes, Continuous Plinths, Cornices)
    let trim = generate_auto_trim(design);
    for tb in &trim.boxes {
        let is_ct = tb.kind == 0 || tb.kind == 1;
        let t_mat = RtMaterial {
            albedo: Vec3::new(
                srgb_to_lin(tb.color[0]),
                srgb_to_lin(tb.color[1]),
                srgb_to_lin(tb.color[2]),
            ),
            gloss: if is_ct { 0.36 } else { 0.12 },
            roughness: if is_ct { 0.18 } else { 0.55 },
            metallic: 0.03,
            is_floor: false,
        };
        let rad = tb.rotation_y.to_radians();
        let (c, s) = (rad.cos(), rad.sin());
        let rc = rot_y_vec(Vec3::new(tb.cx, tb.cy, tb.cz), c, s);
        boxes.push(SceneBox::new(
            Vec3::new(rc.x + tb.x, rc.y, rc.z + tb.z),
            Vec3::new(tb.w, tb.h, tb.d),
            rad,
            t_mat,
        ));
    }

    // 4. Every Cabinet's 3D Boxes
    let mut focus_min = Vec3::new(f32::MAX, f32::MAX, f32::MAX);
    let mut focus_max = Vec3::new(f32::MIN, f32::MIN, f32::MIN);
    let mut has_cabs = false;

    for (idx, cab) in design.cabinets.iter().enumerate() {
        let (_parts, _hwr, part_boxes, _notches) =
            generate_cabinet_parts(cab, mats, hw, idx, Some(design));
        let cab_rad = cab.rotation_y.to_radians();
        let (cc, cs) = (cab_rad.cos(), cab_rad.sin());
        for bx in &part_boxes {
            let mat = resolve_rt_material(mats, &design.material_snapshots, &bx.material_id, bx.role);
            let local_c = Vec3::new(bx.cx, bx.cy, bx.cz);
            let rotated = rot_y_vec(local_c, cc, cs);
            let world_c = Vec3::new(rotated.x + cab.x, rotated.y + cab.y, rotated.z + cab.z);
            let total_rot = cab_rad + bx.rot_y_deg.to_radians();
            let sb = SceneBox::new(world_c, Vec3::new(bx.w, bx.h, bx.d), total_rot, mat);
            focus_min = focus_min.min(sb.aabb_min);
            focus_max = focus_max.max(sb.aabb_max);
            has_cabs = true;
            boxes.push(sb);
        }
    }

    let scene = SceneBvh::build(boxes);

    // Studio camera framed smoothly on the cabinets (or room center if empty)
    let target = if has_cabs {
        Vec3::new(
            (focus_min.x + focus_max.x) * 0.5,
            ((focus_min.y + focus_max.y) * 0.45).clamp(700.0, 1450.0),
            (focus_min.z + focus_max.z) * 0.5,
        )
    } else {
        Vec3::new(room_w * 0.5, room_h * 0.42, room_d * 0.35)
    };
    let span = if has_cabs {
        (focus_max.x - focus_min.x).max(focus_max.z - focus_min.z).max(2200.0)
    } else {
        room_w.max(room_d)
    };
    let cam_pos = Vec3::new(
        target.x + span * 0.42,
        (target.y + span * 0.24).clamp(1450.0, 2250.0),
        target.z + span * 0.92,
    );

    let forward = target.sub(cam_pos).normalize();
    let world_up = Vec3::new(0.0, 1.0, 0.0);
    let right = forward.cross(world_up).normalize();
    let up = right.cross(forward).normalize();

    let fov_rad = 46.0_f32.to_radians();
    let half_h = (fov_rad * 0.5).tan();
    let aspect = w as f32 / h as f32;
    let half_w = half_h * aspect;

    let base_key_dir = Vec3::new(0.45, 0.78, 0.44).normalize();
    let mut rgb = vec![0u8; (w as usize) * (h as usize) * 3];

    for py in 0..h {
        let v_base = 1.0 - 2.0 * ((py as f32 + 0.5) / h as f32);
        for px in 0..w {
            let u_base = 2.0 * ((px as f32 + 0.5) / w as f32) - 1.0;
            let mut accum = Vec3::new(0.0, 0.0, 0.0);

            for s in 0..spp {
                let (du, dv, key_dir) = if spp == 1 {
                    (0.0, 0.0, base_key_dir)
                } else {
                    let seed = (py * 73856093) ^ (px * 19349663) ^ (s * 83492791);
                    let jx = (hash_u32(seed) - 0.5) * (2.0 / w as f32);
                    let jy = (hash_u32(seed.wrapping_add(17)) - 0.5) * (2.0 / h as f32);
                    // Subtle area-light jitter for soft penumbra shadows
                    let lx = (hash_u32(seed.wrapping_add(31)) - 0.5) * 0.08;
                    let lz = (hash_u32(seed.wrapping_add(53)) - 0.5) * 0.08;
                    (
                        jx,
                        jy,
                        Vec3::new(base_key_dir.x + lx, base_key_dir.y, base_key_dir.z + lz).normalize(),
                    )
                };

                let rd = forward
                    .add(right.mul((u_base + du) * half_w))
                    .add(up.mul((v_base + dv) * half_h))
                    .normalize();

                let sample_col = if let Some((t, n, mat)) = scene.intersect(cam_pos, rd, 25000.0) {
                    shade_hit(&scene, cam_pos, rd, t, n, mat, key_dir, 0)
                } else {
                    sky_color(rd)
                };
                accum = accum.add(sample_col);
            }

            let c = accum.mul(1.0 / spp as f32);
            // ACES-inspired filmic tone mapping + gamma 2.2 encoding
            let tonemap = |x: f32| -> u8 {
                let v = x.max(0.0);
                let mapped = (v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14);
                let gamma = mapped.clamp(0.0, 1.0).powf(1.0 / 2.2);
                (gamma * 255.0).round() as u8
            };
            let idx = ((py as usize) * (w as usize) + (px as usize)) * 3;
            rgb[idx] = tonemap(c.x);
            rgb[idx + 1] = tonemap(c.y);
            rgb[idx + 2] = tonemap(c.z);
        }
    }

    let mut png_bytes: Vec<u8> = Vec::with_capacity((w as usize) * (h as usize) / 2);
    {
        let mut enc = png::Encoder::new(&mut png_bytes, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc
            .write_header()
            .map_err(|e| format!("PNG header write failed: {}", e))?;
        writer
            .write_image_data(&rgb)
            .map_err(|e| format!("PNG pixel encode failed: {}", e))?;
    }
    Ok(png_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::gen_id;
    use crate::db::database::AppDatabase;

    #[test]
    fn test_render_studio_raytrace_png_valid_magic_and_non_flat_image() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_rt_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");
        let design = &db.projects[0].design;

        let png = render_studio_raytrace_png(design, &db.materials, &db.hardware, 160, 90, 1)
            .expect("studio raytrace must succeed");

        // Valid PNG signature + IHDR chunk
        assert!(png.len() > 256, "PNG must contain real image payload");
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");

        // Decode back via png crate to verify dimensions & visual variety (not solid color)
        let decoder = png::Decoder::new(std::io::Cursor::new(&png));
        let mut reader = decoder.read_info().expect("decode png header");
        let info = reader.info();
        assert_eq!(info.width, 160);
        assert_eq!(info.height, 90);
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let out_info = reader.next_frame(&mut buf).expect("decode png frame");
        let pixels = &buf[..out_info.buffer_size()];
        let min_b = *pixels.iter().min().unwrap();
        let max_b = *pixels.iter().max().unwrap();
        assert!(
            max_b - min_b > 40,
            "raytraced image must have lighting/shading contrast (min={}, max={})",
            min_b,
            max_b
        );

        let _ = std::fs::remove_file(&tmp_db);
    }
}
