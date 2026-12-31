use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CodeKind {
    Text,
    DocHeader,
    Format,
    Structural,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum CodeAction {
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
    ParaHRule,
    DocBaseFont,
    DocHeaderFooter(u8),
    DocPageNum,
    DocTabs,
    DocColumns,
    DocHyphenation,
    Footnote(u32),
    Endnote(u32),
}

pub(super) struct CodeChunk {
    pub(super) text: String,
    pub(super) kind: CodeKind,
    pub(super) pos: Pos,
    pub(super) break_after: bool,
    pub(super) style_before: Style,
    pub(super) action: CodeAction,
    /// Index in `collect_base_code_chunks()`, or `None` for synthesized pending codes.
    pub(super) base_idx: Option<usize>,
}

impl CodeChunk {
    pub(super) fn is_code(&self) -> bool {
        self.kind != CodeKind::Text
    }

    pub(super) fn is_nav_stop(&self) -> bool {
        self.kind != CodeKind::DocHeader && self.action != CodeAction::None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RevealDelResult {
    NotCode,
    Deleted,
    Blocked,
}

pub(super) fn effective_style_eq(a: Style, b: Style, base_font: usize, base_size: u8) -> bool {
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

pub(super) fn style_flag_get(s: Style, attr: model::StyleAttr) -> bool {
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

pub(super) fn style_flag_set(s: &mut Style, attr: model::StyleAttr, val: bool) {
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

pub(super) const PAIRED_ATTRS_OPEN: [(model::StyleAttr, &str, &str); 9] = [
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

pub(super) struct CodesLayout {
    pub(super) pane: Rect,
    pub(super) ruler_h: f32,
    pub(super) font: FontId,
    pub(super) code_font: FontId,
    pub(super) placed: Vec<(Rect, usize)>,
    pub(super) cursor_idx: Option<usize>,
    pub(super) doc_header_divider_y: Option<f32>,
    pub(super) scroll_row: usize,
    pub(super) visible_rows: usize,
    pub(super) total_rows: usize,
}


#[allow(clippy::too_many_arguments)]
pub(super) fn reveal_cursor_chunk(chunks: &[CodeChunk], cursor: Pos) -> Option<usize> {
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

pub(super) fn close_inline_code_chunks(end_pos: Pos, cur_style: &mut Style, chunks: &mut Vec<CodeChunk>) {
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
pub(super) fn push_char_code_chunks(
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


impl App {
    pub(super) fn collect_base_code_chunks(&self) -> Vec<CodeChunk> {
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
            if p.hrule && p.chars.is_empty() && p.table.is_none() {
                chunks.push(CodeChunk {
                    text: "[HRule]".to_string(),
                    kind: CodeKind::Structural,
                    pos: Pos::new(pi, 0),
                    break_after: true,
                    style_before: Style::default(),
                    action: CodeAction::ParaHRule,
                    base_idx: None,
                });
                continue;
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

    pub(super) fn build_reveal_chunks(&self) -> (Vec<CodeChunk>, Option<usize>) {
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
    pub(super) fn collect_code_chunks(&self) -> Vec<CodeChunk> {
        self.build_reveal_chunks().0
    }

    pub(super) fn step_reveal_cursor(&mut self, dir: i32) {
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

    pub(super) fn delete_reveal_code(&mut self, forward: bool) -> RevealDelResult {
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
            | CodeAction::ParaHanging
            | CodeAction::ParaHRule => {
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
                    CodeAction::ParaHRule => model::ParaCodeKind::HRule,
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

    pub(super) fn apply_code_click(&mut self, idx: usize) -> Option<CodeAction> {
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

    pub(super) fn apply_code_double_click(&mut self, idx: usize, ctx: &egui::Context) {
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

    pub(super) fn layout_code_chunks(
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

    pub(super) fn code_chunk_at(&self, ctx: &egui::Context, pos: Pos2, geo: &Geo, m: &Metrics) -> Option<usize> {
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

    pub(super) fn draw_codes(&self, painter: &egui::Painter, geo: &Geo, m: &Metrics, pal: &Palette) {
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

}
