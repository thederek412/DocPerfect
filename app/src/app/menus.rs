use super::*;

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
    InsertHRule,
    RecentFiles,
    Templates,
}

pub(super) struct MenuItem {
    pub(super) label: &'static str,
    pub(super) hotkey: usize,
    pub(super) shortcut: &'static str,
    pub(super) cmd: Cmd,
}

impl MenuItem {
    pub(super) fn hotkey_char(&self) -> Option<char> {
        self.label.chars().nth(self.hotkey)
    }
}

pub(super) struct SubmenuDef {
    pub(super) label: &'static str,
    pub(super) hotkey: usize,
    pub(super) rows: Vec<Row>,
}

impl SubmenuDef {
    pub(super) fn hotkey_char(&self) -> Option<char> {
        self.label.chars().nth(self.hotkey)
    }
}

pub(super) enum Row {
    Item(MenuItem),
    Submenu(SubmenuDef),
    Sep,
}

pub(super) struct MenuDef {
    pub(super) title: &'static str,
    pub(super) hotkey: usize,
    pub(super) rows: Vec<Row>,
}

impl MenuDef {
    pub(super) fn hotkey_char(&self) -> Option<char> {
        self.title.chars().nth(self.hotkey)
    }
}

pub(super) fn item(label: &'static str, hotkey: usize, shortcut: &'static str, cmd: Cmd) -> Row {
    Row::Item(MenuItem {
        label,
        hotkey,
        shortcut,
        cmd,
    })
}

pub(super) fn submenu(label: &'static str, hotkey: usize, rows: Vec<Row>) -> Row {
    Row::Submenu(SubmenuDef { label, hotkey, rows })
}

pub(super) fn find_in_rows<'a>(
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

pub(super) fn find_command_title(menus: &[MenuDef], cmd: Cmd) -> Option<String> {
    for menu in menus {
        if let Some(it) = find_in_rows(&menu.rows, &mut |it| it.cmd == cmd) {
            return Some(it.label.to_string());
        }
    }
    None
}

pub(super) fn find_cmd_by_title(menus: &[MenuDef], title: &str) -> Option<Cmd> {
    for menu in menus {
        if let Some(it) = find_in_rows(&menu.rows, &mut |it| it.label == title) {
            return Some(it.cmd);
        }
    }
    None
}

pub(super) fn key_to_ascii_letter(key: Key) -> Option<char> {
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

pub(super) fn menus() -> Vec<MenuDef> {
    vec![
        MenuDef {
            title: "File",
            hotkey: 0,
            rows: vec![
                item("New Document", 0, "Ctrl+N", Cmd::NewDoc),
                item("New from Template...", 11, "", Cmd::Templates),
                item("Open...", 0, "Ctrl+O / F5", Cmd::Open),
                item("Recent Files...", 7, "", Cmd::RecentFiles),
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
                        item("Horizontal Rule", 2, "", Cmd::InsertHRule),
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

pub(super) struct MenuMetrics {
    pub(super) row_h: f32,
    pub(super) sep_h: f32,
    pub(super) font_sz: f32,
    pub(super) width: f32,
    pub(super) height: f32,
}

pub(super) fn menu_metrics(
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

pub(super) fn paint_menu_panel(painter: &egui::Painter, pal: &Palette, rect: Rect) {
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

pub(super) fn paint_menu_separator(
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
pub(super) fn paint_menu_row(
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


// ---------------------------------------------------------------------------
// Small helpers for menus
// ---------------------------------------------------------------------------

pub(super) fn first_in_rows(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| !matches!(r, Row::Sep))
}

pub(super) fn step_in_rows(rows: &[Row], from: usize, dir: i32) -> usize {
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

pub(super) fn first_item(menu: &MenuDef) -> Option<usize> {
    first_in_rows(&menu.rows)
}

pub(super) fn step_item(menu: &MenuDef, from: usize, dir: i32) -> usize {
    step_in_rows(&menu.rows, from, dir)
}


impl App {
    /// Padding shared by each menu name on the bar. Comfortably wide on
    /// standard windows and tightened on narrow ones so all nine menus stay
    /// inside the window without overflowing.
    pub(super) fn menu_gap(&self, geo: &Geo, m: &Metrics) -> f32 {
        let total: f32 = self
            .menus
            .iter()
            .map(|menu| menu.title.chars().count() as f32 * m.char_w)
            .sum();
        let slots = self.menus.len().max(1) as f32;
        let available = (geo.screen.width() - 8.0).max(total);
        ((available - total) / slots).clamp(6.0, m.char_w * 2.0)
    }

    pub(super) fn menu_bar_rects(&self, geo: &Geo, m: &Metrics) -> Vec<Rect> {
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

    pub(super) fn draw_bar(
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

    pub(super) fn draw_menu_dropdown(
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

}
