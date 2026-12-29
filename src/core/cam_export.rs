use super::i18n::tr;
use super::types::*;
use std::fmt::Write;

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
                p.contour.iter().map(|pt| if p.rotated { (p.x + pt.y, p.y + pt.x) } else { (p.x + pt.x, p.y + pt.y) }).collect()
            } else {
                vec![(p.x - r, p.y - r), (p.x + p.width + r, p.y - r), (p.x + p.width + r, p.y + p.height + r), (p.x - r, p.y + p.height + r)]
            };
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
