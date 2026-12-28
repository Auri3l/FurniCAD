use super::app_state::AppState;
use crate::core::cabinet_engine::create_cabinet_from_preset;
use crate::core::room_engine::{create_room_template, RoomShape};
use crate::core::types::*;
use eframe::egui::{self, Color32};

pub fn render_dashboard(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Atölye Özeti & İş Emirleri");
    ui.separator();
    let income: f32 = st.db.cash.iter().filter(|c| c.tx_type == 0 && c.status == 0).map(|c| c.amount).sum();
    let expense: f32 = st.db.cash.iter().filter(|c| c.tx_type == 1 && c.status == 0).map(|c| c.amount).sum();
    let low_stock = st.db.materials.iter().filter(|m| m.stock_qty <= m.min_stock_qty).count()
        + st.db.hardware.iter().filter(|h| h.stock_qty <= h.min_stock_qty).count();

    let dark = ui.visuals().dark_mode;
    let blue = if dark { Color32::from_rgb(76, 194, 255) } else { Color32::from_rgb(0, 103, 192) };
    let amber = if dark { Color32::from_rgb(245, 158, 11) } else { Color32::from_rgb(180, 83, 9) };
    let green = if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) };
    let red = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
    let muted = if dark { Color32::from_rgb(154, 165, 180) } else { Color32::from_rgb(90, 101, 119) };
    let card_bg = if dark { Color32::from_rgb(38, 41, 48) } else { Color32::WHITE };
    let card_brd = if dark { Color32::from_rgb(63, 70, 82) } else { Color32::from_rgb(200, 205, 213) };

    ui.horizontal_wrapped(|ui| {
        for (lbl, val, col) in [
            ("Aktif Proje", format!("{}", st.db.projects.len()), blue),
            ("İş Emri", format!("{}", st.db.work_orders.len()), amber),
            ("Kasa Net", format!("{:.0} ₺", income - expense), green),
            ("Kritik Stok", format!("{} kalem", low_stock), if low_stock > 0 { red } else { muted }),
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

    if ui.button("+ Yeni Mutfak Projesi Oluştur").clicked() {
        let mut design = RoomDesign {
            width: 3800.0,
            depth: 3200.0,
            height: 2700.0,
            ..RoomDesign::default()
        };
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset(&gen_id("cab"), CabinetCategory::Base, 75.0, 75.0, "mat_beyaz_sunta", "mat_antrasit_mdf", "mat_arkalik_8", "band_antrasit_08"));
        let prj = ProjectRecord {
            id: gen_id("prj"),
            code: format!("PRJ-2026-{:03}", st.db.projects.len() + 1),
            title: "Yeni L-Mutfak Projesi".into(),
            account_id: st.db.accounts.first().map(|a| a.id.clone()).unwrap_or_default(),
            status: "taslak".into(),
            revision: 1,
            design,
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
        st.notify(format!("{} oluşturuldu.", prj.code), now);
    }

    ui.separator();
    ui.strong("İş Emirleri Takip");
    let stages = ["Kesim", "Bantlama", "CNC Delik", "Montaj", "Teslim"];
    let mut upd_wo = None;
    egui::Grid::new("wo_grid").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        for h in ["Kod", "Proje", "Aşama", "Termin", "Not"] { ui.strong(h); }
        ui.end_row();
        for wo in &st.db.work_orders {
            ui.label(&wo.project_code);
            ui.label(&wo.project_title);
            let mut stg = wo.stage;
            egui::ComboBox::from_id_salt(format!("wo_{}", wo.id)).selected_text(stages.get(stg as usize).copied().unwrap_or("Kesim")).show_ui(ui, |ui| {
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
    if let Some(w) = upd_wo {
        st.db.upsert_work_order(&w);
        st.notify("İş emri aşaması güncellendi.", now);
    }
}

pub fn render_accounts(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Cariler (Müşteri & Tedarikçi)");
    if ui.button("+ Örnek Yeni Müşteri Ekle").clicked() {
        st.db.upsert_account(&AccountRecord {
            id: gen_id("acc"),
            code: format!("MUS-{:03}", st.db.accounts.len() + 1),
            name: "Yeni Müşteri".into(),
            acc_type: 0,
            contact_person: "Yetkili".into(),
            phone: "0500 000 00 00".into(),
            email: "musteri@ornek.com".into(),
            address: "Bursa".into(),
            balance: 0.0,
            created_at: today_iso(),
        });
        st.notify("Cari kart eklendi.", now);
    }
    ui.separator();
    egui::Grid::new("acc_grid").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        for h in ["Kod", "Unvan", "Tip", "Telefon", "Bakiye"] { ui.strong(h); }
        ui.end_row();
        for a in &st.db.accounts {
            ui.label(&a.code);
            ui.label(&a.name);
            ui.label(match a.acc_type { 0 => "Müşteri", 1 => "Tedarikçi", _ => "Her İkisi" });
            ui.label(&a.phone);
            ui.label(format!("{:.2} ₺", a.balance));
            ui.end_row();
        }
    });
}

pub fn render_cash(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Kasa, Banka & Çek/Senet");
    if ui.button("+ Hızlı Tahsilat (5.000 ₺)").clicked() {
        st.db.add_cash_tx(&CashTx {
            id: gen_id("cash"),
            date: today_iso(),
            due_date: today_iso(),
            tx_type: 0,
            method: 1,
            category: "Tahsilat".into(),
            account_id: st.db.accounts.first().map(|a| a.id.clone()).unwrap_or_default(),
            project_id: st.active_project().map(|p| p.id.clone()).unwrap_or_default(),
            amount: 5000.0,
            description: "Hızlı tahsilat girişi".into(),
            status: 0,
        });
        st.notify("5.000 ₺ tahsilat işlendi.", now);
    }
    ui.separator();
    let dark = ui.visuals().dark_mode;
    let inc_col = if dark { Color32::from_rgb(52, 211, 153) } else { Color32::from_rgb(16, 124, 16) };
    let exp_col = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
    egui::Grid::new("cash_grid").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        for h in ["Tarih", "Tür", "Kategori", "Açıklama", "Tutar"] { ui.strong(h); }
        ui.end_row();
        for c in &st.db.cash {
            ui.label(&c.date);
            ui.colored_label(if c.tx_type == 0 { inc_col } else { exp_col }, if c.tx_type == 0 { "Gelir" } else { "Gider" });
            ui.label(&c.category);
            ui.label(&c.description);
            ui.label(format!("{:.2} ₺", c.amount));
            ui.end_row();
        }
    });
}

pub fn render_inventory(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Stok Yönetimi (Plaka, Bant & Hırdavat)");
    ui.separator();
    ui.strong("Plaka Malzemeleri");
    let dark = ui.visuals().dark_mode;
    let low_col = if dark { Color32::from_rgb(248, 113, 113) } else { Color32::from_rgb(196, 43, 28) };
    let ok_col = ui.visuals().text_color();
    let mut adj: Option<StockMovement> = None;
    egui::Grid::new("inv_mat_grid").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
        for h in ["Kod", "Malzeme", "Ölçü", "Stok", "Fiyat", "Hızlı"] { ui.strong(h); }
        ui.end_row();
        for m in &st.db.materials {
            ui.label(&m.code);
            ui.label(&m.name);
            ui.label(format!("{:.0}×{:.0}", m.sheet_width, m.sheet_height));
            ui.colored_label(if m.stock_qty <= m.min_stock_qty { low_col } else { ok_col }, format!("{:.0}", m.stock_qty));
            ui.label(format!("{:.0} ₺", m.sale_price));
            if ui.small_button("+5").clicked() {
                adj = Some(StockMovement { id: gen_id("sm"), date: today_iso(), item_type: 0, item_id: m.id.clone(), item_name: m.name.clone(), direction: 0, quantity: 5.0, unit_price: m.purchase_price, project_id: String::new(), note: "Hızlı stok girişi".into() });
            }
            ui.end_row();
        }
    });
    ui.separator();
    ui.strong("Hırdavat & Aksesuar");
    egui::Grid::new("inv_hw_grid").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
        for h in ["Kod", "Ad", "Birim", "Stok", "Fiyat", "Hızlı"] { ui.strong(h); }
        ui.end_row();
        for h in &st.db.hardware {
            ui.label(&h.code);
            ui.label(&h.name);
            ui.label(&h.unit);
            ui.colored_label(if h.stock_qty <= h.min_stock_qty { low_col } else { ok_col }, format!("{:.0}", h.stock_qty));
            ui.label(format!("{:.0} ₺", h.sale_price));
            if ui.small_button("+20").clicked() {
                adj = Some(StockMovement { id: gen_id("sm"), date: today_iso(), item_type: 2, item_id: h.id.clone(), item_name: h.name.clone(), direction: 0, quantity: 20.0, unit_price: h.purchase_price, project_id: String::new(), note: "Hızlı stok girişi".into() });
            }
            ui.end_row();
        }
    });
    if let Some(mv) = adj {
        st.db.add_stock_movement(&mv);
        st.notify(format!("{} stok güncellendi.", mv.item_name), now);
    }
}

pub fn render_purchasing(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Satın Alma Siparişleri");
    ui.separator();
    if st.db.orders.is_empty() {
        ui.label("Açık satın alma talebi yok. Eksik stoklu bir proje üretime alındığında otomatik oluşur.");
        return;
    }
    let mut recv_id = None;
    egui::Grid::new("po_grid").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        for h in ["Kod", "Durum", "Kalem", "Tutar", "İşlem"] { ui.strong(h); }
        ui.end_row();
        for po in &st.db.orders {
            ui.label(&po.code);
            ui.label(match po.status { 0 => "Talep", 1 => "Sipariş Verildi", _ => "Teslim Alındı" });
            ui.label(format!("{} kalem", po.items.len()));
            ui.label(format!("{:.2} ₺", po.total_amount));
            if po.status < 2 {
                if ui.small_button("Teslim Al & Stoğa İşle").clicked() {
                    recv_id = Some(po.id.clone());
                }
            } else {
                ui.label("✓");
            }
            ui.end_row();
        }
    });
    if let Some(id) = recv_id {
        if st.db.receive_po(&id) {
            st.notify("Satın alma teslim alındı ve stoklara eklendi.", now);
        }
    }
}

pub fn render_employees(ui: &mut egui::Ui, st: &mut AppState) {
    ui.heading("Personel & Ekip");
    ui.separator();
    egui::Grid::new("emp_grid").striped(true).spacing([14.0, 5.0]).show(ui, |ui| {
        for h in ["Ad Soyad", "Görev", "Telefon", "Aylık Maaş", "Günlük"] { ui.strong(h); }
        ui.end_row();
        for e in &st.db.employees {
            ui.label(&e.name);
            ui.label(&e.role);
            ui.label(&e.phone);
            ui.label(format!("{:.0} ₺", e.monthly_salary));
            ui.label(format!("{:.0} ₺", e.daily_wage));
            ui.end_row();
        }
    });
}

pub fn render_settings(ui: &mut egui::Ui, st: &mut AppState, now: f64) {
    ui.heading("Atölye Ayarları, CNC Takımları & Yedekleme");
    ui.separator();
    let s = &mut st.db.settings;
    let mut changed = false;
    egui::Grid::new("set_grid").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
        ui.label("Firma Adı:"); changed |= ui.text_edit_singleline(&mut s.company_name).changed(); ui.end_row();
        ui.label("Telefon:"); changed |= ui.text_edit_singleline(&mut s.phone).changed(); ui.end_row();
        ui.label("E-posta:"); changed |= ui.text_edit_singleline(&mut s.email).changed(); ui.end_row();
        ui.label("Adres:"); changed |= ui.text_edit_singleline(&mut s.address).changed(); ui.end_row();
        ui.label("Varsayılan KDV (%):"); changed |= ui.add(egui::DragValue::new(&mut s.default_vat_rate).range(0.0..=40.0)).changed(); ui.end_row();
        ui.label("Varsayılan Kâr (%):"); changed |= ui.add(egui::DragValue::new(&mut s.default_profit_margin).range(0.0..=200.0)).changed(); ui.end_row();
        ui.label("Testere Kerf (mm):"); changed |= ui.add(egui::DragValue::new(&mut s.default_saw_kerf).range(1.0..=12.0)).changed(); ui.end_row();
        ui.label("Plaka Kenar Trim (mm):"); changed |= ui.add(egui::DragValue::new(&mut s.default_trim_margin).range(0.0..=40.0)).changed(); ui.end_row();
    });
    if changed {
        st.db.save_settings();
        st.mark_dirty();
    }
    ui.separator();
    ui.label(format!("SQLite Dosyası: {}", st.db.db_path));
    if ui.button("💾 SQLite Veritabanını Yedekle").clicked() {
        if let Some(path) = rfd::FileDialog::new().set_file_name("atolyecad_yedek.sqlite").add_filter("SQLite", &["sqlite", "db"]).save_file() {
            let ok = st.db.backup_to(&path);
            st.notify(if ok { "Veritabanı yedeklendi." } else { "Yedekleme başarısız." }, now);
        }
    }
}
