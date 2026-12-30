use crate::core::i18n::tr;
use eframe::glow::{self, HasContext};
use glam::{Mat4, Vec3};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightingPreset {
    #[default]
    Daylight,
    WarmEvening,
    NightLed,
    ShowroomBright,
}

#[derive(Clone, Copy, Debug)]
pub struct LightingPresetParams {
    pub sun_tint: [f32; 3],
    pub ambient_tint: [f32; 3],
    pub default_exposure: f32,
    pub led_boost: f32,
    pub sun_elevation: f32,
    pub sky_top: [f32; 4],
    pub sky_bottom: [f32; 4],
}

impl LightingPreset {
    pub const ALL: [LightingPreset; 4] = [
        Self::Daylight,
        Self::WarmEvening,
        Self::NightLed,
        Self::ShowroomBright,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Daylight => tr("Gündüz", "Daylight"),
            Self::WarmEvening => tr("Akşam", "Evening"),
            Self::NightLed => tr("Gece LED", "Night LED"),
            Self::ShowroomBright => tr("Showroom", "Showroom"),
        }
    }

    pub fn params(self) -> LightingPresetParams {
        match self {
            Self::Daylight => LightingPresetParams {
                sun_tint: [1.05, 0.99, 0.92],
                ambient_tint: [1.00, 1.00, 1.00],
                default_exposure: 1.00,
                led_boost: 1.00,
                sun_elevation: 0.85,
                sky_top: [0.80, 0.85, 0.92, 1.0],
                sky_bottom: [0.94, 0.92, 0.88, 1.0],
            },
            Self::WarmEvening => LightingPresetParams {
                sun_tint: [1.00, 0.84, 0.66],
                ambient_tint: [0.92, 0.80, 0.72],
                default_exposure: 0.95,
                led_boost: 1.35,
                sun_elevation: 0.42,
                sky_top: [0.38, 0.32, 0.44, 1.0],
                sky_bottom: [0.94, 0.70, 0.50, 1.0],
            },
            Self::NightLed => LightingPresetParams {
                sun_tint: [0.46, 0.56, 0.78],
                ambient_tint: [0.42, 0.50, 0.68],
                default_exposure: 0.90,
                led_boost: 1.80,
                sun_elevation: 0.55,
                sky_top: [0.06, 0.09, 0.16, 1.0],
                sky_bottom: [0.13, 0.18, 0.28, 1.0],
            },
            Self::ShowroomBright => LightingPresetParams {
                sun_tint: [1.04, 1.04, 1.04],
                ambient_tint: [1.10, 1.12, 1.14],
                default_exposure: 1.15,
                led_boost: 1.15,
                sun_elevation: 0.95,
                sky_top: [0.90, 0.93, 0.96, 1.0],
                sky_bottom: [0.98, 0.98, 0.99, 1.0],
            },
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vert {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub mat: [f32; 4], // [roughness, metallic, pattern_id, edge_seam_strength]
    pub uv: [f32; 2],  // quad local [0..1] for anti-aliased architectural panel seams
}

#[derive(Clone, Copy, Debug)]
pub struct MatProps {
    pub roughness: f32,
    pub metallic: f32,
    pub pattern: f32,   // 0=solid, 1=wood grain, 2=countertop marble/quartz, 3=floor tile
    pub edge_seam: f32, // 0.0=off, ~0.22..0.28=subtle anti-aliased panel seam in Solid/StudioRender
}

impl MatProps {
    pub const fn new(roughness: f32, metallic: f32, pattern: f32) -> Self {
        Self { roughness, metallic, pattern, edge_seam: 0.0 }
    }
    pub const fn with_seam(mut self, edge_seam: f32) -> Self {
        self.edge_seam = edge_seam;
        self
    }
    pub const fn matte_wood() -> Self { Self::new(0.62, 0.0, 0.0) }
    pub const fn grain_wood() -> Self { Self::new(0.48, 0.0, 1.0) }
    pub const fn lacquer() -> Self { Self::new(0.24, 0.04, 0.0) }
    pub const fn countertop() -> Self { Self::new(0.20, 0.05, 2.0) }
    pub const fn metal() -> Self { Self::new(0.16, 0.85, 0.0) }
    pub const fn glossy_dark() -> Self { Self::new(0.10, 0.15, 0.0) }
    pub const fn glass() -> Self { Self::new(0.08, 0.12, 0.0) }
    pub const fn plaster() -> Self { Self::new(0.86, 0.0, 0.0) }
    pub const fn floor_tile() -> Self { Self::new(0.32, 0.02, 3.0) }
}

pub struct GlSceneData {
    pub opaque_verts: Vec<Vert>,
    pub shadow_verts: Vec<Vert>,
    pub transparent_verts: Vec<Vert>,
    pub line_verts: Vec<Vert>,
    pub vp: Mat4,
    pub eye_pos: Vec3,
    pub light_dir: Vec3,
    pub render_mode: i32, // 0=unlit/wire, 1=CAD/Solid, 2=StudioRender
    pub room_height: f32,
    pub sun_tint: [f32; 3],
    pub ambient_tint: [f32; 3],
    pub exposure: f32,
    pub led_boost: f32,
    pub sky_top: Option<[f32; 4]>,
    pub sky_bottom: Option<[f32; 4]>,
}

impl GlSceneData {
    pub fn new(vp: Mat4, eye_pos: Vec3, light_dir: Vec3, render_mode: i32, room_height: f32) -> Self {
        let dl = LightingPreset::Daylight.params();
        Self {
            opaque_verts: Vec::with_capacity(12288),
            shadow_verts: Vec::with_capacity(1024),
            transparent_verts: Vec::with_capacity(1024),
            line_verts: Vec::with_capacity(4096),
            vp,
            eye_pos,
            light_dir: light_dir.normalize_or_zero(),
            render_mode,
            room_height: room_height.max(1.5),
            sun_tint: dl.sun_tint,
            ambient_tint: dl.ambient_tint,
            exposure: dl.default_exposure,
            led_boost: dl.led_boost,
            sky_top: None,
            sky_bottom: None,
        }
    }

    pub fn apply_lighting_preset(
        &mut self,
        preset: LightingPreset,
        exposure: f32,
        azimuth_deg: f32,
        is_studio: bool,
    ) {
        let p = preset.params();
        self.sun_tint = p.sun_tint;
        self.ambient_tint = p.ambient_tint;
        self.exposure = exposure.clamp(0.65, 1.55);
        self.led_boost = p.led_boost;
        let rad = azimuth_deg.to_radians();
        let horiz = if is_studio { 0.72 } else { 0.65 };
        self.light_dir = Vec3::new(rad.sin() * horiz, p.sun_elevation, rad.cos() * horiz)
            .normalize_or_zero();
        if is_studio {
            self.sky_top = Some(p.sky_top);
            self.sky_bottom = Some(p.sky_bottom);
        }
    }

    pub fn add_line(&mut self, a: Vec3, b: Vec3, color: [f32; 4]) {
        let m = [1.0, 0.0, 0.0, 0.0];
        let uv = [0.5, 0.5];
        self.line_verts.push(Vert { pos: a.to_array(), normal: [0.0, 1.0, 0.0], color, mat: m, uv });
        self.line_verts.push(Vert { pos: b.to_array(), normal: [0.0, 1.0, 0.0], color, mat: m, uv });
    }

    fn push_tri_uv(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        uva: [f32; 2],
        uvb: [f32; 2],
        uvc: [f32; 2],
        normal: Vec3,
        color: [f32; 4],
        mat: MatProps,
    ) {
        let n = normal.to_array();
        let m = [mat.roughness, mat.metallic, mat.pattern, mat.edge_seam];
        let target = if color[3] < 0.99 { &mut self.transparent_verts } else { &mut self.opaque_verts };
        target.push(Vert { pos: a.to_array(), normal: n, color, mat: m, uv: uva });
        target.push(Vert { pos: b.to_array(), normal: n, color, mat: m, uv: uvb });
        target.push(Vert { pos: c.to_array(), normal: n, color, mat: m, uv: uvc });
    }

    fn push_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, normal: Vec3, color: [f32; 4], mat: MatProps) {
        self.push_tri_uv(a, b, c, [0.5, 0.5], [0.5, 0.5], [0.5, 0.5], normal, color, mat);
    }

    fn push_quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: [f32; 4], mat: MatProps) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        self.push_tri_uv(a, b, c, [0.0, 0.0], [1.0, 0.0], [1.0, 1.0], n, color, mat);
        self.push_tri_uv(a, c, d, [0.0, 0.0], [1.0, 1.0], [0.0, 1.0], n, color, mat);
    }

    pub fn add_box_ex(
        &mut self,
        xform: Mat4,
        size: Vec3,
        fill: [f32; 4],
        edge: [f32; 4],
        mat: MatProps,
        draw_fill: bool,
        draw_edges: bool,
    ) {
        let hx = size.x * 0.5;
        let hy = size.y * 0.5;
        let hz = size.z * 0.5;
        let pts = [
            Vec3::new(-hx, -hy, -hz), Vec3::new(hx, -hy, -hz), Vec3::new(hx, hy, -hz), Vec3::new(-hx, hy, -hz),
            Vec3::new(-hx, -hy,  hz), Vec3::new(hx, -hy,  hz), Vec3::new(hx, hy,  hz), Vec3::new(-hx, hy,  hz),
        ].map(|p| xform.transform_point3(p));

        if draw_fill {
            self.push_quad(pts[4], pts[5], pts[6], pts[7], fill, mat); // front +Z
            self.push_quad(pts[1], pts[0], pts[3], pts[2], fill, mat); // back -Z
            self.push_quad(pts[5], pts[1], pts[2], pts[6], fill, mat); // right +X
            self.push_quad(pts[0], pts[4], pts[7], pts[3], fill, mat); // left -X
            self.push_quad(pts[7], pts[6], pts[2], pts[3], fill, mat); // top +Y
            self.push_quad(pts[0], pts[1], pts[5], pts[4], fill, mat); // bottom -Y
        }

        if draw_edges {
            let edges = [(0,1),(1,2),(2,3),(3,0),(4,5),(5,6),(6,7),(7,4),(0,4),(1,5),(2,6),(3,7)];
            for (i, j) in edges {
                self.add_line(pts[i], pts[j], edge);
            }
        }
    }

    pub fn add_box_outline(&mut self, xform: Mat4, size: Vec3, edge: [f32; 4]) {
        self.add_box_ex(xform, size, [0.0; 4], edge, MatProps::matte_wood(), false, true);
    }

    pub fn add_prism_y_ex(
        &mut self,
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
        if pts_2d.len() < 3 { return; }
        let n = pts_2d.len();
        let cx = pts_2d.iter().map(|p| p.0).sum::<f32>() / n as f32;
        let cz = pts_2d.iter().map(|p| p.1).sum::<f32>() / n as f32;
        let top_c = xform.transform_point3(Vec3::new(cx, y_top, cz));
        let bot_c = xform.transform_point3(Vec3::new(cx, y_top - depth, cz));
        let n_up = xform.transform_vector3(Vec3::Y).normalize_or_zero();
        let n_dn = -n_up;

        for i in 0..n {
            let a = pts_2d[i];
            let b = pts_2d[(i + 1) % n];
            let ta = xform.transform_point3(Vec3::new(a.0, y_top, a.1));
            let tb = xform.transform_point3(Vec3::new(b.0, y_top, b.1));
            let ba = xform.transform_point3(Vec3::new(a.0, y_top - depth, a.1));
            let bb = xform.transform_point3(Vec3::new(b.0, y_top - depth, b.1));
            if draw_fill {
                self.push_tri(top_c, tb, ta, n_up, fill, mat);
                self.push_tri(bot_c, ba, bb, n_dn, fill, mat);
                self.push_quad(ta, tb, bb, ba, fill, mat);
            }
            if draw_edges {
                self.add_line(ta, tb, edge);
                self.add_line(ba, bb, edge);
                self.add_line(ta, ba, edge);
            }
        }
    }

    pub fn add_prism_xy_ex(
        &mut self,
        xform: Mat4,
        pts_2d: &[(f32, f32)],
        depth: f32,
        fill: [f32; 4],
        edge: [f32; 4],
        mat: MatProps,
        draw_fill: bool,
        draw_edges: bool,
    ) {
        if pts_2d.len() < 3 { return; }
        let n = pts_2d.len();
        let cx = pts_2d.iter().map(|p| p.0).sum::<f32>() / n as f32;
        let cy = pts_2d.iter().map(|p| p.1).sum::<f32>() / n as f32;
        let fc = xform.transform_point3(Vec3::new(cx, cy, depth));
        let bc = xform.transform_point3(Vec3::new(cx, cy, 0.0));
        let n_f = xform.transform_vector3(Vec3::Z).normalize_or_zero();
        let n_b = -n_f;
        for i in 0..n {
            let a = pts_2d[i];
            let b = pts_2d[(i + 1) % n];
            let fa = xform.transform_point3(Vec3::new(a.0, a.1, depth));
            let fb = xform.transform_point3(Vec3::new(b.0, b.1, depth));
            let ba = xform.transform_point3(Vec3::new(a.0, a.1, 0.0));
            let bb = xform.transform_point3(Vec3::new(b.0, b.1, 0.0));
            if draw_fill {
                self.push_tri(fc, fa, fb, n_f, fill, mat);
                self.push_tri(bc, bb, ba, n_b, fill, mat);
                self.push_quad(ba, bb, fb, fa, fill, mat);
            }
            if draw_edges {
                self.add_line(fa, fb, edge);
                self.add_line(ba, bb, edge);
                self.add_line(fa, ba, edge);
            }
        }
    }

    /// Adds a soft-feathered contact shadow quad + fade skirt on the floor at y = 0.0025m.
    pub fn add_floor_shadow(&mut self, cx: f32, cz: f32, w: f32, d: f32, rot_y: f32, alpha: f32) {
        let y = 0.0025_f32;
        let xf = Mat4::from_translation(Vec3::new(cx, y, cz)) * Mat4::from_rotation_y(rot_y);
        let hx = w * 0.5;
        let hz = d * 0.5;
        let feather = 0.14_f32;
        let inner = [
            Vec3::new(-hx, 0.0, -hz), Vec3::new(hx, 0.0, -hz),
            Vec3::new(hx, 0.0,  hz),  Vec3::new(-hx, 0.0,  hz),
        ].map(|p| xf.transform_point3(p));
        let outer = [
            Vec3::new(-hx - feather, 0.0, -hz - feather), Vec3::new(hx + feather, 0.0, -hz - feather),
            Vec3::new(hx + feather, 0.0,  hz + feather),  Vec3::new(-hx - feather, 0.0,  hz + feather),
        ].map(|p| xf.transform_point3(p));

        let c_in = [0.06, 0.07, 0.10, alpha];
        let c_out = [0.06, 0.07, 0.10, 0.0];
        let n = [0.0, 1.0, 0.0];
        let m = [1.0, 0.0, 0.0, 0.0];
        let mut push_v = |p: Vec3, col: [f32; 4]| {
            self.shadow_verts.push(Vert { pos: p.to_array(), normal: n, color: col, mat: m, uv: [0.5, 0.5] });
        };

        // Inner dark footprint
        push_v(inner[0], c_in); push_v(inner[1], c_in); push_v(inner[2], c_in);
        push_v(inner[0], c_in); push_v(inner[2], c_in); push_v(inner[3], c_in);

        // Outer feathered fade skirt
        for i in 0..4 {
            let j = (i + 1) % 4;
            push_v(inner[i], c_in);  push_v(outer[i], c_out); push_v(outer[j], c_out);
            push_v(inner[i], c_in);  push_v(outer[j], c_out); push_v(inner[j], c_in);
        }
    }
}

struct GlPipeline {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_vp: Option<glow::UniformLocation>,
    u_light: Option<glow::UniformLocation>,
    u_eye: Option<glow::UniformLocation>,
    u_mode: Option<glow::UniformLocation>,
    u_room_h: Option<glow::UniformLocation>,
    u_ndc_pass: Option<glow::UniformLocation>,
    u_sun_tint: Option<glow::UniformLocation>,
    u_ambient_tint: Option<glow::UniformLocation>,
    u_exposure: Option<glow::UniformLocation>,
    u_led_boost: Option<glow::UniformLocation>,
}

pub struct GlRenderer {
    pipeline: Option<GlPipeline>,
}

const VS: &str = r#"#version 330 core
layout (location = 0) in vec3 a_pos;
layout (location = 1) in vec3 a_norm;
layout (location = 2) in vec4 a_col;
layout (location = 3) in vec4 a_mat;
layout (location = 4) in vec2 a_uv;
uniform mat4 u_vp;
uniform int u_ndc_pass;
out vec3 v_world;
out vec3 v_norm;
out vec4 v_col;
out vec4 v_mat;
out vec2 v_uv;
void main() {
    v_world = a_pos;
    v_norm = a_norm;
    v_col = a_col;
    v_mat = a_mat;
    v_uv = a_uv;
    if (u_ndc_pass == 1) {
        gl_Position = vec4(a_pos.xy, 0.999, 1.0);
    } else {
        gl_Position = u_vp * vec4(a_pos, 1.0);
    }
}
"#;

const FS: &str = r#"#version 330 core
in vec3 v_world;
in vec3 v_norm;
in vec4 v_col;
in vec4 v_mat;
in vec2 v_uv;
uniform vec3 u_light;
uniform vec3 u_eye;
uniform int u_mode;
uniform float u_room_h;
uniform vec3 u_sun_tint;
uniform vec3 u_ambient_tint;
uniform float u_exposure;
uniform float u_led_boost;
out vec4 frag_col;

vec3 aces_tonemap(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}

float panel_edge_seam(vec2 uv, float strength) {
    if (strength <= 0.001) {
        return 0.0;
    }
    vec2 d = min(uv, vec2(1.0) - uv);
    vec2 fw = max(fwidth(uv), vec2(1e-4));
    vec2 edge_px = d / fw;
    float min_px = min(edge_px.x, edge_px.y);
    float size_fade = 1.0 - smoothstep(0.18, 0.34, max(fw.x, fw.y));
    return (1.0 - smoothstep(0.55, 1.45, min_px)) * size_fade * strength;
}

void main() {
    if (u_mode == 0) {
        frag_col = v_col;
        return;
    }

    vec3 n = normalize(v_norm);
    if (!gl_FrontFacing) {
        n = -n;
    }
    vec3 L = normalize(u_light);
    vec3 V = normalize(u_eye - v_world);

    if (u_mode == 1) {
        if (v_mat.z >= 3.5) {
            vec3 led_col = clamp(v_col.rgb * vec3(1.06, 0.96, 0.78) * u_led_boost * max(u_exposure, 0.85), 0.0, 1.0);
            frag_col = vec4(led_col, v_col.a);
            return;
        }
        // Crisp directional CAD / Solid shading + soft interior camera bounce so open cabinet interiors are never dark
        // Near-white face dampening + highlight rolloff prevents white tall cabinets from blowing out to flat #FFFFFF
        vec3 L2 = normalize(vec3(-L.x, 0.40, -L.z));
        float key = max(dot(n, L), 0.0);
        float fill = max(dot(n, L2), 0.0) * 0.18;
        float cam_bounce = max(dot(n, V), 0.0) * 0.16;
        float hemi = mix(0.42, 0.56, n.y * 0.5 + 0.5);
        float luma = dot(v_col.rgb, vec3(0.299, 0.587, 0.114));
        float white_damp = mix(1.0, 0.89, smoothstep(0.74, 0.96, luma));
        vec3 H = normalize(L + V);
        float spec = pow(max(dot(n, H), 0.0), 32.0) * (0.04 + 0.26 * v_mat.y);
        float cam_glint = pow(max(dot(n, V), 0.0), 14.0) * (0.02 + 0.20 * v_mat.y);
        vec3 env_metal = mix(vec3(0.42, 0.46, 0.52), vec3(0.84, 0.88, 0.94), n.y * 0.5 + 0.5) * v_mat.y * 0.24 * u_ambient_tint;
        vec3 cad_sun = mix(vec3(1.0), u_sun_tint, 0.55);
        vec3 cad_amb = mix(vec3(1.0), u_ambient_tint, 0.60);
        vec3 col = v_col.rgb * white_damp * (cad_amb * (hemi + fill + cam_bounce) + cad_sun * (key * 0.44)) + env_metal + vec3(spec + cam_glint) * cad_sun;
        col *= mix(1.0, u_exposure, 0.75);
        vec3 over = max(col - vec3(0.88), vec3(0.0));
        col = min(col, vec3(0.88)) + over / (vec3(1.0) + over * 2.6);
        float seam = panel_edge_seam(v_uv, v_mat.w);
        vec3 seam_col = mix(col * 0.62, vec3(0.32, 0.36, 0.42), 0.45);
        col = mix(col, seam_col, seam);
        frag_col = vec4(clamp(col, 0.0, 1.0), v_col.a);
        return;
    }

    // Studio Render mode (u_mode == 2): enhanced PBR + micro-bump wood + marble vein roughness + hemisphere IBL + contact AO + ACES
    vec3 albedo = v_col.rgb;
    float roughness = clamp(v_mat.x, 0.06, 0.95);
    float metallic = clamp(v_mat.y, 0.0, 1.0);
    float pat = v_mat.z;

    if (pat >= 3.5) {
        // Emissive under-cabinet / wardrobe LED channel strip (boosted dramatically in NightLed preset)
        vec3 led_hdr = albedo * vec3(1.12, 0.95, 0.72) * u_led_boost * 1.45 * max(u_exposure, 0.85);
        frag_col = vec4(aces_tonemap(led_hdr), v_col.a);
        return;
    }

    if (pat > 0.5 && pat < 1.5) {
        // Procedural wood grain + micro-bump normal perturbation & subtle roughness variation
        float coord = (abs(n.y) > 0.6) ? (v_world.x * 1.4 + v_world.z * 0.15) : (v_world.x * 1.3 + v_world.z * 1.3);
        float phase = coord * 28.0 + sin(v_world.y * 5.0 + coord * 4.0) * 0.9;
        float w1 = sin(phase);
        float w2 = sin(coord * 72.0 + v_world.y * 3.0) * 0.4;
        float g = (w1 * 0.65 + w2 * 0.35) * 0.075;
        albedo = clamp(albedo * (1.0 + g) + vec3(g * 0.08, g * 0.03, -g * 0.05), 0.0, 1.0);
        // Micro-bump derivative perpendicular to grain fibers
        float dg = cos(phase) * 0.65 + cos(coord * 72.0 + v_world.y * 3.0) * 0.55;
        vec3 ref_axis = (abs(n.y) > 0.6) ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
        vec3 tangent = normalize(cross(ref_axis, n));
        n = normalize(n + tangent * (dg * 0.048));
        roughness = clamp(roughness - g * 0.38, 0.14, 0.88);
    } else if (pat >= 1.5 && pat < 2.5) {
        // Procedural quartz/marble countertop veining with roughness contrast (polished stone vs. matte mineral vein)
        float u = v_world.x * 2.2 + v_world.z * 1.7 + v_world.y * 0.8;
        float vein_wave = sin(u * 3.8 + sin(u * 8.5) * 0.7);
        float vein = pow(abs(vein_wave), 14.0);
        float fine_vein = pow(abs(sin(u * 9.2 - sin(u * 4.1) * 1.1)), 22.0) * 0.45;
        float vein_mask = clamp(vein + fine_vein, 0.0, 1.0);
        albedo = mix(albedo, albedo * 0.76, vein_mask * 0.58);
        roughness = clamp(mix(max(roughness - 0.05, 0.08), min(roughness + 0.28, 0.68), vein_mask * 0.82), 0.07, 0.85);
    } else if (pat >= 2.5 && pat < 3.5) {
        // Procedural 60x60cm porcelain floor tile grid
        vec2 tcoord = v_world.xz / 0.60;
        vec2 f = fract(tcoord);
        float gx = smoothstep(0.0, 0.012, f.x) * smoothstep(0.0, 0.012, 1.0 - f.x);
        float gz = smoothstep(0.0, 0.012, f.y) * smoothstep(0.0, 0.012, 1.0 - f.y);
        float grout = gx * gz;
        vec2 tid = floor(tcoord);
        float vary = fract(sin(dot(tid, vec2(12.9898, 78.233))) * 43758.5453) * 0.06 - 0.03;
        albedo = mix(vec3(0.56, 0.54, 0.50), clamp(albedo + vec3(vary), 0.0, 1.0), grout);
        roughness = mix(0.85, roughness, grout);
    }

    // Gentle highlight protection on near-white melamine/lacquer surfaces so face planes retain clear contrast
    float albedo_luma = dot(albedo, vec3(0.299, 0.587, 0.114));
    vec3 eff_albedo = albedo * mix(1.0, 0.85, smoothstep(0.74, 0.97, albedo_luma));

    // 3-point studio lighting (warm key, cool window fill, subtle architectural rim)
    vec3 L_fill = normalize(vec3(-0.70, 0.48, 0.25));
    vec3 L_rim = normalize(vec3(0.05, 0.55, -0.85));

    float key_d = max(dot(n, L), 0.0);
    float fill_d = max(dot(n, L_fill), 0.0);
    float rim_d = max(dot(n, L_rim), 0.0);

    vec3 key_col = u_sun_tint * key_d * 0.74;
    vec3 fill_col = vec3(0.75, 0.86, 1.03) * u_ambient_tint * fill_d * 0.34;
    vec3 rim_col = vec3(0.96, 0.97, 1.00) * u_ambient_tint * rim_d * 0.20;
    vec3 interior_bounce = vec3(0.96, 0.97, 1.00) * u_ambient_tint * max(dot(n, V), 0.0) * 0.16;

    // Warm under-cabinet LED ambient spill when NightLed / Evening LED boost is active
    float led_band = smoothstep(0.55, 0.95, v_world.y) * (1.0 - smoothstep(1.35, 1.75, v_world.y));
    vec3 led_spill = vec3(1.0, 0.82, 0.54) * max(u_led_boost - 1.0, 0.0) * 0.28 * led_band;

    // Warm sky / cool floor hemisphere IBL bounce for architectural depth
    float hemi_t = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 cool_floor_ibl = vec3(0.27, 0.31, 0.37) * u_ambient_tint;
    vec3 warm_sky_ibl = vec3(0.52, 0.49, 0.45) * u_ambient_tint;
    vec3 hemi = mix(cool_floor_ibl, warm_sky_ibl, hemi_t);

    // PBR-inspired specular + Fresnel + reflected warm-sky/cool-floor IBL bounce
    float shininess = mix(148.0, 12.0, roughness * roughness);
    vec3 H = normalize(L + V);
    float spec_term = pow(max(dot(n, H), 0.0), shininess);
    float spec_str = mix(0.05, 0.90, metallic) * (1.0 - roughness * 0.65);
    vec3 spec_tint = mix(u_sun_tint, eff_albedo, metallic);
    vec3 spec = spec_tint * spec_term * spec_str * 1.12;

    vec3 R = reflect(-V, n);
    float r_t = clamp(R.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 ibl_refl = mix(vec3(0.32, 0.37, 0.45), vec3(0.98, 0.93, 0.86), r_t) * u_ambient_tint;
    float fres = pow(1.0 - max(dot(n, V), 0.0), 4.0) * (0.12 + 0.36 * metallic) * (1.0 - roughness * 0.62);
    vec3 fres_col = mix(ibl_refl, eff_albedo, metallic) * fres;
    vec3 env_metal = ibl_refl * metallic * (0.38 * (1.0 - roughness * 0.45));

    // Soft height-based floor-contact AO (grounds base cabinets & plinths) + ceiling-cove AO
    float ao_floor = mix(0.70, 1.0, smoothstep(0.0, 0.14, v_world.y));
    float ao_ceil = mix(0.86, 1.0, smoothstep(u_room_h, u_room_h - 0.20, v_world.y));
    float ao = ao_floor * ao_ceil;

    vec3 diff = eff_albedo * (1.0 - metallic * 0.45) * (hemi + key_col + fill_col + rim_col + interior_bounce + led_spill);
    vec3 hdr = (diff + env_metal + spec + fres_col) * ao;
    vec3 mapped = aces_tonemap(hdr * 0.98 * u_exposure);
    float seam = panel_edge_seam(v_uv, v_mat.w);
    vec3 seam_col = mix(mapped * 0.68, vec3(0.36, 0.40, 0.46), 0.40);
    mapped = mix(mapped, seam_col, seam);
    frag_col = vec4(mapped, v_col.a);
}
"#;

impl GlRenderer {
    pub fn try_new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let program = gl
                .create_program()
                .map_err(|e| format!("GL create_program failed: {}", e))?;

            let vs = match gl.create_shader(glow::VERTEX_SHADER) {
                Ok(s) => s,
                Err(e) => {
                    gl.delete_program(program);
                    return Err(format!("GL create_shader(VS) failed: {}", e));
                }
            };
            gl.shader_source(vs, VS);
            gl.compile_shader(vs);
            if !gl.get_shader_compile_status(vs) {
                let log = gl.get_shader_info_log(vs);
                gl.delete_shader(vs);
                gl.delete_program(program);
                return Err(format!("VS compile error: {}", log));
            }

            let fs = match gl.create_shader(glow::FRAGMENT_SHADER) {
                Ok(s) => s,
                Err(e) => {
                    gl.delete_shader(vs);
                    gl.delete_program(program);
                    return Err(format!("GL create_shader(FS) failed: {}", e));
                }
            };
            gl.shader_source(fs, FS);
            gl.compile_shader(fs);
            if !gl.get_shader_compile_status(fs) {
                let log = gl.get_shader_info_log(fs);
                gl.delete_shader(vs);
                gl.delete_shader(fs);
                gl.delete_program(program);
                return Err(format!("FS compile error: {}", log));
            }

            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(format!("Program link error: {}", log));
            }

            let vao = match gl.create_vertex_array() {
                Ok(v) => v,
                Err(e) => {
                    gl.delete_program(program);
                    return Err(format!("GL create_vertex_array failed: {}", e));
                }
            };
            let vbo = match gl.create_buffer() {
                Ok(b) => b,
                Err(e) => {
                    gl.delete_vertex_array(vao);
                    gl.delete_program(program);
                    return Err(format!("GL create_buffer failed: {}", e));
                }
            };

            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            let stride = std::mem::size_of::<Vert>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 24);
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 4, glow::FLOAT, false, stride, 40);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 2, glow::FLOAT, false, stride, 56);
            gl.bind_vertex_array(None);

            let u_vp = gl.get_uniform_location(program, "u_vp");
            let u_light = gl.get_uniform_location(program, "u_light");
            let u_eye = gl.get_uniform_location(program, "u_eye");
            let u_mode = gl.get_uniform_location(program, "u_mode");
            let u_room_h = gl.get_uniform_location(program, "u_room_h");
            let u_ndc_pass = gl.get_uniform_location(program, "u_ndc_pass");
            let u_sun_tint = gl.get_uniform_location(program, "u_sun_tint");
            let u_ambient_tint = gl.get_uniform_location(program, "u_ambient_tint");
            let u_exposure = gl.get_uniform_location(program, "u_exposure");
            let u_led_boost = gl.get_uniform_location(program, "u_led_boost");
            Ok(Self {
                pipeline: Some(GlPipeline {
                    program,
                    vao,
                    vbo,
                    u_vp,
                    u_light,
                    u_eye,
                    u_mode,
                    u_room_h,
                    u_ndc_pass,
                    u_sun_tint,
                    u_ambient_tint,
                    u_exposure,
                    u_led_boost,
                }),
            })
        }
    }

    pub fn new(gl: &glow::Context) -> Self {
        match Self::try_new(gl) {
            Ok(renderer) => renderer,
            Err(err) => {
                eprintln!("[FurniCAD GL] 3D renderer disabled due to OpenGL error: {}", err);
                Self { pipeline: None }
            }
        }
    }

    unsafe fn upload_and_draw(gl: &glow::Context, verts: &[Vert], mode: u32) {
        if verts.is_empty() { return; }
        let bytes = std::slice::from_raw_parts(
            verts.as_ptr() as *const u8,
            std::mem::size_of_val(verts),
        );
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
        gl.draw_arrays(mode, 0, verts.len() as i32);
    }

    pub fn paint(&self, gl: &glow::Context, scene: &GlSceneData) {
        let Some(pipe) = self.pipeline.as_ref() else {
            return;
        };
        unsafe {
            gl.disable(glow::CULL_FACE);
            gl.depth_mask(true);
            gl.depth_range_f32(0.0, 1.0);
            gl.clear_depth_f32(1.0);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            gl.use_program(Some(pipe.program));
            gl.uniform_matrix_4_f32_slice(pipe.u_vp.as_ref(), false, &scene.vp.to_cols_array());
            gl.uniform_3_f32(pipe.u_light.as_ref(), scene.light_dir.x, scene.light_dir.y, scene.light_dir.z);
            gl.uniform_3_f32(pipe.u_eye.as_ref(), scene.eye_pos.x, scene.eye_pos.y, scene.eye_pos.z);
            gl.uniform_1_f32(pipe.u_room_h.as_ref(), scene.room_height);
            gl.uniform_3_f32(pipe.u_sun_tint.as_ref(), scene.sun_tint[0], scene.sun_tint[1], scene.sun_tint[2]);
            gl.uniform_3_f32(pipe.u_ambient_tint.as_ref(), scene.ambient_tint[0], scene.ambient_tint[1], scene.ambient_tint[2]);
            gl.uniform_1_f32(pipe.u_exposure.as_ref(), scene.exposure);
            gl.uniform_1_f32(pipe.u_led_boost.as_ref(), scene.led_boost);
            gl.bind_vertex_array(Some(pipe.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(pipe.vbo));

            // Pass 0: Optional NDC Sky Gradient (Studio Render backdrop)
            if let (Some(top), Some(bot)) = (scene.sky_top, scene.sky_bottom) {
                gl.disable(glow::DEPTH_TEST);
                gl.depth_mask(false);
                gl.uniform_1_i32(pipe.u_ndc_pass.as_ref(), 1);
                gl.uniform_1_i32(pipe.u_mode.as_ref(), 0);
                let n = [0.0, 0.0, 1.0];
                let m = [1.0, 0.0, 0.0, 0.0];
                let uv = [0.5, 0.5];
                let sky = [
                    Vert { pos: [-1.0, -1.0, 0.0], normal: n, color: bot, mat: m, uv },
                    Vert { pos: [ 1.0, -1.0, 0.0], normal: n, color: bot, mat: m, uv },
                    Vert { pos: [ 1.0,  1.0, 0.0], normal: n, color: top, mat: m, uv },
                    Vert { pos: [-1.0, -1.0, 0.0], normal: n, color: bot, mat: m, uv },
                    Vert { pos: [ 1.0,  1.0, 0.0], normal: n, color: top, mat: m, uv },
                    Vert { pos: [-1.0,  1.0, 0.0], normal: n, color: top, mat: m, uv },
                ];
                Self::upload_and_draw(gl, &sky, glow::TRIANGLES);
            }

            gl.uniform_1_i32(pipe.u_ndc_pass.as_ref(), 0);
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);

            // Pass 1: Opaque geometry (with polygon offset when lines exist to avoid z-fighting)
            if !scene.opaque_verts.is_empty() {
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
                if !scene.line_verts.is_empty() {
                    gl.enable(glow::POLYGON_OFFSET_FILL);
                    gl.polygon_offset(1.0, 1.0);
                }
                gl.uniform_1_i32(pipe.u_mode.as_ref(), scene.render_mode);
                Self::upload_and_draw(gl, &scene.opaque_verts, glow::TRIANGLES);
                gl.disable(glow::POLYGON_OFFSET_FILL);
            }

            // Re-enable alpha blending for shadows, transparent glass/X-Ray, and lines
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            // Pass 2: Soft floor contact shadows
            if !scene.shadow_verts.is_empty() {
                gl.depth_mask(false);
                gl.uniform_1_i32(pipe.u_mode.as_ref(), 0);
                Self::upload_and_draw(gl, &scene.shadow_verts, glow::TRIANGLES);
            }

            // Pass 3: Transparent geometry (windows, glass doors)
            if !scene.transparent_verts.is_empty() {
                gl.depth_mask(false);
                gl.uniform_1_i32(pipe.u_mode.as_ref(), scene.render_mode);
                Self::upload_and_draw(gl, &scene.transparent_verts, glow::TRIANGLES);
            }

            // Pass 4: Lines (wireframe / CAD edges / selection outline / grid)
            if !scene.line_verts.is_empty() {
                gl.depth_mask(false);
                gl.uniform_1_i32(pipe.u_mode.as_ref(), 0);
                Self::upload_and_draw(gl, &scene.line_verts, glow::LINES);
            }

            gl.depth_mask(true);
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.disable(glow::DEPTH_TEST);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }
}

pub fn capture_viewport_png(gl: &glow::Context, x: i32, y: i32, w: i32, h: i32, path: &Path) -> Result<(), String> {
    if w <= 0 || h <= 0 {
        return Err("Geçersiz viewport boyutu.".into());
    }
    let mut raw = vec![0u8; (w as usize) * (h as usize) * 4];
    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(x, y, w, h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut raw)));
    }
    // Flip rows vertically (OpenGL origin is bottom-left, PNG is top-left)
    let row_bytes = (w as usize) * 4;
    let mut flipped = vec![0u8; raw.len()];
    for row in 0..(h as usize) {
        let src_start = ((h as usize) - 1 - row) * row_bytes;
        let dst_start = row * row_bytes;
        flipped[dst_start..dst_start + row_bytes].copy_from_slice(&raw[src_start..src_start + row_bytes]);
    }
    let file = File::create(path).map_err(|e| format!("Dosya oluşturulamadı: {}", e))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| format!("PNG başlık hatası: {}", e))?;
    writer.write_image_data(&flipped).map_err(|e| format!("PNG yazma hatası: {}", e))?;
    Ok(())
}
