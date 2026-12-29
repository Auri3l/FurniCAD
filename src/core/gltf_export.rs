#![cfg_attr(not(test), allow(dead_code))]

use super::cabinet_engine::generate_cabinet_parts;
use super::room_engine::{compute_room_floor_polygon, generate_auto_trim};
use super::types::*;
use serde_json::{json, Value};
use std::collections::HashMap;

const MM_TO_M: f32 = 0.001;

fn srgb_u8_to_linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i];
        let b1 = if i + 1 < data.len() { data[i + 1] } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] } else { 0 };
        let n = ((b0 as u32) << 16) | ((b1 as u32) << 8) | (b2 as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if i + 1 < data.len() {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < data.len() {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

fn rot_y_point(p: [f32; 3], rad: f32) -> [f32; 3] {
    if rad.abs() < 1e-6 {
        return p;
    }
    let c = rad.cos();
    let s = rad.sin();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-7 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / l, v[1] / l, v[2] / l]
    }
}

/// Simple ear-clipping 2D polygon triangulator returning triangle index triples into `pts`.
fn triangulate_poly_2d(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    // Determine winding (signed area)
    let mut area = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area += a[0] * b[1] - b[0] * a[1];
    }
    let ccw = area >= 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);

    let cross2 = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| -> f32 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let pt_in_tri = |p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]| -> bool {
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        if ccw {
            c1 >= -1e-4 && c2 >= -1e-4 && c3 >= -1e-4
        } else {
            c1 <= 1e-4 && c2 <= 1e-4 && c3 <= 1e-4
        }
    };

    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n + 16 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let i0 = idx[(i + m - 1) % m];
            let i1 = idx[i];
            let i2 = idx[(i + 1) % m];
            let cr = cross2(pts[i0], pts[i1], pts[i2]);
            let is_convex = if ccw { cr > 1e-5 } else { cr < -1e-5 };
            if !is_convex {
                continue;
            }
            let mut has_inside = false;
            for &k in &idx {
                if k == i0 || k == i1 || k == i2 {
                    continue;
                }
                if pt_in_tri(pts[k], pts[i0], pts[i1], pts[i2]) {
                    has_inside = true;
                    break;
                }
            }
            if !has_inside {
                tris.push([i0, i1, i2]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    } else if tris.is_empty() {
        for i in 1..(n - 1) {
            tris.push([0, i, i + 1]);
        }
    }
    tris
}

#[derive(Default)]
struct MeshGeom {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl MeshGeom {
    fn push_tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], n: [f32; 3]) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&[a, b, c]);
        self.normals.extend_from_slice(&[n, n, n]);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    fn push_quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
        let n = normalize3(cross3(sub3(b, a), sub3(c, a)));
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&[a, b, c, d]);
        self.normals.extend_from_slice(&[n, n, n, n]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn add_oriented_box(
        &mut self,
        w: f32,
        h: f32,
        d: f32,
        center: [f32; 3],
        rot_y_rad: f32,
    ) {
        let hx = w * 0.5;
        let hy = h * 0.5;
        let hz = d * 0.5;
        let local = [
            [-hx, -hy, -hz],
            [hx, -hy, -hz],
            [hx, hy, -hz],
            [-hx, hy, -hz],
            [-hx, -hy, hz],
            [hx, -hy, hz],
            [hx, hy, hz],
            [-hx, hy, hz],
        ];
        let v: Vec<[f32; 3]> = local
            .iter()
            .map(|&p| {
                let r = rot_y_point(p, rot_y_rad);
                [r[0] + center[0], r[1] + center[1], r[2] + center[2]]
            })
            .collect();
        // Outward-facing CCW quads for glTF right-handed Y-up
        self.push_quad(v[4], v[5], v[6], v[7]); // +Z front
        self.push_quad(v[1], v[0], v[3], v[2]); // -Z back
        self.push_quad(v[5], v[1], v[2], v[6]); // +X right
        self.push_quad(v[0], v[4], v[7], v[3]); // -X left
        self.push_quad(v[7], v[6], v[2], v[3]); // +Y top
        self.push_quad(v[0], v[1], v[5], v[4]); // -Y bottom
    }

    fn add_prism_y(
        &mut self,
        pts_xz: &[[f32; 2]],
        y_top: f32,
        thickness: f32,
        origin: [f32; 3],
        rot_y_rad: f32,
    ) {
        if pts_xz.len() < 3 {
            return;
        }
        let y_bot = y_top - thickness;
        let xform = |x: f32, y: f32, z: f32| -> [f32; 3] {
            let r = rot_y_point([x, y, z], rot_y_rad);
            [r[0] + origin[0], r[1] + origin[1], r[2] + origin[2]]
        };
        let tris = triangulate_poly_2d(pts_xz);
        for [i0, i1, i2] in &tris {
            let a = xform(pts_xz[*i0][0], y_top, pts_xz[*i0][1]);
            let b = xform(pts_xz[*i1][0], y_top, pts_xz[*i1][1]);
            let c = xform(pts_xz[*i2][0], y_top, pts_xz[*i2][1]);
            // Ensure +Y normal for top face
            let n = normalize3(cross3(sub3(b, a), sub3(c, a)));
            if n[1] >= 0.0 {
                self.push_tri(a, b, c, [0.0, 1.0, 0.0]);
            } else {
                self.push_tri(a, c, b, [0.0, 1.0, 0.0]);
            }

            let ab = xform(pts_xz[*i0][0], y_bot, pts_xz[*i0][1]);
            let bb = xform(pts_xz[*i1][0], y_bot, pts_xz[*i1][1]);
            let cb = xform(pts_xz[*i2][0], y_bot, pts_xz[*i2][1]);
            let nb = normalize3(cross3(sub3(bb, ab), sub3(cb, ab)));
            if nb[1] <= 0.0 {
                self.push_tri(ab, bb, cb, [0.0, -1.0, 0.0]);
            } else {
                self.push_tri(ab, cb, bb, [0.0, -1.0, 0.0]);
            }
        }
        let n_pts = pts_xz.len();
        for i in 0..n_pts {
            let j = (i + 1) % n_pts;
            let t0 = xform(pts_xz[i][0], y_top, pts_xz[i][1]);
            let t1 = xform(pts_xz[j][0], y_top, pts_xz[j][1]);
            let b1 = xform(pts_xz[j][0], y_bot, pts_xz[j][1]);
            let b0 = xform(pts_xz[i][0], y_bot, pts_xz[i][1]);
            self.push_quad(t0, t1, b1, b0);
        }
    }
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct MatKey {
    rgba: [u8; 4],
    metal_q: u8,
    rough_q: u8,
    blend: bool,
}

struct GltfBuilder {
    bin: Vec<u8>,
    buffer_views: Vec<Value>,
    accessors: Vec<Value>,
    materials: Vec<Value>,
    mat_map: HashMap<MatKey, usize>,
    meshes: Vec<Value>,
    nodes: Vec<Value>,
    root_nodes: Vec<usize>,
}

impl GltfBuilder {
    fn new() -> Self {
        Self {
            bin: Vec::new(),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
            materials: Vec::new(),
            mat_map: HashMap::new(),
            meshes: Vec::new(),
            nodes: Vec::new(),
            root_nodes: Vec::new(),
        }
    }

    fn pad4(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
    }

    fn get_or_add_material(
        &mut self,
        name: &str,
        rgba: [u8; 4],
        metallic: f32,
        roughness: f32,
        blend: bool,
    ) -> usize {
        let key = MatKey {
            rgba,
            metal_q: (metallic.clamp(0.0, 1.0) * 100.0).round() as u8,
            rough_q: (roughness.clamp(0.0, 1.0) * 100.0).round() as u8,
            blend,
        };
        if let Some(&idx) = self.mat_map.get(&key) {
            return idx;
        }
        let idx = self.materials.len();
        let base_color = [
            srgb_u8_to_linear(rgba[0]),
            srgb_u8_to_linear(rgba[1]),
            srgb_u8_to_linear(rgba[2]),
            rgba[3] as f32 / 255.0,
        ];
        let mut mat = json!({
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorFactor": base_color,
                "metallicFactor": metallic.clamp(0.0, 1.0),
                "roughnessFactor": roughness.clamp(0.0, 1.0)
            },
            "doubleSided": true
        });
        if blend {
            mat["alphaMode"] = json!("BLEND");
        }
        self.materials.push(mat);
        self.mat_map.insert(key, idx);
        idx
    }

    fn push_primitive(&mut self, geom: &MeshGeom, mat_idx: usize) -> Option<Value> {
        if geom.indices.is_empty() || geom.positions.is_empty() {
            return None;
        }

        // 1. Indices (SCALAR UNSIGNED_INT = 5125)
        self.pad4();
        let idx_offset = self.bin.len();
        for &ix in &geom.indices {
            self.bin.extend_from_slice(&ix.to_le_bytes());
        }
        let idx_len = self.bin.len() - idx_offset;
        let idx_bv = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": idx_offset,
            "byteLength": idx_len,
            "target": 34963
        }));
        let idx_acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": idx_bv,
            "componentType": 5125,
            "count": geom.indices.len(),
            "type": "SCALAR"
        }));

        // 2. Positions (VEC3 FLOAT = 5126, with exact min/max)
        self.pad4();
        let pos_offset = self.bin.len();
        let mut min_p = [f32::MAX; 3];
        let mut max_p = [f32::MIN; 3];
        for p in &geom.positions {
            for k in 0..3 {
                min_p[k] = min_p[k].min(p[k]);
                max_p[k] = max_p[k].max(p[k]);
                self.bin.extend_from_slice(&p[k].to_le_bytes());
            }
        }
        let pos_len = self.bin.len() - pos_offset;
        let pos_bv = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": pos_offset,
            "byteLength": pos_len,
            "target": 34962
        }));
        let pos_acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": pos_bv,
            "componentType": 5126,
            "count": geom.positions.len(),
            "type": "VEC3",
            "min": min_p,
            "max": max_p
        }));

        // 3. Normals (VEC3 FLOAT = 5126)
        self.pad4();
        let nrm_offset = self.bin.len();
        for n in &geom.normals {
            for k in 0..3 {
                self.bin.extend_from_slice(&n[k].to_le_bytes());
            }
        }
        let nrm_len = self.bin.len() - nrm_offset;
        let nrm_bv = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": nrm_offset,
            "byteLength": nrm_len,
            "target": 34962
        }));
        let nrm_acc = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": nrm_bv,
            "componentType": 5126,
            "count": geom.normals.len(),
            "type": "VEC3"
        }));

        Some(json!({
            "attributes": {
                "POSITION": pos_acc,
                "NORMAL": nrm_acc
            },
            "indices": idx_acc,
            "material": mat_idx
        }))
    }

    fn add_mesh_node(
        &mut self,
        name: &str,
        primitives: Vec<Value>,
        translation: Option<[f32; 3]>,
        rot_y_deg: Option<f32>,
    ) {
        if primitives.is_empty() {
            return;
        }
        let mesh_idx = self.meshes.len();
        self.meshes.push(json!({
            "name": name,
            "primitives": primitives
        }));
        let mut node = json!({
            "name": name,
            "mesh": mesh_idx
        });
        if let Some(t) = translation {
            node["translation"] = json!(t);
        }
        if let Some(deg) = rot_y_deg {
            if deg.abs() > 1e-4 {
                let half = deg.to_radians() * 0.5;
                node["rotation"] = json!([0.0, half.sin(), 0.0, half.cos()]);
            }
        }
        let node_idx = self.nodes.len();
        self.nodes.push(node);
        self.root_nodes.push(node_idx);
    }

    fn finish_json(self) -> String {
        let byte_len = self.bin.len();
        let b64 = base64_encode(&self.bin);
        let uri = format!("data:application/octet-stream;base64,{}", b64);
        let doc = json!({
            "asset": {
                "version": "2.0",
                "generator": "FurniCAD AtolyeCAD v4.0"
            },
            "scene": 0,
            "scenes": [
                {
                    "name": "RoomScene",
                    "nodes": self.root_nodes
                }
            ],
            "nodes": self.nodes,
            "meshes": self.meshes,
            "materials": self.materials,
            "accessors": self.accessors,
            "bufferViews": self.buffer_views,
            "buffers": [
                {
                    "uri": uri,
                    "byteLength": byte_len
                }
            ]
        });
        serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
    }
}

fn gltf_material_spec(
    mats: &[MaterialItem],
    snapshots: &HashMap<String, MaterialSnapshot>,
    mat_id: &str,
    role: Part3DRole,
) -> (String, [u8; 4], f32, f32, bool) {
    match role {
        Part3DRole::Glass => {
            return ("Glass_Clear".into(), [164, 212, 246, 105], 0.05, 0.08, true);
        }
        Part3DRole::GlassShelf => {
            if mat_id == "glass_smoked" || mat_id == "mat_cam_fume_6" {
                return ("Glass_Smoked".into(), [70, 84, 102, 130], 0.05, 0.10, true);
            }
            return ("Glass_Clear".into(), [158, 218, 248, 100], 0.05, 0.08, true);
        }
        Part3DRole::Rod | Part3DRole::HoodDuct => {
            return ("Metal_Chrome".into(), [192, 198, 206, 255], 0.85, 0.25, false);
        }
        Part3DRole::Appliance => {
            let col = if mat_id == "app_dark" || mat_id == "hood_black" {
                [42, 46, 54, 255]
            } else {
                [178, 184, 192, 255]
            };
            return (format!("Appliance_{}", mat_id), col, 0.65, 0.30, false);
        }
        _ => {}
    }
    match mat_id {
        "metal_chrome" | "gola_alu" => ("Metal_Alu".into(), [192, 198, 206, 255], 0.85, 0.25, false),
        "leg_black" => ("Leg_MatteBlack".into(), [40, 44, 50, 255], 0.45, 0.50, false),
        "leg_brass" => ("Leg_Brass".into(), [198, 162, 78, 255], 0.85, 0.28, false),
        "leg_wood" => ("Leg_Wood".into(), [166, 122, 74, 255], 0.02, 0.65, false),
        "led_warm" => ("LED_Strip".into(), [255, 236, 178, 255], 0.0, 0.20, false),
        _ => {
            if let Some(m) = mats.iter().find(|x| x.id == mat_id) {
                (m.name.clone(), m.color, 0.02, 0.62, false)
            } else if let Some(s) = snapshots.get(mat_id) {
                (s.name.clone(), s.color, 0.02, 0.62, false)
            } else {
                ("Panel_Default".into(), [226, 228, 232, 255], 0.02, 0.65, false)
            }
        }
    }
}

/// Exports the full 3D room (floor polygon, walls, structures, countertops/trim, and every cabinet
/// part) into a standards-compliant glTF 2.0 JSON document with an embedded base64 binary buffer.
pub fn export_room_gltf(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> String {
    let mut b = GltfBuilder::new();

    // 1. Room Floor
    let floor_pts: Vec<[f32; 2]> = {
        let poly = compute_room_floor_polygon(design);
        if poly.len() >= 3 {
            poly.into_iter().map(|p| [p.x * MM_TO_M, p.y * MM_TO_M]).collect()
        } else {
            let w = design.width.max(2400.0) * MM_TO_M;
            let d = design.depth.max(2200.0) * MM_TO_M;
            vec![[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]]
        }
    };
    let mut floor_geom = MeshGeom::default();
    floor_geom.add_prism_y(&floor_pts, 0.0, 0.02, [0.0, 0.0, 0.0], 0.0);
    let floor_mat = b.get_or_add_material("Room_Floor", [210, 202, 190, 255], 0.0, 0.85, false);
    if let Some(p) = b.push_primitive(&floor_geom, floor_mat) {
        b.add_mesh_node("Room_Floor", vec![p], None, None);
    }

    // 2. Room Walls & Structures
    if !design.walls.is_empty() || !design.structures.is_empty() {
        let mut wall_geom = MeshGeom::default();
        for w in &design.walls {
            let dx = (w.x2 - w.x1) * MM_TO_M;
            let dz = (w.y2 - w.y1) * MM_TO_M;
            let len = dx.hypot(dz);
            if len < 1e-4 {
                continue;
            }
            let cx = (w.x1 + w.x2) * 0.5 * MM_TO_M;
            let cz = (w.y1 + w.y2) * 0.5 * MM_TO_M;
            let h = w.height * MM_TO_M;
            let t = w.thickness.max(40.0) * MM_TO_M;
            // Local +X runs along (cos a, -sin a) under Ry(a), so align to (dx, dz): a = atan2(-dz, dx)
            let rot = (-dz).atan2(dx);
            wall_geom.add_oriented_box(len, h, t, [cx, h * 0.5, cz], rot);
        }
        for st in &design.structures {
            wall_geom.add_oriented_box(
                st.width * MM_TO_M,
                st.height * MM_TO_M,
                st.depth * MM_TO_M,
                [
                    (st.x + st.width * 0.5) * MM_TO_M,
                    (st.y + st.height * 0.5) * MM_TO_M,
                    (st.z + st.depth * 0.5) * MM_TO_M,
                ],
                0.0,
            );
        }
        let wall_mat = b.get_or_add_material("Room_Walls", [235, 237, 240, 255], 0.0, 0.88, false);
        if let Some(p) = b.push_primitive(&wall_geom, wall_mat) {
            b.add_mesh_node("Room_Walls", vec![p], None, None);
        }
    }

    // 3. Auto-Trim (Countertops, Backsplashes, Continuous Plinths, Cornices)
    let trim = generate_auto_trim(design);
    if !trim.boxes.is_empty() {
        let mut by_mat: HashMap<usize, MeshGeom> = HashMap::new();
        for tb in &trim.boxes {
            let is_ct = tb.kind == 0 || tb.kind == 1;
            let mat_idx = b.get_or_add_material(
                if is_ct { "Countertop" } else { "Trim" },
                tb.color,
                if is_ct { 0.05 } else { 0.02 },
                if is_ct { 0.35 } else { 0.62 },
                false,
            );
            let geom = by_mat.entry(mat_idx).or_default();
            let rad = tb.rotation_y.to_radians();
            if tb.poly.len() >= 3 {
                let pts: Vec<[f32; 2]> = tb.poly.iter().map(|p| [p.x * MM_TO_M, p.y * MM_TO_M]).collect();
                geom.add_prism_y(
                    &pts,
                    (tb.cy + tb.h * 0.5) * MM_TO_M,
                    tb.h * MM_TO_M,
                    [tb.x * MM_TO_M, 0.0, tb.z * MM_TO_M],
                    rad,
                );
            } else {
                let r = rot_y_point([tb.cx * MM_TO_M, tb.cy * MM_TO_M, tb.cz * MM_TO_M], rad);
                geom.add_oriented_box(
                    tb.w * MM_TO_M,
                    tb.h * MM_TO_M,
                    tb.d * MM_TO_M,
                    [r[0] + tb.x * MM_TO_M, r[1], r[2] + tb.z * MM_TO_M],
                    rad,
                );
            }
        }
        let mut prims = Vec::new();
        let mut keys: Vec<usize> = by_mat.keys().copied().collect();
        keys.sort_unstable();
        for k in keys {
            if let Some(p) = b.push_primitive(&by_mat[&k], k) {
                prims.push(p);
            }
        }
        b.add_mesh_node("Countertops_Trim", prims, None, None);
    }

    // 4. Every Cabinet Module as its own named node with per-material PBR primitives
    for (idx, cab) in design.cabinets.iter().enumerate() {
        let (_parts, _hwr, boxes, _n) = generate_cabinet_parts(cab, mats, hw, idx, Some(design));
        let mut by_mat: HashMap<usize, MeshGeom> = HashMap::new();
        for bx in &boxes {
            let (mname, rgba, met, rough, blend) =
                gltf_material_spec(mats, &design.material_snapshots, &bx.material_id, bx.role);
            let mat_idx = b.get_or_add_material(&mname, rgba, met, rough, blend);
            let geom = by_mat.entry(mat_idx).or_default();
            if bx.poly.len() >= 3 && bx.poly_plane == 1 {
                let pts: Vec<[f32; 2]> = bx.poly.iter().map(|p| [p.x * MM_TO_M, p.y * MM_TO_M]).collect();
                geom.add_prism_y(
                    &pts,
                    bx.poly_origin[1] * MM_TO_M,
                    bx.extrude_depth.max(4.0) * MM_TO_M,
                    [bx.poly_origin[0] * MM_TO_M, 0.0, bx.poly_origin[2] * MM_TO_M],
                    bx.rot_y_deg.to_radians(),
                );
            } else {
                geom.add_oriented_box(
                    bx.w * MM_TO_M,
                    bx.h * MM_TO_M,
                    bx.d * MM_TO_M,
                    [bx.cx * MM_TO_M, bx.cy * MM_TO_M, bx.cz * MM_TO_M],
                    bx.rot_y_deg.to_radians(),
                );
            }
        }
        let mut prims = Vec::new();
        let mut keys: Vec<usize> = by_mat.keys().copied().collect();
        keys.sort_unstable();
        for k in keys {
            if let Some(p) = b.push_primitive(&by_mat[&k], k) {
                prims.push(p);
            }
        }
        let node_name = format!("Cabinet_{}_{}", idx + 1, cab.id);
        b.add_mesh_node(
            &node_name,
            prims,
            Some([cab.x * MM_TO_M, cab.y * MM_TO_M, cab.z * MM_TO_M]),
            Some(cab.rotation_y),
        );
    }

    b.finish_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::room_engine::{create_room_template, RoomShape};

    #[test]
    fn test_export_room_gltf_valid_2_0_json_and_base64_buffer() {
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset(
            "c1",
            CabinetCategory::CornerLBase,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        let mut isl = create_cabinet_from_preset(
            "c2",
            CabinetCategory::Island,
            1400.0,
            1400.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        isl.waterfall_sides = true;
        design.cabinets.push(isl);

        let gltf_str = export_room_gltf(&design, &[], &[]);
        let v: Value = serde_json::from_str(&gltf_str).expect("must be valid JSON");

        assert_eq!(v["asset"]["version"], "2.0");
        assert!(v["nodes"].as_array().unwrap().len() >= 5, "floor + walls + trim + 2 cabinets");
        assert!(v["meshes"].as_array().unwrap().len() >= 5);
        assert!(v["materials"].as_array().unwrap().len() >= 3);

        let buf = &v["buffers"][0];
        let uri = buf["uri"].as_str().unwrap();
        let byte_len = buf["byteLength"].as_u64().unwrap() as usize;
        assert!(uri.starts_with("data:application/octet-stream;base64,"));
        assert!(byte_len > 1000);

        // Verify base64 length matches expected encoded length for byteLength
        let b64_part = uri.trim_start_matches("data:application/octet-stream;base64,");
        assert_eq!(b64_part.len(), byte_len.div_ceil(3) * 4);

        // Verify every accessor has valid bufferView and every POSITION accessor has 3-element min/max
        let bvs = v["bufferViews"].as_array().unwrap();
        for acc in v["accessors"].as_array().unwrap() {
            let bv_idx = acc["bufferView"].as_u64().unwrap() as usize;
            let bv = &bvs[bv_idx];
            let bo = bv["byteOffset"].as_u64().unwrap() as usize;
            let bl = bv["byteLength"].as_u64().unwrap() as usize;
            assert!(bo + bl <= byte_len);
            if acc["type"] == "VEC3" && acc.get("min").is_some() {
                assert_eq!(acc["min"].as_array().unwrap().len(), 3);
                assert_eq!(acc["max"].as_array().unwrap().len(), 3);
            }
        }
    }
}
