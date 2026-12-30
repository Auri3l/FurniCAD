mod context_menu;
mod picking;
mod scene;

pub(crate) use context_menu::render_cabinet_subpart_context_menu;
#[allow(unused_imports)]
pub use picking::{
    exploded_part_offset_m, pick_3d, pick_3d_subpart, pick_3d_with_t, pick_3d_with_wall_mode,
    ray_aabb_intersect, screen_to_ray, subpart_role_label,
};
#[allow(unused_imports)]
pub use scene::{build_gl_scene, build_gl_scene_ex};

use picking::ray_plane_y;
use super::app_state::{AppState, AppTab, RenderMode3D, Selection, WallDisplayMode};
use super::cad_camera::{render_viewcube_gizmo, CadCamera, CadNavPreset, ProjectionMode};
use super::gl3d::{GlRenderer, GlSceneData, LightingPreset};
use crate::core::i18n::{is_en, tr};
use crate::core::module_analysis::analyze_single_module;
use crate::core::room_engine::*;
use crate::core::types::*;
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Vec2};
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
    pub(super) context_menu_open: bool,
    pub(super) context_menu_pos: Pos2,
    pub(super) context_target: Selection,
    pub(super) context_subpart: Option<Part3DRole>,
    pub(super) context_subpart_is_left: Option<bool>,
    hood_bar_rect: Option<Rect>,
    analysis_hud_rect: Option<Rect>,
    analysis_hud_collapsed: bool,
    last_isolated_cab: Option<String>,
    renderer: Option<Arc<Mutex<GlRenderer>>>,
    pending_screenshot: Option<PathBuf>,
    screenshot_result: Arc<Mutex<Option<Result<String, String>>>>,
    pub lighting_preset: LightingPreset,
    pub lighting_exposure: f32,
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
            analysis_hud_rect: None,
            analysis_hud_collapsed: false,
            last_isolated_cab: None,
            renderer: None,
            pending_screenshot: None,
            screenshot_result: Arc::new(Mutex::new(None)),
            lighting_preset: LightingPreset::Daylight,
            lighting_exposure: 1.0,
        }
    }
}


#[derive(Clone, Copy)]
pub(super) struct VpChromePalette {
    pub(super) dark: bool,
    pub(super) toolbar_bg: Color32,
    pub(super) toolbar_border: Color32,
    pub(super) popup_bg: Color32,
    pub(super) popup_border: Color32,
    pub(super) card_bg: Color32,
    pub(super) card_border: Color32,
    pub(super) badge_bg: Color32,
    pub(super) chip_bg: Color32,
    pub(super) chip_border: Color32,
    pub(super) chip_text: Color32,
    pub(super) text_primary: Color32,
    pub(super) text_muted: Color32,
    pub(super) accent: Color32,
    pub(super) cyan: Color32,
    pub(super) emerald: Color32,
    pub(super) indigo: Color32,
    pub(super) danger: Color32,
    pub(super) status_bg: Color32,
    pub(super) status_border: Color32,
    pub(super) status_text: Color32,
    pub(super) warn_text: Color32,
    pub(super) canvas_cad_bg: Color32,
}

impl VpChromePalette {
    pub(super) fn from_dark(dark: bool) -> Self {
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


fn fit_camera_to_cabinet(vp: &mut Viewport3DState, cab: &CabinetModule, aspect: f32) {
    const S: f32 = 0.001;
    let bb = cabinet_world_aabb(cab);
    let min_v = Vec3::new(bb.min_x * S, bb.min_y * S, bb.min_z * S);
    let max_v = Vec3::new(bb.max_x * S, bb.max_y * S, bb.max_z * S);
    let pad = (max_v - min_v) * 0.06;
    vp.cam.fit_bounds(min_v - pad, max_v + pad, aspect);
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
    let taken_res = vp.screenshot_result.lock().unwrap_or_else(|e| e.into_inner()).take();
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

        // Group 4: Scene Toggles (3-state Wall Mode + MEP + Countertop + X-Ray + Single Module Analysis)
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (wm, lbl, tip) in [
                (
                    WallDisplayMode::Full,
                    tr("Tam", "Full"),
                    tr("Duvarları tam yükseklikte göster", "Show full-height walls"),
                ),
                (
                    WallDisplayMode::HalfHeight,
                    tr("½ Duvar", "½ Wall"),
                    tr("Yarım boy (%50) kesit duvarlar — 360° kolay inceleme", "Half-height (50%) cutaway walls — easy 360° inspection"),
                ),
                (
                    WallDisplayMode::Hidden,
                    tr("Gizle", "Hide"),
                    tr("Duvarları ve zemini gizle", "Hide walls and floor"),
                ),
            ] {
                if ui
                    .selectable_label(st.wall_display_mode == wm, lbl)
                    .on_hover_text(tip)
                    .clicked()
                {
                    st.set_wall_display_mode(wm);
                }
            }
            ui.separator();
            ui.toggle_value(&mut st.show_fixtures, tr("Tesisat", "MEP")).on_hover_text(tr("Pencere, kapı ve tesisatları göster/gizle", "Show/hide windows, doors, and utilities"));
            ui.checkbox(&mut st.show_countertop, tr("Tezgah", "Countertop"))
                .on_hover_text(tr("Tezgah ve süpürgeliği göster/gizle (üst 10cm kayıtları görmek için kapatabilirsiniz)", "Show/hide countertop and backsplash (toggle off to inspect top 100mm rails)"));
            ui.toggle_value(&mut st.xray_doors, tr("Röntgen", "X-Ray")).on_hover_text(tr("Kapakları şeffaf yap (iç rafları ve bölmeleri gör)", "Make doors transparent (inspect interior shelves & compartments)"));
            if st.selected_cabinet_id().is_some() {
                ui.separator();
                let iso_on = st.isolate_selected_module;
                let iso_btn = egui::Button::new(
                    egui::RichText::new(tr("Tekil Analiz", "Analyze"))
                        .strong()
                        .size(11.0)
                        .color(if iso_on { Color32::WHITE } else { pal.text_primary }),
                )
                .fill(if iso_on { pal.cyan } else { pal.chip_bg })
                .stroke(egui::Stroke::new(1.0_f32, if iso_on { pal.cyan } else { pal.chip_border }))
                .corner_radius(3.0);
                if ui
                    .add(iso_btn)
                    .on_hover_text(tr(
                        "Seçili modülü stüdyoda izole et ve canlı mühendislik analizini göster (Esc: çık)",
                        "Isolate selected module in studio and show live engineering analysis (Esc: exit)",
                    ))
                    .clicked()
                {
                    st.isolate_selected_module = !st.isolate_selected_module;
                }
            }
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

        // Dynamic Lighting Studio (#48): Daylight | WarmEvening | NightLed | ShowroomBright + Exposure
        grp_frame().show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            ui.label(egui::RichText::new(tr("Işık:", "Light:")).size(11.0).color(pal.text_muted));
            for preset in LightingPreset::ALL {
                let tip = match preset {
                    LightingPreset::Daylight => tr("Doğal gündüz pencere ışığı", "Crisp natural window daylight"),
                    LightingPreset::WarmEvening => tr("Sıcak akşamüstü altın saat ışığı", "Warm golden-hour evening key light"),
                    LightingPreset::NightLed => tr("Gece ay ışığı + parlak dolap altı LED vurgu", "Cool night moonlight + boosted warm under-cabinet LED glow"),
                    LightingPreset::ShowroomBright => tr("Yüksek aydınlıklı mimari showroom sunumu", "High-key bright architectural showroom showcase"),
                };
                if ui
                    .selectable_label(vp.lighting_preset == preset, preset.label())
                    .on_hover_text(tip)
                    .clicked()
                {
                    vp.lighting_preset = preset;
                    vp.lighting_exposure = preset.params().default_exposure;
                }
            }
            ui.add(
                egui::DragValue::new(&mut vp.lighting_exposure)
                    .range(0.65..=1.55)
                    .speed(0.02)
                    .fixed_decimals(2)
                    .prefix(tr("Pozlama ", "Exp ")),
            )
            .on_hover_text(tr("Dinamik sahne pozlama çarpanı (0.65 - 1.55)", "Dynamic scene exposure multiplier (0.65 - 1.55)"));
        });
    });

    // Compute remaining space AFTER the toolbar has wrapped & laid out, reserving exact height for bottom hint bar
    let rem = ui.available_size();
    let hint_h = 20.0_f32;
    let canvas_size = Vec2::new(rem.x.max(200.0), (rem.y - hint_h - 4.0).max(160.0));
    let aspect = (canvas_size.x / canvas_size.y.max(1.0)).max(0.1);

    // Pressing Esc exits Single Module Isolation cleanly (unless context menu handles Esc first)
    if !vp.context_menu_open
        && st.isolate_selected_module
        && ui.input(|i| i.key_pressed(egui::Key::Escape))
    {
        st.isolate_selected_module = false;
    }

    let active_iso_id: Option<String> = if st.isolate_selected_module {
        st.selected_cabinet_id().map(|s| s.to_string())
    } else {
        None
    };
    if st.isolate_selected_module && active_iso_id.is_none() {
        st.isolate_selected_module = false;
    }

    // Automatically fit 3D camera tightly around isolated cabinet on activation / switch
    if active_iso_id != vp.last_isolated_cab {
        if let Some(ref cid) = active_iso_id {
            if let Some(cab) = st
                .active_project()
                .and_then(|p| p.design.cabinets.iter().find(|c| &c.id == cid))
            {
                fit_camera_to_cabinet(vp, cab, aspect);
            }
        }
        vp.last_isolated_cab = active_iso_id.clone();
    }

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
    let over_analysis_hud = pointer_pos
        .and_then(|p| vp.analysis_hud_rect.map(|r| r.contains(p)))
        .unwrap_or(false);
    let over_gizmo = over_hood_bar
        || over_analysis_hud
        || pointer_pos.map(|p| gizmo_guard.contains(p)).unwrap_or(false);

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
                st.hovered = pick_3d_with_wall_mode(
                    &ray,
                    &p.design,
                    st.wall_display_mode,
                    active_iso_id.as_deref(),
                )
                .0;
            }
        }
    }

    // Single left-click selection (supports Ctrl/Shift multi-select in 3D + Wall clicking!)
    if !over_gizmo && resp.clicked_by(egui::PointerButton::Primary) {
        vp.context_menu_open = false;
        if let Some(pp) = resp.interact_pointer_pos() {
            let ray = screen_to_ray(pp, rect, inv_vp);
            let picked = st
                .active_project()
                .map(|p| {
                    pick_3d_with_wall_mode(
                        &ray,
                        &p.design,
                        st.wall_display_mode,
                        active_iso_id.as_deref(),
                    )
                    .0
                })
                .unwrap_or(Selection::None);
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
                Selection::Wall(id) => st.select_wall(id),
                Selection::None => {
                    if !ctrl_down && !shift_down && !st.isolate_selected_module {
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
            let picked = st
                .active_project()
                .map(|p| {
                    pick_3d_with_wall_mode(
                        &ray,
                        &p.design,
                        st.wall_display_mode,
                        active_iso_id.as_deref(),
                    )
                    .0
                })
                .unwrap_or(Selection::None);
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
                Selection::Wall(_) | Selection::None => {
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
                let picked = st
                    .active_project()
                    .map(|p| {
                        pick_3d_with_wall_mode(
                            &ray,
                            &p.design,
                            st.wall_display_mode,
                            active_iso_id.as_deref(),
                        )
                        .0
                    })
                    .unwrap_or(Selection::None);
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
                    Selection::Wall(id) => {
                        st.select_wall(id.clone());
                        vp.context_target = Selection::Wall(id);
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
                    if let (_, Some(t)) = pick_3d_with_wall_mode(
                        &ray,
                        &p.design,
                        st.wall_display_mode,
                        active_iso_id.as_deref(),
                    ) {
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

    let mut scene = if let Some(prj) = st.active_project() {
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
            st.wall_display_mode,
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
            active_iso_id.as_deref(),
        )
    } else {
        GlSceneData::new(vp_mat, eye, Vec3::new(0.45, 0.8, 0.55), 1, 2.7)
    };
    scene.apply_lighting_preset(
        vp.lighting_preset,
        vp.lighting_exposure,
        st.studio_light_deg,
        st.render_mode == RenderMode3D::StudioRender,
    );


    let cb = scene::create_gl_paint_callback(
        vp.renderer.clone(),
        scene,
        pending_shot,
        vp.screenshot_result.clone(),
    );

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
                                if context_menu::ctx_chip_btn(ui, pal, lbl, hc.style == style, pal.accent).clicked() {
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
                                if context_menu::ctx_chip_btn(ui, pal, tr("Yan Gövde", "Side Panels"), hc.include_side_panels, pal.emerald).clicked() {
                                    st.push_undo_named(tr("Davlumbaz Yan Gövde", "Hood Side Panels"));
                                    if let Some(p) = st.active_project_mut() {
                                        if let Some(c) = p.design.cabinets.iter_mut().find(|x| x.id == hood_id) {
                                            c.hood_config.include_side_panels = !c.hood_config.include_side_panels;
                                        }
                                    }
                                    changed = true;
                                }
                                if context_menu::ctx_chip_btn(ui, pal, tr("Baca Kutusu", "Chimney Box"), hc.show_chimney_box, pal.cyan).clicked() {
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
                                    if context_menu::ctx_chip_btn(ui, pal, &format!("{:.0} mm", rw), active, pal.indigo).clicked() {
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

    // Floating Single Module Analysis Live Engineering HUD (top-left when isolated)
    if let Some(ref iso_id) = active_iso_id {
        let iso_data = st.active_project().and_then(|p| {
            let idx = p.design.cabinets.iter().position(|c| &c.id == iso_id)?;
            let cab = &p.design.cabinets[idx];
            let report = analyze_single_module(
                cab,
                &p.design,
                &st.db.materials,
                &st.db.bands,
                &st.db.hardware,
                &st.db.settings,
            );
            Some((idx, report))
        });

        if let Some((cab_idx, report)) = iso_data {
            let hud_anchor = Pos2::new(rect.left() + 8.0, rect.top() + 8.0);
            let hud_max_w = 312.0_f32.min((rect.width() - 108.0).max(220.0));
            let hud_max_h = (rect.height() - 24.0).max(160.0);
            let area_resp = egui::Area::new(egui::Id::new("single_module_analysis_hud_3d"))
                .fixed_pos(hud_anchor)
                .constrain_to(rect.shrink(4.0))
                .order(egui::Order::Middle)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(pal.popup_bg)
                        .stroke(egui::Stroke::new(1.2_f32, pal.cyan))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 3],
                            blur: 10,
                            spread: 0,
                            color: Color32::from_black_alpha(if pal.dark { 112 } else { 36 }),
                        })
                        .corner_radius(5.0)
                        .inner_margin(egui::Margin::symmetric(9, 7))
                        .show(ui, |ui| {
                            ui.set_min_width(hud_max_w.min(280.0));
                            ui.set_max_width(hud_max_w);

                            // HUD Header
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(tr("Tekil Modül Analizi", "Single Module Analysis"))
                                        .strong()
                                        .size(12.0)
                                        .color(pal.cyan),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("×").size(12.0).color(pal.text_muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(tr("İzolasyondan Çık (Esc)", "Exit Isolation (Esc)"))
                                        .clicked()
                                    {
                                        st.isolate_selected_module = false;
                                    }
                                    let col_lbl = if vp.analysis_hud_collapsed { "+" } else { "−" };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new(col_lbl).strong().size(12.0).color(pal.text_muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(tr("Paneli Daralt / Genişlet", "Collapse / Expand Panel"))
                                        .clicked()
                                    {
                                        vp.analysis_hud_collapsed = !vp.analysis_hud_collapsed;
                                    }
                                });
                            });

                            if !vp.analysis_hud_collapsed {
                                ui.separator();
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(&report.module_name)
                                            .strong()
                                            .size(12.0)
                                            .color(pal.text_primary),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{:.0}×{:.0}×{:.0} mm",
                                            report.dims_mm[0], report.dims_mm[1], report.dims_mm[2]
                                        ))
                                        .size(10.5)
                                        .color(pal.text_muted),
                                    );
                                });

                                ui.add_space(3.0);
                                let scroll_max = (hud_max_h - 110.0).clamp(110.0, 380.0);
                                egui::ScrollArea::vertical()
                                    .max_height(scroll_max)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        // 2-column compact engineering KPI grid
                                        egui::Grid::new("iso_kpi_grid_3d")
                                            .num_columns(2)
                                            .spacing(Vec2::new(8.0, 3.0))
                                            .show(ui, |ui| {
                                                let kpis = [
                                                    (
                                                        tr("İç Hacim", "Int. Volume"),
                                                        format!("{:.1} L", report.internal_volume_liters),
                                                    ),
                                                    (
                                                        tr("Tahmini Ağırlık", "Est. Weight"),
                                                        format!("{:.1} kg", report.est_weight_kg),
                                                    ),
                                                    (
                                                        tr("Net Levha", "Board Area"),
                                                        format!("{:.2} m²", report.total_board_area_m2),
                                                    ),
                                                    (
                                                        tr("4-Kenar PVC", "4-Edge PVC"),
                                                        format!("{:.2} m", report.total_pvc_band_m),
                                                    ),
                                                    (
                                                        tr("CNC Delik / Kanal", "CNC Drills / Grv"),
                                                        format!("{} / {}", report.drill_count, report.groove_count),
                                                    ),
                                                    (
                                                        tr("Tahmini Maliyet", "Est. Total Cost"),
                                                        format!("{:.0} {}", report.est_total_cost, report.currency),
                                                    ),
                                                ];
                                                for (k_idx, (k, v)) in kpis.iter().enumerate() {
                                                    egui::Frame::new()
                                                        .fill(pal.card_bg)
                                                        .stroke(egui::Stroke::new(1.0_f32, pal.card_border))
                                                        .corner_radius(3.0)
                                                        .inner_margin(egui::Margin::symmetric(6, 3))
                                                        .show(ui, |ui| {
                                                            ui.set_min_width(124.0);
                                                            ui.vertical(|ui| {
                                                                ui.spacing_mut().item_spacing.y = 1.0;
                                                                ui.label(
                                                                    egui::RichText::new(*k)
                                                                        .size(9.5)
                                                                        .color(pal.text_muted),
                                                                );
                                                                ui.label(
                                                                    egui::RichText::new(v)
                                                                        .strong()
                                                                        .size(11.0)
                                                                        .color(pal.text_primary),
                                                                );
                                                            });
                                                        });
                                                    if k_idx % 2 == 1 {
                                                        ui.end_row();
                                                    }
                                                }
                                            });

                                        // Structural / Manufacturing Warnings (amber highlighted)
                                        if !report.warnings.is_empty() {
                                            ui.add_space(4.0);
                                            let warn_fill = if pal.dark {
                                                Color32::from_rgba_unmultiplied(245, 158, 11, 32)
                                            } else {
                                                Color32::from_rgb(254, 243, 199)
                                            };
                                            egui::Frame::new()
                                                .fill(warn_fill)
                                                .stroke(egui::Stroke::new(1.0_f32, pal.warn_text))
                                                .corner_radius(4.0)
                                                .inner_margin(egui::Margin::symmetric(6, 4))
                                                .show(ui, |ui| {
                                                    for w in &report.warnings {
                                                        ui.label(
                                                            egui::RichText::new(format!("[!] {}", w))
                                                                .size(10.0)
                                                                .color(pal.warn_text),
                                                        );
                                                    }
                                                });
                                        }

                                        // Engineering Highlights
                                        if !report.highlights.is_empty() {
                                            ui.add_space(3.0);
                                            for hl in &report.highlights {
                                                ui.label(
                                                    egui::RichText::new(format!("• {}", hl))
                                                        .size(10.0)
                                                        .color(pal.emerald),
                                                );
                                            }
                                        }

                                        // Collapsible Parts List
                                        ui.add_space(3.0);
                                        let parts_hdr = if is_en() {
                                            format!("Parts ({})", report.total_piece_qty)
                                        } else {
                                            format!("Parçalar ({})", report.total_piece_qty)
                                        };
                                        egui::CollapsingHeader::new(
                                            egui::RichText::new(parts_hdr).size(10.5).strong().color(pal.text_primary),
                                        )
                                        .id_salt(("iso_parts_list", iso_id))
                                        .default_open(false)
                                        .show(ui, |ui| {
                                            for pt in &report.parts_summary {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(format!(
                                                            "{}× {}",
                                                            pt.qty, pt.name
                                                        ))
                                                        .size(10.0)
                                                        .color(pal.text_primary),
                                                    );
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{:.0}×{:.0}×{:.0}",
                                                                pt.cut_l, pt.cut_w, pt.thickness
                                                            ))
                                                            .size(9.5)
                                                            .color(pal.text_muted),
                                                        );
                                                    });
                                                });
                                            }
                                        });

                                        // Collapsible Hardware List
                                        let hw_hdr = if is_en() {
                                            format!("Hardware ({})", report.hardware_count)
                                        } else {
                                            format!("Aksesuarlar ({})", report.hardware_count)
                                        };
                                        egui::CollapsingHeader::new(
                                            egui::RichText::new(hw_hdr).size(10.5).strong().color(pal.text_primary),
                                        )
                                        .id_salt(("iso_hw_list", iso_id))
                                        .default_open(false)
                                        .show(ui, |ui| {
                                            for h in &report.hardware_summary {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&h.name)
                                                            .size(10.0)
                                                            .color(pal.text_primary),
                                                    );
                                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                        ui.label(
                                                            egui::RichText::new(format!(
                                                                "{:.0} {}",
                                                                h.quantity, h.unit
                                                            ))
                                                            .size(9.5)
                                                            .color(pal.text_muted),
                                                        );
                                                    });
                                                });
                                            }
                                        });
                                    });

                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    if context_menu::ctx_chip_btn(
                                        ui,
                                        pal,
                                        tr("4-Görünüş Pafta ->", "4-View Sheet ->"),
                                        true,
                                        pal.accent,
                                    )
                                    .clicked()
                                    {
                                        st.active_tab = AppTab::Manufacturing;
                                        st.mfg_subtab = 3;
                                        st.selected_drawing_cab_idx = cab_idx;
                                    }
                                    if context_menu::ctx_chip_btn(
                                        ui,
                                        pal,
                                        tr("İzolasyondan Çık (Esc)", "Exit Isolation (Esc)"),
                                        false,
                                        pal.danger,
                                    )
                                    .clicked()
                                    {
                                        st.isolate_selected_module = false;
                                    }
                                });
                            }
                        });
                });
            vp.analysis_hud_rect = Some(area_resp.response.rect);
        } else {
            vp.analysis_hud_rect = None;
        }
    } else {
        vp.analysis_hud_rect = None;
    }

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
    context_menu::render_viewport_context_menu(ui, vp, pal, st, now);
}

pub fn init_gl_renderer(vp: &mut Viewport3DState, gl: &eframe::glow::Context) {
    if vp.renderer.is_none() {
        vp.renderer = Some(Arc::new(Mutex::new(GlRenderer::new(gl))));
    }
}


#[cfg(test)]
mod tests {
    use super::scene::mat_color;
    use super::*;
    use crate::core::cabinet_engine::{create_custom_cabinet_preset, generate_cabinet_parts};
    use crate::ui::cad_camera::Ray3D;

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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Full,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Hidden,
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
            None,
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
            WallDisplayMode::Full,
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
            None,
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

    #[test]
    fn pick_3d_hits_empty_wall_returning_selection_wall() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        create_room_template(&mut design, RoomShape::U, 3600.0, 3000.0, 2700.0);
        design.fixtures.clear();
        let top_wall = design
            .walls
            .iter()
            .find(|w| w.y1.abs() < 1.0 && w.y2.abs() < 1.0)
            .expect("rect room must have top wall at y=0")
            .clone();

        design.cabinets.push(create_cabinet_from_preset(
            "cab_left",
            CabinetCategory::Base,
            100.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));

        // Ray into empty upper wall section (x=2.2m, y=1.8m, z=2.0m -> -Z)
        let ray_empty_wall_high = Ray3D {
            origin: Vec3::new(2.20, 1.80, 2.00),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d(&ray_empty_wall_high, &design),
            Selection::Wall(top_wall.id.clone())
        );

        // In HalfHeight mode, y=1.8m is above 50% (1.35m) so ray passes over wall
        assert_eq!(
            pick_3d_with_wall_mode(&ray_empty_wall_high, &design, WallDisplayMode::HalfHeight, None).0,
            Selection::None
        );

        // In HalfHeight mode, y=0.80m is below 1.35m so it hits the half-height wall
        let ray_empty_wall_low = Ray3D {
            origin: Vec3::new(2.20, 0.80, 2.00),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d_with_wall_mode(&ray_empty_wall_low, &design, WallDisplayMode::HalfHeight, None).0,
            Selection::Wall(top_wall.id.clone())
        );

        // In Hidden wall mode, walls are ignored
        assert_eq!(
            pick_3d_with_wall_mode(&ray_empty_wall_low, &design, WallDisplayMode::Hidden, None).0,
            Selection::None
        );

        // Ray aimed at cabinet in front of wall still picks the cabinet (closer than wall)
        let ray_cab = Ray3D {
            origin: Vec3::new(0.40, 0.45, 2.00),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d(&ray_cab, &design),
            Selection::Cabinet("cab_left".into())
        );
    }

    #[test]
    fn half_height_walls_cap_wall_vertices_at_fifty_percent() {
        let mut design = dummy_design();
        create_room_template(&mut design, RoomShape::U, 3600.0, 3000.0, 2700.0);
        design.fixtures.clear();
        let top_wall_id = design.walls[0].id.clone();

        // Add one fixture above 50% height (1500mm > 1350mm) and one below (400mm)
        design.fixtures.push(WallFixture {
            id: "fx_high_combi".into(),
            wall_id: top_wall_id.clone(),
            kind: WallFixtureKind::CombiBoiler,
            name: "Kombi".into(),
            offset_mm: 500.0,
            elevation_mm: 1500.0,
            width_mm: 420.0,
            height_mm: 740.0,
            depth_mm: 320.0,
            has_vertical_riser: false,
        });
        design.fixtures.push(WallFixture {
            id: "fx_low_outlet".into(),
            wall_id: top_wall_id.clone(),
            kind: WallFixtureKind::ElectricalOutlet,
            name: "Priz".into(),
            offset_mm: 1800.0,
            elevation_mm: 400.0,
            width_mm: 100.0,
            height_mm: 100.0,
            depth_mm: 30.0,
            has_vertical_riser: false,
        });

        let full_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.8, 2.0, 4.0),
            RenderMode3D::StudioRender,
            45.0,
            0.0,
            false,
            WallDisplayMode::Full,
            true,
            &Selection::None,
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
            None,
        );
        let half_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.8, 2.0, 4.0),
            RenderMode3D::StudioRender,
            45.0,
            0.0,
            false,
            WallDisplayMode::HalfHeight,
            true,
            &Selection::Wall(top_wall_id),
            &[],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            false,
            None,
        );

        let full_max_y = full_scene
            .opaque_verts
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let half_max_y = half_scene
            .opaque_verts
            .iter()
            .map(|v| v.pos[1])
            .fold(f32::NEG_INFINITY, f32::max);

        assert!(
            full_max_y >= 2.69,
            "Full walls should reach ~2.70m, got {full_max_y}"
        );
        assert!(
            half_max_y <= 1.351 && half_max_y >= 1.345,
            "HalfHeight walls (and clipped fixtures) must cap at exact 50% (1.35m), got {half_max_y}"
        );

        // Studio cut-cap top face emits crisp architectural cap color [0.68, 0.72, 0.78, 1.0]
        let cap_verts = half_scene
            .opaque_verts
            .iter()
            .filter(|v| {
                (v.color[0] - 0.68).abs() < 0.02
                    && (v.color[1] - 0.72).abs() < 0.02
                    && (v.color[2] - 0.78).abs() < 0.02
            })
            .count();
        assert!(
            cap_verts >= 36,
            "Expected HalfHeight Studio architectural cut-cap verts >= 36, got {cap_verts}"
        );

        // Selected wall emits crisp sky-blue outline lines ([0.22, 0.74, 0.97, 1.0])
        let sky_outline_verts = half_scene
            .line_verts
            .iter()
            .filter(|v| v.color[0] < 0.30 && v.color[1] > 0.70 && v.color[2] > 0.92)
            .count();
        assert!(
            sky_outline_verts >= 24,
            "Expected sky-blue selection outline on selected wall, got {sky_outline_verts}"
        );
    }

    #[test]
    fn single_module_isolation_renders_only_selected_cabinet() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        let mut design = dummy_design();
        create_room_template(&mut design, RoomShape::U, 3600.0, 3000.0, 2700.0);
        design.fixtures.clear();
        design.auto_trim.enabled = true;
        design.structures.push(RoomStructure {
            id: "col_iso".into(),
            struct_type: StructureType::Column,
            name: "Kolon".into(),
            x: 2000.0,
            y: 0.0,
            z: 2000.0,
            width: 300.0,
            height: 2700.0,
            depth: 300.0,
        });
        let cab_a = create_cabinet_from_preset(
            "cab_iso_a",
            CabinetCategory::Base,
            200.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let cab_b = create_cabinet_from_preset(
            "cab_iso_b",
            CabinetCategory::HingedWardrobe,
            2400.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design.cabinets.push(cab_a);
        design.cabinets.push(cab_b);

        let full_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(1.8, 1.8, 4.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            WallDisplayMode::Full,
            true,
            &Selection::Cabinet("cab_iso_a".into()),
            &["cab_iso_a".into()],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            true,
            None,
        );
        let iso_scene = build_gl_scene_ex(
            &design,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(0.5, 1.0, 2.0),
            RenderMode3D::Solid,
            45.0,
            0.0,
            false,
            WallDisplayMode::Full,
            true,
            &Selection::Cabinet("cab_iso_a".into()),
            &["cab_iso_a".into()],
            &[],
            None,
            &Selection::None,
            false,
            0.0,
            None,
            true,
            Some("cab_iso_a"),
        );

        assert!(
            iso_scene.opaque_verts.len() < full_scene.opaque_verts.len(),
            "Isolated scene must emit strictly fewer opaque verts than full room"
        );
        assert!(!iso_scene.opaque_verts.is_empty());

        // No vertices from cab_b (x >= 2.4m), column (x >= 2.0m), or walls (y > 1.2m)
        let stray_x_verts = iso_scene
            .opaque_verts
            .iter()
            .filter(|v| v.pos[0] > 1.20)
            .count();
        assert_eq!(
            stray_x_verts, 0,
            "Isolated scene must not render other cabinets, columns, or walls at x > 1.20m"
        );
        let high_verts = iso_scene
            .opaque_verts
            .iter()
            .filter(|v| v.pos[1] > 1.10)
            .count();
        assert_eq!(
            high_verts, 0,
            "Isolated base cabinet must not render tall wardrobe or wall vertices above 1.10m"
        );

        // Clean studio analysis floor grid is emitted at y == 0.0
        let grid_verts = iso_scene
            .line_verts
            .iter()
            .filter(|v| v.pos[1].abs() < 1e-4)
            .count();
        assert!(
            grid_verts >= 24,
            "Isolated studio mode should draw floor analysis grid lines at y=0, got {grid_verts}"
        );

        // Picking in isolation mode hits ONLY cab_iso_a and ignores cab_iso_b / walls
        let ray_a = Ray3D {
            origin: Vec3::new(0.50, 0.45, 2.00),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        let ray_b = Ray3D {
            origin: Vec3::new(2.70, 1.00, 2.00),
            dir: Vec3::new(0.0, 0.0, -1.0),
        };
        assert_eq!(
            pick_3d_with_wall_mode(&ray_a, &design, WallDisplayMode::Full, Some("cab_iso_a")).0,
            Selection::Cabinet("cab_iso_a".into())
        );
        assert_eq!(
            pick_3d_with_wall_mode(&ray_b, &design, WallDisplayMode::Full, Some("cab_iso_a")).0,
            Selection::None
        );
    }
}
