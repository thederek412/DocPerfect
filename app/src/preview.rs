//! Print preview: lays the document out on letter-size pages with a
//! proportional serif face, then paints one page at a time.

use crate::model::{
    self, Align, Ch, Doc, FootnoteRule, PageNumPos, Pos, Style, TabKind, TabLeader, TabStop,
};
use crate::theme::{self, Palette};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static SMART_PUNCT: Cell<bool> = const { Cell::new(true) };
}

struct SmartPunctGuard(bool);
impl SmartPunctGuard {
    fn new(enabled: bool) -> Self {
        let prev = SMART_PUNCT.with(|c| {
            let p = c.get();
            c.set(enabled);
            p
        });
        Self(prev)
    }
}
impl Drop for SmartPunctGuard {
    fn drop(&mut self) {
        SMART_PUNCT.with(|c| c.set(self.0));
    }
}

const FOOTER: f32 = 34.0;
const LINE_LEADING: f32 = 1.25;
/// One WordPerfect indentation cell is 0.1 inch (10 characters per inch),
/// matching the tab-stop grid and the .odt margin/text-indent conversion.
pub const INDENT_CELL_PT: f32 = 7.2;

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

#[derive(Clone, Debug)]
pub struct JustifyParts {
    pub leading: Vec<Run>,
    pub words: Vec<Vec<Run>>,
    pub gaps: Vec<Vec<Run>>,
    pub trailing: Vec<Run>,
}

#[derive(Clone, Debug)]
pub struct TabSegmentLayout {
    pub x: f32,
    pub runs: Vec<Run>,
    pub leader: TabLeader,
    pub leader_x0: f32,
    pub leader_x1: f32,
}

#[derive(Clone)]
pub struct Line {
    pub runs: Vec<Run>,
    pub align: Align,
    pub indent: f32,
    pub width: f32,
    /// True for a wrapped line that should fill both margins.
    pub justify: bool,
    /// Segmented word/gap structure for justified rendering.
    pub justify_parts: Option<JustifyParts>,
    /// Tab-aligned segments when the line contains tab stops.
    pub tab_segments: Option<Vec<TabSegmentLayout>>,
    /// Paragraph and character range this line came from, so the cursor can
    /// find its printed page even when the page wraps differently from the
    /// typing screen.
    pub para: usize,
    pub start: usize,
    pub end: usize,
    pub max_size: f32,
    /// Horizontal offset of the newspaper column this line belongs to.
    pub x: f32,
    /// Width available to this line's column (for alignment and justification).
    pub flow_w: f32,
}

#[derive(Clone, Debug)]
pub struct FootnoteLine {
    pub y_from_top: f32,
    pub x_offset: f32,
    pub prefix: Option<String>,
    pub runs: Vec<Run>,
    pub pt: f32,
}

#[derive(Clone, Debug)]
pub struct MarginText {
    pub text: String,
    pub align: Align,
    pub y_from_top: f32,
    pub size: f32,
    pub italic: bool,
    pub dimmed: bool,
}

#[derive(Clone)]
pub struct CellLine {
    pub runs: Vec<Run>,
    pub width: f32,
    pub max_size: f32,
    pub line_h: f32,
    pub justify: bool,
    pub justify_parts: Option<JustifyParts>,
}

#[derive(Clone)]
pub struct TableCellLayout {
    pub x: f32,
    pub w: f32,
    pub align: Align,
    pub shade: Option<(u8, u8, u8)>,
    pub top_rule: bool,
    pub bottom_rule: bool,
    pub lines: Vec<CellLine>,
}

#[derive(Clone)]
pub struct TableRowLayout {
    pub para: usize,
    pub row: usize,
    pub x_offset: f32,
    pub y_top: f32,
    pub height: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub cells: Vec<TableCellLayout>,
    pub borders: bool,
    pub horizontal_only: bool,
    pub top_border: bool,
    pub bottom_border: bool,
    pub double_bottom: bool,
}

#[derive(Clone)]
pub enum PageItem {
    Text { y: f32, line: Line },
    TableRow(TableRowLayout),
    HRule { y: f32, x: f32, w: f32, para: usize },
}

#[derive(Clone, Debug)]
pub struct ColumnRuleSpan {
    pub columns: u8,
    pub col_gap: f32,
    pub y_top: f32,
    pub y_bottom: f32,
}

#[derive(Clone, Default)]
pub struct Page {
    pub items: Vec<PageItem>,
    pub footnote_rule: Option<(f32, f32, f32)>,
    pub footnote_lines: Vec<FootnoteLine>,
    pub margin_texts: Vec<MarginText>,
    pub paper_w: f32,
    pub paper_h: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    #[allow(dead_code)]
    pub columns: u8,
    #[allow(dead_code)]
    pub column_gap: f32,
    #[allow(dead_code)]
    pub column_rule: bool,
    pub column_rules: Vec<ColumnRuleSpan>,
    pub center_vertical: bool,
}

impl Page {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn first_pos(&self) -> Option<Pos> {
        self.items.first().map(|item| match item {
            PageItem::Text { line, .. } => Pos::new(line.para, line.start),
            PageItem::TableRow(tr) => Pos::cell(tr.para, tr.row, 0, 0),
            PageItem::HRule { para, .. } => Pos::new(*para, 0),
        })
    }

    #[allow(dead_code)]
    pub fn text_lines(&self) -> impl Iterator<Item = &Line> {
        self.items.iter().filter_map(|item| match item {
            PageItem::Text { line, .. } => Some(line),
            PageItem::TableRow(_) | PageItem::HRule { .. } => None,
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
    pub paper_w: f32,
    pub paper_h: f32,
    pub margin_top: f32,
    #[allow(dead_code)]
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
    #[allow(dead_code)]
    pub columns: u8,
    #[allow(dead_code)]
    pub column_gap: f32,
    #[allow(dead_code)]
    pub column_rule: bool,
}

pub fn normal_pt(style: Style, size: f32, base_size: u8) -> f32 {
    style
        .size
        .map(|s| (s as f32 / base_size.max(1) as f32) * size)
        .unwrap_or(size)
}

pub fn effective_pt(style: Style, size: f32, base_size: u8) -> f32 {
    let pt = normal_pt(style, size, base_size);
    if style.superscript || style.subscript {
        pt * 0.68
    } else {
        pt
    }
}

pub fn expand_small_caps(text: &str, style: Style, size: f32, base_size: u8) -> Vec<(String, Style, f32)> {
    let base_pt = effective_pt(style, size, base_size);
    if !style.small_caps || text.is_empty() {
        return vec![(text.to_string(), style, base_pt)];
    }
    let mut out: Vec<(String, Style, f32)> = Vec::new();
    let mut cur = String::new();
    let mut cur_lower: Option<bool> = None;
    for ch in text.chars() {
        let is_lower = ch.is_lowercase();
        if let Some(prev) = cur_lower {
            if prev != is_lower && !cur.is_empty() {
                let pt = if prev { base_pt * 0.78 } else { base_pt };
                out.push((std::mem::take(&mut cur), style, pt));
            }
        }
        cur_lower = Some(is_lower);
        if is_lower {
            cur.extend(ch.to_uppercase());
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        let pt = if cur_lower == Some(true) {
            base_pt * 0.78
        } else {
            base_pt
        };
        out.push((cur, style, pt));
    }
    out
}

fn measure_single_pt(
    ctx: &egui::Context,
    text: &str,
    style: Style,
    pt: f32,
    base_font: usize,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let font_idx = style.font.unwrap_or(base_font);
    let picked = theme::urw_pick(font_idx, style);
    if let Some(w) = theme::ttf_text_width(picked, text, pt) {
        return w;
    }
    // Fallback for the two OTF symbol faces: measure at 8x to avoid 12px pixel snapping.
    let font = FontId::new(pt * 8.0, theme::urw_family(font_idx, style));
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
        (base_w + space_adv) / 8.0
    })
}

#[derive(Clone, Debug)]
pub struct TypoPart {
    pub text: String,
    pub style: Style,
    pub pt: f32,
    pub tracking: f32,
    pub pre_gap: f32,
}

fn is_proportional_face(style: Style, base_font: usize) -> bool {
    let picked = theme::urw_pick(style.font.unwrap_or(base_font), style);
    let face = &theme::URW_FACES[picked];
    face.is_ttf && !face.mono
}

fn is_opening_quote_context(prev: Option<char>) -> bool {
    matches!(
        prev,
        None | Some(' ' | '\t' | '\n' | '\r' | '(' | '[' | '{' | '—' | '–' | '‘' | '“')
    )
}

fn is_code_or_hyphen_chain(chars: &[char], idx: usize) -> bool {
    let mut lo = idx;
    while lo > 0
        && (chars[lo - 1].is_ascii_alphanumeric() || matches!(chars[lo - 1], '-' | '_' | '/'))
    {
        lo -= 1;
    }
    let mut hi = idx + 1;
    while hi < chars.len()
        && (chars[hi].is_ascii_alphanumeric() || matches!(chars[hi], '-' | '_' | '/'))
    {
        hi += 1;
    }
    let mut hyphens = 0usize;
    for &c in &chars[lo..hi] {
        if c.is_ascii_alphabetic() || c == '_' || c == '/' {
            return true;
        }
        if c == '-' {
            hyphens += 1;
        }
    }
    hyphens >= 2
}

/// Non-destructive smart punctuation for proportional serif/sans text
/// (Bringhurst §5.2.1–5.2.2, §5.2.7, §5.4.1).
#[cfg(test)]
pub fn typeset_plain_text(text: &str) -> String {
    typeset_plain_text_opt(text, true)
}

pub fn typeset_plain_text_opt(text: &str, enabled: bool) -> String {
    if !enabled {
        return text.to_string();
    }
    let raw: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut prev_emitted: Option<char> = None;
    let mut i = 0usize;
    while i < raw.len() {
        let c = raw[i];
        if c == '-' && raw.get(i + 1) == Some(&'-') && raw.get(i + 2) == Some(&'-') {
            out.push('—');
            prev_emitted = Some('—');
            i += 3;
            continue;
        }
        if c == '-' && raw.get(i + 1) == Some(&'-') {
            out.push('–');
            prev_emitted = Some('–');
            i += 2;
            continue;
        }
        if c == '.' && raw.get(i + 1) == Some(&'.') && raw.get(i + 2) == Some(&'.') {
            out.push('…');
            prev_emitted = Some('…');
            i += 3;
            continue;
        }
        let ch = if c == '-'
            && i > 0
            && i + 1 < raw.len()
            && raw[i - 1].is_ascii_digit()
            && raw[i + 1].is_ascii_digit()
            && !is_code_or_hyphen_chain(&raw, i)
        {
            '–'
        } else if c == '"' {
            if is_opening_quote_context(prev_emitted) {
                '“'
            } else {
                '”'
            }
        } else if c == '\'' {
            if is_opening_quote_context(prev_emitted)
                && raw.get(i + 1).map(|n| n.is_ascii_digit()).unwrap_or(false)
            {
                '’'
            } else if is_opening_quote_context(prev_emitted) {
                '‘'
            } else {
                '’'
            }
        } else {
            c
        };
        out.push(ch);
        prev_emitted = Some(ch);
        i += 1;
    }
    out
}

pub fn expand_typographic_parts(
    text: &str,
    style: Style,
    size: f32,
    base_size: u8,
    base_font: usize,
) -> Vec<TypoPart> {
    if text.is_empty() {
        return Vec::new();
    }
    let proportional = is_proportional_face(style, base_font);
    if style.small_caps {
        let base_pt = effective_pt(style, size, base_size);
        let track = if proportional { base_pt * 0.055 } else { 0.0 };
        let mut prev_ended_word = false;
        return expand_small_caps(text, style, size, base_size)
            .into_iter()
            .map(|(part, st, pt)| {
                let starts_word = part
                    .chars()
                    .next()
                    .map(|c| !c.is_whitespace())
                    .unwrap_or(false);
                let pre_gap = if prev_ended_word && starts_word {
                    track
                } else {
                    0.0
                };
                prev_ended_word = part
                    .chars()
                    .last()
                    .map(|c| !c.is_whitespace())
                    .unwrap_or(false);
                TypoPart {
                    text: part,
                    style: st,
                    pt,
                    tracking: track,
                    pre_gap,
                }
            })
            .collect();
    }
    if style.superscript {
        return vec![TypoPart {
            text: text.to_string(),
            style,
            pt: effective_pt(style, size, base_size),
            tracking: 0.0,
            pre_gap: if proportional {
                normal_pt(style, size, base_size) * 0.05
            } else {
                0.0
            },
        }];
    }
    let pt = effective_pt(style, size, base_size);
    if !proportional || style.subscript {
        return vec![TypoPart {
            text: text.to_string(),
            style,
            pt,
            tracking: 0.0,
            pre_gap: 0.0,
        }];
    }

    // Track runs of 3+ consecutive uppercase letters at +5% (Bringhurst §2.1.6).
    let chars: Vec<char> = text.chars().collect();
    let mut parts: Vec<TypoPart> = Vec::new();
    let mut norm = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_alphabetic() && chars[i].is_uppercase() {
            let mut j = i;
            while j < chars.len() && chars[j].is_alphabetic() && chars[j].is_uppercase() {
                j += 1;
            }
            if j - i >= 3 {
                if !norm.is_empty() {
                    parts.push(TypoPart {
                        text: std::mem::take(&mut norm),
                        style,
                        pt,
                        tracking: 0.0,
                        pre_gap: 0.0,
                    });
                }
                let caps: String = chars[i..j].iter().collect();
                parts.push(TypoPart {
                    text: caps,
                    style,
                    pt,
                    tracking: pt * 0.05,
                    pre_gap: 0.0,
                });
                i = j;
                continue;
            }
            for &ch in &chars[i..j] {
                norm.push(ch);
            }
            i = j;
        } else {
            norm.push(chars[i]);
            i += 1;
        }
    }
    if !norm.is_empty() {
        parts.push(TypoPart {
            text: norm,
            style,
            pt,
            tracking: 0.0,
            pre_gap: 0.0,
        });
    }
    parts
}

fn measure(
    ctx: &egui::Context,
    text: &str,
    style: Style,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    expand_typographic_parts(text, style, size, base_size, base_font)
        .into_iter()
        .map(|p| {
            let char_gaps = p.text.chars().count().saturating_sub(1) as f32 * p.tracking;
            p.pre_gap + measure_single_pt(ctx, &p.text, p.style, p.pt, base_font) + char_gaps
        })
        .sum()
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

fn fn_sup_style(base: Style) -> Style {
    Style {
        superscript: true,
        subscript: false,
        strikeout: false,
        underline: false,
        small_caps: false,
        ..base
    }
}

const EN_LABEL_KEY_BIT: u32 = 0x8000_0000;

fn runs_from_chars(
    chars: &[Ch],
    start: usize,
    end: usize,
    fn_labels: &HashMap<u32, String>,
    base_font: usize,
) -> Vec<Run> {
    let raw: Vec<char> = chars.iter().map(|c| c.c).collect();
    let mut prev_emitted: Option<char> = start
        .checked_sub(1)
        .and_then(|i| chars.get(i))
        .map(|c| c.c);
    let mut runs: Vec<Run> = Vec::new();
    let mut i = start;
    while i < end {
        let ch = chars[i];
        if ch.c == '\u{00AD}' {
            // Soft hyphens are invisible unless chosen as a line break.
            i += 1;
            continue;
        }
        if let Some(id) = model::footnote_id_of(ch.c) {
            let lbl = fn_labels
                .get(&id)
                .map(|s| s.as_str())
                .unwrap_or("1");
            push_run(&mut runs, lbl, fn_sup_style(ch.style));
            prev_emitted = lbl.chars().last();
            i += 1;
            continue;
        }
        if let Some(id) = model::endnote_id_of(ch.c) {
            let lbl = fn_labels
                .get(&(id | EN_LABEL_KEY_BIT))
                .map(|s| s.as_str())
                .unwrap_or("i");
            push_run(&mut runs, lbl, fn_sup_style(ch.style));
            prev_emitted = lbl.chars().last();
            i += 1;
            continue;
        }
        let proportional = is_proportional_face(ch.style, base_font)
            && SMART_PUNCT.with(|c| c.get());
        if proportional {
            let same_style = |idx: usize| -> bool {
                idx < end
                    && !model::is_note_char(chars[idx].c)
                    && chars[idx].style == ch.style
            };
            if ch.c == '-'
                && same_style(i + 1)
                && same_style(i + 2)
                && chars[i + 1].c == '-'
                && chars[i + 2].c == '-'
            {
                push_run(&mut runs, "—", ch.style);
                prev_emitted = Some('—');
                i += 3;
                continue;
            }
            if ch.c == '-' && same_style(i + 1) && chars[i + 1].c == '-' {
                push_run(&mut runs, "–", ch.style);
                prev_emitted = Some('–');
                i += 2;
                continue;
            }
            if ch.c == '.'
                && same_style(i + 1)
                && same_style(i + 2)
                && chars[i + 1].c == '.'
                && chars[i + 2].c == '.'
            {
                push_run(&mut runs, "…", ch.style);
                prev_emitted = Some('…');
                i += 3;
                continue;
            }
            let out_ch = if ch.c == '-'
                && i > 0
                && i + 1 < chars.len()
                && raw[i - 1].is_ascii_digit()
                && raw[i + 1].is_ascii_digit()
                && !is_code_or_hyphen_chain(&raw, i)
            {
                '–'
            } else if ch.c == '"' {
                if is_opening_quote_context(prev_emitted) {
                    '“'
                } else {
                    '”'
                }
            } else if ch.c == '\'' {
                if is_opening_quote_context(prev_emitted)
                    && raw.get(i + 1).map(|n| n.is_ascii_digit()).unwrap_or(false)
                {
                    '’'
                } else if is_opening_quote_context(prev_emitted) {
                    '‘'
                } else {
                    '’'
                }
            } else {
                ch.c
            };
            // Upright roman parentheses & brackets inside italic runs (Bringhurst §5.3.2).
            let out_style = if ch.style.italic
                && matches!(out_ch, '(' | ')' | '[' | ']' | '{' | '}')
            {
                Style {
                    italic: false,
                    ..ch.style
                }
            } else {
                ch.style
            };
            let mut buf = [0u8; 4];
            push_run(&mut runs, out_ch.encode_utf8(&mut buf), out_style);
            prev_emitted = Some(out_ch);
        } else {
            let mut buf = [0u8; 4];
            push_run(&mut runs, ch.c.encode_utf8(&mut buf), ch.style);
            prev_emitted = Some(ch.c);
        }
        i += 1;
    }
    runs
}

#[allow(clippy::too_many_arguments)]
fn wrap_cell_measured(
    ctx: &egui::Context,
    chars: &[Ch],
    avail: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> Vec<(usize, usize, bool)> {
    let mut out = Vec::new();
    let mut seg_start = 0usize;
    for (i, ch) in chars.iter().enumerate() {
        if ch.c == '\n' {
            let sub = wrap_measured(
                ctx,
                &chars[seg_start..i],
                avail,
                size,
                base_font,
                base_size,
                fn_labels,
            );
            let n = sub.len();
            for (k, (a, b, _)) in sub.into_iter().enumerate() {
                out.push((seg_start + a, seg_start + b, k + 1 == n));
            }
            seg_start = i + 1;
        }
    }
    let sub = wrap_measured(
        ctx,
        &chars[seg_start..],
        avail,
        size,
        base_font,
        base_size,
        fn_labels,
    );
    let n = sub.len();
    for (k, (a, b, _)) in sub.into_iter().enumerate() {
        out.push((seg_start + a, seg_start + b, k + 1 == n));
    }
    if out.is_empty() {
        out.push((0, 0, true));
    }
    out
}

/// The width of a styled character range, measured in the face that will be
/// printed. This is what makes the page a page and not a copy of the screen.
#[allow(clippy::too_many_arguments)]
fn measure_chars(
    ctx: &egui::Context,
    chars: &[Ch],
    start: usize,
    end: usize,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> f32 {
    if start >= end {
        return 0.0;
    }
    let mut runs = runs_from_chars(chars, start, end, fn_labels, base_font);
    measure_runs(ctx, &mut runs, size, base_font, base_size)
}

/// Start and end of each run of non-space characters. Spaces between words
/// stay in the source range so repeated spaces keep their width on the page.
fn word_ranges(chars: &[Ch]) -> Vec<(usize, usize)> {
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

#[allow(clippy::too_many_arguments)]
fn try_hyphen_split(
    ctx: &egui::Context,
    chars: &[Ch],
    word_start: usize,
    word_end: usize,
    rem_w: f32,
    allow_auto: bool,
    consecutive_hyphens: usize,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> Option<(usize, usize, bool)> {
    if word_end <= word_start + 3 || rem_w <= size {
        return None;
    }
    // 1. Explicit soft hyphens (\u{00AD}) and hard hyphens ('-') inside the word.
    let mut best_explicit: Option<(usize, usize, bool)> = None;
    for k in (word_start + 1)..(word_end - 1) {
        let ch = chars[k].c;
        if ch == '\u{00AD}' {
            let pre_w = measure_chars(ctx, chars, word_start, k, size, base_font, base_size, fn_labels);
            let hy_w = measure_single_pt(ctx, "-", chars[k.saturating_sub(1)].style, size, base_font);
            if pre_w + hy_w <= rem_w {
                best_explicit = Some((k, k + 1, true));
            }
        } else if ch == '-' && k > word_start + 1 {
            let pre_w = measure_chars(ctx, chars, word_start, k + 1, size, base_font, base_size, fn_labels);
            if pre_w <= rem_w {
                best_explicit = Some((k + 1, k + 1, false));
            }
        }
    }
    if best_explicit.is_some() {
        return best_explicit;
    }

    // 2. Automatic English hyphenation (cap consecutive hyphenated lines at 3).
    if !allow_auto || consecutive_hyphens >= 3 {
        return None;
    }
    let mut alpha_start = word_start;
    while alpha_start < word_end && matches!(chars[alpha_start].c, '"' | '\'' | '(' | '[' | '{' | '“' | '‘') {
        alpha_start += 1;
    }
    let mut alpha_end = word_end;
    while alpha_end > alpha_start && matches!(chars[alpha_end - 1].c, ',' | '.' | ';' | ':' | '!' | '?' | '"' | '\'' | ')' | ']' | '}' | '”' | '’') {
        alpha_end -= 1;
    }
    if alpha_end <= alpha_start + 5 {
        return None;
    }
    if chars[alpha_start..alpha_end].iter().any(|c| !c.c.is_alphabetic()) {
        return None;
    }
    // Never auto-hyphenate monospace runs.
    let fidx = chars[alpha_start].style.font.unwrap_or(base_font);
    if theme::URW_FACES.get(fidx).is_some_and(|f| f.mono) {
        return None;
    }
    let word_str: String = chars[alpha_start..alpha_end].iter().map(|c| c.c).collect();
    let breaks = crate::hyphen::hyphenate_word(&word_str);
    let mut best_auto: Option<(usize, usize, bool)> = None;
    for b in breaks {
        let split_idx = alpha_start + b;
        let pre_w = measure_chars(ctx, chars, word_start, split_idx, size, base_font, base_size, fn_labels);
        let hy_w = measure_single_pt(ctx, "-", chars[split_idx - 1].style, size, base_font);
        if pre_w + hy_w <= rem_w {
            best_auto = Some((split_idx, split_idx, true));
        }
    }
    best_auto
}

/// Wrap a paragraph at the paper's measured width, in the document's own
/// face and point size. Returns `(start, end, append_hyphen)` per line.
#[allow(clippy::too_many_arguments)]
fn wrap_measured_hanging(
    ctx: &egui::Context,
    chars: &[Ch],
    avail_first: f32,
    avail_cont: f32,
    auto_hyphen: bool,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> Vec<(usize, usize, bool)> {
    if chars.is_empty() {
        return vec![(0, 0, false)];
    }
    let words = word_ranges(chars);
    if words.is_empty() {
        return vec![(0, 0, false)];
    }

    let mut ranges: Vec<(usize, usize, bool)> = Vec::new();
    let mut line_start = 0usize;
    let mut line_end = 0usize;
    let mut line_w = 0.0f32;
    let mut has_content = false;
    let mut consec_hyphens = 0usize;

    for (orig_ws, word_end) in words {
        let mut word_start = orig_ws;
        loop {
            let avail = if ranges.is_empty() {
                avail_first
            } else {
                avail_cont
            };
            let gap = if has_content {
                measure_chars(ctx, chars, line_end, word_start, size, base_font, base_size, fn_labels)
            } else {
                measure_chars(ctx, chars, line_start, word_start, size, base_font, base_size, fn_labels)
            };
            let word_w = measure_chars(
                ctx,
                chars,
                word_start,
                word_end,
                size,
                base_font,
                base_size,
                fn_labels,
            );

            if has_content && line_w + gap + word_w > avail {
                let rem_w = (avail - line_w - gap).max(0.0);
                if let Some((split_end, next_start, add_hy)) = try_hyphen_split(
                    ctx,
                    chars,
                    word_start,
                    word_end,
                    rem_w,
                    auto_hyphen,
                    consec_hyphens,
                    size,
                    base_font,
                    base_size,
                    fn_labels,
                ) {
                    ranges.push((line_start, split_end, add_hy));
                    consec_hyphens = if add_hy || chars.get(split_end.saturating_sub(1)).is_some_and(|c| c.c == '-') {
                        consec_hyphens + 1
                    } else {
                        0
                    };
                    line_start = next_start;
                    line_end = next_start;
                    line_w = 0.0;
                    has_content = false;
                    word_start = next_start;
                    if word_start < word_end {
                        continue;
                    }
                    break;
                }
                ranges.push((line_start, line_end, false));
                consec_hyphens = 0;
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
            let cur_avail = if ranges.is_empty() {
                avail_first
            } else {
                avail_cont
            };
            if line_w > cur_avail {
                let mut chunk_start = line_start;
                let mut chunk_w = 0.0f32;
                for k in line_start..line_end {
                    let ch_w = measure_chars(ctx, chars, k, k + 1, size, base_font, base_size, fn_labels);
                    let split_avail = if ranges.is_empty() {
                        avail_first
                    } else {
                        avail_cont
                    };
                    if chunk_w + ch_w > split_avail && k > chunk_start {
                        ranges.push((chunk_start, k, false));
                        consec_hyphens = 0;
                        chunk_start = k;
                        chunk_w = 0.0;
                    }
                    chunk_w += ch_w;
                }
                line_start = chunk_start;
                line_w = chunk_w;
            }
            break;
        }
    }

    if line_end > line_start {
        ranges.push((line_start, line_end, false));
    }
    if ranges.is_empty() {
        ranges.push((0, 0, false));
    }
    ranges
}

#[allow(clippy::too_many_arguments)]
fn wrap_measured_with_tabs(
    ctx: &egui::Context,
    chars: &[Ch],
    base_indent: f32,
    cont_indent: f32,
    usable: f32,
    stops: &[TabStop],
    auto_hyphen: bool,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> Vec<(usize, usize, bool)> {
    if !chars.iter().any(|c| c.c == '\t') {
        let avail_first = (usable - base_indent).max(size * 4.0);
        let avail_cont = (usable - cont_indent).max(size * 4.0);
        return wrap_measured_hanging(
            ctx,
            chars,
            avail_first,
            avail_cont,
            auto_hyphen,
            size,
            base_font,
            base_size,
            fn_labels,
        );
    }
    if chars.is_empty() {
        return vec![(0, 0, false)];
    }

    let mut ranges: Vec<(usize, usize, bool)> = Vec::new();
    let mut start = 0usize;
    let len = chars.len();
    let mut consec_hyphens = 0usize;
    while start < len {
        let line_ind = if ranges.is_empty() {
            base_indent
        } else {
            cont_indent
        };
        let avail = (usable - line_ind).max(size * 4.0);
        let mut cur_w = 0.0f32;
        let mut idx = start;
        let mut last_break: Option<(usize, f32)> = None;
        let mut broke = false;

        while idx < len {
            if chars[idx].c == '\t' {
                let stop = model::next_tab_stop(stops, cur_w / 72.0);
                let stop_x = (stop.pos_in * 72.0).max(cur_w + 4.0);
                if stop_x > avail && idx > start {
                    // Tab itself doesn't fit; break before the tab.
                    ranges.push((start, idx, false));
                    consec_hyphens = 0;
                    start = idx;
                    broke = true;
                    break;
                }
                if idx > start {
                    last_break = Some((idx, cur_w));
                }
                cur_w = stop_x;
                idx += 1;
            } else if chars[idx].c == ' ' {
                let sp_w = measure_chars(ctx, chars, idx, idx + 1, size, base_font, base_size, fn_labels);
                if idx > start {
                    last_break = Some((idx, cur_w));
                }
                if cur_w + sp_w > avail && idx > start {
                    ranges.push((start, idx, false));
                    consec_hyphens = 0;
                    start = idx + 1;
                    broke = true;
                    break;
                }
                cur_w += sp_w;
                idx += 1;
            } else {
                let w_start = idx;
                while idx < len && chars[idx].c != ' ' && chars[idx].c != '\t' {
                    idx += 1;
                }
                let word_w = measure_chars(
                    ctx,
                    chars,
                    w_start,
                    idx,
                    size,
                    base_font,
                    base_size,
                    fn_labels,
                );
                if cur_w + word_w > avail && w_start > start {
                    let rem_w = (avail - cur_w).max(0.0);
                    if let Some((split_end, next_start, add_hy)) = try_hyphen_split(
                        ctx,
                        chars,
                        w_start,
                        idx,
                        rem_w,
                        auto_hyphen,
                        consec_hyphens,
                        size,
                        base_font,
                        base_size,
                        fn_labels,
                    ) {
                        ranges.push((start, split_end, add_hy));
                        consec_hyphens = if add_hy || chars.get(split_end.saturating_sub(1)).is_some_and(|c| c.c == '-') {
                            consec_hyphens + 1
                        } else {
                            0
                        };
                        start = next_start;
                        broke = true;
                        break;
                    }
                    if let Some((bk, _)) = last_break {
                        if bk > start {
                            ranges.push((start, bk, false));
                            consec_hyphens = 0;
                            start = if chars[bk].c == ' ' { bk + 1 } else { bk };
                            broke = true;
                            break;
                        }
                    }
                    ranges.push((start, w_start, false));
                    consec_hyphens = 0;
                    start = w_start;
                    broke = true;
                    break;
                }
                cur_w += word_w;
                if cur_w > avail {
                    // Word itself overflows; split by characters.
                    let mut chunk_w = cur_w - word_w;
                    let mut split_at = w_start;
                    for k in w_start..idx {
                        let cw = measure_chars(ctx, chars, k, k + 1, size, base_font, base_size, fn_labels);
                        if chunk_w + cw > avail && k > start {
                            split_at = k;
                            break;
                        }
                        chunk_w += cw;
                    }
                    if split_at > start {
                        ranges.push((start, split_at, false));
                        consec_hyphens = 0;
                        start = split_at;
                        broke = true;
                        break;
                    }
                }
            }
        }
        if !broke {
            ranges.push((start, len, false));
            break;
        }
    }
    if ranges.is_empty() {
        ranges.push((0, 0, false));
    }
    ranges
}

#[allow(clippy::too_many_arguments)]
fn build_tab_segments(
    ctx: &egui::Context,
    chars: &[Ch],
    start: usize,
    end: usize,
    indent: f32,
    stops: &[TabStop],
    fn_labels: &HashMap<u32, String>,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> Vec<TabSegmentLayout> {
    let mut segs: Vec<TabSegmentLayout> = Vec::new();
    let mut cur_x = indent;
    let mut i = start;

    // Text before the first tab.
    let mut first_tab = i;
    while first_tab < end && chars[first_tab].c != '\t' {
        first_tab += 1;
    }
    let mut head_runs = runs_from_chars(chars, i, first_tab, fn_labels, base_font);
    let head_w = measure_runs(ctx, &mut head_runs, size, base_font, base_size);
    segs.push(TabSegmentLayout {
        x: cur_x,
        runs: head_runs,
        leader: TabLeader::None,
        leader_x0: 0.0,
        leader_x1: 0.0,
    });
    cur_x += head_w;
    i = first_tab;

    while i < end {
        // Consume '\t'
        i += 1;
        let seg_start = i;
        while i < end && chars[i].c != '\t' {
            i += 1;
        }
        let mut runs = runs_from_chars(chars, seg_start, i, fn_labels, base_font);
        let seg_w = measure_runs(ctx, &mut runs, size, base_font, base_size);

        let cur_in = (cur_x - indent).max(0.0) / 72.0;
        let stop = model::next_tab_stop(stops, cur_in);
        let stop_x = indent + stop.pos_in * 72.0;
        let min_x = cur_x + 4.0;
        let x_start = match stop.kind {
            TabKind::Left => stop_x.max(min_x),
            TabKind::Right => (stop_x - seg_w).max(min_x),
            TabKind::Center => (stop_x - seg_w * 0.5).max(min_x),
            TabKind::Decimal => {
                let mut before_dot = 0usize;
                let mut found = false;
                for (k, ch) in chars[seg_start..i].iter().enumerate() {
                    if ch.c == '.' {
                        before_dot = k;
                        found = true;
                        break;
                    }
                }
                let prefix_w = if found {
                    measure_chars(
                        ctx,
                        chars,
                        seg_start,
                        seg_start + before_dot,
                        size,
                        base_font,
                        base_size,
                        fn_labels,
                    )
                } else {
                    seg_w
                };
                (stop_x - prefix_w).max(min_x)
            }
        };
        let (leader_x0, leader_x1) = if stop.leader != TabLeader::None && x_start > cur_x + 6.0 {
            (cur_x + 3.0, x_start - 3.0)
        } else {
            (0.0, 0.0)
        };
        segs.push(TabSegmentLayout {
            x: x_start,
            runs,
            leader: stop.leader,
            leader_x0,
            leader_x1,
        });
        cur_x = x_start + seg_w;
    }

    segs
}

#[allow(clippy::too_many_arguments)]
fn wrap_measured(
    ctx: &egui::Context,
    chars: &[Ch],
    avail: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
    fn_labels: &HashMap<u32, String>,
) -> Vec<(usize, usize, bool)> {
    wrap_measured_hanging(
        ctx,
        chars,
        avail,
        avail,
        false,
        size,
        base_font,
        base_size,
        fn_labels,
    )
}

fn push_measured_run(runs: &mut Vec<Run>, run: Run) {
    if run.text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut() {
        if last.style == run.style {
            last.text.push_str(&run.text);
            last.width += run.width;
            return;
        }
    }
    runs.push(run);
}

pub fn split_justified_runs(
    runs: &[Run],
    measure_sub: impl Fn(&str, Style) -> f32,
) -> JustifyParts {
    let mut leading: Vec<Run> = Vec::new();
    let mut words: Vec<Vec<Run>> = Vec::new();
    let mut gaps: Vec<Vec<Run>> = Vec::new();

    for run in runs {
        let mut idx = 0usize;
        let bytes = run.text.as_bytes();
        while idx < bytes.len() {
            let is_space = bytes[idx] == b' ';
            let start = idx;
            while idx < bytes.len() && (bytes[idx] == b' ') == is_space {
                idx += 1;
            }
            let piece = &run.text[start..idx];
            let sub_run = Run {
                text: piece.to_owned(),
                style: run.style,
                width: measure_sub(piece, run.style),
            };
            if is_space {
                if words.is_empty() {
                    push_measured_run(&mut leading, sub_run);
                } else if gaps.len() < words.len() {
                    gaps.push(vec![sub_run]);
                } else {
                    push_measured_run(gaps.last_mut().unwrap(), sub_run);
                }
            } else if words.is_empty() || gaps.len() == words.len() {
                words.push(vec![sub_run]);
            } else {
                push_measured_run(words.last_mut().unwrap(), sub_run);
            }
        }
    }

    let trailing = if !words.is_empty() && gaps.len() == words.len() {
        gaps.pop().unwrap_or_default()
    } else {
        Vec::new()
    };

    JustifyParts {
        leading,
        words,
        gaps,
        trailing,
    }
}

fn line_font_size(runs: &[Run], size: f32, base_size: u8) -> f32 {
    runs.iter()
        .filter(|r| !r.text.is_empty())
        .filter_map(|r| r.style.size)
        .map(|s| (s as f32 / base_size.max(1) as f32) * size)
        .fold(size, f32::max)
}

#[allow(clippy::too_many_arguments)]
fn flush_line(
    ctx: &egui::Context,
    line: &mut Vec<Run>,
    width: &mut f32,
    align: Align,
    indent: f32,
    x_offset: f32,
    usable: f32,
    justify: bool,
    tab_segments: Option<Vec<TabSegmentLayout>>,
    para: usize,
    start: usize,
    end: usize,
    page: &mut Page,
    y: &mut f32,
    line_h: f32,
    max_size: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) {
    let mut runs = std::mem::take(line);
    let exact_w = if tab_segments.is_none() {
        measure_runs(ctx, &mut runs, size, base_font, base_size)
    } else {
        0.0
    };
    let mut justify_final = justify && tab_segments.is_none();
    let justify_parts = justify_final.then(|| {
        split_justified_runs(&runs, |t, st| measure(ctx, t, st, size, base_font, base_size))
    });
    // River guard (Bringhurst §2.1.1): refuse to stretch sparse lines whose
    // extra gap per space would exceed 3.2x the font's normal space width.
    if let Some(parts) = &justify_parts {
        if !parts.gaps.is_empty() {
            let target_w = (usable - indent).max(0.0);
            let space_w = measure_single_pt(ctx, " ", Style::default(), size, base_font).max(2.0);
            let extra = (target_w - exact_w).max(0.0) / parts.gaps.len() as f32;
            if extra > space_w * 3.2 {
                justify_final = false;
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
            justify: justify_final,
            justify_parts: justify_final.then_some(justify_parts).flatten(),
            tab_segments,
            para,
            start,
            end,
            max_size,
            x: x_offset,
            flow_w: usable,
        },
    });
    *y += line_h;
    *width = 0.0;
}

const FN_RULE_GAP: f32 = 12.0;

#[allow(clippy::too_many_arguments)]
fn layout_footnote_entries(
    ctx: &egui::Context,
    entries: &[(u32, String, String)],
    usable: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> (Vec<FootnoteLine>, f32) {
    if entries.is_empty() {
        return (Vec::new(), 0.0);
    }
    let fn_pt = (size - 2.0).clamp(8.0, 11.0);
    let fn_line_h = fn_pt * 1.25;
    let empty_labels = HashMap::new();
    let mut out = Vec::new();
    let mut y = 0.0f32;
    for (entry_idx, (_, label, text)) in entries.iter().enumerate() {
        if entry_idx > 0 {
            y += 2.5;
        }
        let prefix = format!("{}. ", label);
        let prefix_w = measure(ctx, &prefix, Style::default(), fn_pt, base_font, base_size);
        let avail = (usable - prefix_w).max(fn_pt * 4.0);
        let mut first_entry_line = true;
        for raw_line in text.split('\n') {
            let chars: Vec<Ch> = raw_line
                .chars()
                .map(|c| Ch {
                    c,
                    style: Style::default(),
                })
                .collect();
            let ranges = wrap_measured(ctx, &chars, avail, fn_pt, base_font, base_size, &empty_labels);
            for (a, b, _) in ranges {
                let mut runs = runs_from_chars(&chars, a, b, &empty_labels, base_font);
                measure_runs(ctx, &mut runs, fn_pt, base_font, base_size);
                out.push(FootnoteLine {
                    y_from_top: y,
                    x_offset: prefix_w,
                    prefix: if first_entry_line {
                        Some(prefix.clone())
                    } else {
                        None
                    },
                    runs,
                    pt: fn_pt,
                });
                first_entry_line = false;
                y += fn_line_h;
            }
        }
    }
    (out, y)
}

fn finalize_page_footnotes(
    ctx: &egui::Context,
    page: &mut Page,
    entries: &[(u32, String, String)],
    bottom: f32,
    margin_top: f32,
    usable: f32,
    doc: &Doc,
    size: f32,
    base_font: usize,
    base_size: u8,
) {
    if entries.is_empty() {
        return;
    }
    let (mut lines, total_text_h) =
        layout_footnote_entries(ctx, entries, usable, size, base_font, base_size);
    let block_h = FN_RULE_GAP + total_text_h;
    let rule_y = margin_top + (bottom - block_h + 4.0).max(0.0);
    let text_top_y = rule_y + 8.0;
    for fl in &mut lines {
        fl.y_from_top += text_top_y;
    }
    page.footnote_rule = match doc.footnote_opts.rule {
        FootnoteRule::None => None,
        FootnoteRule::Short => Some((rule_y, 0.0, 144.0_f32.min(usable))),
        FootnoteRule::Full => Some((rule_y, 0.0, usable)),
    };
    page.footnote_lines = lines;
}

fn collect_fn_ids(chars: &[Ch], start: usize, end: usize) -> Vec<u32> {
    let mut ids = Vec::new();
    for ch in &chars[start..end.min(chars.len())] {
        if let Some(id) = model::footnote_id_of(ch.c) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    ids
}

fn footnote_height_for(
    ctx: &egui::Context,
    existing: &[(u32, String, String)],
    new_ids: &[u32],
    doc: &Doc,
    usable: f32,
    size: f32,
    base_font: usize,
    base_size: u8,
) -> f32 {
    if new_ids.is_empty() {
        return 0.0;
    }
    let mut combined = existing.to_vec();
    for &id in new_ids {
        if !combined.iter().any(|(eid, _, _)| *eid == id) {
            if let Some(f) = doc.footnote_by_id(id) {
                combined.push((id, "1".to_string(), f.text.clone()));
            }
        }
    }
    if combined.len() == existing.len() {
        return 0.0;
    }
    let (_, text_h) = layout_footnote_entries(ctx, &combined, usable, size, base_font, base_size);
    FN_RULE_GAP + text_h
}

const CELL_PAD_X: f32 = 5.0;
const CELL_PAD_Y: f32 = 3.5;
const TABLE_GAP: f32 = 4.0;

#[allow(unused_assignments)]
pub fn build(ctx: &egui::Context, doc: &Doc, title: &str) -> Preview {
    let _smart_guard = SmartPunctGuard::new(doc.smart_punctuation);
    let base_font = doc.base_font;
    let base_size = doc.base_size;
    let size = base_size as f32;
    let mut cur_paper_size = doc.paper_size;
    let mut cur_landscape = doc.landscape;
    let mut cur_margins = doc.margins;
    let mut cur_spacing = doc.spacing;
    let mut cur_columns = doc.columns.clamp(1, 4);
    let mut cur_column_rule = doc.column_rule;
    let mut cur_section_center_page = false;

    let dims_for = |ps: model::PaperSize, land: bool| -> (f32, f32) {
        let (w, h) = ps.points();
        if land { (h, w) } else { (w, h) }
    };
    let (mut cur_paper_w, mut cur_paper_h) = dims_for(cur_paper_size, cur_landscape);
    let mut cur_margin_top = cur_margins.top * 72.0;
    let mut cur_margin_bottom = cur_margins.bottom * 72.0;
    let mut cur_margin_left = cur_margins.left * 72.0;
    let mut cur_margin_right = cur_margins.right * 72.0;
    let mut usable = (cur_paper_w - cur_margin_left - cur_margin_right).max(size * 6.0);
    let mut line_h = line_height_for(size, cur_spacing);
    let mut bottom = (cur_paper_h - cur_margin_top - cur_margin_bottom - FOOTER).max(line_h);
    let mut col_count = cur_columns as usize;
    let mut col_gap = if col_count > 1 { 18.0 } else { 0.0 };
    let mut col_w = if col_count > 1 {
        ((usable - col_gap * (col_count as f32 - 1.0)) / col_count as f32).max(size * 6.0)
    } else {
        usable
    };
    let mut cur_col = 0usize;
    let mut col_x = 0.0f32;
    let mut zone_top_y = 0.0f32;
    let mut zone_max_y = 0.0f32;
    let mut page_center_flag = false;
    let outline_labels = doc.outline_labels();

    let mut global_fn_labels = doc.footnote_display_numbers();
    let endnote_labels = doc.endnote_display_numbers();
    for (&id, lbl) in &endnote_labels {
        global_fn_labels.insert(id | EN_LABEL_KEY_BIT, lbl.clone());
    }
    let mut page_fn_labels: HashMap<u32, String> = HashMap::new();
    for (&id, lbl) in &endnote_labels {
        page_fn_labels.insert(id | EN_LABEL_KEY_BIT, lbl.clone());
    }
    let mut page_fn_counter = doc.footnote_opts.start_num as usize;
    let mut page_footnotes: Vec<(u32, String, String)> = Vec::new();
    let mut current_fn_block_h = 0.0f32;

    let mut pages: Vec<Page> = Vec::new();
    let mut page = Page::default();
    let mut y = 0.0f32;

    macro_rules! close_col_zone {
        () => {{
            if col_count > 1 && cur_column_rule && zone_max_y > zone_top_y + 0.5 {
                page.column_rules.push(ColumnRuleSpan {
                    columns: col_count as u8,
                    col_gap,
                    y_top: zone_top_y,
                    y_bottom: zone_max_y,
                });
            }
        }};
    }

    macro_rules! finish_cur_page {
        () => {{
            close_col_zone!();
            page.paper_w = cur_paper_w;
            page.paper_h = cur_paper_h;
            page.margin_top = cur_margin_top;
            page.margin_bottom = cur_margin_bottom;
            page.margin_left = cur_margin_left;
            page.margin_right = cur_margin_right;
            page.columns = cur_columns;
            page.column_gap = col_gap;
            page.column_rule = cur_column_rule;
            page.center_vertical = page_center_flag;
            if page.center_vertical && !page.items.is_empty() {
                let mut content_bot = 0.0f32;
                for item in &page.items {
                    match item {
                        PageItem::Text { y: iy, line } => {
                            let lh = line_height_for(line.max_size, cur_spacing);
                            content_bot = content_bot.max(*iy + lh);
                        }
                        PageItem::TableRow(tr) => {
                            content_bot = content_bot.max(tr.y_top + tr.height);
                        }
                        PageItem::HRule { y: iy, .. } => {
                            content_bot = content_bot.max(*iy + line_h * 0.85);
                        }
                    }
                }
                let avail_h = (bottom - current_fn_block_h).max(0.0);
                let shift = ((avail_h - content_bot) * 0.5).max(0.0);
                if shift > 0.5 {
                    for item in &mut page.items {
                        match item {
                            PageItem::Text { y: iy, .. } | PageItem::HRule { y: iy, .. } => {
                                *iy += shift
                            }
                            PageItem::TableRow(tr) => tr.y_top += shift,
                        }
                    }
                    for span in &mut page.column_rules {
                        span.y_top += shift;
                        span.y_bottom += shift;
                    }
                }
            }
            finalize_page_footnotes(
                ctx,
                &mut page,
                &page_footnotes,
                bottom,
                cur_margin_top,
                usable,
                doc,
                size,
                base_font,
                base_size,
            );
            start_page(&mut pages, &mut page, &mut y);
            page_footnotes.clear();
            page_fn_labels.clear();
            for (&id, lbl) in &endnote_labels {
                page_fn_labels.insert(id | EN_LABEL_KEY_BIT, lbl.clone());
            }
            page_fn_counter = doc.footnote_opts.start_num as usize;
            current_fn_block_h = 0.0;
            cur_col = 0;
            col_x = 0.0;
            zone_top_y = 0.0;
            zone_max_y = 0.0;
            page_center_flag = cur_section_center_page;
        }};
    }

    macro_rules! advance_flow {
        () => {{
            if cur_col + 1 < col_count {
                zone_max_y = zone_max_y.max(y);
                cur_col += 1;
                col_x = cur_col as f32 * (col_w + col_gap);
                y = zone_top_y;
            } else {
                zone_max_y = zone_max_y.max(y);
                finish_cur_page!();
            }
        }};
    }

    for (para_index, para) in doc.paras.iter().enumerate() {
        let mut section_started_page = false;
        if let Some(sec) = &para.section {
            if sec.starts_new_page() {
                if !page.is_empty() {
                    zone_max_y = zone_max_y.max(y);
                    finish_cur_page!();
                    section_started_page = true;
                }
                if let Some(ps) = sec.paper_size {
                    cur_paper_size = ps;
                }
                if let Some(land) = sec.landscape {
                    cur_landscape = land;
                }
                if let Some(m) = sec.margins {
                    cur_margins = m;
                }
                if let Some(sp) = sec.spacing {
                    cur_spacing = sp;
                }
                if let Some(c) = sec.columns {
                    cur_columns = c.clamp(1, 4);
                }
                if let Some(r) = sec.column_rule {
                    cur_column_rule = r;
                }
                if let Some(cp) = sec.center_page {
                    cur_section_center_page = cp;
                    page_center_flag = cp;
                }
                let (nw, nh) = dims_for(cur_paper_size, cur_landscape);
                cur_paper_w = nw;
                cur_paper_h = nh;
                cur_margin_top = cur_margins.top * 72.0;
                cur_margin_bottom = cur_margins.bottom * 72.0;
                cur_margin_left = cur_margins.left * 72.0;
                cur_margin_right = cur_margins.right * 72.0;
                usable = (cur_paper_w - cur_margin_left - cur_margin_right).max(size * 6.0);
                line_h = line_height_for(size, cur_spacing);
                bottom = (cur_paper_h - cur_margin_top - cur_margin_bottom - FOOTER).max(line_h);
                col_count = cur_columns as usize;
                col_gap = if col_count > 1 { 18.0 } else { 0.0 };
                col_w = if col_count > 1 {
                    ((usable - col_gap * (col_count as f32 - 1.0)) / col_count as f32).max(size * 6.0)
                } else {
                    usable
                };
                cur_col = 0;
                col_x = 0.0;
                zone_top_y = 0.0;
                zone_max_y = 0.0;
            } else {
                let new_cols = sec.columns.map(|c| c.clamp(1, 4)).unwrap_or(cur_columns);
                let new_rule = sec.column_rule.unwrap_or(cur_column_rule);
                if new_cols != cur_columns || new_rule != cur_column_rule {
                    zone_max_y = zone_max_y.max(y);
                    close_col_zone!();
                    y = zone_max_y;
                    if y + 2.0 * line_h > bottom && !page.is_empty() {
                        finish_cur_page!();
                    } else {
                        cur_col = 0;
                        col_x = 0.0;
                        zone_top_y = y;
                        zone_max_y = y;
                    }
                    cur_columns = new_cols;
                    cur_column_rule = new_rule;
                    col_count = cur_columns as usize;
                    col_gap = if col_count > 1 { 18.0 } else { 0.0 };
                    col_w = if col_count > 1 {
                        ((usable - col_gap * (col_count as f32 - 1.0)) / col_count as f32).max(size * 6.0)
                    } else {
                        usable
                    };
                }
                if let Some(sp) = sec.spacing {
                    cur_spacing = sp;
                    line_h = line_height_for(size, cur_spacing);
                    bottom = (cur_paper_h - cur_margin_top - cur_margin_bottom - FOOTER).max(line_h);
                }
                if let Some(cp) = sec.center_page {
                    cur_section_center_page = cp;
                    page_center_flag |= cp;
                }
            }
        }
        if para.center_page {
            page_center_flag = true;
        }
        let eff_page_break = doc.effective_page_break(para_index);
        if eff_page_break && !page.is_empty() && !section_started_page {
            zone_max_y = zone_max_y.max(y);
            finish_cur_page!();
        }
        if para.column_break && col_count > 1 && !page.is_empty() {
            advance_flow!();
        }
        if para.hrule && para.chars.is_empty() && para.table.is_none() {
            let hr_h = line_h * 0.85;
            if y + hr_h + current_fn_block_h > bottom && !page.is_empty() {
                advance_flow!();
            }
            page.items.push(PageItem::HRule {
                y,
                x: col_x,
                w: col_w,
                para: para_index,
            });
            y += hr_h;
            zone_max_y = zone_max_y.max(y);
            continue;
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
                    col_w * (wt / w_sum)
                })
                .collect();
            let mut first_on_page = true;
            for (row_idx, row) in table.rows.iter().enumerate() {
                let mut row_fn_ids = Vec::new();
                for cell in row {
                    for id in collect_fn_ids(&cell.chars, 0, cell.chars.len()) {
                        if !row_fn_ids.contains(&id) {
                            row_fn_ids.push(id);
                        }
                    }
                }
                let active_labels = if doc.footnote_opts.restart_each_page {
                    &page_fn_labels
                } else {
                    &global_fn_labels
                };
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
                        active_labels,
                    );
                    let line_metrics: Vec<(f32, f32)> = ranges
                        .iter()
                        .map(|&(start, end, _)| {
                            let tmp_runs = runs_from_chars(&cell.chars, start, end, active_labels, base_font);
                            let ms = line_font_size(&tmp_runs, size, base_size);
                            let clh = line_height_for(ms, cur_spacing).max(line_h);
                            (ms, clh)
                        })
                        .collect();
                    cells.push((cx, cw, inner_w, cell.align, ranges, line_metrics));
                    cx += cw;
                }
                let row_h = cells
                    .iter()
                    .map(|c| c.5.iter().map(|&(_, clh)| clh).sum::<f32>().max(line_h))
                    .fold(line_h, f32::max)
                    + 2.0 * CELL_PAD_Y;
                let next_fn_h = if row_fn_ids.is_empty() {
                    current_fn_block_h
                } else {
                    footnote_height_for(
                        ctx,
                        &page_footnotes,
                        &row_fn_ids,
                        doc,
                        usable,
                        size,
                        base_font,
                        base_size,
                    )
                    .max(current_fn_block_h)
                };
                if y + row_h + next_fn_h > bottom && !page.is_empty() {
                    advance_flow!();
                    first_on_page = true;
                }
                for &id in &row_fn_ids {
                    if !page_footnotes.iter().any(|(eid, _, _)| *eid == id) {
                        if let Some(fn_item) = doc.footnote_by_id(id) {
                            let lbl = if doc.footnote_opts.restart_each_page {
                                let s = model::format_page_num(
                                    page_fn_counter,
                                    doc.footnote_opts.style,
                                );
                                page_fn_counter += 1;
                                page_fn_labels.insert(id, s.clone());
                                s
                            } else {
                                global_fn_labels
                                    .get(&id)
                                    .cloned()
                                    .unwrap_or_else(|| "1".to_string())
                            };
                            page_footnotes.push((id, lbl, fn_item.text.clone()));
                        }
                    }
                }
                if !row_fn_ids.is_empty() {
                    let (_, th) = layout_footnote_entries(
                        ctx,
                        &page_footnotes,
                        usable,
                        size,
                        base_font,
                        base_size,
                    );
                    current_fn_block_h = FN_RULE_GAP + th;
                }
                let final_labels = if doc.footnote_opts.restart_each_page {
                    &page_fn_labels
                } else {
                    &global_fn_labels
                };
                let laid_cells: Vec<TableCellLayout> = cells
                    .into_iter()
                    .enumerate()
                    .map(|(col_idx, (cx, cw, _inner_w, align, ranges, line_metrics))| {
                        let cell = &row[col_idx];
                        let mut cell_lines = Vec::with_capacity(ranges.len());
                        for ((start, end, is_last), (cl_max_size, cl_line_h)) in
                            ranges.into_iter().zip(line_metrics.into_iter())
                        {
                            let mut runs = runs_from_chars(&cell.chars, start, end, final_labels, base_font);
                            let width = measure_runs(ctx, &mut runs, size, base_font, base_size);
                            let mut justify = align == Align::Full && !is_last;
                            let justify_parts = justify.then(|| {
                                split_justified_runs(&runs, |t, st| {
                                    measure(ctx, t, st, size, base_font, base_size)
                                })
                            });
                            if let Some(parts) = &justify_parts {
                                if !parts.gaps.is_empty() {
                                    let space_w = measure_single_pt(ctx, " ", Style::default(), size, base_font).max(2.0);
                                    let extra = (_inner_w - width).max(0.0) / parts.gaps.len() as f32;
                                    if extra > space_w * 3.2 {
                                        justify = false;
                                    }
                                }
                            }
                            cell_lines.push(CellLine {
                                runs,
                                width,
                                max_size: cl_max_size,
                                line_h: cl_line_h,
                                justify,
                                justify_parts: justify.then_some(justify_parts).flatten(),
                            });
                        }
                        let shade = if table.header_shade && row_idx == 0 {
                            Some((234, 232, 224))
                        } else if cell.shade {
                            Some((243, 241, 234))
                        } else {
                            None
                        };
                        TableCellLayout {
                            x: cx,
                            w: cw,
                            align,
                            shade,
                            top_rule: cell.top_rule,
                            bottom_rule: cell.bottom_rule,
                            lines: cell_lines,
                        }
                    })
                    .collect();
                page.items.push(PageItem::TableRow(TableRowLayout {
                    para: para_index,
                    row: row_idx,
                    x_offset: col_x,
                    y_top: y,
                    height: row_h,
                    pad_x: CELL_PAD_X,
                    pad_y: CELL_PAD_Y,
                    cells: laid_cells,
                    borders: table.borders,
                    horizontal_only: table.horizontal_only,
                    top_border: first_on_page || row_idx == 0,
                    bottom_border: true,
                    double_bottom: table.header_rule && row_idx == 0,
                }));
                y += row_h;
                first_on_page = false;
            }
            y += TABLE_GAP;
            zone_max_y = zone_max_y.max(y);
            continue;
        }

        let para_base = doc.para_base_style(para_index);
        let eff_align = doc.effective_align(para_index);
        let eff_indent = doc.effective_indent(para_index);
        let mut eff_space_after = doc.effective_space_after(para_index);
        if para.space_after == 0
            && matches!(para.style_name.as_deref(), Some("Code" | "Block Quote"))
            && doc.paras.get(para_index + 1).is_some_and(|next| {
                next.style_name == para.style_name && !next.chars.is_empty()
            })
        {
            eff_space_after = 0;
        }
        let orig_len = para.chars.len();
        let mut resolved_chars: Vec<Ch> = para
            .chars
            .iter()
            .map(|ch| Ch {
                c: ch.c,
                style: model::merge_style(para_base, ch.style),
            })
            .collect();
        let outline_info = outline_labels.get(para_index).cloned().flatten();
        let mut prefix_len = 0usize;
        let mut level_extra_px = 0.0f32;
        if let Some((lvl, lbl)) = &outline_info {
            let mut pre: Vec<Ch> = lbl
                .chars()
                .map(|c| Ch {
                    c,
                    style: para_base,
                })
                .collect();
            pre.push(Ch {
                c: ' ',
                style: para_base,
            });
            prefix_len = pre.len();
            pre.extend(resolved_chars);
            resolved_chars = pre;
            level_extra_px = lvl.saturating_sub(1) as f32 * size * 0.75;
        }

        let base_indent_px = eff_indent as f32 * INDENT_CELL_PT + level_extra_px;
        let hang_px = if prefix_len > 0 {
            measure_chars(
                ctx,
                &resolved_chars,
                0,
                prefix_len,
                size,
                base_font,
                base_size,
                &global_fn_labels,
            )
        } else {
            para.hanging as f32 * INDENT_CELL_PT
        };
        let cont_indent_px = base_indent_px + hang_px;
        let para_flow_w = (col_w - para.right_indent as f32 * INDENT_CELL_PT).max(size * 6.0);
        let allow_auto_hyphen_para = doc.hyphenation
            && para.style_name.as_deref() != Some("Code")
            && !theme::URW_FACES
                .get(base_font)
                .is_some_and(|f| f.mono);
        let ranges = wrap_measured_with_tabs(
            ctx,
            &resolved_chars,
            base_indent_px,
            cont_indent_px,
            para_flow_w,
            &doc.tab_stops,
            allow_auto_hyphen_para,
            size,
            base_font,
            base_size,
            &global_fn_labels,
        );
        let line_count = ranges.len();
        let line_meta: Vec<(Vec<u32>, f32, f32)> = ranges
            .iter()
            .map(|&(start, end, _)| {
                let ids = collect_fn_ids(&resolved_chars, start, end);
                let tmp_runs = runs_from_chars(&resolved_chars, start, end, &global_fn_labels, base_font);
                let ms = line_font_size(&tmp_runs, size, base_size);
                (ids, ms, line_height_for(ms, cur_spacing))
            })
            .collect();
        let total_para_h: f32 = line_meta.iter().map(|m| m.2).sum();
        let space_after_pt = if eff_space_after > 0 {
            line_h * (eff_space_after as f32 / 4.0)
        } else {
            0.0
        };

        // Block Protect / Keep Together / Keep with Next.
        if !page.is_empty() && (para.keep_together || para.keep_with_next) {
            let mut chain_h = total_para_h;
            let mut chain_fn_ids: Vec<u32> = Vec::new();
            for (l_ids, _, _) in &line_meta {
                for &id in l_ids {
                    if !chain_fn_ids.contains(&id) {
                        chain_fn_ids.push(id);
                    }
                }
            }
            if para.keep_with_next {
                let mut cur_idx = para_index;
                let mut guard = 0usize;
                while cur_idx + 1 < doc.paras.len() && doc.paras[cur_idx].keep_with_next && guard < 16 {
                    guard += 1;
                    let next_p = &doc.paras[cur_idx + 1];
                    chain_h += space_after_pt.max(0.0);
                    if let Some(table) = &next_p.table {
                        chain_h += (table.rows.len() as f32 * (line_h + 2.0 * CELL_PAD_Y)).min(bottom);
                        break;
                    } else {
                        let nb = doc.para_base_style(cur_idx + 1);
                        let nchars: Vec<Ch> = next_p
                            .chars
                            .iter()
                            .map(|c| Ch { c: c.c, style: model::merge_style(nb, c.style) })
                            .collect();
                        let ni = doc.effective_indent(cur_idx + 1) as f32 * INDENT_CELL_PT;
                        let nfw = (col_w - next_p.right_indent as f32 * INDENT_CELL_PT).max(size * 6.0);
                        let nr = wrap_measured_with_tabs(
                            ctx,
                            &nchars,
                            ni,
                            ni + next_p.hanging as f32 * INDENT_CELL_PT,
                            nfw,
                            &doc.tab_stops,
                            false,
                            size,
                            base_font,
                            base_size,
                            &global_fn_labels,
                        );
                        chain_h += nr.len() as f32 * line_h;
                        for (a, b, _) in &nr {
                            for id in collect_fn_ids(&nchars, *a, *b) {
                                if !chain_fn_ids.contains(&id) {
                                    chain_fn_ids.push(id);
                                }
                            }
                        }
                    }
                    cur_idx += 1;
                }
            }
            let chain_fn_h = if chain_fn_ids.is_empty() {
                current_fn_block_h
            } else {
                footnote_height_for(
                    ctx,
                    &page_footnotes,
                    &chain_fn_ids,
                    doc,
                    usable,
                    size,
                    base_font,
                    base_size,
                )
                .max(current_fn_block_h)
            };
            if chain_h <= bottom && y + chain_h + chain_fn_h > bottom {
                advance_flow!();
            }
        }

        // Keep headings with following content (Bringhurst §2.4.8).
        let is_heading = is_heading_para(doc, para_index);
        let has_next_content = doc.paras.iter().skip(para_index + 1).any(|np| {
            np.table.is_some() || !np.chars.is_empty()
        });
        if !page.is_empty() && is_heading && has_next_content {
            let need = total_para_h + space_after_pt + 2.0 * line_h;
            if y + need + current_fn_block_h > bottom {
                advance_flow!();
            }
        } else if !page.is_empty() && line_count >= 2 {
            // Orphan protection: never leave line 0 of a multi-line paragraph alone.
            // Keep 2- and 3-line paragraphs wholly intact across page breaks.
            let check_lines = if line_count <= 3 { line_count } else { 2 };
            let mut need_h = 0.0f32;
            let mut ids: Vec<u32> = Vec::new();
            for (l_ids, _, lh) in line_meta.iter().take(check_lines) {
                need_h += *lh;
                for &id in l_ids {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
            let fn_h = if ids.is_empty() {
                current_fn_block_h
            } else {
                footnote_height_for(
                    ctx,
                    &page_footnotes,
                    &ids,
                    doc,
                    usable,
                    size,
                    base_font,
                    base_size,
                )
                .max(current_fn_block_h)
            };
            if y + need_h + fn_h > bottom {
                advance_flow!();
            }
        }

        let mut lines_on_this_page = 0usize;
        for (line_no, &(dstart, dend, append_hyphen)) in ranges.iter().enumerate() {
            let start = dstart.saturating_sub(prefix_len).min(orig_len);
            let end = dend.saturating_sub(prefix_len).min(orig_len);
            let (ref line_fn_ids, max_size, this_line_h) = line_meta[line_no];
            let next_fn_h = if line_fn_ids.is_empty() {
                current_fn_block_h
            } else {
                footnote_height_for(
                    ctx,
                    &page_footnotes,
                    line_fn_ids,
                    doc,
                    usable,
                    size,
                    base_font,
                    base_size,
                )
                .max(current_fn_block_h)
            };
            // Widow protection: move the penultimate line onto the next page
            // together with the final line instead of stranding the last line alone.
            let widow_break = !page.is_empty()
                && line_count >= 4
                && line_no == line_count - 2
                && lines_on_this_page >= 2
                && y + this_line_h + next_fn_h <= bottom
                && {
                    let (ref last_ids, _, last_h) = line_meta[line_no + 1];
                    let mut combined = line_fn_ids.clone();
                    for &id in last_ids {
                        if !combined.contains(&id) {
                            combined.push(id);
                        }
                    }
                    let last2_fn_h = if combined.is_empty() {
                        current_fn_block_h
                    } else {
                        footnote_height_for(
                            ctx,
                            &page_footnotes,
                            &combined,
                            doc,
                            usable,
                            size,
                            base_font,
                            base_size,
                        )
                        .max(current_fn_block_h)
                    };
                    y + this_line_h + last_h + last2_fn_h > bottom
                };
            if (widow_break || y + this_line_h + next_fn_h > bottom) && !page.is_empty() {
                advance_flow!();
                lines_on_this_page = 0;
            }
            for &id in line_fn_ids {
                if !page_footnotes.iter().any(|(eid, _, _)| *eid == id) {
                    if let Some(fn_item) = doc.footnote_by_id(id) {
                        let lbl = if doc.footnote_opts.restart_each_page {
                            let s = model::format_page_num(
                                page_fn_counter,
                                doc.footnote_opts.style,
                            );
                            page_fn_counter += 1;
                            page_fn_labels.insert(id, s.clone());
                            s
                        } else {
                            global_fn_labels
                                .get(&id)
                                .cloned()
                                .unwrap_or_else(|| "1".to_string())
                        };
                        page_footnotes.push((id, lbl, fn_item.text.clone()));
                    }
                }
            }
            if !line_fn_ids.is_empty() {
                let (_, th) = layout_footnote_entries(
                    ctx,
                    &page_footnotes,
                    usable,
                    size,
                    base_font,
                    base_size,
                );
                current_fn_block_h = FN_RULE_GAP + th;
            }
            let active_labels = if doc.footnote_opts.restart_each_page {
                &page_fn_labels
            } else {
                &global_fn_labels
            };
            let this_indent = if line_no == 0 {
                base_indent_px
            } else {
                cont_indent_px
            };
            let has_tab = resolved_chars[dstart..dend].iter().any(|c| c.c == '\t');
            let mut justify = eff_align == Align::Full && line_no + 1 < line_count;
            let mut tab_segments: Option<Vec<TabSegmentLayout>> = None;
            let mut runs: Vec<Run> = Vec::new();
            let mut line_indent = this_indent;

            if has_tab {
                let segs = build_tab_segments(
                    ctx,
                    &resolved_chars,
                    dstart,
                    dend,
                    this_indent,
                    &doc.tab_stops,
                    active_labels,
                    size,
                    base_font,
                    base_size,
                );
                // If a justified wrapped line has only a single leading tab
                // with no leader, treat it as a first-line indent and justify.
                if justify
                    && segs.len() == 2
                    && segs[0].runs.is_empty()
                    && segs[1].leader == TabLeader::None
                {
                    line_indent = segs[1].x;
                    runs = segs.into_iter().nth(1).unwrap().runs;
                } else {
                    justify = false;
                    tab_segments = Some(segs);
                }
            } else {
                runs = runs_from_chars(&resolved_chars, dstart, dend, active_labels, base_font);
            }
            if append_hyphen {
                let hy_style = dend
                    .checked_sub(1)
                    .and_then(|idx| resolved_chars.get(idx))
                    .map(|c| c.style)
                    .unwrap_or(para_base);
                if let Some(segs) = &mut tab_segments {
                    if let Some(last_seg) = segs.last_mut() {
                        push_run(&mut last_seg.runs, "-", hy_style);
                    }
                } else {
                    push_run(&mut runs, "-", hy_style);
                }
            }
            let mut width = 0.0f32;
            flush_line(
                ctx,
                &mut runs,
                &mut width,
                eff_align,
                line_indent,
                col_x,
                para_flow_w,
                justify,
                tab_segments,
                para_index,
                start,
                end,
                &mut page,
                &mut y,
                this_line_h,
                max_size,
                size,
                base_font,
                base_size,
            );
            zone_max_y = zone_max_y.max(y);
            lines_on_this_page += 1;
        }
        if space_after_pt > 0.0 {
            y += space_after_pt;
            zone_max_y = zone_max_y.max(y);
        }
    }

    // Endnotes section (printed at the end of the document).
    let en_order = doc.endnote_order();
    if !en_order.is_empty() {
        let en_nums = doc.endnote_display_numbers();
        if doc.endnote_opts.new_page && !page.is_empty() {
            zone_max_y = zone_max_y.max(y);
            finish_cur_page!();
        } else if !page.is_empty() {
            zone_max_y = zone_max_y.max(y);
            close_col_zone!();
            y = zone_max_y + line_h * 1.2;
            if y + 2.0 * line_h > bottom {
                finish_cur_page!();
            }
        }
        cur_columns = 1;
        cur_column_rule = false;
        col_count = 1;
        col_gap = 0.0;
        col_w = usable;
        cur_col = 0;
        col_x = 0.0;
        zone_top_y = y;
        zone_max_y = y;
        cur_section_center_page = false;
        page_center_flag = false;

        if !doc.endnote_opts.heading.is_empty() {
            let h_style = Style {
                bold: true,
                size: Some(((size * 1.15).round() as u8).max(base_size)),
                ..Style::default()
            };
            let h_chars: Vec<Ch> = doc
                .endnote_opts
                .heading
                .chars()
                .map(|c| Ch { c, style: h_style })
                .collect();
            let mut h_runs = runs_from_chars(&h_chars, 0, h_chars.len(), &global_fn_labels, base_font);
            let h_sz = line_font_size(&h_runs, size, base_size);
            let h_lh = line_height_for(h_sz, cur_spacing);
            if y + h_lh + line_h > bottom && !page.is_empty() {
                finish_cur_page!();
            }
            let mut hw = 0.0;
            flush_line(
                ctx,
                &mut h_runs,
                &mut hw,
                Align::Left,
                0.0,
                0.0,
                usable,
                false,
                None,
                usize::MAX,
                0,
                0,
                &mut page,
                &mut y,
                h_lh,
                h_sz,
                size,
                base_font,
                base_size,
            );
            y += line_h * 0.4;
        }
        let en_pt = (size - 1.0).clamp(9.0, 12.0);
        let en_lh = en_pt * 1.25;
        let en_style = Style {
            size: Some(en_pt.round() as u8),
            ..Style::default()
        };
        let empty_labels = HashMap::new();
        for (id, _) in en_order {
            let Some(en_item) = doc.endnote_by_id(id) else {
                continue;
            };
            let lbl = en_nums.get(&id).map(|s| s.as_str()).unwrap_or("i");
            let prefix = format!("{lbl}. ");
            let prefix_w = measure(ctx, &prefix, en_style, size, base_font, base_size);
            let avail = (usable - prefix_w).max(en_pt * 4.0);
            let mut first = true;
            for raw_line in en_item.text.split('\n') {
                let mut line_chars: Vec<Ch> = if first {
                    prefix.chars().map(|c| Ch { c, style: en_style }).collect()
                } else {
                    Vec::new()
                };
                line_chars.extend(raw_line.chars().map(|c| Ch { c, style: en_style }));
                let first_avail = if first { usable } else { avail };
                let ranges = wrap_measured_hanging(
                    ctx,
                    &line_chars,
                    first_avail,
                    avail,
                    false,
                    size,
                    base_font,
                    base_size,
                    &empty_labels,
                );
                for (li, (a, b, _)) in ranges.into_iter().enumerate() {
                    if y + en_lh > bottom && !page.is_empty() {
                        finish_cur_page!();
                    }
                    let mut runs = runs_from_chars(&line_chars, a, b, &empty_labels, base_font);
                    let ind = if first && li == 0 { 0.0 } else { prefix_w };
                    let mut w = 0.0;
                    flush_line(
                        ctx,
                        &mut runs,
                        &mut w,
                        Align::Left,
                        ind,
                        0.0,
                        usable,
                        false,
                        None,
                        usize::MAX,
                        0,
                        0,
                        &mut page,
                        &mut y,
                        en_lh,
                        en_pt,
                        size,
                        base_font,
                        base_size,
                    );
                }
                first = false;
            }
            y += 2.5;
        }
    }

    if !page.is_empty() || pages.is_empty() {
        zone_max_y = zone_max_y.max(y);
        finish_cur_page!();
    }

    // Populate headers, footers, and configurable page numbers now that total_pages is known.
    let prop_margins = is_proportional_face(Style::default(), base_font);
    let shape_margin = |s: String| {
        if prop_margins {
            typeset_plain_text_opt(&s, doc.smart_punctuation)
        } else {
            s
        }
    };
    let total_pages = pages.len();
    for (p_idx, pg) in pages.iter_mut().enumerate() {
        let p1 = p_idx + 1;
        let hdr_y = (pg.margin_top * 0.45).clamp(16.0, 42.0);
        let ftr_y = pg.paper_h - (pg.margin_bottom * 0.48).clamp(18.0, 38.0);
        let default_num_y = pg.paper_h - (pg.margin_bottom * 0.42).clamp(16.0, 30.0) - 5.0;
        if !(p_idx == 0 && doc.suppress_header_first) {
            let mut emitted_hdr = false;
            if !doc.header_a.is_empty() && doc.header_a.pages.matches(p1) {
                pg.margin_texts.push(MarginText {
                    text: shape_margin(doc.header_a.render_text(p_idx, total_pages, &doc.page_numbering)),
                    align: doc.header_a.align,
                    y_from_top: hdr_y,
                    size: 9.5,
                    italic: true,
                    dimmed: false,
                });
                emitted_hdr = true;
            }
            if !doc.header_b.is_empty() && doc.header_b.pages.matches(p1) {
                pg.margin_texts.push(MarginText {
                    text: shape_margin(doc.header_b.render_text(p_idx, total_pages, &doc.page_numbering)),
                    align: doc.header_b.align,
                    y_from_top: if emitted_hdr { hdr_y + 12.0 } else { hdr_y },
                    size: 9.5,
                    italic: true,
                    dimmed: false,
                });
            }
        }
        if !(p_idx == 0 && doc.suppress_footer_first) {
            let mut emitted_ftr = false;
            if !doc.footer_a.is_empty() && doc.footer_a.pages.matches(p1) {
                pg.margin_texts.push(MarginText {
                    text: shape_margin(doc.footer_a.render_text(p_idx, total_pages, &doc.page_numbering)),
                    align: doc.footer_a.align,
                    y_from_top: ftr_y,
                    size: 9.5,
                    italic: true,
                    dimmed: false,
                });
                emitted_ftr = true;
            }
            if !doc.footer_b.is_empty() && doc.footer_b.pages.matches(p1) {
                pg.margin_texts.push(MarginText {
                    text: shape_margin(doc.footer_b.render_text(p_idx, total_pages, &doc.page_numbering)),
                    align: doc.footer_b.align,
                    y_from_top: if emitted_ftr { ftr_y - 12.0 } else { ftr_y },
                    size: 9.5,
                    italic: true,
                    dimmed: false,
                });
            }
        }
        let pn = &doc.page_numbering;
        if pn.position != PageNumPos::None && !(p_idx == 0 && pn.suppress_first) {
            let (is_top, align) = match pn.position {
                PageNumPos::TopLeft => (true, Align::Left),
                PageNumPos::TopCenter => (true, Align::Center),
                PageNumPos::TopRight => (true, Align::Right),
                PageNumPos::BottomLeft => (false, Align::Left),
                PageNumPos::BottomCenter => (false, Align::Center),
                PageNumPos::BottomRight => (false, Align::Right),
                PageNumPos::AlternatingTop => (true, if p1 % 2 == 1 { Align::Right } else { Align::Left }),
                PageNumPos::AlternatingBottom => (false, if p1 % 2 == 1 { Align::Right } else { Align::Left }),
                PageNumPos::None => unreachable!(),
            };
            let mut ny = if is_top { hdr_y } else { default_num_y };
            if pg
                .margin_texts
                .iter()
                .any(|mt| (mt.y_from_top - ny).abs() < 8.0 && mt.align == align)
            {
                ny = if is_top { ny + 12.0 } else { ny - 12.0 };
            }
            pg.margin_texts.push(MarginText {
                text: pn.format_for_page(p_idx, total_pages),
                align,
                y_from_top: ny,
                size: 10.0,
                italic: false,
                dimmed: true,
            });
        }
    }

    let first_pg = pages.first();
    let (paper_w, paper_h, margin_top, margin_bottom, margin_left, margin_right) =
        if let Some(fp) = first_pg {
            (
                fp.paper_w,
                fp.paper_h,
                fp.margin_top,
                fp.margin_bottom,
                fp.margin_left,
                fp.margin_right,
            )
        } else {
            (
                cur_paper_w,
                cur_paper_h,
                cur_margin_top,
                cur_margin_bottom,
                cur_margin_left,
                cur_margin_right,
            )
        };

    Preview {
        pages,
        size,
        spacing: doc.spacing,
        title: title.to_string(),
        base_font,
        base_size,
        paper_w,
        paper_h,
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
        columns: doc.columns.clamp(1, 4),
        column_gap: if doc.columns > 1 { 18.0 } else { 0.0 },
        column_rule: doc.column_rule,
    }
}

fn is_heading_para(doc: &Doc, para_index: usize) -> bool {
    let para = &doc.paras[para_index];
    if para.table.is_some() || para.chars.is_empty() {
        return false;
    }
    if matches!(
        para.style_name.as_deref(),
        Some("Title" | "Subtitle" | "Heading 1" | "Heading 2" | "Heading 3")
    ) {
        return true;
    }
    let para_base = doc.para_base_style(para_index);
    let first_sz = para
        .chars
        .first()
        .map(|c| model::merge_style(para_base, c.style).size)
        .unwrap_or(para_base.size);
    first_sz.map(|s| s > doc.base_size).unwrap_or(false)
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

    /// Paper and margin dimensions `(w, h, top, bottom, left, right)` for one page.
    pub fn page_geometry(&self, page_index: usize) -> (f32, f32, f32, f32, f32, f32) {
        if let Some(pg) = self.pages.get(page_index) {
            if pg.paper_w > 0.0 && pg.paper_h > 0.0 {
                return (
                    pg.paper_w,
                    pg.paper_h,
                    pg.margin_top,
                    pg.margin_bottom,
                    pg.margin_left,
                    pg.margin_right,
                );
            }
        }
        (
            self.paper_w,
            self.paper_h,
            self.margin_top,
            self.margin_bottom,
            self.margin_left,
            self.margin_right,
        )
    }

    /// The printed page that holds a cursor position. The page wraps in the
    /// printer's face, so this is not the same thing as the screen row.
    pub fn page_for_pos(&self, pos: Pos) -> usize {
        let mut last = 0usize;
        for (page_index, page) in self.pages.iter().enumerate() {
            for item in &page.items {
                match item {
                    PageItem::Text { line, .. } => {
                        if line.para == usize::MAX || line.para != pos.p {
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
                    PageItem::HRule { para, .. } => {
                        if *para == pos.p {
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
    let p_idx = page_index.min(preview.pages.len().saturating_sub(1));
    let (pw, ph, m_top, _m_bot, m_left, m_right) = preview.page_geometry(p_idx);
    let scale = view_scale_for(pw, ph, area, zoom);
    let size = Vec2::new(pw * scale, ph * scale);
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
    let page = preview.pages.get(p_idx);
    if let Some(page) = page {
        let line_h = preview.line_height();
        for item in &page.items {
            match item {
                PageItem::Text { y: item_y, line } => {
                    let y = paper.top() + (m_top + *item_y) * scale;
                    if let Some(segs) = &line.tab_segments {
                        for seg in segs {
                            if seg.leader != TabLeader::None && seg.leader_x1 > seg.leader_x0 {
                                let lx0 = paper.left() + (m_left + line.x + seg.leader_x0) * scale;
                                let lx1 = paper.left() + (m_left + line.x + seg.leader_x1) * scale;
                                let base_font_id = scaled_font_id(Style::default(), preview, scale);
                                let row_h = ctx.fonts(|f| f.row_height(&base_font_id));
                                match seg.leader {
                                    TabLeader::Dots => {
                                        // Grid-aligned open dot leaders (Bringhurst §2.1.10).
                                        let grid_pt = 7.5_f32;
                                        let abs_x0 = m_left + line.x + seg.leader_x0;
                                        let abs_x1 = m_left + line.x + seg.leader_x1;
                                        let mut gx = (abs_x0 / grid_pt).ceil() * grid_pt;
                                        if gx < abs_x0 {
                                            gx = abs_x0;
                                        }
                                        while gx < abs_x1 - 1.0 {
                                            clip.text(
                                                Pos2::new(paper.left() + gx * scale, y + row_h * 0.58),
                                                Align2::LEFT_CENTER,
                                                ".",
                                                FontId::new(
                                                    preview.size * scale * 0.9,
                                                    theme::urw_family(preview.base_font, Style::default()),
                                                ),
                                                pal.paper_dim,
                                            );
                                            gx += grid_pt;
                                        }
                                    }
                                    TabLeader::Dashes => {
                                        let step = (6.5 * scale).max(4.5);
                                        let mut px = lx0;
                                        while px < lx1 - 2.0 {
                                            clip.line_segment(
                                                [
                                                    Pos2::new(px, y + row_h * 0.62),
                                                    Pos2::new((px + step * 0.55).min(lx1), y + row_h * 0.62),
                                                ],
                                                Stroke::new((0.65 * scale).max(0.6), pal.paper_dim),
                                            );
                                            px += step;
                                        }
                                    }
                                    TabLeader::Underline => {
                                        clip.line_segment(
                                            [
                                                Pos2::new(lx0, y + row_h * 0.88),
                                                Pos2::new(lx1, y + row_h * 0.88),
                                            ],
                                            Stroke::new((0.65 * scale).max(0.6), pal.paper_ink),
                                        );
                                    }
                                    TabLeader::None => {}
                                }
                            }
                            if !seg.runs.is_empty() {
                                let sx = paper.left() + (m_left + line.x + seg.x) * scale;
                                draw_simple_galley(ctx, &clip, &seg.runs, sx, y, preview, scale, pal);
                            }
                        }
                    } else {
                        let align_offset = match line.align {
                            Align::Left | Align::Full => 0.0,
                            Align::Center => ((line.flow_w - line.indent - line.width) * 0.5).max(0.0),
                            Align::Right => (line.flow_w - line.indent - line.width).max(0.0),
                        };
                        let x = paper.left() + (m_left + line.x + line.indent + align_offset) * scale;
                        if line.justify {
                            if let Some(parts) = line.justify_parts.as_ref().filter(|p| !p.gaps.is_empty()) {
                                let target_w = ((line.flow_w - line.indent).max(0.0)) * scale;
                                draw_justified_line(ctx, &clip, parts, x, y, target_w, preview, scale, pal);
                            } else {
                                draw_simple_galley(ctx, &clip, &line.runs, x, y, preview, scale, pal);
                            }
                        } else {
                            draw_simple_galley(ctx, &clip, &line.runs, x, y, preview, scale, pal);
                        }
                    }
                }
                PageItem::HRule { y: item_y, x: item_x, w: item_w, .. } => {
                    let ry = paper.top() + (m_top + *item_y + line_h * 0.42) * scale;
                    let x0 = paper.left() + (m_left + *item_x) * scale;
                    let x1 = x0 + *item_w * scale;
                    clip.line_segment(
                        [Pos2::new(x0, ry), Pos2::new(x1, ry)],
                        Stroke::new((0.75 * scale).max(0.75), pal.paper_ink),
                    );
                }
                PageItem::TableRow(tr) => {
                    let row_top = paper.top() + (m_top + tr.y_top) * scale;
                    let row_bot = row_top + tr.height * scale;
                    for cell in &tr.cells {
                        let cell_left = paper.left() + (m_left + tr.x_offset + cell.x) * scale;
                        let cell_right = cell_left + cell.w * scale;
                        let cell_rect = Rect::from_min_max(
                            Pos2::new(cell_left, row_top),
                            Pos2::new(cell_right, row_bot),
                        )
                        .intersect(paper_clip_rect);
                        let cell_clip = painter.with_clip_rect(cell_rect);
                        if let Some((r, g, b)) = cell.shade {
                            cell_clip.rect_filled(cell_rect, 0.0, Color32::from_rgb(r, g, b));
                        }
                        let inner_w = (cell.w - 2.0 * tr.pad_x).max(0.0);
                        let mut ly = 0.0f32;
                        for cl in &cell.lines {
                            if !cl.runs.is_empty() {
                                let align_off = match cell.align {
                                    Align::Left | Align::Full => 0.0,
                                    Align::Center => ((inner_w - cl.width) * 0.5).max(0.0),
                                    Align::Right => (inner_w - cl.width).max(0.0),
                                };
                                let cx = cell_left + (tr.pad_x + align_off) * scale;
                                let cy = row_top + (tr.pad_y + ly) * scale;
                                if cl.justify {
                                    if let Some(parts) = cl.justify_parts.as_ref().filter(|p| !p.gaps.is_empty()) {
                                        draw_justified_line(
                                            ctx,
                                            &cell_clip,
                                            parts,
                                            cx,
                                            cy,
                                            inner_w * scale,
                                            preview,
                                            scale,
                                            pal,
                                        );
                                    } else {
                                        draw_simple_galley(ctx, &cell_clip, &cl.runs, cx, cy, preview, scale, pal);
                                    }
                                } else {
                                    draw_simple_galley(ctx, &cell_clip, &cl.runs, cx, cy, preview, scale, pal);
                                }
                            }
                            ly += cl.line_h;
                        }
                    }
                    let stroke = Stroke::new((0.6 * scale).max(0.6), pal.paper_ink);
                    if tr.borders {
                        let x_start = paper.left() + (m_left + tr.x_offset) * scale;
                        let x_end = tr
                            .cells
                            .last()
                            .map(|c| paper.left() + (m_left + tr.x_offset + c.x + c.w) * scale)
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
                        if !tr.horizontal_only {
                            for cell in &tr.cells {
                                let vx = paper.left() + (m_left + tr.x_offset + cell.x) * scale;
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
                    for cell in &tr.cells {
                        let cx0 = paper.left() + (m_left + tr.x_offset + cell.x) * scale;
                        let cx1 = cx0 + cell.w * scale;
                        if cell.top_rule {
                            clip.line_segment(
                                [Pos2::new(cx0, row_top), Pos2::new(cx1, row_top)],
                                stroke,
                            );
                        }
                        if cell.bottom_rule {
                            clip.line_segment(
                                [Pos2::new(cx0, row_bot), Pos2::new(cx1, row_bot)],
                                stroke,
                            );
                        }
                    }
                }
            }
        }
        for span in &page.column_rules {
            let n = span.columns.max(2) as usize;
            let gap = span.col_gap;
            let col_w = ((pw - m_left - m_right) - gap * (n as f32 - 1.0)) / n as f32;
            let y0 = paper.top() + (m_top + span.y_top) * scale;
            let y1 = paper.top() + (m_top + span.y_bottom) * scale;
            for k in 1..n {
                let rx = m_left + k as f32 * (col_w + gap) - gap * 0.5;
                let px = paper.left() + rx * scale;
                clip.line_segment(
                    [Pos2::new(px, y0), Pos2::new(px, y1)],
                    Stroke::new((0.5 * scale).max(0.5), pal.paper_dim),
                );
            }
        }
        // Footnote separator rule and footnote lines (delicate 0.4pt hairline).
        if let Some((rule_y, x0, x1)) = page.footnote_rule {
            let ry = paper.top() + rule_y * scale;
            let rx0 = paper.left() + (m_left + x0) * scale;
            let rx1 = paper.left() + (m_left + x1) * scale;
            clip.line_segment(
                [Pos2::new(rx0, ry), Pos2::new(rx1, ry)],
                Stroke::new((0.4 * scale).max(0.45), pal.paper_ink),
            );
        }
        for fl in &page.footnote_lines {
            let fy = paper.top() + fl.y_from_top * scale;
            let base_x = paper.left() + m_left * scale;
            if let Some(prefix) = &fl.prefix {
                clip.text(
                    Pos2::new(base_x, fy),
                    Align2::LEFT_TOP,
                    prefix,
                    FontId::new(
                        fl.pt * scale,
                        theme::urw_family(preview.base_font, Style::default()),
                    ),
                    pal.paper_ink,
                );
            }
            if !fl.runs.is_empty() {
                let mut fn_prev = preview.clone();
                fn_prev.size = fl.pt;
                draw_simple_galley(
                    ctx,
                    &clip,
                    &fl.runs,
                    base_x + fl.x_offset * scale,
                    fy,
                    &fn_prev,
                    scale,
                    pal,
                );
            }
        }

        // Headers, footers, and configurable page numbers.
        for mt in &page.margin_texts {
            let style = Style {
                italic: mt.italic,
                ..Style::default()
            };
            let font = FontId::new(
                mt.size * scale,
                theme::urw_family(preview.base_font, style),
            );
            let color = if mt.dimmed { pal.paper_dim } else { pal.paper_ink };
            let my = paper.top() + mt.y_from_top * scale;
            let (mx, align2) = match mt.align {
                Align::Left | Align::Full => {
                    (paper.left() + m_left * scale, Align2::LEFT_TOP)
                }
                Align::Center => (paper.center().x, Align2::CENTER_TOP),
                Align::Right => (
                    paper.right() - m_right * scale,
                    Align2::RIGHT_TOP,
                ),
            };
            let picked = theme::urw_pick(preview.base_font, style);
            if text_has_composed_fraction(picked, &mt.text) {
                let fam = theme::urw_family(preview.base_font, style);
                let w = measure_part_screen_width(ctx, picked, &fam, &mt.text, mt.size, 0.0, scale);
                let mx = match mt.align {
                    Align::Left | Align::Full => paper.left() + m_left * scale,
                    Align::Center => paper.center().x - w * 0.5,
                    Align::Right => paper.right() - m_right * scale - w,
                };
                draw_part_text(
                    ctx,
                    &clip,
                    picked,
                    &fam,
                    &mt.text,
                    mt.size,
                    0.0,
                    Stroke::NONE,
                    Stroke::NONE,
                    false,
                    color,
                    mx,
                    my,
                    scale,
                );
            } else {
                clip.text(Pos2::new(mx, my), align2, &mt.text, font, color);
            }
        }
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


fn view_scale_for(paper_w: f32, paper_h: f32, area: Rect, zoom: u8) -> f32 {
    let fit_page = ((area.width() - 80.0) / paper_w)
        .min((area.height() - 40.0) / paper_h)
        .clamp(0.2, 1.25);
    let fit_width = ((area.width() - 80.0) / paper_w).clamp(0.2, 2.5);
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
    let scale = view_scale_for(preview.paper_w, preview.paper_h, area, zoom);
    (preview.paper_h * scale - (area.height() - 12.0).max(10.0)).max(0.0)
}

fn ink_color(style: Style, pal: &Palette) -> Color32 {
    if style.redline {
        model::PrintColor::Red.paper_color(pal.paper_ink)
    } else {
        style.color.paper_color(pal.paper_ink)
    }
}

fn text_format(style: Style, preview: &Preview, scale: f32, pal: &Palette) -> egui::TextFormat {
    let font_idx = style.font.unwrap_or(preview.base_font);
    let pt = effective_pt(style, preview.size, preview.base_size) * scale;
    let underline = if style.underline {
        Stroke::new((preview.size * scale * 0.055).max(0.6), pal.paper_ink)
    } else {
        Stroke::NONE
    };
    let strikethrough = if style.strikeout {
        Stroke::new((preview.size * scale * 0.055).max(0.6), pal.paper_ink)
    } else {
        Stroke::NONE
    };
    egui::TextFormat {
        font_id: FontId::new(pt, theme::urw_family(font_idx, style)),
        color: pal.paper_ink,
        underline,
        strikethrough,
        ..Default::default()
    }
}

fn scaled_font_id(style: Style, preview: &Preview, scale: f32) -> FontId {
    let font_idx = style.font.unwrap_or(preview.base_font);
    let pt = effective_pt(style, preview.size, preview.base_size) * scale;
    FontId::new(pt, theme::urw_family(font_idx, style))
}

fn screen_space_run_width(
    ctx: &egui::Context,
    run: &Run,
    preview: &Preview,
    scale: f32,
) -> f32 {
    let font_id = scaled_font_id(run.style, preview, scale);
    let count = run.text.chars().count() as f32;
    ctx.fonts(|f| f.glyph_width(&font_id, ' ')) * count
}

fn text_has_composed_fraction(picked_idx: usize, text: &str) -> bool {
    text.chars()
        .any(|ch| theme::compose_fraction(picked_idx, ch, 12.0).is_some())
}

fn runs_need_parts(runs: &[Run], preview: &Preview) -> bool {
    runs.iter().any(|r| {
        if r.style.superscript
            || r.style.subscript
            || r.style.small_caps
            || r.style.double_underline
            || r.style.redline
            || r.style.color != model::PrintColor::Default
            || r.text.contains('\u{00A0}')
        {
            return true;
        }
        let picked_idx = theme::urw_pick(r.style.font.unwrap_or(preview.base_font), r.style);
        if text_has_composed_fraction(picked_idx, &r.text) {
            return true;
        }
        let parts = expand_typographic_parts(
            &r.text,
            r.style,
            preview.size,
            preview.base_size,
            preview.base_font,
        );
        parts
            .iter()
            .any(|p| p.tracking.abs() > 1e-4 || p.pre_gap.abs() > 1e-4)
    })
}

enum TextPiece {
    Plain(String),
    Fraction(theme::ComposedFraction),
}

fn split_composed_fractions(picked_idx: usize, text: &str, pt: f32) -> Vec<TextPiece> {
    let mut pieces: Vec<TextPiece> = Vec::new();
    for ch in text.chars() {
        if let Some(cf) = theme::compose_fraction(picked_idx, ch, pt) {
            pieces.push(TextPiece::Fraction(cf));
        } else if let Some(TextPiece::Plain(buf)) = pieces.last_mut() {
            buf.push(ch);
        } else {
            pieces.push(TextPiece::Plain(ch.to_string()));
        }
    }
    pieces
}

fn measure_part_screen_width(
    ctx: &egui::Context,
    picked_idx: usize,
    fam: &egui::FontFamily,
    text: &str,
    pt: f32,
    tracking: f32,
    scale: f32,
) -> f32 {
    let pieces = split_composed_fractions(picked_idx, text, pt);
    let fid = FontId::new(pt * scale, fam.clone());
    let mut w = 0.0_f32;
    let count = pieces.len();
    for (idx, piece) in pieces.into_iter().enumerate() {
        match piece {
            TextPiece::Plain(buf) => {
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &buf,
                    0.0,
                    egui::TextFormat {
                        font_id: fid.clone(),
                        color: Color32::WHITE,
                        extra_letter_spacing: tracking * scale,
                        ..Default::default()
                    },
                );
                w += ctx.fonts(|f| f.layout_job(job).size().x);
            }
            TextPiece::Fraction(cf) => {
                w += cf.width * scale;
            }
        }
        if idx + 1 < count && tracking.abs() > 1e-4 {
            w += tracking * scale;
        }
    }
    w
}

#[allow(clippy::too_many_arguments)]
fn draw_part_text(
    ctx: &egui::Context,
    clip: &egui::Painter,
    picked_idx: usize,
    fam: &egui::FontFamily,
    text: &str,
    pt: f32,
    tracking: f32,
    underline: Stroke,
    strikethrough: Stroke,
    double_underline: bool,
    color: Color32,
    x: f32,
    y: f32,
    scale: f32,
) -> f32 {
    let pieces = split_composed_fractions(picked_idx, text, pt);
    let fid = FontId::new(pt * scale, fam.clone());
    let row_h = ctx.fonts(|f| f.row_height(&fid));
    let mut cx = x;
    let count = pieces.len();
    for (idx, piece) in pieces.into_iter().enumerate() {
        match piece {
            TextPiece::Plain(buf) => {
                let draw_buf = if buf.contains('\u{00A0}') {
                    buf.replace('\u{00A0}', " ")
                } else {
                    buf
                };
                let mut job = egui::text::LayoutJob::default();
                job.append(
                    &draw_buf,
                    0.0,
                    egui::TextFormat {
                        font_id: fid.clone(),
                        color,
                        underline: if double_underline { Stroke::NONE } else { underline },
                        strikethrough,
                        extra_letter_spacing: tracking * scale,
                        ..Default::default()
                    },
                );
                let galley = ctx.fonts(|f| f.layout_job(job));
                let gw = galley.size().x;
                clip.galley(Pos2::new(cx, y), galley, color);
                if double_underline && gw > 0.0 {
                    let s = Stroke::new((pt * scale * 0.048).max(0.55), color);
                    let uy1 = y + row_h * 0.90;
                    let uy2 = uy1 + (1.8 * scale).max(1.4);
                    clip.line_segment([Pos2::new(cx, uy1), Pos2::new(cx + gw, uy1)], s);
                    clip.line_segment([Pos2::new(cx, uy2), Pos2::new(cx + gw, uy2)], s);
                }
                cx += gw;
            }
            TextPiece::Fraction(cf) => {
                let fw = cf.width * scale;
                let digit_fid = FontId::new(cf.digit_pt * scale, fam.clone());
                let slash_fid = FontId::new(cf.slash_pt * scale, fam.clone());
                let digit_row_h = ctx.fonts(|f| f.row_height(&digit_fid));
                let slash_row_h = ctx.fonts(|f| f.row_height(&slash_fid));
                let num_y = y + (row_h - digit_row_h) * 0.81 - cf.num_rise * scale;
                let slash_y = y + (row_h - slash_row_h) * 0.81 - cf.slash_rise * scale;
                let den_y = y + (row_h - digit_row_h) * 0.81 + cf.den_drop * scale;
                clip.text(
                    Pos2::new(cx + cf.num_dx * scale, num_y),
                    Align2::LEFT_TOP,
                    cf.num,
                    digit_fid.clone(),
                    color,
                );
                if let Some(sl) = cf.slash_line {
                    let base_y = y + row_h * 0.81;
                    clip.line_segment(
                        [
                            Pos2::new(cx + sl.x0 * scale, base_y - sl.y0 * scale),
                            Pos2::new(cx + sl.x1 * scale, base_y - sl.y1 * scale),
                        ],
                        Stroke::new((sl.stroke_pt * scale).max(0.85), color),
                    );
                } else {
                    clip.text(
                        Pos2::new(cx + cf.slash_dx * scale, slash_y),
                        Align2::LEFT_TOP,
                        cf.slash,
                        slash_fid,
                        color,
                    );
                }
                if let Some(step) = cf.mono_den_step {
                    for (k, dch) in cf.den.chars().enumerate() {
                        clip.text(
                            Pos2::new(cx + (cf.den_dx + k as f32 * step) * scale, den_y),
                            Align2::LEFT_TOP,
                            dch,
                            digit_fid.clone(),
                            color,
                        );
                    }
                } else {
                    clip.text(
                        Pos2::new(cx + cf.den_dx * scale, den_y),
                        Align2::LEFT_TOP,
                        cf.den,
                        digit_fid,
                        color,
                    );
                }
                if double_underline {
                    let s = Stroke::new((pt * scale * 0.048).max(0.55), color);
                    let uy1 = y + row_h * 0.90;
                    let uy2 = uy1 + (1.8 * scale).max(1.4);
                    clip.line_segment([Pos2::new(cx, uy1), Pos2::new(cx + fw, uy1)], s);
                    clip.line_segment([Pos2::new(cx, uy2), Pos2::new(cx + fw, uy2)], s);
                } else if underline != Stroke::NONE {
                    let uy = y + row_h * 0.92;
                    clip.line_segment([Pos2::new(cx, uy), Pos2::new(cx + fw, uy)], underline);
                }
                if strikethrough != Stroke::NONE {
                    let sy = y + row_h * 0.52;
                    clip.line_segment([Pos2::new(cx, sy), Pos2::new(cx + fw, sy)], strikethrough);
                }
                cx += fw;
            }
        }
        if idx + 1 < count && tracking.abs() > 1e-4 {
            cx += tracking * scale;
        }
    }
    cx - x
}

#[allow(clippy::too_many_arguments)]
fn draw_simple_galley(
    ctx: &egui::Context,
    clip: &egui::Painter,
    runs: &[Run],
    x: f32,
    y: f32,
    preview: &Preview,
    scale: f32,
    pal: &Palette,
) {
    if !runs_need_parts(runs, preview) {
        let mut job = egui::text::LayoutJob::default();
        for run in runs {
            job.append(&run.text, 0.0, text_format(run.style, preview, scale, pal));
        }
        let galley = ctx.fonts(|f| f.layout_job(job));
        clip.galley(Pos2::new(x, y), galley, pal.paper_ink);
        return;
    }

    let base_font_id = FontId::new(
        preview.size * scale,
        theme::urw_family(preview.base_font, Style::default()),
    );
    let base_row_h = ctx.fonts(|f| f.row_height(&base_font_id));
    let mut cx = x;
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let n_pt = normal_pt(run.style, preview.size, preview.base_size) * scale;
        let parts = expand_typographic_parts(
            &run.text,
            run.style,
            preview.size,
            preview.base_size,
            preview.base_font,
        );
        let font_idx = run.style.font.unwrap_or(preview.base_font);
        let picked_idx = theme::urw_pick(font_idx, run.style);
        let fam = theme::urw_family(font_idx, run.style);
        for p in parts {
            cx += p.pre_gap * scale;
            let s_pt = p.pt * scale;
            let col = ink_color(p.style, pal);
            let underline = if p.style.underline {
                Stroke::new((preview.size * scale * 0.055).max(0.6), col)
            } else {
                Stroke::NONE
            };
            let strikethrough = if p.style.strikeout {
                Stroke::new((preview.size * scale * 0.055).max(0.6), col)
            } else {
                Stroke::NONE
            };
            let gh = ctx.fonts(|f| f.row_height(&FontId::new(s_pt, fam.clone())));
            let dy = if p.style.superscript {
                -0.14 * n_pt
            } else if p.style.subscript {
                (base_row_h - gh) * 0.78 + 0.18 * n_pt
            } else {
                (base_row_h - gh) * 0.78
            };
            cx += draw_part_text(
                ctx,
                clip,
                picked_idx,
                &fam,
                &p.text,
                p.pt,
                p.tracking,
                underline,
                strikethrough,
                p.style.double_underline,
                col,
                cx,
                y + dy,
                scale,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_justified_line(
    ctx: &egui::Context,
    clip: &egui::Painter,
    parts: &JustifyParts,
    x: f32,
    y: f32,
    target_w: f32,
    preview: &Preview,
    scale: f32,
    pal: &Palette,
) {
    let base_font_id = scaled_font_id(Style::default(), preview, scale);
    let base_row_h = ctx.fonts(|f| f.row_height(&base_font_id));
    let ul_stroke = Stroke::new((preview.size * scale * 0.055).max(0.6), pal.paper_ink);
    let run_ul_y = |style: Style| -> f32 {
        let row_h = ctx.fonts(|f| f.row_height(&scaled_font_id(style, preview, scale)));
        y + (base_row_h - row_h) * 0.78 + row_h
    };
    let run_st_y = |style: Style| -> f32 {
        let row_h = ctx.fonts(|f| f.row_height(&scaled_font_id(style, preview, scale)));
        y + (base_row_h - row_h) * 0.78 + row_h * 0.52
    };

    let leading_run_ws: Vec<f32> = parts
        .leading
        .iter()
        .map(|r| screen_space_run_width(ctx, r, preview, scale))
        .collect();
    let leading_w: f32 = leading_run_ws.iter().sum();

    let word_widths: Vec<f32> = parts
        .words
        .iter()
        .map(|word_runs| {
            word_runs
                .iter()
                .map(|r| {
                    expand_typographic_parts(
                        &r.text,
                        r.style,
                        preview.size,
                        preview.base_size,
                        preview.base_font,
                    )
                    .into_iter()
                    .map(|p| {
                        let font_idx = p.style.font.unwrap_or(preview.base_font);
                        let picked_idx = theme::urw_pick(font_idx, p.style);
                        let fam = theme::urw_family(font_idx, p.style);
                        p.pre_gap * scale
                            + measure_part_screen_width(
                                ctx, picked_idx, &fam, &p.text, p.pt, p.tracking, scale,
                            )
                    })
                    .sum::<f32>()
                })
                .sum()
        })
        .collect();

    let gap_run_ws: Vec<Vec<f32>> = parts
        .gaps
        .iter()
        .map(|gap_runs| {
            gap_runs
                .iter()
                .map(|r| screen_space_run_width(ctx, r, preview, scale))
                .collect()
        })
        .collect();
    let gap_natural_ws: Vec<f32> = gap_run_ws.iter().map(|ws| ws.iter().sum()).collect();

    let words_w: f32 = word_widths.iter().sum();
    let gaps_w: f32 = gap_natural_ws.iter().sum();
    let drawn_w = leading_w + words_w + gaps_w;
    let extra_screen = (target_w - drawn_w) / parts.gaps.len() as f32;

    let mut cx = x;
    for (run, &rw) in parts.leading.iter().zip(&leading_run_ws) {
        let s = Stroke::new((preview.size * scale * 0.055).max(0.6), ink_color(run.style, pal));
        if run.style.double_underline && rw > 0.0 {
            let ul_y = run_ul_y(run.style);
            let off = (1.8 * scale).max(1.4);
            clip.line_segment([Pos2::new(cx, ul_y - off), Pos2::new(cx + rw, ul_y - off)], s);
            clip.line_segment([Pos2::new(cx, ul_y), Pos2::new(cx + rw, ul_y)], s);
        } else if run.style.underline && rw > 0.0 {
            let ul_y = run_ul_y(run.style);
            clip.line_segment([Pos2::new(cx, ul_y), Pos2::new(cx + rw, ul_y)], s);
        }
        if run.style.strikeout && rw > 0.0 {
            let sy = run_st_y(run.style);
            clip.line_segment([Pos2::new(cx, sy), Pos2::new(cx + rw, sy)], s);
        }
        cx += rw;
    }

    for (i, word_runs) in parts.words.iter().enumerate() {
        if runs_need_parts(word_runs, preview) {
            draw_simple_galley(ctx, clip, word_runs, cx, y, preview, scale, pal);
        } else {
            let mut job = egui::text::LayoutJob::default();
            for run in word_runs {
                job.append(&run.text, 0.0, text_format(run.style, preview, scale, pal));
            }
            let galley: Arc<egui::Galley> = ctx.fonts(|f| f.layout_job(job));
            let dy = (base_row_h - galley.size().y) * 0.78;
            clip.galley(Pos2::new(cx, y + dy), galley, pal.paper_ink);
        }
        cx += word_widths[i];
        if let Some(gap_runs) = parts.gaps.get(i) {
            let nat_gap = gap_natural_ws[i];
            let paint_gap = (nat_gap + extra_screen).max(nat_gap * 0.35);
            let mut gx = cx;
            for (run, &rw) in gap_runs.iter().zip(&gap_run_ws[i]) {
                let share = if nat_gap > 0.0 {
                    paint_gap * (rw / nat_gap)
                } else {
                    paint_gap / gap_runs.len().max(1) as f32
                };
                let s = Stroke::new((preview.size * scale * 0.055).max(0.6), ink_color(run.style, pal));
                if run.style.double_underline && share > 0.0 {
                    let ul_y = run_ul_y(run.style);
                    let off = (1.8 * scale).max(1.4);
                    clip.line_segment([Pos2::new(gx, ul_y - off), Pos2::new(gx + share, ul_y - off)], s);
                    clip.line_segment([Pos2::new(gx, ul_y), Pos2::new(gx + share, ul_y)], s);
                } else if run.style.underline && share > 0.0 {
                    let ul_y = run_ul_y(run.style);
                    clip.line_segment(
                        [Pos2::new(gx, ul_y), Pos2::new(gx + share, ul_y)],
                        s,
                    );
                }
                if run.style.strikeout && share > 0.0 {
                    let sy = run_st_y(run.style);
                    clip.line_segment(
                        [Pos2::new(gx, sy), Pos2::new(gx + share, sy)],
                        s,
                    );
                }
                gx += share;
            }
            cx += paint_gap;
        }
    }
    let _ = ul_stroke;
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
        assert_eq!(doc.page_columns(), 84);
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

    #[test]
    fn justify_parts_isolates_leading_preserves_partial_word_and_tables() {
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        let courier = Style {
            font: crate::theme::urw_index("Courier"),
            ..Style::default()
        };
        let runs = vec![
            Run {
                text: "     ".to_string(),
                style: Style::default(),
                width: 0.0,
            },
            Run {
                text: "par".to_string(),
                style: bold,
                width: 0.0,
            },
            Run {
                text: "tial  ".to_string(),
                style: Style::default(),
                width: 0.0,
            },
            Run {
                text: "mono".to_string(),
                style: courier,
                width: 0.0,
            },
        ];
        let parts = split_justified_runs(&runs, |t, st| {
            let picked = theme::urw_pick(theme::DEFAULT_FONT, st);
            theme::ttf_text_width(picked, t, 12.0).unwrap()
        });
        assert_eq!(parts.leading.len(), 1);
        assert_eq!(parts.leading[0].text, "     ");
        assert!((parts.leading[0].width - 15.0).abs() < 1e-4);
        assert_eq!(parts.words.len(), 2);
        assert_eq!(parts.words[0].len(), 2);
        assert_eq!(parts.words[0][0].text, "par");
        assert_eq!(parts.words[0][1].text, "tial");
        assert_eq!(parts.gaps.len(), 1);
        assert_eq!(parts.gaps[0][0].text, "  ");
        assert!((parts.gaps[0][0].width - 6.0).abs() < 1e-4);
        assert!(parts.trailing.is_empty());

        let mut doc = Doc::new("JCELL.WPD");
        doc.insert_table(2, 1, true, false);
        doc.set_align(Align::Full);
        doc.insert_text(
            "This justified table cell wraps across multiple lines inside the left column.",
            Style::default(),
        );
        let prev = build_for_test(&doc);
        let tr = match &prev.pages[0].items[0] {
            PageItem::TableRow(tr) => tr,
            _ => panic!("expected table row"),
        };
        assert!(tr.cells[0].lines.len() >= 2);
        assert!(tr.cells[0].lines[0].justify);
        assert!(tr.cells[0].lines[0].justify_parts.is_some());
        assert!(!tr.cells[0].lines.last().unwrap().justify);
    }

    #[test]
    fn small_caps_super_and_sub_measure_smaller() {
        let normal = Style::default();
        let sup = Style { superscript: true, ..Style::default() };
        let sub = Style { subscript: true, ..Style::default() };
        let sm = Style { small_caps: true, ..Style::default() };
        assert!(effective_pt(sup, 12.0, 12) < 12.0);
        assert!(effective_pt(sub, 12.0, 12) < 12.0);
        let parts = expand_small_caps("Hi There", sm, 12.0, 12);
        assert_eq!(parts[0].0, "H");
        assert!((parts[0].2 - 12.0).abs() < 1e-4);
        assert_eq!(parts[1].0, "I");
        assert!((parts[1].2 - 12.0 * 0.78).abs() < 1e-4);
        assert_eq!(normal.small_caps, false);
    }

    #[test]
    fn tab_stops_align_decimal_right_and_leaders() {
        let mut d = Doc::new("T.WPD");
        d.tab_stops = vec![
            TabStop { pos_in: 3.0, kind: TabKind::Decimal, leader: TabLeader::Dots },
            TabStop { pos_in: 5.5, kind: TabKind::Right, leader: TabLeader::None },
        ];
        d.insert_text("Item\t12.50\tOK", Style::default());
        let prev = build_for_test(&d);
        let line = prev.pages[0].text_lines().next().unwrap();
        let segs = line.tab_segments.as_ref().expect("tab segments");
        assert_eq!(segs.len(), 3);
        assert_eq!(segs[1].leader, TabLeader::Dots);
        assert!(segs[1].leader_x1 > segs[1].leader_x0);
        // Right-aligned "OK" ends at 5.5" = 396pt from left margin.
        let ok_w: f32 = segs[2].runs.iter().map(|r| r.width).sum();
        assert!((segs[2].x + ok_w - 396.0).abs() < 0.5, "got {}", segs[2].x + ok_w);
    }

    #[test]
    fn headers_footers_and_roman_page_numbers_render_in_margins() {
        let mut d = Doc::from_markup("HF.WPD", "One\n\\PTwo\n\\PThree\n");
        d.header_a = model::HeaderFooter {
            text: "Odd Hdr {page}/{pages}".into(),
            align: Align::Left,
            pages: model::HeaderFooterPages::Odd,
        };
        d.header_b = model::HeaderFooter {
            text: "Even Hdr".into(),
            align: Align::Right,
            pages: model::HeaderFooterPages::Even,
        };
        d.suppress_header_first = true;
        d.page_numbering = model::PageNumbering {
            position: PageNumPos::TopRight,
            style: model::PageNumStyle::LowerRoman,
            start_num: 1,
            suppress_first: true,
            format: "#".into(),
        };
        let prev = build_for_test(&d);
        assert_eq!(prev.pages.len(), 3);
        assert!(prev.pages[0].margin_texts.is_empty(), "page 1 suppressed");
        assert!(prev.pages[1].margin_texts.iter().any(|m| m.text == "Even Hdr"));
        assert!(prev.pages[1].margin_texts.iter().any(|m| m.text == "ii"));
        assert!(prev.pages[2].margin_texts.iter().any(|m| m.text == "Odd Hdr iii/3"));
    }

    #[test]
    fn footnotes_paginate_and_draw_short_rule() {
        let mut d = Doc::new("FN.WPD");
        for i in 0..46 {
            if i > 0 {
                d.split_paragraph();
            }
            d.insert_text(&format!("Paragraph line {i}"), Style::default());
            if i == 2 {
                d.insert_footnote("First citation note.".into());
            }
            if i == 44 {
                d.insert_footnote("Second note that forces overflow.".into());
            }
        }
        d.footnote_opts.restart_each_page = true;
        let prev = build_for_test(&d);
        assert!(prev.pages.len() >= 2);
        let p0_rule = prev.pages[0].footnote_rule.expect("page 1 footnote rule");
        assert!((p0_rule.2 - p0_rule.1 - 144.0).abs() < 0.5, "short rule is 2 inches");
        assert!(prev.pages[0].footnote_lines.iter().any(|l| l.prefix.as_deref() == Some("1. ")));
        // Page 2 restarts numbering at 1.
        assert!(prev.pages[1].footnote_lines.iter().any(|l| l.prefix.as_deref() == Some("1. ")));
    }

    #[test]
    fn linked_style_updates_preview_size_and_align() {
        let mut d = Doc::from_plain("ST.WPD", "Document Heading\n");
        d.apply_style("Title");
        let p1 = build_for_test(&d);
        let l1 = p1.pages[0].text_lines().next().unwrap();
        assert_eq!(l1.align, Align::Center);
        assert!((l1.max_size - 18.0).abs() < 0.1);

        let mut custom = d.find_style("Title").unwrap().clone();
        custom.size = Some(24);
        custom.align = Some(Align::Right);
        d.upsert_style(Some("Title"), custom);
        let p2 = build_for_test(&d);
        let l2 = p2.pages[0].text_lines().next().unwrap();
        assert_eq!(l2.align, Align::Right);
        assert!((l2.max_size - 24.0).abs() < 0.1);
    }

    #[test]
    fn bringhurst_smart_punctuation_and_upright_italic_brackets() {
        let shaped = typeset_plain_text(
            "\"Hello,\" he said -- don't forget the '90s (1990-2026), 2026-12-30, wait---really...",
        );
        assert_eq!(
            shaped,
            "“Hello,” he said – don’t forget the ’90s (1990–2026), 2026-12-30, wait—really…"
        );

        let d = Doc::from_markup(
            "TYPO.WPD",
            "\\IHello (world) [note]\\i and \\F{Courier}\"straight\" -- ...\\F{}\n",
        );
        let prev = build_for_test(&d);
        let line = prev.pages[0].text_lines().next().unwrap();
        // Brackets inside italic Times Roman become upright roman (§5.3.2).
        let open_paren = line.runs.iter().find(|r| r.text.contains('(')).expect("open paren");
        assert!(!open_paren.style.italic, "expected upright '(' in italic run");
        let close_bracket = line.runs.iter().find(|r| r.text.contains(']')).expect("close bracket");
        assert!(!close_bracket.style.italic, "expected upright ']' in italic run");
        let word = line.runs.iter().find(|r| r.text.contains("world")).expect("italic word");
        assert!(word.style.italic);
        // Courier monospace keeps straight quotes, double hyphen, and triple dots untouched.
        let joined: String = line.runs.iter().map(|r| r.text.as_str()).collect();
        assert!(joined.contains("\"straight\" -- ..."), "monospace altered: {joined:?}");
    }

    #[test]
    fn bringhurst_small_caps_and_all_caps_letterspacing() {
        let sm = Style { small_caps: true, ..Style::default() };
        let sm_parts = expand_typographic_parts("Small", sm, 12.0, 12, theme::DEFAULT_FONT);
        assert!(sm_parts.iter().all(|p| p.tracking > 0.0));
        assert!(sm_parts.get(1).map(|p| p.pre_gap > 0.0).unwrap_or(false));

        let caps_parts = expand_typographic_parts("See DOCPERFECT today.", Style::default(), 12.0, 12, theme::DEFAULT_FONT);
        assert_eq!(caps_parts.len(), 3);
        assert_eq!(caps_parts[0].tracking, 0.0);
        assert_eq!(caps_parts[1].text, "DOCPERFECT");
        assert!((caps_parts[1].tracking - 0.6).abs() < 1e-4, "expected +5% of 12pt = 0.6pt");
        assert_eq!(caps_parts[2].tracking, 0.0);

        let mixed = expand_typographic_parts("Hello World", Style::default(), 12.0, 12, theme::DEFAULT_FONT);
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].tracking, 0.0);

        let mono = Style { font: theme::urw_index("Courier"), ..Style::default() };
        let mono_caps = expand_typographic_parts("DOCPERFECT", mono, 12.0, 12, theme::DEFAULT_FONT);
        assert_eq!(mono_caps.len(), 1);
        assert_eq!(mono_caps[0].tracking, 0.0);
    }

    #[test]
    fn bringhurst_widow_orphan_and_heading_keep_with_next() {
        let mut d = Doc::new("WO.WPD");
        // Fill almost all of page 1, leaving room for ~1-2 lines.
        let cap = page_capacity(&d);
        for i in 0..cap.saturating_sub(2) {
            if i > 0 {
                d.split_paragraph();
            }
            d.insert_text(&format!("Filler line {i}"), Style::default());
        }
        // Add a Heading 1 followed by a body paragraph; heading must move with body to page 2.
        d.split_paragraph();
        d.apply_style("Heading 1");
        d.insert_text("Chapter Two", Style::default());
        d.split_paragraph();
        d.insert_text(
            "Opening body line of the new section. ".repeat(14).trim_end(),
            Style::default(),
        );
        let prev = build_for_test(&d);
        assert!(prev.pages.len() >= 2);
        let p2_first = prev.pages[1]
            .text_lines()
            .next()
            .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect::<String>())
            .unwrap_or_default();
        assert!(
            p2_first.contains("Chapter Two"),
            "heading stranded on page 1; page 2 started with: {p2_first:?}"
        );

        // Now verify multi-line paragraph at bottom does not leave a 1-line orphan or widow.
        let mut d2 = Doc::new("WIDOW.WPD");
        for i in 0..cap.saturating_sub(1) {
            if i > 0 {
                d2.split_paragraph();
            }
            d2.insert_text(&format!("Line {i}"), Style::default());
        }
        d2.split_paragraph();
        let long_para = d2.paras.len() - 1;
        d2.insert_text(
            &"This paragraph wraps across four or five clean lines of ordinary prose. ".repeat(6),
            Style::default(),
        );
        let prev2 = build_for_test(&d2);
        if prev2.pages.len() >= 2 {
            let p1_count = prev2.pages[0].text_lines().filter(|l| l.para == long_para).count();
            let p2_count = prev2.pages[1].text_lines().filter(|l| l.para == long_para).count();
            assert_ne!(p1_count, 1, "orphan line left on page 1");
            assert_ne!(p2_count, 1, "widow line left on page 2");
        }
    }

    #[test]
    fn bringhurst_river_guard_and_grid_dot_leaders() {
        let mut d = Doc::new("RIVER.WPD");
        d.set_align(Align::Full);
        d.insert_text(
            "Hi Supercalifragilisticexpialidocioussupercalifragilisticexpialidocioussupercalifragilistic end.",
            Style::default(),
        );
        let prev = build_for_test(&d);
        let first = prev.pages[0].text_lines().next().unwrap();
        assert!(!first.justify, "pathological river line should not stretch");
    }

    #[test]
    fn outline_labels_render_as_numbered_prefixes_in_preview() {
        let mut d = Doc::from_plain(
            "OUT.ODT",
            "Introduction\nSecond\nDetail\nEnd\n",
        );
        d.paras[0].outline = 1;
        d.paras[1].outline = 1;
        d.paras[2].outline = 2;
        d.paras[3].outline = 3;
        let prev = build_for_test(&d);
        let line_text = |para: usize| -> String {
            prev.pages[0]
                .text_lines()
                .find(|l| l.para == para)
                .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect::<String>())
                .unwrap_or_default()
        };
        assert!(line_text(0).starts_with("1. Introduction"), "{}", line_text(0));
        assert!(line_text(1).starts_with("2. Second"), "{}", line_text(1));
        assert!(line_text(2).starts_with("a. Detail"), "{}", line_text(2));
        assert!(line_text(3).starts_with("i. End"), "{}", line_text(3));
        let l0 = prev.pages[0].text_lines().find(|l| l.para == 0).unwrap();
        let l1 = prev.pages[0].text_lines().find(|l| l.para == 1).unwrap();
        let l2 = prev.pages[0].text_lines().find(|l| l.para == 2).unwrap();
        assert!(l2.indent > l1.indent, "nested outline should indent further");
        assert!(l0.indent >= 0.0);
    }

    #[test]
    fn newspaper_columns_flow_side_by_side_and_honour_column_breaks() {
        let mut d = Doc::new("COL.ODT");
        d.columns = 2;
        d.column_rule = true;
        d.insert_text("First column", Style::default());
        d.cursor = Pos::new(0, d.paras[0].chars.len());
        d.split_paragraph();
        d.paras[1].column_break = true;
        d.cursor = Pos::new(1, 0);
        d.insert_text("Second column", Style::default());
        let prev = build_for_test(&d);
        assert_eq!(prev.columns, 2);
        assert!(prev.column_rule);
        let lines: Vec<_> = prev.pages[0].text_lines().collect();
        assert_eq!(lines.len(), 2);
        assert!((lines[0].x).abs() < 0.01);
        assert!(lines[1].x > 100.0, "column break should move to column 2");
        assert!(lines[0].flow_w < prev.paper_w * 0.6);

        // Without a column break, long content wraps down column 1 then into column 2.
        let mut many = Doc::from_plain("MANY.ODT", "");
        many.paras.clear();
        for i in 0..90 {
            many.paras.push(model::Para {
                chars: format!("Line {i} with a few words")
                    .chars()
                    .map(|c| Ch { c, style: Style::default() })
                    .collect(),
                ..Default::default()
            });
        }
        many.columns = 2;
        let p2 = build_for_test(&many);
        let mut xs: Vec<f32> = p2.pages[0]
            .text_lines()
            .map(|l| l.x)
            .collect();
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        xs.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        assert!(xs.len() >= 2 && xs[0] < 1.0 && xs[1] > 100.0, "columns x: {xs:?}");
    }

    #[test]
    fn indents_use_0_1_inch_cells_and_honour_page_margins() {
        let mut d = Doc::new("IND.ODT");
        d.paras[0].indent = 2;
        d.paras[0].hanging = 3;
        d.insert_text(
            &"2. In a large sauté pan, cook the bacon over medium heat, stirring frequently, until it turns golden brown. ".repeat(5),
            Style::default(),
        );
        let prev = build_for_test(&d);
        let lines: Vec<_> = prev
            .pages
            .iter()
            .flat_map(|p| p.text_lines().filter(|l| l.para == 0))
            .collect();
        assert!(lines.len() >= 2);
        // First line: indent 2 cells = 0.2in = 14.4pt.
        assert!(
            (lines[0].indent - 14.4).abs() < 0.05,
            "first-line indent {} != 14.4",
            lines[0].indent
        );
        // Continuation lines: indent + hanging = 5 cells = 0.5in = 36pt.
        assert!(
            (lines[1].indent - 36.0).abs() < 0.05,
            "hanging indent {} != 36.0",
            lines[1].indent
        );
        for l in &lines {
            assert!(
                l.indent + l.width <= l.flow_w + 0.25,
                "line exceeds right margin: indent {} + width {} > flow {}",
                l.indent,
                l.width,
                l.flow_w
            );
        }
        // Built-in Block Quote (5 cells) sits at 0.5in from the page margin.
        let mut q = Doc::from_plain("QUOTE.ODT", "A quoted passage.");
        q.apply_style("Block Quote");
        let qp = build_for_test(&q);
        let qline = qp.pages[0].text_lines().next().unwrap();
        assert!(
            (qline.indent - 36.0).abs() < 0.05,
            "block quote indent {} != 36.0",
            qline.indent
        );
    }

    #[test]
    fn dingbat_character_keeps_zapf_dingbats_font_in_preview_run() {
        let mut d = Doc::new("DING.ODT");
        d.insert_text(
            "a",
            Style {
                font: Some(theme::ZAPF_DINGBATS),
                ..Style::default()
            },
        );
        let prev = build_for_test(&d);
        let line = prev.pages[0].text_lines().next().unwrap();
        assert_eq!(
            line.runs[0].style.font,
            Some(theme::ZAPF_DINGBATS),
            "dingbat run lost its font"
        );
        assert!(line.runs[0].width > 0.0, "dingbat run measured as zero width");
    }

    #[test]
    fn hyphenation_soft_hyphen_and_nbsp_in_preview() {
        let mut d = Doc::new("HY.ODT");
        d.columns = 3;
        d.hyphenation = true;
        let long_text = "Extraordinary documentation architecture configuration justification typography hyphenation paragraph compatibility implementation.";
        d.insert_text(long_text, Style::default());
        let prev = build_for_test(&d);
        let joined: Vec<String> = prev.pages[0]
            .text_lines()
            .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect::<String>())
            .collect();
        assert!(
            joined.iter().any(|l| l.ends_with('-')),
            "expected at least one hyphenated line in narrow 3-col layout: {joined:?}"
        );

        // Soft hyphen breaks when needed and disappears otherwise.
        let mut ds = Doc::new("SHY.ODT");
        ds.insert_text("super\u{00AD}califragilistic", Style::default());
        let ps = build_for_test(&ds);
        let text: String = ps.pages[0]
            .text_lines()
            .flat_map(|l| l.runs.iter().map(|r| r.text.as_str()))
            .collect();
        assert!(!text.contains('\u{00AD}'), "soft hyphen should be invisible: {text:?}");

        // NBSP stays inside a word in split_justified_runs (never creates a stretchable gap).
        let nb_runs = vec![Run {
            text: "Figure\u{00A0}1 shows it".to_string(),
            style: Style::default(),
            width: 100.0,
        }];
        let parts = split_justified_runs(&nb_runs, |s, _| s.len() as f32 * 5.0);
        assert_eq!(parts.words.len(), 3, "NBSP must keep Figure\\u{{00A0}}1 as one word");
        assert!(parts.words[0][0].text.contains('\u{00A0}'));
    }

    #[test]
    fn section_break_changes_page_dimensions_and_columns_mid_document() {
        let mut d = Doc::from_plain("SEC.ODT", "Page one portrait.\nPage two landscape.\nMid column one.\n");
        d.paras[1].section = Some(model::SectionBreak {
            landscape: Some(true),
            ..Default::default()
        });
        d.paras[2].section = Some(model::SectionBreak {
            columns: Some(2),
            column_rule: Some(true),
            ..Default::default()
        });
        let prev = build_for_test(&d);
        assert_eq!(prev.pages.len(), 2);
        assert!(prev.pages[0].paper_w < prev.pages[0].paper_h, "page 1 should be portrait");
        assert!(prev.pages[1].paper_w > prev.pages[1].paper_h, "page 2 should be landscape");
        assert!(!prev.pages[1].column_rules.is_empty(), "page 2 should record column rule span");
    }

    #[test]
    fn center_page_double_indent_and_block_protect() {
        let mut d = Doc::from_plain("FLOW.ODT", "Centered Title\n");
        d.paras[0].center_page = true;
        let prev = build_for_test(&d);
        let first_y = match &prev.pages[0].items[0] {
            PageItem::Text { y, .. } => *y,
            _ => panic!("expected text line"),
        };
        assert!(first_y > 200.0, "centered page line should shift downward, got y={first_y}");

        let mut di = Doc::from_plain("DI.ODT", &"Word ".repeat(40));
        di.paras[0].indent = 5;
        di.paras[0].right_indent = 5;
        let dip = build_for_test(&di);
        let first_line = dip.pages[0].text_lines().next().unwrap();
        assert!((first_line.indent - 36.0).abs() < 0.1);
        assert!(first_line.flow_w < dip.paper_w - dip.margin_left - dip.margin_right - 30.0);

        let mut bp = Doc::new("BP.ODT");
        for i in 0..42 {
            if i > 0 {
                bp.paras.push(model::Para::default());
            }
            bp.paras[i].chars = format!("Filler line {i}")
                .chars()
                .map(|c| Ch { c, style: Style::default() })
                .collect();
        }
        let p_start = bp.paras.len();
        for i in 0..6 {
            bp.paras.push(model::Para {
                chars: format!("Protected line {i}")
                    .chars()
                    .map(|c| Ch { c, style: Style::default() })
                    .collect(),
                keep_together: true,
                keep_with_next: i < 5,
                ..model::Para::default()
            });
        }
        let bpp = build_for_test(&bp);
        assert!(bpp.pages.len() >= 2);
        let prot_page = bpp.page_for_pos(Pos::new(p_start, 0));
        for i in 0..6 {
            assert_eq!(
                bpp.page_for_pos(Pos::new(p_start + i, 0)),
                prot_page,
                "protected group split across pages at item {i}"
            );
        }
    }

    #[test]
    fn smart_punctuation_preserves_codes_and_respects_toggle() {
        let shaped = typeset_plain_text("INV-2026-001 PO-2026-12 A-123 2020-2026 \"Hi\"...");
        assert!(shaped.contains("INV-2026-001"), "got: {shaped}");
        assert!(shaped.contains("PO-2026-12"), "got: {shaped}");
        assert!(shaped.contains("A-123"), "got: {shaped}");
        assert!(shaped.contains("2020–2026"), "got: {shaped}");
        assert!(shaped.contains("“Hi”…"), "got: {shaped}");

        let raw = typeset_plain_text_opt("2020-2026 \"Hi\" -- ok...", false);
        assert_eq!(raw, "2020-2026 \"Hi\" -- ok...");

        let mut d = Doc::new("NOSMART.ODT");
        d.base_font = crate::theme::urw_index("Times").unwrap_or(0);
        d.smart_punctuation = false;
        d.insert_text("2020-2026 \"Hi\" INV-2026-001", Style::default());
        let prev = build_for_test(&d);
        let text: String = prev.pages[0]
            .text_lines()
            .flat_map(|l| l.runs.iter().map(|r| r.text.as_str()))
            .collect();
        assert_eq!(text, "2020-2026 \"Hi\" INV-2026-001");
    }

    #[test]
    fn table_row_height_scales_for_large_inline_font_and_hrule_lays_out() {
        let mut d = Doc::new("SCALE.ODT");
        assert!(d.insert_horizontal_rule());
        d.insert_table(2, 2, true, true);
        d.table_set_border_style(true, true, true);
        assert!(d.table_toggle_header_shade());
        d.insert_text("Normal", Style::default());
        d.cursor = Pos::cell(d.cursor.p, 1, 0, 0);
        assert!(d.table_toggle_row_shade());
        d.table_cycle_row_rules(3); // Top + Bottom
        d.insert_text(
            "Big",
            Style {
                size: Some(24),
                ..Style::default()
            },
        );
        let prev = build_for_test(&d);
        let base_lh = prev.line_height();
        let has_hr = prev.pages[0]
            .items
            .iter()
            .any(|it| matches!(it, PageItem::HRule { .. }));
        assert!(has_hr, "expected PageItem::HRule");
        let rows: Vec<&TableRowLayout> = prev.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                PageItem::TableRow(tr) => Some(tr),
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows[0].horizontal_only);
        assert_eq!(rows[0].cells[0].shade, Some((234, 232, 224)));
        assert_eq!(rows[1].cells[0].shade, Some((243, 241, 234)));
        assert!(rows[1].cells[0].top_rule && rows[1].cells[0].bottom_rule);
        assert!(
            rows[1].height > base_lh + 16.0,
            "24pt cell row_h {} should exceed base line_h {} + padding",
            rows[1].height,
            base_lh
        );
    }
}