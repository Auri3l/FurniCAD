use super::cabinet_engine::generate_cabinet_parts;
use super::custom_solid::solid_to_cut_part;
use super::nesting::run_nesting;
use super::room_engine::generate_auto_trim;
use super::types::*;
use std::collections::HashMap;

pub fn build_manufacturing_bundle(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    bands: &[EdgeBandItem],
    hw_cat: &[HardwareItem],
    settings: &WorkshopSettings,
    mode: NestingMode,
) -> ManufacturingBundle {
    let mut parts = Vec::new();
    let mut hw_map: HashMap<String, HardwareReq> = HashMap::new();

    for (idx, cab) in project.design.cabinets.iter().enumerate() {
        let (p, h, _b, _n) = generate_cabinet_parts(cab, mats, hw_cat, idx, Some(&project.design));
        parts.extend(p);
        for req in h {
            hw_map.entry(req.hardware_id.clone())
                .and_modify(|e| e.quantity += req.quantity)
                .or_insert(req);
        }
    }
    for (idx, sol) in project.design.solids.iter().enumerate() {
        if let Some(cp) = solid_to_cut_part(sol, mats, idx) {
            parts.push(cp);
        }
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
        let unit_price = mat.map(|m| m.sale_price).unwrap_or(1800.0);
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

    let hardware: Vec<HardwareReq> = hw_map.into_values().collect();
    let hardware_cost: f32 = hardware.iter().map(|h| h.quantity * h.unit_price).sum();
    let imported_cost: f32 = project.design.imports.iter().map(|i| i.custom_unit_cost).sum();
    let trim = generate_auto_trim(&project.design);

    let total_area_m2: f32 = parts.iter().map(|p| p.net_length * p.net_width * p.quantity as f32 / 1_000_000.0).sum();
    let total_parts_count: usize = parts.iter().map(|p| p.quantity).sum();
    let labor_cost = if project.labor_cost > 0.0 { project.labor_cost } else { (total_area_m2 * settings.default_labor_per_m2).round() };
    let subtotal_cost = sheets_cost + custom_solid_cost + edge_band_cost + hardware_cost + imported_cost + trim.countertop_cost + labor_cost + project.assembly_cost + project.delivery_cost;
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
            countertop_cost: trim.countertop_cost,
            countertop_meters: trim.total_countertop_meters,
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
