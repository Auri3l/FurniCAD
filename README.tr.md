<p align="center">
  <strong><a href="README.md">English</a> | Türkçe | <a href="ROADMAP.md">Yol Haritası (62/62 — %100 Tamamlandı)</a> | <a href="LICENSE">MIT Lisansı</a></strong>
</p>

# FurniCAD (`AtolyeCAD Rust Edition`)

[![Sürüm](https://img.shields.io/badge/version-v5.2.0-blue.svg)](https://github.com/Auri3l/FurniCAD/releases/tag/v5.2.0)
[![Lisans: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Yol Haritası](https://img.shields.io/badge/Yol%20Haritas%C4%B1-62%2F62%20Tamamland%C4%B1%20(%25100)%20%7C%20v5.2-10B981.svg)](ROADMAP.md)
[![CI](https://github.com/Auri3l/FurniCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/Auri3l/FurniCAD/actions/workflows/ci.yml)
[![Dil](https://img.shields.io/badge/UI%20%26%20CAM-T%C3%BCrk%C3%A7e%20%7C%20English%20%7C%20JSON-0EA5E9.svg)](#canlı-çift-dilli-arayüz-tr--en)
[![Dil](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Renderer](https://img.shields.io/badge/OpenGL-3.3%20%2B%20Raytracer%20%2B%20AR%2FVR-5586A4.svg)](https://github.com/grovesNL/glow)
[![UI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe%200.31-3B82F6.svg)](https://github.com/emilk/egui)
[![Veritabanı](https://img.shields.io/badge/SQLite-3%20(WAL%20%7C%20LAN%20Sync)-003B57.svg)](https://www.sqlite.org/)
[![MCP](https://img.shields.io/badge/MCP-27%20Ara%C3%A7%20%7C%20JSON--RPC%202.0-7C3AED.svg)](#mcp-sunucusu-ai-ajan-entegrasyonu)

**FurniCAD**, mobilya ve mutfak/gardırop atölyeleri için tamamen **saf Rust** ile geliştirilmiş açık kaynaklı, tek dosya (standalone) ve çoklu platform (**Windows, macOS ve Linux/Ubuntu X11 & Wayland**) destekli **3D/2D Parametrik CAD/CAM/BIM, 1:1 AR/VR USDZ & Dinamik Aydınlatma Stüdyosu, Tekil Modül Analiz Stüdyosu, Çoklu Proje Toplu Nesting, CNC Kuru Çalıştırma Simülatörü, Çevrimdışı Stüdyo Raytracer, Teknik İmalat Resmi, Maliyet/Teklif (BOM), Atölye ERP, Topluluk Kütüphanesi Hub ve Dahili 27 Araçlı MCP Sunucusu** masaüstü uygulamasıdır — **Ana Yol Haritası'nın %100'ü (62/62) ve `v5.2.0` iş akışı & Linux iyileştirmeleri dahildir**.

Kurulum, dış veritabanı sunucusu veya çalışma zamanı bağımlılığı gerektirmez: tek bir `AtolyeCAD.exe` dosyası içinde **Dinamik Gündüz/Akşam/Gece LED/Showroom Aydınlatma Stüdyosu** destekli OpenGL 3.3 3D motoru + **dahili saf-Rust BVH çevrimdışı yazılım ışın izleyicisi (Raytracer)**, **1:1 AR Apple USDZ (`.usdz`/`.usda`) & Birinci Şahıs WebGL VR Gezinti** (`vr_gezinti.html`), FNV-1a doğrulamalı **`.fcad` taşınabilir proje arşivleri**, **IFC 2x3 / BIM dışa aktarımı**, çevrimdışı tek dosya İnteraktif 3D Web Teklif Görüntüleyici (`musteri_3d_sunum.html`) ve glTF 2.0 (`sahne_3d.gltf`), sürgülü gardırop ray & ayna motoru, **Tandembox / Legrabox / Sifon U-Kesimli parametrik çekmece kasası üreteci**, gizli çelik destek konsollu çift yönlü ada modülleri, PNG malzeme doku içe aktarıcı (Egger / Kastamonu / Kronospan), dahili **Topluluk Kataloğu & Üretici Kütüphanesi Hub**, sürüm kilitli **Müşteri Dijital Onay & İmza Kaydı**, 2D Plan/Cephe çizim motoru + saf Rust DXF oda içe aktarıcı, kullanıcı dolap şablon kütüphanesi, güvenli **parametrik JSON makro motoru**, üretici hırdavat profilleri (Blum, Hettich, Samet, Grass), çok odalı projeler, NKBA ergonomi denetçisi, **çoklu proje toplu plaka nesting**, **çarpışma kontrollü CNC kuru çalıştırma simülatörü** + 6 endüstriyel CNC post-işlemcisi (`.nc`, `.mpr`, `.cix`, `.xxl`, `.tcn`, DXF), 5 yüzeyli delik, fire plaka stoğu, saf Rust Vektör PDF 1.4, mobil **Montaj Saha Paketi (HTML)**, **UBL-TR 2.1 muhasebe JSON**, revizyon fark raporu, kritik stok otomatik sipariş uyarısı, atölye kapasite çizelgesi, **LAN ortak klasör atomik senkronizasyonu**, canlı **Türkçe / İngilizce (`TR | EN`) + harici JSON dil paketleri**, uygulama içi **Doğal Dil Tasarım Asistanı (Copilot)** ve AI ajanları için **27 araçlı MCP sunucusu** yer alır.

---

## Canlı Çift Dilli Arayüz (TR | EN)

Üst başlıktaki **`EN | TR`** dil düğmesi, **Görünüm → Dil / Language** menüsü, **Ayarlar** sekmesi veya MCP `set_language` aracı üzerinden uygulama çalışırken anlık olarak **Türkçe** ve **İngilizce** arasında geçiş yapabilirsiniz. Dil tercihi SQLite (`app_prefs`) içinde kalıcı olarak saklanır; kesim listesi, hırdavat BOM, 4 görünüşlü teknik resimler, dışa aktarımlar ve pencere başlığı anında seçili dilde yenilenir.

---

## Ekran Görüntüleri (Screenshots)

### 1. 3D OpenGL + 2D Plan Senkron Tasarım Ekranı (Gerçek Dünya Mutfak Standartları)
*Buzdolabı + havalandırma bacalı üst dolap, ankastre fırın boy dolabı, bulaşık makinesi nişi, tek üst datum hizalaması, ViewCube yön küpü ve canlı 2D plan senkronizasyonu.*

![3D ve 2D Senkron Mutfak Tasarımı](docs/screenshots/01-designer-3d-2d.png)

### 2. 45° Pahlı Oda (`135°` Köşe) & Parametrik Açılı Köşe Dolabı
*45° pahlı oda şablonunda `135°` iç duvar açıları, duvara manyetik oturan `135°` parametrik köşe modülü, 3D eksen gizmosu ve 2D plan açı/ölçü zinciri.*

![45 Derece Pahlı Oda ve 135 Derece Köşe Dolabı](docs/screenshots/02-angled-45-corner.png)

### 3. Serbest Açılı (`120°`) Oda & Çapraz Ön Kapaklı Köşe Modülü
*`45°–175°` aralığında serbest köşe açısı tanımlama, `120°` çapraz ön kapaklı parametrik köşe geometrisi ve sağ özellikler denetçisi.*

![120 Derece Serbest Köşe Odası ve Çapraz Kapaklı Dolap](docs/screenshots/03-custom-120-diagonal-corner.png)

### 4. Modül Bazlı 4 Görünüşlü Teknik İmalat Resmi & ISO/TS Antet
*Her modül için otomatik üretilen Ön Görünüş, Yan Kesit A-A, Üst Kesit B-B, İzometrik Montaj & Parça No balonları, ISO/TS teknik antet ve 4 kenar PVC bantlı parça tablosu (SVG / AutoCAD DXF / HTML Kitapçık).*

![Modül Bazlı 4 Görünüşlü Teknik İmalat Resmi](docs/screenshots/04-module-manufacturing-drawing.png)

### 5. İmalat, Plaka Nesting (MaxRects / Giyotin) & CNC CAM
*Plaka yerleşim haritası, plaka verimlilik ve fire analizi, 4 kenar PVC bantlı Optimik tarzı kesim listesi, DXF ve GRBL / Mach3 G-Kodu üretimi.*

![Plaka Nesting ve CNC CAM Ekranı](docs/screenshots/05-cnc-nesting.png)

### 6. Teklif, Maliyet Analizi (BOM) & Atölye ERP
*Plaka, masif/özel panel, tezgah metrajı, PVC kenar bandı, hırdavat, işçilik, kâr marjı ve KDV kalemleriyle anlık teklif hesaplama, PDF/HTML teklif ve stoktan düşerek üretime aktarım.*

![Teklif ve Maliyet Analizi Ekranı](docs/screenshots/06-quote-bom.png)

### 7. Dahili 27 Araçlı Rust MCP Sunucusu (AI Ajan Entegrasyonu, Tekil Modül Analizi, AR/VR USDZ, Topluluk Hub, Raytracer, Toplu Nesting, CNC Kuru Çalıştırma & BIM)
*Claude Desktop, Cursor ve Antigravity gibi AI ajanları için tek tıkla kopyalanabilir JSON-RPC 2.0 `stdio` yapılandırması, tekil modül mühendislik analizi (`analyze_single_module`), 1:1 AR Apple USDZ & VR gezinti dışa aktarımı (`export_ar_vr_walkthrough`), Topluluk Kütüphanesi Hub paket yöneticisi (`community_library_hub`), headless 2D/3D PNG görsel önizleme (`capture_viewport_preview`), çevrimdışı stüdyo ışın izleyicisi (`render_raytrace_studio`), `.fcad`/IFC/Saha Paketi/UBL-TR dışa aktarımı (`export_fcad_and_ifc`), çoklu proje toplu nesting (`run_batch_nesting`), CNC çarpışma kuru çalıştırma simülasyonu (`simulate_cnc_dry_run`), NKBA ergonomi denetimi, Web 3D/glTF 2.0 dışa aktarımı ve 27 canlı CAD/CAM/BIM/ERP aracı.*

![Dahili MCP Sunucusu Penceresi](docs/screenshots/07-mcp-server.png)

### 8. Canlı `EN | TR` Çift Dil Desteği (Tam İngilizce Arayüz, Teknik Resim & Teklif)
*Üst başlıktaki `EN | TR` düğmesiyle tek tıkla tam İngilizce arayüze, teknik imalat resimlerine ve teklif çıktısına anlık geçiş.*

![Tam İngilizce Tasarım Ekranı ve Canlı TR/EN Geçişi](docs/screenshots/08-designer-english.png)

![İngilizce 4 Görünüşlü Teknik İmalat Resmi](docs/screenshots/09-module-blueprint-english.png)

![İngilizce Teklif ve Maliyet Analizi Ekranı](docs/screenshots/10-quote-english.png)

---

## Öne Çıkan Özellikler

1. **Canlı Çift Dilli Arayüz & Üretim Motoru (`TR | EN`):**
   - Üst başlıkta tek tıkla **Türkçe** ve **İngilizce** geçişi, SQLite kalıcılığı.
   - Tüm menüler, katalog, sağ denetçi, 3D/2D görünüm ipuçları, kesim listesi, hırdavat BOM, 4 görünüşlü teknik imalat resimleri (SVG/DXF/HTML), raporlar ve MCP araç açıklamaları seçili dilde anlık yenilenir.
2. **3D OpenGL & İnteraktif 2D Plan / Cephe (Elevation) CAD:**
   - **CAD (Orta: Pan)** ve **Blender (Orta: Orbit)** navigasyon profilleri, imlece odaklı üstel zoom, etkileşimli **ViewCube**, **Perspektif / Ortografik** geçişi ve `F` / `Home` ile sahneye sığdırma.
   - **2D Plan & Kaya Gibi Sabit Bölünmüş Ekran Ayırıcısı:** Tam bıraktığınız yükseklikte kilitli kalan ve yeniden boyutlandırmada sahne merkezini koruyan özel 3D/2D ayırıcı (`plan_split_ratio`); Pencere (Window) & Kesişim (Crossing) çoklu seçim, çoklu sürükleme, kenardan boyutlandırma tutamakları, tıklanabilir duvarlar/köşeler ve canlı mesafe kılavuzları.
   - **Tıklanabilir 3D/2D Duvarlar & 3 Kademeli Kesit Duvar Modu (`Tam | ½ Duvar | Gizle`):** 3D veya 2D'de herhangi bir duvara tıklayarak **Duvar Denetçisi**'ni (Uzunluk, Yükseklik, Kalınlık düzenleme, hızlı dolap/pencere/priz ekleme, 2D cepheye geçiş) veya sağ tık bağlam menüsünü açın; duvarları **Tam**, **Yarım Yükseklik (1/2 mimari kesit kapağıyla)** ve **Gizli** modları arasında tek tıkla değiştirin.
   - **Tekil Modül Analiz Stüdyosu (`İzole Et`):** Tek tıkla seçili modülü temiz bir stüdyo analiz ızgarası üzerinde izole ederek canlı **Mühendislik HUD** panelini (ağırlık kg, plaka alanı m², 4 kenar PVC metrajı, CNC delik/kanal, iç hacim litre, paylaştırılmış maliyet, raf açıklığı/menteşe/havalandırma uyarıları ve parça/hırdavat dökümü) görüntüleyin.
   - **2D Cephe:** 3D + Sağ Denetçi ile canlı senkron seçim, 3 kademeli otomatik CAD ölçü zinciri, kapak açılış yönü çizgileri ve kolon kertme (`KERTME`) rozeti.
   - **3D Araçlar, Dinamik Aydınlatma Stüdyosu & Gelişmiş Stüdyo PBR:** Doğrudan raycast seçim/taşıma (`Shift` ile Y kotu), eksen kısıtlı **3D Transform Gizmo**, **İç Röntgen (`X`)**, katı çarpışma kilidi, sağ tık **Interchangeable** anlık modül dönüşümü, **Dinamik Aydınlatma Stüdyosu** (`Gündüz | Akşam | Gece LED | Showroom` önayarları, pozlama sürgüsü ve dolap altı sıcak LED ışıması) ve 4 görüntüleme modu (*Tel Kafes, CAD, Tam 3D, prosedürel ahşap damar kabartmalı, mermer damar kontrastlı, yarımküre IBL ve zemin temas AO destekli Stüdyo PBR + PNG dışa aktarım*).
   - **Sürgülü Gardırop Rayları, Parametrik Çekmece Kasaları, Çift Yönlü Adalar & Kavisli Kerf-Bükme:** 26mm bindirmeli 2/3/4 kapaklı sürgü rayları, üst/alt alüminyum ray + fren BOM'u ve opsiyonel ayna bölmeleri; **Tandembox / Legrabox / Ahşap 16mm / Sifon U-Kesimli** parametrik çekmece kasaları (8 noktalı CNC sifon U-oyuğu ile); gizli çelik destek konsollu çift yönlü ada modülleri + 45° şelale yan panelleri ve kavisli kerf-bükme (`0–350mm`) yanları.
   - **1:1 AR Apple USDZ, Birinci Şahıs VR Gezinti, İnteraktif Web 3D Teklif & glTF 2.0:** Sıfır bağımlılıklı **Apple AR Quick Look `.usdz` / `.usda`**, çevrimdışı **1:1 Birinci Şahıs WebGL VR Gezinti** (`vr_gezinti.html`: 1.65m göz yüksekliği, WASD + mobil sanal joystick + stereo VR), tek dosya HTML5 3D müşteri sunumu (`musteri_3d_sunum.html`) ve standart glTF 2.0 (`sahne_3d.gltf`).
3. **45°–175° Serbest Açılı Odalar, DXF Kat Planı İçe Aktarım & Çok Odalı Projeler:**
   - I / L / U / 45° Pahlı oda şablonları, `45°–175°` özel duvar köşe açısı düzenleme ve saf Rust **AutoCAD DXF Oda Planı İçe Aktarıcı** (`LINE`/`LWPOLYLINE`/`POLYLINE`, otomatik birim ölçekleme).
   - **Çok Odalı Proje Hiyerarşisi:** Mutfak, Gardırop, Banyo ve TV Ünitesi odalarını tek müşteri projesi altında yönetin; üst çubuktaki oda seçici (`+ Oda`) ile anında geçiş yapın.
   - İç duvar köşelerini otomatik algılama, 90° ve açılı (`120°`, `135°` vb.) L-Köşe ve çapraz ön kapaklı köşe modüllerini manyetik hizalama.
4. **Üretici Hırdavat Profilleri, Gerçek Gola & LED Kanalları, 3D Tezgah Kesimleri & NKBA Denetçisi:**
   - **Blum, Hettich, Samet, Grass & Genel** JSON hırdavat profilleri ile markaya özel CNC menteşe tası ekseni, vida aralığı, ray boşluğu ve marka BOM dökümü.
   - **Gerçek Gömme Gola & CNC LED Kanalları:** 28mm kapak/üst çekmece Gola düşümü + fırçalanmış alüminyum 3D profil + profil/tapa BOM; CNC `16×8mm` LED kanalı + sıcak ışık 3D önizleme + şerit/trafo BOM.
   - **Gerçek 3D Evye/Ocak Tezgah Kesimleri & Tezgah Mermerci DXF:** 4 şeritli gerçek 3D tezgah kesim açıklığı, gömme çelik evye/cam ocak ve AutoCAD R12 Mermerci DXF (`TEZGAH_DIS`, `EVYE_KESIM`, `OCAK_KESIM`, `BATARYA_DELIK`, `OLCU`).
   - **Canlı NKBA İş Üçgeni & Ergonomi Denetçisi:** Evye–Ocak–Buzdolabı üçgen çevresi/kenarları, bulaşık makinesi mesafesi, davlumbaz yüksekliği ve koridor genişliği için anlık `0–100` puanlama.
   - Tesisata duyarlı **Otomatik Mutfak/Gardırop Yerleşimi** (hayalet önizlemeli), **3 Kademeli Yüzey Stilleri**, **Malzeme Uzlaştırma Çekmecesi** ve **Adlandırılmış Geri Al / İleri Al Geçmişi**.
5. **Modül Bazlı 4 Görünüşlü Teknik İmalat Resimleri, Tesisat Aplikasyon & Saf Rust PDF 1.4:**
   - Her modül için Ön Görünüş, Yan Kesit A-A, Üst Kesit B-B, İzometrik Montaj & Parça No balonları, ISO/TS teknik antet ve 4 kenar PVC kenar bandı tablosu.
   - Şantiye öncesi **Tesisat Ön Hazırlık (Rough-In) Aplikasyon Paftası** (duvar bazlı su, gider, elektrik, doğalgaz ve davlumbaz baca koordinatları).
   - Tek modül **SVG**, **AutoCAD DXF**, yazdırılabilir **HTML Modüller Kitapçığı** ve tarayıcı bağımlılıksız **Saf Rust Vektör PDF 1.4** (`imalat_paftalari.pdf`, `tesisat_on_hazirlik.pdf`, `teklif.pdf`) dışa aktarımı.
6. **Optimik Tarzı Kesim Listesi, Fire Plaka Nesting & Endüstriyel CNC CAM:**
   - Parça satırlarında görsel 4 kenar PVC bant diyagramı (`0.4mm` / `≥0.8mm` renk kodlu), arama, malzeme filtresi ve harici **Optimik CSV Kesim Listesi İçe Aktarma**.
   - **MaxRects** ve **Giyotin** plaka yerleşimi, **Fire / Artık Plaka Yeniden Kullanım & Geri Kazanım**, **Damar Takibi (Grain-Matching) Kapak Gruplama** ve **Ebatlama Makinesi Kesim Sırası**.
   - **6 CNC Post-İşlemcisi & 5 Yüzeyli Yatay Delik:** AutoCAD DXF, GRBL & Mach3 G-Kodu (`.nc`), **HOMAG WoodWOP (`.mpr`)**, **Biesse (`.cix`)**, **SCM Xilog (`.xxl`)** ve **Felder (`.tcn`)**.
   - **Inline SVG QR & Code-128B Parça Etiketleri** (`100×50mm` termal ızgara, 4 kenar PVC okları ve CNC dosya adı) ve **Tek Tıkla Atölye Paketi Dışa Aktarım**.
7. **Teklif, 3 Kademeli Opsiyon, Çoklu Döviz ERP & Atölye Barkod Takibi (SQLite):**
   - Özel 2D→3D parça CAD (radyus/pah), otomatik kolon/kiriş kertme, tezgah/taç/süpürgelik metrajı.
   - **Çoklu Döviz Kuru (TRY/EUR/USD)** (`fx_eur_try`, `fx_usd_try`) ve yan yana **3 Kademeli Opsiyon Teklifi (`Ekonomik | Standart | Premium`)**.
   - **Atölye Barkod / QR İstasyon Takibi:** Parça barkodlarını okutarak 6 üretim istasyonunda (`Kesim → Bantlama → CNC → Montaj → Kalite Kontrol → Teslimat`) canlı SQLite iş emri ilerleyişi takibi.
   - **Özel PNG Malzeme Doku İçe Aktarıcı & Müşteri Dijital Onay Kilidi:** Egger/Kastamonu/Kronospan PNG dekor görsellerini doku ölçeği (`mm`), parlaklık ve otomatik baskın renk çıkarımıyla malzeme stoğuna aktarın; müşteri teklif onaylarını deterministik FNV-1a mührüyle (`APV-...`) kilitleyip yazdırılabilir HTML onay paketi oluşturun.
   - **Topluluk Kataloğu & Üretici Kütüphanesi Hub:** Dahili Egger 2026, Kastamonu/Kronospan, Blum/Hettich/Samet/Grass hırdavat ve v5.1 özel dolap paketlerini (`library/community_catalog.json`) tek tıkla yükleyin veya kendi şablonlarınızı JSON paketi olarak paylaşın.
   - **Teklif/revizyon, cari hesaplar, kasa/çek, stok + Fire Plaka Stoğu, satın alma, personel ve iş emri takibi.**
8. **Taşınabilir Ekosistem (`.fcad`), IFC/BIM, Çevrimdışı Raytracer, Parametrik Makro Motoru & LAN Senkronizasyonu:**
   - **`.fcad` Taşınabilir Proje Arşivleri & IFC 2x3 BIM Dışa Aktarım:** Malzeme, hırdavat ve kayıtlı dolap şablonlarını içeren FNV-1a doğrulamalı tek dosya proje paketleri ve ISO-10303-21 `.ifc` mimari koordinasyon çıktısı.
   - **Kullanıcı Dolap Şablon Kütüphanesi & Parametrik Makro Motoru:** Özelleştirilmiş dolapları *"Kayıtlı Şablonlarım"* kataloğuna kaydedip tek tıkla yerleştirin; güvenli formül tabanlı JSON makroları çalıştırın.
   - **Dahili Çevrimdışı Stüdyo Raytracer:** Gölgeli, yarımküre GI, Fresnel yansımalı ve ACES ton eşlemeli BVH hızlandırmalı saf-Rust ışın izleyici ile hem arayüzden hem MCP'den stüdyo PNG render alın.
   - **Çoklu Proje Toplu Nesting & Çarpışma Kontrollü CNC Kuru Çalıştırma:** Birden fazla atölye projesini ortak plakalarda birleştirip plaka tasarrufunu görün; kesim öncesi plaka sınırları, Z derinliği, vakum/mengene bölgeleri ve tahmini çevrim süresini simüle edin.
   - **Mobil Montaj Saha Paketi, UBL-TR Muhasebe, Revizyon Farkı, Kritik Stok & LAN Senkronizasyonu:** Çevrimdışı mobil uyumlu montaj kontrol listesi (`localStorage`), UBL-TR 2.1 fatura JSON, revizyon maliyet/dolap fark raporu, eksik stoklar için tek tıkla satın alma siparişi, atölye kapasite çizelgesi, harici JSON dil paketleri ve WAL-güvenli ortak klasör LAN senkronizasyonu.
9. **Uygulama İçi Tasarım Asistanı & Dahili 27 Araçlı Rust MCP Sunucusu (`--mcp`):**
   - Üst şeritte canlı **Çift Dilli Tasarım Asistanı (Copilot)** çubuğu (`TR | EN`), hızlı kısayol çipleri (`Blum`, `Gola`, `LED`, `Krom Ayak`, `Ergonomi`) ve geri alma/kaydetme destekli doğal dil komutları.
   - Harici Python/Node servisi olmadan doğrudan `AtolyeCAD.exe --mcp` üzerinden AI ajanlarına tam tasarım, tekil modül mühendislik analizi (`analyze_single_module`), 1:1 AR USDZ & VR gezinti (`export_ar_vr_walkthrough`), Topluluk Kütüphanesi Hub (`community_library_hub`), stüdyo raytracing (`render_raytrace_studio`), `.fcad`/IFC/Saha Paketi/UBL-TR (`export_fcad_and_ifc`), çoklu proje toplu nesting (`run_batch_nesting`), CNC çarpışma kuru çalıştırma (`simulate_cnc_dry_run`), headless 2D/3D PNG önizleme, Web 3D/glTF 2.0, NKBA ergonomi, DXF oda içe aktarım, BOM, endüstriyel CNC, saf Rust PDF ve teknik resim otomasyonu sunar.

---

## Hızlı Başlangıç

### Hazır Windows x64 Sürümünü İndirin (Önerilen)
1. [GitHub Releases (`v5.2.0`)](https://github.com/Auri3l/FurniCAD/releases/tag/v5.2.0) sayfasından **`AtolyeCAD.exe`** dosyasını indirin.
2. Herhangi bir klasöre koyup çift tıklayın — kurulum gerekmez.
3. İlk açılışta çalıştırılan klasörde örnek mutfak projesiyle birlikte yerel `atolye-cad-rust.sqlite` veritabanı otomatik oluşturulur. Üst sağdaki **`EN | TR`** düğmesinden istediğiniz an dil değiştirebilirsiniz.

### Kaynaktan Derleme ve Test
Gereksinimler: **Rust (1.80+ / edition 2021)** ve Windows'ta MSVC veya MinGW (`x86_64-pc-windows-gnu`) araç zinciri.

```bash
git clone https://github.com/Auri3l/FurniCAD.git
cd FurniCAD

# Tüm birim testlerini çalıştır (0 uyarı)
cargo test

# Optimize edilmiş tek dosya sürümünü derle
cargo build --release
```

> **Windows GNU Toolchain Notu:** Proje yolunda Türkçe/ASCII dışı karakterler varsa MinGW bağlayıcısının etkilenmemesi için derleme öncesi `CARGO_TARGET_DIR` ortam değişkenini ASCII bir dizine (ör. `C:\cargo-target\furnicad`) ayarlamanız önerilir.

---

## Temel Kısayollar (Tasarım Ekranı)

| Kısayol | İşlev |
| :--- | :--- |
| **Sol Tık + Sürükle** | 3D / 2D Dolap veya Tesisat Taşıma (`Shift`: 3D'de Y kotu) |
| **Sağ Tık (Kısa)** | Interchangeable Anlık Modül Dönüştürme Menüsü |
| **Orta Tık / Sağ Sürükle** | Pan / Orbit (seçili CAD veya Blender profiline göre) |
| **Fare Tekerleği** | İmlece Odaklı Üstel Zoom |
| **`F` / `Home`** | Sahneye Sığdır (Zoom Extents) |
| **`X`** | İç Röntgen (X-Ray) Modu Aç/Kapat |
| **`S`** | Duvar / Köşe Snap Aç/Kapat |
| **`Ctrl+A` / `Delete` / `Esc`** | Tümünü Seç / Seçilileri Sil / Aracı ve Seçimi İptal Et |
| **`Ctrl+Z` / `Ctrl+Y`** | Adlandırılmış Geri Al / İleri Al |
| **`Ctrl+S`** | Aktif Projeyi SQLite Veritabanına Kaydet |

---

## MCP Sunucusu (AI Ajan Entegrasyonu)

FurniCAD, dış bağımlılık gerektirmeyen dahili **Model Context Protocol (MCP) JSON-RPC 2.0 `stdio` sunucusu** içerir. Claude Desktop, Cursor, Antigravity veya herhangi bir MCP istemcisi GUI açmadan doğrudan projelerinizi okuyup düzenleyebilir.

- **Headless Çalıştırma:** `AtolyeCAD.exe --mcp` (isteğe bağlı özel veritabanı için `--db <sqlite_yolu>`)
- **Sunucu Yetenek Özeti (JSON):** `AtolyeCAD.exe --mcp-info`
- **Örnek Yapılandırma ([`mcp-config.example.json`](./mcp-config.example.json)):**

```json
{
  "mcpServers": {
    "furnicad": {
      "command": "C:/Path/To/FurniCAD/AtolyeCAD.exe",
      "args": ["--mcp"]
    }
  }
}
```

> Uygulama içinden **Dosya → MCP Sunucusu (AI Bağlantısı)...** penceresini açarak kendi makinenize göre hazır JSON yapılandırmasını tek tıkla kopyalayabilirsiniz.

### Sunulan 27 MCP Aracı
| Araç | Açıklama |
| :--- | :--- |
| `list_projects` | SQLite veritabanındaki tüm projeleri, oda ölçülerini ve dolap sayılarını listeler. |
| `get_project_summary` | Duvar, tesisat, kolon/kiriş, dolap (baza/ayak/taç/davlumbaz dahil) ve stil özetini döner. |
| `list_catalog_categories` | 28 modüllü mutfak, gardırop ve yaşam alanı kataloğunu varsayılan ölçülerle listeler (`lang: "en" \| "tr"` destekli). |
| `list_materials` | Stoktaki plaka malzemeleri (MDFLAM, Suntalam, Cam, Masif) ve PVC kenar bantlarını listeler. |
| `add_cabinet` | Katalogdan yeni dolap oluşturur (`hardware_brand` ve `led_channel_enabled` destekli), otomatik duvar/köşe hizalaması yapar ve SQLite'a kaydeder. |
| `update_cabinet` | Ölçü, konum, raf, yan kapama, baza/ayak, taç, davlumbaz, `hardware_brand` ve `led_channel_enabled` ayarlarını günceller; çarpışmaları çözer. |
| `remove_cabinet` | Belirtilen dolabı projeden siler ve veritabanına kaydeder. |
| `generate_auto_layout` | Oda duvar ve tesisatlarına göre otomatik Mutfak/Gardırop yerleşimi üretir (önizleme veya uygulama). |
| `calculate_cutlist_bom` | Kesim listesi, hırdavat BOM, plaka nesting verimliliği, metraj ve tam maliyet dökümü hesaplar (`lang: "en" \| "tr"`). |
| `check_project_health` | 3D dolap çarpışmaları, oda sınır taşmaları, eksik/stoksuz malzemeler ve tesisat çakışmalarını denetler. |
| `export_workshop_files` | Kesim listesi CSV, teklif HTML & PDF, QR/Code-128 etiket HTML, tesisat aplikasyon PDF/HTML, DXF + CNC (`.nc`/`.mpr`/`.cix`/`.xxl`/`.tcn`) ve modül resimlerini dışa aktarır (`lang: "en" \| "tr"`). |
| `export_module_drawings` | Tek bir modül veya tüm proje için 4 görünüşlü teknik imalat resimlerini (SVG, DXF, HTML) dışa aktarır (`lang: "en" \| "tr"`). |
| `set_language` | Uygulama ve MCP sunucusu dilini Türkçe (`"tr"`) veya İngilizce (`"en"`) olarak değiştirir ve SQLite'a kaydeder. |
| `export_roughin_blueprint` | Su, gider, elektrik, doğalgaz ve davlumbaz baca tesisat ön hazırlık paftasını (saf Rust Vektör PDF 1.4 ve HTML) dışa aktarır (`lang: "en" \| "tr"`). |
| `capture_viewport_preview` | AI görsel denetimi için saf Rust ile çift panelli **2D Mimari Plan + Z-buffer'lı 3D İzometrik Görünüm** PNG önizlemesi üretir. |
| `audit_ergonomics` | NKBA iş üçgeni (Evye–Ocak–Buzdolabı), tezgah çalışma mesafeleri, davlumbaz yüksekliği ve koridor genişliği denetimini `0–100` puanla raporlar (`lang: "en" \| "tr"`). |
| `import_dxf_room` | ASCII AutoCAD DXF (`LINE`/`LWPOLYLINE`/`POLYLINE`) duvarlarını otomatik birim ölçekleme ile içe aktarır ve isteğe bağlı projeye uygular. |
| `manage_rooms` | Çok odalı projelerde odaları listeler, yeni oda ekler (Mutfak, Gardırop, Banyo, Salon) veya aktif odayı değiştirir. |
| `export_web3d_and_gltf` | Tek dosya çevrimdışı İnteraktif 3D Web Teklif HTML (`musteri_3d_sunum.html`) ve standart glTF 2.0 3D sahne (`sahne_3d.gltf`) dışa aktarır. |
| `run_design_copilot` | Doğal dil (TR/EN) Tasarım Asistanı komutlarını (açılı oda, toplu hırdavat, Gola, LED, şelale/kavisli stil, otomatik yerleşim, ergonomi) çalıştırır ve isteğe bağlı SQLite'a kaydeder (`apply`). |
| `export_fcad_and_ifc` | Taşınabilir `.fcad` proje arşivi, ISO-10303-21 `.ifc` BIM modeli, mobil Montaj Saha Paketi `.html` ve UBL-TR 2.1 muhasebe `.json` dışa aktarır. |
| `run_batch_nesting` | Birden fazla projenin parçalarını ortak plakalarda birleştirip tekil vs toplu plaka tasarrufunu ve birleşik verimliliği hesaplar. |
| `simulate_cnc_dry_run` | Tüm nested plakalar için plaka sınırları, Z derinliği, vakum/mengene bölgeleri ve tahmini çevrim süresi içeren çarpışma kontrollü CNC kuru çalıştırma simülasyonu yapar. |
| `render_raytrace_studio` | Dahili saf-Rust ışın izleyici ile BVH gölgeli, Fresnel yansımalı ve ACES ton eşlemeli stüdyo PNG render üretir. |
| `export_ar_vr_walkthrough` | Birebir 1:1 ölçekli Apple AR Quick Look `.usdz`/`.usda` paketleri ve çevrimdışı birinci şahıs WebGL VR gezintisi (`vr_gezinti.html`) dışa aktarır. |
| `community_library_hub` | Dahili üretici ve topluluk katalog paketlerini listeler (`action: "list"`) veya seçili paketi doğrudan SQLite veritabanına yükler (`action: "install_pack"`). |
| `analyze_single_module` | Tek bir dolap için ağırlık (kg), plaka alanı (m²), 4 kenar PVC metrajı, CNC delik/kanal, iç hacim (L), döviz uyumlu maliyet, parça/hırdavat listesi ve yapısal uyarıları içeren mühendislik raporu üretir (`lang: "en" \| "tr"`). |

### Sunulan 4 MCP Kaynağı
- `furnicad://projects` — Kayıtlı tüm FurniCAD projelerinin JSON özeti
- `furnicad://materials` — Stok plaka malzemeleri, kenar bantları ve hırdavat kataloğu
- `furnicad://catalog` — 28 parametrik mobilya kategorisi ve varsayılan ölçüleri
- `furnicad://project/{id}` — Belirli bir projenin tam oda ve dolap tasarımı

---

## Yol Haritası & Lisans

- **Ana Yol Haritası (`v3.2` → `v5.1` — 62 / 62 Tamamlandı, %100):** Endüstriyel CNC post-işlemcileri (`.mpr`/`.cix`/`.xxl`/`.tcn`), 5 yüzeyli delik, fire plaka stoğu, saf Rust PDF, DXF oda içe aktarım, Blum/Hettich/Samet/Grass JSON hırdavat, gerçek Gola & LED profilleri, sürgü dolap rayları, Tandembox/Legrabox/U-kesimli çekmeceler, çift yönlü adalar, PNG doku içe aktarıcı, dinamik aydınlatma stüdyosu, müşteri dijital onayı, PBR/path-tracing, 1:1 AR USDZ/VR gezinti, Topluluk Kütüphanesi Hub ve `.fcad` arşiv formatı dahil **5 sürümdeki 62 özelliğin tamamını (%100)** **[`ROADMAP.md`](ROADMAP.md)** dosyasında inceleyebilirsiniz.
- **Lisans:** FurniCAD, **[MIT Lisansı](LICENSE)** altında açık kaynaklı olarak yayımlanmaktadır (`Copyright (c) 2026 Auri3l — FurniCAD Contributors`).
