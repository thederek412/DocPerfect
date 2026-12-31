//! The document model: styled characters grouped into paragraphs, a cursor,
//! a block selection, an undo stack and the small plain-text file format.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum PrintColor {
    #[default]
    Default,
    Red,
    Blue,
    Green,
    Navy,
    Burgundy,
    Forest,
    Brown,
    Purple,
    Teal,
    Orange,
    Gray,
}

impl PrintColor {
    pub const ALL: [PrintColor; 12] = [
        PrintColor::Default,
        PrintColor::Red,
        PrintColor::Blue,
        PrintColor::Green,
        PrintColor::Navy,
        PrintColor::Burgundy,
        PrintColor::Forest,
        PrintColor::Brown,
        PrintColor::Purple,
        PrintColor::Teal,
        PrintColor::Orange,
        PrintColor::Gray,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PrintColor::Default => "Default",
            PrintColor::Red => "Red",
            PrintColor::Blue => "Blue",
            PrintColor::Green => "Green",
            PrintColor::Navy => "Navy",
            PrintColor::Burgundy => "Burgundy",
            PrintColor::Forest => "Forest",
            PrintColor::Brown => "Brown",
            PrintColor::Purple => "Purple",
            PrintColor::Teal => "Teal",
            PrintColor::Orange => "Orange",
            PrintColor::Gray => "Gray",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PrintColor::Default => "default",
            PrintColor::Red => "red",
            PrintColor::Blue => "blue",
            PrintColor::Green => "green",
            PrintColor::Navy => "navy",
            PrintColor::Burgundy => "burgundy",
            PrintColor::Forest => "forest",
            PrintColor::Brown => "brown",
            PrintColor::Purple => "purple",
            PrintColor::Teal => "teal",
            PrintColor::Orange => "orange",
            PrintColor::Gray => "gray",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "default" | "none" | "-" => Some(PrintColor::Default),
            "red" => Some(PrintColor::Red),
            "blue" => Some(PrintColor::Blue),
            "green" => Some(PrintColor::Green),
            "navy" => Some(PrintColor::Navy),
            "burgundy" => Some(PrintColor::Burgundy),
            "forest" => Some(PrintColor::Forest),
            "brown" => Some(PrintColor::Brown),
            "purple" => Some(PrintColor::Purple),
            "teal" => Some(PrintColor::Teal),
            "orange" => Some(PrintColor::Orange),
            "gray" | "grey" => Some(PrintColor::Gray),
            _ => None,
        }
    }

    pub fn hex(self) -> &'static str {
        match self {
            PrintColor::Default => "#1f1f26",
            PrintColor::Red => "#b81d24",
            PrintColor::Blue => "#1b4f9c",
            PrintColor::Green => "#1e7a3a",
            PrintColor::Navy => "#182d5e",
            PrintColor::Burgundy => "#7a1c38",
            PrintColor::Forest => "#1d5232",
            PrintColor::Brown => "#6e411e",
            PrintColor::Purple => "#5e2b8c",
            PrintColor::Teal => "#126b73",
            PrintColor::Orange => "#c45a11",
            PrintColor::Gray => "#5a5e66",
        }
    }

    pub fn rgb_u8(self) -> (u8, u8, u8) {
        match self {
            PrintColor::Default => (0x1f, 0x1f, 0x26),
            PrintColor::Red => (0xb8, 0x1d, 0x24),
            PrintColor::Blue => (0x1b, 0x4f, 0x9c),
            PrintColor::Green => (0x1e, 0x7a, 0x3a),
            PrintColor::Navy => (0x18, 0x2d, 0x5e),
            PrintColor::Burgundy => (0x7a, 0x1c, 0x38),
            PrintColor::Forest => (0x1d, 0x52, 0x32),
            PrintColor::Brown => (0x6e, 0x41, 0x1e),
            PrintColor::Purple => (0x5e, 0x2b, 0x8c),
            PrintColor::Teal => (0x12, 0x6b, 0x73),
            PrintColor::Orange => (0xc4, 0x5a, 0x11),
            PrintColor::Gray => (0x5a, 0x5e, 0x66),
        }
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let h = s.trim().trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        // Skip near-black ink colors so standard black text stays Default.
        if r < 40 && g < 40 && b < 45 {
            return Some(PrintColor::Default);
        }
        let mut best = PrintColor::Default;
        let mut best_dist = i32::MAX;
        for c in Self::ALL.into_iter().skip(1) {
            let (cr, cg, cb) = c.rgb_u8();
            let dr = r as i32 - cr as i32;
            let dg = g as i32 - cg as i32;
            let db = b as i32 - cb as i32;
            let d = dr * dr + dg * dg + db * db;
            if d < best_dist {
                best_dist = d;
                best = c;
            }
        }
        Some(best)
    }

    pub fn pdf_rgb(self) -> (f32, f32, f32) {
        if self == PrintColor::Default {
            return (0.12, 0.12, 0.15);
        }
        let (r, g, b) = self.rgb_u8();
        (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }

    pub fn paper_color(self, fallback: eframe::egui::Color32) -> eframe::egui::Color32 {
        if self == PrintColor::Default {
            fallback
        } else {
            let (r, g, b) = self.rgb_u8();
            eframe::egui::Color32::from_rgb(r, g, b)
        }
    }

    pub fn editor_color(self, pal: &crate::theme::Palette) -> eframe::egui::Color32 {
        if self == PrintColor::Default {
            return pal.fg;
        }
        // Check whether the editor background is light (Paper theme) or dark.
        let bg_lum = pal.bg.r() as u32 * 299 + pal.bg.g() as u32 * 587 + pal.bg.b() as u32 * 114;
        if bg_lum > 140_000 {
            return self.paper_color(pal.fg);
        }
        let (r, g, b) = match self {
            PrintColor::Default => unreachable!(),
            PrintColor::Red => (255, 118, 122),
            PrintColor::Blue => (125, 185, 255),
            PrintColor::Green => (118, 230, 148),
            PrintColor::Navy => (150, 175, 255),
            PrintColor::Burgundy => (240, 130, 165),
            PrintColor::Forest => (108, 208, 150),
            PrintColor::Brown => (224, 176, 128),
            PrintColor::Purple => (206, 158, 255),
            PrintColor::Teal => (110, 224, 230),
            PrintColor::Orange => (255, 178, 102),
            PrintColor::Gray => (182, 188, 198),
        };
        eframe::egui::Color32::from_rgb(r, g, b)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Style {
    pub bold: bool,
    pub underline: bool,
    pub double_underline: bool,
    pub italic: bool,
    pub superscript: bool,
    pub subscript: bool,
    pub strikeout: bool,
    pub small_caps: bool,
    pub redline: bool,
    pub color: PrintColor,
    /// Explicit font override index into `theme::URW_FACES`. If `None`,
    /// inherits the document's `base_font`.
    pub font: Option<usize>,
    /// Explicit point size override (e.g. 10, 12, 14, 18, 24). If `None`,
    /// inherits the document's `base_size`.
    pub size: Option<u8>,
}

impl Style {
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StyleAttr {
    FontAndSize,
    Bold,
    Underline,
    DoubleUnderline,
    Italic,
    Superscript,
    Subscript,
    Strikeout,
    SmallCaps,
    Redline,
    Color,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParaCodeKind {
    PageBreak,
    ColBreak,
    Section,
    CenterPage,
    KeepTogether,
    KeepWithNext,
    Outline,
    StyleName,
    Align,
    Indent,
    RightIndent,
    DoubleIndent,
    Hanging,
    HRule,
}

pub fn merge_style(base: Style, ch: Style) -> Style {
    Style {
        bold: base.bold || ch.bold,
        underline: base.underline || ch.underline,
        double_underline: base.double_underline || ch.double_underline,
        italic: base.italic || ch.italic,
        superscript: base.superscript || ch.superscript,
        subscript: base.subscript || ch.subscript,
        strikeout: base.strikeout || ch.strikeout,
        small_caps: base.small_caps || ch.small_caps,
        redline: base.redline || ch.redline,
        color: if ch.color != PrintColor::Default {
            ch.color
        } else {
            base.color
        },
        font: ch.font.or(base.font),
        size: ch.size.or(base.size),
    }
}

// ---------------------------------------------------------------------------
// Footnote & endnote inline anchors (Unicode Private Use Area)
// ---------------------------------------------------------------------------

pub const FOOTNOTE_PUA_BASE: u32 = 0xE000;
pub const FOOTNOTE_PUA_MAX: u32 = 0xEFFF;
pub const ENDNOTE_PUA_BASE: u32 = 0xF000;
pub const ENDNOTE_PUA_MAX: u32 = 0xF3FF;

pub fn footnote_char(id: u32) -> char {
    let clamped = id.clamp(1, FOOTNOTE_PUA_MAX - FOOTNOTE_PUA_BASE);
    char::from_u32(FOOTNOTE_PUA_BASE + clamped).unwrap_or('\u{E001}')
}

pub fn footnote_id_of(c: char) -> Option<u32> {
    let cp = c as u32;
    if cp > FOOTNOTE_PUA_BASE && cp <= FOOTNOTE_PUA_MAX {
        Some(cp - FOOTNOTE_PUA_BASE)
    } else {
        None
    }
}

pub fn endnote_char(id: u32) -> char {
    let clamped = id.clamp(1, ENDNOTE_PUA_MAX - ENDNOTE_PUA_BASE);
    char::from_u32(ENDNOTE_PUA_BASE + clamped).unwrap_or('\u{F001}')
}

pub fn endnote_id_of(c: char) -> Option<u32> {
    let cp = c as u32;
    if cp > ENDNOTE_PUA_BASE && cp <= ENDNOTE_PUA_MAX {
        Some(cp - ENDNOTE_PUA_BASE)
    } else {
        None
    }
}

pub fn is_note_char(c: char) -> bool {
    footnote_id_of(c).is_some() || endnote_id_of(c).is_some()
}

// ---------------------------------------------------------------------------
// Headers, footers & configurable page numbering
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PageNumPos {
    None,
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    #[default]
    BottomCenter,
    BottomRight,
    AlternatingTop,
    AlternatingBottom,
}

impl PageNumPos {
    pub const ALL: [PageNumPos; 9] = [
        PageNumPos::None,
        PageNumPos::TopLeft,
        PageNumPos::TopCenter,
        PageNumPos::TopRight,
        PageNumPos::BottomLeft,
        PageNumPos::BottomCenter,
        PageNumPos::BottomRight,
        PageNumPos::AlternatingTop,
        PageNumPos::AlternatingBottom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PageNumPos::None => "None",
            PageNumPos::TopLeft => "Top Left",
            PageNumPos::TopCenter => "Top Center",
            PageNumPos::TopRight => "Top Right",
            PageNumPos::BottomLeft => "Bottom Left",
            PageNumPos::BottomCenter => "Bottom Center",
            PageNumPos::BottomRight => "Bottom Right",
            PageNumPos::AlternatingTop => "Alternating Top",
            PageNumPos::AlternatingBottom => "Alternating Bottom",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PageNumPos::None => "none",
            PageNumPos::TopLeft => "top_left",
            PageNumPos::TopCenter => "top_center",
            PageNumPos::TopRight => "top_right",
            PageNumPos::BottomLeft => "bottom_left",
            PageNumPos::BottomCenter => "bottom_center",
            PageNumPos::BottomRight => "bottom_right",
            PageNumPos::AlternatingTop => "alt_top",
            PageNumPos::AlternatingBottom => "alt_bottom",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" => Some(PageNumPos::None),
            "top_left" => Some(PageNumPos::TopLeft),
            "top_center" => Some(PageNumPos::TopCenter),
            "top_right" => Some(PageNumPos::TopRight),
            "bottom_left" => Some(PageNumPos::BottomLeft),
            "bottom_center" => Some(PageNumPos::BottomCenter),
            "bottom_right" => Some(PageNumPos::BottomRight),
            "alt_top" => Some(PageNumPos::AlternatingTop),
            "alt_bottom" => Some(PageNumPos::AlternatingBottom),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PageNumStyle {
    #[default]
    Arabic,
    LowerRoman,
    UpperRoman,
    LowerAlpha,
    UpperAlpha,
}

impl PageNumStyle {
    pub const ALL: [PageNumStyle; 5] = [
        PageNumStyle::Arabic,
        PageNumStyle::LowerRoman,
        PageNumStyle::UpperRoman,
        PageNumStyle::LowerAlpha,
        PageNumStyle::UpperAlpha,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PageNumStyle::Arabic => "Arabic (1, 2, 3)",
            PageNumStyle::LowerRoman => "Lower Roman (i, ii, iii)",
            PageNumStyle::UpperRoman => "Upper Roman (I, II, III)",
            PageNumStyle::LowerAlpha => "Lower Alpha (a, b, c)",
            PageNumStyle::UpperAlpha => "Upper Alpha (A, B, C)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            PageNumStyle::Arabic => "Arabic",
            PageNumStyle::LowerRoman => "Lower Roman",
            PageNumStyle::UpperRoman => "Upper Roman",
            PageNumStyle::LowerAlpha => "Lower Alpha",
            PageNumStyle::UpperAlpha => "Upper Alpha",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PageNumStyle::Arabic => "arabic",
            PageNumStyle::LowerRoman => "lower_roman",
            PageNumStyle::UpperRoman => "upper_roman",
            PageNumStyle::LowerAlpha => "lower_alpha",
            PageNumStyle::UpperAlpha => "upper_alpha",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "arabic" => Some(PageNumStyle::Arabic),
            "lower_roman" => Some(PageNumStyle::LowerRoman),
            "upper_roman" => Some(PageNumStyle::UpperRoman),
            "lower_alpha" => Some(PageNumStyle::LowerAlpha),
            "upper_alpha" => Some(PageNumStyle::UpperAlpha),
            _ => None,
        }
    }
}

pub fn format_page_num(n: usize, style: PageNumStyle) -> String {
    let n = n.max(1);
    match style {
        PageNumStyle::Arabic => n.to_string(),
        PageNumStyle::LowerRoman | PageNumStyle::UpperRoman => {
            let mut rem = n.min(3999);
            let table: [(usize, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut out = String::new();
            for (val, sym) in table {
                while rem >= val {
                    out.push_str(sym);
                    rem -= val;
                }
            }
            if style == PageNumStyle::UpperRoman {
                out.to_ascii_uppercase()
            } else {
                out
            }
        }
        PageNumStyle::LowerAlpha | PageNumStyle::UpperAlpha => {
            let mut rem = n;
            let mut chars = Vec::new();
            while rem > 0 {
                rem -= 1;
                let ch = (b'a' + (rem % 26) as u8) as char;
                chars.push(ch);
                rem /= 26;
            }
            chars.reverse();
            let s: String = chars.into_iter().collect();
            if style == PageNumStyle::UpperAlpha {
                s.to_ascii_uppercase()
            } else {
                s
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum HeaderFooterPages {
    #[default]
    Every,
    Odd,
    Even,
}

impl HeaderFooterPages {
    pub const ALL: [HeaderFooterPages; 3] = [
        HeaderFooterPages::Every,
        HeaderFooterPages::Odd,
        HeaderFooterPages::Even,
    ];

    pub fn name(self) -> &'static str {
        match self {
            HeaderFooterPages::Every => "Every",
            HeaderFooterPages::Odd => "Odd",
            HeaderFooterPages::Even => "Even",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            HeaderFooterPages::Every => "every",
            HeaderFooterPages::Odd => "odd",
            HeaderFooterPages::Even => "even",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "every" => Some(HeaderFooterPages::Every),
            "odd" => Some(HeaderFooterPages::Odd),
            "even" => Some(HeaderFooterPages::Even),
            _ => None,
        }
    }

    pub fn matches(self, page_1based: usize) -> bool {
        match self {
            HeaderFooterPages::Every => true,
            HeaderFooterPages::Odd => page_1based % 2 == 1,
            HeaderFooterPages::Even => page_1based % 2 == 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderFooter {
    pub text: String,
    pub align: Align,
    pub pages: HeaderFooterPages,
}

impl Default for HeaderFooter {
    fn default() -> Self {
        Self {
            text: String::new(),
            align: Align::Left,
            pages: HeaderFooterPages::Every,
        }
    }
}

impl HeaderFooter {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }

    pub fn render_text(&self, page_index_0: usize, total_pages: usize, pn: &PageNumbering) -> String {
        let num = format_page_num(pn.start_num as usize + page_index_0, pn.style);
        self.text
            .replace("^B", &num)
            .replace("{page}", &num)
            .replace("{pages}", &total_pages.max(1).to_string())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageNumbering {
    pub position: PageNumPos,
    pub style: PageNumStyle,
    pub start_num: u32,
    pub suppress_first: bool,
    pub format: String,
}

impl Default for PageNumbering {
    fn default() -> Self {
        Self {
            position: PageNumPos::BottomCenter,
            style: PageNumStyle::Arabic,
            start_num: 1,
            suppress_first: false,
            format: "#".to_string(),
        }
    }
}

impl PageNumbering {
    pub fn format_for_page(&self, page_index_0: usize, total_pages: usize) -> String {
        let num = format_page_num(self.start_num as usize + page_index_0, self.style);
        let fmt = if self.format.is_empty() {
            "#"
        } else {
            self.format.as_str()
        };
        fmt.replace('#', &num)
            .replace("^B", &num)
            .replace("{page}", &num)
            .replace("{pages}", &total_pages.max(1).to_string())
    }
}

// ---------------------------------------------------------------------------
// Real tab stops & leaders
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TabKind {
    #[default]
    Left,
    Center,
    Right,
    Decimal,
}

impl TabKind {
    pub const ALL: [TabKind; 4] = [
        TabKind::Left,
        TabKind::Center,
        TabKind::Right,
        TabKind::Decimal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TabKind::Left => "Left",
            TabKind::Center => "Center",
            TabKind::Right => "Right",
            TabKind::Decimal => "Decimal",
        }
    }

    pub fn short_char(self) -> char {
        match self {
            TabKind::Left => 'L',
            TabKind::Center => 'C',
            TabKind::Right => 'R',
            TabKind::Decimal => 'D',
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "L" | "LEFT" => Some(TabKind::Left),
            "C" | "CENTER" => Some(TabKind::Center),
            "R" | "RIGHT" => Some(TabKind::Right),
            "D" | "DECIMAL" => Some(TabKind::Decimal),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TabLeader {
    #[default]
    None,
    Dots,
    Dashes,
    Underline,
}

impl TabLeader {
    pub const ALL: [TabLeader; 4] = [
        TabLeader::None,
        TabLeader::Dots,
        TabLeader::Dashes,
        TabLeader::Underline,
    ];

    pub fn name(self) -> &'static str {
        match self {
            TabLeader::None => "None",
            TabLeader::Dots => "Dots",
            TabLeader::Dashes => "Dashes",
            TabLeader::Underline => "Underline",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            TabLeader::None => "N",
            TabLeader::Dots => ".",
            TabLeader::Dashes => "-",
            TabLeader::Underline => "_",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim() {
            "N" | "n" | "none" | "None" => Some(TabLeader::None),
            "." | "dots" | "Dots" => Some(TabLeader::Dots),
            "-" | "dashes" | "Dashes" => Some(TabLeader::Dashes),
            "_" | "underline" | "Underline" => Some(TabLeader::Underline),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TabStop {
    pub pos_in: f32,
    pub kind: TabKind,
    pub leader: TabLeader,
}

pub fn default_tab_stops() -> Vec<TabStop> {
    (1..=13)
        .map(|i| TabStop {
            pos_in: i as f32 * 0.5,
            kind: TabKind::Left,
            leader: TabLeader::None,
        })
        .collect()
}

pub fn next_tab_stop(stops: &[TabStop], cur_in: f32) -> TabStop {
    for s in stops {
        if s.pos_in > cur_in + 0.02 {
            return *s;
        }
    }
    let next = ((cur_in / 0.5).floor() + 1.0) * 0.5;
    TabStop {
        pos_in: next.max(cur_in + 0.5),
        kind: TabKind::Left,
        leader: TabLeader::None,
    }
}

pub fn tabs_are_default(stops: &[TabStop]) -> bool {
    let defs = default_tab_stops();
    if stops.len() != defs.len() {
        return false;
    }
    stops.iter().zip(defs.iter()).all(|(a, b)| {
        (a.pos_in - b.pos_in).abs() < 0.005 && a.kind == b.kind && a.leader == b.leader
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellTabLayout {
    /// Visual column (0-based from left margin) where each char index in `start..end` is drawn.
    pub char_cols: Vec<usize>,
    /// Total visual column width after the last character.
    pub end_col: usize,
    /// Leader spans to paint in `pal.dim`: `(from_col, to_col, TabLeader)`.
    pub leaders: Vec<(usize, usize, TabLeader)>,
}

pub fn layout_line_cells(
    chars: &[Ch],
    start: usize,
    end: usize,
    indent: usize,
    stops: &[TabStop],
) -> CellTabLayout {
    let end = end.min(chars.len());
    let start = start.min(end);
    let mut char_cols = Vec::with_capacity(end - start);
    let mut leaders = Vec::new();
    let mut cur_col = indent;

    let mut i = start;
    while i < end {
        if chars[i].c != '\t' {
            char_cols.push(cur_col);
            cur_col += 1;
            i += 1;
            continue;
        }
        // Record tab char itself at origin column.
        let tab_origin = cur_col;
        char_cols.push(tab_origin);
        let seg_start_idx = i + 1;
        let mut seg_end_idx = seg_start_idx;
        while seg_end_idx < end && chars[seg_end_idx].c != '\t' {
            seg_end_idx += 1;
        }
        let seg_len = seg_end_idx - seg_start_idx;
        let cur_in = cur_col.saturating_sub(indent) as f32 / 10.0;
        let stop = next_tab_stop(stops, cur_in);
        let stop_col = indent + (stop.pos_in * 10.0).round() as usize;
        let seg_col = match stop.kind {
            TabKind::Left => stop_col.max(tab_origin + 1),
            TabKind::Right => stop_col.saturating_sub(seg_len).max(tab_origin + 1),
            TabKind::Center => stop_col.saturating_sub(seg_len / 2).max(tab_origin + 1),
            TabKind::Decimal => {
                let dot = chars[seg_start_idx..seg_end_idx]
                    .iter()
                    .position(|c| c.c == '.')
                    .unwrap_or(seg_len);
                stop_col.saturating_sub(dot).max(tab_origin + 1)
            }
        };
        if stop.leader != TabLeader::None && seg_col > tab_origin {
            leaders.push((tab_origin, seg_col, stop.leader));
        }
        cur_col = seg_col;
        for _ in seg_start_idx..seg_end_idx {
            char_cols.push(cur_col);
            cur_col += 1;
        }
        i = seg_end_idx;
    }

    CellTabLayout {
        char_cols,
        end_col: cur_col,
        leaders,
    }
}

// ---------------------------------------------------------------------------
// Footnotes
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum FootnoteRule {
    None,
    #[default]
    Short,
    Full,
}

impl FootnoteRule {
    pub const ALL: [FootnoteRule; 3] = [
        FootnoteRule::Short,
        FootnoteRule::Full,
        FootnoteRule::None,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FootnoteRule::Short => "Short (2\")",
            FootnoteRule::Full => "Full Width",
            FootnoteRule::None => "None",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            FootnoteRule::Short => "short",
            FootnoteRule::Full => "full",
            FootnoteRule::None => "none",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "short" => Some(FootnoteRule::Short),
            "full" => Some(FootnoteRule::Full),
            "none" => Some(FootnoteRule::None),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FootnoteOptions {
    pub start_num: u32,
    pub style: PageNumStyle,
    pub restart_each_page: bool,
    pub rule: FootnoteRule,
}

impl Default for FootnoteOptions {
    fn default() -> Self {
        Self {
            start_num: 1,
            style: PageNumStyle::Arabic,
            restart_each_page: false,
            rule: FootnoteRule::Short,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footnote {
    pub id: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndnoteOptions {
    pub start_num: u32,
    pub style: PageNumStyle,
    pub heading: String,
    pub new_page: bool,
}

impl Default for EndnoteOptions {
    fn default() -> Self {
        Self {
            start_num: 1,
            style: PageNumStyle::LowerRoman,
            heading: "Endnotes".to_string(),
            new_page: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Mid-document section layout breaks
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SectionBreak {
    pub paper_size: Option<PaperSize>,
    pub landscape: Option<bool>,
    pub margins: Option<Margins>,
    pub spacing: Option<u8>,
    pub columns: Option<u8>,
    pub column_rule: Option<bool>,
    pub center_page: Option<bool>,
}

impl SectionBreak {
    pub fn is_empty(&self) -> bool {
        self.paper_size.is_none()
            && self.landscape.is_none()
            && self.margins.is_none()
            && self.spacing.is_none()
            && self.columns.is_none()
            && self.column_rule.is_none()
            && self.center_page.is_none()
    }

    pub fn starts_new_page(&self) -> bool {
        self.paper_size.is_some() || self.landscape.is_some() || self.margins.is_some()
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(ps) = self.paper_size {
            parts.push(ps.code().to_string());
        }
        if let Some(land) = self.landscape {
            parts.push(if land { "Landscape" } else { "Portrait" }.to_string());
        }
        if let Some(m) = self.margins {
            parts.push(format!("{:.2}/{:.2}/{:.2}/{:.2}\"", m.top, m.bottom, m.left, m.right));
        }
        if let Some(sp) = self.spacing {
            parts.push(format!("{}%", sp));
        }
        if let Some(c) = self.columns {
            parts.push(format!("{}col", c));
        }
        if let Some(r) = self.column_rule {
            parts.push(if r { "Rule" } else { "NoRule" }.to_string());
        }
        if let Some(cp) = self.center_page {
            parts.push(if cp { "CenterPg" } else { "TopPg" }.to_string());
        }
        if parts.is_empty() {
            "Inherit".to_string()
        } else {
            parts.join(" ")
        }
    }
}

// ---------------------------------------------------------------------------
// Named paragraph styles
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocStyle {
    pub name: String,
    pub font: Option<usize>,
    pub size: Option<u8>,
    pub bold: bool,
    pub underline: bool,
    pub double_underline: bool,
    pub italic: bool,
    pub small_caps: bool,
    pub strikeout: bool,
    pub redline: bool,
    pub color: PrintColor,
    pub align: Option<Align>,
    pub indent: Option<u16>,
    pub space_after: Option<u8>,
    pub page_break_before: bool,
}

impl DocStyle {
    pub fn defaults() -> Vec<DocStyle> {
        vec![
            DocStyle {
                name: "Title".to_string(),
                font: None,
                size: Some(18),
                bold: true,
                underline: false,
                double_underline: false,
                italic: false,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Center),
                indent: None,
                space_after: Some(4),
                page_break_before: false,
            },
            DocStyle {
                name: "Heading 1".to_string(),
                font: None,
                size: Some(16),
                bold: true,
                underline: false,
                double_underline: false,
                italic: false,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: None,
                space_after: Some(2),
                page_break_before: false,
            },
            DocStyle {
                name: "Heading 2".to_string(),
                font: None,
                size: Some(14),
                bold: true,
                underline: false,
                double_underline: false,
                italic: false,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: None,
                space_after: Some(2),
                page_break_before: false,
            },
            DocStyle {
                name: "Heading 3".to_string(),
                font: None,
                size: Some(12),
                bold: true,
                underline: false,
                double_underline: false,
                italic: true,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: None,
                space_after: Some(1),
                page_break_before: false,
            },
            DocStyle {
                name: "Body Text".to_string(),
                font: None,
                size: None,
                bold: false,
                underline: false,
                double_underline: false,
                italic: false,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: None,
                space_after: Some(2),
                page_break_before: false,
            },
            DocStyle {
                name: "Block Quote".to_string(),
                font: None,
                size: None,
                bold: false,
                underline: false,
                double_underline: false,
                italic: true,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: Some(5),
                space_after: Some(2),
                page_break_before: false,
            },
            DocStyle {
                name: "Code".to_string(),
                font: crate::theme::urw_index("Courier"),
                size: Some(10),
                bold: false,
                underline: false,
                double_underline: false,
                italic: false,
                small_caps: false,
                strikeout: false,
                redline: false,
                color: PrintColor::Default,
                align: Some(Align::Left),
                indent: Some(4),
                space_after: Some(2),
                page_break_before: false,
            },
        ]
    }

    pub fn to_style(&self) -> Style {
        Style {
            bold: self.bold,
            underline: self.underline,
            double_underline: self.double_underline,
            italic: self.italic,
            superscript: false,
            subscript: false,
            strikeout: self.strikeout,
            small_caps: self.small_caps,
            redline: self.redline,
            color: self.color,
            font: self.font,
            size: self.size,
        }
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(f) = self.font {
            parts.push(crate::theme::URW_FACES[f.min(crate::theme::URW_FACES.len() - 1)].wp_name.to_string());
        }
        if let Some(s) = self.size {
            parts.push(format!("{s}pt"));
        }
        if self.bold {
            parts.push("Bold".into());
        }
        if self.italic {
            parts.push("Italic".into());
        }
        if self.underline {
            parts.push("Underline".into());
        }
        if self.double_underline {
            parts.push("DblUnd".into());
        }
        if self.small_caps {
            parts.push("SmCap".into());
        }
        if self.strikeout {
            parts.push("Strike".into());
        }
        if self.redline {
            parts.push("Redline".into());
        }
        if self.color != PrintColor::Default {
            parts.push(self.color.name().into());
        }
        if let Some(a) = self.align {
            match a {
                Align::Center => parts.push("Center".into()),
                Align::Right => parts.push("Right".into()),
                Align::Full => parts.push("Justify".into()),
                Align::Left => {}
            }
        }
        if let Some(ind) = self.indent {
            if ind > 0 {
                parts.push(format!("Ind {ind}"));
            }
        }
        if self.page_break_before {
            parts.push("PageBreak".into());
        }
        if parts.is_empty() {
            "Normal".to_string()
        } else {
            parts.join(", ")
        }
    }
}

fn escape_header_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn unescape_header_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn align_code(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Full => "full",
    }
}

fn align_from_code(s: &str) -> Option<Align> {
    match s.trim().to_ascii_lowercase().as_str() {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        "full" => Some(Align::Full),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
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
    pub shade: bool,
    pub top_rule: bool,
    pub bottom_rule: bool,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            chars: Vec::new(),
            align: Align::Left,
            shade: false,
            top_rule: false,
            bottom_rule: false,
        }
    }
}

impl TableCell {
    #[cfg(test)]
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
    pub horizontal_only: bool,
    pub header_shade: bool,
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
            horizontal_only: false,
            header_shade: false,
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
    /// Extra right-side indentation in 0.1in character cells.
    pub right_indent: u16,
    /// Extra hanging indentation for wrapped continuation lines, in 0.1in
    /// character cells (matching the .odt margin/text-indent conversion).
    pub hanging: u16,
    /// Extra vertical space after this paragraph in quarter-lines for Print
    /// Preview / PDF (`2` = half-line).
    pub space_after: u8,
    pub style_name: Option<String>,
    pub table: Option<Table>,
    /// Auto-numbered outline level (0 = none, 1..=3).
    pub outline: u8,
    /// Start the next newspaper column before this paragraph.
    pub column_break: bool,
    /// Generated Table of Contents role (0 = normal, 1 = title, 2..=4 = entry level 1..=3).
    pub toc: u8,
    /// Keep all lines of this paragraph together on one page.
    pub keep_together: bool,
    /// Keep this paragraph together with the next paragraph on one page.
    pub keep_with_next: bool,
    /// Center the printed page containing this paragraph vertically.
    pub center_page: bool,
    /// Optional mid-document section layout override starting at this paragraph.
    pub section: Option<SectionBreak>,
    /// Paragraph renders as a horizontal rule across the printable text width.
    pub hrule: bool,
}

impl Default for Para {
    fn default() -> Self {
        Self {
            chars: Vec::new(),
            align: Align::Left,
            page_break: false,
            indent: 0,
            right_indent: 0,
            hanging: 0,
            space_after: 0,
            style_name: None,
            table: None,
            outline: 0,
            column_break: false,
            toc: 0,
            keep_together: false,
            keep_with_next: false,
            center_page: false,
            section: None,
            hrule: false,
        }
    }
}

pub const HRULE_TEXT: &str = "────────────────────────────────────────";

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
                    out.extend(cell.chars.iter().filter(|c| !is_note_char(c.c)).map(|c| c.c));
                }
            }
            out
        } else if self.hrule && self.chars.is_empty() {
            HRULE_TEXT.to_string()
        } else {
            self.chars
                .iter()
                .filter(|c| !is_note_char(c.c))
                .map(|c| c.c)
                .collect()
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
pub fn wrap_ranges_hanging(
    chars: &[Ch],
    indent: u16,
    hanging: u16,
    cols: usize,
) -> Vec<(usize, usize)> {
    let cols = cols.max(12);
    let indent = indent as usize;
    let hanging = hanging as usize;
    let avail_first = cols.saturating_sub(indent + 1).max(12);
    if hanging == 0 {
        return wrap_chars_at(chars, avail_first);
    }
    if chars.is_empty() {
        return vec![(0, 0)];
    }
    let avail_cont = cols.saturating_sub(indent + hanging + 1).max(12);
    let len = chars.len();
    let mut out = Vec::new();
    let mut start = 0;
    while start < len {
        let avail = if out.is_empty() {
            avail_first
        } else {
            avail_cont
        };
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

pub fn wrap_ranges_with_tabs(
    chars: &[Ch],
    indent: u16,
    hanging: u16,
    cols: usize,
    stops: &[TabStop],
) -> Vec<(usize, usize)> {
    if !chars.iter().any(|c| c.c == '\t') {
        return wrap_ranges_hanging(chars, indent, hanging, cols);
    }
    let cols = cols.max(12);
    let indent = indent as usize;
    let hanging = hanging as usize;
    let avail_first = cols.saturating_sub(1).max(12);
    let avail_cont = cols.saturating_sub(1).max(12);
    let len = chars.len();
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < len {
        let line_ind = if out.is_empty() { indent } else { indent + hanging };
        let avail = if out.is_empty() { avail_first } else { avail_cont };
        let mut cur_col = line_ind;
        let mut last_break = None;
        let mut end = start;
        while end < len {
            if chars[end].c == '\t' {
                let cur_in = cur_col.saturating_sub(line_ind) as f32 / 10.0;
                let stop = next_tab_stop(stops, cur_in);
                let stop_col = line_ind + (stop.pos_in * 10.0).round() as usize;
                let next_col = stop_col.max(cur_col + 1);
                if next_col > avail && end > start {
                    break;
                }
                if end > start {
                    last_break = Some(end);
                }
                cur_col = next_col;
                end += 1;
            } else {
                if chars[end].c == ' ' {
                    last_break = Some(end);
                }
                if cur_col + 1 > avail && end > start {
                    if let Some(bk) = last_break {
                        if bk > start {
                            end = bk;
                        }
                    }
                    break;
                }
                cur_col += 1;
                end += 1;
            }
        }
        if end <= start {
            end = (start + 1).min(len);
        }
        out.push((start, end));
        if end >= len {
            break;
        }
        start = if chars[end].c == ' ' { end + 1 } else { end };
    }
    if out.is_empty() {
        out.push((0, 0));
    }
    out
}

#[cfg(test)]
pub fn wrap_ranges(chars: &[Ch], indent: u16, cols: usize) -> Vec<(usize, usize)> {
    wrap_ranges_hanging(chars, indent, 0, cols)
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

/// Default page margin in inches.  Three quarters of an inch matches the
/// common report/resume margin and Word's "Moderate" horizontal margin: less
/// wasteful than the formal one-inch default, while still leaving room for
/// headers, footers, and printer non-printable edges (unlike a 0.5" narrow
/// margin).
pub const DEFAULT_MARGIN_IN: f32 = 0.75;

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: DEFAULT_MARGIN_IN,
            bottom: DEFAULT_MARGIN_IN,
            left: DEFAULT_MARGIN_IN,
            right: DEFAULT_MARGIN_IN,
        }
    }
}

struct Snap {
    paras: Vec<Para>,
    cursor: Pos,
    footnotes: Vec<Footnote>,
    next_footnote_id: u32,
    endnotes: Vec<Footnote>,
    next_endnote_id: u32,
    tab_stops: Vec<TabStop>,
    columns: u8,
    column_rule: bool,
    hyphenation: bool,
    styles: Vec<DocStyle>,
    header_a: HeaderFooter,
    header_b: HeaderFooter,
    footer_a: HeaderFooter,
    footer_b: HeaderFooter,
    suppress_header_first: bool,
    suppress_footer_first: bool,
    page_numbering: PageNumbering,
    footnote_opts: FootnoteOptions,
    endnote_opts: EndnoteOptions,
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
    pub header_a: HeaderFooter,
    pub header_b: HeaderFooter,
    pub footer_a: HeaderFooter,
    pub footer_b: HeaderFooter,
    pub suppress_header_first: bool,
    pub suppress_footer_first: bool,
    pub page_numbering: PageNumbering,
    pub tab_stops: Vec<TabStop>,
    /// Newspaper column count (1..=4) for Print Preview and PDF export.
    pub columns: u8,
    /// Draw vertical rules between newspaper columns.
    pub column_rule: bool,
    /// Enable automatic English hyphenation in Print Preview and PDF export.
    pub hyphenation: bool,
    /// Enable non-destructive typographic smart punctuation (curly quotes, dashes, ellipses).
    pub smart_punctuation: bool,
    pub footnotes: Vec<Footnote>,
    pub next_footnote_id: u32,
    pub footnote_opts: FootnoteOptions,
    pub endnotes: Vec<Footnote>,
    pub next_endnote_id: u32,
    pub endnote_opts: EndnoteOptions,
    pub styles: Vec<DocStyle>,
    pub load_warnings: Vec<String>,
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
            header_a: HeaderFooter::default(),
            header_b: HeaderFooter::default(),
            footer_a: HeaderFooter::default(),
            footer_b: HeaderFooter::default(),
            suppress_header_first: false,
            suppress_footer_first: false,
            page_numbering: PageNumbering::default(),
            tab_stops: default_tab_stops(),
            columns: 1,
            column_rule: false,
            hyphenation: false,
            smart_punctuation: true,
            footnotes: Vec::new(),
            next_footnote_id: 1,
            footnote_opts: FootnoteOptions::default(),
            endnotes: Vec::new(),
            next_endnote_id: 1,
            endnote_opts: EndnoteOptions::default(),
            styles: DocStyle::defaults(),
            load_warnings: Vec::new(),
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
    /// gives 84 columns between the standard 0.75-inch margins.
    pub fn page_columns(&self) -> usize {
        let (w, _) = self.page_dimensions();
        let usable = (w - (self.margins.left + self.margins.right) * 72.0).max(72.0);
        let cell = (self.base_size as f32 * 0.5).max(3.0);
        ((usable / cell).floor() as usize).clamp(24, 120)
    }

    pub fn welcome() -> Self {
        Self::from_markup("WELCOME.ODT", WELCOME_TEXT)
    }

    pub fn from_plain(name: &str, text: &str) -> Self {
        let mut d = Self::new(name);
        d.paras.clear();
        let body = text.strip_suffix('\n').unwrap_or(text);
        if body.is_empty() {
            d.paras.push(Para::default());
        } else {
            for line in body.split('\n') {
                let line = line.trim_end_matches('\r');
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
        let mut saw_custom_style = false;
        let mut parsed_styles: Vec<DocStyle> = Vec::new();
        loop {
            let (raw_line, tail) = match text.split_once('\n') {
                Some((l, t)) => (l.trim_end_matches('\r'), t),
                None => (text.trim_end_matches('\r'), ""),
            };
            if let Some(name) = raw_line.strip_prefix("\\#FONT ") {
                if let Some(index) = crate::theme::urw_index(name) {
                    d.base_font = index;
                }
                text = tail;
            } else if let Some(sz) = raw_line.strip_prefix("\\#SIZE ") {
                if let Ok(s) = sz.trim().parse::<u8>() {
                    d.base_size = s;
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#PAGE ") {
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
                        top: parse_m(2, DEFAULT_MARGIN_IN),
                        bottom: parse_m(3, DEFAULT_MARGIN_IN),
                        left: parse_m(4, DEFAULT_MARGIN_IN),
                        right: parse_m(5, DEFAULT_MARGIN_IN),
                    };
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#PGNUM ") {
                let (meta, fmt) = match spec.split_once(" fmt=") {
                    Some((m, f)) => (m, Some(f)),
                    None => (spec, None),
                };
                for tok in meta.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("pos=") {
                        if let Some(p) = PageNumPos::from_code(v) {
                            d.page_numbering.position = p;
                        }
                    } else if let Some(v) = tok.strip_prefix("style=") {
                        if let Some(s) = PageNumStyle::from_code(v) {
                            d.page_numbering.style = s;
                        }
                    } else if let Some(v) = tok.strip_prefix("start=") {
                        if let Ok(n) = v.parse::<u32>() {
                            d.page_numbering.start_num = n.clamp(1, 9999);
                        }
                    } else if let Some(v) = tok.strip_prefix("suppress_first=") {
                        d.page_numbering.suppress_first = v == "1";
                    }
                }
                if let Some(f) = fmt {
                    d.page_numbering.format = unescape_header_text(f);
                }
                text = tail;
            } else if let Some(spec) = raw_line
                .strip_prefix("\\#HDR ")
                .or_else(|| raw_line.strip_prefix("\\#FTR "))
            {
                let is_hdr = raw_line.starts_with("\\#HDR ");
                let (meta, body_text) = match spec.split_once(" text=") {
                    Some((m, t)) => (m, unescape_header_text(t)),
                    None => (spec, String::new()),
                };
                let mut slot = 'A';
                let mut pages = HeaderFooterPages::Every;
                let mut align = Align::Left;
                let mut suppress = false;
                for tok in meta.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("slot=") {
                        if v.eq_ignore_ascii_case("B") {
                            slot = 'B';
                        }
                    } else if let Some(v) = tok.strip_prefix("pages=") {
                        if let Some(p) = HeaderFooterPages::from_code(v) {
                            pages = p;
                        }
                    } else if let Some(v) = tok.strip_prefix("align=") {
                        if let Some(a) = align_from_code(v) {
                            align = a;
                        }
                    } else if let Some(v) = tok.strip_prefix("suppress=") {
                        suppress = v == "1";
                    }
                }
                let hf = HeaderFooter {
                    text: body_text,
                    align,
                    pages,
                };
                if is_hdr {
                    if slot == 'B' {
                        d.header_b = hf;
                    } else {
                        d.header_a = hf;
                    }
                    if suppress {
                        d.suppress_header_first = true;
                    }
                } else {
                    if slot == 'B' {
                        d.footer_b = hf;
                    } else {
                        d.footer_a = hf;
                    }
                    if suppress {
                        d.suppress_footer_first = true;
                    }
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#COLUMNS ") {
                for tok in spec.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("rule=") {
                        d.column_rule = v == "1";
                    } else if let Ok(n) = tok.parse::<u8>() {
                        d.columns = n.clamp(1, 4);
                    }
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#HYPHEN ") {
                d.hyphenation = spec.trim() != "0";
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#ENOPT ") {
                let (meta, heading) = match spec.split_once(" heading=") {
                    Some((m, h)) => (m, Some(h)),
                    None => (spec, None),
                };
                for tok in meta.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("start=") {
                        if let Ok(n) = v.parse::<u32>() {
                            d.endnote_opts.start_num = n.clamp(1, 9999);
                        }
                    } else if let Some(v) = tok.strip_prefix("style=") {
                        if let Some(st) = PageNumStyle::from_code(v) {
                            d.endnote_opts.style = st;
                        }
                    } else if let Some(v) = tok.strip_prefix("new_page=") {
                        d.endnote_opts.new_page = v == "1";
                    }
                }
                if let Some(h) = heading {
                    d.endnote_opts.heading = unescape_header_text(h);
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#EN ") {
                let (meta, body_text) = match spec.split_once(" text=") {
                    Some((m, t)) => (m, unescape_header_text(t)),
                    None => (spec, String::new()),
                };
                let mut id = 0u32;
                for tok in meta.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("id=") {
                        id = v.parse::<u32>().unwrap_or(0);
                    }
                }
                if id > 0 && id < (ENDNOTE_PUA_MAX - ENDNOTE_PUA_BASE) {
                    if let Some(existing) = d.endnotes.iter_mut().find(|f| f.id == id) {
                        existing.text = body_text;
                    } else {
                        d.endnotes.push(Footnote {
                            id,
                            text: body_text,
                        });
                    }
                    if id >= d.next_endnote_id {
                        d.next_endnote_id = id + 1;
                    }
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#TABS ") {
                let s = spec.trim();
                if s.eq_ignore_ascii_case("none") {
                    d.tab_stops.clear();
                } else {
                    let mut stops = Vec::new();
                    for tok in s.split_whitespace() {
                        let mut parts = tok.split(':');
                        let Some(pos_s) = parts.next() else { continue };
                        let Ok(pos_in) = pos_s.parse::<f32>() else { continue };
                        let kind = parts
                            .next()
                            .and_then(TabKind::from_code)
                            .unwrap_or(TabKind::Left);
                        let leader = parts
                            .next()
                            .and_then(TabLeader::from_code)
                            .unwrap_or(TabLeader::None);
                        stops.push(TabStop {
                            pos_in: pos_in.clamp(0.1, 14.0),
                            kind,
                            leader,
                        });
                    }
                    stops.sort_by(|a, b| {
                        a.pos_in
                            .partial_cmp(&b.pos_in)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    d.tab_stops = stops;
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#FNOPT ") {
                for tok in spec.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("start=") {
                        if let Ok(n) = v.parse::<u32>() {
                            d.footnote_opts.start_num = n.clamp(1, 9999);
                        }
                    } else if let Some(v) = tok.strip_prefix("style=") {
                        if let Some(st) = PageNumStyle::from_code(v) {
                            d.footnote_opts.style = st;
                        }
                    } else if let Some(v) = tok.strip_prefix("restart=") {
                        d.footnote_opts.restart_each_page = v == "1";
                    } else if let Some(v) = tok.strip_prefix("rule=") {
                        if let Some(r) = FootnoteRule::from_code(v) {
                            d.footnote_opts.rule = r;
                        }
                    }
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#FN ") {
                let (meta, body_text) = match spec.split_once(" text=") {
                    Some((m, t)) => (m, unescape_header_text(t)),
                    None => (spec, String::new()),
                };
                let mut id = 0u32;
                for tok in meta.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("id=") {
                        id = v.parse::<u32>().unwrap_or(0);
                    }
                }
                if id > 0 && id < (FOOTNOTE_PUA_MAX - FOOTNOTE_PUA_BASE) {
                    if let Some(existing) = d.footnotes.iter_mut().find(|f| f.id == id) {
                        existing.text = body_text;
                    } else {
                        d.footnotes.push(Footnote {
                            id,
                            text: body_text,
                        });
                    }
                    if id >= d.next_footnote_id {
                        d.next_footnote_id = id + 1;
                    }
                }
                text = tail;
            } else if let Some(spec) = raw_line.strip_prefix("\\#STYLE ") {
                let (meta, name_raw) = match spec.split_once(" name=") {
                    Some((m, n)) => (m, unescape_header_text(n)),
                    None => (spec, String::new()),
                };
                let name = name_raw.trim().to_string();
                if !name.is_empty() {
                    saw_custom_style = true;
                    let mut st = DocStyle {
                        name,
                        font: None,
                        size: None,
                        bold: false,
                        underline: false,
                        double_underline: false,
                        italic: false,
                        small_caps: false,
                        strikeout: false,
                        redline: false,
                        color: PrintColor::Default,
                        align: None,
                        indent: None,
                        space_after: None,
                        page_break_before: false,
                    };
                    for tok in meta.split_whitespace() {
                        if let Some(v) = tok.strip_prefix("font=") {
                            if v != "-" {
                                st.font = crate::theme::urw_index(v);
                            }
                        } else if let Some(v) = tok.strip_prefix("size=") {
                            if v != "-" {
                                st.size = v.parse::<u8>().ok().map(|n| n.clamp(4, 96));
                            }
                        } else if let Some(v) = tok.strip_prefix("bold=") {
                            st.bold = v == "1";
                        } else if let Some(v) = tok.strip_prefix("und=") {
                            st.underline = v == "1";
                        } else if let Some(v) = tok.strip_prefix("dund=") {
                            st.double_underline = v == "1";
                        } else if let Some(v) = tok.strip_prefix("ital=") {
                            st.italic = v == "1";
                        } else if let Some(v) = tok.strip_prefix("smcap=") {
                            st.small_caps = v == "1";
                        } else if let Some(v) = tok.strip_prefix("strike=") {
                            st.strikeout = v == "1";
                        } else if let Some(v) = tok.strip_prefix("redln=") {
                            st.redline = v == "1";
                        } else if let Some(v) = tok.strip_prefix("color=") {
                            if let Some(c) = PrintColor::from_code(v) {
                                st.color = c;
                            }
                        } else if let Some(v) = tok.strip_prefix("align=") {
                            if v != "-" {
                                st.align = align_from_code(v);
                            }
                        } else if let Some(v) = tok.strip_prefix("indent=") {
                            if v != "-" {
                                st.indent = v.parse::<u16>().ok();
                            }
                        } else if let Some(v) = tok.strip_prefix("space=") {
                            if v != "-" {
                                st.space_after = v.parse::<u8>().ok();
                            }
                        } else if let Some(v) = tok.strip_prefix("pagebreak=") {
                            st.page_break_before = v == "1";
                        }
                    }
                    parsed_styles.push(st);
                }
                text = tail;
            } else {
                break;
            }
        }
        if saw_custom_style {
            d.styles = parsed_styles;
        }
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines: Vec<&str> = body.split('\n').collect();
        let mut idx = 0usize;
        let mut pending_section: Option<SectionBreak> = None;
        let mut pending_hrule = false;
        while idx < lines.len() {
            let line = lines[idx].trim_end_matches('\r');
            if line == "\\#HRULE" {
                pending_hrule = true;
                idx += 1;
                continue;
            }
            if let Some(spec) = line.strip_prefix("\\#SECTION ") {
                let mut sec = SectionBreak::default();
                for tok in spec.split_whitespace() {
                    if let Some(v) = tok.strip_prefix("paper=") {
                        sec.paper_size = PaperSize::from_code(v);
                    } else if let Some(v) = tok.strip_prefix("orient=") {
                        sec.landscape = Some(v.eq_ignore_ascii_case("landscape"));
                    } else if let Some(v) = tok.strip_prefix("margins=") {
                        let nums: Vec<f32> = v
                            .split(',')
                            .filter_map(|n| n.parse::<f32>().ok())
                            .map(|m| m.clamp(0.25, 3.0))
                            .collect();
                        if nums.len() == 4 {
                            sec.margins = Some(Margins {
                                top: nums[0],
                                bottom: nums[1],
                                left: nums[2],
                                right: nums[3],
                            });
                        }
                    } else if let Some(v) = tok.strip_prefix("spacing=") {
                        sec.spacing = v.parse::<u8>().ok().map(|s| s.clamp(100, 200));
                    } else if let Some(v) = tok.strip_prefix("cols=") {
                        sec.columns = v.parse::<u8>().ok().map(|c| c.clamp(1, 4));
                    } else if let Some(v) = tok.strip_prefix("rule=") {
                        sec.column_rule = Some(v == "1");
                    } else if let Some(v) = tok.strip_prefix("center_page=") {
                        sec.center_page = Some(v == "1");
                    }
                }
                if !sec.is_empty() {
                    pending_section = Some(sec);
                }
                idx += 1;
                continue;
            }
            if let Some(spec) = line.strip_prefix("\\#TABLE ") {
                let mut cols = 2usize;
                let mut col_widths: Vec<u16> = Vec::new();
                let mut borders = true;
                let mut header_rule = true;
                let mut horizontal_only = false;
                let mut header_shade = false;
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
                    } else if let Some(v) = tok.strip_prefix("honly=") {
                        horizontal_only = v == "1";
                    } else if let Some(v) = tok.strip_prefix("hshade=") {
                        header_shade = v == "1";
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
                            let parsed = parse_styled_line(cl, true);
                            row_cells.push(TableCell {
                                chars: parsed.chars,
                                align: parsed.align,
                                shade: parsed.cell_shade,
                                top_rule: parsed.cell_top_rule,
                                bottom_rule: parsed.cell_bottom_rule,
                            });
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
                    table: Some(Table {
                        cols,
                        col_widths,
                        rows,
                        borders,
                        header_rule,
                        horizontal_only,
                        header_shade,
                    }),
                    section: pending_section.take(),
                    ..Default::default()
                });
                continue;
            }

            let parsed = parse_styled_line(line, false);
            d.paras.push(Para {
                chars: parsed.chars,
                align: parsed.align,
                page_break: parsed.page_break,
                indent: parsed.indent,
                right_indent: parsed.right_indent,
                hanging: parsed.hanging,
                space_after: parsed.space_after,
                style_name: parsed.style_name,
                table: None,
                outline: parsed.outline,
                column_break: parsed.column_break,
                toc: parsed.toc,
                keep_together: parsed.keep_together,
                keep_with_next: parsed.keep_with_next,
                center_page: parsed.center_page,
                section: pending_section.take(),
                hrule: parsed.hrule || std::mem::take(&mut pending_hrule),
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
        if self.page_numbering != PageNumbering::default() {
            let pn = &self.page_numbering;
            out.push_str(&format!(
                "\\#PGNUM pos={} style={} start={} suppress_first={} fmt={}\n",
                pn.position.code(),
                pn.style.code(),
                pn.start_num,
                if pn.suppress_first { 1 } else { 0 },
                escape_header_text(&pn.format),
            ));
        }
        for (slot, hf, sup) in [
            ('A', &self.header_a, self.suppress_header_first),
            ('B', &self.header_b, self.suppress_header_first),
        ] {
            if !hf.is_empty() || (slot == 'A' && sup) {
                out.push_str(&format!(
                    "\\#HDR slot={} pages={} align={} suppress={} text={}\n",
                    slot,
                    hf.pages.code(),
                    align_code(hf.align),
                    if sup { 1 } else { 0 },
                    escape_header_text(&hf.text),
                ));
            }
        }
        for (slot, hf, sup) in [
            ('A', &self.footer_a, self.suppress_footer_first),
            ('B', &self.footer_b, self.suppress_footer_first),
        ] {
            if !hf.is_empty() || (slot == 'A' && sup) {
                out.push_str(&format!(
                    "\\#FTR slot={} pages={} align={} suppress={} text={}\n",
                    slot,
                    hf.pages.code(),
                    align_code(hf.align),
                    if sup { 1 } else { 0 },
                    escape_header_text(&hf.text),
                ));
            }
        }
        if !tabs_are_default(&self.tab_stops) {
            if self.tab_stops.is_empty() {
                out.push_str("\\#TABS none\n");
            } else {
                let list = self
                    .tab_stops
                    .iter()
                    .map(|t| format!("{:.2}:{}:{}", t.pos_in, t.kind.short_char(), t.leader.code()))
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push_str(&format!("\\#TABS {}\n", list));
            }
        }
        if self.columns != 1 || self.column_rule {
            out.push_str(&format!(
                "\\#COLUMNS {} rule={}\n",
                self.columns,
                if self.column_rule { 1 } else { 0 }
            ));
        }
        if self.hyphenation {
            out.push_str("\\#HYPHEN 1\n");
        }
        let any_styled_para = self.paras.iter().any(|p| p.style_name.is_some());
        if self.styles != DocStyle::defaults() || any_styled_para {
            for st in &self.styles {
                let font_s = st
                    .font
                    .map(|f| crate::theme::urw_name(f).to_string())
                    .unwrap_or_else(|| "-".to_string());
                let size_s = st
                    .size
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let align_s = st.align.map(align_code).unwrap_or("-");
                let ind_s = st
                    .indent
                    .map(|i| i.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let sp_s = st
                    .space_after
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".to_string());
                let dund_part = if st.double_underline { " dund=1" } else { "" };
                let redln_part = if st.redline { " redln=1" } else { "" };
                let color_part = if st.color != PrintColor::Default {
                    format!(" color={}", st.color.code())
                } else {
                    String::new()
                };
                out.push_str(&format!(
                    "\\#STYLE font={} size={} bold={} und={} ital={} smcap={} strike={}{}{}{} align={} indent={} space={} pagebreak={} name={}\n",
                    font_s,
                    size_s,
                    if st.bold { 1 } else { 0 },
                    if st.underline { 1 } else { 0 },
                    if st.italic { 1 } else { 0 },
                    if st.small_caps { 1 } else { 0 },
                    if st.strikeout { 1 } else { 0 },
                    dund_part,
                    redln_part,
                    color_part,
                    align_s,
                    ind_s,
                    sp_s,
                    if st.page_break_before { 1 } else { 0 },
                    escape_header_text(&st.name),
                ));
            }
        }
        if self.footnote_opts != FootnoteOptions::default() {
            let fo = &self.footnote_opts;
            out.push_str(&format!(
                "\\#FNOPT start={} style={} restart={} rule={}\n",
                fo.start_num,
                fo.style.code(),
                if fo.restart_each_page { 1 } else { 0 },
                fo.rule.code(),
            ));
        }
        for (id, _) in self.footnote_order() {
            if let Some(fn_item) = self.footnote_by_id(id) {
                out.push_str(&format!(
                    "\\#FN id={} text={}\n",
                    fn_item.id,
                    escape_header_text(&fn_item.text),
                ));
            }
        }
        if self.endnote_opts != EndnoteOptions::default() {
            let eo = &self.endnote_opts;
            out.push_str(&format!(
                "\\#ENOPT start={} style={} new_page={} heading={}\n",
                eo.start_num,
                eo.style.code(),
                if eo.new_page { 1 } else { 0 },
                escape_header_text(&eo.heading),
            ));
        }
        for (id, _) in self.endnote_order() {
            if let Some(en_item) = self.endnote_by_id(id) {
                out.push_str(&format!(
                    "\\#EN id={} text={}\n",
                    en_item.id,
                    escape_header_text(&en_item.text),
                ));
            }
        }
        for p in &self.paras {
            if let Some(sec) = &p.section {
                if !sec.is_empty() {
                    let mut toks = Vec::new();
                    if let Some(ps) = sec.paper_size {
                        toks.push(format!("paper={}", ps.code()));
                    }
                    if let Some(land) = sec.landscape {
                        toks.push(format!("orient={}", if land { "landscape" } else { "portrait" }));
                    }
                    if let Some(m) = sec.margins {
                        toks.push(format!(
                            "margins={:.2},{:.2},{:.2},{:.2}",
                            m.top, m.bottom, m.left, m.right
                        ));
                    }
                    if let Some(sp) = sec.spacing {
                        toks.push(format!("spacing={}", sp));
                    }
                    if let Some(c) = sec.columns {
                        toks.push(format!("cols={}", c));
                    }
                    if let Some(r) = sec.column_rule {
                        toks.push(format!("rule={}", if r { 1 } else { 0 }));
                    }
                    if let Some(cp) = sec.center_page {
                        toks.push(format!("center_page={}", if cp { 1 } else { 0 }));
                    }
                    out.push_str(&format!("\\#SECTION {}\n", toks.join(" ")));
                }
            }
            if let Some(table) = &p.table {
                let widths = table
                    .col_widths
                    .iter()
                    .map(|w| w.to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                let mut extra_tbl = String::new();
                if table.horizontal_only {
                    extra_tbl.push_str(" honly=1");
                }
                if table.header_shade {
                    extra_tbl.push_str(" hshade=1");
                }
                out.push_str(&format!(
                    "\\#TABLE cols={} widths={} borders={} header={} page_break={}{extra_tbl}\n",
                    table.cols,
                    widths,
                    if table.borders { 1 } else { 0 },
                    if table.header_rule { 1 } else { 0 },
                    if p.page_break { 1 } else { 0 },
                ));
                for row in &table.rows {
                    out.push_str("\\#ROW\n");
                    for cell in row {
                        if cell.shade || cell.top_rule || cell.bottom_rule {
                            out.push_str("\\@{");
                            if cell.shade {
                                out.push('s');
                            }
                            if cell.top_rule {
                                out.push('t');
                            }
                            if cell.bottom_rule {
                                out.push('b');
                            }
                            out.push('}');
                        }
                        out.push_str(&format_styled_line(
                            &cell.chars,
                            cell.align,
                            false,
                            0,
                            0,
                            0,
                            0,
                            None,
                            true,
                            0,
                            false,
                            0,
                            false,
                            false,
                            false,
                        ));
                        out.push('\n');
                    }
                }
                out.push_str("\\#ENDTABLE\n");
            } else {
                if p.hrule {
                    out.push_str("\\#HRULE\n");
                }
                out.push_str(&format_styled_line(
                    &p.chars,
                    p.align,
                    p.page_break,
                    p.indent,
                    p.right_indent,
                    p.hanging,
                    p.space_after,
                    p.style_name.as_deref(),
                    false,
                    p.outline,
                    p.column_break,
                    p.toc,
                    p.keep_together,
                    p.keep_with_next,
                    p.center_page,
                ));
                out.push('\n');
            }
        }
        out
    }

    pub fn plain_text(&self) -> String {
        let fn_nums = self.footnote_display_numbers();
        let fn_order = self.footnote_order();
        let en_nums = self.endnote_display_numbers();
        let en_order = self.endnote_order();
        let mut out = String::new();
        for (i, p) in self.paras.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            if let Some(table) = &p.table {
                for (ri, row) in table.rows.iter().enumerate() {
                    if ri > 0 {
                        out.push('\n');
                    }
                    for (ci, cell) in row.iter().enumerate() {
                        if ci > 0 {
                            out.push('\t');
                        }
                        for ch in &cell.chars {
                            if let Some(id) = footnote_id_of(ch.c) {
                                if let Some(lbl) = fn_nums.get(&id) {
                                    out.push('[');
                                    out.push_str(lbl);
                                    out.push(']');
                                }
                            } else if let Some(id) = endnote_id_of(ch.c) {
                                if let Some(lbl) = en_nums.get(&id) {
                                    out.push('[');
                                    out.push_str(lbl);
                                    out.push(']');
                                }
                            } else if ch.c == '\u{00AD}' {
                                // Skip invisible soft hyphens in plain text export.
                            } else if ch.c == '\u{00A0}' {
                                out.push(' ');
                            } else {
                                out.push(ch.c);
                            }
                        }
                    }
                }
            } else if p.hrule && p.chars.is_empty() {
                out.push_str(HRULE_TEXT);
            } else {
                for ch in &p.chars {
                    if let Some(id) = footnote_id_of(ch.c) {
                        if let Some(lbl) = fn_nums.get(&id) {
                            out.push('[');
                            out.push_str(lbl);
                            out.push(']');
                        }
                    } else if let Some(id) = endnote_id_of(ch.c) {
                        if let Some(lbl) = en_nums.get(&id) {
                            out.push('[');
                            out.push_str(lbl);
                            out.push(']');
                        }
                    } else if ch.c == '\u{00AD}' {
                        // Skip invisible soft hyphens in plain text export.
                    } else if ch.c == '\u{00A0}' {
                        out.push(' ');
                    } else {
                        out.push(ch.c);
                    }
                }
            }
        }
        if !fn_order.is_empty() {
            out.push_str("\n\n---\n");
            for (idx, (id, _)) in fn_order.iter().enumerate() {
                if idx > 0 {
                    out.push('\n');
                }
                if let Some(fn_item) = self.footnote_by_id(*id) {
                    let lbl = fn_nums
                        .get(id)
                        .map(|s| s.as_str())
                        .unwrap_or("?");
                    out.push_str(&format!("{}. {}", lbl, fn_item.text));
                }
            }
        }
        if !en_order.is_empty() {
            out.push_str(&format!(
                "\n\n{}\n",
                if self.endnote_opts.heading.is_empty() {
                    "Endnotes"
                } else {
                    self.endnote_opts.heading.as_str()
                }
            ));
            for (idx, (id, _)) in en_order.iter().enumerate() {
                if idx > 0 {
                    out.push('\n');
                }
                if let Some(en_item) = self.endnote_by_id(*id) {
                    let lbl = en_nums
                        .get(id)
                        .map(|s| s.as_str())
                        .unwrap_or("?");
                    out.push_str(&format!("{}. {}", lbl, en_item.text));
                }
            }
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

    fn capture_snap(&self) -> Snap {
        Snap {
            paras: self.paras.clone(),
            cursor: self.cursor,
            footnotes: self.footnotes.clone(),
            next_footnote_id: self.next_footnote_id,
            endnotes: self.endnotes.clone(),
            next_endnote_id: self.next_endnote_id,
            tab_stops: self.tab_stops.clone(),
            columns: self.columns,
            column_rule: self.column_rule,
            hyphenation: self.hyphenation,
            styles: self.styles.clone(),
            header_a: self.header_a.clone(),
            header_b: self.header_b.clone(),
            footer_a: self.footer_a.clone(),
            footer_b: self.footer_b.clone(),
            suppress_header_first: self.suppress_header_first,
            suppress_footer_first: self.suppress_footer_first,
            page_numbering: self.page_numbering.clone(),
            footnote_opts: self.footnote_opts.clone(),
            endnote_opts: self.endnote_opts.clone(),
        }
    }

    fn apply_snap(&mut self, s: Snap) {
        self.paras = s.paras;
        self.cursor = s.cursor;
        self.footnotes = s.footnotes;
        self.next_footnote_id = s.next_footnote_id;
        self.endnotes = s.endnotes;
        self.next_endnote_id = s.next_endnote_id;
        self.tab_stops = s.tab_stops;
        self.styles = s.styles;
        self.header_a = s.header_a;
        self.header_b = s.header_b;
        self.footer_a = s.footer_a;
        self.footer_b = s.footer_b;
        self.suppress_header_first = s.suppress_header_first;
        self.suppress_footer_first = s.suppress_footer_first;
        self.page_numbering = s.page_numbering;
        self.columns = s.columns;
        self.column_rule = s.column_rule;
        self.hyphenation = s.hyphenation;
        self.footnote_opts = s.footnote_opts;
        self.endnote_opts = s.endnote_opts;
    }

    fn snapshot(&mut self) {
        let snap = self.capture_snap();
        self.undo.push(snap);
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
            let cur = self.capture_snap();
            self.redo.push(cur);
            self.apply_snap(s);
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
            let cur = self.capture_snap();
            self.undo.push(cur);
            self.apply_snap(s);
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

    pub fn selected_paras(&self) -> Option<Vec<Para>> {
        let (a, b) = self.selection()?;
        let last_p = self.paras.len().saturating_sub(1);
        let p_end = b.p.min(last_p);
        let mut out: Vec<Para> = Vec::new();
        for p in a.p..=p_end {
            let para = &self.paras[p];
            if let Some(table) = &para.table {
                let single_cell = a.p == b.p && a.row == b.row && a.col == b.col;
                if single_cell {
                    let row = a.row.min(table.rows.len().saturating_sub(1));
                    let col = a.col.min(table.cols.saturating_sub(1));
                    let chars = &table.rows[row][col].chars;
                    let start = a.c.min(chars.len());
                    let end = b.c.min(chars.len());
                    let mut seg = Vec::new();
                    for &ch in &chars[start..end] {
                        if ch.c == '\n' {
                            out.push(Para {
                                chars: std::mem::take(&mut seg),
                                ..Default::default()
                            });
                        } else {
                            seg.push(ch);
                        }
                    }
                    out.push(Para {
                        chars: seg,
                        ..Default::default()
                    });
                } else {
                    let full_table = (p > a.p || (a.row == 0 && a.col == 0 && a.c == 0))
                        && (p < p_end
                            || (b.row + 1 >= table.rows.len()
                                && b.col + 1 >= table.cols
                                && b.c >= table.rows[table.rows.len().saturating_sub(1)][table.cols.saturating_sub(1)].chars.len()));
                    if full_table {
                        out.push(para.clone());
                    } else {
                        let r0 = if p == a.p { a.row.min(table.rows.len().saturating_sub(1)) } else { 0 };
                        let r1 = if p == p_end { b.row.min(table.rows.len().saturating_sub(1)) } else { table.rows.len().saturating_sub(1) };
                        for r in r0..=r1 {
                            let c0 = if p == a.p && r == a.row { a.col.min(table.cols.saturating_sub(1)) } else { 0 };
                            let c1 = if p == p_end && r == b.row { b.col.min(table.cols.saturating_sub(1)) } else { table.cols.saturating_sub(1) };
                            let mut line = Vec::new();
                            for col in c0..=c1 {
                                if col > c0 {
                                    line.push(Ch { c: '\t', style: Style::default() });
                                }
                                let chars = &table.rows[r][col].chars;
                                let s = if p == a.p && r == a.row && col == a.col { a.c.min(chars.len()) } else { 0 };
                                let e = if p == p_end && r == b.row && col == b.col { b.c.min(chars.len()) } else { chars.len() };
                                if s < e {
                                    line.extend_from_slice(&chars[s..e]);
                                }
                            }
                            out.push(Para {
                                chars: line,
                                ..Default::default()
                            });
                        }
                    }
                }
            } else {
                let start = if p == a.p { a.c.min(para.chars.len()) } else { 0 };
                let end = if p == p_end { b.c.min(para.chars.len()) } else { para.chars.len() };
                if start == 0 && end >= para.chars.len() {
                    out.push(para.clone());
                } else {
                    out.push(Para {
                        chars: para.chars[start..end].to_vec(),
                        ..Default::default()
                    });
                }
            }
        }
        Some(out)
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
            self.prune_unreferenced_endnotes();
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
        self.prune_unreferenced_endnotes();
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

    /// Inserts parsed paragraphs (and tables) at the cursor position.
    pub fn insert_markdown(&mut self, parsed: crate::markdown::ParsedMarkdown) {
        for (id, text) in parsed.footnotes {
            if !self.footnotes.iter().any(|f| f.id == id) {
                self.footnotes.push(Footnote { id, text });
            }
            if id >= self.next_footnote_id {
                self.next_footnote_id = id + 1;
            }
        }
        self.insert_paras(parsed.paras);
    }

    pub fn insert_paras(&mut self, incoming: Vec<Para>) {
        if incoming.is_empty() {
            return;
        }
        if self.block.is_some() {
            self.delete_block();
        }
        if self.is_in_table() {
            let mut flat = Vec::new();
            for (pi, para) in incoming.into_iter().enumerate() {
                if pi > 0 {
                    flat.push(Ch {
                        c: '\n',
                        style: Style::default(),
                    });
                }
                if let Some(table) = para.table {
                    for (ri, row) in table.rows.into_iter().enumerate() {
                        if ri > 0 {
                            flat.push(Ch {
                                c: '\n',
                                style: Style::default(),
                            });
                        }
                        for (ci, cell) in row.into_iter().enumerate() {
                            if ci > 0 {
                                flat.push(Ch {
                                    c: '\t',
                                    style: Style::default(),
                                });
                            }
                            flat.extend(cell.chars);
                        }
                    }
                } else {
                    if let Some(name) = para.style_name.as_deref() {
                        let base = self
                            .find_style(name)
                            .map(|s| s.to_style())
                            .unwrap_or_default();
                        for mut ch in para.chars {
                            ch.style = merge_style(base, ch.style);
                            flat.push(ch);
                        }
                    } else {
                        flat.extend(para.chars);
                    }
                }
            }
            let cur = self.cursor;
            let len = flat.len();
            let chars = self.chars_at_mut(cur);
            let i = cur.c.min(chars.len());
            chars.splice(i..i, flat);
            self.cursor.c = i + len;
        } else {
            let p = self.cursor.p;
            let c = self.cursor.c.min(self.paras[p].chars.len());
            let tail = self.paras[p].chars.split_off(c);
            let at_para_start = self.paras[p].chars.is_empty();
            let had_tail = !tail.is_empty();

            if incoming.len() == 1 && incoming[0].table.is_none() {
                let mut only = incoming.into_iter().next().unwrap();
                if at_para_start && !had_tail {
                    self.paras[p] = only;
                    self.cursor = Pos::new(p, self.paras[p].chars.len());
                } else {
                    if at_para_start && self.paras[p].indent == 0 && only.indent > 0 {
                        self.paras[p].indent = only.indent;
                    }
                    if at_para_start && self.paras[p].hanging == 0 && only.hanging > 0 {
                        self.paras[p].hanging = only.hanging;
                    }
                    if at_para_start && self.paras[p].space_after == 0 && only.space_after > 0 {
                        self.paras[p].space_after = only.space_after;
                    }
                    if at_para_start && self.paras[p].style_name.is_none() && only.style_name.is_some() {
                        self.paras[p].style_name = only.style_name;
                    }
                    if at_para_start && self.paras[p].outline == 0 && only.outline > 0 {
                        self.paras[p].outline = only.outline;
                    }
                    if at_para_start && only.column_break {
                        self.paras[p].column_break = true;
                    }
                    let inserted = only.chars.len();
                    self.paras[p].chars.append(&mut only.chars);
                    self.paras[p].chars.extend(tail);
                    self.cursor = Pos::new(p, c + inserted);
                }
            } else {
                let last_idx = if at_para_start {
                    let mut iter = incoming.into_iter();
                    self.paras[p] = iter.next().unwrap();
                    let rest: Vec<Para> = iter.collect();
                    let count = rest.len();
                    if count > 0 {
                        self.paras.splice(p + 1..p + 1, rest);
                    }
                    p + count
                } else if incoming[0].table.is_none()
                    && incoming[0].indent == 0
                    && incoming[0].style_name.is_none()
                {
                    let mut iter = incoming.into_iter();
                    let first = iter.next().unwrap();
                    self.paras[p].chars.extend(first.chars);
                    let rest: Vec<Para> = iter.collect();
                    let count = rest.len();
                    if count > 0 {
                        self.paras.splice(p + 1..p + 1, rest);
                    }
                    p + count
                } else {
                    let count = incoming.len();
                    self.paras.splice(p + 1..p + 1, incoming);
                    p + count
                };

                if had_tail {
                    if self.paras[last_idx].table.is_none() {
                        let end_c = self.paras[last_idx].chars.len();
                        self.paras[last_idx].chars.extend(tail);
                        self.cursor = Pos::new(last_idx, end_c);
                    } else {
                        self.paras.insert(
                            last_idx + 1,
                            Para {
                                chars: tail,
                                ..Default::default()
                            },
                        );
                        self.cursor = Pos::new(last_idx + 1, 0);
                    }
                } else if self.paras[last_idx].table.is_none() {
                    self.cursor = Pos::new(last_idx, self.paras[last_idx].chars.len());
                } else {
                    if last_idx + 1 == self.paras.len()
                        || self.paras[last_idx + 1].table.is_some()
                    {
                        self.paras.insert(last_idx + 1, Para::default());
                    }
                    self.cursor = Pos::new(last_idx + 1, 0);
                }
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
        self.insert_char('\t', style);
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
        let next_style_name = if let Some(name) = self.paras[p].style_name.as_deref() {
            let reset = self
                .find_style(name)
                .map(|st| {
                    st.size.is_some_and(|sz| sz > self.base_size)
                        || st.align == Some(Align::Center)
                        || st.page_break_before
                })
                .unwrap_or(false);
            if reset {
                None
            } else {
                Some(name.to_string())
            }
        } else {
            None
        };
        let outline = self.paras[p].outline;
        let right_indent = self.paras[p].right_indent;
        self.paras.insert(
            p + 1,
            Para {
                chars: rest,
                align,
                page_break: false,
                indent,
                right_indent,
                hanging: 0,
                space_after: 0,
                style_name: next_style_name,
                table: None,
                outline,
                column_break: false,
                toc: 0,
                keep_together: false,
                keep_with_next: false,
                center_page: false,
                section: None,
                hrule: false,
            },
        );
        self.cursor = Pos::new(p + 1, 0);
        self.dirty = true;
    }

    pub fn insert_horizontal_rule(&mut self) -> bool {
        if self.is_in_table() {
            return false;
        }
        self.snapshot();
        if self.block.is_some() {
            self.delete_block();
        }
        let p = self.cursor.p;
        if self.paras[p].chars.is_empty() && !self.paras[p].hrule {
            self.paras[p].hrule = true;
            if p + 1 >= self.paras.len() {
                self.paras.push(Para::default());
            } else if self.paras[p + 1].table.is_some() || self.paras[p + 1].hrule {
                self.paras.insert(p + 1, Para::default());
            }
            self.cursor = Pos::new(p + 1, 0);
        } else {
            self.paras.insert(
                p + 1,
                Para {
                    hrule: true,
                    ..Default::default()
                },
            );
            if p + 2 >= self.paras.len() {
                self.paras.push(Para::default());
            }
            self.cursor = Pos::new(p + 2, 0);
        }
        self.dirty = true;
        true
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
        } else if self.paras[cur.p].hrule && self.paras[cur.p].chars.is_empty() {
            self.paras[cur.p].hrule = false;
            self.dirty = true;
        } else if cur.p > 0 {
            if self.paras[cur.p - 1].table.is_some() {
                self.cursor = self.para_end_pos(cur.p - 1);
            } else if self.paras[cur.p - 1].hrule && self.paras[cur.p - 1].chars.is_empty() {
                self.paras.remove(cur.p - 1);
                self.cursor = Pos::new(cur.p - 1, 0);
                self.dirty = true;
            } else {
                let prev_len = self.paras[cur.p - 1].chars.len();
                let removed = self.paras.remove(cur.p);
                self.paras[cur.p - 1].chars.extend(removed.chars);
                self.cursor = Pos::new(cur.p - 1, prev_len);
                self.dirty = true;
            }
        }
        self.prune_unreferenced_endnotes();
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
            if self.paras[cur.p].hrule && len == 0 {
                self.paras[cur.p].hrule = false;
                self.dirty = true;
            } else if cur.c < len {
                self.paras[cur.p].chars.remove(cur.c);
                self.dirty = true;
            } else if cur.p + 1 < self.paras.len()
                && self.paras[cur.p + 1].table.is_none()
                && !(self.paras[cur.p + 1].hrule && self.paras[cur.p + 1].chars.is_empty())
            {
                let next = self.paras.remove(cur.p + 1);
                self.paras[cur.p].chars.extend(next.chars);
                self.dirty = true;
            }
        }
        self.prune_unreferenced_endnotes();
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

    pub fn double_indent_paragraph(&mut self) {
        if self.is_in_table() {
            return;
        }
        self.begin_action();
        let p = self.cursor.p;
        if self.paras[p].indent + self.paras[p].right_indent <= 30 {
            self.paras[p].indent += 5;
            self.paras[p].right_indent += 5;
        } else {
            let room = 40u16.saturating_sub(self.paras[p].indent + self.paras[p].right_indent);
            let half = room / 2;
            self.paras[p].indent += half;
            self.paras[p].right_indent += half;
        }
        self.dirty = true;
    }

    pub fn decrease_indent(&mut self) {
        if self.is_in_table() {
            return;
        }
        let p = self.cursor.p;
        if self.paras[p].right_indent > 0 {
            let step = 5.min(self.paras[p].right_indent);
            self.paras[p].right_indent -= step;
            self.paras[p].indent = self.paras[p].indent.saturating_sub(step);
        } else {
            self.paras[p].indent = self.paras[p].indent.saturating_sub(5);
        }
        self.dirty = true;
    }

    pub fn toggle_block_protect(&mut self) -> bool {
        self.begin_action();
        if let Some((a, b)) = self.selection() {
            let p0 = a.p.min(self.paras.len().saturating_sub(1));
            let p1 = b.p.min(self.paras.len().saturating_sub(1));
            if p0 == p1 {
                let next = !self.paras[p0].keep_together;
                self.paras[p0].keep_together = next;
                self.dirty = true;
                return next;
            }
            let all_protected = (p0..=p1).all(|i| self.paras[i].keep_together);
            let next = !all_protected;
            for i in p0..=p1 {
                self.paras[i].keep_together = next;
                if i < p1 {
                    self.paras[i].keep_with_next = next;
                }
            }
            self.dirty = true;
            next
        } else {
            let p = self.cursor.p;
            let next = !self.paras[p].keep_together;
            self.paras[p].keep_together = next;
            self.dirty = true;
            next
        }
    }

    /// Replace an ASCII fraction immediately before the cursor (e.g. `1/3`)
    /// with its Unicode vulgar fraction (`⅓`). Returns true if replaced.
    pub fn try_auto_fraction_at_cursor(&mut self) -> bool {
        const MAP: &[(&str, char)] = &[
            ("1/10", '⅒'),
            ("1/2", '½'),
            ("1/4", '¼'),
            ("3/4", '¾'),
            ("1/3", '⅓'),
            ("2/3", '⅔'),
            ("1/5", '⅕'),
            ("2/5", '⅖'),
            ("3/5", '⅗'),
            ("4/5", '⅘'),
            ("1/6", '⅙'),
            ("5/6", '⅚'),
            ("1/7", '⅐'),
            ("1/8", '⅛'),
            ("3/8", '⅜'),
            ("5/8", '⅝'),
            ("7/8", '⅞'),
            ("1/9", '⅑'),
            ("0/3", '↉'),
        ];
        if self.block.is_some() || self.cursor.p >= self.paras.len() {
            return false;
        }
        let para = &self.paras[self.cursor.p];
        if para.table.is_none() && para.style_name.as_deref() == Some("Code") {
            return false;
        }
        let chars = self.chars_at(self.cursor);
        let c = self.cursor.c.min(chars.len());
        if c < 3 {
            return false;
        }
        let font_idx = chars[c - 1].style.font.unwrap_or(self.base_font);
        if crate::theme::URW_FACES
            .get(font_idx)
            .is_some_and(|f| f.mono)
        {
            return false;
        }
        for &(ascii, unicode) in MAP {
            let len = ascii.len();
            if c < len {
                continue;
            }
            let start = c - len;
            let matches = chars[start..c]
                .iter()
                .zip(ascii.chars())
                .all(|(ch, a)| ch.c == a);
            if !matches {
                continue;
            }
            if start > 0 {
                let prev = chars[start - 1].c;
                if prev.is_alphanumeric() || prev == '/' || prev == '.' {
                    return false;
                }
            }
            let style = chars[start].style;
            self.begin_action();
            let cur = self.cursor;
            let target = self.chars_at_mut(cur);
            target.drain(start..c);
            target.insert(start, Ch { c: unicode, style });
            self.cursor.c = start + 1;
            self.dirty = true;
            return true;
        }
        false
    }

    // ----- named styles -----------------------------------------------

    pub fn find_style(&self, name: &str) -> Option<&DocStyle> {
        self.styles
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
    }

    pub fn para_base_style(&self, p: usize) -> Style {
        self.paras
            .get(p)
            .and_then(|para| para.style_name.as_deref())
            .and_then(|name| self.find_style(name))
            .map(|st| st.to_style())
            .unwrap_or_default()
    }

    pub fn effective_align(&self, p: usize) -> Align {
        let Some(para) = self.paras.get(p) else {
            return Align::Left;
        };
        if para.align != Align::Left {
            return para.align;
        }
        para.style_name
            .as_deref()
            .and_then(|n| self.find_style(n))
            .and_then(|st| st.align)
            .unwrap_or(Align::Left)
    }

    pub fn effective_indent(&self, p: usize) -> u16 {
        let Some(para) = self.paras.get(p) else {
            return 0;
        };
        if para.indent > 0 {
            return para.indent;
        }
        para.style_name
            .as_deref()
            .and_then(|n| self.find_style(n))
            .and_then(|st| st.indent)
            .unwrap_or(0)
    }

    pub fn effective_space_after(&self, p: usize) -> u8 {
        let Some(para) = self.paras.get(p) else {
            return 0;
        };
        if para.space_after > 0 {
            return para.space_after;
        }
        para.style_name
            .as_deref()
            .and_then(|n| self.find_style(n))
            .and_then(|st| st.space_after)
            .unwrap_or(0)
    }

    pub fn effective_page_break(&self, p: usize) -> bool {
        let Some(para) = self.paras.get(p) else {
            return false;
        };
        if para.page_break {
            return true;
        }
        para.style_name
            .as_deref()
            .and_then(|n| self.find_style(n))
            .map(|st| st.page_break_before)
            .unwrap_or(false)
    }

    /// Generated outline labels for every paragraph (0 = none, 1..=3 = level).
    /// Level 1 uses `1.`, level 2 `a.`, level 3 `i.`; lower levels reset
    /// automatically when an upper level advances.
    pub fn outline_labels(&self) -> Vec<Option<(u8, String)>> {
        let mut counters = [0usize; 3];
        let mut out = Vec::with_capacity(self.paras.len());
        for p in &self.paras {
            let level = p.outline as usize;
            if !(1..=3).contains(&level) {
                out.push(None);
                continue;
            }
            counters[level - 1] += 1;
            for c in &mut counters[level..] {
                *c = 0;
            }
            let label = match level {
                1 => format!("{}.", counters[0]),
                2 => format!("{}.", format_page_num(counters[1], PageNumStyle::LowerAlpha)),
                _ => format!("{}.", format_page_num(counters[2], PageNumStyle::LowerRoman)),
            };
            out.push(Some((level as u8, label)));
        }
        out
    }

    pub fn outline_label_at(&self, p: usize) -> Option<(u8, String)> {
        if self.paras.get(p).is_none_or(|para| para.outline == 0 || para.outline > 3) {
            return None;
        }
        let mut counters = [0usize; 3];
        let mut found = None;
        for (i, para) in self.paras.iter().enumerate().take(p + 1) {
            let level = para.outline as usize;
            if !(1..=3).contains(&level) {
                continue;
            }
            counters[level - 1] += 1;
            for c in &mut counters[level..] {
                *c = 0;
            }
            if i == p {
                let label = match level {
                    1 => format!("{}.", counters[0]),
                    2 => format!("{}.", format_page_num(counters[1], PageNumStyle::LowerAlpha)),
                    _ => format!("{}.", format_page_num(counters[2], PageNumStyle::LowerRoman)),
                };
                found = Some((level as u8, label));
            }
        }
        found
    }

    /// Extra character cells occupied by the generated outline prefix.
    pub fn outline_prefix_cols(&self, p: usize) -> u16 {
        match self.outline_label_at(p) {
            Some((level, label)) => {
                ((level.saturating_sub(1)) as u16) * 2
                    + label.chars().count() as u16
                    + 1
            }
            None => 0,
        }
    }

    /// Screen indentation including any generated outline label prefix.
    pub fn display_indent(&self, p: usize) -> u16 {
        self.effective_indent(p).saturating_add(self.outline_prefix_cols(p))
    }

    /// Heading candidates for a generated Table of Contents, in document order,
    /// as `(paragraph_index, level, display_text)`.
    pub fn toc_headings(&self) -> Vec<(usize, u8, String)> {
        let labels = self.outline_labels();
        let mut out = Vec::new();
        for (i, p) in self.paras.iter().enumerate() {
            if p.table.is_some() || p.toc != 0 {
                continue;
            }
            let level = if (1..=3).contains(&p.outline) {
                p.outline
            } else {
                match p.style_name.as_deref() {
                    Some("Heading 1") => 1,
                    Some("Heading 2") => 2,
                    Some("Heading 3") => 3,
                    _ => continue,
                }
            };
            let mut text = String::new();
            if let Some((_, lbl)) = &labels[i] {
                text.push_str(lbl);
                text.push(' ');
            }
            text.push_str(&p.text().replace('\t', " "));
            let text = text.trim_end().to_string();
            if !text.is_empty() {
                out.push((i, level, text));
            }
        }
        out
    }

    /// Removes any existing generated Table of Contents paragraphs and returns
    /// the paragraph index where the block used to sit.
    pub fn remove_toc(&mut self) -> Option<usize> {
        let first = self.paras.iter().position(|p| p.toc != 0)?;
        self.paras.retain(|p| p.toc == 0);
        if self.paras.is_empty() {
            self.paras.push(Para::default());
        }
        Some(first.min(self.paras.len().saturating_sub(1)))
    }

    /// Ensures a right-aligned dotted tab stop sits at the right margin for
    /// generated Table of Contents entries.
    pub fn ensure_toc_tab_stop(&mut self) {
        let (w, _) = self.page_dimensions();
        let usable_in = ((w - (self.margins.left + self.margins.right) * 72.0).max(72.0) / 72.0)
            .clamp(0.5, 13.5);
        self.tab_stops
            .retain(|t| (t.pos_in - usable_in).abs() > 0.02);
        self.tab_stops.push(TabStop {
            pos_in: usable_in,
            kind: TabKind::Right,
            leader: TabLeader::Dots,
        });
        self.tab_stops.sort_by(|a, b| {
            a.pos_in
                .partial_cmp(&b.pos_in)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    /// Inserts generated TOC placeholder paragraphs at `at`. Returns
    /// `(entry_paragraph_indices, heading_paragraph_indices_after_insert)`.
    pub fn insert_toc_block(
        &mut self,
        title: &str,
        headings: &[(usize, u8, String)],
        at: usize,
    ) -> (Vec<usize>, Vec<usize>) {
        let at = at.min(self.paras.len());
        let mut block: Vec<Para> = Vec::with_capacity(headings.len() + 1);
        let title_chars: Vec<Ch> = title
            .chars()
            .map(|c| Ch {
                c,
                style: Style::default(),
            })
            .collect();
        block.push(Para {
            chars: title_chars,
            style_name: Some("Heading 1".to_string()),
            toc: 1,
            space_after: 2,
            ..Default::default()
        });
        for (_, level, text) in headings {
            let mut chars: Vec<Ch> = Vec::new();
            for _ in 0..((*level as usize).saturating_sub(1) * 3) {
                chars.push(Ch {
                    c: ' ',
                    style: Style::default(),
                });
            }
            for c in text.chars() {
                chars.push(Ch {
                    c,
                    style: Style::default(),
                });
            }
            chars.push(Ch {
                c: '\t',
                style: Style::default(),
            });
            chars.push(Ch {
                c: '0',
                style: Style::default(),
            });
            block.push(Para {
                chars,
                toc: 2 + level.saturating_sub(1).min(2),
                ..Default::default()
            });
        }
        let block_len = block.len();
        let entry_indices: Vec<usize> = (at + 1..at + block_len).collect();
        let heading_indices = headings
            .iter()
            .map(|(idx, _, _)| if *idx >= at { *idx + block_len } else { *idx })
            .collect();
        self.paras.splice(at..at, block);
        self.dirty = true;
        (entry_indices, heading_indices)
    }

    /// Fills the page number of a generated TOC entry paragraph.
    pub fn set_toc_page(&mut self, para_idx: usize, page: usize) {
        let Some(p) = self.paras.get_mut(para_idx) else {
            return;
        };
        if p.toc < 2 {
            return;
        }
        let Some(tab) = p.chars.iter().rposition(|c| c.c == '\t') else {
            return;
        };
        p.chars.truncate(tab + 1);
        for c in page.to_string().chars() {
            p.chars.push(Ch {
                c,
                style: Style::default(),
            });
        }
    }

    pub fn insert_column_break(&mut self) {
        if self.block.is_some() {
            self.delete_block();
        }
        if self.is_in_table() {
            self.paras[self.cursor.p].column_break = true;
        } else if self.cursor.c == 0 {
            self.paras[self.cursor.p].column_break = true;
        } else {
            self.split_paragraph();
            self.paras[self.cursor.p].column_break = true;
        }
        self.dirty = true;
    }

    pub fn apply_style(&mut self, name: &str) {
        let (p0, p1) = if let Some((a, b)) = self.selection() {
            (a.p, b.p.min(self.paras.len().saturating_sub(1)))
        } else {
            (self.cursor.p, self.cursor.p)
        };
        for p in p0..=p1 {
            if self.paras[p].table.is_none() {
                self.paras[p].style_name = Some(name.to_string());
            }
        }
        self.dirty = true;
    }

    pub fn clear_style(&mut self) {
        let (p0, p1) = if let Some((a, b)) = self.selection() {
            (a.p, b.p.min(self.paras.len().saturating_sub(1)))
        } else {
            (self.cursor.p, self.cursor.p)
        };
        for p in p0..=p1 {
            if self.paras[p].table.is_none() {
                self.paras[p].style_name = None;
            }
        }
        self.dirty = true;
    }

    pub fn upsert_style(&mut self, old_name: Option<&str>, style: DocStyle) {
        let new_name = style.name.clone();
        if let Some(old) = old_name {
            if let Some(pos) = self.styles.iter().position(|s| s.name == old) {
                self.styles[pos] = style;
                if old != new_name {
                    for p in &mut self.paras {
                        if p.style_name.as_deref() == Some(old) {
                            p.style_name = Some(new_name.clone());
                        }
                    }
                }
                self.dirty = true;
                return;
            }
        }
        if let Some(pos) = self
            .styles
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&new_name))
        {
            self.styles[pos] = style;
        } else {
            self.styles.push(style);
        }
        self.dirty = true;
    }

    pub fn delete_style(&mut self, name: &str) -> bool {
        let before = self.styles.len();
        self.styles.retain(|s| s.name != name);
        if self.styles.len() != before {
            for p in &mut self.paras {
                if p.style_name.as_deref() == Some(name) {
                    p.style_name = None;
                }
            }
            self.dirty = true;
            true
        } else {
            false
        }
    }

    // ----- footnotes --------------------------------------------------

    pub fn insert_footnote(&mut self, text: String) -> u32 {
        if self.block.is_some() {
            self.delete_block();
        }
        let id = self.next_footnote_id.clamp(1, FOOTNOTE_PUA_MAX - FOOTNOTE_PUA_BASE);
        self.next_footnote_id = id.saturating_add(1).min(FOOTNOTE_PUA_MAX - FOOTNOTE_PUA_BASE);
        self.footnotes.push(Footnote { id, text });
        let style = self.style_at_cursor();
        self.insert_char(footnote_char(id), style);
        self.dirty = true;
        id
    }

    pub fn footnote_by_id(&self, id: u32) -> Option<&Footnote> {
        self.footnotes.iter().find(|f| f.id == id)
    }

    pub fn footnote_by_id_mut(&mut self, id: u32) -> Option<&mut Footnote> {
        self.footnotes.iter_mut().find(|f| f.id == id)
    }

    pub fn update_footnote(&mut self, id: u32, text: String) -> bool {
        if let Some(f) = self.footnote_by_id_mut(id) {
            f.text = text;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn delete_footnote(&mut self, id: u32) -> bool {
        let mut found = false;
        let anchor = footnote_char(id);
        for para in &mut self.paras {
            if let Some(table) = &mut para.table {
                for row in &mut table.rows {
                    for cell in row.iter_mut() {
                        let before = cell.chars.len();
                        cell.chars.retain(|c| c.c != anchor);
                        if cell.chars.len() != before {
                            found = true;
                        }
                    }
                }
            } else {
                let before = para.chars.len();
                para.chars.retain(|c| c.c != anchor);
                if para.chars.len() != before {
                    found = true;
                }
            }
        }
        let f_before = self.footnotes.len();
        self.footnotes.retain(|f| f.id != id);
        if found || self.footnotes.len() != f_before {
            self.dirty = true;
            self.ensure_valid();
            true
        } else {
            false
        }
    }

    pub fn footnote_order(&self) -> Vec<(u32, Pos)> {
        let mut out = Vec::new();
        for (pi, para) in self.paras.iter().enumerate() {
            if let Some(table) = &para.table {
                for (ri, row) in table.rows.iter().enumerate() {
                    for (ci, cell) in row.iter().enumerate() {
                        for (ki, ch) in cell.chars.iter().enumerate() {
                            if let Some(id) = footnote_id_of(ch.c) {
                                out.push((id, Pos::cell(pi, ri, ci, ki)));
                            }
                        }
                    }
                }
            } else {
                for (ki, ch) in para.chars.iter().enumerate() {
                    if let Some(id) = footnote_id_of(ch.c) {
                        out.push((id, Pos::new(pi, ki)));
                    }
                }
            }
        }
        out
    }

    pub fn footnote_display_numbers(&self) -> HashMap<u32, String> {
        let mut map = HashMap::new();
        for (idx, (id, _)) in self.footnote_order().into_iter().enumerate() {
            map.insert(
                id,
                format_page_num(
                    self.footnote_opts.start_num as usize + idx,
                    self.footnote_opts.style,
                ),
            );
        }
        map
    }

    pub fn footnote_at_cursor(&self) -> Option<u32> {
        let chars = self.chars_at(self.cursor);
        if let Some(ch) = chars.get(self.cursor.c) {
            if let Some(id) = footnote_id_of(ch.c) {
                return Some(id);
            }
        }
        if self.cursor.c > 0 {
            if let Some(ch) = chars.get(self.cursor.c - 1) {
                if let Some(id) = footnote_id_of(ch.c) {
                    return Some(id);
                }
            }
        }
        None
    }

    // ----- endnotes ---------------------------------------------------

    pub fn insert_endnote(&mut self, text: String) -> u32 {
        if self.block.is_some() {
            self.delete_block();
        }
        let id = self.next_endnote_id.clamp(1, ENDNOTE_PUA_MAX - ENDNOTE_PUA_BASE);
        self.next_endnote_id = id.saturating_add(1).min(ENDNOTE_PUA_MAX - ENDNOTE_PUA_BASE);
        self.endnotes.push(Footnote { id, text });
        let style = self.style_at_cursor();
        self.insert_char(endnote_char(id), style);
        self.dirty = true;
        id
    }

    pub fn endnote_by_id(&self, id: u32) -> Option<&Footnote> {
        self.endnotes.iter().find(|f| f.id == id)
    }

    pub fn endnote_by_id_mut(&mut self, id: u32) -> Option<&mut Footnote> {
        self.endnotes.iter_mut().find(|f| f.id == id)
    }

    pub fn update_endnote(&mut self, id: u32, text: String) -> bool {
        if let Some(f) = self.endnote_by_id_mut(id) {
            f.text = text;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    pub fn delete_endnote(&mut self, id: u32) -> bool {
        let mut found = false;
        let anchor = endnote_char(id);
        for para in &mut self.paras {
            if let Some(table) = &mut para.table {
                for row in &mut table.rows {
                    for cell in row.iter_mut() {
                        let before = cell.chars.len();
                        cell.chars.retain(|c| c.c != anchor);
                        if cell.chars.len() != before {
                            found = true;
                        }
                    }
                }
            } else {
                let before = para.chars.len();
                para.chars.retain(|c| c.c != anchor);
                if para.chars.len() != before {
                    found = true;
                }
            }
        }
        let before = self.endnotes.len();
        self.endnotes.retain(|f| f.id != id);
        if found || self.endnotes.len() != before {
            self.dirty = true;
            self.ensure_valid();
            true
        } else {
            false
        }
    }

    pub fn prune_unreferenced_endnotes(&mut self) {
        if self.endnotes.is_empty() {
            return;
        }
        let referenced: std::collections::HashSet<u32> = self
            .endnote_order()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        self.endnotes.retain(|f| referenced.contains(&f.id));
    }

    pub fn endnote_order(&self) -> Vec<(u32, Pos)> {
        let mut out = Vec::new();
        for (pi, para) in self.paras.iter().enumerate() {
            if let Some(table) = &para.table {
                for (ri, row) in table.rows.iter().enumerate() {
                    for (ci, cell) in row.iter().enumerate() {
                        for (ki, ch) in cell.chars.iter().enumerate() {
                            if let Some(id) = endnote_id_of(ch.c) {
                                out.push((id, Pos::cell(pi, ri, ci, ki)));
                            }
                        }
                    }
                }
            } else {
                for (ki, ch) in para.chars.iter().enumerate() {
                    if let Some(id) = endnote_id_of(ch.c) {
                        out.push((id, Pos::new(pi, ki)));
                    }
                }
            }
        }
        out
    }

    pub fn endnote_display_numbers(&self) -> HashMap<u32, String> {
        let mut map = HashMap::new();
        for (idx, (id, _)) in self.endnote_order().into_iter().enumerate() {
            map.insert(
                id,
                format_page_num(
                    self.endnote_opts.start_num as usize + idx,
                    self.endnote_opts.style,
                ),
            );
        }
        map
    }

    pub fn endnote_at_cursor(&self) -> Option<u32> {
        let chars = self.chars_at(self.cursor);
        if let Some(ch) = chars.get(self.cursor.c) {
            if let Some(id) = endnote_id_of(ch.c) {
                return Some(id);
            }
        }
        if self.cursor.c > 0 {
            if let Some(ch) = chars.get(self.cursor.c - 1) {
                if let Some(id) = endnote_id_of(ch.c) {
                    return Some(id);
                }
            }
        }
        None
    }

    pub fn style_at_pos(&self, pos: Pos) -> Style {
        let chars = self.chars_at(pos);
        if chars.is_empty() {
            return Style::default();
        }
        let c = pos.c.min(chars.len());
        if c == 0 || chars[c - 1].c == '\n' {
            if let Some(ch) = chars.get(c) {
                if ch.c != '\n' {
                    return ch.style;
                }
            }
            if c > 0 {
                return Style::default();
            }
            return chars[0].style;
        }
        chars[c - 1].style
    }

    pub fn style_at_cursor(&self) -> Style {
        self.style_at_pos(self.cursor)
    }

    pub fn selection_style(&self) -> Style {
        if let Some((a, b)) = self.selection() {
            if a < b {
                return self
                    .chars_at(a)
                    .get(a.c)
                    .map(|ch| ch.style)
                    .unwrap_or_else(|| self.style_at_cursor());
            }
        }
        self.style_at_cursor()
    }

    pub fn is_empty_line_at_cursor(&self) -> bool {
        let chars = self.chars_at(self.cursor);
        if chars.is_empty() {
            return true;
        }
        let c = self.cursor.c.min(chars.len());
        let at_start = c == 0 || chars[c - 1].c == '\n';
        let at_end = c >= chars.len() || chars[c].c == '\n';
        at_start && at_end
    }

    #[allow(dead_code)]
    pub fn font_at_cursor(&self) -> usize {
        self.style_at_cursor().font.unwrap_or(self.base_font)
    }

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    /// Deletes a specific inline formatting code at `pos`.
    /// For paired attributes (e.g. Bold), deleting either `[... On]` or `[... Off]`
    /// removes that attribute across the whole run (classic WordPerfect behavior).
    pub fn delete_inline_attr_code(&mut self, pos: Pos, attr: StyleAttr, is_on: bool) -> bool {
        if pos.p >= self.paras.len() {
            return false;
        }
        let chars = self.chars_at_mut(pos);
        if chars.is_empty() {
            return false;
        }
        let idx = pos.c.min(chars.len());
        let mut changed = false;

        let flag_get = |s: Style, a: StyleAttr| -> bool {
            match a {
                StyleAttr::Bold => s.bold,
                StyleAttr::Underline => s.underline,
                StyleAttr::DoubleUnderline => s.double_underline,
                StyleAttr::Italic => s.italic,
                StyleAttr::Superscript => s.superscript,
                StyleAttr::Subscript => s.subscript,
                StyleAttr::Strikeout => s.strikeout,
                StyleAttr::SmallCaps => s.small_caps,
                StyleAttr::Redline => s.redline,
                StyleAttr::FontAndSize | StyleAttr::Color => false,
            }
        };
        let flag_clear = |s: &mut Style, a: StyleAttr| match a {
            StyleAttr::Bold => s.bold = false,
            StyleAttr::Underline => s.underline = false,
            StyleAttr::DoubleUnderline => s.double_underline = false,
            StyleAttr::Italic => s.italic = false,
            StyleAttr::Superscript => s.superscript = false,
            StyleAttr::Subscript => s.subscript = false,
            StyleAttr::Strikeout => s.strikeout = false,
            StyleAttr::SmallCaps => s.small_caps = false,
            StyleAttr::Redline => s.redline = false,
            StyleAttr::FontAndSize | StyleAttr::Color => {}
        };

        match attr {
            StyleAttr::FontAndSize => {
                if idx < chars.len() {
                    let (prev_font, prev_size) = idx
                        .checked_sub(1)
                        .and_then(|i| chars.get(i))
                        .map(|ch| (ch.style.font, ch.style.size))
                        .unwrap_or((None, None));
                    let (start_font, start_size) = (chars[idx].style.font, chars[idx].style.size);
                    if start_font != prev_font || start_size != prev_size {
                        for ch in &mut chars[idx..] {
                            if ch.style.font == start_font && ch.style.size == start_size {
                                ch.style.font = prev_font;
                                ch.style.size = prev_size;
                                changed = true;
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            StyleAttr::Color => {
                if idx < chars.len() {
                    let prev_color = idx
                        .checked_sub(1)
                        .and_then(|i| chars.get(i))
                        .map(|ch| ch.style.color)
                        .unwrap_or(PrintColor::Default);
                    let start_color = chars[idx].style.color;
                    if start_color != prev_color {
                        for ch in &mut chars[idx..] {
                            if ch.style.color == start_color {
                                ch.style.color = prev_color;
                                changed = true;
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
            other => {
                if is_on {
                    for ch in &mut chars[idx..] {
                        if flag_get(ch.style, other) {
                            flag_clear(&mut ch.style, other);
                            changed = true;
                        } else {
                            break;
                        }
                    }
                } else {
                    let mut k = idx;
                    while k > 0 {
                        k -= 1;
                        if flag_get(chars[k].style, other) {
                            flag_clear(&mut chars[k].style, other);
                            changed = true;
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        if changed {
            self.dirty = true;
        }
        changed
    }

    pub fn delete_para_code(&mut self, para_idx: usize, code: ParaCodeKind) -> bool {
        let Some(p) = self.paras.get_mut(para_idx) else {
            return false;
        };
        let changed = match code {
            ParaCodeKind::PageBreak => std::mem::replace(&mut p.page_break, false),
            ParaCodeKind::ColBreak => std::mem::replace(&mut p.column_break, false),
            ParaCodeKind::Section => p.section.take().is_some(),
            ParaCodeKind::CenterPage => std::mem::replace(&mut p.center_page, false),
            ParaCodeKind::KeepTogether => std::mem::replace(&mut p.keep_together, false),
            ParaCodeKind::KeepWithNext => std::mem::replace(&mut p.keep_with_next, false),
            ParaCodeKind::Outline => std::mem::replace(&mut p.outline, 0) != 0,
            ParaCodeKind::StyleName => p.style_name.take().is_some(),
            ParaCodeKind::Align => std::mem::replace(&mut p.align, Align::Left) != Align::Left,
            ParaCodeKind::Indent => std::mem::replace(&mut p.indent, 0) != 0,
            ParaCodeKind::RightIndent => std::mem::replace(&mut p.right_indent, 0) != 0,
            ParaCodeKind::DoubleIndent => {
                let c = p.indent != 0 || p.right_indent != 0;
                p.indent = 0;
                p.right_indent = 0;
                c
            }
            ParaCodeKind::Hanging => std::mem::replace(&mut p.hanging, 0) != 0,
            ParaCodeKind::HRule => std::mem::replace(&mut p.hrule, false),
        };
        if changed {
            self.dirty = true;
        }
        changed
    }

    /// Checks if a formatting code exists immediately to the left of the cursor,
    /// and if so, deletes it and returns true.
    #[allow(dead_code)]
    pub fn delete_code_back(&mut self) -> bool {
        let cur = self.cursor;
        if cur.p >= self.paras.len() {
            return false;
        }
        if cur.c == 0 && self.paras[cur.p].table.is_none() {
            let p = &mut self.paras[cur.p];
            if p.section.is_some() {
                p.section = None;
                self.dirty = true;
                return true;
            }
            if p.center_page {
                p.center_page = false;
                self.dirty = true;
                return true;
            }
            if p.keep_together || p.keep_with_next {
                p.keep_together = false;
                p.keep_with_next = false;
                self.dirty = true;
                return true;
            }
            if p.right_indent > 0 {
                p.right_indent = 0;
                self.dirty = true;
                return true;
            }
            if p.style_name.is_some() {
                p.style_name = None;
                self.dirty = true;
                return true;
            }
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
    #[allow(dead_code)]
    pub fn delete_code_forward(&mut self) -> bool {
        let cur = self.cursor;
        if cur.p >= self.paras.len() {
            return false;
        }
        if cur.c == 0 && self.paras[cur.p].table.is_none() {
            let p = &mut self.paras[cur.p];
            if p.section.is_some() {
                p.section = None;
                self.dirty = true;
                return true;
            }
            if p.center_page {
                p.center_page = false;
                self.dirty = true;
                return true;
            }
            if p.keep_together || p.keep_with_next {
                p.keep_together = false;
                p.keep_with_next = false;
                self.dirty = true;
                return true;
            }
            if p.right_indent > 0 {
                p.right_indent = 0;
                self.dirty = true;
                return true;
            }
            if p.style_name.is_some() {
                p.style_name = None;
                self.dirty = true;
                return true;
            }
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
            self.paras[p].hanging = 0;
            self.paras[p].space_after = 0;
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
                ..Default::default()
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

    #[allow(dead_code)]
    pub fn table_set_borders(&mut self, borders: bool, header_rule: bool) {
        self.table_set_border_style(borders, header_rule, false);
    }

    pub fn table_set_border_style(
        &mut self,
        borders: bool,
        header_rule: bool,
        horizontal_only: bool,
    ) {
        let p = self.cursor.p;
        if let Some(table) = &mut self.paras[p].table {
            table.borders = borders;
            table.header_rule = header_rule;
            table.horizontal_only = horizontal_only;
            self.dirty = true;
        }
    }

    pub fn table_toggle_header_shade(&mut self) -> bool {
        let p = self.cursor.p;
        if let Some(table) = &mut self.paras[p].table {
            table.header_shade = !table.header_shade;
            self.dirty = true;
            return table.header_shade;
        }
        false
    }

    pub fn table_toggle_row_shade(&mut self) -> bool {
        let p = self.cursor.p;
        let row = self.cursor.row;
        if let Some(table) = &mut self.paras[p].table {
            if let Some(r) = table.rows.get_mut(row) {
                let next = !r.iter().all(|c| c.shade);
                for cell in r.iter_mut() {
                    cell.shade = next;
                }
                self.dirty = true;
                return next;
            }
        }
        false
    }

    pub fn table_cycle_row_rules(&mut self, delta: i32) -> u8 {
        let p = self.cursor.p;
        let row = self.cursor.row;
        if let Some(table) = &mut self.paras[p].table {
            if let Some(r) = table.rows.get_mut(row) {
                let cur = match r.first().map(|c| (c.top_rule, c.bottom_rule)) {
                    Some((false, false)) => 0i32,
                    Some((true, false)) => 1,
                    Some((false, true)) => 2,
                    _ => 3,
                };
                let next = (cur + delta).rem_euclid(4) as u8;
                let (top, bot) = match next {
                    0 => (false, false),
                    1 => (true, false),
                    2 => (false, true),
                    _ => (true, true),
                };
                for cell in r.iter_mut() {
                    cell.top_rule = top;
                    cell.bottom_rule = bot;
                }
                self.dirty = true;
                return next;
            }
        }
        0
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
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let data: Vec<u8> = if matches!(ext.as_str(), "wpd" | "wp") {
            self.to_markup().into_bytes()
        } else {
            crate::odf::export_odt(self)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?
        };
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
            .unwrap_or_else(|| "DOCUMENT.ODT".to_string());
        self.dirty = false;
        Ok(())
    }

    pub fn open(path: &PathBuf) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| "DOCUMENT.ODT".to_string());
        let mut d = if bytes.starts_with(b"PK\x03\x04") || ext == "odt" {
            let imp = crate::odf::import_odt(&name, &bytes)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
            let mut doc = imp.doc;
            doc.load_warnings = imp.warnings;
            doc
        } else {
            let text = String::from_utf8_lossy(&bytes).to_string();
            // Files written by older builds carry a small header.  An older
            // WordPerfect-style document (or any .wpd) is read as markup; other
            // plain text keeps every backslash literal.
            let markup = text.starts_with("\\#WPD1")
                || matches!(ext.as_str(), "wpd" | "wp");
            if markup {
                Self::from_markup(&name, &text)
            } else {
                Self::from_plain(&name, &text)
            }
        };
        d.path = Some(path.clone());
        d.name = name;
        d.dirty = false;
        Ok(d)
    }
}

#[allow(dead_code)]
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
    if from_style.double_underline != to_style.double_underline {
        for ch in &mut chars[start..] {
            if ch.style.double_underline == from_style.double_underline {
                ch.style.double_underline = to_style.double_underline;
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
    if from_style.superscript != to_style.superscript {
        for ch in &mut chars[start..] {
            if ch.style.superscript == from_style.superscript {
                ch.style.superscript = to_style.superscript;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.subscript != to_style.subscript {
        for ch in &mut chars[start..] {
            if ch.style.subscript == from_style.subscript {
                ch.style.subscript = to_style.subscript;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.strikeout != to_style.strikeout {
        for ch in &mut chars[start..] {
            if ch.style.strikeout == from_style.strikeout {
                ch.style.strikeout = to_style.strikeout;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.small_caps != to_style.small_caps {
        for ch in &mut chars[start..] {
            if ch.style.small_caps == from_style.small_caps {
                ch.style.small_caps = to_style.small_caps;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.redline != to_style.redline {
        for ch in &mut chars[start..] {
            if ch.style.redline == from_style.redline {
                ch.style.redline = to_style.redline;
            } else {
                break;
            }
        }
        return true;
    }
    if from_style.color != to_style.color {
        for ch in &mut chars[start..] {
            if ch.style.color == from_style.color {
                ch.style.color = to_style.color;
            } else {
                break;
            }
        }
        return true;
    }
    false
}

struct ParsedLine {
    chars: Vec<Ch>,
    align: Align,
    page_break: bool,
    indent: u16,
    right_indent: u16,
    hanging: u16,
    space_after: u8,
    style_name: Option<String>,
    outline: u8,
    column_break: bool,
    toc: u8,
    keep_together: bool,
    keep_with_next: bool,
    center_page: bool,
    hrule: bool,
    cell_shade: bool,
    cell_top_rule: bool,
    cell_bottom_rule: bool,
}

fn parse_styled_line(line: &str, decode_newline: bool) -> ParsedLine {
    let mut align = Align::Left;
    let mut page_break = false;
    let mut indent = 0u16;
    let mut right_indent = 0u16;
    let mut hanging = 0u16;
    let mut space_after = 0u8;
    let mut style_name: Option<String> = None;
    let mut outline = 0u8;
    let mut column_break = false;
    let mut toc = 0u8;
    let mut keep_together = false;
    let mut keep_with_next = false;
    let mut center_page = false;
    let hrule = false;
    let mut cell_shade = false;
    let mut cell_top_rule = false;
    let mut cell_bottom_rule = false;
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
            Some('W') => style.double_underline = true,
            Some('w') => style.double_underline = false,
            Some('A') => style.redline = true,
            Some('a') => style.redline = false,
            Some('I') => style.italic = true,
            Some('i') => style.italic = false,
            Some('E') => style.superscript = true,
            Some('e') => style.superscript = false,
            Some('D') => style.subscript = true,
            Some('d') => style.subscript = false,
            Some('K') => style.strikeout = true,
            Some('k') => style.strikeout = false,
            Some('M') => style.small_caps = true,
            Some('m') => style.small_caps = false,
            Some('-') => chars.push(Ch { c: '\u{00AD}', style }),
            Some('~') => chars.push(Ch { c: '\u{00A0}', style }),
            Some('c') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    style.color = PrintColor::from_code(&val).unwrap_or(PrintColor::Default);
                }
            }
            Some('T') => chars.push(Ch { c: '\t', style }),
            Some('X') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    if let Ok(id) = val.parse::<u32>() {
                        if id > 0 && id < (FOOTNOTE_PUA_MAX - FOOTNOTE_PUA_BASE) {
                            chars.push(Ch {
                                c: footnote_char(id),
                                style,
                            });
                        }
                    }
                }
            }
            Some('x') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    if let Ok(id) = val.parse::<u32>() {
                        if id > 0 && id < (ENDNOTE_PUA_MAX - ENDNOTE_PUA_BASE) {
                            chars.push(Ch {
                                c: endnote_char(id),
                                style,
                            });
                        }
                    }
                }
            }
            Some('Y') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut name = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        name.push(ch);
                    }
                    if !name.is_empty() {
                        style_name = Some(name);
                    }
                }
            }
            Some('C') => align = Align::Center,
            Some('R') => align = Align::Right,
            Some('L') => align = Align::Left,
            Some('J') => align = Align::Full,
            Some('P') => page_break = true,
            Some('Q') => column_break = true,
            Some('@') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        match ch {
                            's' => cell_shade = true,
                            't' => cell_top_rule = true,
                            'b' => cell_bottom_rule = true,
                            _ => {}
                        }
                    }
                }
            }
            Some('p') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        match ch {
                            'k' => keep_together = true,
                            'n' => keep_with_next = true,
                            'c' => center_page = true,
                            _ => {}
                        }
                    }
                }
            }
            Some('<') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut num = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        num.push(ch);
                    }
                    right_indent = num.parse::<u16>().unwrap_or(0);
                }
            }
            Some('O') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    outline = val.parse::<u8>().unwrap_or(0).min(3);
                }
            }
            Some('Z') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    toc = val.parse::<u8>().unwrap_or(0).min(4);
                }
            }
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
                if it.peek() == Some(&'{') {
                    it.next();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        num.push(ch);
                    }
                } else {
                    while let Some(digit) = it.peek().copied() {
                        if digit.is_ascii_digit() {
                            num.push(digit);
                            it.next();
                        } else {
                            break;
                        }
                    }
                }
                indent = num.parse::<u16>().unwrap_or(0);
            }
            Some('H') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    hanging = val.parse::<u16>().unwrap_or(0);
                }
            }
            Some('V') => {
                if it.peek() == Some(&'{') {
                    it.next();
                    let mut val = String::new();
                    while let Some(ch) = it.next() {
                        if ch == '}' {
                            break;
                        }
                        val.push(ch);
                    }
                    space_after = val.parse::<u8>().unwrap_or(0);
                }
            }
            Some('\\') => chars.push(Ch { c: '\\', style }),
            Some(other) => {
                chars.push(Ch { c: '\\', style });
                chars.push(Ch { c: other, style });
            }
            None => chars.push(Ch { c: '\\', style }),
        }
    }
    ParsedLine {
        chars,
        align,
        page_break,
        indent,
        right_indent,
        hanging,
        space_after,
        style_name,
        outline,
        column_break,
        toc,
        keep_together,
        keep_with_next,
        center_page,
        hrule,
        cell_shade,
        cell_top_rule,
        cell_bottom_rule,
    }
}

#[allow(clippy::too_many_arguments)]
fn format_styled_line(
    chars: &[Ch],
    align: Align,
    page_break: bool,
    indent: u16,
    right_indent: u16,
    hanging: u16,
    space_after: u8,
    style_name: Option<&str>,
    encode_newline: bool,
    outline: u8,
    column_break: bool,
    toc: u8,
    keep_together: bool,
    keep_with_next: bool,
    center_page: bool,
) -> String {
    let mut line = String::new();
    if page_break {
        line.push_str("\\P");
    }
    if column_break {
        line.push_str("\\Q");
    }
    if keep_together || keep_with_next || center_page {
        line.push_str("\\p{");
        if keep_together {
            line.push('k');
        }
        if keep_with_next {
            line.push('n');
        }
        if center_page {
            line.push('c');
        }
        line.push('}');
    }
    if outline > 0 {
        line.push_str(&format!("\\O{{{}}}", outline.min(3)));
    }
    if toc > 0 {
        line.push_str(&format!("\\Z{{{}}}", toc.min(4)));
    }
    if let Some(name) = style_name {
        line.push_str(&format!("\\Y{{{}}}", name));
    }
    match align {
        Align::Center => line.push_str("\\C"),
        Align::Right => line.push_str("\\R"),
        Align::Full => line.push_str("\\J"),
        Align::Left => {}
    }
    if indent > 0 {
        let needs_braces = hanging == 0
            && right_indent == 0
            && space_after == 0
            && chars
                .first()
                .is_some_and(|ch| ch.c.is_ascii_digit() && ch.style == Style::default());
        if needs_braces {
            line.push_str(&format!("\\>{{{}}}", indent));
        } else {
            line.push_str(&format!("\\>{}", indent));
        }
    }
    if right_indent > 0 {
        line.push_str(&format!("\\<{{{}}}", right_indent));
    }
    if hanging > 0 {
        line.push_str(&format!("\\H{{{}}}", hanging));
    }
    if space_after > 0 {
        line.push_str(&format!("\\V{{{}}}", space_after));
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
            if ch.style.color != cur.color {
                if ch.style.color == PrintColor::Default {
                    line.push_str("\\c{}");
                } else {
                    line.push_str(&format!("\\c{{{}}}", ch.style.color.code()));
                }
            }
            if ch.style.bold != cur.bold {
                line.push_str(if ch.style.bold { "\\B" } else { "\\b" });
            }
            if ch.style.underline != cur.underline {
                line.push_str(if ch.style.underline { "\\U" } else { "\\u" });
            }
            if ch.style.double_underline != cur.double_underline {
                line.push_str(if ch.style.double_underline { "\\W" } else { "\\w" });
            }
            if ch.style.redline != cur.redline {
                line.push_str(if ch.style.redline { "\\A" } else { "\\a" });
            }
            if ch.style.italic != cur.italic {
                line.push_str(if ch.style.italic { "\\I" } else { "\\i" });
            }
            if ch.style.superscript != cur.superscript {
                line.push_str(if ch.style.superscript { "\\E" } else { "\\e" });
            }
            if ch.style.subscript != cur.subscript {
                line.push_str(if ch.style.subscript { "\\D" } else { "\\d" });
            }
            if ch.style.strikeout != cur.strikeout {
                line.push_str(if ch.style.strikeout { "\\K" } else { "\\k" });
            }
            if ch.style.small_caps != cur.small_caps {
                line.push_str(if ch.style.small_caps { "\\M" } else { "\\m" });
            }
            cur = ch.style;
        }
        if let Some(id) = footnote_id_of(ch.c) {
            line.push_str(&format!("\\X{{{}}}", id));
        } else if let Some(id) = endnote_id_of(ch.c) {
            line.push_str(&format!("\\x{{{}}}", id));
        } else if ch.c == '\u{00AD}' {
            line.push_str("\\-");
        } else if ch.c == '\u{00A0}' {
            line.push_str("\\~");
        } else if ch.c == '\t' {
            line.push_str("\\T");
        } else if ch.c == '\\' {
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
    if cur.double_underline {
        line.push_str("\\w");
    }
    if cur.redline {
        line.push_str("\\a");
    }
    if cur.italic {
        line.push_str("\\i");
    }
    if cur.superscript {
        line.push_str("\\e");
    }
    if cur.subscript {
        line.push_str("\\d");
    }
    if cur.strikeout {
        line.push_str("\\k");
    }
    if cur.small_caps {
        line.push_str("\\m");
    }
    if cur.color != PrintColor::Default {
        line.push_str("\\c{}");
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

        let odt = dir.join("round.odt");
        let mut od = Doc::from_markup("T.ODT", "\\C\\BHello\\b ODF\n");
        od.save_to(&odt).unwrap();
        let raw = std::fs::read(&odt).unwrap();
        assert!(raw.starts_with(b"PK\x03\x04"), "odt must be a ZIP archive");
        let back_od = Doc::open(&odt).unwrap();
        assert_eq!(back_od.paras[0].align, Align::Center);
        assert!(back_od.paras[0].chars[0].style.bold);
        assert_eq!(back_od.paras[0].text(), "Hello ODF");
        let _ = std::fs::remove_file(&odt);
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

    #[test]
    fn extended_char_attributes_round_trip_and_code_delete() {
        let markup = "H\\E2\\eO \\D2\\d \\Kold\\k \\MSmall Caps\\m\n";
        let mut d = Doc::from_markup("ATTR.WPD", markup);
        assert_eq!(d.paras[0].text(), "H2O 2 old Small Caps");
        assert!(d.paras[0].chars[1].style.superscript);
        assert!(d.paras[0].chars[4].style.subscript);
        assert!(d.paras[0].chars[6].style.strikeout);
        assert!(d.paras[0].chars[10].style.small_caps);
        assert!(d.paras[0].chars[15].style.small_caps);

        let saved = d.to_markup();
        assert!(saved.contains("\\E2\\e"));
        assert!(saved.contains("\\D2\\d"));
        assert!(saved.contains("\\Kold\\k"));
        assert!(saved.contains("\\MSmall Caps\\m"));
        let back = Doc::from_markup("ATTR.WPD", &saved);
        assert_eq!(back.to_markup(), saved);

        d.cursor = Pos::new(0, 6);
        assert!(d.delete_code_back());
        assert!(!d.paras[0].chars[6].style.strikeout);
    }

    #[test]
    fn headers_footers_and_page_numbering_round_trip() {
        let mut d = Doc::from_plain("HF.WPD", "Body\n");
        d.header_a = HeaderFooter {
            text: "Chapter ^B of {pages}".into(),
            align: Align::Left,
            pages: HeaderFooterPages::Odd,
        };
        d.header_b = HeaderFooter {
            text: "Even Header".into(),
            align: Align::Right,
            pages: HeaderFooterPages::Even,
        };
        d.footer_a = HeaderFooter {
            text: "Confidential".into(),
            align: Align::Center,
            pages: HeaderFooterPages::Every,
        };
        d.suppress_header_first = true;
        d.suppress_footer_first = true;
        d.page_numbering = PageNumbering {
            position: PageNumPos::AlternatingTop,
            style: PageNumStyle::LowerRoman,
            start_num: 3,
            suppress_first: true,
            format: "Page # of {pages}".into(),
        };
        assert_eq!(format_page_num(4, PageNumStyle::LowerRoman), "iv");
        assert_eq!(format_page_num(14, PageNumStyle::UpperRoman), "XIV");
        assert_eq!(format_page_num(27, PageNumStyle::LowerAlpha), "aa");
        assert_eq!(d.page_numbering.format_for_page(1, 5), "Page iv of 5");

        let saved = d.to_markup();
        let back = Doc::from_markup("HF.WPD", &saved);
        assert_eq!(back.header_a, d.header_a);
        assert_eq!(back.header_b, d.header_b);
        assert_eq!(back.footer_a, d.footer_a);
        assert_eq!(back.suppress_header_first, true);
        assert_eq!(back.suppress_footer_first, true);
        assert_eq!(back.page_numbering, d.page_numbering);
    }

    #[test]
    fn real_tab_stops_layout_and_round_trip() {
        let mut d = Doc::new("TABS.WPD");
        d.tab_stops = vec![
            TabStop { pos_in: 2.0, kind: TabKind::Decimal, leader: TabLeader::Dots },
            TabStop { pos_in: 4.5, kind: TabKind::Right, leader: TabLeader::None },
        ];
        d.insert_text("Item\t12.50\tEnd", Style::default());
        assert_eq!(d.paras[0].chars[4].c, '\t');

        let lay = layout_line_cells(&d.paras[0].chars, 0, d.paras[0].chars.len(), 0, &d.tab_stops);
        assert_eq!(lay.leaders.len(), 1);
        assert_eq!(lay.leaders[0].2, TabLeader::Dots);
        // Decimal point '.' in "12.50" (char index 7) aligns to column 20 (2.0").
        assert_eq!(lay.char_cols[7], 20);
        // Right-aligned "End" (len 3) ends at column 45 (4.5").
        let end_start = lay.char_cols[11];
        assert_eq!(end_start + 3, 45);

        let saved = d.to_markup();
        assert!(saved.contains("\\#TABS 2.00:D:. 4.50:R:N"));
        assert!(saved.contains("Item\\T12.50\\TEnd"));
        let back = Doc::from_markup("TABS.WPD", &saved);
        assert_eq!(back.tab_stops, d.tab_stops);
        assert_eq!(back.paras[0].chars[4].c, '\t');

        // Undo reverts tab stop changes.
        d.begin_action();
        d.tab_stops.clear();
        assert!(d.undo());
        assert_eq!(d.tab_stops.len(), 2);
    }

    #[test]
    fn footnotes_renumber_undo_plain_text_and_round_trip() {
        let mut d = Doc::from_plain("FN.WPD", "First second.\n");
        d.cursor = Pos::new(0, 12);
        let id2 = d.insert_footnote("Second note.".into());
        d.cursor = Pos::new(0, 5);
        let id1 = d.insert_footnote("First note.".into());
        let order = d.footnote_order();
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].0, id1);
        assert_eq!(order[1].0, id2);
        let nums = d.footnote_display_numbers();
        assert_eq!(nums.get(&id1).map(|s| s.as_str()), Some("1"));
        assert_eq!(nums.get(&id2).map(|s| s.as_str()), Some("2"));
        assert_eq!(d.word_count(), 2, "PUA footnote anchors must not count as words");

        let plain = d.plain_text();
        assert!(plain.contains("First[1] second[2]."));
        assert!(plain.contains("1. First note."));
        assert!(plain.contains("2. Second note."));

        let saved = d.to_markup();
        assert!(saved.contains("\\#FN id="));
        assert!(saved.contains("\\X{"));
        let back = Doc::from_markup("FN.WPD", &saved);
        assert_eq!(back.footnotes.len(), 2);
        assert_eq!(back.footnote_order().len(), 2);

        d.begin_action();
        assert!(d.delete_footnote(id1));
        assert_eq!(d.footnote_order().len(), 1);
        assert_eq!(d.footnote_display_numbers().get(&id2).map(|s| s.as_str()), Some("1"));
        assert!(d.undo());
        assert_eq!(d.footnote_order().len(), 2);
    }

    #[test]
    fn styles_apply_live_edit_rename_enter_reset_and_round_trip() {
        let mut d = Doc::from_plain("STY.WPD", "Chapter One\n");
        d.apply_style("Heading 1");
        assert_eq!(d.paras[0].style_name.as_deref(), Some("Heading 1"));
        assert!(d.para_base_style(0).bold);
        assert_eq!(d.para_base_style(0).size, Some(16));

        // Pressing Enter after a heading resets next paragraph to Normal.
        d.cursor = Pos::new(0, d.paras[0].chars.len());
        d.split_paragraph();
        assert_eq!(d.paras[1].style_name, None);

        // Live edit + rename updates referencing paragraph.
        let mut edited = d.find_style("Heading 1").unwrap().clone();
        edited.name = "Chapter Head".into();
        edited.italic = true;
        edited.size = Some(20);
        d.upsert_style(Some("Heading 1"), edited);
        assert_eq!(d.paras[0].style_name.as_deref(), Some("Chapter Head"));
        assert!(d.para_base_style(0).italic);
        assert_eq!(d.para_base_style(0).size, Some(20));

        // Round-trip preserves custom style and paragraph linkage.
        let saved = d.to_markup();
        assert!(saved.contains("\\#STYLE "));
        assert!(saved.contains("\\Y{Chapter Head}"));
        let back = Doc::from_markup("STY.WPD", &saved);
        assert_eq!(back.paras[0].style_name.as_deref(), Some("Chapter Head"));
        assert_eq!(back.para_base_style(0).size, Some(20));

        // Delete code at cursor 0 clears style.
        d.cursor = Pos::new(0, 0);
        assert!(d.delete_code_back());
        assert_eq!(d.paras[0].style_name, None);

        // Re-apply and delete style definition clears reference.
        d.apply_style("Chapter Head");
        assert!(d.delete_style("Chapter Head"));
        assert_eq!(d.paras[0].style_name, None);
    }

    #[test]
    fn outline_numbering_renumbers_inherits_and_round_trips() {
        let mut d = Doc::from_plain("OUT.WPD", "One\nSub\nSub two\nTwo\nNew sub\nDeep\n");
        d.paras[0].outline = 1;
        d.paras[1].outline = 2;
        d.paras[2].outline = 2;
        d.paras[3].outline = 1;
        d.paras[4].outline = 2;
        d.paras[5].outline = 3;
        let labels = d.outline_labels();
        let texts: Vec<_> = labels
            .iter()
            .map(|l| l.as_ref().map(|(_, s)| s.as_str()))
            .collect();
        assert_eq!(
            texts,
            vec![
                Some("1."),
                Some("a."),
                Some("b."),
                Some("2."),
                Some("a."),
                Some("i.")
            ]
        );
        assert!(d.display_indent(0) > d.effective_indent(0));

        d.columns = 2;
        d.column_rule = true;
        d.paras[3].column_break = true;
        d.paras[1].toc = 2;
        let saved = d.to_markup();
        assert!(saved.contains("\\#COLUMNS 2 rule=1"), "{saved}");
        assert!(saved.contains("\\O{1}"), "{saved}");
        assert!(saved.contains("\\O{2}"), "{saved}");
        assert!(saved.contains("\\O{3}"), "{saved}");
        assert!(saved.contains("\\Q"), "{saved}");
        assert!(saved.contains("\\Z{2}"), "{saved}");
        let back = Doc::from_markup("OUT.WPD", &saved);
        assert_eq!(back.columns, 2);
        assert!(back.column_rule);
        assert_eq!(back.paras[0].outline, 1);
        assert_eq!(back.paras[5].outline, 3);
        assert!(back.paras[3].column_break);
        assert_eq!(back.paras[1].toc, 2);
        assert_eq!(back.to_markup(), saved);
    }

    #[test]
    fn outline_continues_on_enter_and_renumbers_after_insert() {
        let mut d = Doc::from_plain("OUT.WPD", "First\nSecond\n");
        d.paras[0].outline = 1;
        d.paras[1].outline = 1;
        d.cursor = Pos::new(0, d.paras[0].chars.len());
        d.split_paragraph();
        assert_eq!(d.paras[1].outline, 1, "Enter inherits outline level");
        d.cursor = Pos::new(1, 0);
        d.insert_text("Inserted", Style::default());
        let labels: Vec<String> = d
            .outline_labels()
            .into_iter()
            .flatten()
            .map(|(_, s)| s)
            .collect();
        assert_eq!(labels, vec!["1.", "2.", "3."]);
        d.cursor = Pos::new(1, 0);
        d.insert_column_break();
        assert!(d.paras[1].column_break);
    }

    #[test]
    fn toc_insert_update_removes_entries_and_round_trips() {
        let mut d = Doc::from_plain(
            "TOC.ODT",
            "Introduction\nBody text.\nDetails\nMore body.\n",
        );
        d.paras[0].style_name = Some("Heading 1".into());
        d.paras[2].style_name = Some("Heading 2".into());
        let headings = d.toc_headings();
        assert_eq!(headings.len(), 2);
        assert_eq!(headings[0].1, 1);
        assert_eq!(headings[1].1, 2);
        assert_eq!(headings[1].2, "Details");

        d.ensure_toc_tab_stop();
        assert!(d.tab_stops.iter().any(|t| {
            (t.pos_in - 7.0).abs() < 0.02 && t.kind == TabKind::Right && t.leader == TabLeader::Dots
        }));
        let (entries, heading_indices) = d.insert_toc_block("Contents", &headings, 0);
        assert_eq!(entries.len(), 2);
        assert_eq!(d.paras[0].text(), "Contents");
        assert_eq!(d.paras[0].toc, 1);
        assert_eq!(d.paras[1].toc, 2);
        assert_eq!(d.paras[2].toc, 3);
        assert!(d.paras[1].text().contains('\t'));
        assert!(d.paras[1].text().starts_with("Introduction\t"));
        assert_eq!(heading_indices, vec![3, 5]);
        d.set_toc_page(entries[0], 1);
        d.set_toc_page(entries[1], 2);
        assert!(d.paras[1].text().ends_with("\t1"));
        assert!(d.paras[2].text().ends_with("\t2"));

        let removed_at = d.remove_toc();
        assert_eq!(removed_at, Some(0));
        assert!(d.paras.iter().all(|p| p.toc == 0));
        assert_eq!(d.toc_headings().len(), 2);

        // Round-trip TOC paragraphs in the internal format.
        let headings2 = d.toc_headings();
        let (entries2, _) = d.insert_toc_block("Contents", &headings2, 0);
        d.set_toc_page(entries2[0], 1);
        let saved = d.to_markup();
        let back = Doc::from_markup("TOC.ODT", &saved);
        assert_eq!(back.paras[0].toc, 1);
        assert_eq!(back.paras[1].toc, 2);
        assert!(back.paras[1].text().ends_with("\t1"));
    }

    #[test]
    fn phase1_phase3_model_fields_round_trip_in_wpd() {
        let mut d = Doc::new("FULL.WPD");
        d.hyphenation = true;
        d.endnote_opts = EndnoteOptions {
            start_num: 3,
            style: PageNumStyle::UpperRoman,
            heading: "Notes".to_string(),
            new_page: false,
        };
        let fancy = Style {
            double_underline: true,
            redline: true,
            color: PrintColor::Navy,
            ..Style::default()
        };
        d.insert_text("Fancy", fancy);
        d.insert_text("\u{00A0}", Style::default());
        d.insert_text("auto\u{00AD}hyphen", Style::default());
        let eid = d.insert_endnote("First endnote text.".into());
        assert_eq!(eid, 1);
        d.paras[0].right_indent = 5;
        d.paras[0].keep_together = true;
        d.paras[0].keep_with_next = true;
        d.paras[0].center_page = true;
        d.paras[0].section = Some(SectionBreak {
            paper_size: Some(PaperSize::Legal),
            landscape: Some(true),
            margins: Some(Margins {
                top: 0.5,
                bottom: 0.5,
                left: 1.0,
                right: 1.0,
            }),
            spacing: Some(150),
            columns: Some(2),
            column_rule: Some(true),
            center_page: Some(true),
        });
        d.styles[0].double_underline = true;
        d.styles[0].redline = true;
        d.styles[0].color = PrintColor::Burgundy;

        assert_eq!(d.word_count(), 2); // endnote anchor excluded
        let plain = d.plain_text();
        assert!(plain.contains("[III]"), "plain text missing endnote label: {plain}");
        assert!(plain.contains("Notes\nIII. First endnote text."), "{plain}");
        assert!(!plain.contains('\u{00AD}'), "soft hyphen leaked into plain_text");

        let saved = d.to_markup();
        let mut back = Doc::from_markup("FULL.WPD", &saved);
        assert!(back.hyphenation);
        assert_eq!(back.endnote_opts, d.endnote_opts);
        assert_eq!(back.endnotes, d.endnotes);
        assert_eq!(back.paras[0].chars[0].style.double_underline, true);
        assert_eq!(back.paras[0].chars[0].style.redline, true);
        assert_eq!(back.paras[0].chars[0].style.color, PrintColor::Navy);
        assert!(back.paras[0].chars.iter().any(|c| c.c == '\u{00A0}'));
        assert!(back.paras[0].chars.iter().any(|c| c.c == '\u{00AD}'));
        assert_eq!(back.paras[0].right_indent, 5);
        assert!(back.paras[0].keep_together);
        assert!(back.paras[0].keep_with_next);
        assert!(back.paras[0].center_page);
        assert_eq!(back.paras[0].section, d.paras[0].section);
        assert_eq!(back.styles[0].double_underline, true);
        assert_eq!(back.styles[0].redline, true);
        assert_eq!(back.styles[0].color, PrintColor::Burgundy);

        // Pruning removes orphaned endnotes when anchor is deleted.
        back.delete_range(Pos::new(0, 0), back.para_end_pos(0));
        assert!(back.endnotes.is_empty());
    }

    #[test]
    fn auto_fractions_boundaries_and_undo() {
        let mut d = Doc::new("FRAC.WPD");
        for (input, expect_char) in [
            ("1/3", Some('⅓')),
            ("1 1/2", Some('½')),
            ("(3/4)", None), // cursor after ')', not after fraction
            ("1/10", Some('⅒')),
            ("11/2", None),
            ("2026/1/2", None),
            ("3.1/2", None),
            ("a1/2", None),
        ] {
            d.paras = vec![Para::default()];
            d.cursor = Pos::default();
            d.insert_text(input, Style::default());
            let replaced = d.try_auto_fraction_at_cursor();
            assert_eq!(replaced, expect_char.is_some(), "input={input}");
            if let Some(ch) = expect_char {
                assert!(d.paras[0].text().ends_with(ch), "input={input} got {}", d.paras[0].text());
                assert!(d.undo(), "undo should revert {input}");
                assert_eq!(d.paras[0].text(), input);
            }
        }
        // Code style and Courier font skip auto-fraction conversion.
        d.paras = vec![Para {
            style_name: Some("Code".into()),
            ..Para::default()
        }];
        d.cursor = Pos::default();
        d.insert_text("1/3", Style::default());
        assert!(!d.try_auto_fraction_at_cursor());

        d.paras = vec![Para::default()];
        d.cursor = Pos::default();
        let courier = crate::theme::urw_index("Courier").unwrap();
        d.insert_text("1/3", Style { font: Some(courier), ..Style::default() });
        assert!(!d.try_auto_fraction_at_cursor());

        // Double-indent, outdent, and block protect.
        d.paras = vec![Para::default(), Para::default()];
        d.cursor = Pos::new(0, 0);
        d.double_indent_paragraph();
        assert_eq!(d.paras[0].indent, 5);
        assert_eq!(d.paras[0].right_indent, 5);
        d.decrease_indent();
        assert_eq!(d.paras[0].indent, 0);
        assert_eq!(d.paras[0].right_indent, 0);
        d.block = Some((Pos::new(0, 0), Pos::new(1, 0)));
        assert!(d.toggle_block_protect());
        assert!(d.paras[0].keep_together && d.paras[0].keep_with_next && d.paras[1].keep_together);
    }

    #[test]
    fn style_at_pos_handles_normal_para_start_table_cell_and_empty_lines() {
        let mut d = Doc::new("S.WPD");
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        let ital = Style {
            italic: true,
            ..Style::default()
        };
        d.insert_text("Hi", bold);
        d.insert_text(" ", Style::default());
        d.insert_text("yo", ital);

        // Start of paragraph reads first char's style.
        assert!(d.style_at_pos(Pos::new(0, 0)).bold);
        // Inside/end of bold reads preceding bold char.
        assert!(d.style_at_pos(Pos::new(0, 2)).bold);
        // Right after space reads plain.
        assert_eq!(d.style_at_pos(Pos::new(0, 3)), Style::default());
        // After italic reads italic.
        assert!(d.style_at_pos(Pos::new(0, 5)).italic);

        // Multi-line table cell: line 2 starts bold after '\n'.
        d.paras.push(Para {
            table: Some(Table::new(1, 1, true, false)),
            ..Para::default()
        });
        d.cursor = Pos::cell(1, 0, 0, 0);
        d.insert_text("Top", Style::default());
        d.insert_text("\n", Style::default());
        d.insert_text("Bot", bold);
        d.insert_text("\n", Style::default());

        assert_eq!(d.style_at_pos(Pos::cell(1, 0, 0, 4)), bold);
        assert_eq!(d.style_at_pos(Pos::cell(1, 0, 0, 8)), Style::default());
        d.cursor = Pos::cell(1, 0, 0, 8);
        assert!(d.is_empty_line_at_cursor());
        d.cursor = Pos::cell(1, 0, 0, 5);
        assert!(!d.is_empty_line_at_cursor());
    }

    #[test]
    fn delete_inline_attr_code_handles_paired_font_and_color_codes() {
        let mut d = Doc::new("DEL.WPD");
        let helv = crate::theme::urw_index("Helvetica").unwrap();
        let both = Style {
            bold: true,
            italic: true,
            font: Some(helv),
            size: Some(18),
            color: PrintColor::Red,
            ..Style::default()
        };
        d.insert_text("ab", Style::default());
        d.insert_text("cd", both);
        d.insert_text("ef", Style::default());

        // Delete [Bold On] at pos 2 removes bold only, keeping italic/font/size/color.
        assert!(d.delete_inline_attr_code(Pos::new(0, 2), StyleAttr::Bold, true));
        assert!(!d.paras[0].chars[2].style.bold);
        assert!(!d.paras[0].chars[3].style.bold);
        assert!(d.paras[0].chars[2].style.italic);
        assert_eq!(d.paras[0].chars[2].style.font, Some(helv));
        assert_eq!(d.paras[0].chars[2].style.color, PrintColor::Red);

        // Delete [Ital Off] at pos 4 walks backward and removes italic across run.
        assert!(d.delete_inline_attr_code(Pos::new(0, 4), StyleAttr::Italic, false));
        assert!(!d.paras[0].chars[2].style.italic);
        assert!(!d.paras[0].chars[3].style.italic);
        assert_eq!(d.paras[0].chars[2].style.size, Some(18));

        // Delete [Font:...] at pos 2 reverts font and size to preceding char (None, None).
        assert!(d.delete_inline_attr_code(Pos::new(0, 2), StyleAttr::FontAndSize, true));
        assert_eq!(d.paras[0].chars[2].style.font, None);
        assert_eq!(d.paras[0].chars[3].style.size, None);
        assert_eq!(d.paras[0].chars[2].style.color, PrintColor::Red);

        // Delete [Color:Red] at pos 2 reverts color to preceding char (Default).
        assert!(d.delete_inline_attr_code(Pos::new(0, 2), StyleAttr::Color, true));
        assert_eq!(d.paras[0].chars[2].style.color, PrintColor::Default);
        assert_eq!(d.paras[0].chars[3].style.color, PrintColor::Default);
    }

    #[test]
    fn selected_paras_handles_inline_full_multi_and_table_cells() {
        let mut d = Doc::new("SEL.WPD");
        let bold = Style { bold: true, ..Style::default() };
        d.insert_text("Hello", bold);
        d.paras[0].align = Align::Center;
        d.split_paragraph();
        d.insert_text("World", Style::default());

        // Inline slice drops paragraph alignment.
        d.block = Some((Pos::new(0, 1), Pos::new(0, 4)));
        let inline = d.selected_paras().unwrap();
        assert_eq!(inline.len(), 1);
        assert_eq!(inline[0].text(), "ell");
        assert!(inline[0].chars[0].style.bold);
        assert_eq!(inline[0].align, Align::Left);

        // Full single paragraph keeps alignment.
        d.block = Some((Pos::new(0, 0), Pos::new(0, 5)));
        let full = d.selected_paras().unwrap();
        assert_eq!(full[0].align, Align::Center);

        // Multi-paragraph selection slices start and end cleanly.
        d.block = Some((Pos::new(0, 2), Pos::new(1, 3)));
        let multi = d.selected_paras().unwrap();
        assert_eq!(multi.len(), 2);
        assert_eq!(multi[0].text(), "llo");
        assert_eq!(multi[1].text(), "Wor");

        // Single table cell with embedded newline splits into separate paragraphs.
        let mut dt = Doc::new("SELTBL.WPD");
        dt.insert_table(1, 1, true, false);
        dt.insert_text("A\nB", bold);
        dt.block = Some((Pos::cell(0, 0, 0, 0), Pos::cell(0, 0, 0, 3)));
        let cell_ps = dt.selected_paras().unwrap();
        assert_eq!(cell_ps.len(), 2);
        assert_eq!(cell_ps[0].text(), "A");
        assert!(cell_ps[0].chars[0].style.bold);
        assert_eq!(cell_ps[1].text(), "B");
    }

    #[test]
    fn hrule_round_trips_and_deletes_cleanly() {
        let mut d = Doc::new("HR.WPD");
        d.insert_text("Before", Style::default());
        assert!(d.insert_horizontal_rule());
        assert!(d.paras[1].hrule);
        assert!(d.paras[1].text().contains('─'));
        d.insert_text("After", Style::default());

        let markup = d.to_markup();
        assert!(markup.contains("\\#HRULE"));
        let back = Doc::from_markup("HR.WPD", &markup);
        assert_eq!(back.paras.len(), 3);
        assert_eq!(back.paras[0].text(), "Before");
        assert!(back.paras[1].hrule);
        assert_eq!(back.paras[2].text(), "After");

        // Backspace at start of "After" removes the rule without merging text into an hrule para.
        let mut d2 = back;
        d2.cursor = Pos::new(2, 0);
        d2.backspace();
        assert_eq!(d2.paras.len(), 2);
        assert!(!d2.paras[1].hrule);
        assert_eq!(d2.paras[1].text(), "After");

        // delete_forward on an hrule clears the rule cleanly.
        assert!(d2.insert_horizontal_rule());
        d2.cursor = Pos::new(2, 0);
        d2.delete_forward();
        assert!(!d2.paras[2].hrule);
    }

    #[test]
    fn table_styling_round_trips_in_wpd() {
        let mut d = Doc::new("TBLSTYLE.WPD");
        d.insert_table(2, 2, true, true);
        d.table_set_border_style(true, true, true);
        assert!(d.table_toggle_header_shade());
        d.cursor = Pos::cell(0, 1, 0, 0);
        assert!(d.table_toggle_row_shade());
        assert_eq!(d.table_cycle_row_rules(1), 1); // Top
        assert_eq!(d.table_cycle_row_rules(2), 3); // Top + Bottom

        let markup = d.to_markup();
        assert!(markup.contains("honly=1"));
        assert!(markup.contains("hshade=1"));
        assert!(markup.contains("\\@{stb}"));

        let back = Doc::from_markup("TBLSTYLE.WPD", &markup);
        let t = back.paras[0].table.as_ref().unwrap();
        assert!(t.borders);
        assert!(t.header_rule);
        assert!(t.horizontal_only);
        assert!(t.header_shade);
        assert!(t.rows[1][0].shade);
        assert!(t.rows[1][0].top_rule);
        assert!(t.rows[1][0].bottom_rule);
    }
}