use super::cabinet::{ApplianceType, CabinetModule, DoorProfile, HandleStyle};
use crate::core::i18n::tr;
use serde::{Deserialize, Serialize};

// ============================================================
// Geometry, Wall Fixtures, Structures & Room Design
// ============================================================

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum WallFixtureKind {
    Window,
    Door,
    GasPipeValve,
    WaterValve,
    ElectricalOutlet,
    CombiBoiler,
}

impl WallFixtureKind {
    pub const ALL: [WallFixtureKind; 6] = [
        Self::Window,
        Self::Door,
        Self::GasPipeValve,
        Self::WaterValve,
        Self::ElectricalOutlet,
        Self::CombiBoiler,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Window => tr("Pencere", "Window"),
            Self::Door => tr("Kapı", "Door"),
            Self::GasPipeValve => tr("Doğalgaz Borusu + Vana", "Gas Pipe + Valve"),
            Self::WaterValve => tr("Su / Pis Su Gider Vanası", "Water / Drain Valve"),
            Self::ElectricalOutlet => tr("Elektrik Prizi", "Electrical Outlet"),
            Self::CombiBoiler => tr("Kombi", "Combi Boiler"),
        }
    }

    pub fn default_dims(self) -> (f32, f32, f32, f32, bool) {
        // (width, height, depth, elevation_from_floor, has_vertical_riser)
        match self {
            Self::Window => (1200.0, 1300.0, 180.0, 950.0, false),
            Self::Door => (900.0, 2100.0, 180.0, 0.0, false),
            Self::GasPipeValve => (120.0, 220.0, 95.0, 1150.0, true),
            Self::WaterValve => (280.0, 160.0, 85.0, 520.0, false),
            Self::ElectricalOutlet => (90.0, 90.0, 40.0, 1080.0, false),
            Self::CombiBoiler => (440.0, 740.0, 320.0, 1320.0, true),
        }
    }

    pub fn is_utility(self) -> bool {
        matches!(self, Self::GasPipeValve | Self::WaterValve | Self::ElectricalOutlet | Self::CombiBoiler)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WallFixture {
    pub id: String,
    pub wall_id: String,
    pub kind: WallFixtureKind,
    pub name: String,
    pub offset_mm: f32,
    pub elevation_mm: f32,
    pub width_mm: f32,
    pub height_mm: f32,
    pub depth_mm: f32,
    pub has_vertical_riser: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomWall {
    pub id: String,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub height: f32,
    pub thickness: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum StructureType {
    Column,
    Beam,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomStructure {
    pub id: String,
    pub struct_type: StructureType,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AutoTrimConfig {
    pub enabled: bool,
    pub countertop_thickness: f32,
    pub countertop_overhang: f32,
    pub countertop_color_rgba: [u8; 4],
    pub countertop_price_per_m: f32,
    pub backsplash_height: f32,
    #[serde(default)]
    pub cornice_enabled: bool,
    #[serde(default)]
    pub light_rail_enabled: bool,
    #[serde(default)]
    pub continuous_plinth: bool,
}

impl Default for AutoTrimConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            countertop_thickness: 38.0,
            countertop_overhang: 30.0,
            countertop_color_rgba: [212, 208, 200, 255],
            countertop_price_per_m: 3200.0,
            backsplash_height: 0.0,
            cornice_enabled: false,
            light_rail_enabled: false,
            continuous_plinth: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrimBox3D {
    pub kind: u8, // 0 ct, 1 backsplash, 2 cornice, 3 light_rail, 4 plinth
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub cx: f32,
    pub cy: f32,
    pub cz: f32,
    pub x: f32,
    pub z: f32,
    pub rotation_y: f32,
    pub color: [u8; 4],
    pub cutout: ApplianceType,
    pub poly: Vec<Point2D>,
    #[serde(default)]
    pub cutout_rect: Option<[f32; 4]>,
}

#[derive(Clone, Debug, Default)]
pub struct AutoTrimResult {
    pub boxes: Vec<TrimBox3D>,
    pub total_countertop_meters: f32,
    pub countertop_cost: f32,
    pub joined_plinth_meters: f32,
    pub joined_crown_meters: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomHole2D {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub depth: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SolidKind {
    Extrude,
    Table,
    ChairPart,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomSolidItem {
    pub id: String,
    pub name: String,
    pub kind: SolidKind,
    pub profile: Vec<Point2D>,
    pub holes: Vec<CustomHole2D>,
    pub thickness: f32,
    pub fillet_radius: f32,
    pub chamfer_size: f32,
    pub material_id: String,
    pub quantity: usize,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rotation_y: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportedMeshItem {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub format: String,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    pub estimated_area_m2: f32,
    pub material_id: String,
    pub custom_unit_cost: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rotation_y: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MaterialSnapshot {
    pub name: String,
    pub color: [u8; 4],
    pub thickness: f32,
    pub has_grain: bool,
    pub sale_price: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TierStyleDef {
    pub body_material_id: String,
    pub front_material_id: String,
    pub edge_band_id: String,
    pub door_profile: DoorProfile,
    pub handle_style: HandleStyle,
}

impl Default for TierStyleDef {
    fn default() -> Self {
        Self {
            body_material_id: "mat_beyaz_sunta".to_string(),
            front_material_id: "mat_antrasit_mdf".to_string(),
            edge_band_id: "band_antrasit_08".to_string(),
            door_profile: DoorProfile::Flat,
            handle_style: HandleStyle::Bar160,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectStylePalette {
    pub global: TierStyleDef,
    pub base: Option<TierStyleDef>,
    pub upper: Option<TierStyleDef>,
    pub tall: Option<TierStyleDef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomDesign {
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    #[serde(default = "super::default_true")]
    pub collision_enabled: bool,
    pub walls: Vec<RoomWall>,
    #[serde(default)]
    pub fixtures: Vec<WallFixture>,
    #[serde(default)]
    pub structures: Vec<RoomStructure>,
    #[serde(default)]
    pub cabinets: Vec<CabinetModule>,
    #[serde(default)]
    pub solids: Vec<CustomSolidItem>,
    #[serde(default)]
    pub imports: Vec<ImportedMeshItem>,
    #[serde(default)]
    pub auto_trim: AutoTrimConfig,
    #[serde(default)]
    pub material_snapshots: std::collections::HashMap<String, MaterialSnapshot>,
    #[serde(default)]
    pub style_palette: ProjectStylePalette,
}

impl Default for RoomDesign {
    fn default() -> Self {
        Self {
            width: 0.0,
            depth: 0.0,
            height: 0.0,
            collision_enabled: true,
            walls: Vec::new(),
            fixtures: Vec::new(),
            structures: Vec::new(),
            cabinets: Vec::new(),
            solids: Vec::new(),
            imports: Vec::new(),
            auto_trim: AutoTrimConfig::default(),
            material_snapshots: std::collections::HashMap::new(),
            style_palette: ProjectStylePalette::default(),
        }
    }
}
