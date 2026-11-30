//! Print preview: lays the document out on letter-size pages with a
//! proportional serif face, then paints one page at a time.

use crate::model::{Align, Doc, Pos, Style};
use crate::theme::{self, Palette};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};

const FOOTER: f32 = 34.0;
const LINE_LEADING: f32 = 1.2;

pub fn line_height_for(size: f32, spacing: u8) -> f32 {
    size * LINE_LEADING * (spacing as f32 / 100.0)
}

/// How many lines fit between the margins before the page breaks. The
/// preview, the printed page and the status line all use this one number.
pub fn page_capacity(doc: &Doc) -> usize {
    let (_, paper_h) = doc.page_dimensions();
    let bottom = paper_h
        - doc.margins.top * 72.0
        - doc.margins.bottom * 72.0
        - FOOTER;
    let line_h = line_height_for(doc.base_size as f32, doc.spacing);
    (bottom / line_h).floor().max(1.0) as usize
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: Style,
    pub width: f32,
}

#[derive(Clone)]
pub struct Line {
    pub runs: Vec<Run>,
    pub align: Align,
    pub indent: f32,
    pub width: f32,
    /// True for a wrapped line that should fill both margins.
    pub justify: bool,
    /// Measured width of each word on the line, in points.
    pub word_widths: Vec<f32>,
    /// Paragraph and character range this line came from, so the cursor can
    /// find its printed page even when the page wraps differently from the
    /// typing screen.
    pub para: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone)]
pub struct CellLine {
    pub runs: Vec<Run>,
    pub width: f32,
}

#[derive(Clone)]
pub struct TableCellLayout {
    pub x: f32,
    pub w: f32,
    pub align: Align,
    pub lines: Vec<CellLine>,
}

#[derive(Clone)]
pub struct TableRowLayout {
    pub para: usize,
    pub row: usize,
    pub y_top: f32,
    pub height: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub cells: Vec<TableCellLayout>,
    pub borders: bool,
    pub top_border: bool,
    pub bottom_border: bool,
    pub double_bottom: bool,
}

#[derive(Clone)]
pub enum PageItem {
    Text { y: f32, line: Line },
    TableRow(TableRowLayout),
}

#[derive(Clone, Default)]
pub struct Page {
    pub items: Vec<PageItem>,
}

impl Page {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn first_pos(&self) -> Option<Pos> {
        self.items.first().map(|item| match item {
            PageItem::Text { line, .. } => Pos::new(line.para, line.start),
            PageItem::TableRow(tr) => Pos::cell(tr.para, tr.row, 0, 0),
        })
    }

    #[allow(dead_code)]
    pub fn text_lines(&self) -> impl Iterator<Item = &Line> {
        self.items.iter().filter_map(|item| match item {
            PageItem::Text { line, .. } => Some(line),
            PageItem::TableRow(_) => None,
        })
    }
}

#[derive(Clone)]
pub struct Preview {
    pub pages: Vec<Page>,
    pub size: f32,
    pub spacing: u8,
    pub title: String,
    pub base_font: usize,
    pub base_size: u8,
    pub space_w: f32,
    pub paper_w: f32,
    pub paper_h: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

fn measure(ctx: &egui::Context, text: &str, style: Style, size: f32, base_font: usize, base_size: u8) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let font_idx = style.font.unwrap_or(base_font);
    let pt = style
        .size
        .map(|s| (s as f32 / base_size as f32) * size)
        .unwrap_or(size);
    let font = FontId::new(pt, theme::urw_family(font_idx, style));
    ctx.fonts(|f| {
        let trimmed = text.trim_end_matches(' ');
        let trailing = text[trimmed.len()..].chars().count();
        let base_w = if trimmed.is_empty() {
            0.0
        } else {
            f.layout_no_wrap(trimmed.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        };
        let space_adv = if trailing > 0 {
            trailing as f32 * f.glyph_width(&font, ' ')
        } else {
            0.0
        };
        base_w + space_adv
    })
}

fn push_run(runs: &mut Vec<Run>, text: &str, style: Style) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut() {
        if last.style == style {
            last.text.push_str(text);
            return;
        }
    }
    runs.push(Run {
        text: text.to_string(),
        style,
        width: 0.0,
    });
}

fn measure_runs(
    ctx: &egui::Context,
    runs: &mut [Run],
    size: f32,
    base_font: usize,
    base_size: u8,
) -> f32 {
    let mut total = 0.0f32;
    for r in runs {
        r.width = measure(ctx, &r.text, r.style, size, base_font, base_size);
        total += r.width;
    }
    total
}

fn start_page(pages: &mut Vec<Page>, page: &mut Page, y: &mut f32) {
    if !page.is_empty() {
        pages.push(std::mem::take(page));
    }
    *y = 0.0;
}

fn runs_from_chars(chars: &[crate::model::Ch], start: usize, end: usize) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for ch in &chars[start..end] {
        let mut buf = [0u8; 4];
        push_run(&mut runs, ch.c.encode_utf8(&mut buf), ch.style);
    }
    runs
}

#[allow(clippy::too_many_arguments)]
fn wrap_cell_measured(
    ctx: &egui::Context,
    chars: &[crate::model::Ch],
    avail: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut seg_start = 0usize;
    for (i, ch) in chars.iter().enumerate() {
        if ch.c == '\n' {
            for (a, b) in wrap_measured(ctx, &chars[seg_start..i], avail, size, base_font, base_size) {
                out.push((seg_start + a, seg_start + b));
            }
            seg_start = i + 1;
        }
    }
    for (a, b) in wrap_measured(ctx, &chars[seg_start..], avail, size, base_font, base_size) {
        out.push((seg_start + a, seg_start + b));
    }
    if out.is_empty() {
        out.push((0, 0));
    }
    out
}

/// The width of a styled character range, measured in the face that will be
/// printed. This is what makes the page a page and not a copy of the screen.
#[allow(clippy::too_many_arguments)]
fn measure_chars(
    ctx: &egui::Context,
    chars: &[crate::model::Ch],
    start: usize,
    end: usize,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> f32 {
    if start >= end {
        return 0.0;
    }
    let mut runs: Vec<Run> = Vec::new();
    for ch in &chars[start..end] {
        let mut buf = [0u8; 4];
        push_run(&mut runs, ch.c.encode_utf8(&mut buf), ch.style);
    }
    let mut total = 0.0f32;
    for run in &mut runs {
        total += measure(ctx, &run.text, run.style, size, base_font, base_size);
    }
    total
}

/// Start and end of each run of non-space characters. Spaces between words
/// stay in the source range so repeated spaces keep their width on the page.
fn word_ranges(chars: &[crate::model::Ch]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        while i < chars.len() && chars[i].c == ' ' {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        while i < chars.len() && chars[i].c != ' ' {
            i += 1;
        }
        out.push((start, i));
    }
    out
}

/// Wrap a paragraph at the paper's measured width, in the document's own
/// face and point size. The typing screen keeps its fixed character cells;
/// the printed page is laid out the way a printed page looks.
#[allow(clippy::too_many_arguments)]
fn wrap_measured(
    ctx: &egui::Context,
    chars: &[crate::model::Ch],
    avail: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> Vec<(usize, usize)> {
    if chars.is_empty() {
        return vec![(0, 0)];
    }
    let words = word_ranges(chars);
    if words.is_empty() {
        return vec![(0, 0)];
    }

    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut line_start = 0usize;
    let mut line_end = 0usize;
    let mut line_w = 0.0f32;
    let mut has_content = false;

    for (word_start, word_end) in words {
        let gap = if has_content {
            measure_chars(ctx, chars, line_end, word_start, size, base_font, base_size)
        } else {
            // Leading spaces in the paragraph are part of the text.
            measure_chars(ctx, chars, line_start, word_start, size, base_font, base_size)
        };
        let word_w = measure_chars(ctx, chars, word_start, word_end, size, base_font, base_size);

        if has_content && line_w + gap + word_w > avail {
            ranges.push((line_start, line_end));
            line_start = word_start;
            line_end = word_end;
            line_w = word_w;
            has_content = true;
        } else {
            line_w += gap + word_w;
            line_end = word_end;
            has_content = true;
        }

        // A single word wider than the column has to be split by characters.
        if line_w > avail {
            let mut chunk_start = line_start;
            let mut chunk_w = 0.0f32;
            for k in line_start..line_end {
                let mut buf = [0u8; 4];
                let s = chars[k].c.encode_utf8(&mut buf);
                let ch_w = measure(ctx, s, chars[k].style, size, base_font, base_size);
                if chunk_w + ch_w > avail && k > chunk_start {
                    ranges.push((chunk_start, k));
                    chunk_start = k;
                    chunk_w = 0.0;
                }
                chunk_w += ch_w;
            }
            line_start = chunk_start;
            line_w = chunk_w;
        }
    }

    if line_end > line_start {
        ranges.push((line_start, line_end));
    }
    if ranges.is_empty() {
        ranges.push((0, 0));
    }
    ranges
}

#[allow(clippy::too_many_arguments)]
fn flush_line(
    ctx: &egui::Context,
    line: &mut Vec<Run>,
    width: &mut f32,
    align: Align,
    indent: f32,
    justify: bool,
    para: usize,
    start: usize,
    end: usize,
    page: &mut Page,
    y: &mut f32,
    line_h: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) {
    let mut runs = std::mem::take(line);
    let exact_w = measure_runs(ctx, &mut runs, size, base_font, base_size);
    let mut word_widths = Vec::new();
    for run in &runs {
        let mut rest = run.text.as_str();
        while !rest.is_empty() {
            if let Some(at) = rest.find(' ') {
                if at > 0 {
                    word_widths.push(measure(
                        ctx,
                        &rest[..at],
                        run.style,
                        size,
                        base_font,
                        base_size,
                    ));
                }
                rest = &rest[at + 1..];
            } else {
                word_widths.push(measure(ctx, rest, run.style, size, base_font, base_size));
                rest = "";
            }
        }
    }
    page.items.push(PageItem::Text {
        y: *y,
        line: Line {
            runs,
            align,
            indent,
            width: exact_w,
            justify,
            word_widths,
            para,
            start,
            end,
        },
    });
    *y += line_h;
    *width = 0.0;
}

const CELL_PAD_X: f32 = 5.0;
const CELL_PAD_Y: f32 = 3.5;
const TABLE_GAP: f32 = 4.0;

pub fn build(ctx: &egui::Context, doc: &Doc, title: &str) -> Preview {
    let base_font = doc.base_font;
    let base_size = doc.base_size;
    let size = base_size as f32;
    let (paper_w, paper_h) = doc.page_dimensions();
    let margin_top = doc.margins.top * 72.0;
    let margin_bottom = doc.margins.bottom * 72.0;
    let margin_left = doc.margins.left * 72.0;
    let margin_right = doc.margins.right * 72.0;
    let space_w = measure(ctx, " ", Style::default(), size, base_font, base_size);
    let usable = (paper_w - margin_left - margin_right).max(size * 6.0);
    let line_h = line_height_for(size, doc.spacing);
    let bottom = (paper_h - margin_top - margin_bottom - FOOTER).max(line_h);

    let mut pages: Vec<Page> = Vec::new();
    let mut page = Page::default();
    let mut y = 0.0f32;

    for (para_index, para) in doc.paras.iter().enumerate() {
        if para.page_break && !page.is_empty() {
            start_page(&mut pages, &mut page, &mut y);
        }
        if let Some(table) = &para.table {
            if y > 0.0 {
                y += TABLE_GAP;
            }
            let w_sum: f32 = table
                .col_widths
                .iter()
                .map(|&w| w as f32)
                .sum::<f32>()
                .max(1.0);
            let col_widths_pt: Vec<f32> = (0..table.cols)
                .map(|c| {
                    let wt = table.col_widths.get(c).copied().unwrap_or(100) as f32;
                    usable * (wt / w_sum)
                })
                .collect();
            let mut first_on_page = true;
            for (row_idx, row) in table.rows.iter().enumerate() {
                let mut cells = Vec::with_capacity(table.cols);
                let mut cx = 0.0f32;
                for (col_idx, cell) in row.iter().enumerate() {
                    let cw = col_widths_pt[col_idx];
                    let inner_w = (cw - 2.0 * CELL_PAD_X).max(size * 1.5);
                    let ranges = wrap_cell_measured(
                        ctx,
                        &cell.chars,
                        inner_w,
                        size,
                        base_font,
                        base_size,
                    );
                    let mut cell_lines = Vec::with_capacity(ranges.len());
                    for (start, end) in ranges {
                        let mut runs = runs_from_chars(&cell.chars, start, end);
                        let width = measure_runs(ctx, &mut runs, size, base_font, base_size);
                        cell_lines.push(CellLine { runs, width });
                    }
                    cells.push(TableCellLayout {
                        x: cx,
                        w: cw,
                        align: cell.align,
                        lines: cell_lines,
                    });
                    cx += cw;
                }
                let max_lines = cells.iter().map(|c| c.lines.len().max(1)).max().unwrap_or(1);
                let row_h = max_lines as f32 * line_h + 2.0 * CELL_PAD_Y;
                if y + row_h > bottom && !page.is_empty() {
                    start_page(&mut pages, &mut page, &mut y);
                    first_on_page = true;
                }
                page.items.push(PageItem::TableRow(TableRowLayout {
                    para: para_index,
                    row: row_idx,
                    y_top: y,
                    height: row_h,
                    pad_x: CELL_PAD_X,
                    pad_y: CELL_PAD_Y,
                    cells,
                    borders: table.borders,
                    top_border: first_on_page || row_idx == 0,
                    bottom_border: true,
                    double_bottom: table.header_rule && row_idx == 0,
                }));
                y += row_h;
                first_on_page = false;
            }
            y += TABLE_GAP;
            continue;
        }

        let indent_px = para.indent as f32 * size * 0.5;
        let avail = (usable - indent_px).max(size * 4.0);
        let ranges = wrap_measured(ctx, &para.chars, avail, size, base_font, base_size);
        let line_count = ranges.len();
        for (line_no, &(start, end)) in ranges.iter().enumerate() {
            if y + line_h > bottom && !page.is_empty() {
                start_page(&mut pages, &mut page, &mut y);
            }
            let mut runs = runs_from_chars(&para.chars, start, end);
            let justify = para.align == Align::Full && line_no + 1 < line_count;
            let mut width = 0.0f32;
            flush_line(
                ctx,
                &mut runs,
                &mut width,
                para.align,
                indent_px,
                justify,
                para_index,
                start,
                end,
                &mut page,
                &mut y,
                line_h,
                size,
                base_font,
                base_size,
            );
        }
    }

    if !page.is_empty() || pages.is_empty() {
        pages.push(page);
    }

    Preview {
        pages,
        size,
        spacing: doc.spacing,
        title: title.to_string(),
        base_font,
        base_size,
        space_w,
        paper_w,
        paper_h,
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
    }
}

pub fn build_for_test(doc: &Doc) -> Preview {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut prev = None;
    let _ = ctx.run(Default::default(), |ctx| {
        prev = Some(build(ctx, doc, &doc.name));
    });
    prev.expect("preview build")
}

impl Preview {
    pub fn line_height(&self) -> f32 {
        line_height_for(self.size, self.spacing)
    }

    /// The printed page that holds a cursor position. The page wraps in the
    /// printer's face, so this is not the same thing as the screen row.
    pub fn page_for_pos(&self, pos: Pos) -> usize {
        let mut last = 0usize;
        for (page_index, page) in self.pages.iter().enumerate() {
            for item in &page.items {
                match item {
                    PageItem::Text { line, .. } => {
                        if line.para != pos.p {
                            continue;
                        }
                        last = page_index;
                        if pos.c >= line.start && pos.c < line.end {
                            return page_index;
                        }
                        if line.start == line.end && pos.c == line.start {
                            return page_index;
                        }
                    }
                    PageItem::TableRow(tr) => {
                        if tr.para != pos.p {
                            continue;
                        }
                        last = page_index;
                        if tr.row == pos.row {
                            return page_index;
                        }
                    }
                }
            }
        }
        last
    }
}

pub fn draw(
    ctx: &egui::Context,
    painter: &egui::Painter,
    preview: &Preview,
    page_index: usize,
    area: Rect,
    pal: &Palette,
    zoom: u8,
    scroll: f32,
) -> f32 {
    let scale = view_scale(preview, area, zoom);
    let size = Vec2::new(preview.paper_w * scale, preview.paper_h * scale);
    let view_h = (area.height() - 12.0).max(10.0);
    let max_scroll = (size.y - view_h).max(0.0);
    let scroll = scroll.clamp(0.0, max_scroll);
    let top = if size.y <= view_h {
        area.center().y - size.y * 0.5
    } else {
        area.top() + 6.0 - scroll
    };
    let paper = Rect::from_min_size(
        Pos2::new(area.center().x - size.x * 0.5, top),
        size,
    );

    let view = painter.with_clip_rect(area);
    view.rect_filled(
        Rect::from_min_max(paper.min + Vec2::new(8.0, 10.0), paper.max + Vec2::new(8.0, 10.0)),
        1.0,
        Color32::from_black_alpha(90),
    );
    view.rect_filled(paper, 1.0, pal.paper);
    view.rect_stroke(
        paper,
        1.0,
        Stroke::new(1.0_f32, Color32::from_rgb(150, 150, 150)),
        egui::StrokeKind::Inside,
    );

    let paper_clip_rect = paper.intersect(area);
    let clip = painter.with_clip_rect(paper_clip_rect);
    let page = preview.pages.get(page_index.min(preview.pages.len().saturating_sub(1)));
    if let Some(page) = page {
        let line_h = preview.line_height();
        let usable = (preview.paper_w - preview.margin_left - preview.margin_right).max(preview.size * 6.0);
        for item in &page.items {
            match item {
                PageItem::Text { y: item_y, line } => {
                    let y = paper.top() + (preview.margin_top + *item_y) * scale;
                    let align_offset = match line.align {
                        Align::Left | Align::Full => 0.0,
                        Align::Center => ((usable - line.indent - line.width) * 0.5).max(0.0),
                        Align::Right => (usable - line.indent - line.width).max(0.0),
                    };
                    let x = paper.left() + (preview.margin_left + line.indent + align_offset) * scale;
                    let spaces = line
                        .runs
                        .iter()
                        .map(|r| r.text.matches(' ').count())
                        .sum::<usize>();
                    let extra = if line.justify && spaces > 0 {
                        ((usable - line.indent - line.width).max(0.0) / spaces as f32) * scale
                    } else {
                        0.0
                    };
                    if extra > 0.2 {
                        let mut cx = x;
                        for run in &line.runs {
                            let mut rest = run.text.as_str();
                            while !rest.is_empty() {
                                if let Some(at) = rest.find(' ') {
                                    let word = &rest[..at];
                                    if !word.is_empty() {
                                        cx += paint_text_chunk(
                                            ctx,
                                            &clip,
                                            word,
                                            run.style,
                                            preview,
                                            scale,
                                            cx,
                                            y,
                                            pal,
                                        );
                                    }
                                    cx += paint_text_chunk(
                                        ctx,
                                        &clip,
                                        " ",
                                        run.style,
                                        preview,
                                        scale,
                                        cx,
                                        y,
                                        pal,
                                    ) + extra;
                                    rest = &rest[at + 1..];
                                } else {
                                    cx += paint_text_chunk(
                                        ctx,
                                        &clip,
                                        rest,
                                        run.style,
                                        preview,
                                        scale,
                                        cx,
                                        y,
                                        pal,
                                    );
                                    rest = "";
                                }
                            }
                        }
                    } else {
                        let mut job = egui::text::LayoutJob::default();
                        for run in &line.runs {
                            let fmt = text_format(run.style, preview, scale, pal);
                            job.append(&run.text, 0.0, fmt);
                        }
                        let galley = ctx.fonts(|f| f.layout_job(job));
                        clip.galley(Pos2::new(x, y), galley, pal.paper_ink);
                    }
                }
                PageItem::TableRow(tr) => {
                    let row_top = paper.top() + (preview.margin_top + tr.y_top) * scale;
                    let row_bot = row_top + tr.height * scale;
                    for cell in &tr.cells {
                        let cell_left = paper.left() + (preview.margin_left + cell.x) * scale;
                        let cell_right = cell_left + cell.w * scale;
                        let cell_rect = Rect::from_min_max(
                            Pos2::new(cell_left, row_top),
                            Pos2::new(cell_right, row_bot),
                        )
                        .intersect(paper_clip_rect);
                        let cell_clip = painter.with_clip_rect(cell_rect);
                        let inner_w = (cell.w - 2.0 * tr.pad_x).max(0.0);
                        for (li, cl) in cell.lines.iter().enumerate() {
                            if cl.runs.is_empty() {
                                continue;
                            }
                            let align_off = match cell.align {
                                Align::Left | Align::Full => 0.0,
                                Align::Center => ((inner_w - cl.width) * 0.5).max(0.0),
                                Align::Right => (inner_w - cl.width).max(0.0),
                            };
                            let cx = cell_left + (tr.pad_x + align_off) * scale;
                            let cy = row_top + (tr.pad_y + li as f32 * line_h) * scale;
                            let mut job = egui::text::LayoutJob::default();
                            for run in &cl.runs {
                                job.append(&run.text, 0.0, text_format(run.style, preview, scale, pal));
                            }
                            let galley = ctx.fonts(|f| f.layout_job(job));
                            cell_clip.galley(Pos2::new(cx, cy), galley, pal.paper_ink);
                        }
                    }
                    if tr.borders {
                        let stroke = Stroke::new((0.6 * scale).max(0.6), pal.paper_ink);
                        let x_start = paper.left() + preview.margin_left * scale;
                        let x_end = tr
                            .cells
                            .last()
                            .map(|c| paper.left() + (preview.margin_left + c.x + c.w) * scale)
                            .unwrap_or(x_start);
                        if tr.top_border {
                            clip.line_segment(
                                [Pos2::new(x_start, row_top), Pos2::new(x_end, row_top)],
                                stroke,
                            );
                        }
                        if tr.bottom_border {
                            clip.line_segment(
                                [Pos2::new(x_start, row_bot), Pos2::new(x_end, row_bot)],
                                stroke,
                            );
                        }
                        if tr.double_bottom {
                            let y2 = row_bot - (1.8 * scale).max(1.5);
                            clip.line_segment(
                                [Pos2::new(x_start, y2), Pos2::new(x_end, y2)],
                                stroke,
                            );
                        }
                        for cell in &tr.cells {
                            let vx = paper.left() + (preview.margin_left + cell.x) * scale;
                            clip.line_segment(
                                [Pos2::new(vx, row_top), Pos2::new(vx, row_bot)],
                                stroke,
                            );
                        }
                        clip.line_segment(
                            [Pos2::new(x_end, row_top), Pos2::new(x_end, row_bot)],
                            stroke,
                        );
                    }
                }
            }
        }
        // Page number in the quiet area at the foot of the sheet.
        let num_y = (preview.margin_bottom * 0.42).clamp(16.0, 30.0) * scale;
        clip.text(
            Pos2::new(paper.center().x, paper.bottom() - num_y),
            Align2::CENTER_CENTER,
            format!("{}", page_index + 1),
            FontId::new(
                10.0 * scale,
                theme::urw_family(preview.base_font, Style::default()),
            ),
            pal.paper_dim,
        );
    }

    if max_scroll > 0.5 {
        let track = Rect::from_min_max(
            Pos2::new(area.right() - 9.0, area.top() + 8.0),
            Pos2::new(area.right() - 5.0, area.bottom() - 8.0),
        );
        view.rect_filled(track, 2.0, Color32::from_rgb(52, 52, 62));
        let frac = view_h / size.y;
        let thumb_h = (track.height() * frac).max(24.0);
        let travel = (track.height() - thumb_h).max(0.0);
        let pos = if max_scroll > 0.0 {
            scroll / max_scroll
        } else {
            0.0
        };
        let thumb = Rect::from_min_size(
            Pos2::new(track.left(), track.top() + travel * pos),
            Vec2::new(track.width(), thumb_h),
        );
        view.rect_filled(thumb, 2.0, Color32::from_rgb(150, 150, 165));
    }
    max_scroll
}


fn view_scale(preview: &Preview, area: Rect, zoom: u8) -> f32 {
    let fit_page = ((area.width() - 80.0) / preview.paper_w)
        .min((area.height() - 40.0) / preview.paper_h)
        .clamp(0.2, 1.25);
    let fit_width = ((area.width() - 80.0) / preview.paper_w).clamp(0.2, 2.5);
    // "100%" is the page at its real physical size: a PDF point is 1/72
    // inch, while an egui point is 1/96 inch.
    let actual: f32 = 4.0 / 3.0;
    match zoom {
        0 => fit_page,
        2 => fit_width,
        _ => actual.min(fit_width),
    }
}

/// How far the page can scroll at this zoom, so the caller can clamp input.
pub fn scroll_max(preview: &Preview, area: Rect, zoom: u8) -> f32 {
    let scale = view_scale(preview, area, zoom);
    (preview.paper_h * scale - (area.height() - 12.0).max(10.0)).max(0.0)
}

fn text_format(style: Style, preview: &Preview, scale: f32, pal: &Palette) -> egui::TextFormat {
    let font_idx = style.font.unwrap_or(preview.base_font);
    let pt = style
        .size
        .map(|s| (s as f32 / preview.base_size as f32) * preview.size * scale)
        .unwrap_or(preview.size * scale);
    let underline = if style.underline {
        Stroke::new((preview.size * scale * 0.055).max(0.6), pal.paper_ink)
    } else {
        Stroke::NONE
    };
    egui::TextFormat {
        font_id: FontId::new(pt, theme::urw_family(font_idx, style)),
        color: pal.paper_ink,
        underline,
        ..Default::default()
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_text_chunk(
    ctx: &egui::Context,
    clip: &egui::Painter,
    text: &str,
    style: Style,
    preview: &Preview,
    scale: f32,
    x: f32,
    y: f32,
    pal: &Palette,
) -> f32 {
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0.0, text_format(style, preview, scale, pal));
    let galley = ctx.fonts(|f| f.layout_job(job));
    let width = galley.size().x;
    clip.galley(Pos2::new(x, y), galley, pal.paper_ink);
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_justification_marks_wrapped_lines() {
        let text = "word ".repeat(60);
        let doc = Doc::from_markup("T.WPD", &format!("\\J{}\n", text));
        let prev = build_for_test(&doc);
        let first = prev.pages[0].text_lines().next().unwrap();
        assert_eq!(first.align, Align::Full);
        assert!(first.justify);
        let last_page = prev.pages.last().unwrap();
        assert!(!last_page.text_lines().last().unwrap().justify);
    }

    #[test]
    fn printed_page_wraps_in_its_own_face_not_the_screens_columns() {
        let text = "The quick brown fox jumps over the lazy dog while the printer waits. ".repeat(6);
        let doc = Doc::from_plain("T.WPD", &text);
        let prev = build_for_test(&doc);
        let screen = crate::model::wrap_ranges(&doc.paras[0].chars, 0, 40);
        let lines: Vec<String> = prev.pages[0]
            .text_lines()
            .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect::<String>())
            .collect();
        assert!(lines.len() < screen.len());
        assert!(lines[0].chars().count() > 45);
        let usable = prev.paper_w - prev.margin_left - prev.margin_right;
        for line in prev.pages[0].text_lines() {
            assert!(line.width <= usable + 0.5, "line overflows the paper");
        }
    }

    #[test]
    fn cursor_position_finds_its_printed_page() {
        let mut text = String::new();
        for _ in 0..90 {
            text.push_str("A line on the printed page.\n");
        }
        let doc = Doc::from_plain("T.WPD", &text);
        let prev = build_for_test(&doc);
        assert!(prev.pages.len() > 1);
        let last_para = doc.paras.len() - 2;
        let last_char = doc.paras[last_para].chars.len();
        assert_eq!(prev.page_for_pos(Pos::new(last_para, last_char)), prev.pages.len() - 1);
    }

    #[test]
    fn base_point_size_changes_the_page() {
        let mut doc = Doc::from_plain("T.WPD", &"A line of ordinary words. ".repeat(120));
        let small = build_for_test(&doc);
        doc.base_size = 18;
        let large = build_for_test(&doc);
        assert!(large.line_height() > small.line_height());
        assert!(large.pages.len() > small.pages.len());
    }

    #[test]
    fn letter_page_at_twelve_point_has_classic_columns() {
        let doc = Doc::new("T.WPD");
        assert_eq!(doc.page_columns(), 78);
    }

    #[test]
    fn table_wraps_respects_widths_and_paginates() {
        let mut doc = Doc::new("TBL.WPD");
        doc.insert_table(2, 45, true, true);
        doc.table_adjust_col_width(4); // col 0 = 160, col 1 = 100
        doc.cursor = Pos::cell(0, 0, 0, 0);
        doc.insert_text(
            "A fairly long description inside the first table cell so it wraps across lines.",
            Style::default(),
        );
        doc.cursor = Pos::cell(0, 44, 1, 0);
        doc.insert_text("End row", Style::default());

        let prev = build_for_test(&doc);
        assert!(prev.pages.len() > 1, "45-row table should span multiple pages");
        assert_eq!(prev.page_for_pos(Pos::cell(0, 44, 1, 0)), prev.pages.len() - 1);

        let first_row = match &prev.pages[0].items[0] {
            PageItem::TableRow(tr) => tr,
            _ => panic!("expected table row"),
        };
        assert!(first_row.double_bottom);
        assert!(first_row.cells[0].w > first_row.cells[1].w);
        assert!(first_row.cells[0].lines.len() >= 2);

        // Continuation row on page 2 gets a top border.
        let p2_first = match &prev.pages[1].items[0] {
            PageItem::TableRow(tr) => tr,
            _ => panic!("expected table row on page 2"),
        };
        assert!(p2_first.top_border);
    }
}