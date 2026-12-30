<p align="center">
  <strong><a href="README.md">English README</a> | <a href="README.tr.md">Türkçe README</a> | <a href="LICENSE">MIT License</a></strong>
</p>

# FurniCAD Master Roadmap / Ana Yol Haritası

> **62 Features across 5 Major Milestones (`v3.2` → `v5.1`) — 62 / 62 Completed (100%)**  
> **5 Ana Sürüm Hedefinde 62 Özellik (`v3.2` → `v5.1`) — 62 / 62 Tamamlandı (%100)**

FurniCAD (`AtolyeCAD Rust Edition`) is evolving from a fast, zero-dependency pure-Rust desktop CAD/CAM & ERP engine into a complete industrial furniture manufacturing platform. This roadmap tracks all **62 planned features** transparently in both **English** and **Turkish**.

*FurniCAD (`AtolyeCAD Rust Edition`), hızlı ve bağımlılıksız saf Rust masaüstü CAD/CAM & ERP motorundan eksiksiz bir endüstriyel mobilya üretim platformuna evrilmektedir. Bu yol haritası, **62 planlanan özelliğin** tamamını **İngilizce** ve **Türkçe** olarak şeffaf biçimde takip eder.*

---

## Milestone Overview / Sürüm Özeti

| Milestone / Sürüm | Theme (EN / TR) | Features / Özellik | Status / Durum |
| :--- | :--- | :---: | :--- |
| **[v3.2](#v32--5s-foundation-modular-architecture--core-reliability)** | 5S Foundation, Modular Architecture & Core Reliability / *5S Temel, Modüler Mimari & Çekirdek Güvenilirlik* | **12** (`#01–#12`) | Completed / *Tamamlandı* (`v3.2.0`) |
| **[v3.3](#v33--industrial-cnc-cam-shop-floor-production--pure-rust-output)** | Industrial CNC `.mpr`/`.cix`/`.xxl`/`.tcn`, 5-Face Drilling, Offcuts, QR Labels, Rough-In & Pure-Rust PDF / *Endüstriyel CNC, 5 Yüzey Delik, Fire Stok, QR Etiket, Tesisat Aplikasyon & Saf Rust PDF* | **14** (`#13–#26`) | Completed / *Tamamlandı* (`v3.3.0`) |
| **[v3.4](#v34--architectural-interop-hardware-ecosystems--smart-auditing)** | DXF Room Import, Blum/Hettich/Samet JSON, Real Gola & LED, Multi-Room, CSG Countertop, MCP Preview, NKBA Auditor, Sliding Tracks, Parametric Drawers, Templates, Back-to-Back Island, IFC/BIM & Revision Diff / *DXF Oda İçe Aktarım, Hırdavat JSON, Gerçek Gola & LED, Çoklu Oda, CSG Tezgah, MCP Önizleme, NKBA Denetçi, Sürgü Rayı, Parametrik Çekmece, Şablonlar, Çift Yönlü Ada, IFC/BIM & Revizyon Farkı* | **14** (`#27–#40`) | Completed / *Tamamlandı* (`14/14` ✓ — `v5.1.0`) |
| **[v4.0](#v40--photorealism-client-experience-curved-geometry--workshop-operations)** | PBR/Shadows, Interactive Web 3D Quote, Curved Cabinets, Multi-Currency, Barcode Tracking, AI Copilot, PNG Swatch Importer, Dynamic Lighting Studio, Capacity Schedule, Client Sign-Off, Field Pack & Auto-Reorder / *PBR/Gölgeler, Web 3D Teklif, Kavisli Dolap, Çoklu Döviz, Barkod Takibi, AI Pilot, PNG Doku İçe Aktarıcı, Dinamik Aydınlatma Stüdyosu, Kapasite Çizelgesi, Dijital Onay, Saha Paketi & Otomatik Sipariş* | **12** (`#41–#52`) | Completed / *Tamamlandı* (`12/12` ✓ — `v5.1.0`) |
| **[v5.0](#v50--portable-ecosystem-collaboration-extensibility--next-gen-rendering)** | `.fcad` Archive, LAN Sync, Parametric Macros, Offline Raytracer, 1:1 AR USDZ / VR Walkthrough, Accounting UBL-TR, Community Library Hub, i18n Packs, Batch Nesting & CNC Dry-Run / *`.fcad` Arşiv, LAN Senkronizasyon, Parametrik Makrolar, Çevrimdışı Raytracer, 1:1 AR USDZ / VR Gezinti, UBL-TR Muhasebe, Topluluk Kütüphanesi Hub, Dil Paketleri, Toplu Nesting & CNC Kuru Çalıştırma* | **10** (`#53–#62`) | Completed / *Tamamlandı* (`10/10` ✓ — `v5.1.0`) |
| **Total / Toplam** | **All Planned Roadmap Milestones** | **62** (`#01–#62`) | **62 / 62 Completed (100% — `v5.1.0`)** |

---

## v3.2 — 5S Foundation, Modular Architecture & Core Reliability
### *v3.2 — 5S Temel, Modüler Mimari & Çekirdek Güvenilirlik* (`12 Features: #01–#12`)

- [x] **#01 — 5S Workspace Disk Cleanup** / *5S Çalışma Alanı Disk Temizliği*: Remove stale local `target/` and archived `atolye-cad/node_modules/` bloat (~2.09 GB freed) while preserving active Cargo target cache and reference source archives.
- [x] **#02 — Open-Source Governance, MIT License & Formatting** / *Açık Kaynak Yönetişimi, MIT Lisansı & Kod Biçimlendirme*: Add standard MIT `LICENSE`, bilingual master `ROADMAP.md`, `rustfmt.toml`, and synced v3.2 documentation.
- [x] **#03 — Cross-Platform GitHub Actions CI Pipeline** / *Çapraz Platform GitHub Actions CI Hattı*: Automated `cargo test` and `-D warnings` checks on `windows-latest`, `ubuntu-latest`, and `macos-latest` for every push and PR to `main`.
- [x] **#04 — Modular Core Data Model (`src/core/types/`)** / *Modüler Çekirdek Veri Modeli Ayrıştırması*: Split monolithic `types.rs` into focused `cabinet.rs`, `room.rs`, `cam.rs`, and `erp.rs` modules with zero breaking imports and 100% SQLite serde compatibility.
- [x] **#05 — Modular UI Architecture (`designer_ui/` & `viewport3d/`)** / *Modüler Arayüz Ayrıştırması*: Decompose `designer_ui.rs` (`ribbon`, `catalog`, `custom_builder`, `auto_layout`, `room_panel`, `inspector`, `custom_cad`) and `viewport3d.rs` (`picking`, `scene`, `context_menu`) with zero behavior change.
- [x] **#06 — SQLite WAL Mode, Busy Timeout & Foreign Keys** / *SQLite WAL Modu, Bekleme Süresi & Yabancı Anahtarlar*: Enable `journal_mode=WAL`, `synchronous=NORMAL`, `busy_timeout=5000`, and `foreign_keys=ON` on every database open.
- [x] **#07 — Formal SQLite Schema Migrations & Atomic Transactions** / *Resmi SQLite Şema Migrasyonları & Atomik İşlemler*: Add `PRAGMA user_version` migrations (`0 → 1 → 2`), `BEGIN IMMEDIATE` multi-row transactions, and fast incremental in-memory cache updates.
- [x] **#08 — Atomic WAL-Safe Backup (`VACUUM INTO`) & Checked DB Errors** / *Atomik WAL-Güvenli Yedekleme & Hata Raporlama*: Replace file-copy backup with SQLite `VACUUM INTO`, eliminate silent `let _ =` write failures, and surface `last_db_error` cleanly.
- [x] **#09 — CAM Custom-Polygon Outward Kerf Compensation Fix** / *CAM Özel Çokgen Dışa Kerf Telafisi Düzeltmesi*: Implement winding-safe, miter-clamped outward 2D polygon offset so angled and custom CNC contour cuts accurately compensate for tool radius.
- [x] **#10 — Comprehensive Core Unit Test Suite** / *Çekirdek Modüller için Kapsamlı Birim Test Paketi*: Add thorough automated unit tests covering `database`, `cam_export`, `nesting` (overlap/kerf/grain invariants), `cost_engine`, and `custom_solid`.
- [x] **#11 — Cross-Platform System Fonts & Dynamic Version Sync** / *Çapraz Platform Yazı Tipleri & Dinamik Sürüm Senkronizasyonu*: Platform-aware font discovery for Windows, macOS, and Linux with graceful fallback plus single-source `CARGO_PKG_VERSION` across UI, CLI, and MCP.
- [x] **#12 — Panic-Free OpenGL Renderer & Poison-Safe Mutex Guards** / *Paniksiz OpenGL İşleyici & Zehir-Güvenli Mutex Korumaları*: Eliminate `panic!()`/`expect()` in `gl3d.rs` shader/VAO initialization and recover safely from poisoned mutex locks in `viewport3d`.

---

## v3.3 — Industrial CNC CAM, Shop-Floor Production & Pure-Rust Output
### *v3.3 — Endüstriyel CNC CAM, Atölye Üretimi & Saf Rust Çıktı* (`14 Features: #13–#26`)

- [x] **#13 — HOMAG / Weeke WoodWOP (`.mpr`) Post-Processor** / *HOMAG / Weeke WoodWOP (`.mpr`) Post-İşlemci*: Native parametric `.mpr` program export for industrial nesting & point-to-point CNC centers.
- [x] **#14 — Biesse bSolid / BiesseWorks (`.cix`) Post-Processor** / *Biesse bSolid / BiesseWorks (`.cix`) Post-İşlemci*: Native `.cix` macro export with panel workplane definitions, routing contours, and drilling cycles.
- [x] **#15 — SCM Maestro / Xilog (`.xxl`) & Felder (`.tcn`) Post-Processors** / *SCM Maestro / Xilog (`.xxl`) & Felder (`.tcn`) Post-İşlemcileri*: Native `.xxl` and `.tcn` CNC export supporting multi-spindle drilling heads and contour milling.
- [x] **#16 — 5-Face CNC Drilling & Horizontal Edge Boring** / *5 Yüzeyli CNC Delik & Yatay Kenar Delme*: Top, bottom, and 4-edge horizontal bore generation (`X+`, `X-`, `Y+`, `Y-`) for full point-to-point machining.
- [x] **#17 — Automatic Hinge Cup, Minifix & Dowel Machining Rules** / *Otomatik Menteşe Tası, Minifiks & Kavela İşleme Kuralları*: Parametric fastener spacing formulas tied to panel thickness, door height, and hardware brand presets.
- [x] **#18 — Parametric Back-Panel Dado/Groove & Rabbet Milling** / *Parametrik Arkalık Kanalı & Lamba Frezeleme*: Automatic saw/router dado toolpaths with synchronized back-panel oversize calculation in cutlists.
- [x] **#19 — Offcut / Remnant Sheet Stock Inventory & Reuse** / *Fire / Artık Plaka Stok Yönetimi & Yeniden Kullanım*: Track usable workshop remnants in SQLite and prioritize offcut consumption before opening new full sheets.
- [x] **#20 — Guillotine Beam-Saw Cut Sequence & Rip/Cross-Cut Optimizer** / *Giyotin Ebatlama Kesim Sırası & Boy/En Kesim Optimizasyonu*: Panel-saw friendly phase-by-phase rip/cross-cut plans with operator cutting instructions.
- [x] **#21 — QR & Barcode Part Labels with 4-Edge Banding & CNC ID** / *4 Kenar Bantlı & CNC Kodlu QR / Barkod Parça Etiketleri*: Print-ready thermal (`100×50mm`, `70×40mm`) and A4 part labels embedding inline SVG QR/Code-128 program IDs and edge-band arrows.
- [x] **#22 — Plumbing, Electrical & Gas Rough-In Elevation Drawings** / *Su, Gider, Elektrik & Doğalgaz Tesisat Aplikasyon Çizimleri*: Dedicated site-prep wall elevation sheets with exact centerline coordinates from floor and corner datums (GUI + MCP).
- [x] **#23 — Pure-Rust Native PDF Generator** / *Saf Rust Yerel PDF Üreteci*: Direct vector PDF 1.4 generation for quotes, BOM sheets, rough-in blueprints, and 4-view ISO manufacturing blueprints with zero browser dependency.
- [x] **#24 — Multi-Sheet Material Grouping & Grain-Matched Front Nesting** / *Çoklu Malzeme Gruplama & Damar Takibi (Grain-Matching) Kapak Yerleşimi*: Keep adjacent drawer fronts and tall cabinet doors aligned in continuous wood-grain clusters on the sheet.
- [x] **#25 — Edge-Banding Pre-Milling & Oversize Trim Allowances** / *Kenar Bantlama Ön Freze & Fazla Pay Ayarları*: Distinct finished size vs. saw cut size accounting for `0.4mm`/`0.8mm`/`1mm`/`2mm` edge tape and edgebander pre-milling.
- [x] **#26 — CNC Tool Library & 2D Multi-Pass Toolpath Simulation** / *CNC Takım Kütüphanesi & 2D Çok Pasolu Takım Yolu Simülasyonu*: Configurable tool magazine (spindle RPM, feed/plunge, stepdown) with interactive 2D animated cut verification.

---

## v3.4 — Architectural Interop, Hardware Ecosystems & Smart Auditing
### *v3.4 — Mimari Veri Alışverişi, Hırdavat Ekosistemleri & Akıllı Denetim* (`14 Features: #27–#40`)

- [x] **#27 — Architectural 2D DXF Room & Floorplan Importer** / *Mimari 2D DXF Oda & Kat Planı İçe Aktarıcı*: Import AutoCAD DXF walls, columns, windows, doors, and scale calibration directly into `RoomDesign`.
- [x] **#28 — Open JSON Hardware Catalog (Blum, Hettich, Samet, Grass)** / *Açık JSON Hırdavat Kataloğu (Blum, Hettich, Samet, Grass)*: Extensible JSON definitions for hinges, runners, lift systems, drilling templates, and unit pricing.
- [x] **#29 — Real Recessed Gola Handle Profiles (L-Gola & C-Gola)** / *Gerçek Gömme Gola Kulp Profilleri (L-Gola & C-Gola)*: True 3D aluminum profiles, automatic side-panel Gola cutouts, adjusted door heights, and linear profile BOM.
- [x] **#30 — Integrated LED Strip Channels & Under-Cabinet Lighting** / *Entegre LED Profil Kanalları & Tezgah Altı Aydınlatma*: Parametric milled aluminum LED grooves on upper/wardrobe panels plus transformer, diffuser, and meterage BOM.
- [x] **#31 — Multi-Room & Whole-Home Project Support** / *Çoklu Oda & Tüm Ev Proje Desteği*: Group Kitchen, Master Wardrobe, Bathroom Vanity, and Living TV Unit under one client project with unified quoting and combined sheet nesting.
- [x] **#32 — CSG Countertop Engine with Sink/Hob Cutouts & Waterfall Edges** / *Evye/Ocak Kesimli & Şelale Yanlı CSG Tezgah Motoru*: Exact boolean cutouts for undermount/topmount sinks and hobs, mitered L/U seams, backsplash slabs, and countertop CNC DXF.
- [x] **#33 — MCP Headless Viewport Screenshot Preview (`capture_viewport_preview`)** / *MCP Headless 3D/2D Görünüm Önizleme (`capture_viewport_preview`)*: Allow AI agents to render dual-panel 2D architectural plan + Z-buffered 3D isometric PNG snapshots headlessly to visually verify designs.
- [x] **#34 — NKBA & Ergonomic Kitchen/Wardrobe Standards Auditor** / *NKBA & Ergonomik Mutfak/Gardırop Standartları Denetçisi*: Automated scoring for work-triangle distances, appliance landing spaces, aisle clearances, and door-swing interference (GUI + MCP).
- [x] **#35 — Sliding Wardrobe Door Systems & Aluminum Track Engine** / *Sürgülü Gardırop Kapak Sistemleri & Alüminyum Ray Motoru*: 2/3/4-door sliding mechanics, overlap math, top/bottom tracks, soft-close kits, and segmented glass/mirror panels.
- [x] **#36 — Parametric Drawer Box Builder (Tandembox / Legrabox / Wooden)** / *Parametrik Çekmece Kasası Üreteci*: Automatic clearance deductions for metal-sided systems, dovetail/dowel wooden boxes, inner drawers, and sink U-cutout drawers.
- [x] **#37 — Custom Cabinet Template Library & Reusable User Presets** / *Özel Dolap Şablon Kütüphanesi & Yeniden Kullanılabilir Kullanıcı Önayarları*: Save customized cabinets with hardware/finish rules into a searchable personal workshop catalog.
- [x] **#38 — Parametric Island, Peninsula & Breakfast Bar Modules** / *Parametrik Ada, Yarımada & Kahvaltı Barı Modülleri*: Back-to-back cabinets, decorative rear paneling, seating overhang bracing, and waterfall countertop joins.
- [x] **#39 — IFC / BIM Basic Export for Architectural Coordination** / *Mimari Koordinasyon için Temel IFC / BIM Dışa Aktarımı*: Export spatial walls, fixtures, and cabinetry bounding geometry to open BIM workflows.
- [x] **#40 — Automated Revision Diff & Change-Order Cost Comparison** / *Otomatik Revizyon Karşılaştırma & Değişiklik Maliyet Farkı*: Side-by-side cabinet, material, and price delta report between saved project quote revisions.

---

## v4.0 — Photorealism, Client Experience, Curved Geometry & Workshop Operations
### *v4.0 — Fotogerçekçilik, Müşteri Deneyimi, Kavisli Geometri & Atölye Operasyonları* (`12 Features: #41–#52`)

- [x] **#41 — Real-Time OpenGL PBR Materials & Soft Shadow Mapping** / *Gerçek Zamanlı OpenGL PBR Malzemeler & Yumuşak Gölgeleme*: Physically based metallic/roughness shading, wood-grain normal maps, directional shadows, and subtle ambient occlusion.
- [x] **#42 — Interactive Self-Contained Web 3D Quote Viewer (glTF / HTML)** / *Etkileşimli Tek Dosya Web 3D Teklif Görüntüleyici*: Export a single shareable HTML/glTF package allowing clients to orbit the 3D kitchen, switch finish options, and review totals in any browser.
- [x] **#43 — Curved, Radius & Slatted (Fluted) Cabinet Geometry** / *Kavisli, Radyuslu & Çıtalı (Fluted) Dolap Geometrisi*: Convex/concave curved end cabinets, kerf-bending slot patterns, and parametric fluted/slatted tambour door fronts.
- [x] **#44 — Multi-Currency ERP, Live Exchange Rates & Tax Profiles** / *Çoklu Para Birimi (TRY/USD/EUR/GBP), Kur Yönetimi & Vergi Profilleri*: Currency conversion on material purchase prices, customer quotes, and regional VAT/tax presets.
- [x] **#45 — Shop-Floor Barcode / QR Production Stage Tracking** / *Atölye Barkod / QR Üretim İstasyonu Takibi*: Scan part labels at Cutting, Edgebanding, CNC, Assembly, QC, and Delivery stations to track real-time work-order progress.
- [x] **#46 — Embedded AI Design Copilot Panel (Built on MCP Engine)** / *Gömülü AI Tasarım Yardımcı Pilot Paneli*: Native chat/action sidebar driving FurniCAD's MCP tools for natural-language layout generation, health checks, and cost optimization.
- [x] **#47 — Custom Material Texture Importer (Egger / Kastamonu / Kronospan)** / *Özel Malzeme Doku İçe Aktarıcı*: Import high-resolution decor swatches with physical tile scale (mm), gloss level, and matched PVC edge-band pairing.
- [x] **#48 — Dynamic Lighting Studio & Day/Night Scene Presets** / *Dinamik Aydınlatma Stüdyosu & Gündüz/Gece Sahne Önayarları*: Window daylight angle, interior spot lights, warm under-cabinet LED glow, and exposure/tone controls.
- [x] **#49 — Workshop Capacity Scheduler & Delivery Gantt Timeline** / *Atölye Kapasite Planlama & Teslimat Gantt Çizelgesi*: Schedule approved work orders across cutting, CNC, assembly, and installation crews with bottleneck alerts.
- [x] **#50 — Customer Quote Approval Package & Digital Sign-Off Log** / *Müşteri Teklif Onay Paketi & Dijital Onay Kaydı*: Version-locked client approval summary with timestamped revision lock before production release.
- [x] **#51 — Installer Field Pack (Mobile-Friendly HTML Assembly Guide)** / *Montaj Ekibi Saha Paketi (Mobil Uyumlu HTML Montaj Kılavuzu)*: Offline mobile-responsive packet with wall elevations, module order, hardware checklist, and site notes.
- [x] **#52 — Automated Supplier Purchase Order & Low-Stock Reorder Alerts** / *Otomatik Tedarikçi Sipariş Formu & Kritik Stok Uyarıları*: One-click consolidated PO generation from approved project BOM deficits against current SQLite inventory.

---

## v5.0 — Portable Ecosystem, Collaboration, Extensibility & Next-Gen Rendering
### *v5.0 — Taşınabilir Ekosistem, İşbirliği, Genişletilebilirlik & Yeni Nesil Render* (`10 Features: #53–#62`)

- [x] **#53 — Self-Contained `.fcad` Portable Project Archive Format** / *Kendi Kendine Yeten `.fcad` Taşınabilir Proje Arşiv Formatı*: Single-file compressed project bundle containing design JSON, custom textures, imported meshes, hardware presets, and revision snapshots.
- [x] **#54 — Multi-Seat Workshop LAN & Optional Cloud Sync** / *Çok Kullanıcılı Atölye LAN & İsteğe Bağlı Bulut Senkronizasyonu*: Synchronize projects, inventory, and work orders safely across showroom sales desks, CNC PCs, and shop-floor terminals.
- [x] **#55 — Parametric Plugin & Scripting Macro Engine (Rhai / Lua / WASM)** / *Parametrik Eklenti & Makro Motoru*: Safe sandboxed scripting API for custom parametric cabinet generators, pricing formulas, and custom CNC post-processors.
- [x] **#56 — Built-In Offline Path-Tracing Photorealistic Renderer** / *Dahili Çevrimdışı Path-Tracing Fotogerçekçi Render Motoru*: Progressive global-illumination ray/path tracer for studio-grade 4K client presentation renders.
- [x] **#57 — VR / AR Room Walkthrough Export (glTF / USDZ)** / *VR / AR Oda Gezintisi Dışa Aktarımı*: Scale-accurate 1:1 AR/VR export so clients can walk through their kitchen or wardrobe on mobile or headset devices.
- [x] **#58 — Bi-Directional Accounting & E-Invoice Connectors** / *Çift Yönlü Muhasebe & E-Fatura Entegrasyon Bağlayıcıları*: Open export/webhook bridge for syncing invoices, accounts receivable, and stock movements with external accounting systems.
- [x] **#59 — Community Catalog & Manufacturer Library Hub** / *Topluluk Kataloğu & Üretici Kütüphanesi Paylaşım Merkezi*: Curated open repository for community-contributed cabinet modules, decor packs, and verified hardware drilling templates.
- [x] **#60 — Extensible Community Localization Packs (DE, FR, ES, AR, RU)** / *Genişletilebilir Çok Dilli Yerelleştirme Paketleri*: Externalized JSON/TOML language packs beyond built-in English & Turkish with RTL layout readiness.
- [x] **#61 — Multi-Project Batch Nesting Optimizer** / *Çoklu Proje Birleştirilmiş Otomatik Plaka Nesting Optimizasyonu*: Combine same-material parts across multiple weekly workshop orders onto shared sheets to maximize yield and minimize scrap.
- [x] **#62 — Full Machine Digital-Twin & Collision-Checked CNC Dry Run** / *Tam Makine Dijital İkizi & Çarpışma Kontrollü CNC Kuru Çalıştırma Simülasyonu*: Simulate clamps, vacuum pods, spindle head clearance, and full G-code/MPR execution before cutting real boards.

---

## Contributing & Feedback / Katkı ve Geri Bildirim

- Licensed under the **[MIT License](LICENSE)**.
- Feature discussions, bug reports, and pull requests are welcome at [github.com/Auri3l/FurniCAD](https://github.com/Auri3l/FurniCAD).
