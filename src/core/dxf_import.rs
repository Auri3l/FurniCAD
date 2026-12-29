use crate::core::i18n::tr;
use crate::core::types::RoomWall;
use serde::{Deserialize, Serialize};

/// Result of importing a 2D architectural floor plan from an ASCII DXF file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DxfRoomImport {
    pub walls: Vec<RoomWall>,
    pub width: f32,
    pub depth: f32,
    pub source_segments: usize,
}

#[derive(Clone, Debug)]
struct RawSegment {
    layer: String,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

fn is_wall_layer(layer: &str) -> bool {
    let up = layer.trim().to_ascii_uppercase();
    up.contains("WALL")
        || up.contains("DUVAR")
        || up.contains("A-WALL")
        || up.contains("MIM_DUV")
        || up.contains("ARCH_WALL")
}

/// Parses an ASCII AutoCAD DXF room plan (`LINE`, `LWPOLYLINE`, and legacy `POLYLINE`+`VERTEX`),
/// prioritizes architectural wall layers (`WALL`/`DUVAR`/`A-WALL`) when present, converts m/cm -> mm
/// heuristically, normalizes `(min_x, min_y) -> (0, 0)`, deduplicates overlapping segments, and
/// produces clean `RoomWall` records.
pub fn parse_dxf_room_plan(
    dxf_text: &str,
    default_height: f32,
    default_thickness: f32,
) -> Result<DxfRoomImport, String> {
    let lines: Vec<&str> = dxf_text.lines().collect();
    if lines.len() < 4 {
        return Err(tr(
            "Geçersiz veya boş DXF içeriği.",
            "Invalid or empty DXF content.",
        )
        .into());
    }

    // Parse alternating (group_code, value) pairs
    let mut pairs: Vec<(i32, &str)> = Vec::with_capacity(lines.len() / 2);
    let mut idx = 0usize;
    while idx + 1 < lines.len() {
        let code_str = lines[idx].trim();
        if code_str.is_empty() {
            idx += 1;
            continue;
        }
        if let Ok(code) = code_str.parse::<i32>() {
            pairs.push((code, lines[idx + 1].trim()));
            idx += 2;
        } else {
            idx += 1;
        }
    }

    // Locate ENTITIES section (if explicitly present)
    let mut start_pair = 0usize;
    let mut end_pair = pairs.len();
    for i in 0..pairs.len() {
        if pairs[i].0 == 0 && pairs[i].1.eq_ignore_ascii_case("SECTION") {
            if let Some(&(2, sec_name)) = pairs.get(i + 1) {
                if sec_name.eq_ignore_ascii_case("ENTITIES") {
                    start_pair = i + 2;
                    for j in start_pair..pairs.len() {
                        if pairs[j].0 == 0 && pairs[j].1.eq_ignore_ascii_case("ENDSEC") {
                            end_pair = j;
                            break;
                        }
                    }
                    break;
                }
            }
        }
    }

    let mut raw_segments: Vec<RawSegment> = Vec::new();
    let mut i = start_pair;
    while i < end_pair {
        if pairs[i].0 != 0 {
            i += 1;
            continue;
        }
        let ent = pairs[i].1.to_ascii_uppercase();
        i += 1;

        match ent.as_str() {
            "LINE" => {
                let mut layer = String::new();
                let mut x1 = None;
                let mut y1 = None;
                let mut x2 = None;
                let mut y2 = None;
                while i < end_pair && pairs[i].0 != 0 {
                    match pairs[i].0 {
                        8 => layer = pairs[i].1.to_string(),
                        10 => x1 = pairs[i].1.parse::<f32>().ok(),
                        20 => y1 = pairs[i].1.parse::<f32>().ok(),
                        11 => x2 = pairs[i].1.parse::<f32>().ok(),
                        21 => y2 = pairs[i].1.parse::<f32>().ok(),
                        _ => {}
                    }
                    i += 1;
                }
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (x1, y1, x2, y2) {
                    if x1.is_finite() && y1.is_finite() && x2.is_finite() && y2.is_finite() {
                        raw_segments.push(RawSegment {
                            layer,
                            x1,
                            y1,
                            x2,
                            y2,
                        });
                    }
                }
            }
            "LWPOLYLINE" => {
                let mut layer = String::new();
                let mut flags = 0i32;
                let mut verts: Vec<(f32, f32)> = Vec::new();
                let mut pending_x: Option<f32> = None;
                while i < end_pair && pairs[i].0 != 0 {
                    match pairs[i].0 {
                        8 => layer = pairs[i].1.to_string(),
                        70 => flags = pairs[i].1.parse::<i32>().unwrap_or(0),
                        10 => {
                            pending_x = pairs[i].1.parse::<f32>().ok();
                        }
                        20 => {
                            if let (Some(vx), Ok(vy)) = (pending_x.take(), pairs[i].1.parse::<f32>()) {
                                if vx.is_finite() && vy.is_finite() {
                                    verts.push((vx, vy));
                                }
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                if verts.len() >= 2 {
                    for w in verts.windows(2) {
                        raw_segments.push(RawSegment {
                            layer: layer.clone(),
                            x1: w[0].0,
                            y1: w[0].1,
                            x2: w[1].0,
                            y2: w[1].1,
                        });
                    }
                    if (flags & 1) != 0 && verts.len() >= 3 {
                        let first = verts[0];
                        let last = verts[verts.len() - 1];
                        raw_segments.push(RawSegment {
                            layer,
                            x1: last.0,
                            y1: last.1,
                            x2: first.0,
                            y2: first.1,
                        });
                    }
                }
            }
            "POLYLINE" => {
                let mut layer = String::new();
                let mut flags = 0i32;
                while i < end_pair && pairs[i].0 != 0 {
                    match pairs[i].0 {
                        8 => layer = pairs[i].1.to_string(),
                        70 => flags = pairs[i].1.parse::<i32>().unwrap_or(0),
                        _ => {}
                    }
                    i += 1;
                }
                let mut verts: Vec<(f32, f32)> = Vec::new();
                while i < end_pair {
                    if pairs[i].0 == 0 && pairs[i].1.eq_ignore_ascii_case("VERTEX") {
                        i += 1;
                        let mut vx = None;
                        let mut vy = None;
                        while i < end_pair && pairs[i].0 != 0 {
                            match pairs[i].0 {
                                10 => vx = pairs[i].1.parse::<f32>().ok(),
                                20 => vy = pairs[i].1.parse::<f32>().ok(),
                                _ => {}
                            }
                            i += 1;
                        }
                        if let (Some(x), Some(y)) = (vx, vy) {
                            if x.is_finite() && y.is_finite() {
                                verts.push((x, y));
                            }
                        }
                    } else if pairs[i].0 == 0 && pairs[i].1.eq_ignore_ascii_case("SEQEND") {
                        i += 1;
                        while i < end_pair && pairs[i].0 != 0 {
                            i += 1;
                        }
                        break;
                    } else {
                        break;
                    }
                }
                if verts.len() >= 2 {
                    for w in verts.windows(2) {
                        raw_segments.push(RawSegment {
                            layer: layer.clone(),
                            x1: w[0].0,
                            y1: w[0].1,
                            x2: w[1].0,
                            y2: w[1].1,
                        });
                    }
                    if (flags & 1) != 0 && verts.len() >= 3 {
                        let first = verts[0];
                        let last = verts[verts.len() - 1];
                        raw_segments.push(RawSegment {
                            layer,
                            x1: last.0,
                            y1: last.1,
                            x2: first.0,
                            y2: first.1,
                        });
                    }
                }
            }
            _ => {
                while i < end_pair && pairs[i].0 != 0 {
                    i += 1;
                }
            }
        }
    }

    if raw_segments.is_empty() {
        return Err(tr(
            "DXF dosyasında LINE veya LWPOLYLINE varlığı bulunamadı.",
            "No LINE or LWPOLYLINE entities found in DXF file.",
        )
        .into());
    }

    let source_segments = raw_segments.len();

    // Prioritize architectural wall layers when present
    let wall_layer_segs: Vec<RawSegment> = raw_segments
        .iter()
        .filter(|s| is_wall_layer(&s.layer))
        .cloned()
        .collect();
    let chosen = if !wall_layer_segs.is_empty() {
        wall_layer_segs
    } else {
        raw_segments
    };

    // Detect coordinate unit scale (meters -> x1000, cm -> x10, mm -> x1)
    let mut raw_min_x = f32::MAX;
    let mut raw_max_x = f32::MIN;
    let mut raw_min_y = f32::MAX;
    let mut raw_max_y = f32::MIN;
    for s in &chosen {
        raw_min_x = raw_min_x.min(s.x1).min(s.x2);
        raw_max_x = raw_max_x.max(s.x1).max(s.x2);
        raw_min_y = raw_min_y.min(s.y1).min(s.y2);
        raw_max_y = raw_max_y.max(s.y1).max(s.y2);
    }
    let max_span = (raw_max_x - raw_min_x).max(raw_max_y - raw_min_y);
    if max_span <= 1e-4 {
        return Err(tr(
            "DXF çizimi sıfır genişlikte görünüyor.",
            "DXF geometry has zero span.",
        )
        .into());
    }
    let scale = if max_span < 30.0 {
        1000.0_f32
    } else if max_span < 1500.0 {
        10.0_f32
    } else {
        1.0_f32
    };

    // Filter out tiny annotation/hatch ticks (< 300mm) after scaling
    let mut scaled: Vec<(f32, f32, f32, f32)> = Vec::new();
    for s in &chosen {
        let x1 = s.x1 * scale;
        let y1 = s.y1 * scale;
        let x2 = s.x2 * scale;
        let y2 = s.y2 * scale;
        if (x2 - x1).hypot(y2 - y1) >= 300.0 {
            scaled.push((x1, y1, x2, y2));
        }
    }
    if scaled.is_empty() {
        return Err(tr(
            "DXF dosyasında >=300mm uzunluğunda duvar bulunamadı.",
            "No wall segments >=300mm found in DXF file.",
        )
        .into());
    }

    // Normalize (min_x, min_y) -> (0, 0)
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for &(x1, y1, x2, y2) in &scaled {
        min_x = min_x.min(x1).min(x2);
        max_x = max_x.max(x1).max(x2);
        min_y = min_y.min(y1).min(y2);
        max_y = max_y.max(y1).max(y2);
    }

    let h = default_height.clamp(2000.0, 5000.0);
    let th = default_thickness.clamp(50.0, 500.0);
    let mut deduped: Vec<(f32, f32, f32, f32)> = Vec::new();
    let eps = 15.0_f32;
    for (x1, y1, x2, y2) in scaled {
        let nx1 = ((x1 - min_x) * 10.0).round() / 10.0;
        let ny1 = ((y1 - min_y) * 10.0).round() / 10.0;
        let nx2 = ((x2 - min_x) * 10.0).round() / 10.0;
        let ny2 = ((y2 - min_y) * 10.0).round() / 10.0;
        let is_dup = deduped.iter().any(|&(ax1, ay1, ax2, ay2)| {
            let same_dir = (nx1 - ax1).hypot(ny1 - ay1) <= eps && (nx2 - ax2).hypot(ny2 - ay2) <= eps;
            let rev_dir = (nx1 - ax2).hypot(ny1 - ay2) <= eps && (nx2 - ax1).hypot(ny2 - ay1) <= eps;
            same_dir || rev_dir
        });
        if !is_dup {
            deduped.push((nx1, ny1, nx2, ny2));
        }
    }

    let walls: Vec<RoomWall> = deduped
        .into_iter()
        .enumerate()
        .map(|(i, (x1, y1, x2, y2))| RoomWall {
            id: format!("w{}", i + 1),
            x1,
            y1,
            x2,
            y2,
            height: h,
            thickness: th,
        })
        .collect();

    Ok(DxfRoomImport {
        walls,
        width: (max_x - min_x).max(1200.0).round(),
        depth: (max_y - min_y).max(1200.0).round(),
        source_segments,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dxf_import_lwpolyline_meters_and_wall_layer_priority() {
        let dxf = "\
0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\nA-WALL\n70\n1\n\
10\n1.0\n20\n2.0\n\
10\n5.2\n20\n2.0\n\
10\n5.2\n20\n5.4\n\
10\n1.0\n20\n5.4\n\
0\nLINE\n8\nFURNITURE\n10\n2.0\n20\n3.0\n11\n3.0\n21\n3.0\n\
0\nENDSEC\n0\nEOF\n";

        let imp = parse_dxf_room_plan(dxf, 2700.0, 150.0).expect("parse meter lwpolyline");
        assert_eq!(imp.source_segments, 5);
        assert_eq!(imp.walls.len(), 4, "must prioritize A-WALL layer and ignore FURNITURE");
        assert!((imp.width - 4200.0).abs() < 1.0, "4.2m -> 4200mm, got {}", imp.width);
        assert!((imp.depth - 3400.0).abs() < 1.0, "3.4m -> 3400mm, got {}", imp.depth);
        assert!(imp.walls.iter().all(|w| w.x1 >= 0.0 && w.y1 >= 0.0 && w.x2 >= 0.0 && w.y2 >= 0.0));
        assert!((imp.walls[0].height - 2700.0).abs() < 0.1);
        assert!((imp.walls[0].thickness - 150.0).abs() < 0.1);
    }

    #[test]
    fn test_dxf_import_cm_lines_dedup_and_short_filter() {
        let dxf = "\
0\nSECTION\n2\nENTITIES\n\
0\nLINE\n8\n0\n10\n50\n20\n50\n11\n450\n21\n50\n\
0\nLINE\n8\n0\n10\n450\n20\n50\n11\n50\n21\n50\n\
0\nLINE\n8\n0\n10\n50\n20\n50\n11\n50\n21\n350\n\
0\nLINE\n8\n0\n10\n100\n20\n100\n11\n115\n21\n100\n\
0\nENDSEC\n0\nEOF\n";

        let imp = parse_dxf_room_plan(dxf, 2600.0, 140.0).expect("parse cm lines");
        assert_eq!(imp.walls.len(), 2, "duplicate reversed wall & 150mm tick must be removed");
        assert!((imp.width - 4000.0).abs() < 1.0);
        assert!((imp.depth - 3000.0).abs() < 1.0);
    }

    #[test]
    fn test_dxf_import_empty_fails_cleanly() {
        assert!(parse_dxf_room_plan("0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n", 2700.0, 150.0).is_err());
    }
}
