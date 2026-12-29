#![cfg_attr(not(test), allow(dead_code))]

use super::types::{CncSettings, DrillingFace, DrillingType, NestedSheet};
use serde::{Deserialize, Serialize};

/// Single diagnostic issue detected during CNC digital-twin dry-run verification.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CncDryRunIssue {
    /// `"error"` blocks safe cutting; `"warning"` is advisory.
    pub severity: String,
    pub part_id: String,
    pub message: String,
}

/// Complete collision-checked CNC dry-run simulation report for a nested sheet.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CncDryRunReport {
    pub safe_to_cut: bool,
    pub total_ops: usize,
    pub feed_distance_mm: f32,
    pub rapid_distance_mm: f32,
    pub est_cycle_minutes: f32,
    pub issues: Vec<CncDryRunIssue>,
}

fn rects_overlap(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    if aw <= 0.0 || ah <= 0.0 || bw <= 0.0 || bh <= 0.0 {
        return false;
    }
    !(ax + aw <= bx + 1e-3
        || bx + bw <= ax + 1e-3
        || ay + ah <= by + 1e-3
        || by + bh <= ay + 1e-3)
}

fn point_in_rect(px: f32, py: f32, rx: f32, ry: f32, rw: f32, rh: f32) -> bool {
    rw > 0.0 && rh > 0.0 && px >= rx && px <= rx + rw && py >= ry && py <= ry + rh
}

/// Simulates every drilling, grooving, and perimeter-cutting operation on `sheet` against:
/// - Sheet X/Y bounds (`[0, sheet_width] x [0, sheet_height]`)
/// - Spindle Z-depth limits (`<= sheet.thickness + 2.0 mm`)
/// - Safe/clearance Z heights
/// - Clamp / vacuum-pod exclusion zones `clamp_zones: &[(x, y, w, h)]` (in sheet mm coordinates)
pub fn simulate_sheet_cnc_dry_run(
    sheet: &NestedSheet,
    settings: &CncSettings,
    clamp_zones: &[(f32, f32, f32, f32)],
) -> CncDryRunReport {
    let mut issues: Vec<CncDryRunIssue> = Vec::new();
    let mut total_ops: usize = 0;
    let mut feed_distance_mm: f32 = 0.0;
    let mut rapid_distance_mm: f32 = 0.0;
    let mut drill_count: usize = 0;

    let max_safe_depth = sheet.thickness + 2.0;
    let perim_depth = sheet.thickness + settings.cut_through_extra;

    if settings.safe_z <= settings.clearance_z {
        issues.push(CncDryRunIssue {
            severity: "warning".into(),
            part_id: "SHEET".into(),
            message: format!(
                "Safe Z ({:.1}mm) should be strictly above clearance Z ({:.1}mm)",
                settings.safe_z, settings.clearance_z
            ),
        });
    }
    if settings.clearance_z <= 0.0 {
        issues.push(CncDryRunIssue {
            severity: "error".into(),
            part_id: "SHEET".into(),
            message: format!(
                "Clearance Z ({:.1}mm) must be > 0mm above sheet surface",
                settings.clearance_z
            ),
        });
    }
    if perim_depth > max_safe_depth {
        issues.push(CncDryRunIssue {
            severity: "error".into(),
            part_id: "SHEET".into(),
            message: format!(
                "Perimeter cut depth {:.2}mm exceeds safe spoilboard limit {:.2}mm (thickness + 2.0mm)",
                perim_depth, max_safe_depth
            ),
        });
    }

    let mut cur_x = 0.0_f32;
    let mut cur_y = 0.0_f32;
    let eps = 0.15_f32;

    for p in &sheet.placements {
        // 1. Part bounds against sheet envelope
        if p.x < -eps
            || p.y < -eps
            || p.x + p.width > sheet.sheet_width + eps
            || p.y + p.height > sheet.sheet_height + eps
        {
            issues.push(CncDryRunIssue {
                severity: "error".into(),
                part_id: p.part_code.clone(),
                message: format!(
                    "Part bounds ({:.1},{:.1})..({:.1},{:.1}) exceed sheet {:.0}x{:.0}mm",
                    p.x,
                    p.y,
                    p.x + p.width,
                    p.y + p.height,
                    sheet.sheet_width,
                    sheet.sheet_height
                ),
            });
        }

        // 2. Clamp / vacuum-pod exclusion zone check against part cut footprint
        for (zi, &(cx, cy, cw, ch)) in clamp_zones.iter().enumerate() {
            if rects_overlap(p.x, p.y, p.width, p.height, cx, cy, cw, ch) {
                issues.push(CncDryRunIssue {
                    severity: "error".into(),
                    part_id: p.part_code.clone(),
                    message: format!(
                        "Part cut footprint collides with clamp/pod zone #{} ({:.0},{:.0} {:.0}x{:.0}mm)",
                        zi + 1,
                        cx,
                        cy,
                        cw,
                        ch
                    ),
                });
            }
        }

        // 3. Check custom contour vertices if present
        if p.contour.len() >= 3 {
            for pt in &p.contour {
                let (wx, wy) = if p.rotated {
                    (p.x + pt.y, p.y + pt.x)
                } else {
                    (p.x + pt.x, p.y + pt.y)
                };
                if wx < -eps || wy < -eps || wx > sheet.sheet_width + eps || wy > sheet.sheet_height + eps {
                    issues.push(CncDryRunIssue {
                        severity: "error".into(),
                        part_id: p.part_code.clone(),
                        message: format!(
                            "Custom contour vertex ({:.1},{:.1}) falls outside sheet bounds",
                            wx, wy
                        ),
                    });
                    break;
                }
            }
        }

        // 4. Drilling & grooving operations
        for op in &p.ops {
            if op.face != DrillingFace::Top && op.op_type != DrillingType::Groove {
                continue;
            }
            total_ops += 1;
            let (ox, oy) = if p.rotated {
                (p.x + op.y, p.y + op.x)
            } else {
                (p.x + op.x, p.y + op.y)
            };

            if op.depth > max_safe_depth {
                issues.push(CncDryRunIssue {
                    severity: "error".into(),
                    part_id: p.part_code.clone(),
                    message: format!(
                        "Operation '{}' Z-depth {:.1}mm exceeds limit {:.1}mm",
                        op.label, op.depth, max_safe_depth
                    ),
                });
            }

            if ox < -eps || oy < -eps || ox > sheet.sheet_width + eps || oy > sheet.sheet_height + eps {
                issues.push(CncDryRunIssue {
                    severity: "error".into(),
                    part_id: p.part_code.clone(),
                    message: format!(
                        "Operation '{}' at ({:.1},{:.1}) falls outside sheet bounds",
                        op.label, ox, oy
                    ),
                });
            }

            rapid_distance_mm += (ox - cur_x).hypot(oy - cur_y);
            cur_x = ox;
            cur_y = oy;

            if op.op_type == DrillingType::Groove {
                let (ox2, oy2) = if p.rotated {
                    (p.x + op.y2, p.y + op.x2)
                } else {
                    (p.x + op.x2, p.y + op.y2)
                };
                if ox2 < -eps || oy2 < -eps || ox2 > sheet.sheet_width + eps || oy2 > sheet.sheet_height + eps {
                    issues.push(CncDryRunIssue {
                        severity: "error".into(),
                        part_id: p.part_code.clone(),
                        message: format!(
                            "Groove '{}' endpoint ({:.1},{:.1}) falls outside sheet bounds",
                            op.label, ox2, oy2
                        ),
                    });
                }
                let gx_min = ox.min(ox2);
                let gy_min = oy.min(oy2);
                let gw = (ox - ox2).abs().max(op.width.max(4.0));
                let gh = (oy - oy2).abs().max(op.width.max(4.0));
                for (zi, &(cx, cy, cw, ch)) in clamp_zones.iter().enumerate() {
                    if rects_overlap(gx_min, gy_min, gw, gh, cx, cy, cw, ch) {
                        issues.push(CncDryRunIssue {
                            severity: "error".into(),
                            part_id: p.part_code.clone(),
                            message: format!(
                                "Groove '{}' collides with clamp/pod zone #{}",
                                op.label,
                                zi + 1
                            ),
                        });
                    }
                }
                feed_distance_mm += (ox2 - ox).hypot(oy2 - oy);
                cur_x = ox2;
                cur_y = oy2;
            } else {
                drill_count += 1;
                let r = op.diameter * 0.5;
                for (zi, &(cx, cy, cw, ch)) in clamp_zones.iter().enumerate() {
                    if point_in_rect(ox, oy, cx - r, cy - r, cw + 2.0 * r, ch + 2.0 * r) {
                        issues.push(CncDryRunIssue {
                            severity: "error".into(),
                            part_id: p.part_code.clone(),
                            message: format!(
                                "Drill '{}' at ({:.1},{:.1}) collides with clamp/pod zone #{}",
                                op.label,
                                ox,
                                oy,
                                zi + 1
                            ),
                        });
                    }
                }
            }
        }

        // 5. Perimeter contour pass kinematics
        total_ops += 1;
        rapid_distance_mm += (p.x - cur_x).hypot(p.y - cur_y);
        cur_x = p.x;
        cur_y = p.y;
        let passes = (perim_depth / 6.5).ceil().max(1.0);
        let perim_len = 2.0 * (p.width + p.height);
        feed_distance_mm += perim_len * passes;
    }

    let est_cycle_minutes =
        (feed_distance_mm / 4200.0) + (rapid_distance_mm / 15000.0) + (drill_count as f32 * 0.035);
    let safe_to_cut = !issues.iter().any(|i| i.severity == "error");

    CncDryRunReport {
        safe_to_cut,
        total_ops,
        feed_distance_mm: (feed_distance_mm * 10.0).round() / 10.0,
        rapid_distance_mm: (rapid_distance_mm * 10.0).round() / 10.0,
        est_cycle_minutes: (est_cycle_minutes * 100.0).round() / 100.0,
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::{DrillingOperation, PlacedPart};

    fn sample_sheet() -> NestedSheet {
        NestedSheet {
            sheet_index: 1,
            material_id: "mat_beyaz_sunta".into(),
            material_name: "18mm Beyaz".into(),
            thickness: 18.0,
            sheet_width: 2100.0,
            sheet_height: 2800.0,
            trim_margin: 10.0,
            kerf: 8.0,
            placements: vec![PlacedPart {
                part_code: "M1-P1".into(),
                part_name: "Left Side".into(),
                x: 20.0,
                y: 20.0,
                width: 560.0,
                height: 720.0,
                rotated: false,
                thickness: 18.0,
                ops: vec![
                    DrillingOperation {
                        id: "d1".into(),
                        op_type: DrillingType::MinifixCam,
                        face: DrillingFace::Top,
                        x: 50.0,
                        y: 34.0,
                        x2: 50.0,
                        y2: 34.0,
                        diameter: 15.0,
                        width: 0.0,
                        depth: 13.0,
                        label: "Minifix".into(),
                    },
                    DrillingOperation {
                        id: "g1".into(),
                        op_type: DrillingType::Groove,
                        face: DrillingFace::Top,
                        x: 18.0,
                        y: 10.0,
                        x2: 18.0,
                        y2: 710.0,
                        diameter: 0.0,
                        width: 8.0,
                        depth: 8.0,
                        label: "Back Groove".into(),
                    },
                ],
                contour: vec![],
            }],
            used_area_mm2: 560.0 * 720.0,
            utilization_pct: 6.9,
            waste_pct: 93.1,
            cut_sequence: vec![],
            usable_offcuts: vec![],
            is_offcut_sheet: false,
            offcut_id: None,
        }
    }

    #[test]
    fn test_cnc_dry_run_safe_pass_and_clamp_or_depth_collisions() {
        let sheet = sample_sheet();
        let cfg = CncSettings::default();

        // Clamp safely away from the placed part -> safe_to_cut = true
        let safe_clamps = vec![(1500.0, 2000.0, 120.0, 120.0)];
        let ok_rep = simulate_sheet_cnc_dry_run(&sheet, &cfg, &safe_clamps);
        assert!(ok_rep.safe_to_cut, "expected safe run, issues: {:?}", ok_rep.issues);
        assert_eq!(ok_rep.total_ops, 3);
        assert!(ok_rep.feed_distance_mm > 0.0);
        assert!(ok_rep.est_cycle_minutes > 0.0);

        // Clamp colliding with placed part & drill -> safe_to_cut = false
        let bad_clamps = vec![(50.0, 40.0, 100.0, 100.0)];
        let bad_rep = simulate_sheet_cnc_dry_run(&sheet, &cfg, &bad_clamps);
        assert!(!bad_rep.safe_to_cut);
        assert!(bad_rep.issues.iter().any(|i| i.severity == "error" && i.message.contains("clamp")));

        // Excessive Z cut depth (> thickness + 2.0) -> safe_to_cut = false
        let mut deep_cfg = cfg.clone();
        deep_cfg.cut_through_extra = 5.0;
        let deep_rep = simulate_sheet_cnc_dry_run(&sheet, &deep_cfg, &safe_clamps);
        assert!(!deep_rep.safe_to_cut);
        assert!(deep_rep.issues.iter().any(|i| i.message.contains("spoilboard")));
    }
}
