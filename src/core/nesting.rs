use super::cabinet_engine::generate_cabinet_parts;
use super::custom_solid::solid_to_cut_part;
use super::i18n::is_en;
use super::types::*;
use serde::{Deserialize, Serialize};

const MIN_OFFCUT_SHORT_MM: f32 = 400.0;
const MIN_OFFCUT_LONG_MM: f32 = 600.0;

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn intersects(&self, o: &Rect) -> bool {
        !(o.x >= self.x + self.w || o.x + o.w <= self.x || o.y >= self.y + self.h || o.y + o.h <= self.y)
    }
    fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.x + o.w <= self.x + self.w && o.y + o.h <= self.y + self.h
    }
    fn is_usable_offcut(&self) -> bool {
        self.w.min(self.h) >= MIN_OFFCUT_SHORT_MM && self.w.max(self.h) >= MIN_OFFCUT_LONG_MM
    }
}

struct Bin<'a> {
    free: Vec<Rect>,
    kerf: f32,
    sheet: &'a mut NestedSheet,
}

impl<'a> Bin<'a> {
    fn place(&mut self, part: &CutPart, code: String, x: f32, y: f32, w: f32, h: f32, rotated: bool) {
        self.sheet.placements.push(PlacedPart {
            part_code: code,
            part_name: part.name.clone(),
            x: (x * 10.0).round() / 10.0,
            y: (y * 10.0).round() / 10.0,
            width: w,
            height: h,
            rotated,
            thickness: part.thickness,
            ops: part.ops.clone(),
            contour: part.contour.clone(),
        });
        self.sheet.used_area_mm2 += w * h;
    }

    fn insert_guillotine(&mut self, part: &CutPart, code: String, iw: f32, ih: f32, can_rot: bool, base_rot: bool) -> bool {
        let mut best: Option<(usize, bool, f32)> = None;
        for (i, r) in self.free.iter().enumerate() {
            if iw <= r.w && ih <= r.h {
                let sc = (r.w - iw).min(r.h - ih);
                if best.map(|b| sc < b.2).unwrap_or(true) {
                    best = Some((i, false, sc));
                }
            }
            if can_rot && ih <= r.w && iw <= r.h {
                let sc = (r.w - ih).min(r.h - iw);
                if best.map(|b| sc < b.2).unwrap_or(true) {
                    best = Some((i, true, sc));
                }
            }
        }
        let Some((idx, rot, _)) = best else { return false };
        let ch = self.free.remove(idx);
        let (pw, ph) = if rot { (ih, iw) } else { (iw, ih) };
        self.place(part, code, ch.x, ch.y, pw, ph, base_rot ^ rot);
        let rw = ch.w - pw - self.kerf;
        let rh = ch.h - ph - self.kerf;
        if rw <= rh {
            if rw > 10.0 {
                self.free.push(Rect { x: ch.x + pw + self.kerf, y: ch.y, w: rw, h: ph });
            }
            if rh > 10.0 {
                self.free.push(Rect { x: ch.x, y: ch.y + ph + self.kerf, w: ch.w, h: rh });
            }
        } else {
            if rh > 10.0 {
                self.free.push(Rect { x: ch.x, y: ch.y + ph + self.kerf, w: pw, h: rh });
            }
            if rw > 10.0 {
                self.free.push(Rect { x: ch.x + pw + self.kerf, y: ch.y, w: rw, h: ch.h });
            }
        }
        true
    }

    fn insert_maxrects(&mut self, part: &CutPart, code: String, iw: f32, ih: f32, can_rot: bool, base_rot: bool) -> bool {
        let mut best: Option<(Rect, bool, f32, f32)> = None;
        for r in &self.free {
            if iw <= r.w && ih <= r.h {
                let s = (r.w - iw).min(r.h - ih);
                let l = (r.w - iw).max(r.h - ih);
                if best.map(|b| s < b.2 || (s == b.2 && l < b.3)).unwrap_or(true) {
                    best = Some((Rect { x: r.x, y: r.y, w: iw, h: ih }, false, s, l));
                }
            }
            if can_rot && ih <= r.w && iw <= r.h {
                let s = (r.w - ih).min(r.h - iw);
                let l = (r.w - ih).max(r.h - iw);
                if best.map(|b| s < b.2 || (s == b.2 && l < b.3)).unwrap_or(true) {
                    best = Some((Rect { x: r.x, y: r.y, w: ih, h: iw }, true, s, l));
                }
            }
        }
        let Some((br, rot, _, _)) = best else { return false };
        self.place(part, code, br.x, br.y, br.w, br.h, base_rot ^ rot);
        let pad = Rect { x: br.x, y: br.y, w: br.w + self.kerf, h: br.h + self.kerf };
        let mut next = Vec::with_capacity(self.free.len() + 4);
        for f in &self.free {
            if !f.intersects(&pad) {
                next.push(*f);
                continue;
            }
            if pad.x > f.x && pad.x < f.x + f.w {
                next.push(Rect { x: f.x, y: f.y, w: pad.x - f.x, h: f.h });
            }
            if pad.x + pad.w < f.x + f.w {
                next.push(Rect { x: pad.x + pad.w, y: f.y, w: f.x + f.w - (pad.x + pad.w), h: f.h });
            }
            if pad.y > f.y && pad.y < f.y + f.h {
                next.push(Rect { x: f.x, y: f.y, w: f.w, h: pad.y - f.y });
            }
            if pad.y + pad.h < f.y + f.h {
                next.push(Rect { x: f.x, y: pad.y + pad.h, w: f.w, h: f.y + f.h - (pad.y + pad.h) });
            }
        }
        next.retain(|r| r.w >= 15.0 && r.h >= 15.0);
        let mut pruned = Vec::with_capacity(next.len());
        for (i, r) in next.iter().enumerate() {
            if !next.iter().enumerate().any(|(j, o)| i != j && o.contains(r) && (!r.contains(o) || j < i)) {
                pruned.push(*r);
            }
        }
        self.free = pruned;
        true
    }

    fn insert(&mut self, mode: NestingMode, part: &CutPart, code: String, iw: f32, ih: f32, can_rot: bool, base_rot: bool) -> bool {
        match mode {
            NestingMode::Guillotine => self.insert_guillotine(part, code, iw, ih, can_rot, base_rot),
            NestingMode::MaxRects => self.insert_maxrects(part, code, iw, ih, can_rot, base_rot),
        }
    }
}

/// Extracts non-overlapping usable offcut rectangles (`>= 400 × 600 mm`) from remaining free rects.
fn extract_usable_offcuts(free: &[Rect]) -> Vec<OffcutRect> {
    let mut cands: Vec<Rect> = free.iter().copied().filter(|r| r.is_usable_offcut()).collect();
    cands.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    let mut chosen: Vec<Rect> = Vec::new();
    for r in cands {
        if !chosen.iter().any(|c| c.intersects(&r)) {
            chosen.push(r);
        }
    }
    chosen
        .into_iter()
        .map(|r| OffcutRect {
            x: (r.x * 10.0).round() / 10.0,
            y: (r.y * 10.0).round() / 10.0,
            length_mm: (r.w * 10.0).round() / 10.0,
            width_mm: (r.h * 10.0).round() / 10.0,
        })
        .collect()
}

/// Builds a staged, human-readable bilingual panel-saw cut sequence (Trim -> Rip Strips -> Crosscuts -> Remnants).
fn build_panel_saw_sequence(sheet: &NestedSheet) -> Vec<String> {
    let en = is_en();
    let mut seq = Vec::new();
    if sheet.placements.is_empty() {
        return seq;
    }

    if sheet.trim_margin > 0.0 {
        let uw = (sheet.sheet_width - 2.0 * sheet.trim_margin).max(0.0);
        let uh = (sheet.sheet_height - 2.0 * sheet.trim_margin).max(0.0);
        if en {
            seq.push(format!(
                "1. Squaring Trim: trim {:.0} mm off 4 edges (usable {:.0}x{:.0} mm, kerf {:.1} mm)",
                sheet.trim_margin, uw, uh, sheet.kerf
            ));
        } else {
            seq.push(format!(
                "1. Gönye Temizleme: 4 kenardan {:.0} mm temizlik kesimi (net {:.0}x{:.0} mm, testere {:.1} mm)",
                sheet.trim_margin, uw, uh, sheet.kerf
            ));
        }
    }

    // Group placements into horizontal rip strips (by quantized Y coordinate)
    let mut strips: Vec<(f32, f32, Vec<&PlacedPart>)> = Vec::new();
    let mut sorted_parts: Vec<&PlacedPart> = sheet.placements.iter().collect();
    sorted_parts.sort_by(|a, b| a.y.total_cmp(&b.y).then_with(|| a.x.total_cmp(&b.x)));

    for p in sorted_parts {
        if let Some(last) = strips.last_mut() {
            if (p.y - last.0).abs() <= 1.0 {
                last.1 = last.1.max(p.y + p.height);
                last.2.push(p);
                continue;
            }
        }
        strips.push((p.y, p.y + p.height, vec![p]));
    }

    for (si, (y0, y1, mut strip_parts)) in strips.into_iter().enumerate() {
        strip_parts.sort_by(|a, b| a.x.total_cmp(&b.x));
        let strip_h = (y1 - y0).max(0.0);
        if en {
            seq.push(format!(
                "Rip Strip #{}: Y={:.1}..{:.1} mm (strip width {:.1} mm, {} parts)",
                si + 1,
                y0,
                y1,
                strip_h,
                strip_parts.len()
            ));
        } else {
            seq.push(format!(
                "Boy Kesim Şeridi #{}: Y={:.1}..{:.1} mm (şerit eni {:.1} mm, {} parça)",
                si + 1,
                y0,
                y1,
                strip_h,
                strip_parts.len()
            ));
        }
        for p in strip_parts {
            if en {
                seq.push(format!(
                    "  -> Crosscut: {} ({}) {:.1}x{:.1} mm @ X={:.1} mm",
                    p.part_code, p.part_name, p.width, p.height, p.x
                ));
            } else {
                seq.push(format!(
                    "  -> Enine Kesim: {} ({}) {:.1}x{:.1} mm @ X={:.1} mm",
                    p.part_code, p.part_name, p.width, p.height, p.x
                ));
            }
        }
    }

    if !sheet.usable_offcuts.is_empty() {
        if en {
            seq.push(format!(
                "Remnant Recovery: {} usable offcut(s) >= {:.0}x{:.0} mm harvested",
                sheet.usable_offcuts.len(),
                MIN_OFFCUT_SHORT_MM,
                MIN_OFFCUT_LONG_MM
            ));
        } else {
            seq.push(format!(
                "Fire Kurtarma: {} adet kullanılabilir parça (>= {:.0}x{:.0} mm) ayrıldı",
                sheet.usable_offcuts.len(),
                MIN_OFFCUT_SHORT_MM,
                MIN_OFFCUT_LONG_MM
            ));
        }
    }

    seq
}

/// Backward-compatible nesting entry point (delegates to `nest_parts_with_offcuts` with no offcuts).
pub fn run_nesting(parts: &[CutPart], mats: &[MaterialItem], mode: NestingMode, kerf: f32, trim: f32) -> NestingResult {
    nest_parts_with_offcuts(parts, mats, kerf, trim, mode, &[])
}

/// Alias matching v3.3 signature order `(parts, materials, kerf, trim, mode)`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn nest_parts(parts: &[CutPart], materials: &[MaterialItem], kerf: f32, trim: f32, mode: NestingMode) -> NestingResult {
    nest_parts_with_offcuts(parts, materials, kerf, trim, mode, &[])
}

/// Full v3.3 nesting engine supporting:
/// - Remnant/offcut stock reuse (`offcuts` where `!o.used`) packed BEFORE full sheets
/// - Grain-matched grouping (`grain_group: Some(...)`) keeping matching cabinet doors/drawer fronts
///   consecutively on the same sheet with identical grain orientation
/// - Usable remnant harvesting (`>= 400 × 600 mm`) into `NestedSheet::usable_offcuts` & `NestingResult::harvested_offcuts`
/// - Staged bilingual panel-saw `cut_sequence` per sheet
pub fn nest_parts_with_offcuts(
    parts: &[CutPart],
    materials: &[MaterialItem],
    kerf: f32,
    trim: f32,
    mode: NestingMode,
    offcuts: &[OffcutItem],
) -> NestingResult {
    let mut groups: Vec<(String, f32)> = Vec::new();
    for p in parts {
        if !groups.iter().any(|(m, t)| m == &p.material_id && (*t - p.thickness).abs() < 0.2) {
            groups.push((p.material_id.clone(), p.thickness));
        }
    }

    let mut result = NestingResult::default();
    let mut global_no = 1usize;

    for (mat_id, thick) in groups {
        let mat = materials.iter().find(|m| m.id == mat_id);
        let sw = mat.map(|m| m.sheet_width).unwrap_or(2100.0);
        let sh = mat.map(|m| m.sheet_height).unwrap_or(2800.0);
        let mut mat_name = "18mm Suntalam".to_string();

        // Tuple: (part_ref, code, iw, ih, can_rot, base_rot)
        type Item<'p> = (&'p CutPart, String, f32, f32, bool, bool);
        let mut grain_batches: Vec<(String, Vec<Item<'_>>)> = Vec::new();
        let mut ungrouped: Vec<Item<'_>> = Vec::new();

        for p in parts.iter().filter(|p| p.material_id == mat_id && (p.thickness - thick).abs() < 0.2) {
            mat_name = p.material_name.clone();
            for q in 0..p.quantity {
                let code = if p.quantity > 1 { format!("{}#{}", p.code, q + 1) } else { p.code.clone() };
                let has_grain_grp = p.grain_group.is_some();
                let can_rot = p.grain == GrainDirection::None && !p.is_custom_solid && !has_grain_grp;
                let (mut iw, mut ih) = (p.cut_length, p.cut_width);
                // Align grain-locked long dimension along the sheet's long grain axis,
                // recording the 90° swap in base_rot so ops/contours transform accurately.
                let mut base_rot = false;
                if !can_rot && ((sw < sh && iw > ih) || (sw > sh && iw < ih)) {
                    std::mem::swap(&mut iw, &mut ih);
                    base_rot = true;
                }
                let item = (p, code, iw, ih, can_rot, base_rot);
                if let Some(ref grp_id) = p.grain_group {
                    if let Some((_, list)) = grain_batches.iter_mut().find(|(g, _)| g == grp_id) {
                        list.push(item);
                    } else {
                        grain_batches.push((grp_id.clone(), vec![item]));
                    }
                } else {
                    ungrouped.push(item);
                }
            }
        }

        // Sort each grain batch internally & order batches by total area descending
        for (_, list) in &mut grain_batches {
            list.sort_by(|a, b| b.2.max(b.3).total_cmp(&a.2.max(a.3)).then_with(|| (b.2 * b.3).total_cmp(&(a.2 * a.3))));
        }
        grain_batches.sort_by(|a, b| {
            let area_a: f32 = a.1.iter().map(|i| i.2 * i.3).sum();
            let area_b: f32 = b.1.iter().map(|i| i.2 * i.3).sum();
            area_b.total_cmp(&area_a)
        });
        ungrouped.sort_by(|a, b| b.2.max(b.3).total_cmp(&a.2.max(a.3)).then_with(|| (b.2 * b.3).total_cmp(&(a.2 * a.3))));

        // Candidate unused offcuts matching this (material_id, thickness)
        // Orient each offcut to match parent sheet's grain axis (portrait vs landscape)
        let mut avail_offcuts: Vec<(String, f32, f32)> = offcuts
            .iter()
            .filter(|o| {
                !o.used
                    && o.material_id == mat_id
                    && (o.thickness_mm - thick).abs() < 0.2
                    && o.length_mm > 2.0 * trim + 20.0
                    && o.width_mm > 2.0 * trim + 20.0
            })
            .map(|o| {
                let (ow, oh) = if sw < sh {
                    (o.length_mm.min(o.width_mm), o.length_mm.max(o.width_mm))
                } else {
                    (o.length_mm.max(o.width_mm), o.length_mm.min(o.width_mm))
                };
                (o.id.clone(), ow, oh)
            })
            .collect();
        // Try smallest fitting remnant first to preserve larger offcuts for larger parts
        avail_offcuts.sort_by(|a, b| (a.1 * a.2).total_cmp(&(b.1 * b.2)));

        let start_idx = result.sheets.len();
        let mut free_lists: Vec<Vec<Rect>> = Vec::new();

        // Helper: try placing an entire batch together on one sheet (atomic test-then-commit)
        let try_place_batch_on_sheet = |sheet: &mut NestedSheet, free: &mut Vec<Rect>, batch: &[Item<'_>]| -> bool {
            let mut test_sheet = sheet.clone();
            let mut test_free = free.clone();
            let mut bin = Bin { free: test_free, kerf, sheet: &mut test_sheet };
            let mut ok = true;
            for &(p, ref code, iw, ih, can_rot, base_rot) in batch {
                if !bin.insert(mode, p, code.clone(), iw, ih, can_rot, base_rot) {
                    ok = false;
                    break;
                }
            }
            test_free = bin.free;
            if ok {
                *sheet = test_sheet;
                *free = test_free;
            }
            ok
        };

        // Helper: place a single item onto offcut sheets FIRST -> unused offcuts -> open full sheets -> new full sheet
        let place_single = |item: Item<'_>,
                            result: &mut NestingResult,
                            free_lists: &mut Vec<Vec<Rect>>,
                            avail_offcuts: &mut Vec<(String, f32, f32)>,
                            global_no: &mut usize| {
            let (p, code, iw, ih, can_rot, base_rot) = item;
            let mut placed = false;

            // 1. Try already-open OFFCUT sheets first
            for b in start_idx..result.sheets.len() {
                if !result.sheets[b].is_offcut_sheet {
                    continue;
                }
                let mut bin = Bin {
                    free: std::mem::take(&mut free_lists[b - start_idx]),
                    kerf,
                    sheet: &mut result.sheets[b],
                };
                placed = bin.insert(mode, p, code.clone(), iw, ih, can_rot, base_rot);
                free_lists[b - start_idx] = bin.free;
                if placed {
                    break;
                }
            }

            // 2. Try opening a matching unused offcut remnant BEFORE touching full sheets
            if !placed {
                let mut chosen_off: Option<usize> = None;
                for (oi, &(_, ow, oh)) in avail_offcuts.iter().enumerate() {
                    let uw = (ow - 2.0 * trim).max(0.0);
                    let uh = (oh - 2.0 * trim).max(0.0);
                    let fits = (iw <= uw && ih <= uh) || (can_rot && ih <= uw && iw <= uh);
                    if fits {
                        chosen_off = Some(oi);
                        break;
                    }
                }
                if let Some(oi) = chosen_off {
                    let (oid, ow, oh) = avail_offcuts.remove(oi);
                    let mut ns = NestedSheet {
                        sheet_index: *global_no,
                        material_id: mat_id.clone(),
                        material_name: mat_name.clone(),
                        thickness: thick,
                        sheet_width: ow,
                        sheet_height: oh,
                        trim_margin: trim,
                        kerf,
                        placements: Vec::new(),
                        used_area_mm2: 0.0,
                        utilization_pct: 0.0,
                        waste_pct: 0.0,
                        cut_sequence: Vec::new(),
                        usable_offcuts: Vec::new(),
                        is_offcut_sheet: true,
                        offcut_id: Some(oid),
                    };
                    *global_no += 1;
                    let init_free = vec![Rect { x: trim, y: trim, w: (ow - 2.0 * trim).max(0.0), h: (oh - 2.0 * trim).max(0.0) }];
                    let mut bin = Bin { free: init_free, kerf, sheet: &mut ns };
                    placed = bin.insert(mode, p, code.clone(), iw, ih, can_rot, base_rot);
                    free_lists.push(bin.free);
                    result.sheets.push(ns);
                }
            }

            // 3. Try already-open FULL stock sheets
            if !placed {
                for b in start_idx..result.sheets.len() {
                    if result.sheets[b].is_offcut_sheet {
                        continue;
                    }
                    let mut bin = Bin {
                        free: std::mem::take(&mut free_lists[b - start_idx]),
                        kerf,
                        sheet: &mut result.sheets[b],
                    };
                    placed = bin.insert(mode, p, code.clone(), iw, ih, can_rot, base_rot);
                    free_lists[b - start_idx] = bin.free;
                    if placed {
                        break;
                    }
                }
            }

            // 4. Open a fresh full stock sheet
            if !placed {
                let mut ns = NestedSheet {
                    sheet_index: *global_no,
                    material_id: mat_id.clone(),
                    material_name: mat_name.clone(),
                    thickness: thick,
                    sheet_width: sw,
                    sheet_height: sh,
                    trim_margin: trim,
                    kerf,
                    placements: Vec::new(),
                    used_area_mm2: 0.0,
                    utilization_pct: 0.0,
                    waste_pct: 0.0,
                    cut_sequence: Vec::new(),
                    usable_offcuts: Vec::new(),
                    is_offcut_sheet: false,
                    offcut_id: None,
                };
                *global_no += 1;
                let init_free = vec![Rect { x: trim, y: trim, w: (sw - 2.0 * trim).max(0.0), h: (sh - 2.0 * trim).max(0.0) }];
                let mut bin = Bin { free: init_free, kerf, sheet: &mut ns };
                placed = bin.insert(mode, p, code, iw, ih, can_rot, base_rot);
                free_lists.push(bin.free);
                result.sheets.push(ns);
                if !placed {
                    result.unplaced_count += 1;
                }
            }
        };

        // Step A: Place grain-matched batches first so matching cabinet doors/drawer fronts
        // stay consecutively on the same sheet with identical grain orientation!
        for (_, batch) in grain_batches {
            if batch.len() <= 1 {
                for item in batch {
                    place_single(item, &mut result, &mut free_lists, &mut avail_offcuts, &mut global_no);
                }
                continue;
            }
            let mut placed_together = false;

            // A1. Try existing open OFFCUT sheets first
            for b in start_idx..result.sheets.len() {
                if !result.sheets[b].is_offcut_sheet {
                    continue;
                }
                if try_place_batch_on_sheet(&mut result.sheets[b], &mut free_lists[b - start_idx], &batch) {
                    placed_together = true;
                    break;
                }
            }

            // A2. Try an unused offcut that fits the entire grain-matched batch
            if !placed_together {
                let mut chosen: Option<(usize, NestedSheet, Vec<Rect>)> = None;
                for (oi, &(ref oid, ow, oh)) in avail_offcuts.iter().enumerate() {
                    let mut ns = NestedSheet {
                        sheet_index: global_no,
                        material_id: mat_id.clone(),
                        material_name: mat_name.clone(),
                        thickness: thick,
                        sheet_width: ow,
                        sheet_height: oh,
                        trim_margin: trim,
                        kerf,
                        placements: Vec::new(),
                        used_area_mm2: 0.0,
                        utilization_pct: 0.0,
                        waste_pct: 0.0,
                        cut_sequence: Vec::new(),
                        usable_offcuts: Vec::new(),
                        is_offcut_sheet: true,
                        offcut_id: Some(oid.clone()),
                    };
                    let mut fl = vec![Rect { x: trim, y: trim, w: (ow - 2.0 * trim).max(0.0), h: (oh - 2.0 * trim).max(0.0) }];
                    if try_place_batch_on_sheet(&mut ns, &mut fl, &batch) {
                        chosen = Some((oi, ns, fl));
                        break;
                    }
                }
                if let Some((oi, ns, fl)) = chosen {
                    avail_offcuts.remove(oi);
                    global_no += 1;
                    free_lists.push(fl);
                    result.sheets.push(ns);
                    placed_together = true;
                }
            }

            // A3. Try existing open FULL stock sheets
            if !placed_together {
                for b in start_idx..result.sheets.len() {
                    if result.sheets[b].is_offcut_sheet {
                        continue;
                    }
                    if try_place_batch_on_sheet(&mut result.sheets[b], &mut free_lists[b - start_idx], &batch) {
                        placed_together = true;
                        break;
                    }
                }
            }

            // A3. Try opening a fresh full stock sheet for the whole batch
            if !placed_together {
                let mut ns = NestedSheet {
                    sheet_index: global_no,
                    material_id: mat_id.clone(),
                    material_name: mat_name.clone(),
                    thickness: thick,
                    sheet_width: sw,
                    sheet_height: sh,
                    trim_margin: trim,
                    kerf,
                    placements: Vec::new(),
                    used_area_mm2: 0.0,
                    utilization_pct: 0.0,
                    waste_pct: 0.0,
                    cut_sequence: Vec::new(),
                    usable_offcuts: Vec::new(),
                    is_offcut_sheet: false,
                    offcut_id: None,
                };
                let mut fl = vec![Rect { x: trim, y: trim, w: (sw - 2.0 * trim).max(0.0), h: (sh - 2.0 * trim).max(0.0) }];
                if try_place_batch_on_sheet(&mut ns, &mut fl, &batch) {
                    global_no += 1;
                    free_lists.push(fl);
                    result.sheets.push(ns);
                    placed_together = true;
                }
            }

            // A4. Fallback if the batch is larger than a single sheet
            if !placed_together {
                for item in batch {
                    place_single(item, &mut result, &mut free_lists, &mut avail_offcuts, &mut global_no);
                }
            }
        }

        // Step B: Place all remaining ungrouped parts
        for item in ungrouped {
            place_single(item, &mut result, &mut free_lists, &mut avail_offcuts, &mut global_no);
        }

        // Finalize metrics, usable offcuts, and panel-saw cut sequence for each sheet in this group
        for (offset, s) in result.sheets[start_idx..].iter_mut().enumerate() {
            let area = s.sheet_width * s.sheet_height;
            let u = if area > 0.0 { (s.used_area_mm2 / area * 100.0).min(100.0) } else { 0.0 };
            s.utilization_pct = (u * 10.0).round() / 10.0;
            s.waste_pct = ((100.0 - s.utilization_pct) * 10.0).round() / 10.0;
            s.usable_offcuts = extract_usable_offcuts(&free_lists[offset]);
            s.cut_sequence = build_panel_saw_sequence(s);
        }
    }

    if !result.sheets.is_empty() {
        let sum: f32 = result.sheets.iter().map(|s| s.utilization_pct).sum();
        result.avg_utilization_pct = (sum / result.sheets.len() as f32 * 10.0).round() / 10.0;
        result.avg_waste_pct = ((100.0 - result.avg_utilization_pct) * 10.0).round() / 10.0;
    }
    result.harvested_offcuts = result.collect_offcut_items("");
    result
}

/// Summary comparing individual per-project nesting against combined multi-project batch nesting.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BatchNestingSummary {
    pub project_count: usize,
    pub total_parts: usize,
    pub individual_sheets_total: usize,
    pub batched_sheets_total: usize,
    pub sheets_saved: i32,
    pub avg_utilization_pct: f32,
}

/// Runs nesting individually per project vs combined across all projects (prefixing part IDs/codes
/// with each project's code), returning exact sheet savings alongside the combined `NestingResult`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn run_batch_nesting(
    projects: &[&ProjectRecord],
    materials: &[MaterialItem],
    hw: &[HardwareItem],
    kerf: f32,
    trim: f32,
    mode: NestingMode,
    offcuts: &[OffcutItem],
) -> (BatchNestingSummary, NestingResult) {
    let mut individual_sheets_total = 0usize;
    let mut combined_parts: Vec<CutPart> = Vec::new();
    let mut total_parts = 0usize;

    for (p_idx, proj) in projects.iter().enumerate() {
        let prefix = if proj.code.trim().is_empty() {
            format!("P{}", p_idx + 1)
        } else {
            proj.code.trim().to_string()
        };

        let mut proj_parts: Vec<CutPart> = Vec::new();
        for (idx, cab) in proj.design.cabinets.iter().enumerate() {
            let (parts, _hwr, _boxes, _notches) =
                generate_cabinet_parts(cab, materials, hw, idx, Some(&proj.design));
            proj_parts.extend(parts);
        }
        for (idx, sol) in proj.design.solids.iter().enumerate() {
            if let Some(cp) = solid_to_cut_part(sol, materials, idx) {
                proj_parts.push(cp);
            }
        }

        let indiv_res = nest_parts_with_offcuts(&proj_parts, materials, kerf, trim, mode, offcuts);
        individual_sheets_total += indiv_res.sheets.len();

        for mut part in proj_parts {
            total_parts += part.quantity;
            part.id = format!("{}:{}", prefix, part.id);
            part.code = format!("{}:{}", prefix, part.code);
            if let Some(grp) = part.grain_group.take() {
                part.grain_group = Some(format!("{}:{}", prefix, grp));
            }
            combined_parts.push(part);
        }
    }

    let combined_res = nest_parts_with_offcuts(&combined_parts, materials, kerf, trim, mode, offcuts);
    let batched_sheets_total = combined_res.sheets.len();
    let sheets_saved = individual_sheets_total as i32 - batched_sheets_total as i32;

    let summary = BatchNestingSummary {
        project_count: projects.len(),
        total_parts,
        individual_sheets_total,
        batched_sheets_total,
        sheets_saved,
        avg_utilization_pct: combined_res.avg_utilization_pct,
    };
    (summary, combined_res)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mat(id: &str, w: f32, h: f32, thickness: f32, has_grain: bool) -> MaterialItem {
        MaterialItem {
            id: id.into(),
            code: id.into(),
            name: format!("{}mm {}", thickness, id),
            category: "mdf".into(),
            thickness,
            sheet_width: w,
            sheet_height: h,
            purchase_price: 1500.0,
            sale_price: 2000.0,
            stock_qty: 20.0,
            min_stock_qty: 5.0,
            color: [200, 200, 200, 255],
            has_grain,
            currency: String::new(),
            texture_path: String::new(),
            tile_scale_mm: 600.0,
            gloss_level: 0.25,
            matched_edge_band_id: String::new(),
        }
    }

    fn make_part(
        code: &str,
        mat_id: &str,
        thickness: f32,
        len: f32,
        wid: f32,
        qty: usize,
        grain: GrainDirection,
    ) -> CutPart {
        CutPart {
            id: code.into(),
            code: code.into(),
            module_id: "m1".into(),
            module_name: "Mod".into(),
            name: code.into(),
            material_id: mat_id.into(),
            material_name: format!("{}mm {}", thickness, mat_id),
            thickness,
            net_length: len,
            net_width: wid,
            cut_length: len,
            cut_width: wid,
            quantity: qty,
            grain,
            grain_group: None,
            edge_banding: EdgeBandingSpec::default(),
            edge_band_id: String::new(),
            ops: vec![],
            contour: vec![],
            is_custom_solid: false,
            notes: String::new(),
        }
    }

    fn assert_sheet_invariants(res: &NestingResult, trim: f32, kerf: f32) {
        let eps = 0.15_f32; // accounts for 0.1mm placement coordinate rounding
        for sh in &res.sheets {
            for (i, a) in sh.placements.iter().enumerate() {
                assert!(
                    a.x >= trim - eps && a.y >= trim - eps,
                    "part {} violated lower trim margin: ({}, {}) < {}",
                    a.part_code, a.x, a.y, trim
                );
                assert!(
                    a.x + a.width <= sh.sheet_width - trim + eps
                        && a.y + a.height <= sh.sheet_height - trim + eps,
                    "part {} exceeded sheet bounds ({}x{}) with trim {}",
                    a.part_code, sh.sheet_width, sh.sheet_height, trim
                );
                for (j, b) in sh.placements.iter().enumerate() {
                    if i >= j {
                        continue;
                    }
                    let overlaps = !(a.x + a.width <= b.x + 1e-3
                        || b.x + b.width <= a.x + 1e-3
                        || a.y + a.height <= b.y + 1e-3
                        || b.y + b.height <= a.y + 1e-3);
                    assert!(
                        !overlaps,
                        "2D overlap on sheet #{} between {} and {}",
                        sh.sheet_index, a.part_code, b.part_code
                    );
                    let separated_by_kerf = a.x + a.width + kerf - eps <= b.x
                        || b.x + b.width + kerf - eps <= a.x
                        || a.y + a.height + kerf - eps <= b.y
                        || b.y + b.height + kerf - eps <= a.y;
                    assert!(
                        separated_by_kerf,
                        "kerf clearance {} violated on sheet #{} between {} ({},{},{}x{}) and {} ({},{},{}x{})",
                        kerf, sh.sheet_index, a.part_code, a.x, a.y, a.width, a.height, b.part_code, b.x, b.y, b.width, b.height
                    );
                }
            }
            assert!((sh.utilization_pct + sh.waste_pct - 100.0).abs() <= 0.15);
        }
    }

    #[test]
    fn test_nesting_maxrects_and_guillotine_zero_overlaps_trim_and_kerf() {
        let mats = vec![
            make_mat("mat_a", 2100.0, 2800.0, 18.0, false),
            make_mat("mat_b", 2100.0, 2800.0, 8.0, false),
        ];
        let parts = vec![
            make_part("SIDE", "mat_a", 18.0, 720.0, 560.0, 8, GrainDirection::None),
            make_part("DOOR", "mat_a", 18.0, 716.0, 396.0, 6, GrainDirection::None),
            make_part("SHELF", "mat_a", 18.0, 764.0, 520.0, 6, GrainDirection::None),
            make_part("RAIL", "mat_a", 18.0, 764.0, 100.0, 8, GrainDirection::None),
            make_part("BACK", "mat_b", 8.0, 780.0, 700.0, 4, GrainDirection::None),
        ];
        let expected_total: usize = parts.iter().map(|p| p.quantity).sum();
        let trim = 10.0;
        let kerf = 8.0;

        for mode in [NestingMode::MaxRects, NestingMode::Guillotine] {
            let res = run_nesting(&parts, &mats, mode, kerf, trim);
            assert_eq!(res.unplaced_count, 0, "all parts must fit in {:?}", mode);
            let placed_total: usize = res.sheets.iter().map(|s| s.placements.len()).sum();
            assert_eq!(placed_total, expected_total);
            assert!(res.sheets.len() >= 2, "must separate 18mm and 8mm materials");
            assert_sheet_invariants(&res, trim, kerf);
            assert!(res.avg_utilization_pct > 0.0 && res.avg_utilization_pct <= 100.0);
            assert!((res.avg_utilization_pct + res.avg_waste_pct - 100.0).abs() <= 0.15);
            for sh in &res.sheets {
                assert!(!sh.cut_sequence.is_empty(), "cut_sequence must be generated");
            }
        }
    }

    #[test]
    fn test_nesting_grain_direction_length_locks_orientation() {
        // Tall sheet (sw=2100 < sh=2800): long grain axis is Y, so grain-locked 900x400 parts
        // must be aligned with height=900, width=400 (rotated=true).
        let tall_mat = vec![make_mat("mat_oak_tall", 2100.0, 2800.0, 18.0, true)];
        let grain_parts = vec![make_part(
            "GRAIN_PANEL",
            "mat_oak_tall",
            18.0,
            900.0,
            400.0,
            6,
            GrainDirection::Length,
        )];
        for mode in [NestingMode::MaxRects, NestingMode::Guillotine] {
            let res = run_nesting(&grain_parts, &tall_mat, mode, 4.0, 10.0);
            assert_eq!(res.unplaced_count, 0);
            for sh in &res.sheets {
                for p in &sh.placements {
                    assert!(
                        (p.width - 400.0).abs() < 0.1 && (p.height - 900.0).abs() < 0.1,
                        "grain-locked part rotated off tall sheet grain axis: {}x{}",
                        p.width, p.height
                    );
                    assert!(p.rotated, "base_rot must record 90° grain alignment");
                }
            }
        }

        // Landscape sheet (sw=2800 > sh=2100): long grain axis is X -> width=900, height=400, rotated=false.
        let wide_mat = vec![make_mat("mat_oak_wide", 2800.0, 2100.0, 18.0, true)];
        let wide_parts = vec![make_part(
            "GRAIN_WIDE",
            "mat_oak_wide",
            18.0,
            900.0,
            400.0,
            4,
            GrainDirection::Length,
        )];
        let res_wide = run_nesting(&wide_parts, &wide_mat, NestingMode::MaxRects, 4.0, 10.0);
        assert_eq!(res_wide.unplaced_count, 0);
        for p in &res_wide.sheets[0].placements {
            assert!((p.width - 900.0).abs() < 0.1 && (p.height - 400.0).abs() < 0.1);
            assert!(!p.rotated);
        }
    }

    #[test]
    fn test_nesting_oversized_unplaced_and_utilization_math() {
        // Exact utilization check: two 1000x1000 parts on a 2000x2000 sheet (trim=0, kerf=0) => 50.0%
        let exact_mat = vec![make_mat("mat_sq", 2000.0, 2000.0, 18.0, false)];
        let exact_parts = vec![make_part("HALF", "mat_sq", 18.0, 1000.0, 1000.0, 2, GrainDirection::None)];
        let res = nest_parts(&exact_parts, &exact_mat, 0.0, 0.0, NestingMode::MaxRects);
        assert_eq!(res.unplaced_count, 0);
        assert_eq!(res.sheets.len(), 1);
        assert!((res.sheets[0].used_area_mm2 - 2_000_000.0).abs() < 1.0);
        assert!((res.sheets[0].utilization_pct - 50.0).abs() < 0.05);
        assert!((res.sheets[0].waste_pct - 50.0).abs() < 0.05);
        assert!((res.avg_utilization_pct - 50.0).abs() < 0.05);
        assert!((res.avg_waste_pct - 50.0).abs() < 0.05);

        // Oversized part larger than usable sheet area -> counted in unplaced_count
        let oversized = vec![
            make_part("TOO_BIG", "mat_sq", 18.0, 2500.0, 1200.0, 1, GrainDirection::None),
            make_part("FITS", "mat_sq", 18.0, 800.0, 600.0, 1, GrainDirection::None),
        ];
        let res_over = run_nesting(&oversized, &exact_mat, NestingMode::Guillotine, 4.0, 10.0);
        assert_eq!(res_over.unplaced_count, 1);
        let placed_codes: Vec<&str> = res_over
            .sheets
            .iter()
            .flat_map(|s| s.placements.iter().map(|p| p.part_code.as_str()))
            .collect();
        assert_eq!(placed_codes, vec!["FITS"]);
    }

    #[test]
    fn test_offcut_reuse_remnant_harvesting_and_grain_matched_doors() {
        let mats = vec![make_mat("mat_oak", 2100.0, 2800.0, 18.0, true)];

        // 1. Offcut reuse: small shelf should pack onto the unused offcut first (skipping used offcut!)
        let offcuts = vec![
            OffcutItem {
                id: "off_used".into(),
                material_id: "mat_oak".into(),
                material_name: "18mm mat_oak".into(),
                length_mm: 1000.0,
                width_mm: 700.0,
                thickness_mm: 18.0,
                source_project: "PRJ-OLD".into(),
                created_at: "2026-12-01".into(),
                used: true,
            },
            OffcutItem {
                id: "off_free".into(),
                material_id: "mat_oak".into(),
                material_name: "18mm mat_oak".into(),
                length_mm: 900.0,
                width_mm: 600.0,
                thickness_mm: 18.0,
                source_project: "PRJ-OLD".into(),
                created_at: "2026-12-10".into(),
                used: false,
            },
        ];

        let mut door_pair = make_part("DOOR_A", "mat_oak", 18.0, 720.0, 400.0, 2, GrainDirection::Length);
        door_pair.grain_group = Some("cab_1_fronts".into());
        let big_filler = make_part("BIG_BODY", "mat_oak", 18.0, 1800.0, 900.0, 2, GrainDirection::Length);
        let small_shelf = make_part("SMALL_SH", "mat_oak", 18.0, 700.0, 450.0, 1, GrainDirection::None);

        let parts = vec![big_filler, door_pair, small_shelf];
        let res = nest_parts_with_offcuts(&parts, &mats, 4.0, 10.0, NestingMode::Guillotine, &offcuts);
        assert_eq!(res.unplaced_count, 0);
        assert_sheet_invariants(&res, 10.0, 4.0);

        // The unused offcut "off_free" MUST be utilized (and "off_used" must NOT be used)
        assert!(
            res.sheets.iter().any(|s| s.is_offcut_sheet && s.offcut_id.as_deref() == Some("off_free")),
            "unused offcut must be packed first"
        );
        assert!(
            !res.sheets.iter().any(|s| s.offcut_id.as_deref() == Some("off_used")),
            "already-used offcut must be skipped"
        );

        // Matching door pair DOOR_A#1 and DOOR_A#2 MUST be on the SAME sheet with identical rotation!
        let sheet_d1 = res.sheets.iter().find(|s| s.placements.iter().any(|p| p.part_code == "DOOR_A#1")).unwrap();
        let sheet_d2 = res.sheets.iter().find(|s| s.placements.iter().any(|p| p.part_code == "DOOR_A#2")).unwrap();
        assert_eq!(sheet_d1.sheet_index, sheet_d2.sheet_index, "grain-matched door pair must share the same sheet");
        let p1 = sheet_d1.placements.iter().find(|p| p.part_code == "DOOR_A#1").unwrap();
        let p2 = sheet_d2.placements.iter().find(|p| p.part_code == "DOOR_A#2").unwrap();
        assert_eq!(p1.rotated, p2.rotated, "grain-matched doors must have identical grain orientation");

        // Usable remnants >= 400x600 mm must be harvested on full sheets with free area
        let small_job = vec![make_part("ONE_PANEL", "mat_oak", 18.0, 800.0, 500.0, 1, GrainDirection::None)];
        let res_harv = nest_parts_with_offcuts(&small_job, &mats, 4.0, 10.0, NestingMode::MaxRects, &[]);
        assert_eq!(res_harv.sheets.len(), 1);
        assert!(!res_harv.sheets[0].usable_offcuts.is_empty(), "must harvest >=400x600 offcut rects");
        assert!(!res_harv.harvested_offcuts.is_empty(), "harvested_offcuts must be populated");
        for o in &res_harv.harvested_offcuts {
            assert!(o.width_mm >= 400.0 && o.length_mm >= 600.0);
        }
        assert!(res_harv.sheets[0].cut_sequence.len() >= 3);
    }

    #[test]
    fn test_run_batch_nesting_saves_sheets_across_projects() {
        use crate::core::cabinet_engine::create_cabinet_from_preset;
        use crate::db::database::AppDatabase;

        let tmp_db = std::env::temp_dir().join(format!("atolye_batch_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).expect("open db");

        let make_small_project = |code: &str| {
            let mut design = RoomDesign::default();
            design.cabinets.push(create_cabinet_from_preset(
                "c_base",
                CabinetCategory::Base,
                75.0,
                75.0,
                "mat_beyaz_sunta",
                "mat_antrasit_mdf",
                "mat_arkalik_8",
                "band_antrasit_08",
            ));
            ProjectRecord {
                id: format!("id_{}", code),
                code: code.into(),
                title: format!("Small Job {}", code),
                account_id: String::new(),
                status: "taslak".into(),
                revision: 1,
                design,
                rooms: vec![],
                active_room_idx: 0,
                profit_margin_pct: 30.0,
                vat_rate_pct: 20.0,
                labor_cost: 0.0,
                assembly_cost: 0.0,
                delivery_cost: 0.0,
                extra_notes: String::new(),
                grand_total: 0.0,
                created_at: "2026-12-29".into(),
                updated_at: "2026-12-29".into(),
            }
        };

        let p1 = make_small_project("PRJ-A");
        let p2 = make_small_project("PRJ-B");
        let p3 = make_small_project("PRJ-C");

        let (summary, combined) = run_batch_nesting(
            &[&p1, &p2, &p3],
            &db.materials,
            &db.hardware,
            4.0,
            10.0,
            NestingMode::MaxRects,
            &[],
        );

        assert_eq!(summary.project_count, 3);
        assert!(summary.total_parts > 0);
        assert!(
            summary.sheets_saved >= 2,
            "combining 3 single-cabinet jobs must save sheets (indiv={}, batch={}, saved={})",
            summary.individual_sheets_total,
            summary.batched_sheets_total,
            summary.sheets_saved
        );
        assert_eq!(combined.sheets.len(), summary.batched_sheets_total);
        assert!(combined
            .sheets
            .iter()
            .flat_map(|s| s.placements.iter())
            .any(|p| p.part_code.starts_with("PRJ-A:")));
        assert!(combined
            .sheets
            .iter()
            .flat_map(|s| s.placements.iter())
            .any(|p| p.part_code.starts_with("PRJ-B:")));

        let _ = std::fs::remove_file(&tmp_db);
    }
}
