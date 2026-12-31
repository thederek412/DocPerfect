//! The application: classic terminal-style chrome, editing, menus, dialogs,
//! spell checking, print preview and the screenshot mode.

use crate::dict::{self, Dictionary, Miss};
use crate::macros::{self, Macro, MacroEvent};
use crate::model::{
    self, Align, Ch, Doc, DocStyle, FootnoteRule, HeaderFooterPages, PageNumPos, PageNumStyle,
    Pos, Style, TabKind, TabLeader, TabStop, Table,
};
use crate::preview::{self, Preview};
use crate::theme::{self, Palette, PALETTES};
use eframe::egui::{
    self, Align2, Color32, FontId, Id, Key, Modifiers, Pos2, Rect, Sense, Stroke, Vec2,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};


mod dialogs;
mod editor;
mod input;
mod menus;
mod reveal_codes;
mod templates;
#[cfg(test)]
mod tests;

use dialogs::*;
use menus::*;
use reveal_codes::*;


// ---------------------------------------------------------------------------
// Overlay state
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileMode {
    Open,
    Save,
}

struct PromptState {
    kind: PromptKind,
    label: String,
    text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PromptKind {
    SaveAs,
    Find,
    FindBack,
    TextOut,
    PrintPdf,
    DocFolder,
    GoToPage,
    MacroName,
    SaveTemplate,
}

#[derive(Clone)]
struct Entry {
    name: String,
    dir: bool,
    size: u64,
    modified: String,
}

struct FileState {
    mode: FileMode,
    dir: PathBuf,
    entries: Vec<Entry>,
    sel: usize,
    scroll: usize,
    name: String,
    message: String,
}

struct SpellState {
    list: Vec<Miss>,
    idx: usize,
    sugg: Vec<String>,
    sel: usize,
    message: String,
    total: usize,
}

/// One word's correction list, opened from the word under the cursor or by
/// right-clicking a marked word. The popup can be driven entirely from the
/// keyboard: number keys replace, Enter changes, I ignores, A adds.
struct FixState {
    miss: Miss,
    sugg: Vec<String>,
    sel: usize,
}

struct ThState {
    query: String,
    results: Vec<String>,
    sel: usize,
    edited: bool,
    word_para: usize,
    word_row: usize,
    word_col: usize,
    word_start: usize,
    word_end: usize,
    original: String,
}

#[derive(Clone, Copy)]
struct TableCreateState {
    cols: usize,
    rows: usize,
    borders: bool,
    header_rule: bool,
    sel: usize,
}

struct ReplaceState {
    find: String,
    replace: String,
    field: u8,
    message: String,
}

struct FontState {
    sel: usize,
    scroll: usize,
    query: String,
    size: u8,
    orig_size: u8,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintFocus {
    List,
    Copies,
    Pages,
    Duplex,
    Source,
}

struct PrintState {
    printers: Vec<crate::printing::Printer>,
    /// Index into `printers`; one past the end means Save as PDF file.
    sel: usize,
    scroll: usize,
    copies: String,
    pages: String,
    duplex_idx: usize,
    source_idx: usize,
    focus: PrintFocus,
    message: String,
    message_error: bool,
    total_pages: usize,
    /// Return here when the dialog was opened from Print Preview.
    origin_preview: Option<usize>,
    loading: bool,
}

/// How many rows one PageUp/PageDown moves. The chooser recalculates the
/// number of rows that actually fit when it draws.
const FONT_VISIBLE: usize = 9;

/// The point sizes offered beside the face preview.
const FONT_SIZES: [u8; 9] = [9, 10, 11, 12, 14, 16, 18, 24, 36];

/// Faces whose names or attributes contain every word typed in the search
/// box. Matching "bold narrow" finds the Helvetica Narrow bold faces.
fn filtered_fonts(query: &str) -> Vec<usize> {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|w| w.to_ascii_lowercase())
        .collect();
    (0..theme::URW_FACES.len())
        .filter(|&i| {
            if words.is_empty() {
                return true;
            }
            let face = &theme::URW_FACES[i];
            let hay = format!(
                "{} {} {} {} {}",
                face.wp_name,
                face.ps_name,
                face.family,
                if face.mono { "fixed pitch monospace" } else { "proportional" },
                match (face.bold, face.italic) {
                    (true, true) => "bold italic",
                    (true, false) => "bold",
                    (false, true) => "italic",
                    (false, false) => "roman regular book",
                }
            )
            .to_ascii_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

struct HeaderFooterState {
    slot: usize, // 0=Header A, 1=Header B, 2=Footer A, 3=Footer B
    sel: usize,  // 0=Slot, 1=Pages, 2=Align, 3=Text, 4=Suppress Hdr P1, 5=Suppress Ftr P1
    snap_taken: bool,
}

struct PageNumState {
    sel: usize, // 0=Position, 1=Style, 2=Start#, 3=Suppress P1, 4=Format
    start_text: String,
    snap_taken: bool,
}

struct TabSetState {
    stops: Vec<TabStop>,
    sel: usize,
    scroll: usize,
}

enum FootnoteMode {
    Edit {
        id: Option<u32>,
        display_num: String,
        text: String,
    },
    List {
        sel: usize,
    },
}

struct FootnoteState {
    mode: FootnoteMode,
}

enum StylesMode {
    List {
        sel: usize,
    },
    Edit {
        orig_name: Option<String>,
        draft: DocStyle,
        sel: usize,
    },
}

struct StylesState {
    mode: StylesMode,
}

struct TocState {
    title: String,
}

struct MacroState {
    names: Vec<String>,
    sel: usize,
    message: String,
}

struct DingbatState {
    sel: usize,
    typed: String,
    message: String,
}

struct SectionLayoutState {
    sel: usize,
    draft: model::SectionBreak,
}

enum EndnoteMode {
    Edit {
        id: Option<u32>,
        display_num: String,
        text: String,
    },
    List {
        sel: usize,
        editing_heading: bool,
    },
}

struct EndnoteState {
    mode: EndnoteMode,
}

struct SpecialCharState {
    cat: usize,
    sel: usize,
    typed: String,
    message: String,
}

enum Overlay {
    None,
    Splash,
    Prompt(PromptState),
    Files(FileState),
    Help(usize),
    Preview(usize),
    Print(PrintState),
    Spell(SpellState),
    SpellFix(FixState),
    Thesaurus(ThState),
    PageSetup(usize),
    Setup(usize),
    Summary,
    About,
    Replace(ReplaceState),
    Fonts(FontState),
    TableCreate(TableCreateState),
    TableEdit(usize),
    HeaderFooter(HeaderFooterState),
    PageNumber(PageNumState),
    TabSet(TabSetState),
    Footnote(FootnoteState),
    Endnote(EndnoteState),
    ParaFormat(usize),
    SectionLayout(SectionLayoutState),
    PrintColor(usize),
    Styles(StylesState),
    Columns(usize),
    TableOfContents(TocState),
    Macros(MacroState),
    Dingbat(DingbatState),
    SpecialChar(SpecialCharState),
    Recent(usize),
    Templates(usize),
    ConfirmExit(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiMode {
    Normal,
    Splash,
    Menu,
    Prompt,
    Files,
    Help,
    Preview,
    Print,
    Spell,
    SpellFix,
    Thesaurus,
    PageSetup,
    Setup,
    Summary,
    About,
    Replace,
    Fonts,
    TableCreate,
    TableEdit,
    HeaderFooter,
    PageNumber,
    TabSet,
    Footnote,
    Endnote,
    ParaFormat,
    SectionLayout,
    PrintColor,
    Styles,
    Columns,
    TableOfContents,
    Macros,
    Dingbat,
    SpecialChar,
    Recent,
    Templates,
    ConfirmExit,
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum VLineKind {
    Text { start: usize, end: usize },
    HRule,
    TableTop,
    TableRow { row: usize, sub: usize },
    TableSep { row: usize, header: bool },
    TableBottom,
}

#[derive(Clone, Copy)]
struct VLine {
    para: usize,
    kind: VLineKind,
}

fn table_col_chars(table: &model::Table, content_cols: usize) -> Vec<usize> {
    let n = table.cols.max(1);
    let borders = n + 1;
    let avail = content_cols.saturating_sub(borders).max(n);
    let w_sum: f32 = table
        .col_widths
        .iter()
        .map(|&w| w as f32)
        .sum::<f32>()
        .max(1.0);
    let mut out: Vec<usize> = (0..n)
        .map(|c| {
            let wt = table.col_widths.get(c).copied().unwrap_or(100) as f32;
            ((avail as f32 * (wt / w_sum)).floor() as usize).max(1)
        })
        .collect();
    let total: usize = out.iter().sum();
    if total < avail {
        let mut rem = avail - total;
        let mut idx = 0;
        while rem > 0 {
            out[idx % n] += 1;
            idx += 1;
            rem -= 1;
        }
    } else if total > avail {
        let mut over = total - avail;
        while over > 0 {
            if let Some((idx, _)) = out
                .iter()
                .enumerate()
                .filter(|(_, &w)| w > 1)
                .max_by_key(|(_, &w)| w)
            {
                out[idx] -= 1;
                over -= 1;
            } else {
                break;
            }
        }
    }
    out
}

fn cell_pad(col_w: usize) -> usize {
    if col_w >= 6 { 1 } else { 0 }
}

/// Returns `(start_col, cell_w, inner_w)` for each column inside the table grid.
fn table_col_offsets(col_chars: &[usize]) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::with_capacity(col_chars.len());
    let mut col_x = 1usize; // skip left outer border
    for &w in col_chars {
        let pad = cell_pad(w);
        let inner = w.saturating_sub(pad * 2).max(1);
        out.push((col_x, w, inner));
        col_x += w + 1; // +1 for the divider border
    }
    out
}

fn layout_doc(doc: &Doc, cols: usize) -> Vec<VLine> {
    let mut out = Vec::new();
    let outline_labels = doc.outline_labels();
    for (pi, p) in doc.paras.iter().enumerate() {
        if let Some(table) = &p.table {
            let col_chars = table_col_chars(table, cols);
            let offsets = table_col_offsets(&col_chars);
            out.push(VLine {
                para: pi,
                kind: VLineKind::TableTop,
            });
            for (ri, row) in table.rows.iter().enumerate() {
                let max_sub = row
                    .iter()
                    .enumerate()
                    .map(|(ci, cell)| {
                        let inner_w = offsets.get(ci).map(|o| o.2).unwrap_or(4);
                        crate::model::wrap_cell_ranges(&cell.chars, inner_w).len()
                    })
                    .max()
                    .unwrap_or(1)
                    .max(1);
                for sub in 0..max_sub {
                    out.push(VLine {
                        para: pi,
                        kind: VLineKind::TableRow { row: ri, sub },
                    });
                }
                if ri + 1 < table.rows.len() {
                    out.push(VLine {
                        para: pi,
                        kind: VLineKind::TableSep {
                            row: ri,
                            header: table.header_rule && ri == 0,
                        },
                    });
                }
            }
            out.push(VLine {
                para: pi,
                kind: VLineKind::TableBottom,
            });
        } else if p.hrule && p.chars.is_empty() {
            out.push(VLine {
                para: pi,
                kind: VLineKind::HRule,
            });
        } else {
            let extra = outline_labels
                .get(pi)
                .and_then(|l| l.as_ref())
                .map(|(lvl, lbl)| {
                    ((lvl.saturating_sub(1)) as u16) * 2
                        + lbl.chars().count() as u16
                        + 1
                })
                .unwrap_or(0);
            let eff_indent = doc.effective_indent(pi).saturating_add(extra);
            let eff_cols = cols.saturating_sub(p.right_indent as usize).max(12);
            for (start, end) in crate::model::wrap_ranges_with_tabs(
                &p.chars,
                eff_indent,
                p.hanging,
                eff_cols,
                &doc.tab_stops,
            ) {
                out.push(VLine {
                    para: pi,
                    kind: VLineKind::Text { start, end },
                });
            }
        }
    }
    if out.is_empty() {
        out.push(VLine {
            para: 0,
            kind: VLineKind::Text { start: 0, end: 0 },
        });
    }
    out
}

/// Draw text on a fixed character grid. This is what gives the screen its
/// terminal look even though the font is an ordinary outline font.
fn paint_cells(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    text: &str,
    font: &FontId,
    color: Color32,
    cell_w: f32,
) {
    for (i, ch) in text.chars().enumerate() {
        painter.text(
            Pos2::new(x + i as f32 * cell_w, y),
            Align2::LEFT_TOP,
            ch,
            font.clone(),
            color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_cells_hotkey(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    text: &str,
    hotkey: usize,
    font: &FontId,
    color: Color32,
    hotkey_color: Color32,
    cell_w: f32,
) {
    let mut hk_font = font.clone();
    hk_font.family = theme::mono_family(Style {
        bold: true,
        ..Style::default()
    });
    for (i, ch) in text.chars().enumerate() {
        let is_hk = i == hotkey;
        painter.text(
            Pos2::new(x + i as f32 * cell_w, y),
            Align2::LEFT_TOP,
            ch,
            if is_hk { hk_font.clone() } else { font.clone() },
            if is_hk { hotkey_color } else { color },
        );
    }
}

fn subline_for_cell_offset(ranges: &[(usize, usize)], c: usize) -> usize {
    let mut fallback = 0usize;
    for (sub, &(start, end)) in ranges.iter().enumerate() {
        fallback = sub;
        if c >= start && c < end {
            return sub;
        }
        if c == end {
            if let Some(&(next_s, _)) = ranges.get(sub + 1) {
                if next_s == c {
                    continue;
                }
            }
            return sub;
        }
    }
    fallback
}

fn line_for_pos(doc: &Doc, lines: &[VLine], cols: usize, pos: Pos) -> usize {
    if let Some(table) = doc.paras.get(pos.p).and_then(|p| p.table.as_ref()) {
        let col_chars = table_col_chars(table, cols);
        let offsets = table_col_offsets(&col_chars);
        let r = pos.row.min(table.rows.len().saturating_sub(1));
        let col = pos.col.min(table.cols.saturating_sub(1));
        let inner_w = offsets.get(col).map(|o| o.2).unwrap_or(4);
        let ranges = crate::model::wrap_cell_ranges(&table.rows[r][col].chars, inner_w);
        let target_sub = subline_for_cell_offset(&ranges, pos.c);
        let mut fallback = 0usize;
        for (i, l) in lines.iter().enumerate() {
            if l.para != pos.p {
                continue;
            }
            if let VLineKind::TableRow { row, sub } = l.kind {
                if row == r {
                    fallback = i;
                    if sub == target_sub {
                        return i;
                    }
                }
            }
        }
        return fallback;
    }

    let mut fallback = 0;
    for (i, l) in lines.iter().enumerate() {
        if l.para != pos.p {
            continue;
        }
        fallback = i;
        if let VLineKind::Text { start, end } = l.kind {
            if pos.c >= start && pos.c < end {
                return i;
            }
            if pos.c == end {
                if let Some(next) = lines.get(i + 1) {
                    if next.para == pos.p {
                        if let VLineKind::Text { start: ns, .. } = next.kind {
                            if ns == pos.c {
                                continue;
                            }
                        }
                    }
                }
                return i;
            }
        }
    }
    fallback
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn date_parts(secs: u64) -> (i32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let (y, m, d) = civil_from_days(days);
    let in_day = secs % 86_400;
    (y, m, d, (in_day / 3600) as u32, ((in_day % 3600) / 60) as u32)
}

fn date_long() -> String {
    let (y, m, d, _, _) = date_parts(now_secs());
    format!("{} {}, {}", MONTHS[(m - 1) as usize], d, y)
}

fn time_string() -> String {
    let (_, _, _, h, m) = date_parts(now_secs());
    let (h12, ap) = if h == 0 {
        (12, "AM")
    } else if h < 12 {
        (h, "AM")
    } else if h == 12 {
        (12, "PM")
    } else {
        (h - 12, "PM")
    };
    format!("{}:{:02} {}", h12, m, ap)
}

fn date_short(secs: u64) -> String {
    let (y, m, d, h, mi) = date_parts(secs);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, h, mi)
}

fn home_dir() -> PathBuf {
    std::env::var("HOME")
        .ok()
        .or_else(|| std::env::var("USERPROFILE").ok())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn config_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("docperfect");
        }
    }
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("docperfect");
        }
    }
    home_dir().join(".config").join("docperfect")
}

fn load_recent_files(cfg_dir: &Path) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(cfg_dir.join("recent.txt")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() {
            continue;
        }
        let p = PathBuf::from(s);
        if !out.contains(&p) {
            out.push(p);
        }
        if out.len() >= 8 {
            break;
        }
    }
    out
}

fn short_path(path: &Path) -> String {
    let home = home_dir();
    if let Ok(rest) = path.strip_prefix(&home) {
        return format!("~/{}", rest.display());
    }
    path.display().to_string()
}

fn make_palette(idx: usize) -> Palette {
    PALETTES[idx.min(PALETTES.len() - 1)]
}

/// Read the remembered colour scheme. New settings store the palette name;
/// older ones stored an index in the previous order (Terminal first, Blue
/// second). Both the old default and the old Blue choice now mean the
/// WordPerfect blue screen the person asked for.
fn theme_from_setting(value: &str) -> Option<usize> {
    let value = value.trim();
    if let Ok(old) = value.parse::<usize>() {
        return Some(match old {
            0 | 1 => theme::DEFAULT_THEME,
            n => n.min(PALETTES.len() - 1),
        });
    }
    PALETTES
        .iter()
        .position(|palette| palette.name.eq_ignore_ascii_case(value))
}

fn current_word(doc: &Doc, pos: Pos) -> (usize, usize, String) {
    let chars = doc.chars_at(pos);
    let mut start = pos.c.min(chars.len());
    if start > 0 && (start == chars.len() || !crate::dict::is_word_char(chars[start].c)) {
        start -= 1;
    }
    while start > 0 && crate::dict::is_word_char(chars[start - 1].c) {
        start -= 1;
    }
    let mut end = start;
    while end < chars.len() && crate::dict::is_word_char(chars[end].c) {
        end += 1;
    }
    let word: String = chars[start..end].iter().map(|c| c.c).collect();
    (start, end, word)
}

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Metrics {
    size: f32,
    /// Size used for the small, pixel-style terminal glyphs.
    glyph: f32,
    /// Vertical offset that centres the small glyphs in a document line.
    text_dy: f32,
    /// Unscaled single-line cell height used by program chrome bars.
    cell_h: f32,
    /// Vertical offset that centres glyphs in a chrome bar.
    ui_dy: f32,
    char_w: f32,
    line_h: f32,
    legend_size: f32,
    legend_line_h: f32,
}

#[derive(Clone, Copy)]
struct Geo {
    screen: Rect,
    bar_h: f32,
    text: Rect,
    text_left: f32,
    /// Left edge of the writing block (which may be centred on a large page).
    text_x: f32,
    content_cols: usize,
    rows: usize,
    status_y: f32,
    status_h: f32,
    legend_y: f32,
}

enum Act {
    Cmd(Cmd),
    Menu(Option<usize>),
    MenuSel(usize),
    MenuSub(Option<usize>),
    MenuSubSel(usize),
    Pointer(Pos, bool),
    DragStart(Pos),
    CodeClick(usize),
    CodeDoubleClick(usize),
    /// Right-clicking a marked word opens its correction list.
    FixAt(Pos),
    Scroll(i32),
    FileSelect(usize),
    FileActivate,
    FileParent,
    FileRefresh,
    OverlayClose,
    HelpPage(i32),
    PreviewPage(i32),
    PrintSelect(usize),
    PrintFocus(PrintFocus),
    PrintCopies(i32),
    PrintDuplex(i32),
    PrintSource(i32),
    PrintNow,
    PrintClose,
    PrintFromPreview(usize),
    PreviewZoom(u8),
    PageSetupAdjust(usize, i32),
    SetupAdjust(usize, i32),
    SetupFolder,
    OpenSplash,
    SpellSelect(usize),
    SpellChange,
    SpellIgnore,
    SpellAdd,
    FixPick(usize),
    ThSelect(usize),
    ThApply,
    ReplaceOne,
    ReplaceAll,
    FontSelect(usize),
    FontApply,
    FontScroll(i32),
    FontSize(u8),
    FontClear,
    TableCreateAdjust(usize, i32),
    TableCreateConfirm,
    TableEditAct(usize, i32),
    HfAdjust(usize, i32),
    PgNumAdjust(usize, i32),
    TabSetSelect(usize),
    TabSetKind,
    TabSetLeader,
    TabSetAdd,
    TabSetDelete,
    TabSetReset,
    TabSetClear,
    TabSetApply,
    FnSelect(usize),
    FnOptAdjust(usize, i32),
    FnOpenEdit(Option<u32>),
    FnSave,
    FnDelete(u32),
    FnGoTo(u32),
    StyleSelect(usize),
    StyleApply(String),
    StyleClear,
    StyleNew,
    StyleEdit(String),
    StyleDelete(String),
    StyleEditAdjust(usize, i32),
    StyleEditSave,
    StyleBackToList,
    ConfirmSave,
    ConfirmDiscard,
    DingbatPick(usize),
    DingbatInsert,
    SpecialCharCat(usize),
    SpecialCharPick(usize),
    SpecialCharInsert,
    ParaFormatAdjust(usize, i32),
    SectionAdjust(usize, i32),
    SectionApply,
    SectionClear,
    PrintColorPick(usize),
    EnSelect(usize),
    EnOptAdjust(usize, i32),
    EnOpenEdit(Option<u32>),
    EnSave,
    EnDelete(u32),
    EnGoTo(u32),
    MacroPick(usize),
    MacroPlay,
    MacroRecord,
    MacroDelete,
    RecentPick(usize),
    RecentClear,
    TemplatePick(usize),
    TemplateSaveCurrent,
}

struct PageMapCache {
    doc_idx: usize,
    doc_rev: u64,
    page_starts: Vec<Pos>,
    total_pages: usize,
    word_count: usize,
    last_built: Instant,
}

pub struct App {
    docs: Vec<Doc>,
    active: usize,
    overlay: Overlay,
    menus: Vec<MenuDef>,
    menu: Option<usize>,
    menu_sel: usize,
    menu_sub: Option<usize>,
    menu_sub_sel: usize,
    typing: Style,
    typing_override: bool,
    code_cursor: Option<usize>,
    typeover: bool,
    theme_idx: usize,
    font_size: f32,
    default_font: usize,
    show_legend: bool,
    /// Show the startup splash screen.
    show_splash: bool,
    /// Convert typed ASCII fractions (`1/3`) to Unicode (`⅓`) on delimiters.
    auto_fractions: bool,
    /// Enable non-destructive smart punctuation (curly quotes, dashes, ellipses) in Preview/PDF.
    smart_punctuation: bool,
    show_codes: bool,
    splash_tex: Option<egui::TextureHandle>,
    icon_tex: Option<egui::TextureHandle>,
    /// Dashed underline under unknown words while typing.
    mark_spelling: bool,
    /// Words the person ignored for this session, in lower case.
    ignored: std::collections::HashSet<String>,
    /// Open the correction list at the cursor once the layout is known.
    pending_fix: bool,
    status: String,
    status_until: f64,
    time: f64,
    doc_dir: PathBuf,
    cfg_dir: PathBuf,
    last_title: String,
    dict: Dictionary,
    preview: Option<Preview>,
    pending_preview: bool,
    /// Print preview view: 0 = full page, 1 = actual size, 2 = fit width.
    preview_zoom: u8,
    preview_scroll: f32,
    preview_scroll_max: f32,
    /// The PDF prompt was opened from the preview, so export exactly the
    /// page layout the person is looking at.
    pdf_from_preview: bool,
    pending_print: bool,
    print_probe: Option<std::sync::mpsc::Receiver<Vec<crate::printing::Printer>>>,
    last_printer: String,
    last_search: String,
    esc_at: Option<f64>,
    f3_at: f64,
    f3_count: u32,
    lines: Vec<VLine>,
    content_cols: usize,
    rows: usize,
    goal_col: Option<usize>,
    sel_anchor: Option<Pos>,
    clipboard: String,
    clipboard_rich: Option<Vec<model::Para>>,
    recent_files: Vec<PathBuf>,
    doc_rev: u64,
    page_map: Option<PageMapCache>,
    recording_macro: Option<Macro>,
    in_key_dispatch: bool,
    last_autosave: Instant,
    pending_quit: bool,
    screenshot: Option<PathBuf>,
    shot_start: Instant,
    frame_no: u64,
    shot_requested: bool,
    shot_taken: bool,
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        screenshot: Option<PathBuf>,
        show_fonts: bool,
        show_preview: bool,
        show_codes: bool,
        show_about: bool,
        show_page_setup: bool,
        show_print: bool,
        show_spell: bool,
        show_table: bool,
        show_menu: bool,
        force_splash: bool,
        open_file: Option<PathBuf>,
    ) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let cfg_dir = config_dir();
        let _ = std::fs::create_dir_all(&cfg_dir);
        let mut theme_idx = theme::DEFAULT_THEME;
        let mut font_size = 24.0f32;
        let default_font = theme::DEFAULT_FONT;
        let mut show_legend = false;
        let mut show_splash = true;
        let mut auto_fractions = true;
        let mut smart_punctuation = true;
        let mut mark_spelling = true;
        let mut doc_dir = None;
        let mut last_printer = String::new();

        if screenshot.is_none() {
            if let Ok(text) = std::fs::read_to_string(cfg_dir.join("settings.txt")) {
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        match k.trim() {
                            "theme" => {
                                theme_idx =
                                    theme_from_setting(v).unwrap_or(theme::DEFAULT_THEME)
                            }
                            "font" => font_size = v.trim().parse().unwrap_or(24.0),
                            "legend" => show_legend = v.trim() != "0",
                            "splash" => show_splash = v.trim() != "0",
                            "auto_fractions" => auto_fractions = v.trim() != "0",
                            "smart_punctuation" => smart_punctuation = v.trim() != "0",
                            "spellmarks" => mark_spelling = v.trim() != "0",
                            "docdir" => doc_dir = Some(PathBuf::from(v.trim())),
                            "printer" => last_printer = v.trim().to_string(),
                            _ => {}
                        }
                    }
                }
            }
        }
        theme_idx = theme_idx.min(PALETTES.len() - 1);
        font_size = font_size.clamp(12.0, 32.0);

        let mut doc_dir = doc_dir.unwrap_or_else(|| {
            let docs = home_dir().join("Documents");
            if docs.is_dir() {
                docs
            } else {
                home_dir()
            }
        });

        let dict = Dictionary::load(Some(dict::user_dict_path(&cfg_dir)));

        let recent_files = if screenshot.is_none() {
            load_recent_files(&cfg_dir)
        } else {
            Vec::new()
        };

        let mut docs = Vec::new();
        let mut recovered = false;
        if screenshot.is_none() {
            if let Ok(text) = std::fs::read_to_string(cfg_dir.join("session.wpd")) {
                let mut d = Doc::from_markup("RECOVERED.ODT", &text);
                d.smart_punctuation = smart_punctuation;
                if d.char_count() > 0 {
                    d.dirty = true;
                    recovered = true;
                    docs.push(d);
                }
            }
        }
        if docs.is_empty() {
            let mut d = Doc::new("DOC1.ODT");
            d.base_font = default_font;
            d.smart_punctuation = smart_punctuation;
            docs.push(d);
        }

        if let Some(path) = &open_file {
            match Doc::open(path) {
                Ok(mut d) => {
                    d.scroll = 0;
                    d.smart_punctuation = smart_punctuation;
                    doc_dir = path
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(|| doc_dir.clone());
                    docs = vec![d];
                    recovered = false;
                }
                Err(_) => {}
            }
        }

        let mut app = Self {
            docs,
            active: 0,
            overlay: Overlay::None,
            menus: menus(),
            menu: None,
            menu_sel: 0,
            menu_sub: None,
            menu_sub_sel: 0,
            typing: Style::default(),
            typing_override: false,
            code_cursor: None,
            typeover: false,
            theme_idx,
            font_size,
            default_font,
            show_legend,
            show_splash,
            auto_fractions,
            smart_punctuation,
            show_codes: false,
            splash_tex: None,
            icon_tex: None,
            mark_spelling,
            ignored: std::collections::HashSet::new(),
            pending_fix: false,
            status: String::new(),
            status_until: 0.0,
            time: 0.0,
            doc_dir,
            cfg_dir,
            last_title: String::new(),
            dict,
            preview: None,
            pending_preview: false,
            preview_zoom: 1,
            preview_scroll: 0.0,
            preview_scroll_max: 0.0,
            pdf_from_preview: false,
            pending_print: false,
            print_probe: None,
            last_printer,
            last_search: String::new(),
            esc_at: None,
            f3_at: -10.0,
            f3_count: 0,
            lines: Vec::new(),
            content_cols: 78,
            rows: 20,
            goal_col: None,
            sel_anchor: None,
            clipboard: String::new(),
            clipboard_rich: None,
            recent_files,
            doc_rev: 1,
            page_map: None,
            recording_macro: None,
            in_key_dispatch: false,
            last_autosave: Instant::now(),
            pending_quit: false,
            screenshot,
            shot_start: Instant::now(),
            frame_no: 0,
            shot_requested: false,
            shot_taken: false,
        };
        if let Some(path) = &open_file {
            if app.screenshot.is_none() && app.docs[0].path.is_some() {
                app.record_recent(path);
            }
        }
        if app.screenshot.is_some() {
            app.theme_idx = 0;
            app.font_size = 24.0;
            app.default_font = theme::DEFAULT_FONT;
            app.show_legend = false;
            if open_file.is_none() {
                app.docs = vec![Doc::new("DOC1.ODT")];
                app.docs[0].base_font = theme::DEFAULT_FONT;
                app.docs[0].cursor = Pos::default();
                app.docs[0].scroll = 0;
            }
        }
        if show_table {
            let mut d = Doc::from_plain(
                "TABLE.ODT",
                "Quarterly Department Summary\n\nAll figures reflect standard departmental allocations.",
            );
            d.base_font = theme::DEFAULT_FONT;
            d.cursor = Pos::new(1, 0);
            d.insert_table(3, 4, true, true);
            let bold = Style {
                bold: true,
                ..Style::default()
            };
            d.insert_text("Item", bold);
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("Units", bold);
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("Total", bold);
            d.table_next_cell_or_add_row();
            d.insert_text("Terminals", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("12", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("$4,800", Style::default());
            d.table_next_cell_or_add_row();
            d.insert_text("Printers", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("4", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("$1,920", Style::default());
            d.table_next_cell_or_add_row();
            d.insert_text("Paper Boxes", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("30", Style::default());
            d.table_next_cell_or_add_row();
            d.set_align(Align::Right);
            d.insert_text("$750", Style::default());
            d.cursor = Pos::cell(1, 1, 1, 0);
            d.dirty = false;
            app.docs = vec![d];
            app.active = 0;
        }
        if show_fonts {
            // A useful inspection view: start with the list at its top and
            // preview the classic sans face. Normal startup keeps the
            // document's own font.
            if let Some(helv) = theme::urw_index("Helvetica-Bold") {
                app.docs[0].base_font = helv;
            }
            app.open_fonts();
        }
        if show_preview {
            if !show_table && open_file.is_none() {
                let mut d = Doc::welcome();
                d.base_font =
                    theme::urw_index("Palatino-Roman").unwrap_or(theme::DEFAULT_FONT);
                app.docs = vec![d];
                app.active = 0;
            }
            app.docs[0].scroll = 0;
            app.pending_preview = true;
        }
        if show_codes {
            app.show_codes = true;
            if app.docs[0].char_count() == 0 {
                let mut d = Doc::welcome();
                if let Some(helv) = theme::urw_index("Helvetica") {
                    d.block = Some((Pos::new(0, 0), Pos::new(0, 23)));
                    d.set_font_on_block(Some(helv));
                    d.block = None;
                }
                app.docs[0] = d;
            }
        }
        if show_about {
            app.overlay = Overlay::About;
        }
        if show_page_setup {
            app.overlay = Overlay::PageSetup(0);
        }
        if show_print {
            app.pending_print = true;
        }
        if show_spell {
            let mut d = Doc::from_plain(
                "SPELLING.ODT",
                "Good spelling matters in every letter.\n\n\
                 This sentance shows how DocPerfect marks a word it does not know. \
                 Put the cursor in the marked word and press Ctrl+F2, then press the \
                 number beside the right spelling.\n\n\
                 No mouse is needed: the number keys, Enter, I and A do the work.",
            );
            d.base_font = theme::DEFAULT_FONT;
            d.dirty = false;
            app.docs = vec![d];
            app.active = 0;
            app.docs[0].scroll = 0;
            let misses = dict::find_misspellings(&app.docs[0], &app.dict);
            if let Some(m) = misses.iter().find(|m| m.word == "sentance") {
                app.docs[0].cursor = Pos::cell(m.p, m.row, m.col, m.start);
                app.pending_fix = true;
            }
        }
        if show_menu {
            if !show_table && open_file.is_none() {
                let mut d = Doc::welcome();
                d.base_font = theme::DEFAULT_FONT;
                app.docs = vec![d];
                app.active = 0;
            }
            app.menu = Some(0);
            app.menu_sel = first_item(&app.menus[0]).unwrap_or(0);
            app.menu_sub = None;
            app.menu_sub_sel = 0;
        }
        let open_flags = show_fonts
            || show_preview
            || show_codes
            || show_about
            || show_page_setup
            || show_print
            || show_spell
            || show_table
            || show_menu
            || open_file.is_some();
        if force_splash {
            app.overlay = Overlay::Splash;
        } else if app.show_splash && app.screenshot.is_none() && !open_flags {
            app.overlay = Overlay::Splash;
        }
        // Start with a clean view of the top of the document.  In the
        // welcome note, put the cursor in the first ordinary paragraph.
        app.docs[app.active].scroll = 0;
        app.sync_typing();
        if recovered {
            app.flash("Recovered your last session - use Save As to keep it");
        } else if app.screenshot.is_none() {
            app.flash("Start typing, or press F3 for help");
        }
        app
    }

    fn doc(&self) -> &Doc {
        &self.docs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Doc {
        &mut self.docs[self.active]
    }

    fn pal(&self) -> Palette {
        make_palette(self.theme_idx)
    }

    fn flash(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_until = self.time + 3.0;
    }

    fn mode(&self) -> UiMode {
        match &self.overlay {
            Overlay::None => {
                if self.menu.is_some() {
                    UiMode::Menu
                } else {
                    UiMode::Normal
                }
            }
            Overlay::Splash => UiMode::Splash,
            Overlay::Prompt(_) => UiMode::Prompt,
            Overlay::Files(_) => UiMode::Files,
            Overlay::Help(_) => UiMode::Help,
            Overlay::Preview(_) => UiMode::Preview,
            Overlay::Print(_) => UiMode::Print,
            Overlay::Spell(_) => UiMode::Spell,
            Overlay::SpellFix(_) => UiMode::SpellFix,
            Overlay::Thesaurus(_) => UiMode::Thesaurus,
            Overlay::PageSetup(_) => UiMode::PageSetup,
            Overlay::Setup(_) => UiMode::Setup,
            Overlay::Summary => UiMode::Summary,
            Overlay::About => UiMode::About,
            Overlay::Replace(_) => UiMode::Replace,
            Overlay::Fonts(_) => UiMode::Fonts,
            Overlay::TableCreate(_) => UiMode::TableCreate,
            Overlay::TableEdit(_) => UiMode::TableEdit,
            Overlay::HeaderFooter(_) => UiMode::HeaderFooter,
            Overlay::PageNumber(_) => UiMode::PageNumber,
            Overlay::TabSet(_) => UiMode::TabSet,
            Overlay::Footnote(_) => UiMode::Footnote,
            Overlay::Endnote(_) => UiMode::Endnote,
            Overlay::ParaFormat(_) => UiMode::ParaFormat,
            Overlay::SectionLayout(_) => UiMode::SectionLayout,
            Overlay::PrintColor(_) => UiMode::PrintColor,
            Overlay::Styles(_) => UiMode::Styles,
            Overlay::Columns(_) => UiMode::Columns,
            Overlay::TableOfContents(_) => UiMode::TableOfContents,
            Overlay::Macros(_) => UiMode::Macros,
            Overlay::Dingbat(_) => UiMode::Dingbat,
            Overlay::SpecialChar(_) => UiMode::SpecialChar,
            Overlay::Recent(_) => UiMode::Recent,
            Overlay::Templates(_) => UiMode::Templates,
            Overlay::ConfirmExit(_) => UiMode::ConfirmExit,
        }
    }

    fn metrics(&self, ctx: &egui::Context) -> Metrics {
        // The original terminal cell was 12 x 23 pixels. Adwaita Mono has
        // slightly taller vertical metrics than Terminus, so size it to fit
        // cleanly inside the cell with balanced vertical centering.
        let glyph = (self.font_size * 0.78).max(9.0);
        let font = FontId::new(glyph, theme::mono_family(Style::default()));
        let natural = ctx.fonts(|f| f.glyph_width(&font, 'M')).max(4.0);
        let row_h = ctx.fonts(|f| f.row_height(&font));
        let char_w = (self.font_size * 0.5).max(natural).max(5.0);
        let spacing = self.doc().spacing.clamp(100, 200) as f32 / 100.0;
        let cell_h = (self.font_size * 23.0 / 24.0).round().max(10.0);
        let line_h = cell_h * spacing;
        let text_dy = ((line_h - row_h) * 0.5).max(0.0);
        let ui_dy = ((cell_h - row_h) * 0.5).max(0.0);
        let legend_size = (self.font_size - 6.0).clamp(9.0, 16.0);
        Metrics {
            size: self.font_size,
            glyph,
            text_dy,
            cell_h,
            ui_dy,
            char_w,
            line_h,
            legend_size,
            legend_line_h: legend_size * 1.5,
        }
    }

    fn geometry(&self, screen: Rect, m: &Metrics) -> Geo {
        let bar_h = (m.cell_h + 4.0).round();
        let status_h = (m.cell_h + 4.0).round();
        let legend_h = if self.show_legend {
            m.legend_line_h * 2.0 + 10.0
        } else {
            0.0
        };
        let ui_pad_x = 8.0_f32;
        let legend_y = screen.bottom() - legend_h;
        let status_y = legend_y - status_h;
        let canvas_top = screen.top() + bar_h;
        let text_top = canvas_top + 6.0;
        let grid_base = screen.left() + ui_pad_x;
        let cols_by_width = (((screen.width() - ui_pad_x * 2.0) / m.char_w).floor() as usize)
            .max(20);
        // Keep the terminal screen's line length within what the paper can hold.
        // The printed page wraps separately, in the chosen face; this column
        // count only shapes the character-mode writing view.
        let content_cols = cols_by_width.min(self.doc().page_columns()).max(20);
        // When a large base size leaves the text block much narrower than the
        // window, centre it like a sheet instead of hugging the left edge.
        let spare = (screen.width() - ui_pad_x * 2.0 - content_cols as f32 * m.char_w).max(0.0);
        let grid_left = grid_base + if spare > 3.0 * m.char_w { spare * 0.5 } else { 0.0 };
        let rows = (((status_y - 4.0 - text_top).max(m.line_h) / m.line_h).floor() as usize).max(1);
        let text = Rect::from_min_max(
            Pos2::new(grid_left, text_top),
            Pos2::new(grid_left + content_cols as f32 * m.char_w, status_y),
        );
        Geo {
            screen,
            bar_h,
            text,
            text_left: grid_base,
            text_x: grid_left,
            content_cols,
            rows,
            status_y,
            status_h,
            legend_y,
        }
    }

    /// The printed page containing a line on screen, estimated from the
    /// character-mode rows. The preview lays the page out in the printed face,
    /// so its boundaries can differ by a line; opening the preview uses the
    /// exact page map from that layout.
    fn printed_page_info(&self, up_to: usize) -> (usize, usize) {
        if self.lines.is_empty() {
            return (1, 0);
        }
        let doc = self.doc();
        let cap = crate::preview::page_capacity(doc).max(1);
        let up_to = up_to.min(self.lines.len() - 1);
        let mut page = 1usize;
        let mut first = 0usize;
        let mut filled = 0usize;
        for i in 0..=up_to {
            let l = self.lines[i];
            let at_para_start = match l.kind {
                VLineKind::Text { start, .. } => start == 0,
                VLineKind::TableTop | VLineKind::HRule => true,
                _ => false,
            };
            let hard = i > 0 && doc.paras[l.para].page_break && at_para_start;
            if i > 0 && (hard || filled >= cap) {
                page += 1;
                first = i;
                filled = 0;
            }
            filled += 1;
        }
        (page, first)
    }

    fn printed_page_count(&self) -> usize {
        if self.lines.is_empty() {
            return 1;
        }
        self.printed_page_info(self.lines.len() - 1).0
    }

    fn ensure_splash_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.splash_tex.is_none() {
            let (w, h, rgba) = theme::decode_rgba(theme::SPLASH_JPG)?;
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            self.splash_tex = Some(ctx.load_texture(
                "docperfect-splash",
                img,
                egui::TextureOptions::LINEAR,
            ));
        }
        self.splash_tex.as_ref().map(|t| t.id())
    }

    fn ensure_icon_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        if self.icon_tex.is_none() {
            let (w, h, rgba) = theme::decode_rgba(theme::ICON_PNG)?;
            let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            self.icon_tex = Some(ctx.load_texture(
                "docperfect-icon",
                img,
                egui::TextureOptions::LINEAR,
            ));
        }
        self.icon_tex.as_ref().map(|t| t.id())
    }

    // ----- persistence -------------------------------------------------

    fn save_settings(&self) {
        let text = format!(
            "theme={}\nfont={}\nlegend={}\nsplash={}\nauto_fractions={}\nsmart_punctuation={}\nspellmarks={}\ndocdir={}\nprinter={}\n",
            self.pal().name,
            self.font_size,
            if self.show_legend { 1 } else { 0 },
            if self.show_splash { 1 } else { 0 },
            if self.auto_fractions { 1 } else { 0 },
            if self.smart_punctuation { 1 } else { 0 },
            if self.mark_spelling { 1 } else { 0 },
            self.doc_dir.display(),
            self.last_printer
        );
        let _ = std::fs::write(self.cfg_dir.join("settings.txt"), text);
    }

    fn save_recent_files(&self) {
        let body = self
            .recent_files
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let _ = std::fs::write(self.cfg_dir.join("recent.txt"), body);
    }

    fn record_recent(&mut self, path: &Path) {
        let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.recent_files.retain(|p| p != &canon);
        self.recent_files.insert(0, canon);
        self.recent_files.truncate(8);
        self.save_recent_files();
    }

    fn clear_recent_files(&mut self) {
        self.recent_files.clear();
        self.save_recent_files();
        if let Overlay::Recent(sel) = &mut self.overlay {
            *sel = 0;
        }
        self.flash("Cleared recent files");
    }

    fn open_recent_index(&mut self, idx: usize) {
        let Some(path) = self.recent_files.get(idx).cloned() else {
            return;
        };
        if !path.exists() {
            self.recent_files.remove(idx);
            self.save_recent_files();
            if let Overlay::Recent(sel) = &mut self.overlay {
                *sel = (*sel).min(self.recent_files.len().saturating_sub(1));
            }
            self.flash(format!("Missing file removed: {}", short_path(&path)));
            return;
        }
        self.open_doc(path);
    }

    fn create_from_template(&mut self, idx: usize) {
        let entries = templates::list_templates(&self.cfg_dir);
        let Some(entry) = entries.get(idx) else {
            return;
        };
        match templates::load_template(entry, self.default_font, self.smart_punctuation) {
            Ok(d) => {
                let tpl_name = entry.name.clone();
                if self.doc().dirty && self.doc().char_count() == 0 && self.doc().path.is_none() {
                    self.docs[self.active] = d;
                } else if self.docs.len() < 4 {
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                } else {
                    self.docs[self.active] = d;
                }
                self.show_codes = false;
                self.overlay = Overlay::None;
                self.sync_typing();
                self.bump_doc_rev();
                self.flash(format!("Created from template '{}'", tpl_name));
            }
            Err(e) => self.flash(format!("Could not load template: {}", e)),
        }
    }

    fn apply_smart_punctuation(&mut self) {
        let enabled = self.smart_punctuation;
        for d in &mut self.docs {
            d.smart_punctuation = enabled;
        }
        self.bump_doc_rev();
    }

    fn bump_doc_rev(&mut self) {
        self.doc_rev = self.doc_rev.wrapping_add(1);
    }

    fn refresh_page_map(&mut self, ctx: &egui::Context) {
        let doc_idx = self.active;
        let doc_rev = self.doc_rev;
        let up_to_date = self
            .page_map
            .as_ref()
            .is_some_and(|pm| pm.doc_idx == doc_idx && pm.doc_rev == doc_rev);
        if up_to_date {
            return;
        }
        let is_large = self.doc().paras.len() >= 150;
        if is_large {
            if let Some(pm) = &self.page_map {
                if pm.doc_idx == doc_idx && pm.last_built.elapsed() < Duration::from_millis(180) {
                    ctx.request_repaint_after(Duration::from_millis(180));
                    return;
                }
            }
        }
        let p = preview::build(ctx, self.doc(), &self.doc().name);
        let page_starts: Vec<Pos> = p
            .pages
            .iter()
            .map(|pg| pg.first_pos().unwrap_or_default())
            .collect();
        let total_pages = p.pages.len().max(1);
        let word_count = self.doc().word_count();
        self.page_map = Some(PageMapCache {
            doc_idx,
            doc_rev,
            page_starts,
            total_pages,
            word_count,
            last_built: Instant::now(),
        });
    }

    fn save_session(&self) {
        let _ = std::fs::write(
            self.cfg_dir.join("session.wpd"),
            self.doc().to_markup(),
        );
    }

    fn clear_session(&self) {
        let _ = std::fs::remove_file(self.cfg_dir.join("session.wpd"));
    }

    fn autosave_tick(&mut self) {
        if self.last_autosave.elapsed() > Duration::from_secs(20)
            && self.docs.iter().any(|d| d.dirty)
        {
            self.last_autosave = Instant::now();
            self.save_session();
        }
    }

    // ----- commands ----------------------------------------------------

    fn exec(&mut self, cmd: Cmd, ctx: &egui::Context) {
        if self.recording_macro.is_some()
            && !self.in_key_dispatch
            && !matches!(
                cmd,
                Cmd::MacroRecord | Cmd::MacroStop | Cmd::MacroPlay
            )
        {
            if let Some(title) = find_command_title(&self.menus, cmd) {
                if let Some(rec) = self.recording_macro.as_mut() {
                    rec.events.push(MacroEvent::Command(title));
                }
            }
        }
        self.menu = None;
        match cmd {
            Cmd::NewDoc => {
                if self.docs.len() >= 4 {
                    self.flash("Four documents are already open");
                } else {
                    let n = self.docs.len() + 1;
                    let mut d = Doc::new(&format!("DOC{}.ODT", n));
                    d.base_font = self.default_font;
                    d.smart_punctuation = self.smart_punctuation;
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                    self.show_codes = false;
                    self.doc_mut().scroll = 0;
                    self.sync_typing();
                    self.bump_doc_rev();
                }
            }
            Cmd::Templates => self.overlay = Overlay::Templates(0),
            Cmd::RecentFiles => self.overlay = Overlay::Recent(0),
            Cmd::Open => self.open_files(FileMode::Open),
            Cmd::Save => self.save_active(ctx),
            Cmd::SaveAs => self.prompt_save_as(),
            Cmd::TextOut => {
                let text = self.doc_dir.join("EXPORT.TXT").display().to_string();
                self.prompt(PromptKind::TextOut, "Text Out to file:", &text);
            }
            Cmd::Print => self.open_print(ctx, None),
            Cmd::PrintPdf => {
                let stem = Path::new(&self.doc().name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("DOCUMENT");
                let default_name = format!("{}.PDF", stem.to_ascii_uppercase());
                let text = self.doc_dir.join(default_name).display().to_string();
                self.prompt(PromptKind::PrintPdf, "Export to PDF file:", &text);
            }
            Cmd::Summary => self.overlay = Overlay::Summary,
            Cmd::PrintPreview => self.open_preview(ctx),
            Cmd::PageSetup => self.overlay = Overlay::PageSetup(0),
            Cmd::Setup => self.overlay = Overlay::Setup(0),
            Cmd::Exit => self.request_exit(ctx),
            Cmd::Undo => {
                if self.doc_mut().undo() {
                    self.sync_typing();
                    self.bump_doc_rev();
                    self.flash("Undo");
                } else {
                    self.flash("Nothing to undo");
                }
            }
            Cmd::Redo => {
                if self.doc_mut().redo() {
                    self.sync_typing();
                    self.bump_doc_rev();
                    self.flash("Redo");
                } else {
                    self.flash("Nothing to redo");
                }
            }
            Cmd::SelectBlock => self.toggle_block(),
            Cmd::SelectAll => {
                self.doc_mut().select_all();
                self.sel_anchor = Some(Pos::default());
                self.sync_typing();
            }
            Cmd::SelectSentence => {
                self.doc_mut().select_sentence();
                if let Some((a, _)) = self.doc().selection() {
                    self.sel_anchor = Some(a);
                }
                self.sync_typing();
                self.flash("Sentence blocked");
            }
            Cmd::SelectParagraph => {
                self.doc_mut().select_paragraph();
                if let Some((a, _)) = self.doc().selection() {
                    self.sel_anchor = Some(a);
                }
                self.sync_typing();
                self.flash("Paragraph blocked");
            }
            Cmd::UpperCase => {
                self.doc_mut().convert_case(true);
                self.flash("Converted to upper case");
            }
            Cmd::LowerCase => {
                self.doc_mut().convert_case(false);
                self.flash("Converted to lower case");
            }
            Cmd::Copy => self.copy_block(ctx),
            Cmd::Cut => {
                self.copy_block(ctx);
                if self.doc().has_block() {
                    let kept = self.doc().selection_style();
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_block();
                    self.typing = kept;
                    self.after_typing_style_changed();
                }
            }
            Cmd::Paste => {
                let text = self.read_clipboard_text();
                self.paste_text(&text, false);
            }
            Cmd::PastePlain => {
                let text = self.read_clipboard_text();
                self.paste_text(&text, true);
            }
            Cmd::EraseBlock => {
                if self.doc().has_block() {
                    let kept = self.doc().selection_style();
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_block();
                    self.typing = kept;
                    self.after_typing_style_changed();
                } else {
                    self.flash("No block selected");
                }
            }
            Cmd::Reveal => {
                self.show_codes = !self.show_codes;
                if self.show_codes {
                    if !self.typing_override {
                        self.code_cursor =
                            self.find_code_cursor_for_style(self.doc().cursor, self.typing);
                    }
                    self.flash("Reveal codes on");
                } else {
                    self.code_cursor = None;
                    let bf = self.doc().base_font;
                    let bs = self.doc().base_size;
                    self.typing_override =
                        !effective_style_eq(self.typing, self.doc().style_at_cursor(), bf, bs);
                    self.flash("Reveal codes off");
                }
            }
            Cmd::Find => {
                let last = self.last_search.clone();
                self.prompt(PromptKind::Find, "Find:", &last);
            }
            Cmd::FindBack => {
                let last = self.last_search.clone();
                self.prompt(PromptKind::FindBack, "Find backward:", &last);
            }
            Cmd::FindNext => {
                if self.last_search.is_empty() {
                    self.prompt(PromptKind::Find, "Find:", "");
                } else {
                    let needle = self.last_search.clone();
                    self.find_from(&needle, false);
                }
            }
            Cmd::FindPrev => {
                if self.last_search.is_empty() {
                    self.prompt(PromptKind::FindBack, "Find backward:", "");
                } else {
                    let needle = self.last_search.clone();
                    self.find_from(&needle, true);
                }
            }
            Cmd::Replace => self.open_replace(),
            Cmd::Center => self.set_align(Align::Center),
            Cmd::FlushRight => self.set_align(Align::Right),
            Cmd::AlignLeft => self.set_align(Align::Left),
            Cmd::JustifyFull => {
                self.set_align(Align::Full);
                self.flash("Full justification - see Print Preview");
            }
            Cmd::PageBreak => {
                self.doc_mut().begin_action();
                self.doc_mut().insert_page_break();
                self.flash("Hard page break inserted");
            }
            Cmd::Spacing(pct) => {
                self.doc_mut().spacing = pct;
                self.doc_mut().dirty = true;
                self.flash(match pct {
                    150 => "1.5 line spacing",
                    200 => "Double spacing",
                    _ => "Single spacing",
                });
            }
            Cmd::Date => {
                let d = date_long();
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text(&d, style);
                self.after_text_insert();
            }
            Cmd::Time => {
                let t = time_string();
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text(&t, style);
                self.after_text_insert();
            }
            Cmd::WordCount => {
                let words = self.doc().word_count();
                let chars = self.doc().char_count();
                self.flash(format!("{} words, {} characters", words, chars));
            }
            Cmd::Spell => self.open_fix_at_cursor(),
            Cmd::SpellAll => self.open_spell(),
            Cmd::ToggleMarks => {
                self.mark_spelling = !self.mark_spelling;
                self.save_settings();
                self.flash(if self.mark_spelling {
                    "Misspelling marks are on"
                } else {
                    "Misspelling marks are off"
                });
            }
            Cmd::ToggleLegend => {
                self.show_legend = !self.show_legend;
                self.save_settings();
                self.flash(if self.show_legend {
                    "Function key bar on"
                } else {
                    "Function key bar off"
                });
            }
            Cmd::Thesaurus => self.open_thesaurus(),
            Cmd::SwitchDoc => {
                if self.docs.len() > 1 {
                    self.active = (self.active + 1) % self.docs.len();
                    self.show_codes = false;
                    self.sync_typing();
                    self.bump_doc_rev();
                    self.flash(format!("Doc {}", self.active + 1));
                } else {
                    self.flash("Only one document is open");
                }
            }
            Cmd::Bold => self.toggle_style(0),
            Cmd::Underline => self.toggle_style(1),
            Cmd::Italic => self.toggle_style(2),
            Cmd::Superscript => self.toggle_style(3),
            Cmd::Subscript => self.toggle_style(4),
            Cmd::Strikeout => self.toggle_style(5),
            Cmd::SmallCaps => self.toggle_style(6),
            Cmd::DoubleUnderline => self.toggle_style(7),
            Cmd::Redline => self.toggle_style(8),
            Cmd::PrintColor => {
                let cur = self.typing.color;
                let sel = model::PrintColor::ALL
                    .iter()
                    .position(|&c| c == cur)
                    .unwrap_or(0);
                self.overlay = Overlay::PrintColor(sel);
            }
            Cmd::Normal => {
                if self.doc().has_block() {
                    self.doc_mut().begin_action();
                    self.doc_mut().set_style_on_block(Style::default());
                    self.sync_typing();
                } else {
                    self.typing = Style::default();
                    self.after_typing_style_changed();
                }
                self.flash("Normal text");
            }
            Cmd::BaseFont => self.open_fonts(),
            Cmd::TabSet => {
                self.overlay = Overlay::TabSet(TabSetState {
                    stops: self.doc().tab_stops.clone(),
                    sel: 0,
                    scroll: 0,
                });
            }
            Cmd::HeaderFooter => {
                self.overlay = Overlay::HeaderFooter(HeaderFooterState {
                    slot: 0,
                    sel: 0,
                    snap_taken: false,
                });
            }
            Cmd::PageNumbering => {
                let start_text = self.doc().page_numbering.start_num.to_string();
                self.overlay = Overlay::PageNumber(PageNumState {
                    sel: 0,
                    start_text,
                    snap_taken: false,
                });
            }
            Cmd::ParagraphFormat => {
                if self.doc().is_in_table() {
                    self.flash("Move outside the table for paragraph formatting");
                } else {
                    self.overlay = Overlay::ParaFormat(0);
                }
            }
            Cmd::DoubleIndent => {
                if self.doc().is_in_table() {
                    self.flash("Move outside the table to double-indent");
                } else {
                    self.doc_mut().double_indent_paragraph();
                    self.after_edit();
                    self.flash("Double indent");
                }
            }
            Cmd::BlockProtect => {
                let on = self.doc_mut().toggle_block_protect();
                self.after_edit();
                self.flash(if on {
                    "Block protect on"
                } else {
                    "Block protect off"
                });
            }
            Cmd::SectionLayout => {
                let draft = self
                    .doc()
                    .paras
                    .get(self.doc().cursor.p)
                    .and_then(|p| p.section.clone())
                    .unwrap_or_default();
                self.overlay = Overlay::SectionLayout(SectionLayoutState { sel: 0, draft });
            }
            Cmd::CenterPage => {
                self.doc_mut().begin_action();
                let p = self.doc().cursor.p;
                let next = !self.doc().paras[p].center_page;
                self.doc_mut().paras[p].center_page = next;
                self.doc_mut().dirty = true;
                self.after_edit();
                self.flash(if next {
                    "Center page on"
                } else {
                    "Center page off"
                });
            }
            Cmd::AutoHyphenation => {
                self.doc_mut().begin_action();
                let next = !self.doc().hyphenation;
                self.doc_mut().hyphenation = next;
                self.doc_mut().dirty = true;
                self.after_edit();
                self.flash(if next {
                    "Auto hyphenation on"
                } else {
                    "Auto hyphenation off"
                });
            }
            Cmd::Styles => {
                let cur_sel = self
                    .doc()
                    .paras
                    .get(self.doc().cursor.p)
                    .and_then(|p| p.style_name.as_deref())
                    .and_then(|n| self.doc().styles.iter().position(|s| s.name == n))
                    .unwrap_or(0);
                self.overlay = Overlay::Styles(StylesState {
                    mode: StylesMode::List { sel: cur_sel },
                });
            }
            Cmd::InsertFootnote => self.open_footnote_edit(self.doc().footnote_at_cursor()),
            Cmd::EditFootnotes => {
                self.overlay = Overlay::Footnote(FootnoteState {
                    mode: FootnoteMode::List { sel: 0 },
                });
            }
            Cmd::InsertEndnote => self.open_endnote_edit(self.doc().endnote_at_cursor()),
            Cmd::EditEndnotes => {
                self.overlay = Overlay::Endnote(EndnoteState {
                    mode: EndnoteMode::List {
                        sel: 0,
                        editing_heading: false,
                    },
                });
            }
            Cmd::Help => self.overlay = Overlay::Help(0),
            Cmd::KeyGuide => self.overlay = Overlay::Help(4),
            Cmd::WelcomeNote => {
                let mut d = Doc::welcome();
                d.base_font = self.default_font;
                if self.doc().char_count() == 0 && !self.doc().dirty {
                    self.docs[self.active] = d;
                } else if self.docs.len() < 4 {
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                } else {
                    self.docs[self.active] = d;
                }
                self.docs[self.active].cursor = Pos::default();
                self.docs[self.active].scroll = 0;
                self.sync_typing();
                self.flash("Welcome note - press Esc, = for the menu");
            }
            Cmd::About => self.overlay = Overlay::About,
            Cmd::Larger => self.step_text_size(true),
            Cmd::Smaller => self.step_text_size(false),
            Cmd::Top => {
                self.set_cursor(Pos::default(), false);
                self.doc_mut().scroll = 0;
            }
            Cmd::Bottom => {
                let end = self.doc().end_pos();
                self.set_cursor(end, false);
            }
            Cmd::GoToPage => {
                let pages = preview::build(ctx, self.doc(), &self.doc().name).pages.len().max(1);
                self.prompt(PromptKind::GoToPage, &format!("Go to page (1-{}):", pages), "");
            }
            Cmd::WordLeft => {
                let mut d = self.docs[self.active].clone_for_move();
                d.word_left(false);
                let target = d.cursor;
                self.set_cursor(target, false);
            }
            Cmd::WordRight => {
                let mut d = self.docs[self.active].clone_for_move();
                d.word_right(false);
                let target = d.cursor;
                self.set_cursor(target, false);
            }
            Cmd::TableCreate => {
                if self.doc().is_in_table() {
                    self.overlay = Overlay::TableEdit(0);
                } else {
                    self.overlay = Overlay::TableCreate(TableCreateState {
                        cols: 3,
                        rows: 3,
                        borders: true,
                        header_rule: true,
                        sel: 0,
                    });
                }
            }
            Cmd::TableEdit => {
                if self.doc().is_in_table() {
                    self.overlay = Overlay::TableEdit(0);
                } else {
                    self.flash("Place the cursor inside a table first");
                }
            }
            Cmd::Outline(level) => {
                let level = level.min(3);
                let doc = self.doc_mut();
                doc.begin_action();
                let (p0, p1) = if let Some((a, b)) = doc.selection() {
                    (a.p, b.p.min(doc.paras.len().saturating_sub(1)))
                } else {
                    (doc.cursor.p, doc.cursor.p)
                };
                for p in p0..=p1 {
                    if doc.paras[p].table.is_none() {
                        doc.paras[p].outline = level;
                    }
                }
                doc.dirty = true;
                self.after_edit();
                if level == 0 {
                    self.flash("Outline numbering off");
                } else {
                    self.flash(format!("Outline level {}", level));
                }
            }
            Cmd::Columns => {
                self.doc_mut().begin_action();
                self.overlay = Overlay::Columns(0);
            }
            Cmd::ColumnBreak => {
                self.doc_mut().begin_action();
                self.doc_mut().insert_column_break();
                self.after_edit();
                self.flash("Column break");
            }
            Cmd::TableOfContents => {
                self.overlay = Overlay::TableOfContents(TocState {
                    title: "Contents".to_string(),
                });
            }
            Cmd::MacroRecord => {
                if self.recording_macro.is_some() {
                    self.stop_macro();
                } else {
                    self.prompt(PromptKind::MacroName, "Record macro as:", "");
                }
            }
            Cmd::MacroStop => {
                if self.recording_macro.is_some() {
                    self.stop_macro();
                } else {
                    self.flash("No macro is being recorded");
                }
            }
            Cmd::MacroPlay => self.open_macros(),
            Cmd::InsertDingbat => {
                self.overlay = Overlay::Dingbat(DingbatState {
                    sel: 0,
                    typed: "!".to_string(),
                    message: String::new(),
                });
            }
            Cmd::InsertSpecialChar => {
                self.overlay = Overlay::SpecialChar(SpecialCharState {
                    cat: 0,
                    sel: 0,
                    typed: "—".to_string(),
                    message: String::new(),
                });
            }
            Cmd::InsertNbsp => {
                if self.auto_fractions && !self.typeover {
                    self.doc_mut().try_auto_fraction_at_cursor();
                }
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text("\u{00A0}", style);
                self.after_text_insert();
                self.flash("Inserted non-breaking space");
            }
            Cmd::InsertSoftHyphen => {
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text("\u{00AD}", style);
                self.after_text_insert();
                self.flash("Inserted soft hyphen");
            }
            Cmd::InsertHRule => {
                if self.doc_mut().insert_horizontal_rule() {
                    self.sync_typing();
                    self.after_edit();
                    self.flash("Inserted horizontal rule");
                } else {
                    self.flash("Cannot insert a horizontal rule inside a table");
                }
            }
        }
    }

    fn stop_macro(&mut self) {
        let Some(rec) = self.recording_macro.take() else {
            return;
        };
        let count = rec.events.len();
        match macros::save_macro(&self.cfg_dir, &rec) {
            Ok(_) => self.flash(format!(
                "Saved macro '{}' ({} steps)",
                macros::sanitize_name(&rec.name).unwrap_or_else(|| rec.name.clone()),
                count
            )),
            Err(e) => self.flash(e),
        }
    }

    fn open_macros(&mut self) {
        let names = macros::list_macros(&self.cfg_dir);
        let message = if names.is_empty() {
            String::new()
        } else {
            format!("{} saved macro(s)", names.len())
        };
        self.overlay = Overlay::Macros(MacroState {
            names,
            sel: 0,
            message,
        });
    }

    fn play_macro(&mut self, ctx: &egui::Context, name: &str) {
        let Some(record) = macros::load_macro(&self.cfg_dir, name) else {
            self.flash(format!("Could not load macro '{}'", name));
            return;
        };
        self.overlay = Overlay::None;
        self.menu = None;
        let mut ran = 0usize;
        for event in record.events.iter().take(5000) {
            if !matches!(self.overlay, Overlay::None) || self.menu.is_some() {
                break;
            }
            match event {
                MacroEvent::Text(t) => {
                    let style = self.typing;
                    if self.auto_fractions && !self.typeover && t.chars().count() == 1 {
                        let ch = t.chars().next().unwrap();
                        if ch == ' '
                            || ch == '\u{00A0}'
                            || matches!(ch, ',' | '.' | ';' | ':' | '!' | '?' | ')' | ']' | '"' | '\'' | '-')
                        {
                            self.doc_mut().try_auto_fraction_at_cursor();
                        }
                    }
                    self.doc_mut().begin_typing();
                    if self.typeover {
                        self.doc_mut().overwrite_text(t, style);
                    } else {
                        self.doc_mut().insert_text(t, style);
                    }
                    self.after_text_insert();
                }
                MacroEvent::Paste(t) => {
                    self.paste_text(t, false);
                }
                MacroEvent::Key {
                    key,
                    ctrl,
                    shift,
                    alt,
                } => {
                    let Some(key) = macros::key_from_name(key) else {
                        self.flash(format!("Unknown key in macro '{}'", name));
                        return;
                    };
                    let mods = Modifiers {
                        ctrl: *ctrl,
                        command: *ctrl,
                        shift: *shift,
                        alt: *alt,
                        ..Default::default()
                    };
                    self.handle_key(key, mods, false, ctx);
                    if !matches!(self.overlay, Overlay::None) || self.menu.is_some() {
                        break;
                    }
                }
                MacroEvent::Command(title) => {
                    if let Some(cmd) = find_cmd_by_title(&self.menus, title) {
                        self.exec(cmd, ctx);
                    }
                    if !matches!(self.overlay, Overlay::None) || self.menu.is_some() {
                        break;
                    }
                }
            }
            ran += 1;
        }
        self.flash(format!("Played macro '{}' ({} steps)", name, ran));
    }

    fn step_text_size(&mut self, larger: bool) {
        let cur_size = self.typing.size.unwrap_or(self.doc().base_size);
        let new_size = if larger {
            match cur_size {
                0..=7 => 8,
                8 => 9,
                9 => 10,
                10 => 11,
                11 => 12,
                12 => 14,
                13..=15 => 18,
                16..=20 => 24,
                21..=28 => 32,
                29..=40 => 48,
                _ => 72,
            }
        } else {
            match cur_size {
                0..=8 => 6,
                9 => 8,
                10 => 9,
                11 => 10,
                12 => 11,
                13..=15 => 12,
                16..=20 => 14,
                21..=28 => 18,
                29..=40 => 24,
                _ => 36,
            }
        };

        let has_block = self.doc().has_block();
        self.bump_doc_rev();
        if has_block {
            let doc = self.doc_mut();
            doc.begin_action();
            doc.set_size_on_block(Some(new_size));
            doc.block = None;
            self.typing.size = Some(new_size);
            self.sync_typing();
        } else {
            let doc = self.doc_mut();
            if doc.cursor == Pos::default() && doc.char_count() == 0 {
                doc.begin_action();
                doc.base_size = new_size;
                doc.dirty = true;
                self.typing.size = None;
            } else {
                self.typing.size = Some(new_size);
            }
            self.after_typing_style_changed();
        }
        self.flash(format!("Text size: {}pt", new_size));
        self.after_edit();
    }

    fn change_font_size(&mut self, delta: f32) {
        self.font_size = (self.font_size + delta).clamp(12.0, 32.0);
        self.save_settings();
        self.flash(format!("Text size {:.0}", self.font_size));
    }

    fn set_align(&mut self, align: Align) {
        self.doc_mut().begin_action();
        self.doc_mut().set_align(align);
    }

    fn toggle_style(&mut self, which: u8) {
        let doc = &mut self.docs[self.active];
        let has_block = doc.has_block();
        if has_block {
            doc.begin_action();
            if let Some((a, b)) = doc.selection() {
                let first = doc.chars_at(a).get(a.c).map(|c| c.style).unwrap_or_default();
                let mut new_style = first;
                match which {
                    0 => new_style.bold = !first.bold,
                    1 => new_style.underline = !first.underline,
                    2 => new_style.italic = !first.italic,
                    3 => {
                        new_style.superscript = !first.superscript;
                        if new_style.superscript {
                            new_style.subscript = false;
                        }
                    }
                    4 => {
                        new_style.subscript = !first.subscript;
                        if new_style.subscript {
                            new_style.superscript = false;
                        }
                    }
                    5 => new_style.strikeout = !first.strikeout,
                    6 => new_style.small_caps = !first.small_caps,
                    7 => new_style.double_underline = !first.double_underline,
                    _ => new_style.redline = !first.redline,
                }
                doc.for_each_block_slice_mut(a, b, |slice| {
                    for ch in slice {
                        match which {
                            0 => ch.style.bold = new_style.bold,
                            1 => ch.style.underline = new_style.underline,
                            2 => ch.style.italic = new_style.italic,
                            3 => {
                                ch.style.superscript = new_style.superscript;
                                if new_style.superscript {
                                    ch.style.subscript = false;
                                }
                            }
                            4 => {
                                ch.style.subscript = new_style.subscript;
                                if new_style.subscript {
                                    ch.style.superscript = false;
                                }
                            }
                            5 => ch.style.strikeout = new_style.strikeout,
                            6 => ch.style.small_caps = new_style.small_caps,
                            7 => ch.style.double_underline = new_style.double_underline,
                            _ => ch.style.redline = new_style.redline,
                        }
                    }
                });
            }
            self.typing = self.doc().selection_style();
            self.typing_override = false;
        } else {
            match which {
                0 => self.typing.bold = !self.typing.bold,
                1 => self.typing.underline = !self.typing.underline,
                2 => self.typing.italic = !self.typing.italic,
                3 => {
                    self.typing.superscript = !self.typing.superscript;
                    if self.typing.superscript {
                        self.typing.subscript = false;
                    }
                }
                4 => {
                    self.typing.subscript = !self.typing.subscript;
                    if self.typing.subscript {
                        self.typing.superscript = false;
                    }
                }
                5 => self.typing.strikeout = !self.typing.strikeout,
                6 => self.typing.small_caps = !self.typing.small_caps,
                7 => self.typing.double_underline = !self.typing.double_underline,
                _ => self.typing.redline = !self.typing.redline,
            }
            self.after_typing_style_changed();
            let (name, on) = match which {
                0 => ("Bold", self.typing.bold),
                1 => ("Underline", self.typing.underline),
                2 => ("Italic", self.typing.italic),
                3 => ("Superscript", self.typing.superscript),
                4 => ("Subscript", self.typing.subscript),
                5 => ("Strikeout", self.typing.strikeout),
                6 => ("Small Caps", self.typing.small_caps),
                7 => ("Double Underline", self.typing.double_underline),
                _ => ("Redline", self.typing.redline),
            };
            self.flash(format!("{} {}", name, if on { "on" } else { "off" }));
        }
    }

    fn open_endnote_edit(&mut self, id: Option<u32>) {
        if let Some(eid) = id {
            let nums = self.doc().endnote_display_numbers();
            let display_num = nums
                .get(&eid)
                .cloned()
                .unwrap_or_else(|| eid.to_string());
            let text = self
                .doc()
                .endnote_by_id(eid)
                .map(|f| f.text.clone())
                .unwrap_or_default();
            self.overlay = Overlay::Endnote(EndnoteState {
                mode: EndnoteMode::Edit {
                    id: Some(eid),
                    display_num,
                    text,
                },
            });
        } else {
            let next_n =
                self.doc().endnote_opts.start_num as usize + self.doc().endnote_order().len();
            let display_num = model::format_page_num(next_n, self.doc().endnote_opts.style);
            self.overlay = Overlay::Endnote(EndnoteState {
                mode: EndnoteMode::Edit {
                    id: None,
                    display_num,
                    text: String::new(),
                },
            });
        }
    }

    fn open_footnote_edit(&mut self, id: Option<u32>) {
        if let Some(fid) = id {
            let nums = self.doc().footnote_display_numbers();
            let display_num = nums
                .get(&fid)
                .cloned()
                .unwrap_or_else(|| fid.to_string());
            let text = self
                .doc()
                .footnote_by_id(fid)
                .map(|f| f.text.clone())
                .unwrap_or_default();
            self.overlay = Overlay::Footnote(FootnoteState {
                mode: FootnoteMode::Edit {
                    id: Some(fid),
                    display_num,
                    text,
                },
            });
        } else {
            let order_len = self.doc().footnote_order().len();
            let display_num = model::format_page_num(
                self.doc().footnote_opts.start_num as usize + order_len,
                self.doc().footnote_opts.style,
            );
            self.overlay = Overlay::Footnote(FootnoteState {
                mode: FootnoteMode::Edit {
                    id: None,
                    display_num,
                    text: String::new(),
                },
            });
        }
    }

    fn copy_block(&mut self, ctx: &egui::Context) {
        let text = self.doc().selected_text();
        if text.is_empty() {
            self.flash("No block selected");
            return;
        }
        self.clipboard_rich = self.doc().selected_paras();
        self.clipboard = text.clone();
        ctx.copy_text(text);
        self.flash("Copied");
    }

    fn read_clipboard_text(&self) -> String {
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(s) = cb.get_text() {
                if !s.is_empty() {
                    return s;
                }
            }
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            if let Ok(out) = std::process::Command::new("wl-paste")
                .arg("--no-newline")
                .output()
            {
                if out.status.success() {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        if !s.is_empty() {
                            return s;
                        }
                    }
                }
            }
        }
        self.clipboard.clone()
    }

    fn paste_text(&mut self, text: &str, plain: bool) {
        if text.is_empty() {
            return;
        }
        let style = self.typing;
        let base_size = self.doc().base_size;
        self.doc_mut().begin_action();
        if !plain
            && !self.clipboard.is_empty()
            && text == self.clipboard
            && self.clipboard_rich.is_some()
        {
            if let Some(paras) = self.clipboard_rich.clone() {
                self.doc_mut().insert_paras(paras);
                self.sync_typing();
                self.after_edit();
                self.flash("Pasted formatted selection");
                return;
            }
        }
        if !plain && crate::markdown::looks_like_markdown(text) {
            let next_fn_id = self.doc().next_footnote_id;
            let parsed = crate::markdown::parse_markdown_doc(text, style, base_size, next_fn_id);
            self.doc_mut().insert_markdown(parsed);
            self.sync_typing();
            self.after_edit();
            self.flash("Pasted formatted Markdown");
        } else {
            self.doc_mut().insert_text(text, style);
            self.after_text_insert();
        }
    }

    fn toggle_block(&mut self) {
        if self.doc().has_block() {
            self.doc_mut().block = None;
            self.sel_anchor = None;
            self.flash("Block off");
        } else {
            let c = self.doc().cursor;
            self.sel_anchor = Some(c);
            self.doc_mut().block = Some((c, c));
            self.flash("Block on: move the cursor, then copy, cut or erase");
        }
    }

    fn sync_typing(&mut self) {
        self.typing = if self.doc().has_block() {
            self.doc().selection_style()
        } else {
            self.doc().style_at_cursor()
        };
        self.typing_override = false;
        self.code_cursor = if self.show_codes {
            self.find_code_cursor_for_style(self.doc().cursor, self.typing)
        } else {
            None
        };
    }

    fn find_code_cursor_for_style(&self, pos: Pos, target: Style) -> Option<usize> {
        let base = self.collect_base_code_chunks();
        let bf = self.doc().base_font;
        let bs = self.doc().base_size;
        base.iter()
            .position(|c| {
                c.pos == pos
                    && c.kind == CodeKind::Text
                    && effective_style_eq(c.style_before, target, bf, bs)
            })
            .or_else(|| {
                base.iter().position(|c| {
                    c.pos == pos
                        && (c.action == CodeAction::HardReturn || c.action == CodeAction::CellEnd)
                        && effective_style_eq(c.style_before, target, bf, bs)
                })
            })
            .or_else(|| {
                base.iter().position(|c| {
                    c.pos == pos
                        && c.is_nav_stop()
                        && effective_style_eq(c.style_before, target, bf, bs)
                })
            })
            .or_else(|| reveal_cursor_chunk(&base, pos))
    }

    fn after_typing_style_changed(&mut self) {
        let pos = self.doc().cursor;
        let target = self.typing;
        let base = self.collect_base_code_chunks();
        let bf = self.doc().base_font;
        let bs = self.doc().base_size;
        let exact = base
            .iter()
            .position(|c| {
                c.pos == pos
                    && c.kind == CodeKind::Text
                    && effective_style_eq(c.style_before, target, bf, bs)
            })
            .or_else(|| {
                base.iter().position(|c| {
                    c.pos == pos
                        && (c.action == CodeAction::HardReturn || c.action == CodeAction::CellEnd)
                        && effective_style_eq(c.style_before, target, bf, bs)
                })
            })
            .or_else(|| {
                base.iter().position(|c| {
                    c.pos == pos
                        && c.is_nav_stop()
                        && effective_style_eq(c.style_before, target, bf, bs)
                })
            });
        if let Some(idx) = exact {
            self.code_cursor = Some(idx);
            self.typing_override = false;
        } else {
            let keep = self.code_cursor.filter(|&ci| {
                base.get(ci)
                    .is_some_and(|c| c.pos == pos && c.kind != CodeKind::DocHeader)
            });
            self.code_cursor = keep.or_else(|| reveal_cursor_chunk(&base, pos));
            self.typing_override = true;
        }
    }

    fn after_text_insert(&mut self) {
        self.typing_override = false;
        self.code_cursor = if self.show_codes {
            self.find_code_cursor_for_style(self.doc().cursor, self.typing)
        } else {
            None
        };
        self.after_edit();
    }

    fn set_cursor(&mut self, pos: Pos, extend: bool) {
        let old = self.doc().cursor;
        if extend {
            let anchor = self.sel_anchor.unwrap_or(old);
            self.sel_anchor = Some(anchor);
            let d = self.doc_mut();
            d.cursor = pos;
            d.block = Some((anchor, pos));
        } else {
            self.sel_anchor = None;
            let d = self.doc_mut();
            d.cursor = pos;
            d.block = None;
        }
        self.goal_col = None;
        self.sync_typing();
    }

    fn save_active(&mut self, ctx: &egui::Context) {
        if let Some(path) = self.doc().path.clone() {
            match self.docs[self.active].save_to(&path) {
                Ok(()) => {
                    self.clear_session();
                    self.record_recent(&path);
                    self.flash(format!("Saved {}", self.doc().name));
                }
                Err(e) => self.flash(format!("Could not save: {}", e)),
            }
        } else {
            self.prompt_save_as();
        }
        let _ = ctx;
    }

    fn prompt_save_as(&mut self) {
        let name = self.doc().name.clone();
        let path = self.doc_dir.join(name);
        self.prompt(
            PromptKind::SaveAs,
            "Document to be saved:",
            &path.display().to_string(),
        );
    }

    fn prompt(&mut self, kind: PromptKind, label: &str, text: &str) {
        self.overlay = Overlay::Prompt(PromptState {
            kind,
            label: label.to_string(),
            text: text.to_string(),
        });
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        let dirty = self.docs.iter().position(|d| d.dirty);
        match dirty {
            Some(i) => {
                self.active = i;
                self.overlay = Overlay::ConfirmExit(i);
            }
            None => {
                self.clear_session();
                self.save_settings();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn resolve_path(&self, text: &str) -> PathBuf {
        let p = PathBuf::from(text);
        if p.is_absolute() {
            p
        } else {
            self.doc_dir.join(p)
        }
    }

    fn ensure_ext(path: &mut PathBuf, ext: &str) {
        if path.extension().is_none() {
            path.set_extension(ext);
        }
    }

    fn open_doc(&mut self, path: PathBuf) {
        match Doc::open(&path) {
            Ok(mut d) => {
                d.smart_punctuation = self.smart_punctuation;
                let mut warnings = d.load_warnings.clone();
                warnings.truncate(3);
                let name = d.name.clone();
                if self.doc().dirty && self.doc().char_count() == 0 && self.doc().path.is_none() {
                    self.docs[self.active] = d;
                } else if self.docs.len() < 4 {
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                } else {
                    self.docs[self.active] = d;
                }
                self.show_codes = false;
                self.overlay = Overlay::None;
                self.record_recent(&path);
                self.sync_typing();
                self.bump_doc_rev();
                if warnings.is_empty() {
                    self.flash(format!("Opened {}", name));
                } else {
                    self.status = format!(
                        "Opened {} (skipped: {}; use Save As to keep original)",
                        name,
                        warnings.join(", ")
                    );
                    self.status_until = self.time + 8.0;
                }
            }
            Err(e) => self.flash(format!("Could not open: {}", e)),
        }
    }

    fn save_as_path(&mut self, path: PathBuf) {
        let mut path = path;
        Self::ensure_ext(&mut path, "odt");
        match self.docs[self.active].save_to(&path) {
            Ok(()) => {
                self.clear_session();
                self.record_recent(&path);
                self.overlay = Overlay::None;
                self.flash(format!("Saved {}", self.doc().name));
                self.save_settings();
            }
            Err(e) => self.flash(format!("Could not save: {}", e)),
        }
    }

    fn open_preview(&mut self, ctx: &egui::Context) {
        let p = preview::build(ctx, self.doc(), &self.doc().name);
        // Open on the printed page that holds the cursor, even where the
        // page's own wrapping differs from the typing screen.
        let page = p.page_for_pos(self.doc().cursor);
        self.preview = Some(p);
        self.preview_zoom = 1;
        self.preview_scroll = 0.0;
        self.preview_scroll_max = 0.0;
        self.overlay = Overlay::Preview(page);
    }

    fn printer_choice(&self, printers: &[crate::printing::Printer]) -> usize {
        if !self.last_printer.is_empty() {
            printers.iter().position(|p| p.name == self.last_printer)
        } else {
            None
        }
        .or_else(|| printers.iter().position(|p| p.is_default))
        .unwrap_or(printers.len())
    }

    fn open_print(&mut self, ctx: &egui::Context, origin_preview: Option<usize>) {
        let name = self.doc().name.clone();
        let total_pages = if origin_preview.is_some() {
            self.preview
                .as_ref()
                .map(|p| p.pages.len())
                .unwrap_or(1)
        } else {
            preview::build(ctx, self.doc(), &name)
                .pages
                .len()
                .max(1)
        };

        // A screenshot is taken after only a moment, so give it the finished
        // list instead of the moment-while-looking state.
        if self.screenshot.is_some() {
            let printers = crate::printing::list_printers();
            let sel = self.printer_choice(&printers);
            let message = if printers.is_empty() {
                "No printer was found. Save as PDF file still works.".to_string()
            } else {
                String::new()
            };
            self.overlay = Overlay::Print(PrintState {
                printers,
                sel,
                scroll: 0,
                copies: "1".to_string(),
                pages: String::new(),
                duplex_idx: 0,
                source_idx: 0,
                focus: PrintFocus::List,
                message,
                message_error: false,
                total_pages,
                origin_preview,
                loading: false,
            });
            return;
        }

        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::printing::list_printers());
        });
        self.print_probe = Some(rx);
        self.overlay = Overlay::Print(PrintState {
            printers: Vec::new(),
            sel: 0,
            scroll: 0,
            copies: "1".to_string(),
            pages: String::new(),
            duplex_idx: 0,
            source_idx: 0,
            focus: PrintFocus::List,
            message: "Looking for printers...".to_string(),
            message_error: false,
            total_pages,
            origin_preview,
            loading: true,
        });
    }

    fn poll_print_probe(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.print_probe else {
            return;
        };
        match rx.try_recv() {
            Ok(printers) => {
                self.print_probe = None;
                let sel = self.printer_choice(&printers);
                if let Overlay::Print(st) = &mut self.overlay {
                    st.loading = false;
                    st.sel = sel;
                    st.printers = printers;
                    if st.printers.is_empty() {
                        st.message =
                            "No printer was found. Save as PDF file still works.".to_string();
                        st.message_error = false;
                    } else {
                        st.message.clear();
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.print_probe = None;
                if let Overlay::Print(st) = &mut self.overlay {
                    st.loading = false;
                    if st.printers.is_empty() {
                        st.message =
                            "No printer was found. Save as PDF file still works.".to_string();
                    }
                }
            }
        }
    }

    fn print_message(&mut self, message: impl Into<String>) {
        if let Overlay::Print(st) = &mut self.overlay {
            st.message = message.into();
            st.message_error = true;
        }
    }

    fn close_print(&mut self) {
        self.print_probe = None;
        let origin = if let Overlay::Print(st) = &self.overlay {
            st.origin_preview
        } else {
            None
        };
        self.overlay = match origin {
            Some(page) => Overlay::Preview(page),
            None => Overlay::None,
        };
    }

    fn print_now(&mut self, ctx: &egui::Context) {
        let (printer, copies_text, pages_text, job_opts, total, origin, loading) = match &self.overlay {
            Overlay::Print(st) => {
                let p_opt = st.printers.get(st.sel);
                let opts = if let Some(pr) = p_opt {
                    let duplex = if st.duplex_idx > 0 {
                        pr.capabilities
                            .duplex_key
                            .as_ref()
                            .zip(pr.capabilities.duplex_choices.get(st.duplex_idx - 1))
                            .map(|(k, c)| (k.clone(), c.value.clone()))
                    } else {
                        None
                    };
                    let source = if st.source_idx > 0 {
                        pr.capabilities
                            .source_key
                            .as_ref()
                            .zip(pr.capabilities.source_choices.get(st.source_idx - 1))
                            .map(|(k, c)| (k.clone(), c.value.clone()))
                    } else {
                        None
                    };
                    crate::printing::PrintJobOptions { duplex, source }
                } else {
                    crate::printing::PrintJobOptions::default()
                };
                (
                    p_opt.map(|p| p.name.clone()),
                    st.copies.clone(),
                    st.pages.clone(),
                    opts,
                    st.total_pages,
                    st.origin_preview,
                    st.loading,
                )
            }
            _ => return,
        };
        if loading {
            self.print_message("Still looking for printers. One moment...");
            return;
        }

        // The last row is the always-available Save as PDF file choice.
        let Some(printer) = printer else {
            let from_preview = origin.is_some();
            self.overlay = match origin {
                Some(page) => Overlay::Preview(page),
                None => Overlay::None,
            };
            self.pdf_from_preview = from_preview;
            self.exec(Cmd::PrintPdf, ctx);
            return;
        };

        let copies: u16 = match copies_text.trim().parse::<u16>() {
            Ok(n) if (1..=99).contains(&n) => n,
            _ => {
                self.print_message("Copies must be a number from 1 to 99");
                return;
            }
        };
        let selection = match crate::printing::page_numbers(&pages_text, total) {
            Ok(selection) => selection,
            Err(message) => {
                self.print_message(message);
                return;
            }
        };

        let p = if origin.is_some() {
            self.preview.clone()
        } else {
            Some(preview::build(
                ctx,
                self.doc(),
                &self.doc().name,
            ))
        };
        let Some(p) = p else {
            self.print_message("The preview is no longer available. Open it again.");
            return;
        };
        let indices: Option<Vec<usize>> = selection
            .as_ref()
            .map(|numbers| numbers.iter().map(|n| n - 1).collect());
        let exported = if let Some(indices) = &indices {
            crate::pdf::export_pdf_selection(&p, Some(indices))
        } else {
            crate::pdf::export_pdf(&p)
        };
        let bytes = match exported {
            Ok(bytes) => bytes,
            Err(e) => {
                self.print_message(format!("Could not prepare the pages: {e}"));
                return;
            }
        };

        let job_path = self.cfg_dir.join("print-job.pdf");
        if let Err(e) = std::fs::write(&job_path, &bytes) {
            self.print_message(format!("Could not prepare the print job: {e}"));
            return;
        }

        let title = Path::new(&self.doc().name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Document")
            .to_string();
        match crate::printing::print_pdf_with_options(&job_path, &printer, copies, &title, &job_opts) {
            Ok(_) => {
                let sheets = indices
                    .as_ref()
                    .map(|v| v.len())
                    .unwrap_or_else(|| p.pages.len())
                    .max(1);
                let pages = format!("{sheets} page{}", if sheets == 1 { "" } else { "s" });
                let copies = if copies > 1 {
                    format!(", {copies} copies")
                } else {
                    String::new()
                };
                self.last_printer = printer.clone();
                self.save_settings();
                self.close_print();
                self.flash(format!("Sent {pages}{copies} to {printer}"));
            }
            Err(e) => self.print_message(e),
        }
    }

    fn open_fonts(&mut self) {
        let sel = self
            .typing
            .font
            .unwrap_or(self.doc().base_font)
            .min(theme::URW_FACES.len() - 1);
        let size = self.typing.size.unwrap_or(self.doc().base_size);
        self.overlay = Overlay::Fonts(FontState {
            sel,
            scroll: 0,
            query: String::new(),
            size,
            orig_size: size,
        });
    }

    fn apply_font(&mut self, close: bool) {
        let (index, size, size_changed) = match &self.overlay {
            Overlay::Fonts(f) => (
                f.sel.min(theme::URW_FACES.len() - 1),
                f.size,
                f.size != f.orig_size,
            ),
            _ => return,
        };
        let has_block = self.doc().has_block();
        self.bump_doc_rev();
        if has_block {
            let doc = self.doc_mut();
            doc.begin_action();
            doc.set_font_on_block(Some(index));
            if size_changed {
                doc.set_size_on_block(Some(size));
            }
            self.typing.font = Some(index);
            if size_changed {
                self.typing.size = Some(size);
            }
            // Keep the block alive while the chooser stays open, so a face
            // click followed by a size click formats the same block.  Closing
            // the chooser ends the block as Apply used to.
            if close {
                self.doc_mut().block = None;
                self.sync_typing();
            }
        } else {
            let at_start = self.doc().cursor == Pos::default() && self.doc().paras[0].table.is_none();
            let char_font_none = self
                .doc()
                .chars_at(self.doc().cursor)
                .get(self.doc().cursor.c)
                .map(|ch| ch.style.font.is_none())
                .unwrap_or(true);
            if at_start {
                let doc = self.doc_mut();
                doc.begin_action();
                doc.base_font = index;
                if size_changed {
                    doc.base_size = size;
                }
                doc.dirty = true;
                self.typing.font = if char_font_none { None } else { Some(index) };
                if size_changed {
                    self.typing.size = Some(size);
                }
            } else {
                self.typing.font = Some(index);
                if size_changed {
                    self.typing.size = Some(size);
                }
            }
            self.after_typing_style_changed();
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Overlay::Fonts(f) = &mut self.overlay {
            // A click applies the face at once but leaves the chooser open so
            // a point size can follow.  The applied size becomes the new
            // starting point for the next click.
            f.orig_size = size;
        }
        self.save_settings();
        let name = theme::URW_FACES[index].wp_name;
        self.flash(format!("Font: {}  {}pt", name, size));
        self.after_edit();
    }

    fn open_files(&mut self, mode: FileMode) {
        let dir = self.doc_dir.clone();
        let name = if mode == FileMode::Save {
            self.doc().name.clone()
        } else {
            String::new()
        };
        let mut st = FileState {
            mode,
            dir,
            entries: Vec::new(),
            sel: 0,
            scroll: 0,
            name,
            message: String::new(),
        };
        refresh_entries(&mut st);
        self.overlay = Overlay::Files(st);
    }

    /// Unknown words, minus the ones the person ignored for this session.
    fn misspellings(&self) -> Vec<Miss> {
        dict::find_misspellings(self.doc(), &self.dict)
            .into_iter()
            .filter(|m| !self.ignored.contains(&m.word.to_lowercase()))
            .collect()
    }

    fn open_spell(&mut self) {
        let list = self.misspellings();
        let total = list.len();
        if list.is_empty() {
            self.flash("Spell check complete: no unknown words found");
            self.overlay = Overlay::None;
            return;
        }
        let sugg = self.dict.suggest(&list[0].word);
        self.overlay = Overlay::Spell(SpellState {
            list,
            idx: 0,
            sugg,
            sel: 0,
            message: String::new(),
            total,
        });
    }

    /// Ctrl+F2 fixes the marked word under the cursor; with the cursor
    /// anywhere else it runs the whole-document check as before.
    fn open_fix_at_cursor(&mut self) {
        let pos = self.doc().cursor;
        self.open_fix_at(pos);
    }

    fn open_fix_at(&mut self, pos: Pos) {
        let (start, end, word) = current_word(self.doc(), pos);
        let trimmed = word.trim_matches('\'');
        let ignored = self.ignored.contains(&trimmed.to_lowercase());
        if trimmed.is_empty() || ignored || !dict::flags(&self.dict, trimmed) {
            self.open_spell();
            return;
        }
        let sugg = self.dict.suggest(trimmed);
        self.overlay = Overlay::SpellFix(FixState {
            miss: Miss {
                p: pos.p,
                row: pos.row,
                col: pos.col,
                start,
                end,
                word: trimmed.to_string(),
            },
            sugg,
            sel: 0,
        });
    }

    fn open_thesaurus(&mut self) {
        let pos = self.doc().cursor;
        let (start, end, word) = current_word(self.doc(), pos);
        if word.is_empty() {
            self.flash("Place the cursor in a word first");
            return;
        }
        let results = dict::synonyms(&word);
        self.overlay = Overlay::Thesaurus(ThState {
            query: word.clone(),
            results,
            sel: 0,
            edited: false,
            word_para: pos.p,
            word_row: pos.row,
            word_col: pos.col,
            word_start: start,
            word_end: end,
            original: word,
        });
    }

    fn open_replace(&mut self) {
        let find = if self.last_search.is_empty() {
            self.doc().selected_text()
        } else {
            self.last_search.clone()
        };
        self.overlay = Overlay::Replace(ReplaceState {
            find,
            replace: String::new(),
            field: 0,
            message: String::new(),
        });
    }

    // ----- searching ---------------------------------------------------

    fn find_from(&mut self, needle: &str, backward: bool) {
        self.last_search = needle.to_string();
        let from = self.doc().cursor;
        if let Some((a, b)) = find_in_doc(self.doc(), needle, from, backward, true) {
            self.doc_mut().block = Some((a, b));
            self.doc_mut().cursor = b;
            self.sel_anchor = Some(a);
            self.goal_col = None;
            self.sync_typing();
            self.flash("Found");
        } else {
            self.flash(format!("'{}' not found", needle));
        }
    }

    fn replace_next(&mut self) {
        let (find, repl) = match &self.overlay {
            Overlay::Replace(r) => (r.find.clone(), r.replace.clone()),
            _ => return,
        };
        if find.is_empty() {
            return;
        }
        let from = self.doc().cursor;
        if let Some((a, b)) = find_in_doc(self.doc(), &find, from, false, true) {
            let style = self.doc().chars_at(a)
                .get(a.c)
                .map(|c| c.style)
                .unwrap_or_default();
            self.doc_mut().begin_action();
            let d = self.doc_mut();
            d.block = Some((a, b));
            d.delete_block();
            d.cursor = a;
            d.insert_text(&repl, style);
            self.sync_typing();
            if let Overlay::Replace(r) = &mut self.overlay {
                r.message = "Replaced 1".to_string();
            }
        } else if let Overlay::Replace(r) = &mut self.overlay {
            r.message = "Not found".to_string();
        }
    }

    fn replace_all(&mut self) {
        let (find, repl) = match &self.overlay {
            Overlay::Replace(r) => (r.find.clone(), r.replace.clone()),
            _ => return,
        };
        if find.is_empty() {
            return;
        }
        let mut count = 0;
        self.docs[self.active].begin_action();
        let mut search = Pos::default();
        loop {
            let Some((a, b)) = find_in_doc(self.doc(), &find, search, false, false) else {
                break;
            };
            let style = self.doc().chars_at(a)
                .get(a.c)
                .map(|c| c.style)
                .unwrap_or_default();
            let d = self.doc_mut();
            d.block = Some((a, b));
            d.delete_block();
            d.cursor = a;
            d.insert_text(&repl, style);
            count += 1;
            search = d.cursor;
            if count > 1000 {
                break;
            }
        }
        if count > 0 {
            self.sync_typing();
        }
        if let Overlay::Replace(r) = &mut self.overlay {
            r.message = format!("Replaced {}", count);
        }
    }

    // ----- spell / thesaurus actions -----------------------------------

    fn spell_refresh(&mut self) {
        let list = self.misspellings();
        let finished = {
            let Overlay::Spell(st) = &mut self.overlay else {
                return;
            };
            if st.idx >= list.len() {
                Some(st.total)
            } else {
                st.list = list;
                st.sugg = self.dict.suggest(&st.list[st.idx].word);
                st.sel = 0;
                None
            }
        };
        if let Some(done) = finished {
            self.overlay = Overlay::None;
            self.flash(format!("Spell check finished ({} words checked)", done));
        }
    }

    fn spell_change(&mut self) {
        let (miss, replacement) = {
            let Overlay::Spell(st) = &self.overlay else {
                return;
            };
            let Some(m) = st.list.get(st.idx).cloned() else {
                return;
            };
            let sug = st
                .sugg
                .get(st.sel)
                .cloned()
                .unwrap_or_else(|| m.word.clone());
            (m, sug)
        };
        self.replace_miss(&miss, &replacement);
        if let Overlay::Spell(st) = &mut self.overlay {
            st.total += 1;
        }
        self.spell_refresh();
    }

    fn replace_miss(&mut self, miss: &Miss, replacement: &str) {
        let start_pos = Pos::cell(miss.p, miss.row, miss.col, miss.start);
        let style = self.doc().chars_at(start_pos)
            .get(miss.start)
            .map(|c| c.style)
            .unwrap_or_default();
        let d = self.doc_mut();
        d.begin_action();
        d.block = Some((
            start_pos,
            Pos::cell(miss.p, miss.row, miss.col, miss.end),
        ));
        d.delete_block();
        d.cursor = start_pos;
        d.insert_text(replacement, style);
        self.sync_typing();
    }

    fn fix_change(&mut self, pick: Option<usize>) {
        let (miss, replacement) = {
            let Overlay::SpellFix(st) = &self.overlay else {
                return;
            };
            let idx = pick.unwrap_or(st.sel);
            let Some(sugg) = st.sugg.get(idx).cloned() else {
                return;
            };
            (st.miss.clone(), sugg)
        };
        self.overlay = Overlay::None;
        self.replace_miss(&miss, &replacement);
        self.flash(format!("Changed \"{}\" to \"{}\"", miss.word, replacement));
    }

    fn fix_ignore(&mut self) {
        let word = if let Overlay::SpellFix(st) = &self.overlay {
            st.miss.word.to_lowercase()
        } else {
            return;
        };
        self.ignored.insert(word.clone());
        self.overlay = Overlay::None;
        self.flash(format!("Ignoring \"{}\" for this session", word));
    }

    fn fix_add(&mut self) {
        let word = if let Overlay::SpellFix(st) = &self.overlay {
            st.miss.word.clone()
        } else {
            return;
        };
        if word.is_empty() {
            return;
        }
        self.dict.add(&word);
        self.overlay = Overlay::None;
        self.flash(format!("\"{}\" added to your dictionary", word));
    }

    fn spell_ignore(&mut self) {
        if let Overlay::Spell(st) = &mut self.overlay {
            st.idx += 1;
            st.message.clear();
        }
        self.spell_refresh();
    }

    fn spell_add(&mut self) {
        let word = if let Overlay::Spell(st) = &self.overlay {
            st.list.get(st.idx).map(|m| m.word.clone()).unwrap_or_default()
        } else {
            return;
        };
        if !word.is_empty() {
            self.dict.add(&word);
        }
        if let Overlay::Spell(st) = &mut self.overlay {
            st.idx += 1;
            st.message = "Added to dictionary".to_string();
        }
        self.spell_refresh();
    }

    fn thesaurus_apply(&mut self) {
        let (replacement, word_para, word_row, word_col, word_start, word_end) = {
            let Overlay::Thesaurus(t) = &self.overlay else {
                return;
            };
            let Some(word) = t.results.get(t.sel).cloned() else {
                return;
            };
            (word, t.word_para, t.word_row, t.word_col, t.word_start, t.word_end)
        };
        let start_pos = Pos::cell(word_para, word_row, word_col, word_start);
        let style = self.doc().chars_at(start_pos)
            .get(word_start)
            .map(|c| c.style)
            .unwrap_or_default();
        let d = self.doc_mut();
        d.begin_action();
        d.block = Some((
            start_pos,
            Pos::cell(word_para, word_row, word_col, word_end),
        ));
        d.delete_block();
        d.cursor = start_pos;
        d.insert_text(&replacement, style);
        self.sync_typing();
        self.overlay = Overlay::None;
        self.flash(format!("Replaced with '{}'", replacement));
    }

    fn thesaurus_refresh(&mut self) {
        let query = if let Overlay::Thesaurus(t) = &self.overlay {
            t.query.clone()
        } else {
            return;
        };
        let results = dict::synonyms(&query);
        if let Overlay::Thesaurus(t) = &mut self.overlay {
            t.results = results;
            t.sel = 0;
        }
    }

}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.time = ctx.input(|i| i.time);
        if self.pending_preview {
            self.pending_preview = false;
            let name = self.doc().name.clone();
            let p = preview::build(ctx, self.doc(), &name);
            self.preview = Some(p);
            self.overlay = Overlay::Preview(0);
        }
        if self.pending_print {
            self.pending_print = false;
            self.open_print(ctx, None);
        }
        if matches!(self.overlay, Overlay::Print(_)) {
            self.poll_print_probe(ctx);
        } else if self.print_probe.is_some() {
            self.print_probe = None;
        }
        if self.screenshot.is_some() {
            self.shot_tick(ctx);
        }

        let title = format!("DocPerfect - {} (Doc {})", self.doc().name, self.active + 1);
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }

        let screen = ctx.screen_rect();
        let m = self.metrics(ctx);
        let geo = self.geometry(screen, &m);
        self.content_cols = geo.content_cols;
        self.lines = layout_doc(self.doc(), geo.content_cols);
        self.rows = geo.rows;

        if self.screenshot.is_none() {
            self.handle_input(ctx);
            self.lines = layout_doc(self.doc(), geo.content_cols);
            self.ensure_visible(&geo, &m);
        } else {
            self.docs[self.active].scroll = 0;
        }
        if self.pending_fix {
            self.pending_fix = false;
            self.open_fix_at_cursor();
        }
        if !matches!(self.overlay, Overlay::Splash) {
            self.refresh_page_map(ctx);
        }

        self.draw(ctx, &m, &geo);

        if self.screenshot.is_none() {
            self.autosave_tick();
            // Keep the cursor blink and transient messages alive.
            ctx.request_repaint_after(Duration::from_millis(450));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.screenshot.is_none() {
            if self.docs.iter().any(|d| d.dirty) {
                self.save_session();
            } else {
                self.clear_session();
            }
            self.save_settings();
        }
    }
}

impl App {
    fn shot_tick(&mut self, ctx: &egui::Context) {
        self.frame_no += 1;
        // Keep drawing even though the window never takes focus.
        ctx.request_repaint();

        if self.shot_taken {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let waited = self.shot_start.elapsed();

        // Draw about 120 frames first, so fonts and the first layout are
        // settled.  Some machines only hand out one buffer swap per second
        // for an unfocused window, so also take the picture after a short
        // grace period rather than making the caller wait a minute or more.
        if !self.shot_requested && (self.frame_no >= 120 || waited >= Duration::from_secs(3)) {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        } else if self.shot_requested && waited >= Duration::from_secs(20) {
            // Never hang a check if the window system never sends the
            // picture back.
            eprintln!("timed out waiting for the screenshot");
            self.shot_taken = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        });
        if let Some(image) = shot {
            if let Some(path) = &self.screenshot {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let mut buf: Vec<u8> = Vec::with_capacity(image.pixels.len() * 4);
                for p in &image.pixels {
                    buf.extend_from_slice(&p.to_array());
                }
                let res = image::save_buffer(
                    path,
                    &buf,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                );
                match res {
                    Ok(()) => println!("screenshot saved to {}", path.display()),
                    Err(e) => eprintln!("could not save screenshot: {e}"),
                }
            }
            self.shot_taken = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

// A tiny helper so word movement can be computed without changing the real
// cursor: Doc is not Clone, so build a light copy of the paragraphs.
trait CloneForMove {
    fn clone_for_move(&self) -> Doc;
}

impl CloneForMove for Doc {
    fn clone_for_move(&self) -> Doc {
        let mut d = Doc::new(&self.name);
        d.paras = self.paras.clone();
        d.cursor = self.cursor;
        d.spacing = self.spacing;
        d.styles = self.styles.clone();
        d.tab_stops = self.tab_stops.clone();
        d
    }
}

