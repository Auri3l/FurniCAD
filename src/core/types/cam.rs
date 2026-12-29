use super::erp::{gen_id, today_iso, OffcutItem};
use super::room::Point2D;
use serde::{Deserialize, Serialize};

// ============================================================
// Cutlist, Drilling, Nesting, CNC & Costing Types
// ============================================================

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct EdgeBandingSpec {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum GrainDirection {
    None,
    Length,
    Width,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DrillingType {
    MinifixCam,
    MinifixPin,
    Dowel,
    ShelfPin,
    HingeCup,
    HingeScrew,
    DrawerSlide,
    Handle,
    Groove,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DrillingFace {
    #[default]
    Top,
    LeftEdge,
    RightEdge,
    TopEdge,
    BottomEdge,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrillingOperation {
    pub id: String,
    pub op_type: DrillingType,
    #[serde(default)]
    pub face: DrillingFace,
    pub x: f32,
    pub y: f32,
    pub x2: f32,
    pub y2: f32,
    pub diameter: f32, // 0 for groove
    pub width: f32,
    pub depth: f32,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CutPart {
    pub id: String,
    pub code: String,
    pub module_id: String,
    pub module_name: String,
    pub name: String,
    pub material_id: String,
    pub material_name: String,
    pub thickness: f32,
    pub net_length: f32,
    pub net_width: f32,
    pub cut_length: f32,
    pub cut_width: f32,
    pub quantity: usize,
    pub grain: GrainDirection,
    #[serde(default)]
    pub grain_group: Option<String>,
    pub edge_banding: EdgeBandingSpec,
    pub edge_band_id: String,
    pub ops: Vec<DrillingOperation>,
    pub contour: Vec<Point2D>,
    pub is_custom_solid: bool,
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HardwareReq {
    pub hardware_id: String,
    pub name: String,
    pub unit: String,
    pub quantity: f32,
    pub unit_price: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum NestingMode {
    Guillotine,
    MaxRects,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct OffcutRect {
    pub x: f32,
    pub y: f32,
    pub length_mm: f32,
    pub width_mm: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacedPart {
    pub part_code: String,
    pub part_name: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotated: bool,
    #[allow(dead_code)]
    pub thickness: f32,
    pub ops: Vec<DrillingOperation>,
    pub contour: Vec<Point2D>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NestedSheet {
    pub sheet_index: usize,
    pub material_id: String,
    pub material_name: String,
    pub thickness: f32,
    pub sheet_width: f32,
    pub sheet_height: f32,
    pub trim_margin: f32,
    pub kerf: f32,
    pub placements: Vec<PlacedPart>,
    pub used_area_mm2: f32,
    pub utilization_pct: f32,
    pub waste_pct: f32,
    #[serde(default)]
    pub cut_sequence: Vec<String>,
    #[serde(default)]
    pub usable_offcuts: Vec<OffcutRect>,
    #[serde(default)]
    pub is_offcut_sheet: bool,
    #[serde(default)]
    pub offcut_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct NestingResult {
    pub sheets: Vec<NestedSheet>,
    pub unplaced_count: usize,
    pub avg_utilization_pct: f32,
    pub avg_waste_pct: f32,
    pub harvested_offcuts: Vec<OffcutItem>,
}

impl NestingResult {
    /// Builds ready-to-save `OffcutItem` records from every usable remnant harvested across all sheets.
    #[allow(dead_code)]
    pub fn collect_offcut_items(&self, source_project: &str) -> Vec<OffcutItem> {
        let today = today_iso();
        let mut out = Vec::new();
        for s in &self.sheets {
            for r in &s.usable_offcuts {
                out.push(OffcutItem {
                    id: gen_id("off"),
                    material_id: s.material_id.clone(),
                    material_name: s.material_name.clone(),
                    length_mm: (r.length_mm.max(r.width_mm) * 10.0).round() / 10.0,
                    width_mm: (r.length_mm.min(r.width_mm) * 10.0).round() / 10.0,
                    thickness_mm: s.thickness,
                    source_project: source_project.to_string(),
                    created_at: today.clone(),
                    used: false,
                });
            }
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CncTool {
    pub id: String,
    pub tool_number: i32,
    pub name: String,
    pub tool_type: i32, // 0 endmill, 1 drill, 2 groove
    pub diameter: f32,
    pub spindle_rpm: i32,
    pub feed_rate: f32,
    pub plunge_rate: f32,
    pub step_down: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CncSettings {
    /// Post-processor index:
    /// `0` = GRBL (.nc),
    /// `1` = Mach3 (.nc),
    /// `2` = Homag WoodWOP (.mpr),
    /// `3` = Biesse bSolid (.cix),
    /// `4` = SCM Xilog (.xxl),
    /// `5` = Felder Format4 (.tcn)
    pub post_processor: i32,
    pub safe_z: f32,
    pub clearance_z: f32,
    pub cut_through_extra: f32,
    pub use_tabs: bool,
    pub tab_width: f32,
    pub tab_height: f32,
    pub cut_tool_no: i32,
    pub groove_tool_no: i32,
    pub drill_tool_no: i32,
}

impl Default for CncSettings {
    fn default() -> Self {
        Self {
            post_processor: 0,
            safe_z: 25.0,
            clearance_z: 5.0,
            cut_through_extra: 0.5,
            use_tabs: true,
            tab_width: 12.0,
            tab_height: 3.0,
            cut_tool_no: 1,
            groove_tool_no: 2,
            drill_tool_no: 3,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CostBreakdown {
    pub sheets_cost: f32,
    pub custom_solid_cost: f32,
    pub edge_band_cost: f32,
    pub hardware_cost: f32,
    pub imported_cost: f32,
    pub countertop_cost: f32,
    pub countertop_meters: f32,
    pub labor_cost: f32,
    pub assembly_cost: f32,
    pub delivery_cost: f32,
    pub subtotal_cost: f32,
    pub profit_margin_pct: f32,
    pub profit_amount: f32,
    pub net_total: f32,
    pub vat_rate_pct: f32,
    pub vat_amount: f32,
    pub grand_total: f32,
    pub total_sheets: usize,
    pub total_edge_band_meters: f32,
    pub total_parts_count: usize,
}

#[derive(Clone, Debug)]
pub struct SheetUsage {
    pub material_id: String,
    #[allow(dead_code)]
    pub name: String,
    pub sheets: usize,
    #[allow(dead_code)]
    pub unit_price: f32,
    #[allow(dead_code)]
    pub total_cost: f32,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct BandUsage {
    pub edge_band_id: String,
    pub name: String,
    pub meters: f32,
    pub unit_price: f32,
    pub total_cost: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ManufacturingBundle {
    pub parts: Vec<CutPart>,
    pub hardware: Vec<HardwareReq>,
    pub nesting: NestingResult,
    pub sheet_usage: Vec<SheetUsage>,
    #[allow(dead_code)]
    pub band_usage: Vec<BandUsage>,
    pub cost: CostBreakdown,
}
