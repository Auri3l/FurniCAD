use super::cam_export::{export_cutlist_csv, export_sheet_dxf, export_sheet_gcode};
use super::i18n::{is_en, tr};
use super::module_drawing::{
    build_module_drawing_spec, export_all_module_drawings_html, export_module_drawing_dxf,
    export_module_drawing_svg,
};
use super::types::*;
use std::collections::HashMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct WorkshopPackSummary {
    pub folder: PathBuf,
    pub file_count: usize,
    pub sheet_count: usize,
    pub module_drawing_count: usize,
    pub errors: Vec<String>,
}

pub fn sanitize_filename_part(raw: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_us = false;
    for ch in raw.chars() {
        let mapped = match ch {
            'ç' | 'Ç' => Some('c'),
            'ğ' | 'Ğ' => Some('g'),
            'ı' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ş' | 'Ş' => Some('s'),
            'ü' | 'Ü' => Some('u'),
            c if c.is_ascii_alphanumeric() || c == '-' => Some(c),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn edge_css_border(mm: f32) -> &'static str {
    if mm >= 0.8 {
        "3px solid #f59e0b"
    } else if mm > 0.0 {
        "2px solid #0284c7"
    } else {
        "1px dashed #cbd5e1"
    }
}

pub fn build_quote_html(p: &ProjectRecord, acc: Option<&AccountRecord>, b: &ManufacturingBundle, s: &WorkshopSettings) -> String {
    let c = &b.cost;
    let cur = match s.currency.as_str() { "USD" => "$", "EUR" => "€", _ => "₺" };
    let en = is_en();
    let mut h = String::with_capacity(8192);
    let _ = write!(h, "<!doctype html><html lang='{}'><head><meta charset='utf-8'><title>{} {}</title>\
<style>*{{box-sizing:border-box;font-family:'Segoe UI',Arial,sans-serif}}body{{margin:0;padding:24px;color:#1e293b;font-size:12px}}\
.hdr{{display:flex;justify-content:space-between;border-bottom:3px solid #f59e0b;padding-bottom:10px;margin-bottom:14px}}\
table{{width:100%;border-collapse:collapse;margin-bottom:12px}}th{{background:#1e293b;color:#fff;padding:6px;text-align:left}}\
td{{border-bottom:1px solid #e2e8f0;padding:5px 6px}}.r{{text-align:right}}.tot{{width:300px;margin-left:auto;border:1px solid #cbd5e1}}\
.grand{{background:#0f172a;color:#fff;font-weight:700;font-size:14px}}</style></head><body>",
        if en { "en" } else { "tr" },
        tr("Teklif", "Quote"),
        p.code
    );
    let _ = write!(h, "<div class='hdr'><div><h2 style='margin:0'>{}</h2><div>{}</div><div>{}: {} | {}</div></div>\
<div style='text-align:right'><strong style='color:#92400e'>{} — REV.{}</strong><div>{}: {}</div><div>{}: {}</div></div></div>",
        s.company_name, s.address, tr("Tel", "Phone"), s.phone, s.email,
        tr("TEKLİF", "QUOTATION"), p.revision, tr("Kod", "Code"), p.code, tr("Proje", "Project"), p.title);
    let _ = write!(h, "<p><strong>{}:</strong> {} | <strong>{}:</strong> {} {} | <strong>{}:</strong> {} | <strong>{}:</strong> {:.1} m</p>",
        tr("Müşteri", "Customer"),
        acc.map(|a| a.name.as_str()).unwrap_or(tr("Belirtilmedi", "Not Specified")),
        tr("Parça", "Parts"),
        c.total_parts_count,
        tr("adet", "pcs"),
        tr("Plaka", "Sheets"),
        c.total_sheets,
        tr("Bant", "Edge Band"),
        c.total_edge_band_meters);
    let _ = write!(h, "<table><thead><tr><th>#</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        tr("Modül", "Module"), tr("Ölçü (mm)", "Dimensions (mm)"), tr("Detay", "Details"));
    for (i, m) in p.design.cabinets.iter().enumerate() {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td><td>{:.0}×{:.0}×{:.0}</td><td>{} {} / {} {} / {} {}</td></tr>",
            i + 1, m.name, m.width, m.height, m.depth,
            m.door_count, tr("Kapak", "Doors"),
            m.drawer_count, tr("Çekmece", "Drawers"),
            m.shelf_count, tr("Raf", "Shelves"));
    }
    let _ = write!(h, "</tbody></table><table><thead><tr><th>{}</th><th class='r'>{}</th></tr></thead><tbody>",
        tr("Kalem", "Item"), tr("Tutar", "Amount"));
    if en {
        let _ = write!(h, "<tr><td>Sheet Materials ({} sheets, yield {:.1}%)</td><td class='r'>{:.2} {}</td></tr>", c.total_sheets, b.nesting.avg_utilization_pct, c.sheets_cost, cur);
        if c.custom_solid_cost > 0.0 { let _ = write!(h, "<tr><td>Solid Wood / Custom Panels</td><td class='r'>{:.2} {}</td></tr>", c.custom_solid_cost, cur); }
        if c.countertop_cost > 0.0 { let _ = write!(h, "<tr><td>Countertop & Backsplash ({:.2} m)</td><td class='r'>{:.2} {}</td></tr>", c.countertop_meters, c.countertop_cost, cur); }
        let _ = write!(h, "<tr><td>PVC Edge Banding ({:.1} m)</td><td class='r'>{:.2} {}</td></tr>", c.total_edge_band_meters, c.edge_band_cost, cur);
        let _ = write!(h, "<tr><td>Hardware & Fittings</td><td class='r'>{:.2} {}</td></tr>", c.hardware_cost, cur);
        let _ = write!(h, "<tr><td>Workshop Labor</td><td class='r'>{:.2} {}</td></tr>", c.labor_cost, cur);
        let _ = write!(h, "<tr><td>Installation & Delivery</td><td class='r'>{:.2} {}</td></tr>", c.assembly_cost + c.delivery_cost, cur);
        let _ = write!(h, "</tbody></table><table class='tot'><tr><td>Subtotal (Excl. VAT)</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>VAT ({:.0}%)</td><td class='r'>{:.2} {}</td></tr>\
<tr class='grand'><td>GRAND TOTAL</td><td class='r'>{:.2} {}</td></tr></table>\
<p style='background:#fffbeb;border-left:3px solid #f59e0b;padding:8px'><strong>Notes:</strong> {}</p></body></html>",
            c.net_total, cur, c.vat_rate_pct, c.vat_amount, cur, c.grand_total, cur, p.extra_notes);
    } else {
        let _ = write!(h, "<tr><td>Plaka Malzemeler ({} plaka, verim %{:.1})</td><td class='r'>{:.2} {}</td></tr>", c.total_sheets, b.nesting.avg_utilization_pct, c.sheets_cost, cur);
        if c.custom_solid_cost > 0.0 { let _ = write!(h, "<tr><td>Masif / Özel Paneller</td><td class='r'>{:.2} {}</td></tr>", c.custom_solid_cost, cur); }
        if c.countertop_cost > 0.0 { let _ = write!(h, "<tr><td>Tezgah & Alınlık ({:.2} mt)</td><td class='r'>{:.2} {}</td></tr>", c.countertop_meters, c.countertop_cost, cur); }
        let _ = write!(h, "<tr><td>PVC Kenar Bandı ({:.1} m)</td><td class='r'>{:.2} {}</td></tr>", c.total_edge_band_meters, c.edge_band_cost, cur);
        let _ = write!(h, "<tr><td>Hırdavat & Bağlantı</td><td class='r'>{:.2} {}</td></tr>", c.hardware_cost, cur);
        let _ = write!(h, "<tr><td>İşçilik</td><td class='r'>{:.2} {}</td></tr>", c.labor_cost, cur);
        let _ = write!(h, "<tr><td>Montaj + Nakliye</td><td class='r'>{:.2} {}</td></tr>", c.assembly_cost + c.delivery_cost, cur);
        let _ = write!(h, "</tbody></table><table class='tot'><tr><td>Ara Toplam (KDV Hariç)</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>KDV (%{:.0})</td><td class='r'>{:.2} {}</td></tr>\
<tr class='grand'><td>GENEL TOPLAM</td><td class='r'>{:.2} {}</td></tr></table>\
<p style='background:#fffbeb;border-left:3px solid #f59e0b;padding:8px'><strong>Notlar:</strong> {}</p></body></html>",
            c.net_total, cur, c.vat_rate_pct, c.vat_amount, cur, c.grand_total, cur, p.extra_notes);
    }
    h
}

pub fn build_labels_html(p: &ProjectRecord, parts: &[CutPart]) -> String {
    let en = is_en();
    let mut h = format!("<!doctype html><html lang='{}'><head><meta charset='utf-8'><title>{} {}</title>\
<style>*{{box-sizing:border-box;font-family:'Segoe UI',Arial,sans-serif}}.g{{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}}\
.l{{border:1.5px solid #0f172a;border-radius:4px;padding:7px;font-size:11px;page-break-inside:avoid}}\
.row{{display:flex;justify-content:space-between;align-items:center;gap:6px;margin-top:4px}}\
.eb{{width:44px;height:22px;background:#f8fafc;flex-shrink:0;display:flex;align-items:center;justify-content:center;font-size:8px;color:#475569}}</style></head><body><div class='g'>",
        if en { "en" } else { "tr" },
        tr("Etiketler", "Part Labels"),
        p.code);
    for pt in parts {
        let eb = &pt.edge_banding;
        let eb_style = format!(
            "border-top:{};border-bottom:{};border-left:{};border-right:{}",
            edge_css_border(eb.top),
            edge_css_border(eb.bottom),
            edge_css_border(eb.left),
            edge_css_border(eb.right),
        );
        for _ in 0..pt.quantity {
            if en {
                let _ = write!(
                    h,
                    "<div class='l'><strong>{}</strong> <span style='float:right;color:#64748b'>{}</span><br>{} — {}<br><small>{} ({:.0}mm)</small>\
<div class='row'><div><strong>Cut: {:.1}×{:.1}mm</strong><br><small>Drills: {} | Band: T{:.1} B{:.1} L{:.1} R{:.1}</small></div>\
<div class='eb' style='{}'>PVC</div></div></div>",
                    pt.code, p.code, pt.module_name, pt.name, pt.material_name, pt.thickness,
                    pt.cut_length, pt.cut_width, pt.ops.len(),
                    eb.top, eb.bottom, eb.left, eb.right, eb_style
                );
            } else {
                let _ = write!(
                    h,
                    "<div class='l'><strong>{}</strong> <span style='float:right;color:#64748b'>{}</span><br>{} — {}<br><small>{} ({:.0}mm)</small>\
<div class='row'><div><strong>Kesim: {:.1}×{:.1}mm</strong><br><small>Delik: {} | Bant: Ü{:.1} A{:.1} S{:.1} G{:.1}</small></div>\
<div class='eb' style='{}'>PVC</div></div></div>",
                    pt.code, p.code, pt.module_name, pt.name, pt.material_name, pt.thickness,
                    pt.cut_length, pt.cut_width, pt.ops.len(),
                    eb.top, eb.bottom, eb.left, eb.right, eb_style
                );
            }
        }
    }
    h.push_str("</div></body></html>");
    h
}

fn synthesize_materials_for_pack(
    project: &ProjectRecord,
    bundle: &ManufacturingBundle,
) -> Vec<MaterialItem> {
    let mut map: HashMap<String, MaterialItem> = HashMap::new();
    for (id, snap) in &project.design.material_snapshots {
        map.insert(
            id.clone(),
            MaterialItem {
                id: id.clone(),
                code: id.clone(),
                name: snap.name.clone(),
                category: "plaka".to_string(),
                thickness: snap.thickness,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: snap.sale_price,
                sale_price: snap.sale_price,
                stock_qty: 10.0,
                min_stock_qty: 1.0,
                color: snap.color,
                has_grain: snap.has_grain,
            },
        );
    }
    for part in &bundle.parts {
        map.entry(part.material_id.clone()).or_insert_with(|| MaterialItem {
            id: part.material_id.clone(),
            code: part.material_id.clone(),
            name: part.material_name.clone(),
            category: "plaka".to_string(),
            thickness: part.thickness,
            sheet_width: 2100.0,
            sheet_height: 2800.0,
            purchase_price: 0.0,
            sale_price: 0.0,
            stock_qty: 10.0,
            min_stock_qty: 1.0,
            color: [235, 235, 235, 255],
            has_grain: part.grain != GrainDirection::None,
        });
    }
    map.into_values().collect()
}

/// Exports a complete 1-click workshop manufacturing & quoting package into `dir`:
/// - Cutlist CSV
/// - Quote HTML
/// - Labels HTML
/// - All nested sheets' DXF + CNC G-Code (.nc)
/// - Complete printable all-modules technical drawing book (`imalat_resimleri_tum_moduller.html`)
/// - Per-module SVG & DXF technical drawings in `moduller/`
pub fn export_workshop_pack(
    dir: &Path,
    project: &ProjectRecord,
    account: Option<&AccountRecord>,
    bundle: &ManufacturingBundle,
    settings: &WorkshopSettings,
    tools: &[CncTool],
    cnc_settings: &CncSettings,
) -> WorkshopPackSummary {
    let mut summary = WorkshopPackSummary {
        folder: dir.to_path_buf(),
        file_count: 0,
        sheet_count: bundle.nesting.sheets.len(),
        module_drawing_count: 0,
        errors: Vec::new(),
    };

    if let Err(e) = std::fs::create_dir_all(dir) {
        summary.errors.push(if is_en() {
            format!("Failed to create folder: {}", e)
        } else {
            format!("Klasör oluşturulamadı: {}", e)
        });
        return summary;
    }

    let prefix = sanitize_filename_part(&project.code, "proje");

    let mut write_file = |rel_path: &Path, content: String| {
        let path = dir.join(rel_path);
        match std::fs::write(&path, content) {
            Ok(()) => summary.file_count += 1,
            Err(e) => summary
                .errors
                .push(format!("{}: {}", rel_path.display(), e)),
        }
    };

    // 1. Cutlist CSV
    write_file(
        Path::new(&format!("{}_kesim_listesi.csv", prefix)),
        export_cutlist_csv(&bundle.parts),
    );

    // 2. Quote HTML
    write_file(
        Path::new(&format!("{}_Rev{}_teklif.html", prefix, project.revision)),
        build_quote_html(project, account, bundle, settings),
    );

    // 3. Labels HTML
    write_file(
        Path::new(&format!("{}_etiketler.html", prefix)),
        build_labels_html(project, &bundle.parts),
    );

    // 4. All nested sheets' DXF & G-Code
    for sh in &bundle.nesting.sheets {
        let mat_slug = sanitize_filename_part(&sh.material_name, "plaka");
        let base = format!(
            "{}_plaka_{:02}_{}_{:.0}mm",
            prefix, sh.sheet_index, mat_slug, sh.thickness
        );
        write_file(Path::new(&format!("{}.dxf", base)), export_sheet_dxf(sh));
        let (gcode, _, _) = export_sheet_gcode(sh, tools, cnc_settings);
        write_file(Path::new(&format!("{}.nc", base)), gcode);
    }

    // 5. Complete Printable All-Modules Engineering Drawings Book + Per-Module SVG & DXF
    let mats = synthesize_materials_for_pack(project, bundle);
    let customer_name = account.map(|a| a.name.as_str()).unwrap_or(tr("Belirtilmedi", "Not Specified"));
    let proj_label = format!("{} — {}", project.code, project.title);

    write_file(
        Path::new("imalat_resimleri_tum_moduller.html"),
        export_all_module_drawings_html(&project.design, &mats, &proj_label, customer_name),
    );

    let mod_dir = dir.join("moduller");
    if let Err(e) = std::fs::create_dir_all(&mod_dir) {
        summary.errors.push(if is_en() {
            format!("Failed to create moduller folder: {}", e)
        } else {
            format!("moduller klasörü oluşturulamadı: {}", e)
        });
    } else {
        for (idx, cab) in project.design.cabinets.iter().enumerate() {
            let spec = build_module_drawing_spec(
                cab,
                idx,
                &project.design,
                &mats,
                &proj_label,
                customer_name,
            );
            let safe_name = sanitize_filename_part(&cab.name, "modul");
            let base = format!("{}_{}", spec.module_code, safe_name);
            let svg_rel = PathBuf::from("moduller").join(format!("{}.svg", base));
            let dxf_rel = PathBuf::from("moduller").join(format!("{}.dxf", base));
            write_file(&svg_rel, export_module_drawing_svg(&spec, false, true));
            write_file(&dxf_rel, export_module_drawing_dxf(&spec));
            summary.module_drawing_count += 1;
        }
    }

    summary
}

pub fn export_html_to_pdf(html: &str, out_pdf: &Path) -> bool {
    let tmp = std::env::temp_dir().join("atolyecad_rust_report.html");
    if std::fs::write(&tmp, html).is_err() { return false; }
    for edge in [
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ] {
        if Path::new(edge).exists() {
            let arg_pdf = format!("--print-to-pdf={}", out_pdf.display());
            let status = Command::new(edge)
                .args(["--headless", "--disable-gpu", "--no-pdf-header-footer", &arg_pdf])
                .arg(&tmp)
                .status();
            if status.map(|s| s.success()).unwrap_or(false) && out_pdf.exists() {
                let _ = std::fs::remove_file(&tmp);
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cost_engine::build_manufacturing_bundle;
    use crate::db::database::AppDatabase;

    #[test]
    fn test_export_workshop_pack_writes_all_files() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_pack_db_{}.sqlite", gen_id("db")));
        let tmp_dir = std::env::temp_dir().join(format!("atolye_pack_out_{}", gen_id("dir")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = &db.projects[0];
        let acc = db.accounts.iter().find(|a| a.id == prj.account_id);
        let bundle = build_manufacturing_bundle(
            prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );
        let cnc_cfg = CncSettings::default();
        let summary = export_workshop_pack(
            &tmp_dir,
            prj,
            acc,
            &bundle,
            &db.settings,
            &db.tools,
            &cnc_cfg,
        );

        assert!(summary.errors.is_empty(), "Workshop pack errors: {:?}", summary.errors);
        assert_eq!(summary.sheet_count, bundle.nesting.sheets.len());
        let cab_cnt = prj.design.cabinets.len();
        assert_eq!(summary.module_drawing_count, cab_cnt);
        assert_eq!(
            summary.file_count,
            3 + bundle.nesting.sheets.len() * 2 + 1 + cab_cnt * 2
        );

        let entries: Vec<String> = std::fs::read_dir(&tmp_dir)
            .unwrap()
            .filter_map(|e| e.ok().and_then(|x| x.file_name().into_string().ok()))
            .collect();
        assert!(entries.iter().any(|n| n.ends_with("_kesim_listesi.csv")));
        assert!(entries.iter().any(|n| n.ends_with("_teklif.html")));
        assert!(entries.iter().any(|n| n.ends_with("_etiketler.html")));
        assert!(entries.iter().any(|n| n == "imalat_resimleri_tum_moduller.html"));
        assert_eq!(entries.iter().filter(|n| n.ends_with(".dxf")).count(), summary.sheet_count);
        assert_eq!(entries.iter().filter(|n| n.ends_with(".nc")).count(), summary.sheet_count);

        let mod_entries: Vec<String> = std::fs::read_dir(tmp_dir.join("moduller"))
            .unwrap()
            .filter_map(|e| e.ok().and_then(|x| x.file_name().into_string().ok()))
            .collect();
        assert_eq!(mod_entries.iter().filter(|n| n.ends_with(".svg")).count(), cab_cnt);
        assert_eq!(mod_entries.iter().filter(|n| n.ends_with(".dxf")).count(), cab_cnt);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::remove_file(&tmp_db);
    }
}
