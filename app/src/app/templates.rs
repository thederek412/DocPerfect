use super::*;

pub(super) struct TemplateEntry {
    pub(super) name: String,
    pub(super) subtitle: String,
    pub(super) path: Option<PathBuf>,
    pub(super) builtin: Option<usize>,
}

const BUILTINS: [(&str, &str); 4] = [
    ("Invoice", "Clean itemized invoice with shaded header & totals rule"),
    ("Business Letter", "Formal letterhead, date, address block, and signature"),
    ("Memo", "Internal memorandum with To/From/Date/Subject rules"),
    ("Report", "Structured report with headings, summary table, and footer"),
];

pub(super) fn templates_dir(cfg_dir: &Path) -> PathBuf {
    cfg_dir.join("templates")
}

pub(super) fn list_templates(cfg_dir: &Path) -> Vec<TemplateEntry> {
    let mut out: Vec<TemplateEntry> = BUILTINS
        .iter()
        .enumerate()
        .map(|(i, &(name, subtitle))| TemplateEntry {
            name: name.to_string(),
            subtitle: subtitle.to_string(),
            path: None,
            builtin: Some(i),
        })
        .collect();

    let dir = templates_dir(cfg_dir);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut user: Vec<TemplateEntry> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file() {
                    return None;
                }
                let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                if ext != "odt" && ext != "wpd" {
                    return None;
                }
                let stem = p.file_stem()?.to_str()?.to_string();
                Some(TemplateEntry {
                    name: stem,
                    subtitle: format!("Saved template (.{})", ext),
                    path: Some(p),
                    builtin: None,
                })
            })
            .collect();
        user.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out.extend(user);
    }
    out
}

pub(super) fn save_doc_as_template(
    cfg_dir: &Path,
    raw_name: &str,
    doc: &Doc,
) -> Result<PathBuf, String> {
    let clean: String = raw_name
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return Err("Template name cannot be empty".to_string());
    }
    let dir = templates_dir(cfg_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create templates folder: {e}"))?;
    let path = dir.join(format!("{clean}.odt"));
    let bytes = crate::odf::export_odt(doc)?;
    std::fs::write(&path, bytes).map_err(|e| format!("Could not save template: {e}"))?;
    Ok(path)
}

pub(super) fn load_template(
    entry: &TemplateEntry,
    fallback_font: usize,
    smart_punct: bool,
) -> Result<Doc, String> {
    let mut doc = if let Some(idx) = entry.builtin {
        match idx {
            0 => build_invoice_template(fallback_font),
            1 => build_letter_template(fallback_font),
            2 => build_memo_template(fallback_font),
            _ => build_report_template(fallback_font),
        }
    } else if let Some(path) = &entry.path {
        let mut d = Doc::open(path).map_err(|e| e.to_string())?;
        d.path = None;
        d.name = format!("{}.ODT", entry.name.to_ascii_uppercase());
        d.dirty = false;
        d
    } else {
        return Err("Template source missing".to_string());
    };
    doc.smart_punctuation = smart_punct;
    doc.cursor = Pos::default();
    doc.scroll = 0;
    doc.dirty = false;
    Ok(doc)
}

fn styled_chars(text: &str, style: Style) -> Vec<Ch> {
    text.chars().map(|c| Ch { c, style }).collect()
}

fn push_para(doc: &mut Doc, text: &str, style: Style, align: Align, space_after: u8) {
    doc.paras.push(model::Para {
        chars: styled_chars(text, style),
        align,
        space_after,
        ..Default::default()
    });
}

fn push_hrule(doc: &mut Doc) {
    doc.paras.push(model::Para {
        hrule: true,
        ..Default::default()
    });
}

fn make_cell(text: &str, style: Style, align: Align) -> model::TableCell {
    model::TableCell {
        chars: styled_chars(text, style),
        align,
        ..Default::default()
    }
}

fn build_invoice_template(fallback_font: usize) -> Doc {
    let mut d = Doc::new("INVOICE.ODT");
    d.base_font = theme::urw_index("Helvetica").unwrap_or(fallback_font);
    d.base_size = 11;
    d.margins = model::Margins {
        top: 0.75,
        bottom: 0.75,
        left: 0.75,
        right: 0.75,
    };
    d.paras.clear();
    let base = Style::default();
    let bold = Style { bold: true, ..base };
    let title = Style { bold: true, size: Some(20), ..base };
    let muted = Style { color: model::PrintColor::Gray, size: Some(10), ..base };

    push_para(&mut d, "INVOICE", title, Align::Left, 1);
    push_para(&mut d, "Your Company Name  |  hello@example.com  |  (555) 010-2000", muted, Align::Left, 2);
    push_hrule(&mut d);

    let mut meta = model::Table::new(2, 2, false, false);
    meta.col_widths = vec![140, 100];
    meta.rows[0][0] = make_cell("Bill To:\nClient Name\n123 Main Street, Suite 100\nCity, ST 12345", base, Align::Left);
    meta.rows[0][1] = make_cell("Invoice #: INV-2026-001\nDate: January 15, 2026\nDue: February 14, 2026", base, Align::Right);
    meta.rows[1][0] = make_cell("", base, Align::Left);
    meta.rows[1][1] = make_cell("", base, Align::Right);
    d.paras.push(model::Para { table: Some(meta), ..Default::default() });

    let mut items = model::Table::new(4, 4, true, true);
    items.horizontal_only = true;
    items.header_shade = true;
    items.col_widths = vec![200, 55, 75, 75];
    items.rows[0] = vec![
        make_cell("Description", bold, Align::Left),
        make_cell("Qty", bold, Align::Right),
        make_cell("Rate", bold, Align::Right),
        make_cell("Amount", bold, Align::Right),
    ];
    items.rows[1] = vec![
        make_cell("AI Consulting", base, Align::Left),
        make_cell("1", base, Align::Right),
        make_cell("$500.00", base, Align::Right),
        make_cell("$500.00", base, Align::Right),
    ];
    items.rows[2] = vec![
        make_cell("Subtotal", base, Align::Left),
        make_cell("", base, Align::Right),
        make_cell("", base, Align::Right),
        make_cell("$500.00", base, Align::Right),
    ];
    for c in &mut items.rows[2] {
        c.top_rule = true;
    }
    items.rows[3] = vec![
        make_cell("Total Due", bold, Align::Left),
        make_cell("", bold, Align::Right),
        make_cell("", bold, Align::Right),
        make_cell("$500.00", bold, Align::Right),
    ];
    for c in &mut items.rows[3] {
        c.shade = true;
        c.top_rule = true;
        c.bottom_rule = true;
    }
    d.paras.push(model::Para { table: Some(items), ..Default::default() });
    push_para(&mut d, "", base, Align::Left, 1);
    push_hrule(&mut d);
    push_para(&mut d, "Thank you for your business. Please remit payment within 30 days.", muted, Align::Center, 0);
    d.footer_a = model::HeaderFooter {
        text: "Invoice INV-2026-001".to_string(),
        align: Align::Left,
        pages: model::HeaderFooterPages::Every,
    };
    d
}

fn build_letter_template(fallback_font: usize) -> Doc {
    let mut d = Doc::new("LETTER.ODT");
    d.base_font = theme::urw_index("Times").unwrap_or(fallback_font);
    d.base_size = 12;
    d.paras.clear();
    let base = Style::default();
    let bold = Style { bold: true, ..base };
    let head = Style { bold: true, size: Some(16), ..base };
    let muted = Style { color: model::PrintColor::Gray, size: Some(10), ..base };

    push_para(&mut d, "Your Name", head, Align::Left, 0);
    push_para(&mut d, "123 Your Street  |  City, ST 12345  |  you@example.com", muted, Align::Left, 1);
    push_hrule(&mut d);
    push_para(&mut d, &date_long(), base, Align::Left, 4);
    push_para(&mut d, "Recipient Name", base, Align::Left, 0);
    push_para(&mut d, "Title, Organization", base, Align::Left, 0);
    push_para(&mut d, "456 Street Address", base, Align::Left, 0);
    push_para(&mut d, "City, ST 67890", base, Align::Left, 4);
    push_para(&mut d, "Dear Recipient Name,", base, Align::Left, 3);
    push_para(&mut d, "Write the opening paragraph of your letter here, stating your purpose clearly and directly.", base, Align::Left, 2);
    push_para(&mut d, "Add supporting details, dates, or next steps in a second paragraph.", base, Align::Left, 2);
    push_para(&mut d, "Thank you for your time and consideration.", base, Align::Left, 4);
    push_para(&mut d, "Sincerely,", base, Align::Left, 6);
    push_para(&mut d, "Your Name", bold, Align::Left, 0);
    push_para(&mut d, "Your Title", muted, Align::Left, 0);
    d
}

fn build_memo_template(fallback_font: usize) -> Doc {
    let mut d = Doc::new("MEMO.ODT");
    d.base_font = theme::urw_index("Helvetica").unwrap_or(fallback_font);
    d.base_size = 11;
    d.paras.clear();
    let base = Style::default();
    let bold = Style { bold: true, ..base };
    let title = Style { bold: true, size: Some(18), ..base };

    push_para(&mut d, "MEMORANDUM", title, Align::Left, 1);
    push_hrule(&mut d);
    let mut hdr = model::Table::new(2, 4, false, false);
    hdr.col_widths = vec![70, 220];
    let fields = [
        ("TO:", "Recipient Name or Team"),
        ("FROM:", "Your Name"),
        ("DATE:", &date_long()),
        ("SUBJECT:", "Brief Subject Line"),
    ];
    for (r, (k, v)) in fields.iter().enumerate() {
        hdr.rows[r][0] = make_cell(k, bold, Align::Left);
        hdr.rows[r][1] = make_cell(v, base, Align::Left);
    }
    d.paras.push(model::Para { table: Some(hdr), ..Default::default() });
    push_hrule(&mut d);
    push_para(&mut d, "Summary", bold, Align::Left, 1);
    push_para(&mut d, "State the key update, decision, or action item in one or two concise sentences.", base, Align::Left, 3);
    push_para(&mut d, "Details", bold, Align::Left, 1);
    push_para(&mut d, "Provide supporting background, timeline, and owners here.", base, Align::Left, 0);
    d
}

fn build_report_template(fallback_font: usize) -> Doc {
    let mut d = Doc::new("REPORT.ODT");
    d.base_font = theme::urw_index("Times").unwrap_or(fallback_font);
    d.base_size = 12;
    d.paras.clear();
    let base = Style::default();
    let bold = Style { bold: true, ..base };
    let title = Style { bold: true, size: Some(20), ..base };
    let h2 = Style { bold: true, size: Some(14), ..base };
    let muted = Style { italic: true, color: model::PrintColor::Gray, size: Some(11), ..base };

    push_para(&mut d, "Quarterly Project Report", title, Align::Left, 1);
    push_para(&mut d, "Prepared by Author Name  |  Department", muted, Align::Left, 1);
    push_hrule(&mut d);

    push_para(&mut d, "1. Executive Summary", h2, Align::Left, 1);
    push_para(&mut d, "Summarize goals achieved, major milestones, and any open risks for this reporting period.", base, Align::Left, 3);

    push_para(&mut d, "2. Key Metrics", h2, Align::Left, 1);
    let mut tbl = model::Table::new(3, 4, true, true);
    tbl.horizontal_only = true;
    tbl.header_shade = true;
    tbl.col_widths = vec![160, 80, 80];
    tbl.rows[0] = vec![
        make_cell("Metric", bold, Align::Left),
        make_cell("Target", bold, Align::Right),
        make_cell("Actual", bold, Align::Right),
    ];
    tbl.rows[1] = vec![
        make_cell("Deliverables Completed", base, Align::Left),
        make_cell("10", base, Align::Right),
        make_cell("10", base, Align::Right),
    ];
    tbl.rows[2] = vec![
        make_cell("Open Defects", base, Align::Left),
        make_cell("0", base, Align::Right),
        make_cell("0", base, Align::Right),
    ];
    tbl.rows[3] = vec![
        make_cell("Budget Utilization", bold, Align::Left),
        make_cell("100%", bold, Align::Right),
        make_cell("94%", bold, Align::Right),
    ];
    for c in &mut tbl.rows[3] {
        c.top_rule = true;
    }
    d.paras.push(model::Para { table: Some(tbl), ..Default::default() });
    push_para(&mut d, "", base, Align::Left, 2);

    push_para(&mut d, "3. Next Steps", h2, Align::Left, 1);
    push_para(&mut d, "List priorities, owners, and target dates for the upcoming quarter.", base, Align::Left, 0);

    d.page_numbering = model::PageNumbering {
        position: PageNumPos::BottomCenter,
        style: PageNumStyle::Arabic,
        start_num: 1,
        suppress_first: false,
        format: "#".to_string(),
    };
    d.footer_a = model::HeaderFooter {
        text: "Quarterly Project Report".to_string(),
        align: Align::Left,
        pages: model::HeaderFooterPages::Every,
    };
    d
}
