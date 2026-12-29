#![cfg_attr(not(test), allow(dead_code))]

use super::cabinet_engine::generate_cabinet_parts;
use super::i18n::{is_en, tr};
use super::room_engine::{compute_room_floor_polygon, generate_auto_trim};
use super::types::*;
use serde::Serialize;

#[derive(Serialize)]
struct Web3DScenePayload {
    width: f32,
    depth: f32,
    height: f32,
    floor_poly: Vec<[f32; 2]>,
    walls: Vec<Web3DWall>,
    trims: Vec<Web3DTrim>,
    cabinets: Vec<Web3DCabinet>,
}

#[derive(Serialize)]
struct Web3DWall {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    h: f32,
    t: f32,
}

#[derive(Serialize)]
struct Web3DTrim {
    kind: u8,
    w: f32,
    h: f32,
    d: f32,
    cx: f32,
    cy: f32,
    cz: f32,
    x: f32,
    z: f32,
    rot_y: f32,
    color: [u8; 4],
    poly: Vec<[f32; 2]>,
}

#[derive(Serialize)]
struct Web3DCabinet {
    id: String,
    name: String,
    x: f32,
    y: f32,
    z: f32,
    rot_y: f32,
    w: f32,
    d: f32,
    boxes: Vec<Web3DBox>,
}

#[derive(Serialize)]
struct Web3DBox {
    w: f32,
    h: f32,
    d: f32,
    cx: f32,
    cy: f32,
    cz: f32,
    rot_y: f32,
    role: &'static str,
    swing: &'static str,
    pivot: [f32; 3],
    color: [u8; 4],
    poly: Vec<[f32; 2]>,
    poly_plane: u8,
    extrude: f32,
    poly_origin: [f32; 3],
}

fn resolve_box_color(
    mats: &[MaterialItem],
    snapshots: &std::collections::HashMap<String, MaterialSnapshot>,
    mat_id: &str,
    role: Part3DRole,
) -> [u8; 4] {
    match role {
        Part3DRole::Glass => return [164, 212, 246, 115],
        Part3DRole::GlassShelf => {
            if mat_id == "glass_smoked" || mat_id == "mat_cam_fume_6" {
                return [70, 84, 102, 130];
            }
            return [158, 218, 248, 105];
        }
        _ => {}
    }
    match mat_id {
        "metal_chrome" | "gola_alu" => return [192, 198, 206, 255],
        "app_inox" => return [176, 182, 190, 255],
        "app_dark" | "hood_black" | "leg_black" => return [44, 48, 56, 255],
        "hood_white" => return [242, 244, 248, 255],
        "leg_wood" => return [166, 122, 74, 255],
        "leg_brass" => return [198, 162, 78, 255],
        "led_warm" => return [255, 236, 178, 255],
        "glass_clear" => return [164, 212, 246, 110],
        "glass_smoked" => return [70, 84, 102, 130],
        _ => {}
    }
    if let Some(m) = mats.iter().find(|m| m.id == mat_id) {
        return m.color;
    }
    if let Some(s) = snapshots.get(mat_id) {
        return s.color;
    }
    [224, 226, 230, 255]
}

fn role_tag(r: Part3DRole) -> &'static str {
    match r {
        Part3DRole::Door => "door",
        Part3DRole::Drawer => "drawer",
        Part3DRole::Glass | Part3DRole::GlassShelf => "glass",
        Part3DRole::Rod | Part3DRole::Leg | Part3DRole::HoodDuct => "metal",
        Part3DRole::Appliance => "appliance",
        Part3DRole::EndPanel | Part3DRole::Crown | Part3DRole::HoodFascia => "front",
        Part3DRole::Plinth => "plinth",
        Part3DRole::LightRail => "accent",
        _ => "body",
    }
}

fn swing_tag(s: DoorSwing) -> &'static str {
    match s {
        DoorSwing::Left => "L",
        DoorSwing::Right => "R",
        DoorSwing::Lift => "U",
        DoorSwing::Sliding => "S",
        DoorSwing::Double => "L",
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Generates a 100% offline, self-contained single-file HTML5 interactive 3D client presentation
/// with drag-to-orbit, zoom, animated Door/Drawer Open slider (0–100%), 4 live material color
/// presets, camera presets (3D / Front / Plan), and a live Quote Summary card.
pub fn export_interactive_web3d_html(
    project: &ProjectRecord,
    mats: &[MaterialItem],
    hw: &[HardwareItem],
    cost: &CostBreakdown,
) -> String {
    let design = &project.design;
    let floor_poly: Vec<[f32; 2]> = compute_room_floor_polygon(design)
        .into_iter()
        .map(|p| [p.x, p.y])
        .collect();
    let walls: Vec<Web3DWall> = design
        .walls
        .iter()
        .map(|w| Web3DWall {
            x1: w.x1,
            y1: w.y1,
            x2: w.x2,
            y2: w.y2,
            h: w.height,
            t: w.thickness,
        })
        .collect();

    let trim_res = generate_auto_trim(design);
    let trims: Vec<Web3DTrim> = trim_res
        .boxes
        .into_iter()
        .map(|tb| Web3DTrim {
            kind: tb.kind,
            w: tb.w,
            h: tb.h,
            d: tb.d,
            cx: tb.cx,
            cy: tb.cy,
            cz: tb.cz,
            x: tb.x,
            z: tb.z,
            rot_y: tb.rotation_y,
            color: tb.color,
            poly: tb.poly.into_iter().map(|p| [p.x, p.y]).collect(),
        })
        .collect();

    let mut cabinets = Vec::with_capacity(design.cabinets.len());
    for (idx, cab) in design.cabinets.iter().enumerate() {
        let (_parts, _hwr, boxes, _n) = generate_cabinet_parts(cab, mats, hw, idx, Some(design));
        let web_boxes: Vec<Web3DBox> = boxes
            .into_iter()
            .map(|b| Web3DBox {
                w: b.w,
                h: b.h,
                d: b.d,
                cx: b.cx,
                cy: b.cy,
                cz: b.cz,
                rot_y: b.rot_y_deg,
                role: role_tag(b.role),
                swing: swing_tag(b.door_swing),
                pivot: b.hinge_pivot,
                color: resolve_box_color(mats, &design.material_snapshots, &b.material_id, b.role),
                poly: b.poly.into_iter().map(|p| [p.x, p.y]).collect(),
                poly_plane: b.poly_plane,
                extrude: b.extrude_depth,
                poly_origin: b.poly_origin,
            })
            .collect();
        cabinets.push(Web3DCabinet {
            id: cab.id.clone(),
            name: cab.name.clone(),
            x: cab.x,
            y: cab.y,
            z: cab.z,
            rot_y: cab.rotation_y,
            w: cab.width,
            d: cab.depth,
            boxes: web_boxes,
        });
    }

    let payload = Web3DScenePayload {
        width: design.width.max(2400.0),
        depth: design.depth.max(2200.0),
        height: design.height.max(2400.0),
        floor_poly,
        walls,
        trims,
        cabinets,
    };
    let scene_json = serde_json::to_string(&payload)
        .unwrap_or_else(|_| "{}".to_string())
        .replace("</script>", "<\\/script>");

    let en = is_en();
    let title_esc = html_escape(&project.title);
    let code_esc = html_escape(&project.code);
    let lbl_subtitle = tr(
        "İnteraktif 3D Müşteri Sunumu · Çevrimdışı HTML5",
        "Interactive 3D Client Presentation · Offline HTML5",
    );
    let lbl_door = tr("Kapak / Çekmece Açılımı", "Door / Drawer Open");
    let lbl_colors = tr("Renk Teması", "Color Preset");
    let lbl_cam = tr("Kamera", "Camera");
    let lbl_orig = tr("Orijinal", "Original");
    let lbl_anth = tr("Modern Antrasit", "Modern Anthracite");
    let lbl_oak = tr("Sıcak Meşe", "Warm Oak");
    let lbl_white = tr("Mat Beyaz", "Matte White");
    let lbl_cam3d = tr("3D Perspektif", "3D Perspective");
    let lbl_front = tr("Ön Cephe", "Front");
    let lbl_plan = tr("Üst Plan", "Top Plan");
    let lbl_quote = tr("Canlı Teklif Özeti", "Live Quote Summary");
    let lbl_modules = tr("Modül Sayısı", "Modules");
    let lbl_parts = tr("Parça / Plaka", "Parts / Sheets");
    let lbl_band = tr("PVC Kenar Bandı", "Edge Banding");
    let lbl_ct = tr("Tezgah", "Countertop");
    let lbl_net = tr("Ara Toplam (KDV Hariç)", "Net Subtotal (Excl. VAT)");
    let lbl_vat = tr("KDV", "VAT");
    let lbl_grand = tr("GENEL TOPLAM", "GRAND TOTAL");
    let lbl_hint = tr(
        "Sol Sürükle: Döndür · Sağ/Shift Sürükle: Kaydır · Tekerlek: Yakınlaştır",
        "Left Drag: Orbit · Right/Shift Drag: Pan · Wheel: Zoom",
    );
    let lang_attr = if en { "en" } else { "tr" };

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang_attr}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>{code_esc} — {title_esc} | FurniCAD 3D</title>
<style>
*{{box-sizing:border-box;margin:0;padding:0;font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif}}
body{{background:#0f172a;color:#e2e8f0;overflow:hidden;height:100vh;width:100vw;user-select:none}}
#viewport{{width:100%;height:100%;display:block;cursor:grab}}
#viewport:active{{cursor:grabbing}}
.topbar{{position:fixed;top:14px;left:14px;right:14px;display:flex;flex-wrap:wrap;gap:10px;align-items:center;justify-content:space-between;pointer-events:none;z-index:10}}
.panel{{background:rgba(15,23,42,0.88);backdrop-filter:blur(10px);border:1px solid rgba(148,163,184,0.22);border-radius:12px;padding:10px 14px;pointer-events:auto;box-shadow:0 10px 28px rgba(0,0,0,0.35)}}
.brand h1{{font-size:15px;font-weight:700;color:#f8fafc;letter-spacing:0.2px}}
.brand p{{font-size:11px;color:#94a3b8;margin-top:2px}}
.controls{{display:flex;flex-wrap:wrap;gap:12px;align-items:center}}
.ctrl-group{{display:flex;align-items:center;gap:6px}}
.ctrl-label{{font-size:11px;font-weight:600;color:#94a3b8;text-transform:uppercase;letter-spacing:0.4px}}
button.chip{{background:#1e293b;color:#e2e8f0;border:1px solid #334155;border-radius:7px;padding:5px 9px;font-size:12px;font-weight:600;cursor:pointer;transition:all .15s}}
button.chip:hover{{background:#334155;border-color:#64748b}}
button.chip.active{{background:#0ea5e9;border-color:#38bdf8;color:#082f49}}
input[type=range]{{width:110px;accent-color:#38bdf8;cursor:pointer}}
.pct-val{{font-size:12px;font-weight:700;color:#38bdf8;min-width:36px;text-align:right}}
.quote-card{{position:fixed;bottom:16px;right:16px;width:290px;z-index:10}}
.quote-card h2{{font-size:13px;font-weight:700;color:#38bdf8;margin-bottom:8px;display:flex;justify-content:space-between}}
.q-row{{display:flex;justify-content:space-between;font-size:12px;padding:3px 0;color:#cbd5e1;border-bottom:1px solid rgba(148,163,184,0.12)}}
.q-row.total{{border-bottom:none;margin-top:6px;padding-top:6px;font-size:14px;font-weight:800;color:#f8fafc}}
.hint{{position:fixed;bottom:16px;left:16px;font-size:11px;color:#94a3b8;z-index:10}}
</style>
</head>
<body>
<canvas id="viewport"></canvas>

<div class="topbar">
  <div class="panel brand">
    <h1>{code_esc} · {title_esc}</h1>
    <p>{lbl_subtitle}</p>
  </div>
  <div class="panel controls">
    <div class="ctrl-group">
      <span class="ctrl-label">{lbl_door}</span>
      <input id="doorSlider" type="range" min="0" max="100" value="0">
      <span id="doorPct" class="pct-val">0%</span>
    </div>
    <div class="ctrl-group">
      <span class="ctrl-label">{lbl_colors}</span>
      <button class="chip active" data-preset="original">{lbl_orig}</button>
      <button class="chip" data-preset="anthracite">{lbl_anth}</button>
      <button class="chip" data-preset="oak">{lbl_oak}</button>
      <button class="chip" data-preset="white">{lbl_white}</button>
    </div>
    <div class="ctrl-group">
      <span class="ctrl-label">{lbl_cam}</span>
      <button class="chip" data-cam="iso">{lbl_cam3d}</button>
      <button class="chip" data-cam="front">{lbl_front}</button>
      <button class="chip" data-cam="plan">{lbl_plan}</button>
    </div>
  </div>
</div>

<div class="panel quote-card">
  <h2><span>{lbl_quote}</span><span>{code_esc}</span></h2>
  <div class="q-row"><span>{lbl_modules}</span><strong>{mod_cnt}</strong></div>
  <div class="q-row"><span>{lbl_parts}</span><strong>{parts_cnt} / {sheets_cnt}</strong></div>
  <div class="q-row"><span>{lbl_band}</span><strong>{band_m:.1} m</strong></div>
  <div class="q-row"><span>{lbl_ct}</span><strong>{ct_m:.2} m</strong></div>
  <div class="q-row"><span>{lbl_net}</span><strong>{net_total:.0}</strong></div>
  <div class="q-row"><span>{lbl_vat} ({vat_pct:.0}%)</span><strong>{vat_amt:.0}</strong></div>
  <div class="q-row total"><span>{lbl_grand}</span><span>{grand_total:.0}</span></div>
</div>

<div class="panel hint">{lbl_hint}</div>

<script>
const SCENE = {scene_json};
const PRESETS = {{
  original: null,
  anthracite: {{ body:[236,238,242,255], front:[54,62,74,255], door:[54,62,74,255], drawer:[54,62,74,255], plinth:[44,50,60,255], countertop:[228,226,220,255] }},
  oak: {{ body:[244,240,232,255], front:[184,136,84,255], door:[184,136,84,255], drawer:[184,136,84,255], plinth:[148,108,66,255], countertop:[216,208,196,255] }},
  white: {{ body:[246,247,249,255], front:[242,244,248,255], door:[242,244,248,255], drawer:[242,244,248,255], plinth:[226,228,232,255], countertop:[62,66,74,255] }}
}};

const canvas = document.getElementById('viewport');
const ctx = canvas.getContext('2d');
let yaw = 0.62, pitch = 0.44, dist = Math.max(SCENE.width, SCENE.depth) * 1.45;
let target = [SCENE.width * 0.5, 950, SCENE.depth * 0.5];
let doorOpen = 0.0, activePreset = 'original';
let dragMode = 0, lastX = 0, lastY = 0;

function resize() {{
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.floor(window.innerWidth * dpr);
  canvas.height = Math.floor(window.innerHeight * dpr);
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  render();
}}
window.addEventListener('resize', resize);

function rotY(p, a) {{
  const c = Math.cos(a), s = Math.sin(a);
  return [p[0]*c + p[2]*s, p[1], -p[0]*s + p[2]*c];
}}
function rotX(p, a) {{
  const c = Math.cos(a), s = Math.sin(a);
  return [p[0], p[1]*c - p[2]*s, p[1]*s + p[2]*c];
}}
function add3(a,b){{ return [a[0]+b[0], a[1]+b[1], a[2]+b[2]]; }}
function sub3(a,b){{ return [a[0]-b[0], a[1]-b[1], a[2]-b[2]]; }}
function cross3(a,b){{ return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]; }}
function dot3(a,b){{ return a[0]*b[0]+a[1]*b[1]+a[2]*b[2]; }}
function norm3(v){{ const l = Math.hypot(v[0],v[1],v[2]) || 1; return [v[0]/l,v[1]/l,v[2]/l]; }}

function boxCorners(w, h, d) {{
  const hx=w*0.5, hy=h*0.5, hz=d*0.5;
  return [
    [-hx,-hy,-hz],[hx,-hy,-hz],[hx,hy,-hz],[-hx,hy,-hz],
    [-hx,-hy,hz],[hx,-hy,hz],[hx,hy,hz],[-hx,hy,hz]
  ];
}}
const BOX_FACES = [
  [0,3,2,1],[4,5,6,7],[0,1,5,4],[2,3,7,6],[0,4,7,3],[1,2,6,5]
];

function resolveColor(role, orig, isCountertop) {{
  const p = PRESETS[activePreset];
  if (!p) return orig;
  if (isCountertop) return p.countertop;
  if (p[role]) return p[role];
  return orig;
}}

function transformBoxVerts(b, cab) {{
  const cabRad = cab.rot_y * Math.PI / 180;
  const boxRad = b.rot_y * Math.PI / 180;
  const openR = doorOpen;
  let verts;
  let faces;
  if (b.poly && b.poly.length >= 3 && b.poly_plane === 1) {{
    const n = b.poly.length;
    verts = [];
    for (let i=0;i<n;i++) verts.push([b.poly[i][0]+b.poly_origin[0], b.poly_origin[1], b.poly[i][1]+b.poly_origin[2]]);
    for (let i=0;i<n;i++) verts.push([b.poly[i][0]+b.poly_origin[0], b.poly_origin[1]-b.extrude, b.poly[i][1]+b.poly_origin[2]]);
    faces = [Array.from({{length:n}},(_,i)=>i), Array.from({{length:n}},(_,i)=>2*n-1-i)];
    for (let i=0;i<n;i++) {{ const j=(i+1)%n; faces.push([i,j,n+j,n+i]); }}
  }} else {{
    verts = boxCorners(b.w, b.h, b.d).map(v => {{
      let p = boxRad ? rotY(v, boxRad) : v;
      if (b.role === 'drawer') {{
        const slide = openR * Math.min(cab.d * 0.65, 380);
        p = [p[0]+b.cx, p[1]+b.cy, p[2]+b.cz+slide];
      }} else if (b.role === 'door' || (b.role === 'glass' && b.swing)) {{
        if (b.swing === 'S') {{
          const sh = (b.cx < cab.w * 0.5 ? 1 : -1) * openR * b.w * 0.6;
          p = [p[0]+b.cx+sh, p[1]+b.cy, p[2]+b.cz];
        }} else if (b.swing === 'U') {{
          const py = b.pivot[1];
          let q = [p[0], p[1] + (b.cy - py), p[2]];
          q = rotX(q, -openR * 1.25);
          p = [q[0]+b.cx, q[1]+py, q[2]+b.cz];
        }} else {{
          const px = b.pivot[0], pz = b.pivot[2];
          const ang = (b.swing === 'R' ? 1 : -1) * openR * 1.48;
          let q = [p[0]+(b.cx-px), p[1], p[2]+(b.cz-pz)];
          q = rotY(q, ang);
          p = [q[0]+px, q[1]+b.cy, q[2]+pz];
        }}
      }} else {{
        p = [p[0]+b.cx, p[1]+b.cy, p[2]+b.cz];
      }}
      return p;
    }});
    faces = BOX_FACES;
  }}
  const world = verts.map(v => {{
    const r = rotY(v, cabRad);
    return [r[0]+cab.x, r[1]+cab.y, r[2]+cab.z];
  }});
  return {{ world, faces }};
}}

function render() {{
  const W = window.innerWidth, H = window.innerHeight;
  const grd = ctx.createLinearGradient(0, 0, 0, H);
  grd.addColorStop(0, '#1e293b');
  grd.addColorStop(1, '#0f172a');
  ctx.fillStyle = grd;
  ctx.fillRect(0, 0, W, H);

  const cam = [
    target[0] + dist * Math.cos(pitch) * Math.sin(yaw),
    target[1] + dist * Math.sin(pitch),
    target[2] + dist * Math.cos(pitch) * Math.cos(yaw)
  ];
  const fwd = norm3(sub3(target, cam));
  const right = norm3(cross3(fwd, [0,1,0]));
  const up = cross3(right, fwd);
  const fov = Math.min(W, H) * 0.92;
  const lightDir = norm3([0.45, 0.78, 0.42]);

  function project(p) {{
    const d = sub3(p, cam);
    const cz = dot3(d, fwd);
    if (cz < 40) return null;
    const cx = dot3(d, right);
    const cy = dot3(d, up);
    return [W*0.5 + (cx / cz) * fov, H*0.5 - (cy / cz) * fov, cz];
  }}

  const polys = [];
  function pushPoly(pts3, rgba, stroke, zBias) {{
    const pts2 = [];
    let zSum = 0;
    for (let i=0;i<pts3.length;i++) {{
      const pr = project(pts3[i]);
      if (!pr) return;
      pts2.push(pr);
      zSum += pr[2];
    }}
    const e1 = sub3(pts3[1], pts3[0]), e2 = sub3(pts3[2], pts3[0]);
    const n = norm3(cross3(e1, e2));
    const ndl = Math.abs(dot3(n, lightDir));
    const shade = 0.48 + 0.52 * ndl;
    const r = Math.min(255, Math.round(rgba[0]*shade));
    const g = Math.min(255, Math.round(rgba[1]*shade));
    const b = Math.min(255, Math.round(rgba[2]*shade));
    const a = (rgba[3] !== undefined ? rgba[3] : 255) / 255;
    polys.push({{ pts2, z: zSum / pts3.length + (zBias || 0), fill: `rgba(${{r}},${{g}},${{b}},${{a.toFixed(2)}})`, stroke }});
  }}

  // Room floor polygon
  if (SCENE.floor_poly && SCENE.floor_poly.length >= 3) {{
    pushPoly(SCENE.floor_poly.map(p => [p[0], 0, p[1]]), [206, 198, 186, 255], 'rgba(100,116,139,0.5)', 400);
  }} else {{
    pushPoly([[0,0,0],[SCENE.width,0,0],[SCENE.width,0,SCENE.depth],[0,0,SCENE.depth]], [206,198,186,255], 'rgba(100,116,139,0.5)', 400);
  }}

  // Room walls
  for (const w of SCENE.walls) {{
    const dx = w.x2 - w.x1, dy = w.y2 - w.y1;
    const len = Math.hypot(dx, dy) || 1;
    const nx = -dy/len * w.t * 0.5, ny = dx/len * w.t * 0.5;
    const c = [
      [w.x1-nx, 0, w.y1-ny], [w.x2-nx, 0, w.y2-ny], [w.x2-nx, w.h, w.y2-ny], [w.x1-nx, w.h, w.y1-ny],
      [w.x1+nx, 0, w.y1+ny], [w.x2+nx, 0, w.y2+ny], [w.x2+nx, w.h, w.y2+ny], [w.x1+nx, w.h, w.y1+ny]
    ];
    for (const f of BOX_FACES) pushPoly(f.map(i => c[i]), [226,230,236,155], 'rgba(71,85,105,0.35)', 120);
  }}

  // Auto-trim (countertops, backsplashes, continuous plinths)
  for (const tb of SCENE.trims) {{
    const col = resolveColor(tb.kind === 4 ? 'plinth' : 'countertop', tb.color, tb.kind === 0 || tb.kind === 1);
    const rad = tb.rot_y * Math.PI / 180;
    if (tb.poly && tb.poly.length >= 3) {{
      const n = tb.poly.length;
      const top = tb.poly.map(p => {{ const r = rotY([p[0], tb.cy+tb.h*0.5, p[1]], rad); return [r[0]+tb.x, r[1], r[2]+tb.z]; }});
      const bot = tb.poly.map(p => {{ const r = rotY([p[0], tb.cy-tb.h*0.5, p[1]], rad); return [r[0]+tb.x, r[1], r[2]+tb.z]; }});
      pushPoly(top, col, 'rgba(30,41,59,0.45)', 0);
      for (let i=0;i<n;i++) {{ const j=(i+1)%n; pushPoly([top[i],top[j],bot[j],bot[i]], col, 'rgba(30,41,59,0.45)', 0); }}
    }} else {{
      const cs = boxCorners(tb.w, tb.h, tb.d).map(v => {{
        const r = rotY([v[0]+tb.cx, v[1]+tb.cy, v[2]+tb.cz], rad);
        return [r[0]+tb.x, r[1], r[2]+tb.z];
      }});
      for (const f of BOX_FACES) pushPoly(f.map(i => cs[i]), col, 'rgba(30,41,59,0.45)', 0);
    }}
  }}

  // Cabinets
  for (const cab of SCENE.cabinets) {{
    for (const b of cab.boxes) {{
      const col = resolveColor(b.role, b.color, false);
      const geom = transformBoxVerts(b, cab);
      const st = b.role === 'glass' ? 'rgba(186,230,253,0.6)' : 'rgba(15,23,42,0.45)';
      for (const f of geom.faces) {{
        pushPoly(f.map(i => geom.world[i]), col, st, 0);
      }}
    }}
  }}

  polys.sort((a,b) => b.z - a.z);
  for (const p of polys) {{
    ctx.beginPath();
    ctx.moveTo(p.pts2[0][0], p.pts2[0][1]);
    for (let i=1;i<p.pts2.length;i++) ctx.lineTo(p.pts2[i][0], p.pts2[i][1]);
    ctx.closePath();
    ctx.fillStyle = p.fill;
    ctx.fill();
    if (p.stroke) {{ ctx.strokeStyle = p.stroke; ctx.lineWidth = 0.8; ctx.stroke(); }}
  }}
}}

canvas.addEventListener('contextmenu', e => e.preventDefault());
canvas.addEventListener('mousedown', e => {{
  dragMode = (e.button === 2 || e.shiftKey) ? 2 : 1;
  lastX = e.clientX; lastY = e.clientY;
}});
window.addEventListener('mouseup', () => dragMode = 0);
window.addEventListener('mousemove', e => {{
  if (!dragMode) return;
  const dx = e.clientX - lastX, dy = e.clientY - lastY;
  lastX = e.clientX; lastY = e.clientY;
  if (dragMode === 1) {{
    yaw -= dx * 0.008;
    pitch = Math.max(0.05, Math.min(1.52, pitch + dy * 0.008));
  }} else {{
    const s = dist * 0.0014;
    target[0] -= (Math.cos(yaw) * dx) * s;
    target[2] += (Math.sin(yaw) * dx) * s;
    target[1] += dy * s;
  }}
  render();
}});
canvas.addEventListener('wheel', e => {{
  e.preventDefault();
  dist = Math.max(900, Math.min(16000, dist * (e.deltaY > 0 ? 1.09 : 0.92)));
  render();
}}, {{ passive: false }});

document.getElementById('doorSlider').addEventListener('input', e => {{
  doorOpen = Number(e.target.value) / 100;
  document.getElementById('doorPct').textContent = e.target.value + '%';
  render();
}});
document.querySelectorAll('[data-preset]').forEach(btn => {{
  btn.addEventListener('click', () => {{
    activePreset = btn.dataset.preset;
    document.querySelectorAll('[data-preset]').forEach(b => b.classList.toggle('active', b === btn));
    render();
  }});
}});
document.querySelectorAll('[data-cam]').forEach(btn => {{
  btn.addEventListener('click', () => {{
    target = [SCENE.width * 0.5, 950, SCENE.depth * 0.5];
    if (btn.dataset.cam === 'iso') {{ yaw = 0.62; pitch = 0.44; dist = Math.max(SCENE.width, SCENE.depth) * 1.45; }}
    else if (btn.dataset.cam === 'front') {{ yaw = 0.0; pitch = 0.12; dist = Math.max(SCENE.width, SCENE.depth) * 1.35; }}
    else if (btn.dataset.cam === 'plan') {{ yaw = 0.0; pitch = 1.50; dist = Math.max(SCENE.width, SCENE.depth) * 1.65; }}
    render();
  }});
}});

resize();
</script>
</body>
</html>
"#,
        mod_cnt = design.cabinets.len(),
        parts_cnt = cost.total_parts_count,
        sheets_cnt = cost.total_sheets,
        band_m = cost.total_edge_band_meters,
        ct_m = cost.countertop_meters,
        net_total = cost.net_total,
        vat_pct = cost.vat_rate_pct,
        vat_amt = cost.vat_amount,
        grand_total = cost.grand_total,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cabinet_engine::create_cabinet_from_preset;
    use crate::core::cost_engine::build_manufacturing_bundle;
    use crate::core::room_engine::{create_room_template, RoomShape};
    use crate::db::database::default_settings;

    #[test]
    fn test_web3d_html_is_offline_self_contained_with_controls_and_scene() {
        let mut design = RoomDesign::default();
        create_room_template(&mut design, RoomShape::L, 3800.0, 3200.0, 2700.0);
        design.cabinets.push(create_cabinet_from_preset(
            "c1",
            CabinetCategory::Sink,
            75.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        design.cabinets.push(create_cabinet_from_preset(
            "c2",
            CabinetCategory::Drawer,
            875.0,
            75.0,
            "mat_beyaz_sunta",
            "mat_antrasit_mdf",
            "mat_arkalik_8",
            "band_antrasit_08",
        ));
        let prj = ProjectRecord {
            id: "p_web3d".into(),
            code: "PRJ-WEB3D-1".into(),
            title: "Modern L Kitchen".into(),
            account_id: String::new(),
            status: "teklif".into(),
            revision: 1,
            design,
            rooms: Vec::new(),
            active_room_idx: 0,
            profit_margin_pct: 30.0,
            vat_rate_pct: 20.0,
            labor_cost: 0.0,
            assembly_cost: 3000.0,
            delivery_cost: 1500.0,
            extra_notes: String::new(),
            grand_total: 0.0,
            created_at: "2026-12-29".into(),
            updated_at: "2026-12-29".into(),
        };
        let settings = default_settings();
        let bundle = build_manufacturing_bundle(&prj, &[], &[], &[], &settings, NestingMode::MaxRects);

        let html = export_interactive_web3d_html(&prj, &[], &[], &bundle.cost);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(!html.contains("http://") && !html.contains("https://"), "must have zero external CDN links");
        assert!(html.contains("PRJ-WEB3D-1"));
        assert!(html.contains("id=\"doorSlider\""));
        assert!(html.contains("data-preset=\"anthracite\""));
        assert!(html.contains("data-preset=\"oak\""));
        assert!(html.contains("data-preset=\"white\""));
        assert!(html.contains("data-cam=\"plan\""));
        assert!(html.contains("\"floor_poly\""));
        assert!(html.contains("\"cabinets\""));
    }
}
