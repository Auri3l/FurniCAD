use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::cost_engine::build_manufacturing_bundle;
use crate::core::custom_solid::solid_preset;
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use rusqlite::{params, Connection, Params};
use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;

pub const CURRENT_SCHEMA_VERSION: i32 = 2;

pub struct AppDatabase {
    conn: Connection,
    pub db_path: String,
    pub last_db_error: Option<String>,
    pub settings: WorkshopSettings,
    pub materials: Vec<MaterialItem>,
    pub bands: Vec<EdgeBandItem>,
    pub hardware: Vec<HardwareItem>,
    pub tools: Vec<CncTool>,
    pub accounts: Vec<AccountRecord>,
    pub projects: Vec<ProjectRecord>,
    pub revisions: Vec<QuoteRevision>,
    pub cash: Vec<CashTx>,
    pub movements: Vec<StockMovement>,
    pub orders: Vec<PurchaseOrder>,
    pub employees: Vec<EmployeeRecord>,
    pub emp_logs: Vec<EmployeeLog>,
    pub work_orders: Vec<WorkOrder>,
    pub offcuts: Vec<OffcutItem>,
    pub part_tracks: Vec<PartTrackRecord>,
    pub user_templates: Vec<UserCabinetTemplate>,
    pub approval_logs: Vec<ClientApprovalLog>,
}

const PRAGMA_INIT: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
PRAGMA foreign_keys = ON;
"#;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS kv_json (
    table_name TEXT NOT NULL,
    id TEXT NOT NULL,
    json TEXT NOT NULL,
    PRIMARY KEY (table_name, id)
);
PRAGMA user_version = 1;
"#;

const MIGRATION_V2: &str = r#"
CREATE INDEX IF NOT EXISTS idx_kv_json_table_name ON kv_json (table_name);
CREATE TABLE IF NOT EXISTS db_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
INSERT OR REPLACE INTO db_meta (key, value) VALUES ('schema_version', '2');
PRAGMA user_version = 2;
"#;

fn upsert_sorted<T>(vec: &mut Vec<T>, item: T, id_of: impl Fn(&T) -> &str) {
    let target_id = id_of(&item).to_string();
    match vec.binary_search_by(|x| id_of(x).cmp(target_id.as_str())) {
        Ok(idx) => vec[idx] = item,
        Err(idx) => vec.insert(idx, item),
    }
}

impl AppDatabase {
    pub fn open(path: &str) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        conn.execute_batch(PRAGMA_INIT).map_err(|e| e.to_string())?;
        let mut db = Self {
            conn,
            db_path: path.to_string(),
            last_db_error: None,
            settings: default_settings(),
            materials: vec![],
            bands: vec![],
            hardware: vec![],
            tools: vec![],
            accounts: vec![],
            projects: vec![],
            revisions: vec![],
            cash: vec![],
            movements: vec![],
            orders: vec![],
            employees: vec![],
            emp_logs: vec![],
            work_orders: vec![],
            offcuts: vec![],
            part_tracks: vec![],
            user_templates: vec![],
            approval_logs: vec![],
        };
        db.run_migrations()?;
        db.load_all();
        if db.materials.is_empty() {
            db.seed_defaults();
        } else {
            db.ensure_catalog_defaults();
        }
        Ok(db)
    }

    /// Idempotent schema migration runner using SQLite `PRAGMA user_version`.
    /// Safely upgrades v0 -> v1 -> v2 without losing any existing rows.
    pub fn run_migrations(&self) -> Result<(), String> {
        let mut version: i32 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .map_err(|e| format!("Failed reading PRAGMA user_version: {}", e))?;

        if version >= CURRENT_SCHEMA_VERSION {
            return Ok(());
        }
        if version < 1 {
            self.exec_migration_tx(MIGRATION_V1)
                .map_err(|e| format!("Migration v0->v1 failed: {}", e))?;
            version = 1;
        }
        if version < CURRENT_SCHEMA_VERSION {
            self.exec_migration_tx(MIGRATION_V2)
                .map_err(|e| format!("Migration v1->v2 failed: {}", e))?;
        }
        Ok(())
    }

    fn exec_migration_tx(&self, sql: &str) -> Result<(), String> {
        self.conn
            .execute_batch("BEGIN IMMEDIATE;")
            .map_err(|e| e.to_string())?;
        if let Err(e) = self.conn.execute_batch(sql) {
            let _ = self.conn.execute_batch("ROLLBACK;");
            return Err(e.to_string());
        }
        self.conn
            .execute_batch("COMMIT;")
            .map_err(|e| {
                let _ = self.conn.execute_batch("ROLLBACK;");
                e.to_string()
            })
    }

    fn exec_checked<P: Params>(&mut self, sql: &str, params: P) -> Result<usize, String> {
        match self.conn.execute(sql, params) {
            Ok(changed) => {
                self.last_db_error = None;
                Ok(changed)
            }
            Err(e) => {
                let msg = format!("SQLite error: {}", e);
                eprintln!("[AppDatabase] {} | sql={}", msg, sql);
                self.last_db_error = Some(msg.clone());
                Err(msg)
            }
        }
    }

    fn run_in_tx<T, F>(&mut self, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut Self) -> Result<T, String>,
    {
        self.exec_checked("BEGIN IMMEDIATE", [])?;
        match f(self) {
            Ok(val) => {
                if let Err(e) = self.exec_checked("COMMIT", []) {
                    if let Err(rb_err) = self.conn.execute_batch("ROLLBACK;") {
                        eprintln!("[AppDatabase] ROLLBACK after COMMIT error failed: {}", rb_err);
                    }
                    self.last_db_error = Some(e.clone());
                    Err(e)
                } else {
                    self.last_db_error = None;
                    Ok(val)
                }
            }
            Err(e) => {
                if let Err(rb_err) = self.conn.execute_batch("ROLLBACK;") {
                    eprintln!("[AppDatabase] ROLLBACK failed: {}", rb_err);
                }
                self.last_db_error = Some(e.clone());
                Err(e)
            }
        }
    }

    fn ensure_catalog_defaults(&mut self) {
        let glass_mats = [
            MaterialItem { id: "mat_cam_6".into(), code: "CAM-06-SEF".into(), name: "6mm Temperli Şeffaf Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2400.0, sale_price: 3100.0, stock_qty: 10.0, min_stock_qty: 3.0, color: [175, 220, 238, 120], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.9, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_cam_fume_6".into(), code: "CAM-06-FME".into(), name: "6mm Füme Temperli Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2850.0, sale_price: 3650.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [80, 92, 108, 145], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.9, matched_edge_band_id: String::new() },
        ];
        let missing_mats: Vec<MaterialItem> = glass_mats
            .into_iter()
            .filter(|m| !self.materials.iter().any(|x| x.id == m.id))
            .collect();

        let glass_hw = HardwareItem { id: "hw_cam_raf_tutucu".into(), code: "CMR-06".into(), name: "Cam Raf Tutucu Pimi".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 10.0, sale_price: 18.0, stock_qty: 200.0, min_stock_qty: 50.0, currency: String::new() };
        let missing_hw = !self.hardware.iter().any(|x| x.id == glass_hw.id);

        if missing_mats.is_empty() && !missing_hw {
            return;
        }

        let res = self.run_in_tx(|db| {
            for m in &missing_mats {
                db.put_checked("materials", &m.id, m)?;
            }
            if missing_hw {
                db.put_checked("hardware", &glass_hw.id, &glass_hw)?;
            }
            Ok(())
        });

        if res.is_ok() {
            for m in missing_mats {
                upsert_sorted(&mut self.materials, m, |x| &x.id);
            }
            if missing_hw {
                upsert_sorted(&mut self.hardware, glass_hw, |x| &x.id);
            }
        }
    }

    fn put_checked<T: Serialize>(&mut self, tbl: &str, id: &str, val: &T) -> Result<(), String> {
        let json = serde_json::to_string(val).map_err(|e| {
            let msg = format!("JSON serialize error ({}:{}): {}", tbl, id, e);
            eprintln!("[AppDatabase] {}", msg);
            self.last_db_error = Some(msg.clone());
            msg
        })?;
        self.exec_checked(
            "INSERT OR REPLACE INTO kv_json (table_name, id, json) VALUES (?1, ?2, ?3)",
            params![tbl, id, json],
        )?;
        Ok(())
    }

    fn put<T: Serialize>(&mut self, tbl: &str, id: &str, val: &T) -> bool {
        self.put_checked(tbl, id, val).is_ok()
    }

    fn del(&mut self, tbl: &str, id: &str) -> bool {
        self.exec_checked(
            "DELETE FROM kv_json WHERE table_name=?1 AND id=?2",
            params![tbl, id],
        )
        .is_ok()
    }

    fn get_all<T: DeserializeOwned>(&self, tbl: &str) -> Vec<T> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self
            .conn
            .prepare("SELECT json FROM kv_json WHERE table_name=?1 ORDER BY id")
        {
            if let Ok(rows) = stmt.query_map(params![tbl], |r| r.get::<_, String>(0)) {
                for j in rows.flatten() {
                    if let Ok(v) = serde_json::from_str::<T>(&j) {
                        out.push(v);
                    }
                }
            }
        }
        out
    }

    pub fn load_all(&mut self) {
        if let Ok(j) = self.conn.query_row(
            "SELECT json FROM kv_json WHERE table_name='settings' AND id='main'",
            [],
            |r| r.get::<_, String>(0),
        ) {
            if let Ok(s) = serde_json::from_str::<WorkshopSettings>(&j) {
                self.settings = s;
            }
        }
        self.materials = self.get_all("materials");
        self.bands = self.get_all("edge_bands");
        self.hardware = self.get_all("hardware");
        self.tools = self.get_all("cnc_tools");
        self.accounts = self.get_all("accounts");
        self.projects = self.get_all("projects");
        self.revisions = self.get_all("quote_revisions");
        self.cash = self.get_all("cash_tx");
        self.movements = self.get_all("stock_mv");
        self.orders = self.get_all("purchase_orders");
        self.employees = self.get_all("employees");
        self.emp_logs = self.get_all("emp_logs");
        self.work_orders = self.get_all("work_orders");
        self.offcuts = self.get_all("offcuts");
        self.part_tracks = self.get_all("part_tracks");
        self.user_templates = self.get_all("user_templates");
        self.approval_logs = self.get_all("approval_logs");
    }

    pub fn seed_defaults(&mut self) {
        let today = today_iso();
        let settings = default_settings();

        let mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "SNT-18-BYZ".into(), name: "18mm Parlak Beyaz Suntalam".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1350.0, sale_price: 1650.0, stock_qty: 28.0, min_stock_qty: 10.0, color: [232, 234, 238, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.45, matched_edge_band_id: "band_beyaz_04".into() },
            MaterialItem { id: "mat_antrasit_mdf".into(), code: "MDF-18-ANT".into(), name: "18mm Mat Antrasit MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2100.0, sale_price: 2550.0, stock_qty: 16.0, min_stock_qty: 6.0, color: [60, 68, 80, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.15, matched_edge_band_id: "band_antrasit_08".into() },
            MaterialItem { id: "mat_mese_mdf".into(), code: "MDF-18-MSE".into(), name: "18mm Doğal Meşe MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2250.0, sale_price: 2700.0, stock_qty: 12.0, min_stock_qty: 5.0, color: [184, 139, 88, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.22, matched_edge_band_id: "band_mese_08".into() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "MDF-08-ARK".into(), name: "8mm Beyaz MDFLAM Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 820.0, sale_price: 1050.0, stock_qty: 22.0, min_stock_qty: 8.0, color: [217, 220, 226, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_masif_mese".into(), code: "MSF-36-MSE".into(), name: "36mm Masif Meşe Lamine Panel".into(), category: "masif".into(), thickness: 36.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 8900.0, sale_price: 11200.0, stock_qty: 5.0, min_stock_qty: 2.0, color: [156, 107, 59, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.28, matched_edge_band_id: "band_mese_08".into() },
            MaterialItem { id: "mat_kontrplak_18".into(), code: "KNT-18-HUS".into(), name: "18mm Huş Kontrplak (Marin)".into(), category: "kontrplak".into(), thickness: 18.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 2650.0, sale_price: 3200.0, stock_qty: 9.0, min_stock_qty: 4.0, color: [213, 178, 131, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.20, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_cam_6".into(), code: "CAM-06-SEF".into(), name: "6mm Temperli Şeffaf Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2400.0, sale_price: 3100.0, stock_qty: 10.0, min_stock_qty: 3.0, color: [175, 220, 238, 120], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.90, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_cam_fume_6".into(), code: "CAM-06-FME".into(), name: "6mm Füme Temperli Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2850.0, sale_price: 3650.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [80, 92, 108, 145], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.90, matched_edge_band_id: String::new() },
        ];

        let bands = vec![
            EdgeBandItem { id: "band_beyaz_04".into(), code: "PVC-04-BYZ".into(), name: "0.4mm Beyaz PVC Bant".into(), thickness: 0.4, width_mm: 22.0, purchase_price_per_m: 4.5, sale_price_per_m: 8.0, stock_meters: 600.0, min_stock_meters: 150.0, color: [241, 245, 249, 255] },
            EdgeBandItem { id: "band_antrasit_08".into(), code: "PVC-08-ANT".into(), name: "0.8mm Antrasit PVC Bant".into(), thickness: 0.8, width_mm: 22.0, purchase_price_per_m: 9.0, sale_price_per_m: 15.0, stock_meters: 420.0, min_stock_meters: 100.0, color: [51, 65, 85, 255] },
            EdgeBandItem { id: "band_mese_08".into(), code: "PVC-08-MSE".into(), name: "0.8mm Meşe PVC Bant".into(), thickness: 0.8, width_mm: 22.0, purchase_price_per_m: 9.5, sale_price_per_m: 16.0, stock_meters: 310.0, min_stock_meters: 100.0, color: [184, 139, 88, 255] },
        ];

        let hws = vec![
            HardwareItem { id: "hw_mentese_frenli".into(), code: "MNT-35".into(), name: "Frenli Tas Menteşe (Ø35)".into(), category: "mentese".into(), unit: "adet".into(), purchase_price: 48.0, sale_price: 80.0, stock_qty: 240.0, min_stock_qty: 60.0, currency: String::new() },
            HardwareItem { id: "hw_mentese_kose_165".into(), code: "MNT-165".into(), name: "Köşe / Katlanır Menteşe (165°)".into(), category: "mentese".into(), unit: "adet".into(), purchase_price: 72.0, sale_price: 110.0, stock_qty: 40.0, min_stock_qty: 12.0, currency: String::new() },
            HardwareItem { id: "hw_tandem_ray".into(), code: "RAY-50".into(), name: "Frenli Gizli Tandem Ray".into(), category: "ray".into(), unit: "takim".into(), purchase_price: 410.0, sale_price: 620.0, stock_qty: 45.0, min_stock_qty: 15.0, currency: String::new() },
            HardwareItem { id: "hw_minifix".into(), code: "MNF-15".into(), name: "Minifix Bağlantı Takımı".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 6.5, sale_price: 12.0, stock_qty: 1200.0, min_stock_qty: 300.0, currency: String::new() },
            HardwareItem { id: "hw_kavela".into(), code: "KVL-08".into(), name: "Ahşap Kavela (8×35mm)".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 1.2, sale_price: 2.5, stock_qty: 2500.0, min_stock_qty: 500.0, currency: String::new() },
            HardwareItem { id: "hw_raf_pimi".into(), code: "RFP-05".into(), name: "Metal Raf Pimi (Ø5mm)".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 2.0, sale_price: 4.0, stock_qty: 800.0, min_stock_qty: 200.0, currency: String::new() },
            HardwareItem { id: "hw_cam_raf_tutucu".into(), code: "CMR-06".into(), name: "Cam Raf Tutucu Pimi".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 10.0, sale_price: 18.0, stock_qty: 200.0, min_stock_qty: 50.0, currency: String::new() },
            HardwareItem { id: "hw_kulp_160".into(), code: "KLP-160".into(), name: "Mat Siyah Profil Kulp (160mm)".into(), category: "kulp".into(), unit: "adet".into(), purchase_price: 65.0, sale_price: 110.0, stock_qty: 90.0, min_stock_qty: 25.0, currency: String::new() },
            HardwareItem { id: "hw_baza_ayagi".into(), code: "AYK-10".into(), name: "Ayarlı Baza Ayağı (10cm)".into(), category: "ayak".into(), unit: "adet".into(), purchase_price: 14.0, sale_price: 25.0, stock_qty: 300.0, min_stock_qty: 80.0, currency: String::new() },
        ];

        let tools = vec![
            CncTool { id: "t1".into(), tool_number: 1, name: "8mm Kompresyon Kesim".into(), tool_type: 0, diameter: 8.0, spindle_rpm: 18000, feed_rate: 4500.0, plunge_rate: 1200.0, step_down: 6.5 },
            CncTool { id: "t2".into(), tool_number: 2, name: "8mm Kanal Frezesi".into(), tool_type: 2, diameter: 8.0, spindle_rpm: 16000, feed_rate: 3500.0, plunge_rate: 1000.0, step_down: 8.0 },
            CncTool { id: "t3".into(), tool_number: 3, name: "8mm Delik Matkabı".into(), tool_type: 1, diameter: 8.0, spindle_rpm: 12000, feed_rate: 1500.0, plunge_rate: 900.0, step_down: 12.0 },
        ];

        let acc_cust = AccountRecord { id: "acc_cust_1".into(), code: "MUS-001".into(), name: "Ahmet Yılmaz (Konut)".into(), acc_type: 0, contact_person: "Ahmet Yılmaz".into(), phone: "0532 111 22 33".into(), email: "ahmet@ornek.com".into(), address: "Özlüce / Bursa".into(), balance: 45000.0, created_at: today.clone() };
        let acc_sup = AccountRecord { id: "acc_sup_1".into(), code: "TED-001".into(), name: "Yıldız Orman Ürünleri".into(), acc_type: 1, contact_person: "Kemal Demir".into(), phone: "0224 444 55 66".into(), email: "satis@yildiz.local".into(), address: "İnegöl OSB".into(), balance: -18500.0, created_at: today.clone() };

        let emp_1 = EmployeeRecord { id: "emp_1".into(), name: "Mustafa Usta".into(), role: "CNC Operatörü".into(), phone: "0533 400 10 20".into(), monthly_salary: 42000.0, daily_wage: 1615.0, start_date: "2023-04-01".into(), active: true };
        let emp_2 = EmployeeRecord { id: "emp_2".into(), name: "Hasan Çelik".into(), role: "Montaj Ustası".into(), phone: "0535 500 30 40".into(), monthly_salary: 38000.0, daily_wage: 1460.0, start_date: "2024-01-15".into(), active: true };

        let mut design = RoomDesign {
            width: 4200.0, depth: 3600.0, height: 2700.0, collision_enabled: true,
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::U, 4200.0, 3600.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset("cab_1", CabinetCategory::Sink, 75.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08"));
        design.cabinets.push(create_cabinet_from_preset("cab_2", CabinetCategory::Hob, 875.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08"));
        design.cabinets.push(create_cabinet_from_preset("cab_3", CabinetCategory::Drawer, 1675.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08"));
        design.cabinets.push(create_cabinet_from_preset("cab_4", CabinetCategory::OvenTall, 2275.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08"));
        design.cabinets.push(create_cabinet_from_preset("cab_5", CabinetCategory::Wall, 75.0, 75.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08"));
        design.cabinets.push(create_cabinet_from_preset("cab_6", CabinetCategory::Hood, 875.0, 75.0, "mat_beyaz_sunta", "mat_mese_mdf", "mat_arkalik_8", "band_mese_08"));
        design.solids.push(solid_preset("solid_1", 0, "mat_masif_mese"));

        let mut prj = ProjectRecord {
            id: "proj_demo_1".into(),
            code: "PRJ-2026-001".into(),
            title: "Özlüce U-Mutfak + Doğalgaz/Su/Kombi + Ada Masa".into(),
            account_id: "acc_cust_1".into(),
            status: "teklif_verildi".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: 35.0,
            vat_rate_pct: 20.0,
            labor_cost: 0.0,
            assembly_cost: 4500.0,
            delivery_cost: 2000.0,
            extra_notes: "Tezgah ve tesisat boşluk kontrolü dahildir. Montaj 12 iş günü.".into(),
            grand_total: 0.0,
            created_at: today.clone(),
            updated_at: today.clone(),
        };
        let b = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &settings, NestingMode::MaxRects);
        prj.grand_total = b.cost.grand_total;

        let cash_1 = CashTx { id: "cash_1".into(), date: today.clone(), due_date: today.clone(), tx_type: 0, method: 1, category: "Kapora".into(), account_id: "acc_cust_1".into(), project_id: "proj_demo_1".into(), amount: 25000.0, description: "Ön kapora tahsilatı".into(), status: 0 };
        let cash_2 = CashTx { id: "cash_2".into(), date: today.clone(), due_date: today.clone(), tx_type: 1, method: 0, category: "Malzeme".into(), account_id: "acc_sup_1".into(), project_id: String::new(), amount: 12400.0, description: "MDFLAM plaka ödemesi".into(), status: 0 };
        let wo_1 = WorkOrder { id: "wo_1".into(), project_id: "proj_demo_1".into(), project_code: "PRJ-2026-001".into(), project_title: prj.title.clone(), stage: 0, assignee_id: "emp_1".into(), due_date: today.clone(), notes: "Doğalgaz vana hizasını montajda kontrol et.".into(), created_at: today };

        let tx_res = self.run_in_tx(|db| {
            db.put_checked("settings", "main", &settings)?;
            for m in &mats {
                db.put_checked("materials", &m.id, m)?;
            }
            for b in &bands {
                db.put_checked("edge_bands", &b.id, b)?;
            }
            for h in &hws {
                db.put_checked("hardware", &h.id, h)?;
            }
            for t in &tools {
                db.put_checked("cnc_tools", &t.id, t)?;
            }
            db.put_checked("accounts", &acc_cust.id, &acc_cust)?;
            db.put_checked("accounts", &acc_sup.id, &acc_sup)?;
            db.put_checked("employees", &emp_1.id, &emp_1)?;
            db.put_checked("employees", &emp_2.id, &emp_2)?;
            db.put_checked("projects", &prj.id, &prj)?;
            db.put_checked("cash_tx", &cash_1.id, &cash_1)?;
            db.put_checked("cash_tx", &cash_2.id, &cash_2)?;
            db.put_checked("work_orders", &wo_1.id, &wo_1)?;
            Ok(())
        });

        if tx_res.is_ok() {
            self.load_all();
        }
    }

    pub fn save_settings(&mut self) {
        let snapshot = self.settings.clone();
        self.put("settings", "main", &snapshot);
    }

    pub fn upsert_project(&mut self, p: &ProjectRecord) {
        if self.put("projects", &p.id, p) {
            upsert_sorted(&mut self.projects, p.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn delete_project(&mut self, id: &str) {
        if self.del("projects", id) {
            self.projects.retain(|x| x.id != id);
        }
    }

    pub fn upsert_account(&mut self, a: &AccountRecord) {
        if self.put("accounts", &a.id, a) {
            upsert_sorted(&mut self.accounts, a.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_employee(&mut self, e: &EmployeeRecord) {
        if self.put("employees", &e.id, e) {
            upsert_sorted(&mut self.employees, e.clone(), |x| &x.id);
        }
    }

    pub fn upsert_work_order(&mut self, w: &WorkOrder) {
        if self.put("work_orders", &w.id, w) {
            upsert_sorted(&mut self.work_orders, w.clone(), |x| &x.id);
        }
    }

    pub fn add_revision(&mut self, r: &QuoteRevision) {
        if self.put("quote_revisions", &r.id, r) {
            upsert_sorted(&mut self.revisions, r.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_po(&mut self, po: &PurchaseOrder) {
        if self.put("purchase_orders", &po.id, po) {
            upsert_sorted(&mut self.orders, po.clone(), |x| &x.id);
        }
    }

    pub fn upsert_material(&mut self, m: &MaterialItem) {
        if self.put("materials", &m.id, m) {
            upsert_sorted(&mut self.materials, m.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_hardware(&mut self, h: &HardwareItem) {
        if self.put("hardware", &h.id, h) {
            upsert_sorted(&mut self.hardware, h.clone(), |x| &x.id);
        }
    }

    /// Computes a deterministic 64-bit FNV-1a digital lock hash for customer quote approval records.
    pub fn compute_approval_hash(
        project_id: &str,
        revision_no: usize,
        client_name: &str,
        locked_total: f32,
        currency: &str,
        notes: &str,
    ) -> String {
        let payload = format!(
            "{}|{}|{}|{:.2}|{}|{}",
            project_id.trim(),
            revision_no,
            client_name.trim(),
            locked_total,
            currency.trim(),
            notes.trim()
        );
        let mut h: u64 = 0xcbf29ce484222325;
        for b in payload.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        format!("APV-{:016X}", h)
    }

    /// Records a version-locked customer digital sign-off entry in `approval_logs` with a
    /// deterministic FNV-1a verification hash and persists it to SQLite.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn record_client_approval(
        &mut self,
        project_id: &str,
        revision_no: usize,
        client_name: &str,
        locked_total: f32,
        currency: &str,
        notes: &str,
    ) -> ClientApprovalLog {
        let approval_hash = Self::compute_approval_hash(
            project_id,
            revision_no,
            client_name,
            locked_total,
            currency,
            notes,
        );
        let signed_at = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let rec = ClientApprovalLog {
            id: gen_id("apv"),
            project_id: project_id.to_string(),
            revision_no,
            client_name: client_name.trim().to_string(),
            signed_at,
            locked_total,
            currency: if currency.trim().is_empty() {
                self.settings.currency.clone()
            } else {
                currency.trim().to_string()
            },
            approval_hash,
            notes: notes.trim().to_string(),
        };
        if self.put_checked("approval_logs", &rec.id, &rec).is_ok() {
            upsert_sorted(&mut self.approval_logs, rec.clone(), |x| &x.id);
        }
        rec
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_offcut(&mut self, o: &OffcutItem) {
        if self.put_checked("offcuts", &o.id, o).is_ok() {
            upsert_sorted(&mut self.offcuts, o.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn delete_offcut(&mut self, id: &str) {
        if self
            .exec_checked(
                "DELETE FROM kv_json WHERE table_name=?1 AND id=?2",
                params!["offcuts", id],
            )
            .is_ok()
        {
            self.offcuts.retain(|x| x.id != id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn mark_offcut_used(&mut self, id: &str, used: bool) -> bool {
        let Some(mut item) = self.offcuts.iter().find(|x| x.id == id).cloned() else {
            return false;
        };
        item.used = used;
        if self.put_checked("offcuts", &item.id, &item).is_ok() {
            upsert_sorted(&mut self.offcuts, item, |x| &x.id);
            true
        } else {
            false
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_part_track(&mut self, rec: &PartTrackRecord) {
        if self.put_checked("part_tracks", &rec.part_code, rec).is_ok() {
            upsert_sorted(&mut self.part_tracks, rec.clone(), |x| &x.part_code);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn advance_part_barcode(
        &mut self,
        part_code: &str,
        project_id: &str,
        module_name: &str,
        part_name: &str,
    ) -> PartTrackRecord {
        let code = part_code.trim().to_string();
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
        let mut rec = if let Some(existing) = self
            .part_tracks
            .iter()
            .find(|r| r.part_code.eq_ignore_ascii_case(&code))
            .cloned()
        {
            let mut upd = existing;
            upd.stage = upd.stage.next();
            upd.updated_at = now;
            if upd.project_id.is_empty() && !project_id.is_empty() {
                upd.project_id = project_id.to_string();
            }
            if upd.module_name.is_empty() && !module_name.is_empty() {
                upd.module_name = module_name.to_string();
            }
            if upd.part_name.is_empty() && !part_name.is_empty() {
                upd.part_name = part_name.to_string();
            }
            upd
        } else {
            PartTrackRecord {
                part_code: code,
                project_id: project_id.to_string(),
                module_name: module_name.to_string(),
                part_name: part_name.to_string(),
                stage: PartTrackStage::Queued.next(),
                updated_at: now,
            }
        };
        if !rec.part_code.is_empty() {
            self.upsert_part_track(&rec);
        } else {
            rec.stage = PartTrackStage::Queued;
        }
        rec
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn delete_part_track(&mut self, part_code: &str) {
        if self
            .exec_checked(
                "DELETE FROM kv_json WHERE table_name=?1 AND id=?2",
                params!["part_tracks", part_code],
            )
            .is_ok()
        {
            self.part_tracks.retain(|x| x.part_code != part_code);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn upsert_user_template(&mut self, tpl: &UserCabinetTemplate) {
        if self.put_checked("user_templates", &tpl.id, tpl).is_ok() {
            upsert_sorted(&mut self.user_templates, tpl.clone(), |x| &x.id);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn delete_user_template(&mut self, id: &str) {
        if self
            .exec_checked(
                "DELETE FROM kv_json WHERE table_name=?1 AND id=?2",
                params!["user_templates", id],
            )
            .is_ok()
        {
            self.user_templates.retain(|x| x.id != id);
        }
    }

    pub fn add_cash_tx(&mut self, tx: &CashTx) {
        let updated_acc = if !tx.account_id.is_empty() && tx.status == 0 {
            let delta = if tx.tx_type == 0 { -tx.amount } else { tx.amount };
            self.accounts.iter().find(|x| x.id == tx.account_id).cloned().map(|mut upd| {
                upd.balance += delta;
                upd
            })
        } else {
            None
        };

        let tx_res = self.run_in_tx(|db| {
            db.put_checked("cash_tx", &tx.id, tx)?;
            if let Some(ref upd) = updated_acc {
                db.put_checked("accounts", &upd.id, upd)?;
            }
            Ok(())
        });

        if tx_res.is_ok() {
            upsert_sorted(&mut self.cash, tx.clone(), |x| &x.id);
            if let Some(upd) = updated_acc {
                upsert_sorted(&mut self.accounts, upd, |x| &x.id);
            }
        }
    }

    fn apply_stock_movement_in_tx(&mut self, mv: &StockMovement) -> Result<(), String> {
        self.put_checked("stock_mv", &mv.id, mv)?;
        let sign = if mv.direction == 0 { 1.0 } else { -1.0 };
        match mv.item_type {
            0 => {
                if let Some(mut m) = self.materials.iter().find(|x| x.id == mv.item_id).cloned() {
                    m.stock_qty = (m.stock_qty + sign * mv.quantity).max(0.0);
                    self.put_checked("materials", &m.id, &m)?;
                    upsert_sorted(&mut self.materials, m, |x| &x.id);
                }
            }
            1 => {
                if let Some(mut b) = self.bands.iter().find(|x| x.id == mv.item_id).cloned() {
                    b.stock_meters = (b.stock_meters + sign * mv.quantity).max(0.0);
                    self.put_checked("edge_bands", &b.id, &b)?;
                    upsert_sorted(&mut self.bands, b, |x| &x.id);
                }
            }
            _ => {
                if let Some(mut h) = self.hardware.iter().find(|x| x.id == mv.item_id).cloned() {
                    h.stock_qty = (h.stock_qty + sign * mv.quantity).max(0.0);
                    self.put_checked("hardware", &h.id, &h)?;
                    upsert_sorted(&mut self.hardware, h, |x| &x.id);
                }
            }
        }
        upsert_sorted(&mut self.movements, mv.clone(), |x| &x.id);
        Ok(())
    }

    pub fn add_stock_movement(&mut self, mv: &StockMovement) {
        let tx_res = self.run_in_tx(|db| db.apply_stock_movement_in_tx(mv));
        if tx_res.is_err() {
            let err = self.last_db_error.clone();
            self.load_all();
            self.last_db_error = err;
        }
    }

    pub fn approve_and_send_to_production(
        &mut self,
        project_id: &str,
        mode: NestingMode,
    ) -> Option<(usize, Option<String>)> {
        let prj = self.projects.iter().find(|p| p.id == project_id)?.clone();
        let b = build_manufacturing_bundle(
            &prj,
            &self.materials,
            &self.bands,
            &self.hardware,
            &self.settings,
            mode,
        );
        let today = today_iso();

        let tx_res = self.run_in_tx(|db| {
            let mut deducted = 0usize;
            let mut missing = Vec::new();
            let mut po_total = 0.0;

            for su in &b.sheet_usage {
                if let Some(m) = db.materials.iter().find(|x| x.id == su.material_id).cloned() {
                    let take = m.stock_qty.min(su.sheets as f32);
                    if take > 0.0 {
                        let mv = StockMovement {
                            id: gen_id("stm"),
                            date: today.clone(),
                            item_type: 0,
                            item_id: m.id.clone(),
                            item_name: m.name.clone(),
                            direction: 1,
                            quantity: take,
                            unit_price: m.purchase_price,
                            project_id: prj.id.clone(),
                            note: format!("{} plaka düşümü", prj.code),
                        };
                        db.apply_stock_movement_in_tx(&mv)?;
                        deducted += 1;
                    }
                    if su.sheets as f32 > m.stock_qty {
                        let q = su.sheets as f32 - m.stock_qty;
                        po_total += q * m.purchase_price;
                        missing.push(PurchaseOrderItem {
                            item_type: 0,
                            item_id: m.id,
                            item_name: m.name,
                            quantity: q,
                            unit: "plaka".into(),
                            unit_price: m.purchase_price,
                        });
                    }
                }
            }

            for hr in &b.hardware {
                if let Some(h) = db.hardware.iter().find(|x| x.id == hr.hardware_id).cloned() {
                    let take = h.stock_qty.min(hr.quantity);
                    if take > 0.0 {
                        let mv = StockMovement {
                            id: gen_id("stm"),
                            date: today.clone(),
                            item_type: 2,
                            item_id: h.id.clone(),
                            item_name: h.name.clone(),
                            direction: 1,
                            quantity: take,
                            unit_price: h.purchase_price,
                            project_id: prj.id.clone(),
                            note: format!("{} hırdavat düşümü", prj.code),
                        };
                        db.apply_stock_movement_in_tx(&mv)?;
                        deducted += 1;
                    }
                    if hr.quantity > h.stock_qty {
                        let q = hr.quantity - h.stock_qty;
                        po_total += q * h.purchase_price;
                        missing.push(PurchaseOrderItem {
                            item_type: 2,
                            item_id: h.id,
                            item_name: h.name,
                            quantity: q,
                            unit: h.unit,
                            unit_price: h.purchase_price,
                        });
                    }
                }
            }

            let po_code = if !missing.is_empty() {
                let code = format!("SAT-2026-{:03}", db.orders.len() + 1);
                let sup_id = db
                    .accounts
                    .iter()
                    .find(|a| a.acc_type >= 1)
                    .map(|a| a.id.clone())
                    .unwrap_or_default();
                let po = PurchaseOrder {
                    id: gen_id("po"),
                    code: code.clone(),
                    supplier_id: sup_id,
                    project_id: prj.id.clone(),
                    status: 0,
                    items: missing,
                    total_amount: po_total,
                    created_at: today.clone(),
                    note: format!("{} eksik stok talebi", prj.code),
                };
                db.put_checked("purchase_orders", &po.id, &po)?;
                upsert_sorted(&mut db.orders, po, |x| &x.id);
                Some(code)
            } else {
                None
            };

            if !prj.account_id.is_empty() {
                if let Some(mut a) = db.accounts.iter().find(|x| x.id == prj.account_id).cloned() {
                    a.balance += b.cost.grand_total;
                    db.put_checked("accounts", &a.id, &a)?;
                    upsert_sorted(&mut db.accounts, a, |x| &x.id);
                }
            }

            let wo = WorkOrder {
                id: gen_id("wo"),
                project_id: prj.id.clone(),
                project_code: prj.code.clone(),
                project_title: prj.title.clone(),
                stage: 0,
                assignee_id: db.employees.first().map(|e| e.id.clone()).unwrap_or_default(),
                due_date: today.clone(),
                notes: format!(
                    "{} parça / {} plaka",
                    b.cost.total_parts_count, b.cost.total_sheets
                ),
                created_at: today.clone(),
            };
            db.put_checked("work_orders", &wo.id, &wo)?;
            upsert_sorted(&mut db.work_orders, wo, |x| &x.id);

            let mut upd_p = prj;
            upd_p.status = "uretimde".into();
            upd_p.grand_total = b.cost.grand_total;
            upd_p.updated_at = today;
            db.put_checked("projects", &upd_p.id, &upd_p)?;
            upsert_sorted(&mut db.projects, upd_p, |x| &x.id);

            Ok((deducted, po_code))
        });

        match tx_res {
            Ok(val) => Some(val),
            Err(_) => {
                let err = self.last_db_error.clone();
                self.load_all();
                self.last_db_error = err;
                None
            }
        }
    }

    pub fn receive_po(&mut self, po_id: &str) -> bool {
        let Some(mut po) = self.orders.iter().find(|p| p.id == po_id).cloned() else {
            return false;
        };
        if po.status == 2 {
            return false;
        }
        let today = today_iso();

        let tx_res = self.run_in_tx(|db| {
            for it in &po.items {
                let mv = StockMovement {
                    id: gen_id("stm"),
                    date: today.clone(),
                    item_type: it.item_type,
                    item_id: it.item_id.clone(),
                    item_name: it.item_name.clone(),
                    direction: 0,
                    quantity: it.quantity,
                    unit_price: it.unit_price,
                    project_id: po.project_id.clone(),
                    note: format!("{} teslim girişi", po.code),
                };
                db.apply_stock_movement_in_tx(&mv)?;
            }
            if !po.supplier_id.is_empty() {
                if let Some(mut a) = db.accounts.iter().find(|x| x.id == po.supplier_id).cloned() {
                    a.balance -= po.total_amount;
                    db.put_checked("accounts", &a.id, &a)?;
                    upsert_sorted(&mut db.accounts, a, |x| &x.id);
                }
            }
            po.status = 2;
            db.put_checked("purchase_orders", &po.id, &po)?;
            upsert_sorted(&mut db.orders, po, |x| &x.id);
            Ok(())
        });

        if tx_res.is_err() {
            let err = self.last_db_error.clone();
            self.load_all();
            self.last_db_error = err;
            return false;
        }
        true
    }

    /// Atomic WAL-safe backup using SQLite `VACUUM INTO ?1` (removing any existing target
    /// file first, and falling back cleanly to checkpoint + file copy if needed).
    pub fn backup_to(&self, dst: &Path) -> bool {
        if let Some(parent) = dst.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        if dst.exists() {
            if let Err(e) = std::fs::remove_file(dst) {
                eprintln!("[AppDatabase] Failed removing existing backup target {:?}: {}", dst, e);
            }
        }
        let dst_str = dst.to_string_lossy().to_string();
        match self.conn.execute("VACUUM INTO ?1", params![dst_str]) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("[AppDatabase] VACUUM INTO {:?} failed ({}), falling back to copy", dst, e);
                let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                std::fs::copy(&self.db_path, dst).is_ok()
            }
        }
    }

    /// Atomic WAL-safe shared-folder sync writing `furnicad_shared.sqlite` into `shared_dir`
    /// via `VACUUM INTO` + atomic temp-file swap for multi-seat LAN/Drive folder sharing.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn sync_to_shared_folder(&self, shared_dir: &Path) -> Result<String, String> {
        std::fs::create_dir_all(shared_dir)
            .map_err(|e| format!("Failed creating shared folder {:?}: {}", shared_dir, e))?;
        let target = shared_dir.join("furnicad_shared.sqlite");
        let tmp_file = shared_dir.join(format!("furnicad_shared_{}.tmp", gen_id("sync")));
        let tmp_str = tmp_file.to_string_lossy().to_string();

        self.conn
            .execute("VACUUM INTO ?1", params![tmp_str])
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp_file);
                format!("VACUUM INTO shared snapshot failed: {}", e)
            })?;

        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp_file, &target).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_file);
            format!("Failed finalizing shared snapshot {:?}: {}", target, e)
        })?;

        Ok(target.to_string_lossy().to_string())
    }

    pub fn get_ui_lang(&self) -> crate::core::i18n::AppLang {
        if let Ok(raw) = self.conn.query_row(
            "SELECT json FROM kv_json WHERE table_name='app_prefs' AND id='app_ui_lang'",
            [],
            |r| r.get::<_, String>(0),
        ) {
            if let Ok(code) = serde_json::from_str::<String>(&raw) {
                return crate::core::i18n::AppLang::from_code(&code);
            }
            return crate::core::i18n::AppLang::from_code(&raw);
        }
        crate::core::i18n::AppLang::Tr
    }

    pub fn set_ui_lang(&self, lang: crate::core::i18n::AppLang) {
        match serde_json::to_string(&lang.code()) {
            Ok(json) => {
                if let Err(e) = self.conn.execute(
                    "INSERT OR REPLACE INTO kv_json (table_name, id, json) VALUES (?1, ?2, ?3)",
                    params!["app_prefs", "app_ui_lang", json],
                ) {
                    eprintln!("[AppDatabase] SQLite error in set_ui_lang: {}", e);
                }
            }
            Err(e) => {
                eprintln!("[AppDatabase] JSON serialize error in set_ui_lang: {}", e);
            }
        }
    }
}

pub fn default_settings() -> WorkshopSettings {
    WorkshopSettings {
        company_name: "Örnek Mobilya & Tasarım Atölyesi".into(),
        tax_office: "Nilüfer V.D.".into(),
        tax_number: "1234567890".into(),
        phone: "0 (532) 000 00 00".into(),
        email: "info@atolyecad.local".into(),
        address: "Mobilyacılar Sanayi Sitesi No:12, Bursa".into(),
        default_vat_rate: 20.0,
        default_profit_margin: 35.0,
        default_labor_per_m2: 450.0,
        default_assembly_fee: 4500.0,
        default_delivery_fee: 2000.0,
        default_saw_kerf: 4.0,
        default_cnc_bit_dia: 8.0,
        default_trim_margin: 10.0,
        currency: "TRY".into(),
        fx_eur_try: 37.5,
        fx_usd_try: 35.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::AppLang;
    use std::path::PathBuf;

    fn cleanup_sqlite_files(path: &Path) {
        let _ = std::fs::remove_file(path);
        let base = path.to_string_lossy();
        let _ = std::fs::remove_file(format!("{}-wal", base));
        let _ = std::fs::remove_file(format!("{}-shm", base));
    }

    fn temp_db_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("atolye_v32_{}_{}.sqlite", tag, gen_id("db")))
    }

    #[test]
    fn test_db_wal_schema_version_and_project_crud() {
        let path = temp_db_path("wal_crud");
        let path_str = path.to_string_lossy().to_string();

        // Pre-seed a legacy v0 database with an existing row to verify 0->1->2 migration preserves data
        {
            let raw_conn = Connection::open(&path_str).expect("create legacy db");
            raw_conn
                .execute_batch(
                    "CREATE TABLE kv_json (table_name TEXT NOT NULL, id TEXT NOT NULL, json TEXT NOT NULL, PRIMARY KEY (table_name, id));",
                )
                .unwrap();
            let legacy_emp = EmployeeRecord {
                id: "emp_legacy_0".into(),
                name: "Legacy Usta".into(),
                role: "Marangoz".into(),
                phone: "0500".into(),
                monthly_salary: 35000.0,
                daily_wage: 1300.0,
                start_date: "2022-01-01".into(),
                active: true,
            };
            let json = serde_json::to_string(&legacy_emp).unwrap();
            raw_conn
                .execute(
                    "INSERT INTO kv_json (table_name, id, json) VALUES ('employees', 'emp_legacy_0', ?1)",
                    params![json],
                )
                .unwrap();
        }

        {
            let mut db = AppDatabase::open(&path_str).expect("open hardened db");
            assert!(db.last_db_error.is_none());

            // Verify PRAGMAs: WAL, foreign_keys=ON, busy_timeout=5000, user_version=2
            let journal: String = db
                .conn
                .pragma_query_value(None, "journal_mode", |r| r.get(0))
                .unwrap();
            assert_eq!(journal.to_ascii_lowercase(), "wal");

            let fk: i32 = db
                .conn
                .pragma_query_value(None, "foreign_keys", |r| r.get(0))
                .unwrap();
            assert_eq!(fk, 1);

            let busy: i32 = db
                .conn
                .pragma_query_value(None, "busy_timeout", |r| r.get(0))
                .unwrap();
            assert_eq!(busy, 5000);

            let ver: i32 = db
                .conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(ver, CURRENT_SCHEMA_VERSION);

            // Migration preserved legacy row & is idempotent
            assert!(db.employees.iter().any(|e| e.id == "emp_legacy_0"));
            db.run_migrations().expect("idempotent re-run");
            let ver_after: i32 = db
                .conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(ver_after, CURRENT_SCHEMA_VERSION);

            // Create project (in-memory update without full load_all)
            let mut custom_prj = db.projects[0].clone();
            custom_prj.id = "proj_crud_test".into();
            custom_prj.code = "PRJ-CRUD-999".into();
            custom_prj.title = "CRUD Initial Title".into();
            db.upsert_project(&custom_prj);
            assert!(db.last_db_error.is_none());
            assert!(db
                .projects
                .iter()
                .any(|p| p.id == "proj_crud_test" && p.title == "CRUD Initial Title"));

            // Update project in-place
            custom_prj.title = "CRUD Updated Title".into();
            custom_prj.status = "onaylandi".into();
            db.upsert_project(&custom_prj);
            assert_eq!(
                db.projects.iter().filter(|p| p.id == "proj_crud_test").count(),
                1
            );
            assert_eq!(
                db.projects
                    .iter()
                    .find(|p| p.id == "proj_crud_test")
                    .unwrap()
                    .title,
                "CRUD Updated Title"
            );

            // Employee upsert smoke test
            let new_emp = EmployeeRecord {
                id: "emp_crud_1".into(),
                name: "Ali Kaya".into(),
                role: "Bantlama".into(),
                phone: "0530".into(),
                monthly_salary: 36000.0,
                daily_wage: 1400.0,
                start_date: "2025-01-01".into(),
                active: true,
            };
            db.upsert_employee(&new_emp);
            assert!(db.employees.iter().any(|e| e.id == "emp_crud_1"));

            // Verify exec_checked captures SQLite errors into last_db_error and clears on next ok
            assert!(db.exec_checked("INVALID SQL SYNTAX", []).is_err());
            assert!(db.last_db_error.is_some());
            db.save_settings();
            assert!(db.last_db_error.is_none());

            // Delete project & verify in-memory removal
            db.delete_project("proj_crud_test");
            assert!(!db.projects.iter().any(|p| p.id == "proj_crud_test"));
        }

        // Re-open from disk and confirm deletion & employee persistence
        {
            let db2 = AppDatabase::open(&path_str).expect("reopen after crud");
            assert!(!db2.projects.iter().any(|p| p.id == "proj_crud_test"));
            assert!(db2.employees.iter().any(|e| e.id == "emp_legacy_0"));
            assert!(db2.employees.iter().any(|e| e.id == "emp_crud_1"));
        }

        cleanup_sqlite_files(&path);
    }

    #[test]
    fn test_db_ui_lang_and_atomic_backup_vacuum_into() {
        let src_path = temp_db_path("backup_src");
        let bak_path = temp_db_path("backup_dst");
        let src_str = src_path.to_string_lossy().to_string();
        let bak_str = bak_path.to_string_lossy().to_string();

        {
            let mut db = AppDatabase::open(&src_str).expect("open src db");
            assert_eq!(db.get_ui_lang(), AppLang::Tr);
            db.set_ui_lang(AppLang::En);
            assert_eq!(db.get_ui_lang(), AppLang::En);

            // Add a live project while WAL is active
            let mut p = db.projects[0].clone();
            p.id = "proj_wal_backup".into();
            p.title = "WAL Atomic Backup Verification".into();
            db.upsert_project(&p);

            // First VACUUM INTO backup to new path
            assert!(db.backup_to(&bak_path), "initial VACUUM INTO backup must succeed");
            assert!(bak_path.exists());

            // Mutate again and overwrite existing backup target
            p.title = "WAL Backup Overwrite v2".into();
            db.upsert_project(&p);
            assert!(
                db.backup_to(&bak_path),
                "second VACUUM INTO backup overwriting target must succeed"
            );
        }

        // Open standalone backup file independently and verify full consistency
        {
            let bak_db = AppDatabase::open(&bak_str).expect("open backed up db");
            assert_eq!(bak_db.get_ui_lang(), AppLang::En);
            let ver: i32 = bak_db
                .conn
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(ver, CURRENT_SCHEMA_VERSION);
            let found = bak_db
                .projects
                .iter()
                .find(|p| p.id == "proj_wal_backup")
                .expect("backed-up project must exist");
            assert_eq!(found.title, "WAL Backup Overwrite v2");
        }

        cleanup_sqlite_files(&src_path);
        cleanup_sqlite_files(&bak_path);
    }

    #[test]
    fn test_db_approve_and_send_to_production_transaction() {
        let path = temp_db_path("prod_tx");
        let path_str = path.to_string_lossy().to_string();

        let expected_balance;
        let expected_wo_count;
        let expected_po_count;
        let expected_mv_count;
        let generated_po_id: String;

        {
            let mut db = AppDatabase::open(&path_str).expect("open prod tx db");

            // Drop stock of one active material so both stock deduction AND missing-stock PO fire
            let mut low_mat = db
                .materials
                .iter()
                .find(|m| m.id == "mat_beyaz_sunta")
                .unwrap()
                .clone();
            low_mat.stock_qty = 0.0;
            db.upsert_material(&low_mat);

            let prj_id = db.projects[0].id.clone();
            let cust_id = db.projects[0].account_id.clone();
            let bal_before = db
                .accounts
                .iter()
                .find(|a| a.id == cust_id)
                .unwrap()
                .balance;
            let wo_before = db.work_orders.len();
            let po_before = db.orders.len();
            let mv_before = db.movements.len();

            // Verify run_in_tx rolls back cleanly on error before running production approval
            let rb_res: Result<(), String> = db.run_in_tx(|inner| {
                inner.put_checked("app_prefs", "rollback_probe", &"should_not_exist")?;
                Err("simulated failure".into())
            });
            assert!(rb_res.is_err());
            assert!(db.last_db_error.is_some());
            let probe_exists: Result<String, _> = db.conn.query_row(
                "SELECT json FROM kv_json WHERE table_name='app_prefs' AND id='rollback_probe'",
                [],
                |r| r.get(0),
            );
            assert!(probe_exists.is_err(), "rolled back row must not exist");

            // Approve & send to production (atomic multi-row transaction)
            let (deducted, po_code) = db
                .approve_and_send_to_production(&prj_id, NestingMode::MaxRects)
                .expect("approve_and_send_to_production must succeed");

            assert!(db.last_db_error.is_none());
            assert!(deducted > 0, "must deduct available stock");
            assert!(po_code.is_some(), "zero-stock material must trigger PO");

            let prj_after = db.projects.iter().find(|p| p.id == prj_id).unwrap();
            assert_eq!(prj_after.status, "uretimde");
            assert!(prj_after.grand_total > 0.0);

            let bal_after = db
                .accounts
                .iter()
                .find(|a| a.id == cust_id)
                .unwrap()
                .balance;
            assert!((bal_after - (bal_before + prj_after.grand_total)).abs() < 0.05);
            assert_eq!(db.work_orders.len(), wo_before + 1);
            assert_eq!(db.orders.len(), po_before + 1);
            assert_eq!(db.movements.len(), mv_before + deducted);

            // Receive the generated PO atomically and confirm stock replenished
            let mut po = db.orders.last().unwrap().clone();
            po.note = "Updated PO note via upsert_po".into();
            db.upsert_po(&po);
            assert_eq!(
                db.orders.iter().find(|o| o.id == po.id).unwrap().note,
                "Updated PO note via upsert_po"
            );
            generated_po_id = po.id.clone();
            assert!(db.receive_po(&generated_po_id));
            assert!(db.last_db_error.is_none());
            assert_eq!(
                db.orders
                    .iter()
                    .find(|o| o.id == generated_po_id)
                    .unwrap()
                    .status,
                2
            );
            assert!(
                db.materials
                    .iter()
                    .find(|m| m.id == "mat_beyaz_sunta")
                    .unwrap()
                    .stock_qty
                    > 0.0
            );
            // Receiving the same PO a second time must be a no-op
            assert!(!db.receive_po(&generated_po_id));

            expected_balance = bal_after;
            expected_wo_count = db.work_orders.len();
            expected_po_count = db.orders.len();
            expected_mv_count = db.movements.len();
        }

        // Re-open DB from disk and verify 100% consistency with in-memory updates
        {
            let db2 = AppDatabase::open(&path_str).expect("reopen prod tx db");
            assert_eq!(db2.projects[0].status, "uretimde");
            assert_eq!(db2.work_orders.len(), expected_wo_count);
            assert_eq!(db2.orders.len(), expected_po_count);
            assert_eq!(db2.movements.len(), expected_mv_count);
            let bal2 = db2
                .accounts
                .iter()
                .find(|a| a.id == db2.projects[0].account_id)
                .unwrap()
                .balance;
            assert!((bal2 - expected_balance).abs() < 0.05);
            assert_eq!(
                db2.orders
                    .iter()
                    .find(|o| o.id == generated_po_id)
                    .unwrap()
                    .status,
                2
            );
        }

        cleanup_sqlite_files(&path);
    }

    #[test]
    fn test_db_offcut_crud_and_mark_used_persistence() {
        let path = temp_db_path("offcut_crud");
        let path_str = path.to_string_lossy().to_string();

        {
            let mut db = AppDatabase::open(&path_str).expect("open offcut db");
            assert!(db.offcuts.is_empty());

            let o1 = OffcutItem {
                id: "off_01".into(),
                material_id: "mat_beyaz_sunta".into(),
                material_name: "18mm Parlak Beyaz Suntalam".into(),
                length_mm: 1200.0,
                width_mm: 750.0,
                thickness_mm: 18.0,
                source_project: "PRJ-2026-001".into(),
                created_at: "2026-12-29".into(),
                used: false,
            };
            let o2 = OffcutItem {
                id: "off_02".into(),
                material_id: "mat_mese_mdf".into(),
                material_name: "18mm Doğal Meşe MDFLAM".into(),
                length_mm: 950.0,
                width_mm: 620.0,
                thickness_mm: 18.0,
                source_project: "PRJ-2026-001".into(),
                created_at: "2026-12-29".into(),
                used: false,
            };

            db.upsert_offcut(&o2);
            db.upsert_offcut(&o1);
            assert!(db.last_db_error.is_none());
            assert_eq!(db.offcuts.len(), 2);
            assert_eq!(db.offcuts[0].id, "off_01");
            assert_eq!(db.offcuts[1].id, "off_02");

            assert!(db.mark_offcut_used("off_01", true));
            assert!(db.offcuts.iter().find(|x| x.id == "off_01").unwrap().used);
            assert!(!db.mark_offcut_used("nonexistent_off", true));

            db.delete_offcut("off_02");
            assert_eq!(db.offcuts.len(), 1);
            assert!(db.offcuts.iter().all(|x| x.id != "off_02"));
        }

        // Re-open from disk and confirm persistence
        {
            let db2 = AppDatabase::open(&path_str).expect("reopen offcut db");
            assert_eq!(db2.offcuts.len(), 1);
            assert_eq!(db2.offcuts[0].id, "off_01");
            assert!(db2.offcuts[0].used);
            assert!((db2.offcuts[0].length_mm - 1200.0).abs() < 0.01);
            assert!((db2.offcuts[0].width_mm - 750.0).abs() < 0.01);
        }

        cleanup_sqlite_files(&path);
    }

    #[test]
    fn test_db_shop_floor_part_barcode_tracking() {
        let path = temp_db_path("part_tracks");
        let path_str = path.to_string_lossy().to_string();

        {
            let mut db = AppDatabase::open(&path_str).expect("open barcode db");
            assert!(db.part_tracks.is_empty());

            // Verify all 6 shop-floor stages and bilingual labels
            assert_eq!(PartTrackStage::ALL.len(), 6);
            for st in PartTrackStage::ALL {
                assert!(!st.label().is_empty());
            }

            // Pre-seed a queued record and step through every station
            let rec = PartTrackRecord {
                part_code: "M1-P1".into(),
                project_id: "proj_demo_1".into(),
                module_name: "Evye Alt Dolabı".into(),
                part_name: "Sol Yan".into(),
                stage: PartTrackStage::Queued,
                updated_at: "2026-12-29 10:00".into(),
            };
            db.upsert_part_track(&rec);
            assert_eq!(db.part_tracks.len(), 1);
            assert_eq!(db.part_tracks[0].stage, PartTrackStage::Queued);

            let r1 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r1.stage, PartTrackStage::Cut);
            let r2 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r2.stage, PartTrackStage::EdgeBanded);
            let r3 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r3.stage, PartTrackStage::CncMachined);
            let r4 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r4.stage, PartTrackStage::Assembled);
            let r5 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r5.stage, PartTrackStage::Shipped);
            let r6 = db.advance_part_barcode("M1-P1", "proj_demo_1", "", "");
            assert_eq!(r6.stage, PartTrackStage::Shipped);

            // Brand new barcode scan starts directly at Cut
            let fresh = db.advance_part_barcode("M2-P4", "proj_demo_1", "Çekmece", "Kapak");
            assert_eq!(fresh.stage, PartTrackStage::Cut);
            assert_eq!(db.part_tracks.len(), 2);

            db.delete_part_track("M2-P4");
            assert_eq!(db.part_tracks.len(), 1);
        }

        // Reopen from disk and confirm SQLite persistence
        {
            let db2 = AppDatabase::open(&path_str).expect("reopen barcode db");
            assert_eq!(db2.part_tracks.len(), 1);
            assert_eq!(db2.part_tracks[0].part_code, "M1-P1");
            assert_eq!(db2.part_tracks[0].stage, PartTrackStage::Shipped);
        }

        cleanup_sqlite_files(&path);
    }

    #[test]
    fn test_db_user_templates_crud_and_shared_folder_sync() {
        let path = temp_db_path("user_tpl_sync");
        let path_str = path.to_string_lossy().to_string();
        let shared_dir = std::env::temp_dir().join(format!("atolye_shared_{}", gen_id("dir")));

        {
            let mut db = AppDatabase::open(&path_str).expect("open db");
            assert!(db.user_templates.is_empty());

            let cab = create_cabinet_from_preset(
                "cab_tpl_1",
                CabinetCategory::Base,
                0.0,
                0.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            );
            let tpl = UserCabinetTemplate {
                id: "utpl_kitchen_80".into(),
                name: "Standard 80cm Base".into(),
                category_label: "Base".into(),
                notes: "Saved workshop template".into(),
                cabinet: cab,
                created_at: "2026-12-29".into(),
            };
            db.upsert_user_template(&tpl);
            assert!(db.last_db_error.is_none());
            assert_eq!(db.user_templates.len(), 1);

            let synced_path = db
                .sync_to_shared_folder(&shared_dir)
                .expect("sync_to_shared_folder must succeed");
            assert!(Path::new(&synced_path).exists());

            // Open the synced shared DB independently and verify user template is present
            let shared_db = AppDatabase::open(&synced_path).expect("open shared snapshot");
            assert_eq!(shared_db.user_templates.len(), 1);
            assert_eq!(shared_db.user_templates[0].id, "utpl_kitchen_80");

            // Delete template locally and confirm removal persists
            db.delete_user_template("utpl_kitchen_80");
            assert!(db.user_templates.is_empty());
        }

        {
            let db2 = AppDatabase::open(&path_str).expect("reopen after delete");
            assert!(db2.user_templates.is_empty());
        }

        let _ = std::fs::remove_dir_all(&shared_dir);
        cleanup_sqlite_files(&path);
    }

    #[test]
    fn test_db_client_approval_log_and_deterministic_hash() {
        let path = temp_db_path("client_approvals");
        let path_str = path.to_string_lossy().to_string();

        let h1 = AppDatabase::compute_approval_hash("proj_1", 2, "Ahmet Yılmaz", 125450.5, "TRY", "Renk ve kulplar onaylandı");
        let h2 = AppDatabase::compute_approval_hash("proj_1", 2, "Ahmet Yılmaz", 125450.5, "TRY", "Renk ve kulplar onaylandı");
        let h3 = AppDatabase::compute_approval_hash("proj_1", 3, "Ahmet Yılmaz", 125450.5, "TRY", "Renk ve kulplar onaylandı");
        assert!(h1.starts_with("APV-"));
        assert_eq!(h1.len(), 20);
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);

        let log_id: String;
        {
            let mut db = AppDatabase::open(&path_str).expect("open approval db");
            assert!(db.approval_logs.is_empty());
            let rec = db.record_client_approval(
                "proj_demo_1",
                2,
                "Ahmet Yılmaz",
                125450.5,
                "TRY",
                "Antrasit MDFLAM + Blum Frenli onay",
            );
            assert!(rec.approval_hash.starts_with("APV-"));
            assert_eq!(db.approval_logs.len(), 1);
            log_id = rec.id.clone();
        }

        {
            let db2 = AppDatabase::open(&path_str).expect("reopen approval db");
            assert_eq!(db2.approval_logs.len(), 1);
            assert_eq!(db2.approval_logs[0].id, log_id);
            assert_eq!(db2.approval_logs[0].client_name, "Ahmet Yılmaz");
            assert_eq!(db2.approval_logs[0].revision_no, 2);
            assert!((db2.approval_logs[0].locked_total - 125450.5).abs() < 0.01);
        }

        cleanup_sqlite_files(&path);
    }
}
