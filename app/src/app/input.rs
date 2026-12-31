use super::*;

impl App {
    // ----- keyboard ----------------------------------------------------

    pub(super) fn handle_input(&mut self, ctx: &egui::Context) {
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
            UiMode::Recent => self.handle_recent(&events),
            UiMode::Templates => self.handle_templates(&events),
            UiMode::ConfirmExit => self.handle_confirm(&events, ctx),
        }
    }

    pub(super) fn handle_splash(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_about(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_simple(&mut self, events: &[egui::Event]) {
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

    pub(super) fn menu_checked(&self, cmd: Cmd) -> bool {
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

    pub(super) fn handle_menu(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn handle_editor(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn after_edit(&mut self) {
        self.goal_col = None;
        self.bump_doc_rev();
    }

    pub(super) fn begin_delete(&mut self) {
        if self.doc().has_block() {
            self.doc_mut().begin_action();
        } else {
            self.doc_mut().begin_typing();
        }
    }

    pub(super) fn handle_key(&mut self, key: Key, mods: Modifiers, repeat: bool, ctx: &egui::Context) {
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

    pub(super) fn vertical_move(&mut self, dir: i32, extend: bool) {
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
        if matches!(l.kind, VLineKind::HRule) {
            self.set_cursor(Pos::new(l.para, 0), extend);
            self.goal_col = Some(col);
            return;
        }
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

    pub(super) fn pos_in_line(&self, l: VLine, screen_col: usize, dir: i32) -> Option<Pos> {
        let doc = self.doc();
        match l.kind {
            VLineKind::HRule => Some(Pos::new(l.para, 0)),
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

    pub(super) fn page_move(&mut self, dir: i32, extend: bool) {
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
                VLineKind::Text { .. } | VLineKind::TableRow { .. } | VLineKind::HRule
            )
        {
            target += 1;
        }
        let l = self.lines[target];
        let pos = match l.kind {
            VLineKind::Text { start, end } => Pos::new(l.para, (start + col).min(end)),
            VLineKind::TableRow { row, .. } => Pos::cell(l.para, row, 0, 0),
            VLineKind::HRule => Pos::new(l.para, 0),
            _ => Pos::new(l.para, 0),
        };
        self.set_cursor(pos, extend);
    }

    pub(super) fn cancel(&mut self) {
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

    pub(super) fn handle_prompt(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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
            PromptKind::SaveTemplate => {
                match templates::save_doc_as_template(&self.cfg_dir, &text, self.doc()) {
                    Ok(p) => {
                        let nm = p.file_stem().and_then(|s| s.to_str()).unwrap_or("template");
                        self.flash(format!("Saved template '{}'", nm));
                    }
                    Err(e) => self.flash(e),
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

    pub(super) fn handle_columns(&mut self, events: &[egui::Event]) {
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

    pub(super) fn generate_toc(&mut self, ctx: &egui::Context, title: &str) {
        match build_table_of_contents(self.doc_mut(), ctx, title) {
            Ok((at, entries)) => {
                self.set_cursor(Pos::new(at, 0), false);
                self.after_edit();
                self.flash(format!("Table of Contents: {} entries", entries));
            }
            Err(msg) => self.flash(msg),
        }
    }

    pub(super) fn handle_toc(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn handle_macros(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn handle_dingbat(&mut self, events: &[egui::Event]) {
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

    pub(super) fn insert_dingbat_char(&mut self, ch: char) {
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

    pub(super) fn insert_special_char(&mut self, ch: char) {
        self.overlay = Overlay::None;
        let style = self.typing;
        self.doc_mut().begin_action();
        self.doc_mut().insert_text(&ch.to_string(), style);
        self.after_text_insert();
        self.flash(format!("Inserted U+{:04X}", ch as u32));
    }

    pub(super) fn apply_print_color(&mut self, color: model::PrintColor) {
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

    pub(super) fn adjust_para_format(&mut self, row: usize, delta: i32) {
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

    pub(super) fn handle_para_format(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_section_layout(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_print_color(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_endnote(&mut self, events: &[egui::Event]) {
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

    pub(super) fn save_endnote(&mut self) {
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

    pub(super) fn adjust_endnote_opt(&mut self, opt: usize, delta: i32) {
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

    pub(super) fn handle_special_char(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_files(&mut self, events: &[egui::Event], _ctx: &egui::Context) {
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

    pub(super) fn file_activate(&mut self) {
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

    pub(super) fn handle_help(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_print(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn handle_preview(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn handle_spell(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_fix(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_thesaurus(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_header_footer(&mut self, events: &[egui::Event]) {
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

    pub(super) fn hf_ensure_snap(&mut self) {
        let need = matches!(&self.overlay, Overlay::HeaderFooter(st) if !st.snap_taken);
        if need {
            self.doc_mut().begin_action();
            if let Overlay::HeaderFooter(st) = &mut self.overlay {
                st.snap_taken = true;
            }
        }
    }

    pub(super) fn adjust_header_footer(&mut self, sel: usize, delta: i32) {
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

    pub(super) fn pgnum_ensure_snap(&mut self) {
        let need = matches!(&self.overlay, Overlay::PageNumber(st) if !st.snap_taken);
        if need {
            self.doc_mut().begin_action();
            if let Overlay::PageNumber(st) = &mut self.overlay {
                st.snap_taken = true;
            }
        }
    }

    pub(super) fn handle_page_number(&mut self, events: &[egui::Event]) {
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

    pub(super) fn adjust_page_number(&mut self, sel: usize, delta: i32) {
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

    pub(super) fn handle_tab_set(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_footnote(&mut self, events: &[egui::Event]) {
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

    pub(super) fn save_footnote_edit(&mut self) {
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

    pub(super) fn adjust_footnote_opt(&mut self, opt: usize, delta: i32) {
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

    pub(super) fn handle_styles(&mut self, events: &[egui::Event]) {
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

    pub(super) fn save_style_edit(&mut self) {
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

    pub(super) fn handle_page_setup(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_table_create(&mut self, events: &[egui::Event]) {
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

    pub(super) fn confirm_table_create(&mut self) {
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

    pub(super) fn handle_table_edit(&mut self, events: &[egui::Event]) {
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
                    } => *sel = (*sel + 1).min(13),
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

    pub(super) fn exec_table_edit(&mut self, sel: usize, delta: i32) {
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
                let (b, h, ho) = self
                    .doc()
                    .current_table()
                    .map(|t| (t.borders, t.header_rule, t.horizontal_only))
                    .unwrap_or((true, true, false));
                let cur = match (b, h, ho) {
                    (true, true, false) => 0i32,
                    (true, false, false) => 1,
                    (true, _, true) => 2,
                    _ => 3,
                };
                let next = (cur + step).rem_euclid(4);
                let (nb, nh, nho) = match next {
                    0 => (true, true, false),
                    1 => (true, false, false),
                    2 => (true, true, true),
                    _ => (false, false, false),
                };
                self.doc_mut().begin_action();
                self.doc_mut().table_set_border_style(nb, nh, nho);
                self.bump_doc_rev();
            }
            10 => {
                self.doc_mut().begin_action();
                self.doc_mut().table_toggle_header_shade();
                self.bump_doc_rev();
            }
            11 => {
                self.doc_mut().begin_action();
                self.doc_mut().table_toggle_row_shade();
                self.bump_doc_rev();
            }
            12 => {
                let step = if delta == 0 { 1 } else { delta };
                self.doc_mut().begin_action();
                self.doc_mut().table_cycle_row_rules(step);
                self.bump_doc_rev();
            }
            13 => {
                if delta == 0 {
                    self.doc_mut().begin_action();
                    self.doc_mut().table_delete();
                    self.overlay = Overlay::None;
                    self.bump_doc_rev();
                    self.flash("Table deleted");
                }
            }
            _ => {}
        }
    }

    pub(super) fn adjust_page_setup(&mut self, delta: i32) {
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
        self.bump_doc_rev();
    }

    pub(super) fn handle_recent(&mut self, events: &[egui::Event]) {
        let len = self.recent_files.len();
        let mut close = false;
        let mut pick: Option<usize> = None;
        let mut clear = false;
        if let Overlay::Recent(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } if len > 0 => {
                        *sel = sel.saturating_sub(1);
                    }
                    egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } if len > 0 => {
                        *sel = (*sel + 1).min(len - 1);
                    }
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } if len > 0 => {
                        pick = Some(*sel);
                    }
                    egui::Event::Key { key: Key::C, pressed: true, .. } if len > 0 => {
                        clear = true;
                    }
                    egui::Event::Text(t) => {
                        if let Some(ch) = t.chars().next().filter(|_| t.chars().count() == 1) {
                            if let Some(d) = ch.to_digit(10) {
                                let idx = d as usize;
                                if idx >= 1 && idx <= len {
                                    pick = Some(idx - 1);
                                }
                            } else if ch.eq_ignore_ascii_case(&'c') && len > 0 {
                                clear = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if clear {
            self.clear_recent_files();
        } else if let Some(idx) = pick {
            self.open_recent_index(idx);
        }
    }

    pub(super) fn handle_templates(&mut self, events: &[egui::Event]) {
        let entries = templates::list_templates(&self.cfg_dir);
        let len = entries.len();
        let mut close = false;
        let mut pick: Option<usize> = None;
        let mut save_cur = false;
        if let Overlay::Templates(sel) = &mut self.overlay {
            for ev in events {
                match ev {
                    egui::Event::Key { key: Key::Escape, pressed: true, .. } => close = true,
                    egui::Event::Key { key: Key::ArrowUp, pressed: true, .. } if len > 0 => {
                        *sel = sel.saturating_sub(1);
                    }
                    egui::Event::Key { key: Key::ArrowDown, pressed: true, .. } if len > 0 => {
                        *sel = (*sel + 1).min(len - 1);
                    }
                    egui::Event::Key { key: Key::Enter, pressed: true, .. } if len > 0 => {
                        pick = Some(*sel);
                    }
                    egui::Event::Key { key: Key::S, pressed: true, .. } => {
                        save_cur = true;
                    }
                    egui::Event::Text(t) => {
                        if let Some(ch) = t.chars().next().filter(|_| t.chars().count() == 1) {
                            if let Some(d) = ch.to_digit(10) {
                                let idx = d as usize;
                                if idx >= 1 && idx <= len {
                                    pick = Some(idx - 1);
                                }
                            } else if ch.eq_ignore_ascii_case(&'s') {
                                save_cur = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if close {
            self.overlay = Overlay::None;
        } else if save_cur {
            self.prompt(PromptKind::SaveTemplate, "Save current document as template:", "");
        } else if let Some(idx) = pick {
            self.create_from_template(idx);
        }
    }

    pub(super) fn handle_setup(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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
                    } => *sel = (*sel + 1) % 7,
                    egui::Event::Key {
                        key: Key::ArrowUp,
                        pressed: true,
                        ..
                    } => *sel = (*sel + 6) % 7,
                    egui::Event::Key {
                        key: Key::ArrowLeft,
                        pressed: true,
                        ..
                    } => match *sel {
                        0 | 2 | 3 | 4 | 5 => delta = -1,
                        1 => vdelta = -1,
                        _ => {}
                    },
                    egui::Event::Key {
                        key: Key::ArrowRight,
                        pressed: true,
                        ..
                    } => match *sel {
                        0 | 2 | 3 | 4 | 5 => delta = 1,
                        1 => vdelta = 1,
                        _ => {}
                    },
                    egui::Event::Key {
                        key: Key::Enter,
                        pressed: true,
                        ..
                    } => match *sel {
                        6 => folder = true,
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
                    5 => {
                        self.smart_punctuation = !self.smart_punctuation;
                        self.apply_smart_punctuation();
                    }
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

    pub(super) fn handle_fonts(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_replace(&mut self, events: &[egui::Event]) {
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

    pub(super) fn handle_confirm(&mut self, events: &[egui::Event], ctx: &egui::Context) {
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

    pub(super) fn apply_acts(&mut self, acts: Vec<Act>, ctx: &egui::Context) {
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
                        5 => {
                            self.smart_punctuation = !self.smart_punctuation;
                            self.apply_smart_punctuation();
                        }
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
                Act::RecentPick(idx) => self.open_recent_index(idx),
                Act::RecentClear => self.clear_recent_files(),
                Act::TemplatePick(idx) => self.create_from_template(idx),
                Act::TemplateSaveCurrent => {
                    self.prompt(PromptKind::SaveTemplate, "Save current document as template:", "");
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

}
