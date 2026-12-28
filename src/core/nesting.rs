use super::types::*;

#[derive(Clone, Copy)]
struct Rect { x: f32, y: f32, w: f32, h: f32 }

impl Rect {
    fn intersects(&self, o: &Rect) -> bool {
        !(o.x >= self.x + self.w || o.x + o.w <= self.x || o.y >= self.y + self.h || o.y + o.h <= self.y)
    }
    fn contains(&self, o: &Rect) -> bool {
        o.x >= self.x && o.y >= self.y && o.x + o.w <= self.x + self.w && o.y + o.h <= self.y + self.h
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
            width: w, height: h, rotated, thickness: part.thickness,
            ops: part.ops.clone(), contour: part.contour.clone(),
        });
        self.sheet.used_area_mm2 += w * h;
    }

    fn insert_guillotine(&mut self, part: &CutPart, code: String, iw: f32, ih: f32, can_rot: bool, base_rot: bool) -> bool {
        let mut best: Option<(usize, bool, f32)> = None;
        for (i, r) in self.free.iter().enumerate() {
            if iw <= r.w && ih <= r.h {
                let sc = (r.w - iw).min(r.h - ih);
                if best.map(|b| sc < b.2).unwrap_or(true) { best = Some((i, false, sc)); }
            }
            if can_rot && ih <= r.w && iw <= r.h {
                let sc = (r.w - ih).min(r.h - iw);
                if best.map(|b| sc < b.2).unwrap_or(true) { best = Some((i, true, sc)); }
            }
        }
        let Some((idx, rot, _)) = best else { return false };
        let ch = self.free.remove(idx);
        let (pw, ph) = if rot { (ih, iw) } else { (iw, ih) };
        self.place(part, code, ch.x, ch.y, pw, ph, base_rot ^ rot);
        let rw = ch.w - pw - self.kerf;
        let rh = ch.h - ph - self.kerf;
        if rw <= rh {
            if rw > 10.0 { self.free.push(Rect { x: ch.x + pw + self.kerf, y: ch.y, w: rw, h: ph }); }
            if rh > 10.0 { self.free.push(Rect { x: ch.x, y: ch.y + ph + self.kerf, w: ch.w, h: rh }); }
        } else {
            if rh > 10.0 { self.free.push(Rect { x: ch.x, y: ch.y + ph + self.kerf, w: pw, h: rh }); }
            if rw > 10.0 { self.free.push(Rect { x: ch.x + pw + self.kerf, y: ch.y, w: rw, h: ch.h }); }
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
            if !f.intersects(&pad) { next.push(*f); continue; }
            if pad.x > f.x && pad.x < f.x + f.w { next.push(Rect { x: f.x, y: f.y, w: pad.x - f.x, h: f.h }); }
            if pad.x + pad.w < f.x + f.w { next.push(Rect { x: pad.x + pad.w, y: f.y, w: f.x + f.w - (pad.x + pad.w), h: f.h }); }
            if pad.y > f.y && pad.y < f.y + f.h { next.push(Rect { x: f.x, y: f.y, w: f.w, h: pad.y - f.y }); }
            if pad.y + pad.h < f.y + f.h { next.push(Rect { x: f.x, y: pad.y + pad.h, w: f.w, h: f.y + f.h - (pad.y + pad.h) }); }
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
}

pub fn run_nesting(parts: &[CutPart], mats: &[MaterialItem], mode: NestingMode, kerf: f32, trim: f32) -> NestingResult {
    let mut groups: Vec<(String, f32)> = Vec::new();
    for p in parts {
        if !groups.iter().any(|(m, t)| m == &p.material_id && (*t - p.thickness).abs() < 0.2) {
            groups.push((p.material_id.clone(), p.thickness));
        }
    }

    let mut result = NestingResult::default();
    let mut global_no = 1usize;

    for (mat_id, thick) in groups {
        let mat = mats.iter().find(|m| m.id == mat_id);
        let sw = mat.map(|m| m.sheet_width).unwrap_or(2100.0);
        let sh = mat.map(|m| m.sheet_height).unwrap_or(2800.0);
        let mut items: Vec<(&CutPart, String, f32, f32, bool, bool)> = Vec::new();
        let mut mat_name = "18mm Suntalam".to_string();

        for p in parts.iter().filter(|p| p.material_id == mat_id && (p.thickness - thick).abs() < 0.2) {
            mat_name = p.material_name.clone();
            for q in 0..p.quantity {
                let code = if p.quantity > 1 { format!("{}#{}", p.code, q + 1) } else { p.code.clone() };
                let can_rot = p.grain == GrainDirection::None && !p.is_custom_solid;
                let (mut iw, mut ih) = (p.cut_length, p.cut_width);
                // Align grain-locked long dimension along the sheet's long grain axis,
                // recording the 90° swap in base_rot so ops/contours transform accurately.
                let mut base_rot = false;
                if !can_rot && ((sw < sh && iw > ih) || (sw > sh && iw < ih)) {
                    std::mem::swap(&mut iw, &mut ih);
                    base_rot = true;
                }
                items.push((p, code, iw, ih, can_rot, base_rot));
            }
        }
        items.sort_by(|a, b| b.2.max(b.3).total_cmp(&a.2.max(a.3)).then_with(|| (b.2 * b.3).total_cmp(&(a.2 * a.3))));

        let start_idx = result.sheets.len();
        let mut free_lists: Vec<Vec<Rect>> = Vec::new();

        for (p, code, iw, ih, can_rot, base_rot) in items {
            let mut placed = false;
            for b in start_idx..result.sheets.len() {
                let mut bin = Bin { free: std::mem::take(&mut free_lists[b - start_idx]), kerf, sheet: &mut result.sheets[b] };
                placed = match mode {
                    NestingMode::Guillotine => bin.insert_guillotine(p, code.clone(), iw, ih, can_rot, base_rot),
                    NestingMode::MaxRects => bin.insert_maxrects(p, code.clone(), iw, ih, can_rot, base_rot),
                };
                free_lists[b - start_idx] = bin.free;
                if placed { break; }
            }
            if !placed {
                let mut ns = NestedSheet {
                    sheet_index: global_no,
                    material_id: mat_id.clone(),
                    material_name: mat_name.clone(),
                    thickness: thick,
                    sheet_width: sw, sheet_height: sh, trim_margin: trim, kerf,
                    placements: Vec::new(), used_area_mm2: 0.0, utilization_pct: 0.0, waste_pct: 0.0,
                };
                global_no += 1;
                let init_free = vec![Rect { x: trim, y: trim, w: (sw - 2.0 * trim).max(0.0), h: (sh - 2.0 * trim).max(0.0) }];
                let mut bin = Bin { free: init_free, kerf, sheet: &mut ns };
                placed = match mode {
                    NestingMode::Guillotine => bin.insert_guillotine(p, code, iw, ih, can_rot, base_rot),
                    NestingMode::MaxRects => bin.insert_maxrects(p, code, iw, ih, can_rot, base_rot),
                };
                free_lists.push(bin.free);
                result.sheets.push(ns);
                if !placed { result.unplaced_count += 1; }
            }
        }

        let area = sw * sh;
        for s in &mut result.sheets[start_idx..] {
            let u = if area > 0.0 { (s.used_area_mm2 / area * 100.0).min(100.0) } else { 0.0 };
            s.utilization_pct = (u * 10.0).round() / 10.0;
            s.waste_pct = ((100.0 - s.utilization_pct) * 10.0).round() / 10.0;
        }
    }

    if !result.sheets.is_empty() {
        let sum: f32 = result.sheets.iter().map(|s| s.utilization_pct).sum();
        result.avg_utilization_pct = (sum / result.sheets.len() as f32 * 10.0).round() / 10.0;
        result.avg_waste_pct = ((100.0 - result.avg_utilization_pct) * 10.0).round() / 10.0;
    }
    result
}
