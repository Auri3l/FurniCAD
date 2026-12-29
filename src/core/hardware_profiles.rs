use crate::core::i18n::{is_en, tr};
use serde::{Deserialize, Serialize};

/// Supported European & Turkish cabinet hardware manufacturers with real drilling templates.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum HardwareBrand {
    #[default]
    Generic,
    Blum,
    Hettich,
    Samet,
    Grass,
}

impl HardwareBrand {
    pub const ALL: [HardwareBrand; 5] = [
        Self::Generic,
        Self::Blum,
        Self::Hettich,
        Self::Samet,
        Self::Grass,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Generic => tr("Standart (Genel)", "Standard (Generic)"),
            Self::Blum => "Blum",
            Self::Hettich => "Hettich",
            Self::Samet => "Samet",
            Self::Grass => "Grass",
        }
    }

    #[allow(dead_code)]
    pub fn code(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Blum => "blum",
            Self::Hettich => "hettich",
            Self::Samet => "samet",
            Self::Grass => "grass",
        }
    }

    #[allow(dead_code)]
    pub fn from_code(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "blum" => Self::Blum,
            "hettich" => Self::Hettich,
            "samet" => Self::Samet,
            "grass" => Self::Grass,
            _ => Self::Generic,
        }
    }

    pub fn hinge_hw_id(self) -> &'static str {
        match self {
            Self::Generic => "hw_mentese_frenli",
            Self::Blum => "hw_blum_mentese",
            Self::Hettich => "hw_hettich_mentese",
            Self::Samet => "hw_samet_mentese",
            Self::Grass => "hw_grass_mentese",
        }
    }

    pub fn slide_hw_id(self) -> &'static str {
        match self {
            Self::Generic => "hw_tandem_ray",
            Self::Blum => "hw_blum_tandem",
            Self::Hettich => "hw_hettich_quadro",
            Self::Samet => "hw_samet_smart",
            Self::Grass => "hw_grass_dynapro",
        }
    }

    pub fn lift_hw_id(self) -> &'static str {
        match self {
            Self::Generic => "hw_kalkar_aventos",
            Self::Blum => "hw_blum_aventos",
            Self::Hettich => "hw_hettich_free",
            Self::Samet => "hw_samet_dlite",
            Self::Grass => "hw_grass_kinvaro",
        }
    }
}

/// Real manufacturer CNC drilling geometry & BOM pricing profile.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HardwareProfile {
    pub brand: HardwareBrand,
    pub hinge_name_tr: String,
    pub hinge_name_en: String,
    /// Distance from door hinge edge to Ø35mm cup center (C + 17.5mm).
    pub hinge_cup_setback_mm: f32,
    /// Center-to-center spacing between the two Ø3mm cup mounting screws.
    pub hinge_screw_spacing_mm: f32,
    /// Perpendicular offset from cup center toward door interior to screw axis.
    pub hinge_screw_offset_mm: f32,
    pub hinge_unit_price: f32,
    pub slide_name_tr: String,
    pub slide_name_en: String,
    /// Required clearance per side between inner carcass wall and drawer box side.
    pub slide_clearance_per_side_mm: f32,
    pub slide_unit_price: f32,
    pub lift_name_tr: String,
    pub lift_name_en: String,
    pub lift_unit_price: f32,
}

impl HardwareProfile {
    pub fn hinge_label(&self) -> &str {
        if is_en() {
            &self.hinge_name_en
        } else {
            &self.hinge_name_tr
        }
    }

    pub fn slide_label(&self) -> &str {
        if is_en() {
            &self.slide_name_en
        } else {
            &self.slide_name_tr
        }
    }

    pub fn lift_label(&self) -> &str {
        if is_en() {
            &self.lift_name_en
        } else {
            &self.lift_name_tr
        }
    }

    #[allow(dead_code)]
    pub fn to_json(&self) -> Result<String, String> {
        to_json(self)
    }

    #[allow(dead_code)]
    pub fn from_json(json: &str) -> Result<Self, String> {
        from_json(json)
    }
}

/// Returns the factory drilling & pricing profile for the given hardware brand.
pub fn profile_for(brand: HardwareBrand) -> HardwareProfile {
    match brand {
        HardwareBrand::Generic => HardwareProfile {
            brand: HardwareBrand::Generic,
            hinge_name_tr: "Frenli Tas Menteşe (Ø35mm)".into(),
            hinge_name_en: "Soft-Close Cup Hinge (Ø35mm)".into(),
            hinge_cup_setback_mm: 21.5,
            hinge_screw_spacing_mm: 45.0,
            hinge_screw_offset_mm: 9.5,
            hinge_unit_price: 80.0,
            slide_name_tr: "Frenli Gizli Tandem Ray".into(),
            slide_name_en: "Full-Extension Tandem Slide".into(),
            slide_clearance_per_side_mm: 13.0,
            slide_unit_price: 620.0,
            lift_name_tr: "Kalkar Kapak Mekanizması (Aventos)".into(),
            lift_name_en: "Lift-Up Door Mechanism (Aventos)".into(),
            lift_unit_price: 1850.0,
        },
        HardwareBrand::Blum => HardwareProfile {
            brand: HardwareBrand::Blum,
            hinge_name_tr: "Blum CLIP top BLUMOTION 110° Tas Menteşe (Ø35mm)".into(),
            hinge_name_en: "Blum CLIP top BLUMOTION 110° Cup Hinge (Ø35mm)".into(),
            hinge_cup_setback_mm: 21.5,
            hinge_screw_spacing_mm: 45.0,
            hinge_screw_offset_mm: 9.5,
            hinge_unit_price: 165.0,
            slide_name_tr: "Blum TANDEM plus BLUMOTION Tam Açılım Ray".into(),
            slide_name_en: "Blum TANDEM plus BLUMOTION Full-Ext Slide".into(),
            slide_clearance_per_side_mm: 12.5,
            slide_unit_price: 1350.0,
            lift_name_tr: "Blum AVENTOS HK top Kalkar Kapak Sistemi".into(),
            lift_name_en: "Blum AVENTOS HK top Lift System".into(),
            lift_unit_price: 3200.0,
        },
        HardwareBrand::Hettich => HardwareProfile {
            brand: HardwareBrand::Hettich,
            hinge_name_tr: "Hettich Sensys 8645i 110° Frenli Tas Menteşe (Ø35mm)".into(),
            hinge_name_en: "Hettich Sensys 8645i 110° Soft-Close Cup Hinge (Ø35mm)".into(),
            hinge_cup_setback_mm: 22.0,
            hinge_screw_spacing_mm: 52.0,
            hinge_screw_offset_mm: 5.5,
            hinge_unit_price: 150.0,
            slide_name_tr: "Hettich Quadro V6 Silent System Tam Açılım Ray".into(),
            slide_name_en: "Hettich Quadro V6 Silent System Full-Ext Slide".into(),
            slide_clearance_per_side_mm: 12.7,
            slide_unit_price: 1180.0,
            lift_name_tr: "Hettich FreeFold / FreeUp Kalkar Kapak Sistemi".into(),
            lift_name_en: "Hettich FreeFold / FreeUp Lift System".into(),
            lift_unit_price: 2850.0,
        },
        HardwareBrand::Samet => HardwareProfile {
            brand: HardwareBrand::Samet,
            hinge_name_tr: "Samet Master 110° Yavaşlatıcılı Tas Menteşe (Ø35mm)".into(),
            hinge_name_en: "Samet Master 110° Soft-Close Cup Hinge (Ø35mm)".into(),
            hinge_cup_setback_mm: 22.0,
            hinge_screw_spacing_mm: 48.0,
            hinge_screw_offset_mm: 6.0,
            hinge_unit_price: 95.0,
            slide_name_tr: "Samet Smart Slide Tam Açılım Frenli Ray".into(),
            slide_name_en: "Samet Smart Slide Full-Ext Soft-Close Slide".into(),
            slide_clearance_per_side_mm: 13.0,
            slide_unit_price: 740.0,
            lift_name_tr: "Samet D-Lite Lift Kalkar Kapak Mekanizması".into(),
            lift_name_en: "Samet D-Lite Lift-Up Mechanism".into(),
            lift_unit_price: 1950.0,
        },
        HardwareBrand::Grass => HardwareProfile {
            brand: HardwareBrand::Grass,
            hinge_name_tr: "Grass Tiomos 110° Soft-Close Tas Menteşe (Ø35mm)".into(),
            hinge_name_en: "Grass Tiomos 110° Soft-Close Cup Hinge (Ø35mm)".into(),
            hinge_cup_setback_mm: 21.5,
            hinge_screw_spacing_mm: 42.0,
            hinge_screw_offset_mm: 11.0,
            hinge_unit_price: 155.0,
            slide_name_tr: "Grass Dynapro Soft-Close Tam Açılım Ray".into(),
            slide_name_en: "Grass Dynapro Soft-Close Full-Ext Slide".into(),
            slide_clearance_per_side_mm: 13.0,
            slide_unit_price: 1260.0,
            lift_name_tr: "Grass Kinvaro T-Slim Kalkar Kapak Sistemi".into(),
            lift_name_en: "Grass Kinvaro T-Slim Lift System".into(),
            lift_unit_price: 2950.0,
        },
    }
}

pub fn to_json(profile: &HardwareProfile) -> Result<String, String> {
    serde_json::to_string_pretty(profile).map_err(|e| format!("HardwareProfile JSON serialize error: {e}"))
}

pub fn from_json(json: &str) -> Result<HardwareProfile, String> {
    serde_json::from_str(json).map_err(|e| format!("HardwareProfile JSON parse error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::{AppLang, LangGuard};

    #[test]
    fn test_hardware_profiles_dimensions_and_json_roundtrip() {
        assert_eq!(HardwareBrand::ALL.len(), 5);
        assert_eq!(HardwareBrand::from_code("blum"), HardwareBrand::Blum);
        assert_eq!(HardwareBrand::from_code("HETTICH"), HardwareBrand::Hettich);
        assert_eq!(HardwareBrand::from_code("samet"), HardwareBrand::Samet);
        assert_eq!(HardwareBrand::from_code("grass"), HardwareBrand::Grass);
        assert_eq!(HardwareBrand::from_code("unknown"), HardwareBrand::Generic);

        let blum = profile_for(HardwareBrand::Blum);
        assert!((blum.hinge_cup_setback_mm - 21.5).abs() < 0.01);
        assert!((blum.hinge_screw_spacing_mm - 45.0).abs() < 0.01);
        assert!(blum.hinge_name_tr.contains("Blum"));

        let hettich = profile_for(HardwareBrand::Hettich);
        assert!((hettich.hinge_cup_setback_mm - 22.0).abs() < 0.01);
        assert!((hettich.hinge_screw_spacing_mm - 52.0).abs() < 0.01);

        let samet = profile_for(HardwareBrand::Samet);
        assert!((samet.hinge_cup_setback_mm - 22.0).abs() < 0.01);
        assert!((samet.hinge_screw_spacing_mm - 48.0).abs() < 0.01);

        let grass = profile_for(HardwareBrand::Grass);
        assert!((grass.hinge_screw_spacing_mm - 42.0).abs() < 0.01);

        for brand in HardwareBrand::ALL {
            let p = profile_for(brand);
            assert_eq!(HardwareBrand::from_code(brand.code()), brand);
            let encoded = p.to_json().expect("serialize profile");
            let decoded = HardwareProfile::from_json(&encoded).expect("deserialize profile");
            assert_eq!(p, decoded);
            let encoded2 = to_json(&p).expect("serialize profile fn");
            let decoded2 = from_json(&encoded2).expect("deserialize profile fn");
            assert_eq!(p, decoded2);
            assert!(!brand.label().is_empty());
            assert!(!p.hinge_label().is_empty());
        }

        let _en = LangGuard::new(AppLang::En);
        assert_eq!(HardwareBrand::Generic.label(), "Standard (Generic)");
        assert!(profile_for(HardwareBrand::Generic).hinge_label().contains("Cup Hinge"));
    }
}
