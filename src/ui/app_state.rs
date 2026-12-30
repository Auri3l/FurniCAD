use crate::core::async_solver::{AsyncSolver, SolverRequest};
use crate::core::cost_engine::build_manufacturing_bundle_with_scope;
use crate::core::i18n::{is_en, set_lang, tr, AppLang};
use crate::core::kitchen_generator::{KitchenGeneratorConfig, WardrobeGeneratorConfig};
use crate::core::material_resolver::{
    diagnose_project_materials, refresh_material_snapshots, MaterialDiagnostic, StyleTier,
};
use crate::core::nesting::nest_parts_with_offcuts;
use crate::core::types::*;
use crate::db::database::AppDatabase;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Dashboard,
    Designer,
    CustomCad,
    Manufacturing,
    Quoting,
    Accounts,
    Cash,
    Inventory,
    Purchasing,
    Employees,
    Settings,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    Cabinet(String),
    Fixture(String),
    Structure(String),
    Wall(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode3D {
    Wireframe,
    ShadedEdges,
    Solid,
    StudioRender,
}

impl RenderMode3D {
    pub const ALL: [RenderMode3D; 4] = [
        Self::Wireframe,
        Self::ShadedEdges,
        Self::Solid,
        Self::StudioRender,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wireframe => tr("Tel Kafes", "Wireframe"),
            Self::ShadedEdges => tr("CAD", "CAD"),
            Self::Solid => tr("Tam 3D", "Full 3D"),
            Self::StudioRender => tr("Stüdyo Render", "Studio Render"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WallDisplayMode {
    #[default]
    Full,
    HalfHeight,
    Hidden,
}

#[allow(dead_code)]
impl WallDisplayMode {
    pub const ALL: [WallDisplayMode; 3] = [Self::Full, Self::HalfHeight, Self::Hidden];

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => tr("Tam Duvar", "Full Walls"),
            Self::HalfHeight => tr("Yarım Duvar (½)", "Half Walls (½)"),
            Self::Hidden => tr("Duvar Yok", "No Walls"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub label: String,
    pub snapshot: RoomDesign,
}

#[derive(Clone, Debug)]
pub struct CustomCabinetDraft {
    pub name: String,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    pub plinth_height: f32,
    pub door_count: i32,
    pub shelf_count: i32,
    pub drawer_count: i32,
    pub section_count: i32,
    pub door_profile: DoorProfile,
    pub door_swing: DoorSwing,
    pub shelf_mode: ShelfMaterialMode,
    pub left_end_panel: EndPanelMode,
    pub right_end_panel: EndPanelMode,
    pub top_panel_mode: TopPanelMode,
    pub back_type: BackType,
    pub body_material_id: String,
    pub front_material_id: String,
}

impl Default for CustomCabinetDraft {
    fn default() -> Self {
        Self {
            name: tr("3 Kapaklı Tek Raflı Dolap", "3-Door 1-Shelf Cabinet").to_string(),
            width: 1200.0,
            height: 820.0,
            depth: 560.0,
            plinth_height: 100.0,
            door_count: 3,
            shelf_count: 1,
            drawer_count: 0,
            section_count: 1,
            door_profile: DoorProfile::Flat,
            door_swing: DoorSwing::Double,
            shelf_mode: ShelfMaterialMode::Body,
            left_end_panel: EndPanelMode::FrontMatch,
            right_end_panel: EndPanelMode::FrontMatch,
            top_panel_mode: TopPanelMode::SolidTop,
            back_type: BackType::Groove,
            body_material_id: "mat_beyaz_sunta".to_string(),
            front_material_id: "mat_antrasit_mdf".to_string(),
        }
    }
}

impl CustomCabinetDraft {
    pub fn apply_from_cabinet(&mut self, cab: &CabinetModule) {
        self.name = cab.name.clone();
        self.width = cab.width;
        self.height = cab.height;
        self.depth = cab.depth;
        self.plinth_height = cab.plinth_height;
        self.door_count = cab.door_count;
        self.shelf_count = cab.shelf_count;
        self.drawer_count = cab.drawer_count;
        self.section_count = cab.section_count.max(1);
        self.door_profile = cab.door_profile;
        self.door_swing = cab.door_swing;
        self.shelf_mode = cab.shelf_mode;
        self.left_end_panel = cab.left_end_panel;
        self.right_end_panel = cab.right_end_panel;
        self.top_panel_mode = cab.top_panel_mode;
        self.back_type = cab.back_type;
        if !cab.body_material_id.is_empty() {
            self.body_material_id = cab.body_material_id.clone();
        }
        if !cab.front_material_id.is_empty() {
            self.front_material_id = cab.front_material_id.clone();
        }
    }
}

pub struct AppState {
    pub db: AppDatabase,
    pub lang: AppLang,
    pub active_tab: AppTab,
    pub active_project_idx: usize,
    pub selection: Selection,
    pub selected_cabinets: Vec<String>,
    pub hovered: Selection,
    pub selected_solid_idx: usize,
    pub nesting_mode: NestingMode,
    pub use_offcuts_in_nesting: bool,
    pub imported_cutlist_parts: Vec<CutPart>,
    pub cnc_settings: CncSettings,
    pub view_mode: usize, // 0=3D, 1=3D+2D, 2=2D Plan, 3=2D Elevation
    pub plan_tool: usize, // 0=Select, 1=Wall, 2=Window, 3=Door, 4=Gas, 5=Water, 6=Outlet, 7=Combi, 8=Column, 9=Ruler
    pub left_tab: usize,      // 0=Modules, 1=CustomBuilder, 2=AutoKitchen, 3=Room/MEP, 4=Scene, 5=History
    pub inspector_tab: usize, // 0=Ölçü, 1=Kapak/Raf, 2=Gövde/Yan, 3=Malzeme/CNC
    pub custom_builder: CustomCabinetDraft,
    pub catalog_domain: CatalogDomain,
    pub module_group: PresetGroup,
    pub module_search: String,
    pub mfg_subtab: usize,
    pub selected_sheet_idx: usize,
    pub selected_drawing_cab_idx: usize,
    pub drawing_show_xray: bool,
    pub drawing_show_balloons: bool,
    pub drawing_zoom: f32,
    pub elev_wall_idx: usize,
    pub door_open_pct: f32,
    pub xray_doors: bool,
    pub show_3d_gizmo: bool,
    pub show_walls: bool,
    #[allow(dead_code)]
    pub wall_display_mode: WallDisplayMode,
    #[allow(dead_code)]
    pub plan_split_ratio: f32,
    #[allow(dead_code)]
    pub isolate_selected_module: bool,
    pub show_fixtures: bool,
    pub show_countertop: bool,
    pub snap_enabled: bool,
    pub grid_snap_mm: f32,
    pub cursor_world_mm: Option<(f32, f32)>,
    pub render_mode: RenderMode3D,
    pub studio_light_deg: f32,
    pub show_dress_modal: bool,
    pub style_tier: StyleTier,
    pub auto_gen_mode: usize, // 0 = Mutfak, 1 = Gardırop
    pub gen_config: KitchenGeneratorConfig,
    pub wardrobe_gen_config: WardrobeGeneratorConfig,
    pub gen_preview: Option<Vec<CabinetModule>>,
    pub show_material_drawer: bool,
    pub material_diagnostics: Vec<MaterialDiagnostic>,
    pub status_warning: String,
    pub dark_theme: bool,

    pub toast: Option<(String, f64)>,
    pub undo_stack: Vec<HistoryEntry>,
    pub redo_stack: Vec<HistoryEntry>,
    pub bundle: ManufacturingBundle,
    pub bundle_dirty: bool,
    pub bom_all_rooms: bool,
    pub solver: AsyncSolver,
    pub solver_rev: u64,
    pub solver_busy: bool,
    pub pending_solve_at: Option<f64>,
    pub explode_pct: f32,
    pub highlight_part_module_id: Option<String>,
    pub highlight_part_name: Option<String>,
    pub bulk_base_support: BaseSupportMode,
    pub bulk_leg_style: LegStyle,
    pub bulk_crown_mode: TrimJoinMode,
    pub bulk_light_rail_mode: TrimJoinMode,
    pub copilot_input: String,
    pub copilot_last_reply: String,
    pub barcode_scan_input: String,
    last_undo_coalesce: Option<(String, f64)>,
}

impl AppState {
    pub fn new(db: AppDatabase) -> Self {
        let lang = db.get_ui_lang();
        set_lang(lang);
        let mut s = Self {
            db,
            lang,
            active_tab: AppTab::Designer,
            active_project_idx: 0,
            selection: Selection::None,
            selected_cabinets: Vec::new(),
            hovered: Selection::None,
            selected_solid_idx: 0,
            nesting_mode: NestingMode::MaxRects,
            use_offcuts_in_nesting: true,
            imported_cutlist_parts: Vec::new(),
            cnc_settings: CncSettings::default(),
            view_mode: 1,
            plan_tool: 0,
            left_tab: 0,
            inspector_tab: 0,
            custom_builder: CustomCabinetDraft::default(),
            catalog_domain: CatalogDomain::Kitchen,
            module_group: PresetGroup::Alt,
            module_search: String::new(),
            mfg_subtab: 0,
            selected_sheet_idx: 0,
            selected_drawing_cab_idx: 0,
            drawing_show_xray: false,
            drawing_show_balloons: true,
            drawing_zoom: 1.0,
            elev_wall_idx: 0,
            door_open_pct: 0.0,
            xray_doors: false,
            show_3d_gizmo: true,
            show_walls: true,
            wall_display_mode: WallDisplayMode::Full,
            plan_split_ratio: 0.42,
            isolate_selected_module: false,
            show_fixtures: true,
            show_countertop: true,
            snap_enabled: true,
            grid_snap_mm: 50.0,
            cursor_world_mm: None,
            render_mode: RenderMode3D::Solid,
            studio_light_deg: 38.0,
            show_dress_modal: false,
            style_tier: StyleTier::Global,
            auto_gen_mode: 0,
            gen_config: KitchenGeneratorConfig::default(),
            wardrobe_gen_config: WardrobeGeneratorConfig::default(),
            gen_preview: None,
            show_material_drawer: false,
            material_diagnostics: Vec::new(),
            status_warning: String::new(),
            dark_theme: false,
            toast: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            bundle: ManufacturingBundle::default(),
            bundle_dirty: true,
            bom_all_rooms: false,
            solver: AsyncSolver::new(),
            solver_rev: 0,
            solver_busy: false,
            pending_solve_at: None,
            explode_pct: 0.0,
            highlight_part_module_id: None,
            highlight_part_name: None,
            bulk_base_support: BaseSupportMode::ContinuousPlinth,
            bulk_leg_style: LegStyle::ChromeRound,
            bulk_crown_mode: TrimJoinMode::JoinedRun,
            bulk_light_rail_mode: TrimJoinMode::JoinedRun,
            copilot_input: String::new(),
            copilot_last_reply: String::new(),
            barcode_scan_input: String::new(),
            last_undo_coalesce: None,
        };
        s.ensure_bundle();
        s
    }

    pub fn active_project(&self) -> Option<&ProjectRecord> {
        self.db.projects.get(self.active_project_idx).or_else(|| self.db.projects.first())
    }

    pub fn active_project_mut(&mut self) -> Option<&mut ProjectRecord> {
        if self.active_project_idx >= self.db.projects.len() {
            self.active_project_idx = 0;
        }
        self.db.projects.get_mut(self.active_project_idx)
    }

    pub fn notify(&mut self, msg: impl Into<String>, now: f64) {
        self.toast = Some((msg.into(), now + 3.8));
    }

    pub fn recompute_all(&mut self) {
        self.bundle_dirty = true;
        self.ensure_bundle();
    }

    pub fn set_language(&mut self, lang: AppLang, now: f64) {
        self.lang = lang;
        set_lang(lang);
        self.db.set_ui_lang(lang);
        self.recompute_all();
        self.notify(
            tr(
                "Dil Türkçe olarak değiştirildi.",
                "Language switched to English.",
            ),
            now,
        );
    }

    pub fn push_undo(&mut self) {
        self.push_undo_named(tr("Sahne Düzenleme", "Scene Edit"));
    }

    pub fn push_undo_named(&mut self, label: impl Into<String>) {
        self.last_undo_coalesce = None;
        if let Some(p) = self.active_project() {
            let entry = HistoryEntry {
                label: label.into(),
                snapshot: p.design.clone(),
            };
            self.undo_stack.push(entry);
            if self.undo_stack.len() > 40 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
    }

    /// Coalesces rapid continuous edits (such as scrubbing sliders or DragValues) sharing `key`
    /// within a 0.85s window into a single clean Undo snapshot.
    pub fn push_undo_coalesced(&mut self, key: &str, label: impl Into<String>, now: f64) {
        if let Some((ref last_key, last_t)) = self.last_undo_coalesce {
            let dt = now - last_t;
            if last_key == key && (0.0..=0.85).contains(&dt) {
                self.last_undo_coalesce = Some((key.to_string(), now));
                return;
            }
        }
        self.push_undo_named(label);
        self.last_undo_coalesce = Some((key.to_string(), now));
    }

    pub fn undo(&mut self, now: f64) {
        self.last_undo_coalesce = None;
        if let Some(prev) = self.undo_stack.pop() {
            let lbl = prev.label.clone();
            let old = self.active_project_mut().map(|p| {
                let d = p.design.clone();
                p.design = prev.snapshot;
                d
            });
            if let Some(d) = old {
                self.redo_stack.push(HistoryEntry { label: lbl.clone(), snapshot: d });
            }
            self.save_active_project();
            let msg = if is_en() {
                format!("Undone: {} (Ctrl+Z)", lbl)
            } else {
                format!("Geri alındı: {} (Ctrl+Z)", lbl)
            };
            self.notify(msg, now);
        }
    }

    pub fn redo(&mut self, now: f64) {
        self.last_undo_coalesce = None;
        if let Some(next) = self.redo_stack.pop() {
            let lbl = next.label.clone();
            let old = self.active_project_mut().map(|p| {
                let d = p.design.clone();
                p.design = next.snapshot;
                d
            });
            if let Some(d) = old {
                self.undo_stack.push(HistoryEntry { label: lbl.clone(), snapshot: d });
            }
            self.save_active_project();
            let msg = if is_en() {
                format!("Redone: {} (Ctrl+Y)", lbl)
            } else {
                format!("İleri alındı: {} (Ctrl+Y)", lbl)
            };
            self.notify(msg, now);
        }
    }

    /// Jumps back to a specific history index in `undo_stack`.
    pub fn restore_history_index(&mut self, idx: usize, now: f64) {
        self.last_undo_coalesce = None;
        if idx >= self.undo_stack.len() {
            return;
        }
        let target = self.undo_stack.remove(idx);
        // Move newer entries onto redo stack
        while self.undo_stack.len() > idx {
            if let Some(newer) = self.undo_stack.pop() {
                self.redo_stack.push(newer);
            }
        }
        let lbl = target.label.clone();
        if let Some(old) = self.active_project_mut().map(|p| {
            let d = p.design.clone();
            p.design = target.snapshot;
            d
        }) {
            self.redo_stack.push(HistoryEntry { label: lbl.clone(), snapshot: old });
        }
        self.clear_selection();
        self.save_active_project();
        let msg = if is_en() {
            format!("Restored history state: {}", lbl)
        } else {
            format!("Geçmiş noktasına dönüldü: {}", lbl)
        };
        self.notify(msg, now);
    }

    pub fn mark_dirty(&mut self) {
        self.bundle_dirty = true;
        self.pending_solve_at = None;
    }

    /// Schedules debounced background manufacturing/diagnostic recalculation and applies
    /// completed latest-revision results. Returns `true` when new results were applied.
    pub fn poll_async_solver(&mut self, now: f64) -> bool {
        if self.bundle_dirty && self.pending_solve_at.is_none() {
            self.pending_solve_at = Some(now + 0.12);
        }

        if let Some(due) = self.pending_solve_at {
            if now >= due {
                self.pending_solve_at = None;
                if let Some(project) = self.active_project().cloned() {
                    self.solver_rev = self.solver_rev.wrapping_add(1);
                    let rev = self.solver_rev;
                    self.solver.submit(SolverRequest {
                        rev,
                        project,
                        materials: self.db.materials.clone(),
                        bands: self.db.bands.clone(),
                        hardware: self.db.hardware.clone(),
                        settings: self.db.settings.clone(),
                        nesting_mode: self.nesting_mode,
                    });
                    self.solver_busy = true;
                }
                self.bundle_dirty = false;
            }
        }

        if let Some(resp) = self.solver.try_recv_latest() {
            if resp.rev == self.solver_rev {
                let mut bundle = resp.bundle;
                self.apply_offcuts_and_imports(&mut bundle);
                let gt = bundle.cost.grand_total;
                self.bundle = bundle;
                self.material_diagnostics = resp.diagnostics;
                if let Some(pm) = self.active_project_mut() {
                    pm.grand_total = gt;
                }
                self.solver_busy = false;
                return true;
            }
        }

        false
    }

    fn apply_offcuts_and_imports(&self, bundle: &mut ManufacturingBundle) {
        if !self.imported_cutlist_parts.is_empty() {
            bundle.parts.extend(self.imported_cutlist_parts.iter().cloned());
            bundle.cost.total_parts_count = bundle.parts.iter().map(|p| p.quantity).sum();
        }
        let kerf = match self.nesting_mode {
            NestingMode::Guillotine => self.db.settings.default_saw_kerf,
            NestingMode::MaxRects => self.db.settings.default_cnc_bit_dia,
        }
        .max(2.0);
        let offcuts_slice: &[OffcutItem] = if self.use_offcuts_in_nesting {
            &self.db.offcuts
        } else {
            &[]
        };
        bundle.nesting = nest_parts_with_offcuts(
            &bundle.parts,
            &self.db.materials,
            kerf,
            self.db.settings.default_trim_margin,
            self.nesting_mode,
            offcuts_slice,
        );
        bundle.cost.total_sheets = bundle.nesting.sheets.len();
    }

    pub fn ensure_bundle(&mut self) {
        if !self.bundle_dirty {
            return;
        }
        self.solver_rev = self.solver_rev.wrapping_add(1);
        self.pending_solve_at = None;
        self.solver_busy = false;
        if let Some(p) = self.active_project() {
            let mut bundle = build_manufacturing_bundle_with_scope(
                p,
                &self.db.materials,
                &self.db.bands,
                &self.db.hardware,
                &self.db.settings,
                self.nesting_mode,
                self.bom_all_rooms,
            );
            self.apply_offcuts_and_imports(&mut bundle);
            let diags = diagnose_project_materials(&p.design, &bundle, &self.db.materials);
            let gt = bundle.cost.grand_total;
            self.bundle = bundle;
            self.material_diagnostics = diags;
            if let Some(pm) = self.active_project_mut() {
                pm.grand_total = gt;
            }
        }
        self.bundle_dirty = false;
    }

    pub fn save_active_project(&mut self) {
        if self.active_project_idx >= self.db.projects.len() {
            self.active_project_idx = 0;
        }
        if let Some(p) = self.db.projects.get_mut(self.active_project_idx) {
            refresh_material_snapshots(&mut p.design, &self.db.materials);
            p.sync_active_room();
        }
        self.bundle_dirty = true;
        self.ensure_bundle();
        if let Some(mut p) = self.active_project().cloned() {
            p.sync_active_room();
            p.updated_at = today_iso();
            self.db.upsert_project(&p);
        }
    }

    pub fn switch_active_room(&mut self, room_idx: usize, now: f64) {
        let mut switched_name: Option<String> = None;
        if let Some(p) = self.active_project_mut() {
            p.switch_active_room(room_idx);
            if let Some(r) = p.rooms.get(p.active_room_idx) {
                switched_name = Some(r.name.clone());
            }
        }
        if let Some(name) = switched_name {
            self.clear_selection();
            self.selected_drawing_cab_idx = 0;
            self.gen_preview = None;
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.save_active_project();
            self.recompute_all();
            let msg = if is_en() {
                format!("Switched to room: {}", name)
            } else {
                format!("Aktif oda değiştirildi: {}", name)
            };
            self.notify(msg, now);
        }
    }

    pub fn add_room_to_active_project(&mut self, now: f64) {
        let mut added_name: Option<String> = None;
        if let Some(p) = self.active_project_mut() {
            p.ensure_rooms_initialized();
            let next_num = p.rooms.len() + 1;
            let name = format!("{} {}", tr("Oda", "Room"), next_num);
            p.add_room(
                name.clone(),
                crate::core::room_engine::RoomShape::L,
                3800.0,
                3200.0,
                2700.0,
            );
            added_name = Some(name);
        }
        if let Some(name) = added_name {
            self.clear_selection();
            self.selected_drawing_cab_idx = 0;
            self.gen_preview = None;
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.save_active_project();
            self.recompute_all();
            let msg = if is_en() {
                format!("Added room: {}", name)
            } else {
                format!("Yeni oda eklendi: {}", name)
            };
            self.notify(msg, now);
        }
    }

    pub fn selected_cabinet_id(&self) -> Option<&str> {
        if let Some(last) = self.selected_cabinets.last() {
            return Some(last.as_str());
        }
        match &self.selection {
            Selection::Cabinet(id) => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn selected_fixture_id(&self) -> Option<&str> {
        match &self.selection {
            Selection::Fixture(id) => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn selected_structure_id(&self) -> Option<&str> {
        match &self.selection {
            Selection::Structure(id) => Some(id.as_str()),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn selected_wall_id(&self) -> Option<&str> {
        match &self.selection {
            Selection::Wall(id) => Some(id.as_str()),
            _ => None,
        }
    }

    pub fn is_cabinet_selected(&self, id: &str) -> bool {
        self.selected_cabinets.iter().any(|x| x == id)
            || matches!(&self.selection, Selection::Cabinet(s) if s == id)
    }

    pub fn selected_cabinet_count(&self) -> usize {
        self.selected_cabinets.len()
    }

    #[allow(dead_code)]
    pub fn set_wall_display_mode(&mut self, mode: WallDisplayMode) {
        self.wall_display_mode = mode;
        self.show_walls = mode != WallDisplayMode::Hidden;
    }

    pub fn clear_selection(&mut self) {
        self.selected_cabinets.clear();
        self.selection = Selection::None;
        self.isolate_selected_module = false;
    }

    pub fn select_single_cabinet(&mut self, id: String) {
        self.selected_cabinets.clear();
        self.selected_cabinets.push(id.clone());
        self.selection = Selection::Cabinet(id);
    }

    pub fn toggle_cabinet_selection(&mut self, id: String) {
        if let Some(pos) = self.selected_cabinets.iter().position(|x| x == &id) {
            self.selected_cabinets.remove(pos);
        } else {
            self.selected_cabinets.push(id);
        }
        self.selection = self
            .selected_cabinets
            .last()
            .cloned()
            .map(Selection::Cabinet)
            .unwrap_or(Selection::None);
    }

    pub fn set_cabinet_selection(&mut self, ids: Vec<String>) {
        self.selected_cabinets.clear();
        for id in ids {
            if !self.selected_cabinets.contains(&id) {
                self.selected_cabinets.push(id);
            }
        }
        self.selection = self
            .selected_cabinets
            .last()
            .cloned()
            .map(Selection::Cabinet)
            .unwrap_or(Selection::None);
    }

    pub fn add_cabinets_to_selection(&mut self, ids: Vec<String>) {
        for id in ids {
            if !self.selected_cabinets.contains(&id) {
                self.selected_cabinets.push(id);
            }
        }
        self.selection = self
            .selected_cabinets
            .last()
            .cloned()
            .map(Selection::Cabinet)
            .unwrap_or(Selection::None);
    }

    pub fn select_all_cabinets(&mut self) {
        let all_ids: Vec<String> = self
            .active_project()
            .map(|p| p.design.cabinets.iter().map(|c| c.id.clone()).collect())
            .unwrap_or_default();
        self.set_cabinet_selection(all_ids);
    }

    pub fn select_fixture(&mut self, id: String) {
        self.selected_cabinets.clear();
        self.isolate_selected_module = false;
        self.selection = Selection::Fixture(id);
    }

    pub fn select_structure(&mut self, id: String) {
        self.selected_cabinets.clear();
        self.isolate_selected_module = false;
        self.selection = Selection::Structure(id);
    }

    #[allow(dead_code)]
    pub fn select_wall(&mut self, id: String) {
        self.selected_cabinets.clear();
        self.isolate_selected_module = false;
        self.selection = Selection::Wall(id);
    }

    pub fn delete_selected_items(&mut self, now: f64) {
        if !self.selected_cabinets.is_empty() {
            let ids = self.selected_cabinets.clone();
            let count = ids.len();
            let undo_lbl = if is_en() {
                format!("Deleted {} Cabinet(s)", count)
            } else {
                format!("{} Mobilya Silindi", count)
            };
            self.push_undo_named(undo_lbl);
            if let Some(p) = self.active_project_mut() {
                p.design.cabinets.retain(|c| !ids.contains(&c.id));
            }
            self.clear_selection();
            self.save_active_project();
            let msg = if is_en() {
                format!("Deleted {} cabinet(s).", count)
            } else {
                format!("{} mobilya silindi.", count)
            };
            self.notify(msg, now);
        } else if let Selection::Fixture(fid) = self.selection.clone() {
            self.push_undo_named(tr("Duvar Elemanı Silindi", "Deleted Wall Fixture"));
            if let Some(p) = self.active_project_mut() {
                p.design.fixtures.retain(|f| f.id != fid);
            }
            self.clear_selection();
            self.save_active_project();
            self.notify(tr("Duvar elemanı silindi.", "Wall fixture deleted."), now);
        } else if let Selection::Structure(sid) = self.selection.clone() {
            self.push_undo_named(tr("Kolon/Kiriş Silindi", "Deleted Column/Beam"));
            if let Some(p) = self.active_project_mut() {
                p.design.structures.retain(|s| s.id != sid);
            }
            self.clear_selection();
            self.save_active_project();
            self.notify(tr("Kolon/Kiriş silindi.", "Column/beam deleted."), now);
        } else if let Selection::Wall(wid) = self.selection.clone() {
            let can_delete = self
                .active_project()
                .map(|p| p.design.walls.len() > 1)
                .unwrap_or(false);
            if can_delete {
                self.push_undo_named(tr("Duvar Silindi", "Deleted Wall"));
                if let Some(p) = self.active_project_mut() {
                    p.design.walls.retain(|w| w.id != wid);
                    p.design.fixtures.retain(|f| f.wall_id != wid);
                }
                self.clear_selection();
                self.save_active_project();
                self.notify(tr("Duvar silindi.", "Wall deleted."), now);
            } else {
                self.notify(
                    tr(
                        "Odadaki son duvar silinemez.",
                        "Cannot delete the last wall in the room.",
                    ),
                    now,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::{AppLang, LangGuard};

    #[test]
    fn test_wall_display_mode_and_isolate_selection_sync() {
        let db_path = std::env::temp_dir().join(format!(
            "furnicad_app_state_v52_{}.sqlite",
            gen_id("st")
        ));
        let db = AppDatabase::open(&db_path.to_string_lossy()).expect("open temp db");
        let mut state = AppState::new(db);

        assert_eq!(state.wall_display_mode, WallDisplayMode::Full);
        assert!(state.show_walls);
        assert!((state.plan_split_ratio - 0.42).abs() < 1e-4);
        assert!(!state.isolate_selected_module);
        assert_eq!(WallDisplayMode::ALL.len(), 3);

        {
            let _lg = LangGuard::new(AppLang::Tr);
            assert_eq!(WallDisplayMode::Full.label(), "Tam Duvar");
            assert_eq!(WallDisplayMode::HalfHeight.label(), "Yarım Duvar (½)");
            assert_eq!(WallDisplayMode::Hidden.label(), "Duvar Yok");
        }
        {
            let _lg = LangGuard::new(AppLang::En);
            assert_eq!(WallDisplayMode::Full.label(), "Full Walls");
            assert_eq!(WallDisplayMode::HalfHeight.label(), "Half Walls (½)");
            assert_eq!(WallDisplayMode::Hidden.label(), "No Walls");
        }

        state.set_wall_display_mode(WallDisplayMode::HalfHeight);
        assert_eq!(state.wall_display_mode, WallDisplayMode::HalfHeight);
        assert!(state.show_walls);

        state.set_wall_display_mode(WallDisplayMode::Hidden);
        assert_eq!(state.wall_display_mode, WallDisplayMode::Hidden);
        assert!(!state.show_walls);

        state.set_wall_display_mode(WallDisplayMode::Full);
        assert_eq!(state.wall_display_mode, WallDisplayMode::Full);
        assert!(state.show_walls);

        state.select_single_cabinet("cab_1".to_string());
        state.isolate_selected_module = true;
        state.clear_selection();
        assert!(!state.isolate_selected_module);
        assert_eq!(state.selection, Selection::None);

        state.select_wall("w1".to_string());
        assert_eq!(state.selected_wall_id(), Some("w1"));
        assert_eq!(state.selection, Selection::Wall("w1".to_string()));
        state.clear_selection();
        assert_eq!(state.selected_wall_id(), None);

        let _ = std::fs::remove_file(db_path);
    }
}
