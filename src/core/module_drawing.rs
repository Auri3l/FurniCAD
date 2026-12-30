use super::cabinet_engine::generate_cabinet_parts;
use super::i18n::{is_en, tr};
use super::room_engine::{cabinet_world_aabb, corner_local_geometry, wall_geom_info, wall_length};
use super::types::*;
use std::collections::HashMap;
use std::fmt::Write;

// ============================================================
// Pure-Rust 2D Technical Engineering Drawing Primitives
// Coordinate convention for every `DrawingView2D`:
// - Units are millimeters (`mm`), origin `(0, 0)` is top-left,
//   `+X` extends right, `+Y` extends downward (matches SVG & egui).
// - All primitives (`rects`, `lines`, `dims` + `offset`, `texts`,
//   `balloons`) fit cleanly inside `[0..bounds_w] x [0..bounds_h]`.
// - DXF export flips Y (`y_dxf = bounds_h - y`) into CAD Y-up space.
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawingLineStyle {
    SolidHeavy,
    SolidMedium,
    Thin,
    Dashed,
    CenterLine,
    Dimension,
    Hatch,
}

#[derive(Clone, Debug)]
pub struct DrawingLine {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub style: DrawingLineStyle,
    pub layer: &'static str,
}

#[derive(Clone, Debug)]
pub struct DrawingRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub fill_rgb: Option<[u8; 3]>,
    pub style: DrawingLineStyle,
    pub layer: &'static str,
}

#[derive(Clone, Debug)]
pub struct DrawingDim {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub offset: f32,
    pub label: String,
    pub vertical: bool,
}

#[derive(Clone, Debug)]
pub struct DrawingText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub size_mm: f32,
    pub bold: bool,
    pub align_center: bool,
}

#[derive(Clone, Debug)]
pub struct DrawingBalloon {
    pub number: usize,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
}

#[derive(Clone, Debug, Default)]
pub struct DrawingView2D {
    pub title: String,
    pub bounds_w: f32,
    pub bounds_h: f32,
    pub rects: Vec<DrawingRect>,
    pub lines: Vec<DrawingLine>,
    pub dims: Vec<DrawingDim>,
    pub texts: Vec<DrawingText>,
    pub balloons: Vec<DrawingBalloon>,
}

#[derive(Clone, Debug)]
pub struct ModulePartRow {
    pub balloon_no: usize,
    pub name: String,
    pub material: String,
    pub cut_l: f32,
    pub cut_w: f32,
    pub thickness: f32,
    pub qty: usize,
    pub band_summary: String,
    pub cnc_summary: String,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct ModuleDrawingSpec {
    pub module_code: String,
    pub module_name: String,
    pub category_label: String,
    pub dims_text: String,
    pub scale_label: String,
    pub project_name: String,
    pub customer_name: String,
    pub date_str: String,
    pub body_mat_name: String,
    pub front_mat_name: String,
    pub back_mat_name: String,
    pub base_support_label: String,
    pub assembly_notes: Vec<String>,
    pub front_view: DrawingView2D,
    pub front_xray_view: DrawingView2D,
    pub side_section: DrawingView2D,
    pub top_section: DrawingView2D,
    pub iso_callout: DrawingView2D,
    pub parts: Vec<ModulePartRow>,
    pub hardware: Vec<HardwareReq>,
}

// ============================================================
// Helper Formatting & Geometry Utilities
// ============================================================

fn resolve_mat_name(mats: &[MaterialItem], id: &str, fallback: &str) -> String {
    mats.iter()
        .find(|m| m.id == id)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| fallback.to_string())
}

fn summarize_edge_banding(eb: &EdgeBandingSpec) -> String {
    let vals = [eb.top, eb.bottom, eb.left, eb.right];
    let nonzero: Vec<f32> = vals.iter().copied().filter(|&v| v > 0.01).collect();
    if nonzero.is_empty() {
        return tr("Yok", "None").to_string();
    }
    if nonzero.len() == 4 && nonzero.iter().all(|&v| (v - nonzero[0]).abs() < 0.05) {
        return if is_en() {
            format!("4E {:.1}mm", nonzero[0])
        } else {
            format!("4K {:.1}mm", nonzero[0])
        };
    }
    let mut parts = Vec::new();
    let en = is_en();
    if eb.top > 0.01 {
        parts.push(format!("{}:{:.1}", if en { "T" } else { "Ü" }, eb.top));
    }
    if eb.bottom > 0.01 {
        parts.push(format!("{}:{:.1}", if en { "B" } else { "A" }, eb.bottom));
    }
    if eb.left > 0.01 {
        parts.push(format!("{}:{:.1}", if en { "L" } else { "S" }, eb.left));
    }
    if eb.right > 0.01 {
        parts.push(format!("{}:{:.1}", if en { "R" } else { "G" }, eb.right));
    }
    parts.join(" ")
}

fn summarize_cnc_ops(part: &CutPart) -> String {
    let mut minifix = 0usize;
    let mut dowel = 0usize;
    let mut shelf = 0usize;
    let mut hinge = 0usize;
    let mut handle = 0usize;
    let mut groove = 0usize;
    for op in &part.ops {
        match op.op_type {
            DrillingType::MinifixCam | DrillingType::MinifixPin => minifix += 1,
            DrillingType::Dowel => dowel += 1,
            DrillingType::ShelfPin => shelf += 1,
            DrillingType::HingeCup => hinge += 1,
            DrillingType::Handle => handle += 1,
            DrillingType::Groove => groove += 1,
            DrillingType::HingeScrew | DrillingType::DrawerSlide => {}
        }
    }
    let en = is_en();
    let mut tags = Vec::new();
    if !part.contour.is_empty() {
        tags.push(tr("CNC Kontur", "CNC Contour").to_string());
    }
    if groove > 0 {
        tags.push(tr("Kanal", "Groove").to_string());
    }
    if minifix > 0 {
        tags.push(format!("{} Minifix", minifix));
    }
    if dowel > 0 {
        tags.push(format!("{} {}", dowel, if en { "Dowel" } else { "Kavela" }));
    }
    if shelf > 0 {
        tags.push(format!("{} {}", shelf, if en { "Shelf Pin" } else { "Raf Pimi" }));
    }
    if hinge > 0 {
        tags.push(format!("{} {}", hinge, if en { "Hinge" } else { "Menteşe" }));
    }
    if handle > 0 {
        tags.push(format!("{} {}", handle, if en { "Handle" } else { "Kulp" }));
    }
    if tags.is_empty() {
        tr("Düz Kesim", "Straight Cut").to_string()
    } else {
        tags.join(", ")
    }
}

fn pick_scale_label(w: f32, h: f32, d: f32) -> String {
    let max_dim = w.max(h).max(d);
    if max_dim <= 950.0 {
        "1:10".to_string()
    } else if max_dim <= 1500.0 {
        "1:15".to_string()
    } else if max_dim <= 2250.0 {
        "1:20".to_string()
    } else {
        "1:25".to_string()
    }
}

fn consolidate_hardware(reqs: Vec<HardwareReq>) -> Vec<HardwareReq> {
    let mut order: Vec<String> = Vec::new();
    let mut map: HashMap<String, HardwareReq> = HashMap::new();
    for req in reqs {
        if let Some(existing) = map.get_mut(&req.hardware_id) {
            existing.quantity += req.quantity;
        } else {
            order.push(req.hardware_id.clone());
            map.insert(req.hardware_id.clone(), req);
        }
    }
    order
        .into_iter()
        .filter_map(|k| {
            map.remove(&k).map(|mut r| {
                r.quantity = (r.quantity * 100.0).round() / 100.0;
                r
            })
        })
        .collect()
}

fn add_hatch_lines(
    view: &mut DrawingView2D,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    step: f32,
    layer: &'static str,
) {
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let s = step.max(12.0);
    let mut d = s * 0.5;
    let max_d = w + h;
    while d < max_d {
        let x1 = x + (d - h).max(0.0);
        let y1 = y + d.min(h);
        let x2 = x + d.min(w);
        let y2 = y + (d - w).max(0.0);
        view.lines.push(DrawingLine {
            x1,
            y1,
            x2,
            y2,
            style: DrawingLineStyle::Hatch,
            layer,
        });
        d += s;
    }
}

fn push_door_swing_symbol(
    view: &mut DrawingView2D,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    swing: DoorSwing,
) {
    let mx = x + w * 0.5;
    let my = y + h * 0.5;
    match swing {
        DoorSwing::Left => {
            // Hinge on left edge, apex at mid-right (handle side)
            view.lines.push(DrawingLine {
                x1: x,
                y1: y,
                x2: x + w,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
            view.lines.push(DrawingLine {
                x1: x,
                y1: y + h,
                x2: x + w,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
        }
        DoorSwing::Right => {
            // Hinge on right edge, apex at mid-left (handle side)
            view.lines.push(DrawingLine {
                x1: x + w,
                y1: y,
                x2: x,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
            view.lines.push(DrawingLine {
                x1: x + w,
                y1: y + h,
                x2: x,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
        }
        DoorSwing::Lift => {
            // Top-hinged lift-up door: apex points down to bottom-center
            view.lines.push(DrawingLine {
                x1: x,
                y1: y,
                x2: mx,
                y2: y + h,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
            view.lines.push(DrawingLine {
                x1: x + w,
                y1: y,
                x2: mx,
                y2: y + h,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
        }
        DoorSwing::Sliding => {
            let aw = (w * 0.28).clamp(35.0, 120.0);
            let ah = 14.0_f32.min(h * 0.12);
            view.lines.push(DrawingLine {
                x1: mx - aw,
                y1: my,
                x2: mx + aw,
                y2: my,
                style: DrawingLineStyle::CenterLine,
                layer: "EKSEN",
            });
            for dir in [-1.0_f32, 1.0_f32] {
                let tip = mx + dir * aw;
                view.lines.push(DrawingLine {
                    x1: tip,
                    y1: my,
                    x2: tip - dir * ah,
                    y2: my - ah * 0.55,
                    style: DrawingLineStyle::CenterLine,
                    layer: "EKSEN",
                });
                view.lines.push(DrawingLine {
                    x1: tip,
                    y1: my,
                    x2: tip - dir * ah,
                    y2: my + ah * 0.55,
                    style: DrawingLineStyle::CenterLine,
                    layer: "EKSEN",
                });
            }
        }
        DoorSwing::Double => {
            view.lines.push(DrawingLine {
                x1: x,
                y1: y,
                x2: x + w,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
            view.lines.push(DrawingLine {
                x1: x,
                y1: y + h,
                x2: x + w,
                y2: my,
                style: DrawingLineStyle::Dashed,
                layer: "EKSEN",
            });
        }
    }
}

fn push_door_handle_symbol(
    view: &mut DrawingView2D,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    swing: DoorSwing,
    cab: &CabinetModule,
) {
    if cab.handle_style == HandleStyle::Gola || cab.door_profile == DoorProfile::Gola {
        return;
    }
    let bar_len = match cab.handle_style {
        HandleStyle::Knob => 18.0,
        HandleStyle::EdgeProfile => 90.0,
        HandleStyle::Bar160 => 140.0_f32.min(h * 0.45).max(40.0),
        HandleStyle::Gola => return,
    };
    match swing {
        DoorSwing::Lift => {
            let hx = x + w * 0.5 - bar_len * 0.5;
            let hy = y + h - 38.0_f32.min(h * 0.2);
            view.rects.push(DrawingRect {
                x: hx,
                y: hy - 5.0,
                w: bar_len,
                h: 10.0,
                fill_rgb: Some([71, 85, 105]),
                style: DrawingLineStyle::SolidMedium,
                layer: "GOVDE",
            });
        }
        DoorSwing::Sliding => {
            let hx = x + 36.0;
            let hy = y + h * 0.5 - bar_len * 0.5;
            view.rects.push(DrawingRect {
                x: hx - 5.0,
                y: hy,
                w: 10.0,
                h: bar_len,
                fill_rgb: Some([71, 85, 105]),
                style: DrawingLineStyle::SolidMedium,
                layer: "GOVDE",
            });
        }
        _ => {
            let hx = if swing == DoorSwing::Right {
                x + 36.0_f32.min(w * 0.2)
            } else {
                x + w - 36.0_f32.min(w * 0.2)
            };
            let is_upper = cab.category.is_wall_hung()
                || cab.category == CabinetCategory::TopBridgeCabinet
                || y < 260.0 && cab.height > 1500.0;
            let hy = if is_upper {
                (y + h - bar_len - 45.0).max(y + 20.0)
            } else {
                (y + 55.0).min(y + h - bar_len - 20.0).max(y + 16.0)
            };
            view.rects.push(DrawingRect {
                x: hx - 5.0,
                y: hy,
                w: 10.0,
                h: bar_len,
                fill_rgb: Some([71, 85, 105]),
                style: DrawingLineStyle::SolidMedium,
                layer: "GOVDE",
            });
        }
    }
}

fn format_mat_with_thickness(mat_name: &str, thickness: f32) -> String {
    if mat_name.to_ascii_lowercase().contains("mm") {
        mat_name.to_string()
    } else {
        format!("{:.0}mm {}", thickness, mat_name)
    }
}

fn build_assembly_notes(
    cab: &CabinetModule,
    body_mat: &str,
    front_mat: &str,
    back_mat: &str,
    notches: &[CabinetNotch],
) -> Vec<String> {
    let t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let bt = if cab.back_thickness > 2.0 {
        cab.back_thickness
    } else {
        8.0
    };
    let mut notes = Vec::new();
    let en = is_en();

    if en {
        notes.push(format!(
            "Carcass: {} ({:.1}mm PVC) | Front: {} ({:.1}mm 4E PVC) | Back: {} ({}).",
            format_mat_with_thickness(body_mat, t),
            cab.body_band_thickness,
            front_mat,
            cab.front_band_thickness,
            format_mat_with_thickness(back_mat, bt),
            cab.back_type.label()
        ));
    } else {
        notes.push(format!(
            "Gövde: {} ({:.1}mm PVC) | Kapak: {} ({:.1}mm 4K PVC) | Arkalık: {} ({}).",
            format_mat_with_thickness(body_mat, t),
            cab.body_band_thickness,
            front_mat,
            cab.front_band_thickness,
            format_mat_with_thickness(back_mat, bt),
            cab.back_type.label()
        ));
    }

    if cab.category.is_wall_hung() || cab.category == CabinetCategory::TopBridgeCabinet || cab.y > 10.0 {
        if en {
            notes.push(format!(
                "Wall-hung mounting: Bottom elevation Y = +{:.0}mm, Top = +{:.0}mm.",
                cab.y,
                cab.y + cab.height
            ));
        } else {
            notes.push(format!(
                "Duvar askı montajı: Alt kot Y = +{:.0}mm, Üst kot = +{:.0}mm.",
                cab.y,
                cab.y + cab.height
            ));
        }
    } else if cab.plinth_height > 0.0 {
        match cab.base_support {
            BaseSupportMode::VisibleLegs => notes.push(if en {
                format!(
                    "Floor support: {} visible legs (H = {:.0}mm, no plinth).",
                    cab.leg_style.label(),
                    cab.plinth_height
                )
            } else {
                format!(
                    "Zemin desteği: {} görünür ayak (H = {:.0}mm, bazasız).",
                    cab.leg_style.label(),
                    cab.plinth_height
                )
            }),
            BaseSupportMode::ContinuousPlinth => notes.push(if en {
                format!(
                    "Plinth: Continuous run plinth (H = {:.0}mm, 45mm front setback).",
                    cab.plinth_height
                )
            } else {
                format!(
                    "Baza: Birleşik sıra baza (H = {:.0}mm, ön yüzeyden 45mm geri çekili).",
                    cab.plinth_height
                )
            }),
            BaseSupportMode::PlinthBoard => notes.push(if en {
                format!(
                    "Plinth: Per-module plinth board (H = {:.0}mm, 45mm front setback).",
                    cab.plinth_height
                )
            } else {
                format!(
                    "Baza: Tekil modül bazası (H = {:.0}mm, 45mm geri çekili).",
                    cab.plinth_height
                )
            }),
            BaseSupportMode::None => {}
        }
    }

    match cab.category {
        CabinetCategory::Fridge => {
            let niche_h = cab
                .fridge_niche_height_mm
                .clamp(1500.0, (cab.height - 220.0).max(1500.0));
            let vent = cab.fridge_vent_gap_mm.clamp(20.0, 100.0);
            let top_h = (cab.height - niche_h).max(200.0);
            if en {
                notes.push(format!(
                    "Fridge niche (H={:.0}mm) has no floor panel and no back panel (direct floor seating).",
                    niche_h
                ));
                notes.push(format!(
                    "Over-fridge top cabinet (H={:.0}mm, {}) is offset {:.0}mm forward from rear wall for airflow chimney.",
                    top_h,
                    if cab.fridge_top_door_swing == DoorSwing::Lift {
                        "Lift-Up / Aventos"
                    } else {
                        "Double Door"
                    },
                    vent
                ));
            } else {
                notes.push(format!(
                    "Buzdolabı nişi (H={:.0}mm) tabansız ve arkalıksızdır (doğrudan zemin oturumu).",
                    niche_h
                ));
                notes.push(format!(
                    "Üst dolap (H={:.0}mm, {}) arka duvardan {:.0}mm öne alınarak hava bacası bırakılacaktır.",
                    top_h,
                    if cab.fridge_top_door_swing == DoorSwing::Lift {
                        "Kalkar Kapak / Aventos"
                    } else {
                        "Çift Kapak"
                    },
                    vent
                ));
            }
        }
        CabinetCategory::OvenTall => {
            let base_h = cab.oven_base_height_mm.clamp(450.0, 900.0);
            if cab.has_microwave_niche {
                notes.push(if en {
                    format!(
                        "4-Zone tower: Lower ({:.0}mm) + Oven niche (595mm) + Microwave niche (380mm) + Upper cabinet; open 50mm rear airflow chimney.",
                        base_h
                    )
                } else {
                    format!(
                        "4-Bölgeli kule: Alt ({:.0}mm) + Fırın nişi (595mm) + Mikrodalga nişi (380mm) + Üst dolap; arka 50mm hava bacası açık.",
                        base_h
                    )
                });
            } else {
                notes.push(if en {
                    format!(
                        "Built-in oven tower: Lower zone {:.0}mm, Oven niche net 595mm (no back panel, 50mm rear ventilation channel).",
                        base_h
                    )
                } else {
                    format!(
                        "Ankastre fırın kulesi: Alt bölge {:.0}mm, Fırın nişi net 595mm (arkalıksız, 50mm arka havalandırma kanalı).",
                        base_h
                    )
                });
            }
        }
        CabinetCategory::Dishwasher => {
            if en {
                let mode = if cab.dishwasher_fully_integrated {
                    "Fully Integrated (hidden controls, full door panel)"
                } else {
                    "Semi-Integrated (top 140mm inox control strip visible)"
                };
                notes.push(format!(
                    "Built-in dishwasher niche ({}) — NO wood carcass, front panel mounts directly to appliance (no cup hinges).",
                    mode
                ));
            } else {
                let mode = if cab.dishwasher_fully_integrated {
                    "Tam Ankastre (gizli kumanda, tam kapak)"
                } else {
                    "Yarı Ankastre (üst 140mm inox kumanda paneli görünür)"
                };
                notes.push(format!(
                    "Ankastre bulaşık makinesi nişi ({}) — ahşap gövde YOKTUR, yalnız ön kapak makineye bağlanır (tas menteşe açılmaz).",
                    mode
                ));
            }
        }
        CabinetCategory::Sink => {
            if en {
                notes.push(format!(
                    "Sink top 100mm upright vertical front/rear rails{}{}.",
                    if cab.sink_plumbing_open_back {
                        " | Open plumbing back (140mm lower rail)"
                    } else {
                        ""
                    },
                    if cab.sink_alu_tray {
                        " | Aluminum base drip liner tray"
                    } else {
                        ""
                    }
                ));
            } else {
                notes.push(format!(
                    "Evye üstü 100mm düşey (dik) ön/arka bağlantı kayıtları{}{}.",
                    if cab.sink_plumbing_open_back {
                        " | Açık tesisat arkası (140mm alt kayıt)"
                    } else {
                        ""
                    },
                    if cab.sink_alu_tray {
                        " | Taban alüminyum koruyucu tepsi"
                    } else {
                        ""
                    }
                ));
            }
        }
        CabinetCategory::Hob => {
            notes.push(
                tr(
                    "Ocak altı 3 çekmece standardı: Üst sığ kaşıklık (55mm ısı boşluğu) + 2 derin tencere çekmecesi + ısı bariyeri.",
                    "Hob base 3-drawer standard: Shallow top cutlery drawer (55mm heat clearance) + 2 deep pot drawers + heat shield.",
                )
                .to_string(),
            );
        }
        CabinetCategory::Hood => {
            let hc = &cab.hood_config;
            match hc.style {
                HoodStyle::FrontWoodFascia => notes.push(if en {
                    format!(
                        "Front wood hood: Fascia H={:.0}mm, 2×{:.0}mm mounting rails, Ø{:.0}mm duct{}.",
                        hc.fascia_height_mm,
                        hc.rail_width_mm,
                        hc.duct_diameter_mm,
                        if hc.show_chimney_box {
                            " + wood chimney box"
                        } else {
                            ""
                        }
                    )
                } else {
                    format!(
                        "Ön ahşap davlumbaz: Klapa H={:.0}mm, 2×{:.0}mm bağlantı kaydı, Ø{:.0}mm baca{}.",
                        hc.fascia_height_mm,
                        hc.rail_width_mm,
                        hc.duct_diameter_mm,
                        if hc.show_chimney_box {
                            " + ahşap baca kapatma"
                        } else {
                            ""
                        }
                    )
                }),
                HoodStyle::BuiltInCabinet => notes.push(if en {
                    format!(
                        "Built-in cabinet range hood (cutout bottom panel), Ø{:.0}mm exhaust duct.",
                        hc.duct_diameter_mm
                    )
                } else {
                    format!(
                        "Dolap içi gömme davlumbaz (alt tabla kesimli), Ø{:.0}mm baca borusu.",
                        hc.duct_diameter_mm
                    )
                }),
                HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass => notes.push(if en {
                    format!(
                        "Exposed wall-mount hood ({} / {}), no wood carcass manufactured.",
                        hc.style.label(),
                        hc.finish.label()
                    )
                } else {
                    format!(
                        "Duvar tipi açık davlumbaz ({} / {}), ahşap gövde üretilmez.",
                        hc.style.label(),
                        hc.finish.label()
                    )
                }),
            }
        }
        CabinetCategory::BlindCornerBase => {
            notes.push(if en {
                format!(
                    "Blind corner ({} side blind): ~52% fixed panel + 50mm handle clearance post + active access door.",
                    if cab.blind_corner_side_right { "Right" } else { "Left" }
                )
            } else {
                format!(
                    "Kör köşe ({} taraf kör): ~52% sabit kapama + 50mm kulp payı köşe dikmesi + aktif erişim kapağı.",
                    if cab.blind_corner_side_right { "Sağ" } else { "Sol" }
                )
            });
        }
        CabinetCategory::CornerLBase
        | CabinetCategory::CornerLWall
        | CabinetCategory::CornerWardrobe => {
            let cg = corner_local_geometry(cab);
            let front_desc = if cg.is_diagonal {
                tr("Çapraz Ön Kapak (5-noktalı köşe)", "Diagonal Front Door (5-point corner)")
            } else if (cg.angle_deg - 90.0).abs() > 3.0 {
                tr("Açılı Köşe Menteşesi (6-noktalı gönye)", "Angled Corner Hinge (6-point miter)")
            } else {
                tr("165° katlanır köşe menteşesi", "165° bi-fold corner hinge")
            };
            notes.push(if en {
                format!(
                    "{:.0}° Parametric Corner module: Arm A = {:.0}×{:.0}mm, Arm B = {:.0}×{:.0}mm ({}).",
                    cg.angle_deg, cg.eff_wa, cg.da, cg.eff_wb, cg.db, front_desc
                )
            } else {
                format!(
                    "{:.0}° Parametrik Köşe modül: Kol A = {:.0}×{:.0}mm, Kol B = {:.0}×{:.0}mm ({}).",
                    cg.angle_deg, cg.eff_wa, cg.da, cg.eff_wb, cg.db, front_desc
                )
            });
        }
        CabinetCategory::SlopedWardrobe => {
            notes.push(if en {
                format!(
                    "Sloped ceiling cut ({} end H={:.0}mm, CNC contour back and doors).",
                    if cab.slope_side == 1 { "Left" } else { "Right" },
                    cab.slope_end_height
                )
            } else {
                format!(
                    "Eğimli tavan kesimi ({} uç H={:.0}mm, CNC kontur arkalık ve kapaklar).",
                    if cab.slope_side == 1 { "Sol" } else { "Sağ" },
                    cab.slope_end_height
                )
            });
        }
        _ => {}
    }

    if cab.left_end_panel != EndPanelMode::None || cab.right_end_panel != EndPanelMode::None {
        notes.push(if en {
            format!(
                "Decorative end panels: Left = {}, Right = {}.",
                cab.left_end_panel.label(),
                cab.right_end_panel.label()
            )
        } else {
            format!(
                "Dekoratif yan kapama: Sol = {}, Sağ = {}.",
                cab.left_end_panel.label(),
                cab.right_end_panel.label()
            )
        });
    }
    if cab.crown_mode != TrimJoinMode::None {
        notes.push(if en {
            format!(
                "Top crown molding: {} (H={:.0}mm).",
                cab.crown_mode.label(),
                cab.crown_height_mm
            )
        } else {
            format!(
                "Üst taç profili: {} (H={:.0}mm).",
                cab.crown_mode.label(),
                cab.crown_height_mm
            )
        });
    }
    if let Some(n) = notches.first() {
        notes.push(if en {
            format!(
                "Column/beam notch: {} ({:.0}×{:.0}mm) CNC contour milling.",
                n.structure_name, n.notch_w, n.notch_d
            )
        } else {
            format!(
                "Kolon/kiriş kertmesi: {} ({:.0}×{:.0}mm) CNC kontur işlenecektir.",
                n.structure_name, n.notch_w, n.notch_d
            )
        });
    }
    if cab.use_minifix || cab.use_dowels {
        let dowel_str = if en { "Dowel Ø8" } else { "Kavela Ø8" };
        notes.push(if en {
            format!(
                "Carcass joinery: {}{} | Handle: {}.",
                if cab.use_minifix { "Minifix Ø15" } else { "" },
                if cab.use_dowels {
                    if cab.use_minifix { format!(" + {}", dowel_str) } else { dowel_str.to_string() }
                } else {
                    String::new()
                },
                cab.handle_style.label()
            )
        } else {
            format!(
                "Gövde birleşim: {}{} | Kulp: {}.",
                if cab.use_minifix { "Minifix Ø15" } else { "" },
                if cab.use_dowels {
                    if cab.use_minifix { " + Kavela Ø8" } else { "Kavela Ø8" }
                } else {
                    ""
                },
                cab.handle_style.label()
            )
        });
    }

    notes
}

// ============================================================
// Front View (Exterior) & Front X-Ray View (Internal / Kapaksız)
// ============================================================

fn build_front_view(
    cab: &CabinetModule,
    boxes: &[Part3DBox],
    xray: bool,
) -> DrawingView2D {
    let t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let left_ep = match cab.left_end_panel {
        EndPanelMode::None => 0.0,
        EndPanelMode::GlassSide => 6.0,
        _ => t,
    };
    let right_ep = match cab.right_end_panel {
        EndPanelMode::None => 0.0,
        EndPanelMode::GlassSide => 6.0,
        _ => t,
    };
    let crown_h = if cab.crown_mode == TrimJoinMode::PerModule {
        cab.crown_height_mm.clamp(30.0, 120.0)
    } else {
        0.0
    };
    let lr_h = if cab.light_rail_mode == TrimJoinMode::PerModule {
        30.0
    } else {
        0.0
    };

    let x_min_w = -left_ep;
    let x_max_w = cab.width + right_ep;
    let y_min_w = -lr_h;
    let duct_extra = if cab.category == CabinetCategory::Hood || cab.appliance == ApplianceType::Hood {
        120.0
    } else {
        0.0
    };
    let y_max_w = cab.height + crown_h.max(duct_extra);

    let ml = 265.0_f32;
    let mr = 175.0_f32;
    let mt = 168.0_f32;
    let mb = if (left_ep + right_ep) > 0.1 { 155.0 } else { 110.0 };
    let span_w = (x_max_w - x_min_w).max(100.0);
    let span_h = (y_max_w - y_min_w).max(150.0);

    let mut view = DrawingView2D {
        title: if xray {
            tr("ÖN İÇ GÖRÜNÜŞ (KAPAKSIZ / X-RAY)", "FRONT INTERIOR (X-RAY)").to_string()
        } else {
            tr("ÖN GÖRÜNÜŞ", "FRONT ELEVATION").to_string()
        },
        bounds_w: ml + span_w + mr,
        bounds_h: mt + span_h + mb,
        ..Default::default()
    };

    let fx = |wx: f32| ml + (wx - x_min_w);
    let fy = |wy: f32| mt + (y_max_w - wy);

    // Reference ground / mounting datum line
    let datum_y = fy(0.0);
    view.lines.push(DrawingLine {
        x1: fx(x_min_w - 40.0),
        y1: datum_y,
        x2: fx(x_max_w + 40.0),
        y2: datum_y,
        style: DrawingLineStyle::CenterLine,
        layer: "EKSEN",
    });
    if cab.y > 1.0 {
        view.texts.push(DrawingText {
            x: fx(x_max_w + 44.0),
            y: datum_y + 4.0,
            text: format!("{} +{:.0}", tr("KOT", "ELV"), cab.y),
            size_mm: 24.0,
            bold: false,
            align_center: false,
        });
    } else {
        view.texts.push(DrawingText {
            x: fx(x_max_w + 44.0),
            y: datum_y + 4.0,
            text: "±0.00".to_string(),
            size_mm: 24.0,
            bold: false,
            align_center: false,
        });
    }

    // 1. Structural carcass / sides / plinth / legs / appliances
    let box_h = (cab.height - cab.plinth_height).max(150.0);
    let inner_w = (cab.width - 2.0 * t).max(40.0);

    // Draw carcass silhouette / structural boxes
    for b in boxes {
        let bx0 = b.cx - b.w * 0.5;
        let by1 = b.cy + b.h * 0.5;
        let draw_x = fx(bx0);
        let draw_y = fy(by1);

        match b.role {
            Part3DRole::SideLeft | Part3DRole::SideRight => {
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: draw_y,
                    w: b.w,
                    h: b.h,
                    fill_rgb: if xray { Some([226, 232, 240]) } else { Some([248, 250, 252]) },
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "GOVDE",
                });
            }
            Part3DRole::EndPanel => {
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: draw_y,
                    w: b.w,
                    h: b.h,
                    fill_rgb: Some([226, 232, 240]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "GOVDE",
                });
            }
            Part3DRole::Plinth => {
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: draw_y,
                    w: b.w,
                    h: b.h,
                    fill_rgb: Some([226, 232, 240]),
                    style: DrawingLineStyle::SolidMedium,
                    layer: "GOVDE",
                });
            }
            Part3DRole::Leg => {
                if b.cz >= cab.depth * 0.5 {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: Some([148, 163, 184]),
                        style: DrawingLineStyle::SolidMedium,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::Crown | Part3DRole::LightRail => {
                if b.w > 60.0 {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: Some([241, 245, 249]),
                        style: DrawingLineStyle::SolidMedium,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::HoodDuct => {
                let capped_top = by1.min(y_max_w);
                let bot = (b.cy - b.h * 0.5).max(0.0);
                let dh = (capped_top - bot).max(40.0);
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: fy(capped_top),
                    w: b.w,
                    h: dh,
                    fill_rgb: Some([226, 232, 240]),
                    style: DrawingLineStyle::Dashed,
                    layer: "GOVDE",
                });
                view.lines.push(DrawingLine {
                    x1: fx(b.cx),
                    y1: fy(capped_top),
                    x2: fx(b.cx),
                    y2: fy(bot),
                    style: DrawingLineStyle::CenterLine,
                    layer: "EKSEN",
                });
            }
            Part3DRole::HoodRail => {
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: draw_y,
                    w: b.w,
                    h: b.h,
                    fill_rgb: Some([219, 234, 254]),
                    style: if xray {
                        DrawingLineStyle::SolidMedium
                    } else {
                        DrawingLineStyle::Dashed
                    },
                    layer: "KESIT",
                });
            }
            Part3DRole::HoodFascia => {
                if !xray {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: Some([241, 245, 249]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                    view.texts.push(DrawingText {
                        x: fx(b.cx),
                        y: fy(b.cy) + 8.0,
                        text: format!("{} ({:.0}mm)", tr("ÖN KLAPA", "FASCIA"), b.h),
                        size_mm: 24.0,
                        bold: true,
                        align_center: true,
                    });
                } else {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: None,
                        style: DrawingLineStyle::Dashed,
                        layer: "EKSEN",
                    });
                }
            }
            Part3DRole::Appliance => {
                let fill = match b.appliance {
                    ApplianceType::Oven | ApplianceType::Microwave => Some([226, 232, 240]),
                    _ => Some([241, 245, 249]),
                };
                let style = if b.appliance == ApplianceType::Dishwasher && !xray {
                    DrawingLineStyle::Dashed
                } else {
                    DrawingLineStyle::SolidMedium
                };
                view.rects.push(DrawingRect {
                    x: draw_x,
                    y: draw_y,
                    w: b.w,
                    h: b.h,
                    fill_rgb: fill,
                    style,
                    layer: "GOVDE",
                });
                // Appliance centerlines + label
                view.lines.push(DrawingLine {
                    x1: fx(b.cx),
                    y1: draw_y + 10.0,
                    x2: fx(b.cx),
                    y2: draw_y + b.h - 10.0,
                    style: DrawingLineStyle::CenterLine,
                    layer: "EKSEN",
                });
                let app_lbl = match b.appliance {
                    ApplianceType::Fridge => {
                        // Draw freezer horizontal seam
                        let seam_y = draw_y + b.h * 0.62;
                        view.lines.push(DrawingLine {
                            x1: draw_x + 8.0,
                            y1: seam_y,
                            x2: draw_x + b.w - 8.0,
                            y2: seam_y,
                            style: DrawingLineStyle::SolidMedium,
                            layer: "GOVDE",
                        });
                        tr("BUZDOLABI NİŞİ", "FRIDGE NICHE")
                    }
                    ApplianceType::Oven => {
                        // Oven glass window
                        let gw = (b.w - 70.0).max(160.0);
                        let gh = (b.h * 0.56).max(160.0);
                        view.rects.push(DrawingRect {
                            x: fx(b.cx - gw * 0.5),
                            y: draw_y + b.h * 0.28,
                            w: gw,
                            h: gh,
                            fill_rgb: Some([203, 213, 225]),
                            style: DrawingLineStyle::Thin,
                            layer: "GOVDE",
                        });
                        tr("FIRIN (595mm)", "OVEN (595mm)")
                    }
                    ApplianceType::Microwave => {
                        let gw = (b.w - 90.0).max(140.0);
                        let gh = (b.h * 0.52).max(110.0);
                        view.rects.push(DrawingRect {
                            x: fx(b.cx - gw * 0.5),
                            y: draw_y + b.h * 0.24,
                            w: gw,
                            h: gh,
                            fill_rgb: Some([203, 213, 225]),
                            style: DrawingLineStyle::Thin,
                            layer: "GOVDE",
                        });
                        tr("MİKRODALGA (380mm)", "MICROWAVE (380mm)")
                    }
                    ApplianceType::Dishwasher => {
                        if b.h <= 150.0 {
                            "INOX PANEL"
                        } else {
                            tr("BULAŞIK MAK.", "DISHWASHER")
                        }
                    }
                    ApplianceType::Hood => tr("DAVLUMBAZ", "RANGE HOOD"),
                    _ => "",
                };
                if !app_lbl.is_empty() && b.h >= 60.0 {
                    view.texts.push(DrawingText {
                        x: fx(b.cx),
                        y: fy(b.cy) + 8.0,
                        text: app_lbl.to_string(),
                        size_mm: 24.0,
                        bold: true,
                        align_center: true,
                    });
                }
            }
            Part3DRole::Body => {
                // Draw structural horizontal/vertical body panels in X-ray (and BlindCorner fixed panel/post in Front)
                let is_blind_front = cab.category == CabinetCategory::BlindCornerBase
                    && b.d <= t + 2.0
                    && b.cz >= cab.depth - 2.0;
                if is_blind_front {
                    if !xray {
                        view.rects.push(DrawingRect {
                            x: draw_x,
                            y: draw_y,
                            w: b.w,
                            h: b.h,
                            fill_rgb: Some([241, 245, 249]),
                            style: DrawingLineStyle::SolidHeavy,
                            layer: "GOVDE",
                        });
                        if b.w > 100.0 {
                            add_hatch_lines(&mut view, draw_x, draw_y, b.w, b.h, 52.0, "KESIT");
                            view.texts.push(DrawingText {
                                x: fx(b.cx),
                                y: fy(b.cy) + 8.0,
                                text: tr("KÖR PANEL", "BLIND PANEL").to_string(),
                                size_mm: 24.0,
                                bold: true,
                                align_center: true,
                            });
                        } else {
                            view.texts.push(DrawingText {
                                x: fx(b.cx),
                                y: fy(b.cy) + 8.0,
                                text: "50".to_string(),
                                size_mm: 20.0,
                                bold: true,
                                align_center: true,
                            });
                        }
                    }
                } else if xray || b.poly.is_empty() {
                    if b.poly.is_empty() {
                        // Avoid drawing full back cladding over X-ray interior
                        let is_horizontal_or_divider = b.h <= t + 2.0
                            || b.w <= t + 2.0
                            || (cab.category == CabinetCategory::Sink && b.h <= 145.0);
                        if is_horizontal_or_divider && (xray || cab.door_count == 0 && cab.drawer_count == 0) {
                            view.rects.push(DrawingRect {
                                x: draw_x,
                                y: draw_y,
                                w: b.w,
                                h: b.h,
                                fill_rgb: Some([219, 234, 254]),
                                style: DrawingLineStyle::SolidMedium,
                                layer: "KESIT",
                            });
                        }
                    }
                }
            }
            Part3DRole::Shelf | Part3DRole::GlassShelf => {
                if xray || (cab.door_count == 0 && cab.drawer_count == 0) {
                    let fill = if b.role == Part3DRole::GlassShelf {
                        Some([186, 230, 253])
                    } else {
                        Some([226, 232, 240])
                    };
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h.max(8.0),
                        fill_rgb: fill,
                        style: DrawingLineStyle::SolidMedium,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::Rod => {
                // Hanging rods (wide horizontal chrome bars) in X-ray or open dressing
                if (xray || cab.door_count == 0) && b.w > 120.0 && b.h <= 32.0 {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h.max(12.0),
                        fill_rgb: Some([148, 163, 184]),
                        style: DrawingLineStyle::SolidMedium,
                        layer: "GOVDE",
                    });
                    if b.h >= 16.0 {
                        view.texts.push(DrawingText {
                            x: fx(b.cx),
                            y: draw_y - 10.0,
                            text: tr("ASKI BORUSU", "HANGING ROD").to_string(),
                            size_mm: 20.0,
                            bold: false,
                            align_center: true,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Show continuous plinth outline on front view when base_support == ContinuousPlinth
    if cab.plinth_height > 0.0 && cab.base_support == BaseSupportMode::ContinuousPlinth {
        view.rects.push(DrawingRect {
            x: fx(0.0),
            y: fy(cab.plinth_height),
            w: cab.width,
            h: cab.plinth_height,
            fill_rgb: Some([226, 232, 240]),
            style: DrawingLineStyle::Dashed,
            layer: "GOVDE",
        });
        view.texts.push(DrawingText {
            x: fx(cab.width * 0.5),
            y: fy(cab.plinth_height * 0.5) + 7.0,
            text: format!("{} ({:.0})", tr("BİRLEŞİK BAZA", "CONT. PLINTH"), cab.plinth_height),
            size_mm: 20.0,
            bold: false,
            align_center: true,
        });
    }

    // Fridge top ventilation gap callout
    if cab.category == CabinetCategory::Fridge {
        let niche_h = cab
            .fridge_niche_height_mm
            .clamp(1500.0, (cab.height - 220.0).max(1500.0));
        let vent = cab.fridge_vent_gap_mm.clamp(20.0, 100.0);
        let vx = fx(t);
        let vy = fy(niche_h);
        view.rects.push(DrawingRect {
            x: vx,
            y: vy,
            w: inner_w,
            h: vent,
            fill_rgb: Some([254, 243, 199]),
            style: DrawingLineStyle::Dashed,
            layer: "KESIT",
        });
        add_hatch_lines(&mut view, vx, vy, inner_w, vent, 28.0, "KESIT");
        view.texts.push(DrawingText {
            x: fx(cab.width * 0.5),
            y: vy + vent * 0.5 + 7.0,
            text: format!("{} {:.0}mm", tr("HAVALANDIRMA", "VENT GAP"), vent),
            size_mm: 20.0,
            bold: true,
            align_center: true,
        });
    }

    // 2. Doors & Drawers (Exterior in Front View; Dashed / Internal drawer boxes in X-Ray)
    let mut front_drawer_rects: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut front_door_rects: Vec<(f32, f32, f32, f32, DoorSwing)> = Vec::new();

    for b in boxes {
        let bx0 = b.cx - b.w * 0.5;
        let by1 = b.cy + b.h * 0.5;
        let draw_x = fx(bx0);
        let draw_y = fy(by1);

        match b.role {
            Part3DRole::Door | Part3DRole::Glass => {
                // Skip side glass end panels (thin in X)
                if b.w <= t + 2.0 && b.d > 100.0 {
                    continue;
                }
                front_door_rects.push((bx0, by1 - b.h, b.w, b.h, b.door_swing));
                if !xray {
                    let fill = if b.role == Part3DRole::Glass {
                        Some([224, 242, 254])
                    } else {
                        Some([255, 255, 255])
                    };
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: fill,
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                    if cab.door_profile == DoorProfile::Shaker
                        || cab.door_profile == DoorProfile::CncFramed
                        || b.role == Part3DRole::Glass
                    {
                        let inset = 55.0_f32.min(b.w * 0.18).min(b.h * 0.18);
                        if b.w > inset * 2.4 && b.h > inset * 2.4 {
                            view.rects.push(DrawingRect {
                                x: draw_x + inset,
                                y: draw_y + inset,
                                w: b.w - 2.0 * inset,
                                h: b.h - 2.0 * inset,
                                fill_rgb: None,
                                style: DrawingLineStyle::Thin,
                                layer: "GOVDE",
                            });
                        }
                    }
                    push_door_swing_symbol(&mut view, draw_x, draw_y, b.w, b.h, b.door_swing);
                    push_door_handle_symbol(&mut view, draw_x, draw_y, b.w, b.h, b.door_swing, cab);
                } else {
                    view.rects.push(DrawingRect {
                        x: draw_x,
                        y: draw_y,
                        w: b.w,
                        h: b.h,
                        fill_rgb: None,
                        style: DrawingLineStyle::Dashed,
                        layer: "EKSEN",
                    });
                }
            }
            Part3DRole::Drawer => {
                let is_front_klapa = b.d <= t + 2.0 && b.cz >= cab.depth - 5.0;
                if is_front_klapa {
                    front_drawer_rects.push((bx0, by1 - b.h, b.w, b.h));
                    if !xray {
                        view.rects.push(DrawingRect {
                            x: draw_x,
                            y: draw_y,
                            w: b.w,
                            h: b.h,
                            fill_rgb: Some([255, 255, 255]),
                            style: DrawingLineStyle::SolidHeavy,
                            layer: "GOVDE",
                        });
                        if cab.handle_style != HandleStyle::Gola
                            && cab.door_profile != DoorProfile::Gola
                        {
                            let hw = 140.0_f32.min(b.w * 0.35).max(40.0);
                            view.rects.push(DrawingRect {
                                x: fx(b.cx - hw * 0.5),
                                y: draw_y + 28.0_f32.min(b.h * 0.25),
                                w: hw,
                                h: 10.0,
                                fill_rgb: Some([71, 85, 105]),
                                style: DrawingLineStyle::SolidMedium,
                                layer: "GOVDE",
                            });
                        }
                    } else {
                        view.rects.push(DrawingRect {
                            x: draw_x,
                            y: draw_y,
                            w: b.w,
                            h: b.h,
                            fill_rgb: None,
                            style: DrawingLineStyle::Dashed,
                            layer: "EKSEN",
                        });
                    }
                } else if xray {
                    // Inner drawer box or drawer front/back inside X-ray
                    if b.w > 60.0 && b.h > 40.0 && b.d <= t + 2.0 {
                        view.rects.push(DrawingRect {
                            x: draw_x,
                            y: draw_y,
                            w: b.w,
                            h: b.h,
                            fill_rgb: Some([254, 249, 195]),
                            style: DrawingLineStyle::SolidMedium,
                            layer: "GOVDE",
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Outer carcass frame fallback for standard/sloped/L-corner if not drawn by sides
    if cab.category != CabinetCategory::Dishwasher
        && !(cab.category == CabinetCategory::Hood
            && matches!(
                cab.hood_config.style,
                HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass | HoodStyle::FrontWoodFascia
            ))
    {
        view.rects.push(DrawingRect {
            x: fx(0.0),
            y: fy(cab.height),
            w: cab.width,
            h: box_h,
            fill_rgb: None,
            style: DrawingLineStyle::SolidHeavy,
            layer: "GOVDE",
        });
    }

    // 3. Multi-Tier Dimension Chains
    // Top outer overall width
    let total_w = cab.width + left_ep + right_ep;
    view.dims.push(DrawingDim {
        x1: fx(x_min_w),
        y1: fy(y_max_w),
        x2: fx(x_max_w),
        y2: fy(y_max_w),
        offset: -112.0,
        label: format!("{:.0}", total_w),
        vertical: false,
    });

    // Top inner tier: carcass width or individual door/section widths
    if xray {
        // Show internal clear width(s)
        let sections = cab.section_count.clamp(1, 6);
        if sections > 1 && cab.category != CabinetCategory::Fridge && cab.category != CabinetCategory::OvenTall {
            let sec_w = ((inner_w - (sections - 1) as f32 * t) / sections as f32).max(40.0);
            for s in 0..sections {
                let sx0 = t + s as f32 * (sec_w + t);
                view.dims.push(DrawingDim {
                    x1: fx(sx0),
                    y1: fy(cab.height),
                    x2: fx(sx0 + sec_w),
                    y2: fy(cab.height),
                    offset: -46.0,
                    label: format!("{:.0}", sec_w),
                    vertical: false,
                });
            }
        } else if cab.category != CabinetCategory::Dishwasher {
            view.dims.push(DrawingDim {
                x1: fx(t),
                y1: fy(cab.height),
                x2: fx(cab.width - t),
                y2: fy(cab.height),
                offset: -46.0,
                label: format!("{} {:.0}", tr("İç", "Int."), inner_w),
                vertical: false,
            });
        }
    } else if cab.category == CabinetCategory::BlindCornerBase {
        let gap = cab.door_gap.max(2.0);
        let post_w = 50.0_f32;
        let blind_w = (cab.width * 0.52)
            .clamp(240.0, (cab.width - post_w - 220.0).max(240.0))
            .round();
        let active_dw = (cab.width - blind_w - post_w - 3.0 * gap).max(180.0).round();
        if cab.blind_corner_side_right {
            view.dims.push(DrawingDim {
                x1: fx(0.0),
                y1: fy(cab.height),
                x2: fx(active_dw + 2.0 * gap),
                y2: fy(cab.height),
                offset: -46.0,
                label: format!("{:.0}", active_dw),
                vertical: false,
            });
            view.dims.push(DrawingDim {
                x1: fx(cab.width - blind_w),
                y1: fy(cab.height),
                x2: fx(cab.width),
                y2: fy(cab.height),
                offset: -46.0,
                label: format!("{} {:.0}", tr("Kör", "Blind"), blind_w),
                vertical: false,
            });
        } else {
            view.dims.push(DrawingDim {
                x1: fx(0.0),
                y1: fy(cab.height),
                x2: fx(blind_w),
                y2: fy(cab.height),
                offset: -46.0,
                label: format!("{} {:.0}", tr("Kör", "Blind"), blind_w),
                vertical: false,
            });
            view.dims.push(DrawingDim {
                x1: fx(cab.width - active_dw - 2.0 * gap),
                y1: fy(cab.height),
                x2: fx(cab.width),
                y2: fy(cab.height),
                offset: -46.0,
                label: format!("{:.0}", active_dw),
                vertical: false,
            });
        }
    } else if front_door_rects.len() >= 2 && front_door_rects.len() <= 4 {
        let mut sorted = front_door_rects.clone();
        sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        // Only dimension top-tier unique X columns
        let mut last_x = -9999.0_f32;
        for (dx0, _dy0, dw, _dh, _) in sorted {
            if dx0 >= last_x - 5.0 {
                view.dims.push(DrawingDim {
                    x1: fx(dx0),
                    y1: fy(cab.height),
                    x2: fx(dx0 + dw),
                    y2: fy(cab.height),
                    offset: -46.0,
                    label: format!("{:.0}", dw),
                    vertical: false,
                });
                last_x = dx0 + dw;
            }
        }
    } else if (left_ep + right_ep) > 0.1 {
        view.dims.push(DrawingDim {
            x1: fx(0.0),
            y1: fy(cab.height),
            x2: fx(cab.width),
            y2: fy(cab.height),
            offset: -46.0,
            label: format!("{:.0}", cab.width),
            vertical: false,
        });
    }

    // Left outer overall height (cleanly separated from inner vertical zone tier)
    view.dims.push(DrawingDim {
        x1: fx(x_min_w),
        y1: fy(0.0),
        x2: fx(x_min_w),
        y2: fy(cab.height),
        offset: -175.0,
        label: format!("{:.0}", cab.height),
        vertical: true,
    });

    // Left inner vertical breakdown (category-specific)
    match cab.category {
        CabinetCategory::Fridge => {
            let niche_h = cab
                .fridge_niche_height_mm
                .clamp(1500.0, (cab.height - 220.0).max(1500.0));
            let top_h = (cab.height - niche_h).max(200.0);
            view.dims.push(DrawingDim {
                x1: fx(x_min_w),
                y1: fy(0.0),
                x2: fx(x_min_w),
                y2: fy(niche_h),
                offset: -60.0,
                label: format!("{} {:.0}", tr("Niş", "Niche"), niche_h),
                vertical: true,
            });
            view.dims.push(DrawingDim {
                x1: fx(x_min_w),
                y1: fy(niche_h),
                x2: fx(x_min_w),
                y2: fy(cab.height),
                offset: -60.0,
                label: format!("{:.0}", top_h),
                vertical: true,
            });
        }
        CabinetCategory::OvenTall => {
            let plinth = cab.plinth_height.max(0.0);
            let oven_h = 595.0_f32;
            let mw_h = 380.0_f32;
            let base_h = cab
                .oven_base_height_mm
                .clamp(450.0, 900.0)
                .min((box_h - oven_h - 2.0 * t).max(450.0));
            let base_top_y = plinth + base_h;
            let oven_y1 = base_top_y + oven_h;
            let after_oven_y = oven_y1 + t;
            let mw_active = cab.has_microwave_niche && (cab.height - after_oven_y) >= 560.0;
            if plinth > 0.0 {
                view.dims.push(DrawingDim {
                    x1: fx(x_min_w),
                    y1: fy(0.0),
                    x2: fx(x_min_w),
                    y2: fy(plinth),
                    offset: -60.0,
                    label: format!("{:.0}", plinth),
                    vertical: true,
                });
            }
            view.dims.push(DrawingDim {
                x1: fx(x_min_w),
                y1: fy(plinth),
                x2: fx(x_min_w),
                y2: fy(base_top_y),
                offset: -60.0,
                label: format!("{:.0}", base_h),
                vertical: true,
            });
            view.dims.push(DrawingDim {
                x1: fx(x_min_w),
                y1: fy(base_top_y),
                x2: fx(x_min_w),
                y2: fy(oven_y1),
                offset: -60.0,
                label: "595".to_string(),
                vertical: true,
            });
            if mw_active {
                let mw_y1 = after_oven_y + mw_h;
                let upper_y0 = mw_y1 + t;
                view.dims.push(DrawingDim {
                    x1: fx(x_min_w),
                    y1: fy(after_oven_y),
                    x2: fx(x_min_w),
                    y2: fy(mw_y1),
                    offset: -60.0,
                    label: "380".to_string(),
                    vertical: true,
                });
                if cab.height - upper_y0 > 80.0 {
                    view.dims.push(DrawingDim {
                        x1: fx(x_min_w),
                        y1: fy(upper_y0),
                        x2: fx(x_min_w),
                        y2: fy(cab.height),
                        offset: -60.0,
                        label: format!("{:.0}", cab.height - upper_y0),
                        vertical: true,
                    });
                }
            } else if cab.height - after_oven_y > 80.0 {
                view.dims.push(DrawingDim {
                    x1: fx(x_min_w),
                    y1: fy(after_oven_y),
                    x2: fx(x_min_w),
                    y2: fy(cab.height),
                    offset: -60.0,
                    label: format!("{:.0}", cab.height - after_oven_y),
                    vertical: true,
                });
            }
        }
        _ => {
            if cab.plinth_height > 0.0 {
                view.dims.push(DrawingDim {
                    x1: fx(x_min_w),
                    y1: fy(0.0),
                    x2: fx(x_min_w),
                    y2: fy(cab.plinth_height),
                    offset: -60.0,
                    label: format!("{:.0}", cab.plinth_height),
                    vertical: true,
                });
                view.dims.push(DrawingDim {
                    x1: fx(x_min_w),
                    y1: fy(cab.plinth_height),
                    x2: fx(x_min_w),
                    y2: fy(cab.height),
                    offset: -60.0,
                    label: format!("{:.0}", box_h),
                    vertical: true,
                });
            }
        }
    }

    // Right vertical dimensions: drawer front heights OR shelf clear heights in X-ray OR fascia height
    if !xray && !front_drawer_rects.is_empty() && front_drawer_rects.len() <= 5 {
        let mut sorted = front_drawer_rects;
        sorted.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (_dx, dy0, _dw, dh) in sorted {
            view.dims.push(DrawingDim {
                x1: fx(x_max_w),
                y1: fy(dy0),
                x2: fx(x_max_w),
                y2: fy(dy0 + dh),
                offset: 50.0,
                label: format!("{:.0}", dh),
                vertical: true,
            });
        }
    } else if xray {
        // Dimension clear interior shelf spacing from bottom inner face up to top inner face
        let mut shelf_ys: Vec<f32> = boxes
            .iter()
            .filter(|b| matches!(b.role, Part3DRole::Shelf | Part3DRole::GlassShelf))
            .map(|b| b.cy)
            .collect();
        shelf_ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        shelf_ys.dedup_by(|a, b| (*a - *b).abs() < 15.0);
        if !shelf_ys.is_empty() && shelf_ys.len() <= 6 {
            let mut prev_y = cab.plinth_height + t;
            for sy in shelf_ys {
                let clr = (sy - t * 0.5 - prev_y).max(0.0);
                if clr >= 40.0 {
                    view.dims.push(DrawingDim {
                        x1: fx(x_max_w),
                        y1: fy(prev_y),
                        x2: fx(x_max_w),
                        y2: fy(sy - t * 0.5),
                        offset: 52.0,
                        label: format!("{:.0}", clr),
                        vertical: true,
                    });
                }
                prev_y = sy + t * 0.5;
            }
            let top_clr = (cab.height - t - prev_y).max(0.0);
            if top_clr >= 40.0 {
                view.dims.push(DrawingDim {
                    x1: fx(x_max_w),
                    y1: fy(prev_y),
                    x2: fx(x_max_w),
                    y2: fy(cab.height - t),
                    offset: 52.0,
                    label: format!("{:.0}", top_clr),
                    vertical: true,
                });
            }
        }
    } else if cab.category == CabinetCategory::Hood
        && cab.hood_config.style == HoodStyle::FrontWoodFascia
    {
        let fh = cab.hood_config.fascia_height_mm.clamp(60.0, 650.0);
        let y0 = cab.hood_config.fascia_bottom_offset_mm;
        view.dims.push(DrawingDim {
            x1: fx(x_max_w),
            y1: fy(y0),
            x2: fx(x_max_w),
            y2: fy(y0 + fh),
            offset: 52.0,
            label: format!("{} {:.0}", tr("Klapa", "Fascia"), fh),
            vertical: true,
        });
    } else if crown_h > 0.0 {
        view.dims.push(DrawingDim {
            x1: fx(x_max_w),
            y1: fy(cab.height),
            x2: fx(x_max_w),
            y2: fy(cab.height + crown_h),
            offset: 50.0,
            label: format!("{} {:.0}", tr("Taç", "Crown"), crown_h),
            vertical: true,
        });
    }

    // Bottom carcass width reminder ONLY when decorative end panels make total width differ
    if (left_ep + right_ep) > 0.1 {
        view.dims.push(DrawingDim {
            x1: fx(0.0),
            y1: fy(0.0),
            x2: fx(cab.width),
            y2: fy(0.0),
            offset: 78.0,
            label: format!("{} {:.0}", tr("Gövde", "Body"), cab.width),
            vertical: false,
        });
    }

    // Subtle section cut indicator ticks (A-A vertical at centerline, B-B horizontal at mid-height)
    if !xray {
        let mid_x = fx(cab.width * 0.5);
        let top_mark = fy(cab.height) - 18.0;
        let bot_mark = fy(0.0) + 18.0;
        view.lines.push(DrawingLine {
            x1: mid_x,
            y1: top_mark - 12.0,
            x2: mid_x,
            y2: top_mark,
            style: DrawingLineStyle::Dimension,
            layer: "OLCU",
        });
        view.lines.push(DrawingLine {
            x1: mid_x,
            y1: bot_mark,
            x2: mid_x,
            y2: bot_mark + 12.0,
            style: DrawingLineStyle::Dimension,
            layer: "OLCU",
        });
        view.texts.push(DrawingText {
            x: mid_x + 14.0,
            y: top_mark - 2.0,
            text: "A".to_string(),
            size_mm: 22.0,
            bold: true,
            align_center: false,
        });
        view.texts.push(DrawingText {
            x: mid_x + 14.0,
            y: bot_mark + 12.0,
            text: "A".to_string(),
            size_mm: 22.0,
            bold: true,
            align_center: false,
        });
    }

    view
}

// ============================================================
// Side Section A-A (YAN KESİT A-A — Rear wall on left, Front on right)
// ============================================================

fn build_side_section(cab: &CabinetModule, boxes: &[Part3DBox]) -> DrawingView2D {
    let t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let body_d = cab.depth;
    let has_front = boxes
        .iter()
        .any(|b| matches!(b.role, Part3DRole::Door | Part3DRole::Drawer | Part3DRole::HoodFascia));
    let front_extra = if cab.category == CabinetCategory::Hood
        && cab.hood_config.style == HoodStyle::FrontWoodFascia
    {
        t + 2.0 + cab.hood_config.fascia_front_offset_mm.max(0.0)
    } else if cab.category == CabinetCategory::Hood
        && matches!(
            cab.hood_config.style,
            HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass
        )
    {
        140.0
    } else if has_front {
        t + 4.0
    } else {
        0.0
    };
    let crown_h = if cab.crown_mode == TrimJoinMode::PerModule {
        cab.crown_height_mm.clamp(30.0, 120.0)
    } else {
        0.0
    };
    let lr_h = if cab.light_rail_mode == TrimJoinMode::PerModule {
        30.0
    } else {
        0.0
    };
    let duct_extra = if cab.category == CabinetCategory::Hood || cab.appliance == ApplianceType::Hood {
        120.0
    } else {
        0.0
    };

    let wall_w = 34.0_f32;
    let z_min_w = -wall_w;
    let z_max_w = body_d + front_extra;
    let y_min_w = -lr_h;
    let y_max_w = cab.height + crown_h.max(duct_extra);

    let ml = 175.0_f32;
    let mr = 215.0_f32;
    let mt = 168.0_f32;
    let mb = 195.0_f32;

    let mut view = DrawingView2D {
        title: tr("YAN KESİT A-A", "SIDE SECTION A-A").to_string(),
        bounds_w: ml + (z_max_w - z_min_w) + mr,
        bounds_h: mt + (y_max_w - y_min_w) + mb,
        ..Default::default()
    };

    let sx = |wz: f32| ml + (wz - z_min_w);
    let sy = |wy: f32| mt + (y_max_w - wy);

    // 1. Rear wall section strip (z ∈ [-wall_w .. 0])
    view.rects.push(DrawingRect {
        x: sx(-wall_w),
        y: sy(y_max_w),
        w: wall_w,
        h: y_max_w - y_min_w,
        fill_rgb: Some([241, 245, 249]),
        style: DrawingLineStyle::Thin,
        layer: "KESIT",
    });
    add_hatch_lines(
        &mut view,
        sx(-wall_w),
        sy(y_max_w),
        wall_w,
        y_max_w - y_min_w,
        36.0,
        "KESIT",
    );
    view.lines.push(DrawingLine {
        x1: sx(0.0),
        y1: sy(y_max_w),
        x2: sx(0.0),
        y2: sy(y_min_w),
        style: DrawingLineStyle::SolidHeavy,
        layer: "GOVDE",
    });

    // Floor datum line
    view.lines.push(DrawingLine {
        x1: sx(-wall_w - 20.0),
        y1: sy(0.0),
        x2: sx(z_max_w + 40.0),
        y2: sy(0.0),
        style: DrawingLineStyle::CenterLine,
        layer: "EKSEN",
    });

    // 2. Side wall outline (background panel seen in elevation behind the cut)
    if cab.category != CabinetCategory::Dishwasher
        && !(cab.category == CabinetCategory::Hood
            && matches!(
                cab.hood_config.style,
                HoodStyle::ChimneyExposed | HoodStyle::SlopedGlass | HoodStyle::FrontWoodFascia
            ))
    {
        let box_h = (cab.height - cab.plinth_height).max(150.0);
        view.rects.push(DrawingRect {
            x: sx(0.0),
            y: sy(cab.height),
            w: body_d,
            h: box_h,
            fill_rgb: Some([252, 252, 253]),
            style: DrawingLineStyle::SolidMedium,
            layer: "GOVDE",
        });
    }

    // 3. Draw cut panels from Part3DBox projected onto (Z, Y)
    let mut drawn_shelves: Vec<(f32, f32)> = Vec::new();
    let mut seen_body_keys: Vec<(i32, i32, i32, i32)> = Vec::new();

    for b in boxes {
        let bz0 = b.cz - b.d * 0.5;
        let by1 = b.cy + b.h * 0.5;
        match b.role {
            Part3DRole::Body => {
                // Skip thin vertical dividers & side panels; show cut horizontal panels + sink vertical rails + rear plumbing rail
                let is_cut_member = b.h <= t + 2.0
                    || (cab.category == CabinetCategory::Sink && b.d <= t + 2.0 && b.h <= 145.0);
                if !is_cut_member {
                    continue;
                }
                let key = (
                    (bz0 / 4.0).round() as i32,
                    (by1 / 4.0).round() as i32,
                    (b.d / 4.0).round() as i32,
                    (b.h / 4.0).round() as i32,
                );
                if seen_body_keys.contains(&key) {
                    continue;
                }
                seen_body_keys.push(key);
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d,
                    h: b.h,
                    fill_rgb: Some([191, 219, 254]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "KESIT",
                });
            }
            Part3DRole::Back => {
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d.max(8.0),
                    h: b.h,
                    fill_rgb: Some([148, 163, 184]),
                    style: DrawingLineStyle::SolidMedium,
                    layer: "KESIT",
                });
            }
            Part3DRole::Shelf | Part3DRole::GlassShelf => {
                if !drawn_shelves.iter().any(|&(py, _)| (py - b.cy).abs() < 12.0) {
                    drawn_shelves.push((b.cy, b.d));
                    let fill = if b.role == Part3DRole::GlassShelf {
                        Some([186, 230, 253])
                    } else {
                        Some([203, 213, 225])
                    };
                    view.rects.push(DrawingRect {
                        x: sx(bz0),
                        y: sy(by1),
                        w: b.d,
                        h: b.h.max(8.0),
                        fill_rgb: fill,
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "KESIT",
                    });
                }
            }
            Part3DRole::Door | Part3DRole::Glass | Part3DRole::HoodFascia => {
                // Only front-facing doors (thin in Z)
                if b.d <= t + 4.0 && b.w > 40.0 {
                    let fill = if b.role == Part3DRole::Glass {
                        Some([224, 242, 254])
                    } else {
                        Some([226, 232, 240])
                    };
                    view.rects.push(DrawingRect {
                        x: sx(bz0),
                        y: sy(by1),
                        w: b.d,
                        h: b.h,
                        fill_rgb: fill,
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::HoodRail => {
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d,
                    h: b.h,
                    fill_rgb: Some([191, 219, 254]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "KESIT",
                });
            }
            Part3DRole::HoodDuct => {
                let capped_top = by1.min(y_max_w);
                let bot = (b.cy - b.h * 0.5).max(0.0);
                let dh = (capped_top - bot).max(40.0);
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(capped_top),
                    w: b.d,
                    h: dh,
                    fill_rgb: Some([226, 232, 240]),
                    style: DrawingLineStyle::Dashed,
                    layer: "GOVDE",
                });
                view.lines.push(DrawingLine {
                    x1: sx(b.cz),
                    y1: sy(capped_top),
                    x2: sx(b.cz),
                    y2: sy(bot),
                    style: DrawingLineStyle::CenterLine,
                    layer: "EKSEN",
                });
            }
            Part3DRole::Drawer => {
                let is_front = b.d <= t + 2.0 && b.cz >= body_d - 5.0;
                if is_front {
                    view.rects.push(DrawingRect {
                        x: sx(bz0),
                        y: sy(by1),
                        w: b.d,
                        h: b.h,
                        fill_rgb: Some([226, 232, 240]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                } else if b.w <= t + 2.0 && b.d > 120.0 {
                    // Drawer side profile in section
                    view.rects.push(DrawingRect {
                        x: sx(bz0),
                        y: sy(by1),
                        w: b.d,
                        h: b.h,
                        fill_rgb: Some([254, 249, 195]),
                        style: DrawingLineStyle::Dashed,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::Plinth => {
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d,
                    h: b.h,
                    fill_rgb: Some([203, 213, 225]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "KESIT",
                });
            }
            Part3DRole::Leg => {
                // Draw legs at front & rear Z
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d,
                    h: b.h,
                    fill_rgb: Some([148, 163, 184]),
                    style: DrawingLineStyle::SolidMedium,
                    layer: "GOVDE",
                });
            }
            Part3DRole::Crown | Part3DRole::LightRail => {
                if b.w > 60.0 {
                    view.rects.push(DrawingRect {
                        x: sx(bz0),
                        y: sy(by1),
                        w: b.d,
                        h: b.h,
                        fill_rgb: Some([219, 234, 254]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "KESIT",
                    });
                }
            }
            Part3DRole::Appliance => {
                view.rects.push(DrawingRect {
                    x: sx(bz0),
                    y: sy(by1),
                    w: b.d,
                    h: b.h,
                    fill_rgb: Some([241, 245, 249]),
                    style: DrawingLineStyle::Dashed,
                    layer: "GOVDE",
                });
            }
            _ => {}
        }
    }

    // Continuous plinth indicator in side section
    if cab.plinth_height > 0.0 && cab.base_support == BaseSupportMode::ContinuousPlinth {
        let pz = (body_d - 45.0).max(40.0) - t * 0.5;
        view.rects.push(DrawingRect {
            x: sx(pz),
            y: sy(cab.plinth_height),
            w: t,
            h: cab.plinth_height,
            fill_rgb: Some([203, 213, 225]),
            style: DrawingLineStyle::Dashed,
            layer: "KESIT",
        });
    }

    // Highlight 50mm rear ventilation channel for Fridge & OvenTall
    if matches!(cab.category, CabinetCategory::Fridge | CabinetCategory::OvenTall) {
        let vent = if cab.category == CabinetCategory::Fridge {
            cab.fridge_vent_gap_mm.clamp(20.0, 100.0)
        } else {
            50.0
        };
        let vy0 = if cab.category == CabinetCategory::OvenTall {
            cab.plinth_height + t
        } else {
            0.0
        };
        let vh = (cab.height - vy0).max(120.0);
        view.rects.push(DrawingRect {
            x: sx(0.0),
            y: sy(cab.height),
            w: vent,
            h: vh,
            fill_rgb: Some([254, 243, 199]),
            style: DrawingLineStyle::Dashed,
            layer: "EKSEN",
        });
        view.texts.push(DrawingText {
            x: sx(vent * 0.5),
            y: sy(vy0 + vh * 0.5),
            text: format!("{} {:.0}", tr("BACA", "VENT"), vent),
            size_mm: 18.0,
            bold: true,
            align_center: true,
        });
        view.dims.push(DrawingDim {
            x1: sx(0.0),
            y1: sy(cab.height),
            x2: sx(vent),
            y2: sy(cab.height),
            offset: -42.0,
            label: format!("{:.0}", vent),
            vertical: false,
        });
    } else if cab.category == CabinetCategory::Sink && cab.sink_plumbing_open_back {
        view.texts.push(DrawingText {
            x: sx(70.0),
            y: sy(cab.plinth_height + (cab.height - cab.plinth_height) * 0.55),
            text: tr("AÇIK TESİSAT", "OPEN PLUMBING").to_string(),
            size_mm: 20.0,
            bold: true,
            align_center: false,
        });
    }

    // 4. Side Section Dimensions (strictly separated tiers — zero overlapping labels)
    // Top outer tier: carcass depth D (cleanly above inner shelf/vent dims at -42)
    view.dims.push(DrawingDim {
        x1: sx(0.0),
        y1: sy(cab.height),
        x2: sx(body_d),
        y2: sy(cab.height),
        offset: -104.0,
        label: format!("{:.0}", body_d),
        vertical: false,
    });

    // Top inner tier: shelf depth dimension (if shelves exist and no Fridge/OvenTall vent dim)
    if !matches!(cab.category, CabinetCategory::Fridge | CabinetCategory::OvenTall) {
        if let Some(&(_, sd)) = drawn_shelves.first() {
            view.dims.push(DrawingDim {
                x1: sx(24.0),
                y1: sy(cab.height),
                x2: sx(24.0 + sd),
                y2: sy(cab.height),
                offset: -44.0,
                label: format!("{} D={:.0}", tr("Raf", "Shelf"), sd),
                vertical: false,
            });
        }
    }

    // Bottom inner tier: toe-kick setback (45mm) when plinth present
    let has_plinth_setback = cab.plinth_height > 0.0
        && matches!(
            cab.base_support,
            BaseSupportMode::PlinthBoard | BaseSupportMode::ContinuousPlinth
        );
    if has_plinth_setback {
        let pz = (body_d - 45.0).max(40.0);
        view.dims.push(DrawingDim {
            x1: sx(pz),
            y1: sy(0.0),
            x2: sx(body_d),
            y2: sy(0.0),
            offset: 48.0,
            label: "45".to_string(),
            vertical: false,
        });
    }

    // Bottom outer tier: total depth with front door/drawer overhang (or carcass depth if no front)
    if front_extra > 1.0 {
        view.dims.push(DrawingDim {
            x1: sx(0.0),
            y1: sy(0.0),
            x2: sx(z_max_w),
            y2: sy(0.0),
            offset: if has_plinth_setback { 132.0 } else { 58.0 },
            label: format!("{} {:.0}", tr("Top.", "Tot."), z_max_w),
            vertical: false,
        });
    }

    // Right outer tier: overall height (separated cleanly from inner shelf height at +46)
    view.dims.push(DrawingDim {
        x1: sx(z_max_w),
        y1: sy(0.0),
        x2: sx(z_max_w),
        y2: sy(cab.height),
        offset: 128.0,
        label: format!("{:.0}", cab.height),
        vertical: true,
    });

    // Right inner tier: lowest shelf height from floor
    drawn_shelves.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (idx, &(sh_y, _)) in drawn_shelves.iter().take(4).enumerate() {
        if idx == 0 {
            view.dims.push(DrawingDim {
                x1: sx(z_max_w),
                y1: sy(0.0),
                x2: sx(z_max_w),
                y2: sy(sh_y),
                offset: 46.0,
                label: format!("{:.0}", sh_y),
                vertical: true,
            });
        }
    }
    if cab.plinth_height > 0.0 {
        view.dims.push(DrawingDim {
            x1: sx(-wall_w),
            y1: sy(0.0),
            x2: sx(-wall_w),
            y2: sy(cab.plinth_height),
            offset: -54.0,
            label: format!("{:.0}", cab.plinth_height),
            vertical: true,
        });
    }

    view
}

// ============================================================
// Top Section B-B (ÜST KESİT B-B — Rear wall at top, Front doors at bottom)
// ============================================================

fn build_top_section(
    cab: &CabinetModule,
    boxes: &[Part3DBox],
    notches: &[CabinetNotch],
) -> DrawingView2D {
    let t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let bt = if cab.back_thickness > 2.0 {
        cab.back_thickness
    } else {
        8.0
    };
    let is_l = cab.category.is_l_corner();
    if is_l {
        let cg = corner_local_geometry(cab);
        let wall_t = 30.0_f32;
        let gap = cab.door_gap.max(2.0);

        let wall_a_quad = [
            cg.p0,
            cg.p1,
            Point2D { x: cg.p1.x - cg.n_a.x * wall_t, y: cg.p1.y - cg.n_a.y * wall_t },
            Point2D { x: cg.p0.x - cg.n_a.x * wall_t, y: cg.p0.y - cg.n_a.y * wall_t },
        ];
        let wall_b_quad = [
            cg.p0,
            cg.p5,
            Point2D { x: cg.p5.x - cg.n_b.x * wall_t, y: cg.p5.y - cg.n_b.y * wall_t },
            Point2D { x: cg.p0.x - cg.n_b.x * wall_t, y: cg.p0.y - cg.n_b.y * wall_t },
        ];

        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_z = f32::MAX;
        let mut max_z = f32::MIN;
        for pt in cg
            .footprint_poly
            .iter()
            .chain(wall_a_quad.iter())
            .chain(wall_b_quad.iter())
        {
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
            min_z = min_z.min(pt.y);
            max_z = max_z.max(pt.y);
        }
        min_x -= t + 12.0;
        max_x += t + 12.0;
        min_z -= t + 12.0;
        max_z += t + 12.0;

        let ml = 165.0_f32;
        let mr = 165.0_f32;
        let mt = 148.0_f32;
        let mb = 148.0_f32;
        let mut lview = DrawingView2D {
            title: if cg.is_diagonal {
                if is_en() {
                    format!("TOP SECTION B-B ({:.0}° DIAGONAL FRONT)", cg.angle_deg)
                } else {
                    format!("ÜST KESİT B-B ({:.0}° ÇAPRAZ ÖN)", cg.angle_deg)
                }
            } else if is_en() {
                format!("TOP SECTION B-B ({:.0}° CORNER)", cg.angle_deg)
            } else {
                format!("ÜST KESİT B-B ({:.0}° KÖŞE)", cg.angle_deg)
            },
            bounds_w: ml + (max_x - min_x).max(200.0) + mr,
            bounds_h: mt + (max_z - min_z).max(200.0) + mb,
            ..Default::default()
        };
        let lx = |wx: f32| ml + (wx - min_x);
        let lz = |wz: f32| mt + (wz - min_z);

        let push_poly_outline = |v: &mut DrawingView2D, pts: &[Point2D], style: DrawingLineStyle, layer: &'static str| {
            for i in 0..pts.len() {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                v.lines.push(DrawingLine {
                    x1: lx(a.x),
                    y1: lz(a.y),
                    x2: lx(b.x),
                    y2: lz(b.y),
                    style,
                    layer,
                });
            }
        };

        push_poly_outline(&mut lview, &wall_a_quad, DrawingLineStyle::Thin, "KESIT");
        push_poly_outline(&mut lview, &wall_b_quad, DrawingLineStyle::Thin, "KESIT");
        push_poly_outline(&mut lview, &cg.footprint_poly, DrawingLineStyle::SolidHeavy, "GOVDE");

        let sr_quad = [
            Point2D { x: cg.p1.x - cg.u_a.x * t, y: cg.p1.y - cg.u_a.y * t },
            cg.p1,
            cg.p2,
            Point2D { x: cg.p2.x - cg.u_a.x * t, y: cg.p2.y - cg.u_a.y * t },
        ];
        push_poly_outline(&mut lview, &sr_quad, DrawingLineStyle::SolidMedium, "KESIT");

        let sl_quad = [
            Point2D { x: cg.p5.x - cg.u_b.x * t, y: cg.p5.y - cg.u_b.y * t },
            cg.p5,
            cg.p4,
            Point2D { x: cg.p4.x - cg.u_b.x * t, y: cg.p4.y - cg.u_b.y * t },
        ];
        push_poly_outline(&mut lview, &sl_quad, DrawingLineStyle::SolidMedium, "KESIT");

        if cg.is_diagonal {
            let dx = cg.p2.x - cg.p4.x;
            let dy = cg.p2.y - cg.p4.y;
            let dlen = dx.hypot(dy).max(100.0);
            let td = Point2D { x: dx / dlen, y: dy / dlen };
            let nd = Point2D { x: -td.y, y: td.x };
            let a0 = Point2D { x: cg.p4.x + td.x * gap + nd.x * 2.0, y: cg.p4.y + td.y * gap + nd.y * 2.0 };
            let a1 = Point2D { x: cg.p2.x - td.x * gap + nd.x * 2.0, y: cg.p2.y - td.y * gap + nd.y * 2.0 };
            let d_quad = [
                a0,
                a1,
                Point2D { x: a1.x + nd.x * t, y: a1.y + nd.y * t },
                Point2D { x: a0.x + nd.x * t, y: a0.y + nd.y * t },
            ];
            push_poly_outline(&mut lview, &d_quad, DrawingLineStyle::SolidHeavy, "GOVDE");
        } else {
            let da0 = Point2D { x: cg.p3.x + cg.u_a.x * gap + cg.n_a.x * 2.0, y: cg.p3.y + cg.u_a.y * gap + cg.n_a.y * 2.0 };
            let da1 = Point2D { x: cg.p2.x - cg.u_a.x * gap + cg.n_a.x * 2.0, y: cg.p2.y - cg.u_a.y * gap + cg.n_a.y * 2.0 };
            push_poly_outline(
                &mut lview,
                &[
                    da0,
                    da1,
                    Point2D { x: da1.x + cg.n_a.x * t, y: da1.y + cg.n_a.y * t },
                    Point2D { x: da0.x + cg.n_a.x * t, y: da0.y + cg.n_a.y * t },
                ],
                DrawingLineStyle::SolidHeavy,
                "GOVDE",
            );
            let db0 = Point2D { x: cg.p3.x + cg.u_b.x * gap + cg.n_b.x * 2.0, y: cg.p3.y + cg.u_b.y * gap + cg.n_b.y * 2.0 };
            let db1 = Point2D { x: cg.p4.x - cg.u_b.x * gap + cg.n_b.x * 2.0, y: cg.p4.y - cg.u_b.y * gap + cg.n_b.y * 2.0 };
            push_poly_outline(
                &mut lview,
                &[
                    db0,
                    db1,
                    Point2D { x: db1.x + cg.n_b.x * t, y: db1.y + cg.n_b.y * t },
                    Point2D { x: db0.x + cg.n_b.x * t, y: db0.y + cg.n_b.y * t },
                ],
                DrawingLineStyle::SolidHeavy,
                "GOVDE",
            );
        }

        let bx = cg.u_a.x + cg.u_b.x;
        let by = cg.u_a.y + cg.u_b.y;
        let bl = bx.hypot(by).max(1e-3);
        let label_pt = Point2D {
            x: cg.p0.x + (bx / bl) * (cg.da.min(cg.db) * 0.45),
            y: cg.p0.y + (by / bl) * (cg.da.min(cg.db) * 0.45),
        };
        lview.texts.push(DrawingText {
            x: lx(label_pt.x),
            y: lz(label_pt.y),
            text: if cg.is_diagonal {
                format!("{:.0}° · {}", cg.angle_deg, tr("Çapraz Ön", "Diagonal"))
            } else {
                format!("{:.0}°", cg.angle_deg)
            },
            size_mm: 28.0,
            bold: true,
            align_center: true,
        });

        lview.dims.push(DrawingDim {
            x1: lx(cg.p0.x),
            y1: lz(min_z),
            x2: lx(cg.p1.x),
            y2: lz(min_z),
            offset: -46.0,
            label: format!("{} {:.0}", tr("Kol A", "Arm A"), cg.eff_wa),
            vertical: false,
        });
        lview.dims.push(DrawingDim {
            x1: lx(min_x),
            y1: lz(cg.p0.y),
            x2: lx(min_x),
            y2: lz(cg.p5.y.max(cg.p4.y)),
            offset: -54.0,
            label: format!("{} {:.0}", tr("Kol B", "Arm B"), cg.eff_wb),
            vertical: true,
        });
        lview.dims.push(DrawingDim {
            x1: lx(cg.p1.x),
            y1: lz(cg.p1.y),
            x2: lx(cg.p2.x),
            y2: lz(cg.p2.y),
            offset: 50.0,
            label: format!("Da {:.0}", cg.da),
            vertical: true,
        });
        return lview;
    }

    let wa = cab.width;
    let da = cab.depth;

    let left_ep = match cab.left_end_panel {
        EndPanelMode::None => 0.0,
        EndPanelMode::GlassSide => 6.0,
        _ => t,
    };
    let right_ep = match cab.right_end_panel {
        EndPanelMode::None => 0.0,
        EndPanelMode::GlassSide => 6.0,
        _ => t,
    };
    let front_extra = if boxes
        .iter()
        .any(|b| matches!(b.role, Part3DRole::Door | Part3DRole::Drawer | Part3DRole::HoodFascia))
    {
        t + 4.0
    } else {
        0.0
    };

    let wall_t = 30.0_f32;
    let x_min_w = -left_ep;
    let x_max_w = wa + right_ep;
    let z_min_w = -wall_t;
    let z_max_w = da + front_extra;

    let ml = 160.0_f32;
    let mr = 160.0_f32;
    let mt = 140.0_f32;
    let mb = 138.0_f32;

    let mut view = DrawingView2D {
        title: tr("ÜST KESİT B-B", "TOP SECTION B-B").to_string(),
        bounds_w: ml + (x_max_w - x_min_w) + mr,
        bounds_h: mt + (z_max_w - z_min_w) + mb,
        ..Default::default()
    };

    let tx = |wx: f32| ml + (wx - x_min_w);
    let tz = |wz: f32| mt + (wz - z_min_w);

    // Top rear wall strip
    view.rects.push(DrawingRect {
        x: tx(x_min_w),
        y: tz(-wall_t),
        w: x_max_w - x_min_w,
        h: wall_t,
        fill_rgb: Some([241, 245, 249]),
        style: DrawingLineStyle::Thin,
        layer: "KESIT",
    });
    add_hatch_lines(
        &mut view,
        tx(x_min_w),
        tz(-wall_t),
        x_max_w - x_min_w,
        wall_t,
        34.0,
        "KESIT",
    );

    // Standard rectangular plan section
    let inner_w = (wa - 2.0 * t).max(40.0);

    // Base carcass footprint
    if cab.category == CabinetCategory::Dishwasher {
        view.rects.push(DrawingRect {
            x: tx(0.0),
            y: tz(0.0),
            w: wa,
            h: da,
            fill_rgb: Some([248, 250, 252]),
            style: DrawingLineStyle::Dashed,
            layer: "GOVDE",
        });
        view.texts.push(DrawingText {
            x: tx(wa * 0.5),
            y: tz(da * 0.5),
            text: tr("BULAŞIK MAKİNESİ NİŞİ (GÖVDESİZ)", "DISHWASHER NICHE (NO CARCASS)").to_string(),
            size_mm: 20.0,
            bold: true,
            align_center: true,
        });
    } else {
        view.rects.push(DrawingRect {
            x: tx(0.0),
            y: tz(0.0),
            w: wa,
            h: da,
            fill_rgb: Some([252, 252, 253]),
            style: DrawingLineStyle::Thin,
            layer: "GOVDE",
        });
    }

    // Cut vertical panels (SideLeft, SideRight, EndPanel, internal vertical dividers)
    for b in boxes {
        let bx0 = b.cx - b.w * 0.5;
        let bz0 = b.cz - b.d * 0.5;
        match b.role {
            Part3DRole::SideLeft | Part3DRole::SideRight => {
                view.rects.push(DrawingRect {
                    x: tx(bx0),
                    y: tz(bz0),
                    w: b.w,
                    h: b.d,
                    fill_rgb: Some([191, 219, 254]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "KESIT",
                });
            }
            Part3DRole::EndPanel => {
                view.rects.push(DrawingRect {
                    x: tx(bx0),
                    y: tz(bz0),
                    w: b.w,
                    h: b.d,
                    fill_rgb: Some([226, 232, 240]),
                    style: DrawingLineStyle::SolidHeavy,
                    layer: "KESIT",
                });
            }
            Part3DRole::Body => {
                // Internal vertical dividers (thin in X, tall in Y) or BlindCorner front panels
                if b.w <= t + 2.0 && b.d > 60.0 {
                    view.rects.push(DrawingRect {
                        x: tx(bx0),
                        y: tz(bz0),
                        w: b.w,
                        h: b.d,
                        fill_rgb: Some([191, 219, 254]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "KESIT",
                    });
                } else if cab.category == CabinetCategory::BlindCornerBase
                    && b.d <= t + 2.0
                    && b.cz >= da - 2.0
                {
                    view.rects.push(DrawingRect {
                        x: tx(bx0),
                        y: tz(bz0),
                        w: b.w,
                        h: b.d,
                        fill_rgb: Some([203, 213, 225]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::Back => {
                view.rects.push(DrawingRect {
                    x: tx(bx0),
                    y: tz(bz0),
                    w: b.w,
                    h: b.d.max(bt),
                    fill_rgb: Some([148, 163, 184]),
                    style: DrawingLineStyle::SolidMedium,
                    layer: "KESIT",
                });
            }
            Part3DRole::Door | Part3DRole::Glass | Part3DRole::HoodFascia => {
                if b.d <= t + 4.0 && b.w > 40.0 {
                    view.rects.push(DrawingRect {
                        x: tx(bx0),
                        y: tz(bz0),
                        w: b.w,
                        h: b.d,
                        fill_rgb: Some([226, 232, 240]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::Drawer => {
                if b.d <= t + 2.0 && b.cz >= da - 5.0 {
                    view.rects.push(DrawingRect {
                        x: tx(bx0),
                        y: tz(bz0),
                        w: b.w,
                        h: b.d,
                        fill_rgb: Some([226, 232, 240]),
                        style: DrawingLineStyle::SolidHeavy,
                        layer: "GOVDE",
                    });
                }
            }
            Part3DRole::HoodDuct => {
                view.rects.push(DrawingRect {
                    x: tx(bx0),
                    y: tz(bz0),
                    w: b.w,
                    h: b.d,
                    fill_rgb: Some([254, 243, 199]),
                    style: DrawingLineStyle::Dashed,
                    layer: "EKSEN",
                });
                view.texts.push(DrawingText {
                    x: tx(b.cx),
                    y: tz(b.cz) + 6.0,
                    text: format!("Ø{:.0}", cab.hood_config.duct_diameter_mm),
                    size_mm: 20.0,
                    bold: true,
                    align_center: true,
                });
            }
            _ => {}
        }
    }

    // Column notches in top section
    for n in notches {
        let nx = if n.corner == 0 { 0.0 } else { (wa - n.notch_w).max(0.0) };
        view.rects.push(DrawingRect {
            x: tx(nx),
            y: tz(0.0),
            w: n.notch_w,
            h: n.notch_d,
            fill_rgb: Some([254, 226, 226]),
            style: DrawingLineStyle::Dashed,
            layer: "KESIT",
        });
        add_hatch_lines(&mut view, tx(nx), tz(0.0), n.notch_w, n.notch_d, 26.0, "KESIT");
    }

    // Rear 50mm vent strip in top section for Fridge / OvenTall
    if matches!(cab.category, CabinetCategory::Fridge | CabinetCategory::OvenTall) {
        let vent = if cab.category == CabinetCategory::Fridge {
            cab.fridge_vent_gap_mm.clamp(20.0, 100.0)
        } else {
            50.0
        };
        view.rects.push(DrawingRect {
            x: tx(t),
            y: tz(0.0),
            w: inner_w,
            h: vent,
            fill_rgb: Some([254, 243, 199]),
            style: DrawingLineStyle::Dashed,
            layer: "EKSEN",
        });
        view.texts.push(DrawingText {
            x: tx(wa * 0.5),
            y: tz(vent * 0.5) + 6.0,
            text: format!("{} {:.0}mm", tr("HAVA BACASI", "AIR CHIMNEY"), vent),
            size_mm: 18.0,
            bold: true,
            align_center: true,
        });
    }

    // Top section dimensions
    view.dims.push(DrawingDim {
        x1: tx(x_min_w),
        y1: tz(-wall_t),
        x2: tx(x_max_w),
        y2: tz(-wall_t),
        offset: -54.0,
        label: format!("{:.0}", x_max_w - x_min_w),
        vertical: false,
    });
    if cab.category != CabinetCategory::Dishwasher {
        let sections = cab.section_count.clamp(1, 6);
        if sections > 1 && cab.category != CabinetCategory::Fridge && cab.category != CabinetCategory::OvenTall {
            let sec_w = ((inner_w - (sections - 1) as f32 * t) / sections as f32).max(40.0);
            for s in 0..sections {
                let sx0 = t + s as f32 * (sec_w + t);
                view.dims.push(DrawingDim {
                    x1: tx(sx0),
                    y1: tz(z_max_w),
                    x2: tx(sx0 + sec_w),
                    y2: tz(z_max_w),
                    offset: 48.0,
                    label: format!("{:.0}", sec_w),
                    vertical: false,
                });
            }
        } else {
            view.dims.push(DrawingDim {
                x1: tx(t),
                y1: tz(z_max_w),
                x2: tx(wa - t),
                y2: tz(z_max_w),
                offset: 48.0,
                label: format!("{} {:.0}", tr("İç", "Int."), inner_w),
                vertical: false,
            });
        }
    }
    view.dims.push(DrawingDim {
        x1: tx(x_max_w),
        y1: tz(0.0),
        x2: tx(x_max_w),
        y2: tz(da),
        offset: 46.0,
        label: format!("{:.0}", da),
        vertical: true,
    });
    if front_extra > 1.0 {
        view.dims.push(DrawingDim {
            x1: tx(x_max_w),
            y1: tz(0.0),
            x2: tx(x_max_w),
            y2: tz(z_max_w),
            offset: 98.0,
            label: format!("{:.0}", z_max_w),
            vertical: true,
        });
    }

    view
}

// ============================================================
// 30° Isometric Assembly Callout View (İZOMETRİK MONTAJ & PARÇA NO)
// ============================================================

fn iso_project(x: f32, y: f32, z: f32) -> (f32, f32) {
    const COS30: f32 = 0.8660254;
    const SIN30: f32 = 0.5;
    let px = (x - z) * COS30;
    let py = (x + z) * SIN30 - y;
    (px, py)
}

fn match_part_anchor(part: &CutPart, cab: &CabinetModule, boxes: &[Part3DBox], idx: usize) -> (f32, f32, f32) {
    let nm = part.name.to_lowercase();
    let t = if cab.board_thickness > 4.0 {
        cab.board_thickness
    } else {
        18.0
    };
    let find_role = |pred: &dyn Fn(&Part3DBox) -> bool| -> Option<(f32, f32, f32)> {
        boxes.iter().find(|b| pred(b)).map(|b| (b.cx, b.cy, b.cz))
    };

    if (nm.contains("sol") && nm.contains("kapama")) || (nm.contains("left") && nm.contains("end panel")) {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::EndPanel && b.cx < cab.width * 0.5) {
            return p;
        }
    }
    if (nm.contains("sağ") && nm.contains("kapama")) || (nm.contains("right") && nm.contains("end panel")) {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::EndPanel && b.cx > cab.width * 0.5) {
            return p;
        }
    }
    if nm.contains("sol yan") || nm.contains("left side") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::SideLeft) {
            return p;
        }
    }
    if nm.contains("sağ yan") || nm.contains("right side") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::SideRight) {
            return p;
        }
    }
    if nm.contains("arkalık") || nm.contains("tesisat alt kaydı") || nm.contains("back") || nm.contains("plumbing rail") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Back) {
            return p;
        }
        return (cab.width * 0.5, cab.plinth_height + 100.0, 20.0);
    }
    if nm.contains("baza") || nm.contains("plinth") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Plinth) {
            return p;
        }
        return (cab.width * 0.5, cab.plinth_height * 0.5, cab.depth - 45.0);
    }
    if nm.contains("taç") || nm.contains("crown") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Crown) {
            return p;
        }
    }
    if nm.contains("işık") || nm.contains("ışık") || nm.contains("light rail") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::LightRail) {
            return p;
        }
    }
    if (nm.contains("klapa") && nm.contains("davlumbaz")) || nm.contains("fascia") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::HoodFascia) {
            return p;
        }
    }
    if (nm.contains("bağlantı kaydı") && nm.contains("davlumbaz")) || nm.contains("mounting rail") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::HoodRail) {
            return p;
        }
    }
    if nm.contains("raf") || nm.contains("shelf") {
        if let Some(p) = find_role(&|b| matches!(b.role, Part3DRole::Shelf | Part3DRole::GlassShelf)) {
            return p;
        }
    }
    if nm.contains("çekmece") || nm.contains("drawer") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Drawer) {
            return p;
        }
    }
    if nm.contains("kapak") || nm.contains("door") {
        if let Some(p) = find_role(&|b| matches!(b.role, Part3DRole::Door | Part3DRole::Glass)) {
            return p;
        }
    }
    if (nm.contains("dikme") && (nm.contains("bölme") || nm.contains("kulp"))) || nm.contains("divider") || nm.contains("clearance post") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Body && b.w <= 60.0) {
            return p;
        }
    }
    if nm.contains("üst") || nm.contains("tavan") || nm.contains("kayıt") || nm.contains("top") || nm.contains("ceiling") || nm.contains("stretcher") || nm.contains("rail") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Body && b.cy > cab.height * 0.6) {
            return p;
        }
        return (cab.width * 0.5, cab.height - t, cab.depth * 0.6);
    }
    if nm.contains("alt") || nm.contains("taban") || nm.contains("bottom") {
        if let Some(p) = find_role(&|b| b.role == Part3DRole::Body && b.cy < cab.height * 0.55) {
            return p;
        }
        return (cab.width * 0.5, cab.plinth_height + t, cab.depth * 0.6);
    }

    let frac = ((idx as f32 + 1.0) / 8.0).clamp(0.15, 0.85);
    (
        cab.width * (0.25 + 0.5 * ((idx % 3) as f32 / 2.0)),
        cab.plinth_height + (cab.height - cab.plinth_height) * frac,
        cab.depth * 0.75,
    )
}

fn build_iso_callout_view(
    cab: &CabinetModule,
    boxes: &[Part3DBox],
    parts: &[CutPart],
) -> DrawingView2D {
    let mut raw_lines: Vec<DrawingLine> = Vec::new();
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    let mut track = |x: f32, y: f32| {
        if x < min_x {
            min_x = x;
        }
        if x > max_x {
            max_x = x;
        }
        if y < min_y {
            min_y = y;
        }
        if y > max_y {
            max_y = y;
        }
    };

    // Sort boxes back-to-front so front panels render clearly on top
    let mut sorted: Vec<&Part3DBox> = boxes.iter().collect();
    sorted.sort_by(|a, b| {
        let da = a.cx + a.cz + a.cy * 0.65;
        let db = b.cx + b.cz + b.cy * 0.65;
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });

    let y_cap = cab.height + 140.0;
    for b in sorted {
        // Skip tiny hardware pins/brackets (rods < 45mm) in isometric assembly overview to keep lines crisp
        if b.role == Part3DRole::Rod && b.w < 60.0 && b.h < 60.0 && b.d < 60.0 {
            continue;
        }
        let x0 = b.cx - b.w * 0.5;
        let x1 = b.cx + b.w * 0.5;
        let y0 = (b.cy - b.h * 0.5).max(-40.0);
        let y1 = (b.cy + b.h * 0.5).min(y_cap);
        let z0 = b.cz - b.d * 0.5;
        let z1 = b.cz + b.d * 0.5;
        if y1 <= y0 + 0.5 {
            continue;
        }

        let style = match b.role {
            Part3DRole::Door | Part3DRole::Drawer | Part3DRole::HoodFascia => {
                DrawingLineStyle::SolidHeavy
            }
            Part3DRole::Appliance | Part3DRole::HoodDuct => DrawingLineStyle::Dashed,
            Part3DRole::Back | Part3DRole::Shelf | Part3DRole::GlassShelf => DrawingLineStyle::Thin,
            _ => DrawingLineStyle::SolidMedium,
        };
        let layer = match b.role {
            Part3DRole::Appliance | Part3DRole::HoodDuct => "EKSEN",
            _ => "GOVDE",
        };

        // 8 corners of AABB
        let p000 = iso_project(x0, y0, z0);
        let p100 = iso_project(x1, y0, z0);
        let p110 = iso_project(x1, y1, z0);
        let p010 = iso_project(x0, y1, z0);
        let p001 = iso_project(x0, y0, z1);
        let p101 = iso_project(x1, y0, z1);
        let p111 = iso_project(x1, y1, z1);
        let p011 = iso_project(x0, y1, z1);

        // Draw the 9 visible silhouette edges (Front z=z1, Right x=x1, Top y=y1)
        let edges = [
            // Front face (z1)
            (p001, p101),
            (p101, p111),
            (p111, p011),
            (p011, p001),
            // Right face (x1)
            (p101, p100),
            (p100, p110),
            (p110, p111),
            // Top face (y1)
            (p011, p010),
            (p010, p110),
        ];
        // For appliances / transparent boxes also hint back-left vertical edge
        let _ = p000;
        for (a, c) in edges {
            track(a.0, a.1);
            track(c.0, c.1);
            raw_lines.push(DrawingLine {
                x1: a.0,
                y1: a.1,
                x2: c.0,
                y2: c.1,
                style,
                layer,
            });
        }
    }

    if !min_x.is_finite() {
        min_x = 0.0;
        max_x = cab.width.max(300.0);
        min_y = -cab.height.max(300.0);
        max_y = 0.0;
    }

    let geom_w = (max_x - min_x).max(200.0);
    let geom_h = (max_y - min_y).max(200.0);
    let pad_x = (geom_w * 0.28).max(240.0);
    let pad_y = (geom_h * 0.16).max(120.0);

    let shift_x = pad_x - min_x;
    let shift_y = pad_y - min_y;
    let bounds_w = geom_w + 2.0 * pad_x;
    let bounds_h = geom_h + 2.0 * pad_y;

    let mut view = DrawingView2D {
        title: tr("İZOMETRİK MONTAJ & PARÇA NO", "ISOMETRIC ASSEMBLY & PART NO").to_string(),
        bounds_w,
        bounds_h,
        ..Default::default()
    };

    for mut ln in raw_lines {
        ln.x1 += shift_x;
        ln.y1 += shift_y;
        ln.x2 += shift_x;
        ln.y2 += shift_y;
        view.lines.push(ln);
    }

    // Place numbered callout balloons 1..=parts.len() neatly on left & right columns
    let total_b = parts.len();
    let left_cnt = (total_b + 1) / 2;
    let right_cnt = total_b - left_cnt;
    let left_col_x = pad_x * 0.38;
    let right_col_x = bounds_w - pad_x * 0.38;

    let mut anchors: Vec<(usize, f32, f32)> = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (ax, ay, az) = match_part_anchor(p, cab, boxes, i);
            let (px, py) = iso_project(ax, ay, az);
            (i + 1, px + shift_x, py + shift_y)
        })
        .collect();

    // Split anchors into left & right halves by X so leader lines don't needlessly cross
    anchors.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut left_group = anchors[..left_cnt.min(anchors.len())].to_vec();
    let mut right_group = anchors[left_cnt.min(anchors.len())..].to_vec();
    left_group.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    right_group.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    let y_start = pad_y * 0.55;
    let y_end = bounds_h - pad_y * 0.55;
    for (idx, (num, tx, ty)) in left_group.into_iter().enumerate() {
        let by = if left_cnt <= 1 {
            (y_start + y_end) * 0.5
        } else {
            y_start + (y_end - y_start) * (idx as f32) / ((left_cnt - 1) as f32)
        };
        view.balloons.push(DrawingBalloon {
            number: num,
            x: left_col_x,
            y: by,
            target_x: tx.clamp(0.0, bounds_w),
            target_y: ty.clamp(0.0, bounds_h),
        });
    }
    for (idx, (num, tx, ty)) in right_group.into_iter().enumerate() {
        let by = if right_cnt <= 1 {
            (y_start + y_end) * 0.5
        } else {
            y_start + (y_end - y_start) * (idx as f32) / ((right_cnt - 1) as f32)
        };
        view.balloons.push(DrawingBalloon {
            number: num,
            x: right_col_x,
            y: by,
            target_x: tx.clamp(0.0, bounds_w),
            target_y: ty.clamp(0.0, bounds_h),
        });
    }
    view.balloons.sort_by_key(|b| b.number);

    view
}

// ============================================================
// Main Entrypoint: build_module_drawing_spec
// ============================================================

pub fn build_module_drawing_spec(
    cab: &CabinetModule,
    module_idx: usize,
    design: &RoomDesign,
    mats: &[MaterialItem],
    project_name: &str,
    customer_name: &str,
) -> ModuleDrawingSpec {
    let (cut_parts, hw_reqs, boxes, notches) =
        generate_cabinet_parts(cab, mats, &[], module_idx, Some(design));

    let body_mat_name = resolve_mat_name(mats, &cab.body_material_id, tr("18mm Gövde Plaka", "18mm Carcass Board"));
    let front_mat_name = resolve_mat_name(mats, &cab.front_material_id, &body_mat_name);
    let back_mat_name = resolve_mat_name(mats, &cab.back_material_id, tr("8mm Arkalık", "8mm Back Panel"));

    let parts: Vec<ModulePartRow> = cut_parts
        .iter()
        .enumerate()
        .map(|(i, p)| ModulePartRow {
            balloon_no: i + 1,
            name: p.name.clone(),
            material: p.material_name.clone(),
            cut_l: p.cut_length,
            cut_w: p.cut_width,
            thickness: p.thickness,
            qty: p.quantity,
            band_summary: summarize_edge_banding(&p.edge_banding),
            cnc_summary: summarize_cnc_ops(p),
            note: p.notes.clone(),
        })
        .collect();

    let hardware = consolidate_hardware(hw_reqs);
    let assembly_notes =
        build_assembly_notes(cab, &body_mat_name, &front_mat_name, &back_mat_name, &notches);

    let front_view = build_front_view(cab, &boxes, false);
    let front_xray_view = build_front_view(cab, &boxes, true);
    let side_section = build_side_section(cab, &boxes);
    let top_section = build_top_section(cab, &boxes, &notches);
    let iso_callout = build_iso_callout_view(cab, &boxes, &cut_parts);

    let dims_text = if cab.category.is_l_corner() {
        let wb = if cab.corner_width_b > 100.0 {
            cab.corner_width_b
        } else {
            cab.width
        };
        format!(
            "{:.0}×{:.0} × H:{:.0} × D:{:.0} mm",
            cab.width, wb, cab.height, cab.depth
        )
    } else {
        format!("{:.0} × {:.0} × {:.0} mm", cab.width, cab.height, cab.depth)
    };

    let base_support_label = if cab.plinth_height <= 0.0 || cab.category.is_wall_hung() {
        if cab.y > 0.0 {
            format!("{} (Y=+{:.0}mm)", tr("Askılı", "Wall-Hung"), cab.y)
        } else {
            tr("Zemin Oturumlu (Bazasız)", "Floor-Standing (No Plinth)").to_string()
        }
    } else if cab.base_support == BaseSupportMode::VisibleLegs {
        format!("{} ({:.0}mm)", cab.leg_style.label(), cab.plinth_height)
    } else {
        format!("{} ({:.0}mm)", cab.base_support.label(), cab.plinth_height)
    };

    ModuleDrawingSpec {
        module_code: format!("M{}", module_idx + 1),
        module_name: cab.name.clone(),
        category_label: cab.category.label().to_string(),
        dims_text,
        scale_label: pick_scale_label(cab.width, cab.height, cab.depth),
        project_name: if project_name.trim().is_empty() {
            tr("AtölyeCAD Projesi", "FurniCAD Project").to_string()
        } else {
            project_name.to_string()
        },
        customer_name: if customer_name.trim().is_empty() {
            tr("Belirtilmedi", "Not Specified").to_string()
        } else {
            customer_name.to_string()
        },
        date_str: today_iso(),
        body_mat_name,
        front_mat_name,
        back_mat_name,
        base_support_label,
        assembly_notes,
        front_view,
        front_xray_view,
        side_section,
        top_section,
        iso_callout,
        parts,
        hardware,
    }
}

// ============================================================
// Exporter 1: Standalone A4 Landscape Vector SVG (1122 × 794)
// ============================================================

fn esc_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn svg_stroke_attrs(style: DrawingLineStyle) -> (&'static str, &'static str, &'static str) {
    match style {
        DrawingLineStyle::SolidHeavy => ("#0f172a", "1.45", ""),
        DrawingLineStyle::SolidMedium => ("#1e293b", "0.95", ""),
        DrawingLineStyle::Thin => ("#475569", "0.60", ""),
        DrawingLineStyle::Dashed => ("#334155", "0.75", " stroke-dasharray=\"5,3\""),
        DrawingLineStyle::CenterLine => ("#dc2626", "0.60", " stroke-dasharray=\"8,3,2,3\""),
        DrawingLineStyle::Dimension => ("#0369a1", "0.70", ""),
        DrawingLineStyle::Hatch => ("#94a3b8", "0.45", ""),
    }
}

fn render_view_to_svg(
    out: &mut String,
    view: &DrawingView2D,
    vx: f32,
    vy: f32,
    vw: f32,
    vh: f32,
    show_balloons: bool,
) {
    // Quadrant frame + title header bar
    let _ = write!(
        out,
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#ffffff\" stroke=\"#94a3b8\" stroke-width=\"0.9\"/>",
        vx, vy, vw, vh
    );
    let hdr_h = 20.0_f32;
    let _ = write!(
        out,
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#f1f5f9\" stroke=\"#cbd5e1\" stroke-width=\"0.7\"/>",
        vx, vy, vw, hdr_h
    );
    let _ = write!(
        out,
        "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"9.5\" font-weight=\"700\" fill=\"#0f172a\">{}</text>",
        vx + 7.0,
        vy + 13.5,
        esc_xml(&view.title)
    );

    let pad = 6.0_f32;
    let inner_x = vx + pad;
    let inner_y = vy + hdr_h + pad;
    let inner_w = (vw - 2.0 * pad).max(20.0);
    let inner_h = (vh - hdr_h - 2.0 * pad).max(20.0);

    let bw = view.bounds_w.max(1.0);
    let bh = view.bounds_h.max(1.0);
    let scale = (inner_w / bw).min(inner_h / bh);
    let ox = inner_x + (inner_w - bw * scale) * 0.5;
    let oy = inner_y + (inner_h - bh * scale) * 0.5;

    let tx = |x: f32| ox + x * scale;
    let ty = |y: f32| oy + y * scale;

    // 1. Rects
    for r in &view.rects {
        let (col, sw, dash) = svg_stroke_attrs(r.style);
        let fill = match r.fill_rgb {
            Some([cr, cg, cb]) => format!("rgb({},{},{})", cr, cg, cb),
            None => "none".to_string(),
        };
        let _ = write!(
            out,
            "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{}\"{}/>",
            tx(r.x),
            ty(r.y),
            (r.w * scale).max(0.4),
            (r.h * scale).max(0.4),
            fill,
            col,
            sw,
            dash
        );
    }

    // 2. Lines
    for l in &view.lines {
        let (col, sw, dash) = svg_stroke_attrs(l.style);
        let _ = write!(
            out,
            "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{}\"{}/>",
            tx(l.x1),
            ty(l.y1),
            tx(l.x2),
            ty(l.y2),
            col,
            sw,
            dash
        );
    }

    // 3. Dimensions (blue CAD arrows + extension lines + centered text)
    for d in &view.dims {
        let (x1, y1, x2, y2) = (tx(d.x1), ty(d.y1), tx(d.x2), ty(d.y2));
        let off = d.offset * scale;
        let tick = 3.2_f32;
        let ext_over = 3.5_f32 * if off >= 0.0 { 1.0 } else { -1.0 };
        if d.vertical {
            let dx = x1 + off;
            let _ = write!(
                out,
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.55\"/>\
<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.55\"/>\
<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.75\"/>",
                x1,
                y1,
                dx + ext_over,
                y1,
                x2,
                y2,
                dx + ext_over,
                y2,
                dx,
                y1,
                dx,
                y2
            );
            // Architectural 45° ticks at ends
            for py in [y1, y2] {
                let _ = write!(
                    out,
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"1.0\"/>",
                    dx - tick,
                    py + tick,
                    dx + tick,
                    py - tick
                );
            }
            let mx = dx + if off < 0.0 { -4.0 } else { 4.0 };
            let my = (y1 + y2) * 0.5;
            let anchor = if off < 0.0 { "end" } else { "start" };
            let _ = write!(
                out,
                "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"600\" fill=\"#0369a1\" text-anchor=\"{}\">{}</text>",
                mx,
                my + 2.6,
                anchor,
                esc_xml(&d.label)
            );
        } else {
            let dy = y1 + off;
            let _ = write!(
                out,
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.55\"/>\
<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.55\"/>\
<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"0.75\"/>",
                x1,
                y1,
                x1,
                dy + ext_over,
                x2,
                y2,
                x2,
                dy + ext_over,
                x1,
                dy,
                x2,
                dy
            );
            for px in [x1, x2] {
                let _ = write!(
                    out,
                    "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#0369a1\" stroke-width=\"1.0\"/>",
                    px - tick,
                    dy + tick,
                    px + tick,
                    dy - tick
                );
            }
            let mx = (x1 + x2) * 0.5;
            let my = if off > 0.0 { dy + 8.5 } else { dy - 3.0 };
            let _ = write!(
                out,
                "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"600\" fill=\"#0369a1\" text-anchor=\"middle\">{}</text>",
                mx,
                my,
                esc_xml(&d.label)
            );
        }
    }

    // 4. Texts
    for txt in &view.texts {
        let fsz = (txt.size_mm * scale).clamp(6.4, 10.5);
        let anchor = if txt.align_center { "middle" } else { "start" };
        let weight = if txt.bold { "700" } else { "400" };
        let _ = write!(
            out,
            "<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"{:.1}\" font-weight=\"{}\" fill=\"#1e293b\" text-anchor=\"{}\">{}</text>",
            tx(txt.x),
            ty(txt.y),
            fsz,
            weight,
            anchor,
            esc_xml(&txt.text)
        );
    }

    // 5. Part Callout Balloons
    if show_balloons {
        for b in &view.balloons {
            let bx = tx(b.x);
            let by = ty(b.y);
            let tgx = tx(b.target_x);
            let tgy = ty(b.target_y);
            let r = 7.4_f32;
            let _ = write!(
                out,
                "<line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"#dc2626\" stroke-width=\"0.75\"/>\
<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"1.8\" fill=\"#dc2626\"/>\
<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.1}\" fill=\"#ffffff\" stroke=\"#dc2626\" stroke-width=\"1.2\"/>\
<text x=\"{:.2}\" y=\"{:.2}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#b91c1c\" text-anchor=\"middle\">{}</text>",
                bx,
                by,
                tgx,
                tgy,
                tgx,
                tgy,
                bx,
                by,
                r,
                bx,
                by + 2.7,
                b.number
            );
        }
    }
}

pub fn export_module_drawing_svg(
    spec: &ModuleDrawingSpec,
    show_xray: bool,
    show_balloons: bool,
) -> String {
    let mut s = String::with_capacity(32768);
    let _ = write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1122 794\" width=\"1122\" height=\"794\">\
<rect x=\"0\" y=\"0\" width=\"1122\" height=\"794\" fill=\"#ffffff\"/>\
<rect x=\"12\" y=\"12\" width=\"1098\" height=\"770\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"1.8\"/>\
<rect x=\"18\" y=\"18\" width=\"1086\" height=\"758\" fill=\"none\" stroke=\"#334155\" stroke-width=\"0.8\"/>"
    );

    // Top Header Banner
    let _ = write!(
        s,
        "<rect x=\"24\" y=\"23\" width=\"1074\" height=\"26\" fill=\"#0f172a\"/>\
<text x=\"34\" y=\"40\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"11.5\" font-weight=\"700\" fill=\"#ffffff\">{} · {} ({})</text>\
<text x=\"1088\" y=\"40\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"10.5\" font-weight=\"600\" fill=\"#fde68a\" text-anchor=\"end\">{}  |  {} {}  |  {}</text>",
        esc_xml(&spec.module_code),
        esc_xml(&spec.module_name),
        esc_xml(&spec.category_label),
        esc_xml(&spec.dims_text),
        tr("Ölçek", "Scale"),
        esc_xml(&spec.scale_label),
        esc_xml(&spec.date_str)
    );

    // 4 Drawing Quadrants (Left 740px width × 602px height)
    let front = if show_xray {
        &spec.front_xray_view
    } else {
        &spec.front_view
    };
    render_view_to_svg(&mut s, front, 24.0, 55.0, 366.0, 298.0, false);
    render_view_to_svg(&mut s, &spec.side_section, 396.0, 55.0, 366.0, 298.0, false);
    render_view_to_svg(&mut s, &spec.top_section, 24.0, 359.0, 366.0, 298.0, false);
    render_view_to_svg(
        &mut s,
        &spec.iso_callout,
        396.0,
        359.0,
        366.0,
        298.0,
        show_balloons,
    );

    // Right Sidebar: Compact Part Schedule (x=768..1098, y=55..412)
    let sx = 768.0_f32;
    let sw = 330.0_f32;
    let _ = write!(
        s,
        "<rect x=\"{:.1}\" y=\"55\" width=\"{:.1}\" height=\"356\" fill=\"#ffffff\" stroke=\"#94a3b8\" stroke-width=\"0.9\"/>\
<rect x=\"{:.1}\" y=\"55\" width=\"{:.1}\" height=\"20\" fill=\"#1e293b\"/>\
<text x=\"{:.1}\" y=\"68.5\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"9.2\" font-weight=\"700\" fill=\"#ffffff\">{} ({} {})</text>",
        sx,
        sw,
        sx,
        sw,
        sx + 7.0,
        tr("PARÇA LİSTESİ", "PART SCHEDULE"),
        spec.parts.len(),
        tr("Kalem", "Items")
    );
    // Table column headers
    let _ = write!(
        s,
        "<rect x=\"{:.1}\" y=\"75\" width=\"{:.1}\" height=\"16\" fill=\"#e2e8f0\"/>\
<text x=\"{:.1}\" y=\"86\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#0f172a\">No</text>\
<text x=\"{:.1}\" y=\"86\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#0f172a\">{}</text>\
<text x=\"{:.1}\" y=\"86\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#0f172a\">{}</text>\
<text x=\"{:.1}\" y=\"86\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#0f172a\">{}</text>\
<text x=\"{:.1}\" y=\"86\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.6\" font-weight=\"700\" fill=\"#0f172a\">{}</text>",
        sx,
        sw,
        sx + 5.0,
        sx + 25.0,
        tr("Parça Adı", "Part Name"),
        sx + 166.0,
        tr("Kesim (mm)", "Cut (mm)"),
        sx + 236.0,
        tr("Ad", "Qty"),
        sx + 256.0,
        tr("PVC Bant", "Edge Band")
    );
    let max_part_rows = 19usize;
    for (i, p) in spec.parts.iter().take(max_part_rows).enumerate() {
        let ry = 91.0 + i as f32 * 16.0;
        if i % 2 == 1 {
            let _ = write!(
                s,
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"16\" fill=\"#f8fafc\"/>",
                sx + 0.5,
                ry,
                sw - 1.0
            );
        }
        let short_name: String = p.name.chars().take(24).collect();
        let _ = write!(
            s,
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.4\" font-weight=\"700\" fill=\"#b91c1c\">{}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.4\" fill=\"#0f172a\">{}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.4\" fill=\"#0f172a\">{:.0}×{:.0}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.4\" fill=\"#0f172a\">{}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.2\" fill=\"#334155\">{}</text>",
            sx + 6.0,
            ry + 11.2,
            p.balloon_no,
            sx + 25.0,
            ry + 11.2,
            esc_xml(&short_name),
            sx + 166.0,
            ry + 11.2,
            p.cut_l,
            p.cut_w,
            sx + 238.0,
            ry + 11.2,
            p.qty,
            sx + 256.0,
            ry + 11.2,
            esc_xml(&p.band_summary)
        );
    }
    if spec.parts.len() > max_part_rows {
        let more_txt = if is_en() {
            format!("+ {} more parts (full list in HTML booklet)", spec.parts.len() - max_part_rows)
        } else {
            format!("+ {} parça daha (tam liste HTML kitapçığında)", spec.parts.len() - max_part_rows)
        };
        let _ = write!(
            s,
            "<text x=\"{:.1}\" y=\"406\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.4\" font-style=\"italic\" fill=\"#475569\">{}</text>",
            sx + 7.0,
            esc_xml(&more_txt)
        );
    }

    // Right Sidebar: Hardware Summary (y=417..564)
    let _ = write!(
        s,
        "<rect x=\"{:.1}\" y=\"417\" width=\"{:.1}\" height=\"147\" fill=\"#ffffff\" stroke=\"#94a3b8\" stroke-width=\"0.9\"/>\
<rect x=\"{:.1}\" y=\"417\" width=\"{:.1}\" height=\"19\" fill=\"#334155\"/>\
<text x=\"{:.1}\" y=\"429.5\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"8.8\" font-weight=\"700\" fill=\"#ffffff\">{} ({} {})</text>",
        sx,
        sw,
        sx,
        sw,
        sx + 7.0,
        tr("AKSESUAR / HIRDAVAT ÖZETİ", "HARDWARE & FITTINGS"),
        spec.hardware.len(),
        tr("Kalem", "Items")
    );
    for (i, h) in spec.hardware.iter().take(8).enumerate() {
        let ry = 438.0 + i as f32 * 15.2;
        let short_hw: String = h.name.chars().take(36).collect();
        let qty_str = if (h.quantity - h.quantity.round()).abs() < 0.05 {
            format!("{:.0} {}", h.quantity, h.unit)
        } else {
            format!("{:.2} {}", h.quantity, h.unit)
        };
        let _ = write!(
            s,
            "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.5\" fill=\"#0f172a\">• {}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.5\" font-weight=\"700\" fill=\"#0369a1\" text-anchor=\"end\">{}</text>",
            sx + 7.0,
            ry + 10.5,
            esc_xml(&short_hw),
            sx + sw - 7.0,
            ry + 10.5,
            esc_xml(&qty_str)
        );
    }

    // Bottom-Left: Assembly Notes (x=24..762, y=663..770)
    let _ = write!(
        s,
        "<rect x=\"24\" y=\"663\" width=\"738\" height=\"107\" fill=\"#fffbeb\" stroke=\"#d97706\" stroke-width=\"0.9\"/>\
<rect x=\"24\" y=\"663\" width=\"738\" height=\"18\" fill=\"#fef3c7\" stroke=\"#d97706\" stroke-width=\"0.6\"/>\
<text x=\"32\" y=\"675\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"8.8\" font-weight=\"700\" fill=\"#92400e\">{}</text>",
        tr("İMALAT VE MONTAJ NOTLARI", "MANUFACTURING & ASSEMBLY NOTES")
    );
    for (i, note) in spec.assembly_notes.iter().take(6).enumerate() {
        let ny = 693.0 + i as f32 * 13.4;
        let clipped: String = note.chars().take(118).collect();
        let _ = write!(
            s,
            "<text x=\"32\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.8\" fill=\"#1e293b\">• {}</text>",
            ny,
            esc_xml(&clipped)
        );
    }

    // Bottom-Right: ISO/TS Title Block (ANTET) (x=768..1098, y=570..770)
    let _ = write!(
        s,
        "<rect x=\"{:.1}\" y=\"570\" width=\"{:.1}\" height=\"200\" fill=\"#ffffff\" stroke=\"#0f172a\" stroke-width=\"1.4\"/>\
<rect x=\"{:.1}\" y=\"570\" width=\"{:.1}\" height=\"24\" fill=\"#0f172a\"/>\
<text x=\"{:.1}\" y=\"586\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"10.0\" font-weight=\"700\" fill=\"#ffffff\">{}</text>",
        sx,
        sw,
        sx,
        sw,
        sx + 8.0,
        tr("TEKNİK ANTET (ISO / TS İMALAT PAFTASI)", "TITLE BLOCK (ISO MANUFACTURING SHEET)")
    );
    let antet_rows = [
        (tr("Proje", "Project"), spec.project_name.as_str()),
        (tr("Müşteri", "Customer"), spec.customer_name.as_str()),
        (tr("Modül", "Module"), spec.module_name.as_str()),
        (tr("Ölçü", "Dims"), spec.dims_text.as_str()),
        (tr("Gövde", "Carcass"), spec.body_mat_name.as_str()),
        (tr("Kapak", "Front"), spec.front_mat_name.as_str()),
        (tr("Arkalık", "Back"), spec.back_mat_name.as_str()),
        (tr("Baza/Ayak", "Base/Legs"), spec.base_support_label.as_str()),
    ];
    for (i, (k, v)) in antet_rows.iter().enumerate() {
        let ry = 594.0 + i as f32 * 18.0;
        let _ = write!(
            s,
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#cbd5e1\" stroke-width=\"0.6\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"7.8\" font-weight=\"700\" fill=\"#475569\">{}:</text>\
<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"8.0\" font-weight=\"600\" fill=\"#0f172a\">{}</text>",
            sx,
            ry,
            sx + sw,
            ry,
            sx + 7.0,
            ry + 12.5,
            esc_xml(k),
            sx + 74.0,
            ry + 12.5,
            esc_xml(&v.chars().take(36).collect::<String>())
        );
    }
    // Antet footer strip (Kod / Ölçek / Tarih)
    let _ = write!(
        s,
        "<line x1=\"{:.1}\" y1=\"738\" x2=\"{:.1}\" y2=\"738\" stroke=\"#0f172a\" stroke-width=\"0.9\"/>\
<text x=\"{:.1}\" y=\"758\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"10.0\" font-weight=\"700\" fill=\"#0369a1\">{}: {}</text>\
<text x=\"{:.1}\" y=\"758\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"9.0\" font-weight=\"700\" fill=\"#0f172a\" text-anchor=\"middle\">{}: {}</text>\
<text x=\"{:.1}\" y=\"758\" font-family=\"Segoe UI,Arial,sans-serif\" font-size=\"8.8\" fill=\"#334155\" text-anchor=\"end\">{}</text>",
        sx,
        sx + sw,
        sx + 8.0,
        tr("KOD", "CODE"),
        esc_xml(&spec.module_code),
        sx + sw * 0.52,
        tr("ÖLÇEK", "SCALE"),
        esc_xml(&spec.scale_label),
        sx + sw - 8.0,
        esc_xml(&spec.date_str)
    );

    s.push_str("</svg>");
    s
}

// ============================================================
// Exporter 2: Complete Printable Workshop Assembly Book (HTML)
// ============================================================

pub fn export_all_module_drawings_html(
    design: &RoomDesign,
    mats: &[MaterialItem],
    project_name: &str,
    customer_name: &str,
) -> String {
    let specs: Vec<ModuleDrawingSpec> = design
        .cabinets
        .iter()
        .enumerate()
        .map(|(i, cab)| {
            build_module_drawing_spec(cab, i, design, mats, project_name, customer_name)
        })
        .collect();

    let total_parts: usize = specs
        .iter()
        .flat_map(|sp| sp.parts.iter())
        .map(|p| p.qty)
        .sum();
    let date_str = today_iso();

    let en = is_en();
    let mut h = String::with_capacity(65536);
    let _ = write!(
        h,
        "<!DOCTYPE html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
<title>{} — {}</title>\
<style>\
@page {{ size: A4 landscape; margin: 6mm; }}\
* {{ box-sizing: border-box; font-family: 'Segoe UI', Arial, sans-serif; }}\
body {{ margin: 0; padding: 12px; color: #0f172a; background: #f8fafc; font-size: 11px; }}\
.sheet {{ background: #ffffff; border: 1px solid #cbd5e1; padding: 12px; margin-bottom: 16px; page-break-after: always; }}\
.sheet:last-child {{ page-break-after: auto; }}\
.cover-hdr {{ display: flex; justify-content: space-between; align-items: flex-end; border-bottom: 3px solid #0f172a; padding-bottom: 10px; margin-bottom: 14px; }}\
h1 {{ margin: 0; font-size: 20px; color: #0f172a; }}\
h2 {{ margin: 0 0 8px 0; font-size: 14px; color: #0f172a; }}\
table {{ width: 100%; border-collapse: collapse; margin-top: 8px; font-size: 10px; }}\
th {{ background: #1e293b; color: #ffffff; padding: 5px 6px; text-align: left; }}\
td {{ border-bottom: 1px solid #e2e8f0; padding: 4px 6px; }}\
tr:nth-child(even) td {{ background: #f8fafc; }}\
.svg-wrap {{ width: 100%; margin: 6px 0 8px 0; }}\
.svg-wrap svg {{ width: 100%; height: auto; display: block; }}\
.grid2 {{ display: grid; grid-template-columns: 2.2fr 1fr; gap: 10px; align-items: start; }}\
.badge {{ display: inline-block; background: #0369a1; color: #fff; font-weight: 700; padding: 2px 7px; border-radius: 3px; font-size: 10px; }}\
.no-print {{ margin-bottom: 10px; }}\
.btn {{ background: #0f172a; color: #fff; border: none; padding: 7px 14px; border-radius: 4px; cursor: pointer; font-weight: 600; }}\
@media print {{ body {{ background: #fff; padding: 0; }} .sheet {{ border: none; margin: 0; padding: 0; }} .no-print {{ display: none; }} }}\
</style></head><body>",
        if en { "en" } else { "tr" },
        tr("İmalat Resimleri Kitapçığı", "Manufacturing Blueprints Booklet"),
        esc_xml(project_name)
    );

    let _ = write!(
        h,
        "<div class=\"no-print\"><button class=\"btn\" onclick=\"window.print()\">{}</button></div>",
        tr("Yazdır / PDF Kaydet (A4 Yatay)", "Print / Save as PDF (A4 Landscape)")
    );

    // Cover Index Sheet
    let _ = write!(
        h,
        "<div class=\"sheet\"><div class=\"cover-hdr\">\
<div><h1>{}</h1>\
<div><strong>{}:</strong> {} &nbsp;|&nbsp; <strong>{}:</strong> {}</div></div>\
<div style=\"text-align:right\"><strong>{}:</strong> {}<br><strong>{}:</strong> {} &nbsp;|&nbsp; <strong>{}:</strong> {} {}</div>\
</div>\
<table><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        tr("ATÖLYECAD — MODÜL İMALAT RESİMLERİ KİTAPÇIĞI", "FURNICAD — MODULE MANUFACTURING BLUEPRINTS"),
        tr("Proje", "Project"),
        esc_xml(project_name),
        tr("Müşteri", "Customer"),
        esc_xml(customer_name),
        tr("Tarih", "Date"),
        esc_xml(&date_str),
        tr("Toplam Modül", "Total Modules"),
        specs.len(),
        tr("Toplam Parça", "Total Parts"),
        total_parts,
        tr("adet", "pcs"),
        tr("Kod", "Code"),
        tr("Modül Adı", "Module Name"),
        tr("Kategori", "Category"),
        tr("Ölçü (mm)", "Dims (mm)"),
        tr("Parça", "Parts"),
        tr("Baza / Ayak", "Base / Legs"),
        tr("Gövde / Kapak Malzeme", "Carcass / Front Material")
    );
    for sp in &specs {
        let qty_sum: usize = sp.parts.iter().map(|p| p.qty).sum();
        let _ = write!(
            h,
            "<tr><td><span class=\"badge\">{}</span></td><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{} {} ({} {})</td><td>{}</td><td>{} / {}</td></tr>",
            esc_xml(&sp.module_code),
            esc_xml(&sp.module_name),
            esc_xml(&sp.category_label),
            esc_xml(&sp.dims_text),
            qty_sum,
            tr("adet", "pcs"),
            sp.parts.len(),
            tr("kalem", "items"),
            esc_xml(&sp.base_support_label),
            esc_xml(&sp.body_mat_name),
            esc_xml(&sp.front_mat_name)
        );
    }
    h.push_str("</tbody></table></div>");

    // Per-Module Blueprint Sheets
    for sp in &specs {
        let svg = export_module_drawing_svg(sp, false, true);
        let _ = write!(
            h,
            "<div class=\"sheet\"><div class=\"svg-wrap\">{}</div>\
<div class=\"grid2\"><div><h2>{} — {}</h2>\
<table><thead><tr><th>No</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
            svg,
            esc_xml(&sp.module_code),
            tr("Parça &amp; 4-Kenar PVC Bant / CNC Listesi", "Part Schedule &amp; 4-Edge Banding / CNC Ops"),
            tr("Parça Adı", "Part Name"),
            tr("Malzeme", "Material"),
            tr("Kal.", "Thk."),
            tr("Kesim (mm)", "Cut (mm)"),
            tr("Ad", "Qty"),
            tr("PVC Bant", "Edge Band"),
            tr("CNC İşlem", "CNC Ops"),
            tr("Not", "Notes")
        );
        for p in &sp.parts {
            let _ = write!(
                h,
                "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{:.0}</td><td>{:.1}×{:.1}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                p.balloon_no,
                esc_xml(&p.name),
                esc_xml(&p.material),
                p.thickness,
                p.cut_l,
                p.cut_w,
                p.qty,
                esc_xml(&p.band_summary),
                esc_xml(&p.cnc_summary),
                esc_xml(&p.note)
            );
        }
        let _ = write!(
            h,
            "</tbody></table></div><div><h2>{}</h2>\
<table><thead><tr><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
            tr("Modül Aksesuar (Hırdavat)", "Module Hardware &amp; Fittings"),
            tr("Aksesuar", "Hardware"),
            tr("Miktar", "Qty"),
            tr("Birim", "Unit")
        );
        for hw in &sp.hardware {
            let _ = write!(
                h,
                "<tr><td>{}</td><td><strong>{:.2}</strong></td><td>{}</td></tr>",
                esc_xml(&hw.name),
                hw.quantity,
                esc_xml(&hw.unit)
            );
        }
        h.push_str("</tbody></table></div></div></div>");
    }

    h.push_str("</body></html>");
    h
}

// ============================================================
// Exporter 3: AutoCAD AC1009 2D DXF (Side-by-side Views + Title Block)
// ============================================================

fn dxf_clean_text(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\r' | '\n' => ' ',
            other => other,
        })
        .collect()
}

fn dxf_ltype_for(style: DrawingLineStyle) -> &'static str {
    match style {
        DrawingLineStyle::Dashed => "DASHED",
        DrawingLineStyle::CenterLine => "CENTER",
        _ => "CONTINUOUS",
    }
}

fn write_dxf_view(
    out: &mut String,
    view: &DrawingView2D,
    ox: f32,
    oy: f32,
    include_balloons: bool,
) {
    let bh = view.bounds_h;
    let dx = |x: f32| ox + x;
    let dy = |y: f32| oy + (bh - y);

    // View border & title on ANTET / METIN
    let _ = write!(
        out,
        "0\nPOLYLINE\n8\nANTET\n66\n1\n70\n1\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nSEQEND\n",
        ox,
        oy,
        ox + view.bounds_w,
        oy,
        ox + view.bounds_w,
        oy + bh,
        ox,
        oy + bh
    );
    let _ = write!(
        out,
        "0\nTEXT\n8\nMETIN\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n32.0\n1\n{}\n",
        ox + 20.0,
        oy + bh + 25.0,
        dxf_clean_text(&view.title)
    );

    // Rects -> closed POLYLINE
    for r in &view.rects {
        let lt = dxf_ltype_for(r.style);
        let x0 = dx(r.x);
        let x1 = dx(r.x + r.w);
        let y_top = dy(r.y);
        let y_bot = dy(r.y + r.h);
        let _ = write!(
            out,
            "0\nPOLYLINE\n8\n{}\n6\n{}\n66\n1\n70\n1\n\
0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nSEQEND\n",
            r.layer, lt, r.layer, x0, y_bot, r.layer, x1, y_bot, r.layer, x1, y_top, r.layer, x0, y_top
        );
    }

    // Lines
    for l in &view.lines {
        let lt = dxf_ltype_for(l.style);
        let _ = write!(
            out,
            "0\nLINE\n8\n{}\n6\n{}\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n",
            l.layer,
            lt,
            dx(l.x1),
            dy(l.y1),
            dx(l.x2),
            dy(l.y2)
        );
    }

    // Dimensions -> OLCU layer lines + TEXT
    for d in &view.dims {
        let (x1, y1, x2, y2) = (dx(d.x1), dy(d.y1), dx(d.x2), dy(d.y2));
        if d.vertical {
            let dim_x = x1 + d.offset;
            let _ = write!(
                out,
                "0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nTEXT\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n22.0\n1\n{}\n",
                x1,
                y1,
                dim_x,
                y1,
                x2,
                y2,
                dim_x,
                y2,
                dim_x,
                y1,
                dim_x,
                y2,
                dim_x + if d.offset >= 0.0 { 10.0 } else { -54.0 },
                (y1 + y2) * 0.5,
                dxf_clean_text(&d.label)
            );
        } else {
            let dim_y = y1 - d.offset;
            let _ = write!(
                out,
                "0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nLINE\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nTEXT\n8\nOLCU\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n22.0\n1\n{}\n",
                x1,
                y1,
                x1,
                dim_y,
                x2,
                y2,
                x2,
                dim_y,
                x1,
                dim_y,
                x2,
                dim_y,
                (x1 + x2) * 0.5 - 24.0,
                dim_y + 10.0,
                dxf_clean_text(&d.label)
            );
        }
    }

    // Texts -> METIN
    for t in &view.texts {
        let _ = write!(
            out,
            "0\nTEXT\n8\nMETIN\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n{:.1}\n1\n{}\n",
            dx(t.x),
            dy(t.y),
            t.size_mm.clamp(14.0, 36.0),
            dxf_clean_text(&t.text)
        );
    }

    // Balloons -> EKSEN + METIN
    if include_balloons {
        for b in &view.balloons {
            let bx = dx(b.x);
            let by = dy(b.y);
            let tgx = dx(b.target_x);
            let tgy = dy(b.target_y);
            let _ = write!(
                out,
                "0\nLINE\n8\nEKSEN\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n11\n{:.2}\n21\n{:.2}\n31\n0.0\n\
0\nCIRCLE\n8\nEKSEN\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n22.0\n\
0\nTEXT\n8\nMETIN\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n20.0\n1\n{}\n",
                bx,
                by,
                tgx,
                tgy,
                bx,
                by,
                bx - 8.0,
                by - 8.0,
                b.number
            );
        }
    }
}

pub fn export_module_drawing_dxf(spec: &ModuleDrawingSpec) -> String {
    let mut s = String::with_capacity(24576);
    // HEADER (AC1009, mm units)
    let _ = write!(
        s,
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n"
    );
    // TABLES: LTYPE + LAYER
    let _ = write!(
        s,
        "0\nSECTION\n2\nTABLES\n\
0\nTABLE\n2\nLTYPE\n70\n3\n\
0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n\
0\nLTYPE\n2\nDASHED\n70\n0\n3\nDashed __ __\n72\n65\n73\n2\n40\n15.0\n49\n10.0\n49\n-5.0\n\
0\nLTYPE\n2\nCENTER\n70\n0\n3\nCenter ____ _ ____\n72\n65\n73\n4\n40\n28.0\n49\n16.0\n49\n-4.0\n49\n4.0\n49\n-4.0\n\
0\nENDTAB\n\
0\nTABLE\n2\nLAYER\n70\n6\n"
    );
    for (name, color, ltype) in [
        ("GOVDE", 7, "CONTINUOUS"),
        ("KESIT", 4, "CONTINUOUS"),
        ("OLCU", 5, "CONTINUOUS"),
        ("EKSEN", 1, "DASHED"),
        ("METIN", 2, "CONTINUOUS"),
        ("ANTET", 3, "CONTINUOUS"),
    ] {
        let _ = write!(
            s,
            "0\nLAYER\n2\n{}\n70\n0\n62\n{}\n6\n{}\n",
            name, color, ltype
        );
    }
    let _ = write!(s, "0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");

    // Place Front, Side Section A-A, Top Section B-B, and Isometric side by side in mm
    let gap = 250.0_f32;
    let x_front = 0.0_f32;
    let x_side = x_front + spec.front_view.bounds_w + gap;
    let x_top = x_side + spec.side_section.bounds_w + gap;
    let x_iso = x_top + spec.top_section.bounds_w + gap;

    write_dxf_view(&mut s, &spec.front_view, x_front, 0.0, false);
    write_dxf_view(&mut s, &spec.side_section, x_side, 0.0, false);
    write_dxf_view(&mut s, &spec.top_section, x_top, 0.0, false);
    write_dxf_view(&mut s, &spec.iso_callout, x_iso, 0.0, true);

    // Title Block (ANTET) below Front Elevation
    let tb_w = 1200.0_f32;
    let tb_h = 340.0_f32;
    let tb_x = 0.0_f32;
    let tb_y = -tb_h - 140.0;
    let _ = write!(
        s,
        "0\nPOLYLINE\n8\nANTET\n66\n1\n70\n1\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nVERTEX\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n\
0\nSEQEND\n",
        tb_x,
        tb_y,
        tb_x + tb_w,
        tb_y,
        tb_x + tb_w,
        tb_y + tb_h,
        tb_x,
        tb_y + tb_h
    );
    let antet_lines = if is_en() {
        [
            format!(
                "FURNICAD TITLE BLOCK | {} - {} ({})",
                spec.module_code, spec.module_name, spec.category_label
            ),
            format!(
                "Project: {} | Customer: {} | Date: {}",
                spec.project_name, spec.customer_name, spec.date_str
            ),
            format!(
                "Dims: {} | Scale: {} | Base/Legs: {}",
                spec.dims_text, spec.scale_label, spec.base_support_label
            ),
            format!(
                "Carcass: {} | Front: {} | Back: {}",
                spec.body_mat_name, spec.front_mat_name, spec.back_mat_name
            ),
            format!(
                "Part Items: {} | Hardware Items: {}",
                spec.parts.len(),
                spec.hardware.len()
            ),
        ]
    } else {
        [
            format!(
                "ATOLYECAD IMALAT PAFTASI | {} - {} ({})",
                spec.module_code, spec.module_name, spec.category_label
            ),
            format!(
                "Proje: {} | Musteri: {} | Tarih: {}",
                spec.project_name, spec.customer_name, spec.date_str
            ),
            format!(
                "Olcu: {} | Olcek: {} | Baza/Ayak: {}",
                spec.dims_text, spec.scale_label, spec.base_support_label
            ),
            format!(
                "Govde: {} | Kapak: {} | Arkalik: {}",
                spec.body_mat_name, spec.front_mat_name, spec.back_mat_name
            ),
            format!(
                "Parca Kalemi: {} | Aksesuar Kalemi: {}",
                spec.parts.len(),
                spec.hardware.len()
            ),
        ]
    };
    for (i, line) in antet_lines.iter().enumerate() {
        let ty = tb_y + tb_h - 56.0 - i as f32 * 56.0;
        let _ = write!(
            s,
            "0\nTEXT\n8\nANTET\n10\n{:.2}\n20\n{:.2}\n30\n0.0\n40\n26.0\n1\n{}\n",
            tb_x + 28.0,
            ty,
            dxf_clean_text(line)
        );
    }

    let _ = write!(s, "0\nENDSEC\n0\nEOF\n");
    s
}

// ============================================================
// Site Plumbing / Electrical / Gas / Hood Rough-In Blueprint
// (Tesisat Ön Hazırlık Paftası)
// ============================================================

#[derive(Clone, Debug)]
pub struct RoughInPoint {
    pub wall_id: String,
    pub kind_label: String,
    pub x_from_left_mm: f32,
    pub y_from_floor_mm: f32,
    pub note: String,
}

fn project_cabinet_to_wall(cab: &CabinetModule, design: &RoomDesign) -> (String, f32, f32) {
    if design.walls.is_empty() {
        let len = design.width.max(3000.0);
        let x = (cab.x + cab.width * 0.5).clamp(0.0, len).round();
        return ("w1".to_string(), x, len);
    }
    let bb = cabinet_world_aabb(cab);
    let cx = (bb.min_x + bb.max_x) * 0.5;
    let cz = (bb.min_z + bb.max_z) * 0.5;
    let rcx = design.width * 0.5;
    let rcz = design.depth * 0.5;

    let mut best: Option<(f32, String, f32, f32)> = None;
    for w in &design.walls {
        let info = wall_geom_info(w, rcx, rcz);
        let t = (cx - info.cab_origin_x) * info.cab_tx + (cz - info.cab_origin_y) * info.cab_ty;
        let normal_dist = ((cx - info.cab_origin_x) * info.nx + (cz - info.cab_origin_y) * info.ny).abs();
        let outside = if t < 0.0 {
            -t
        } else if t > info.length {
            t - info.length
        } else {
            0.0
        };
        let mut ang_diff = (cab.rotation_y - info.rotation_y_deg).rem_euclid(360.0);
        if ang_diff > 180.0 {
            ang_diff = 360.0 - ang_diff;
        }
        let score = normal_dist + outside * 2.5 + ang_diff * 4.0;
        if best.as_ref().map(|b| score < b.0).unwrap_or(true) {
            best = Some((score, w.id.clone(), t.clamp(0.0, info.length).round(), info.length));
        }
    }
    let (_, wid, x, wlen) = best.unwrap();
    (wid, x, wlen)
}

/// Automatically collects all wall utility fixtures (Water, Gas, Outlet, Combi)
/// PLUS inferred appliance hookups from placed cabinets (Sink, Dishwasher, Hob, Hood, OvenTall, Fridge).
pub fn collect_roughin_points(design: &RoomDesign) -> Vec<RoughInPoint> {
    let en = is_en();
    let mut pts: Vec<RoughInPoint> = Vec::new();

    // 1. Explicit wall utility fixtures
    for fx in &design.fixtures {
        if !fx.kind.is_utility() {
            continue;
        }
        let x_mid = (fx.offset_mm + fx.width_mm * 0.5).max(0.0).round();
        let y_elev = fx.elevation_mm.max(0.0).round();
        let riser = if fx.has_vertical_riser {
            if en {
                " | Vertical riser pipe"
            } else {
                " | Dikey kolon / yükselen boru"
            }
        } else {
            ""
        };
        pts.push(RoughInPoint {
            wall_id: fx.wall_id.clone(),
            kind_label: fx.kind.label().to_string(),
            x_from_left_mm: x_mid,
            y_from_floor_mm: y_elev,
            note: format!(
                "{} ({:.0}×{:.0} mm){}",
                fx.name, fx.width_mm, fx.height_mm, riser
            ),
        });
    }

    // 2. Inferred appliance hookups from placed cabinets
    for cab in &design.cabinets {
        let (wall_id, x_c, wall_len) = project_cabinet_to_wall(cab, design);
        match cab.category {
            CabinetCategory::Sink => {
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr(
                        "Evye Soğuk/Sıcak Su + Ø50 Gider",
                        "Sink Cold/Hot Water + Ø50 Drain",
                    )
                    .to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: 500.0,
                    note: if en {
                        format!(
                            "{}: Cold/Hot 1/2\" angle valves (150mm spacing) + Ø50 PVC drain at Y=500mm",
                            cab.name
                        )
                    } else {
                        format!(
                            "{}: Soğuk/Sıcak 1/2\" taharet musluğu (150mm aks) + Ø50 PVC pis su gideri (Y=500mm)",
                            cab.name
                        )
                    },
                });
            }
            CabinetCategory::Dishwasher => {
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr(
                        "Bulaşık Mak. Soğuk Su + Gider",
                        "Dishwasher Cold Water + Drain",
                    )
                    .to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: 500.0,
                    note: if en {
                        format!(
                            "{}: 3/4\" cold supply tap + Ø50 drain (route to adjacent sink cabinet)",
                            cab.name
                        )
                    } else {
                        format!(
                            "{}: 3/4\" soğuk su musluğu + Ø50 gider (yan evye dolabından erişim)",
                            cab.name
                        )
                    },
                });
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr(
                        "16A Topraklı Priz (Bulaşık Mak.)",
                        "16A Grounded Socket (Dishwasher)",
                    )
                    .to_string(),
                    x_from_left_mm: (x_c + 120.0).min(wall_len).round(),
                    y_from_floor_mm: 500.0,
                    note: if en {
                        format!("{}: Dedicated 16A / 2.5mm² grounded socket", cab.name)
                    } else {
                        format!("{}: Bağımsız 16A / 2.5mm² topraklı priz hattı", cab.name)
                    },
                });
            }
            CabinetCategory::Hob => {
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr(
                        "Ocak Gaz / 3-Faz Elektrik",
                        "Hob Gas / 3-Phase Electric",
                    )
                    .to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: 650.0,
                    note: if en {
                        format!(
                            "{}: Gas shutoff valve + 3-phase / 16A induction supply below countertop (Y=650mm)",
                            cab.name
                        )
                    } else {
                        format!(
                            "{}: Doğalgaz vanası + 3-faz / 16A indüksiyon elektrik çıkışı (Y=650mm)",
                            cab.name
                        )
                    },
                });
            }
            CabinetCategory::Hood => {
                let hood_y = (cab.y + cab.height + 120.0).round();
                let duct = if cab.hood_config.duct_diameter_mm > 50.0 {
                    cab.hood_config.duct_diameter_mm
                } else {
                    150.0
                };
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr(
                        "Davlumbaz Baca (Ø150) + Priz",
                        "Hood Exhaust Duct (Ø150) + Socket",
                    )
                    .to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: hood_y,
                    note: if en {
                        format!(
                            "{}: Ø{:.0}mm exhaust duct opening + 16A hood power socket at Y={:.0}mm",
                            cab.name, duct, hood_y
                        )
                    } else {
                        format!(
                            "{}: Ø{:.0}mm baca deliği + 16A davlumbaz elektrik prizi (Y={:.0}mm)",
                            cab.name, duct, hood_y
                        )
                    },
                });
            }
            CabinetCategory::OvenTall => {
                let oven_y = (cab.oven_base_height_mm.clamp(450.0, 900.0) + 150.0).round();
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr("16A Ankastre Fırın Prizi", "16A Built-in Oven Socket")
                        .to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: oven_y,
                    note: if en {
                        format!("{}: Dedicated 16A oven power line (3x2.5mm²)", cab.name)
                    } else {
                        format!("{}: Bağımsız 16A fırın sigorta hattı (3x2.5mm²)", cab.name)
                    },
                });
                if cab.has_microwave_niche {
                    let mw_y = (cab.oven_base_height_mm.clamp(450.0, 900.0) + 595.0 + 180.0).round();
                    pts.push(RoughInPoint {
                        wall_id: wall_id.clone(),
                        kind_label: tr("16A Mikrodalga Prizi", "16A Microwave Socket").to_string(),
                        x_from_left_mm: x_c,
                        y_from_floor_mm: mw_y,
                        note: if en {
                            format!("{}: 16A grounded socket behind microwave niche", cab.name)
                        } else {
                            format!("{}: Mikrodalga nişi arkası 16A topraklı priz", cab.name)
                        },
                    });
                }
            }
            CabinetCategory::Fridge => {
                pts.push(RoughInPoint {
                    wall_id: wall_id.clone(),
                    kind_label: tr("16A Buzdolabı Prizi", "16A Fridge Socket").to_string(),
                    x_from_left_mm: x_c,
                    y_from_floor_mm: 450.0,
                    note: if en {
                        format!("{}: Dedicated 16A socket (continuous power, Y=450mm)", cab.name)
                    } else {
                        format!("{}: Sürekli enerjili 16A buzdolabı prizi (Y=450mm)", cab.name)
                    },
                });
            }
            _ => {}
        }
    }

    pts.sort_by(|a, b| {
        a.wall_id
            .cmp(&b.wall_id)
            .then_with(|| a.x_from_left_mm.total_cmp(&b.x_from_left_mm))
            .then_with(|| a.y_from_floor_mm.total_cmp(&b.y_from_floor_mm))
    });
    pts
}

fn roughin_color_hex(kind_label: &str) -> &'static str {
    let low = kind_label.to_lowercase();
    if low.contains("su") || low.contains("water") || low.contains("gider") || low.contains("drain") {
        "#0284c7"
    } else if low.contains("gaz") || low.contains("gas") || low.contains("kombi") || low.contains("combi") {
        "#d97706"
    } else if low.contains("baca") || low.contains("duct") || low.contains("hood") || low.contains("davlumbaz") {
        "#7c3aed"
    } else {
        "#dc2626"
    }
}

/// Exports a printable contractor Site Plumbing/Electrical/Gas/Hood Rough-In Sheet (HTML + per-wall SVG elevations + Coordinate Table).
pub fn export_roughin_html(
    design: &RoomDesign,
    project_name: &str,
    customer_name: &str,
) -> String {
    let en = is_en();
    let points = collect_roughin_points(design);
    let numbered: Vec<(usize, &RoughInPoint)> = points.iter().enumerate().map(|(i, p)| (i + 1, p)).collect();

    let mut wall_ids: Vec<String> = Vec::new();
    for w in &design.walls {
        if !wall_ids.contains(&w.id) {
            wall_ids.push(w.id.clone());
        }
    }
    for pt in &points {
        if !wall_ids.contains(&pt.wall_id) {
            wall_ids.push(pt.wall_id.clone());
        }
    }
    if wall_ids.is_empty() {
        wall_ids.push("w1".to_string());
    }

    let mut h = String::with_capacity(16384);
    let _ = write!(
        h,
        "<!DOCTYPE html><html lang=\"{}\"><head><meta charset=\"utf-8\">\
<title>{} — {}</title>\
<style>\
@page {{ size: A4 landscape; margin: 10mm; }}\
* {{ box-sizing: border-box; font-family: 'Segoe UI', Arial, sans-serif; }}\
body {{ margin: 0; padding: 14px; color: #0f172a; background: #fff; font-size: 11px; }}\
.hdr {{ background: #0f172a; color: #fff; padding: 10px 14px; display: flex; justify-content: space-between; align-items: center; border-bottom: 3px solid #f59e0b; }}\
.hdr h1 {{ margin: 0; font-size: 15px; letter-spacing: 0.4px; }}\
.meta {{ font-size: 11px; color: #fde68a; text-align: right; }}\
.legend {{ display: flex; gap: 18px; padding: 6px 12px; background: #f1f5f9; border: 1px solid #cbd5e1; margin: 8px 0 10px 0; font-weight: 600; }}\
.dot {{ display: inline-block; width: 10px; height: 10px; border-radius: 50%; margin-right: 5px; vertical-align: middle; }}\
.walls {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(460px, 1fr)); gap: 10px; margin-bottom: 12px; }}\
.wall-card {{ border: 1px solid #94a3b8; border-radius: 3px; padding: 6px; page-break-inside: avoid; }}\
.wall-card h3 {{ margin: 0 0 6px 0; font-size: 12px; color: #0f172a; border-bottom: 1px solid #e2e8f0; padding-bottom: 3px; }}\
table {{ width: 100%; border-collapse: collapse; margin-top: 6px; }}\
th {{ background: #1e293b; color: #fff; padding: 5px 7px; text-align: left; font-size: 10.5px; }}\
td {{ border-bottom: 1px solid #e2e8f0; padding: 4px 7px; font-size: 10.5px; }}\
tr:nth-child(even) td {{ background: #f8fafc; }}\
.coord {{ font-family: Consolas, monospace; font-weight: 700; color: #0369a1; }}\
.badge {{ display: inline-block; padding: 1px 6px; border-radius: 9px; color: #fff; font-weight: 700; font-size: 10px; }}\
.note-box {{ margin-top: 10px; padding: 7px 10px; background: #fffbeb; border-left: 3px solid #d97706; font-size: 10.5px; }}\
</style></head><body>",
        if en { "en" } else { "tr" },
        tr("Tesisat Ön Hazırlık Paftası", "Site Rough-In Blueprint"),
        esc_xml(project_name)
    );

    let _ = write!(
        h,
        "<div class=\"hdr\"><div><h1>{}</h1></div>\
<div class=\"meta\"><strong>{}</strong><br>{}: {} | {}</div></div>",
        tr(
            "TESİSAT ÖN HAZIRLIK PAFTASI (SU / ELEKTRİK / GAZ / BACA)",
            "SITE ROUGH-IN BLUEPRINT (PLUMBING / ELECTRICAL / GAS / DUCT)"
        ),
        esc_xml(project_name),
        tr("Müşteri", "Customer"),
        esc_xml(customer_name),
        today_iso()
    );

    let _ = write!(
        h,
        "<div class=\"legend\">\
<span><i class=\"dot\" style=\"background:#0284c7\"></i>{}</span>\
<span><i class=\"dot\" style=\"background:#dc2626\"></i>{}</span>\
<span><i class=\"dot\" style=\"background:#d97706\"></i>{}</span>\
<span><i class=\"dot\" style=\"background:#7c3aed\"></i>{}</span>\
</div><div class=\"walls\">",
        tr("Su &amp; Pis Su Gideri", "Water &amp; Drain"),
        tr("Elektrik Prizi (16A / 3-Faz)", "Electrical Socket (16A / 3-Ph)"),
        tr("Doğalgaz &amp; Kombi", "Gas &amp; Combi Boiler"),
        tr("Davlumbaz Bacası (Ø150)", "Hood Exhaust Duct (Ø150)")
    );

    // Per-wall SVG Elevation Diagrams
    for wid in &wall_ids {
        let wall_ref = design.walls.iter().find(|w| &w.id == wid);
        let wlen = wall_ref.map(wall_length).unwrap_or_else(|| design.width.max(3000.0));
        let wh = wall_ref.map(|w| w.height).unwrap_or_else(|| design.height.max(2600.0));
        let w_pts: Vec<(usize, &RoughInPoint)> = numbered
            .iter()
            .copied()
            .filter(|(_, p)| p.wall_id == *wid)
            .collect();

        let svg_w = 540.0_f32;
        let svg_h = 260.0_f32;
        let pad_l = 48.0_f32;
        let pad_r = 18.0_f32;
        let pad_t = 18.0_f32;
        let pad_b = 34.0_f32;
        let iw = svg_w - pad_l - pad_r;
        let ih = svg_h - pad_t - pad_b;
        let sc = (iw / wlen.max(500.0)).min(ih / wh.max(1800.0));
        let ox = pad_l + (iw - wlen * sc) * 0.5;
        let oy_bot = pad_t + ih - (ih - wh * sc) * 0.5;
        let sx = |mm: f32| ox + mm * sc;
        let sy = |mm: f32| oy_bot - mm * sc;

        let _ = write!(
            h,
            "<div class=\"wall-card\"><h3>{}: {} ({:.0} × {:.0} mm) — {} {}</h3>\
<svg viewBox=\"0 0 {:.0} {:.0}\" width=\"100%\" height=\"auto\" xmlns=\"http://www.w3.org/2000/svg\">\
<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#f8fafc\" stroke=\"#0f172a\" stroke-width=\"1.6\"/>",
            tr("DUVAR", "WALL"),
            esc_xml(wid),
            wlen,
            wh,
            w_pts.len(),
            tr("nokta", "points"),
            svg_w,
            svg_h,
            sx(0.0),
            sy(wh),
            wlen * sc,
            wh * sc
        );

        // Horizontal reference elevation lines
        for (elev, lbl) in [(860.0_f32, "860mm"), (1450.0_f32, "1450mm")] {
            if elev < wh {
                let _ = write!(
                    h,
                    "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#94a3b8\" stroke-width=\"0.8\" stroke-dasharray=\"5,4\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"8.5\" fill=\"#64748b\">{}</text>",
                    sx(0.0),
                    sy(elev),
                    sx(wlen),
                    sy(elev),
                    sx(0.0) - 5.0,
                    sy(elev) + 3.0,
                    lbl
                );
            }
        }
        // Y=0 and Y=wall_h labels
        let _ = write!(
            h,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"9\" font-weight=\"700\" fill=\"#0f172a\">0</text>\
<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"9\" font-weight=\"700\" fill=\"#0f172a\">{:.0}</text>",
            sx(0.0) - 5.0,
            sy(0.0) + 3.0,
            sx(0.0) - 5.0,
            sy(wh) + 3.0,
            wh
        );

        // X-axis mm ticks every 500mm
        let mut xtick = 0.0_f32;
        while xtick <= wlen + 1.0 {
            let xval = xtick.min(wlen);
            let px = sx(xval);
            let _ = write!(
                h,
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#475569\" stroke-width=\"0.9\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"8.5\" fill=\"#475569\">{:.0}</text>",
                px,
                sy(0.0),
                px,
                sy(0.0) + 5.0,
                px,
                sy(0.0) + 16.0,
                xval
            );
            xtick += 500.0;
        }
        let _ = write!(
            h,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"8.5\" fill=\"#0369a1\" font-weight=\"700\">{}</text>",
            sx(wlen * 0.5),
            svg_h - 4.0,
            tr("Soldan Mesafe X (mm)", "Distance from Left X (mm)")
        );

        // Ghost cabinet boxes on this wall
        if let Some(w_ref) = wall_ref {
            let info = wall_geom_info(w_ref, design.width * 0.5, design.depth * 0.5);
            for cab in &design.cabinets {
                let bb = cabinet_world_aabb(cab);
                let cx_w = (bb.min_x + bb.max_x) * 0.5;
                let cz_w = (bb.min_z + bb.max_z) * 0.5;
                let dist = ((cx_w - info.cab_origin_x) * info.nx + (cz_w - info.cab_origin_y) * info.ny).abs();
                let t = (cx_w - info.cab_origin_x) * info.cab_tx + (cz_w - info.cab_origin_y) * info.cab_ty;
                if dist <= cab.depth + 220.0 && t >= -100.0 && t <= wlen + 100.0 {
                    let left = (t - cab.width * 0.5).clamp(0.0, wlen);
                    let right = (t + cab.width * 0.5).clamp(0.0, wlen);
                    if right > left + 10.0 {
                        let rx = sx(left);
                        let ry = sy((cab.y + cab.height).min(wh));
                        let rw = (right - left) * sc;
                        let rh = (cab.height.min(wh - cab.y)).max(0.0) * sc;
                        let _ = write!(
                            h,
                            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"#cbd5e1\" stroke-width=\"1\" stroke-dasharray=\"3,2\"/>",
                            rx, ry, rw, rh
                        );
                    }
                }
            }
        }

        // Rough-in point markers + crosshairs
        for &(num, pt) in &w_pts {
            let px = sx(pt.x_from_left_mm.clamp(0.0, wlen));
            let py = sy(pt.y_from_floor_mm.clamp(0.0, wh));
            let col = roughin_color_hex(&pt.kind_label);
            let _ = write!(
                h,
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"0.7\" stroke-dasharray=\"2,2\" opacity=\"0.7\"/>\
<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{}\" stroke-width=\"0.7\" stroke-dasharray=\"2,2\" opacity=\"0.7\"/>\
<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"8.5\" fill=\"#fff\" stroke=\"{}\" stroke-width=\"1.8\"/>\
<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"8.5\" font-weight=\"700\" fill=\"{}\">{}</text>\
<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"7.5\" fill=\"#1e293b\">({:.0},{:.0})</text>",
                px, py, px, sy(0.0), col,
                sx(0.0), py, px, py, col,
                px, py, col,
                px, py + 3.0, col, num,
                px, py - 11.0, pt.x_from_left_mm, pt.y_from_floor_mm
            );
        }

        h.push_str("</svg></div>");
    }

    h.push_str("</div>");

    // Complete Rough-In Coordinate Table
    let _ = write!(
        h,
        "<table><thead><tr><th>#</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        tr("Duvar", "Wall"),
        tr("Tesisat Tipi / Nokta", "Rough-In Point Type"),
        tr("Soldan X (mm)", "X from Left (mm)"),
        tr("Yerden Y (mm)", "Y from Floor (mm)"),
        tr("Usta / Şantiye Açıklaması", "Contractor / Site Note")
    );
    for &(num, pt) in &numbered {
        let col = roughin_color_hex(&pt.kind_label);
        let _ = write!(
            h,
            "<tr><td><span class=\"badge\" style=\"background:{}\">#{}</span></td>\
<td><strong>{}</strong></td><td>{}</td>\
<td class=\"coord\">{:.0} mm</td><td class=\"coord\">{:.0} mm</td><td>{}</td></tr>",
            col,
            num,
            esc_xml(&pt.wall_id),
            esc_xml(&pt.kind_label),
            pt.x_from_left_mm,
            pt.y_from_floor_mm,
            esc_xml(&pt.note)
        );
    }
    let _ = write!(
        h,
        "</tbody></table>\
<div class=\"note-box\"><strong>{}:</strong> {}</div>\
</body></html>",
        tr("Şantiye Kontrol Notu", "Site Verification Note"),
        tr(
            "Tüm ölçüler bitmiş şap/seramik zemin kotundan (+0.00) ve duvar sol iç köşesinden milimetre (mm) olarak verilmiştir. Montaj öncesi lazer metre ile doğrulayınız.",
            "All coordinates are given in millimeters (mm) from finished floor level (+0.00) and inner left wall corner. Verify on-site with a laser distance meter prior to rough-in."
        )
    );
    h
}

// ============================================================
// Unit Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;

    fn sample_materials() -> Vec<MaterialItem> {
        vec![
            MaterialItem {
                id: "mat_beyaz_sunta".into(),
                code: "SNT-18".into(),
                name: "18mm Beyaz Suntalam".into(),
                category: "suntalam".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 900.0,
                sale_price: 1350.0,
                stock_qty: 20.0,
                min_stock_qty: 5.0,
                color: [242, 242, 240, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_antrasit_mdf".into(),
                code: "MDF-18".into(),
                name: "18mm Antrasit MDFLAM".into(),
                category: "mdflam".into(),
                thickness: 18.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 1400.0,
                sale_price: 2100.0,
                stock_qty: 15.0,
                min_stock_qty: 4.0,
                color: [72, 78, 86, 255],
                has_grain: true,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
            MaterialItem {
                id: "mat_arkalik_8".into(),
                code: "ARK-8".into(),
                name: "8mm Beyaz Arkalık MDF".into(),
                category: "arkalik".into(),
                thickness: 8.0,
                sheet_width: 2100.0,
                sheet_height: 2800.0,
                purchase_price: 450.0,
                sale_price: 680.0,
                stock_qty: 25.0,
                min_stock_qty: 5.0,
                color: [245, 245, 245, 255],
                has_grain: false,
                currency: String::new(),
                texture_path: String::new(),
                tile_scale_mm: 600.0,
                gloss_level: 0.25,
                matched_edge_band_id: String::new(),
            },
        ]
    }

    fn make_cab(id: &str, cat: CabinetCategory) -> CabinetModule {
        create_cabinet_from_preset(
            id,
            cat,
            100.0,
            100.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        )
    }

    #[test]
    fn test_module_drawing_spec_svg_dxf_html_for_standard_categories() {
        let mats = sample_materials();
        let mut design = RoomDesign::default();
        design.width = 4200.0;
        design.depth = 3400.0;
        design.height = 2600.0;

        let fridge = make_cab("c_fridge", CabinetCategory::Fridge);
        let mut oven = make_cab("c_oven", CabinetCategory::OvenTall);
        oven.has_microwave_niche = true;
        let dw = make_cab("c_dw", CabinetCategory::Dishwasher);
        let sink = make_cab("c_sink", CabinetCategory::Sink);
        let mut hood = make_cab("c_hood", CabinetCategory::Hood);
        hood.hood_config.style = HoodStyle::FrontWoodFascia;
        let corner_w = make_cab("c_cw", CabinetCategory::CornerWardrobe);

        design.cabinets = vec![fridge, oven, dw, sink, hood, corner_w];

        for (idx, cab) in design.cabinets.iter().enumerate() {
            let spec = build_module_drawing_spec(
                cab,
                idx,
                &design,
                &mats,
                "Dalga 9 Test Mutfak",
                "Test Müşteri",
            );

            assert_eq!(spec.module_code, format!("M{}", idx + 1));
            assert!(!spec.parts.is_empty(), "{} must have parts", cab.name);
            assert!(!spec.hardware.is_empty(), "{} must have hardware", cab.name);
            assert!(!spec.front_view.dims.is_empty(), "{} front dims", cab.name);
            assert!(!spec.side_section.dims.is_empty(), "{} side dims", cab.name);
            assert!(!spec.top_section.dims.is_empty(), "{} top dims", cab.name);
            assert!(
                !spec.iso_callout.balloons.is_empty(),
                "{} iso balloons",
                cab.name
            );
            assert_eq!(
                spec.iso_callout.balloons.len(),
                spec.parts.len(),
                "{} balloon count must match parts",
                cab.name
            );

            // Specific engineering assertions
            assert!(
                spec.assembly_notes
                    .iter()
                    .all(|n| !n.contains("18mm 18mm") && !n.contains("8mm 8mm")),
                "Assembly notes must not duplicate thickness prefix: {:?}",
                spec.assembly_notes
            );
            if cab.category == CabinetCategory::Fridge {
                assert!(
                    spec.assembly_notes
                        .iter()
                        .any(|n| n.contains("hava bacası") || n.contains("tabansız")),
                    "Fridge drawing must include ventilation & floor-seating notes"
                );
                assert!(
                    spec.parts.iter().any(|p| p.name.contains("Üst Dolap")),
                    "Fridge drawing must list over-fridge top cabinet parts"
                );
            }
            if cab.category == CabinetCategory::OvenTall {
                assert!(
                    spec.front_view.dims.iter().any(|d| d.label == "595")
                        && spec.front_view.dims.iter().any(|d| d.label == "380"),
                    "OvenTall with microwave must dimension both 595mm and 380mm niches"
                );
            }
            if cab.category == CabinetCategory::Sink {
                assert!(
                    spec.parts.iter().any(|p| p.name.contains("Düşey Kayıt")),
                    "Sink drawing must include vertical connecting rails"
                );
            }
            if cab.category == CabinetCategory::Hood {
                assert!(
                    spec.parts.iter().any(|p| p.name.contains("Klapa")),
                    "FrontWoodFascia hood drawing must include wooden fascia"
                );
            }

            // SVG Export (standard + xray)
            let svg = export_module_drawing_svg(&spec, false, true);
            assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
            assert!(svg.contains("ÖN GÖRÜNÜŞ"));
            assert!(svg.contains("YAN KESİT A-A"));
            assert!(svg.contains("ÜST KESİT B-B"));
            assert!(svg.contains("TEKNİK ANTET"));

            let svg_xray = export_module_drawing_svg(&spec, true, false);
            assert!(svg_xray.contains("X-RAY"));

            // DXF Export (AC1009 with required layers)
            let dxf = export_module_drawing_dxf(&spec);
            assert!(dxf.contains("SECTION"));
            assert!(dxf.contains("AC1009"));
            assert!(dxf.contains("ENTITIES"));
            assert!(dxf.contains("EOF"));
            for layer in ["GOVDE", "KESIT", "OLCU", "EKSEN", "METIN", "ANTET"] {
                assert!(dxf.contains(layer), "DXF missing layer {}", layer);
            }
        }

        // Complete HTML Workshop Assembly Drawing Book
        let html = export_all_module_drawings_html(
            &design,
            &mats,
            "Dalga 9 Test Mutfak",
            "Test Müşteri",
        );
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("@page { size: A4 landscape;"));
        assert!(html.contains("M1") && html.contains("M6"));
        assert!(html.contains("<svg "));
    }

    #[test]
    fn test_module_drawing_angled_135_and_diagonal_front_corners() {
        let mats = sample_materials();
        let design = RoomDesign::default();

        // 1. 135° mitered corner base cabinet
        let mut c135 = make_cab("c_135", CabinetCategory::CornerLBase);
        c135.corner_angle_deg = 135.0;
        let spec135 = build_module_drawing_spec(&c135, 0, &design, &mats, "Açılı Proje", "Müşteri");
        assert!(spec135.top_section.title.contains("135°"));
        assert!(spec135.assembly_notes.iter().any(|n| n.contains("135°")));
        assert!(!spec135.top_section.lines.is_empty());
        let svg135 = export_module_drawing_svg(&spec135, false, true);
        assert!(svg135.contains("135°"));

        // 2. 120° diagonal-front corner wardrobe
        let mut c120d = make_cab("c_120d", CabinetCategory::CornerWardrobe);
        c120d.corner_angle_deg = 120.0;
        c120d.corner_diagonal_front = true;
        let spec120d = build_module_drawing_spec(&c120d, 1, &design, &mats, "Açılı Proje", "Müşteri");
        assert!(spec120d.top_section.title.contains("120°") && spec120d.top_section.title.contains("ÇAPRAZ"));
        assert!(spec120d.assembly_notes.iter().any(|n| n.contains("Çapraz Ön Kapak")));
        let dxf = export_module_drawing_dxf(&spec120d);
        assert!(dxf.contains("ENTITIES") && dxf.contains("EOF"));
    }

    #[test]
    fn test_collect_roughin_points_and_export_roughin_html() {
        let mut design = RoomDesign::default();
        crate::core::room_engine::create_room_template(
            &mut design,
            crate::core::room_engine::RoomShape::L,
            3800.0,
            3000.0,
            2600.0,
        );
        design.cabinets.push(make_cab("c_sink", CabinetCategory::Sink));
        design.cabinets.push(make_cab("c_dw", CabinetCategory::Dishwasher));
        design.cabinets.push(make_cab("c_hob", CabinetCategory::Hob));
        design.cabinets.push(make_cab("c_hood", CabinetCategory::Hood));
        let mut oven = make_cab("c_oven", CabinetCategory::OvenTall);
        oven.has_microwave_niche = true;
        design.cabinets.push(oven);
        design.cabinets.push(make_cab("c_fridge", CabinetCategory::Fridge));

        let pts = collect_roughin_points(&design);
        assert!(pts.len() >= 10, "Expected wall fixtures + inferred appliance hookups, got {}", pts.len());
        assert!(pts.iter().any(|p| p.y_from_floor_mm == 500.0 && (p.kind_label.contains("Ø50") || p.kind_label.contains("Drain"))));
        assert!(pts.iter().any(|p| p.y_from_floor_mm == 650.0));
        assert!(pts.iter().any(|p| p.kind_label.contains("Ø150")));
        assert!(pts.iter().any(|p| p.kind_label.contains("16A")));

        let html = export_roughin_html(&design, "PRJ-001 Test Mutfak", "Ahmet Yılmaz");
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("<svg "));
        assert!(html.contains("500 mm") && html.contains("650 mm"));
        assert!(html.contains("PRJ-001 Test Mutfak"));
    }

    #[test]
    fn test_roughin_english_and_empty_walls_fallback() {
        let _guard = crate::core::i18n::LangGuard::new(crate::core::i18n::AppLang::En);
        let mut design = RoomDesign::default();
        design.width = 3200.0;
        design.height = 2500.0;
        design.cabinets.push(make_cab("c_sink", CabinetCategory::Sink));
        design.cabinets.push(make_cab("c_hood", CabinetCategory::Hood));

        let pts = collect_roughin_points(&design);
        assert_eq!(pts.len(), 2);
        assert!(pts.iter().all(|p| p.wall_id == "w1"));
        assert!(pts.iter().any(|p| p.kind_label.contains("Sink Cold/Hot Water")));
        assert!(pts.iter().any(|p| p.kind_label.contains("Hood Exhaust Duct")));

        let html = export_roughin_html(&design, "EN Kitchen", "John Doe");
        assert!(html.contains("lang=\"en\""));
        assert!(html.contains("SITE ROUGH-IN BLUEPRINT"));
        assert!(html.contains("Distance from Left X (mm)"));
    }
}
