use serde::{Deserialize, Serialize};
#[cfg(test)]
use std::cell::Cell;
use std::collections::HashMap;
#[cfg(not(test))]
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{OnceLock, RwLock};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum AppLang {
    #[default]
    Tr,
    En,
}

impl AppLang {
    #[allow(dead_code)]
    pub const ALL: [AppLang; 2] = [Self::Tr, Self::En];

    pub fn code(self) -> &'static str {
        match self {
            Self::Tr => "tr",
            Self::En => "en",
        }
    }

    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "eng" | "english" => Self::En,
            _ => Self::Tr,
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Tr => "TR",
            Self::En => "EN",
        }
    }
}

#[cfg(not(test))]
static CURRENT_LANG: AtomicU8 = AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    static TEST_LANG: Cell<AppLang> = const { Cell::new(AppLang::Tr) };
}

/// Returns the active UI / manufacturing / export language.
/// Uses an `AtomicU8` in production builds and a `thread_local!` cell in `#[cfg(test)]`
/// so parallel Cargo test threads never race with each other.
#[inline]
pub fn current_lang() -> AppLang {
    #[cfg(not(test))]
    {
        if CURRENT_LANG.load(Ordering::Relaxed) == 1 {
            AppLang::En
        } else {
            AppLang::Tr
        }
    }
    #[cfg(test)]
    {
        TEST_LANG.with(|c| c.get())
    }
}

/// Sets the active language (globally in production, thread-locally in `#[cfg(test)]`).
#[inline]
pub fn set_lang(lang: AppLang) {
    #[cfg(not(test))]
    {
        CURRENT_LANG.store(if lang == AppLang::En { 1 } else { 0 }, Ordering::Relaxed);
    }
    #[cfg(test)]
    {
        TEST_LANG.with(|c| c.set(lang));
    }
}

#[inline]
pub fn is_en() -> bool {
    current_lang() == AppLang::En
}

#[inline]
pub fn tr(turkish: &'static str, english: &'static str) -> &'static str {
    if is_en() {
        english
    } else {
        turkish
    }
}

#[allow(dead_code)]
#[inline]
pub fn tr_owned(turkish: String, english: String) -> String {
    if is_en() {
        english
    } else {
        turkish
    }
}

type ExternalLangPack = (String, HashMap<String, String>);

static EXTERNAL_LANG_PACK: OnceLock<RwLock<Option<ExternalLangPack>>> = OnceLock::new();

fn external_pack_lock() -> &'static RwLock<Option<ExternalLangPack>> {
    EXTERNAL_LANG_PACK.get_or_init(|| RwLock::new(None))
}

/// Loads an external JSON localization pack mapping English keys to target-language strings
/// (e.g. `{"Sink Base Cabinet": "Spülenunterschrank"}`). Returns the number of loaded entries.
#[cfg_attr(not(test), allow(dead_code))]
pub fn load_external_lang_pack(code: &str, json_str: &str) -> Result<usize, String> {
    let trimmed_code = code.trim().to_ascii_lowercase();
    if trimmed_code.is_empty() {
        return Err("Language pack code cannot be empty".to_string());
    }
    let map: HashMap<String, String> = serde_json::from_str(json_str)
        .map_err(|e| format!("Invalid external language pack JSON: {}", e))?;
    let count = map.len();
    let mut guard = external_pack_lock()
        .write()
        .map_err(|_| "External language pack lock poisoned".to_string())?;
    *guard = Some((trimmed_code, map));
    Ok(count)
}

/// Clears any currently loaded external JSON localization pack.
#[cfg_attr(not(test), allow(dead_code))]
pub fn clear_external_lang_pack() {
    if let Ok(mut guard) = external_pack_lock().write() {
        *guard = None;
    }
}

/// Returns the language code of the active external localization pack, if any.
#[cfg_attr(not(test), allow(dead_code))]
pub fn loaded_external_lang_code() -> Option<String> {
    external_pack_lock()
        .read()
        .ok()
        .and_then(|g| g.as_ref().map(|(c, _)| c.clone()))
}

/// Dynamic localization lookup checking any active external JSON language pack first
/// (matching by English key, then Turkish key) before falling back to built-in TR/EN.
#[cfg_attr(not(test), allow(dead_code))]
pub fn tr_dynamic(tr_str: &str, en_str: &str) -> String {
    if let Ok(guard) = external_pack_lock().read() {
        if let Some((_, map)) = guard.as_ref() {
            if let Some(val) = map.get(en_str) {
                return val.clone();
            }
            if let Some(val) = map.get(tr_str) {
                return val.clone();
            }
        }
    }
    if is_en() {
        en_str.to_string()
    } else {
        tr_str.to_string()
    }
}

/// Scoped RAII guard that temporarily sets `AppLang` and restores the previous language on `Drop`.
pub struct LangGuard {
    prev: AppLang,
}

impl LangGuard {
    pub fn new(lang: AppLang) -> Self {
        let prev = current_lang();
        set_lang(lang);
        Self { prev }
    }
}

impl Drop for LangGuard {
    fn drop(&mut self) {
        set_lang(self.prev);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::{create_cabinet_from_preset, generate_cabinet_parts};
    use crate::core::cam_export::export_cutlist_csv;
    use crate::core::cost_engine::build_manufacturing_bundle;
    use crate::core::kitchen_generator::WardrobeDoorMode;
    use crate::core::material_resolver::{diagnose_project_materials, effective_tier_style, StyleTier};
    use crate::core::module_drawing::{
        build_module_drawing_spec, export_all_module_drawings_html, export_module_drawing_dxf,
        export_module_drawing_svg,
    };
    use crate::core::report_export::{build_labels_html, build_quote_html};
    use crate::core::room_engine::{create_room_template, RoomShape};
    use crate::core::types::*;
    use crate::db::database::AppDatabase;
    use crate::mcp::{tool_catalog_summary, McpServer};
    use serde_json::{json, Value};

    #[test]
    fn test_i18n_english_types_parts_drawings_exports_and_mcp() {
        // Default language must be Turkish
        assert_eq!(current_lang(), AppLang::Tr);
        assert_eq!(CabinetCategory::Sink.label(), "Evye Alt Dolabı");

        // Switch to English via RAII LangGuard (thread-local in #[cfg(test)])
        let _guard = LangGuard::new(AppLang::En);
        assert_eq!(current_lang(), AppLang::En);
        assert!(is_en());
        assert_eq!(AppLang::En.code(), "en");
        assert_eq!(AppLang::En.label(), "EN");
        assert_eq!(AppLang::from_code("english"), AppLang::En);
        assert_eq!(AppLang::from_code("tr"), AppLang::Tr);

        // 1. Core types & generator enums
        assert_eq!(CabinetCategory::Sink.label(), "Sink Base Cabinet");
        assert_eq!(CatalogDomain::Wardrobe.label(), "Wardrobe");
        assert_eq!(WardrobeDoorMode::Sliding.label(), "Sliding Doors");
        assert_eq!(StyleTier::Upper.label(), "Wall Cabinets");
        assert_eq!(DoorProfile::Shaker.label(), "Shaker Frame");
        assert_eq!(HoodStyle::FrontWoodFascia.label(), "Front Wood Fascia (2 Rails)");
        assert_eq!(WallFixtureKind::GasPipeValve.label(), "Gas Pipe + Valve");

        // 2. Room template fixtures & material resolver diagnostics
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::L, 4000.0, 3200.0, 2700.0);
        assert!(design.fixtures.iter().any(|f| f.name == "Kitchen Window"));
        assert!(design.fixtures.iter().any(|f| f.name.contains("Sink Water")));

        // 3. DB persistence round-trip (`get_ui_lang` / `set_ui_lang`)
        let tmp_db = std::env::temp_dir().join(format!("atolye_i18n_{}.sqlite", gen_id("db")));
        {
            let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open temp db");
            assert_eq!(db.get_ui_lang(), AppLang::Tr);
            db.set_ui_lang(AppLang::En);
            assert_eq!(db.get_ui_lang(), AppLang::En);

            // Re-open to verify SQLite persistence
            let db2 = AppDatabase::open(&tmp_db.to_string_lossy()).expect("reopen temp db");
            assert_eq!(db2.get_ui_lang(), AppLang::En);
            db2.set_ui_lang(AppLang::Tr);
            assert_eq!(db2.get_ui_lang(), AppLang::Tr);

            // 4. Parametric cabinet parts & hardware BOM in English
            let sink = create_cabinet_from_preset(
                "en_sink",
                CabinetCategory::Sink,
                75.0,
                75.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            assert_eq!(sink.name, "Sink Base Cabinet");
            let (parts, hw, _, _) =
                generate_cabinet_parts(&sink, &db.materials, &db.hardware, 0, Some(&design));
            assert!(parts.iter().any(|p| p.name == "Left Side Panel"));
            assert!(parts.iter().any(|p| p.name == "Right Side Panel"));
            assert!(parts.iter().any(|p| p.name == "Bottom Panel"));
            assert!(parts
                .iter()
                .any(|p| p.name == "Sink Front/Rear Vertical Rail (100mm)"));
            assert!(hw
                .iter()
                .any(|h| h.name.contains("Cup Hinge") && h.unit == "pcs"));

            // 5. Material resolver English diagnostics & tier style
            let mut missing_design = design.clone();
            let mut bad_cab = sink.clone();
            bad_cab.front_material_id = "mat_nonexistent_en".into();
            missing_design.cabinets.push(bad_cab.clone());
            let diags = diagnose_project_materials(
                &missing_design,
                &ManufacturingBundle::default(),
                &db.materials,
            );
            assert!(diags.iter().any(|d| d.display_name.starts_with("Missing")));
            let (tier_lbl, _) = effective_tier_style(&missing_design.style_palette, &bad_cab);
            assert_eq!(tier_lbl, "Global Style");

            // 6. Module Technical Blueprints (Spec + SVG + HTML + DXF) in English
            design.cabinets.push(sink.clone());
            let spec = build_module_drawing_spec(
                &sink,
                0,
                &design,
                &db.materials,
                "English Test Project",
                "Jane Doe",
            );
            assert_eq!(spec.front_view.title, "FRONT ELEVATION");
            assert_eq!(spec.front_xray_view.title, "FRONT INTERIOR (X-RAY)");
            assert_eq!(spec.side_section.title, "SIDE SECTION A-A");
            assert_eq!(spec.top_section.title, "TOP SECTION B-B");
            assert_eq!(spec.iso_callout.title, "ISOMETRIC ASSEMBLY & PART NO");

            let svg = export_module_drawing_svg(&spec, false, true);
            assert!(svg.contains("FRONT ELEVATION"));
            assert!(svg.contains("SIDE SECTION A-A"));
            assert!(svg.contains("TOP SECTION B-B"));
            assert!(svg.contains("TITLE BLOCK"));
            assert!(svg.contains("PART SCHEDULE"));

            let html = export_all_module_drawings_html(
                &design,
                &db.materials,
                "English Test Project",
                "Jane Doe",
            );
            assert!(html.contains("lang=\"en\""));
            assert!(html.contains("FRONT ELEVATION"));
            assert!(html.contains("TITLE BLOCK"));
            assert!(html.contains("FURNICAD — MODULE MANUFACTURING BLUEPRINTS"));

            let dxf = export_module_drawing_dxf(&spec);
            assert!(dxf.contains("FRONT ELEVATION"));
            assert!(dxf.contains("SIDE SECTION A-A"));
            assert!(dxf.contains("TITLE BLOCK"));

            // 7. Quote HTML, Labels HTML & Cutlist CSV in English
            let prj = &db.projects[0];
            let acc = db.accounts.iter().find(|a| a.id == prj.account_id);
            let bundle = build_manufacturing_bundle(
                prj,
                &db.materials,
                &db.bands,
                &db.hardware,
                &db.settings,
                NestingMode::MaxRects,
            );
            let quote_html = build_quote_html(prj, acc, &bundle, &db.settings);
            assert!(quote_html.contains("lang='en'"));
            assert!(quote_html.contains("QUOTATION"));
            assert!(quote_html.contains("GRAND TOTAL"));
            assert!(quote_html.contains("Subtotal (Excl. VAT)"));

            let labels_html = build_labels_html(prj, &bundle.parts);
            assert!(labels_html.contains("lang='en'"));
            assert!(labels_html.contains("Cut:"));
            assert!(labels_html.contains("Drills:"));

            let csv = export_cutlist_csv(&bundle.parts);
            assert!(csv.contains("Code;Module;Part;Material;Thickness"));
        }

        // 8. MCP Server: >= 20 tools, `set_language` persistence, and per-call `lang` override
        assert!(tool_catalog_summary().len() >= 20);
        let mut srv = McpServer::open(&tmp_db.to_string_lossy()).expect("open mcp server");
        let list_resp = srv
            .handle_value(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }))
            .expect("tools/list");
        let tools = list_resp["result"]["tools"].as_array().expect("tools");
        assert!(tools.len() >= 20);
        assert!(tools.iter().any(|t| t["name"] == "set_language"));
        assert!(tools.iter().any(|t| t["name"] == "export_roughin_blueprint"));
        assert!(tools.iter().any(|t| t["name"] == "export_web3d_and_gltf"));
        assert!(tools.iter().any(|t| t["name"] == "run_design_copilot"));

        // Switch via MCP `set_language` -> English
        let set_en_resp = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": { "name": "set_language", "arguments": { "lang": "en" } }
            }))
            .expect("set_language en");
        assert_eq!(set_en_resp["result"]["isError"], false);
        assert_eq!(srv.db.get_ui_lang(), AppLang::En);
        assert_eq!(current_lang(), AppLang::En);

        let cat_en_resp = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "list_catalog_categories", "arguments": {} }
            }))
            .expect("catalog en");
        let cat_en: Value =
            serde_json::from_str(cat_en_resp["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(cat_en["lang"], "en");
        assert!(cat_en["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["key"] == "Sink" && c["label"] == "Sink Base Cabinet"));

        // Temporary per-call override `lang: "tr"` without mutating active server lang
        let cat_tr_resp = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": { "name": "list_catalog_categories", "arguments": { "lang": "tr" } }
            }))
            .expect("catalog tr override");
        let cat_tr: Value =
            serde_json::from_str(cat_tr_resp["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert_eq!(cat_tr["lang"], "tr");
        assert!(cat_tr["categories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["key"] == "Sink" && c["label"] == "Evye Alt Dolabı"));
        assert_eq!(current_lang(), AppLang::En);

        // Switch back to Turkish via `set_language`
        let set_tr_resp = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": { "name": "set_language", "arguments": { "lang": "tr" } }
            }))
            .expect("set_language tr");
        assert_eq!(set_tr_resp["result"]["isError"], false);
        assert_eq!(srv.db.get_ui_lang(), AppLang::Tr);
        assert_eq!(current_lang(), AppLang::Tr);

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_external_json_lang_pack_loading_lookup_and_clearing() {
        clear_external_lang_pack();
        assert_eq!(loaded_external_lang_code(), None);
        assert_eq!(tr_dynamic("Evye Alt Dolabı", "Sink Base Cabinet"), "Evye Alt Dolabı");

        let de_json = r#"{
            "Sink Base Cabinet": "Spülenunterschrank",
            "Quotation": "Angebot"
        }"#;
        let count = load_external_lang_pack("de", de_json).expect("load de pack");
        assert_eq!(count, 2);
        assert_eq!(loaded_external_lang_code().as_deref(), Some("de"));
        assert_eq!(
            tr_dynamic("Evye Alt Dolabı", "Sink Base Cabinet"),
            "Spülenunterschrank"
        );
        // Unmapped key falls back to built-in language cleanly
        assert_eq!(tr_dynamic("Baza", "Plinth"), "Baza");

        // Malformed JSON rejected without crashing
        assert!(load_external_lang_pack("fr", "{bad json").is_err());

        clear_external_lang_pack();
        assert_eq!(loaded_external_lang_code(), None);
        assert_eq!(tr_dynamic("Evye Alt Dolabı", "Sink Base Cabinet"), "Evye Alt Dolabı");
    }
}
