use crate::core::cabinet_engine::{create_cabinet_from_preset, preset_defaults};
use crate::core::cost_engine::build_manufacturing_bundle;
use crate::core::i18n::{current_lang, is_en, set_lang, tr, AppLang, LangGuard};
use crate::core::kitchen_generator::{
    generate_kitchen_layout, generate_wardrobe_layout, KitchenGeneratorConfig, WardrobeDoorMode,
    WardrobeGeneratorConfig,
};
use crate::core::material_resolver::{diagnose_project_materials, MaterialStatus};
use crate::core::module_drawing::{
    build_module_drawing_spec, collect_roughin_points, export_all_module_drawings_html,
    export_module_drawing_dxf, export_module_drawing_svg, export_roughin_html,
};
use crate::core::report_export::{export_workshop_pack, sanitize_filename_part};
use crate::core::room_engine::{
    cabinet_world_aabb, detect_wall_corners, find_available_corner, generate_auto_trim,
    placement_reconcile_notice, reconcile_cabinet_after_edit, resolve_cabinet_placement,
    wall_fixture_world_box, wall_geom_info, wall_inner_span, wall_length, PlacementResolution,
};
use crate::core::types::*;
use crate::core::vector_pdf::export_roughin_pdf;
use crate::db::database::AppDatabase;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::Path;

pub const MCP_SERVER_NAME: &str = "furnicad-mcp";
pub const MCP_SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 2] = ["2024-11-05", "2025-03-26"];

const ERR_PARSE_ERROR: i64 = -32700;
const ERR_INVALID_REQUEST: i64 = -32600;
const ERR_METHOD_NOT_FOUND: i64 = -32601;
const ERR_INVALID_PARAMS: i64 = -32602;
const ERR_INTERNAL_ERROR: i64 = -32603;

/// Returns a localized summary of all 14 FurniCAD MCP tools for the GUI dialog and `--mcp-info`.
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

        let bundle = build_manufacturing_bundle(
            &prj,
            &self.db.materials,
            &self.db.bands,
            &self.db.hardware,
            &self.db.settings,
            mode,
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

// ============================================================
// MCP Tools JSON Schema Definitions (All 14 Bilingual Tools)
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

        // 4. tools/list returns all 14 tools with valid object inputSchema
        let tools_resp = srv
            .handle_value(json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list" }))
            .expect("tools/list response");
        let tools = tools_resp["result"]["tools"]
            .as_array()
            .expect("tools array");
        assert_eq!(tools.len(), 14, "Must expose exactly 14 FurniCAD MCP tools");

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
        assert_eq!(tool_catalog_summary().len(), 14);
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
}
