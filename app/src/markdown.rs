//! Markdown detection and parsing into DocPerfect paragraphs and tables.

use crate::model::{Align, Ch, Para, Style, Table};

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn courier_font_idx() -> usize {
    crate::theme::urw_index("Courier").unwrap_or(0)
}

fn heading_size(level: u8, base_size: u8) -> Option<u8> {
    let factor = match level {
        1 => (1.85, 48.0),
        2 => (1.5, 42.0),
        3 => (1.25, 36.0),
        4 => (1.1, 32.0),
        _ => return None,
    };
    Some(((base_size as f32) * factor.0).round().clamp(10.0, factor.1) as u8)
}

/// Returns a fence marker `(char, length)` if `line` opens a fenced code block
/// (up to 3 leading spaces followed by 3+ backticks or tildes).
fn parse_fence_open(line: &str) -> Option<(char, usize)> {
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    if leading > 3 {
        return None;
    }
    let rest = &line[leading..];
    let first = rest.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = rest.chars().take_while(|&c| c == first).count();
    if count < 3 {
        return None;
    }
    // Backtick info strings cannot contain backticks.
    if first == '`' && rest[count..].contains('`') {
        return None;
    }
    Some((first, count))
}

fn is_fence_close(line: &str, ch: char, min_len: usize) -> bool {
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    if leading > 3 {
        return false;
    }
    let rest = &line[leading..];
    let count = rest.chars().take_while(|&c| c == ch).count();
    count >= min_len && rest[count..].trim().is_empty()
}

/// Parses an ATX heading line (`#`..`######` followed by a space).
/// Returns `(level, content)`.
fn parse_atx_heading(line: &str) -> Option<(u8, &str)> {
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    if leading > 3 {
        return None;
    }
    let rest = &line[leading..];
    let level = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let after = &rest[level..];
    if !after.starts_with(' ') && !after.starts_with('\t') {
        return None;
    }
    let mut content = after.trim();
    if content.is_empty() {
        return None;
    }
    // Strip optional closing ` #+` sequence preceded by whitespace.
    let trimmed_end = content.trim_end_matches('#');
    if trimmed_end.len() < content.len() && trimmed_end.ends_with([' ', '\t']) {
        content = trimmed_end.trim_end();
    }
    if content.is_empty() {
        return None;
    }
    Some((level as u8, content))
}

fn is_horizontal_rule(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(marker) = trimmed.chars().next() else {
        return false;
    };
    if marker != '-' && marker != '*' && marker != '_' {
        return false;
    }
    let mut count = 0usize;
    for c in trimmed.chars() {
        if c == marker {
            count += 1;
        } else if !c.is_whitespace() {
            return false;
        }
    }
    count >= 3
}

/// Splits a Markdown table row into cell strings, respecting escaped `\|`.
fn split_table_row(line: &str) -> Vec<String> {
    let mut s = line.trim();
    if let Some(stripped) = s.strip_prefix('|') {
        s = stripped;
    }
    if s.ends_with('|') && !s.ends_with("\\|") {
        s = &s[..s.len() - 1];
    }
    let mut cells = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' {
            cur.push('|');
            i += 2;
        } else if chars[i] == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
            i += 1;
        } else {
            cur.push(chars[i]);
            i += 1;
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

/// Checks whether `line` is a valid GFM table separator row (e.g. `|---|:---:|---:|`).
fn parse_table_separator(line: &str) -> Option<Vec<Align>> {
    let trimmed = line.trim();
    if !trimmed.contains('|') && !trimmed.contains("---") {
        return None;
    }
    let raw_cells = split_table_row(trimmed);
    if raw_cells.is_empty() {
        return None;
    }
    let mut aligns = Vec::with_capacity(raw_cells.len());
    for cell in raw_cells {
        if cell.is_empty() {
            return None;
        }
        let left_colon = cell.starts_with(':');
        let right_colon = cell.ends_with(':');
        let inner = &cell[usize::from(left_colon)..cell.len() - usize::from(right_colon)];
        if inner.len() < 3 || !inner.chars().all(|c| c == '-') {
            return None;
        }
        let align = match (left_colon, right_colon) {
            (true, true) => Align::Center,
            (false, true) => Align::Right,
            _ => Align::Left,
        };
        aligns.push(align);
    }
    Some(aligns)
}

/// Parses a blockquote line, returning `(depth, content)`.
fn parse_blockquote(line: &str) -> Option<(usize, &str)> {
    let mut rest = line.trim_start_matches([' ', '\t']);
    let mut depth = 0usize;
    loop {
        if let Some(after) = rest.strip_prefix('>') {
            depth += 1;
            rest = after.strip_prefix(' ').unwrap_or(after);
            rest = rest.trim_start_matches(' ');
        } else {
            break;
        }
    }
    if depth == 0 {
        None
    } else {
        Some((depth, rest))
    }
}

/// Parses a bullet list item (`- `, `* `, `+ `).
/// Returns `(leading_spaces, body)`.
fn parse_bullet_item(line: &str) -> Option<(usize, &str)> {
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    let rest = &line[leading..];
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' && marker != '+' {
        return None;
    }
    let after = chars.as_str();
    if !after.starts_with(' ') && !after.starts_with('\t') {
        return None;
    }
    let body = after.trim_start_matches([' ', '\t']);
    if body.is_empty() {
        return None;
    }
    Some((leading, body))
}

/// Parses an ordered list item (`1. `, `2) `).
/// Returns `(leading_spaces, marker_with_space, body)`.
fn parse_ordered_item(line: &str) -> Option<(usize, String, &str)> {
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    let rest = &line[leading..];
    let digit_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len == 0 || digit_len > 9 {
        return None;
    }
    let after_digits = &rest[digit_len..];
    let sep = after_digits.chars().next()?;
    if sep != '.' && sep != ')' {
        return None;
    }
    let after_sep = &after_digits[1..];
    if !after_sep.starts_with(' ') && !after_sep.starts_with('\t') {
        return None;
    }
    let body = after_sep.trim_start_matches([' ', '\t']);
    if body.is_empty() {
        return None;
    }
    let marker = format!("{}{} ", &rest[..digit_len], sep);
    Some((leading, marker, body))
}

fn is_valid_link_url(url: &str) -> bool {
    let u = url.trim();
    !u.is_empty()
        && (u.starts_with("http://")
            || u.starts_with("https://")
            || u.starts_with("mailto:")
            || u.starts_with('#')
            || u.starts_with('/'))
}

fn has_delimiter_pair(chars: &[char], delim: char, len: usize, word_boundary: bool) -> bool {
    let n = chars.len();
    if n < len * 2 + 1 {
        return false;
    }
    let mut i = 0;
    while i + len < n {
        if chars[i..i + len].iter().all(|&c| c == delim) {
            let run_before = i > 0 && chars[i - 1] == delim;
            let run_after = i + len < n && chars[i + len] == delim;
            if !run_before && !run_after {
                let outer_before_ok = !word_boundary || i == 0 || !chars[i - 1].is_alphanumeric();
                let inner_start = i + len;
                let inner_start_ok = inner_start < n && !chars[inner_start].is_whitespace();
                if outer_before_ok && inner_start_ok {
                    let mut j = inner_start + 1;
                    while j + len <= n {
                        if chars[j..j + len].iter().all(|&c| c == delim) {
                            let c_run_before = chars[j - 1] == delim;
                            let c_run_after = j + len < n && chars[j + len] == delim;
                            let inner_end_ok = !chars[j - 1].is_whitespace();
                            let outer_after_ok = !word_boundary
                                || j + len == n
                                || !chars[j + len].is_alphanumeric();
                            if !c_run_before && !c_run_after && inner_end_ok && outer_after_ok {
                                return true;
                            }
                        }
                        j += 1;
                    }
                }
            }
            while i < n && chars[i] == delim {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    false
}

fn has_inline_code(chars: &[char]) -> bool {
    let n = chars.len();
    let mut i = 0;
    while i < n {
        if chars[i] == '`' {
            let mut open_len = 0;
            while i + open_len < n && chars[i + open_len] == '`' {
                open_len += 1;
            }
            let start = i + open_len;
            let mut j = start;
            while j < n {
                if chars[j] == '`' {
                    let mut close_len = 0;
                    while j + close_len < n && chars[j + close_len] == '`' {
                        close_len += 1;
                    }
                    if close_len == open_len {
                        let inner = &chars[start..j];
                        if !inner.is_empty() && inner.iter().any(|c| !c.is_whitespace()) {
                            return true;
                        }
                        break;
                    }
                    j += close_len;
                    continue;
                }
                j += 1;
            }
            i = start;
            continue;
        }
        i += 1;
    }
    false
}

fn has_markdown_link(chars: &[char]) -> bool {
    let n = chars.len();
    let mut i = 0;
    while i < n {
        if chars[i] == '[' {
            if let Some(close_bracket) = chars[i + 1..].iter().position(|&c| c == ']') {
                let cb = i + 1 + close_bracket;
                if cb > i + 1 && cb + 1 < n && chars[cb + 1] == '(' {
                    if let Some(close_paren) = chars[cb + 2..].iter().position(|&c| c == ')') {
                        let cp = cb + 2 + close_paren;
                        let url: String = chars[cb + 2..cp].iter().collect();
                        if is_valid_link_url(&url) {
                            return true;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    false
}

/// Heuristic detector that returns `true` when clipboard text appears to be
/// Markdown rather than ordinary plain text or DocPerfect native markup.
pub fn looks_like_markdown(text: &str) -> bool {
    let normalized = normalize_newlines(text);
    let trimmed = normalized.trim();
    if trimmed.is_empty() || trimmed.starts_with("\\#WPD1") {
        return false;
    }

    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut score = 0i32;
    let mut bullet_count = 0i32;
    let mut ordered_nums: Vec<u32> = Vec::new();
    let mut has_strong_bold_star = false;
    let mut has_strong_bold_under = false;
    let mut has_italic_star = false;
    let mut has_italic_under = false;
    let mut has_code_span = false;
    let mut has_link = false;
    let mut has_table = false;
    let mut has_heading = false;
    let mut has_fence = false;
    let mut has_hr = false;
    let mut blockquote_score = 0i32;

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        // Fenced code block (must have a matching closing fence later).
        if let Some((fc, flen)) = parse_fence_open(line) {
            if let Some(rel_close) = lines[i + 1..].iter().position(|l| is_fence_close(l, fc, flen))
            {
                has_fence = true;
                i = i + 1 + rel_close + 1;
                continue;
            }
        }

        // GFM pipe table.
        if !has_table
            && line.contains('|')
            && i + 1 < lines.len()
            && parse_table_separator(lines[i + 1]).is_some()
        {
            has_table = true;
        }

        // ATX heading.
        if !has_heading && parse_atx_heading(line).is_some() {
            has_heading = true;
        }

        // Blockquote (single `>` followed by whitespace and non-`>` content).
        if let Some(stripped) = line.trim_start_matches([' ', '\t']).strip_prefix('>') {
            if stripped.starts_with(' ') || stripped.starts_with('\t') {
                let content = stripped.trim();
                if !content.is_empty() && !content.starts_with('>') {
                    let words = content.split_whitespace().count();
                    let q = if words >= 2 || content.chars().count() >= 20 {
                        2
                    } else {
                        1
                    };
                    if q > blockquote_score {
                        blockquote_score = q;
                    }
                }
            }
        } else if parse_bullet_item(line).is_some() {
            bullet_count += 1;
        } else if let Some((_, marker, _)) = parse_ordered_item(line) {
            if marker.ends_with(". ") {
                if let Ok(num) = marker[..marker.len() - 2].parse::<u32>() {
                    ordered_nums.push(num);
                }
            }
        } else if is_horizontal_rule(line) {
            has_hr = true;
        }

        // Inline signals.
        if !has_strong_bold_star
            || !has_strong_bold_under
            || !has_italic_star
            || !has_italic_under
            || !has_code_span
            || !has_link
        {
            let chars: Vec<char> = line.chars().collect();
            if !has_strong_bold_star && has_delimiter_pair(&chars, '*', 2, false) {
                has_strong_bold_star = true;
            }
            if !has_strong_bold_under && has_delimiter_pair(&chars, '_', 2, true) {
                has_strong_bold_under = true;
            }
            if !has_italic_star && has_delimiter_pair(&chars, '*', 1, false) {
                has_italic_star = true;
            }
            if !has_italic_under && has_delimiter_pair(&chars, '_', 1, true) {
                has_italic_under = true;
            }
            if !has_code_span && has_inline_code(&chars) {
                has_code_span = true;
            }
            if !has_link && has_markdown_link(&chars) {
                has_link = true;
            }
        }

        i += 1;
    }

    if has_heading {
        score += 3;
    }
    if has_fence {
        score += 3;
    }
    if has_table {
        score += 3;
    }
    if has_strong_bold_star {
        score += 3;
    }
    if has_strong_bold_under {
        score += 3;
    }
    if has_link {
        score += 3;
    }
    if has_italic_star {
        score += 2;
    }
    if has_italic_under {
        score += 2;
    }
    if has_code_span {
        score += 2;
    }
    score += blockquote_score;
    score += bullet_count.min(2);

    if ordered_nums.len() >= 2 {
        let has_seq = ordered_nums.windows(2).any(|w| w[1] == w[0] + 1);
        if has_seq {
            score += (ordered_nums.len() as i32).min(2);
        } else if ordered_nums.contains(&1) {
            score += 1;
        }
    } else if ordered_nums.first() == Some(&1) {
        score += 1;
    }

    if has_hr {
        score += 1;
    }

    score >= 2
}

fn push_str(out: &mut Vec<Ch>, s: &str, style: Style) {
    for c in s.chars() {
        out.push(Ch { c, style });
    }
}

fn is_escapable(c: char) -> bool {
    matches!(
        c,
        '*' | '_' | '`' | '\\' | '[' | ']' | '#' | '>' | '-' | '~' | '|'
    )
}

/// Finds the matching closing run for `delim` of length `len` starting at `start`.
/// For `len == 2`, if a run of 3 is encountered after an unmatched single delimiter
/// (e.g. `**bold *and italic***`), matches the last 2 characters of that run.
fn find_closing_delim(
    chars: &[char],
    start: usize,
    delim: char,
    len: usize,
    word_boundary: bool,
) -> Option<usize> {
    let n = chars.len();
    let mut single_seen = false;
    let mut fallback_triple: Option<usize> = None;
    let mut j = start + 1;
    while j + len <= n {
        if chars[j] == '\\' && j + 1 < n {
            j += 2;
            continue;
        }
        if chars[j] == delim {
            let mut run = 0;
            while j + run < n && chars[j + run] == delim {
                run += 1;
            }
            if run == len {
                let inner_end_ok = j > start && !chars[j - 1].is_whitespace();
                let outer_after_ok =
                    !word_boundary || j + len == n || !chars[j + len].is_alphanumeric();
                if inner_end_ok && outer_after_ok {
                    return Some(j);
                }
            } else if len == 2 && run == 3 {
                let close_pos = j + 1;
                let outer_after_ok = !word_boundary
                    || close_pos + len == n
                    || !chars[close_pos + len].is_alphanumeric();
                if outer_after_ok && j > start && !chars[j - 1].is_whitespace() {
                    if single_seen {
                        return Some(close_pos);
                    }
                    if fallback_triple.is_none() {
                        fallback_triple = Some(close_pos);
                    }
                }
            } else if len == 2 && run == 1 {
                single_seen = !single_seen;
            }
            j += run;
            continue;
        }
        j += 1;
    }
    fallback_triple
}

fn find_closing_tag_ci(chars: &[char], start: usize, tag: &str) -> Option<usize> {
    let tag_chars: Vec<char> = tag.chars().collect();
    let tlen = tag_chars.len();
    if chars.len() < start + tlen {
        return None;
    }
    let mut j = start;
    while j + tlen <= chars.len() {
        if (0..tlen).all(|k| chars[j + k].eq_ignore_ascii_case(&tag_chars[k])) {
            return Some(j);
        }
        j += 1;
    }
    None
}

fn parse_inline_chars(chars: &[char], base: Style, out: &mut Vec<Ch>) {
    let n = chars.len();
    let mut i = 0;
    while i < n {
        let c = chars[i];

        // Backslash escapes.
        if c == '\\' && i + 1 < n && is_escapable(chars[i + 1]) {
            out.push(Ch {
                c: chars[i + 1],
                style: base,
            });
            i += 2;
            continue;
        }

        // Inline code spans (1+ backticks matched by identical count).
        if c == '`' {
            let mut open_len = 0;
            while i + open_len < n && chars[i + open_len] == '`' {
                open_len += 1;
            }
            let start = i + open_len;
            let mut j = start;
            let mut matched = None;
            while j < n {
                if chars[j] == '`' {
                    let mut close_len = 0;
                    while j + close_len < n && chars[j + close_len] == '`' {
                        close_len += 1;
                    }
                    if close_len == open_len {
                        matched = Some(j);
                        break;
                    }
                    j += close_len;
                    continue;
                }
                j += 1;
            }
            if let Some(end) = matched {
                let mut inner = &chars[start..end];
                if inner.len() >= 2
                    && inner[0] == ' '
                    && inner[inner.len() - 1] == ' '
                    && inner.iter().any(|&ch| ch != ' ')
                {
                    inner = &inner[1..inner.len() - 1];
                }
                let code_style = Style {
                    font: Some(courier_font_idx()),
                    ..base
                };
                for &ch in inner {
                    out.push(Ch {
                        c: ch,
                        style: code_style,
                    });
                }
                i = end + open_len;
                continue;
            }
            for &ch in &chars[i..i + open_len] {
                out.push(Ch { c: ch, style: base });
            }
            i += open_len;
            continue;
        }

        // Bold+italic (*** or ___), bold (** or __), italic (* or _).
        if c == '*' || c == '_' {
            let word_boundary = c == '_';
            let outer_before_ok = !word_boundary || i == 0 || !chars[i - 1].is_alphanumeric();
            if outer_before_ok {
                let mut run = 0;
                while i + run < n && chars[i + run] == c {
                    run += 1;
                }
                let try_lens: &[usize] = match run {
                    3 => &[3, 2, 1],
                    2 => &[2, 1],
                    1 => &[1],
                    _ => &[],
                };
                let mut matched = false;
                for &dlen in try_lens {
                    let start = i + dlen;
                    if start < n && !chars[start].is_whitespace() {
                        if let Some(end) =
                            find_closing_delim(chars, start, c, dlen, word_boundary)
                        {
                            let inner_style = Style {
                                bold: base.bold || dlen == 2 || dlen == 3,
                                italic: base.italic || dlen == 1 || dlen == 3,
                                ..base
                            };
                            parse_inline_chars(&chars[start..end], inner_style, out);
                            i = end + dlen;
                            matched = true;
                            break;
                        }
                    }
                }
                if matched {
                    continue;
                }
                for &ch in &chars[i..i + run] {
                    out.push(Ch { c: ch, style: base });
                }
                i += run;
                continue;
            }
        }

        // Strikethrough ~~text~~.
        if c == '~' && i + 1 < n && chars[i + 1] == '~' {
            let start = i + 2;
            if start < n && !chars[start].is_whitespace() {
                if let Some(end) = find_closing_delim(chars, start, '~', 2, false) {
                    let strike_style = Style {
                        strikeout: true,
                        ..base
                    };
                    parse_inline_chars(&chars[start..end], strike_style, out);
                    i = end + 2;
                    continue;
                }
            }
        }

        // Inline <u>...</u> (case-insensitive).
        if c == '<'
            && i + 3 <= n
            && chars[i + 1].eq_ignore_ascii_case(&'u')
            && chars[i + 2] == '>'
        {
            if let Some(end) = find_closing_tag_ci(chars, i + 3, "</u>") {
                let u_style = Style {
                    underline: true,
                    ..base
                };
                parse_inline_chars(&chars[i + 3..end], u_style, out);
                i = end + 4;
                continue;
            }
        }

        // Image ![alt](url).
        if c == '!' && i + 1 < n && chars[i + 1] == '[' {
            if let Some(rel_cb) = chars[i + 2..].iter().position(|&ch| ch == ']') {
                let cb = i + 2 + rel_cb;
                if cb + 1 < n && chars[cb + 1] == '(' {
                    if let Some(rel_cp) = chars[cb + 2..].iter().position(|&ch| ch == ')') {
                        let cp = cb + 2 + rel_cp;
                        parse_inline_chars(&chars[i + 2..cb], base, out);
                        i = cp + 1;
                        continue;
                    }
                }
            }
        }

        // Link [label](url).
        if c == '[' {
            if let Some(rel_cb) = chars[i + 1..].iter().position(|&ch| ch == ']') {
                let cb = i + 1 + rel_cb;
                if cb > i + 1 && cb + 1 < n && chars[cb + 1] == '(' {
                    if let Some(rel_cp) = chars[cb + 2..].iter().position(|&ch| ch == ')') {
                        let cp = cb + 2 + rel_cp;
                        let link_style = Style {
                            underline: true,
                            ..base
                        };
                        parse_inline_chars(&chars[i + 1..cb], link_style, out);
                        i = cp + 1;
                        continue;
                    }
                }
            }
        }

        out.push(Ch { c, style: base });
        i += 1;
    }
}

fn parse_inline(text: &str, base: Style) -> Vec<Ch> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::with_capacity(chars.len());
    parse_inline_chars(&chars, base, &mut out);
    out
}

/// Parses Markdown text into DocPerfect paragraphs (and native tables).
/// Single newlines are preserved as separate paragraphs so metadata lines
/// (such as recipe attributions and servings) keep their line breaks.
pub fn parse_markdown(text: &str, base_style: Style, base_size: u8) -> Vec<Para> {
    let normalized = normalize_newlines(text);
    // Strip a single trailing newline so clipboard copies ending in `\n` do
    // not add an unintended blank paragraph; keep explicit extra blank lines.
    let trimmed = normalized.strip_suffix('\n').unwrap_or(&normalized);
    if trimmed.is_empty() {
        return Vec::new();
    }

    let lines: Vec<&str> = trimmed.split('\n').collect();
    let courier = courier_font_idx();
    let mut paras = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        // Blank line.
        if line.trim().is_empty() {
            paras.push(Para::default());
            i += 1;
            continue;
        }

        // Fenced code block.
        if let Some((fc, flen)) = parse_fence_open(line) {
            let code_style = Style {
                font: Some(courier),
                bold: false,
                italic: false,
                underline: false,
                ..base_style
            };
            i += 1;
            while i < lines.len() {
                if is_fence_close(lines[i], fc, flen) {
                    i += 1;
                    break;
                }
                let mut chars = Vec::new();
                push_str(&mut chars, lines[i], code_style);
                paras.push(Para {
                    chars,
                    indent: 4,
                    ..Default::default()
                });
                i += 1;
            }
            continue;
        }

        // GFM pipe table.
        if line.contains('|') && i + 1 < lines.len() {
            if let Some(sep_aligns) = parse_table_separator(lines[i + 1]) {
                let header_cells = split_table_row(line);
                let cols = header_cells.len().max(sep_aligns.len()).clamp(1, 10);
                let mut rows: Vec<Vec<String>> = vec![header_cells];
                let mut j = i + 2;
                while j < lines.len() && rows.len() < 50 {
                    let row_line = lines[j];
                    if row_line.trim().is_empty()
                        || !row_line.contains('|')
                        || parse_atx_heading(row_line).is_some()
                        || parse_fence_open(row_line).is_some()
                    {
                        break;
                    }
                    rows.push(split_table_row(row_line));
                    j += 1;
                }
                let mut table = Table::new(cols, rows.len(), true, true);
                let header_style = Style {
                    bold: true,
                    ..base_style
                };
                for (ri, row_cells) in rows.iter().enumerate() {
                    let row_style = if ri == 0 { header_style } else { base_style };
                    for ci in 0..cols {
                        let align = sep_aligns.get(ci).copied().unwrap_or(Align::Left);
                        let cell_text = row_cells.get(ci).map(|s| s.as_str()).unwrap_or("");
                        table.rows[ri][ci].align = align;
                        table.rows[ri][ci].chars = parse_inline(cell_text, row_style);
                    }
                }
                paras.push(Para {
                    table: Some(table),
                    ..Default::default()
                });
                i = j;
                continue;
            }
        }

        // ATX heading.
        if let Some((level, content)) = parse_atx_heading(line) {
            let style = Style {
                bold: true,
                italic: if level >= 6 { true } else { base_style.italic },
                size: heading_size(level, base_size).or(base_style.size),
                ..base_style
            };
            paras.push(Para {
                chars: parse_inline(content, style),
                ..Default::default()
            });
            i += 1;
            continue;
        }

        // Horizontal rule.
        if is_horizontal_rule(line) {
            let mut chars = Vec::new();
            push_str(
                &mut chars,
                "────────────────────────────────────────",
                base_style,
            );
            paras.push(Para {
                chars,
                ..Default::default()
            });
            i += 1;
            continue;
        }

        // Blockquote (italic-indented).
        if let Some((depth, rest)) = parse_blockquote(line) {
            let indent = (depth * 4).min(24) as u16;
            let quote_style = Style {
                italic: true,
                ..base_style
            };
            paras.push(Para {
                chars: parse_inline(rest, quote_style),
                indent,
                ..Default::default()
            });
            i += 1;
            continue;
        }

        // Bullet list item (including task lists).
        if let Some((leading, body)) = parse_bullet_item(line) {
            let depth = (leading / 2).min(6);
            let indent = (2 + depth * 4) as u16;
            let mut chars = Vec::new();
            let (prefix, rest) = if let Some(r) = body.strip_prefix("[ ] ") {
                ("[ ] ", r)
            } else if let Some(r) = body
                .strip_prefix("[x] ")
                .or_else(|| body.strip_prefix("[X] "))
            {
                ("[x] ", r)
            } else {
                ("• ", body)
            };
            let hanging = prefix.chars().count() as u16;
            push_str(&mut chars, prefix, base_style);
            parse_inline_chars(&rest.chars().collect::<Vec<char>>(), base_style, &mut chars);
            paras.push(Para {
                chars,
                indent,
                hanging,
                ..Default::default()
            });
            i += 1;
            continue;
        }

        // Ordered list item.
        if let Some((leading, marker, body)) = parse_ordered_item(line) {
            let depth = (leading / 2).min(6);
            let indent = (2 + depth * 4) as u16;
            let hanging = marker.chars().count() as u16;
            let space_after = if lines
                .get(i + 1)
                .is_some_and(|l| parse_ordered_item(l).is_some())
            {
                2
            } else {
                0
            };
            let mut chars = Vec::new();
            let num_part = marker.trim_end_matches(' ');
            let bold_marker = Style {
                bold: true,
                ..base_style
            };
            push_str(&mut chars, num_part, bold_marker);
            push_str(&mut chars, " ", base_style);
            parse_inline_chars(&body.chars().collect::<Vec<char>>(), base_style, &mut chars);
            paras.push(Para {
                chars,
                indent,
                hanging,
                space_after,
                ..Default::default()
            });
            i += 1;
            continue;
        }

        // Regular paragraph line (single newlines preserved).
        paras.push(Para {
            chars: parse_inline(line, base_style),
            ..Default::default()
        });
        i += 1;
    }

    paras
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Doc, Pos};

    const RECIPE: &str = "\
## Chicken Teriyaki Rice Bowls
_The Milk Street Cookbook by Kimball, Christopher · American_
**Servings:** 4 servings · **Cook:** 40 minutes · **Type:** Main

> An adaptation of a Japanese teriyaki technique where chicken thighs are briefly marinated in sake and soy, coated in cornstarch, pan-seared, then glazed with a soy-mirin-ginger sauce. Served over hot rice with a fresh cabbage slaw.

### Ingredients
- 4 tablespoons sake, divided
- 4 tablespoons plus 1 teaspoon soy sauce, divided
- 1½ pounds boneless, skinless chicken thighs, trimmed and cut into 1-inch pieces
- ¼ cup mirin
- 2 teaspoons white sugar
- 1 tablespoon finely grated fresh ginger
- 1½ cups finely shredded green cabbage
- 3 medium scallions, thinly sliced on the diagonal
- 2 teaspoons unseasoned rice vinegar
- ¼ teaspoon toasted sesame oil
- 2 tablespoons cornstarch
- 4 teaspoons grapeseed or other neutral oil, divided
- 3 cups cooked Japanese-style short-grain rice, hot

### Instructions
1. In a medium bowl, whisk together 3 tablespoons of sake and 1 teaspoon of soy sauce. Add the chicken and toss. Let stand at room temperature for 20 minutes or cover and refrigerate for up to 2 hours. Meanwhile, in a small saucepan over medium, combine the remaining 1 tablespoon sake, 3 tablespoons of the remaining soy sauce, the mirin and sugar. Cook, stirring, until the sugar is dissolved, about 1 minute. Off heat, stir in the ginger; set aside.
2. In a medium bowl, toss the cabbage and scallions with the remaining 1 tablespoon soy sauce, the rice vinegar and sesame oil. Set aside. Drain the chicken in a fine-mesh strainer. Wipe out the bowl, then return the chicken to it. Sprinkle with the cornstarch and toss to coat.
3. In a 12-inch nonstick skillet over medium-high, heat 2 teaspoons of grapeseed oil until barely smoking. Add half the chicken in an even layer and cook without stirring until well browned on the bottom and the edges turn opaque, 3 to 4 minutes. Flip and cook without stirring until well browned on the second side, about another 3 minutes. Transfer to a clean bowl and repeat with the remaining 2 teaspoons oil and remaining chicken.
4. Wipe out the skillet, then return the chicken to the pan. Pour in the soy sauce–ginger mixture and stir to coat. Cook over medium-high, stirring, until the liquid is syrupy and the chicken is glazed, about 2 minutes. Remove from the heat. Divide the rice among 4 bowls. Top with the cabbage mixture and chicken.";

    #[test]
    fn detector_positives() {
        assert!(looks_like_markdown(RECIPE));
        assert!(looks_like_markdown("# Title"));
        assert!(looks_like_markdown("This is **bold** text"));
        assert!(looks_like_markdown("Some _italic_ text"));
        assert!(looks_like_markdown("```rust\nlet x = 1;\n```"));
        assert!(looks_like_markdown("| A | B |\n|---|---|\n| 1 | 2 |"));
        assert!(looks_like_markdown("See [DocPerfect](https://example.com)"));
        assert!(looks_like_markdown("> A thoughtful quoted sentence here."));
        assert!(looks_like_markdown("- apples\n- oranges"));
        assert!(looks_like_markdown("1. first step\n2. second step"));
    }

    #[test]
    fn detector_negatives() {
        assert!(!looks_like_markdown(""));
        assert!(!looks_like_markdown("Just a plain sentence with no formatting."));
        assert!(!looks_like_markdown("snake_case_name and foo_bar_baz"));
        assert!(!looks_like_markdown("2 * 3 * 4 = 24"));
        assert!(!looks_like_markdown("#include <stdio.h>"));
        assert!(!looks_like_markdown("-5 degrees outside today"));
        assert!(!looks_like_markdown("C:\\Users\\name\\file.txt"));
        assert!(!looks_like_markdown("\\#WPD1\n\\BHello\\b\n"));
        assert!(!looks_like_markdown("- single item only"));
    }

    #[test]
    fn parses_recipe_sample_faithfully() {
        let paras = parse_markdown(RECIPE, Style::default(), 12);
        // 0: H2 title
        // 1: italic attribution
        // 2: servings metadata
        // 3: blank
        // 4: blockquote
        // 5: blank
        // 6: H3 Ingredients
        // 7..20: 13 bullet items
        // 20: blank
        // 21: H3 Instructions
        // 22..26: 4 ordered items
        assert_eq!(paras.len(), 26);

        assert_eq!(paras[0].text(), "Chicken Teriyaki Rice Bowls");
        assert!(paras[0].chars.iter().all(|c| c.style.bold));
        assert!(paras[0].chars.iter().all(|c| c.style.size == Some(18)));

        assert_eq!(
            paras[1].text(),
            "The Milk Street Cookbook by Kimball, Christopher · American"
        );
        assert!(paras[1].chars.iter().all(|c| c.style.italic && !c.style.bold));

        assert_eq!(
            paras[2].text(),
            "Servings: 4 servings · Cook: 40 minutes · Type: Main"
        );
        assert!(paras[2].chars[0].style.bold); // 'S'
        assert!(paras[2].chars[8].style.bold); // ':'
        assert!(!paras[2].chars[10].style.bold); // '4'
        let cook_pos = paras[2].text().find("Cook:").unwrap();
        assert!(paras[2].chars[cook_pos].style.bold);

        assert_eq!(paras[3].text(), "");

        // Blockquote is italic-indented.
        assert_eq!(paras[4].indent, 4);
        assert!(paras[4].chars.iter().all(|c| c.style.italic));
        assert!(paras[4].text().starts_with("An adaptation of a Japanese"));

        // H3 Ingredients.
        assert_eq!(paras[6].text(), "Ingredients");
        assert!(paras[6].chars.iter().all(|c| c.style.bold && c.style.size == Some(15)));

        // 13 bullet items.
        for p in &paras[7..20] {
            assert_eq!(p.indent, 2);
            assert_eq!(p.hanging, 2);
            assert_eq!(p.space_after, 0);
            assert!(p.text().starts_with("• "));
        }
        assert!(paras[9].text().contains('½'));
        assert!(paras[10].text().contains('¼'));

        // H3 Instructions.
        assert_eq!(paras[21].text(), "Instructions");
        assert!(paras[21].chars.iter().all(|c| c.style.bold && c.style.size == Some(15)));

        // 4 numbered items: bold marker, hanging indent, half-line gap between steps.
        for (idx, p) in paras[22..26].iter().enumerate() {
            assert_eq!(p.indent, 2);
            assert_eq!(p.hanging, 3);
            assert_eq!(p.space_after, if idx < 3 { 2 } else { 0 });
            assert!(p.text().starts_with(&format!("{}. ", idx + 1)));
            assert!(p.chars[0].style.bold);
            assert!(p.chars[1].style.bold);
            assert!(!p.chars[2].style.bold);
        }
        assert!(paras[25].text().contains('–'));
    }

    #[test]
    fn inline_edge_cases() {
        let courier = courier_font_idx();
        let ch = parse_inline("***bold italic***", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "bold italic");
        assert!(ch.iter().all(|c| c.style.bold && c.style.italic));

        let ch = parse_inline("**bold *and italic***", Style::default());
        let s: String = ch.iter().map(|c| c.c).collect();
        assert_eq!(s, "bold and italic");
        assert!(ch[0].style.bold && !ch[0].style.italic);
        assert!(ch[5].style.bold && ch[5].style.italic);

        let ch = parse_inline("`code **literal**`", Style::default());
        assert_eq!(
            ch.iter().map(|c| c.c).collect::<String>(),
            "code **literal**"
        );
        assert!(ch.iter().all(|c| c.style.font == Some(courier)));

        let ch = parse_inline("foo_bar_baz", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "foo_bar_baz");
        assert!(ch.iter().all(|c| !c.style.italic));

        let ch = parse_inline(r"\*not italic\*", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "*not italic*");
        assert!(ch.iter().all(|c| !c.style.italic));

        let ch = parse_inline("[link](https://example.com)", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "link");
        assert!(ch.iter().all(|c| c.style.underline));

        let ch = parse_inline("<u>underlined</u>", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "underlined");
        assert!(ch.iter().all(|c| c.style.underline));

        let ch = parse_inline("~~strike~~", Style::default());
        assert_eq!(ch.iter().map(|c| c.c).collect::<String>(), "strike");
        assert!(ch.iter().all(|c| c.style.strikeout));
    }

    #[test]
    fn code_blocks_lists_hr_and_tables() {
        let md = "\
```rust
fn main() { **ok** }
```
- [ ] todo
  - [x] nested done
---
| Name | Align | Qty |
|---|:---:|---:|
| Rice | mid | 3 |
| Soy | top | 4 |";
        let paras = parse_markdown(md, Style::default(), 12);
        let courier = courier_font_idx();
        assert_eq!(paras[0].indent, 4);
        assert_eq!(paras[0].text(), "fn main() { **ok** }");
        assert!(paras[0].chars.iter().all(|c| c.style.font == Some(courier)));

        assert_eq!(paras[1].indent, 2);
        assert_eq!(paras[1].hanging, 4);
        assert_eq!(paras[1].text(), "[ ] todo");
        assert_eq!(paras[2].indent, 6);
        assert_eq!(paras[2].hanging, 4);
        assert_eq!(paras[2].text(), "[x] nested done");

        assert!(paras[3].text().contains('─'));

        let table = paras[4].table.as_ref().expect("expected table");
        assert_eq!(table.cols, 3);
        assert_eq!(table.rows.len(), 3);
        assert!(table.borders);
        assert!(table.header_rule);
        assert_eq!(table.rows[0][0].align, Align::Left);
        assert_eq!(table.rows[0][1].align, Align::Center);
        assert_eq!(table.rows[0][2].align, Align::Right);
        assert!(table.rows[0][0].chars.iter().all(|c| c.style.bold));
        assert_eq!(table.rows[1][0].text(), "Rice");
        assert_eq!(table.rows[2][2].text(), "4");
    }

    #[test]
    fn insert_paras_undo_and_roundtrip() {
        // Empty doc + single-step undo.
        let mut doc = Doc::new("RECIPE.WPD");
        doc.begin_action();
        doc.insert_paras(parse_markdown(RECIPE, Style::default(), doc.base_size));
        assert_eq!(doc.paras.len(), 26);
        let markup = doc.to_markup();
        let reopened = Doc::from_markup("RECIPE.WPD", &markup);
        assert_eq!(reopened.paras.len(), 26);
        assert_eq!(reopened.paras[0].text(), "Chicken Teriyaki Rice Bowls");
        assert!(reopened.paras[0].chars[0].style.bold);
        assert_eq!(reopened.paras[0].chars[0].style.size, Some(18));
        assert_eq!(reopened.paras[4].indent, 4);
        assert!(reopened.paras[4].chars[0].style.italic);
        // Ensure indented lines starting with digits (ordered list items) round-trip cleanly.
        assert_eq!(reopened.paras[22].indent, 2);
        assert_eq!(reopened.paras[22].hanging, 3);
        assert_eq!(reopened.paras[22].space_after, 2);
        assert!(reopened.paras[22].chars[0].style.bold);
        assert!(reopened.paras[22].chars[1].style.bold);
        assert!(!reopened.paras[22].chars[2].style.bold);
        assert!(reopened.paras[22].text().starts_with("1. In a medium bowl"));
        assert_eq!(reopened.paras[25].indent, 2);
        assert_eq!(reopened.paras[25].hanging, 3);
        assert_eq!(reopened.paras[25].space_after, 0);
        assert!(reopened.paras[25].text().starts_with("4. Wipe out the skillet"));
        doc.undo();
        assert_eq!(doc.paras.len(), 1);
        assert_eq!(doc.paras[0].text(), "");

        // Mid-paragraph inline paste.
        let mut doc = Doc::from_plain("T.WPD", "Hello world");
        doc.cursor = Pos::new(0, 6);
        doc.insert_paras(parse_markdown("**big** ", Style::default(), 12));
        assert_eq!(doc.paras.len(), 1);
        assert_eq!(doc.paras[0].text(), "Hello big world");
        assert!(doc.paras[0].chars[6].style.bold);
        assert_eq!(doc.cursor, Pos::new(0, 10));

        // Mid-paragraph multi-para paste.
        let mut doc = Doc::from_plain("T.WPD", "AB");
        doc.cursor = Pos::new(0, 1);
        doc.insert_paras(parse_markdown("1\n2", Style::default(), 12));
        assert_eq!(doc.paras.len(), 2);
        assert_eq!(doc.paras[0].text(), "A1");
        assert_eq!(doc.paras[1].text(), "2B");
        assert_eq!(doc.cursor, Pos::new(1, 1));

        // Inside a table cell.
        let mut doc = Doc::new("T.WPD");
        doc.insert_table(2, 2, true, true);
        doc.insert_paras(parse_markdown("**Header**\nLine 2", Style::default(), 12));
        assert_eq!(
            doc.paras[0].table.as_ref().unwrap().rows[0][0].text(),
            "Header\nLine 2"
        );
    }

    #[test]
    fn preview_heading_height_and_pdf_export() {
        let mut doc = Doc::new("RECIPE.WPD");
        doc.insert_paras(parse_markdown(RECIPE, Style::default(), doc.base_size));
        let prev = crate::preview::build_for_test(&doc);
        let first_two: Vec<(f32, f32)> = prev.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                crate::preview::PageItem::Text { y, line } => Some((*y, line.max_size)),
                _ => None,
            })
            .take(2)
            .collect();
        assert_eq!(first_two.len(), 2);
        assert_eq!(first_two[0].1, 18.0);
        let expected_step = crate::preview::line_height_for(18.0, doc.spacing);
        let actual_step = first_two[1].0 - first_two[0].0;
        assert!((actual_step - expected_step).abs() < 0.01);
        assert!(actual_step > crate::preview::line_height_for(12.0, doc.spacing));

        // Verify Step 1 wraps with a hanging indent and half-line gap before Step 2.
        assert!(!prev.pages.is_empty());
        let step1_lines: Vec<(f32, f32)> = prev.pages[0]
            .items
            .iter()
            .filter_map(|it| match it {
                crate::preview::PageItem::Text { y, line } if line.para == 22 => {
                    Some((*y, line.indent))
                }
                _ => None,
            })
            .collect();
        let step2_first: (f32, f32) = prev.pages[0]
            .items
            .iter()
            .find_map(|it| match it {
                crate::preview::PageItem::Text { y, line } if line.para == 23 => {
                    Some((*y, line.indent))
                }
                _ => None,
            })
            .expect("step 2 line");
        assert!(step1_lines.len() >= 2);
        assert!(step1_lines[1].1 > step1_lines[0].1);
        assert!((step2_first.1 - step1_lines[0].1).abs() < 0.01);
        let base_line_h = crate::preview::line_height_for(12.0, doc.spacing);
        let step_gap = step2_first.0 - step1_lines.last().unwrap().0;
        assert!((step_gap - base_line_h * 1.5).abs() < 0.01);

        let pdf_bytes = crate::pdf::export_pdf(&prev).expect("pdf export");
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(pdf_bytes.len() > 1000);
    }
}
