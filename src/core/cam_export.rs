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
                let layer_prefix = if op.face == DrillingFace::Top { "DELIK" } else { "YAN_DELIK" };
                let _ = write!(s, "0\nCIRCLE\n8\n{}_D{:.0}_Z{:.0}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n{:.2}\n", layer_prefix, op.diameter, op.depth, ox, oy, op.diameter * 0.5);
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

    // Vertical Top-Face Drilling (3-axis router cannot drill horizontal edges)
    let mut drl_on = false;
    for p in &sheet.placements {
        for op in p.ops.iter().filter(|o| o.face == DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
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

/// Returns the part's local (unrotated) dimensions `(length_x, width_y)` matching `op.x`, `op.y`, and `op.face`.
fn part_local_dims(part: &PlacedPart) -> (f32, f32) {
    if part.rotated {
        (part.height, part.width)
    } else {
        (part.width, part.height)
    }
}

fn clean_cnc_comment(text: &str) -> String {
    text.replace(['"', '\r', '\n'], " ")
}

/// Homag / Weeke WoodWOP `.mpr` post-processor (supports Top vertical drills `<102 \BohrVert\>`,
/// 5-face horizontal edge drills `<103 \BohrHoriz\>`, and back grooves `<109 \Nuten\>`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_part_woodwop_mpr(part: &PlacedPart, thickness: f32) -> String {
    let (lp_x, lp_y) = part_local_dims(part);
    let t = thickness.max(1.0);
    let z_mid = t * 0.5;
    let mut s = String::with_capacity(2048);

    let _ = writeln!(s, "[H");
    let _ = writeln!(s, "VERSION=\"4.0 Alpha\"");
    let _ = writeln!(s, "OP=\"1\"");
    let _ = writeln!(s, "FM=\"1\"");
    let _ = writeln!(s, "ML=\"2000\"");
    let _ = writeln!(s, "UF=\"STANDARD\"");
    let _ = writeln!(s, "DN=\"STANDARD\"");
    let _ = writeln!(s, "_BSX={:.2}", lp_x);
    let _ = writeln!(s, "_BSY={:.2}", lp_y);
    let _ = writeln!(s, "_BSZ={:.2}", t);
    let _ = writeln!(s, "[001");
    let _ = writeln!(s, "L=\"{:.2}\"", lp_x);
    let _ = writeln!(s, "KM=\"Part {} - {}\"", clean_cnc_comment(&part.part_code), clean_cnc_comment(&part.part_name));
    let _ = writeln!(s, "B=\"{:.2}\"", lp_y);
    let _ = writeln!(s, "KM=\"Width\"");
    let _ = writeln!(s, "D=\"{:.2}\"", t);
    let _ = writeln!(s, "KM=\"Thickness\"");

    // Workpiece definition
    let _ = writeln!(s, "<100 \\WerkStck\\");
    let _ = writeln!(s, "LA=\"{:.2}\"", lp_x);
    let _ = writeln!(s, "BR=\"{:.2}\"", lp_y);
    let _ = writeln!(s, "DI=\"{:.2}\"", t);
    let _ = writeln!(s, "FNX=\"0\"");
    let _ = writeln!(s, "FNY=\"0\"");
    let _ = writeln!(s, "AX=\"0\"");
    let _ = writeln!(s, "AY=\"0\"");

    // Vertical drills (Top face)
    for op in part.ops.iter().filter(|o| o.face == DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let dep = op.depth.min(t + 1.0);
        let _ = writeln!(s, "<102 \\BohrVert\\");
        let _ = writeln!(s, "XA=\"{:.2}\"", op.x);
        let _ = writeln!(s, "YA=\"{:.2}\"", op.y);
        let _ = writeln!(s, "BM=\"LS\"");
        let _ = writeln!(s, "TI=\"{:.2}\"", dep);
        let _ = writeln!(s, "DU=\"{:.2}\"", op.diameter);
        let _ = writeln!(s, "AN=\"1\"");
        let _ = writeln!(s, "MI=\"0\"");
        let _ = writeln!(s, "KO=\"00\"");
        let _ = writeln!(s, "KM=\"{}\"", clean_cnc_comment(&op.label));
    }

    // Horizontal edge drills (LeftEdge, RightEdge, TopEdge, BottomEdge)
    for op in part.ops.iter().filter(|o| o.face != DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let (bm, xa, ya) = match op.face {
            DrillingFace::LeftEdge => ("XP", 0.0, op.y),
            DrillingFace::RightEdge => ("XM", lp_x, op.y),
            DrillingFace::BottomEdge => ("YP", op.x, 0.0),
            DrillingFace::TopEdge => ("YM", op.x, lp_y),
            DrillingFace::Top => continue,
        };
        let _ = writeln!(s, "<103 \\BohrHoriz\\");
        let _ = writeln!(s, "XA=\"{:.2}\"", xa);
        let _ = writeln!(s, "YA=\"{:.2}\"", ya);
        let _ = writeln!(s, "ZA=\"{:.2}\"", z_mid);
        let _ = writeln!(s, "BM=\"{}\"", bm);
        let _ = writeln!(s, "DU=\"{:.2}\"", op.diameter);
        let _ = writeln!(s, "TI=\"{:.2}\"", op.depth);
        let _ = writeln!(s, "AN=\"1\"");
        let _ = writeln!(s, "KO=\"00\"");
        let _ = writeln!(s, "KM=\"{}\"", clean_cnc_comment(&op.label));
    }

    // Grooves
    for op in part.ops.iter().filter(|o| o.op_type == DrillingType::Groove) {
        let gw = if op.width > 0.5 { op.width } else { 8.0 };
        let _ = writeln!(s, "<109 \\Nuten\\");
        let _ = writeln!(s, "XA=\"{:.2}\"", op.x);
        let _ = writeln!(s, "YA=\"{:.2}\"", op.y);
        let _ = writeln!(s, "XE=\"{:.2}\"", op.x2);
        let _ = writeln!(s, "YE=\"{:.2}\"", op.y2);
        let _ = writeln!(s, "NB=\"{:.2}\"", gw);
        let _ = writeln!(s, "TI=\"{:.2}\"", op.depth);
        let _ = writeln!(s, "RK=\"NOWRK\"");
        let _ = writeln!(s, "BM=\"0\"");
        let _ = writeln!(s, "KO=\"00\"");
        let _ = writeln!(s, "KM=\"{}\"", clean_cnc_comment(&op.label));
    }

    let _ = writeln!(s, "!");
    s
}

/// Biesse bSolid / biesseWorks `.cix` post-processor (`BEGIN ID CID3`, `MAINDATA`,
/// `BG` vertical & horizontal edge boring with `SIDE=0..4`, and `ROUTG` grooves/contours).
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_part_biesse_cix(part: &PlacedPart, thickness: f32) -> String {
    let (lp_x, lp_y) = part_local_dims(part);
    let t = thickness.max(1.0);
    let z_mid = t * 0.5;
    let mut s = String::with_capacity(2048);

    let _ = writeln!(s, "BEGIN ID CID3");
    let _ = writeln!(s, "\tREL= 5.0");
    let _ = writeln!(s, "END ID");
    let _ = writeln!(s);
    let _ = writeln!(s, "BEGIN MAINDATA");
    let _ = writeln!(s, "\tLPX={:.2}", lp_x);
    let _ = writeln!(s, "\tLPY={:.2}", lp_y);
    let _ = writeln!(s, "\tLPZ={:.2}", t);
    let _ = writeln!(s, "\tORLST=\"1\"");
    let _ = writeln!(s, "\tSIMMETRY=1");
    let _ = writeln!(s, "\tTLCHK=0");
    let _ = writeln!(s, "\tCUSTSTR=\"{} - {}\"", clean_cnc_comment(&part.part_code), clean_cnc_comment(&part.part_name));
    let _ = writeln!(s, "END MAINDATA");
    let _ = writeln!(s);

    // Drilling (Top SIDE=0 + Horizontal Edges SIDE=1..4)
    for op in part.ops.iter().filter(|o| o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let (side, bx, by, thr) = match op.face {
            DrillingFace::Top => (0, op.x, op.y, if op.depth >= t - 0.1 { 1 } else { 0 }),
            DrillingFace::LeftEdge => (1, op.y, z_mid, 0),
            DrillingFace::RightEdge => (2, op.y, z_mid, 0),
            DrillingFace::BottomEdge => (3, op.x, z_mid, 0),
            DrillingFace::TopEdge => (4, op.x, z_mid, 0),
        };
        let _ = writeln!(s, "BEGIN MACRO");
        let _ = writeln!(s, "\tNAME=BG");
        let _ = writeln!(s, "\tPARAM,NAME=SIDE,VALUE={}", side);
        let _ = writeln!(s, "\tPARAM,NAME=CRN,VALUE=\"1\"");
        let _ = writeln!(s, "\tPARAM,NAME=X,VALUE={:.2}", bx);
        let _ = writeln!(s, "\tPARAM,NAME=Y,VALUE={:.2}", by);
        let _ = writeln!(s, "\tPARAM,NAME=Z,VALUE=0.00");
        let _ = writeln!(s, "\tPARAM,NAME=DP,VALUE={:.2}", op.depth);
        let _ = writeln!(s, "\tPARAM,NAME=DIA,VALUE={:.2}", op.diameter);
        let _ = writeln!(s, "\tPARAM,NAME=THR,VALUE={}", thr);
        let _ = writeln!(s, "\tPARAM,NAME=OPT,VALUE=YES");
        let _ = writeln!(s, "\tPARAM,NAME=COM,VALUE=\"{}\"", clean_cnc_comment(&op.label));
        let _ = writeln!(s, "END MACRO");
        let _ = writeln!(s);
    }

    // Grooves
    for (idx, op) in part.ops.iter().filter(|o| o.op_type == DrillingType::Groove).enumerate() {
        let gw = if op.width > 0.5 { op.width } else { 8.0 };
        let _ = writeln!(s, "BEGIN MACRO");
        let _ = writeln!(s, "\tNAME=ROUTG");
        let _ = writeln!(s, "\tPARAM,NAME=ID,VALUE=\"GRV_{}\"", idx + 1);
        let _ = writeln!(s, "\tPARAM,NAME=SIDE,VALUE=0");
        let _ = writeln!(s, "\tPARAM,NAME=CRN,VALUE=\"1\"");
        let _ = writeln!(s, "\tPARAM,NAME=X,VALUE={:.2}", op.x);
        let _ = writeln!(s, "\tPARAM,NAME=Y,VALUE={:.2}", op.y);
        let _ = writeln!(s, "\tPARAM,NAME=XE,VALUE={:.2}", op.x2);
        let _ = writeln!(s, "\tPARAM,NAME=YE,VALUE={:.2}", op.y2);
        let _ = writeln!(s, "\tPARAM,NAME=DP,VALUE={:.2}", op.depth);
        let _ = writeln!(s, "\tPARAM,NAME=DIA,VALUE={:.2}", gw);
        let _ = writeln!(s, "\tPARAM,NAME=COM,VALUE=\"{}\"", clean_cnc_comment(&op.label));
        let _ = writeln!(s, "END MACRO");
        let _ = writeln!(s);
    }

    // Custom contour perimeter routing
    if part.contour.len() >= 3 {
        let _ = writeln!(s, "BEGIN MACRO");
        let _ = writeln!(s, "\tNAME=ROUTG");
        let _ = writeln!(s, "\tPARAM,NAME=ID,VALUE=\"CONTOUR\"");
        let _ = writeln!(s, "\tPARAM,NAME=SIDE,VALUE=0");
        let _ = writeln!(s, "\tPARAM,NAME=CRN,VALUE=\"1\"");
        let _ = writeln!(s, "\tPARAM,NAME=DP,VALUE={:.2}", t + 0.5);
        let _ = writeln!(s, "\tPARAM,NAME=DIA,VALUE=8.00");
        let _ = writeln!(s, "\tPARAM,NAME=X,VALUE={:.2}", part.contour[0].x);
        let _ = writeln!(s, "\tPARAM,NAME=Y,VALUE={:.2}", part.contour[0].y);
        for pt in part.contour.iter().skip(1).chain(std::iter::once(&part.contour[0])) {
            let _ = writeln!(s, "\tPARAM,NAME=LINE_EP,VALUE=\"{:.2},{:.2}\"", pt.x, pt.y);
        }
        let _ = writeln!(s, "END MACRO");
        let _ = writeln!(s);
    }

    s
}

/// SCM Xilog Plus / Maestro `.xxl` post-processor (`H DX= DY= DZ= -A C=0`, `XB` vertical drills,
/// `XBO` horizontal edge drills with face `F=2..5`, `XG0`/`XL2P` grooves and custom contours).
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_part_scm_xxl(part: &PlacedPart, thickness: f32) -> String {
    let (lp_x, lp_y) = part_local_dims(part);
    let t = thickness.max(1.0);
    let z_mid = t * 0.5;
    let mut s = String::with_capacity(2048);

    let _ = writeln!(s, "; AtolyeCAD SCM Xilog - {} ({})", clean_cnc_comment(&part.part_code), clean_cnc_comment(&part.part_name));
    let _ = writeln!(s, "H DX={:.2} DY={:.2} DZ={:.2} -A C=0 T=0 R=1 *MM /\"DEF\"", lp_x, lp_y, t);

    // Vertical drills (Top face F=1)
    for op in part.ops.iter().filter(|o| o.face == DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let dep = op.depth.min(t + 1.0);
        let _ = writeln!(
            s,
            "XB X={:.2} Y={:.2} Z={:.2} D={:.2} F=1 ; {}",
            op.x,
            op.y,
            dep,
            op.diameter,
            clean_cnc_comment(&op.label)
        );
    }

    // Horizontal edge drills (XBO with face F=2..5)
    for op in part.ops.iter().filter(|o| o.face != DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let (f_num, x, y) = match op.face {
            DrillingFace::BottomEdge => (2, op.x, 0.0),
            DrillingFace::TopEdge => (3, op.x, lp_y),
            DrillingFace::LeftEdge => (4, 0.0, op.y),
            DrillingFace::RightEdge => (5, lp_x, op.y),
            DrillingFace::Top => continue,
        };
        let _ = writeln!(
            s,
            "XBO X={:.2} Y={:.2} Z={:.2} D={:.2} P={:.2} F={} ; {}",
            x,
            y,
            z_mid,
            op.diameter,
            op.depth,
            f_num,
            clean_cnc_comment(&op.label)
        );
    }

    // Grooves (XG0 + XL2P)
    for op in part.ops.iter().filter(|o| o.op_type == DrillingType::Groove) {
        let _ = writeln!(s, "XG0 X={:.2} Y={:.2} Z={:.2} E=1 T=102 ; {}", op.x, op.y, op.depth, clean_cnc_comment(&op.label));
        let _ = writeln!(s, "XL2P X={:.2} Y={:.2} Z={:.2}", op.x2, op.y2, op.depth);
    }

    // Custom contour
    if part.contour.len() >= 3 {
        let dep = t + 0.5;
        let _ = writeln!(s, "XG0 X={:.2} Y={:.2} Z={:.2} E=1 T=101 ; CONTOUR", part.contour[0].x, part.contour[0].y, dep);
        for pt in part.contour.iter().skip(1).chain(std::iter::once(&part.contour[0])) {
            let _ = writeln!(s, "XL2P X={:.2} Y={:.2} Z={:.2}", pt.x, pt.y, dep);
        }
    }

    let _ = writeln!(s, "N X=0 Y=0");
    s
}

/// Felder Format4 / TPA Albatros `.tcn` post-processor (`TPA\ALBATROS\EDICAD\01.00`,
/// `::SIDE#1{`, `W#81{` vertical drill, `W#82{` horizontal edge drill, `W#89{` groove).
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_part_felder_tcn(part: &PlacedPart, thickness: f32) -> String {
    let (lp_x, lp_y) = part_local_dims(part);
    let t = thickness.max(1.0);
    let z_mid = t * 0.5;
    let mut s = String::with_capacity(2048);

    let _ = writeln!(s, "TPA\\ALBATROS\\EDICAD\\01.00:1245:r0w0");
    let _ = writeln!(s, "$=Part {} - {}", clean_cnc_comment(&part.part_code), clean_cnc_comment(&part.part_name));
    let _ = writeln!(s, "::SIDE=1;");
    let _ = writeln!(s, "::UNm DL={:.2} DH={:.2} DS={:.2}", lp_x, lp_y, t);
    let _ = writeln!(s, "VAR{{");
    let _ = writeln!(s, "}}VAR");
    let _ = writeln!(s, "OPTI{{");
    let _ = writeln!(s, "}}OPTI");

    // Top face (#1): vertical drills W#81 & grooves W#89
    let _ = writeln!(s, "::SIDE#1{{");
    let _ = writeln!(s, "$=Top Face");
    for op in part.ops.iter().filter(|o| o.face == DrillingFace::Top && o.op_type != DrillingType::Groove && o.diameter > 0.0) {
        let dep = op.depth.min(t + 1.0);
        let _ = writeln!(
            s,
            "W#81{{ ::WTs #1={:.2} #2={:.2} #3=-{:.2} #1002={:.2} #201=1 }}W",
            op.x, op.y, dep, op.diameter
        );
    }
    for op in part.ops.iter().filter(|o| o.op_type == DrillingType::Groove) {
        let gw = if op.width > 0.5 { op.width } else { 8.0 };
        let _ = writeln!(
            s,
            "W#89{{ ::WTl #1={:.2} #2={:.2} #3=-{:.2} #4={:.2} #5={:.2} #1002={:.2} }}W",
            op.x, op.y, op.depth, op.x2, op.y2, gw
        );
    }
    let _ = writeln!(s, "}}SIDE");

    // Horizontal edge faces (#3 Left, #4 Right, #5 Bottom, #6 Top): W#82
    for (face, side_no, label) in [
        (DrillingFace::LeftEdge, 3, "Left Edge"),
        (DrillingFace::RightEdge, 4, "Right Edge"),
        (DrillingFace::BottomEdge, 5, "Bottom Edge"),
        (DrillingFace::TopEdge, 6, "Top Edge"),
    ] {
        let edge_ops: Vec<&DrillingOperation> = part
            .ops
            .iter()
            .filter(|o| o.face == face && o.op_type != DrillingType::Groove && o.diameter > 0.0)
            .collect();
        if edge_ops.is_empty() {
            continue;
        }
        let _ = writeln!(s, "::SIDE#{}{{", side_no);
        let _ = writeln!(s, "$={}", label);
        for op in edge_ops {
            let ex = match face {
                DrillingFace::LeftEdge | DrillingFace::RightEdge => op.y,
                _ => op.x,
            };
            let _ = writeln!(
                s,
                "W#82{{ ::WTs #1={:.2} #2={:.2} #3=-{:.2} #1002={:.2} #201=1 }}W",
                ex, z_mid, op.depth, op.diameter
            );
        }
        let _ = writeln!(s, "}}SIDE");
    }

    let _ = writeln!(s, "::END");
    s
}

/// Exports an entire nested sheet as a combined industrial woodworking CNC batch program
/// for post-processor index `2 => WoodWOP (.mpr)`, `3 => Biesse (.cix)`, `4 => SCM (.xxl)`, `5 => Felder (.tcn)`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn export_sheet_industrial_program(sheet: &NestedSheet, post_processor: usize) -> (String, &'static str) {
    let ext = match post_processor {
        2 => ".mpr",
        3 => ".cix",
        4 => ".xxl",
        5 => ".tcn",
        _ => ".mpr",
    };
    let mut out = String::with_capacity(sheet.placements.len() * 1024 + 256);
    let comment_prefix = match post_processor {
        5 => "$=",
        _ => "; ",
    };
    let _ = writeln!(
        out,
        "{}AtolyeCAD Industrial CNC Sheet #{} - {} ({:.0}x{:.0}x{:.0}mm, {} parts)",
        comment_prefix,
        sheet.sheet_index,
        clean_cnc_comment(&sheet.material_name),
        sheet.sheet_width,
        sheet.sheet_height,
        sheet.thickness,
        sheet.placements.len()
    );
    for (idx, part) in sheet.placements.iter().enumerate() {
        let _ = writeln!(
            out,
            "{}=== PART #{}: {} ({}) @ ({:.1}, {:.1}) ===",
            comment_prefix,
            idx + 1,
            clean_cnc_comment(&part.part_code),
            clean_cnc_comment(&part.part_name),
            part.x,
            part.y
        );
        let body = match post_processor {
            3 => export_part_biesse_cix(part, sheet.thickness),
            4 => export_part_scm_xxl(part, sheet.thickness),
            5 => export_part_felder_tcn(part, sheet.thickness),
            _ => export_part_woodwop_mpr(part, sheet.thickness),
        };
        out.push_str(&body);
        if !out.ends_with('\n') {
            out.push('\n');
        }
    }
    (out, ext)
}

/// Parses a workshop cutlist CSV (both AtolyeCAD's 16-column CSV format and generic
/// standalone Optimik formats like `Name;Length;Width;Qty[;Thickness;Material;Grain;...]`)
/// into `Vec<CutPart>` ready for direct nesting.
#[cfg_attr(not(test), allow(dead_code))]
pub fn import_cutlist_csv(csv_text: &str, default_mat_id: &str, default_mat_name: &str) -> Vec<CutPart> {
    let cleaned = csv_text.trim_start_matches('\u{FEFF}');
    let first_non_empty = cleaned.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let delim = if first_non_empty.contains(';') {
        ';'
    } else if first_non_empty.contains('\t') {
        '\t'
    } else {
        ','
    };

    let parse_f = |raw: &str| -> Option<f32> {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            return None;
        }
        let norm = if delim != ',' {
            trimmed.replace(',', ".")
        } else {
            trimmed.to_string()
        };
        norm.parse::<f32>().ok().filter(|v| v.is_finite())
    };
    let parse_u = |raw: &str| -> Option<usize> {
        let trimmed = raw.trim().trim_matches('"');
        trimmed.parse::<usize>().ok().or_else(|| {
            parse_f(trimmed).map(|v| v.round().max(0.0) as usize)
        })
    };

    let mut out = Vec::new();
    let mut seq = 1usize;

    for raw_line in cleaned.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split(delim).map(|c| c.trim().trim_matches('"')).collect();
        if cols.len() < 3 {
            continue;
        }

        // Format A: AtolyeCAD full export (10+ cols where col[4]=thickness, col[5]=net_l, col[6]=net_w, col[7]=cut_l, col[8]=cut_w, col[9]=qty)
        if cols.len() >= 10 {
            if let (Some(thick), Some(nl), Some(nw), Some(cl), Some(cw), Some(qty)) = (
                parse_f(cols[4]),
                parse_f(cols[5]),
                parse_f(cols[6]),
                parse_f(cols[7]),
                parse_f(cols[8]),
                parse_u(cols[9]),
            ) {
                if nl >= 20.0 && nw >= 20.0 && qty >= 1 {
                    let code = if cols[0].is_empty() { format!("CSV-{}", seq) } else { cols[0].to_string() };
                    let module_name = if cols[1].is_empty() { "CSV".to_string() } else { cols[1].to_string() };
                    let name = if cols[2].is_empty() { format!("Part {}", seq) } else { cols[2].to_string() };
                    let mat_name = if cols[3].is_empty() { default_mat_name.to_string() } else { cols[3].to_string() };
                    let band = EdgeBandingSpec {
                        top: cols.get(10).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
                        bottom: cols.get(11).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
                        left: cols.get(12).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
                        right: cols.get(13).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
                    };
                    let notes = cols.get(15).copied().unwrap_or("").to_string();
                    out.push(CutPart {
                        id: format!("csv_{}", seq),
                        code,
                        module_id: "csv_import".into(),
                        module_name,
                        name,
                        material_id: default_mat_id.to_string(),
                        material_name: mat_name,
                        thickness: if thick > 1.0 { thick } else { 18.0 },
                        net_length: nl,
                        net_width: nw,
                        cut_length: cl.max(20.0),
                        cut_width: cw.max(20.0),
                        quantity: qty,
                        grain: GrainDirection::None,
                        grain_group: None,
                        edge_banding: band,
                        edge_band_id: String::new(),
                        ops: vec![],
                        contour: vec![],
                        is_custom_solid: false,
                        notes,
                    });
                    seq += 1;
                    continue;
                }
            }
        }

        // Format B: Generic Optimik CSV -> either `Name;Length;Width;Qty[;Thickness;Material;Grain;Top;Bot;Left;Right;Notes]`
        // or `Code;Name;Length;Width;Qty[;Thickness;Material;Grain]`
        let (code, name, num_start) = if parse_f(cols[1]).is_some() && parse_f(cols[2]).is_some() {
            (format!("CSV-{}", seq), cols[0].to_string(), 1usize)
        } else if cols.len() >= 4 && parse_f(cols[2]).is_some() && parse_f(cols[3]).is_some() {
            (
                if cols[0].is_empty() { format!("CSV-{}", seq) } else { cols[0].to_string() },
                if cols[1].is_empty() { format!("Part {}", seq) } else { cols[1].to_string() },
                2usize,
            )
        } else {
            // Header row or unparseable row
            continue;
        };

        let Some(nl) = parse_f(cols[num_start]) else { continue };
        let Some(nw) = parse_f(cols[num_start + 1]) else { continue };
        if nl < 20.0 || nw < 20.0 {
            continue;
        }
        let qty = cols
            .get(num_start + 2)
            .and_then(|v| parse_u(v))
            .unwrap_or(1)
            .max(1);
        let thick = cols
            .get(num_start + 3)
            .and_then(|v| parse_f(v))
            .filter(|&v| v > 1.0)
            .unwrap_or(18.0);
        let mat_name = cols
            .get(num_start + 4)
            .copied()
            .filter(|s| !s.is_empty())
            .unwrap_or(default_mat_name)
            .to_string();
        let grain = match cols.get(num_start + 5).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("1") | Some("y") | Some("yes") | Some("evet") | Some("length") | Some("boy") => GrainDirection::Length,
            Some("width") | Some("en") => GrainDirection::Width,
            _ => GrainDirection::None,
        };
        let band = EdgeBandingSpec {
            top: cols.get(num_start + 6).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
            bottom: cols.get(num_start + 7).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
            left: cols.get(num_start + 8).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
            right: cols.get(num_start + 9).and_then(|v| parse_f(v)).unwrap_or(0.0).max(0.0),
        };
        let cl = ((nl - band.left - band.right).max(20.0) * 10.0).round() / 10.0;
        let cw = ((nw - band.top - band.bottom).max(20.0) * 10.0).round() / 10.0;
        let notes = cols.get(num_start + 10).copied().unwrap_or("").to_string();

        out.push(CutPart {
            id: format!("csv_{}", seq),
            code,
            module_id: "csv_import".into(),
            module_name: "Optimik CSV".into(),
            name: if name.is_empty() { format!("Part {}", seq) } else { name },
            material_id: default_mat_id.to_string(),
            material_name: mat_name,
            thickness: thick,
            net_length: nl,
            net_width: nw,
            cut_length: cl,
            cut_width: cw,
            quantity: qty,
            grain,
            grain_group: None,
            edge_banding: band,
            edge_band_id: String::new(),
            ops: vec![],
            contour: vec![],
            is_custom_solid: false,
            notes,
        });
        seq += 1;
    }

    out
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
                        face: DrillingFace::Top,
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
                        face: DrillingFace::Top,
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
            cut_sequence: vec![],
            usable_offcuts: vec![],
            is_offcut_sheet: false,
            offcut_id: None,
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
                            face: DrillingFace::Top,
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
                            face: DrillingFace::Top,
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
            cut_sequence: vec![],
            usable_offcuts: vec![],
            is_offcut_sheet: false,
            offcut_id: None,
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
            grain_group: None,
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

    #[test]
    fn test_industrial_post_processors_mpr_cix_xxl_tcn_and_5face_drilling() {
        let part = PlacedPart {
            part_code: "M1-P3".into(),
            part_name: "Alt Tabla".into(),
            x: 10.0,
            y: 10.0,
            width: 764.0,
            height: 560.0,
            rotated: false,
            thickness: 18.0,
            ops: vec![
                DrillingOperation {
                    id: "mc1".into(),
                    op_type: DrillingType::MinifixCam,
                    face: DrillingFace::Top,
                    x: 34.0,
                    y: 64.0,
                    x2: 0.0,
                    y2: 0.0,
                    diameter: 15.0,
                    width: 0.0,
                    depth: 13.5,
                    label: "Minifix Ø15".into(),
                },
                DrillingOperation {
                    id: "hl1".into(),
                    op_type: DrillingType::Dowel,
                    face: DrillingFace::LeftEdge,
                    x: 0.0,
                    y: 96.0,
                    x2: 0.0,
                    y2: 0.0,
                    diameter: 8.0,
                    width: 0.0,
                    depth: 24.0,
                    label: "Kavela Ø8 Sol".into(),
                },
                DrillingOperation {
                    id: "hr1".into(),
                    op_type: DrillingType::MinifixPin,
                    face: DrillingFace::RightEdge,
                    x: 764.0,
                    y: 64.0,
                    x2: 0.0,
                    y2: 0.0,
                    diameter: 8.0,
                    width: 0.0,
                    depth: 34.0,
                    label: "Minifix Mil Ø8 Sağ".into(),
                },
                DrillingOperation {
                    id: "grv1".into(),
                    op_type: DrillingType::Groove,
                    face: DrillingFace::Top,
                    x: 0.0,
                    y: 16.0,
                    x2: 764.0,
                    y2: 16.0,
                    diameter: 0.0,
                    width: 8.5,
                    depth: 8.0,
                    label: "Arkalık Kanalı".into(),
                },
            ],
            contour: vec![],
        };

        // 1. Homag WoodWOP (.mpr)
        let mpr = export_part_woodwop_mpr(&part, 18.0);
        assert!(mpr.contains("[H"));
        assert!(mpr.contains("VERSION=\"4.0 Alpha\""));
        assert!(mpr.contains("<100 \\WerkStck\\"));
        assert!(mpr.contains("LA=\"764.00\""));
        assert!(mpr.contains("BR=\"560.00\""));
        assert!(mpr.contains("DI=\"18.00\""));
        assert!(mpr.contains("<102 \\BohrVert\\"));
        assert!(mpr.contains("<103 \\BohrHoriz\\"));
        assert!(mpr.contains("BM=\"XP\"") && mpr.contains("BM=\"XM\""));
        assert!(mpr.contains("ZA=\"9.00\""));
        assert!(mpr.contains("<109 \\Nuten\\"));
        assert!(mpr.trim_end().ends_with('!'));

        // 2. Biesse bSolid (.cix)
        let cix = export_part_biesse_cix(&part, 18.0);
        assert!(cix.contains("BEGIN ID CID3"));
        assert!(cix.contains("BEGIN MAINDATA"));
        assert!(cix.contains("LPX=764.00") && cix.contains("LPY=560.00") && cix.contains("LPZ=18.00"));
        assert!(cix.contains("NAME=BG"));
        assert!(cix.contains("NAME=SIDE,VALUE=0"));
        assert!(cix.contains("NAME=SIDE,VALUE=1"));
        assert!(cix.contains("NAME=SIDE,VALUE=2"));
        assert!(cix.contains("NAME=ROUTG"));
        assert!(cix.contains("END MACRO"));

        // 3. SCM Xilog (.xxl)
        let xxl = export_part_scm_xxl(&part, 18.0);
        assert!(xxl.contains("H DX=764.00 DY=560.00 DZ=18.00 -A C=0"));
        assert!(xxl.contains("XB X=34.00 Y=64.00 Z=13.50 D=15.00 F=1"));
        assert!(xxl.contains("XBO X=0.00 Y=96.00 Z=9.00 D=8.00 P=24.00 F=4"));
        assert!(xxl.contains("XBO X=764.00 Y=64.00 Z=9.00 D=8.00 P=34.00 F=5"));
        assert!(xxl.contains("XG0 X=0.00 Y=16.00") && xxl.contains("XL2P X=764.00 Y=16.00"));

        // 4. Felder Format4 (.tcn)
        let tcn = export_part_felder_tcn(&part, 18.0);
        assert!(tcn.contains("TPA\\ALBATROS\\EDICAD\\01.00"));
        assert!(tcn.contains("::SIDE#1{"));
        assert!(tcn.contains("W#81{"));
        assert!(tcn.contains("W#82{"));
        assert!(tcn.contains("W#89{"));
        assert!(tcn.contains("::SIDE#3{") && tcn.contains("::SIDE#4{"));

        // 5. Batch sheet export extensions & content
        let sheet = NestedSheet {
            sheet_index: 1,
            material_id: "mat_beyaz_sunta".into(),
            material_name: "18mm Beyaz Suntalam".into(),
            thickness: 18.0,
            sheet_width: 2100.0,
            sheet_height: 2800.0,
            trim_margin: 10.0,
            kerf: 4.0,
            placements: vec![part],
            used_area_mm2: 427840.0,
            utilization_pct: 7.3,
            waste_pct: 92.7,
            cut_sequence: vec![],
            usable_offcuts: vec![],
            is_offcut_sheet: false,
            offcut_id: None,
        };
        for (pp, expected_ext, marker) in [
            (2usize, ".mpr", "<103 \\BohrHoriz\\"),
            (3usize, ".cix", "BEGIN ID CID3"),
            (4usize, ".xxl", "XBO "),
            (5usize, ".tcn", "W#82{"),
        ] {
            let (prog, ext) = export_sheet_industrial_program(&sheet, pp);
            assert_eq!(ext, expected_ext);
            assert!(prog.contains(marker), "post_processor {} missing {}", pp, marker);
        }
    }

    #[test]
    fn test_import_cutlist_csv_optimik_and_roundtrip() {
        // Generic Optimik CSV (with BOM, Turkish comma decimals, header, blank line)
        let csv_optimik = "\u{FEFF}Parca;Boy;En;Adet;Kalinlik;Malzeme;Desen;UstB;AltB;SolB;SagB;Not\n\
                           Yan Dikme;720,0;560,0;2;18;18mm Beyaz;evet;0.8;0.8;0;0.4;Sol+Sag\n\
                           Alt Tabla;764;560;1;18;;hayir;0.4;0;0;0;\n\
                           \n\
                           KucukHatali;10;10;1\n";
        let imported = import_cutlist_csv(csv_optimik, "mat_beyaz_sunta", "18mm Parlak Beyaz");
        assert_eq!(imported.len(), 2, "invalid <20mm row and header must be skipped");
        assert_eq!(imported[0].name, "Yan Dikme");
        assert!((imported[0].net_length - 720.0).abs() < 0.01);
        assert!((imported[0].cut_length - 719.6).abs() < 0.05);
        assert!((imported[0].cut_width - 558.4).abs() < 0.05);
        assert_eq!(imported[0].quantity, 2);
        assert_eq!(imported[0].grain, GrainDirection::Length);
        assert_eq!(imported[1].material_name, "18mm Parlak Beyaz");
        assert_eq!(imported[1].grain, GrainDirection::None);

        // Round-trip AtolyeCAD's own export_cutlist_csv output
        let exported = export_cutlist_csv(&imported);
        let roundtrip = import_cutlist_csv(&exported, "mat_beyaz_sunta", "18mm Parlak Beyaz");
        assert_eq!(roundtrip.len(), 2);
        assert_eq!(roundtrip[0].name, "Yan Dikme");
        assert_eq!(roundtrip[0].quantity, 2);
        assert!((roundtrip[0].cut_length - 719.6).abs() < 0.05);
        assert!((roundtrip[1].net_length - 764.0).abs() < 0.05);
    }
}
