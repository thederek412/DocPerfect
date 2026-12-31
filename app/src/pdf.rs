//! PDF export for DocPerfect documents.

use crate::model::{Align, Style, TabLeader};
use crate::preview::{self, JustifyParts, PageItem, Preview, Run};
use crate::theme;
use printpdf::*;
use std::collections::HashMap;
use std::io::Cursor;

struct PdfFonts {
    embedded: HashMap<usize, IndirectFontRef>,
    dejavu_serif: [Option<IndirectFontRef>; 4],
    dejavu_mono: [Option<IndirectFontRef>; 4],
    symbol: Option<IndirectFontRef>,
    zapf_dingbats: Option<IndirectFontRef>,
}

impl PdfFonts {
    fn new() -> Self {
        Self {
            embedded: HashMap::new(),
            dejavu_serif: [None, None, None, None],
            dejavu_mono: [None, None, None, None],
            symbol: None,
            zapf_dingbats: None,
        }
    }

    fn pick_resolved(
        &mut self,
        doc: &PdfDocumentReference,
        resolved: theme::ResolvedFont,
    ) -> Result<IndirectFontRef, String> {
        match resolved {
            theme::ResolvedFont::Urw(idx) => {
                let face = &theme::URW_FACES[idx];
                if face.is_ttf {
                    if let Some(existing) = self.embedded.get(&idx) {
                        return Ok(existing.clone());
                    }
                    let font_ref = doc
                        .add_external_font(Cursor::new(face.bytes))
                        .map_err(|e| format!("Font error ({}): {:?}", face.ps_name, e))?;
                    self.embedded.insert(idx, font_ref.clone());
                    Ok(font_ref)
                } else if face.family == "ZapfDingbats" {
                    if let Some(existing) = &self.zapf_dingbats {
                        return Ok(existing.clone());
                    }
                    let font_ref = doc
                        .add_builtin_font(BuiltinFont::ZapfDingbats)
                        .map_err(|e| format!("Font error: {:?}", e))?;
                    self.zapf_dingbats = Some(font_ref.clone());
                    Ok(font_ref)
                } else {
                    if let Some(existing) = &self.symbol {
                        return Ok(existing.clone());
                    }
                    let font_ref = doc
                        .add_builtin_font(BuiltinFont::Symbol)
                        .map_err(|e| format!("Font error: {:?}", e))?;
                    self.symbol = Some(font_ref.clone());
                    Ok(font_ref)
                }
            }
            theme::ResolvedFont::DejaVuSerif(sidx) => {
                let s = sidx.min(3);
                if let Some(existing) = &self.dejavu_serif[s] {
                    return Ok(existing.clone());
                }
                let font_ref = doc
                    .add_external_font(Cursor::new(theme::dejavu_serif_bytes(s)))
                    .map_err(|e| format!("Font error (DejaVuSerif[{}]): {:?}", s, e))?;
                self.dejavu_serif[s] = Some(font_ref.clone());
                Ok(font_ref)
            }
            theme::ResolvedFont::DejaVuMono(sidx) => {
                let s = sidx.min(3);
                if let Some(existing) = &self.dejavu_mono[s] {
                    return Ok(existing.clone());
                }
                let font_ref = doc
                    .add_external_font(Cursor::new(theme::dejavu_mono_bytes(s)))
                    .map_err(|e| format!("Font error (DejaVuSansMono[{}]): {:?}", s, e))?;
                self.dejavu_mono[s] = Some(font_ref.clone());
                Ok(font_ref)
            }
        }
    }

    fn pick(
        &mut self,
        doc: &PdfDocumentReference,
        style: Style,
        base_font: usize,
    ) -> Result<IndirectFontRef, String> {
        let idx = theme::urw_pick(style.font.unwrap_or(base_font), style);
        self.pick_resolved(doc, theme::ResolvedFont::Urw(idx))
    }
}

fn draw_pdf_line(
    layer: &PdfLayerReference,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: f32,
) {
    layer.set_outline_thickness(thickness);
    layer.add_line(Line {
        points: vec![
            (Point::new(Pt(x1).into(), Pt(y1).into()), false),
            (Point::new(Pt(x2).into(), Pt(y2).into()), false),
        ],
        is_closed: false,
    });
}

fn draw_pdf_text(
    layer: &PdfLayerReference,
    text: &str,
    pt: f32,
    x: f32,
    y: f32,
    font_ref: &IndirectFontRef,
    tracking_pt: f32,
) {
    layer.begin_text_section();
    layer.set_font(font_ref, pt);
    if tracking_pt.abs() > 1e-4 {
        layer.set_character_spacing(tracking_pt);
    }
    layer.set_text_cursor(Pt(x).into(), Pt(y).into());
    layer.write_text(text, font_ref);
    if tracking_pt.abs() > 1e-4 {
        layer.set_character_spacing(0.0);
    }
    layer.end_text_section();
}

fn utf16be_with_bom(ch: char) -> Vec<u8> {
    let mut out = vec![0xFE, 0xFF];
    let mut buf = [0u16; 2];
    for unit in ch.encode_utf16(&mut buf) {
        out.extend_from_slice(&unit.to_be_bytes());
    }
    out
}

fn pdf_ink_rgb(style: Style) -> (f32, f32, f32) {
    if style.redline {
        crate::model::PrintColor::Red.pdf_rgb()
    } else {
        style.color.pdf_rgb()
    }
}

fn is_default_pdf_ink(style: Style) -> bool {
    !style.redline && style.color == crate::model::PrintColor::Default
}

fn draw_pdf_composed_fraction(
    layer: &PdfLayerReference,
    font_ref: &IndirectFontRef,
    ch: char,
    cf: theme::ComposedFraction,
    x: f32,
    y: f32,
) {
    let mut props = lopdf::Dictionary::new();
    props.set(
        "ActualText",
        lopdf::Object::String(utf16be_with_bom(ch), lopdf::StringFormat::Hexadecimal),
    );
    layer.add_operation(lopdf::content::Operation::new(
        "BDC",
        vec![
            lopdf::Object::Name(b"Span".to_vec()),
            lopdf::Object::Dictionary(props),
        ],
    ));
    draw_pdf_text(
        layer,
        cf.num,
        cf.digit_pt,
        x + cf.num_dx,
        y + cf.num_rise,
        font_ref,
        0.0,
    );
    if let Some(sl) = cf.slash_line {
        draw_pdf_line(
            layer,
            x + sl.x0,
            y + sl.y0,
            x + sl.x1,
            y + sl.y1,
            sl.stroke_pt,
        );
    } else {
        draw_pdf_text(
            layer,
            cf.slash,
            cf.slash_pt,
            x + cf.slash_dx,
            y + cf.slash_rise,
            font_ref,
            0.0,
        );
    }
    let den_y = y - cf.den_drop;
    if let Some(step) = cf.mono_den_step {
        for (k, dch) in cf.den.chars().enumerate() {
            let mut s = [0u8; 4];
            let ds = dch.encode_utf8(&mut s);
            draw_pdf_text(
                layer,
                ds,
                cf.digit_pt,
                x + cf.den_dx + k as f32 * step,
                den_y,
                font_ref,
                0.0,
            );
        }
    } else {
        draw_pdf_text(layer, cf.den, cf.digit_pt, x + cf.den_dx, den_y, font_ref, 0.0);
    }
    layer.add_operation(lopdf::content::Operation::new("EMC", vec![]));
}

#[allow(clippy::too_many_arguments)]
fn draw_pdf_text_resolved(
    doc: &PdfDocumentReference,
    layer: &PdfLayerReference,
    fonts: &mut PdfFonts,
    picked_idx: usize,
    text: &str,
    pt: f32,
    x: f32,
    y: f32,
    tracking_pt: f32,
) -> Result<(), String> {
    if text.is_empty() {
        return Ok(());
    }
    enum PdfPiece {
        Plain(theme::ResolvedFont, String),
        Fraction(char, theme::ComposedFraction),
    }
    let mut pieces: Vec<PdfPiece> = Vec::new();
    for ch in text.chars() {
        if ch == '\u{00AD}' {
            continue;
        }
        let draw_ch = if ch == '\u{00A0}' { ' ' } else { ch };
        if let Some(cf) = theme::compose_fraction(picked_idx, draw_ch, pt) {
            pieces.push(PdfPiece::Fraction(draw_ch, cf));
            continue;
        }
        let resolved = theme::resolve_char_font(picked_idx, draw_ch);
        if let Some(PdfPiece::Plain(prev_font, buf)) = pieces.last_mut() {
            if *prev_font == resolved {
                buf.push(draw_ch);
                continue;
            }
        }
        pieces.push(PdfPiece::Plain(resolved, draw_ch.to_string()));
    }
    let piece_count = pieces.len();
    let mut cur_x = x;
    for (idx, piece) in pieces.into_iter().enumerate() {
        match piece {
            PdfPiece::Plain(resolved, seg) => {
                let font_ref = fonts.pick_resolved(doc, resolved)?;
                draw_pdf_text(layer, &seg, pt, cur_x, y, &font_ref, tracking_pt);
                if idx + 1 < piece_count {
                    let seg_w = theme::resolved_text_width(resolved, &seg, pt)
                        .unwrap_or_else(|| seg.chars().count() as f32 * pt * 0.5);
                    cur_x += seg_w + seg.chars().count() as f32 * tracking_pt;
                }
            }
            PdfPiece::Fraction(ch, cf) => {
                let font_ref = fonts.pick_resolved(doc, theme::ResolvedFont::Urw(picked_idx))?;
                draw_pdf_composed_fraction(layer, &font_ref, ch, cf, cur_x, y);
                if idx + 1 < piece_count {
                    cur_x += cf.width + tracking_pt;
                }
            }
        }
    }
    Ok(())
}

fn draw_simple_runs(
    doc: &PdfDocumentReference,
    layer: &PdfLayerReference,
    fonts: &mut PdfFonts,
    preview: &Preview,
    runs: &[Run],
    mut x: f32,
    baseline_y: f32,
) -> Result<(), String> {
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let n_pt = preview::normal_pt(run.style, preview.size, preview.base_size);
        let y_shift = if run.style.superscript {
            0.34 * n_pt
        } else if run.style.subscript {
            -0.18 * n_pt
        } else {
            0.0
        };
        let parts = preview::expand_typographic_parts(
            &run.text,
            run.style,
            preview.size,
            preview.base_size,
            preview.base_font,
        );
        let single_part = parts.len() == 1;
        let picked_idx = theme::urw_pick(run.style.font.unwrap_or(preview.base_font), run.style);
        for p in parts {
            x += p.pre_gap;
            let y = baseline_y + y_shift;
            let colored = !is_default_pdf_ink(p.style);
            if colored {
                let (r, g, b) = pdf_ink_rgb(p.style);
                layer.set_fill_color(Color::Rgb(Rgb::new(r, g, b, None)));
                layer.set_outline_color(Color::Rgb(Rgb::new(r, g, b, None)));
            }
            draw_pdf_text_resolved(doc, layer, fonts, picked_idx, &p.text, p.pt, x, y, p.tracking)?;
            let char_gaps = p.text.chars().count().saturating_sub(1) as f32 * p.tracking;
            let part_w = if single_part
                && !p.style.small_caps
                && !p.style.superscript
                && !p.style.subscript
                && p.tracking.abs() <= 1e-4
                && p.pre_gap.abs() <= 1e-4
            {
                run.width
            } else {
                theme::ttf_text_width(picked_idx, &p.text, p.pt)
                    .unwrap_or_else(|| p.text.chars().count() as f32 * p.pt * 0.5)
                    + char_gaps
            };
            if p.style.double_underline {
                draw_pdf_line(layer, x, baseline_y - 1.5, x + part_w, baseline_y - 1.5, 0.55);
                draw_pdf_line(layer, x, baseline_y - 3.3, x + part_w, baseline_y - 3.3, 0.55);
            } else if p.style.underline {
                let uy = baseline_y - 2.0;
                draw_pdf_line(layer, x, uy, x + part_w, uy, 0.75);
            }
            if p.style.strikeout {
                let sy = y + p.pt * 0.30;
                draw_pdf_line(layer, x, sy, x + part_w, sy, 0.65);
            }
            if colored {
                layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
                layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
            }
            x += part_w;
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_justified_runs(
    doc: &PdfDocumentReference,
    layer: &PdfLayerReference,
    fonts: &mut PdfFonts,
    preview: &Preview,
    parts: &JustifyParts,
    start_x: f32,
    baseline_y: f32,
    target_w: f32,
) -> Result<(), String> {
    let leading_w: f32 = parts.leading.iter().map(|r| r.width).sum();
    let words_w: f32 = parts
        .words
        .iter()
        .flat_map(|w| w.iter())
        .map(|r| r.width)
        .sum();
    let gaps_w: f32 = parts
        .gaps
        .iter()
        .flat_map(|g| g.iter())
        .map(|r| r.width)
        .sum();
    let trailing_w: f32 = parts.trailing.iter().map(|r| r.width).sum();
    let natural_w = leading_w + words_w + gaps_w + trailing_w;
    let slack = (target_w - natural_w).max(0.0);
    let extra = slack / parts.gaps.len().max(1) as f32;

    let uy = baseline_y - 2.0;
    let sy = baseline_y + preview.size * 0.30;
    let mut x = start_x;
    for run in &parts.leading {
        let colored = !is_default_pdf_ink(run.style);
        if colored {
            let (r, g, b) = pdf_ink_rgb(run.style);
            layer.set_outline_color(Color::Rgb(Rgb::new(r, g, b, None)));
        }
        if run.style.double_underline && run.width > 0.0 {
            draw_pdf_line(layer, x, baseline_y - 1.5, x + run.width, baseline_y - 1.5, 0.55);
            draw_pdf_line(layer, x, baseline_y - 3.3, x + run.width, baseline_y - 3.3, 0.55);
        } else if run.style.underline && run.width > 0.0 {
            draw_pdf_line(layer, x, uy, x + run.width, uy, 0.75);
        }
        if run.style.strikeout && run.width > 0.0 {
            draw_pdf_line(layer, x, sy, x + run.width, sy, 0.65);
        }
        if colored {
            layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
        }
        x += run.width;
    }

    for (i, word_runs) in parts.words.iter().enumerate() {
        draw_simple_runs(doc, layer, fonts, preview, word_runs, x, baseline_y)?;
        let word_w: f32 = word_runs.iter().map(|r| r.width).sum();
        x += word_w;
        if let Some(gap_runs) = parts.gaps.get(i) {
            let nat_gap: f32 = gap_runs.iter().map(|r| r.width).sum();
            let stretched = nat_gap + extra;
            let mut gx = x;
            for run in gap_runs {
                let share = if nat_gap > 0.0 {
                    stretched * (run.width / nat_gap)
                } else {
                    stretched / gap_runs.len().max(1) as f32
                };
                let colored = !is_default_pdf_ink(run.style);
                if colored {
                    let (r, g, b) = pdf_ink_rgb(run.style);
                    layer.set_outline_color(Color::Rgb(Rgb::new(r, g, b, None)));
                }
                if run.style.double_underline && share > 0.0 {
                    draw_pdf_line(layer, gx, baseline_y - 1.5, gx + share, baseline_y - 1.5, 0.55);
                    draw_pdf_line(layer, gx, baseline_y - 3.3, gx + share, baseline_y - 3.3, 0.55);
                } else if run.style.underline && share > 0.0 {
                    draw_pdf_line(layer, gx, uy, gx + share, uy, 0.75);
                }
                if run.style.strikeout && share > 0.0 {
                    draw_pdf_line(layer, gx, sy, gx + share, sy, 0.65);
                }
                if colored {
                    layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
                }
                gx += share;
            }
            x += stretched;
        }
    }
    Ok(())
}

pub fn export_pdf(preview: &Preview) -> Result<Vec<u8>, String> {
    export_pdf_selection(preview, None)
}

/// Export only the chosen pages (zero-based indices), keeping each page's
/// original number in the footer.  `None` exports the whole document.
pub fn export_pdf_selection(
    preview: &Preview,
    selection: Option<&[usize]>,
) -> Result<Vec<u8>, String> {
    let indices: Vec<usize> = match selection {
        Some(pages) => pages
            .iter()
            .copied()
            .filter(|&p| p < preview.pages.len())
            .collect(),
        None => (0..preview.pages.len()).collect(),
    };
    if indices.is_empty() {
        return Err("There are no pages to export".to_string());
    }

    let title = if preview.title.is_empty() {
        "DocPerfect Document"
    } else {
        &preview.title
    };

    let (first_w, first_h, _, _, _, _) = preview.page_geometry(indices[0]);
    let (doc, first_page, first_layer) = PdfDocument::new(
        title,
        Pt(first_w).into(),
        Pt(first_h).into(),
        "Layer 1",
    );

    let mut fonts = PdfFonts::new();

    let line_h = preview.line_height();

    for (out_idx, &p_idx) in indices.iter().enumerate() {
        let page = &preview.pages[p_idx];
        let (pw, ph, m_top, _m_bot, m_left, m_right) = preview.page_geometry(p_idx);
        let (page_ref, layer_ref) = if out_idx == 0 {
            (first_page, first_layer)
        } else {
            doc.add_page(
                Pt(pw).into(),
                Pt(ph).into(),
                format!("Page {}", p_idx + 1),
            )
        };

        let current_layer = doc.get_page(page_ref).get_layer(layer_ref);
        current_layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
        current_layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));

        for item in &page.items {
            match item {
                PageItem::Text { y, line } => {
                    let y_from_top = m_top + *y;
                    let baseline_y = ph - (y_from_top + line.max_size * 0.85);
                    if let Some(segs) = &line.tab_segments {
                        let leader_font = if theme::URW_FACES
                            [preview.base_font.min(theme::URW_FACES.len() - 1)]
                        .is_ttf
                        {
                            preview.base_font
                        } else {
                            theme::DEFAULT_FONT
                        };
                        let leader_ref = fonts.pick(&doc, Style::default(), leader_font)?;
                        for seg in segs {
                            if seg.leader != TabLeader::None && seg.leader_x1 > seg.leader_x0 {
                                let lx0 = m_left + line.x + seg.leader_x0;
                                let lx1 = m_left + line.x + seg.leader_x1;
                                match seg.leader {
                                    TabLeader::Dots => {
                                        // Grid-aligned open dot leaders (Bringhurst §2.1.10).
                                        current_layer.set_fill_color(Color::Rgb(Rgb::new(0.45, 0.45, 0.48, None)));
                                        let step = 7.5_f32;
                                        let mut px = (lx0 / step).ceil() * step;
                                        if px < lx0 {
                                            px = lx0;
                                        }
                                        while px < lx1 - 1.0 {
                                            current_layer.use_text(
                                                ".",
                                                preview.size * 0.9,
                                                Pt(px).into(),
                                                Pt(baseline_y).into(),
                                                &leader_ref,
                                            );
                                            px += step;
                                        }
                                        current_layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
                                    }
                                    TabLeader::Dashes => {
                                        current_layer.set_outline_color(Color::Rgb(Rgb::new(0.45, 0.45, 0.48, None)));
                                        let mut px = lx0;
                                        while px < lx1 - 2.0 {
                                            draw_pdf_line(
                                                &current_layer,
                                                px,
                                                baseline_y + preview.size * 0.22,
                                                (px + 3.5).min(lx1),
                                                baseline_y + preview.size * 0.22,
                                                0.5,
                                            );
                                            px += 6.5;
                                        }
                                        current_layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
                                    }
                                    TabLeader::Underline => {
                                        draw_pdf_line(&current_layer, lx0, baseline_y - 1.5, lx1, baseline_y - 1.5, 0.5);
                                    }
                                    TabLeader::None => {}
                                }
                            }
                            if !seg.runs.is_empty() {
                                draw_simple_runs(
                                    &doc,
                                    &current_layer,
                                    &mut fonts,
                                    preview,
                                    &seg.runs,
                                    m_left + line.x + seg.x,
                                    baseline_y,
                                )?;
                            }
                        }
                    } else {
                        let align_offset = match line.align {
                            Align::Left | Align::Full => 0.0,
                            Align::Center => ((line.flow_w - line.indent - line.width) * 0.5).max(0.0),
                            Align::Right => (line.flow_w - line.indent - line.width).max(0.0),
                        };

                        let x = m_left + line.x + line.indent + align_offset;
                        if line.justify {
                            if let Some(parts) = line.justify_parts.as_ref().filter(|p| !p.gaps.is_empty()) {
                                let target_w = (line.flow_w - line.indent).max(0.0);
                                draw_justified_runs(
                                    &doc,
                                    &current_layer,
                                    &mut fonts,
                                    preview,
                                    parts,
                                    x,
                                    baseline_y,
                                    target_w,
                                )?;
                            } else {
                                draw_simple_runs(
                                    &doc,
                                    &current_layer,
                                    &mut fonts,
                                    preview,
                                    &line.runs,
                                    x,
                                    baseline_y,
                                )?;
                            }
                        } else {
                            draw_simple_runs(
                                &doc,
                                &current_layer,
                                &mut fonts,
                                preview,
                                &line.runs,
                                x,
                                baseline_y,
                            )?;
                        }
                    }
                }
                PageItem::HRule { y, x, w, .. } => {
                    let ry = ph - (m_top + *y + line_h * 0.42);
                    let x0 = m_left + *x;
                    let x1 = x0 + *w;
                    draw_pdf_line(&current_layer, x0, ry, x1, ry, 0.75);
                }
                PageItem::TableRow(tr) => {
                    let row_top = m_top + tr.y_top;
                    let row_bot = row_top + tr.height;
                    let y_top_pdf = ph - row_top;
                    let y_bot_pdf = ph - row_bot;
                    for cell in &tr.cells {
                        if let Some((r, g, b)) = cell.shade {
                            let x0 = m_left + tr.x_offset + cell.x;
                            let x1 = x0 + cell.w;
                            current_layer.set_fill_color(Color::Rgb(Rgb::new(
                                r as f32 / 255.0,
                                g as f32 / 255.0,
                                b as f32 / 255.0,
                                None,
                            )));
                            let rect = printpdf::Polygon {
                                rings: vec![vec![
                                    (Point::new(Pt(x0).into(), Pt(y_bot_pdf).into()), false),
                                    (Point::new(Pt(x1).into(), Pt(y_bot_pdf).into()), false),
                                    (Point::new(Pt(x1).into(), Pt(y_top_pdf).into()), false),
                                    (Point::new(Pt(x0).into(), Pt(y_top_pdf).into()), false),
                                ]],
                                mode: printpdf::path::PaintMode::Fill,
                                winding_order: printpdf::path::WindingOrder::NonZero,
                            };
                            current_layer.add_polygon(rect);
                            current_layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
                        }
                    }
                    for cell in &tr.cells {
                        let inner_w = (cell.w - 2.0 * tr.pad_x).max(0.0);
                        let mut ly = 0.0f32;
                        for cl in &cell.lines {
                            if !cl.runs.is_empty() {
                                let line_top = row_top + tr.pad_y + ly;
                                let baseline_y = ph - (line_top + cl.max_size * 0.85);
                                let align_off = match cell.align {
                                    Align::Left | Align::Full => 0.0,
                                    Align::Center => ((inner_w - cl.width) * 0.5).max(0.0),
                                    Align::Right => (inner_w - cl.width).max(0.0),
                                };
                                let cx = m_left + tr.x_offset + cell.x + tr.pad_x + align_off;
                                if cl.justify {
                                    if let Some(parts) = cl.justify_parts.as_ref().filter(|p| !p.gaps.is_empty()) {
                                        draw_justified_runs(
                                            &doc,
                                            &current_layer,
                                            &mut fonts,
                                            preview,
                                            parts,
                                            cx,
                                            baseline_y,
                                            inner_w,
                                        )?;
                                    } else {
                                        draw_simple_runs(
                                            &doc,
                                            &current_layer,
                                            &mut fonts,
                                            preview,
                                            &cl.runs,
                                            cx,
                                            baseline_y,
                                        )?;
                                    }
                                } else {
                                    draw_simple_runs(
                                        &doc,
                                        &current_layer,
                                        &mut fonts,
                                        preview,
                                        &cl.runs,
                                        cx,
                                        baseline_y,
                                    )?;
                                }
                            }
                            ly += cl.line_h;
                        }
                    }
                    if tr.borders {
                        let x_start = m_left + tr.x_offset;
                        let x_end = tr
                            .cells
                            .last()
                            .map(|c| m_left + tr.x_offset + c.x + c.w)
                            .unwrap_or(x_start);
                        if tr.top_border {
                            draw_pdf_line(&current_layer, x_start, y_top_pdf, x_end, y_top_pdf, 0.5);
                        }
                        if tr.bottom_border {
                            draw_pdf_line(&current_layer, x_start, y_bot_pdf, x_end, y_bot_pdf, 0.5);
                        }
                        if tr.double_bottom {
                            draw_pdf_line(
                                &current_layer,
                                x_start,
                                y_bot_pdf + 1.8,
                                x_end,
                                y_bot_pdf + 1.8,
                                0.5,
                            );
                        }
                        if !tr.horizontal_only {
                            for cell in &tr.cells {
                                let vx = m_left + tr.x_offset + cell.x;
                                draw_pdf_line(&current_layer, vx, y_top_pdf, vx, y_bot_pdf, 0.5);
                            }
                            draw_pdf_line(&current_layer, x_end, y_top_pdf, x_end, y_bot_pdf, 0.5);
                        }
                    }
                    for cell in &tr.cells {
                        let cx0 = m_left + tr.x_offset + cell.x;
                        let cx1 = cx0 + cell.w;
                        if cell.top_rule {
                            draw_pdf_line(&current_layer, cx0, y_top_pdf, cx1, y_top_pdf, 0.5);
                        }
                        if cell.bottom_rule {
                            draw_pdf_line(&current_layer, cx0, y_bot_pdf, cx1, y_bot_pdf, 0.5);
                        }
                    }
                }
            }
        }

        if !page.column_rules.is_empty() {
            current_layer.set_outline_color(Color::Rgb(Rgb::new(0.55, 0.55, 0.58, None)));
            for span in &page.column_rules {
                let n = span.columns.max(2) as usize;
                let gap = span.col_gap;
                let col_w = ((pw - m_left - m_right) - gap * (n as f32 - 1.0)) / n as f32;
                let y_top_pdf = ph - (m_top + span.y_top);
                let y_bot_pdf = ph - (m_top + span.y_bottom);
                for k in 1..n {
                    let rx = m_left + k as f32 * (col_w + gap) - gap * 0.5;
                    draw_pdf_line(&current_layer, rx, y_top_pdf, rx, y_bot_pdf, 0.5);
                }
            }
            current_layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
        }
        let margin_font = if theme::URW_FACES
            [preview.base_font.min(theme::URW_FACES.len() - 1)]
        .is_ttf
        {
            preview.base_font
        } else {
            theme::DEFAULT_FONT
        };

        // Footnote separator rule and footnote lines (delicate 0.4pt hairline).
        if let Some((rule_y, x0, x1)) = page.footnote_rule {
            let ry_pdf = ph - rule_y;
            draw_pdf_line(
                &current_layer,
                m_left + x0,
                ry_pdf,
                m_left + x1,
                ry_pdf,
                0.4,
            );
        }
        if !page.footnote_lines.is_empty() {
            let fn_picked = theme::urw_pick(margin_font, Style::default());
            for fl in &page.footnote_lines {
                let baseline_y = ph - (fl.y_from_top + fl.pt * 0.85);
                if let Some(prefix) = &fl.prefix {
                    draw_pdf_text_resolved(
                        &doc,
                        &current_layer,
                        &mut fonts,
                        fn_picked,
                        prefix,
                        fl.pt,
                        m_left,
                        baseline_y,
                        0.0,
                    )?;
                }
                if !fl.runs.is_empty() {
                    let mut fn_prev = preview.clone();
                    fn_prev.size = fl.pt;
                    draw_simple_runs(
                        &doc,
                        &current_layer,
                        &mut fonts,
                        &fn_prev,
                        &fl.runs,
                        m_left + fl.x_offset,
                        baseline_y,
                    )?;
                }
            }
        }

        // Headers, footers, and configurable page numbers.
        for mt in &page.margin_texts {
            let mt_style = Style {
                italic: mt.italic,
                ..Style::default()
            };
            let picked = theme::urw_pick(margin_font, mt_style);
            let text_w = theme::ttf_text_width(picked, &mt.text, mt.size)
                .unwrap_or_else(|| mt.text.chars().count() as f32 * mt.size * 0.5);
            let mx = match mt.align {
                Align::Left | Align::Full => m_left,
                Align::Center => ((pw - text_w) * 0.5).max(m_left),
                Align::Right => (pw - m_right - text_w).max(m_left),
            };
            let my = ph - (mt.y_from_top + mt.size * 0.85);
            if mt.dimmed {
                current_layer.set_fill_color(Color::Rgb(Rgb::new(0.45, 0.45, 0.48, None)));
            }
            draw_pdf_text_resolved(
                &doc,
                &current_layer,
                &mut fonts,
                picked,
                &mt.text,
                mt.size,
                mx,
                my,
                0.0,
            )?;
            if mt.dimmed {
                current_layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
            }
        }
    }

    doc.save_to_bytes()
        .map_err(|e| format!("Failed to generate PDF: {:?}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Doc;

    #[test]
    fn test_export_pdf_basic() {
        let doc = Doc::welcome();
        let preview = crate::preview::build_for_test(&doc);
        let pdf_bytes = export_pdf(&preview).expect("export should succeed");
        assert!(!pdf_bytes.is_empty());
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        let pdf_str = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf_str.contains("%%EOF"));
    }

    #[test]
    fn test_export_pdf_formatted_multipage() {
        let markup = "Page 1 Heading in Default 12pt Times\n\\BBold\\b and \\IItalic\\i and \\UUnderline\\u\n\\F{Helvetica}\\#18Helvetica 18pt Title\\#\\F{}\n\\F{Courier}\\#10Fixed width Courier 10pt\\#\\F{}\n\\PThis is Page 2 content.\n";
        let doc = Doc::from_markup("TEST_PDF", markup);
        let preview = crate::preview::build_for_test(&doc);
        assert_eq!(preview.pages.len(), 2);

        let pdf_bytes = export_pdf(&preview).expect("export should succeed");
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        let pdf_str = String::from_utf8_lossy(&pdf_bytes);
        assert!(pdf_str.contains("%%EOF"));

        // Validate PDF structure and page count using lopdf
        let doc_parsed = lopdf::Document::load_mem(&pdf_bytes).expect("valid PDF");
        assert_eq!(doc_parsed.get_pages().len(), 2);
    }

    #[test]
    fn test_export_pdf_custom_page_setup() {
        let mut doc = Doc::welcome();
        doc.paper_size = crate::model::PaperSize::A4;
        doc.landscape = true;
        doc.margins.left = 0.5;
        doc.margins.right = 0.5;
        let preview = crate::preview::build_for_test(&doc);
        assert!(preview.paper_w > preview.paper_h);
        let pdf_bytes = export_pdf(&preview).expect("export should succeed");
        let parsed = lopdf::Document::load_mem(&pdf_bytes).expect("valid PDF");
        assert!(!parsed.get_pages().is_empty());
    }

    #[test]
    fn test_export_pdf_selected_pages_keep_numbering() {
        let markup = "First page\n\\PSecond page\n\\PThird page\n";
        let doc = Doc::from_markup("SELECT", markup);
        let preview = crate::preview::build_for_test(&doc);
        assert_eq!(preview.pages.len(), 3);

        let pdf_bytes =
            export_pdf_selection(&preview, Some(&[1])).expect("export should succeed");
        let parsed = lopdf::Document::load_mem(&pdf_bytes).expect("valid PDF");
        assert_eq!(parsed.get_pages().len(), 1);
        let text = String::from_utf8_lossy(&pdf_bytes);
        assert!(text.contains("%PDF-"));
    }

    fn extract_cid_text_page1(doc: &lopdf::Document) -> String {
        use std::collections::HashMap;
        let pages = doc.get_pages();
        let page_id = *pages.get(&1).expect("page 1");
        let (res_opt, res_ids) = doc.get_page_resources(page_id);
        let mut res_dicts: Vec<&lopdf::Dictionary> = Vec::new();
        if let Some(r) = res_opt {
            res_dicts.push(r);
        }
        for id in res_ids {
            if let Ok(r) = doc.get_dictionary(id) {
                res_dicts.push(r);
            }
        }
        let mut fonts: Vec<(Vec<u8>, &lopdf::Dictionary)> = Vec::new();
        for res in res_dicts {
            if let Ok(font_obj) = res.get(b"Font") {
                let font_dict = match font_obj {
                    lopdf::Object::Dictionary(d) => Some(d),
                    lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
                    _ => None,
                };
                if let Some(fd) = font_dict {
                    for (name, val) in fd.iter() {
                        let d = match val {
                            lopdf::Object::Dictionary(d) => Some(d),
                            lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
                            _ => None,
                        };
                        if let Some(d) = d {
                            fonts.push((name.clone(), d));
                        }
                    }
                }
            }
        }
        let mut cmaps: HashMap<Vec<u8>, HashMap<u16, char>> = HashMap::new();
        for (name, dict) in fonts {
            let Ok(to_uni_ref) = dict.get(b"ToUnicode").and_then(|o| o.as_reference()) else {
                continue;
            };
            let Ok(stream) = doc.get_object(to_uni_ref).and_then(|o| o.as_stream()) else {
                continue;
            };
            let bytes = stream
                .decompressed_content()
                .unwrap_or_else(|_| stream.content.clone());
            let text = String::from_utf8_lossy(&bytes);
            let mut map = HashMap::new();
            for line in text.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix('<') {
                    if let Some((gid_hex, tail)) = rest.split_once("> <") {
                        if let Some(uni_hex) = tail.strip_suffix('>') {
                            if let (Ok(gid), Ok(uni)) = (
                                u16::from_str_radix(gid_hex, 16),
                                u32::from_str_radix(uni_hex, 16),
                            ) {
                                if let Some(ch) = char::from_u32(uni) {
                                    map.insert(gid, ch);
                                }
                            }
                        }
                    }
                }
            }
            cmaps.insert(name, map);
        }
        let content_bytes = doc.get_page_content(page_id).expect("page content");
        let content = lopdf::content::Content::decode(&content_bytes).expect("decode content");
        let mut out = String::new();
        let mut active_font: Option<Vec<u8>> = None;
        let mut actual_stack: Vec<bool> = Vec::new();
        for op in &content.operations {
            match op.operator.as_str() {
                "BDC" => {
                    let mut pushed = false;
                    if let Some(lopdf::Object::Dictionary(dict)) = op.operands.get(1) {
                        if let Ok(lopdf::Object::String(bytes, _)) = dict.get(b"ActualText") {
                            let body = if bytes.starts_with(&[0xFE, 0xFF]) {
                                &bytes[2..]
                            } else {
                                &bytes[..]
                            };
                            let units: Vec<u16> = body
                                .chunks_exact(2)
                                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                                .collect();
                            out.push_str(&String::from_utf16_lossy(&units));
                            pushed = true;
                        }
                    }
                    actual_stack.push(pushed);
                }
                "EMC" => {
                    actual_stack.pop();
                }
                "Tf" => {
                    if let Some(lopdf::Object::Name(n)) = op.operands.first() {
                        active_font = Some(n.clone());
                    }
                }
                "Tj" => {
                    if actual_stack.iter().any(|&v| v) {
                        continue;
                    }
                    if let (Some(fname), Some(lopdf::Object::String(bytes, _))) =
                        (&active_font, op.operands.first())
                    {
                        if let Some(map) = cmaps.get(fname) {
                            for pair in bytes.chunks_exact(2) {
                                let gid = ((pair[0] as u16) << 8) | pair[1] as u16;
                                if let Some(&ch) = map.get(&gid) {
                                    out.push(ch);
                                }
                            }
                        }
                    }
                }
                "ET" => {
                    if !actual_stack.iter().any(|&v| v) {
                        out.push('\n');
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn test_export_pdf_with_table() {
        let mut doc = Doc::from_plain("TABLE_PDF", "Quarterly Report\n");
        doc.cursor = crate::model::Pos::new(0, 16);
        doc.insert_table(3, 2, true, true);
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        doc.insert_text("Item", bold);
        doc.table_next_cell_or_add_row();
        doc.insert_text("Qty", bold);
        doc.table_next_cell_or_add_row();
        doc.insert_text("Amount", bold);
        doc.table_next_cell_or_add_row();
        doc.insert_text("Paper", Style::default());
        doc.table_next_cell_or_add_row();
        doc.insert_text("10", Style::default());
        doc.table_next_cell_or_add_row();
        doc.insert_text("$42.00", Style::default());

        let preview = crate::preview::build_for_test(&doc);
        let pdf_bytes = export_pdf(&preview).expect("table pdf export should succeed");
        let parsed = lopdf::Document::load_mem(&pdf_bytes).expect("valid PDF");
        assert_eq!(parsed.get_pages().len(), 1);
        let extracted = extract_cid_text_page1(&parsed);
        assert!(extracted.contains("Quarterly Report"), "got: {extracted:?}");
        assert!(extracted.contains("Paper"), "got: {extracted:?}");
        assert!(extracted.contains("$42.00"), "got: {extracted:?}");
    }

    #[test]
    fn test_export_pdf_embeds_urw_truetype_font() {
        let mut doc = Doc::from_plain("FONTS.WPD", "UPPERCASE lowercase\n");
        let pal_idx = theme::urw_index("Palatino-Roman").unwrap();
        doc.block = Some((
            crate::model::Pos::new(0, 10),
            crate::model::Pos::new(0, 19),
        ));
        doc.set_font_on_block(Some(pal_idx));
        doc.block = None;

        let preview = crate::preview::build_for_test(&doc);
        let pdf_bytes = export_pdf(&preview).expect("export should succeed");
        let parsed = lopdf::Document::load_mem(&pdf_bytes).expect("valid PDF");
        let has_font_file2 = parsed.objects.values().any(|obj| {
            obj.as_dict()
                .map(|d| d.has(b"FontFile2"))
                .unwrap_or(false)
        });
        assert!(has_font_file2, "PDF should embed TrueType FontFile2 streams");
        let text = String::from_utf8_lossy(&pdf_bytes);
        assert!(
            !text.contains("/BaseFont/Times-Roman"),
            "Should embed bundled URW TrueType font rather than unembedded /Times-Roman"
        );
        let extracted = extract_cid_text_page1(&parsed);
        assert!(extracted.contains("UPPERCASE"), "got: {extracted:?}");
        assert!(extracted.contains("lowercase"), "got: {extracted:?}");
    }

    #[test]
    fn test_export_pdf_all_urw_faces_embed_cleanly() {
        for (idx, face) in theme::URW_FACES.iter().enumerate() {
            let mut doc = Doc::from_plain("ALL_FACES.WPD", "ABC abc\n");
            doc.base_font = idx;
            let preview = crate::preview::build_for_test(&doc);
            let bytes = export_pdf(&preview)
                .unwrap_or_else(|e| panic!("face {} failed PDF export: {e}", face.ps_name));
            assert!(bytes.starts_with(b"%PDF-"), "{}", face.ps_name);
        }
    }

    fn pdf_font_metrics_page1(
        doc: &lopdf::Document,
    ) -> std::collections::HashMap<Vec<u8>, (std::collections::HashMap<u16, char>, std::collections::HashMap<u16, i64>)> {
        use std::collections::HashMap;
        let pages = doc.get_pages();
        let page_id = *pages.get(&1).expect("page 1");
        let (res_opt, res_ids) = doc.get_page_resources(page_id);
        let mut res_dicts: Vec<&lopdf::Dictionary> = Vec::new();
        if let Some(r) = res_opt {
            res_dicts.push(r);
        }
        for id in res_ids {
            if let Ok(r) = doc.get_dictionary(id) {
                res_dicts.push(r);
            }
        }
        let mut fonts = Vec::new();
        for res in res_dicts {
            if let Ok(font_obj) = res.get(b"Font") {
                let font_dict = match font_obj {
                    lopdf::Object::Dictionary(d) => Some(d),
                    lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
                    _ => None,
                };
                if let Some(fd) = font_dict {
                    for (name, val) in fd.iter() {
                        let d = match val {
                            lopdf::Object::Dictionary(d) => Some(d),
                            lopdf::Object::Reference(id) => doc.get_dictionary(*id).ok(),
                            _ => None,
                        };
                        if let Some(d) = d {
                            fonts.push((name.clone(), d));
                        }
                    }
                }
            }
        }
        let mut out = HashMap::new();
        for (name, dict) in fonts {
            let mut umap = HashMap::new();
            if let Ok(to_uni_ref) = dict.get(b"ToUnicode").and_then(|o| o.as_reference()) {
                if let Ok(stream) = doc.get_object(to_uni_ref).and_then(|o| o.as_stream()) {
                    let bytes = stream
                        .decompressed_content()
                        .unwrap_or_else(|_| stream.content.clone());
                    for line in String::from_utf8_lossy(&bytes).lines() {
                        let line = line.trim();
                        if let Some((gid_hex, tail)) = line.strip_prefix('<').and_then(|r| r.split_once("> <")) {
                            if let Some(uni_hex) = tail.strip_suffix('>') {
                                if let (Ok(gid), Ok(uni)) = (u16::from_str_radix(gid_hex, 16), u32::from_str_radix(uni_hex, 16)) {
                                    if let Some(ch) = char::from_u32(uni) {
                                        umap.insert(gid, ch);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let resolve = |obj: &lopdf::Object| -> Option<lopdf::Object> {
                match obj {
                    lopdf::Object::Reference(id) => doc.get_object(*id).ok().cloned(),
                    other => Some(other.clone()),
                }
            };
            let mut widths = HashMap::new();
            if let Some(lopdf::Object::Array(desc)) = dict.get(b"DescendantFonts").ok().and_then(&resolve) {
                if let Some(lopdf::Object::Dictionary(cid_dict)) = desc.first().and_then(&resolve) {
                    if let Some(lopdf::Object::Array(w_arr)) = cid_dict.get(b"W").ok().and_then(&resolve) {
                        let mut idx = 0usize;
                        while idx < w_arr.len() {
                            if let Ok(start_gid) = w_arr[idx].as_i64() {
                                if let Some(next) = w_arr.get(idx + 1).and_then(&resolve) {
                                    match next {
                                        lopdf::Object::Array(arr) => {
                                            for (k, v) in arr.iter().enumerate() {
                                                let w = v.as_i64().or_else(|_| v.as_f32().map(|f| f.round() as i64));
                                                if let Ok(w) = w {
                                                    widths.insert((start_gid as usize + k) as u16, w);
                                                }
                                            }
                                            idx += 2;
                                            continue;
                                        }
                                        lopdf::Object::Integer(end_gid) => {
                                            if let Some(Ok(w)) = w_arr.get(idx + 2).map(|o| {
                                                o.as_i64().or_else(|_| o.as_f32().map(|f| f.round() as i64))
                                            }) {
                                                for gid in start_gid..=end_gid {
                                                    widths.insert(gid as u16, w);
                                                }
                                            }
                                            idx += 3;
                                            continue;
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            idx += 1;
                        }
                    }
                }
            }
            out.insert(name, (umap, widths));
        }
        out
    }

    #[test]
    fn test_export_pdf_justification_margins() {
        let markup = "\
\\J     This first paragraph starts with five leading spaces and contains \\Uunderlined justified words\\u and \\Bpar\\btial-word styling across multiple lines.\n\
\\J\\F{Courier}This second paragraph is rendered in Courier twelve point so every space is wider than Times Roman.\\F{}\n\
\\JThis third line mixes \\S{18}eighteen point text\\S{} and \\F{Helvetica}Helvetica runs\\F{} across multiple lines to reach the right margin cleanly.\n\
\\#TABLE cols=2 widths=50,50 borders=1 header=0 page_break=0\n\
\\#ROW\n\
\\JThis table cell uses full justification so its wrapped lines stretch evenly to the right column padding while the last line stays ragged.\n\
Left cell\n\
\\#ENDTABLE\n";
        let doc = Doc::from_markup("J_PDF.WPD", markup);
        let preview = crate::preview::build_for_test(&doc);
        let bytes = export_pdf(&preview).expect("pdf export");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let fmetrics = pdf_font_metrics_page1(&parsed);

        let page_id = *parsed.get_pages().get(&1).expect("page 1");
        let content = lopdf::content::Content::decode(&parsed.get_page_content(page_id).unwrap()).unwrap();

        let mut cur_font: Option<Vec<u8>> = None;
        let mut cur_pt = 12.0f32;
        let mut cur_x = 0.0f32;
        let mut cur_y = 0.0f32;
        let mut segments: Vec<(f32, f32, f32, String)> = Vec::new();

        for op in &content.operations {
            match op.operator.as_str() {
                "Tf" => {
                    if let (Some(lopdf::Object::Name(n)), Some(sz)) = (op.operands.first(), op.operands.get(1)) {
                        cur_font = Some(n.clone());
                        cur_pt = match sz {
                            lopdf::Object::Real(v) => *v,
                            lopdf::Object::Integer(v) => *v as f32,
                            _ => 12.0,
                        };
                    }
                }
                "Td" => {
                    if let (Some(ox), Some(oy)) = (op.operands.first(), op.operands.get(1)) {
                        cur_x = match ox {
                            lopdf::Object::Real(v) => *v,
                            lopdf::Object::Integer(v) => *v as f32,
                            _ => 0.0,
                        };
                        cur_y = match oy {
                            lopdf::Object::Real(v) => *v,
                            lopdf::Object::Integer(v) => *v as f32,
                            _ => 0.0,
                        };
                    }
                }
                "Tj" => {
                    if let (Some(fname), Some(lopdf::Object::String(b, _))) = (&cur_font, op.operands.first()) {
                        if let Some((umap, widths)) = fmetrics.get(fname) {
                            let mut s = String::new();
                            let mut w_1000 = 0i64;
                            for pair in b.chunks_exact(2) {
                                let gid = ((pair[0] as u16) << 8) | pair[1] as u16;
                                if let Some(&ch) = umap.get(&gid) {
                                    s.push(ch);
                                }
                                w_1000 += widths.get(&gid).copied().unwrap_or(0);
                            }
                            let end_x = cur_x + (w_1000 as f32 * cur_pt / 1000.0);
                            segments.push((cur_y, cur_x, end_x, s));
                        }
                    }
                }
                _ => {}
            }
        }

        // Group non-footer lines by y coordinate.
        let mut lines: Vec<(f32, Vec<(f32, f32, String)>)> = Vec::new();
        for (y, sx, ex, s) in segments {
            if y < 50.0 {
                continue;
            }
            if let Some((_, row)) = lines.iter_mut().find(|(ry, _)| (*ry - y).abs() < 0.5) {
                row.push((sx, ex, s));
            } else {
                lines.push((y, vec![(sx, ex, s)]));
            }
        }
        lines.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        for (_, row) in &mut lines {
            row.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for pair in row.windows(2) {
                assert!(
                    pair[0].1 <= pair[1].0 + 0.05,
                    "words overlapped: {:?} ends at {} before {:?} starts at {}",
                    pair[0].2,
                    pair[0].1,
                    pair[1].2,
                    pair[1].0
                );
            }
        }

        // Line 0 (with 5 leading spaces in Times Roman) starts one leading
        // indent inside the left margin and ends at the right margin.
        let leading_indent = preview.margin_left + 15.0;
        assert!(
            (lines[0].1[0].0 - leading_indent).abs() < 0.15,
            "leading indent altered: {} instead of {leading_indent}",
            lines[0].1[0].0
        );
        let right_margin = preview.paper_w - preview.margin_right;
        // Body justified lines: check Times Roman, Courier, and mixed-size lines all reach the right margin.
        let line0_end = lines[0].1.last().unwrap().1;
        assert!(
            (line0_end - right_margin).abs() < 0.15,
            "line 0 ended at {line0_end} instead of {right_margin}: {:?}",
            lines[0]
        );
        // Find Courier justified lines (words like "Courier" / "every").
        let courier_justified: Vec<_> = lines
            .iter()
            .filter(|(_, row)| row.len() > 2 && row.iter().any(|(_, _, t)| t == "Courier" || t == "every"))
            .collect();
        assert!(!courier_justified.is_empty());
        for (_, row) in courier_justified {
            let end_x = row.last().unwrap().1;
            assert!((end_x - right_margin).abs() < 0.15, "Courier line ended at {end_x} instead of {right_margin}");
        }
        // Check justified table cell wrapped line (column 0 inner right at half the text width minus padding).
        let cell_right_x = preview.margin_left + (right_margin - preview.margin_left) * 0.5 - 5.0;
        let cell_justified = lines
            .iter()
            .find(|(_, row)| row.iter().any(|(_, _, t)| t == "justification") && row.len() >= 3)
            .expect("justified cell line");
        let col0_words: Vec<_> = cell_justified.1.iter().filter(|(sx, _, _)| *sx < cell_right_x).collect();
        let col0_end = col0_words.last().unwrap().1;
        assert!(
            (col0_end - cell_right_x).abs() < 0.25,
            "justified table cell line ended at {col0_end} instead of {cell_right_x}"
        );
    }

    #[test]
    fn test_export_pdf_all_five_features() {
        let mut d = Doc::from_markup(
            "ALL5.WPD",
            "\\Y{Title}Quarterly Review\n\
             Item\\T12.50\\T\\E2\\e \\D2\\d \\Kold\\k \\MSmall Caps\\m\n",
        );
        d.header_a = crate::model::HeaderFooter {
            text: "Annual Report {page}/{pages}".into(),
            align: Align::Left,
            pages: crate::model::HeaderFooterPages::Every,
        };
        d.footer_a = crate::model::HeaderFooter {
            text: "Internal Draft".into(),
            align: Align::Right,
            pages: crate::model::HeaderFooterPages::Every,
        };
        d.page_numbering = crate::model::PageNumbering {
            position: crate::model::PageNumPos::BottomCenter,
            style: crate::model::PageNumStyle::LowerRoman,
            start_num: 1,
            suppress_first: false,
            format: "#".into(),
        };
        d.tab_stops = vec![
            crate::model::TabStop {
                pos_in: 3.0,
                kind: crate::model::TabKind::Decimal,
                leader: crate::model::TabLeader::Dots,
            },
            crate::model::TabStop {
                pos_in: 5.5,
                kind: crate::model::TabKind::Right,
                leader: crate::model::TabLeader::None,
            },
        ];
        d.cursor = crate::model::Pos::new(1, d.paras[1].chars.len());
        d.insert_footnote("Verified against ledger.".into());

        let preview = crate::preview::build_for_test(&d);
        let bytes = export_pdf(&preview).expect("pdf export all 5 features");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        assert_eq!(parsed.get_pages().len(), 1);
        let extracted = extract_cid_text_page1(&parsed);
        assert!(extracted.contains("Quarterly Review"), "missing title: {extracted:?}");
        assert!(extracted.contains("Annual Report i/1"), "missing header: {extracted:?}");
        assert!(extracted.contains("Internal Draft"), "missing footer: {extracted:?}");
        assert!(extracted.contains("Verified against ledger."), "missing footnote: {extracted:?}");
        let compact = extracted.replace('\n', "");
        assert!(compact.contains("SMALLCAPS") || extracted.contains("MALL"), "missing small caps uppercase: {extracted:?}");
        assert!(extracted.contains("S\nMALL") && extracted.contains("C\nAPS"), "expected split full/small caps runs: {extracted:?}");
        let has_font_file2 = parsed.objects.values().any(|obj| {
            obj.as_dict()
                .map(|dict| dict.has(b"FontFile2"))
                .unwrap_or(false)
        });
        assert!(has_font_file2, "expected embedded FontFile2 TrueType fonts");
    }

    #[test]
    fn test_export_pdf_emits_tracking_for_all_caps_and_small_caps() {
        let doc = Doc::from_markup(
            "TRACK.WPD",
            "DOCPERFECT \\MSmall Caps\\m and ordinary text.\n",
        );
        let preview = crate::preview::build_for_test(&doc);
        let bytes = export_pdf(&preview).expect("pdf export tracking");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let page_id = *parsed.get_pages().get(&1).expect("page 1");
        let content = lopdf::content::Content::decode(&parsed.get_page_content(page_id).unwrap()).unwrap();
        let has_nonzero_tc = content.operations.iter().any(|op| {
            op.operator == "Tc"
                && op.operands.first().map(|o| match o {
                    lopdf::Object::Real(v) => *v > 0.1,
                    lopdf::Object::Integer(v) => *v > 0,
                    _ => false,
                }).unwrap_or(false)
        });
        assert!(has_nonzero_tc, "expected PDF Tc character spacing op for tracked caps");
        let extracted = extract_cid_text_page1(&parsed);
        assert!(extracted.contains("DOCPERFECT"), "missing DOCPERFECT: {extracted:?}");
        assert!(extracted.contains("ordinary text."), "missing ordinary text: {extracted:?}");
    }

    #[test]
    fn test_export_pdf_unicode_fractions_and_symbols() {
        let mut doc = Doc::from_markup(
            "FRAC.WPD",
            "Recipe: ⅓ cup flour, ⅔ cup milk, ⅕ tsp salt, ⅙ butter, ⅛ nutmeg, ⅒ saffron ✓\n\
             \\F{Courier}Code: ⅓ + ⅔ = 1 ✓\\F{}\n",
        );
        doc.header_a = crate::model::HeaderFooter {
            text: "Batch ⅓".into(),
            align: Align::Left,
            pages: crate::model::HeaderFooterPages::Every,
        };
        let preview = crate::preview::build_for_test(&doc);
        let bytes = export_pdf(&preview).expect("pdf export fractions");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let extracted = extract_cid_text_page1(&parsed);
        let compact = extracted.replace('\n', "");
        for needle in ["⅓", "⅔", "⅕", "⅙", "⅛", "⅒", "✓", "Batch ⅓"] {
            assert!(
                compact.contains(needle),
                "missing {needle:?} in extracted PDF text: {extracted:?}"
            );
        }
        let page_id = *parsed.get_pages().get(&1).expect("page 1");
        let content =
            lopdf::content::Content::decode(&parsed.get_page_content(page_id).unwrap()).unwrap();
        for op in &content.operations {
            if op.operator == "Tj" {
                if let Some(lopdf::Object::String(b, _)) = op.operands.first() {
                    for pair in b.chunks_exact(2) {
                        let gid = ((pair[0] as u16) << 8) | pair[1] as u16;
                        assert_ne!(gid, 0, "found .notdef glyph ID 0 in Tj operator");
                    }
                }
            }
        }
    }

    #[test]
    fn test_export_pdf_fractions_use_only_primary_urw_font() {
        let doc = Doc::from_plain("ONLY_URW.WPD", "1½ cups, ⅓ cup sake, ¾ cup ketchup\n");
        let preview = crate::preview::build_for_test(&doc);
        let bytes = export_pdf(&preview).expect("pdf export fractions only URW");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let extracted = extract_cid_text_page1(&parsed);
        let compact = extracted.replace('\n', "");
        assert!(
            compact.contains("1½ cups, ⅓ cup sake, ¾ cup ketchup"),
            "unexpected extracted text: {extracted:?}"
        );
        let font_file2_count = parsed
            .objects
            .values()
            .filter(|obj| obj.as_dict().map(|d| d.has(b"FontFile2")).unwrap_or(false))
            .count();
        assert_eq!(
            font_file2_count, 1,
            "expected only 1 embedded FontFile2 (NimbusRoman-Regular), found {font_file2_count}"
        );
    }

    #[test]
    fn test_export_pdf_columns_outline_and_toc() {
        let mut d = Doc::from_plain(
            "NEW.ODT",
            "Introduction\nBody of the introduction.\nDetails\nBody of details.\n",
        );
        d.paras[0].style_name = Some("Heading 1".into());
        d.paras[2].style_name = Some("Heading 2".into());
        let headings = d.toc_headings();
        d.ensure_toc_tab_stop();
        let (entries, heading_idx) = d.insert_toc_block("Contents", &headings, 0);
        d.set_toc_page(entries[0], 1);
        d.set_toc_page(entries[1], 1);
        d.paras[heading_idx[0]].outline = 1;
        d.paras[heading_idx[1]].outline = 2;
        d.columns = 2;
        d.column_rule = true;
        let preview = crate::preview::build_for_test(&d);
        let bytes = export_pdf(&preview).expect("pdf export columns/toc");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let extracted = extract_cid_text_page1(&parsed);
        let compact = extracted.replace('\n', "");
        assert!(compact.contains("Contents"), "missing TOC title: {extracted:?}");
        assert!(compact.contains("Introduction"), "missing TOC heading: {extracted:?}");
        assert!(compact.contains("1. Introduction"), "missing outline prefix: {extracted:?}");
        assert!(compact.contains("a. Details"), "missing nested outline prefix: {extracted:?}");
        assert!(compact.contains("Body of details."), "missing body text: {extracted:?}");
    }

    #[test]
    fn test_export_pdf_embeds_zapf_dingbats_symbol_font() {
        let mut d = Doc::new("DING.ODT");
        d.insert_text(
            "a",
            Style {
                font: Some(crate::theme::ZAPF_DINGBATS),
                ..Style::default()
            },
        );
        let preview = crate::preview::build_for_test(&d);
        let bytes = export_pdf(&preview).expect("pdf export dingbat");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let dump = format!("{:?}", parsed.objects);
        assert!(
            dump.contains("ZapfDingbats"),
            "PDF did not reference builtin ZapfDingbats font"
        );
    }

    #[test]
    fn test_export_pdf_sections_colors_endnotes_and_courier_slash_line() {
        let mut d = Doc::new("COMBO.ODT");
        d.base_font = crate::theme::urw_index("Courier").unwrap();
        d.insert_text(
            "Dbl ",
            Style {
                double_underline: true,
                color: crate::model::PrintColor::Navy,
                ..Style::default()
            },
        );
        d.insert_text(
            "Redline ",
            Style {
                redline: true,
                ..Style::default()
            },
        );
        d.insert_text("⅓ cup", Style::default());
        d.insert_endnote("Courier endnote.".into());
        d.endnote_opts.new_page = false;
        d.paras.push(crate::model::Para {
            chars: "Landscape page"
                .chars()
                .map(|c| crate::model::Ch { c, style: Style::default() })
                .collect(),
            section: Some(crate::model::SectionBreak {
                landscape: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        });

        let preview = crate::preview::build_for_test(&d);
        let bytes = export_pdf(&preview).expect("pdf export combo");
        let parsed = lopdf::Document::load_mem(&bytes).expect("valid PDF");
        let pages = parsed.get_pages();
        assert_eq!(pages.len(), 2, "expected portrait + landscape pages");
        let p1_dict = parsed.get_object(pages[&1]).unwrap().as_dict().unwrap();
        let p2_dict = parsed.get_object(pages[&2]).unwrap().as_dict().unwrap();
        let mb1 = p1_dict.get(b"MediaBox").unwrap().as_array().unwrap();
        let mb2 = p2_dict.get(b"MediaBox").unwrap().as_array().unwrap();
        let w1 = mb1[2].as_float().or_else(|_| mb1[2].as_i64().map(|v| v as f32)).unwrap();
        let h1 = mb1[3].as_float().or_else(|_| mb1[3].as_i64().map(|v| v as f32)).unwrap();
        let w2 = mb2[2].as_float().or_else(|_| mb2[2].as_i64().map(|v| v as f32)).unwrap();
        let h2 = mb2[3].as_float().or_else(|_| mb2[3].as_i64().map(|v| v as f32)).unwrap();
        assert!(w1 < h1, "page 1 should be portrait ({w1}x{h1})");
        assert!(w2 > h2, "page 2 should be landscape ({w2}x{h2})");

        let extracted = extract_cid_text_page1(&parsed);
        assert!(extracted.contains('⅓'), "literal ⅓ missing from ActualText extraction: {extracted:?}");
        let raw_p1 = parsed.get_page_content(pages[&1]).expect("page 1 content");
        let content_p1 = lopdf::content::Content::decode(&raw_p1).expect("decode page 1");
        assert!(
            content_p1
                .operations
                .iter()
                .any(|op| op.operator == "rg" || op.operator == "RG"),
            "expected PDF color operator in page 1 content stream"
        );
        let font_file2_count = parsed
            .objects
            .values()
            .filter(|obj| {
                obj.as_stream()
                    .ok()
                    .and_then(|st| st.dict.get(b"Length1").ok())
                    .is_some()
            })
            .count();
        assert_eq!(
            font_file2_count, 2,
            "expected only Courier Regular + Bold (for Endnotes heading), no fallback font"
        );
        let dump = format!("{:?}", parsed.objects);
        assert!(!dump.contains("DejaVu"), "Courier fraction must not embed DejaVu fallback");
    }

    #[test]
    fn test_export_pdf_hrule_and_styled_table() {
        let mut d = Doc::new("STYLED.ODT");
        assert!(d.insert_horizontal_rule());
        d.insert_table(2, 2, true, true);
        d.table_set_border_style(true, true, true);
        d.table_toggle_header_shade();
        d.insert_text("Item", Style { bold: true, ..Style::default() });
        d.cursor = crate::model::Pos::cell(d.cursor.p, 0, 1, 0);
        d.insert_text("Amount", Style { bold: true, ..Style::default() });
        d.cursor = crate::model::Pos::cell(d.cursor.p, 1, 0, 0);
        d.table_toggle_row_shade();
        d.table_cycle_row_rules(3);
        d.insert_text("AI Consulting", Style { size: Some(20), ..Style::default() });
        d.cursor = crate::model::Pos::cell(d.cursor.p, 1, 1, 0);
        d.insert_text("$500.00", Style::default());

        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut preview = None;
        let _ = ctx.run(Default::default(), |ctx| {
            preview = Some(crate::preview::build(ctx, &d, "STYLED.ODT"));
        });
        let pdf_bytes = export_pdf(&preview.unwrap()).expect("styled pdf export");
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(pdf_bytes.len() > 2000);
    }
}
