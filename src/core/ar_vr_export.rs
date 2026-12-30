#![cfg_attr(not(test), allow(dead_code))]

use super::cabinet_engine::generate_cabinet_parts;
use super::i18n::{is_en, tr};
use super::room_engine::{compute_room_floor_polygon, generate_auto_trim};
use super::types::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fmt::Write;

const MM_TO_M: f32 = 0.001;

fn srgb_to_linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn usd_ident(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
        if out.len() >= 36 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else if trimmed.as_bytes()[0].is_ascii_digit() {
        format!("_{}", trimmed)
    } else {
        trimmed.to_string()
    }
}

fn rot_y_point(p: [f32; 3], rad: f32) -> [f32; 3] {
    if rad.abs() < 1e-6 {
        return p;
    }
    let c = rad.cos();
    let s = rad.sin();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

fn resolve_part_rgba_mat(
    mats: &[MaterialItem],
    snapshots: &HashMap<String, MaterialSnapshot>,
    mat_id: &str,
    role: Part3DRole,
) -> ([u8; 4], f32, f32) {
    // Returns (RGBA, metallic, roughness)
    match role {
        Part3DRole::Glass => return ([172, 218, 246, 115], 0.05, 0.08),
        Part3DRole::GlassShelf => {
            if mat_id == "glass_smoked" || mat_id == "mat_cam_fume_6" {
                return ([76, 88, 104, 130], 0.05, 0.10);
            }
            return ([166, 220, 248, 105], 0.05, 0.08);
        }
        Part3DRole::LightRail if mat_id == "led_warm" => return ([255, 232, 178, 255], 0.0, 0.2),
        _ => {}
    }
    match mat_id {
        "metal_chrome" | "gola_alu" => return ([196, 202, 210, 255], 0.85, 0.22),
        "app_inox" => return ([176, 182, 190, 255], 0.80, 0.28),
        "app_dark" | "hood_black" | "leg_black" => return ([44, 48, 56, 255], 0.35, 0.42),
        "hood_white" => return ([242, 244, 248, 255], 0.05, 0.20),
        "leg_wood" => return ([166, 122, 74, 255], 0.0, 0.55),
        "leg_brass" => return ([198, 162, 78, 255], 0.85, 0.25),
        _ => {}
    }
    if let Some(m) = mats.iter().find(|x| x.id == mat_id) {
        let rough = (1.0 - m.gloss_level.clamp(0.0, 0.95)).clamp(0.08, 0.92);
        return (m.color, 0.0, rough);
    }
    if let Some(s) = snapshots.get(mat_id) {
        return (s.color, 0.0, 0.55);
    }
    ([226, 228, 232, 255], 0.0, 0.55)
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct UsdMatKey {
    rgba: [u8; 4],
    metal_q: u8,
    rough_q: u8,
}

struct UsdMatRegistry {
    map: HashMap<UsdMatKey, String>,
    list: Vec<(String, [u8; 4], f32, f32)>,
}

impl UsdMatRegistry {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            list: Vec::new(),
        }
    }

    fn get_or_add(&mut self, prefix: &str, rgba: [u8; 4], metallic: f32, roughness: f32) -> String {
        let key = UsdMatKey {
            rgba,
            metal_q: (metallic.clamp(0.0, 1.0) * 100.0).round() as u8,
            rough_q: (roughness.clamp(0.0, 1.0) * 100.0).round() as u8,
        };
        if let Some(name) = self.map.get(&key) {
            return name.clone();
        }
        let name = format!("Mat_{}_{}", usd_ident(prefix, "Std"), self.list.len());
        self.list.push((name.clone(), rgba, metallic, roughness));
        self.map.insert(key, name.clone());
        name
    }
}

fn write_usda_box_mesh(
    out: &mut String,
    indent: &str,
    prim_name: &str,
    w_m: f32,
    h_m: f32,
    d_m: f32,
    center_m: [f32; 3],
    rot_y_deg: f32,
    mat_name: &str,
) {
    let hx = w_m * 0.5;
    let hy = h_m * 0.5;
    let hz = d_m * 0.5;
    let rad = rot_y_deg.to_radians();
    let corners = [
        [-hx, -hy, -hz],
        [hx, -hy, -hz],
        [hx, hy, -hz],
        [-hx, hy, -hz],
        [-hx, -hy, hz],
        [hx, -hy, hz],
        [hx, hy, hz],
        [-hx, hy, hz],
    ];
    let mut pts = [[0.0f32; 3]; 8];
    for (i, c) in corners.iter().enumerate() {
        let r = rot_y_point(*c, rad);
        pts[i] = [r[0] + center_m[0], r[1] + center_m[1], r[2] + center_m[2]];
    }
    let _ = writeln!(out, "{}def Mesh \"{}\" {{", indent, prim_name);
    let _ = writeln!(
        out,
        "{}    int[] faceVertexCounts = [4, 4, 4, 4, 4, 4]",
        indent
    );
    let _ = writeln!(
        out,
        "{}    int[] faceVertexIndices = [4, 5, 6, 7, 1, 0, 3, 2, 5, 1, 2, 6, 0, 4, 7, 3, 7, 6, 2, 3, 0, 1, 5, 4]",
        indent
    );
    let _ = write!(out, "{}    point3f[] points = [", indent);
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "({:.4}, {:.4}, {:.4})", p[0], p[1], p[2]);
    }
    out.push_str("]\n");
    let _ = writeln!(out, "{}    uniform token subdivisionScheme = \"none\"", indent);
    let _ = writeln!(
        out,
        "{}    rel material:binding = </RoomScene/Materials/{}>",
        indent, mat_name
    );
    let _ = writeln!(out, "{}}}", indent);
}

fn write_usda_prism_xz_mesh(
    out: &mut String,
    indent: &str,
    prim_name: &str,
    poly_mm: &[Point2D],
    y_bot_m: f32,
    y_top_m: f32,
    mat_name: &str,
) {
    let n = poly_mm.len();
    if n < 3 {
        return;
    }
    let mut counts: Vec<usize> = Vec::with_capacity(n + 2);
    let mut indices: Vec<usize> = Vec::with_capacity(n * 6);
    let mut points: Vec<[f32; 3]> = Vec::with_capacity(n * 2);

    // 0..n: bottom ring, n..2n: top ring
    for p in poly_mm {
        points.push([p.x * MM_TO_M, y_bot_m, p.y * MM_TO_M]);
    }
    for p in poly_mm {
        points.push([p.x * MM_TO_M, y_top_m, p.y * MM_TO_M]);
    }

    // Top face
    counts.push(n);
    for i in 0..n {
        indices.push(n + i);
    }
    // Bottom face (reversed winding)
    counts.push(n);
    for i in (0..n).rev() {
        indices.push(i);
    }
    // Side quads
    for i in 0..n {
        let j = (i + 1) % n;
        counts.push(4);
        indices.extend_from_slice(&[i, j, n + j, n + i]);
    }

    let _ = writeln!(out, "{}def Mesh \"{}\" {{", indent, prim_name);
    let _ = write!(out, "{}    int[] faceVertexCounts = [", indent);
    for (k, c) in counts.iter().enumerate() {
        if k > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{}", c);
    }
    out.push_str("]\n");
    let _ = write!(out, "{}    int[] faceVertexIndices = [", indent);
    for (k, ix) in indices.iter().enumerate() {
        if k > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "{}", ix);
    }
    out.push_str("]\n");
    let _ = write!(out, "{}    point3f[] points = [", indent);
    for (k, p) in points.iter().enumerate() {
        if k > 0 {
            out.push_str(", ");
        }
        let _ = write!(out, "({:.4}, {:.4}, {:.4})", p[0], p[1], p[2]);
    }
    out.push_str("]\n");
    let _ = writeln!(out, "{}    uniform token subdivisionScheme = \"none\"", indent);
    let _ = writeln!(
        out,
        "{}    rel material:binding = </RoomScene/Materials/{}>",
        indent, mat_name
    );
    let _ = writeln!(out, "{}}}", indent);
}

/// Exports the entire 3D room (floor, walls, countertops/trims, and every cabinet module)
/// as a standards-compliant Pixar ASCII USD (`#usda 1.0`, `metersPerUnit = 1.0`, `upAxis = "Y"`,
/// `UsdPreviewSurface` PBR materials) ready for Apple Quick Look AR, Reality Composer, Blender, and Unreal.
pub fn export_room_usda(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> String {
    let mut reg = UsdMatRegistry::new();
    let mut body = String::with_capacity(32_768);

    // 1. Floor slab
    let floor_mat = reg.get_or_add("Floor", [214, 206, 194, 255], 0.0, 0.72);
    let floor_poly = compute_room_floor_polygon(design);
    if floor_poly.len() >= 3 {
        write_usda_prism_xz_mesh(&mut body, "    ", "Floor", &floor_poly, -0.02, 0.0, &floor_mat);
    } else {
        write_usda_box_mesh(
            &mut body,
            "    ",
            "Floor",
            design.width * MM_TO_M,
            0.02,
            design.depth * MM_TO_M,
            [
                design.width * 0.5 * MM_TO_M,
                -0.01,
                design.depth * 0.5 * MM_TO_M,
            ],
            0.0,
            &floor_mat,
        );
    }

    // 2. Walls
    let wall_mat = reg.get_or_add("Wall", [238, 236, 232, 255], 0.0, 0.85);
    body.push_str("    def Xform \"Walls\" {\n");
    for (wi, w) in design.walls.iter().enumerate() {
        let dx = w.x2 - w.x1;
        let dz = w.y2 - w.y1;
        let len = (dx * dx + dz * dz).sqrt().max(1.0);
        let angle_deg = (-dz).atan2(dx).to_degrees();
        let cx = (w.x1 + w.x2) * 0.5 * MM_TO_M;
        let cy = w.height * 0.5 * MM_TO_M;
        let cz = (w.y1 + w.y2) * 0.5 * MM_TO_M;
        write_usda_box_mesh(
            &mut body,
            "        ",
            &format!("Wall_{}", wi),
            len * MM_TO_M,
            w.height * MM_TO_M,
            w.thickness.max(40.0) * MM_TO_M,
            [cx, cy, cz],
            angle_deg,
            &wall_mat,
        );
    }
    body.push_str("    }\n");

    // 3. Auto-Trims (Countertops, Backsplash, Continuous Plinths, Crown)
    let trims = generate_auto_trim(design);
    if !trims.boxes.is_empty() {
        body.push_str("    def Xform \"Trims\" {\n");
        for (ti, trm) in trims.boxes.iter().enumerate() {
            let rough = if trm.kind == 0 { 0.25 } else { 0.40 };
            let tmat = reg.get_or_add(&format!("TrimK{}", trm.kind), trm.color, 0.0, rough);
            if trm.poly.len() >= 3 {
                let y_bot = (trm.cy - trm.h * 0.5) * MM_TO_M;
                let y_top = (trm.cy + trm.h * 0.5) * MM_TO_M;
                write_usda_prism_xz_mesh(
                    &mut body,
                    "        ",
                    &format!("Trim_{}", ti),
                    &trm.poly,
                    y_bot,
                    y_top,
                    &tmat,
                );
            } else {
                let rad = trm.rotation_y.to_radians();
                let r = rot_y_point([trm.cx, trm.cy, trm.cz], rad);
                write_usda_box_mesh(
                    &mut body,
                    "        ",
                    &format!("Trim_{}", ti),
                    trm.w * MM_TO_M,
                    trm.h * MM_TO_M,
                    trm.d * MM_TO_M,
                    [
                        (trm.x + r[0]) * MM_TO_M,
                        r[1] * MM_TO_M,
                        (trm.z + r[2]) * MM_TO_M,
                    ],
                    trm.rotation_y,
                    &tmat,
                );
            }
        }
        body.push_str("    }\n");
    }

    // 4. Cabinets (each cabinet as a named Xform with local boxes)
    body.push_str("    def Xform \"Cabinets\" {\n");
    for (ci, cab) in design.cabinets.iter().enumerate() {
        let (_, _, boxes, _) = generate_cabinet_parts(cab, mats, hw, ci, Some(design));
        let cname = format!("Cab_{}_{}", ci, usd_ident(&cab.id, "Mod"));
        let _ = writeln!(body, "        def Xform \"{}\" {{", cname);
        let _ = writeln!(
            body,
            "            double3 xformOp:translate = ({:.4}, {:.4}, {:.4})",
            cab.x * MM_TO_M,
            cab.y * MM_TO_M,
            cab.z * MM_TO_M
        );
        let _ = writeln!(
            body,
            "            float xformOp:rotateY = {:.4}",
            cab.rotation_y
        );
        body.push_str(
            "            uniform token[] xformOpOrder = [\"xformOp:translate\", \"xformOp:rotateY\"]\n",
        );

        for (bi, b) in boxes.iter().enumerate() {
            let (rgba, metal, rough) = resolve_part_rgba_mat(
                mats,
                &design.material_snapshots,
                &b.material_id,
                b.role,
            );
            let mname = reg.get_or_add(&b.material_id, rgba, metal, rough);
            if b.poly_plane == 1 && b.poly.len() >= 3 {
                let shifted: Vec<Point2D> = b
                    .poly
                    .iter()
                    .map(|p| Point2D {
                        x: p.x + b.poly_origin[0],
                        y: p.y + b.poly_origin[2],
                    })
                    .collect();
                let y_bot = b.poly_origin[1] * MM_TO_M;
                let y_top = (b.poly_origin[1] + b.extrude_depth.max(b.h)) * MM_TO_M;
                write_usda_prism_xz_mesh(
                    &mut body,
                    "            ",
                    &format!("Part_{}", bi),
                    &shifted,
                    y_bot,
                    y_top,
                    &mname,
                );
            } else {
                write_usda_box_mesh(
                    &mut body,
                    "            ",
                    &format!("Part_{}", bi),
                    b.w.max(1.0) * MM_TO_M,
                    b.h.max(1.0) * MM_TO_M,
                    b.d.max(1.0) * MM_TO_M,
                    [b.cx * MM_TO_M, b.cy * MM_TO_M, b.cz * MM_TO_M],
                    b.rot_y_deg,
                    &mname,
                );
            }
        }
        body.push_str("        }\n");
    }
    body.push_str("    }\n");

    // Assemble complete USDA file with Materials Scope
    let mut out = String::with_capacity(body.len() + 8192);
    out.push_str("#usda 1.0\n");
    out.push_str("(\n");
    out.push_str("    defaultPrim = \"RoomScene\"\n");
    out.push_str("    metersPerUnit = 1.0\n");
    out.push_str("    upAxis = \"Y\"\n");
    out.push_str("    doc = \"AtolyeCAD 1:1 AR/VR Room Scene (USDZ-ready)\"\n");
    out.push_str(")\n\n");
    out.push_str("def Xform \"RoomScene\" (\n    kind = \"assembly\"\n)\n{\n");
    out.push_str("    def Scope \"Materials\" {\n");
    for (name, rgba, metallic, roughness) in &reg.list {
        let r = srgb_to_linear(rgba[0]);
        let g = srgb_to_linear(rgba[1]);
        let b = srgb_to_linear(rgba[2]);
        let op = rgba[3] as f32 / 255.0;
        let _ = writeln!(out, "        def Material \"{}\" {{", name);
        let _ = writeln!(
            out,
            "            token outputs:surface.connect = </RoomScene/Materials/{}/PBRShader.outputs:surface>",
            name
        );
        out.push_str("            def Shader \"PBRShader\" {\n");
        out.push_str("                uniform token info:id = \"UsdPreviewSurface\"\n");
        let _ = writeln!(
            out,
            "                color3f inputs:diffuseColor = ({:.4}, {:.4}, {:.4})",
            r, g, b
        );
        let _ = writeln!(out, "                float inputs:metallic = {:.3}", metallic);
        let _ = writeln!(out, "                float inputs:roughness = {:.3}", roughness);
        let _ = writeln!(out, "                float inputs:opacity = {:.3}", op);
        out.push_str("                token outputs:surface\n");
        out.push_str("            }\n");
        out.push_str("        }\n");
    }
    out.push_str("    }\n");
    out.push_str(&body);
    out.push_str("}\n");
    out
}

/// Computes standard IEEE 802.3 CRC-32 checksum used by ZIP / USDZ archives.
fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Exports a zero-dependency Apple **USDZ** package (uncompressed STORE-method ZIP archive
/// with a 64-byte-aligned `scene.usda` payload, valid IEEE CRC-32, local file header,
/// central directory, and EOCD record).
pub fn export_room_usdz_bytes(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> Vec<u8> {
    let usda = export_room_usda(design, mats, hw);
    let payload = usda.as_bytes();
    let filename = b"scene.usda";
    let crc = crc32_ieee(payload);
    let size = payload.len() as u32;

    // USDZ specification requires each file's data offset to be a multiple of 64 bytes.
    // Local header = 30 bytes + filename (10 bytes) = 40 bytes -> need 24-byte extra field so data starts at offset 64!
    let base_hdr_len = 30 + filename.len();
    let rem = base_hdr_len % 64;
    let mut extra_len = if rem == 0 { 0 } else { 64 - rem };
    if extra_len > 0 && extra_len < 4 {
        extra_len += 64;
    }

    let mut out = Vec::with_capacity(base_hdr_len + extra_len + payload.len() + 128);

    // 1. Local File Header (PK\x03\x04)
    out.extend_from_slice(&0x0403_4B50u32.to_le_bytes()); // signature
    out.extend_from_slice(&20u16.to_le_bytes()); // version needed (2.0)
    out.extend_from_slice(&0u16.to_le_bytes()); // flags
    out.extend_from_slice(&0u16.to_le_bytes()); // compression method = 0 (STORE)
    out.extend_from_slice(&0u16.to_le_bytes()); // mod time
    out.extend_from_slice(&0u16.to_le_bytes()); // mod date
    out.extend_from_slice(&crc.to_le_bytes()); // crc-32
    out.extend_from_slice(&size.to_le_bytes()); // compressed size
    out.extend_from_slice(&size.to_le_bytes()); // uncompressed size
    out.extend_from_slice(&(filename.len() as u16).to_le_bytes());
    out.extend_from_slice(&(extra_len as u16).to_le_bytes());
    out.extend_from_slice(filename);
    if extra_len >= 4 {
        // Apple/Pixar USDZ alignment extra field (ID 0x1986, data_size = extra_len - 4)
        out.extend_from_slice(&0x1986u16.to_le_bytes());
        out.extend_from_slice(&((extra_len - 4) as u16).to_le_bytes());
        out.resize(out.len() + extra_len - 4, 0u8);
    }
    debug_assert_eq!(out.len() % 64, 0);

    // 2. Uncompressed `scene.usda` payload
    out.extend_from_slice(payload);

    // 3. Central Directory File Header (PK\x01\x02)
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&0x0201_4B50u32.to_le_bytes()); // signature
    out.extend_from_slice(&20u16.to_le_bytes()); // version made by
    out.extend_from_slice(&20u16.to_le_bytes()); // version needed
    out.extend_from_slice(&0u16.to_le_bytes()); // flags
    out.extend_from_slice(&0u16.to_le_bytes()); // compression = STORE
    out.extend_from_slice(&0u16.to_le_bytes()); // mod time
    out.extend_from_slice(&0u16.to_le_bytes()); // mod date
    out.extend_from_slice(&crc.to_le_bytes()); // crc-32
    out.extend_from_slice(&size.to_le_bytes()); // compressed size
    out.extend_from_slice(&size.to_le_bytes()); // uncompressed size
    out.extend_from_slice(&(filename.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // extra len
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number start
    out.extend_from_slice(&0u16.to_le_bytes()); // internal file attrs
    out.extend_from_slice(&0u32.to_le_bytes()); // external file attrs
    out.extend_from_slice(&0u32.to_le_bytes()); // local header offset = 0
    out.extend_from_slice(filename);
    let cd_size = (out.len() as u32) - cd_offset;

    // 4. End of Central Directory Record (PK\x05\x06)
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes()); // signature
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0u16.to_le_bytes()); // start disk
    out.extend_from_slice(&1u16.to_le_bytes()); // entries on this disk
    out.extend_from_slice(&1u16.to_le_bytes()); // total entries
    out.extend_from_slice(&cd_size.to_le_bytes()); // central dir size
    out.extend_from_slice(&cd_offset.to_le_bytes()); // central dir offset
    out.extend_from_slice(&0u16.to_le_bytes()); // comment length

    out
}

#[derive(Serialize)]
struct VrBox {
    w: f32,
    h: f32,
    d: f32,
    cx: f32,
    cy: f32,
    cz: f32,
    rot_y: f32,
    rgba: [u8; 4],
}

#[derive(Serialize)]
struct VrScenePayload {
    width_m: f32,
    depth_m: f32,
    height_m: f32,
    eye_height_m: f32,
    boxes: Vec<VrBox>,
}

fn build_vr_payload(
    design: &RoomDesign,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> VrScenePayload {
    let mut boxes = Vec::new();
    // Floor slab
    boxes.push(VrBox {
        w: design.width * MM_TO_M,
        h: 0.04,
        d: design.depth * MM_TO_M,
        cx: design.width * 0.5 * MM_TO_M,
        cy: -0.02,
        cz: design.depth * 0.5 * MM_TO_M,
        rot_y: 0.0,
        rgba: [212, 204, 190, 255],
    });
    // Walls
    for w in &design.walls {
        let dx = w.x2 - w.x1;
        let dz = w.y2 - w.y1;
        let len = (dx * dx + dz * dz).sqrt().max(1.0);
        let angle_deg = (-dz).atan2(dx).to_degrees();
        boxes.push(VrBox {
            w: len * MM_TO_M,
            h: w.height * MM_TO_M,
            d: w.thickness.max(40.0) * MM_TO_M,
            cx: (w.x1 + w.x2) * 0.5 * MM_TO_M,
            cy: w.height * 0.5 * MM_TO_M,
            cz: (w.y1 + w.y2) * 0.5 * MM_TO_M,
            rot_y: angle_deg,
            rgba: [236, 234, 230, 255],
        });
    }
    // Auto-trims (countertops, backsplash, plinths)
    for trm in generate_auto_trim(design).boxes {
        let rad = trm.rotation_y.to_radians();
        let r = rot_y_point([trm.cx, trm.cy, trm.cz], rad);
        boxes.push(VrBox {
            w: trm.w.max(10.0) * MM_TO_M,
            h: trm.h.max(10.0) * MM_TO_M,
            d: trm.d.max(10.0) * MM_TO_M,
            cx: (trm.x + r[0]) * MM_TO_M,
            cy: r[1] * MM_TO_M,
            cz: (trm.z + r[2]) * MM_TO_M,
            rot_y: trm.rotation_y,
            rgba: trm.color,
        });
    }
    // Cabinets
    for (ci, cab) in design.cabinets.iter().enumerate() {
        let (_, _, cboxes, _) = generate_cabinet_parts(cab, mats, hw, ci, Some(design));
        let cab_rad = cab.rotation_y.to_radians();
        for b in cboxes {
            let (rgba, _, _) =
                resolve_part_rgba_mat(mats, &design.material_snapshots, &b.material_id, b.role);
            let r = rot_y_point([b.cx, b.cy, b.cz], cab_rad);
            boxes.push(VrBox {
                w: b.w.max(4.0) * MM_TO_M,
                h: b.h.max(4.0) * MM_TO_M,
                d: b.d.max(4.0) * MM_TO_M,
                cx: (cab.x + r[0]) * MM_TO_M,
                cy: (cab.y + r[1]) * MM_TO_M,
                cz: (cab.z + r[2]) * MM_TO_M,
                rot_y: cab.rotation_y + b.rot_y_deg,
                rgba,
            });
        }
    }

    VrScenePayload {
        width_m: (design.width * MM_TO_M).max(1.0),
        depth_m: (design.depth * MM_TO_M).max(1.0),
        height_m: (design.height * MM_TO_M).max(2.0),
        eye_height_m: 1.65,
        boxes,
    }
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Exports a 100% offline, single-file HTML5 WebGL 1:1 scale first-person VR room walkthrough:
/// - `1.65m` real-world human eye height
/// - `WASD` + Arrow keys walking + Pointer-Lock / drag mouse look
/// - Mobile touch virtual joystick (left move / right look)
/// - Fullscreen & Stereo VR Split-Screen toggle
pub fn export_vr_walkthrough_html(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> String {
    let en = is_en();
    let payload = build_vr_payload(&project.design, mats, hw);
    let scene_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    let title = format!(
        "{} — {} ({})",
        project.code,
        project.title,
        tr("1:1 VR Gezinti", "1:1 VR Walkthrough")
    );

    format!(
        r##"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no">
<title>{title}</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0;font-family:'Segoe UI',system-ui,sans-serif}}
html,body{{width:100%;height:100%;overflow:hidden;background:#0b1120;color:#f8fafc;touch-action:none}}
#gl{{width:100%;height:100%;display:block;cursor:grab}}
#gl:active{{cursor:grabbing}}
.hud{{position:fixed;top:12px;left:12px;background:rgba(15,23,42,0.82);backdrop-filter:blur(6px);border:1px solid rgba(148,163,184,0.3);border-radius:10px;padding:10px 14px;max-width:340px;font-size:12px;z-index:10}}
.hud h1{{font-size:14px;margin-bottom:4px;color:#38bdf8}}
.hud .meta{{color:#cbd5e1;font-size:11px;margin-bottom:6px}}
.btns{{position:fixed;top:12px;right:12px;display:flex;gap:8px;z-index:10;flex-wrap:wrap}}
button{{background:#0f172a;color:#f8fafc;border:1px solid #38bdf8;border-radius:8px;padding:7px 12px;font-size:12px;font-weight:600;cursor:pointer}}
button:hover{{background:#0284c7}}
button.active{{background:#0d9488;border-color:#2dd4bf}}
#joy-wrap{{position:fixed;bottom:20px;left:20px;width:116px;height:116px;border-radius:50%;background:rgba(15,23,42,0.55);border:2px solid rgba(56,189,248,0.55);z-index:10;display:flex;align-items:center;justify-content:center}}
#joy-knob{{width:44px;height:44px;border-radius:50%;background:rgba(56,189,248,0.85);pointer-events:none;transform:translate(0px,0px)}}
#crosshair{{position:fixed;top:50%;left:50%;width:8px;height:8px;margin:-4px 0 0 -4px;border:1.5px solid rgba(255,255,255,0.65);border-radius:50%;pointer-events:none;z-index:5}}
#pos{{font-family:Consolas,monospace;color:#7dd3fc;font-size:11px}}
</style>
</head>
<body>
<canvas id="gl"></canvas>
<div id="crosshair"></div>
<div class="hud">
  <h1>{hdr}</h1>
  <div class="meta">{sub}</div>
  <div id="pos">XYZ: 0.00m, 1.65m, 0.00m</div>
</div>
<div class="btns">
  <button id="btn-reset">{lbl_reset}</button>
  <button id="btn-vr">{lbl_vr}</button>
  <button id="btn-fs">{lbl_fs}</button>
</div>
<div id="joy-wrap" aria-label="Virtual Joystick"><div id="joy-knob"></div></div>
<script>
const SCENE = {scene_json};
const EYE_HEIGHT = 1.65;
const canvas = document.getElementById('gl');
const gl = canvas.getContext('webgl', {{ antialias: true }});
const posEl = document.getElementById('pos');

let camX = SCENE.width_m * 0.5;
let camY = EYE_HEIGHT;
let camZ = SCENE.depth_m * 0.78;
let yaw = Math.PI;
let pitch = -0.06;
let stereoVR = false;
const keys = {{}};
let joyX = 0, joyY = 0;

function resetCam() {{
  camX = SCENE.width_m * 0.5;
  camY = EYE_HEIGHT;
  camZ = SCENE.depth_m * 0.78;
  yaw = Math.PI;
  pitch = -0.06;
}}

document.getElementById('btn-reset').onclick = resetCam;
document.getElementById('btn-vr').onclick = (e) => {{
  stereoVR = !stereoVR;
  e.target.classList.toggle('active', stereoVR);
}};
document.getElementById('btn-fs').onclick = () => {{
  if (!document.fullscreenElement) {{
    document.documentElement.requestFullscreen && document.documentElement.requestFullscreen();
  }} else {{
    document.exitFullscreen && document.exitFullscreen();
  }}
}};

window.addEventListener('keydown', (e) => {{ keys[e.code] = true; }});
window.addEventListener('keyup', (e) => {{ keys[e.code] = false; }});

let dragging = false, lastX = 0, lastY = 0;
canvas.addEventListener('mousedown', (e) => {{
  dragging = true; lastX = e.clientX; lastY = e.clientY;
  if (e.detail === 2 && canvas.requestPointerLock) canvas.requestPointerLock();
}});
window.addEventListener('mouseup', () => {{ dragging = false; }});
window.addEventListener('mousemove', (e) => {{
  if (document.pointerLockElement === canvas) {{
    yaw -= e.movementX * 0.0028;
    pitch = Math.max(-1.2, Math.min(1.2, pitch - e.movementY * 0.0028));
  }} else if (dragging) {{
    yaw -= (e.clientX - lastX) * 0.0045;
    pitch = Math.max(-1.2, Math.min(1.2, pitch - (e.clientY - lastY) * 0.0045));
    lastX = e.clientX; lastY = e.clientY;
  }}
}});

// Mobile virtual joystick (move) + right-screen touch drag (look)
const joyWrap = document.getElementById('joy-wrap');
const joyKnob = document.getElementById('joy-knob');
let joyTouchId = null, lookTouchId = null, lookX = 0, lookY = 0;
joyWrap.addEventListener('touchstart', (e) => {{
  const t = e.changedTouches[0];
  joyTouchId = t.identifier;
  e.preventDefault();
}}, {{ passive: false }});
window.addEventListener('touchstart', (e) => {{
  for (const t of e.changedTouches) {{
    if (t.identifier !== joyTouchId && t.clientX > window.innerWidth * 0.35) {{
      lookTouchId = t.identifier; lookX = t.clientX; lookY = t.clientY;
    }}
  }}
}});
window.addEventListener('touchmove', (e) => {{
  const rect = joyWrap.getBoundingClientRect();
  const cx = rect.left + rect.width * 0.5, cy = rect.top + rect.height * 0.5;
  for (const t of e.changedTouches) {{
    if (t.identifier === joyTouchId) {{
      const dx = t.clientX - cx, dy = t.clientY - cy;
      const dist = Math.hypot(dx, dy);
      const maxR = 42;
      const s = dist > maxR ? maxR / dist : 1;
      joyX = (dx * s) / maxR;
      joyY = (dy * s) / maxR;
      joyKnob.style.transform = `translate(${{dx * s}}px, ${{dy * s}}px)`;
    }} else if (t.identifier === lookTouchId) {{
      yaw -= (t.clientX - lookX) * 0.005;
      pitch = Math.max(-1.2, Math.min(1.2, pitch - (t.clientY - lookY) * 0.005));
      lookX = t.clientX; lookY = t.clientY;
    }}
  }}
}}, {{ passive: false }});
window.addEventListener('touchend', (e) => {{
  for (const t of e.changedTouches) {{
    if (t.identifier === joyTouchId) {{ joyTouchId = null; joyX = 0; joyY = 0; joyKnob.style.transform = 'translate(0px,0px)'; }}
    if (t.identifier === lookTouchId) {{ lookTouchId = null; }}
  }}
}});

if (gl) {{
  const vsSrc = `attribute vec3 aPos; attribute vec3 aNrm; attribute vec4 aCol;
    uniform mat4 uVP; varying vec3 vNrm; varying vec4 vCol;
    void main() {{ vNrm = aNrm; vCol = aCol; gl_Position = uVP * vec4(aPos, 1.0); }}`;
  const fsSrc = `precision mediump float; varying vec3 vNrm; varying vec4 vCol;
    void main() {{
      vec3 L = normalize(vec3(0.45, 0.85, 0.35));
      float d = max(dot(normalize(vNrm), L), 0.0);
      float lit = 0.42 + 0.58 * d;
      gl_FragColor = vec4(vCol.rgb * lit, vCol.a);
    }}`;
  function compile(type, src) {{
    const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s;
  }}
  const prog = gl.createProgram();
  gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
  gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
  gl.linkProgram(prog);
  gl.useProgram(prog);

  const verts = [];
  const faces = [
    [[0,0,1],[1,0,1],[1,1,1],[0,1,1],[0,0,1]],
    [[1,0,0],[0,0,0],[0,1,0],[1,1,0],[0,0,-1]],
    [[1,0,1],[1,0,0],[1,1,0],[1,1,1],[1,0,0]],
    [[0,0,0],[0,0,1],[0,1,1],[0,1,0],[-1,0,0]],
    [[0,1,1],[1,1,1],[1,1,0],[0,1,0],[0,1,0]],
    [[0,0,0],[1,0,0],[1,0,1],[0,0,1],[0,-1,0]],
  ];
  for (const b of SCENE.boxes) {{
    const rad = (b.rot_y || 0) * Math.PI / 180;
    const cs = Math.cos(rad), sn = Math.sin(rad);
    const col = [b.rgba[0]/255, b.rgba[1]/255, b.rgba[2]/255, b.rgba[3]/255];
    for (const f of faces) {{
      const n0 = f[4];
      const nx = n0[0]*cs + n0[2]*sn, ny = n0[1], nz = -n0[0]*sn + n0[2]*cs;
      const pts = f.slice(0,4).map(c => {{
        const lx = (c[0]-0.5)*b.w, ly = (c[1]-0.5)*b.h, lz = (c[2]-0.5)*b.d;
        return [b.cx + lx*cs + lz*sn, b.cy + ly, b.cz - lx*sn + lz*cs];
      }});
      for (const ix of [0,1,2,0,2,3]) {{
        verts.push(pts[ix][0], pts[ix][1], pts[ix][2], nx, ny, nz, col[0], col[1], col[2], col[3]);
      }}
    }}
  }}
  const vbo = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(verts), gl.STATIC_DRAW);
  const stride = 40;
  const aPos = gl.getAttribLocation(prog, 'aPos');
  const aNrm = gl.getAttribLocation(prog, 'aNrm');
  const aCol = gl.getAttribLocation(prog, 'aCol');
  gl.enableVertexAttribArray(aPos); gl.vertexAttribPointer(aPos, 3, gl.FLOAT, false, stride, 0);
  gl.enableVertexAttribArray(aNrm); gl.vertexAttribPointer(aNrm, 3, gl.FLOAT, false, stride, 12);
  gl.enableVertexAttribArray(aCol); gl.vertexAttribPointer(aCol, 4, gl.FLOAT, false, stride, 24);
  const uVP = gl.getUniformLocation(prog, 'uVP');
  const vertCount = verts.length / 10;

  function mul4(a, b) {{
    const o = new Float32Array(16);
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {{
      o[c*4+r] = a[0*4+r]*b[c*4+0] + a[1*4+r]*b[c*4+1] + a[2*4+r]*b[c*4+2] + a[3*4+r]*b[c*4+3];
    }}
    return o;
  }}
  function perspective(fov, asp, n, f) {{
    const t = 1 / Math.tan(fov * 0.5);
    return new Float32Array([t/asp,0,0,0, 0,t,0,0, 0,0,(f+n)/(n-f),-1, 0,0,(2*f*n)/(n-f),0]);
  }}
  function lookAt(ex, ey, ez, tx, ty, tz) {{
    let zx = ex-tx, zy = ey-ty, zz = ez-tz;
    const zl = Math.hypot(zx,zy,zz) || 1; zx/=zl; zy/=zl; zz/=zl;
    let xx = zz, xy = 0, xz = -zx;
    const xl = Math.hypot(xx,xy,xz) || 1; xx/=xl; xz/=xl;
    const yx = zy*xz - zz*xy, yy = zz*xx - zx*xz, yz = zx*xy - zy*xx;
    return new Float32Array([
      xx, yx, zx, 0,  xy, yy, zy, 0,  xz, yz, zz, 0,
      -(xx*ex+xy*ey+xz*ez), -(yx*ex+yy*ey+yz*ez), -(zx*ex+zy*ey+zz*ez), 1
    ]);
  }}

  let prevT = performance.now();
  function frame(now) {{
    const dt = Math.min(0.05, (now - prevT) * 0.001); prevT = now;
    const dpr = window.devicePixelRatio || 1;
    const w = Math.floor(window.innerWidth * dpr), h = Math.floor(window.innerHeight * dpr);
    if (canvas.width !== w || canvas.height !== h) {{ canvas.width = w; canvas.height = h; }}

    const speed = 1.9 * dt;
    let fwd = 0, strafe = 0;
    if (keys['KeyW'] || keys['ArrowUp']) fwd += 1;
    if (keys['KeyS'] || keys['ArrowDown']) fwd -= 1;
    if (keys['KeyD'] || keys['ArrowRight']) strafe += 1;
    if (keys['KeyA'] || keys['ArrowLeft']) strafe -= 1;
    fwd -= joyY; strafe += joyX;
    const fx = Math.sin(yaw), fz = Math.cos(yaw);
    const rx = -Math.cos(yaw), rz = Math.sin(yaw);
    camX = Math.max(0.25, Math.min(SCENE.width_m - 0.25, camX + (fx * fwd + rx * strafe) * speed));
    camZ = Math.max(0.25, Math.min(SCENE.depth_m - 0.25, camZ + (fz * fwd + rz * strafe) * speed));

    const lx = Math.sin(yaw) * Math.cos(pitch);
    const ly = Math.sin(pitch);
    const lz = Math.cos(yaw) * Math.cos(pitch);
    posEl.textContent = `XYZ: ${{camX.toFixed(2)}}m, ${{camY.toFixed(2)}}m, ${{camZ.toFixed(2)}}m | 1:1 Eye ${{EYE_HEIGHT.toFixed(2)}}m`;

    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.clearColor(0.09, 0.13, 0.20, 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    if (stereoVR) {{
      const ipd = 0.032;
      for (let eye = 0; eye < 2; eye++) {{
        const s = eye === 0 ? -1 : 1;
        gl.viewport(eye * (w >> 1), 0, w >> 1, h);
        const vp = mul4(perspective(1.15, (w * 0.5) / h, 0.05, 40.0), lookAt(camX + rx*ipd*s, camY, camZ + rz*ipd*s, camX + rx*ipd*s + lx, camY + ly, camZ + rz*ipd*s + lz));
        gl.uniformMatrix4fv(uVP, false, vp);
        gl.drawArrays(gl.TRIANGLES, 0, vertCount);
      }}
    }} else {{
      gl.viewport(0, 0, w, h);
      const vp = mul4(perspective(1.08, w / Math.max(1, h), 0.05, 40.0), lookAt(camX, camY, camZ, camX + lx, camY + ly, camZ + lz));
      gl.uniformMatrix4fv(uVP, false, vp);
      gl.drawArrays(gl.TRIANGLES, 0, vertCount);
    }}
    requestAnimationFrame(frame);
  }}
  requestAnimationFrame(frame);
}}
</script>
</body>
</html>"##,
        lang = if en { "en" } else { "tr" },
        title = esc_html(&title),
        hdr = esc_html(&title),
        sub = esc_html(tr(
            "WASD / Ok Tuşları + Fare Bakış + Mobil Joystick (1.65m Göz Hizası)",
            "WASD / Arrow Keys + Mouse Look + Mobile Joystick (1.65m Eye Height)"
        )),
        lbl_reset = tr("Sıfırla", "Reset"),
        lbl_vr = tr("VR Stereo", "VR Stereo"),
        lbl_fs = tr("Tam Ekran", "Fullscreen"),
        scene_json = scene_json,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::database::AppDatabase;

    #[test]
    fn test_export_room_usda_usdz_64byte_aligned_and_vr_walkthrough_html() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_arvr_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");
        let prj = &db.projects[0];

        // 1. Pixar ASCII USDA validation
        let usda = export_room_usda(&prj.design, &db.materials, &db.hardware);
        assert!(usda.starts_with("#usda 1.0\n"));
        assert!(usda.contains("metersPerUnit = 1.0"));
        assert!(usda.contains("upAxis = \"Y\""));
        assert!(usda.contains("UsdPreviewSurface"));
        assert!(usda.contains("def Mesh \"Floor\""));
        assert!(usda.contains("def Xform \"Walls\""));
        assert!(usda.contains("def Xform \"Cabinets\""));
        assert!(usda.contains("def Xform \"Trims\""));

        // 2. Zero-dep Apple USDZ validation (ZIP STORE + 64-byte aligned payload + CRC32 + EOCD)
        let usdz = export_room_usdz_bytes(&prj.design, &db.materials, &db.hardware);
        assert!(usdz.starts_with(b"PK\x03\x04"), "USDZ must begin with ZIP local header magic");
        let comp_method = u16::from_le_bytes([usdz[8], usdz[9]]);
        assert_eq!(comp_method, 0, "USDZ compression must be STORE (0)");
        let crc_in_hdr = u32::from_le_bytes([usdz[14], usdz[15], usdz[16], usdz[17]]);
        let payload_len = u32::from_le_bytes([usdz[18], usdz[19], usdz[20], usdz[21]]) as usize;
        let fname_len = u16::from_le_bytes([usdz[26], usdz[27]]) as usize;
        let extra_len = u16::from_le_bytes([usdz[28], usdz[29]]) as usize;
        let data_offset = 30 + fname_len + extra_len;
        assert_eq!(data_offset % 64, 0, "USDZ payload offset ({}) must be 64-byte aligned!", data_offset);
        assert_eq!(&usdz[30..30 + fname_len], b"scene.usda");
        let embedded = &usdz[data_offset..data_offset + payload_len];
        assert_eq!(embedded, usda.as_bytes());
        assert_eq!(crc_in_hdr, crc32_ieee(embedded));
        // Verify EOCD signature near end
        let eocd_pos = usdz.len() - 22;
        assert_eq!(&usdz[eocd_pos..eocd_pos + 4], b"PK\x05\x06");

        // 3. Offline 1:1 VR Walkthrough HTML validation
        let vr_html = export_vr_walkthrough_html(prj, &db.materials, &db.hardware);
        assert!(vr_html.contains("<!doctype html>"));
        assert!(vr_html.contains("const EYE_HEIGHT = 1.65;"));
        assert!(vr_html.contains("joy-wrap"));
        assert!(vr_html.contains("requestFullscreen"));
        assert!(vr_html.contains("stereoVR"));
        assert!(vr_html.contains(&prj.code));

        let _ = std::fs::remove_file(&tmp_db);
    }
}
