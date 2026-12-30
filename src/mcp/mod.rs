use crate::core::ar_vr_export::{
    export_room_usda, export_room_usdz_bytes, export_vr_walkthrough_html,
};
use crate::core::bim_export::export_room_ifc;
use crate::core::cabinet_engine::{
    create_cabinet_from_preset, generate_cabinet_parts, preset_defaults,
};
use crate::core::cnc_sim::simulate_sheet_cnc_dry_run;
use crate::core::community_library::{install_pack_into_db, load_builtin_community_packs};
use crate::core::copilot::execute_copilot_command;
use crate::core::cost_engine::{build_manufacturing_bundle, build_manufacturing_bundle_with_scope};
use crate::core::dxf_import::parse_dxf_room_plan;
use crate::core::ergonomics::audit_room_ergonomics;
use crate::core::fcad_archive::{export_fcad_bytes, FcadArchive};
use crate::core::gltf_export::export_room_gltf;
use crate::core::i18n::{current_lang, is_en, set_lang, tr, AppLang, LangGuard};
use crate::core::kitchen_generator::{
    generate_kitchen_layout, generate_wardrobe_layout, KitchenGeneratorConfig, WardrobeDoorMode,
    WardrobeGeneratorConfig,
};
use crate::core::material_resolver::{diagnose_project_materials, MaterialStatus};
use crate::core::module_analysis::analyze_single_module;
use crate::core::module_drawing::{
    build_module_drawing_spec, collect_roughin_points, export_all_module_drawings_html,
    export_module_drawing_dxf, export_module_drawing_svg, export_roughin_html,
};
use crate::core::nesting::run_batch_nesting;
use crate::core::raytracer::render_studio_raytrace_png;
use crate::core::report_export::{
    build_installer_field_pack_html, export_accounting_ubl_json, export_workshop_pack,
    sanitize_filename_part,
};
use crate::core::room_engine::{
    cabinet_world_aabb, compute_room_floor_polygon, corner_local_geometry, detect_wall_corners,
    find_available_corner, generate_auto_trim, placement_reconcile_notice,
    reconcile_cabinet_after_edit, resolve_cabinet_placement, wall_fixture_world_box,
    wall_geom_info, wall_inner_span, wall_length, PlacementResolution, RoomShape,
};
use crate::core::types::*;
use crate::core::vector_pdf::export_roughin_pdf;
use crate::core::web3d_export::export_interactive_web3d_html;
use crate::db::database::AppDatabase;
use glam::{Mat4, Vec3};
use serde_json::{json, Value};
use std::io::{self, BufRead, BufWriter, Write};
use std::path::Path;

pub const MCP_SERVER_NAME: &str = "furnicad-mcp";
pub const MCP_SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 2] = ["2024-11-05", "2025-03-26"];

const ERR_PARSE_ERROR: i64 = -32700;
const ERR_INVALID_REQUEST: i64 = -32600;
const ERR_METHOD_NOT_FOUND: i64 = -32601;
const ERR_INVALID_PARAMS: i64 = -32602;
const ERR_INTERNAL_ERROR: i64 = -32603;

/// Returns a localized summary of all 27 FurniCAD MCP tools for the GUI dialog and `--mcp-info`.
pub fn tool_catalog_summary() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "list_projects",
            tr(
                "SQLite veritabanındaki tüm projeleri, oda ölçülerini ve dolap sayılarını listeler.",
                "Lists all SQLite projects with room dimensions and cabinet counts.",
            ),
        ),
        (
            "get_project_summary",
            tr(
                "Projenin duvar, tesisat, kolon/kiriş, dolap (baza/ayak/taç/davlumbaz dahil) ve stil özetini döner.",
                "Returns project walls, MEP fixtures, columns/beams, cabinets (plinth/legs/crown/hood), and style summary.",
            ),
        ),
        (
            "list_catalog_categories",
            tr(
                "28 modüllü mutfak, gardırop ve yaşam alanı kataloğunu varsayılan ölçülerle listeler.",
                "Lists all 28 kitchen, wardrobe, and living space catalog categories with default dimensions.",
            ),
        ),
        (
            "list_materials",
            tr(
                "Stoktaki plaka malzemeleri (MDFLAM, Suntalam, Cam, Masif) ve PVC kenar bantlarını listeler.",
                "Lists stock sheet materials (MDF, chipboard, glass, solid wood) and PVC edge bands.",
            ),
        ),
        (
            "add_cabinet",
            tr(
                "Katalogdan yeni dolap oluşturur, otomatik duvar/köşe hizalaması yapar ve SQLite'a kaydeder.",
                "Creates a new cabinet from the catalog, auto-snaps to walls/corners, and saves to SQLite.",
            ),
        ),
        (
            "update_cabinet",
            tr(
                "Mevcut dolabın ölçü, konum, raf, yan kapama, baza/ayak, taç ve davlumbaz ayarlarını günceller; çarpışmaları otomatik çözer.",
                "Updates cabinet dimensions, position, shelves, end panels, plinth/legs, crown, and hood settings with clash resolution.",
            ),
        ),
        (
            "remove_cabinet",
            tr(
                "Belirtilen dolabı projeden siler ve veritabanına kaydeder.",
                "Removes the specified cabinet from the project and saves to SQLite.",
            ),
        ),
        (
            "generate_auto_layout",
            tr(
                "Oda duvar ve tesisatlarına göre otomatik Mutfak veya Gardırop yerleşimi üretir (önizleme veya doğrudan uygulama).",
                "Generates MEP-aware automatic Kitchen or Wardrobe layouts (dry-run preview or apply).",
            ),
        ),
        (
            "calculate_cutlist_bom",
            tr(
                "Kesim listesi, hırdavat BOM, plaka nesting verimliliği, tezgah/baza/taç metrajı ve tam maliyet dökümü hesaplar.",
                "Computes cutlist, hardware BOM, 2D sheet nesting yield, trim meters, and full workshop cost breakdown.",
            ),
        ),
        (
            "check_project_health",
            tr(
                "3D dolap çarpışmaları, oda sınır taşmaları, eksik/stoksuz malzemeler ve tesisat çakışmalarını denetler.",
                "Checks 3D cabinet collisions, room bounds, missing/low-stock materials, and MEP fixture overlaps.",
            ),
        ),
        (
            "export_workshop_files",
            tr(
                "Kesim listesi CSV, teklif HTML, etiket HTML, tüm plakaların DXF + CNC G-Kodu (.nc) ve modül imalat resimlerini dışa aktarır.",
                "Exports cutlist CSV, quote HTML, part labels HTML, sheet DXF + CNC G-Code (.nc), and module blueprints.",
            ),
        ),
        (
            "export_module_drawings",
            tr(
                "Tek bir modül veya tüm proje için 4 görünüşlü teknik imalat resimlerini (SVG, AutoCAD DXF ve yazdırılabilir HTML kitapçık) dışa aktarır.",
                "Exports 4-view technical manufacturing drawings (SVG, AutoCAD DXF, printable HTML book) for one or all modules.",
            ),
        ),
        (
            "set_language",
            tr(
                "Uygulama ve MCP sunucusu dilini Türkçe ('tr') veya İngilizce ('en') olarak değiştirir ve SQLite'a kaydeder.",
                "Switches the active application and MCP server language between Turkish ('tr') and English ('en') and persists it to SQLite.",
            ),
        ),
        (
            "export_roughin_blueprint",
            tr(
                "Su, gider, elektrik, doğalgaz ve davlumbaz baca tesisat ön hazırlık paftasını (PDF ve HTML) dışa aktarır.",
                "Exports contractor-ready Site Plumbing, Electrical, Gas & Hood Rough-In Blueprint (pure-Rust PDF & HTML).",
            ),
        ),
        (
            "capture_viewport_preview",
            tr(
                "Oda 2D mimari planı ve 3D izometrik görünümünü yan yana saf-Rust PNG önizleme olarak dışa aktarır (AI görsel denetimi).",
                "Renders a dual-panel pure-Rust PNG preview (2D architectural plan + 3D isometric view) for headless AI visual inspection.",
            ),
        ),
        (
            "audit_ergonomics",
            tr(
                "NKBA iş üçgeni (Evye-Ocak-Buzdolabı), tezgah mesafeleri, davlumbaz yüksekliği ve koridor genişliği ergonomi denetimi yapar.",
                "Runs an NKBA kitchen ergonomics & work-triangle audit (score/100, triangle legs, warnings, and passed checks).",
            ),
        ),
        (
            "import_dxf_room",
            tr(
                "ASCII AutoCAD DXF dosyasından veya metninden oda duvarlarını (LINE/LWPOLYLINE) içe aktarır ve isteğe bağlı projeye uygular.",
                "Parses ASCII AutoCAD DXF room walls (LINE/LWPOLYLINE) from file or text and optionally applies them to the project.",
            ),
        ),
        (
            "manage_rooms",
            tr(
                "Çok odalı projelerde odaları listeler, yeni oda ekler veya aktif odayı değiştirir.",
                "Lists rooms, adds a new room from template, or switches the active room in multi-room projects.",
            ),
        ),
        (
            "export_web3d_and_gltf",
            tr(
                "Tek dosya çevrimdışı İnteraktif 3D Web Teklif HTML (musteri_3d_sunum.html) ve standart glTF 2.0 3D sahne (sahne_3d.gltf) dışa aktarır.",
                "Exports a self-contained offline Interactive 3D Web Quote HTML (musteri_3d_sunum.html) and standards-compliant glTF 2.0 scene (sahne_3d.gltf).",
            ),
        ),
        (
            "run_design_copilot",
            tr(
                "Doğal dil (TR/EN) Tasarım Asistanı komutlarını çalıştırır (ör. '135 derece oda yap, blum uygula, ada ekle') ve isteğe bağlı SQLite'a kaydeder.",
                "Executes bilingual (TR/EN) natural-language Design Copilot commands (e.g. '135 degree room, apply blum, add island') and optionally persists to SQLite.",
            ),
        ),
        (
            "export_fcad_and_ifc",
            tr(
                "Taşınabilir proje arşivi (.fcad), IFC/BIM (.ifc), mobil Montaj Saha Paketi (.html) ve UBL-TR muhasebe (.json) dışa aktarır.",
                "Exports portable project archive (.fcad), IFC/BIM (.ifc), mobile Installer Field Pack (.html), and UBL-TR accounting (.json).",
            ),
        ),
        (
            "run_batch_nesting",
            tr(
                "Birden fazla projeyi ortak plakalarda toplu nest eder; tekil vs toplu plaka tasarrufunu ve birleşik verimi hesaplar.",
                "Runs combined multi-project batch nesting across projects, reporting individual vs batched sheet savings and combined yield.",
            ),
        ),
        (
            "simulate_cnc_dry_run",
            tr(
                "Tüm nested plakalar için CNC çarpışma, takım yolu sınırları, Z derinliği ve vakum/mengene bölge kuru çalıştırma simülasyonu yapar.",
                "Runs CNC collision-checked dry-run simulation across all nested sheets for bounds, spoilboard Z-depth, clamp zones, and cycle time.",
            ),
        ),
        (
            "render_raytrace_studio",
            tr(
                "Yerleşik saf-Rust ışın izleyici ile gölgeli, yansımalı ve ACES ton eşlemeli stüdyo PNG render üretir.",
                "Renders a studio-lit PNG image with BVH raytraced shadows, Fresnel reflections, and ACES tone mapping using the built-in pure-Rust raytracer.",
            ),
        ),
        (
            "export_ar_vr_walkthrough",
            tr(
                "1:1 ölçekli Apple AR USDZ (.usdz), Pixar ASCII USD (.usda) ve çevrimdışı 1:1 WebGL VR Gezinti (vr_gezinti.html) dosyalarını dışa aktarır.",
                "Exports 1:1 scale Apple AR USDZ (.usdz), Pixar ASCII USD (.usda), and offline 1:1 WebGL VR Walkthrough (vr_gezinti.html) files.",
            ),
        ),
        (
            "community_library_hub",
            tr(
                "Dahili üretici/topluluk paketlerini (Egger, Kastamonu, Kronospan, şablonlar, Blum/Hettich) listeler veya tek tıkla SQLite'a yükler.",
                "Lists curated built-in manufacturer & community packs (Egger, Kastamonu, Kronospan, templates, Blum/Hettich) or installs a pack into SQLite.",
            ),
        ),
        (
            "analyze_single_module",
            tr(
                "Tek bir modül için detaylı mühendislik analizi (m² alan, kg ağırlık, PVC bant, CNC delik/kanal, iç hacim, maliyet ve yapısal uyarılar) üretir.",
                "Runs detailed single-module engineering analysis (board m², weight kg, PVC band meters, CNC drills/grooves, internal volume, cost, and structural warnings).",
            ),
        ),
    ]
}

/// Returns a localized summary of all MCP resources exposed by FurniCAD.
pub fn resource_catalog_summary() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "furnicad://projects",
            tr(
                "Kayıtlı tüm FurniCAD projelerinin JSON özeti",
                "JSON summary of all saved FurniCAD projects",
            ),
        ),
        (
            "furnicad://materials",
            tr(
                "Stok plaka malzemeleri, kenar bantları ve hırdavat kataloğu",
                "Stock sheet materials, edge bands, and hardware catalog",
            ),
        ),
        (
            "furnicad://catalog",
            tr(
                "28 parametrik mobilya kategorisi ve varsayılan ölçüleri",
                "28 parametric cabinet categories and default dimensions",
            ),
        ),
        (
            "furnicad://project/{id}",
            tr(
                "Belirli bir projenin tam oda ve dolap tasarımı",
                "Full room and cabinet design for a specific project",
            ),
        ),
    ]
}

/// Builds a ready-to-paste `mcpServers` JSON config snippet for MCP hosts (Claude Desktop, Cursor, Antigravity, etc.).
pub fn mcp_client_config_json(exe_path: &str, db_path: Option<&str>) -> String {
    let norm_exe = exe_path.replace('\\', "/");
    let mut args = vec!["--mcp".to_string()];
    if let Some(db) = db_path {
        if !db.trim().is_empty() {
            args.push("--db".to_string());
            args.push(db.replace('\\', "/"));
        }
    }
    let cfg = json!({
        "mcpServers": {
            "furnicad": {
                "command": norm_exe,
                "args": args
            }
        }
    });
    serde_json::to_string_pretty(&cfg).unwrap_or_else(|_| "{}".to_string())
}

/// Builds a concise server info JSON string for `--mcp-info`.
pub fn server_info_json() -> String {
    let tools: Vec<Value> = tool_catalog_summary()
        .into_iter()
        .map(|(name, desc)| json!({ "name": name, "description": desc }))
        .collect();
    let resources: Vec<Value> = resource_catalog_summary()
        .into_iter()
        .map(|(uri, desc)| json!({ "uri": uri, "description": desc }))
        .collect();
    let payload = json!({
        "serverInfo": {
            "name": MCP_SERVER_NAME,
            "version": MCP_SERVER_VERSION
        },
        "protocolVersions": SUPPORTED_PROTOCOL_VERSIONS,
        "transport": "stdio",
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false }
        },
        "toolCount": tools.len(),
        "tools": tools,
        "resources": resources
    });
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

/// Stateful FurniCAD MCP JSON-RPC 2.0 server backed by SQLite `AppDatabase`.
pub struct McpServer {
    pub db: AppDatabase,
}

impl McpServer {
    pub fn open(db_path: &str) -> Result<Self, String> {
        let db = AppDatabase::open(db_path)?;
        set_lang(db.get_ui_lang());
        Ok(Self { db })
    }

    /// Processes a single line of JSON-RPC 2.0 input and returns an optional single-line JSON response.
    /// Returns `None` for empty lines or JSON-RPC notifications (no `id`).
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = jsonrpc_error(
                    Value::Null,
                    ERR_PARSE_ERROR,
                    &format!("JSON parse hatası: {}", e),
                    None,
                );
                return serde_json::to_string(&err).ok();
            }
        };
        self.handle_value(parsed)
            .and_then(|resp| serde_json::to_string(&resp).ok())
    }

    /// Processes a parsed JSON-RPC 2.0 message value.
    pub fn handle_value(&mut self, req: Value) -> Option<Value> {
        let obj = match req.as_object() {
            Some(o) => o,
            None => {
                return Some(jsonrpc_error(
                    Value::Null,
                    ERR_INVALID_REQUEST,
                    "Geçersiz JSON-RPC isteği: nesne bekleniyordu.",
                    None,
                ));
            }
        };

        let id = obj.get("id").cloned();
        let method = match obj.get("method").and_then(|m| m.as_str()) {
            Some(m) => m,
            None => {
                return id.map(|req_id| {
                    jsonrpc_error(
                        req_id,
                        ERR_INVALID_REQUEST,
                        "Geçersiz JSON-RPC isteği: 'method' alanı eksik.",
                        None,
                    )
                });
            }
        };

        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

        // Notifications (no `id`) MUST NOT emit any JSON-RPC response.
        if id.is_none() {
            if method == "notifications/initialized" || method == "notifications/cancelled" {
                eprintln!("[furnicad-mcp] bildirim alındı: {}", method);
            }
            return None;
        }
        let req_id = id.unwrap();

        match method {
            "initialize" => {
                let requested = params
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("2024-11-05");
                let negotiated = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested) {
                    requested
                } else {
                    "2024-11-05"
                };
                Some(jsonrpc_result(
                    req_id,
                    json!({
                        "protocolVersion": negotiated,
                        "capabilities": {
                            "tools": { "listChanged": false },
                            "resources": { "subscribe": false, "listChanged": false }
                        },
                        "serverInfo": {
                            "name": MCP_SERVER_NAME,
                            "version": MCP_SERVER_VERSION
                        }
                    }),
                ))
            }
            "ping" => Some(jsonrpc_result(req_id, json!({}))),
            "tools/list" => Some(jsonrpc_result(req_id, json!({ "tools": build_tools_schema() }))),
            "tools/call" => {
                let tool_name = match params.get("name").and_then(|v| v.as_str()) {
                    Some(n) if !n.trim().is_empty() => n,
                    _ => {
                        return Some(jsonrpc_error(
                            req_id,
                            ERR_INVALID_PARAMS,
                            "tools/call için geçerli 'name' parametresi zorunludur.",
                            None,
                        ));
                    }
                };
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                if !args.is_object() && !args.is_null() {
                    return Some(jsonrpc_error(
                        req_id,
                        ERR_INVALID_PARAMS,
                        "tools/call 'arguments' alanı JSON nesnesi olmalıdır.",
                        None,
                    ));
                }
                let result = self.dispatch_tool(tool_name, &args);
                Some(jsonrpc_result(req_id, result))
            }
            "resources/list" => Some(jsonrpc_result(
                req_id,
                json!({
                    "resources": [
                        {
                            "uri": "furnicad://projects",
                            "name": "FurniCAD Projeleri",
                            "description": "SQLite veritabanındaki tüm projelerin listesi ve özetleri",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "furnicad://materials",
                            "name": "Stok Malzemeler ve Kenar Bantları",
                            "description": "Mevcut plaka malzemeleri, PVC bantlar ve hırdavat kataloğu",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "furnicad://catalog",
                            "name": "28 Modüllü Mobilya Kataloğu",
                            "description": "Tüm mutfak, gardırop ve yaşam alanı parametrik dolap kategorileri",
                            "mimeType": "application/json"
                        }
                    ],
                    "resourceTemplates": [
                        {
                            "uriTemplate": "furnicad://project/{id}",
                            "name": "Proje Detayı",
                            "description": "Belirtilen ID'ye sahip projenin tam tasarım ve dolap özeti",
                            "mimeType": "application/json"
                        }
                    ]
                }),
            )),
            "resources/read" => {
                let uri = match params.get("uri").and_then(|v| v.as_str()) {
                    Some(u) if !u.trim().is_empty() => u,
                    _ => {
                        return Some(jsonrpc_error(
                            req_id,
                            ERR_INVALID_PARAMS,
                            "resources/read için 'uri' parametresi zorunludur.",
                            None,
                        ));
                    }
                };
                match self.read_resource(uri) {
                    Ok(payload) => match serde_json::to_string_pretty(&payload) {
                        Ok(text) => Some(jsonrpc_result(
                            req_id,
                            json!({
                                "contents": [
                                    {
                                        "uri": uri,
                                        "mimeType": "application/json",
                                        "text": text
                                    }
                                ]
                            }),
                        )),
                        Err(e) => Some(jsonrpc_error(
                            req_id,
                            ERR_INTERNAL_ERROR,
                            &format!("Kaynak JSON serileştirme hatası: {}", e),
                            None,
                        )),
                    },
                    Err((code, msg)) => Some(jsonrpc_error(req_id, code, &msg, None)),
                }
            }
            _ => Some(jsonrpc_error(
                req_id,
                ERR_METHOD_NOT_FOUND,
                &format!("Bilinmeyen MCP metodu: {}", method),
                None,
            )),
        }
    }

    fn read_resource(&mut self, uri: &str) -> Result<Value, (i64, String)> {
        self.db.load_all();
        if uri == "furnicad://projects" {
            return Ok(self.build_projects_payload());
        }
        if uri == "furnicad://materials" {
            return Ok(self.build_materials_payload(None));
        }
        if uri == "furnicad://catalog" {
            return Ok(self.build_catalog_payload(None));
        }
        if let Some(pid) = uri.strip_prefix("furnicad://project/") {
            if pid.trim().is_empty() {
                return Err((ERR_INVALID_PARAMS, "Proje ID boş olamaz.".to_string()));
            }
            let prj = self
                .resolve_project(Some(pid))
                .map_err(|e| (ERR_INVALID_PARAMS, e))?;
            return Ok(self.build_project_summary_payload(&prj));
        }
        Err((
            ERR_INVALID_PARAMS,
            format!("Desteklenmeyen kaynak URI: {}", uri),
        ))
    }

    fn dispatch_tool(&mut self, name: &str, args: &Value) -> Value {
        self.db.load_all();
        let outcome: Result<Value, String> = match name {
            "list_projects" => Ok(self.build_projects_payload()),
            "get_project_summary" => self.tool_get_project_summary(args),
            "list_catalog_categories" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                let domain = opt_str(args, "domain");
                Ok(self.build_catalog_payload(domain))
            }
            "list_materials" => {
                let category = opt_str(args, "category");
                Ok(self.build_materials_payload(category))
            }
            "add_cabinet" => self.tool_add_cabinet(args),
            "update_cabinet" => self.tool_update_cabinet(args),
            "remove_cabinet" => self.tool_remove_cabinet(args),
            "generate_auto_layout" => self.tool_generate_auto_layout(args),
            "calculate_cutlist_bom" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_calculate_cutlist_bom(args)
            }
            "check_project_health" => self.tool_check_project_health(args),
            "export_workshop_files" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_workshop_files(args)
            }
            "export_module_drawings" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_module_drawings(args)
            }
            "export_roughin_blueprint" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_roughin_blueprint(args)
            }
            "set_language" => self.tool_set_language(args),
            "capture_viewport_preview" => self.tool_capture_viewport_preview(args),
            "audit_ergonomics" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_audit_ergonomics(args)
            }
            "import_dxf_room" => self.tool_import_dxf_room(args),
            "manage_rooms" => self.tool_manage_rooms(args),
            "export_web3d_and_gltf" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_web3d_and_gltf(args)
            }
            "run_design_copilot" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_run_design_copilot(args)
            }
            "export_fcad_and_ifc" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_fcad_and_ifc(args)
            }
            "run_batch_nesting" => self.tool_run_batch_nesting(args),
            "simulate_cnc_dry_run" => self.tool_simulate_cnc_dry_run(args),
            "render_raytrace_studio" => self.tool_render_raytrace_studio(args),
            "export_ar_vr_walkthrough" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_export_ar_vr_walkthrough(args)
            }
            "community_library_hub" => self.tool_community_library_hub(args),
            "analyze_single_module" => {
                let _lg = opt_str(args, "lang").map(|l| LangGuard::new(AppLang::from_code(l)));
                self.tool_analyze_single_module(args)
            }
            _ => Err(format!(
                "{} '{}'. {}: {}",
                tr("Bilinmeyen araç", "Unknown tool"),
                name,
                tr("Mevcut araçlar", "Available tools"),
                tool_catalog_summary()
                    .into_iter()
                    .map(|(k, _)| k)
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        };

        match outcome {
            Ok(data) => {
                let text =
                    serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".to_string());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": false
                })
            }
            Err(msg) => {
                let err_obj = json!({ "error": msg, "tool": name });
                let text =
                    serde_json::to_string_pretty(&err_obj).unwrap_or_else(|_| msg.clone());
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": true
                })
            }
        }
    }

    fn resolve_project(&self, project_id: Option<&str>) -> Result<ProjectRecord, String> {
        if let Some(pid) = project_id {
            let trimmed = pid.trim();
            if !trimmed.is_empty() {
                if let Some(p) = self
                    .db
                    .projects
                    .iter()
                    .find(|p| p.id == trimmed || p.code.eq_ignore_ascii_case(trimmed))
                {
                    return Ok(p.clone());
                }
                return Err(format!("Proje bulunamadı: '{}'", trimmed));
            }
        }
        self.db
            .projects
            .iter()
            .max_by(|a, b| a.updated_at.cmp(&b.updated_at))
            .or_else(|| self.db.projects.first())
            .cloned()
            .ok_or_else(|| "Veritabanında kayıtlı proje bulunamadı.".to_string())
    }

    fn tool_set_language(&mut self, args: &Value) -> Result<Value, String> {
        let raw = req_str(args, "lang")?;
        let norm = raw.trim().to_ascii_lowercase();
        let lang = match norm.as_str() {
            "en" | "eng" | "english" => AppLang::En,
            "tr" | "tur" | "turkish" | "turkce" | "türkçe" => AppLang::Tr,
            _ => {
                return Err(format!(
                    "{}: '{}' ({})",
                    tr("Geçersiz dil kodu", "Invalid language code"),
                    raw,
                    tr("Desteklenenler: 'tr', 'en'", "Supported: 'tr', 'en'")
                ));
            }
        };
        self.db.set_ui_lang(lang);
        set_lang(lang);
        Ok(json!({
            "lang": lang.code(),
            "label": lang.label(),
            "persisted": true,
            "message": if is_en() {
                "Language switched to English (en)."
            } else {
                "Dil Türkçe (tr) olarak ayarlandı."
            }
        }))
    }

    fn customer_name_for(&self, account_id: &str) -> String {
        self.db
            .accounts
            .iter()
            .find(|a| a.id == account_id)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| tr("Belirtilmedi", "Not Specified").to_string())
    }

    fn build_projects_payload(&self) -> Value {
        let items: Vec<Value> = self
            .db
            .projects
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "code": p.code,
                    "name": p.title,
                    "customer_name": self.customer_name_for(&p.account_id),
                    "status": p.status,
                    "revision": p.revision,
                    "room": {
                        "width_mm": p.design.width,
                        "depth_mm": p.design.depth,
                        "height_mm": p.design.height,
                        "wall_count": p.design.walls.len()
                    },
                    "cabinet_count": p.design.cabinets.len(),
                    "grand_total": p.grand_total,
                    "updated_at": p.updated_at
                })
            })
            .collect();
        json!({
            "count": items.len(),
            "projects": items
        })
    }

    fn build_catalog_payload(&self, domain_filter: Option<&str>) -> Value {
        let norm_filter = domain_filter.map(normalize_token);
        let items: Vec<Value> = CabinetCategory::ALL
            .iter()
            .copied()
            .filter(|cat| {
                if let Some(ref f) = norm_filter {
                    let dom = cat.domain();
                    let dom_lbl = normalize_token(dom.label());
                    let dom_key = match dom {
                        CatalogDomain::Kitchen => "kitchen",
                        CatalogDomain::Wardrobe => "wardrobe",
                        CatalogDomain::LivingOther => "livingother",
                    };
                    dom_lbl.contains(f) || dom_key.contains(f) || (f == "diger" && dom == CatalogDomain::LivingOther)
                } else {
                    true
                }
            })
            .map(|cat| {
                let (w, h, d, plinth, shelves, doors, drawers, y, ..) = preset_defaults(cat);
                json!({
                    "key": format!("{:?}", cat),
                    "label": cat.label(),
                    "domain": cat.domain().label(),
                    "subgroup": cat.sub_group_label(),
                    "short_spec": cat.short_spec(),
                    "default_dimensions_mm": {
                        "width": w,
                        "height": h,
                        "depth": d,
                        "plinth_height": plinth,
                        "elevation_y": y
                    },
                    "default_counts": {
                        "shelves": shelves,
                        "doors": doors,
                        "drawers": drawers
                    }
                })
            })
            .collect();
        json!({
            "count": items.len(),
            "lang": current_lang().code(),
            "categories": items
        })
    }

    fn build_materials_payload(&self, category_filter: Option<&str>) -> Value {
        let norm_cat = category_filter.map(normalize_token);
        let materials: Vec<Value> = self
            .db
            .materials
            .iter()
            .filter(|m| {
                if let Some(ref f) = norm_cat {
                    normalize_token(&m.category).contains(f) || normalize_token(&m.name).contains(f)
                } else {
                    true
                }
            })
            .map(|m| {
                json!({
                    "id": m.id,
                    "code": m.code,
                    "name": m.name,
                    "category": m.category,
                    "thickness_mm": m.thickness,
                    "sheet_width_mm": m.sheet_width,
                    "sheet_height_mm": m.sheet_height,
                    "purchase_price": m.purchase_price,
                    "sale_price": m.sale_price,
                    "stock_qty": m.stock_qty,
                    "min_stock_qty": m.min_stock_qty,
                    "has_grain": m.has_grain,
                    "color_rgba": m.color
                })
            })
            .collect();

        let edge_bands: Vec<Value> = self
            .db
            .bands
            .iter()
            .map(|b| {
                json!({
                    "id": b.id,
                    "code": b.code,
                    "name": b.name,
                    "thickness_mm": b.thickness,
                    "width_mm": b.width_mm,
                    "purchase_price_per_m": b.purchase_price_per_m,
                    "sale_price_per_m": b.sale_price_per_m,
                    "stock_meters": b.stock_meters,
                    "min_stock_meters": b.min_stock_meters,
                    "color_rgba": b.color
                })
            })
            .collect();

        json!({
            "material_count": materials.len(),
            "edge_band_count": edge_bands.len(),
            "hardware_count": self.db.hardware.len(),
            "materials": materials,
            "edge_bands": edge_bands
        })
    }

    fn build_project_summary_payload(&self, prj: &ProjectRecord) -> Value {
        let design = &prj.design;
        let trim = generate_auto_trim(design);

        let walls: Vec<Value> = design
            .walls
            .iter()
            .map(|w| {
                json!({
                    "id": w.id,
                    "x1": w.x1,
                    "y1": w.y1,
                    "x2": w.x2,
                    "y2": w.y2,
                    "length_mm": wall_length(w).round(),
                    "height_mm": w.height,
                    "thickness_mm": w.thickness
                })
            })
            .collect();

        let fixtures: Vec<Value> = design
            .fixtures
            .iter()
            .map(|f| {
                json!({
                    "id": f.id,
                    "wall_id": f.wall_id,
                    "kind": format!("{:?}", f.kind),
                    "kind_label": f.kind.label(),
                    "name": f.name,
                    "offset_mm": f.offset_mm,
                    "elevation_mm": f.elevation_mm,
                    "width_mm": f.width_mm,
                    "height_mm": f.height_mm,
                    "depth_mm": f.depth_mm,
                    "has_vertical_riser": f.has_vertical_riser
                })
            })
            .collect();

        let structures: Vec<Value> = design
            .structures
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "struct_type": format!("{:?}", s.struct_type),
                    "name": s.name,
                    "x": s.x,
                    "y": s.y,
                    "z": s.z,
                    "width": s.width,
                    "height": s.height,
                    "depth": s.depth
                })
            })
            .collect();

        let cabinets: Vec<Value> = design.cabinets.iter().map(cabinet_summary_json).collect();

        json!({
            "project": {
                "id": prj.id,
                "code": prj.code,
                "name": prj.title,
                "customer_name": self.customer_name_for(&prj.account_id),
                "status": prj.status,
                "revision": prj.revision,
                "updated_at": prj.updated_at,
                "room": {
                    "width_mm": design.width,
                    "depth_mm": design.depth,
                    "height_mm": design.height,
                    "collision_enabled": design.collision_enabled
                }
            },
            "walls": walls,
            "fixtures": fixtures,
            "structures": structures,
            "cabinet_count": cabinets.len(),
            "cabinets": cabinets,
            "auto_trim": {
                "config": design.auto_trim,
                "computed": {
                    "countertop_meters": round2(trim.total_countertop_meters),
                    "countertop_cost": round2(trim.countertop_cost),
                    "joined_plinth_meters": round2(trim.joined_plinth_meters),
                    "joined_crown_meters": round2(trim.joined_crown_meters)
                }
            },
            "style_palette": design.style_palette
        })
    }

    fn tool_get_project_summary(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        Ok(self.build_project_summary_payload(&prj))
    }

    fn tool_add_cabinet(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let cat_str = req_str(args, "category")?;
        let cat = parse_cabinet_category(cat_str)?;

        let pal = &prj.design.style_palette.global;
        let body_mat = if !pal.body_material_id.is_empty() {
            pal.body_material_id.as_str()
        } else {
            "mat_beyaz_sunta"
        };
        let front_mat = if !pal.front_material_id.is_empty() {
            pal.front_material_id.as_str()
        } else {
            "mat_antrasit_mdf"
        };
        let back_mat = "mat_arkalik_8";
        let band_id = if !pal.edge_band_id.is_empty() {
            pal.edge_band_id.as_str()
        } else {
            "band_antrasit_08"
        };

        let mut cab = create_cabinet_from_preset(
            &gen_id("cab"),
            cat,
            75.0,
            75.0,
            body_mat,
            front_mat,
            back_mat,
            band_id,
        );

        if let Some(nm) = opt_str(args, "name") {
            if !nm.trim().is_empty() {
                cab.name = nm.trim().to_string();
            }
        }
        if let Some(v) = opt_f32(args, "width") {
            cab.width = v.clamp(60.0, 3600.0);
        }
        if let Some(v) = opt_f32(args, "height") {
            cab.height = v.clamp(120.0, 3000.0);
        }
        if let Some(v) = opt_f32(args, "depth") {
            cab.depth = v.clamp(120.0, 1200.0);
        }
        if let Some(v) = opt_f32(args, "y") {
            cab.y = v.max(0.0);
        }
        if let Some(v) = opt_f32(args, "rotation_y") {
            cab.rotation_y = v;
        }
        if let Some(v) = opt_i32(args, "shelf_count") {
            cab.shelf_count = v.clamp(0, 12);
        }
        if let Some(v) = opt_i32(args, "door_count") {
            cab.door_count = v.clamp(0, 6);
        }
        if let Some(v) = opt_i32(args, "drawer_count") {
            cab.drawer_count = v.clamp(0, 8);
        }
        if let Some(s) = opt_str(args, "base_support") {
            cab.base_support = parse_base_support(s)?;
        }
        if let Some(s) = opt_str(args, "leg_style") {
            cab.leg_style = parse_leg_style(s)?;
        }
        if let Some(s) = opt_str(args, "crown_mode") {
            cab.crown_mode = parse_trim_join_mode(s)?;
        }
        if let Some(s) = opt_str(args, "hood_style") {
            cab.hood_config.style = parse_hood_style(s)?;
        }
        if let Some(s) = opt_str(args, "hardware_brand") {
            cab.hardware_brand = parse_hardware_brand(s)?;
        }
        if let Some(b) = opt_bool(args, "led_channel_enabled") {
            cab.led_channel_enabled = b;
        }
        let explicit_corner_angle = opt_f32(args, "corner_angle_deg");
        if let Some(ang) = explicit_corner_angle {
            cab.corner_angle_deg = ang.clamp(45.0, 175.0);
        }
        if let Some(diag) = opt_bool(args, "corner_diagonal_front") {
            cab.corner_diagonal_front = diag;
        }
        if let Some(wb) = opt_f32(args, "corner_width_b") {
            cab.corner_width_b = wb.clamp(300.0, 2400.0);
        }
        if let Some(db) = opt_f32(args, "corner_depth_b") {
            cab.corner_depth_b = db.clamp(200.0, 1000.0);
        }

        let explicit_x = opt_f32(args, "x");
        let explicit_z = opt_f32(args, "z");
        let wall_id = opt_str(args, "wall_id");

        let res = if explicit_x.is_some() || explicit_z.is_some() {
            if let Some(x) = explicit_x {
                cab.x = x;
            }
            if let Some(z) = explicit_z {
                cab.z = z;
            }
            let r = resolve_cabinet_placement(&cab, &prj.design, 180.0);
            cab.x = r.x;
            cab.y = r.y;
            cab.z = r.z;
            cab.rotation_y = r.rotation_y;
            if explicit_corner_angle.is_none() {
                if let Some(ang) = r.snapped_corner_angle_deg {
                    cab.corner_angle_deg = ang;
                }
            }
            r
        } else {
            auto_place_cabinet(&mut cab, &prj.design, wall_id, explicit_corner_angle.is_some())
        };

        let created_json = cabinet_summary_json(&cab);
        prj.design.cabinets.push(cab);
        prj.sync_active_room();
        prj.updated_at = today_iso();
        self.db.upsert_project(&prj);

        Ok(json!({
            "project_id": prj.id,
            "cabinet": created_json,
            "placement": {
                "snapped_wall_id": res.snapped_wall_id,
                "snapped_corner_id": res.snapped_corner_id,
                "snapped_corner_angle_deg": res.snapped_corner_angle_deg,
                "snapped_cabinet_id": res.snapped_cabinet_id,
                "collided_with": res.collided_with,
                "utility_warnings": res.utility_warnings
            },
            "total_cabinet_count": prj.design.cabinets.len()
        }))
    }

    fn tool_update_cabinet(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let cab_id = req_str(args, "cabinet_id")?;

        let idx = prj
            .design
            .cabinets
            .iter()
            .position(|c| c.id == cab_id)
            .ok_or_else(|| format!("Dolap bulunamadı: '{}'", cab_id))?;

        let cab = &mut prj.design.cabinets[idx];

        if let Some(nm) = opt_str(args, "name") {
            if !nm.trim().is_empty() {
                cab.name = nm.trim().to_string();
            }
        }
        if let Some(v) = opt_f32(args, "width") {
            cab.width = v.clamp(60.0, 3600.0);
        }
        if let Some(v) = opt_f32(args, "height") {
            cab.height = v.clamp(120.0, 3000.0);
        }
        if let Some(v) = opt_f32(args, "depth") {
            cab.depth = v.clamp(120.0, 1200.0);
        }
        if let Some(v) = opt_f32(args, "x") {
            cab.x = v;
        }
        if let Some(v) = opt_f32(args, "y") {
            cab.y = v.max(0.0);
        }
        if let Some(v) = opt_f32(args, "z") {
            cab.z = v;
        }
        if let Some(v) = opt_f32(args, "rotation_y") {
            cab.rotation_y = v;
        }
        if let Some(v) = opt_i32(args, "shelf_count") {
            cab.shelf_count = v.clamp(0, 12);
        }
        if let Some(v) = opt_i32(args, "door_count") {
            cab.door_count = v.clamp(0, 6);
        }
        if let Some(v) = opt_i32(args, "drawer_count") {
            cab.drawer_count = v.clamp(0, 8);
        }
        if let Some(s) = opt_str(args, "shelf_mode") {
            cab.shelf_mode = parse_shelf_mode(s)?;
        }
        if let Some(s) = opt_str(args, "left_end_panel") {
            cab.left_end_panel = parse_end_panel_mode(s)?;
        }
        if let Some(s) = opt_str(args, "right_end_panel") {
            cab.right_end_panel = parse_end_panel_mode(s)?;
        }
        if let Some(s) = opt_str(args, "base_support") {
            cab.base_support = parse_base_support(s)?;
        }
        if let Some(s) = opt_str(args, "leg_style") {
            cab.leg_style = parse_leg_style(s)?;
        }
        if let Some(s) = opt_str(args, "crown_mode") {
            cab.crown_mode = parse_trim_join_mode(s)?;
        }
        if let Some(v) = opt_f32(args, "crown_height_mm") {
            cab.crown_height_mm = v.clamp(20.0, 200.0);
        }
        if let Some(s) = opt_str(args, "light_rail_mode") {
            cab.light_rail_mode = parse_trim_join_mode(s)?;
        }
        if let Some(s) = opt_str(args, "hood_style") {
            cab.hood_config.style = parse_hood_style(s)?;
        }
        if let Some(v) = opt_f32(args, "hood_fascia_height_mm") {
            cab.hood_config.fascia_height_mm = v.clamp(80.0, 900.0);
        }
        if let Some(v) = opt_f32(args, "hood_fascia_bottom_offset_mm") {
            cab.hood_config.fascia_bottom_offset_mm = v.clamp(0.0, 400.0);
        }
        if let Some(b) = opt_bool(args, "hood_include_side_panels") {
            cab.hood_config.include_side_panels = b;
        }
        if let Some(b) = opt_bool(args, "hood_show_chimney_box") {
            cab.hood_config.show_chimney_box = b;
        }
        if let Some(s) = opt_str(args, "hardware_brand") {
            cab.hardware_brand = parse_hardware_brand(s)?;
        }
        if let Some(b) = opt_bool(args, "led_channel_enabled") {
            cab.led_channel_enabled = b;
        }
        if let Some(ang) = opt_f32(args, "corner_angle_deg") {
            cab.corner_angle_deg = ang.clamp(45.0, 175.0);
        }
        if let Some(diag) = opt_bool(args, "corner_diagonal_front") {
            cab.corner_diagonal_front = diag;
        }
        if let Some(wb) = opt_f32(args, "corner_width_b") {
            cab.corner_width_b = wb.clamp(300.0, 2400.0);
        }
        if let Some(db) = opt_f32(args, "corner_depth_b") {
            cab.corner_depth_b = db.clamp(200.0, 1000.0);
        }

        let pre_pos = (cab.x, cab.y, cab.z);
        let res = reconcile_cabinet_after_edit(&mut prj.design, cab_id)
            .ok_or_else(|| format!("Dolap uzlaştırma başarısız: '{}'", cab_id))?;

        let final_cab = &prj.design.cabinets[idx];
        let dx = round2(final_cab.x - pre_pos.0);
        let dy = round2(final_cab.y - pre_pos.1);
        let dz = round2(final_cab.z - pre_pos.2);
        let moved = dx.abs() > 0.5 || dy.abs() > 0.5 || dz.abs() > 0.5;
        let notice = placement_reconcile_notice(pre_pos, &res);

        let updated_json = cabinet_summary_json(final_cab);
        prj.sync_active_room();
        prj.updated_at = today_iso();
        self.db.upsert_project(&prj);

        Ok(json!({
            "project_id": prj.id,
            "cabinet": updated_json,
            "clash_reconciliation": {
                "moved": moved,
                "delta_mm": { "dx": dx, "dy": dy, "dz": dz },
                "collided_with": res.collided_with,
                "snapped_wall_id": res.snapped_wall_id,
                "snapped_corner_id": res.snapped_corner_id,
                "snapped_cabinet_id": res.snapped_cabinet_id,
                "utility_warnings": res.utility_warnings,
                "notice": notice
            }
        }))
    }

    fn tool_remove_cabinet(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let cab_id = req_str(args, "cabinet_id")?;

        let pos = prj
            .design
            .cabinets
            .iter()
            .position(|c| c.id == cab_id)
            .ok_or_else(|| format!("Silinecek dolap bulunamadı: '{}'", cab_id))?;
        let removed = prj.design.cabinets.remove(pos);
        prj.sync_active_room();
        prj.updated_at = today_iso();
        self.db.upsert_project(&prj);

        Ok(json!({
            "project_id": prj.id,
            "removed_cabinet": {
                "id": removed.id,
                "name": removed.name,
                "category": format!("{:?}", removed.category)
            },
            "remaining_cabinet_count": prj.design.cabinets.len()
        }))
    }

    fn tool_generate_auto_layout(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let mode_raw = req_str(args, "mode")?;
        let mode_norm = normalize_token(mode_raw);
        let apply = opt_bool(args, "apply").unwrap_or(false);

        let pal = &prj.design.style_palette.global;
        let body_mat = if !pal.body_material_id.is_empty() {
            pal.body_material_id.clone()
        } else {
            "mat_beyaz_sunta".to_string()
        };
        let front_mat = if !pal.front_material_id.is_empty() {
            pal.front_material_id.clone()
        } else {
            "mat_antrasit_mdf".to_string()
        };
        let band_id = if !pal.edge_band_id.is_empty() {
            pal.edge_band_id.clone()
        } else {
            "band_antrasit_08".to_string()
        };

        let (mode_label, generated) = match mode_norm.as_str() {
            "kitchen" | "mutfak" => {
                let mut cfg = KitchenGeneratorConfig::default();
                cfg.include_upper = opt_bool(args, "include_upper").unwrap_or(true);
                cfg.include_island = opt_bool(args, "include_island").unwrap_or(false);
                cfg.body_mat = body_mat;
                cfg.front_mat = front_mat;
                cfg.band_id = band_id;
                ("kitchen", generate_kitchen_layout(&prj.design, &cfg))
            }
            "wardrobe" | "gardirop" | "raydolap" => {
                let mut cfg = WardrobeGeneratorConfig::default();
                if let Some(dm) = opt_str(args, "wardrobe_door_mode") {
                    cfg.door_mode = parse_wardrobe_door_mode(dm)?;
                }
                cfg.body_mat = body_mat;
                cfg.front_mat = front_mat;
                cfg.band_id = band_id;
                ("wardrobe", generate_wardrobe_layout(&prj.design, &cfg))
            }
            _ => {
                return Err(format!(
                    "Geçersiz yerleşim modu '{}'. 'kitchen' veya 'wardrobe' olmalıdır.",
                    mode_raw
                ));
            }
        };

        let preview: Vec<Value> = generated.iter().map(cabinet_summary_json).collect();
        if apply {
            prj.design.cabinets = generated;
            prj.sync_active_room();
            prj.updated_at = today_iso();
            self.db.upsert_project(&prj);
        }

        Ok(json!({
            "project_id": prj.id,
            "mode": mode_label,
            "applied": apply,
            "cabinet_count": preview.len(),
            "cabinets": preview
        }))
    }

    fn tool_calculate_cutlist_bom(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let mode = match opt_str(args, "nesting_mode").map(normalize_token).as_deref() {
            Some("guillotine") => NestingMode::Guillotine,
            _ => NestingMode::MaxRects,
        };
        let all_rooms = opt_bool(args, "all_rooms").unwrap_or(false);

        let bundle = build_manufacturing_bundle_with_scope(
            &prj,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
            mode,
            all_rooms,
        );
        let trim = generate_auto_trim(&prj.design);

        let cutlist: Vec<Value> = bundle
            .parts
            .iter()
            .map(|p| {
                json!({
                    "code": p.code,
                    "module_id": p.module_id,
                    "module_name": p.module_name,
                    "name": p.name,
                    "material_id": p.material_id,
                    "material_name": p.material_name,
                    "thickness_mm": p.thickness,
                    "net_length_mm": round2(p.net_length),
                    "net_width_mm": round2(p.net_width),
                    "cut_length_mm": round2(p.cut_length),
                    "cut_width_mm": round2(p.cut_width),
                    "quantity": p.quantity,
                    "edge_banding": p.edge_banding,
                    "edge_band_id": p.edge_band_id,
                    "ops_count": p.ops.len(),
                    "notes": p.notes
                })
            })
            .collect();

        let sheet_usage: Vec<Value> = bundle
            .sheet_usage
            .iter()
            .map(|su| {
                json!({
                    "material_id": su.material_id,
                    "name": su.name,
                    "sheets": su.sheets,
                    "unit_price": round2(su.unit_price),
                    "total_cost": round2(su.total_cost)
                })
            })
            .collect();

        let c = &bundle.cost;
        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "nesting_mode": format!("{:?}", mode),
            "part_count": c.total_parts_count,
            "unique_part_rows": bundle.parts.len(),
            "cutlist": cutlist,
            "hardware_bom": bundle.hardware,
            "nesting": {
                "total_sheets": c.total_sheets,
                "unplaced_count": bundle.nesting.unplaced_count,
                "avg_utilization_pct": round2(bundle.nesting.avg_utilization_pct),
                "avg_waste_pct": round2(bundle.nesting.avg_waste_pct),
                "sheet_usage": sheet_usage
            },
            "trim_meters": {
                "countertop_meters": round2(trim.total_countertop_meters),
                "joined_plinth_meters": round2(trim.joined_plinth_meters),
                "joined_crown_meters": round2(trim.joined_crown_meters)
            },
            "cost_breakdown": {
                "currency": self.db.settings.currency,
                "sheets_cost": round2(c.sheets_cost),
                "custom_solid_cost": round2(c.custom_solid_cost),
                "edge_band_cost": round2(c.edge_band_cost),
                "total_edge_band_meters": round2(c.total_edge_band_meters),
                "hardware_cost": round2(c.hardware_cost),
                "imported_cost": round2(c.imported_cost),
                "countertop_cost": round2(c.countertop_cost),
                "labor_cost": round2(c.labor_cost),
                "assembly_cost": round2(c.assembly_cost),
                "delivery_cost": round2(c.delivery_cost),
                "subtotal_cost": round2(c.subtotal_cost),
                "profit_margin_pct": round2(c.profit_margin_pct),
                "profit_amount": round2(c.profit_amount),
                "net_total": round2(c.net_total),
                "vat_rate_pct": round2(c.vat_rate_pct),
                "vat_amount": round2(c.vat_amount),
                "grand_total": round2(c.grand_total)
            }
        }))
    }

    fn tool_check_project_health(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let design = &prj.design;
        let bundle = build_manufacturing_bundle(
            &prj,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
            NestingMode::MaxRects,
        );

        let mut issues: Vec<Value> = Vec::new();
        let mut collision_count = 0usize;
        let mut out_of_bounds_count = 0usize;
        let mut material_issue_count = 0usize;
        let mut error_count = 0usize;
        let mut warning_count = 0usize;

        // 1. Pairwise 3D AABB collision check
        let aabbs: Vec<crate::core::room_engine::Aabb3D> =
            design.cabinets.iter().map(cabinet_world_aabb).collect();
        for i in 0..design.cabinets.len() {
            for j in (i + 1)..design.cabinets.len() {
                if aabbs[i].intersects(&aabbs[j], 2.0) {
                    collision_count += 1;
                    error_count += 1;
                    let a = &design.cabinets[i];
                    let b = &design.cabinets[j];
                    issues.push(json!({
                        "severity": "error",
                        "category": "collision_3d",
                        "message": format!("3D çarpışma: '{}' ({}) ile '{}' ({}) çakışıyor.", a.name, a.id, b.name, b.id),
                        "cabinet_ids": [a.id, b.id]
                    }));
                }
            }
        }

        // 2. Room bounds check
        for (i, cab) in design.cabinets.iter().enumerate() {
            let bb = &aabbs[i];
            let mut oob_reasons: Vec<&str> = Vec::new();
            if bb.min_x < -5.0 || bb.max_x > design.width + 5.0 {
                oob_reasons.push("X genişlik sınırı dışı");
            }
            if bb.min_z < -5.0 || bb.max_z > design.depth + 5.0 {
                oob_reasons.push("Z derinlik sınırı dışı");
            }
            if bb.min_y < -1.0 || bb.max_y > design.height + 5.0 {
                oob_reasons.push("Y tavan/zemin sınırı dışı");
            }
            if !oob_reasons.is_empty() {
                out_of_bounds_count += 1;
                error_count += 1;
                issues.push(json!({
                    "severity": "error",
                    "category": "out_of_room_bounds",
                    "message": format!("Oda sınırı taşması: '{}' ({}) — {}.", cab.name, cab.id, oob_reasons.join(", ")),
                    "cabinet_ids": [cab.id],
                    "bounds_mm": {
                        "min_x": round2(bb.min_x),
                        "max_x": round2(bb.max_x),
                        "min_y": round2(bb.min_y),
                        "max_y": round2(bb.max_y),
                        "min_z": round2(bb.min_z),
                        "max_z": round2(bb.max_z)
                    }
                }));
            }
        }

        // 3. Material stock & mapping diagnostics
        let mat_diags = diagnose_project_materials(design, &bundle, &self.db.materials);
        for d in mat_diags {
            material_issue_count += 1;
            let (severity, category, detail) = match d.status {
                MaterialStatus::Unmapped { missing_id } => {
                    error_count += 1;
                    (
                        "error",
                        "material_unmapped",
                        format!("Stok kataloğunda bulunmayan malzeme ID: '{}'", missing_id),
                    )
                }
                MaterialStatus::OutOfStock {
                    available_sheets,
                    required_sheets,
                } => {
                    error_count += 1;
                    (
                        "error",
                        "material_out_of_stock",
                        format!(
                            "Stok tükendi: mevcut {:.1} plaka, gereken {} plaka",
                            available_sheets, required_sheets
                        ),
                    )
                }
                MaterialStatus::LowStock {
                    available_sheets,
                    required_sheets,
                } => {
                    warning_count += 1;
                    (
                        "warning",
                        "material_low_stock",
                        format!(
                            "Yetersiz stok: mevcut {:.1} plaka, gereken {} plaka",
                            available_sheets, required_sheets
                        ),
                    )
                }
                MaterialStatus::Ok => continue,
            };
            issues.push(json!({
                "severity": severity,
                "category": category,
                "material_id": d.material_id,
                "display_name": d.display_name,
                "message": detail,
                "affected_cabinet_ids": d.affected_cabinet_ids,
                "affected_part_count": d.affected_part_count,
                "suggested_replacements": d.suggested_replacements
            }));
        }

        // 4. Unplaced nesting parts check
        if bundle.nesting.unplaced_count > 0 {
            error_count += 1;
            issues.push(json!({
                "severity": "error",
                "category": "nesting_unplaced",
                "message": format!("{} parça seçili plaka ölçülerine sığmadı.", bundle.nesting.unplaced_count),
                "unplaced_count": bundle.nesting.unplaced_count
            }));
        }

        // 5. MEP fixture overlap warnings
        let rcx = design.width * 0.5;
        let rcz = design.depth * 0.5;
        for fx in &design.fixtures {
            if let Some(wall) = design.walls.iter().find(|w| w.id == fx.wall_id) {
                let fbox = wall_fixture_world_box(fx, wall, rcx, rcz);
                for (i, cab) in design.cabinets.iter().enumerate() {
                    if aabbs[i].intersects(&fbox.aabb, 10.0) {
                        // Sink over WaterValve is normal; skip false positive
                        if cab.category == CabinetCategory::Sink
                            && fx.kind == WallFixtureKind::WaterValve
                        {
                            continue;
                        }
                        warning_count += 1;
                        issues.push(json!({
                            "severity": "warning",
                            "category": "fixture_overlap",
                            "message": format!(
                                "Tesisat/açıklık çakışması: '{}' ({}) ile '{}' ({}) kesişiyor.",
                                cab.name, cab.id, fx.name, fx.kind.label()
                            ),
                            "cabinet_ids": [cab.id],
                            "fixture_id": fx.id
                        }));
                    }
                }
            }
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "ready_for_production": error_count == 0,
            "summary": {
                "cabinet_count": design.cabinets.len(),
                "error_count": error_count,
                "warning_count": warning_count,
                "collision_count": collision_count,
                "out_of_bounds_count": out_of_bounds_count,
                "material_issue_count": material_issue_count
            },
            "issues": issues
        }))
    }

    fn tool_export_workshop_files(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let output_dir = req_str(args, "output_dir")?;
        let out_path = Path::new(output_dir);

        let nesting_mode = match opt_str(args, "nesting_mode").map(normalize_token).as_deref() {
            Some("guillotine") => NestingMode::Guillotine,
            _ => NestingMode::MaxRects,
        };
        let post_processor = match opt_str(args, "post_processor")
            .map(normalize_token)
            .as_deref()
        {
            Some("mach3") => 1,
            Some("woodwop") | Some("homag") | Some("mpr") => 2,
            Some("biesse") | Some("bsolid") | Some("cix") => 3,
            Some("scm") | Some("xilog") | Some("xxl") => 4,
            Some("felder") | Some("format4") | Some("tcn") => 5,
            _ => 0,
        };

        let acc = self.db.accounts.iter().find(|a| a.id == prj.account_id);
        let bundle = build_manufacturing_bundle(
            &prj,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
            nesting_mode,
        );
        let cnc_settings = CncSettings {
            post_processor,
            ..CncSettings::default()
        };

        let summary = export_workshop_pack(
            out_path,
            &prj,
            acc,
            &bundle,
            &self.db.settings,
            &self.db.tools,
            &cnc_settings,
        );

        let mut files: Vec<String> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(out_path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    files.push(p.to_string_lossy().replace('\\', "/"));
                } else if p.is_dir() {
                    if let Ok(sub_entries) = std::fs::read_dir(&p) {
                        for sub in sub_entries.flatten() {
                            let sp = sub.path();
                            if sp.is_file() {
                                files.push(sp.to_string_lossy().replace('\\', "/"));
                            }
                        }
                    }
                }
            }
        }
        files.sort();

        if !summary.errors.is_empty() && summary.file_count == 0 {
            return Err(format!(
                "Atölye dosyaları dışa aktarılamadı: {}",
                summary.errors.join("; ")
            ));
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": summary.folder.to_string_lossy().replace('\\', "/"),
            "file_count": summary.file_count,
            "sheet_count": summary.sheet_count,
            "module_drawing_count": summary.module_drawing_count,
            "files": files,
            "errors": summary.errors
        }))
    }

    fn tool_export_module_drawings(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let output_dir = req_str(args, "output_dir")?;
        let out_path = Path::new(output_dir);
        let cabinet_id = opt_str(args, "cabinet_id").map(str::trim).filter(|s| !s.is_empty());

        let fmt_raw = opt_str(args, "format").unwrap_or("all");
        let format_norm = match normalize_token(fmt_raw).as_str() {
            "all" | "hepsi" => "all",
            "svg" => "svg",
            "html" => "html",
            "dxf" => "dxf",
            _ => {
                return Err(format!(
                    "Geçersiz format '{}'. Değerler: all, svg, html, dxf.",
                    fmt_raw
                ));
            }
        };

        std::fs::create_dir_all(out_path)
            .map_err(|e| format!("Çıktı klasörü oluşturulamadı: {}", e))?;

        let selected: Vec<(usize, &CabinetModule)> = if let Some(cid) = cabinet_id {
            let found: Vec<(usize, &CabinetModule)> = prj
                .design
                .cabinets
                .iter()
                .enumerate()
                .filter(|(_, c)| c.id == cid)
                .collect();
            if found.is_empty() {
                return Err(format!("Dolap bulunamadı: '{}'", cid));
            }
            found
        } else {
            prj.design.cabinets.iter().enumerate().collect()
        };

        if selected.is_empty() {
            return Err("Projede imalat resmi üretilecek modül bulunamadı.".to_string());
        }

        let customer_name = self.customer_name_for(&prj.account_id);
        let proj_label = format!("{} — {}", prj.code, prj.title);
        let want_svg = format_norm == "all" || format_norm == "svg";
        let want_dxf = format_norm == "all" || format_norm == "dxf";
        let want_html = format_norm == "all" || format_norm == "html";

        let mut files: Vec<String> = Vec::new();
        let mut modules_meta: Vec<Value> = Vec::new();

        for (idx, cab) in &selected {
            let spec = build_module_drawing_spec(
                cab,
                *idx,
                &prj.design,
                &self.db.materials,
                &proj_label,
                &customer_name,
            );
            let safe_name = sanitize_filename_part(&cab.name, "modul");
            let base = format!("{}_{}", spec.module_code, safe_name);

            if want_svg {
                let p = out_path.join(format!("{}.svg", base));
                let svg = export_module_drawing_svg(&spec, false, true);
                std::fs::write(&p, svg)
                    .map_err(|e| format!("SVG yazılamadı ({}): {}", p.display(), e))?;
                files.push(p.to_string_lossy().replace('\\', "/"));
            }
            if want_dxf {
                let p = out_path.join(format!("{}.dxf", base));
                let dxf = export_module_drawing_dxf(&spec);
                std::fs::write(&p, dxf)
                    .map_err(|e| format!("DXF yazılamadı ({}): {}", p.display(), e))?;
                files.push(p.to_string_lossy().replace('\\', "/"));
            }

            modules_meta.push(json!({
                "cabinet_id": cab.id,
                "module_code": spec.module_code,
                "module_name": spec.module_name,
                "category": format!("{:?}", cab.category),
                "category_label": spec.category_label,
                "dims_text": spec.dims_text,
                "scale_label": spec.scale_label,
                "part_count": spec.parts.len(),
                "hardware_count": spec.hardware.len()
            }));
        }

        if want_html {
            let html = if cabinet_id.is_some() {
                let mut filtered_design = prj.design.clone();
                filtered_design.cabinets = selected.iter().map(|(_, c)| (*c).clone()).collect();
                export_all_module_drawings_html(
                    &filtered_design,
                    &self.db.materials,
                    &proj_label,
                    &customer_name,
                )
            } else {
                export_all_module_drawings_html(
                    &prj.design,
                    &self.db.materials,
                    &proj_label,
                    &customer_name,
                )
            };
            let html_path = out_path.join("imalat_resimleri_tum_moduller.html");
            std::fs::write(&html_path, html)
                .map_err(|e| format!("HTML kitapçık yazılamadı: {}", e))?;
            files.push(html_path.to_string_lossy().replace('\\', "/"));
        }

        files.sort();
        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": out_path.to_string_lossy().replace('\\', "/"),
            "format": format_norm,
            "module_count": modules_meta.len(),
            "file_count": files.len(),
            "files": files,
            "modules": modules_meta
        }))
    }

    fn tool_export_roughin_blueprint(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let output_dir = req_str(args, "output_dir")?;
        let out_path = Path::new(output_dir);

        let fmt_raw = opt_str(args, "format").unwrap_or("all");
        let format_norm = match normalize_token(fmt_raw).as_str() {
            "all" | "hepsi" => "all",
            "pdf" => "pdf",
            "html" => "html",
            _ => {
                return Err(format!(
                    "Geçersiz format '{}'. Değerler: all, pdf, html.",
                    fmt_raw
                ));
            }
        };

        std::fs::create_dir_all(out_path)
            .map_err(|e| format!("Çıktı klasörü oluşturulamadı: {}", e))?;

        let customer_name = self.customer_name_for(&prj.account_id);
        let proj_label = format!("{} — {}", prj.code, prj.title);
        let points = collect_roughin_points(&prj.design);
        let mut files: Vec<String> = Vec::new();

        if format_norm == "all" || format_norm == "pdf" {
            let pdf_bytes = export_roughin_pdf(&prj.design, &proj_label, &customer_name);
            let pdf_path = out_path.join("tesisat_on_hazirlik.pdf");
            std::fs::write(&pdf_path, pdf_bytes)
                .map_err(|e| format!("Tesisat PDF yazılamadı: {}", e))?;
            files.push(pdf_path.to_string_lossy().replace('\\', "/"));
        }
        if format_norm == "all" || format_norm == "html" {
            let html = export_roughin_html(&prj.design, &proj_label, &customer_name);
            let html_path = out_path.join("tesisat_on_hazirlik.html");
            std::fs::write(&html_path, html)
                .map_err(|e| format!("Tesisat HTML yazılamadı: {}", e))?;
            files.push(html_path.to_string_lossy().replace('\\', "/"));
        }

        let pts_json: Vec<Value> = points
            .iter()
            .enumerate()
            .map(|(i, p)| {
                json!({
                    "index": i + 1,
                    "wall_id": p.wall_id,
                    "kind_label": p.kind_label,
                    "x_from_left_mm": p.x_from_left_mm,
                    "y_from_floor_mm": p.y_from_floor_mm,
                    "note": p.note
                })
            })
            .collect();

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": out_path.to_string_lossy().replace('\\', "/"),
            "format": format_norm,
            "point_count": pts_json.len(),
            "file_count": files.len(),
            "files": files,
            "points": pts_json
        }))
    }

    fn tool_capture_viewport_preview(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let output_path = req_str(args, "output_path")?;
        let width = opt_i32(args, "width").unwrap_or(1280).clamp(640, 2560) as u32;
        let height = opt_i32(args, "height").unwrap_or(720).clamp(360, 1600) as u32;

        let out_p = Path::new(output_path);
        if let Some(parent) = out_p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Çıktı klasörü oluşturulamadı: {}", e))?;
            }
        }

        let rgba = render_dual_viewport_preview_rgba(
            &prj,
            &self.db.materials,
            &self.db.hardware,
            width,
            height,
        );
        write_rgba_png(out_p, width, height, &rgba)?;
        let file_size_bytes = std::fs::metadata(out_p).map(|m| m.len()).unwrap_or(0);

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_path": out_p.to_string_lossy().replace('\\', "/"),
            "width": width,
            "height": height,
            "file_size_bytes": file_size_bytes,
            "cabinet_count": prj.design.cabinets.len(),
            "wall_count": prj.design.walls.len(),
            "panels": ["2d_architectural_plan", "3d_isometric_perspective"]
        }))
    }

    fn tool_audit_ergonomics(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let report = audit_room_ergonomics(&prj.design);
        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "lang": current_lang().code(),
            "score": report.score,
            "work_triangle_legs_mm": report.work_triangle_legs_mm,
            "work_triangle_perimeter_mm": report.work_triangle_perimeter_mm,
            "issues": report.issues,
            "passed_checks": report.passed_checks
        }))
    }

    fn tool_import_dxf_room(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let apply = opt_bool(args, "apply").unwrap_or(false);
        let def_h = opt_f32(args, "height_mm").unwrap_or(prj.design.height);
        let def_th = opt_f32(args, "thickness_mm").unwrap_or(150.0);

        let dxf_text = if let Some(content) = opt_str(args, "dxf_content") {
            if !content.trim().is_empty() {
                content.to_string()
            } else {
                return Err("dxf_content boş olamaz.".to_string());
            }
        } else if let Some(path) = opt_str(args, "dxf_path") {
            std::fs::read_to_string(path)
                .map_err(|e| format!("DXF dosyası okunamadı ('{}'): {}", path, e))?
        } else {
            return Err("dxf_path veya dxf_content parametrelerinden biri zorunludur.".to_string());
        };

        let imp = parse_dxf_room_plan(&dxf_text, def_h, def_th)?;
        if apply {
            prj.design.walls = imp.walls.clone();
            prj.design.width = imp.width;
            prj.design.depth = imp.depth;
            prj.sync_active_room();
            prj.updated_at = today_iso();
            self.db.upsert_project(&prj);
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "applied": apply,
            "source_segments": imp.source_segments,
            "wall_count": imp.walls.len(),
            "width_mm": imp.width,
            "depth_mm": imp.depth,
            "walls": imp.walls
        }))
    }

    fn tool_manage_rooms(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let action_raw = req_str(args, "action")?;
        let action = normalize_token(action_raw);
        prj.ensure_rooms_initialized();

        let mut added_room_idx: Option<usize> = None;
        match action.as_str() {
            "list" => {}
            "add" => {
                let shape = match opt_str(args, "shape") {
                    Some(s) => parse_room_shape(s)?,
                    None => RoomShape::L,
                };
                let w = opt_f32(args, "width").unwrap_or(3800.0).clamp(1800.0, 12000.0);
                let d = opt_f32(args, "depth").unwrap_or(3200.0).clamp(1800.0, 12000.0);
                let h = opt_f32(args, "height").unwrap_or(2700.0).clamp(2200.0, 4500.0);
                let default_name = format!("{} {}", tr("Oda", "Room"), prj.rooms.len() + 1);
                let name = opt_str(args, "name")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or(default_name);
                let new_idx = prj.add_room(name, shape, w, d, h);
                added_room_idx = Some(new_idx);
                prj.updated_at = today_iso();
                self.db.upsert_project(&prj);
            }
            "switch" => {
                let target_idx = opt_i32(args, "room_index")
                    .ok_or_else(|| "switch işlemi için 'room_index' zorunludur.".to_string())?;
                if target_idx < 0 || (target_idx as usize) >= prj.rooms.len() {
                    return Err(format!(
                        "Geçersiz room_index '{}'. Geçerli aralık: 0..{}",
                        target_idx,
                        prj.rooms.len().saturating_sub(1)
                    ));
                }
                prj.switch_active_room(target_idx as usize);
                prj.updated_at = today_iso();
                self.db.upsert_project(&prj);
            }
            _ => {
                return Err(format!(
                    "Geçersiz action '{}'. Değerler: list, add, switch.",
                    action_raw
                ));
            }
        }

        let rooms_json: Vec<Value> = prj
            .rooms
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let d = if i == prj.active_room_idx {
                    &prj.design
                } else {
                    &r.design
                };
                json!({
                    "index": i,
                    "id": r.id,
                    "name": r.name,
                    "is_active": i == prj.active_room_idx,
                    "width_mm": d.width,
                    "depth_mm": d.depth,
                    "height_mm": d.height,
                    "wall_count": d.walls.len(),
                    "cabinet_count": d.cabinets.len()
                })
            })
            .collect();

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "action": action,
            "active_room_idx": prj.active_room_idx,
            "added_room_index": added_room_idx,
            "room_count": rooms_json.len(),
            "rooms": rooms_json
        }))
    }

    fn tool_export_web3d_and_gltf(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let output_dir = req_str(args, "output_dir")?;
        let format_raw = opt_str(args, "format").unwrap_or("all");
        let format_norm = normalize_token(format_raw);
        let want_web3d = matches!(format_norm.as_str(), "all" | "web3d" | "html");
        let want_gltf = matches!(format_norm.as_str(), "all" | "gltf" | "3d");
        if !want_web3d && !want_gltf {
            return Err(format!(
                "Geçersiz format '{}'. Değerler: all, web3d, gltf.",
                format_raw
            ));
        }

        let out_path = Path::new(output_dir);
        std::fs::create_dir_all(out_path)
            .map_err(|e| format!("Çıktı klasörü oluşturulamadı: {}", e))?;

        let mut files: Vec<String> = Vec::new();
        let mut web3d_bytes: Option<usize> = None;
        let mut gltf_bytes: Option<usize> = None;

        if want_web3d {
            let bundle = build_manufacturing_bundle(
                &prj,
                &self.db.materials,
                &self.db.bands,
                &self.db.hardware,
                &self.db.settings,
                NestingMode::MaxRects,
            );
            let html = export_interactive_web3d_html(
                &prj,
                &self.db.materials,
                &self.db.hardware,
                &bundle.cost,
            );
            let p = out_path.join("musteri_3d_sunum.html");
            std::fs::write(&p, &html)
                .map_err(|e| format!("Web 3D HTML yazılamadı: {}", e))?;
            web3d_bytes = Some(html.len());
            files.push(p.to_string_lossy().replace('\\', "/"));
        }

        if want_gltf {
            let gltf_str =
                export_room_gltf(&prj.design, &self.db.materials, &self.db.hardware);
            let p = out_path.join("sahne_3d.gltf");
            std::fs::write(&p, &gltf_str)
                .map_err(|e| format!("glTF 2.0 dosyası yazılamadı: {}", e))?;
            gltf_bytes = Some(gltf_str.len());
            files.push(p.to_string_lossy().replace('\\', "/"));
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": out_path.to_string_lossy().replace('\\', "/"),
            "format": format_norm,
            "cabinet_count": prj.design.cabinets.len(),
            "file_count": files.len(),
            "web3d_bytes": web3d_bytes,
            "gltf_bytes": gltf_bytes,
            "files": files
        }))
    }

    fn tool_run_design_copilot(&mut self, args: &Value) -> Result<Value, String> {
        let mut prj = self.resolve_project(opt_str(args, "project_id"))?;
        let command = req_str(args, "command")?;
        let apply = opt_bool(args, "apply").unwrap_or(false);

        let mut draft_design = prj.design.clone();
        let res = execute_copilot_command(command, &mut draft_design, &self.db.materials);
        let persisted = apply && res.modified_design;

        if persisted {
            prj.design = draft_design.clone();
            prj.sync_active_room();
            let bundle = build_manufacturing_bundle(
                &prj,
                &self.db.materials,
                &self.db.bands,
                &self.db.hardware,
                &self.db.settings,
                NestingMode::MaxRects,
            );
            prj.grand_total = bundle.cost.grand_total;
            prj.updated_at = today_iso();
            self.db.upsert_project(&prj);
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "command": command,
            "handled": res.handled,
            "modified_design": res.modified_design,
            "applied": persisted,
            "summary": res.summary,
            "actions": res.actions,
            "wall_count": draft_design.walls.len(),
            "cabinet_count": draft_design.cabinets.len()
        }))
    }

    fn tool_export_fcad_and_ifc(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let out_dir_str = req_str(args, "output_dir")?;
        let fmt = opt_str(args, "format")
            .unwrap_or("all")
            .trim()
            .to_ascii_lowercase();
        let valid_formats = ["all", "fcad", "ifc", "field_pack", "accounting"];
        if !valid_formats.contains(&fmt.as_str()) {
            return Err(format!(
                "Invalid format '{}'. Expected one of: all, fcad, ifc, field_pack, accounting",
                fmt
            ));
        }

        let out_dir = Path::new(out_dir_str);
        std::fs::create_dir_all(out_dir)
            .map_err(|e| format!("Failed creating output_dir '{}': {}", out_dir_str, e))?;

        let slug = sanitize_filename_part(&prj.code, "project").to_ascii_lowercase();
        let mut files: Vec<String> = Vec::new();
        let mut fcad_bytes: usize = 0;
        let mut ifc_bytes: usize = 0;
        let mut field_pack_bytes: usize = 0;
        let mut accounting_bytes: usize = 0;

        if fmt == "all" || fmt == "fcad" {
            let archive = FcadArchive {
                format_version: 1,
                furnicad_version: MCP_SERVER_VERSION.to_string(),
                exported_at: chrono::Utc::now().to_rfc3339(),
                project: prj.clone(),
                materials: self.db.materials.clone(),
                hardware: self.db.hardware.clone(),
                user_templates: self.db.user_templates.clone(),
            };
            let bytes = export_fcad_bytes(&archive)?;
            fcad_bytes = bytes.len();
            let p = out_dir.join(format!("{}.fcad", slug));
            std::fs::write(&p, bytes).map_err(|e| format!("Failed writing .fcad: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }

        if fmt == "all" || fmt == "ifc" {
            let ifc = export_room_ifc(&prj);
            ifc_bytes = ifc.len();
            let p = out_dir.join(format!("{}.ifc", slug));
            std::fs::write(&p, ifc).map_err(|e| format!("Failed writing .ifc: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }

        if fmt == "all" || fmt == "field_pack" {
            let html =
                build_installer_field_pack_html(&prj, &self.db.materials, &self.db.hardware);
            field_pack_bytes = html.len();
            let p = out_dir.join(format!("{}_saha_paketi.html", slug));
            std::fs::write(&p, html)
                .map_err(|e| format!("Failed writing installer field pack HTML: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }

        if fmt == "all" || fmt == "accounting" {
            let bundle = build_manufacturing_bundle(
                &prj,
                &self.db.materials,
                &self.db.bands,
                &self.db.hardware,
                &self.db.settings,
                NestingMode::MaxRects,
            );
            let ubl = export_accounting_ubl_json(&prj, &bundle.cost, &self.db.settings);
            accounting_bytes = ubl.len();
            let p = out_dir.join(format!("{}_muhasebe_ubl.json", slug));
            std::fs::write(&p, ubl)
                .map_err(|e| format!("Failed writing accounting UBL JSON: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": out_dir_str,
            "format": fmt,
            "file_count": files.len(),
            "files": files,
            "fcad_bytes": fcad_bytes,
            "ifc_bytes": ifc_bytes,
            "field_pack_bytes": field_pack_bytes,
            "accounting_bytes": accounting_bytes
        }))
    }

    fn tool_run_batch_nesting(&self, args: &Value) -> Result<Value, String> {
        let selected_projects: Vec<&ProjectRecord> =
            if let Some(arr) = args.get("project_ids").and_then(|v| v.as_array()) {
                let ids: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                if ids.is_empty() {
                    self.db.projects.iter().collect()
                } else {
                    let mut out = Vec::new();
                    for raw_id in ids {
                        let trimmed = raw_id.trim();
                        if let Some(p) = self
                            .db
                            .projects
                            .iter()
                            .find(|p| p.id == trimmed || p.code.eq_ignore_ascii_case(trimmed))
                        {
                            out.push(p);
                        } else {
                            return Err(format!("Project not found in project_ids: '{}'", trimmed));
                        }
                    }
                    out
                }
            } else {
                self.db.projects.iter().collect()
            };

        if selected_projects.is_empty() {
            return Err("No projects available for batch nesting.".to_string());
        }

        let avail_offcuts: Vec<OffcutItem> = self
            .db
            .offcuts
            .iter()
            .filter(|o| !o.used)
            .cloned()
            .collect();
        let (summary, res) = run_batch_nesting(
            &selected_projects,
            &self.db.materials,
            &self.db.hardware,
            self.db.settings.default_saw_kerf,
            self.db.settings.default_trim_margin,
            NestingMode::MaxRects,
            &avail_offcuts,
        );

        let project_codes: Vec<String> = selected_projects.iter().map(|p| p.code.clone()).collect();
        let sheets: Vec<Value> = res
            .sheets
            .iter()
            .map(|s| {
                json!({
                    "sheet_index": s.sheet_index,
                    "material_name": s.material_name,
                    "thickness_mm": s.thickness,
                    "part_count": s.placements.len(),
                    "utilization_pct": s.utilization_pct,
                    "waste_pct": s.waste_pct,
                    "is_offcut_sheet": s.is_offcut_sheet
                })
            })
            .collect();

        Ok(json!({
            "project_count": summary.project_count,
            "project_codes": project_codes,
            "total_parts": summary.total_parts,
            "individual_sheets_total": summary.individual_sheets_total,
            "batched_sheets_total": summary.batched_sheets_total,
            "sheets_saved": summary.sheets_saved,
            "avg_utilization_pct": summary.avg_utilization_pct,
            "avg_waste_pct": res.avg_waste_pct,
            "unplaced_count": res.unplaced_count,
            "sheets": sheets
        }))
    }

    fn tool_simulate_cnc_dry_run(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let mut clamp_zones: Vec<(f32, f32, f32, f32)> = Vec::new();
        if let Some(arr) = args.get("clamp_zones").and_then(|v| v.as_array()) {
            for (idx, item) in arr.iter().enumerate() {
                let nums = item.as_array().ok_or_else(|| {
                    format!(
                        "clamp_zones[{}] must be a 4-number array [x, y, w, h]",
                        idx
                    )
                })?;
                if nums.len() != 4 {
                    return Err(format!(
                        "clamp_zones[{}] must contain exactly 4 numbers [x, y, w, h]",
                        idx
                    ));
                }
                let vals: Vec<f32> = nums
                    .iter()
                    .map(|n| n.as_f64().map(|f| f as f32))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| format!("clamp_zones[{}] contains non-numeric values", idx))?;
                clamp_zones.push((vals[0], vals[1], vals[2], vals[3]));
            }
        }

        let bundle = build_manufacturing_bundle(
            &prj,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
            NestingMode::MaxRects,
        );
        let cnc_cfg = CncSettings::default();

        let mut all_safe = true;
        let mut total_ops = 0usize;
        let mut total_feed = 0.0_f32;
        let mut total_rapid = 0.0_f32;
        let mut total_minutes = 0.0_f32;
        let mut total_issues = 0usize;
        let mut sheets_json = Vec::with_capacity(bundle.nesting.sheets.len());

        for sh in &bundle.nesting.sheets {
            let rep = simulate_sheet_cnc_dry_run(sh, &cnc_cfg, &clamp_zones);
            all_safe &= rep.safe_to_cut;
            total_ops += rep.total_ops;
            total_feed += rep.feed_distance_mm;
            total_rapid += rep.rapid_distance_mm;
            total_minutes += rep.est_cycle_minutes;
            total_issues += rep.issues.len();
            sheets_json.push(json!({
                "sheet_index": sh.sheet_index,
                "material_name": sh.material_name,
                "thickness_mm": sh.thickness,
                "safe_to_cut": rep.safe_to_cut,
                "total_ops": rep.total_ops,
                "feed_distance_mm": (rep.feed_distance_mm * 10.0).round() / 10.0,
                "rapid_distance_mm": (rep.rapid_distance_mm * 10.0).round() / 10.0,
                "est_cycle_minutes": (rep.est_cycle_minutes * 100.0).round() / 100.0,
                "issues": rep.issues
            }));
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "sheet_count": bundle.nesting.sheets.len(),
            "clamp_zone_count": clamp_zones.len(),
            "all_safe_to_cut": all_safe,
            "total_ops": total_ops,
            "total_feed_distance_mm": (total_feed * 10.0).round() / 10.0,
            "total_rapid_distance_mm": (total_rapid * 10.0).round() / 10.0,
            "total_est_cycle_minutes": (total_minutes * 100.0).round() / 100.0,
            "total_issues": total_issues,
            "sheets": sheets_json
        }))
    }

    fn tool_render_raytrace_studio(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let out_path_str = req_str(args, "output_path")?;
        let width = args
            .get("width")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32)
            .unwrap_or(800)
            .clamp(16, 2048);
        let height = args
            .get("height")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32)
            .unwrap_or(480)
            .clamp(16, 2048);
        let samples = args
            .get("samples")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32)
            .unwrap_or(2)
            .clamp(1, 16);

        let png_bytes = render_studio_raytrace_png(
            &prj.design,
            &self.db.materials,
            &self.db.hardware,
            width,
            height,
            samples,
        )?;
        let out_path = Path::new(out_path_str);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating output directory: {}", e))?;
            }
        }
        std::fs::write(out_path, &png_bytes)
            .map_err(|e| format!("Failed writing raytrace PNG '{}': {}", out_path_str, e))?;

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_path": out_path_str,
            "width": width,
            "height": height,
            "samples": samples,
            "bytes_written": png_bytes.len(),
            "cabinet_count": prj.design.cabinets.len(),
            "wall_count": prj.design.walls.len()
        }))
    }

    fn tool_export_ar_vr_walkthrough(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let out_dir_str = req_str(args, "output_dir")?;
        let format = opt_str(args, "format").unwrap_or("all").to_ascii_lowercase();
        let valid_fmt = matches!(format.as_str(), "all" | "usdz" | "usda" | "vr_html");
        if !valid_fmt {
            return Err(format!(
                "Geçersiz format '{}'. Desteklenen değerler: all, usdz, usda, vr_html.",
                format
            ));
        }

        let out_dir = Path::new(out_dir_str);
        std::fs::create_dir_all(out_dir)
            .map_err(|e| format!("Çıktı klasörü oluşturulamadı '{}': {}", out_dir_str, e))?;

        let code_slug = sanitize_filename_part(&prj.code, "project").to_lowercase();
        let mut files: Vec<String> = Vec::new();
        let mut usdz_bytes = 0usize;
        let mut usda_bytes = 0usize;
        let mut vr_html_bytes = 0usize;

        if format == "all" || format == "usdz" {
            let p = out_dir.join(format!("{}_ar.usdz", code_slug));
            let bytes = export_room_usdz_bytes(&prj.design, &self.db.materials, &self.db.hardware);
            usdz_bytes = bytes.len();
            std::fs::write(&p, &bytes)
                .map_err(|e| format!("USDZ yazılamadı: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }
        if format == "all" || format == "usda" {
            let p = out_dir.join(format!("{}_ar.usda", code_slug));
            let txt = export_room_usda(&prj.design, &self.db.materials, &self.db.hardware);
            usda_bytes = txt.len();
            std::fs::write(&p, &txt)
                .map_err(|e| format!("USDA yazılamadı: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }
        if format == "all" || format == "vr_html" {
            let p = out_dir.join("vr_gezinti.html");
            let html = export_vr_walkthrough_html(&prj, &self.db.materials, &self.db.hardware);
            vr_html_bytes = html.len();
            std::fs::write(&p, &html)
                .map_err(|e| format!("VR HTML yazılamadı: {}", e))?;
            files.push(p.to_string_lossy().to_string());
        }

        Ok(json!({
            "project_id": prj.id,
            "project_code": prj.code,
            "output_dir": out_dir_str,
            "format": format,
            "file_count": files.len(),
            "files": files,
            "usdz_bytes": usdz_bytes,
            "usda_bytes": usda_bytes,
            "vr_html_bytes": vr_html_bytes
        }))
    }

    fn tool_community_library_hub(&mut self, args: &Value) -> Result<Value, String> {
        let action = req_str(args, "action")?.trim().to_ascii_lowercase();
        let packs = load_builtin_community_packs();

        match action.as_str() {
            "list" => {
                let list: Vec<Value> = packs
                    .iter()
                    .map(|p| {
                        json!({
                            "id": p.id,
                            "name": p.name,
                            "manufacturer": p.manufacturer,
                            "category": p.category,
                            "version": p.version,
                            "description": p.description,
                            "material_count": p.materials.len(),
                            "template_count": p.templates.len(),
                            "hardware_count": p.hardware.len()
                        })
                    })
                    .collect();
                Ok(json!({
                    "action": "list",
                    "pack_count": list.len(),
                    "packs": list
                }))
            }
            "install_pack" => {
                let pack_id = req_str(args, "pack_id")?.trim();
                let pack = packs
                    .iter()
                    .find(|p| p.id.eq_ignore_ascii_case(pack_id))
                    .ok_or_else(|| {
                        let ids: Vec<&str> = packs.iter().map(|p| p.id.as_str()).collect();
                        format!(
                            "Topluluk paketi bulunamadı: '{}'. Mevcut paketler: {}",
                            pack_id,
                            ids.join(", ")
                        )
                    })?;
                let (materials_added, templates_added) = install_pack_into_db(pack, &mut self.db);
                Ok(json!({
                    "action": "install_pack",
                    "installed": true,
                    "pack_id": pack.id,
                    "pack_name": pack.name,
                    "manufacturer": pack.manufacturer,
                    "materials_added": materials_added,
                    "templates_added": templates_added,
                    "hardware_in_pack": pack.hardware.len(),
                    "db_material_count": self.db.materials.len(),
                    "db_template_count": self.db.user_templates.len(),
                    "db_hardware_count": self.db.hardware.len()
                }))
            }
            other => Err(format!(
                "Geçersiz action '{}'. Desteklenen değerler: list, install_pack.",
                other
            )),
        }
    }

    fn tool_analyze_single_module(&self, args: &Value) -> Result<Value, String> {
        let prj = self.resolve_project(opt_str(args, "project_id"))?;
        let cab_id = req_str(args, "cabinet_id")?.trim();
        let cab = prj
            .design
            .cabinets
            .iter()
            .find(|c| c.id == cab_id)
            .ok_or_else(|| {
                if is_en() {
                    format!("Cabinet not found: '{}'", cab_id)
                } else {
                    format!("Dolap bulunamadı: '{}'", cab_id)
                }
            })?;
        let report = analyze_single_module(
            cab,
            &prj.design,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
        );
        serde_json::to_value(&report)
            .map_err(|e| format!("ModuleAnalysisReport serialization error: {}", e))
    }
}

/// Runs the blocking MCP JSON-RPC 2.0 server loop over `stdin` -> `stdout`.
/// All diagnostic messages are strictly written to `stderr`.
pub fn run_stdio_server(db_path: &str) -> Result<(), String> {
    eprintln!(
        "[furnicad-mcp] v{} başlatılıyor (db={})",
        MCP_SERVER_VERSION, db_path
    );
    let mut server = McpServer::open(db_path)?;
    eprintln!(
        "[furnicad-mcp] hazır: {} proje, {} malzeme, {} araç.",
        server.db.projects.len(),
        server.db.materials.len(),
        tool_catalog_summary().len()
    );

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out_lock = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(e) => {
                eprintln!("[furnicad-mcp] stdin okuma hatası: {}", e);
                break;
            }
        };
        if let Some(resp) = server.handle_line(&line) {
            if let Err(e) = writeln!(out_lock, "{}", resp) {
                return Err(format!("stdout yazma hatası: {}", e));
            }
            if let Err(e) = out_lock.flush() {
                return Err(format!("stdout flush hatası: {}", e));
            }
        }
    }

    eprintln!("[furnicad-mcp] stdin kapandı, sunucu sonlandırılıyor.");
    Ok(())
}

// ============================================================
// Auto-placement helper for `add_cabinet`
// ============================================================

fn auto_place_cabinet(
    cab: &mut CabinetModule,
    design: &RoomDesign,
    preferred_wall_id: Option<&str>,
    preserve_corner_angle: bool,
) -> PlacementResolution {
    if cab.category.is_l_corner() {
        if let Some(corner) = find_available_corner(design, cab.category.is_wall_hung()) {
            cab.x = corner.inner_pt.x.round();
            cab.z = corner.inner_pt.y.round();
            cab.rotation_y = corner.corner_rotation_y;
            if !preserve_corner_angle {
                cab.corner_angle_deg = corner.angle_deg;
            }
            let res = resolve_cabinet_placement(cab, design, 180.0);
            cab.x = res.x;
            cab.y = res.y;
            cab.z = res.z;
            cab.rotation_y = res.rotation_y;
            if !preserve_corner_angle {
                if let Some(ang) = res.snapped_corner_angle_deg {
                    cab.corner_angle_deg = ang;
                }
            }
            return res;
        }
    }

    if cab.category == CabinetCategory::Island {
        cab.x = ((design.width - cab.width) * 0.5).max(100.0).round();
        cab.z = ((design.depth - cab.depth) * 0.5).max(100.0).round();
        let res = resolve_cabinet_placement(cab, design, 180.0);
        cab.x = res.x;
        cab.y = res.y;
        cab.z = res.z;
        cab.rotation_y = res.rotation_y;
        return res;
    }

    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    let corners = detect_wall_corners(design);

    let mut ordered_walls: Vec<&RoomWall> = Vec::new();
    if let Some(wid) = preferred_wall_id {
        if let Some(w) = design.walls.iter().find(|w| w.id == wid) {
            ordered_walls.push(w);
        }
    }
    for w in &design.walls {
        if !ordered_walls.iter().any(|ew| ew.id == w.id) {
            ordered_walls.push(w);
        }
    }

    let existing_aabbs: Vec<crate::core::room_engine::Aabb3D> =
        design.cabinets.iter().map(cabinet_world_aabb).collect();

    for wall in &ordered_walls {
        let info = wall_geom_info(wall, rcx, rcz);
        let (t_min, t_max) = wall_inner_span(wall, &info, &corners);
        if t_max - t_min + 1.0 < cab.width {
            continue;
        }
        let max_t = (t_max - cab.width).max(t_min);
        let mut t = t_min;
        while t <= max_t + 1.0 {
            let eff_t = t.min(max_t);
            let mut probe = cab.clone();
            probe.x = (info.cab_origin_x + info.cab_tx * eff_t + info.nx * (wall.thickness * 0.5))
                .round();
            probe.z = (info.cab_origin_y + info.cab_ty * eff_t + info.ny * (wall.thickness * 0.5))
                .round();
            probe.rotation_y = info.rotation_y_deg;
            let pbb = cabinet_world_aabb(&probe);
            let overlaps = existing_aabbs.iter().any(|eb| pbb.intersects(eb, 2.0));
            if !overlaps {
                cab.x = probe.x;
                cab.z = probe.z;
                cab.rotation_y = probe.rotation_y;
                let res = resolve_cabinet_placement(cab, design, 180.0);
                cab.x = res.x;
                cab.y = res.y;
                cab.z = res.z;
                cab.rotation_y = res.rotation_y;
                return res;
            }
            t += 100.0;
        }
    }

    if let Some(wall) = ordered_walls.first() {
        let info = wall_geom_info(wall, rcx, rcz);
        let (t_min, _) = wall_inner_span(wall, &info, &corners);
        cab.x =
            (info.cab_origin_x + info.cab_tx * t_min + info.nx * (wall.thickness * 0.5)).round();
        cab.z =
            (info.cab_origin_y + info.cab_ty * t_min + info.ny * (wall.thickness * 0.5)).round();
        cab.rotation_y = info.rotation_y_deg;
    }
    let res = resolve_cabinet_placement(cab, design, 180.0);
    cab.x = res.x;
    cab.y = res.y;
    cab.z = res.z;
    cab.rotation_y = res.rotation_y;
    res
}

// ============================================================
// JSON Helpers & Flexible Enum Parsers
// ============================================================

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    })
}

fn jsonrpc_error(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut err = json!({
        "code": code,
        "message": message
    });
    if let Some(d) = data {
        err["data"] = d;
    }
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": err
    })
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(|v| v.as_str())
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    opt_str(args, key)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Zorunlu parametre eksik: '{}'", key))
}

fn opt_f32(args: &Value, key: &str) -> Option<f32> {
    args.get(key).and_then(|v| v.as_f64()).map(|v| v as f32)
}

fn opt_i32(args: &Value, key: &str) -> Option<i32> {
    args.get(key).and_then(|v| v.as_i64()).map(|v| v as i32)
}

fn opt_bool(args: &Value, key: &str) -> Option<bool> {
    args.get(key).and_then(|v| v.as_bool())
}

fn normalize_token(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'Ç' | 'ç' => 'c',
            'Ğ' | 'ğ' => 'g',
            'İ' | 'I' | 'ı' => 'i',
            'Ö' | 'ö' => 'o',
            'Ş' | 'ş' => 's',
            'Ü' | 'ü' => 'u',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

fn cabinet_summary_json(c: &CabinetModule) -> Value {
    json!({
        "id": c.id,
        "name": c.name,
        "category": format!("{:?}", c.category),
        "category_label": c.category.label(),
        "dimensions_mm": {
            "width": c.width,
            "height": c.height,
            "depth": c.depth
        },
        "position_mm": {
            "x": c.x,
            "y": c.y,
            "z": c.z,
            "rotation_y": c.rotation_y
        },
        "shelf_count": c.shelf_count,
        "door_count": c.door_count,
        "drawer_count": c.drawer_count,
        "shelf_mode": format!("{:?}", c.shelf_mode),
        "left_end_panel": format!("{:?}", c.left_end_panel),
        "right_end_panel": format!("{:?}", c.right_end_panel),
        "base_support": format!("{:?}", c.base_support),
        "leg_style": format!("{:?}", c.leg_style),
        "crown_mode": format!("{:?}", c.crown_mode),
        "crown_height_mm": c.crown_height_mm,
        "light_rail_mode": format!("{:?}", c.light_rail_mode),
        "hood_config": c.hood_config,
        "corner_angle_deg": c.corner_angle_deg,
        "corner_diagonal_front": c.corner_diagonal_front,
        "corner_width_b": c.corner_width_b,
        "corner_depth_b": c.corner_depth_b,
        "hardware_brand": format!("{:?}", c.hardware_brand),
        "led_channel_enabled": c.led_channel_enabled,
        "materials": {
            "body_material_id": c.body_material_id,
            "front_material_id": c.front_material_id,
            "back_material_id": c.back_material_id,
            "edge_band_id": c.edge_band_id
        }
    })
}

fn parse_cabinet_category(raw: &str) -> Result<CabinetCategory, String> {
    let norm = normalize_token(raw);
    for cat in CabinetCategory::ALL {
        if normalize_token(&format!("{:?}", cat)) == norm {
            return Ok(cat);
        }
    }
    Err(format!(
        "Geçersiz dolap kategorisi '{}'. Örnek geçerli değerler: Base, Sink, Hob, Drawer, Wall, Hood, Tall, OvenTall, Fridge, Wardrobe, HingedWardrobe.",
        raw
    ))
}

fn parse_base_support(raw: &str) -> Result<BaseSupportMode, String> {
    match normalize_token(raw).as_str() {
        "continuousplinth" | "birlesikbaza" => Ok(BaseSupportMode::ContinuousPlinth),
        "plinthboard" | "tekilbaza" | "plinth" => Ok(BaseSupportMode::PlinthBoard),
        "visiblelegs" | "legs" | "gorunurayak" => Ok(BaseSupportMode::VisibleLegs),
        "none" | "yok" => Ok(BaseSupportMode::None),
        _ => Err(format!(
            "Geçersiz base_support '{}'. Değerler: ContinuousPlinth, PlinthBoard, VisibleLegs, None.",
            raw
        )),
    }
}

fn parse_leg_style(raw: &str) -> Result<LegStyle, String> {
    match normalize_token(raw).as_str() {
        "chromeround" | "chrome" => Ok(LegStyle::ChromeRound),
        "matteblacksquare" | "black" | "matteblack" => Ok(LegStyle::MatteBlackSquare),
        "woodtapered" | "wood" => Ok(LegStyle::WoodTapered),
        "brushedbrass" | "brass" => Ok(LegStyle::BrushedBrass),
        _ => Err(format!(
            "Geçersiz leg_style '{}'. Değerler: ChromeRound, MatteBlackSquare, WoodTapered, BrushedBrass.",
            raw
        )),
    }
}

fn parse_trim_join_mode(raw: &str) -> Result<TrimJoinMode, String> {
    match normalize_token(raw).as_str() {
        "none" | "yok" => Ok(TrimJoinMode::None),
        "permodule" | "tekil" => Ok(TrimJoinMode::PerModule),
        "joinedrun" | "joined" | "birlesik" => Ok(TrimJoinMode::JoinedRun),
        _ => Err(format!(
            "Geçersiz trim modu '{}'. Değerler: None, PerModule, JoinedRun.",
            raw
        )),
    }
}

fn parse_hood_style(raw: &str) -> Result<HoodStyle, String> {
    match normalize_token(raw).as_str() {
        "builtincabinet" | "builtin" => Ok(HoodStyle::BuiltInCabinet),
        "frontwoodfascia" | "fascia" => Ok(HoodStyle::FrontWoodFascia),
        "chimneyexposed" | "chimney" => Ok(HoodStyle::ChimneyExposed),
        "slopedglass" | "sloped" => Ok(HoodStyle::SlopedGlass),
        _ => Err(format!(
            "Geçersiz hood_style '{}'. Değerler: BuiltInCabinet, FrontWoodFascia, ChimneyExposed, SlopedGlass.",
            raw
        )),
    }
}

fn parse_shelf_mode(raw: &str) -> Result<ShelfMaterialMode, String> {
    match normalize_token(raw).as_str() {
        "body" | "govde" => Ok(ShelfMaterialMode::Body),
        "front" | "kapak" => Ok(ShelfMaterialMode::Front),
        "clearglass" | "glass" => Ok(ShelfMaterialMode::ClearGlass),
        "smokedglass" | "fume" => Ok(ShelfMaterialMode::SmokedGlass),
        "custom" | "ozel" => Ok(ShelfMaterialMode::Custom),
        _ => Err(format!(
            "Geçersiz shelf_mode '{}'. Değerler: Body, Front, ClearGlass, SmokedGlass, Custom.",
            raw
        )),
    }
}

fn parse_end_panel_mode(raw: &str) -> Result<EndPanelMode, String> {
    match normalize_token(raw).as_str() {
        "none" | "yok" => Ok(EndPanelMode::None),
        "frontmatch" => Ok(EndPanelMode::FrontMatch),
        "fulltofloor" => Ok(EndPanelMode::FullToFloor),
        "shakermatch" => Ok(EndPanelMode::ShakerMatch),
        "glassside" => Ok(EndPanelMode::GlassSide),
        _ => Err(format!(
            "Geçersiz yan kapama modu '{}'. Değerler: None, FrontMatch, FullToFloor, ShakerMatch, GlassSide.",
            raw
        )),
    }
}

fn parse_wardrobe_door_mode(raw: &str) -> Result<WardrobeDoorMode, String> {
    match normalize_token(raw).as_str() {
        "hinged" | "menteseli" => Ok(WardrobeDoorMode::Hinged),
        "sliding" | "surgulu" | "raydolap" => Ok(WardrobeDoorMode::Sliding),
        "open" | "opendressing" | "acik" => Ok(WardrobeDoorMode::OpenDressing),
        _ => Err(format!(
            "Geçersiz wardrobe_door_mode '{}'. Değerler: hinged, sliding, open.",
            raw
        )),
    }
}

fn parse_hardware_brand(raw: &str) -> Result<HardwareBrand, String> {
    match normalize_token(raw).as_str() {
        "generic" | "standart" | "standard" | "genel" => Ok(HardwareBrand::Generic),
        "blum" => Ok(HardwareBrand::Blum),
        "hettich" => Ok(HardwareBrand::Hettich),
        "samet" => Ok(HardwareBrand::Samet),
        "grass" => Ok(HardwareBrand::Grass),
        _ => Err(format!(
            "Geçersiz hardware_brand '{}'. Değerler: Generic, Blum, Hettich, Samet, Grass.",
            raw
        )),
    }
}

fn parse_room_shape(raw: &str) -> Result<RoomShape, String> {
    match normalize_token(raw).as_str() {
        "i" | "straight" | "duz" => Ok(RoomShape::I),
        "l" => Ok(RoomShape::L),
        "u" => Ok(RoomShape::U),
        "angled" | "45" | "acili" | "kose" => Ok(RoomShape::Angled),
        _ => Err(format!(
            "Geçersiz oda şekli '{}'. Değerler: I, L, U, Angled.",
            raw
        )),
    }
}

// ============================================================
// Pure-Rust Software Rasterizer for `capture_viewport_preview`
// (Dual-Panel 2D Architectural Plan + 3D Isometric Perspective)
// ============================================================

struct PixelCanvas {
    w: usize,
    h: usize,
    rgba: Vec<u8>,
}

impl PixelCanvas {
    fn new(w: u32, h: u32, bg: [u8; 4]) -> Self {
        let wu = w as usize;
        let hu = h as usize;
        let mut rgba = vec![0u8; wu * hu * 4];
        for px in rgba.chunks_exact_mut(4) {
            px.copy_from_slice(&bg);
        }
        Self { w: wu, h: hu, rgba }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, col: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || col[3] == 0 {
            return;
        }
        let idx = (y as usize * self.w + x as usize) * 4;
        if col[3] == 255 {
            self.rgba[idx] = col[0];
            self.rgba[idx + 1] = col[1];
            self.rgba[idx + 2] = col[2];
            self.rgba[idx + 3] = 255;
        } else {
            let a = col[3] as u32;
            let inv = 255 - a;
            self.rgba[idx] = ((col[0] as u32 * a + self.rgba[idx] as u32 * inv) / 255) as u8;
            self.rgba[idx + 1] =
                ((col[1] as u32 * a + self.rgba[idx + 1] as u32 * inv) / 255) as u8;
            self.rgba[idx + 2] =
                ((col[2] as u32 * a + self.rgba[idx + 2] as u32 * inv) / 255) as u8;
            self.rgba[idx + 3] = 255;
        }
    }

    fn fill_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, col: [u8; 4]) {
        let sx = x0.max(0);
        let sy = y0.max(0);
        let ex = (x0 + w).min(self.w as i32);
        let ey = (y0 + h).min(self.h as i32);
        for y in sy..ey {
            for x in sx..ex {
                self.blend_px(x, y, col);
            }
        }
    }

    fn stroke_rect(&mut self, x0: i32, y0: i32, w: i32, h: i32, col: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x1 = x0 + w - 1;
        let y1 = y0 + h - 1;
        self.draw_line(x0 as f32, y0 as f32, x1 as f32, y0 as f32, col, 1);
        self.draw_line(x1 as f32, y0 as f32, x1 as f32, y1 as f32, col, 1);
        self.draw_line(x1 as f32, y1 as f32, x0 as f32, y1 as f32, col, 1);
        self.draw_line(x0 as f32, y1 as f32, x0 as f32, y0 as f32, col, 1);
    }

    fn draw_line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, col: [u8; 4], thickness: i32) {
        let mut ix0 = x0.round() as i32;
        let mut iy0 = y0.round() as i32;
        let ix1 = x1.round() as i32;
        let iy1 = y1.round() as i32;
        let dx = (ix1 - ix0).abs();
        let dy = -(iy1 - iy0).abs();
        let sx = if ix0 < ix1 { 1 } else { -1 };
        let sy = if iy0 < iy1 { 1 } else { -1 };
        let mut err = dx + dy;
        let r = (thickness - 1).max(0) / 2;
        loop {
            if r == 0 {
                self.blend_px(ix0, iy0, col);
            } else {
                for oy in -r..=r {
                    for ox in -r..=r {
                        self.blend_px(ix0 + ox, iy0 + oy, col);
                    }
                }
            }
            if ix0 == ix1 && iy0 == iy1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                ix0 += sx;
            }
            if e2 <= dx {
                err += dx;
                iy0 += sy;
            }
        }
    }

    fn draw_circle_outline(&mut self, cx: f32, cy: f32, radius: f32, col: [u8; 4]) {
        let steps = ((radius * 6.0).ceil() as i32).clamp(12, 48);
        for i in 0..steps {
            let a0 = (i as f32 / steps as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / steps as f32) * std::f32::consts::TAU;
            self.draw_line(
                cx + radius * a0.cos(),
                cy + radius * a0.sin(),
                cx + radius * a1.cos(),
                cy + radius * a1.sin(),
                col,
                1,
            );
        }
    }

    fn fill_polygon(&mut self, pts: &[(f32, f32)], col: [u8; 4], clip: (i32, i32, i32, i32)) {
        if pts.len() < 3 || col[3] == 0 {
            return;
        }
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for &(_, y) in pts {
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let sy = (min_y.floor() as i32).max(clip.1).max(0);
        let ey = (max_y.ceil() as i32).min(clip.3).min(self.h as i32 - 1);
        let n = pts.len();
        let mut xs: Vec<f32> = Vec::with_capacity(n);

        for y in sy..=ey {
            let fy = y as f32 + 0.5;
            xs.clear();
            for i in 0..n {
                let (x1, y1) = pts[i];
                let (x2, y2) = pts[(i + 1) % n];
                if (y1 <= fy && y2 > fy) || (y2 <= fy && y1 > fy) {
                    let t = (fy - y1) / (y2 - y1);
                    xs.push(x1 + t * (x2 - x1));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let x_start = (pair[0].ceil() as i32).max(clip.0).max(0);
                let x_end = (pair[1].floor() as i32).min(clip.2).min(self.w as i32 - 1);
                for x in x_start..=x_end {
                    self.blend_px(x, y, col);
                }
            }
        }
    }

    fn stroke_polygon(&mut self, pts: &[(f32, f32)], col: [u8; 4], thickness: i32) {
        let n = pts.len();
        if n < 2 {
            return;
        }
        for i in 0..n {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            self.draw_line(a.0, a.1, b.0, b.1, col, thickness);
        }
    }

    fn draw_line_z(
        &mut self,
        zbuf: &[f32],
        p0: (f32, f32, f32),
        p1: (f32, f32, f32),
        col: [u8; 4],
        z_bias: f32,
        clip: (i32, i32, i32, i32),
    ) {
        let dx = p1.0 - p0.0;
        let dy = p1.1 - p0.1;
        let steps = dx.abs().max(dy.abs()).ceil() as i32;
        if steps <= 0 {
            let ix = p0.0.round() as i32;
            let iy = p0.1.round() as i32;
            if ix >= clip.0 && ix <= clip.2 && iy >= clip.1 && iy <= clip.3 {
                let idx = iy as usize * self.w + ix as usize;
                if p0.2 - z_bias <= zbuf[idx] {
                    self.blend_px(ix, iy, col);
                }
            }
            return;
        }
        let inv = 1.0 / steps as f32;
        for s in 0..=steps {
            let t = s as f32 * inv;
            let ix = (p0.0 + dx * t).round() as i32;
            let iy = (p0.1 + dy * t).round() as i32;
            if ix < clip.0 || ix > clip.2 || iy < clip.1 || iy > clip.3 {
                continue;
            }
            let z = p0.2 + (p1.2 - p0.2) * t;
            let idx = iy as usize * self.w + ix as usize;
            if z - z_bias <= zbuf[idx] {
                self.blend_px(ix, iy, col);
            }
        }
    }

    fn fill_triangle_z(
        &mut self,
        zbuf: &mut [f32],
        v0: (f32, f32, f32),
        v1: (f32, f32, f32),
        v2: (f32, f32, f32),
        col: [u8; 4],
        write_z: bool,
        clip: (i32, i32, i32, i32),
    ) {
        let area = (v1.0 - v0.0) * (v2.1 - v0.1) - (v1.1 - v0.1) * (v2.0 - v0.0);
        if area.abs() < 1e-4 {
            return;
        }
        let (a, b, c, inv_area) = if area > 0.0 {
            (v0, v1, v2, 1.0 / area)
        } else {
            (v0, v2, v1, -1.0 / area)
        };
        let min_x = a.0.min(b.0).min(c.0).floor() as i32;
        let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
        let min_y = a.1.min(b.1).min(c.1).floor() as i32;
        let max_y = a.1.max(b.1).max(c.1).ceil() as i32;

        let sx = min_x.max(clip.0).max(0);
        let ex = max_x.min(clip.2).min(self.w as i32 - 1);
        let sy = min_y.max(clip.1).max(0);
        let ey = max_y.min(clip.3).min(self.h as i32 - 1);
        if sx > ex || sy > ey {
            return;
        }

        for y in sy..=ey {
            let py = y as f32 + 0.5;
            for x in sx..=ex {
                let px = x as f32 + 0.5;
                let w0 = ((b.0 - px) * (c.1 - py) - (b.1 - py) * (c.0 - px)) * inv_area;
                if w0 < -1e-4 {
                    continue;
                }
                let w1 = ((c.0 - px) * (a.1 - py) - (c.1 - py) * (a.0 - px)) * inv_area;
                if w1 < -1e-4 {
                    continue;
                }
                let w2 = 1.0 - w0 - w1;
                if w2 < -1e-4 {
                    continue;
                }
                let z = w0 * a.2 + w1 * b.2 + w2 * c.2;
                let idx = y as usize * self.w + x as usize;
                let pass = if write_z {
                    z < zbuf[idx]
                } else {
                    z <= zbuf[idx] + 2.0
                };
                if pass {
                    if write_z {
                        zbuf[idx] = z;
                    }
                    self.blend_px(x, y, col);
                }
            }
        }
    }

    fn fill_polygon_z(
        &mut self,
        zbuf: &mut [f32],
        verts: &[(f32, f32, f32)],
        col: [u8; 4],
        write_z: bool,
        clip: (i32, i32, i32, i32),
    ) {
        let n = verts.len();
        if n < 3 || col[3] == 0 {
            return;
        }
        if n == 3 {
            self.fill_triangle_z(zbuf, verts[0], verts[1], verts[2], col, write_z, clip);
            return;
        }
        if n == 4 {
            self.fill_triangle_z(zbuf, verts[0], verts[1], verts[2], col, write_z, clip);
            self.fill_triangle_z(zbuf, verts[0], verts[2], verts[3], col, write_z, clip);
            return;
        }
        // Ear-clipping triangulation for arbitrary convex/concave 2D projected polygons
        let mut pts: Vec<(f32, f32, f32)> = verts.to_vec();
        let mut signed_area = 0.0_f32;
        for i in 0..pts.len() {
            let p0 = pts[i];
            let p1 = pts[(i + 1) % pts.len()];
            signed_area += p0.0 * p1.1 - p1.0 * p0.1;
        }
        if signed_area < 0.0 {
            pts.reverse();
        }
        let mut idx: Vec<usize> = (0..pts.len()).collect();
        let mut guard = pts.len() * pts.len() + 8;
        while idx.len() > 3 && guard > 0 {
            guard -= 1;
            let m = idx.len();
            let mut clipped = false;
            for i in 0..m {
                let ip = idx[(i + m - 1) % m];
                let ic = idx[i];
                let inx = idx[(i + 1) % m];
                let (a, b, c) = (pts[ip], pts[ic], pts[inx]);
                let cr = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
                if cr <= 1e-4 {
                    continue;
                }
                let mut inside = false;
                for (k, &ik) in idx.iter().enumerate() {
                    if k == i || k == (i + m - 1) % m || k == (i + 1) % m {
                        continue;
                    }
                    let p = pts[ik];
                    let c0 = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
                    let c1 = (c.0 - b.0) * (p.1 - b.1) - (c.1 - b.1) * (p.0 - b.0);
                    let c2 = (a.0 - c.0) * (p.1 - c.1) - (a.1 - c.1) * (p.0 - c.0);
                    if c0 >= -1e-4 && c1 >= -1e-4 && c2 >= -1e-4 {
                        inside = true;
                        break;
                    }
                }
                if !inside {
                    self.fill_triangle_z(zbuf, a, b, c, col, write_z, clip);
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
            self.fill_triangle_z(zbuf, pts[idx[0]], pts[idx[1]], pts[idx[2]], col, write_z, clip);
        } else if idx.len() > 3 {
            for i in 1..(idx.len() - 1) {
                self.fill_triangle_z(
                    zbuf,
                    pts[idx[0]],
                    pts[idx[i]],
                    pts[idx[i + 1]],
                    col,
                    write_z,
                    clip,
                );
            }
        }
    }

    fn draw_text(&mut self, x: i32, y: i32, text: &str, scale: i32, col: [u8; 4]) {
        let s = scale.max(1);
        let mut cx = x;
        for ch in text.chars() {
            let ascii = match ch {
                'ç' | 'Ç' => 'C',
                'ğ' | 'Ğ' => 'G',
                'ı' | 'İ' => 'I',
                'ö' | 'Ö' => 'O',
                'ş' | 'Ş' => 'S',
                'ü' | 'Ü' => 'U',
                '×' => 'X',
                c => c.to_ascii_uppercase(),
            };
            let glyph = bitmap_glyph_5x7(ascii);
            for (row_idx, &bits) in glyph.iter().enumerate() {
                for col_idx in 0..5 {
                    if (bits & (1 << (4 - col_idx))) != 0 {
                        self.fill_rect(
                            cx + col_idx * s,
                            y + row_idx as i32 * s,
                            s,
                            s,
                            col,
                        );
                    }
                }
            }
            cx += 6 * s;
        }
    }

    fn draw_text_centered(&mut self, cx: i32, cy: i32, text: &str, scale: i32, col: [u8; 4]) {
        let s = scale.max(1);
        let w = (text.chars().count() as i32 * 6 - 1).max(0) * s;
        let h = 7 * s;
        self.draw_text(cx - w / 2, cy - h / 2, text, s, col);
    }
}

fn bitmap_glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '|' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        _ => [0; 7],
    }
}

fn preview_mat_rgba(
    mats: &[MaterialItem],
    snapshots: &std::collections::HashMap<String, MaterialSnapshot>,
    id: &str,
) -> [u8; 4] {
    match id {
        "metal_chrome" => [214, 222, 235, 255],
        "gola_alu" => [108, 118, 134, 255],
        "led_warm" => [255, 245, 209, 255],
        "leg_chrome" => [210, 218, 228, 255],
        "leg_black" => [32, 36, 42, 255],
        "leg_wood" => [184, 143, 97, 255],
        "leg_brass" => [209, 173, 87, 255],
        "app_dark" => [28, 34, 46, 255],
        "app_inox" => [194, 202, 212, 255],
        "app_white" => [244, 246, 250, 255],
        "glass_clear" => [160, 220, 250, 120],
        "glass_smoked" => [72, 86, 108, 150],
        _ => mats
            .iter()
            .find(|m| m.id == id)
            .map(|m| m.color)
            .or_else(|| snapshots.get(id).map(|s| s.color))
            .unwrap_or([216, 220, 226, 255]),
    }
}

fn cab_short_tag(cat: CabinetCategory) -> &'static str {
    match cat {
        CabinetCategory::Sink => "SINK",
        CabinetCategory::Hob => "HOB",
        CabinetCategory::Dishwasher => "DW",
        CabinetCategory::Fridge => "FRIDGE",
        CabinetCategory::OvenTall => "OVEN",
        CabinetCategory::Tall => "TALL",
        CabinetCategory::Hood => "HOOD",
        CabinetCategory::Wall => "WALL",
        CabinetCategory::CornerLBase | CabinetCategory::CornerLWall => "CORNER",
        CabinetCategory::BlindCornerBase => "BLIND",
        CabinetCategory::Island => "ISLAND",
        CabinetCategory::Drawer => "DRW",
        CabinetCategory::Wardrobe
        | CabinetCategory::HingedWardrobe
        | CabinetCategory::CornerWardrobe
        | CabinetCategory::SlopedWardrobe => "WARD",
        CabinetCategory::DressingOpen => "DRESS",
        CabinetCategory::Base => "BASE",
        _ => "MOD",
    }
}

fn cab_local_to_world_2d(cab: &CabinetModule, lx: f32, lz: f32) -> (f32, f32) {
    let rad = cab.rotation_y.to_radians();
    let cs = rad.cos();
    let sn = rad.sin();
    (cab.x + lx * cs + lz * sn, cab.z - lx * sn + lz * cs)
}

fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::File::create(path)
        .map_err(|e| format!("PNG dosyası oluşturulamadı ({}): {}", path.display(), e))?;
    let writer = BufWriter::new(file);
    let mut enc = png::Encoder::new(writer, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut png_writer = enc
        .write_header()
        .map_err(|e| format!("PNG başlık hatası: {}", e))?;
    png_writer
        .write_image_data(rgba)
        .map_err(|e| format!("PNG veri yazma hatası: {}", e))?;
    Ok(())
}

struct IsoFace {
    pts: Vec<Vec3>,
    normal: Vec3,
    color: [u8; 4],
    edge: [u8; 4],
    depth: f32,
}

fn push_iso_box(
    faces: &mut Vec<IsoFace>,
    xf: Mat4,
    size: Vec3,
    col: [u8; 4],
    edge: [u8; 4],
    cam_fwd: Vec3,
) {
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;
    let v = [
        xf.transform_point3(Vec3::new(-hx, -hy, -hz)),
        xf.transform_point3(Vec3::new(hx, -hy, -hz)),
        xf.transform_point3(Vec3::new(hx, hy, -hz)),
        xf.transform_point3(Vec3::new(-hx, hy, -hz)),
        xf.transform_point3(Vec3::new(-hx, -hy, hz)),
        xf.transform_point3(Vec3::new(hx, -hy, hz)),
        xf.transform_point3(Vec3::new(hx, hy, hz)),
        xf.transform_point3(Vec3::new(-hx, hy, hz)),
    ];
    let quads: [([usize; 4], Vec3); 6] = [
        ([3, 2, 6, 7], Vec3::Y),       // +Y Top
        ([0, 4, 5, 1], Vec3::NEG_Y),   // -Y Bottom
        ([4, 7, 6, 5], Vec3::Z),       // +Z Front
        ([0, 1, 2, 3], Vec3::NEG_Z),   // -Z Back
        ([1, 5, 6, 2], Vec3::X),       // +X Right
        ([0, 3, 7, 4], Vec3::NEG_X),   // -X Left
    ];
    for (idxs, local_n) in quads {
        let wn = xf.transform_vector3(local_n).normalize_or_zero();
        // Keep faces visible from camera (normal opposes camera forward vector)
        if wn.dot(cam_fwd) > 0.08 {
            continue;
        }
        let pts = vec![v[idxs[0]], v[idxs[1]], v[idxs[2]], v[idxs[3]]];
        let depth = pts.iter().map(|p| p.dot(cam_fwd)).sum::<f32>() * 0.25;
        faces.push(IsoFace {
            pts,
            normal: wn,
            color: col,
            edge,
            depth,
        });
    }
}

fn push_iso_poly_prism_y(
    faces: &mut Vec<IsoFace>,
    xf: Mat4,
    poly: &[Point2D],
    y_top: f32,
    extrude_h: f32,
    col: [u8; 4],
    edge: [u8; 4],
    cam_fwd: Vec3,
) {
    if poly.len() < 3 {
        return;
    }
    let y_bot = y_top - extrude_h;
    let top_pts: Vec<Vec3> = poly
        .iter()
        .map(|p| xf.transform_point3(Vec3::new(p.x, y_top, p.y)))
        .collect();
    let bot_pts: Vec<Vec3> = poly
        .iter()
        .map(|p| xf.transform_point3(Vec3::new(p.x, y_bot, p.y)))
        .collect();
    let n_up = xf.transform_vector3(Vec3::Y).normalize_or_zero();
    if n_up.dot(cam_fwd) <= 0.08 {
        let depth = top_pts.iter().map(|p| p.dot(cam_fwd)).sum::<f32>() / top_pts.len() as f32;
        faces.push(IsoFace {
            pts: top_pts.clone(),
            normal: n_up,
            color: col,
            edge,
            depth,
        });
    }
    let n = poly.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let q = vec![top_pts[i], top_pts[j], bot_pts[j], bot_pts[i]];
        let e1 = q[1] - q[0];
        let e2 = q[3] - q[0];
        let mut sn = e1.cross(e2).normalize_or_zero();
        if sn.dot(cam_fwd) > 0.0 {
            sn = -sn;
        }
        let depth = q.iter().map(|p| p.dot(cam_fwd)).sum::<f32>() * 0.25;
        faces.push(IsoFace {
            pts: q,
            normal: sn,
            color: col,
            edge,
            depth,
        });
    }
}

fn render_dual_viewport_preview_rgba(
    prj: &ProjectRecord,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    width: u32,
    height: u32,
) -> Vec<u8> {
    let design = &prj.design;
    let ergo = audit_room_ergonomics(design);
    let mut canvas = PixelCanvas::new(width, height, [248, 250, 252, 255]);

    let w_i = width as i32;
    let h_i = height as i32;
    let header_h = 44;
    let subhdr_h = 24;
    let footer_h = 28;
    let mid_x = w_i / 2;

    // 1. Top Navy Banner
    canvas.fill_rect(0, 0, w_i, header_h, [15, 23, 42, 255]);
    let left_hdr = format!("FURNICAD PREVIEW | {}", prj.code);
    canvas.draw_text(14, 15, &left_hdr, 2, [255, 255, 255, 255]);
    let right_hdr = format!(
        "{:.0}X{:.0}X{:.0}MM | {} MOD | NKBA {}/100",
        design.width,
        design.depth,
        design.height,
        design.cabinets.len(),
        ergo.score
    );
    let rh_w = (right_hdr.chars().count() as i32 * 6) * 2;
    let rh_scale = if rh_w < w_i / 2 - 20 { 2 } else { 1 };
    let rh_px = right_hdr.chars().count() as i32 * 6 * rh_scale;
    canvas.draw_text(
        (w_i - rh_px - 14).max(mid_x),
        if rh_scale == 2 { 15 } else { 19 },
        &right_hdr,
        rh_scale,
        [253, 224, 71, 255],
    );

    // 2. Panel Subheaders & Divider
    canvas.fill_rect(0, header_h, mid_x, subhdr_h, [226, 232, 240, 255]);
    canvas.fill_rect(mid_x, header_h, w_i - mid_x, subhdr_h, [226, 232, 240, 255]);
    canvas.draw_text(14, header_h + 8, "2D ARCHITECTURAL PLAN (TOP VIEW)", 1, [15, 23, 42, 255]);
    canvas.draw_text(
        mid_x + 14,
        header_h + 8,
        "3D ISOMETRIC PERSPECTIVE",
        1,
        [15, 23, 42, 255],
    );
    canvas.fill_rect(mid_x - 1, header_h, 2, h_i - header_h - footer_h, [148, 163, 184, 255]);

    // 3. Bottom Legend Footer
    let foot_y = h_i - footer_h;
    canvas.fill_rect(0, foot_y, w_i, footer_h, [241, 245, 249, 255]);
    canvas.fill_rect(0, foot_y, w_i, 1, [203, 213, 225, 255]);
    let legend_items: [([u8; 4], &str); 6] = [
        ([51, 65, 85, 255], "WALL"),
        ([235, 228, 214, 255], "BASE/DRW"),
        ([56, 189, 248, 150], "UPPER WALL"),
        ([186, 200, 218, 255], "TALL/FRIDGE"),
        ([153, 246, 228, 255], "SINK/HOB"),
        ([245, 158, 11, 255], "MEP FIXTURE"),
    ];
    let mut lx = 16;
    for (sw_col, lbl) in legend_items {
        canvas.fill_rect(lx, foot_y + 8, 12, 12, sw_col);
        canvas.stroke_rect(lx, foot_y + 8, 12, 12, [71, 85, 105, 255]);
        canvas.draw_text(lx + 16, foot_y + 11, lbl, 1, [30, 41, 59, 255]);
        lx += 24 + (lbl.len() as i32 * 6) + 14;
    }

    let body_top = header_h + subhdr_h;
    let body_bot = foot_y - 1;
    let left_clip = (2, body_top + 1, mid_x - 3, body_bot);
    let right_clip = (mid_x + 2, body_top + 1, w_i - 3, body_bot);

    // ============================================================
    // LEFT PANEL: 2D ARCHITECTURAL PLAN
    // ============================================================
    let floor_poly = compute_room_floor_polygon(design);
    let mut min_x = 0.0_f32;
    let mut max_x = design.width.max(1000.0);
    let mut min_z = 0.0_f32;
    let mut max_z = design.depth.max(1000.0);
    for p in &floor_poly {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_z = min_z.min(p.y);
        max_z = max_z.max(p.y);
    }
    for w in &design.walls {
        min_x = min_x.min(w.x1).min(w.x2);
        max_x = max_x.max(w.x1).max(w.x2);
        min_z = min_z.min(w.y1).min(w.y2);
        max_z = max_z.max(w.y1).max(w.y2);
    }
    for c in &design.cabinets {
        let bb = cabinet_world_aabb(c);
        min_x = min_x.min(bb.min_x);
        max_x = max_x.max(bb.max_x);
        min_z = min_z.min(bb.min_z);
        max_z = max_z.max(bb.max_z);
    }
    let world_w = (max_x - min_x).max(600.0);
    let world_d = (max_z - min_z).max(600.0);
    let pad2d = 46.0_f32;
    let lp_w = (left_clip.2 - left_clip.0) as f32;
    let lp_h = (left_clip.3 - left_clip.1) as f32;
    let scale2d = ((lp_w - pad2d * 2.0) / world_w)
        .min((lp_h - pad2d * 2.0) / world_d)
        .max(0.01);
    let ox2d = left_clip.0 as f32 + (lp_w - world_w * scale2d) * 0.5 - min_x * scale2d;
    let oy2d = left_clip.1 as f32 + (lp_h - world_d * scale2d) * 0.5 - min_z * scale2d;
    let to_2d = |wx: f32, wz: f32| -> (f32, f32) { (ox2d + wx * scale2d, oy2d + wz * scale2d) };

    // Floor polygon + 500mm architectural grid
    let floor_pts_2d: Vec<(f32, f32)> = floor_poly.iter().map(|p| to_2d(p.x, p.y)).collect();
    canvas.fill_polygon(&floor_pts_2d, [255, 255, 255, 255], left_clip);
    let gx_start = (min_x / 500.0).ceil() as i32 * 500;
    let mut gx = gx_start;
    while (gx as f32) < max_x {
        let p0 = to_2d(gx as f32, min_z);
        let p1 = to_2d(gx as f32, max_z);
        canvas.draw_line(p0.0, p0.1, p1.0, p1.1, [226, 232, 240, 255], 1);
        gx += 500;
    }
    let gz_start = (min_z / 500.0).ceil() as i32 * 500;
    let mut gz = gz_start;
    while (gz as f32) < max_z {
        let p0 = to_2d(min_x, gz as f32);
        let p1 = to_2d(max_x, gz as f32);
        canvas.draw_line(p0.0, p0.1, p1.0, p1.1, [226, 232, 240, 255], 1);
        gz += 500;
    }
    canvas.stroke_polygon(&floor_pts_2d, [100, 116, 139, 255], 1);

    // Walls (thick filled quads)
    for w in &design.walls {
        let dx = w.x2 - w.x1;
        let dy = w.y2 - w.y1;
        let len = dx.hypot(dy).max(1.0);
        let nx = -dy / len * (w.thickness * 0.5);
        let ny = dx / len * (w.thickness * 0.5);
        let quad = [
            to_2d(w.x1 + nx, w.y1 + ny),
            to_2d(w.x2 + nx, w.y2 + ny),
            to_2d(w.x2 - nx, w.y2 - ny),
            to_2d(w.x1 - nx, w.y1 - ny),
        ];
        canvas.fill_polygon(&quad, [51, 65, 85, 255], left_clip);
        canvas.stroke_polygon(&quad, [15, 23, 42, 255], 1);
    }

    // Structural columns / beams
    for st in &design.structures {
        let quad = [
            to_2d(st.x, st.z),
            to_2d(st.x + st.width, st.z),
            to_2d(st.x + st.width, st.z + st.depth),
            to_2d(st.x, st.z + st.depth),
        ];
        canvas.fill_polygon(&quad, [148, 163, 184, 220], left_clip);
        canvas.stroke_polygon(&quad, [51, 65, 85, 255], 1);
    }

    // MEP wall fixtures
    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;
    for fx in &design.fixtures {
        let Some(w) = design.walls.iter().find(|x| x.id == fx.wall_id) else {
            continue;
        };
        let fb = wall_fixture_world_box(fx, w, rcx, rcz);
        let fx_col = match fx.kind {
            WallFixtureKind::Window => [56, 189, 248, 255],
            WallFixtureKind::Door => [180, 83, 9, 255],
            WallFixtureKind::WaterValve => [37, 99, 235, 255],
            WallFixtureKind::GasPipeValve => [245, 158, 11, 255],
            WallFixtureKind::ElectricalOutlet => [124, 58, 237, 255],
            WallFixtureKind::CombiBoiler => [71, 85, 105, 255],
        };
        let quad = [
            to_2d(fb.aabb.min_x, fb.aabb.min_z),
            to_2d(fb.aabb.max_x, fb.aabb.min_z),
            to_2d(fb.aabb.max_x, fb.aabb.max_z),
            to_2d(fb.aabb.min_x, fb.aabb.max_z),
        ];
        canvas.fill_polygon(&quad, fx_col, left_clip);
        canvas.stroke_polygon(&quad, [15, 23, 42, 255], 1);
    }

    // Cabinets in 2D Plan: Pass 0 = Floor/Base/Tall/Island, Pass 1 = Wall-hung uppers
    for pass in 0..2 {
        for cab in &design.cabinets {
            let is_upper = cab.category.is_wall_hung();
            if (pass == 0 && is_upper) || (pass == 1 && !is_upper) {
                continue;
            }
            let poly_2d: Vec<(f32, f32)> = if cab.category.is_l_corner() {
                let cg = corner_local_geometry(cab);
                cg.footprint_poly
                    .iter()
                    .map(|p| {
                        let (wx, wz) = cab_local_to_world_2d(cab, p.x, p.y);
                        to_2d(wx, wz)
                    })
                    .collect()
            } else {
                [
                    cab_local_to_world_2d(cab, 0.0, 0.0),
                    cab_local_to_world_2d(cab, cab.width, 0.0),
                    cab_local_to_world_2d(cab, cab.width, cab.depth),
                    cab_local_to_world_2d(cab, 0.0, cab.depth),
                ]
                .iter()
                .map(|&(wx, wz)| to_2d(wx, wz))
                .collect()
            };

            let (fill_col, border_col) = if is_upper {
                ([56, 189, 248, 88], [2, 132, 199, 255])
            } else if cab.category == CabinetCategory::Sink || cab.appliance == ApplianceType::Sink {
                ([204, 251, 241, 245], [13, 148, 136, 255])
            } else if cab.category == CabinetCategory::Hob || cab.appliance == ApplianceType::Hob {
                ([226, 232, 240, 245], [30, 41, 59, 255])
            } else if matches!(
                cab.category,
                CabinetCategory::Fridge | CabinetCategory::OvenTall | CabinetCategory::Tall
            ) {
                ([195, 208, 224, 245], [30, 41, 59, 255])
            } else if cab.category == CabinetCategory::Island {
                ([254, 243, 199, 245], [180, 83, 9, 255])
            } else {
                ([238, 231, 218, 245], [51, 65, 85, 255])
            };

            canvas.fill_polygon(&poly_2d, fill_col, left_clip);
            canvas.stroke_polygon(&poly_2d, border_col, if is_upper { 1 } else { 2 });

            // Sink basin & Hob burners architectural plan symbols
            if cab.category == CabinetCategory::Sink || cab.appliance == ApplianceType::Sink {
                let sw = (cab.width * 0.62).min(520.0);
                let sd = (cab.depth * 0.56).min(380.0);
                let lx0 = (cab.width - sw) * 0.5;
                let lz0 = (cab.depth - sd) * 0.5;
                let basin: Vec<(f32, f32)> = [
                    (lx0, lz0),
                    (lx0 + sw, lz0),
                    (lx0 + sw, lz0 + sd),
                    (lx0, lz0 + sd),
                ]
                .iter()
                .map(|&(lx, lz)| {
                    let (wx, wz) = cab_local_to_world_2d(cab, lx, lz);
                    to_2d(wx, wz)
                })
                .collect();
                canvas.fill_polygon(&basin, [148, 163, 184, 180], left_clip);
                canvas.stroke_polygon(&basin, [15, 23, 42, 255], 1);
            } else if cab.category == CabinetCategory::Hob || cab.appliance == ApplianceType::Hob {
                let hw_mm = (cab.width * 0.68).min(540.0);
                let hd_mm = (cab.depth * 0.68).min(450.0);
                let lx0 = (cab.width - hw_mm) * 0.5;
                let lz0 = (cab.depth - hd_mm) * 0.5;
                let hob_poly: Vec<(f32, f32)> = [
                    (lx0, lz0),
                    (lx0 + hw_mm, lz0),
                    (lx0 + hw_mm, lz0 + hd_mm),
                    (lx0, lz0 + hd_mm),
                ]
                .iter()
                .map(|&(lx, lz)| {
                    let (wx, wz) = cab_local_to_world_2d(cab, lx, lz);
                    to_2d(wx, wz)
                })
                .collect();
                canvas.fill_polygon(&hob_poly, [30, 41, 59, 230], left_clip);
                for (bx, bz, r) in [
                    (0.28, 0.30, 62.0_f32),
                    (0.72, 0.30, 52.0),
                    (0.28, 0.72, 48.0),
                    (0.72, 0.72, 68.0),
                ] {
                    let (wx, wz) = cab_local_to_world_2d(cab, lx0 + hw_mm * bx, lz0 + hd_mm * bz);
                    let (sx, sy) = to_2d(wx, wz);
                    canvas.draw_circle_outline(sx, sy, (r * scale2d).max(3.0), [241, 245, 249, 255]);
                }
            }

            // Label centered in cabinet footprint
            let (cx_2d, cy_2d) = if !poly_2d.is_empty() {
                let sx: f32 = poly_2d.iter().map(|p| p.0).sum::<f32>() / poly_2d.len() as f32;
                let sy: f32 = poly_2d.iter().map(|p| p.1).sum::<f32>() / poly_2d.len() as f32;
                (sx as i32, sy as i32)
            } else {
                (0, 0)
            };
            let tag = cab_short_tag(cab.category);
            if !is_upper {
                canvas.draw_text_centered(cx_2d, cy_2d - 4, tag, 1, [15, 23, 42, 255]);
                canvas.draw_text_centered(
                    cx_2d,
                    cy_2d + 5,
                    &format!("{:.0}", cab.width),
                    1,
                    [51, 65, 85, 255],
                );
            } else {
                canvas.draw_text_centered(cx_2d, cy_2d, tag, 1, [3, 105, 161, 255]);
            }
        }
    }

    // Overall room dimension lines on 2D plan
    let dim_col = [3, 105, 161, 255];
    let (dx0, dy_top) = to_2d(min_x, min_z);
    let (dx1, _) = to_2d(max_x, min_z);
    let dim_y = (dy_top - 18.0).max(left_clip.1 as f32 + 12.0);
    canvas.draw_line(dx0, dim_y, dx1, dim_y, dim_col, 1);
    canvas.draw_line(dx0, dim_y - 4.0, dx0, dim_y + 4.0, dim_col, 1);
    canvas.draw_line(dx1, dim_y - 4.0, dx1, dim_y + 4.0, dim_col, 1);
    canvas.draw_text_centered(
        ((dx0 + dx1) * 0.5) as i32,
        dim_y as i32 - 8,
        &format!("{:.0} MM", design.width),
        1,
        dim_col,
    );

    let (_, dz0) = to_2d(min_x, min_z);
    let (_, dz1) = to_2d(min_x, max_z);
    let dim_x = (dx0 - 18.0).max(left_clip.0 as f32 + 24.0);
    canvas.draw_line(dim_x, dz0, dim_x, dz1, dim_col, 1);
    canvas.draw_line(dim_x - 4.0, dz0, dim_x + 4.0, dz0, dim_col, 1);
    canvas.draw_line(dim_x - 4.0, dz1, dim_x + 4.0, dz1, dim_col, 1);
    canvas.draw_text_centered(
        dim_x as i32,
        ((dz0 + dz1) * 0.5) as i32 - 6,
        &format!("{:.0}", design.depth),
        1,
        dim_col,
    );

    // ============================================================
    // RIGHT PANEL: 3D ISOMETRIC PERSPECTIVE (Painter's Algorithm)
    // ============================================================
    // Soft studio gradient backdrop inside right panel
    canvas.fill_rect(
        right_clip.0,
        right_clip.1,
        right_clip.2 - right_clip.0 + 1,
        right_clip.3 - right_clip.1 + 1,
        [241, 245, 249, 255],
    );

    // Camera looking from (+X, +Y, +Z) toward room origin so back walls (Z=0, X=0) sit behind cabinets
    let yaw = 37.0_f32.to_radians();
    let pitch = 27.0_f32.to_radians();
    let cam_fwd = Vec3::new(
        -pitch.cos() * yaw.sin(),
        -pitch.sin(),
        -pitch.cos() * yaw.cos(),
    )
    .normalize();
    let cam_right = cam_fwd.cross(Vec3::Y).normalize();
    let cam_up = cam_right.cross(cam_fwd).normalize();
    let light_dir = Vec3::new(0.45, 0.82, 0.36).normalize();

    let mut faces: Vec<IsoFace> = Vec::with_capacity(2048);

    // 3D Floor Polygon (shifted 2mm below Y=0 to prevent Z-fighting with plinth bottoms)
    if floor_poly.len() >= 3 {
        let floor_3d: Vec<Vec3> = floor_poly
            .iter()
            .map(|p| Vec3::new(p.x, -2.0, p.y))
            .collect();
        let f_depth = floor_3d.iter().map(|p| p.dot(cam_fwd)).sum::<f32>() / floor_3d.len() as f32;
        faces.push(IsoFace {
            pts: floor_3d,
            normal: Vec3::Y,
            color: [226, 232, 240, 255],
            edge: [148, 163, 184, 255],
            depth: f_depth,
        });
    }

    // 3D Room Walls (cutaway front-blocking walls so cabinets are always clearly visible!)
    for w in &design.walls {
        let len = wall_length(w);
        let ang = -(w.y2 - w.y1).atan2(w.x2 - w.x1);
        let mid_x_w = (w.x1 + w.x2) * 0.5;
        let mid_z_w = (w.y1 + w.y2) * 0.5;
        let is_front_wall =
            mid_z_w > design.depth * 0.78 || mid_x_w > design.width * 0.78;
        let eff_h = if is_front_wall { 180.0 } else { w.height };
        let xf = Mat4::from_translation(Vec3::new(mid_x_w, eff_h * 0.5, mid_z_w))
            * Mat4::from_rotation_y(ang);
        push_iso_box(
            &mut faces,
            xf,
            Vec3::new(len, eff_h, w.thickness),
            [236, 238, 242, 255],
            [148, 163, 184, 255],
            cam_fwd,
        );
    }

    // 3D Structures
    for cs in &design.structures {
        let xf = Mat4::from_translation(Vec3::new(
            cs.x + cs.width * 0.5,
            cs.y + cs.height * 0.5,
            cs.z + cs.depth * 0.5,
        ));
        push_iso_box(
            &mut faces,
            xf,
            Vec3::new(cs.width, cs.height, cs.depth),
            [186, 196, 210, 255],
            [71, 85, 105, 255],
            cam_fwd,
        );
    }

    // 3D MEP Fixtures
    for fx in &design.fixtures {
        let Some(w) = design.walls.iter().find(|x| x.id == fx.wall_id) else {
            continue;
        };
        let fb = wall_fixture_world_box(fx, w, rcx, rcz);
        let fx_col = match fx.kind {
            WallFixtureKind::Window => [125, 211, 252, 210],
            WallFixtureKind::Door => [180, 118, 68, 255],
            WallFixtureKind::WaterValve => [59, 130, 246, 255],
            WallFixtureKind::GasPipeValve => [245, 158, 11, 255],
            WallFixtureKind::ElectricalOutlet => [139, 92, 246, 255],
            WallFixtureKind::CombiBoiler => [226, 232, 240, 255],
        };
        let xf = Mat4::from_translation(Vec3::new(fb.center[0], fb.center[1], fb.center[2]))
            * Mat4::from_rotation_y(fb.rotation_y_deg.to_radians());
        push_iso_box(
            &mut faces,
            xf,
            Vec3::new(fb.size[0], fb.size[1], fb.size[2]),
            fx_col,
            [30, 41, 59, 200],
            cam_fwd,
        );
    }

    // 3D Cabinets (Carcass, Doors, Drawers, Hoods, Fridges, Gola, LED)
    for (i, cab) in design.cabinets.iter().enumerate() {
        let (_p, _h, boxes, _n) = generate_cabinet_parts(cab, mats, hw, i, Some(design));
        let cab_xf = Mat4::from_translation(Vec3::new(cab.x, cab.y, cab.z))
            * Mat4::from_rotation_y(cab.rotation_y.to_radians());
        for b in boxes {
            let col = if b.role == Part3DRole::GlassShelf || b.role == Part3DRole::Glass {
                [150, 216, 248, 135]
            } else {
                preview_mat_rgba(mats, &design.material_snapshots, &b.material_id)
            };
            let edge = [30, 41, 59, 175];
            if b.poly.len() >= 3 && b.poly_plane == 1 {
                let po = Mat4::from_translation(Vec3::new(
                    b.poly_origin[0],
                    b.poly_origin[1],
                    b.poly_origin[2],
                ));
                push_iso_poly_prism_y(
                    &mut faces,
                    cab_xf * po,
                    &b.poly,
                    0.0,
                    b.extrude_depth,
                    col,
                    edge,
                    cam_fwd,
                );
                continue;
            }
            let box_rot = if b.rot_y_deg.abs() > 1e-4 {
                Mat4::from_rotation_y(b.rot_y_deg.to_radians())
            } else {
                Mat4::IDENTITY
            };
            let xf = cab_xf * Mat4::from_translation(Vec3::new(b.cx, b.cy, b.cz)) * box_rot;
            push_iso_box(&mut faces, xf, Vec3::new(b.w, b.h, b.d), col, edge, cam_fwd);
        }
    }

    // 3D Auto Trim: Countertops (with 4-strip true Sink/Hob cutouts!), Backsplash, Crown, Plinth
    let trim = generate_auto_trim(design);
    for tb in trim.boxes {
        let col = tb.color;
        let edge = [51, 65, 85, 190];
        if !tb.poly.is_empty() {
            let poly_xf = Mat4::from_translation(Vec3::new(tb.x, 0.0, tb.z))
                * Mat4::from_rotation_y(tb.rotation_y.to_radians());
            push_iso_poly_prism_y(
                &mut faces,
                poly_xf,
                &tb.poly,
                tb.cy + tb.h * 0.5,
                tb.h,
                col,
                edge,
                cam_fwd,
            );
            continue;
        }
        let xf = Mat4::from_translation(Vec3::new(tb.x, 0.0, tb.z))
            * Mat4::from_rotation_y(tb.rotation_y.to_radians())
            * Mat4::from_translation(Vec3::new(tb.cx, tb.cy, tb.cz));

        if tb.kind == 0 {
            if let Some([rcx_l, rcz_l, cw, cd]) = tb.cutout_rect {
                let hw_l = tb.w * 0.5;
                let hd_l = tb.d * 0.5;
                let x0 = (rcx_l - cw * 0.5).clamp(-hw_l + 24.0, hw_l - 24.0);
                let x1 = (rcx_l + cw * 0.5).clamp(x0 + 20.0, hw_l - 24.0);
                let z0 = (rcz_l - cd * 0.5).clamp(-hd_l + 24.0, hd_l - 24.0);
                let z1 = (rcz_l + cd * 0.5).clamp(z0 + 20.0, hd_l - 24.0);
                let hole_w = (x1 - x0).max(20.0);
                let hole_d = (z1 - z0).max(20.0);
                let hole_cx = (x0 + x1) * 0.5;
                let hole_cz = (z0 + z1) * 0.5;

                // 4 perimeter strips
                push_iso_box(
                    &mut faces,
                    xf * Mat4::from_translation(Vec3::new((-hw_l + x0) * 0.5, 0.0, 0.0)),
                    Vec3::new((x0 + hw_l).max(1.0), tb.h, tb.d),
                    col,
                    edge,
                    cam_fwd,
                );
                push_iso_box(
                    &mut faces,
                    xf * Mat4::from_translation(Vec3::new((x1 + hw_l) * 0.5, 0.0, 0.0)),
                    Vec3::new((hw_l - x1).max(1.0), tb.h, tb.d),
                    col,
                    edge,
                    cam_fwd,
                );
                push_iso_box(
                    &mut faces,
                    xf * Mat4::from_translation(Vec3::new(hole_cx, 0.0, (-hd_l + z0) * 0.5)),
                    Vec3::new(hole_w, tb.h, (z0 + hd_l).max(1.0)),
                    col,
                    edge,
                    cam_fwd,
                );
                push_iso_box(
                    &mut faces,
                    xf * Mat4::from_translation(Vec3::new(hole_cx, 0.0, (z1 + hd_l) * 0.5)),
                    Vec3::new(hole_w, tb.h, (hd_l - z1).max(1.0)),
                    col,
                    edge,
                    cam_fwd,
                );

                // Recessed sink basin or glass hob inside cutout
                let cut_xf = xf * Mat4::from_translation(Vec3::new(hole_cx, 0.0, hole_cz));
                if tb.cutout == ApplianceType::Sink {
                    push_iso_box(
                        &mut faces,
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, -45.0, 0.0)),
                        Vec3::new(hole_w, 120.0, hole_d),
                        [152, 162, 174, 255],
                        [51, 65, 85, 220],
                        cam_fwd,
                    );
                    push_iso_box(
                        &mut faces,
                        cut_xf
                            * Mat4::from_translation(Vec3::new(
                                0.0,
                                tb.h * 0.5 + 130.0,
                                -hole_d * 0.5 - 35.0,
                            )),
                        Vec3::new(26.0, 260.0, 26.0),
                        [224, 230, 238, 255],
                        [51, 65, 85, 220],
                        cam_fwd,
                    );
                } else if tb.cutout == ApplianceType::Hob {
                    push_iso_box(
                        &mut faces,
                        cut_xf * Mat4::from_translation(Vec3::new(0.0, tb.h * 0.5 + 6.0, 0.0)),
                        Vec3::new(hole_w + 24.0, 12.0, hole_d + 24.0),
                        [24, 30, 40, 255],
                        [148, 163, 184, 220],
                        cam_fwd,
                    );
                }
                continue;
            }
        }
        push_iso_box(&mut faces, xf, Vec3::new(tb.w, tb.h, tb.d), col, edge, cam_fwd);
    }

    // Auto-frame all projected 3D vertices cleanly inside the right panel
    let mut min_u = f32::MAX;
    let mut max_u = f32::MIN;
    let mut min_v = f32::MAX;
    let mut max_v = f32::MIN;
    for f in &faces {
        for &p in &f.pts {
            let u = p.dot(cam_right);
            let v = p.dot(cam_up);
            min_u = min_u.min(u);
            max_u = max_u.max(u);
            min_v = min_v.min(v);
            max_v = max_v.max(v);
        }
    }
    if !min_u.is_finite() || max_u <= min_u {
        min_u = -1000.0;
        max_u = 1000.0;
        min_v = -1000.0;
        max_v = 1000.0;
    }

    let rp_w = (right_clip.2 - right_clip.0) as f32;
    let rp_h = (right_clip.3 - right_clip.1) as f32;
    let pad3d = 28.0_f32;
    let span_u = (max_u - min_u).max(100.0);
    let span_v = (max_v - min_v).max(100.0);
    let scale3d = ((rp_w - pad3d * 2.0) / span_u)
        .min((rp_h - pad3d * 2.0) / span_v)
        .max(0.01);
    let ox3d = right_clip.0 as f32 + (rp_w - span_u * scale3d) * 0.5 - min_u * scale3d;
    let oy3d = right_clip.1 as f32 + (rp_h - span_v * scale3d) * 0.5 + max_v * scale3d;

    // Per-pixel Z-buffer rasterization (smaller cam_fwd dot = closer to camera!)
    let mut zbuf = vec![f32::INFINITY; width as usize * height as usize];

    struct ProjectedFace {
        verts: Vec<(f32, f32, f32)>,
        shaded: [u8; 4],
        edge: [u8; 4],
        depth: f32,
        opaque: bool,
    }

    let mut projected: Vec<ProjectedFace> = Vec::with_capacity(faces.len());
    for f in &faces {
        let verts: Vec<(f32, f32, f32)> = f
            .pts
            .iter()
            .map(|&p| {
                let sx = ox3d + p.dot(cam_right) * scale3d;
                let sy = oy3d - p.dot(cam_up) * scale3d;
                let sz = p.dot(cam_fwd);
                (sx, sy, sz)
            })
            .collect();
        let ndl = f.normal.dot(light_dir).clamp(0.0, 1.0);
        let shade = 0.64 + 0.36 * ndl;
        let shaded = [
            ((f.color[0] as f32 * shade).round() as i32).clamp(0, 255) as u8,
            ((f.color[1] as f32 * shade).round() as i32).clamp(0, 255) as u8,
            ((f.color[2] as f32 * shade).round() as i32).clamp(0, 255) as u8,
            f.color[3],
        ];
        projected.push(ProjectedFace {
            verts,
            shaded,
            edge: f.edge,
            depth: f.depth,
            opaque: f.color[3] == 255,
        });
    }

    // Pass 1: Rasterize all opaque faces into per-pixel Z-buffer
    for pf in projected.iter().filter(|p| p.opaque) {
        canvas.fill_polygon_z(&mut zbuf, &pf.verts, pf.shaded, true, right_clip);
    }

    // Pass 2: Rasterize depth-tested wireframe edges on opaque faces (12mm camera bias prevents z-fighting while hiding occluded edges!)
    for pf in projected.iter().filter(|p| p.opaque) {
        let n = pf.verts.len();
        for i in 0..n {
            canvas.draw_line_z(
                &zbuf,
                pf.verts[i],
                pf.verts[(i + 1) % n],
                pf.edge,
                12.0,
                right_clip,
            );
        }
    }

    // Pass 3: Rasterize translucent faces (glass/windows) back-to-front with read-only Z-test
    let mut trans_idxs: Vec<usize> = projected
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.opaque)
        .map(|(i, _)| i)
        .collect();
    trans_idxs.sort_by(|&a, &b| projected[b].depth.total_cmp(&projected[a].depth));
    for idx in trans_idxs {
        let pf = &projected[idx];
        canvas.fill_polygon_z(&mut zbuf, &pf.verts, pf.shaded, false, right_clip);
        let n = pf.verts.len();
        for i in 0..n {
            canvas.draw_line_z(
                &zbuf,
                pf.verts[i],
                pf.verts[(i + 1) % n],
                pf.edge,
                12.0,
                right_clip,
            );
        }
    }

    canvas.rgba
}

// ============================================================
// MCP Tools JSON Schema Definitions (All 27 Bilingual Tools)
// ============================================================

fn build_tools_schema() -> Vec<Value> {
    let cat_keys: Vec<String> = CabinetCategory::ALL
        .iter()
        .map(|c| format!("{:?}", c))
        .collect();
    vec![
        json!({
            "name": "list_projects",
            "description": "List all FurniCAD projects stored in SQLite (id, code, name, customer_name, room dimensions, cabinet_count, updated_at). / SQLite veritabanındaki tüm projeleri listeler.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }
        }),
        json!({
            "name": "get_project_summary",
            "description": "Return a full structured summary of a project's walls, MEP fixtures, columns/beams, cabinets (base_support, leg_style, crown_mode, hood_config), auto_trim, and style_palette. / Projenin duvar, tesisat, dolap ve stil özetini döner.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project if omitted." }
                }
            }
        }),
        json!({
            "name": "list_catalog_categories",
            "description": "List all 28 FurniCAD cabinet catalog categories with key name, localized label (EN/TR), domain, subgroup, short_spec, and default W×H×D dimensions. / 28 modüllü mobilya kataloğunu listeler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "domain": { "type": "string", "description": "Optional filter: Kitchen/Mutfak, Wardrobe/Gardırop, or LivingOther/Diğer" },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "list_materials",
            "description": "List stock sheet materials (MDFLAM, Suntalam, Glass, Solid Wood) and PVC edge bands from SQLite. / Stoktaki plaka malzemeleri ve PVC kenar bantlarını listeler.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "category": { "type": "string", "description": "Optional material category filter (e.g. mdf, suntalam, cam, masif)" }
                }
            }
        }),
        json!({
            "name": "add_cabinet",
            "description": "Create a parametric cabinet from the 28-item catalog, apply dimension/feature overrides, auto-place against walls/corners if x/z omitted, persist to SQLite, and return the created cabinet. / Katalogdan yeni dolap ekler ve SQLite'a kaydeder.",
            "inputSchema": {
                "type": "object",
                "required": ["category"],
                "properties": {
                    "project_id": { "type": "string" },
                    "category": { "type": "string", "enum": cat_keys, "description": "Cabinet category key (e.g. Base, Sink, Hob, Wall, Hood, Tall, Wardrobe)" },
                    "name": { "type": "string" },
                    "width": { "type": "number", "description": "Width in mm" },
                    "height": { "type": "number", "description": "Height in mm" },
                    "depth": { "type": "number", "description": "Depth in mm" },
                    "x": { "type": "number", "description": "World X coordinate in mm (auto-placed if omitted)" },
                    "y": { "type": "number", "description": "Elevation Y from floor in mm" },
                    "z": { "type": "number", "description": "World Z coordinate in mm (auto-placed if omitted)" },
                    "rotation_y": { "type": "number", "description": "Rotation around Y axis in degrees" },
                    "wall_id": { "type": "string", "description": "Preferred wall ID for automatic placement" },
                    "base_support": { "type": "string", "enum": ["ContinuousPlinth", "PlinthBoard", "VisibleLegs", "None"] },
                    "leg_style": { "type": "string", "enum": ["ChromeRound", "MatteBlackSquare", "WoodTapered", "BrushedBrass"] },
                    "crown_mode": { "type": "string", "enum": ["None", "PerModule", "JoinedRun"] },
                    "hood_style": { "type": "string", "enum": ["BuiltInCabinet", "FrontWoodFascia", "ChimneyExposed", "SlopedGlass"] },
                    "hardware_brand": { "type": "string", "enum": ["Generic", "Blum", "Hettich", "Samet", "Grass"], "description": "Manufacturer hardware & CNC drilling template (Blum, Hettich, Samet, Grass, Generic)" },
                    "led_channel_enabled": { "type": "boolean", "description": "Mill 16x8mm CNC LED aluminum channel & include warm LED strip + driver in BOM" },
                    "shelf_count": { "type": "integer" },
                    "door_count": { "type": "integer" },
                    "drawer_count": { "type": "integer" },
                    "corner_angle_deg": { "type": "number", "description": "Interior corner angle in degrees (45..175) for corner cabinets" },
                    "corner_diagonal_front": { "type": "boolean", "description": "Use 5-point diagonal/chamfered front door on corner cabinets" },
                    "corner_width_b": { "type": "number", "description": "Arm B width in mm for corner cabinets" },
                    "corner_depth_b": { "type": "number", "description": "Arm B depth in mm for corner cabinets" }
                }
            }
        }),
        json!({
            "name": "update_cabinet",
            "description": "Update an existing cabinet's dimensions, position, shelves, end panels, base support/legs, crown/light rail, corner geometry, or hood configuration with automatic 3D clash reconciliation. / Mevcut dolabı günceller ve çarpışmaları çözer.",
            "inputSchema": {
                "type": "object",
                "required": ["cabinet_id"],
                "properties": {
                    "project_id": { "type": "string" },
                    "cabinet_id": { "type": "string" },
                    "name": { "type": "string" },
                    "width": { "type": "number" },
                    "height": { "type": "number" },
                    "depth": { "type": "number" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "z": { "type": "number" },
                    "rotation_y": { "type": "number" },
                    "shelf_count": { "type": "integer" },
                    "door_count": { "type": "integer" },
                    "drawer_count": { "type": "integer" },
                    "shelf_mode": { "type": "string", "enum": ["Body", "Front", "ClearGlass", "SmokedGlass", "Custom"] },
                    "left_end_panel": { "type": "string", "enum": ["None", "FrontMatch", "FullToFloor", "ShakerMatch", "GlassSide"] },
                    "right_end_panel": { "type": "string", "enum": ["None", "FrontMatch", "FullToFloor", "ShakerMatch", "GlassSide"] },
                    "base_support": { "type": "string", "enum": ["ContinuousPlinth", "PlinthBoard", "VisibleLegs", "None"] },
                    "leg_style": { "type": "string", "enum": ["ChromeRound", "MatteBlackSquare", "WoodTapered", "BrushedBrass"] },
                    "crown_mode": { "type": "string", "enum": ["None", "PerModule", "JoinedRun"] },
                    "light_rail_mode": { "type": "string", "enum": ["None", "PerModule", "JoinedRun"] },
                    "hood_style": { "type": "string", "enum": ["BuiltInCabinet", "FrontWoodFascia", "ChimneyExposed", "SlopedGlass"] },
                    "hood_fascia_height_mm": { "type": "number" },
                    "hood_fascia_bottom_offset_mm": { "type": "number" },
                    "hood_include_side_panels": { "type": "boolean" },
                    "hood_show_chimney_box": { "type": "boolean" },
                    "hardware_brand": { "type": "string", "enum": ["Generic", "Blum", "Hettich", "Samet", "Grass"] },
                    "led_channel_enabled": { "type": "boolean" },
                    "corner_angle_deg": { "type": "number" },
                    "corner_diagonal_front": { "type": "boolean" },
                    "corner_width_b": { "type": "number" },
                    "corner_depth_b": { "type": "number" }
                }
            }
        }),
        json!({
            "name": "remove_cabinet",
            "description": "Remove a cabinet from a project by cabinet_id and persist the change to SQLite. / Belirtilen dolabı projeden siler ve kaydeder.",
            "inputSchema": {
                "type": "object",
                "required": ["cabinet_id"],
                "properties": {
                    "project_id": { "type": "string" },
                    "cabinet_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "generate_auto_layout",
            "description": "Run FurniCAD's rule-based MEP-aware automatic kitchen or wardrobe layout generator (preview or apply). / Otomatik mutfak veya gardırop yerleşimi üretir.",
            "inputSchema": {
                "type": "object",
                "required": ["mode"],
                "properties": {
                    "project_id": { "type": "string" },
                    "mode": { "type": "string", "enum": ["kitchen", "wardrobe"] },
                    "apply": { "type": "boolean", "description": "If true, replaces project cabinets and saves to SQLite. Default: false (preview)." },
                    "include_upper": { "type": "boolean", "description": "Kitchen mode: include wall-hung upper cabinets (default: true)" },
                    "include_island": { "type": "boolean", "description": "Kitchen mode: include center island if room permits (default: false)" },
                    "wardrobe_door_mode": { "type": "string", "enum": ["hinged", "sliding", "open"], "description": "Wardrobe mode door style" }
                }
            }
        }),
        json!({
            "name": "calculate_cutlist_bom",
            "description": "Run full parametric cutlist generation, hardware BOM, 2D sheet nesting, countertop/plinth/crown trim meters, and full workshop cost breakdown. / Kesim listesi, hırdavat BOM, nesting ve maliyet dökümü hesaplar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" },
                    "nesting_mode": { "type": "string", "enum": ["maxrects", "guillotine"] },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "check_project_health",
            "description": "Run production readiness diagnostics: 3D cabinet collisions, out-of-room bounds, unmapped/missing/low-stock materials, unplaced nesting parts, and MEP fixture overlaps. / Üretim sağlığı, çarpışma, stok ve tesisat denetimi yapar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "export_workshop_files",
            "description": "Export complete workshop manufacturing package (cutlist CSV, quote HTML + pure-Rust PDF, QR/Code-128 labels HTML, sheet DXF + G-Code .nc + optional industrial CNC .mpr/.cix/.xxl/.tcn, module blueprints HTML/PDF/SVG/DXF, and site rough-in HTML/PDF) into output_dir. / Tüm atölye imalat paketini (PDF/HTML/CNC/Tesisat) dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string" },
                    "output_dir": { "type": "string", "description": "Target directory path for exported workshop files" },
                    "nesting_mode": { "type": "string", "enum": ["maxrects", "guillotine"] },
                    "post_processor": { "type": "string", "enum": ["grbl", "mach3", "woodwop", "biesse", "scm", "felder"], "description": "CNC post-processor: grbl, mach3, woodwop (.mpr), biesse (.cix), scm (.xxl), felder (.tcn)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "export_module_drawings",
            "description": "Generate and export 4-view technical manufacturing drawings (Front/X-Ray, Side Section A-A, Top Section B-B, 30-deg Isometric Callout + Title Block) as SVG, AutoCAD AC1009 DXF, and printable HTML book. / Modül bazlı 4 görünüşlü teknik imalat resimlerini (SVG/DXF/HTML) dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "cabinet_id": { "type": "string", "description": "Optional cabinet ID to export a single module. Exports all modules if omitted." },
                    "output_dir": { "type": "string", "description": "Target directory path for exported SVG/DXF/HTML manufacturing drawings." },
                    "format": { "type": "string", "enum": ["all", "svg", "html", "dxf"], "description": "Output format selection (default: all)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "set_language",
            "description": "Switch the active FurniCAD UI & MCP output language between Turkish ('tr') and English ('en') and persist the preference in SQLite. / Aktif uygulama ve MCP dilini Türkçe ('tr') veya İngilizce ('en') olarak ayarlar ve kaydeder.",
            "inputSchema": {
                "type": "object",
                "required": ["lang"],
                "properties": {
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Target language code: 'en' (English) or 'tr' (Turkish)." }
                }
            }
        }),
        json!({
            "name": "export_roughin_blueprint",
            "description": "Generate and export contractor-ready Site Plumbing, Electrical, Gas & Hood Exhaust Rough-In Blueprint (per-wall elevation diagrams + X/Y mm coordinate table) as pure-Rust PDF and/or printable HTML. / Tesisat ön hazırlık paftasını (PDF/HTML) dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_dir": { "type": "string", "description": "Target directory path for exported rough-in PDF/HTML files." },
                    "format": { "type": "string", "enum": ["all", "pdf", "html"], "description": "Output format selection (default: all)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "capture_viewport_preview",
            "description": "Render a crisp pure-Rust dual-panel PNG preview (Left: 2D architectural plan with angled floor polygon, walls, MEP fixtures & labeled cabinets; Right: 3D isometric perspective of all cabinets, countertops, sink/hob cutouts, hoods & walls) into output_path for headless AI visual inspection. / Oda 2D plan ve 3D izometrik PNG önizleme üretir.",
            "inputSchema": {
                "type": "object",
                "required": ["output_path"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_path": { "type": "string", "description": "Destination PNG file path." },
                    "width": { "type": "integer", "description": "Image width in pixels (default: 1280, range 640..2560)." },
                    "height": { "type": "integer", "description": "Image height in pixels (default: 720, range 360..1600)." }
                }
            }
        }),
        json!({
            "name": "audit_ergonomics",
            "description": "Run an NKBA kitchen ergonomics & work-triangle audit on the active room design, returning score/100, Sink-Hob-Fridge triangle legs & perimeter, issues, and passed checks. / NKBA mutfak ergonomi ve iş üçgeni denetimi yapar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "import_dxf_room",
            "description": "Parse an ASCII AutoCAD DXF room plan (LINE, LWPOLYLINE, POLYLINE) from dxf_path or dxf_content with automatic wall-layer priority and m/cm/mm scaling, optionally applying the walls to the project. / DXF dosyasından oda duvarlarını içe aktarır.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code." },
                    "dxf_path": { "type": "string", "description": "Path to an ASCII .dxf file on disk." },
                    "dxf_content": { "type": "string", "description": "Raw ASCII DXF content string (used when dxf_path is omitted)." },
                    "height_mm": { "type": "number", "description": "Optional wall ceiling height in mm (defaults to project room height)." },
                    "thickness_mm": { "type": "number", "description": "Optional wall thickness in mm (default: 150)." },
                    "apply": { "type": "boolean", "description": "If true, replaces the project's walls/dimensions and saves to SQLite. Default: false." }
                }
            }
        }),
        json!({
            "name": "manage_rooms",
            "description": "Manage multiple rooms within a single project: list all rooms, add a new room from template (I/L/U/Angled), or switch the active room and persist to SQLite. / Çok odalı projelerde oda listeleme, ekleme ve geçiş işlemlerini yönetir.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code." },
                    "action": { "type": "string", "enum": ["list", "add", "switch"], "description": "Room management operation." },
                    "name": { "type": "string", "description": "Room name for action='add'." },
                    "room_index": { "type": "integer", "description": "0-based room index for action='switch'." },
                    "shape": { "type": "string", "enum": ["I", "L", "U", "Angled"], "description": "Room shape template for action='add' (default: L)." },
                    "width": { "type": "number", "description": "Room width in mm for action='add' (default: 3800)." },
                    "depth": { "type": "number", "description": "Room depth in mm for action='add' (default: 3200)." },
                    "height": { "type": "number", "description": "Ceiling height in mm for action='add' (default: 2700)." }
                }
            }
        }),
        json!({
            "name": "export_web3d_and_gltf",
            "description": "Export a self-contained single-file offline Interactive 3D Web Quote HTML (musteri_3d_sunum.html) and/or a standards-compliant glTF 2.0 3D scene (sahne_3d.gltf) into output_dir. / İnteraktif 3D Web Teklif HTML ve glTF 2.0 sahne dosyalarını dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_dir": { "type": "string", "description": "Target directory path for exported musteri_3d_sunum.html and sahne_3d.gltf files." },
                    "format": { "type": "string", "enum": ["all", "web3d", "gltf"], "description": "Output format selection (default: all)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "run_design_copilot",
            "description": "Execute a bilingual (Turkish/English) natural-language Design Copilot command (e.g. '135 derece oda yap, blum uygula, ada ekle' or 'apply blum, enable led, add waterfall island') with optional SQLite persistence. / Doğal dil Tasarım Asistanı komutunu çalıştırır ve isteğe bağlı kaydeder.",
            "inputSchema": {
                "type": "object",
                "required": ["command"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code." },
                    "command": { "type": "string", "description": "Natural-language Turkish or English design instruction (supports comma-separated compound clauses)." },
                    "apply": { "type": "boolean", "description": "If true, persists design modifications to SQLite. Default: false (dry-run preview)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "export_fcad_and_ifc",
            "description": "Export portable checksummed .fcad project archive, standards-compliant IFC2X3 BIM (.ifc), mobile offline Installer Field Pack (.html), and UBL-TR 2.1 accounting JSON into output_dir. / Taşınabilir .fcad arşivi, IFC/BIM, mobil montaj saha paketi ve UBL-TR muhasebe çıktısını dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_dir": { "type": "string", "description": "Target directory path for exported files." },
                    "format": { "type": "string", "enum": ["all", "fcad", "ifc", "field_pack", "accounting"], "description": "Output format selection (default: all)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "run_batch_nesting",
            "description": "Run combined multi-project 2D sheet nesting across selected or all SQLite projects, reporting individual vs combined sheet totals, sheets saved, and combined utilization yield. / Çoklu proje toplu plaka yerleşimi ve tasarruf analizi yapar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional list of project IDs or codes. Omit to batch-nest all projects in SQLite."
                    }
                }
            }
        }),
        json!({
            "name": "simulate_cnc_dry_run",
            "description": "Run collision-checked CNC dry-run verification across all nested sheets for a project, checking sheet bounds, spoilboard Z-depth, optional clamp/vacuum-pod exclusion zones [x,y,w,h], and estimated cycle time. / CNC çarpışma, sınır, Z derinliği ve mengene kuru çalıştırma simülasyonu yapar.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "clamp_zones": {
                        "type": "array",
                        "items": {
                            "type": "array",
                            "items": { "type": "number" },
                            "minItems": 4,
                            "maxItems": 4
                        },
                        "description": "Optional list of clamp/vacuum-pod exclusion rectangles [x_mm, y_mm, width_mm, height_mm] on the sheet."
                    }
                }
            }
        }),
        json!({
            "name": "render_raytrace_studio",
            "description": "Render an offline pure-Rust BVH studio raytraced PNG image of the 3D room and cabinets with shadows, sky-ground GI, Fresnel reflections, and ACES tone mapping. / Yerleşik saf-Rust ışın izleyici ile stüdyo kalitesinde PNG render üretir.",
            "inputSchema": {
                "type": "object",
                "required": ["output_path"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_path": { "type": "string", "description": "Destination file path for the rendered PNG image." },
                    "width": { "type": "integer", "description": "Image width in pixels (16..2048, default: 800)." },
                    "height": { "type": "integer", "description": "Image height in pixels (16..2048, default: 480)." },
                    "samples": { "type": "integer", "description": "Anti-aliasing / soft-shadow samples per pixel (1..16, default: 2)." }
                }
            }
        }),
        json!({
            "name": "export_ar_vr_walkthrough",
            "description": "Export 1:1 scale Apple AR USDZ (.usdz), Pixar ASCII USD (.usda), and/or offline single-file WebGL 1:1 VR Walkthrough HTML (vr_gezinti.html) into output_dir. / 1:1 ölçekli Apple AR USDZ, USDA ve çevrimdışı WebGL VR Gezinti HTML dosyalarını dışa aktarır.",
            "inputSchema": {
                "type": "object",
                "required": ["output_dir"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "output_dir": { "type": "string", "description": "Target directory path for exported .usdz, .usda, and vr_gezinti.html files." },
                    "format": { "type": "string", "enum": ["all", "usdz", "usda", "vr_html"], "description": "Output format selection (default: all)." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
        json!({
            "name": "community_library_hub",
            "description": "List curated built-in manufacturer & community catalog packs (Egger, Kastamonu/Kronospan, templates, Blum/Hettich/Samet hardware) or install a pack into SQLite. / Üretici ve topluluk kütüphanesi paketlerini listeler veya SQLite'a yükler.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "install_pack"], "description": "Operation: 'list' built-in packs or 'install_pack' into SQLite." },
                    "pack_id": { "type": "string", "description": "Required pack ID when action='install_pack' (e.g. from action='list')." }
                }
            }
        }),
        json!({
            "name": "analyze_single_module",
            "description": "Run a single-module engineering analysis returning exact board area (m²), estimated weight (kg), 4-edge PVC band meters, CNC drill/groove counts, internal clear volume (liters), pro-rated material/hardware/total cost, parts & hardware summaries, and structural warnings/highlights. / Tek bir modül için mühendislik, ağırlık, bant, CNC, maliyet ve yapısal analiz raporu üretir.",
            "inputSchema": {
                "type": "object",
                "required": ["cabinet_id"],
                "properties": {
                    "project_id": { "type": "string", "description": "Optional project ID or code. Defaults to latest/first project." },
                    "cabinet_id": { "type": "string", "description": "Target cabinet ID to analyze." },
                    "lang": { "type": "string", "enum": ["en", "tr"], "description": "Optional output language override ('en' or 'tr')." }
                }
            }
        }),
    ]
}

// ============================================================
// Comprehensive Unit Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_server(tag: &str) -> (McpServer, std::path::PathBuf) {
        let db_path = std::env::temp_dir().join(format!(
            "furnicad_mcp_{}_{}.sqlite",
            tag,
            gen_id("test")
        ));
        let srv = McpServer::open(&db_path.to_string_lossy()).expect("Temp MCP DB open");
        (srv, db_path)
    }

    fn call_tool_ok(srv: &mut McpServer, id: i64, name: &str, args: Value) -> Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": args
            }
        });
        let resp = srv.handle_value(req).expect("tools/call must return response");
        assert!(
            resp.get("error").is_none(),
            "Unexpected JSON-RPC error for {}: {}",
            name,
            resp
        );
        let result = &resp["result"];
        assert_eq!(
            result["isError"].as_bool(),
            Some(false),
            "Tool '{}' returned isError=true: {}",
            name,
            result
        );
        let text = result["content"][0]["text"]
            .as_str()
            .expect("Tool text content");
        serde_json::from_str(text).expect("Tool content must be valid JSON")
    }

    #[test]
    fn test_mcp_initialize_and_tools_list() {
        let (mut srv, db_path) = temp_server("init");

        // 1. Handshake with 2024-11-05
        let init_resp = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "clientInfo": { "name": "test-client", "version": "1.0" }
                }
            }))
            .expect("initialize response");
        assert_eq!(init_resp["jsonrpc"], "2.0");
        assert_eq!(init_resp["id"], 1);
        assert_eq!(init_resp["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "furnicad-mcp");
        assert_eq!(
            init_resp["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
        assert_eq!(
            init_resp["result"]["capabilities"]["tools"]["listChanged"],
            false
        );
        assert_eq!(
            init_resp["result"]["capabilities"]["resources"]["listChanged"],
            false
        );

        // 2. Handshake with 2025-03-26 echoes 2025-03-26
        let init_2025 = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26" }
            }))
            .expect("initialize 2025 response");
        assert_eq!(init_2025["result"]["protocolVersion"], "2025-03-26");

        // 3. Ping returns {}
        let ping_resp = srv
            .handle_value(json!({ "jsonrpc": "2.0", "id": 3, "method": "ping" }))
            .expect("ping response");
        assert_eq!(ping_resp["result"], json!({}));

        // 4. tools/list returns all 27 tools with valid object inputSchema
        let tools_resp = srv
            .handle_value(json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list" }))
            .expect("tools/list response");
        let tools = tools_resp["result"]["tools"]
            .as_array()
            .expect("tools array");
        assert_eq!(tools.len(), 27, "Must expose exactly 27 FurniCAD MCP tools");

        let expected_names = [
            "list_projects",
            "get_project_summary",
            "list_catalog_categories",
            "list_materials",
            "add_cabinet",
            "update_cabinet",
            "remove_cabinet",
            "generate_auto_layout",
            "calculate_cutlist_bom",
            "check_project_health",
            "export_workshop_files",
            "export_module_drawings",
            "set_language",
            "export_roughin_blueprint",
            "capture_viewport_preview",
            "audit_ergonomics",
            "import_dxf_room",
            "manage_rooms",
            "export_web3d_and_gltf",
            "run_design_copilot",
            "export_fcad_and_ifc",
            "run_batch_nesting",
            "simulate_cnc_dry_run",
            "render_raytrace_studio",
            "export_ar_vr_walkthrough",
            "community_library_hub",
            "analyze_single_module",
        ];
        for name in expected_names {
            let t = tools
                .iter()
                .find(|t| t["name"].as_str() == Some(name))
                .unwrap_or_else(|| panic!("Missing tool '{}'", name));
            assert_eq!(t["inputSchema"]["type"], "object");
            assert!(t["description"].as_str().is_some_and(|s| !s.is_empty()));
        }

        // 5. Helper config JSON & summary consistency
        assert_eq!(tool_catalog_summary().len(), 27);
        let cfg_str = mcp_client_config_json(
            r"C:\İşler\FurniCAD\atolye-cad-rs\AtolyeCAD.exe",
            Some(r"C:\data\test.sqlite"),
        );
        let cfg_val: Value = serde_json::from_str(&cfg_str).expect("Valid config JSON");
        assert_eq!(
            cfg_val["mcpServers"]["furnicad"]["args"],
            json!(["--mcp", "--db", "C:/data/test.sqlite"])
        );

        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_full_project_crud_cutlist_and_health_flow() {
        let (mut srv, db_path) = temp_server("crud");

        // 1. list_projects
        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        assert!(projects["count"].as_u64().unwrap_or(0) >= 1);
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // 2. list_catalog_categories (all 28) & list_materials
        let catalog = call_tool_ok(&mut srv, 2, "list_catalog_categories", json!({}));
        assert_eq!(catalog["count"].as_u64(), Some(28));
        let mats = call_tool_ok(&mut srv, 3, "list_materials", json!({}));
        assert!(mats["material_count"].as_u64().unwrap_or(0) >= 6);
        assert!(mats["edge_band_count"].as_u64().unwrap_or(0) >= 3);

        // 3. add_cabinet: Hood with FrontWoodFascia
        let hood_res = call_tool_ok(
            &mut srv,
            4,
            "add_cabinet",
            json!({
                "project_id": project_id,
                "category": "Hood",
                "name": "Özel Ahşap Davlumbaz",
                "width": 700.0,
                "hood_style": "FrontWoodFascia"
            }),
        );
        let hood_id = hood_res["cabinet"]["id"].as_str().unwrap().to_string();
        assert_eq!(hood_res["cabinet"]["category"], "Hood");
        assert_eq!(
            hood_res["cabinet"]["hood_config"]["style"],
            "FrontWoodFascia"
        );

        // 4. add_cabinet: Base with VisibleLegs + MatteBlackSquare
        let base_res = call_tool_ok(
            &mut srv,
            5,
            "add_cabinet",
            json!({
                "project_id": project_id,
                "category": "Base",
                "name": "Ayaklı Alt Modül",
                "width": 600.0,
                "base_support": "VisibleLegs",
                "leg_style": "MatteBlackSquare"
            }),
        );
        let base_id = base_res["cabinet"]["id"].as_str().unwrap().to_string();
        assert_eq!(base_res["cabinet"]["base_support"], "VisibleLegs");
        assert_eq!(base_res["cabinet"]["leg_style"], "MatteBlackSquare");

        // 5. update_cabinet: move base cabinet onto cab_1 (x=75, z=75) to trigger clash reconciliation + update hood fascia
        let upd_base = call_tool_ok(
            &mut srv,
            6,
            "update_cabinet",
            json!({
                "project_id": project_id,
                "cabinet_id": base_id,
                "x": 150.0,
                "z": 75.0,
                "left_end_panel": "FrontMatch",
                "crown_mode": "JoinedRun"
            }),
        );
        assert_eq!(upd_base["cabinet"]["left_end_panel"], "FrontMatch");
        assert_eq!(upd_base["cabinet"]["crown_mode"], "JoinedRun");
        assert!(
            upd_base["clash_reconciliation"]["moved"].as_bool().unwrap_or(false)
                || !upd_base["clash_reconciliation"]["collided_with"]
                    .as_array()
                    .unwrap()
                    .is_empty(),
            "Clash reconciliation should resolve overlap with cab_1"
        );

        let upd_hood = call_tool_ok(
            &mut srv,
            7,
            "update_cabinet",
            json!({
                "project_id": project_id,
                "cabinet_id": hood_id,
                "hood_fascia_height_mm": 260.0,
                "hood_fascia_bottom_offset_mm": 25.0,
                "hood_include_side_panels": true,
                "hood_show_chimney_box": true
            }),
        );
        assert_eq!(
            upd_hood["cabinet"]["hood_config"]["fascia_height_mm"],
            260.0
        );
        assert_eq!(
            upd_hood["cabinet"]["hood_config"]["include_side_panels"],
            true
        );
        assert_eq!(
            upd_hood["cabinet"]["hood_config"]["show_chimney_box"],
            true
        );

        // 6. get_project_summary
        let summary = call_tool_ok(&mut srv, 8, "get_project_summary", json!({}));
        assert!(summary["cabinet_count"].as_u64().unwrap_or(0) >= 8);
        assert!(summary["walls"].as_array().is_some_and(|w| !w.is_empty()));

        // 7. calculate_cutlist_bom
        let bom = call_tool_ok(&mut srv, 9, "calculate_cutlist_bom", json!({}));
        assert!(bom["part_count"].as_u64().unwrap_or(0) > 20);
        assert!(bom["nesting"]["total_sheets"].as_u64().unwrap_or(0) >= 1);
        assert!(bom["cost_breakdown"]["grand_total"].as_f64().unwrap_or(0.0) > 0.0);

        // 8. check_project_health
        let health = call_tool_ok(&mut srv, 10, "check_project_health", json!({}));
        assert!(health["ready_for_production"].is_boolean());
        assert!(health["issues"].is_array());

        // 9. generate_auto_layout (kitchen preview + wardrobe preview)
        let k_layout = call_tool_ok(
            &mut srv,
            11,
            "generate_auto_layout",
            json!({
                "project_id": project_id,
                "mode": "kitchen",
                "apply": false,
                "include_upper": true,
                "include_island": false
            }),
        );
        assert_eq!(k_layout["applied"], false);
        assert!(k_layout["cabinet_count"].as_u64().unwrap_or(0) >= 3);

        let w_layout = call_tool_ok(
            &mut srv,
            12,
            "generate_auto_layout",
            json!({
                "project_id": project_id,
                "mode": "wardrobe",
                "apply": false,
                "wardrobe_door_mode": "sliding"
            }),
        );
        assert_eq!(w_layout["applied"], false);
        assert!(w_layout["cabinet_count"].as_u64().unwrap_or(0) >= 2);

        // 10. export_workshop_files (with industrial post_processor="woodwop")
        let export_dir =
            std::env::temp_dir().join(format!("furnicad_mcp_export_{}", gen_id("exp")));
        let exp = call_tool_ok(
            &mut srv,
            13,
            "export_workshop_files",
            json!({
                "project_id": project_id,
                "output_dir": export_dir.to_string_lossy(),
                "post_processor": "woodwop"
            }),
        );
        assert!(exp["file_count"].as_u64().unwrap_or(0) >= 8);
        let exp_files = exp["files"].as_array().unwrap();
        assert!(exp_files
            .iter()
            .any(|f| f.as_str().unwrap_or("").ends_with("_kesim_listesi.csv")));
        assert!(exp_files
            .iter()
            .any(|f| f.as_str().unwrap_or("").ends_with(".mpr")));
        assert!(exp_files
            .iter()
            .any(|f| f.as_str().unwrap_or("").ends_with("teklif.pdf")));

        // 10c. export_roughin_blueprint (14th MCP tool — PDF + HTML)
        let rough_dir =
            std::env::temp_dir().join(format!("furnicad_mcp_rough_{}", gen_id("rgh")));
        let rgh = call_tool_ok(
            &mut srv,
            132,
            "export_roughin_blueprint",
            json!({
                "project_id": project_id,
                "output_dir": rough_dir.to_string_lossy(),
                "format": "all"
            }),
        );
        assert_eq!(rgh["file_count"].as_u64(), Some(2));
        assert!(rgh["point_count"].as_u64().unwrap_or(0) >= 1);
        let rgh_pdf = std::fs::read(rough_dir.join("tesisat_on_hazirlik.pdf")).unwrap();
        assert!(rgh_pdf.starts_with(b"%PDF-1.4\n"));
        assert!(String::from_utf8_lossy(&rgh_pdf).trim_end().ends_with("%%EOF"));
        let rgh_html = std::fs::read_to_string(rough_dir.join("tesisat_on_hazirlik.html")).unwrap();
        assert!(rgh_html.contains("<svg "));
        let _ = std::fs::remove_dir_all(rough_dir);

        // 10b. export_module_drawings (12th MCP tool — all modules + single cabinet_id)
        let draw_dir =
            std::env::temp_dir().join(format!("furnicad_mcp_draw_{}", gen_id("drw")));
        let drw_all = call_tool_ok(
            &mut srv,
            130,
            "export_module_drawings",
            json!({
                "project_id": project_id,
                "output_dir": draw_dir.to_string_lossy(),
                "format": "all"
            }),
        );
        let mod_cnt = drw_all["module_count"].as_u64().unwrap_or(0);
        assert!(mod_cnt >= 6, "Expected >=6 modules exported, got {}", mod_cnt);
        let drw_files = drw_all["files"].as_array().unwrap();
        assert_eq!(
            drw_files.iter().filter(|f| f.as_str().unwrap_or("").ends_with(".svg")).count() as u64,
            mod_cnt
        );
        assert_eq!(
            drw_files.iter().filter(|f| f.as_str().unwrap_or("").ends_with(".dxf")).count() as u64,
            mod_cnt
        );
        assert!(drw_files
            .iter()
            .any(|f| f.as_str().unwrap_or("").ends_with("imalat_resimleri_tum_moduller.html")));

        let draw_single_dir =
            std::env::temp_dir().join(format!("furnicad_mcp_draw1_{}", gen_id("drw1")));
        let drw_one = call_tool_ok(
            &mut srv,
            131,
            "export_module_drawings",
            json!({
                "project_id": project_id,
                "cabinet_id": hood_id,
                "output_dir": draw_single_dir.to_string_lossy(),
                "format": "svg"
            }),
        );
        assert_eq!(drw_one["module_count"].as_u64(), Some(1));
        assert_eq!(drw_one["file_count"].as_u64(), Some(1));

        let _ = std::fs::remove_dir_all(draw_dir);
        let _ = std::fs::remove_dir_all(draw_single_dir);

        // 11. resources/list & resources/read
        let rlist = srv
            .handle_value(json!({ "jsonrpc": "2.0", "id": 14, "method": "resources/list" }))
            .expect("resources/list");
        assert_eq!(rlist["result"]["resources"].as_array().unwrap().len(), 3);

        for uri in [
            "furnicad://projects".to_string(),
            "furnicad://materials".to_string(),
            "furnicad://catalog".to_string(),
            format!("furnicad://project/{}", project_id),
        ] {
            let rread = srv
                .handle_value(json!({
                    "jsonrpc": "2.0",
                    "id": 15,
                    "method": "resources/read",
                    "params": { "uri": uri }
                }))
                .expect("resources/read");
            assert!(
                rread.get("error").is_none(),
                "resources/read failed for {}: {}",
                uri,
                rread
            );
            let txt = rread["result"]["contents"][0]["text"].as_str().unwrap();
            let _: Value = serde_json::from_str(txt).expect("resource JSON");
        }

        // 12. remove_cabinet
        let rem = call_tool_ok(
            &mut srv,
            16,
            "remove_cabinet",
            json!({
                "project_id": project_id,
                "cabinet_id": hood_id
            }),
        );
        assert_eq!(rem["removed_cabinet"]["id"], hood_id);
        let _ = call_tool_ok(
            &mut srv,
            17,
            "remove_cabinet",
            json!({
                "project_id": project_id,
                "cabinet_id": base_id
            }),
        );

        let _ = std::fs::remove_dir_all(export_dir);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_jsonrpc_error_handling() {
        let (mut srv, db_path) = temp_server("errors");

        // 1. Parse error (-32700)
        let bad_resp_str = srv
            .handle_line("{invalid json")
            .expect("parse error response");
        let bad_resp: Value = serde_json::from_str(&bad_resp_str).unwrap();
        assert_eq!(bad_resp["error"]["code"], ERR_PARSE_ERROR);

        // 2. Unknown method (-32601)
        let unk_method = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 10,
                "method": "nonexistent/method"
            }))
            .expect("unknown method response");
        assert_eq!(unk_method["error"]["code"], ERR_METHOD_NOT_FOUND);

        // 3. Unknown tool returns MCP tool error result (`isError: true`)
        let unk_tool = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 11,
                "method": "tools/call",
                "params": { "name": "does_not_exist", "arguments": {} }
            }))
            .expect("unknown tool response");
        assert!(unk_tool.get("error").is_none());
        assert_eq!(unk_tool["result"]["isError"], true);

        // 4. notifications/initialized emits NO response
        let notif = srv.handle_line(
            r#"{"jsonrpc":"2.0","method":"notifications/initialized","params":{}}"#,
        );
        assert!(
            notif.is_none(),
            "Notification without id must emit NO response"
        );

        // 5. Blank line emits NO response
        assert!(srv.handle_line("   \r\n").is_none());

        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_v34_preview_ergonomics_dxf_rooms_and_hardware() {
        let (mut srv, db_path) = temp_server("v34");

        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // 1. add_cabinet & update_cabinet with hardware_brand + led_channel_enabled
        let added = call_tool_ok(
            &mut srv,
            2,
            "add_cabinet",
            json!({
                "project_id": project_id,
                "category": "Wall",
                "name": "Blum LED Üst Dolap",
                "width": 800.0,
                "hardware_brand": "Blum",
                "led_channel_enabled": true
            }),
        );
        let cab_id = added["cabinet"]["id"].as_str().unwrap().to_string();
        assert_eq!(added["cabinet"]["hardware_brand"], "Blum");
        assert_eq!(added["cabinet"]["led_channel_enabled"], true);

        let updated = call_tool_ok(
            &mut srv,
            3,
            "update_cabinet",
            json!({
                "project_id": project_id,
                "cabinet_id": cab_id,
                "hardware_brand": "Hettich",
                "led_channel_enabled": false
            }),
        );
        assert_eq!(updated["cabinet"]["hardware_brand"], "Hettich");
        assert_eq!(updated["cabinet"]["led_channel_enabled"], false);

        // 2. capture_viewport_preview (15th MCP tool) -> valid PNG magic bytes!
        let png_path = std::env::temp_dir().join(format!("furnicad_prev_{}.png", gen_id("png")));
        let prev = call_tool_ok(
            &mut srv,
            4,
            "capture_viewport_preview",
            json!({
                "project_id": project_id,
                "output_path": png_path.to_string_lossy(),
                "width": 1280,
                "height": 720
            }),
        );
        assert_eq!(prev["width"].as_u64(), Some(1280));
        assert_eq!(prev["height"].as_u64(), Some(720));
        assert!(prev["file_size_bytes"].as_u64().unwrap_or(0) > 2000);
        let png_bytes = std::fs::read(&png_path).expect("read generated preview png");
        assert!(
            png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "Preview file must start with valid PNG magic bytes"
        );
        let _ = std::fs::remove_file(&png_path);

        // 3. audit_ergonomics (16th MCP tool)
        let ergo = call_tool_ok(
            &mut srv,
            5,
            "audit_ergonomics",
            json!({
                "project_id": project_id,
                "lang": "en"
            }),
        );
        assert!(ergo["score"].as_u64().is_some_and(|s| s <= 100));
        assert!(ergo["issues"].is_array());
        assert!(ergo["passed_checks"].is_array());

        // 4. manage_rooms (18th MCP tool: list -> add -> switch)
        let r_list = call_tool_ok(
            &mut srv,
            6,
            "manage_rooms",
            json!({ "project_id": project_id, "action": "list" }),
        );
        assert_eq!(r_list["room_count"].as_u64(), Some(1));
        assert_eq!(r_list["active_room_idx"].as_u64(), Some(0));

        let r_add = call_tool_ok(
            &mut srv,
            7,
            "manage_rooms",
            json!({
                "project_id": project_id,
                "action": "add",
                "name": "Yatak Odası",
                "shape": "I",
                "width": 3600.0,
                "depth": 2800.0,
                "height": 2650.0
            }),
        );
        assert_eq!(r_add["room_count"].as_u64(), Some(2));
        assert_eq!(r_add["active_room_idx"].as_u64(), Some(1));
        assert_eq!(r_add["added_room_index"].as_u64(), Some(1));

        // 5. import_dxf_room (17th MCP tool: preview & apply on Room 2)
        let dxf_sample = "\
0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\nA-WALL\n70\n1\n\
10\n0.0\n20\n0.0\n\
10\n4.2\n20\n0.0\n\
10\n4.2\n20\n3.4\n\
10\n0.0\n20\n3.4\n\
0\nENDSEC\n0\nEOF\n";
        let dxf_imp = call_tool_ok(
            &mut srv,
            8,
            "import_dxf_room",
            json!({
                "project_id": project_id,
                "dxf_content": dxf_sample,
                "apply": true
            }),
        );
        assert_eq!(dxf_imp["applied"], true);
        assert_eq!(dxf_imp["wall_count"].as_u64(), Some(4));
        assert!((dxf_imp["width_mm"].as_f64().unwrap_or(0.0) - 4200.0).abs() < 1.0);

        // Switch back to Room 0 and verify original kitchen room is intact!
        let r_sw = call_tool_ok(
            &mut srv,
            9,
            "manage_rooms",
            json!({ "project_id": project_id, "action": "switch", "room_index": 0 }),
        );
        assert_eq!(r_sw["active_room_idx"].as_u64(), Some(0));
        assert!(r_sw["rooms"][0]["cabinet_count"].as_u64().unwrap_or(0) >= 6);

        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_v40_web3d_gltf_and_design_copilot() {
        let (mut srv, db_path) = temp_server("v40");

        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // 1. Tool 19: export_web3d_and_gltf (format = "all")
        let out_dir = std::env::temp_dir().join(format!("furnicad_v40_3d_{}", gen_id("3d")));
        let exp = call_tool_ok(
            &mut srv,
            2,
            "export_web3d_and_gltf",
            json!({
                "project_id": project_id,
                "output_dir": out_dir.to_string_lossy(),
                "format": "all"
            }),
        );
        assert_eq!(exp["file_count"].as_u64(), Some(2));
        assert!(exp["web3d_bytes"].as_u64().unwrap_or(0) > 2000);
        assert!(exp["gltf_bytes"].as_u64().unwrap_or(0) > 1000);

        let html_path = out_dir.join("musteri_3d_sunum.html");
        let gltf_path = out_dir.join("sahne_3d.gltf");
        let html = std::fs::read_to_string(&html_path).expect("read musteri_3d_sunum.html");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("<canvas"));
        assert!(!html.contains("cdn."));

        let gltf_raw = std::fs::read_to_string(&gltf_path).expect("read sahne_3d.gltf");
        let gltf_json: Value = serde_json::from_str(&gltf_raw).expect("valid glTF 2.0 JSON");
        assert_eq!(gltf_json["asset"]["version"], "2.0");
        assert!(gltf_json["nodes"].as_array().is_some_and(|n| !n.is_empty()));
        assert!(gltf_json["buffers"][0]["uri"]
            .as_str()
            .is_some_and(|u| u.starts_with("data:application/octet-stream;base64,")));

        let _ = std::fs::remove_dir_all(&out_dir);

        // 2. Tool 20: run_design_copilot (dry-run preview then persisted apply)
        let before_cnt = call_tool_ok(
            &mut srv,
            3,
            "get_project_summary",
            json!({ "project_id": project_id }),
        )["cabinet_count"]
            .as_u64()
            .unwrap_or(0);

        let cop_dry = call_tool_ok(
            &mut srv,
            4,
            "run_design_copilot",
            json!({
                "project_id": project_id,
                "command": "blum uygula, gola uygula, şelale ada ekle",
                "apply": false
            }),
        );
        assert_eq!(cop_dry["handled"], true);
        assert_eq!(cop_dry["modified_design"], true);
        assert_eq!(cop_dry["applied"], false);
        assert_eq!(cop_dry["cabinet_count"].as_u64(), Some(before_cnt + 1));

        // Dry run must NOT have modified SQLite
        let still_cnt = call_tool_ok(
            &mut srv,
            5,
            "get_project_summary",
            json!({ "project_id": project_id }),
        )["cabinet_count"]
            .as_u64()
            .unwrap_or(0);
        assert_eq!(still_cnt, before_cnt);

        // Now apply: true -> persists to SQLite!
        let cop_apply = call_tool_ok(
            &mut srv,
            6,
            "run_design_copilot",
            json!({
                "project_id": project_id,
                "command": "add waterfall island, apply blum, ergonomics",
                "apply": true,
                "lang": "en"
            }),
        );
        assert_eq!(cop_apply["handled"], true);
        assert_eq!(cop_apply["modified_design"], true);
        assert_eq!(cop_apply["applied"], true);
        assert!(cop_apply["actions"].as_array().is_some_and(|a| a.len() >= 3));

        let after_summary = call_tool_ok(
            &mut srv,
            7,
            "get_project_summary",
            json!({ "project_id": project_id }),
        );
        assert_eq!(
            after_summary["cabinet_count"].as_u64(),
            Some(before_cnt + 1)
        );
        assert!(after_summary["cabinets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["hardware_brand"] == "Blum"));

        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_v50_fcad_ifc_batch_nesting_cnc_dry_run_and_raytrace() {
        let (mut srv, db_path) = temp_server("v50");

        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // 1. Tool 21: export_fcad_and_ifc (format = "all")
        let out_dir = std::env::temp_dir().join(format!("furnicad_v50_eco_{}", gen_id("eco")));
        let exp = call_tool_ok(
            &mut srv,
            2,
            "export_fcad_and_ifc",
            json!({
                "project_id": project_id,
                "output_dir": out_dir.to_string_lossy(),
                "format": "all"
            }),
        );
        assert_eq!(exp["file_count"].as_u64(), Some(4));
        assert!(exp["fcad_bytes"].as_u64().unwrap_or(0) > 500);
        assert!(exp["ifc_bytes"].as_u64().unwrap_or(0) > 500);
        assert!(exp["field_pack_bytes"].as_u64().unwrap_or(0) > 500);
        assert!(exp["accounting_bytes"].as_u64().unwrap_or(0) > 300);

        let files = exp["files"].as_array().expect("files array");
        let fcad_path = files
            .iter()
            .filter_map(|v| v.as_str())
            .find(|s| s.ends_with(".fcad"))
            .expect("fcad path");
        let ifc_path = files
            .iter()
            .filter_map(|v| v.as_str())
            .find(|s| s.ends_with(".ifc"))
            .expect("ifc path");
        let fcad_raw = std::fs::read(fcad_path).expect("read .fcad");
        let restored = crate::core::fcad_archive::import_fcad_bytes(&fcad_raw)
            .expect("valid .fcad checksum & payload");
        assert_eq!(restored.project.id, project_id);

        let ifc_text = std::fs::read_to_string(ifc_path).expect("read .ifc");
        assert!(ifc_text.contains("ISO-10303-21;"));
        assert!(ifc_text.contains("IFCPROJECT"));
        assert!(ifc_text.contains("IFCFURNISHINGELEMENT"));

        // 2. Tool 22: run_batch_nesting
        let batch = call_tool_ok(&mut srv, 3, "run_batch_nesting", json!({}));
        assert!(batch["project_count"].as_u64().unwrap_or(0) >= 1);
        assert!(batch["total_parts"].as_u64().unwrap_or(0) > 0);
        assert!(batch["batched_sheets_total"].as_u64().unwrap_or(0) >= 1);

        // 3. Tool 23: simulate_cnc_dry_run (clean, then with colliding clamp zone)
        let dry_clean = call_tool_ok(
            &mut srv,
            4,
            "simulate_cnc_dry_run",
            json!({ "project_id": project_id }),
        );
        assert!(dry_clean["sheet_count"].as_u64().unwrap_or(0) >= 1);
        assert_eq!(dry_clean["all_safe_to_cut"], true);
        assert_eq!(dry_clean["total_issues"].as_u64(), Some(0));

        let dry_clash = call_tool_ok(
            &mut srv,
            5,
            "simulate_cnc_dry_run",
            json!({
                "project_id": project_id,
                "clamp_zones": [[0.0, 0.0, 1200.0, 1200.0]]
            }),
        );
        assert_eq!(dry_clash["all_safe_to_cut"], false);
        assert!(dry_clash["total_issues"].as_u64().unwrap_or(0) > 0);

        // 4. Tool 24: render_raytrace_studio (fast 160x90 1-sample PNG check)
        let png_path = out_dir.join("studio_raytrace_test.png");
        let rt = call_tool_ok(
            &mut srv,
            6,
            "render_raytrace_studio",
            json!({
                "project_id": project_id,
                "output_path": png_path.to_string_lossy(),
                "width": 160,
                "height": 90,
                "samples": 1
            }),
        );
        assert_eq!(rt["width"].as_u64(), Some(160));
        assert_eq!(rt["height"].as_u64(), Some(90));
        assert!(rt["bytes_written"].as_u64().unwrap_or(0) > 256);
        let png_bytes = std::fs::read(&png_path).expect("read rendered PNG");
        assert_eq!(&png_bytes[0..8], b"\x89PNG\r\n\x1a\n");

        let _ = std::fs::remove_dir_all(&out_dir);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_v51_ar_vr_walkthrough_and_community_library_hub() {
        let (mut srv, db_path) = temp_server("v51");

        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // 1. Tool 25: export_ar_vr_walkthrough (format = "all")
        let out_dir = std::env::temp_dir().join(format!("furnicad_v51_arvr_{}", gen_id("arvr")));
        let arvr = call_tool_ok(
            &mut srv,
            2,
            "export_ar_vr_walkthrough",
            json!({
                "project_id": project_id,
                "output_dir": out_dir.to_string_lossy(),
                "format": "all"
            }),
        );
        assert_eq!(arvr["file_count"].as_u64(), Some(3));
        assert!(arvr["usdz_bytes"].as_u64().unwrap_or(0) > 500);
        assert!(arvr["usda_bytes"].as_u64().unwrap_or(0) > 500);
        assert!(arvr["vr_html_bytes"].as_u64().unwrap_or(0) > 1500);

        let files = arvr["files"].as_array().expect("files array");
        let usdz_path = files
            .iter()
            .filter_map(|v| v.as_str())
            .find(|s| s.ends_with(".usdz"))
            .expect("usdz path");
        let usda_path = files
            .iter()
            .filter_map(|v| v.as_str())
            .find(|s| s.ends_with(".usda"))
            .expect("usda path");
        let vr_path = files
            .iter()
            .filter_map(|v| v.as_str())
            .find(|s| s.ends_with("vr_gezinti.html"))
            .expect("vr_gezinti.html path");

        let usdz_raw = std::fs::read(usdz_path).expect("read .usdz");
        assert_eq!(&usdz_raw[0..4], b"PK\x03\x04", "USDZ must start with ZIP magic");
        let usda_txt = std::fs::read_to_string(usda_path).expect("read .usda");
        assert!(usda_txt.starts_with("#usda 1.0"), "USDA must start with #usda 1.0");
        let vr_html = std::fs::read_to_string(vr_path).expect("read vr_gezinti.html");
        assert!(vr_html.contains("EYE_HEIGHT") && vr_html.contains("<canvas"));

        // 2. Tool 26: community_library_hub (list + idempotent install_pack)
        let listed = call_tool_ok(
            &mut srv,
            3,
            "community_library_hub",
            json!({ "action": "list" }),
        );
        let packs = listed["packs"].as_array().expect("packs array");
        assert!(packs.len() >= 4, "Expected at least 4 curated built-in packs");
        let first_pack_id = packs[0]["id"].as_str().expect("first pack id").to_string();

        let inst1 = call_tool_ok(
            &mut srv,
            4,
            "community_library_hub",
            json!({ "action": "install_pack", "pack_id": first_pack_id }),
        );
        assert_eq!(inst1["installed"], true);
        let added_first =
            inst1["materials_added"].as_u64().unwrap_or(0) + inst1["templates_added"].as_u64().unwrap_or(0);
        assert!(added_first > 0, "First install of built-in pack must add items");

        let inst2 = call_tool_ok(
            &mut srv,
            5,
            "community_library_hub",
            json!({ "action": "install_pack", "pack_id": first_pack_id }),
        );
        assert_eq!(inst2["materials_added"].as_u64(), Some(0));
        assert_eq!(inst2["templates_added"].as_u64(), Some(0));

        let _ = std::fs::remove_dir_all(&out_dir);
        let _ = std::fs::remove_file(db_path);
    }

    #[test]
    fn test_mcp_v52_analyze_single_module() {
        let (mut srv, db_path) = temp_server("v52");

        let projects = call_tool_ok(&mut srv, 1, "list_projects", json!({}));
        let project_id = projects["projects"][0]["id"]
            .as_str()
            .expect("project_id")
            .to_string();

        // Add a wide cabinet with shelf_count=2, Blum hardware, LED channel
        let added = call_tool_ok(
            &mut srv,
            2,
            "add_cabinet",
            json!({
                "project_id": project_id,
                "category": "Base",
                "name": "Geniş Analiz Dolabı",
                "width": 1100.0,
                "shelf_count": 2,
                "hardware_brand": "Blum",
                "led_channel_enabled": true
            }),
        );
        let cab_id = added["cabinet"]["id"].as_str().expect("cab_id").to_string();

        // 1. Call analyze_single_module in English
        let rep_en = call_tool_ok(
            &mut srv,
            3,
            "analyze_single_module",
            json!({
                "project_id": project_id,
                "cabinet_id": cab_id,
                "lang": "en"
            }),
        );
        assert_eq!(rep_en["module_id"], cab_id);
        assert_eq!(rep_en["module_name"], "Geniş Analiz Dolabı");
        assert_eq!(rep_en["category_label"], "Base Cabinet (Double Door)");
        assert_eq!(rep_en["dims_mm"][0], 1100.0);
        assert!(rep_en["internal_volume_liters"].as_f64().unwrap_or(0.0) > 200.0);
        assert!(rep_en["total_board_area_m2"].as_f64().unwrap_or(0.0) > 2.0);
        assert!(rep_en["total_pvc_band_m"].as_f64().unwrap_or(0.0) > 5.0);
        assert!(rep_en["est_weight_kg"].as_f64().unwrap_or(0.0) > 20.0);
        assert!(rep_en["part_count"].as_u64().unwrap_or(0) >= 4);
        assert!(rep_en["total_piece_qty"].as_u64().unwrap_or(0) >= 6);
        assert!(rep_en["est_total_cost"].as_f64().unwrap_or(0.0) > 0.0);
        assert!(rep_en["parts_summary"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(rep_en["hardware_summary"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(rep_en["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap_or("").contains("850")));
        assert!(rep_en["highlights"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h.as_str().unwrap_or("").contains("Blum")));

        // 2. Call analyze_single_module in Turkish
        let rep_tr = call_tool_ok(
            &mut srv,
            4,
            "analyze_single_module",
            json!({
                "project_id": project_id,
                "cabinet_id": cab_id,
                "lang": "tr"
            }),
        );
        assert_eq!(rep_tr["category_label"], "Alt Dolap (Çift Kapak)");
        assert!(rep_tr["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap_or("").contains("raf")));

        // 3. Unknown cabinet_id returns MCP tool error (`isError: true`)
        let missing = srv
            .handle_value(json!({
                "jsonrpc": "2.0",
                "id": 5,
                "method": "tools/call",
                "params": {
                    "name": "analyze_single_module",
                    "arguments": { "project_id": project_id, "cabinet_id": "nonexistent_cab" }
                }
            }))
            .expect("missing cab response");
        assert_eq!(missing["result"]["isError"], true);

        let _ = std::fs::remove_file(db_path);
    }
}
