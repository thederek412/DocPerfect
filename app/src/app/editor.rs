use super::*;

impl App {
    // ----- drawing -----------------------------------------------------

    pub(super) fn draw(&mut self, ctx: &egui::Context, m: &Metrics, geo: &Geo) {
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
                            | Overlay::Recent(_)
                            | Overlay::Templates(_)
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
                            self.smart_punctuation,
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
                        Overlay::Recent(sel) => draw_recent(
                            ui,
                            &painter,
                            geo,
                            m,
                            &ui_pal,
                            *sel,
                            &self.recent_files,
                            &mut acts,
                        ),
                        Overlay::Templates(sel) => {
                            let entries = templates::list_templates(&self.cfg_dir);
                            draw_templates(
                                ui,
                                &painter,
                                geo,
                                m,
                                &ui_pal,
                                *sel,
                                &entries,
                                &mut acts,
                            );
                        }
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

    pub(super) fn line_x(&self, para: usize, start: usize, end: usize, geo: &Geo, m: &Metrics, doc: &Doc) -> f32 {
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
    pub(super) fn word_anchor(&self, geo: &Geo, m: &Metrics, miss: &Miss) -> Pos2 {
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

    pub(super) fn codes_height(&self, geo: &Geo) -> f32 {
        if self.show_codes {
            (geo.text.height() * 0.42).clamp(115.0, 310.0)
        } else {
            0.0
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_styled_span(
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

    pub(super) fn draw_text(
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
                        VLineKind::TableTop | VLineKind::HRule => true,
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
                    VLineKind::HRule => {
                        let y_mid = y + m.line_h * 0.5;
                        let x_end = geo.text_x + geo.content_cols as f32 * m.char_w;
                        painter.line_segment(
                            [Pos2::new(geo.text_x, y_mid), Pos2::new(x_end, y_mid)],
                            Stroke::new(1.2_f32, pal.fg),
                        );
                        if i == cursor_line {
                            let show =
                                self.screenshot.is_some() || (self.time * 1.7).fract() < 0.62;
                            if show {
                                painter.rect_filled(
                                    Rect::from_min_size(
                                        Pos2::new(geo.text_x, y),
                                        Vec2::new(m.char_w, m.line_h),
                                    ),
                                    0.0,
                                    pal.fg,
                                );
                            }
                        }
                    }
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
    pub(super) fn draw_marks_range(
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

    pub(super) fn pos_at(&self, _ctx: &egui::Context, pos: Pos2, geo: &Geo, m: &Metrics) -> Pos {
        let doc = self.doc();
        let row = ((pos.y - geo.text.top() - 2.0) / m.line_h).floor() as i32 + doc.scroll as i32;
        if row < 0 {
            return Pos::default();
        }
        let row = (row as usize).min(self.lines.len().saturating_sub(1));
        let l = self.lines[row];
        match l.kind {
            VLineKind::HRule => Pos::new(l.para, 0),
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

    pub(super) fn draw_status(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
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
        let (pg_label, quiet_words) = match &self.page_map {
            Some(pm) if pm.doc_idx == self.active && pm.total_pages >= 1 => {
                let mut cur_pg = 1usize;
                for (i, &start_pos) in pm.page_starts.iter().enumerate() {
                    if doc.cursor >= start_pos {
                        cur_pg = i + 1;
                    } else {
                        break;
                    }
                }
                (format!("{}/{}", cur_pg, pm.total_pages), Some(pm.word_count))
            }
            _ => (format!("{}", page), None),
        };
        let text = format!(
            "Doc {}  Pg {}  Ln {}  Pos {}",
            self.active + 1,
            pg_label,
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
            let sel_txt = doc.selected_text();
            let bw = sel_txt.split_whitespace().count();
            let bc = sel_txt.chars().count();
            flags.push(format!("Block: {}w {}c", bw, bc));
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
        let mut right_word_room = sep_x;
        if let Some(wc) = quiet_words {
            let wc_str = format!("{} words", wc);
            let wc_w = wc_str.chars().count() as f32 * m.char_w;
            let left_w = left.chars().count() as f32 * m.char_w;
            if geo.text_left + left_w + 24.0 + wc_w + 16.0 < sep_x {
                let wx = sep_x - 10.0 - wc_w;
                paint_cells(
                    painter,
                    wx,
                    geo.status_y + 2.0 + m.ui_dy,
                    &wc_str,
                    &font,
                    pal.ui_dim,
                    m.char_w,
                );
                right_word_room = wx - 10.0;
            }
        }
        if !left.is_empty() {
            // On a narrow window a long message would run into the position
            // block on the right; cut it with an ellipsis instead.
            let max_chars =
                (((right_word_room - geo.text_left - 8.0) / m.char_w).floor()).max(0.0) as usize;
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

    pub(super) fn draw_legend(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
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

    pub(super) fn draw_preview(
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

    pub(super) fn ensure_visible(&mut self, geo: &Geo, m: &Metrics) {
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

}
