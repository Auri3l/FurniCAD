use super::cabinet_engine::generate_cabinet_parts;
use super::custom_solid::solid_to_cut_part;
use super::i18n::tr;
use super::nesting::run_nesting;
use super::room_engine::generate_auto_trim;
use super::types::*;
use serde::Serialize;
use std::collections::HashMap;

fn currency_rate_to_try(code: &str, settings: &WorkshopSettings) -> f32 {
    match code.trim().to_ascii_uppercase().as_str() {
        "EUR" | "€" => settings.fx_eur_try.max(0.01),
        "USD" | "$" => settings.fx_usd_try.max(0.01),
        _ => 1.0,
    }
}

/// Converts a unit price from `from_currency` into `to_currency` using workshop FX rates.
/// An empty `from_currency` is treated as already denominated in `to_currency`.
pub fn convert_currency(
    amount: f32,
    from_currency: &str,
    to_currency: &str,
    settings: &WorkshopSettings,
) -> f32 {
    let from = from_currency.trim();
    if from.is_empty() || from.eq_ignore_ascii_case(to_currency.trim()) {
        return amount;
    }
    let r_from = currency_rate_to_try(from, settings);
    let r_to = currency_rate_to_try(to_currency, settings);
    if (r_from - r_to).abs() < 1e-6 {
        return amount;
    }
    ((amount * r_from / r_to) * 100.0).round() / 100.0
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Serialize)]
pub struct OptionQuoteTier {
    pub tier_key: &'static str,
    pub tier_name: String,
    pub material_summary: String,
    pub hardware_brand: HardwareBrand,
    pub countertop_summary: String,
    pub subtotal: f32,
    pub total_with_vat: f32,
}

/// Computes 3 comparable client option tiers (Economic, Standard, Premium) using real nesting,
/// material/hardware catalogs, countertop pricing, profit margin, and VAT.
#[cfg_attr(not(test), allow(dead_code))]
pub fn calculate_tiered_option_quotes(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    bands: &[EdgeBandItem],
    hw: &[HardwareItem],
    settings: &WorkshopSettings,
    nesting_mode: NestingMode,
) -> [OptionQuoteTier; 3] {
    let mut ext_mats: Vec<MaterialItem> = mats.to_vec();

    // Economic sheet (Suntalam 18mm)
    let eco_mat_id = mats
        .iter()
        .filter(|m| m.thickness >= 15.0 && m.category.eq_ignore_ascii_case("suntalam"))
        .min_by(|a, b| a.sale_price.total_cmp(&b.sale_price))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| {
            let id = "mat_tier_eco_suntalam".to_string();
            ext_mats.push(MaterialItem {
                id: id.clone(),
                code: "TIER-ECO".into(),
                name: tr("18mm Ekonomik Suntalam", "18mm Economic Melamine").into(),
                category: "suntalam".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 1250.0,
                sale_price: 1550.0,
                stock_qty: 50.0,
                min_stock_qty: 5.0,
                color: [232, 234, 238, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            });
            id
        });

    // Standard front sheet (MDFLAM / HighGloss 18mm)
    let std_mat_id = mats
        .iter()
        .filter(|m| {
            m.thickness >= 15.0
                && (m.category.to_ascii_lowercase().contains("mdf")
                    || m.category.to_ascii_lowercase().contains("gloss"))
        })
        .max_by(|a, b| a.sale_price.total_cmp(&b.sale_price))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| {
            let id = "mat_tier_std_mdf".to_string();
            ext_mats.push(MaterialItem {
                id: id.clone(),
                code: "TIER-STD".into(),
                name: tr("18mm Standart MDFLAM / HighGloss", "18mm Standard MDF / HighGloss").into(),
                category: "mdf".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 2100.0,
                sale_price: 2650.0,
                stock_qty: 50.0,
                min_stock_qty: 5.0,
                color: [72, 80, 92, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            });
            id
        });

    // Premium front sheet (Acrylic / Lacquer 18mm — guaranteed higher price than Standard)
    let std_price = ext_mats
        .iter()
        .find(|m| m.id == std_mat_id)
        .map(|m| convert_currency(m.sale_price, &m.currency, &settings.currency, settings))
        .unwrap_or(2650.0);
    let prem_mat_id = mats
        .iter()
        .filter(|m| {
            m.thickness >= 15.0
                && (m.category.to_ascii_lowercase().contains("akrilik")
                    || m.category.to_ascii_lowercase().contains("acrylic")
                    || m.category.to_ascii_lowercase().contains("lake")
                    || m.category.to_ascii_lowercase().contains("lacquer"))
        })
        .max_by(|a, b| a.sale_price.total_cmp(&b.sale_price))
        .map(|m| m.id.clone())
        .unwrap_or_else(|| {
            let id = "mat_tier_premium_lake".to_string();
            let sale = (std_price * 1.75).max(4500.0).round();
            ext_mats.push(MaterialItem {
                id: id.clone(),
                code: "TIER-PRM".into(),
                name: tr("18mm Akrilik / Lake Kapak Paneli", "18mm Acrylic / Lacquer Panel").into(),
                category: "akrilik".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: (sale * 0.78).round(),
                sale_price: sale,
                stock_qty: 50.0,
                min_stock_qty: 5.0,
                color: [244, 242, 238, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            });
            id
        });

    let base_ct = project.design.auto_trim.countertop_price_per_m.max(2000.0);

    let run_tier = |body_id: &str,
                    front_id: &str,
                    brand: HardwareBrand,
                    ct_price_per_m: f32|
     -> (f32, f32) {
        let mut p = project.clone();
        p.design.auto_trim.countertop_price_per_m = ct_price_per_m;
        for cab in &mut p.design.cabinets {
            cab.body_material_id = body_id.to_string();
            cab.front_material_id = front_id.to_string();
            cab.hardware_brand = brand;
        }
        let b = build_manufacturing_bundle(&p, &ext_mats, bands, hw, settings, nesting_mode);
        (b.cost.net_total, b.cost.grand_total)
    };

    let (eco_sub, eco_tot) = run_tier(
        &eco_mat_id,
        &eco_mat_id,
        HardwareBrand::Generic,
        (base_ct * 0.70).clamp(1800.0, 2500.0).round(),
    );
    let (std_sub, std_tot) = run_tier(
        &eco_mat_id,
        &std_mat_id,
        HardwareBrand::Hettich,
        base_ct.max(3200.0).round(),
    );
    let (prm_sub, prm_tot) = run_tier(
        &std_mat_id,
        &prem_mat_id,
        HardwareBrand::Blum,
        (base_ct * 2.15).max(6800.0).round(),
    );

    [
        OptionQuoteTier {
            tier_key: "economic",
            tier_name: tr("Ekonomik Paket", "Economic Tier").to_string(),
            material_summary: tr(
                "18mm Suntalam Gövde & Kapak · Standart Hırdavat",
                "18mm Melamine Carcass & Fronts · Standard Hardware",
            )
            .to_string(),
            hardware_brand: HardwareBrand::Generic,
            countertop_summary: tr("Laminat Tezgah (38mm)", "Laminate Countertop (38mm)").to_string(),
            subtotal: eco_sub,
            total_with_vat: eco_tot,
        },
        OptionQuoteTier {
            tier_key: "standard",
            tier_name: tr("Standart Paket", "Standard Tier").to_string(),
            material_summary: tr(
                "18mm Suntalam Gövde · MDFLAM / HighGloss Kapak · Hettich",
                "18mm Melamine Carcass · MDF / HighGloss Fronts · Hettich",
            )
            .to_string(),
            hardware_brand: HardwareBrand::Hettich,
            countertop_summary: tr(
                "Kompakt / Mermerit Tezgah (38mm)",
                "Compact / Solid-Surface Countertop (38mm)",
            )
            .to_string(),
            subtotal: std_sub,
            total_with_vat: std_tot,
        },
        OptionQuoteTier {
            tier_key: "premium",
            tier_name: tr("Premium Paket", "Premium Tier").to_string(),
            material_summary: tr(
                "18mm MDF Gövde · Akrilik / Lake Kapak · Blum Frenli",
                "18mm MDF Carcass · Acrylic / Lacquer Fronts · Blum Soft-Close",
            )
            .to_string(),
            hardware_brand: HardwareBrand::Blum,
            countertop_summary: tr(
                "Kuvars / Çimstone Tezgah (38mm)",
                "Quartz / Engineered Stone Countertop (38mm)",
            )
            .to_string(),
            subtotal: prm_sub,
            total_with_vat: prm_tot,
        },
    ]
}

pub fn build_manufacturing_bundle(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    bands: &[EdgeBandItem],
    hw_cat: &[HardwareItem],
    settings: &WorkshopSettings,
    mode: NestingMode,
) -> ManufacturingBundle {
    build_manufacturing_bundle_with_scope(project, mats, bands, hw_cat, settings, mode, false)
}

pub fn build_manufacturing_bundle_with_scope(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    bands: &[EdgeBandItem],
    hw_cat: &[HardwareItem],
    settings: &WorkshopSettings,
    mode: NestingMode,
    all_rooms: bool,
) -> ManufacturingBundle {
    let mut parts = Vec::new();
    let mut hw_map: HashMap<String, HardwareReq> = HashMap::new();
    let mut imported_cost = 0.0_f32;
    let mut countertop_cost = 0.0_f32;
    let mut countertop_meters = 0.0_f32;

    let multi_room = all_rooms && project.rooms.len() > 1;
    let room_designs: Vec<(Option<&str>, &RoomDesign)> = if multi_room {
        project
            .rooms
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let d = if i == project.active_room_idx {
                    &project.design
                } else {
                    &r.design
                };
                (Some(r.name.as_str()), d)
            })
            .collect()
    } else {
        vec![(None, &project.design)]
    };

    let mut global_mod_idx = 0usize;
    let mut global_solid_idx = 0usize;
    for (room_idx, (room_name_opt, design)) in room_designs.iter().enumerate() {
        let short_room = room_name_opt.map(|n| n.split('—').next().unwrap_or(n).trim());
        for cab in &design.cabinets {
            let (mut p, h, _b, _n) = generate_cabinet_parts(cab, mats, hw_cat, global_mod_idx, Some(design));
            if let Some(rn) = short_room {
                for cp in &mut p {
                    cp.code = format!("R{}-{}", room_idx + 1, cp.code);
                    cp.module_name = format!("[{}] {}", rn, cp.module_name);
                }
            }
            parts.extend(p);
            for req in h {
                hw_map.entry(req.hardware_id.clone())
                    .and_modify(|e| e.quantity += req.quantity)
                    .or_insert(req);
            }
            global_mod_idx += 1;
        }
        for sol in &design.solids {
            if let Some(mut cp) = solid_to_cut_part(sol, mats, global_solid_idx) {
                if let Some(rn) = short_room {
                    cp.code = format!("R{}-{}", room_idx + 1, cp.code);
                    cp.module_name = format!("[{}] {}", rn, cp.module_name);
                }
                parts.push(cp);
            }
            global_solid_idx += 1;
        }
        imported_cost += design.imports.iter().map(|i| i.custom_unit_cost).sum::<f32>();
        let room_trim = generate_auto_trim(design);
        countertop_cost += room_trim.countertop_cost;
        countertop_meters += room_trim.total_countertop_meters;
    }

    let kerf = match mode {
        NestingMode::Guillotine => settings.default_saw_kerf,
        NestingMode::MaxRects => settings.default_cnc_bit_dia,
    }.max(2.0);
    let nesting = run_nesting(&parts, mats, mode, kerf, settings.default_trim_margin);

    // Sheets usage
    let mut sheet_map: HashMap<String, (String, usize)> = HashMap::new();
    for s in &nesting.sheets {
        sheet_map.entry(s.material_id.clone())
            .and_modify(|e| e.1 += 1)
            .or_insert((s.material_name.clone(), 1));
    }
    let mut sheet_usage = Vec::new();
    let mut sheets_cost = 0.0;
    let mut custom_solid_cost = 0.0;
    for (mid, (nm, cnt)) in sheet_map {
        let mat = mats.iter().find(|m| m.id == mid);
        let unit_price = mat
            .map(|m| convert_currency(m.sale_price, &m.currency, &settings.currency, settings))
            .unwrap_or(1800.0);
        let tot = cnt as f32 * unit_price;
        if mat.map(|m| m.category == "masif").unwrap_or(false) { custom_solid_cost += tot; } else { sheets_cost += tot; }
        sheet_usage.push(SheetUsage { material_id: mid, name: nm, sheets: cnt, unit_price, total_cost: tot });
    }

    // Edge band usage (+10% trim allowance)
    let mut band_map: HashMap<String, f32> = HashMap::new();
    for p in &parts {
        let b = p.edge_banding;
        let mut mm = 0.0;
        if b.top > 0.0 { mm += p.net_length; }
        if b.bottom > 0.0 { mm += p.net_length; }
        if b.left > 0.0 { mm += p.net_width; }
        if b.right > 0.0 { mm += p.net_width; }
        if mm > 0.0 {
            let bid = if !p.edge_band_id.is_empty() { p.edge_band_id.clone() } else { bands.first().map(|x| x.id.clone()).unwrap_or_else(|| "default_band".into()) };
            *band_map.entry(bid).or_default() += mm * p.quantity as f32 * 1.1 / 1000.0;
        }
    }
    let mut band_usage = Vec::new();
    let mut edge_band_cost = 0.0;
    let mut total_edge_band_meters = 0.0;
    for (bid, m) in band_map {
        let b = bands.iter().find(|x| x.id == bid);
        let rounded = (m * 10.0).round() / 10.0;
        let up = b.map(|x| x.sale_price_per_m).unwrap_or(12.0);
        let tc = rounded * up;
        edge_band_cost += tc;
        total_edge_band_meters += rounded;
        band_usage.push(BandUsage { edge_band_id: bid, name: b.map(|x| x.name.clone()).unwrap_or_else(|| "PVC Bant".into()), meters: rounded, unit_price: up, total_cost: tc });
    }

    let mut hardware: Vec<HardwareReq> = hw_map.into_values().collect();
    for hr in &mut hardware {
        if let Some(cat_item) = hw_cat.iter().find(|h| h.id == hr.hardware_id) {
            if !cat_item.currency.trim().is_empty() {
                hr.unit_price = convert_currency(
                    cat_item.sale_price,
                    &cat_item.currency,
                    &settings.currency,
                    settings,
                );
            }
        }
    }
    let hardware_cost: f32 = hardware.iter().map(|h| h.quantity * h.unit_price).sum();

    let total_area_m2: f32 = parts.iter().map(|p| p.net_length * p.net_width * p.quantity as f32 / 1_000_000.0).sum();
    let total_parts_count: usize = parts.iter().map(|p| p.quantity).sum();
    let labor_cost = if project.labor_cost > 0.0 { project.labor_cost } else { (total_area_m2 * settings.default_labor_per_m2).round() };
    let subtotal_cost = sheets_cost + custom_solid_cost + edge_band_cost + hardware_cost + imported_cost + countertop_cost + labor_cost + project.assembly_cost + project.delivery_cost;
    let profit_amount = (subtotal_cost * project.profit_margin_pct / 100.0).round();
    let net_total = subtotal_cost + profit_amount;
    let vat_amount = (net_total * project.vat_rate_pct / 100.0).round();
    let grand_total = net_total + vat_amount;

    ManufacturingBundle {
        parts,
        hardware,
        cost: CostBreakdown {
            sheets_cost,
            custom_solid_cost,
            edge_band_cost,
            hardware_cost,
            imported_cost,
            countertop_cost,
            countertop_meters,
            labor_cost,
            assembly_cost: project.assembly_cost,
            delivery_cost: project.delivery_cost,
            subtotal_cost,
            profit_margin_pct: project.profit_margin_pct,
            profit_amount,
            net_total,
            vat_rate_pct: project.vat_rate_pct,
            vat_amount,
            grand_total,
            total_sheets: nesting.sheets.len(),
            total_edge_band_meters,
            total_parts_count,
        },
        nesting,
        sheet_usage,
        band_usage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::custom_solid::solid_preset;
    use crate::db::database::default_settings;

    fn sample_catalog() -> (Vec<MaterialItem>, Vec<EdgeBandItem>, Vec<HardwareItem>, WorkshopSettings) {
        let mats = vec![
            MaterialItem { id: "mat_beyaz_sunta".into(), code: "SNT-18".into(), name: "18mm Beyaz Suntalam".into(), category: "suntalam".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 1350.0, sale_price: 1650.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [232, 234, 238, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_antrasit_mdf".into(), code: "MDF-18".into(), name: "18mm Antrasit MDFLAM".into(), category: "mdf".into(), thickness: 18.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 2100.0, sale_price: 2550.0, stock_qty: 15.0, min_stock_qty: 5.0, color: [60, 68, 80, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_arkalik_8".into(), code: "ARK-08".into(), name: "8mm Arkalık".into(), category: "arkalik".into(), thickness: 8.0, sheet_width: 2100.0, sheet_height: 2800.0, purchase_price: 820.0, sale_price: 1050.0, stock_qty: 20.0, min_stock_qty: 5.0, color: [217, 220, 226, 255], has_grain: false, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
            MaterialItem { id: "mat_masif_mese".into(), code: "MSF-36".into(), name: "36mm Masif Meşe".into(), category: "masif".into(), thickness: 36.0, sheet_width: 1220.0, sheet_height: 2440.0, purchase_price: 8900.0, sale_price: 11200.0, stock_qty: 5.0, min_stock_qty: 2.0, color: [156, 107, 59, 255], has_grain: true, currency: String::new(), texture_path: String::new(), tile_scale_mm: 600.0, gloss_level: 0.25, matched_edge_band_id: String::new() },
        ];
        let bands = vec![
            EdgeBandItem { id: "band_antrasit_08".into(), code: "PVC-08".into(), name: "0.8mm Antrasit Bant".into(), thickness: 0.8, width_mm: 22.0, purchase_price_per_m: 9.0, sale_price_per_m: 15.0, stock_meters: 400.0, min_stock_meters: 100.0, color: [51, 65, 85, 255] },
        ];
        let hws = vec![
            HardwareItem { id: "hw_mentese_frenli".into(), code: "MNT-35".into(), name: "Frenli Menteşe".into(), category: "mentese".into(), unit: "adet".into(), purchase_price: 48.0, sale_price: 80.0, stock_qty: 200.0, min_stock_qty: 40.0, currency: String::new() },
            HardwareItem { id: "hw_tandem_ray".into(), code: "RAY-50".into(), name: "Tandem Ray".into(), category: "ray".into(), unit: "takim".into(), purchase_price: 410.0, sale_price: 620.0, stock_qty: 40.0, min_stock_qty: 10.0, currency: String::new() },
            HardwareItem { id: "hw_minifix".into(), code: "MNF-15".into(), name: "Minifix".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 6.5, sale_price: 12.0, stock_qty: 1000.0, min_stock_qty: 200.0, currency: String::new() },
            HardwareItem { id: "hw_kavela".into(), code: "KVL-08".into(), name: "Kavela".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 1.2, sale_price: 2.5, stock_qty: 2000.0, min_stock_qty: 400.0, currency: String::new() },
            HardwareItem { id: "hw_raf_pimi".into(), code: "RFP-05".into(), name: "Raf Pimi".into(), category: "baglanti".into(), unit: "adet".into(), purchase_price: 2.0, sale_price: 4.0, stock_qty: 800.0, min_stock_qty: 100.0, currency: String::new() },
            HardwareItem { id: "hw_kulp_160".into(), code: "KLP-160".into(), name: "Kulp".into(), category: "kulp".into(), unit: "adet".into(), purchase_price: 65.0, sale_price: 110.0, stock_qty: 80.0, min_stock_qty: 20.0, currency: String::new() },
            HardwareItem { id: "hw_baza_ayagi".into(), code: "AYK-10".into(), name: "Baza Ayağı".into(), category: "ayak".into(), unit: "adet".into(), purchase_price: 14.0, sale_price: 25.0, stock_qty: 200.0, min_stock_qty: 50.0, currency: String::new() },
        ];
        (mats, bands, hws, default_settings())
    }

    fn base_project(design: RoomDesign) -> ProjectRecord {
        ProjectRecord {
            id: "prj_cost".into(),
            code: "PRJ-COST-1".into(),
            title: "Cost Engine Test".into(),
            account_id: "acc_1".into(),
            status: "teklif".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: 30.0,
            vat_rate_pct: 20.0,
            labor_cost: 0.0,
            assembly_cost: 4500.0,
            delivery_cost: 2000.0,
            extra_notes: String::new(),
            grand_total: 0.0,
            created_at: "2026-01-01".into(),
            updated_at: "2026-01-01".into(),
        }
    }

    #[test]
    fn test_cost_engine_sheets_bands_hardware_countertop_labor_margin_vat() {
        let (mats, bands, hws, settings) = sample_catalog();
        let mut design = RoomDesign {
            width: 3600.0,
            depth: 3000.0,
            height: 2700.0,
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        design.cabinets.push(create_cabinet_from_preset(
            "c1", CabinetCategory::Sink, 100.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "c2", CabinetCategory::Drawer, 900.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "c3", CabinetCategory::Wall, 100.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));
        design.solids.push(solid_preset("s1", 0, "mat_masif_mese"));
        design.imports.push(ImportedMeshItem {
            id: "imp1".into(),
            name: "Ankastre Fırın".into(),
            file_name: "oven.obj".into(),
            format: "obj".into(),
            width: 600.0,
            height: 600.0,
            depth: 560.0,
            estimated_area_m2: 1.0,
            material_id: String::new(),
            custom_unit_cost: 12500.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rotation_y: 0.0,
        });

        let prj = base_project(design);
        let bundle = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &settings, NestingMode::MaxRects);
        let c = &bundle.cost;

        // Every cost component must be populated and consistent
        assert!(c.total_sheets > 0);
        assert!(c.total_parts_count > 0);
        assert!(c.sheets_cost > 0.0);
        assert!(c.custom_solid_cost > 0.0, "masif solid sheet must be tracked in custom_solid_cost");
        let usage_sum: f32 = bundle.sheet_usage.iter().map(|s| s.total_cost).sum();
        assert!((usage_sum - (c.sheets_cost + c.custom_solid_cost)).abs() < 0.05);

        assert!(c.total_edge_band_meters > 0.0);
        assert!(c.edge_band_cost > 0.0);
        let band_cost_sum: f32 = bundle.band_usage.iter().map(|b| b.total_cost).sum();
        let band_m_sum: f32 = bundle.band_usage.iter().map(|b| b.meters).sum();
        assert!((band_cost_sum - c.edge_band_cost).abs() < 0.05);
        assert!((band_m_sum - c.total_edge_band_meters).abs() < 0.05);

        assert!(c.hardware_cost > 0.0);
        let hw_sum: f32 = bundle.hardware.iter().map(|h| h.quantity * h.unit_price).sum();
        assert!((hw_sum - c.hardware_cost).abs() < 0.05);

        assert!((c.imported_cost - 12500.0).abs() < 0.01);
        assert!(c.countertop_meters > 0.0 && c.countertop_cost > 0.0);
        assert!(c.labor_cost > 0.0, "auto labor_cost must compute from m2 * default_labor_per_m2");
        assert!((c.assembly_cost - 4500.0).abs() < 0.01);
        assert!((c.delivery_cost - 2000.0).abs() < 0.01);

        // Exact accounting identities
        let expected_sub = c.sheets_cost
            + c.custom_solid_cost
            + c.edge_band_cost
            + c.hardware_cost
            + c.imported_cost
            + c.countertop_cost
            + c.labor_cost
            + c.assembly_cost
            + c.delivery_cost;
        assert!((c.subtotal_cost - expected_sub).abs() < 0.05);
        assert!((c.profit_amount - (c.subtotal_cost * 0.30).round()).abs() < 0.05);
        assert!((c.net_total - (c.subtotal_cost + c.profit_amount)).abs() < 0.05);
        assert!((c.vat_amount - (c.net_total * 0.20).round()).abs() < 0.05);
        assert!((c.grand_total - (c.net_total + c.vat_amount)).abs() < 0.05);
    }

    #[test]
    fn test_cost_engine_explicit_labor_discount_and_zero_vat() {
        let (mats, bands, hws, settings) = sample_catalog();
        let mut design = RoomDesign::default();
        design.auto_trim.enabled = false;
        design.cabinets.push(create_cabinet_from_preset(
            "c1", CabinetCategory::Base, 100.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));

        let mut prj = base_project(design);
        prj.labor_cost = 7500.0; // Explicit override
        prj.profit_margin_pct = -10.0; // 10% discount
        prj.vat_rate_pct = 0.0; // VAT-exempt export
        prj.assembly_cost = 1000.0;
        prj.delivery_cost = 500.0;

        let bundle = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &settings, NestingMode::Guillotine);
        let c = &bundle.cost;

        assert!((c.labor_cost - 7500.0).abs() < 0.01);
        assert!((c.countertop_cost - 0.0).abs() < 0.01);
        assert!(c.profit_amount < 0.0, "negative margin acts as discount");
        assert!((c.net_total - (c.subtotal_cost + c.profit_amount)).abs() < 0.05);
        assert!(c.net_total < c.subtotal_cost);
        assert!((c.vat_amount - 0.0).abs() < 0.01);
        assert!((c.grand_total - c.net_total).abs() < 0.01);
    }

    #[test]
    fn test_cost_engine_empty_project_zero_cabinets_safety() {
        let (mats, bands, hws, settings) = sample_catalog();
        let mut prj = base_project(RoomDesign::default());
        prj.assembly_cost = 0.0;
        prj.delivery_cost = 0.0;
        prj.labor_cost = 0.0;

        let bundle = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &settings, NestingMode::MaxRects);
        let c = &bundle.cost;

        assert!(bundle.parts.is_empty());
        assert!(bundle.hardware.is_empty());
        assert!(bundle.sheet_usage.is_empty());
        assert!(bundle.band_usage.is_empty());
        assert_eq!(c.total_sheets, 0);
        assert_eq!(c.total_parts_count, 0);
        assert_eq!(c.sheets_cost, 0.0);
        assert_eq!(c.custom_solid_cost, 0.0);
        assert_eq!(c.edge_band_cost, 0.0);
        assert_eq!(c.hardware_cost, 0.0);
        assert_eq!(c.countertop_cost, 0.0);
        assert_eq!(c.labor_cost, 0.0);
        assert_eq!(c.subtotal_cost, 0.0);
        assert_eq!(c.grand_total, 0.0);
        assert!(c.grand_total.is_finite());
    }

    #[test]
    fn test_fx_currency_conversion_and_three_tier_option_quotes() {
        let (mut mats, bands, mut hws, mut settings) = sample_catalog();
        settings.currency = "TRY".into();
        settings.fx_eur_try = 40.0;
        settings.fx_usd_try = 36.0;

        // Verify direct FX conversion math
        assert!((convert_currency(100.0, "EUR", "TRY", &settings) - 4000.0).abs() < 0.01);
        assert!((convert_currency(100.0, "USD", "TRY", &settings) - 3600.0).abs() < 0.01);
        assert!((convert_currency(4000.0, "TRY", "EUR", &settings) - 100.0).abs() < 0.01);
        assert!((convert_currency(500.0, "", "TRY", &settings) - 500.0).abs() < 0.01);

        // Price an MDF sheet in EUR (80 EUR -> 3200 TRY) and hinges in USD (3 USD -> 108 TRY)
        mats[1].currency = "EUR".into();
        mats[1].sale_price = 80.0;
        hws[0].currency = "USD".into();
        hws[0].sale_price = 3.0;

        let mut design = RoomDesign {
            width: 3600.0,
            depth: 3000.0,
            height: 2700.0,
            auto_trim: AutoTrimConfig::default(),
            ..RoomDesign::default()
        };
        design.cabinets.push(create_cabinet_from_preset(
            "c1", CabinetCategory::Base, 100.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "c2", CabinetCategory::Drawer, 900.0, 100.0,
            "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08",
        ));

        let prj = base_project(design);
        let bundle = build_manufacturing_bundle(&prj, &mats, &bands, &hws, &settings, NestingMode::MaxRects);
        let mdf_usage = bundle.sheet_usage.iter().find(|s| s.material_id == "mat_antrasit_mdf").unwrap();
        assert!((mdf_usage.unit_price - 3200.0).abs() < 0.05, "80 EUR must convert to 3200 TRY");
        let hinge_req = bundle.hardware.iter().find(|h| h.hardware_id == "hw_mentese_frenli").unwrap();
        assert!((hinge_req.unit_price - 108.0).abs() < 0.05, "3 USD must convert to 108 TRY");

        // 3-Tier Option Quotes must be strictly ordered Economic < Standard < Premium
        let tiers = calculate_tiered_option_quotes(&prj, &mats, &bands, &hws, &settings, NestingMode::MaxRects);
        assert_eq!(tiers[0].tier_key, "economic");
        assert_eq!(tiers[1].tier_key, "standard");
        assert_eq!(tiers[2].tier_key, "premium");
        assert_eq!(tiers[0].hardware_brand, HardwareBrand::Generic);
        assert_eq!(tiers[1].hardware_brand, HardwareBrand::Hettich);
        assert_eq!(tiers[2].hardware_brand, HardwareBrand::Blum);
        assert!(tiers[0].total_with_vat > 0.0);
        assert!(
            tiers[0].total_with_vat < tiers[1].total_with_vat
                && tiers[1].total_with_vat < tiers[2].total_with_vat,
            "Expected Economic ({}) < Standard ({}) < Premium ({})",
            tiers[0].total_with_vat,
            tiers[1].total_with_vat,
            tiers[2].total_with_vat
        );
    }
}
