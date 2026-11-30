//! PDF export for DocPerfect documents.

use crate::model::{Align, Style};
use crate::preview::{JustifyParts, PageItem, Preview, Run};
use crate::theme;
use printpdf::*;
use std::collections::HashMap;
use std::io::Cursor;

struct PdfFonts {
    embedded: HashMap<usize, IndirectFontRef>,
    symbol: Option<IndirectFontRef>,
    zapf_dingbats: Option<IndirectFontRef>,
}

impl PdfFonts {
    fn new() -> Self {
        Self {
            embedded: HashMap::new(),
            symbol: None,
            zapf_dingbats: None,
        }
    }

    fn pick(
        &mut self,
        doc: &PdfDocumentReference,
        style: Style,
        base_font: usize,
    ) -> Result<IndirectFontRef, String> {
        let idx = theme::urw_pick(style.font.unwrap_or(base_font), style);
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
        let font_ref = fonts.pick(doc, run.style, preview.base_font)?;
        let pt = run
            .style
            .size
            .map(|s| (s as f32 / preview.base_size as f32) * preview.size)
            .unwrap_or(preview.size);
        layer.use_text(&run.text, pt, Pt(x).into(), Pt(baseline_y).into(), &font_ref);
        if run.style.underline {
            let uy = baseline_y - 2.0;
            draw_pdf_line(layer, x, uy, x + run.width, uy, 0.75);
        }
        x += run.width;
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
    let mut x = start_x;
    for run in &parts.leading {
        if run.style.underline && run.width > 0.0 {
            draw_pdf_line(layer, x, uy, x + run.width, uy, 0.75);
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
                if run.style.underline && share > 0.0 {
                    draw_pdf_line(layer, gx, uy, gx + share, uy, 0.75);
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

    let (doc, first_page, first_layer) = PdfDocument::new(
        title,
        Pt(preview.paper_w).into(),
        Pt(preview.paper_h).into(),
        "Layer 1",
    );

    let mut fonts = PdfFonts::new();

    let usable = (preview.paper_w - preview.margin_left - preview.margin_right).max(preview.size * 6.0);
    let line_h = preview.line_height();

    for (out_idx, &p_idx) in indices.iter().enumerate() {
        let page = &preview.pages[p_idx];
        let (page_ref, layer_ref) = if out_idx == 0 {
            (first_page, first_layer)
        } else {
            doc.add_page(
                Pt(preview.paper_w).into(),
                Pt(preview.paper_h).into(),
                format!("Page {}", p_idx + 1),
            )
        };

        let current_layer = doc.get_page(page_ref).get_layer(layer_ref);
        current_layer.set_outline_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));
        current_layer.set_fill_color(Color::Rgb(Rgb::new(0.12, 0.12, 0.15, None)));

        for item in &page.items {
            match item {
                PageItem::Text { y, line } => {
                    let y_from_top = preview.margin_top + *y;
                    let align_offset = match line.align {
                        Align::Left | Align::Full => 0.0,
                        Align::Center => ((usable - line.indent - line.width) * 0.5).max(0.0),
                        Align::Right => (usable - line.indent - line.width).max(0.0),
                    };

                    let x = preview.margin_left + line.indent + align_offset;
                    let baseline_y = preview.paper_h - (y_from_top + preview.size * 0.85);
                    if line.justify {
                        if let Some(parts) = line.justify_parts.as_ref().filter(|p| !p.gaps.is_empty()) {
                            let target_w = (usable - line.indent).max(0.0);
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
                PageItem::TableRow(tr) => {
                    let row_top = preview.margin_top + tr.y_top;
                    let row_bot = row_top + tr.height;
                    for cell in &tr.cells {
                        let inner_w = (cell.w - 2.0 * tr.pad_x).max(0.0);
                        for (li, cl) in cell.lines.iter().enumerate() {
                            if cl.runs.is_empty() {
                                continue;
                            }
                            let line_top = row_top + tr.pad_y + li as f32 * line_h;
                            let baseline_y = preview.paper_h - (line_top + preview.size * 0.85);
                            let align_off = match cell.align {
                                Align::Left | Align::Full => 0.0,
                                Align::Center => ((inner_w - cl.width) * 0.5).max(0.0),
                                Align::Right => (inner_w - cl.width).max(0.0),
                            };
                            let cx = preview.margin_left + cell.x + tr.pad_x + align_off;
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
                    }
                    if tr.borders {
                        let y_top_pdf = preview.paper_h - row_top;
                        let y_bot_pdf = preview.paper_h - row_bot;
                        let x_start = preview.margin_left;
                        let x_end = tr
                            .cells
                            .last()
                            .map(|c| preview.margin_left + c.x + c.w)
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
                        for cell in &tr.cells {
                            let vx = preview.margin_left + cell.x;
                            draw_pdf_line(&current_layer, vx, y_top_pdf, vx, y_bot_pdf, 0.5);
                        }
                        draw_pdf_line(&current_layer, x_end, y_top_pdf, x_end, y_bot_pdf, 0.5);
                    }
                }
            }
        }

        // Page number centered at bottom (30pt from bottom edge)
        let page_num_str = format!("{}", p_idx + 1);
        let num_w = page_num_str.len() as f32 * 5.5;
        let num_x = (preview.paper_w - num_w) * 0.5;
        let num_y = (preview.margin_bottom * 0.42).clamp(16.0, 30.0);
        let footer_font = if theme::URW_FACES
            [preview.base_font.min(theme::URW_FACES.len() - 1)]
        .is_ttf
        {
            preview.base_font
        } else {
            theme::DEFAULT_FONT
        };
        let footer_ref = fonts.pick(&doc, Style::default(), footer_font)?;
        current_layer.use_text(
            &page_num_str,
            10.0,
            Pt(num_x).into(),
            Pt(num_y).into(),
            &footer_ref,
        );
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
        for op in &content.operations {
            match op.operator.as_str() {
                "Tf" => {
                    if let Some(lopdf::Object::Name(n)) = op.operands.first() {
                        active_font = Some(n.clone());
                    }
                }
                "Tj" => {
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
                "ET" => out.push('\n'),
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

        // Line 0 (with 5 leading spaces in Times Roman): starts at 72 + 15 = 87pt and ends at 540pt.
        assert!((lines[0].1[0].0 - 87.0).abs() < 0.15, "leading indent altered: {}", lines[0].1[0].0);
        let right_margin = preview.paper_w - preview.margin_right;
        // Body justified lines: check Times Roman, Courier, and mixed-size lines all reach 540pt.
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
        // Check justified table cell wrapped line (column 0 inner right = 72 + 234 - 5 = 301pt).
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
}
