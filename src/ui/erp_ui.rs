use super::app_state::AppState;
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::community_library::{import_material_swatch_png, rgb_to_hex};
use crate::core::i18n::{is_en, tr, AppLang};
use crate::core::report_export::compute_low_stock_alerts;
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use eframe::egui::{self, Color32};

fn render_low_stock_alerts_panel(
    ui: &mut egui::Ui,
    st: &mut AppState,
    now: f64,
    id_salt: &str,
) {
    st.ensure_bundle();
    let alerts = compute_low_stock_alerts(&st.bundle, &st.db.materials, &st.db.hardware);
    if alerts.is_empty() {
        return;
    }

    let dark = ui.visuals().dark_mode;
    let (bg, brd, hdr_col, txt_col, btn_bg) = if dark {
        (
            Color32::from_rgb(56, 36, 12),
            Color32::from_rgb(245, 158, 11),
            Color32::from_rgb(251, 191, 36),
            Color32::from_rgb(253, 230, 138),
            Color32::from_rgb(217, 119, 6),
        )
    } else {
        (
            Color32::from_rgb(255, 248, 230),
            Color32::from_rgb(217, 119, 6),
            Color32::from_rgb(146, 64, 14),
            Color32::from_rgb(120, 53, 15),
            Color32::from_rgb(180, 83, 9),
        )
    };

    let prj_code = st
        .active_project()
        .map(|p| p.code.clone())
        .unwrap_or_else(|| "PRJ".to_string());
    let mut create_po_clicked = false;

    egui::Frame::group(ui.style())
        .fill(bg)
        .stroke(egui::Stroke::new(1.2_f32, brd))
        .corner_radius(3.0_f32)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    hdr_col,
                    egui::RichText::new(if is_en() {
                        format!(
                            "! Low-Stock Reorder Alerts for {} ({} item(s))",
                            prj_code,
                            alerts.len()
                        )
                    } else {
                        format!(
                            "! {} İçin Kritik Stok / Sipariş Uyarıları ({} kalem)",
                            prj_code,
                            alerts.len()
                        )
                    })
                    .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(tr(
                                    "Eksikler İçin Sipariş Oluştur",
                                    "Create PO for Shortages",
                                ))
                                .strong()
                                .color(Color32::WHITE),
                            )
                            .fill(btn_bg),
                        )
                        .clicked()
                    {
                        create_po_clicked = true;
                    }
                });
            });
            ui.add_space(3.0_f32);
            egui::Grid::new(id_salt)
                .striped(true)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    for a in alerts.iter().take(6) {
                        ui.colored_label(txt_col, &a.item_name);
                        ui.colored_label(
                            txt_col,
                            if is_en() {
                                format!(
                                    "Req: {:.1} | Stock: {:.1} | Deficit: {:.1} {}",
                                    a.required_qty, a.stock_qty, a.deficit_qty, a.unit
                                )
                            } else {
                                format!(
                                    "Gerekli: {:.1} | Stok: {:.1} | Eksik: {:.1} {}",
                                    a.required_qty, a.stock_qty, a.deficit_qty, a.unit
                                )
                            },
                        );
                        ui.end_row();
                    }
                });
        });
    ui.add_space(6.0_f32);

    if create_po_clicked {
        let mut items: Vec<PurchaseOrderItem> = Vec::new();
        let mut po_total = 0.0_f32;
        for a in &alerts {
            let (item_type, unit_price) = if let Some(m) =
                st.db.materials.iter().find(|m| m.id == a.item_id)
            {
                (0, m.purchase_price)
            } else if let Some(h) = st.db.hardware.iter().find(|h| h.id == a.item_id) {
                (2, h.purchase_price)
            } else {
                (0, 0.0)
            };
            po_total += a.deficit_qty * unit_price;
            items.push(PurchaseOrderItem {
                item_type,
                item_id: a.item_id.clone(),
                item_name: a.item_name.clone(),
                quantity: a.deficit_qty,
                unit: a.unit.clone(),
                unit_price,
            });
        }
        let code = format!("SAT-2026-{:03}", st.db.orders.len() + 1);
        let sup_id = st
            .db
            .accounts
            .iter()
            .find(|a| a.acc_type >= 1)
            .map(|a| a.id.clone())
            .unwrap_or_default();
        let prj_id = st
            .active_project()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let po = PurchaseOrder {
            id: gen_id("po"),
            code: code.clone(),
            supplier_id: sup_id,
            project_id: prj_id,
            status: 0,
            items,
            total_amount: po_total,
            created_at: today_iso(),
            note: format!(
                "{} {}",
                prj_code,
                tr("eksik stok otomatik siparişi", "low-stock reorder PO")
            ),
        };
        st.db.upsert_po(&po);
        let msg = if is_en() {
            format!("Created purchase order {} for {} missing item(s).", code, alerts.len())
        } else {
            format!("{} eksik kalem için {} siparişi oluşturuldu.", alerts.len(), code)
        };
        st.notify(msg, now);
    }
}

pub fn render_dashboard(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr(
        "Atölye Özeti & İş Emirleri",
        "Workshop Dashboard & Work Orders",
    ));
    ui.separator();
    let income: f32 = st
        .db
        .cash
        .iter()
        .filter(|c| c.tx_type == 0 && c.status == 0)
        .map(|c| c.amount)
        .sum();
    let expense: f32 = st
        .db
        .cash
        .iter()
        .filter(|c| c.tx_type == 1 && c.status == 0)
        .map(|c| c.amount)
        .sum();
    let low_stock = st
        .db
        .materials
        .iter()
        .filter(|m| m.stock_qty <= m.min_stock_qty)
        .count()
        + st
            .db
            .hardware
            .iter()
            .filter(|h| h.stock_qty <= h.min_stock_qty)
            .count();

    let dark = ui.visuals().dark_mode;
    let blue = if dark {
        Color32::from_rgb(76, 194, 255)
    } else {
        Color32::from_rgb(0, 103, 192)
    };
    let amber = if dark {
        Color32::from_rgb(245, 158, 11)
    } else {
        Color32::from_rgb(180, 83, 9)
    };
    let green = if dark {
        Color32::from_rgb(52, 211, 153)
    } else {
        Color32::from_rgb(16, 124, 16)
    };
    let red = if dark {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(196, 43, 28)
    };
    let muted = if dark {
        Color32::from_rgb(154, 165, 180)
    } else {
        Color32::from_rgb(90, 101, 119)
    };
    let card_bg = if dark {
        Color32::from_rgb(38, 41, 48)
    } else {
        Color32::WHITE
    };
    let card_brd = if dark {
        Color32::from_rgb(63, 70, 82)
    } else {
        Color32::from_rgb(200, 205, 213)
    };
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };

    let low_stock_val = if is_en() {
        format!("{} items", low_stock)
    } else {
        format!("{} kalem", low_stock)
    };

    ui.horizontal_wrapped(|ui| {
        for (lbl, val, col) in [
            (
                tr("Aktif Proje", "Active Projects"),
                format!("{}", st.db.projects.len()),
                blue,
            ),
            (
                tr("İş Emri", "Work Orders"),
                format!("{}", st.db.work_orders.len()),
                amber,
            ),
            (
                tr("Kasa Net", "Net Cash"),
                format!("{:.0} {}", income - expense, cur),
                green,
            ),
            (
                tr("Kritik Stok", "Low Stock"),
                low_stock_val,
                if low_stock > 0 { red } else { muted },
            ),
        ] {
            egui::Frame::group(ui.style())
                .fill(card_bg)
                .stroke(egui::Stroke::new(1.0_f32, card_brd))
                .corner_radius(3.0_f32)
                .show(ui, |ui| {
                    ui.set_min_width(170.0);
                    ui.label(egui::RichText::new(lbl).color(muted));
                    ui.colored_label(col, egui::RichText::new(val).size(20.0).strong());
                });
        }
    });
    ui.separator();

    if ui
        .button(tr(
            "+ Yeni Mutfak Projesi Oluştur",
            "+ Create New Kitchen Project",
        ))
        .clicked()
    {
        let mut design = RoomDesign {
            width: 3800.0,
            depth: 3200.0,
            height: 2700.0,
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset(
            &gen_id("cab"),
            CabinetCategory::Base,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        let prj = ProjectRecord {
            id: gen_id("prj"),
            code: format!("PRJ-2026-{:03}", st.db.projects.len() + 1),
            title: tr("Yeni L-Mutfak Projesi", "New L-Kitchen Project").into(),
            account_id: st
                .db
                .accounts
                .first()
                .map(|a| a.id.clone())
                .unwrap_or_default(),
            status: "taslak".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: st.db.settings.default_profit_margin,
            vat_rate_pct: st.db.settings.default_vat_rate,
            labor_cost: 0.0,
            assembly_cost: st.db.settings.default_assembly_fee,
            delivery_cost: st.db.settings.default_delivery_fee,
            extra_notes: String::new(),
            grand_total: 0.0,
            created_at: today_iso(),
            updated_at: today_iso(),
        };
        st.db.upsert_project(&prj);
        st.active_project_idx = st.db.projects.len().saturating_sub(1);
        st.mark_dirty();
        let msg = if is_en() {
            format!("Created {}.", prj.code)
        } else {
            format!("{} oluşturuldu.", prj.code)
        };
        st.notify(msg, now);
    }

    ui.separator();
    ui.strong(tr(
        "Atölye Kapasite & Teslimat Çizelgesi",
        "Workshop Capacity & Delivery Schedule",
    ));
    let stages = [
        tr("Kesim", "Cutting"),
        tr("Bantlama", "Edge Banding"),
        tr("CNC Delik", "CNC Drilling"),
        tr("Montaj", "Assembly"),
        tr("Teslim", "Delivered"),
    ];
    {
        let total_wo = st.db.work_orders.len();
        let mut stage_counts = [0usize; 5];
        let mut next_due: Option<&str> = None;
        for wo in &st.db.work_orders {
            let s_idx = (wo.stage as usize).min(4);
            stage_counts[s_idx] += 1;
            if s_idx < 4 && !wo.due_date.trim().is_empty() {
                next_due = match next_due {
                    Some(cur_d) if cur_d <= wo.due_date.as_str() => Some(cur_d),
                    _ => Some(wo.due_date.as_str()),
                };
            }
        }
        let delivered_cnt = stage_counts[4];
        let active_cnt = total_wo.saturating_sub(delivered_cnt);
        let completion_ratio = if total_wo > 0 {
            delivered_cnt as f32 / total_wo as f32
        } else {
            0.0_f32
        };

        egui::Frame::group(ui.style())
            .fill(card_bg)
            .stroke(egui::Stroke::new(1.0_f32, card_brd))
            .corner_radius(3.0_f32)
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(if is_en() {
                        format!(
                            "Active Jobs: {} | Completed: {}/{} | Next Due: {}",
                            active_cnt,
                            delivered_cnt,
                            total_wo,
                            next_due.unwrap_or("—")
                        )
                    } else {
                        format!(
                            "Aktif İş: {} | Tamamlanan: {}/{} | Yaklaşan Termin: {}",
                            active_cnt,
                            delivered_cnt,
                            total_wo,
                            next_due.unwrap_or("—")
                        )
                    });
                    ui.separator();
                    for (i, s_lbl) in stages.iter().enumerate() {
                        let col = if i == 4 {
                            green
                        } else if stage_counts[i] > 0 {
                            blue
                        } else {
                            muted
                        };
                        ui.colored_label(
                            col,
                            egui::RichText::new(format!("{}: {}", s_lbl, stage_counts[i])).small(),
                        );
                    }
                });
                ui.add_space(4.0_f32);
                ui.add(
                    egui::ProgressBar::new(completion_ratio)
                        .desired_height(12.0_f32)
                        .text(if is_en() {
                            format!("Delivery Progress: {:.0}%", completion_ratio * 100.0)
                        } else {
                            format!("Teslimat İlerlemesi: %{:.0}", completion_ratio * 100.0)
                        }),
                );
            });
    }

    ui.separator();
    ui.strong(tr("İş Emirleri Takip", "Work Order Tracking"));
    let mut upd_wo = None;
    let mut advance_code: Option<String> = None;
    let mut delete_track_code: Option<String> = None;

    egui::ScrollArea::vertical()
        .id_salt("dashboard_main_scroll")
        .show(ui, |ui| {
            egui::Grid::new("wo_grid")
                .striped(true)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    for h in [
                        tr("Kod", "Code"),
                        tr("Proje", "Project"),
                        tr("Aşama", "Stage"),
                        tr("Termin", "Due Date"),
                        tr("Not", "Notes"),
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for wo in &st.db.work_orders {
                        ui.label(&wo.project_code);
                        ui.label(&wo.project_title);
                        let mut stg = wo.stage;
                        egui::ComboBox::from_id_salt(format!("wo_{}", wo.id))
                            .selected_text(stages.get(stg as usize).copied().unwrap_or(stages[0]))
                            .show_ui(ui, |ui| {
                                for (i, s) in stages.iter().enumerate() {
                                    if ui.selectable_value(&mut stg, i as i32, *s).changed() {
                                        let mut c = wo.clone();
                                        c.stage = stg;
                                        upd_wo = Some(c);
                                    }
                                }
                            });
                        ui.label(&wo.due_date);
                        ui.label(&wo.notes);
                        ui.end_row();
                    }
                });

            ui.separator();
            ui.strong(tr(
                "Atölye Barkod / İstasyon Takibi",
                "Shop-Floor Barcode Tracking",
            ));
            ui.add_space(4.0_f32);

            // Live station count summary pills across all 6 PartTrackStage stages
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::new(6.0, 4.0);
                for stg in PartTrackStage::ALL {
                    let cnt = st
                        .db
                        .part_tracks
                        .iter()
                        .filter(|r| r.stage == stg)
                        .count();
                    let pill_col = match stg {
                        PartTrackStage::Queued => muted,
                        PartTrackStage::Cut => amber,
                        PartTrackStage::EdgeBanded => blue,
                        PartTrackStage::CncMachined => Color32::from_rgb(139, 92, 246),
                        PartTrackStage::Assembled => Color32::from_rgb(14, 165, 233),
                        PartTrackStage::Shipped => green,
                    };
                    egui::Frame::group(ui.style())
                        .fill(card_bg)
                        .stroke(egui::Stroke::new(1.0_f32, if cnt > 0 { pill_col } else { card_brd }))
                        .corner_radius(3.0_f32)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(stg.label()).size(11.5).color(muted));
                                ui.colored_label(
                                    pill_col,
                                    egui::RichText::new(format!("{}", cnt)).strong().size(13.0),
                                );
                            });
                        });
                }
            });

            ui.add_space(6.0_f32);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Barkod / Parça Kodu:", "Barcode / Part Code:"));
                let te_resp = ui.add(
                    egui::TextEdit::singleline(&mut st.barcode_scan_input)
                        .desired_width(220.0_f32)
                        .hint_text(tr(
                            "Ör: P-001 (Enter ile ilerlet)...",
                            "e.g. P-001 (Enter to advance)...",
                        )),
                );
                let enter_hit =
                    te_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui
                    .button(
                        egui::RichText::new(tr("İstasyon İlerlet →", "Advance Station →")).strong(),
                    )
                    .clicked()
                    || enter_hit)
                    && !st.barcode_scan_input.trim().is_empty()
                {
                    advance_code = Some(st.barcode_scan_input.trim().to_string());
                    st.barcode_scan_input.clear();
                    te_resp.request_focus();
                }
            });

            ui.add_space(6.0_f32);
            if st.db.part_tracks.is_empty() {
                ui.colored_label(
                    muted,
                    tr(
                        "Henüz okutulan parça barkodu yok. Yukarıya parça kodu yazıp Enter'a basarak istasyon akışını başlatabilirsiniz.",
                        "No scanned parts yet. Enter or scan a part code above and press Enter to start station tracking.",
                    ),
                );
            } else {
                let mut recent: Vec<PartTrackRecord> = st.db.part_tracks.clone();
                recent.sort_by(|a, b| {
                    b.updated_at
                        .cmp(&a.updated_at)
                        .then_with(|| a.part_code.cmp(&b.part_code))
                });
                egui::Grid::new("part_tracks_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for h in [
                            tr("Barkod / Kod", "Barcode / Code"),
                            tr("Modül", "Module"),
                            tr("Parça", "Part"),
                            tr("İstasyon", "Station"),
                            tr("Son İşlem", "Updated"),
                            tr("İşlem", "Action"),
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for rec in recent.iter().take(25) {
                            let stg_col = match rec.stage {
                                PartTrackStage::Queued => muted,
                                PartTrackStage::Cut => amber,
                                PartTrackStage::EdgeBanded => blue,
                                PartTrackStage::CncMachined => Color32::from_rgb(139, 92, 246),
                                PartTrackStage::Assembled => Color32::from_rgb(14, 165, 233),
                                PartTrackStage::Shipped => green,
                            };
                            ui.monospace(&rec.part_code);
                            ui.label(if rec.module_name.is_empty() {
                                "—"
                            } else {
                                &rec.module_name
                            });
                            ui.label(if rec.part_name.is_empty() {
                                "—"
                            } else {
                                &rec.part_name
                            });
                            ui.colored_label(
                                stg_col,
                                egui::RichText::new(rec.stage.label()).strong(),
                            );
                            ui.colored_label(muted, &rec.updated_at);
                            ui.horizontal(|ui| {
                                if rec.stage != PartTrackStage::Shipped
                                    && ui
                                        .small_button("→")
                                        .on_hover_text(tr(
                                            "Sonraki istasyona geçir",
                                            "Advance to next station",
                                        ))
                                        .clicked()
                                {
                                    advance_code = Some(rec.part_code.clone());
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_text(tr("Kaydı sil", "Delete record"))
                                    .clicked()
                                {
                                    delete_track_code = Some(rec.part_code.clone());
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
        });

    if let Some(w) = upd_wo {
        st.db.upsert_work_order(&w);
        st.notify(
            tr("İş emri aşaması güncellendi.", "Work order stage updated."),
            now,
        );
    }
    if let Some(code) = advance_code {
        let proj_id = st
            .active_project()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let (mod_name, part_name) = st
            .bundle
            .parts
            .iter()
            .find(|p| p.code.eq_ignore_ascii_case(&code))
            .map(|p| (p.module_name.clone(), p.name.clone()))
            .unwrap_or_default();
        let rec = st
            .db
            .advance_part_barcode(&code, &proj_id, &mod_name, &part_name);
        let msg = if is_en() {
            format!("Barcode {} -> {}", rec.part_code, rec.stage.label())
        } else {
            format!("Barkod {} -> {}", rec.part_code, rec.stage.label())
        };
        st.notify(msg, now);
    }
    if let Some(code) = delete_track_code {
        st.db.delete_part_track(&code);
        st.notify(
            tr("Barkod takip kaydı silindi.", "Barcode tracking record deleted."),
            now,
        );
    }
}

pub fn render_accounts(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr(
        "Cariler (Müşteri & Tedarikçi)",
        "Customers & Suppliers",
    ));
    if ui
        .button(tr("+ Örnek Yeni Müşteri Ekle", "+ Add Sample Customer"))
        .clicked()
    {
        st.db.upsert_account(&AccountRecord {
            id: gen_id("acc"),
            code: format!("CUS-{:03}", st.db.accounts.len() + 1),
            name: tr("Yeni Müşteri", "New Customer").into(),
            acc_type: 0,
            contact_person: tr("Yetkili", "Contact").into(),
            phone: "0500 000 00 00".into(),
            email: "customer@example.com".into(),
            address: "Bursa".into(),
            balance: 0.0,
            created_at: today_iso(),
        });
        st.notify(tr("Cari kart eklendi.", "Customer account added."), now);
    }
    ui.separator();
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    egui::Grid::new("acc_grid")
        .striped(true)
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for h in [
                tr("Kod", "Code"),
                tr("Unvan", "Name"),
                tr("Tip", "Type"),
                tr("Telefon", "Phone"),
                tr("Bakiye", "Balance"),
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for a in &st.db.accounts {
                ui.label(&a.code);
                ui.label(&a.name);
                ui.label(match a.acc_type {
                    0 => tr("Müşteri", "Customer"),
                    1 => tr("Tedarikçi", "Supplier"),
                    _ => tr("Her İkisi", "Both"),
                });
                ui.label(&a.phone);
                ui.label(format!("{:.2} {}", a.balance, cur));
                ui.end_row();
            }
        });
}

pub fn render_cash(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr(
        "Kasa, Banka & Çek/Senet",
        "Cash, Bank & Checks",
    ));
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    let receipt_btn = if is_en() {
        format!("+ Quick Receipt (5,000 {})", cur)
    } else {
        format!("+ Hızlı Tahsilat (5.000 {})", cur)
    };
    if ui.button(receipt_btn).clicked() {
        st.db.add_cash_tx(&CashTx {
            id: gen_id("cash"),
            date: today_iso(),
            due_date: today_iso(),
            tx_type: 0,
            method: 1,
            category: tr("Tahsilat", "Receipt").into(),
            account_id: st
                .db
                .accounts
                .first()
                .map(|a| a.id.clone())
                .unwrap_or_default(),
            project_id: st
                .active_project()
                .map(|p| p.id.clone())
                .unwrap_or_default(),
            amount: 5000.0,
            description: tr("Hızlı tahsilat girişi", "Quick payment receipt").into(),
            status: 0,
        });
        let msg = if is_en() {
            format!("Recorded 5,000 {} receipt.", cur)
        } else {
            format!("5.000 {} tahsilat işlendi.", cur)
        };
        st.notify(msg, now);
    }
    ui.separator();
    let dark = ui.visuals().dark_mode;
    let inc_col = if dark {
        Color32::from_rgb(52, 211, 153)
    } else {
        Color32::from_rgb(16, 124, 16)
    };
    let exp_col = if dark {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(196, 43, 28)
    };
    egui::Grid::new("cash_grid")
        .striped(true)
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for h in [
                tr("Tarih", "Date"),
                tr("Tür", "Type"),
                tr("Kategori", "Category"),
                tr("Açıklama", "Description"),
                tr("Tutar", "Amount"),
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for c in &st.db.cash {
                ui.label(&c.date);
                ui.colored_label(
                    if c.tx_type == 0 { inc_col } else { exp_col },
                    if c.tx_type == 0 {
                        tr("Gelir", "Income")
                    } else {
                        tr("Gider", "Expense")
                    },
                );
                ui.label(&c.category);
                ui.label(&c.description);
                ui.label(format!("{:.2} {}", c.amount, cur));
                ui.end_row();
            }
        });
}

pub fn render_inventory(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr(
        "Stok Yönetimi (Plaka, Bant, Hırdavat & Fire Stoğu)",
        "Inventory Management (Sheets, Bands, Hardware & Offcuts)",
    ));
    ui.separator();
    render_low_stock_alerts_panel(ui, st, now, "inv_low_stock_alerts_grid");
    let dark = ui.visuals().dark_mode;
    let low_col = if dark {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(196, 43, 28)
    };
    let ok_col = ui.visuals().text_color();
    let green_col = if dark {
        Color32::from_rgb(52, 211, 153)
    } else {
        Color32::from_rgb(16, 124, 16)
    };
    let muted_col = if dark {
        Color32::from_rgb(154, 165, 180)
    } else {
        Color32::from_rgb(90, 101, 119)
    };
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    let mut adj: Option<StockMovement> = None;
    let mut delete_offcut_id: Option<String> = None;
    let mut toggle_offcut: Option<(String, bool)> = None;
    let mut import_swatch_clicked = false;
    let swatch_cfg_id = egui::Id::new("erp_png_swatch_cfg");
    let (mut sw_tile_mm, mut sw_gloss): (f32, f32) = ui
        .ctx()
        .data_mut(|d| d.get_temp::<(f32, f32)>(swatch_cfg_id).unwrap_or((600.0, 0.25)));

    egui::ScrollArea::vertical()
        .id_salt("inv_main_scroll")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr("Plaka Malzemeleri", "Sheet Materials"));
                ui.separator();
                let btn_bg = if dark {
                    Color32::from_rgb(0, 120, 215)
                } else {
                    Color32::from_rgb(0, 103, 192)
                };
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new(tr(
                                "PNG Doku İçe Aktar (Egger/Kastamonu)",
                                "Import PNG Swatch (Egger/Kastamonu)",
                            ))
                            .strong()
                            .color(Color32::WHITE),
                        )
                        .fill(btn_bg),
                    )
                    .on_hover_text(tr(
                        "Üretici PNG dekor görselinden ortalama renk, damar algılama ve doku ölçeği ile yeni plaka kartı oluştur",
                        "Import a manufacturer PNG decor scan with automatic RGB color, grain detection, tile scale & gloss",
                    ))
                    .clicked()
                {
                    import_swatch_clicked = true;
                }
                ui.add(
                    egui::DragValue::new(&mut sw_tile_mm)
                        .range(100.0..=2400.0)
                        .speed(25.0)
                        .prefix(tr("Doku ", "Tile "))
                        .suffix(" mm"),
                );
                ui.add(
                    egui::DragValue::new(&mut sw_gloss)
                        .range(0.0..=1.0)
                        .speed(0.02)
                        .fixed_decimals(2)
                        .prefix(tr("Parlaklık ", "Gloss ")),
                );
            });
            ui.ctx()
                .data_mut(|d| d.insert_temp(swatch_cfg_id, (sw_tile_mm, sw_gloss)));

            egui::Grid::new("inv_mat_grid")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        tr("Kod", "Code"),
                        tr("Malzeme", "Material"),
                        tr("Ölçü", "Size"),
                        tr("Doku Ölçeği", "Tile Scale"),
                        tr("Parlaklık", "Gloss"),
                        tr("Stok", "Stock"),
                        tr("Fiyat", "Price"),
                        tr("Hızlı", "Quick"),
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for m in &st.db.materials {
                        ui.horizontal(|ui| {
                            let sw_col = Color32::from_rgb(m.color[0], m.color[1], m.color[2]);
                            let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            ui.painter().rect_filled(r, 2.0, sw_col);
                            ui.painter().rect_stroke(
                                r,
                                2.0,
                                egui::Stroke::new(0.8_f32, Color32::from_gray(120)),
                                egui::StrokeKind::Inside,
                            );
                            ui.label(&m.code);
                        });
                        ui.label(&m.name);
                        ui.label(format!("{:.0}×{:.0}", m.sheet_width, m.sheet_height));
                        ui.label(format!("{:.0} mm", m.tile_scale_mm));
                        ui.label(format!("{:.0}%", m.gloss_level * 100.0));
                        ui.colored_label(
                            if m.stock_qty <= m.min_stock_qty {
                                low_col
                            } else {
                                ok_col
                            },
                            format!("{:.0}", m.stock_qty),
                        );
                        ui.label(format!("{:.0} {}", m.sale_price, cur));
                        if ui.small_button("+5").clicked() {
                            adj = Some(StockMovement {
                                id: gen_id("sm"),
                                date: today_iso(),
                                item_type: 0,
                                item_id: m.id.clone(),
                                item_name: m.name.clone(),
                                direction: 0,
                                quantity: 5.0,
                                unit_price: m.purchase_price,
                                project_id: String::new(),
                                note: tr("Hızlı stok girişi", "Quick stock entry").into(),
                            });
                        }
                        ui.end_row();
                    }
                });
            ui.separator();
            ui.strong(tr("Hırdavat & Aksesuar", "Hardware & Accessories"));
            egui::Grid::new("inv_hw_grid")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        tr("Kod", "Code"),
                        tr("Ad", "Name"),
                        tr("Birim", "Unit"),
                        tr("Stok", "Stock"),
                        tr("Fiyat", "Price"),
                        tr("Hızlı", "Quick"),
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for h in &st.db.hardware {
                        ui.label(&h.code);
                        ui.label(&h.name);
                        ui.label(&h.unit);
                        ui.colored_label(
                            if h.stock_qty <= h.min_stock_qty {
                                low_col
                            } else {
                                ok_col
                            },
                            format!("{:.0}", h.stock_qty),
                        );
                        ui.label(format!("{:.0} {}", h.sale_price, cur));
                        if ui.small_button("+20").clicked() {
                            adj = Some(StockMovement {
                                id: gen_id("sm"),
                                date: today_iso(),
                                item_type: 2,
                                item_id: h.id.clone(),
                                item_name: h.name.clone(),
                                direction: 0,
                                quantity: 20.0,
                                unit_price: h.purchase_price,
                                project_id: String::new(),
                                note: tr("Hızlı stok girişi", "Quick stock entry").into(),
                            });
                        }
                        ui.end_row();
                    }
                });

            ui.separator();
            let avail_cnt = st.db.offcuts.iter().filter(|o| !o.used).count();
            ui.strong(format!(
                "{} ({} {} / {} {})",
                tr("Fire / Parça Stoğu (Offcuts)", "Offcut / Remnant Stock"),
                avail_cnt,
                tr("kullanılabilir", "available"),
                st.db.offcuts.len(),
                tr("toplam", "total")
            ));
            if st.db.offcuts.is_empty() {
                ui.colored_label(
                    muted_col,
                    tr(
                        "Kayıtlı kullanılabilir fire parça yok. İmalat > Plaka Yerleşimi sekmesinden fireleri tek tıkla kaydedebilirsiniz.",
                        "No saved offcuts yet. Harvest and save usable remnants from Manufacturing > Sheet Nesting.",
                    ),
                );
            } else {
                egui::Grid::new("inv_offcuts_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for h in [
                            tr("Malzeme", "Material"),
                            tr("Ölçü (mm)", "Dimensions (mm)"),
                            tr("Kaynak Proje", "Source Project"),
                            tr("Tarih", "Date"),
                            tr("Durum", "Status"),
                            tr("İşlem", "Actions"),
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for o in &st.db.offcuts {
                            ui.label(&o.material_name);
                            ui.monospace(format!(
                                "{:.0}×{:.0}×{:.0}",
                                o.length_mm, o.width_mm, o.thickness_mm
                            ));
                            ui.label(&o.source_project);
                            ui.label(&o.created_at);
                            if o.used {
                                ui.colored_label(muted_col, tr("Kullanıldı", "Used"));
                            } else {
                                ui.colored_label(green_col, tr("Kullanılabilir", "Available"));
                            }
                            ui.horizontal(|ui| {
                                let t_lbl = if o.used {
                                    tr("Aktif Et", "Restore")
                                } else {
                                    tr("Kullanıldı", "Mark Used")
                                };
                                if ui.small_button(t_lbl).clicked() {
                                    toggle_offcut = Some((o.id.clone(), !o.used));
                                }
                                if ui.small_button(tr("Sil", "Delete")).clicked() {
                                    delete_offcut_id = Some(o.id.clone());
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
        });

    if import_swatch_clicked {
        if let Some(path) = rfd::FileDialog::new()
            .set_title(tr(
                "PNG Malzeme Dokusu Seçin (Egger / Kastamonu / Kronospan)",
                "Select PNG Material Swatch (Egger / Kastamonu / Kronospan)",
            ))
            .add_filter("PNG Image", &["png"])
            .pick_file()
        {
            match import_material_swatch_png(&path, "", 18.0, sw_tile_mm, sw_gloss) {
                Ok(mat) => {
                    let hex = rgb_to_hex(mat.color);
                    let grain_txt = if mat.has_grain {
                        tr("Damarlı", "Woodgrain")
                    } else {
                        tr("Düz", "Solid")
                    };
                    let mat_name = mat.name.clone();
                    st.db.upsert_material(&mat);
                    st.mark_dirty();
                    let msg = if is_en() {
                        format!("Imported PNG swatch '{}' ({}, {}).", mat_name, hex, grain_txt)
                    } else {
                        format!("PNG doku içe aktarıldı: '{}' ({}, {}).", mat_name, hex, grain_txt)
                    };
                    st.notify(msg, now);
                }
                Err(err) => {
                    st.notify(
                        format!("{}: {}", tr("PNG doku hatası", "PNG swatch error"), err),
                        now,
                    );
                }
            }
        }
    }
    if let Some(mv) = adj {
        st.db.add_stock_movement(&mv);
        let msg = if is_en() {
            format!("Updated stock for {}.", mv.item_name)
        } else {
            format!("{} stok güncellendi.", mv.item_name)
        };
        st.notify(msg, now);
    }
    if let Some((oid, used)) = toggle_offcut {
        if st.db.mark_offcut_used(&oid, used) {
            st.mark_dirty();
            st.notify(
                tr("Fire parça durumu güncellendi.", "Offcut status updated."),
                now,
            );
        }
    }
    if let Some(oid) = delete_offcut_id {
        st.db.delete_offcut(&oid);
        st.mark_dirty();
        st.notify(
            tr("Fire parça stoktan silindi.", "Offcut removed from stock."),
            now,
        );
    }
}

pub fn render_purchasing(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr("Satın Alma Siparişleri", "Purchase Orders"));
    ui.separator();
    render_low_stock_alerts_panel(ui, st, now, "po_low_stock_alerts_grid");
    if st.db.orders.is_empty() {
        ui.label(tr(
            "Açık satın alma talebi yok. Eksik stoklu bir proje üretime alındığında otomatik oluşur.",
            "No open purchase orders. Created automatically when a project with missing stock enters production.",
        ));
        return;
    }
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    let mut recv_id = None;
    egui::Grid::new("po_grid")
        .striped(true)
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for h in [
                tr("Kod", "Code"),
                tr("Durum", "Status"),
                tr("Kalem", "Items"),
                tr("Tutar", "Total"),
                tr("İşlem", "Action"),
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for po in &st.db.orders {
                ui.label(&po.code);
                ui.label(match po.status {
                    0 => tr("Talep", "Requested"),
                    1 => tr("Sipariş Verildi", "Ordered"),
                    _ => tr("Teslim Alındı", "Received"),
                });
                let cnt_lbl = if is_en() {
                    format!("{} items", po.items.len())
                } else {
                    format!("{} kalem", po.items.len())
                };
                ui.label(cnt_lbl);
                ui.label(format!("{:.2} {}", po.total_amount, cur));
                if po.status < 2 {
                    if ui
                        .small_button(tr("Teslim Al & Stoğa İşle", "Receive & Add to Stock"))
                        .clicked()
                    {
                        recv_id = Some(po.id.clone());
                    }
                } else {
                    ui.label(tr("Tamam", "Done"));
                }
                ui.end_row();
            }
        });
    if let Some(id) = recv_id {
        if st.db.receive_po(&id) {
            st.notify(
                tr(
                    "Satın alma teslim alındı ve stoklara eklendi.",
                    "Purchase order received and added to stock.",
                ),
                now,
            );
        }
    }
}

pub fn render_employees(ui: &mut egui::Ui, st: &mut AppState) {
    ui.heading(tr("Personel & Ekip", "Personnel & Team"));
    ui.separator();
    let cur = match st.db.settings.currency.as_str() {
        "USD" => "$",
        "EUR" => "€",
        _ => "₺",
    };
    egui::Grid::new("emp_grid")
        .striped(true)
        .spacing([14.0, 5.0])
        .show(ui, |ui| {
            for h in [
                tr("Ad Soyad", "Full Name"),
                tr("Görev", "Role"),
                tr("Telefon", "Phone"),
                tr("Aylık Maaş", "Monthly Salary"),
                tr("Günlük", "Daily Wage"),
            ] {
                ui.strong(h);
            }
            ui.end_row();
            for e in &st.db.employees {
                ui.label(&e.name);
                ui.label(&e.role);
                ui.label(&e.phone);
                ui.label(format!("{:.0} {}", e.monthly_salary, cur));
                ui.label(format!("{:.0} {}", e.daily_wage, cur));
                ui.end_row();
            }
        });
}

pub fn render_settings(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading(tr(
        "Atölye Ayarları, CNC Takımları & Yedekleme",
        "Workshop Settings, CNC Tools & Backup",
    ));
    ui.separator();

    let mut switch_lang: Option<AppLang> = None;
    let cur_lang = st.lang;
    let s = &mut st.db.settings;
    let mut changed = false;
    egui::Grid::new("set_grid")
        .num_columns(2)
        .spacing([12.0, 5.0])
        .show(ui, |ui| {
            ui.label(tr("Uygulama Dili:", "Application Language:"));
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(cur_lang == AppLang::Tr, "Türkçe (TR)")
                    .clicked()
                    && cur_lang != AppLang::Tr
                {
                    switch_lang = Some(AppLang::Tr);
                }
                if ui
                    .selectable_label(cur_lang == AppLang::En, "English (EN)")
                    .clicked()
                    && cur_lang != AppLang::En
                {
                    switch_lang = Some(AppLang::En);
                }
            });
            ui.end_row();

            ui.label(tr("Firma Adı:", "Company Name:"));
            changed |= ui.text_edit_singleline(&mut s.company_name).changed();
            ui.end_row();
            ui.label(tr("Telefon:", "Phone:"));
            changed |= ui.text_edit_singleline(&mut s.phone).changed();
            ui.end_row();
            ui.label(tr("E-posta:", "Email:"));
            changed |= ui.text_edit_singleline(&mut s.email).changed();
            ui.end_row();
            ui.label(tr("Adres:", "Address:"));
            changed |= ui.text_edit_singleline(&mut s.address).changed();
            ui.end_row();
            ui.label(tr("Varsayılan KDV (%):", "Default VAT (%):"));
            changed |= ui
                .add(egui::DragValue::new(&mut s.default_vat_rate).range(0.0..=40.0))
                .changed();
            ui.end_row();
            ui.label(tr("Varsayılan Kâr (%):", "Default Profit (%):"));
            changed |= ui
                .add(egui::DragValue::new(&mut s.default_profit_margin).range(0.0..=200.0))
                .changed();
            ui.end_row();
            ui.label(tr("Testere Kerf (mm):", "Saw Kerf (mm):"));
            changed |= ui
                .add(egui::DragValue::new(&mut s.default_saw_kerf).range(1.0..=12.0))
                .changed();
            ui.end_row();
            ui.label(tr("Plaka Kenar Trim (mm):", "Sheet Trim Margin (mm):"));
            changed |= ui
                .add(egui::DragValue::new(&mut s.default_trim_margin).range(0.0..=40.0))
                .changed();
            ui.end_row();
            ui.label(tr("Para Birimi:", "Currency:"));
            egui::ComboBox::from_id_salt("set_currency_combo")
                .selected_text(s.currency.as_str())
                .show_ui(ui, |ui| {
                    for code in ["TRY", "EUR", "USD"] {
                        if ui
                            .selectable_label(s.currency == code, code)
                            .clicked()
                            && s.currency != code
                        {
                            s.currency = code.to_string();
                            changed = true;
                        }
                    }
                });
            ui.end_row();
            ui.label(tr("EUR / TRY Kuru:", "EUR / TRY Rate:"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut s.fx_eur_try)
                        .range(1.0..=500.0)
                        .speed(0.1)
                        .fixed_decimals(2)
                        .suffix(" ₺"),
                )
                .changed();
            ui.end_row();
            ui.label(tr("USD / TRY Kuru:", "USD / TRY Rate:"));
            changed |= ui
                .add(
                    egui::DragValue::new(&mut s.fx_usd_try)
                        .range(1.0..=500.0)
                        .speed(0.1)
                        .fixed_decimals(2)
                        .suffix(" ₺"),
                )
                .changed();
            ui.end_row();
        });
    if let Some(new_lang) = switch_lang {
        st.set_language(new_lang, now);
    }
    if changed {
        st.db.save_settings();
        st.mark_dirty();
    }
    ui.separator();
    ui.label(format!(
        "{} {}",
        tr("SQLite Dosyası:", "SQLite File:"),
        st.db.db_path
    ));
    if ui
        .button(tr(
            "SQLite Veritabanını Yedekle",
            "Backup SQLite Database",
        ))
        .clicked()
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(tr("atolyecad_yedek.sqlite", "furnicad_backup.sqlite"))
            .add_filter("SQLite", &["sqlite", "db"])
            .save_file()
        {
            let ok = st.db.backup_to(&path);
            st.notify(
                if ok {
                    tr("Veritabanı yedeklendi.", "Database backed up successfully.")
                } else {
                    tr("Yedekleme başarısız.", "Database backup failed.")
                },
                now,
            );
        }
    }
}
