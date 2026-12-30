use super::i18n::{is_en, tr};
use super::types::*;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum MaterialStatus {
    #[allow(dead_code)]
    Ok,
    LowStock { available_sheets: f32, required_sheets: usize },
    OutOfStock { available_sheets: f32, required_sheets: usize },
    Unmapped { missing_id: String },
}

#[derive(Clone, Debug)]
pub struct MaterialDiagnostic {
    pub material_id: String,
    pub display_name: String,
    pub status: MaterialStatus,
    pub affected_cabinet_ids: Vec<String>,
    pub affected_part_count: usize,
    pub suggested_replacements: Vec<String>,
}

/// Records a `MaterialSnapshot` for every material ID currently referenced in `design`
/// that exists in `materials`, preserving older snapshots for already-missing IDs.
pub fn refresh_material_snapshots(design: &mut RoomDesign, materials: &[MaterialItem]) {
    let mut used_ids: Vec<String> = Vec::new();
    for c in &design.cabinets {
        for mid in [&c.body_material_id, &c.front_material_id, &c.back_material_id] {
            if !mid.is_empty() && !used_ids.iter().any(|x| x == mid) {
                used_ids.push(mid.clone());
            }
        }
        if !c.shelf_material_id.is_empty() && !used_ids.iter().any(|x| x == &c.shelf_material_id) {
            used_ids.push(c.shelf_material_id.clone());
        }
    }
    for s in &design.solids {
        if !s.material_id.is_empty() && !used_ids.iter().any(|x| x == &s.material_id) {
            used_ids.push(s.material_id.clone());
        }
    }
    for imp in &design.imports {
        if !imp.material_id.is_empty() && !used_ids.iter().any(|x| x == &imp.material_id) {
            used_ids.push(imp.material_id.clone());
        }
    }

    for mid in used_ids {
        if let Some(mat) = materials.iter().find(|m| m.id == mid) {
            design.material_snapshots.insert(
                mid,
                MaterialSnapshot {
                    name: mat.name.clone(),
                    color: mat.color,
                    thickness: mat.thickness,
                    has_grain: mat.has_grain,
                    sale_price: mat.sale_price,
                },
            );
        }
    }
}

/// Scans all cabinets, custom solids, and derived sheet requirements in the active project
/// against the SQLite stock catalog. Never silently hides unmapped or insufficient materials.
pub fn diagnose_project_materials(
    design: &RoomDesign,
    bundle: &ManufacturingBundle,
    materials: &[MaterialItem],
) -> Vec<MaterialDiagnostic> {
    let mut usage_cabs: HashMap<String, Vec<String>> = HashMap::new();
    let mut part_counts: HashMap<String, usize> = HashMap::new();

    for c in &design.cabinets {
        for mid in [&c.body_material_id, &c.front_material_id, &c.back_material_id] {
            if mid.is_empty() {
                continue;
            }
            let entry = usage_cabs.entry(mid.clone()).or_default();
            if !entry.contains(&c.id) {
                entry.push(c.id.clone());
            }
        }
        if c.shelf_mode == ShelfMaterialMode::Custom && !c.shelf_material_id.is_empty() {
            let entry = usage_cabs.entry(c.shelf_material_id.clone()).or_default();
            if !entry.contains(&c.id) {
                entry.push(c.id.clone());
            }
        }
    }
    for s in &design.solids {
        if !s.material_id.is_empty() {
            usage_cabs.entry(s.material_id.clone()).or_default();
        }
    }
    for p in &bundle.parts {
        *part_counts.entry(p.material_id.clone()).or_default() += p.quantity;
    }

    let mut req_sheets: HashMap<String, usize> = HashMap::new();
    for su in &bundle.sheet_usage {
        req_sheets.insert(su.material_id.clone(), su.sheets);
    }

    let mut out = Vec::new();
    let mut keys: Vec<String> = usage_cabs.keys().cloned().collect();
    keys.sort();

    for mid in keys {
        let affected_cabinet_ids = usage_cabs.remove(&mid).unwrap_or_default();
        let affected_part_count = *part_counts.get(&mid).unwrap_or(&0);
        let needed = *req_sheets.get(&mid).unwrap_or(&0);

        if let Some(mat) = materials.iter().find(|m| m.id == mid) {
            if needed > 0 && mat.stock_qty <= 0.0 {
                out.push(MaterialDiagnostic {
                    material_id: mid.clone(),
                    display_name: mat.name.clone(),
                    status: MaterialStatus::OutOfStock {
                        available_sheets: mat.stock_qty,
                        required_sheets: needed,
                    },
                    affected_cabinet_ids,
                    affected_part_count,
                    suggested_replacements: suggest_replacements(Some(mat), None, &mid, materials),
                });
            } else if needed > 0 && mat.stock_qty < needed as f32 {
                out.push(MaterialDiagnostic {
                    material_id: mid.clone(),
                    display_name: mat.name.clone(),
                    status: MaterialStatus::LowStock {
                        available_sheets: mat.stock_qty,
                        required_sheets: needed,
                    },
                    affected_cabinet_ids,
                    affected_part_count,
                    suggested_replacements: suggest_replacements(Some(mat), None, &mid, materials),
                });
            }
        } else {
            if matches!(mid.as_str(), "glass_clear" | "glass_smoked") {
                continue;
            }
            let snap = design.material_snapshots.get(&mid);
            let display_name = if let Some(s) = snap {
                if !s.name.is_empty() {
                    if is_en() {
                        format!("Missing: {} ({:.0}mm)", s.name, s.thickness)
                    } else {
                        format!("Eksik: {} ({:.0}mm)", s.name, s.thickness)
                    }
                } else if is_en() {
                    format!("Missing Material ({})", mid)
                } else {
                    format!("Eksik Malzeme ({})", mid)
                }
            } else if is_en() {
                format!("Missing Material ({})", mid)
            } else {
                format!("Eksik Malzeme ({})", mid)
            };
            out.push(MaterialDiagnostic {
                material_id: mid.clone(),
                display_name,
                status: MaterialStatus::Unmapped { missing_id: mid.clone() },
                affected_cabinet_ids,
                affected_part_count,
                suggested_replacements: suggest_replacements(None, snap, &mid, materials),
            });
        }
    }
    out
}

fn suggest_replacements(
    existing: Option<&MaterialItem>,
    snapshot: Option<&MaterialSnapshot>,
    missing_id: &str,
    catalog: &[MaterialItem],
) -> Vec<String> {
    let lower = missing_id.to_lowercase();
    let snap_lower = snapshot.map(|s| s.name.to_lowercase()).unwrap_or_default();
    let inferred_thick = existing
        .map(|m| m.thickness)
        .or_else(|| snapshot.filter(|s| s.thickness > 0.0).map(|s| s.thickness))
        .unwrap_or_else(|| {
            if lower.contains("cam") || lower.contains("_6") {
                6.0
            } else if lower.contains("8") || lower.contains("arkalik") {
                8.0
            } else if lower.contains("30") || lower.contains("masif") {
                30.0
            } else {
                18.0
            }
        });

    let mut scored: Vec<(i32, &MaterialItem)> = catalog
        .iter()
        .filter(|m| m.id != missing_id)
        .map(|m| {
            let mut score = 0i32;
            if (m.thickness - inferred_thick).abs() < 1.0 {
                score += 100;
            }
            if m.stock_qty > 0.0 {
                score += 40;
            }
            if let Some(ex) = existing {
                if m.category == ex.category {
                    score += 30;
                }
                if m.has_grain == ex.has_grain {
                    score += 15;
                }
            } else {
                if let Some(snap) = snapshot {
                    if m.has_grain == snap.has_grain {
                        score += 15;
                    }
                }
                let hint = if snap_lower.is_empty() {
                    lower.as_str()
                } else {
                    snap_lower.as_str()
                };
                if (lower.contains("mdf") || hint.contains("mdf"))
                    && (m.category.eq_ignore_ascii_case("mdflam") || m.category.eq_ignore_ascii_case("mdf"))
                {
                    score += 30;
                }
                if (lower.contains("sunta") || hint.contains("sunta"))
                    && m.category.eq_ignore_ascii_case("suntalam")
                {
                    score += 30;
                }
                if (lower.contains("mese") || hint.contains("meşe") || hint.contains("mese"))
                    && m.name.to_lowercase().contains("meşe")
                {
                    score += 25;
                }
                if (lower.contains("antrasit") || hint.contains("antrasit"))
                    && m.name.to_lowercase().contains("antrasit")
                {
                    score += 25;
                }
                if (lower.contains("beyaz") || hint.contains("beyaz"))
                    && m.name.to_lowercase().contains("beyaz")
                {
                    score += 25;
                }
            }
            (score, m)
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(4).map(|(_, m)| m.id.clone()).collect()
}

/// Remaps every reference to `old_mat_id` across all cabinets and custom solids in `design` to `new_mat_id`.
/// Returns how many field references were updated.
pub fn remap_material_in_design(design: &mut RoomDesign, old_mat_id: &str, new_mat_id: &str) -> usize {
    let mut count = 0usize;
    for c in &mut design.cabinets {
        if c.body_material_id == old_mat_id {
            c.body_material_id = new_mat_id.to_string();
            count += 1;
        }
        if c.front_material_id == old_mat_id {
            c.front_material_id = new_mat_id.to_string();
            count += 1;
        }
        if c.back_material_id == old_mat_id {
            c.back_material_id = new_mat_id.to_string();
            count += 1;
        }
        if c.shelf_mode == ShelfMaterialMode::Custom && c.shelf_material_id == old_mat_id {
            c.shelf_material_id = new_mat_id.to_string();
            count += 1;
        }
    }
    for s in &mut design.solids {
        if s.material_id == old_mat_id {
            s.material_id = new_mat_id.to_string();
            count += 1;
        }
    }
    count
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StyleTier {
    Global,
    Base,
    Upper,
    Tall,
}

impl StyleTier {
    pub const ALL: [StyleTier; 4] = [Self::Global, Self::Base, Self::Upper, Self::Tall];

    pub fn label(self) -> &'static str {
        match self {
            Self::Global => tr("Tüm Mutfak", "Whole Project"),
            Self::Base => tr("Alt Dolaplar", "Base Cabinets"),
            Self::Upper => tr("Üst Dolaplar", "Wall Cabinets"),
            Self::Tall => tr("Boy / Raydolap", "Tall / Wardrobes"),
        }
    }

    pub fn matches_cabinet(self, cab: &CabinetModule) -> bool {
        match self {
            Self::Global => true,
            Self::Base => cab.category.is_base_countertop() && cab.height < 1200.0,
            Self::Upper => cab.category.is_wall_hung(),
            Self::Tall => cab.height >= 1600.0,
        }
    }
}

/// Returns the active architectural tier label and `TierStyleDef` for `cab`,
/// cascading from specific tier override (`Alt Katman`, `Üst Katman`, `Boy Katman`)
/// down to `Genel Stil` (`palette.global`).
pub fn effective_tier_style<'a>(
    palette: &'a ProjectStylePalette,
    cab: &CabinetModule,
) -> (&'static str, &'a TierStyleDef) {
    if StyleTier::Base.matches_cabinet(cab) {
        if let Some(ref base) = palette.base {
            return (tr("Alt Katman", "Base Tier"), base);
        }
    }
    if StyleTier::Upper.matches_cabinet(cab) {
        if let Some(ref upper) = palette.upper {
            return (tr("Üst Katman", "Upper Tier"), upper);
        }
    }
    if StyleTier::Tall.matches_cabinet(cab) {
        if let Some(ref tall) = palette.tall {
            return (tr("Boy Katman", "Tall Tier"), tall);
        }
    }
    (tr("Genel Stil", "Global Style"), &palette.global)
}

/// Applies finishes/profile/handle to a specific architectural tier (Global, Base, Upper, or Tall).
pub fn apply_tier_style(
    design: &mut RoomDesign,
    tier: StyleTier,
    body_mat: Option<&str>,
    front_mat: Option<&str>,
    band_id: Option<&str>,
    door_profile: Option<DoorProfile>,
    handle_style: Option<HandleStyle>,
) -> usize {
    let mut affected = 0usize;
    for c in &mut design.cabinets {
        if !tier.matches_cabinet(c) {
            continue;
        }
        if let Some(m) = body_mat {
            c.body_material_id = m.to_string();
        }
        if let Some(m) = front_mat {
            c.front_material_id = m.to_string();
        }
        if let Some(b) = band_id {
            c.edge_band_id = b.to_string();
        }
        if let Some(p) = door_profile {
            c.door_profile = p;
        }
        if let Some(h) = handle_style {
            c.handle_style = h;
        }
        affected += 1;
    }
    affected
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::{create_cabinet_from_preset, create_custom_cabinet_preset};

    #[test]
    fn test_custom_shelf_material_diagnostic_and_virtual_glass_ignored() {
        let mut cab = create_custom_cabinet_preset(
            "c_custom",
            0,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab.shelf_mode = ShelfMaterialMode::Custom;
        cab.shelf_material_id = "mat_missing_custom_shelf".into();

        let mut cab_glass = create_custom_cabinet_preset(
            "c_glass",
            1,
            1300.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab_glass.shelf_mode = ShelfMaterialMode::Custom;
        cab_glass.shelf_material_id = "glass_clear".into();

        let mut design = RoomDesign {
            width: 4000.0,
            depth: 3000.0,
            height: 2700.0,
            collision_enabled: true,
            walls: vec![],
            fixtures: vec![],
            structures: vec![],
            cabinets: vec![cab, cab_glass],
            solids: vec![],
            imports: vec![],
            auto_trim: AutoTrimConfig::default(),
            material_snapshots: HashMap::new(),
            style_palette: ProjectStylePalette::default(),
        };
        let mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "S1".into(), name: "18mm Beyaz".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1000.0, sale_price: 1200.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [230, 230, 230, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_antrasit_mdf".into(), code: "M1".into(), name: "18mm Antrasit".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2000.0, sale_price: 2400.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [60, 68, 80, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "A8".into(), name: "8mm Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 800.0, sale_price: 1000.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [215, 218, 222, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
        ];
        let bundle = ManufacturingBundle::default();

        let diags = diagnose_project_materials(&design, &bundle, &mats);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].material_id, "mat_missing_custom_shelf");
        assert!(matches!(diags[0].status, MaterialStatus::Unmapped { .. }));

        let updated = remap_material_in_design(&mut design, "mat_missing_custom_shelf", "mat_antrasit_mdf");
        assert_eq!(updated, 1);
        assert_eq!(design.cabinets[0].shelf_material_id, "mat_antrasit_mdf");
    }

    #[test]
    fn test_material_snapshot_preservation_and_thickness_ranking() {
        let cab = create_cabinet_from_preset(
            "c_snap",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_deleted_oak_30",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let mut design = RoomDesign {
            width: 3600.0,
            depth: 3000.0,
            height: 2700.0,
            collision_enabled: true,
            walls: vec![],
            fixtures: vec![],
            structures: vec![],
            cabinets: vec![cab],
            solids: vec![],
            imports: vec![],
            auto_trim: AutoTrimConfig::default(),
            material_snapshots: HashMap::new(),
            style_palette: ProjectStylePalette::default(),
        };

        let initial_mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "S1".into(), name: "18mm Beyaz".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1000.0, sale_price: 1200.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [230, 230, 230, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_deleted_oak_30".into(), code: "O30".into(), name: "Özel Meşe Panel".into(), category: "masif".into(), thickness: 30.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 5000.0, sale_price: 6500.0, stock_qty: 5.0, min_stock_qty: 1.0, color: [165, 118, 66, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "A8".into(), name: "8mm Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 800.0, sale_price: 1000.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [215, 218, 222, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
        ];
        refresh_material_snapshots(&mut design, &initial_mats);
        assert!(design.material_snapshots.contains_key("mat_deleted_oak_30"));

        // Now remove `mat_deleted_oak_30` from catalog and add a 30mm replacement + 18mm item.
        // Also use an opaque ID that has no thickness hint in its ID string to prove snapshot drives ranking!
        design.cabinets[0].front_material_id = "sku_legacy_xyz".into();
        design.material_snapshots.insert(
            "sku_legacy_xyz".into(),
            MaterialSnapshot {
                name: "Özel Meşe Panel".into(),
                color: [165, 118, 66, 255],
                thickness: 30.0,
                has_grain: true,
                sale_price: 6500.0,
            },
        );
        let updated_mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "S1".into(), name: "18mm Beyaz".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1000.0, sale_price: 1200.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [230, 230, 230, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "A8".into(), name: "8mm Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 800.0, sale_price: 1000.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [215, 218, 222, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_thick_30".into(), code: "T30".into(), name: "30mm Doğal Meşe".into(), category: "masif".into(), thickness: 30.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 6000.0, sale_price: 7500.0, stock_qty: 8.0, min_stock_qty: 2.0, color: [160, 110, 60, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
        ];

        // Refreshing again must preserve the older missing snapshot!
        refresh_material_snapshots(&mut design, &updated_mats);
        assert!(design.material_snapshots.contains_key("sku_legacy_xyz"));

        let diags = diagnose_project_materials(&design, &ManufacturingBundle::default(), &updated_mats);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].display_name, "Eksik: Özel Meşe Panel (30mm)");
        assert_eq!(diags[0].suggested_replacements.first().map(|s| s.as_str()), Some("mat_thick_30"));
    }

    #[test]
    fn test_effective_tier_style_and_legacy_room_design_json() {
        let base_cab = create_cabinet_from_preset(
            "c_base",
            CabinetCategory::Base,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let wall_cab = create_cabinet_from_preset(
            "c_wall",
            CabinetCategory::Wall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_mese_mdf",
            "mat_arkalik_8",
            "band_mese_08",
        );
        let tall_cab = create_cabinet_from_preset(
            "c_tall",
            CabinetCategory::OvenTall,
            0.0,
            0.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );

        let mut palette = ProjectStylePalette::default();
        palette.upper = Some(TierStyleDef {
            front_material_id: "mat_mese_mdf".into(),
            ..TierStyleDef::default()
        });
        palette.tall = Some(TierStyleDef {
            door_profile: DoorProfile::Shaker,
            ..TierStyleDef::default()
        });

        let (lbl_base, st_base) = effective_tier_style(&palette, &base_cab);
        assert_eq!(lbl_base, "Genel Stil");
        assert_eq!(st_base.front_material_id, "mat_antrasit_mdf");

        let (lbl_wall, st_wall) = effective_tier_style(&palette, &wall_cab);
        assert_eq!(lbl_wall, "Üst Katman");
        assert_eq!(st_wall.front_material_id, "mat_mese_mdf");

        let (lbl_tall, st_tall) = effective_tier_style(&palette, &tall_cab);
        assert_eq!(lbl_tall, "Boy Katman");
        assert_eq!(st_tall.door_profile, DoorProfile::Shaker);

        palette.base = Some(TierStyleDef {
            handle_style: HandleStyle::Gola,
            ..TierStyleDef::default()
        });
        let (lbl_base2, st_base2) = effective_tier_style(&palette, &base_cab);
        assert_eq!(lbl_base2, "Alt Katman");
        assert_eq!(st_base2.handle_style, HandleStyle::Gola);

        // Legacy RoomDesign JSON without `material_snapshots` or `style_palette` must deserialize cleanly.
        let legacy_json = r#"{
            "width": 4000.0,
            "depth": 3200.0,
            "height": 2700.0,
            "walls": []
        }"#;
        let parsed: RoomDesign = serde_json::from_str(legacy_json)
            .expect("Legacy RoomDesign JSON must deserialize with serde defaults");
        assert_eq!(parsed.width, 4000.0);
        assert!(parsed.material_snapshots.is_empty());
        assert_eq!(parsed.style_palette.global.body_material_id, "mat_beyaz_sunta");
        assert!(parsed.style_palette.base.is_none());
    }
}
