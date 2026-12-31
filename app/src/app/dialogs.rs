use super::*;

pub(super) fn file_mode_of(overlay: &Overlay) -> Option<FileMode> {
    if let Overlay::Files(f) = overlay {
        Some(f.mode)
    } else {
        None
    }
}

pub(super) fn refresh_entries(f: &mut FileState) {
    f.entries.clear();
    if let Ok(rd) = std::fs::read_dir(&f.dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let md = e.metadata().ok();
            let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let ext = std::path::Path::new(&name)
                .extension()
                .map(|x| x.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if !is_dir
                && !matches!(
                    ext.as_str(),
                    "odt" | "wpd" | "wp" | "txt" | "text" | "md" | "log" | "csv"
                )
            {
                continue;
            }
            let size = md.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified = md
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| date_short(d.as_secs()))
                .unwrap_or_default();
            f.entries.push(Entry {
                name: if is_dir {
                    format!("{}/", name)
                } else {
                    name
                },
                dir: is_dir,
                size,
                modified,
            });
        }
    }
    f.entries.sort_by(|a, b| {
        b.dir
            .cmp(&a.dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    if f.sel >= f.entries.len() {
        f.sel = f.entries.len().saturating_sub(1);
    }
    if f.scroll > f.sel {
        f.scroll = f.sel;
    }
}

pub(super) fn cell_align_offset(align: Align, inner_w: usize, line_len: usize) -> usize {
    match align {
        Align::Left | Align::Full => 0,
        Align::Center => inner_w.saturating_sub(line_len) / 2,
        Align::Right => inner_w.saturating_sub(line_len),
    }
}

pub(super) fn cell_sel_range(
    p: usize,
    row: usize,
    col: usize,
    start: usize,
    end: usize,
    a: Pos,
    b: Pos,
) -> Option<(usize, usize)> {
    let cur_start = Pos::cell(p, row, col, start);
    let cur_end = Pos::cell(p, row, col, end);
    if b < cur_start || a > cur_end {
        return None;
    }
    let lo = if a.p == p && a.row == row && a.col == col {
        a.c.max(start)
    } else {
        start
    };
    let hi = if b.p == p && b.row == row && b.col == col {
        b.c.min(end)
    } else {
        end
    };
    (lo < hi).then_some((lo, hi))
}

pub(super) fn table_border_xs(col_chars: &[usize], text_x: f32, char_w: f32) -> Vec<f32> {
    let mut xs = Vec::with_capacity(col_chars.len() + 1);
    let mut col_pos = 0usize;
    xs.push(text_x + 0.5 * char_w);
    for &w in col_chars {
        col_pos += w + 1;
        xs.push(text_x + (col_pos as f32 + 0.5) * char_w);
    }
    xs
}

pub(super) fn draw_table_h_line(
    painter: &egui::Painter,
    x1: f32,
    x2: f32,
    y: f32,
    stroke: Stroke,
    dashed: bool,
) {
    if !dashed {
        painter.line_segment([Pos2::new(x1, y), Pos2::new(x2, y)], stroke);
    } else {
        let mut px = x1;
        while px < x2 {
            painter.line_segment([Pos2::new(px, y), Pos2::new((px + 2.0).min(x2), y)], stroke);
            px += 6.0;
        }
    }
}

pub(super) fn draw_table_v_line(
    painter: &egui::Painter,
    x: f32,
    y1: f32,
    y2: f32,
    stroke: Stroke,
    dashed: bool,
) {
    if !dashed {
        painter.line_segment([Pos2::new(x, y1), Pos2::new(x, y2)], stroke);
    } else {
        let mut py = y1;
        while py < y2 {
            painter.line_segment([Pos2::new(x, py), Pos2::new(x, (py + 2.0).min(y2))], stroke);
            py += 6.0;
        }
    }
}


pub(super) fn find_in_doc(
    doc: &Doc,
    needle: &str,
    from: Pos,
    backward: bool,
    wrap: bool,
) -> Option<(Pos, Pos)> {
    let needle: Vec<char> = needle.chars().collect();
    if needle.is_empty() || doc.paras.is_empty() {
        return None;
    }
    let mut segments: Vec<Pos> = Vec::new();
    for (pi, p) in doc.paras.iter().enumerate() {
        if let Some(table) = &p.table {
            for r in 0..table.rows.len() {
                for c in 0..table.cols {
                    segments.push(Pos::cell(pi, r, c, 0));
                }
            }
        } else {
            segments.push(Pos::new(pi, 0));
        }
    }
    if segments.is_empty() {
        return None;
    }
    let start_idx = segments
        .iter()
        .position(|s| s.p == from.p && s.row == from.row && s.col == from.col)
        .unwrap_or(0);
    let n = segments.len();
    let order: Vec<usize> = if backward {
        let mut v: Vec<usize> = (0..=start_idx).rev().collect();
        if wrap {
            v.extend((start_idx + 1..n).rev());
        }
        v
    } else {
        let mut v: Vec<usize> = (start_idx..n).collect();
        if wrap {
            v.extend(0..start_idx);
        }
        v
    };
    let before_hi = from.c.checked_sub(needle.len());
    for seg_i in order {
        let seg = segments[seg_i];
        let chars: Vec<char> = doc.chars_at(seg).iter().map(|c| c.c).collect();
        if chars.len() < needle.len() {
            continue;
        }
        let (lo, hi) = if seg_i == start_idx {
            if backward {
                match before_hi {
                    Some(hi) => (0, hi.min(chars.len())),
                    None => (1, 0),
                }
            } else {
                (from.c.min(chars.len()), chars.len())
            }
        } else {
            (0, chars.len())
        };
        if let Some(s) = scan_chars(&chars, &needle, lo, hi, backward) {
            return Some((
                Pos::cell(seg.p, seg.row, seg.col, s),
                Pos::cell(seg.p, seg.row, seg.col, s + needle.len()),
            ));
        }
    }
    if wrap {
        let seg = segments[start_idx];
        let chars: Vec<char> = doc.chars_at(seg).iter().map(|c| c.c).collect();
        let (lo, hi) = if backward {
            (
                before_hi.map(|v| v.saturating_add(1)).unwrap_or(0),
                chars.len(),
            )
        } else {
            (0, from.c.min(chars.len()).saturating_sub(1))
        };
        if let Some(s) = scan_chars(&chars, &needle, lo, hi, backward) {
            return Some((
                Pos::cell(seg.p, seg.row, seg.col, s),
                Pos::cell(seg.p, seg.row, seg.col, s + needle.len()),
            ));
        }
    }
    None
}

pub(super) fn scan_chars(
    chars: &[char],
    needle: &[char],
    lo: usize,
    hi: usize,
    backward: bool,
) -> Option<usize> {
    if chars.len() < needle.len() {
        return None;
    }
    let max_start = chars.len() - needle.len();
    let hi = hi.min(max_start);
    if lo > hi {
        return None;
    }
    if backward {
        for s in (lo..=hi).rev() {
            if eq_at(chars, s, needle) {
                return Some(s);
            }
        }
    } else {
        for s in lo..=hi {
            if eq_at(chars, s, needle) {
                return Some(s);
            }
        }
    }
    None
}

pub(super) fn eq_at(chars: &[char], start: usize, needle: &[char]) -> bool {
    if start + needle.len() > chars.len() {
        return false;
    }
    for (i, n) in needle.iter().enumerate() {
        if !chars[start + i].eq_ignore_ascii_case(n) {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Overlay drawing
// ---------------------------------------------------------------------------

pub(super) const HELP: &[(&str, &[&str])] = &[
    (
        "Help 1/5  Getting started",
        &[
            "This is a portable word processor in the spirit of the",
            "classic blue-screen terminal word processor, WordPerfect",
            "for UNIX.  It runs as an ordinary desktop window on any",
            "computer you own.",
            "",
            "Just start typing.  Text wraps at the right margin and",
            "the page keeps its shape as the window is resized.",
            "",
            "Esc then =   opens the menu bar (or Alt+= / Alt+letter)",
            "Arrow keys    move the cursor",
            "Shift+arrow   select a block of text",
            "F1            cancel the current prompt or block",
            "F7            exit",
            "",
            "The status line at the foot shows the document, page, line",
            "and position.  Toggle the function-key bar under View or",
            "Setup (Shift+F1).  Press F3 from anywhere for this help.",
        ],
    ),
    (
        "Help 2/5  Saving and opening",
        &[
            "F10 saves the document.  The first time, a prompt asks",
            "for a name; after that the same file is updated.",
            "",
            "Shift+F10, F5, or Ctrl+O opens a document at any time.",
            "Use the arrow keys to choose a file, Enter to open it,",
            "and Backspace to go up a folder.",
            "",
            "Documents save as OpenDocument Text (.odt) so they open",
            "in LibreOffice, Word, and Google Docs.  Legacy .wpd, .txt,",
            "and .md files also open cleanly.  File > Text Out writes",
            "a plain-text copy.",
            "",
            "Your work is also copied to a recovery file every few",
            "seconds, so closing the window by accident is safe.",
            "",
            "Set the folder where documents are kept under",
            "File > Setup > Document folder.",
        ],
    ),
        (
        "Help 3/5  Formatting and blocks",
        &[
            "F6 bold, F8 underline, Ctrl+Shift+D double underline,",
            "Ctrl+I italic, Ctrl+. super, Ctrl+, sub, Ctrl+K strikeout,",
            "Ctrl+Shift+K small caps, Ctrl+Shift+R redline, Font > Color.",
            "",
            "Alt+F4 (or Ctrl+Shift+F4) starts a block; arrows extend it,",
            "Ctrl+C copies, Ctrl+X cuts, Del erases, F1/Esc clears.",
            "",
            "F4 indents, Shift+F4 double-indents, Shift+Tab outdents.",
            "Layout > Paragraph > Paragraph Format / Block Protect;",
            "Layout > Tabs & Pages > Section Layout / Center / Hyphen.",
            "",
            "Ctrl+Shift+F footnote; Ctrl+Shift+E endnote; Alt+F8 styles.",
            "Tools > Insert: Special Char (Ctrl+Shift+U), Dingbat,",
            "Non-Breaking Space (Ctrl+Shift+Space), Soft Hyphen (Ctrl+-).",
            "Alt+F7 creates a table; Ctrl+F7 edits rows, widths, borders.",
        ],
    ),
    (
        "Help 4/5  Finding, spelling, preview",
        &[
            "F2 searches forward for a word or phrase.  Shift+F2",
            "searches backward, and Search > Next / Previous",
            "repeats the last search in either direction.",
            "Alt+F2 opens Find and Replace; Ctrl+Enter replaces all.",
            "",
            "Unknown words get a dashed underline as you type.  Click one",
            "with the left button, or put the cursor in it and press",
            "Ctrl+F2.  Then press the number of the right spelling;",
            "Enter also changes, I ignores the word, and A adds it to",
            "your dictionary.  Ctrl+F2 elsewhere checks the whole file.",
            "",
            "Shift+F7 opens a print preview on the printed page.  The page is",
            "laid out in the chosen face and wraps where the printed text",
            "wraps, not where the typing screen's columns end.",
            "1, 2 and 3 choose full page, 100% and fit width; the wheel",
            "or Up/Down scrolls; PgUp/PgDn turn pages, P prints, E saves PDF.",
            "",
            "Ctrl+P opens Print: choose a printer, copies and an optional",
            "page range such as 1-3,5.  Enter prints; Esc closes.",
            "Save as PDF file writes a PDF when no printer is set up.",
            "",
            "Alt+F1 opens a small thesaurus for the word under the",
            "cursor; choose a replacement and press Enter.",
        ],
    ),
    (
        "Help 5/5  Keys at a glance",
        &[
            "F1 Cancel      F2 Search      F3 Help       F4 Indent",
            "F5 Open        F6 Bold        F7 Exit       F8 Underline",
            "F9 Merge       F10 Save       Shift+Tab Outdent",
            "",
            "Shift+F1 Setup     Shift+F2 Back     Shift+F3 Switch",
            "Shift+F5 Date      Shift+F6 Center   Shift+F7 Preview",
            "Shift+F10 Open",
            "",
            "Alt+F1 Thesaurus   Alt+F2 Replace    Alt+F3 Codes",
            "Alt+F4 Block       Alt+F6 Flush R    Alt+F7 Table",
            "Alt+F8 Styles      Alt+Enter Page",
            "Ctrl+F2 Spell fix  Ctrl+F7 Table Edit  Ctrl+F8 Font",
            "",
            "Ctrl+. Super   Ctrl+, Sub   Ctrl+K Strike  Ctrl+Shift+K SmCap",
            "Ctrl+Shift+F Footnote       Ctrl+Z undo    Ctrl+Y redo",
            "Ctrl+C copy   Ctrl+X cut    Ctrl+V paste   Ctrl+A select all",
            "Ctrl+N new    Ctrl+S save   Ctrl+P print   Ctrl+Home/End",
        ],
    ),
];

pub(super) fn draw_dark_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &Metrics,
    x: f32,
    y: f32,
    w: f32,
    key: &str,
    label: &str,
    active: bool,
    id: impl std::hash::Hash,
) -> bool {
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, ui_btn_h(m)));
    let resp = ui.interact(r, Id::new(id), Sense::click());
    let hovered = resp.hovered();
    let fill = if active || hovered {
        Color32::from_rgb(64, 64, 82)
    } else {
        Color32::from_rgb(28, 28, 34)
    };
    painter.rect_filled(r, 2.0, fill);
    painter.rect_stroke(
        r,
        2.0,
        Stroke::new(
            1.0_f32,
            if active || hovered {
                Color32::from_rgb(150, 150, 172)
            } else {
                Color32::from_rgb(92, 92, 112)
            },
        ),
        egui::StrokeKind::Inside,
    );
    let fg = if active || hovered {
        Color32::from_rgb(242, 242, 252)
    } else {
        Color32::from_rgb(190, 190, 208)
    };
    let dim = Color32::from_rgb(170, 170, 190);
    let galley = painter.layout_job(key_label_job(ui_text_size(m), key, label, fg, fg));
    painter.galley(
        Pos2::new(
            r.center().x - galley.size().x * 0.5,
            r.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    let _ = dim;
    resp.clicked()
}

pub(super) fn draw_dim(painter: &egui::Painter, screen: Rect) {
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(115));
}

pub(super) fn panel(
    painter: &egui::Painter,
    screen: Rect,
    m: &Metrics,
    pal: &Palette,
    title: &str,
    want_w: f32,
    want_h: f32,
) -> (Rect, Rect) {
    draw_dim(painter, screen);
    let w = want_w.min(screen.width() - 60.0).max(320.0);
    let h = want_h.min(screen.height() - 100.0).max(160.0);
    let rect = Rect::from_center_size(screen.center(), Vec2::new(w, h));
    painter.rect_filled(
        Rect::from_min_max(rect.min + Vec2::new(7.0, 9.0), rect.max + Vec2::new(7.0, 9.0)),
        1.0,
        Color32::from_black_alpha(105),
    );
    painter.rect_filled(rect, 1.0, pal.bg);
    painter.rect_stroke(
        rect,
        1.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    let title_h = m.cell_h + 8.0;
    let trect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), title_h));
    painter.rect_filled(trect, 0.0, pal.sel_bg);
    painter.rect_stroke(
        trect,
        0.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 1.5, trect.bottom() + 0.5),
            Pos2::new(rect.right() - 1.5, trect.bottom() + 0.5),
        ],
        Stroke::new(1.0_f32, pal.ui_hi),
    );
    painter.text(
        Pos2::new(trect.left() + UI_PAD, trect.center().y),
        Align2::LEFT_CENTER,
        title,
        ui_bold_font(m),
        pal.sel_fg,
    );
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + UI_PAD, rect.top() + title_h + 14.0),
        Pos2::new(rect.right() - UI_PAD, rect.bottom() - 14.0),
    );
    (rect, inner)
}

pub(super) fn footer_hint(
    painter: &egui::Painter,
    rect: Rect,
    m: &Metrics,
    pal: &Palette,
    items: &[(&str, &str)],
) {
    let build_job = |size: f32| {
        let key_fmt = egui::TextFormat {
            font_id: FontId::new(
                size,
                theme::mono_family(Style {
                    bold: true,
                    ..Style::default()
                }),
            ),
            color: pal.fg,
            ..Default::default()
        };
        let desc_fmt = egui::TextFormat {
            font_id: FontId::new(size, theme::mono_family(Style::default())),
            color: pal.dim,
            ..Default::default()
        };
        let mut job = egui::text::LayoutJob::default();
        for (idx, &(key, desc)) in items.iter().enumerate() {
            if idx > 0 {
                job.append("    ", 0.0, desc_fmt.clone());
            }
            if !key.is_empty() {
                job.append(key, 0.0, key_fmt.clone());
                if !desc.is_empty() {
                    job.append(" ", 0.0, desc_fmt.clone());
                }
            }
            if !desc.is_empty() {
                job.append(desc, 0.0, desc_fmt.clone());
            }
        }
        job
    };
    let mut size = ui_text_size(m);
    let mut galley = painter.layout_job(build_job(size));
    let max_w = (rect.width() - 32.0).max(80.0);
    if galley.size().x > max_w {
        size = (size * (max_w / galley.size().x)).max(9.0);
        galley = painter.layout_job(build_job(size));
    }
    let pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.bottom() - 15.0 - galley.size().y * 0.5,
    );
    painter.galley(pos, galley, pal.dim);
}

pub(super) fn key_label_job(
    size: f32,
    key: &str,
    label: &str,
    key_color: Color32,
    label_color: Color32,
) -> egui::text::LayoutJob {
    let key_fmt = egui::TextFormat {
        font_id: FontId::new(
            size,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        ),
        color: key_color,
        ..Default::default()
    };
    let lab_fmt = egui::TextFormat {
        font_id: FontId::new(size, theme::mono_family(Style::default())),
        color: label_color,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::default();
    if !key.is_empty() {
        job.append(key, 0.0, key_fmt);
        if !label.is_empty() {
            job.append("  ", 0.0, lab_fmt.clone());
        }
    }
    if !label.is_empty() {
        job.append(label, 0.0, lab_fmt);
    }
    job
}



pub(super) const UI_PAD: f32 = 16.0;
pub(super) const UI_BTN_MIN_W: f32 = 112.0;
pub(super) const UI_BTN_PAD_X: f32 = 14.0;
pub(super) const UI_BTN_GAP: f32 = 8.0;

/// One type size for dialog labels, rows, messages, hints and buttons.
pub(super) fn ui_text_size(m: &Metrics) -> f32 {
    (m.size * 0.75).clamp(12.0, 19.0)
}

pub(super) fn ui_font(m: &Metrics) -> FontId {
    FontId::new(ui_text_size(m), theme::mono_family(Style::default()))
}

pub(super) fn ui_bold_font(m: &Metrics) -> FontId {
    FontId::new(
        ui_text_size(m),
        theme::mono_family(Style {
            bold: true,
            ..Style::default()
        }),
    )
}

pub(super) fn ui_btn_h(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.55).round().max(24.0)
}

pub(super) fn ui_row_h(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.45).round().max(22.0)
}

pub(super) fn ui_row_step(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.6).round().max(24.0)
}

/// Standard y for the bottom action-button row, leaving room for the footer hint.
pub(super) fn ui_button_y(rect: Rect, m: &Metrics) -> f32 {
    rect.bottom() - ui_btn_h(m) - 34.0
}

/// Bottom action-button row for a dialog that has no footer hint.
pub(super) fn ui_button_y_bare(rect: Rect, m: &Metrics) -> f32 {
    rect.bottom() - ui_btn_h(m) - UI_PAD
}

pub(super) fn ui_button_width(painter: &egui::Painter, m: &Metrics, key: &str, label: &str) -> f32 {
    let galley = painter.layout_job(key_label_job(
        ui_text_size(m),
        key,
        label,
        Color32::WHITE,
        Color32::WHITE,
    ));
    (galley.size().x + UI_BTN_PAD_X * 2.0).max(UI_BTN_MIN_W)
}

/// Standard dialog action button: one font size, height, padding and hover
/// treatment everywhere.
pub(super) fn draw_key_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    m: &Metrics,
    pal: &Palette,
    x: f32,
    y: f32,
    key: &str,
    label: &str,
    id: impl std::hash::Hash,
    act: Act,
    acts: &mut Vec<Act>,
) -> f32 {
    let w = ui_button_width(painter, m, key, label);
    let h = ui_btn_h(m);
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    let resp = ui.interact(r, Id::new(id), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        painter.rect_filled(r, 1.0, pal.sel_bg);
    }
    painter.rect_stroke(
        r,
        1.0,
        Stroke::new(1.0_f32, if hovered { pal.bright } else { pal.dim }),
        egui::StrokeKind::Inside,
    );
    let key_color = if hovered { pal.sel_fg } else { pal.bright };
    let label_color = if hovered { pal.sel_fg } else { pal.fg };
    let galley = painter.layout_job(key_label_job(
        ui_text_size(m),
        key,
        label,
        key_color,
        label_color,
    ));
    let pos = Pos2::new(
        r.center().x - galley.size().x * 0.5,
        r.center().y - galley.size().y * 0.5,
    );
    painter.galley(pos, galley, label_color);
    if resp.clicked() {
        acts.push(act);
    }
    r.right()
}

pub(super) fn draw_prompt(
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    p: &PromptState,
    time: f64,
) {
    let rect = Rect::from_min_size(
        Pos2::new(geo.screen.left(), geo.status_y),
        Vec2::new(geo.screen.width(), geo.status_h),
    );
    painter.rect_filled(rect, 0.0, pal.ui_sel_bg);
    painter.line_segment(
        [
            Pos2::new(rect.left(), rect.top() + 0.5),
            Pos2::new(rect.right(), rect.top() + 0.5),
        ],
        Stroke::new(1.0_f32, pal.ui_border),
    );
    let font = ui_font(m);
    painter.text(
        Pos2::new(rect.left() + UI_PAD, rect.center().y),
        Align2::LEFT_CENTER,
        &p.label,
        font.clone(),
        pal.ui_sel_fg,
    );
    let lw = painter
        .layout_no_wrap(p.label.clone(), font.clone(), pal.ui_sel_fg)
        .size()
        .x;
    let tx = rect.left() + UI_PAD + 12.0 + lw;
    painter.text(
        Pos2::new(tx, rect.center().y),
        Align2::LEFT_CENTER,
        &p.text,
        font.clone(),
        pal.ui_sel_fg,
    );
    let tw = painter
        .layout_no_wrap(p.text.clone(), font.clone(), pal.ui_sel_fg)
        .size()
        .x;
    if (time * 1.7).fract() < 0.62 {
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(tx + tw + 2.0, rect.top() + 4.0),
                Vec2::new(8.0, rect.height() - 8.0),
            ),
            0.0,
            pal.ui_sel_fg,
        );
    }
    painter.text(
        Pos2::new(rect.right() - UI_PAD, rect.center().y),
        Align2::RIGHT_CENTER,
        "Enter confirm   Esc cancel",
        font,
        pal.ui_sel_fg,
    );
}

pub(super) fn draw_files(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    f: &FileState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(
        painter,
        geo.screen,
        m,
        pal,
        if f.mode == FileMode::Save {
            "Save As"
        } else {
            "Open"
        },
        760.0,
        540.0,
    );
    let font = ui_font(m);
    let btn_h = ui_btn_h(m);
    let refresh_w = ui_button_width(painter, m, "F5", "Refresh");
    let up_w = ui_button_width(painter, m, "Bksp", "Up");
    let btn_y = inner.top();
    let folder_max_w =
        (inner.width() - up_w - refresh_w - UI_BTN_GAP * 3.0).max(80.0);
    let folder_text = format!("Folder: {}", short_path(&f.dir));
    let folder_g = elided_galley(
        painter,
        &folder_text,
        theme::mono_family(Style::default()),
        font.size,
        folder_max_w,
        pal.bright,
    );
    painter.galley(
        Pos2::new(inner.left(), btn_y + btn_h * 0.5 - folder_g.size().y * 0.5),
        folder_g,
        pal.bright,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.right() - refresh_w,
        btn_y,
        "F5",
        "Refresh",
        "files-refresh",
        Act::FileRefresh,
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.right() - refresh_w - UI_BTN_GAP - up_w,
        btn_y,
        "Bksp",
        "Up",
        "files-up",
        Act::FileParent,
        acts,
    );
    let header_y = btn_y + btn_h + 12.0;
    let right_name = inner.right() - 220.0;
    let right_mod = inner.right() - 130.0;
    painter.text(
        Pos2::new(inner.left() + 12.0, header_y),
        Align2::LEFT_TOP,
        "Name",
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(right_name, header_y),
        Align2::LEFT_TOP,
        "Size",
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(right_mod, header_y),
        Align2::LEFT_TOP,
        "Modified",
        font.clone(),
        pal.dim,
    );
    let list_top = header_y + font.size * 1.5;
    let row_h = ui_row_h(m);
    let name_y = inner.bottom() - ui_row_h(m) * 2.0 - 6.0;
    let rows = (((name_y - 12.0 - list_top) / row_h).floor() as usize).max(3);
    let mut first = f.scroll;
    if f.sel < first {
        first = f.sel;
    }
    if f.sel >= first + rows {
        first = f.sel + 1 - rows;
    }
    for (i, e) in f.entries.iter().enumerate().skip(first).take(rows) {
        let y = list_top + (i - first) as f32 * row_h;
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == f.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            &e.name,
            font.clone(),
            color,
        );
        if !e.dir {
            let size = if e.size < 1024 {
                format!("{} B", e.size)
            } else {
                format!("{}K", e.size / 1024)
            };
            painter.text(
                Pos2::new(right_name, r.center().y),
                Align2::LEFT_CENTER,
                size,
                font.clone(),
                color,
            );
        }
        painter.text(
            Pos2::new(right_mod, r.center().y),
            Align2::LEFT_CENTER,
            &e.modified,
            font.clone(),
            color,
        );
        let resp = ui.interact(r, Id::new(("file", i)), Sense::click());
        if resp.clicked() {
            acts.push(Act::FileSelect(i));
        }
        if resp.double_clicked() {
            acts.push(Act::FileSelect(i));
            acts.push(Act::FileActivate);
        }
    }
    if f.entries.is_empty() {
        painter.text(
            Pos2::new(inner.left() + 12.0, list_top),
            Align2::LEFT_TOP,
            "(no documents in this folder)",
            font.clone(),
            pal.dim,
        );
    }
    painter.line_segment(
        [
            Pos2::new(inner.left(), name_y - 8.0),
            Pos2::new(inner.right(), name_y - 8.0),
        ],
        Stroke::new(1.0_f32, pal.dim),
    );
    painter.text(
        Pos2::new(inner.left(), name_y),
        Align2::LEFT_TOP,
        "Name:",
        font.clone(),
        pal.bright,
    );
    let name_x = inner.left() + text_width(painter, "Name:", &font, pal.bright) + 12.0;
    painter.text(
        Pos2::new(name_x, name_y),
        Align2::LEFT_TOP,
        &f.name,
        font.clone(),
        pal.fg,
    );
    let nw = painter
        .layout_no_wrap(f.name.clone(), font.clone(), pal.fg)
        .size()
        .x;
    painter.rect_filled(
        Rect::from_min_size(
            Pos2::new(name_x + nw + 2.0, name_y),
            Vec2::new(8.0, font.size * 1.35),
        ),
        0.0,
        pal.bright,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "choose"),
            ("Enter", "open/save"),
            ("Esc", "cancel"),
        ],
    );
    let _ = &f.message;
}

pub(super) fn draw_help(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    page: usize,
    acts: &mut Vec<Act>,
) {
    let (title, lines) = HELP[page.min(HELP.len() - 1)];
    let (rect, inner) = panel(painter, geo.screen, m, pal, title, 760.0, 540.0);
    let font = ui_font(m);
    let button_y = ui_button_y(rect, m);
    let content_top = inner.top();
    let content_bottom = button_y - 10.0;
    let avail = (content_bottom - content_top).max(24.0);
    let units: f32 = lines
        .iter()
        .map(|l| if l.is_empty() { 0.55 } else { 1.0 })
        .sum::<f32>()
        .max(1.0);
    let lh = (avail / units).min(font.size * 1.45);
    let mut y = content_top;
    for line in lines {
        if !line.is_empty() {
            painter.text(
                Pos2::new(inner.left(), y),
                Align2::LEFT_TOP,
                *line,
                font.clone(),
                pal.fg,
            );
        }
        y += if line.is_empty() { lh * 0.55 } else { lh };
    }
    let prev_w = ui_button_width(painter, m, "Left", "Previous");
    let next_w = ui_button_width(painter, m, "Right", "Next");
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.left(),
        button_y,
        "Left",
        "Previous",
        "help-prev",
        Act::HelpPage(-1),
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.right() - next_w,
        button_y,
        "Right",
        "Next",
        "help-next",
        Act::HelpPage(1),
        acts,
    );
    let _ = prev_w;
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("F3", "next page"),
            ("Esc", "close"),
        ],
    );
}

/// A small list of suggestions attached to the marked word. It never needs
/// a right-click: a number key replaces at once, Enter takes the highlighted
/// word, and the rows themselves can be clicked with the left button.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_spell_fix(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &FixState,
    anchor: Pos2,
    acts: &mut Vec<Act>,
) {
    let font = ui_font(m);
    let bold = ui_bold_font(m);
    let row_h = ui_row_h(m) + 2.0;
    let title_h = ui_row_h(m) + 10.0;
    let head_h = ui_row_h(m) + 12.0;
    let footer_h = ui_row_h(m) + 16.0;
    let rows = st.sugg.len().max(1) as f32;
    let longest = st.sugg.iter().map(|s| s.chars().count()).max().unwrap_or(12) as f32;
    let char_w = ui_text_size(m) * 0.6;
    let footer_items: &[(&str, &str)] = if st.sugg.is_empty() {
        &[("I", "skip"), ("A", "add"), ("Esc", "close")]
    } else {
        &[
            ("1-6", "pick"),
            ("Enter", "take"),
            ("I", "skip"),
            ("A", "add"),
            ("Esc", "close"),
        ]
    };
    let hint_chars: usize = footer_items
        .iter()
        .map(|(k, d)| k.chars().count() + if d.is_empty() { 0 } else { 1 + d.chars().count() })
        .sum::<usize>()
        + footer_items.len().saturating_sub(1) * 4;
    let w = ((longest + 14.0) * char_w + 32.0)
        .max(hint_chars as f32 * char_w + 32.0)
        .clamp(360.0, 620.0)
        .min(geo.screen.width() - 24.0);
    let h = title_h + head_h + rows * row_h + footer_h + 8.0;

    let left_min = geo.screen.left() + 8.0;
    let left_max = (geo.screen.right() - w - 8.0).max(left_min);
    let x = (anchor.x - 10.0).clamp(left_min, left_max);
    let bottom_limit = geo.status_y - 6.0;
    let mut y = anchor.y + m.line_h + 14.0;
    if y + h > bottom_limit {
        y = anchor.y - h - 8.0;
    }
    y = y.max(geo.text.top() + 4.0);
    y = y.min((bottom_limit - h).max(geo.text.top() + 4.0));
    let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));

    painter.rect_filled(
        rect.translate(Vec2::new(5.0, 6.0)),
        1.0,
        Color32::from_black_alpha(105),
    );
    painter.rect_filled(rect, 1.0, pal.bg);
    painter.rect_stroke(
        rect,
        1.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    let trect = Rect::from_min_size(rect.min, Vec2::new(w, title_h));
    painter.rect_filled(trect, 0.0, pal.sel_bg);
    painter.rect_stroke(
        trect,
        0.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 1.5, trect.bottom() + 0.5),
            Pos2::new(rect.right() - 1.5, trect.bottom() + 0.5),
        ],
        Stroke::new(1.0_f32, pal.ui_hi),
    );
    painter.text(
        Pos2::new(trect.left() + UI_PAD * 0.75, trect.center().y),
        Align2::LEFT_CENTER,
        "Spelling",
        bold.clone(),
        pal.sel_fg,
    );

    let inner_left = rect.left() + UI_PAD * 0.75;
    let inner_right = rect.right() - UI_PAD * 0.75;
    let mut yy = rect.top() + title_h + 10.0;
    painter.text(
        Pos2::new(inner_left, yy),
        Align2::LEFT_TOP,
        &st.miss.word,
        bold,
        pal.bright,
    );
    yy += head_h;
    if st.sugg.is_empty() {
        painter.text(
            Pos2::new(inner_left + 12.0, yy),
            Align2::LEFT_TOP,
            "(no suggestions)",
            font.clone(),
            pal.fg,
        );
    } else {
        for (i, s) in st.sugg.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(inner_left, yy - 1.0),
                Vec2::new(inner_right - inner_left, row_h),
            );
            let active = i == st.sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            let color = if active { pal.sel_fg } else { pal.fg };
            painter.text(
                Pos2::new(r.left() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                format!("{}  {}", i + 1, s),
                font.clone(),
                color,
            );
            if ui
                .interact(r, Id::new(("fixpick", i)), Sense::click())
                .clicked()
            {
                acts.push(Act::FixPick(i));
            }
            yy += row_h;
        }
    }

    let frect = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.bottom() - footer_h),
        Pos2::new(rect.right() - 6.0, rect.bottom() - 2.0),
    );
    footer_hint(painter, frect, m, pal, footer_items);
}

pub(super) fn draw_spell(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &SpellState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Spell Check", 700.0, 470.0);
    let font = ui_font(m);
    let bold = ui_bold_font(m);
    let miss = st.list.get(st.idx);
    let button_y = ui_button_y(rect, m);
    if let Some(mi) = miss {
        let row_h = ui_row_h(m) + 2.0;
        let mut y = inner.top();
        painter.text(
            Pos2::new(inner.center().x, y),
            Align2::CENTER_TOP,
            format!("Word {} of {}", st.idx + 1, st.total),
            font.clone(),
            pal.dim,
        );
        y += ui_row_h(m);
        painter.text(
            Pos2::new(inner.center().x, y),
            Align2::CENTER_TOP,
            &mi.word,
            bold,
            pal.bright,
        );
        y += ui_row_h(m) + 6.0;
        let para = doc.paras.get(mi.p);
        if let Some(para) = para {
            let len = para.chars.len();
            let start = mi.start.saturating_sub(30);
            let end = (mi.end + 30).min(len);
            let mut before: String = para.chars[start..mi.start.min(len)]
                .iter()
                .map(|c| c.c)
                .collect();
            let mut after: String = para.chars[mi.end.min(len)..end]
                .iter()
                .map(|c| c.c)
                .collect();
            if start > 0 {
                before.insert_str(0, "... ");
            }
            if end < len {
                after.push_str(" ...");
            }
            let word = para.chars[mi.start.min(len)..mi.end.min(len)]
                .iter()
                .map(|c| c.c)
                .collect::<String>();
            let wb = text_width(painter, &before, &font, pal.fg);
            let ww = text_width(painter, &word, &font, pal.bright);
            let wa = text_width(painter, &after, &font, pal.fg);
            let mut x = inner.center().x - (wb + ww + wa) * 0.5;
            painter.text(
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &before,
                font.clone(),
                pal.fg,
            );
            x += wb;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(x - 2.0, y - 1.0),
                    Vec2::new(ww + 4.0, ui_row_h(m)),
                ),
                0.0,
                pal.sel_bg,
            );
            painter.text(
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &word,
                font.clone(),
                pal.sel_fg,
            );
            x += ww;
            painter.text(
                Pos2::new(x, y),
                Align2::LEFT_TOP,
                &after,
                font.clone(),
                pal.fg,
            );
        }
        y += ui_row_h(m) + 8.0;
        painter.text(
            Pos2::new(inner.left() + 12.0, y),
            Align2::LEFT_TOP,
            "Suggestions:",
            font.clone(),
            pal.dim,
        );
        y += ui_row_h(m);
        let list_bottom = button_y - 12.0 - if st.message.is_empty() { 0.0 } else { ui_row_h(m) + 6.0 };
        if st.sugg.is_empty() {
            painter.text(
                Pos2::new(inner.left() + 24.0, y),
                Align2::LEFT_TOP,
                "(no suggestions)",
                font.clone(),
                pal.fg,
            );
        }
        for (i, s) in st.sugg.iter().enumerate() {
            if y + row_h > list_bottom {
                break;
            }
            let r = Rect::from_min_size(
                Pos2::new(inner.left(), y),
                Vec2::new(inner.width(), row_h),
            );
            let active = i == st.sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            painter.text(
                Pos2::new(r.left() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                format!("{}. {}", i + 1, s),
                font.clone(),
                if active { pal.sel_fg } else { pal.fg },
            );
            if ui
                .interact(r, Id::new(("sugg", i)), Sense::click())
                .clicked()
            {
                acts.push(Act::SpellSelect(i));
            }
            y += row_h;
        }
        let labels = [
            ("Enter", "Change", Act::SpellChange),
            ("I", "Ignore", Act::SpellIgnore),
            ("A", "Add word", Act::SpellAdd),
            ("Esc", "Close", Act::OverlayClose),
        ];
        let mut x = inner.left();
        for (key, label, act) in labels {
            let right = draw_key_button(
                ui,
                painter,
                m,
                pal,
                x,
                button_y,
                key,
                label,
                ("spellbtn", key),
                act,
                acts,
            );
            x = right + UI_BTN_GAP;
        }
        if !st.message.is_empty() {
            painter.text(
                Pos2::new(inner.left(), button_y - ui_row_h(m) - 6.0),
                Align2::LEFT_TOP,
                &st.message,
                font.clone(),
                pal.dim,
            );
        }
        footer_hint(
            painter,
            rect,
            m,
            pal,
            &[("Up / Dn", "choose"), ("1-9", "pick")],
        );
    } else {
        painter.text(
            inner.center(),
            Align2::CENTER_CENTER,
            "Spell check complete.",
            font,
            pal.bright,
        );
    }
}

pub(super) fn text_width(painter: &egui::Painter, text: &str, font: &FontId, color: Color32) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font.clone(), color)
        .size()
        .x
}

pub(super) fn draw_thesaurus(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    t: &ThState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Thesaurus", 640.0, 450.0);
    let font = ui_font(m);
    let label = "Look up:";
    let lw = text_width(painter, label, &font, pal.dim);
    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        label,
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.left() + lw + 12.0, inner.top()),
        Align2::LEFT_TOP,
        &t.query,
        font.clone(),
        pal.bright,
    );
    painter.line_segment(
        [
            Pos2::new(inner.left(), inner.top() + ui_row_h(m) + 2.0),
            Pos2::new(inner.right(), inner.top() + ui_row_h(m) + 2.0),
        ],
        Stroke::new(1.0_f32, pal.dim),
    );
    let mut y = inner.top() + ui_row_h(m) + 14.0;
    painter.text(
        Pos2::new(inner.left(), y),
        Align2::LEFT_TOP,
        format!("Synonyms for '{}':", t.original),
        font.clone(),
        pal.dim,
    );
    y += ui_row_h(m);
    let button_y = ui_button_y(rect, m);
    let row_h = ui_row_h(m) + 2.0;
    if t.results.is_empty() {
        painter.text(
            Pos2::new(inner.left() + 12.0, y),
            Align2::LEFT_TOP,
            "(no entry for this word - try typing another)",
            font.clone(),
            pal.fg,
        );
    }
    for (i, r) in t.results.iter().enumerate() {
        if y + row_h > button_y - 10.0 {
            break;
        }
        let rr = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == t.sel;
        if active {
            painter.rect_filled(rr, 0.0, pal.sel_bg);
        }
        painter.text(
            Pos2::new(rr.left() + 12.0, rr.center().y),
            Align2::LEFT_CENTER,
            r,
            font.clone(),
            if active { pal.sel_fg } else { pal.fg },
        );
        if ui
            .interact(rr, Id::new(("syn", i)), Sense::click())
            .clicked()
        {
            acts.push(Act::ThSelect(i));
            acts.push(Act::ThApply);
        }
        y += row_h;
    }
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.left(),
        button_y,
        "Enter",
        "Replace",
        "th-apply",
        Act::ThApply,
        acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Type", "look up"),
            ("Up / Dn", "pick"),
            ("Esc", "close"),
        ],
    );
    let _ = &t.word_start;
}


pub(super) fn draw_print(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &PrintState,
    acts: &mut Vec<Act>,
) {
    const VISIBLE: usize = 5;
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Print", 800.0, 510.0);
    let font = ui_font(m);
    let row_h = ui_row_h(m);
    let total_rows = st.printers.len() + 1;
    let button_y = ui_button_y(rect, m);
    let field_h = ui_btn_h(m);
    let opt_step = ui_row_h(m) + 2.0;
    let list_top = inner.top() + ui_row_h(m) + 10.0;
    let reserved_below = 14.0 + field_h + 10.0 + opt_step * 2.0 + 10.0;
    let visible = (((button_y - list_top - reserved_below).max(row_h * 2.0) / row_h).floor() as usize)
        .clamp(2, VISIBLE);
    let start = if st.sel >= st.scroll + visible {
        st.sel + 1 - visible
    } else {
        st.scroll.min(total_rows.saturating_sub(1))
    };

    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        "Printer",
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.right(), inner.top()),
        Align2::RIGHT_TOP,
        if st.loading {
            "looking...".to_string()
        } else {
            format!(
                "{} printer{}",
                st.printers.len(),
                if st.printers.len() == 1 { "" } else { "s" }
            )
        },
        font.clone(),
        pal.dim,
    );

    let mut y = list_top;
    let end = (start + visible).min(total_rows);
    for i in start..end {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let selected = i == st.sel;
        if selected {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if selected { pal.sel_fg } else { pal.fg };
        let quiet = if selected { pal.sel_fg } else { pal.dim };
        if let Some(printer) = st.printers.get(i) {
            let status = if printer.is_default {
                format!("{}, default", printer.status)
            } else {
                printer.status.clone()
            };
            let sg = painter.layout_no_wrap(status, font.clone(), quiet);
            let max_name = (r.width() - sg.size().x - 36.0).max(70.0);
            let ng = elided_galley(
                painter,
                &printer.name,
                theme::mono_family(Style::default()),
                font.size,
                max_name,
                color,
            );
            painter.galley(
                Pos2::new(r.left() + 12.0, r.center().y - ng.size().y * 0.5),
                ng,
                color,
            );
            painter.galley(
                Pos2::new(
                    r.right() - 12.0 - sg.size().x,
                    r.center().y - sg.size().y * 0.5,
                ),
                sg,
                quiet,
            );
        } else {
            painter.text(
                Pos2::new(r.left() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                "Save as PDF file...",
                font.clone(),
                color,
            );
            painter.text(
                Pos2::new(r.right() - 12.0, r.center().y),
                Align2::RIGHT_CENTER,
                "PDF",
                font.clone(),
                quiet,
            );
        }
        if ui
            .interact(r, Id::new(("print-row", i)), Sense::click())
            .clicked()
        {
            acts.push(Act::PrintSelect(i));
        }
        y += row_h;
    }

    let fields_y = y + 14.0;
    let cy = fields_y + field_h * 0.5;
    let copies_label = "Copies";
    let copies_label_w = text_width(painter, copies_label, &font, pal.fg);
    painter.text(
        Pos2::new(inner.left(), cy),
        Align2::LEFT_CENTER,
        copies_label,
        font.clone(),
        pal.fg,
    );
    let copies_box = Rect::from_min_size(
        Pos2::new(inner.left() + copies_label_w + 12.0, fields_y),
        Vec2::new(64.0, field_h),
    );
    painter.rect_stroke(
        copies_box,
        1.0,
        Stroke::new(
            1.0_f32,
            if st.focus == PrintFocus::Copies { pal.bright } else { pal.dim },
        ),
        egui::StrokeKind::Inside,
    );
    let copies_text = if st.copies.is_empty() {
        "1".to_string()
    } else {
        st.copies.clone()
    };
    painter.text(
        Pos2::new(copies_box.left() + 10.0, copies_box.center().y),
        Align2::LEFT_CENTER,
        copies_text,
        font.clone(),
        if st.copies.is_empty() { pal.dim } else { pal.fg },
    );
    if ui
        .interact(copies_box, Id::new("print-copies-field"), Sense::click())
        .clicked()
    {
        acts.push(Act::PrintFocus(PrintFocus::Copies));
    }
    let step_w = 32.0;
    for (idx, (label, delta, id)) in [
        ("-", -1, "print-copies-down"),
        ("+", 1, "print-copies-up"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(
            Pos2::new(copies_box.right() + 4.0 + idx as f32 * (step_w + 4.0), fields_y),
            Vec2::new(step_w, field_h),
        );
        let resp = ui.interact(r, Id::new(id), Sense::click());
        if resp.hovered() {
            painter.rect_filled(r, 1.0, pal.sel_bg);
        }
        painter.rect_stroke(
            r,
            1.0,
            Stroke::new(1.0_f32, if resp.hovered() { pal.bright } else { pal.dim }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            label,
            ui_bold_font(m),
            if resp.hovered() { pal.sel_fg } else { pal.fg },
        );
        if resp.clicked() {
            acts.push(Act::PrintCopies(delta));
        }
    }

    let pages_label_x = copies_box.right() + 4.0 + step_w * 2.0 + 4.0 + 24.0;
    let pages_label = format!("Pages 1-{}", st.total_pages);
    let pages_label_w = text_width(painter, &pages_label, &font, pal.fg);
    painter.text(
        Pos2::new(pages_label_x, cy),
        Align2::LEFT_CENTER,
        &pages_label,
        font.clone(),
        pal.fg,
    );
    let pages_box = Rect::from_min_size(
        Pos2::new(pages_label_x + pages_label_w + 12.0, fields_y),
        Vec2::new(
            (inner.right() - (pages_label_x + pages_label_w + 12.0)).max(90.0),
            field_h,
        ),
    );
    painter.rect_stroke(
        pages_box,
        1.0,
        Stroke::new(
            1.0_f32,
            if st.focus == PrintFocus::Pages { pal.bright } else { pal.dim },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(pages_box.left() + 10.0, pages_box.center().y),
        Align2::LEFT_CENTER,
        if st.pages.is_empty() {
            "All".to_string()
        } else {
            st.pages.clone()
        },
        font.clone(),
        if st.pages.is_empty() { pal.dim } else { pal.fg },
    );
    if ui
        .interact(pages_box, Id::new("print-pages-field"), Sense::click())
        .clicked()
    {
        acts.push(Act::PrintFocus(PrintFocus::Pages));
    }

    let opt_y0 = fields_y + field_h + 10.0;
    let active_printer = st.printers.get(st.sel);
    let duplex_val = if let Some(pr) = active_printer {
        if pr.capabilities.duplex_choices.is_empty() {
            None
        } else if st.duplex_idx == 0 {
            Some("Printer default".to_string())
        } else {
            pr.capabilities
                .duplex_choices
                .get(st.duplex_idx - 1)
                .map(|c| c.label.clone())
        }
    } else {
        None
    };
    let source_val = if let Some(pr) = active_printer {
        if pr.capabilities.source_choices.is_empty() {
            None
        } else if st.source_idx == 0 {
            Some("Printer default".to_string())
        } else {
            pr.capabilities
                .source_choices
                .get(st.source_idx - 1)
                .map(|c| c.label.clone())
        }
    } else {
        None
    };
    for (oi, (label, val_opt, focus, id, act)) in [
        (
            "Duplex",
            duplex_val,
            PrintFocus::Duplex,
            "print-duplex",
            Act::PrintDuplex(1),
        ),
        (
            "Paper source",
            source_val,
            PrintFocus::Source,
            "print-source",
            Act::PrintSource(1),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = opt_y0 + oi as f32 * opt_step;
        let r = Rect::from_min_size(Pos2::new(inner.left(), ry), Vec2::new(inner.width(), ui_row_h(m)));
        let active = st.focus == focus;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let enabled = val_opt.is_some();
        let fg = if active {
            pal.sel_fg
        } else if enabled {
            pal.fg
        } else {
            pal.dim
        };
        let shown = match val_opt {
            Some(v) => format!("< {} >", v),
            None => "Not offered by printer".to_string(),
        };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            label,
            font.clone(),
            fg,
        );
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            shown,
            font.clone(),
            fg,
        );
        let resp = ui.interact(r, Id::new(id), Sense::click());
        if resp.clicked() {
            if enabled {
                acts.push(act);
            } else {
                acts.push(Act::PrintFocus(focus));
            }
        }
    }

    let mut info_y = opt_y0 + opt_step * 2.0 + 8.0;
    if !st.message.is_empty() {
        let color = if st.message_error { pal.bright } else { pal.dim };
        let msg = painter.layout(st.message.clone(), font.clone(), color, inner.width());
        let mh = msg.size().y;
        if info_y + mh < button_y - 6.0 {
            painter.galley(Pos2::new(inner.left(), info_y), msg, color);
        }
        info_y += mh + 4.0;
    }
    let note = "Printed as shown in Print Preview; paper size and margins come from Page Setup.";
    let note_g = painter.layout(note.to_owned(), font.clone(), pal.dim, inner.width());
    if info_y + note_g.size().y < button_y - 8.0 {
        painter.galley(Pos2::new(inner.left(), info_y), note_g, pal.dim);
    }

    let print_w = ui_button_width(painter, m, "Enter", "Print");
    let cancel_w = ui_button_width(painter, m, "Esc", "Cancel");
    let bx = inner.center().x - (print_w + cancel_w + UI_BTN_GAP) * 0.5;
    let right = draw_key_button(
        ui,
        painter,
        m,
        pal,
        bx,
        button_y,
        "Enter",
        "Print",
        "print-go",
        Act::PrintNow,
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        right + UI_BTN_GAP,
        button_y,
        "Esc",
        "Cancel",
        "print-cancel",
        Act::PrintClose,
        acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "printer"),
            ("Tab", "field"),
            ("Lt / Rt", "option"),
        ],
    );
}

pub(super) fn adjust_table_create(st: &mut TableCreateState, row: usize, delta: i32) {
    match row {
        0 => st.cols = (st.cols as i32 + delta).clamp(1, 10) as usize,
        1 => st.rows = (st.rows as i32 + delta).clamp(1, 50) as usize,
        2 => st.borders = !st.borders,
        3 => st.header_rule = !st.header_rule,
        _ => {}
    }
}

pub(super) fn draw_table_create(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &TableCreateState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Create Table", 640.0, 360.0);
    let font = ui_font(m);
    let labels = ["Columns", "Rows", "Grid lines", "Header rule"];
    let values = [
        format!("{}", st.cols),
        format!("{}", st.rows),
        if st.borders { "On".to_string() } else { "Off".to_string() },
        if st.header_rule { "On".to_string() } else { "Off".to_string() },
    ];
    let row_step = ui_row_step(m);
    let row_h = ui_row_h(m);
    let mut y = inner.top();
    for i in 0..4 {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == st.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            labels[i],
            font.clone(),
            color,
        );
        let value = format!("< {} >", values[i]);
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            &value,
            font.clone(),
            color,
        );
        let resp = ui.interact(r, Id::new(("tblcreate", i)), Sense::click());
        if resp.clicked() {
            let delta = if let Some(pos) = resp.interact_pointer_pos() {
                if pos.x < r.right() - 100.0 && pos.x > r.center().x {
                    -1
                } else {
                    1
                }
            } else {
                1
            };
            acts.push(Act::TableCreateAdjust(i, delta));
        }
        y += row_step;
    }
    let button_y = ui_button_y(rect, m);
    painter.text(
        Pos2::new(inner.left(), button_y - ui_row_h(m) - 8.0),
        Align2::LEFT_TOP,
        "Tab moves to the next cell; Tab in the last cell adds a row.",
        font,
        pal.dim,
    );
    let x_next = draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.left(),
        button_y,
        "Enter",
        "Create",
        "tblcreate-ok",
        Act::TableCreateConfirm,
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        x_next + UI_BTN_GAP,
        button_y,
        "Esc",
        "Cancel",
        "tblcreate-cancel",
        Act::OverlayClose,
        acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "row"),
            ("Lt / Rt", "edit"),
        ],
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw_table_edit(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let Some(table) = doc.current_table() else {
        return;
    };
    let cur = doc.cursor;
    let addr = Table::cell_address(cur.row, cur.col);
    let title = format!(
        "Table Edit - Cell {} (Row {} of {}, Col {} of {})",
        addr,
        cur.row + 1,
        table.rows.len(),
        cur.col + 1,
        table.cols
    );
    let (rect, inner) = panel(painter, geo.screen, m, pal, &title, 640.0, 460.0);
    let font = ui_font(m);
    let list_bottom = rect.bottom() - 40.0;
    let row_step = ((list_bottom - inner.top()) / 14.0)
        .min(ui_row_step(m))
        .max(19.0);
    let row_h = (row_step - 2.0).max(17.0).min(ui_row_h(m));
    let align_label = match table.rows[cur.row][cur.col].align {
        Align::Left => "Left",
        Align::Center => "Center",
        Align::Right => "Right",
        Align::Full => "Full",
    };
    let borders_label = match (table.borders, table.header_rule, table.horizontal_only) {
        (true, true, true) => "Horizontal rules",
        (true, true, false) => "Grid + Header",
        (true, false, false) => "Grid only",
        (true, false, true) => "Horizontal rules",
        (false, _, _) => "No borders",
    };
    let hdr_shade_label = if table.header_shade { "On" } else { "Off" };
    let row_shaded = table
        .rows
        .get(cur.row)
        .is_some_and(|r| !r.is_empty() && r.iter().all(|c| c.shade));
    let row_shade_label = if row_shaded { "On" } else { "Off" };
    let row_rules_label = match table
        .rows
        .get(cur.row)
        .and_then(|r| r.first())
        .map(|c| (c.top_rule, c.bottom_rule))
    {
        Some((true, false)) => "Top",
        Some((false, true)) => "Bottom",
        Some((true, true)) => "Top + Bottom",
        _ => "None",
    };
    let width_pct = table.col_width_percent(cur.col);
    let items: [(&str, Option<String>); 14] = [
        ("Insert Row Above", None),
        ("Insert Row Below", None),
        ("Delete Row", None),
        ("Insert Column Left", None),
        ("Insert Column Right", None),
        ("Delete Column", None),
        ("Column Width", Some(format!("< {}% >", width_pct))),
        ("Equalize Columns", None),
        ("Cell Alignment", Some(format!("< {} >", align_label))),
        ("Borders", Some(format!("< {} >", borders_label))),
        ("Header Shading", Some(format!("< {} >", hdr_shade_label))),
        ("Row Shading", Some(format!("< {} >", row_shade_label))),
        ("Row Rules", Some(format!("< {} >", row_rules_label))),
        ("Delete Table", None),
    ];
    let mut y = inner.top();
    for (i, (label, val)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            color,
        );
        if let Some(v) = val {
            painter.text(
                Pos2::new(r.right() - 12.0, r.center().y),
                Align2::RIGHT_CENTER,
                v,
                font.clone(),
                color,
            );
        }
        let resp = ui.interact(r, Id::new(("tbledit", i)), Sense::click());
        if resp.clicked() {
            let delta = if val.is_some() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if pos.x < r.right() - 100.0 && pos.x > r.center().x {
                        -1
                    } else {
                        1
                    }
                } else {
                    1
                }
            } else {
                0
            };
            acts.push(Act::TableEditAct(i, delta));
        }
        y += row_step;
    }
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "pick"),
            ("Lt / Rt", "edit"),
            ("Enter", "apply"),
            ("Esc", "close"),
        ],
    );
}

pub(super) fn elide_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 3 {
        return s.chars().take(max_chars).collect();
    }
    let mut out: String = s.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

pub(super) fn hf_slot_ref(doc: &Doc, slot: usize) -> &model::HeaderFooter {
    match slot {
        0 => &doc.header_a,
        1 => &doc.header_b,
        2 => &doc.footer_a,
        _ => &doc.footer_b,
    }
}

pub(super) fn hf_slot_mut(doc: &mut Doc, slot: usize) -> &mut model::HeaderFooter {
    match slot {
        0 => &mut doc.header_a,
        1 => &mut doc.header_b,
        2 => &mut doc.footer_a,
        _ => &mut doc.footer_b,
    }
}

pub(super) fn draw_header_footer(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &HeaderFooterState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Headers / Footers", 680.0, 430.0);
    let font = ui_font(m);
    let slot_names = ["Header A", "Header B", "Footer A", "Footer B"];
    let hf = hf_slot_ref(doc, st.slot);
    let align_name = match hf.align {
        Align::Center => "Center",
        Align::Right => "Right",
        _ => "Left",
    };
    let rows: [(&str, String); 6] = [
        ("Slot", format!("< {} >", slot_names[st.slot.min(3)])),
        ("Pages", format!("< {} >", hf.pages.name())),
        ("Alignment", format!("< {} >", align_name)),
        ("Text", hf.text.clone()),
        ("Suppress Headers P1", format!("< {} >", if doc.suppress_header_first { "Yes" } else { "No" })),
        ("Suppress Footers P1", format!("< {} >", if doc.suppress_footer_first { "Yes" } else { "No" })),
    ];
    let row_step = ui_row_step(m);
    let row_h = ui_row_h(m);
    let mut y = inner.top();
    for (i, (label, val)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == st.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            color,
        );
        if i == 3 {
            let box_x = r.left() + 92.0;
            let max_chars = {
                let cw = (font.size * 0.6).max(1.0);
                ((r.right() - 12.0 - box_x - 12.0) / cw).floor().max(8.0) as usize
            };
            let shown = elide_chars(val, max_chars);
            let box_rect = Rect::from_min_size(
                Pos2::new(box_x, r.top() + 1.0),
                Vec2::new(r.right() - 12.0 - box_x, r.height() - 2.0),
            );
            painter.rect_stroke(box_rect, 0.0, Stroke::new(1.0_f32, color), egui::StrokeKind::Inside);
            painter.text(
                Pos2::new(box_rect.left() + 8.0, box_rect.center().y),
                Align2::LEFT_CENTER,
                if shown.is_empty() && !active { "(empty)" } else { &shown },
                font.clone(),
                if shown.is_empty() && !active { pal.dim } else { color },
            );
        } else {
            painter.text(
                Pos2::new(r.right() - 12.0, r.center().y),
                Align2::RIGHT_CENTER,
                val,
                font.clone(),
                color,
            );
        }
        let resp = ui.interact(r, Id::new(("hf", i)), Sense::click());
        if resp.clicked() {
            let delta = if i != 3 {
                resp.interact_pointer_pos()
                    .map(|p| if p.x > r.center().x && p.x < r.right() - 100.0 { -1 } else { 1 })
                    .unwrap_or(1)
            } else {
                0
            };
            acts.push(Act::HfAdjust(i, delta));
        }
        y += row_step;
    }
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 52.0),
        Align2::LEFT_TOP,
        "Placeholders: ^B or {page} = page #,  {pages} = total pages",
        font,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "row"),
            ("Lt / Rt", "change"),
            ("Ctrl+D", "clear"),
            ("Esc", "close"),
        ],
    );
}

pub(super) fn draw_page_number(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &PageNumState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Page Numbering", 680.0, 420.0);
    let font = ui_font(m);
    let pn = &doc.page_numbering;
    let rows: [(&str, String); 5] = [
        ("Position", format!("< {} >", pn.position.name())),
        ("Number style", format!("< {} >", pn.style.name())),
        ("Starting page", format!("< {} >", st.start_text)),
        ("Suppress page 1", format!("< {} >", if pn.suppress_first { "Yes" } else { "No" })),
        ("Format", pn.format.clone()),
    ];
    let row_step = ui_row_step(m);
    let row_h = ui_row_h(m);
    let mut y = inner.top();
    for (i, (label, val)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == st.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            color,
        );
        if i == 4 {
            let box_x = r.left() + 160.0;
            let box_rect = Rect::from_min_size(
                Pos2::new(box_x, r.top() + 1.0),
                Vec2::new(r.right() - 12.0 - box_x, r.height() - 2.0),
            );
            painter.rect_stroke(box_rect, 0.0, Stroke::new(1.0_f32, color), egui::StrokeKind::Inside);
            painter.text(
                Pos2::new(box_rect.left() + 8.0, box_rect.center().y),
                Align2::LEFT_CENTER,
                val,
                font.clone(),
                color,
            );
        } else {
            painter.text(
                Pos2::new(r.right() - 12.0, r.center().y),
                Align2::RIGHT_CENTER,
                val,
                font.clone(),
                color,
            );
        }
        let resp = ui.interact(r, Id::new(("pgnum", i)), Sense::click());
        if resp.clicked() {
            let delta = if i != 4 {
                resp.interact_pointer_pos()
                    .map(|p| if p.x > r.center().x && p.x < r.right() - 100.0 { -1 } else { 1 })
                    .unwrap_or(1)
            } else {
                0
            };
            acts.push(Act::PgNumAdjust(i, delta));
        }
        y += row_step;
    }
    let p1 = if pn.position == PageNumPos::None || pn.suppress_first {
        "(hidden)".to_string()
    } else {
        pn.format_for_page(0, 4)
    };
    let p2 = if pn.position == PageNumPos::None {
        "(hidden)".to_string()
    } else {
        pn.format_for_page(1, 4)
    };
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 76.0),
        Align2::LEFT_TOP,
        format!("Preview (of 4):  Page 1: \"{}\"   Page 2: \"{}\"", p1, p2),
        font.clone(),
        pal.bright,
    );
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 52.0),
        Align2::LEFT_TOP,
        "Format tokens: # = page #,  {pages} = total pages",
        font,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "row"),
            ("Lt / Rt", "change"),
            ("Enter / Esc", "close"),
        ],
    );
}

pub(super) fn tab_adjust_pos(st: &mut TabSetState, delta: i32) {
    if let Some(stop) = st.stops.get_mut(st.sel) {
        let old = stop.pos_in;
        stop.pos_in = ((old + delta as f32 * 0.25) * 4.0).round() / 4.0;
        stop.pos_in = stop.pos_in.clamp(0.25, 10.0);
        let kept_pos = stop.pos_in;
        let kept_kind = stop.kind;
        let kept_leader = stop.leader;
        st.stops.sort_by(|a, b| a.pos_in.partial_cmp(&b.pos_in).unwrap_or(std::cmp::Ordering::Equal));
        if let Some(idx) = st.stops.iter().position(|s| {
            (s.pos_in - kept_pos).abs() < 0.01 && s.kind == kept_kind && s.leader == kept_leader
        }) {
            st.sel = idx;
        }
    }
}

pub(super) fn tab_cycle_kind(st: &mut TabSetState) {
    if let Some(stop) = st.stops.get_mut(st.sel) {
        let all = TabKind::ALL;
        let idx = all.iter().position(|&k| k == stop.kind).unwrap_or(0);
        stop.kind = all[(idx + 1) % all.len()];
    }
}

pub(super) fn tab_cycle_leader(st: &mut TabSetState) {
    if let Some(stop) = st.stops.get_mut(st.sel) {
        let all = TabLeader::ALL;
        let idx = all.iter().position(|&l| l == stop.leader).unwrap_or(0);
        stop.leader = all[(idx + 1) % all.len()];
    }
}

pub(super) fn tab_add_stop(st: &mut TabSetState) {
    let base = st.stops.last().map(|s| s.pos_in + 0.5).unwrap_or(0.5).min(8.0);
    st.stops.push(TabStop {
        pos_in: (base * 4.0).round() / 4.0,
        kind: TabKind::Left,
        leader: TabLeader::None,
    });
    st.stops.sort_by(|a, b| a.pos_in.partial_cmp(&b.pos_in).unwrap_or(std::cmp::Ordering::Equal));
    st.sel = st.stops.len().saturating_sub(1);
}

pub(super) fn tab_delete_stop(st: &mut TabSetState) {
    if !st.stops.is_empty() && st.sel < st.stops.len() {
        st.stops.remove(st.sel);
        st.sel = st.sel.min(st.stops.len().saturating_sub(1));
    }
}

pub(super) fn draw_tab_set(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &TabSetState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Tab Set", 680.0, 450.0);
    let font = ui_font(m);
    let ruler_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), 38.0));
    painter.rect_filled(ruler_rect, 0.0, pal.sel_bg);
    let max_in = 7.0_f32;
    for half in 0..=14 {
        let pos_in = half as f32 * 0.5;
        let rx = ruler_rect.left() + 12.0 + (pos_in / max_in) * (ruler_rect.width() - 24.0);
        let is_inch = half % 2 == 0;
        let tick_h = if is_inch { 10.0 } else { 5.0 };
        painter.line_segment(
            [
                Pos2::new(rx, ruler_rect.bottom() - tick_h),
                Pos2::new(rx, ruler_rect.bottom()),
            ],
            Stroke::new(1.0_f32, pal.sel_fg),
        );
        if is_inch {
            painter.text(
                Pos2::new(rx, ruler_rect.top() + 3.0),
                Align2::CENTER_TOP,
                format!("{}\"", half / 2),
                font.clone(),
                pal.sel_fg,
            );
        }
    }
    for (i, stop) in st.stops.iter().enumerate() {
        if stop.pos_in <= max_in + 0.01 {
            let rx = ruler_rect.left() + 12.0 + (stop.pos_in / max_in) * (ruler_rect.width() - 24.0);
            let marker = format!(
                "{}{}",
                stop.kind.short_char(),
                if stop.leader == TabLeader::None { "" } else { stop.leader.code() }
            );
            let marker_font = if i == st.sel {
                ui_bold_font(m)
            } else {
                font.clone()
            };
            painter.text(
                Pos2::new(rx, ruler_rect.center().y),
                Align2::CENTER_CENTER,
                marker,
                marker_font,
                pal.sel_fg,
            );
        }
    }

    let button_y = ui_button_y(rect, m);
    let row_top_y = button_y - ui_btn_h(m) - 6.0;
    let list_top = ruler_rect.bottom() + 10.0;
    let list_h = (row_top_y - list_top - 8.0).max(60.0);
    let vis = 7usize;
    let row_h = (list_h / vis as f32)
        .clamp(ui_row_h(m), ui_row_h(m) + 4.0);
    if st.stops.is_empty() {
        painter.text(
            Pos2::new(inner.left() + 12.0, list_top + 12.0),
            Align2::LEFT_TOP,
            "(no tab stops)",
            font.clone(),
            pal.dim,
        );
    } else {
        for (vi, idx) in (st.scroll..st.stops.len()).take(vis).enumerate() {
            let stop = st.stops[idx];
            let r = Rect::from_min_size(
                Pos2::new(inner.left(), list_top + vi as f32 * row_h),
                Vec2::new(inner.width(), row_h - 2.0),
            );
            let active = idx == st.sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            let color = if active { pal.sel_fg } else { pal.fg };
            let txt = format!(
                "{:>5.2}\"    {:8}  Leader: {}",
                stop.pos_in,
                stop.kind.name(),
                stop.leader.name()
            );
            painter.text(
                Pos2::new(r.left() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                txt,
                font.clone(),
                color,
            );
            if ui.interact(r, Id::new(("tabstop", idx)), Sense::click()).clicked() {
                acts.push(Act::TabSetSelect(idx));
            }
        }
    }

    let row_a = [
        ("A", "Add", Act::TabSetAdd),
        ("D", "Del", Act::TabSetDelete),
        ("T", "Align", Act::TabSetKind),
        ("L", "Leader", Act::TabSetLeader),
        ("R", "Reset", Act::TabSetReset),
    ];
    let row_b = [
        ("C", "Clear", Act::TabSetClear),
        ("Enter", "Apply", Act::TabSetApply),
    ];
    let mut x = inner.left();
    for (k, lbl, act) in row_a {
        x = draw_key_button(
            ui,
            painter,
            m,
            pal,
            x,
            row_top_y,
            k,
            lbl,
            ("tabbtn", k),
            act,
            acts,
        ) + UI_BTN_GAP;
    }
    let mut x = inner.left();
    for (k, lbl, act) in row_b {
        x = draw_key_button(
            ui,
            painter,
            m,
            pal,
            x,
            button_y,
            k,
            lbl,
            ("tabbtn", k),
            act,
            acts,
        ) + UI_BTN_GAP;
    }
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "pick"),
            ("Lt / Rt", "0.25\""),
            ("Esc", "close"),
        ],
    );
}

pub(super) fn draw_footnote(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &FootnoteState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let font = ui_font(m);
    let button_y_base = |rect: Rect| ui_button_y(rect, m);
    match &st.mode {
        FootnoteMode::Edit { id, display_num, text } => {
            let title = if id.is_some() {
                format!("Edit Footnote {}", display_num)
            } else {
                format!("Insert Footnote {}", display_num)
            };
            let (rect, inner) = panel(painter, geo.screen, m, pal, &title, 660.0, 330.0);
            let button_y = button_y_base(rect);
            let box_rect = Rect::from_min_max(
                inner.min,
                Pos2::new(inner.right(), button_y - 12.0),
            );
            painter.rect_filled(box_rect, 0.0, pal.sel_bg);
            let char_w = (font.size * 0.6).max(1.0);
            let max_chars = ((box_rect.width() - 24.0) / char_w).floor().max(16.0) as usize;
            let mut y = box_rect.top() + 10.0;
            let shown = if text.is_empty() { "_" } else { text.as_str() };
            for raw in shown.split('\n') {
                let mut rest = raw;
                loop {
                    let take = rest.chars().count().min(max_chars);
                    let chunk: String = rest.chars().take(take).collect();
                    let byte_len = chunk.len();
                    painter.text(
                        Pos2::new(box_rect.left() + 12.0, y),
                        Align2::LEFT_TOP,
                        &chunk,
                        font.clone(),
                        pal.sel_fg,
                    );
                    y += font.size * 1.4;
                    if y > box_rect.bottom() - font.size {
                        break;
                    }
                    if byte_len >= rest.len() {
                        break;
                    }
                    rest = &rest[byte_len..];
                }
            }
            let x2 = draw_key_button(
                ui,
                painter,
                m,
                pal,
                inner.left(),
                button_y,
                "Enter",
                "Save",
                ("fn", "save"),
                Act::FnSave,
                acts,
            );
            if let Some(fid) = *id {
                draw_key_button(
                    ui,
                    painter,
                    m,
                    pal,
                    x2 + UI_BTN_GAP,
                    button_y,
                    "Ctrl+D",
                    "Delete",
                    ("fn", "del"),
                    Act::FnDelete(fid),
                    acts,
                );
            }
            footer_hint(
                painter,
                rect,
                m,
                pal,
                &[
                    ("Shift+Enter", "newline"),
                    ("Esc", "cancel"),
                ],
            );
        }
        FootnoteMode::List { sel } => {
            let (rect, inner) = panel(painter, geo.screen, m, pal, "Footnotes & Options", 680.0, 450.0);
            let order = doc.footnote_order();
            let nums = doc.footnote_display_numbers();
            let row_h = ui_row_h(m);
            let button_y = button_y_base(rect);
            let ostep = ui_row_h(m);
            let opt_top = button_y - 12.0 - 4.0 * ostep;
            painter.line_segment(
                [Pos2::new(inner.left(), opt_top - 6.0), Pos2::new(inner.right(), opt_top - 6.0)],
                Stroke::new(1.0_f32, pal.dim),
            );
            let mut y = inner.top();
            if order.is_empty() {
                painter.text(
                    Pos2::new(inner.left() + 12.0, y),
                    Align2::LEFT_TOP,
                    "(no footnotes yet)",
                    font.clone(),
                    pal.dim,
                );
            } else {
                for (i, (fid, _)) in order.iter().enumerate() {
                    if y + row_h > opt_top - 12.0 {
                        break;
                    }
                    let r = Rect::from_min_size(
                        Pos2::new(inner.left(), y),
                        Vec2::new(inner.width(), row_h),
                    );
                    let active = *sel == i;
                    if active {
                        painter.rect_filled(r, 0.0, pal.sel_bg);
                    }
                    let color = if active { pal.sel_fg } else { pal.fg };
                    let lbl = nums.get(fid).map(|s| s.as_str()).unwrap_or("1");
                    let body = doc
                        .footnote_by_id(*fid)
                        .map(|f| f.text.replace('\n', " "))
                        .unwrap_or_default();
                    let max_chars = ((r.width() - 24.0) / (font.size * 0.6).max(1.0)).floor().max(12.0) as usize;
                    let line = elide_chars(&format!("{}. {}", lbl, body), max_chars);
                    painter.text(
                        Pos2::new(r.left() + 12.0, r.center().y),
                        Align2::LEFT_CENTER,
                        line,
                        font.clone(),
                        color,
                    );
                    let resp = ui.interact(r, Id::new(("fnrow", i)), Sense::click());
                    if resp.clicked() {
                        if active {
                            acts.push(Act::FnOpenEdit(Some(*fid)));
                        } else {
                            acts.push(Act::FnSelect(i));
                        }
                    }
                    y += row_h + 2.0;
                }
            }
            let fo = &doc.footnote_opts;
            let opts: [(&str, String); 4] = [
                ("Start #", format!("< {} >", fo.start_num)),
                ("Style", format!("< {} >", fo.style.short_name())),
                ("Restart each page", format!("< {} >", if fo.restart_each_page { "Yes" } else { "No" })),
                ("Separator rule", format!("< {} >", fo.rule.name())),
            ];
            let mut oy = opt_top;
            for (oi, (label, val)) in opts.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(inner.left(), oy),
                    Vec2::new(inner.width(), ostep - 2.0),
                );
                let active = *sel == order.len() + oi;
                if active {
                    painter.rect_filled(r, 0.0, pal.sel_bg);
                }
                let color = if active { pal.sel_fg } else { pal.fg };
                painter.text(
                    Pos2::new(r.left() + 12.0, r.center().y),
                    Align2::LEFT_CENTER,
                    *label,
                    font.clone(),
                    color,
                );
                painter.text(
                    Pos2::new(r.right() - 12.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    val,
                    font.clone(),
                    color,
                );
                if ui.interact(r, Id::new(("fnopt", oi)), Sense::click()).clicked() {
                    acts.push(Act::FnOptAdjust(oi, 1));
                }
                oy += ostep;
            }
            let x2 = draw_key_button(
                ui,
                painter,
                m,
                pal,
                inner.left(),
                button_y,
                "N",
                "New",
                ("fnl", "n"),
                Act::FnOpenEdit(None),
                acts,
            );
            if let Some(&(fid, _)) = order.get(*sel) {
                let x3 = draw_key_button(
                    ui,
                    painter,
                    m,
                    pal,
                    x2 + UI_BTN_GAP,
                    button_y,
                    "G",
                    "GoTo",
                    ("fnl", "g"),
                    Act::FnGoTo(fid),
                    acts,
                );
                draw_key_button(
                    ui,
                    painter,
                    m,
                    pal,
                    x3 + UI_BTN_GAP,
                    button_y,
                    "D",
                    "Del",
                    ("fnl", "d"),
                    Act::FnDelete(fid),
                    acts,
                );
            }
            footer_hint(
                painter,
                rect,
                m,
                pal,
                &[
                    ("Enter", "edit"),
                    ("Esc", "close"),
                ],
            );
        }
    }
}

pub(super) fn blank_doc_style(name: &str) -> DocStyle {
    DocStyle {
        name: name.to_string(),
        font: None,
        size: None,
        bold: false,
        underline: false,
        double_underline: false,
        italic: false,
        small_caps: false,
        strikeout: false,
        redline: false,
        color: model::PrintColor::Default,
        align: None,
        indent: None,
        space_after: None,
        page_break_before: false,
    }
}

pub(super) fn adjust_style_draft(d: &mut DocStyle, sel: usize, delta: i32) {
    match sel {
        1 => {
            let n = theme::URW_FACES.len() as i32 + 1;
            let cur = d.font.map(|i| i as i32 + 1).unwrap_or(0);
            let next = (cur + delta).rem_euclid(n);
            d.font = if next == 0 { None } else { Some((next - 1) as usize) };
        }
        2 => {
            let n = FONT_SIZES.len() as i32 + 1;
            let cur = d
                .size
                .and_then(|s| FONT_SIZES.iter().position(|&v| v == s).map(|i| i as i32 + 1))
                .unwrap_or(0);
            let next = (cur + delta).rem_euclid(n);
            d.size = if next == 0 { None } else { Some(FONT_SIZES[(next - 1) as usize]) };
        }
        3 => d.bold = !d.bold,
        4 => d.italic = !d.italic,
        5 => d.underline = !d.underline,
        6 => d.double_underline = !d.double_underline,
        7 => d.small_caps = !d.small_caps,
        8 => d.strikeout = !d.strikeout,
        9 => d.redline = !d.redline,
        10 => {
            let all = model::PrintColor::ALL;
            let cur = all.iter().position(|&c| c == d.color).unwrap_or(0) as i32;
            d.color = all[(cur + delta).rem_euclid(all.len() as i32) as usize];
        }
        11 => {
            let order: [Option<Align>; 5] = [
                None,
                Some(Align::Left),
                Some(Align::Center),
                Some(Align::Right),
                Some(Align::Full),
            ];
            let cur = order.iter().position(|&a| a == d.align).unwrap_or(0) as i32;
            d.align = order[(cur + delta).rem_euclid(5) as usize];
        }
        12 => {
            let next = (d.indent.unwrap_or(0) as i32 + delta * 5).clamp(0, 40) as u16;
            d.indent = if next == 0 { None } else { Some(next) };
        }
        13 => {
            let next = (d.space_after.unwrap_or(0) as i32 + delta).clamp(0, 16) as u8;
            d.space_after = if next == 0 { None } else { Some(next) };
        }
        14 => d.page_break_before = !d.page_break_before,
        _ => {}
    }
}

pub(super) fn draw_styles(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &StylesState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let font = ui_font(m);
    let button_y = |rect: Rect| ui_button_y(rect, m);
    match &st.mode {
        StylesMode::List { sel } => {
            let (rect, inner) = panel(painter, geo.screen, m, pal, "Styles (Alt+F8)", 680.0, 440.0);
            let cur_style = doc.paras.get(doc.cursor.p).and_then(|p| p.style_name.as_deref());
            let row_step = ui_row_step(m);
            let row_h = ui_row_h(m);
            let by = button_y(rect);
            let mut y = inner.top();
            for (i, s) in doc.styles.iter().enumerate() {
                if y + row_h > by - 10.0 {
                    break;
                }
                let r = Rect::from_min_size(
                    Pos2::new(inner.left(), y),
                    Vec2::new(inner.width(), row_h),
                );
                let active = *sel == i;
                if active {
                    painter.rect_filled(r, 0.0, pal.sel_bg);
                }
                let color = if active { pal.sel_fg } else { pal.fg };
                let mark = if cur_style == Some(s.name.as_str()) { "* " } else { "  " };
                painter.text(
                    Pos2::new(r.left() + 12.0, r.center().y),
                    Align2::LEFT_CENTER,
                    format!("{}{}", mark, s.name),
                    font.clone(),
                    color,
                );
                let sum_col_w = r.width() * 0.48;
                let max_sum = ((sum_col_w) / (font.size * 0.6).max(1.0)).floor().max(10.0) as usize;
                let sum = elide_chars(&s.summary(), max_sum);
                painter.text(
                    Pos2::new(r.right() - 12.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    sum,
                    font.clone(),
                    if active { pal.sel_fg } else { pal.dim },
                );
                let resp = ui.interact(r, Id::new(("style_row", i)), Sense::click());
                if resp.clicked() {
                    if active {
                        acts.push(Act::StyleApply(s.name.clone()));
                    } else {
                        acts.push(Act::StyleSelect(i));
                    }
                }
                y += row_step;
            }
            let mut x = inner.left();
            if let Some(s) = doc.styles.get(*sel) {
                x = draw_key_button(
                    ui, painter, m, pal, x, by, "Enter", "Apply", ("st", "a"),
                    Act::StyleApply(s.name.clone()), acts,
                ) + UI_BTN_GAP;
                x = draw_key_button(
                    ui, painter, m, pal, x, by, "E", "Edit", ("st", "e"),
                    Act::StyleEdit(s.name.clone()), acts,
                ) + UI_BTN_GAP;
                x = draw_key_button(
                    ui, painter, m, pal, x, by, "D", "Del", ("st", "d"),
                    Act::StyleDelete(s.name.clone()), acts,
                ) + UI_BTN_GAP;
            }
            x = draw_key_button(
                ui, painter, m, pal, x, by, "N", "New", ("st", "n"),
                Act::StyleNew, acts,
            ) + UI_BTN_GAP;
            draw_key_button(
                ui, painter, m, pal, x, by, "C", "Clear", ("st", "c"),
                Act::StyleClear, acts,
            );
            footer_hint(
                painter,
                rect,
                m,
                pal,
                &[
                    ("Up / Dn", "choose"),
                    ("Esc", "close"),
                ],
            );
        }
        StylesMode::Edit { draft, sel, orig_name } => {
            let title = if orig_name.is_some() { "Edit Style" } else { "New Style" };
            let (rect, inner) = panel(painter, geo.screen, m, pal, title, 660.0, 450.0);
            let by = button_y(rect);
            let font_name = draft
                .font
                .map(|i| theme::URW_FACES[i.min(theme::URW_FACES.len() - 1)].wp_name)
                .unwrap_or("Base Font");
            let size_str = draft.size.map(|s| format!("{}pt", s)).unwrap_or_else(|| "Base Size".to_string());
            let align_str = match draft.align {
                None => "Inherit",
                Some(Align::Left) => "Left",
                Some(Align::Center) => "Center",
                Some(Align::Right) => "Right",
                Some(Align::Full) => "Full",
            };
            let yn = |b: bool| if b { "Yes" } else { "No" };
            let rows: [(&str, String); 15] = [
                ("Name", draft.name.clone()),
                ("Font", format!("< {} >", font_name)),
                ("Size", format!("< {} >", size_str)),
                ("Bold", format!("< {} >", yn(draft.bold))),
                ("Italic", format!("< {} >", yn(draft.italic))),
                ("Underline", format!("< {} >", yn(draft.underline))),
                ("Double Underline", format!("< {} >", yn(draft.double_underline))),
                ("Small Caps", format!("< {} >", yn(draft.small_caps))),
                ("Strikeout", format!("< {} >", yn(draft.strikeout))),
                ("Redline", format!("< {} >", yn(draft.redline))),
                ("Print Color", format!("< {} >", draft.color.name())),
                ("Alignment", format!("< {} >", align_str)),
                ("Indent", format!("< {} >", draft.indent.unwrap_or(0))),
                ("Space After (1/4 ln)", format!("< {} >", draft.space_after.unwrap_or(0))),
                ("Page Break Before", format!("< {} >", yn(draft.page_break_before))),
            ];
            let row_step = ((by - 8.0 - inner.top()) / 15.0)
                .min(ui_row_step(m))
                .max(16.0);
            let row_h = (row_step - 2.0).max(16.0);
            let mut y = inner.top();
            for (i, (label, val)) in rows.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(inner.left(), y),
                    Vec2::new(inner.width(), row_h),
                );
                let active = *sel == i;
                if active {
                    painter.rect_filled(r, 0.0, pal.sel_bg);
                }
                let color = if active { pal.sel_fg } else { pal.fg };
                painter.text(
                    Pos2::new(r.left() + 12.0, r.center().y),
                    Align2::LEFT_CENTER,
                    *label,
                    font.clone(),
                    color,
                );
                painter.text(
                    Pos2::new(r.right() - 12.0, r.center().y),
                    Align2::RIGHT_CENTER,
                    val,
                    font.clone(),
                    color,
                );
                if ui.interact(r, Id::new(("stedit", i)), Sense::click()).clicked() {
                    acts.push(Act::StyleEditAdjust(i, 1));
                }
                y += row_step;
            }
            let x2 = draw_key_button(
                ui, painter, m, pal, inner.left(), by, "Enter", "Save", ("ste", "s"),
                Act::StyleEditSave, acts,
            );
            draw_key_button(
                ui, painter, m, pal, x2 + UI_BTN_GAP, by, "Esc", "Back", ("ste", "b"),
                Act::StyleBackToList, acts,
            );
            footer_hint(
                painter,
                rect,
                m,
                pal,
                &[
                    ("Up / Dn", "row"),
                    ("Lt / Rt", "change"),
                ],
            );
        }
    }
}

pub(super) fn build_table_of_contents(
    doc: &mut Doc,
    ctx: &egui::Context,
    title: &str,
) -> Result<(usize, usize), &'static str> {
    if doc.toc_headings().is_empty() {
        return Err("No headings found - apply Heading 1/2/3 or Outline levels first");
    }
    let title_text = {
        let t = title.trim();
        if t.is_empty() {
            "Contents".to_string()
        } else {
            t.to_string()
        }
    };
    doc.begin_action();
    let existing = doc.remove_toc();
    let at = if let Some(idx) = existing {
        idx
    } else if doc.cursor.c > 0 && !doc.is_in_table() {
        doc.split_paragraph();
        doc.cursor.p
    } else {
        doc.cursor.p
    };
    let headings = doc.toc_headings();
    doc.ensure_toc_tab_stop();
    let (entries, heading_indices) = doc.insert_toc_block(&title_text, &headings, at);
    let doc_name = doc.name.clone();
    let preview = crate::preview::build(ctx, doc, &doc_name);
    let pages: Vec<usize> = heading_indices
        .iter()
        .map(|&hi| preview.page_for_pos(Pos::new(hi, 0)) + 1)
        .collect();
    for (entry, page) in entries.iter().zip(pages.iter()) {
        doc.set_toc_page(*entry, *page);
    }
    doc.dirty = true;
    Ok((at, entries.len()))
}

pub(super) const DINGBAT_COLS: usize = 14;

pub(super) fn pick_dingbat_index(st: &mut DingbatState, codes: &[char], idx: usize) {
    if let Some(&c) = codes.get(idx) {
        st.sel = idx;
        st.typed = c.to_string();
        st.message.clear();
    }
}

pub(super) fn move_dingbat_sel(st: &mut DingbatState, codes: &[char], delta: i32) {
    if codes.is_empty() {
        return;
    }
    let next = (st.sel as i32 + delta).clamp(0, codes.len() as i32 - 1) as usize;
    pick_dingbat_index(st, codes, next);
}

pub(super) fn dingbat_ready_char(st: &DingbatState) -> Option<char> {
    match st.typed.chars().next() {
        Some(c) if theme::is_zapf_dingbat_char(c) => Some(c),
        Some(_) => None,
        None => theme::zapf_dingbat_codes().get(st.sel).copied(),
    }
}

pub(super) fn dingbat_type_char(st: &mut DingbatState, codes: &[char], c: char) {
    st.typed = c.to_string();
    if theme::is_zapf_dingbat_char(c) {
        if let Some(idx) = codes.iter().position(|&x| x == c) {
            st.sel = idx;
        }
        st.message.clear();
    } else {
        st.message = format!(
            "U+{:04X} is not a Zapf Dingbats glyph — pick one or type a font code (a, 4, !)",
            c as u32
        );
    }
}

pub(super) fn draw_dingbat(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &DingbatState,
    acts: &mut Vec<Act>,
) {
    let codes = theme::zapf_dingbat_codes();
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Insert Dingbat", 840.0, 520.0);
    let font = ui_font(m);
    let button_y = ui_button_y(rect, m);
    let rows = (codes.len() + DINGBAT_COLS - 1) / DINGBAT_COLS;
    let side_min = 190.0;
    let grid_avail = (inner.width() - side_min - 18.0).max(180.0);
    let cell_w = (grid_avail / DINGBAT_COLS as f32).floor().clamp(14.0, 40.0);
    let grid_h_avail = (button_y - inner.top() - 8.0).max(120.0);
    let cell_h = (grid_h_avail / rows.max(1) as f32).floor().clamp(15.0, 32.0);
    let ding_family = theme::urw_family(theme::ZAPF_DINGBATS, Style::default());
    let glyph_font = FontId::new((cell_h * 0.62).max(10.0), ding_family.clone());
    for (idx, &code) in codes.iter().enumerate() {
        let col = idx % DINGBAT_COLS;
        let row = idx / DINGBAT_COLS;
        let cell = Rect::from_min_size(
            Pos2::new(
                inner.left() + col as f32 * cell_w,
                inner.top() + row as f32 * cell_h,
            ),
            Vec2::new(cell_w, cell_h),
        );
        let active = idx == st.sel;
        if active {
            painter.rect_filled(cell.shrink(1.0), 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(cell.center().x, cell.center().y),
            Align2::CENTER_CENTER,
            code.to_string(),
            glyph_font.clone(),
            color,
        );
        let resp = ui.interact(cell, Id::new(("dingbat_cell", idx)), Sense::click());
        if resp.clicked() {
            acts.push(Act::DingbatPick(idx));
        }
    }

    let side_x = inner.left() + cell_w * DINGBAT_COLS as f32 + 18.0;
    let side_w = (inner.right() - side_x).max(120.0);
    let preview_h = (side_w * 0.72)
        .clamp(80.0, 150.0)
        .min(inner.height() * 0.38);
    let preview_rect = Rect::from_min_size(
        Pos2::new(side_x, inner.top()),
        Vec2::new(side_w, preview_h),
    );
    painter.rect_filled(preview_rect, 0.0, pal.ui_bg);
    painter.rect_stroke(
        preview_rect,
        0.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    let selected = codes.get(st.sel).copied().unwrap_or('!');
    painter.text(
        preview_rect.center(),
        Align2::CENTER_CENTER,
        selected.to_string(),
        FontId::new((preview_h * 0.58).max(24.0), ding_family.clone()),
        pal.bright,
    );
    let mut y = preview_rect.bottom() + 10.0;
    painter.text(
        Pos2::new(side_x, y),
        Align2::LEFT_TOP,
        format!("Selected: 0x{:02X}", selected as u32),
        font.clone(),
        pal.dim,
    );
    y += ui_row_h(m);
    painter.text(
        Pos2::new(side_x, y),
        Align2::LEFT_TOP,
        "Type a character code:",
        font.clone(),
        pal.fg,
    );
    y += ui_row_h(m);
    let field = Rect::from_min_size(
        Pos2::new(side_x, y),
        Vec2::new(side_w, ui_btn_h(m)),
    );
    painter.rect_filled(field, 0.0, pal.ui_bg);
    painter.rect_stroke(
        field,
        0.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    let typed_char = st.typed.chars().next();
    let typed_valid = typed_char.is_some_and(theme::is_zapf_dingbat_char);
    let field_color = if typed_char.is_none() {
        pal.dim
    } else if typed_valid {
        pal.bright
    } else {
        pal.ui_hotkey
    };
    if let Some(c) = typed_char {
        let field_family = if typed_valid {
            ding_family
        } else {
            theme::mono_family(Style::default())
        };
        painter.text(
            Pos2::new(field.left() + 12.0, field.center().y),
            Align2::LEFT_CENTER,
            c.to_string(),
            FontId::new(font.size, field_family),
            field_color,
        );
    } else {
        painter.text(
            Pos2::new(field.left() + 12.0, field.center().y),
            Align2::LEFT_CENTER,
            "(one character)",
            font.clone(),
            pal.dim,
        );
    }
    y = field.bottom() + 10.0;
    if !st.message.is_empty() {
        let msg_galley = painter.layout(
            st.message.clone(),
            font.clone(),
            pal.ui_hotkey,
            side_w.max(80.0),
        );
        if y + msg_galley.size().y <= button_y - 4.0 {
            painter.galley(Pos2::new(side_x, y), msg_galley, pal.ui_hotkey);
        }
    }
    let x2 = draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.left(),
        button_y,
        "Enter",
        "Insert",
        ("dingbat", "insert"),
        Act::DingbatInsert,
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        x2 + UI_BTN_GAP,
        button_y,
        "Esc",
        "Cancel",
        ("dingbat", "cancel"),
        Act::OverlayClose,
        acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[("Arrows", "pick")],
    );
}

pub(super) fn draw_columns(
    _ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    doc: &Doc,
    _acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Newspaper Columns", 640.0, 340.0);
    let font = ui_font(m);
    let rows = [
        ("Columns", format!("< {} >", doc.columns.clamp(1, 4))),
        (
            "Vertical rule between columns",
            format!("< {} >", if doc.column_rule { "On" } else { "Off" }),
        ),
    ];
    let row_step = ui_row_step(m);
    let row_h = ui_row_h(m);
    let mut y = inner.top();
    for (i, (label, val)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            color,
        );
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            val,
            font.clone(),
            color,
        );
        y += row_step;
    }
    let note = "Columns flow top-to-bottom on each page in Print Preview and PDF export.\nUse Layout > Column Break (Ctrl+Shift+Enter) to start the next column.";
    let note_g = painter.layout(note.to_owned(), font, pal.dim, inner.width());
    let note_y = (rect.bottom() - 42.0 - note_g.size().y).max(y + 8.0);
    painter.galley(Pos2::new(inner.left(), note_y), note_g, pal.dim);
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "pick"),
            ("Lt / Rt", "change"),
            ("Enter / Esc", "close"),
        ],
    );
}

pub(super) fn draw_toc(
    _ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &TocState,
    doc: &Doc,
    _acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Table of Contents", 720.0, 480.0);
    let font = ui_font(m);
    let bold = ui_bold_font(m);
    let title_label = "Title:";
    let tw = text_width(painter, title_label, &font, pal.dim);
    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        title_label,
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.left() + tw + 12.0, inner.top()),
        Align2::LEFT_TOP,
        format!("{}_", st.title),
        bold,
        pal.bright,
    );
    let headings = doc.toc_headings();
    let mut y = inner.top() + ui_row_h(m) + 12.0;
    let bottom_limit = rect.bottom() - 42.0;
    if headings.is_empty() {
        let msg = "No headings yet. Apply Heading 1 / 2 / 3 styles or Layout > Outline 1 / 2 / 3, then generate the table.";
        let g = painter.layout(msg.to_owned(), font, pal.fg, inner.width());
        painter.galley(Pos2::new(inner.left(), y), g, pal.fg);
    } else {
        let existing = doc.paras.iter().any(|p| p.toc != 0);
        let intro = format!(
            "{} heading(s) will be listed{}:",
            headings.len(),
            if existing { " (replacing the old table)" } else { "" }
        );
        painter.text(
            Pos2::new(inner.left(), y),
            Align2::LEFT_TOP,
            intro,
            font.clone(),
            pal.dim,
        );
        y += ui_row_h(m);
        for (idx, (_, level, text)) in headings.iter().enumerate() {
            if y + font.size > bottom_limit {
                let more = format!("... and {} more", headings.len().saturating_sub(idx));
                painter.text(
                    Pos2::new(inner.left(), y),
                    Align2::LEFT_TOP,
                    more,
                    font.clone(),
                    pal.dim,
                );
                break;
            }
            let indent = (level.saturating_sub(1) as f32) * 18.0;
            painter.text(
                Pos2::new(inner.left() + indent, y),
                Align2::LEFT_TOP,
                text,
                font.clone(),
                pal.fg,
            );
            y += ui_row_step(m);
        }
    }
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Type", "title"),
            ("Bksp", "edit"),
            ("Enter", "insert/update"),
            ("Esc", "close"),
        ],
    );
}

pub(super) fn draw_macros(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &MacroState,
    recording: Option<&Macro>,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Macros", 680.0, 440.0);
    let font = ui_font(m);
    let button_y = ui_button_y(rect, m);
    let status_y = button_y - ui_row_h(m) - 10.0;
    let row_h = ui_row_h(m);
    let row_step = ui_row_step(m);
    if st.names.is_empty() {
        painter.text(
            Pos2::new(inner.left(), inner.top()),
            Align2::LEFT_TOP,
            "No saved macros yet.",
            font.clone(),
            pal.fg,
        );
        let g = painter.layout(
            "Use Ctrl+F10 while editing to record one.".to_owned(),
            font.clone(),
            pal.dim,
            inner.width(),
        );
        painter.galley(
            Pos2::new(inner.left(), inner.top() + ui_row_h(m)),
            g,
            pal.dim,
        );
    } else {
        let mut y = inner.top();
        for (i, name) in st.names.iter().enumerate() {
            if y + row_h > status_y - 8.0 {
                break;
            }
            let r = Rect::from_min_size(
                Pos2::new(inner.left(), y),
                Vec2::new(inner.width(), row_h),
            );
            let active = i == st.sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            let color = if active { pal.sel_fg } else { pal.fg };
            let mark = if active { "> " } else { "  " };
            painter.text(
                Pos2::new(r.left() + 12.0, r.center().y),
                Align2::LEFT_CENTER,
                format!("{}{}", mark, name),
                font.clone(),
                color,
            );
            if ui.interact(r, Id::new(("macro_row", i)), Sense::click()).clicked() {
                acts.push(Act::MacroPick(i));
            }
            y += row_step;
        }
    }
    let status = if let Some(rec) = recording {
        format!(
            "RECORDING: {} ({} steps) - Ctrl+F10 stops and saves",
            rec.name,
            rec.events.len()
        )
    } else {
        st.message.clone()
    };
    let status_color = if recording.is_some() { pal.bright } else { pal.dim };
    let g = painter.layout(status, font.clone(), status_color, inner.width());
    if status_y + g.size().y <= button_y - 4.0 {
        painter.galley(Pos2::new(inner.left(), status_y), g, status_color);
    }
    let x2 = draw_key_button(
        ui, painter, m, pal, inner.left(), button_y, "Enter", "Play", ("macro", "play"),
        Act::MacroPlay, acts,
    );
    let x3 = draw_key_button(
        ui, painter, m, pal, x2 + UI_BTN_GAP, button_y, "R", "Record", ("macro", "rec"),
        Act::MacroRecord, acts,
    );
    let x4 = draw_key_button(
        ui, painter, m, pal, x3 + UI_BTN_GAP, button_y, "D", "Delete", ("macro", "del"),
        Act::MacroDelete, acts,
    );
    draw_key_button(
        ui, painter, m, pal, x4 + UI_BTN_GAP, button_y, "Esc", "Close", ("macro", "close"),
        Act::OverlayClose, acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[("Up / Dn", "pick")],
    );
}

pub(super) fn draw_page_setup(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Page Setup", 700.0, 460.0);
    let font = ui_font(m);
    let labels = [
        "Paper size",
        "Orientation",
        "Top margin",
        "Bottom margin",
        "Left margin",
        "Right margin",
    ];
    let values = [
        doc.paper_size.name().to_string(),
        if doc.landscape { "Landscape".to_string() } else { "Portrait".to_string() },
        format!("{:.2}\"", doc.margins.top),
        format!("{:.2}\"", doc.margins.bottom),
        format!("{:.2}\"", doc.margins.left),
        format!("{:.2}\"", doc.margins.right),
    ];
    let row_step = ui_row_step(m);
    let row_h = ui_row_h(m);
    let mut y = inner.top();
    for i in 0..6 {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            labels[i],
            font.clone(),
            color,
        );
        let value = format!("< {} >", values[i]);
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            &value,
            font.clone(),
            color,
        );
        let resp = ui.interact(r, Id::new(("pagesetup", i)), Sense::click());
        if resp.clicked() {
            let delta = if let Some(pos) = resp.interact_pointer_pos() {
                if pos.x < r.right() - 100.0 && pos.x > r.center().x {
                    -1
                } else {
                    1
                }
            } else {
                1
            };
            acts.push(Act::PageSetupAdjust(i, delta));
        }
        y += row_step;
    }
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 52.0),
        Align2::LEFT_TOP,
        "Applies to Print Preview and Export to PDF.",
        font,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "pick"),
            ("Lt / Rt", "change"),
            ("Enter / Esc", "close"),
        ],
    );
}

pub(super) fn draw_splash(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    splash_tex: Option<egui::TextureId>,
    acts: &mut Vec<Act>,
) {
    painter.rect_filled(geo.screen, 0.0, Color32::from_black_alpha(180));

    let avail = geo.screen.shrink(16.0);
    let target_aspect = 16.0 / 9.0;
    let (w, h) = if avail.width() / avail.height().max(1.0) > target_aspect {
        let h = avail.height().max(180.0);
        (h * target_aspect, h)
    } else {
        let w = avail.width().max(320.0);
        (w, w / target_aspect)
    };
    let rect = Rect::from_center_size(geo.screen.center(), Vec2::new(w, h));

    painter.rect_filled(
        Rect::from_min_max(rect.min + Vec2::new(7.0, 9.0), rect.max + Vec2::new(7.0, 9.0)),
        2.0,
        Color32::from_black_alpha(140),
    );
    painter.rect_filled(rect, 0.0, Color32::from_rgb(15, 42, 66));
    if let Some(tex_id) = splash_tex {
        painter.image(
            tex_id,
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0_f32, Color32::from_rgb(18, 44, 66)),
        egui::StrokeKind::Inside,
    );

    let sc = (rect.width() / 920.0).clamp(0.65, 1.25);

    // Top-right Version + OS/Arch badge inside the inner double border.
    let (ver_line, os_line) = theme::version_os_lines();
    let ver_font = FontId::new(
        14.5 * sc,
        theme::mono_family(Style {
            bold: true,
            ..Style::default()
        }),
    );
    let os_font = FontId::new(12.5 * sc, theme::mono_family(Style::default()));
    let ver_g = painter.layout_no_wrap(ver_line, ver_font, Color32::WHITE);
    let os_g = painter.layout_no_wrap(os_line, os_font, Color32::from_rgb(198, 234, 242));
    let badge_pad_x = 10.0 * sc;
    let badge_pad_y = 6.0 * sc;
    let line_gap = 2.0 * sc;
    let badge_w = ver_g.size().x.max(os_g.size().x) + badge_pad_x * 2.0;
    let badge_h = ver_g.size().y + line_gap + os_g.size().y + badge_pad_y * 2.0;
    let pad_r = rect.width() * 0.036;
    let pad_t = rect.height() * 0.052;
    let badge_rect = Rect::from_min_size(
        Pos2::new(rect.right() - pad_r - badge_w, rect.top() + pad_t),
        Vec2::new(badge_w, badge_h),
    );
    painter.rect_filled(
        badge_rect,
        4.0,
        Color32::from_rgba_unmultiplied(15, 42, 66, 208),
    );
    painter.rect_stroke(
        badge_rect,
        4.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(186, 228, 236, 155)),
        egui::StrokeKind::Inside,
    );
    let ver_pos = Pos2::new(
        badge_rect.right() - badge_pad_x - ver_g.size().x,
        badge_rect.top() + badge_pad_y,
    );
    let os_pos = Pos2::new(
        badge_rect.right() - badge_pad_x - os_g.size().x,
        ver_pos.y + ver_g.size().y + line_gap,
    );
    painter.galley(ver_pos, ver_g, Color32::WHITE);
    painter.galley(os_pos, os_g, Color32::from_rgb(198, 234, 242));

    // Bottom-left dismiss hint clear of the floating DP icon and Rust/URW badges.
    let hint_font = FontId::new(12.5 * sc, theme::mono_family(Style::default()));
    let hint_g = painter.layout_no_wrap(
        "Click anywhere to continue".to_owned(),
        hint_font,
        Color32::from_rgb(232, 245, 248),
    );
    let hp_x = 10.0 * sc;
    let hp_y = 5.0 * sc;
    let hint_w = hint_g.size().x + hp_x * 2.0;
    let hint_h = hint_g.size().y + hp_y * 2.0;
    let pad_l = rect.width() * 0.036;
    let pad_b = rect.height() * 0.054;
    let hint_rect = Rect::from_min_size(
        Pos2::new(rect.left() + pad_l, rect.bottom() - pad_b - hint_h),
        Vec2::new(hint_w, hint_h),
    );
    painter.rect_filled(
        hint_rect,
        3.0,
        Color32::from_rgba_unmultiplied(15, 42, 66, 185),
    );
    painter.rect_stroke(
        hint_rect,
        3.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(186, 228, 236, 130)),
        egui::StrokeKind::Inside,
    );
    painter.galley(
        Pos2::new(hint_rect.left() + hp_x, hint_rect.top() + hp_y),
        hint_g,
        Color32::from_rgb(232, 245, 248),
    );

    let resp = ui.interact(geo.screen, Id::new("wp-splash-dismiss"), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.clicked() {
        acts.push(Act::OverlayClose);
    }
}

pub(super) fn draw_setup(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    theme_idx: usize,
    font_size: f32,
    show_legend: bool,
    show_splash: bool,
    auto_fractions: bool,
    smart_punctuation: bool,
    doc_dir: &Path,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Setup", 700.0, 480.0);
    let font = ui_font(m);
    let labels = [
        "Display colours",
        "Text size",
        "Function key legend",
        "Splash screen",
        "Auto-fractions",
        "Smart punctuation",
        "Document folder",
    ];
    let values = [
        make_palette(theme_idx).name.to_string(),
        format!("{:.0}", font_size),
        if show_legend { "On".to_string() } else { "Off".to_string() },
        if show_splash { "On".to_string() } else { "Off".to_string() },
        if auto_fractions { "On".to_string() } else { "Off".to_string() },
        if smart_punctuation { "On".to_string() } else { "Off".to_string() },
        short_path(doc_dir),
    ];
    let row_step = ui_row_step(m).min(((rect.bottom() - 78.0 - inner.top()) / 7.0).max(20.0));
    let row_h = ui_row_h(m).min((row_step - 2.0).max(18.0));
    let mut y = inner.top();
    for i in 0..7 {
        let r = Rect::from_min_size(
            Pos2::new(inner.left(), y),
            Vec2::new(inner.width(), row_h),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 12.0, r.center().y),
            Align2::LEFT_CENTER,
            labels[i],
            font.clone(),
            color,
        );
        let value = if i == 0 { format!("< {} >", values[i]) } else { values[i].clone() };
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            &value,
            font.clone(),
            color,
        );
        if ui.interact(r, Id::new(("setup", i)), Sense::click()).clicked() {
            if i == 6 {
                acts.push(Act::SetupFolder);
            } else {
                acts.push(Act::SetupAdjust(i, 1));
            }
        }
        y += row_step;
    }
    painter.text(
        Pos2::new(inner.left(), rect.bottom() - 52.0),
        Align2::LEFT_TOP,
        "Changes are remembered for next time.",
        font,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Dn", "row"),
            ("Lt / Rt", "change"),
            ("Enter", "folder"),
            ("Esc", "close"),
        ],
    );
}

pub(super) fn fitted_galley(
    painter: &egui::Painter,
    text: &str,
    family: egui::FontFamily,
    start: f32,
    max_w: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let mut size = start.max(5.0);
    let mut galley =
        painter.layout_no_wrap(text.to_owned(), FontId::new(size, family.clone()), color);
    if galley.size().x > max_w && galley.size().x > 0.0 {
        size = (size * max_w / galley.size().x).max(5.0);
        galley = painter.layout_no_wrap(text.to_owned(), FontId::new(size, family), color);
    }
    galley
}

/// Cut a long face name at a whole character and end it with an ellipsis, so
/// narrow windows show a readable name instead of running text under the
/// sample or clipping it mid-letter.
pub(super) fn elided_galley(
    painter: &egui::Painter,
    text: &str,
    family: egui::FontFamily,
    size: f32,
    max_w: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let font = FontId::new(size.max(5.0), family);
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
    if full.size().x <= max_w {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = chars[..mid].iter().collect::<String>() + "...";
        if painter
            .layout_no_wrap(candidate, font.clone(), color)
            .size()
            .x
            <= max_w
        {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let candidate: String = chars[..lo].iter().collect::<String>() + "...";
    painter.layout_no_wrap(candidate, font, color)
}

pub(super) fn draw_fonts(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    f: &FontState,
    doc_font: usize,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Base Font", 940.0, 620.0);
    let avail_w = inner.width();
    let avail_h = inner.height();

    // Grow and shrink the whole chooser with the text size, but never let it
    // outgrow the window.  This is what keeps the sections apart at 640x480.
    let base_sc = (m.size / 24.0).clamp(0.80, 1.20);
    let fit = (avail_w / (560.0 * base_sc))
        .min(avail_h / (300.0 * base_sc))
        .min(1.0);
    let sc = (base_sc * fit).clamp(0.70, 1.25);
    let ui_f = ui_font(m);
    let ui_bold = ui_bold_font(m);
    let ui_sz = ui_text_size(m);
    let tint = |alpha: u8| {
        Color32::from_rgba_unmultiplied(pal.fg.r(), pal.fg.g(), pal.fg.b(), alpha)
    };
    let faint = |color: Color32, alpha: u8| {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    };

    // ---- Close box in the title strip ---------------------------------
    // The panel already paints "Base Font".  The old top-right "face size"
    // repeated the preview title, so it is gone; a plain close box replaces
    // it and the footer no longer needs a big apply button.
    let title_h = m.cell_h + 8.0;
    let close = Rect::from_center_size(
        Pos2::new(rect.right() - 18.0, rect.top() + title_h * 0.5),
        Vec2::new(26.0, (title_h - 10.0).max(16.0)),
    );
    let close_resp = ui.interact(close, Id::new("font-close"), Sense::click());
    if close_resp.hovered() {
        painter.rect_filled(close, 3.0, faint(pal.sel_fg, 34));
    }
    painter.text(
        close.center(),
        Align2::CENTER_CENTER,
        "x",
        ui_bold.clone(),
        pal.sel_fg,
    );
    if close_resp.clicked() {
        acts.push(Act::OverlayClose);
    }

    // ---- Vertical budget ----------------------------------------------
    let search_h = (ui_sz * 1.9).max(30.0);
    let head_gap = 10.0;
    let label_h = ui_sz * 1.25;
    let footer_h = ui_sz * 1.55;
    let size_h = ui_btn_h(m);

    let footer_top = inner.bottom() - footer_h;
    let size_top = footer_top - 10.0 - size_h;
    let main_bottom = size_top - 10.0;
    let head_top = inner.top() + search_h + head_gap;
    let main_top = head_top + label_h + 4.0;

    // ---- Search field -------------------------------------------------
    let search = Rect::from_min_size(inner.min, Vec2::new(avail_w, search_h));
    painter.rect_filled(search, 5.0 * sc, tint(12));
    painter.rect_stroke(
        search,
        5.0 * sc,
        Stroke::new(1.0_f32, faint(pal.dim, 145)),
        egui::StrokeKind::Inside,
    );
    let search_icon = Pos2::new(search.left() + 18.0 * sc, search.center().y - 1.0);
    painter.circle_stroke(search_icon, 5.5 * sc, Stroke::new(1.3_f32, pal.dim));
    painter.line_segment(
        [
            search_icon + Vec2::new(3.8 * sc, 3.8 * sc),
            search_icon + Vec2::new(8.5 * sc, 8.5 * sc),
        ],
        Stroke::new(1.3_f32, pal.dim),
    );
    let (search_text, search_color) = if f.query.is_empty() {
        ("Search fonts by name or style", pal.dim)
    } else {
        (f.query.as_str(), pal.bright)
    };
    let text_x = search.left() + 32.0 * sc;
    let search_font = ui_f.clone();
    painter.text(
        Pos2::new(text_x, search.center().y),
        Align2::LEFT_CENTER,
        search_text,
        search_font.clone(),
        search_color,
    );
    let text_w = painter
        .layout_no_wrap(search_text.to_owned(), search_font, search_color)
        .size()
        .x;
    let caret_x = (text_x + text_w + 2.0).min(search.right() - 32.0 * sc);
    let caret_alpha = if ui.input(|i| (i.time * 1.6).fract() < 0.65) {
        220
    } else {
        40
    };
    painter.line_segment(
        [
            Pos2::new(caret_x, search.top() + 8.0 * sc),
            Pos2::new(caret_x, search.bottom() - 8.0 * sc),
        ],
        Stroke::new(
            1.5_f32,
            Color32::from_rgba_unmultiplied(
                pal.bright.r(),
                pal.bright.g(),
                pal.bright.b(),
                caret_alpha,
            ),
        ),
    );
    if !f.query.is_empty() {
        let clear = Rect::from_center_size(
            Pos2::new(search.right() - 16.0 * sc, search.center().y),
            Vec2::splat(22.0 * sc),
        );
        let resp = ui.interact(clear, Id::new("font-clear"), Sense::click());
        if resp.hovered() {
            painter.rect_filled(clear, 11.0 * sc, tint(34));
        }
        painter.text(
            clear.center(),
            Align2::CENTER_CENTER,
            "x",
            ui_f.clone(),
            if resp.hovered() { pal.bright } else { pal.dim },
        );
        if resp.clicked() {
            acts.push(Act::FontClear);
        }
    }

    // ---- Columns and headings -----------------------------------------
    let gap = (18.0 * sc).max(10.0);
    let list_w = (avail_w * 0.38)
        .clamp(200.0 * sc, 330.0 * sc)
        .min((avail_w - 230.0 * sc).max(170.0 * sc));
    let right_left = inner.left() + list_w + gap;
    let faces = filtered_fonts(&f.query);
    let count_label = if f.query.trim().is_empty() {
        format!("{} faces", theme::URW_FACES.len())
    } else {
        format!("{} of {}", faces.len(), theme::URW_FACES.len())
    };
    painter.text(
        Pos2::new(inner.left(), head_top),
        Align2::LEFT_TOP,
        "TYPEFACE",
        ui_f.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.left() + list_w, head_top),
        Align2::RIGHT_TOP,
        count_label,
        ui_f.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(right_left, head_top),
        Align2::LEFT_TOP,
        "PREVIEW",
        ui_f.clone(),
        pal.dim,
    );

    // ---- Scrolling face list ------------------------------------------
    let list = Rect::from_min_max(
        Pos2::new(inner.left(), main_top),
        Pos2::new(inner.left() + list_w, main_bottom),
    );
    painter.rect_filled(list, 5.0 * sc, tint(9));
    painter.rect_stroke(
        list,
        5.0 * sc,
        Stroke::new(1.0_f32, faint(pal.dim, 85)),
        egui::StrokeKind::Inside,
    );
    let rows_rect = list.shrink(2.0 * sc);
    let visible = ((rows_rect.height() / ui_row_h(m)).floor() as usize).clamp(2, 18);
    let row_h = rows_rect.height() / visible as f32;
    let sel_pos = faces.iter().position(|&i| i == f.sel).unwrap_or(0);
    let mut scroll = f.scroll.min(faces.len().saturating_sub(visible));
    if !faces.is_empty() {
        if sel_pos < scroll {
            scroll = sel_pos;
        }
        if sel_pos >= scroll + visible {
            scroll = sel_pos + 1 - visible;
        }
        scroll = scroll.min(faces.len().saturating_sub(visible));
    }
    let row_right = rows_rect.right() - 8.0 * sc;
    let clip = painter.with_clip_rect(rows_rect);
    for row in 0..visible {
        let pos = scroll + row;
        let Some(&i) = faces.get(pos) else { break };
        let face = &theme::URW_FACES[i];
        let r = Rect::from_min_size(
            Pos2::new(
                rows_rect.left(),
                rows_rect.top() + row as f32 * row_h + 1.0,
            ),
            Vec2::new(rows_rect.width(), row_h - 2.0),
        );
        let resp = ui.interact(r, Id::new(("font-row", i)), Sense::click());
        let selected = i == f.sel;
        if selected {
            clip.rect_filled(r, 3.0 * sc, pal.sel_bg);
        } else if resp.hovered() {
            clip.rect_filled(r, 3.0 * sc, tint(20));
        }
        let color = if selected { pal.sel_fg } else { pal.fg };
        let current = i == doc_font;
        let left_pad = if current { 18.0 } else { 12.0 };
        if current {
            clip.circle_filled(
                Pos2::new(r.left() + 8.0, r.center().y),
                2.0 * sc,
                if selected { pal.sel_fg } else { pal.dim },
            );
        }
        let sample = if matches!(face.ps_name, "Symbol" | "ZapfDingbats") {
            "123"
        } else {
            "Aa"
        };
        let sample_font = FontId::new(14.0 * sc, theme::urw_family(i, Style::default()));
        let sample_w = painter
            .layout_no_wrap(sample.to_owned(), sample_font.clone(), color)
            .size()
            .x;
        let name_font_size = ui_sz;
        let natural_name = painter
            .layout_no_wrap(
                face.wp_name.to_owned(),
                FontId::new(name_font_size, theme::mono_family(Style::default())),
                color,
            )
            .size()
            .x;
        let name_left = r.left() + left_pad;
        let with_sample = row_right - name_left - sample_w - 12.0 * sc;
        let show_sample = natural_name <= with_sample;
        let name_max = if show_sample {
            with_sample
        } else {
            (row_right - name_left - 4.0 * sc).max(30.0)
        };
        let name_g = elided_galley(
            painter,
            face.wp_name,
            theme::mono_family(Style::default()),
            name_font_size,
            name_max,
            color,
        );
        clip.galley(
            Pos2::new(name_left, r.center().y - name_g.size().y * 0.5),
            name_g,
            color,
        );
        if show_sample {
            clip.text(
                Pos2::new(row_right - 3.0 * sc, r.center().y),
                Align2::RIGHT_CENTER,
                sample,
                sample_font,
                if selected { pal.sel_fg } else { pal.dim },
            );
        }
        if resp.clicked() {
            acts.push(Act::FontSelect(i));
        }
        if resp.double_clicked() {
            acts.push(Act::FontApply);
        }
    }
    if faces.is_empty() {
        painter.text(
            list.center() + Vec2::new(0.0, -ui_sz * 0.65),
            Align2::CENTER_CENTER,
            "No fonts match",
            ui_f.clone(),
            pal.dim,
        );
        painter.text(
            list.center() + Vec2::new(0.0, 11.0 * sc),
            Align2::CENTER_CENTER,
            "Try another word, or clear the search.",
            ui_f.clone(),
            pal.dim,
        );
    }
    if faces.len() > visible {
        let track = Rect::from_min_size(
            Pos2::new(list.right() - 5.0 * sc, list.top() + 4.0 * sc),
            Vec2::new(3.0 * sc, list.height() - 8.0 * sc),
        );
        painter.rect_filled(track, 2.0 * sc, tint(24));
        let frac = visible as f32 / faces.len() as f32;
        let thumb_h = (track.height() * frac).max(16.0 * sc);
        let max_scroll = (faces.len() - visible) as f32;
        let y = track.top()
            + (track.height() - thumb_h) * (scroll as f32 / max_scroll.max(1.0));
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(track.left(), y), Vec2::new(track.width(), thumb_h)),
            2.0 * sc,
            faint(pal.dim, 205),
        );
    }
    let wheel = ui.input(|i| {
        if i.pointer
            .hover_pos()
            .map(|p| list.contains(p))
            .unwrap_or(false)
        {
            i.raw_scroll_delta.y
        } else {
            0.0
        }
    });
    if wheel.abs() > 0.1 && faces.len() > visible {
        acts.push(Act::FontScroll(if wheel > 0.0 { -1 } else { 1 }));
    }

    // ---- Paper preview ------------------------------------------------
    let card = Rect::from_min_max(
        Pos2::new(right_left, main_top),
        Pos2::new(inner.right(), main_bottom),
    );
    painter.rect_filled(card, 6.0 * sc, pal.paper);
    painter.rect_stroke(
        card,
        6.0 * sc,
        Stroke::new(1.0_f32, faint(pal.paper_dim, 45)),
        egui::StrokeKind::Inside,
    );
    let card_clip = painter.with_clip_rect(card.shrink(1.0));
    let pad = (16.0 * sc).min(card.height() * 0.14).max(7.0);
    let card_w = (card.width() - 2.0 * pad).max(20.0);
    if faces.is_empty() {
        painter.text(
            card.center(),
            Align2::CENTER_CENTER,
            "Choose a typeface",
            ui_f.clone(),
            pal.paper_dim,
        );
    } else {
        let i = faces[sel_pos.min(faces.len() - 1)];
        let face = &theme::URW_FACES[i];
        let family = theme::urw_family(i, Style::default());
        let mut y = card.top() + pad;

        let title = fitted_galley(
            painter,
            face.wp_name,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
            18.0 * sc,
            card_w,
            pal.paper_ink,
        );
        let title_h = title.size().y;
        card_clip.galley(Pos2::new(card.left() + pad, y), title, pal.paper_ink);
        y += title_h + 5.0 * sc;

        if card.height() >= 150.0 * sc {
            let kind = match (face.bold, face.italic) {
                (true, true) => "bold italic",
                (true, false) => "bold",
                (false, true) => "italic",
                (false, false) => "roman",
            };
            let meta = format!(
                "{}   ·   {}   ·   {}",
                face.ps_name,
                if face.mono { "fixed pitch" } else { "proportional" },
                kind
            );
            let meta_g = fitted_galley(
                painter,
                &meta,
                theme::mono_family(Style::default()),
                10.0 * sc,
                card_w,
                pal.paper_dim,
            );
            if y + meta_g.size().y <= card.bottom() - pad {
                card_clip.galley(
                    Pos2::new(card.left() + pad, y),
                    meta_g.clone(),
                    pal.paper_dim,
                );
                y += meta_g.size().y + 6.0 * sc;
                painter.line_segment(
                    [
                        Pos2::new(card.left() + pad, y),
                        Pos2::new(card.right() - pad, y),
                    ],
                    Stroke::new(1.0_f32, faint(pal.paper_dim, 70)),
                );
                y += 8.0 * sc;
            }
        }

        let big = (card.height() * 0.19).clamp(22.0 * sc, 46.0 * sc);
        let sample = if matches!(face.ps_name, "Symbol" | "ZapfDingbats") {
            "ABC 123"
        } else {
            "Handgloves 12345"
        };
        let sample_g = fitted_galley(painter, sample, family.clone(), big, card_w, pal.paper_ink);
        if y + sample_g.size().y <= card.bottom() - pad {
            card_clip.galley(
                Pos2::new(card.left() + pad, y),
                sample_g.clone(),
                pal.paper_ink,
            );
            y += sample_g.size().y + 8.0 * sc;
        }

        if card.height() >= 230.0 * sc {
            let body = FontId::new(11.0 * sc, family.clone());
            let body_g = painter.layout(
                "The quick brown fox jumps over the lazy dog while the page measures every word."
                    .to_owned(),
                body,
                pal.paper_ink,
                card_w,
            );
            if y + body_g.size().y <= card.bottom() - pad {
                card_clip.galley(
                    Pos2::new(card.left() + pad, y),
                    body_g.clone(),
                    pal.paper_ink,
                );
                y += body_g.size().y + 7.0 * sc;
            }
        }

        if card.height() >= 185.0 * sc {
            let alpha_g = fitted_galley(
                painter,
                "Aa Bb Cc Dd Ee Ff Gg Hh Ii Jj   0123456789",
                family,
                12.0 * sc,
                card_w,
                pal.paper_dim,
            );
            if y + alpha_g.size().y <= card.bottom() - pad {
                card_clip.galley(
                    Pos2::new(card.left() + pad, y),
                    alpha_g,
                    pal.paper_dim,
                );
            }
        }
    }

    // ---- Point size ---------------------------------------------------
    let size_label = painter.layout_no_wrap(
        "SIZE".to_owned(),
        ui_f.clone(),
        pal.dim,
    );
    let n = FONT_SIZES.len() as f32;
    let chip_gap = 4.0 * sc;
    let label_gap = 10.0 * sc;
    let chip_area = (avail_w - size_label.size().x - label_gap).max(80.0);
    let chip_w = ((chip_area - chip_gap * (n - 1.0)) / n).clamp(18.0, 58.0);
    let total = chip_w * n + chip_gap * (n - 1.0);
    let group_w = size_label.size().x + label_gap + total;
    let group_x = inner.left() + (avail_w - group_w).max(0.0) * 0.5;
    painter.galley(
        Pos2::new(
            group_x,
            size_top + (size_h - size_label.size().y) * 0.5,
        ),
        size_label,
        pal.dim,
    );
    let mut x = group_x + group_w - total;
    for &size in FONT_SIZES.iter() {
        let r = Rect::from_min_size(
            Pos2::new(x, size_top),
            Vec2::new(chip_w, size_h),
        );
        let resp = ui.interact(r, Id::new(("font-size", size)), Sense::click());
        let on = f.size == size;
        if on {
            painter.rect_filled(r, 3.0 * sc, pal.sel_bg);
        } else if resp.hovered() {
            painter.rect_filled(r, 3.0 * sc, tint(24));
        } else {
            painter.rect_filled(r, 3.0 * sc, tint(8));
        }
        painter.rect_stroke(
            r,
            3.0 * sc,
            Stroke::new(1.0_f32, if on { pal.sel_bg } else { tint(48) }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            r.center(),
            Align2::CENTER_CENTER,
            size.to_string(),
            ui_f.clone(),
            if on { pal.sel_fg } else { pal.fg },
        );
        if resp.clicked() {
            acts.push(Act::FontSize(size));
        }
        x += chip_w + chip_gap;
    }

    // ---- Footer -------------------------------------------------------
    footer_hint(
        painter,
        Rect::from_min_max(
            Pos2::new(inner.left(), footer_top),
            Pos2::new(inner.right(), inner.bottom()),
        ),
        m,
        pal,
        &[
            ("Click", "a face"),
            ("Up / Dn", "browse"),
            ("Enter", "use"),
            ("Esc", "close"),
        ],
    );
}
pub(super) fn draw_summary(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    doc: &Doc,
    pages: usize,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Document Summary", 720.0, 450.0);
    let font = ui_font(m);
    let lines = vec![
        format!("Document:    {}", doc.name),
        format!(
            "Location:    {}",
            doc.path
                .as_ref()
                .map(|p| short_path(p))
                .unwrap_or_else(|| "(not saved yet)".to_string())
        ),
        format!("Pages:       {}", pages),
        format!("Words:       {}", doc.word_count()),
        format!("Characters:  {}", doc.char_count()),
        format!("Paragraphs:  {}", doc.paras.len()),
        format!("Tables:      {}", doc.table_count()),
        format!("Base font:   {}", theme::urw_name(doc.base_font)),
        format!("Line space:  {}%", doc.spacing),
        format!(
            "Saved:       {}",
            if doc.dirty { "unsaved changes" } else { "up to date" }
        ),
    ];
    let button_y = ui_button_y_bare(rect, m);
    let mut y = inner.top();
    let step = ui_row_step(m).max(font.size * 1.4);
    for line in lines {
        if y + font.size > button_y - 8.0 {
            break;
        }
        painter.text(
            Pos2::new(inner.left() + 12.0, y),
            Align2::LEFT_TOP,
            line,
            font.clone(),
            pal.fg,
        );
        y += step;
    }
    let close_w = ui_button_width(painter, m, "Enter", "Close");
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        inner.center().x - close_w * 0.5,
        button_y,
        "Enter",
        "Close",
        "summary-close",
        Act::OverlayClose,
        acts,
    );
}

pub(super) fn draw_about(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    icon_tex: Option<egui::TextureId>,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(
        painter,
        geo.screen,
        m,
        pal,
        "About DocPerfect",
        760.0,
        520.0,
    );
    let font = ui_font(m);
    let bold = ui_bold_font(m);
    let (ver_line, os_line) = theme::version_os_lines();
    let icon_sz = 52.0_f32;
    let title_g = painter.layout_no_wrap("DOCPERFECT".to_owned(), bold.clone(), pal.bright);
    let sub_g = painter.layout_no_wrap(
        format!("{}  ·  {}", ver_line, os_line),
        font.clone(),
        pal.dim,
    );
    let text_w = title_g.size().x.max(sub_g.size().x);
    let header_gap = if icon_tex.is_some() { 14.0 } else { 0.0 };
    let header_w = (if icon_tex.is_some() { icon_sz } else { 0.0 }) + header_gap + text_w;
    let header_h = icon_sz.max(title_g.size().y + 2.0 + sub_g.size().y);
    let header_left = inner.center().x - header_w * 0.5;
    let header_top = inner.top() + 2.0;
    if let Some(tex_id) = icon_tex {
        let ir = Rect::from_min_size(
            Pos2::new(header_left, header_top + (header_h - icon_sz) * 0.5),
            Vec2::splat(icon_sz),
        );
        painter.image(
            tex_id,
            ir,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let tx = header_left + (if icon_tex.is_some() { icon_sz + header_gap } else { 0.0 });
    let ty = header_top + (header_h - (title_g.size().y + 2.0 + sub_g.size().y)) * 0.5;
    painter.galley(Pos2::new(tx, ty), title_g.clone(), pal.bright);
    painter.galley(
        Pos2::new(tx, ty + title_g.size().y + 2.0),
        sub_g,
        pal.dim,
    );
    let lines = [
        "A portable character-mode word processor",
        "inspired by WordPerfect for UNIX.",
        "",
        "One window, ordinary files, no installer,",
        "no account and no cloud.",
        "",
        "Built with Rust and egui.",
        "Typefaces: Adwaita Mono and the URW Base 35 (free licences).",
        "Spelling uses an everyday word list; add your own",
        "words with the A key during a spell check.",
    ];
    let button_y = ui_button_y_bare(rect, m);
    let body_top = header_top + header_h + 16.0;
    let help_g = painter.layout(
        "Press F3 for help.   Alt+= opens the menu.".to_owned(),
        font.clone(),
        pal.fg,
        inner.width(),
    );
    let help_y = button_y - help_g.size().y - 10.0;
    let line_step = ((help_y - 12.0 - body_top) / lines.len() as f32)
        .min(font.size * 1.45)
        .max(font.size * 1.15);
    let mut y = body_top;
    for line in lines {
        if !line.is_empty() {
            painter.text(
                Pos2::new(inner.center().x, y),
                Align2::CENTER_TOP,
                line,
                font.clone(),
                pal.fg,
            );
        }
        y += line_step;
    }
    painter.galley(
        Pos2::new(inner.center().x - help_g.size().x * 0.5, help_y),
        help_g,
        pal.fg,
    );
    let splash_w = ui_button_width(painter, m, "S", "Splash");
    let close_w = ui_button_width(painter, m, "Enter / Esc", "Close");
    let bx = inner.center().x - (splash_w + UI_BTN_GAP + close_w) * 0.5;
    let after_splash = draw_key_button(
        ui,
        painter,
        m,
        pal,
        bx,
        button_y,
        "S",
        "Splash",
        "about-splash",
        Act::OpenSplash,
        acts,
    );
    draw_key_button(
        ui,
        painter,
        m,
        pal,
        after_splash + UI_BTN_GAP,
        button_y,
        "Enter / Esc",
        "Close",
        "about-close",
        Act::OverlayClose,
        acts,
    );
}

pub(super) fn draw_replace(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    r: &ReplaceState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Find and Replace", 620.0, 340.0);
    let font = ui_font(m);
    let label_w = text_width(painter, "Replace:", &font, pal.dim) + 12.0;
    let field_h = ui_btn_h(m);
    let mut y = inner.top();
    for (i, (label, value)) in [("Find:", &r.find), ("Replace:", &r.replace)]
        .iter()
        .enumerate()
    {
        let active = r.field as usize == i;
        let field = Rect::from_min_size(
            Pos2::new(inner.left() + label_w, y),
            Vec2::new(inner.width() - label_w, field_h),
        );
        painter.text(
            Pos2::new(inner.left(), field.center().y),
            Align2::LEFT_CENTER,
            *label,
            font.clone(),
            if active { pal.bright } else { pal.dim },
        );
        painter.rect_filled(field, 0.0, pal.sel_bg);
        painter.rect_stroke(
            field,
            1.0,
            Stroke::new(1.0_f32, if active { pal.bright } else { pal.dim }),
            egui::StrokeKind::Inside,
        );
        painter.text(
            Pos2::new(field.left() + 12.0, field.center().y),
            Align2::LEFT_CENTER,
            value,
            font.clone(),
            pal.sel_fg,
        );
        if active {
            let w = text_width(painter, value, &font, pal.sel_fg);
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(field.left() + 12.0 + w + 2.0, field.top() + 5.0),
                    Vec2::new(2.0, field.height() - 10.0),
                ),
                0.0,
                pal.sel_fg,
            );
        }
        y += field_h + 10.0;
    }
    let button_y = ui_button_y(rect, m);
    if !r.message.is_empty() {
        let msg = painter.layout(
            r.message.clone(),
            font.clone(),
            pal.bright,
            inner.width(),
        );
        if y + msg.size().y <= button_y - 6.0 {
            painter.galley(Pos2::new(inner.left(), y + 2.0), msg, pal.bright);
        }
    }
    let buttons = [
        ("Enter", "Replace", Act::ReplaceOne),
        ("Ctrl+Enter", "All", Act::ReplaceAll),
        ("Esc", "Close", Act::OverlayClose),
    ];
    let mut x = inner.left();
    for (key, label, act) in buttons {
        let right = draw_key_button(
            ui,
            painter,
            m,
            pal,
            x,
            button_y,
            key,
            label,
            ("replace", key),
            act,
            acts,
        );
        x = right + UI_BTN_GAP;
    }
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[("Tab", "next field")],
    );
}

pub(super) fn draw_confirm(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Unsaved changes", 560.0, 190.0);
    let bold = ui_bold_font(m);
    let button_y = ui_button_y_bare(rect, m);
    let question_y = inner.top() + ((button_y - inner.top() - ui_row_h(m)) * 0.5).max(0.0);
    painter.text(
        Pos2::new(inner.center().x, question_y),
        Align2::CENTER_TOP,
        format!("Save changes to {}?", doc.name),
        bold,
        pal.bright,
    );
    let buttons = [
        ("Y", "Save", Act::ConfirmSave, "confirm-y"),
        ("N", "Discard", Act::ConfirmDiscard, "confirm-n"),
        ("C", "Cancel", Act::OverlayClose, "confirm-c"),
    ];
    let total_w: f32 = buttons
        .iter()
        .map(|(k, l, _, _)| ui_button_width(painter, m, k, l))
        .sum::<f32>()
        + UI_BTN_GAP * (buttons.len() as f32 - 1.0);
    let mut x = inner.center().x - total_w * 0.5;
    for (key, label, act, id) in buttons {
        let right = draw_key_button(ui, painter, m, pal, x, button_y, key, label, id, act, acts);
        x = right + UI_BTN_GAP;
    }
}

pub(super) fn inches(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}\"", v.round() as i32)
    } else {
        format!("{:.1}\"", v)
    }
}

pub(super) fn draw_key_row(
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    items: &[(&str, &str)],
    y: f32,
    base_size: f32,
) {
    let mut size = base_size;
    let avail = geo.screen.width() - 24.0;
    loop {
        let key_font = FontId::new(
            size,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        );
        let lab_font = FontId::new(size, theme::mono_family(Style::default()));
        let mut total = 0.0;
        for (k, l) in items {
            total += painter
                .layout_no_wrap(k.to_string(), key_font.clone(), pal.ui_hotkey)
                .size()
                .x;
            total += 4.0;
            total += painter
                .layout_no_wrap(l.to_string(), lab_font.clone(), pal.ui_fg)
                .size()
                .x;
            total += 12.0;
        }
        if total <= avail || size <= 7.0 {
            break;
        }
        size -= 0.5;
    }
    let key_font = FontId::new(
        size,
        theme::mono_family(Style {
            bold: true,
            ..Style::default()
        }),
    );
    let lab_font = FontId::new(size, theme::mono_family(Style::default()));
    let mut x = geo.screen.left() + 12.0;
    let cy = y + m.legend_line_h * 0.4;
    for (k, l) in items {
        painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            *k,
            key_font.clone(),
            pal.ui_hotkey,
        );
        x += painter
            .layout_no_wrap(k.to_string(), key_font.clone(), pal.ui_hotkey)
            .size()
            .x
            + 4.0;
        painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            *l,
            lab_font.clone(),
            pal.ui_fg,
        );
        x += painter
            .layout_no_wrap(l.to_string(), lab_font.clone(), pal.ui_fg)
            .size()
            .x
            + 12.0;
    }
}


pub(super) const SPECIAL_CHAR_CATS: &[(&str, &[(char, &str)])] = &[
    (
        "Typo",
        &[
            ('—', "Em dash"), ('–', "En dash"), ('…', "Ellipsis"), ('‘', "Left single quote"),
            ('’', "Right single quote"), ('“', "Left double quote"), ('”', "Right double quote"), ('«', "Left guillemet"),
            ('»', "Right guillemet"), ('‹', "Single left angle"), ('›', "Single right angle"), ('•', "Bullet"),
            ('·', "Middle dot"), ('†', "Dagger"), ('‡', "Double dagger"), ('§', "Section sign"),
            ('¶', "Pilcrow"), ('©', "Copyright"), ('®', "Registered"), ('™', "Trademark"),
            ('°', "Degree"), ('′', "Prime"), ('″', "Double prime"), ('№', "Numero sign"),
            ('\u{00A0}', "Non-breaking space"), ('\u{00AD}', "Soft hyphen"), ('‐', "Hyphen"), ('−', "Minus sign"),
        ],
    ),
    (
        "Fracs",
        &[
            ('½', "One half"), ('¼', "One quarter"), ('¾', "Three quarters"), ('⅓', "One third"),
            ('⅔', "Two thirds"), ('⅕', "One fifth"), ('⅖', "Two fifths"), ('⅗', "Three fifths"),
            ('⅘', "Four fifths"), ('⅙', "One sixth"), ('⅚', "Five sixths"), ('⅐', "One seventh"),
            ('⅛', "One eighth"), ('⅜', "Three eighths"), ('⅝', "Five eighths"), ('⅞', "Seven eighths"),
            ('⅑', "One ninth"), ('⅒', "One tenth"), ('↉', "Zero thirds"), ('⁄', "Fraction slash"),
            ('‰', "Per mille"), ('‱', "Basis point"), ('¹', "Superscript 1"), ('²', "Superscript 2"),
            ('³', "Superscript 3"), ('⁰', "Superscript 0"),
        ],
    ),
    (
        "Currency",
        &[
            ('¢', "Cent"), ('£', "Pound sterling"), ('€', "Euro"), ('¥', "Yen / Yuan"),
            ('¤', "Currency sign"), ('₹', "Indian rupee"), ('₽', "Russian ruble"), ('₩', "Korean won"),
            ('₪', "Israeli shekel"), ('₫', "Vietnamese dong"), ('₱', "Philippine peso"), ('฿', "Thai baht"),
            ('¢', "Cent"), ('ƒ', "Florin"), ('₴', "Hryvnia"), ('₺', "Turkish lira"),
        ],
    ),
    (
        "Math",
        &[
            ('±', "Plus-minus"), ('×', "Multiplication"), ('÷', "Division"), ('≠', "Not equal"),
            ('≈', "Almost equal"), ('≡', "Identical"), ('≤', "Less or equal"), ('≥', "Greater or equal"),
            ('∞', "Infinity"), ('√', "Square root"), ('∑', "Summation"), ('∏', "Product"),
            ('∫', "Integral"), ('∂', "Partial diff"), ('∇', "Nabla"), ('∈', "Element of"),
            ('∉', "Not element"), ('⊂', "Subset"), ('∪', "Union"), ('∩', "Intersection"),
            ('∀', "For all"), ('∃', "There exists"), ('¬', "Logical NOT"), ('∧', "Logical AND"),
            ('∨', "Logical OR"), ('⇒', "Implies"), ('⇔', "If and only if"), ('∴', "Therefore"),
            ('µ', "Micro sign"), ('∅', "Empty set"),
        ],
    ),
    (
        "Arrows",
        &[
            ('←', "Left arrow"), ('→', "Right arrow"), ('↑', "Up arrow"), ('↓', "Down arrow"),
            ('↔', "Left-right"), ('↕', "Up-down"), ('↵', "Return"), ('⇐', "Double left"),
            ('⇒', "Double right"), ('⇑', "Double up"), ('⇓', "Double down"), ('⇔', "Double L-R"),
            ('✓', "Check mark"), ('✔', "Heavy check"), ('✗', "Ballot X"), ('✘', "Heavy X"),
            ('★', "Black star"), ('☆', "White star"), ('■', "Black square"), ('□', "White square"),
            ('●', "Black circle"), ('○', "White circle"), ('◆', "Black diamond"), ('◇', "White diamond"),
            ('▲', "Up triangle"), ('▼', "Down triangle"), ('►', "Right pointer"), ('◄', "Left pointer"),
        ],
    ),
    (
        "Latin",
        &[
            ('À', "A grave"), ('Á', "A acute"), ('Â', "A circumflex"), ('Ã', "A tilde"),
            ('Ä', "A diaeresis"), ('Å', "A ring"), ('Æ', "AE ligature"), ('Ç', "C cedilla"),
            ('È', "E grave"), ('É', "E acute"), ('Ê', "E circumflex"), ('Ë', "E diaeresis"),
            ('Ì', "I grave"), ('Í', "I acute"), ('Î', "I circumflex"), ('Ï', "I diaeresis"),
            ('Ñ', "N tilde"), ('Ò', "O grave"), ('Ó', "O acute"), ('Ô', "O circumflex"),
            ('Ö', "O diaeresis"), ('Ø', "O stroke"), ('Ù', "U grave"), ('Ú', "U acute"),
            ('Ü', "U diaeresis"), ('ß', "Sharp S"), ('à', "a grave"), ('á', "a acute"),
            ('â', "a circumflex"), ('ä', "a diaeresis"), ('å', "a ring"), ('æ', "ae ligature"),
            ('ç', "c cedilla"), ('è', "e grave"), ('é', "e acute"), ('ê', "e circumflex"),
            ('ë', "e diaeresis"), ('î', "i circumflex"), ('ï', "i diaeresis"), ('ñ', "n tilde"),
            ('ó', "o acute"), ('ô', "o circumflex"), ('ö', "o diaeresis"), ('ø', "o stroke"),
            ('ù', "u grave"), ('ú', "u acute"), ('ü', "u diaeresis"), ('ÿ', "y diaeresis"),
        ],
    ),
    (
        "Greek",
        &[
            ('Α', "Alpha"), ('Β', "Beta"), ('Γ', "Gamma"), ('Δ', "Delta"),
            ('Ε', "Epsilon"), ('Ζ', "Zeta"), ('Η', "Eta"), ('Θ', "Theta"),
            ('Λ', "Lambda"), ('Μ', "Mu"), ('Π', "Pi"), ('Σ', "Sigma"),
            ('Φ', "Phi"), ('Ψ', "Psi"), ('Ω', "Omega"), ('α', "alpha"),
            ('β', "beta"), ('γ', "gamma"), ('δ', "delta"), ('ε', "epsilon"),
            ('θ', "theta"), ('λ', "lambda"), ('μ', "mu"), ('π', "pi"),
            ('ρ', "rho"), ('σ', "sigma"), ('τ', "tau"), ('φ', "phi"),
            ('ψ', "psi"), ('ω', "omega"),
        ],
    ),
];

pub(super) fn special_char_ready(st: &SpecialCharState) -> Option<char> {
    let t = st.typed.trim();
    if t.chars().count() == 1 {
        return t.chars().next();
    }
    let hex = t
        .strip_prefix("U+")
        .or_else(|| t.strip_prefix("u+"))
        .or_else(|| t.strip_prefix("0x"))
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if hex.len() >= 2 && hex.len() <= 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        if let Ok(cp) = u32::from_str_radix(hex, 16) {
            return char::from_u32(cp).filter(|c| !c.is_control());
        }
    }
    None
}

pub(super) fn adjust_section_draft(s: &mut model::SectionBreak, row: usize, delta: i32) {
    match row {
        0 => {
            let opts = [
                None,
                Some(model::PaperSize::Letter),
                Some(model::PaperSize::Legal),
                Some(model::PaperSize::A4),
            ];
            let cur = opts.iter().position(|&v| v == s.paper_size).unwrap_or(0) as i32;
            s.paper_size = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        1 => {
            let opts = [None, Some(false), Some(true)];
            let cur = opts.iter().position(|&v| v == s.landscape).unwrap_or(0) as i32;
            s.landscape = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        2..=5 => {
            let mut m = s.margins.unwrap_or_default();
            let target = match row {
                2 => &mut m.top,
                3 => &mut m.bottom,
                4 => &mut m.left,
                _ => &mut m.right,
            };
            *target = (*target + delta as f32 * 0.25).clamp(0.25, 3.0);
            s.margins = Some(m);
        }
        6 => {
            let opts = [None, Some(100), Some(150), Some(200)];
            let cur = opts.iter().position(|&v| v == s.spacing).unwrap_or(0) as i32;
            s.spacing = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        7 => {
            let opts = [None, Some(1), Some(2), Some(3), Some(4)];
            let cur = opts.iter().position(|&v| v == s.columns).unwrap_or(0) as i32;
            s.columns = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        8 => {
            let opts = [None, Some(false), Some(true)];
            let cur = opts.iter().position(|&v| v == s.column_rule).unwrap_or(0) as i32;
            s.column_rule = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        9 => {
            let opts = [None, Some(false), Some(true)];
            let cur = opts.iter().position(|&v| v == s.center_page).unwrap_or(0) as i32;
            s.center_page = opts[(cur + delta).rem_euclid(opts.len() as i32) as usize];
        }
        _ => {}
    }
}

pub(super) fn draw_para_format(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Paragraph Format", 660.0, 440.0);
    let font = ui_font(m);
    let p = doc.paras.get(doc.cursor.p).cloned().unwrap_or_default();
    let yn = |b: bool| if b { "Yes" } else { "No" };
    let align_s = match p.align {
        Align::Left => "Left",
        Align::Center => "Center",
        Align::Right => "Right",
        Align::Full => "Justify Full",
    };
    let rows: [(&str, String); 8] = [
        ("Alignment", format!("< {} >", align_s)),
        ("Left indent (0.1\")", format!("< {} >", p.indent)),
        ("Right indent (0.1\")", format!("< {} >", p.right_indent)),
        ("Hanging indent (0.1\")", format!("< {} >", p.hanging)),
        ("Space after (1/4 ln)", format!("< {} >", p.space_after)),
        ("Keep together", format!("< {} >", yn(p.keep_together))),
        ("Keep with next", format!("< {} >", yn(p.keep_with_next))),
        ("Center current page", format!("< {} >", yn(p.center_page))),
    ];
    let by = ui_button_y(rect, m);
    let row_step = ((by - 8.0 - inner.top()) / 8.0).min(ui_row_step(m)).max(20.0);
    let row_h = (row_step - 2.0).max(18.0);
    let mut y = inner.top();
    for (i, (label, val)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), row_h));
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, *label, font.clone(), color);
        painter.text(Pos2::new(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, val, font.clone(), color);
        if ui.interact(r, Id::new(("pfmt", i)), Sense::click()).clicked() {
            acts.push(Act::ParaFormatAdjust(i, 1));
        }
        y += row_step;
    }
    draw_key_button(ui, painter, m, pal, inner.left(), by, "Esc", "Close", "pfmt-close", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("Up / Dn", "row"), ("Lt / Rt", "change")]);
}

pub(super) fn draw_section_layout(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &SectionLayoutState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Section Layout", 700.0, 500.0);
    let font = ui_font(m);
    let s = &st.draft;
    let ms = |v: f32| {
        if s.margins.is_some() {
            format!("{:.2}\"", v)
        } else {
            "Inherit".to_string()
        }
    };
    let cm = s.margins.unwrap_or_default();
    let rows: [(&str, String); 10] = [
        ("Paper size", format!("< {} >", s.paper_size.map(|p| p.code()).unwrap_or("Inherit"))),
        ("Orientation", format!("< {} >", s.landscape.map(|l| if l { "Landscape" } else { "Portrait" }).unwrap_or("Inherit"))),
        ("Top margin", format!("< {} >", ms(cm.top))),
        ("Bottom margin", format!("< {} >", ms(cm.bottom))),
        ("Left margin", format!("< {} >", ms(cm.left))),
        ("Right margin", format!("< {} >", ms(cm.right))),
        ("Line spacing", format!("< {} >", s.spacing.map(|v| format!("{v}%")).unwrap_or_else(|| "Inherit".into()))),
        ("Columns", format!("< {} >", s.columns.map(|c| c.to_string()).unwrap_or_else(|| "Inherit".into()))),
        ("Column rule", format!("< {} >", s.column_rule.map(|r| if r { "Yes" } else { "No" }).unwrap_or("Inherit"))),
        ("Center pages", format!("< {} >", s.center_page.map(|c| if c { "Yes" } else { "No" }).unwrap_or("Inherit"))),
    ];
    let by = ui_button_y(rect, m);
    let row_step = ((by - 8.0 - inner.top()) / 10.0).min(ui_row_step(m)).max(18.0);
    let row_h = (row_step - 2.0).max(16.0);
    let mut y = inner.top();
    for (i, (label, val)) in rows.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), row_h));
        let active = i == st.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, *label, font.clone(), color);
        painter.text(Pos2::new(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, val, font.clone(), color);
        if ui.interact(r, Id::new(("sec", i)), Sense::click()).clicked() {
            acts.push(Act::SectionAdjust(i, 1));
        }
        y += row_step;
    }
    let x1 = draw_key_button(ui, painter, m, pal, inner.left(), by, "Enter", "Apply", "sec-apply", Act::SectionApply, acts);
    let x2 = draw_key_button(ui, painter, m, pal, x1 + UI_BTN_GAP, by, "C", "Clear", "sec-clear", Act::SectionClear, acts);
    draw_key_button(ui, painter, m, pal, x2 + UI_BTN_GAP, by, "Esc", "Cancel", "sec-cancel", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("Up / Dn", "row"), ("Lt / Rt", "change")]);
}

pub(super) fn draw_print_color(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Print Color", 580.0, 390.0);
    let font = ui_font(m);
    let by = ui_button_y(rect, m);
    let col_w = (inner.width() - 16.0) * 0.5;
    let row_step = ((by - 8.0 - inner.top()) / 6.0).min(ui_row_step(m)).max(22.0);
    let row_h = (row_step - 4.0).max(20.0);
    for (idx, &color) in model::PrintColor::ALL.iter().enumerate() {
        let col = idx / 6;
        let row = idx % 6;
        let r = Rect::from_min_size(
            Pos2::new(inner.left() + col as f32 * (col_w + 16.0), inner.top() + row as f32 * row_step),
            Vec2::new(col_w, row_h),
        );
        let active = idx == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let chip = Rect::from_min_size(Pos2::new(r.left() + 8.0, r.center().y - 7.0), Vec2::new(18.0, 14.0));
        let (cr, cg, cb) = color.rgb_u8();
        painter.rect_filled(chip, 1.0, Color32::from_rgb(cr, cg, cb));
        painter.rect_stroke(chip, 1.0, Stroke::new(1.0_f32, pal.fg), egui::StrokeKind::Inside);
        painter.text(
            Pos2::new(chip.right() + 10.0, r.center().y),
            Align2::LEFT_CENTER,
            color.name(),
            font.clone(),
            if active { pal.sel_fg } else { pal.fg },
        );
        if ui.interact(r, Id::new(("pcolor", idx)), Sense::click()).clicked() {
            acts.push(Act::PrintColorPick(idx));
        }
    }
    let x1 = draw_key_button(ui, painter, m, pal, inner.left(), by, "Enter", "Apply", "pc-apply", Act::PrintColorPick(sel), acts);
    draw_key_button(ui, painter, m, pal, x1 + UI_BTN_GAP, by, "Esc", "Cancel", "pc-cancel", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("Arrows", "pick")]);
}

pub(super) fn draw_endnote(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &EndnoteState,
    doc: &Doc,
    acts: &mut Vec<Act>,
) {
    match &st.mode {
        EndnoteMode::Edit { id, display_num, text } => {
            let title = if id.is_some() {
                format!("Edit Endnote {}", display_num)
            } else {
                format!("New Endnote {}", display_num)
            };
            let (rect, inner) = panel(painter, geo.screen, m, pal, &title, 720.0, 360.0);
            let font = ui_font(m);
            let button_y = ui_button_y(rect, m);
            let box_rect = Rect::from_min_max(inner.min, Pos2::new(inner.right(), button_y - 12.0));
            painter.rect_filled(box_rect, 0.0, pal.bg);
            painter.rect_stroke(box_rect, 1.0, Stroke::new(1.0_f32, pal.bright), egui::StrokeKind::Inside);
            let shown = format!("{}_", text);
            let g = painter.layout(shown, font, pal.fg, box_rect.width() - 16.0);
            painter.galley(Pos2::new(box_rect.left() + 8.0, box_rect.top() + 8.0), g, pal.fg);
            let x2 = draw_key_button(ui, painter, m, pal, inner.left(), button_y, "Ctrl+Enter", "Save", ("ene", "s"), Act::EnSave, acts);
            draw_key_button(ui, painter, m, pal, x2 + UI_BTN_GAP, button_y, "Esc", "Cancel", ("ene", "c"), Act::OverlayClose, acts);
            footer_hint(painter, rect, m, pal, &[("Enter", "newline")]);
        }
        EndnoteMode::List { sel, editing_heading } => {
            let (rect, inner) = panel(painter, geo.screen, m, pal, "Endnotes & Options", 780.0, 480.0);
            let font = ui_font(m);
            let button_y = ui_button_y(rect, m);
            let order = doc.endnote_order();
            let nums = doc.endnote_display_numbers();
            let row_h = ui_row_h(m);
            let opt_h = ui_row_step(m) * 4.0;
            let opt_top = (button_y - opt_h - 10.0).max(inner.top() + 60.0);
            let mut y = inner.top();
            if order.is_empty() {
                painter.text(Pos2::new(inner.left(), y + 8.0), Align2::LEFT_TOP, "No endnotes yet.", font.clone(), pal.dim);
            } else {
                for (i, (eid, _)) in order.iter().enumerate() {
                    if y + row_h > opt_top - 6.0 {
                        break;
                    }
                    let r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), row_h));
                    let active = *sel == i;
                    if active {
                        painter.rect_filled(r, 0.0, pal.sel_bg);
                    }
                    let lbl = nums.get(eid).map(|s| s.as_str()).unwrap_or("i");
                    let body = doc.endnote_by_id(*eid).map(|f| f.text.replace('\n', " ")).unwrap_or_default();
                    let line = elide_chars(&format!("{lbl}. {body}"), 60);
                    painter.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, line, font.clone(), if active { pal.sel_fg } else { pal.fg });
                    if ui.interact(r, Id::new(("enrow", i)), Sense::click()).clicked() {
                        if active {
                            acts.push(Act::EnOpenEdit(Some(*eid)));
                        } else {
                            acts.push(Act::EnSelect(i));
                        }
                    }
                    y += row_h + 2.0;
                }
            }
            let eo = &doc.endnote_opts;
            let h_shown = if *editing_heading {
                format!("{}_", eo.heading)
            } else {
                eo.heading.clone()
            };
            let opts: [(&str, String); 4] = [
                ("Start #", format!("< {} >", eo.start_num)),
                ("Style", format!("< {} >", eo.style.short_name())),
                ("Heading", h_shown),
                ("Start on new page", format!("< {} >", if eo.new_page { "Yes" } else { "No" })),
            ];
            let mut oy = opt_top;
            let ostep = ui_row_step(m);
            for (oi, (label, val)) in opts.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(inner.left(), oy), Vec2::new(inner.width(), ostep - 2.0));
                let active = *sel == order.len() + oi;
                if active {
                    painter.rect_filled(r, 0.0, pal.sel_bg);
                }
                let color = if active { pal.sel_fg } else { pal.fg };
                painter.text(Pos2::new(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, *label, font.clone(), color);
                painter.text(Pos2::new(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, val, font.clone(), color);
                if ui.interact(r, Id::new(("enopt", oi)), Sense::click()).clicked() {
                    acts.push(Act::EnOptAdjust(oi, 1));
                }
                oy += ostep;
            }
            let x2 = draw_key_button(ui, painter, m, pal, inner.left(), button_y, "N", "New", ("enl", "n"), Act::EnOpenEdit(None), acts);
            if let Some(&(eid, _)) = order.get(*sel) {
                let x3 = draw_key_button(ui, painter, m, pal, x2 + UI_BTN_GAP, button_y, "G", "GoTo", ("enl", "g"), Act::EnGoTo(eid), acts);
                draw_key_button(ui, painter, m, pal, x3 + UI_BTN_GAP, button_y, "D", "Del", ("enl", "d"), Act::EnDelete(eid), acts);
            }
            footer_hint(painter, rect, m, pal, &[("Enter", "edit"), ("Esc", "close")]);
        }
    }
}

pub(super) fn draw_special_char(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    st: &SpecialCharState,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Insert Special Character", 840.0, 520.0);
    let font = ui_font(m);
    let button_y = ui_button_y(rect, m);

    // Category tabs across the top.
    let mut tx = inner.left();
    let tab_h = ui_row_h(m);
    for (ci, &(label, _)) in SPECIAL_CHAR_CATS.iter().enumerate() {
        let tw = text_width(painter, label, &font, pal.fg) + 18.0;
        let tr = Rect::from_min_size(Pos2::new(tx, inner.top()), Vec2::new(tw, tab_h));
        let active = ci == st.cat;
        painter.rect_filled(tr, 1.0, if active { pal.sel_bg } else { pal.bg });
        painter.rect_stroke(tr, 1.0, Stroke::new(1.0_f32, if active { pal.bright } else { pal.dim }), egui::StrokeKind::Inside);
        painter.text(tr.center(), Align2::CENTER_CENTER, label, font.clone(), if active { pal.sel_fg } else { pal.fg });
        if ui.interact(tr, Id::new(("sc_cat", ci)), Sense::click()).clicked() {
            acts.push(Act::SpecialCharCat(ci));
        }
        tx += tw + 4.0;
    }

    let (_, items) = SPECIAL_CHAR_CATS[st.cat.min(SPECIAL_CHAR_CATS.len() - 1)];
    let grid_top = inner.top() + tab_h + 10.0;
    let side_w = 210.0;
    let grid_w = (inner.width() - side_w - 18.0).max(200.0);
    let cols = 12usize;
    let rows = (items.len() + cols - 1) / cols;
    let cell_w = (grid_w / cols as f32).floor().clamp(24.0, 46.0);
    let cell_h = ((button_y - grid_top - 10.0) / rows.max(4) as f32).floor().clamp(24.0, 42.0);
    let glyph_font = FontId::new((cell_h * 0.58).max(12.0), theme::mono_family(Style::default()));

    for (idx, &(ch, _)) in items.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let cell = Rect::from_min_size(
            Pos2::new(inner.left() + c as f32 * cell_w, grid_top + r as f32 * cell_h),
            Vec2::new(cell_w, cell_h),
        );
        let active = idx == st.sel;
        if active {
            painter.rect_filled(cell.shrink(1.0), 0.0, pal.sel_bg);
        }
        let shown = match ch {
            '\u{00A0}' => "NB".to_string(),
            '\u{00AD}' => "SH".to_string(),
            other => other.to_string(),
        };
        painter.text(cell.center(), Align2::CENTER_CENTER, shown, glyph_font.clone(), if active { pal.sel_fg } else { pal.fg });
        if ui.interact(cell, Id::new(("sc_cell", idx)), Sense::click()).clicked() {
            acts.push(Act::SpecialCharPick(idx));
        }
    }

    let side_x = inner.right() - side_w;
    let active_ch = special_char_ready(st).or_else(|| items.get(st.sel).map(|p| p.0)).unwrap_or('—');
    let active_name = items
        .iter()
        .find(|p| p.0 == active_ch)
        .map(|p| p.1)
        .unwrap_or("Custom code point");
    let preview_h = (button_y - grid_top - 126.0).clamp(64.0, 120.0);
    let preview_box = Rect::from_min_size(Pos2::new(side_x, grid_top), Vec2::new(side_w, preview_h));
    painter.rect_filled(preview_box, 1.0, pal.bg);
    painter.rect_stroke(preview_box, 1.0, Stroke::new(1.0_f32, pal.dim), egui::StrokeKind::Inside);
    let big_label = match active_ch {
        '\u{00A0}' => "NBSP".to_string(),
        '\u{00AD}' => "SHY".to_string(),
        other => other.to_string(),
    };
    let big_font = FontId::new(if big_label.len() > 1 { 28.0 } else { 52.0 }, theme::mono_family(Style::default()));
    painter.text(preview_box.center(), Align2::CENTER_CENTER, big_label, big_font, pal.bright);
    painter.text(Pos2::new(side_x, preview_box.bottom() + 10.0), Align2::LEFT_TOP, format!("U+{:04X}", active_ch as u32), font.clone(), pal.fg);
    painter.text(Pos2::new(side_x, preview_box.bottom() + 30.0), Align2::LEFT_TOP, active_name, font.clone(), pal.dim);

    let field_y = preview_box.bottom() + 62.0;
    painter.text(Pos2::new(side_x, field_y), Align2::LEFT_TOP, "Char or hex code:", font.clone(), pal.fg);
    let fbox = Rect::from_min_size(Pos2::new(side_x, field_y + 22.0), Vec2::new(side_w, ui_btn_h(m)));
    painter.rect_stroke(fbox, 1.0, Stroke::new(1.0_f32, pal.bright), egui::StrokeKind::Inside);
    painter.text(Pos2::new(fbox.left() + 8.0, fbox.center().y), Align2::LEFT_CENTER, format!("{}_", st.typed), font.clone(), pal.fg);
    if !st.message.is_empty() {
        let mg = painter.layout(st.message.clone(), font, pal.bright, side_w);
        painter.galley(Pos2::new(side_x, fbox.bottom() + 8.0), mg, pal.bright);
    }

    let x1 = draw_key_button(ui, painter, m, pal, inner.left(), button_y, "Enter", "Insert", "sc-insert", Act::SpecialCharInsert, acts);
    draw_key_button(ui, painter, m, pal, x1 + UI_BTN_GAP, button_y, "Esc", "Cancel", "sc-cancel", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("Tab", "category"), ("Arrows", "pick")]);
}

pub(super) fn draw_recent(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    recent: &[PathBuf],
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Recent Files", 680.0, 420.0);
    let font = ui_font(m);
    let button_y = ui_button_y(rect, m);
    if recent.is_empty() {
        painter.text(
            Pos2::new(inner.left() + 12.0, inner.top() + 24.0),
            Align2::LEFT_TOP,
            "No recent files yet.",
            font,
            pal.dim,
        );
    } else {
        let max_h = (button_y - 12.0 - inner.top()).max(24.0);
        let row_step = (max_h / recent.len().max(1) as f32)
            .min(ui_row_step(m))
            .max(20.0);
        let row_h = ui_row_h(m).min((row_step - 2.0).max(18.0));
        let mut y = inner.top();
        let max_chars = ((inner.width() - 48.0) / (m.char_w * 0.88)).max(16.0) as usize;
        for (i, path) in recent.iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), row_h));
            let active = i == sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            let color = if active { pal.sel_fg } else { pal.fg };
            let exists = path.exists();
            let shown = elide_chars(&short_path(path), max_chars);
            let label = if exists {
                format!("{}.  {}", i + 1, shown)
            } else {
                format!("{}.  {} (missing)", i + 1, shown)
            };
            painter.text(
                Pos2::new(r.left() + 10.0, r.center().y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                if exists || active { color } else { pal.dim },
            );
            if ui.interact(r, Id::new(("recent", i)), Sense::click()).clicked() {
                acts.push(Act::RecentPick(i));
            }
            y += row_step;
        }
    }
    let mut bx = inner.left();
    if !recent.is_empty() {
        let w = draw_key_button(ui, painter, m, pal, bx, button_y, "Enter", "Open", "rec-open", Act::RecentPick(sel), acts);
        bx = w + UI_BTN_GAP;
        let w2 = draw_key_button(ui, painter, m, pal, bx, button_y, "C", "Clear List", "rec-clear", Act::RecentClear, acts);
        bx = w2 + UI_BTN_GAP;
    }
    draw_key_button(ui, painter, m, pal, bx, button_y, "Esc", "Close", "rec-cancel", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("1-8", "open"), ("Up / Dn", "pick"), ("C", "clear")]);
}

pub(super) fn draw_templates(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    geo: &Geo,
    m: &Metrics,
    pal: &Palette,
    sel: usize,
    entries: &[templates::TemplateEntry],
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "New from Template", 700.0, 440.0);
    let font = ui_font(m);
    let small = FontId::new((ui_text_size(m) * 0.85).max(10.0), font.family.clone());
    let button_y = ui_button_y(rect, m);
    let max_h = (button_y - 12.0 - inner.top()).max(30.0);
    let count = entries.len().max(1).min(9);
    let row_step = (max_h / count as f32).min(40.0).max(24.0);
    let row_h = (row_step - 3.0).max(21.0);
    let start = if sel >= count { sel + 1 - count } else { 0 };
    let mut y = inner.top();
    for (vis_i, entry) in entries.iter().enumerate().skip(start).take(count) {
        let r = Rect::from_min_size(Pos2::new(inner.left(), y), Vec2::new(inner.width(), row_h));
        let active = vis_i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        let sub_color = if active { pal.sel_fg } else { pal.dim };
        let prefix = if vis_i < 9 {
            format!("{}.  {}", vis_i + 1, entry.name)
        } else {
            format!("    {}", entry.name)
        };
        if row_h >= 30.0 {
            painter.text(
                Pos2::new(r.left() + 10.0, r.top() + 3.0),
                Align2::LEFT_TOP,
                prefix,
                font.clone(),
                color,
            );
            painter.text(
                Pos2::new(r.left() + 36.0, r.bottom() - 3.0),
                Align2::LEFT_BOTTOM,
                elide_chars(&entry.subtitle, 64),
                small.clone(),
                sub_color,
            );
        } else {
            painter.text(
                Pos2::new(r.left() + 10.0, r.center().y),
                Align2::LEFT_CENTER,
                prefix,
                font.clone(),
                color,
            );
            painter.text(
                Pos2::new(r.right() - 10.0, r.center().y),
                Align2::RIGHT_CENTER,
                elide_chars(&entry.subtitle, 36),
                small.clone(),
                sub_color,
            );
        }
        if ui.interact(r, Id::new(("tpl", vis_i)), Sense::click()).clicked() {
            acts.push(Act::TemplatePick(vis_i));
        }
        y += row_step;
    }
    let mut bx = inner.left();
    let w = draw_key_button(ui, painter, m, pal, bx, button_y, "Enter", "Create", "tpl-open", Act::TemplatePick(sel), acts);
    bx = w + UI_BTN_GAP;
    let w2 = draw_key_button(ui, painter, m, pal, bx, button_y, "S", "Save Current...", "tpl-save", Act::TemplateSaveCurrent, acts);
    bx = w2 + UI_BTN_GAP;
    draw_key_button(ui, painter, m, pal, bx, button_y, "Esc", "Close", "tpl-cancel", Act::OverlayClose, acts);
    footer_hint(painter, rect, m, pal, &[("1-9", "create"), ("Up / Dn", "pick"), ("S", "save")]);
}

