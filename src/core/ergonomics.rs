use crate::core::i18n::is_en;
use crate::core::room_engine::{cabinet_world_aabb, Aabb3D};
use crate::core::types::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErgonomicsIssue {
    /// `"error"`, `"warning"`, or `"info"`.
    pub severity: String,
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ErgonomicsReport {
    pub score: u8,
    /// `[sink_to_hob, hob_to_fridge, fridge_to_sink]` in mm when all 3 zones exist.
    pub work_triangle_legs_mm: Option<[f32; 3]>,
    pub work_triangle_perimeter_mm: Option<f32>,
    pub issues: Vec<ErgonomicsIssue>,
    pub passed_checks: Vec<String>,
}

fn aabb_center_xz(bb: &Aabb3D) -> (f32, f32) {
    ((bb.min_x + bb.max_x) * 0.5, (bb.min_z + bb.max_z) * 0.5)
}

fn aabb_xz_gap(a: &Aabb3D, b: &Aabb3D) -> f32 {
    let dx = (a.min_x - b.max_x).max(b.min_x - a.max_x).max(0.0);
    let dz = (a.min_z - b.max_z).max(b.min_z - a.max_z).max(0.0);
    dx.hypot(dz)
}

fn aabb_xz_overlaps(a: &Aabb3D, b: &Aabb3D) -> bool {
    a.max_x > b.min_x + 20.0
        && a.min_x < b.max_x - 20.0
        && a.max_z > b.min_z + 20.0
        && a.min_z < b.max_z - 20.0
}

fn angle_diff_deg(a: f32, b: f32) -> f32 {
    ((a - b + 540.0) % 360.0 - 180.0).abs()
}

/// Runs an NKBA (National Kitchen & Bath Association) kitchen ergonomics & work-triangle audit
/// on the given `RoomDesign`, returning a 0..=100 score, exact triangle legs, issues, and passed checks.
pub fn audit_room_ergonomics(design: &RoomDesign) -> ErgonomicsReport {
    let en = is_en();
    let mut score: i32 = 100;
    let mut issues: Vec<ErgonomicsIssue> = Vec::new();
    let mut passed_checks: Vec<String> = Vec::new();

    let cab_bbs: Vec<(&CabinetModule, Aabb3D)> = design
        .cabinets
        .iter()
        .map(|c| (c, cabinet_world_aabb(c)))
        .collect();

    let sink = cab_bbs
        .iter()
        .find(|(c, _)| c.category == CabinetCategory::Sink || c.appliance == ApplianceType::Sink);
    let hob = cab_bbs
        .iter()
        .find(|(c, _)| c.category == CabinetCategory::Hob || c.appliance == ApplianceType::Hob);
    let fridge = cab_bbs
        .iter()
        .find(|(c, _)| c.category == CabinetCategory::Fridge || c.appliance == ApplianceType::Fridge);
    let dishwasher = cab_bbs.iter().find(|(c, _)| {
        c.category == CabinetCategory::Dishwasher || c.appliance == ApplianceType::Dishwasher
    });
    let hoods: Vec<&(&CabinetModule, Aabb3D)> = cab_bbs
        .iter()
        .filter(|(c, _)| c.category == CabinetCategory::Hood || c.appliance == ApplianceType::Hood)
        .collect();

    let ct_thick = if design.auto_trim.enabled {
        design.auto_trim.countertop_thickness
    } else {
        0.0
    };

    // 1. NKBA Work Triangle (Sink – Hob – Fridge: each leg 1200..2700mm, sum 4000..7900mm)
    let mut work_triangle_legs_mm = None;
    let mut work_triangle_perimeter_mm = None;

    if let (Some((_, sb)), Some((_, hb)), Some((_, fb))) = (sink, hob, fridge) {
        let sc = aabb_center_xz(sb);
        let hc = aabb_center_xz(hb);
        let fc = aabb_center_xz(fb);
        let d_sh = (sc.0 - hc.0).hypot(sc.1 - hc.1).round();
        let d_hf = (hc.0 - fc.0).hypot(hc.1 - fc.1).round();
        let d_fs = (fc.0 - sc.0).hypot(fc.1 - sc.1).round();
        let perim = (d_sh + d_hf + d_fs).round();
        work_triangle_legs_mm = Some([d_sh, d_hf, d_fs]);
        work_triangle_perimeter_mm = Some(perim);

        let leg_pairs = [
            (d_sh, if en { "Sink-Hob" } else { "Evye-Ocak" }),
            (d_hf, if en { "Hob-Fridge" } else { "Ocak-Buzdolabı" }),
            (d_fs, if en { "Fridge-Sink" } else { "Buzdolabı-Evye" }),
        ];
        let mut all_legs_ok = true;
        let mut leg_penalty = 0i32;
        for (len, label) in leg_pairs {
            if !(1200.0..=2700.0).contains(&len) {
                all_legs_ok = false;
                leg_penalty = (leg_penalty + 8).min(20);
                issues.push(ErgonomicsIssue {
                    severity: "warning".into(),
                    code: "NKBA_TRIANGLE_LEG".into(),
                    message: if en {
                        format!(
                            "Work triangle {} leg is {:.0} mm (NKBA target: 1200-2700 mm).",
                            label, len
                        )
                    } else {
                        format!(
                            "İş üçgeni {} kenarı {:.0} mm (NKBA hedefi: 1200-2700 mm).",
                            label, len
                        )
                    },
                });
            }
        }
        score -= leg_penalty;

        let perim_ok = (4000.0..=7900.0).contains(&perim);
        if !perim_ok {
            score -= 12;
            issues.push(ErgonomicsIssue {
                severity: "warning".into(),
                code: "NKBA_TRIANGLE_PERIMETER".into(),
                message: if en {
                    format!(
                        "Work triangle perimeter is {:.0} mm (NKBA target: 4000-7900 mm).",
                        perim
                    )
                } else {
                    format!(
                        "İş üçgeni çevresi {:.0} mm (NKBA hedefi: 4000-7900 mm).",
                        perim
                    )
                },
            });
        }

        if all_legs_ok && perim_ok {
            passed_checks.push(if en {
                format!("NKBA Work Triangle optimal ({:.0} mm perimeter)", perim)
            } else {
                format!("NKBA İş Üçgeni uygun ({:.0} mm çevre)", perim)
            });
        }
    } else if !design.cabinets.is_empty() {
        let mut missing = Vec::new();
        if sink.is_none() {
            missing.push(if en { "Sink" } else { "Evye" });
        }
        if hob.is_none() {
            missing.push(if en { "Hob" } else { "Ocak" });
        }
        if fridge.is_none() {
            missing.push(if en { "Fridge" } else { "Buzdolabı" });
        }
        if !missing.is_empty() {
            score -= 5;
            issues.push(ErgonomicsIssue {
                severity: "info".into(),
                code: "NKBA_TRIANGLE_INCOMPLETE".into(),
                message: if en {
                    format!(
                        "Work triangle incomplete — missing: {}.",
                        missing.join(", ")
                    )
                } else {
                    format!("İş üçgeni eksik — bulunmayan: {}.", missing.join(", "))
                },
            });
        }
    }

    // 2. Sink – Dishwasher proximity (<= 1200mm)
    if let (Some((_, sb)), Some((_, db))) = (sink, dishwasher) {
        let sc = aabb_center_xz(sb);
        let dc = aabb_center_xz(db);
        let dist = (sc.0 - dc.0).hypot(sc.1 - dc.1).round();
        if dist > 1200.0 {
            score -= 10;
            issues.push(ErgonomicsIssue {
                severity: "warning".into(),
                code: "NKBA_SINK_DISHWASHER".into(),
                message: if en {
                    format!(
                        "Sink to Dishwasher distance is {:.0} mm (recommended <= 1200 mm for plumbing & loading).",
                        dist
                    )
                } else {
                    format!(
                        "Evye–Bulaşık Makinesi mesafesi {:.0} mm (tesisat ve kullanım için <= 1200 mm önerilir).",
                        dist
                    )
                },
            });
        } else {
            passed_checks.push(if en {
                format!("Sink-Dishwasher proximity optimal ({:.0} mm <= 1200 mm)", dist)
            } else {
                format!("Evye–Bulaşık Makinesi yakınlığı uygun ({:.0} mm <= 1200 mm)", dist)
            });
        }
    }

    // 3. Sink – Hob prep landing separation (>= 600mm between appliance cutouts)
    if let (Some((scab, sb)), Some((hcab, hb))) = (sink, hob) {
        let sc = aabb_center_xz(sb);
        let hc = aabb_center_xz(hb);
        let center_dist = (sc.0 - hc.0).hypot(sc.1 - hc.1);
        let sink_cut_half = ((scab.width * 0.66).min(560.0)) * 0.5;
        let hob_cut_half = ((hcab.width * 0.72).min(560.0)) * 0.5;
        let landing = (center_dist - sink_cut_half - hob_cut_half).max(0.0).round();
        if landing < 600.0 {
            score -= 12;
            issues.push(ErgonomicsIssue {
                severity: "warning".into(),
                code: "NKBA_SINK_HOB_LANDING".into(),
                message: if en {
                    format!(
                        "Sink-Hob prep landing zone is {:.0} mm (NKBA recommends >= 600 mm).",
                        landing
                    )
                } else {
                    format!(
                        "Evye–Ocak arası hazırlık mesafesi {:.0} mm (NKBA >= 600 mm önerir).",
                        landing
                    )
                },
            });
        } else {
            passed_checks.push(if en {
                format!("Sink-Hob landing separation OK ({:.0} mm >= 600 mm)", landing)
            } else {
                format!("Evye–Ocak hazırlık mesafesi uygun ({:.0} mm >= 600 mm)", landing)
            });
        }
    }

    // 4. Hob – Hood vertical clearance (>= 650mm from countertop top to hood bottom)
    if let Some((hcab, hb)) = hob {
        let hc = aabb_center_xz(hb);
        let nearest_hood = hoods.iter().min_by(|a, b| {
            let ac = aabb_center_xz(&a.1);
            let bc = aabb_center_xz(&b.1);
            let da = (ac.0 - hc.0).hypot(ac.1 - hc.1);
            let db = (bc.0 - hc.0).hypot(bc.1 - hc.1);
            da.total_cmp(&db)
        });
        if let Some((hood_cab, _)) = nearest_hood {
            let hob_top_y = hcab.y + hcab.height + ct_thick;
            let clearance = (hood_cab.y - hob_top_y).round();
            if clearance < 650.0 {
                score -= 15;
                issues.push(ErgonomicsIssue {
                    severity: "error".into(),
                    code: "NKBA_HOB_HOOD_CLEARANCE".into(),
                    message: if en {
                        format!(
                            "Hob-to-Hood vertical clearance is {:.0} mm (fire/ergonomic minimum >= 650 mm).",
                            clearance
                        )
                    } else {
                        format!(
                            "Ocak–Davlumbaz dikey boşluğu {:.0} mm (güvenlik/ergonomi minimum >= 650 mm).",
                            clearance
                        )
                    },
                });
            } else {
                passed_checks.push(if en {
                    format!("Hob-Hood vertical clearance OK ({:.0} mm >= 650 mm)", clearance)
                } else {
                    format!("Ocak–Davlumbaz yüksekliği uygun ({:.0} mm >= 650 mm)", clearance)
                });
            }
        }
    }

    // 5. Island / Parallel-Wall Walkway Clearance (>= 1000mm)
    let floor_cabs: Vec<&(&CabinetModule, Aabb3D)> = cab_bbs
        .iter()
        .filter(|(c, _)| c.y < 600.0 && c.height >= 400.0 && c.category != CabinetCategory::FillerStrip)
        .collect();
    let mut min_walkway: Option<f32> = None;
    for i in 0..floor_cabs.len() {
        for j in (i + 1)..floor_cabs.len() {
            let (ca, bba) = floor_cabs[i];
            let (cb, bbb) = floor_cabs[j];
            let is_island_pair = (ca.category == CabinetCategory::Island) != (cb.category == CabinetCategory::Island);
            let is_opposing_walls = angle_diff_deg(ca.rotation_y, cb.rotation_y) >= 150.0;
            if !is_island_pair && !is_opposing_walls {
                continue;
            }
            // Check whether they overlap along at least one horizontal axis (meaning they truly face each other across an aisle)
            let x_overlap = bba.max_x.min(bbb.max_x) - bba.min_x.max(bbb.min_x);
            let z_overlap = bba.max_z.min(bbb.max_z) - bba.min_z.max(bbb.min_z);
            if x_overlap < 100.0 && z_overlap < 100.0 {
                continue;
            }
            let gap = aabb_xz_gap(bba, bbb);
            if gap > 10.0 && gap < 3500.0 {
                min_walkway = Some(min_walkway.map_or(gap, |m| m.min(gap)));
            }
        }
    }
    if let Some(mw) = min_walkway {
        let mw_r = mw.round();
        if mw_r < 1000.0 {
            score -= 15;
            issues.push(ErgonomicsIssue {
                severity: "error".into(),
                code: "NKBA_WALKWAY_CLEARANCE".into(),
                message: if en {
                    format!(
                        "Island / opposing-wall walkway is {:.0} mm (minimum >= 1000 mm required).",
                        mw_r
                    )
                } else {
                    format!(
                        "Ada / karşıt duvar geçiş koridoru {:.0} mm (en az >= 1000 mm gerekli).",
                        mw_r
                    )
                },
            });
        } else {
            passed_checks.push(if en {
                format!("Walkway clearance OK ({:.0} mm >= 1000 mm)", mw_r)
            } else {
                format!("Geçiş koridoru genişliği uygun ({:.0} mm >= 1000 mm)", mw_r)
            });
        }
    }

    // 6. Base-to-Upper Ergonomic Clearance (>= 500mm from countertop top to upper cabinet bottom)
    let mut min_bu_clearance: Option<f32> = None;
    for (ucab, ubb) in &cab_bbs {
        if !ucab.category.is_wall_hung() || ucab.category == CabinetCategory::Hood {
            continue;
        }
        for (bcab, bbb) in &cab_bbs {
            if !bcab.category.is_base_countertop() {
                continue;
            }
            if !aabb_xz_overlaps(ubb, bbb) {
                continue;
            }
            let ct_top_y = bcab.y + bcab.height + ct_thick;
            let clear = ucab.y - ct_top_y;
            min_bu_clearance = Some(min_bu_clearance.map_or(clear, |m| m.min(clear)));
        }
    }
    if let Some(bu) = min_bu_clearance {
        let bu_r = bu.round();
        if bu_r < 500.0 {
            score -= 10;
            issues.push(ErgonomicsIssue {
                severity: "warning".into(),
                code: "NKBA_BASE_UPPER_CLEARANCE".into(),
                message: if en {
                    format!(
                        "Countertop-to-Upper cabinet clearance is {:.0} mm (NKBA minimum >= 500 mm).",
                        bu_r
                    )
                } else {
                    format!(
                        "Tezgah–Üst dolap arası mesafe {:.0} mm (ergonomik minimum >= 500 mm).",
                        bu_r
                    )
                },
            });
        } else {
            passed_checks.push(if en {
                format!("Countertop-to-Upper clearance OK ({:.0} mm >= 500 mm)", bu_r)
            } else {
                format!("Tezgah–Üst dolap mesafesi uygun ({:.0} mm >= 500 mm)", bu_r)
            });
        }
    }

    ErgonomicsReport {
        score: score.clamp(0, 100) as u8,
        work_triangle_legs_mm,
        work_triangle_perimeter_mm,
        issues,
        passed_checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::i18n::{AppLang, LangGuard};
    use crate::core::room_engine::{create_room_template, RoomShape};

    fn make_cab(id: &str, cat: CabinetCategory, x: f32, z: f32) -> CabinetModule {
        create_cabinet_from_preset(
            id,
            cat,
            x,
            z,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        )
    }

    #[test]
    fn test_ergonomics_optimal_kitchen_scores_100() {
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::L, 4200.0, 3400.0, 2700.0);

        // Sink at (100, 75), Dishwasher right next to it at (900, 75), Hob at (2000, 75),
        // Fridge on left wall at (75, 2400) rot=90 (spans z=1620..2400, x=75..695) -> optimal NKBA triangle!
        let sink = make_cab("s1", CabinetCategory::Sink, 100.0, 75.0);
        let dw = make_cab("dw1", CabinetCategory::Dishwasher, 900.0, 75.0);
        let hob = make_cab("h1", CabinetCategory::Hob, 2000.0, 75.0);
        let mut fridge = make_cab("f1", CabinetCategory::Fridge, 75.0, 2400.0);
        fridge.rotation_y = 90.0;
        let wall = make_cab("w1", CabinetCategory::Wall, 100.0, 75.0); // y=1460 -> 1460-858 = 602mm >= 500
        let hood = make_cab("hd1", CabinetCategory::Hood, 2000.0, 75.0); // y=1660 -> 1660-858 = 802mm >= 650
        let mut island = make_cab("isl", CabinetCategory::Island, 1800.0, 1900.0);
        island.width = 1600.0;
        island.bar_overhang_mm = 200.0; // gap to north wall = 1065mm, gap to fridge = 1087mm (>= 1000mm)

        design.cabinets = vec![sink, dw, hob, fridge, wall, hood, island];

        let rep = audit_room_ergonomics(&design);
        assert_eq!(rep.score, 100, "optimal kitchen issues: {:?}", rep.issues);
        assert!(rep.work_triangle_legs_mm.is_some());
        assert!(rep.work_triangle_perimeter_mm.unwrap() >= 4000.0);
        assert!(rep.passed_checks.len() >= 5);
    }

    #[test]
    fn test_ergonomics_detects_violations_bilingual() {
        let _en = LangGuard::new(AppLang::En);
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::I, 4000.0, 3000.0, 2700.0);

        // Sink directly touching Hob (landing < 600mm), Hood too low (y=1300 -> 442mm < 650mm),
        // Upper cabinet too low (y=1200 -> 342mm < 500mm), Island too close (gap ~ 500mm < 1000mm),
        // Dishwasher far away (x=2800 -> >1200mm from sink)
        let sink = make_cab("s1", CabinetCategory::Sink, 100.0, 75.0);
        let hob = make_cab("h1", CabinetCategory::Hob, 900.0, 75.0);
        let dw = make_cab("dw1", CabinetCategory::Dishwasher, 2800.0, 75.0);
        let mut hood = make_cab("hd1", CabinetCategory::Hood, 900.0, 75.0);
        hood.y = 1300.0;
        let mut wall = make_cab("w1", CabinetCategory::Wall, 100.0, 75.0);
        wall.y = 1200.0;
        let mut island = make_cab("isl", CabinetCategory::Island, 500.0, 1200.0);
        island.bar_overhang_mm = 0.0;

        design.cabinets = vec![sink, hob, dw, hood, wall, island];
        let rep = audit_room_ergonomics(&design);
        assert!(rep.score < 60, "expected low score, got {}", rep.score);
        let codes: Vec<&str> = rep.issues.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"NKBA_SINK_HOB_LANDING"));
        assert!(codes.contains(&"NKBA_HOB_HOOD_CLEARANCE"));
        assert!(codes.contains(&"NKBA_BASE_UPPER_CLEARANCE"));
        assert!(codes.contains(&"NKBA_WALKWAY_CLEARANCE"));
        assert!(codes.contains(&"NKBA_SINK_DISHWASHER"));
        assert!(rep.issues.iter().any(|i| i.message.contains("clearance") || i.message.contains("landing")));
    }
}
