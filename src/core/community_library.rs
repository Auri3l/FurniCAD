#![cfg_attr(not(test), allow(dead_code))]

use super::types::*;
use crate::db::database::AppDatabase;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub const BUILTIN_COMMUNITY_CATALOG_JSON: &str =
    include_str!("../../library/community_catalog.json");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommunityLibraryPack {
    pub id: String,
    pub name: String,
    pub manufacturer: String,
    pub category: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub materials: Vec<MaterialItem>,
    #[serde(default)]
    pub templates: Vec<UserCabinetTemplate>,
    #[serde(default)]
    pub hardware: Vec<HardwareItem>,
}

/// Loads all curated built-in manufacturer & community packs embedded from `library/community_catalog.json`.
pub fn load_builtin_community_packs() -> Vec<CommunityLibraryPack> {
    parse_community_pack_json(BUILTIN_COMMUNITY_CATALOG_JSON).unwrap_or_default()
}

/// Parses a community catalog JSON string containing either a JSON array of packs or a single pack object.
pub fn parse_community_pack_json(json_str: &str) -> Result<Vec<CommunityLibraryPack>, String> {
    let trimmed = json_str.trim();
    if trimmed.is_empty() {
        return Err("Empty community pack JSON".to_string());
    }
    if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<CommunityLibraryPack>>(trimmed)
            .map_err(|e| format!("Invalid community pack list JSON: {}", e))
    } else {
        let single = serde_json::from_str::<CommunityLibraryPack>(trimmed)
            .map_err(|e| format!("Invalid community pack JSON: {}", e))?;
        Ok(vec![single])
    }
}

/// Serializes a single `CommunityLibraryPack` to pretty-printed JSON for sharing/export.
pub fn export_community_pack_json(pack: &CommunityLibraryPack) -> Result<String, String> {
    serde_json::to_string_pretty(pack)
        .map_err(|e| format!("Failed to serialize community pack: {}", e))
}

/// Idempotently installs a community pack's materials, custom cabinet templates, and hardware
/// into `db`. Existing records with matching IDs are preserved untouched.
/// Returns `(materials_added, templates_added)`.
pub fn install_pack_into_db(
    pack: &CommunityLibraryPack,
    db: &mut AppDatabase,
) -> (usize, usize) {
    let mut mats_added = 0usize;
    let mut tpls_added = 0usize;

    for m in &pack.materials {
        if !db.materials.iter().any(|existing| existing.id == m.id) {
            db.upsert_material(m);
            mats_added += 1;
        }
    }

    for t in &pack.templates {
        if !db.user_templates.iter().any(|existing| existing.id == t.id) {
            db.upsert_user_template(t);
            tpls_added += 1;
        }
    }

    for h in &pack.hardware {
        if !db.hardware.iter().any(|existing| existing.id == h.id) {
            db.upsert_hardware(h);
        }
    }

    (mats_added, tpls_added)
}

/// Formats an RGBA color as an uppercase `#RRGGBB` hex string.
pub fn rgb_to_hex(rgba: [u8; 4]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgba[0], rgba[1], rgba[2])
}

/// Imports a custom PNG material swatch (e.g., Egger / Kastamonu / Kronospan decor scan):
/// decodes the PNG using `png 0.18`, computes representative average RGB color & hex code,
/// analyzes luminance variance / directional gradient to detect wood grain (`has_grain`),
/// and returns a ready-to-save `MaterialItem` with `texture_path`, `tile_scale_mm`, and `gloss_level`.
pub fn import_material_swatch_png(
    path: &Path,
    name: &str,
    thickness_mm: f32,
    tile_scale_mm: f32,
    gloss_level: f32,
) -> Result<MaterialItem, String> {
    let file = File::open(path).map_err(|e| format!("PNG file open error: {}", e))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("PNG header decode error: {}", e))?;
    let buf_size = reader
        .output_buffer_size()
        .ok_or_else(|| "PNG buffer size overflow".to_string())?;
    let mut buf = vec![0u8; buf_size];
    let out_info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("PNG frame decode error: {}", e))?;
    let bytes = &buf[..out_info.buffer_size()];
    let w = out_info.width as usize;
    let h = out_info.height as usize;
    if w == 0 || h == 0 {
        return Err("PNG swatch has zero dimensions".to_string());
    }

    let bpp = match out_info.color_type {
        png::ColorType::Rgb => 3usize,
        png::ColorType::Rgba => 4usize,
        png::ColorType::Grayscale => 1usize,
        png::ColorType::GrayscaleAlpha => 2usize,
        other => return Err(format!("Unsupported PNG color type: {:?}", other)),
    };

    let mut sum_r = 0u64;
    let mut sum_g = 0u64;
    let mut sum_b = 0u64;
    let mut count = 0u64;

    // Downsample grid for fast average & wood-grain variance detection
    let step_x = (w / 64).max(1);
    let step_y = (h / 64).max(1);
    let mut lumas: Vec<f32> = Vec::with_capacity((w / step_x + 1) * (h / step_y + 1));

    let sample_rgb = |x: usize, y: usize| -> (u8, u8, u8) {
        let idx = (y * w + x) * bpp;
        match bpp {
            3 | 4 => (bytes[idx], bytes[idx + 1], bytes[idx + 2]),
            1 | 2 => (bytes[idx], bytes[idx], bytes[idx]),
            _ => (200, 200, 200),
        }
    };

    let mut y = 0;
    while y < h {
        let mut x = 0;
        while x < w {
            let (r, g, b) = sample_rgb(x, y);
            sum_r += r as u64;
            sum_g += g as u64;
            sum_b += b as u64;
            count += 1;
            let luma = 0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32;
            lumas.push(luma);
            x += step_x;
        }
        y += step_y;
    }

    if count == 0 {
        return Err("PNG swatch contained no readable pixels".to_string());
    }

    let avg_r = (sum_r / count) as u8;
    let avg_g = (sum_g / count) as u8;
    let avg_b = (sum_b / count) as u8;
    let color = [avg_r, avg_g, avg_b, 255];

    let mean_luma = lumas.iter().sum::<f32>() / lumas.len().max(1) as f32;
    let variance = lumas
        .iter()
        .map(|l| {
            let d = l - mean_luma;
            d * d
        })
        .sum::<f32>()
        / lumas.len().max(1) as f32;
    let std_dev = variance.sqrt();
    let has_grain = std_dev >= 12.0;

    let clean_name = if name.trim().is_empty() {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Custom Swatch")
            .to_string()
    } else {
        name.trim().to_string()
    };
    let hex = rgb_to_hex(color);
    let hex_code = hex.trim_start_matches('#');

    Ok(MaterialItem {
        id: gen_id("mat_swatch"),
        code: format!("SWT-{}", hex_code),
        name: clean_name,
        category: "swatch".to_string(),
        thickness: thickness_mm.clamp(2.0, 60.0),
        sheet_width: 2100.0,
        sheet_height: 2800.0,
        purchase_price: 2150.0,
        sale_price: 2650.0,
        stock_qty: 10.0,
        min_stock_qty: 2.0,
        color,
        has_grain,
        currency: String::new(),
        texture_path: path.to_string_lossy().to_string(),
        tile_scale_mm: tile_scale_mm.clamp(50.0, 3000.0),
        gloss_level: gloss_level.clamp(0.0, 1.0),
        matched_edge_band_id: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufWriter;

    fn write_test_png(path: &Path, w: u32, h: u32, rgb: &[u8]) {
        let file = File::create(path).expect("create test png");
        let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("write png header");
        writer.write_image_data(rgb).expect("write png data");
    }

    #[test]
    fn test_import_material_swatch_png_solid_and_woodgrain() {
        let solid_path = std::env::temp_dir().join(format!("swatch_solid_{}.png", gen_id("png")));
        let grain_path = std::env::temp_dir().join(format!("swatch_grain_{}.png", gen_id("png")));

        // 1. Solid anthracite swatch (#3C4450 -> [60, 68, 80])
        let mut solid_pixels = Vec::with_capacity(16 * 16 * 3);
        for _ in 0..(16 * 16) {
            solid_pixels.extend_from_slice(&[60, 68, 80]);
        }
        write_test_png(&solid_path, 16, 16, &solid_pixels);

        let solid_mat = import_material_swatch_png(&solid_path, "Mat Antrasit Swatch", 18.0, 500.0, 0.12)
            .expect("solid png swatch import must succeed");
        assert_eq!(solid_mat.color, [60, 68, 80, 255]);
        assert_eq!(rgb_to_hex(solid_mat.color), "#3C4450");
        assert_eq!(solid_mat.code, "SWT-3C4450");
        assert!(!solid_mat.has_grain, "solid uniform swatch must not detect grain");
        assert_eq!(solid_mat.texture_path, solid_path.to_string_lossy());
        assert!((solid_mat.tile_scale_mm - 500.0).abs() < 0.01);
        assert!((solid_mat.gloss_level - 0.12).abs() < 0.01);

        // 2. Wood-grain striped oak swatch (alternating light/dark stripes)
        let mut grain_pixels = Vec::with_capacity(32 * 32 * 3);
        for _y in 0..32 {
            for x in 0..32 {
                if (x / 2) % 2 == 0 {
                    grain_pixels.extend_from_slice(&[200, 155, 100]);
                } else {
                    grain_pixels.extend_from_slice(&[130, 88, 48]);
                }
            }
        }
        write_test_png(&grain_path, 32, 32, &grain_pixels);

        let grain_mat = import_material_swatch_png(&grain_path, "Egger Hamilton Oak", 18.0, 650.0, 0.25)
            .expect("woodgrain png swatch import must succeed");
        assert!(grain_mat.has_grain, "high-variance woodgrain swatch must detect has_grain=true");
        assert!(grain_mat.color[0] > 150 && grain_mat.color[0] < 180);
        assert!((grain_mat.thickness - 18.0).abs() < 0.01);

        let _ = std::fs::remove_file(&solid_path);
        let _ = std::fs::remove_file(&grain_path);
    }

    #[test]
    fn test_community_library_load_parse_export_and_idempotent_install() {
        let packs = load_builtin_community_packs();
        assert_eq!(packs.len(), 4, "must ship 4 curated built-in community packs");
        assert!(packs.iter().any(|p| p.manufacturer.contains("Egger")));
        assert!(packs.iter().any(|p| p.manufacturer.contains("Kastamonu")));
        let tpl_pack = packs
            .iter()
            .find(|p| p.category == "templates")
            .expect("curated templates pack");
        assert_eq!(tpl_pack.templates.len(), 4);
        assert!(tpl_pack.templates.iter().any(|t| t.name.contains("Çamaşır")));
        assert!(tpl_pack.templates.iter().any(|t| t.name.contains("Sifon")));
        assert!(tpl_pack.templates.iter().any(|t| t.name.contains("Yarımada")));
        assert!(tpl_pack.templates.iter().any(|t| t.name.contains("Raydolap")));

        // Round-trip export & parse single pack JSON
        let single_json = export_community_pack_json(&packs[0]).expect("export pack json");
        let reparsed = parse_community_pack_json(&single_json).expect("reparse single pack");
        assert_eq!(reparsed.len(), 1);
        assert_eq!(reparsed[0].id, packs[0].id);

        // Install into fresh SQLite DB and verify idempotency
        let tmp_db = std::env::temp_dir().join(format!("atolye_comm_{}.sqlite", gen_id("db")));
        let mut db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");

        let (m1, t1) = install_pack_into_db(&packs[0], &mut db);
        assert_eq!(m1, packs[0].materials.len());
        assert_eq!(t1, 0);

        // Re-installing same pack must be idempotent (0 new additions)
        let (m1_again, t1_again) = install_pack_into_db(&packs[0], &mut db);
        assert_eq!(m1_again, 0);
        assert_eq!(t1_again, 0);

        // Install templates pack
        let (m_tpl, t_tpl) = install_pack_into_db(tpl_pack, &mut db);
        assert_eq!(m_tpl, 0);
        assert_eq!(t_tpl, 4);
        assert_eq!(db.user_templates.len(), 4);

        // Install hardware pack
        let hw_pack = packs.iter().find(|p| p.category == "hardware").expect("hw pack");
        let before_hw = db.hardware.len();
        install_pack_into_db(hw_pack, &mut db);
        assert!(db.hardware.len() > before_hw);

        let _ = std::fs::remove_file(&tmp_db);
    }
}
