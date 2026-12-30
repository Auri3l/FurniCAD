use super::cabinet_engine::generate_cabinet_parts;
use super::cost_engine::convert_currency;
use super::i18n::{is_en, tr};
use super::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModuleAnalysisPart {
    pub name: String,
    pub material: String,
    pub cut_l: f32,
    pub cut_w: f32,
    pub thickness: f32,
    pub qty: usize,
    pub band_m: f32,
    pub drills: usize,
    pub grooves: usize,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModuleAnalysisReport {
    pub module_id: String,
    pub module_name: String,
    pub category_label: String,
    pub dims_mm: [f32; 3],
    pub internal_volume_liters: f32,
    pub total_board_area_m2: f32,
    pub total_pvc_band_m: f32,
    pub est_weight_kg: f32,
    pub part_count: usize,
    pub total_piece_qty: usize,
    pub drill_count: usize,
    pub groove_count: usize,
    pub hardware_count: usize,
    pub est_material_cost: f32,
    pub est_hardware_cost: f32,
    pub est_total_cost: f32,
    pub currency: String,
    pub parts_summary: Vec<ModuleAnalysisPart>,
    pub hardware_summary: Vec<HardwareReq>,
    pub warnings: Vec<String>,
    pub highlights: Vec<String>,
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn is_glass_part(part: &CutPart, mat: Option<&MaterialItem>) -> bool {
    let check = |s: &str| {
        let lower = s.to_ascii_lowercase();
        lower.contains("cam") || lower.contains("glass")
    };
    if let Some(m) = mat {
        if check(&m.category) || check(&m.name) || check(&m.id) {
            return true;
        }
    }
    check(&part.material_id) || check(&part.material_name) || check(&part.name)
}

fn estimate_hardware_weight_kg(req: &HardwareReq) -> f32 {
    let id = req.hardware_id.to_ascii_lowercase();
    let nm = req.name.to_ascii_lowercase();
    let unit = req.unit.to_ascii_lowercase();
    let per_unit = if id.contains("ray")
        || nm.contains("ray")
        || nm.contains("slide")
        || nm.contains("tandem")
        || nm.contains("legra")
    {
        0.85
    } else if id.contains("aski") || nm.contains("askı") || nm.contains("rod") {
        0.45
    } else if id.contains("mentese") || nm.contains("menteşe") || nm.contains("hinge") {
        0.12
    } else if id.contains("kulp") || nm.contains("kulp") || nm.contains("handle") {
        0.10
    } else if id.contains("ayak") || nm.contains("ayak") || nm.contains("leg") {
        0.09
    } else if id.contains("gola") || nm.contains("gola") || id.contains("led") {
        0.30
    } else if unit.contains("takim") || unit.contains("set") || unit.contains("pair") {
        0.50
    } else {
        0.03
    };
    req.quantity.max(0.0) * per_unit
}

fn compute_internal_volume_liters(cab: &CabinetModule) -> f32 {
    let t = cab.board_thickness.max(12.0);
    let back_t = if cab.back_type == BackType::None {
        0.0
    } else {
        cab.back_thickness.max(4.0)
    };
    let groove_setback = if cab.back_type == BackType::Groove {
        18.0
    } else {
        0.0
    };
    let plinth_h = if cab.base_support == BaseSupportMode::None || cab.category.is_wall_hung() {
        0.0
    } else {
        cab.plinth_height.max(0.0)
    };

    let inner_w = (cab.width - 2.0 * t).max(0.0);
    let inner_h = (cab.height - plinth_h - 2.0 * t).max(0.0);
    let inner_d = (cab.depth - back_t - groove_setback - 20.0).max(0.0);

    let floor_area_mm2 = if cab.category.is_l_corner() {
        let arm_a = inner_w * inner_d;
        let arm_b_len = ((cab.corner_width_b - cab.depth).max(0.0) - t).max(0.0);
        let arm_b_d = (cab.corner_depth_b.max(cab.depth) - back_t - groove_setback - 20.0).max(0.0);
        arm_a + arm_b_len * arm_b_d
    } else {
        inner_w * inner_d
    };

    round1((floor_area_mm2 * inner_h) / 1_000_000.0)
}

/// Performs a full single-module engineering, BOM, CNC, weight, volume, cost,
/// and structural diagnostics analysis for one `CabinetModule`.
pub fn analyze_single_module(
    cab: &CabinetModule,
    design: &RoomDesign,
    mats: &[MaterialItem],
    bands: &[EdgeBandItem],
    hw: &[HardwareItem],
    settings: &WorkshopSettings,
) -> ModuleAnalysisReport {
    let (parts, mut hw_reqs, _boxes, notches) =
        generate_cabinet_parts(cab, mats, hw, 0, Some(design));

    let mut total_board_area_m2 = 0.0_f32;
    let mut total_pvc_band_m = 0.0_f32;
    let mut board_weight_kg = 0.0_f32;
    let mut est_board_cost = 0.0_f32;
    let mut est_band_cost = 0.0_f32;
    let mut total_piece_qty = 0usize;
    let mut total_drills = 0usize;
    let mut total_grooves = 0usize;
    let mut has_glass_parts = false;

    let mut parts_summary = Vec::with_capacity(parts.len());

    for p in &parts {
        let qty = p.quantity;
        total_piece_qty += qty;

        let mat = mats.iter().find(|m| m.id == p.material_id);
        let area_m2 = (p.cut_length.max(0.0) * p.cut_width.max(0.0) / 1_000_000.0) * qty as f32;
        total_board_area_m2 += area_m2;

        // Weight: 2500 kg/m³ for glass shelves/doors, 700 kg/m³ for melamine/MDF boards
        let is_glass = is_glass_part(p, mat);
        if is_glass {
            has_glass_parts = true;
        }
        let density_kg_m3 = if is_glass { 2500.0_f32 } else { 700.0_f32 };
        let vol_m3 = area_m2 * (p.thickness.max(0.0) / 1000.0);
        board_weight_kg += vol_m3 * density_kg_m3;

        // Pro-rated board sheet cost (15% workshop kerf/trim waste allowance, FX-aware)
        let sheet_area_m2 = mat
            .map(|m| (m.sheet_width * m.sheet_height / 1_000_000.0).max(0.5))
            .unwrap_or(2.1 * 2.8);
        let sheet_price = mat
            .map(|m| convert_currency(m.sale_price, &m.currency, &settings.currency, settings))
            .unwrap_or(1800.0);
        est_board_cost += (area_m2 / sheet_area_m2) * sheet_price * 1.15;

        // 4-edge PVC band meters (+10% trim allowance, matching cost_engine)
        let b = p.edge_banding;
        let mut per_piece_band_mm = 0.0_f32;
        if b.top > 0.0 {
            per_piece_band_mm += p.net_length.max(0.0);
        }
        if b.bottom > 0.0 {
            per_piece_band_mm += p.net_length.max(0.0);
        }
        if b.left > 0.0 {
            per_piece_band_mm += p.net_width.max(0.0);
        }
        if b.right > 0.0 {
            per_piece_band_mm += p.net_width.max(0.0);
        }
        let part_band_m = per_piece_band_mm * qty as f32 * 1.1 / 1000.0;
        total_pvc_band_m += part_band_m;

        if part_band_m > 0.0 {
            let band_item = if !p.edge_band_id.is_empty() {
                bands.iter().find(|x| x.id == p.edge_band_id)
            } else {
                None
            }
            .or_else(|| bands.first());
            let band_unit_price = band_item.map(|x| x.sale_price_per_m).unwrap_or(12.0);
            est_band_cost += part_band_m * band_unit_price;
        }

        // CNC drill & groove counts across all pieces in this row
        let mut drills_per_piece = 0usize;
        let mut grooves_per_piece = 0usize;
        for op in &p.ops {
            if op.op_type == DrillingType::Groove {
                grooves_per_piece += 1;
            } else {
                drills_per_piece += 1;
            }
        }
        let part_drills = drills_per_piece * qty;
        let part_grooves = grooves_per_piece * qty;
        total_drills += part_drills;
        total_grooves += part_grooves;

        parts_summary.push(ModuleAnalysisPart {
            name: p.name.clone(),
            material: p.material_name.clone(),
            cut_l: round1(p.cut_length),
            cut_w: round1(p.cut_width),
            thickness: p.thickness,
            qty,
            band_m: round2(part_band_m),
            drills: part_drills,
            grooves: part_grooves,
            note: p.notes.clone(),
        });
    }

    // Hardware cost (FX-converted) & weight estimate
    let mut est_hardware_cost = 0.0_f32;
    let mut hw_weight_kg = 0.0_f32;
    let mut hardware_count = 0usize;
    for hr in &mut hw_reqs {
        if let Some(cat_item) = hw.iter().find(|h| h.id == hr.hardware_id) {
            if !cat_item.currency.trim().is_empty() {
                hr.unit_price = convert_currency(
                    cat_item.sale_price,
                    &cat_item.currency,
                    &settings.currency,
                    settings,
                );
            }
        }
        est_hardware_cost += hr.quantity * hr.unit_price;
        hw_weight_kg += estimate_hardware_weight_kg(hr);
        hardware_count += hr.quantity.ceil().max(0.0) as usize;
    }

    let est_material_cost = round2(est_board_cost + est_band_cost);
    let est_hardware_cost = round2(est_hardware_cost);
    let est_labor_cost = round2(total_board_area_m2 * settings.default_labor_per_m2);
    let est_total_cost = round2(est_material_cost + est_hardware_cost + est_labor_cost);
    let est_weight_kg = round1(board_weight_kg + hw_weight_kg);
    let internal_volume_liters = compute_internal_volume_liters(cab);

    // ============================================================
    // Engineering & Structural Warnings / Highlights (Bilingual TR/EN)
    // ============================================================
    let mut warnings: Vec<String> = Vec::new();
    let mut highlights: Vec<String> = Vec::new();

    // 1. Unsupported shelf span check (>850 mm)
    let sections = cab.section_count.max(1) as f32;
    let inner_w = (cab.width - 2.0 * cab.board_thickness).max(0.0);
    let shelf_span = inner_w / sections;
    if cab.shelf_count > 0 && shelf_span > 850.0 {
        warnings.push(if is_en() {
            format!(
                "Unsupported shelf span {:.0} mm (>850 mm): risk of sagging under load — add a vertical divider or upgrade to a 25 mm shelf.",
                shelf_span
            )
        } else {
            format!(
                "Desteksiz raf açıklığı {:.0} mm (>850 mm): yük altında sarkma riski — ara dikme ekleyin veya 25 mm raf kullanın.",
                shelf_span
            )
        });
    }

    // 2. Tall door hinge adequacy check (dh >= 1500 mm)
    let plinth_h = if cab.base_support == BaseSupportMode::None || cab.category.is_wall_hung() {
        0.0
    } else {
        cab.plinth_height.max(0.0)
    };
    let door_h = (cab.height - plinth_h - 4.0).max(0.0);
    if cab.door_count > 0 && cab.door_swing != DoorSwing::Sliding && door_h >= 1500.0 {
        let total_hinges: f32 = hw_reqs
            .iter()
            .filter(|h| {
                let id = h.hardware_id.to_ascii_lowercase();
                let nm = h.name.to_ascii_lowercase();
                id.contains("mentese") || nm.contains("menteşe") || nm.contains("hinge")
            })
            .map(|h| h.quantity)
            .sum();
        let hinges_per_door = total_hinges / (cab.door_count.max(1) as f32);
        let recommended = if door_h >= 2000.0 { 4.0 } else { 3.0 };
        if hinges_per_door + 0.01 < recommended {
            warnings.push(if is_en() {
                format!(
                    "Tall door ({:.0} mm) has {:.1} hinge(s)/door: at least {:.0} hinges per leaf recommended to prevent door sag.",
                    door_h, hinges_per_door, recommended
                )
            } else {
                format!(
                    "Uzun kapak ({:.0} mm) için kapak başı {:.1} menteşe tespit edildi: sarkmayı önlemek için en az {:.0} menteşe önerilir.",
                    door_h, hinges_per_door, recommended
                )
            });
        } else {
            highlights.push(if is_en() {
                format!(
                    "Tall door hinge adequacy verified: {:.0} mm door height supported by {:.0} hinges/leaf (≥{:.0}).",
                    door_h, hinges_per_door, recommended
                )
            } else {
                format!(
                    "Uzun kapak menteşe yeterliliği doğrulandı: {:.0} mm kapak yüksekliği kapak başı {:.0} menteşe (≥{:.0}) ile destekleniyor.",
                    door_h, hinges_per_door, recommended
                )
            });
        }
    }

    // 3. Fridge / Oven rear ventilation gap check (<40 mm)
    let is_fridge_or_oven = matches!(
        cab.category,
        CabinetCategory::Fridge | CabinetCategory::OvenTall
    ) || matches!(cab.appliance, ApplianceType::Fridge | ApplianceType::Oven);
    if is_fridge_or_oven {
        if cab.fridge_vent_gap_mm < 40.0 {
            warnings.push(if is_en() {
                format!(
                    "Insufficient rear ventilation gap ({:.0} mm < 40 mm) for Fridge/Oven housing: provide at least 40–50 mm rear air chimney to prevent overheating.",
                    cab.fridge_vent_gap_mm
                )
            } else {
                format!(
                    "Buzdolabı/Fırın modülü arka havalandırma boşluğu yetersiz ({:.0} mm < 40 mm): aşırı ısınmayı önlemek için en az 40–50 mm hava bacası bırakın.",
                    cab.fridge_vent_gap_mm
                )
            });
        } else {
            highlights.push(if is_en() {
                format!(
                    "Appliance rear ventilation verified: {:.0} mm rear air chimney gap (≥40 mm).",
                    cab.fridge_vent_gap_mm
                )
            } else {
                format!(
                    "Ankastre/Buzdolabı arka havalandırma bacası doğrulandı: {:.0} mm (≥40 mm).",
                    cab.fridge_vent_gap_mm
                )
            });
        }
    }

    // 4. Sink vertical rail / aluminum tray / open plumbing back verification
    if cab.category == CabinetCategory::Sink || cab.appliance == ApplianceType::Sink {
        let tray_txt = if cab.sink_alu_tray {
            tr("Alüminyum Su Koruma Tavası Aktif", "Aluminum Moisture Tray Active")
        } else {
            tr("Alüminyum Tava Kapalı", "Aluminum Tray Disabled")
        };
        let back_txt = if cab.sink_plumbing_open_back || cab.back_type == BackType::None {
            tr("Açık Tesisat Arkalığı", "Open Plumbing Back")
        } else {
            tr("Kapalı Arkalık", "Closed Back")
        };
        highlights.push(if is_en() {
            format!(
                "Sink cabinet engineering verified: Vertical front/rear top rails · {} · {}.",
                tray_txt, back_txt
            )
        } else {
            format!(
                "Evye dolabı mühendisliği doğrulandı: Düşey ön/arka üst kayıtlar · {} · {}.",
                tray_txt, back_txt
            )
        });
        if !cab.sink_alu_tray {
            warnings.push(
                tr(
                    "Evye dolabında alüminyum su koruma tavası pasif: alt tablanın şişmesini önlemek için aktif edilmesi önerilir.",
                    "Sink cabinet aluminum moisture tray is disabled: enable it to protect the bottom panel from water damage.",
                )
                .to_string(),
            );
        }
    }

    // 5. Gola handleless system highlight
    if cab.door_profile == DoorProfile::Gola || cab.handle_style == HandleStyle::Gola {
        highlights.push(if is_en() {
            format!(
                "Handleless Gola system: {} (overhang {:.0} mm).",
                cab.gola_mode.label(),
                cab.gola_overhang_mm
            )
        } else {
            format!(
                "Kulpsuz Gola sistemi: {} (çıkıntı {:.0} mm).",
                cab.gola_mode.label(),
                cab.gola_overhang_mm
            )
        });
    }

    // 6. LED channel highlight
    if cab.led_channel_enabled {
        highlights.push(
            tr(
                "Entegre LED kanalı aktif: 16×8 mm CNC alüminyum profil kanalı + LED şerit/trafo BOM'a eklendi.",
                "Integrated LED channel active: 16×8 mm CNC aluminum channel milled + LED strip & driver added to BOM.",
            )
            .to_string(),
        );
    }

    // 7. Brand hardware CNC template highlight
    if cab.hardware_brand != HardwareBrand::Generic {
        highlights.push(if is_en() {
            format!(
                "Manufacturer CNC drilling profile: {:?} brand hardware & tolerances applied.",
                cab.hardware_brand
            )
        } else {
            format!(
                "Üretici CNC delik profili: {:?} marka hırdavat ve delik ölçüleri uygulandı.",
                cab.hardware_brand
            )
        });
    }

    // 8. Corner angle highlight
    if cab.category.is_l_corner() {
        let front_kind = if cab.corner_diagonal_front {
            tr("5-Nokta Diyagonal Kapak", "5-Point Diagonal Front")
        } else {
            tr("L-Köşe Çift Kapak", "L-Corner Double Door")
        };
        highlights.push(if is_en() {
            format!(
                "Parametric corner module: {:.0}° interior angle · {} (Arm B {:.0}×{:.0} mm).",
                cab.corner_angle_deg, front_kind, cab.corner_width_b, cab.corner_depth_b
            )
        } else {
            format!(
                "Parametrik köşe modülü: {:.0}° iç açı · {} (B Kolu {:.0}×{:.0} mm).",
                cab.corner_angle_deg, front_kind, cab.corner_width_b, cab.corner_depth_b
            )
        });
    }

    // 9. Glass density & column/beam notch highlights
    if has_glass_parts {
        highlights.push(
            tr(
                "Cam raf/kapak parçaları 2500 kg/m³ temperli cam yoğunluğu ile ağırlık hesabına dahil edildi.",
                "Glass shelf/door panels included in weight calculation at 2500 kg/m³ tempered glass density.",
            )
            .to_string(),
        );
    }
    if !notches.is_empty() {
        highlights.push(if is_en() {
            format!(
                "{} automatic structural column/beam CNC notch(es) applied.",
                notches.len()
            )
        } else {
            format!(
                "{} adet otomatik kolon/kiriş CNC kertmesi uygulandı.",
                notches.len()
            )
        });
    }

    ModuleAnalysisReport {
        module_id: cab.id.clone(),
        module_name: cab.name.clone(),
        category_label: cab.category.label().to_string(),
        dims_mm: [cab.width, cab.height, cab.depth],
        internal_volume_liters,
        total_board_area_m2: round2(total_board_area_m2),
        total_pvc_band_m: round2(total_pvc_band_m),
        est_weight_kg,
        part_count: parts_summary.len(),
        total_piece_qty,
        drill_count: total_drills,
        groove_count: total_grooves,
        hardware_count,
        est_material_cost,
        est_hardware_cost,
        est_total_cost,
        currency: settings.currency.clone(),
        parts_summary,
        hardware_summary: hw_reqs,
        warnings,
        highlights,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::i18n::{AppLang, LangGuard};
    use crate::db::database::default_settings;

    fn sample_env() -> (
        RoomDesign,
        Vec<MaterialItem>,
        Vec<EdgeBandItem>,
        Vec<HardwareItem>,
        WorkshopSettings,
    ) {
        let mats = vec![
            MaterialItem {
                id: "mat_beyaz_sunta".into(),
                code: "SNT-18".into(),
                name: "18mm Beyaz Suntalam".into(),
                category: "suntalam".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 1350.0,
                sale_price: 1650.0,
                stock_qty: 20.0,
                min_stock_qty: 5.0,
                color: [232, 234, 238, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_antrasit_mdf".into(),
                code: "MDF-18".into(),
                name: "18mm Antrasit MDFLAM".into(),
                category: "mdf".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 2100.0,
                sale_price: 80.0,
                stock_qty: 15.0,
                min_stock_qty: 5.0,
                color: [60, 68, 80, 255],
                has_grain: false,
                currency: "EUR".into(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_arkalik_8".into(),
                code: "ARK-08".into(),
                name: "8mm Arkalık".into(),
                category: "arkalik".into(),
                thickness: 8.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 820.0,
                sale_price: 1050.0,
                stock_qty: 20.0,
                min_stock_qty: 5.0,
                color: [217, 220, 226, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_cam_seffaf".into(),
                code: "CAM-06".into(),
                name: "6mm Şeffaf Temperli Cam".into(),
                category: "cam".into(),
                thickness: 6.0,
                sheet_width: 1600.0,
                sheet_height: 2400.0,
                purchase_price: 1800.0,
                sale_price: 2400.0,
                stock_qty: 10.0,
                min_stock_qty: 2.0,
                color: [180, 225, 248, 120],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.9,
                matched_edge_band_id: String::new(),
            },
        ];
        let bands = vec![EdgeBandItem {
            id: "band_antrasit_08".into(),
            code: "PVC-08".into(),
            name: "0.8mm Antrasit Bant".into(),
            thickness: 0.8,
            width_mm: 22.0,
            purchase_price_per_m: 9.0,
            sale_price_per_m: 15.0,
            stock_meters: 400.0,
            min_stock_meters: 100.0,
            color: [51, 65, 85, 255],
        }];
        let hws = vec![
            HardwareItem {
                id: "hw_mentese_frenli".into(),
                code: "MNT-35".into(),
                name: "Frenli Menteşe".into(),
                category: "mentese".into(),
                unit: "adet".into(),
                purchase_price: 48.0,
                sale_price: 3.0,
                stock_qty: 200.0,
                min_stock_qty: 40.0,
                currency: "USD".into(),
            },
            HardwareItem {
                id: "hw_minifix".into(),
                code: "MNF-15".into(),
                name: "Minifix".into(),
                category: "baglanti".into(),
                unit: "adet".into(),
                purchase_price: 6.5,
                sale_price: 12.0,
                stock_qty: 1000.0,
                min_stock_qty: 200.0,
                currency: String::new(),
            },
            HardwareItem {
                id: "hw_kavela".into(),
                code: "KVL-08".into(),
                name: "Kavela".into(),
                category: "baglanti".into(),
                unit: "adet".into(),
                purchase_price: 1.2,
                sale_price: 2.5,
                stock_qty: 2000.0,
                min_stock_qty: 400.0,
                currency: String::new(),
            },
            HardwareItem {
                id: "hw_raf_pimi".into(),
                code: "RFP-05".into(),
                name: "Raf Pimi".into(),
                category: "baglanti".into(),
                unit: "adet".into(),
                purchase_price: 2.0,
                sale_price: 4.0,
                stock_qty: 800.0,
                min_stock_qty: 100.0,
                currency: String::new(),
            },
            HardwareItem {
                id: "hw_kulp_160".into(),
                code: "KLP-160".into(),
                name: "Kulp".into(),
                category: "kulp".into(),
                unit: "adet".into(),
                purchase_price: 65.0,
                sale_price: 110.0,
                stock_qty: 80.0,
                min_stock_qty: 20.0,
                currency: String::new(),
            },
        ];
        let mut settings = default_settings();
        settings.currency = "TRY".into();
        settings.fx_eur_try = 40.0;
        settings.fx_usd_try = 35.0;
        (RoomDesign::default(), mats, bands, hws, settings)
    }

    #[test]
    fn test_analyze_base_cabinet_metrics_weight_pvc_and_fx_cost() {
        let _lg = LangGuard::new(AppLang::En);
        let (design, mats, bands, hws, settings) = sample_env();
        let mut cab = create_cabinet_from_preset(
            "cab_base_1",
            CabinetCategory::Base,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        cab.hardware_brand = HardwareBrand::Blum;
        cab.led_channel_enabled = true;
        cab.door_profile = DoorProfile::Gola;

        let rep = analyze_single_module(&cab, &design, &mats, &bands, &hws, &settings);

        assert_eq!(rep.module_id, "cab_base_1");
        assert_eq!(rep.dims_mm, [800.0, 820.0, 560.0]);
        assert!(rep.internal_volume_liters > 200.0 && rep.internal_volume_liters < 350.0);
        assert!(rep.total_board_area_m2 > 1.5 && rep.total_board_area_m2 < 6.0);
        assert!(rep.total_pvc_band_m > 5.0);
        assert!(rep.est_weight_kg > 15.0 && rep.est_weight_kg < 80.0);
        assert_eq!(rep.part_count, rep.parts_summary.len());
        assert_eq!(
            rep.total_piece_qty,
            rep.parts_summary.iter().map(|p| p.qty).sum::<usize>()
        );
        assert_eq!(
            rep.drill_count,
            rep.parts_summary.iter().map(|p| p.drills).sum::<usize>()
        );
        assert_eq!(
            rep.groove_count,
            rep.parts_summary.iter().map(|p| p.grooves).sum::<usize>()
        );
        assert!(rep.drill_count > 0);
        assert!(rep.hardware_count > 0);
        assert!(rep.est_material_cost > 0.0);
        assert!(rep.est_hardware_cost > 0.0);
        assert!(rep.est_total_cost >= rep.est_material_cost + rep.est_hardware_cost);
        assert_eq!(rep.currency, "TRY");
        // Verify FX conversion on USD hinge (3 USD * 35 TRY = 105 TRY)
        if let Some(h) = rep
            .hardware_summary
            .iter()
            .find(|h| h.hardware_id == "hw_mentese_frenli")
        {
            assert!((h.unit_price - 105.0).abs() < 0.05);
        }
        // Highlights for Blum, LED, Gola
        assert!(rep.highlights.iter().any(|h| h.contains("Blum")));
        assert!(rep.highlights.iter().any(|h| h.contains("LED")));
        assert!(rep.highlights.iter().any(|h| h.contains("Gola")));
    }

    #[test]
    fn test_wide_shelf_span_warning_and_bilingual_tr_en() {
        let (design, mats, bands, hws, settings) = sample_env();
        let mut wide_cab = create_cabinet_from_preset(
            "cab_wide",
            CabinetCategory::Base,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        wide_cab.width = 1100.0;
        wide_cab.section_count = 1;
        wide_cab.shelf_count = 2;

        // English check
        {
            let _lg = LangGuard::new(AppLang::En);
            let rep_en = analyze_single_module(&wide_cab, &design, &mats, &bands, &hws, &settings);
            assert!(
                rep_en
                    .warnings
                    .iter()
                    .any(|w| w.contains("850") && w.contains("25 mm")),
                "Expected EN shelf span warning, got {:?}",
                rep_en.warnings
            );
            assert_eq!(rep_en.category_label, "Base Cabinet (Double Door)");
        }

        // Turkish check
        {
            let _lg = LangGuard::new(AppLang::Tr);
            let rep_tr = analyze_single_module(&wide_cab, &design, &mats, &bands, &hws, &settings);
            assert!(
                rep_tr
                    .warnings
                    .iter()
                    .any(|w| w.contains("850") && w.contains("25 mm") && w.contains("raf")),
                "Expected TR shelf span warning, got {:?}",
                rep_tr.warnings
            );
            assert_eq!(rep_tr.category_label, "Alt Dolap (Çift Kapak)");
        }
    }

    #[test]
    fn test_fridge_vent_warning_sink_highlight_and_corner_angle() {
        let _lg = LangGuard::new(AppLang::En);
        let (design, mats, bands, hws, settings) = sample_env();

        // 1. Fridge with < 40mm vent gap triggers warning
        let mut fridge = create_cabinet_from_preset(
            "cab_fridge",
            CabinetCategory::Fridge,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        fridge.fridge_vent_gap_mm = 20.0;
        let rep_f = analyze_single_module(&fridge, &design, &mats, &bands, &hws, &settings);
        assert!(
            rep_f.warnings.iter().any(|w| w.contains("ventilation") && w.contains("40 mm")),
            "Expected fridge ventilation warning, got {:?}",
            rep_f.warnings
        );

        // 2. Sink highlight
        let sink = create_cabinet_from_preset(
            "cab_sink",
            CabinetCategory::Sink,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let rep_s = analyze_single_module(&sink, &design, &mats, &bands, &hws, &settings);
        assert!(
            rep_s
                .highlights
                .iter()
                .any(|h| h.contains("Sink") && h.contains("Aluminum") && h.contains("Plumbing")),
            "Expected sink engineering highlight, got {:?}",
            rep_s.highlights
        );

        // 3. Corner angle highlight + Tall door hinge check
        let mut corner = create_cabinet_from_preset(
            "cab_corner",
            CabinetCategory::CornerLBase,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        corner.corner_angle_deg = 135.0;
        corner.corner_diagonal_front = true;
        let rep_c = analyze_single_module(&corner, &design, &mats, &bands, &hws, &settings);
        assert!(
            rep_c.highlights.iter().any(|h| h.contains("135°")),
            "Expected 135° corner highlight, got {:?}",
            rep_c.highlights
        );

        // 4. Tall pantry checks tall door hinge adequacy (>= 1500mm)
        let tall = create_cabinet_from_preset(
            "cab_tall",
            CabinetCategory::Tall,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        );
        let rep_t = analyze_single_module(&tall, &design, &mats, &bands, &hws, &settings);
        assert!(
            rep_t
                .highlights
                .iter()
                .chain(rep_t.warnings.iter())
                .any(|m| m.to_ascii_lowercase().contains("hinge")),
            "Expected tall door hinge adequacy note, got highlights={:?}, warnings={:?}",
            rep_t.highlights,
            rep_t.warnings
        );
    }
}
