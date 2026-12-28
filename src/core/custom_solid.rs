use super::types::*;
use std::f32::consts::PI;

pub fn build_filleted_polygon(pts: &[Point2D], radius: f32, arc_seg: usize) -> Vec<Point2D> {
    if pts.len() < 3 || radius <= 0.5 || arc_seg == 0 {
        return pts.to_vec();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n * (arc_seg + 1));
    for i in 0..n {
        let prev = pts[(i + n - 1) % n];
        let curr = pts[i];
        let next = pts[(i + 1) % n];
        let v1x = prev.x - curr.x;
        let v1y = prev.y - curr.y;
        let v2x = next.x - curr.x;
        let v2y = next.y - curr.y;
        let l1 = v1x.hypot(v1y);
        let l2 = v2x.hypot(v2y);
        if l1 < 1.0 || l2 < 1.0 { out.push(curr); continue; }
        let (u1x, u1y) = (v1x / l1, v1y / l1);
        let (u2x, u2y) = (v2x / l2, v2y / l2);
        let dot = (u1x * u2x + u1y * u2y).clamp(-1.0, 1.0);
        let ang = dot.acos();
        if ang < 0.05 || (PI - ang).abs() < 0.05 { out.push(curr); continue; }
        let max_d = l1.min(l2) * 0.45;
        let tan_h = (ang * 0.5).tan();
        let mut dist = radius / tan_h;
        let mut eff_r = radius;
        if dist > max_d { dist = max_d; eff_r = dist * tan_h; }
        let (p1x, p1y) = (curr.x + u1x * dist, curr.y + u1y * dist);
        let (p2x, p2y) = (curr.x + u2x * dist, curr.y + u2y * dist);
        let (bx, by) = (u1x + u2x, u1y + u2y);
        let bl = bx.hypot(by);
        if bl < 1e-4 { out.push(Point2D { x: p1x, y: p1y }); out.push(Point2D { x: p2x, y: p2y }); continue; }
        let cd = eff_r / (ang * 0.5).sin();
        let (cx, cy) = (curr.x + (bx / bl) * cd, curr.y + (by / bl) * cd);
        let a1 = (p1y - cy).atan2(p1x - cx);
        let mut diff = (p2y - cy).atan2(p2x - cx) - a1;
        while diff > PI { diff -= 2.0 * PI; }
        while diff < -PI { diff += 2.0 * PI; }
        for s in 0..=arc_seg {
            let a = a1 + diff * s as f32 / arc_seg as f32;
            out.push(Point2D { x: cx + a.cos() * eff_r, y: cy + a.sin() * eff_r });
        }
    }
    out
}

pub fn polygon_bounds(pts: &[Point2D]) -> (f32, f32, f32, f32) {
    if pts.is_empty() { return (0.0, 0.0, 0.0, 0.0); }
    let mut x0 = f32::MAX; let mut y0 = f32::MAX; let mut x1 = f32::MIN; let mut y1 = f32::MIN;
    for p in pts { x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y); }
    (x0, y0, x1, y1)
}

pub fn polygon_area_mm2(pts: &[Point2D]) -> f32 {
    if pts.len() < 3 { return 0.0; }
    let mut sum = 0.0;
    for i in 0..pts.len() {
        let a = pts[i]; let b = pts[(i + 1) % pts.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum.abs() * 0.5
}

pub fn solid_preset(id: &str, idx: usize, mat_id: &str) -> CustomSolidItem {
    match idx {
        1 => CustomSolidItem {
            id: id.into(), name: "Elips Sehpa Tablası".into(), kind: SolidKind::Table,
            profile: (0..16).map(|i| { let a = i as f32 * 2.0 * PI / 16.0; Point2D { x: 450.0 + a.cos() * 450.0, y: 300.0 + a.sin() * 300.0 } }).collect(),
            holes: vec![], thickness: 28.0, fillet_radius: 0.0, chamfer_size: 2.0, material_id: mat_id.into(), quantity: 1, x: 1400.0, y: 450.0, z: 1800.0, rotation_y: 0.0,
        },
        2 => CustomSolidItem {
            id: id.into(), name: "Kavisli Sandalye İskeleti".into(), kind: SolidKind::ChairPart,
            profile: [(0.0,0.0),(55.0,0.0),(90.0,410.0),(430.0,410.0),(460.0,0.0),(515.0,0.0),(480.0,470.0),(110.0,470.0),(65.0,840.0),(10.0,840.0)].into_iter().map(|(x,y)| Point2D{x,y}).collect(),
            holes: vec![], thickness: 24.0, fillet_radius: 12.0, chamfer_size: 2.0, material_id: mat_id.into(), quantity: 2, x: 1200.0, y: 0.0, z: 1600.0, rotation_y: 0.0,
        },
        3 => CustomSolidItem {
            id: id.into(), name: "Kemerli Yatak Başlığı".into(), kind: SolidKind::Extrude,
            profile: [(0.0,0.0),(1600.0,0.0),(1600.0,850.0),(1350.0,1080.0),(800.0,1160.0),(250.0,1080.0),(0.0,850.0)].into_iter().map(|(x,y)| Point2D{x,y}).collect(),
            holes: vec![], thickness: 18.0, fillet_radius: 50.0, chamfer_size: 0.0, material_id: mat_id.into(), quantity: 1, x: 1000.0, y: 0.0, z: 1600.0, rotation_y: 0.0,
        },
        _ => CustomSolidItem {
            id: id.into(), name: "Organik Meşe Ada Masa Tablası".into(), kind: SolidKind::Table,
            profile: [(0.0,0.0),(1400.0,0.0),(1450.0,380.0),(1400.0,750.0),(0.0,750.0),(-50.0,380.0)].into_iter().map(|(x,y)| Point2D{x,y}).collect(),
            holes: vec![CustomHole2D { id: "h1".into(), x: 700.0, y: 375.0, radius: 30.0, depth: 36.0 }],
            thickness: 36.0, fillet_radius: 45.0, chamfer_size: 3.0, material_id: mat_id.into(), quantity: 1, x: 1350.0, y: 740.0, z: 1750.0, rotation_y: 0.0,
        },
    }
}

pub fn solid_to_cut_part(s: &CustomSolidItem, mats: &[MaterialItem], idx: usize) -> Option<CutPart> {
    let sm = build_filleted_polygon(&s.profile, s.fillet_radius, 4);
    if sm.len() < 3 { return None; }
    let (x0, y0, x1, y1) = polygon_bounds(&sm);
    let w = x1 - x0; let h = y1 - y0;
    let mat = mats.iter().find(|m| m.id == s.material_id).or_else(|| mats.first());
    let code = format!("OZL-{}", idx + 1);
    Some(CutPart {
        id: format!("solid_{}", s.id),
        code,
        module_id: s.id.clone(),
        module_name: s.name.clone(),
        name: format!("{} (Özel Profil)", s.name),
        material_id: mat.map(|m| m.id.clone()).unwrap_or_else(|| s.material_id.clone()),
        material_name: mat.map(|m| m.name.clone()).unwrap_or_else(|| "36mm Masif Meşe".into()),
        thickness: s.thickness,
        net_length: w.max(h),
        net_width: w.min(h),
        cut_length: w.max(h),
        cut_width: w.min(h),
        quantity: s.quantity.max(1),
        grain: if mat.map(|m| m.has_grain).unwrap_or(true) { GrainDirection::Length } else { GrainDirection::None },
        edge_banding: EdgeBandingSpec::default(),
        edge_band_id: String::new(),
        ops: s.holes.iter().enumerate().map(|(i, hl)| DrillingOperation {
            id: format!("{}_h{}", s.id, i + 1),
            op_type: DrillingType::Handle,
            x: hl.x - x0, y: hl.y - y0, x2: 0.0, y2: 0.0,
            diameter: hl.radius * 2.0, width: 0.0, depth: hl.depth.min(s.thickness),
            label: format!("Özel Delik #{}", i + 1),
        }).collect(),
        contour: sm.into_iter().map(|p| Point2D { x: p.x - x0, y: p.y - y0 }).collect(),
        is_custom_solid: true,
        notes: format!("Pah: {:.0}mm | Radyus: {:.0}mm", s.chamfer_size, s.fillet_radius),
    })
}
