use super::app_state::{AppState, AppTab};
use crate::core::ar_vr_export::{export_room_usdz_bytes, export_vr_walkthrough_html};
use crate::core::cam_export::{
    export_cutlist_csv, export_sheet_dxf, export_sheet_gcode, export_sheet_industrial_program,
    import_cutlist_csv,
};
use crate::core::cnc_sim::simulate_sheet_cnc_dry_run;
use crate::core::cost_engine::{calculate_tiered_option_quotes, OptionQuoteTier};
use crate::core::gltf_export::export_room_gltf;
use crate::core::i18n::{is_en, tr};
use crate::core::material_resolver::MaterialStatus;
use crate::core::module_drawing::{
    build_module_drawing_spec, export_all_module_drawings_html, export_module_drawing_dxf,
    export_module_drawing_svg, DrawingLineStyle, DrawingView2D, ModuleDrawingSpec,
};
use crate::core::nesting::run_batch_nesting;
use crate::core::raytracer::render_studio_raytrace_png;
use crate::core::report_export::{
    build_client_approval_package_html, build_installer_field_pack_html, build_labels_html,
    diff_revisions, export_accounting_ubl_json, export_html_to_pdf, export_workshop_pack,
};
use crate::db::database::AppDatabase;
use crate::core::room_engine::export_countertop_fabricator_dxf;
use crate::core::types::*;
use crate::core::vector_pdf::{export_module_drawings_pdf, export_quote_pdf, export_roughin_pdf};
use crate::core::web3d_export::export_interactive_web3d_html;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Margin, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
struct CutlistFilterState {
    search: String,
    material_filter: String,
    group_mode: u8, // 0 = Flat, 1 = By Material, 2 = By Module
}

#[derive(Clone, Default)]
struct NestingInspectState {
    sheet_idx: usize,
    selected_part_idx: Option<usize>,
}

#[derive(Clone, Default)]
struct ClientApprovalFormState {
    open: bool,
    client_name: String,
    notes: String,
}

fn edge_band_color_and_width(mm: f32, dark: bool) -> (Color32, f32) {
    if mm >= 0.8 {
        (
            if dark {
                Color32::from_rgb(245, 158, 11)
            } else {
                Color32::from_rgb(217, 119, 6)
            },
            2.6_f32,
        )
    } else if mm > 0.0 {
        (
            if dark {
                Color32::from_rgb(56, 189, 248)
            } else {
                Color32::from_rgb(0, 103, 192)
            },
            2.0_f32,
        )
    } else {
        (
            if dark {
                Color32::from_rgb(71, 85, 105)
            } else {
                Color32::from_rgb(196, 202, 212)
            },
            0.8_f32,
        )
    }
}

fn edge_band_compact_summary(eb: &EdgeBandingSpec) -> String {
    let edges = [
        (tr("Ü", "T"), eb.top),
        (tr("A", "B"), eb.bottom),
        (tr("S", "L"), eb.left),
        (tr("G", "R"), eb.right),
    ];
    let active: Vec<String> = edges
        .iter()
        .filter(|(_, v)| *v > 0.0)
        .map(|(k, v)| format!("{}:{:.1}", k, v))
        .collect();
    if active.is_empty() {
        "—".into()
    } else if active.len() == 4
        && (eb.top - eb.bottom).abs() < 0.05
        && (eb.top - eb.left).abs() < 0.05
        && (eb.top - eb.right).abs() < 0.05
    {
        format!("4×{:.1}", eb.top)
    } else {
        active.join(" ")
    }
}

fn draw_edge_banding_diagram(
    ui: &mut egui::Ui,
    eb: &EdgeBandingSpec,
    grain: GrainDirection,
    size: Vec2,
) {
    let dark = ui.visuals().dark_mode;
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    let inner = rect.shrink(2.0_f32);

    let bg = if dark { Color32::from_rgb(30, 41, 59) } else { Color32::WHITE };
    let brd = if dark { Color32::from_rgb(51, 65, 85) } else { Color32::from_rgb(196, 202, 212) };
    let grain_col = if dark { Color32::from_rgb(100, 116, 139) } else { Color32::from_rgb(148, 163, 184) };

    p.rect_filled(inner, 1.5_f32, bg);
    p.rect_stroke(
        inner,
        1.5_f32,
        Stroke::new(0.8_f32, brd),
        StrokeKind::Inside,
    );

    // Subtle grain direction mark in the center
    let c = inner.center();
    let grain_stroke = Stroke::new(1.0_f32, grain_col);
    match grain {
        GrainDirection::Length => {
            let half = (inner.width() * 0.28).max(4.0_f32);
            p.line_segment([Pos2::new(c.x - half, c.y), Pos2::new(c.x + half, c.y)], grain_stroke);
        }
        GrainDirection::Width => {
            let half = (inner.height() * 0.28).max(3.0_f32);
            p.line_segment([Pos2::new(c.x, c.y - half), Pos2::new(c.x, c.y + half)], grain_stroke);
        }
        GrainDirection::None => {}
    }

    // 4-edge PVC highlight strokes
    if eb.top > 0.0 {
        let (col, w) = edge_band_color_and_width(eb.top, dark);
        p.line_segment([inner.left_top(), inner.right_top()], Stroke::new(w, col));
    }
    if eb.bottom > 0.0 {
        let (col, w) = edge_band_color_and_width(eb.bottom, dark);
        p.line_segment([inner.left_bottom(), inner.right_bottom()], Stroke::new(w, col));
    }
    if eb.left > 0.0 {
        let (col, w) = edge_band_color_and_width(eb.left, dark);
        p.line_segment([inner.left_top(), inner.left_bottom()], Stroke::new(w, col));
    }
    if eb.right > 0.0 {
        let (col, w) = edge_band_color_and_width(eb.right, dark);
        p.line_segment([inner.right_top(), inner.right_bottom()], Stroke::new(w, col));
    }

    let grain_lbl = match grain {
        GrainDirection::Length => tr("Boyuna (Uzunluk)", "Lengthwise"),
        GrainDirection::Width => tr("Enine (Genişlik)", "Crosswise"),
        GrainDirection::None => tr("Serbest", "Free"),
    };
    let hover = if eb.top <= 0.0 && eb.bottom <= 0.0 && eb.left <= 0.0 && eb.right <= 0.0 {
        if is_en() {
            format!("PVC Edge Band: None\nGrain Direction: {}", grain_lbl)
        } else {
            format!("PVC Kenar Bandı: Yok\nDesen Yönü: {}", grain_lbl)
        }
    } else if is_en() {
        format!(
            "PVC Edge Band (4 Edges)\nTop: {:.1} mm | Bottom: {:.1} mm\nLeft: {:.1} mm | Right: {:.1} mm\nGrain Direction: {}",
            eb.top, eb.bottom, eb.left, eb.right, grain_lbl
        )
    } else {
        format!(
            "PVC Kenar Bandı (4 Kenar)\nÜst: {:.1} mm | Alt: {:.1} mm\nSol: {:.1} mm | Sağ: {:.1} mm\nDesen Yönü: {}",
            eb.top, eb.bottom, eb.left, eb.right, grain_lbl
        )
    };
    resp.on_hover_text(hover);
}

fn drilling_type_label(t: DrillingType) -> &'static str {
    match t {
        DrillingType::MinifixCam => tr("Minifix Gövde", "Minifix Cam"),
        DrillingType::MinifixPin => tr("Minifix Pimi", "Minifix Pin"),
        DrillingType::Dowel => tr("Kavela", "Dowel"),
        DrillingType::ShelfPin => tr("Raf Pimi", "Shelf Pin"),
        DrillingType::HingeCup => tr("Menteşe Tası", "Hinge Cup"),
        DrillingType::HingeScrew => tr("Menteşe Vidası", "Hinge Screw"),
        DrillingType::DrawerSlide => tr("Çekmece Rayı", "Drawer Slide"),
        DrillingType::Handle => tr("Kulp Deliği", "Handle Bore"),
        DrillingType::Groove => tr("Arkalık Kanalı", "Back Groove"),
    }
}

fn trigger_workshop_pack_export(st: &mut AppState, now: f64) {
    let Some(prj) = st.active_project().cloned() else {
        st.notify(
            tr("Aktif proje bulunamadı.", "No active project found."),
            now,
        );
        return;
    };
    let Some(folder) = rfd::FileDialog::new()
        .set_title(tr(
            "Atölye Paketi Klasörü Seçin",
            "Select Workshop Pack Folder",
        ))
        .pick_folder()
    else {
        return;
    };
    let acc = st.db.accounts.iter().find(|a| a.id == prj.account_id);
    let summary = export_workshop_pack(
        &folder,
        &prj,
        acc,
        &st.bundle,
        &st.db.settings,
        &st.db.tools,
        &st.cnc_settings,
    );
    if summary.errors.is_empty() {
        let msg = if is_en() {
            format!(
                "Workshop pack exported ({} files, {} sheets, {} blueprints) -> {}",
                summary.file_count,
                summary.sheet_count,
                summary.module_drawing_count,
                summary.folder.display()
            )
        } else {
            format!(
                "Atölye paketi dışa aktarıldı ({} dosya, {} plaka, {} modül resmi) -> {}",
                summary.file_count,
                summary.sheet_count,
                summary.module_drawing_count,
                summary.folder.display()
            )
        };
        st.notify(msg, now);
    } else {
        let msg = if is_en() {
            format!(
                "Workshop pack partially exported ({} files, {} errors).",
                summary.file_count,
                summary.errors.len()
            )
        } else {
            format!(
                "Atölye paketi kısmen aktarıldı ({} dosya, {} hata).",
                summary.file_count,
                summary.errors.len()
            )
        };
        st.notify(msg, now);
    }
}

struct CutlistRowInteraction {
    hovered: Option<(String, String)>,
    clicked: Option<(String, String)>,
    goto_3d: Option<(String, String)>,
}

/// Renders a Windows Amber/Red Material Safety Gate card when `Unmapped` or `OutOfStock`
/// items exist. Returns `true` when export / production may proceed (no critical issues
/// or explicit soft-gate override checked).
fn render_material_safety_gate(
    ui: &mut egui::Ui,
    st: &mut AppState,
    gate_id: &str,
) -> bool {
    let mut unmapped_cnt = 0usize;
    let mut out_of_stock_cnt = 0usize;
    for d in &st.material_diagnostics {
        match d.status {
            MaterialStatus::Unmapped { .. } => unmapped_cnt += 1,
            MaterialStatus::OutOfStock { .. } => out_of_stock_cnt += 1,
            _ => {}
        }
    }
    if unmapped_cnt == 0 && out_of_stock_cnt == 0 {
        return true;
    }

    let mem_id = egui::Id::new(gate_id);
    let mut allow_override: bool = ui
        .ctx()
        .memory_mut(|m| *m.data.get_temp_mut_or_default::<bool>(mem_id));

    let dark = ui.visuals().dark_mode;
    let (bg, brd, title_col, body_col, btn_bg) = if dark {
        (
            Color32::from_rgb(64, 26, 26),
            Color32::from_rgb(248, 113, 113),
            Color32::from_rgb(252, 165, 165),
            Color32::from_rgb(254, 226, 226),
            Color32::from_rgb(217, 119, 6),
        )
    } else {
        (
            Color32::from_rgb(254, 242, 242),
            Color32::from_rgb(196, 43, 28),
            Color32::from_rgb(153, 27, 27),
            Color32::from_rgb(127, 29, 29),
            Color32::from_rgb(180, 83, 9),
        )
    };

    let mut summary_bits = Vec::new();
    if unmapped_cnt > 0 {
        summary_bits.push(if is_en() {
            format!("{} unmapped (not in catalog)", unmapped_cnt)
        } else {
            format!("{} eşleşmeyen (katalogda yok)", unmapped_cnt)
        });
    }
    if out_of_stock_cnt > 0 {
        summary_bits.push(if is_en() {
            format!("{} out of stock", out_of_stock_cnt)
        } else {
            format!("{} stoksuz", out_of_stock_cnt)
        });
    }

    let mut open_resolver = false;
    egui::Frame::group(ui.style())
        .fill(bg)
        .stroke(Stroke::new(1.2_f32, brd))
        .corner_radius(3.0_f32)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    let gate_hdr = if is_en() {
                        format!(
                            "! Material Safety Gate: {} SKU(s) flagged",
                            summary_bits.join(" · ")
                        )
                    } else {
                        format!(
                            "! Malzeme Güvenlik Kapısı: {} SKU tespit edildi",
                            summary_bits.join(" · ")
                        )
                    };
                    ui.colored_label(title_col, egui::RichText::new(gate_hdr).strong());
                    ui.colored_label(
                        body_col,
                        egui::RichText::new(tr(
                            "Eşleşmemiş plakaların kesimi veya sıfır stok düşümü önlenmiştir.",
                            "Cutting unmapped sheets or deducting zero-stock items is blocked by default.",
                        ))
                        .small(),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "! Malzemeleri Çözümle ->",
                                    "! Resolve Materials ->",
                                ))
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(btn_bg),
                        )
                        .clicked()
                    {
                        open_resolver = true;
                    }
                });
            });
            ui.add_space(3.0_f32);
            ui.checkbox(
                &mut allow_override,
                tr(
                    "Eksik/stoksuz malzemelere rağmen yine de devam et",
                    "Proceed anyway despite missing/out-of-stock materials",
                ),
            );
        });

    ui.ctx()
        .memory_mut(|m| m.data.insert_temp(mem_id, allow_override));

    if open_resolver {
        st.show_material_drawer = true;
        st.active_tab = AppTab::Designer;
    }

    allow_override
}

fn render_cutlist_table_rows(
    ui: &mut egui::Ui,
    grid_id: &str,
    parts: &[&CutPart],
    active_hl_mod: Option<&str>,
    active_hl_name: Option<&str>,
    out: &mut CutlistRowInteraction,
) {
    let dark = ui.visuals().dark_mode;
    let muted_col = if dark { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(90, 101, 119) };
    let band_txt_col = if dark { Color32::from_rgb(203, 213, 225) } else { Color32::from_rgb(51, 65, 85) };
    let hl_col = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) };
    egui::Grid::new(grid_id)
        .striped(true)
        .spacing([12.0_f32, 5.0_f32])
        .show(ui, |ui| {
            for h in [
                tr("Kod", "Code"),
                tr("Modül", "Module"),
                tr("Parça", "Part"),
                tr("Malzeme", "Material"),
                tr("Kal.", "Thk."),
                tr("Net (mm)", "Net (mm)"),
                tr("Kesim (mm)", "Cut (mm)"),
                tr("Adet", "Qty"),
                tr("PVC Bant (4 Kenar)", "PVC Band (4-Edge)"),
                tr("Delik", "Drills"),
                "3D",
            ] {
                ui.strong(h);
            }
            ui.end_row();

            for p in parts {
                let is_hl = active_hl_mod == Some(p.module_id.as_str())
                    && active_hl_name == Some(p.name.as_str());
                let mut row_hovered = false;
                let mut row_clicked = false;

                let code_txt = if is_hl {
                    egui::RichText::new(&p.code).monospace().strong().color(hl_col)
                } else {
                    egui::RichText::new(&p.code).monospace()
                };
                let r_code = ui.add(egui::Label::new(code_txt).sense(Sense::click()));
                row_hovered |= r_code.hovered();
                row_clicked |= r_code.clicked();

                let mod_txt = if is_hl {
                    egui::RichText::new(&p.module_name).strong().color(hl_col)
                } else {
                    egui::RichText::new(&p.module_name)
                };
                let r_mod = ui.add(egui::Label::new(mod_txt).sense(Sense::click()));
                row_hovered |= r_mod.hovered();
                row_clicked |= r_mod.clicked();

                let name_txt = if is_hl {
                    egui::RichText::new(&p.name).strong().color(hl_col)
                } else {
                    egui::RichText::new(&p.name)
                };
                let r_name = ui.add(egui::Label::new(name_txt).sense(Sense::click()));
                row_hovered |= r_name.hovered();
                row_clicked |= r_name.clicked();

                let r_mat = ui.add(egui::Label::new(&p.material_name).sense(Sense::click()));
                row_hovered |= r_mat.hovered();
                row_clicked |= r_mat.clicked();

                row_hovered |= ui.label(format!("{:.0}", p.thickness)).hovered();
                row_hovered |= ui
                    .colored_label(
                        muted_col,
                        format!("{:.1} × {:.1}", p.net_length, p.net_width),
                    )
                    .hovered();
                let r_cut = ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{:.1} × {:.1}", p.cut_length, p.cut_width))
                            .strong(),
                    )
                    .sense(Sense::click()),
                );
                row_hovered |= r_cut.hovered();
                row_clicked |= r_cut.clicked();

                row_hovered |= ui.label(format!("{}", p.quantity)).hovered();
                let h_resp = ui
                    .horizontal(|ui| {
                        draw_edge_banding_diagram(
                            ui,
                            &p.edge_banding,
                            p.grain,
                            Vec2::new(42.0_f32, 20.0_f32),
                        );
                        ui.colored_label(
                            band_txt_col,
                            egui::RichText::new(edge_band_compact_summary(&p.edge_banding)).small(),
                        );
                    })
                    .response;
                row_hovered |= h_resp.hovered();

                let groove_cnt = p
                    .ops
                    .iter()
                    .filter(|o| o.op_type == DrillingType::Groove)
                    .count();
                let drill_cnt = p.ops.len().saturating_sub(groove_cnt);
                if groove_cnt > 0 {
                    let op_txt = if is_en() {
                        format!("{}D / {}G", drill_cnt, groove_cnt)
                    } else {
                        format!("{}D / {}K", drill_cnt, groove_cnt)
                    };
                    row_hovered |= ui.label(op_txt).hovered();
                } else {
                    row_hovered |= ui.label(format!("{}", drill_cnt)).hovered();
                }

                let btn_3d = ui
                    .small_button("3D")
                    .on_hover_text(tr(
                        "Bu parçanın dolabını 3D sahnede seç ve vurgula",
                        "Select and highlight this part's cabinet in 3D",
                    ));
                row_hovered |= btn_3d.hovered();
                if btn_3d.clicked() && !p.module_id.is_empty() {
                    out.goto_3d = Some((p.module_id.clone(), p.name.clone()));
                }

                if row_hovered && !p.module_id.is_empty() {
                    out.hovered = Some((p.module_id.clone(), p.name.clone()));
                }
                if row_clicked && !p.module_id.is_empty() {
                    out.clicked = Some((p.module_id.clone(), p.name.clone()));
                }

                ui.end_row();
            }
        });
}

pub fn render_manufacturing(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    st.ensure_bundle();
    let export_allowed = render_material_safety_gate(ui, st, "mfg_export_safety_gate");
    if !export_allowed {
        ui.add_space(4.0_f32);
    }
    let mut workshop_pack_clicked = false;
    let mut stone_dxf_clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.heading(tr(
            "İmalat, Nesting & CNC CAM",
            "Manufacturing, Nesting & CNC CAM",
        ));
        ui.separator();
        ui.selectable_value(
            &mut st.mfg_subtab,
            0,
            tr("Plaka Yerleşimi", "Sheet Nesting"),
        );
        ui.selectable_value(&mut st.mfg_subtab, 1, tr("Kesim Listesi", "Cutlist"));
        ui.selectable_value(
            &mut st.mfg_subtab,
            2,
            tr("CNC DXF / G-Kodu", "CNC DXF / G-Code"),
        );
        ui.selectable_value(
            &mut st.mfg_subtab,
            3,
            tr("Modül İmalat Resimleri", "Module Blueprints"),
        );
        ui.separator();
        let prev_mode = st.nesting_mode;
        ui.selectable_value(&mut st.nesting_mode, NestingMode::MaxRects, "MaxRects");
        ui.selectable_value(
            &mut st.nesting_mode,
            NestingMode::Guillotine,
            tr("Giyotin", "Guillotine"),
        );
        if st.nesting_mode != prev_mode {
            st.mark_dirty();
            st.ensure_bundle();
            st.notify(
                tr("Nesting yeniden hesaplandı.", "Nesting recalculated."),
                now,
            );
        }
        let room_cnt = st.active_project().map(|p| p.rooms.len()).unwrap_or(0);
        if room_cnt > 1 {
            ui.separator();
            let prev_scope = st.bom_all_rooms;
            ui.selectable_value(&mut st.bom_all_rooms, false, tr("Aktif Oda", "Active Room"));
            let all_lbl = if is_en() {
                format!("All Rooms ({})", room_cnt)
            } else {
                format!("Tüm Odalar ({})", room_cnt)
            };
            ui.selectable_value(&mut st.bom_all_rooms, true, all_lbl);
            if st.bom_all_rooms != prev_scope {
                st.mark_dirty();
                st.ensure_bundle();
            }
        }
        ui.separator();
        let dark = ui.visuals().dark_mode;
        let pack_btn_bg = if dark { Color32::from_rgb(0, 120, 215) } else { Color32::from_rgb(0, 103, 192) };
        let tip = if export_allowed {
            tr(
                "Kesim Listesi CSV, Teklif HTML, Etiketler HTML, Modül İmalat Resimleri ve tüm plakaların DXF + G-Kodu (.nc) dosyalarını tek klasöre aktarır.",
                "Exports Cutlist CSV, Quote HTML, Labels HTML, Module Blueprints, and all sheet DXF + G-Code (.nc) files into one folder.",
            )
        } else {
            tr(
                "Eşleşmeyen veya stoksuz malzemeler var. Önce malzemeleri çözümleyin ya da yukarıdaki onay kutusunu işaretleyin.",
                "Unmapped or out-of-stock materials detected. Resolve them first or check the override box above.",
            )
        };
        if ui
            .add_enabled(
                export_allowed,
                egui::Button::new(
                    egui::RichText::new(tr(
                        "Atölye Paketi Dışa Aktar",
                        "Export Workshop Pack",
                    ))
                    .strong()
                    .color(Color32::WHITE),
                )
                .fill(pack_btn_bg),
            )
            .on_hover_text(tip)
            .on_disabled_hover_text(tip)
            .clicked()
        {
            workshop_pack_clicked = true;
        }
        if ui
            .button(tr("Tezgah Mermerci DXF", "Countertop Stone DXF"))
            .on_hover_text(tr(
                "Evye/ocak kesimleri ve Ø35 batarya deliğiyle taş/mermer tezgah imalat DXF'i kaydet",
                "Export stone/quartz countertop fabricator DXF with sink/hob cutouts & Ø35mm faucet bore",
            ))
            .clicked()
        {
            stone_dxf_clicked = true;
        }
    });
    if workshop_pack_clicked {
        trigger_workshop_pack_export(st, now);
    }
    if stone_dxf_clicked {
        if let Some(prj) = st.active_project().cloned() {
            let def_name = format!(
                "{}_{}.dxf",
                prj.code.to_lowercase(),
                tr("tezgah_mermerci", "countertop_stone")
            );
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("AutoCAD DXF", &["dxf"])
                .save_file()
            {
                let dxf = export_countertop_fabricator_dxf(&prj.design);
                let ok = std::fs::write(&path, dxf).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "Tezgah mermerci DXF kaydedildi.",
                            "Countertop stone fabricator DXF saved.",
                        )
                    } else {
                        tr("Tezgah DXF yazılamadı.", "Failed to write countertop DXF.")
                    },
                    now,
                );
            }
        }
    }
    ui.separator();

    if st.bundle.nesting.sheets.is_empty() && st.mfg_subtab != 1 && st.mfg_subtab != 3 {
        ui.label(tr("Yerleşecek parça bulunamadı.", "No parts found to nest."));
        return;
    }
    if !st.bundle.nesting.sheets.is_empty()
        && st.selected_sheet_idx >= st.bundle.nesting.sheets.len()
    {
        st.selected_sheet_idx = 0;
    }

    match st.mfg_subtab {
        0 => render_nesting_subtab(ui, st, now),
        1 => render_cutlist_subtab(ui, st, now),
        2 => render_cnc_subtab(ui, st, now),
        _ => render_module_drawings_subtab(ui, st, now),
    }
}

fn render_nesting_subtab(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    let inspect_id = egui::Id::new("mfg_nesting_inspect_state");
    let mut inspect: NestingInspectState = ui
        .ctx()
        .data_mut(|d| d.get_temp::<NestingInspectState>(inspect_id).unwrap_or_default());

    if inspect.sheet_idx != st.selected_sheet_idx {
        inspect.sheet_idx = st.selected_sheet_idx;
        inspect.selected_part_idx = None;
    }

    // Global metrics bar + Offcut Stock toggle/harvest + Labels buttons
    let mut offcut_toggle_changed = false;
    let mut save_offcuts_clicked = false;
    let harvested_cnt = st.bundle.nesting.harvested_offcuts.len();
    let avail_stock_offcuts = st.db.offcuts.iter().filter(|o| !o.used).count();
    ui.horizontal_wrapped(|ui| {
        let global_stats = if is_en() {
            format!(
                "Total Sheets: {} | Avg. Yield: {:.1}% | Avg. Waste: {:.1}% | Unplaced: {}",
                st.bundle.nesting.sheets.len(),
                st.bundle.nesting.avg_utilization_pct,
                st.bundle.nesting.avg_waste_pct,
                st.bundle.nesting.unplaced_count
            )
        } else {
            format!(
                "Toplam Plaka: {} | Ort. Verim: %{:.1} | Ort. Fire: %{:.1} | Yerleşmeyen: {}",
                st.bundle.nesting.sheets.len(),
                st.bundle.nesting.avg_utilization_pct,
                st.bundle.nesting.avg_waste_pct,
                st.bundle.nesting.unplaced_count
            )
        };
        ui.label(global_stats);
        ui.separator();
        let offcut_chk_lbl = if is_en() {
            format!("Use Offcut Stock First ({})", avail_stock_offcuts)
        } else {
            format!("Önce Fire Stoğunu Kullan ({})", avail_stock_offcuts)
        };
        if ui
            .checkbox(&mut st.use_offcuts_in_nesting, offcut_chk_lbl)
            .changed()
        {
            offcut_toggle_changed = true;
        }
        ui.separator();
        let harv_lbl = if is_en() {
            format!("Save Offcuts to Stock ({} >= 400×600mm)", harvested_cnt)
        } else {
            format!("Fireleri Stoğa Kaydet ({} adet >= 400×600mm)", harvested_cnt)
        };
        if ui
            .add_enabled(harvested_cnt > 0, egui::Button::new(harv_lbl))
            .clicked()
        {
            save_offcuts_clicked = true;
        }
        ui.separator();
        if ui.button(tr("Etiket PDF", "Labels PDF")).clicked() {
            if let (Some(prj), Some(path)) = (
                st.active_project(),
                rfd::FileDialog::new()
                    .set_file_name(tr("etiketler.pdf", "part_labels.pdf"))
                    .add_filter("PDF", &["pdf"])
                    .save_file(),
            ) {
                let html = build_labels_html(prj, &st.bundle.parts);
                let ok = export_html_to_pdf(&html, &path);
                st.notify(
                    if ok {
                        tr("Etiket PDF kaydedildi.", "Part labels PDF saved.")
                    } else {
                        tr(
                            "PDF oluşturulamadı (Edge kontrol edin).",
                            "Failed to generate PDF (check Edge).",
                        )
                    },
                    now,
                );
            }
        }
    });
    if offcut_toggle_changed {
        st.recompute_all();
        st.notify(
            tr(
                "Fire stoğu tercihiyle yerleşim güncellendi.",
                "Nesting updated with offcut stock preference.",
            ),
            now,
        );
    }
    if save_offcuts_clicked {
        let proj_code = st
            .active_project()
            .map(|p| p.code.clone())
            .unwrap_or_else(|| "PRJ".to_string());
        let items = st.bundle.nesting.collect_offcut_items(&proj_code);
        let cnt = items.len();
        for it in &items {
            st.db.upsert_offcut(it);
        }
        let msg = if is_en() {
            format!("Saved {} usable offcut(s) to inventory.", cnt)
        } else {
            format!("{} adet kullanılabilir fire parça stoğa kaydedildi.", cnt)
        };
        st.notify(msg, now);
    }

    // Multi-Project Batch Nesting collapsible summary across all DB projects
    egui::CollapsingHeader::new(
        egui::RichText::new(format!(
            "{} ({} {})",
            tr("Çoklu Proje Toplu Nesting", "Multi-Project Batch Nesting"),
            st.db.projects.len(),
            tr("proje", "projects")
        ))
        .strong(),
    )
    .id_salt("mfg_batch_nesting_hdr")
    .default_open(false)
    .show(ui, |ui| {
        let proj_refs: Vec<&ProjectRecord> = st.db.projects.iter().collect();
        let avail_offcuts: Vec<OffcutItem> = if st.use_offcuts_in_nesting {
            st.db.offcuts.iter().filter(|o| !o.used).cloned().collect()
        } else {
            Vec::new()
        };
        let (summary, batch_res) = run_batch_nesting(
            &proj_refs,
            &st.db.materials,
            &st.db.hardware,
            st.db.settings.default_saw_kerf,
            st.db.settings.default_trim_margin,
            st.nesting_mode,
            &avail_offcuts,
        );
        let dark = ui.visuals().dark_mode;
        let saved_col = if summary.sheets_saved > 0 {
            if dark {
                Color32::from_rgb(52, 211, 153)
            } else {
                Color32::from_rgb(16, 124, 16)
            }
        } else {
            ui.visuals().text_color()
        };
        let bg = if dark {
            Color32::from_rgb(36, 40, 48)
        } else {
            Color32::from_rgb(248, 250, 252)
        };
        let brd = if dark {
            Color32::from_rgb(63, 70, 82)
        } else {
            Color32::from_rgb(203, 213, 225)
        };
        egui::Frame::group(ui.style())
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, brd))
            .corner_radius(3.0_f32)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if is_en() {
                        format!(
                            "Projects: {} | Total Parts: {} | Individual Sheets: {} | Batched Sheets: {}",
                            summary.project_count,
                            summary.total_parts,
                            summary.individual_sheets_total,
                            summary.batched_sheets_total
                        )
                    } else {
                        format!(
                            "Proje: {} | Toplam Parça: {} | Tekil Plaka: {} | Toplu Plaka: {}",
                            summary.project_count,
                            summary.total_parts,
                            summary.individual_sheets_total,
                            summary.batched_sheets_total
                        )
                    });
                    ui.separator();
                    ui.colored_label(
                        saved_col,
                        egui::RichText::new(if is_en() {
                            format!(
                                "Sheets Saved: {} | Combined Yield: {:.1}% (Waste {:.1}%)",
                                summary.sheets_saved,
                                summary.avg_utilization_pct,
                                batch_res.avg_waste_pct
                            )
                        } else {
                            format!(
                                "Tasarruf: {} Plaka | Birleşik Verim: %{:.1} (Fire %{:.1})",
                                summary.sheets_saved,
                                summary.avg_utilization_pct,
                                batch_res.avg_waste_pct
                            )
                        })
                        .strong(),
                    );
                });
            });
    });

    if st.bundle.nesting.sheets.is_empty() {
        return;
    }
    if st.selected_sheet_idx >= st.bundle.nesting.sheets.len() {
        st.selected_sheet_idx = 0;
    }

    // Sheet selector pills
    ui.horizontal_wrapped(|ui| {
        for (i, sh) in st.bundle.nesting.sheets.iter().enumerate() {
            let off_tag = if sh.is_offcut_sheet {
                tr("[FİRE] ", "[OFFCUT] ")
            } else {
                ""
            };
            let lbl = if is_en() {
                format!(
                    "{}#{} {} ({:.0}mm · {:.0}%)",
                    off_tag, sh.sheet_index, sh.material_name, sh.thickness, sh.utilization_pct
                )
            } else {
                format!(
                    "{}#{} {} ({:.0}mm · %{:.0})",
                    off_tag, sh.sheet_index, sh.material_name, sh.thickness, sh.utilization_pct
                )
            };
            if ui
                .selectable_value(&mut st.selected_sheet_idx, i, lbl)
                .clicked()
            {
                inspect.sheet_idx = i;
                inspect.selected_part_idx = None;
            }
        }
    });

    let sh = &st.bundle.nesting.sheets[st.selected_sheet_idx];
    if let Some(sel_i) = inspect.selected_part_idx {
        if sel_i >= sh.placements.len() {
            inspect.selected_part_idx = None;
        }
    }

    // Active sheet live utilization & waste metrics strip
    let dark = ui.visuals().dark_mode;
    let total_area_m2 = (sh.sheet_width * sh.sheet_height) / 1_000_000.0_f32;
    let used_area_m2 = sh.used_area_mm2 / 1_000_000.0_f32;
    let waste_area_m2 = (total_area_m2 - used_area_m2).max(0.0_f32);
    let util_col = if sh.utilization_pct >= 75.0 {
        if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) }
    } else if sh.utilization_pct >= 55.0 {
        if dark { Color32::from_rgb(251, 191, 36) } else { Color32::from_rgb(180, 83, 9) }
    } else if dark {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(196, 43, 28)
    };
    let card_bg = if dark { Color32::from_rgb(36, 39, 46) } else { Color32::WHITE };
    let card_brd = if dark { Color32::from_rgb(63, 70, 82) } else { Color32::from_rgb(200, 205, 213) };
    let muted_col = if dark { Color32::from_rgb(154, 165, 180) } else { Color32::from_rgb(90, 101, 119) };
    let waste_col = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
    let bar_track = if dark { Color32::from_rgb(56, 62, 74) } else { Color32::from_rgb(226, 232, 240) };

    egui::Frame::group(ui.style())
        .fill(card_bg)
        .stroke(Stroke::new(1.0_f32, card_brd))
        .corner_radius(3.0_f32)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "{} #{} — {} ({:.0}×{:.0}×{:.0} mm)",
                    tr("Plaka", "Sheet"),
                    sh.sheet_index,
                    sh.material_name,
                    sh.sheet_width,
                    sh.sheet_height,
                    sh.thickness
                ));
                ui.separator();
                let yield_lbl = if is_en() {
                    format!("Yield: {:.1}% ({:.2} m²)", sh.utilization_pct, used_area_m2)
                } else {
                    format!("Verim: %{:.1} ({:.2} m²)", sh.utilization_pct, used_area_m2)
                };
                ui.colored_label(util_col, egui::RichText::new(yield_lbl).strong());
                ui.separator();
                let waste_lbl = if is_en() {
                    format!("Waste: {:.1}% ({:.2} m²)", sh.waste_pct, waste_area_m2)
                } else {
                    format!("Fire: %{:.1} ({:.2} m²)", sh.waste_pct, waste_area_m2)
                };
                ui.colored_label(waste_col, waste_lbl);
                ui.separator();
                let meta_lbl = if is_en() {
                    format!(
                        "Parts: {} | Kerf: {:.1}mm | Trim: {:.0}mm",
                        sh.placements.len(),
                        sh.kerf,
                        sh.trim_margin
                    )
                } else {
                    format!(
                        "Parça: {} | Bıçak: {:.1}mm | Kenar Payı: {:.0}mm",
                        sh.placements.len(),
                        sh.kerf,
                        sh.trim_margin
                    )
                };
                ui.colored_label(muted_col, meta_lbl);
                ui.separator();
                // Compact inline utilization bar
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(120.0_f32, 12.0_f32), Sense::hover());
                let bp = ui.painter_at(bar_rect);
                bp.rect_filled(bar_rect, 2.0_f32, bar_track);
                let frac = (sh.utilization_pct / 100.0_f32).clamp(0.0_f32, 1.0_f32);
                let fill_rect = Rect::from_min_size(
                    bar_rect.min,
                    Vec2::new(bar_rect.width() * frac, bar_rect.height()),
                );
                bp.rect_filled(fill_rect, 2.0_f32, util_col);
            });
        });

    ui.add_space(3.0_f32);

    // Crisp visual legend bar explaining nesting symbols & CNC markers
    let legend_bg = if dark {
        Color32::from_rgb(28, 32, 40)
    } else {
        Color32::from_rgb(245, 247, 250)
    };
    let legend_rot_col = if dark {
        Color32::from_rgb(96, 165, 250)
    } else {
        Color32::from_rgb(0, 103, 192)
    };
    let legend_groove_col = if dark {
        Color32::from_rgb(52, 211, 153)
    } else {
        Color32::from_rgb(16, 124, 16)
    };
    let legend_drill_col = if dark {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(220, 38, 38)
    };
    let legend_hinge_col = if dark {
        Color32::from_rgb(251, 146, 60)
    } else {
        Color32::from_rgb(217, 119, 6)
    };
    egui::Frame::group(ui.style())
        .fill(legend_bg)
        .stroke(Stroke::new(0.8_f32, card_brd))
        .corner_radius(3.0_f32)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    legend_rot_col,
                    egui::RichText::new("R90°").strong().small(),
                );
                ui.colored_label(
                    muted_col,
                    egui::RichText::new(tr(
                        ": Plakada verim için 90° döndürülmüş parça (suyolu serbest)",
                        ": Rotated 90° on sheet for optimal yield (free grain)",
                    ))
                    .small(),
                );
                ui.separator();
                ui.colored_label(
                    legend_groove_col,
                    egui::RichText::new("——").strong().small(),
                );
                ui.colored_label(
                    muted_col,
                    egui::RichText::new(tr(
                        "Yeşil çizgi: Arkalık kanalı (CNC)",
                        "Green line: Back panel groove (CNC)",
                    ))
                    .small(),
                );
                ui.separator();
                ui.colored_label(legend_drill_col, egui::RichText::new("•").strong());
                ui.colored_label(legend_hinge_col, egui::RichText::new("•").strong());
                ui.colored_label(
                    muted_col,
                    egui::RichText::new(tr(
                        "Kırmızı/Turuncu nokta: Minifix / Menteşe / Raf pimi deliği",
                        "Red/Orange dot: Minifix / Hinge / Shelf pin bore",
                    ))
                    .small(),
                );
            });
        });

    ui.add_space(4.0_f32);

    // Collapsible Panel-Saw Cut Sequence (Ebatlama Kesim Sırası)
    if !sh.cut_sequence.is_empty() {
        let seq_hdr = if is_en() {
            format!(
                "Panel-Saw Cut Sequence ({} steps · {} usable offcut(s))",
                sh.cut_sequence.len(),
                sh.usable_offcuts.len()
            )
        } else {
            format!(
                "Ebatlama Kesim Sırası ({} adım · {} adet kullanılabilir fire)",
                sh.cut_sequence.len(),
                sh.usable_offcuts.len()
            )
        };
        egui::CollapsingHeader::new(egui::RichText::new(seq_hdr).strong().small())
            .id_salt(("panel_saw_seq", sh.sheet_index))
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("panel_saw_seq_scroll")
                    .max_height(110.0_f32)
                    .show(ui, |ui| {
                        for step in &sh.cut_sequence {
                            ui.small(step);
                        }
                    });
            });
        ui.add_space(2.0_f32);
    }

    let total_w = ui.available_width().max(320.0_f32);
    let total_h = (ui.available_height() - 8.0_f32).max(260.0_f32);
    let inspector_w = if total_w >= 760.0 { 290.0_f32 } else { 220.0_f32 };
    let canvas_w = (total_w - inspector_w - 14.0_f32).max(260.0_f32);

    ui.horizontal_top(|ui| {
        // Left: Interactive Sheet Map
        let (rect, resp) =
            ui.allocate_exact_size(Vec2::new(canvas_w, total_h), Sense::click());
        let painter = ui.painter_at(rect);
        let canvas_bg = if dark { Color32::from_rgb(18, 22, 30) } else { Color32::from_rgb(250, 251, 253) };
        let sheet_bg = if dark { Color32::from_rgb(34, 43, 58) } else { Color32::from_rgb(235, 240, 246) };
        let sheet_brd = if dark { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(71, 85, 105) };
        let dim_col = if dark { Color32::from_rgb(168, 180, 198) } else { Color32::from_rgb(30, 41, 59) };
        painter.rect_filled(rect, 3.0_f32, canvas_bg);
        painter.rect_stroke(rect, 3.0_f32, Stroke::new(1.0_f32, card_brd), StrokeKind::Inside);

        let sc = ((rect.width() - 56.0_f32) / sh.sheet_width.max(1.0_f32))
            .min((rect.height() - 48.0_f32) / sh.sheet_height.max(1.0_f32));
        let ox = rect.center().x - sh.sheet_width * 0.5_f32 * sc;
        let oy = rect.center().y - sh.sheet_height * 0.5_f32 * sc;
        let srect = Rect::from_min_size(
            Pos2::new(ox, oy),
            Vec2::new(sh.sheet_width * sc, sh.sheet_height * sc),
        );
        painter.rect_filled(srect, 1.0_f32, sheet_bg);
        painter.rect_stroke(
            srect,
            1.0_f32,
            Stroke::new(1.5_f32, sheet_brd),
            StrokeKind::Outside,
        );

        // Trim margin inner boundary
        if sh.trim_margin > 0.0 {
            let tm = sh.trim_margin * sc;
            let trect = srect.shrink(tm);
            if trect.width() > 4.0 && trect.height() > 4.0 {
                let trim_col = if dark {
                    Color32::from_rgba_unmultiplied(148, 163, 184, 70)
                } else {
                    Color32::from_rgba_unmultiplied(100, 116, 139, 110)
                };
                painter.rect_stroke(
                    trect,
                    0.0_f32,
                    Stroke::new(0.8_f32, trim_col),
                    StrokeKind::Inside,
                );
            }
        }

        // Sheet outer dimension annotations
        painter.text(
            Pos2::new(srect.center().x, srect.top() - 10.0_f32),
            Align2::CENTER_CENTER,
            format!("{:.0} mm", sh.sheet_width),
            FontId::proportional(10.0_f32),
            dim_col,
        );
        painter.text(
            Pos2::new(srect.left() - 6.0_f32, srect.center().y),
            Align2::RIGHT_CENTER,
            format!("{:.0}", sh.sheet_height),
            FontId::proportional(10.0_f32),
            dim_col,
        );

        let hover_pos = resp.hover_pos();
        let click_pos = if resp.clicked() {
            resp.interact_pointer_pos()
        } else {
            None
        };
        let mut clicked_hit: Option<usize> = None;
        let mut hovered_hit: Option<usize> = None;

        // Usable harvested offcut remnants overlay (>= 400x600mm)
        let offcut_fill = if dark {
            Color32::from_rgba_unmultiplied(16, 185, 129, 36)
        } else {
            Color32::from_rgba_unmultiplied(16, 185, 129, 45)
        };
        let offcut_brd = if dark {
            Color32::from_rgb(52, 211, 153)
        } else {
            Color32::from_rgb(5, 150, 105)
        };
        for oc in &sh.usable_offcuts {
            let or = Rect::from_min_size(
                Pos2::new(ox + oc.x * sc, oy + oc.y * sc),
                Vec2::new(oc.length_mm * sc, oc.width_mm * sc),
            );
            painter.rect_filled(or, 1.0_f32, offcut_fill);
            painter.rect_stroke(or, 1.0_f32, Stroke::new(1.0_f32, offcut_brd), StrokeKind::Inside);
            if or.width() > 48.0 && or.height() > 22.0 {
                painter.text(
                    or.center(),
                    Align2::CENTER_CENTER,
                    format!(
                        "{}\n{:.0}×{:.0}",
                        tr("FİRE", "OFFCUT"),
                        oc.length_mm,
                        oc.width_mm
                    ),
                    FontId::proportional(8.8_f32),
                    offcut_brd,
                );
            }
        }

        for (idx, p) in sh.placements.iter().enumerate() {
            let pr = Rect::from_min_size(
                Pos2::new(ox + p.x * sc, oy + p.y * sc),
                Vec2::new(p.width * sc, p.height * sc),
            );
            if let Some(cp) = click_pos {
                if pr.contains(cp) {
                    clicked_hit = Some(idx);
                }
            }
            let is_selected = inspect.selected_part_idx == Some(idx);
            let is_hovered = hover_pos.map(|hp| pr.contains(hp)).unwrap_or(false);
            if is_hovered {
                hovered_hit = Some(idx);
            }

            let (fill, stroke, txt_col) = if dark {
                if is_selected {
                    (
                        Color32::from_rgba_unmultiplied(251, 191, 36, 225),
                        Stroke::new(2.2_f32, Color32::from_rgb(56, 189, 248)),
                        Color32::from_rgb(15, 23, 42),
                    )
                } else if is_hovered {
                    (
                        Color32::from_rgba_unmultiplied(245, 158, 11, 195),
                        Stroke::new(1.5_f32, Color32::from_rgb(254, 243, 199)),
                        Color32::from_rgb(15, 23, 42),
                    )
                } else {
                    (
                        Color32::from_rgba_unmultiplied(245, 158, 11, 145),
                        Stroke::new(1.0_f32, Color32::from_rgb(15, 23, 42)),
                        Color32::from_rgb(15, 23, 42),
                    )
                }
            } else if is_selected {
                (
                    Color32::from_rgba_unmultiplied(0, 103, 192, 200),
                    Stroke::new(2.0_f32, Color32::from_rgb(0, 68, 130)),
                    Color32::WHITE,
                )
            } else if is_hovered {
                (
                    Color32::from_rgba_unmultiplied(217, 155, 50, 210),
                    Stroke::new(1.5_f32, Color32::from_rgb(0, 103, 192)),
                    Color32::from_rgb(15, 23, 42),
                )
            } else {
                (
                    Color32::from_rgba_unmultiplied(232, 186, 98, 185),
                    Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
                    Color32::from_rgb(15, 23, 42),
                )
            };

            painter.rect_filled(pr, 1.0_f32, fill);
            painter.rect_stroke(pr, 1.0_f32, stroke, StrokeKind::Inside);

            // Real contour polygon outline if non-rectangular (L-corner, sloped, custom)
            if p.contour.len() >= 3 {
                let pts: Vec<Pos2> = p
                    .contour
                    .iter()
                    .map(|pt| {
                        let (wx, wy) = if p.rotated {
                            (p.x + pt.y, p.y + pt.x)
                        } else {
                            (p.x + pt.x, p.y + pt.y)
                        };
                        Pos2::new(ox + wx * sc, oy + wy * sc)
                    })
                    .collect();
                painter.add(egui::Shape::closed_line(
                    pts,
                    Stroke::new(1.4_f32, Color32::from_rgb(15, 23, 42)),
                ));
            }

            // Drills & grooves
            for op in &p.ops {
                let (dx, dy) = if p.rotated {
                    (p.x + op.y, p.y + op.x)
                } else {
                    (p.x + op.x, p.y + op.y)
                };
                if op.op_type == DrillingType::Groove {
                    let (dx2, dy2) = if p.rotated {
                        (p.x + op.y2, p.y + op.x2)
                    } else {
                        (p.x + op.x2, p.y + op.y2)
                    };
                    painter.line_segment(
                        [
                            Pos2::new(ox + dx * sc, oy + dy * sc),
                            Pos2::new(ox + dx2 * sc, oy + dy2 * sc),
                        ],
                        Stroke::new(2.0_f32, Color32::from_rgb(16, 124, 16)),
                    );
                } else if op.diameter > 0.0 {
                    let dot_col = match op.op_type {
                        DrillingType::HingeCup | DrillingType::HingeScrew | DrillingType::Handle => {
                            Color32::from_rgb(234, 88, 12)
                        }
                        _ => Color32::from_rgb(220, 38, 38),
                    };
                    painter.circle_filled(
                        Pos2::new(ox + dx * sc, oy + dy * sc),
                        (op.diameter * 0.5_f32 * sc).max(1.8_f32),
                        dot_col,
                    );
                }
            }

            if pr.width() > 38.0 && pr.height() > 22.0 {
                let rot_mark = if p.rotated {
                    if pr.width() > 58.0 { " R90°" } else { " 90°" }
                } else {
                    ""
                };
                painter.text(
                    pr.center(),
                    Align2::CENTER_CENTER,
                    format!("{}{}\n{:.0}×{:.0}", p.part_code, rot_mark, p.width, p.height),
                    FontId::proportional(9.5_f32),
                    txt_col,
                );
            }
        }

        if let Some(h_idx) = hovered_hit {
            if let Some(hp) = sh.placements.get(h_idx) {
                let groove_n = hp
                    .ops
                    .iter()
                    .filter(|o| o.op_type == DrillingType::Groove)
                    .count();
                let drill_n = hp.ops.len().saturating_sub(groove_n);
                let orient_line = if hp.rotated {
                    tr(
                        "Yerleşim: 90° döndürüldü (fireyi azaltmak için)",
                        "Orientation: Rotated 90° (for lower waste)",
                    )
                } else {
                    tr("Yerleşim: Normal (0°)", "Orientation: Normal (0°)")
                };
                let cnc_line = if hp.ops.is_empty() {
                    tr("CNC: Delik/kanal yok", "CNC: No drills/grooves").to_string()
                } else if is_en() {
                    format!("CNC: {} drills, {} grooves", drill_n, groove_n)
                } else {
                    format!("CNC: {} delik, {} kanal", drill_n, groove_n)
                };
                let tip = if is_en() {
                    format!(
                        "{} — {}\nSize: {:.1} × {:.1} mm (Thk. {:.0} mm)\n{}\nPosition: X {:.0}, Y {:.0} mm\n{}",
                        hp.part_code,
                        hp.part_name,
                        hp.width,
                        hp.height,
                        hp.thickness,
                        orient_line,
                        hp.x,
                        hp.y,
                        cnc_line
                    )
                } else {
                    format!(
                        "{} — {}\nÖlçü: {:.1} × {:.1} mm (Kal. {:.0} mm)\n{}\nKonum: X {:.0}, Y {:.0} mm\n{}",
                        hp.part_code,
                        hp.part_name,
                        hp.width,
                        hp.height,
                        hp.thickness,
                        orient_line,
                        hp.x,
                        hp.y,
                        cnc_line
                    )
                };
                resp.clone().on_hover_text_at_pointer(tip);
            }
        }

        if resp.clicked() {
            inspect.selected_part_idx = clicked_hit;
        }

        // Right: Inline Part Inspector Panel
        let accent_col = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) };
        let groove_col = if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) };
        let drill_col = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
        ui.vertical(|ui| {
            ui.set_width(inspector_w);
            ui.set_min_height(total_h);
            egui::Frame::group(ui.style())
                .fill(card_bg)
                .stroke(Stroke::new(1.0_f32, card_brd))
                .corner_radius(3.0_f32)
                .show(ui, |ui| {
                    ui.set_min_height((total_h - 14.0_f32).max(200.0_f32));
                    if let Some(sel_i) = inspect.selected_part_idx {
                        if let Some(placed) = sh.placements.get(sel_i) {
                            let base_code = placed
                                .part_code
                                .split('#')
                                .next()
                                .unwrap_or(placed.part_code.as_str());
                            let cut_info = st
                                .bundle
                                .parts
                                .iter()
                                .find(|cp| cp.code == placed.part_code || cp.code == base_code);
                            ui.horizontal(|ui| {
                                ui.colored_label(
                                    accent_col,
                                    egui::RichText::new(format!("[{}]", placed.part_code))
                                        .strong(),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("x").clicked() {
                                            inspect.selected_part_idx = None;
                                        }
                                    },
                                );
                            });
                            ui.strong(&placed.part_name);
                            if let Some(cp) = cut_info {
                                ui.colored_label(
                                    muted_col,
                                    format!("{} · {}", cp.module_name, cp.material_name),
                                );
                            }
                            ui.separator();

                            egui::Grid::new("nesting_part_inspect_grid")
                                .num_columns(2)
                                .spacing([8.0_f32, 4.0_f32])
                                .show(ui, |ui| {
                                    ui.label(tr("Yerleşim:", "Placement:"));
                                    ui.strong(format!(
                                        "{:.1} × {:.1} mm{}",
                                        placed.width,
                                        placed.height,
                                        if placed.rotated {
                                            tr(" (R90° döndürüldü)", " (R90° rotated)")
                                        } else {
                                            " (0°)"
                                        }
                                    ))
                                    .on_hover_text(if placed.rotated {
                                        tr(
                                            "Yerleşim: 90° döndürüldü (fireyi azaltmak için)",
                                            "Orientation: Rotated 90° (for lower waste)",
                                        )
                                    } else {
                                        tr("Yerleşim: Normal (0°)", "Orientation: Normal (0°)")
                                    });
                                    ui.end_row();

                                    ui.label(tr("Konum (X, Y):", "Position (X, Y):"));
                                    ui.monospace(format!("{:.1}, {:.1} mm", placed.x, placed.y));
                                    ui.end_row();

                                    ui.label(tr("Kalınlık:", "Thickness:"));
                                    ui.label(format!("{:.0} mm", placed.thickness));
                                    ui.end_row();

                                    if let Some(cp) = cut_info {
                                        ui.label(tr("Net Ölçü:", "Net Size:"));
                                        ui.label(format!(
                                            "{:.1} × {:.1} mm",
                                            cp.net_length, cp.net_width
                                        ));
                                        ui.end_row();

                                        ui.label(tr("Kesim Ölçü:", "Cut Size:"));
                                        ui.label(format!(
                                            "{:.1} × {:.1} mm",
                                            cp.cut_length, cp.cut_width
                                        ));
                                        ui.end_row();
                                    }
                                });

                            ui.separator();
                            ui.strong(tr("PVC Kenar Bandı (4 Kenar)", "PVC Edge Band (4 Edges)"));
                            if let Some(cp) = cut_info {
                                let eb = &cp.edge_banding;
                                ui.horizontal(|ui| {
                                    draw_edge_banding_diagram(
                                        ui,
                                        eb,
                                        cp.grain,
                                        Vec2::new(66.0_f32, 34.0_f32),
                                    );
                                    ui.vertical(|ui| {
                                        ui.small(if is_en() {
                                            format!(
                                                "Top: {:.1}mm  Btm: {:.1}mm",
                                                eb.top, eb.bottom
                                            )
                                        } else {
                                            format!(
                                                "Üst: {:.1}mm  Alt: {:.1}mm",
                                                eb.top, eb.bottom
                                            )
                                        });
                                        ui.small(if is_en() {
                                            format!(
                                                "Left: {:.1}mm  Right: {:.1}mm",
                                                eb.left, eb.right
                                            )
                                        } else {
                                            format!(
                                                "Sol: {:.1}mm  Sağ: {:.1}mm",
                                                eb.left, eb.right
                                            )
                                        });
                                    });
                                });
                            } else {
                                ui.colored_label(
                                    muted_col,
                                    tr(
                                        "Kenar bandı bilgisi bulunamadı.",
                                        "Edge banding info not available.",
                                    ),
                                );
                            }

                            ui.separator();
                            let groove_n = placed
                                .ops
                                .iter()
                                .filter(|o| o.op_type == DrillingType::Groove)
                                .count();
                            let drill_n = placed.ops.len().saturating_sub(groove_n);
                            ui.strong(if is_en() {
                                format!("CNC Operations ({} drills, {} grooves)", drill_n, groove_n)
                            } else {
                                format!("CNC İşlemleri ({} delik, {} kanal)", drill_n, groove_n)
                            });
                            if placed.ops.is_empty() {
                                ui.colored_label(
                                    muted_col,
                                    tr(
                                        "Delik veya kanal işlemi yok.",
                                        "No drill or groove operations.",
                                    ),
                                );
                            } else {
                                egui::ScrollArea::vertical()
                                    .id_salt("nesting_ops_scroll")
                                    .max_height((total_h - 275.0_f32).max(90.0_f32))
                                    .show(ui, |ui| {
                                        for op in &placed.ops {
                                            if op.op_type == DrillingType::Groove {
                                                ui.colored_label(
                                                    groove_col,
                                                    format!(
                                                        "— {} ({:.0},{:.0})→({:.0},{:.0}) W{:.0} Z{:.0}",
                                                        drilling_type_label(op.op_type),
                                                        op.x,
                                                        op.y,
                                                        op.x2,
                                                        op.y2,
                                                        op.width,
                                                        op.depth
                                                    ),
                                                );
                                            } else {
                                                ui.colored_label(
                                                    drill_col,
                                                    format!(
                                                        "• {} ({:.0},{:.0}) Ø{:.0} Z{:.0}",
                                                        drilling_type_label(op.op_type),
                                                        op.x,
                                                        op.y,
                                                        op.diameter,
                                                        op.depth
                                                    ),
                                                );
                                            }
                                        }
                                    });
                            }
                        }
                    } else {
                        ui.strong(tr("Parça İnceleme", "Part Inspector"));
                        ui.separator();
                        ui.colored_label(
                            muted_col,
                            tr(
                                "Ölçü, 4-kenar PVC bant ve CNC delik/kanal detaylarını görmek için plaka üzerindeki herhangi bir parçaya tıklayın.",
                                "Click any part on the sheet to inspect dimensions, 4-edge PVC banding, and CNC drills/grooves.",
                            ),
                        );
                        ui.add_space(10.0_f32);
                        ui.strong(if is_en() {
                            format!("Parts on Sheet ({})", sh.placements.len())
                        } else {
                            format!("Plakadaki Parçalar ({})", sh.placements.len())
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("nesting_quick_part_list")
                            .max_height((total_h - 140.0_f32).max(100.0_f32))
                            .show(ui, |ui| {
                                for (idx, p) in sh.placements.iter().enumerate() {
                                    let lbl = format!(
                                        "{} — {:.0}×{:.0} ({})",
                                        p.part_code, p.width, p.height, p.part_name
                                    );
                                    if ui.selectable_label(false, lbl).clicked() {
                                        inspect.selected_part_idx = Some(idx);
                                    }
                                }
                            });
                    }
                });
        });
    });

    ui.ctx().data_mut(|d| d.insert_temp(inspect_id, inspect));
}

fn render_cutlist_subtab(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    let filter_id = egui::Id::new("mfg_cutlist_filter_state");
    let mut filter: CutlistFilterState = ui
        .ctx()
        .data_mut(|d| d.get_temp::<CutlistFilterState>(filter_id).unwrap_or_default());

    // Distinct materials in current cutlist
    let mut materials: Vec<String> = st
        .bundle
        .parts
        .iter()
        .map(|p| p.material_name.clone())
        .collect();
    materials.sort();
    materials.dedup();
    if !filter.material_filter.is_empty() && !materials.contains(&filter.material_filter) {
        filter.material_filter.clear();
    }

    let q = filter.search.trim().to_lowercase();
    let filtered: Vec<&CutPart> = st
        .bundle
        .parts
        .iter()
        .filter(|p| {
            let mat_ok =
                filter.material_filter.is_empty() || p.material_name == filter.material_filter;
            let q_ok = q.is_empty()
                || p.code.to_lowercase().contains(&q)
                || p.module_name.to_lowercase().contains(&q)
                || p.name.to_lowercase().contains(&q)
                || p.material_name.to_lowercase().contains(&q)
                || p.notes.to_lowercase().contains(&q);
            mat_ok && q_ok
        })
        .collect();

    let filtered_qty: usize = filtered.iter().map(|p| p.quantity).sum();
    let filtered_area_m2: f32 = filtered
        .iter()
        .map(|p| (p.cut_length * p.cut_width * p.quantity as f32) / 1_000_000.0_f32)
        .sum();

    let mut csv_toast: Option<String> = None;
    let mut import_csv_clicked = false;
    let mut clear_imported_clicked = false;

    // Row 1: Summary & export/import actions
    ui.horizontal_wrapped(|ui| {
        let sum_txt = if is_en() {
            format!(
                "Showing: {}/{} rows | Qty: {}/{} | Cut Area: {:.2} m² | PVC Band: {:.1} m",
                filtered.len(),
                st.bundle.parts.len(),
                filtered_qty,
                st.bundle.cost.total_parts_count,
                filtered_area_m2,
                st.bundle.cost.total_edge_band_meters
            )
        } else {
            format!(
                "Gösterilen: {}/{} satır | Adet: {}/{} | Kesim Alanı: {:.2} m² | PVC Bant: {:.1} m",
                filtered.len(),
                st.bundle.parts.len(),
                filtered_qty,
                st.bundle.cost.total_parts_count,
                filtered_area_m2,
                st.bundle.cost.total_edge_band_meters
            )
        };
        ui.label(sum_txt);
        ui.separator();
        if ui.button(tr("CSV Dışa Aktar", "Export CSV")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(tr("kesim_listesi.csv", "cutlist.csv"))
                .add_filter("CSV", &["csv"])
                .save_file()
            {
                let csv = export_cutlist_csv(&st.bundle.parts);
                let ok = std::fs::write(path, csv).is_ok();
                csv_toast = Some(
                    if ok {
                        tr("Kesim listesi CSV kaydedildi.", "Cutlist CSV saved.")
                    } else {
                        tr("CSV yazılamadı.", "Failed to write CSV.")
                    }
                    .to_string(),
                );
            }
        }
        if ui
            .button(tr("CSV İçe Aktar (Optimik)", "Import CSV (Optimik)"))
            .clicked()
        {
            import_csv_clicked = true;
        }
        if !st.imported_cutlist_parts.is_empty() {
            let clr_lbl = if is_en() {
                format!("Clear Imported ({})", st.imported_cutlist_parts.len())
            } else {
                format!("İçe Aktarılanı Temizle ({})", st.imported_cutlist_parts.len())
            };
            if ui.button(clr_lbl).clicked() {
                clear_imported_clicked = true;
            }
        }
        if ui
            .button(tr("QR/Barkod Etiketler (HTML)", "QR/Barcode Labels (HTML)"))
            .clicked()
        {
            if let (Some(prj), Some(path)) = (
                st.active_project(),
                rfd::FileDialog::new()
                    .set_file_name(tr("qr_barkod_etiketler.html", "qr_barcode_labels.html"))
                    .add_filter("HTML", &["html"])
                    .save_file(),
            ) {
                let html = build_labels_html(prj, &st.bundle.parts);
                let ok = std::fs::write(&path, html).is_ok();
                csv_toast = Some(
                    if ok {
                        tr(
                            "QR/Barkod etiketler (HTML) kaydedildi.",
                            "QR/Barcode labels (HTML) saved.",
                        )
                    } else {
                        tr("Etiket HTML yazılamadı.", "Failed to write labels HTML.")
                    }
                    .to_string(),
                );
            }
        }
    });

    // Row 2: Optimik-style filter, grouping & 4-edge PVC legend bar
    let dark = ui.visuals().dark_mode;
    let bar_bg = if dark { Color32::from_rgb(36, 39, 46) } else { Color32::WHITE };
    let bar_brd = if dark { Color32::from_rgb(63, 70, 82) } else { Color32::from_rgb(200, 205, 213) };
    let pvc04_col = if dark { Color32::from_rgb(56, 189, 248) } else { Color32::from_rgb(0, 103, 192) };
    let pvc08_col = if dark { Color32::from_rgb(245, 158, 11) } else { Color32::from_rgb(180, 83, 9) };
    let muted_col = if dark { Color32::from_rgb(154, 165, 180) } else { Color32::from_rgb(90, 101, 119) };

    egui::Frame::group(ui.style())
        .fill(bar_bg)
        .stroke(Stroke::new(1.0_f32, bar_brd))
        .corner_radius(3.0_f32)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Ara:", "Search:"));
                ui.add(
                    egui::TextEdit::singleline(&mut filter.search)
                        .hint_text(tr(
                            "Parça, kod veya modül ara...",
                            "Search part, code, or module...",
                        ))
                        .desired_width(185.0_f32),
                );
                if !filter.search.is_empty() && ui.small_button("x").clicked() {
                    filter.search.clear();
                }

                ui.separator();
                ui.label(tr("Malzeme:", "Material:"));
                let sel_mat_txt = if filter.material_filter.is_empty() {
                    tr("Tüm Malzemeler", "All Materials").to_string()
                } else {
                    filter.material_filter.clone()
                };
                egui::ComboBox::from_id_salt("cutlist_mat_filter_cb")
                    .width(180.0_f32)
                    .selected_text(sel_mat_txt)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut filter.material_filter,
                            String::new(),
                            tr("Tüm Malzemeler", "All Materials"),
                        );
                        for m in &materials {
                            ui.selectable_value(&mut filter.material_filter, m.clone(), m);
                        }
                    });

                ui.separator();
                ui.label(tr("Grupla:", "Group:"));
                ui.selectable_value(&mut filter.group_mode, 0, tr("Düz", "Flat"));
                ui.selectable_value(&mut filter.group_mode, 1, tr("Malzeme", "Material"));
                ui.selectable_value(&mut filter.group_mode, 2, tr("Modül", "Module"));

                ui.separator();
                ui.colored_label(pvc04_col, "— 0.4mm PVC");
                ui.colored_label(pvc08_col, "— >=0.8mm PVC");
            });
        });

    ui.add_space(4.0_f32);

    let mut row_io = CutlistRowInteraction {
        hovered: None,
        clicked: None,
        goto_3d: None,
    };
    let active_hl_mod = st.highlight_part_module_id.clone();
    let active_hl_name = st.highlight_part_name.clone();

    if filtered.is_empty() {
        ui.colored_label(
            muted_col,
            tr(
                "Filtreye uyan kesim parçası bulunamadı.",
                "No cutlist parts match the current filter.",
            ),
        );
    } else {
        egui::ScrollArea::both()
            .id_salt("cutlist_tbl")
            .show(ui, |ui| match filter.group_mode {
                1 => {
                    let mut groups: BTreeMap<String, Vec<&CutPart>> = BTreeMap::new();
                    for p in &filtered {
                        let key = format!("{} ({:.0} mm)", p.material_name, p.thickness);
                        groups.entry(key).or_default().push(*p);
                    }
                    for (idx, (mat_key, grp_parts)) in groups.iter().enumerate() {
                        let qty: usize = grp_parts.iter().map(|p| p.quantity).sum();
                        let area: f32 = grp_parts
                            .iter()
                            .map(|p| {
                                (p.cut_length * p.cut_width * p.quantity as f32) / 1_000_000.0_f32
                            })
                            .sum();
                        let hdr = if is_en() {
                            format!(
                                "▪ {} — {} rows · {} pcs · {:.2} m²",
                                mat_key,
                                grp_parts.len(),
                                qty,
                                area
                            )
                        } else {
                            format!(
                                "▪ {} — {} satır · {} adet · {:.2} m²",
                                mat_key,
                                grp_parts.len(),
                                qty,
                                area
                            )
                        };
                        egui::CollapsingHeader::new(egui::RichText::new(hdr).strong())
                            .id_salt(format!("cl_mat_grp_{}", idx))
                            .default_open(true)
                            .show(ui, |ui| {
                                render_cutlist_table_rows(
                                    ui,
                                    &format!("cutlist_mat_grid_{}", idx),
                                    grp_parts,
                                    active_hl_mod.as_deref(),
                                    active_hl_name.as_deref(),
                                    &mut row_io,
                                );
                            });
                    }
                }
                2 => {
                    let mut groups: BTreeMap<String, Vec<&CutPart>> = BTreeMap::new();
                    for p in &filtered {
                        groups.entry(p.module_name.clone()).or_default().push(*p);
                    }
                    for (idx, (mod_key, grp_parts)) in groups.iter().enumerate() {
                        let qty: usize = grp_parts.iter().map(|p| p.quantity).sum();
                        let hdr = if is_en() {
                            format!(
                                "▪ {} — {} rows · {} pcs",
                                mod_key,
                                grp_parts.len(),
                                qty
                            )
                        } else {
                            format!(
                                "▪ {} — {} satır · {} adet",
                                mod_key,
                                grp_parts.len(),
                                qty
                            )
                        };
                        egui::CollapsingHeader::new(egui::RichText::new(hdr).strong())
                            .id_salt(format!("cl_mod_grp_{}", idx))
                            .default_open(true)
                            .show(ui, |ui| {
                                render_cutlist_table_rows(
                                    ui,
                                    &format!("cutlist_mod_grid_{}", idx),
                                    grp_parts,
                                    active_hl_mod.as_deref(),
                                    active_hl_name.as_deref(),
                                    &mut row_io,
                                );
                            });
                    }
                }
                _ => {
                    render_cutlist_table_rows(
                        ui,
                        "cutlist_grid",
                        &filtered,
                        active_hl_mod.as_deref(),
                        active_hl_name.as_deref(),
                        &mut row_io,
                    );
                }
            });
    }

    if import_csv_clicked {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV / Optimik", &["csv", "txt"])
            .pick_file()
        {
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let (def_id, def_name) = st
                        .db
                        .materials
                        .first()
                        .map(|m| (m.id.clone(), m.name.clone()))
                        .unwrap_or_else(|| ("mat_beyaz_sunta".into(), "18mm Beyaz Suntalam".into()));
                    let parsed = import_cutlist_csv(&text, &def_id, &def_name);
                    if parsed.is_empty() {
                        csv_toast = Some(
                            tr(
                                "CSV içinde geçerli parça satırı bulunamadı.",
                                "No valid cutlist rows found in CSV.",
                            )
                            .to_string(),
                        );
                    } else {
                        let cnt = parsed.len();
                        st.imported_cutlist_parts.extend(parsed);
                        st.recompute_all();
                        csv_toast = Some(if is_en() {
                            format!("Imported {} cutlist part(s) from CSV into nesting.", cnt)
                        } else {
                            format!("CSV'den {} parça kesim listesine ve nesting'e eklendi.", cnt)
                        });
                    }
                }
                Err(e) => {
                    csv_toast = Some(format!("{}: {}", tr("CSV okunamadı", "Failed to read CSV"), e));
                }
            }
        }
    }
    if clear_imported_clicked {
        st.imported_cutlist_parts.clear();
        st.recompute_all();
        csv_toast = Some(
            tr(
                "İçe aktarılan CSV parçaları temizlendi.",
                "Cleared imported CSV parts.",
            )
            .to_string(),
        );
    }

    if let Some((mid, pname)) = row_io.goto_3d {
        st.select_single_cabinet(mid.clone());
        st.highlight_part_module_id = Some(mid);
        st.highlight_part_name = Some(pname.clone());
        st.active_tab = AppTab::Designer;
        let msg = if is_en() {
            format!("Focused in 3D scene: {}", pname)
        } else {
            format!("3D sahnede odaklandı: {}", pname)
        };
        st.notify(msg, now);
    } else if let Some((mid, pname)) = row_io.clicked {
        st.select_single_cabinet(mid.clone());
        st.highlight_part_module_id = Some(mid);
        st.highlight_part_name = Some(pname);
    } else if let Some((mid, pname)) = row_io.hovered {
        st.highlight_part_module_id = Some(mid);
        st.highlight_part_name = Some(pname);
    } else {
        st.highlight_part_module_id = None;
        st.highlight_part_name = None;
    }

    ui.ctx().data_mut(|d| d.insert_temp(filter_id, filter));
    if let Some(msg) = csv_toast {
        st.notify(msg, now);
    }
}

fn render_cnc_subtab(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    if st.bundle.nesting.sheets.is_empty() {
        ui.label(tr(
            "CNC çıktısı için önce yerleşmiş plaka bulunmalıdır.",
            "No nested sheets available for CNC output.",
        ));
        return;
    }
    let sh = st.bundle.nesting.sheets[st.selected_sheet_idx].clone();
    let mut toast_msg: Option<String> = None;
    ui.horizontal_wrapped(|ui| {
        ui.label("Post-Processor:");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 0, "GRBL (.nc)");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 1, "Mach3 (.nc)");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 2, "Homag (.mpr)");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 3, "Biesse (.cix)");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 4, "SCM (.xxl)");
        ui.selectable_value(&mut st.cnc_settings.post_processor, 5, "Felder (.tcn)");
        if st.cnc_settings.post_processor < 2 {
            ui.checkbox(&mut st.cnc_settings.use_tabs, "Holding Tab");
        }
        ui.separator();
        if ui.button(tr("DXF Kaydet", "Save DXF")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("{}_{}.dxf", tr("plaka", "sheet"), sh.sheet_index))
                .add_filter("DXF", &["dxf"])
                .save_file()
            {
                let ok = std::fs::write(path, export_sheet_dxf(&sh)).is_ok();
                toast_msg = Some(
                    if ok {
                        tr("DXF kaydedildi.", "DXF saved.")
                    } else {
                        tr("DXF yazılamadı.", "Failed to write DXF.")
                    }
                    .to_string(),
                );
            }
        }

        let (save_btn_lbl, save_ext, filter_name) = match st.cnc_settings.post_processor {
            2 => (tr("Homag Kaydet (.mpr)", "Save Homag (.mpr)"), "mpr", "Homag WoodWOP"),
            3 => (tr("Biesse Kaydet (.cix)", "Save Biesse (.cix)"), "cix", "Biesse bSolid"),
            4 => (tr("SCM Kaydet (.xxl)", "Save SCM (.xxl)"), "xxl", "SCM Xilog"),
            5 => (tr("Felder Kaydet (.tcn)", "Save Felder (.tcn)"), "tcn", "Felder Format4"),
            _ => (tr("G-Kodu Kaydet (.nc)", "Save G-Code (.nc)"), "nc", "G-Code"),
        };

        if ui.button(save_btn_lbl).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!(
                    "{}_{}.{}",
                    tr("plaka", "sheet"),
                    sh.sheet_index,
                    save_ext
                ))
                .add_filter(filter_name, &[save_ext])
                .save_file()
            {
                let code_str = if st.cnc_settings.post_processor >= 2 {
                    export_sheet_industrial_program(&sh, st.cnc_settings.post_processor as usize).0
                } else {
                    export_sheet_gcode(&sh, &st.db.tools, &st.cnc_settings).0
                };
                let ok = std::fs::write(path, code_str).is_ok();
                toast_msg = Some(if ok {
                    if is_en() {
                        format!("Saved {} (.{}).", filter_name, save_ext)
                    } else {
                        format!("{} (.{}) kaydedildi.", filter_name, save_ext)
                    }
                } else {
                    tr("CNC dosyası yazılamadı.", "Failed to write CNC file.").to_string()
                });
            }
        }
    });
    if let Some(m) = toast_msg {
        st.notify(m, now);
    }

    let (code_out, stats_line) = if st.cnc_settings.post_processor >= 2 {
        let (prog, ext) =
            export_sheet_industrial_program(&sh, st.cnc_settings.post_processor as usize);
        let edge_ops: usize = sh
            .placements
            .iter()
            .flat_map(|p| p.ops.iter())
            .filter(|o| o.face != DrillingFace::Top)
            .count();
        let total_ops: usize = sh.placements.iter().map(|p| p.ops.len()).sum();
        let info = if is_en() {
            format!(
                "Industrial 5-Face CNC ({}) | Parts: {} | Total Ops: {} ({} horizontal edge drills) | Lines: {}",
                ext,
                sh.placements.len(),
                total_ops,
                edge_ops,
                prog.lines().count()
            )
        } else {
            format!(
                "Endüstriyel 5-Yüzey CNC ({}) | Parça: {} | Toplam İşlem: {} ({} yatay kenar delik) | Satır: {}",
                ext,
                sh.placements.len(),
                total_ops,
                edge_ops,
                prog.lines().count()
            )
        };
        (prog, info)
    } else {
        let (gc, est_min, tot_mm) = export_sheet_gcode(&sh, &st.db.tools, &st.cnc_settings);
        let info = if is_en() {
            format!(
                "Est. Cycle Time: {:.1} min | Total Toolpath: {:.1} m",
                est_min,
                tot_mm * 0.001_f32
            )
        } else {
            format!(
                "Tahmini İşlem Süresi: {:.1} dk | Toplam Takım Yolu: {:.1} m",
                est_min,
                tot_mm * 0.001_f32
            )
        };
        (gc, info)
    };
    ui.label(stats_line);

    // Live CNC Dry-Run Collision Simulation Card
    let dry = simulate_sheet_cnc_dry_run(&sh, &st.cnc_settings, &[]);
    {
        let dark = ui.visuals().dark_mode;
        let (card_bg, card_brd, status_col, status_lbl) = if dry.safe_to_cut {
            (
                if dark {
                    Color32::from_rgb(22, 46, 36)
                } else {
                    Color32::from_rgb(236, 253, 245)
                },
                if dark {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(16, 124, 16)
                },
                if dark {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(16, 124, 16)
                },
                tr("Güvenli", "Safe to Cut"),
            )
        } else {
            (
                if dark {
                    Color32::from_rgb(64, 26, 26)
                } else {
                    Color32::from_rgb(254, 242, 242)
                },
                if dark {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_rgb(196, 43, 28)
                },
                if dark {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_rgb(196, 43, 28)
                },
                tr("Uyarı", "Warning"),
            )
        };
        egui::Frame::group(ui.style())
            .fill(card_bg)
            .stroke(Stroke::new(1.0_f32, card_brd))
            .corner_radius(3.0_f32)
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(tr(
                        "CNC Kuru Çalıştırma (Çarpışma Simülasyonu):",
                        "CNC Dry-Run Simulation:",
                    ));
                    ui.colored_label(
                        status_col,
                        egui::RichText::new(format!("[{}]", status_lbl)).strong(),
                    );
                    ui.separator();
                    ui.label(if is_en() {
                        format!(
                            "Ops: {} | Cycle: {:.1} min | Feed: {:.1} m | Rapid: {:.1} m | Issues: {}",
                            dry.total_ops,
                            dry.est_cycle_minutes,
                            dry.feed_distance_mm * 0.001_f32,
                            dry.rapid_distance_mm * 0.001_f32,
                            dry.issues.len()
                        )
                    } else {
                        format!(
                            "İşlem: {} | Süre: {:.1} dk | Kesim Yolu: {:.1} m | Boşta (Rapid): {:.1} m | Sorun: {}",
                            dry.total_ops,
                            dry.est_cycle_minutes,
                            dry.feed_distance_mm * 0.001_f32,
                            dry.rapid_distance_mm * 0.001_f32,
                            dry.issues.len()
                        )
                    });
                });
                for iss in dry.issues.iter().take(6) {
                    let ic = if iss.severity == "error" {
                        status_col
                    } else if dark {
                        Color32::from_rgb(251, 191, 36)
                    } else {
                        Color32::from_rgb(180, 83, 9)
                    };
                    ui.colored_label(
                        ic,
                        egui::RichText::new(format!(
                            "• [{}] {}: {}",
                            iss.severity.to_uppercase(),
                            iss.part_id,
                            iss.message
                        ))
                        .small(),
                    );
                }
            });
    }

    let mut preview = code_out.lines().take(140).collect::<Vec<_>>().join("\n");
    egui::ScrollArea::vertical()
        .id_salt("gcode_prev")
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut preview)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(22),
            );
        });
}

fn sanitize_drawing_filename(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let mapped = match ch {
            'ç' | 'Ç' => 'c',
            'ğ' | 'Ğ' => 'g',
            'ı' | 'İ' => 'i',
            'ö' | 'Ö' => 'o',
            'ş' | 'Ş' => 's',
            'ü' | 'Ü' => 'u',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => '_',
        };
        if mapped == '_' && out.ends_with('_') {
            continue;
        }
        out.push(mapped);
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "modul".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn drawing_line_stroke_and_pattern(style: DrawingLineStyle) -> (Stroke, u8) {
    // pattern: 0 = solid, 1 = dashed, 2 = centerline
    match style {
        DrawingLineStyle::SolidHeavy => (Stroke::new(1.7_f32, Color32::from_rgb(15, 23, 42)), 0),
        DrawingLineStyle::SolidMedium => (Stroke::new(1.1_f32, Color32::from_rgb(30, 41, 59)), 0),
        DrawingLineStyle::Thin => (Stroke::new(0.75_f32, Color32::from_rgb(100, 116, 139)), 0),
        DrawingLineStyle::Dashed => (Stroke::new(0.9_f32, Color32::from_rgb(71, 85, 105)), 1),
        DrawingLineStyle::CenterLine => (Stroke::new(0.8_f32, Color32::from_rgb(3, 105, 161)), 2),
        DrawingLineStyle::Dimension => (Stroke::new(0.85_f32, Color32::from_rgb(3, 105, 161)), 0),
        DrawingLineStyle::Hatch => (Stroke::new(0.6_f32, Color32::from_rgb(148, 163, 184)), 0),
    }
}

fn paint_blueprint_line(
    painter: &egui::Painter,
    p0: Pos2,
    p1: Pos2,
    style: DrawingLineStyle,
) {
    let (stroke, pattern) = drawing_line_stroke_and_pattern(style);
    if pattern == 0 {
        painter.line_segment([p0, p1], stroke);
        return;
    }
    let diff = p1 - p0;
    let len = diff.length();
    if len < 0.5_f32 {
        return;
    }
    let dir = diff / len;
    if pattern == 1 {
        // Dashed: 5.5px dash, 3.5px gap
        let mut t = 0.0_f32;
        while t < len {
            let t1 = (t + 5.5_f32).min(len);
            painter.line_segment([p0 + dir * t, p0 + dir * t1], stroke);
            t += 9.0_f32;
        }
    } else {
        // Centerline: 9px dash, 3px gap, 2px dot, 3px gap
        let mut t = 0.0_f32;
        while t < len {
            let t1 = (t + 9.0_f32).min(len);
            painter.line_segment([p0 + dir * t, p0 + dir * t1], stroke);
            let dot0 = t + 12.0_f32;
            if dot0 < len {
                let dot1 = (dot0 + 2.0_f32).min(len);
                painter.line_segment([p0 + dir * dot0, p0 + dir * dot1], stroke);
            }
            t += 17.0_f32;
        }
    }
}

fn draw_blueprint_view_quadrant(
    painter: &egui::Painter,
    frame_rect: Rect,
    title_override: Option<&str>,
    view: &DrawingView2D,
    show_balloons: bool,
) {
    let border_col = Color32::from_rgb(148, 163, 184);
    let title_bg = Color32::from_rgb(241, 245, 249);
    let ink_dark = Color32::from_rgb(15, 23, 42);
    let ink_text = Color32::from_rgb(30, 41, 59);
    let dim_blue = Color32::from_rgb(3, 105, 161);
    let balloon_red = Color32::from_rgb(220, 38, 38);
    let balloon_txt = Color32::from_rgb(185, 28, 28);

    painter.rect_filled(frame_rect, 0.0_f32, Color32::WHITE);
    painter.rect_stroke(
        frame_rect,
        0.0_f32,
        Stroke::new(0.9_f32, border_col),
        StrokeKind::Inside,
    );

    let title_h = 19.0_f32;
    let title_rect = Rect::from_min_max(
        frame_rect.left_top(),
        Pos2::new(frame_rect.right(), frame_rect.top() + title_h),
    );
    painter.rect_filled(title_rect, 0.0_f32, title_bg);
    painter.line_segment(
        [title_rect.left_bottom(), title_rect.right_bottom()],
        Stroke::new(0.8_f32, border_col),
    );
    let title_str = title_override.unwrap_or(view.title.as_str());
    painter.with_clip_rect(title_rect.shrink2(Vec2::new(4.0, 0.0))).text(
        Pos2::new(title_rect.left() + 7.0_f32, title_rect.center().y),
        Align2::LEFT_CENTER,
        title_str,
        FontId::proportional(10.0_f32),
        ink_dark,
    );

    let pad = 8.0_f32;
    let inner = Rect::from_min_max(
        Pos2::new(frame_rect.left() + pad, title_rect.bottom() + pad),
        Pos2::new(frame_rect.right() - pad, frame_rect.bottom() - pad),
    );
    if inner.width() < 12.0_f32 || inner.height() < 12.0_f32 {
        return;
    }

    let bw = view.bounds_w.max(1.0_f32);
    let bh = view.bounds_h.max(1.0_f32);
    let scale = (inner.width() / bw).min(inner.height() / bh);
    let ox = inner.left() + (inner.width() - bw * scale) * 0.5_f32;
    let oy = inner.top() + (inner.height() - bh * scale) * 0.5_f32;
    let tx = |x: f32| ox + x * scale;
    let ty = |y: f32| oy + y * scale;

    let vp = painter.with_clip_rect(Rect::from_min_max(
        Pos2::new(frame_rect.left() + 1.0_f32, title_rect.bottom() + 1.0_f32),
        Pos2::new(frame_rect.right() - 1.0_f32, frame_rect.bottom() - 1.0_f32),
    ));

    // 1. Rectangles
    for r in &view.rects {
        let rr = Rect::from_min_size(
            Pos2::new(tx(r.x), ty(r.y)),
            Vec2::new((r.w * scale).max(0.6_f32), (r.h * scale).max(0.6_f32)),
        );
        if let Some([cr, cg, cb]) = r.fill_rgb {
            vp.rect_filled(rr, 0.0_f32, Color32::from_rgb(cr, cg, cb));
        }
        let (stroke, pattern) = drawing_line_stroke_and_pattern(r.style);
        if pattern == 0 {
            vp.rect_stroke(rr, 0.0_f32, stroke, StrokeKind::Inside);
        } else {
            paint_blueprint_line(&vp, rr.left_top(), rr.right_top(), r.style);
            paint_blueprint_line(&vp, rr.right_top(), rr.right_bottom(), r.style);
            paint_blueprint_line(&vp, rr.right_bottom(), rr.left_bottom(), r.style);
            paint_blueprint_line(&vp, rr.left_bottom(), rr.left_top(), r.style);
        }
    }

    // 2. Lines (with real dashed / centerline / hatch / thin / medium / heavy strokes)
    for l in &view.lines {
        paint_blueprint_line(
            &vp,
            Pos2::new(tx(l.x1), ty(l.y1)),
            Pos2::new(tx(l.x2), ty(l.y2)),
            l.style,
        );
    }

    // 3. Dimensions (CAD blue extension lines, 45-deg ticks, crisp mm text)
    let ext_stroke = Stroke::new(0.65_f32, dim_blue);
    let dim_stroke = Stroke::new(0.9_f32, dim_blue);
    let tick_stroke = Stroke::new(1.15_f32, dim_blue);
    let tick = 3.2_f32;
    for d in &view.dims {
        let (x1, y1, x2, y2) = (tx(d.x1), ty(d.y1), tx(d.x2), ty(d.y2));
        let off = d.offset * scale;
        let ext_over = 3.5_f32 * if off >= 0.0_f32 { 1.0_f32 } else { -1.0_f32 };
        if d.vertical {
            let dx = x1 + off;
            vp.line_segment([Pos2::new(x1, y1), Pos2::new(dx + ext_over, y1)], ext_stroke);
            vp.line_segment([Pos2::new(x2, y2), Pos2::new(dx + ext_over, y2)], ext_stroke);
            vp.line_segment([Pos2::new(dx, y1), Pos2::new(dx, y2)], dim_stroke);
            for py in [y1, y2] {
                vp.line_segment(
                    [Pos2::new(dx - tick, py + tick), Pos2::new(dx + tick, py - tick)],
                    tick_stroke,
                );
            }
            let mx = dx + if off < 0.0_f32 { -4.0_f32 } else { 4.0_f32 };
            let my = (y1 + y2) * 0.5_f32;
            let align = if off < 0.0_f32 {
                Align2::RIGHT_CENTER
            } else {
                Align2::LEFT_CENTER
            };
            let galley = vp.layout_no_wrap(d.label.clone(), FontId::proportional(8.2_f32), dim_blue);
            let pill_pos = if off < 0.0_f32 {
                Pos2::new(mx - galley.size().x - 2.0_f32, my - galley.size().y * 0.5_f32 - 1.0_f32)
            } else {
                Pos2::new(mx - 1.0_f32, my - galley.size().y * 0.5_f32 - 1.0_f32)
            };
            vp.rect_filled(
                Rect::from_min_size(pill_pos, galley.size() + Vec2::new(3.0_f32, 2.0_f32)),
                1.5_f32,
                Color32::WHITE,
            );
            vp.text(Pos2::new(mx, my), align, &d.label, FontId::proportional(8.2_f32), dim_blue);
        } else {
            let dy = y1 + off;
            vp.line_segment([Pos2::new(x1, y1), Pos2::new(x1, dy + ext_over)], ext_stroke);
            vp.line_segment([Pos2::new(x2, y2), Pos2::new(x2, dy + ext_over)], ext_stroke);
            vp.line_segment([Pos2::new(x1, dy), Pos2::new(x2, dy)], dim_stroke);
            for px in [x1, x2] {
                vp.line_segment(
                    [Pos2::new(px - tick, dy + tick), Pos2::new(px + tick, dy - tick)],
                    tick_stroke,
                );
            }
            let mx = (x1 + x2) * 0.5_f32;
            let my = if off > 0.0_f32 {
                dy + 6.5_f32
            } else {
                dy - 6.5_f32
            };
            let galley = vp.layout_no_wrap(d.label.clone(), FontId::proportional(8.2_f32), dim_blue);
            let pill = Rect::from_center_size(Pos2::new(mx, my), galley.size() + Vec2::new(4.0_f32, 1.5_f32));
            vp.rect_filled(pill, 1.5_f32, Color32::WHITE);
            vp.text(
                Pos2::new(mx, my),
                Align2::CENTER_CENTER,
                &d.label,
                FontId::proportional(8.2_f32),
                dim_blue,
            );
        }
    }

    // 4. Texts
    for txt in &view.texts {
        let fsz = (txt.size_mm * scale).clamp(8.0_f32, 11.5_f32);
        let align = if txt.align_center {
            Align2::CENTER_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        vp.text(
            Pos2::new(tx(txt.x), ty(txt.y)),
            align,
            &txt.text,
            FontId::proportional(fsz),
            if txt.bold { ink_dark } else { ink_text },
        );
    }

    // 5. Part Callout Balloons
    if show_balloons {
        for b in &view.balloons {
            let p_bal = Pos2::new(tx(b.x), ty(b.y));
            let p_tgt = Pos2::new(tx(b.target_x), ty(b.target_y));
            vp.line_segment([p_bal, p_tgt], Stroke::new(0.95_f32, balloon_red));
            vp.circle_filled(p_tgt, 2.1_f32, balloon_red);
            vp.circle_filled(p_bal, 8.2_f32, Color32::WHITE);
            vp.circle_stroke(p_bal, 8.2_f32, Stroke::new(1.35_f32, balloon_red));
            vp.text(
                p_bal,
                Align2::CENTER_CENTER,
                format!("{}", b.number),
                FontId::proportional(8.8_f32),
                balloon_txt,
            );
        }
    }
}

fn draw_blueprint_sheet(
    painter: &egui::Painter,
    sheet_rect: Rect,
    spec: &ModuleDrawingSpec,
    show_xray: bool,
    show_balloons: bool,
) {
    let navy = Color32::from_rgb(15, 23, 42);
    let slate_border = Color32::from_rgb(51, 65, 85);
    let slate_muted = Color32::from_rgb(71, 85, 105);
    let grid_line = Color32::from_rgb(203, 213, 225);
    let accent_blue = Color32::from_rgb(3, 105, 161);

    // Crisp white engineering drawing paper + double border
    painter.rect_filled(sheet_rect, 2.0_f32, Color32::WHITE);
    painter.rect_stroke(
        sheet_rect,
        2.0_f32,
        Stroke::new(1.0_f32, Color32::from_rgb(148, 163, 184)),
        StrokeKind::Outside,
    );

    let outer = sheet_rect.shrink(10.0_f32);
    let inner_frame = sheet_rect.shrink(15.0_f32);
    painter.rect_stroke(outer, 0.0_f32, Stroke::new(1.8_f32, navy), StrokeKind::Inside);
    painter.rect_stroke(inner_frame, 0.0_f32, Stroke::new(0.8_f32, slate_border), StrokeKind::Inside);

    let content = inner_frame.shrink(6.0_f32);

    // Top Header Banner
    let banner_h = 26.0_f32;
    let banner = Rect::from_min_max(
        content.left_top(),
        Pos2::new(content.right(), content.top() + banner_h),
    );
    painter.rect_filled(banner, 0.0_f32, navy);
    painter.with_clip_rect(banner.shrink2(Vec2::new(6.0, 0.0))).text(
        Pos2::new(banner.left() + 10.0_f32, banner.center().y),
        Align2::LEFT_CENTER,
        format!("{} · {} ({})", spec.module_code, spec.module_name, spec.category_label),
        FontId::proportional(11.5_f32),
        Color32::WHITE,
    );
    painter.with_clip_rect(banner.shrink2(Vec2::new(6.0, 0.0))).text(
        Pos2::new(banner.right() - 10.0_f32, banner.center().y),
        Align2::RIGHT_CENTER,
        format!(
            "{}  |  {} {}  |  {}",
            spec.dims_text,
            tr("Ölçek", "Scale"),
            spec.scale_label,
            spec.date_str
        ),
        FontId::proportional(10.5_f32),
        Color32::from_rgb(253, 230, 138),
    );

    // Layout: Top 75% = 4 Quadrants (2x2), Bottom 25% = Assembly Notes (Left) + ISO/TS Antet (Right)
    let gap = 6.0_f32;
    let body_top = banner.bottom() + gap;
    let body_h = (content.bottom() - body_top).max(120.0_f32);
    let footer_h = (body_h * 0.26_f32).clamp(142.0_f32, 186.0_f32);
    let views_h = (body_h - footer_h - gap).max(180.0_f32);

    let q_w = (content.width() - gap) * 0.5_f32;
    let q_h = (views_h - gap) * 0.5_f32;

    let q1 = Rect::from_min_size(Pos2::new(content.left(), body_top), Vec2::new(q_w, q_h));
    let q2 = Rect::from_min_size(Pos2::new(content.left() + q_w + gap, body_top), Vec2::new(q_w, q_h));
    let q3 = Rect::from_min_size(Pos2::new(content.left(), body_top + q_h + gap), Vec2::new(q_w, q_h));
    let q4 = Rect::from_min_size(
        Pos2::new(content.left() + q_w + gap, body_top + q_h + gap),
        Vec2::new(q_w, q_h),
    );

    let front_view = if show_xray {
        &spec.front_xray_view
    } else {
        &spec.front_view
    };
    draw_blueprint_view_quadrant(painter, q1, None, front_view, false);
    draw_blueprint_view_quadrant(painter, q2, None, &spec.side_section, false);
    draw_blueprint_view_quadrant(painter, q3, None, &spec.top_section, false);
    draw_blueprint_view_quadrant(painter, q4, None, &spec.iso_callout, show_balloons);

    // Bottom Strip: Left = Assembly Notes, Right = ISO/TS Title Block
    let footer_top = body_top + views_h + gap;
    let antet_w = (content.width() * 0.43_f32).clamp(320.0_f32, 430.0_f32);
    let notes_w = (content.width() - antet_w - gap).max(180.0_f32);

    let notes_rect = Rect::from_min_max(
        Pos2::new(content.left(), footer_top),
        Pos2::new(content.left() + notes_w, content.bottom()),
    );
    let notes_bg = Color32::from_rgb(255, 251, 235);
    let notes_hdr = Color32::from_rgb(254, 243, 199);
    let notes_brd = Color32::from_rgb(217, 119, 6);
    let notes_title = Color32::from_rgb(146, 64, 14);
    painter.rect_filled(notes_rect, 0.0_f32, notes_bg);
    painter.rect_stroke(notes_rect, 0.0_f32, Stroke::new(1.0_f32, notes_brd), StrokeKind::Inside);

    let notes_hdr_r = Rect::from_min_max(
        notes_rect.left_top(),
        Pos2::new(notes_rect.right(), notes_rect.top() + 19.0_f32),
    );
    painter.rect_filled(notes_hdr_r, 0.0_f32, notes_hdr);
    painter.line_segment(
        [notes_hdr_r.left_bottom(), notes_hdr_r.right_bottom()],
        Stroke::new(0.8_f32, notes_brd),
    );
    painter.text(
        Pos2::new(notes_hdr_r.left() + 8.0_f32, notes_hdr_r.center().y),
        Align2::LEFT_CENTER,
        tr("İMALAT VE MONTAJ NOTLARI", "MANUFACTURING & ASSEMBLY NOTES"),
        FontId::proportional(9.5_f32),
        notes_title,
    );

    let notes_body = Rect::from_min_max(
        Pos2::new(notes_rect.left() + 6.0_f32, notes_hdr_r.bottom() + 4.0_f32),
        Pos2::new(notes_rect.right() - 6.0_f32, notes_rect.bottom() - 4.0_f32),
    );
    let np = painter.with_clip_rect(notes_body);
    let note_col = Color32::from_rgb(30, 41, 59);
    let wrap_w = (notes_body.width() - 6.0_f32).max(80.0_f32);
    let mut ny = notes_body.top() + 1.0_f32;
    for note in spec.assembly_notes.iter().take(7) {
        let galley = np.layout(
            format!("• {}", note),
            FontId::proportional(9.0_f32),
            note_col,
            wrap_w,
        );
        let gh = galley.size().y;
        if ny + gh > notes_body.bottom() + 2.0_f32 {
            break;
        }
        np.galley(Pos2::new(notes_body.left() + 2.0_f32, ny), galley, note_col);
        ny += gh + 3.0_f32;
    }

    // Bottom-Right: ISO/TS Title Block
    let antet_rect = Rect::from_min_max(
        Pos2::new(notes_rect.right() + gap, footer_top),
        Pos2::new(content.right(), content.bottom()),
    );
    painter.rect_filled(antet_rect, 0.0_f32, Color32::WHITE);
    painter.rect_stroke(antet_rect, 0.0_f32, Stroke::new(1.3_f32, navy), StrokeKind::Inside);

    let antet_hdr = Rect::from_min_max(
        antet_rect.left_top(),
        Pos2::new(antet_rect.right(), antet_rect.top() + 20.0_f32),
    );
    painter.rect_filled(antet_hdr, 0.0_f32, navy);
    painter.text(
        Pos2::new(antet_hdr.left() + 8.0_f32, antet_hdr.center().y),
        Align2::LEFT_CENTER,
        tr(
            "TEKNİK ANTET (ISO / TS İMALAT PAFTASI)",
            "TITLE BLOCK (ISO MANUFACTURING SHEET)",
        ),
        FontId::proportional(9.5_f32),
        Color32::WHITE,
    );

    let antet_rows = [
        (tr("Proje", "Project"), spec.project_name.as_str()),
        (tr("Müşteri", "Customer"), spec.customer_name.as_str()),
        (tr("Modül", "Module"), spec.module_name.as_str()),
        (tr("Ölçü", "Dims"), spec.dims_text.as_str()),
        (tr("Gövde", "Body"), spec.body_mat_name.as_str()),
        (tr("Kapak", "Front"), spec.front_mat_name.as_str()),
    ];
    let footer_strip_h = 22.0_f32;
    let rows_top = antet_hdr.bottom();
    let rows_h = (antet_rect.bottom() - footer_strip_h - rows_top).max(60.0_f32);
    let row_h = rows_h / antet_rows.len() as f32;
    let label_col_x = antet_rect.left() + 68.0_f32;
    let ap = painter.with_clip_rect(antet_rect.shrink(1.0_f32));
    for (i, (k, v)) in antet_rows.iter().enumerate() {
        let ry0 = rows_top + i as f32 * row_h;
        let r_mid = ry0 + row_h * 0.5_f32;
        if i > 0 {
            ap.line_segment(
                [Pos2::new(antet_rect.left(), ry0), Pos2::new(antet_rect.right(), ry0)],
                Stroke::new(0.6_f32, grid_line),
            );
        }
        ap.text(
            Pos2::new(antet_rect.left() + 7.0_f32, r_mid),
            Align2::LEFT_CENTER,
            format!("{}:", k),
            FontId::proportional(9.0_f32),
            slate_muted,
        );
        ap.text(
            Pos2::new(label_col_x, r_mid),
            Align2::LEFT_CENTER,
            *v,
            FontId::proportional(9.2_f32),
            navy,
        );
    }
    ap.line_segment(
        [
            Pos2::new(label_col_x - 5.0_f32, rows_top),
            Pos2::new(label_col_x - 5.0_f32, antet_rect.bottom() - footer_strip_h),
        ],
        Stroke::new(0.6_f32, grid_line),
    );

    // Antet bottom strip: Code | Scale | Date
    let strip_y = antet_rect.bottom() - footer_strip_h;
    ap.line_segment(
        [Pos2::new(antet_rect.left(), strip_y), Pos2::new(antet_rect.right(), strip_y)],
        Stroke::new(1.0_f32, navy),
    );
    let strip_mid = strip_y + footer_strip_h * 0.5_f32;
    ap.text(
        Pos2::new(antet_rect.left() + 8.0_f32, strip_mid),
        Align2::LEFT_CENTER,
        format!("{}: {}", tr("KOD", "CODE"), spec.module_code),
        FontId::proportional(9.8_f32),
        accent_blue,
    );
    ap.text(
        Pos2::new(antet_rect.center().x + 4.0_f32, strip_mid),
        Align2::CENTER_CENTER,
        format!("{}: {}", tr("ÖLÇEK", "SCALE"), spec.scale_label),
        FontId::proportional(9.2_f32),
        navy,
    );
    ap.text(
        Pos2::new(antet_rect.right() - 8.0_f32, strip_mid),
        Align2::RIGHT_CENTER,
        &spec.date_str,
        FontId::proportional(9.2_f32),
        slate_border,
    );
}

fn render_module_drawings_subtab(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    let Some(prj) = st.active_project().cloned() else {
        ui.label(tr("Aktif proje bulunamadı.", "No active project found."));
        return;
    };
    let cab_count = prj.design.cabinets.len();
    if cab_count == 0 {
        ui.label(tr(
            "Aktif projede teknik resim oluşturulacak modül bulunamadı.",
            "No cabinet modules found in the active project for technical drawings.",
        ));
        return;
    }
    if st.selected_drawing_cab_idx >= cab_count {
        st.selected_drawing_cab_idx = 0;
    }

    let project_name = format!("{} — {}", prj.code, prj.title);
    let customer_name = st
        .db
        .accounts
        .iter()
        .find(|a| a.id == prj.account_id)
        .map(|a| a.name.clone())
        .unwrap_or_else(|| tr("Müşteri", "Customer").to_string());

    let selected_cab = &prj.design.cabinets[st.selected_drawing_cab_idx];
    let spec = build_module_drawing_spec(
        selected_cab,
        st.selected_drawing_cab_idx,
        &prj.design,
        &st.db.materials,
        &project_name,
        &customer_name,
    );

    let dark = ui.visuals().dark_mode;
    let panel_bg = if dark {
        Color32::from_rgb(34, 38, 46)
    } else {
        Color32::from_rgb(248, 250, 252)
    };
    let card_bg = if dark {
        Color32::from_rgb(38, 42, 50)
    } else {
        Color32::WHITE
    };
    let border_col = if dark {
        Color32::from_rgb(63, 70, 82)
    } else {
        Color32::from_rgb(200, 205, 213)
    };
    let accent_blue = if dark {
        Color32::from_rgb(76, 194, 255)
    } else {
        Color32::from_rgb(0, 103, 192)
    };
    let sel_bg = if dark {
        Color32::from_rgb(30, 58, 92)
    } else {
        Color32::from_rgb(220, 235, 250)
    };
    let text_primary = if dark {
        Color32::from_rgb(232, 236, 242)
    } else {
        Color32::from_rgb(15, 23, 42)
    };
    let text_muted = if dark {
        Color32::from_rgb(154, 165, 180)
    } else {
        Color32::from_rgb(71, 85, 105)
    };
    let canvas_bg = if dark {
        Color32::from_rgb(24, 28, 36)
    } else {
        Color32::from_rgb(232, 236, 242)
    };

    let total_w = ui.available_width().max(520.0_f32);
    let total_h = (ui.available_height() - 4.0_f32).max(360.0_f32);
    let left_w = 248.0_f32;
    let right_w = (total_w - left_w - 10.0_f32).max(260.0_f32);
    let base_sheet_w = 960.0_f32;

    let mut toast_msg: Option<String> = None;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0_f32;

        // ---------------- LEFT MODULE SELECTOR & EXPORT PANEL (~248px) ----------------
        egui::Frame::new()
            .fill(panel_bg)
            .stroke(Stroke::new(1.0_f32, border_col))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(left_w - 16.0_f32);
                ui.set_min_height(total_h - 16.0_f32);

                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} ({})",
                            tr("Modül Listesi", "Module List"),
                            cab_count
                        ))
                        .strong()
                        .size(13.0_f32)
                        .color(text_primary),
                    );
                    ui.add_space(4.0_f32);

                    // Prev / Next buttons
                    ui.horizontal(|ui| {
                        let bw = ((left_w - 24.0_f32) * 0.5_f32).max(90.0_f32);
                        if ui
                            .add_sized([bw, 24.0_f32], egui::Button::new(tr("< Önceki", "< Prev")))
                            .clicked()
                        {
                            if st.selected_drawing_cab_idx == 0 {
                                st.selected_drawing_cab_idx = cab_count - 1;
                            } else {
                                st.selected_drawing_cab_idx -= 1;
                            }
                        }
                        if ui
                            .add_sized([bw, 24.0_f32], egui::Button::new(tr("Sonraki >", "Next >")))
                            .clicked()
                        {
                            st.selected_drawing_cab_idx =
                                (st.selected_drawing_cab_idx + 1) % cab_count;
                        }
                    });

                    ui.add_space(6.0_f32);

                    // Scrollable Module List
                    let list_h = (total_h - 368.0_f32).clamp(110.0_f32, 410.0_f32);
                    egui::ScrollArea::vertical()
                        .id_salt("module_drawing_selector_list")
                        .max_height(list_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0_f32;
                            for (i, cab) in prj.design.cabinets.iter().enumerate() {
                                let is_sel = i == st.selected_drawing_cab_idx;
                                let row_w = ui.available_width().max(180.0_f32);
                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(row_w, 40.0_f32),
                                    Sense::click(),
                                );
                                if ui.is_rect_visible(rect) {
                                    let p = ui.painter();
                                    let bg = if is_sel {
                                        sel_bg
                                    } else if resp.hovered() {
                                        if dark {
                                            Color32::from_rgb(44, 50, 62)
                                        } else {
                                            Color32::from_rgb(236, 243, 251)
                                        }
                                    } else {
                                        card_bg
                                    };
                                    let brd = if is_sel { accent_blue } else { border_col };
                                    p.rect_filled(rect, CornerRadius::same(3), bg);
                                    p.rect_stroke(
                                        rect,
                                        CornerRadius::same(3),
                                        Stroke::new(if is_sel { 1.3_f32 } else { 0.8_f32 }, brd),
                                        StrokeKind::Inside,
                                    );
                                    if is_sel {
                                        let bar = Rect::from_min_max(
                                            Pos2::new(rect.left() + 1.0_f32, rect.top() + 4.0_f32),
                                            Pos2::new(rect.left() + 4.0_f32, rect.bottom() - 4.0_f32),
                                        );
                                        p.rect_filled(bar, CornerRadius::same(1), accent_blue);
                                    }
                                    let clip = rect.shrink2(Vec2::new(8.0_f32, 2.0_f32));
                                    let tp = p.with_clip_rect(clip);
                                    tp.text(
                                        Pos2::new(rect.left() + 9.0_f32, rect.top() + 13.0_f32),
                                        Align2::LEFT_CENTER,
                                        format!("M{} · {}", i + 1, cab.name),
                                        FontId::proportional(11.5_f32),
                                        if is_sel { accent_blue } else { text_primary },
                                    );
                                    tp.text(
                                        Pos2::new(rect.left() + 9.0_f32, rect.top() + 28.0_f32),
                                        Align2::LEFT_CENTER,
                                        format!(
                                            "{:.0}×{:.0}×{:.0} mm · {}",
                                            cab.width,
                                            cab.height,
                                            cab.depth,
                                            cab.category.label()
                                        ),
                                        FontId::proportional(9.8_f32),
                                        text_muted,
                                    );
                                }
                                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    st.selected_drawing_cab_idx = i;
                                }
                            }
                        });

                    ui.add_space(6.0_f32);
                    ui.separator();
                    ui.add_space(4.0_f32);

                    // View Options
                    ui.label(
                        egui::RichText::new(tr("Görünüm Seçenekleri", "View Options"))
                            .strong()
                            .size(11.5_f32)
                            .color(text_primary),
                    );
                    ui.checkbox(
                        &mut st.drawing_show_xray,
                        tr("İç Yapı (Kapaksız / X-Ray)", "Interior (X-Ray)"),
                    );
                    ui.checkbox(
                        &mut st.drawing_show_balloons,
                        tr("Parça No Balonları", "Part Balloons"),
                    );

                    ui.add_space(4.0_f32);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} ({:.0}%)",
                            tr("Yakınlaştırma", "Zoom"),
                            st.drawing_zoom * 100.0_f32
                        ))
                        .size(10.5_f32)
                        .color(text_muted),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.0_f32;
                        for (z, lbl) in [(0.75_f32, "75%"), (1.0_f32, "100%"), (1.25_f32, "125%")] {
                            let active = (st.drawing_zoom - z).abs() < 0.03_f32;
                            if ui.selectable_label(active, lbl).clicked() {
                                st.drawing_zoom = z;
                            }
                        }
                        if ui.button(tr("Sığdır", "Fit")).clicked() {
                            st.drawing_zoom = ((right_w - 34.0_f32) / base_sheet_w).clamp(0.55_f32, 1.5_f32);
                        }
                    });

                    ui.add_space(6.0_f32);
                    ui.separator();
                    ui.add_space(4.0_f32);

                    // Export Buttons
                    ui.label(
                        egui::RichText::new(tr(
                            "Teknik Resim Dışa Aktar",
                            "Export Technical Drawings",
                        ))
                        .strong()
                        .size(11.5_f32)
                        .color(text_primary),
                    );
                    ui.add_space(3.0_f32);
                    let safe_slug = format!(
                        "{}_{}",
                        spec.module_code,
                        sanitize_drawing_filename(&spec.module_name)
                    );
                    let full_btn_w = ui.available_width();

                    if ui
                        .add_sized(
                            [full_btn_w, 26.0_f32],
                            egui::Button::new(tr(
                                "Seçili Modül SVG Kaydet",
                                "Save Selected Module SVG",
                            )),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(format!("{}.svg", safe_slug))
                            .add_filter(tr("SVG Teknik Resim", "SVG Technical Drawing"), &["svg"])
                            .save_file()
                        {
                            let svg = export_module_drawing_svg(
                                &spec,
                                st.drawing_show_xray,
                                st.drawing_show_balloons,
                            );
                            match std::fs::write(&path, svg) {
                                Ok(_) => {
                                    toast_msg = Some(if is_en() {
                                        format!(
                                            "{} SVG saved -> {}",
                                            spec.module_code,
                                            path.display()
                                        )
                                    } else {
                                        format!(
                                            "{} SVG kaydedildi -> {}",
                                            spec.module_code,
                                            path.display()
                                        )
                                    });
                                }
                                Err(e) => {
                                    toast_msg = Some(if is_en() {
                                        format!("Failed to write SVG: {}", e)
                                    } else {
                                        format!("SVG yazılamadı: {}", e)
                                    });
                                }
                            }
                        }
                    }

                    if ui
                        .add_sized(
                            [full_btn_w, 26.0_f32],
                            egui::Button::new(tr(
                                "Seçili Modül DXF Kaydet",
                                "Save Selected Module DXF",
                            )),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(format!("{}.dxf", safe_slug))
                            .add_filter("AutoCAD DXF", &["dxf"])
                            .save_file()
                        {
                            let dxf = export_module_drawing_dxf(&spec);
                            match std::fs::write(&path, dxf) {
                                Ok(_) => {
                                    toast_msg = Some(if is_en() {
                                        format!(
                                            "{} DXF saved -> {}",
                                            spec.module_code,
                                            path.display()
                                        )
                                    } else {
                                        format!(
                                            "{} DXF kaydedildi -> {}",
                                            spec.module_code,
                                            path.display()
                                        )
                                    });
                                }
                                Err(e) => {
                                    toast_msg = Some(if is_en() {
                                        format!("Failed to write DXF: {}", e)
                                    } else {
                                        format!("DXF yazılamadı: {}", e)
                                    });
                                }
                            }
                        }
                    }

                    let html_btn_bg = if dark {
                        Color32::from_rgb(0, 120, 215)
                    } else {
                        Color32::from_rgb(0, 103, 192)
                    };
                    if ui
                        .add_sized(
                            [full_btn_w, 28.0_f32],
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "Tüm Modüller İmalat Kitapçığı (HTML)",
                                    "All Modules Blueprint Book (HTML)",
                                ))
                                .size(11.0_f32)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(html_btn_bg),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(tr(
                                "imalat_resimleri_tum_moduller.html",
                                "module_blueprints_all.html",
                            ))
                            .add_filter(
                                tr("HTML İmalat Kitapçığı", "HTML Blueprint Book"),
                                &["html"],
                            )
                            .save_file()
                        {
                            let html = export_all_module_drawings_html(
                                &prj.design,
                                &st.db.materials,
                                &project_name,
                                &customer_name,
                            );
                            match std::fs::write(&path, html) {
                                Ok(_) => {
                                    toast_msg = Some(if is_en() {
                                        format!(
                                            "All modules ({}) HTML blueprint book saved -> {}",
                                            cab_count,
                                            path.display()
                                        )
                                    } else {
                                        format!(
                                            "Tüm modüller ({} adet) HTML kitapçığı kaydedildi -> {}",
                                            cab_count,
                                            path.display()
                                        )
                                    });
                                }
                                Err(e) => {
                                    toast_msg = Some(if is_en() {
                                        format!("Failed to write HTML book: {}", e)
                                    } else {
                                        format!("HTML kitapçığı yazılamadı: {}", e)
                                    });
                                }
                            }
                        }
                    }

                    let pdf_btn_bg = if dark {
                        Color32::from_rgb(16, 124, 65)
                    } else {
                        Color32::from_rgb(15, 118, 60)
                    };
                    if ui
                        .add_sized(
                            [full_btn_w, 28.0_f32],
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "Tüm Modüller PDF (Saf Rust)",
                                    "All Modules PDF (Pure Rust)",
                                ))
                                .size(11.0_f32)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(pdf_btn_bg),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(tr("imalat_paftalari.pdf", "module_blueprints_all.pdf"))
                            .add_filter("PDF", &["pdf"])
                            .save_file()
                        {
                            let pdf_bytes = export_module_drawings_pdf(
                                &prj.design,
                                &st.db.materials,
                                &project_name,
                                &customer_name,
                            );
                            match std::fs::write(&path, pdf_bytes) {
                                Ok(_) => {
                                    toast_msg = Some(if is_en() {
                                        format!(
                                            "All modules ({}) native PDF saved -> {}",
                                            cab_count,
                                            path.display()
                                        )
                                    } else {
                                        format!(
                                            "Tüm modüller ({} adet) saf Rust PDF kaydedildi -> {}",
                                            cab_count,
                                            path.display()
                                        )
                                    });
                                }
                                Err(e) => {
                                    toast_msg = Some(format!(
                                        "{}: {}",
                                        tr("PDF yazılamadı", "Failed to write PDF"),
                                        e
                                    ));
                                }
                            }
                        }
                    }

                    let roughin_btn_bg = if dark {
                        Color32::from_rgb(180, 83, 9)
                    } else {
                        Color32::from_rgb(217, 119, 6)
                    };
                    if ui
                        .add_sized(
                            [full_btn_w, 28.0_f32],
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "Tesisat Ön Hazırlık Paftası (PDF)",
                                    "Site Rough-In Sheet (PDF)",
                                ))
                                .size(10.8_f32)
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(roughin_btn_bg),
                        )
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(tr(
                                "tesisat_on_hazirlik.pdf",
                                "site_roughin_blueprint.pdf",
                            ))
                            .add_filter("PDF", &["pdf"])
                            .save_file()
                        {
                            let pdf_bytes =
                                export_roughin_pdf(&prj.design, &project_name, &customer_name);
                            match std::fs::write(&path, pdf_bytes) {
                                Ok(_) => {
                                    toast_msg = Some(if is_en() {
                                        format!("Site Rough-In PDF saved -> {}", path.display())
                                    } else {
                                        format!(
                                            "Tesisat Ön Hazırlık Paftası PDF kaydedildi -> {}",
                                            path.display()
                                        )
                                    });
                                }
                                Err(e) => {
                                    toast_msg = Some(format!(
                                        "{}: {}",
                                        tr("Tesisat PDF yazılamadı", "Failed to write Rough-In PDF"),
                                        e
                                    ));
                                }
                            }
                        }
                    }
                });
            });

        // ---------------- RIGHT BLUEPRINT CANVAS + SCHEDULES ----------------
        egui::Frame::new()
            .fill(canvas_bg)
            .stroke(Stroke::new(1.0_f32, border_col))
            .corner_radius(CornerRadius::same(3))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(right_w - 16.0_f32);
                ui.set_min_height(total_h - 16.0_f32);

                egui::ScrollArea::both()
                    .id_salt("module_drawing_canvas_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                        let zoom = st.drawing_zoom.clamp(0.55_f32, 1.6_f32);
                        let sheet_w = (base_sheet_w * zoom).round();
                        let sheet_h = (sheet_w * 794.0_f32 / 1122.0_f32).round().max(560.0_f32);

                        let (sheet_rect, _) = ui.allocate_exact_size(
                            Vec2::new(sheet_w, sheet_h),
                            Sense::hover(),
                        );
                        draw_blueprint_sheet(
                            ui.painter(),
                            sheet_rect,
                            &spec,
                            st.drawing_show_xray,
                            st.drawing_show_balloons,
                        );

                        ui.add_space(10.0_f32);

                        // Part & 4-Edge PVC Banding Table (Light-Mode legible striped card)
                        let tbl_w = sheet_w.max(720.0_f32);
                        egui::Frame::new()
                            .fill(card_bg)
                            .stroke(Stroke::new(1.0_f32, border_col))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(tbl_w - 20.0_f32);
                                ui.vertical(|ui| {
                                let parts_hdr = if is_en() {
                                    format!(
                                        "{} — Part & 4-Edge PVC Banding Schedule ({} Items)",
                                        spec.module_code,
                                        spec.parts.len()
                                    )
                                } else {
                                    format!(
                                        "{} — Modül Parça & 4-Kenar PVC Bant Listesi ({} Kalem)",
                                        spec.module_code,
                                        spec.parts.len()
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(parts_hdr)
                                        .strong()
                                        .size(12.5_f32)
                                        .color(text_primary),
                                );
                                ui.add_space(4.0_f32);
                                egui::Grid::new("mod_drawing_parts_table")
                                    .striped(true)
                                    .num_columns(9)
                                    .spacing([12.0_f32, 5.0_f32])
                                    .show(ui, |ui| {
                                        for h in [
                                            "No",
                                            tr("Parça Adı", "Part Name"),
                                            tr("Malzeme", "Material"),
                                            tr("Kal.", "Thk."),
                                            tr("Kesim (mm)", "Cut (mm)"),
                                            tr("Adet", "Qty"),
                                            tr("4-Kenar PVC Bant", "4-Edge PVC Band"),
                                            tr("CNC İşlemleri", "CNC Operations"),
                                            tr("Not", "Note"),
                                        ] {
                                            ui.label(
                                                egui::RichText::new(h)
                                                    .strong()
                                                    .size(11.0_f32)
                                                    .color(accent_blue),
                                            );
                                        }
                                        ui.end_row();

                                        for row in &spec.parts {
                                            ui.label(
                                                egui::RichText::new(format!("#{}", row.balloon_no))
                                                    .strong()
                                                    .monospace()
                                                    .color(Color32::from_rgb(185, 28, 28)),
                                            );
                                            ui.label(
                                                egui::RichText::new(&row.name)
                                                    .strong()
                                                    .color(text_primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(&row.material)
                                                    .color(text_primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!("{:.0}mm", row.thickness))
                                                    .color(text_muted),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{:.1} × {:.1}",
                                                    row.cut_l, row.cut_w
                                                ))
                                                .strong()
                                                .monospace()
                                                .color(text_primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(format!("{}", row.qty))
                                                    .strong()
                                                    .color(text_primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(&row.band_summary)
                                                    .color(text_primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(&row.cnc_summary)
                                                    .color(text_muted),
                                            );
                                            ui.label(
                                                egui::RichText::new(&row.note)
                                                    .size(11.0_f32)
                                                    .color(text_muted),
                                            );
                                            ui.end_row();
                                        }
                                    });
                                });
                            });

                        ui.add_space(8.0_f32);

                        // Module Hardware Table
                        egui::Frame::new()
                            .fill(card_bg)
                            .stroke(Stroke::new(1.0_f32, border_col))
                            .corner_radius(CornerRadius::same(3))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(tbl_w - 20.0_f32);
                                ui.vertical(|ui| {
                                let hw_hdr = if is_en() {
                                    format!(
                                        "{} — Module Hardware & Accessories Schedule ({} Items)",
                                        spec.module_code,
                                        spec.hardware.len()
                                    )
                                } else {
                                    format!(
                                        "{} — Modül Aksesuar / Hırdavat Listesi ({} Kalem)",
                                        spec.module_code,
                                        spec.hardware.len()
                                    )
                                };
                                ui.label(
                                    egui::RichText::new(hw_hdr)
                                        .strong()
                                        .size(12.5_f32)
                                        .color(text_primary),
                                );
                                ui.add_space(4.0_f32);
                                if spec.hardware.is_empty() {
                                    ui.label(
                                        egui::RichText::new(tr(
                                            "Bu modül için tanımlı aksesuar bulunmuyor.",
                                            "No hardware items assigned to this module.",
                                        ))
                                        .color(text_muted),
                                    );
                                } else {
                                    let cur = match st.db.settings.currency.as_str() {
                                        "USD" => "$",
                                        "EUR" => "€",
                                        _ => "₺",
                                    };
                                    egui::Grid::new("mod_drawing_hw_table")
                                        .striped(true)
                                        .num_columns(5)
                                        .spacing([14.0_f32, 5.0_f32])
                                        .show(ui, |ui| {
                                            for h in [
                                                tr("Aksesuar Adı", "Hardware Item"),
                                                tr("Miktar", "Qty"),
                                                tr("Birim", "Unit"),
                                                tr("Birim Fiyat", "Unit Price"),
                                                tr("Toplam", "Total"),
                                            ] {
                                                ui.label(
                                                    egui::RichText::new(h)
                                                        .strong()
                                                        .size(11.0_f32)
                                                        .color(accent_blue),
                                                );
                                            }
                                            ui.end_row();

                                            let mut hw_total = 0.0_f32;
                                            for h in &spec.hardware {
                                                let line_tot = h.quantity * h.unit_price;
                                                hw_total += line_tot;
                                                let qty_txt = if (h.quantity - h.quantity.round()).abs() < 0.05 {
                                                    format!("{:.0}", h.quantity)
                                                } else {
                                                    format!("{:.2}", h.quantity)
                                                };
                                                ui.label(
                                                    egui::RichText::new(&h.name)
                                                        .color(text_primary),
                                                );
                                                ui.label(
                                                    egui::RichText::new(qty_txt)
                                                        .strong()
                                                        .color(text_primary),
                                                );
                                                ui.label(
                                                    egui::RichText::new(&h.unit)
                                                        .color(text_muted),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{}{:.0}", cur, h.unit_price))
                                                        .color(text_muted),
                                                );
                                                ui.label(
                                                    egui::RichText::new(format!("{}{:.0}", cur, line_tot))
                                                        .strong()
                                                        .color(text_primary),
                                                );
                                                ui.end_row();
                                            }
                                            ui.label(
                                                egui::RichText::new(tr(
                                                    "Modül Aksesuar Toplamı",
                                                    "Module Hardware Total",
                                                ))
                                                .strong()
                                                .color(text_primary),
                                            );
                                            ui.label("");
                                            ui.label("");
                                            ui.label("");
                                            ui.label(
                                                egui::RichText::new(format!("{}{:.0}", cur, hw_total))
                                                    .strong()
                                                    .color(accent_blue),
                                            );
                                            ui.end_row();
                                        });
                                }
                                });
                            });
                        });
                    });
            });
    });

    if let Some(msg) = toast_msg {
        st.notify(msg, now);
    }
}

pub fn render_quoting(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    st.ensure_bundle();
    ui.horizontal_wrapped(|ui| {
        ui.heading(tr(
            "Teklif, Maliyet Analizi & Üretime Al",
            "Quote, Cost Analysis & Send to Production",
        ));
        let room_cnt = st.active_project().map(|p| p.rooms.len()).unwrap_or(0);
        if room_cnt > 1 {
            ui.separator();
            let prev_scope = st.bom_all_rooms;
            ui.selectable_value(&mut st.bom_all_rooms, false, tr("Aktif Oda", "Active Room"));
            let all_lbl = if is_en() {
                format!("All Rooms ({})", room_cnt)
            } else {
                format!("Tüm Odalar ({})", room_cnt)
            };
            ui.selectable_value(&mut st.bom_all_rooms, true, all_lbl);
            if st.bom_all_rooms != prev_scope {
                st.mark_dirty();
                st.ensure_bundle();
            }
        }
    });
    ui.separator();

    // Non-blocking Amber Warning Banner when unmapped / out-of-stock / low-stock materials exist
    if !st.material_diagnostics.is_empty() {
        let mut unmapped_cnt = 0usize;
        let mut out_cnt = 0usize;
        let mut low_cnt = 0usize;
        let mut sample_names: Vec<String> = Vec::new();
        for d in &st.material_diagnostics {
            match &d.status {
                MaterialStatus::Unmapped { .. } => {
                    unmapped_cnt += 1;
                    if sample_names.len() < 3 {
                        sample_names.push(format!(
                            "{} ({})",
                            d.display_name,
                            tr("Eşleşmemiş", "Unmapped")
                        ));
                    }
                }
                MaterialStatus::OutOfStock { .. } => {
                    out_cnt += 1;
                    if sample_names.len() < 3 {
                        sample_names.push(format!(
                            "{} ({})",
                            d.display_name,
                            tr("Stok Yok", "Out of Stock")
                        ));
                    }
                }
                MaterialStatus::LowStock {
                    available_sheets,
                    required_sheets,
                } => {
                    low_cnt += 1;
                    if sample_names.len() < 3 {
                        sample_names.push(format!(
                            "{} ({} {:.0}/{})",
                            d.display_name,
                            tr("Stok", "Stock"),
                            available_sheets,
                            required_sheets
                        ));
                    }
                }
                MaterialStatus::Ok => {}
            }
        }

        let mut parts_txt = Vec::new();
        if unmapped_cnt > 0 {
            parts_txt.push(if is_en() {
                format!("{} unmapped", unmapped_cnt)
            } else {
                format!("{} eşleşmeyen", unmapped_cnt)
            });
        }
        if out_cnt > 0 {
            parts_txt.push(if is_en() {
                format!("{} out of stock", out_cnt)
            } else {
                format!("{} stoksuz", out_cnt)
            });
        }
        if low_cnt > 0 {
            parts_txt.push(if is_en() {
                format!("{} low stock", low_cnt)
            } else {
                format!("{} yetersiz stok", low_cnt)
            });
        }
        let extra = st
            .material_diagnostics
            .len()
            .saturating_sub(sample_names.len());
        let mut list_line = sample_names.join(" · ");
        if extra > 0 {
            list_line.push_str(&if is_en() {
                format!(" (+{} more)", extra)
            } else {
                format!(" (+{} diğer)", extra)
            });
        }

        let dark = ui.visuals().dark_mode;
        let (warn_bg, warn_brd, warn_title_col, warn_body_col) = if dark {
            (
                Color32::from_rgb(56, 36, 12),
                Color32::from_rgb(245, 158, 11),
                Color32::from_rgb(251, 191, 36),
                Color32::from_rgb(253, 230, 138),
            )
        } else {
            (
                Color32::from_rgb(255, 248, 230),
                Color32::from_rgb(217, 119, 6),
                Color32::from_rgb(146, 64, 14),
                Color32::from_rgb(120, 53, 15),
            )
        };
        let mut open_drawer = false;
        egui::Frame::group(ui.style())
            .fill(warn_bg)
            .stroke(Stroke::new(1.2_f32, warn_brd))
            .corner_radius(3.0_f32)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        let warn_hdr = if is_en() {
                            format!(
                                "! Material & Stock Alert: {} material(s) may affect quote accuracy",
                                parts_txt.join(", ")
                            )
                        } else {
                            format!(
                                "! Malzeme & Stok Uyarısı: {} malzeme teklif doğruluğunu etkileyebilir",
                                parts_txt.join(", ")
                            )
                        };
                        ui.colored_label(warn_title_col, egui::RichText::new(warn_hdr).strong());
                        if !list_line.is_empty() {
                            ui.colored_label(warn_body_col, list_line);
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(tr(
                                        "! Malzeme Eşleştirme Çekmecesini Aç",
                                        "! Open Material Reconciliation Drawer",
                                    ))
                                    .strong()
                                    .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(217, 119, 6)),
                            )
                            .clicked()
                        {
                            open_drawer = true;
                        }
                    });
                });
            });
        ui.add_space(6.0_f32);

        if open_drawer {
            st.show_material_drawer = true;
            st.active_tab = AppTab::Designer;
        }
    }

    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    let c = st.bundle.cost.clone();

    let mut save_needed = false;
    let mut approve_id: Option<String> = None;
    let mut rev_snap: Option<QuoteRevision> = None;
    let mut export_pdf_req = false;
    let mut export_web3d_req = false;
    let mut export_gltf_req = false;
    let mut export_raytrace_req = false;
    let mut export_field_pack_req = false;
    let mut export_accounting_req = false;
    let mut export_pack_req = false;
    let mut export_usdz_req = false;
    let mut export_vr_html_req = false;
    let mut export_approval_html_log: Option<ClientApprovalLog> = None;
    let mut export_approval_html_latest = false;
    let mut record_approval_req: Option<(String, String)> = None;

    let apv_form_id = egui::Id::new("quote_client_approval_form_v51");
    let mut apv_form: ClientApprovalFormState = ui
        .ctx()
        .data_mut(|d| d.get_temp::<ClientApprovalFormState>(apv_form_id).unwrap_or_default());
    if apv_form.client_name.trim().is_empty() {
        if let Some(prj) = st.active_project() {
            if let Some(acc) = st.db.accounts.iter().find(|a| a.id == prj.account_id) {
                apv_form.client_name = acc.name.clone();
            }
        }
    }

    // Cache 3-tier option quotes in egui temp data so UI stays 60+ FPS while always fresh on changes
    let tiered_quotes: Option<[OptionQuoteTier; 3]> = st.active_project().map(|prj| {
        let cache_key = (
            prj.id.clone(),
            prj.updated_at.clone(),
            c.grand_total.to_bits(),
            c.total_parts_count,
            st.nesting_mode as u8,
            st.lang.code().to_string(),
            st.db.settings.currency.clone(),
            st.db.settings.fx_eur_try.to_bits(),
            st.db.settings.fx_usd_try.to_bits(),
        );
        let mem_id = egui::Id::new("quote_tiered_options_cache_v4");
        type TierCache = (
            (String, String, u32, usize, u8, String, String, u32, u32),
            [OptionQuoteTier; 3],
        );
        let cached = ui
            .ctx()
            .data_mut(|d| d.get_temp::<TierCache>(mem_id))
            .and_then(|(k, tiers)| if k == cache_key { Some(tiers) } else { None });
        if let Some(tiers) = cached {
            tiers
        } else {
            let tiers = calculate_tiered_option_quotes(
                prj,
                &st.db.materials,
                &st.db.bands,
                &st.db.hardware,
                &st.db.settings,
                st.nesting_mode,
            );
            ui.ctx()
                .data_mut(|d| d.insert_temp(mem_id, (cache_key, tiers.clone())));
            tiers
        }
    });

    egui::ScrollArea::vertical()
        .id_salt("quoting_main_scroll")
        .show(ui, |ui| {
            // ---------------- 3-TIER OPTION QUOTES COMPARISON PANEL ----------------
            if let Some(ref tiers) = tiered_quotes {
                let dark = ui.visuals().dark_mode;
                let card_bg = if dark {
                    Color32::from_rgb(35, 40, 49)
                } else {
                    Color32::WHITE
                };
                let std_bg = if dark {
                    Color32::from_rgb(26, 46, 70)
                } else {
                    Color32::from_rgb(240, 247, 255)
                };
                let muted_col = if dark {
                    Color32::from_rgb(154, 165, 180)
                } else {
                    Color32::from_rgb(90, 101, 119)
                };
                let accents = [
                    if dark { Color32::from_rgb(148, 163, 184) } else { Color32::from_rgb(71, 85, 105) },
                    if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) },
                    if dark { Color32::from_rgb(245, 158, 11) } else { Color32::from_rgb(180, 83, 9) },
                ];
                ui.label(
                    egui::RichText::new(tr(
                        "Opsiyonlu Teklif Karşılaştırması (Ekonomik | Standart | Premium)",
                        "Tiered Option Quotes Comparison (Economic | Standard | Premium)",
                    ))
                    .strong()
                    .size(13.0),
                );
                ui.add_space(4.0_f32);
                ui.columns(3, |cols| {
                    for (idx, tier) in tiers.iter().enumerate() {
                        let col_ui = &mut cols[idx];
                        let is_mid = idx == 1;
                        let accent = accents[idx];
                        egui::Frame::group(col_ui.style())
                            .fill(if is_mid { std_bg } else { card_bg })
                            .stroke(Stroke::new(if is_mid { 1.5_f32 } else { 1.0_f32 }, accent))
                            .corner_radius(4.0_f32)
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(col_ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.colored_label(
                                        accent,
                                        egui::RichText::new(&tier.tier_name).strong().size(13.5),
                                    );
                                    if is_mid {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.colored_label(
                                                    accent,
                                                    egui::RichText::new(tr("Önerilen", "Recommended"))
                                                        .small()
                                                        .strong(),
                                                );
                                            },
                                        );
                                    }
                                });
                                ui.add_space(3.0_f32);
                                ui.colored_label(
                                    muted_col,
                                    egui::RichText::new(&tier.material_summary).size(11.0),
                                );
                                ui.colored_label(
                                    muted_col,
                                    egui::RichText::new(format!(
                                        "{}: {}",
                                        tr("Tezgah", "Countertop"),
                                        tier.countertop_summary
                                    ))
                                    .size(11.0),
                                );
                                ui.colored_label(
                                    muted_col,
                                    egui::RichText::new(format!(
                                        "{}: {}",
                                        tr("Donanım", "Hardware"),
                                        tier.hardware_brand.label()
                                    ))
                                    .size(11.0),
                                );
                                ui.separator();
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{}: {:.2} {}",
                                        tr("KDV Hariç", "Excl. VAT"),
                                        tier.subtotal,
                                        cur
                                    ))
                                    .size(11.0)
                                    .color(muted_col),
                                );
                                ui.colored_label(
                                    accent,
                                    egui::RichText::new(format!(
                                        "{:.2} {} ({})",
                                        tier.total_with_vat,
                                        cur,
                                        tr("KDV Dahil", "Incl. VAT")
                                    ))
                                    .strong()
                                    .size(15.5),
                                );
                            });
                    }
                });
                ui.add_space(8.0_f32);
                ui.separator();
            }

            ui.horizontal_top(|ui| {
        // Left: cost breakdown table
        ui.vertical(|ui| {
            ui.set_min_width(420.0_f32);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                egui::Grid::new("quote_cost_tbl")
                    .striped(true)
                    .spacing([24.0_f32, 5.0_f32])
                    .show(ui, |ui| {
                        ui.strong(tr("Maliyet Kalemi", "Cost Item"));
                        ui.strong(tr("Tutar", "Amount"));
                        ui.end_row();
                        ui.label(if is_en() {
                            format!("Sheet Materials ({} sheets)", c.total_sheets)
                        } else {
                            format!("Plaka Malzeme ({} adet)", c.total_sheets)
                        });
                        ui.label(format!("{:.2} {}", c.sheets_cost, cur));
                        ui.end_row();
                        ui.label(tr("Masif / Özel Paneller", "Solid Wood / Custom Panels"));
                        ui.label(format!("{:.2} {}", c.custom_solid_cost, cur));
                        ui.end_row();
                        ui.label(if is_en() {
                            format!("Countertop ({:.2} m)", c.countertop_meters)
                        } else {
                            format!("Tezgah ({:.2} mt)", c.countertop_meters)
                        });
                        ui.label(format!("{:.2} {}", c.countertop_cost, cur));
                        ui.end_row();
                        ui.label(if is_en() {
                            format!("PVC Edge Banding ({:.1} m)", c.total_edge_band_meters)
                        } else {
                            format!("PVC Kenar Bandı ({:.1} m)", c.total_edge_band_meters)
                        });
                        ui.label(format!("{:.2} {}", c.edge_band_cost, cur));
                        ui.end_row();
                        ui.label(tr("Hırdavat & Bağlantı", "Hardware & Fasteners"));
                        ui.label(format!("{:.2} {}", c.hardware_cost, cur));
                        ui.end_row();
                        ui.label(tr("İşçilik", "Labor"));
                        ui.label(format!("{:.2} {}", c.labor_cost, cur));
                        ui.end_row();
                        ui.label(tr("Montaj", "Assembly"));
                        ui.label(format!("{:.2} {}", c.assembly_cost, cur));
                        ui.end_row();
                        ui.label(tr("Nakliye", "Delivery"));
                        ui.label(format!("{:.2} {}", c.delivery_cost, cur));
                        ui.end_row();
                        ui.strong(tr("Ara Maliyet", "Subtotal Cost"));
                        ui.strong(format!("{:.2} {}", c.subtotal_cost, cur));
                        ui.end_row();
                        ui.label(if is_en() {
                            format!("Profit Margin ({:.0}%)", c.profit_margin_pct)
                        } else {
                            format!("Kâr Marjı (%{:.0})", c.profit_margin_pct)
                        });
                        ui.label(format!("{:.2} {}", c.profit_amount, cur));
                        ui.end_row();
                        ui.label(tr("KDV Hariç Net Toplam", "Net Total (Excl. VAT)"));
                        ui.label(format!("{:.2} {}", c.net_total, cur));
                        ui.end_row();
                        ui.label(if is_en() {
                            format!("VAT ({:.0}%)", c.vat_rate_pct)
                        } else {
                            format!("KDV (%{:.0})", c.vat_rate_pct)
                        });
                        ui.label(format!("{:.2} {}", c.vat_amount, cur));
                        ui.end_row();
                        let grand_col = if ui.visuals().dark_mode {
                            Color32::from_rgb(245, 158, 11)
                        } else {
                            Color32::from_rgb(0, 103, 192)
                        };
                        ui.colored_label(
                            grand_col,
                            egui::RichText::new(tr("GENEL TOPLAM", "GRAND TOTAL")).strong(),
                        );
                        ui.colored_label(
                            grand_col,
                            egui::RichText::new(format!("{:.2} {}", c.grand_total, cur)).strong(),
                        );
                        ui.end_row();
                    });
            });
        });

        ui.separator();

        // Right: params & actions
        ui.vertical(|ui| {
            ui.set_min_width(340.0_f32);
            if let Some(p) = st.active_project_mut() {
                egui::Grid::new("quote_params")
                    .num_columns(2)
                    .spacing([8.0_f32, 5.0_f32])
                    .show(ui, |ui| {
                        ui.label(tr("Kâr Marjı (%):", "Profit Margin (%):"));
                        save_needed |= ui
                            .add(
                                egui::DragValue::new(&mut p.profit_margin_pct).range(0.0..=200.0),
                            )
                            .changed();
                        ui.end_row();
                        ui.label(tr("KDV (%):", "VAT (%):"));
                        save_needed |= ui
                            .add(egui::DragValue::new(&mut p.vat_rate_pct).range(0.0..=40.0))
                            .changed();
                        ui.end_row();
                        ui.label(tr("Montaj Ücreti:", "Assembly Fee:"));
                        save_needed |= ui
                            .add(
                                egui::DragValue::new(&mut p.assembly_cost)
                                    .range(0.0..=100000.0)
                                    .speed(100.0),
                            )
                            .changed();
                        ui.end_row();
                        ui.label(tr("Nakliye Ücreti:", "Delivery Fee:"));
                        save_needed |= ui
                            .add(
                                egui::DragValue::new(&mut p.delivery_cost)
                                    .range(0.0..=100000.0)
                                    .speed(100.0),
                            )
                            .changed();
                        ui.end_row();
                    });
                ui.label(tr("Teklif Notları:", "Quote Notes:"));
                save_needed |= ui
                    .add(
                        egui::TextEdit::multiline(&mut p.extra_notes)
                            .desired_rows(3)
                            .desired_width(320.0_f32),
                    )
                    .changed();
            }
            if st.active_project().is_some() {
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(tr("Teklif PDF Oluştur", "Export Quote PDF"))
                        .clicked()
                    {
                        export_pdf_req = true;
                    }
                    if let Some(p) = st.active_project_mut() {
                        if ui.button(tr("Revizyon Kaydet", "Save Revision")).clicked() {
                            p.revision += 1;
                            rev_snap = Some(QuoteRevision {
                                id: gen_id("rev"),
                                project_id: p.id.clone(),
                                revision_number: p.revision,
                                grand_total: c.grand_total,
                                created_at: today_iso(),
                            });
                            save_needed = true;
                        }
                    }
                });

                ui.add_space(4.0_f32);
                ui.horizontal_wrapped(|ui| {
                    let web_btn_bg = if ui.visuals().dark_mode {
                        Color32::from_rgb(0, 120, 215)
                    } else {
                        Color32::from_rgb(0, 103, 192)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "İnteraktif 3D Web Teklif (HTML)",
                                    "Interactive 3D Web Quote (HTML)",
                                ))
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(web_btn_bg),
                        )
                        .on_hover_text(tr(
                            "Müşterinin tarayıcısında internetsiz açabileceği 3D dönen mutfak & canlı teklif HTML dosyası",
                            "Self-contained offline HTML5 3D client presentation with orbit, door open slider & live quote",
                        ))
                        .clicked()
                    {
                        export_web3d_req = true;
                    }
                    if ui
                        .button(tr(
                            "3D Sahne Dışa Aktar (.gltf)",
                            "Export 3D Scene (.gltf)",
                        ))
                        .on_hover_text(tr(
                            "Blender, Twinmotion, Unreal ve web görüntüleyiciler için standart glTF 2.0 3D sahne",
                            "Standards-compliant glTF 2.0 3D scene for Blender, Twinmotion, Unreal, and web viewers",
                        ))
                        .clicked()
                    {
                        export_gltf_req = true;
                    }
                    if ui
                        .button(tr(
                            "AR / Apple USDZ (.usdz)",
                            "AR / Apple USDZ (.usdz)",
                        ))
                        .on_hover_text(tr(
                            "iPhone/iPad Quick Look AR ve Reality Composer için 1:1 ölçekli Apple USDZ paketi",
                            "1:1 scale Apple USDZ package for iPhone/iPad Quick Look AR and Reality Composer",
                        ))
                        .clicked()
                    {
                        export_usdz_req = true;
                    }
                    if ui
                        .button(tr(
                            "1:1 VR Gezinti (HTML)",
                            "1:1 VR Walkthrough (HTML)",
                        ))
                        .on_hover_text(tr(
                            "1.65 m göz yüksekliğinde WASD, mobil joystick ve Stereo VR destekli çevrimdışı 1:1 gezinti",
                            "Offline WebGL 1:1 walkthrough at 1.65 m eye height with WASD, mobile virtual joystick & Stereo VR",
                        ))
                        .clicked()
                    {
                        export_vr_html_req = true;
                    }
                });

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    let lock_btn_bg = if ui.visuals().dark_mode {
                        Color32::from_rgb(13, 148, 136)
                    } else {
                        Color32::from_rgb(15, 118, 110)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "Müşteri Dijital Onay & Kilitle",
                                    "Record Client Approval & Lock",
                                ))
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(lock_btn_bg),
                        )
                        .on_hover_text(tr(
                            "Aktif teklif revizyonu ve tutarı için FNV-1a dijital mühürlü müşteri onay kaydı oluşturur",
                            "Records a deterministic FNV-1a version-locked digital sign-off for the active revision and quote total",
                        ))
                        .clicked()
                    {
                        apv_form.open = !apv_form.open;
                    }
                    if ui
                        .button(tr("Onay Paketi (HTML)", "Approval Package (HTML)"))
                        .on_hover_text(tr(
                            "QR mühürlü, yazdırılabilir ve imzaya hazır müşteri onay paketi HTML belgesi kaydet",
                            "Export printable QR-sealed Client Approval Package HTML document with signature blocks",
                        ))
                        .clicked()
                    {
                        export_approval_html_latest = true;
                    }
                });

                if apv_form.open {
                    ui.add_space(4.0);
                    egui::Frame::group(ui.style())
                        .corner_radius(3.0_f32)
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            egui::Grid::new("quote_apv_inline_grid")
                                .num_columns(2)
                                .spacing([6.0, 4.0])
                                .show(ui, |ui| {
                                    ui.label(tr("Müşteri Adı:", "Client Name:"));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut apv_form.client_name)
                                            .desired_width(210.0)
                                            .hint_text(tr("Ad Soyad / Firma", "Full Name / Company")),
                                    );
                                    ui.end_row();
                                    ui.label(tr("Onay Notu:", "Approval Notes:"));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut apv_form.notes)
                                            .desired_width(210.0)
                                            .hint_text(tr("Renk, teslimat, kapora notu...", "Color, delivery, deposit note...")),
                                    );
                                    ui.end_row();
                                });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let can_save = !apv_form.client_name.trim().is_empty();
                                if ui
                                    .add_enabled(
                                        can_save,
                                        egui::Button::new(
                                            egui::RichText::new(tr("Onayı Kaydet & Kilitle", "Save & Lock Approval"))
                                                .strong(),
                                        ),
                                    )
                                    .clicked()
                                {
                                    record_approval_req = Some((
                                        apv_form.client_name.trim().to_string(),
                                        apv_form.notes.trim().to_string(),
                                    ));
                                    apv_form.open = false;
                                }
                                if ui.small_button(tr("İptal", "Cancel")).clicked() {
                                    apv_form.open = false;
                                }
                            });
                        });
                }

                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(tr(
                            "Stüdyo Raytrace Render (PNG)",
                            "Studio Raytrace Render (PNG)",
                        ))
                        .on_hover_text(tr(
                            "Yerleşik saf-Rust ışın izleyici ile 800×480 (2x MSAA) stüdyo render PNG kaydet",
                            "Render an 800×480 (2 samples) studio raytraced PNG with the built-in pure-Rust raytracer",
                        ))
                        .clicked()
                    {
                        export_raytrace_req = true;
                    }
                    if ui
                        .button(tr(
                            "Montaj Saha Paketi (Mobil HTML)",
                            "Installer Field Pack (Mobile HTML)",
                        ))
                        .on_hover_text(tr(
                            "Montaj ekibi için çevrimdışı, mobil uyumlu işaretlenebilir kontrol listesi HTML dosyası",
                            "Offline mobile-responsive installer checklist HTML with module order, rough-ins & hardware counts",
                        ))
                        .clicked()
                    {
                        export_field_pack_req = true;
                    }
                    if ui
                        .button(tr(
                            "Muhasebe / e-Fatura (JSON)",
                            "Accounting / E-Invoice (JSON)",
                        ))
                        .on_hover_text(tr(
                            "ERP ve e-Fatura sistemleri için UBL-TR 2.1 yapılandırılmış muhasebe JSON çıktısı",
                            "Structured UBL-TR 2.1 accounting / e-invoice JSON export for ERP connectors",
                        ))
                        .clicked()
                    {
                        export_accounting_req = true;
                    }
                });

                ui.separator();

                let prod_gate_ok = render_material_safety_gate(ui, st, "quote_prod_safety_gate");
                if !prod_gate_ok {
                    ui.add_space(4.0_f32);
                }
                let gate_tip = tr(
                    "Eşleşmeyen veya stoksuz malzemeler var. Önce malzemeleri çözümleyin ya da yukarıdaki onay kutusunu işaretleyin.",
                    "Unmapped or out-of-stock materials detected. Resolve them first or check the override box above.",
                );

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            prod_gate_ok,
                            egui::Button::new(tr(
                                "Atölye Paketi Dışa Aktar",
                                "Export Workshop Pack",
                            )),
                        )
                        .on_disabled_hover_text(gate_tip)
                        .clicked()
                    {
                        export_pack_req = true;
                    }
                    if let Some(pid) = st.active_project().map(|p| p.id.clone()) {
                        if ui
                            .add_enabled(
                                prod_gate_ok,
                                egui::Button::new(
                                    egui::RichText::new(tr(
                                        "Üretime Gönder & Stoktan Düş",
                                        "Approve & Send to Production",
                                    ))
                                    .strong()
                                    .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(16, 124, 65)),
                            )
                            .on_disabled_hover_text(gate_tip)
                            .clicked()
                        {
                            approve_id = Some(pid);
                        }
                    }
                });
            }
        });
    });

    if !st.db.revisions.is_empty() {
        ui.separator();
        ui.strong(tr("Teklif Revizyon Geçmişi", "Quote Revision History"));
        let active_pid = st.active_project().map(|p| p.id.clone()).unwrap_or_default();
        let mut proj_revs: Vec<&QuoteRevision> = st
            .db
            .revisions
            .iter()
            .filter(|r| r.project_id == active_pid)
            .collect();
        if proj_revs.len() < 2 {
            proj_revs = st.db.revisions.iter().collect();
        }
        proj_revs.sort_by_key(|r| r.revision_number);

        if proj_revs.len() >= 2 {
            let rev_a = proj_revs[proj_revs.len() - 2];
            let rev_b = proj_revs[proj_revs.len() - 1];
            let diff = diff_revisions(rev_a, rev_b);
            let dark = ui.visuals().dark_mode;
            let delta_col = if diff.price_delta > 0.01 {
                if dark {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::from_rgb(196, 43, 28)
                }
            } else if diff.price_delta < -0.01 {
                if dark {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(16, 124, 16)
                }
            } else {
                ui.visuals().text_color()
            };
            let diff_bg = if dark {
                Color32::from_rgb(36, 40, 48)
            } else {
                Color32::from_rgb(248, 250, 252)
            };
            let diff_brd = if dark {
                Color32::from_rgb(63, 70, 82)
            } else {
                Color32::from_rgb(203, 213, 225)
            };
            egui::Frame::group(ui.style())
                .fill(diff_bg)
                .stroke(Stroke::new(1.0_f32, diff_brd))
                .corner_radius(3.0_f32)
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(tr("Revizyon Farkı:", "Revision Diff:"));
                        ui.label(format!("{} -> {}", diff.rev_a_label, diff.rev_b_label));
                        ui.separator();
                        ui.colored_label(
                            delta_col,
                            egui::RichText::new(format!("{:+.2} {}", diff.price_delta, cur))
                                .strong(),
                        );
                    });
                    for line in &diff.details {
                        ui.label(egui::RichText::new(format!("• {}", line)).small());
                    }
                });
        }

        for r in &st.db.revisions {
            ui.label(format!(
                "Rev.{} — {:.2} {} ({})",
                r.revision_number, r.grand_total, cur, r.created_at
            ));
        }
    }

    let active_pid_apv = st.active_project().map(|p| p.id.clone()).unwrap_or_default();
    let proj_approvals: Vec<ClientApprovalLog> = st
        .db
        .approval_logs
        .iter()
        .filter(|a| a.project_id == active_pid_apv)
        .cloned()
        .collect();
    if !proj_approvals.is_empty() {
        ui.separator();
        ui.strong(tr(
            "Müşteri Dijital Onay Geçmişi (Sürüm Kilitli)",
            "Client Digital Approval Sign-Off History (Version-Locked)",
        ));
        egui::Grid::new("quote_approval_history_grid")
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                for hdr in [
                    tr("Rev.", "Rev."),
                    tr("Müşteri", "Client"),
                    tr("Kilitlenen Tutar", "Locked Total"),
                    tr("Tarih", "Signed At"),
                    tr("Dijital Mühür", "Digital Seal"),
                    tr("Belge", "Document"),
                ] {
                    ui.strong(hdr);
                }
                ui.end_row();
                for log in proj_approvals.iter().rev() {
                    ui.label(format!("Rev.{}", log.revision_no));
                    ui.label(&log.client_name);
                    ui.label(format!("{:.2} {}", log.locked_total, log.currency));
                    ui.label(&log.signed_at);
                    ui.monospace(&log.approval_hash);
                    if ui.small_button(tr("HTML", "HTML")).clicked() {
                        export_approval_html_log = Some(log.clone());
                    }
                    ui.end_row();
                }
            });
    }
        });

    ui.ctx().data_mut(|d| d.insert_temp(apv_form_id, apv_form));

    if let Some((client_name, notes)) = record_approval_req {
        if let Some(p) = st.active_project().cloned() {
            let rec = st.db.record_client_approval(
                &p.id,
                p.revision.max(1) as usize,
                &client_name,
                c.grand_total,
                &st.db.settings.currency.clone(),
                &notes,
            );
            st.save_active_project();
            let msg = if is_en() {
                format!("Client approval locked ({}) — Seal: {}", rec.client_name, rec.approval_hash)
            } else {
                format!("Müşteri onayı kilitlendi ({}) — Mühür: {}", rec.client_name, rec.approval_hash)
            };
            st.notify(msg, now);
        }
    }
    if export_approval_html_latest {
        if let Some(p) = st.active_project().cloned() {
            let log = st
                .db
                .approval_logs
                .iter()
                .rev()
                .find(|a| a.project_id == p.id)
                .cloned()
                .unwrap_or_else(|| {
                    let cname = st
                        .db
                        .accounts
                        .iter()
                        .find(|a| a.id == p.account_id)
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| tr("Müşteri", "Client").to_string());
                    let rev_no = p.revision.max(1) as usize;
                    let hash = AppDatabase::compute_approval_hash(
                        &p.id,
                        rev_no,
                        &cname,
                        c.grand_total,
                        &st.db.settings.currency,
                        &p.extra_notes,
                    );
                    ClientApprovalLog {
                        id: "preview".into(),
                        project_id: p.id.clone(),
                        revision_no: rev_no,
                        client_name: cname,
                        signed_at: today_iso(),
                        locked_total: c.grand_total,
                        currency: st.db.settings.currency.clone(),
                        approval_hash: hash,
                        notes: p.extra_notes.clone(),
                    }
                });
            export_approval_html_log = Some(log);
        }
    }
    if let Some(log) = export_approval_html_log {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_Rev{}_onay_paketi.html", p.code.to_lowercase(), log.revision_no);
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("HTML", &["html", "htm"])
                .save_file()
            {
                let html = build_client_approval_package_html(&p, &st.bundle.cost, &log, &st.db.settings);
                let ok = std::fs::write(&path, html).is_ok();
                st.notify(
                    if ok {
                        tr("Müşteri Onay Paketi (HTML) kaydedildi.", "Client Approval Package (HTML) saved.")
                    } else {
                        tr("Onay paketi yazılamadı.", "Failed to write approval package HTML.")
                    },
                    now,
                );
            }
        }
    }
    if export_usdz_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_ar.usdz", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("Apple AR USDZ", &["usdz"])
                .save_file()
            {
                let bytes = export_room_usdz_bytes(&p.design, &st.db.materials, &st.db.hardware);
                let ok = std::fs::write(&path, bytes).is_ok();
                st.notify(
                    if ok {
                        tr("AR / Apple USDZ (.usdz) paketi dışa aktarıldı.", "AR / Apple USDZ (.usdz) exported.")
                    } else {
                        tr("USDZ dosyası yazılamadı.", "Failed to write USDZ file.")
                    },
                    now,
                );
            }
        }
    }
    if export_vr_html_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_vr_gezinti.html", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("HTML", &["html", "htm"])
                .save_file()
            {
                let html = export_vr_walkthrough_html(&p, &st.db.materials, &st.db.hardware);
                let ok = std::fs::write(&path, html).is_ok();
                st.notify(
                    if ok {
                        tr("1:1 VR Gezinti (HTML) kaydedildi.", "1:1 VR Walkthrough (HTML) saved.")
                    } else {
                        tr("VR Gezinti HTML yazılamadı.", "Failed to write VR Walkthrough HTML.")
                    },
                    now,
                );
            }
        }
    }

    if export_pack_req {
        trigger_workshop_pack_export(st, now);
    }
    if export_raytrace_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_raytrace_studio.png", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("PNG Image", &["png"])
                .save_file()
            {
                match render_studio_raytrace_png(
                    &p.design,
                    &st.db.materials,
                    &st.db.hardware,
                    800,
                    480,
                    2,
                )
                .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| format!("IO: {}", e)))
                {
                    Ok(()) => st.notify(
                        tr(
                            "Stüdyo Raytrace Render (800×480 PNG) kaydedildi.",
                            "Studio Raytrace Render (800×480 PNG) saved.",
                        ),
                        now,
                    ),
                    Err(e) => st.notify(
                        format!("{}: {}", tr("Render hatası", "Render failed"), e),
                        now,
                    ),
                }
            }
        }
    }
    if export_field_pack_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_montaj_saha_paketi.html", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("HTML", &["html", "htm"])
                .save_file()
            {
                let html = build_installer_field_pack_html(&p, &st.db.materials, &st.db.hardware);
                let ok = std::fs::write(&path, html).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "Montaj Saha Paketi (Mobil HTML) kaydedildi.",
                            "Installer Field Pack (Mobile HTML) saved.",
                        )
                    } else {
                        tr("Saha paketi yazılamadı.", "Failed to write Field Pack HTML.")
                    },
                    now,
                );
            }
        }
    }
    if export_accounting_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_muhasebe_ubl.json", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("JSON", &["json"])
                .save_file()
            {
                let ubl = export_accounting_ubl_json(&p, &st.bundle.cost, &st.db.settings);
                let ok = std::fs::write(&path, ubl).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "Muhasebe / e-Fatura (UBL-TR JSON) dışa aktarıldı.",
                            "Accounting / E-Invoice (UBL-TR JSON) exported.",
                        )
                    } else {
                        tr(
                            "Muhasebe JSON yazılamadı.",
                            "Failed to write accounting JSON.",
                        )
                    },
                    now,
                );
            }
        }
    }
    if export_web3d_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_3d_sunum.html", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("HTML", &["html", "htm"])
                .save_file()
            {
                let html = export_interactive_web3d_html(
                    &p,
                    &st.db.materials,
                    &st.db.hardware,
                    &st.bundle.cost,
                );
                let ok = std::fs::write(&path, html).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "İnteraktif 3D Web Teklif (HTML) kaydedildi.",
                            "Interactive 3D Web Quote (HTML) saved.",
                        )
                    } else {
                        tr("3D Web HTML yazılamadı.", "Failed to write 3D Web HTML.")
                    },
                    now,
                );
            }
        }
    }
    if export_gltf_req {
        if let Some(p) = st.active_project().cloned() {
            let def_name = format!("{}_3d_sahne.gltf", p.code.to_lowercase());
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(def_name)
                .add_filter("glTF 2.0", &["gltf"])
                .save_file()
            {
                let gltf_json = export_room_gltf(&p.design, &st.db.materials, &st.db.hardware);
                let ok = std::fs::write(&path, gltf_json).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "3D Sahne (.gltf 2.0) dışa aktarıldı.",
                            "3D Scene (.gltf 2.0) exported.",
                        )
                    } else {
                        tr("glTF dosyası yazılamadı.", "Failed to write glTF file.")
                    },
                    now,
                );
            }
        }
    }
    if export_pdf_req {
        if let Some(p) = st.active_project() {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name(format!("{}_Rev{}.pdf", p.code, p.revision))
                .add_filter("PDF", &["pdf"])
                .save_file()
            {
                let pdf_bytes = export_quote_pdf(p, &st.bundle, &st.db.settings);
                let ok = std::fs::write(&path, pdf_bytes).is_ok();
                st.notify(
                    if ok {
                        tr(
                            "Teklif PDF (Saf Rust) kaydedildi.",
                            "Quote PDF (Pure Rust) saved.",
                        )
                    } else {
                        tr("PDF yazılamadı.", "Failed to write PDF.")
                    },
                    now,
                );
            }
        }
    }
    if let Some(r) = rev_snap {
        st.db.add_revision(&r);
        let msg = if is_en() {
            format!("Archived Rev.{}.", r.revision_number)
        } else {
            format!("Rev.{} arşivlendi.", r.revision_number)
        };
        st.notify(msg, now);
    }
    if save_needed {
        st.save_active_project();
    }
    if let Some(pid) = approve_id {
        if let Some((ded, po)) = st.db.approve_and_send_to_production(&pid, st.nesting_mode) {
            let msg = match po {
                Some(code) => {
                    if is_en() {
                        format!(
                            "Sent to production! {} stock item(s) deducted. Purchase order {} created for shortages.",
                            ded, code
                        )
                    } else {
                        format!(
                            "Üretime alındı! {} kalem stok düştü. Eksik için {} açıldı.",
                            ded, code
                        )
                    }
                }
                None => {
                    if is_en() {
                        format!(
                            "Sent to production! {} stock item(s) deducted.",
                            ded
                        )
                    } else {
                        format!("Üretime alındı! {} kalem stoktan düşüldü.", ded)
                    }
                }
            };
            st.notify(msg, now);
        }
    }
}
