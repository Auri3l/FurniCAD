use super::i18n::tr;
use serde::{Deserialize, Serialize};

// ============================================================
// Geometry & Basic Manufacturing Types
// ============================================================

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Point2D {
    pub x: f32,
    pub y: f32,
}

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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DrillingOperation {
    pub id: String,
    pub op_type: DrillingType,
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

// ============================================================
// Parametric Cabinet & Interchangeable Categories (28 Kitchen + Wardrobe + Living)
// ============================================================

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CatalogDomain {
    #[default]
    Kitchen,
    Wardrobe,
    LivingOther,
}

impl CatalogDomain {
    pub const ALL: [CatalogDomain; 3] = [Self::Kitchen, Self::Wardrobe, Self::LivingOther];

    pub fn label(self) -> &'static str {
        match self {
            Self::Kitchen => tr("Mutfak", "Kitchen"),
            Self::Wardrobe => tr("Gardırop", "Wardrobe"),
            Self::LivingOther => tr("Diğer & Özel", "Living & Custom"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum CabinetCategory {
    Base,
    Sink,
    Hob,
    Drawer,
    Dishwasher,
    Island,
    CornerLBase,
    BlindCornerBase,
    FillerStrip,
    Wall,
    CornerLWall,
    Hood,
    LiftWall,
    Tall,
    OvenTall,
    Fridge,
    Wardrobe,
    HingedWardrobe,
    CornerWardrobe,
    SlopedWardrobe,
    DressingOpen,
    ShoeWardrobe,
    TopBridgeCabinet,
    Vanity,
    Hallway,
    TvUnit,
    Bookshelf,
    Custom,
}

impl CabinetCategory {
    pub const ALL: [CabinetCategory; 28] = [
        Self::Base,
        Self::Sink,
        Self::Hob,
        Self::Drawer,
        Self::Dishwasher,
        Self::Island,
        Self::CornerLBase,
        Self::BlindCornerBase,
        Self::FillerStrip,
        Self::Wall,
        Self::CornerLWall,
        Self::Hood,
        Self::LiftWall,
        Self::Tall,
        Self::OvenTall,
        Self::Fridge,
        Self::Wardrobe,
        Self::HingedWardrobe,
        Self::CornerWardrobe,
        Self::SlopedWardrobe,
        Self::DressingOpen,
        Self::ShoeWardrobe,
        Self::TopBridgeCabinet,
        Self::Vanity,
        Self::Hallway,
        Self::TvUnit,
        Self::Bookshelf,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Base => tr("Alt Dolap (Çift Kapak)", "Base Cabinet (Double Door)"),
            Self::Sink => tr("Evye Alt Dolabı", "Sink Base Cabinet"),
            Self::Hob => tr("Ocak Altı (Çekmeceli)", "Hob Base (Drawers)"),
            Self::Drawer => tr("Çekmeceli Alt Modül", "Drawer Base Unit"),
            Self::Dishwasher => tr("Bulaşık Makinesi Nişi", "Dishwasher Niche"),
            Self::Island => tr("Mutfak Adası", "Kitchen Island"),
            Self::CornerLBase => tr("L-Köşe Alt Dolap", "L-Corner Base Cabinet"),
            Self::BlindCornerBase => tr("Kör Köşe Alt Dolap", "Blind Corner Base"),
            Self::FillerStrip => tr("Kör Parça / Dolgu Çıtası", "Filler Strip"),
            Self::Wall => tr("Üst Dolap (Standart)", "Wall Cabinet (Standard)"),
            Self::CornerLWall => tr("L-Köşe Üst Dolap", "L-Corner Wall Cabinet"),
            Self::Hood => tr("Davlumbaz Dolabı", "Range Hood Cabinet"),
            Self::LiftWall => tr("Kalkar Kapaklı Üst", "Lift-Up Wall Cabinet"),
            Self::Tall => tr("Boy Kiler Dolabı", "Tall Pantry Cabinet"),
            Self::OvenTall => tr("Ankastre Fırın Boy", "Built-In Oven Tower"),
            Self::Fridge => tr("Buzdolabı Kabini", "Fridge Housing"),
            Self::Wardrobe => tr("Raydolap / Gardırop", "Sliding Wardrobe"),
            Self::HingedWardrobe => tr("Menteşeli Gardırop (3 Kapak)", "Hinged Wardrobe (3-Door)"),
            Self::CornerWardrobe => tr("L-Köşe Gardırop", "L-Corner Wardrobe"),
            Self::SlopedWardrobe => tr("Eğimli Tavan / Merdiven Altı", "Sloped Ceiling / Under-Stair"),
            Self::DressingOpen => tr("Açık Giyinme Modülü", "Open Dressing Module"),
            Self::ShoeWardrobe => tr("Çekmeceli / Ayakkabılık Dolap", "Drawer / Shoe Wardrobe"),
            Self::TopBridgeCabinet => tr("Yüklük / Üst Köprü Dolap", "Overhead Bridge Cabinet"),
            Self::Vanity => tr("Banyo Dolabı", "Bathroom Vanity"),
            Self::Hallway => tr("Vestiyer / Portmanto", "Hallway Coat Closet"),
            Self::TvUnit => tr("TV Ünitesi", "TV Console Unit"),
            Self::Bookshelf => tr("Kitaplık / Açık Raf", "Bookshelf / Open Shelving"),
            Self::Custom => tr("Özel Parametrik Dolap", "Custom Parametric Cabinet"),
        }
    }

    pub fn group(self) -> PresetGroup {
        match self {
            Self::Base | Self::Sink | Self::Hob | Self::Drawer | Self::Dishwasher | Self::Island => PresetGroup::Alt,
            Self::CornerLBase | Self::BlindCornerBase | Self::CornerLWall | Self::FillerStrip => PresetGroup::Kose,
            Self::Wall | Self::Hood | Self::LiftWall => PresetGroup::Ust,
            Self::Tall | Self::OvenTall | Self::Fridge => PresetGroup::Boy,
            Self::Wardrobe
            | Self::HingedWardrobe
            | Self::CornerWardrobe
            | Self::SlopedWardrobe
            | Self::DressingOpen
            | Self::ShoeWardrobe
            | Self::TopBridgeCabinet => PresetGroup::Raydolap,
            Self::Vanity | Self::Hallway | Self::TvUnit | Self::Bookshelf | Self::Custom => PresetGroup::Diger,
        }
    }

    pub fn domain(self) -> CatalogDomain {
        match self {
            Self::Base
            | Self::Sink
            | Self::Hob
            | Self::Drawer
            | Self::Dishwasher
            | Self::Island
            | Self::CornerLBase
            | Self::BlindCornerBase
            | Self::FillerStrip
            | Self::Wall
            | Self::CornerLWall
            | Self::Hood
            | Self::LiftWall
            | Self::Tall
            | Self::OvenTall
            | Self::Fridge => CatalogDomain::Kitchen,
            Self::Wardrobe
            | Self::HingedWardrobe
            | Self::CornerWardrobe
            | Self::SlopedWardrobe
            | Self::DressingOpen
            | Self::ShoeWardrobe
            | Self::TopBridgeCabinet => CatalogDomain::Wardrobe,
            Self::Vanity | Self::Hallway | Self::TvUnit | Self::Bookshelf | Self::Custom => {
                CatalogDomain::LivingOther
            }
        }
    }

    pub fn sub_group_label(self) -> &'static str {
        match self {
            Self::Base | Self::Sink | Self::Hob | Self::Drawer | Self::Dishwasher | Self::Island => {
                tr("Alt Dolaplar & Ada", "Base Cabinets & Island")
            }
            Self::CornerLBase | Self::BlindCornerBase | Self::CornerLWall | Self::FillerStrip => {
                tr("Köşe & Dolgu", "Corner & Fillers")
            }
            Self::Wall | Self::Hood | Self::LiftWall => tr("Üst Dolaplar", "Wall Cabinets"),
            Self::Tall | Self::OvenTall | Self::Fridge => tr("Boy & Ankastre", "Tall & Built-In Appliances"),
            Self::Wardrobe | Self::HingedWardrobe | Self::CornerWardrobe | Self::SlopedWardrobe => {
                tr("Ana Gardıroplar", "Main Wardrobes")
            }
            Self::DressingOpen | Self::ShoeWardrobe | Self::TopBridgeCabinet => {
                tr("Giyinme Odası & Yüklük", "Dressing Room & Overhead")
            }
            Self::Vanity | Self::Hallway | Self::TvUnit | Self::Bookshelf | Self::Custom => {
                tr("Banyo, Yaşam & Özel", "Bath, Living & Custom")
            }
        }
    }

    pub fn short_spec(self) -> &'static str {
        match self {
            Self::Base => tr("800×820×560 · 2 Kapak", "800×820×560 · 2 Doors"),
            Self::Sink => tr("800×820×560 · Düşey Kayıt · Açık Tesisat", "800×820×560 · Vertical Rails · Open Plumbing"),
            Self::Hob => tr("800×820×560 · 3 Çekmece", "800×820×560 · 3 Drawers"),
            Self::Drawer => tr("600×820×560 · 3 Çekmece", "600×820×560 · 3 Drawers"),
            Self::Dishwasher => tr("600×820×560 · Tam Ankastre", "600×820×560 · Fully Integrated"),
            Self::Island => tr("1800×820×900 · Bar Çıkıntı", "1800×820×900 · Bar Overhang"),
            Self::CornerLBase => tr("900×820×560 · Parametrik Köşe", "900×820×560 · Parametric Corner"),
            Self::BlindCornerBase => tr("1000×820×560 · Kör Köşe + 50mm Dikme", "1000×820×560 · Blind Corner + 50mm Post"),
            Self::FillerStrip => tr("100×820×560 · Dolgu", "100×820×560 · Filler"),
            Self::Wall => tr("800×720×330 · 2 Raf", "800×720×330 · 2 Shelves"),
            Self::CornerLWall => tr("650×720×330 · Parametrik Köşe", "650×720×330 · Parametric Corner"),
            Self::Hood => tr("600×520×330 · Davlumbaz", "600×520×330 · Range Hood"),
            Self::LiftWall => tr("800×420×330 · Kalkar Kapak", "800×420×330 · Lift-Up Door"),
            Self::Tall => tr("600×2180×580 · 5 Raf", "600×2180×580 · 5 Shelves"),
            Self::OvenTall => tr("600×2180×580 · Fırın + Üst Dolap", "600×2180×580 · Oven + Upper Cab"),
            Self::Fridge => tr("780×2180×620 · Niş + Üst Dolap", "780×2180×620 · Niche + Top Cab"),
            Self::Wardrobe => tr("1800×2400×620 · Sürgülü", "1800×2400×620 · Sliding"),
            Self::HingedWardrobe => tr("1200×2400×600 · 3 Kapak", "1200×2400×600 · 3 Doors"),
            Self::CornerWardrobe => tr("1100×2400×600 · Parametrik Köşe", "1100×2400×600 · Parametric Corner"),
            Self::SlopedWardrobe => tr("1600×2400×580 · Eğimli", "1600×2400×580 · Sloped"),
            Self::DressingOpen => tr("900×2400×550 · Açık Sistem", "900×2400×550 · Open System"),
            Self::ShoeWardrobe => tr("800×2400×550 · 5 Raf + 3 Çek.", "800×2400×550 · 5 Shelves + 3 Drw"),
            Self::TopBridgeCabinet => tr("1200×500×600 · Üst Köprü", "1200×500×600 · Top Bridge"),
            Self::Vanity => tr("900×600×460 · Asma Banyo", "900×600×460 · Wall-Hung Vanity"),
            Self::Hallway => tr("1200×2300×420 · Askı + Raf", "1200×2300×420 · Rod + Shelves"),
            Self::TvUnit => tr("1800×500×420 · 2 Kapak", "1800×500×420 · 2 Doors"),
            Self::Bookshelf => tr("900×2100×320 · 5 Açık Raf", "900×2100×320 · 5 Open Shelves"),
            Self::Custom => tr("1200×820×560 · Parametrik", "1200×820×560 · Parametric"),
        }
    }

    pub fn is_l_corner(self) -> bool {
        matches!(self, Self::CornerLBase | Self::CornerLWall | Self::CornerWardrobe)
    }

    pub fn is_base_countertop(self) -> bool {
        matches!(
            self,
            Self::Base
                | Self::Sink
                | Self::Hob
                | Self::Drawer
                | Self::Dishwasher
                | Self::Island
                | Self::CornerLBase
                | Self::BlindCornerBase
        )
    }

    pub fn is_wall_hung(self) -> bool {
        matches!(self, Self::Wall | Self::CornerLWall | Self::Hood | Self::LiftWall)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PresetGroup {
    Alt,
    Kose,
    Ust,
    Boy,
    Raydolap,
    Diger,
}

impl PresetGroup {
    pub const ALL: [PresetGroup; 6] = [Self::Alt, Self::Kose, Self::Ust, Self::Boy, Self::Raydolap, Self::Diger];
    pub fn label(self) -> &'static str {
        match self {
            Self::Alt => tr("Alt Mutfak", "Base Kitchen"),
            Self::Kose => tr("Köşe / Dolgu", "Corner / Filler"),
            Self::Ust => tr("Üst Mutfak", "Wall Kitchen"),
            Self::Boy => tr("Boy / Ankastre", "Tall / Built-In"),
            Self::Raydolap => tr("Gardırop", "Wardrobe"),
            Self::Diger => tr("Banyo & Diğer", "Bath & Other"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DoorProfile {
    Flat,
    Shaker,
    CncFramed,
    Glass,
    Gola,
}

impl DoorProfile {
    pub const ALL: [DoorProfile; 5] = [Self::Flat, Self::Shaker, Self::CncFramed, Self::Glass, Self::Gola];
    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => tr("Düz Modern", "Flat Modern"),
            Self::Shaker => tr("Shaker Çerçeve", "Shaker Frame"),
            Self::CncFramed => tr("CNC Göbekli", "CNC Raised Panel"),
            Self::Glass => tr("Camlı Vitrin", "Glass Display"),
            Self::Gola => tr("Kulpsuz Gola", "Handleless Gola"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum HandleStyle {
    Bar160,
    Knob,
    EdgeProfile,
    Gola,
}

impl HandleStyle {
    pub const ALL: [HandleStyle; 4] = [Self::Bar160, Self::Knob, Self::EdgeProfile, Self::Gola];
    pub fn label(self) -> &'static str {
        match self {
            Self::Bar160 => tr("Profil Kulp (160mm)", "Bar Handle (160mm)"),
            Self::Knob => tr("Düğme Kulp", "Knob Handle"),
            Self::EdgeProfile => tr("Gizli Kenar Kulp", "Concealed Edge Pull"),
            Self::Gola => tr("Kulpsuz (Gola)", "Handleless (Gola)"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DoorStyle {
    Overlay,
    Inset,
    Sliding,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum DoorSwing {
    Double,
    Left,
    Right,
    Lift,
    Sliding,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackType {
    Groove,
    Overlay,
    None,
}

#[allow(dead_code)]
impl BackType {
    pub const ALL: [BackType; 3] = [Self::Groove, Self::Overlay, Self::None];

    pub fn label(self) -> &'static str {
        match self {
            Self::Groove => tr("Kanallı (8mm)", "Grooved (8mm)"),
            Self::Overlay => tr("Çakma Arkalık", "Overlay Back"),
            Self::None => tr("Arkalıksız (Açık)", "No Back (Open)"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShelfMaterialMode {
    #[default]
    Body,
    Front,
    ClearGlass,
    SmokedGlass,
    Custom,
}

#[allow(dead_code)]
impl ShelfMaterialMode {
    pub const ALL: [ShelfMaterialMode; 5] = [
        Self::Body,
        Self::Front,
        Self::ClearGlass,
        Self::SmokedGlass,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Body => tr("Gövde Malzemesi", "Carcass Material"),
            Self::Front => tr("Kapak Rengi", "Front Material"),
            Self::ClearGlass => tr("Şeffaf Cam Raf (6mm)", "Clear Glass Shelf (6mm)"),
            Self::SmokedGlass => tr("Füme Cam Raf (6mm)", "Smoked Glass Shelf (6mm)"),
            Self::Custom => tr("Özel Malzeme", "Custom Material"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum EndPanelMode {
    #[default]
    None,
    FrontMatch,
    FullToFloor,
    ShakerMatch,
    GlassSide,
}

#[allow(dead_code)]
impl EndPanelMode {
    pub const ALL: [EndPanelMode; 5] = [
        Self::None,
        Self::FrontMatch,
        Self::FullToFloor,
        Self::ShakerMatch,
        Self::GlassSide,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => tr("Yok (Standart Gövde)", "None (Standard Carcass)"),
            Self::FrontMatch => tr("Yan Kapama (Kapak Rengi)", "End Panel (Front Match)"),
            Self::FullToFloor => tr("Yere Kadar Yan Kapama", "Full-to-Floor End Panel"),
            Self::ShakerMatch => tr("Shaker Çerçeveli Yan", "Shaker Framed End Panel"),
            Self::GlassSide => tr("Camlı Yan Panel", "Glass Side Panel"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TopPanelMode {
    #[default]
    Auto,
    SolidTop,
    Stretchers,
    Open,
}

#[allow(dead_code)]
impl TopPanelMode {
    pub const ALL: [TopPanelMode; 4] = [
        Self::Auto,
        Self::SolidTop,
        Self::Stretchers,
        Self::Open,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => tr("Otomatik", "Auto"),
            Self::SolidTop => tr("Tam Üst Tabla", "Solid Top Panel"),
            Self::Stretchers => tr("Kayıtlı (Tezgah Altı)", "Stretchers (Under Counter)"),
            Self::Open => tr("Üstü Açık", "Open Top"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BaseSupportMode {
    #[default]
    ContinuousPlinth,
    PlinthBoard,
    VisibleLegs,
    None,
}

#[allow(dead_code)]
impl BaseSupportMode {
    pub const ALL: [BaseSupportMode; 4] = [
        Self::ContinuousPlinth,
        Self::PlinthBoard,
        Self::VisibleLegs,
        Self::None,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ContinuousPlinth => tr("Birleşik Baza (Sıra)", "Continuous Plinth (Run)"),
            Self::PlinthBoard => tr("Tekil Baza (Modül)", "Per-Module Plinth"),
            Self::VisibleLegs => tr("Görünür Ayak (Bazasız)", "Visible Legs (No Plinth)"),
            Self::None => tr("Ayaksız / Askılı", "None / Wall-Hung"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LegStyle {
    #[default]
    ChromeRound,
    MatteBlackSquare,
    WoodTapered,
    BrushedBrass,
}

#[allow(dead_code)]
impl LegStyle {
    pub const ALL: [LegStyle; 4] = [
        Self::ChromeRound,
        Self::MatteBlackSquare,
        Self::WoodTapered,
        Self::BrushedBrass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ChromeRound => tr("Krom Yuvarlak", "Chrome Round"),
            Self::MatteBlackSquare => tr("Mat Siyah Kare", "Matte Black Square"),
            Self::WoodTapered => tr("Ahşap Konik", "Tapered Wood"),
            Self::BrushedBrass => tr("Fırçalı Pirinç", "Brushed Brass"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum TrimJoinMode {
    #[default]
    None,
    PerModule,
    JoinedRun,
}

#[allow(dead_code)]
impl TrimJoinMode {
    pub const ALL: [TrimJoinMode; 3] = [Self::None, Self::PerModule, Self::JoinedRun];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => tr("Yok", "None"),
            Self::PerModule => tr("Modül Bazlı (Tekil)", "Per Module"),
            Self::JoinedRun => tr("Birleşik Sıra", "Joined Run"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HoodStyle {
    #[default]
    BuiltInCabinet,
    FrontWoodFascia,
    ChimneyExposed,
    SlopedGlass,
}

#[allow(dead_code)]
impl HoodStyle {
    pub const ALL: [HoodStyle; 4] = [
        Self::BuiltInCabinet,
        Self::FrontWoodFascia,
        Self::ChimneyExposed,
        Self::SlopedGlass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BuiltInCabinet => tr("Dolap İçi Gömme", "Built-In Cabinet"),
            Self::FrontWoodFascia => tr("Önden Ahşap (2 Kayıt)", "Front Wood Fascia (2 Rails)"),
            Self::ChimneyExposed => tr("Açık Bacalı (T-Tipi)", "Exposed Chimney (T-Type)"),
            Self::SlopedGlass => tr("Eğik Camlı", "Sloped Glass"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HoodFinish {
    #[default]
    Inox,
    MatteBlack,
    WhiteGlass,
}

#[allow(dead_code)]
impl HoodFinish {
    pub const ALL: [HoodFinish; 3] = [Self::Inox, Self::MatteBlack, Self::WhiteGlass];

    pub fn label(self) -> &'static str {
        match self {
            Self::Inox => tr("Paslanmaz İnox", "Stainless Inox"),
            Self::MatteBlack => tr("Mat Siyah", "Matte Black"),
            Self::WhiteGlass => tr("Beyaz Cam", "White Glass"),
        }
    }
}

fn default_fascia_height() -> f32 {
    220.0
}

fn default_hood_rail_w() -> f32 {
    100.0
}

fn default_duct_diam() -> f32 {
    150.0
}

fn default_crown_height() -> f32 {
    55.0
}

fn default_fridge_niche_h() -> f32 {
    1860.0
}

fn default_fridge_vent_gap() -> f32 {
    50.0
}

fn default_fridge_top_swing() -> DoorSwing {
    DoorSwing::Lift
}

fn default_oven_base_h() -> f32 {
    720.0
}

fn default_corner_angle_deg() -> f32 {
    90.0
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HoodConfig {
    #[serde(default)]
    pub style: HoodStyle,
    #[serde(default)]
    pub finish: HoodFinish,
    #[serde(default = "default_fascia_height")]
    pub fascia_height_mm: f32,
    #[serde(default)]
    pub fascia_bottom_offset_mm: f32,
    #[serde(default)]
    pub fascia_front_offset_mm: f32,
    #[serde(default = "default_hood_rail_w")]
    pub rail_width_mm: f32,
    #[serde(default)]
    pub include_side_panels: bool,
    #[serde(default)]
    pub show_chimney_box: bool,
    #[serde(default = "default_duct_diam")]
    pub duct_diameter_mm: f32,
}

impl Default for HoodConfig {
    fn default() -> Self {
        Self {
            style: HoodStyle::BuiltInCabinet,
            finish: HoodFinish::Inox,
            fascia_height_mm: default_fascia_height(),
            fascia_bottom_offset_mm: 0.0,
            fascia_front_offset_mm: 0.0,
            rail_width_mm: default_hood_rail_w(),
            include_side_panels: false,
            show_chimney_box: false,
            duct_diameter_mm: default_duct_diam(),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ApplianceType {
    None,
    Sink,
    Hob,
    Oven,
    Microwave,
    Hood,
    Fridge,
    Dishwasher,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CabinetModule {
    pub id: String,
    pub name: String,
    pub category: CabinetCategory,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub rotation_y: f32,
    pub board_thickness: f32,
    pub back_thickness: f32,
    pub back_type: BackType,
    pub plinth_height: f32,
    pub shelf_count: i32,
    pub door_count: i32,
    pub door_style: DoorStyle,
    pub door_swing: DoorSwing,
    pub door_profile: DoorProfile,
    pub handle_style: HandleStyle,
    pub drawer_count: i32,
    pub door_gap: f32,
    pub corner_width_b: f32,
    pub corner_depth_b: f32,
    pub section_count: i32,
    pub has_hanging_rod: bool,
    pub inner_drawer_count: i32,
    pub slope_side: i32, // 0 none, 1 left, 2 right
    pub slope_end_height: f32,
    pub auto_notch: bool,
    pub appliance: ApplianceType,
    pub body_material_id: String,
    pub front_material_id: String,
    pub back_material_id: String,
    pub edge_band_id: String,
    pub body_band_thickness: f32,
    pub front_band_thickness: f32,
    pub use_minifix: bool,
    pub use_dowels: bool,
    pub use_shelf_pins: bool,
    #[serde(default)]
    pub shelf_mode: ShelfMaterialMode,
    #[serde(default)]
    pub shelf_material_id: String,
    #[serde(default)]
    pub shelf_thickness: f32,
    #[serde(default)]
    pub left_end_panel: EndPanelMode,
    #[serde(default)]
    pub right_end_panel: EndPanelMode,
    #[serde(default)]
    pub top_panel_mode: TopPanelMode,
    #[serde(default)]
    pub per_door_swings: Vec<DoorSwing>,
    #[serde(default)]
    pub bar_overhang_mm: f32,
    #[serde(default)]
    pub base_support: BaseSupportMode,
    #[serde(default)]
    pub leg_style: LegStyle,
    #[serde(default)]
    pub crown_mode: TrimJoinMode,
    #[serde(default = "default_crown_height")]
    pub crown_height_mm: f32,
    #[serde(default)]
    pub light_rail_mode: TrimJoinMode,
    #[serde(default)]
    pub hood_config: HoodConfig,
    #[serde(default = "default_fridge_niche_h")]
    pub fridge_niche_height_mm: f32,
    #[serde(default = "default_fridge_vent_gap")]
    pub fridge_vent_gap_mm: f32,
    #[serde(default = "default_fridge_top_swing")]
    pub fridge_top_door_swing: DoorSwing,
    #[serde(default)]
    pub has_microwave_niche: bool,
    #[serde(default = "default_oven_base_h")]
    pub oven_base_height_mm: f32,
    #[serde(default = "default_true")]
    pub dishwasher_fully_integrated: bool,
    #[serde(default = "default_true")]
    pub sink_alu_tray: bool,
    #[serde(default = "default_true")]
    pub sink_plumbing_open_back: bool,
    #[serde(default = "default_true")]
    pub blind_corner_side_right: bool,
    #[serde(default = "default_corner_angle_deg")]
    pub corner_angle_deg: f32,
    #[serde(default)]
    pub corner_diagonal_front: bool,
}

// ============================================================
// Wall Fixtures (Window, Door, Gas Pipe/Valve, Water, Outlet, Combi)
// ============================================================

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

    #[allow(dead_code)]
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

#[allow(dead_code)]
impl StructureType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Column => tr("Kolon", "Column"),
            Self::Beam => tr("Kiriş", "Beam"),
        }
    }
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
    #[serde(default = "default_true")]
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

fn default_true() -> bool {
    true
}

// ============================================================
// 3D Geometry Output Types
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part3DRole {
    Body,
    Door,
    Drawer,
    Shelf,
    Rod,
    Appliance,
    Glass,
    EndPanel,
    GlassShelf,
    SideLeft,
    SideRight,
    Back,
    Plinth,
    Leg,
    Crown,
    LightRail,
    HoodFascia,
    HoodRail,
    HoodDuct,
}

#[derive(Clone, Debug)]
pub struct Part3DBox {
    pub w: f32,
    pub h: f32,
    pub d: f32,
    pub cx: f32,
    pub cy: f32,
    pub cz: f32,
    pub material_id: String,
    pub role: Part3DRole,
    pub door_swing: DoorSwing,
    pub hinge_pivot: [f32; 3],
    pub appliance: ApplianceType,
    pub poly: Vec<Point2D>,
    pub poly_plane: u8, // 0 none, 1 xz, 2 xy
    pub extrude_depth: f32,
    pub poly_origin: [f32; 3],
    pub rot_y_deg: f32,
}

#[derive(Clone, Debug)]
pub struct CabinetNotch {
    pub corner: u8, // 0 back_left, 1 back_right, 2 top_back
    pub notch_w: f32,
    pub notch_d: f32,
    #[allow(dead_code)]
    pub notch_h: f32,
    #[allow(dead_code)]
    pub structure_id: String,
    pub structure_name: String,
}

#[derive(Clone, Debug)]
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
}

#[derive(Clone, Debug, Default)]
pub struct AutoTrimResult {
    pub boxes: Vec<TrimBox3D>,
    pub total_countertop_meters: f32,
    pub countertop_cost: f32,
    #[allow(dead_code)]
    pub joined_plinth_meters: f32,
    #[allow(dead_code)]
    pub joined_crown_meters: f32,
}

// ============================================================
// Nesting & CNC
// ============================================================

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum NestingMode {
    Guillotine,
    MaxRects,
}

#[derive(Clone, Debug)]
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

#[derive(Clone, Debug)]
pub struct NestedSheet {
    pub sheet_index: usize,
    pub material_id: String,
    pub material_name: String,
    pub thickness: f32,
    pub sheet_width: f32,
    pub sheet_height: f32,
    #[allow(dead_code)]
    pub trim_margin: f32,
    #[allow(dead_code)]
    pub kerf: f32,
    pub placements: Vec<PlacedPart>,
    pub used_area_mm2: f32,
    pub utilization_pct: f32,
    pub waste_pct: f32,
}

#[derive(Clone, Debug, Default)]
pub struct NestingResult {
    pub sheets: Vec<NestedSheet>,
    pub unplaced_count: usize,
    pub avg_utilization_pct: f32,
    pub avg_waste_pct: f32,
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
    pub post_processor: i32, // 0 GRBL, 1 Mach3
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

#[derive(Clone, Debug, Default)]
pub struct CostBreakdown {
    pub sheets_cost: f32,
    pub custom_solid_cost: f32,
    pub edge_band_cost: f32,
    pub hardware_cost: f32,
    #[allow(dead_code)]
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
