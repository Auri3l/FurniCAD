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
        grain_group: None,
        edge_banding: EdgeBandingSpec::default(),
        edge_band_id: String::new(),
        ops: s.holes.iter().enumerate().map(|(i, hl)| DrillingOperation {
            id: format!("{}_h{}", s.id, i + 1),
            op_type: DrillingType::Handle,
            face: DrillingFace::Top,
            x: hl.x - x0, y: hl.y - y0, x2: 0.0, y2: 0.0,
            diameter: hl.radius * 2.0, width: 0.0, depth: hl.depth.min(s.thickness),
            label: format!("Özel Delik #{}", i + 1),
        }).collect(),
        contour: sm.into_iter().map(|p| Point2D { x: p.x - x0, y: p.y - y0 }).collect(),
        is_custom_solid: true,
        notes: format!("Pah: {:.0}mm | Radyus: {:.0}mm", s.chamfer_size, s.fillet_radius),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_polygon_area_and_bounds_invariants() {
        // Empty and degenerate <3-point polygons
        assert_eq!(polygon_bounds(&[]), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(polygon_area_mm2(&[]), 0.0);
        assert_eq!(
            polygon_area_mm2(&[Point2D { x: 0.0, y: 0.0 }, Point2D { x: 100.0, y: 0.0 }]),
            0.0
        );

        // Rectangle 1400 x 750 (CCW and CW must produce identical positive area)
        let rect = vec![
            Point2D { x: -50.0, y: 10.0 },
            Point2D { x: 1350.0, y: 10.0 },
            Point2D { x: 1350.0, y: 760.0 },
            Point2D { x: -50.0, y: 760.0 },
        ];
        assert_eq!(polygon_bounds(&rect), (-50.0, 10.0, 1350.0, 760.0));
        assert!((polygon_area_mm2(&rect) - 1_050_000.0).abs() < 1e-2);

        let mut rect_cw = rect.clone();
        rect_cw.reverse();
        assert!((polygon_area_mm2(&rect_cw) - 1_050_000.0).abs() < 1e-2);

        // L-shape: 100x100 minus 60x60 notch = 6400 mm2
        let l_poly = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 100.0, y: 0.0 },
            Point2D { x: 100.0, y: 40.0 },
            Point2D { x: 40.0, y: 40.0 },
            Point2D { x: 40.0, y: 100.0 },
            Point2D { x: 0.0, y: 100.0 },
        ];
        assert_eq!(polygon_bounds(&l_poly), (0.0, 0.0, 100.0, 100.0));
        assert!((polygon_area_mm2(&l_poly) - 6400.0).abs() < 1e-2);
    }

    #[test]
    fn test_build_filleted_polygon_radius_clamping_and_vertices() {
        let sq = vec![
            Point2D { x: 0.0, y: 0.0 },
            Point2D { x: 100.0, y: 0.0 },
            Point2D { x: 100.0, y: 100.0 },
            Point2D { x: 0.0, y: 100.0 },
        ];

        // Zero radius or zero segments returns original vertices unchanged
        assert_eq!(build_filleted_polygon(&sq, 0.0, 4).len(), 4);
        assert_eq!(build_filleted_polygon(&sq, 20.0, 0).len(), 4);

        // Normal radius = 20mm with arc_seg = 4 => 4 corners * (4 + 1) = 20 vertices
        let filleted = build_filleted_polygon(&sq, 20.0, 4);
        assert_eq!(filleted.len(), 20);
        let (x0, y0, x1, y1) = polygon_bounds(&filleted);
        assert!(x0 >= -1e-3 && y0 >= -1e-3 && x1 <= 100.0 + 1e-3 && y1 <= 100.0 + 1e-3);
        let area = polygon_area_mm2(&filleted);
        // Analytic rounded square area = 10000 - (4 - PI) * 20^2 ~= 9656.64
        assert!(area > 9550.0 && area < 9700.0, "unexpected filleted area: {}", area);

        // First 5 vertices belong to corner (0,0) with arc center (20,20) and radius 20
        for pt in &filleted[0..5] {
            let dist = (pt.x - 20.0).hypot(pt.y - 20.0);
            assert!((dist - 20.0).abs() < 1e-2, "arc vertex radius mismatch: {}", dist);
        }

        // Excessive radius (500mm on 100mm edges) must clamp to max_d = 0.45 * 100 = 45mm
        let clamped = build_filleted_polygon(&sq, 500.0, 4);
        assert_eq!(clamped.len(), 20);
        let (cx0, cy0, cx1, cy1) = polygon_bounds(&clamped);
        assert!(cx0 >= -1e-3 && cy0 >= -1e-3 && cx1 <= 100.0 + 1e-3 && cy1 <= 100.0 + 1e-3);
        for pt in &clamped[0..5] {
            let dist = (pt.x - 45.0).hypot(pt.y - 45.0);
            assert!(
                (dist - 45.0).abs() < 1e-2,
                "clamped arc radius must equal 45.0, got {}",
                dist
            );
        }
    }

    #[test]
    fn test_solid_presets_and_cut_part_hole_geometry_invariants() {
        let mats = vec![MaterialItem {
            id: "mat_masif_mese".into(),
            code: "MSF-36".into(),
            name: "36mm Masif Meşe".into(),
            category: "masif".into(),
            thickness: 36.0,
            sheet_width: 1220.0,
            sheet_height: 2440.0,
            purchase_price: 8900.0,
            sale_price: 11200.0,
            stock_qty: 5.0,
            min_stock_qty: 2.0,
            color: [156, 107, 59, 255],
            has_grain: true,
            currency: String::new(),
            texture_path: String::new(),
            tile_scale_mm: 600.0,
            gloss_level: 0.25,
            matched_edge_band_id: String::new(),
        }];

        // All 4 presets produce valid cut parts with positive area
        for idx in 0..4 {
            let s = solid_preset(&format!("p{}", idx), idx, "mat_masif_mese");
            assert!(polygon_area_mm2(&s.profile) > 10_000.0);
            let cp = solid_to_cut_part(&s, &mats, idx).expect("preset must convert to CutPart");
            assert!(cp.is_custom_solid);
            assert!(cp.contour.len() >= 3);
            assert!(cp.cut_length >= cp.cut_width && cp.cut_width > 0.0);
            let (cx0, cy0, _, _) = polygon_bounds(&cp.contour);
            assert!(cx0.abs() < 1e-2 && cy0.abs() < 1e-2, "contour must be normalized to origin");
        }

        // Verify hole coordinate shift & depth clamping on preset 0 (has min_x < 0)
        let mut solid = solid_preset("tbl_hole", 0, "mat_masif_mese");
        solid.holes.push(CustomHole2D {
            id: "h_deep".into(),
            x: 200.0,
            y: 300.0,
            radius: 12.5,
            depth: 999.0, // exceeds thickness=36.0 -> must clamp to 36.0
        });
        let filleted = build_filleted_polygon(&solid.profile, solid.fillet_radius, 4);
        let (x0, y0, _, _) = polygon_bounds(&filleted);
        assert!(x0 < 0.0, "preset 0 profile extends into negative X");

        let cp = solid_to_cut_part(&solid, &mats, 0).unwrap();
        assert_eq!(cp.grain, GrainDirection::Length);
        assert_eq!(cp.ops.len(), 2);
        // Hole 0: x=700, y=375, r=30 -> shifted by (-x0, -y0), diameter=60
        assert!((cp.ops[0].x - (700.0 - x0)).abs() < 1e-2);
        assert!((cp.ops[0].y - (375.0 - y0)).abs() < 1e-2);
        assert!((cp.ops[0].diameter - 60.0).abs() < 1e-2);
        assert!((cp.ops[0].depth - 36.0).abs() < 1e-2);
        // Hole 1: over-deep hole must clamp to solid.thickness (36.0)
        assert!((cp.ops[1].diameter - 25.0).abs() < 1e-2);
        assert!((cp.ops[1].depth - solid.thickness).abs() < 1e-2);

        // Degenerate <3-vertex solid returns None
        solid.profile.truncate(2);
        assert!(solid_to_cut_part(&solid, &mats, 0).is_none());
    }
}
