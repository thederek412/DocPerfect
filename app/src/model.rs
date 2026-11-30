//! The document model: styled characters grouped into paragraphs, a cursor,
//! a block selection, an undo stack and the small plain-text file format.

use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    /// Explicit font override index into `theme::URW_FACES`. If `None`,
    /// inherits the document's `base_font`.
    pub font: Option<usize>,
    /// Explicit point size override (e.g. 10, 12, 14, 18, 24). If `None`,
    /// inherits the document's `base_size`.
    pub size: Option<u8>,
}

impl Style {
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Full,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ch {
    pub c: char,
    pub style: Style,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableCell {
    pub chars: Vec<Ch>,
    pub align: Align,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            chars: Vec::new(),
            align: Align::Left,
        }
    }
}

impl TableCell {
    pub fn text(&self) -> String {
        self.chars.iter().map(|c| c.c).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub cols: usize,
    pub col_widths: Vec<u16>,
    pub rows: Vec<Vec<TableCell>>,
    pub borders: bool,
    pub header_rule: bool,
}

impl Table {
    pub fn new(cols: usize, rows: usize, borders: bool, header_rule: bool) -> Self {
        let cols = cols.clamp(1, 10);
        let rows = rows.clamp(1, 50);
        Self {
            cols,
            col_widths: vec![100; cols],
            rows: vec![vec![TableCell::default(); cols]; rows],
            borders,
            header_rule,
        }
    }

    pub fn cell_address(row: usize, col: usize) -> String {
        let letter = (b'A' + col.min(25) as u8) as char;
        format!("{}{}", letter, row + 1)
    }

    pub fn col_width_percent(&self, col: usize) -> usize {
        let sum: usize = self.col_widths.iter().map(|&w| w as usize).sum();
        if sum == 0 {
            100 / self.cols.max(1)
        } else {
            let w = self.col_widths.get(col).copied().unwrap_or(100) as usize;
            ((w * 100 + sum / 2) / sum).max(1)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Para {
    pub chars: Vec<Ch>,
    pub align: Align,
    pub page_break: bool,
    /// Extra indentation in character cells.
    pub indent: u16,
    pub table: Option<Table>,
}

impl Default for Para {
    fn default() -> Self {
        Self {
            chars: Vec::new(),
            align: Align::Left,
            page_break: false,
            indent: 0,
            table: None,
        }
    }
}

impl Para {
    pub fn text(&self) -> String {
        if let Some(table) = &self.table {
            let mut out = String::new();
            for (ri, row) in table.rows.iter().enumerate() {
                if ri > 0 {
                    out.push('\n');
                }
                for (ci, cell) in row.iter().enumerate() {
                    if ci > 0 {
                        out.push('\t');
                    }
                    out.push_str(&cell.text());
                }
            }
            out
        } else {
            self.chars.iter().map(|c| c.c).collect()
        }
    }
}

/// Soft-wraps a single line of characters at `avail` columns without minimum
/// column clamping, used both by paragraphs and table cells.
pub fn wrap_chars_at(chars: &[Ch], avail: usize) -> Vec<(usize, usize)> {
    let avail = avail.max(1);
    if chars.is_empty() {
        return vec![(0, 0)];
    }
    let len = chars.len();
    let mut out = Vec::new();
    let mut start = 0;
    while start < len {
        let mut end = (start + avail).min(len);
        if end < len {
            let mut space = None;
            for k in (start..end).rev() {
                if chars[k].c == ' ' {
                    space = Some(k);
                    break;
                }
            }
            if let Some(k) = space {
                if k > start {
                    end = k;
                }
            }
            if end <= start {
                end = (start + 1).min(len);
            }
        }
        out.push((start, end));
        if end >= len {
            break;
        }
        start = if chars[end].c == ' ' { end + 1 } else { end };
    }
    out
}

/// Splits a table cell on embedded newlines and soft-wraps each line inside
/// `avail` columns.
pub fn wrap_cell_ranges(chars: &[Ch], avail: usize) -> Vec<(usize, usize)> {
    let avail = avail.max(1);
    let mut out = Vec::new();
    let mut seg_start = 0usize;
    for (i, ch) in chars.iter().enumerate() {
        if ch.c == '\n' {
            for (a, b) in wrap_chars_at(&chars[seg_start..i], avail) {
                out.push((seg_start + a, seg_start + b));
            }
            seg_start = i + 1;
        }
    }
    for (a, b) in wrap_chars_at(&chars[seg_start..], avail) {
        out.push((seg_start + a, seg_start + b));
    }
    if out.is_empty() {
        out.push((0, 0));
    }
    out
}

/// Splits a paragraph into the same soft-wrapped lines the typing screen
/// shows, as character ranges. A line stops at the last space that fits
/// inside the column count. The printed page wraps separately in the chosen
/// face; this function shapes the character-mode writing view only.
pub fn wrap_ranges(chars: &[Ch], indent: u16, cols: usize) -> Vec<(usize, usize)> {
    let cols = cols.max(12);
    let indent = indent as usize;
    let avail = cols.saturating_sub(indent + 1).max(12);
    wrap_chars_at(chars, avail)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Default)]
pub struct Pos {
    pub p: usize,
    pub row: usize,
    pub col: usize,
    pub c: usize,
}

impl Pos {
    pub const fn new(p: usize, c: usize) -> Self {
        Self {
            p,
            row: 0,
            col: 0,
            c,
        }
    }

    pub const fn cell(p: usize, row: usize, col: usize, c: usize) -> Self {
        Self { p, row, col, c }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PaperSize {
    #[default]
    Letter,
    Legal,
    A4,
}

impl PaperSize {
    pub const ALL: [PaperSize; 3] = [PaperSize::Letter, PaperSize::Legal, PaperSize::A4];

    pub fn name(self) -> &'static str {
        match self {
            PaperSize::Letter => "Letter (8.5\" x 11\")",
            PaperSize::Legal => "Legal (8.5\" x 14\")",
            PaperSize::A4 => "A4 (210 x 297 mm)",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PaperSize::Letter => "Letter",
            PaperSize::Legal => "Legal",
            PaperSize::A4 => "A4",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "letter" => Some(PaperSize::Letter),
            "legal" => Some(PaperSize::Legal),
            "a4" => Some(PaperSize::A4),
            _ => None,
        }
    }

    /// Portrait dimensions in PostScript/PDF points (72 pt = 1 inch).
    pub fn points(self) -> (f32, f32) {
        match self {
            PaperSize::Letter => (612.0, 792.0),
            PaperSize::Legal => (612.0, 1008.0),
            PaperSize::A4 => (595.28, 841.89),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Margins {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: 1.0,
            bottom: 1.0,
            left: 1.0,
            right: 1.0,
        }
    }
}

struct Snap {
    paras: Vec<Para>,
    cursor: Pos,
}

pub struct Doc {
    pub paras: Vec<Para>,
    pub cursor: Pos,
    pub block: Option<(Pos, Pos)>,
    pub path: Option<PathBuf>,
    pub name: String,
    pub dirty: bool,
    pub scroll: usize,
    /// Index into `theme::URW_FACES`: the document's base font.
    pub base_font: usize,
    /// Base point size (default 12pt).
    pub base_size: u8,
    /// 100, 150 or 200 percent.
    pub spacing: u8,
    pub paper_size: PaperSize,
    pub landscape: bool,
    pub margins: Margins,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    last_edit: Instant,
    last_edit_pos: Pos,
}

impl Doc {
    pub fn new(name: &str) -> Self {
        Self {
            paras: vec![Para::default()],
            cursor: Pos::default(),
            block: None,
            path: None,
            name: name.to_string(),
            dirty: false,
            scroll: 0,
            base_font: crate::theme::DEFAULT_FONT,
            base_size: 12,
            spacing: 100,
            paper_size: PaperSize::Letter,
            landscape: false,
            margins: Margins::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit: Instant::now(),
            last_edit_pos: Pos::default(),
        }
    }

    pub fn page_dimensions(&self) -> (f32, f32) {
        let (w, h) = self.paper_size.points();
        if self.landscape {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// The classic character-cell page width for this paper and base size.
    /// One screen cell is half the point size wide, so 12pt letter paper
    /// gives the familiar 78 columns between one-inch margins.
    pub fn page_columns(&self) -> usize {
        let (w, _) = self.page_dimensions();
        let usable = (w - (self.margins.left + self.margins.right) * 72.0).max(72.0);
        let cell = (self.base_size as f32 * 0.5).max(3.0);
        ((usable / cell).floor() as usize).clamp(24, 120)
    }

    pub fn welcome() -> Self {
        Self::from_markup("WELCOME.WPD", WELCOME_TEXT)
    }

    pub fn from_plain(name: &str, text: &str) -> Self {
        let mut d = Self::new(name);
        d.paras.clear();
        let body = text.strip_suffix('\n').unwrap_or(text);
        if body.is_empty() {
            d.paras.push(Para::default());
        } else {
            for line in body.split('\n') {
                let line = line.trim_end_matches('\r').replace('\t', "    ");
                let chars = line
                    .chars()
                    .map(|c| Ch {
                        c,
                        style: Style::default(),
                    })
                    .collect();
                d.paras.push(Para {
                    chars,
                    ..Para::default()
                });
            }
        }
        d.ensure_valid();
        d.dirty = false;
        d
    }

    /// Reads the small markup format. Backslash letters are formatting codes;
    /// a literal backslash is written as two backslashes.
    pub fn from_markup(name: &str, text: &str) -> Self {
        let mut d = Self::new(name);
        d.paras.clear();
        let mut text = text
            .strip_prefix("\\#WPD1\r\n")
            .or_else(|| text.strip_prefix("\\#WPD1\n"))
            .unwrap_or(text);
        // The optional second header line names the document's base font in
        // PostScript form, for example `\#FONT Times-Roman`.
        if let Some(rest) = text.strip_prefix("\\#FONT ") {
            let (name, tail) = match rest.split_once('\n') {
                Some((name, tail)) => (name, tail),
                None => (rest, ""),
            };
            if let Some(index) = crate::theme::urw_index(name) {
                d.base_font = index;
            }
            text = tail;
        }
        if let Some(rest) = text.strip_prefix("\\#SIZE ") {
            let (sz, tail) = match rest.split_once('\n') {
                Some((sz, tail)) => (sz, tail),
                None => (rest, ""),
            };
            if let Ok(s) = sz.trim().parse::<u8>() {
                d.base_size = s;
            }
            text = tail;
        }
        if let Some(rest) = text.strip_prefix("\\#PAGE ") {
            let (spec, tail) = match rest.split_once('\n') {
                Some((spec, tail)) => (spec, tail),
                None => (rest, ""),
            };
            let parts: Vec<&str> = spec.split_whitespace().collect();
            if let Some(ps) = parts.first().and_then(|s| PaperSize::from_code(s)) {
                d.paper_size = ps;
            }
            if let Some(orient) = parts.get(1) {
                d.landscape = orient.eq_ignore_ascii_case("landscape");
            }
            if parts.len() >= 6 {
                let parse_m = |idx: usize, def: f32| -> f32 {
                    parts[idx]
                        .parse::<f32>()
                        .ok()
                        .map(|v| v.clamp(0.25, 3.0))
                        .unwrap_or(def)
                };
                d.margins = Margins {
                    top: parse_m(2, 1.0),
                    bottom: parse_m(3, 1.0),
                    left: parse_m(4, 1.0),
                    right: parse_m(5, 1.0),
                };
            }
            text = tail;
        }
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines: Vec<&str> = body.split('\n').collect();
        let mut idx = 0usize;
        while idx < lines.len() {
            let line = lines[idx].trim_end_matches('\r');
            if let Some(spec) = line.strip_prefix("\\#TABLE ") {
                let mut cols = 2usize;
                let mut col_widths: Vec<u16> = Vec::new();
                let mut borders = true;
                let mut header_rule = true;
                let mut page_break = false;
                for tok in spec.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("cols=") {
                        cols = v.parse::<usize>().unwrap_or(2).clamp(1, 10);
                    } else if let Some(v) = tok.strip_prefix("widths=") {
                        col_widths = v
                            .split(',')
                            .filter_map(|n| n.parse::<u16>().ok())
                            .map(|w| w.clamp(30, 400))
                            .collect();
                    } else if let Some(v) = tok.strip_prefix("borders=") {
                        borders = v != "0";
                    } else if let Some(v) = tok.strip_prefix("header=") {
                        header_rule = v != "0";
                    } else if let Some(v) = tok.strip_prefix("page_break=") {
                        page_break = v == "1";
                    }
                }
                col_widths.resize(cols, 100);
                col_widths.truncate(cols);
                idx += 1;
                let mut rows: Vec<Vec<TableCell>> = Vec::new();
                while idx < lines.len() {
                    let cur = lines[idx].trim_end_matches('\r');
                    if cur == "\\#ENDTABLE" {
                        idx += 1;
                        break;
                    }
                    if cur == "\\#ROW" {
                        idx += 1;
                        let mut row_cells = Vec::with_capacity(cols);
                        for _ in 0..cols {
                            if idx >= lines.len() {
                                break;
                            }
                            let cl = lines[idx].trim_end_matches('\r');
                            if cl == "\\#ROW" || cl == "\\#ENDTABLE" {
                                break;
                            }
                            let (chars, align, _, _) = parse_styled_line(cl, true);
                            row_cells.push(TableCell { chars, align });
                            idx += 1;
                        }
                        while row_cells.len() < cols {
                            row_cells.push(TableCell::default());
                        }
                        if rows.len() < 50 {
                            rows.push(row_cells);
                        }
                    } else {
                        idx += 1;
                    }
                }
                if rows.is_empty() {
                    rows.push(vec![TableCell::default(); cols]);
                }
                d.paras.push(Para {
                    chars: Vec::new(),
                    align: Align::Left,
                    page_break,
                    indent: 0,
                    table: Some(Table {
                        cols,
                        col_widths,
                        rows,
                        borders,
                        header_rule,
                    }),
                });
                continue;
            }

            let (chars, align, page_break, indent) = parse_styled_line(line, false);
            d.paras.push(Para {
                chars,
                align,
                page_break,
                indent,
                table: None,
            });
            idx += 1;
        }
        if d.paras.is_empty() {
            d.paras.push(Para::default());
        }
        d.ensure_valid();
        d.dirty = false;
        d
    }

    pub fn to_markup(&self) -> String {
        let mut out = format!(
            "\\#WPD1\n\\#FONT {}\n\\#SIZE {}\n",
            crate::theme::urw_name(self.base_font),
            self.base_size
        );
        if self.paper_size != PaperSize::Letter || self.landscape || self.margins != Margins::default()
        {
            out.push_str(&format!(
                "\\#PAGE {} {} {:.2} {:.2} {:.2} {:.2}\n",
                self.paper_size.code(),
                if self.landscape { "landscape" } else { "portrait" },
                self.margins.top,
                self.margins.bottom,
                self.margins.left,
                self.margins.right
            ));
        }
        for p in &self.paras {
            if let Some(table) = &p.table {
                let widths = table
                    .col_widths
                    .iter()
                    .map(|w| w.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                out.push_str(&format!(
                    "\\#TABLE cols={} widths={} borders={} header={} page_break={}\n",
                    table.cols,
                    widths,
                    if table.borders { 1 } else { 0 },
                    if table.header_rule { 1 } else { 0 },
                    if p.page_break { 1 } else { 0 },
                ));
                for row in &table.rows {
                    out.push_str("\\#ROW\n");
                    for cell in row {
                        out.push_str(&format_styled_line(&cell.chars, cell.align, false, 0, true));
                        out.push('\n');
                    }
                }
                out.push_str("\\#ENDTABLE\n");
            } else {
                out.push_str(&format_styled_line(
                    &p.chars,
                    p.align,
                    p.page_break,
                    p.indent,
                    false,
                ));
                out.push('\n');
            }
        }
        out
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for (i, p) in self.paras.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&p.text());
        }
        out
    }

    pub fn is_in_table(&self) -> bool {
        self.paras
            .get(self.cursor.p)
            .and_then(|p| p.table.as_ref())
            .is_some()
    }

    pub fn current_table(&self) -> Option<&Table> {
        self.paras.get(self.cursor.p).and_then(|p| p.table.as_ref())
    }

    pub fn chars_at(&self, pos: Pos) -> &[Ch] {
        let p = &self.paras[pos.p];
        if let Some(table) = &p.table {
            let r = pos.row.min(table.rows.len().saturating_sub(1));
            let c = pos.col.min(table.cols.saturating_sub(1));
            &table.rows[r][c].chars
        } else {
            &p.chars
        }
    }

    pub fn chars_at_mut(&mut self, pos: Pos) -> &mut Vec<Ch> {
        let p = &mut self.paras[pos.p];
        if let Some(table) = &mut p.table {
            let r = pos.row.min(table.rows.len().saturating_sub(1));
            let c = pos.col.min(table.cols.saturating_sub(1));
            &mut table.rows[r][c].chars
        } else {
            &mut p.chars
        }
    }

    pub fn para_end_pos(&self, p: usize) -> Pos {
        let p = p.min(self.paras.len().saturating_sub(1));
        if let Some(table) = &self.paras[p].table {
            let row = table.rows.len().saturating_sub(1);
            let col = table.cols.saturating_sub(1);
            let c = table.rows[row][col].chars.len();
            Pos::cell(p, row, col, c)
        } else {
            Pos::new(p, self.paras[p].chars.len())
        }
    }

    pub fn end_pos(&self) -> Pos {
        self.para_end_pos(self.paras.len().saturating_sub(1))
    }

    fn clamp_pos(&self, mut pos: Pos) -> Pos {
        if self.paras.is_empty() {
            return Pos::default();
        }
        pos.p = pos.p.min(self.paras.len() - 1);
        if let Some(table) = &self.paras[pos.p].table {
            pos.row = pos.row.min(table.rows.len().saturating_sub(1));
            pos.col = pos.col.min(table.cols.saturating_sub(1));
            let max = table.rows[pos.row][pos.col].chars.len();
            pos.c = pos.c.min(max);
        } else {
            pos.row = 0;
            pos.col = 0;
            let max = self.paras[pos.p].chars.len();
            pos.c = pos.c.min(max);
        }
        pos
    }

    pub fn ensure_valid(&mut self) {
        if self.paras.is_empty() {
            self.paras.push(Para::default());
        }
        self.cursor = self.clamp_pos(self.cursor);
        if let Some((a, b)) = self.block {
            if a.p >= self.paras.len() || b.p >= self.paras.len() {
                self.block = None;
            } else {
                self.block = Some((self.clamp_pos(a), self.clamp_pos(b)));
            }
        }
    }

    // ----- undo -------------------------------------------------------

    fn snapshot(&mut self) {
        self.undo.push(Snap {
            paras: self.paras.clone(),
            cursor: self.cursor,
        });
        if self.undo.len() > 160 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Call before a discrete action (formatting, deletion, paste...).
    pub fn begin_action(&mut self) {
        self.snapshot();
        // Break the typing group so the next keystroke starts a new undo step.
        self.last_edit = Instant::now() - Duration::from_secs(10);
        self.last_edit_pos = self.cursor;
    }

    /// Call before typing; consecutive keystrokes become one undo step.
    pub fn begin_typing(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.last_edit) > Duration::from_millis(800)
            || self.last_edit_pos != self.cursor
        {
            self.snapshot();
        }
        self.last_edit = now;
    }

    pub fn undo(&mut self) -> bool {
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snap {
                paras: self.paras.clone(),
                cursor: self.cursor,
            });
            self.paras = s.paras;
            self.cursor = s.cursor;
            self.block = None;
            self.dirty = true;
            self.ensure_valid();
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snap {
                paras: self.paras.clone(),
                cursor: self.cursor,
            });
            self.paras = s.paras;
            self.cursor = s.cursor;
            self.block = None;
            self.dirty = true;
            self.ensure_valid();
            true
        } else {
            false
        }
    }

    // ----- selection --------------------------------------------------

    pub fn selection(&self) -> Option<(Pos, Pos)> {
        self.block.map(|(a, b)| if a <= b { (a, b) } else { (b, a) })
    }

    pub fn has_block(&self) -> bool {
        self.block.is_some()
    }

    pub fn selected_text(&self) -> String {
        let Some((a, b)) = self.selection() else {
            return String::new();
        };
        let mut out = String::new();
        let last_p = self.paras.len().saturating_sub(1);
        for p in a.p..=b.p.min(last_p) {
            if p > a.p {
                out.push('\n');
            }
            let para = &self.paras[p];
            if let Some(table) = &para.table {
                let r0 = if p == a.p { a.row.min(table.rows.len().saturating_sub(1)) } else { 0 };
                let r1 = if p == b.p { b.row.min(table.rows.len().saturating_sub(1)) } else { table.rows.len().saturating_sub(1) };
                for r in r0..=r1 {
                    if r > r0 {
                        out.push('\n');
                    }
                    let c0 = if p == a.p && r == a.row { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                    let c1 = if p == b.p && r == b.row { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                    for col in c0..=c1 {
                        if col > c0 {
                            out.push('\t');
                        }
                        let chars = &table.rows[r][col].chars;
                        let start = if p == a.p && r == a.row && col == a.col { a.c.min(chars.len()) } else { 0 };
                        let end = if p == b.p && r == b.row && col == b.col { b.c.min(chars.len()) } else { chars.len() };
                        if start < end {
                            out.extend(chars[start..end].iter().map(|c| c.c));
                        }
                    }
                }
            } else {
                let start = if p == a.p { a.c.min(para.chars.len()) } else { 0 };
                let end = if p == b.p {
                    b.c.min(para.chars.len())
                } else {
                    para.chars.len()
                };
                if start < end {
                    out.extend(para.chars[start..end].iter().map(|c| c.c));
                }
            }
        }
        out
    }

    pub fn delete_block(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            return false;
        };
        self.block = None;
        self.delete_range(a, b)
    }

    /// Removes everything between two ordered positions.
    pub fn delete_range(&mut self, a: Pos, b: Pos) -> bool {
        if a == b {
            self.cursor = a;
            return false;
        }
        if a == Pos::default() && b == self.end_pos() {
            self.paras = vec![Para::default()];
            self.cursor = Pos::default();
            self.dirty = true;
            return true;
        }
        if a.p == b.p {
            if let Some(table) = &mut self.paras[a.p].table {
                let r0 = a.row.min(table.rows.len().saturating_sub(1));
                let r1 = b.row.min(table.rows.len().saturating_sub(1));
                for r in r0..=r1 {
                    let c0 = if r == r0 { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                    let c1 = if r == r1 { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                    for col in c0..=c1 {
                        let chars = &mut table.rows[r][col].chars;
                        let start = if r == r0 && col == a.col { a.c.min(chars.len()) } else { 0 };
                        let end = if r == r1 && col == b.col { b.c.min(chars.len()) } else { chars.len() };
                        if start < end {
                            chars.drain(start..end);
                        }
                    }
                }
            } else {
                let end = b.c.min(self.paras[a.p].chars.len());
                let start = a.c.min(end);
                self.paras[a.p].chars.drain(start..end);
            }
        } else if self.paras[a.p].table.is_none() && self.paras[b.p].table.is_none() {
            let tail: Vec<Ch> = {
                let last = &self.paras[b.p];
                let start = b.c.min(last.chars.len());
                last.chars[start..].to_vec()
            };
            let cut = a.c.min(self.paras[a.p].chars.len());
            self.paras[a.p].chars.truncate(cut);
            self.paras[a.p].chars.extend(tail);
            let from = (a.p + 1).min(self.paras.len());
            let to = (b.p + 1).min(self.paras.len());
            if from < to {
                self.paras.drain(from..to);
            }
        } else {
            // Selection spans across a table boundary: clear within endpoint
            // paragraphs/tables and drop intermediate paragraphs.
            if let Some(table) = &mut self.paras[a.p].table {
                let r0 = a.row.min(table.rows.len().saturating_sub(1));
                for r in r0..table.rows.len() {
                    let c0 = if r == r0 { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                    for col in c0..table.cols {
                        let chars = &mut table.rows[r][col].chars;
                        if r == r0 && col == a.col {
                            chars.truncate(a.c.min(chars.len()));
                        } else {
                            chars.clear();
                        }
                    }
                }
            } else {
                let cut = a.c.min(self.paras[a.p].chars.len());
                self.paras[a.p].chars.truncate(cut);
            }
            if let Some(table) = &mut self.paras[b.p].table {
                let r1 = b.row.min(table.rows.len().saturating_sub(1));
                for r in 0..=r1 {
                    let c1 = if r == r1 { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                    for col in 0..=c1 {
                        let chars = &mut table.rows[r][col].chars;
                        if r == r1 && col == b.col {
                            let end = b.c.min(chars.len());
                            chars.drain(..end);
                        } else {
                            chars.clear();
                        }
                    }
                }
            } else {
                let end = b.c.min(self.paras[b.p].chars.len());
                self.paras[b.p].chars.drain(..end);
            }
            let from = (a.p + 1).min(self.paras.len());
            let to = b.p.min(self.paras.len());
            if from < to {
                self.paras.drain(from..to);
            }
        }
        self.cursor = a;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn select_all(&mut self) {
        let end = self.end_pos();
        self.block = Some((Pos::default(), end));
        self.cursor = end;
    }

    /// Block the sentence around the cursor, including its end punctuation.
    pub fn select_sentence(&mut self) {
        let cur_pos = self.cursor;
        let chars = self.chars_at(cur_pos);
        let len = chars.len();
        let cur = cur_pos.c.min(len);
        let mut start = cur;
        while start > 0 && !matches!(chars[start - 1].c, '.' | '!' | '?') {
            start -= 1;
        }
        while start < len && chars[start].c.is_whitespace() {
            start += 1;
        }
        let mut end = cur.max(start);
        while end < len {
            let c = chars[end].c;
            end += 1;
            if matches!(c, '.' | '!' | '?') {
                while end < len && matches!(chars[end].c, '"' | '\'' | ')' | ']' | '}') {
                    end += 1;
                }
                break;
            }
        }
        let s = Pos::cell(cur_pos.p, cur_pos.row, cur_pos.col, start);
        let e = Pos::cell(cur_pos.p, cur_pos.row, cur_pos.col, end);
        self.block = Some((s, e));
        self.cursor = e;
        self.dirty = true;
    }

    /// Block the whole paragraph (or current table cell) that the cursor is in.
    pub fn select_paragraph(&mut self) {
        let cur_pos = self.cursor;
        let end = self.chars_at(cur_pos).len();
        let s = Pos::cell(cur_pos.p, cur_pos.row, cur_pos.col, 0);
        let e = Pos::cell(cur_pos.p, cur_pos.row, cur_pos.col, end);
        self.block = Some((s, e));
        self.cursor = e;
        self.dirty = true;
    }

    fn word_bounds(chars: &[Ch], at: usize) -> (usize, usize) {
        let is_word = |c: char| c.is_alphanumeric() || c == '\'' || c == '-';
        let len = chars.len();
        let mut a = at.min(len);
        let mut b = a;
        if a >= len || !is_word(chars[a].c) {
            if a == 0 || !is_word(chars[a - 1].c) {
                return (a, a);
            }
            b = a;
            a -= 1;
        }
        while a > 0 && is_word(chars[a - 1].c) {
            a -= 1;
        }
        while b < len && is_word(chars[b].c) {
            b += 1;
        }
        (a, b)
    }

    pub fn for_each_block_slice_mut(&mut self, a: Pos, b: Pos, mut f: impl FnMut(&mut [Ch])) {
        let last_p = self.paras.len().saturating_sub(1);
        for p in a.p..=b.p.min(last_p) {
            if let Some(table) = &mut self.paras[p].table {
                let r0 = if p == a.p { a.row.min(table.rows.len().saturating_sub(1)) } else { 0 };
                let r1 = if p == b.p { b.row.min(table.rows.len().saturating_sub(1)) } else { table.rows.len().saturating_sub(1) };
                for r in r0..=r1 {
                    let c0 = if p == a.p && r == a.row { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                    let c1 = if p == b.p && r == b.row { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                    for col in c0..=c1 {
                        let chars = &mut table.rows[r][col].chars;
                        let start = if p == a.p && r == a.row && col == a.col { a.c.min(chars.len()) } else { 0 };
                        let end = if p == b.p && r == b.row && col == b.col { b.c.min(chars.len()) } else { chars.len() };
                        if start < end {
                            f(&mut chars[start..end]);
                        }
                    }
                }
            } else {
                let chars = &mut self.paras[p].chars;
                let start = if p == a.p { a.c.min(chars.len()) } else { 0 };
                let end = if p == b.p { b.c.min(chars.len()) } else { chars.len() };
                if start < end {
                    f(&mut chars[start..end]);
                }
            }
        }
    }

    /// Convert the block, or the word at the cursor, to upper or lower case.
    pub fn convert_case(&mut self, upper: bool) {
        let (a, b) = if let Some(sel) = self.selection() {
            sel
        } else {
            let cur = self.cursor;
            let (s, e) = Self::word_bounds(self.chars_at(cur), cur.c);
            (
                Pos::cell(cur.p, cur.row, cur.col, s),
                Pos::cell(cur.p, cur.row, cur.col, e),
            )
        };
        if a == b {
            return;
        }
        self.for_each_block_slice_mut(a, b, |slice| {
            for ch in slice {
                let mapped = if upper {
                    ch.c.to_uppercase().next()
                } else {
                    ch.c.to_lowercase().next()
                };
                if let Some(first) = mapped {
                    ch.c = first;
                }
            }
        });
        self.dirty = true;
    }

    /// The first position of a 1-based hard page. The window's Pg and Go to
    /// Page use the printed layout instead; this stays for file-level use.
    #[allow(dead_code)]
    pub fn page_start(&self, page: usize) -> Pos {
        let wanted = page.max(1);
        if wanted == 1 {
            return Pos::default();
        }
        let mut page_no = 1usize;
        let mut last = Pos::default();
        for (i, p) in self.paras.iter().enumerate() {
            if p.page_break {
                page_no += 1;
                if page_no <= wanted {
                    last = Pos::new(i, 0);
                } else {
                    break;
                }
            }
        }
        last
    }

    // ----- editing ----------------------------------------------------

    pub fn insert_text(&mut self, text: &str, style: Style) {
        for c in text.chars() {
            match c {
                '\n' => {
                    if self.is_in_table() {
                        self.insert_char('\n', style);
                    } else {
                        self.split_paragraph();
                    }
                }
                '\t' => self.insert_tab(style),
                '\r' => {}
                _ => self.insert_char(c, style),
            }
        }
        self.last_edit = Instant::now();
        self.last_edit_pos = self.cursor;
        self.dirty = true;
        self.ensure_valid();
    }

    /// Typeover mode: new characters replace the character under the cursor.
    pub fn overwrite_text(&mut self, text: &str, style: Style) {
        for c in text.chars() {
            match c {
                '\n' => {
                    if self.is_in_table() {
                        self.insert_char('\n', style);
                    } else {
                        self.split_paragraph();
                    }
                }
                '\t' => self.insert_tab(style),
                '\r' => {}
                _ => {
                    let cur = self.cursor;
                    if cur.c < self.chars_at(cur).len() {
                        self.delete_forward();
                    }
                    self.insert_char(c, style);
                }
            }
        }
        self.last_edit = Instant::now();
        self.last_edit_pos = self.cursor;
        self.dirty = true;
        self.ensure_valid();
    }

    pub fn insert_char(&mut self, c: char, style: Style) {
        if self.block.is_some() {
            self.delete_block();
        }
        let cur = self.cursor;
        let chars = self.chars_at_mut(cur);
        let i = cur.c.min(chars.len());
        chars.insert(i, Ch { c, style });
        self.cursor.c = i + 1;
        self.dirty = true;
    }

    fn insert_tab(&mut self, style: Style) {
        // Word-processor tab stops every five cells.
        let col = self.cursor.c;
        let mut n = 5 - (col % 5);
        if n == 0 {
            n = 5;
        }
        for _ in 0..n {
            self.insert_char(' ', style);
        }
    }

    pub fn split_paragraph(&mut self) {
        if self.block.is_some() {
            self.delete_block();
        }
        if self.is_in_table() {
            let style = self.style_at_cursor();
            self.insert_char('\n', style);
            return;
        }
        let p = self.cursor.p;
        let i = self.cursor.c.min(self.paras[p].chars.len());
        let rest = self.paras[p].chars.split_off(i);
        let indent = self.paras[p].indent;
        let align = if self.paras[p].align == Align::Full {
            Align::Full
        } else {
            Align::Left
        };
        self.paras.insert(
            p + 1,
            Para {
                chars: rest,
                align,
                page_break: false,
                indent,
                table: None,
            },
        );
        self.cursor = Pos::new(p + 1, 0);
        self.dirty = true;
    }

    pub fn insert_page_break(&mut self) {
        if self.block.is_some() {
            self.delete_block();
        }
        if self.is_in_table() {
            self.paras[self.cursor.p].page_break = true;
        } else if self.cursor.c == 0 {
            self.paras[self.cursor.p].page_break = true;
        } else {
            self.split_paragraph();
            self.paras[self.cursor.p].page_break = true;
        }
        self.dirty = true;
    }

    pub fn backspace(&mut self) {
        if self.block.is_some() {
            self.delete_block();
            return;
        }
        let cur = self.cursor;
        if self.is_in_table() {
            if cur.c > 0 {
                let chars = self.chars_at_mut(cur);
                let i = cur.c - 1;
                if i < chars.len() {
                    chars.remove(i);
                    self.cursor.c = i;
                }
                self.dirty = true;
            }
        } else if cur.c > 0 {
            let i = cur.c - 1;
            if i < self.paras[cur.p].chars.len() {
                self.paras[cur.p].chars.remove(i);
                self.cursor.c = i;
            }
            self.dirty = true;
        } else if cur.p > 0 {
            if self.paras[cur.p - 1].table.is_some() {
                self.cursor = self.para_end_pos(cur.p - 1);
            } else {
                let prev_len = self.paras[cur.p - 1].chars.len();
                let removed = self.paras.remove(cur.p);
                self.paras[cur.p - 1].chars.extend(removed.chars);
                self.cursor = Pos::new(cur.p - 1, prev_len);
                self.dirty = true;
            }
        }
        self.ensure_valid();
        self.last_edit = Instant::now();
        self.last_edit_pos = self.cursor;
    }

    pub fn delete_forward(&mut self) {
        if self.block.is_some() {
            self.delete_block();
            return;
        }
        let cur = self.cursor;
        if self.is_in_table() {
            let chars = self.chars_at_mut(cur);
            if cur.c < chars.len() {
                chars.remove(cur.c);
                self.dirty = true;
            }
        } else {
            let len = self.paras[cur.p].chars.len();
            if cur.c < len {
                self.paras[cur.p].chars.remove(cur.c);
                self.dirty = true;
            } else if cur.p + 1 < self.paras.len() && self.paras[cur.p + 1].table.is_none() {
                let next = self.paras.remove(cur.p + 1);
                self.paras[cur.p].chars.extend(next.chars);
                self.dirty = true;
            }
        }
        self.ensure_valid();
        self.last_edit = Instant::now();
        self.last_edit_pos = self.cursor;
    }

    pub fn delete_word_back(&mut self) {
        if self.block.is_some() {
            self.delete_block();
            return;
        }
        let from = self.cursor;
        self.word_left(false);
        let mut to = self.cursor;
        if self.paras[from.p].table.is_some() && (to.p != from.p || to.row != from.row || to.col != from.col) {
            to = Pos::cell(from.p, from.row, from.col, 0);
        }
        self.delete_range(to, from);
        self.dirty = true;
    }

    pub fn delete_word_forward(&mut self) {
        if self.block.is_some() {
            self.delete_block();
            return;
        }
        let from = self.cursor;
        self.word_right(false);
        let mut to = self.cursor;
        if self.paras[from.p].table.is_some() && (to.p != from.p || to.row != from.row || to.col != from.col) {
            to = Pos::cell(from.p, from.row, from.col, self.chars_at(from).len());
        }
        self.delete_range(from, to);
        self.dirty = true;
    }

    // ----- cursor -----------------------------------------------------

    pub fn left(&mut self) {
        if self.cursor.c > 0 {
            self.cursor.c -= 1;
        } else if let Some(table) = &self.paras[self.cursor.p].table {
            if self.cursor.col > 0 {
                self.cursor.col -= 1;
                self.cursor.c = table.rows[self.cursor.row][self.cursor.col].chars.len();
            } else if self.cursor.row > 0 {
                self.cursor.row -= 1;
                self.cursor.col = table.cols - 1;
                self.cursor.c = table.rows[self.cursor.row][self.cursor.col].chars.len();
            } else if self.cursor.p > 0 {
                self.cursor = self.para_end_pos(self.cursor.p - 1);
            }
        } else if self.cursor.p > 0 {
            self.cursor = self.para_end_pos(self.cursor.p - 1);
        }
    }

    pub fn right(&mut self) {
        let len = self.chars_at(self.cursor).len();
        if self.cursor.c < len {
            self.cursor.c += 1;
        } else if let Some(table) = &self.paras[self.cursor.p].table {
            if self.cursor.col + 1 < table.cols {
                self.cursor.col += 1;
                self.cursor.c = 0;
            } else if self.cursor.row + 1 < table.rows.len() {
                self.cursor.row += 1;
                self.cursor.col = 0;
                self.cursor.c = 0;
            } else if self.cursor.p + 1 < self.paras.len() {
                self.cursor = Pos::new(self.cursor.p + 1, 0);
            }
        } else if self.cursor.p + 1 < self.paras.len() {
            self.cursor = Pos::new(self.cursor.p + 1, 0);
        }
    }

    fn char_before(&self) -> Option<char> {
        if self.cursor.c > 0 {
            self.chars_at(self.cursor)
                .get(self.cursor.c - 1)
                .map(|c| c.c)
        } else if self.is_in_table() && (self.cursor.row > 0 || self.cursor.col > 0) {
            Some(' ')
        } else if self.cursor.p > 0 {
            let end = self.para_end_pos(self.cursor.p - 1);
            Some(self.chars_at(end).last().map(|c| c.c).unwrap_or(' '))
        } else {
            None
        }
    }

    fn char_at(&self) -> Option<char> {
        let chars = self.chars_at(self.cursor);
        if self.cursor.c < chars.len() {
            chars.get(self.cursor.c).map(|c| c.c)
        } else if let Some(table) = &self.paras[self.cursor.p].table {
            if self.cursor.col + 1 < table.cols
                || self.cursor.row + 1 < table.rows.len()
                || self.cursor.p + 1 < self.paras.len()
            {
                Some(' ')
            } else {
                None
            }
        } else if self.cursor.p + 1 < self.paras.len() {
            Some(' ')
        } else {
            None
        }
    }

    pub fn word_left(&mut self, _extend: bool) {
        loop {
            while let Some(c) = self.char_before() {
                if c.is_whitespace() {
                    self.left();
                } else {
                    break;
                }
            }
            let mut moved = false;
            while let Some(c) = self.char_before() {
                if !c.is_whitespace() {
                    self.left();
                    moved = true;
                } else {
                    break;
                }
            }
            if moved || (self.cursor == Pos::default()) {
                break;
            }
        }
    }

    pub fn word_right(&mut self, _extend: bool) {
        loop {
            while let Some(c) = self.char_at() {
                if c.is_whitespace() {
                    self.right();
                } else {
                    break;
                }
            }
            let mut moved = false;
            while let Some(c) = self.char_at() {
                if !c.is_whitespace() {
                    self.right();
                    moved = true;
                } else {
                    break;
                }
            }
            if moved {
                break;
            }
            if self.cursor >= self.end_pos() {
                break;
            }
            self.right();
        }
    }

    // ----- formatting -------------------------------------------------

    pub fn set_style_on_block(&mut self, style: Style) {
        if let Some((a, b)) = self.selection() {
            self.for_each_block_slice_mut(a, b, |slice| {
                for ch in slice {
                    ch.style = style;
                }
            });
            self.dirty = true;
        }
    }

    pub fn set_align(&mut self, align: Align) {
        if let Some((a, b)) = self.selection() {
            let last_p = self.paras.len().saturating_sub(1);
            for p in a.p..=b.p.min(last_p) {
                if let Some(table) = &mut self.paras[p].table {
                    let r0 = if p == a.p { a.row.min(table.rows.len().saturating_sub(1)) } else { 0 };
                    let r1 = if p == b.p { b.row.min(table.rows.len().saturating_sub(1)) } else { table.rows.len().saturating_sub(1) };
                    for r in r0..=r1 {
                        let c0 = if p == a.p && r == a.row { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                        let c1 = if p == b.p && r == b.row { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                        for col in c0..=c1 {
                            table.rows[r][col].align = align;
                        }
                    }
                } else {
                    self.paras[p].align = align;
                }
            }
        } else {
            let cur = self.cursor;
            if let Some(table) = &mut self.paras[cur.p].table {
                let r = cur.row.min(table.rows.len().saturating_sub(1));
                let c = cur.col.min(table.cols.saturating_sub(1));
                table.rows[r][c].align = align;
            } else {
                self.paras[cur.p].align = align;
            }
        }
        self.dirty = true;
    }

    pub fn indent_paragraph(&mut self) {
        if self.is_in_table() {
            return;
        }
        let p = self.cursor.p;
        self.paras[p].indent = (self.paras[p].indent + 5).min(40);
        self.dirty = true;
    }

    pub fn style_at_cursor(&self) -> Style {
        let chars = self.chars_at(self.cursor);
        if self.cursor.c > 0 {
            chars
                .get(self.cursor.c - 1)
                .map(|c| c.style)
                .unwrap_or_default()
        } else {
            chars.first().map(|c| c.style).unwrap_or_default()
        }
    }

    pub fn font_at_cursor(&self) -> usize {
        self.style_at_cursor().font.unwrap_or(self.base_font)
    }

    pub fn size_at_cursor(&self) -> u8 {
        self.style_at_cursor().size.unwrap_or(self.base_size)
    }

    pub fn set_font_on_block(&mut self, font: Option<usize>) {
        if let Some((a, b)) = self.selection() {
            self.for_each_block_slice_mut(a, b, |slice| {
                for ch in slice {
                    ch.style.font = font;
                }
            });
            self.dirty = true;
        }
    }

    pub fn set_size_on_block(&mut self, size: Option<u8>) {
        if let Some((a, b)) = self.selection() {
            self.for_each_block_slice_mut(a, b, |slice| {
                for ch in slice {
                    ch.style.size = size;
                }
            });
            self.dirty = true;
        }
    }

    pub fn set_font_from_cursor(&mut self, font: Option<usize>) {
        if self.cursor == Pos::default() && self.paras[0].table.is_none() {
            if let Some(f) = font {
                self.base_font = f;
            }
        }
        let end = self.end_pos();
        self.for_each_block_slice_mut(self.cursor, end, |slice| {
            for ch in slice {
                ch.style.font = font;
            }
        });
        self.dirty = true;
    }

    pub fn set_size_from_cursor(&mut self, size: Option<u8>) {
        if self.cursor == Pos::default() && self.paras[0].table.is_none() {
            if let Some(s) = size {
                self.base_size = s;
            }
        }
        let end = self.end_pos();
        self.for_each_block_slice_mut(self.cursor, end, |slice| {
            for ch in slice {
                ch.style.size = size;
            }
        });
        self.dirty = true;
    }

    /// Checks if a formatting code exists immediately to the left of the cursor,
    /// and if so, deletes it and returns true.
    pub fn delete_code_back(&mut self) -> bool {
        let cur = self.cursor;
        if cur.p >= self.paras.len() {
            return false;
        }
        if cur.c > 0 {
            let chars = self.chars_at_mut(cur);
            if cur.c < chars.len() {
                let prev_style = chars[cur.c - 1].style;
                let cur_style = chars[cur.c].style;
                if revert_style_boundary(chars, cur.c, cur_style, prev_style) {
                    self.dirty = true;
                    return true;
                }
            }
        } else if cur.p > 0
            && self.paras[cur.p].table.is_none()
            && self.paras[cur.p - 1].table.is_none()
        {
            let prev_p = cur.p - 1;
            let prev_font = self.paras[prev_p].chars.last().and_then(|c| c.style.font);
            let cur_font = self.paras[cur.p].chars.first().and_then(|c| c.style.font);
            if cur_font != prev_font {
                for ch in &mut self.paras[cur.p].chars {
                    ch.style.font = prev_font;
                }
                self.dirty = true;
                return true;
            }
        }
        false
    }

    /// Checks if a formatting code exists immediately to the right of the cursor,
    /// and if so, deletes it and returns true.
    pub fn delete_code_forward(&mut self) -> bool {
        let cur = self.cursor;
        if cur.p >= self.paras.len() {
            return false;
        }
        if cur.c == 0 && cur.p == 0 && self.paras[0].table.is_none() {
            if self.base_font != crate::theme::DEFAULT_FONT {
                self.base_font = crate::theme::DEFAULT_FONT;
                self.dirty = true;
                return true;
            }
        }
        let chars = self.chars_at_mut(cur);
        if cur.c + 1 < chars.len() {
            let cur_style = chars[cur.c].style;
            let next_style = chars[cur.c + 1].style;
            if revert_style_boundary(chars, cur.c + 1, next_style, cur_style) {
                self.dirty = true;
                return true;
            }
        }
        false
    }

    // ----- tables -----------------------------------------------------

    /// Inserts a new table at the cursor. Returns false if the cursor is
    /// already inside a table (nested tables are not supported).
    pub fn insert_table(
        &mut self,
        cols: usize,
        rows: usize,
        borders: bool,
        header_rule: bool,
    ) -> bool {
        if self.is_in_table() {
            return false;
        }
        if self.block.is_some() {
            self.delete_block();
        }
        let table = Table::new(cols, rows, borders, header_rule);
        let p = self.cursor.p;
        let table_p = if self.paras[p].chars.is_empty() && !self.paras[p].page_break {
            self.paras[p].table = Some(table);
            self.paras[p].align = Align::Left;
            self.paras[p].indent = 0;
            p
        } else {
            if self.cursor.c < self.paras[p].chars.len() {
                self.split_paragraph();
                let cur_p = self.cursor.p;
                self.paras.insert(
                    cur_p,
                    Para {
                        table: Some(table),
                        ..Para::default()
                    },
                );
                cur_p
            } else {
                let target = p + 1;
                self.paras.insert(
                    target,
                    Para {
                        table: Some(table),
                        ..Para::default()
                    },
                );
                target
            }
        };
        if table_p + 1 >= self.paras.len() || self.paras[table_p + 1].table.is_some() {
            self.paras.insert(table_p + 1, Para::default());
        }
        self.cursor = Pos::cell(table_p, 0, 0, 0);
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    /// Moves to the next cell in the table, or appends a new row when at the
    /// bottom-right cell. Returns true if a new row was added.
    pub fn table_next_cell_or_add_row(&mut self) -> bool {
        let p = self.cursor.p;
        let Some(table) = &mut self.paras[p].table else {
            return false;
        };
        self.block = None;
        if self.cursor.col + 1 < table.cols {
            self.cursor.col += 1;
            self.cursor.c = 0;
            return false;
        }
        if self.cursor.row + 1 < table.rows.len() {
            self.cursor.row += 1;
            self.cursor.col = 0;
            self.cursor.c = 0;
            return false;
        }
        if table.rows.len() >= 50 {
            return false;
        }
        let prev_aligns: Vec<Align> = table.rows.last().map(|r| r.iter().map(|c| c.align).collect()).unwrap_or_else(|| vec![Align::Left; table.cols]);
        let new_row: Vec<TableCell> = prev_aligns
            .into_iter()
            .map(|align| TableCell {
                chars: Vec::new(),
                align,
            })
            .collect();
        table.rows.push(new_row);
        self.cursor.row = table.rows.len() - 1;
        self.cursor.col = 0;
        self.cursor.c = 0;
        self.dirty = true;
        true
    }

    pub fn table_prev_cell(&mut self) {
        let p = self.cursor.p;
        let Some(table) = &self.paras[p].table else {
            return;
        };
        self.block = None;
        if self.cursor.col > 0 {
            self.cursor.col -= 1;
        } else if self.cursor.row > 0 {
            self.cursor.row -= 1;
            self.cursor.col = table.cols.saturating_sub(1);
        }
        self.cursor.c = 0;
    }

    pub fn table_insert_row(&mut self, below: bool) -> bool {
        let p = self.cursor.p;
        let Some(table) = &mut self.paras[p].table else {
            return false;
        };
        if table.rows.len() >= 50 {
            return false;
        }
        let idx = if below {
            (self.cursor.row + 1).min(table.rows.len())
        } else {
            self.cursor.row.min(table.rows.len())
        };
        let new_row = vec![TableCell::default(); table.cols];
        table.rows.insert(idx, new_row);
        self.cursor.row = idx;
        self.cursor.c = 0;
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn table_delete_row(&mut self) -> bool {
        let p = self.cursor.p;
        let Some(table) = &mut self.paras[p].table else {
            return false;
        };
        if table.rows.len() <= 1 {
            return false;
        }
        let r = self.cursor.row.min(table.rows.len() - 1);
        table.rows.remove(r);
        self.cursor.row = r.min(table.rows.len() - 1);
        self.cursor.c = 0;
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn table_insert_col(&mut self, right: bool) -> bool {
        let p = self.cursor.p;
        let Some(table) = &mut self.paras[p].table else {
            return false;
        };
        if table.cols >= 10 {
            return false;
        }
        let idx = if right {
            (self.cursor.col + 1).min(table.cols)
        } else {
            self.cursor.col.min(table.cols)
        };
        table.cols += 1;
        table.col_widths.insert(idx, 100);
        for row in &mut table.rows {
            row.insert(idx, TableCell::default());
        }
        self.cursor.col = idx;
        self.cursor.c = 0;
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn table_delete_col(&mut self) -> bool {
        let p = self.cursor.p;
        let Some(table) = &mut self.paras[p].table else {
            return false;
        };
        if table.cols <= 1 {
            return false;
        }
        let c = self.cursor.col.min(table.cols - 1);
        table.cols -= 1;
        if c < table.col_widths.len() {
            table.col_widths.remove(c);
        }
        for row in &mut table.rows {
            if c < row.len() {
                row.remove(c);
            }
        }
        self.cursor.col = c.min(table.cols - 1);
        self.cursor.c = 0;
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn table_adjust_col_width(&mut self, delta: i32) {
        let p = self.cursor.p;
        let col = self.cursor.col;
        if let Some(table) = &mut self.paras[p].table {
            if col < table.col_widths.len() {
                let cur = table.col_widths[col] as i32;
                table.col_widths[col] = (cur + delta * 15).clamp(30, 400) as u16;
                self.dirty = true;
            }
        }
    }

    pub fn table_equalize_cols(&mut self) {
        let p = self.cursor.p;
        if let Some(table) = &mut self.paras[p].table {
            for w in &mut table.col_widths {
                *w = 100;
            }
            self.dirty = true;
        }
    }

    pub fn table_set_borders(&mut self, borders: bool, header_rule: bool) {
        let p = self.cursor.p;
        if let Some(table) = &mut self.paras[p].table {
            table.borders = borders;
            table.header_rule = header_rule;
            self.dirty = true;
        }
    }

    pub fn table_delete(&mut self) -> bool {
        let p = self.cursor.p;
        if self.paras.get(p).and_then(|para| para.table.as_ref()).is_none() {
            return false;
        }
        self.paras.remove(p);
        if self.paras.is_empty() {
            self.paras.push(Para::default());
        }
        let new_p = p.min(self.paras.len() - 1);
        self.cursor = Pos::new(new_p, 0);
        self.block = None;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    // ----- stats ------------------------------------------------------

    pub fn word_count(&self) -> usize {
        self.paras
            .iter()
            .map(|p| p.text().split_whitespace().count())
            .sum()
    }

    pub fn char_count(&self) -> usize {
        self.paras
            .iter()
            .map(|p| {
                if let Some(table) = &p.table {
                    table
                        .rows
                        .iter()
                        .flat_map(|r| r.iter())
                        .map(|c| c.chars.len())
                        .sum()
                } else {
                    p.chars.len()
                }
            })
            .sum()
    }

    pub fn table_count(&self) -> usize {
        self.paras.iter().filter(|p| p.table.is_some()).count()
    }

    #[allow(dead_code)]
    pub fn page_count(&self) -> usize {
        1 + self.paras.iter().filter(|p| p.page_break).count()
    }

    // ----- files ------------------------------------------------------

    pub fn save_to(&mut self, path: &PathBuf) -> std::io::Result<()> {
        let data = self.to_markup();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(path, data)?;
        self.path = Some(path.clone());
        self.name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| "DOCUMENT.WPD".to_string());
        self.dirty = false;
        Ok(())
    }

    pub fn open(path: &PathBuf) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes).to_string();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        // Files written by this program carry a small header.  An older
        // WordPerfect-style document (or any .wpd) is read as markup; other
        // plain text keeps every backslash literal.
        let markup = text.starts_with("\\#WPD1")
            || matches!(ext.as_str(), "wpd" | "wp");
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| "DOCUMENT.WPD".to_string());
        let mut d = if markup {
            Self::from_markup(&name, &text)
        } else {
            Self::from_plain(&name, &text)
        };
        d.path = Some(path.clone());
        d.name = name;
        d.dirty = false;
        Ok(d)
    }
}

fn revert_style_boundary(chars: &mut [Ch], start: usize, from_style: Style, to_style: Style) -> bool {
    if from_style.font != to_style.font {
        for ch in &mut chars[start..] {
            if ch.style.font == from_style.font {
                ch.style.font = to_style.font;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.size != to_style.size {
        for ch in &mut chars[start..] {
            if ch.style.size == from_style.size {
                ch.style.size = to_style.size;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.bold != to_style.bold {
        for ch in &mut chars[start..] {
            if ch.style.bold == from_style.bold {
                ch.style.bold = to_style.bold;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.underline != to_style.underline {
        for ch in &mut chars[start..] {
            if ch.style.underline == from_style.underline {
                ch.style.underline = to_style.underline;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.italic != to_style.italic {
        for ch in &mut chars[start..] {
            if ch.style.italic == from_style.italic {
                ch.style.italic = to_style.italic;
            } else {
                break;
            }
        }
        return true;
    }
    false
}

fn parse_styled_line(line: &str, decode_newline: bool) -> (Vec<Ch>, Align, bool, u16) {
    let mut align = Align::Left;
    let mut page_break = false;
    let mut indent = 0u16;
    let mut style = Style::default();
    let mut chars: Vec<Ch> = Vec::new();
    let mut it = line.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            chars.push(Ch { c, style });
            continue;
        }
        match it.next() {
            Some('B') => style.bold = true,
            Some('b') => style.bold = false,
            Some('U') => style.underline = true,
            Some('u') => style.underline = false,
            Some('I') => style.italic = true,
            Some('i') => style.italic = false,
            Some('C') => align = Align::Center,
            Some('R') => align = Align::Right,
            Some('L') => align = Align::Left,
            Some('J') => align = Align::Full,
            Some('P') => page_break = true,
            Some('N') if decode_newline => chars.push(Ch { c: '\n', style }),
            Some('F') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut name = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        name.push(ch);
                    }
                    if name.is_empty() {
                        style.font = None;
                    } else {
                        style.font = crate::theme::urw_index(&name);
                    }
                }
            }
            Some('S') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    if val.is_empty() {
                        style.size = None;
                    } else {
                        style.size = val.parse::<u8>().ok();
                    }
                }
            }
            Some('>') => {
                let mut num = String::new();
                while let Some(digit) = it.peek().copied() {
                    if digit.is_ascii_digit() {
                        num.push(digit);
                        it.next();
                    } else {
                        break;
                    }
                }
                indent = num.parse::<u16>().unwrap_or(0);
            }
            Some('\\') => chars.push(Ch { c: '\\', style }),
            Some(other) => {
                chars.push(Ch { c: '\\', style });
                chars.push(Ch { c: other, style });
            }
            None => chars.push(Ch { c: '\\', style }),
        }
    }
    (chars, align, page_break, indent)
}

fn format_styled_line(
    chars: &[Ch],
    align: Align,
    page_break: bool,
    indent: u16,
    encode_newline: bool,
) -> String {
    let mut line = String::new();
    if page_break {
        line.push_str("\\P");
    }
    match align {
        Align::Center => line.push_str("\\C"),
        Align::Right => line.push_str("\\R"),
        Align::Full => line.push_str("\\J"),
        Align::Left => {}
    }
    if indent > 0 {
        line.push_str(&format!("\\>{}", indent));
    }
    let mut cur = Style::default();
    for ch in chars {
        if ch.style != cur {
            if ch.style.font != cur.font {
                if let Some(f) = ch.style.font {
                    line.push_str(&format!("\\F{{{}}}", crate::theme::urw_name(f)));
                } else {
                    line.push_str("\\F{}");
                }
            }
            if ch.style.size != cur.size {
                if let Some(s) = ch.style.size {
                    line.push_str(&format!("\\S{{{}}}", s));
                } else {
                    line.push_str("\\S{}");
                }
            }
            if ch.style.bold != cur.bold {
                line.push_str(if ch.style.bold { "\\B" } else { "\\b" });
            }
            if ch.style.underline != cur.underline {
                line.push_str(if ch.style.underline { "\\U" } else { "\\u" });
            }
            if ch.style.italic != cur.italic {
                line.push_str(if ch.style.italic { "\\I" } else { "\\i" });
            }
            cur = ch.style;
        }
        if ch.c == '\\' {
            line.push_str("\\\\");
        } else if ch.c == '\n' {
            if encode_newline {
                line.push_str("\\N");
            }
        } else {
            line.push(ch.c);
        }
    }
    if cur.bold {
        line.push_str("\\b");
    }
    if cur.underline {
        line.push_str("\\u");
    }
    if cur.italic {
        line.push_str("\\i");
    }
    line
}

pub const WELCOME_TEXT: &str = "\\C\\B\\UWELCOME TO DOCPERFECT\\b\\u\n\nA word processor for any computer you own.  This is a portable rebuild of the classic blue-screen terminal word processor: text wraps like a page as you type, formatting is one keystroke away, and your documents are ordinary files you can move anywhere.\n\n\\BEsc\\b then \\B=\\b opens the menu bar.   \\BF3\\b help   \\BF6\\b bold   \\BF8\\b underline   \\BF10\\b save   \\BF7\\b exit\n\nSave with F10 and open with Shift+F10.  Shift+F7 shows the printed page, Alt+F3 reveals the formatting codes, and Ctrl+F2 or a left click on a dashed word opens its suggestions - press the number of the right spelling, no right-click needed.\n\n\\CType over this note and make it yours.\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_round_trip() {
        let d = Doc::from_markup("T.WPD", "\\C\\BHello\\b world\\>\n\n\\PNext page\n");
        assert_eq!(d.paras.len(), 3);
        assert!(d.paras[0].chars[0].style.bold);
        assert_eq!(d.paras[0].align, Align::Center);
        assert!(d.paras[2].page_break);
        let again = Doc::from_markup("T.WPD", &d.to_markup());
        assert_eq!(d.to_markup(), again.to_markup());
    }

    #[test]
    fn saves_and_reads_back() {
        let dir = std::env::temp_dir().join("docperfect-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("round.wpd");
        let mut d = Doc::from_markup("T.WPD", "\\C\\BHello\\b world\n");
        d.save_to(&path).unwrap();
        let back = Doc::open(&path).unwrap();
        assert_eq!(back.paras[0].align, Align::Center);
        assert!(back.paras[0].chars[0].style.bold);
        assert_eq!(back.paras[0].text(), "Hello world");
        let _ = std::fs::remove_file(&path);

        let plain = dir.join("literal.txt");
        std::fs::write(&plain, "C:\\bin and a \\B here\n").unwrap();
        let p = Doc::open(&plain).unwrap();
        assert_eq!(p.paras[0].text(), "C:\\bin and a \\B here");
        let _ = std::fs::remove_file(&plain);
    }

    #[test]
    fn base_font_survives_save_and_open() {
        let mut d = Doc::from_markup("T.WPD", "Hello\n");
        d.base_font = crate::theme::urw_index("Palatino-Roman").unwrap();
        let text = d.to_markup();
        assert!(text.contains("\\#FONT Palatino-Roman"));
        let back = Doc::from_markup("T.WPD", &text);
        assert_eq!(
            crate::theme::urw_name(back.base_font),
            "Palatino-Roman"
        );
        assert_eq!(back.paras[0].text(), "Hello");
    }

    #[test]
    fn wraps_text() {
        let d = Doc::from_plain("T", "one two three four five six seven\n");
        assert_eq!(d.word_count(), 7);
    }

    #[test]
    fn typeover_replaces_characters() {
        let mut d = Doc::from_plain("T", "Remember\n");
        d.cursor = Pos::new(0, 0);
        d.overwrite_text("r", Style::default());
        assert_eq!(d.paras[0].text(), "remember");
        assert_eq!(d.cursor.c, 1);
    }

    #[test]
    fn inline_font_markup_round_trip() {
        let d = Doc::from_markup("T.WPD", "Hello \\F{Helvetica}world\\F{} again\n");
        assert_eq!(d.paras[0].text(), "Hello world again");
        let helv_idx = crate::theme::urw_index("Helvetica").unwrap();
        assert_eq!(d.paras[0].chars[6].style.font, Some(helv_idx));
        assert_eq!(d.paras[0].chars[12].style.font, None);
        let markup = d.to_markup();
        assert!(markup.contains("\\F{Helvetica}"));
        let back = Doc::from_markup("T.WPD", &markup);
        assert_eq!(back.paras[0].chars[6].style.font, Some(helv_idx));
        assert_eq!(back.paras[0].chars[12].style.font, None);
    }

    #[test]
    fn block_font_change_and_deletion() {
        let mut d = Doc::from_plain("T", "The quick brown fox\n");
        let helv_idx = crate::theme::urw_index("Helvetica").unwrap();
        d.block = Some((Pos::new(0, 4), Pos::new(0, 9)));
        d.set_font_on_block(Some(helv_idx));
        assert_eq!(d.paras[0].chars[3].style.font, None);
        assert_eq!(d.paras[0].chars[4].style.font, Some(helv_idx));
        assert_eq!(d.paras[0].chars[8].style.font, Some(helv_idx));
        assert_eq!(d.paras[0].chars[9].style.font, None);

        // Position cursor at position 4 (where Helvetica code is) and backspace
        d.cursor = Pos::new(0, 4);
        assert!(d.delete_code_back() || d.delete_code_forward());
        // Font code deleted, reverts to preceding font (None)
        assert_eq!(d.paras[0].chars[4].style.font, None);
    }

    #[test]
    fn text_size_change_and_reveal_codes_deletion() {
        let mut d = Doc::from_plain("T", "Standard Big Small\n");
        assert_eq!(d.base_size, 12);
        d.block = Some((Pos::new(0, 9), Pos::new(0, 12)));
        d.set_size_on_block(Some(18));
        assert_eq!(d.paras[0].chars[8].style.size, None);
        assert_eq!(d.paras[0].chars[9].style.size, Some(18));
        assert_eq!(d.paras[0].chars[11].style.size, Some(18));
        assert_eq!(d.paras[0].chars[12].style.size, None);

        // Delete size code
        d.cursor = Pos::new(0, 9);
        assert!(d.delete_code_back() || d.delete_code_forward());
        assert_eq!(d.paras[0].chars[9].style.size, None);
    }

    #[test]
    fn page_setup_round_trip() {
        let mut d = Doc::new("PAGE.WPD");
        d.paper_size = PaperSize::A4;
        d.landscape = true;
        d.margins = Margins {
            top: 0.75,
            bottom: 0.5,
            left: 1.25,
            right: 1.5,
        };
        let markup = d.to_markup();
        assert!(markup.contains("\\#PAGE A4 landscape"));
        let back = Doc::from_markup("PAGE.WPD", &markup);
        assert_eq!(back.paper_size, PaperSize::A4);
        assert!(back.landscape);
        assert_eq!(back.margins, d.margins);
    }

    #[test]
    fn full_justification_round_trip() {
        let d = Doc::from_markup("T.WPD", "\\JOne two three four\n");
        assert_eq!(d.paras[0].align, Align::Full);
        let markup = d.to_markup();
        assert!(markup.contains("\\J"));
        let back = Doc::from_markup("T.WPD", &markup);
        assert_eq!(back.paras[0].align, Align::Full);
    }

    #[test]
    fn sentence_and_paragraph_blocks() {
        let mut d = Doc::from_plain("T", "One. Two three. Four\n");
        d.cursor = Pos::new(0, 6);
        d.select_sentence();
        assert_eq!(d.selected_text(), "Two three.");
        d.select_paragraph();
        assert_eq!(d.selected_text(), "One. Two three. Four");
    }

    #[test]
    fn convert_case_block_and_word() {
        let mut d = Doc::from_plain("T", "one two three\n");
        d.block = Some((Pos::new(0, 0), Pos::new(0, 3)));
        d.convert_case(true);
        assert_eq!(d.paras[0].text(), "ONE two three");
        d.block = None;
        d.cursor = Pos::new(0, 6);
        d.convert_case(false);
        assert_eq!(d.paras[0].text(), "ONE two three");
        d.convert_case(true);
        assert_eq!(d.paras[0].text(), "ONE TWO three");
    }

    #[test]
    fn go_to_page_positions() {
        let d = Doc::from_markup("T.WPD", "A\n\\PB\n\\PC\n");
        assert_eq!(d.page_count(), 3);
        assert_eq!(d.page_start(1), Pos::default());
        assert_eq!(d.page_start(2), Pos::new(1, 0));
        assert_eq!(d.page_start(9), Pos::new(2, 0));
    }

    #[test]
    fn table_create_navigate_and_edit_with_undo() {
        let mut d = Doc::new("TBL.WPD");
        assert!(d.insert_table(3, 2, true, true));
        assert!(d.is_in_table());
        assert!(!d.insert_table(2, 2, true, true));
        assert_eq!(d.cursor, Pos::cell(0, 0, 0, 0));

        let bold = Style { bold: true, ..Style::default() };
        d.insert_text("Item", bold);
        assert!(!d.table_next_cell_or_add_row());
        assert_eq!(d.cursor, Pos::cell(0, 0, 1, 0));
        d.insert_text("Qty", Style::default());
        d.set_align(Align::Right);
        assert!(!d.table_next_cell_or_add_row());
        d.insert_text("Cost", Style::default());

        // Advance to row 1, then through last cell to auto-add row 2
        assert!(!d.table_next_cell_or_add_row());
        assert_eq!(d.cursor, Pos::cell(0, 1, 0, 0));
        assert!(!d.table_next_cell_or_add_row());
        d.set_align(Align::Right);
        assert!(!d.table_next_cell_or_add_row());
        assert!(d.table_next_cell_or_add_row());
        assert_eq!(d.cursor, Pos::cell(0, 2, 0, 0));
        assert_eq!(d.current_table().unwrap().rows.len(), 3);
        assert_eq!(d.current_table().unwrap().rows[2][1].align, Align::Right);

        // Shift+Tab / prev cell
        d.table_prev_cell();
        assert_eq!(d.cursor, Pos::cell(0, 1, 2, 0));

        // Insert & delete rows and columns + undo
        d.begin_action();
        assert!(d.table_insert_row(false));
        assert_eq!(d.current_table().unwrap().rows.len(), 4);
        assert!(d.table_delete_row());
        assert_eq!(d.current_table().unwrap().rows.len(), 3);

        d.begin_action();
        assert!(d.table_insert_col(true));
        assert_eq!(d.current_table().unwrap().cols, 4);
        d.table_adjust_col_width(2);
        assert_eq!(d.current_table().unwrap().col_widths[d.cursor.col], 130);
        d.table_equalize_cols();
        assert!(d.current_table().unwrap().col_widths.iter().all(|&w| w == 100));
        assert!(d.table_delete_col());
        assert_eq!(d.current_table().unwrap().cols, 3);
        assert!(d.undo());
        assert_eq!(d.current_table().unwrap().cols, 3);

        // Delete entire table + undo restores it
        d.begin_action();
        assert!(d.table_delete());
        assert!(!d.is_in_table());
        assert!(d.undo());
        assert!(d.is_in_table());
    }

    #[test]
    fn table_markup_round_trip_and_plain_text() {
        let mut d = Doc::from_plain("TBL.WPD", "Intro\n");
        d.cursor = Pos::new(0, 5);
        assert!(d.insert_table(2, 2, true, true));
        let bold = Style { bold: true, ..Style::default() };
        d.insert_text("Header\\A", bold);
        d.table_next_cell_or_add_row();
        d.set_align(Align::Center);
        d.insert_text("Line 1\nLine 2", Style::default());
        d.table_next_cell_or_add_row();
        d.insert_text("Alpha", Style::default());
        d.table_next_cell_or_add_row();
        d.insert_text("Beta", Style::default());
        d.table_adjust_col_width(2);

        let plain = d.plain_text();
        assert!(plain.contains("Intro"));
        assert!(plain.contains("Header\\A\tLine 1\nLine 2"));
        assert!(plain.contains("Alpha\tBeta"));

        let markup = d.to_markup();
        assert!(markup.contains("\\#TABLE cols=2"));
        assert!(markup.contains("\\#ENDTABLE"));
        let back = Doc::from_markup("TBL.WPD", &markup);
        assert_eq!(back.to_markup(), markup);
        let tbl = back.paras[1].table.as_ref().unwrap();
        assert_eq!(tbl.rows[0][0].text(), "Header\\A");
        assert!(tbl.rows[0][0].chars[0].style.bold);
        assert_eq!(tbl.rows[0][1].align, Align::Center);
        assert_eq!(tbl.rows[0][1].text(), "Line 1\nLine 2");
    }

    #[test]
    fn split_paragraph_inherits_full_justification() {
        let mut d = Doc::from_markup("J.WPD", "\\JFirst paragraph\n");
        d.cursor = Pos::new(0, d.paras[0].chars.len());
        d.split_paragraph();
        assert_eq!(d.paras[1].align, Align::Full);

        d.paras[1].align = Align::Center;
        d.cursor = Pos::new(1, 0);
        d.split_paragraph();
        assert_eq!(d.paras[2].align, Align::Left);

        d.paras[2].align = Align::Right;
        d.cursor = Pos::new(2, 0);
        d.split_paragraph();
        assert_eq!(d.paras[3].align, Align::Left);
    }
}