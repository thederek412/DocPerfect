//! The document model: styled characters grouped into paragraphs, a cursor,
//! a block selection, an undo stack and the small plain-text file format.

use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    /// Explicit font override index into `theme::URW_FACES`. If `None`,
    /// inherits the document's `base_font`.
    pub font: Option<usize>,
    /// Explicit point size override (e.g. 10, 12, 14, 18, 24). If `None`,
    /// inherits the document's `base_size`.
    pub size: Option<u8>,
}

impl Style {
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ch {
    pub c: char,
    pub style: Style,
}

#[derive(Clone, Debug)]
pub struct Para {
    pub chars: Vec<Ch>,
    pub align: Align,
    pub page_break: bool,
    /// Extra indentation in character cells.
    pub indent: u16,
}

impl Default for Para {
    fn default() -> Self {
        Self {
            chars: Vec::new(),
            align: Align::Left,
            page_break: false,
            indent: 0,
        }
    }
}

impl Para {
    pub fn text(&self) -> String {
        self.chars.iter().map(|c| c.c).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Default)]
pub struct Pos {
    pub p: usize,
    pub c: usize,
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

impl Default for Margins {
    fn default() -> Self {
        Self {
            top: 1.0,
            bottom: 1.0,
            left: 1.0,
            right: 1.0,
        }
    }
}

struct Snap {
    paras: Vec<Para>,
    cursor: Pos,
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

    pub fn welcome() -> Self {
        Self::from_markup("WELCOME.WPD", WELCOME_TEXT)
    }

    pub fn from_plain(name: &str, text: &str) -> Self {
        let mut d = Self::new(name);
        d.paras.clear();
        let body = text.strip_suffix('\n').unwrap_or(text);
        if body.is_empty() {
            d.paras.push(Para::default());
        } else {
            for line in body.split('\n') {
                let line = line.trim_end_matches('\r').replace('\t', "    ");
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
        // The optional second header line names the document's base font in
        // PostScript form, for example `\#FONT Times-Roman`.
        if let Some(rest) = text.strip_prefix("\\#FONT ") {
            let (name, tail) = match rest.split_once('\n') {
                Some((name, tail)) => (name, tail),
                None => (rest, ""),
            };
            if let Some(index) = crate::theme::urw_index(name) {
                d.base_font = index;
            }
            text = tail;
        }
        if let Some(rest) = text.strip_prefix("\\#SIZE ") {
            let (sz, tail) = match rest.split_once('\n') {
                Some((sz, tail)) => (sz, tail),
                None => (rest, ""),
            };
            if let Ok(s) = sz.trim().parse::<u8>() {
                d.base_size = s;
            }
            text = tail;
        }
        if let Some(rest) = text.strip_prefix("\\#PAGE ") {
            let (spec, tail) = match rest.split_once('\n') {
                Some((spec, tail)) => (spec, tail),
                None => (rest, ""),
            };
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
                    top: parse_m(2, 1.0),
                    bottom: parse_m(3, 1.0),
                    left: parse_m(4, 1.0),
                    right: parse_m(5, 1.0),
                };
            }
            text = tail;
        }
        let body = text.strip_suffix('\n').unwrap_or(text);
        let lines: Vec<&str> = body.split('\n').collect();
        for raw in lines.iter() {
            let line = raw.trim_end_matches('\r');
            let mut p = Para::default();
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
                    Some('I') => style.italic = true,
                    Some('i') => style.italic = false,
                    Some('C') => p.align = Align::Center,
                    Some('R') => p.align = Align::Right,
                    Some('L') => p.align = Align::Left,
                    Some('P') => p.page_break = true,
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
                        while let Some(digit) = it.peek().copied() {
                            if digit.is_ascii_digit() {
                                num.push(digit);
                                it.next();
                            } else {
                                break;
                            }
                        }
                        p.indent = num.parse::<u16>().unwrap_or(0);
                    }
                    Some('\\') => chars.push(Ch { c: '\\', style }),
                    Some(other) => {
                        chars.push(Ch { c: '\\', style });
                        chars.push(Ch { c: other, style });
                    }
                    None => chars.push(Ch { c: '\\', style }),
                }
            }
            p.chars = chars;
            d.paras.push(p);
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
        for p in &self.paras {
            let mut line = String::new();
            if p.page_break {
                line.push_str("\\P");
            }
            match p.align {
                Align::Center => line.push_str("\\C"),
                Align::Right => line.push_str("\\R"),
                Align::Left => {}
            }
            if p.indent > 0 {
                line.push_str(&format!("\\>{}", p.indent));
            }
            let mut cur = Style::default();
            for ch in &p.chars {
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
                    if ch.style.bold != cur.bold {
                        line.push_str(if ch.style.bold { "\\B" } else { "\\b" });
                    }
                    if ch.style.underline != cur.underline {
                        line.push_str(if ch.style.underline { "\\U" } else { "\\u" });
                    }
                    if ch.style.italic != cur.italic {
                        line.push_str(if ch.style.italic { "\\I" } else { "\\i" });
                    }
                    cur = ch.style;
                }
                if ch.c == '\\' {
                    line.push_str("\\\\");
                } else if ch.c != '\n' {
                    line.push(ch.c);
                }
            }
            if cur.bold {
                line.push_str("\\b");
            }
            if cur.underline {
                line.push_str("\\u");
            }
            if cur.italic {
                line.push_str("\\i");
            }
            out.push_str(&line);
            out.push('\n');
        }
        out
    }

    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for (i, p) in self.paras.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&p.text());
        }
        out
    }

    pub fn ensure_valid(&mut self) {
        if self.paras.is_empty() {
            self.paras.push(Para::default());
        }
        self.cursor.p = self.cursor.p.min(self.paras.len() - 1);
        let max = self.paras[self.cursor.p].chars.len();
        self.cursor.c = self.cursor.c.min(max);
        if let Some((a, b)) = self.block {
            if a.p >= self.paras.len() || b.p >= self.paras.len() {
                self.block = None;
            }
        }
    }

    // ----- undo -------------------------------------------------------

    fn snapshot(&mut self) {
        self.undo.push(Snap {
            paras: self.paras.clone(),
            cursor: self.cursor,
        });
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
            self.redo.push(Snap {
                paras: self.paras.clone(),
                cursor: self.cursor,
            });
            self.paras = s.paras;
            self.cursor = s.cursor;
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
            self.undo.push(Snap {
                paras: self.paras.clone(),
                cursor: self.cursor,
            });
            self.paras = s.paras;
            self.cursor = s.cursor;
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

    pub fn selected_text(&self) -> String {
        let Some((a, b)) = self.selection() else {
            return String::new();
        };
        let mut out = String::new();
        for p in a.p..=b.p.min(self.paras.len().saturating_sub(1)) {
            let para = &self.paras[p];
            let start = if p == a.p { a.c.min(para.chars.len()) } else { 0 };
            let end = if p == b.p {
                b.c.min(para.chars.len())
            } else {
                para.chars.len()
            };
            if p > a.p {
                out.push('\n');
            }
            if start < end {
                out.extend(para.chars[start..end].iter().map(|c| c.c));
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
        if a.p == b.p {
            let end = b.c.min(self.paras[a.p].chars.len());
            let start = a.c.min(end);
            self.paras[a.p].chars.drain(start..end);
        } else {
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
        }
        self.cursor = a;
        self.dirty = true;
        self.ensure_valid();
        true
    }

    pub fn select_all(&mut self) {
        let end = Pos {
            p: self.paras.len() - 1,
            c: self.paras[self.paras.len() - 1].chars.len(),
        };
        self.block = Some((Pos::default(), end));
        self.cursor = end;
    }

    // ----- editing ----------------------------------------------------

    pub fn insert_text(&mut self, text: &str, style: Style) {
        for c in text.chars() {
            match c {
                '\n' => self.split_paragraph(),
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

    /// Typeover mode: new characters replace the character under the cursor.
    pub fn overwrite_text(&mut self, text: &str, style: Style) {
        for c in text.chars() {
            match c {
                '\n' => self.split_paragraph(),
                '\t' => self.insert_tab(style),
                '\r' => {}
                _ => {
                    let p = self.cursor.p;
                    if self.cursor.c < self.paras[p].chars.len() {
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
        let p = self.cursor.p;
        let i = self.cursor.c.min(self.paras[p].chars.len());
        self.paras[p].chars.insert(i, Ch { c, style });
        self.cursor.c = i + 1;
        self.dirty = true;
    }

    fn insert_tab(&mut self, style: Style) {
        // Word-processor tab stops every five cells.
        let col = self.cursor.c;
        let mut n = 5 - (col % 5);
        if n == 0 {
            n = 5;
        }
        for _ in 0..n {
            self.insert_char(' ', style);
        }
    }

    pub fn split_paragraph(&mut self) {
        if self.block.is_some() {
            self.delete_block();
        }
        let p = self.cursor.p;
        let i = self.cursor.c.min(self.paras[p].chars.len());
        let rest = self.paras[p].chars.split_off(i);
        let indent = self.paras[p].indent;
        self.paras.insert(
            p + 1,
            Para {
                chars: rest,
                align: Align::Left,
                page_break: false,
                indent,
            },
        );
        self.cursor = Pos { p: p + 1, c: 0 };
        self.dirty = true;
    }

    pub fn insert_page_break(&mut self) {
        if self.block.is_some() {
            self.delete_block();
        }
        if self.cursor.c == 0 {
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
        let p = self.cursor.p;
        if self.cursor.c > 0 {
            let i = self.cursor.c - 1;
            if i < self.paras[p].chars.len() {
                self.paras[p].chars.remove(i);
                self.cursor.c = i;
            }
            self.dirty = true;
        } else if p > 0 {
            let prev_len = self.paras[p - 1].chars.len();
            let removed = self.paras.remove(p);
            if !removed.page_break {
                self.paras[p - 1].chars.extend(removed.chars);
            } else {
                self.paras[p - 1].chars.extend(removed.chars);
            }
            self.cursor = Pos {
                p: p - 1,
                c: prev_len,
            };
            self.dirty = true;
        }
        self.ensure_valid();
        self.last_edit = Instant::now();
        self.last_edit_pos = self.cursor;
    }

    pub fn delete_forward(&mut self) {
        if self.block.is_some() {
            self.delete_block();
            return;
        }
        let p = self.cursor.p;
        let len = self.paras[p].chars.len();
        if self.cursor.c < len {
            self.paras[p].chars.remove(self.cursor.c);
            self.dirty = true;
        } else if p + 1 < self.paras.len() {
            let next = self.paras.remove(p + 1);
            self.paras[p].chars.extend(next.chars);
            self.dirty = true;
        }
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
        let to = self.cursor;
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
        let to = self.cursor;
        self.delete_range(from, to);
        self.dirty = true;
    }

    // ----- cursor -----------------------------------------------------

    pub fn left(&mut self) {
        if self.cursor.c > 0 {
            self.cursor.c -= 1;
        } else if self.cursor.p > 0 {
            self.cursor.p -= 1;
            self.cursor.c = self.paras[self.cursor.p].chars.len();
        }
    }

    pub fn right(&mut self) {
        let len = self.paras[self.cursor.p].chars.len();
        if self.cursor.c < len {
            self.cursor.c += 1;
        } else if self.cursor.p + 1 < self.paras.len() {
            self.cursor.p += 1;
            self.cursor.c = 0;
        }
    }

    fn char_before(&self) -> Option<char> {
        if self.cursor.c > 0 {
            self.paras[self.cursor.p]
                .chars
                .get(self.cursor.c - 1)
                .map(|c| c.c)
        } else if self.cursor.p > 0 {
            let p = &self.paras[self.cursor.p - 1];
            Some(p.chars.last().map(|c| c.c).unwrap_or(' '))
        } else {
            None
        }
    }

    fn char_at(&self) -> Option<char> {
        let p = &self.paras[self.cursor.p];
        if self.cursor.c < p.chars.len() {
            p.chars.get(self.cursor.c).map(|c| c.c)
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
            if moved || (self.cursor.p == 0 && self.cursor.c == 0) {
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
            let at_end = self.cursor.p + 1 >= self.paras.len()
                && self.cursor.c >= self.paras[self.cursor.p].chars.len();
            if at_end {
                break;
            }
            self.right();
        }
    }

    // ----- formatting -------------------------------------------------

    pub fn set_style_on_block(&mut self, style: Style) {
        if let Some((a, b)) = self.selection() {
            for p in a.p..=b.p.min(self.paras.len().saturating_sub(1)) {
                let para = &mut self.paras[p];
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
                    ch.style = style;
                }
            }
            self.dirty = true;
        }
    }

    pub fn set_align(&mut self, align: Align) {
        if let Some((a, b)) = self.selection() {
            for p in a.p..=b.p.min(self.paras.len().saturating_sub(1)) {
                self.paras[p].align = align;
            }
        } else {
            self.paras[self.cursor.p].align = align;
        }
        self.dirty = true;
    }

    pub fn indent_paragraph(&mut self) {
        let p = self.cursor.p;
        self.paras[p].indent = (self.paras[p].indent + 5).min(40);
        self.dirty = true;
    }

    pub fn style_at_cursor(&self) -> Style {
        let p = &self.paras[self.cursor.p];
        if self.cursor.c > 0 {
            p.chars
                .get(self.cursor.c - 1)
                .map(|c| c.style)
                .unwrap_or_default()
        } else {
            p.chars.first().map(|c| c.style).unwrap_or_default()
        }
    }

    pub fn font_at_cursor(&self) -> usize {
        self.style_at_cursor().font.unwrap_or(self.base_font)
    }

    pub fn size_at_cursor(&self) -> u8 {
        self.style_at_cursor().size.unwrap_or(self.base_size)
    }

    pub fn set_font_on_block(&mut self, font: Option<usize>) {
        if let Some((a, b)) = self.selection() {
            for p in a.p..=b.p.min(self.paras.len().saturating_sub(1)) {
                let para = &mut self.paras[p];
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
                    ch.style.font = font;
                }
            }
            self.dirty = true;
        }
    }

    pub fn set_size_on_block(&mut self, size: Option<u8>) {
        if let Some((a, b)) = self.selection() {
            for p in a.p..=b.p.min(self.paras.len().saturating_sub(1)) {
                let para = &mut self.paras[p];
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
                    ch.style.size = size;
                }
            }
            self.dirty = true;
        }
    }

    pub fn set_font_from_cursor(&mut self, font: Option<usize>) {
        if self.cursor.p == 0 && self.cursor.c == 0 {
            if let Some(f) = font {
                self.base_font = f;
            }
        }
        let p = self.cursor.p;
        let c = self.cursor.c;
        if p < self.paras.len() {
            let start = c.min(self.paras[p].chars.len());
            for ch in &mut self.paras[p].chars[start..] {
                ch.style.font = font;
            }
            for next_p in (p + 1)..self.paras.len() {
                for ch in &mut self.paras[next_p].chars {
                    ch.style.font = font;
                }
            }
            self.dirty = true;
        }
    }

    pub fn set_size_from_cursor(&mut self, size: Option<u8>) {
        if self.cursor.p == 0 && self.cursor.c == 0 {
            if let Some(s) = size {
                self.base_size = s;
            }
        }
        let p = self.cursor.p;
        let c = self.cursor.c;
        if p < self.paras.len() {
            let start = c.min(self.paras[p].chars.len());
            for ch in &mut self.paras[p].chars[start..] {
                ch.style.size = size;
            }
            for next_p in (p + 1)..self.paras.len() {
                for ch in &mut self.paras[next_p].chars {
                    ch.style.size = size;
                }
            }
            self.dirty = true;
        }
    }

    /// Checks if a formatting code exists immediately to the left of the cursor,
    /// and if so, deletes it and returns true.
    pub fn delete_code_back(&mut self) -> bool {
        let p = self.cursor.p;
        let c = self.cursor.c;
        if p >= self.paras.len() {
            return false;
        }
        if c > 0 {
            let prev_style = self.paras[p].chars[c - 1].style;
            if c < self.paras[p].chars.len() {
                let cur_style = self.paras[p].chars[c].style;
                if cur_style.font != prev_style.font {
                    let target_font = cur_style.font;
                    for ch in &mut self.paras[p].chars[c..] {
                        if ch.style.font == target_font {
                            ch.style.font = prev_style.font;
                        } else {
                            break;
                        }
                    }
                    self.dirty = true;
                    return true;
                }
                if cur_style.size != prev_style.size {
                    let target_size = cur_style.size;
                    for ch in &mut self.paras[p].chars[c..] {
                        if ch.style.size == target_size {
                            ch.style.size = prev_style.size;
                        } else {
                            break;
                        }
                    }
                    self.dirty = true;
                    return true;
                }
                if cur_style.bold != prev_style.bold {
                    let target = cur_style.bold;
                    for ch in &mut self.paras[p].chars[c..] {
                        if ch.style.bold == target {
                            ch.style.bold = prev_style.bold;
                        } else {
                            break;
                        }
                    }
                    self.dirty = true;
                    return true;
                }
                if cur_style.underline != prev_style.underline {
                    let target = cur_style.underline;
                    for ch in &mut self.paras[p].chars[c..] {
                        if ch.style.underline == target {
                            ch.style.underline = prev_style.underline;
                        } else {
                            break;
                        }
                    }
                    self.dirty = true;
                    return true;
                }
                if cur_style.italic != prev_style.italic {
                    let target = cur_style.italic;
                    for ch in &mut self.paras[p].chars[c..] {
                        if ch.style.italic == target {
                            ch.style.italic = prev_style.italic;
                        } else {
                            break;
                        }
                    }
                    self.dirty = true;
                    return true;
                }
            }
        } else if p > 0 {
            let prev_p = p - 1;
            let prev_font = self.paras[prev_p].chars.last().and_then(|c| c.style.font);
            let cur_font = self.paras[p].chars.first().and_then(|c| c.style.font);
            if cur_font != prev_font {
                for ch in &mut self.paras[p].chars {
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
    pub fn delete_code_forward(&mut self) -> bool {
        let p = self.cursor.p;
        let c = self.cursor.c;
        if p >= self.paras.len() {
            return false;
        }
        if c == 0 && p == 0 {
            if self.base_font != crate::theme::DEFAULT_FONT {
                self.base_font = crate::theme::DEFAULT_FONT;
                self.dirty = true;
                return true;
            }
        }
        if c < self.paras[p].chars.len() {
            let cur_style = self.paras[p].chars[c].style;
            let next_style = if c + 1 < self.paras[p].chars.len() {
                self.paras[p].chars[c + 1].style
            } else {
                cur_style
            };
            if next_style.font != cur_style.font {
                let target_font = next_style.font;
                for ch in &mut self.paras[p].chars[(c + 1)..] {
                    if ch.style.font == target_font {
                        ch.style.font = cur_style.font;
                    } else {
                        break;
                    }
                }
                self.dirty = true;
                return true;
            }
            if next_style.size != cur_style.size {
                let target_size = next_style.size;
                for ch in &mut self.paras[p].chars[(c + 1)..] {
                    if ch.style.size == target_size {
                        ch.style.size = cur_style.size;
                    } else {
                        break;
                    }
                }
                self.dirty = true;
                return true;
            }
            if next_style.bold != cur_style.bold {
                let target = next_style.bold;
                for ch in &mut self.paras[p].chars[(c + 1)..] {
                    if ch.style.bold == target {
                        ch.style.bold = cur_style.bold;
                    } else {
                        break;
                    }
                }
                self.dirty = true;
                return true;
            }
            if next_style.underline != cur_style.underline {
                let target = next_style.underline;
                for ch in &mut self.paras[p].chars[(c + 1)..] {
                    if ch.style.underline == target {
                        ch.style.underline = cur_style.underline;
                    } else {
                        break;
                    }
                }
                self.dirty = true;
                return true;
            }
            if next_style.italic != cur_style.italic {
                let target = next_style.italic;
                for ch in &mut self.paras[p].chars[(c + 1)..] {
                    if ch.style.italic == target {
                        ch.style.italic = cur_style.italic;
                    } else {
                        break;
                    }
                }
                self.dirty = true;
                return true;
            }
        }
        false
    }

    // ----- stats ------------------------------------------------------

    pub fn word_count(&self) -> usize {
        self.paras
            .iter()
            .map(|p| p.text().split_whitespace().count())
            .sum()
    }

    pub fn char_count(&self) -> usize {
        self.paras.iter().map(|p| p.chars.len()).sum()
    }

    pub fn page_count(&self) -> usize {
        1 + self.paras.iter().filter(|p| p.page_break).count()
    }

    // ----- files ------------------------------------------------------

    pub fn save_to(&mut self, path: &PathBuf) -> std::io::Result<()> {
        let data = self.to_markup();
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
            .unwrap_or_else(|| "DOCUMENT.WPD".to_string());
        self.dirty = false;
        Ok(())
    }

    pub fn open(path: &PathBuf) -> std::io::Result<Self> {
        let bytes = std::fs::read(path)?;
        let text = String::from_utf8_lossy(&bytes).to_string();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        // Files written by this program carry a small header.  An older
        // WordPerfect-style document (or any .wpd) is read as markup; other
        // plain text keeps every backslash literal.
        let markup = text.starts_with("\\#WPD1")
            || matches!(ext.as_str(), "wpd" | "wp");
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_uppercase())
            .unwrap_or_else(|| "DOCUMENT.WPD".to_string());
        let mut d = if markup {
            Self::from_markup(&name, &text)
        } else {
            Self::from_plain(&name, &text)
        };
        d.path = Some(path.clone());
        d.name = name;
        d.dirty = false;
        Ok(d)
    }
}

pub const WELCOME_TEXT: &str = "\\C\\B\\UWELCOME TO DOCPERFECT\\b\\u\n\nA word processor for any computer you own.  This is a portable rebuild of the classic blue-screen terminal word processor: text wraps like a page as you type, formatting is one keystroke away, and your documents are ordinary files you can move anywhere.\n\n\\BEsc\\b then \\B=\\b opens the menu bar.   \\BF3\\b help   \\BF6\\b bold   \\BF8\\b underline   \\BF10\\b save   \\BF7\\b exit\n\nSave with F10 and open with Shift+F10.  Shift+F7 shows the printed page, Alt+F3 reveals the formatting codes, and Ctrl+F2 checks spelling.\n\n\\CType over this note and make it yours.\n";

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
        d.cursor = Pos { p: 0, c: 0 };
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
        d.block = Some((Pos { p: 0, c: 4 }, Pos { p: 0, c: 9 }));
        d.set_font_on_block(Some(helv_idx));
        assert_eq!(d.paras[0].chars[3].style.font, None);
        assert_eq!(d.paras[0].chars[4].style.font, Some(helv_idx));
        assert_eq!(d.paras[0].chars[8].style.font, Some(helv_idx));
        assert_eq!(d.paras[0].chars[9].style.font, None);

        // Position cursor at position 4 (where Helvetica code is) and backspace
        d.cursor = Pos { p: 0, c: 4 };
        assert!(d.delete_code_back() || d.delete_code_forward());
        // Font code deleted, reverts to preceding font (None)
        assert_eq!(d.paras[0].chars[4].style.font, None);
    }

    #[test]
    fn text_size_change_and_reveal_codes_deletion() {
        let mut d = Doc::from_plain("T", "Standard Big Small\n");
        assert_eq!(d.base_size, 12);
        d.block = Some((Pos { p: 0, c: 9 }, Pos { p: 0, c: 12 }));
        d.set_size_on_block(Some(18));
        assert_eq!(d.paras[0].chars[8].style.size, None);
        assert_eq!(d.paras[0].chars[9].style.size, Some(18));
        assert_eq!(d.paras[0].chars[11].style.size, Some(18));
        assert_eq!(d.paras[0].chars[12].style.size, None);

        // Delete size code
        d.cursor = Pos { p: 0, c: 9 };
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
}