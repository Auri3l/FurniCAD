use super::i18n::tr;
use super::types::*;
use std::fmt::Write;

/// Offsets a closed 2D polygon outward by `offset` (mm) using miter-clamped corner joins.
///
/// - Handles both CW and CCW input polygons cleanly by normalizing winding to CCW so
///   the offset ALWAYS expands outward away from the finished part.
/// - Clamps sharp miter spikes so no offset vertex moves farther than `2.5 * offset.abs()`
///   from its source vertex.
pub fn offset_closed_polygon_outward(pts: &[(f32, f32)], offset: f32) -> Vec<(f32, f32)> {
    // Strip consecutive near-duplicate vertices and closing duplicate.
    let mut clean: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
    for &(x, y) in pts {
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        if let Some(&(px, py)) = clean.last() {
            if (x - px).hypot(y - py) < 1e-4 {
                continue;
            }
        }
        clean.push((x, y));
    }
    while clean.len() >= 2 {
        let first = clean[0];
        let last = *clean.last().unwrap();
        if (last.0 - first.0).hypot(last.1 - first.1) < 1e-4 {
            clean.pop();
        } else {
            break;
        }
    }

    if clean.len() < 3 || !offset.is_finite() || offset.abs() <= 1e-5 {
        return clean;
    }

    // Compute shoelace signed area * 2; normalize to CCW (positive area) so outward
    // edge normals are uniformly `(uy, -ux)` for every directed edge.
    let mut signed_area2 = 0.0_f32;
    for i in 0..clean.len() {
        let a = clean[i];
        let b = clean[(i + 1) % clean.len()];
        signed_area2 += a.0 * b.1 - b.0 * a.1;
    }
    if signed_area2.abs() < 1e-6 {
        return clean;
    }
    if signed_area2 < 0.0 {
        clean.reverse();
    }

    let n = clean.len();
    let max_miter = 2.5 * offset.abs();
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let prev = clean[(i + n - 1) % n];
        let curr = clean[i];
        let next = clean[(i + 1) % n];

        let e1x = curr.0 - prev.0;
        let e1y = curr.1 - prev.1;
        let e2x = next.0 - curr.0;
        let e2y = next.1 - curr.1;
        let l1 = e1x.hypot(e1y);
        let l2 = e2x.hypot(e2y);
        if l1 < 1e-5 || l2 < 1e-5 {
            out.push(curr);
            continue;
        }

        // CCW outward unit normals (to the right of directed edge)
        let n1 = (e1y / l1, -e1x / l1);
        let n2 = (e2y / l2, -e2x / l2);

        let dot = (n1.0 * n2.0 + n1.1 * n2.1).clamp(-1.0, 1.0);
        let denom = 1.0 + dot;

        if denom <= 1e-5 {
            // Nearly 180-degree hairpin reversal: emit a clean flat bevel at distance `offset`.
            out.push((curr.0 + n1.0 * offset, curr.1 + n1.1 * offset));
            out.push((curr.0 + n2.0 * offset, curr.1 + n2.1 * offset));
            continue;
        }

        let scale = offset / denom;
        let mut mx = (n1.0 + n2.0) * scale;
        let mut my = (n1.1 + n2.1) * scale;
        let mlen = mx.hypot(my);
        if mlen > max_miter && mlen > 1e-6 {
            let clamp = max_miter / mlen;
            mx *= clamp;
            my *= clamp;
        }
        out.push((curr.0 + mx, curr.1 + my));
    }

    out
}

pub fn export_sheet_dxf(sheet: &NestedSheet) -> String {
    let mut s = String::with_capacity(8192);
    let _ = write!(s, "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    let _ = write!(s, "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n70\n5\n");
    let cut_layer = format!("KESIM_DIS_Z{:.0}", sheet.thickness);
    for (name, col) in [("PLAKA_SINIR", 8), (cut_layer.as_str(), 7), ("KANAL_W8_Z8", 3), ("DELIK", 1), ("ETIKET", 2)] {
        let _ = write!(s, "0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\nCONTINUOUS\n", name, col);
    }
    let _ = write!(s, "0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");

    let rect = |s: &mut String, layer: &str, x: f32, y: f32, w: f32, h: f32| {
        let _ = write!(s, "0\nPOLYLINE\n8\n{}\n66\n1\n70\n1\n", layer);
        for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            let _ = write!(s, "0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n", layer, px, py);
        }
        let _ = write!(s, "0\nSEQEND\n");
    };
    rect(&mut s, "PLAKA_SINIR", 0.0, 0.0, sheet.sheet_width, sheet.sheet_height);
    for p in &sheet.placements {
        if p.contour.len() >= 3 {
            let _ = write!(s, "0\nPOLYLINE\n8\n{}\n66\n1\n70\n1\n", cut_layer);
            for pt in &p.contour {
                let (wx, wy) = if p.rotated { (p.x + pt.y, p.y + pt.x) } else { (p.x + pt.x, p.y + pt.y) };
                let _ = write!(s, "0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n", cut_layer, wx, wy);
            }
            let _ = write!(s, "0\nSEQEND\n");
        } else {
            rect(&mut s, &cut_layer, p.x, p.y, p.width, p.height);
        }
        for op in &p.ops {
            let (ox, oy) = if p.rotated { (p.x + op.y, p.y + op.x) } else { (p.x + op.x, p.y + op.y) };
            if op.op_type == DrillingType::Groove {
                let (ox2, oy2) = if p.rotated { (p.x + op.y2, p.y + op.x2) } else { (p.x + op.x2, p.y + op.y2) };
                let _ = write!(s, "0\nLINE\n8\nKANAL_W8_Z8\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n", ox, oy, ox2, oy2);
            } else if op.diameter > 0.0 {
                let _ = write!(s, "0\nCIRCLE\n8\nDELIK_D{:.0}_Z{:.0}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n{:.2}\n", op.diameter, op.depth, ox, oy, op.diameter * 0.5);
            }
        }
        let _ = write!(s, "0\nTEXT\n8\nETIKET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n18.0\n1\n{} {:.0}x{:.0}\n", p.x + 15.0, p.y + p.height * 0.5, p.part_code, p.width, p.height);
    }
    let _ = write!(s, "0\nENDSEC\n0\nEOF\n");
    s
}

pub fn export_sheet_gcode(sheet: &NestedSheet, tools: &[CncTool], cfg: &CncSettings) -> (String, f32, f32) {
    let mut s = String::with_capacity(16384);
    let get_tool = |num: i32, d: f32, f: f32, rpm: i32| -> CncTool {
        tools.iter().find(|t| t.tool_number == num).cloned().unwrap_or(CncTool {
            id: format!("t{}", num), tool_number: num, name: format!("T{}", num),
            tool_type: 0, diameter: d, spindle_rpm: rpm, feed_rate: f, plunge_rate: 1000.0, step_down: 6.5,
        })
    };
    let cut_t = get_tool(cfg.cut_tool_no, 8.0, 4500.0, 18000);
    let grv_t = get_tool(cfg.groove_tool_no, 8.0, 3500.0, 16000);
    let drl_t = get_tool(cfg.drill_tool_no, 8.0, 1500.0, 12000);
    let is_mach3 = cfg.post_processor == 1;
    let mut total_mm = 0.0_f32;
    let mut est_min = 0.0_f32;

    let _ = writeln!(s, "( AtolyeCAD Rust - 3 Eksen CNC G-Kodu - {} )", if is_mach3 { "MACH3" } else { "GRBL" });
    let _ = writeln!(s, "( Plaka #{}: {} {:.0}x{:.0}x{:.0}mm )", sheet.sheet_index, sheet.material_name, sheet.sheet_width, sheet.sheet_height, sheet.thickness);
    let _ = writeln!(s, "G21\nG90\nG17");
    if is_mach3 { let _ = writeln!(s, "G40 G49 G80"); }
    let _ = writeln!(s, "G0 Z{:.2}", cfg.safe_z);

    // Drilling
    let mut drl_on = false;
    for p in &sheet.placements {
        for op in p.ops.iter().filter(|o| o.op_type != DrillingType::Groove && o.diameter > 0.0) {
            if !drl_on {
                if is_mach3 { let _ = writeln!(s, "M5\nT{} M6\nG43 H{}", drl_t.tool_number, drl_t.tool_number); }
                let _ = writeln!(s, "M3 S{}\nG4 P2.0", drl_t.spindle_rpm);
                drl_on = true;
            }
            let (ox, oy) = if p.rotated { (p.x + op.y, p.y + op.x) } else { (p.x + op.x, p.y + op.y) };
            let dep = op.depth.min(sheet.thickness + cfg.cut_through_extra);
            let _ = writeln!(s, "G0 X{:.2} Y{:.2}\nG0 Z{:.2}\nG1 Z-{:.2} F{:.0}\nG0 Z{:.2}", ox, oy, cfg.clearance_z, dep, drl_t.plunge_rate, cfg.safe_z);
            est_min += 0.04;
        }
    }

    // Grooving
    let mut grv_on = false;
    for p in &sheet.placements {
        for op in p.ops.iter().filter(|o| o.op_type == DrillingType::Groove) {
            if !grv_on {
                if is_mach3 { let _ = writeln!(s, "M5\nT{} M6\nG43 H{}", grv_t.tool_number, grv_t.tool_number); }
                let _ = writeln!(s, "M3 S{}\nG4 P2.0", grv_t.spindle_rpm);
                grv_on = true;
            }
            let (x1, y1) = if p.rotated { (p.x + op.y, p.y + op.x) } else { (p.x + op.x, p.y + op.y) };
            let (x2, y2) = if p.rotated { (p.x + op.y2, p.y + op.x2) } else { (p.x + op.x2, p.y + op.y2) };
            let _ = writeln!(s, "G0 X{:.2} Y{:.2}\nG0 Z{:.2}\nG1 Z-{:.2} F{:.0}\nG1 X{:.2} Y{:.2} F{:.0}\nG0 Z{:.2}", x1, y1, cfg.clearance_z, op.depth, grv_t.plunge_rate, x2, y2, grv_t.feed_rate, cfg.safe_z);
            let len = (x2 - x1).hypot(y2 - y1);
            total_mm += len;
            est_min += len / grv_t.feed_rate + 0.05;
        }
    }

    // Outer perimeter
    if !sheet.placements.is_empty() {
        if is_mach3 { let _ = writeln!(s, "M5\nT{} M6\nG43 H{}", cut_t.tool_number, cut_t.tool_number); }
        let _ = writeln!(s, "M3 S{}\nG4 P2.0", cut_t.spindle_rpm);
        let total_dep = sheet.thickness + cfg.cut_through_extra;
        let passes = (total_dep / cut_t.step_down.max(1.0)).ceil().max(1.0) as usize;
        let r = cut_t.diameter * 0.5;

        for p in &sheet.placements {
            let path: Vec<(f32, f32)> = if p.contour.len() >= 3 {
                let world_pts: Vec<(f32, f32)> = p
                    .contour
                    .iter()
                    .map(|pt| {
                        if p.rotated {
                            (p.x + pt.y, p.y + pt.x)
                        } else {
                            (p.x + pt.x, p.y + pt.y)
                        }
                    })
                    .collect();
                offset_closed_polygon_outward(&world_pts, r)
            } else {
                vec![(p.x - r, p.y - r), (p.x + p.width + r, p.y - r), (p.x + p.width + r, p.y + p.height + r), (p.x - r, p.y + p.height + r)]
            };
            if path.len() < 3 {
                continue;
            }
            let _ = writeln!(s, "( {} - {} )", p.part_code, p.part_name);
            let _ = writeln!(s, "G0 X{:.2} Y{:.2}\nG0 Z{:.2}", path[0].0, path[0].1, cfg.clearance_z);
            for pass in 1..=passes {
                let z = -(total_dep * pass as f32 / passes as f32);
                let _ = writeln!(s, "G1 Z{:.2} F{:.0}", z, cut_t.plunge_rate);
                for k in 1..=path.len() {
                    let prev = path[k - 1];
                    let curr = path[k % path.len()];
                    let sl = (curr.0 - prev.0).hypot(curr.1 - prev.1);
                    if pass == passes && cfg.use_tabs && sl > cfg.tab_width * 4.0 {
                        let (mx, my) = ((prev.0 + curr.0) * 0.5, (prev.1 + curr.1) * 0.5);
                        let (ux, uy) = ((curr.0 - prev.0) / sl, (curr.1 - prev.1) / sl);
                        let ht = cfg.tab_width * 0.5;
                        let tz = (z + cfg.tab_height).min(-0.5);
                        let _ = writeln!(s, "G1 X{:.2} Y{:.2} F{:.0}\nG1 Z{:.2} F{:.0}\nG1 X{:.2} Y{:.2} F{:.0}\nG1 Z{:.2} F{:.0}",
                                         mx - ux * ht, my - uy * ht, cut_t.feed_rate, tz, cut_t.plunge_rate, mx + ux * ht, my + uy * ht, cut_t.feed_rate, z, cut_t.plunge_rate);
                    }
                    let _ = writeln!(s, "G1 X{:.2} Y{:.2} F{:.0}", curr.0, curr.1, cut_t.feed_rate);
                    total_mm += sl;
                    est_min += sl / cut_t.feed_rate;
                }
            }
            let _ = writeln!(s, "G0 Z{:.2}", cfg.safe_z);
        }
    }
    let _ = writeln!(s, "M5\nG0 Z{:.2}\nG0 X0.00 Y0.00\nM30", cfg.safe_z);
    (s, est_min.max(1.0), total_mm)
}

pub fn export_cutlist_csv(parts: &[CutPart]) -> String {
    let clean = |v: &str| v.replace(';', ",").replace(['\r', '\n'], " ");
    let mut s = String::from(tr(
        "\u{FEFF}Kod;Modul;Parca;Malzeme;Kalinlik;Net Boy;Net En;Kesim Boy;Kesim En;Adet;Ust Bant;Alt Bant;Sol Bant;Sag Bant;Delik;Not\n",
        "\u{FEFF}Code;Module;Part;Material;Thickness;Net Length;Net Width;Cut Length;Cut Width;Qty;Top Band;Bottom Band;Left Band;Right Band;Drills;Notes\n",
    ));
    for p in parts {
        let _ = writeln!(s, "{};{};{};{};{:.1};{:.1};{:.1};{:.1};{:.1};{};{:.1};{:.1};{:.1};{:.1};{};{}",
            clean(&p.code), clean(&p.module_name), clean(&p.name), clean(&p.material_name), p.thickness,
            p.net_length, p.net_width, p.cut_length, p.cut_width, p.quantity,
            p.edge_banding.top, p.edge_banding.bottom, p.edge_banding.left, p.edge_banding.right, p.ops.len(), clean(&p.notes));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::i18n::{AppLang, LangGuard};

    fn bbox(pts: &[(f32, f32)]) -> (f32, f32, f32, f32) {
        let mut x0 = f32::MAX;
        let mut y0 = f32::MAX;
        let mut x1 = f32::MIN;
        let mut y1 = f32::MIN;
        for &(x, y) in pts {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        (x0, y0, x1, y1)
    }

    fn signed_area(pts: &[(f32, f32)]) -> f32 {
        let mut s = 0.0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            s += a.0 * b.1 - b.0 * a.1;
        }
        s * 0.5
    }

    #[test]
    fn test_offset_closed_polygon_outward_expands_rect_and_angled_l_corner() {
        let r = 4.0_f32;

        // 1. CCW rectangle -> expands outward by exactly r on all 4 sides
        let rect_ccw = vec![(10.0, 20.0), (110.0, 20.0), (110.0, 80.0), (10.0, 80.0)];
        let off_ccw = offset_closed_polygon_outward(&rect_ccw, r);
        assert_eq!(off_ccw.len(), 4);
        let (x0, y0, x1, y1) = bbox(&off_ccw);
        assert!((x0 - 6.0).abs() < 1e-3);
        assert!((y0 - 16.0).abs() < 1e-3);
        assert!((x1 - 114.0).abs() < 1e-3);
        assert!((y1 - 84.0).abs() < 1e-3);
        assert!(signed_area(&off_ccw) > signed_area(&rect_ccw));

        // 2. CW (reversed) rectangle -> ALSO expands outward (never shrinks inward!)
        let mut rect_cw = rect_ccw.clone();
        rect_cw.reverse();
        let off_cw = offset_closed_polygon_outward(&rect_cw, r);
        assert_eq!(off_cw.len(), 4);
        let (cx0, cy0, cx1, cy1) = bbox(&off_cw);
        assert!((cx0 - 6.0).abs() < 1e-3);
        assert!((cy0 - 16.0).abs() < 1e-3);
        assert!((cx1 - 114.0).abs() < 1e-3);
        assert!((cy1 - 84.0).abs() < 1e-3);
        assert!(signed_area(&off_cw) > 0.0, "normalized winding must be CCW");

        // 3. L-shape with concave re-entrant corner (40,40) + 45-degree angled corner
        let l_angled = vec![
            (0.0, 0.0),
            (100.0, 0.0),
            (100.0, 40.0),
            (50.0, 40.0),
            (40.0, 50.0),
            (40.0, 100.0),
            (0.0, 100.0),
        ];
        let off_l = offset_closed_polygon_outward(&l_angled, r);
        assert_eq!(off_l.len(), l_angled.len());
        let (lx0, ly0, lx1, ly1) = bbox(&off_l);
        assert!((lx0 - (-r)).abs() < 1e-3);
        assert!((ly0 - (-r)).abs() < 1e-3);
        assert!((lx1 - (100.0 + r)).abs() < 1e-3);
        assert!((ly1 - (100.0 + r)).abs() < 1e-3);
        assert!(
            signed_area(&off_l) > signed_area(&l_angled),
            "offset L-corner area must expand outward"
        );
        // Concave chamfer vertices (50,40) and (40,50) must shift outward into the empty notch (+x, +y)
        assert!(off_l[3].1 > 40.0 + r - 0.1, "inner horizontal edge must shift +r into notch");
        assert!(off_l[4].0 > 40.0 + r - 0.1, "inner vertical edge must shift +r into notch");

        // 4. Sharp acute spike (~11 deg apex) must clamp miter spike to <= 2.5 * offset
        let sharp = vec![(0.0, -5.0), (100.0, 0.0), (0.0, 5.0)];
        let off_sharp = offset_closed_polygon_outward(&sharp, r);
        assert_eq!(off_sharp.len(), 3);
        let apex_dist = (off_sharp[1].0 - 100.0).hypot(off_sharp[1].1 - 0.0);
        assert!(
            apex_dist <= 2.5 * r + 1e-3,
            "miter spike {} exceeded 2.5 * offset ({})",
            apex_dist,
            2.5 * r
        );
        assert!(off_sharp[1].0 > 100.0, "clamped apex must still expand outward");
    }

    #[test]
    fn test_export_sheet_gcode_grbl_and_mach3_with_angled_contour_kerf_and_drills() {
        let sheet = NestedSheet {
            sheet_index: 1,
            material_id: "mat_mese_mdf".into(),
            material_name: "18mm Meşe MDFLAM".into(),
            thickness: 18.0,
            sheet_width: 2100.0,
            sheet_height: 2800.0,
            trim_margin: 10.0,
            kerf: 8.0,
            placements: vec![PlacedPart {
                part_code: "KOSE-1".into(),
                part_name: "L-Köşe Üst Tabla".into(),
                x: 50.0,
                y: 60.0,
                width: 600.0,
                height: 600.0,
                rotated: true, // Exercises CW-flipped contour via (y, x) swap!
                thickness: 18.0,
                ops: vec![
                    DrillingOperation {
                        id: "d1".into(),
                        op_type: DrillingType::MinifixCam,
                        x: 100.0,
                        y: 120.0,
                        x2: 0.0,
                        y2: 0.0,
                        diameter: 15.0,
                        width: 0.0,
                        depth: 13.0,
                        label: "Minifix".into(),
                    },
                    DrillingOperation {
                        id: "g1".into(),
                        op_type: DrillingType::Groove,
                        x: 20.0,
                        y: 20.0,
                        x2: 500.0,
                        y2: 20.0,
                        diameter: 8.0,
                        width: 8.0,
                        depth: 8.0,
                        label: "Arkalık Kanal".into(),
                    },
                ],
                contour: vec![
                    Point2D { x: 0.0, y: 0.0 },
                    Point2D { x: 600.0, y: 0.0 },
                    Point2D { x: 600.0, y: 300.0 },
                    Point2D { x: 350.0, y: 300.0 },
                    Point2D { x: 300.0, y: 350.0 },
                    Point2D { x: 300.0, y: 600.0 },
                    Point2D { x: 0.0, y: 600.0 },
                ],
            }],
            used_area_mm2: 270000.0,
            utilization_pct: 4.6,
            waste_pct: 95.4,
        };

        let tools = vec![
            CncTool { id: "t1".into(), tool_number: 1, name: "8mm Cut".into(), tool_type: 0, diameter: 8.0, spindle_rpm: 18000, feed_rate: 4500.0, plunge_rate: 1200.0, step_down: 6.5 },
            CncTool { id: "t2".into(), tool_number: 2, name: "8mm Groove".into(), tool_type: 2, diameter: 8.0, spindle_rpm: 16000, feed_rate: 3500.0, plunge_rate: 1000.0, step_down: 8.0 },
            CncTool { id: "t3".into(), tool_number: 3, name: "8mm Drill".into(), tool_type: 1, diameter: 8.0, spindle_rpm: 12000, feed_rate: 1500.0, plunge_rate: 900.0, step_down: 12.0 },
        ];

        // GRBL post-processor (with tabs enabled)
        let cfg_grbl = CncSettings {
            post_processor: 0,
            use_tabs: true,
            ..Default::default()
        };
        let (grbl, est_grbl, mm_grbl) = export_sheet_gcode(&sheet, &tools, &cfg_grbl);
        assert!(grbl.contains("GRBL"));
        assert!(grbl.contains("G21\nG90\nG17"));
        assert!(!grbl.contains("G43 H"), "GRBL must not emit Mach3 G43 H");
        assert!(grbl.contains("M30"));
        assert!(est_grbl >= 1.0 && mm_grbl > 1000.0);

        // Rotated drill at (50 + 120, 60 + 100) = (170.00, 160.00)
        assert!(grbl.contains("G0 X170.00 Y160.00"), "rotated drill coords missing");
        // Rotated groove from (50 + 20, 60 + 20) to (50 + 20, 60 + 500)
        assert!(grbl.contains("G0 X70.00 Y80.00"), "groove start missing");
        assert!(grbl.contains("G1 X70.00 Y560.00"), "groove end missing");

        // Kerf offset verification: tool_d = 8.0 => r = 4.0.
        // World contour spans X in [50..650], Y in [60..660].
        // Outward kerf-compensated perimeter MUST hit X=46.00, Y=56.00 and X=654.00, Y=664.00!
        assert!(
            grbl.contains("X46.00 Y56.00"),
            "custom contour must be kerf-offset outward to (46.00, 56.00)"
        );
        assert!(
            grbl.contains("X654.00 Y664.00") || grbl.contains("X654.00 Y364.00") || grbl.contains("X354.00 Y664.00"),
            "custom contour outer edges must expand by +r=4.0mm"
        );

        // Mach3 post-processor
        let cfg_mach3 = CncSettings {
            post_processor: 1,
            use_tabs: false,
            ..Default::default()
        };
        let (mach3, est_m3, mm_m3) = export_sheet_gcode(&sheet, &tools, &cfg_mach3);
        assert!(mach3.contains("MACH3"));
        assert!(mach3.contains("G40 G49 G80"));
        assert!(mach3.contains("T3 M6\nG43 H3"), "Mach3 drill tool change missing");
        assert!(mach3.contains("T2 M6\nG43 H2"), "Mach3 groove tool change missing");
        assert!(mach3.contains("T1 M6\nG43 H1"), "Mach3 cut tool change missing");
        assert!(est_m3 >= 1.0 && mm_m3 > 1000.0);
    }

    #[test]
    fn test_export_sheet_dxf_layers_and_bilingual_cutlist_csv() {
        let sheet = NestedSheet {
            sheet_index: 1,
            material_id: "mat_beyaz_sunta".into(),
            material_name: "18mm Beyaz Suntalam".into(),
            thickness: 18.0,
            sheet_width: 2100.0,
            sheet_height: 2800.0,
            trim_margin: 10.0,
            kerf: 4.0,
            placements: vec![
                PlacedPart {
                    part_code: "P-01".into(),
                    part_name: "Yan Dikme".into(),
                    x: 10.0,
                    y: 10.0,
                    width: 720.0,
                    height: 560.0,
                    rotated: false,
                    thickness: 18.0,
                    ops: vec![
                        DrillingOperation {
                            id: "h1".into(),
                            op_type: DrillingType::HingeCup,
                            x: 100.0,
                            y: 22.0,
                            x2: 0.0,
                            y2: 0.0,
                            diameter: 35.0,
                            width: 0.0,
                            depth: 13.0,
                            label: "Menteşe".into(),
                        },
                        DrillingOperation {
                            id: "k1".into(),
                            op_type: DrillingType::Groove,
                            x: 0.0,
                            y: 540.0,
                            x2: 720.0,
                            y2: 540.0,
                            diameter: 8.0,
                            width: 8.0,
                            depth: 8.0,
                            label: "Kanal".into(),
                        },
                    ],
                    contour: vec![],
                },
                PlacedPart {
                    part_code: "OZL-1".into(),
                    part_name: "Üçgen Raf".into(),
                    x: 800.0,
                    y: 10.0,
                    width: 300.0,
                    height: 300.0,
                    rotated: false,
                    thickness: 18.0,
                    ops: vec![],
                    contour: vec![
                        Point2D { x: 0.0, y: 0.0 },
                        Point2D { x: 300.0, y: 0.0 },
                        Point2D { x: 0.0, y: 300.0 },
                    ],
                },
            ],
            used_area_mm2: 448200.0,
            utilization_pct: 7.6,
            waste_pct: 92.4,
        };

        let dxf = export_sheet_dxf(&sheet);
        assert!(dxf.contains("$INSUNITS"));
        assert!(dxf.contains("PLAKA_SINIR"));
        assert!(dxf.contains("KESIM_DIS_Z18"));
        assert!(dxf.contains("KANAL_W8_Z8"));
        assert!(dxf.contains("DELIK_D35_Z13"));
        assert!(dxf.contains("ETIKET"));
        assert!(dxf.contains("POLYLINE"));
        assert!(dxf.contains("CIRCLE"));
        assert!(dxf.contains("LINE"));
        assert!(dxf.contains("TEXT"));
        assert!(dxf.contains("P-01 720x560"));
        assert!(dxf.trim_end().ends_with("EOF"));

        let parts = vec![CutPart {
            id: "cp1".into(),
            code: "M1-P1".into(),
            module_id: "m1".into(),
            module_name: "Alt;Dolap".into(),
            name: "Sol Yan".into(),
            material_id: "mat_beyaz_sunta".into(),
            material_name: "18mm Beyaz".into(),
            thickness: 18.0,
            net_length: 720.0,
            net_width: 560.0,
            cut_length: 718.4,
            cut_width: 558.4,
            quantity: 2,
            grain: GrainDirection::Length,
            edge_banding: EdgeBandingSpec { top: 0.8, bottom: 0.8, left: 0.0, right: 0.4 },
            edge_band_id: "band_antrasit_08".into(),
            ops: vec![],
            contour: vec![],
            is_custom_solid: false,
            notes: "Not; satır1\nsatır2".into(),
        }];

        {
            let _tr_guard = LangGuard::new(AppLang::Tr);
            let csv_tr = export_cutlist_csv(&parts);
            assert!(csv_tr.starts_with("\u{FEFF}Kod;Modul;Parca;Malzeme;Kalinlik;"));
            assert!(csv_tr.contains("M1-P1;Alt,Dolap;Sol Yan;18mm Beyaz;18.0;720.0;560.0;718.4;558.4;2;0.8;0.8;0.0;0.4;0;Not, satır1 satır2"));
        }
        {
            let _en_guard = LangGuard::new(AppLang::En);
            let csv_en = export_cutlist_csv(&parts);
            assert!(csv_en.starts_with("\u{FEFF}Code;Module;Part;Material;Thickness;"));
            assert!(csv_en.contains("M1-P1;Alt,Dolap;Sol Yan;"));
        }
    }
}
