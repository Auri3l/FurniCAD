use super::app_state::AppState;
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::i18n::{is_en, tr, AppLang};
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use eframe::egui::{self, Color32};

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
    ui.strong(tr("İş Emirleri Takip", "Work Order Tracking"));
    let stages = [
        tr("Kesim", "Cutting"),
        tr("Bantlama", "Edge Banding"),
        tr("CNC Delik", "CNC Drilling"),
        tr("Montaj", "Assembly"),
        tr("Teslim", "Delivered"),
    ];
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

    egui::ScrollArea::vertical()
        .id_salt("inv_main_scroll")
        .show(ui, |ui| {
            ui.strong(tr("Plaka Malzemeleri", "Sheet Materials"));
            egui::Grid::new("inv_mat_grid")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        tr("Kod", "Code"),
                        tr("Malzeme", "Material"),
                        tr("Ölçü", "Size"),
                        tr("Stok", "Stock"),
                        tr("Fiyat", "Price"),
                        tr("Hızlı", "Quick"),
                    ] {
                        ui.strong(h);
                    }
                    ui.end_row();
                    for m in &st.db.materials {
                        ui.label(&m.code);
                        ui.label(&m.name);
                        ui.label(format!("{:.0}×{:.0}", m.sheet_width, m.sheet_height));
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
