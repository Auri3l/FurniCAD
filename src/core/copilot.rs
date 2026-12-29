#![cfg_attr(not(test), allow(dead_code))]

use super::cabinet_engine::create_cabinet_from_preset;
use super::ergonomics::audit_room_ergonomics;
use super::i18n::{is_en, tr};
use super::kitchen_generator::{
    generate_kitchen_layout, generate_wardrobe_layout, KitchenGeneratorConfig,
    WardrobeGeneratorConfig,
};
use super::room_engine::{
    create_room_template, create_room_with_corner_angle, find_available_corner,
    resolve_cabinet_placement, RoomShape,
};
use super::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CopilotResult {
    pub handled: bool,
    pub modified_design: bool,
    pub summary: String,
    pub actions: Vec<String>,
}

fn normalize_tr_en(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'İ' | 'I' | 'ı' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ü' | 'ü' => out.push('u'),
            'Ö' | 'ö' => out.push('o'),
            'Ç' | 'ç' => out.push('c'),
            '°' => out.push_str(" derece "),
            other => {
                for lc in other.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

fn extract_first_number(s: &str) -> Option<f32> {
    let mut buf = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() || (ch == '.' && !buf.is_empty() && !buf.contains('.')) {
            buf.push(ch);
        } else if !buf.is_empty() {
            break;
        }
    }
    if buf.is_empty() {
        None
    } else {
        buf.parse::<f32>().ok()
    }
}

fn pick_default_mats(design: &RoomDesign, mats: &[MaterialItem]) -> (String, String, String, String) {
    let pal = &design.style_palette.global;
    let body = if !pal.body_material_id.is_empty() {
        pal.body_material_id.clone()
    } else {
        mats.iter()
            .find(|m| m.thickness >= 15.0)
            .map(|m| m.id.clone())
            .unwrap_or_else(|| "mat_beyaz_sunta".into())
    };
    let front = if !pal.front_material_id.is_empty() {
        pal.front_material_id.clone()
    } else {
        mats.iter()
            .find(|m| m.thickness >= 15.0 && m.id != body)
            .map(|m| m.id.clone())
            .unwrap_or_else(|| "mat_antrasit_mdf".into())
    };
    let back = mats
        .iter()
        .find(|m| m.thickness <= 10.0 && m.category == "arkalik")
        .map(|m| m.id.clone())
        .unwrap_or_else(|| "mat_arkalik_8".into());
    let band = if !pal.edge_band_id.is_empty() {
        pal.edge_band_id.clone()
    } else {
        "band_antrasit_08".into()
    };
    (body, front, back, band)
}

fn add_module_smart(
    design: &mut RoomDesign,
    cat: CabinetCategory,
    mats: &[MaterialItem],
    waterfall: bool,
) -> String {
    if design.walls.is_empty() {
        let w = design.width.max(3800.0);
        let d = design.depth.max(3200.0);
        let h = design.height.max(2700.0);
        create_room_template(design, RoomShape::L, w, d, h);
    }
    let (body_m, front_m, back_m, band_id) = pick_default_mats(design, mats);
    let id = gen_id("cop");
    let mut cab = create_cabinet_from_preset(
        &id,
        cat,
        design.width * 0.5,
        design.depth * 0.5,
        &body_m,
        &front_m,
        &back_m,
        &band_id,
    );
    if cat == CabinetCategory::Island {
        cab.x = ((design.width - cab.width) * 0.5).max(100.0).round();
        cab.z = ((design.depth - cab.depth) * 0.5).max(300.0).round();
        cab.waterfall_sides = waterfall;
    } else if cat.is_l_corner() {
        if let Some(crn) = find_available_corner(design, cat.is_wall_hung()) {
            cab.x = crn.inner_pt.x.round();
            cab.z = crn.inner_pt.y.round();
            cab.rotation_y = crn.corner_rotation_y;
            cab.corner_angle_deg = crn.angle_deg;
        }
    } else {
        // Pick an initial point along the top/left wall where it will cleanly snap & resolve
        cab.x = (120.0 + (design.cabinets.len() as f32 * 450.0) % (design.width - 800.0).max(400.0))
            .round();
        cab.z = 80.0;
    }

    let res = resolve_cabinet_placement(&cab, design, 220.0);
    cab.x = res.x;
    cab.y = res.y;
    cab.z = res.z;
    cab.rotation_y = res.rotation_y;
    if let Some(ang) = res.snapped_corner_angle_deg {
        cab.corner_angle_deg = ang;
    }

    let name = cab.name.clone();
    design.cabinets.push(cab);
    name
}

/// Executes a bilingual (Turkish & English) natural-language design copilot command on `design`.
/// Supports compound comma/semicolon-separated clauses (e.g. `"135 derece oda yap, blum uygula, ada ekle"`).
pub fn execute_copilot_command(
    cmd: &str,
    design: &mut RoomDesign,
    mats: &[MaterialItem],
) -> CopilotResult {
    let raw = cmd.trim();
    if raw.is_empty() {
        return CopilotResult {
            handled: false,
            modified_design: false,
            summary: tr(
                "Komut boş. Örnek: \"135 derece oda yap\", \"blum uygula\", \"ada ekle\", \"oto mutfak\", \"ergonomi\".",
                "Empty command. Try: \"135 degree room\", \"apply blum\", \"add island\", \"auto kitchen\", \"ergonomics\".",
            )
            .to_string(),
            actions: Vec::new(),
        };
    }

    let en = is_en();
    let mut actions: Vec<String> = Vec::new();
    let mut modified = false;
    let mut handled = false;
    let mut audit_summary: Option<String> = None;

    for clause in raw.split([',', ';', '\n']) {
        let norm = normalize_tr_en(clause).trim().to_string();
        if norm.is_empty() {
            continue;
        }

        // 1. Custom-angle room creation (e.g. "135 derece oda", "120 degree room", "45 kose oda")
        let mentions_angle = norm.contains("derece") || norm.contains("degree") || norm.contains("kose") || norm.contains("corner");
        let mentions_room = norm.contains("oda") || norm.contains("room") || norm.contains("duvar") || norm.contains("wall");
        if mentions_angle && mentions_room && !norm.contains("dolap") && !norm.contains("cabinet") {
            if let Some(ang) = extract_first_number(&norm) {
                if (45.0..=170.0).contains(&ang) {
                    let w = design.width.max(3800.0);
                    let d = design.depth.max(3200.0);
                    let h = design.height.max(2700.0);
                    create_room_with_corner_angle(design, w, d, h, ang);
                    modified = true;
                    handled = true;
                    actions.push(if en {
                        format!("Created {:.0}° corner room ({:.0}×{:.0} mm)", ang, w, d)
                    } else {
                        format!("{:.0}° köşeli oda oluşturuldu ({:.0}×{:.0} mm)", ang, w, d)
                    });
                    continue;
                }
            }
        }

        // 2. Auto-layout generators ("oto mutfak" / "auto kitchen", "oto gardirop" / "auto wardrobe")
        if (norm.contains("oto") || norm.contains("auto") || norm.contains("diz"))
            && (norm.contains("mutfak") || norm.contains("kitchen"))
        {
            if design.walls.is_empty() {
                create_room_template(
                    design,
                    RoomShape::L,
                    design.width.max(3800.0),
                    design.depth.max(3200.0),
                    design.height.max(2700.0),
                );
            }
            let (bm, fm, km, bi) = pick_default_mats(design, mats);
            let cfg = KitchenGeneratorConfig {
                body_mat: bm,
                front_mat: fm,
                back_mat: km,
                band_id: bi,
                include_island: norm.contains("ada") || norm.contains("island"),
                ..KitchenGeneratorConfig::default()
            };
            let cabs = generate_kitchen_layout(design, &cfg);
            let cnt = cabs.len();
            design.cabinets = cabs;
            modified = true;
            handled = true;
            actions.push(if en {
                format!("Generated automatic kitchen layout ({} modules)", cnt)
            } else {
                format!("Otomatik mutfak yerleşimi oluşturuldu ({} modül)", cnt)
            });
            continue;
        }

        if (norm.contains("oto") || norm.contains("auto") || norm.contains("diz"))
            && (norm.contains("gardirop") || norm.contains("raydolap") || norm.contains("wardrobe"))
        {
            if design.walls.is_empty() {
                create_room_template(
                    design,
                    RoomShape::I,
                    design.width.max(3600.0),
                    design.depth.max(2800.0),
                    design.height.max(2600.0),
                );
            }
            let (bm, fm, km, bi) = pick_default_mats(design, mats);
            let cfg = WardrobeGeneratorConfig {
                body_mat: bm,
                front_mat: fm,
                back_mat: km,
                band_id: bi,
                ..WardrobeGeneratorConfig::default()
            };
            let cabs = generate_wardrobe_layout(design, &cfg);
            let cnt = cabs.len();
            design.cabinets = cabs;
            modified = true;
            handled = true;
            actions.push(if en {
                format!("Generated automatic wardrobe layout ({} modules)", cnt)
            } else {
                format!("Otomatik gardırop yerleşimi oluşturuldu ({} modül)", cnt)
            });
            continue;
        }

        // 3. Ergonomics audit ("ergonomi" / "audit")
        if norm.contains("ergonomi") || norm.contains("audit") || norm.contains("denetle") {
            let rep = audit_room_ergonomics(design);
            handled = true;
            let tri_txt = rep
                .work_triangle_perimeter_mm
                .map(|p| {
                    if en {
                        format!(", work triangle {:.0} mm", p)
                    } else {
                        format!(", iş üçgeni {:.0} mm", p)
                    }
                })
                .unwrap_or_default();
            let line = if en {
                format!(
                    "Ergonomics score: {}/100{} ({} issues, {} passed)",
                    rep.score,
                    tri_txt,
                    rep.issues.len(),
                    rep.passed_checks.len()
                )
            } else {
                format!(
                    "Ergonomi puanı: {}/100{} ({} uyarı, {} uygun)",
                    rep.score,
                    tri_txt,
                    rep.issues.len(),
                    rep.passed_checks.len()
                )
            };
            audit_summary = Some(line.clone());
            actions.push(line);
            for iss in rep.issues.iter().take(3) {
                actions.push(format!("[{}] {}", iss.severity, iss.message));
            }
            continue;
        }

        // 4. Add module commands ("ada ekle" / "add island", "evye ekle", etc.)
        let wants_add = norm.contains("ekle") || norm.contains("add") || norm.contains("koy") || norm.contains("place");
        if wants_add {
            let add_cat = if norm.contains("ada") || norm.contains("island") {
                Some(CabinetCategory::Island)
            } else if norm.contains("evye") || norm.contains("sink") {
                Some(CabinetCategory::Sink)
            } else if norm.contains("gardirop") || norm.contains("raydolap") || norm.contains("wardrobe") {
                Some(CabinetCategory::Wardrobe)
            } else if norm.contains("davlumbaz") || norm.contains("hood") {
                Some(CabinetCategory::Hood)
            } else if norm.contains("firin") || norm.contains("oven") {
                Some(CabinetCategory::OvenTall)
            } else if norm.contains("buzdolab") || norm.contains("fridge") {
                Some(CabinetCategory::Fridge)
            } else if norm.contains("kose") || norm.contains("corner") {
                Some(CabinetCategory::CornerLBase)
            } else if norm.contains("bulasik") || norm.contains("dishwasher") {
                Some(CabinetCategory::Dishwasher)
            } else if norm.contains("ocak") || norm.contains("hob") {
                Some(CabinetCategory::Hob)
            } else if norm.contains("cekmece") || norm.contains("drawer") {
                Some(CabinetCategory::Drawer)
            } else if norm.contains("ust") || norm.contains("wall") {
                Some(CabinetCategory::Wall)
            } else if norm.contains("alt") || norm.contains("base") {
                Some(CabinetCategory::Base)
            } else {
                None
            };
            if let Some(cat) = add_cat {
                let wf = norm.contains("selale") || norm.contains("waterfall");
                let nm = add_module_smart(design, cat, mats, wf);
                modified = true;
                handled = true;
                actions.push(if en {
                    format!("Added module: {}", nm)
                } else {
                    format!("Modül eklendi: {}", nm)
                });
                continue;
            }
        }

        // 5. Bulk Hardware Brand & Style Commands (multiple can match within a single clause!)
        let mut clause_matched = false;

        // Hardware brand
        let brand_opt = if norm.contains("blum") {
            Some(HardwareBrand::Blum)
        } else if norm.contains("hettich") {
            Some(HardwareBrand::Hettich)
        } else if norm.contains("samet") {
            Some(HardwareBrand::Samet)
        } else if norm.contains("grass") {
            Some(HardwareBrand::Grass)
        } else {
            None
        };
        if let Some(brand) = brand_opt {
            for cab in &mut design.cabinets {
                cab.hardware_brand = brand;
            }
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(if en {
                format!(
                    "Applied {} hardware brand to {} cabinets",
                    brand.label(),
                    design.cabinets.len()
                )
            } else {
                format!(
                    "Tüm dolaplara ({} adet) {} donanım markası uygulandı",
                    design.cabinets.len(),
                    brand.label()
                )
            });
        }

        // Handleless Gola
        if norm.contains("gola") || norm.contains("kulpsuz") || norm.contains("handleless") {
            for cab in &mut design.cabinets {
                cab.handle_style = HandleStyle::Gola;
            }
            design.style_palette.global.handle_style = HandleStyle::Gola;
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(
                tr(
                    "Tüm modüllerde Kulpsuz (Gola) profil aktif edildi",
                    "Enabled Handleless (Gola) profile on all modules",
                )
                .to_string(),
            );
        }

        // LED Channel
        if norm.split_whitespace().any(|w| w == "led") || norm.contains("led ") || norm.ends_with("led") {
            let disable = norm.contains("kapat") || norm.contains("off") || norm.contains("disable");
            let mut cnt = 0usize;
            for cab in &mut design.cabinets {
                if cab.category.is_wall_hung()
                    || matches!(
                        cab.category,
                        CabinetCategory::Wardrobe
                            | CabinetCategory::HingedWardrobe
                            | CabinetCategory::CornerWardrobe
                            | CabinetCategory::SlopedWardrobe
                            | CabinetCategory::DressingOpen
                            | CabinetCategory::ShoeWardrobe
                            | CabinetCategory::Tall
                            | CabinetCategory::Hallway
                            | CabinetCategory::Bookshelf
                    )
                {
                    cab.led_channel_enabled = !disable;
                    cnt += 1;
                }
            }
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(if en {
                format!(
                    "{} LED channels on {} upper/wardrobe cabinets",
                    if disable { "Disabled" } else { "Enabled" },
                    cnt
                )
            } else {
                format!(
                    "{} üst/gardırop modülünde LED kanalı {}",
                    cnt,
                    if disable { "kapatıldı" } else { "açıldı" }
                )
            });
        }

        // Visible Legs & Leg Styles
        let leg_style_opt = if norm.contains("krom ayak") || norm.contains("chrome leg") {
            Some(LegStyle::ChromeRound)
        } else if norm.contains("siyah ayak") || norm.contains("black leg") {
            Some(LegStyle::MatteBlackSquare)
        } else if norm.contains("ahsap ayak") || norm.contains("wood leg") {
            Some(LegStyle::WoodTapered)
        } else if norm.contains("pirinc ayak") || norm.contains("brass leg") {
            Some(LegStyle::BrushedBrass)
        } else if norm.contains("visible leg") || norm.contains("gorunur ayak") || norm.contains("bazasiz") {
            Some(LegStyle::ChromeRound)
        } else {
            None
        };
        if let Some(ls) = leg_style_opt {
            let mut cnt = 0usize;
            for cab in &mut design.cabinets {
                if cab.plinth_height > 0.0 && !cab.category.is_wall_hung() {
                    cab.base_support = BaseSupportMode::VisibleLegs;
                    cab.leg_style = ls;
                    cnt += 1;
                }
            }
            design.auto_trim.continuous_plinth = false;
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(if en {
                format!("Switched {} floor cabinets to Visible Legs ({})", cnt, ls.label())
            } else {
                format!("{} alt modül Görünür Ayak ({}) moduna alındı", cnt, ls.label())
            });
        }

        // Continuous Plinth
        if norm.contains("birlesik baza") || norm.contains("continuous plinth") {
            let mut cnt = 0usize;
            for cab in &mut design.cabinets {
                if cab.plinth_height > 0.0 && !cab.category.is_wall_hung() {
                    cab.base_support = BaseSupportMode::ContinuousPlinth;
                    cnt += 1;
                }
            }
            design.auto_trim.continuous_plinth = true;
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(if en {
                format!("Enabled Continuous Plinth on {} floor cabinets", cnt)
            } else {
                format!("{} alt modülde Birleşik Baza aktif edildi", cnt)
            });
        }

        // Front Wood Fascia Hood
        if (norm.contains("onden ahsap") || norm.contains("front wood"))
            && (norm.contains("davlumbaz") || norm.contains("hood"))
        {
            let mut cnt = 0usize;
            for cab in &mut design.cabinets {
                if cab.category == CabinetCategory::Hood {
                    cab.hood_config.style = HoodStyle::FrontWoodFascia;
                    cnt += 1;
                }
            }
            modified = true;
            handled = true;
            clause_matched = true;
            actions.push(if en {
                format!("Set Front Wood Fascia style on {} hood module(s)", cnt)
            } else {
                format!("{} davlumbaz modülüne Önden Ahşap stili uygulandı", cnt)
            });
        }

        // Waterfall Island Toggle
        if (norm.contains("selale") || norm.contains("waterfall")) && !wants_add {
            let mut cnt = 0usize;
            for cab in &mut design.cabinets {
                if cab.category == CabinetCategory::Island {
                    cab.waterfall_sides = true;
                    cnt += 1;
                }
            }
            if cnt > 0 {
                modified = true;
                handled = true;
                clause_matched = true;
                actions.push(if en {
                    format!("Enabled 45° waterfall sides on {} island(s)", cnt)
                } else {
                    format!("{} mutfak adasında 45° şelale yan aktif edildi", cnt)
                });
            }
        }

        // Curved Kerf-Bending Radius
        if norm.contains("kavis") || norm.contains("curved") || norm.contains("kerf") {
            let r = extract_first_number(&norm).unwrap_or(150.0).clamp(40.0, 350.0);
            if let Some(cab) = design.cabinets.last_mut() {
                cab.curved_radius_mm = r;
                modified = true;
                handled = true;
                clause_matched = true;
                actions.push(if en {
                    format!("Applied R{:.0}mm curved kerf-bending panel to {}", r, cab.name)
                } else {
                    format!("{} modülüne R{:.0}mm kavisli kerf büküm uygulandı", cab.name, r)
                });
            }
        }

        let _ = clause_matched;
    }

    let summary = if !handled {
        tr(
            "Komut anlaşılamadı. Örnekler: \"135 derece oda\", \"ada ekle\", \"blum\", \"gola\", \"led\", \"krom ayak\", \"birleşik baza\", \"oto mutfak\", \"ergonomi\".",
            "Command not recognized. Try: \"135 degree room\", \"add island\", \"blum\", \"gola\", \"led\", \"chrome legs\", \"continuous plinth\", \"auto kitchen\", \"ergonomics\".",
        )
        .to_string()
    } else if let Some(aud) = audit_summary {
        if actions.len() == 1 {
            aud
        } else {
            actions.join(" · ")
        }
    } else {
        actions.join(" · ")
    };

    CopilotResult {
        handled,
        modified_design: modified,
        summary,
        actions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copilot_bilingual_commands_end_to_end() {
        let mut design = RoomDesign::default();

        // 1. Custom angle room (TR)
        let r1 = execute_copilot_command("135 derece oda yap", &mut design, &[]);
        assert!(r1.handled && r1.modified_design);
        assert!(design.walls.len() >= 3);

        // 2. Auto kitchen layout (EN)
        let r2 = execute_copilot_command("auto kitchen", &mut design, &[]);
        assert!(r2.handled && r2.modified_design);
        assert!(!design.cabinets.is_empty());

        // 3. Compound style & hardware command: Blum + Gola + LED + Chrome Legs
        let r3 = execute_copilot_command("blum uygula, gola, led, krom ayak", &mut design, &[]);
        assert!(r3.handled && r3.modified_design);
        assert!(design.cabinets.iter().all(|c| c.hardware_brand == HardwareBrand::Blum));
        assert!(design.cabinets.iter().all(|c| c.handle_style == HandleStyle::Gola));
        assert!(design.cabinets.iter().any(|c| c.led_channel_enabled));
        assert!(design
            .cabinets
            .iter()
            .filter(|c| c.plinth_height > 0.0 && !c.category.is_wall_hung())
            .all(|c| c.base_support == BaseSupportMode::VisibleLegs && c.leg_style == LegStyle::ChromeRound));

        // 4. Continuous plinth + Front wood hood
        let r4 = execute_copilot_command("birleşik baza, önden ahşap davlumbaz", &mut design, &[]);
        assert!(r4.handled && r4.modified_design);
        assert!(design.auto_trim.continuous_plinth);
        for cab in design.cabinets.iter().filter(|c| c.category == CabinetCategory::Hood) {
            assert_eq!(cab.hood_config.style, HoodStyle::FrontWoodFascia);
        }

        // 5. Add waterfall island + add fridge (EN/TR)
        let before = design.cabinets.len();
        let r5 = execute_copilot_command("şelale ada ekle, add fridge", &mut design, &[]);
        assert!(r5.handled && r5.modified_design);
        assert_eq!(design.cabinets.len(), before + 2);
        assert!(design.cabinets.iter().any(|c| c.category == CabinetCategory::Island && c.waterfall_sides));

        // 6. Ergonomics audit (read-only: handled=true, modified_design=false)
        let r6 = execute_copilot_command("ergonomi denetle", &mut design, &[]);
        assert!(r6.handled && !r6.modified_design);
        assert!(r6.summary.contains("/100"));

        // 7. Auto wardrobe (TR)
        let r7 = execute_copilot_command("oto gardırop", &mut design, &[]);
        assert!(r7.handled && r7.modified_design);
        assert!(!design.cabinets.is_empty());

        // 8. 120 degree room (EN)
        let r8 = execute_copilot_command("120 degree room", &mut design, &[]);
        assert!(r8.handled && r8.modified_design);
        assert!(design.walls.len() >= 3);
    }
}
