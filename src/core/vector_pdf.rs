use super::i18n::{is_en, tr};
use super::module_drawing::{
    build_module_drawing_spec, collect_roughin_points, DrawingLineStyle, DrawingView2D,
    ModuleDrawingSpec, RoughInPoint,
};
use super::room_engine::{cabinet_world_aabb, wall_geom_info, wall_length};
use super::types::*;
use std::fmt::Write;

// ============================================================
// Pure-Rust Zero-Dependency Vector PDF 1.4 Engine
// - A4 Landscape (841.89 x 595.28 pt) & Portrait (595.28 x 841.89 pt)
// - Built-in Helvetica / Helvetica-Bold with WinAnsi Turkish-safe encoding
// - Exact byte-offset xref table + trailer + %%EOF
// ============================================================

pub const A4_LANDSCAPE: (f32, f32) = (841.89, 595.28);
pub const A4_PORTRAIT: (f32, f32) = (595.28, 841.89);

/// Encodes UTF-8 text into a PDF literal string using WinAnsiEncoding with safe
/// transliteration for Turkish characters not present in standard Type1 WinAnsi.
pub fn pdf_escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for ch in s.chars() {
        match ch {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            '\r' | '\n' | '\t' => out.push(' '),
            // Turkish & currency characters outside WinAnsiEncoding
            'Ğ' => out.push('G'),
            'ğ' => out.push('g'),
            'İ' => out.push('I'),
            'ı' => out.push('i'),
            'Ş' => out.push('S'),
            'ş' => out.push('s'),
            '₺' => out.push_str("TL"),
            '²' => out.push('2'),
            '→' => out.push_str("->"),
            '←' => out.push_str("<-"),
            '↑' => out.push('^'),
            '↓' => out.push('v'),
            '▪' => out.push('-'),
            // WinAnsiEncoding direct octal codes
            'Ç' => out.push_str("\\307"),
            'ç' => out.push_str("\\347"),
            'Ö' => out.push_str("\\326"),
            'ö' => out.push_str("\\366"),
            'Ü' => out.push_str("\\334"),
            'ü' => out.push_str("\\374"),
            '°' => out.push_str("\\260"),
            '×' => out.push_str("\\327"),
            'Ø' => out.push_str("\\330"),
            'ø' => out.push_str("\\370"),
            '•' => out.push_str("\\225"),
            '—' => out.push_str("\\227"),
            '–' => out.push_str("\\226"),
            '·' => out.push_str("\\267"),
            '€' => out.push_str("\\200"),
            c if (0x20..=0x7E).contains(&(c as u32)) => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

fn approx_text_width(s: &str, size: f32, bold: bool) -> f32 {
    let factor = if bold { 0.56 } else { 0.52 };
    let mut units = 0.0_f32;
    for ch in s.chars() {
        units += match ch {
            'i' | 'l' | 'I' | 'ı' | 'İ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' => 0.52,
            'f' | 'j' | 'r' | 't' | '(' | ')' | '[' | ']' | '-' | ' ' => 0.62,
            'm' | 'w' | 'M' | 'W' | '—' | '₺' => 1.42,
            'A'..='Z' | 'Ç' | 'Ö' | 'Ü' | 'Ğ' | 'Ş' | 'Ø' => 1.15,
            _ => 1.0,
        };
    }
    units * size * factor
}

fn truncate_to_width(s: &str, max_w: f32, size: f32, bold: bool) -> String {
    if approx_text_width(s, size, bold) <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        probe.push_str("...");
        if approx_text_width(&probe, size, bold) > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        s.chars().take(3).collect()
    } else {
        out.push_str("...");
        out
    }
}

fn rgb_norm(rgb: [u8; 3]) -> (f32, f32, f32) {
    (rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0)
}

/// Single PDF page builder using ergonomic top-left origin coordinates in points (`pt`).
pub struct PdfPage {
    pub width: f32,
    pub height: f32,
    buf: String,
}

impl PdfPage {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            buf: String::with_capacity(8192),
        }
    }

    #[inline]
    fn py(&self, y_top: f32) -> f32 {
        self.height - y_top
    }

    pub fn save_state(&mut self) {
        self.buf.push_str("q\n");
    }

    pub fn restore_state(&mut self) {
        self.buf.push_str("Q\n");
    }

    pub fn clip_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let y_bot = self.py(y + h);
        let _ = writeln!(self.buf, "{:.2} {:.2} {:.2} {:.2} re W n", x, y_bot, w, h);
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, rgb: [u8; 3]) {
        let (r, g, b) = rgb_norm(rgb);
        let _ = writeln!(
            self.buf,
            "q [] 0 d {:.2} w {:.3} {:.3} {:.3} RG {:.2} {:.2} m {:.2} {:.2} l S Q",
            width.max(0.2),
            r,
            g,
            b,
            x1,
            self.py(y1),
            x2,
            self.py(y2)
        );
    }

    pub fn dashed_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        rgb: [u8; 3],
        dash: f32,
        gap: f32,
    ) {
        let (r, g, b) = rgb_norm(rgb);
        let _ = writeln!(
            self.buf,
            "q [{:.2} {:.2}] 0 d {:.2} w {:.3} {:.3} {:.3} RG {:.2} {:.2} m {:.2} {:.2} l S Q",
            dash.max(1.0),
            gap.max(1.0),
            width.max(0.2),
            r,
            g,
            b,
            x1,
            self.py(y1),
            x2,
            self.py(y2)
        );
    }

    pub fn rect_fill(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (r, g, b) = rgb_norm(rgb);
        let y_bot = self.py(y + h);
        let _ = writeln!(
            self.buf,
            "q {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f Q",
            r, g, b, x, y_bot, w, h
        );
    }

    pub fn rect_stroke(&mut self, x: f32, y: f32, w: f32, h: f32, width: f32, rgb: [u8; 3]) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (r, g, b) = rgb_norm(rgb);
        let y_bot = self.py(y + h);
        let _ = writeln!(
            self.buf,
            "q [] 0 d {:.2} w {:.3} {:.3} {:.3} RG {:.2} {:.2} {:.2} {:.2} re S Q",
            width.max(0.2),
            r,
            g,
            b,
            x,
            y_bot,
            w,
            h
        );
    }

    pub fn circle(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<[u8; 3]>,
        stroke: Option<(f32, [u8; 3])>,
    ) {
        if r <= 0.05 || (fill.is_none() && stroke.is_none()) {
            return;
        }
        let py = self.py(cy);
        let k = 0.55228475_f32 * r;
        self.buf.push_str("q ");
        if let Some(fc) = fill {
            let (fr, fg, fb) = rgb_norm(fc);
            let _ = write!(self.buf, "{:.3} {:.3} {:.3} rg ", fr, fg, fb);
        }
        if let Some((sw, sc)) = stroke {
            let (sr, sg, sb) = rgb_norm(sc);
            let _ = write!(self.buf, "[] 0 d {:.2} w {:.3} {:.3} {:.3} RG ", sw.max(0.2), sr, sg, sb);
        }
        let _ = write!(
            self.buf,
            "{:.2} {:.2} m \
             {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
             {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
             {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
             {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c ",
            cx + r, py,
            cx + r, py + k, cx + k, py + r, cx, py + r,
            cx - k, py + r, cx - r, py + k, cx - r, py,
            cx - r, py - k, cx - k, py - r, cx, py - r,
            cx + k, py - r, cx + r, py - k, cx + r, py,
        );
        match (fill.is_some(), stroke.is_some()) {
            (true, true) => self.buf.push_str("B Q\n"),
            (true, false) => self.buf.push_str("f Q\n"),
            (false, true) => self.buf.push_str("S Q\n"),
            (false, false) => self.buf.push_str("n Q\n"),
        }
    }

    /// Renders text with `y` as the visual vertical baseline from top of page.
    pub fn text(&mut self, x: f32, y: f32, text: &str, size: f32, bold: bool, rgb: [u8; 3]) {
        if text.is_empty() {
            return;
        }
        let (r, g, b) = rgb_norm(rgb);
        let font = if bold { "/F2" } else { "/F1" };
        let esc = pdf_escape_text(text);
        let _ = writeln!(
            self.buf,
            "q BT {:.3} {:.3} {:.3} rg {} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm ({}) Tj ET Q",
            r,
            g,
            b,
            font,
            size.max(4.0),
            x,
            self.py(y),
            esc
        );
    }

    pub fn text_centered(&mut self, cx: f32, y: f32, text: &str, size: f32, bold: bool, rgb: [u8; 3]) {
        let w = approx_text_width(text, size, bold);
        self.text(cx - w * 0.5, y, text, size, bold, rgb);
    }

    pub fn text_right(&mut self, rx: f32, y: f32, text: &str, size: f32, bold: bool, rgb: [u8; 3]) {
        let w = approx_text_width(text, size, bold);
        self.text(rx - w, y, text, size, bold, rgb);
    }
}

/// Multi-page PDF 1.4 document writer.
pub struct PdfDocument {
    pages: Vec<PdfPage>,
}

impl Default for PdfDocument {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfDocument {
    pub fn new() -> Self {
        Self { pages: Vec::new() }
    }

    pub fn add_page(&mut self, width: f32, height: f32) -> &mut PdfPage {
        self.pages.push(PdfPage::new(width, height));
        self.pages.last_mut().expect("page just pushed")
    }

    pub fn finish(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(self.pages.len().max(1) * 8192 + 2048);
        // Header + binary marker comment
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

        let page_count = self.pages.len();
        let total_objs = 4 + page_count * 2;
        let mut offsets: Vec<usize> = vec![0; total_objs + 1];

        // Object 1: Catalog
        offsets[1] = out.len();
        out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

        // Object 2: Pages tree
        offsets[2] = out.len();
        let mut kids = String::new();
        for i in 0..page_count {
            let page_obj = 5 + i * 2;
            let _ = write!(kids, "{} 0 R ", page_obj);
        }
        let pages_obj = format!(
            "2 0 obj\n<< /Type /Pages /Kids [ {}] /Count {} >>\nendobj\n",
            kids, page_count
        );
        out.extend_from_slice(pages_obj.as_bytes());

        // Object 3: Helvetica
        offsets[3] = out.len();
        out.extend_from_slice(
            b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
        );

        // Object 4: Helvetica-Bold
        offsets[4] = out.len();
        out.extend_from_slice(
            b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>\nendobj\n",
        );

        // Page + Content Stream objects
        for (i, pg) in self.pages.iter().enumerate() {
            let page_id = 5 + i * 2;
            let content_id = 6 + i * 2;

            offsets[page_id] = out.len();
            let page_dict = format!(
                "{} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] \
/Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>\nendobj\n",
                page_id, pg.width, pg.height, content_id
            );
            out.extend_from_slice(page_dict.as_bytes());

            let stream_bytes = pg.buf.as_bytes();
            offsets[content_id] = out.len();
            let header = format!(
                "{} 0 obj\n<< /Length {} >>\nstream\n",
                content_id,
                stream_bytes.len()
            );
            out.extend_from_slice(header.as_bytes());
            out.extend_from_slice(stream_bytes);
            out.extend_from_slice(b"\nendstream\nendobj\n");
        }

        // Cross-reference table
        let xref_offset = out.len();
        let xref_hdr = format!("xref\n0 {}\n0000000000 65535 f \n", total_objs + 1);
        out.extend_from_slice(xref_hdr.as_bytes());
        for off in offsets.iter().skip(1) {
            let line = format!("{:010} 00000 n \n", off);
            out.extend_from_slice(line.as_bytes());
        }

        let trailer = format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            total_objs + 1,
            xref_offset
        );
        out.extend_from_slice(trailer.as_bytes());
        out
    }
}

// ============================================================
// Color Palette Constants
// ============================================================

const COL_NAVY: [u8; 3] = [15, 23, 42];
const COL_SLATE_DARK: [u8; 3] = [30, 41, 59];
const COL_SLATE: [u8; 3] = [71, 85, 105];
const COL_MUTED: [u8; 3] = [100, 116, 139];
const COL_BORDER: [u8; 3] = [148, 163, 184];
const COL_GRID: [u8; 3] = [203, 213, 225];
const COL_LIGHT_BG: [u8; 3] = [241, 245, 249];
const COL_ROW_ALT: [u8; 3] = [248, 250, 252];
const COL_WHITE: [u8; 3] = [255, 255, 255];
const COL_DIM_BLUE: [u8; 3] = [3, 105, 161];
const COL_BALLOON_RED: [u8; 3] = [220, 38, 38];
const COL_AMBER_BG: [u8; 3] = [255, 251, 235];
const COL_AMBER_HDR: [u8; 3] = [254, 243, 199];
const COL_AMBER_BRD: [u8; 3] = [217, 119, 6];
const COL_AMBER_TXT: [u8; 3] = [146, 64, 14];
const COL_GOLD: [u8; 3] = [253, 230, 138];

// ============================================================
// Exporter 1: Module Technical Manufacturing Drawings (A4 Landscape)
// ============================================================

fn pdf_line_style(style: DrawingLineStyle) -> (f32, [u8; 3], Option<(f32, f32)>) {
    match style {
        DrawingLineStyle::SolidHeavy => (1.25, COL_NAVY, None),
        DrawingLineStyle::SolidMedium => (0.85, COL_SLATE_DARK, None),
        DrawingLineStyle::Thin => (0.55, COL_MUTED, None),
        DrawingLineStyle::Dashed => (0.65, COL_SLATE, Some((4.0, 2.5))),
        DrawingLineStyle::CenterLine => (0.6, COL_DIM_BLUE, Some((6.5, 2.5))),
        DrawingLineStyle::Dimension => (0.6, COL_DIM_BLUE, None),
        DrawingLineStyle::Hatch => (0.4, COL_BORDER, None),
    }
}

fn draw_pdf_view_quadrant(
    pg: &mut PdfPage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    view: &DrawingView2D,
    show_balloons: bool,
) {
    pg.rect_fill(x, y, w, h, COL_WHITE);
    pg.rect_stroke(x, y, w, h, 0.75, COL_BORDER);

    let title_h = 15.0;
    pg.rect_fill(x, y, w, title_h, COL_LIGHT_BG);
    pg.line(x, y + title_h, x + w, y + title_h, 0.6, COL_BORDER);
    let title_fit = truncate_to_width(&view.title, w - 12.0, 7.5, true);
    pg.text(x + 6.0, y + 10.5, &title_fit, 7.5, true, COL_NAVY);

    let pad = 6.0;
    let ix = x + pad;
    let iy = y + title_h + pad;
    let iw = (w - 2.0 * pad).max(10.0);
    let ih = (h - title_h - 2.0 * pad).max(10.0);

    let bw = view.bounds_w.max(1.0);
    let bh = view.bounds_h.max(1.0);
    let sc = (iw / bw).min(ih / bh);
    let ox = ix + (iw - bw * sc) * 0.5;
    let oy = iy + (ih - bh * sc) * 0.5;
    let tx = |vx: f32| ox + vx * sc;
    let ty = |vy: f32| oy + vy * sc;

    pg.save_state();
    pg.clip_rect(x + 1.0, y + title_h + 1.0, w - 2.0, h - title_h - 2.0);

    // 1. Rectangles
    for r in &view.rects {
        let rx = tx(r.x);
        let ry = ty(r.y);
        let rw = (r.w * sc).max(0.5);
        let rh = (r.h * sc).max(0.5);
        if let Some(fc) = r.fill_rgb {
            pg.rect_fill(rx, ry, rw, rh, fc);
        }
        let (lw, col, dash) = pdf_line_style(r.style);
        if let Some((d, g)) = dash {
            pg.dashed_line(rx, ry, rx + rw, ry, lw, col, d, g);
            pg.dashed_line(rx + rw, ry, rx + rw, ry + rh, lw, col, d, g);
            pg.dashed_line(rx + rw, ry + rh, rx, ry + rh, lw, col, d, g);
            pg.dashed_line(rx, ry + rh, rx, ry, lw, col, d, g);
        } else {
            pg.rect_stroke(rx, ry, rw, rh, lw, col);
        }
    }

    // 2. Lines
    for l in &view.lines {
        let (lw, col, dash) = pdf_line_style(l.style);
        if let Some((d, g)) = dash {
            pg.dashed_line(tx(l.x1), ty(l.y1), tx(l.x2), ty(l.y2), lw, col, d, g);
        } else {
            pg.line(tx(l.x1), ty(l.y1), tx(l.x2), ty(l.y2), lw, col);
        }
    }

    // 3. Dimensions
    let tick = 2.4;
    for d in &view.dims {
        let (x1, y1, x2, y2) = (tx(d.x1), ty(d.y1), tx(d.x2), ty(d.y2));
        let off = d.offset * sc;
        let ext_over = 2.8 * if off >= 0.0 { 1.0 } else { -1.0 };
        if d.vertical {
            let dx = x1 + off;
            pg.line(x1, y1, dx + ext_over, y1, 0.45, COL_DIM_BLUE);
            pg.line(x2, y2, dx + ext_over, y2, 0.45, COL_DIM_BLUE);
            pg.line(dx, y1, dx, y2, 0.65, COL_DIM_BLUE);
            for py in [y1, y2] {
                pg.line(dx - tick, py + tick, dx + tick, py - tick, 0.85, COL_DIM_BLUE);
            }
            let my = (y1 + y2) * 0.5 + 2.2;
            let tw = approx_text_width(&d.label, 6.2, false);
            if off < 0.0 {
                pg.rect_fill(dx - tw - 5.0, my - 6.0, tw + 3.0, 7.5, COL_WHITE);
                pg.text_right(dx - 3.0, my, &d.label, 6.2, false, COL_DIM_BLUE);
            } else {
                pg.rect_fill(dx + 2.0, my - 6.0, tw + 3.0, 7.5, COL_WHITE);
                pg.text(dx + 3.5, my, &d.label, 6.2, false, COL_DIM_BLUE);
            }
        } else {
            let dy = y1 + off;
            pg.line(x1, y1, x1, dy + ext_over, 0.45, COL_DIM_BLUE);
            pg.line(x2, y2, x2, dy + ext_over, 0.45, COL_DIM_BLUE);
            pg.line(x1, dy, x2, dy, 0.65, COL_DIM_BLUE);
            for px in [x1, x2] {
                pg.line(px - tick, dy + tick, px + tick, dy - tick, 0.85, COL_DIM_BLUE);
            }
            let mx = (x1 + x2) * 0.5;
            let my = if off > 0.0 { dy + 7.2 } else { dy - 2.4 };
            let tw = approx_text_width(&d.label, 6.2, false);
            pg.rect_fill(mx - tw * 0.5 - 1.5, my - 6.0, tw + 3.0, 7.5, COL_WHITE);
            pg.text_centered(mx, my, &d.label, 6.2, false, COL_DIM_BLUE);
        }
    }

    // 4. Texts
    for t in &view.texts {
        let fsz = (t.size_mm * sc).clamp(5.8, 8.8);
        let col = if t.bold { COL_NAVY } else { COL_SLATE_DARK };
        if t.align_center {
            pg.text_centered(tx(t.x), ty(t.y) + fsz * 0.32, &t.text, fsz, t.bold, col);
        } else {
            pg.text(tx(t.x), ty(t.y) + fsz * 0.32, &t.text, fsz, t.bold, col);
        }
    }

    // 5. Part Callout Balloons
    if show_balloons {
        for b in &view.balloons {
            let bx = tx(b.x);
            let by = ty(b.y);
            let tgx = tx(b.target_x);
            let tgy = ty(b.target_y);
            pg.line(bx, by, tgx, tgy, 0.7, COL_BALLOON_RED);
            pg.circle(tgx, tgy, 1.6, Some(COL_BALLOON_RED), None);
            pg.circle(bx, by, 6.0, Some(COL_WHITE), Some((1.0, COL_BALLOON_RED)));
            pg.text_centered(
                bx,
                by + 2.3,
                &format!("{}", b.number),
                6.5,
                true,
                COL_BALLOON_RED,
            );
        }
    }

    pg.restore_state();
}

fn draw_module_spec_page(pg: &mut PdfPage, spec: &ModuleDrawingSpec) {
    let (pw, ph) = (pg.width, pg.height);
    let m = 16.0;
    // Double engineering frame
    pg.rect_stroke(m, m, pw - 2.0 * m, ph - 2.0 * m, 1.4, COL_NAVY);
    pg.rect_stroke(m + 4.0, m + 4.0, pw - 2.0 * m - 8.0, ph - 2.0 * m - 8.0, 0.6, COL_SLATE);

    let cx = m + 9.0;
    let cy = m + 9.0;
    let cw = pw - 2.0 * (m + 9.0);
    let ch = ph - 2.0 * (m + 9.0);

    // Top Navy Banner
    let banner_h = 22.0;
    pg.rect_fill(cx, cy, cw, banner_h, COL_NAVY);
    let left_hdr = format!("{} - {} ({})", spec.module_code, spec.module_name, spec.category_label);
    pg.text(cx + 8.0, cy + 14.5, &truncate_to_width(&left_hdr, cw * 0.62, 9.5, true), 9.5, true, COL_WHITE);
    let right_hdr = format!(
        "{}  |  {}: {}  |  {}",
        spec.dims_text,
        tr("Ölçek", "Scale"),
        spec.scale_label,
        spec.date_str
    );
    pg.text_right(cx + cw - 8.0, cy + 14.5, &right_hdr, 8.5, true, COL_GOLD);

    let gap = 5.0;
    let views_top = cy + banner_h + gap;
    let footer_h = 165.0;
    let views_h = (ch - banner_h - footer_h - 2.0 * gap).max(160.0);
    let q_w = (cw - gap) * 0.5;
    let q_h = (views_h - gap) * 0.5;

    // 4 Views
    draw_pdf_view_quadrant(pg, cx, views_top, q_w, q_h, &spec.front_view, false);
    draw_pdf_view_quadrant(pg, cx + q_w + gap, views_top, q_w, q_h, &spec.side_section, false);
    draw_pdf_view_quadrant(pg, cx, views_top + q_h + gap, q_w, q_h, &spec.top_section, false);
    draw_pdf_view_quadrant(pg, cx + q_w + gap, views_top + q_h + gap, q_w, q_h, &spec.iso_callout, true);

    // Bottom Strip: Left = Part Summary + Assembly Notes, Right = ISO Title Block (Antet)
    let foot_y = views_top + views_h + gap;
    let antet_w = 275.0;
    let left_w = cw - antet_w - gap;

    // Left: Part Summary Table (top 112pt) + Assembly Notes (bottom 48pt)
    let tbl_h = 112.0;
    pg.rect_fill(cx, foot_y, left_w, tbl_h, COL_WHITE);
    pg.rect_stroke(cx, foot_y, left_w, tbl_h, 0.75, COL_BORDER);
    pg.rect_fill(cx, foot_y, left_w, 14.0, COL_SLATE_DARK);
    pg.text(
        cx + 5.0,
        foot_y + 10.0,
        &format!(
            "{} ({} {})",
            tr("PARCA & 4-KENAR PVC LISTESI", "PART & 4-EDGE PVC SCHEDULE"),
            spec.parts.len(),
            tr("kalem", "items")
        ),
        7.0,
        true,
        COL_WHITE,
    );

    // Table header row
    let th_y = foot_y + 14.0;
    pg.rect_fill(cx, th_y, left_w, 12.0, COL_LIGHT_BG);
    pg.line(cx, th_y + 12.0, cx + left_w, th_y + 12.0, 0.5, COL_BORDER);
    let col_x = [cx + 4.0, cx + 24.0, cx + 165.0, cx + 275.0, cx + 340.0, cx + 370.0];
    let headers = [
        "No",
        tr("Parça Adı", "Part Name"),
        tr("Malzeme", "Material"),
        tr("Kesim (mm)", "Cut (mm)"),
        tr("Ad", "Qty"),
        tr("PVC Bant", "PVC Band"),
    ];
    for (i, h_lbl) in headers.iter().enumerate() {
        pg.text(col_x[i], th_y + 8.8, h_lbl, 6.4, true, COL_NAVY);
    }

    let max_rows = 8usize;
    let row_h = 10.4;
    for (idx, row) in spec.parts.iter().take(max_rows).enumerate() {
        let ry = th_y + 12.0 + idx as f32 * row_h;
        if idx % 2 == 1 {
            pg.rect_fill(cx + 0.5, ry, left_w - 1.0, row_h, COL_ROW_ALT);
        }
        let ty = ry + 7.6;
        pg.text(col_x[0], ty, &format!("#{}", row.balloon_no), 6.2, true, COL_BALLOON_RED);
        pg.text(col_x[1], ty, &truncate_to_width(&row.name, 136.0, 6.2, false), 6.2, false, COL_NAVY);
        pg.text(col_x[2], ty, &truncate_to_width(&row.material, 105.0, 6.0, false), 6.0, false, COL_SLATE);
        pg.text(col_x[3], ty, &format!("{:.1}x{:.1}", row.cut_l, row.cut_w), 6.2, true, COL_NAVY);
        pg.text(col_x[4], ty, &format!("{}", row.qty), 6.2, true, COL_NAVY);
        pg.text(col_x[5], ty, &truncate_to_width(&row.band_summary, left_w - 374.0, 6.0, false), 6.0, false, COL_SLATE_DARK);
    }
    if spec.parts.len() > max_rows {
        let extra = spec.parts.len() - max_rows;
        pg.text(
            cx + 5.0,
            foot_y + tbl_h - 3.0,
            &if is_en() {
                format!("+ {} more part rows (see full cutlist CSV)", extra)
            } else {
                format!("+ {} ek parca satiri (tam kesim listesi CSV dosyasina bakiniz)", extra)
            },
            5.8,
            false,
            COL_MUTED,
        );
    }

    // Assembly Notes box below parts table
    let notes_y = foot_y + tbl_h + 4.0;
    let notes_h = footer_h - tbl_h - 4.0;
    pg.rect_fill(cx, notes_y, left_w, notes_h, COL_AMBER_BG);
    pg.rect_stroke(cx, notes_y, left_w, notes_h, 0.75, COL_AMBER_BRD);
    pg.rect_fill(cx, notes_y, left_w, 12.0, COL_AMBER_HDR);
    pg.text(
        cx + 5.0,
        notes_y + 8.8,
        tr("IMALAT VE MONTAJ NOTLARI", "MANUFACTURING & ASSEMBLY NOTES"),
        6.5,
        true,
        COL_AMBER_TXT,
    );
    for (i, note) in spec.assembly_notes.iter().take(4).enumerate() {
        let ny = notes_y + 20.5 + i as f32 * 8.6;
        if ny > notes_y + notes_h - 2.0 {
            break;
        }
        let clipped = truncate_to_width(&format!("• {}", note), left_w - 10.0, 6.2, false);
        pg.text(cx + 5.0, ny, &clipped, 6.2, false, COL_SLATE_DARK);
    }

    // Right: ISO/TS Title Block (Antet)
    let ax = cx + left_w + gap;
    pg.rect_fill(ax, foot_y, antet_w, footer_h, COL_WHITE);
    pg.rect_stroke(ax, foot_y, antet_w, footer_h, 1.1, COL_NAVY);
    pg.rect_fill(ax, foot_y, antet_w, 16.0, COL_NAVY);
    pg.text(
        ax + 6.0,
        foot_y + 11.2,
        tr("TEKNIK ANTET (ISO / TS IMALAT PAFTASI)", "TITLE BLOCK (ISO MANUFACTURING SHEET)"),
        7.0,
        true,
        COL_WHITE,
    );

    let antet_rows = [
        (tr("Proje", "Project"), spec.project_name.as_str()),
        (tr("Müşteri", "Customer"), spec.customer_name.as_str()),
        (tr("Modül", "Module"), spec.module_name.as_str()),
        (tr("Ölçü", "Dims"), spec.dims_text.as_str()),
        (tr("Gövde", "Body"), spec.body_mat_name.as_str()),
        (tr("Kapak", "Front"), spec.front_mat_name.as_str()),
        (tr("Arkalık", "Back"), spec.back_mat_name.as_str()),
        (tr("Baza/Ayak", "Base"), spec.base_support_label.as_str()),
    ];
    let strip_h = 18.0;
    let rows_top = foot_y + 16.0;
    let rows_h = footer_h - 16.0 - strip_h;
    let rh = rows_h / antet_rows.len() as f32;
    let lbl_w = 54.0;
    pg.line(ax + lbl_w, rows_top, ax + lbl_w, foot_y + footer_h - strip_h, 0.5, COL_GRID);
    for (i, (k, v)) in antet_rows.iter().enumerate() {
        let ry = rows_top + i as f32 * rh;
        if i > 0 {
            pg.line(ax, ry, ax + antet_w, ry, 0.45, COL_GRID);
        }
        let ty = ry + rh * 0.5 + 2.3;
        pg.text(ax + 5.0, ty, &format!("{}:", k), 6.5, true, COL_SLATE);
        let val_fit = truncate_to_width(v, antet_w - lbl_w - 8.0, 6.7, false);
        pg.text(ax + lbl_w + 4.0, ty, &val_fit, 6.7, false, COL_NAVY);
    }

    let strip_y = foot_y + footer_h - strip_h;
    pg.line(ax, strip_y, ax + antet_w, strip_y, 0.9, COL_NAVY);
    let sy = strip_y + 12.2;
    pg.text(
        ax + 6.0,
        sy,
        &format!("{}: {}", tr("KOD", "CODE"), spec.module_code),
        7.8,
        true,
        COL_DIM_BLUE,
    );
    pg.text_centered(
        ax + antet_w * 0.52,
        sy,
        &format!("{}: {}", tr("ÖLÇEK", "SCALE"), spec.scale_label),
        7.2,
        true,
        COL_NAVY,
    );
    pg.text_right(ax + antet_w - 6.0, sy, &spec.date_str, 7.2, false, COL_SLATE);
}

/// Renders all cabinet modules in `design` as a crisp pure-Rust A4 landscape PDF 1.4
/// (1 full 4-view blueprint + dims + balloons + part schedule + Antet per page).
pub fn export_module_drawings_pdf(
    design: &RoomDesign,
    mats: &[MaterialItem],
    project_name: &str,
    customer_name: &str,
) -> Vec<u8> {
    let mut doc = PdfDocument::new();
    if design.cabinets.is_empty() {
        let pg = doc.add_page(A4_LANDSCAPE.0, A4_LANDSCAPE.1);
        pg.rect_stroke(24.0, 24.0, A4_LANDSCAPE.0 - 48.0, A4_LANDSCAPE.1 - 48.0, 1.2, COL_NAVY);
        pg.text_centered(
            A4_LANDSCAPE.0 * 0.5,
            A4_LANDSCAPE.1 * 0.5,
            tr("Projede imalat paftası oluşturulacak modül bulunamadı.", "No modules found for manufacturing drawings."),
            12.0,
            true,
            COL_SLATE,
        );
        return doc.finish();
    }

    for (idx, cab) in design.cabinets.iter().enumerate() {
        let spec = build_module_drawing_spec(cab, idx, design, mats, project_name, customer_name);
        let pg = doc.add_page(A4_LANDSCAPE.0, A4_LANDSCAPE.1);
        draw_module_spec_page(pg, &spec);
    }
    doc.finish()
}

// ============================================================
// Exporter 2: Native Pure-Rust Quotation & BOM PDF (A4 Portrait)
// ============================================================

fn currency_pdf_label(currency: &str) -> &'static str {
    match currency {
        "USD" => "USD",
        "EUR" => "EUR",
        _ => "TL",
    }
}

/// Exports a crisp, multi-page pure-Rust Quotation + Module Schedule + Cost Breakdown + Hardware BOM PDF.
pub fn export_quote_pdf(
    project: &ProjectRecord,
    bundle: &ManufacturingBundle,
    settings: &WorkshopSettings,
) -> Vec<u8> {
    let mut doc = PdfDocument::new();
    let (pw, ph) = A4_PORTRAIT;
    let m = 34.0;
    let cw = pw - 2.0 * m;
    let cur = currency_pdf_label(&settings.currency);
    let c = &bundle.cost;
    let en = is_en();

    let pg = doc.add_page(pw, ph);

    // Header Banner
    pg.rect_fill(m, m, cw, 54.0, COL_NAVY);
    pg.rect_fill(m, m + 54.0, cw, 3.0, COL_AMBER_BRD);
    pg.text(
        m + 12.0,
        m + 21.0,
        &truncate_to_width(&settings.company_name, cw * 0.62, 14.0, true),
        14.0,
        true,
        COL_WHITE,
    );
    let contact_line = format!(
        "{} | {} | {}",
        settings.address, settings.phone, settings.email
    );
    pg.text(
        m + 12.0,
        m + 37.0,
        &truncate_to_width(&contact_line, cw * 0.66, 7.5, false),
        7.5,
        false,
        COL_GRID,
    );
    pg.text_right(
        m + cw - 12.0,
        m + 21.0,
        &format!("{} - REV.{}", tr("TEKLIF", "QUOTATION"), project.revision),
        12.0,
        true,
        COL_GOLD,
    );
    pg.text_right(
        m + cw - 12.0,
        m + 37.0,
        &format!("{}: {}  |  {}", tr("Kod", "Code"), project.code, today_iso()),
        8.0,
        false,
        COL_WHITE,
    );

    // Project Info & KPI Summary Strip
    let mut y = m + 68.0;
    pg.rect_fill(m, y, cw, 36.0, COL_LIGHT_BG);
    pg.rect_stroke(m, y, cw, 36.0, 0.7, COL_BORDER);
    pg.text(
        m + 10.0,
        y + 14.0,
        &format!("{}: {}", tr("Proje", "Project"), project.title),
        9.5,
        true,
        COL_NAVY,
    );
    let kpi = if en {
        format!(
            "Modules: {}  |  Parts: {} pcs  |  Sheets: {} (Yield {:.1}%)  |  PVC Edge Band: {:.1} m",
            project.design.cabinets.len(),
            c.total_parts_count,
            c.total_sheets,
            bundle.nesting.avg_utilization_pct,
            c.total_edge_band_meters
        )
    } else {
        format!(
            "Modül: {}  |  Parça: {} adet  |  Plaka: {} (Verim %{:.1})  |  PVC Bant: {:.1} m",
            project.design.cabinets.len(),
            c.total_parts_count,
            c.total_sheets,
            bundle.nesting.avg_utilization_pct,
            c.total_edge_band_meters
        )
    };
    pg.text(m + 10.0, y + 28.5, &kpi, 8.0, false, COL_SLATE_DARK);
    y += 46.0;

    // Section 1: Module List Table
    pg.text(
        m,
        y + 9.0,
        tr("1. MODÜL VE ÖLÇÜ LİSTESİ", "1. MODULE & DIMENSION SCHEDULE"),
        9.5,
        true,
        COL_NAVY,
    );
    y += 14.0;
    pg.rect_fill(m, y, cw, 16.0, COL_SLATE_DARK);
    let mcols = [m + 6.0, m + 30.0, m + 210.0, m + 335.0, m + 420.0];
    for (i, h) in [
        "#",
        tr("Modül Adı", "Module Name"),
        tr("Kategori", "Category"),
        tr("Ölçü (mm)", "Dims (mm)"),
        tr("Kapak/Çek/Raf", "Dr/Drw/Sh"),
    ]
    .iter()
    .enumerate()
    {
        pg.text(mcols[i], y + 11.2, h, 7.5, true, COL_WHITE);
    }
    y += 16.0;

    let max_mod_rows_p1 = 16usize;
    let mod_row_h = 14.5;
    for (idx, cab) in project.design.cabinets.iter().take(max_mod_rows_p1).enumerate() {
        if idx % 2 == 1 {
            pg.rect_fill(m, y, cw, mod_row_h, COL_ROW_ALT);
        }
        pg.line(m, y + mod_row_h, m + cw, y + mod_row_h, 0.4, COL_GRID);
        let ty = y + 10.2;
        pg.text(mcols[0], ty, &format!("M{}", idx + 1), 7.5, true, COL_DIM_BLUE);
        pg.text(mcols[1], ty, &truncate_to_width(&cab.name, 174.0, 7.5, false), 7.5, false, COL_NAVY);
        pg.text(mcols[2], ty, &truncate_to_width(cab.category.label(), 118.0, 7.2, false), 7.2, false, COL_SLATE);
        pg.text(
            mcols[3],
            ty,
            &format!("{:.0}×{:.0}×{:.0}", cab.width, cab.height, cab.depth),
            7.4,
            false,
            COL_NAVY,
        );
        pg.text(
            mcols[4],
            ty,
            &format!("{} / {} / {}", cab.door_count, cab.drawer_count, cab.shelf_count),
            7.4,
            false,
            COL_SLATE_DARK,
        );
        y += mod_row_h;
    }
    if project.design.cabinets.len() > max_mod_rows_p1 {
        pg.text(
            m + 6.0,
            y + 10.0,
            &if en {
                format!("+ {} additional modules included in totals.", project.design.cabinets.len() - max_mod_rows_p1)
            } else {
                format!("+ {} ek modül toplama dahildir.", project.design.cabinets.len() - max_mod_rows_p1)
            },
            7.2,
            false,
            COL_MUTED,
        );
        y += 14.0;
    }
    y += 14.0;

    // Section 2: Cost Breakdown Table
    pg.text(
        m,
        y + 9.0,
        tr("2. MALİYET VE FİYAT DÖKÜMÜ", "2. COST & PRICING BREAKDOWN"),
        9.5,
        true,
        COL_NAVY,
    );
    y += 14.0;
    pg.rect_fill(m, y, cw, 16.0, COL_SLATE_DARK);
    pg.text(m + 8.0, y + 11.2, tr("Maliyet Kalemi", "Cost Item"), 7.5, true, COL_WHITE);
    pg.text_right(m + cw - 8.0, y + 11.2, tr("Tutar", "Amount"), 7.5, true, COL_WHITE);
    y += 16.0;

    let mut cost_rows: Vec<(String, f32)> = vec![(
        if en {
            format!("Sheet Materials ({} sheets, yield {:.1}%)", c.total_sheets, bundle.nesting.avg_utilization_pct)
        } else {
            format!("Plaka Malzemeler ({} plaka, verim %{:.1})", c.total_sheets, bundle.nesting.avg_utilization_pct)
        },
        c.sheets_cost,
    )];
    if c.custom_solid_cost > 0.0 {
        cost_rows.push((tr("Masif / Özel Paneller", "Solid Wood / Custom Panels").to_string(), c.custom_solid_cost));
    }
    if c.countertop_cost > 0.0 {
        cost_rows.push((
            if en {
                format!("Countertop & Backsplash ({:.2} m)", c.countertop_meters)
            } else {
                format!("Tezgah & Alınlık ({:.2} mt)", c.countertop_meters)
            },
            c.countertop_cost,
        ));
    }
    cost_rows.push((
        if en {
            format!("PVC Edge Banding ({:.1} m)", c.total_edge_band_meters)
        } else {
            format!("PVC Kenar Bandı ({:.1} m)", c.total_edge_band_meters)
        },
        c.edge_band_cost,
    ));
    cost_rows.push((tr("Hırdavat & Bağlantı Elemanları", "Hardware & Fasteners").to_string(), c.hardware_cost));
    if c.imported_cost > 0.0 {
        cost_rows.push((tr("Ek / İthal Ekipmanlar", "Imported / Extra Equipment").to_string(), c.imported_cost));
    }
    cost_rows.push((tr("Atölye İşçiliği", "Workshop Labor").to_string(), c.labor_cost));
    cost_rows.push((tr("Montaj & Nakliye", "Assembly & Delivery").to_string(), c.assembly_cost + c.delivery_cost));

    for (idx, (lbl, val)) in cost_rows.iter().enumerate() {
        if idx % 2 == 1 {
            pg.rect_fill(m, y, cw, 15.0, COL_ROW_ALT);
        }
        pg.line(m, y + 15.0, m + cw, y + 15.0, 0.4, COL_GRID);
        pg.text(m + 8.0, y + 10.6, lbl, 8.0, false, COL_NAVY);
        pg.text_right(m + cw - 8.0, y + 10.6, &format!("{:.2} {}", val, cur), 8.0, false, COL_NAVY);
        y += 15.0;
    }

    // Totals Box (right-aligned)
    y += 10.0;
    let tot_w = 240.0;
    let tx = m + cw - tot_w;
    pg.rect_fill(tx, y, tot_w, 66.0, COL_WHITE);
    pg.rect_stroke(tx, y, tot_w, 66.0, 0.9, COL_NAVY);

    pg.text(tx + 8.0, y + 13.0, tr("Ara Toplam (KDV Hariç)", "Subtotal (Excl. VAT)"), 8.2, false, COL_SLATE_DARK);
    pg.text_right(tx + tot_w - 8.0, y + 13.0, &format!("{:.2} {}", c.net_total, cur), 8.2, true, COL_NAVY);
    pg.line(tx, y + 20.0, tx + tot_w, y + 20.0, 0.45, COL_GRID);

    let vat_lbl = if en {
        format!("VAT ({:.0}%)", c.vat_rate_pct)
    } else {
        format!("KDV (%{:.0})", c.vat_rate_pct)
    };
    pg.text(tx + 8.0, y + 33.0, &vat_lbl, 8.2, false, COL_SLATE_DARK);
    pg.text_right(tx + tot_w - 8.0, y + 33.0, &format!("{:.2} {}", c.vat_amount, cur), 8.2, false, COL_NAVY);

    pg.rect_fill(tx, y + 42.0, tot_w, 24.0, COL_NAVY);
    pg.text(tx + 8.0, y + 57.5, tr("GENEL TOPLAM", "GRAND TOTAL"), 9.8, true, COL_GOLD);
    pg.text_right(tx + tot_w - 8.0, y + 57.5, &format!("{:.2} {}", c.grand_total, cur), 10.5, true, COL_WHITE);

    // Notes Box on left beside Totals Box
    let notes_w = cw - tot_w - 12.0;
    pg.rect_fill(m, y, notes_w, 66.0, COL_AMBER_BG);
    pg.rect_stroke(m, y, notes_w, 66.0, 0.8, COL_AMBER_BRD);
    pg.text(m + 8.0, y + 13.0, tr("Teklif Notları & Şartlar", "Quote Notes & Terms"), 8.0, true, COL_AMBER_TXT);
    let note_txt = if project.extra_notes.trim().is_empty() {
        tr(
            "Teklif 15 gün geçerlidir. Üretim süresi onay sonrası 15 iş günüdür.",
            "Valid for 15 days. Production lead time is 15 business days after approval.",
        )
    } else {
        project.extra_notes.as_str()
    };
    for (li, line) in note_txt.lines().take(3).enumerate() {
        pg.text(
            m + 8.0,
            y + 27.0 + li as f32 * 11.5,
            &truncate_to_width(line, notes_w - 14.0, 7.5, false),
            7.5,
            false,
            COL_SLATE_DARK,
        );
    }

    // Footer Signature Strip
    let foot_y = ph - 52.0;
    pg.line(m, foot_y, m + cw, foot_y, 0.6, COL_BORDER);
    pg.text(m, foot_y + 13.0, tr("Hazırlayan / Firma Onayı", "Prepared By / Workshop"), 7.5, true, COL_SLATE);
    pg.text_right(m + cw, foot_y + 13.0, tr("Müşteri Onayı & İmza", "Customer Approval & Signature"), 7.5, true, COL_SLATE);
    pg.text_centered(
        pw * 0.5,
        ph - 20.0,
        &format!("FurniCAD v{} — Pure-Rust Vector PDF", env!("CARGO_PKG_VERSION")),
        6.8,
        false,
        COL_MUTED,
    );

    // Optional Page 2: Hardware BOM Summary if non-empty
    if !bundle.hardware.is_empty() {
        let p2 = doc.add_page(pw, ph);
        p2.rect_fill(m, m, cw, 28.0, COL_NAVY);
        p2.text(
            m + 10.0,
            m + 18.0,
            &format!(
                "{} — {} ({})",
                project.code,
                tr("HIRDAVAT VE AKSESUAR LİSTESİ (BOM)", "HARDWARE & ACCESSORIES SCHEDULE (BOM)"),
                bundle.hardware.len()
            ),
            9.5,
            true,
            COL_WHITE,
        );
        let mut hy = m + 38.0;
        p2.rect_fill(m, hy, cw, 16.0, COL_SLATE_DARK);
        p2.text(m + 8.0, hy + 11.0, tr("Aksesuar", "Hardware Item"), 7.6, true, COL_WHITE);
        p2.text(m + 290.0, hy + 11.0, tr("Miktar", "Qty"), 7.6, true, COL_WHITE);
        p2.text(m + 350.0, hy + 11.0, tr("Birim", "Unit"), 7.6, true, COL_WHITE);
        p2.text_right(m + cw - 8.0, hy + 11.0, tr("Tutar", "Total"), 7.6, true, COL_WHITE);
        hy += 16.0;
        for (i, h) in bundle.hardware.iter().take(42).enumerate() {
            if i % 2 == 1 {
                p2.rect_fill(m, hy, cw, 14.5, COL_ROW_ALT);
            }
            p2.line(m, hy + 14.5, m + cw, hy + 14.5, 0.35, COL_GRID);
            p2.text(m + 8.0, hy + 10.2, &truncate_to_width(&h.name, 274.0, 7.6, false), 7.6, false, COL_NAVY);
            p2.text(m + 290.0, hy + 10.2, &format!("{:.1}", h.quantity), 7.6, true, COL_NAVY);
            p2.text(m + 350.0, hy + 10.2, &h.unit, 7.6, false, COL_SLATE);
            p2.text_right(m + cw - 8.0, hy + 10.2, &format!("{:.2} {}", h.quantity * h.unit_price, cur), 7.6, false, COL_NAVY);
            hy += 14.5;
        }
    }

    doc.finish()
}

// ============================================================
// Exporter 3: Contractor Site Rough-In Sheet PDF (A4 Landscape)
// ============================================================

fn roughin_point_color(kind_label: &str) -> [u8; 3] {
    let low = kind_label.to_lowercase();
    if low.contains("su") || low.contains("water") || low.contains("gider") || low.contains("drain") {
        [2, 132, 199] // Water Blue
    } else if low.contains("gaz") || low.contains("gas") || low.contains("kombi") || low.contains("combi") {
        [217, 119, 6] // Gas Amber
    } else if low.contains("baca") || low.contains("duct") || low.contains("hood") || low.contains("davlumbaz") {
        [124, 58, 237] // Exhaust Purple
    } else {
        [220, 38, 38] // Electrical Red
    }
}

fn draw_roughin_wall_diagram(
    pg: &mut PdfPage,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    wall: Option<&RoomWall>,
    wall_id: &str,
    wall_len: f32,
    wall_h: f32,
    design: &RoomDesign,
    pts: &[(usize, &RoughInPoint)],
) {
    pg.rect_fill(x, y, w, h, COL_WHITE);
    pg.rect_stroke(x, y, w, h, 0.85, COL_BORDER);
    pg.rect_fill(x, y, w, 16.0, COL_LIGHT_BG);
    pg.line(x, y + 16.0, x + w, y + 16.0, 0.6, COL_BORDER);
    pg.text(
        x + 7.0,
        y + 11.2,
        &format!(
            "{}: {}  ({:.0} × {:.0} mm) — {} {}",
            tr("DUVAR", "WALL"),
            wall_id,
            wall_len,
            wall_h,
            pts.len(),
            tr("nokta", "pts")
        ),
        7.8,
        true,
        COL_NAVY,
    );

    let pad_l = 38.0;
    let pad_r = 16.0;
    let pad_t = 24.0;
    let pad_b = 26.0;
    let iw = (w - pad_l - pad_r).max(40.0);
    let ih = (h - pad_t - pad_b).max(40.0);
    let sc = (iw / wall_len.max(500.0)).min(ih / wall_h.max(1800.0));
    let ox = x + pad_l + (iw - wall_len * sc) * 0.5;
    let oy_bottom = y + pad_t + ih - (ih - wall_h * sc) * 0.5;

    let wx = |mm: f32| ox + mm * sc;
    let wy = |mm: f32| oy_bottom - mm * sc;

    // Wall outline
    pg.rect_fill(wx(0.0), wy(wall_h), wall_len * sc, wall_h * sc, [250, 251, 253]);
    pg.rect_stroke(wx(0.0), wy(wall_h), wall_len * sc, wall_h * sc, 1.1, COL_NAVY);

    // Reference horizontal lines: Countertop 860mm & Upper Base 1450mm
    for (elev, lbl) in [(860.0_f32, "860"), (1450.0_f32, "1450")] {
        if elev < wall_h {
            pg.dashed_line(wx(0.0), wy(elev), wx(wall_len), wy(elev), 0.45, COL_BORDER, 4.0, 3.0);
            pg.text_right(wx(0.0) - 4.0, wy(elev) + 2.2, lbl, 5.8, false, COL_MUTED);
        }
    }
    pg.text_right(wx(0.0) - 4.0, wy(0.0) + 2.2, "0", 6.0, true, COL_NAVY);
    pg.text_right(wx(0.0) - 4.0, wy(wall_h) + 2.5, &format!("{:.0}", wall_h), 6.0, true, COL_NAVY);

    // X-axis ticks every 500mm
    let mut tx_mm = 0.0_f32;
    while tx_mm <= wall_len + 1.0 {
        let px = wx(tx_mm.min(wall_len));
        pg.line(px, wy(0.0), px, wy(0.0) + 4.0, 0.5, COL_SLATE);
        pg.text_centered(px, wy(0.0) + 12.0, &format!("{:.0}", tx_mm.min(wall_len)), 5.8, false, COL_SLATE);
        tx_mm += 500.0;
    }

    // Ghost cabinet outlines on this wall
    if let Some(w_ref) = wall {
        let info = wall_geom_info(w_ref, design.width * 0.5, design.depth * 0.5);
        for cab in &design.cabinets {
            let bb = cabinet_world_aabb(cab);
            let cx_w = (bb.min_x + bb.max_x) * 0.5;
            let cz_w = (bb.min_z + bb.max_z) * 0.5;
            let dist = ((cx_w - info.cab_origin_x) * info.nx + (cz_w - info.cab_origin_y) * info.ny).abs();
            let t = (cx_w - info.cab_origin_x) * info.cab_tx + (cz_w - info.cab_origin_y) * info.cab_ty;
            if dist <= cab.depth + 220.0 && t >= -100.0 && t <= wall_len + 100.0 {
                let left = (t - cab.width * 0.5).clamp(0.0, wall_len);
                let right = (t + cab.width * 0.5).clamp(0.0, wall_len);
                if right > left + 10.0 {
                    let rx = wx(left);
                    let ry = wy((cab.y + cab.height).min(wall_h));
                    let rw = (right - left) * sc;
                    let rh = (cab.height.min(wall_h - cab.y)).max(0.0) * sc;
                    pg.dashed_line(rx, ry, rx + rw, ry, 0.45, COL_GRID, 3.0, 2.0);
                    pg.dashed_line(rx + rw, ry, rx + rw, ry + rh, 0.45, COL_GRID, 3.0, 2.0);
                    pg.dashed_line(rx + rw, ry + rh, rx, ry + rh, 0.45, COL_GRID, 3.0, 2.0);
                    pg.dashed_line(rx, ry + rh, rx, ry, 0.45, COL_GRID, 3.0, 2.0);
                }
            }
        }
    }

    // Plot Rough-In Points
    for &(num, pt) in pts {
        let px = wx(pt.x_from_left_mm.clamp(0.0, wall_len));
        let py = wy(pt.y_from_floor_mm.clamp(0.0, wall_h));
        let col = roughin_point_color(&pt.kind_label);
        pg.dashed_line(px, py, px, wy(0.0), 0.35, col, 2.0, 2.0);
        pg.dashed_line(wx(0.0), py, px, py, 0.35, col, 2.0, 2.0);
        pg.circle(px, py, 6.2, Some(COL_WHITE), Some((1.1, col)));
        pg.text_centered(px, py + 2.2, &format!("{}", num), 6.2, true, col);
        pg.text_centered(
            px,
            py - 8.5,
            &format!("({:.0},{:.0})", pt.x_from_left_mm, pt.y_from_floor_mm),
            5.4,
            false,
            COL_SLATE_DARK,
        );
    }
}

/// Exports a contractor-ready Site Plumbing / Electrical / Gas / Hood Rough-In Sheet (A4 Landscape PDF).
pub fn export_roughin_pdf(
    design: &RoomDesign,
    project_name: &str,
    customer_name: &str,
) -> Vec<u8> {
    let mut doc = PdfDocument::new();
    let (pw, ph) = A4_LANDSCAPE;
    let m = 18.0;
    let cw = pw - 2.0 * m;
    let points = collect_roughin_points(design);
    let numbered: Vec<(usize, &RoughInPoint)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| (i + 1, p))
        .collect();

    // Collect distinct walls represented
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

    let pg = doc.add_page(pw, ph);
    pg.rect_stroke(m, m, cw, ph - 2.0 * m, 1.3, COL_NAVY);

    // Top Header Banner
    let cx = m + 8.0;
    let cy = m + 8.0;
    let icw = cw - 16.0;
    pg.rect_fill(cx, cy, icw, 26.0, COL_NAVY);
    pg.text(
        cx + 8.0,
        cy + 16.5,
        tr(
            "TESİSAT ÖN HAZIRLIK PAFTASI (SU / ELEKTRİK / GAZ / BACA)",
            "SITE ROUGH-IN BLUEPRINT (PLUMBING / ELECTRICAL / GAS / DUCT)",
        ),
        10.0,
        true,
        COL_WHITE,
    );
    pg.text_right(
        cx + icw - 8.0,
        cy + 16.5,
        &format!("{} | {} | {}", project_name, customer_name, today_iso()),
        8.0,
        true,
        COL_GOLD,
    );

    // Legend bar
    let leg_y = cy + 30.0;
    pg.rect_fill(cx, leg_y, icw, 15.0, COL_LIGHT_BG);
    pg.rect_stroke(cx, leg_y, icw, 15.0, 0.5, COL_BORDER);
    let legend_items = [
        ([2, 132, 199], tr("Su & Pis Su Gideri", "Water & Drain")),
        ([220, 38, 38], tr("Elektrik Prizi (16A / 3-Faz)", "Electrical Socket (16A / 3-Ph)")),
        ([217, 119, 6], tr("Doğalgaz & Kombi", "Gas & Combi Boiler")),
        ([124, 58, 237], tr("Davlumbaz Bacası (Ø150)", "Hood Exhaust Duct (Ø150)")),
    ];
    let mut lx = cx + 10.0;
    for (col, lbl) in legend_items {
        pg.circle(lx, leg_y + 7.5, 4.0, Some(col), None);
        pg.text(lx + 8.0, leg_y + 10.2, lbl, 7.2, true, COL_NAVY);
        lx += approx_text_width(lbl, 7.2, true) + 34.0;
    }

    // Wall Elevation Diagrams (top area: up to 2 walls side-by-side)
    let diag_y = leg_y + 20.0;
    let diag_h = 228.0;
    let show_walls: Vec<&String> = wall_ids.iter().take(2).collect();
    let gap = 8.0;
    let each_w = if show_walls.len() == 1 {
        icw
    } else {
        (icw - gap) * 0.5
    };
    for (wi, wid) in show_walls.iter().enumerate() {
        let wall_ref = design.walls.iter().find(|w| &w.id == *wid);
        let wlen = wall_ref.map(wall_length).unwrap_or_else(|| design.width.max(3000.0));
        let wh = wall_ref.map(|w| w.height).unwrap_or_else(|| design.height.max(2600.0));
        let w_pts: Vec<(usize, &RoughInPoint)> = numbered
            .iter()
            .copied()
            .filter(|(_, p)| p.wall_id == **wid)
            .collect();
        draw_roughin_wall_diagram(
            pg,
            cx + wi as f32 * (each_w + gap),
            diag_y,
            each_w,
            diag_h,
            wall_ref,
            wid,
            wlen,
            wh,
            design,
            &w_pts,
        );
    }

    // Complete Rough-In Coordinate Table (bottom area)
    let tbl_y = diag_y + diag_h + 8.0;
    let tbl_h = (ph - m - 8.0) - tbl_y;
    pg.rect_fill(cx, tbl_y, icw, tbl_h, COL_WHITE);
    pg.rect_stroke(cx, tbl_y, icw, tbl_h, 0.85, COL_NAVY);
    pg.rect_fill(cx, tbl_y, icw, 16.0, COL_SLATE_DARK);
    let tcols = [cx + 6.0, cx + 32.0, cx + 88.0, cx + 275.0, cx + 365.0, cx + 455.0];
    for (i, hdr) in [
        "#",
        tr("Duvar", "Wall"),
        tr("Tesisat Noktası", "Rough-In Point"),
        tr("Soldan X (mm)", "X from Left (mm)"),
        tr("Yerden Y (mm)", "Y from Floor (mm)"),
        tr("Usta / Şantiye Notu", "Contractor Note"),
    ]
    .iter()
    .enumerate()
    {
        pg.text(tcols[i], tbl_y + 11.0, hdr, 7.2, true, COL_WHITE);
    }

    let row_h = 13.5;
    let max_rows = ((tbl_h - 18.0) / row_h).floor().max(1.0) as usize;
    if numbered.is_empty() {
        pg.text(
            cx + 10.0,
            tbl_y + 32.0,
            tr("Projede tesisat noktası tespit edilmedi.", "No rough-in utility points detected in project."),
            8.0,
            false,
            COL_MUTED,
        );
    } else {
        for (ri, &(num, pt)) in numbered.iter().take(max_rows).enumerate() {
            let ry = tbl_y + 16.0 + ri as f32 * row_h;
            if ri % 2 == 1 {
                pg.rect_fill(cx + 0.5, ry, icw - 1.0, row_h, COL_ROW_ALT);
            }
            pg.line(cx, ry + row_h, cx + icw, ry + row_h, 0.35, COL_GRID);
            let ty = ry + 9.8;
            let col = roughin_point_color(&pt.kind_label);
            pg.text(tcols[0], ty, &format!("#{}", num), 7.2, true, col);
            pg.text(tcols[1], ty, &pt.wall_id, 7.2, true, COL_NAVY);
            pg.text(tcols[2], ty, &truncate_to_width(&pt.kind_label, 180.0, 7.2, true), 7.2, true, COL_NAVY);
            pg.text(tcols[3], ty, &format!("{:.0} mm", pt.x_from_left_mm), 7.4, true, COL_DIM_BLUE);
            pg.text(tcols[4], ty, &format!("{:.0} mm", pt.y_from_floor_mm), 7.4, true, COL_DIM_BLUE);
            pg.text(tcols[5], ty, &truncate_to_width(&pt.note, icw - 460.0, 7.0, false), 7.0, false, COL_SLATE_DARK);
        }
    }

    doc.finish()
}

// ============================================================
// Unit Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::cost_engine::build_manufacturing_bundle;
    use crate::db::database::AppDatabase;

    fn assert_valid_pdf_structure(bytes: &[u8], tag: &str) {
        assert!(bytes.len() > 400, "{} PDF too small: {} bytes", tag, bytes.len());
        assert!(bytes.starts_with(b"%PDF-1.4\n"), "{} missing %PDF-1.4 header", tag);
        let text = String::from_utf8_lossy(bytes);
        assert!(text.contains("\nxref\n"), "{} missing xref table", tag);
        assert!(text.contains("\ntrailer\n"), "{} missing trailer", tag);
        assert!(text.contains("\nstartxref\n"), "{} missing startxref", tag);
        assert!(text.trim_end().ends_with("%%EOF"), "{} missing %%EOF", tag);
        assert!(text.contains("/Type /Page"), "{} missing /Type /Page", tag);
        assert!(text.contains("stream\n") && text.contains("\nendstream"), "{} missing non-empty stream", tag);
    }

    #[test]
    fn test_vector_pdf_primitives_and_turkish_escaping() {
        let escaped = pdf_escape_text("Gövde (18mm) — Şık Ağaç ₺ 25° × Ø50");
        assert!(escaped.contains("\\(") && escaped.contains("\\)"));
        assert!(escaped.contains("TL"));
        assert!(escaped.contains("\\366")); // ö
        assert!(escaped.contains("\\260")); // °
        assert!(escaped.contains("\\327")); // ×
        assert!(escaped.contains("\\330")); // Ø
        assert!(escaped.is_ascii(), "Escaped PDF text must be pure ASCII: {}", escaped);

        let mut doc = PdfDocument::new();
        let pg = doc.add_page(A4_LANDSCAPE.0, A4_LANDSCAPE.1);
        pg.rect_fill(20.0, 20.0, 200.0, 100.0, [240, 245, 250]);
        pg.rect_stroke(20.0, 20.0, 200.0, 100.0, 1.0, [15, 23, 42]);
        pg.line(20.0, 20.0, 220.0, 120.0, 1.0, [3, 105, 161]);
        pg.dashed_line(20.0, 120.0, 220.0, 20.0, 0.8, [220, 38, 38], 4.0, 2.0);
        pg.circle(120.0, 70.0, 18.0, Some([255, 255, 255]), Some((1.0, [220, 38, 38])));
        pg.text(30.0, 50.0, "Türkçe Test ŞĞÜÖÇİ", 11.0, true, [15, 23, 42]);

        let bytes = doc.finish();
        assert_valid_pdf_structure(&bytes, "primitives");
    }

    #[test]
    fn test_export_module_drawings_quote_and_roughin_pdfs() {
        let tmp_db = std::env::temp_dir().join(format!("atolye_vpdf_{}.sqlite", gen_id("db")));
        let db = AppDatabase::open(&tmp_db.to_string_lossy()).unwrap();
        let prj = &db.projects[0];
        let bundle = build_manufacturing_bundle(
            prj,
            &db.materials,
            &db.bands,
            &db.hardware,
            &db.settings,
            NestingMode::MaxRects,
        );

        let mod_pdf = export_module_drawings_pdf(&prj.design, &db.materials, &prj.title, "Test Müşteri");
        assert_valid_pdf_structure(&mod_pdf, "module_drawings");
        let mod_txt = String::from_utf8_lossy(&mod_pdf);
        let expected_count = format!("/Count {}", prj.design.cabinets.len());
        assert!(mod_txt.contains(&expected_count), "Expected {} in module PDF", expected_count);

        let quote_pdf = export_quote_pdf(prj, &bundle, &db.settings);
        assert_valid_pdf_structure(&quote_pdf, "quote");

        let roughin_pdf = export_roughin_pdf(&prj.design, &prj.title, "Test Müşteri");
        assert_valid_pdf_structure(&roughin_pdf, "roughin");

        let _ = std::fs::remove_file(&tmp_db);
    }

    #[test]
    fn test_vector_pdf_empty_design_safety() {
        let empty = RoomDesign::default();
        let mod_pdf = export_module_drawings_pdf(&empty, &[], "Empty Project", "Client");
        assert_valid_pdf_structure(&mod_pdf, "empty_module");
        let rgh_pdf = export_roughin_pdf(&empty, "Empty Project", "Client");
        assert_valid_pdf_structure(&rgh_pdf, "empty_roughin");
    }
}
