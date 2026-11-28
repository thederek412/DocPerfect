//! PDF export for DocPerfect documents.

use crate::model::Align;
use crate::preview::Preview;
use crate::theme;
use printpdf::*;

pub fn export_pdf(preview: &Preview) -> Result<Vec<u8>, String> {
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

    let times_roman = doc
        .add_builtin_font(BuiltinFont::TimesRoman)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let times_bold = doc
        .add_builtin_font(BuiltinFont::TimesBold)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let times_italic = doc
        .add_builtin_font(BuiltinFont::TimesItalic)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let times_bold_italic = doc
        .add_builtin_font(BuiltinFont::TimesBoldItalic)
        .map_err(|e| format!("Font error: {:?}", e))?;

    let helvetica = doc
        .add_builtin_font(BuiltinFont::Helvetica)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let helvetica_bold = doc
        .add_builtin_font(BuiltinFont::HelveticaBold)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let helvetica_oblique = doc
        .add_builtin_font(BuiltinFont::HelveticaOblique)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let helvetica_bold_oblique = doc
        .add_builtin_font(BuiltinFont::HelveticaBoldOblique)
        .map_err(|e| format!("Font error: {:?}", e))?;

    let courier = doc
        .add_builtin_font(BuiltinFont::Courier)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let courier_bold = doc
        .add_builtin_font(BuiltinFont::CourierBold)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let courier_oblique = doc
        .add_builtin_font(BuiltinFont::CourierOblique)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let courier_bold_oblique = doc
        .add_builtin_font(BuiltinFont::CourierBoldOblique)
        .map_err(|e| format!("Font error: {:?}", e))?;

    let zapf_dingbats = doc
        .add_builtin_font(BuiltinFont::ZapfDingbats)
        .map_err(|e| format!("Font error: {:?}", e))?;
    let symbol = doc
        .add_builtin_font(BuiltinFont::Symbol)
        .map_err(|e| format!("Font error: {:?}", e))?;

    let usable = (preview.paper_w - preview.margin_left - preview.margin_right).max(preview.size * 6.0);
    let line_h = preview.line_height();

    for (p_idx, page) in preview.pages.iter().enumerate() {
        let (page_ref, layer_ref) = if p_idx == 0 {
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

        let mut y_from_top = preview.margin_top;

        for line in &page.lines {
            let align_offset = match line.align {
                Align::Left => 0.0,
                Align::Center => ((usable - line.indent - line.width) * 0.5).max(0.0),
                Align::Right => (usable - line.indent - line.width).max(0.0),
            };

            let mut x = preview.margin_left + line.indent + align_offset;
            let baseline_y = preview.paper_h - (y_from_top + preview.size * 0.85);

            for run in &line.runs {
                if run.text.is_empty() {
                    continue;
                }
                let font_idx = run
                    .style
                    .font
                    .unwrap_or(preview.base_font)
                    .min(theme::URW_FACES.len() - 1);
                let face = &theme::URW_FACES[font_idx];
                let bold = face.bold || run.style.bold;
                let italic = face.italic || run.style.italic;

                let font_ref = if face.family == "Courier" {
                    match (bold, italic) {
                        (false, false) => &courier,
                        (true, false) => &courier_bold,
                        (false, true) => &courier_oblique,
                        (true, true) => &courier_bold_oblique,
                    }
                } else if face.family.starts_with("Helvetica") || face.family == "AvantGarde" {
                    match (bold, italic) {
                        (false, false) => &helvetica,
                        (true, false) => &helvetica_bold,
                        (false, true) => &helvetica_oblique,
                        (true, true) => &helvetica_bold_oblique,
                    }
                } else if face.family == "ZapfDingbats" {
                    &zapf_dingbats
                } else if face.family == "Symbol" {
                    &symbol
                } else {
                    match (bold, italic) {
                        (false, false) => &times_roman,
                        (true, false) => &times_bold,
                        (false, true) => &times_italic,
                        (true, true) => &times_bold_italic,
                    }
                };

                let pt = run
                    .style
                    .size
                    .map(|s| (s as f32 / preview.base_size as f32) * preview.size)
                    .unwrap_or(preview.size);

                current_layer.use_text(&run.text, pt, Pt(x).into(), Pt(baseline_y).into(), font_ref);

                if run.style.underline {
                    let uy = baseline_y - 2.0;
                    let p1 = Point::new(Pt(x).into(), Pt(uy).into());
                    let p2 = Point::new(Pt(x + run.width).into(), Pt(uy).into());
                    let line_obj = Line {
                        points: vec![(p1, false), (p2, false)],
                        is_closed: false,
                    };
                    current_layer.set_outline_thickness(0.75);
                    current_layer.add_line(line_obj);
                }

                x += run.width;
            }

            y_from_top += line_h;
        }

        // Page number centered at bottom (30pt from bottom edge)
        let page_num_str = format!("{}", p_idx + 1);
        let num_w = page_num_str.len() as f32 * 5.5;
        let num_x = (preview.paper_w - num_w) * 0.5;
        let num_y = (preview.margin_bottom * 0.42).clamp(16.0, 30.0);
        current_layer.use_text(
            &page_num_str,
            10.0,
            Pt(num_x).into(),
            Pt(num_y).into(),
            &times_roman,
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
}
