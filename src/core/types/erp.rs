use super::room::RoomDesign;
use serde::{Deserialize, Serialize};

// ============================================================
// ERP & Database Records
// ============================================================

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
pub struct ProjectRecord {
    pub id: String,
    pub code: String,
    pub title: String,
    pub account_id: String,
    pub status: String,
    pub revision: i32,
    pub design: RoomDesign,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuoteRevision {
    pub id: String,
    pub project_id: String,
    pub revision_number: i32,
    pub grand_total: f32,
    pub created_at: String,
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
