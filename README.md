<p align="center">
  <strong>English | <a href="README.tr.md">Türkçe</a> | <a href="ROADMAP.md">Roadmap (62/62 — 100% Complete)</a> | <a href="LICENSE">MIT License</a></strong>
</p>

# FurniCAD (`AtolyeCAD Rust Edition`)

[![Version](https://img.shields.io/badge/version-v5.2.0-blue.svg)](https://github.com/Auri3l/FurniCAD/releases/tag/v5.2.0)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Roadmap](https://img.shields.io/badge/Roadmap-62%2F62%20Complete%20(100%25)%20%7C%20v5.2-10B981.svg)](ROADMAP.md)
[![CI](https://github.com/Auri3l/FurniCAD/actions/workflows/ci.yml/badge.svg)](https://github.com/Auri3l/FurniCAD/actions/workflows/ci.yml)
[![Languages](https://img.shields.io/badge/UI%20%26%20CAM-English%20%7C%20T%C3%BCrk%C3%A7e%20%7C%20JSON%20Packs-0EA5E9.svg)](#live-bilingual-interface-en--tr)
[![Language](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Renderer](https://img.shields.io/badge/OpenGL-3.3%20%2B%20Raytracer%20%2B%20AR%2FVR-5586A4.svg)](https://github.com/grovesNL/glow)
[![UI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe%200.31-3B82F6.svg)](https://github.com/emilk/egui)
[![Database](https://img.shields.io/badge/SQLite-3%20(WAL%20%7C%20LAN%20Sync)-003B57.svg)](https://www.sqlite.org/)
[![MCP](https://img.shields.io/badge/MCP-27%20Tools%20%7C%20JSON--RPC%202.0-7C3AED.svg)](#mcp-server-ai-agent-integration)

**FurniCAD** is an open-source, single-binary, cross-platform (**Windows, macOS, and Linux/Ubuntu X11 & Wayland**) **3D/2D Parametric Furniture CAD/CAM/BIM, 1:1 AR/VR USDZ & Dynamic Lighting Studio, Single Module Analysis Studio, Multi-Project Batch Nesting, CNC Dry-Run Simulator, Offline Studio Raytracer, Technical Manufacturing Blueprints, Quoting/BOM, Workshop ERP, Community Library Hub, and Built-In 27-Tool MCP Server** desktop application written entirely in **pure Rust** for kitchen, wardrobe, and custom cabinetry workshops — with **100% (62/62) of the Master Roadmap shipped plus `v5.2.0` workflow & Linux upgrades**.

Zero installers, zero external database servers, and zero runtime dependencies: a single `AtolyeCAD.exe` bundles the OpenGL 3.3 3D engine with **Dynamic Day/Evening/Night-LED/Showroom Lighting Studio** + **built-in pure-Rust offline BVH software raytracer** (shadows, GI, Fresnel reflections, ACES tone mapping), **1:1 AR Apple USDZ (`.usdz`/`.usda`) & First-Person WebGL VR Walkthrough** (`vr_gezinti.html`), self-contained **`.fcad` portable project archives** with FNV-1a checksums, **IFC 2x3 / BIM export**, offline single-file Interactive Web 3D Quote Viewer (`musteri_3d_sunum.html`) & glTF 2.0 export (`sahne_3d.gltf`), sliding wardrobe tracks & mirror engine, **Tandembox / Legrabox / Sink U-Cutout parametric drawer box builder**, back-to-back islands with concealed steel overhang bracing, PNG material swatch importer (Egger / Kastamonu / Kronospan), built-in **Community Catalog & Manufacturer Library Hub**, version-locked **Client Digital Approval & Sign-Off Log**, interactive 2D Plan/Elevation CAD + pure-Rust DXF room importer, user cabinet template library, safe **parametric JSON macro engine**, manufacturer hardware drilling profiles (Blum, Hettich, Samet, Grass), multi-room projects, NKBA work-triangle ergonomics auditor, **multi-project batch nesting optimizer**, **CNC collision-checked dry-run simulator** + 6 industrial post-processors (`.nc`, `.mpr`, `.cix`, `.xxl`, `.tcn`, DXF), 5-face edge drilling, offcut sheet inventory, pure-Rust Vector PDF 1.4 blueprints, mobile **Installer Field Pack (HTML)**, **UBL-TR 2.1 accounting JSON**, revision diff, low-stock auto-reorder PO alerts, workshop capacity schedule, **LAN shared-folder atomic sync**, live **English / Turkish (`EN | TR`) + external JSON language packs**, an in-app **Natural-Language Design Copilot**, and a **27-tool stdio MCP server** for AI agents.

---

## Live Bilingual Interface (EN | TR)

Switch instantaneously between **English** and **Turkish** at runtime from the top header **`EN | TR`** toggle pill, from **View → Language / Dil**, from **Settings**, or via the MCP `set_language` tool. Your preference is persisted in SQLite (`app_prefs`), and cutlists, hardware BOMs, 4-view technical blueprints, exports, and the window title regenerate immediately in the active language.

---

## Showcase Screenshots

### 1. Full English 3D OpenGL + 2D Plan Synchronized Designer (Live `EN | TR` Switcher)
*Complete English workspace with the top header `EN | TR` language pill, left 28-module catalog, live 3D transform gizmo, interactive ViewCube, 2D floor plan with MEP badges, and contextual property inspector.*

![FurniCAD Full English 3D and 2D Designer](docs/screenshots/08-designer-english.png)

### 2. Per-Module 4-View Technical Blueprint & ISO Title Block (English)
*Automatically generated Front Elevation, Side Section A-A, Top Section B-B, Isometric Assembly with Part No balloons, Manufacturing & Assembly Notes, ISO Title Block, and 4-Edge PVC Banding & CNC Schedule (SVG / AutoCAD DXF / Printable HTML Book).*

![Per-Module 4-View Technical Blueprint in English](docs/screenshots/09-module-blueprint-english.png)

### 3. Quote, Cost Analysis (BOM) & Production Approval (English)
*Real-time sheet, solid panel, countertop, PVC edge banding, hardware, labor, margin, and VAT breakdown with one-click PDF/HTML quoting, Workshop Pack export, and stock-deducting production release.*

![Quote and Cost Analysis in English](docs/screenshots/10-quote-english.png)

### 4. Real-World Kitchen Standards (3D + 2D Plan Sync)
*Fridge niche with ventilated over-fridge cabinet, built-in oven & microwave tower, integrated dishwasher niche, unified upper datum alignment, and synchronized 2D floor plan.*

![3D and 2D Synchronized Kitchen Design](docs/screenshots/01-designer-3d-2d.png)

### 5. 45° Chamfered Room (`135°` Corner) & Parametric Angled Corner Cabinet
*45° angled room template with `135°` interior wall corners, magnetic `135°` parametric corner cabinet snapping, 3D axis gizmo, and 2D dimension chains.*

![45 Degree Chamfered Room and 135 Degree Corner Cabinet](docs/screenshots/02-angled-45-corner.png)

### 6. Custom-Angle (`120°`) Room & Diagonal-Front Corner Module
*Freeform `45°–175°` wall corner angle geometry with a `120°` diagonal-front parametric corner module and live contextual inspector.*

![120 Degree Custom Corner Room and Diagonal Front Cabinet](docs/screenshots/03-custom-120-diagonal-corner.png)

### 7. Per-Module 4-View Technical Blueprint (Turkish ISO/TS Edition)
*Localized Turkish workshop drawing sheet with `ÖN GÖRÜNÜŞ`, `YAN KESİT A-A`, `ÜST KESİT B-B`, `İZOMETRİK MONTAJ`, and `ANTET`.*

![Per-Module 4-View Technical Drawing in Turkish](docs/screenshots/04-module-manufacturing-drawing.png)

### 8. Sheet Nesting (MaxRects / Guillotine) & CNC CAM
*Interactive sheet nesting map, yield & scrap statistics, Optimik-style 4-edge PVC cutlist, AutoCAD DXF, and GRBL / Mach3 CNC G-Code (`.nc`) output.*

![Sheet Nesting and CNC CAM Screen](docs/screenshots/05-cnc-nesting.png)

### 9. Quote & BOM Breakdown (Turkish Edition)
*Live Turkish cost analysis, margin/VAT sliders, revision tracking, and production order handoff.*

![Quote and Cost Analysis in Turkish](docs/screenshots/06-quote-bom.png)

### 10. Built-In 27-Tool Rust MCP Server (AI Agent Integration, Single Module Analysis, AR/VR USDZ, Community Hub, Raytracer, Batch Nesting, CNC Dry-Run & BIM)
*One-click copyable JSON-RPC 2.0 `stdio` configuration for Claude Desktop, Cursor, and Antigravity directly inside the desktop app, including single-module engineering analysis (`analyze_single_module`), 1:1 AR Apple USDZ & VR walkthrough export (`export_ar_vr_walkthrough`), Community Library Hub pack installer (`community_library_hub`), headless dual-panel 2D/3D PNG visual preview (`capture_viewport_preview`), built-in offline studio raytracer (`render_raytrace_studio`), `.fcad`/IFC/Field Pack/UBL-TR export (`export_fcad_and_ifc`), multi-project batch nesting (`run_batch_nesting`), CNC collision dry-run simulation (`simulate_cnc_dry_run`), NKBA ergonomics auditing, Web 3D/glTF 2.0 export, and natural-language Design Copilot.*

![Built-In MCP Server Window](docs/screenshots/07-mcp-server.png)

---

## Key Features

1. **Full Live Bilingual UI & CAM Engine (`EN | TR`):**
   - Instant top-bar toggle between **English** and **Turkish** with SQLite persistence.
   - Localizes every menu, ribbon, inspector, 3D/2D viewport hint, cutlist, hardware BOM, 4-view blueprint (SVG/DXF/HTML), CSV/HTML report, and MCP tool description & response.
2. **3D OpenGL & Interactive 2D Plan / Elevation CAD:**
   - **CAD (Mid:Pan)** and **Blender (Mid:Orbit)** navigation presets, zoom-to-cursor, interactive **ViewCube**, **Perspective / Orthographic** toggle, and `F` / `Home` fit-to-scene.
   - **2D Plan & Rock-Solid Custom Split-Pane:** Deterministic 3D/2D split-pane resizer (`plan_split_ratio`) that stays locked at your exact height and preserves world center on resize without snapping back; Window & Crossing box multi-selection, group move, resize handles, clickable walls & corners, and live clearance guides.
   - **Clickable 3D/2D Walls & 3-State Cutaway Walls (`Full | ½ Wall | Hide`):** Click any wall directly in 3D or 2D to open the **Wall Inspector** (editable Length, Height, Thickness, quick-place cabinets/windows/outlets, 2D Elevation jump) or right-click for the Wall Context Menu; toggle walls between **Full**, **Half-Height (50% architectural cutaway with top cap)**, and **Hidden**.
   - **Single Module Analysis Studio (`Isolate`):** One-click 3D Studio Isolation focuses tightly on the selected cabinet over a clean analysis floor grid with a live **Engineering HUD** (weight kg, board m², 4-edge PVC meters, CNC drills/grooves, internal liters, pro-rated cost, structural span/hinge/vent warnings, and part/hardware breakdown).
   - **2D Elevation:** Live selection synced with 3D + Inspector, 3-tier automatic CAD dimension chains, door swing indicators, and column notch (`NOTCH` / `KERTME`) badges.
   - **3D Tools, Dynamic Lighting Studio & Enhanced Studio PBR:** Direct raycast pick & drag (`Shift` for Y elevation), axis-constrained **3D Transform Gizmo**, **Interior X-Ray (`X`)**, solid collision lock, right-click **Interchangeable** module conversion, **Dynamic Lighting Studio** (`Daylight | Warm Evening | Night LED | Showroom` presets with exposure slider & emissive under-cabinet LED glow), and 4 render modes (*Wire, CAD, Full 3D, upgraded Studio PBR with procedural wood-grain micro-bump, marble vein contrast, hemisphere IBL, floor contact AO + PNG export*).
   - **Sliding Wardrobe Tracks, Parametric Drawer Boxes, Back-to-Back Islands & Curved Kerf-Bending:** 2/3/4-door sliding tracks with exact 26mm overlap, aluminum top/bottom rail + soft-close BOM, and optional mirror panels; **Tandembox / Legrabox / Wooden 16mm / Sink U-Cutout** parametric drawer boxes (with 8-point CNC siphon U-notch); back-to-back islands with concealed steel overhang bracing + 45° mitered waterfall side slabs; and parametric curved radius (`0–350mm`) kerf-bending panels.
   - **1:1 AR Apple USDZ, First-Person VR Walkthrough, Web 3D Quote & glTF 2.0 Export:** Zero-dependency uncompressed **Apple AR Quick Look `.usdz` / `.usda`**, offline **1:1 First-Person WebGL VR Walkthrough** (`vr_gezinti.html` at 1.65m eye height with WASD + mobile joystick + stereo VR), single-file HTML5 3D Quote Viewer (`musteri_3d_sunum.html`), and standards-compliant glTF 2.0 (`sahne_3d.gltf`).
3. **45°–175° Angled Rooms, DXF Floorplan Import & Multi-Room Projects:**
   - I / L / U / 45° Chamfered room templates, custom `45°–175°` wall corner editing, and pure-Rust **AutoCAD DXF Room Importer** (`LINE`/`LWPOLYLINE`/`POLYLINE`, unit auto-scaling).
   - **Multi-Room Project Hierarchy:** Manage Kitchen, Master Wardrobe, Bathroom Vanity, and Living rooms under one client project via the top-bar room switcher (`+ Room`).
   - Automatic inner corner detection and magnetic snapping for 90° and angled (`120°`, `135°`, etc.) L-corner and diagonal-front corner modules.
4. **Manufacturer Hardware Profiles, Real Gola & LED Channels, True 3D Countertop Cutouts & NKBA Auditor:**
   - **Blum, Hettich, Samet, Grass & Generic** JSON hardware profiles driving exact CNC hinge cup setback, screw spacing, runner clearances, and brand BOMs.
   - **Real Recessed Gola & Integrated CNC LED Channels:** 28mm door/top-drawer Gola deduction + brushed aluminum 3D rail + profile/end-cap BOM; CNC `16×8mm` milled LED grooves + warm light-rail 3D preview + strip/driver BOM.
   - **True 3D Countertop Sink/Hob Cutouts & Stone Fabricator DXF:** 4-strip physical 3D countertop openings with recessed stainless sink/hob plus AutoCAD R12 stone fabricator DXF (`TEZGAH_DIS`, `EVYE_KESIM`, `OCAK_KESIM`, `BATARYA_DELIK`, `OLCU`).
   - **Live NKBA Work-Triangle & Ergonomics Auditor:** Real-time `0–100` scoring for Sink–Hob–Fridge triangle legs/perimeter, dishwasher proximity, hood height, and aisle clearances.
   - MEP-aware **Kitchen & Wardrobe Auto-Layout** with ghost preview, **3-Tier Finish Presets**, **Material Reconciliation Drawer**, and **Named Undo / Redo History**.
5. **Per-Module 4-View Manufacturing Blueprints, Site Rough-In & Pure-Rust PDF 1.4:**
   - Front Elevation, Side Section A-A, Top Section B-B, Isometric Assembly with Part No balloons, Manufacturing Notes, ISO Title Block, and 4-Edge PVC Banding + Hardware tables.
   - Dedicated **Contractor Site Rough-In Blueprint** (plumbing, drain, electrical, gas, and hood exhaust coordinates per wall).
   - Export single-module **SVG**, **AutoCAD DXF**, printable **HTML Blueprint Book**, or zero-dependency **Pure-Rust Vector PDF 1.4** (`imalat_paftalari.pdf`, `tesisat_on_hazirlik.pdf`, `teklif.pdf`).
6. **Optimik-Style Cutlist, Offcut Sheet Nesting & Industrial CNC CAM:**
   - Visual 4-edge PVC banding diagrams (`0.4mm` / `≥0.8mm` color-coded), search, grouping, material filters, and standalone **Optimik CSV Cutlist Import**.
   - **MaxRects** & **Guillotine** 2D bin packing with **Offcut / Remnant Sheet Reuse & Harvesting**, **Grain-Matched Front Grouping**, and phase-by-phase **Panel-Saw Cut Sequences**.
   - **6 CNC Post-Processors & 5-Face Edge Drilling:** AutoCAD DXF, GRBL & Mach3 G-Code (`.nc`), **HOMAG WoodWOP (`.mpr`)**, **Biesse (`.cix`)**, **SCM Xilog (`.xxl`)**, and **Felder (`.tcn`)**.
   - **Inline SVG QR & Code-128B Part Labels** (`100×50mm` thermal grid with 4-edge PVC arrows & CNC filenames) and **One-Click Workshop Pack Export**.
7. **Quoting, 3-Tier Options, Multi-Currency ERP & Shop-Floor Barcode Tracker (SQLite):**
   - Custom 2D→3D Part CAD (radius/chamfer), automatic column/beam notching, countertop/plinth/crown linear meterage.
   - **Multi-Currency FX (TRY/EUR/USD)** with configurable exchange rates (`fx_eur_try`, `fx_usd_try`) and side-by-side **3-Tier Option Quotes (`Eco | Standard | Premium`)**.
   - **Shop-Floor Barcode / QR Station Tracker:** Scan or enter part barcodes to advance work-in-progress through all 6 stations (`Cutting → Edgebanding → CNC → Assembly → QC → Delivery`) with live SQLite counts.
   - **Custom PNG Material Swatch Importer & Digital Client Sign-Off:** Import Egger/Kastamonu/Kronospan PNG decor swatches with tile scale (`mm`), gloss level, and automatic dominant color extraction; lock client quote approvals with deterministic FNV-1a verification seals (`APV-...`) and printable HTML approval packages.
   - **Community Catalog & Manufacturer Library Hub:** Browse and 1-click install curated Egger, Kastamonu/Kronospan, Blum/Hettich/Samet/Grass hardware, and v5.1 custom cabinet packs (`library/community_catalog.json`), or import/share custom workshop packs as JSON.
   - **Quotes & revisions, Customers/Suppliers, Cash/Bank/Checks, Inventory + Offcut Stock, Purchasing, Personnel, and Work Orders.**
8. **Portable Ecosystem (`.fcad`), IFC/BIM, Offline Raytracer, Parametric Macro Engine & LAN Sync:**
   - **`.fcad` Portable Project Archives & IFC 2x3 BIM Export:** Single-file checksum-verified project bundles (including materials, hardware, and saved user cabinet templates) plus ISO-10303-21 `.ifc` architectural coordination export.
   - **User Cabinet Template Library & Safe Parametric Macro Engine:** Save customized cabinets into *"My Saved Templates"* for 1-click reuse, and evaluate formula-driven parametric cabinet macros safely with zero external runtime.
   - **Built-In Offline Studio Raytracer:** BVH-accelerated pure-Rust software raytracer with shadows, hemisphere GI, Fresnel reflections, and ACES tone mapping outputting studio PNG renders from both GUI and MCP.
   - **Multi-Project Batch Nesting & CNC Collision-Checked Dry-Run:** Combine sheets across multiple workshop orders to quantify sheet savings, and simulate sheet bounds, spoilboard Z-depth, vacuum/clamp zones, and cycle times before cutting.
   - **Mobile Installer Field Pack, UBL-TR Accounting, Revision Diff, Auto-Reorder & LAN Sync:** Offline responsive mobile assembly checklist (`localStorage`), UBL-TR 2.1 invoice JSON, revision cost/cabinet diff, low-stock auto-reorder PO button, workshop capacity schedule, external JSON localization packs, and WAL-safe LAN shared-folder sync.
9. **In-App Design Copilot & Built-In 27-Tool Rust MCP Server (`--mcp`):**
   - Sleek ribbon **Bilingual Design Copilot** bar (`TR | EN`) with quick action chips (`Blum`, `Gola`, `LED`, `Chrome Legs`, `Ergonomics`) and natural-language commands (`135 degree room`, `add waterfall island`, etc.) with undo & save.
   - Zero external Python/Node runtime required — connect AI agents directly to `AtolyeCAD.exe --mcp` for full headless CAD, single-module engineering analysis (`analyze_single_module`), 1:1 AR USDZ & VR walkthrough export (`export_ar_vr_walkthrough`), Community Library Hub management (`community_library_hub`), studio raytracing (`render_raytrace_studio`), `.fcad`/IFC/Field Pack/UBL-TR export (`export_fcad_and_ifc`), multi-project batch nesting (`run_batch_nesting`), CNC dry-run collision checks (`simulate_cnc_dry_run`), dual-panel 2D/3D PNG visual preview, Web 3D & glTF 2.0 export, NKBA audits, DXF import, BOM/costing, PDF blueprints, and industrial CNC generation.

---

## Quick Start

### Download Prebuilt Windows x64 Binary (Recommended)
1. Download **`AtolyeCAD.exe`** from [GitHub Releases (`v5.2.0`)](https://github.com/Auri3l/FurniCAD/releases/tag/v5.2.0).
2. Place it in any folder and double-click — no installation required.
3. On first launch, a local `atolye-cad-rust.sqlite` database with a sample kitchen project is created automatically alongside the executable. Click **`EN`** or **`TR`** in the top-right header bar at any time to switch languages.

### Build and Test from Source
Requirements: **Rust (1.80+ / edition 2021)** and MSVC or MinGW (`x86_64-pc-windows-gnu`) toolchain on Windows.

```bash
git clone https://github.com/Auri3l/FurniCAD.git
cd FurniCAD

# Run all unit tests (0 warnings)
cargo test

# Build optimized standalone executable
cargo build --release
```

> **Windows GNU Toolchain Note:** If your workspace path contains non-ASCII characters, set `CARGO_TARGET_DIR` to an ASCII path (e.g. `C:\cargo-target\furnicad`) before building so the MinGW linker resolves paths cleanly.

---

## Essential Shortcuts (Designer)

| Shortcut | Action |
| :--- | :--- |
| **Left Click + Drag** | Move Cabinet or Fixture in 3D / 2D (`Shift`: Y elevation in 3D) |
| **Right Click (Short)** | Interchangeable Module Context & Conversion Menu |
| **Middle / Right Drag** | Pan / Orbit (follows selected CAD or Blender profile) |
| **Mouse Wheel** | Exponential Zoom-to-Cursor |
| **`F` / `Home`** | Fit Scene (Zoom Extents) |
| **`X`** | Toggle Interior X-Ray Mode |
| **`S`** | Toggle Wall / Corner Snap |
| **`Ctrl+A` / `Delete` / `Esc`** | Select All / Delete Selected / Cancel Tool & Selection |
| **`Ctrl+Z` / `Ctrl+Y`** | Named Undo / Redo |
| **`Ctrl+S`** | Save Active Project to SQLite |

---

## MCP Server (AI Agent Integration)

FurniCAD ships with a zero-dependency **Model Context Protocol (MCP) JSON-RPC 2.0 `stdio` server**. Claude Desktop, Cursor, Antigravity, or any MCP client can inspect and edit projects headlessly without opening the GUI.

- **Headless Server:** `AtolyeCAD.exe --mcp` (optional custom database: `--db <path_to_sqlite>`)
- **Capability Summary (JSON):** `AtolyeCAD.exe --mcp-info`
- **Example Client Config ([`mcp-config.example.json`](./mcp-config.example.json)):**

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

> Inside FurniCAD, open **File → MCP Server (AI Integration)...** to copy a ready-to-paste JSON snippet prefilled with your local executable and SQLite paths.

### 27 Available MCP Tools
| Tool | Description |
| :--- | :--- |
| `list_projects` | Lists all projects in SQLite with room dimensions and cabinet counts. |
| `get_project_summary` | Returns walls, MEP fixtures, columns/beams, cabinets (plinth/legs/crown/hood), and finish styles. |
| `list_catalog_categories` | Lists the 28-module kitchen, wardrobe, and living catalog with defaults (supports optional `lang: "en" \| "tr"`). |
| `list_materials` | Lists stock sheet materials (MDFLAM, Particleboard, Glass, Solid Wood) and PVC edge bands. |
| `add_cabinet` | Creates a new parametric cabinet from the catalog (with optional `hardware_brand` & `led_channel_enabled`), auto-snaps to walls/corners, and saves to SQLite. |
| `update_cabinet` | Updates dimensions, placement, shelves, end panels, plinth/legs, crown, hood, `hardware_brand`, and `led_channel_enabled` with collision resolution. |
| `remove_cabinet` | Removes the specified cabinet from the project and persists to SQLite. |
| `generate_auto_layout` | Generates an automatic Kitchen or Wardrobe layout honoring walls & MEP rules (preview or apply). |
| `calculate_cutlist_bom` | Computes cutlist, hardware BOM, sheet nesting yield, meterage, and full cost breakdown (`lang: "en" \| "tr"`). |
| `check_project_health` | Audits 3D cabinet collisions, room boundary overflows, unmapped/out-of-stock materials, and MEP conflicts. |
| `export_workshop_files` | Exports Cutlist CSV, Quote HTML & PDF, QR/Code-128 Labels HTML, Rough-In PDF/HTML, sheet DXF + CNC (`.nc`/`.mpr`/`.cix`/`.xxl`/`.tcn`), and module blueprints (`lang: "en" \| "tr"`). |
| `export_module_drawings` | Exports 4-view technical manufacturing blueprints (SVG, AutoCAD DXF, printable HTML book) (`lang: "en" \| "tr"`). |
| `set_language` | Switches the active desktop UI and MCP server language between English (`"en"`) and Turkish (`"tr"`) and persists it to SQLite. |
| `export_roughin_blueprint` | Exports contractor-ready Site Plumbing, Electrical, Gas & Hood Rough-In Blueprint (pure-Rust Vector PDF 1.4 & HTML) (`lang: "en" \| "tr"`). |
| `capture_viewport_preview` | Renders a headless dual-panel **2D Architectural Plan + Z-buffered 3D Isometric Perspective** PNG snapshot in pure Rust for AI visual inspection. |
| `audit_ergonomics` | Runs bilingual NKBA work-triangle (Sink–Hob–Fridge), appliance landing, hood clearance, and walkway aisle audits with `0–100` score (`lang: "en" \| "tr"`). |
| `import_dxf_room` | Parses ASCII AutoCAD DXF (`LINE`/`LWPOLYLINE`/`POLYLINE`) walls with automatic unit scaling and optionally applies them to a project. |
| `manage_rooms` | Lists rooms, adds new rooms (Kitchen, Wardrobe, Bathroom, Living), or switches the active room in multi-room projects. |
| `export_web3d_and_gltf` | Exports a self-contained offline Interactive Web 3D HTML viewer (`musteri_3d_sunum.html`) and standards-compliant glTF 2.0 3D scene (`sahne_3d.gltf`). |
| `run_design_copilot` | Executes bilingual (TR/EN) natural-language Design Copilot commands (angled rooms, bulk hardware, Gola, LED, waterfall/curved styles, auto-layout, ergonomics) with optional SQLite persistence (`apply`). |
| `export_fcad_and_ifc` | Exports portable `.fcad` project archive, ISO-10303-21 `.ifc` BIM model, mobile Installer Field Pack `.html`, and UBL-TR 2.1 accounting `.json`. |
| `run_batch_nesting` | Combines parts across multiple projects onto shared sheets, reporting individual vs. batched sheet savings and combined utilization. |
| `simulate_cnc_dry_run` | Runs CNC collision-checked dry-run simulation across all nested sheets checking sheet bounds, spoilboard Z-depth, clamp zones, and cycle times. |
| `render_raytrace_studio` | Renders an offline studio-lit PNG image with BVH raytraced shadows, Fresnel reflections, and ACES tone mapping using the pure-Rust raytracer. |
| `export_ar_vr_walkthrough` | Exports scale-accurate 1:1 Apple AR Quick Look `.usdz`/`.usda` packages and an offline first-person WebGL VR walkthrough (`vr_gezinti.html`). |
| `community_library_hub` | Lists built-in manufacturer & community catalog packs (`action: "list"`) or installs a curated pack directly into SQLite (`action: "install_pack"`). |
| `analyze_single_module` | Runs an engineering audit on a single cabinet returning weight (kg), board area (m²), 4-edge PVC meters, CNC drills/grooves, internal liters, FX-aware pro-rated cost, parts/hardware lists, and bilingual structural warnings (`lang: "en" \| "tr"`). |

### 4 Available MCP Resources
- `furnicad://projects` — JSON summary of all saved FurniCAD projects
- `furnicad://materials` — Stock sheet materials, PVC edge bands, and hardware catalog
- `furnicad://catalog` — 28 parametric furniture categories and default dimensions
- `furnicad://project/{id}` — Full room geometry and cabinet layout for a specific project

---

## Roadmap & License

- **Master Roadmap (`v3.2` → `v5.1` — 62 / 62 Complete, 100%):** Explore all **62 completed features** across 5 milestones — including industrial CNC post-processors (`.mpr`/`.cix`/`.xxl`/`.tcn`), 5-face drilling, offcut stock, pure-Rust PDF, DXF room import, Blum/Hettich/Samet/Grass JSON hardware, real Gola & LED profiles, sliding wardrobe tracks, Tandembox/Legrabox/U-cutout drawers, back-to-back islands, PNG swatch importer, dynamic lighting studio, digital client sign-off, PBR/path-tracing, 1:1 AR USDZ/VR walkthrough, Community Library Hub, and `.fcad` archives — in **[`ROADMAP.md`](ROADMAP.md)**.
- **License:** FurniCAD is open-source software licensed under the **[MIT License](LICENSE)** (`Copyright (c) 2026 Auri3l — FurniCAD Contributors`).
