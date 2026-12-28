use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CadNavPreset {
    /// AutoCAD / Fusion 360 / Adeko standard:
    /// Middle-drag = Pan (1:1 screen plane), Shift+Middle or Right-drag = Orbit, Wheel = Cursor Zoom
    CadStandard,
    /// Blender / SolidWorks style:
    /// Middle-drag = Orbit, Shift+Middle = Pan, Right-drag = Orbit, Wheel = Cursor Zoom
    BlenderSolidWorks,
}

impl CadNavPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::CadStandard => "CAD (Orta:Pan)",
            Self::BlenderSolidWorks => "Blender (Orta:Orbit)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionMode {
    Perspective,
    Orthographic,
}

impl ProjectionMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perspective => "Perspektif",
            Self::Orthographic => "Ortografik",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ray3D {
    pub origin: Vec3,
    pub dir: Vec3,
}

#[derive(Clone, Debug)]
pub struct CadCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub fov_y_deg: f32,
    pub projection: ProjectionMode,
    pub preset: CadNavPreset,
    pub invert_zoom: bool,
}

impl Default for CadCamera {
    fn default() -> Self {
        Self {
            yaw: 0.62,
            pitch: 0.44,
            distance: 5.4,
            target: Vec3::new(1.8, 0.95, 1.1),
            fov_y_deg: 42.0,
            projection: ProjectionMode::Perspective,
            preset: CadNavPreset::CadStandard,
            invert_zoom: false,
        }
    }
}

impl CadCamera {
    pub const MIN_DIST: f32 = 0.45;
    pub const MAX_DIST: f32 = 35.0;
    pub const MIN_PITCH: f32 = -1.25;
    pub const MAX_PITCH: f32 = 1.54;

    /// Unit vector pointing from target toward camera eye.
    pub fn eye_offset_dir(&self) -> Vec3 {
        Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        )
        .normalize_or(Vec3::Z)
    }

    pub fn eye(&self) -> Vec3 {
        self.target + self.eye_offset_dir() * self.distance
    }

    /// Screen-space orthonormal basis `(right, up, forward_to_target)` in world space.
    pub fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let forward = -self.eye_offset_dir();
        // Keep right axis well-defined even near top/bottom poles using yaw directly
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()).normalize_or(Vec3::X);
        let up = right.cross(forward).normalize_or(Vec3::Y);
        (right, up, forward)
    }

    pub fn view_matrix(&self) -> Mat4 {
        let eye = self.eye();
        let (_right, up, _fwd) = self.basis();
        Mat4::look_at_rh(eye, self.target, up)
    }

    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        let aspect = aspect.max(0.1);
        let fov = self.fov_y_deg.to_radians();
        match self.projection {
            ProjectionMode::Perspective => Mat4::perspective_rh_gl(fov, aspect, 0.05, 120.0),
            ProjectionMode::Orthographic => {
                let half_h = self.distance * (fov * 0.5).tan();
                let half_w = half_h * aspect;
                Mat4::orthographic_rh_gl(-half_w, half_w, -half_h, half_h, -60.0, 120.0)
            }
        }
    }

    pub fn vp_matrix(&self, aspect: f32) -> Mat4 {
        self.proj_matrix(aspect) * self.view_matrix()
    }

    #[allow(dead_code)]
    pub fn screen_to_ray(&self, pos: Pos2, rect: Rect) -> Ray3D {
        let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
        let inv_vp = self.vp_matrix(aspect).inverse();
        screen_to_ray_mat(pos, rect, inv_vp)
    }

    /// Turntable CAD orbit: dragging right rotates scene right, dragging down tilts top toward viewer.
    pub fn orbit_px(&mut self, delta: Vec2) {
        let sens = 0.0068_f32;
        self.yaw -= delta.x * sens;
        self.pitch = (self.pitch + delta.y * sens).clamp(Self::MIN_PITCH, Self::MAX_PITCH);
    }

    /// Exact 1:1 screen-plane CAD pan: the world plane through `target` tracks the mouse pointer pixel-for-pixel.
    pub fn pan_px(&mut self, delta: Vec2, viewport_height_px: f32) {
        let (right, up, _fwd) = self.basis();
        let fov = self.fov_y_deg.to_radians();
        let world_h = 2.0 * self.distance * (fov * 0.5).tan();
        let world_per_px = world_h / viewport_height_px.max(1.0);
        // Drag right (+x) -> scene moves right -> camera target moves left (-right)
        // Drag down  (+y) -> scene moves down  -> camera target moves up   (+up)
        self.target -= right * (delta.x * world_per_px);
        self.target += up * (delta.y * world_per_px);
        self.clamp_target();
    }

    /// Exponential CAD zoom toward a 3D focus point under the mouse cursor.
    /// Positive `wheel_ticks` = scroll wheel pushed forward/up (Zoom In by default).
    pub fn zoom_toward_point(&mut self, wheel_ticks: f32, cursor_world_hit: Option<Vec3>) {
        if wheel_ticks.abs() < 1e-4 {
            return;
        }
        let dir_sign = if self.invert_zoom { -1.0_f32 } else { 1.0_f32 };
        let steps = (wheel_ticks * dir_sign).clamp(-4.0, 4.0);
        let factor = 0.86_f32.powf(steps);
        let old_dist = self.distance;
        let new_dist = (old_dist * factor).clamp(Self::MIN_DIST, Self::MAX_DIST);
        let actual_factor = new_dist / old_dist.max(1e-4);

        if let Some(hit) = cursor_world_hit {
            // Only pull target toward hit if hit is within a reasonable radius of target
            if (hit - self.target).length() < old_dist * 4.5 {
                self.target = hit + (self.target - hit) * actual_factor;
                self.clamp_target();
            }
        }
        self.distance = new_dist;
    }

    /// Fit an axis-aligned 3D bounding box (in meters) comfortably into view (Zoom Extents).
    pub fn fit_bounds(&mut self, min_m: Vec3, max_m: Vec3, aspect: f32) {
        let center = (min_m + max_m) * 0.5;
        let extent = (max_m - min_m).max(Vec3::splat(0.6));
        let radius = extent.length() * 0.52;
        let fov_v = self.fov_y_deg.to_radians();
        let fov_h = 2.0 * ((fov_v * 0.5).tan() * aspect.max(0.2)).atan();
        let min_fov = fov_v.min(fov_h).max(0.25);
        self.target = center;
        self.distance = (radius / (min_fov * 0.5).sin() * 1.15).clamp(Self::MIN_DIST, Self::MAX_DIST);
    }

    pub fn set_iso(&mut self) {
        self.yaw = 0.62;
        self.pitch = 0.44;
    }

    pub fn set_top(&mut self) {
        self.yaw = 0.0;
        self.pitch = 1.52;
    }

    pub fn set_front(&mut self) {
        self.yaw = 0.0;
        self.pitch = 0.05;
    }

    pub fn set_back(&mut self) {
        self.yaw = std::f32::consts::PI;
        self.pitch = 0.05;
    }

    pub fn set_right(&mut self) {
        self.yaw = std::f32::consts::FRAC_PI_2;
        self.pitch = 0.05;
    }

    pub fn set_left(&mut self) {
        self.yaw = -std::f32::consts::FRAC_PI_2;
        self.pitch = 0.05;
    }

    fn clamp_target(&mut self) {
        self.target.x = self.target.x.clamp(-15.0, 25.0);
        self.target.y = self.target.y.clamp(-1.0, 8.0);
        self.target.z = self.target.z.clamp(-15.0, 25.0);
    }
}

pub fn screen_to_ray_mat(pos: Pos2, rect: Rect, inv_vp: Mat4) -> Ray3D {
    let ndc_x = ((pos.x - rect.left()) / rect.width().max(1.0)) * 2.0 - 1.0;
    let ndc_y = 1.0 - ((pos.y - rect.top()) / rect.height().max(1.0)) * 2.0;
    let p_near = inv_vp * Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
    let p_far = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
    let w_near = if p_near.w.abs() < 1e-6 { 1.0 } else { p_near.w };
    let w_far = if p_far.w.abs() < 1e-6 { 1.0 } else { p_far.w };
    let o = p_near.truncate() / w_near;
    let f = p_far.truncate() / w_far;
    Ray3D {
        origin: o,
        dir: (f - o).normalize_or_zero(),
    }
}

/// Interactive CAD 3D Orientation Gizmo (ViewCube / Axis Triad) rendered in top-right of viewport.
/// Returns `true` if the user clicked on the gizmo (so viewport drag doesn't also trigger).
pub fn render_viewcube_gizmo(ui: &mut egui::Ui, cam: &mut CadCamera, viewport_rect: Rect) -> bool {
    let size = 78.0_f32;
    let margin = 10.0_f32;
    let gizmo_rect = Rect::from_min_size(
        Pos2::new(viewport_rect.right() - size - margin, viewport_rect.top() + margin),
        Vec2::splat(size),
    );
    let center = gizmo_rect.center();
    let radius = size * 0.36;

    let painter = ui.painter_at(gizmo_rect.expand(4.0));
    painter.circle_filled(center, size * 0.48, Color32::from_rgba_unmultiplied(15, 23, 36, 195));
    painter.circle_stroke(center, size * 0.48, Stroke::new(1.0_f32, Color32::from_rgb(56, 72, 96)));

    let (right, up, fwd) = cam.basis();
    let axes: [(Vec3, &str, Color32, u8); 6] = [
        (Vec3::X, "X", Color32::from_rgb(239, 68, 68), 0),     // Right
        (Vec3::Y, "Y", Color32::from_rgb(34, 197, 94), 1),     // Top
        (Vec3::Z, "Z", Color32::from_rgb(59, 130, 246), 2),    // Front
        (-Vec3::X, "-X", Color32::from_rgb(127, 45, 45), 3),   // Left
        (-Vec3::Z, "-Z", Color32::from_rgb(37, 74, 130), 4),   // Back
        (-Vec3::Y, "", Color32::from_rgb(22, 92, 50), 5),      // Bottom
    ];

    let mut items: Vec<(f32, Pos2, &str, Color32, u8, bool)> = axes
        .iter()
        .map(|&(axis, lbl, col, id)| {
            let sx = axis.dot(right);
            let sy = axis.dot(up);
            let depth = axis.dot(fwd); // larger = further away (since fwd points into screen)
            let p = Pos2::new(center.x + sx * radius, center.y - sy * radius);
            (depth, p, lbl, col, id, id < 3)
        })
        .collect();
    // Draw furthest first
    items.sort_by(|a, b| b.0.total_cmp(&a.0));

    let resp = ui.interact(gizmo_rect, ui.id().with("cad_viewcube_gizmo"), Sense::click());
    let click_pos = if resp.clicked() { resp.interact_pointer_pos() } else { None };
    let hover_pos = resp.hover_pos();

    let mut clicked_axis: Option<u8> = None;
    for &(_depth, p, lbl, col, id, is_pos) in &items {
        if is_pos {
            painter.line_segment([center, p], Stroke::new(2.0_f32, col));
        }
        let r = if is_pos { 9.5_f32 } else { 6.5_f32 };
        let hovered = hover_pos.map(|h| h.distance(p) <= r + 3.0).unwrap_or(false);
        painter.circle_filled(p, if hovered { r + 1.5 } else { r }, col);
        if hovered {
            painter.circle_stroke(p, r + 2.0, Stroke::new(1.5_f32, Color32::WHITE));
        }
        if !lbl.is_empty() {
            painter.text(
                p,
                Align2::CENTER_CENTER,
                lbl,
                FontId::proportional(if is_pos { 10.0 } else { 8.0 }),
                Color32::WHITE,
            );
        }
        if let Some(cp) = click_pos {
            if cp.distance(p) <= r + 4.0 {
                clicked_axis = Some(id);
            }
        }
    }

    // Center "İZO" reset dot
    let center_hov = hover_pos.map(|h| h.distance(center) <= 7.0).unwrap_or(false);
    painter.circle_filled(center, 4.5, if center_hov { Color32::from_rgb(245, 158, 11) } else { Color32::from_rgb(148, 163, 184) });

    if let Some(aid) = clicked_axis {
        match aid {
            0 => cam.set_right(),
            1 => cam.set_top(),
            2 => cam.set_front(),
            3 => cam.set_left(),
            4 => cam.set_back(),
            _ => cam.set_iso(),
        }
        return true;
    } else if let Some(cp) = click_pos {
        if cp.distance(center) <= 10.0 {
            cam.set_iso();
            return true;
        }
    }
    resp.clicked() || resp.hovered()
}
