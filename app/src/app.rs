//! The application: classic terminal-style chrome, editing, menus, dialogs,
//! spell checking, print preview and the screenshot mode.

use crate::chrome;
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

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cmd {
    NewDoc,
    Open,
    Save,
    SaveAs,
    TextOut,
    Summary,
    PrintPreview,
    Print,
    PrintPdf,
    PageSetup,
    Setup,
    Exit,
    Undo,
    Redo,
    SelectBlock,
    SelectAll,
    SelectSentence,
    SelectParagraph,
    UpperCase,
    LowerCase,
    Copy,
    Cut,
    Paste,
    PastePlain,
    EraseBlock,
    Reveal,
    Find,
    FindBack,
    FindNext,
    FindPrev,
    Replace,
    Center,
    FlushRight,
    AlignLeft,
    JustifyFull,
    PageBreak,
    Spacing(u8),
    Date,
    Time,
    WordCount,
    Spell,
    SpellAll,
    ToggleMarks,
    ToggleLegend,
    Thesaurus,
    SwitchDoc,
    Bold,
    Underline,
    Italic,
    Superscript,
    Subscript,
    Strikeout,
    SmallCaps,
    DoubleUnderline,
    Redline,
    PrintColor,
    Normal,
    BaseFont,
    TabSet,
    HeaderFooter,
    PageNumbering,
    ParagraphFormat,
    DoubleIndent,
    BlockProtect,
    SectionLayout,
    CenterPage,
    AutoHyphenation,
    Styles,
    InsertFootnote,
    EditFootnotes,
    InsertEndnote,
    EditEndnotes,
    Help,
    KeyGuide,
    WelcomeNote,
    About,
    Larger,
    Smaller,
    Top,
    Bottom,
    GoToPage,
    WordLeft,
    WordRight,
    TableCreate,
    TableEdit,
    Outline(u8),
    Columns,
    ColumnBreak,
    TableOfContents,
    MacroRecord,
    MacroStop,
    MacroPlay,
    InsertDingbat,
    InsertSpecialChar,
    InsertNbsp,
    InsertSoftHyphen,
}

struct MenuItem {
    label: &'static str,
    hotkey: usize,
    shortcut: &'static str,
    cmd: Cmd,
}

impl MenuItem {
    fn hotkey_char(&self) -> Option<char> {
        self.label.chars().nth(self.hotkey)
    }
}

struct SubmenuDef {
    label: &'static str,
    hotkey: usize,
    rows: Vec<Row>,
}

impl SubmenuDef {
    fn hotkey_char(&self) -> Option<char> {
        self.label.chars().nth(self.hotkey)
    }
}

enum Row {
    Item(MenuItem),
    Submenu(SubmenuDef),
    Sep,
}

struct MenuDef {
    title: &'static str,
    hotkey: usize,
    rows: Vec<Row>,
}

impl MenuDef {
    fn hotkey_char(&self) -> Option<char> {
        self.title.chars().nth(self.hotkey)
    }
}

fn item(label: &'static str, hotkey: usize, shortcut: &'static str, cmd: Cmd) -> Row {
    Row::Item(MenuItem {
        label,
        hotkey,
        shortcut,
        cmd,
    })
}

fn submenu(label: &'static str, hotkey: usize, rows: Vec<Row>) -> Row {
    Row::Submenu(SubmenuDef { label, hotkey, rows })
}

fn find_in_rows<'a>(
    rows: &'a [Row],
    matches: &mut dyn FnMut(&MenuItem) -> bool,
) -> Option<&'a MenuItem> {
    for row in rows {
        match row {
            Row::Item(it) if matches(it) => return Some(it),
            Row::Item(_) | Row::Sep => {}
            Row::Submenu(sm) => {
                if let Some(it) = find_in_rows(&sm.rows, matches) {
                    return Some(it);
                }
            }
        }
    }
    None
}

fn find_command_title(menus: &[MenuDef], cmd: Cmd) -> Option<String> {
    for menu in menus {
        if let Some(it) = find_in_rows(&menu.rows, &mut |it| it.cmd == cmd) {
            return Some(it.label.to_string());
        }
    }
    None
}

fn find_cmd_by_title(menus: &[MenuDef], title: &str) -> Option<Cmd> {
    for menu in menus {
        if let Some(it) = find_in_rows(&menu.rows, &mut |it| it.label == title) {
            return Some(it.cmd);
        }
    }
    None
}

fn key_to_ascii_letter(key: Key) -> Option<char> {
    match key {
        Key::A => Some('a'),
        Key::B => Some('b'),
        Key::C => Some('c'),
        Key::D => Some('d'),
        Key::E => Some('e'),
        Key::F => Some('f'),
        Key::G => Some('g'),
        Key::H => Some('h'),
        Key::I => Some('i'),
        Key::J => Some('j'),
        Key::K => Some('k'),
        Key::L => Some('l'),
        Key::M => Some('m'),
        Key::N => Some('n'),
        Key::O => Some('o'),
        Key::P => Some('p'),
        Key::Q => Some('q'),
        Key::R => Some('r'),
        Key::S => Some('s'),
        Key::T => Some('t'),
        Key::U => Some('u'),
        Key::V => Some('v'),
        Key::W => Some('w'),
        Key::X => Some('x'),
        Key::Y => Some('y'),
        Key::Z => Some('z'),
        _ => None,
    }
}

fn menus() -> Vec<MenuDef> {
    vec![
        MenuDef {
            title: "File",
            hotkey: 0,
            rows: vec![
                item("New Document", 0, "Ctrl+N", Cmd::NewDoc),
                item("Open...", 0, "Ctrl+O / F5", Cmd::Open),
                Row::Sep,
                item("Save", 0, "F10", Cmd::Save),
                item("Save As...", 5, "", Cmd::SaveAs),
                item("Text Out...", 0, "", Cmd::TextOut),
                item("Export to PDF...", 0, "", Cmd::PrintPdf),
                Row::Sep,
                item("Page Setup...", 2, "", Cmd::PageSetup),
                item("Print Preview...", 9, "Shift+F7", Cmd::PrintPreview),
                item("Print...", 0, "Ctrl+P", Cmd::Print),
                Row::Sep,
                item("Document Summary...", 0, "", Cmd::Summary),
                item("Setup...", 3, "Shift+F1", Cmd::Setup),
                Row::Sep,
                item("Exit", 1, "F7", Cmd::Exit),
            ],
        },
        MenuDef {
            title: "Edit",
            hotkey: 0,
            rows: vec![
                item("Undo", 0, "Ctrl+Z", Cmd::Undo),
                item("Redo", 0, "Ctrl+Y", Cmd::Redo),
                Row::Sep,
                item("Select Block", 7, "Alt+F4", Cmd::SelectBlock),
                item("Select All", 7, "Ctrl+A", Cmd::SelectAll),
                item("Select Sentence", 7, "", Cmd::SelectSentence),
                item("Select Paragraph", 11, "", Cmd::SelectParagraph),
                Row::Sep,
                item("Convert Case to Upper", 1, "", Cmd::UpperCase),
                item("Convert Case to Lower", 16, "", Cmd::LowerCase),
                Row::Sep,
                item("Copy", 0, "Ctrl+C", Cmd::Copy),
                item("Cut", 2, "Ctrl+X", Cmd::Cut),
                item("Paste", 0, "Ctrl+V", Cmd::Paste),
                item("Paste Plain Text", 10, "Ctrl+Shift+V", Cmd::PastePlain),
                item("Erase Block", 0, "Del", Cmd::EraseBlock),
            ],
        },
        MenuDef {
            title: "View",
            hotkey: 0,
            rows: vec![
                item("Reveal Codes", 0, "Alt+F3", Cmd::Reveal),
                item("Function Key Bar", 0, "", Cmd::ToggleLegend),
                Row::Sep,
                item("Switch Document", 0, "Shift+F3", Cmd::SwitchDoc),
            ],
        },
        MenuDef {
            title: "Search",
            hotkey: 0,
            rows: vec![
                item("Forward Search...", 0, "F2", Cmd::Find),
                item("Backward Search...", 0, "Shift+F2", Cmd::FindBack),
                item("Next", 0, "F2", Cmd::FindNext),
                item("Previous", 0, "Shift+F2", Cmd::FindPrev),
                Row::Sep,
                item("Replace...", 0, "Alt+F2", Cmd::Replace),
                Row::Sep,
                item("Go to Beginning", 8, "Ctrl+Home", Cmd::Top),
                item("Go to End", 6, "Ctrl+End", Cmd::Bottom),
                item("Go to Page...", 7, "", Cmd::GoToPage),
            ],
        },
        MenuDef {
            title: "Layout",
            hotkey: 0,
            rows: vec![
                submenu(
                    "Paragraph",
                    0,
                    vec![
                        item("Justify Full", 0, "", Cmd::JustifyFull),
                        item("Center", 0, "Shift+F6", Cmd::Center),
                        item("Flush Right", 0, "Alt+F6", Cmd::FlushRight),
                        item("Align Left", 0, "", Cmd::AlignLeft),
                        Row::Sep,
                        item("Single Spacing", 0, "", Cmd::Spacing(100)),
                        item("1.5 Line Spacing", 0, "", Cmd::Spacing(150)),
                        item("Double Spacing", 0, "", Cmd::Spacing(200)),
                        Row::Sep,
                        item("Paragraph Format...", 0, "", Cmd::ParagraphFormat),
                        item("Double Indent", 7, "Shift+F4", Cmd::DoubleIndent),
                        item("Block Protect", 0, "", Cmd::BlockProtect),
                        item("Hard Page Break", 0, "Alt+Enter", Cmd::PageBreak),
                    ],
                ),
                submenu(
                    "Outline",
                    0,
                    vec![
                        item("Outline 1", 3, "", Cmd::Outline(1)),
                        item("Outline 2", 8, "", Cmd::Outline(2)),
                        item("Outline 3", 8, "", Cmd::Outline(3)),
                        item("Outline Clear", 12, "", Cmd::Outline(0)),
                    ],
                ),
                submenu(
                    "Columns",
                    0,
                    vec![
                        item("Columns...", 0, "", Cmd::Columns),
                        item("Column Break", 7, "", Cmd::ColumnBreak),
                    ],
                ),
                submenu(
                    "Tabs & Pages",
                    0,
                    vec![
                        item("Tab Set...", 0, "", Cmd::TabSet),
                        item("Headers / Footers...", 0, "", Cmd::HeaderFooter),
                        item("Page Numbering...", 0, "", Cmd::PageNumbering),
                        item("Section Layout...", 0, "", Cmd::SectionLayout),
                        item("Center Current Page", 0, "", Cmd::CenterPage),
                        item("Auto Hyphenation", 0, "", Cmd::AutoHyphenation),
                    ],
                ),
                submenu(
                    "Styles & Notes",
                    0,
                    vec![
                        item("Styles...", 0, "Alt+F8", Cmd::Styles),
                        Row::Sep,
                        item("Footnote...", 0, "Ctrl+Shift+F", Cmd::InsertFootnote),
                        item("Footnotes & Options...", 12, "", Cmd::EditFootnotes),
                        item("Endnote...", 0, "Ctrl+Shift+E", Cmd::InsertEndnote),
                        item("Endnotes & Options...", 1, "", Cmd::EditEndnotes),
                        Row::Sep,
                        item("Table of Contents...", 9, "", Cmd::TableOfContents),
                    ],
                ),
            ],
        },
        MenuDef {
            title: "Tools",
            hotkey: 0,
            rows: vec![
                item("Spell Check...", 0, "Ctrl+F2", Cmd::Spell),
                item("Spell Check Whole Document", 12, "", Cmd::SpellAll),
                item("Mark Misspellings As You Type", 0, "", Cmd::ToggleMarks),
                item("Thesaurus...", 0, "Alt+F1", Cmd::Thesaurus),
                Row::Sep,
                submenu(
                    "Insert",
                    0,
                    vec![
                        item("Date", 0, "Shift+F5", Cmd::Date),
                        item("Time", 0, "", Cmd::Time),
                        item("Special Character...", 0, "Ctrl+Shift+U", Cmd::InsertSpecialChar),
                        item("Dingbat...", 4, "", Cmd::InsertDingbat),
                        item("Non-Breaking Space", 0, "Ctrl+Shift+Space", Cmd::InsertNbsp),
                        item("Soft Hyphen", 5, "Ctrl+-", Cmd::InsertSoftHyphen),
                    ],
                ),
                item("Word Count", 5, "", Cmd::WordCount),
                Row::Sep,
                item("Record Macro...", 4, "Ctrl+F10", Cmd::MacroRecord),
                item("Stop Recording", 3, "", Cmd::MacroStop),
                item("Play Macro...", 1, "Ctrl+F11", Cmd::MacroPlay),
            ],
        },
        MenuDef {
            title: "Font",
            hotkey: 1,
            rows: vec![
                item("Base Font...", 5, "Ctrl+F8", Cmd::BaseFont),
                Row::Sep,
                item("Bold", 0, "F6", Cmd::Bold),
                item("Underline", 0, "F8", Cmd::Underline),
                item("Double Underline", 0, "Ctrl+Shift+D", Cmd::DoubleUnderline),
                item("Italic", 0, "Ctrl+I", Cmd::Italic),
                item("Superscript", 0, "Ctrl+.", Cmd::Superscript),
                item("Subscript", 7, "Ctrl+,", Cmd::Subscript),
                item("Strikeout", 4, "Ctrl+K", Cmd::Strikeout),
                item("Small Caps", 6, "Ctrl+Shift+K", Cmd::SmallCaps),
                item("Redline", 0, "Ctrl+Shift+R", Cmd::Redline),
                item("Print Color...", 7, "", Cmd::PrintColor),
                item("Normal", 0, "Ctrl+0", Cmd::Normal),
                Row::Sep,
                item("Larger Text", 0, "", Cmd::Larger),
                item("Smaller Text", 2, "", Cmd::Smaller),
            ],
        },
        MenuDef {
            title: "Table",
            hotkey: 1,
            rows: vec![
                item("Create Table...", 0, "Alt+F7", Cmd::TableCreate),
                item("Table Edit...", 6, "Ctrl+F7", Cmd::TableEdit),
            ],
        },
        MenuDef {
            title: "Help",
            hotkey: 0,
            rows: vec![
                item("Help", 0, "F3", Cmd::Help),
                item("Key Guide", 0, "", Cmd::KeyGuide),
                item("Welcome Note", 0, "", Cmd::WelcomeNote),
                Row::Sep,
                item("About DocPerfect", 0, "", Cmd::About),
            ],
        },
    ]
}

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
    ConfirmExit,
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum VLineKind {
    Text { start: usize, end: usize },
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
}

struct MenuMetrics {
    row_h: f32,
    sep_h: f32,
    font_sz: f32,
    width: f32,
    height: f32,
}

fn menu_metrics(
    painter: &egui::Painter,
    m: &Metrics,
    rows: &[Row],
    max_avail_h: f32,
) -> MenuMetrics {
    let sep_count = rows.iter().filter(|r| matches!(r, Row::Sep)).count();
    let selectable_count = rows
        .iter()
        .filter(|r| !matches!(r, Row::Sep))
        .count();
    let base_row_h = m.cell_h + 2.0;
    let sep_h = 7.0_f32;
    let raw_h =
        selectable_count as f32 * base_row_h + sep_count as f32 * sep_h + 6.0;
    let row_h = if raw_h > max_avail_h && selectable_count > 0 {
        ((max_avail_h - sep_count as f32 * sep_h - 6.0)
            / selectable_count as f32)
            .clamp(14.0, base_row_h)
    } else {
        base_row_h
    };
    let font_sz = (row_h * 0.72).min(m.glyph).max(10.0);
    let font = FontId::new(font_sz, theme::mono_family(Style::default()));
    let mut width: f32 = 180.0;
    for row in rows {
        match row {
            Row::Item(it) => {
                let a = painter
                    .layout_no_wrap(it.label.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                let b = painter
                    .layout_no_wrap(
                        it.shortcut.to_owned(),
                        font.clone(),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                width = width.max(a + b + 56.0);
            }
            Row::Submenu(sm) => {
                let a = painter
                    .layout_no_wrap(sm.label.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x;
                width = width.max(a + 48.0);
            }
            Row::Sep => {}
        }
    }
    let mut height = 6.0;
    for row in rows {
        height += match row {
            Row::Sep => sep_h,
            _ => row_h,
        };
    }
    MenuMetrics {
        row_h,
        sep_h,
        font_sz,
        width,
        height,
    }
}

fn paint_menu_panel(painter: &egui::Painter, pal: &Palette, rect: Rect) {
    painter.rect_filled(
        Rect::from_min_max(
            rect.min + Vec2::new(4.0, 5.0),
            rect.max + Vec2::new(4.0, 5.0),
        ),
        0.0,
        Color32::from_black_alpha(110),
    );
    painter.rect_filled(rect, 0.0, pal.ui_bg);
    painter.rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0_f32, pal.ui_border),
        egui::StrokeKind::Inside,
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 1.5, rect.top() + 1.5),
            Pos2::new(rect.right() - 1.5, rect.top() + 1.5),
        ],
        Stroke::new(1.0_f32, pal.ui_hi),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 1.5, rect.top() + 1.5),
            Pos2::new(rect.left() + 1.5, rect.bottom() - 1.5),
        ],
        Stroke::new(1.0_f32, pal.ui_hi),
    );
}

fn paint_menu_separator(
    painter: &egui::Painter,
    pal: &Palette,
    rect: Rect,
    y: f32,
) {
    let rule_color = Color32::from_rgba_unmultiplied(
        pal.ui_border.r(),
        pal.ui_border.g(),
        pal.ui_border.b(),
        115,
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 8.0, y + 3.0),
            Pos2::new(rect.right() - 8.0, y + 3.0),
        ],
        Stroke::new(1.0_f32, rule_color),
    );
    painter.line_segment(
        [
            Pos2::new(rect.left() + 8.0, y + 4.0),
            Pos2::new(rect.right() - 8.0, y + 4.0),
        ],
        Stroke::new(1.0_f32, pal.ui_hi),
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_menu_row(
    painter: &egui::Painter,
    pal: &Palette,
    r: Rect,
    font: &FontId,
    font_sz: f32,
    label: &str,
    hotkey: usize,
    shortcut: &str,
    active: bool,
    checked: bool,
    submenu_arrow: bool,
) {
    if active {
        painter.rect_filled(r, 0.0, pal.ui_sel_bg);
    }
    let fg = if active { pal.ui_sel_fg } else { pal.ui_fg };
    let hk_fg = if active { pal.ui_sel_fg } else { pal.ui_hotkey };
    if checked {
        let cx = r.left() + 5.0;
        let cy = r.center().y;
        let ck_stroke = Stroke::new(1.7_f32, hk_fg);
        painter.line_segment(
            [Pos2::new(cx, cy + 0.5), Pos2::new(cx + 3.0, cy + 3.5)],
            ck_stroke,
        );
        painter.line_segment(
            [Pos2::new(cx + 3.0, cy + 3.5), Pos2::new(cx + 8.5, cy - 3.5)],
            ck_stroke,
        );
    }
    let mut job = egui::text::LayoutJob::default();
    let norm_fmt = egui::TextFormat {
        font_id: font.clone(),
        color: fg,
        ..Default::default()
    };
    let hk_fmt = egui::TextFormat {
        font_id: FontId::new(
            font_sz,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        ),
        color: hk_fg,
        ..Default::default()
    };
    for (ci, ch) in label.chars().enumerate() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        job.append(
            s,
            0.0,
            if ci == hotkey {
                hk_fmt.clone()
            } else {
                norm_fmt.clone()
            },
        );
    }
    let galley = painter.layout_job(job);
    painter.galley(
        Pos2::new(r.left() + 20.0, r.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    if !shortcut.is_empty() {
        painter.text(
            Pos2::new(r.right() - 10.0, r.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            font.clone(),
            if active { pal.ui_sel_fg } else { pal.ui_dim },
        );
    } else if submenu_arrow {
        painter.text(
            Pos2::new(r.right() - 10.0, r.center().y),
            Align2::RIGHT_CENTER,
            "\u{25B8}",
            font.clone(),
            if active { pal.ui_sel_fg } else { pal.ui_dim },
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CodeKind {
    Text,
    DocHeader,
    Format,
    Structural,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CodeAction {
    None,
    Char,
    HardReturn,
    CellEnd,
    InlineAttr { attr: model::StyleAttr, is_on: bool },
    PendingAttr { attr: model::StyleAttr, is_on: bool },
    ParaPageBreak,
    ParaColBreak,
    ParaSection,
    ParaCenterPage,
    ParaKeepTogether,
    ParaKeepWithNext,
    ParaOutline,
    ParaStyle,
    ParaAlign,
    ParaIndent,
    ParaRightIndent,
    ParaDoubleIndent,
    ParaHanging,
    DocBaseFont,
    DocHeaderFooter(u8),
    DocPageNum,
    DocTabs,
    DocColumns,
    DocHyphenation,
    Footnote(u32),
    Endnote(u32),
}

struct CodeChunk {
    text: String,
    kind: CodeKind,
    pos: Pos,
    break_after: bool,
    style_before: Style,
    action: CodeAction,
    /// Index in `collect_base_code_chunks()`, or `None` for synthesized pending codes.
    base_idx: Option<usize>,
}

impl CodeChunk {
    fn is_code(&self) -> bool {
        self.kind != CodeKind::Text
    }

    fn is_nav_stop(&self) -> bool {
        self.kind != CodeKind::DocHeader && self.action != CodeAction::None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RevealDelResult {
    NotCode,
    Deleted,
    Blocked,
}

fn effective_style_eq(a: Style, b: Style, base_font: usize, base_size: u8) -> bool {
    a.bold == b.bold
        && a.underline == b.underline
        && a.double_underline == b.double_underline
        && a.italic == b.italic
        && a.superscript == b.superscript
        && a.subscript == b.subscript
        && a.strikeout == b.strikeout
        && a.small_caps == b.small_caps
        && a.redline == b.redline
        && a.color == b.color
        && a.font.unwrap_or(base_font) == b.font.unwrap_or(base_font)
        && a.size.unwrap_or(base_size) == b.size.unwrap_or(base_size)
}

fn style_flag_get(s: Style, attr: model::StyleAttr) -> bool {
    match attr {
        model::StyleAttr::Bold => s.bold,
        model::StyleAttr::Underline => s.underline,
        model::StyleAttr::DoubleUnderline => s.double_underline,
        model::StyleAttr::Italic => s.italic,
        model::StyleAttr::Superscript => s.superscript,
        model::StyleAttr::Subscript => s.subscript,
        model::StyleAttr::Strikeout => s.strikeout,
        model::StyleAttr::SmallCaps => s.small_caps,
        model::StyleAttr::Redline => s.redline,
        model::StyleAttr::FontAndSize | model::StyleAttr::Color => false,
    }
}

fn style_flag_set(s: &mut Style, attr: model::StyleAttr, val: bool) {
    match attr {
        model::StyleAttr::Bold => s.bold = val,
        model::StyleAttr::Underline => s.underline = val,
        model::StyleAttr::DoubleUnderline => s.double_underline = val,
        model::StyleAttr::Italic => s.italic = val,
        model::StyleAttr::Superscript => s.superscript = val,
        model::StyleAttr::Subscript => s.subscript = val,
        model::StyleAttr::Strikeout => s.strikeout = val,
        model::StyleAttr::SmallCaps => s.small_caps = val,
        model::StyleAttr::Redline => s.redline = val,
        model::StyleAttr::FontAndSize | model::StyleAttr::Color => {}
    }
}

const PAIRED_ATTRS_OPEN: [(model::StyleAttr, &str, &str); 9] = [
    (model::StyleAttr::Bold, "[Bold On]", "[Bold Off]"),
    (model::StyleAttr::Underline, "[Und On]", "[Und Off]"),
    (model::StyleAttr::DoubleUnderline, "[Dbl Und On]", "[Dbl Und Off]"),
    (model::StyleAttr::Italic, "[Ital On]", "[Ital Off]"),
    (model::StyleAttr::Superscript, "[Suprscpt On]", "[Suprscpt Off]"),
    (model::StyleAttr::Subscript, "[Subscpt On]", "[Subscpt Off]"),
    (model::StyleAttr::Strikeout, "[StkOut On]", "[StkOut Off]"),
    (model::StyleAttr::SmallCaps, "[Sm Cap On]", "[Sm Cap Off]"),
    (model::StyleAttr::Redline, "[Redln On]", "[Redln Off]"),
];

struct CodesLayout {
    pane: Rect,
    ruler_h: f32,
    font: FontId,
    code_font: FontId,
    placed: Vec<(Rect, usize)>,
    cursor_idx: Option<usize>,
    doc_header_divider_y: Option<f32>,
    scroll_row: usize,
    visible_rows: usize,
    total_rows: usize,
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

        let mut docs = Vec::new();
        let mut recovered = false;
        if screenshot.is_none() {
            if let Ok(text) = std::fs::read_to_string(cfg_dir.join("session.wpd")) {
                let mut d = Doc::from_markup("RECOVERED.ODT", &text);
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
            docs.push(d);
        }

        if let Some(path) = &open_file {
            match Doc::open(path) {
                Ok(mut d) => {
                    d.scroll = 0;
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
        let screen = chrome::content_rect(screen);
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
                VLineKind::TableTop => true,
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
            "theme={}\nfont={}\nlegend={}\nsplash={}\nauto_fractions={}\nspellmarks={}\ndocdir={}\nprinter={}\n",
            self.pal().name,
            self.font_size,
            if self.show_legend { 1 } else { 0 },
            if self.show_splash { 1 } else { 0 },
            if self.auto_fractions { 1 } else { 0 },
            if self.mark_spelling { 1 } else { 0 },
            self.doc_dir.display(),
            self.last_printer
        );
        let _ = std::fs::write(self.cfg_dir.join("settings.txt"), text);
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
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                    self.show_codes = false;
                    self.doc_mut().scroll = 0;
                    self.sync_typing();
                }
            }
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
                    self.flash("Undo");
                } else {
                    self.flash("Nothing to undo");
                }
            }
            Cmd::Redo => {
                if self.doc_mut().redo() {
                    self.sync_typing();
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
            Ok(d) => {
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
                self.sync_typing();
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

    // ----- keyboard ----------------------------------------------------

    fn handle_input(&mut self, ctx: &egui::Context) {
        if self.screenshot.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        match self.mode() {
            UiMode::Normal => self.handle_editor(&events, ctx),
            UiMode::Splash => self.handle_splash(&events),
            UiMode::Menu => self.handle_menu(&events, ctx),
            UiMode::Prompt => self.handle_prompt(&events, ctx),
            UiMode::Files => self.handle_files(&events, ctx),
            UiMode::Help => self.handle_help(&events),
            UiMode::Preview => self.handle_preview(&events, ctx),
            UiMode::Print => self.handle_print(&events, ctx),
            UiMode::Spell => self.handle_spell(&events),
            UiMode::SpellFix => self.handle_fix(&events),
            UiMode::Thesaurus => self.handle_thesaurus(&events),
            UiMode::PageSetup => self.handle_page_setup(&events),
            UiMode::Setup => self.handle_setup(&events, ctx),
            UiMode::Summary => self.handle_simple(&events),
            UiMode::About => self.handle_about(&events),
            UiMode::Replace => self.handle_replace(&events),
            UiMode::Fonts => self.handle_fonts(&events),
            UiMode::TableCreate => self.handle_table_create(&events),
            UiMode::TableEdit => self.handle_table_edit(&events),
            UiMode::HeaderFooter => self.handle_header_footer(&events),
            UiMode::PageNumber => self.handle_page_number(&events),
            UiMode::TabSet => self.handle_tab_set(&events),
            UiMode::Footnote => self.handle_footnote(&events),
            UiMode::Endnote => self.handle_endnote(&events),
            UiMode::ParaFormat => self.handle_para_format(&events),
            UiMode::SectionLayout => self.handle_section_layout(&events),
            UiMode::PrintColor => self.handle_print_color(&events),
            UiMode::Styles => self.handle_styles(&events),
            UiMode::Columns => self.handle_columns(&events),
            UiMode::TableOfContents => self.handle_toc(&events, ctx),
            UiMode::Macros => self.handle_macros(&events, ctx),
            UiMode::Dingbat => self.handle_dingbat(&events),
            UiMode::SpecialChar => self.handle_special_char(&events),
            UiMode::ConfirmExit => self.handle_confirm(&events, ctx),
        }
    }

    fn handle_splash(&mut self, events: &[egui::Event]) {
        for ev in events {
            if let egui::Event::Key {
                key: Key::Enter | Key::Space | Key::Escape,
                pressed: true,
                ..
            } = ev
            {
                self.overlay = Overlay::None;
                return;
            }
        }
    }

    fn handle_about(&mut self, events: &[egui::Event]) {
        for ev in events {
            match ev {
                egui::Event::Key {
                    key: Key::Escape | Key::Enter,
                    pressed: true,
                    ..
                } => {
                    self.overlay = Overlay::None;
                    return;
                }
                egui::Event::Text(t) if t.eq_ignore_ascii_case("s") => {
                    self.overlay = Overlay::Splash;
                    return;
                }
                _ => {}
            }
        }
    }

    fn handle_simple(&mut self, events: &[egui::Event]) {
        for ev in events {
            if let egui::Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } = ev
            {
                self.overlay = Overlay::None;
            }
            if let egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                ..
            } = ev
            {
                self.overlay = Overlay::None;
            }
        }
    }

    fn menu_checked(&self, cmd: Cmd) -> bool {
        let doc = self.doc();
        let align = if let Some(t) = doc.current_table() {
            t.rows
                .get(doc.cursor.row)
                .and_then(|r| r.get(doc.cursor.col))
                .map(|c| c.align)
                .unwrap_or(Align::Left)
        } else {
            doc.effective_align(doc.cursor.p)
        };
        match cmd {
            Cmd::Reveal => self.show_codes,
            Cmd::ToggleLegend => self.show_legend,
            Cmd::ToggleMarks => self.mark_spelling,
            Cmd::JustifyFull => align == Align::Full,
            Cmd::Center => align == Align::Center,
            Cmd::FlushRight => align == Align::Right,
            Cmd::AlignLeft => align == Align::Left,
            Cmd::Spacing(s) => doc.spacing == s,
            Cmd::Bold => self.typing.bold,
            Cmd::Underline => self.typing.underline,
            Cmd::Italic => self.typing.italic,
            Cmd::Superscript => self.typing.superscript,
            Cmd::Subscript => self.typing.subscript,
            Cmd::Strikeout => self.typing.strikeout,
            Cmd::SmallCaps => self.typing.small_caps,
            Cmd::DoubleUnderline => self.typing.double_underline,
            Cmd::Redline => self.typing.redline,
            Cmd::AutoHyphenation => doc.hyphenation,
            Cmd::BlockProtect => doc
                .paras
                .get(doc.cursor.p)
                .is_some_and(|p| p.keep_together),
            Cmd::CenterPage => doc
                .paras
                .get(doc.cursor.p)
                .is_some_and(|p| p.center_page),
            Cmd::Outline(level) => doc
                .paras
                .get(doc.cursor.p)
                .map(|p| p.outline == level)
                .unwrap_or(false),
            _ => false,
        }
    }

    fn handle_menu(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut chosen: Option<Cmd> = None;
        for ev in events {
            let Some(cur) = self.menu else {
                break;
            };
            match ev {
                egui::Event::Key {
                    key: Key::Escape | Key::F1,
                    pressed: true,
                    ..
                } => {
                    if self.menu_sub.is_some() {
                        self.menu_sub = None;
                    } else {
                        self.menu = None;
                    }
                }
                egui::Event::Key {
                    key: Key::Equals | Key::Plus,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.alt => self.menu = None,
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.alt && !modifiers.ctrl && !modifiers.command => {
                    if let Some(ch) = key_to_ascii_letter(*key) {
                        if let Some(idx) = self.menus.iter().position(|m| {
                            m.hotkey_char()
                                .map(|hc| hc.eq_ignore_ascii_case(&ch))
                                .unwrap_or(false)
                        }) {
                            self.menu = Some(idx);
                            self.menu_sel = first_item(&self.menus[idx]).unwrap_or(0);
                            self.menu_sub = None;
                            self.menu_sub_sel = 0;
                        }
                    }
                }
                egui::Event::Key {
                    key: Key::ArrowLeft,
                    pressed: true,
                    ..
                } => {
                    if self.menu_sub.is_some() {
                        self.menu_sub = None;
                    } else {
                        let n = self.menus.len();
                        let next = (cur + n - 1) % n;
                        self.menu = Some(next);
                        self.menu_sel = first_item(&self.menus[next]).unwrap_or(0);
                        self.menu_sub = None;
                        self.menu_sub_sel = 0;
                    }
                }
                egui::Event::Key {
                    key: Key::ArrowRight,
                    pressed: true,
                    ..
                } => {
                    let open_sub = if self.menu_sub.is_none() {
                        match self.menus[cur].rows.get(self.menu_sel) {
                            Some(Row::Submenu(sm)) => {
                                Some(first_in_rows(&sm.rows).unwrap_or(0))
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(first) = open_sub {
                        self.menu_sub = Some(self.menu_sel);
                        self.menu_sub_sel = first;
                    } else {
                        let next = (cur + 1) % self.menus.len();
                        self.menu = Some(next);
                        self.menu_sel = first_item(&self.menus[next]).unwrap_or(0);
                        self.menu_sub = None;
                        self.menu_sub_sel = 0;
                    }
                }
                egui::Event::Key {
                    key: Key::ArrowDown,
                    pressed: true,
                    ..
                } => {
                    if let Some(sub) = self.menu_sub {
                        if let Some(Row::Submenu(sm)) = self.menus[cur].rows.get(sub) {
                            self.menu_sub_sel = step_in_rows(&sm.rows, self.menu_sub_sel, 1);
                        }
                    } else {
                        self.menu_sel = step_item(&self.menus[cur], self.menu_sel, 1);
                    }
                }
                egui::Event::Key {
                    key: Key::ArrowUp,
                    pressed: true,
                    ..
                } => {
                    if let Some(sub) = self.menu_sub {
                        if let Some(Row::Submenu(sm)) = self.menus[cur].rows.get(sub) {
                            self.menu_sub_sel = step_in_rows(&sm.rows, self.menu_sub_sel, -1);
                        }
                    } else {
                        self.menu_sel = step_item(&self.menus[cur], self.menu_sel, -1);
                    }
                }
                egui::Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    ..
                } => {
                    if let Some(sub) = self.menu_sub {
                        if let Some(Row::Submenu(sm)) = self.menus[cur].rows.get(sub) {
                            if let Some(Row::Item(it)) = sm.rows.get(self.menu_sub_sel) {
                                chosen = Some(it.cmd);
                            }
                        }
                    } else {
                        match self.menus[cur].rows.get(self.menu_sel) {
                            Some(Row::Item(it)) => chosen = Some(it.cmd),
                            Some(Row::Submenu(sm)) => {
                                self.menu_sub = Some(self.menu_sel);
                                self.menu_sub_sel = first_in_rows(&sm.rows).unwrap_or(0);
                            }
                            _ => {}
                        }
                    }
                }
                egui::Event::Text(t) => {
                    if ctx.input(|i| i.modifiers.alt || i.modifiers.ctrl || i.modifiers.command) {
                        continue;
                    }
                    let Some(c) = t.chars().next() else {
                        continue;
                    };
                    if let Some(sub) = self.menu_sub {
                        if let Some(Row::Submenu(sm)) = self.menus[cur].rows.get(sub) {
                            if let Some(idx) = sm.rows.iter().position(|r| match r {
                                Row::Item(it) => it
                                    .hotkey_char()
                                    .map(|hc| hc.eq_ignore_ascii_case(&c))
                                    .unwrap_or(false),
                                Row::Submenu(_) | Row::Sep => false,
                            }) {
                                self.menu_sub_sel = idx;
                                if let Some(Row::Item(it)) = sm.rows.get(idx) {
                                    chosen = Some(it.cmd);
                                }
                            }
                        }
                    } else if let Some(idx) = self.menus[cur].rows.iter().position(|r| match r {
                        Row::Item(it) => it
                            .hotkey_char()
                            .map(|hc| hc.eq_ignore_ascii_case(&c))
                            .unwrap_or(false),
                        Row::Submenu(sm) => sm
                            .hotkey_char()
                            .map(|hc| hc.eq_ignore_ascii_case(&c))
                            .unwrap_or(false),
                        Row::Sep => false,
                    }) {
                        self.menu_sel = idx;
                        if let Some(Row::Submenu(sm)) = self.menus[cur].rows.get(idx) {
                            self.menu_sub = Some(idx);
                            self.menu_sub_sel = first_in_rows(&sm.rows).unwrap_or(0);
                        } else if let Some(Row::Item(it)) = self.menus[cur].rows.get(idx) {
                            chosen = Some(it.cmd);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(cmd) = chosen {
            self.menu = None;
            self.menu_sub = None;
            self.menu_sub_sel = 0;
            self.exec(cmd, ctx);
        }
    }

    fn handle_editor(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let has_paste_event = events.iter().any(|e| matches!(e, egui::Event::Paste(_)));
        for ev in events {
            match ev {
                egui::Event::Text(t) => {
                    if self.menu.is_some() || t.is_empty() {
                        continue;
                    }
                    let mods = ctx.input(|i| i.modifiers);
                    if mods.ctrl || mods.command || mods.alt {
                        continue;
                    }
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
                    if let Some(rec) = self.recording_macro.as_mut() {
                        rec.events.push(MacroEvent::Text(t.clone()));
                    }
                }
                egui::Event::Paste(t) => {
                    let plain = ctx.input(|i| i.modifiers.shift);
                    self.paste_text(t, plain);
                    if let Some(rec) = self.recording_macro.as_mut() {
                        rec.events.push(MacroEvent::Paste(t.clone()));
                    }
                }
                egui::Event::Copy => self.copy_block(ctx),
                egui::Event::Cut => {
                    self.copy_block(ctx);
                    if self.doc().has_block() {
                        let kept = self.doc().selection_style();
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_block();
                        self.typing = kept;
                        self.after_typing_style_changed();
                        self.after_edit();
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat,
                    modifiers,
                    ..
                } => {
                    if has_paste_event && *key == Key::V && (modifiers.ctrl || modifiers.command) {
                        continue;
                    }
                    let ctrl = modifiers.ctrl || modifiers.command;
                    let plain_text_key =
                        !ctrl && !modifiers.alt && macros::key_produces_text(*key);
                    let recording = self.recording_macro.is_some()
                        && !*repeat
                        && !plain_text_key
                        && !(ctrl && *key == Key::F10);
                    if recording {
                        if let Some(rec) = self.recording_macro.as_mut() {
                            rec.events.push(MacroEvent::Key {
                                key: macros::key_name(*key),
                                ctrl,
                                shift: modifiers.shift,
                                alt: modifiers.alt,
                            });
                        }
                    }
                    self.in_key_dispatch = true;
                    self.handle_key(*key, *modifiers, *repeat, ctx);
                    self.in_key_dispatch = false;
                    if self.menu.is_some() || !matches!(self.overlay, Overlay::None) {
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    fn after_edit(&mut self) {
        self.goal_col = None;
    }

    fn begin_delete(&mut self) {
        if self.doc().has_block() {
            self.doc_mut().begin_action();
        } else {
            self.doc_mut().begin_typing();
        }
    }

    fn handle_key(&mut self, key: Key, mods: Modifiers, repeat: bool, ctx: &egui::Context) {
        if repeat && matches!(key, Key::F1 | Key::F2 | Key::F3 | Key::F5 | Key::F10) {
            return;
        }
        let shift = mods.shift;
        let ctrl = mods.ctrl || mods.command;
        let alt = mods.alt || ctx.input(|i| i.modifiers.alt);

        // Function keys.
        match key {
            Key::F1 => {
                if alt || ctrl {
                    self.exec(Cmd::Thesaurus, ctx);
                } else if shift {
                    self.exec(Cmd::Setup, ctx);
                } else {
                    self.cancel();
                }
                return;
            }
            Key::F2 => {
                if ctrl {
                    self.exec(Cmd::Spell, ctx);
                } else if shift {
                    self.prompt(
                        PromptKind::FindBack,
                        "Find backward:",
                        &self.last_search.clone(),
                    );
                } else if alt {
                    self.exec(Cmd::Replace, ctx);
                } else {
                    self.exec(Cmd::Find, ctx);
                }
                return;
            }
            Key::F3 => {
                if alt || ctrl {
                    self.exec(Cmd::Reveal, ctx);
                    return;
                }
                if shift {
                    self.exec(Cmd::SwitchDoc, ctx);
                    return;
                }
                let now = self.time;
                if now - self.f3_at < 1.6 {
                    self.f3_count += 1;
                } else {
                    self.f3_count = 1;
                }
                self.f3_at = now;
                if self.f3_count >= 3 {
                    self.f3_count = 0;
                    self.overlay = Overlay::About;
                } else {
                    self.overlay = Overlay::Help(0);
                }
                return;
            }
            Key::F4 => {
                if alt || (ctrl && shift) {
                    self.toggle_block();
                } else if ctrl {
                    self.exec(Cmd::SelectBlock, ctx);
                } else if shift {
                    self.exec(Cmd::DoubleIndent, ctx);
                } else {
                    self.doc_mut().begin_action();
                    self.doc_mut().indent_paragraph();
                }
                return;
            }
            Key::F5 => {
                if shift {
                    self.exec(Cmd::Date, ctx);
                } else {
                    self.exec(Cmd::Open, ctx);
                }
                return;
            }
            Key::F6 => {
                if shift {
                    self.exec(Cmd::Center, ctx);
                } else if alt || ctrl {
                    self.exec(Cmd::FlushRight, ctx);
                } else {
                    self.exec(Cmd::Bold, ctx);
                }
                return;
            }
            Key::F7 => {
                if alt || ctrl {
                    if self.doc().is_in_table() {
                        self.exec(Cmd::TableEdit, ctx);
                    } else {
                        self.exec(Cmd::TableCreate, ctx);
                    }
                } else if shift {
                    self.exec(Cmd::PrintPreview, ctx);
                } else {
                    self.exec(Cmd::Exit, ctx);
                }
                return;
            }
            Key::F8 => {
                if alt {
                    self.exec(Cmd::Styles, ctx);
                } else if ctrl {
                    self.exec(Cmd::BaseFont, ctx);
                } else {
                    self.exec(Cmd::Underline, ctx);
                }
                return;
            }
            Key::F9 => {
                self.flash("Merge documents are not part of this portable edition");
                return;
            }
            Key::F10 => {
                if ctrl || mods.command {
                    if self.recording_macro.is_some() {
                        self.stop_macro();
                    } else {
                        self.prompt(PromptKind::MacroName, "Record macro as:", "");
                    }
                } else if shift {
                    self.exec(Cmd::Open, ctx);
                } else {
                    self.exec(Cmd::Save, ctx);
                }
                return;
            }
            Key::F11 => {
                if ctrl || mods.command {
                    self.exec(Cmd::MacroPlay, ctx);
                }
                return;
            }
            _ => {}
        }

        if ctrl {
            match key {
                Key::Z => {
                    self.exec(Cmd::Undo, ctx);
                    return;
                }
                Key::Y => {
                    self.exec(Cmd::Redo, ctx);
                    return;
                }
                Key::A => {
                    self.exec(Cmd::SelectAll, ctx);
                    return;
                }
                Key::C => {
                    self.copy_block(ctx);
                    return;
                }
                Key::X => {
                    self.exec(Cmd::Cut, ctx);
                    return;
                }
                Key::V => {
                    if shift {
                        self.exec(Cmd::PastePlain, ctx);
                    } else {
                        self.exec(Cmd::Paste, ctx);
                    }
                    return;
                }
                Key::S => {
                    self.exec(Cmd::Save, ctx);
                    return;
                }
                Key::N => {
                    self.exec(Cmd::NewDoc, ctx);
                    return;
                }
                Key::O => {
                    self.exec(Cmd::Open, ctx);
                    return;
                }
                Key::H => {
                    self.exec(Cmd::Replace, ctx);
                    return;
                }
                Key::P => {
                    self.exec(Cmd::Print, ctx);
                    return;
                }
                Key::F8 => {
                    self.exec(Cmd::BaseFont, ctx);
                    return;
                }
                Key::B => {
                    self.exec(Cmd::Bold, ctx);
                    return;
                }
                Key::U => {
                    if shift {
                        self.exec(Cmd::InsertSpecialChar, ctx);
                    } else {
                        self.exec(Cmd::Underline, ctx);
                    }
                    return;
                }
                Key::I => {
                    self.exec(Cmd::Italic, ctx);
                    return;
                }
                Key::K => {
                    if shift {
                        self.exec(Cmd::SmallCaps, ctx);
                    } else {
                        self.exec(Cmd::Strikeout, ctx);
                    }
                    return;
                }
                Key::Period => {
                    self.exec(Cmd::Superscript, ctx);
                    return;
                }
                Key::Comma => {
                    self.exec(Cmd::Subscript, ctx);
                    return;
                }
                Key::F if shift => {
                    self.exec(Cmd::InsertFootnote, ctx);
                    return;
                }
                Key::E if shift => {
                    self.exec(Cmd::InsertEndnote, ctx);
                    return;
                }
                Key::D if shift => {
                    self.exec(Cmd::DoubleUnderline, ctx);
                    return;
                }
                Key::R if shift => {
                    self.exec(Cmd::Redline, ctx);
                    return;
                }
                Key::Space if shift => {
                    self.exec(Cmd::InsertNbsp, ctx);
                    return;
                }
                Key::Minus => {
                    self.exec(Cmd::InsertSoftHyphen, ctx);
                    return;
                }
                Key::Num0 => {
                    self.exec(Cmd::Normal, ctx);
                    return;
                }
                Key::Home => {
                    self.exec(Cmd::Top, ctx);
                    return;
                }
                Key::End => {
                    self.exec(Cmd::Bottom, ctx);
                    return;
                }
                Key::ArrowLeft => {
                    self.exec(Cmd::WordLeft, ctx);
                    return;
                }
                Key::ArrowRight => {
                    self.exec(Cmd::WordRight, ctx);
                    return;
                }
                Key::Backspace => {
                    if self.doc().has_block() {
                        let kept = self.doc().selection_style();
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_word_back();
                        self.typing = kept;
                        self.after_typing_style_changed();
                    } else {
                        let del_style = {
                            let d = self.doc();
                            let chars = d.chars_at(d.cursor);
                            if d.cursor.c > 0 {
                                chars.get(d.cursor.c - 1).map(|c| c.style)
                            } else {
                                None
                            }
                        };
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_word_back();
                        if self.doc().is_empty_line_at_cursor() {
                            if let Some(st) = del_style {
                                self.typing = st;
                                self.after_typing_style_changed();
                            } else {
                                self.sync_typing();
                            }
                        } else {
                            self.sync_typing();
                        }
                    }
                    self.after_edit();
                    return;
                }
                Key::Delete => {
                    if self.doc().has_block() {
                        let kept = self.doc().selection_style();
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_word_forward();
                        self.typing = kept;
                        self.after_typing_style_changed();
                    } else {
                        let del_style = {
                            let d = self.doc();
                            let chars = d.chars_at(d.cursor);
                            chars.get(d.cursor.c).map(|c| c.style)
                        };
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_word_forward();
                        if self.doc().is_empty_line_at_cursor() {
                            if let Some(st) = del_style {
                                self.typing = st;
                                self.after_typing_style_changed();
                            } else {
                                self.sync_typing();
                            }
                        } else {
                            self.sync_typing();
                        }
                    }
                    self.after_edit();
                    return;
                }
                Key::Enter => {
                    if shift {
                        self.exec(Cmd::ColumnBreak, ctx);
                    } else {
                        self.exec(Cmd::PageBreak, ctx);
                    }
                    return;
                }
                _ => {}
            }
        }

        if !ctrl && alt {
            if let Some(ch) = key_to_ascii_letter(key) {
                if let Some(idx) = self.menus.iter().position(|m| {
                    m.hotkey_char()
                        .map(|hc| hc.eq_ignore_ascii_case(&ch))
                        .unwrap_or(false)
                }) {
                    self.menu = Some(idx);
                    self.menu_sel = first_item(&self.menus[idx]).unwrap_or(0);
                    self.menu_sub = None;
                    self.menu_sub_sel = 0;
                    self.esc_at = None;
                    return;
                }
            }
        }

        // Plain editing keys.
        match key {
            Key::Insert => {
                self.typeover = !self.typeover;
                self.flash(if self.typeover {
                    "Typeover"
                } else {
                    "Insert"
                });
                return;
            }
            Key::Escape => {
                if self.doc().has_block() {
                    self.doc_mut().block = None;
                    self.sel_anchor = None;
                    self.flash("Block off");
                } else {
                    self.esc_at = Some(self.time);
                }
                return;
            }
            Key::Equals | Key::Plus if alt => {
                self.menu = Some(0);
                self.menu_sel = first_item(&self.menus[0]).unwrap_or(0);
                self.menu_sub = None;
                self.menu_sub_sel = 0;
                self.esc_at = None;
                return;
            }
            Key::Enter => {
                if !alt && self.auto_fractions && !self.typeover {
                    self.doc_mut().try_auto_fraction_at_cursor();
                }
                self.doc_mut().begin_typing();
                if alt {
                    self.doc_mut().insert_page_break();
                    self.sync_typing();
                } else if self.doc().is_in_table() {
                    let saved = self.typing;
                    self.doc_mut().insert_text("\n", Style::default());
                    self.typing = saved;
                    let bf = self.doc().base_font;
                    let bs = self.doc().base_size;
                    self.typing_override =
                        !effective_style_eq(self.typing, self.doc().style_at_cursor(), bf, bs);
                    self.code_cursor = None;
                } else {
                    let saved = self.typing;
                    self.doc_mut().insert_text("\n", saved);
                    if self.doc().is_empty_line_at_cursor() {
                        self.typing = saved;
                        let bf = self.doc().base_font;
                        let bs = self.doc().base_size;
                        self.typing_override =
                            !effective_style_eq(self.typing, self.doc().style_at_cursor(), bf, bs);
                        self.code_cursor = None;
                    } else {
                        self.sync_typing();
                    }
                }
                self.after_edit();
                return;
            }
            Key::Tab => {
                if self.doc().is_in_table() {
                    if shift {
                        self.doc_mut().table_prev_cell();
                        self.sel_anchor = None;
                    } else {
                        let at_last = {
                            let d = self.doc();
                            d.current_table()
                                .map(|t| {
                                    d.cursor.row + 1 >= t.rows.len()
                                        && d.cursor.col + 1 >= t.cols
                                })
                                .unwrap_or(false)
                        };
                        if at_last {
                            self.doc_mut().begin_action();
                        }
                        if self.doc_mut().table_next_cell_or_add_row() {
                            self.flash("Row added");
                        }
                        self.sel_anchor = None;
                    }
                    self.sync_typing();
                    self.after_edit();
                    return;
                }
                if shift {
                    self.doc_mut().begin_action();
                    self.doc_mut().decrease_indent();
                    self.after_edit();
                    self.flash("Indent decreased");
                    return;
                }
                if self.auto_fractions && !self.typeover {
                    self.doc_mut().try_auto_fraction_at_cursor();
                }
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text("\t", style);
                self.after_text_insert();
                return;
            }
            Key::Backspace => {
                if self.show_codes && !self.doc().has_block() {
                    match self.delete_reveal_code(false) {
                        RevealDelResult::Deleted => {
                            self.flash("Code deleted");
                            self.after_edit();
                            return;
                        }
                        RevealDelResult::Blocked => return,
                        RevealDelResult::NotCode => {}
                    }
                }
                if self.doc().has_block() {
                    let kept = self.doc().selection_style();
                    self.begin_delete();
                    self.doc_mut().backspace();
                    self.typing = kept;
                    self.after_typing_style_changed();
                } else {
                    let del_style = {
                        let d = self.doc();
                        let chars = d.chars_at(d.cursor);
                        if d.cursor.c > 0 {
                            chars.get(d.cursor.c - 1).map(|c| c.style)
                        } else {
                            None
                        }
                    };
                    self.begin_delete();
                    self.doc_mut().backspace();
                    if self.doc().is_empty_line_at_cursor() {
                        if let Some(st) = del_style {
                            self.typing = st;
                            self.after_typing_style_changed();
                        } else {
                            self.sync_typing();
                        }
                    } else {
                        self.sync_typing();
                    }
                }
                self.after_edit();
                return;
            }
            Key::Delete => {
                if self.show_codes && !self.doc().has_block() {
                    match self.delete_reveal_code(true) {
                        RevealDelResult::Deleted => {
                            self.flash("Code deleted");
                            self.after_edit();
                            return;
                        }
                        RevealDelResult::Blocked => return,
                        RevealDelResult::NotCode => {}
                    }
                }
                if self.doc().has_block() {
                    let kept = self.doc().selection_style();
                    self.begin_delete();
                    self.doc_mut().delete_forward();
                    self.typing = kept;
                    self.after_typing_style_changed();
                } else {
                    let del_style = {
                        let d = self.doc();
                        let chars = d.chars_at(d.cursor);
                        chars.get(d.cursor.c).map(|c| c.style)
                    };
                    self.begin_delete();
                    self.doc_mut().delete_forward();
                    if self.doc().is_empty_line_at_cursor() {
                        if let Some(st) = del_style {
                            self.typing = st;
                            self.after_typing_style_changed();
                        } else {
                            self.sync_typing();
                        }
                    } else {
                        self.sync_typing();
                    }
                }
                self.after_edit();
                return;
            }
            Key::ArrowLeft => {
                let extend = shift || self.doc().has_block();
                if self.show_codes && !extend {
                    self.step_reveal_cursor(-1);
                    return;
                }
                let mut d = self.docs[self.active].clone_for_move();
                d.left();
                let p = d.cursor;
                self.set_cursor(p, extend);
                return;
            }
            Key::ArrowRight => {
                let extend = shift || self.doc().has_block();
                if self.show_codes && !extend {
                    self.step_reveal_cursor(1);
                    return;
                }
                let mut d = self.docs[self.active].clone_for_move();
                d.right();
                let p = d.cursor;
                self.set_cursor(p, extend);
                return;
            }
            Key::ArrowUp => {
                let extend = shift || self.doc().has_block();
                self.vertical_move(-1, extend);
                return;
            }
            Key::ArrowDown => {
                let extend = shift || self.doc().has_block();
                self.vertical_move(1, extend);
                return;
            }
            Key::PageUp => {
                let extend = shift || self.doc().has_block();
                self.page_move(-1, extend);
                return;
            }
            Key::PageDown => {
                let extend = shift || self.doc().has_block();
                self.page_move(1, extend);
                return;
            }
            Key::Home => {
                let p = {
                    let doc = self.doc();
                    let cur = doc.cursor;
                    if let Some(table) = doc.paras.get(cur.p).and_then(|p| p.table.as_ref()) {
                        let col_chars = table_col_chars(table, self.content_cols);
                        let offsets = table_col_offsets(&col_chars);
                        let inner_w = offsets.get(cur.col).map(|o| o.2).unwrap_or(4);
                        let ranges = crate::model::wrap_cell_ranges(doc.chars_at(cur), inner_w);
                        let sub = subline_for_cell_offset(&ranges, cur.c);
                        let start = ranges.get(sub).map(|r| r.0).unwrap_or(0);
                        Pos::cell(cur.p, cur.row, cur.col, start)
                    } else {
                        let line = line_for_pos(doc, &self.lines, self.content_cols, cur);
                        let l = self.lines[line];
                        let start = match l.kind {
                            VLineKind::Text { start, .. } => start,
                            _ => 0,
                        };
                        Pos::new(l.para, start)
                    }
                };
                let extend = shift;
                self.set_cursor(p, extend);
                return;
            }
            Key::End => {
                let p = {
                    let doc = self.doc();
                    let cur = doc.cursor;
                    if let Some(table) = doc.paras.get(cur.p).and_then(|p| p.table.as_ref()) {
                        let col_chars = table_col_chars(table, self.content_cols);
                        let offsets = table_col_offsets(&col_chars);
                        let inner_w = offsets.get(cur.col).map(|o| o.2).unwrap_or(4);
                        let ranges = crate::model::wrap_cell_ranges(doc.chars_at(cur), inner_w);
                        let sub = subline_for_cell_offset(&ranges, cur.c);
                        let end = ranges.get(sub).map(|r| r.1).unwrap_or(0);
                        Pos::cell(cur.p, cur.row, cur.col, end)
                    } else {
                        let line = line_for_pos(doc, &self.lines, self.content_cols, cur);
                        let l = self.lines[line];
                        let end = match l.kind {
                            VLineKind::Text { end, .. } => end,
                            _ => doc.paras[l.para].chars.len(),
                        };
                        Pos::new(l.para, end)
                    }
                };
                let extend = shift;
                self.set_cursor(p, extend);
                return;
            }
            Key::Equals => {
                if let Some(t) = self.esc_at {
                    if self.time - t < 1.5 {
                        self.esc_at = None;
                        self.menu = Some(0);
                        self.menu_sel = first_item(&self.menus[0]).unwrap_or(0);
                        self.menu_sub = None;
                        self.menu_sub_sel = 0;
                    }
                }
                return;
            }
            _ => {}
        }
    }

    fn vertical_move(&mut self, dir: i32, extend: bool) {
        let cur = self.doc().cursor;
        let line = line_for_pos(self.doc(), &self.lines, self.content_cols, cur);
        if self.doc().is_in_table() {
            let table = self.doc().current_table().unwrap();
            let col_chars = table_col_chars(table, self.content_cols);
            let offsets = table_col_offsets(&col_chars);
            let (cell_x, _, inner_w) = offsets.get(cur.col).copied().unwrap_or((1, 4, 4));
            let ranges = crate::model::wrap_cell_ranges(self.doc().chars_at(cur), inner_w);
            let sub = subline_for_cell_offset(&ranges, cur.c);
            let sub_start = ranges.get(sub).map(|r| r.0).unwrap_or(0);
            let cell_col = self
                .goal_col
                .unwrap_or_else(|| cur.c.saturating_sub(sub_start));
            let next_sub = sub as i32 + dir;
            if next_sub >= 0 && (next_sub as usize) < ranges.len() {
                let (ns, ne) = ranges[next_sub as usize];
                let c = (ns + cell_col).min(ne).max(ns);
                self.set_cursor(Pos::cell(cur.p, cur.row, cur.col, c), extend);
                self.goal_col = Some(cell_col);
                return;
            }
            let next_row = cur.row as i32 + dir;
            if next_row >= 0 && (next_row as usize) < table.rows.len() {
                let nr = next_row as usize;
                let nranges = crate::model::wrap_cell_ranges(&table.rows[nr][cur.col].chars, inner_w);
                let target_sub = if dir > 0 { 0 } else { nranges.len().saturating_sub(1) };
                let (ns, ne) = nranges[target_sub];
                let c = (ns + cell_col).min(ne).max(ns);
                self.set_cursor(Pos::cell(cur.p, nr, cur.col, c), extend);
                self.goal_col = Some(cell_col);
                return;
            }
            // Exit the table into the adjacent paragraph or table.
            let screen_col = cell_x + cell_pad(col_chars.get(cur.col).copied().unwrap_or(4)) + cell_col;
            let mut idx = line as i32 + dir;
            while idx >= 0 && (idx as usize) < self.lines.len() {
                let l = self.lines[idx as usize];
                if l.para != cur.p {
                    if let Some(pos) = self.pos_in_line(l, screen_col, dir) {
                        self.set_cursor(pos, extend);
                        return;
                    }
                }
                idx += dir;
            }
            return;
        }

        let col = self.goal_col.unwrap_or_else(|| {
            if let VLineKind::Text { start, .. } = self.lines[line].kind {
                cur.c.saturating_sub(start)
            } else {
                0
            }
        });
        let target = line as i32 + dir;
        if target < 0 || target as usize >= self.lines.len() {
            return;
        }
        let l = self.lines[target as usize];
        if let VLineKind::Text { start, end } = l.kind {
            let c = (start + col).min(end).max(start);
            self.set_cursor(Pos::new(l.para, c), extend);
            self.goal_col = Some(col);
            return;
        }
        // Stepping from a normal paragraph into a table.
        let cur_start = match self.lines[line].kind {
            VLineKind::Text { start, .. } => start,
            _ => 0,
        };
        let cur_hang = if cur_start == 0 { 0 } else { self.doc().paras[cur.p].hanging };
        let screen_col = self.doc().display_indent(cur.p) as usize + cur_hang as usize + col;
        let mut idx = target;
        while idx >= 0 && (idx as usize) < self.lines.len() {
            let candidate = self.lines[idx as usize];
            if candidate.para != l.para {
                break;
            }
            if let Some(pos) = self.pos_in_line(candidate, screen_col, dir) {
                self.set_cursor(pos, extend);
                return;
            }
            idx += dir;
        }
    }

    fn pos_in_line(&self, l: VLine, screen_col: usize, dir: i32) -> Option<Pos> {
        let doc = self.doc();
        match l.kind {
            VLineKind::Text { start, end } => {
                let hang = if start == 0 { 0 } else { doc.paras[l.para].hanging };
                let indent = doc.display_indent(l.para).saturating_add(hang) as usize;
                let rel = screen_col.saturating_sub(indent);
                Some(Pos::new(l.para, (start + rel).min(end).max(start)))
            }
            VLineKind::TableRow { row, sub } => {
                let table = doc.paras[l.para].table.as_ref()?;
                let col_chars = table_col_chars(table, self.content_cols);
                let offsets = table_col_offsets(&col_chars);
                let mut chosen_col = offsets.len().saturating_sub(1);
                for (ci, &(cx, cw, _)) in offsets.iter().enumerate() {
                    if screen_col < cx + cw + 1 {
                        chosen_col = ci;
                        break;
                    }
                }
                let (cx, cw, inner_w) = offsets[chosen_col];
                let ranges = crate::model::wrap_cell_ranges(&table.rows[row][chosen_col].chars, inner_w);
                let target_sub = if dir > 0 {
                    sub.min(ranges.len().saturating_sub(1))
                } else {
                    ranges.len().saturating_sub(1)
                };
                let (ns, ne) = ranges[target_sub];
                let rel = screen_col.saturating_sub(cx + cell_pad(cw));
                Some(Pos::cell(l.para, row, chosen_col, (ns + rel).min(ne).max(ns)))
            }
            _ => None,
        }
    }

    fn page_move(&mut self, dir: i32, extend: bool) {
        let cur = self.doc().cursor;
        let line = line_for_pos(self.doc(), &self.lines, self.content_cols, cur);
        let col = match self.lines[line].kind {
            VLineKind::Text { start, .. } => cur.c.saturating_sub(start),
            _ => 0,
        };
        let step = self.rows.saturating_sub(2).max(1) as i32;
        let mut target = (line as i32 + dir * step).clamp(0, self.lines.len() as i32 - 1) as usize;
        // If we landed on a table border line, nudge to an editable line.
        while target + 1 < self.lines.len()
            && !matches!(
                self.lines[target].kind,
                VLineKind::Text { .. } | VLineKind::TableRow { .. }
            )
        {
            target += 1;
        }
        let l = self.lines[target];
        let pos = match l.kind {
            VLineKind::Text { start, end } => Pos::new(l.para, (start + col).min(end)),
            VLineKind::TableRow { row, .. } => Pos::cell(l.para, row, 0, 0),
            _ => Pos::new(l.para, 0),
        };
        self.set_cursor(pos, extend);
    }

    fn cancel(&mut self) {
        if self.doc().has_block() {
            self.doc_mut().block = None;
            self.sel_anchor = None;
            self.flash("Block off");
        } else if !self.status.is_empty() && self.time < self.status_until {
            self.status.clear();
        } else {
            self.flash("Cancel");
        }
    }

    fn handle_prompt(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut submit = false;
        let mut cancel = false;
        if let Overlay::Prompt(p) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Text(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                p.text.push(c);
                            }
                        }
                    }
                    egui::Event::Paste(t) => p.text.push_str(t),
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        p.text.pop();
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => submit = true,
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => cancel = true,
                    _ => {}
                }
            }
        }
        if cancel {
            self.pending_quit = false;
            self.pdf_from_preview = false;
            self.overlay = Overlay::None;
            return;
        }
        if !submit {
            return;
        }
        let (kind, text) = match &self.overlay {
            Overlay::Prompt(p) => (p.kind, p.text.trim().to_string()),
            _ => return,
        };
        self.overlay = Overlay::None;
        match kind {
            PromptKind::SaveAs => {
                if text.is_empty() {
                    self.pending_quit = false;
                    return;
                }
                let mut path = self.resolve_path(&text);
                Self::ensure_ext(&mut path, "odt");
                match self.docs[self.active].save_to(&path) {
                    Ok(()) => {
                        self.clear_session();
                        self.doc_dir = path
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| self.doc_dir.clone());
                        self.save_settings();
                        self.flash(format!("Saved {}", self.doc().name));
                        if self.pending_quit {
                            self.pending_quit = false;
                            self.save_session();
                            self.request_exit(ctx);
                        }
                    }
                    Err(e) => self.flash(format!("Could not save: {}", e)),
                }
            }
            PromptKind::Find | PromptKind::FindBack => {
                if !text.is_empty() {
                    self.last_search = text.clone();
                    self.find_from(&text, kind == PromptKind::FindBack);
                }
            }
            PromptKind::TextOut => {
                let text = if text.is_empty() {
                    self.doc_dir.join("EXPORT.TXT").display().to_string()
                } else {
                    text
                };
                let mut path = self.resolve_path(&text);
                Self::ensure_ext(&mut path, "txt");
                match std::fs::write(&path, self.doc().plain_text() + "\n") {
                    Ok(()) => self.flash(format!("Wrote {}", short_path(&path))),
                    Err(e) => self.flash(format!("Could not write: {}", e)),
                }
            }
            PromptKind::PrintPdf => {
                let mut path = self.resolve_path(&text);
                Self::ensure_ext(&mut path, "pdf");
                let p = if self.pdf_from_preview {
                    self.preview.clone()
                } else {
                    Some(preview::build(
                        ctx,
                        self.doc(),
                        &self.doc().name,
                    ))
                };
                self.pdf_from_preview = false;
                let Some(p) = p else { return };
                match crate::pdf::export_pdf(&p) {
                    Ok(bytes) => match std::fs::write(&path, bytes) {
                        Ok(()) => self.flash(format!("Wrote {}", short_path(&path))),
                        Err(e) => self.flash(format!("Could not write: {}", e)),
                    },
                    Err(e) => self.flash(format!("Could not generate PDF: {}", e)),
                }
            }
            PromptKind::DocFolder => {
                let path = PathBuf::from(text);
                if path.is_dir() {
                    self.doc_dir = path;
                    self.save_settings();
                    self.flash(format!("Document folder: {}", short_path(&self.doc_dir)));
                } else {
                    self.flash("That folder does not exist");
                }
            }
            PromptKind::MacroName => {
                if let Some(name) = macros::sanitize_name(&text) {
                    self.recording_macro = Some(Macro {
                        name: name.clone(),
                        events: Vec::new(),
                    });
                    self.flash(format!(
                        "Recording '{}' - Ctrl+F10 stops and saves",
                        name
                    ));
                } else {
                    self.flash("Enter a macro name");
                }
            }
            PromptKind::GoToPage => {
                if let Ok(page) = text.parse::<usize>() {
                    let p = preview::build(ctx, self.doc(), &self.doc().name);
                    let pages = p.pages.len().max(1);
                    let page = page.clamp(1, pages);
                    let pos = p
                        .pages
                        .get(page - 1)
                        .and_then(|pg| pg.first_pos())
                        .unwrap_or_default();
                    let idx = line_for_pos(self.doc(), &self.lines, self.content_cols, pos);
                    self.set_cursor(pos, false);
                    self.doc_mut().scroll = idx;
                    self.flash(format!("Page {}", page));
                }
            }
        }
    }

    fn handle_columns(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut delta = 0i32;
        if let Overlay::Columns(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape | Key::Enter,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::ArrowDown | Key::Tab,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 1).min(1),
                    egui::Event::Key {
                        key: Key::ArrowLeft | Key::Minus,
                        pressed: true,
                        ..
                    } => delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight | Key::Equals | Key::Plus | Key::Space,
                        pressed: true,
                        ..
                    } => delta = 1,
                    _ => {}
                }
            }
            if delta != 0 {
                let row = *sel;
                if let Overlay::Columns(sel) = &mut self.overlay {
                    *sel = row;
                }
                let doc = self.doc_mut();
                match row {
                    0 => {
                        doc.columns = ((doc.columns as i32 + delta).clamp(1, 4)) as u8;
                    }
                    1 => doc.column_rule = !doc.column_rule,
                    _ => {}
                }
                doc.dirty = true;
            }
        }
        if close {
            self.overlay = Overlay::None;
        }
    }

    fn generate_toc(&mut self, ctx: &egui::Context, title: &str) {
        match build_table_of_contents(self.doc_mut(), ctx, title) {
            Ok((at, entries)) => {
                self.set_cursor(Pos::new(at, 0), false);
                self.after_edit();
                self.flash(format!("Table of Contents: {} entries", entries));
            }
            Err(msg) => self.flash(msg),
        }
    }

    fn handle_toc(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut close = false;
        let mut confirm = false;
        if let Overlay::TableOfContents(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => confirm = true,
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        if st.title.is_empty() {
                            close = true;
                        } else {
                            st.title.pop();
                        }
                    }
                    egui::Event::Text(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                st.title.push(c);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if confirm {
            let title = match &self.overlay {
                Overlay::TableOfContents(st) => st.title.clone(),
                _ => "Contents".to_string(),
            };
            self.overlay = Overlay::None;
            self.generate_toc(ctx, &title);
        }
    }

    fn handle_macros(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut close = false;
        let mut play: Option<String> = None;
        let mut record = false;
        let mut delete = false;
        if let Overlay::Macros(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => st.sel = st.sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => {
                        if !st.names.is_empty() {
                            st.sel = (st.sel + 1).min(st.names.len() - 1);
                        }
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => {
                        play = st.names.get(st.sel).cloned();
                    }
                    egui::Event::Key {
                        key: Key::Backspace | Key::Delete,
                        pressed: true,
                        ..
                    } => delete = true,
                    egui::Event::Text(t) => {
                        let c = t.chars().next().unwrap_or(' ');
                        if c.eq_ignore_ascii_case(&'r') {
                            record = true;
                        } else if c.eq_ignore_ascii_case(&'d') {
                            delete = true;
                        } else if c.eq_ignore_ascii_case(&'p') {
                            play = st.names.get(st.sel).cloned();
                        }
                    }
                    _ => {}
                }
            }
        }
        if delete {
            let name = match &self.overlay {
                Overlay::Macros(st) => st.names.get(st.sel).cloned(),
                _ => None,
            };
            if let Some(name) = name {
                macros::delete_macro(&self.cfg_dir, &name);
                if let Overlay::Macros(st) = &mut self.overlay {
                    st.names = macros::list_macros(&self.cfg_dir);
                    st.sel = st.sel.min(st.names.len().saturating_sub(1));
                    st.message = if st.names.is_empty() {
                        String::new()
                    } else {
                        format!("Deleted '{}'", name)
                    };
                }
            }
            return;
        }
        if record {
            self.overlay = Overlay::None;
            self.prompt(PromptKind::MacroName, "Record macro as:", "");
            return;
        }
        if let Some(name) = play {
            self.play_macro(ctx, &name);
            return;
        }
        if close {
            self.overlay = Overlay::None;
        }
    }

    fn handle_dingbat(&mut self, events: &[egui::Event]) {
        const COLS: usize = DINGBAT_COLS;
        let codes = theme::zapf_dingbat_codes();
        let mut close = false;
        let mut choose: Option<char> = None;
        if let Overlay::Dingbat(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => {
                        if let Some(ch) = dingbat_ready_char(st) {
                            choose = Some(ch);
                        } else {
                            st.message = "Type a valid Zapf Dingbats code or pick a glyph"
                                .to_string();
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, -1),
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, 1),
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, -(COLS as i32)),
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, COLS as i32),
                    egui::Event::Key {
                        key: Key::PageUp,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, -(COLS as i32 * 5)),
                    egui::Event::Key {
                        key: Key::PageDown,
                        pressed: true,
                        ..
                    } => move_dingbat_sel(st, &codes, COLS as i32 * 5),
                    egui::Event::Key {
                        key: Key::Home,
                        pressed: true,
                        ..
                    } => pick_dingbat_index(st, &codes, 0),
                    egui::Event::Key {
                        key: Key::End,
                        pressed: true,
                        ..
                    } => pick_dingbat_index(st, &codes, codes.len().saturating_sub(1)),
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        st.typed.clear();
                        st.message = "Type a font code (for example a, 4, !) or use arrows"
                            .to_string();
                    }
                    egui::Event::Text(t) | egui::Event::Paste(t) => {
                        if let Some(c) = t.chars().find(|c| !c.is_control()) {
                            dingbat_type_char(st, &codes, c);
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if let Some(ch) = choose {
            self.insert_dingbat_char(ch);
        }
    }

    fn insert_dingbat_char(&mut self, ch: char) {
        self.overlay = Overlay::None;
        let saved_typing = self.typing;
        let style = Style {
            font: Some(theme::ZAPF_DINGBATS),
            size: saved_typing.size,
            ..Style::default()
        };
        self.doc_mut().begin_action();
        self.doc_mut().insert_text(&ch.to_string(), style);
        self.typing = saved_typing;
        self.after_typing_style_changed();
        self.after_edit();
        self.flash(format!("Inserted Zapf Dingbats U+{:04X}", ch as u32));
    }

    fn insert_special_char(&mut self, ch: char) {
        self.overlay = Overlay::None;
        let style = self.typing;
        self.doc_mut().begin_action();
        self.doc_mut().insert_text(&ch.to_string(), style);
        self.after_text_insert();
        self.flash(format!("Inserted U+{:04X}", ch as u32));
    }

    fn apply_print_color(&mut self, color: model::PrintColor) {
        if self.doc().has_block() {
            let doc = self.doc_mut();
            doc.begin_action();
            if let Some((a, b)) = doc.selection() {
                doc.for_each_block_slice_mut(a, b, |slice| {
                    for ch in slice {
                        ch.style.color = color;
                    }
                });
            }
            doc.dirty = true;
            self.typing = self.doc().selection_style();
            self.typing_override = false;
        } else {
            self.typing.color = color;
            self.after_typing_style_changed();
        }
        self.flash(format!("Print color: {}", color.name()));
    }

    fn adjust_para_format(&mut self, row: usize, delta: i32) {
        let doc = self.doc_mut();
        doc.begin_action();
        let p_idx = doc.cursor.p;
        if let Some(p) = doc.paras.get_mut(p_idx) {
            match row {
                0 => {
                    let order = [Align::Left, Align::Center, Align::Right, Align::Full];
                    let cur = order.iter().position(|&a| a == p.align).unwrap_or(0) as i32;
                    p.align = order[(cur + delta).rem_euclid(4) as usize];
                }
                1 => p.indent = (p.indent as i32 + delta * 5).clamp(0, 40) as u16,
                2 => p.right_indent = (p.right_indent as i32 + delta * 5).clamp(0, 40) as u16,
                3 => p.hanging = (p.hanging as i32 + delta).clamp(0, 20) as u16,
                4 => p.space_after = (p.space_after as i32 + delta).clamp(0, 16) as u8,
                5 => p.keep_together = !p.keep_together,
                6 => p.keep_with_next = !p.keep_with_next,
                7 => p.center_page = !p.center_page,
                _ => {}
            }
            doc.dirty = true;
        }
        self.after_edit();
    }

    fn handle_para_format(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut adjust: Option<(usize, i32)> = None;
        if let Overlay::ParaFormat(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape | Key::Enter, pressed: true, .. } => {
                        close = true;
                    }
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        *sel = (*sel + 7) % 8;
                    }
                    egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                        *sel = (*sel + 1) % 8;
                    }
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                        adjust = Some((*sel, -1));
                    }
                    egui::Event::Key { key: Key::ArrowRight | Key::Space, pressed: true, .. } => {
                        adjust = Some((*sel, 1));
                    }
                    _ => {}
                }
            }
        }
        if let Some((r, d)) = adjust {
            self.adjust_para_format(r, d);
        }
        if close {
            self.overlay = Overlay::None;
        }
    }

    fn handle_section_layout(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut apply = false;
        let mut clear = false;
        if let Overlay::SectionLayout(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } => apply = true,
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        st.sel = (st.sel + 9) % 10;
                    }
                    egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                        st.sel = (st.sel + 1) % 10;
                    }
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                        adjust_section_draft(&mut st.draft, st.sel, -1);
                    }
                    egui::Event::Key { key: Key::ArrowRight | Key::Space, pressed: true, .. } => {
                        adjust_section_draft(&mut st.draft, st.sel, 1);
                    }
                    egui::Event::Key { key: Key::C, pressed: true, .. } => clear = true,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if clear {
            self.doc_mut().begin_action();
            let p = self.doc().cursor.p;
            self.doc_mut().paras[p].section = None;
            self.doc_mut().dirty = true;
            self.after_edit();
            self.overlay = Overlay::None;
            self.flash("Section layout cleared");
        } else if apply {
            let draft = match &self.overlay {
                Overlay::SectionLayout(st) => Some(st.draft.clone()),
                _ => None,
            };
            if let Some(sec) = draft {
                self.doc_mut().begin_action();
                let p = self.doc().cursor.p;
                self.doc_mut().paras[p].section = if sec.is_empty() { None } else { Some(sec) };
                self.doc_mut().dirty = true;
                self.after_edit();
                self.overlay = Overlay::None;
                self.flash("Section layout applied");
            }
        }
    }

    fn handle_print_color(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut pick: Option<usize> = None;
        let total = model::PrintColor::ALL.len();
        if let Overlay::PrintColor(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } => pick = Some(*sel),
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                        if *sel >= 6 { *sel -= 6; } else { *sel = (*sel + 6).min(total - 1); }
                    }
                    egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } => {
                        if *sel + 6 < total { *sel += 6; } else { *sel -= 6; }
                    }
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        *sel = (*sel + total - 1) % total;
                    }
                    egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                        *sel = (*sel + 1) % total;
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Some(idx) = pick {
            if let Some(&color) = model::PrintColor::ALL.get(idx) {
                self.apply_print_color(color);
                self.overlay = Overlay::None;
            }
        }
    }

    fn handle_endnote(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut save = false;
        let mut open_edit: Option<Option<u32>> = None;
        let mut delete_id: Option<u32> = None;
        let mut goto_id: Option<u32> = None;
        let mut opt_adjust: Option<(usize, i32)> = None;
        let mut heading_edit: Option<Option<char>> = None; // Some(None)=backspace, Some(Some(c))=push

        let order = self.doc().endnote_order();
        let count = order.len();
        if let Overlay::Endnote(st) = &mut self.overlay {
            for ev in events {
                match &mut st.mode {
                    EndnoteMode::Edit { text, .. } => match ev {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. }
                            if modifiers.ctrl || modifiers.command => save = true,
                        egui::Event::Key { key: Key::Enter, pressed: true, .. } => text.push('\n'),
                        egui::Event::Key { key: Key::Backspace, pressed: true, .. } => {
                            text.pop();
                        }
                        egui::Event::Text(t) => {
                            for c in t.chars() {
                                if !c.is_control() {
                                    text.push(c);
                                }
                            }
                        }
                        egui::Event::Paste(t) => text.push_str(t),
                        _ => {}
                    },
                    EndnoteMode::List { sel, editing_heading } => match ev {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => {
                            if *editing_heading {
                                *editing_heading = false;
                            } else {
                                close = true;
                            }
                        }
                        egui::Event::Key { key: Key::Enter, pressed: true, .. } => {
                            if *editing_heading {
                                *editing_heading = false;
                            } else if *sel < count {
                                open_edit = Some(Some(order[*sel].0));
                            } else if *sel == count + 2 {
                                *editing_heading = true;
                            }
                        }
                        egui::Event::Key { key: Key::Backspace, pressed: true, .. }
                            if *editing_heading => heading_edit = Some(None),
                        egui::Event::Text(t) if *editing_heading => {
                            for c in t.chars() {
                                if !c.is_control() {
                                    heading_edit = Some(Some(c));
                                }
                            }
                        }
                        egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                            *editing_heading = false;
                            *sel = sel.saturating_sub(1);
                        }
                        egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                            *editing_heading = false;
                            *sel = (*sel + 1).min(count + 3);
                        }
                        egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. }
                            if *sel >= count && !*editing_heading => {
                                opt_adjust = Some((*sel - count, -1));
                            }
                        egui::Event::Key { key: Key::ArrowRight, pressed: true, .. }
                            if *sel >= count && !*editing_heading => {
                                opt_adjust = Some((*sel - count, 1));
                            }
                        egui::Event::Key { key: Key::N, pressed: true, .. }
                            if !*editing_heading => open_edit = Some(None),
                        egui::Event::Key { key: Key::G, pressed: true, .. }
                            if !*editing_heading && *sel < count => goto_id = Some(order[*sel].0),
                        egui::Event::Key { key: Key::D | Key::Delete, pressed: true, .. }
                            if !*editing_heading && *sel < count => delete_id = Some(order[*sel].0),
                        _ => {}
                    },
                }
            }
        }
        if let Some(he) = heading_edit {
            self.doc_mut().begin_action();
            match he {
                None => {
                    self.doc_mut().endnote_opts.heading.pop();
                }
                Some(c) if self.doc().endnote_opts.heading.chars().count() < 40 => {
                    self.doc_mut().endnote_opts.heading.push(c);
                }
                _ => {}
            }
            self.doc_mut().dirty = true;
        }
        if close {
            self.overlay = Overlay::None;
        } else if save {
            self.save_endnote();
        } else if let Some(id) = open_edit {
            self.open_endnote_edit(id);
        } else if let Some(id) = goto_id {
            if let Some((_, pos)) = self.doc().endnote_order().into_iter().find(|(eid, _)| *eid == id) {
                self.set_cursor(pos, false);
                self.overlay = Overlay::None;
                self.flash("Jumped to endnote");
            }
        } else if let Some(id) = delete_id {
            self.doc_mut().begin_action();
            self.doc_mut().delete_endnote(id);
            self.flash("Endnote deleted");
        } else if let Some((opt, delta)) = opt_adjust {
            self.adjust_endnote_opt(opt, delta);
        }
    }

    fn save_endnote(&mut self) {
        let (id, text) = match &self.overlay {
            Overlay::Endnote(EndnoteState {
                mode: EndnoteMode::Edit { id, text, .. },
            }) => (*id, text.clone()),
            _ => return,
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            if let Some(eid) = id {
                self.doc_mut().begin_action();
                self.doc_mut().delete_endnote(eid);
                self.flash("Endnote removed");
            }
            self.overlay = Overlay::None;
            return;
        }
        self.doc_mut().begin_action();
        if let Some(eid) = id {
            self.doc_mut().update_endnote(eid, text);
            self.flash("Endnote updated");
        } else {
            self.doc_mut().insert_endnote(text);
            self.flash("Endnote inserted");
        }
        self.after_edit();
        self.overlay = Overlay::None;
    }

    fn adjust_endnote_opt(&mut self, opt: usize, delta: i32) {
        if opt == 2 {
            if let Overlay::Endnote(EndnoteState {
                mode: EndnoteMode::List { editing_heading, .. },
            }) = &mut self.overlay
            {
                *editing_heading = true;
            }
            return;
        }
        self.doc_mut().begin_action();
        let eo = &mut self.doc_mut().endnote_opts;
        match opt {
            0 => eo.start_num = (eo.start_num as i32 + delta).clamp(1, 9999) as u32,
            1 => {
                let all = PageNumStyle::ALL;
                let idx = all.iter().position(|&s| s == eo.style).unwrap_or(0) as i32;
                eo.style = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
            }
            3 => eo.new_page = !eo.new_page,
            _ => {}
        }
        self.doc_mut().dirty = true;
    }

    fn handle_special_char(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut insert: Option<char> = None;
        if let Overlay::SpecialChar(st) = &mut self.overlay {
            for ev in events {
                let (_, items) = SPECIAL_CHAR_CATS[st.cat.min(SPECIAL_CHAR_CATS.len() - 1)];
                let count = items.len();
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } => {
                        if let Some(ch) = special_char_ready(st) {
                            insert = Some(ch);
                        } else {
                            st.message = "Type a character or hex code (e.g. 2014 or U+2014)".to_string();
                        }
                    }
                    egui::Event::Key { key: Key::Tab, pressed: true, modifiers, .. } => {
                        let d = if modifiers.shift { -1 } else { 1 };
                        st.cat = (st.cat as i32 + d).rem_euclid(SPECIAL_CHAR_CATS.len() as i32) as usize;
                        st.sel = 0;
                        let (_, next_items) = SPECIAL_CHAR_CATS[st.cat];
                        if let Some(&(ch, _)) = next_items.first() {
                            st.typed = ch.to_string();
                        }
                        st.message.clear();
                    }
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } if count > 0 => {
                        st.sel = st.sel.saturating_sub(1);
                        st.typed = items[st.sel].0.to_string();
                        st.message.clear();
                    }
                    egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } if count > 0 => {
                        st.sel = (st.sel + 1).min(count - 1);
                        st.typed = items[st.sel].0.to_string();
                        st.message.clear();
                    }
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } if count > 0 => {
                        st.sel = st.sel.saturating_sub(12);
                        st.typed = items[st.sel].0.to_string();
                        st.message.clear();
                    }
                    egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } if count > 0 => {
                        st.sel = (st.sel + 12).min(count - 1);
                        st.typed = items[st.sel].0.to_string();
                        st.message.clear();
                    }
                    egui::Event::Key { key: Key::Backspace, pressed: true, .. } => {
                        st.typed.pop();
                        st.message.clear();
                    }
                    egui::Event::Text(t) | egui::Event::Paste(t) => {
                        for c in t.chars() {
                            if !c.is_control() && st.typed.chars().count() < 8 {
                                if st.typed.chars().count() == 1
                                    && !c.is_ascii_hexdigit()
                                    && c != '+'
                                    && c != 'U'
                                    && c != 'u'
                                {
                                    st.typed = c.to_string();
                                } else {
                                    st.typed.push(c);
                                }
                            }
                        }
                        st.message.clear();
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Some(ch) = insert {
            self.insert_special_char(ch);
        }
    }

    fn handle_files(&mut self, events: &[egui::Event], _ctx: &egui::Context) {
        let mut close = false;
        let mut activate = false;
        let mut parent = false;
        let mut refresh = false;
        if let Overlay::Files(f) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Text(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                f.name.push(c);
                            }
                        }
                    }
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        if f.name.is_empty() {
                            parent = true;
                        } else {
                            f.name.pop();
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => {
                        if !f.entries.is_empty() {
                            f.sel = (f.sel + 1).min(f.entries.len() - 1);
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => {
                        f.sel = f.sel.saturating_sub(1);
                    }
                    egui::Event::Key {
                        key: Key::PageDown,
                        pressed: true,
                        ..
                    } => {
                        if !f.entries.is_empty() {
                            f.sel = (f.sel + 12).min(f.entries.len() - 1);
                        }
                    }
                    egui::Event::Key {
                        key: Key::PageUp,
                        pressed: true,
                        ..
                    } => {
                        f.sel = f.sel.saturating_sub(12);
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => activate = true,
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::F5,
                        pressed: true,
                        ..
                    } => refresh = true,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if refresh {
            if let Overlay::Files(f) = &mut self.overlay {
                refresh_entries(f);
            }
            return;
        }
        if parent {
            if let Overlay::Files(f) = &mut self.overlay {
                if let Some(p) = f.dir.parent() {
                    f.dir = p.to_path_buf();
                    f.sel = 0;
                    f.scroll = 0;
                    refresh_entries(f);
                }
            }
            return;
        }
        if activate {
            self.file_activate();
        }
    }

    fn file_activate(&mut self) {
        let (path, mode) = {
            let Overlay::Files(f) = &self.overlay else {
                return;
            };
            if f.entries.is_empty() && f.name.trim().is_empty() {
                return;
            }
            let selected = f.entries.get(f.sel).cloned();
            if let Some(entry) = &selected {
                if entry.dir {
                    (f.dir.join(entry.name.trim_end_matches('/')), FileMode::Open)
                } else if !f.name.trim().is_empty() {
                    (f.dir.join(f.name.trim()), f.mode)
                } else {
                    (f.dir.join(&entry.name), f.mode)
                }
            } else {
                (f.dir.join(f.name.trim()), f.mode)
            }
        };
        if path.is_dir() {
            if let Overlay::Files(f) = &mut self.overlay {
                f.dir = path;
                f.sel = 0;
                f.scroll = 0;
                f.name.clear();
                refresh_entries(f);
            }
            return;
        }
        match file_mode_of(&self.overlay) {
            Some(FileMode::Open) => self.open_doc(path),
            Some(FileMode::Save) => {
                self.save_as_path(path.clone());
                self.doc_dir = path
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| self.doc_dir.clone());
                self.save_settings();
            }
            None => {}
        }
        let _ = mode;
    }

    fn handle_help(&mut self, events: &[egui::Event]) {
        let mut page_delta = 0;
        let mut close = false;
        for ev in events {
            match ev {
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => close = true,
                egui::Event::Key {
                    key: Key::F3,
                    pressed: true,
                    ..
                } => {
                    let now = self.time;
                    if now - self.f3_at < 1.6 {
                        self.f3_count += 1;
                    } else {
                        self.f3_count = 1;
                    }
                    self.f3_at = now;
                    if self.f3_count >= 3 {
                        self.f3_count = 0;
                        self.overlay = Overlay::About;
                    } else {
                        page_delta += 1;
                    }
                }
                egui::Event::Key {
                    key: Key::ArrowRight | Key::PageDown | Key::Enter,
                    pressed: true,
                    ..
                } => page_delta += 1,
                egui::Event::Key {
                    key: Key::ArrowLeft | Key::PageUp,
                    pressed: true,
                    ..
                } => page_delta -= 1,
                _ => {}
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if page_delta != 0 {
            if let Overlay::Help(page) = &self.overlay {
                let n = HELP.len() as i32;
                let p = (*page as i32 + page_delta).clamp(0, n - 1) as usize;
                self.overlay = Overlay::Help(p);
            }
        }
    }

    fn handle_print(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        const VISIBLE: usize = 5;
        let mut do_print = false;
        let mut close = false;
        let mut move_sel = 0i32;
        let mut copies_delta = 0i32;
        let mut duplex_delta = 0i32;
        let mut source_delta = 0i32;
        let mut tab = 0i32;
        let mut typed = String::new();
        let mut backspace = false;

        if let Overlay::Print(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => do_print = true,
                    egui::Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } => tab = if modifiers.shift { -1 } else { 1 },
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::List => move_sel = -1,
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::List => move_sel = 1,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Copies => copies_delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Copies => copies_delta = 1,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Duplex => duplex_delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Duplex => duplex_delta = 1,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Source => source_delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } if st.focus == PrintFocus::Source => source_delta = 1,
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => backspace = true,
                    egui::Event::Text(text) => typed.push_str(text),
                    _ => {}
                }
            }

            if tab != 0 {
                st.focus = match (st.focus, tab > 0) {
                    (PrintFocus::List, true) => PrintFocus::Copies,
                    (PrintFocus::Copies, true) => PrintFocus::Pages,
                    (PrintFocus::Pages, true) => PrintFocus::Duplex,
                    (PrintFocus::Duplex, true) => PrintFocus::Source,
                    (PrintFocus::Source, true) => PrintFocus::List,
                    (PrintFocus::List, false) => PrintFocus::Source,
                    (PrintFocus::Source, false) => PrintFocus::Duplex,
                    (PrintFocus::Duplex, false) => PrintFocus::Pages,
                    (PrintFocus::Pages, false) => PrintFocus::Copies,
                    (PrintFocus::Copies, false) => PrintFocus::List,
                };
            }

            if move_sel != 0 {
                let last = st.printers.len();
                let next = (st.sel as i32 + move_sel).clamp(0, last as i32) as usize;
                if next != st.sel {
                    st.duplex_idx = 0;
                    st.source_idx = 0;
                }
                st.sel = next;
                if st.sel < st.scroll {
                    st.scroll = st.sel;
                } else if st.sel >= st.scroll + VISIBLE {
                    st.scroll = st.sel + 1 - VISIBLE;
                }
            }

            if copies_delta != 0 {
                let current = st.copies.trim().parse::<i32>().unwrap_or(1);
                st.copies = (current + copies_delta).clamp(1, 99).to_string();
            }
            if duplex_delta != 0 {
                if let Some(pr) = st.printers.get(st.sel) {
                    let count = pr.capabilities.duplex_choices.len() + 1;
                    if count > 1 {
                        st.duplex_idx = (st.duplex_idx as i32 + duplex_delta)
                            .rem_euclid(count as i32) as usize;
                    }
                }
            }
            if source_delta != 0 {
                if let Some(pr) = st.printers.get(st.sel) {
                    let count = pr.capabilities.source_choices.len() + 1;
                    if count > 1 {
                        st.source_idx = (st.source_idx as i32 + source_delta)
                            .rem_euclid(count as i32) as usize;
                    }
                }
            }

            if backspace {
                match st.focus {
                    PrintFocus::Copies => {
                        st.copies.pop();
                    }
                    PrintFocus::Pages => {
                        st.pages.pop();
                    }
                    PrintFocus::List | PrintFocus::Duplex | PrintFocus::Source => {}
                }
            }

            for c in typed.chars() {
                match st.focus {
                    PrintFocus::Copies => {
                        if c.is_ascii_digit() && st.copies.len() < 2 {
                            st.copies.push(c);
                        }
                    }
                    PrintFocus::Pages => {
                        if (c.is_ascii_digit() || c == ',' || c == '-' || c == ' ')
                            && st.pages.len() < 20
                        {
                            st.pages.push(c);
                        }
                    }
                    PrintFocus::List | PrintFocus::Duplex | PrintFocus::Source => {}
                }
            }
        }

        if close {
            self.close_print();
            return;
        }
        if do_print {
            self.print_now(ctx);
        }
    }

    fn handle_preview(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut delta = 0;
        let mut scroll_by = 0.0f32;
        let mut set_zoom: Option<u8> = None;
        let mut close = false;
        let mut export_pdf = false;
        let mut print = false;
        let mut page_now = 0usize;
        if let Overlay::Preview(page) = &self.overlay {
            page_now = *page;
        }
        for ev in events {
            match ev {
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => close = true,
                egui::Event::Key {
                    key: Key::P,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.ctrl && !modifiers.alt => print = true,
                egui::Event::Key {
                    key: Key::E,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.ctrl && !modifiers.alt => export_pdf = true,
                egui::Event::Key {
                    key: Key::PageDown | Key::ArrowRight,
                    pressed: true,
                    ..
                } => delta += 1,
                egui::Event::Key {
                    key: Key::PageUp | Key::ArrowLeft,
                    pressed: true,
                    ..
                } => delta -= 1,
                egui::Event::Key {
                    key: Key::ArrowDown,
                    pressed: true,
                    ..
                } => scroll_by += 46.0,
                egui::Event::Key {
                    key: Key::ArrowUp,
                    pressed: true,
                    ..
                } => scroll_by -= 46.0,
                egui::Event::Key {
                    key: Key::Num1,
                    pressed: true,
                    ..
                } => set_zoom = Some(0),
                egui::Event::Key {
                    key: Key::Num2,
                    pressed: true,
                    ..
                } => set_zoom = Some(1),
                egui::Event::Key {
                    key: Key::Num3,
                    pressed: true,
                    ..
                } => set_zoom = Some(2),
                egui::Event::Key {
                    key: Key::Home,
                    pressed: true,
                    ..
                } => {
                    self.overlay = Overlay::Preview(0);
                    self.preview_scroll = 0.0;
                }
                egui::Event::Key {
                    key: Key::End,
                    pressed: true,
                    ..
                } => {
                    let n = self.preview.as_ref().map(|p| p.pages.len()).unwrap_or(1);
                    self.overlay = Overlay::Preview(n.saturating_sub(1));
                    self.preview_scroll = 0.0;
                }
                _ => {}
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if print {
            self.open_print(ctx, Some(page_now));
            return;
        }
        if export_pdf {
            self.pdf_from_preview = true;
            self.exec(Cmd::PrintPdf, ctx);
            return;
        }
        if let Some(mode) = set_zoom {
            self.preview_zoom = mode;
            self.preview_scroll = 0.0;
            self.preview_scroll_max = 0.0;
        }
        let wheel = ctx.input(|i| i.raw_scroll_delta.y);
        if wheel != 0.0 {
            scroll_by -= wheel;
        }
        if scroll_by != 0.0 && self.preview_zoom > 0 {
            self.preview_scroll =
                (self.preview_scroll + scroll_by).clamp(0.0, self.preview_scroll_max);
        }
        if delta != 0 {
            if let Overlay::Preview(page) = &self.overlay {
                let n = self.preview.as_ref().map(|p| p.pages.len()).unwrap_or(1) as i32;
                let p = (*page as i32 + delta).clamp(0, n - 1) as usize;
                self.overlay = Overlay::Preview(p);
                self.preview_scroll = 0.0;
            }
        }
    }

    fn handle_spell(&mut self, events: &[egui::Event]) {
        let mut change = false;
        let mut ignore = false;
        let mut add = false;
        let mut close = false;
        let mut pick: Option<usize> = None;
        if let Overlay::Spell(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => change = true,
                    egui::Event::Key {
                        key: Key::ArrowDown | Key::Tab,
                        pressed: true,
                        ..
                    } => {
                        if !st.sugg.is_empty() {
                            st.sel = (st.sel + 1) % st.sugg.len();
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => {
                        if !st.sugg.is_empty() {
                            st.sel = (st.sel + st.sugg.len() - 1) % st.sugg.len();
                        }
                    }
                    egui::Event::Text(t) => {
                        let low = t.to_lowercase();
                        if low == "i" {
                            ignore = true;
                        } else if low == "a" {
                            add = true;
                        } else if let Some(d) = low.chars().next().and_then(|c| c.to_digit(10)) {
                            if d >= 1 {
                                pick = Some(d as usize - 1);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Some(i) = pick {
            let valid = if let Overlay::Spell(st) = &mut self.overlay {
                if i < st.sugg.len() {
                    st.sel = i;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            if valid {
                self.spell_change();
            }
        } else if change {
            self.spell_change();
        } else if ignore {
            self.spell_ignore();
        } else if add {
            self.spell_add();
        }
    }

    fn handle_fix(&mut self, events: &[egui::Event]) {
        let mut change = false;
        let mut ignore = false;
        let mut add = false;
        let mut close = false;
        let mut pick: Option<usize> = None;
        if let Overlay::SpellFix(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => change = true,
                    egui::Event::Key {
                        key: Key::ArrowDown | Key::Tab,
                        pressed: true,
                        ..
                    } => {
                        if !st.sugg.is_empty() {
                            st.sel = (st.sel + 1) % st.sugg.len();
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => {
                        if !st.sugg.is_empty() {
                            st.sel = (st.sel + st.sugg.len() - 1) % st.sugg.len();
                        }
                    }
                    egui::Event::Text(t) => {
                        let low = t.to_lowercase();
                        if low == "i" {
                            ignore = true;
                        } else if low == "a" {
                            add = true;
                        } else if let Some(d) = low.chars().next().and_then(|c| c.to_digit(10)) {
                            if d >= 1 {
                                pick = Some(d as usize - 1);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Some(i) = pick {
            self.fix_change(Some(i));
        } else if change {
            self.fix_change(None);
        } else if ignore {
            self.fix_ignore();
        } else if add {
            self.fix_add();
        }
    }

    fn handle_thesaurus(&mut self, events: &[egui::Event]) {
        let mut apply = false;
        let mut close = false;
        let mut changed = false;
        if let Overlay::Thesaurus(t) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Text(text) => {
                        if !t.edited {
                            t.query.clear();
                            t.edited = true;
                        }
                        for c in text.chars() {
                            if !c.is_control() {
                                t.query.push(c);
                            }
                        }
                        changed = true;
                    }
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        t.edited = true;
                        t.query.pop();
                        changed = true;
                    }
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => {
                        if !t.results.is_empty() {
                            t.sel = (t.sel + 1) % t.results.len();
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => {
                        if !t.results.is_empty() {
                            t.sel = (t.sel + t.results.len() - 1) % t.results.len();
                        }
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => apply = true,
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if apply {
            self.thesaurus_apply();
        } else if changed {
            self.thesaurus_refresh();
        }
    }

    fn handle_header_footer(&mut self, events: &[egui::Event]) {
        let mut close = false;
        for ev in events {
            let mut slot = 0usize;
            let mut sel = 0usize;
            let mut delta = 0i32;
            let mut text_push: Option<char> = None;
            let mut text_pop = false;
            let mut text_clear = false;
            if let Overlay::HeaderFooter(st) = &mut self.overlay {
                match ev {
                    egui::Event::Key { key: Key::Escape | Key::Enter, pressed: true, .. } => {
                        close = true;
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        st.sel = st.sel.saturating_sub(1);
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                        st.sel = (st.sel + 1).min(5);
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                        delta = -1;
                    }
                    egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } => {
                        delta = 1;
                    }
                    egui::Event::Key { key: Key::Space, pressed: true, .. } if st.sel != 3 => {
                        delta = 1;
                    }
                    egui::Event::Key { key: Key::Backspace, pressed: true, .. } if st.sel == 3 => {
                        text_pop = true;
                    }
                    egui::Event::Key { key: Key::D, pressed: true, modifiers, .. }
                        if modifiers.ctrl || modifiers.command =>
                    {
                        text_clear = true;
                    }
                    egui::Event::Text(t) if st.sel == 3 => {
                        for c in t.chars() {
                            if !c.is_control() {
                                text_push = Some(c);
                                break;
                            }
                        }
                    }
                    _ => continue,
                }
                slot = st.slot;
                sel = st.sel;
            }
            if let egui::Event::Text(t) = ev {
                if sel == 3 && text_push.is_some() {
                    let s: String = t.chars().filter(|c| !c.is_control()).collect();
                    if !s.is_empty() {
                        self.hf_ensure_snap();
                        hf_slot_mut(self.doc_mut(), slot).text.push_str(&s);
                        self.doc_mut().dirty = true;
                    }
                    continue;
                }
            }
            if text_pop {
                self.hf_ensure_snap();
                hf_slot_mut(self.doc_mut(), slot).text.pop();
                self.doc_mut().dirty = true;
            } else if text_clear {
                self.hf_ensure_snap();
                hf_slot_mut(self.doc_mut(), slot).text.clear();
                self.doc_mut().dirty = true;
            } else if delta != 0 {
                self.adjust_header_footer(sel, delta);
            }
        }
        if close {
            self.overlay = Overlay::None;
        }
    }

    fn hf_ensure_snap(&mut self) {
        let need = matches!(&self.overlay, Overlay::HeaderFooter(st) if !st.snap_taken);
        if need {
            self.doc_mut().begin_action();
            if let Overlay::HeaderFooter(st) = &mut self.overlay {
                st.snap_taken = true;
            }
        }
    }

    fn adjust_header_footer(&mut self, sel: usize, delta: i32) {
        let slot = match &self.overlay {
            Overlay::HeaderFooter(st) => st.slot,
            _ => return,
        };
        match sel {
            0 => {
                if let Overlay::HeaderFooter(st) = &mut self.overlay {
                    st.slot = (st.slot as i32 + delta).rem_euclid(4) as usize;
                }
            }
            1 => {
                self.hf_ensure_snap();
                let hf = hf_slot_mut(self.doc_mut(), slot);
                let all = HeaderFooterPages::ALL;
                let idx = all.iter().position(|&p| p == hf.pages).unwrap_or(0) as i32;
                hf.pages = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
                self.doc_mut().dirty = true;
            }
            2 => {
                self.hf_ensure_snap();
                let hf = hf_slot_mut(self.doc_mut(), slot);
                let order = [Align::Left, Align::Center, Align::Right];
                let idx = order.iter().position(|&a| a == hf.align).unwrap_or(0) as i32;
                hf.align = order[(idx + delta).rem_euclid(order.len() as i32) as usize];
                self.doc_mut().dirty = true;
            }
            4 => {
                self.hf_ensure_snap();
                self.doc_mut().suppress_header_first = !self.doc().suppress_header_first;
                self.doc_mut().dirty = true;
            }
            5 => {
                self.hf_ensure_snap();
                self.doc_mut().suppress_footer_first = !self.doc().suppress_footer_first;
                self.doc_mut().dirty = true;
            }
            _ => {}
        }
    }

    fn pgnum_ensure_snap(&mut self) {
        let need = matches!(&self.overlay, Overlay::PageNumber(st) if !st.snap_taken);
        if need {
            self.doc_mut().begin_action();
            if let Overlay::PageNumber(st) = &mut self.overlay {
                st.snap_taken = true;
            }
        }
    }

    fn handle_page_number(&mut self, events: &[egui::Event]) {
        let mut close = false;
        for ev in events {
            let mut sel = 0usize;
            let mut delta = 0i32;
            let mut pop = false;
            let mut typed: Option<String> = None;
            if let Overlay::PageNumber(st) = &mut self.overlay {
                match ev {
                    egui::Event::Key { key: Key::Escape | Key::Enter, pressed: true, .. } => {
                        close = true;
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        st.sel = st.sel.saturating_sub(1);
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                        st.sel = (st.sel + 1).min(4);
                        continue;
                    }
                    egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                        delta = -1;
                    }
                    egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } => {
                        delta = 1;
                    }
                    egui::Event::Key { key: Key::Space, pressed: true, .. } if st.sel != 4 => {
                        delta = 1;
                    }
                    egui::Event::Key { key: Key::Backspace, pressed: true, .. } => {
                        pop = true;
                    }
                    egui::Event::Text(t) => {
                        let s: String = t.chars().filter(|c| !c.is_control()).collect();
                        if !s.is_empty() {
                            typed = Some(s);
                        }
                    }
                    _ => continue,
                }
                sel = st.sel;
            }
            if pop {
                if sel == 2 {
                    self.pgnum_ensure_snap();
                    if let Overlay::PageNumber(st) = &mut self.overlay {
                        st.start_text.pop();
                        let n = st.start_text.parse::<u32>().unwrap_or(1).clamp(1, 9999);
                        self.doc_mut().page_numbering.start_num = n;
                        self.doc_mut().dirty = true;
                    }
                } else if sel == 4 {
                    self.pgnum_ensure_snap();
                    self.doc_mut().page_numbering.format.pop();
                    self.doc_mut().dirty = true;
                }
            } else if let Some(s) = typed {
                if sel == 2 {
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    if !digits.is_empty() {
                        self.pgnum_ensure_snap();
                        if let Overlay::PageNumber(st) = &mut self.overlay {
                            if st.start_text.len() < 4 {
                                st.start_text.push_str(&digits);
                            }
                            let n = st.start_text.parse::<u32>().unwrap_or(1).clamp(1, 9999);
                            st.start_text = n.to_string();
                            self.doc_mut().page_numbering.start_num = n;
                            self.doc_mut().dirty = true;
                        }
                    }
                } else if sel == 4 {
                    self.pgnum_ensure_snap();
                    self.doc_mut().page_numbering.format.push_str(&s);
                    self.doc_mut().dirty = true;
                }
            } else if delta != 0 {
                self.adjust_page_number(sel, delta);
            }
        }
        if close {
            self.overlay = Overlay::None;
        }
    }

    fn adjust_page_number(&mut self, sel: usize, delta: i32) {
        self.pgnum_ensure_snap();
        let doc = self.doc_mut();
        match sel {
            0 => {
                let all = PageNumPos::ALL;
                let idx = all.iter().position(|&p| p == doc.page_numbering.position).unwrap_or(0) as i32;
                doc.page_numbering.position = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
            }
            1 => {
                let all = PageNumStyle::ALL;
                let idx = all.iter().position(|&p| p == doc.page_numbering.style).unwrap_or(0) as i32;
                doc.page_numbering.style = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
            }
            2 => {
                let next = (doc.page_numbering.start_num as i32 + delta).clamp(1, 9999) as u32;
                doc.page_numbering.start_num = next;
                if let Overlay::PageNumber(st) = &mut self.overlay {
                    st.start_text = next.to_string();
                }
            }
            3 => {
                doc.page_numbering.suppress_first = !doc.page_numbering.suppress_first;
            }
            _ => {}
        }
        self.doc_mut().dirty = true;
    }

    fn handle_tab_set(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut apply = false;
        if let Overlay::TabSet(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } => apply = true,
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                        st.sel = st.sel.saturating_sub(1);
                    }
                    egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } => {
                        if !st.stops.is_empty() {
                            st.sel = (st.sel + 1).min(st.stops.len() - 1);
                        }
                    }
                    egui::Event::Key { key: Key::ArrowLeft | Key::Minus, pressed: true, .. } => {
                        tab_adjust_pos(st, -1);
                    }
                    egui::Event::Key { key: Key::ArrowRight | Key::Equals | Key::Plus, pressed: true, .. } => {
                        tab_adjust_pos(st, 1);
                    }
                    egui::Event::Key { key: Key::T, pressed: true, .. } => tab_cycle_kind(st),
                    egui::Event::Key { key: Key::L, pressed: true, .. } => tab_cycle_leader(st),
                    egui::Event::Key { key: Key::A, pressed: true, .. } => tab_add_stop(st),
                    egui::Event::Key { key: Key::D | Key::Delete, pressed: true, .. } => tab_delete_stop(st),
                    egui::Event::Key { key: Key::R, pressed: true, .. } => {
                        st.stops = model::default_tab_stops();
                        st.sel = 0;
                        st.scroll = 0;
                    }
                    egui::Event::Key { key: Key::C, pressed: true, .. } => {
                        st.stops.clear();
                        st.sel = 0;
                        st.scroll = 0;
                    }
                    _ => {}
                }
                if st.sel < st.scroll {
                    st.scroll = st.sel;
                } else if st.sel >= st.scroll + 7 {
                    st.scroll = st.sel - 6;
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if apply {
            let stops = match &self.overlay {
                Overlay::TabSet(st) => st.stops.clone(),
                _ => return,
            };
            self.doc_mut().begin_action();
            self.doc_mut().tab_stops = stops;
            self.doc_mut().dirty = true;
            self.overlay = Overlay::None;
            self.flash("Tab stops updated");
        }
    }

    fn handle_footnote(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut save = false;
        let mut delete_id: Option<u32> = None;
        let mut open_edit: Option<Option<u32>> = None;
        let mut goto_id: Option<u32> = None;
        let mut opt_adjust: Option<(usize, i32)> = None;

        let order = self.doc().footnote_order();
        if let Overlay::Footnote(st) = &mut self.overlay {
            for ev in events {
                match &mut st.mode {
                    FootnoteMode::Edit { id, text, .. } => match ev {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                        egui::Event::Key { key: Key::F7, pressed: true, .. } => save = true,
                        egui::Event::Key { key: Key::Enter, pressed: true, modifiers, .. } => {
                            if modifiers.shift {
                                text.push('\n');
                            } else {
                                save = true;
                            }
                        }
                        egui::Event::Key { key: Key::Backspace, pressed: true, .. } => {
                            text.pop();
                        }
                        egui::Event::Key { key: Key::D, pressed: true, modifiers, .. }
                            if modifiers.ctrl || modifiers.command =>
                        {
                            if let Some(fid) = *id {
                                delete_id = Some(fid);
                            }
                        }
                        egui::Event::Text(t) => {
                            for c in t.chars() {
                                if !c.is_control() {
                                    text.push(c);
                                }
                            }
                        }
                        _ => {}
                    },
                    FootnoteMode::List { sel } => {
                        let total_rows = order.len() + 4;
                        match ev {
                            egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                            egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                                *sel = sel.saturating_sub(1);
                            }
                            egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } => {
                                if total_rows > 0 {
                                    *sel = (*sel + 1).min(total_rows - 1);
                                }
                            }
                            egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } => {
                                if *sel >= order.len() {
                                    opt_adjust = Some((*sel - order.len(), -1));
                                }
                            }
                            egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } => {
                                if *sel >= order.len() {
                                    opt_adjust = Some((*sel - order.len(), 1));
                                }
                            }
                            egui::Event::Key { key: Key::Space, pressed: true, .. } => {
                                if *sel >= order.len() {
                                    opt_adjust = Some((*sel - order.len(), 1));
                                }
                            }
                            egui::Event::Key { key: Key::Enter, pressed: true, .. } => {
                                if *sel < order.len() {
                                    open_edit = Some(Some(order[*sel].0));
                                } else {
                                    opt_adjust = Some((*sel - order.len(), 1));
                                }
                            }
                            egui::Event::Key { key: Key::N, pressed: true, .. } => {
                                open_edit = Some(None);
                            }
                            egui::Event::Key { key: Key::G, pressed: true, .. } => {
                                if let Some((fid, _)) = order.get(*sel) {
                                    goto_id = Some(*fid);
                                }
                            }
                            egui::Event::Key { key: Key::D | Key::Delete, pressed: true, .. } => {
                                if let Some((fid, _)) = order.get(*sel) {
                                    delete_id = Some(*fid);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if save {
            self.save_footnote_edit();
        } else if let Some(fid) = delete_id {
            self.doc_mut().begin_action();
            self.doc_mut().delete_footnote(fid);
            self.after_edit();
            self.flash("Footnote deleted");
            if matches!(&self.overlay, Overlay::Footnote(st) if matches!(st.mode, FootnoteMode::Edit { .. })) {
                self.overlay = Overlay::None;
            } else {
                let max = self.doc().footnote_order().len() + 3;
                if let Overlay::Footnote(st) = &mut self.overlay {
                    if let FootnoteMode::List { sel } = &mut st.mode {
                        *sel = (*sel).min(max);
                    }
                }
            }
        } else if let Some(target) = open_edit {
            self.open_footnote_edit(target);
        } else if let Some(fid) = goto_id {
            if let Some((_, pos)) = self.doc().footnote_order().into_iter().find(|(id, _)| *id == fid) {
                self.set_cursor(pos, false);
                self.overlay = Overlay::None;
            }
        } else if let Some((opt, delta)) = opt_adjust {
            self.adjust_footnote_opt(opt, delta);
        }
    }

    fn save_footnote_edit(&mut self) {
        let (id, text) = match &self.overlay {
            Overlay::Footnote(FootnoteState {
                mode: FootnoteMode::Edit { id, text, .. },
            }) => (*id, text.trim().to_string()),
            _ => return,
        };
        if text.is_empty() {
            self.overlay = Overlay::None;
            self.flash("Empty footnote cancelled");
            return;
        }
        self.doc_mut().begin_action();
        if let Some(fid) = id {
            self.doc_mut().update_footnote(fid, text);
            self.flash("Footnote updated");
        } else {
            self.doc_mut().insert_footnote(text);
            self.flash("Footnote inserted");
        }
        self.after_edit();
        self.overlay = Overlay::None;
    }

    fn adjust_footnote_opt(&mut self, opt: usize, delta: i32) {
        self.doc_mut().begin_action();
        let fo = &mut self.doc_mut().footnote_opts;
        match opt {
            0 => fo.start_num = (fo.start_num as i32 + delta).clamp(1, 9999) as u32,
            1 => {
                let all = PageNumStyle::ALL;
                let idx = all.iter().position(|&s| s == fo.style).unwrap_or(0) as i32;
                fo.style = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
            }
            2 => fo.restart_each_page = !fo.restart_each_page,
            3 => {
                let all = FootnoteRule::ALL;
                let idx = all.iter().position(|&r| r == fo.rule).unwrap_or(0) as i32;
                fo.rule = all[(idx + delta).rem_euclid(all.len() as i32) as usize];
            }
            _ => {}
        }
        self.doc_mut().dirty = true;
    }

    fn handle_styles(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut apply_name: Option<String> = None;
        let mut clear = false;
        let mut delete_name: Option<String> = None;
        let mut start_edit: Option<Option<String>> = None;
        let mut save_edit = false;
        let mut back_to_list = false;

        let style_names: Vec<String> = self.doc().styles.iter().map(|s| s.name.clone()).collect();
        if let Overlay::Styles(st) = &mut self.overlay {
            for ev in events {
                match &mut st.mode {
                    StylesMode::List { sel } => match ev {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                        egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                            *sel = sel.saturating_sub(1);
                        }
                        egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } => {
                            if !style_names.is_empty() {
                                *sel = (*sel + 1).min(style_names.len() - 1);
                            }
                        }
                        egui::Event::Key { key: Key::Enter, pressed: true, .. } => {
                            if let Some(name) = style_names.get(*sel) {
                                apply_name = Some(name.clone());
                            }
                        }
                        egui::Event::Key { key: Key::C, pressed: true, .. } => clear = true,
                        egui::Event::Key { key: Key::N, pressed: true, .. } => start_edit = Some(None),
                        egui::Event::Key { key: Key::E, pressed: true, .. } => {
                            if let Some(name) = style_names.get(*sel) {
                                start_edit = Some(Some(name.clone()));
                            }
                        }
                        egui::Event::Key { key: Key::D | Key::Delete, pressed: true, .. } => {
                            if let Some(name) = style_names.get(*sel) {
                                delete_name = Some(name.clone());
                            }
                        }
                        _ => {}
                    },
                    StylesMode::Edit { draft, sel, .. } => match ev {
                        egui::Event::Key { key: Key::Escape, pressed: true, .. } => {
                            back_to_list = true;
                        }
                        egui::Event::Key { key: Key::Enter, pressed: true, .. } => {
                            save_edit = true;
                        }
                        egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } => {
                            *sel = sel.saturating_sub(1);
                        }
                        egui::Event::Key { key: Key::ArrowDown | Key::Tab, pressed: true, .. } => {
                            *sel = (*sel + 1).min(14);
                        }
                        egui::Event::Key { key: Key::ArrowLeft, pressed: true, .. } if *sel > 0 => {
                            adjust_style_draft(draft, *sel, -1);
                        }
                        egui::Event::Key { key: Key::ArrowRight, pressed: true, .. } if *sel > 0 => {
                            adjust_style_draft(draft, *sel, 1);
                        }
                        egui::Event::Key { key: Key::Space, pressed: true, .. } if *sel > 0 => {
                            adjust_style_draft(draft, *sel, 1);
                        }
                        egui::Event::Key { key: Key::Backspace, pressed: true, .. } if *sel == 0 => {
                            draft.name.pop();
                        }
                        egui::Event::Text(t) if *sel == 0 => {
                            for c in t.chars() {
                                if !c.is_control() && draft.name.chars().count() < 32 {
                                    draft.name.push(c);
                                }
                            }
                        }
                        _ => {}
                    },
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if let Some(name) = apply_name {
            self.doc_mut().begin_action();
            self.doc_mut().apply_style(&name);
            self.sync_typing();
            self.overlay = Overlay::None;
            self.flash(format!("Style: {}", name));
        } else if clear {
            self.doc_mut().begin_action();
            self.doc_mut().clear_style();
            self.sync_typing();
            self.overlay = Overlay::None;
            self.flash("Style cleared");
        } else if let Some(name) = delete_name {
            self.doc_mut().begin_action();
            self.doc_mut().delete_style(&name);
            let max = self.doc().styles.len().saturating_sub(1);
            if let Overlay::Styles(StylesState {
                mode: StylesMode::List { sel },
            }) = &mut self.overlay
            {
                *sel = (*sel).min(max);
            }
            self.flash(format!("Deleted style '{}'", name));
        } else if let Some(target) = start_edit {
            let (orig_name, draft) = match target {
                Some(name) => {
                    let existing = self.doc().find_style(&name).cloned();
                    (Some(name.clone()), existing.unwrap_or_else(|| blank_doc_style(&name)))
                }
                None => (None, blank_doc_style("Custom Style")),
            };
            self.overlay = Overlay::Styles(StylesState {
                mode: StylesMode::Edit {
                    orig_name,
                    draft,
                    sel: 0,
                },
            });
        } else if save_edit {
            self.save_style_edit();
        } else if back_to_list {
            self.overlay = Overlay::Styles(StylesState {
                mode: StylesMode::List { sel: 0 },
            });
        }
    }

    fn save_style_edit(&mut self) {
        let (orig_name, mut draft) = match &self.overlay {
            Overlay::Styles(StylesState {
                mode: StylesMode::Edit { orig_name, draft, .. },
            }) => (orig_name.clone(), draft.clone()),
            _ => return,
        };
        draft.name = draft.name.trim().to_string();
        if draft.name.is_empty() {
            self.flash("Style name cannot be empty");
            return;
        }
        let name = draft.name.clone();
        self.doc_mut().begin_action();
        self.doc_mut().upsert_style(orig_name.as_deref(), draft);
        let idx = self.doc().styles.iter().position(|s| s.name == name).unwrap_or(0);
        self.overlay = Overlay::Styles(StylesState {
            mode: StylesMode::List { sel: idx },
        });
        self.flash(format!("Saved style '{}'", name));
    }

    fn handle_page_setup(&mut self, events: &[egui::Event]) {
        let mut delta = 0i32;
        let mut close = false;
        if let Overlay::PageSetup(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape | Key::Enter,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 1).min(5),
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } => delta = 1,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if delta != 0 {
            self.adjust_page_setup(delta);
        }
    }

    fn handle_table_create(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut confirm = false;
        let mut delta = 0i32;
        if let Overlay::TableCreate(st) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => confirm = true,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => st.sel = st.sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::ArrowDown | Key::Tab,
                        pressed: true,
                        ..
                    } => st.sel = (st.sel + 1).min(3),
                    egui::Event::Key {
                        key: Key::ArrowLeft | Key::Minus,
                        pressed: true,
                        ..
                    } => delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight | Key::Equals | Key::Plus | Key::Space,
                        pressed: true,
                        ..
                    } => delta = 1,
                    _ => {}
                }
            }
            if delta != 0 {
                let sel = st.sel;
                adjust_table_create(st, sel, delta);
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if confirm {
            self.confirm_table_create();
        }
    }

    fn confirm_table_create(&mut self) {
        let Overlay::TableCreate(st) = self.overlay else {
            return;
        };
        self.overlay = Overlay::None;
        self.doc_mut().begin_action();
        if self.doc_mut().insert_table(st.cols, st.rows, st.borders, st.header_rule) {
            self.sel_anchor = None;
            self.sync_typing();
            self.after_edit();
            self.flash(format!("Created {}x{} table", st.rows, st.cols));
        } else {
            self.flash("Already inside a table");
        }
    }

    fn handle_table_edit(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut activate = false;
        let mut delta = 0i32;
        if let Overlay::TableEdit(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 1).min(10),
                    egui::Event::Key {
                        key: Key::ArrowLeft | Key::Minus,
                        pressed: true,
                        ..
                    } => delta = -1,
                    egui::Event::Key {
                        key: Key::ArrowRight | Key::Equals | Key::Plus,
                        pressed: true,
                        ..
                    } => delta = 1,
                    egui::Event::Key {
                        key: Key::Enter | Key::Space,
                        pressed: true,
                        ..
                    } => activate = true,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if let Overlay::TableEdit(sel) = self.overlay {
            if delta != 0 {
                self.exec_table_edit(sel, delta);
            } else if activate {
                self.exec_table_edit(sel, 0);
            }
        }
    }

    fn exec_table_edit(&mut self, sel: usize, delta: i32) {
        match sel {
            0 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_insert_row(false);
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Row inserted above" } else { "Row limit reached" });
                }
            }
            1 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_insert_row(true);
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Row inserted below" } else { "Row limit reached" });
                }
            }
            2 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_delete_row();
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Row deleted" } else { "Cannot delete the last row" });
                }
            }
            3 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_insert_col(false);
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Column inserted left" } else { "Column limit reached" });
                }
            }
            4 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_insert_col(true);
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Column inserted right" } else { "Column limit reached" });
                }
            }
            5 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    let ok = self.doc_mut().table_delete_col();
                    self.overlay = Overlay::None;
                    self.flash(if ok { "Column deleted" } else { "Cannot delete the last column" });
                }
            }
            6 => {
                let step = if delta == 0 { 1 } else { delta };
                self.doc_mut().begin_action();
                self.doc_mut().table_adjust_col_width(step);
            }
            7 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    self.doc_mut().table_equalize_cols();
                    self.overlay = Overlay::None;
                    self.flash("Columns equalized");
                }
            }
            8 => {
                let step = if delta == 0 { 1 } else { delta };
                let cur = {
                    let d = self.doc();
                    d.current_table()
                        .map(|t| t.rows[d.cursor.row][d.cursor.col].align)
                        .unwrap_or(Align::Left)
                };
                let order = [Align::Left, Align::Center, Align::Right, Align::Full];
                let idx = order.iter().position(|&a| a == cur).unwrap_or(0) as i32;
                let next = order[(idx + step).rem_euclid(order.len() as i32) as usize];
                self.doc_mut().begin_action();
                self.doc_mut().set_align(next);
            }
            9 => {
                let step = if delta == 0 { 1 } else { delta };
                let (b, h) = self
                    .doc()
                    .current_table()
                    .map(|t| (t.borders, t.header_rule))
                    .unwrap_or((true, true));
                let cur = match (b, h) {
                    (true, true) => 0i32,
                    (true, false) => 1,
                    _ => 2,
                };
                let next = (cur + step).rem_euclid(3);
                let (nb, nh) = match next {
                    0 => (true, true),
                    1 => (true, false),
                    _ => (false, false),
                };
                self.doc_mut().begin_action();
                self.doc_mut().table_set_borders(nb, nh);
            }
            10 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    self.doc_mut().table_delete();
                    self.overlay = Overlay::None;
                    self.flash("Table deleted");
                }
            }
            _ => {}
        }
    }

    fn adjust_page_setup(&mut self, delta: i32) {
        let Overlay::PageSetup(sel) = &self.overlay else {
            return;
        };
        let sel = *sel;
        let doc = self.doc_mut();
        match sel {
            0 => {
                let all = crate::model::PaperSize::ALL;
                let cur = all
                    .iter()
                    .position(|&p| p == doc.paper_size)
                    .unwrap_or(0) as i32;
                let next = (cur + delta).rem_euclid(all.len() as i32) as usize;
                doc.paper_size = all[next];
            }
            1 => doc.landscape = !doc.landscape,
            2 => doc.margins.top = (doc.margins.top + delta as f32 * 0.25).clamp(0.25, 2.5),
            3 => doc.margins.bottom = (doc.margins.bottom + delta as f32 * 0.25).clamp(0.25, 2.5),
            4 => doc.margins.left = (doc.margins.left + delta as f32 * 0.25).clamp(0.25, 2.5),
            5 => doc.margins.right = (doc.margins.right + delta as f32 * 0.25).clamp(0.25, 2.5),
            _ => {}
        }
        doc.dirty = true;
    }

    fn handle_setup(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut delta = 0;
        let mut close = false;
        let mut folder = false;
        let mut vdelta = 0;
        if let Overlay::Setup(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 1) % 6,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 5) % 6,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => match *sel {
                        0 | 2 | 3 | 4 => delta = -1,
                        1 => vdelta = -1,
                        _ => {}
                    },
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } => match *sel {
                        0 | 2 | 3 | 4 => delta = 1,
                        1 => vdelta = 1,
                        _ => {}
                    },
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => match *sel {
                        5 => folder = true,
                        1 => vdelta = 1,
                        _ => delta = 1,
                    },
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if delta != 0 {
            if let Overlay::Setup(sel) = &self.overlay {
                match *sel {
                    0 => {
                        self.theme_idx = ((self.theme_idx as i32 + delta)
                            .rem_euclid(PALETTES.len() as i32)) as usize;
                    }
                    2 => self.show_legend = !self.show_legend,
                    3 => self.show_splash = !self.show_splash,
                    4 => self.auto_fractions = !self.auto_fractions,
                    _ => {}
                }
            }
            self.save_settings();
        }
        if vdelta != 0 {
            self.change_font_size(vdelta as f32);
        }
        if folder {
            let text = self.doc_dir.display().to_string();
            self.prompt(PromptKind::DocFolder, "Document folder:", &text);
            self.pending_quit = false;
        }
        let _ = ctx;
    }

    fn handle_fonts(&mut self, events: &[egui::Event]) {
        let mut apply = false;
        let mut close = false;
        if let Overlay::Fonts(f) = &mut self.overlay {
            let mut query_changed = false;
            for ev in events {
                match ev {
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => apply = true,
                    egui::Event::Key {
                        key: Key::ArrowDown,
                        pressed: true,
                        ..
                    } => {
                        let list = filtered_fonts(&f.query);
                        if let Some(pos) = list.iter().position(|&i| i == f.sel) {
                            if pos + 1 < list.len() {
                                f.sel = list[pos + 1];
                            }
                        } else if let Some(&first) = list.first() {
                            f.sel = first;
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => {
                        let list = filtered_fonts(&f.query);
                        if let Some(pos) = list.iter().position(|&i| i == f.sel) {
                            if pos > 0 {
                                f.sel = list[pos - 1];
                            }
                        } else if let Some(&first) = list.first() {
                            f.sel = first;
                        }
                    }
                    egui::Event::Key {
                        key: Key::PageDown,
                        pressed: true,
                        ..
                    } => {
                        let list = filtered_fonts(&f.query);
                        let pos = list.iter().position(|&i| i == f.sel).unwrap_or(0);
                        if !list.is_empty() {
                            f.sel = list[(pos + FONT_VISIBLE).min(list.len() - 1)];
                        }
                    }
                    egui::Event::Key {
                        key: Key::PageUp,
                        pressed: true,
                        ..
                    } => {
                        let list = filtered_fonts(&f.query);
                        let pos = list.iter().position(|&i| i == f.sel).unwrap_or(0);
                        if !list.is_empty() {
                            f.sel = list[pos.saturating_sub(FONT_VISIBLE)];
                        }
                    }
                    egui::Event::Key {
                        key: Key::Home,
                        pressed: true,
                        ..
                    } => {
                        if let Some(&first) = filtered_fonts(&f.query).first() {
                            f.sel = first;
                        }
                    }
                    egui::Event::Key {
                        key: Key::End,
                        pressed: true,
                        ..
                    } => {
                        if let Some(&last) = filtered_fonts(&f.query).last() {
                            f.sel = last;
                        }
                    }
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        if f.query.pop().is_some() {
                            query_changed = true;
                        }
                    }
                    egui::Event::Text(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                f.query.push(c);
                                query_changed = true;
                            }
                        }
                    }
                    egui::Event::Paste(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                f.query.push(c);
                                query_changed = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let list = filtered_fonts(&f.query);
            if query_changed {
                f.scroll = 0;
                if let Some(&first) = list.first() {
                    f.sel = first;
                }
            }
            if list.is_empty() {
                f.scroll = 0;
            } else {
                if !list.contains(&f.sel) {
                    f.sel = list[0];
                }
                let pos = list.iter().position(|&i| i == f.sel).unwrap_or(0);
                if pos < f.scroll {
                    f.scroll = pos;
                }
                if pos >= f.scroll + FONT_VISIBLE {
                    f.scroll = pos + 1 - FONT_VISIBLE;
                }
                f.scroll = f.scroll.min(list.len().saturating_sub(FONT_VISIBLE));
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if apply {
            let has_match = match &self.overlay {
                Overlay::Fonts(f) => !filtered_fonts(&f.query).is_empty(),
                _ => false,
            };
            if has_match {
                self.apply_font(true);
            }
        }
    }

    fn handle_replace(&mut self, events: &[egui::Event]) {
        let mut close = false;
        let mut one = false;
        let mut all = false;
        if let Overlay::Replace(r) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Text(t) => {
                        for c in t.chars() {
                            if !c.is_control() {
                                if r.field == 0 {
                                    r.find.push(c);
                                } else {
                                    r.replace.push(c);
                                }
                            }
                        }
                    }
                    egui::Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        ..
                    } => r.field = 1 - r.field,
                    egui::Event::Key {
                        key: Key::Backspace,
                        pressed: true,
                        ..
                    } => {
                        if r.field == 0 {
                            r.find.pop();
                        } else {
                            r.replace.pop();
                        }
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        modifiers,
                        ..
                    } => {
                        if modifiers.ctrl || modifiers.command {
                            all = true;
                        } else {
                            one = true;
                        }
                    }
                    egui::Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => close = true,
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if all {
            self.replace_all();
        } else if one {
            self.replace_next();
        }
    }

    fn handle_confirm(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut choice: Option<u8> = None;
        for ev in events {
            if let egui::Event::Key {
                key: Key::Escape,
                pressed: true,
                ..
            } = ev
            {
                choice = Some(2);
            }
            if let egui::Event::Text(t) = ev {
                match t.to_lowercase().as_str() {
                    "y" => choice = Some(0),
                    "n" => choice = Some(1),
                    "c" => choice = Some(2),
                    _ => {}
                }
            }
        }
        match choice {
            Some(0) => {
                let idx = match &self.overlay {
                    Overlay::ConfirmExit(i) => *i,
                    _ => return,
                };
                self.overlay = Overlay::None;
                if let Some(path) = self.docs[idx].path.clone() {
                    if let Err(e) = self.docs[idx].save_to(&path) {
                        self.flash(format!("Could not save: {}", e));
                        return;
                    }
                    self.request_exit(ctx);
                } else {
                    self.active = idx;
                    self.pending_quit = true;
                    self.prompt_save_as();
                }
            }
            Some(1) => {
                let idx = match &self.overlay {
                    Overlay::ConfirmExit(i) => *i,
                    _ => return,
                };
                self.docs[idx].dirty = false;
                self.overlay = Overlay::None;
                self.request_exit(ctx);
            }
            Some(2) => {
                self.overlay = Overlay::None;
                self.pending_quit = false;
            }
            _ => {}
        }
    }

    // ----- mouse -------------------------------------------------------

    fn apply_acts(&mut self, acts: Vec<Act>, ctx: &egui::Context) {
        let changed = !acts.is_empty();
        for act in acts {
            match act {
                Act::Cmd(cmd) => self.exec(cmd, ctx),
                Act::Menu(m) => {
                    self.menu = m;
                    self.menu_sub = None;
                    self.menu_sub_sel = 0;
                    if let Some(i) = m {
                        self.menu_sel = first_item(&self.menus[i]).unwrap_or(0);
                    }
                }
                Act::MenuSel(i) => self.menu_sel = i,
                Act::MenuSub(i) => {
                    self.menu_sub = i;
                    self.menu_sub_sel = 0;
                    if let (Some(mi), Some(si)) = (self.menu, i) {
                        if let Some(Row::Submenu(sm)) = self.menus[mi].rows.get(si) {
                            self.menu_sub_sel = first_in_rows(&sm.rows).unwrap_or(0);
                        }
                    }
                }
                Act::MenuSubSel(i) => self.menu_sub_sel = i,
                Act::Pointer(pos, drag) => {
                    self.goal_col = None;
                    if drag {
                        let anchor = self.sel_anchor.unwrap_or(pos);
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
                    self.sync_typing();
                }
                Act::DragStart(pos) => {
                    self.sel_anchor = Some(pos);
                    let d = self.doc_mut();
                    d.cursor = pos;
                    d.block = None;
                    self.sync_typing();
                }
                Act::CodeClick(idx) => {
                    self.apply_code_click(idx);
                }
                Act::CodeDoubleClick(idx) => {
                    self.apply_code_double_click(idx, ctx);
                }
                Act::FixAt(pos) => {
                    self.doc_mut().cursor = pos;
                    self.sync_typing();
                    self.open_fix_at(pos);
                }
                Act::Scroll(steps) => {
                    let max = self.lines.len().saturating_sub(1);
                    let d = self.doc_mut();
                    let s = if steps > 0 {
                        d.scroll.saturating_sub(steps as usize)
                    } else {
                        (d.scroll + (-steps) as usize).min(max)
                    };
                    d.scroll = s;
                }
                Act::FileSelect(i) => {
                    if let Overlay::Files(f) = &mut self.overlay {
                        f.sel = i;
                        f.name.clear();
                    }
                }
                Act::FileActivate => self.file_activate(),
                Act::FileParent => {
                    if let Overlay::Files(f) = &mut self.overlay {
                        if let Some(p) = f.dir.parent() {
                            f.dir = p.to_path_buf();
                            f.sel = 0;
                            f.scroll = 0;
                            f.message.clear();
                            refresh_entries(f);
                        }
                    }
                }
                Act::FileRefresh => {
                    if let Overlay::Files(f) = &mut self.overlay {
                        refresh_entries(f);
                    }
                }
                Act::OverlayClose => self.overlay = Overlay::None,
                Act::PrintClose => self.close_print(),
                Act::PrintSelect(i) => {
                    if let Overlay::Print(st) = &mut self.overlay {
                        let next = i.min(st.printers.len());
                        if st.sel != next {
                            st.duplex_idx = 0;
                            st.source_idx = 0;
                        }
                        st.sel = next;
                        st.focus = PrintFocus::List;
                    }
                }
                Act::PrintFocus(focus) => {
                    if let Overlay::Print(st) = &mut self.overlay {
                        st.focus = focus;
                    }
                }
                Act::PrintDuplex(delta) => {
                    if let Overlay::Print(st) = &mut self.overlay {
                        st.focus = PrintFocus::Duplex;
                        if let Some(pr) = st.printers.get(st.sel) {
                            let count = pr.capabilities.duplex_choices.len() + 1;
                            if count > 1 {
                                st.duplex_idx = (st.duplex_idx as i32 + delta)
                                    .rem_euclid(count as i32) as usize;
                            }
                        }
                    }
                }
                Act::PrintSource(delta) => {
                    if let Overlay::Print(st) = &mut self.overlay {
                        st.focus = PrintFocus::Source;
                        if let Some(pr) = st.printers.get(st.sel) {
                            let count = pr.capabilities.source_choices.len() + 1;
                            if count > 1 {
                                st.source_idx = (st.source_idx as i32 + delta)
                                    .rem_euclid(count as i32) as usize;
                            }
                        }
                    }
                }
                Act::PrintCopies(delta) => {
                    if let Overlay::Print(st) = &mut self.overlay {
                        let current = st.copies.trim().parse::<i32>().unwrap_or(1);
                        st.copies = (current + delta).clamp(1, 99).to_string();
                    }
                }
                Act::PrintNow => self.print_now(ctx),
                Act::PrintFromPreview(page) => self.open_print(ctx, Some(page)),
                Act::FontSelect(i) => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        f.sel = i.min(theme::URW_FACES.len() - 1);
                        let list = filtered_fonts(&f.query);
                        if let Some(pos) = list.iter().position(|&x| x == f.sel) {
                            if pos < f.scroll || pos >= f.scroll + FONT_VISIBLE {
                                f.scroll = pos
                                    .saturating_sub(FONT_VISIBLE / 2)
                                    .min(list.len().saturating_sub(FONT_VISIBLE));
                            }
                        }
                    }
                    // Clicking a face is the whole gesture: use it now and
                    // leave the chooser open for an optional point size.
                    self.apply_font(false);
                }
                Act::FontApply => self.apply_font(true),
                Act::FontScroll(delta) => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        let max = filtered_fonts(&f.query)
                            .len()
                            .saturating_sub(FONT_VISIBLE);
                        f.scroll = (f.scroll as i32 + delta).clamp(0, max as i32) as usize;
                    }
                }
                Act::FontSize(size) => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        f.size = size.clamp(4, 96);
                    }
                    self.apply_font(false);
                }
                Act::FontClear => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        f.query.clear();
                        f.scroll = 0;
                        let list = filtered_fonts("");
                        if !list.contains(&f.sel) {
                            if let Some(&first) = list.first() {
                                f.sel = first;
                            }
                        }
                    }
                }
                Act::HelpPage(delta) => {
                    if let Overlay::Help(page) = &self.overlay {
                        let n = HELP.len() as i32;
                        let p = (*page as i32 + delta).clamp(0, n - 1) as usize;
                        self.overlay = Overlay::Help(p);
                    }
                }
                Act::PreviewPage(delta) => {
                    if let Overlay::Preview(page) = &self.overlay {
                        let n = self.preview.as_ref().map(|p| p.pages.len()).unwrap_or(1) as i32;
                        let p = (*page as i32 + delta).clamp(0, n - 1) as usize;
                        self.overlay = Overlay::Preview(p);
                        self.preview_scroll = 0.0;
                    }
                }
                Act::PreviewZoom(mode) => {
                    self.preview_zoom = mode.min(2);
                    self.preview_scroll = 0.0;
                    self.preview_scroll_max = 0.0;
                }
                Act::PageSetupAdjust(row, delta) => {
                    if let Overlay::PageSetup(sel) = &mut self.overlay {
                        *sel = row.min(5);
                    }
                    self.adjust_page_setup(delta);
                }
                Act::TableCreateAdjust(row, delta) => {
                    if let Overlay::TableCreate(st) = &mut self.overlay {
                        st.sel = row.min(3);
                        adjust_table_create(st, row, delta);
                    }
                }
                Act::TableCreateConfirm => self.confirm_table_create(),
                Act::TableEditAct(row, delta) => {
                    if let Overlay::TableEdit(sel) = &mut self.overlay {
                        *sel = row.min(10);
                    }
                    self.exec_table_edit(row, delta);
                }
                Act::HfAdjust(row, delta) => {
                    if let Overlay::HeaderFooter(st) = &mut self.overlay {
                        st.sel = row.min(5);
                    }
                    if row != 3 {
                        self.adjust_header_footer(row, delta);
                    }
                }
                Act::PgNumAdjust(row, delta) => {
                    if let Overlay::PageNumber(st) = &mut self.overlay {
                        st.sel = row.min(4);
                    }
                    if row != 4 {
                        self.adjust_page_number(row, delta);
                    }
                }
                Act::TabSetSelect(idx) => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        if idx < st.stops.len() {
                            st.sel = idx;
                        }
                    }
                }
                Act::TabSetKind => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        tab_cycle_kind(st);
                    }
                }
                Act::TabSetLeader => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        tab_cycle_leader(st);
                    }
                }
                Act::TabSetAdd => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        tab_add_stop(st);
                    }
                }
                Act::TabSetDelete => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        tab_delete_stop(st);
                    }
                }
                Act::TabSetReset => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        st.stops = model::default_tab_stops();
                        st.sel = 0;
                        st.scroll = 0;
                    }
                }
                Act::TabSetClear => {
                    if let Overlay::TabSet(st) = &mut self.overlay {
                        st.stops.clear();
                        st.sel = 0;
                        st.scroll = 0;
                    }
                }
                Act::TabSetApply => {
                    let stops = match &self.overlay {
                        Overlay::TabSet(st) => st.stops.clone(),
                        _ => Vec::new(),
                    };
                    self.doc_mut().begin_action();
                    self.doc_mut().tab_stops = stops;
                    self.doc_mut().dirty = true;
                    self.overlay = Overlay::None;
                    self.flash("Tab stops updated");
                }
                Act::FnSelect(row) => {
                    if let Overlay::Footnote(FootnoteState {
                        mode: FootnoteMode::List { sel },
                    }) = &mut self.overlay
                    {
                        *sel = row;
                    }
                }
                Act::FnOptAdjust(opt, delta) => {
                    let base = self.doc().footnote_order().len();
                    if let Overlay::Footnote(FootnoteState {
                        mode: FootnoteMode::List { sel },
                    }) = &mut self.overlay
                    {
                        *sel = base + opt;
                    }
                    self.adjust_footnote_opt(opt, delta);
                }
                Act::FnOpenEdit(id) => self.open_footnote_edit(id),
                Act::FnSave => self.save_footnote_edit(),
                Act::FnDelete(fid) => {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_footnote(fid);
                    self.after_edit();
                    self.flash("Footnote deleted");
                    if matches!(&self.overlay, Overlay::Footnote(st) if matches!(st.mode, FootnoteMode::Edit { .. })) {
                        self.overlay = Overlay::None;
                    }
                }
                Act::FnGoTo(fid) => {
                    if let Some((_, pos)) = self.doc().footnote_order().into_iter().find(|(id, _)| *id == fid) {
                        self.set_cursor(pos, false);
                        self.overlay = Overlay::None;
                    }
                }
                Act::StyleSelect(idx) => {
                    if let Overlay::Styles(StylesState {
                        mode: StylesMode::List { sel },
                    }) = &mut self.overlay
                    {
                        *sel = idx;
                    }
                }
                Act::StyleApply(name) => {
                    self.doc_mut().begin_action();
                    self.doc_mut().apply_style(&name);
                    self.sync_typing();
                    self.overlay = Overlay::None;
                    self.flash(format!("Style: {}", name));
                }
                Act::StyleClear => {
                    self.doc_mut().begin_action();
                    self.doc_mut().clear_style();
                    self.sync_typing();
                    self.overlay = Overlay::None;
                    self.flash("Style cleared");
                }
                Act::StyleNew => {
                    self.overlay = Overlay::Styles(StylesState {
                        mode: StylesMode::Edit {
                            orig_name: None,
                            draft: blank_doc_style("Custom Style"),
                            sel: 0,
                        },
                    });
                }
                Act::StyleEdit(name) => {
                    let existing = self.doc().find_style(&name).cloned();
                    self.overlay = Overlay::Styles(StylesState {
                        mode: StylesMode::Edit {
                            orig_name: Some(name.clone()),
                            draft: existing.unwrap_or_else(|| blank_doc_style(&name)),
                            sel: 0,
                        },
                    });
                }
                Act::StyleDelete(name) => {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_style(&name);
                    let max = self.doc().styles.len().saturating_sub(1);
                    if let Overlay::Styles(StylesState {
                        mode: StylesMode::List { sel },
                    }) = &mut self.overlay
                    {
                        *sel = (*sel).min(max);
                    }
                    self.flash(format!("Deleted style '{}'", name));
                }
                Act::StyleEditAdjust(row, delta) => {
                    if let Overlay::Styles(StylesState {
                        mode: StylesMode::Edit { draft, sel, .. },
                    }) = &mut self.overlay
                    {
                        *sel = row.min(11);
                        if row > 0 {
                            adjust_style_draft(draft, row, delta);
                        }
                    }
                }
                Act::StyleEditSave => self.save_style_edit(),
                Act::StyleBackToList => {
                    self.overlay = Overlay::Styles(StylesState {
                        mode: StylesMode::List { sel: 0 },
                    });
                }
                Act::SetupAdjust(row, delta) => {
                    if let Overlay::Setup(sel) = &mut self.overlay {
                        *sel = row;
                    }
                    match row {
                        0 => {
                            self.theme_idx = ((self.theme_idx as i32 + delta)
                                .rem_euclid(PALETTES.len() as i32))
                                as usize;
                        }
                        1 => self.change_font_size(delta as f32),
                        2 => self.show_legend = !self.show_legend,
                        3 => self.show_splash = !self.show_splash,
                        4 => self.auto_fractions = !self.auto_fractions,
                        _ => {}
                    }
                    self.save_settings();
                }
                Act::SetupFolder => {
                    let text = self.doc_dir.display().to_string();
                    self.prompt(PromptKind::DocFolder, "Document folder:", &text);
                }
                Act::OpenSplash => {
                    self.overlay = Overlay::Splash;
                }
                Act::SpellSelect(i) => {
                    if let Overlay::Spell(st) = &mut self.overlay {
                        st.sel = i;
                    }
                }
                Act::SpellChange => self.spell_change(),
                Act::SpellIgnore => self.spell_ignore(),
                Act::SpellAdd => self.spell_add(),
                Act::FixPick(i) => self.fix_change(Some(i)),
                Act::ThSelect(i) => {
                    if let Overlay::Thesaurus(t) = &mut self.overlay {
                        t.sel = i;
                    }
                }
                Act::ThApply => self.thesaurus_apply(),
                Act::ReplaceOne => self.replace_next(),
                Act::ReplaceAll => self.replace_all(),
                Act::ConfirmSave => {
                    let ev = egui::Event::Text("y".into());
                    self.handle_confirm(&[ev], ctx);
                }
                Act::ConfirmDiscard => {
                    let ev = egui::Event::Text("n".into());
                    self.handle_confirm(&[ev], ctx);
                }
                Act::DingbatPick(idx) => {
                    if let Overlay::Dingbat(st) = &mut self.overlay {
                        let codes = theme::zapf_dingbat_codes();
                        pick_dingbat_index(st, &codes, idx);
                    }
                }
                Act::DingbatInsert => {
                    let chosen = match &self.overlay {
                        Overlay::Dingbat(st) => dingbat_ready_char(st),
                        _ => None,
                    };
                    if let Some(ch) = chosen {
                        self.insert_dingbat_char(ch);
                    } else if let Overlay::Dingbat(st) = &mut self.overlay {
                        st.message = "Type a valid Zapf Dingbats code or pick a glyph".to_string();
                    }
                }
                Act::SpecialCharCat(cat) => {
                    if let Overlay::SpecialChar(st) = &mut self.overlay {
                        st.cat = cat.min(SPECIAL_CHAR_CATS.len() - 1);
                        st.sel = 0;
                        let (_, items) = SPECIAL_CHAR_CATS[st.cat];
                        if let Some(&(ch, _)) = items.first() {
                            st.typed = ch.to_string();
                        }
                        st.message.clear();
                    }
                }
                Act::SpecialCharPick(idx) => {
                    if let Overlay::SpecialChar(st) = &mut self.overlay {
                        let (_, items) = SPECIAL_CHAR_CATS[st.cat.min(SPECIAL_CHAR_CATS.len() - 1)];
                        if let Some(&(ch, _)) = items.get(idx) {
                            st.sel = idx;
                            st.typed = ch.to_string();
                            st.message.clear();
                        }
                    }
                }
                Act::SpecialCharInsert => {
                    let chosen = match &self.overlay {
                        Overlay::SpecialChar(st) => special_char_ready(st),
                        _ => None,
                    };
                    if let Some(ch) = chosen {
                        self.insert_special_char(ch);
                    } else if let Overlay::SpecialChar(st) = &mut self.overlay {
                        st.message = "Pick a symbol or type a character / hex code (e.g. 2014)".to_string();
                    }
                }
                Act::ParaFormatAdjust(row, delta) => {
                    self.adjust_para_format(row, delta);
                }
                Act::SectionAdjust(row, delta) => {
                    if let Overlay::SectionLayout(st) = &mut self.overlay {
                        st.sel = row;
                        adjust_section_draft(&mut st.draft, row, delta);
                    }
                }
                Act::SectionApply => {
                    let draft = match &self.overlay {
                        Overlay::SectionLayout(st) => Some(st.draft.clone()),
                        _ => None,
                    };
                    if let Some(sec) = draft {
                        self.doc_mut().begin_action();
                        let p = self.doc().cursor.p;
                        self.doc_mut().paras[p].section = if sec.is_empty() { None } else { Some(sec) };
                        self.doc_mut().dirty = true;
                        self.after_edit();
                        self.overlay = Overlay::None;
                        self.flash("Section layout applied");
                    }
                }
                Act::SectionClear => {
                    self.doc_mut().begin_action();
                    let p = self.doc().cursor.p;
                    self.doc_mut().paras[p].section = None;
                    self.doc_mut().dirty = true;
                    self.after_edit();
                    self.overlay = Overlay::None;
                    self.flash("Section layout cleared");
                }
                Act::PrintColorPick(idx) => {
                    if let Some(&color) = model::PrintColor::ALL.get(idx) {
                        self.apply_print_color(color);
                        self.overlay = Overlay::None;
                    }
                }
                Act::EnSelect(i) => {
                    if let Overlay::Endnote(EndnoteState {
                        mode: EndnoteMode::List { sel, .. },
                    }) = &mut self.overlay
                    {
                        *sel = i;
                    }
                }
                Act::EnOptAdjust(opt, delta) => {
                    self.adjust_endnote_opt(opt, delta);
                }
                Act::EnOpenEdit(id) => self.open_endnote_edit(id),
                Act::EnSave => self.save_endnote(),
                Act::EnDelete(id) => {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_endnote(id);
                    let max_sel = self.doc().endnote_order().len() + 3;
                    if let Overlay::Endnote(EndnoteState {
                        mode: EndnoteMode::List { sel, .. },
                    }) = &mut self.overlay
                    {
                        *sel = (*sel).min(max_sel);
                    }
                    self.flash("Endnote deleted");
                }
                Act::EnGoTo(id) => {
                    if let Some((_, pos)) = self.doc().endnote_order().into_iter().find(|(eid, _)| *eid == id) {
                        self.set_cursor(pos, false);
                        self.overlay = Overlay::None;
                        self.flash("Jumped to endnote");
                    }
                }
                Act::MacroPick(idx) => {
                    if let Overlay::Macros(st) = &mut self.overlay {
                        if idx < st.names.len() {
                            st.sel = idx;
                        }
                    }
                }
                Act::MacroPlay => {
                    let name = match &self.overlay {
                        Overlay::Macros(st) => st.names.get(st.sel).cloned(),
                        _ => None,
                    };
                    if let Some(name) = name {
                        self.play_macro(ctx, &name);
                    }
                }
                Act::MacroRecord => {
                    self.overlay = Overlay::None;
                    self.prompt(PromptKind::MacroName, "Record macro as:", "");
                }
                Act::MacroDelete => {
                    let name = match &self.overlay {
                        Overlay::Macros(st) => st.names.get(st.sel).cloned(),
                        _ => None,
                    };
                    if let Some(name) = name {
                        macros::delete_macro(&self.cfg_dir, &name);
                        if let Overlay::Macros(st) = &mut self.overlay {
                            st.names = macros::list_macros(&self.cfg_dir);
                            st.sel = st.sel.min(st.names.len().saturating_sub(1));
                            st.message = if st.names.is_empty() {
                                String::new()
                            } else {
                                format!("Deleted '{}'", name)
                            };
                        }
                    }
                }
            }
        }
        if changed {
            ctx.request_repaint();
        }
    }

    // ----- drawing -----------------------------------------------------

    fn draw(&mut self, ctx: &egui::Context, screen: Rect, m: &Metrics, geo: &Geo) {
        let mut acts: Vec<Act> = Vec::new();
        let pal = self.pal();
        let splash_tex = if matches!(self.overlay, Overlay::Splash) {
            self.ensure_splash_texture(ctx)
        } else {
            None
        };
        let icon_tex = if matches!(self.overlay, Overlay::About) {
            self.ensure_icon_texture(ctx)
        } else {
            None
        };
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ctx, |ui| {
                let painter = ui.painter().clone();
                self.draw_chrome(ui, &painter, screen);
                painter.rect_filled(geo.screen, 0.0, pal.bg);
                self.draw_bar(ui, &painter, geo, m, &pal, &mut acts);
                let preview_behind_print = matches!(
                    &self.overlay,
                    Overlay::Print(st) if st.origin_preview.is_some()
                );
                if self.mode() != UiMode::Preview && !preview_behind_print {
                    self.draw_text(ui, &painter, geo, m, &pal, &mut acts);
                    let modal = matches!(
                        self.overlay,
                        Overlay::Splash
                            | Overlay::Files(_)
                            | Overlay::Help(_)
                            | Overlay::Print(_)
                            | Overlay::Spell(_)
                            | Overlay::Thesaurus(_)
                            | Overlay::PageSetup(_)
                            | Overlay::Setup(_)
                            | Overlay::Summary
                            | Overlay::About
                            | Overlay::Replace(_)
                            | Overlay::Fonts(_)
                            | Overlay::TableCreate(_)
                            | Overlay::TableEdit(_)
                            | Overlay::HeaderFooter(_)
                            | Overlay::PageNumber(_)
                            | Overlay::TabSet(_)
                            | Overlay::Footnote(_)
                            | Overlay::Styles(_)
                            | Overlay::Columns(_)
                            | Overlay::TableOfContents(_)
                            | Overlay::Macros(_)
                            | Overlay::Dingbat(_)
                            | Overlay::ConfirmExit(_)
                    );
                    if !modal {
                        self.draw_status(&painter, geo, m, &pal);
                        self.draw_legend(&painter, geo, m, &pal);
                    }
                    self.draw_menu_dropdown(ui, &painter, geo, m, &pal, &mut acts);
                    let ui_pal = pal.chrome_palette();
                    match &self.overlay {
                        Overlay::None => {}
                        Overlay::Splash => {
                            draw_splash(ui, &painter, geo, splash_tex, &mut acts)
                        }
                        Overlay::Prompt(p) => draw_prompt(&painter, geo, m, &pal, p, self.time),
                        Overlay::Files(f) => {
                            draw_files(ui, &painter, geo, m, &ui_pal, f, &mut acts)
                        }
                        Overlay::Help(page) => {
                            draw_help(ui, &painter, geo, m, &ui_pal, *page, &mut acts)
                        }
                        Overlay::Print(st) => {
                            draw_print(ui, &painter, geo, m, &ui_pal, st, &mut acts)
                        }
                        Overlay::Spell(st) => draw_spell(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::SpellFix(st) => {
                            let anchor = self.word_anchor(geo, m, &st.miss);
                            draw_spell_fix(
                                ui,
                                &painter,
                                geo,
                                m,
                                &ui_pal,
                                st,
                                anchor,
                                &mut acts,
                            )
                        }
                        Overlay::Thesaurus(t) => draw_thesaurus(
                            ui, &painter, geo, m, &ui_pal, t, &mut acts,
                        ),
                        Overlay::PageSetup(sel) => draw_page_setup(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Setup(sel) => draw_setup(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            self.theme_idx,
                            self.font_size,
                            self.show_legend,
                            self.show_splash,
                            self.auto_fractions,
                            &self.doc_dir,
                            &mut acts,
                        ),
                        Overlay::Summary => {
                            let pages = self.printed_page_count();
                            draw_summary(ui, &painter, geo, m, &ui_pal, self.doc(), pages, &mut acts)
                        }
                        Overlay::About => {
                            draw_about(ui, &painter, geo, m, &ui_pal, icon_tex, &mut acts)
                        }
                        Overlay::Replace(r) => {
                            draw_replace(ui, &painter, geo, m, &ui_pal, r, &mut acts)
                        }
                        Overlay::Fonts(f) => draw_fonts(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            f,
                            self.doc().base_font,
                            &mut acts,
                        ),
                        Overlay::TableCreate(st) => {
                            draw_table_create(ui, &painter, geo, m, &ui_pal, st, &mut acts)
                        }
                        Overlay::TableEdit(sel) => draw_table_edit(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::HeaderFooter(st) => draw_header_footer(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::PageNumber(st) => draw_page_number(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::TabSet(st) => draw_tab_set(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            &mut acts,
                        ),
                        Overlay::Footnote(st) => draw_footnote(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Styles(st) => draw_styles(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Columns(sel) => draw_columns(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::TableOfContents(st) => draw_toc(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Macros(st) => draw_macros(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.recording_macro.as_ref(),
                            &mut acts,
                        ),
                        Overlay::Dingbat(st) => draw_dingbat(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            &mut acts,
                        ),
                        Overlay::SpecialChar(st) => draw_special_char(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            &mut acts,
                        ),
                        Overlay::ParaFormat(sel) => draw_para_format(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::SectionLayout(st) => draw_section_layout(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            &mut acts,
                        ),
                        Overlay::PrintColor(sel) => draw_print_color(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            &mut acts,
                        ),
                        Overlay::Endnote(st) => draw_endnote(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::ConfirmExit(_) => {
                            draw_confirm(ui, &painter, geo, m, &ui_pal, self.doc(), &mut acts)
                        }
                        Overlay::Preview(_) => {}
                    }
                } else {
                    self.draw_preview(ui, &painter, geo, m, &pal, &mut acts);
                    if let Overlay::Print(st) = &self.overlay {
                        let ui_pal = pal.chrome_palette();
                        draw_print(ui, &painter, geo, m, &ui_pal, st, &mut acts);
                    }
                }
            });
        self.apply_acts(acts, ctx);
    }

    fn draw_chrome(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        screen: Rect,
    ) {
        // The original terminal window is labelled with its binary name.
        chrome::draw(painter, screen, "DocPerfect");
        if self.screenshot.is_some() {
            return;
        }
        let ctx = ui.ctx().clone();
        let menu_btn = chrome::menu_button_rect(screen);
        let max_btn = chrome::max_button_rect(screen);

        let mr = ui.interact(menu_btn, Id::new("wp-window-menu"), Sense::click());
        if mr.clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }
        if mr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }

        let xr = ui.interact(max_btn, Id::new("wp-maximise"), Sense::click());
        if xr.clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        if xr.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        }

        let title = chrome::title_rect(screen);
        let tr = ui.interact(title, Id::new("wp-titlebar"), Sense::click_and_drag());
        if tr.drag_started() {
            if let Some(p) = tr.interact_pointer_pos() {
                if !menu_btn.contains(p) && !max_btn.contains(p) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
        }
        if tr.double_clicked() {
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }

        // Invisible grips on the frame edge let a borderless window resize.
        for (i, (rect, dir)) in chrome::resize_rects(screen).into_iter().enumerate() {
            let rr = ui.interact(rect, Id::new(("wp-resize", i)), Sense::drag());
            if rr.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
            }
            if rr.hovered() {
                let icon = match dir {
                    egui::ResizeDirection::North | egui::ResizeDirection::South => {
                        egui::CursorIcon::ResizeVertical
                    }
                    egui::ResizeDirection::East | egui::ResizeDirection::West => {
                        egui::CursorIcon::ResizeHorizontal
                    }
                    egui::ResizeDirection::NorthWest | egui::ResizeDirection::SouthEast => {
                        egui::CursorIcon::ResizeNwSe
                    }
                    _ => egui::CursorIcon::ResizeNeSw,
                };
                ui.ctx().set_cursor_icon(icon);
            }
        }
    }

    /// Padding shared by each menu name on the bar. Comfortably wide on
    /// standard windows and tightened on narrow ones so all nine menus stay
    /// inside the window without overflowing.
    fn menu_gap(&self, geo: &Geo, m: &Metrics) -> f32 {
        let total: f32 = self
            .menus
            .iter()
            .map(|menu| menu.title.chars().count() as f32 * m.char_w)
            .sum();
        let slots = self.menus.len().max(1) as f32;
        let available = (geo.screen.width() - 8.0).max(total);
        ((available - total) / slots).clamp(6.0, m.char_w * 2.0)
    }

    fn menu_bar_rects(&self, geo: &Geo, m: &Metrics) -> Vec<Rect> {
        let bar_top = geo.screen.top() + 1.0;
        let bar_bottom = geo.screen.top() + geo.bar_h - 1.0;
        let gap = self.menu_gap(geo, m);
        let mut x = geo.screen.left() + 4.0;
        let mut rects = Vec::with_capacity(self.menus.len());
        for menu in &self.menus {
            let w = menu.title.chars().count() as f32 * m.char_w + gap;
            rects.push(Rect::from_min_max(
                Pos2::new(x, bar_top),
                Pos2::new(x + w, bar_bottom),
            ));
            x += w;
        }
        rects
    }

    fn draw_bar(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        geo: &Geo,
        m: &Metrics,
        pal: &Palette,
        acts: &mut Vec<Act>,
    ) {
        let bar = Rect::from_min_size(
            geo.screen.min,
            Vec2::new(geo.screen.width(), geo.bar_h),
        );
        painter.rect_filled(bar, 0.0, pal.ui_bg);
        painter.line_segment(
            [
                Pos2::new(bar.left(), bar.top() + 0.5),
                Pos2::new(bar.right(), bar.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_hi),
        );
        painter.line_segment(
            [
                Pos2::new(bar.left(), bar.bottom() - 0.5),
                Pos2::new(bar.right(), bar.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_border),
        );
        let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
        let rects = self.menu_bar_rects(geo, m);
        let moved = ui.input(|i| i.pointer.delta().length_sq() > 0.0);
        for (i, (menu, r)) in self.menus.iter().zip(rects.iter().copied()).enumerate() {
            let active = self.menu == Some(i);
            let mut hovered = false;
            if matches!(self.overlay, Overlay::None) {
                let resp = ui.interact(
                    r,
                    Id::new(("menubar", i)),
                    Sense::click(),
                );
                hovered = resp.hovered();
                if resp.clicked() {
                    acts.push(Act::Menu(if active { None } else { Some(i) }));
                } else if self.menu.is_some() && !active && hovered && moved {
                    acts.push(Act::Menu(Some(i)));
                }
            }
            if active {
                painter.rect_filled(r, 0.0, pal.ui_sel_bg);
            } else if hovered {
                painter.rect_filled(r, 0.0, pal.ui_hi);
            }
            let title_w = menu.title.chars().count() as f32 * m.char_w;
            let text_x = r.left() + ((r.width() - title_w) * 0.5).max(0.0);
            let text_y = bar.top() + 2.0 + m.ui_dy;
            if active {
                paint_cells_hotkey(
                    painter,
                    text_x,
                    text_y,
                    menu.title,
                    menu.hotkey,
                    &font,
                    pal.ui_sel_fg,
                    pal.ui_sel_fg,
                    m.char_w,
                );
            } else {
                paint_cells_hotkey(
                    painter,
                    text_x,
                    text_y,
                    menu.title,
                    menu.hotkey,
                    &font,
                    pal.ui_fg,
                    pal.ui_hotkey,
                    m.char_w,
                );
            }
        }
    }

    fn line_x(&self, para: usize, start: usize, end: usize, geo: &Geo, m: &Metrics, doc: &Doc) -> f32 {
        let p = &doc.paras[para];
        let eff_ind = doc.display_indent(para);
        let ind = if start == 0 {
            eff_ind
        } else {
            eff_ind.saturating_add(p.hanging)
        } as f32;
        if p.chars[start..end.min(p.chars.len())].iter().any(|c| c.c == '\t') {
            return geo.text_x;
        }
        let width = end.saturating_sub(start);
        let align = doc.effective_align(para);
        let offset = match align {
            Align::Left | Align::Full => 0.0,
            Align::Center => (geo.content_cols as f32 - ind - width as f32).max(0.0) / 2.0,
            Align::Right => (geo.content_cols as f32 - ind - width as f32).max(0.0),
        };
        geo.text_x + (ind + offset) * m.char_w
    }

    /// Screen position of the first character of a marked word, so the
    /// correction list can sit just under it.
    fn word_anchor(&self, geo: &Geo, m: &Metrics, miss: &Miss) -> Pos2 {
        let doc = self.doc();
        if let Some(table) = doc.paras.get(miss.p).and_then(|p| p.table.as_ref()) {
            let col_chars = table_col_chars(table, geo.content_cols);
            let offsets = table_col_offsets(&col_chars);
            let col = miss.col.min(table.cols.saturating_sub(1));
            let row = miss.row.min(table.rows.len().saturating_sub(1));
            let (cx, cw, inner_w) = offsets.get(col).copied().unwrap_or((1, 4, 4));
            let cell = &table.rows[row][col];
            let ranges = crate::model::wrap_cell_ranges(&cell.chars, inner_w);
            let target_sub = subline_for_cell_offset(&ranges, miss.start);
            let (sub_start, sub_end) = ranges.get(target_sub).copied().unwrap_or((0, 0));
            let align_off = cell_align_offset(cell.align, inner_w, sub_end - sub_start);
            let x = geo.text_x
                + (cx + cell_pad(cw) + align_off + miss.start.saturating_sub(sub_start)) as f32
                    * m.char_w;
            for (i, l) in self.lines.iter().enumerate() {
                if l.para == miss.p {
                    if let VLineKind::TableRow { row: lr, sub: ls } = l.kind {
                        if lr == row && ls == target_sub {
                            let y = geo.text.top() + (i as f32 - doc.scroll as f32) * m.line_h;
                            return Pos2::new(x, y);
                        }
                    }
                }
            }
            return geo.text.left_top();
        }
        let mut chosen: Option<(usize, usize, usize)> = None;
        for (i, l) in self.lines.iter().enumerate() {
            if l.para != miss.p {
                continue;
            }
            if let VLineKind::Text { start, end } = l.kind {
                if chosen.is_none() {
                    chosen = Some((i, start, end));
                }
                if miss.start >= start && miss.start < end {
                    chosen = Some((i, start, end));
                    break;
                }
            }
        }
        let Some((i, start, end)) = chosen else {
            return geo.text.left_top();
        };
        let para_chars = &doc.paras[miss.p].chars;
        let has_tab = para_chars[start..end.min(para_chars.len())].iter().any(|c| c.c == '\t');
        let x = if has_tab {
            let eff_ind = doc.display_indent(miss.p);
            let ind = if start == 0 {
                eff_ind
            } else {
                eff_ind.saturating_add(doc.paras[miss.p].hanging)
            } as usize;
            let tlay = model::layout_line_cells(para_chars, start, end, ind, &doc.tab_stops);
            let rel = miss.start.saturating_sub(start);
            let col = tlay.char_cols.get(rel).copied().unwrap_or(tlay.end_col);
            geo.text_x + col as f32 * m.char_w
        } else {
            self.line_x(miss.p, start, end, geo, m, doc)
                + (miss.start.saturating_sub(start)) as f32 * m.char_w
        };
        let y = geo.text.top() + (i as f32 - doc.scroll as f32) * m.line_h;
        Pos2::new(x, y)
    }

    fn codes_height(&self, geo: &Geo) -> f32 {
        if self.show_codes {
            (geo.text.height() * 0.42).clamp(115.0, 310.0)
        } else {
            0.0
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_styled_span(
        &self,
        painter: &egui::Painter,
        chars: &[Ch],
        start: usize,
        end: usize,
        x0: f32,
        y: f32,
        sel_lo: Option<(usize, usize)>,
        para_base: Style,
        indent: usize,
        tab_stops: &[TabStop],
        fn_nums: &std::collections::HashMap<u32, String>,
        m: &Metrics,
        pal: &Palette,
    ) {
        let has_tab = chars[start..end.min(chars.len())].iter().any(|c| c.c == '\t');
        let tab_layout = has_tab
            .then(|| model::layout_line_cells(chars, start, end, indent, tab_stops));

        if let Some(tlay) = &tab_layout {
            for &(from_c, to_c, leader) in &tlay.leaders {
                let lc = match leader {
                    TabLeader::Dots => '.',
                    TabLeader::Dashes => '-',
                    TabLeader::Underline => '_',
                    TabLeader::None => continue,
                };
                let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
                for col in from_c..to_c {
                    painter.text(
                        Pos2::new(x0 + col as f32 * m.char_w, y + m.text_dy),
                        Align2::LEFT_TOP,
                        lc,
                        font.clone(),
                        pal.dim,
                    );
                }
            }
        }

        if let Some((lo, hi)) = sel_lo {
            if let Some(tlay) = &tab_layout {
                for idx in lo..hi {
                    let col = tlay
                        .char_cols
                        .get(idx.saturating_sub(start))
                        .copied()
                        .unwrap_or(tlay.end_col);
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(x0 + col as f32 * m.char_w, y + 1.0),
                            Vec2::new(m.char_w, m.line_h - 2.0),
                        ),
                        0.0,
                        pal.sel_bg,
                    );
                }
            } else {
                let rx = x0 + (lo - start) as f32 * m.char_w;
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rx, y + 1.0),
                        Vec2::new((hi - lo) as f32 * m.char_w, m.line_h - 2.0),
                    ),
                    0.0,
                    pal.sel_bg,
                );
            }
        }

        let char_x = |idx: usize| -> f32 {
            if let Some(tlay) = &tab_layout {
                let col = tlay
                    .char_cols
                    .get(idx.saturating_sub(start))
                    .copied()
                    .unwrap_or(tlay.end_col);
                x0 + col as f32 * m.char_w
            } else {
                x0 + (idx - start) as f32 * m.char_w
            }
        };

        for idx in start..end {
            let ch = chars[idx];
            if ch.c == '\t' {
                continue;
            }
            let selected = sel_lo
                .map(|(lo, hi)| idx >= lo && idx < hi)
                .unwrap_or(false);
            let style = model::merge_style(para_base, ch.style);
            let color = if selected {
                pal.sel_fg
            } else if style.redline {
                model::PrintColor::Red.editor_color(pal)
            } else if style.color != model::PrintColor::Default {
                style.color.editor_color(pal)
            } else {
                pal.fg
            };
            let cx = char_x(idx);

            if let Some(fid) = model::footnote_id_of(ch.c) {
                let lbl = fn_nums.get(&fid).map(|s| s.as_str()).unwrap_or("1");
                let shown: String = lbl.chars().take(1).collect();
                let f_font = FontId::new((m.glyph * 0.72).max(8.0), theme::mono_family(Style { bold: true, ..Style::default() }));
                painter.text(
                    Pos2::new(cx, y + m.text_dy - m.line_h * 0.14),
                    Align2::LEFT_TOP,
                    shown,
                    f_font,
                    if selected { pal.sel_fg } else { pal.bright },
                );
                painter.line_segment(
                    [
                        Pos2::new(cx + 1.0, y + m.line_h * 0.86),
                        Pos2::new(cx + m.char_w - 1.0, y + m.line_h * 0.86),
                    ],
                    Stroke::new(0.8_f32, pal.dim),
                );
                continue;
            }
            if let Some(eid) = model::endnote_id_of(ch.c) {
                let en_nums = self.doc().endnote_display_numbers();
                let lbl = en_nums.get(&eid).map(|s| s.as_str()).unwrap_or("i");
                let shown: String = lbl.chars().take(1).collect();
                let e_font = FontId::new((m.glyph * 0.72).max(8.0), theme::mono_family(Style { bold: true, italic: true, ..Style::default() }));
                painter.text(
                    Pos2::new(cx, y + m.text_dy - m.line_h * 0.14),
                    Align2::LEFT_TOP,
                    shown,
                    e_font,
                    if selected { pal.sel_fg } else { pal.ui_hotkey },
                );
                painter.line_segment(
                    [
                        Pos2::new(cx + 1.0, y + m.line_h * 0.86),
                        Pos2::new(cx + m.char_w - 1.0, y + m.line_h * 0.86),
                    ],
                    Stroke::new(0.8_f32, pal.ui_hotkey),
                );
                continue;
            }
            if ch.c == '\u{00AD}' {
                let font = FontId::new(m.glyph, theme::mono_family(style));
                painter.text(
                    Pos2::new(cx, y + m.text_dy),
                    Align2::LEFT_TOP,
                    '-',
                    font,
                    if selected { pal.sel_fg } else { pal.dim },
                );
                continue;
            }
            if ch.c == '\u{00A0}' {
                painter.circle_filled(
                    Pos2::new(cx + m.char_w * 0.5, y + m.line_h * 0.82),
                    1.5,
                    if selected { pal.sel_fg } else { pal.dim },
                );
                continue;
            }

            let (draw_ch, draw_size, dy_shift) = if style.superscript {
                (ch.c, (m.glyph * 0.72).max(8.0), -m.line_h * 0.16)
            } else if style.subscript {
                (ch.c, (m.glyph * 0.72).max(8.0), m.line_h * 0.20)
            } else if style.small_caps && ch.c.is_lowercase() {
                (
                    ch.c.to_uppercase().next().unwrap_or(ch.c),
                    (m.glyph * 0.78).max(8.0),
                    m.glyph * 0.15,
                )
            } else {
                (ch.c, m.glyph, 0.0)
            };
            let is_dingbat = style.font.is_some_and(theme::is_dingbat_face);
            let cell_family = if is_dingbat {
                theme::urw_family(style.font.unwrap_or(theme::ZAPF_DINGBATS), style)
            } else {
                theme::mono_family(style)
            };
            let cell_size = if is_dingbat {
                (draw_size * 0.68).max(8.0)
            } else {
                draw_size
            };
            let font = FontId::new(cell_size, cell_family);
            painter.text(
                Pos2::new(cx, y + m.text_dy + dy_shift),
                Align2::LEFT_TOP,
                draw_ch,
                font,
                color,
            );
            if style.double_underline {
                let st = Stroke::new((m.size * 0.055).max(0.8), color);
                painter.line_segment(
                    [Pos2::new(cx, y + m.line_h * 0.84), Pos2::new(cx + m.char_w, y + m.line_h * 0.84)],
                    st,
                );
                painter.line_segment(
                    [Pos2::new(cx, y + m.line_h * 0.94), Pos2::new(cx + m.char_w, y + m.line_h * 0.94)],
                    st,
                );
            } else if style.underline {
                painter.line_segment(
                    [
                        Pos2::new(cx, y + m.line_h * 0.86),
                        Pos2::new(cx + m.char_w, y + m.line_h * 0.86),
                    ],
                    Stroke::new((m.size * 0.06).max(0.8), color),
                );
            } else if style.redline {
                let st = Stroke::new((m.size * 0.055).max(0.8), color);
                let mut px = cx;
                while px < cx + m.char_w {
                    painter.line_segment(
                        [Pos2::new(px, y + m.line_h * 0.90), Pos2::new((px + 2.0).min(cx + m.char_w), y + m.line_h * 0.90)],
                        st,
                    );
                    px += 4.0;
                }
            }
            if style.strikeout {
                painter.line_segment(
                    [
                        Pos2::new(cx, y + m.line_h * 0.58),
                        Pos2::new(cx + m.char_w, y + m.line_h * 0.58),
                    ],
                    Stroke::new((m.size * 0.06).max(0.8), color),
                );
            }
        }

        if self.mark_spelling {
            self.draw_marks_range(painter, chars, start, end, x0, y, tab_layout.as_ref(), m, pal);
        }
    }

    fn draw_text(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        geo: &Geo,
        m: &Metrics,
        pal: &Palette,
        acts: &mut Vec<Act>,
    ) {
        let doc = self.doc();
        let fn_nums = doc.footnote_display_numbers();
        let sel = doc.selection();
        let cursor_line = line_for_pos(doc, &self.lines, geo.content_cols, doc.cursor);
        let top = geo.text.top();
        let bottom = geo.text.bottom() - self.codes_height(geo);

        let interactive =
            matches!(self.overlay, Overlay::None) && self.menu.is_none();
        let text_resp = if interactive {
            Some(ui.interact(
                geo.text,
                Id::new("wp-text-area"),
                Sense::click_and_drag(),
            ))
        } else {
            None
        };

        let doc_clip = Rect::from_min_max(
            Pos2::new(geo.screen.left(), geo.screen.top() + geo.bar_h),
            Pos2::new(geo.screen.right(), bottom),
        );
        let doc_painter = painter.with_clip_rect(doc_clip);
        let mut y = top - doc.scroll as f32 * m.line_h;
        {
            let painter = &doc_painter;
            for (i, l) in self.lines.iter().enumerate() {
                let row_bottom = y + m.line_h;
                if row_bottom > top && y < bottom {
                    let p = &doc.paras[l.para];
                    let is_para_start = match l.kind {
                        VLineKind::Text { start, .. } => start == 0,
                        VLineKind::TableTop => true,
                        _ => false,
                    };
                    if let Some(sec) = &p.section {
                        if !sec.is_empty() && is_para_start {
                            let ly = y + 1.0;
                            let end = geo.text_x + geo.content_cols as f32 * m.char_w;
                            painter.line_segment(
                                [Pos2::new(geo.text_x, ly), Pos2::new(end, ly)],
                                Stroke::new(1.0_f32, pal.dim),
                            );
                            let sec_font = FontId::new(
                                (m.size * 0.68).max(9.0),
                                theme::mono_family(Style::default()),
                            );
                            let lbl = format!(" Section: {} ", sec.summary());
                            let sz = painter
                                .layout_no_wrap(lbl.clone(), sec_font.clone(), pal.bright)
                                .size();
                            let srect = Rect::from_min_size(
                                Pos2::new(geo.text_x + 4.0, (ly - sz.y * 0.5).max(top)),
                                sz,
                            );
                            painter.rect_filled(srect, 0.0, pal.bg);
                            painter.text(srect.center(), Align2::CENTER_CENTER, lbl, sec_font, pal.bright);
                        }
                    }
                    if doc.effective_page_break(l.para) && is_para_start {
                        let ly = y + 1.0;
                        let mut px = geo.text_x;
                        let end = geo.text_x + geo.content_cols as f32 * m.char_w;
                        while px < end {
                            painter.line_segment(
                                [Pos2::new(px, ly), Pos2::new((px + 3.0).min(end), ly)],
                                Stroke::new(1.0_f32, pal.dim),
                            );
                            px += 6.0;
                        }
                        let hpg_font = FontId::new(
                            (m.size * 0.68).max(9.0),
                            theme::mono_family(Style::default()),
                        );
                        let hpg_sz = painter
                            .layout_no_wrap(" HPg ".to_owned(), hpg_font.clone(), pal.dim)
                            .size();
                        let hpg_rect = Rect::from_min_size(
                            Pos2::new(end - hpg_sz.x - 4.0, (ly - hpg_sz.y * 0.5).max(top)),
                            hpg_sz,
                        );
                        painter.rect_filled(hpg_rect, 0.0, pal.bg);
                        painter.text(
                            hpg_rect.center(),
                            Align2::CENTER_CENTER,
                            " HPg ",
                            hpg_font,
                            pal.dim,
                        );
                    }

                if p.column_break && is_para_start {
                    let ly = y + 1.0;
                    let mut px = geo.text_x;
                    let end = geo.text_x + geo.content_cols as f32 * m.char_w;
                    while px < end {
                        painter.line_segment(
                            [Pos2::new(px, ly), Pos2::new((px + 2.0).min(end), ly)],
                            Stroke::new(1.0_f32, pal.dim),
                        );
                        px += 5.0;
                    }
                    let cb_font = FontId::new(
                        (m.size * 0.68).max(9.0),
                        theme::mono_family(Style::default()),
                    );
                    let cb_sz = painter
                        .layout_no_wrap(" Col Break ".to_owned(), cb_font.clone(), pal.dim)
                        .size();
                    let cb_rect = Rect::from_min_size(
                        Pos2::new(end - cb_sz.x - 4.0, (ly - cb_sz.y * 0.5).max(top)),
                        cb_sz,
                    );
                    painter.rect_filled(cb_rect, 0.0, pal.bg);
                    painter.text(
                        cb_rect.center(),
                        Align2::CENTER_CENTER,
                        " Col Break ",
                        cb_font,
                        pal.dim,
                    );
                }

                match l.kind {
                    VLineKind::Text { start, end } => {
                        let x0 = self.line_x(l.para, start, end, geo, m, doc);
                        let para_base = doc.para_base_style(l.para);
                        let eff_ind = doc.display_indent(l.para);
                        let line_ind = if start == 0 {
                            eff_ind
                        } else {
                            eff_ind.saturating_add(p.hanging)
                        } as usize;
                        let sel_lo = sel.and_then(|(a, b)| {
                            if l.para >= a.p && l.para <= b.p {
                                let lo = if l.para == a.p { a.c.max(start) } else { start };
                                let hi = if l.para == b.p { b.c.min(end) } else { end };
                                (lo < hi).then_some((lo, hi))
                            } else {
                                None
                            }
                        });
                        if start == 0 {
                            if let Some((_lvl, lbl)) = doc.outline_label_at(l.para) {
                                let lbl_x =
                                    x0 - (lbl.chars().count() as f32 + 1.0) * m.char_w;
                                painter.text(
                                    Pos2::new(lbl_x, y + m.text_dy),
                                    Align2::LEFT_TOP,
                                    lbl,
                                    FontId::new(m.glyph, theme::mono_family(para_base)),
                                    pal.fg,
                                );
                            }
                        }
                        self.draw_styled_span(
                            painter,
                            &p.chars,
                            start,
                            end,
                            x0,
                            y,
                            sel_lo,
                            para_base,
                            line_ind,
                            &doc.tab_stops,
                            &fn_nums,
                            m,
                            pal,
                        );
                        if i == cursor_line {
                            let show =
                                self.screenshot.is_some() || (self.time * 1.7).fract() < 0.62;
                            if show {
                                let cc = doc.cursor.c.min(end).max(start);
                                let has_tab = p.chars[start..end.min(p.chars.len())]
                                    .iter()
                                    .any(|c| c.c == '\t');
                                let cx = if has_tab {
                                    let tlay = model::layout_line_cells(
                                        &p.chars,
                                        start,
                                        end,
                                        line_ind,
                                        &doc.tab_stops,
                                    );
                                    let col = tlay
                                        .char_cols
                                        .get(cc - start)
                                        .copied()
                                        .unwrap_or(tlay.end_col);
                                    x0 + col as f32 * m.char_w
                                } else {
                                    x0 + (cc - start) as f32 * m.char_w
                                };
                                painter.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(cx, y),
                                        Vec2::new(m.char_w, m.line_h),
                                    ),
                                    0.0,
                                    pal.fg,
                                );
                                if cc < end {
                                    let ch = p.chars[cc];
                                    if ch.c != '\t' {
                                        let label = if let Some(fid) = model::footnote_id_of(ch.c) {
                                            fn_nums
                                                .get(&fid)
                                                .map(|s| s.chars().take(1).collect::<String>())
                                                .unwrap_or_else(|| "1".to_string())
                                        } else {
                                            ch.c.to_string()
                                        };
                                        let st = model::merge_style(para_base, ch.style);
                                        let cursor_dingbat = st
                                            .font
                                            .is_some_and(theme::is_dingbat_face);
                                        let label_family = if cursor_dingbat {
                                            theme::urw_family(
                                                st.font.unwrap_or(theme::ZAPF_DINGBATS),
                                                st,
                                            )
                                        } else {
                                            theme::mono_family(st)
                                        };
                                        let label_size = if cursor_dingbat {
                                            (m.glyph * 0.68).max(8.0)
                                        } else {
                                            m.glyph
                                        };
                                        painter.text(
                                            Pos2::new(cx, y + m.text_dy),
                                            Align2::LEFT_TOP,
                                            label,
                                            FontId::new(label_size, label_family),
                                            pal.bg,
                                        );
                                    }
                                }
                            }
                        }
                    }
                    VLineKind::TableTop
                    | VLineKind::TableSep { .. }
                    | VLineKind::TableBottom => {
                        if let Some(table) = &p.table {
                            let col_chars = table_col_chars(table, geo.content_cols);
                            let borders_x = table_border_xs(&col_chars, geo.text_x, m.char_w);
                            let x_left = *borders_x.first().unwrap_or(&geo.text_x);
                            let x_right = *borders_x.last().unwrap_or(&geo.text_x);
                            let y_mid = y + m.line_h * 0.5;
                            let stroke = if table.borders {
                                Stroke::new(1.0_f32, pal.fg)
                            } else {
                                Stroke::new(1.0_f32, pal.dim)
                            };
                            match l.kind {
                                VLineKind::TableTop => {
                                    draw_table_h_line(
                                        painter,
                                        x_left,
                                        x_right,
                                        y_mid,
                                        stroke,
                                        !table.borders,
                                    );
                                    for &bx in &borders_x {
                                        draw_table_v_line(
                                            painter,
                                            bx,
                                            y_mid,
                                            row_bottom,
                                            stroke,
                                            !table.borders,
                                        );
                                    }
                                }
                                VLineKind::TableBottom => {
                                    draw_table_h_line(
                                        painter,
                                        x_left,
                                        x_right,
                                        y_mid,
                                        stroke,
                                        !table.borders,
                                    );
                                    for &bx in &borders_x {
                                        draw_table_v_line(
                                            painter,
                                            bx,
                                            y,
                                            y_mid,
                                            stroke,
                                            !table.borders,
                                        );
                                    }
                                }
                                VLineKind::TableSep { header, .. } => {
                                    if header && table.borders {
                                        draw_table_h_line(
                                            painter,
                                            x_left,
                                            x_right,
                                            y_mid - 1.5,
                                            stroke,
                                            false,
                                        );
                                        draw_table_h_line(
                                            painter,
                                            x_left,
                                            x_right,
                                            y_mid + 1.5,
                                            stroke,
                                            false,
                                        );
                                    } else {
                                        draw_table_h_line(
                                            painter,
                                            x_left,
                                            x_right,
                                            y_mid,
                                            stroke,
                                            !table.borders,
                                        );
                                    }
                                    for &bx in &borders_x {
                                        draw_table_v_line(
                                            painter,
                                            bx,
                                            y,
                                            row_bottom,
                                            stroke,
                                            !table.borders,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    VLineKind::TableRow { row, sub } => {
                        if let Some(table) = &p.table {
                            let col_chars = table_col_chars(table, geo.content_cols);
                            let offsets = table_col_offsets(&col_chars);
                            let borders_x = table_border_xs(&col_chars, geo.text_x, m.char_w);
                            let stroke = if table.borders {
                                Stroke::new(1.0_f32, pal.fg)
                            } else {
                                Stroke::new(1.0_f32, pal.dim)
                            };
                            for &bx in &borders_x {
                                draw_table_v_line(
                                    painter,
                                    bx,
                                    y,
                                    row_bottom,
                                    stroke,
                                    !table.borders,
                                );
                            }
                            if let Some(cells) = table.rows.get(row) {
                                for (ci, cell) in cells.iter().enumerate() {
                                    let (cx_col, cw, inner_w) =
                                        offsets.get(ci).copied().unwrap_or((1, 4, 4));
                                    let ranges =
                                        crate::model::wrap_cell_ranges(&cell.chars, inner_w);
                                    let pad = cell_pad(cw);
                                    if let Some(&(start, end)) = ranges.get(sub) {
                                        let align_off =
                                            cell_align_offset(cell.align, inner_w, end - start);
                                        let x0 = geo.text_x
                                            + (cx_col + pad + align_off) as f32 * m.char_w;
                                        let sel_lo = sel.and_then(|(a, b)| {
                                            cell_sel_range(l.para, row, ci, start, end, a, b)
                                        });
                                        self.draw_styled_span(
                                            painter,
                                            &cell.chars,
                                            start,
                                            end,
                                            x0,
                                            y,
                                            sel_lo,
                                            Style::default(),
                                            0,
                                            &doc.tab_stops,
                                            &fn_nums,
                                            m,
                                            pal,
                                        );
                                        if i == cursor_line
                                            && doc.cursor.p == l.para
                                            && doc.cursor.row == row
                                            && doc.cursor.col == ci
                                        {
                                            let show = self.screenshot.is_some()
                                                || (self.time * 1.7).fract() < 0.62;
                                            if show {
                                                let cc = doc.cursor.c.min(end).max(start);
                                                let cur_x = x0 + (cc - start) as f32 * m.char_w;
                                                painter.rect_filled(
                                                    Rect::from_min_size(
                                                        Pos2::new(cur_x, y),
                                                        Vec2::new(m.char_w, m.line_h),
                                                    ),
                                                    0.0,
                                                    pal.fg,
                                                );
                                                if cc < end {
                                                    let ch = cell.chars[cc];
                                                    painter.text(
                                                        Pos2::new(cur_x, y + m.text_dy),
                                                        Align2::LEFT_TOP,
                                                        ch.c.to_string(),
                                                        FontId::new(
                                                            m.glyph,
                                                            theme::mono_family(ch.style),
                                                        ),
                                                        pal.bg,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            y += m.line_h;
            if y > bottom {
                break;
            }
        }
        }

        if self.show_codes {
            self.draw_codes(painter, geo, m, pal);
        }

        let in_codes = |p: Pos2| -> bool {
            self.show_codes && p.y >= geo.text.bottom() - self.codes_height(geo)
        };
        if let Some(resp) = &text_resp {
            if resp.double_clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if in_codes(pos) {
                        if let Some(idx) = self.code_chunk_at(ui.ctx(), pos, geo, m) {
                            acts.push(Act::CodeDoubleClick(idx));
                        }
                    }
                }
            } else if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if in_codes(pos) {
                        if let Some(idx) = self.code_chunk_at(ui.ctx(), pos, geo, m) {
                            acts.push(Act::CodeClick(idx));
                        }
                    } else {
                        let p = self.pos_at(ui.ctx(), pos, geo, m);
                        let (_, _, word) = current_word(doc, p);
                        let trimmed = word.trim_matches('\'');
                        if self.mark_spelling
                            && !trimmed.is_empty()
                            && !self.ignored.contains(&trimmed.to_lowercase())
                            && dict::flags(&self.dict, trimmed)
                        {
                            // A plain left click on a marked word opens its
                            // correction list; no right-click anywhere.
                            acts.push(Act::FixAt(p));
                        } else {
                            acts.push(Act::Pointer(p, false));
                        }
                    }
                }
            } else if resp.drag_started() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if !in_codes(pos) {
                        let origin = ui
                            .input(|i| i.pointer.press_origin())
                            .unwrap_or(pos);
                        let p = self.pos_at(ui.ctx(), origin, geo, m);
                        acts.push(Act::DragStart(p));
                    }
                }
            } else if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if !in_codes(pos) {
                        let p = self.pos_at(ui.ctx(), pos, geo, m);
                        acts.push(Act::Pointer(p, true));
                    }
                }
            }
            if resp.secondary_clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if !in_codes(pos) {
                        let p = self.pos_at(ui.ctx(), pos, geo, m);
                        let (_, _, word) = current_word(doc, p);
                        let trimmed = word.trim_matches('\'');
                        if self.mark_spelling
                            && !trimmed.is_empty()
                            && !self.ignored.contains(&trimmed.to_lowercase())
                            && dict::flags(&self.dict, trimmed)
                        {
                            acts.push(Act::FixAt(p));
                        }
                    }
                }
            }
        }

        if interactive {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll.abs() > 0.1 {
                let steps = ((scroll.abs() / m.line_h).round() as i32).max(1);
                acts.push(Act::Scroll(if scroll > 0.0 { steps } else { -steps }));
            }
        }
    }

    /// A dashed underline under each word the dictionary does not know.
    /// Dashes keep the mark distinct from real underlining, and the colour
    /// keeps it visible on every palette.
    #[allow(clippy::too_many_arguments)]
    fn draw_marks_range(
        &self,
        painter: &egui::Painter,
        chars: &[Ch],
        range_start: usize,
        range_end: usize,
        x0: f32,
        y: f32,
        tab_layout: Option<&model::CellTabLayout>,
        m: &Metrics,
        pal: &Palette,
    ) {
        let mut k = range_start;
        while k < range_end {
            if model::footnote_id_of(chars[k].c).is_some() || !dict::is_word_char(chars[k].c) {
                k += 1;
                continue;
            }
            let start = k;
            while k < range_end
                && model::footnote_id_of(chars[k].c).is_none()
                && dict::is_word_char(chars[k].c)
            {
                k += 1;
            }
            let word: String = chars[start..k].iter().map(|c| c.c).collect();
            let trimmed = word.trim_matches('\'');
            if trimmed.is_empty()
                || self.ignored.contains(&trimmed.to_lowercase())
                || !dict::flags(&self.dict, trimmed)
            {
                continue;
            }
            let x1 = if let Some(tlay) = tab_layout {
                let c = tlay
                    .char_cols
                    .get(start.saturating_sub(range_start))
                    .copied()
                    .unwrap_or(tlay.end_col);
                x0 + c as f32 * m.char_w
            } else {
                x0 + (start - range_start) as f32 * m.char_w
            };
            let x2 = if let Some(tlay) = tab_layout {
                let c = tlay
                    .char_cols
                    .get((k - 1).saturating_sub(range_start))
                    .copied()
                    .unwrap_or(tlay.end_col)
                    + 1;
                x0 + c as f32 * m.char_w
            } else {
                x0 + (k - range_start) as f32 * m.char_w
            };
            let yy = y + m.line_h * 0.93;
            let stroke = Stroke::new((m.size * 0.07).max(1.2), pal.mark);
            let mut px = x1;
            while px < x2 {
                let end = (px + 4.0).min(x2);
                painter.line_segment([Pos2::new(px, yy), Pos2::new(end, yy)], stroke);
                px += 7.0;
            }
        }
    }

    fn pos_at(&self, _ctx: &egui::Context, pos: Pos2, geo: &Geo, m: &Metrics) -> Pos {
        let doc = self.doc();
        let row = ((pos.y - geo.text.top() - 2.0) / m.line_h).floor() as i32 + doc.scroll as i32;
        if row < 0 {
            return Pos::default();
        }
        let row = (row as usize).min(self.lines.len().saturating_sub(1));
        let l = self.lines[row];
        match l.kind {
            VLineKind::Text { start, end } => {
                let x0 = self.line_x(l.para, start, end, geo, m, doc);
                let chars = &doc.paras[l.para].chars;
                if chars[start..end.min(chars.len())].iter().any(|c| c.c == '\t') {
                    let eff_ind = doc.display_indent(l.para);
                    let ind = if start == 0 {
                        eff_ind
                    } else {
                        eff_ind.saturating_add(doc.paras[l.para].hanging)
                    } as usize;
                    let tlay = model::layout_line_cells(chars, start, end, ind, &doc.tab_stops);
                    let target_col = ((pos.x - x0) / m.char_w).max(0.0);
                    let mut best = end;
                    let mut best_dist = (target_col - tlay.end_col as f32).abs();
                    for (rel, &col) in tlay.char_cols.iter().enumerate() {
                        let d = (target_col - col as f32).abs();
                        if d < best_dist {
                            best_dist = d;
                            best = start + rel;
                        }
                    }
                    Pos::new(l.para, best)
                } else {
                    let col = ((pos.x - x0) / m.char_w).round() as i32;
                    let col = col.clamp(0, (end - start) as i32) as usize;
                    Pos::new(l.para, start + col)
                }
            }
            VLineKind::TableRow { row: tr, sub } => {
                let Some(table) = &doc.paras[l.para].table else {
                    return Pos::new(l.para, 0);
                };
                let col_chars = table_col_chars(table, geo.content_cols);
                let offsets = table_col_offsets(&col_chars);
                let click_col = ((pos.x - geo.text_x) / m.char_w).floor();
                let mut chosen = offsets.len().saturating_sub(1);
                for (ci, &(cx, cw, _)) in offsets.iter().enumerate() {
                    if click_col < (cx + cw) as f32 {
                        chosen = ci;
                        break;
                    }
                }
                let (cx, cw, inner_w) = offsets[chosen];
                let cell = &table.rows[tr][chosen];
                let ranges = crate::model::wrap_cell_ranges(&cell.chars, inner_w);
                let target_sub = sub.min(ranges.len().saturating_sub(1));
                let (start, end) = ranges[target_sub];
                let align_off = cell_align_offset(cell.align, inner_w, end - start);
                let x0 = geo.text_x + (cx + cell_pad(cw) + align_off) as f32 * m.char_w;
                let c = (((pos.x - x0) / m.char_w).round() as i32)
                    .clamp(0, (end - start) as i32) as usize;
                Pos::cell(l.para, tr, chosen, start + c)
            }
            VLineKind::TableTop => Pos::cell(l.para, 0, 0, 0),
            VLineKind::TableSep { row: r, .. } => {
                let nr = doc.paras[l.para]
                    .table
                    .as_ref()
                    .map(|t| (r + 1).min(t.rows.len().saturating_sub(1)))
                    .unwrap_or(0);
                Pos::cell(l.para, nr, 0, 0)
            }
            VLineKind::TableBottom => {
                let r = doc.paras[l.para]
                    .table
                    .as_ref()
                    .map(|t| t.rows.len().saturating_sub(1))
                    .unwrap_or(0);
                Pos::cell(l.para, r, 0, 0)
            }
        }
    }

    fn collect_base_code_chunks(&self) -> Vec<CodeChunk> {
        let doc = self.doc();
        let fn_nums = doc.footnote_display_numbers();
        let mut chunks: Vec<CodeChunk> = Vec::new();
        chunks.push(CodeChunk {
            text: format!(
                "[Font:{} {}pt]",
                theme::URW_FACES[doc.base_font].wp_name, doc.base_size
            ),
            kind: CodeKind::DocHeader,
            pos: Pos::cell(usize::MAX, 0, 0, 0),
            break_after: false,
            style_before: Style::default(),
            action: CodeAction::DocBaseFont,
            base_idx: None,
        });
        for (slot, (label, hf)) in [
            ("Header A", &doc.header_a),
            ("Header B", &doc.header_b),
            ("Footer A", &doc.footer_a),
            ("Footer B", &doc.footer_b),
        ]
        .into_iter()
        .enumerate()
        {
            if !hf.is_empty() {
                let snippet: String = hf.text.chars().take(24).collect();
                chunks.push(CodeChunk {
                    text: format!("[{}:{} \"{}\"]", label, hf.pages.name(), snippet),
                    kind: CodeKind::DocHeader,
                    pos: Pos::cell(usize::MAX, 0, 0, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::DocHeaderFooter(slot as u8),
                    base_idx: None,
                });
            }
        }
        if doc.page_numbering != model::PageNumbering::default() {
            let desc = if doc.page_numbering.position == PageNumPos::None {
                "Off".to_string()
            } else {
                format!(
                    "{}, {}",
                    doc.page_numbering.position.name(),
                    doc.page_numbering.style.short_name()
                )
            };
            chunks.push(CodeChunk {
                text: format!("[Pg Num:{}]", desc),
                kind: CodeKind::DocHeader,
                pos: Pos::cell(usize::MAX, 0, 0, 0),
                break_after: false,
                style_before: Style::default(),
                action: CodeAction::DocPageNum,
                base_idx: None,
            });
        }
        if !model::tabs_are_default(&doc.tab_stops) {
            chunks.push(CodeChunk {
                text: format!("[Tab Set:{} stops]", doc.tab_stops.len()),
                kind: CodeKind::DocHeader,
                pos: Pos::cell(usize::MAX, 0, 0, 0),
                break_after: false,
                style_before: Style::default(),
                action: CodeAction::DocTabs,
                base_idx: None,
            });
        }
        if doc.columns != 1 || doc.column_rule {
            chunks.push(CodeChunk {
                text: format!(
                    "[Cols:{}{}]",
                    doc.columns.clamp(1, 4),
                    if doc.column_rule { " Rule" } else { "" }
                ),
                kind: CodeKind::DocHeader,
                pos: Pos::cell(usize::MAX, 0, 0, 0),
                break_after: false,
                style_before: Style::default(),
                action: CodeAction::DocColumns,
                base_idx: None,
            });
        }
        if doc.hyphenation {
            chunks.push(CodeChunk {
                text: "[Auto Hyph]".to_string(),
                kind: CodeKind::DocHeader,
                pos: Pos::cell(usize::MAX, 0, 0, 0),
                break_after: false,
                style_before: Style::default(),
                action: CodeAction::DocHyphenation,
                base_idx: None,
            });
        }
        if let Some(last) = chunks.last_mut() {
            last.break_after = true;
        }
        for (pi, p) in doc.paras.iter().enumerate() {
            if doc.effective_page_break(pi) {
                chunks.push(CodeChunk {
                    text: "[HPg]".to_string(),
                    kind: CodeKind::Structural,
                    pos: Pos::new(pi, 0),
                    break_after: true,
                    style_before: Style::default(),
                    action: CodeAction::ParaPageBreak,
                    base_idx: None,
                });
            }
            if let Some(table) = &p.table {
                chunks.push(CodeChunk {
                    text: format!("[Tbl Def:{}x{}]", table.rows.len(), table.cols),
                    kind: CodeKind::Structural,
                    pos: Pos::cell(pi, 0, 0, 0),
                    break_after: true,
                    style_before: Style::default(),
                    action: CodeAction::None,
                    base_idx: None,
                });
                for (ri, r) in table.rows.iter().enumerate() {
                    chunks.push(CodeChunk {
                        text: "[Row]".to_string(),
                        kind: CodeKind::Structural,
                        pos: Pos::cell(pi, ri, 0, 0),
                        break_after: false,
                        style_before: Style::default(),
                        action: CodeAction::None,
                        base_idx: None,
                    });
                    for (ci, cell) in r.iter().enumerate() {
                        chunks.push(CodeChunk {
                            text: format!("[Cell {}]", model::Table::cell_address(ri, ci)),
                            kind: CodeKind::Structural,
                            pos: Pos::cell(pi, ri, ci, 0),
                            break_after: false,
                            style_before: Style::default(),
                            action: CodeAction::None,
                            base_idx: None,
                        });
                        let mut cur_font = doc.base_font;
                        let mut cur_size = doc.base_size;
                        let mut cur_style = Style::default();
                        push_char_code_chunks(
                            &cell.chars,
                            pi,
                            ri,
                            ci,
                            doc,
                            &fn_nums,
                            &mut cur_font,
                            &mut cur_size,
                            &mut cur_style,
                            &mut chunks,
                        );
                        close_inline_code_chunks(
                            Pos::cell(pi, ri, ci, cell.chars.len()),
                            &mut cur_style,
                            &mut chunks,
                        );
                        chunks.push(CodeChunk {
                            text: "[Cell End]".to_string(),
                            kind: CodeKind::Structural,
                            pos: Pos::cell(pi, ri, ci, cell.chars.len()),
                            break_after: false,
                            style_before: cur_style,
                            action: CodeAction::CellEnd,
                            base_idx: None,
                        });
                    }
                    if let Some(last) = chunks.last_mut() {
                        last.break_after = true;
                    }
                }
                chunks.push(CodeChunk {
                    text: "[Tbl Off]".to_string(),
                    kind: CodeKind::Structural,
                    pos: doc.para_end_pos(pi),
                    break_after: true,
                    style_before: Style::default(),
                    action: CodeAction::None,
                    base_idx: None,
                });
                continue;
            }
            if let Some(sec) = &p.section {
                if !sec.is_empty() {
                    chunks.push(CodeChunk {
                        text: format!("[Section:{}]", sec.summary()),
                        kind: CodeKind::Structural,
                        pos: Pos::new(pi, 0),
                        break_after: true,
                        style_before: Style::default(),
                        action: CodeAction::ParaSection,
                        base_idx: None,
                    });
                }
            }
            if p.center_page {
                chunks.push(CodeChunk {
                    text: "[Center Pg]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaCenterPage,
                    base_idx: None,
                });
            }
            if p.keep_together {
                chunks.push(CodeChunk {
                    text: "[Keep]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaKeepTogether,
                    base_idx: None,
                });
            }
            if p.keep_with_next {
                chunks.push(CodeChunk {
                    text: "[KeepNext]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaKeepWithNext,
                    base_idx: None,
                });
            }
            if p.column_break {
                chunks.push(CodeChunk {
                    text: "[Col Break]".to_string(),
                    kind: CodeKind::Structural,
                    pos: Pos::new(pi, 0),
                    break_after: true,
                    style_before: Style::default(),
                    action: CodeAction::ParaColBreak,
                    base_idx: None,
                });
            }
            if p.outline > 0 {
                chunks.push(CodeChunk {
                    text: format!("[Outline {}]", p.outline.min(3)),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaOutline,
                    base_idx: None,
                });
            }
            if p.toc > 0 {
                chunks.push(CodeChunk {
                    text: if p.toc == 1 {
                        "[TOC Title]".to_string()
                    } else {
                        format!("[TOC Entry L{}]", (p.toc - 1).min(3))
                    },
                    kind: CodeKind::Structural,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::None,
                    base_idx: None,
                });
            }
            if let Some(sname) = &p.style_name {
                chunks.push(CodeChunk {
                    text: format!("[Style On:{}]", sname),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaStyle,
                    base_idx: None,
                });
            }
            match p.align {
                Align::Center => chunks.push(CodeChunk {
                    text: "[Center]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaAlign,
                    base_idx: None,
                }),
                Align::Right => chunks.push(CodeChunk {
                    text: "[Right]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaAlign,
                    base_idx: None,
                }),
                Align::Full => chunks.push(CodeChunk {
                    text: "[Just:Full]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaAlign,
                    base_idx: None,
                }),
                Align::Left => {}
            }
            if p.indent > 0 && p.right_indent == p.indent {
                chunks.push(CodeChunk {
                    text: format!("[Dbl Ind {}]", p.indent),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaDoubleIndent,
                    base_idx: None,
                });
            } else {
                if p.indent > 0 {
                    chunks.push(CodeChunk {
                        text: format!("[Indent {}]", p.indent),
                        kind: CodeKind::Format,
                        pos: Pos::new(pi, 0),
                        break_after: false,
                        style_before: Style::default(),
                        action: CodeAction::ParaIndent,
                        base_idx: None,
                    });
                }
                if p.right_indent > 0 {
                    chunks.push(CodeChunk {
                        text: format!("[RIndent {}]", p.right_indent),
                        kind: CodeKind::Format,
                        pos: Pos::new(pi, 0),
                        break_after: false,
                        style_before: Style::default(),
                        action: CodeAction::ParaRightIndent,
                        base_idx: None,
                    });
                }
            }
            if p.hanging > 0 {
                chunks.push(CodeChunk {
                    text: format!("[Hang {}]", p.hanging),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, 0),
                    break_after: false,
                    style_before: Style::default(),
                    action: CodeAction::ParaHanging,
                    base_idx: None,
                });
            }
            let mut cur_font = doc.base_font;
            let mut cur_size = doc.base_size;
            let mut cur_style = Style::default();
            push_char_code_chunks(
                &p.chars,
                pi,
                0,
                0,
                doc,
                &fn_nums,
                &mut cur_font,
                &mut cur_size,
                &mut cur_style,
                &mut chunks,
            );
            close_inline_code_chunks(
                Pos::new(pi, p.chars.len()),
                &mut cur_style,
                &mut chunks,
            );
            if p.style_name.is_some() {
                chunks.push(CodeChunk {
                    text: "[Style Off]".to_string(),
                    kind: CodeKind::Format,
                    pos: Pos::new(pi, p.chars.len()),
                    break_after: false,
                    style_before: cur_style,
                    action: CodeAction::ParaStyle,
                    base_idx: None,
                });
            }
            chunks.push(CodeChunk {
                text: "[HRt]".to_string(),
                kind: CodeKind::Structural,
                pos: Pos::new(pi, p.chars.len()),
                break_after: true,
                style_before: cur_style,
                action: CodeAction::HardReturn,
                base_idx: None,
            });
        }
        for (i, c) in chunks.iter_mut().enumerate() {
            c.base_idx = Some(i);
        }
        chunks
    }

    fn build_reveal_chunks(&self) -> (Vec<CodeChunk>, Option<usize>) {
        let doc = self.doc();
        let bf = doc.base_font;
        let bs = doc.base_size;
        let mut chunks = self.collect_base_code_chunks();

        let anchor_idx = if let Some(ci) = self.code_cursor {
            if chunks
                .get(ci)
                .is_some_and(|c| c.pos == doc.cursor || c.kind == CodeKind::DocHeader)
            {
                Some(ci)
            } else {
                None
            }
        } else {
            None
        }
        .or_else(|| {
            let find_matching = || {
                chunks
                    .iter()
                    .position(|c| {
                        c.pos == doc.cursor
                            && c.kind == CodeKind::Text
                            && effective_style_eq(c.style_before, self.typing, bf, bs)
                    })
                    .or_else(|| {
                        chunks.iter().position(|c| {
                            c.pos == doc.cursor
                                && (c.action == CodeAction::HardReturn
                                    || c.action == CodeAction::CellEnd)
                                && effective_style_eq(c.style_before, self.typing, bf, bs)
                        })
                    })
                    .or_else(|| {
                        chunks.iter().position(|c| {
                            c.pos == doc.cursor
                                && c.is_nav_stop()
                                && effective_style_eq(c.style_before, self.typing, bf, bs)
                        })
                    })
            };
            find_matching().or_else(|| reveal_cursor_chunk(&chunks, doc.cursor))
        });

        let mut cursor_idx = anchor_idx;
        if self.typing_override {
            if let Some(ai) = anchor_idx {
                if chunks[ai].kind != CodeKind::DocHeader
                    && !effective_style_eq(chunks[ai].style_before, self.typing, bf, bs)
                {
                    let anchor_style = chunks[ai].style_before;
                    let anchor_pos = chunks[ai].pos;
                    let target = self.typing;
                    let mut open_pending: Vec<CodeChunk> = Vec::new();
                    let mut s = anchor_style;

                    for &(attr, _, off_lbl) in PAIRED_ATTRS_OPEN.iter().rev() {
                        if style_flag_get(s, attr) && !style_flag_get(target, attr) {
                            open_pending.push(CodeChunk {
                                text: off_lbl.to_string(),
                                kind: CodeKind::Format,
                                pos: anchor_pos,
                                break_after: false,
                                style_before: s,
                                action: CodeAction::PendingAttr { attr, is_on: false },
                                base_idx: None,
                            });
                            style_flag_set(&mut s, attr, false);
                        }
                    }
                    let s_font = s.font.unwrap_or(bf);
                    let s_size = s.size.unwrap_or(bs);
                    let t_font = target.font.unwrap_or(bf);
                    let t_size = target.size.unwrap_or(bs);
                    if t_font != s_font || t_size != s_size {
                        open_pending.push(CodeChunk {
                            text: format!(
                                "[Font:{} {}pt]",
                                theme::URW_FACES[t_font.min(theme::URW_FACES.len() - 1)].wp_name,
                                t_size
                            ),
                            kind: CodeKind::Format,
                            pos: anchor_pos,
                            break_after: false,
                            style_before: s,
                            action: CodeAction::PendingAttr {
                                attr: model::StyleAttr::FontAndSize,
                                is_on: true,
                            },
                            base_idx: None,
                        });
                        s.font = target.font;
                        s.size = target.size;
                    }
                    if target.color != s.color {
                        open_pending.push(CodeChunk {
                            text: format!("[Color:{}]", target.color.name()),
                            kind: CodeKind::Format,
                            pos: anchor_pos,
                            break_after: false,
                            style_before: s,
                            action: CodeAction::PendingAttr {
                                attr: model::StyleAttr::Color,
                                is_on: true,
                            },
                            base_idx: None,
                        });
                        s.color = target.color;
                    }
                    for &(attr, on_lbl, _) in PAIRED_ATTRS_OPEN.iter() {
                        if !style_flag_get(s, attr) && style_flag_get(target, attr) {
                            open_pending.push(CodeChunk {
                                text: on_lbl.to_string(),
                                kind: CodeKind::Format,
                                pos: anchor_pos,
                                break_after: false,
                                style_before: s,
                                action: CodeAction::PendingAttr { attr, is_on: true },
                                base_idx: None,
                            });
                            style_flag_set(&mut s, attr, true);
                        }
                    }

                    let mut close_pending: Vec<CodeChunk> = Vec::new();
                    let mut c = target;
                    for &(attr, _, off_lbl) in PAIRED_ATTRS_OPEN.iter().rev() {
                        if style_flag_get(c, attr) && !style_flag_get(anchor_style, attr) {
                            close_pending.push(CodeChunk {
                                text: off_lbl.to_string(),
                                kind: CodeKind::Format,
                                pos: anchor_pos,
                                break_after: false,
                                style_before: c,
                                action: CodeAction::PendingAttr { attr, is_on: false },
                                base_idx: None,
                            });
                            style_flag_set(&mut c, attr, false);
                        }
                    }
                    if close_pending.is_empty() && chunks[ai].kind == CodeKind::Text {
                        let c_font = c.font.unwrap_or(bf);
                        let c_size = c.size.unwrap_or(bs);
                        let a_font = anchor_style.font.unwrap_or(bf);
                        let a_size = anchor_style.size.unwrap_or(bs);
                        if c_font != a_font || c_size != a_size {
                            close_pending.push(CodeChunk {
                                text: format!(
                                    "[Font:{} {}pt]",
                                    theme::URW_FACES[a_font.min(theme::URW_FACES.len() - 1)]
                                        .wp_name,
                                    a_size
                                ),
                                kind: CodeKind::Format,
                                pos: anchor_pos,
                                break_after: false,
                                style_before: c,
                                action: CodeAction::PendingAttr {
                                    attr: model::StyleAttr::FontAndSize,
                                    is_on: false,
                                },
                                base_idx: None,
                            });
                            c.font = anchor_style.font;
                            c.size = anchor_style.size;
                        }
                        if c.color != anchor_style.color {
                            close_pending.push(CodeChunk {
                                text: format!("[Color:{}]", anchor_style.color.name()),
                                kind: CodeKind::Format,
                                pos: anchor_pos,
                                break_after: false,
                                style_before: c,
                                action: CodeAction::PendingAttr {
                                    attr: model::StyleAttr::Color,
                                    is_on: false,
                                },
                                base_idx: None,
                            });
                        }
                    }

                    let open_len = open_pending.len();
                    let mut splice = open_pending;
                    splice.extend(close_pending);
                    chunks.splice(ai..ai, splice);
                    cursor_idx = Some(ai + open_len);
                }
            }
        }
        (chunks, cursor_idx)
    }

    #[cfg(test)]
    fn collect_code_chunks(&self) -> Vec<CodeChunk> {
        self.build_reveal_chunks().0
    }

    fn step_reveal_cursor(&mut self, dir: i32) {
        let (chunks, cur_opt) = self.build_reveal_chunks();
        let Some(cur) = cur_opt else {
            return;
        };
        if dir > 0 {
            if let Some(i) = (cur + 1..chunks.len()).find(|&idx| chunks[idx].is_nav_stop()) {
                let target = &chunks[i];
                let pos = target.pos;
                let st = target.style_before;
                let is_pending = matches!(target.action, CodeAction::PendingAttr { .. });
                let bidx = target.base_idx;
                let d = self.doc_mut();
                d.cursor = pos;
                d.block = None;
                self.sel_anchor = None;
                self.goal_col = None;
                self.typing = st;
                if is_pending {
                    self.typing_override = true;
                } else {
                    self.typing_override = false;
                    self.code_cursor = bidx;
                }
            }
        } else if dir < 0 {
            if self.typing_override {
                // Cancel empty pending pair and step left from its base anchor.
                let anchor_pos = chunks
                    .get(cur)
                    .map(|c| c.pos)
                    .unwrap_or(self.doc().cursor);
                let base_anchor = chunks[cur..]
                    .iter()
                    .find_map(|c| c.base_idx)
                    .or_else(|| self.code_cursor);
                self.typing_override = false;
                let base = self.collect_base_code_chunks();
                let start = base_anchor.unwrap_or_else(|| {
                    reveal_cursor_chunk(&base, anchor_pos).unwrap_or(0)
                });
                if let Some(i) = (0..start).rev().find(|&idx| base[idx].is_nav_stop()) {
                    let target = &base[i];
                    let pos = target.pos;
                    let st = target.style_before;
                    let d = self.doc_mut();
                    d.cursor = pos;
                    d.block = None;
                    self.sel_anchor = None;
                    self.goal_col = None;
                    self.typing = st;
                    self.code_cursor = Some(i);
                } else {
                    self.sync_typing();
                }
            } else if let Some(i) = (0..cur).rev().find(|&idx| chunks[idx].is_nav_stop()) {
                let target = &chunks[i];
                let pos = target.pos;
                let st = target.style_before;
                let bidx = target.base_idx;
                let d = self.doc_mut();
                d.cursor = pos;
                d.block = None;
                self.sel_anchor = None;
                self.goal_col = None;
                self.typing = st;
                self.typing_override = false;
                self.code_cursor = bidx;
            }
        }
    }

    fn delete_reveal_code(&mut self, forward: bool) -> RevealDelResult {
        let (chunks, cur_opt) = self.build_reveal_chunks();
        let Some(cur) = cur_opt else {
            return RevealDelResult::NotCode;
        };
        let Some(target_idx) = (if forward { Some(cur) } else { cur.checked_sub(1) }) else {
            return RevealDelResult::Blocked;
        };
        let Some(chunk) = chunks.get(target_idx) else {
            return RevealDelResult::NotCode;
        };
        let action = chunk.action;
        let pos = chunk.pos;
        match action {
            CodeAction::PendingAttr { attr, .. } => {
                let anchor_style = chunks[cur..]
                    .iter()
                    .find(|c| c.base_idx.is_some())
                    .map(|c| c.style_before)
                    .unwrap_or_else(|| self.doc().style_at_cursor());
                match attr {
                    model::StyleAttr::FontAndSize => {
                        self.typing.font = anchor_style.font;
                        self.typing.size = anchor_style.size;
                    }
                    model::StyleAttr::Color => {
                        self.typing.color = anchor_style.color;
                    }
                    flag => {
                        style_flag_set(&mut self.typing, flag, style_flag_get(anchor_style, flag));
                    }
                }
                self.after_typing_style_changed();
                RevealDelResult::Deleted
            }
            CodeAction::InlineAttr { attr, is_on } => {
                self.doc_mut().begin_action();
                if self.doc_mut().delete_inline_attr_code(pos, attr, is_on) {
                    self.sync_typing();
                    RevealDelResult::Deleted
                } else {
                    RevealDelResult::NotCode
                }
            }
            CodeAction::ParaPageBreak
            | CodeAction::ParaColBreak
            | CodeAction::ParaSection
            | CodeAction::ParaCenterPage
            | CodeAction::ParaKeepTogether
            | CodeAction::ParaKeepWithNext
            | CodeAction::ParaOutline
            | CodeAction::ParaStyle
            | CodeAction::ParaAlign
            | CodeAction::ParaIndent
            | CodeAction::ParaRightIndent
            | CodeAction::ParaDoubleIndent
            | CodeAction::ParaHanging => {
                let kind = match action {
                    CodeAction::ParaPageBreak => model::ParaCodeKind::PageBreak,
                    CodeAction::ParaColBreak => model::ParaCodeKind::ColBreak,
                    CodeAction::ParaSection => model::ParaCodeKind::Section,
                    CodeAction::ParaCenterPage => model::ParaCodeKind::CenterPage,
                    CodeAction::ParaKeepTogether => model::ParaCodeKind::KeepTogether,
                    CodeAction::ParaKeepWithNext => model::ParaCodeKind::KeepWithNext,
                    CodeAction::ParaOutline => model::ParaCodeKind::Outline,
                    CodeAction::ParaStyle => model::ParaCodeKind::StyleName,
                    CodeAction::ParaAlign => model::ParaCodeKind::Align,
                    CodeAction::ParaIndent => model::ParaCodeKind::Indent,
                    CodeAction::ParaRightIndent => model::ParaCodeKind::RightIndent,
                    CodeAction::ParaDoubleIndent => model::ParaCodeKind::DoubleIndent,
                    CodeAction::ParaHanging => model::ParaCodeKind::Hanging,
                    _ => unreachable!(),
                };
                self.doc_mut().begin_action();
                if self.doc_mut().delete_para_code(pos.p, kind) {
                    self.sync_typing();
                    RevealDelResult::Deleted
                } else {
                    RevealDelResult::NotCode
                }
            }
            CodeAction::DocBaseFont => {
                let d = self.doc_mut();
                if d.base_font != theme::DEFAULT_FONT || d.base_size != 12 {
                    d.begin_action();
                    d.base_font = theme::DEFAULT_FONT;
                    d.base_size = 12;
                    d.dirty = true;
                    self.sync_typing();
                    RevealDelResult::Deleted
                } else {
                    RevealDelResult::Blocked
                }
            }
            CodeAction::DocHeaderFooter(slot) => {
                let d = self.doc_mut();
                d.begin_action();
                match slot {
                    0 => d.header_a = model::HeaderFooter::default(),
                    1 => d.header_b = model::HeaderFooter::default(),
                    2 => d.footer_a = model::HeaderFooter::default(),
                    _ => d.footer_b = model::HeaderFooter::default(),
                }
                d.dirty = true;
                self.sync_typing();
                RevealDelResult::Deleted
            }
            CodeAction::DocPageNum => {
                let d = self.doc_mut();
                d.begin_action();
                d.page_numbering = model::PageNumbering::default();
                d.dirty = true;
                self.sync_typing();
                RevealDelResult::Deleted
            }
            CodeAction::DocTabs => {
                let d = self.doc_mut();
                d.begin_action();
                d.tab_stops = model::default_tab_stops();
                d.dirty = true;
                self.sync_typing();
                RevealDelResult::Deleted
            }
            CodeAction::DocColumns => {
                let d = self.doc_mut();
                d.begin_action();
                d.columns = 1;
                d.column_rule = false;
                d.dirty = true;
                self.sync_typing();
                RevealDelResult::Deleted
            }
            CodeAction::DocHyphenation => {
                let d = self.doc_mut();
                d.begin_action();
                d.hyphenation = false;
                d.dirty = true;
                self.sync_typing();
                RevealDelResult::Deleted
            }
            CodeAction::CellEnd if forward => RevealDelResult::Blocked,
            CodeAction::None if !forward => RevealDelResult::Blocked,
            CodeAction::None => RevealDelResult::Blocked,
            CodeAction::Char | CodeAction::HardReturn | CodeAction::CellEnd | CodeAction::Footnote(_) | CodeAction::Endnote(_) => {
                RevealDelResult::NotCode
            }
        }
    }

    fn apply_code_click(&mut self, idx: usize) -> Option<CodeAction> {
        let (chunks, _) = self.build_reveal_chunks();
        let raw = chunks.get(idx)?;
        if raw.kind == CodeKind::DocHeader {
            self.code_cursor = raw.base_idx;
            self.typing_override = false;
            return Some(raw.action);
        }
        let target_idx = if raw.is_nav_stop() {
            idx
        } else {
            (idx..chunks.len()).find(|&i| chunks[i].is_nav_stop())?
        };
        let chunk = &chunks[target_idx];
        let action = chunk.action;
        let pos = chunk.pos;
        let st = chunk.style_before;
        if matches!(action, CodeAction::PendingAttr { .. }) {
            let anchor = chunks[target_idx..].iter().find(|c| c.base_idx.is_some());
            let (anchor_style, anchor_bidx) = anchor
                .map(|c| (c.style_before, c.base_idx))
                .unwrap_or_else(|| (self.doc().style_at_pos(pos), None));
            let bf = self.doc().base_font;
            let bs = self.doc().base_size;
            let d = self.doc_mut();
            d.cursor = pos;
            d.block = None;
            self.sel_anchor = None;
            self.goal_col = None;
            self.typing = st;
            self.code_cursor = anchor_bidx;
            self.typing_override = !effective_style_eq(st, anchor_style, bf, bs);
        } else {
            let bidx = chunk.base_idx;
            let d = self.doc_mut();
            d.cursor = pos;
            d.block = None;
            self.sel_anchor = None;
            self.goal_col = None;
            self.typing = st;
            self.typing_override = false;
            self.code_cursor = bidx;
        }
        Some(action)
    }

    fn apply_code_double_click(&mut self, idx: usize, ctx: &egui::Context) {
        let Some(action) = self.apply_code_click(idx) else {
            return;
        };
        match action {
            CodeAction::DocBaseFont
            | CodeAction::InlineAttr {
                attr: model::StyleAttr::FontAndSize,
                ..
            }
            | CodeAction::PendingAttr {
                attr: model::StyleAttr::FontAndSize,
                ..
            } => self.open_fonts(),
            CodeAction::DocHeaderFooter(slot) => {
                self.overlay = Overlay::HeaderFooter(HeaderFooterState {
                    slot: slot as usize,
                    sel: 0,
                    snap_taken: false,
                });
            }
            CodeAction::DocPageNum => self.exec(Cmd::PageNumbering, ctx),
            CodeAction::DocTabs => self.exec(Cmd::TabSet, ctx),
            CodeAction::DocColumns => self.exec(Cmd::Columns, ctx),
            CodeAction::DocHyphenation => self.exec(Cmd::AutoHyphenation, ctx),
            CodeAction::ParaStyle => self.exec(Cmd::Styles, ctx),
            CodeAction::ParaSection => self.exec(Cmd::SectionLayout, ctx),
            CodeAction::ParaAlign
            | CodeAction::ParaIndent
            | CodeAction::ParaRightIndent
            | CodeAction::ParaDoubleIndent
            | CodeAction::ParaHanging
            | CodeAction::ParaKeepTogether
            | CodeAction::ParaKeepWithNext
            | CodeAction::ParaCenterPage => self.exec(Cmd::ParagraphFormat, ctx),
            CodeAction::InlineAttr {
                attr: model::StyleAttr::Color,
                ..
            }
            | CodeAction::PendingAttr {
                attr: model::StyleAttr::Color,
                ..
            } => self.exec(Cmd::PrintColor, ctx),
            CodeAction::Footnote(fid) => self.open_footnote_edit(Some(fid)),
            CodeAction::Endnote(eid) => self.open_endnote_edit(Some(eid)),
            _ => {}
        }
    }

    fn layout_code_chunks(
        &self,
        ctx: &egui::Context,
        geo: &Geo,
        m: &Metrics,
        chunks: &[CodeChunk],
        cursor_idx: Option<usize>,
    ) -> CodesLayout {
        let h = self.codes_height(geo);
        let ruler_h = (m.cell_h + 2.0).round();
        let pane = Rect::from_min_max(
            Pos2::new(geo.screen.left(), geo.text.bottom() - h),
            Pos2::new(geo.screen.right(), geo.text.bottom()),
        );
        let body = Rect::from_min_max(
            Pos2::new(pane.left(), (pane.top() + ruler_h).min(pane.bottom())),
            pane.max,
        );
        let font_sz = (m.size * 0.72).max(9.0);
        let font = FontId::new(font_sz, theme::mono_family(Style::default()));
        let code_font = FontId::new(
            font_sz,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        );
        let line_h = (m.cell_h * 0.90).max(15.0);
        let line_step = line_h + 6.0;
        let pad_x = 12.0;
        let left = body.left() + pad_x;
        let right = (body.right() - pad_x - 8.0).max(left + 40.0);
        let avail_w = right - left;
        let pill_pad = 5.0;
        let code_gap = 4.0;

        let mut widths = Vec::with_capacity(chunks.len());
        ctx.fonts(|f| {
            for chunk in chunks {
                let fid = if chunk.kind == CodeKind::Format {
                    &code_font
                } else {
                    &font
                };
                let text_w = f
                    .layout_no_wrap(chunk.text.clone(), fid.clone(), Color32::WHITE)
                    .size()
                    .x;
                let extra = if chunk.is_code() { pill_pad * 2.0 } else { 0.0 };
                widths.push(text_w + extra);
            }
        });

        struct PlacedItem {
            row: usize,
            x: f32,
            w: f32,
            idx: usize,
        }
        let mut items: Vec<PlacedItem> = Vec::with_capacity(chunks.len());
        let mut row = 0usize;
        let mut x = left;
        let mut prev_placed_code = false;
        let mut prev_was_word = false;
        let mut last_header_row: Option<usize> = None;

        for i in 0..chunks.len() {
            let chunk = &chunks[i];
            let w = widths[i];
            let is_space = chunk.kind == CodeKind::Text && chunk.text == " ";
            let is_word = chunk.kind == CodeKind::Text && !is_space;

            if is_space && x > left && x + w > right && Some(i) != cursor_idx {
                row += 1;
                x = left;
                prev_placed_code = false;
                prev_was_word = false;
                continue;
            }

            let gap = if x > left && (chunk.is_code() || prev_placed_code) {
                code_gap
            } else {
                0.0
            };

            if is_word && !prev_was_word && x > left {
                let mut word_w = 0.0;
                let mut j = i;
                while j < chunks.len()
                    && chunks[j].kind == CodeKind::Text
                    && chunks[j].text != " "
                {
                    word_w += widths[j];
                    j += 1;
                }
                if word_w <= avail_w && x + gap + word_w > right {
                    row += 1;
                    x = left;
                    prev_placed_code = false;
                }
            } else if x > left && x + gap + w > right {
                row += 1;
                x = left;
                prev_placed_code = false;
            }

            let gap = if x > left && (chunk.is_code() || prev_placed_code) {
                code_gap
            } else {
                0.0
            };
            x += gap;
            items.push(PlacedItem {
                row,
                x,
                w,
                idx: i,
            });
            if chunk.kind == CodeKind::DocHeader {
                last_header_row = Some(row);
            }
            x += w;
            prev_placed_code = chunk.is_code();
            prev_was_word = is_word;

            if chunk.break_after && i + 1 < chunks.len() {
                row += 1;
                x = left;
                prev_placed_code = false;
                prev_was_word = false;
            }
        }

        let total_rows = items.last().map(|it| it.row + 1).unwrap_or(1);
        let cursor_row = cursor_idx
            .and_then(|ci| items.iter().find(|it| it.idx == ci).map(|it| it.row))
            .unwrap_or(0);
        let header_extra_full = if last_header_row.is_some() { 4.0 } else { 0.0 };
        let visible_rows_base = (((body.height() - 10.0) / line_step).floor() as usize).max(1);
        let mut scroll_row = if cursor_row < visible_rows_base {
            0
        } else {
            cursor_row
                .saturating_sub(visible_rows_base / 2)
                .min(total_rows.saturating_sub(visible_rows_base))
        };
        let header_extra = if scroll_row == 0 { header_extra_full } else { 0.0 };
        let visible_rows =
            (((body.height() - 10.0 - header_extra) / line_step).floor() as usize).max(1);
        if cursor_row >= scroll_row + visible_rows {
            scroll_row = cursor_row
                .saturating_sub(visible_rows / 2)
                .min(total_rows.saturating_sub(visible_rows));
        }
        let header_extra = if scroll_row == 0 { header_extra_full } else { 0.0 };

        let mut placed = Vec::new();
        for it in items {
            if it.row < scroll_row || it.row >= scroll_row + visible_rows {
                continue;
            }
            let extra = if scroll_row == 0
                && last_header_row.map(|hr| it.row > hr).unwrap_or(false)
            {
                header_extra
            } else {
                0.0
            };
            let y = body.top() + 7.0 + (it.row - scroll_row) as f32 * line_step + extra;
            placed.push((
                Rect::from_min_size(Pos2::new(it.x, y), Vec2::new(it.w, line_h)),
                it.idx,
            ));
        }

        let doc_header_divider_y = if scroll_row == 0 {
            last_header_row.map(|hr| body.top() + 7.0 + hr as f32 * line_step + line_h + 5.0)
        } else {
            None
        };

        CodesLayout {
            pane,
            ruler_h,
            font,
            code_font,
            placed,
            cursor_idx,
            doc_header_divider_y,
            scroll_row,
            visible_rows,
            total_rows,
        }
    }

    fn code_chunk_at(&self, ctx: &egui::Context, pos: Pos2, geo: &Geo, m: &Metrics) -> Option<usize> {
        let h = self.codes_height(geo);
        if h <= 0.0 {
            return None;
        }
        let (chunks, cursor_idx) = self.build_reveal_chunks();
        let layout = self.layout_code_chunks(ctx, geo, m, &chunks, cursor_idx);
        let body_top = layout.pane.top() + layout.ruler_h;
        if pos.y < body_top {
            return None;
        }
        for &(rect, idx) in &layout.placed {
            if rect.contains(pos) {
                return Some(idx);
            }
        }
        let mut row_first: Option<(f32, usize)> = None;
        let mut row_last: Option<(f32, usize)> = None;
        for &(rect, idx) in &layout.placed {
            if pos.y >= rect.top() - 3.0 && pos.y <= rect.bottom() + 3.0 {
                if row_first.map(|(x, _)| rect.left() < x).unwrap_or(true) {
                    row_first = Some((rect.left(), idx));
                }
                if row_last.map(|(x, _)| rect.right() > x).unwrap_or(true) {
                    row_last = Some((rect.right(), idx));
                }
            }
        }
        if let Some((x, idx)) = row_first {
            if pos.x < x {
                return Some(idx);
            }
        }
        row_last.map(|(_, idx)| idx)
    }

    fn draw_codes(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        let doc = self.doc();
        if self.codes_height(geo) <= 0.0 {
            return;
        }
        let (chunks, cursor_idx) = self.build_reveal_chunks();
        let layout = self.layout_code_chunks(painter.ctx(), geo, m, &chunks, cursor_idx);
        let pane = layout.pane;
        let ruler = Rect::from_min_size(pane.min, Vec2::new(pane.width(), layout.ruler_h));
        let body = Rect::from_min_max(Pos2::new(pane.left(), ruler.bottom()), pane.max);

        // Classic WordPerfect light-grey Reveal Codes divider ruler bar.
        painter.rect_filled(ruler, 0.0, pal.ui_bg);
        painter.line_segment(
            [
                Pos2::new(ruler.left(), ruler.top() + 0.5),
                Pos2::new(ruler.right(), ruler.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_border),
        );
        painter.line_segment(
            [
                Pos2::new(ruler.left(), ruler.top() + 1.5),
                Pos2::new(ruler.right(), ruler.top() + 1.5),
            ],
            Stroke::new(1.0_f32, pal.ui_hi),
        );
        painter.line_segment(
            [
                Pos2::new(ruler.left(), ruler.bottom() - 0.5),
                Pos2::new(ruler.right(), ruler.bottom() - 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_border),
        );

        let label_font = FontId::new(
            (m.size * 0.68).max(9.0),
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        );
        let label_galley = painter.layout_no_wrap(
            "REVEAL CODES".to_owned(),
            label_font,
            pal.ui_bright,
        );
        let label_right = geo.text_left + label_galley.size().x + 12.0;
        painter.galley(
            Pos2::new(geo.text_left, ruler.center().y - label_galley.size().y * 0.5),
            label_galley,
            pal.ui_bright,
        );

        let hint_font = FontId::new(
            (m.size * 0.64).max(8.5),
            theme::mono_family(Style::default()),
        );
        let hint_galley = painter.layout_no_wrap("Alt+F3".to_owned(), hint_font.clone(), pal.ui_dim);
        let hint_left = ruler.right() - 10.0 - hint_galley.size().x;
        let show_hint = hint_left > label_right + 40.0;
        if show_hint {
            painter.galley(
                Pos2::new(hint_left, ruler.center().y - hint_galley.size().y * 0.5),
                hint_galley,
                pal.ui_dim,
            );
        }

        // Classic subtle margin & tab-stop ticks along the writing column.
        let tick_left = label_right.max(geo.text_x);
        let tick_right = (geo.text_x + geo.content_cols as f32 * m.char_w)
            .min(if show_hint { hint_left - 12.0 } else { ruler.right() - 8.0 });
        if tick_right > tick_left + 16.0 {
            let tick_font = FontId::new((m.size * 0.64).max(8.5), theme::mono_family(Style::default()));
            for col in (0..=geo.content_cols).step_by(5) {
                let tx = geo.text_x + col as f32 * m.char_w;
                if tx < tick_left || tx > tick_right {
                    continue;
                }
                let tick_h = if col % 10 == 0 { 6.0 } else { 3.0 };
                painter.line_segment(
                    [
                        Pos2::new(tx, ruler.bottom() - tick_h - 1.0),
                        Pos2::new(tx, ruler.bottom() - 1.0),
                    ],
                    Stroke::new(1.0_f32, pal.ui_dim),
                );
            }
            if geo.text_x >= tick_left && geo.text_x <= tick_right {
                painter.text(
                    Pos2::new(geo.text_x, ruler.center().y - 1.0),
                    Align2::LEFT_CENTER,
                    "[",
                    tick_font.clone(),
                    pal.ui_fg,
                );
            }
            let r_edge = geo.text_x + geo.content_cols as f32 * m.char_w;
            if r_edge >= tick_left && r_edge <= tick_right {
                painter.text(
                    Pos2::new(r_edge, ruler.center().y - 1.0),
                    Align2::RIGHT_CENTER,
                    "]",
                    tick_font.clone(),
                    pal.ui_fg,
                );
            }
            for stop in &doc.tab_stops {
                let col = (stop.pos_in * 10.0).round();
                let sx = geo.text_x + col * m.char_w;
                if sx >= tick_left && sx <= tick_right {
                    painter.text(
                        Pos2::new(sx, ruler.center().y - 1.0),
                        Align2::CENTER_CENTER,
                        "^",
                        tick_font.clone(),
                        pal.ui_hotkey,
                    );
                }
            }
        }

        // Distinct deep pane background beneath the ruler bar.
        painter.rect_filled(body, 0.0, pal.codes_bg);
        let body_painter = painter.with_clip_rect(body);
        if let Some(dy) = layout.doc_header_divider_y {
            body_painter.line_segment(
                [
                    Pos2::new(body.left() + 10.0, dy),
                    Pos2::new(body.right() - 10.0, dy),
                ],
                Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(pal.dim.r(), pal.dim.g(), pal.dim.b(), 70),
                ),
            );
        }

        let struct_fill =
            Color32::from_rgba_unmultiplied(pal.ui_bg.r(), pal.ui_bg.g(), pal.ui_bg.b(), 44);
        let struct_border =
            Color32::from_rgba_unmultiplied(pal.dim.r(), pal.dim.g(), pal.dim.b(), 145);
        let hdr_fill =
            Color32::from_rgba_unmultiplied(pal.ui_bg.r(), pal.ui_bg.g(), pal.ui_bg.b(), 28);
        let hdr_border =
            Color32::from_rgba_unmultiplied(pal.dim.r(), pal.dim.g(), pal.dim.b(), 110);

        for (rect, idx) in layout.placed {
            let chunk = &chunks[idx];
            if Some(idx) == layout.cursor_idx {
                body_painter.rect_filled(rect, 1.0, pal.bright);
                body_painter.line_segment(
                    [
                        Pos2::new(rect.left() - 1.0, rect.top() - 1.0),
                        Pos2::new(rect.left() - 1.0, rect.bottom() + 1.0),
                    ],
                    Stroke::new(2.0_f32, pal.ui_hotkey),
                );
                body_painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    &chunk.text,
                    if chunk.is_code() {
                        layout.code_font.clone()
                    } else {
                        layout.font.clone()
                    },
                    pal.codes_bg,
                );
            } else {
                match chunk.kind {
                    CodeKind::Format => {
                        let is_pending = matches!(chunk.action, CodeAction::PendingAttr { .. });
                        let (fill, border_col, txt_col) = if is_pending {
                            (pal.ui_hi, pal.ui_hotkey, pal.ui_bright)
                        } else {
                            (pal.ui_bg, pal.ui_border, pal.ui_fg)
                        };
                        body_painter.rect_filled(rect, 2.0, fill);
                        body_painter.rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(1.0_f32, border_col),
                            egui::StrokeKind::Inside,
                        );
                        body_painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            &chunk.text,
                            layout.code_font.clone(),
                            txt_col,
                        );
                    }
                    CodeKind::Structural => {
                        body_painter.rect_filled(rect, 2.0, struct_fill);
                        body_painter.rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(1.0_f32, struct_border),
                            egui::StrokeKind::Inside,
                        );
                        body_painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            &chunk.text,
                            layout.font.clone(),
                            pal.dim,
                        );
                    }
                    CodeKind::DocHeader => {
                        body_painter.rect_filled(rect, 2.0, hdr_fill);
                        body_painter.rect_stroke(
                            rect,
                            2.0,
                            Stroke::new(1.0_f32, hdr_border),
                            egui::StrokeKind::Inside,
                        );
                        body_painter.text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            &chunk.text,
                            layout.font.clone(),
                            pal.dim,
                        );
                    }
                    CodeKind::Text => {
                        body_painter.text(
                            Pos2::new(rect.left(), rect.center().y),
                            Align2::LEFT_CENTER,
                            &chunk.text,
                            layout.font.clone(),
                            pal.fg,
                        );
                    }
                }
            }
        }

        if layout.total_rows > layout.visible_rows {
            let track = Rect::from_min_max(
                Pos2::new(body.right() - 6.0, body.top() + 6.0),
                Pos2::new(body.right() - 3.0, body.bottom() - 6.0),
            );
            body_painter.rect_filled(
                track,
                1.5,
                Color32::from_rgba_unmultiplied(pal.dim.r(), pal.dim.g(), pal.dim.b(), 45),
            );
            let frac = layout.visible_rows as f32 / layout.total_rows as f32;
            let thumb_h = (track.height() * frac).max(16.0);
            let max_scroll = layout.total_rows.saturating_sub(layout.visible_rows) as f32;
            let y = track.top()
                + (track.height() - thumb_h) * (layout.scroll_row as f32 / max_scroll.max(1.0));
            body_painter.rect_filled(
                Rect::from_min_size(Pos2::new(track.left(), y), Vec2::new(track.width(), thumb_h)),
                1.5,
                Color32::from_rgba_unmultiplied(pal.dim.r(), pal.dim.g(), pal.dim.b(), 165),
            );
        }
    }

    fn draw_status(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        let doc = self.doc();
        let cursor_line = line_for_pos(doc, &self.lines, geo.content_cols, doc.cursor);
        let (page, page_start) = self.printed_page_info(cursor_line);
        let line = &self.lines[cursor_line];
        let col = match line.kind {
            VLineKind::Text { start, end } => {
                let p = &doc.paras[line.para];
                let eff_ind = doc.display_indent(line.para);
                let ind = if start == 0 {
                    eff_ind
                } else {
                    eff_ind.saturating_add(p.hanging)
                } as usize;
                if p.chars[start..end.min(p.chars.len())].iter().any(|c| c.c == '\t') {
                    let tlay = model::layout_line_cells(&p.chars, start, end, ind, &doc.tab_stops);
                    let rel = doc.cursor.c.saturating_sub(start);
                    tlay.char_cols.get(rel).copied().unwrap_or(tlay.end_col)
                } else {
                    doc.cursor.c.saturating_sub(start) + ind
                }
            }
            VLineKind::TableRow { .. } => {
                if let Some(table) = doc.paras[line.para].table.as_ref() {
                    let col_chars = table_col_chars(table, geo.content_cols);
                    let offsets = table_col_offsets(&col_chars);
                    let (cx, cw, inner_w) =
                        offsets.get(doc.cursor.col).copied().unwrap_or((1, 4, 4));
                    let cell = &table.rows[doc.cursor.row][doc.cursor.col];
                    let ranges = crate::model::wrap_cell_ranges(&cell.chars, inner_w);
                    let sub = subline_for_cell_offset(&ranges, doc.cursor.c);
                    let (start, end) = ranges.get(sub).copied().unwrap_or((0, 0));
                    let align_off = cell_align_offset(cell.align, inner_w, end - start);
                    cx + cell_pad(cw) + align_off + doc.cursor.c.saturating_sub(start)
                } else {
                    0
                }
            }
            _ => 0,
        };
        let status_rect = Rect::from_min_size(
            Pos2::new(geo.screen.left(), geo.status_y),
            Vec2::new(geo.screen.width(), geo.status_h),
        );
        painter.rect_filled(status_rect, 0.0, pal.ui_bg);
        painter.line_segment(
            [
                Pos2::new(status_rect.left(), status_rect.top() + 0.5),
                Pos2::new(status_rect.right(), status_rect.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_border),
        );
        painter.line_segment(
            [
                Pos2::new(status_rect.left(), status_rect.top() + 1.5),
                Pos2::new(status_rect.right(), status_rect.top() + 1.5),
            ],
            Stroke::new(1.0_f32, pal.ui_hi),
        );

        let ln_in = 1.0 + (cursor_line - page_start) as f32 / 6.0;
        let pos_in = 1.0 + col as f32 / 10.0;
        let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
        let text = format!(
            "Doc {}  Pg {}  Ln {}  Pos {}",
            self.active + 1,
            page,
            inches(ln_in),
            inches(pos_in)
        );
        let status_right = geo.screen.right() - 10.0;
        let status_text_w = text.chars().count() as f32 * m.char_w;
        let status_left = status_right - status_text_w;
        let sep_x = status_left - 12.0;
        if sep_x > geo.text_left + 40.0 {
            painter.line_segment(
                [
                    Pos2::new(sep_x, status_rect.top() + 4.0),
                    Pos2::new(sep_x, status_rect.bottom() - 4.0),
                ],
                Stroke::new(1.0_f32, pal.ui_border),
            );
            painter.line_segment(
                [
                    Pos2::new(sep_x + 1.0, status_rect.top() + 4.0),
                    Pos2::new(sep_x + 1.0, status_rect.bottom() - 4.0),
                ],
                Stroke::new(1.0_f32, pal.ui_hi),
            );
        }
        paint_cells(
            painter,
            status_left,
            geo.status_y + 2.0 + m.ui_dy,
            &text,
            &font,
            pal.ui_bright,
            m.char_w,
        );
        let mut flags: Vec<String> = Vec::new();
        if self.typeover {
            flags.push("Typeover".to_string());
        }
        let eff_font = self.typing.font.unwrap_or(doc.base_font);
        if eff_font != doc.base_font {
            flags.push(
                theme::URW_FACES[eff_font.min(theme::URW_FACES.len() - 1)]
                    .wp_name
                    .to_string(),
            );
        }
        let eff_size = self.typing.size.unwrap_or(doc.base_size);
        if eff_size != doc.base_size {
            flags.push(format!("{}pt", eff_size));
        }
        if self.typing.bold {
            flags.push("Bold".to_string());
        }
        if self.typing.underline {
            flags.push("Underline".to_string());
        }
        if self.typing.italic {
            flags.push("Italic".to_string());
        }
        if self.typing.superscript {
            flags.push("Super".to_string());
        }
        if self.typing.subscript {
            flags.push("Sub".to_string());
        }
        if self.typing.strikeout {
            flags.push("Strike".to_string());
        }
        if self.typing.small_caps {
            flags.push("SmCap".to_string());
        }
        if self.typing.double_underline {
            flags.push("DblUnd".to_string());
        }
        if self.typing.redline {
            flags.push("Redln".to_string());
        }
        if self.typing.color != model::PrintColor::Default {
            flags.push(self.typing.color.name().to_string());
        }
        if doc.hyphenation {
            flags.push("Hyph".to_string());
        }
        if doc.paras.get(doc.cursor.p).is_some_and(|p| p.keep_together) {
            flags.push("Keep".to_string());
        }
        if doc.paras.get(doc.cursor.p).is_some_and(|p| p.center_page) {
            flags.push("CtrPg".to_string());
        }
        let cur_align = if let Some(t) = doc.current_table() {
            t.rows
                .get(doc.cursor.row)
                .and_then(|r| r.get(doc.cursor.col))
                .map(|c| c.align)
                .unwrap_or(Align::Left)
        } else {
            doc.paras
                .get(doc.cursor.p)
                .map(|p| p.align)
                .unwrap_or(Align::Left)
        };
        if cur_align == Align::Full {
            flags.push("Justify".to_string());
        }
        if doc.has_block() {
            flags.push("Block".to_string());
        }
        if doc.columns > 1 {
            flags.push(format!("Cols {}", doc.columns.clamp(1, 4)));
        }
        if doc
            .paras
            .get(doc.cursor.p)
            .is_some_and(|p| p.outline > 0 && p.table.is_none())
        {
            flags.push(format!(
                "Outline {}",
                doc.paras[doc.cursor.p].outline.min(3)
            ));
        }
        if self.recording_macro.is_some() {
            flags.push("REC".to_string());
        }
        let (mut left, left_color) = if self.time < self.status_until && !self.status.is_empty() {
            (self.status.clone(), pal.ui_hotkey)
        } else if !flags.is_empty() {
            (flags.join("  "), pal.ui_sel_bg)
        } else {
            (String::new(), pal.ui_fg)
        };
        let mut color = left_color;
        if left.is_empty() {
            // A quiet, always-there clue: with the cursor in a marked word,
            // say how to fix it without a mouse.
            let (_, _, word) = current_word(doc, doc.cursor);
            let trimmed = word.trim_matches('\'');
            if self.mark_spelling
                && !trimmed.is_empty()
                && !self.ignored.contains(&trimmed.to_lowercase())
                && dict::flags(&self.dict, trimmed)
            {
                left = format!("Ctrl+F2 fixes \"{}\"", trimmed);
                color = pal.ui_dim;
            }
        }
        if left.is_empty() {
            if let Some(fid) = doc.footnote_at_cursor() {
                if let Some(fn_item) = doc.footnote_by_id(fid) {
                    let nums = doc.footnote_display_numbers();
                    let lbl = nums.get(&fid).map(|s| s.as_str()).unwrap_or("1");
                    let snippet: String = fn_item.text.chars().take(28).collect();
                    left = format!("Footnote {}: \"{}\"  (Ctrl+Shift+F to edit)", lbl, snippet);
                    color = pal.ui_dim;
                }
            }
        }
        if left.is_empty() && doc.is_in_table() {
            left = format!(
                "Cell {}  (Alt+F7 to edit)",
                model::Table::cell_address(doc.cursor.row, doc.cursor.col)
            );
            color = pal.ui_dim;
        }
        if left.is_empty() {
            if let Some(sname) = doc
                .paras
                .get(doc.cursor.p)
                .and_then(|p| p.style_name.as_deref())
            {
                left = format!("Style: {}  (Alt+F8)", sname);
                color = pal.ui_dim;
            }
        }
        if left.is_empty() {
            // Anchor the left side of the status line with the document name,
            // matching classic WordPerfect's bottom-left file label.
            left = if doc.dirty {
                format!("{} *", doc.name)
            } else {
                doc.name.clone()
            };
            color = pal.ui_fg;
        }
        if !left.is_empty() {
            // On a narrow window a long message would run into the position
            // block on the right; cut it with an ellipsis instead.
            let max_chars =
                (((sep_x - geo.text_left - 8.0) / m.char_w).floor()).max(0.0) as usize;
            if left.chars().count() > max_chars {
                left = left
                    .chars()
                    .take(max_chars.saturating_sub(3))
                    .collect::<String>();
                left.push_str("...");
            }
            paint_cells(
                painter,
                geo.text_left,
                geo.status_y + 2.0 + m.ui_dy,
                &left,
                &font,
                color,
                m.char_w,
            );
        }
    }

    fn draw_legend(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        if !self.show_legend {
            return;
        }
        let legend_rect = Rect::from_min_max(
            Pos2::new(geo.screen.left(), geo.legend_y),
            geo.screen.max,
        );
        painter.rect_filled(legend_rect, 0.0, pal.ui_bg);
        painter.line_segment(
            [
                Pos2::new(legend_rect.left(), legend_rect.top() + 0.5),
                Pos2::new(legend_rect.right(), legend_rect.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.ui_border),
        );
        let y = geo.legend_y + 5.0;
        let row1: &[(&str, &str)] = &[
            ("F1", "Cancel"),
            ("F2", "Search"),
            ("F3", "Help"),
            ("F4", "Indent"),
            ("F5", "Open"),
            ("F6", "Bold"),
            ("F7", "Exit"),
            ("F8", "Undln"),
            ("F9", "Merge"),
            ("F10", "Save"),
        ];
        let row2: &[(&str, &str)] = &[
            ("Shift+F1", "Setup"),
            ("Shift+F2", "Back"),
            ("Shift+F3", "Switch"),
            ("Shift+F5", "Date"),
            ("Shift+F6", "Center"),
            ("Shift+F7", "Preview"),
            ("Shift+F10", "Open"),
            ("Alt+=", "Menu"),
        ];
        draw_key_row(painter, geo, m, pal, row1, y, m.legend_size);
        draw_key_row(
            painter,
            geo,
            m,
            pal,
            row2,
            y + m.legend_line_h,
            m.legend_size,
        );
    }

    fn draw_menu_dropdown(
        &self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        geo: &Geo,
        m: &Metrics,
        pal: &Palette,
        acts: &mut Vec<Act>,
    ) {
        let Some(mi) = self.menu else {
            return;
        };
        let bar = Rect::from_min_size(
            geo.screen.min,
            Vec2::new(geo.screen.width(), geo.bar_h),
        );
        let bar_rects = self.menu_bar_rects(geo, m);
        let left = bar_rects
            .get(mi)
            .map(|r| r.left())
            .unwrap_or(geo.screen.left() + 4.0);
        let menu = &self.menus[mi];
        let max_avail_h = (geo.status_y - bar.bottom() - 8.0).max(120.0);
        let mm = menu_metrics(painter, m, &menu.rows, max_avail_h);
        let row_h = mm.row_h;
        let sep_h = mm.sep_h;
        let font_sz = mm.font_sz;
        let width = mm.width;
        let height = mm.height;
        let font = FontId::new(font_sz, theme::mono_family(Style::default()));
        let mut top = bar.bottom();
        if top + height > geo.status_y - 4.0 {
            top = (geo.status_y - 4.0 - height).max(bar.bottom());
        }
        let rect = Rect::from_min_size(
            Pos2::new(
                left.min(geo.screen.right() - width - 4.0)
                    .max(geo.screen.left() + 2.0),
                top,
            ),
            Vec2::new(width, height),
        );
        paint_menu_panel(painter, pal, rect);

        let mut y = rect.top() + 3.0;
        let mut click_outside = true;
        let moved = ui.input(|i| i.pointer.delta().length_sq() > 0.0);
        let mut open_anchor: Option<Rect> = None;
        for (idx, row) in menu.rows.iter().enumerate() {
            match row {
                Row::Item(it) => {
                    let r = Rect::from_min_size(
                        Pos2::new(rect.left() + 3.0, y),
                        Vec2::new(rect.width() - 6.0, row_h),
                    );
                    let active = idx == self.menu_sel;
                    paint_menu_row(
                        painter,
                        pal,
                        r,
                        &font,
                        font_sz,
                        it.label,
                        it.hotkey,
                        it.shortcut,
                        active,
                        self.menu_checked(it.cmd),
                        false,
                    );
                    let resp = ui.interact(
                        r,
                        Id::new(("menuitem", mi, idx)),
                        Sense::click(),
                    );
                    if resp.hovered() && moved {
                        if self.menu_sel != idx {
                            acts.push(Act::MenuSel(idx));
                        }
                        if self.menu_sub.is_some() {
                            acts.push(Act::MenuSub(None));
                        }
                    }
                    if resp.clicked() {
                        acts.push(Act::Cmd(it.cmd));
                        acts.push(Act::Menu(None));
                        click_outside = false;
                    }
                    y += row_h;
                }
                Row::Submenu(sm) => {
                    let r = Rect::from_min_size(
                        Pos2::new(rect.left() + 3.0, y),
                        Vec2::new(rect.width() - 6.0, row_h),
                    );
                    let active = idx == self.menu_sel;
                    paint_menu_row(
                        painter,
                        pal,
                        r,
                        &font,
                        font_sz,
                        sm.label,
                        sm.hotkey,
                        "",
                        active,
                        false,
                        true,
                    );
                    let resp = ui.interact(
                        r,
                        Id::new(("menuitem", mi, idx)),
                        Sense::click(),
                    );
                    if resp.hovered() && moved {
                        if self.menu_sel != idx {
                            acts.push(Act::MenuSel(idx));
                        }
                        if self.menu_sub != Some(idx) {
                            acts.push(Act::MenuSub(Some(idx)));
                        }
                    }
                    if resp.clicked() {
                        acts.push(Act::MenuSel(idx));
                        acts.push(Act::MenuSub(Some(idx)));
                        click_outside = false;
                    }
                    if self.menu_sub == Some(idx) {
                        open_anchor = Some(r);
                    }
                    y += row_h;
                }
                Row::Sep => {
                    paint_menu_separator(painter, pal, rect, y);
                    y += sep_h;
                }
            }
        }

        let mut sub_panel: Option<Rect> = None;
        if let Some(sub_idx) = self.menu_sub {
            if let (Some(anchor), Some(Row::Submenu(sm))) =
                (open_anchor, menu.rows.get(sub_idx))
            {
                let smm = menu_metrics(painter, m, &sm.rows, max_avail_h);
                let sw = smm.width;
                let sh = smm.height;
                let sfont_sz = smm.font_sz;
                let sfont =
                    FontId::new(sfont_sz, theme::mono_family(Style::default()));
                let mut sx = rect.right() - 2.0;
                if sx + sw > geo.screen.right() - 2.0 {
                    sx = (rect.left() - sw + 2.0).max(geo.screen.left() + 2.0);
                }
                let mut sy = anchor.top();
                if sy + sh > geo.status_y - 4.0 {
                    sy = (geo.status_y - 4.0 - sh).max(bar.bottom() + 2.0);
                }
                let sub_rect = Rect::from_min_size(
                    Pos2::new(sx, sy),
                    Vec2::new(sw, sh),
                );
                sub_panel = Some(sub_rect);
                paint_menu_panel(painter, pal, sub_rect);
                let mut cy = sub_rect.top() + 3.0;
                for (cidx, row) in sm.rows.iter().enumerate() {
                    match row {
                        Row::Item(it) => {
                            let rr = Rect::from_min_size(
                                Pos2::new(sub_rect.left() + 3.0, cy),
                                Vec2::new(sub_rect.width() - 6.0, smm.row_h),
                            );
                            let active = cidx == self.menu_sub_sel;
                            paint_menu_row(
                                painter,
                                pal,
                                rr,
                                &sfont,
                                sfont_sz,
                                it.label,
                                it.hotkey,
                                it.shortcut,
                                active,
                                self.menu_checked(it.cmd),
                                false,
                            );
                            let resp = ui.interact(
                                rr,
                                Id::new(("submenuitem", mi, sub_idx, cidx)),
                                Sense::click(),
                            );
                            if resp.hovered() && moved && self.menu_sub_sel != cidx {
                                acts.push(Act::MenuSubSel(cidx));
                            }
                            if resp.clicked() {
                                acts.push(Act::Cmd(it.cmd));
                                acts.push(Act::Menu(None));
                                click_outside = false;
                            }
                            cy += smm.row_h;
                        }
                        Row::Sep => {
                            paint_menu_separator(painter, pal, sub_rect, cy);
                            cy += smm.sep_h;
                        }
                        Row::Submenu(_) => {
                            cy += smm.row_h;
                        }
                    }
                }
            }
        }

        let pointer = ui.input(|i| i.pointer.interact_pos());
        let clicked = ui.input(|i| i.pointer.primary_clicked());
        if clicked && click_outside {
            if let Some(p) = pointer {
                let in_sub = sub_panel.is_some_and(|r| r.contains(p));
                if !rect.contains(p) && !bar.contains(p) && !in_sub {
                    acts.push(Act::Menu(None));
                }
            }
        }
    }

    fn draw_preview(
        &mut self,
        ui: &mut egui::Ui,
        painter: &egui::Painter,
        geo: &Geo,
        m: &Metrics,
        pal: &Palette,
        acts: &mut Vec<Act>,
    ) {
        let Some(prev) = &self.preview else {
            return;
        };
        let page = match &self.overlay {
            Overlay::Preview(p) => *p,
            Overlay::Print(st) => st.origin_preview.unwrap_or(0),
            _ => 0,
        };
        painter.rect_filled(geo.screen, 0.0, Color32::from_rgb(28, 28, 34));
        let top_y = geo.screen.top() + 3.0;
        let btn_h = ui_btn_h(m);
        let area = Rect::from_min_max(
            Pos2::new(geo.screen.left(), top_y + btn_h + 4.0),
            Pos2::new(geo.screen.right(), geo.screen.bottom() - btn_h - 12.0),
        );
        preview::draw(
            ui.ctx(),
            painter,
            prev,
            page,
            area,
            pal,
            self.preview_zoom,
            self.preview_scroll,
        );
        self.preview_scroll_max = preview::scroll_max(prev, area, self.preview_zoom);
        let zoom_label = match self.preview_zoom {
            0 => "Full page",
            2 => "Fit width",
            _ => "100%",
        };
        let close_w = ui_button_width(painter, m, "Esc", "close");
        if draw_dark_button(
            ui,
            painter,
            m,
            geo.screen.left() + 8.0,
            top_y,
            close_w,
            "Esc",
            "close",
            false,
            "preview-close",
        ) {
            acts.push(Act::OverlayClose);
        }
        let pdf_w = ui_button_width(painter, m, "E", "Save PDF");
        let print_w = ui_button_width(painter, m, "P", "Print");
        let pdf_x = geo.screen.right() - 8.0 - pdf_w;
        let print_x = pdf_x - UI_BTN_GAP - print_w;
        if draw_dark_button(
            ui,
            painter,
            m,
            pdf_x,
            top_y,
            pdf_w,
            "E",
            "Save PDF",
            false,
            "preview-pdf",
        ) {
            acts.push(Act::Cmd(Cmd::PrintPdf));
        }
        if draw_dark_button(
            ui,
            painter,
            m,
            print_x,
            top_y,
            print_w,
            "P",
            "Print",
            false,
            "preview-print",
        ) {
            acts.push(Act::PrintFromPreview(page));
        }
        let title_left = geo.screen.left() + 8.0 + close_w + 12.0;
        let title_right = print_x - 12.0;
        if title_right > title_left + 40.0 {
            let label = if title_right - title_left >= 470.0 {
                format!(
                    "PRINT PREVIEW   {}   Page {} of {}   {}",
                    prev.title,
                    page + 1,
                    prev.pages.len(),
                    zoom_label
                )
            } else {
                format!(
                    "Page {} of {}   {}",
                    page + 1,
                    prev.pages.len(),
                    zoom_label
                )
            };
            let galley = fitted_galley(
                painter,
                &label,
                theme::mono_family(Style::default()),
                ui_text_size(m),
                title_right - title_left,
                Color32::from_rgb(210, 210, 210),
            );
            painter.galley(
                Pos2::new(
                    title_left + (title_right - title_left - galley.size().x) * 0.5,
                    top_y + btn_h * 0.5 - galley.size().y * 0.5,
                ),
                galley,
                Color32::from_rgb(210, 210, 210),
            );
        }
        let bottom_y = geo.screen.bottom() - btn_h - 4.0;
        let zoom_w = ui_button_width(painter, m, "", "100%");
        let zoom_gap = UI_BTN_GAP;
        let zoom_total = zoom_w * 3.0 + zoom_gap * 2.0;
        let zoom_x0 = geo.screen.center().x - zoom_total * 0.5;
        for (i, label) in ["Full", "100%", "Fit"].iter().enumerate() {
            let r_x = zoom_x0 + i as f32 * (zoom_w + zoom_gap);
            let active = self.preview_zoom as usize == i;
            if draw_dark_button(
                ui,
                painter,
                m,
                r_x,
                bottom_y,
                zoom_w,
                "",
                label,
                active,
                ("previewzoom", i),
            ) {
                acts.push(Act::PreviewZoom(i as u8));
            }
        }
        let prev_w = ui_button_width(painter, m, "PgUp", "<");
        let next_w = ui_button_width(painter, m, "PgDn", ">");
        let prev_x = zoom_x0 - 16.0 - prev_w;
        let next_x = zoom_x0 + zoom_total + 16.0;
        if draw_dark_button(
            ui,
            painter,
            m,
            prev_x,
            bottom_y,
            prev_w,
            "PgUp",
            "<",
            false,
            ("previewpage", -1),
        ) {
            acts.push(Act::PreviewPage(-1));
        }
        if draw_dark_button(
            ui,
            painter,
            m,
            next_x,
            bottom_y,
            next_w,
            "PgDn",
            ">",
            false,
            ("previewpage", 1),
        ) {
            acts.push(Act::PreviewPage(1));
        }
    }
}

// ---------------------------------------------------------------------------
// Small helpers for menus
// ---------------------------------------------------------------------------

fn first_in_rows(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| !matches!(r, Row::Sep))
}

fn step_in_rows(rows: &[Row], from: usize, dir: i32) -> usize {
    let n = rows.len() as i32;
    if n == 0 {
        return 0;
    }
    let mut i = from as i32;
    for _ in 0..n {
        i = (i + dir).rem_euclid(n);
        if !matches!(rows[i as usize], Row::Sep) {
            return i as usize;
        }
    }
    from
}

fn first_item(menu: &MenuDef) -> Option<usize> {
    first_in_rows(&menu.rows)
}

fn step_item(menu: &MenuDef, from: usize, dir: i32) -> usize {
    step_in_rows(&menu.rows, from, dir)
}

fn file_mode_of(overlay: &Overlay) -> Option<FileMode> {
    if let Overlay::Files(f) = overlay {
        Some(f.mode)
    } else {
        None
    }
}

fn refresh_entries(f: &mut FileState) {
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

fn cell_align_offset(align: Align, inner_w: usize, line_len: usize) -> usize {
    match align {
        Align::Left | Align::Full => 0,
        Align::Center => inner_w.saturating_sub(line_len) / 2,
        Align::Right => inner_w.saturating_sub(line_len),
    }
}

fn cell_sel_range(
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

fn table_border_xs(col_chars: &[usize], text_x: f32, char_w: f32) -> Vec<f32> {
    let mut xs = Vec::with_capacity(col_chars.len() + 1);
    let mut col_pos = 0usize;
    xs.push(text_x + 0.5 * char_w);
    for &w in col_chars {
        col_pos += w + 1;
        xs.push(text_x + (col_pos as f32 + 0.5) * char_w);
    }
    xs
}

fn draw_table_h_line(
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

fn draw_table_v_line(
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

#[allow(clippy::too_many_arguments)]
fn reveal_cursor_chunk(chunks: &[CodeChunk], cursor: Pos) -> Option<usize> {
    chunks
        .iter()
        .position(|c| c.pos == cursor && c.kind == CodeKind::Text)
        .or_else(|| {
            chunks.iter().position(|c| {
                c.pos == cursor
                    && (c.text == "[HRt]" || c.text == "[Cell End]" || c.text == "[Tbl Off]")
            })
        })
        .or_else(|| chunks.iter().rposition(|c| c.pos == cursor))
}

fn close_inline_code_chunks(end_pos: Pos, cur_style: &mut Style, chunks: &mut Vec<CodeChunk>) {
    for &(attr, _, off_lbl) in PAIRED_ATTRS_OPEN.iter().rev() {
        if style_flag_get(*cur_style, attr) {
            chunks.push(CodeChunk {
                text: off_lbl.to_string(),
                kind: CodeKind::Format,
                pos: end_pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::InlineAttr {
                    attr,
                    is_on: false,
                },
                base_idx: None,
            });
            style_flag_set(cur_style, attr, false);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_char_code_chunks(
    chars: &[Ch],
    pi: usize,
    row: usize,
    col: usize,
    doc: &Doc,
    fn_nums: &std::collections::HashMap<u32, String>,
    cur_font: &mut usize,
    cur_size: &mut u8,
    cur_style: &mut Style,
    chunks: &mut Vec<CodeChunk>,
) {
    let base_font = doc.base_font;
    let base_size = doc.base_size;
    for (ci, ch) in chars.iter().enumerate() {
        let pos = Pos::cell(pi, row, col, ci);
        // Phase 1: close paired attributes turning off (reverse nesting order).
        for &(attr, _, off_lbl) in PAIRED_ATTRS_OPEN.iter().rev() {
            if style_flag_get(*cur_style, attr) && !style_flag_get(ch.style, attr) {
                chunks.push(CodeChunk {
                    text: off_lbl.to_string(),
                    kind: CodeKind::Format,
                    pos,
                    break_after: false,
                    style_before: *cur_style,
                    action: CodeAction::InlineAttr {
                        attr,
                        is_on: false,
                    },
                    base_idx: None,
                });
                style_flag_set(cur_style, attr, false);
            }
        }
        // Phase 2: open/change font, size, and color codes.
        let ch_eff_font = ch.style.font.unwrap_or(base_font);
        let ch_eff_size = ch.style.size.unwrap_or(base_size);
        if ch_eff_font != *cur_font || ch_eff_size != *cur_size {
            chunks.push(CodeChunk {
                text: format!(
                    "[Font:{} {}pt]",
                    theme::URW_FACES[ch_eff_font.min(theme::URW_FACES.len() - 1)].wp_name,
                    ch_eff_size
                ),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::InlineAttr {
                    attr: model::StyleAttr::FontAndSize,
                    is_on: true,
                },
                base_idx: None,
            });
            *cur_font = ch_eff_font;
            *cur_size = ch_eff_size;
            cur_style.font = ch.style.font;
            cur_style.size = ch.style.size;
        }
        if ch.style.color != cur_style.color {
            chunks.push(CodeChunk {
                text: format!("[Color:{}]", ch.style.color.name()),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::InlineAttr {
                    attr: model::StyleAttr::Color,
                    is_on: true,
                },
                base_idx: None,
            });
            cur_style.color = ch.style.color;
        }
        // Phase 3: open paired attributes turning on (forward nesting order).
        for &(attr, on_lbl, _) in PAIRED_ATTRS_OPEN.iter() {
            if !style_flag_get(*cur_style, attr) && style_flag_get(ch.style, attr) {
                chunks.push(CodeChunk {
                    text: on_lbl.to_string(),
                    kind: CodeKind::Format,
                    pos,
                    break_after: false,
                    style_before: *cur_style,
                    action: CodeAction::InlineAttr { attr, is_on: true },
                    base_idx: None,
                });
                style_flag_set(cur_style, attr, true);
            }
        }
        // Phase 4: emit character / anchor chunk.
        if let Some(fid) = model::footnote_id_of(ch.c) {
            let lbl = fn_nums.get(&fid).map(|s| s.as_str()).unwrap_or("1");
            let snippet: String = doc
                .footnote_by_id(fid)
                .map(|f| f.text.chars().take(24).collect())
                .unwrap_or_default();
            chunks.push(CodeChunk {
                text: format!("[Footnote:{};{}]", lbl, snippet),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Footnote(fid),
                base_idx: None,
            });
        } else if let Some(eid) = model::endnote_id_of(ch.c) {
            let en_nums = doc.endnote_display_numbers();
            let lbl = en_nums.get(&eid).map(|s| s.as_str()).unwrap_or("i");
            let snippet: String = doc
                .endnote_by_id(eid)
                .map(|f| f.text.chars().take(24).collect())
                .unwrap_or_default();
            chunks.push(CodeChunk {
                text: format!("[Endnote:{};{}]", lbl, snippet),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Endnote(eid),
                base_idx: None,
            });
        } else if ch.c == '\u{00AD}' {
            chunks.push(CodeChunk {
                text: "[-Soft]".to_string(),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Char,
                base_idx: None,
            });
        } else if ch.c == '\u{00A0}' {
            chunks.push(CodeChunk {
                text: "[HSpc]".to_string(),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Char,
                base_idx: None,
            });
        } else if ch.c == '\t' {
            chunks.push(CodeChunk {
                text: "[Tab]".to_string(),
                kind: CodeKind::Structural,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Char,
                base_idx: None,
            });
        } else if ch.c == '\n' {
            chunks.push(CodeChunk {
                text: "[HRt]".to_string(),
                kind: CodeKind::Structural,
                pos,
                break_after: true,
                style_before: *cur_style,
                action: CodeAction::HardReturn,
                base_idx: None,
            });
        } else if ch.style.font.is_some_and(theme::is_dingbat_face) {
            chunks.push(CodeChunk {
                text: format!("[Dingbat:0x{:02X} {:?}]", ch.c as u32, ch.c),
                kind: CodeKind::Format,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Char,
                base_idx: None,
            });
        } else {
            chunks.push(CodeChunk {
                text: ch.c.to_string(),
                kind: CodeKind::Text,
                pos,
                break_after: false,
                style_before: *cur_style,
                action: CodeAction::Char,
                base_idx: None,
            });
        }
    }
}

fn find_in_doc(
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

fn scan_chars(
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

fn eq_at(chars: &[char], start: usize, needle: &[char]) -> bool {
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

const HELP: &[(&str, &[&str])] = &[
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

fn draw_dark_button(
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

fn draw_dim(painter: &egui::Painter, screen: Rect) {
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(115));
}

fn panel(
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

fn footer_hint(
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

fn key_label_job(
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



const UI_PAD: f32 = 16.0;
const UI_BTN_MIN_W: f32 = 112.0;
const UI_BTN_PAD_X: f32 = 14.0;
const UI_BTN_GAP: f32 = 8.0;

/// One type size for dialog labels, rows, messages, hints and buttons.
fn ui_text_size(m: &Metrics) -> f32 {
    (m.size * 0.75).clamp(12.0, 19.0)
}

fn ui_font(m: &Metrics) -> FontId {
    FontId::new(ui_text_size(m), theme::mono_family(Style::default()))
}

fn ui_bold_font(m: &Metrics) -> FontId {
    FontId::new(
        ui_text_size(m),
        theme::mono_family(Style {
            bold: true,
            ..Style::default()
        }),
    )
}

fn ui_btn_h(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.55).round().max(24.0)
}

fn ui_row_h(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.45).round().max(22.0)
}

fn ui_row_step(m: &Metrics) -> f32 {
    (ui_text_size(m) * 1.6).round().max(24.0)
}

/// Standard y for the bottom action-button row, leaving room for the footer hint.
fn ui_button_y(rect: Rect, m: &Metrics) -> f32 {
    rect.bottom() - ui_btn_h(m) - 34.0
}

/// Bottom action-button row for a dialog that has no footer hint.
fn ui_button_y_bare(rect: Rect, m: &Metrics) -> f32 {
    rect.bottom() - ui_btn_h(m) - UI_PAD
}

fn ui_button_width(painter: &egui::Painter, m: &Metrics, key: &str, label: &str) -> f32 {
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
fn draw_key_button(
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

fn draw_prompt(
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

fn draw_files(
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

fn draw_help(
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
fn draw_spell_fix(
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

fn draw_spell(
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

fn text_width(painter: &egui::Painter, text: &str, font: &FontId, color: Color32) -> f32 {
    painter
        .layout_no_wrap(text.to_string(), font.clone(), color)
        .size()
        .x
}

fn draw_thesaurus(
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


fn draw_print(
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

fn adjust_table_create(st: &mut TableCreateState, row: usize, delta: i32) {
    match row {
        0 => st.cols = (st.cols as i32 + delta).clamp(1, 10) as usize,
        1 => st.rows = (st.rows as i32 + delta).clamp(1, 50) as usize,
        2 => st.borders = !st.borders,
        3 => st.header_rule = !st.header_rule,
        _ => {}
    }
}

fn draw_table_create(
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
fn draw_table_edit(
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
    let (rect, inner) = panel(painter, geo.screen, m, pal, &title, 640.0, 440.0);
    let font = ui_font(m);
    let list_bottom = rect.bottom() - 46.0;
    let row_step = ((list_bottom - inner.top()) / 11.0)
        .min(ui_row_step(m))
        .max(ui_row_h(m));
    let row_h = ui_row_h(m);
    let align_label = match table.rows[cur.row][cur.col].align {
        Align::Left => "Left",
        Align::Center => "Center",
        Align::Right => "Right",
        Align::Full => "Full",
    };
    let borders_label = match (table.borders, table.header_rule) {
        (true, true) => "Grid + Header",
        (true, false) => "Grid only",
        (false, _) => "No borders",
    };
    let width_pct = table.col_width_percent(cur.col);
    let items: [(&str, Option<String>); 11] = [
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

fn elide_chars(s: &str, max_chars: usize) -> String {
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

fn hf_slot_ref(doc: &Doc, slot: usize) -> &model::HeaderFooter {
    match slot {
        0 => &doc.header_a,
        1 => &doc.header_b,
        2 => &doc.footer_a,
        _ => &doc.footer_b,
    }
}

fn hf_slot_mut(doc: &mut Doc, slot: usize) -> &mut model::HeaderFooter {
    match slot {
        0 => &mut doc.header_a,
        1 => &mut doc.header_b,
        2 => &mut doc.footer_a,
        _ => &mut doc.footer_b,
    }
}

fn draw_header_footer(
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

fn draw_page_number(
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

fn tab_adjust_pos(st: &mut TabSetState, delta: i32) {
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

fn tab_cycle_kind(st: &mut TabSetState) {
    if let Some(stop) = st.stops.get_mut(st.sel) {
        let all = TabKind::ALL;
        let idx = all.iter().position(|&k| k == stop.kind).unwrap_or(0);
        stop.kind = all[(idx + 1) % all.len()];
    }
}

fn tab_cycle_leader(st: &mut TabSetState) {
    if let Some(stop) = st.stops.get_mut(st.sel) {
        let all = TabLeader::ALL;
        let idx = all.iter().position(|&l| l == stop.leader).unwrap_or(0);
        stop.leader = all[(idx + 1) % all.len()];
    }
}

fn tab_add_stop(st: &mut TabSetState) {
    let base = st.stops.last().map(|s| s.pos_in + 0.5).unwrap_or(0.5).min(8.0);
    st.stops.push(TabStop {
        pos_in: (base * 4.0).round() / 4.0,
        kind: TabKind::Left,
        leader: TabLeader::None,
    });
    st.stops.sort_by(|a, b| a.pos_in.partial_cmp(&b.pos_in).unwrap_or(std::cmp::Ordering::Equal));
    st.sel = st.stops.len().saturating_sub(1);
}

fn tab_delete_stop(st: &mut TabSetState) {
    if !st.stops.is_empty() && st.sel < st.stops.len() {
        st.stops.remove(st.sel);
        st.sel = st.sel.min(st.stops.len().saturating_sub(1));
    }
}

fn draw_tab_set(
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

fn draw_footnote(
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

fn blank_doc_style(name: &str) -> DocStyle {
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

fn adjust_style_draft(d: &mut DocStyle, sel: usize, delta: i32) {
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

fn draw_styles(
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

fn build_table_of_contents(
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

const DINGBAT_COLS: usize = 14;

fn pick_dingbat_index(st: &mut DingbatState, codes: &[char], idx: usize) {
    if let Some(&c) = codes.get(idx) {
        st.sel = idx;
        st.typed = c.to_string();
        st.message.clear();
    }
}

fn move_dingbat_sel(st: &mut DingbatState, codes: &[char], delta: i32) {
    if codes.is_empty() {
        return;
    }
    let next = (st.sel as i32 + delta).clamp(0, codes.len() as i32 - 1) as usize;
    pick_dingbat_index(st, codes, next);
}

fn dingbat_ready_char(st: &DingbatState) -> Option<char> {
    match st.typed.chars().next() {
        Some(c) if theme::is_zapf_dingbat_char(c) => Some(c),
        Some(_) => None,
        None => theme::zapf_dingbat_codes().get(st.sel).copied(),
    }
}

fn dingbat_type_char(st: &mut DingbatState, codes: &[char], c: char) {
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

fn draw_dingbat(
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

fn draw_columns(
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

fn draw_toc(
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

fn draw_macros(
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

fn draw_page_setup(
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

fn draw_splash(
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

fn draw_setup(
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
    doc_dir: &Path,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Setup", 700.0, 460.0);
    let font = ui_font(m);
    let labels = [
        "Display colours",
        "Text size",
        "Function key legend",
        "Splash screen",
        "Auto-fractions",
        "Document folder",
    ];
    let values = [
        make_palette(theme_idx).name.to_string(),
        format!("{:.0}", font_size),
        if show_legend { "On".to_string() } else { "Off".to_string() },
        if show_splash { "On".to_string() } else { "Off".to_string() },
        if auto_fractions { "On".to_string() } else { "Off".to_string() },
        short_path(doc_dir),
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
        let value = if i == 0 { format!("< {} >", values[i]) } else { values[i].clone() };
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            &value,
            font.clone(),
            color,
        );
        if ui.interact(r, Id::new(("setup", i)), Sense::click()).clicked() {
            if i == 5 {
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

fn fitted_galley(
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
fn elided_galley(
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

fn draw_fonts(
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
fn draw_summary(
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

fn draw_about(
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

fn draw_replace(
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

fn draw_confirm(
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

fn inches(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}\"", v.round() as i32)
    } else {
        format!("{:.1}\"", v)
    }
}

fn draw_key_row(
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

        self.draw(ctx, screen, &m, &geo);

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
    fn ensure_visible(&mut self, geo: &Geo, m: &Metrics) {
        let line = line_for_pos(self.doc(), &self.lines, geo.content_cols, self.doc().cursor);
        let rows = (((geo.text.height() - 2.0 - self.codes_height(geo)) / m.line_h).floor()
            as usize)
            .max(1);
        let max = self.lines.len().saturating_sub(1);
        let d = self.doc_mut();
        if line < d.scroll {
            d.scroll = line;
        } else if line >= d.scroll + rows {
            d.scroll = line + 1 - rows;
        }
        if d.scroll > max {
            d.scroll = max;
        }
    }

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

const SPECIAL_CHAR_CATS: &[(&str, &[(char, &str)])] = &[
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

fn special_char_ready(st: &SpecialCharState) -> Option<char> {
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

fn adjust_section_draft(s: &mut model::SectionBreak, row: usize, delta: i32) {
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

fn draw_para_format(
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

fn draw_section_layout(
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

fn draw_print_color(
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

fn draw_endnote(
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

fn draw_special_char(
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

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with(text: &str) -> Doc {
        let mut d = Doc::new("TEST.WPD");
        d.insert_text(text, Style::default());
        d
    }

    #[test]
    fn forward_search_wraps_to_the_start_of_the_paragraph() {
        let d = doc_with("Hello world");
        let from = Pos::new(0, 11);
        let found = find_in_doc(&d, "world", from, false, true);
        assert_eq!(found, Some((Pos::new(0, 6), Pos::new(0, 11))));
    }

    #[test]
    fn backward_search_wraps_to_the_end_of_the_paragraph() {
        let d = doc_with("Hello world");
        let found = find_in_doc(&d, "world", Pos::default(), true, true);
        assert_eq!(found, Some((Pos::new(0, 6), Pos::new(0, 11))));
    }

    #[test]
    fn search_without_wrap_still_stops_at_the_cursor() {
        let d = doc_with("Hello world");
        let from = Pos::new(0, 11);
        assert_eq!(find_in_doc(&d, "world", from, false, false), None);
        assert_eq!(find_in_doc(&d, "Hello", Pos::default(), true, false), None);
    }

    #[test]
    fn search_and_spell_check_work_inside_tables() {
        let mut d = Doc::from_plain("T.WPD", "Before\n");
        d.cursor = Pos::new(0, 6);
        d.insert_table(2, 2, true, true);
        d.insert_text("first", Style::default());
        d.table_next_cell_or_add_row();
        d.insert_text("sentance", Style::default());
        d.table_next_cell_or_add_row();
        d.insert_text("target", Style::default());

        let found = find_in_doc(&d, "target", Pos::default(), false, true);
        assert_eq!(found, Some((Pos::cell(1, 1, 0, 0), Pos::cell(1, 1, 0, 6))));

        let dict = Dictionary::load(None);
        let misses = dict::find_misspellings(&d, &dict);
        assert_eq!(misses.len(), 1);
        assert_eq!(misses[0].p, 1);
        assert_eq!(misses[0].row, 0);
        assert_eq!(misses[0].col, 1);
        assert_eq!(misses[0].word, "sentance");
    }

    #[test]
    fn table_column_widths_fit_inside_screen_columns() {
        let mut t = Table::new(4, 2, true, true);
        t.col_widths = vec![200, 100, 100, 50];
        let cols = table_col_chars(&t, 78);
        let total: usize = cols.iter().sum::<usize>() + t.cols + 1;
        assert_eq!(total, 78);
        assert!(cols[0] > cols[3]);
    }

    #[test]
    fn font_search_matches_names_and_attributes() {
        assert_eq!(filtered_fonts("").len(), theme::URW_FACES.len());
        assert!(filtered_fonts("zzzz").is_empty());
        let narrow_bold = filtered_fonts("bold narrow");
        assert_eq!(
            narrow_bold,
            vec![
                theme::urw_index("Helvetica-Narrow-Bold").unwrap(),
                theme::urw_index("Helvetica-Narrow-BoldOblique").unwrap()
            ]
        );
        assert_eq!(
            filtered_fonts("chancery"),
            vec![theme::urw_index("ZapfChancery-MediumItalic").unwrap()]
        );
        assert!(filtered_fonts("fixed pitch")
            .iter()
            .all(|&i| theme::URW_FACES[i].mono));
    }

    #[test]
    fn remembered_colour_scheme_keeps_the_blue_screen() {
        // Both the old default and the old explicit Blue choice open blue.
        assert_eq!(theme_from_setting("0"), Some(theme::DEFAULT_THEME));
        assert_eq!(theme_from_setting("1"), Some(theme::DEFAULT_THEME));
        assert_eq!(theme_from_setting("WordPerfect Blue"), Some(0));
        assert_eq!(theme_from_setting("Terminal"), Some(1));
        assert_eq!(theme_from_setting("Tokyo Night"), Some(5));
        assert_eq!(theme_from_setting("Amber"), Some(2));
        assert_eq!(
            make_palette(theme::DEFAULT_THEME).bg,
            eframe::egui::Color32::from_rgb(0, 0, 170)
        );
    }

    #[test]
    fn every_offered_size_is_usable() {
        for &size in FONT_SIZES.iter() {
            assert!((4..=96).contains(&size));
        }
        assert!(FONT_SIZES.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn reveal_codes_emits_new_feature_codes() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut app_opt = None;
        let _ = ctx.run(Default::default(), |_ctx| {
            let mut d = Doc::from_markup(
                "RC.WPD",
                "\\Y{Heading 1}Title\\T\\E2\\e\\D3\\d\\Kbad\\k\\Mcap\\m\n",
            );
            d.header_a = model::HeaderFooter {
                text: "Hdr".into(),
                align: Align::Left,
                pages: HeaderFooterPages::Every,
            };
            d.page_numbering.position = PageNumPos::TopRight;
            d.tab_stops = vec![TabStop {
                pos_in: 2.0,
                kind: TabKind::Right,
                leader: TabLeader::Dots,
            }];
            d.cursor = Pos::new(0, 5);
            d.insert_footnote("My source".into());

            let cc_cfg = config_dir();
            let app = App {
                docs: vec![d],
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
                theme_idx: 0,
                font_size: 24.0,
                default_font: theme::DEFAULT_FONT,
                show_legend: false,
                show_splash: true,
                auto_fractions: true,
                show_codes: true,
                splash_tex: None,
                icon_tex: None,
                mark_spelling: false,
                ignored: std::collections::HashSet::new(),
                pending_fix: false,
                recording_macro: None,
                in_key_dispatch: false,
                status: String::new(),
                status_until: 0.0,
                time: 0.0,
                doc_dir: cc_cfg.clone(),
                cfg_dir: cc_cfg,
                last_title: String::new(),
                dict: Dictionary::load(None),
                preview: None,
                pending_preview: false,
                preview_zoom: 1,
                preview_scroll: 0.0,
                preview_scroll_max: 0.0,
                pdf_from_preview: false,
                pending_print: false,
                print_probe: None,
                last_printer: String::new(),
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
                last_autosave: Instant::now(),
                pending_quit: false,
                screenshot: Some(PathBuf::from("test.png")),
                shot_start: Instant::now(),
                frame_no: 0,
                shot_requested: false,
                shot_taken: false,
            };
            let joined: String = app
                .collect_code_chunks()
                .into_iter()
                .map(|c| c.text)
                .collect();
            for needle in [
                "[Header A:Every \"Hdr\"]",
                "[Pg Num:Top Right, Arabic]",
                "[Tab Set:1 stops]",
                "[Style On:Heading 1]",
                "[Footnote:1;My source]",
                "[Tab]",
                "[Suprscpt On]",
                "[Subscpt On]",
                "[StkOut On]",
                "[Sm Cap On]",
                "[Style Off]",
            ] {
                assert!(joined.contains(needle), "missing {needle} in {joined}");
            }
            app_opt = Some(());
        });
        assert!(app_opt.is_some());
    }

    #[test]
    fn tab_cell_layout_matches_wrap_and_stops() {
        let mut d = Doc::new("TABPOS.WPD");
        d.tab_stops = vec![
            TabStop { pos_in: 1.5, kind: TabKind::Left, leader: TabLeader::None },
            TabStop { pos_in: 4.0, kind: TabKind::Right, leader: TabLeader::Dashes },
        ];
        d.insert_text("A\tB\tCD", Style::default());
        let lines = layout_doc(&d, 78);
        assert_eq!(lines.len(), 1);
        let lay = model::layout_line_cells(&d.paras[0].chars, 0, d.paras[0].chars.len(), 0, &d.tab_stops);
        assert_eq!(lay.char_cols[2], 15); // "B" starts at 1.5" = col 15
        assert_eq!(lay.char_cols[4] + 2, 40); // "CD" ends at 4.0" = col 40
        assert_eq!(lay.leaders[0].2, TabLeader::Dashes);
    }

    #[test]
    fn reveal_codes_breaks_paragraphs_wraps_whole_words_and_highlights_single_cursor() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let mut text = String::from("\\C\\BHEADING\\b\n");
            text.push_str("This is a portable word processor with remarkably clear formatting.\n");
            for i in 0..26 {
                text.push_str(&format!("Paragraph number {} line.\n", i + 1));
            }
            let mut d = Doc::from_markup("CLEAN.ODT", &text);
            d.cursor = Pos::new(0, 0);
            let cfg = config_dir();
            let mut app = App {
                docs: vec![d],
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
                theme_idx: 0,
                font_size: 24.0,
                default_font: theme::DEFAULT_FONT,
                show_legend: false,
                show_splash: true,
                auto_fractions: true,
                show_codes: true,
                splash_tex: None,
                icon_tex: None,
                mark_spelling: false,
                ignored: std::collections::HashSet::new(),
                pending_fix: false,
                recording_macro: None,
                in_key_dispatch: false,
                status: String::new(),
                status_until: 0.0,
                time: 0.0,
                doc_dir: cfg.clone(),
                cfg_dir: cfg,
                last_title: String::new(),
                dict: Dictionary::load(None),
                preview: None,
                pending_preview: false,
                preview_zoom: 1,
                preview_scroll: 0.0,
                preview_scroll_max: 0.0,
                pdf_from_preview: false,
                pending_print: false,
                print_probe: None,
                last_printer: String::new(),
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
                last_autosave: Instant::now(),
                pending_quit: false,
                screenshot: Some(PathBuf::from("test.png")),
                shot_start: Instant::now(),
                frame_no: 0,
                shot_requested: false,
                shot_taken: false,
            };

            let chunks = app.collect_code_chunks();
            // [HRt] has no trailing space and forces a break after.
            let hrt = chunks.iter().find(|c| c.text.starts_with("[HRt]")).unwrap();
            assert_eq!(hrt.text, "[HRt]");
            assert!(hrt.break_after);

            // Paragraph 0's [Bold Off] closes before paragraph 0's [HRt].
            let bold_off = chunks.iter().position(|c| c.text == "[Bold Off]").unwrap();
            let first_hrt = chunks.iter().position(|c| c.text == "[HRt]").unwrap();
            assert!(bold_off < first_hrt, "Bold Off should close before first [HRt]");

            // Single cursor highlight at (0,0) targets 'H' text char rather than all codes.
            let cur_idx = reveal_cursor_chunk(&chunks, Pos::new(0, 0)).unwrap();
            assert_eq!(chunks[cur_idx].text, "H");
            assert_eq!(chunks[cur_idx].kind, CodeKind::Text);

            // Whole-word wrap and doc-header separator at 976x588.
            let win = Rect::from_min_size(Pos2::ZERO, Vec2::new(976.0, 588.0));
            let m = app.metrics(ctx);
            let geo = app.geometry(win, &m);
            let lay = app.layout_code_chunks(ctx, &geo, &m, &chunks, reveal_cursor_chunk(&chunks, app.doc().cursor));
            assert!(lay.doc_header_divider_y.is_some());
            assert_eq!(lay.scroll_row, 0);
            // Every row's leading visible non-space Text chunk either starts a word
            // (preceded by space/break/code) rather than breaking mid-word.
            let mut prev_y: Option<f32> = None;
            for (r, idx) in &lay.placed {
                let new_row = prev_y.map(|py| (r.top() - py).abs() > 1.0).unwrap_or(true);
                if new_row && *idx > 0 && chunks[*idx].kind == CodeKind::Text && chunks[*idx].text != " " {
                    let prev = &chunks[*idx - 1];
                    assert!(
                        prev.kind != CodeKind::Text || prev.text == " " || prev.break_after,
                        "mid-word split before '{}' at chunk {}",
                        chunks[*idx].text,
                        idx
                    );
                }
                prev_y = Some(r.top());
            }

            // Moving cursor to paragraph 25 auto-scrolls Reveal Codes and keeps cursor placed.
            app.docs[0].cursor = Pos::new(25, 0);
            let chunks2 = app.collect_code_chunks();
            let lay2 = app.layout_code_chunks(ctx, &geo, &m, &chunks2, reveal_cursor_chunk(&chunks2, app.doc().cursor));
            assert!(lay2.scroll_row > 0, "expected auto-scroll for cursor on para 25");
            let c2 = lay2.cursor_idx.expect("cursor_idx must exist");
            assert!(
                lay2.placed.iter().any(|(_, idx)| *idx == c2),
                "scrolled cursor must stay visible inside placed chunks"
            );
        });
    }

    #[test]
    fn menus_have_no_duplicate_commands_and_valid_unique_hotkeys() {
        fn check_rows(
            rows: &[Row],
            menu_title: &str,
            seen_cmds: &mut std::collections::HashSet<Cmd>,
            total_items: &mut usize,
        ) {
            let mut seen_keys = std::collections::HashSet::new();
            for row in rows {
                match row {
                    Row::Item(it) => {
                        *total_items += 1;
                        assert!(
                            seen_cmds.insert(it.cmd),
                            "duplicate command {:?} in menu {} ({})",
                            it.cmd,
                            menu_title,
                            it.label
                        );
                        let ihk = it
                            .hotkey_char()
                            .unwrap_or_else(|| {
                                panic!(
                                    "invalid item hotkey on {} > {}",
                                    menu_title, it.label
                                )
                            })
                            .to_ascii_lowercase();
                        assert!(
                            seen_keys.insert(ihk),
                            "duplicate item hotkey '{}' in menu {} ({})",
                            ihk,
                            menu_title,
                            it.label
                        );
                    }
                    Row::Submenu(sm) => {
                        let shk = sm
                            .hotkey_char()
                            .unwrap_or_else(|| {
                                panic!(
                                    "invalid submenu hotkey on {} > {}",
                                    menu_title, sm.label
                                )
                            })
                            .to_ascii_lowercase();
                        assert!(
                            seen_keys.insert(shk),
                            "duplicate item hotkey '{}' in menu {} ({})",
                            shk,
                            menu_title,
                            sm.label
                        );
                        check_rows(&sm.rows, menu_title, seen_cmds, total_items);
                    }
                    Row::Sep => {}
                }
            }
        }

        let all = menus();
        assert_eq!(
            all.iter().map(|m| m.title).collect::<Vec<_>>(),
            vec!["File", "Edit", "View", "Search", "Layout", "Tools", "Font", "Table", "Help"]
        );
        let mut seen_cmds = std::collections::HashSet::new();
        let mut seen_menu_keys = std::collections::HashSet::new();
        let mut total_items = 0usize;
        for menu in &all {
            let mhk = menu
                .hotkey_char()
                .unwrap_or_else(|| panic!("invalid menu hotkey on {}", menu.title))
                .to_ascii_lowercase();
            assert!(
                seen_menu_keys.insert(mhk),
                "duplicate top-level menu hotkey '{}' on {}",
                mhk,
                menu.title
            );
            check_rows(&menu.rows, menu.title, &mut seen_cmds, &mut total_items);
        }
        assert_eq!(total_items, 99, "expected 99 unique menu commands");
    }

    #[test]
    fn layout_menu_is_grouped_into_submenus_so_it_does_not_shrink_text() {
        let layout = menus()
            .into_iter()
            .find(|m| m.title == "Layout")
            .expect("Layout menu");
        let top_rows = layout
            .rows
            .iter()
            .filter(|r| !matches!(r, Row::Sep))
            .count();
        assert_eq!(top_rows, 5, "Layout should stay a compact 5-row submenu menu");
        assert!(layout.rows.iter().all(|r| matches!(r, Row::Submenu(_))));
        let nested_commands = layout
            .rows
            .iter()
            .map(|r| match r {
                Row::Submenu(sm) => sm
                    .rows
                    .iter()
                    .filter(|c| matches!(c, Row::Item(_)))
                    .count(),
                _ => 0,
            })
            .sum::<usize>();
        assert_eq!(nested_commands, 29);
        assert_eq!(
            find_command_title(&menus(), Cmd::JustifyFull).as_deref(),
            Some("Justify Full")
        );
        assert_eq!(
            find_cmd_by_title(&menus(), "Table of Contents..."),
            Some(Cmd::TableOfContents)
        );
    }

    #[test]
    fn menu_bar_fits_minimum_window_width() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let cfg = config_dir();
            let app = App {
                docs: vec![Doc::new("FIT.ODT")],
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
                theme_idx: 0,
                font_size: 24.0,
                default_font: theme::DEFAULT_FONT,
                show_legend: false,
                show_splash: true,
                auto_fractions: true,
                show_codes: false,
                splash_tex: None,
                icon_tex: None,
                mark_spelling: false,
                ignored: std::collections::HashSet::new(),
                pending_fix: false,
                recording_macro: None,
                in_key_dispatch: false,
                status: String::new(),
                status_until: 0.0,
                time: 0.0,
                doc_dir: cfg.clone(),
                cfg_dir: cfg,
                last_title: String::new(),
                dict: Dictionary::load(None),
                preview: None,
                pending_preview: false,
                preview_zoom: 1,
                preview_scroll: 0.0,
                preview_scroll_max: 0.0,
                pdf_from_preview: false,
                pending_print: false,
                print_probe: None,
                last_printer: String::new(),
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
                last_autosave: Instant::now(),
                pending_quit: false,
                screenshot: Some(PathBuf::from("test.png")),
                shot_start: Instant::now(),
                frame_no: 0,
                shot_requested: false,
                shot_taken: false,
            };
            let min_win = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 480.0));
            let m = app.metrics(ctx);
            let geo = app.geometry(min_win, &m);
            let rects = app.menu_bar_rects(&geo, &m);
            assert_eq!(rects.len(), 9);
            for (i, r) in rects.iter().enumerate() {
                assert!(r.left() >= geo.screen.left(), "menu {} clipped left", i);
                assert!(r.right() <= geo.screen.right(), "menu {} clipped right: {} > {}", i, r.right(), geo.screen.right());
                if i > 0 {
                    assert!(r.left() >= rects[i - 1].right() - 0.01, "menu {} overlaps previous", i);
                }
            }
        });
    }

    #[test]
    fn table_of_contents_generation_fills_page_numbers_and_updates_in_place() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut d = Doc::from_plain(
            "TOC.ODT",
            "Introduction\nBody one.\nDetails\nBody two.\n",
        );
        d.paras[0].style_name = Some("Heading 1".into());
        d.paras[2].style_name = Some("Heading 2".into());
        let mut result = None;
        let _ = ctx.run(Default::default(), |ctx| {
            result = Some(build_table_of_contents(&mut d, ctx, "Contents"));
        });
        let (at, count) = result.unwrap().unwrap();
        assert_eq!((at, count), (0, 2));
        assert_eq!(d.paras[0].text(), "Contents");
        assert_eq!(d.paras[0].toc, 1);
        assert_eq!(d.paras[1].toc, 2);
        assert_eq!(d.paras[2].toc, 3);
        assert!(d.paras[1].text().starts_with("Introduction\t"));
        assert!(d.paras[1].text().ends_with('1'));
        assert!(d.paras[2].text().starts_with("   Details\t"));
        assert!(d.paras[2].text().ends_with('1'));
        assert!(d.tab_stops.iter().any(|t| {
            t.kind == TabKind::Right && t.leader == TabLeader::Dots
        }));
        assert!(d.paras[0].style_name.as_deref() == Some("Heading 1"));

        // Updating in place replaces the old block instead of duplicating it.
        let mut result2 = None;
        let _ = ctx.run(Default::default(), |ctx| {
            result2 = Some(build_table_of_contents(&mut d, ctx, "Contents"));
        });
        let (at2, count2) = result2.unwrap().unwrap();
        assert_eq!((at2, count2), (0, 2));
        assert_eq!(d.paras.iter().filter(|p| p.toc == 1).count(), 1);
        assert_eq!(d.paras.iter().filter(|p| p.toc >= 2).count(), 2);
    }

    #[test]
    fn dingbat_picker_helpers_validate_and_select_font_codes() {
        let codes = theme::zapf_dingbat_codes();
        let mut st = DingbatState {
            sel: 0,
            typed: "!".into(),
            message: String::new(),
        };
        assert_eq!(dingbat_ready_char(&st), Some('!'));
        dingbat_type_char(&mut st, &codes, 'a');
        assert_eq!(st.typed, "a");
        assert_eq!(codes[st.sel], 'a');
        assert!(st.message.is_empty());
        assert_eq!(dingbat_ready_char(&st), Some('a'));

        // Unicode dingbats outside the font's 8-bit cmap are rejected with a hint.
        dingbat_type_char(&mut st, &codes, '✂');
        assert!(!st.message.is_empty());
        assert_eq!(dingbat_ready_char(&st), None);
        assert_eq!(codes[st.sel], 'a', "invalid typing keeps previous selection");

        move_dingbat_sel(&mut st, &codes, 1);
        assert_eq!(st.typed, codes[st.sel].to_string());
        assert!(st.message.is_empty());
        pick_dingbat_index(&mut st, &codes, 0);
        assert_eq!(st.typed, "!");
    }

    #[test]
    fn reveal_codes_labels_dingbat_characters() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut app_opt = None;
        let _ = ctx.run(Default::default(), |_ctx| {
            let mut d = Doc::new("DING.ODT");
            d.insert_text("x", Style::default());
            d.insert_text(
                "a",
                Style {
                    font: Some(theme::ZAPF_DINGBATS),
                    ..Style::default()
                },
            );
            let cc_cfg = config_dir();
            let app = App {
                docs: vec![d],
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
                theme_idx: 0,
                font_size: 24.0,
                default_font: theme::DEFAULT_FONT,
                show_legend: false,
                show_splash: true,
                auto_fractions: true,
                show_codes: true,
                splash_tex: None,
                icon_tex: None,
                mark_spelling: false,
                ignored: std::collections::HashSet::new(),
                pending_fix: false,
                recording_macro: None,
                in_key_dispatch: false,
                status: String::new(),
                status_until: 0.0,
                time: 0.0,
                doc_dir: cc_cfg.clone(),
                cfg_dir: cc_cfg,
                last_title: String::new(),
                dict: Dictionary::load(None),
                preview: None,
                pending_preview: false,
                preview_zoom: 1,
                preview_scroll: 0.0,
                preview_scroll_max: 0.0,
                pdf_from_preview: false,
                pending_print: false,
                print_probe: None,
                last_printer: String::new(),
                last_search: String::new(),
                esc_at: None,
                f3_at: 0.0,
                f3_count: 0,
                lines: Vec::new(),
                content_cols: 78,
                rows: 20,
                goal_col: None,
                sel_anchor: None,
                clipboard: String::new(),
                last_autosave: Instant::now(),
                pending_quit: false,
                screenshot: Some(PathBuf::from("test.png")),
                shot_start: Instant::now(),
                frame_no: 0,
                shot_requested: false,
                shot_taken: false,
            };
            let chunks = app.collect_code_chunks();
            app_opt = Some(chunks);
        });
        let chunks = app_opt.unwrap();
        assert!(
            chunks.iter().any(|c| c.text == "[Dingbat:0x61 'a']"),
            "dingbat code chip missing"
        );
        assert!(chunks.iter().any(|c| c.text.contains("Zapf Dingbats")));
    }

    fn make_test_app(doc: Doc, show_codes: bool) -> App {
        let cfg = config_dir();
        let mut app = App {
            docs: vec![doc],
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
            theme_idx: 0,
            font_size: 24.0,
            default_font: theme::DEFAULT_FONT,
            show_legend: false,
            show_splash: false,
            auto_fractions: true,
            show_codes,
            splash_tex: None,
            icon_tex: None,
            mark_spelling: false,
            ignored: std::collections::HashSet::new(),
            pending_fix: false,
            recording_macro: None,
            in_key_dispatch: false,
            status: String::new(),
            status_until: 0.0,
            time: 0.0,
            doc_dir: cfg.clone(),
            cfg_dir: cfg,
            last_title: String::new(),
            dict: Dictionary::load(None),
            preview: None,
            pending_preview: false,
            preview_zoom: 1,
            preview_scroll: 0.0,
            preview_scroll_max: 0.0,
            pdf_from_preview: false,
            pending_print: false,
            print_probe: None,
            last_printer: String::new(),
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
            last_autosave: Instant::now(),
            pending_quit: false,
            screenshot: Some(PathBuf::from("test.png")),
            shot_start: Instant::now(),
            frame_no: 0,
            shot_requested: false,
            shot_taken: false,
        };
        app.sync_typing();
        app
    }

    #[test]
    fn typing_style_syncs_on_move_and_does_not_stick_globally() {
        let mut d = Doc::new("SYNC.ODT");
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        d.insert_text("Hi ", Style::default());
        d.insert_text("AI", bold);
        d.insert_text(" end", Style::default());
        let mut app = make_test_app(d, false);

        // Turn bold on while on plain text, then move cursor onto plain text.
        app.set_cursor(Pos::new(0, 0), false);
        assert!(!app.typing.bold);
        app.toggle_style(0);
        assert!(app.typing.bold);
        assert!(app.typing_override);

        // Moving away clears sticky bold and follows surrounding text.
        app.set_cursor(Pos::new(0, 8), false);
        assert!(!app.typing.bold);
        assert!(!app.typing_override);

        // Moving onto bold picks up bold.
        app.set_cursor(Pos::new(0, 4), false);
        assert!(app.typing.bold);

        // Turning size larger without a selection does not clobber existing chars.
        app.step_text_size(true);
        assert_eq!(app.typing.size, Some(14));
        assert_eq!(app.doc().paras[0].chars[4].style.size, None);
        assert_eq!(app.doc().paras[0].chars[6].style.size, None);
    }

    #[test]
    fn emptying_formatted_line_or_block_preserves_style_until_move() {
        let ctx = eframe::egui::Context::default();
        let mut d = Doc::new("KEEP.ODT");
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        d.insert_text("X", bold);
        let mut app = make_test_app(d, false);

        // Delete single formatted char via Backspace; line is now empty so Bold stays.
        app.set_cursor(Pos::new(0, 1), false);
        app.handle_key(Key::Backspace, Modifiers::NONE, false, &ctx);
        assert_eq!(app.doc().paras[0].text(), "");
        assert!(app.typing.bold);

        // Block delete of formatted text preserves style for immediate retype.
        let mut d2 = Doc::new("BLK.ODT");
        d2.insert_text("Hello ", Style::default());
        d2.insert_text("Bold", bold);
        d2.insert_text(" tail", Style::default());
        let mut app2 = make_test_app(d2, false);
        app2.doc_mut().block = Some((Pos::new(0, 6), Pos::new(0, 10)));
        app2.exec(Cmd::EraseBlock, &ctx);
        assert!(app2.typing.bold);
        // Moving cursor drops the preserved bold style.
        app2.set_cursor(Pos::new(0, 0), false);
        assert!(!app2.typing.bold);
    }

    #[test]
    fn reveal_codes_step_and_click_choose_before_inside_or_after_bold() {
        let ctx = eframe::egui::Context::default();
        let mut d = Doc::new("RC_NAV.ODT");
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        d.insert_text("Hi ", Style::default());
        d.insert_text("AI", bold);
        d.insert_text("!", Style::default());
        let mut app = make_test_app(d, true);

        let (chunks, _) = app.build_reveal_chunks();
        let bold_on = chunks.iter().position(|c| c.text == "[Bold On]").unwrap();
        let bold_off = chunks.iter().position(|c| c.text == "[Bold Off]").unwrap();
        let bang = chunks.iter().position(|c| c.text == "!").unwrap();

        // Click before [Bold On] -> plain.
        app.apply_code_click(bold_on);
        assert_eq!(app.doc().cursor, Pos::new(0, 3));
        assert!(!app.typing.bold);

        // Click [Bold Off] -> inside bold.
        app.apply_code_click(bold_off);
        assert_eq!(app.doc().cursor, Pos::new(0, 5));
        assert!(app.typing.bold);

        // Typing inserts bold inside [Bold On]...[Bold Off].
        let st = app.typing;
        app.doc_mut().insert_text("X", st);
        app.after_text_insert();
        assert!(app.doc().paras[0].chars[5].style.bold);
        assert_eq!(app.doc().paras[0].chars[5].c, 'X');

        // Re-click after [Bold Off] on '!' -> plain, then step left back inside bold.
        let (chunks2, _) = app.build_reveal_chunks();
        let bang2 = chunks2.iter().position(|c| c.text == "!").unwrap();
        app.apply_code_click(bang2);
        assert!(!app.typing.bold);
        assert_eq!(app.doc().cursor, Pos::new(0, 6));
        app.handle_key(Key::ArrowLeft, Modifiers::NONE, false, &ctx);
        assert!(app.typing.bold);
        let (_, cur) = app.build_reveal_chunks();
        let (chunks3, _) = app.build_reveal_chunks();
        assert_eq!(chunks3[cur.unwrap()].text, "[Bold Off]");

        // Step right goes back outside bold onto '!'.
        app.handle_key(Key::ArrowRight, Modifiers::NONE, false, &ctx);
        assert!(!app.typing.bold);
        assert!(bang < chunks.len());
    }

    #[test]
    fn reveal_codes_pending_codes_emit_type_step_out_and_cancel() {
        let ctx = eframe::egui::Context::default();
        let mut d = Doc::new("PEND.ODT");
        d.insert_text("ab", Style::default());
        let mut app = make_test_app(d, true);
        app.set_cursor(Pos::new(0, 2), false);

        // Toggle Bold on -> live pending [Bold On] █ [Bold Off] before [HRt].
        app.toggle_style(0);
        let (chunks, cur) = app.build_reveal_chunks();
        let ci = cur.unwrap();
        assert_eq!(chunks[ci].text, "[Bold Off]");
        assert_eq!(chunks[ci - 1].text, "[Bold On]");
        assert!(matches!(chunks[ci - 1].action, CodeAction::PendingAttr { .. }));
        assert!(matches!(chunks[ci].action, CodeAction::PendingAttr { .. }));

        // Pressing Delete cancels the pending Bold pair.
        app.handle_key(Key::Delete, Modifiers::NONE, false, &ctx);
        assert!(!app.typing.bold);
        assert!(!app.typing_override);

        // Toggle Bold on again, then ArrowRight steps past [Bold Off] to [HRt].
        app.toggle_style(0);
        app.handle_key(Key::ArrowRight, Modifiers::NONE, false, &ctx);
        assert!(!app.typing.bold);
        assert!(!app.typing_override);

        // Toggle Bold on again, then type -> real [Bold On]X[Bold Off] created.
        app.toggle_style(0);
        let st = app.typing;
        app.doc_mut().insert_text("X", st);
        app.after_text_insert();
        assert!(app.doc().paras[0].chars[2].style.bold);
        let (chunks2, cur2) = app.build_reveal_chunks();
        assert_eq!(chunks2[cur2.unwrap()].text, "[Bold Off]");
        assert!(matches!(chunks2[cur2.unwrap()].action, CodeAction::InlineAttr { .. }));
    }

    #[test]
    fn reveal_codes_deletes_exact_code_under_or_left_of_cursor() {
        let ctx = eframe::egui::Context::default();
        let mut d = Doc::new("DELCODE.ODT");
        let bold_ital = Style {
            bold: true,
            italic: true,
            ..Style::default()
        };
        d.paras[0].align = Align::Center;
        d.insert_text("Hi", bold_ital);
        let mut app = make_test_app(d, true);

        // Click [Center] and delete forward.
        let (chunks, _) = app.build_reveal_chunks();
        let ctr = chunks.iter().position(|c| c.text == "[Center]").unwrap();
        app.apply_code_click(ctr);
        app.handle_key(Key::Delete, Modifiers::NONE, false, &ctx);
        assert_eq!(app.doc().paras[0].align, Align::Left);

        // Click [Bold Off] and press Delete -> removes Bold only, keeps Italic.
        let (chunks2, _) = app.build_reveal_chunks();
        let bold_off = chunks2.iter().position(|c| c.text == "[Bold Off]").unwrap();
        app.apply_code_click(bold_off);
        app.handle_key(Key::Delete, Modifiers::NONE, false, &ctx);
        assert!(!app.doc().paras[0].chars[0].style.bold);
        assert!(app.doc().paras[0].chars[0].style.italic);

        // Click [HRt] (immediately after [Ital Off]) and press Backspace -> removes Italic.
        let (chunks3, _) = app.build_reveal_chunks();
        let hrt = chunks3.iter().position(|c| c.text == "[HRt]").unwrap();
        app.apply_code_click(hrt);
        app.handle_key(Key::Backspace, Modifiers::NONE, false, &ctx);
        assert!(!app.doc().paras[0].chars[0].style.italic);
    }

    #[test]
    fn reveal_codes_table_cell_has_cell_end_stop() {
        let ctx = eframe::egui::Context::default();
        let mut d = Doc::new("TBLRC.ODT");
        d.insert_table(1, 1, true, false);
        let bold = Style {
            bold: true,
            ..Style::default()
        };
        d.insert_text("AI", bold);
        let mut app = make_test_app(d, true);
        app.set_cursor(Pos::cell(0, 0, 0, 2), false);

        let (chunks, _) = app.build_reveal_chunks();
        let bold_off = chunks.iter().position(|c| c.text == "[Bold Off]").unwrap();
        let cell_end = chunks.iter().position(|c| c.text == "[Cell End]").unwrap();
        assert_eq!(cell_end, bold_off + 1);

        // Click [Bold Off] -> inside bold; ArrowRight -> [Cell End] -> plain!
        app.apply_code_click(bold_off);
        assert!(app.typing.bold);
        app.handle_key(Key::ArrowRight, Modifiers::NONE, false, &ctx);
        assert!(!app.typing.bold);
        let (_, cur) = app.build_reveal_chunks();
        assert_eq!(chunks[cur.unwrap()].text, "[Cell End]");
    }
}
