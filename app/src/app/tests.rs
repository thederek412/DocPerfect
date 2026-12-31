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
                smart_punctuation: true,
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
                clipboard_rich: None,
                recent_files: Vec::new(),
                doc_rev: 1,
                page_map: None,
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
                smart_punctuation: true,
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
                clipboard_rich: None,
                recent_files: Vec::new(),
                doc_rev: 1,
                page_map: None,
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
        assert_eq!(total_items, 102, "expected 102 unique menu commands");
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
                smart_punctuation: true,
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
                clipboard_rich: None,
                recent_files: Vec::new(),
                doc_rev: 1,
                page_map: None,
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
                smart_punctuation: true,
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
                clipboard_rich: None,
                recent_files: Vec::new(),
                doc_rev: 1,
                page_map: None,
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
            smart_punctuation: true,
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
            clipboard_rich: None,
            recent_files: Vec::new(),
            doc_rev: 1,
            page_map: None,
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

    #[test]
    fn formatted_copy_paste_plain_and_external_override() {
        let mut d = Doc::new("CLIP.ODT");
        let bold = Style { bold: true, size: Some(16), ..Style::default() };
        d.insert_text("Hi", bold);
        let mut app = make_test_app(d, false);
        app.doc_mut().block = Some((Pos::new(0, 0), Pos::new(0, 2)));
        let text = app.doc().selected_text();
        app.clipboard_rich = app.doc().selected_paras();
        app.clipboard = text.clone();
        app.doc_mut().block = None;
        app.set_cursor(Pos::new(0, 2), false);

        // Rich paste preserves bold + 16pt.
        app.paste_text(&text, false);
        assert!(app.doc().paras[0].chars[2].style.bold);
        assert_eq!(app.doc().paras[0].chars[2].style.size, Some(16));

        // Paste plain strips style to current typing style.
        app.typing = Style::default();
        app.typing_override = true;
        app.paste_text(&text, true);
        assert!(!app.doc().paras[0].chars[4].style.bold);
        assert_eq!(app.doc().paras[0].chars[4].style.size, None);

        // External clipboard text (mismatching self.clipboard) ignores clipboard_rich.
        app.paste_text("Ext", false);
        assert!(!app.doc().paras[0].chars[6].style.bold);
    }

    #[test]
    fn recent_files_persist_dedup_and_cap_at_eight() {
        let tmp = std::env::temp_dir().join(format!("dp-recent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let mut app = make_test_app(Doc::new("R.ODT"), false);
        app.cfg_dir = tmp.clone();

        for i in 0..10 {
            app.record_recent(&tmp.join(format!("f{i}.odt")));
        }
        assert_eq!(app.recent_files.len(), 8);
        assert!(app.recent_files[0].ends_with("f9.odt"));

        // Re-recording an older entry promotes it to index 0 without duplicating.
        let p5 = tmp.join("f5.odt");
        app.record_recent(&p5);
        assert_eq!(app.recent_files.len(), 8);
        assert!(app.recent_files[0].ends_with("f5.odt"));

        let loaded = load_recent_files(&tmp);
        assert_eq!(loaded, app.recent_files);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn templates_builtins_and_custom_round_trip() {
        let tmp = std::env::temp_dir().join(format!("dp-tpl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let entries = templates::list_templates(&tmp);
        assert_eq!(entries.len(), 4);
        for e in &entries {
            let d = templates::load_template(e, theme::DEFAULT_FONT, true).expect("load builtin");
            assert!(!d.paras.is_empty());
        }
        let inv = templates::load_template(&entries[0], theme::DEFAULT_FONT, true).unwrap();
        assert!(inv.paras.iter().any(|p| p.hrule));
        let item_tbl = inv.paras.iter().filter_map(|p| p.table.as_ref()).nth(1).unwrap();
        assert!(item_tbl.horizontal_only && item_tbl.header_shade);
        assert!(inv.plain_text().contains("INV-2026-001"));

        // Save custom template and verify list + reload.
        templates::save_doc_as_template(&tmp, "My Custom", &inv).expect("save custom");
        let after = templates::list_templates(&tmp);
        assert_eq!(after.len(), 5);
        let custom = after.iter().find(|e| e.name == "My Custom").unwrap();
        let reloaded = templates::load_template(custom, theme::DEFAULT_FONT, true).unwrap();
        assert!(reloaded.plain_text().contains("AI Consulting"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn page_map_cache_matches_preview_and_hrule_navigation_works() {
        let ctx = eframe::egui::Context::default();
        theme::install_fonts(&ctx);
        let mut d = Doc::new("PM.ODT");
        d.insert_text("Above", Style::default());
        assert!(d.insert_horizontal_rule());
        d.insert_text("Below", Style::default());
        let mut app = make_test_app(d, false);
        app.lines = layout_doc(app.doc(), 78);

        let _ = ctx.run(Default::default(), |ctx| {
            app.refresh_page_map(ctx);
            let prev = preview::build(ctx, app.doc(), &app.doc().name);
            let pm = app.page_map.as_ref().unwrap();
            assert_eq!(pm.total_pages, prev.pages.len());
            assert_eq!(
                pm.page_starts,
                prev.pages
                    .iter()
                    .map(|p| p.first_pos().unwrap_or_default())
                    .collect::<Vec<_>>()
            );
        });

        // ArrowUp from "Below" lands on HRule (para 1), ArrowUp again lands on "Above" (para 0).
        app.set_cursor(Pos::new(2, 0), false);
        app.vertical_move(-1, false);
        assert_eq!(app.doc().cursor, Pos::new(1, 0));
        app.vertical_move(-1, false);
        assert_eq!(app.doc().cursor, Pos::new(0, 0));
        app.vertical_move(1, false);
        assert_eq!(app.doc().cursor, Pos::new(1, 0));
        app.vertical_move(1, false);
        assert_eq!(app.doc().cursor, Pos::new(2, 0));
    }
