use super::cabinet_engine::generate_cabinet_parts;
use super::cam_export::{
    export_cutlist_csv, export_sheet_dxf, export_sheet_gcode, export_sheet_industrial_program,
};
#[allow(unused_imports)]
pub use super::community_library::import_material_swatch_png;
use super::i18n::{is_en, tr};
use super::module_drawing::{
    build_module_drawing_spec, export_all_module_drawings_html, export_module_drawing_dxf,
    export_module_drawing_svg, export_roughin_html,
};
use super::types::*;
use super::vector_pdf::{export_module_drawings_pdf, export_quote_pdf, export_roughin_pdf};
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

fn esc_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

// ============================================================
// Pure-Rust Inline SVG Code-128B Barcode & 21x21 QR Matrix
// ============================================================

/// Standard ISO/IEC 15417 Code-128 bar/space width patterns (indices 0..=106).
const CODE128_PATTERNS: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213",
    "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132",
    "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211",
    "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313",
    "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331",
    "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111",
    "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214",
    "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111",
    "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141",
    "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];

/// Renders a real, scannable ISO/IEC 15417 Code-128B barcode as an inline `<svg>`.
pub fn render_code128b_svg(data: &str) -> String {
    let clean: String = data
        .chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'C',
            'ğ' | 'Ğ' => 'G',
            'ı' | 'İ' => 'I',
            'ö' | 'Ö' => 'O',
            'ş' | 'Ş' => 'S',
            'ü' | 'Ü' => 'U',
            x if (32..=126).contains(&(x as u32)) => x,
            _ => '-',
        })
        .take(28)
        .collect();
    let payload = if clean.is_empty() { "PART" } else { clean.as_str() };

    let mut codes: Vec<usize> = Vec::with_capacity(payload.len() + 3);
    codes.push(104); // Start Code B
    let mut checksum: usize = 104;
    for (i, b) in payload.bytes().enumerate() {
        let val = (b.saturating_sub(32) as usize).min(94);
        codes.push(val);
        checksum += val * (i + 1);
    }
    codes.push(checksum % 103);
    codes.push(106); // Stop pattern

    let quiet = 8usize;
    let mut cursor = quiet;
    let mut rects = String::with_capacity(payload.len() * 96);
    for code in codes {
        let pat = CODE128_PATTERNS[code];
        for (idx, ch) in pat.bytes().enumerate() {
            let w = (ch - b'0') as usize;
            if idx % 2 == 0 {
                let _ = write!(
                    rects,
                    "<rect x=\"{}\" y=\"0\" width=\"{}\" height=\"24\" fill=\"#0f172a\"/>",
                    cursor, w
                );
            }
            cursor += w;
        }
    }
    let total_w = cursor + quiet;
    format!(
        "<svg class=\"bc\" viewBox=\"0 0 {} 24\" preserveAspectRatio=\"none\" xmlns=\"http://www.w3.org/2000/svg\" aria-label=\"{}\">{}</svg>",
        total_w,
        esc_html(payload),
        rects
    )
}

/// Renders a deterministic 21×21 QR-style matrix (Version-1 finder patterns + timing + hash-encoded data payload) as inline `<svg>`.
pub fn render_qr_matrix_svg(payload: &str) -> String {
    const N: usize = 21;
    let mut grid = [[false; N]; N];
    let mut fixed = [[false; N]; N];

    // 7x7 Finder patterns + 1-module white separator at TL, TR, BL
    for &(fx, fy) in &[(0usize, 0usize), (N - 7, 0usize), (0usize, N - 7)] {
        for dy in 0..7 {
            for dx in 0..7 {
                let border = dx == 0 || dx == 6 || dy == 0 || dy == 6;
                let core = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                grid[fy + dy][fx + dx] = border || core;
                fixed[fy + dy][fx + dx] = true;
            }
        }
        // Mark 1-cell quiet separators around finder
        for dy in fx.saturating_sub(0)..=fx.saturating_add(7) {
            let _ = dy;
        }
    }
    for i in 0..8 {
        if i < N {
            fixed[7][i] = true;
            fixed[i][7] = true;
            fixed[7][N - 1 - i] = true;
            fixed[i][N - 8] = true;
            fixed[N - 8][i] = true;
            fixed[N - 1 - i][7] = true;
        }
    }
    // Timing patterns (row 6 & col 6)
    for i in 8..(N - 8) {
        let dark = i % 2 == 0;
        grid[6][i] = dark;
        fixed[6][i] = true;
        grid[i][6] = dark;
        fixed[i][6] = true;
    }
    // Dark alignment module at (8, 13)
    grid[13][8] = true;
    fixed[13][8] = true;

    // Deterministic FNV-1a + Xorshift bitstream seeded by payload bytes
    let mut state: u64 = 0xcbf29ce484222325;
    for b in payload.as_bytes() {
        state ^= *b as u64;
        state = state.wrapping_mul(0x100000001b3);
    }
    let bytes = payload.as_bytes();
    let mut bit_idx = 0usize;
    for y in 0..N {
        for x in 0..N {
            if fixed[y][x] {
                continue;
            }
            let src_bit = if !bytes.is_empty() && bit_idx < bytes.len() * 8 {
                let b = bytes[bit_idx / 8];
                ((b >> (bit_idx % 8)) & 1) == 1
            } else {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state & 1) == 1
            };
            // Standard QR Mask 0 checkerboard XOR for visual balance
            let mask = (x + y) % 2 == 0;
            grid[y][x] = src_bit ^ mask;
            bit_idx += 1;
        }
    }

    let mut rects = String::with_capacity(2048);
    for (y, row) in grid.iter().enumerate() {
        for (x, &cell) in row.iter().enumerate() {
            if cell {
                let _ = write!(
                    rects,
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\" fill=\"#0f172a\"/>",
                    x + 2,
                    y + 2
                );
            }
        }
    }
    format!(
        "<svg class=\"qr\" viewBox=\"0 0 25 25\" xmlns=\"http://www.w3.org/2000/svg\" aria-label=\"QR {}\">\
<rect width=\"25\" height=\"25\" fill=\"#ffffff\"/>{}</svg>",
        esc_html(payload),
        rects
    )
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

/// Builds printable thermal sticker labels (`100×50mm` grid) with pure-Rust inline `<svg>`
/// Code-128B barcodes, deterministic 21×21 QR matrices, 4-edge PVC arrows, cut dims, and CNC filenames.
pub fn build_labels_html(p: &ProjectRecord, parts: &[CutPart]) -> String {
    let en = is_en();
    let proj_slug = sanitize_filename_part(&p.code, "prj");
    let mut h = format!(
        "<!doctype html><html lang='{}'><head><meta charset='utf-8'><title>{} {}</title>\
<style>\
@page{{size:A4;margin:6mm}}\
*{{box-sizing:border-box;font-family:'Segoe UI',Arial,sans-serif}}\
body{{margin:0;padding:4mm;background:#fff;color:#0f172a}}\
.g{{display:grid;grid-template-columns:repeat(2,100mm);gap:3.5mm}}\
.l{{width:100mm;height:50mm;border:1.5px solid #0f172a;border-radius:3px;padding:2.5mm 3mm;font-size:9.5px;display:flex;flex-direction:column;justify-content:space-between;page-break-inside:avoid;overflow:hidden}}\
.top{{display:flex;justify-content:space-between;align-items:baseline;border-bottom:1px solid #cbd5e1;padding-bottom:1.5px}}\
.code{{font-size:11px;font-weight:800;color:#0f172a}}.prj{{font-size:8.5px;color:#475569;font-weight:600}}\
.mid{{display:flex;justify-content:space-between;align-items:center;gap:4px}}\
.info{{flex:1;min-width:0}}.dim{{font-size:11.5px;font-weight:800;color:#0369a1;margin:1px 0}}\
.meta{{font-size:8.2px;color:#334155;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}\
.eb-wrap{{display:flex;flex-direction:column;align-items:center;font-size:7.5px;color:#475569;line-height:1.1}}\
.eb-mid{{display:flex;align-items:center;gap:2px}}\
.eb{{width:38px;height:18px;background:#f8fafc;display:flex;align-items:center;justify-content:center;font-size:7px;font-weight:700;color:#334155}}\
.qr{{width:17mm;height:17mm;border:0.5px solid #e2e8f0;flex-shrink:0}}\
.bot{{border-top:1px dashed #cbd5e1;padding-top:1.5px;text-align:center}}\
.bc{{width:100%;height:7.5mm;display:block}}\
.bc-txt{{font-family:Consolas,monospace;font-size:7.2px;color:#334155;letter-spacing:0.6px}}\
</style></head><body><div class='g'>",
        if en { "en" } else { "tr" },
        tr("Etiketler", "Part Labels"),
        esc_html(&p.code)
    );

    for pt in parts {
        let eb = &pt.edge_banding;
        let eb_style = format!(
            "border-top:{};border-bottom:{};border-left:{};border-right:{}",
            edge_css_border(eb.top),
            edge_css_border(eb.bottom),
            edge_css_border(eb.left),
            edge_css_border(eb.right),
        );
        let arrow_t = if eb.top > 0.0 { format!("↑{:.1}", eb.top) } else { "·".to_string() };
        let arrow_b = if eb.bottom > 0.0 { format!("↓{:.1}", eb.bottom) } else { "·".to_string() };
        let arrow_l = if eb.left > 0.0 { format!("←{:.1}", eb.left) } else { "·".to_string() };
        let arrow_r = if eb.right > 0.0 { format!("→{:.1}", eb.right) } else { "·".to_string() };
        let part_slug = sanitize_filename_part(&pt.code, "P1");
        let cnc_file = format!("{}_{}.nc", proj_slug, part_slug);

        for qi in 0..pt.quantity {
            let serial_code = if pt.quantity > 1 {
                format!("{}-{}", pt.code, qi + 1)
            } else {
                pt.code.clone()
            };
            let bc_val = format!("{}-{}", p.code, serial_code);
            let qr_payload = format!(
                "{}|{}|{}|{:.1}x{:.1}x{:.0}|{}",
                p.code, serial_code, pt.module_name, pt.cut_length, pt.cut_width, pt.thickness, cnc_file
            );
            let bc_svg = render_code128b_svg(&bc_val);
            let qr_svg = render_qr_matrix_svg(&qr_payload);
            let _ = write!(
                h,
                "<div class='l'>\
<div class='top'><span class='code'>{}</span><span class='prj'>{} · {}</span></div>\
<div class='mid'>\
<div class='info'>\
<div class='meta'><strong>{}</strong> — {}</div>\
<div class='dim'>{}: {:.1}×{:.1}×{:.0} mm</div>\
<div class='meta'>{} | {}: {} | CNC: {}</div>\
</div>\
<div class='eb-wrap'><span>{}</span><div class='eb-mid'><span>{}</span><div class='eb' style='{}'>PVC</div><span>{}</span></div><span>{}</span></div>\
{}\
</div>\
<div class='bot'>{}<div class='bc-txt'>{}</div></div>\
</div>",
                esc_html(&serial_code),
                esc_html(&p.code),
                esc_html(&pt.module_name),
                esc_html(&pt.module_name),
                esc_html(&pt.name),
                tr("Kesim", "Cut"),
                pt.cut_length,
                pt.cut_width,
                pt.thickness,
                esc_html(&pt.material_name),
                tr("Delik", "Drills"),
                pt.ops.len(),
                esc_html(&cnc_file),
                arrow_t,
                arrow_l,
                eb_style,
                arrow_r,
                arrow_b,
                qr_svg,
                bc_svg,
                esc_html(&bc_val)
            );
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
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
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
            currency: String::new(),
            texture_path: String::new(),
            tile_scale_mm: 600.0,
            gloss_level: 0.25,
            matched_edge_band_id: String::new(),
        });
    }
    map.into_values().collect()
}

/// Exports a complete 1-click workshop manufacturing & quoting package into `dir`:
/// - Cutlist CSV
/// - Quote HTML & Pure-Rust Native PDF (`teklif.pdf`)
/// - QR/Barcode Thermal Labels HTML
/// - All nested sheets' DXF + CNC G-Code (`.nc`) + Industrial CNC (`.mpr`/`.cix`/`.xxl`/`.tcn` when `post_processor >= 2`)
/// - Printable all-modules technical drawing book (`imalat_resimleri_tum_moduller.html`) + Native PDF (`imalat_paftalari.pdf`)
/// - Contractor Site Rough-In Sheet (`tesisat_on_hazirlik.html` & `tesisat_on_hazirlik.pdf`)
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

    let mut write_bytes = |rel_path: &Path, bytes: Vec<u8>| {
        let path = dir.join(rel_path);
        match std::fs::write(&path, bytes) {
            Ok(()) => summary.file_count += 1,
            Err(e) => summary
                .errors
                .push(format!("{}: {}", rel_path.display(), e)),
        }
    };

    // 1. Cutlist CSV
    write_bytes(
        Path::new(&format!("{}_kesim_listesi.csv", prefix)),
        export_cutlist_csv(&bundle.parts).into_bytes(),
    );

    // 2. Quote HTML + Native Pure-Rust PDF
    write_bytes(
        Path::new(&format!("{}_Rev{}_teklif.html", prefix, project.revision)),
        build_quote_html(project, account, bundle, settings).into_bytes(),
    );
    write_bytes(
        Path::new("teklif.pdf"),
        export_quote_pdf(project, bundle, settings),
    );

    // 3. QR & Code-128 Barcode Part Labels HTML
    write_bytes(
        Path::new(&format!("{}_etiketler.html", prefix)),
        build_labels_html(project, &bundle.parts).into_bytes(),
    );

    // 4. All nested sheets' DXF, G-Code (.nc), and optional Industrial CNC (.mpr/.cix/.xxl/.tcn)
    for sh in &bundle.nesting.sheets {
        let mat_slug = sanitize_filename_part(&sh.material_name, "plaka");
        let base = format!(
            "{}_plaka_{:02}_{}_{:.0}mm",
            prefix, sh.sheet_index, mat_slug, sh.thickness
        );
        write_bytes(Path::new(&format!("{}.dxf", base)), export_sheet_dxf(sh).into_bytes());
        let (gcode, _, _) = export_sheet_gcode(sh, tools, cnc_settings);
        write_bytes(Path::new(&format!("{}.nc", base)), gcode.into_bytes());
        if cnc_settings.post_processor >= 2 {
            let (ind_prog, ext) =
                export_sheet_industrial_program(sh, cnc_settings.post_processor as usize);
            write_bytes(Path::new(&format!("{}{}", base, ext)), ind_prog.into_bytes());
        }
    }

    // 5. All-Modules Engineering Drawings (HTML + Pure-Rust PDF) + Rough-In Blueprint (HTML + PDF) + Per-Module SVG & DXF
    let mats = synthesize_materials_for_pack(project, bundle);
    let customer_name = account.map(|a| a.name.as_str()).unwrap_or(tr("Belirtilmedi", "Not Specified"));
    let proj_label = format!("{} — {}", project.code, project.title);

    write_bytes(
        Path::new("imalat_resimleri_tum_moduller.html"),
        export_all_module_drawings_html(&project.design, &mats, &proj_label, customer_name).into_bytes(),
    );
    write_bytes(
        Path::new("imalat_paftalari.pdf"),
        export_module_drawings_pdf(&project.design, &mats, &proj_label, customer_name),
    );
    write_bytes(
        Path::new("tesisat_on_hazirlik.html"),
        export_roughin_html(&project.design, &proj_label, customer_name).into_bytes(),
    );
    write_bytes(
        Path::new("tesisat_on_hazirlik.pdf"),
        export_roughin_pdf(&project.design, &proj_label, customer_name),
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
            write_bytes(&svg_rel, export_module_drawing_svg(&spec, false, true).into_bytes());
            write_bytes(&dxf_rel, export_module_drawing_dxf(&spec).into_bytes());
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

/// Compares two quote revisions and returns a structured `RevisionDiffReport`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn diff_revisions(a: &QuoteRevision, b: &QuoteRevision) -> RevisionDiffReport {
    let rev_a_label = format!("Rev.{} ({})", a.revision_number, a.created_at);
    let rev_b_label = format!("Rev.{} ({})", b.revision_number, b.created_at);
    let price_delta = ((b.grand_total - a.grand_total) * 100.0).round() / 100.0;

    let mut details = Vec::new();
    let rev_step = b.revision_number - a.revision_number;
    details.push(if is_en() {
        format!(
            "Revision step: {} -> {} ({:+} revision(s))",
            a.revision_number, b.revision_number, rev_step
        )
    } else {
        format!(
            "Revizyon adımı: {} -> {} ({:+} revizyon)",
            a.revision_number, b.revision_number, rev_step
        )
    });

    let pct_str = if a.grand_total.abs() > 0.01 {
        format!("{:+.1}%", (price_delta / a.grand_total) * 100.0)
    } else {
        "N/A".to_string()
    };
    details.push(if is_en() {
        format!(
            "Grand total change: {:.2} -> {:.2} ({:+.2}, {})",
            a.grand_total, b.grand_total, price_delta, pct_str
        )
    } else {
        format!(
            "Genel toplam farkı: {:.2} -> {:.2} ({:+.2}, {})",
            a.grand_total, b.grand_total, price_delta, pct_str
        )
    });

    if a.created_at != b.created_at {
        details.push(if is_en() {
            format!("Date: {} -> {}", a.created_at, b.created_at)
        } else {
            format!("Tarih: {} -> {}", a.created_at, b.created_at)
        });
    }

    let added_count = usize::from(price_delta > 0.01) + usize::from(b.revision_number > a.revision_number);
    let removed_count = usize::from(price_delta < -0.01);

    RevisionDiffReport {
        rev_a_label,
        rev_b_label,
        added_count,
        removed_count,
        price_delta,
        details,
    }
}

/// Evaluates required sheet materials and hardware from `bundle` against warehouse stock,
/// producing `ReorderAlert` entries for any item with insufficient stock or falling below min stock.
#[cfg_attr(not(test), allow(dead_code))]
pub fn compute_low_stock_alerts(
    bundle: &ManufacturingBundle,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> Vec<ReorderAlert> {
    let mut alerts = Vec::new();
    let sheet_unit = tr("plaka", "sheets").to_string();

    for su in &bundle.sheet_usage {
        let req = su.sheets as f32;
        if req <= 0.0 {
            continue;
        }
        if let Some(m) = mats.iter().find(|x| x.id == su.material_id) {
            if req > m.stock_qty {
                let deficit = ((req - m.stock_qty) * 100.0).round() / 100.0;
                alerts.push(ReorderAlert {
                    item_id: m.id.clone(),
                    item_name: m.name.clone(),
                    required_qty: req,
                    stock_qty: m.stock_qty,
                    deficit_qty: deficit,
                    unit: sheet_unit.clone(),
                });
            } else if m.stock_qty - req < m.min_stock_qty {
                let deficit = ((m.min_stock_qty - (m.stock_qty - req)) * 100.0).round() / 100.0;
                alerts.push(ReorderAlert {
                    item_id: m.id.clone(),
                    item_name: m.name.clone(),
                    required_qty: req,
                    stock_qty: m.stock_qty,
                    deficit_qty: deficit,
                    unit: sheet_unit.clone(),
                });
            }
        }
    }

    for hr in &bundle.hardware {
        let req = hr.quantity;
        if req <= 0.0 {
            continue;
        }
        if let Some(h) = hw.iter().find(|x| x.id == hr.hardware_id) {
            if req > h.stock_qty {
                let deficit = ((req - h.stock_qty) * 100.0).round() / 100.0;
                alerts.push(ReorderAlert {
                    item_id: h.id.clone(),
                    item_name: h.name.clone(),
                    required_qty: req,
                    stock_qty: h.stock_qty,
                    deficit_qty: deficit,
                    unit: h.unit.clone(),
                });
            } else if h.stock_qty - req < h.min_stock_qty {
                let deficit = ((h.min_stock_qty - (h.stock_qty - req)) * 100.0).round() / 100.0;
                alerts.push(ReorderAlert {
                    item_id: h.id.clone(),
                    item_name: h.name.clone(),
                    required_qty: req,
                    stock_qty: h.stock_qty,
                    deficit_qty: deficit,
                    unit: h.unit.clone(),
                });
            }
        }
    }

    alerts.sort_by(|a, b| {
        b.deficit_qty
            .total_cmp(&a.deficit_qty)
            .then_with(|| a.item_id.cmp(&b.item_id))
    });
    alerts
}

/// Builds a standalone offline mobile-responsive Installer Field Pack HTML with:
/// - Recommended module installation sequence
/// - Site MEP rough-in verification checklist
/// - Aggregated site hardware summary
/// - Interactive `localStorage`-persisted checkboxes and live progress meter
#[cfg_attr(not(test), allow(dead_code))]
pub fn build_installer_field_pack_html(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
) -> String {
    let en = is_en();
    let storage_key = format!("furnicad_field_pack_{}", sanitize_filename_part(&project.id, "prj"));

    // Sort cabinets in logical site installation order: Tall/Corner -> Base -> Wall/Upper -> Island/Other
    let mut ordered_cabs: Vec<(usize, &CabinetModule)> =
        project.design.cabinets.iter().enumerate().collect();
    ordered_cabs.sort_by(|(_, a), (_, b)| {
        let rank = |c: &CabinetModule| -> u8 {
            if c.category.is_l_corner() {
                0
            } else if c.height >= 1600.0 {
                1
            } else if c.category.is_base_countertop() && c.category != CabinetCategory::Island {
                2
            } else if c.category.is_wall_hung() {
                3
            } else {
                4
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.x.total_cmp(&b.x))
            .then_with(|| a.z.total_cmp(&b.z))
    });

    // Aggregate hardware counts across all cabinets
    let mut hw_totals: HashMap<String, (String, String, f32)> = HashMap::new();
    for (idx, cab) in project.design.cabinets.iter().enumerate() {
        let (_parts, hreqs, _boxes, _notches) =
            generate_cabinet_parts(cab, mats, hw, idx, Some(&project.design));
        for req in hreqs {
            hw_totals
                .entry(req.hardware_id)
                .and_modify(|e| e.2 += req.quantity)
                .or_insert((req.name, req.unit, req.quantity));
        }
    }
    let mut hw_list: Vec<(String, String, f32)> = hw_totals.into_values().collect();
    hw_list.sort_by(|a, b| a.0.cmp(&b.0));

    let mut h = String::with_capacity(12288);
    let _ = write!(
        h,
        "<!doctype html><html lang='{}'><head><meta charset='utf-8'>\
<meta name='viewport' content='width=device-width,initial-scale=1'>\
<title>{} — {}</title>\
<style>\
*{{box-sizing:border-box;font-family:-apple-system,'Segoe UI',Roboto,sans-serif}}\
body{{margin:0;padding:12px;background:#f1f5f9;color:#0f172a;font-size:14px}}\
.wrap{{max-width:760px;margin:0 auto}}\
.card{{background:#fff;border-radius:10px;padding:14px;margin-bottom:12px;box-shadow:0 1px 3px rgba(15,23,42,.08)}}\
h1{{margin:0 0 4px;font-size:18px}}h2{{margin:0 0 10px;font-size:15px;color:#0369a1;border-bottom:2px solid #e2e8f0;padding-bottom:6px}}\
.meta{{color:#475569;font-size:12px}}\
.prog-bg{{height:10px;background:#e2e8f0;border-radius:99px;overflow:hidden;margin:8px 0}}\
.prog-bar{{height:100%;background:#10b981;width:0%;transition:width .2s}}\
.row{{display:flex;align-items:flex-start;gap:10px;padding:8px 4px;border-bottom:1px solid #f1f5f9}}\
.row:last-child{{border-bottom:none}}\
.row input[type=checkbox]{{width:20px;height:20px;margin-top:2px;accent-color:#10b981;flex-shrink:0}}\
.row.done label{{text-decoration:line-through;color:#94a3b8}}\
.badge{{display:inline-block;background:#e0f2fe;color:#0369a1;padding:1px 6px;border-radius:4px;font-size:11px;font-weight:700;margin-right:6px}}\
.btn{{border:none;background:#334155;color:#fff;padding:7px 12px;border-radius:6px;font-size:12px;cursor:pointer}}\
</style></head><body><div class='wrap'>",
        if en { "en" } else { "tr" },
        tr("Montaj Saha Paketi", "Installer Field Pack"),
        esc_html(&project.code)
    );

    let _ = write!(
        h,
        "<div class='card'><h1>{} — {}</h1>\
<div class='meta'>{}: {} | {}: {:.0}×{:.0}×{:.0} mm | REV.{}</div>\
<div class='prog-bg'><div id='pbar' class='prog-bar'></div></div>\
<div style='display:flex;justify-content:space-between;align-items:center'>\
<span id='ptxt' class='meta'>0%</span>\
<button class='btn' onclick='resetChecks()'>{}</button>\
</div></div>",
        esc_html(&project.code),
        esc_html(&project.title),
        tr("Durum", "Status"),
        esc_html(&project.status),
        tr("Oda", "Room"),
        project.design.width,
        project.design.depth,
        project.design.height,
        project.revision,
        tr("Listeyi Sıfırla", "Reset Checklist")
    );

    // Section 1: Module Installation Order
    let _ = write!(
        h,
        "<div class='card'><h2>1. {} ({})</h2>",
        tr("Modül Montaj Sırası", "Module Installation Order"),
        ordered_cabs.len()
    );
    for (step, (_, cab)) in ordered_cabs.iter().enumerate() {
        let cb_id = format!("mod_{}", step + 1);
        let _ = write!(
            h,
            "<div class='row'><input type='checkbox' id='{0}' data-k='{0}'>\
<label for='{0}'><span class='badge'>#{1}</span><strong>{2}</strong><br>\
<span class='meta'>{3:.0}×{4:.0}×{5:.0} mm | X:{6:.0} Y:{7:.0} Z:{8:.0} | Rot:{9:.0}°</span></label></div>",
            cb_id,
            step + 1,
            esc_html(&cab.name),
            cab.width,
            cab.height,
            cab.depth,
            cab.x,
            cab.y,
            cab.z,
            cab.rotation_y
        );
    }
    h.push_str("</div>");

    // Section 2: Rough-In / MEP Utility Points
    let _ = write!(
        h,
        "<div class='card'><h2>2. {} ({})</h2>",
        tr("Tesisat & Açıklık Kontrolleri", "Rough-In & Utility Checkpoints"),
        project.design.fixtures.len()
    );
    if project.design.fixtures.is_empty() {
        let _ = write!(
            h,
            "<p class='meta'>{}</p>",
            tr("Tanımlı duvar tesisatı yok.", "No wall fixtures or rough-in points defined.")
        );
    } else {
        for (i, fx) in project.design.fixtures.iter().enumerate() {
            let cb_id = format!("fix_{}", i + 1);
            let _ = write!(
                h,
                "<div class='row'><input type='checkbox' id='{0}' data-k='{0}'>\
<label for='{0}'><span class='badge'>{1}</span><strong>{2}</strong><br>\
<span class='meta'>{3}: {4:.0}mm | {5}: {6:.0}mm | {7:.0}×{8:.0}×{9:.0} mm</span></label></div>",
                cb_id,
                esc_html(fx.kind.label()),
                esc_html(&fx.name),
                tr("Ofset", "Offset"),
                fx.offset_mm,
                tr("Kot", "Elevation"),
                fx.elevation_mm,
                fx.width_mm,
                fx.height_mm,
                fx.depth_mm
            );
        }
    }
    h.push_str("</div>");

    // Section 3: Hardware Count Summary
    let _ = write!(
        h,
        "<div class='card'><h2>3. {} ({})</h2>",
        tr("Saha Hırdavat Kontrol Listesi", "Hardware Count Summary"),
        hw_list.len()
    );
    for (i, (name, unit, qty)) in hw_list.iter().enumerate() {
        let cb_id = format!("hw_{}", i + 1);
        let _ = write!(
            h,
            "<div class='row'><input type='checkbox' id='{0}' data-k='{0}'>\
<label for='{0}'><strong>{1}</strong> — <span class='badge'>{2:.0} {3}</span></label></div>",
            cb_id,
            esc_html(name),
            qty,
            esc_html(unit)
        );
    }
    h.push_str("</div>");

    let _ = write!(
        h,
        "<script>\
const KEY='{}';\
function loadState(){{try{{return JSON.parse(localStorage.getItem(KEY)||'{{}}')}}catch(e){{return{{}}}}}}\
function saveState(s){{try{{localStorage.setItem(KEY,JSON.stringify(s))}}catch(e){{}}}}\
function updateUI(){{\
const boxes=[...document.querySelectorAll('input[type=checkbox][data-k]')];\
const done=boxes.filter(b=>b.checked).length;\
const pct=boxes.length?Math.round(done*100/boxes.length):100;\
document.getElementById('pbar').style.width=pct+'%';\
document.getElementById('ptxt').textContent=done+'/'+boxes.length+' ('+pct+'%)';\
boxes.forEach(b=>b.closest('.row').classList.toggle('done',b.checked));\
}}\
const st=loadState();\
document.querySelectorAll('input[type=checkbox][data-k]').forEach(b=>{{\
b.checked=!!st[b.dataset.k];\
b.addEventListener('change',()=>{{st[b.dataset.k]=b.checked;saveState(st);updateUI();}});\
}});\
function resetChecks(){{localStorage.removeItem(KEY);document.querySelectorAll('input[type=checkbox][data-k]').forEach(b=>b.checked=false);updateUI();}}\
updateUI();\
</script></div></body></html>",
        storage_key
    );
    h
}

/// Exports a structured UBL-TR 2.1 / accounting connector JSON document for ERP / e-Fatura integration.
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_accounting_ubl_json(
    project: &ProjectRecord,
    cost: &CostBreakdown,
    settings: &WorkshopSettings,
) -> String {
    let mut lines = Vec::new();
    let mut line_no = 1usize;
    let mut push_line = |desc: &str, qty: f32, unit: &str, amount: f32| {
        if amount.abs() < 0.005 {
            return;
        }
        lines.push(serde_json::json!({
            "id": line_no,
            "description": desc,
            "invoiced_quantity": (qty * 100.0).round() / 100.0,
            "unit_code": unit,
            "line_extension_amount": (amount * 100.0).round() / 100.0
        }));
        line_no += 1;
    };

    push_line("Sheet Panel Materials", cost.total_sheets as f32, "C62", cost.sheets_cost);
    push_line("Solid Wood / Custom Panels", 1.0, "C62", cost.custom_solid_cost);
    push_line("Countertop & Backsplash", cost.countertop_meters, "MTR", cost.countertop_cost);
    push_line("PVC Edge Banding", cost.total_edge_band_meters, "MTR", cost.edge_band_cost);
    push_line("Hardware & Fittings", 1.0, "SET", cost.hardware_cost);
    push_line("Imported Appliances / Fixtures", 1.0, "SET", cost.imported_cost);
    push_line("Workshop Production Labor", 1.0, "HUR", cost.labor_cost);
    push_line("Site Installation & Delivery", 1.0, "C62", cost.assembly_cost + cost.delivery_cost);
    push_line("Margin / Commercial Adjustment", 1.0, "C62", cost.profit_amount);

    let doc = serde_json::json!({
        "ubl_version_id": "2.1",
        "customization_id": "TR1.2",
        "profile_id": "TICARIFATURA",
        "invoice_id": format!("INV-{}-R{}", sanitize_filename_part(&project.code, "PRJ"), project.revision),
        "issue_date": today_iso(),
        "invoice_type_code": "SATIS",
        "document_currency_code": settings.currency,
        "accounting_supplier_party": {
            "party_name": settings.company_name,
            "tax_office": settings.tax_office,
            "tax_number": settings.tax_number,
            "phone": settings.phone,
            "email": settings.email,
            "address": settings.address
        },
        "project_reference": {
            "project_id": project.id,
            "project_code": project.code,
            "project_title": project.title,
            "revision": project.revision,
            "account_id": project.account_id
        },
        "invoice_lines": lines,
        "tax_total": {
            "tax_scheme": "KDV",
            "tax_percent": cost.vat_rate_pct,
            "tax_amount": (cost.vat_amount * 100.0).round() / 100.0
        },
        "legal_monetary_total": {
            "line_extension_amount": (cost.net_total * 100.0).round() / 100.0,
            "tax_exclusive_amount": (cost.net_total * 100.0).round() / 100.0,
            "tax_inclusive_amount": (cost.grand_total * 100.0).round() / 100.0,
            "payable_amount": (cost.grand_total * 100.0).round() / 100.0
        }
    });

    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".to_string())
}

/// Builds a bilingual, version-locked customer quote approval & digital sign-off HTML document
/// with deterministic FNV-1a verification seal, QR code, module inventory, locked cost summary,
/// and printable signature blocks.
#[cfg_attr(not(test), allow(dead_code))]
pub fn build_client_approval_package_html(
    project: &ProjectRecord,
    cost: &CostBreakdown,
    log: &ClientApprovalLog,
    settings: &WorkshopSettings,
) -> String {
    let en = is_en();
    let cur = match log.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => match settings.currency.as_str() {
            "USD" => "$",
            "EUR" => "€",
            _ => "₺",
        },
    };
    let qr_payload = format!(
        "{}|REV{}|{}|{:.2}|{}|{}",
        project.code, log.revision_no, log.client_name, log.locked_total, log.currency, log.approval_hash
    );
    let qr_svg = render_qr_matrix_svg(&qr_payload);

    let mut h = String::with_capacity(8192);
    let _ = write!(
        h,
        "<!doctype html><html lang='{}'><head><meta charset='utf-8'><title>{} {} — REV.{}</title>\
<style>\
@page{{size:A4;margin:12mm}}\
*{{box-sizing:border-box;font-family:'Segoe UI',Arial,sans-serif}}\
body{{margin:0;padding:24px;color:#0f172a;background:#fff;font-size:12px;line-height:1.45}}\
.hdr{{display:flex;justify-content:space-between;align-items:flex-start;border-bottom:3px solid #0f766e;padding-bottom:12px;margin-bottom:16px}}\
.badge{{display:inline-block;background:#0f766e;color:#fff;padding:4px 10px;border-radius:4px;font-weight:700;font-size:11px;letter-spacing:0.5px}}\
.seal{{display:flex;align-items:center;gap:14px;background:#f0fdfa;border:1.5px solid #14b8a6;border-radius:6px;padding:12px;margin:14px 0}}\
.seal .qr{{width:68px;height:68px;flex-shrink:0;border:1px solid #99f6e4;border-radius:4px}}\
.hash{{font-family:Consolas,monospace;font-size:13px;font-weight:800;color:#0f766e;letter-spacing:0.8px}}\
table{{width:100%;border-collapse:collapse;margin:10px 0 14px}}\
th{{background:#0f172a;color:#fff;padding:6px 8px;text-align:left;font-size:11px}}\
td{{border-bottom:1px solid #e2e8f0;padding:5px 8px}}\
.r{{text-align:right}}\
.tot{{width:340px;margin-left:auto;border:1.5px solid #cbd5e1}}\
.grand{{background:#0f766e;color:#fff;font-weight:800;font-size:14px}}\
.notes{{background:#fffbeb;border-left:4px solid #f59e0b;padding:10px 12px;margin:14px 0}}\
.sigs{{display:grid;grid-template-columns:1fr 1fr;gap:24px;margin-top:28px}}\
.sig-box{{border:1px solid #cbd5e1;border-radius:6px;padding:14px;min-height:110px;display:flex;flex-direction:column;justify-content:space-between}}\
.sig-line{{border-top:1px dashed #64748b;padding-top:6px;font-size:10.5px;color:#475569}}\
</style></head><body>",
        if en { "en" } else { "tr" },
        tr("Müşteri Onay Paketi", "Client Approval Package"),
        esc_html(&project.code),
        log.revision_no
    );

    let _ = write!(
        h,
        "<div class='hdr'>\
<div><h2 style='margin:0 0 4px'>{}</h2><div>{}</div><div>{}: {} | {}</div><div>{}: {} / {}</div></div>\
<div style='text-align:right'><span class='badge'>{}</span>\
<div style='margin-top:6px'><strong>{}:</strong> {} (REV.{})</div>\
<div><strong>{}:</strong> {}</div>\
<div><strong>{}:</strong> {}</div></div>\
</div>",
        esc_html(&settings.company_name),
        esc_html(&settings.address),
        tr("Tel", "Phone"),
        esc_html(&settings.phone),
        esc_html(&settings.email),
        tr("Vergi D. / No", "Tax Office / ID"),
        esc_html(&settings.tax_office),
        esc_html(&settings.tax_number),
        tr("SÜRÜM KİLİTLİ ONAY PAKETİ", "VERSION-LOCKED APPROVAL PACKAGE"),
        tr("Proje Kodu", "Project Code"),
        esc_html(&project.code),
        log.revision_no,
        tr("Proje Başlığı", "Project Title"),
        esc_html(&project.title),
        tr("Onay Tarihi", "Signed At"),
        esc_html(&log.signed_at)
    );

    let _ = write!(
        h,
        "<div class='seal'>{}<div>\
<div><strong>{}:</strong> {} &nbsp;|&nbsp; <strong>{}:</strong> {:.2} {} ({})</div>\
<div style='margin:4px 0'><strong>{}:</strong> <span class='hash'>{}</span></div>\
<div style='font-size:10.5px;color:#334155'>{}</div>\
</div></div>",
        qr_svg,
        tr("Onaylayan Müşteri", "Approving Client"),
        esc_html(&log.client_name),
        tr("Kilitlenen Toplam", "Locked Total"),
        log.locked_total,
        cur,
        esc_html(&log.currency),
        tr("Dijital Kilit Mührü (FNV-1a)", "Digital Lock Seal (FNV-1a)"),
        esc_html(&log.approval_hash),
        tr(
            "Bu belge, belirtilen revizyon numarası ve toplam tutar için üretim öncesi dijital müşteri onayını belgelemektedir.",
            "This document certifies pre-production client approval locked to the stated revision number and contract total."
        )
    );

    let _ = write!(
        h,
        "<table><thead><tr><th>#</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        tr("Modül", "Module"),
        tr("Ölçüler (G×Y×D mm)", "Dimensions (W×H×D mm)"),
        tr("Donanım / Detay", "Configuration")
    );
    for (i, m) in project.design.cabinets.iter().enumerate() {
        let _ = write!(
            h,
            "<tr><td>{}</td><td>{}</td><td>{:.0}×{:.0}×{:.0}</td><td>{} {} / {} {} / {} {}</td></tr>",
            i + 1,
            esc_html(&m.name),
            m.width,
            m.height,
            m.depth,
            m.door_count,
            tr("Kapak", "Doors"),
            m.drawer_count,
            tr("Çekmece", "Drawers"),
            m.shelf_count,
            tr("Raf", "Shelves")
        );
    }
    h.push_str("</tbody></table>");

    let _ = write!(
        h,
        "<table class='tot'>\
<tr><td>{} ({} {})</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>{} ({:.1} m)</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>{}</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>{}</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>{}</td><td class='r'>{:.2} {}</td></tr>\
<tr><td>{} ({:.0}%)</td><td class='r'>{:.2} {}</td></tr>\
<tr class='grand'><td>{}</td><td class='r'>{:.2} {}</td></tr>\
</table>",
        tr("Plaka Malzemeler", "Sheet Materials"),
        cost.total_sheets,
        tr("plaka", "sheets"),
        cost.sheets_cost,
        cur,
        tr("Kenar Bandı", "Edge Banding"),
        cost.total_edge_band_meters,
        cost.edge_band_cost,
        cur,
        tr("Hırdavat & Bağlantı", "Hardware & Fittings"),
        cost.hardware_cost,
        cur,
        tr("İşçilik + Montaj + Nakliye", "Labor + Assembly + Delivery"),
        cost.labor_cost + cost.assembly_cost + cost.delivery_cost,
        cur,
        tr("Ara Toplam (KDV Hariç)", "Subtotal (Excl. VAT)"),
        cost.net_total,
        cur,
        tr("KDV", "VAT"),
        cost.vat_rate_pct,
        cost.vat_amount,
        cur,
        tr("KİLİTLENEN GENEL TOPLAM", "LOCKED GRAND TOTAL"),
        log.locked_total,
        cur
    );

    if !log.notes.is_empty() || !project.extra_notes.is_empty() {
        let _ = write!(
            h,
            "<div class='notes'><strong>{}:</strong> {} {}</div>",
            tr("Onay Notları & Şartlar", "Approval Notes & Terms"),
            esc_html(&log.notes),
            if !project.extra_notes.is_empty() {
                format!("— {}", esc_html(&project.extra_notes))
            } else {
                String::new()
            }
        );
    }

    let _ = write!(
        h,
        "<div class='sigs'>\
<div class='sig-box'><div><strong>{}</strong><div style='margin-top:4px'>{}</div></div>\
<div class='sig-line'>{}: {} &nbsp;|&nbsp; {}: _______________</div></div>\
<div class='sig-box'><div><strong>{}</strong><div style='margin-top:4px'>{}</div></div>\
<div class='sig-line'>{}: {} &nbsp;|&nbsp; {}: _______________</div></div>\
</div></body></html>",
        tr("MÜŞTERİ ONAYI", "CLIENT APPROVAL"),
        esc_html(&log.client_name),
        tr("Tarih", "Date"),
        esc_html(&log.signed_at),
        tr("İmza", "Signature"),
        tr("ATÖLYE / FİRMA YETKİLİSİ", "WORKSHOP REPRESENTATIVE"),
        esc_html(&settings.company_name),
        tr("Kilit Mührü", "Lock Seal"),
        esc_html(&log.approval_hash),
        tr("İmza", "Signature")
    );

    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cost_engine::build_manufacturing_bundle;
    use crate::db::database::AppDatabase;

    #[test]
    fn test_build_labels_html_contains_inline_svg_barcode_and_qr() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_lbl_db_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = &db.projects[0];
        let bundle = build_manufacturing_bundle(
            prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );
        let html = build_labels_html(prj, &bundle.parts);
        assert!(html.contains("100mm") && html.contains("50mm"), "Labels CSS must use 100x50mm thermal sticker grid");
        assert!(html.contains("<svg class=\"bc\""), "Labels must include inline SVG Code-128B barcode");
        assert!(html.contains("<svg class=\"qr\""), "Labels must include inline SVG 21x21 QR matrix");
        assert!(html.contains("PVC"), "Labels must include 4-edge PVC block");
        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_code128b_and_qr_svg_determinism() {
        let bc1 = render_code128b_svg("PRJ-2026-M1-P1");
        let bc2 = render_code128b_svg("PRJ-2026-M1-P1");
        assert_eq!(bc1, bc2);
        assert!(bc1.starts_with("<svg class=\"bc\"") && bc1.ends_with("</svg>"));
        assert!(bc1.contains("<rect "));

        let qr1 = render_qr_matrix_svg("PRJ-01|M1-P1|720x560");
        let qr2 = render_qr_matrix_svg("PRJ-01|M1-P1|720x560");
        let qr3 = render_qr_matrix_svg("PRJ-01|M2-P4|800x400");
        assert_eq!(qr1, qr2);
        assert_ne!(qr1, qr3);
        assert!(qr1.starts_with("<svg class=\"qr\"") && qr1.ends_with("</svg>"));
    }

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
        let cnc_cfg = CncSettings {
            post_processor: 2, // WoodWOP .mpr
            ..CncSettings::default()
        };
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
        // 3 (csv, quote html, labels html) + 4 (teklif.pdf, imalat_paftalari.pdf, tesisat html+pdf)
        // + 1 (imalat html) + sheets*3 (dxf + nc + mpr) + cab_cnt*2 (svg + dxf)
        assert_eq!(
            summary.file_count,
            8 + bundle.nesting.sheets.len() * 3 + cab_cnt * 2
        );

        let entries: Vec<String> = std::fs::read_dir(&tmp_dir)
            .unwrap()
            .filter_map(|e| e.ok().and_then(|x| x.file_name().into_string().ok()))
            .collect();
        assert!(entries.iter().any(|n| n.ends_with("_kesim_listesi.csv")));
        assert!(entries.iter().any(|n| n.ends_with("_teklif.html")));
        assert!(entries.iter().any(|n| n == "teklif.pdf"));
        assert!(entries.iter().any(|n| n.ends_with("_etiketler.html")));
        assert!(entries.iter().any(|n| n == "imalat_resimleri_tum_moduller.html"));
        assert!(entries.iter().any(|n| n == "imalat_paftalari.pdf"));
        assert!(entries.iter().any(|n| n == "tesisat_on_hazirlik.html"));
        assert!(entries.iter().any(|n| n == "tesisat_on_hazirlik.pdf"));
        assert_eq!(entries.iter().filter(|n| n.ends_with(".dxf")).count(), summary.sheet_count);
        assert_eq!(entries.iter().filter(|n| n.ends_with(".nc")).count(), summary.sheet_count);
        assert_eq!(entries.iter().filter(|n| n.ends_with(".mpr")).count(), summary.sheet_count);

        let pdf_bytes = std::fs::read(tmp_dir.join("teklif.pdf")).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-1.4\n"));

        let mod_entries: Vec<String> = std::fs::read_dir(tmp_dir.join("moduller"))
            .unwrap()
            .filter_map(|e| e.ok().and_then(|x| x.file_name().into_string().ok()))
            .collect();
        assert_eq!(mod_entries.iter().filter(|n| n.ends_with(".svg")).count(), cab_cnt);
        assert_eq!(mod_entries.iter().filter(|n| n.ends_with(".dxf")).count(), cab_cnt);

        let _ = std::fs::remove_dir_all(&tmp_dir);
        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_diff_revisions_and_low_stock_reorder_alerts() {
        let rev_a = QuoteRevision {
            id: "rev_1".into(),
            project_id: "proj_1".into(),
            revision_number: 1,
            grand_total: 42000.0,
            created_at: "2026-12-01".into(),
        };
        let rev_b = QuoteRevision {
            id: "rev_2".into(),
            project_id: "proj_1".into(),
            revision_number: 2,
            grand_total: 48500.0,
            created_at: "2026-12-10".into(),
        };
        let diff = diff_revisions(&rev_a, &rev_b);
        assert!(diff.rev_a_label.contains("Rev.1"));
        assert!(diff.rev_b_label.contains("Rev.2"));
        assert!((diff.price_delta - 6500.0).abs() < 0.01);
        assert!(diff.added_count >= 1);
        assert_eq!(diff.removed_count, 0);
        assert!(diff.details.len() >= 2);

        let tmp_db = std::env::temp_dir().join(format!("atolye_lowstk_{}.sqlite", gen_id("db")));
        let mut db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = db.projects[0].clone();
        let bundle = build_manufacturing_bundle(
            &prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );

        // Force stock shortage on one cataloged material and one cataloged hardware item
        let used_mat_id = bundle
            .sheet_usage
            .iter()
            .find(|su| db.materials.iter().any(|m| m.id == su.material_id))
            .expect("used catalog material")
            .material_id
            .clone();
        let used_hw_id = bundle
            .hardware
            .iter()
            .find(|hr| db.hardware.iter().any(|h| h.id == hr.hardware_id))
            .expect("used catalog hardware")
            .hardware_id
            .clone();
        for m in &mut db.materials {
            if m.id == used_mat_id {
                m.stock_qty = 0.0;
            }
        }
        for h in &mut db.hardware {
            if h.id == used_hw_id {
                h.stock_qty = 0.0;
            }
        }

        let alerts = compute_low_stock_alerts(&bundle, &db.materials, &db.hardware);
        assert!(alerts.iter().any(|a| a.item_id == used_mat_id && a.deficit_qty > 0.0));
        assert!(alerts.iter().any(|a| a.item_id == used_hw_id && a.deficit_qty > 0.0));

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_installer_field_pack_html_and_accounting_ubl_json() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_field_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = &db.projects[0];
        let bundle = build_manufacturing_bundle(
            prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );

        let html = build_installer_field_pack_html(prj, &db.materials, &db.hardware);
        assert!(html.contains("viewport"));
        assert!(html.contains("localStorage"));
        assert!(html.contains("type='checkbox'"));
        assert!(html.contains(&prj.code));
        assert!(html.contains("resetChecks()"));

        let ubl_str = export_accounting_ubl_json(prj, &bundle.cost, &db.settings);
        let ubl: serde_json::Value = serde_json::from_str(&ubl_str).expect("valid UBL JSON");
        assert_eq!(ubl["ubl_version_id"], "2.1");
        assert_eq!(ubl["customization_id"], "TR1.2");
        assert_eq!(ubl["tax_total"]["tax_scheme"], "KDV");
        assert!(ubl["invoice_lines"].as_array().unwrap().len() >= 3);
        let payable = ubl["legal_monetary_total"]["payable_amount"].as_f64().unwrap() as f32;
        assert!((payable - bundle.cost.grand_total).abs() < 0.05);

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_client_approval_package_html() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_apv_html_{}.sqlite", gen_id("db")));
        let mut db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = db.projects[0].clone();
        let bundle = build_manufacturing_bundle(
            &prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );
        let cur = db.settings.currency.clone();
        let log = db.record_client_approval(
            &prj.id,
            prj.revision.max(1) as usize,
            "Zeynep Kaya",
            bundle.cost.grand_total,
            &cur,
            "Kapak rengi ve kulp modeli kesinleştirildi.",
        );
        let html = build_client_approval_package_html(&prj, &bundle.cost, &log, &db.settings);
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains(&prj.code));
        assert!(html.contains("Zeynep Kaya"));
        assert!(html.contains(&log.approval_hash));
        assert!(html.contains("<svg class=\"qr\""));
        assert!(html.contains("REV."));

        let _ = std::fs::remove_file(&tmp_db);
    }
}
