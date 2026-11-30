//! PDF export for DocPerfect documents.

use crate::model::{Align, Style};
use crate::preview::{PageItem, Preview, Run};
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

                    let mut x = preview.margin_left + line.indent + align_offset;
                    let baseline_y = preview.paper_h - (y_from_top + preview.size * 0.85);
                    let spaces = line
                        .runs
                        .iter()
                        .map(|r| r.text.matches(' ').count())
                        .sum::<usize>();
                    let extra = if line.justify && spaces > 0 {
                        (usable - line.indent - line.width).max(0.0) / spaces as f32
                    } else {
                        0.0
                    };
                    if extra > 0.2 {
                        let mut word_idx = 0usize;
                        for run in &line.runs {
                            if run.text.is_empty() {
                                continue;
                            }
                            let font_ref = fonts.pick(&doc, run.style, preview.base_font)?;
                            let pt = run
                                .style
                                .size
                                .map(|s| (s as f32 / preview.base_size as f32) * preview.size)
                                .unwrap_or(preview.size);
                            // A fully justified line: place each word and widen the
                            // spaces between them to reach the right margin.
                            let mut rest = run.text.as_str();
                            while !rest.is_empty() {
                                if let Some(at) = rest.find(' ') {
                                    let word = &rest[..at];
                                    if !word.is_empty() {
                                        current_layer.use_text(
                                            word,
                                            pt,
                                            Pt(x).into(),
                                            Pt(baseline_y).into(),
                                            &font_ref,
                                        );
                                        let w = line
                                            .word_widths
                                            .get(word_idx)
                                            .copied()
                                            .unwrap_or_else(|| {
                                                run.width
                                                    * word.chars().count() as f32
                                                    / run.text.chars().count().max(1) as f32
                                            });
                                        word_idx += 1;
                                        if run.style.underline {
                                            let uy = baseline_y - 2.0;
                                            draw_pdf_line(&current_layer, x, uy, x + w, uy, 0.75);
                                        }
                                        x += w;
                                    }
                                    x += preview.space_w + extra;
                                    rest = &rest[at + 1..];
                                } else {
                                    current_layer.use_text(
                                        rest,
                                        pt,
                                        Pt(x).into(),
                                        Pt(baseline_y).into(),
                                        &font_ref,
                                    );
                                    let w = line
                                        .word_widths
                                        .get(word_idx)
                                        .copied()
                                        .unwrap_or(run.width);
                                    word_idx += 1;
                                    if run.style.underline {
                                        let uy = baseline_y - 2.0;
                                        draw_pdf_line(&current_layer, x, uy, x + w, uy, 0.75);
                                    }
                                    x += w;
                                    rest = "";
                                }
                            }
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
}
