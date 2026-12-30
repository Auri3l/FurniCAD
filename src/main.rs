#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod core;
mod db;
mod mcp;
mod ui;

use crate::core::bim_export::export_room_ifc;
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::community_library::{
    export_community_pack_json, install_pack_into_db, load_builtin_community_packs,
    parse_community_pack_json, CommunityLibraryPack,
};
use crate::core::fcad_archive::{export_fcad_bytes, import_fcad_bytes, FcadArchive};
use crate::core::i18n::{is_en, load_external_lang_pack, set_lang, tr, AppLang};
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::{gen_id, today_iso, AutoTrimConfig, CabinetCategory, ProjectRecord, RoomDesign};
use crate::db::database::AppDatabase;
use crate::ui::app_state::{AppState, AppTab};
use crate::ui::designer_ui::{render_custom_cad, render_designer};
use crate::ui::erp_ui::{render_accounts, render_cash, render_dashboard, render_employees, render_inventory, render_purchasing, render_settings};
use crate::ui::mfg_quote_ui::{render_manufacturing, render_quoting};
use crate::ui::plan2d::Plan2DState;
use crate::ui::status_bar::render_bottom_status_bar;
use crate::ui::viewport3d::{fit_camera_to_scene, init_gl_renderer, Viewport3DState};
use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, TextStyle, Vec2};
use std::path::PathBuf;
use std::sync::Arc;

struct AtolyeApp {
    state: AppState,
    vp: Viewport3DState,
    p2: Plan2DState,
    applied_dark_theme: bool,
    applied_lang: AppLang,
    show_mcp_dialog: bool,
    show_community_hub: bool,
    last_surfaced_db_error: Option<String>,
}

impl AtolyeApp {
    fn new(cc: &eframe::CreationContext<'_>, db: AppDatabase) -> Self {
        setup_platform_fonts(&cc.egui_ctx);
        let state = AppState::new(db);
        apply_windows_theme(&cc.egui_ctx, state.dark_theme);
        let mut vp = Viewport3DState::default();
        if let Some(gl) = cc.gl.as_ref() {
            init_gl_renderer(&mut vp, gl);
        }
        let applied_dark_theme = state.dark_theme;
        let applied_lang = state.lang;
        Self {
            state,
            vp,
            p2: Plan2DState::default(),
            applied_dark_theme,
            applied_lang,
            show_mcp_dialog: false,
            show_community_hub: false,
            last_surfaced_db_error: None,
        }
    }

    fn create_new_project(&mut self, now: f64) {
        let mut design = RoomDesign {
            width: 3800.0,
            depth: 3200.0,
            height: 2700.0,
            collision_enabled: true,
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset(
            &gen_id("cab"),
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        let prj = ProjectRecord {
            id: gen_id("prj"),
            code: format!("PRJ-2026-{:03}", self.state.db.projects.len() + 1),
            title: tr("Yeni L-Mutfak Projesi", "New L-Kitchen Project").into(),
            account_id: self
                .state
                .db
                .accounts
                .first()
                .map(|a| a.id.clone())
                .unwrap_or_default(),
            status: "taslak".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: self.state.db.settings.default_profit_margin,
            vat_rate_pct: self.state.db.settings.default_vat_rate,
            labor_cost: 0.0,
            assembly_cost: self.state.db.settings.default_assembly_fee,
            delivery_cost: self.state.db.settings.default_delivery_fee,
            extra_notes: String::new(),
            grand_total: 0.0,
            created_at: today_iso(),
            updated_at: today_iso(),
        };
        self.state.db.upsert_project(&prj);
        self.state.active_project_idx = self.state.db.projects.len().saturating_sub(1);
        self.state.clear_selection();
        self.state.active_tab = AppTab::Designer;
        self.state.mark_dirty();
        let created_msg = if is_en() {
            format!("Created {}.", prj.code)
        } else {
            format!("{} oluşturuldu.", prj.code)
        };
        self.state.notify(created_msg, now);
    }
}

fn load_first_available_font(candidates: &[&str]) -> Option<Vec<u8>> {
    for candidate in candidates {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            if let Ok(bytes) = std::fs::read(&path) {
                return Some(bytes);
            }
        }
    }
    None
}

fn platform_proportional_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            r"C:\Windows\Fonts\tahoma.ttf",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        &[
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/SFNSText.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "/Library/Fonts/Arial.ttf",
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        ]
    }
}

fn platform_monospace_font_candidates() -> &'static [&'static str] {
    #[cfg(target_os = "windows")]
    {
        &[
            r"C:\Windows\Fonts\consola.ttf",
            r"C:\Windows\Fonts\cour.ttf",
        ]
    }
    #[cfg(target_os = "macos")]
    {
        &[
            "/System/Library/Fonts/SFNSMono.ttf",
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/Supplemental/Courier New.ttf",
        ]
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        &[
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
            "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
        ]
    }
}

fn setup_platform_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Some(bytes) = load_first_available_font(platform_proportional_font_candidates()) {
        fonts
            .font_data
            .insert("platform_proportional".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
            list.insert(0, "platform_proportional".into());
        }
    }
    if let Some(bytes) = load_first_available_font(platform_monospace_font_candidates()) {
        fonts
            .font_data
            .insert("platform_monospace".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
            list.insert(0, "platform_monospace".into());
        }
    }
    ctx.set_fonts(fonts);
}

fn apply_windows_theme(ctx: &egui::Context, dark_mode: bool) {
    let mut style = (*ctx.style()).clone();

    // Native Windows Desktop CAD spacing & Segoe UI typography
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.window_margin = Margin::same(8);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.interact_size = Vec2::new(36.0, 22.0);
    style.spacing.combo_height = 280.0;
    style.spacing.scroll = egui::style::ScrollStyle::thin();

    style.text_styles.insert(TextStyle::Heading, FontId::new(15.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(12.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace));

    let radius = CornerRadius::same(3);

    let visuals = if dark_mode {
        // Windows 11 Dark CAD Desktop Palette
        let mut v = egui::Visuals::dark();
        v.panel_fill = Color32::from_rgb(32, 34, 39);
        v.window_fill = Color32::from_rgb(41, 44, 51);
        v.extreme_bg_color = Color32::from_rgb(24, 26, 30);
        v.faint_bg_color = Color32::from_rgb(36, 39, 46);
        v.code_bg_color = Color32::from_rgb(28, 31, 36);

        let border_inactive = Color32::from_rgb(63, 70, 82);
        let border_hover = Color32::from_rgb(76, 194, 255);
        let hover_fill = Color32::from_rgb(48, 56, 68);
        let active_blue = Color32::from_rgb(0, 103, 192);
        let text_primary = Color32::from_rgb(232, 236, 242);
        let text_muted = Color32::from_rgb(154, 165, 180);

        v.override_text_color = Some(text_primary);
        v.warn_fg_color = Color32::from_rgb(251, 191, 36);
        v.error_fg_color = Color32::from_rgb(248, 113, 113);
        v.hyperlink_color = Color32::from_rgb(76, 194, 255);
        v.striped = true;
        v.slider_trailing_fill = true;

        v.window_corner_radius = CornerRadius::same(4);
        v.menu_corner_radius = CornerRadius::same(4);
        v.window_stroke = Stroke::new(1.0_f32, border_inactive);

        v.selection.bg_fill = active_blue;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        v.widgets.noninteractive.bg_fill = Color32::from_rgb(32, 34, 39);
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(36, 39, 46);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border_inactive);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_muted);
        v.widgets.noninteractive.corner_radius = radius;

        v.widgets.inactive.bg_fill = Color32::from_rgb(44, 48, 56);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(40, 44, 52);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border_inactive);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_primary);
        v.widgets.inactive.corner_radius = radius;

        v.widgets.hovered.bg_fill = hover_fill;
        v.widgets.hovered.weak_bg_fill = hover_fill;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, border_hover);
        v.widgets.hovered.fg_stroke = Stroke::new(1.1_f32, Color32::WHITE);
        v.widgets.hovered.corner_radius = radius;
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = active_blue;
        v.widgets.active.weak_bg_fill = active_blue;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, border_hover);
        v.widgets.active.fg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
        v.widgets.active.corner_radius = radius;
        v.widgets.active.expansion = 0.0;

        v.widgets.open.bg_fill = hover_fill;
        v.widgets.open.weak_bg_fill = hover_fill;
        v.widgets.open.bg_stroke = Stroke::new(1.0_f32, border_hover);
        v.widgets.open.fg_stroke = Stroke::new(1.1_f32, Color32::WHITE);
        v.widgets.open.corner_radius = radius;

        v
    } else {
        // Authentic Native Windows Light CAD Desktop Palette (Win32 / Windows 11)
        let mut v = egui::Visuals::light();
        v.panel_fill = Color32::from_rgb(243, 243, 243);      // #F3F3F3
        v.window_fill = Color32::from_rgb(255, 255, 255);     // #FFFFFF
        v.extreme_bg_color = Color32::from_rgb(255, 255, 255);// #FFFFFF
        v.faint_bg_color = Color32::from_rgb(247, 249, 252);  // #F7F9FC
        v.code_bg_color = Color32::from_rgb(240, 243, 247);   // #F0F3F7

        let border_inactive = Color32::from_rgb(196, 202, 212); // #C4CAD4
        let border_hover = Color32::from_rgb(0, 120, 215);      // #0078D7
        let hover_fill = Color32::from_rgb(229, 241, 251);      // #E5F1FB
        let active_blue = Color32::from_rgb(0, 103, 192);       // #0067C0
        let open_fill = Color32::from_rgb(220, 235, 250);       // #DCEBFA
        let text_primary = Color32::from_rgb(26, 29, 33);       // #1A1D21
        let text_muted = Color32::from_rgb(90, 101, 119);       // #5A6577

        v.override_text_color = Some(text_primary);
        v.warn_fg_color = Color32::from_rgb(180, 83, 9);
        v.error_fg_color = Color32::from_rgb(196, 43, 28);
        v.hyperlink_color = active_blue;
        v.striped = true;
        v.slider_trailing_fill = true;

        v.window_corner_radius = CornerRadius::same(4);
        v.menu_corner_radius = CornerRadius::same(4);
        v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgb(200, 205, 213));
        v.window_shadow = egui::epaint::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(30),
        };
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 2],
            blur: 8,
            spread: 0,
            color: Color32::from_black_alpha(34),
        };

        v.selection.bg_fill = active_blue;
        v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);

        v.widgets.noninteractive.bg_fill = Color32::from_rgb(243, 243, 243);
        v.widgets.noninteractive.weak_bg_fill = Color32::from_rgb(247, 249, 252);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(208, 215, 222));
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_muted);
        v.widgets.noninteractive.corner_radius = radius;

        v.widgets.inactive.bg_fill = Color32::from_rgb(255, 255, 255);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgb(249, 250, 251);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border_inactive);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_primary);
        v.widgets.inactive.corner_radius = radius;

        v.widgets.hovered.bg_fill = hover_fill;
        v.widgets.hovered.weak_bg_fill = hover_fill;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, border_hover);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42));
        v.widgets.hovered.corner_radius = radius;
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = Color32::from_rgb(212, 228, 247);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(212, 228, 247);
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 90, 158));
        v.widgets.active.fg_stroke = Stroke::new(1.2_f32, Color32::from_rgb(15, 23, 42));
        v.widgets.active.corner_radius = radius;
        v.widgets.active.expansion = 0.0;

        v.widgets.open.bg_fill = open_fill;
        v.widgets.open.weak_bg_fill = open_fill;
        v.widgets.open.bg_stroke = Stroke::new(1.0_f32, border_hover);
        v.widgets.open.fg_stroke = Stroke::new(1.0_f32, text_primary);
        v.widgets.open.corner_radius = radius;

        v
    };

    style.visuals = visuals;
    ctx.set_style(style);
}

fn nav_section_header(ui: &mut egui::Ui, title: &str, dark: bool) {
    ui.add_space(6.0);
    let col = if dark {
        Color32::from_rgb(142, 154, 172)
    } else {
        Color32::from_rgb(90, 101, 119)
    };
    ui.label(
        egui::RichText::new(title)
            .size(10.0)
            .strong()
            .color(col),
    );
    ui.add_space(2.0);
}

fn nav_rail_item(ui: &mut egui::Ui, icon: &str, label: &str, active: bool, dark: bool) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 30.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    let hovered = response.hovered();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = CornerRadius::same(3);

        let (active_fill, active_border, accent_bar, hover_fill, hover_border, icon_col, text_col) = if dark {
            (
                Color32::from_rgba_unmultiplied(0, 120, 215, 55),
                Color32::from_rgba_unmultiplied(76, 194, 255, 110),
                Color32::from_rgb(76, 194, 255),
                Color32::from_rgb(46, 51, 60),
                Color32::from_rgb(66, 74, 88),
                if active {
                    Color32::from_rgb(76, 194, 255)
                } else if hovered {
                    Color32::from_rgb(232, 236, 242)
                } else {
                    Color32::from_rgb(154, 165, 180)
                },
                if active {
                    Color32::WHITE
                } else if hovered {
                    Color32::from_rgb(241, 245, 249)
                } else {
                    Color32::from_rgb(206, 214, 224)
                },
            )
        } else {
            (
                Color32::from_rgb(220, 235, 250), // #DCEBFA
                Color32::from_rgb(168, 206, 240),
                Color32::from_rgb(0, 103, 192),   // #0067C0 Windows Blue
                Color32::from_rgb(229, 241, 251), // #E5F1FB
                Color32::from_rgb(196, 218, 238),
                if active {
                    Color32::from_rgb(0, 103, 192)
                } else if hovered {
                    Color32::from_rgb(0, 90, 158)
                } else {
                    Color32::from_rgb(75, 85, 99)
                },
                if active {
                    Color32::from_rgb(15, 23, 42)
                } else {
                    Color32::from_rgb(26, 29, 33)
                },
            )
        };

        if active {
            painter.rect_filled(rect, radius, active_fill);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, active_border),
                StrokeKind::Inside,
            );
            // Crisp 3px Windows Blue left accent bar
            let bar = Rect::from_min_max(
                Pos2::new(rect.left() + 1.0, rect.top() + 5.0),
                Pos2::new(rect.left() + 4.0, rect.bottom() - 5.0),
            );
            painter.rect_filled(bar, CornerRadius::same(1), accent_bar);
        } else if hovered {
            painter.rect_filled(rect, radius, hover_fill);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, hover_border),
                StrokeKind::Inside,
            );
        }

        painter.text(
            Pos2::new(rect.left() + 18.0, rect.center().y),
            egui::Align2::CENTER_CENTER,
            icon,
            FontId::new(12.5, FontFamily::Proportional),
            icon_col,
        );
        painter.text(
            Pos2::new(rect.left() + 31.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(12.5, FontFamily::Proportional),
            text_col,
        );
    }

    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl eframe::App for AtolyeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);

        if ctx
            .data_mut(|d| d.remove_temp::<bool>(egui::Id::new("open_community_hub_req")))
            .unwrap_or(false)
        {
            self.show_community_hub = true;
        }

        let solved = self.state.poll_async_solver(now);
        if solved || self.state.solver_busy || self.state.pending_solve_at.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        if self.state.db.last_db_error != self.last_surfaced_db_error {
            self.last_surfaced_db_error = self.state.db.last_db_error.clone();
            if let Some(err) = self.last_surfaced_db_error.clone() {
                self.state.notify(
                    format!("{}: {}", tr("Veritabanı uyarısı", "Database warning"), err),
                    now,
                );
            }
        }

        if self.state.dark_theme != self.applied_dark_theme {
            apply_windows_theme(ctx, self.state.dark_theme);
            self.applied_dark_theme = self.state.dark_theme;
        }
        if self.state.lang != self.applied_lang {
            let win_title = tr(
                "FurniCAD — 3D Parametrik Mobilya CAD/CAM & Atölye ERP",
                "FurniCAD — 3D Parametric Furniture CAD/CAM & Workshop ERP",
            );
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(win_title.to_string()));
            self.applied_lang = self.state.lang;
        }
        let dark = self.state.dark_theme;

        // Global Ctrl+Z / Ctrl+Y / Ctrl+S + CAD shortcuts (only when no text input is focused)
        let typing = ctx.wants_keyboard_input();
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z)) {
            self.state.undo(now);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Y)) {
            self.state.redo(now);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
            self.state.save_active_project();
            self.state.notify(
                tr("Proje kaydedildi (Ctrl+S).", "Project saved (Ctrl+S)."),
                now,
            );
        }
        if !typing && self.state.active_tab == AppTab::Designer {
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A)) {
                self.state.select_all_cabinets();
                let n = self.state.selected_cabinet_count();
                if n > 0 {
                    let msg = if is_en() {
                        format!("Selected all {} cabinets (Ctrl+A).", n)
                    } else {
                        format!("{} mobilyanın tamamı seçildi (Ctrl+A).", n)
                    };
                    self.state.notify(msg, now);
                }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.state.clear_selection();
                self.p2.wall_start = None;
                self.p2.ruler_start = None;
                self.p2.ruler_end = None;
                self.p2.marquee_start = None;
                self.p2.marquee_end = None;
                self.p2.ctx_open = false;
                self.p2.corner_popup = None;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                self.state.delete_selected_items(now);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F) || i.key_pressed(egui::Key::Home)) {
                fit_camera_to_scene(&mut self.vp, &self.state, 1.6);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::X)) {
                self.state.xray_doors = !self.state.xray_doors;
                self.state.notify(
                    if self.state.xray_doors {
                        tr("İç Röntgen Modu AKTİF (X).", "Interior X-Ray Mode ON (X).")
                    } else {
                        tr("İç Röntgen Modu kapatıldı.", "Interior X-Ray Mode OFF.")
                    },
                    now,
                );
            }
            if ctx.input(|i| i.key_pressed(egui::Key::S) && !i.modifiers.ctrl) {
                self.state.snap_enabled = !self.state.snap_enabled;
                self.state.notify(
                    if self.state.snap_enabled {
                        tr("Duvar/Köşe Snap AKTİF (S).", "Wall/Corner Snap ON (S).")
                    } else {
                        tr(
                            "Serbest Yerleşim Modu (Snap Kapalı).",
                            "Free Placement Mode (Snap OFF).",
                        )
                    },
                    now,
                );
            }
        }

        // Shell surface tokens
        let menu_bg = if dark { Color32::from_rgb(38, 41, 48) } else { Color32::from_rgb(255, 255, 255) };
        let chrome_bg = if dark { Color32::from_rgb(32, 34, 39) } else { Color32::from_rgb(243, 243, 243) };
        let status_bg = if dark { Color32::from_rgb(30, 33, 38) } else { Color32::from_rgb(239, 239, 239) };
        let divider_col = if dark { Color32::from_rgb(56, 62, 74) } else { Color32::from_rgb(208, 215, 222) };
        let status_top_col = if dark { Color32::from_rgb(56, 62, 74) } else { Color32::from_rgb(200, 205, 213) };
        let text_primary = if dark { Color32::from_rgb(232, 236, 242) } else { Color32::from_rgb(26, 29, 33) };
        let text_muted = if dark { Color32::from_rgb(154, 165, 180) } else { Color32::from_rgb(90, 101, 119) };
        let win_blue = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) };

        // 1. Native Windows Top Menu Bar
        let menu_frame = egui::Frame::new()
            .fill(menu_bg)
            .inner_margin(Margin::symmetric(8, 2))
            .stroke(Stroke::new(1.0_f32, divider_col));
        egui::TopBottomPanel::top("win_menu_bar")
            .exact_height(26.0)
            .frame(menu_frame)
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button(tr("Dosya", "File"), |ui| {
                        if ui.button(tr("Yeni Proje", "New Project")).clicked() {
                            self.create_new_project(now);
                            ui.close_menu();
                        }
                        if ui.button(tr("Kaydet  (Ctrl+S)", "Save  (Ctrl+S)")).clicked() {
                            self.state.save_active_project();
                            self.state
                                .notify(tr("Proje kaydedildi.", "Project saved."), now);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr(
                                "Proje Arşivi Dışa Aktar (.fcad)",
                                "Export Project Archive (.fcad)",
                            ))
                            .clicked()
                        {
                            if let Some(prj) = self.state.active_project().cloned() {
                                let def_name = format!("{}.fcad", prj.code.to_lowercase());
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(def_name)
                                    .add_filter("FurniCAD Archive", &["fcad"])
                                    .save_file()
                                {
                                    let archive = FcadArchive {
                                        format_version: 1,
                                        furnicad_version: env!("CARGO_PKG_VERSION").to_string(),
                                        exported_at: chrono::Utc::now().to_rfc3339(),
                                        project: prj,
                                        materials: self.state.db.materials.clone(),
                                        hardware: self.state.db.hardware.clone(),
                                        user_templates: self.state.db.user_templates.clone(),
                                    };
                                    match export_fcad_bytes(&archive)
                                        .and_then(|bytes| {
                                            std::fs::write(&path, bytes)
                                                .map_err(|e| format!("IO: {}", e))
                                        }) {
                                        Ok(()) => {
                                            self.state.notify(
                                                tr(
                                                    "Proje arşivi (.fcad) başarıyla dışa aktarıldı.",
                                                    "Project archive (.fcad) exported successfully.",
                                                ),
                                                now,
                                            );
                                        }
                                        Err(e) => {
                                            self.state.notify(
                                                format!(
                                                    "{}: {}",
                                                    tr("Arşiv dışa aktarılamadı", "Archive export failed"),
                                                    e
                                                ),
                                                now,
                                            );
                                        }
                                    }
                                }
                            }
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(
                                "Proje Arşivi İçe Aktar (.fcad)",
                                "Import Project Archive (.fcad)",
                            ))
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("FurniCAD Archive", &["fcad"])
                                .pick_file()
                            {
                                match std::fs::read(&path)
                                    .map_err(|e| format!("IO: {}", e))
                                    .and_then(|bytes| import_fcad_bytes(&bytes))
                                {
                                    Ok(archive) => {
                                        let mut added_mats = 0usize;
                                        for mat in &archive.materials {
                                            if !self
                                                .state
                                                .db
                                                .materials
                                                .iter()
                                                .any(|m| m.id == mat.id)
                                            {
                                                self.state.db.upsert_material(mat);
                                                added_mats += 1;
                                            }
                                        }
                                        let mut added_tpls = 0usize;
                                        for tpl in &archive.user_templates {
                                            if !self
                                                .state
                                                .db
                                                .user_templates
                                                .iter()
                                                .any(|t| t.id == tpl.id)
                                            {
                                                self.state.db.upsert_user_template(tpl);
                                                added_tpls += 1;
                                            }
                                        }
                                        let mut prj = archive.project;
                                        if self
                                            .state
                                            .db
                                            .projects
                                            .iter()
                                            .any(|p| p.id == prj.id)
                                        {
                                            prj.id = gen_id("prj");
                                            prj.code = format!("{}-IMP", prj.code);
                                        }
                                        prj.updated_at = today_iso();
                                        let imp_id = prj.id.clone();
                                        let imp_code = prj.code.clone();
                                        self.state.db.upsert_project(&prj);
                                        if let Some(idx) = self
                                            .state
                                            .db
                                            .projects
                                            .iter()
                                            .position(|p| p.id == imp_id)
                                        {
                                            self.state.active_project_idx = idx;
                                        }
                                        self.state.clear_selection();
                                        self.state.mark_dirty();
                                        fit_camera_to_scene(&mut self.vp, &self.state, 1.6);
                                        let msg = if is_en() {
                                            format!(
                                                "Imported {} (+{} materials, +{} templates).",
                                                imp_code, added_mats, added_tpls
                                            )
                                        } else {
                                            format!(
                                                "{} içe aktarıldı (+{} malzeme, +{} şablon).",
                                                imp_code, added_mats, added_tpls
                                            )
                                        };
                                        self.state.notify(msg, now);
                                    }
                                    Err(e) => {
                                        self.state.notify(
                                            format!(
                                                "{}: {}",
                                                tr("Arşiv içe aktarılamadı", "Archive import failed"),
                                                e
                                            ),
                                            now,
                                        );
                                    }
                                }
                            }
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(
                                "IFC / BIM Dışa Aktar (.ifc)",
                                "Export IFC / BIM (.ifc)",
                            ))
                            .clicked()
                        {
                            if let Some(prj) = self.state.active_project().cloned() {
                                let def_name = format!("{}.ifc", prj.code.to_lowercase());
                                if let Some(path) = rfd::FileDialog::new()
                                    .set_file_name(def_name)
                                    .add_filter("IFC BIM", &["ifc"])
                                    .save_file()
                                {
                                    let ifc_text = export_room_ifc(&prj);
                                    let ok = std::fs::write(&path, ifc_text).is_ok();
                                    self.state.notify(
                                        if ok {
                                            tr(
                                                "IFC / BIM (.ifc) dosyası dışa aktarıldı.",
                                                "IFC / BIM (.ifc) file exported.",
                                            )
                                        } else {
                                            tr(
                                                "IFC dosyası yazılamadı.",
                                                "Failed to write IFC file.",
                                            )
                                        },
                                        now,
                                    );
                                }
                            }
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(
                                "Atölye LAN / Paylaşımlı Klasör Eşitle...",
                                "Sync to Shared LAN Folder...",
                            ))
                            .clicked()
                        {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title(tr(
                                    "Paylaşımlı LAN / Bulut Klasörü Seçin",
                                    "Select Shared LAN / Cloud Folder",
                                ))
                                .pick_folder()
                            {
                                match self.state.db.sync_to_shared_folder(&folder) {
                                    Ok(dest) => {
                                        let msg = if is_en() {
                                            format!("Synced shared database -> {}", dest)
                                        } else {
                                            format!("Paylaşımlı veritabanı eşitlendi -> {}", dest)
                                        };
                                        self.state.notify(msg, now);
                                    }
                                    Err(e) => {
                                        self.state.notify(
                                            format!(
                                                "{}: {}",
                                                tr("Eşitleme hatası", "Sync failed"),
                                                e
                                            ),
                                            now,
                                        );
                                    }
                                }
                            }
                            ui.close_menu();
                        }
                        if ui
                            .button(tr(
                                "Harici Dil Paketi Yükle (JSON)...",
                                "Load Language Pack (JSON)...",
                            ))
                            .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Language Pack JSON", &["json"])
                                .pick_file()
                            {
                                let code = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("ext")
                                    .to_string();
                                match std::fs::read_to_string(&path)
                                    .map_err(|e| format!("IO: {}", e))
                                    .and_then(|json| load_external_lang_pack(&code, &json))
                                {
                                    Ok(cnt) => {
                                        let msg = if is_en() {
                                            format!(
                                                "Loaded language pack '{}' ({} entries).",
                                                code, cnt
                                            )
                                        } else {
                                            format!(
                                                "'{}' dil paketi yüklendi ({} çeviri).",
                                                code, cnt
                                            )
                                        };
                                        self.state.notify(msg, now);
                                    }
                                    Err(e) => {
                                        self.state.notify(
                                            format!(
                                                "{}: {}",
                                                tr(
                                                    "Dil paketi yüklenemedi",
                                                    "Failed to load language pack"
                                                ),
                                                e
                                            ),
                                            now,
                                        );
                                    }
                                }
                            }
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr(
                                "MCP Sunucusu (AI Bağlantısı)...",
                                "MCP Server (AI Integration)...",
                            ))
                            .clicked()
                        {
                            self.show_mcp_dialog = true;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr("Çıkış", "Exit")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr("Düzenle", "Edit"), |ui| {
                        if ui.button(tr("Geri Al  (Ctrl+Z)", "Undo  (Ctrl+Z)")).clicked() {
                            self.state.undo(now);
                            ui.close_menu();
                        }
                        if ui.button(tr("İleri Al  (Ctrl+Y)", "Redo  (Ctrl+Y)")).clicked() {
                            self.state.redo(now);
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr("Tümünü Seç  (Ctrl+A)", "Select All  (Ctrl+A)"))
                            .clicked()
                        {
                            self.state.select_all_cabinets();
                            ui.close_menu();
                        }
                        if ui
                            .button(tr("Seçimi Temizle  (Esc)", "Clear Selection  (Esc)"))
                            .clicked()
                        {
                            self.state.clear_selection();
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui.button(tr("Sil  (Del)", "Delete  (Del)")).clicked() {
                            self.state.delete_selected_items(now);
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr("Görünüm", "View"), |ui| {
                        for (idx, lbl) in [
                            (0usize, tr("3D Görünüm", "3D View")),
                            (1usize, tr("3D + 2D Plan", "3D + 2D Plan")),
                            (2usize, tr("2D Plan", "2D Plan")),
                            (3usize, tr("2D Cephe", "2D Elevation")),
                        ] {
                            let checked = self.state.active_tab == AppTab::Designer && self.state.view_mode == idx;
                            if ui.selectable_label(checked, lbl).clicked() {
                                self.state.active_tab = AppTab::Designer;
                                self.state.view_mode = idx;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui
                            .checkbox(
                                &mut self.state.xray_doors,
                                tr("İç Röntgen  (X)", "Interior X-Ray  (X)"),
                            )
                            .changed()
                        {
                            ui.close_menu();
                        }
                        if ui
                            .checkbox(&mut self.state.show_3d_gizmo, tr("3D Gizmo", "3D Gizmo"))
                            .changed()
                        {
                            ui.close_menu();
                        }
                        if ui
                            .checkbox(
                                &mut self.state.snap_enabled,
                                tr("Duvar/Köşe Snap  (S)", "Wall/Corner Snap  (S)"),
                            )
                            .changed()
                        {
                            ui.close_menu();
                        }
                        if self.state.explode_pct > 0.0
                            && ui
                                .button(tr(
                                    "Patlatılmış Görünüm Sıfırla",
                                    "Reset Exploded View",
                                ))
                                .clicked()
                        {
                            self.state.explode_pct = 0.0;
                            self.state.notify(
                                tr("Patlatılmış görünüm sıfırlandı.", "Exploded view reset."),
                                now,
                            );
                            ui.close_menu();
                        }
                        ui.separator();
                        ui.menu_button(tr("Dil / Language", "Language / Dil"), |ui| {
                            if ui
                                .selectable_label(self.state.lang == AppLang::Tr, "Türkçe (TR)")
                                .clicked()
                            {
                                self.state.set_language(AppLang::Tr, now);
                                ui.close_menu();
                            }
                            if ui
                                .selectable_label(self.state.lang == AppLang::En, "English (EN)")
                                .clicked()
                            {
                                self.state.set_language(AppLang::En, now);
                                ui.close_menu();
                            }
                        });
                        let theme_lbl = if self.state.dark_theme {
                            tr("Tema: Windows Açık'a Geç", "Theme: Switch to Light")
                        } else {
                            tr("Tema: Windows Koyu'ya Geç", "Theme: Switch to Dark")
                        };
                        if ui.button(theme_lbl).clicked() {
                            self.state.dark_theme = !self.state.dark_theme;
                            apply_windows_theme(ctx, self.state.dark_theme);
                            self.applied_dark_theme = self.state.dark_theme;
                            self.state.notify(
                                if self.state.dark_theme {
                                    tr(
                                        "Windows Koyu CAD teması etkin.",
                                        "Windows Dark CAD theme enabled.",
                                    )
                                } else {
                                    tr(
                                        "Windows Açık CAD teması etkin.",
                                        "Windows Light CAD theme enabled.",
                                    )
                                },
                                now,
                            );
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr("Tasarım", "Design"), |ui| {
                        if ui
                            .selectable_label(
                                self.state.active_tab == AppTab::Designer,
                                tr("Mekan & Dolap", "Room & Cabinets"),
                            )
                            .clicked()
                        {
                            self.state.active_tab = AppTab::Designer;
                            ui.close_menu();
                        }
                        if ui
                            .selectable_label(
                                self.state.active_tab == AppTab::CustomCad,
                                tr("Özel Parça CAD", "Custom Part CAD"),
                            )
                            .clicked()
                        {
                            self.state.active_tab = AppTab::CustomCad;
                            ui.close_menu();
                        }
                        ui.separator();
                        let auto_selected = self.state.active_tab == AppTab::Designer && self.state.left_tab == 2;
                        if ui
                            .selectable_label(
                                auto_selected,
                                tr(
                                    "Oto Yerleşim (Mutfak / Gardırop)",
                                    "Auto-Layout (Kitchen / Wardrobe)",
                                ),
                            )
                            .clicked()
                        {
                            self.state.active_tab = AppTab::Designer;
                            self.state.left_tab = 2;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr(
                                "Topluluk Kütüphanesi (Hub)...",
                                "Community Library Hub...",
                            ))
                            .clicked()
                        {
                            self.show_community_hub = true;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr("İmalat & CNC", "Manufacturing & CNC"), |ui| {
                        if ui.button(tr("Kesim Listesi", "Cutlist")).clicked() {
                            self.state.active_tab = AppTab::Manufacturing;
                            self.state.mfg_subtab = 1;
                            ui.close_menu();
                        }
                        if ui.button(tr("Plaka Nesting", "Sheet Nesting")).clicked() {
                            self.state.active_tab = AppTab::Manufacturing;
                            self.state.mfg_subtab = 0;
                            ui.close_menu();
                        }
                        if ui.button(tr("CNC G-Kodu", "CNC G-Code")).clicked() {
                            self.state.active_tab = AppTab::Manufacturing;
                            self.state.mfg_subtab = 2;
                            ui.close_menu();
                        }
                        ui.separator();
                        if ui
                            .button(tr(
                                "Modül İmalat Resimleri (Tekil Pafta)",
                                "Module Blueprints (4-View Sheets)",
                            ))
                            .clicked()
                        {
                            self.state.active_tab = AppTab::Manufacturing;
                            self.state.mfg_subtab = 3;
                            ui.close_menu();
                        }
                    });

                    ui.menu_button(tr("Teklif & ERP", "Quote & ERP"), |ui| {
                        for (tab, lbl) in [
                            (AppTab::Dashboard, tr("Panel", "Dashboard")),
                            (AppTab::Quoting, tr("Teklif", "Quote")),
                        ] {
                            if ui.selectable_label(self.state.active_tab == tab, lbl).clicked() {
                                self.state.active_tab = tab;
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        for (tab, lbl) in [
                            (AppTab::Accounts, tr("Cariler", "Customers")),
                            (AppTab::Cash, tr("Kasa", "Cash")),
                            (AppTab::Inventory, tr("Stoklar", "Inventory")),
                            (AppTab::Purchasing, tr("Satın Alma", "Purchasing")),
                            (AppTab::Employees, tr("Personel", "Personnel")),
                            (AppTab::Settings, tr("Ayarlar", "Settings")),
                        ] {
                            if ui.selectable_label(self.state.active_tab == tab, lbl).clicked() {
                                self.state.active_tab = tab;
                                ui.close_menu();
                            }
                        }
                    });
                });
            });

        // 2. Clean Windows Project Toolbar
        let top_frame = egui::Frame::new()
            .fill(chrome_bg)
            .inner_margin(Margin::symmetric(10, 5))
            .stroke(Stroke::new(1.0_f32, divider_col));
        egui::TopBottomPanel::top("top_bar")
            .frame(top_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Clean Windows Desktop Application Title Badge
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(
                            egui::RichText::new("▪")
                                .size(14.5)
                                .strong()
                                .color(win_blue),
                        );
                        ui.label(
                            egui::RichText::new("FurniCAD")
                                .size(13.5)
                                .strong()
                                .color(text_primary),
                        );
                        ui.label(
                            egui::RichText::new("CAD/CAM")
                                .size(10.5)
                                .strong()
                                .color(text_muted),
                        );
                    });

                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(2.0);

                    // Crisp Project Selector Group + Quick New Project
                    ui.label(
                        egui::RichText::new(tr("Proje:", "Project:"))
                            .size(12.0)
                            .color(text_muted),
                    );
                    let cur_title = self
                        .state
                        .active_project()
                        .map(|p| format!("{} — {}", p.code, p.title))
                        .unwrap_or_else(|| tr("Proje Yok", "No Project").into());
                    let prev_idx = self.state.active_project_idx;
                    egui::ComboBox::from_id_salt("top_proj_cb")
                        .width(230.0)
                        .selected_text(egui::RichText::new(cur_title).size(12.0).strong())
                        .show_ui(ui, |ui| {
                            for (i, p) in self.state.db.projects.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.state.active_project_idx,
                                    i,
                                    format!("{} — {}", p.code, p.title),
                                );
                            }
                        });
                    if self.state.active_project_idx != prev_idx {
                        self.state.selected_drawing_cab_idx = 0;
                        self.state.clear_selection();
                        self.state.mark_dirty();
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr("+ Yeni", "+ New"))
                                    .size(11.5)
                                    .strong(),
                            )
                            .corner_radius(CornerRadius::same(3)),
                        )
                        .on_hover_text(tr("Yeni proje oluştur", "Create new project"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        self.create_new_project(now);
                    }

                    // Compact Multi-Room Selector + "+ Oda" / "+ Room" button
                    if let Some(prj_ref) = self.state.active_project() {
                        let room_names: Vec<String> = if prj_ref.rooms.is_empty() {
                            vec![tr("Ana Oda", "Main Room").to_string()]
                        } else {
                            prj_ref.rooms.iter().map(|r| r.name.clone()).collect()
                        };
                        let cur_room_idx = prj_ref
                            .active_room_idx
                            .min(room_names.len().saturating_sub(1));
                        let cur_room_lbl = room_names
                            .get(cur_room_idx)
                            .cloned()
                            .unwrap_or_else(|| tr("Ana Oda", "Main Room").to_string());
                        let mut target_room_idx = cur_room_idx;
                        let mut add_room_clicked = false;

                        ui.separator();
                        ui.label(
                            egui::RichText::new(tr("Oda:", "Room:"))
                                .size(11.5)
                                .color(text_muted),
                        );
                        egui::ComboBox::from_id_salt("top_room_cb")
                            .width(126.0)
                            .selected_text(egui::RichText::new(cur_room_lbl).size(11.5).strong())
                            .show_ui(ui, |ui| {
                                for (ri, rname) in room_names.iter().enumerate() {
                                    ui.selectable_value(&mut target_room_idx, ri, rname);
                                }
                            });
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(tr("+ Oda", "+ Room"))
                                        .size(11.5)
                                        .strong(),
                                )
                                .corner_radius(CornerRadius::same(3)),
                            )
                            .on_hover_text(tr(
                                "Bu projeye yeni bir oda ekle",
                                "Add a new room to this project",
                            ))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            add_room_clicked = true;
                        }

                        if add_room_clicked {
                            self.state.add_room_to_active_project(now);
                            fit_camera_to_scene(&mut self.vp, &self.state, 1.6);
                        } else if target_room_idx != cur_room_idx {
                            self.state.switch_active_room(target_room_idx, now);
                            fit_camera_to_scene(&mut self.vp, &self.state, 1.6);
                        }
                    }

                    // Right-aligned desktop status strip + Theme & TR|EN Language Toggle
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pill_bg = if dark { Color32::from_rgb(41, 44, 51) } else { Color32::WHITE };
                        let dot_col = if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) };

                        // SQLite status indicator
                        let db_err = self.state.db.last_db_error.as_deref();
                        let (db_dot_col, db_label, db_stroke_col, db_tip) = if let Some(err) = db_err {
                            let warn_col = if dark {
                                Color32::from_rgb(248, 113, 113)
                            } else {
                                Color32::from_rgb(196, 43, 28)
                            };
                            (
                                warn_col,
                                "SQLite !",
                                warn_col,
                                format!("{}: {}", tr("Son SQLite hatası", "Last SQLite error"), err),
                            )
                        } else {
                            (
                                dot_col,
                                "SQLite",
                                divider_col,
                                tr(
                                    "Yerel SQLite veritabanı bağlı ve otomatik senkronize",
                                    "Local SQLite database connected & auto-synced",
                                )
                                .to_string(),
                            )
                        };
                        egui::Frame::new()
                            .fill(pill_bg)
                            .stroke(Stroke::new(1.0_f32, db_stroke_col))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;
                                    ui.label(egui::RichText::new("•").size(13.0).color(db_dot_col));
                                    ui.label(
                                        egui::RichText::new(db_label).size(11.0).color(
                                            if db_err.is_some() { db_dot_col } else { text_muted },
                                        ),
                                    );
                                });
                            })
                            .response
                            .on_hover_text(db_tip);

                        // Light / Dark Theme Toggle Button
                        let theme_btn_lbl = if dark {
                            tr("Açık", "Light")
                        } else {
                            tr("Koyu", "Dark")
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(theme_btn_lbl)
                                        .size(11.5)
                                        .strong()
                                        .color(text_primary),
                                )
                                .fill(pill_bg)
                                .stroke(Stroke::new(1.0_f32, divider_col))
                                .corner_radius(CornerRadius::same(3)),
                            )
                            .on_hover_text(tr(
                                "Açık / Koyu Windows temasını değiştir",
                                "Switch Light / Dark Windows theme",
                            ))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            self.state.dark_theme = !self.state.dark_theme;
                            apply_windows_theme(ctx, self.state.dark_theme);
                            self.applied_dark_theme = self.state.dark_theme;
                            self.state.notify(
                                if self.state.dark_theme {
                                    tr(
                                        "Windows Koyu CAD teması etkin.",
                                        "Windows Dark CAD theme enabled.",
                                    )
                                } else {
                                    tr(
                                        "Windows Açık CAD teması etkin.",
                                        "Windows Light CAD theme enabled.",
                                    )
                                },
                                now,
                            );
                        }

                        // Crisp Prominent TR | EN Segmented Language Toggle Pill
                        let mut pending_lang: Option<AppLang> = None;
                        let active_lang = self.state.lang;
                        let active_pill_bg = Color32::from_rgb(0, 103, 192);
                        egui::Frame::new()
                            .fill(pill_bg)
                            .stroke(Stroke::new(1.0_f32, divider_col))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::same(2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    for (lang_opt, code_lbl, tip) in [
                                        (AppLang::Tr, "TR", "Türkçe arayüz ve imalat çıktıları"),
                                        (AppLang::En, "EN", "English UI & manufacturing exports"),
                                    ] {
                                        let is_sel = active_lang == lang_opt;
                                        let (fg, bg) = if is_sel {
                                            (Color32::WHITE, active_pill_bg)
                                        } else {
                                            (text_muted, Color32::TRANSPARENT)
                                        };
                                        let btn = egui::Button::new(
                                            egui::RichText::new(code_lbl)
                                                .size(11.0)
                                                .strong()
                                                .color(fg),
                                        )
                                        .fill(bg)
                                        .stroke(Stroke::NONE)
                                        .corner_radius(CornerRadius::same(2))
                                        .min_size(Vec2::new(28.0, 18.0));
                                        if ui
                                            .add(btn)
                                            .on_hover_text(tip)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .clicked()
                                            && !is_sel
                                        {
                                            pending_lang = Some(lang_opt);
                                        }
                                    }
                                });
                            });
                        if let Some(new_lang) = pending_lang {
                            self.state.set_language(new_lang, now);
                        }

                        if self.state.active_tab == AppTab::Designer {
                            ui.label(
                                egui::RichText::new(tr(
                                    "Ctrl+Z/Y · Ctrl+S · F Odak · S Snap · X Röntgen",
                                    "Ctrl+Z/Y · Ctrl+S · F Fit · S Snap · X X-Ray",
                                ))
                                .size(11.0)
                                .color(text_muted),
                            );
                        }
                    });
                });
            });

        // 3. Classic Windows Left Module Rail
        let nav_frame = egui::Frame::new()
            .fill(chrome_bg)
            .inner_margin(Margin::symmetric(7, 8))
            .stroke(Stroke::new(1.0_f32, divider_col));
        egui::SidePanel::left("nav_panel")
            .resizable(false)
            .exact_width(176.0)
            .frame(nav_frame)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;

                nav_section_header(ui, tr("TASARIM & ÜRETİM", "DESIGN & CAM"), dark);
                let design_items = [
                    (AppTab::Dashboard, "▪", tr("Panel & İş Emri", "Dashboard & Jobs")),
                    (AppTab::Designer, "►", tr("Mekan & Dolap", "Room & Cabinets")),
                    (AppTab::CustomCad, "+", tr("Özel Parça CAD", "Custom Part CAD")),
                    (AppTab::Manufacturing, "»", tr("İmalat & CNC", "Manufacturing & CNC")),
                    (AppTab::Quoting, "₺", tr("Teklif & Onay", "Quote & Approval")),
                ];
                for (tab, icon, lbl) in design_items {
                    if nav_rail_item(ui, icon, lbl, self.state.active_tab == tab, dark).clicked() {
                        self.state.active_tab = tab;
                    }
                }

                ui.add_space(6.0);
                ui.separator();

                nav_section_header(ui, tr("ATÖLYE ERP", "WORKSHOP ERP"), dark);
                let erp_items = [
                    (AppTab::Accounts, "•", tr("Cariler", "Customers")),
                    (AppTab::Cash, "₺", tr("Kasa / Çek", "Cash & Bank")),
                    (AppTab::Inventory, "▪", tr("Stoklar", "Inventory")),
                    (AppTab::Purchasing, "→", tr("Satın Alma", "Purchasing")),
                    (AppTab::Employees, "•", tr("Personel", "Personnel")),
                    (AppTab::Settings, "±", tr("Ayarlar", "Settings")),
                ];
                for (tab, icon, lbl) in erp_items {
                    if nav_rail_item(ui, icon, lbl, self.state.active_tab == tab, dark).clicked() {
                        self.state.active_tab = tab;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let foot_bg = if dark { Color32::from_rgb(38, 41, 48) } else { Color32::from_rgb(235, 237, 240) };
                    egui::Frame::new()
                        .fill(foot_bg)
                        .stroke(Stroke::new(1.0_f32, divider_col))
                        .corner_radius(CornerRadius::same(3))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(format!(
                                    "FurniCAD v{} · Glow 3D",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(10.5)
                                .color(text_muted),
                            );
                        });
                });
            });

        // 4. Persistent Bottom Classic Windows Status Bar
        let status_frame = egui::Frame::new()
            .fill(status_bg)
            .inner_margin(Margin::symmetric(8, 3))
            .stroke(Stroke::new(1.0_f32, status_top_col));
        egui::TopBottomPanel::bottom("cad_bottom_status_bar")
            .exact_height(30.0)
            .frame(status_frame)
            .show(ctx, |ui| {
                render_bottom_status_bar(ui, &mut self.state);
            });

        // 5. Main Workspace
        egui::CentralPanel::default().show(ctx, |ui| {
            match self.state.active_tab {
                AppTab::Dashboard => render_dashboard(ui, &mut self.state, now),
                AppTab::Designer => render_designer(ui, &mut self.vp, &mut self.p2, &mut self.state, now),
                AppTab::CustomCad => render_custom_cad(ui, &mut self.state, now),
                AppTab::Manufacturing => render_manufacturing(ui, &mut self.state, now),
                AppTab::Quoting => render_quoting(ui, &mut self.state, now),
                AppTab::Accounts => render_accounts(ui, &mut self.state, now),
                AppTab::Cash => render_cash(ui, &mut self.state, now),
                AppTab::Inventory => render_inventory(ui, &mut self.state, now),
                AppTab::Purchasing => render_purchasing(ui, &mut self.state, now),
                AppTab::Employees => render_employees(ui, &mut self.state),
                AppTab::Settings => render_settings(ui, &mut self.state, now),
            }
        });

        // Community Catalog & Manufacturer Library Hub Modal (#59)
        if self.show_community_hub {
            let mut open = self.show_community_hub;
            let packs = load_builtin_community_packs();
            let mut install_pack: Option<CommunityLibraryPack> = None;
            let mut import_json_req = false;
            let mut share_templates_req = false;
            let card_bg = if dark {
                Color32::from_rgb(35, 38, 45)
            } else {
                Color32::from_rgb(248, 250, 252)
            };

            egui::Window::new(tr(
                "Topluluk & Üretici Kütüphanesi (Hub)",
                "Community & Manufacturer Library Hub",
            ))
            .id(egui::Id::new("community_library_hub_dialog"))
            .open(&mut open)
            .resizable(true)
            .collapsible(false)
            .default_width(680.0)
            .default_height(520.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(tr(
                        "Egger, Kastamonu, Kronospan dekor kartelaları, hazır Türk/AB dolap şablonları ve Blum/Hettich/Samet aksesuar paketlerini tek tıkla veritabanınıza yükleyin veya kendi şablonlarınızı JSON olarak paylaşın.",
                        "Install curated Egger, Kastamonu, Kronospan decor palettes, ready-made cabinet templates, and Blum/Hettich/Samet hardware packs in one click, or share your own templates as JSON.",
                    ))
                    .size(12.0)
                    .color(text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(tr("JSON Paket İçe Aktar", "Import JSON Pack"))
                        .clicked()
                    {
                        import_json_req = true;
                    }
                    if ui
                        .button(tr("Şablonlarımı JSON Paylaş", "Share My Templates (JSON)"))
                        .on_hover_text(tr(
                            "Kayıtlı kullanıcı dolap şablonlarınızı paylaşılabilir topluluk JSON paketi olarak dışa aktarır",
                            "Exports your saved user cabinet templates as a shareable community JSON pack",
                        ))
                        .clicked()
                    {
                        share_templates_req = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new(if is_en() {
                                format!(
                                    "DB: {} materials · {} templates · {} hardware",
                                    self.state.db.materials.len(),
                                    self.state.db.user_templates.len(),
                                    self.state.db.hardware.len()
                                )
                            } else {
                                format!(
                                    "Stok: {} malzeme · {} şablon · {} hırdavat",
                                    self.state.db.materials.len(),
                                    self.state.db.user_templates.len(),
                                    self.state.db.hardware.len()
                                )
                            })
                            .size(11.0)
                            .color(text_muted),
                        );
                    });
                });
                ui.separator();

                egui::ScrollArea::vertical()
                    .id_salt("community_hub_packs_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for pack in &packs {
                            egui::Frame::new()
                                .fill(card_bg)
                                .stroke(Stroke::new(1.0_f32, divider_col))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    egui::RichText::new(&pack.name)
                                                        .strong()
                                                        .size(13.0)
                                                        .color(text_primary),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!(
                                                        "[{} · v{}]",
                                                        pack.manufacturer, pack.version
                                                    ))
                                                    .size(11.0)
                                                    .color(win_blue),
                                                );
                                            });
                                            ui.label(
                                                egui::RichText::new(&pack.description)
                                                    .size(11.5)
                                                    .color(text_muted),
                                            );
                                            ui.label(
                                                egui::RichText::new(if is_en() {
                                                    format!(
                                                        "Category: {} · {} material(s), {} template(s), {} hardware item(s)",
                                                        pack.category,
                                                        pack.materials.len(),
                                                        pack.templates.len(),
                                                        pack.hardware.len()
                                                    )
                                                } else {
                                                    format!(
                                                        "Kategori: {} · {} malzeme, {} şablon, {} hırdavat",
                                                        pack.category,
                                                        pack.materials.len(),
                                                        pack.templates.len(),
                                                        pack.hardware.len()
                                                    )
                                                })
                                                .size(11.0)
                                                .color(text_primary),
                                            );
                                        });
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            egui::RichText::new(tr(
                                                                "Paketi Yükle",
                                                                "Install Pack",
                                                            ))
                                                            .strong()
                                                            .color(Color32::WHITE),
                                                        )
                                                        .fill(win_blue),
                                                    )
                                                    .clicked()
                                                {
                                                    install_pack = Some(pack.clone());
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
            });
            self.show_community_hub = open;

            if let Some(pack) = install_pack {
                let (m_added, t_added) = install_pack_into_db(&pack, &mut self.state.db);
                self.state.mark_dirty();
                let msg = if is_en() {
                    format!(
                        "Installed '{}': +{} material(s), +{} template(s).",
                        pack.name, m_added, t_added
                    )
                } else {
                    format!(
                        "'{}' yüklendi: +{} malzeme, +{} şablon.",
                        pack.name, m_added, t_added
                    )
                };
                self.state.notify(msg, now);
            }
            if import_json_req {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Community Pack JSON", &["json"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path)
                        .map_err(|e| format!("IO: {}", e))
                        .and_then(|txt| parse_community_pack_json(&txt))
                    {
                        Ok(imp_packs) => {
                            let mut total_m = 0usize;
                            let mut total_t = 0usize;
                            for p in &imp_packs {
                                let (m, t) = install_pack_into_db(p, &mut self.state.db);
                                total_m += m;
                                total_t += t;
                            }
                            self.state.mark_dirty();
                            let msg = if is_en() {
                                format!(
                                    "Imported {} pack(s): +{} material(s), +{} template(s).",
                                    imp_packs.len(),
                                    total_m,
                                    total_t
                                )
                            } else {
                                format!(
                                    "{} paket içe aktarıldı: +{} malzeme, +{} şablon.",
                                    imp_packs.len(),
                                    total_m,
                                    total_t
                                )
                            };
                            self.state.notify(msg, now);
                        }
                        Err(e) => {
                            self.state.notify(
                                format!("{}: {}", tr("Paket okunamadı", "Pack import failed"), e),
                                now,
                            );
                        }
                    }
                }
            }
            if share_templates_req {
                let pack = CommunityLibraryPack {
                    id: gen_id("pack_user"),
                    name: format!(
                        "{} — {}",
                        self.state.db.settings.company_name,
                        tr("Şablon Paketi", "Template Pack")
                    ),
                    manufacturer: self.state.db.settings.company_name.clone(),
                    category: "templates".into(),
                    version: "1.0".into(),
                    description: tr(
                        "FurniCAD kullanıcı dolap şablonları paylaşım paketi",
                        "FurniCAD user cabinet templates community share pack",
                    )
                    .into(),
                    materials: Vec::new(),
                    templates: self.state.db.user_templates.clone(),
                    hardware: Vec::new(),
                };
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("furnicad_templates_pack.json")
                    .add_filter("Community Pack JSON", &["json"])
                    .save_file()
                {
                    match export_community_pack_json(&pack)
                        .and_then(|json| std::fs::write(&path, json).map_err(|e| format!("IO: {}", e)))
                    {
                        Ok(()) => {
                            let msg = if is_en() {
                                format!("Exported {} template(s) as community JSON pack.", pack.templates.len())
                            } else {
                                format!("{} şablon topluluk JSON paketi olarak paylaşıldı.", pack.templates.len())
                            };
                            self.state.notify(msg, now);
                        }
                        Err(e) => {
                            self.state.notify(
                                format!("{}: {}", tr("Paylaşım hatası", "Export failed"), e),
                                now,
                            );
                        }
                    }
                }
            }
        }

        // MCP Server Configuration & Tool Catalog Modal
        if self.show_mcp_dialog {
            let mut open = self.show_mcp_dialog;
            let exe_path = std::env::current_exe()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| "AtolyeCAD.exe".to_string());
            let db_path_display = self.state.db.db_path.replace('\\', "/");
            let mut config_json = mcp::mcp_client_config_json(&exe_path, Some(&db_path_display));
            let card_bg = if dark {
                Color32::from_rgb(35, 38, 45)
            } else {
                Color32::from_rgb(248, 250, 252)
            };

            egui::Window::new(tr(
                "MCP Sunucusu (AI Bağlantısı)",
                "MCP Server (AI Integration)",
            ))
                .id(egui::Id::new("mcp_server_dialog"))
                .open(&mut open)
                .resizable(true)
                .collapsible(false)
                .default_width(680.0)
                .default_height(560.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(
                        egui::RichText::new(tr(
                            "FurniCAD dahili Model Context Protocol (MCP) JSON-RPC 2.0 stdio sunucusu ile AI ajanları projelerinizi okuyabilir, dolap ekleyip güncelleyebilir, kesim listesi ve CNC dosyalarını üretebilir.",
                            "With FurniCAD's built-in Model Context Protocol (MCP) JSON-RPC 2.0 stdio server, AI agents can inspect projects, add/update cabinets, and generate cutlists, blueprints, and CNC files.",
                        ))
                        .size(12.0)
                        .color(text_muted),
                    );
                    ui.add_space(6.0);

                    egui::Frame::new()
                        .fill(card_bg)
                        .stroke(Stroke::new(1.0_f32, divider_col))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            egui::Grid::new("mcp_paths_grid")
                                .num_columns(2)
                                .spacing([10.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(tr("Komut:", "Command:"))
                                            .strong()
                                            .color(text_muted),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!("{} --mcp", exe_path))
                                            .monospace()
                                            .size(11.5)
                                            .color(text_primary),
                                    );
                                    ui.end_row();

                                    ui.label(
                                        egui::RichText::new("SQLite DB:")
                                            .strong()
                                            .color(text_muted),
                                    );
                                    ui.label(
                                        egui::RichText::new(&db_path_display)
                                            .monospace()
                                            .size(11.5)
                                            .color(text_primary),
                                    );
                                    ui.end_row();

                                    ui.label(
                                        egui::RichText::new(tr("Protokol:", "Protocol:"))
                                            .strong()
                                            .color(text_muted),
                                    );
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "MCP JSON-RPC 2.0 (stdio) · {} v{} · 2024-11-05 / 2025-03-26",
                                            mcp::MCP_SERVER_NAME,
                                            mcp::MCP_SERVER_VERSION
                                        ))
                                        .size(11.5)
                                        .color(text_primary),
                                    );
                                    ui.end_row();
                                });
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(tr(
                                "İstemci JSON Konfigürasyonu (mcpServers.furnicad)",
                                "Client JSON Configuration (mcpServers.furnicad)",
                            ))
                            .strong()
                            .size(12.5)
                            .color(text_primary),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(tr(
                                    "JSON Konfigürasyonu Kopyala",
                                    "Copy JSON Configuration",
                                ))
                                .clicked()
                            {
                                ctx.copy_text(config_json.clone());
                                self.state.notify(
                                    tr(
                                        "MCP JSON konfigürasyonu panoya kopyalandı.",
                                        "MCP JSON configuration copied to clipboard.",
                                    ),
                                    now,
                                );
                            }
                        });
                    });
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::multiline(&mut config_json)
                            .font(TextStyle::Monospace)
                            .desired_rows(9)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );

                    ui.add_space(8.0);
                    let mcp_tools = mcp::tool_catalog_summary();
                    let mcp_resources = mcp::resource_catalog_summary();
                    let tools_hdr = if is_en() {
                        format!(
                            "Available MCP Tools ({}) & Resources ({})",
                            mcp_tools.len(),
                            mcp_resources.len()
                        )
                    } else {
                        format!(
                            "Kullanılabilir MCP Araçları ({}) ve Kaynaklar ({})",
                            mcp_tools.len(),
                            mcp_resources.len()
                        )
                    };
                    ui.label(
                        egui::RichText::new(tools_hdr)
                            .strong()
                            .size(12.5)
                            .color(text_primary),
                    );
                    ui.add_space(3.0);

                    egui::ScrollArea::vertical()
                        .id_salt("mcp_tools_scroll")
                        .max_height(210.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Grid::new("mcp_tools_table")
                                .striped(true)
                                .num_columns(2)
                                .spacing([12.0, 5.0])
                                .min_col_width(180.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(tr("Araç / Kaynak", "Tool / Resource"))
                                            .strong()
                                            .color(win_blue),
                                    );
                                    ui.label(
                                        egui::RichText::new(tr("Açıklama", "Description"))
                                            .strong()
                                            .color(win_blue),
                                    );
                                    ui.end_row();

                                    for (name, desc) in &mcp_tools {
                                        ui.label(
                                            egui::RichText::new(*name)
                                                .monospace()
                                                .size(11.5)
                                                .strong()
                                                .color(text_primary),
                                        );
                                        ui.label(egui::RichText::new(*desc).size(11.5).color(text_muted));
                                        ui.end_row();
                                    }

                                    for (uri, desc) in &mcp_resources {
                                        ui.label(
                                            egui::RichText::new(*uri)
                                                .monospace()
                                                .size(11.5)
                                                .color(win_blue),
                                        );
                                        ui.label(egui::RichText::new(*desc).size(11.5).color(text_muted));
                                        ui.end_row();
                                    }
                                });
                        });
                });
            self.show_mcp_dialog = open;
        }

        // Toast notification overlay (Native Windows Info Popup)
        if let Some((msg, until)) = self.state.toast.clone() {
            if now < until {
                let toast_bg = if dark { Color32::from_rgb(41, 44, 51) } else { Color32::WHITE };
                let toast_border = win_blue;
                egui::Area::new(egui::Id::new("toast_area"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -38.0))
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(toast_bg)
                            .stroke(Stroke::new(1.2_f32, toast_border))
                            .corner_radius(CornerRadius::same(4))
                            .shadow(egui::epaint::Shadow {
                                offset: [0, 2],
                                blur: 8,
                                spread: 0,
                                color: Color32::from_black_alpha(38),
                            })
                            .inner_margin(Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("•")
                                            .size(13.0)
                                            .color(win_blue),
                                    );
                                    ui.label(
                                        egui::RichText::new(msg)
                                            .size(12.0)
                                            .strong()
                                            .color(text_primary),
                                    );
                                });
                            });
                    });
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            } else {
                self.state.toast = None;
            }
        }
    }
}

fn resolve_db_path() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("atolye-cad-rust.sqlite").to_string_lossy().to_string();
        }
    }
    "atolye-cad-rust.sqlite".into()
}

fn resolve_mcp_db_path(explicit_db: Option<String>) -> String {
    if let Some(p) = explicit_db {
        if !p.trim().is_empty() {
            return p;
        }
    }
    let cwd_db = PathBuf::from("atolye-cad-rust.sqlite");
    if cwd_db.exists() {
        return cwd_db.to_string_lossy().to_string();
    }
    resolve_db_path()
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--mcp-info") {
        println!("{}", mcp::server_info_json());
        return Ok(());
    }
    if args.iter().any(|a| a == "--mcp") {
        let mut explicit_db: Option<String> = None;
        let mut i = 0usize;
        while i < args.len() {
            if args[i] == "--db" {
                if let Some(next) = args.get(i + 1) {
                    explicit_db = Some(next.clone());
                    i += 1;
                }
            } else if let Some(rest) = args[i].strip_prefix("--db=") {
                explicit_db = Some(rest.to_string());
            }
            i += 1;
        }
        let db_path = resolve_mcp_db_path(explicit_db);
        if let Err(e) = mcp::run_stdio_server(&db_path) {
            eprintln!("[furnicad-mcp] kritik hata: {}", e);
            std::process::exit(1);
        }
        return Ok(());
    }

    let db_path = resolve_db_path();
    let db = match AppDatabase::open(&db_path) {
        Ok(db) => db,
        Err(e) => {
            let msg = format!("SQLite veritabanı açılamadı ({}): {}", db_path, e);
            eprintln!("[FurniCAD] {}", msg);
            return Err(eframe::Error::AppCreation(msg.into()));
        }
    };
    let initial_lang = db.get_ui_lang();
    set_lang(initial_lang);
    let initial_title = tr(
        "FurniCAD — 3D Parametrik Mobilya CAD/CAM & Atölye ERP",
        "FurniCAD — 3D Parametric Furniture CAD/CAM & Workshop ERP",
    );
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(initial_title)
            .with_inner_size([1480.0, 920.0])
            .with_min_inner_size([1100.0, 680.0]),
        renderer: eframe::Renderer::Glow,
        depth_buffer: 24,
        ..Default::default()
    };
    eframe::run_native(
        "AtolyeCAD Rust",
        opts,
        Box::new(move |cc| Ok(Box::new(AtolyeApp::new(cc, db)))),
    )
}

#[cfg(test)]
mod tests {
    use super::core::cabinet_engine::*;
    use super::core::cam_export::*;
    use super::core::cost_engine::*;
    use super::core::kitchen_generator::*;
    use super::core::material_resolver::*;
    use super::core::room_engine::*;
    use super::core::types::*;
    use super::db::database::AppDatabase;
    use super::ui::app_state::{RenderMode3D, Selection};
    use super::ui::cad_camera::{CadCamera, ProjectionMode};
    use super::ui::plan2d::select_cabinets_in_box;
    use super::ui::viewport3d::{build_gl_scene, pick_3d, ray_aabb_intersect, screen_to_ray};
    use eframe::egui::{Pos2, Rect, Vec2};
    use glam::{Mat4, Vec3};

    #[test]
    fn test_raycast_3d_pick_cabinet_and_fixture() {
        let mut design = RoomDesign {
            width: 4000.0, depth: 3000.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::U, 4000.0, 3000.0, 2700.0);
        let cab = create_cabinet_from_preset("c1", CabinetCategory::Base, 400.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let bb = cabinet_world_aabb(&cab);
        design.cabinets.push(cab);

        let eye = Vec3::new(0.8, 0.5, 2.5);
        let target = Vec3::new(0.8, 0.4, 0.35);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh_gl(45.0_f32.to_radians(), 1.6, 0.05, 50.0);
        let inv_vp = (proj * view).inverse();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 500.0));
        let ray = screen_to_ray(Pos2::new(400.0, 250.0), rect, inv_vp);
        assert!(ray_aabb_intersect(&ray, &bb).is_some());
        assert_eq!(pick_3d(&ray, &design), Selection::Cabinet("c1".into()));
    }

    #[test]
    fn test_solid_collision_resolution() {
        let mut design = RoomDesign {
            width: 4000.0, depth: 3000.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::I, 4000.0, 3000.0, 2700.0);
        let fixed = create_cabinet_from_preset("c_fixed", CabinetCategory::Base, 500.0, 75.0, "m", "m", "m", "b");
        design.cabinets.push(fixed.clone());

        // Attempt to place another base cabinet overlapping the fixed one
        let mut moving = create_cabinet_from_preset("c_move", CabinetCategory::Base, 700.0, 75.0, "m", "m", "m", "b");
        let res = resolve_cabinet_placement(&moving, &design, 150.0);
        assert!(!res.collided_with.is_empty(), "Collision should be detected and resolved");
        moving.x = res.x; moving.y = res.y; moving.z = res.z;
        let bb1 = cabinet_world_aabb(&fixed);
        let bb2 = cabinet_world_aabb(&moving);
        assert!(!bb1.intersects(&bb2, 2.0), "Resolved base cabinets must NOT overlap");

        // Upper cabinet above base cabinet must NOT collide
        let wall = create_cabinet_from_preset("c_wall", CabinetCategory::Wall, 500.0, 75.0, "m", "m", "m", "b");
        let res_w = resolve_cabinet_placement(&wall, &design, 150.0);
        assert!(res_w.collided_with.is_empty(), "Upper wall cabinet should pass freely above base cabinet");

        // Tall cabinet overlapping base cabinet MUST collide
        let tall = create_cabinet_from_preset("c_tall", CabinetCategory::OvenTall, 700.0, 75.0, "m", "m", "m", "b");
        let res_t = resolve_cabinet_placement(&tall, &design, 150.0);
        assert!(!res_t.collided_with.is_empty(), "Tall cabinet must collide with base cabinet");
    }

    #[test]
    fn test_interchangeable_convert_preserves_geometry_and_materials() {
        let mut cab = create_cabinet_from_preset("c1", CabinetCategory::Base, 800.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        cab.width = 750.0;
        cab.rotation_y = 90.0;
        convert_cabinet_category(&mut cab, CabinetCategory::Drawer, Some(3));
        assert_eq!(cab.category, CabinetCategory::Drawer);
        assert_eq!(cab.drawer_count, 3);
        assert_eq!(cab.door_count, 0);
        assert_eq!(cab.width, 750.0);
        assert_eq!(cab.x, 800.0);
        assert_eq!(cab.z, 75.0);
        assert_eq!(cab.rotation_y, 90.0);
        assert_eq!(cab.front_material_id, "mat_antrasit_mdf");

        convert_cabinet_category(&mut cab, CabinetCategory::Sink, None);
        assert_eq!(cab.appliance, ApplianceType::Sink);
        assert_eq!(cab.drawer_count, 0);
        assert_eq!(cab.door_count, 2);
    }

    #[test]
    fn test_wall_fixtures_and_utility_warnings() {
        let mut design = RoomDesign {
            width: 4200.0, depth: 3600.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::U, 4200.0, 3600.0, 2700.0);
        assert!(design.fixtures.iter().any(|f| f.kind == WallFixtureKind::Window));
        assert!(design.fixtures.iter().any(|f| f.kind == WallFixtureKind::GasPipeValve));
        assert!(design.fixtures.iter().any(|f| f.kind == WallFixtureKind::WaterValve));
        assert!(design.fixtures.iter().any(|f| f.kind == WallFixtureKind::ElectricalOutlet));
        assert!(design.fixtures.iter().any(|f| f.kind == WallFixtureKind::CombiBoiler));

        // Cabinet right in front of the gas valve at offset 1240mm, elev 1120mm
        let tall = create_cabinet_from_preset("c_gas", CabinetCategory::Tall, 1000.0, 75.0, "m", "m", "m", "b");
        let res = resolve_cabinet_placement(&tall, &design, 150.0);
        assert!(!res.utility_warnings.is_empty(), "Tall cabinet blocking gas valve should emit a warning");
    }

    #[test]
    fn test_manufacturing_cam_and_sqlite_erp_roundtrip() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_rust_test_{}.sqlite", gen_id("db")));
        let mut db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = db.projects[0].clone();

        // Corner L contour & sloped wardrobe & column notch
        let lcab = create_cabinet_from_preset("lc", CabinetCategory::CornerLBase, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let (lparts, _, _, _) = generate_cabinet_parts(&lcab, &db.materials, &db.hardware, 0, None);
        assert!(lparts.iter().any(|p| p.contour.len() == 6), "L-corner should produce 6-point contour");

        let scab = create_cabinet_from_preset("sc", CabinetCategory::SlopedWardrobe, 0.0, 0.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08");
        let (sparts, _, _, _) = generate_cabinet_parts(&scab, &db.materials, &db.hardware, 0, None);
        assert!(sparts.iter().any(|p| !p.contour.is_empty()), "Sloped wardrobe should produce angled contour");

        // Bundle, nesting (both modes), DXF, GRBL & Mach3 G-Code
        for mode in [NestingMode::MaxRects, NestingMode::Guillotine] {
            let bundle = build_manufacturing_bundle(&prj, &db.materials, &db.bands, &db.hardware, &db.settings, mode);
            assert_eq!(bundle.nesting.unplaced_count, 0, "All parts including masif table must nest");
            assert!(bundle.cost.countertop_cost > 0.0);
            let sh = &bundle.nesting.sheets[0];
            for i in 0..sh.placements.len() {
                for j in (i + 1)..sh.placements.len() {
                    let a = &sh.placements[i];
                    let b = &sh.placements[j];
                    let ov = !(a.x + a.width <= b.x + 0.5 || b.x + b.width <= a.x + 0.5 || a.y + a.height <= b.y + 0.5 || b.y + b.height <= a.y + 0.5);
                    assert!(!ov, "Nested parts must not overlap");
                }
            }
            let dxf = export_sheet_dxf(sh);
            assert!(dxf.contains("EOF") && dxf.contains("POLYLINE"));
            let (gc_grbl, _, _) = export_sheet_gcode(sh, &db.tools, &CncSettings { post_processor: 0, ..Default::default() });
            assert!(gc_grbl.contains("GRBL") && gc_grbl.contains("M30"));
            let (gc_mach, _, _) = export_sheet_gcode(sh, &db.tools, &CncSettings { post_processor: 1, ..Default::default() });
            assert!(gc_mach.contains("MACH3") && gc_mach.contains("M6"));
        }

        // Approve & send to production SQLite roundtrip
        let res = db.approve_and_send_to_production(&prj.id, NestingMode::MaxRects);
        assert!(res.is_some());
        let (ded, _) = res.unwrap();
        assert!(ded > 0);
        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_3d_render_modes_geometry() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_rust_modes_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = &db.projects[0];
        let eye = Vec3::new(4.0, 2.6, 5.0);
        let vp = Mat4::perspective_rh_gl(45.0_f32.to_radians(), 1.6, 0.05, 80.0)
            * Mat4::look_at_rh(eye, Vec3::new(1.8, 0.9, 1.0), Vec3::Y);

        let s_wire = build_gl_scene(&prj.design, &db.materials, &db.hardware, vp, eye, RenderMode3D::Wireframe, 38.0, 0.0, false, true, true, &Selection::None, &[], &[], None, &Selection::None, false);
        assert!(s_wire.opaque_verts.is_empty(), "Wireframe must have no opaque faces");
        assert!(!s_wire.line_verts.is_empty(), "Wireframe must emit lines");

        let s_cad = build_gl_scene(&prj.design, &db.materials, &db.hardware, vp, eye, RenderMode3D::ShadedEdges, 38.0, 0.0, false, true, true, &Selection::None, &[], &[], None, &Selection::None, false);
        assert!(!s_cad.opaque_verts.is_empty(), "CAD mode must have shaded faces");
        assert!(!s_cad.line_verts.is_empty(), "CAD mode must have edge lines");

        let s_solid = build_gl_scene(&prj.design, &db.materials, &db.hardware, vp, eye, RenderMode3D::Solid, 38.0, 0.0, false, true, true, &Selection::None, &[], &[], None, &Selection::None, false);
        assert!(!s_solid.opaque_verts.is_empty(), "Solid mode must have opaque faces");
        assert!(s_solid.line_verts.len() < s_cad.line_verts.len() / 4, "Solid mode must NOT emit object wireframe edges");

        let s_studio = build_gl_scene(&prj.design, &db.materials, &db.hardware, vp, eye, RenderMode3D::StudioRender, 38.0, 0.0, false, true, true, &Selection::None, &[], &[], None, &Selection::None, false);
        assert!(!s_studio.opaque_verts.is_empty(), "StudioRender must have opaque faces");
        assert!(!s_studio.shadow_verts.is_empty(), "StudioRender must emit floor shadows");
        assert!(s_studio.line_verts.is_empty(), "StudioRender must have zero wireframe lines when nothing is selected");
        assert!(s_studio.sky_top.is_some(), "StudioRender must have a sky gradient backdrop");

        // X-Ray mode must emit transparent verts for closed doors/drawers
        let s_xray = build_gl_scene(&prj.design, &db.materials, &db.hardware, vp, eye, RenderMode3D::Solid, 38.0, 0.0, true, true, true, &Selection::None, &[], &[], None, &Selection::None, false);
        assert!(s_xray.transparent_verts.len() > s_solid.transparent_verts.len(), "X-Ray mode must make doors translucent");

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_cad_camera_pan_zoom_and_projection() {
        let mut cam = CadCamera::default();
        cam.yaw = 0.0;
        cam.pitch = 0.25;
        cam.distance = 5.0;
        cam.target = Vec3::new(2.0, 1.0, 1.0);

        // Positive wheel ticks = zoom in (distance decreases), target pulls toward cursor hit
        let hit = Vec3::new(3.0, 1.0, 1.0);
        cam.zoom_toward_point(1.0, Some(hit));
        assert!(cam.distance < 5.0, "Positive wheel scroll must zoom IN");
        assert!(cam.target.x > 2.0, "Zoom-to-cursor must pull target toward cursor hit point");

        // Inverted wheel ticks = zoom out
        let d_before = cam.distance;
        cam.invert_zoom = true;
        cam.zoom_toward_point(1.0, Some(hit));
        assert!(cam.distance > d_before, "Inverted wheel scroll must zoom OUT on positive ticks");

        // Screen-plane pan: dragging right (+X) moves target left (-X), dragging down (+Y) moves target up (+Y)
        let t0 = cam.target;
        cam.pan_px(Vec2::new(100.0, 100.0), 600.0);
        assert!(cam.target.x < t0.x, "Dragging right must pan scene right (target moves -right)");
        assert!(cam.target.y > t0.y, "Dragging down must pan scene down (target moves +up)");

        // Orthographic projection matrix is invertible and raycastable
        cam.projection = ProjectionMode::Orthographic;
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let ray = cam.screen_to_ray(Pos2::new(400.0, 300.0), rect);
        assert!(ray.dir.length() > 0.99, "Orthographic center ray must be normalized");
    }

    #[test]
    fn test_wall_corner_detection_and_corner_snapping() {
        let mut design = RoomDesign {
            width: 4000.0, depth: 3000.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::U, 4000.0, 3000.0, 2700.0);
        let corners = detect_wall_corners(&design);
        let inner_90: Vec<&WallCorner> = corners
            .iter()
            .filter(|c| c.is_inner_corner && (85.0..=95.0).contains(&c.angle_deg))
            .collect();
        assert_eq!(inner_90.len(), 2, "U-room must detect 2 inner 90-degree corners");

        // Top-left corner at (75, 75) -> rotation 0; Top-right corner at (3925, 75) -> rotation 270
        let tl = inner_90.iter().find(|c| c.inner_pt.x < 500.0).expect("Top-left corner");
        assert!((tl.inner_pt.x - 75.0).abs() < 2.0 && (tl.inner_pt.y - 75.0).abs() < 2.0);
        assert!((tl.corner_rotation_y - 0.0).abs() < 1.0);

        let tr = inner_90.iter().find(|c| c.inner_pt.x > 3000.0).expect("Top-right corner");
        assert!((tr.inner_pt.x - 3925.0).abs() < 2.0 && (tr.inner_pt.y - 75.0).abs() < 2.0);
        assert!((tr.corner_rotation_y - 270.0).abs() < 1.0);

        // Snap an L-Corner Base cabinet near top-right corner
        let mut lcab = create_cabinet_from_preset("lc_tr", CabinetCategory::CornerLBase, 3700.0, 150.0, "m", "m", "m", "b");
        let res = resolve_cabinet_placement(&lcab, &design, 150.0);
        assert!(res.snapped_corner_id.is_some(), "L-corner cabinet must snap magnetically to wall corner");
        assert!((res.x - 3925.0).abs() < 2.0 && (res.z - 75.0).abs() < 2.0);
        assert!((res.rotation_y - 270.0).abs() < 1.0);
        lcab.x = res.x; lcab.z = res.z; lcab.rotation_y = res.rotation_y;
        design.cabinets.push(lcab);

        // Place a regular Base cabinet on Left Wall (w3) near top-left corner: must NOT clip past z=75!
        let mut left_cab = create_cabinet_from_preset("c_left", CabinetCategory::Base, 110.0, 200.0, "m", "m", "m", "b");
        left_cab.rotation_y = 90.0;
        let res_l = resolve_cabinet_placement(&left_cab, &design, 200.0);
        left_cab.x = res_l.x; left_cab.z = res_l.z; left_cab.rotation_y = res_l.rotation_y;
        let lbb = cabinet_world_aabb(&left_cab);
        assert!(lbb.min_x >= 74.0, "Left-wall cabinet must stay inside left wall inner face (x>=75), got {}", lbb.min_x);
        assert!(lbb.min_z >= 74.0, "Left-wall cabinet must stop flush at top wall inner face (z>=75), got {}", lbb.min_z);
    }

    #[test]
    fn test_plan2d_box_multi_selection_and_group_move() {
        let mut design = RoomDesign {
            width: 4000.0, depth: 3000.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::I, 4000.0, 3000.0, 2700.0);
        let c1 = create_cabinet_from_preset("c1", CabinetCategory::Base, 200.0, 75.0, "m", "m", "m", "b"); // x: 200..1000
        let c2 = create_cabinet_from_preset("c2", CabinetCategory::Base, 1000.0, 75.0, "m", "m", "m", "b"); // x: 1000..1800
        let c3 = create_cabinet_from_preset("c3", CabinetCategory::Base, 2600.0, 75.0, "m", "m", "m", "b"); // x: 2600..3400
        design.cabinets.extend([c1, c2, c3]);

        // Window select (crossing=false): box x=[150..1200] fully contains c1 only, NOT c2
        let win = select_cabinets_in_box(&design, 150.0, 50.0, 1200.0, 700.0, false);
        assert_eq!(win, vec!["c1".to_string()]);

        // Crossing select (crossing=true): same box intersects BOTH c1 and c2
        let crs = select_cabinets_in_box(&design, 150.0, 50.0, 1200.0, 700.0, true);
        assert_eq!(crs, vec!["c1".to_string(), "c2".to_string()]);

        // Group move c1+c2 by (+300, +200): must move cleanly together without colliding with each other!
        let base = vec![("c1".into(), 200.0, 75.0), ("c2".into(), 1000.0, 75.0)];
        let (moved, warn) = resolve_multi_cabinet_move(&design, &crs, &base, 300.0, 200.0);
        assert!(warn.is_none());
        assert_eq!(moved[0], ("c1".into(), 500.0, 275.0));
        assert_eq!(moved[1], ("c2".into(), 1300.0, 275.0));
    }

    #[test]
    fn test_auto_kitchen_generator_l_and_u_rooms() {
        for shape in [RoomShape::I, RoomShape::L, RoomShape::U] {
            let mut design = RoomDesign {
                width: 4200.0, depth: 3400.0, height: 2700.0, collision_enabled: true,
                auto_trim: AutoTrimConfig::default(), ..RoomDesign::default()
            };
            create_room_template(&mut design, shape, 4200.0, 3400.0, 2700.0);
            let cfg = KitchenGeneratorConfig::default();
            let cabs = generate_kitchen_layout(&design, &cfg);
            assert!(cabs.len() >= 5, "Generator should populate cabinets for {:?}", shape);
            assert!(cabs.iter().any(|c| c.category == CabinetCategory::Sink), "Must include Sink");
            assert!(cabs.iter().any(|c| c.category == CabinetCategory::Hob), "Must include Hob");
            if matches!(shape, RoomShape::L | RoomShape::U) {
                assert!(
                    cabs.iter().any(|c| c.category == CabinetCategory::CornerLBase),
                    "L/U room must automatically place L-Corner Base cabinets"
                );
            }
            // Verify zero overlapping cabinets in 3D!
            for i in 0..cabs.len() {
                for j in (i + 1)..cabs.len() {
                    let b1 = cabinet_world_aabb(&cabs[i]);
                    let b2 = cabinet_world_aabb(&cabs[j]);
                    assert!(
                        !b1.intersects(&b2, 5.0),
                        "Generated cabinets {} and {} overlapped in {:?}",
                        cabs[i].name, cabs[j].name, shape
                    );
                }
            }
        }
    }

    #[test]
    fn test_material_diagnostics_and_one_click_remap() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_rust_matdiag_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let mut prj = db.projects[0].clone();
        // Inject an unmapped stock material ID into first cabinet
        prj.design.cabinets[0].front_material_id = "mat_missing_ceviz_18".into();
        let bundle = build_manufacturing_bundle(&prj, &db.materials, &db.bands, &db.hardware, &db.settings, NestingMode::MaxRects);
        let diags = diagnose_project_materials(&prj.design, &bundle, &db.materials);
        let unmapped = diags
            .iter()
            .find(|d| matches!(&d.status, MaterialStatus::Unmapped { missing_id } if missing_id == "mat_missing_ceviz_18"))
            .expect("Unmapped material MUST be surfaced in diagnostics");
        assert!(!unmapped.suggested_replacements.is_empty(), "Must suggest matching-thickness stock replacements");

        let replacement = unmapped.suggested_replacements[0].clone();
        let changed = remap_material_in_design(&mut prj.design, "mat_missing_ceviz_18", &replacement);
        assert!(changed >= 1);

        let bundle2 = build_manufacturing_bundle(&prj, &db.materials, &db.bands, &db.hardware, &db.settings, NestingMode::MaxRects);
        let diags2 = diagnose_project_materials(&prj.design, &bundle2, &db.materials);
        assert!(
            !diags2.iter().any(|d| matches!(d.status, MaterialStatus::Unmapped { .. })),
            "After 1-click remap, zero unmapped materials should remain"
        );

        // Verify tier-scoped styling only changes matching tier
        let upper_cnt = apply_tier_style(&mut prj.design, StyleTier::Upper, None, Some("mat_mese_mdf"), None, None, None);
        assert!(upper_cnt > 0);
        for c in &prj.design.cabinets {
            if c.category.is_wall_hung() {
                assert_eq!(c.front_material_id, "mat_mese_mdf");
            }
        }

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_v34_3d_countertop_cutout_gola_and_led_scene() {
        let mut design_plain = RoomDesign {
            width: 3000.0,
            depth: 2600.0,
            height: 2700.0,
            collision_enabled: true,
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        create_room_template(&mut design_plain, RoomShape::I, 3000.0, 2600.0, 2700.0);
        let base_plain = create_cabinet_from_preset(
            "c_base",
            CabinetCategory::Base,
            200.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        design_plain.cabinets.push(base_plain);

        let mut design_v34 = design_plain.clone();
        design_v34.cabinets.clear();
        let mut sink = create_cabinet_from_preset(
            "c_sink",
            CabinetCategory::Sink,
            200.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        sink.handle_style = HandleStyle::Gola;
        sink.led_channel_enabled = true;
        design_v34.cabinets.push(sink);

        let scene_plain = build_gl_scene(
            &design_plain,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.0, 3.0),
            RenderMode3D::Solid,
            38.0,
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
        );
        let scene_v34 = build_gl_scene(
            &design_v34,
            &[],
            &[],
            Mat4::IDENTITY,
            Vec3::new(2.0, 2.0, 3.0),
            RenderMode3D::Solid,
            38.0,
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
        );

        assert!(
            scene_v34.opaque_verts.len() > scene_plain.opaque_verts.len(),
            "4-strip countertop cutout + recessed sink basin + Gola + LED must emit extra 3D geometry"
        );
        let has_led_glow = scene_v34.opaque_verts.iter().any(|v| {
            v.color[0] > 0.98 && v.color[1] > 0.94 && v.color[2] > 0.80 && v.color[2] < 0.86
        });
        assert!(has_led_glow, "LED channel must render warm-white [1.0, 0.96, 0.82] glow vertices");
        let has_gola_alu = scene_v34.opaque_verts.iter().any(|v| {
            (v.color[0] - 0.42).abs() < 0.03
                && (v.color[1] - 0.46).abs() < 0.03
                && (v.color[2] - 0.52).abs() < 0.03
        });
        assert!(has_gola_alu, "Gola handle channel must render brushed aluminum vertices");

        // Dynamic Lighting Studio (#48): verify all 4 LightingPresets update GlSceneData uniforms cleanly
        let mut lit_scene = scene_v34;
        for preset in super::ui::gl3d::LightingPreset::ALL {
            let p = preset.params();
            lit_scene.apply_lighting_preset(preset, p.default_exposure, 60.0, true);
            assert_eq!(lit_scene.sun_tint, p.sun_tint);
            assert_eq!(lit_scene.ambient_tint, p.ambient_tint);
            assert!((lit_scene.led_boost - p.led_boost).abs() < 1e-4);
            assert!(!preset.label().is_empty());
        }
        lit_scene.apply_lighting_preset(super::ui::gl3d::LightingPreset::NightLed, 0.9, 45.0, true);
        assert!((lit_scene.led_boost - 1.8).abs() < 1e-4, "NightLed must boost LED glow to 1.8x");
        lit_scene.apply_lighting_preset(super::ui::gl3d::LightingPreset::ShowroomBright, 1.15, 45.0, true);
        assert!((lit_scene.exposure - 1.15).abs() < 1e-4, "ShowroomBright must apply 1.15 exposure");
    }
}
