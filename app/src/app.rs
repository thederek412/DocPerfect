//! The application: classic terminal-style chrome, editing, menus, dialogs,
//! spell checking, print preview and the screenshot mode.

use crate::chrome;
use crate::dict::{self, Dictionary, Miss};
use crate::model::{Align, Doc, Pos, Style};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    NewDoc,
    Open,
    Save,
    SaveAs,
    TextOut,
    Summary,
    PrintPreview,
    PrintPdf,
    PageSetup,
    Setup,
    Exit,
    Undo,
    Redo,
    SelectBlock,
    SelectAll,
    Copy,
    Cut,
    Paste,
    EraseBlock,
    Reveal,
    Find,
    FindNext,
    Replace,
    Center,
    FlushRight,
    AlignLeft,
    PageBreak,
    Spacing(u8),
    Date,
    Time,
    WordCount,
    Spell,
    Thesaurus,
    SwitchDoc,
    Bold,
    Underline,
    Italic,
    Normal,
    BaseFont,
    Help,
    KeyGuide,
    WelcomeNote,
    About,
    Larger,
    Smaller,
    Top,
    Bottom,
    WordLeft,
    WordRight,
}

struct MenuItem {
    label: &'static str,
    shortcut: &'static str,
    cmd: Cmd,
}

enum Row {
    Item(MenuItem),
    Sep,
}

struct MenuDef {
    title: &'static str,
    rows: Vec<Row>,
}

fn item(label: &'static str, shortcut: &'static str, cmd: Cmd) -> Row {
    Row::Item(MenuItem {
        label,
        shortcut,
        cmd,
    })
}

fn menus() -> Vec<MenuDef> {
    vec![
        MenuDef {
            title: "File",
            rows: vec![
                item("New Document", "Ctrl+N", Cmd::NewDoc),
                item("Open...", "Ctrl+O / F5", Cmd::Open),
                Row::Sep,
                item("Save", "F10", Cmd::Save),
                item("Save As...", "", Cmd::SaveAs),
                item("Text Out...", "", Cmd::TextOut),
                Row::Sep,
                item("Document Summary...", "", Cmd::Summary),
                item("Print Preview...", "Shift+F7", Cmd::PrintPreview),
                item("Export to PDF...", "", Cmd::PrintPdf),
                item("Page Setup...", "", Cmd::PageSetup),
                Row::Sep,
                item("Setup...", "Shift+F1", Cmd::Setup),
                item("Exit", "F7", Cmd::Exit),
            ],
        },
        MenuDef {
            title: "Edit",
            rows: vec![
                item("Undo", "Ctrl+Z", Cmd::Undo),
                item("Redo", "Ctrl+Y", Cmd::Redo),
                Row::Sep,
                item("Select Block", "Alt+F4", Cmd::SelectBlock),
                item("Select All", "Ctrl+A", Cmd::SelectAll),
                Row::Sep,
                item("Copy", "Ctrl+C", Cmd::Copy),
                item("Cut", "Ctrl+X", Cmd::Cut),
                item("Paste", "Ctrl+V", Cmd::Paste),
                item("Erase Block", "Del", Cmd::EraseBlock),
                Row::Sep,
                item("Find...", "F2", Cmd::Find),
                item("Find Next", "F2", Cmd::FindNext),
                item("Replace...", "Alt+F2", Cmd::Replace),
                Row::Sep,
                item("Reveal Codes", "Alt+F3", Cmd::Reveal),
                Row::Sep,
                item("Go to Beginning", "Ctrl+Home", Cmd::Top),
                item("Go to End", "Ctrl+End", Cmd::Bottom),
            ],
        },
        MenuDef {
            title: "Layout",
            rows: vec![
                item("Center", "Shift+F6", Cmd::Center),
                item("Flush Right", "Alt+F6", Cmd::FlushRight),
                item("Align Left", "", Cmd::AlignLeft),
                Row::Sep,
                item("Hard Page Break", "Alt+Enter", Cmd::PageBreak),
                Row::Sep,
                item("Single Spacing", "", Cmd::Spacing(100)),
                item("1.5 Line Spacing", "", Cmd::Spacing(150)),
                item("Double Spacing", "", Cmd::Spacing(200)),
                Row::Sep,
                item("Larger Text", "", Cmd::Larger),
                item("Smaller Text", "", Cmd::Smaller),
            ],
        },
        MenuDef {
            title: "Mark",
            rows: vec![
                item("Date", "Shift+F5", Cmd::Date),
                item("Time", "", Cmd::Time),
                item("Page Break", "Alt+Enter", Cmd::PageBreak),
                Row::Sep,
                item("Word Count", "", Cmd::WordCount),
                item("Document Summary...", "", Cmd::Summary),
            ],
        },
        MenuDef {
            title: "Tools",
            rows: vec![
                item("Spell Check...", "Ctrl+F2", Cmd::Spell),
                item("Thesaurus...", "Alt+F1", Cmd::Thesaurus),
                Row::Sep,
                item("Switch Document", "Shift+F3", Cmd::SwitchDoc),
                item("Open...", "Ctrl+O / F5", Cmd::Open),
                Row::Sep,
                item("Setup...", "Shift+F1", Cmd::Setup),
            ],
        },
        MenuDef {
            title: "Font",
            rows: vec![
                item("Base Font...", "Ctrl+F8", Cmd::BaseFont),
                Row::Sep,
                item("Bold", "F6", Cmd::Bold),
                item("Underline", "F8", Cmd::Underline),
                item("Italic", "Ctrl+I", Cmd::Italic),
                item("Normal", "Ctrl+0", Cmd::Normal),
                Row::Sep,
                item("Larger Text", "", Cmd::Larger),
                item("Smaller Text", "", Cmd::Smaller),
            ],
        },
        MenuDef {
            title: "Graphics",
            rows: vec![
                item("Print Preview...", "Shift+F7", Cmd::PrintPreview),
                item("Export to PDF...", "", Cmd::PrintPdf),
                Row::Sep,
                item("Page Setup...", "", Cmd::PageSetup),
            ],
        },
        MenuDef {
            title: "Help",
            rows: vec![
                item("Help", "F3", Cmd::Help),
                item("Key Guide", "", Cmd::KeyGuide),
                item("Welcome Note", "", Cmd::WelcomeNote),
                Row::Sep,
                item("About DocPerfect", "", Cmd::About),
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

struct ThState {
    query: String,
    results: Vec<String>,
    sel: usize,
    edited: bool,
    word_para: usize,
    word_start: usize,
    word_end: usize,
    original: String,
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
}

const FONT_ROWS: usize = 14;

enum Overlay {
    None,
    Prompt(PromptState),
    Files(FileState),
    Help(usize),
    Preview(usize),
    Spell(SpellState),
    Thesaurus(ThState),
    PageSetup(usize),
    Setup(usize),
    Summary,
    About,
    Replace(ReplaceState),
    Fonts(FontState),
    ConfirmExit(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiMode {
    Normal,
    Menu,
    Prompt,
    Files,
    Help,
    Preview,
    Spell,
    Thesaurus,
    PageSetup,
    Setup,
    Summary,
    About,
    Replace,
    Fonts,
    ConfirmExit,
}

// ---------------------------------------------------------------------------
// Layout helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct VLine {
    para: usize,
    start: usize,
    end: usize,
}

fn layout_doc(doc: &Doc, cols: usize) -> Vec<VLine> {
    let mut out = Vec::new();
    let cols = cols.max(12);
    for (pi, p) in doc.paras.iter().enumerate() {
        let indent = p.indent as usize;
        let avail = cols.saturating_sub(indent + 1).max(12);
        if p.chars.is_empty() {
            out.push(VLine {
                para: pi,
                start: 0,
                end: 0,
            });
            continue;
        }
        let len = p.chars.len();
        let mut start = 0;
        while start < len {
            let mut end = (start + avail).min(len);
            if end < len {
                let mut space = None;
                for k in (start..end).rev() {
                    if p.chars[k].c == ' ' {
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
            out.push(VLine {
                para: pi,
                start,
                end,
            });
            if end >= len {
                break;
            }
            start = if p.chars[end].c == ' ' { end + 1 } else { end };
        }
    }
    if out.is_empty() {
        out.push(VLine {
            para: 0,
            start: 0,
            end: 0,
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

fn line_for_pos(lines: &[VLine], pos: Pos) -> usize {
    let mut fallback = 0;
    for (i, l) in lines.iter().enumerate() {
        if l.para != pos.p {
            continue;
        }
        fallback = i;
        if pos.c >= l.start && pos.c < l.end {
            return i;
        }
        if pos.c == l.end {
            if let Some(next) = lines.get(i + 1) {
                if next.para == pos.p && next.start == pos.c {
                    continue;
                }
            }
            return i;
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

fn current_word(doc: &Doc, pos: Pos) -> (usize, usize, String) {
    let p = &doc.paras[pos.p];
    let mut start = pos.c.min(p.chars.len());
    if start > 0 && (start == p.chars.len() || !p.chars[start].c.is_alphabetic()) {
        start -= 1;
    }
    while start > 0 && p.chars[start - 1].c.is_alphabetic() {
        start -= 1;
    }
    let mut end = start;
    while end < p.chars.len() && p.chars[end].c.is_alphabetic() {
        end += 1;
    }
    let word: String = p.chars[start..end].iter().map(|c| c.c).collect();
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
    /// Vertical offset that centres the small glyphs in their cell.
    text_dy: f32,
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
    Pointer(Pos, bool),
    DragStart(Pos),
    Scroll(i32),
    FileSelect(usize),
    FileActivate,
    FileParent,
    FileRefresh,
    OverlayClose,
    HelpPage(i32),
    PreviewPage(i32),
    PageSetupAdjust(usize, i32),
    SetupAdjust(i32),
    SetupFolder,
    SpellSelect(usize),
    SpellChange,
    SpellIgnore,
    SpellAdd,
    ThSelect(usize),
    ThApply,
    ReplaceOne,
    ReplaceAll,
    FontSelect(usize),
    FontApply,
    FontScroll(i32),
    ConfirmSave,
    ConfirmDiscard,
}

struct CodeChunk {
    text: String,
    is_code: bool,
    pos: Pos,
}

pub struct App {
    docs: Vec<Doc>,
    active: usize,
    overlay: Overlay,
    menus: Vec<MenuDef>,
    menu: Option<usize>,
    menu_sel: usize,
    typing: Style,
    typeover: bool,
    theme_idx: usize,
    font_size: f32,
    default_font: usize,
    show_legend: bool,
    show_codes: bool,
    status: String,
    status_until: f64,
    time: f64,
    doc_dir: PathBuf,
    cfg_dir: PathBuf,
    last_title: String,
    dict: Dictionary,
    preview: Option<Preview>,
    pending_preview: bool,
    last_search: String,
    esc_at: Option<f64>,
    f3_at: f64,
    f3_count: u32,
    lines: Vec<VLine>,
    rows: usize,
    goal_col: Option<usize>,
    sel_anchor: Option<Pos>,
    clipboard: String,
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
    ) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let cfg_dir = config_dir();
        let _ = std::fs::create_dir_all(&cfg_dir);
        let mut theme_idx = 0usize;
        let mut font_size = 24.0f32;
        let default_font = theme::DEFAULT_FONT;
        let mut show_legend = false;
        let mut doc_dir = None;

        if screenshot.is_none() {
            if let Ok(text) = std::fs::read_to_string(cfg_dir.join("settings.txt")) {
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        match k.trim() {
                            "theme" => theme_idx = v.trim().parse().unwrap_or(0),
                            "font" => font_size = v.trim().parse().unwrap_or(24.0),
                            "legend" => show_legend = v.trim() != "0",
                            "docdir" => doc_dir = Some(PathBuf::from(v.trim())),
                            _ => {}
                        }
                    }
                }
            }
        }
        theme_idx = theme_idx.min(PALETTES.len() - 1);
        font_size = font_size.clamp(12.0, 32.0);

        let doc_dir = doc_dir.unwrap_or_else(|| {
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
                let mut d = Doc::from_markup("RECOVERED.WPD", &text);
                if d.char_count() > 0 {
                    d.dirty = true;
                    recovered = true;
                    docs.push(d);
                }
            }
        }
        if docs.is_empty() {
            let mut d = Doc::new("DOC1.WPD");
            d.base_font = default_font;
            docs.push(d);
        }

        let mut app = Self {
            docs,
            active: 0,
            overlay: Overlay::None,
            menus: menus(),
            menu: None,
            menu_sel: 0,
            typing: Style::default(),
            typeover: false,
            theme_idx,
            font_size,
            default_font,
            show_legend,
            show_codes: false,
            status: String::new(),
            status_until: 0.0,
            time: 0.0,
            doc_dir,
            cfg_dir,
            last_title: String::new(),
            dict,
            preview: None,
            pending_preview: false,
            last_search: String::new(),
            esc_at: None,
            f3_at: -10.0,
            f3_count: 0,
            lines: Vec::new(),
            rows: 20,
            goal_col: None,
            sel_anchor: None,
            clipboard: String::new(),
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
            app.docs = vec![Doc::new("DOC1.WPD")];
            app.docs[0].base_font = theme::DEFAULT_FONT;
            app.docs[0].cursor = Pos::default();
            app.docs[0].scroll = 0;
        }
        if show_fonts {
            app.open_fonts();
        }
        if show_preview {
            let mut d = Doc::welcome();
            d.base_font =
                theme::urw_index("Palatino-Roman").unwrap_or(theme::DEFAULT_FONT);
            app.docs = vec![d];
            app.active = 0;
            app.docs[0].scroll = 0;
            app.pending_preview = true;
        }
        if show_codes {
            app.show_codes = true;
            if app.docs[0].char_count() == 0 {
                let mut d = Doc::welcome();
                if let Some(helv) = theme::urw_index("Helvetica") {
                    d.block = Some((Pos { p: 0, c: 0 }, Pos { p: 0, c: 23 }));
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
        // Start with a clean view of the top of the document.  In the
        // welcome note, put the cursor in the first ordinary paragraph.
        app.docs[app.active].scroll = 0;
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
            Overlay::Prompt(_) => UiMode::Prompt,
            Overlay::Files(_) => UiMode::Files,
            Overlay::Help(_) => UiMode::Help,
            Overlay::Preview(_) => UiMode::Preview,
            Overlay::Spell(_) => UiMode::Spell,
            Overlay::Thesaurus(_) => UiMode::Thesaurus,
            Overlay::PageSetup(_) => UiMode::PageSetup,
            Overlay::Setup(_) => UiMode::Setup,
            Overlay::Summary => UiMode::Summary,
            Overlay::About => UiMode::About,
            Overlay::Replace(_) => UiMode::Replace,
            Overlay::Fonts(_) => UiMode::Fonts,
            Overlay::ConfirmExit(_) => UiMode::ConfirmExit,
        }
    }

    fn metrics(&self, ctx: &egui::Context) -> Metrics {
        // The original terminal cell was 12 x 23 pixels. Terminus has the right
// 1:2 character shape, but its glyphs are drawn a little smaller than the
// cell so there is generous leading below each line.
        let glyph = (self.font_size * 0.875).max(9.0);
        let font = FontId::new(glyph, theme::mono_family(Style::default()));
        let natural = ctx.fonts(|f| f.glyph_width(&font, 'M')).max(4.0);
        let char_w = (self.font_size * 0.5).max(natural).max(5.0);
        let spacing = self.doc().spacing.clamp(100, 200) as f32 / 100.0;
        let cell = (self.font_size * 23.0 / 24.0).round().max(10.0);
        let line_h = cell * spacing;
        let text_dy = ((line_h - glyph * 0.76) * 0.5).max(0.0);
        let legend_size = (self.font_size - 6.0).clamp(9.0, 16.0);
        Metrics {
            size: self.font_size,
            glyph,
            text_dy,
            char_w,
            line_h,
            legend_size,
            legend_line_h: legend_size * 1.5,
        }
    }

    fn geometry(&self, screen: Rect, m: &Metrics) -> Geo {
        let screen = chrome::content_rect(screen);
        let bar_h = m.line_h;
        let status_h = m.line_h;
        let legend_h = if self.show_legend {
            m.legend_line_h * 2.0 + 8.0
        } else {
            0.0
        };
        let grid_left = screen.left() + chrome::PAD;
        let grid_top = screen.top() + chrome::PAD;
        let cols_by_width = (((screen.width() - chrome::PAD * 2.0) / m.char_w).floor() as usize)
            .max(20);
        let content_cols = cols_by_width;
        let avail_h = (screen.height() - chrome::PAD * 2.0 - legend_h).max(m.line_h * 3.0);
        let rows = ((avail_h / m.line_h).floor() as usize).max(3);
        let grid_h = rows as f32 * m.line_h;
        let bottom = grid_top + grid_h;
        let text = Rect::from_min_max(
            Pos2::new(grid_left, grid_top + bar_h),
            Pos2::new(grid_left + content_cols as f32 * m.char_w, bottom - status_h),
        );
        Geo {
            screen,
            bar_h,
            text,
            text_left: grid_left,
            content_cols,
            rows: rows.saturating_sub(2),
            status_y: bottom - status_h,
            status_h,
            legend_y: bottom,
        }
    }

    // ----- persistence -------------------------------------------------

    fn save_settings(&self) {
        let text = format!(
            "theme={}\nfont={}\nlegend={}\ndocdir={}\n",
            self.theme_idx,
            self.font_size,
            if self.show_legend { 1 } else { 0 },
            self.doc_dir.display()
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
        self.menu = None;
        match cmd {
            Cmd::NewDoc => {
                if self.docs.len() >= 4 {
                    self.flash("Four documents are already open");
                } else {
                    let n = self.docs.len() + 1;
                    let mut d = Doc::new(&format!("DOC{}.WPD", n));
                    d.base_font = self.default_font;
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                    self.typing = Style::default();
                    self.show_codes = false;
                    self.doc_mut().scroll = 0;
                }
            }
            Cmd::Open => self.open_files(FileMode::Open),
            Cmd::Save => self.save_active(ctx),
            Cmd::SaveAs => self.prompt_save_as(),
            Cmd::TextOut => {
                let text = self.doc_dir.join("EXPORT.TXT").display().to_string();
                self.prompt(PromptKind::TextOut, "Text Out to file:", &text);
            }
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
                    self.flash("Undo");
                } else {
                    self.flash("Nothing to undo");
                }
            }
            Cmd::Redo => {
                if self.doc_mut().redo() {
                    self.flash("Redo");
                } else {
                    self.flash("Nothing to redo");
                }
            }
            Cmd::SelectBlock => self.toggle_block(),
            Cmd::SelectAll => {
                self.doc_mut().select_all();
                self.sel_anchor = Some(Pos::default());
            }
            Cmd::Copy => self.copy_block(ctx),
            Cmd::Cut => {
                self.copy_block(ctx);
                if self.doc().has_block() {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_block();
                }
            }
            Cmd::Paste => {
                let text = self.clipboard.clone();
                if !text.is_empty() {
                    let style = self.typing;
                    self.doc_mut().begin_action();
                    self.doc_mut().insert_text(&text, style);
                }
            }
            Cmd::EraseBlock => {
                if self.doc().has_block() {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_block();
                } else {
                    self.flash("No block selected");
                }
            }
            Cmd::Reveal => {
                self.show_codes = !self.show_codes;
                self.flash(if self.show_codes {
                    "Reveal codes on"
                } else {
                    "Reveal codes off"
                });
            }
            Cmd::Find => {
                let last = self.last_search.clone();
                self.prompt(PromptKind::Find, "Find:", &last);
            }
            Cmd::FindNext => {
                if self.last_search.is_empty() {
                    self.prompt(PromptKind::Find, "Find:", "");
                } else {
                    let needle = self.last_search.clone();
                    self.find_from(&needle, false);
                }
            }
            Cmd::Replace => self.open_replace(),
            Cmd::Center => self.set_align(Align::Center),
            Cmd::FlushRight => self.set_align(Align::Right),
            Cmd::AlignLeft => self.set_align(Align::Left),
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
            }
            Cmd::Time => {
                let t = time_string();
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text(&t, style);
            }
            Cmd::WordCount => {
                let words = self.doc().word_count();
                let chars = self.doc().char_count();
                self.flash(format!("{} words, {} characters", words, chars));
            }
            Cmd::Spell => self.open_spell(),
            Cmd::Thesaurus => self.open_thesaurus(),
            Cmd::SwitchDoc => {
                if self.docs.len() > 1 {
                    self.active = (self.active + 1) % self.docs.len();
                    self.typing = self.doc().style_at_cursor();
                    self.show_codes = false;
                    self.flash(format!("Doc {}", self.active + 1));
                } else {
                    self.flash("Only one document is open");
                }
            }
            Cmd::Bold => self.toggle_style(0),
            Cmd::Underline => self.toggle_style(1),
            Cmd::Italic => self.toggle_style(2),
            Cmd::Normal => {
                self.typing = Style::default();
                if self.doc().has_block() {
                    self.doc_mut().begin_action();
                    self.doc_mut().set_style_on_block(Style::default());
                }
                self.flash("Normal text");
            }
            Cmd::BaseFont => self.open_fonts(),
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
                self.typing = Style::default();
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
                let end = Pos {
                    p: self.doc().paras.len() - 1,
                    c: self.doc().paras[self.doc().paras.len() - 1].chars.len(),
                };
                self.set_cursor(end, false);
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
        }
    }

    fn step_text_size(&mut self, larger: bool) {
        let cur_size = self.doc().size_at_cursor();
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

        let doc = self.doc_mut();
        doc.begin_action();
        if doc.has_block() {
            doc.set_size_on_block(Some(new_size));
            doc.block = None;
        } else if doc.cursor == Pos::default() {
            doc.base_size = new_size;
            doc.set_size_from_cursor(Some(new_size));
        } else {
            doc.set_size_from_cursor(Some(new_size));
        }
        self.typing.size = Some(new_size);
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
                let mut first = Style::default();
                if let Some(c) = doc.paras[a.p].chars.get(a.c) {
                    first = c.style;
                }
                let mut new_style = first;
                match which {
                    0 => new_style.bold = !first.bold,
                    1 => new_style.underline = !first.underline,
                    _ => new_style.italic = !first.italic,
                }
                for p in a.p..=b.p.min(doc.paras.len().saturating_sub(1)) {
                    let para = &mut doc.paras[p];
                    let start = if p == a.p {
                        a.c.min(para.chars.len())
                    } else {
                        0
                    };
                    let end = if p == b.p {
                        b.c.min(para.chars.len())
                    } else {
                        para.chars.len()
                    };
                    for ch in &mut para.chars[start..end] {
                        match which {
                            0 => ch.style.bold = new_style.bold,
                            1 => ch.style.underline = new_style.underline,
                            _ => ch.style.italic = new_style.italic,
                        }
                    }
                }
            }
        } else {
            match which {
                0 => self.typing.bold = !self.typing.bold,
                1 => self.typing.underline = !self.typing.underline,
                _ => self.typing.italic = !self.typing.italic,
            }
            let on = match which {
                0 => self.typing.bold,
                1 => self.typing.underline,
                _ => self.typing.italic,
            };
            let name = match which {
                0 => "Bold",
                1 => "Underline",
                _ => "Italic",
            };
            self.flash(format!("{} {}", name, if on { "on" } else { "off" }));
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
                if self.doc().dirty && self.doc().char_count() == 0 && self.doc().path.is_none() {
                    self.docs[self.active] = d;
                } else if self.docs.len() < 4 {
                    self.docs.push(d);
                    self.active = self.docs.len() - 1;
                } else {
                    self.docs[self.active] = d;
                }
                self.typing = Style::default();
                self.show_codes = false;
                self.overlay = Overlay::None;
                self.flash(format!("Opened {}", self.doc().name));
            }
            Err(e) => self.flash(format!("Could not open: {}", e)),
        }
    }

    fn save_as_path(&mut self, path: PathBuf) {
        let mut path = path;
        Self::ensure_ext(&mut path, "wpd");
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
        let p = preview::build(ctx, self.doc(), 12.0, &self.doc().name);
        self.preview = Some(p);
        self.overlay = Overlay::Preview(0);
    }

    fn open_fonts(&mut self) {
        let sel = self.doc().font_at_cursor().min(theme::URW_FACES.len() - 1);
        let scroll = sel
            .saturating_sub(FONT_ROWS / 2)
            .min(theme::URW_FACES.len().saturating_sub(FONT_ROWS));
        self.overlay = Overlay::Fonts(FontState { sel, scroll });
    }

    fn apply_font(&mut self) {
        let index = match &self.overlay {
            Overlay::Fonts(f) => f.sel.min(theme::URW_FACES.len() - 1),
            _ => return,
        };
        let doc = self.doc_mut();
        doc.begin_action();
        if doc.has_block() {
            doc.set_font_on_block(Some(index));
            doc.block = None;
        } else if doc.cursor == Pos::default() {
            doc.base_font = index;
            doc.set_font_from_cursor(Some(index));
        } else {
            doc.set_font_from_cursor(Some(index));
        }
        self.typing.font = Some(index);
        self.overlay = Overlay::None;
        self.save_settings();
        let name = theme::URW_FACES[index].wp_name;
        self.flash(format!("Font: {}", name));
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

    fn open_spell(&mut self) {
        let list = dict::find_misspellings(self.doc(), &self.dict);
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
            let style = self.doc().paras[a.p]
                .chars
                .get(a.c)
                .map(|c| c.style)
                .unwrap_or_default();
            self.doc_mut().begin_action();
            let d = self.doc_mut();
            d.block = Some((a, b));
            d.delete_block();
            d.cursor = a;
            d.insert_text(&repl, style);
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
            let style = self.doc().paras[a.p]
                .chars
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
        if let Overlay::Replace(r) = &mut self.overlay {
            r.message = format!("Replaced {}", count);
        }
    }

    // ----- spell / thesaurus actions -----------------------------------

    fn spell_refresh(&mut self) {
        let list = dict::find_misspellings(self.doc(), &self.dict);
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
        let style = self.doc().paras[miss.p]
            .chars
            .get(miss.start)
            .map(|c| c.style)
            .unwrap_or_default();
        let d = self.doc_mut();
        d.begin_action();
        d.block = Some((
            Pos {
                p: miss.p,
                c: miss.start,
            },
            Pos {
                p: miss.p,
                c: miss.end,
            },
        ));
        d.delete_block();
        d.cursor = Pos {
            p: miss.p,
            c: miss.start,
        };
        d.insert_text(&replacement, style);
        if let Overlay::Spell(st) = &mut self.overlay {
            st.total += 1;
        }
        self.spell_refresh();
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
        let (replacement, word_para, word_start, word_end) = {
            let Overlay::Thesaurus(t) = &self.overlay else {
                return;
            };
            let Some(word) = t.results.get(t.sel).cloned() else {
                return;
            };
            (word, t.word_para, t.word_start, t.word_end)
        };
        let style = self.doc().paras[word_para]
            .chars
            .get(word_start)
            .map(|c| c.style)
            .unwrap_or_default();
        let d = self.doc_mut();
        d.begin_action();
        d.block = Some((
            Pos {
                p: word_para,
                c: word_start,
            },
            Pos {
                p: word_para,
                c: word_end,
            },
        ));
        d.delete_block();
        d.cursor = Pos {
            p: word_para,
            c: word_start,
        };
        d.insert_text(&replacement, style);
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
            UiMode::Menu => self.handle_menu(&events, ctx),
            UiMode::Prompt => self.handle_prompt(&events, ctx),
            UiMode::Files => self.handle_files(&events, ctx),
            UiMode::Help => self.handle_help(&events),
            UiMode::Preview => self.handle_preview(&events, ctx),
            UiMode::Spell => self.handle_spell(&events),
            UiMode::Thesaurus => self.handle_thesaurus(&events),
            UiMode::PageSetup => self.handle_page_setup(&events),
            UiMode::Setup => self.handle_setup(&events, ctx),
            UiMode::Summary | UiMode::About => self.handle_simple(&events),
            UiMode::Replace => self.handle_replace(&events),
            UiMode::Fonts => self.handle_fonts(&events),
            UiMode::ConfirmExit => self.handle_confirm(&events, ctx),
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

    fn handle_menu(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut chosen: Option<Cmd> = None;
        for ev in events {
            let Some(cur) = self.menu else {
                break;
            };
            match ev {
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => self.menu = None,
                egui::Event::Key {
                    key: Key::ArrowLeft,
                    pressed: true,
                    ..
                } => {
                    let n = self.menus.len();
                    let next = (cur + n - 1) % n;
                    self.menu = Some(next);
                    self.menu_sel = first_item(&self.menus[next]).unwrap_or(0);
                }
                egui::Event::Key {
                    key: Key::ArrowRight,
                    pressed: true,
                    ..
                } => {
                    let next = (cur + 1) % self.menus.len();
                    self.menu = Some(next);
                    self.menu_sel = first_item(&self.menus[next]).unwrap_or(0);
                }
                egui::Event::Key {
                    key: Key::ArrowDown,
                    pressed: true,
                    ..
                } => {
                    self.menu_sel = step_item(&self.menus[cur], self.menu_sel, 1);
                }
                egui::Event::Key {
                    key: Key::ArrowUp,
                    pressed: true,
                    ..
                } => {
                    self.menu_sel = step_item(&self.menus[cur], self.menu_sel, -1);
                }
                egui::Event::Key {
                    key: Key::Enter,
                    pressed: true,
                    ..
                } => {
                    if let Some(cmd) = self.menus[cur].rows.get(self.menu_sel).and_then(|r| match r {
                        Row::Item(it) => Some(it.cmd),
                        Row::Sep => None,
                    }) {
                        chosen = Some(cmd);
                    }
                }
                egui::Event::Text(t) => {
                    if let Some(c) = t.chars().next() {
                        if let Some(idx) = self.menus[cur].rows.iter().position(|r| match r {
                            Row::Item(it) => {
                                it.label.chars().next().unwrap_or(' ').eq_ignore_ascii_case(&c)
                            }
                            Row::Sep => false,
                        }) {
                            self.menu_sel = idx;
                            if let Some(cmd) = match &self.menus[cur].rows[idx] {
                                Row::Item(it) => Some(it.cmd),
                                Row::Sep => None,
                            } {
                                chosen = Some(cmd);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(cmd) = chosen {
            self.menu = None;
            self.exec(cmd, ctx);
        }
    }

    fn handle_editor(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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
                    self.doc_mut().begin_typing();
                    if self.typeover {
                        self.doc_mut().overwrite_text(t, style);
                    } else {
                        self.doc_mut().insert_text(t, style);
                    }
                    self.after_edit();
                }
                egui::Event::Paste(t) => {
                    let style = self.typing;
                    self.doc_mut().begin_action();
                    self.doc_mut().insert_text(t, style);
                    self.after_edit();
                }
                egui::Event::Copy => self.copy_block(ctx),
                egui::Event::Cut => {
                    self.copy_block(ctx);
                    if self.doc().has_block() {
                        self.doc_mut().begin_action();
                        self.doc_mut().delete_block();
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
                    self.handle_key(*key, *modifiers, *repeat, ctx);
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
                if shift {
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
                if shift {
                    self.exec(Cmd::PrintPreview, ctx);
                } else {
                    self.exec(Cmd::Exit, ctx);
                }
                return;
            }
            Key::F8 => {
                if ctrl {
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
                if shift {
                    self.exec(Cmd::Open, ctx);
                } else {
                    self.exec(Cmd::Save, ctx);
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
                    self.exec(Cmd::PrintPreview, ctx);
                    return;
                }
                Key::F2 => {
                    self.exec(Cmd::Spell, ctx);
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
                    self.exec(Cmd::Underline, ctx);
                    return;
                }
                Key::I => {
                    self.exec(Cmd::Italic, ctx);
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
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_word_back();
                    self.after_edit();
                    return;
                }
                Key::Delete => {
                    self.doc_mut().begin_action();
                    self.doc_mut().delete_word_forward();
                    self.after_edit();
                    return;
                }
                Key::Enter => {
                    self.exec(Cmd::PageBreak, ctx);
                    return;
                }
                _ => {}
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
                self.esc_at = None;
                return;
            }
            Key::Enter => {
                let style = self.typing;
                self.doc_mut().begin_typing();
                if alt {
                    self.doc_mut().insert_page_break();
                } else {
                    self.doc_mut().insert_text("\n", style);
                }
                self.after_edit();
                return;
            }
            Key::Tab => {
                let style = self.typing;
                self.doc_mut().begin_typing();
                self.doc_mut().insert_text("\t", style);
                self.after_edit();
                return;
            }
            Key::Backspace => {
                if self.show_codes && self.doc_mut().delete_code_back() {
                    self.flash("Code deleted");
                    self.after_edit();
                    return;
                }
                self.begin_delete();
                self.doc_mut().backspace();
                self.after_edit();
                return;
            }
            Key::Delete => {
                if self.show_codes && self.doc_mut().delete_code_forward() {
                    self.flash("Code deleted");
                    self.after_edit();
                    return;
                }
                self.begin_delete();
                self.doc_mut().delete_forward();
                self.after_edit();
                return;
            }
            Key::ArrowLeft => {
                let extend = shift || self.doc().has_block();
                let mut d = self.docs[self.active].clone_for_move();
                d.left();
                let p = d.cursor;
                self.set_cursor(p, extend);
                return;
            }
            Key::ArrowRight => {
                let extend = shift || self.doc().has_block();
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
                let line = line_for_pos(&self.lines, self.doc().cursor);
                let l = self.lines[line];
                let p = Pos {
                    p: l.para,
                    c: l.start,
                };
                let extend = shift;
                self.set_cursor(p, extend);
                return;
            }
            Key::End => {
                let line = line_for_pos(&self.lines, self.doc().cursor);
                let l = self.lines[line];
                let p = Pos {
                    p: l.para,
                    c: l.end,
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
                    }
                }
                return;
            }
            _ => {}
        }
    }

    fn vertical_move(&mut self, dir: i32, extend: bool) {
        let cur = self.doc().cursor;
        let line = line_for_pos(&self.lines, cur);
        let col = self
            .goal_col
            .unwrap_or_else(|| cur.c.saturating_sub(self.lines[line].start));
        let target = line as i32 + dir;
        if target < 0 || target as usize >= self.lines.len() {
            return;
        }
        let l = self.lines[target as usize];
        let c = (l.start + col).min(l.end).max(l.start);
        self.goal_col = Some(col);
        self.set_cursor(Pos { p: l.para, c }, extend);
        self.goal_col = Some(col);
    }

    fn page_move(&mut self, dir: i32, extend: bool) {
        let cur = self.doc().cursor;
        let line = line_for_pos(&self.lines, cur);
        let col = cur.c.saturating_sub(self.lines[line].start);
        let step = self.rows.saturating_sub(2).max(1) as i32;
        let target = (line as i32 + dir * step).clamp(0, self.lines.len() as i32 - 1);
        let l = self.lines[target as usize];
        let c = (l.start + col).min(l.end);
        self.set_cursor(Pos { p: l.para, c }, extend);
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
                Self::ensure_ext(&mut path, "wpd");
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
                let p = preview::build(ctx, self.doc(), 12.0, &self.doc().name);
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

    fn handle_preview(&mut self, events: &[egui::Event], ctx: &egui::Context) {
        let mut delta = 0;
        let mut close = false;
        let mut export_pdf = false;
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
                } if !modifiers.ctrl && !modifiers.alt => export_pdf = true,
                egui::Event::Key {
                    key: Key::PageDown | Key::ArrowDown | Key::ArrowRight,
                    pressed: true,
                    ..
                } => delta += 1,
                egui::Event::Key {
                    key: Key::PageUp | Key::ArrowUp | Key::ArrowLeft,
                    pressed: true,
                    ..
                } => delta -= 1,
                egui::Event::Key {
                    key: Key::Home,
                    pressed: true,
                    ..
                } => {
                    self.overlay = Overlay::Preview(0);
                }
                egui::Event::Key {
                    key: Key::End,
                    pressed: true,
                    ..
                } => {
                    let n = self.preview.as_ref().map(|p| p.pages.len()).unwrap_or(1);
                    self.overlay = Overlay::Preview(n.saturating_sub(1));
                }
                _ => {}
            }
        }
        if close {
            self.overlay = Overlay::None;
            return;
        }
        if export_pdf {
            self.exec(Cmd::PrintPdf, ctx);
            return;
        }
        if delta != 0 {
            if let Overlay::Preview(page) = &self.overlay {
                let n = self.preview.as_ref().map(|p| p.pages.len()).unwrap_or(1) as i32;
                let p = (*page as i32 + delta).clamp(0, n - 1) as usize;
                self.overlay = Overlay::Preview(p);
            }
        }
    }

    fn handle_spell(&mut self, events: &[egui::Event]) {
        let mut change = false;
        let mut ignore = false;
        let mut add = false;
        let mut close = false;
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
                    egui::Event::Text(t) => match t.to_lowercase().as_str() {
                        "i" => ignore = true,
                        "a" => add = true,
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if change {
            self.spell_change();
        } else if ignore {
            self.spell_ignore();
        } else if add {
            self.spell_add();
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
                    } => *sel = (*sel + 1) % 4,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 3) % 4,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => {
                        if *sel == 1 {
                            vdelta = -1;
                        } else if *sel == 0 {
                            delta = -1;
                        } else if *sel == 2 {
                            delta = -1;
                        }
                    }
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } => {
                        if *sel == 1 {
                            vdelta = 1;
                        } else if *sel == 0 {
                            delta = 1;
                        } else if *sel == 2 {
                            delta = 1;
                        }
                    }
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => {
                        if *sel == 3 {
                            folder = true;
                        } else if *sel == 0 {
                            delta = 1;
                        } else if *sel == 1 {
                            vdelta = 1;
                        } else {
                            delta = 1;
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
        if delta != 0 {
            if let Overlay::Setup(sel) = &self.overlay {
                if *sel == 0 {
                    self.theme_idx = ((self.theme_idx as i32 + delta)
                        .rem_euclid(PALETTES.len() as i32)) as usize;
                } else if *sel == 2 {
                    self.show_legend = !self.show_legend;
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
            let n = theme::URW_FACES.len();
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
                    } => f.sel = (f.sel + 1).min(n - 1),
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => f.sel = f.sel.saturating_sub(1),
                    egui::Event::Key {
                        key: Key::PageDown,
                        pressed: true,
                        ..
                    } => f.sel = (f.sel + FONT_ROWS).min(n - 1),
                    egui::Event::Key {
                        key: Key::PageUp,
                        pressed: true,
                        ..
                    } => f.sel = f.sel.saturating_sub(FONT_ROWS),
                    egui::Event::Key {
                        key: Key::Home,
                        pressed: true,
                        ..
                    } => f.sel = 0,
                    egui::Event::Key {
                        key: Key::End,
                        pressed: true,
                        ..
                    } => f.sel = n - 1,
                    egui::Event::Text(t) => {
                        if let Some(c) = t.chars().next() {
                            if let Some(i) = theme::URW_FACES.iter().position(|face| {
                                face.wp_name
                                    .chars()
                                    .next()
                                    .unwrap_or(' ')
                                    .eq_ignore_ascii_case(&c)
                            }) {
                                f.sel = i;
                            }
                        }
                    }
                    _ => {}
                }
            }
            if f.sel < f.scroll {
                f.scroll = f.sel;
            }
            if f.sel >= f.scroll + FONT_ROWS {
                f.scroll = f.sel + 1 - FONT_ROWS;
            }
            f.scroll = f.scroll.min(n.saturating_sub(FONT_ROWS));
        }
        if close {
            self.overlay = Overlay::None;
        } else if apply {
            self.apply_font();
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
                    if let Some(i) = m {
                        self.menu_sel = first_item(&self.menus[i]).unwrap_or(0);
                    }
                }
                Act::MenuSel(i) => self.menu_sel = i,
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
                }
                Act::DragStart(pos) => {
                    self.sel_anchor = Some(pos);
                    let d = self.doc_mut();
                    d.cursor = pos;
                    d.block = None;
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
                Act::FontSelect(i) => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        f.sel = i.min(theme::URW_FACES.len() - 1);
                        if f.sel < f.scroll {
                            f.scroll = f.sel;
                        }
                        if f.sel >= f.scroll + FONT_ROWS {
                            f.scroll = f.sel + 1 - FONT_ROWS;
                        }
                    }
                }
                Act::FontApply => self.apply_font(),
                Act::FontScroll(delta) => {
                    if let Overlay::Fonts(f) = &mut self.overlay {
                        let max = theme::URW_FACES.len().saturating_sub(FONT_ROWS);
                        f.scroll = (f.scroll as i32 + delta).clamp(0, max as i32) as usize;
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
                    }
                }
                Act::PageSetupAdjust(row, delta) => {
                    if let Overlay::PageSetup(sel) = &mut self.overlay {
                        *sel = row.min(5);
                    }
                    self.adjust_page_setup(delta);
                }
                Act::SetupAdjust(delta) => {
                    if let Overlay::Setup(sel) = &self.overlay {
                        if *sel == 0 {
                            self.theme_idx = ((self.theme_idx as i32 + delta)
                                .rem_euclid(PALETTES.len() as i32))
                                as usize;
                        } else if *sel == 1 {
                            self.change_font_size(delta as f32);
                        } else if *sel == 2 {
                            self.show_legend = !self.show_legend;
                        }
                        self.save_settings();
                    }
                }
                Act::SetupFolder => {
                    let text = self.doc_dir.display().to_string();
                    self.prompt(PromptKind::DocFolder, "Document folder:", &text);
                }
                Act::SpellSelect(i) => {
                    if let Overlay::Spell(st) = &mut self.overlay {
                        st.sel = i;
                    }
                }
                Act::SpellChange => self.spell_change(),
                Act::SpellIgnore => self.spell_ignore(),
                Act::SpellAdd => self.spell_add(),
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
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ctx, |ui| {
                let painter = ui.painter().clone();
                self.draw_chrome(ui, &painter, screen);
                painter.rect_filled(geo.screen, 0.0, pal.bg);
                self.draw_bar(ui, &painter, geo, m, &pal, &mut acts);
                if self.mode() != UiMode::Preview {
                    self.draw_text(ui, &painter, geo, m, &pal, &mut acts);
                    let modal = matches!(
                        self.overlay,
                        Overlay::Files(_)
                            | Overlay::Help(_)
                            | Overlay::Spell(_)
                            | Overlay::Thesaurus(_)
                            | Overlay::PageSetup(_)
                            | Overlay::Setup(_)
                            | Overlay::Summary
                            | Overlay::About
                            | Overlay::Replace(_)
                            | Overlay::Fonts(_)
                            | Overlay::ConfirmExit(_)
                    );
                    if !modal {
                        self.draw_status(&painter, geo, m, &pal);
                        self.draw_legend(&painter, geo, m, &pal);
                    }
                    self.draw_menu_dropdown(ui, &painter, geo, m, &pal, &mut acts);
                    match &self.overlay {
                        Overlay::None => {}
                        Overlay::Prompt(p) => draw_prompt(&painter, geo, m, &pal, p, self.time),
                        Overlay::Files(f) => {
                            draw_files(ui, &painter, geo, m, &pal, f, &mut acts)
                        }
                        Overlay::Help(page) => {
                            draw_help(ui, &painter, geo, m, &pal, *page, &mut acts)
                        }
                        Overlay::Spell(st) => draw_spell(
                            ui,
                            &painter,
                            geo,
                            m,
                            &pal,
                            st,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Thesaurus(t) => draw_thesaurus(
                            ui, &painter, geo, m, &pal, t, &mut acts,
                        ),
                        Overlay::PageSetup(sel) => draw_page_setup(
                            ui,
                            &painter,
                            geo,
                            m,
                            &pal,
                            *sel,
                            self.doc(),
                            &mut acts,
                        ),
                        Overlay::Setup(sel) => draw_setup(
                            ui,
                            &painter,
                            geo,
                            m,
                            &pal,
                            *sel,
                            self.theme_idx,
                            self.font_size,
                            self.show_legend,
                            &self.doc_dir,
                            &mut acts,
                        ),
                        Overlay::Summary => {
                            draw_summary(ui, &painter, geo, m, &pal, self.doc(), &mut acts)
                        }
                        Overlay::About => {
                            draw_about(ui, &painter, geo, m, &pal, &mut acts)
                        }
                        Overlay::Replace(r) => {
                            draw_replace(ui, &painter, geo, m, &pal, r, &mut acts)
                        }
                        Overlay::Fonts(f) => draw_fonts(
                            ui,
                            &painter,
                            geo,
                            m,
                            &pal,
                            f,
                            self.doc().base_font,
                            &mut acts,
                        ),
                        Overlay::ConfirmExit(_) => {
                            draw_confirm(ui, &painter, geo, m, &pal, self.doc(), &mut acts)
                        }
                        Overlay::Preview(_) => {}
                    }
                } else {
                    self.draw_preview(ui, &painter, geo, m, &pal, &mut acts);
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
        chrome::draw(painter, screen, "wp");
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
        painter.rect_filled(bar, 0.0, pal.bg);
        let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
        let mut x = geo.text_left;
        for (i, menu) in self.menus.iter().enumerate() {
            let w = (menu.title.chars().count() as f32 + 1.0) * m.char_w;
            let r = Rect::from_min_size(
                Pos2::new(x, bar.top()),
                Vec2::new(w, bar.height()),
            );
            let active = self.menu == Some(i);
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            paint_cells(
                painter,
                r.left(),
                r.top() + m.text_dy,
                menu.title,
                &font,
                if active { pal.sel_fg } else { pal.fg },
                m.char_w,
            );
            if matches!(self.overlay, Overlay::None) {
                let resp = ui.interact(
                    r,
                    Id::new(("menubar", i)),
                    Sense::click(),
                );
                if resp.clicked() {
                    acts.push(Act::Menu(if active { None } else { Some(i) }));
                }
            }
            x += w;
        }
        let prompt = "(Esc,\"=\")";
        paint_cells(
            painter,
            bar.right() - 14.0 - prompt.chars().count() as f32 * m.char_w,
            bar.top() + m.text_dy,
            prompt,
            &font,
            pal.fg,
            m.char_w,
        );
    }

    fn line_x(&self, l: &VLine, geo: &Geo, m: &Metrics, doc: &Doc) -> f32 {
        let p = &doc.paras[l.para];
        let width = l.end - l.start;
        let offset = match p.align {
            Align::Left => 0.0,
            Align::Center => (geo.content_cols as f32 - p.indent as f32 - width as f32).max(0.0) / 2.0,
            Align::Right => (geo.content_cols as f32 - p.indent as f32 - width as f32).max(0.0),
        };
        geo.text_left + (p.indent as f32 + offset) * m.char_w
    }

    fn codes_height(&self, geo: &Geo) -> f32 {
        if self.show_codes {
            (geo.text.height() * 0.36).clamp(90.0, 280.0)
        } else {
            0.0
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
        let sel = doc.selection();
        let cursor_line = line_for_pos(&self.lines, doc.cursor);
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

        let mut y = top - doc.scroll as f32 * m.line_h;
        for (i, l) in self.lines.iter().enumerate() {
            let row_bottom = y + m.line_h;
            if row_bottom > top && y < bottom {
                let p = &doc.paras[l.para];
                let x0 = self.line_x(l, geo, m, doc);
                if p.page_break && l.start == 0 {
                    let ly = y + 1.0;
                    let mut px = geo.text_left;
                    let end = geo.text_left + geo.content_cols as f32 * m.char_w;
                    while px < end {
                        painter.line_segment(
                            [Pos2::new(px, ly), Pos2::new((px + 3.0).min(end), ly)],
                            Stroke::new(1.0_f32, pal.dim),
                        );
                        px += 6.0;
                    }
                    painter.text(
                        Pos2::new(geo.text_left - 8.0, y + m.line_h * 0.5),
                        Align2::RIGHT_CENTER,
                        "HPg",
                        FontId::new(m.size * 0.72, theme::mono_family(Style::default())),
                        pal.dim,
                    );
                }

                // selection extent on this visual line
                let mut sel_lo = None;
                if let Some((a, b)) = sel {
                    if l.para >= a.p && l.para <= b.p {
                        let lo = if l.para == a.p { a.c.max(l.start) } else { l.start };
                        let hi = if l.para == b.p { b.c.min(l.end) } else { l.end };
                        if lo < hi {
                            sel_lo = Some((lo, hi));
                        }
                    }
                }
                if let Some((lo, hi)) = sel_lo {
                    let rx = x0 + (lo - l.start) as f32 * m.char_w;
                    painter.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rx, y + 1.0),
                            Vec2::new((hi - lo) as f32 * m.char_w, m.line_h - 2.0),
                        ),
                        0.0,
                        pal.sel_bg,
                    );
                }

                let mut x = x0;
                let mut idx = l.start;
                while idx < l.end {
                    let selected = sel_lo
                        .map(|(lo, hi)| idx >= lo && idx < hi)
                        .unwrap_or(false);
                    let style = doc.paras[l.para].chars[idx].style;
                    let mut j = idx + 1;
                    while j < l.end {
                        let s2 = doc.paras[l.para].chars[j].style;
                        let sel2 = sel_lo.map(|(lo, hi)| j >= lo && j < hi).unwrap_or(false);
                        if s2 != style || sel2 != selected {
                            break;
                        }
                        j += 1;
                    }
                    let text: String = doc.paras[l.para].chars[idx..j]
                        .iter()
                        .map(|c| c.c)
                        .collect();
                    let font = FontId::new(m.glyph, theme::mono_family(style));
                    let color = if selected { pal.sel_fg } else { pal.fg };
                    paint_cells(painter, x, y + m.text_dy, &text, &font, color, m.char_w);
                    if style.underline {
                        painter.line_segment(
                            [
                                Pos2::new(x, y + m.line_h * 0.86),
                                Pos2::new(
                                    x + (j - idx) as f32 * m.char_w,
                                    y + m.line_h * 0.86,
                                ),
                            ],
                            Stroke::new((m.size * 0.06).max(0.8), color),
                        );
                    }
                    if self.show_codes && j < l.end {
                        let _ = &doc.paras[l.para].chars[j];
                    }
                    x += (j - idx) as f32 * m.char_w;
                    idx = j;
                }

                // cursor
                if i == cursor_line {
                    let show = self.screenshot.is_some() || (self.time * 1.7).fract() < 0.62;
                    if show {
                        let cc = doc.cursor.c.min(l.end).max(l.start);
                        let cx = x0 + (cc - l.start) as f32 * m.char_w;
                        painter.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(cx, y),
                                Vec2::new(m.char_w, m.line_h),
                            ),
                            0.0,
                            pal.fg,
                        );
                        if cc < l.end {
                            let ch = doc.paras[l.para].chars[cc];
                            painter.text(
                                Pos2::new(cx, y + m.text_dy),
                                Align2::LEFT_TOP,
                                ch.c.to_string(),
                                FontId::new(m.glyph, theme::mono_family(ch.style)),
                                pal.bg,
                            );
                        }
                    }
                }
            }
            y += m.line_h;
            if y > bottom {
                break;
            }
        }

        if self.show_codes {
            self.draw_codes(painter, geo, m, pal);
        }

        if let Some(resp) = &text_resp {
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let p = self.pos_at(pos, geo, m);
                    acts.push(Act::Pointer(p, false));
                }
            } else if resp.drag_started() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let origin = ui
                        .input(|i| i.pointer.press_origin())
                        .unwrap_or(pos);
                    let p = self.pos_at(origin, geo, m);
                    acts.push(Act::DragStart(p));
                }
            } else if resp.dragged() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    let p = self.pos_at(pos, geo, m);
                    acts.push(Act::Pointer(p, true));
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

    fn pos_at(&self, pos: Pos2, geo: &Geo, m: &Metrics) -> Pos {
        let doc = self.doc();
        let h = self.codes_height(geo);
        if self.show_codes && pos.y >= geo.text.bottom() - h {
            if let Some(target) = self.code_pos_at(pos, geo, m) {
                return target;
            }
        }
        let row = ((pos.y - geo.text.top() - 2.0) / m.line_h).floor() as i32 + doc.scroll as i32;
        if row < 0 {
            return Pos::default();
        }
        let row = (row as usize).min(self.lines.len().saturating_sub(1));
        let l = self.lines[row];
        let x0 = self.line_x(&l, geo, m, doc);
        let col = ((pos.x - x0) / m.char_w).round() as i32;
        let col = col.clamp(0, (l.end - l.start) as i32) as usize;
        Pos {
            p: l.para,
            c: l.start + col,
        }
    }

    fn collect_code_chunks(&self) -> Vec<CodeChunk> {
        let doc = self.doc();
        let mut chunks: Vec<CodeChunk> = Vec::new();
        chunks.push(CodeChunk {
            text: format!(
                "[Font:{} {}pt]",
                theme::URW_FACES[doc.base_font].wp_name, doc.base_size
            ),
            is_code: true,
            pos: Pos::default(),
        });
        let mut cur_font = None;
        let mut cur_size = None;
        let mut cur_style = Style::default();
        for (pi, p) in doc.paras.iter().enumerate() {
            if p.page_break {
                chunks.push(CodeChunk {
                    text: "[HPg]".to_string(),
                    is_code: true,
                    pos: Pos { p: pi, c: 0 },
                });
            }
            match p.align {
                Align::Center => chunks.push(CodeChunk {
                    text: "[Center]".to_string(),
                    is_code: true,
                    pos: Pos { p: pi, c: 0 },
                }),
                Align::Right => chunks.push(CodeChunk {
                    text: "[Right]".to_string(),
                    is_code: true,
                    pos: Pos { p: pi, c: 0 },
                }),
                Align::Left => {}
            }
            if p.indent > 0 {
                chunks.push(CodeChunk {
                    text: format!("[Indent {}]", p.indent),
                    is_code: true,
                    pos: Pos { p: pi, c: 0 },
                });
            }
            for (ci, ch) in p.chars.iter().enumerate() {
                let pos = Pos { p: pi, c: ci };
                if ch.style.font != cur_font || ch.style.size != cur_size {
                    let f = ch.style.font.unwrap_or(doc.base_font);
                    let s = ch.style.size.unwrap_or(doc.base_size);
                    chunks.push(CodeChunk {
                        text: format!("[Font:{} {}pt]", theme::URW_FACES[f].wp_name, s),
                        is_code: true,
                        pos,
                    });
                    cur_font = ch.style.font;
                    cur_size = ch.style.size;
                }
                if ch.style.bold != cur_style.bold {
                    chunks.push(CodeChunk {
                        text: if ch.style.bold { "[Bold On]".into() } else { "[Bold Off]".into() },
                        is_code: true,
                        pos,
                    });
                }
                if ch.style.underline != cur_style.underline {
                    chunks.push(CodeChunk {
                        text: if ch.style.underline { "[Und On]".into() } else { "[Und Off]".into() },
                        is_code: true,
                        pos,
                    });
                }
                if ch.style.italic != cur_style.italic {
                    chunks.push(CodeChunk {
                        text: if ch.style.italic { "[Ital On]".into() } else { "[Ital Off]".into() },
                        is_code: true,
                        pos,
                    });
                }
                cur_style = ch.style;
                chunks.push(CodeChunk {
                    text: ch.c.to_string(),
                    is_code: false,
                    pos,
                });
            }
            chunks.push(CodeChunk {
                text: "[HRt] ".to_string(),
                is_code: true,
                pos: Pos { p: pi, c: p.chars.len() },
            });
        }
        chunks
    }

    fn code_pos_at(&self, pos: Pos2, geo: &Geo, m: &Metrics) -> Option<Pos> {
        let h = self.codes_height(geo);
        if h <= 0.0 {
            return None;
        }
        let pane = Rect::from_min_max(
            Pos2::new(geo.text.left(), geo.text.bottom() - h),
            Pos2::new(geo.text.left() + geo.content_cols as f32 * m.char_w, geo.text.bottom()),
        );
        let max_w = pane.width() - 12.0;
        let char_w = m.char_w * 0.78;
        let line_step = m.line_h * 0.95;
        let mut x = pane.left() + 4.0;
        let mut y = pane.top() + m.line_h * 1.2;
        let bottom = pane.bottom() - 4.0;

        let chunks = self.collect_code_chunks();
        for chunk in chunks {
            let chunk_w = chunk.text.chars().count() as f32 * char_w;
            if x + chunk_w > pane.left() + 4.0 + max_w && x > pane.left() + 4.0 {
                x = pane.left() + 4.0;
                y += line_step;
                if y + m.line_h * 0.8 > bottom {
                    break;
                }
            }
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(chunk_w, line_step));
            if rect.contains(pos) {
                return Some(chunk.pos);
            }
            x += chunk_w;
        }
        None
    }

    fn draw_codes(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        let doc = self.doc();
        let h = self.codes_height(geo);
        if h <= 0.0 {
            return;
        }
        let pane = Rect::from_min_max(
            Pos2::new(geo.text.left(), geo.text.bottom() - h),
            Pos2::new(geo.text.left() + geo.content_cols as f32 * m.char_w, geo.text.bottom()),
        );
        painter.rect_filled(pane, 0.0, pal.bg);
        painter.line_segment(
            [
                Pos2::new(pane.left(), pane.top() + 0.5),
                Pos2::new(pane.right(), pane.top() + 0.5),
            ],
            Stroke::new(1.0_f32, pal.dim),
        );
        let font = FontId::new(m.size * 0.78, theme::mono_family(Style::default()));
        painter.text(
            Pos2::new(pane.left() + 4.0, pane.top() + 3.0),
            Align2::LEFT_TOP,
            "REVEAL CODES",
            FontId::new(m.size * 0.68, theme::mono_family(Style::default())),
            pal.dim,
        );

        let chunks = self.collect_code_chunks();
        let max_w = pane.width() - 12.0;
        let mut x = pane.left() + 4.0;
        let mut y = pane.top() + m.line_h * 1.2;
        let bottom = pane.bottom() - 4.0;
        let line_step = m.line_h * 0.95;

        for chunk in &chunks {
            let chunk_w = painter
                .layout_no_wrap(chunk.text.clone(), font.clone(), pal.fg)
                .size()
                .x;
            if x + chunk_w > pane.left() + 4.0 + max_w && x > pane.left() + 4.0 {
                x = pane.left() + 4.0;
                y += line_step;
                if y + m.line_h * 0.8 > bottom {
                    break;
                }
            }
            let is_cursor = chunk.pos == doc.cursor;
            if is_cursor {
                let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(chunk_w, m.line_h * 0.85));
                painter.rect_filled(rect, 0.0, pal.bright);
                painter.text(
                    Pos2::new(x, y),
                    Align2::LEFT_TOP,
                    &chunk.text,
                    font.clone(),
                    pal.bg,
                );
            } else if chunk.is_code {
                painter.text(
                    Pos2::new(x, y),
                    Align2::LEFT_TOP,
                    &chunk.text,
                    font.clone(),
                    pal.bright,
                );
            } else {
                painter.text(
                    Pos2::new(x, y),
                    Align2::LEFT_TOP,
                    &chunk.text,
                    font.clone(),
                    pal.fg,
                );
            }
            x += chunk_w;
        }
    }

    fn draw_status(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        let doc = self.doc();
        let cursor_line = line_for_pos(&self.lines, doc.cursor);
        let mut page = 1usize;
        let mut page_start = 0usize;
        for (i, l) in self.lines.iter().enumerate() {
            if i > 0 && doc.paras[l.para].page_break && l.start == 0 && i <= cursor_line {
                page += 1;
                page_start = i;
            }
        }
        let line = &self.lines[cursor_line];
        let col = doc.cursor.c.saturating_sub(line.start) + doc.paras[line.para].indent as usize;
        let ln_in = 1.0 + (cursor_line - page_start) as f32 / 6.0;
        let pos_in = 1.0 + col as f32 / 10.0;
        let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
        let text = format!(
            "Doc {} Pg {} Ln {} Pos {}",
            self.active + 1,
            page,
            inches(ln_in),
            inches(pos_in)
        );
        // WordPerfect keeps the position block five character cells in from
        // the right edge, leaving room for the "Pos" value to grow.
        let status_right =
            geo.text_left + (geo.content_cols.saturating_sub(5)) as f32 * m.char_w;
        paint_cells(
            painter,
            status_right - text.chars().count() as f32 * m.char_w,
            geo.status_y + m.text_dy - 1.0,
            &text,
            &font,
            pal.fg,
            m.char_w,
        );
        let mut flags: Vec<String> = Vec::new();
        if self.typeover {
            flags.push("Typeover".to_string());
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
        if doc.has_block() {
            flags.push("Block".to_string());
        }
        let mut left = if self.time < self.status_until && !self.status.is_empty() {
            self.status.clone()
        } else {
            flags.join("  ")
        };
        if left.is_empty() && doc.path.is_some() {
            // The manual: once saved, the filename sits at the left end of
            // the status line.
            left = doc.name.clone();
        }
        if !left.is_empty() {
            paint_cells(
                painter,
                geo.text_left,
                geo.status_y + m.text_dy - 1.0,
                &left,
                &font,
                pal.bright,
                m.char_w,
            );
        }
    }

    fn draw_legend(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
        if !self.show_legend {
            return;
        }
        let y = geo.legend_y + 4.0;
        painter.line_segment(
            [
                Pos2::new(geo.screen.left(), geo.legend_y),
                Pos2::new(geo.screen.right(), geo.legend_y),
            ],
            Stroke::new(1.0_f32, pal.dim),
        );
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
            ("Shift+F7", "Print"),
            ("Shift+F10", "Open"),
            ("Esc,=", "Menu"),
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
        let font = FontId::new(m.glyph, theme::mono_family(Style::default()));
        let mut x = geo.text_left;
        let mut left = geo.text_left;
        for (i, menu) in self.menus.iter().enumerate() {
            let tw = painter
                .layout_no_wrap(menu.title.to_owned(), font.clone(), pal.fg)
                .size()
                .x;
            let w = tw + m.char_w;
            if i == mi {
                left = x;
                break;
            }
            x += w;
        }
        let menu = &self.menus[mi];
        let mut width: f32 = 170.0;
        for row in &menu.rows {
            if let Row::Item(it) = row {
                let a = painter
                    .layout_no_wrap(it.label.to_owned(), font.clone(), pal.fg)
                    .size()
                    .x;
                let b = painter
                    .layout_no_wrap(it.shortcut.to_owned(), font.clone(), pal.dim)
                    .size()
                    .x;
                width = width.max(a + b + 46.0);
            }
        }
        let row_h = m.line_h + 2.0;
        let mut height = 0.0;
        for row in &menu.rows {
            height += match row {
                Row::Item(_) => row_h,
                Row::Sep => 5.0,
            };
        }
        height += 4.0;
        let mut top = bar.bottom();
        if top + height > geo.status_y - 4.0 {
            top = (geo.status_y - 4.0 - height).max(bar.bottom());
        }
        let rect = Rect::from_min_size(
            Pos2::new(left.min(geo.screen.right() - width - 4.0), top),
            Vec2::new(width, height),
        );
        painter.rect_filled(
            Rect::from_min_max(rect.min + Vec2::new(4.0, 5.0), rect.max + Vec2::new(4.0, 5.0)),
            0.0,
            Color32::from_black_alpha(80),
        );
        painter.rect_filled(rect, 0.0, pal.bg);
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.0_f32, pal.bright),
            egui::StrokeKind::Inside,
        );

        let mut y = rect.top() + 2.0;
        let mut click_outside = true;
        for (idx, row) in menu.rows.iter().enumerate() {
            match row {
                Row::Item(it) => {
                    let r = Rect::from_min_size(
                        Pos2::new(rect.left() + 2.0, y),
                        Vec2::new(rect.width() - 4.0, row_h),
                    );
                    let active = idx == self.menu_sel;
                    if active {
                        painter.rect_filled(r, 0.0, pal.sel_bg);
                    }
                    let fg = if active { pal.sel_fg } else { pal.fg };
                    painter.text(
                        Pos2::new(r.left() + 8.0, r.center().y),
                        Align2::LEFT_CENTER,
                        it.label,
                        font.clone(),
                        fg,
                    );
                    let sc_font = FontId::new(
                        m.glyph,
                        theme::mono_family(Style {
                            bold: true,
                            ..Style::default()
                        }),
                    );
                    painter.text(
                        Pos2::new(r.right() - 8.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        it.shortcut,
                        sc_font,
                        if active { pal.sel_fg } else { pal.fg },
                    );
                    let resp = ui.interact(
                        r,
                        Id::new(("menuitem", mi, idx)),
                        Sense::click(),
                    );
                    let moved = ui.input(|i| i.pointer.delta().length_sq() > 0.0);
                    if resp.hovered() && moved && self.menu_sel != idx {
                        // Highlight follows the pointer only when it actually moves,
                        // so a resting mouse cannot fight the arrow keys.
                        acts.push(Act::MenuSel(idx));
                    }
                    if resp.clicked() {
                        acts.push(Act::Cmd(it.cmd));
                        acts.push(Act::Menu(None));
                        click_outside = false;
                    }
                    y += row_h;
                }
                Row::Sep => {
                    painter.line_segment(
                        [
                            Pos2::new(rect.left() + 8.0, y + 2.0),
                            Pos2::new(rect.right() - 8.0, y + 2.0),
                        ],
                        Stroke::new(1.0_f32, pal.dim),
                    );
                    y += 5.0;
                }
            }
        }
        let pointer = ui.input(|i| i.pointer.interact_pos());
        let clicked = ui.input(|i| i.pointer.primary_clicked());
        if clicked && click_outside {
            if let Some(p) = pointer {
                if !rect.contains(p) && !bar.contains(p) {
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
            _ => 0,
        };
        painter.rect_filled(geo.screen, 0.0, Color32::from_rgb(28, 28, 34));
        let area = Rect::from_min_max(
            Pos2::new(geo.screen.left(), geo.screen.top() + 34.0),
            Pos2::new(geo.screen.right(), geo.screen.bottom() - 46.0),
        );
        preview::draw(ui.ctx(), painter, prev, page, area, pal);
        let font = FontId::new(m.size * 0.9, theme::mono_family(Style::default()));
        painter.text(
            Pos2::new(geo.screen.center().x, geo.screen.top() + 18.0),
            Align2::CENTER_CENTER,
            format!(
                "PRINT PREVIEW   {}   Page {} of {}",
                prev.title,
                page + 1,
                prev.pages.len()
            ),
            font.clone(),
            Color32::from_rgb(210, 210, 210),
        );
        let left = Rect::from_min_size(
            Pos2::new(geo.screen.left() + 10.0, geo.screen.top() + 8.0),
            Vec2::new(112.0, 26.0),
        );
        if ui
            .interact(left, Id::new("preview-close"), Sense::click())
            .clicked()
        {
            acts.push(Act::OverlayClose);
        }
        paint_key_label(
            painter,
            left.center(),
            m.size * 0.75,
            "Esc",
            "close",
            Color32::from_rgb(225, 225, 238),
            Color32::from_rgb(180, 180, 195),
        );
        let right = Rect::from_min_size(
            Pos2::new(geo.screen.right() - 142.0, geo.screen.top() + 8.0),
            Vec2::new(132.0, 26.0),
        );
        if ui
            .interact(right, Id::new("preview-pdf"), Sense::click())
            .clicked()
        {
            acts.push(Act::Cmd(Cmd::PrintPdf));
        }
        paint_key_label(
            painter,
            right.center(),
            m.size * 0.75,
            "P",
            "Export PDF",
            Color32::from_rgb(225, 225, 238),
            Color32::from_rgb(180, 180, 195),
        );
        let prev = Rect::from_min_size(
            Pos2::new(geo.screen.center().x - 170.0, geo.screen.bottom() - 34.0),
            Vec2::new(90.0, 22.0),
        );
        let next = Rect::from_min_size(
            Pos2::new(geo.screen.center().x + 80.0, geo.screen.bottom() - 34.0),
            Vec2::new(90.0, 22.0),
        );
        for (r, key, desc, key_first, delta) in [
            (prev, "PgUp", "<", false, -1),
            (next, "PgDn", ">", true, 1),
        ] {
            if key_first {
                paint_key_label(
                    painter,
                    r.center(),
                    m.size * 0.9,
                    key,
                    desc,
                    Color32::from_rgb(235, 235, 245),
                    Color32::from_rgb(190, 190, 205),
                );
            } else {
                paint_key_label(
                    painter,
                    r.center(),
                    m.size * 0.9,
                    desc,
                    key,
                    Color32::from_rgb(190, 190, 205),
                    Color32::from_rgb(235, 235, 245),
                );
            }
            if ui
                .interact(r, Id::new(("previewpage", delta)), Sense::click())
                .clicked()
            {
                acts.push(Act::PreviewPage(delta));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Small helpers for menus
// ---------------------------------------------------------------------------

fn first_item(menu: &MenuDef) -> Option<usize> {
    menu.rows.iter().position(|r| matches!(r, Row::Item(_)))
}

fn step_item(menu: &MenuDef, from: usize, dir: i32) -> usize {
    let n = menu.rows.len() as i32;
    if n == 0 {
        return 0;
    }
    let mut i = from as i32;
    for _ in 0..n {
        i = (i + dir).rem_euclid(n);
        if matches!(menu.rows[i as usize], Row::Item(_)) {
            return i as usize;
        }
    }
    from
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
                    "wpd" | "wp" | "txt" | "text" | "md" | "log" | "csv"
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

fn find_in_doc(
    doc: &Doc,
    needle: &str,
    from: Pos,
    backward: bool,
    wrap: bool,
) -> Option<(Pos, Pos)> {
    let needle: Vec<char> = needle.chars().collect();
    if needle.is_empty() {
        return None;
    }
    let n = doc.paras.len();
    if n == 0 {
        return None;
    }
    let from_p = from.p.min(n - 1);
    let order: Vec<usize> = if backward {
        let mut v: Vec<usize> = (0..=from_p).rev().collect();
        if wrap {
            v.extend((from_p + 1..n).rev());
        }
        v
    } else {
        let mut v: Vec<usize> = (from_p..n).collect();
        if wrap {
            v.extend(0..from_p);
        }
        v
    };
    for p in order {
        let chars: Vec<char> = doc.paras[p].chars.iter().map(|c| c.c).collect();
        if chars.len() < needle.len() {
            continue;
        }
        let max_start = chars.len() - needle.len();
        let found = if backward {
            let limit = if p == from_p {
                from.c.min(chars.len())
            } else {
                chars.len()
            };
            let mut best = None;
            for s in 0..=max_start {
                if s + needle.len() <= limit && eq_at(&chars, s, &needle) {
                    best = Some(s);
                }
            }
            best
        } else {
            let lo = if p == from_p {
                from.c.min(chars.len())
            } else {
                0
            };
            let mut best = None;
            for s in lo..=max_start {
                if eq_at(&chars, s, &needle) {
                    best = Some(s);
                    break;
                }
            }
            best
        };
        if let Some(s) = found {
            return Some((
                Pos { p, c: s },
                Pos {
                    p,
                    c: s + needle.len(),
                },
            ));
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
            "Esc then =   opens the menu bar (or press Alt+=)",
            "Arrow keys    move the cursor",
            "Shift+arrow   select a block of text",
            "F1            cancel the current prompt or block",
            "F7            exit",
            "",
            "The status line at the foot shows the document, page, line",
            "and position.  The optional function-key guide is under",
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
            "Documents are stored as readable text with a few small",
            "codes for bold, underline, alignment and page breaks.",
            "File > Text Out writes a clean plain-text copy that any",
            "program can open.",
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
            "F6 turns bold on and off for what you type next.",
            "F8 does the same for underline, and Ctrl+I for italic.",
            "",
            "To format existing text, select it first: press Alt+F4",
            "(or Ctrl+Shift+F4) to start a block, move the cursor",
            "with the arrow keys, then press F6 or F8.  A block can",
            "be copied with Ctrl+C, cut with Ctrl+X and erased with",
            "Delete.  F1 or Esc turns the block off.",
            "",
            "Shift+F6 centres the paragraph; Alt+F6 flushes it right;",
            "Layout > Align Left puts it back.",
            "",
            "Alt+Enter inserts a hard page break.  Alt+F3 reveals the",
            "formatting codes at the bottom of the screen.",
            "",
            "F4 indents the current paragraph by five characters.",
        ],
    ),
    (
        "Help 4/5  Finding, spelling, preview",
        &[
            "F2 searches forward for a word or phrase.  Shift+F2",
            "searches backward, and F2 again repeats the last search.",
            "Alt+F2 opens Find and Replace; Ctrl+Enter replaces all.",
            "",
            "Ctrl+F2 checks spelling.  Unknown words are shown with",
            "suggestions; Enter accepts the highlighted suggestion,",
            "I ignores the word, and A adds it to your dictionary.",
            "",
            "Shift+F7 opens a print preview that lays the document",
            "out on letter-size pages.  Ctrl+F8 chooses the base font",
            "from the 35 faces WordPerfect lists; printed lines break where",
            "that face's own widths reach the margin, while the editing",
            "screen keeps its character cells.  Use PgUp and PgDn to",
            "turn pages.  File > Export to PDF saves the formatted",
            "pages as a PDF document.",
            "",
            "Alt+F1 opens a small thesaurus for the word under the",
            "cursor.  Choose a replacement with the arrow keys and",
            "press Enter.",
        ],
    ),
    (
        "Help 5/5  Keys at a glance",
        &[
            "F1 Cancel      F2 Search      F3 Help       F4 Indent",
            "F5 Open        F6 Bold        F7 Exit       F8 Underline",
            "F9 Merge       F10 Save",
            "",
            "Shift+F1 Setup     Shift+F2 Back     Shift+F3 Switch",
            "Shift+F5 Date      Shift+F6 Center   Shift+F7 Print",
            "Shift+F10 Open",
            "",
            "Alt+F1 Thesaurus   Alt+F2 Replace    Alt+F3 Codes",
            "Alt+F4 Block       Alt+F6 Flush R    Alt+Enter Page",
            "Ctrl+F2 Spell      Ctrl+F4 Move       Ctrl+F8 Font",
            "",
            "Ctrl+Z undo   Ctrl+Y redo   Ctrl+A select all",
            "Ctrl+C copy   Ctrl+X cut    Ctrl+V paste",
            "Ctrl+N new    Ctrl+S save   Ctrl+P preview",
            "Ctrl+Home beginning   Ctrl+End end   Ctrl+Left word",
        ],
    ),
];

fn draw_dim(painter: &egui::Painter, screen: Rect) {
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(155));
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
        Color32::from_black_alpha(90),
    );
    painter.rect_filled(rect, 1.0, pal.bg);
    painter.rect_stroke(
        rect,
        1.0,
        Stroke::new(1.0_f32, pal.bright),
        egui::StrokeKind::Inside,
    );
    let title_h = m.line_h + 8.0;
    let trect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), title_h));
    painter.rect_filled(trect, 0.0, pal.sel_bg);
    painter.text(
        Pos2::new(trect.left() + 10.0, trect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::new(m.size * 0.92, theme::mono_family(Style::default())),
        pal.sel_fg,
    );
    let inner = Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, rect.top() + title_h + 12.0),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 12.0),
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
                job.append("   ", 0.0, desc_fmt.clone());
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
    let mut size = m.size * 0.78;
    let mut galley = painter.layout_job(build_job(size));
    let max_w = (rect.width() - 24.0).max(80.0);
    if galley.size().x > max_w {
        size = (size * (max_w / galley.size().x)).max(9.0);
        galley = painter.layout_job(build_job(size));
    }
    let pos = Pos2::new(
        rect.center().x - galley.size().x * 0.5,
        rect.bottom() - 14.0 - galley.size().y * 0.5,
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

fn paint_key_label(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    key: &str,
    label: &str,
    key_color: Color32,
    label_color: Color32,
) {
    let galley = painter.layout_job(key_label_job(size, key, label, key_color, label_color));
    let pos = Pos2::new(
        center.x - galley.size().x * 0.5,
        center.y - galley.size().y * 0.5,
    );
    painter.galley(pos, galley, label_color);
}

#[allow(clippy::too_many_arguments)]
fn draw_key_button(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    x: f32,
    y: f32,
    h: f32,
    pad: f32,
    size: f32,
    key: &str,
    label: &str,
    id: impl std::hash::Hash,
    pal: &Palette,
    border: Color32,
    act: Act,
    acts: &mut Vec<Act>,
) -> f32 {
    let galley = painter.layout_job(key_label_job(size, key, label, pal.bright, pal.fg));
    let w = galley.size().x + pad;
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h));
    painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    let pos = Pos2::new(
        r.center().x - galley.size().x * 0.5,
        r.center().y - galley.size().y * 0.5,
    );
    painter.galley(pos, galley, pal.fg);
    if ui.interact(r, Id::new(id), Sense::click()).clicked() {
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
    painter.rect_filled(rect, 0.0, pal.sel_bg);
    let font = FontId::new(m.size * 0.9, theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        &p.label,
        font.clone(),
        pal.sel_fg,
    );
    let lw = painter
        .layout_no_wrap(p.label.clone(), font.clone(), pal.sel_fg)
        .size()
        .x;
    let tx = rect.left() + 22.0 + lw;
    painter.text(
        Pos2::new(tx, rect.center().y),
        Align2::LEFT_CENTER,
        &p.text,
        font.clone(),
        pal.sel_fg,
    );
    let tw = painter
        .layout_no_wrap(p.text.clone(), font.clone(), pal.sel_fg)
        .size()
        .x;
    if (time * 1.7).fract() < 0.62 {
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(tx + tw + 2.0, rect.top() + 4.0),
                Vec2::new(8.0, rect.height() - 8.0),
            ),
            0.0,
            pal.sel_fg,
        );
    }
    painter.text(
        Pos2::new(rect.right() - 10.0, rect.center().y),
        Align2::RIGHT_CENTER,
        "Enter confirm   Esc cancel",
        font,
        pal.sel_fg,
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
    let font = FontId::new(m.size * 0.86, theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        format!("Folder: {}", short_path(&f.dir)),
        font.clone(),
        pal.bright,
    );
    let up = Rect::from_min_size(
        Pos2::new(inner.right() - 150.0, inner.top() - 2.0),
        Vec2::new(66.0, m.line_h + 2.0),
    );
    let refresh = Rect::from_min_size(
        Pos2::new(inner.right() - 78.0, inner.top() - 2.0),
        Vec2::new(78.0, m.line_h + 2.0),
    );
    for (r, label, id, act) in [
        (up, "Up", "files-up", Act::FileParent),
        (refresh, "Refresh", "files-refresh", Act::FileRefresh),
    ] {
        painter.rect_stroke(
            r,
            0.0,
            Stroke::new(1.0_f32, pal.dim),
            egui::StrokeKind::Inside,
        );
        painter.text(r.center(), Align2::CENTER_CENTER, label, font.clone(), pal.fg);
        if ui.interact(r, Id::new(id), Sense::click()).clicked() {
            acts.push(act);
        }
    }
    let header_y = inner.top() + m.line_h * 1.6;
    painter.text(
        Pos2::new(inner.left(), header_y),
        Align2::LEFT_TOP,
        "Name",
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.right() - 220.0, header_y),
        Align2::LEFT_TOP,
        "Size",
        font.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.right() - 130.0, header_y),
        Align2::LEFT_TOP,
        "Modified",
        font.clone(),
        pal.dim,
    );
    let list_top = header_y + m.line_h * 1.3;
    let row_h = m.line_h + 2.0;
    let rows = (((inner.bottom() - list_top - m.line_h * 3.0) / row_h).floor() as usize).max(3);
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
            Pos2::new(inner.left() - 4.0, y),
            Vec2::new(inner.width() + 8.0, row_h),
        );
        let active = i == f.sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 6.0, y),
            Align2::LEFT_TOP,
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
                Pos2::new(inner.right() - 220.0, y),
                Align2::LEFT_TOP,
                size,
                font.clone(),
                color,
            );
        }
        painter.text(
            Pos2::new(inner.right() - 130.0, y),
            Align2::LEFT_TOP,
            &e.modified,
            font.clone(),
            color,
        );
        let resp = ui.interact(
            r,
            Id::new(("file", i)),
            Sense::click(),
        );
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
            Pos2::new(inner.left() + 6.0, list_top),
            Align2::LEFT_TOP,
            "(no documents in this folder)",
            font.clone(),
            pal.dim,
        );
    }
    let name_y = inner.bottom() - m.line_h * 2.3;
    painter.line_segment(
        [
            Pos2::new(inner.left(), name_y - 6.0),
            Pos2::new(inner.right(), name_y - 6.0),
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
    painter.text(
        Pos2::new(inner.left() + m.char_w * 7.0, name_y),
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
            Pos2::new(inner.left() + m.char_w * 7.0 + nw + 2.0, name_y - 1.0),
            Vec2::new(8.0, m.line_h),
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
            ("Enter", "open/save"),
            ("Bksp", "up a folder"),
            ("F5", "refresh"),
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
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Help", 720.0, 560.0);
    let (title, lines) = HELP[page.min(HELP.len() - 1)];
    let body_size = (m.size * 0.9)
        .min(13.0)
        .min(((inner.height() - 60.0) / (lines.len() as f32 * 1.55)).max(8.5))
        .max(8.5);
    let font = FontId::new(body_size, theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        title,
        FontId::new(m.size, theme::mono_family(Style::default())),
        pal.bright,
    );
    let mut y = inner.top() + m.line_h * 1.8;
    let lh = body_size * 1.55;
    for line in lines {
        painter.text(
            Pos2::new(inner.left(), y),
            Align2::LEFT_TOP,
            *line,
            font.clone(),
            pal.fg,
        );
        y += lh;
    }
    let prev = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.bottom() - 50.0),
        Vec2::new(80.0, 24.0),
    );
    let next = Rect::from_min_size(
        Pos2::new(rect.right() - 96.0, rect.bottom() - 50.0),
        Vec2::new(80.0, 24.0),
    );
    painter.text(
        prev.center(),
        Align2::CENTER_CENTER,
        "< Prev",
        FontId::new(m.size * 0.8, theme::mono_family(Style::default())),
        pal.dim,
    );
    painter.text(
        next.center(),
        Align2::CENTER_CENTER,
        "Next >",
        FontId::new(m.size * 0.8, theme::mono_family(Style::default())),
        pal.dim,
    );
    if ui.interact(prev, Id::new("help-prev"), Sense::click()).clicked() {
        acts.push(Act::HelpPage(-1));
    }
    if ui.interact(next, Id::new("help-next"), Sense::click()).clicked() {
        acts.push(Act::HelpPage(1));
    }
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Left / Right", "page"),
            ("F3", "next page"),
            ("Esc", "close"),
        ],
    );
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
    let font = FontId::new(m.size, theme::mono_family(Style::default()));
    let small = FontId::new(m.size * 0.85, theme::mono_family(Style::default()));
    let miss = st.list.get(st.idx);
    if let Some(mi) = miss {
        painter.text(
            Pos2::new(inner.center().x, inner.top() + 4.0),
            Align2::CENTER_TOP,
            format!("Word {} of {}", st.idx + 1, st.total),
            small.clone(),
            pal.dim,
        );
        let y = inner.top() + m.line_h * 2.0;
        painter.text(
            Pos2::new(inner.center().x, y),
            Align2::CENTER_TOP,
            &mi.word,
            FontId::new(m.size * 1.25, theme::mono_family(Style::default())),
            pal.bright,
        );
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
            let word = para.chars
                [mi.start.min(len)..mi.end.min(len)]
                .iter()
                .map(|c| c.c)
                .collect::<String>();
            let wb = text_width(painter, &before, &small, pal.fg);
            let ww = text_width(painter, &word, &small, pal.bright);
            let wa = text_width(painter, &after, &small, pal.fg);
            let mut x = inner.center().x - (wb + ww + wa) * 0.5;
            let cy = y + m.line_h * 2.0;
            painter.text(
                Pos2::new(x, cy),
                Align2::LEFT_TOP,
                &before,
                small.clone(),
                pal.fg,
            );
            x += wb;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(x - 2.0, cy - 1.0),
                    Vec2::new(ww + 4.0, m.line_h * 0.95),
                ),
                0.0,
                pal.sel_bg,
            );
            painter.text(
                Pos2::new(x, cy),
                Align2::LEFT_TOP,
                &word,
                small.clone(),
                pal.sel_fg,
            );
            x += ww;
            painter.text(
                Pos2::new(x, cy),
                Align2::LEFT_TOP,
                &after,
                small.clone(),
                pal.fg,
            );
        }
        painter.text(
            Pos2::new(inner.left(), y + m.line_h * 3.3),
            Align2::LEFT_TOP,
            "Suggestions:",
            small.clone(),
            pal.dim,
        );
        let mut yy = y + m.line_h * 4.2;
        if st.sugg.is_empty() {
            painter.text(
                Pos2::new(inner.left() + 20.0, yy),
                Align2::LEFT_TOP,
                "(no suggestions - press I to ignore)",
                font.clone(),
                pal.fg,
            );
            yy += m.line_h;
        }
        for (i, s) in st.sugg.iter().enumerate() {
            let r = Rect::from_min_size(
                Pos2::new(inner.left() + 10.0, yy - 2.0),
                Vec2::new(inner.width() - 20.0, m.line_h + 2.0),
            );
            let active = i == st.sel;
            if active {
                painter.rect_filled(r, 0.0, pal.sel_bg);
            }
            painter.text(
                Pos2::new(r.left() + 10.0, yy),
                Align2::LEFT_TOP,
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
            yy += m.line_h;
        }
        let base = rect.bottom() - 62.0;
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
                x,
                base,
                m.line_h + 4.0,
                18.0,
                small.size,
                key,
                label,
                ("spellbtn", key),
                pal,
                pal.dim,
                act,
                acts,
            );
            x = right + 10.0;
        }
        if !st.message.is_empty() {
            painter.text(
                Pos2::new(inner.left(), base - m.line_h * 1.6),
                Align2::LEFT_TOP,
                &st.message,
                small,
                pal.dim,
            );
        }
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
    let font = FontId::new(m.size, theme::mono_family(Style::default()));
    let small = FontId::new(m.size * 0.85, theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(inner.left(), inner.top()),
        Align2::LEFT_TOP,
        "Look up:",
        small.clone(),
        pal.dim,
    );
    painter.text(
        Pos2::new(inner.left() + m.char_w * 10.0, inner.top()),
        Align2::LEFT_TOP,
        &t.query,
        font.clone(),
        pal.bright,
    );
    painter.line_segment(
        [
            Pos2::new(inner.left(), inner.top() + m.line_h + 2.0),
            Pos2::new(inner.left() + m.char_w * 40.0, inner.top() + m.line_h + 2.0),
        ],
        Stroke::new(1.0_f32, pal.dim),
    );
    let mut y = inner.top() + m.line_h * 2.0;
    painter.text(
        Pos2::new(inner.left(), y),
        Align2::LEFT_TOP,
        format!("Synonyms for '{}':", t.original),
        small.clone(),
        pal.dim,
    );
    y += m.line_h * 1.6;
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
        let rr = Rect::from_min_size(
            Pos2::new(inner.left() + 8.0, y - 2.0),
            Vec2::new(inner.width() - 16.0, m.line_h + 2.0),
        );
        let active = i == t.sel;
        if active {
            painter.rect_filled(rr, 0.0, pal.sel_bg);
        }
        painter.text(
            Pos2::new(rr.left() + 8.0, y),
            Align2::LEFT_TOP,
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
        y += m.line_h;
    }
    let base = rect.bottom() - 56.0;
    draw_key_button(
        ui,
        painter,
        inner.left(),
        base,
        m.line_h + 4.0,
        20.0,
        small.size,
        "Enter",
        "Replace",
        "th-apply",
        pal,
        pal.dim,
        Act::ThApply,
        acts,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("", "Type to look up"),
            ("Up / Down", "choose"),
            ("Enter", "replace"),
            ("Esc", "close"),
        ],
    );
    let _ = &t.word_start;
}

#[allow(clippy::too_many_arguments)]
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
    let font = FontId::new((m.size * 0.92).min(20.0), theme::mono_family(Style::default()));
    let small = FontId::new(m.size * 0.78, theme::mono_family(Style::default()));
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
    let row_step = ((inner.height() - 68.0) / 6.0).clamp(m.line_h + 6.0, m.line_h * 1.9);
    let row_h = (row_step - 6.0).max(m.line_h + 2.0);
    let mut y = inner.top() + 4.0;
    for i in 0..6 {
        let r = Rect::from_min_size(
            Pos2::new(inner.left() - 6.0, y - 2.0),
            Vec2::new(inner.width() + 12.0, row_h),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 10.0, r.center().y),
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
        Pos2::new(inner.left(), rect.bottom() - 46.0),
        Align2::LEFT_TOP,
        "Applies to Print Preview and Export to PDF.",
        small,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Down", "choose"),
            ("Left / Right", "change"),
            ("Enter / Esc", "close"),
        ],
    );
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
    doc_dir: &Path,
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Setup", 700.0, 430.0);
    let font = FontId::new(m.size, theme::mono_family(Style::default()));
    let small = FontId::new(m.size * 0.8, theme::mono_family(Style::default()));
    let labels = [
        "Display colours",
        "Text size",
        "Function key legend",
        "Document folder",
    ];
    let values = [
        make_palette(theme_idx).name.to_string(),
        format!("{:.0}", font_size),
        if show_legend { "On".to_string() } else { "Off".to_string() },
        short_path(doc_dir),
    ];
    let mut y = inner.top() + 4.0;
    for i in 0..4 {
        let r = Rect::from_min_size(
            Pos2::new(inner.left() - 6.0, y - 3.0),
            Vec2::new(inner.width() + 12.0, m.line_h + 8.0),
        );
        let active = i == sel;
        if active {
            painter.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if active { pal.sel_fg } else { pal.fg };
        painter.text(
            Pos2::new(r.left() + 10.0, r.center().y),
            Align2::LEFT_CENTER,
            labels[i],
            font.clone(),
            color,
        );
        let value = if i == 1 || i == 0 {
            format!("< {} >", values[i])
        } else {
            values[i].clone()
        };
        painter.text(
            Pos2::new(r.right() - 12.0, r.center().y),
            Align2::RIGHT_CENTER,
            &value,
            font.clone(),
            color,
        );
        if ui
            .interact(r, Id::new(("setup", i)), Sense::click())
            .clicked()
        {
            if i == 3 {
                acts.push(Act::SetupFolder);
            } else {
                acts.push(Act::SetupAdjust(1));
            }
        }
        y += m.line_h * 2.0;
    }
    painter.text(
        Pos2::new(inner.left(), inner.bottom() - m.line_h * 3.0),
        Align2::LEFT_TOP,
        "Changes are remembered for next time.",
        small,
        pal.dim,
    );
    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Down", "choose"),
            ("Left / Right", "change"),
            ("Enter", "opens folder"),
            ("Esc", "close"),
        ],
    );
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
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Base Font", 920.0, 560.0);
    let row_h = (m.line_h * 0.94).max(19.0);
    let list_w = (inner.width() * 0.40).clamp(240.0, 350.0);
    let visible = ((inner.height() - 46.0) / row_h).floor().max(4.0) as usize;
    let visible = visible.min(FONT_ROWS).max(4);
    let list_rect = Rect::from_min_size(
        inner.min,
        Vec2::new(list_w, row_h * visible as f32 + 6.0),
    );
    painter.rect_stroke(
        list_rect,
        0.0,
        Stroke::new(1.0_f32, pal.dim),
        egui::StrokeKind::Inside,
    );
    let name_font = FontId::new((m.size * 0.68).max(10.0), theme::mono_family(Style::default()));
    let list_clip = painter.with_clip_rect(list_rect.shrink(1.0));

    for row in 0..visible {
        let i = f.scroll + row;
        if i >= theme::URW_FACES.len() {
            break;
        }
        let face = &theme::URW_FACES[i];
        let r = Rect::from_min_size(
            Pos2::new(list_rect.left() + 1.0, list_rect.top() + 3.0 + row as f32 * row_h),
            Vec2::new(list_w - 2.0, row_h),
        );
        let selected = i == f.sel;
        if selected {
            list_clip.rect_filled(r, 0.0, pal.sel_bg);
        }
        let color = if selected { pal.sel_fg } else { pal.fg };
        list_clip.text(
            Pos2::new(r.left() + 7.0, r.center().y),
            Align2::LEFT_CENTER,
            face.wp_name,
            name_font.clone(),
            color,
        );
        if i == doc_font && !selected {
            list_clip.circle_filled(
                Pos2::new(r.right() - 8.0, r.center().y),
                2.5,
                pal.dim,
            );
        }
        let resp = ui.interact(r, Id::new(("font-row", i)), Sense::click());
        if resp.clicked() {
            acts.push(Act::FontSelect(i));
        }
        if resp.double_clicked() {
            acts.push(Act::FontSelect(i));
            acts.push(Act::FontApply);
        }
    }

    let wheel = ui.input(|i| {
    if i.pointer.hover_pos().map(|p| list_rect.contains(p)).unwrap_or(false) {
        i.raw_scroll_delta.y
    } else {
        0.0
    }
});
if wheel.abs() > 0.1 {
    acts.push(Act::FontScroll(if wheel > 0.0 { -1 } else { 1 }));
}

let right = Rect::from_min_max(
        Pos2::new(list_rect.right() + 18.0, inner.top()),
        Pos2::new(inner.right(), inner.bottom()),
    );
    let face = &theme::URW_FACES[f.sel.min(theme::URW_FACES.len() - 1)];
    painter.text(
        Pos2::new(right.left(), right.top()),
        Align2::LEFT_TOP,
        theme::urw_display(f.sel),
        FontId::new((m.size * 0.95).max(14.0), theme::mono_family(Style::default())),
        pal.bright,
    );
    painter.text(
        Pos2::new(right.left(), right.top() + m.line_h * 1.35),
        Align2::LEFT_TOP,
        format!(
            "{}   {}   {}",
            face.ps_name,
            if face.mono { "fixed pitch" } else { "proportional" },
            if face.bold { "bold face" } else { "book face" }
        ),
        FontId::new((m.size * 0.62).max(9.0), theme::mono_family(Style::default())),
        pal.dim,
    );

    let sample_size = (m.size * 1.08).max(17.0);
    let mut sy = right.top() + m.line_h * 2.9;
    for (text, style) in [
        ("Handgloves 12345", Style::default()),
        ("Handgloves 12345", Style { bold: true, ..Style::default() }),
        ("Handgloves 12345", Style { italic: true, ..Style::default() }),
    ] {
        painter.text(
            Pos2::new(right.left(), sy),
            Align2::LEFT_TOP,
            text,
            FontId::new(sample_size, theme::urw_family(f.sel, style)),
            pal.fg,
        );
        sy += sample_size * 1.45;
    }

    // A short paragraph laid out with this face's real advances, so the
    // person can see where its own margins break the line.
    let note_y = right.bottom() - 42.0;
    let body_size = (m.size * 0.66).max(10.0);
    let body = FontId::new(body_size, theme::urw_family(f.sel, Style::default()));
    let ctx = ui.ctx();
    let wrap_w = right.width() - 6.0;
    let text = "The page measures each word in this face. When the next word would pass the right margin it moves to a new line, just as the printed page does. The editing screen keeps its character cells.";
    let mut line = String::new();
    let mut ly = sy + m.line_h * 0.65;
    let mut lines_drawn = 0;
    for word in text.split_whitespace() {
        let test = if line.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", line, word)
        };
        let w = ctx.fonts(|fonts| {
            fonts
                .layout_no_wrap(test.clone(), body.clone(), pal.fg)
                .size()
                .x
        });
        if w > wrap_w && !line.is_empty() {
            if ly + body_size * 1.4 > note_y - 6.0 {
                line.clear();
                break;
            }
            painter.text(
                Pos2::new(right.left(), ly),
                Align2::LEFT_TOP,
                &line,
                body.clone(),
                pal.fg,
            );
            ly += body_size * 1.55;
            lines_drawn += 1;
            line = word.to_string();
        } else {
            line = test;
        }
    }
    if !line.is_empty() && lines_drawn < 8 && ly + body_size * 1.4 <= note_y - 6.0 {
        painter.text(
            Pos2::new(right.left(), ly),
            Align2::LEFT_TOP,
            &line,
            body.clone(),
            pal.fg,
        );
    }

    let note = "Page lines break at this face's own widths.";
    painter.text(
        Pos2::new(right.left(), note_y),
        Align2::LEFT_TOP,
        note,
        FontId::new((m.size * 0.58).max(9.0), theme::mono_family(Style::default())),
        pal.dim,
    );

    if f.scroll > 0 {
        let up = Rect::from_min_size(
            Pos2::new(list_rect.left(), list_rect.bottom() + 4.0),
            Vec2::new(list_w / 2.0 - 2.0, 22.0),
        );
        painter.text(up.center(), Align2::CENTER_CENTER, "^", name_font.clone(), pal.dim);
        if ui.interact(up, Id::new("font-up"), Sense::click()).clicked() {
            acts.push(Act::FontScroll(-1));
        }
    }
    if f.scroll + visible < theme::URW_FACES.len() {
        let down = Rect::from_min_size(
            Pos2::new(list_rect.left() + list_w / 2.0 + 2.0, list_rect.bottom() + 4.0),
            Vec2::new(list_w / 2.0 - 2.0, 22.0),
        );
        painter.text(down.center(), Align2::CENTER_CENTER, "v", name_font, pal.dim);
        if ui
            .interact(down, Id::new("font-down"), Sense::click())
            .clicked()
        {
            acts.push(Act::FontScroll(1));
        }
    }

    footer_hint(
        painter,
        rect,
        m,
        pal,
        &[
            ("Up / Down", "choose"),
            ("PgUp / PgDn", "scroll"),
            ("", "Type a letter to search"),
            ("Enter", "apply"),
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
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Document Summary", 720.0, 440.0);
    let font = FontId::new(m.size * 0.8, theme::mono_family(Style::default()));
    let lines = vec![
        format!("Document:    {}", doc.name),
        format!(
            "Location:    {}",
            doc.path
                .as_ref()
                .map(|p| short_path(p))
                .unwrap_or_else(|| "(not saved yet)".to_string())
        ),
        format!("Pages:       {}", doc.page_count()),
        format!("Words:       {}", doc.word_count()),
        format!("Characters:  {}", doc.char_count()),
        format!("Paragraphs:  {}", doc.paras.len()),
        format!("Base font:   {}", theme::urw_name(doc.base_font)),
        format!("Line space:  {}%", doc.spacing),
        format!(
            "Saved:       {}",
            if doc.dirty { "unsaved changes" } else { "up to date" }
        ),
    ];
    let mut y = inner.top() + 6.0;
    for line in lines {
        painter.text(
            Pos2::new(inner.left(), y),
            Align2::LEFT_TOP,
            line,
            font.clone(),
            pal.fg,
        );
        y += font.size * 1.55;
    }
    let galley = painter.layout_job(key_label_job(font.size, "Enter", "Close", pal.bright, pal.fg));
    let w = galley.size().x + 24.0;
    draw_key_button(
        ui,
        painter,
        inner.center().x - w * 0.5,
        rect.bottom() - 52.0,
        m.line_h + 4.0,
        24.0,
        font.size,
        "Enter",
        "Close",
        "summary-close",
        pal,
        pal.dim,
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
    acts: &mut Vec<Act>,
) {
    let (rect, inner) = panel(
        painter,
        geo.screen,
        m,
        pal,
        "About DocPerfect",
        760.0,
        500.0,
    );
    let big = FontId::new(m.size * 1.15, theme::mono_family(Style::default()));
    let font = FontId::new((m.size * 0.70).min(17.0), theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(inner.center().x, inner.top()),
        Align2::CENTER_TOP,
        "DOCPERFECT",
        big,
        pal.bright,
    );
    let lines = [
        format!("version {}", env!("CARGO_PKG_VERSION")),
        String::new(),
        "A portable character-mode word processor".to_string(),
        "inspired by WordPerfect for UNIX.".to_string(),
        String::new(),
        "One window, ordinary files, no installer,".to_string(),
        "no account and no cloud.".to_string(),
        String::new(),
        "Built with Rust and egui.".to_string(),
        "Typefaces: Terminus and the URW Base 35 (free licences).".to_string(),
        "Spelling uses an everyday word list; add your own".to_string(),
        "words with the A key during a spell check.".to_string(),
    ];
    let body_top = inner.top() + m.line_h * 1.85;
    let btn_h = m.line_h + 6.0;
    let btn_y = rect.bottom() - btn_h - 14.0;
    let line_step = ((btn_y - 34.0 - body_top) / lines.len() as f32).min(font.size * 1.32);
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
    let key_fmt = egui::TextFormat {
        font_id: FontId::new(
            font.size,
            theme::mono_family(Style {
                bold: true,
                ..Style::default()
            }),
        ),
        color: pal.bright,
        ..Default::default()
    };
    let text_fmt = egui::TextFormat {
        font_id: font.clone(),
        color: pal.fg,
        ..Default::default()
    };
    let mut help_job = egui::text::LayoutJob::default();
    help_job.append("Press ", 0.0, text_fmt.clone());
    help_job.append("F3", 0.0, key_fmt.clone());
    help_job.append(" for help.   ", 0.0, text_fmt.clone());
    help_job.append("Esc", 0.0, key_fmt.clone());
    help_job.append(" then ", 0.0, text_fmt.clone());
    help_job.append("=", 0.0, key_fmt);
    help_job.append(" opens the menu.", 0.0, text_fmt);
    let help_galley = painter.layout_job(help_job);
    painter.galley(
        Pos2::new(
            inner.center().x - help_galley.size().x * 0.5,
            (y + 4.0).min(btn_y - help_galley.size().y - 10.0),
        ),
        help_galley,
        pal.fg,
    );

    let btn_size = (m.size * 0.78).min(18.0);
    let galley = painter.layout_job(key_label_job(
        btn_size,
        "Enter / Esc",
        "Close",
        pal.bright,
        pal.fg,
    ));
    let w = galley.size().x + 28.0;
    draw_key_button(
        ui,
        painter,
        inner.center().x - w * 0.5,
        btn_y,
        btn_h,
        28.0,
        btn_size,
        "Enter / Esc",
        "Close",
        "about-close",
        pal,
        pal.bright,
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
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Find and Replace", 620.0, 330.0);
    let font = FontId::new(m.size, theme::mono_family(Style::default()));
    let small = FontId::new(m.size * 0.82, theme::mono_family(Style::default()));
    let mut y = inner.top();
    for (i, (label, value)) in [("Find:", &r.find), ("Replace:", &r.replace)]
        .iter()
        .enumerate()
    {
        let active = r.field as usize == i;
        painter.text(
            Pos2::new(inner.left(), y + 4.0),
            Align2::LEFT_TOP,
            *label,
            font.clone(),
            if active { pal.bright } else { pal.dim },
        );
        let field = Rect::from_min_size(
            Pos2::new(inner.left() + m.char_w * 11.0, y),
            Vec2::new(inner.width() - m.char_w * 11.0, m.line_h + 8.0),
        );
        painter.rect_filled(field, 0.0, pal.sel_bg);
        painter.text(
            Pos2::new(field.left() + 6.0, y + 4.0),
            Align2::LEFT_TOP,
            value,
            font.clone(),
            pal.sel_fg,
        );
        if active {
            let w = painter
                .layout_no_wrap(value.to_string(), font.clone(), pal.sel_fg)
                .size()
                .x;
            painter.rect_filled(
                Rect::from_min_size(
                    Pos2::new(field.left() + 6.0 + w + 1.0, y + 6.0),
                    Vec2::new(7.0, m.line_h - 4.0),
                ),
                0.0,
                pal.sel_fg,
            );
        }
        y += m.line_h * 2.2;
    }
    painter.text(
        Pos2::new(inner.left(), y + 6.0),
        Align2::LEFT_TOP,
        &r.message,
        small.clone(),
        pal.bright,
    );
    let base = rect.bottom() - 54.0;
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
            x,
            base,
            m.line_h + 4.0,
            18.0,
            small.size,
            key,
            label,
            ("replace", key),
            pal,
            pal.dim,
            act,
            acts,
        );
        x = right + 8.0;
    }
    paint_key_label(
        painter,
        Pos2::new(inner.center().x, rect.bottom() - 88.0),
        small.size,
        "Tab",
        "switches fields",
        pal.fg,
        pal.dim,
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
    let (rect, inner) = panel(painter, geo.screen, m, pal, "Unsaved changes", 560.0, 240.0);
    let font = FontId::new(m.size, theme::mono_family(Style::default()));
    painter.text(
        Pos2::new(inner.center().x, inner.top() + 6.0),
        Align2::CENTER_TOP,
        format!("Save changes to {}?", doc.name),
        font.clone(),
        pal.bright,
    );
    let base = rect.bottom() - 60.0;
    let buttons = [
        ("Y", "Save", Act::ConfirmSave),
        ("N", "Discard", Act::ConfirmDiscard),
        ("C", "Cancel", Act::OverlayClose),
    ];
    let mut x = inner.left();
    for (key, label, act) in buttons {
        let right = draw_key_button(
            ui,
            painter,
            x,
            base,
            m.line_h + 4.0,
            22.0,
            font.size,
            key,
            label,
            ("confirm", key),
            pal,
            pal.dim,
            act,
            acts,
        );
        x = right + 8.0;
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
                .layout_no_wrap(k.to_string(), key_font.clone(), pal.bright)
                .size()
                .x;
            total += 4.0;
            total += painter
                .layout_no_wrap(l.to_string(), lab_font.clone(), pal.fg)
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
            pal.bright,
        );
        x += painter
            .layout_no_wrap(k.to_string(), key_font.clone(), pal.bright)
            .size()
            .x
            + 4.0;
        painter.text(
            Pos2::new(x, cy),
            Align2::LEFT_CENTER,
            *l,
            lab_font.clone(),
            pal.fg,
        );
        x += painter
            .layout_no_wrap(l.to_string(), lab_font.clone(), pal.fg)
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
            let p = preview::build(ctx, self.doc(), 12.0, &name);
            self.preview = Some(p);
            self.overlay = Overlay::Preview(0);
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
        self.lines = layout_doc(self.doc(), geo.content_cols);
        self.rows = geo.rows;

        if self.screenshot.is_none() {
            self.handle_input(ctx);
            self.lines = layout_doc(self.doc(), geo.content_cols);
            self.ensure_visible(&geo, &m);
        } else {
            self.docs[self.active].scroll = 0;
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
        let line = line_for_pos(&self.lines, self.doc().cursor);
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
        d
    }
}
