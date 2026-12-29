use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::cost_engine::build_manufacturing_bundle;
use crate::core::custom_solid::solid_preset;
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Serialize};
use std::path::Path;

pub struct AppDatabase {
    conn: Connection,
    pub db_path: String,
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
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS kv_json (table_name TEXT NOT NULL, id TEXT NOT NULL, json TEXT NOT NULL, PRIMARY KEY (table_name, id));
"#;

impl AppDatabase {
    pub fn open(path: &str) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
        let mut db = Self {
            conn,
            db_path: path.to_string(),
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
        };
        db.load_all();
        if db.materials.is_empty() {
            db.seed_defaults();
            db.load_all();
        } else {
            db.ensure_catalog_defaults();
        }
        Ok(db)
    }

    fn ensure_catalog_defaults(&mut self) {
        let mut changed = false;
        let glass_mats = [
            MaterialItem { id: "mat_cam_6".into(), code: "CAM-06-SEF".into(), name: "6mm Temperli Şeffaf Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2400.0, sale_price: 3100.0, stock_qty: 10.0, min_stock_qty: 3.0, color: [175, 220, 238, 120], has_grain: false },
            MaterialItem { id: "mat_cam_fume_6".into(), code: "CAM-06-FME".into(), name: "6mm Füme Temperli Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2850.0, sale_price: 3650.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [80, 92, 108, 145], has_grain: false },
        ];
        for m in &glass_mats {
            if !self.materials.iter().any(|x| x.id == m.id) {
                self.put("materials", &m.id, m);
                changed = true;
            }
        }
        let glass_hw = HardwareItem { id: "hw_cam_raf_tutucu".into(), code: "CMR-06".into(), name: "Cam Raf Tutucu Pimi".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 10.0, sale_price: 18.0, stock_qty: 200.0, min_stock_qty: 50.0 };
        if !self.hardware.iter().any(|x| x.id == glass_hw.id) {
            self.put("hardware", &glass_hw.id, &glass_hw);
            changed = true;
        }
        if changed {
            self.load_all();
        }
    }

    fn put<T: Serialize>(&self, tbl: &str, id: &str, val: &T) {
        if let Ok(json) = serde_json::to_string(val) {
            let _ = self.conn.execute(
                "INSERT OR REPLACE INTO kv_json (table_name, id, json) VALUES (?1, ?2, ?3)",
                params![tbl, id, json],
            );
        }
    }

    #[allow(dead_code)]
    fn del(&self, tbl: &str, id: &str) {
        let _ = self.conn.execute("DELETE FROM kv_json WHERE table_name=?1 AND id=?2", params![tbl, id]);
    }

    fn get_all<T: DeserializeOwned>(&self, tbl: &str) -> Vec<T> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.conn.prepare("SELECT json FROM kv_json WHERE table_name=?1 ORDER BY id") {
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
        if let Ok(j) = self.conn.query_row("SELECT json FROM kv_json WHERE table_name='settings' AND id='main'", [], |r| r.get::<_, String>(0)) {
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
    }

    pub fn seed_defaults(&mut self) {
        let today = today_iso();
        self.put("settings", "main", &default_settings());

        let mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "SNT-18-BYZ".into(), name: "18mm Parlak Beyaz Suntalam".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1350.0, sale_price: 1650.0, stock_qty: 28.0, min_stock_qty: 10.0, color: [232, 234, 238, 255], has_grain: false },
            MaterialItem { id: "mat_antrasit_mdf".into(), code: "MDF-18-ANT".into(), name: "18mm Mat Antrasit MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2100.0, sale_price: 2550.0, stock_qty: 16.0, min_stock_qty: 6.0, color: [60, 68, 80, 255], has_grain: false },
            MaterialItem { id: "mat_mese_mdf".into(), code: "MDF-18-MSE".into(), name: "18mm Doğal Meşe MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2250.0, sale_price: 2700.0, stock_qty: 12.0, min_stock_qty: 5.0, color: [184, 139, 88, 255], has_grain: true },
            MaterialItem { id: "mat_arkalik_8".into(), code: "MDF-08-ARK".into(), name: "8mm Beyaz MDFLAM Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 820.0, sale_price: 1050.0, stock_qty: 22.0, min_stock_qty: 8.0, color: [217, 220, 226, 255], has_grain: false },
            MaterialItem { id: "mat_masif_mese".into(), code: "MSF-36-MSE".into(), name: "36mm Masif Meşe Lamine Panel".into(), category: "masif".into(), thickness: 36.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 8900.0, sale_price: 11200.0, stock_qty: 5.0, min_stock_qty: 2.0, color: [156, 107, 59, 255], has_grain: true },
            MaterialItem { id: "mat_kontrplak_18".into(), code: "KNT-18-HUS".into(), name: "18mm Huş Kontrplak (Marin)".into(), category: "kontrplak".into(), thickness: 18.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 2650.0, sale_price: 3200.0, stock_qty: 9.0, min_stock_qty: 4.0, color: [213, 178, 131, 255], has_grain: true },
            MaterialItem { id: "mat_cam_6".into(), code: "CAM-06-SEF".into(), name: "6mm Temperli Şeffaf Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2400.0, sale_price: 3100.0, stock_qty: 10.0, min_stock_qty: 3.0, color: [175, 220, 238, 120], has_grain: false },
            MaterialItem { id: "mat_cam_fume_6".into(), code: "CAM-06-FME".into(), name: "6mm Füme Temperli Cam".into(), category: "cam".into(), thickness: 6.0, sheet_width: 1600.0, sheet_height: 2400.0, purchase_price: 2850.0, sale_price: 3650.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [80, 92, 108, 145], has_grain: false },
        ];
        for m in &mats { self.put("materials", &m.id, m); }

        let bands = vec![
            EdgeBandItem { id: "band_beyaz_04".into(), code: "PVC-04-BYZ".into(), name: "0.4mm Beyaz PVC Bant".into(), thickness: 0.4, width_mm: 22.0, purchase_price_per_m: 4.5, sale_price_per_m: 8.0, stock_meters: 600.0, min_stock_meters: 150.0, color: [241, 245, 249, 255] },
            EdgeBandItem { id: "band_antrasit_08".into(), code: "PVC-08-ANT".into(), name: "0.8mm Antrasit PVC Bant".into(), thickness: 0.8, width_mm: 22.0, purchase_price_per_m: 9.0, sale_price_per_m: 15.0, stock_meters: 420.0, min_stock_meters: 100.0, color: [51, 65, 85, 255] },
            EdgeBandItem { id: "band_mese_08".into(), code: "PVC-08-MSE".into(), name: "0.8mm Meşe PVC Bant".into(), thickness: 0.8, width_mm: 22.0, purchase_price_per_m: 9.5, sale_price_per_m: 16.0, stock_meters: 310.0, min_stock_meters: 100.0, color: [184, 139, 88, 255] },
        ];
        for b in &bands { self.put("edge_bands", &b.id, b); }

        let hws = vec![
            HardwareItem { id: "hw_mentese_frenli".into(), code: "MNT-35".into(), name: "Frenli Tas Menteşe (Ø35)".into(), category: "mentese".into(), unit: "adet".into(), purchase_price: 48.0, sale_price: 80.0, stock_qty: 240.0, min_stock_qty: 60.0 },
            HardwareItem { id: "hw_mentese_kose_165".into(), code: "MNT-165".into(), name: "Köşe / Katlanır Menteşe (165°)".into(), category: "mentese".into(), unit: "adet".into(), purchase_price: 72.0, sale_price: 110.0, stock_qty: 40.0, min_stock_qty: 12.0 },
            HardwareItem { id: "hw_tandem_ray".into(), code: "RAY-50".into(), name: "Frenli Gizli Tandem Ray".into(), category: "ray".into(), unit: "takim".into(), purchase_price: 410.0, sale_price: 620.0, stock_qty: 45.0, min_stock_qty: 15.0 },
            HardwareItem { id: "hw_minifix".into(), code: "MNF-15".into(), name: "Minifix Bağlantı Takımı".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 6.5, sale_price: 12.0, stock_qty: 1200.0, min_stock_qty: 300.0 },
            HardwareItem { id: "hw_kavela".into(), code: "KVL-08".into(), name: "Ahşap Kavela (8×35mm)".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 1.2, sale_price: 2.5, stock_qty: 2500.0, min_stock_qty: 500.0 },
            HardwareItem { id: "hw_raf_pimi".into(), code: "RFP-05".into(), name: "Metal Raf Pimi (Ø5mm)".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 2.0, sale_price: 4.0, stock_qty: 800.0, min_stock_qty: 200.0 },
            HardwareItem { id: "hw_cam_raf_tutucu".into(), code: "CMR-06".into(), name: "Cam Raf Tutucu Pimi".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 10.0, sale_price: 18.0, stock_qty: 200.0, min_stock_qty: 50.0 },
            HardwareItem { id: "hw_kulp_160".into(), code: "KLP-160".into(), name: "Mat Siyah Profil Kulp (160mm)".into(), category: "kulp".into(), unit: "adet".into(), purchase_price: 65.0, sale_price: 110.0, stock_qty: 90.0, min_stock_qty: 25.0 },
            HardwareItem { id: "hw_baza_ayagi".into(), code: "AYK-10".into(), name: "Ayarlı Baza Ayağı (10cm)".into(), category: "ayak".into(), unit: "adet".into(), purchase_price: 14.0, sale_price: 25.0, stock_qty: 300.0, min_stock_qty: 80.0 },
        ];
        for h in &hws { self.put("hardware", &h.id, h); }

        let tools = vec![
            CncTool { id: "t1".into(), tool_number: 1, name: "8mm Kompresyon Kesim".into(), tool_type: 0, diameter: 8.0, spindle_rpm: 18000, feed_rate: 4500.0, plunge_rate: 1200.0, step_down: 6.5 },
            CncTool { id: "t2".into(), tool_number: 2, name: "8mm Kanal Frezesi".into(), tool_type: 2, diameter: 8.0, spindle_rpm: 16000, feed_rate: 3500.0, plunge_rate: 1000.0, step_down: 8.0 },
            CncTool { id: "t3".into(), tool_number: 3, name: "8mm Delik Matkabı".into(), tool_type: 1, diameter: 8.0, spindle_rpm: 12000, feed_rate: 1500.0, plunge_rate: 900.0, step_down: 12.0 },
        ];
        for t in &tools { self.put("cnc_tools", &t.id, t); }

        self.put("accounts", "acc_cust_1", &AccountRecord { id: "acc_cust_1".into(), code: "MUS-001".into(), name: "Ahmet Yılmaz (Konut)".into(), acc_type: 0, contact_person: "Ahmet Yılmaz".into(), phone: "0532 111 22 33".into(), email: "ahmet@ornek.com".into(), address: "Özlüce / Bursa".into(), balance: 45000.0, created_at: today.clone() });
        self.put("accounts", "acc_sup_1", &AccountRecord { id: "acc_sup_1".into(), code: "TED-001".into(), name: "Yıldız Orman Ürünleri".into(), acc_type: 1, contact_person: "Kemal Demir".into(), phone: "0224 444 55 66".into(), email: "satis@yildiz.local".into(), address: "İnegöl OSB".into(), balance: -18500.0, created_at: today.clone() });

        self.put("employees", "emp_1", &EmployeeRecord { id: "emp_1".into(), name: "Mustafa Usta".into(), role: "CNC Operatörü".into(), phone: "0533 400 10 20".into(), monthly_salary: 42000.0, daily_wage: 1615.0, start_date: "2023-04-01".into(), active: true });
        self.put("employees", "emp_2", &EmployeeRecord { id: "emp_2".into(), name: "Hasan Çelik".into(), role: "Montaj Ustası".into(), phone: "0535 500 30 40".into(), monthly_salary: 38000.0, daily_wage: 1460.0, start_date: "2024-01-15".into(), active: true });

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
        let b = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &default_settings(), NestingMode::MaxRects);
        prj.grand_total = b.cost.grand_total;
        self.put("projects", &prj.id, &prj);

        self.put("cash_tx", "cash_1", &CashTx { id: "cash_1".into(), date: today.clone(), due_date: today.clone(), tx_type: 0, method: 1, category: "Kapora".into(), account_id: "acc_cust_1".into(), project_id: "proj_demo_1".into(), amount: 25000.0, description: "Ön kapora tahsilatı".into(), status: 0 });
        self.put("cash_tx", "cash_2", &CashTx { id: "cash_2".into(), date: today.clone(), due_date: today.clone(), tx_type: 1, method: 0, category: "Malzeme".into(), account_id: "acc_sup_1".into(), project_id: String::new(), amount: 12400.0, description: "MDFLAM plaka ödemesi".into(), status: 0 });
        self.put("work_orders", "wo_1", &WorkOrder { id: "wo_1".into(), project_id: "proj_demo_1".into(), project_code: "PRJ-2026-001".into(), project_title: prj.title.clone(), stage: 0, assignee_id: "emp_1".into(), due_date: today.clone(), notes: "Doğalgaz vana hizasını montajda kontrol et.".into(), created_at: today });
    }

    pub fn save_settings(&mut self) { self.put("settings", "main", &self.settings); }
    pub fn upsert_project(&mut self, p: &ProjectRecord) { self.put("projects", &p.id, p); self.load_all(); }
    #[allow(dead_code)]
    pub fn delete_project(&mut self, id: &str) { self.del("projects", id); self.load_all(); }
    pub fn upsert_account(&mut self, a: &AccountRecord) { self.put("accounts", &a.id, a); self.load_all(); }
    #[allow(dead_code)]
    pub fn upsert_employee(&mut self, e: &EmployeeRecord) { self.put("employees", &e.id, e); self.load_all(); }
    pub fn upsert_work_order(&mut self, w: &WorkOrder) { self.put("work_orders", &w.id, w); self.load_all(); }
    pub fn add_revision(&mut self, r: &QuoteRevision) { self.put("quote_revisions", &r.id, r); self.load_all(); }
    pub fn upsert_po(&mut self, po: &PurchaseOrder) { self.put("purchase_orders", &po.id, po); self.load_all(); }
    pub fn upsert_material(&mut self, m: &MaterialItem) { self.put("materials", &m.id, m); self.load_all(); }

    pub fn add_cash_tx(&mut self, tx: &CashTx) {
        self.put("cash_tx", &tx.id, tx);
        if !tx.account_id.is_empty() && tx.status == 0 {
            let delta = if tx.tx_type == 0 { -tx.amount } else { tx.amount };
            if let Some(a) = self.accounts.iter().find(|x| x.id == tx.account_id).cloned() {
                let mut upd = a;
                upd.balance += delta;
                self.put("accounts", &upd.id, &upd);
            }
        }
        self.load_all();
    }

    pub fn add_stock_movement(&mut self, mv: &StockMovement) {
        self.put("stock_mv", &mv.id, mv);
        let sign = if mv.direction == 0 { 1.0 } else { -1.0 };
        match mv.item_type {
            0 => if let Some(mut m) = self.materials.iter().find(|x| x.id == mv.item_id).cloned() {
                m.stock_qty = (m.stock_qty + sign * mv.quantity).max(0.0);
                self.put("materials", &m.id, &m);
            },
            1 => if let Some(mut b) = self.bands.iter().find(|x| x.id == mv.item_id).cloned() {
                b.stock_meters = (b.stock_meters + sign * mv.quantity).max(0.0);
                self.put("edge_bands", &b.id, &b);
            },
            _ => if let Some(mut h) = self.hardware.iter().find(|x| x.id == mv.item_id).cloned() {
                h.stock_qty = (h.stock_qty + sign * mv.quantity).max(0.0);
                self.put("hardware", &h.id, &h);
            },
        }
        self.load_all();
    }

    pub fn approve_and_send_to_production(&mut self, project_id: &str, mode: NestingMode) -> Option<(usize, Option<String>)> {
        let prj = self.projects.iter().find(|p| p.id == project_id)?.clone();
        let b = build_manufacturing_bundle(&prj, &self.materials, &self.bands, &self.hardware, &self.settings, mode);
        let today = today_iso();
        let mut deducted = 0usize;
        let mut missing = Vec::new();
        let mut po_total = 0.0;

        for su in &b.sheet_usage {
            if let Some(m) = self.materials.iter().find(|x| x.id == su.material_id).cloned() {
                let take = m.stock_qty.min(su.sheets as f32);
                if take > 0.0 {
                    self.add_stock_movement(&StockMovement { id: gen_id("stm"), date: today.clone(), item_type: 0, item_id: m.id.clone(), item_name: m.name.clone(), direction: 1, quantity: take, unit_price: m.purchase_price, project_id: prj.id.clone(), note: format!("{} plaka düşümü", prj.code) });
                    deducted += 1;
                }
                if su.sheets as f32 > m.stock_qty {
                    let q = su.sheets as f32 - m.stock_qty;
                    po_total += q * m.purchase_price;
                    missing.push(PurchaseOrderItem { item_type: 0, item_id: m.id, item_name: m.name, quantity: q, unit: "plaka".into(), unit_price: m.purchase_price });
                }
            }
        }
        for hr in &b.hardware {
            if let Some(h) = self.hardware.iter().find(|x| x.id == hr.hardware_id).cloned() {
                let take = h.stock_qty.min(hr.quantity);
                if take > 0.0 {
                    self.add_stock_movement(&StockMovement { id: gen_id("stm"), date: today.clone(), item_type: 2, item_id: h.id.clone(), item_name: h.name.clone(), direction: 1, quantity: take, unit_price: h.purchase_price, project_id: prj.id.clone(), note: format!("{} hırdavat düşümü", prj.code) });
                    deducted += 1;
                }
                if hr.quantity > h.stock_qty {
                    let q = hr.quantity - h.stock_qty;
                    po_total += q * h.purchase_price;
                    missing.push(PurchaseOrderItem { item_type: 2, item_id: h.id, item_name: h.name, quantity: q, unit: h.unit, unit_price: h.purchase_price });
                }
            }
        }

        let po_code = if !missing.is_empty() {
            let code = format!("SAT-2026-{:03}", self.orders.len() + 1);
            let sup_id = self.accounts.iter().find(|a| a.acc_type >= 1).map(|a| a.id.clone()).unwrap_or_default();
            self.upsert_po(&PurchaseOrder { id: gen_id("po"), code: code.clone(), supplier_id: sup_id, project_id: prj.id.clone(), status: 0, items: missing, total_amount: po_total, created_at: today.clone(), note: format!("{} eksik stok talebi", prj.code) });
            Some(code)
        } else { None };

        if !prj.account_id.is_empty() {
            if let Some(mut a) = self.accounts.iter().find(|x| x.id == prj.account_id).cloned() {
                a.balance += b.cost.grand_total;
                self.put("accounts", &a.id, &a);
            }
        }
        self.upsert_work_order(&WorkOrder {
            id: gen_id("wo"), project_id: prj.id.clone(), project_code: prj.code.clone(), project_title: prj.title.clone(),
            stage: 0, assignee_id: self.employees.first().map(|e| e.id.clone()).unwrap_or_default(),
            due_date: today.clone(), notes: format!("{} parça / {} plaka", b.cost.total_parts_count, b.cost.total_sheets), created_at: today.clone(),
        });

        let mut upd_p = prj;
        upd_p.status = "uretimde".into();
        upd_p.grand_total = b.cost.grand_total;
        upd_p.updated_at = today;
        self.upsert_project(&upd_p);
        Some((deducted, po_code))
    }

    pub fn receive_po(&mut self, po_id: &str) -> bool {
        let Some(mut po) = self.orders.iter().find(|p| p.id == po_id).cloned() else { return false };
        if po.status == 2 { return false; }
        let today = today_iso();
        for it in &po.items {
            self.add_stock_movement(&StockMovement { id: gen_id("stm"), date: today.clone(), item_type: it.item_type, item_id: it.item_id.clone(), item_name: it.item_name.clone(), direction: 0, quantity: it.quantity, unit_price: it.unit_price, project_id: po.project_id.clone(), note: format!("{} teslim girişi", po.code) });
        }
        if !po.supplier_id.is_empty() {
            if let Some(mut a) = self.accounts.iter().find(|x| x.id == po.supplier_id).cloned() {
                a.balance -= po.total_amount;
                self.put("accounts", &a.id, &a);
            }
        }
        po.status = 2;
        self.upsert_po(&po);
        true
    }

    pub fn backup_to(&self, dst: &Path) -> bool {
        std::fs::copy(&self.db_path, dst).is_ok()
    }

    #[allow(dead_code)]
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

    #[allow(dead_code)]
    pub fn set_ui_lang(&self, lang: crate::core::i18n::AppLang) {
        self.put("app_prefs", "app_ui_lang", &lang.code());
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
    }
}
