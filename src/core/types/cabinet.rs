use super::room::Point2D;
pub use crate::core::hardware_profiles::HardwareBrand;
use crate::core::i18n::tr;
use serde::{Deserialize, Serialize};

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
            Self::FillerStrip => tr("Kör Parça / Dolgu / Dikme & Sütun", "Filler / Divider & Pillar"),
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

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DrawerBoxSystem {
    #[default]
    Wooden16mm,
    TandemboxMetal,
    LegraboxSlim,
    SinkUCutout,
}

#[cfg_attr(not(test), allow(dead_code))]
impl DrawerBoxSystem {
    pub const ALL: [DrawerBoxSystem; 4] = [
        Self::Wooden16mm,
        Self::TandemboxMetal,
        Self::LegraboxSlim,
        Self::SinkUCutout,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wooden16mm => tr("Ahşap Kasa (16mm)", "Wooden Box (16mm)"),
            Self::TandemboxMetal => tr("Tandembox Metal Yan", "Tandembox Metal Side"),
            Self::LegraboxSlim => tr("Legrabox Slim (İnce Metal)", "Legrabox Slim Metal"),
            Self::SinkUCutout => tr("Sifon U-Kesimli Kasa", "Sink U-Cutout Box"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum GolaSystemMode {
    #[default]
    AluminumProfile,
    WoodOverhang,
}

impl GolaSystemMode {
    pub const ALL: [GolaSystemMode; 2] = [Self::AluminumProfile, Self::WoodOverhang];

    pub fn label(self) -> &'static str {
        match self {
            Self::AluminumProfile => tr("Alüminyum Gola Profili", "Aluminum Gola Profile"),
            Self::WoodOverhang => tr("Ahşap / MDF Gola (Çıkıntılı)", "Wood / MDF Gola (Overhang)"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DividerMode {
    #[default]
    FrontStrip,
    FullDepthPanel,
    Doubled36Panel,
    ClosedPillar,
}

impl DividerMode {
    pub const ALL: [DividerMode; 4] = [
        Self::FrontStrip,
        Self::FullDepthPanel,
        Self::Doubled36Panel,
        Self::ClosedPillar,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::FrontStrip => tr("Ön Kör Çıta (18mm)", "Front Filler Strip (18mm)"),
            Self::FullDepthPanel => tr("Tam Derinlik Ara Dikme", "Full-Depth Side Divider"),
            Self::Doubled36Panel => tr("Çift Katmanlı Yan Dikme (36mm)", "Doubled End Divider (36mm)"),
            Self::ClosedPillar => tr("Kapaksız Kapalı Sütun / Çerçeve", "Closed Decorative Pillar"),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum BackType {
    Groove,
    RebatedShort,
    Overlay,
    None,
}

impl BackType {
    pub const ALL: [BackType; 4] = [Self::Groove, Self::RebatedShort, Self::Overlay, Self::None];

    pub fn label(self) -> &'static str {
        match self {
            Self::Groove => tr("Kanallı (8mm)", "Grooved (8mm)"),
            Self::RebatedShort => tr("Kısa Alt/Üst (D-15mm · Atölye)", "Short Top/Bot (D-15mm · Shop)"),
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

fn default_gola_overhang_mm() -> f32 {
    20.0
}

fn default_divider_inner_strip_mm() -> f32 {
    250.0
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
    #[serde(default = "super::default_true")]
    pub dishwasher_fully_integrated: bool,
    #[serde(default = "super::default_true")]
    pub sink_alu_tray: bool,
    #[serde(default = "super::default_true")]
    pub sink_plumbing_open_back: bool,
    #[serde(default = "super::default_true")]
    pub blind_corner_side_right: bool,
    #[serde(default = "default_corner_angle_deg")]
    pub corner_angle_deg: f32,
    #[serde(default)]
    pub corner_diagonal_front: bool,
    #[serde(default)]
    pub hardware_brand: HardwareBrand,
    #[serde(default)]
    pub led_channel_enabled: bool,
    #[serde(default)]
    pub curved_radius_mm: f32,
    #[serde(default)]
    pub waterfall_sides: bool,
    #[serde(default)]
    pub gola_mode: GolaSystemMode,
    #[serde(default = "default_gola_overhang_mm")]
    pub gola_overhang_mm: f32,
    #[serde(default)]
    pub divider_mode: DividerMode,
    #[serde(default = "default_divider_inner_strip_mm")]
    pub divider_inner_strip_mm: f32,
    #[serde(default)]
    pub floor_clearance_mm: f32,
    #[serde(default = "super::default_true")]
    pub fridge_full_side_panels: bool,
    #[serde(default)]
    pub island_open_wing_mm: f32,
    #[serde(default = "super::default_true")]
    pub island_open_wing_left: bool,
    #[serde(default)]
    pub sliding_mirror_panel: bool,
    #[serde(default)]
    pub drawer_box_system: DrawerBoxSystem,
    #[serde(default)]
    pub island_back_to_back: bool,
    #[serde(default = "super::default_true")]
    pub bar_overhang_bracing: bool,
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
