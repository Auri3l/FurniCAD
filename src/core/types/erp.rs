use super::cabinet::CabinetModule;
use super::room::RoomDesign;
use crate::core::i18n::tr;
#[allow(unused_imports)]
pub use crate::core::report_export::{compute_low_stock_alerts, diff_revisions};
use serde::{Deserialize, Serialize};

// ============================================================
// ERP & Database Records
// ============================================================

fn default_fx_eur() -> f32 {
    37.5
}

fn default_fx_usd() -> f32 {
    35.0
}

fn default_tile_scale() -> f32 {
    600.0
}

fn default_gloss() -> f32 {
    0.25
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkshopSettings {
    pub company_name: String,
    pub tax_office: String,
    pub tax_number: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub default_vat_rate: f32,
    pub default_profit_margin: f32,
    pub default_labor_per_m2: f32,
    pub default_assembly_fee: f32,
    pub default_delivery_fee: f32,
    pub default_saw_kerf: f32,
    pub default_cnc_bit_dia: f32,
    pub default_trim_margin: f32,
    pub currency: String,
    #[serde(default = "default_fx_eur")]
    pub fx_eur_try: f32,
    #[serde(default = "default_fx_usd")]
    pub fx_usd_try: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MaterialItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub category: String,
    pub thickness: f32,
    pub sheet_width: f32,
    pub sheet_height: f32,
    pub purchase_price: f32,
    pub sale_price: f32,
    pub stock_qty: f32,
    pub min_stock_qty: f32,
    pub color: [u8; 4],
    pub has_grain: bool,
    #[serde(default)]
    pub currency: String,
    #[serde(default)]
    pub texture_path: String,
    #[serde(default = "default_tile_scale")]
    pub tile_scale_mm: f32,
    #[serde(default = "default_gloss")]
    pub gloss_level: f32,
    #[serde(default)]
    pub matched_edge_band_id: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EdgeBandItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub thickness: f32,
    pub width_mm: f32,
    pub purchase_price_per_m: f32,
    pub sale_price_per_m: f32,
    pub stock_meters: f32,
    pub min_stock_meters: f32,
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HardwareItem {
    pub id: String,
    pub code: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub purchase_price: f32,
    pub sale_price: f32,
    pub stock_qty: f32,
    pub min_stock_qty: f32,
    #[serde(default)]
    pub currency: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PartTrackStage {
    #[default]
    Queued,
    Cut,
    EdgeBanded,
    CncMachined,
    Assembled,
    Shipped,
}

#[cfg_attr(not(test), allow(dead_code))]
impl PartTrackStage {
    pub const ALL: [PartTrackStage; 6] = [
        Self::Queued,
        Self::Cut,
        Self::EdgeBanded,
        Self::CncMachined,
        Self::Assembled,
        Self::Shipped,
    ];

    pub fn next(self) -> Self {
        match self {
            Self::Queued => Self::Cut,
            Self::Cut => Self::EdgeBanded,
            Self::EdgeBanded => Self::CncMachined,
            Self::CncMachined => Self::Assembled,
            Self::Assembled => Self::Shipped,
            Self::Shipped => Self::Shipped,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => tr("Sırada", "Queued"),
            Self::Cut => tr("Kesildi", "Cut"),
            Self::EdgeBanded => tr("Bantlandı", "Edge Banded"),
            Self::CncMachined => tr("CNC İşlendi", "CNC Machined"),
            Self::Assembled => tr("Montajlandı", "Assembled"),
            Self::Shipped => tr("Sevk Edildi", "Shipped"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartTrackRecord {
    pub part_code: String,
    pub project_id: String,
    pub module_name: String,
    pub part_name: String,
    pub stage: PartTrackStage,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AccountRecord {
    pub id: String,
    pub code: String,
    pub name: String,
    pub acc_type: i32, // 0 customer, 1 supplier, 2 both
    pub contact_person: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub balance: f32,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomEntry {
    pub id: String,
    pub name: String,
    pub design: RoomDesign,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub code: String,
    pub title: String,
    pub account_id: String,
    pub status: String,
    pub revision: i32,
    pub design: RoomDesign,
    #[serde(default)]
    pub rooms: Vec<RoomEntry>,
    #[serde(default)]
    pub active_room_idx: usize,
    pub profit_margin_pct: f32,
    pub vat_rate_pct: f32,
    pub labor_cost: f32,
    pub assembly_cost: f32,
    pub delivery_cost: f32,
    pub extra_notes: String,
    pub grand_total: f32,
    pub created_at: String,
    pub updated_at: String,
}

impl ProjectRecord {
    /// Ensures `rooms` contains at least one entry mirroring `self.design` and clamps `active_room_idx`.
    pub fn ensure_rooms_initialized(&mut self) {
        if self.rooms.is_empty() {
            self.rooms.push(RoomEntry {
                id: gen_id("room"),
                name: tr("Ana Oda", "Main Room").to_string(),
                design: self.design.clone(),
            });
            self.active_room_idx = 0;
        } else if self.active_room_idx >= self.rooms.len() {
            self.active_room_idx = 0;
        }
    }

    /// Synchronizes the active `self.design` into `self.rooms[self.active_room_idx].design`.
    pub fn sync_active_room(&mut self) {
        self.ensure_rooms_initialized();
        self.rooms[self.active_room_idx].design = self.design.clone();
    }

    /// Persists the current `self.design` to the active room entry, then switches `self.design`
    /// to room `idx` (if in range).
    pub fn switch_active_room(&mut self, idx: usize) {
        self.ensure_rooms_initialized();
        self.rooms[self.active_room_idx].design = self.design.clone();
        if idx < self.rooms.len() {
            self.active_room_idx = idx;
            self.design = self.rooms[idx].design.clone();
        }
    }

    /// Saves the current room, creates a new room initialized from the requested template,
    /// activates it, and returns its index in `self.rooms`.
    pub fn add_room(
        &mut self,
        name: String,
        shape: crate::core::room_engine::RoomShape,
        w: f32,
        d: f32,
        h: f32,
    ) -> usize {
        self.sync_active_room();
        let mut new_design = RoomDesign::default();
        crate::core::room_engine::create_room_template(&mut new_design, shape, w, d, h);
        self.rooms.push(RoomEntry {
            id: gen_id("room"),
            name,
            design: new_design.clone(),
        });
        let new_idx = self.rooms.len() - 1;
        self.active_room_idx = new_idx;
        self.design = new_design;
        new_idx
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuoteRevision {
    pub id: String,
    pub project_id: String,
    pub revision_number: i32,
    pub grand_total: f32,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClientApprovalLog {
    pub id: String,
    pub project_id: String,
    pub revision_no: usize,
    pub client_name: String,
    pub signed_at: String,
    pub locked_total: f32,
    pub currency: String,
    pub approval_hash: String,
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CashTx {
    pub id: String,
    pub date: String,
    pub due_date: String,
    pub tx_type: i32, // 0 income, 1 expense
    pub method: i32,  // 0 nakit, 1 havale, 2 kart, 3 cek_senet
    pub category: String,
    pub account_id: String,
    pub project_id: String,
    pub amount: f32,
    pub description: String,
    pub status: i32, // 0 odendi, 1 bekliyor
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StockMovement {
    pub id: String,
    pub date: String,
    pub item_type: i32, // 0 material, 1 band, 2 hardware
    pub item_id: String,
    pub item_name: String,
    pub direction: i32, // 0 in, 1 out
    pub quantity: f32,
    pub unit_price: f32,
    pub project_id: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PurchaseOrderItem {
    pub item_type: i32,
    pub item_id: String,
    pub item_name: String,
    pub quantity: f32,
    pub unit: String,
    pub unit_price: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PurchaseOrder {
    pub id: String,
    pub code: String,
    pub supplier_id: String,
    pub project_id: String,
    pub status: i32, // 0 talep, 1 siparis_verildi, 2 teslim_alindi
    pub items: Vec<PurchaseOrderItem>,
    pub total_amount: f32,
    pub created_at: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmployeeRecord {
    pub id: String,
    pub name: String,
    pub role: String,
    pub phone: String,
    pub monthly_salary: f32,
    pub daily_wage: f32,
    pub start_date: String,
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmployeeLog {
    pub id: String,
    pub employee_id: String,
    pub date: String,
    pub log_type: i32,
    pub hours_or_days: f32,
    pub amount: f32,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkOrder {
    pub id: String,
    pub project_id: String,
    pub project_code: String,
    pub project_title: String,
    pub stage: i32,
    pub assignee_id: String,
    pub due_date: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OffcutItem {
    pub id: String,
    pub material_id: String,
    pub material_name: String,
    pub length_mm: f32,
    pub width_mm: f32,
    pub thickness_mm: f32,
    pub source_project: String,
    pub created_at: String,
    pub used: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserCabinetTemplate {
    pub id: String,
    pub name: String,
    pub category_label: String,
    pub notes: String,
    pub cabinet: CabinetModule,
    pub created_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RevisionDiffReport {
    pub rev_a_label: String,
    pub rev_b_label: String,
    pub added_count: usize,
    pub removed_count: usize,
    pub price_delta: f32,
    pub details: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReorderAlert {
    pub item_id: String,
    pub item_name: String,
    pub required_qty: f32,
    pub stock_qty: f32,
    pub deficit_qty: f32,
    pub unit: String,
}

pub fn today_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn gen_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let ts = chrono::Utc::now().timestamp_millis();
    format!("{}_{}_{}", prefix, ts, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::room_engine::{create_room_template, RoomShape};
    use crate::core::types::CabinetCategory;

    #[test]
    fn test_project_record_multi_room_switching_and_legacy_serde_compat() {
        let mut main_design = RoomDesign::default();
        create_room_template(&mut main_design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        main_design.cabinets.push(create_cabinet_from_preset(
            "c_k1",
            CabinetCategory::Sink,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));

        // Simulate legacy SQLite JSON that has NO `rooms` and NO `active_room_idx` keys
        let legacy_json = serde_json::json!({
            "id": "prj_legacy",
            "code": "PRJ-OLD-1",
            "title": "Legacy Single-Room Project",
            "account_id": "",
            "status": "taslak",
            "revision": 1,
            "design": main_design,
            "profit_margin_pct": 30.0,
            "vat_rate_pct": 20.0,
            "labor_cost": 0.0,
            "assembly_cost": 0.0,
            "delivery_cost": 0.0,
            "extra_notes": "",
            "grand_total": 0.0,
            "created_at": "2026-01-01",
            "updated_at": "2026-01-01"
        });
        let mut prj: ProjectRecord =
            serde_json::from_value(legacy_json).expect("legacy ProjectRecord must deserialize");
        assert!(prj.rooms.is_empty());
        assert_eq!(prj.active_room_idx, 0);

        // Initialize & add a second room (Wardrobe room)
        prj.ensure_rooms_initialized();
        assert_eq!(prj.rooms.len(), 1);
        assert_eq!(prj.rooms[0].design.cabinets.len(), 1);

        let r2_idx = prj.add_room("Yatak Odası Gardırop".into(), RoomShape::I, 3600.0, 2800.0, 2600.0);
        assert_eq!(r2_idx, 1);
        assert_eq!(prj.active_room_idx, 1);
        assert_eq!(prj.rooms.len(), 2);
        assert!(prj.design.cabinets.is_empty());
        assert!((prj.design.width - 3600.0).abs() < 1.0);

        // Add a cabinet in Room 2, then switch back to Room 1
        prj.design.cabinets.push(create_cabinet_from_preset(
            "c_w1",
            CabinetCategory::Wardrobe,
            100.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        prj.switch_active_room(0);
        assert_eq!(prj.active_room_idx, 0);
        assert_eq!(prj.design.cabinets.len(), 1);
        assert_eq!(prj.design.cabinets[0].id, "c_k1");
        assert_eq!(prj.rooms[1].design.cabinets.len(), 1);
        assert_eq!(prj.rooms[1].design.cabinets[0].id, "c_w1");

        // Switch back to Room 2 and verify wardrobe persisted
        prj.switch_active_room(1);
        assert_eq!(prj.active_room_idx, 1);
        assert_eq!(prj.design.cabinets[0].id, "c_w1");

        // Round-trip full multi-room project through serde JSON
        let serialized = serde_json::to_string(&prj).expect("serialize multi-room");
        let reloaded: ProjectRecord = serde_json::from_str(&serialized).expect("reload multi-room");
        assert_eq!(reloaded.rooms.len(), 2);
        assert_eq!(reloaded.active_room_idx, 1);
    }
}
