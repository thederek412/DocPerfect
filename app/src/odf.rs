//! OpenDocument Text (`.odt`) reader and writer.
//!
//! Uses a minimal pure-Rust ZIP container (`flate2` + `crc32fast`) and
//! `quick-xml` so DocPerfect stays a single portable executable with zero
//! native C dependencies.

use crate::model::{
    self, Align, Ch, Doc, DocStyle, Footnote, FootnoteOptions, FootnoteRule, HeaderFooter,
    HeaderFooterPages, Margins, PageNumPos, PageNumStyle, PageNumbering, PaperSize, Para, Style,
    TabKind, TabLeader, TabStop, Table, TableCell,
};
use crate::theme;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};

const ODT_MIMETYPE: &[u8] = b"application/vnd.oasis.opendocument.text";

pub struct OdtImport {
    pub doc: Doc,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------
// Minimal pure-Rust ZIP container (OASIS ODF 1.2/1.3 compliant)
// ---------------------------------------------------------------------------

fn write_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn read_u16(bytes: &[u8], off: usize) -> Option<u16> {
    let s = bytes.get(off..off + 2)?;
    Some(u16::from_le_bytes([s[0], s[1]]))
}

fn read_u32(bytes: &[u8], off: usize) -> Option<u32> {
    let s = bytes.get(off..off + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// Write a ZIP archive. Each tuple is `(name, data, compress)`.
/// ODF requires `mimetype` as entry 0 with `compress = false` and zero extra bytes.
fn write_zip(entries: &[(&str, &[u8], bool)]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut cd = Vec::new();

    for &(name, data, compress) in entries {
        let name_b = name.as_bytes();
        let crc = crc32fast::hash(data);
        let uncomp_len = data.len() as u32;
        let (method, payload): (u16, Vec<u8>) = if compress {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data)
                .map_err(|e| format!("ZIP compress error ({name}): {e}"))?;
            let compressed = enc
                .finish()
                .map_err(|e| format!("ZIP finish error ({name}): {e}"))?;
            (8, compressed)
        } else {
            (0, data.to_vec())
        };
        let comp_len = payload.len() as u32;
        let local_offset = out.len() as u32;
        let flags: u16 = 0x0800; // UTF-8

        // Local file header
        write_u32(&mut out, 0x0403_4b50);
        write_u16(&mut out, 20);
        write_u16(&mut out, flags);
        write_u16(&mut out, method);
        write_u16(&mut out, 0); // mod time
        write_u16(&mut out, 0); // mod date
        write_u32(&mut out, crc);
        write_u32(&mut out, comp_len);
        write_u32(&mut out, uncomp_len);
        write_u16(&mut out, name_b.len() as u16);
        write_u16(&mut out, 0); // extra length (must be 0 for ODF mimetype)
        out.extend_from_slice(name_b);
        out.extend_from_slice(&payload);

        // Central directory header
        write_u32(&mut cd, 0x0201_4b50);
        write_u16(&mut cd, 20); // version made by
        write_u16(&mut cd, 20); // version needed
        write_u16(&mut cd, flags);
        write_u16(&mut cd, method);
        write_u16(&mut cd, 0); // mod time
        write_u16(&mut cd, 0); // mod date
        write_u32(&mut cd, crc);
        write_u32(&mut cd, comp_len);
        write_u32(&mut cd, uncomp_len);
        write_u16(&mut cd, name_b.len() as u16);
        write_u16(&mut cd, 0); // extra len
        write_u16(&mut cd, 0); // comment len
        write_u16(&mut cd, 0); // disk start
        write_u16(&mut cd, 0); // internal attrs
        write_u32(&mut cd, 0); // external attrs
        write_u32(&mut cd, local_offset);
        cd.extend_from_slice(name_b);
    }

    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);

    // End of central directory record
    write_u32(&mut out, 0x0605_4b50);
    write_u16(&mut out, 0);
    write_u16(&mut out, 0);
    write_u16(&mut out, entries.len() as u16);
    write_u16(&mut out, entries.len() as u16);
    write_u32(&mut out, cd_size);
    write_u32(&mut out, cd_offset);
    write_u16(&mut out, 0); // comment len
    Ok(out)
}

fn read_zip(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    if bytes.len() < 22 {
        return Err("Not a valid ODT/ZIP file (too short)".to_string());
    }
    let min_eocd = bytes.len().saturating_sub(22 + 65_535);
    let mut eocd = None;
    let mut pos = bytes.len() - 22;
    loop {
        if read_u32(bytes, pos) == Some(0x0605_4b50) {
            eocd = Some(pos);
            break;
        }
        if pos == min_eocd {
            break;
        }
        pos -= 1;
    }
    let eocd = eocd.ok_or_else(|| "Not a valid ODT/ZIP file (missing directory)".to_string())?;
    let total_entries = read_u16(bytes, eocd + 10).ok_or("Corrupt ZIP header")? as usize;
    let cd_offset = read_u32(bytes, eocd + 16).ok_or("Corrupt ZIP directory offset")? as usize;

    let mut out = HashMap::new();
    let mut cur = cd_offset;
    for _ in 0..total_entries {
        if read_u32(bytes, cur) != Some(0x0201_4b50) {
            return Err("Corrupt ZIP central directory entry".to_string());
        }
        let method = read_u16(bytes, cur + 10).ok_or("Corrupt ZIP entry")?;
        let crc_expected = read_u32(bytes, cur + 16).ok_or("Corrupt ZIP entry")?;
        let comp_size = read_u32(bytes, cur + 20).ok_or("Corrupt ZIP entry")? as usize;
        let name_len = read_u16(bytes, cur + 28).ok_or("Corrupt ZIP entry")? as usize;
        let extra_len = read_u16(bytes, cur + 30).ok_or("Corrupt ZIP entry")? as usize;
        let comment_len = read_u16(bytes, cur + 32).ok_or("Corrupt ZIP entry")? as usize;
        let local_off = read_u32(bytes, cur + 42).ok_or("Corrupt ZIP entry")? as usize;

        let name_slice = bytes
            .get(cur + 46..cur + 46 + name_len)
            .ok_or("Corrupt ZIP filename")?;
        let name = String::from_utf8_lossy(name_slice).into_owned();
        cur = cur
            .checked_add(46 + name_len + extra_len + comment_len)
            .ok_or("Corrupt ZIP offset")?;

        if name.ends_with('/') {
            continue;
        }
        if read_u32(bytes, local_off) != Some(0x0403_4b50) {
            return Err(format!("Corrupt ZIP local header for {name}"));
        }
        let l_name_len = read_u16(bytes, local_off + 26).ok_or("Corrupt local header")? as usize;
        let l_extra_len = read_u16(bytes, local_off + 28).ok_or("Corrupt local header")? as usize;
        let data_start = local_off
            .checked_add(30 + l_name_len + l_extra_len)
            .ok_or("Corrupt ZIP data offset")?;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or("Corrupt ZIP data length")?;
        let raw = bytes
            .get(data_start..data_end)
            .ok_or_else(|| format!("Truncated ZIP entry: {name}"))?;

        let decoded = match method {
            0 => raw.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(raw);
                let mut buf = Vec::new();
                dec.read_to_end(&mut buf)
                    .map_err(|e| format!("ZIP decompress error ({name}): {e}"))?;
                buf
            }
            other => return Err(format!("Unsupported ZIP compression method {other} for {name}")),
        };
        let actual_crc = crc32fast::hash(&decoded);
        if actual_crc != crc_expected {
            return Err(format!("CRC mismatch in ODT entry {name}"));
        }
        out.insert(name, decoded);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// XML & ODF helpers
// ---------------------------------------------------------------------------

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\0'..='\x08' | '\x0B'..='\x0C' | '\x0E'..='\x1F' => {}
            _ => out.push(c),
        }
    }
    out
}

fn resolve_xml_ref(r: &str) -> Option<String> {
    match r {
        "amp" => Some("&".to_string()),
        "lt" => Some("<".to_string()),
        "gt" => Some(">".to_string()),
        "quot" => Some("\"".to_string()),
        "apos" => Some("'".to_string()),
        _ if r.starts_with("#x") || r.starts_with("#X") => {
            u32::from_str_radix(&r[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(|c| c.to_string())
        }
        _ if r.starts_with('#') => r[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(|c| c.to_string()),
        _ => None,
    }
}

fn encode_style_id(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    if name
        .chars()
        .next()
        .is_some_and(|c| !c.is_ascii_alphabetic() && c != '_')
    {
        out.push_str("S_");
    }
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else {
            out.push_str(&format!("_{:x}_", c as u32));
        }
    }
    if out.is_empty() {
        "Style".to_string()
    } else {
        out
    }
}

fn decode_style_id(id: &str) -> String {
    let s = id.strip_prefix("S_").unwrap_or(id);
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '_' {
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == '_') {
                let hex: String = chars[i + 1..i + 1 + rel].iter().collect();
                if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    if let Ok(cp) = u32::from_str_radix(&hex, 16) {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                            i += rel + 2;
                            continue;
                        }
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn urw_to_odf_font_decl(idx: usize) -> (&'static str, &'static str, &'static str, &'static str) {
    let face = &theme::URW_FACES[idx.min(theme::URW_FACES.len() - 1)];
    let (svg_family, generic, pitch) = match face.family {
        "Courier" => ("'Courier New', 'Nimbus Mono PS', Courier, monospace", "modern", "fixed"),
        "Helvetica" => ("Helvetica, Arial, 'Nimbus Sans', sans-serif", "swiss", "variable"),
        "Helvetica Narrow" => ("'Nimbus Sans Narrow', 'Arial Narrow', Helvetica, sans-serif", "swiss", "variable"),
        "NewCenturySchlbk" => ("'Century Schoolbook', C059, Georgia, serif", "roman", "variable"),
        "Symbol" => ("'Standard Symbols PS', Symbol", "system", "variable"),
        "Times" => ("'Times New Roman', 'Nimbus Roman', 'Liberation Serif', serif", "roman", "variable"),
        "Bookman" => ("'URW Bookman', 'Bookman Old Style', Georgia, serif", "roman", "variable"),
        "ZapfChancery" => ("'URW Chancery L', 'Z003', cursive", "script", "variable"),
        "AvantGarde" => ("'URW Gothic', 'ITC Avant Garde Gothic', sans-serif", "swiss", "variable"),
        "Palatino" => ("Palatino, 'Palatino Linotype', P052, Georgia, serif", "roman", "variable"),
        "ZapfDingbats" => ("'Zapf Dingbats', D050000L", "system", "variable"),
        _ => ("'Times New Roman', serif", "roman", "variable"),
    };
    (face.ps_name, svg_family, generic, pitch)
}

fn odf_font_to_urw(name: &str, decls: &HashMap<String, (String, String)>) -> Option<usize> {
    if let Some(idx) = theme::urw_index(name) {
        return Some(idx);
    }
    let (svg_fam, pitch) = decls
        .get(name)
        .map(|(f, p)| (f.as_str(), p.as_str()))
        .unwrap_or(("", ""));
    let hay = format!("{} {} {}", name, svg_fam, pitch).to_ascii_lowercase();
    let pick = |ps: &str| theme::urw_index(ps);
    if hay.contains("narrow") {
        pick("Helvetica-Narrow")
    } else if hay.contains("courier") || hay.contains("nimbus mono") || hay.contains("consolas") || hay.contains("monospace") || pitch == "fixed" {
        pick("Courier")
    } else if hay.contains("palatino") || hay.contains("p052") {
        pick("Palatino-Roman")
    } else if hay.contains("bookman") {
        pick("Bookman-Light")
    } else if hay.contains("century") || hay.contains("c059") {
        pick("NewCenturySchlbk-Roman")
    } else if hay.contains("chancery") || hay.contains("z003") {
        pick("ZapfChancery-MediumItalic")
    } else if hay.contains("gothic") || hay.contains("avant") {
        pick("AvantGarde-Book")
    } else if hay.contains("dingbat") || hay.contains("d050000") {
        pick("ZapfDingbats")
    } else if hay.contains("symbol") {
        pick("Symbol")
    } else if hay.contains("helvetica") || hay.contains("arial") || hay.contains("liberation sans") || hay.contains("nimbus sans") || hay.contains("dejavu sans") || hay.contains("noto sans") || hay.contains("sans") {
        pick("Helvetica")
    } else if hay.contains("times") || hay.contains("liberation serif") || hay.contains("nimbus roman") || hay.contains("georgia") || hay.contains("serif") {
        pick("Times-Roman")
    } else {
        None
    }
}

fn parse_length_pt(val: &str) -> Option<f32> {
    let s = val.trim().to_ascii_lowercase();
    if let Some(n) = s.strip_suffix("in") {
        n.trim().parse::<f32>().ok().map(|v| v * 72.0)
    } else if let Some(n) = s.strip_suffix("cm") {
        n.trim().parse::<f32>().ok().map(|v| v * 72.0 / 2.54)
    } else if let Some(n) = s.strip_suffix("mm") {
        n.trim().parse::<f32>().ok().map(|v| v * 72.0 / 25.4)
    } else if let Some(n) = s.strip_suffix("pt") {
        n.trim().parse::<f32>().ok()
    } else if let Some(n) = s.strip_suffix("pc") {
        n.trim().parse::<f32>().ok().map(|v| v * 12.0)
    } else {
        s.parse::<f32>().ok()
    }
}

fn parse_length_in(val: &str) -> Option<f32> {
    parse_length_pt(val).map(|pt| pt / 72.0)
}

fn odf_num_format(style: PageNumStyle) -> (&'static str, &'static str) {
    match style {
        PageNumStyle::Arabic => ("1", ""),
        PageNumStyle::LowerRoman => ("i", ""),
        PageNumStyle::UpperRoman => ("I", ""),
        PageNumStyle::LowerAlpha => ("a", ""),
        PageNumStyle::UpperAlpha => ("A", ""),
    }
}

fn parse_odf_num_format(fmt: &str) -> PageNumStyle {
    match fmt.trim() {
        "i" => PageNumStyle::LowerRoman,
        "I" => PageNumStyle::UpperRoman,
        "a" => PageNumStyle::LowerAlpha,
        "A" => PageNumStyle::UpperAlpha,
        _ => PageNumStyle::Arabic,
    }
}

fn odf_align(a: Align) -> &'static str {
    match a {
        Align::Left => "start",
        Align::Center => "center",
        Align::Right => "end",
        Align::Full => "justify",
    }
}

fn parse_odf_align(s: &str) -> Option<Align> {
    match s.trim().to_ascii_lowercase().as_str() {
        "left" | "start" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        "justify" => Some(Align::Full),
        _ => None,
    }
}

fn align_short_code(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Full => "full",
    }
}

fn align_from_short(s: &str) -> Align {
    match s.trim().to_ascii_lowercase().as_str() {
        "center" => Align::Center,
        "right" => Align::Right,
        "full" => Align::Full,
        _ => Align::Left,
    }
}

// ---------------------------------------------------------------------------
// ODF Writer
// ---------------------------------------------------------------------------

fn collect_used_fonts(doc: &Doc) -> Vec<usize> {
    let mut set = BTreeSet::new();
    set.insert(doc.base_font.min(theme::URW_FACES.len() - 1));
    for st in &doc.styles {
        if let Some(f) = st.font {
            set.insert(f.min(theme::URW_FACES.len() - 1));
        }
    }
    for p in &doc.paras {
        if let Some(t) = &p.table {
            for r in &t.rows {
                for c in r {
                    for ch in &c.chars {
                        if let Some(f) = ch.style.font {
                            set.insert(f.min(theme::URW_FACES.len() - 1));
                        }
                    }
                }
            }
        } else {
            for ch in &p.chars {
                if let Some(f) = ch.style.font {
                    set.insert(f.min(theme::URW_FACES.len() - 1));
                }
            }
        }
    }
    set.into_iter().collect()
}

fn write_font_face_decls(out: &mut String, fonts: &[usize]) {
    out.push_str("<office:font-face-decls>");
    for &idx in fonts {
        let (name, svg, generic, pitch) = urw_to_odf_font_decl(idx);
        out.push_str(&format!(
            "<style:font-face style:name=\"{}\" svg:font-family=\"{}\" style:font-family-generic=\"{}\" style:font-pitch=\"{}\"/>",
            xml_escape(name),
            xml_escape(svg),
            generic,
            pitch
        ));
    }
    out.push_str("</office:font-face-decls>");
}

fn write_text_props(out: &mut String, st: Style) {
    let mut attrs = String::new();
    if let Some(f) = st.font {
        attrs.push_str(&format!(" style:font-name=\"{}\"", xml_escape(theme::urw_name(f))));
    }
    if let Some(sz) = st.size {
        attrs.push_str(&format!(" fo:font-size=\"{sz}pt\""));
    }
    if st.bold {
        attrs.push_str(" fo:font-weight=\"bold\"");
    }
    if st.italic {
        attrs.push_str(" fo:font-style=\"italic\"");
    }
    let ul_col = if st.redline { "#b81d24" } else { "font-color" };
    if st.double_underline {
        attrs.push_str(&format!(
            " style:text-underline-type=\"double\" style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"{ul_col}\""
        ));
    } else if st.underline {
        attrs.push_str(&format!(
            " style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"{ul_col}\""
        ));
    }
    if st.redline {
        attrs.push_str(" fo:color=\"#b81d24\"");
        if !st.underline && !st.double_underline {
            attrs.push_str(" style:text-underline-style=\"dotted\" style:text-underline-color=\"#b81d24\"");
        }
    } else if st.color != model::PrintColor::Default {
        attrs.push_str(&format!(" fo:color=\"{}\"", st.color.hex()));
    }
    if st.strikeout {
        attrs.push_str(" style:text-line-through-style=\"solid\"");
    }
    if st.small_caps {
        attrs.push_str(" fo:font-variant=\"small-caps\"");
    }
    if st.superscript {
        attrs.push_str(" style:text-position=\"super 68%\"");
    } else if st.subscript {
        attrs.push_str(" style:text-position=\"sub 68%\"");
    }
    out.push_str(&format!("<style:text-properties{attrs}/>"));
}

fn write_odf_field_text(out: &mut String, text: &str) {
    let mut s = text;
    let mut space_run = 0usize;
    let flush_spaces = |out: &mut String, cnt: &mut usize| {
        if *cnt == 0 {
            return;
        }
        out.push(' ');
        if *cnt > 1 {
            out.push_str(&format!("<text:s text:c=\"{}\"/>", *cnt - 1));
        }
        *cnt = 0;
    };
    while !s.is_empty() {
        if let Some(rest) = s.strip_prefix("^B") {
            flush_spaces(out, &mut space_run);
            out.push_str("<text:page-number text:select-page=\"current\"/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix("{page}") {
            flush_spaces(out, &mut space_run);
            out.push_str("<text:page-number text:select-page=\"current\"/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix("{pages}") {
            flush_spaces(out, &mut space_run);
            out.push_str("<text:page-count/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix(' ') {
            space_run += 1;
            s = rest;
        } else if let Some(rest) = s.strip_prefix('\t') {
            flush_spaces(out, &mut space_run);
            out.push_str("<text:tab/>");
            s = rest;
        } else {
            flush_spaces(out, &mut space_run);
            let ch = s.chars().next().unwrap();
            let mut buf = [0u8; 4];
            out.push_str(&xml_escape(ch.encode_utf8(&mut buf)));
            s = &s[ch.len_utf8()..];
        }
    }
    flush_spaces(out, &mut space_run);
}

fn write_odf_pn_format(out: &mut String, pn: &PageNumbering) {
    let fmt = if pn.format.is_empty() { "#" } else { pn.format.as_str() };
    let mut s = fmt;
    while !s.is_empty() {
        if let Some(rest) = s.strip_prefix('#') {
            out.push_str("<text:page-number text:select-page=\"current\"/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix("^B") {
            out.push_str("<text:page-number text:select-page=\"current\"/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix("{page}") {
            out.push_str("<text:page-number text:select-page=\"current\"/>");
            s = rest;
        } else if let Some(rest) = s.strip_prefix("{pages}") {
            out.push_str("<text:page-count/>");
            s = rest;
        } else {
            let ch = s.chars().next().unwrap();
            let mut buf = [0u8; 4];
            out.push_str(&xml_escape(ch.encode_utf8(&mut buf)));
            s = &s[ch.len_utf8()..];
        }
    }
}

fn hf_style_name(align: Align, is_pn: bool) -> &'static str {
    match (is_pn, align) {
        (false, Align::Center) => "HF_C",
        (false, Align::Right) => "HF_R",
        (false, _) => "HF_L",
        (true, Align::Center) => "PN_C",
        (true, Align::Right) => "PN_R",
        (true, _) => "PN_L",
    }
}

fn write_hf_band(
    out: &mut String,
    a: &HeaderFooter,
    b: &HeaderFooter,
    pn: &PageNumbering,
    is_top: bool,
    page_1based: usize,
) {
    let mut wrote = false;
    for hf in [a, b] {
        if !hf.is_empty() && hf.pages.matches(page_1based) {
            out.push_str(&format!("<text:p text:style-name=\"{}\">", hf_style_name(hf.align, false)));
            write_odf_field_text(out, &hf.text);
            out.push_str("</text:p>");
            wrote = true;
        }
    }
    let pn_here = match pn.position {
        PageNumPos::TopLeft | PageNumPos::TopCenter | PageNumPos::TopRight | PageNumPos::AlternatingTop => is_top,
        PageNumPos::BottomLeft | PageNumPos::BottomCenter | PageNumPos::BottomRight | PageNumPos::AlternatingBottom => !is_top,
        PageNumPos::None => false,
    };
    if pn_here {
        let align = match pn.position {
            PageNumPos::TopLeft | PageNumPos::BottomLeft => Align::Left,
            PageNumPos::TopCenter | PageNumPos::BottomCenter => Align::Center,
            PageNumPos::TopRight | PageNumPos::BottomRight => Align::Right,
            PageNumPos::AlternatingTop | PageNumPos::AlternatingBottom => {
                if page_1based % 2 == 1 {
                    Align::Right
                } else {
                    Align::Left
                }
            }
            PageNumPos::None => Align::Center,
        };
        out.push_str(&format!("<text:p text:style-name=\"{}\">", hf_style_name(align, true)));
        write_odf_pn_format(out, pn);
        out.push_str("</text:p>");
        wrote = true;
    }
    if !wrote {
        out.push_str("<text:p/>");
    }
}

fn build_manifest_xml() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.2\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
<manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\
<manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>\
</manifest:manifest>"
        .to_string()
}

fn encode_meta_hf(hf: &HeaderFooter) -> String {
    format!(
        "{}|{}|{}",
        hf.pages.code(),
        align_short_code(hf.align),
        hf.text
    )
}

fn build_meta_xml(doc: &Doc) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-meta xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" \
xmlns:dc=\"http://purl.org/dc/elements/1.1/\" office:version=\"1.2\"><office:meta>",
    );
    out.push_str("<meta:generator>DocPerfect</meta:generator>");
    out.push_str(&format!("<dc:title>{}</dc:title>", xml_escape(&doc.name)));
    out.push_str(&format!(
        "<meta:document-statistic meta:table-count=\"{}\" meta:paragraph-count=\"{}\" meta:word-count=\"{}\" meta:character-count=\"{}\"/>",
        doc.table_count(),
        doc.paras.len(),
        doc.word_count(),
        doc.char_count()
    ));
    // Compact metadata for lossless DocPerfect round-tripping when reopened by DocPerfect.
    // Ignored when edited/saved by LibreOffice/Word (different generator).
    let pn = &doc.page_numbering;
    out.push_str(&format!(
        "<meta:user-defined meta:name=\"docperfect:pgnum\">{}|{}|{}|{}|{}</meta:user-defined>",
        pn.position.code(),
        pn.style.code(),
        pn.start_num,
        if pn.suppress_first { 1 } else { 0 },
        xml_escape(&pn.format),
    ));
    out.push_str(&format!(
        "<meta:user-defined meta:name=\"docperfect:sup\">{}:{}</meta:user-defined>",
        if doc.suppress_header_first { 1 } else { 0 },
        if doc.suppress_footer_first { 1 } else { 0 },
    ));
    for (k, hf) in [
        ("hdr_a", &doc.header_a),
        ("hdr_b", &doc.header_b),
        ("ftr_a", &doc.footer_a),
        ("ftr_b", &doc.footer_b),
    ] {
        if !hf.is_empty() {
            out.push_str(&format!(
                "<meta:user-defined meta:name=\"docperfect:{k}\">{}</meta:user-defined>",
                xml_escape(&encode_meta_hf(hf))
            ));
        }
    }
    if doc.tab_stops.is_empty() {
        out.push_str("<meta:user-defined meta:name=\"docperfect:tabs\">none</meta:user-defined>");
    }
    if doc.columns != 1 || doc.column_rule {
        out.push_str(&format!(
            "<meta:user-defined meta:name=\"docperfect:columns\">{}|{}|{}</meta:user-defined>",
            doc.columns,
            if doc.column_rule { 1 } else { 0 },
            0
        ));
    }
    if doc.hyphenation {
        out.push_str("<meta:user-defined meta:name=\"docperfect:hyphen\">1</meta:user-defined>");
    }
    if doc.endnote_opts != model::EndnoteOptions::default() {
        let eo = &doc.endnote_opts;
        out.push_str(&format!(
            "<meta:user-defined meta:name=\"docperfect:enopt\">{}|{}|{}|{}</meta:user-defined>",
            eo.start_num,
            eo.style.code(),
            if eo.new_page { 1 } else { 0 },
            xml_escape(&eo.heading)
        ));
    }
    let sec_meta: Vec<String> = doc
        .paras
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let s = p.section.as_ref()?;
            if s.is_empty() {
                return None;
            }
            let paper = s.paper_size.map(|v| v.code()).unwrap_or("-");
            let orient = s
                .landscape
                .map(|l| if l { "L" } else { "P" })
                .unwrap_or("-");
            let margins = s
                .margins
                .map(|m| format!("{:.2},{:.2},{:.2},{:.2}", m.top, m.bottom, m.left, m.right))
                .unwrap_or_else(|| "-".to_string());
            let spacing = s.spacing.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
            let cols = s.columns.map(|v| v.to_string()).unwrap_or_else(|| "-".to_string());
            let rule = s.column_rule.map(|r| if r { "1" } else { "0" }).unwrap_or("-");
            let cp = s.center_page.map(|c| if c { "1" } else { "0" }).unwrap_or("-");
            Some(format!("{i}|{paper}|{orient}|{margins}|{spacing}|{cols}|{rule}|{cp}"))
        })
        .collect();
    if !sec_meta.is_empty() {
        out.push_str(&format!(
            "<meta:user-defined meta:name=\"docperfect:sections\">{}</meta:user-defined>",
            sec_meta.join(";")
        ));
    }
    let para_meta: Vec<String> = doc
        .paras
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.outline > 0
                || p.column_break
                || p.toc > 0
                || p.center_page
                || p.keep_together
                || p.keep_with_next
                || p.right_indent > 0
                || p.hrule
        })
        .map(|(i, p)| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}:{}:{}",
                i,
                p.outline,
                if p.column_break { 1 } else { 0 },
                p.toc,
                if p.center_page { 1 } else { 0 },
                if p.keep_together { 1 } else { 0 },
                if p.keep_with_next { 1 } else { 0 },
                p.right_indent,
                if p.hrule { 1 } else { 0 },
            )
        })
        .collect();
    if !para_meta.is_empty() {
        out.push_str(&format!(
            "<meta:user-defined meta:name=\"docperfect:paras\">{}</meta:user-defined>",
            para_meta.join(";")
        ));
    }
    let table_meta: Vec<String> = doc
        .paras
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let t = p.table.as_ref()?;
            let mut flags = Vec::new();
            for (ri, row) in t.rows.iter().enumerate() {
                for (ci, cell) in row.iter().enumerate() {
                    if cell.shade || cell.top_rule || cell.bottom_rule {
                        let mut f = String::new();
                        if cell.shade {
                            f.push('s');
                        }
                        if cell.top_rule {
                            f.push('t');
                        }
                        if cell.bottom_rule {
                            f.push('b');
                        }
                        flags.push(format!("{ri}.{ci}={f}"));
                    }
                }
            }
            Some(format!(
                "{}:{}:{}:{}:{}:{}",
                i,
                if t.borders { 1 } else { 0 },
                if t.header_rule { 1 } else { 0 },
                if t.horizontal_only { 1 } else { 0 },
                if t.header_shade { 1 } else { 0 },
                flags.join(","),
            ))
        })
        .collect();
    if !table_meta.is_empty() {
        out.push_str(&format!(
            "<meta:user-defined meta:name=\"docperfect:tables\">{}</meta:user-defined>",
            table_meta.join(";")
        ));
    }
    out.push_str("</office:meta></office:document-meta>");
    out
}

fn build_styles_xml(doc: &Doc, fonts: &[usize]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-styles \
xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" \
office:version=\"1.2\">",
    );
    write_font_face_decls(&mut out, fonts);

    // <office:styles>
    out.push_str("<office:styles>");
    out.push_str("<style:default-style style:family=\"paragraph\">");
    out.push_str(&format!(
        "<style:paragraph-properties fo:line-height=\"{}%\" fo:text-align=\"start\" fo:hyphenate=\"{}\">",
        doc.spacing,
        if doc.hyphenation { "true" } else { "false" }
    ));
    if !doc.tab_stops.is_empty() {
        out.push_str("<style:tab-stops>");
        for ts in &doc.tab_stops {
            let kind_attr = match ts.kind {
                TabKind::Left => " style:type=\"left\"".to_string(),
                TabKind::Center => " style:type=\"center\"".to_string(),
                TabKind::Right => " style:type=\"right\"".to_string(),
                TabKind::Decimal => " style:type=\"char\" style:char=\".\"".to_string(),
            };
            let leader_attr = match ts.leader {
                TabLeader::None => "",
                TabLeader::Dots => " style:leader-style=\"dotted\" style:leader-text=\".\"",
                TabLeader::Dashes => " style:leader-style=\"dashed\" style:leader-text=\"-\"",
                TabLeader::Underline => " style:leader-style=\"solid\" style:leader-text=\"_\"",
            };
            out.push_str(&format!(
                "<style:tab-stop style:position=\"{:.3}in\"{kind_attr}{leader_attr}/>",
                ts.pos_in
            ));
        }
        out.push_str("</style:tab-stops>");
    }
    out.push_str("</style:paragraph-properties>");
    out.push_str(&format!(
        "<style:text-properties style:font-name=\"{}\" fo:font-size=\"{}pt\"/>",
        xml_escape(theme::urw_name(doc.base_font)),
        doc.base_size
    ));
    out.push_str("</style:default-style>");
    out.push_str("<style:style style:name=\"Standard\" style:family=\"paragraph\" style:class=\"text\"/>");

    for st in &doc.styles {
        let id = encode_style_id(&st.name);
        out.push_str(&format!(
            "<style:style style:name=\"{}\" style:display-name=\"{}\" style:family=\"paragraph\" style:parent-style-name=\"Standard\">",
            xml_escape(&id),
            xml_escape(&st.name)
        ));
        let mut p_attrs = String::new();
        if let Some(a) = st.align {
            p_attrs.push_str(&format!(" fo:text-align=\"{}\"", odf_align(a)));
        }
        if let Some(ind) = st.indent {
            p_attrs.push_str(&format!(" fo:margin-left=\"{:.3}in\"", ind as f32 * 0.1));
        }
        if let Some(sp) = st.space_after {
            let sp_pt = sp as f32 * doc.base_size as f32 * 0.3;
            p_attrs.push_str(&format!(" fo:margin-bottom=\"{:.2}pt\"", sp_pt));
        }
        if st.page_break_before {
            p_attrs.push_str(" fo:break-before=\"page\"");
        }
        out.push_str(&format!("<style:paragraph-properties{p_attrs}/>"));
        write_text_props(&mut out, st.to_style());
        out.push_str("</style:style>");
    }

    let (fn_fmt, _) = odf_num_format(doc.footnote_opts.style);
    let fn_start = doc.footnote_opts.start_num.saturating_sub(1);
    let fn_restart = if doc.footnote_opts.restart_each_page {
        "page"
    } else {
        "document"
    };
    out.push_str(&format!(
        "<text:notes-configuration text:note-class=\"footnote\" style:num-format=\"{fn_fmt}\" text:start-value=\"{fn_start}\" text:start-numbering-at=\"{fn_restart}\" text:footnotes-position=\"page\"/>"
    ));
    let (en_fmt, _) = odf_num_format(doc.endnote_opts.style);
    let en_start = doc.endnote_opts.start_num.saturating_sub(1);
    out.push_str(&format!(
        "<text:notes-configuration text:note-class=\"endnote\" style:num-format=\"{en_fmt}\" text:start-value=\"{en_start}\" text:footnotes-position=\"document\"/>"
    ));
    out.push_str("</office:styles>");

    // <office:automatic-styles>
    out.push_str("<office:automatic-styles>");
    let (pw, ph) = doc.page_dimensions();
    let (pn_fmt, _) = odf_num_format(doc.page_numbering.style);
    let orient = if doc.landscape { "landscape" } else { "portrait" };
    let (sep_rel, sep_line) = match doc.footnote_opts.rule {
        FootnoteRule::Short => ("25%", "solid"),
        FootnoteRule::Full => ("100%", "solid"),
        FootnoteRule::None => ("0%", "none"),
    };
    let cols_xml = if doc.columns > 1 {
        let sep = if doc.column_rule {
            "<style:column-sep style:width=\"0.5pt\" style:style=\"solid\" style:color=\"#000000\"/>"
        } else {
            ""
        };
        format!(
            "<style:columns fo:column-count=\"{}\" fo:column-gap=\"0.25in\">{}{}</style:columns>",
            doc.columns.clamp(1, 4),
            sep,
            ""
        )
    } else {
        String::new()
    };
    out.push_str(&format!(
        "<style:page-layout style:name=\"pm1\">\
<style:page-layout-properties fo:page-width=\"{:.3}in\" fo:page-height=\"{:.3}in\" style:print-orientation=\"{orient}\" \
fo:margin-top=\"{:.3}in\" fo:margin-bottom=\"{:.3}in\" fo:margin-left=\"{:.3}in\" fo:margin-right=\"{:.3}in\" \
style:num-format=\"{pn_fmt}\">\
<style:footnote-sep style:width=\"0.007in\" style:rel-width=\"{sep_rel}\" style:line-style=\"{sep_line}\" style:color=\"#000000\" style:adjustment=\"left\"/>\
{cols_xml}</style:page-layout-properties>\
<style:header-style><style:header-footer-properties fo:min-height=\"0.25in\" fo:margin-bottom=\"0.12in\"/></style:header-style>\
<style:footer-style><style:header-footer-properties fo:min-height=\"0.25in\" fo:margin-top=\"0.12in\"/></style:footer-style>\
</style:page-layout>",
        pw / 72.0,
        ph / 72.0,
        doc.margins.top,
        doc.margins.bottom,
        doc.margins.left,
        doc.margins.right,
    ));
    // Emit distinct page-layouts for section breaks that alter page geometry or columns.
    let mut section_mps: Vec<(String, String)> = Vec::new();
    {
        let mut cur_ps = doc.paper_size;
        let mut cur_land = doc.landscape;
        let mut cur_m = doc.margins;
        let mut cur_cols = doc.columns.clamp(1, 4);
        let mut cur_rule = doc.column_rule;
        let mut sec_idx = 0usize;
        for p in &doc.paras {
            let Some(sec) = &p.section else { continue };
            if sec.paper_size.is_none()
                && sec.landscape.is_none()
                && sec.margins.is_none()
                && sec.columns.is_none()
                && sec.column_rule.is_none()
            {
                continue;
            }
            if let Some(ps) = sec.paper_size {
                cur_ps = ps;
            }
            if let Some(l) = sec.landscape {
                cur_land = l;
            }
            if let Some(m) = sec.margins {
                cur_m = m;
            }
            if let Some(c) = sec.columns {
                cur_cols = c.clamp(1, 4);
            }
            if let Some(r) = sec.column_rule {
                cur_rule = r;
            }
            sec_idx += 1;
            let pl_name = format!("pm_sec{sec_idx}");
            let mp_name = format!("Section{sec_idx}");
            let (sw, sh) = cur_ps.points();
            let (spw, sph) = if cur_land { (sh, sw) } else { (sw, sh) };
            let sorient = if cur_land { "landscape" } else { "portrait" };
            let scols = if cur_cols > 1 {
                let sep = if cur_rule {
                    "<style:column-sep style:width=\"0.5pt\" style:style=\"solid\" style:color=\"#000000\"/>"
                } else {
                    ""
                };
                format!(
                    "<style:columns fo:column-count=\"{cur_cols}\" fo:column-gap=\"0.25in\">{sep}</style:columns>"
                )
            } else {
                String::new()
            };
            out.push_str(&format!(
                "<style:page-layout style:name=\"{pl_name}\">\
<style:page-layout-properties fo:page-width=\"{:.3}in\" fo:page-height=\"{:.3}in\" style:print-orientation=\"{sorient}\" \
fo:margin-top=\"{:.3}in\" fo:margin-bottom=\"{:.3}in\" fo:margin-left=\"{:.3}in\" fo:margin-right=\"{:.3}in\" \
style:num-format=\"{pn_fmt}\">{scols}</style:page-layout-properties>\
</style:page-layout>",
                spw / 72.0,
                sph / 72.0,
                cur_m.top,
                cur_m.bottom,
                cur_m.left,
                cur_m.right,
            ));
            section_mps.push((mp_name, pl_name));
        }
    }
    for (name, align, italic) in [
        ("HF_L", Align::Left, true),
        ("HF_C", Align::Center, true),
        ("HF_R", Align::Right, true),
        ("PN_L", Align::Left, false),
        ("PN_C", Align::Center, false),
        ("PN_R", Align::Right, false),
    ] {
        let ital = if italic { " fo:font-style=\"italic\"" } else { "" };
        out.push_str(&format!(
            "<style:style style:name=\"{name}\" style:family=\"paragraph\">\
<style:paragraph-properties fo:text-align=\"{}\"/>\
<style:text-properties fo:font-size=\"9.5pt\"{ital}/>\
</style:style>",
            odf_align(align)
        ));
    }
    out.push_str("</office:automatic-styles>");

    // <office:master-styles>
    let need_first_mp = doc.suppress_header_first
        || doc.suppress_footer_first
        || doc.page_numbering.suppress_first;
    let has_any_hdr = !doc.header_a.is_empty()
        || !doc.header_b.is_empty()
        || matches!(
            doc.page_numbering.position,
            PageNumPos::TopLeft
                | PageNumPos::TopCenter
                | PageNumPos::TopRight
                | PageNumPos::AlternatingTop
        );
    let has_any_ftr = !doc.footer_a.is_empty()
        || !doc.footer_b.is_empty()
        || matches!(
            doc.page_numbering.position,
            PageNumPos::BottomLeft
                | PageNumPos::BottomCenter
                | PageNumPos::BottomRight
                | PageNumPos::AlternatingBottom
        );
    let has_even_hdr = doc.header_a.pages != HeaderFooterPages::Every
        || doc.header_b.pages != HeaderFooterPages::Every
        || doc.page_numbering.position == PageNumPos::AlternatingTop;
    let has_even_ftr = doc.footer_a.pages != HeaderFooterPages::Every
        || doc.footer_b.pages != HeaderFooterPages::Every
        || doc.page_numbering.position == PageNumPos::AlternatingBottom;

    out.push_str("<office:master-styles>");
    out.push_str("<style:master-page style:name=\"Standard\" style:page-layout-name=\"pm1\">");
    if has_any_hdr {
        out.push_str("<style:header>");
        write_hf_band(&mut out, &doc.header_a, &doc.header_b, &doc.page_numbering, true, 3);
        out.push_str("</style:header>");
        if has_even_hdr {
            out.push_str("<style:header-left>");
            write_hf_band(&mut out, &doc.header_a, &doc.header_b, &doc.page_numbering, true, 2);
            out.push_str("</style:header-left>");
        }
    }
    if has_any_ftr {
        out.push_str("<style:footer>");
        write_hf_band(&mut out, &doc.footer_a, &doc.footer_b, &doc.page_numbering, false, 3);
        out.push_str("</style:footer>");
        if has_even_ftr {
            out.push_str("<style:footer-left>");
            write_hf_band(&mut out, &doc.footer_a, &doc.footer_b, &doc.page_numbering, false, 2);
            out.push_str("</style:footer-left>");
        }
    }
    out.push_str("</style:master-page>");

    if need_first_mp {
        out.push_str("<style:master-page style:name=\"First_20_Page\" style:display-name=\"First Page\" style:page-layout-name=\"pm1\" style:next-style-name=\"Standard\">");
        if has_any_hdr {
            out.push_str("<style:header>");
            let empty_hf = HeaderFooter::default();
            let mut pn1 = doc.page_numbering.clone();
            if pn1.suppress_first {
                pn1.position = PageNumPos::None;
            }
            if doc.suppress_header_first {
                write_hf_band(&mut out, &empty_hf, &empty_hf, &pn1, true, 1);
            } else {
                write_hf_band(&mut out, &doc.header_a, &doc.header_b, &pn1, true, 1);
            }
            out.push_str("</style:header>");
        }
        if has_any_ftr {
            out.push_str("<style:footer>");
            let empty_hf = HeaderFooter::default();
            let mut pn1 = doc.page_numbering.clone();
            if pn1.suppress_first {
                pn1.position = PageNumPos::None;
            }
            if doc.suppress_footer_first {
                write_hf_band(&mut out, &empty_hf, &empty_hf, &pn1, false, 1);
            } else {
                write_hf_band(&mut out, &doc.footer_a, &doc.footer_b, &pn1, false, 1);
            }
            out.push_str("</style:footer>");
        }
        out.push_str("</style:master-page>");
    }
    for (mp_name, pl_name) in section_mps {
        out.push_str(&format!(
            "<style:master-page style:name=\"{mp_name}\" style:page-layout-name=\"{pl_name}\"/>"
        ));
    }
    out.push_str("</office:master-styles></office:document-styles>");
    out
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ParaAutoKey {
    parent: String,
    align: Option<Align>,
    indent: u16,
    right_indent: u16,
    hanging: u16,
    space_after: u8,
    page_break: bool,
    keep_together: bool,
    keep_with_next: bool,
    spacing_override: Option<u8>,
    master_page: Option<String>,
    page_number_start: Option<u32>,
}

fn write_inline_chars(
    out: &mut String,
    chars: &[Ch],
    doc: &Doc,
    fn_nums: &HashMap<u32, String>,
    text_styles: &mut Vec<Style>,
    text_map: &mut HashMap<Style, String>,
) {
    let mut i = 0;
    while i < chars.len() {
        let st = chars[i].style;
        let has_style = st != Style::default();
        let style_name = if has_style {
            if let Some(existing) = text_map.get(&st) {
                Some(existing.clone())
            } else {
                let name = format!("T{}", text_styles.len() + 1);
                text_styles.push(st);
                text_map.insert(st, name.clone());
                Some(name)
            }
        } else {
            None
        };

        let mut j = i;
        while j < chars.len() && chars[j].style == st {
            j += 1;
        }
        if let Some(sn) = &style_name {
            out.push_str(&format!("<text:span text:style-name=\"{sn}\">"));
        }
        let mut space_run = 0usize;
        let flush_sp = |out: &mut String, cnt: &mut usize| {
            if *cnt == 0 {
                return;
            }
            out.push(' ');
            if *cnt > 1 {
                out.push_str(&format!("<text:s text:c=\"{}\"/>", *cnt - 1));
            }
            *cnt = 0;
        };
        for ch in &chars[i..j] {
            if let Some(id) = model::footnote_id_of(ch.c) {
                flush_sp(out, &mut space_run);
                let cit = fn_nums.get(&id).map(|s| s.as_str()).unwrap_or("1");
                let body = doc.footnote_by_id(id).map(|f| f.text.as_str()).unwrap_or("");
                out.push_str(&format!(
                    "<text:note text:id=\"ftn{id}\" text:note-class=\"footnote\">\
<text:note-citation>{}</text:note-citation><text:note-body>",
                    xml_escape(cit)
                ));
                for line in body.split('\n') {
                    out.push_str("<text:p>");
                    let mut sp = 0usize;
                    for lc in line.chars() {
                        if lc == ' ' {
                            sp += 1;
                        } else {
                            flush_sp(out, &mut sp);
                            if lc == '\t' {
                                out.push_str("<text:tab/>");
                            } else {
                                let mut b = [0u8; 4];
                                out.push_str(&xml_escape(lc.encode_utf8(&mut b)));
                            }
                        }
                    }
                    flush_sp(out, &mut sp);
                    out.push_str("</text:p>");
                }
                out.push_str("</text:note-body></text:note>");
            } else if let Some(id) = model::endnote_id_of(ch.c) {
                flush_sp(out, &mut space_run);
                let en_nums = doc.endnote_display_numbers();
                let cit = en_nums.get(&id).map(|s| s.as_str()).unwrap_or("i");
                let body = doc.endnote_by_id(id).map(|f| f.text.as_str()).unwrap_or("");
                out.push_str(&format!(
                    "<text:note text:id=\"edn{id}\" text:note-class=\"endnote\">\
<text:note-citation>{}</text:note-citation><text:note-body>",
                    xml_escape(cit)
                ));
                for line in body.split('\n') {
                    out.push_str("<text:p>");
                    let mut sp = 0usize;
                    for lc in line.chars() {
                        if lc == ' ' {
                            sp += 1;
                        } else {
                            flush_sp(out, &mut sp);
                            if lc == '\t' {
                                out.push_str("<text:tab/>");
                            } else {
                                let mut b = [0u8; 4];
                                out.push_str(&xml_escape(lc.encode_utf8(&mut b)));
                            }
                        }
                    }
                    flush_sp(out, &mut sp);
                    out.push_str("</text:p>");
                }
                out.push_str("</text:note-body></text:note>");
            } else if ch.c == '\u{00AD}' {
                flush_sp(out, &mut space_run);
                out.push_str("<text:soft-hyphen/>");
            } else if ch.c == ' ' {
                space_run += 1;
            } else if ch.c == '\t' {
                flush_sp(out, &mut space_run);
                out.push_str("<text:tab/>");
            } else if ch.c == '\n' {
                flush_sp(out, &mut space_run);
                out.push_str("<text:line-break/>");
            } else {
                flush_sp(out, &mut space_run);
                let mut b = [0u8; 4];
                out.push_str(&xml_escape(ch.c.encode_utf8(&mut b)));
            }
        }
        flush_sp(out, &mut space_run);
        if style_name.is_some() {
            out.push_str("</text:span>");
        }
        i = j;
    }
}

fn build_content_xml(doc: &Doc, fonts: &[usize]) -> String {
    let fn_nums = doc.footnote_display_numbers();
    let mut para_styles: Vec<ParaAutoKey> = Vec::new();
    let mut para_map: HashMap<ParaAutoKey, String> = HashMap::new();
    let mut text_styles: Vec<Style> = Vec::new();
    let mut text_map: HashMap<Style, String> = HashMap::new();
    let mut extra_auto_xml = String::new();
    let mut body = String::new();

    let get_para_style = |key: ParaAutoKey,
                          para_styles: &mut Vec<ParaAutoKey>,
                          para_map: &mut HashMap<ParaAutoKey, String>|
     -> String {
        if let Some(existing) = para_map.get(&key) {
            existing.clone()
        } else {
            let name = format!("P{}", para_styles.len() + 1);
            para_styles.push(key.clone());
            para_map.insert(key, name.clone());
            name
        }
    };

    let need_first_mp = doc.suppress_header_first
        || doc.suppress_footer_first
        || doc.page_numbering.suppress_first;
    let first_pn_start = (doc.page_numbering.start_num != 1).then_some(doc.page_numbering.start_num);
    let mut sec_mp_counter = 0usize;
    let mut wrote_hrule_style = false;

    for (pi, p) in doc.paras.iter().enumerate() {
        let sec_mp_name = p.section.as_ref().and_then(|sec| {
            if sec.paper_size.is_some()
                || sec.landscape.is_some()
                || sec.margins.is_some()
                || sec.columns.is_some()
                || sec.column_rule.is_some()
            {
                sec_mp_counter += 1;
                Some(format!("Section{sec_mp_counter}"))
            } else {
                None
            }
        });
        let sec_spacing = p.section.as_ref().and_then(|s| s.spacing);
        if let Some(table) = &p.table {
            let tid = pi + 1;
            let tname = format!("Table{tid}");
            let (pw, _) = doc.page_dimensions();
            let usable_in = (pw / 72.0 - doc.margins.left - doc.margins.right).max(1.0);
            let brk = if p.page_break { " fo:break-before=\"page\"" } else { "" };
            let mp = if let Some(sm) = &sec_mp_name {
                format!(" style:master-page-name=\"{sm}\"")
            } else if pi == 0 && need_first_mp {
                " style:master-page-name=\"First_20_Page\"".to_string()
            } else {
                String::new()
            };
            extra_auto_xml.push_str(&format!(
                "<style:style style:name=\"{tname}\" style:family=\"table\"{mp}><style:table-properties style:width=\"{usable_in:.3}in\" table:align=\"margins\"{brk}/></style:style>"
            ));
            for (ci, &wt) in table.col_widths.iter().enumerate() {
                let col_in = usable_in * (wt as f32 / table.col_widths.iter().map(|&w| w as f32).sum::<f32>().max(1.0));
                extra_auto_xml.push_str(&format!(
                    "<style:style style:name=\"{tname}.C{ci}\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"{col_in:.3}in\" style:rel-column-width=\"{wt}*\"/></style:style>"
                ));
            }
            let mut cell_style_map: HashMap<(bool, bool, bool, bool, bool), String> = HashMap::new();
            let mut next_cell_sid = 0usize;
            let mut get_cell_style = |is_hdr: bool, is_first_row: bool, shade: bool, top_rule: bool, bottom_rule: bool| -> String {
                let use_hdr_bg = is_first_row && table.header_shade;
                let use_body_bg = !use_hdr_bg && shade;
                let key = (is_hdr, use_hdr_bg, use_body_bg, top_rule, bottom_rule);
                if let Some(existing) = cell_style_map.get(&key) {
                    return existing.clone();
                }
                let sname = format!("{tname}.CS{next_cell_sid}");
                next_cell_sid += 1;
                let top_b = if table.borders || top_rule {
                    "0.5pt solid #000000"
                } else {
                    "none"
                };
                let bot_b = if is_hdr && table.header_rule && table.borders {
                    "1.5pt double #000000"
                } else if table.borders || bottom_rule {
                    "0.5pt solid #000000"
                } else {
                    "none"
                };
                let side_b = if table.borders && !table.horizontal_only {
                    "0.5pt solid #000000"
                } else {
                    "none"
                };
                let bg_attr = if use_hdr_bg {
                    " fo:background-color=\"#eae8e0\""
                } else if use_body_bg {
                    " fo:background-color=\"#f3f1ea\""
                } else {
                    ""
                };
                extra_auto_xml.push_str(&format!(
                    "<style:style style:name=\"{sname}\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.05in\"{bg_attr} fo:border-top=\"{top_b}\" fo:border-bottom=\"{bot_b}\" fo:border-left=\"{side_b}\" fo:border-right=\"{side_b}\"/></style:style>"
                ));
                cell_style_map.insert(key, sname.clone());
                sname
            };

            body.push_str(&format!(
                "<table:table table:name=\"{tname}\" table:style-name=\"{tname}\">"
            ));
            for ci in 0..table.cols {
                body.push_str(&format!("<table:table-column table:style-name=\"{tname}.C{ci}\"/>"));
            }
            for (ri, row) in table.rows.iter().enumerate() {
                let is_first_row = ri == 0;
                let is_hdr = table.header_rule && is_first_row;
                if is_hdr {
                    body.push_str("<table:table-header-rows>");
                }
                body.push_str("<table:table-row>");
                for cell in row {
                    let cst = get_cell_style(is_hdr, is_first_row, cell.shade, cell.top_rule, cell.bottom_rule);
                    body.push_str(&format!(
                        "<table:table-cell table:style-name=\"{cst}\" office:value-type=\"string\">"
                    ));
                    let pkey = ParaAutoKey {
                        parent: "Standard".to_string(),
                        align: (cell.align != Align::Left).then_some(cell.align),
                        indent: 0,
                        right_indent: 0,
                        hanging: 0,
                        space_after: 0,
                        page_break: false,
                        keep_together: false,
                        keep_with_next: false,
                        spacing_override: None,
                        master_page: None,
                        page_number_start: None,
                    };
                    let ps_name = get_para_style(pkey, &mut para_styles, &mut para_map);
                    let mut seg_start = 0;
                    for (idx, ch) in cell.chars.iter().enumerate() {
                        if ch.c == '\n' {
                            body.push_str(&format!("<text:p text:style-name=\"{ps_name}\">"));
                            write_inline_chars(
                                &mut body,
                                &cell.chars[seg_start..idx],
                                doc,
                                &fn_nums,
                                &mut text_styles,
                                &mut text_map,
                            );
                            body.push_str("</text:p>");
                            seg_start = idx + 1;
                        }
                    }
                    body.push_str(&format!("<text:p text:style-name=\"{ps_name}\">"));
                    write_inline_chars(
                        &mut body,
                        &cell.chars[seg_start..],
                        doc,
                        &fn_nums,
                        &mut text_styles,
                        &mut text_map,
                    );
                    body.push_str("</text:p></table:table-cell>");
                }
                body.push_str("</table:table-row>");
                if is_hdr {
                    body.push_str("</table:table-header-rows>");
                }
            }
            body.push_str("</table:table>");
            continue;
        }
        if p.hrule && p.chars.is_empty() {
            if !wrote_hrule_style {
                extra_auto_xml.push_str(
                    "<style:style style:name=\"P_HRule\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:border-bottom=\"0.75pt solid #000000\" fo:margin-top=\"4pt\" fo:margin-bottom=\"6pt\"/></style:style>",
                );
                wrote_hrule_style = true;
            }
            body.push_str("<text:p text:style-name=\"P_HRule\"/>");
            continue;
        }

        let parent = p
            .style_name
            .as_deref()
            .map(encode_style_id)
            .unwrap_or_else(|| "Standard".to_string());
        let mp = sec_mp_name
            .or_else(|| (pi == 0 && need_first_mp).then(|| "First_20_Page".to_string()));
        let pn_start = (pi == 0).then_some(first_pn_start).flatten();
        let need_auto = p.align != Align::Left
            || p.indent > 0
            || p.right_indent > 0
            || p.hanging > 0
            || p.space_after > 0
            || p.page_break
            || p.keep_together
            || p.keep_with_next
            || sec_spacing.is_some()
            || mp.is_some()
            || pn_start.is_some();
        let style_ref = if need_auto {
            get_para_style(
                ParaAutoKey {
                    parent,
                    align: (p.align != Align::Left).then_some(p.align),
                    indent: p.indent,
                    right_indent: p.right_indent,
                    hanging: p.hanging,
                    space_after: p.space_after,
                    page_break: p.page_break,
                    keep_together: p.keep_together,
                    keep_with_next: p.keep_with_next,
                    spacing_override: sec_spacing,
                    master_page: mp,
                    page_number_start: pn_start,
                },
                &mut para_styles,
                &mut para_map,
            )
        } else {
            parent
        };

        let heading_lvl = if (1..=3).contains(&p.outline) {
            Some(p.outline)
        } else {
            match p.style_name.as_deref() {
                Some("Heading 1") => Some(1u8),
                Some("Heading 2") => Some(2u8),
                Some("Heading 3") => Some(3u8),
                _ => None,
            }
        };
        if let Some(lvl) = heading_lvl {
            body.push_str(&format!(
                "<text:h text:style-name=\"{}\" text:outline-level=\"{lvl}\">",
                xml_escape(&style_ref)
            ));
            write_inline_chars(
                &mut body,
                &p.chars,
                doc,
                &fn_nums,
                &mut text_styles,
                &mut text_map,
            );
            body.push_str("</text:h>");
        } else {
            body.push_str(&format!(
                "<text:p text:style-name=\"{}\">",
                xml_escape(&style_ref)
            ));
            write_inline_chars(
                &mut body,
                &p.chars,
                doc,
                &fn_nums,
                &mut text_styles,
                &mut text_map,
            );
            body.push_str("</text:p>");
        }
    }

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-content \
xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" \
office:version=\"1.2\">",
    );
    write_font_face_decls(&mut out, fonts);
    out.push_str("<office:automatic-styles>");
    for (i, k) in para_styles.iter().enumerate() {
        let name = format!("P{}", i + 1);
        let mp = k
            .master_page
            .as_deref()
            .map(|m| format!(" style:master-page-name=\"{m}\""))
            .unwrap_or_default();
        out.push_str(&format!(
            "<style:style style:name=\"{name}\" style:family=\"paragraph\" style:parent-style-name=\"{}\"{mp}>",
            xml_escape(&k.parent)
        ));
        let mut p_attrs = String::new();
        if let Some(a) = k.align {
            p_attrs.push_str(&format!(" fo:text-align=\"{}\"", odf_align(a)));
        }
        if k.indent > 0 || k.hanging > 0 {
            let total_in = (k.indent as f32 + k.hanging as f32) * 0.1;
            p_attrs.push_str(&format!(" fo:margin-left=\"{total_in:.3}in\""));
            if k.hanging > 0 {
                let first_in = -(k.hanging as f32 * 0.1);
                p_attrs.push_str(&format!(" fo:text-indent=\"{first_in:.3}in\""));
            }
        }
        if k.right_indent > 0 {
            p_attrs.push_str(&format!(" fo:margin-right=\"{:.3}in\"", k.right_indent as f32 * 0.1));
        }
        if k.space_after > 0 {
            let sp_pt = k.space_after as f32 * doc.base_size as f32 * 0.3;
            p_attrs.push_str(&format!(" fo:margin-bottom=\"{sp_pt:.2}pt\""));
        }
        if let Some(sp) = k.spacing_override {
            p_attrs.push_str(&format!(" fo:line-height=\"{sp}%\""));
        }
        if k.keep_together {
            p_attrs.push_str(" fo:keep-together=\"always\"");
        }
        if k.keep_with_next {
            p_attrs.push_str(" fo:keep-with-next=\"always\"");
        }
        if k.page_break {
            p_attrs.push_str(" fo:break-before=\"page\"");
        }
        if let Some(start) = k.page_number_start {
            p_attrs.push_str(&format!(" style:page-number=\"{start}\""));
        }
        out.push_str(&format!("<style:paragraph-properties{p_attrs}/>"));
        out.push_str("</style:style>");
    }
    for (i, st) in text_styles.iter().enumerate() {
        out.push_str(&format!(
            "<style:style style:name=\"T{}\" style:family=\"text\">",
            i + 1
        ));
        write_text_props(&mut out, *st);
        out.push_str("</style:style>");
    }
    out.push_str(&extra_auto_xml);
    out.push_str("</office:automatic-styles>");
    out.push_str("<office:body><office:text>");
    out.push_str(&body);
    out.push_str("</office:text></office:body></office:document-content>");
    out
}

pub fn export_odt(doc: &Doc) -> Result<Vec<u8>, String> {
    let fonts = collect_used_fonts(doc);
    let manifest = build_manifest_xml();
    let meta = build_meta_xml(doc);
    let styles = build_styles_xml(doc, &fonts);
    let content = build_content_xml(doc, &fonts);

    write_zip(&[
        ("mimetype", ODT_MIMETYPE, false),
        ("META-INF/manifest.xml", manifest.as_bytes(), true),
        ("meta.xml", meta.as_bytes(), true),
        ("styles.xml", styles.as_bytes(), true),
        ("content.xml", content.as_bytes(), true),
    ])
}

// ---------------------------------------------------------------------------
// ODF Reader
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct RawTextProps {
    font: Option<String>,
    size_pt: Option<f32>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    double_underline: Option<bool>,
    strikeout: Option<bool>,
    small_caps: Option<bool>,
    superscript: Option<bool>,
    subscript: Option<bool>,
    redline: Option<bool>,
    color: Option<model::PrintColor>,
}

#[derive(Clone, Default)]
struct RawParaProps {
    align: Option<Align>,
    margin_left_in: Option<f32>,
    margin_right_in: Option<f32>,
    text_indent_in: Option<f32>,
    margin_bottom_pt: Option<f32>,
    line_height_pct: Option<u8>,
    break_before_page: Option<bool>,
    keep_together: Option<bool>,
    keep_with_next: Option<bool>,
    hyphenate: Option<bool>,
    master_page_name: Option<String>,
    page_number_start: Option<u32>,
    tab_stops: Option<Vec<TabStop>>,
    border_bottom_solid: bool,
}

#[derive(Clone, Default)]
struct RawStyleDef {
    display_name: Option<String>,
    parent: Option<String>,
    family: String,
    para: RawParaProps,
    text: RawTextProps,
    is_named: bool,
}

#[derive(Clone, Default)]
struct RawCellStyle {
    has_border: Option<bool>,
    double_bottom: bool,
    bg_color: Option<String>,
    border_top: Option<bool>,
    border_bottom: Option<bool>,
    border_left: Option<bool>,
    border_right: Option<bool>,
}

#[derive(Default)]
struct ParsedMeta {
    generator: String,
    dp_meta: HashMap<String, String>,
}

fn attr_map(e: &quick_xml::events::BytesStart<'_>, reader: &Reader<&[u8]>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for attr in e.attributes().flatten() {
        let key = String::from_utf8_lossy(attr.key.as_ref()).into_owned();
        let val = attr
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(&attr.value).into_owned());
        map.insert(key, val);
    }
    map
}

fn apply_text_attrs(props: &mut RawTextProps, attrs: &HashMap<String, String>) {
    if let Some(f) = attrs.get("style:font-name").or_else(|| attrs.get("fo:font-family")) {
        props.font = Some(f.clone());
    }
    if let Some(sz) = attrs.get("fo:font-size").and_then(|v| parse_length_pt(v)) {
        props.size_pt = Some(sz);
    }
    if let Some(w) = attrs.get("fo:font-weight") {
        let wl = w.to_ascii_lowercase();
        props.bold = Some(wl == "bold" || wl.parse::<u32>().is_ok_and(|n| n >= 600));
    }
    if let Some(s) = attrs.get("fo:font-style") {
        let sl = s.to_ascii_lowercase();
        props.italic = Some(sl == "italic" || sl == "oblique");
    }
    let mut ul_style = None;
    if let Some(u) = attrs.get("style:text-underline-style") {
        ul_style = Some(u.to_ascii_lowercase());
        if u.eq_ignore_ascii_case("none") {
            props.underline = Some(false);
            props.double_underline = Some(false);
        } else if attrs
            .get("style:text-underline-type")
            .is_some_and(|t| t.eq_ignore_ascii_case("double"))
        {
            props.double_underline = Some(true);
            props.underline = Some(false);
        } else if !u.eq_ignore_ascii_case("dotted") {
            props.underline = Some(true);
        }
    }
    if let Some(col) = attrs.get("fo:color") {
        if col.eq_ignore_ascii_case("#b81d24") && ul_style.as_deref() == Some("dotted") {
            props.redline = Some(true);
            props.underline = Some(false);
        } else if let Some(pc) = model::PrintColor::from_hex(col) {
            if col.eq_ignore_ascii_case("#b81d24") && attrs.get("style:text-underline-color").is_some_and(|c| c.eq_ignore_ascii_case("#b81d24")) {
                props.redline = Some(true);
            } else {
                props.color = Some(pc);
            }
        }
    }
    if let Some(k) = attrs.get("style:text-line-through-style") {
        props.strikeout = Some(!k.eq_ignore_ascii_case("none"));
    }
    if let Some(v) = attrs.get("fo:font-variant") {
        props.small_caps = Some(v.eq_ignore_ascii_case("small-caps"));
    }
    if let Some(p) = attrs.get("style:text-position") {
        let pl = p.to_ascii_lowercase();
        if pl.starts_with("super") {
            props.superscript = Some(true);
            props.subscript = Some(false);
        } else if pl.starts_with("sub") {
            props.subscript = Some(true);
            props.superscript = Some(false);
        } else if let Some(tok) = pl.split_whitespace().next() {
            if let Some(num) = tok.strip_suffix('%').and_then(|n| n.parse::<f32>().ok()) {
                props.superscript = Some(num > 0.0);
                props.subscript = Some(num < 0.0);
            }
        }
    }
}

fn apply_para_attrs(props: &mut RawParaProps, attrs: &HashMap<String, String>) {
    if let Some(a) = attrs.get("fo:text-align").and_then(|v| parse_odf_align(v)) {
        props.align = Some(a);
    }
    if let Some(ml) = attrs.get("fo:margin-left").and_then(|v| parse_length_in(v)) {
        props.margin_left_in = Some(ml);
    }
    if let Some(mr) = attrs.get("fo:margin-right").and_then(|v| parse_length_in(v)) {
        props.margin_right_in = Some(mr);
    }
    if let Some(ti) = attrs.get("fo:text-indent").and_then(|v| parse_length_in(v)) {
        props.text_indent_in = Some(ti);
    }
    if let Some(mb) = attrs.get("fo:margin-bottom").and_then(|v| parse_length_pt(v)) {
        props.margin_bottom_pt = Some(mb);
    }
    if let Some(lh) = attrs.get("fo:line-height") {
        if let Some(pct) = lh.trim().strip_suffix('%').and_then(|v| v.parse::<f32>().ok()) {
            props.line_height_pct = Some(pct.round().clamp(100.0, 200.0) as u8);
        }
    }
    if let Some(bb) = attrs.get("fo:break-before") {
        props.break_before_page = Some(bb.eq_ignore_ascii_case("page"));
    }
    if let Some(kt) = attrs.get("fo:keep-together") {
        props.keep_together = Some(kt.eq_ignore_ascii_case("always"));
    }
    if let Some(kn) = attrs.get("fo:keep-with-next") {
        props.keep_with_next = Some(kn.eq_ignore_ascii_case("always"));
    }
    if let Some(hy) = attrs.get("fo:hyphenate") {
        props.hyphenate = Some(hy.eq_ignore_ascii_case("true"));
    }
    if let Some(pn) = attrs.get("style:page-number").and_then(|v| v.parse::<u32>().ok()) {
        props.page_number_start = Some(pn.clamp(1, 9999));
    }
    if let Some(bb) = attrs.get("fo:border-bottom") {
        let bl = bb.trim().to_ascii_lowercase();
        if !bl.is_empty() && bl != "none" && bl.contains("solid") {
            props.border_bottom_solid = true;
        }
    }
}

fn parse_meta_xml(xml: &str) -> ParsedMeta {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut meta = ParsedMeta::default();
    let mut in_gen = false;
    let mut cur_user_key: Option<String> = None;
    let mut buf = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if tag == "meta:generator" {
                    in_gen = true;
                    buf.clear();
                } else if tag == "meta:user-defined" {
                    let attrs = attr_map(&e, &reader);
                    if let Some(n) = attrs.get("meta:name") {
                        if n.starts_with("docperfect:") {
                            cur_user_key = Some(n.clone());
                            buf.clear();
                        }
                    }
                }
            }
            Ok(Event::Text(e)) if in_gen || cur_user_key.is_some() => {
                if let Ok(t) = e.xml10_content() {
                    buf.push_str(&t);
                }
            }
            Ok(Event::GeneralRef(e)) if in_gen || cur_user_key.is_some() => {
                if let Ok(r) = e.decode() {
                    if let Some(ch) = resolve_xml_ref(&r) {
                        buf.push_str(&ch);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if tag == "meta:generator" && in_gen {
                    meta.generator = std::mem::take(&mut buf).trim().to_string();
                    in_gen = false;
                } else if tag == "meta:user-defined" {
                    if let Some(k) = cur_user_key.take() {
                        meta.dp_meta.insert(k, std::mem::take(&mut buf));
                    }
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    meta
}

#[derive(Default)]
struct ParsedStyles {
    fonts: HashMap<String, (String, String)>,
    default_para: RawParaProps,
    default_text: RawTextProps,
    styles: HashMap<String, RawStyleDef>,
    named_order: Vec<String>,
    cell_styles: HashMap<String, RawCellStyle>,
    col_widths_rel: HashMap<String, u16>,
    table_borders: HashMap<String, bool>,
    paper_w_in: Option<f32>,
    paper_h_in: Option<f32>,
    landscape: Option<bool>,
    margins: Option<Margins>,
    pn_style: Option<PageNumStyle>,
    fn_opts: FootnoteOptions,
    en_opts: model::EndnoteOptions,
    columns: Option<u8>,
    column_rule: bool,
    page_layouts: HashMap<String, model::SectionBreak>,
    master_page_layouts: HashMap<String, String>,
    has_first_mp: bool,
    hdr_odd_text: Vec<(String, Align, bool)>,
    hdr_even_text: Vec<(String, Align, bool)>,
    hdr_first_empty: bool,
    ftr_odd_text: Vec<(String, Align, bool)>,
    ftr_even_text: Vec<(String, Align, bool)>,
    ftr_first_empty: bool,
    warnings: BTreeSet<String>,
}

fn push_warning(set: &mut BTreeSet<String>, msg: &str) {
    set.insert(msg.to_string());
}

fn parse_styles_into(xml: &str, out: &mut ParsedStyles) {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);

    let mut in_default_para = false;
    let mut cur_style_id: Option<String> = None;
    let mut cur_cell_style: Option<String> = None;
    let mut cur_col_style: Option<String> = None;
    let mut cur_table_style: Option<String> = None;
    let mut cur_tabs: Option<Vec<TabStop>> = None;
    let mut cur_mp: Option<String> = None;
    let mut cur_hf_slot: Option<&'static str> = None; // "h", "hl", "f", "fl"
    let mut cur_hf_text = String::new();
    let mut cur_hf_align = Align::Left;
    let mut cur_hf_has_pg = false;
    let mut in_hf_p = false;
    let mut hf_band_paras: Vec<(String, Align, bool)> = Vec::new();
    let mut in_page_layout = false;
    let mut cur_page_layout_name: Option<String> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attrs = attr_map(&e, &reader);
                match tag.as_str() {
                    "style:font-face" => {
                        if let Some(name) = attrs.get("style:name") {
                            let fam = attrs.get("svg:font-family").cloned().unwrap_or_default();
                            let pitch = attrs.get("style:font-pitch").cloned().unwrap_or_default();
                            out.fonts.insert(name.clone(), (fam, pitch));
                        }
                    }
                    "style:default-style" => {
                        if attrs.get("style:family").map(|s| s.as_str()) == Some("paragraph") {
                            in_default_para = true;
                        }
                    }
                    "style:style" => {
                        let fam = attrs.get("style:family").cloned().unwrap_or_default();
                        let name = attrs.get("style:name").cloned().unwrap_or_default();
                        if fam == "table-cell" {
                            out.cell_styles.entry(name.clone()).or_default();
                            cur_cell_style = Some(name);
                        } else if fam == "table-column" {
                            cur_col_style = Some(name);
                        } else if fam == "table" {
                            cur_table_style = Some(name);
                        } else if !name.is_empty() && (fam == "paragraph" || fam == "text") {
                            let def = out.styles.entry(name.clone()).or_default();
                            def.family = fam;
                            def.display_name = attrs.get("style:display-name").cloned();
                            def.parent = attrs.get("style:parent-style-name").cloned();
                            def.para.master_page_name = attrs.get("style:master-page-name").cloned();
                            if def.display_name.is_some() || !name.starts_with('P') {
                                def.is_named = true;
                                if !out.named_order.contains(&name) {
                                    out.named_order.push(name.clone());
                                }
                            }
                            cur_style_id = Some(name);
                        }
                    }
                    "style:paragraph-properties" => {
                        if in_default_para {
                            apply_para_attrs(&mut out.default_para, &attrs);
                        } else if let Some(id) = &cur_style_id {
                            if let Some(def) = out.styles.get_mut(id) {
                                apply_para_attrs(&mut def.para, &attrs);
                            }
                        }
                    }
                    "style:text-properties" => {
                        if in_default_para {
                            apply_text_attrs(&mut out.default_text, &attrs);
                        } else if let Some(id) = &cur_style_id {
                            if let Some(def) = out.styles.get_mut(id) {
                                apply_text_attrs(&mut def.text, &attrs);
                            }
                        }
                    }
                    "style:tab-stops" => {
                        cur_tabs = Some(Vec::new());
                    }
                    "style:table-cell-properties" => {
                        if let Some(cs) = &cur_cell_style {
                            if let Some(st) = out.cell_styles.get_mut(cs) {
                                if let Some(bg) = attrs.get("fo:background-color") {
                                    st.bg_color = Some(bg.clone());
                                }
                                if let Some(b) = attrs.get("fo:border") {
                                    st.has_border = Some(!b.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bt) = attrs.get("fo:border-top") {
                                    st.border_top = Some(!bt.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bl) = attrs.get("fo:border-left") {
                                    st.border_left = Some(!bl.eq_ignore_ascii_case("none"));
                                }
                                if let Some(br) = attrs.get("fo:border-right") {
                                    st.border_right = Some(!br.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bb) = attrs.get("fo:border-bottom") {
                                    if bb.to_ascii_lowercase().contains("double") {
                                        st.double_bottom = true;
                                        st.border_bottom = Some(true);
                                    } else {
                                        st.border_bottom = Some(!bb.eq_ignore_ascii_case("none"));
                                    }
                                }
                            }
                        }
                    }
                    "style:page-layout" => {
                        in_page_layout = true;
                        cur_page_layout_name = attrs.get("style:name").cloned();
                    }
                    "style:page-layout-properties" if in_page_layout => {
                        let is_primary = out.paper_w_in.is_none()
                            || cur_page_layout_name.as_deref() == Some("pm1");
                        let w = attrs.get("fo:page-width").and_then(|v| parse_length_in(v));
                        let h = attrs.get("fo:page-height").and_then(|v| parse_length_in(v));
                        let o = attrs
                            .get("style:print-orientation")
                            .map(|v| v.eq_ignore_ascii_case("landscape"));
                        let mut m = if is_primary {
                            out.margins.unwrap_or_default()
                        } else {
                            Margins::default()
                        };
                        let mut saw_m = false;
                        if let Some(v) = attrs.get("fo:margin-top").and_then(|v| parse_length_in(v)) {
                            m.top = v.clamp(0.25, 3.0);
                            saw_m = true;
                        }
                        if let Some(v) = attrs.get("fo:margin-bottom").and_then(|v| parse_length_in(v)) {
                            m.bottom = v.clamp(0.25, 3.0);
                            saw_m = true;
                        }
                        if let Some(v) = attrs.get("fo:margin-left").and_then(|v| parse_length_in(v)) {
                            m.left = v.clamp(0.25, 3.0);
                            saw_m = true;
                        }
                        if let Some(v) = attrs.get("fo:margin-right").and_then(|v| parse_length_in(v)) {
                            m.right = v.clamp(0.25, 3.0);
                            saw_m = true;
                        }
                        if is_primary {
                            if let Some(wv) = w {
                                out.paper_w_in = Some(wv);
                            }
                            if let Some(hv) = h {
                                out.paper_h_in = Some(hv);
                            }
                            if let Some(ov) = o {
                                out.landscape = Some(ov);
                            }
                            out.margins = Some(m);
                            if let Some(nf) = attrs.get("style:num-format") {
                                out.pn_style = Some(parse_odf_num_format(nf));
                            }
                        } else if let Some(pl) = &cur_page_layout_name {
                            let entry = out.page_layouts.entry(pl.clone()).or_default();
                            if let (Some(wv), Some(hv)) = (w, h) {
                                let (mn, mx) = if wv < hv { (wv, hv) } else { (hv, wv) };
                                entry.paper_size = Some(if (mn - 8.27).abs() < 0.15 && (mx - 11.69).abs() < 0.2 {
                                    PaperSize::A4
                                } else if mx > 12.5 {
                                    PaperSize::Legal
                                } else {
                                    PaperSize::Letter
                                });
                            }
                            if let Some(ov) = o {
                                entry.landscape = Some(ov);
                            }
                            if saw_m {
                                entry.margins = Some(m);
                            }
                        }
                    }
                    "style:columns" => {
                        if let Some(n) = attrs
                            .get("fo:column-count")
                            .and_then(|v| v.parse::<u32>().ok())
                        {
                            let is_primary = out.columns.is_none()
                                && cur_page_layout_name.as_deref().is_none_or(|p| p == "pm1");
                            if n > 1 && is_primary {
                                out.columns = Some(n.clamp(1, 4) as u8);
                            } else if let Some(pl) = &cur_page_layout_name {
                                if pl != "pm1" {
                                    out.page_layouts.entry(pl.clone()).or_default().columns =
                                        Some(n.clamp(1, 4) as u8);
                                }
                            }
                        }
                    }
                    "style:column-sep" => {
                        if let Some(w) = attrs
                            .get("style:width")
                            .and_then(|v| parse_length_pt(v))
                        {
                            if w > 0.05 {
                                if cur_page_layout_name.as_deref().is_none_or(|p| p == "pm1") {
                                    out.column_rule = true;
                                } else if let Some(pl) = &cur_page_layout_name {
                                    out.page_layouts.entry(pl.clone()).or_default().column_rule =
                                        Some(true);
                                }
                            }
                        }
                    }
                    "style:master-page" => {
                        let name = attrs.get("style:name").cloned().unwrap_or_default();
                        if let Some(pl) = attrs.get("style:page-layout-name") {
                            out.master_page_layouts.insert(name.clone(), pl.clone());
                        }
                        if name == "First_20_Page" || name.eq_ignore_ascii_case("First Page") {
                            out.has_first_mp = true;
                        }
                        cur_mp = Some(name);
                    }
                    "style:header" if cur_mp.is_some() => {
                        cur_hf_slot = Some("h");
                        hf_band_paras.clear();
                    }
                    "style:header-left" if cur_mp.is_some() => {
                        cur_hf_slot = Some("hl");
                        hf_band_paras.clear();
                    }
                    "style:footer" if cur_mp.is_some() => {
                        cur_hf_slot = Some("f");
                        hf_band_paras.clear();
                    }
                    "style:footer-left" if cur_mp.is_some() => {
                        cur_hf_slot = Some("fl");
                        hf_band_paras.clear();
                    }
                    "text:p" if cur_hf_slot.is_some() => {
                        in_hf_p = true;
                        cur_hf_text.clear();
                        cur_hf_has_pg = false;
                        cur_hf_align = attrs
                            .get("text:style-name")
                            .and_then(|sn| out.styles.get(sn))
                            .and_then(|s| s.para.align)
                            .unwrap_or(Align::Left);
                    }
                    "text:page-number" if in_hf_p => {
                        cur_hf_text.push_str("{page}");
                        cur_hf_has_pg = true;
                    }
                    "text:page-count" if in_hf_p => {
                        cur_hf_text.push_str("{pages}");
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attrs = attr_map(&e, &reader);
                match tag.as_str() {
                    "style:font-face" => {
                        if let Some(name) = attrs.get("style:name") {
                            let fam = attrs.get("svg:font-family").cloned().unwrap_or_default();
                            let pitch = attrs.get("style:font-pitch").cloned().unwrap_or_default();
                            out.fonts.insert(name.clone(), (fam, pitch));
                        }
                    }
                    "style:paragraph-properties" => {
                        if in_default_para {
                            apply_para_attrs(&mut out.default_para, &attrs);
                        } else if let Some(id) = &cur_style_id {
                            if let Some(def) = out.styles.get_mut(id) {
                                apply_para_attrs(&mut def.para, &attrs);
                            }
                        }
                    }
                    "style:text-properties" => {
                        if in_default_para {
                            apply_text_attrs(&mut out.default_text, &attrs);
                        } else if let Some(id) = &cur_style_id {
                            if let Some(def) = out.styles.get_mut(id) {
                                apply_text_attrs(&mut def.text, &attrs);
                            }
                        }
                    }
                    "style:tab-stop" => {
                        if let Some(tabs) = &mut cur_tabs {
                            if let Some(pos_in) =
                                attrs.get("style:position").and_then(|v| parse_length_in(v))
                            {
                                let kind = match attrs.get("style:type").map(|s| s.as_str()) {
                                    Some("center") => TabKind::Center,
                                    Some("right") => TabKind::Right,
                                    Some("char") => TabKind::Decimal,
                                    _ => TabKind::Left,
                                };
                                let leader = match attrs.get("style:leader-style").map(|s| s.as_str()) {
                                    Some("dotted") => TabLeader::Dots,
                                    Some("dashed") => TabLeader::Dashes,
                                    Some("solid") => TabLeader::Underline,
                                    _ => TabLeader::None,
                                };
                                tabs.push(TabStop {
                                    pos_in: pos_in.clamp(0.1, 14.0),
                                    kind,
                                    leader,
                                });
                            }
                        }
                    }
                    "style:table-column-properties" => {
                        if let Some(cs) = &cur_col_style {
                            if let Some(rw) = attrs.get("style:rel-column-width") {
                                let num = rw.trim_end_matches('*').parse::<f32>().ok();
                                if let Some(n) = num {
                                    out.col_widths_rel.insert(cs.clone(), (n.round() as u16).clamp(30, 400));
                                }
                            } else if let Some(cw) = attrs.get("style:column-width").and_then(|v| parse_length_in(v)) {
                                out.col_widths_rel.insert(cs.clone(), ((cw * 100.0).round() as u16).clamp(30, 400));
                            }
                        }
                    }
                    "style:table-cell-properties" => {
                        if let Some(cs) = &cur_cell_style {
                            if let Some(st) = out.cell_styles.get_mut(cs) {
                                if let Some(bg) = attrs.get("fo:background-color") {
                                    st.bg_color = Some(bg.clone());
                                }
                                if let Some(b) = attrs.get("fo:border") {
                                    st.has_border = Some(!b.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bt) = attrs.get("fo:border-top") {
                                    st.border_top = Some(!bt.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bl) = attrs.get("fo:border-left") {
                                    st.border_left = Some(!bl.eq_ignore_ascii_case("none"));
                                }
                                if let Some(br) = attrs.get("fo:border-right") {
                                    st.border_right = Some(!br.eq_ignore_ascii_case("none"));
                                }
                                if let Some(bb) = attrs.get("fo:border-bottom") {
                                    if bb.to_ascii_lowercase().contains("double") {
                                        st.double_bottom = true;
                                        st.border_bottom = Some(true);
                                    } else {
                                        st.border_bottom = Some(!bb.eq_ignore_ascii_case("none"));
                                    }
                                }
                            }
                        }
                    }
                    "style:table-properties" => {
                        if let Some(ts) = &cur_table_style {
                            if attrs.get("fo:border").is_some_and(|b| b.eq_ignore_ascii_case("none")) {
                                out.table_borders.insert(ts.clone(), false);
                            }
                        }
                    }
                    "style:page-layout-properties" if in_page_layout => {
                        if let Some(w) = attrs.get("fo:page-width").and_then(|v| parse_length_in(v)) {
                            out.paper_w_in = Some(w);
                        }
                        if let Some(h) = attrs.get("fo:page-height").and_then(|v| parse_length_in(v)) {
                            out.paper_h_in = Some(h);
                        }
                        if let Some(o) = attrs.get("style:print-orientation") {
                            out.landscape = Some(o.eq_ignore_ascii_case("landscape"));
                        }
                        let mut m = out.margins.unwrap_or_default();
                        if let Some(v) = attrs.get("fo:margin-top").and_then(|v| parse_length_in(v)) {
                            m.top = v.clamp(0.25, 3.0);
                        }
                        if let Some(v) = attrs.get("fo:margin-bottom").and_then(|v| parse_length_in(v)) {
                            m.bottom = v.clamp(0.25, 3.0);
                        }
                        if let Some(v) = attrs.get("fo:margin-left").and_then(|v| parse_length_in(v)) {
                            m.left = v.clamp(0.25, 3.0);
                        }
                        if let Some(v) = attrs.get("fo:margin-right").and_then(|v| parse_length_in(v)) {
                            m.right = v.clamp(0.25, 3.0);
                        }
                        out.margins = Some(m);
                        if let Some(nf) = attrs.get("style:num-format") {
                            out.pn_style = Some(parse_odf_num_format(nf));
                        }
                    }
                    "style:footnote-sep" if in_page_layout => {
                        let line = attrs.get("style:line-style").map(|s| s.as_str()).unwrap_or("solid");
                        let rel = attrs
                            .get("style:rel-width")
                            .and_then(|v| v.trim_end_matches('%').parse::<f32>().ok())
                            .unwrap_or(25.0);
                        out.fn_opts.rule = if line.eq_ignore_ascii_case("none") || rel <= 0.1 {
                            FootnoteRule::None
                        } else if rel >= 80.0 {
                            FootnoteRule::Full
                        } else {
                            FootnoteRule::Short
                        };
                    }
                    "style:columns" => {
                        if let Some(n) = attrs
                            .get("fo:column-count")
                            .and_then(|v| v.parse::<u32>().ok())
                        {
                            if n > 1 {
                                out.columns = Some(n.clamp(1, 4) as u8);
                            }
                        }
                    }
                    "style:column-sep" => {
                        if let Some(w) = attrs
                            .get("style:width")
                            .and_then(|v| parse_length_pt(v))
                        {
                            if w > 0.05 {
                                out.column_rule = true;
                            }
                        }
                    }
                    "text:notes-configuration" => {
                        let cls = attrs.get("text:note-class").map(|s| s.as_str());
                        if cls == Some("footnote") {
                            if let Some(nf) = attrs.get("style:num-format") {
                                out.fn_opts.style = parse_odf_num_format(nf);
                            }
                            if let Some(sv) = attrs
                                .get("text:start-value")
                                .and_then(|v| v.parse::<u32>().ok())
                            {
                                out.fn_opts.start_num = sv.saturating_add(1).clamp(1, 9999);
                            }
                            if let Some(at) = attrs.get("text:start-numbering-at") {
                                out.fn_opts.restart_each_page = at.eq_ignore_ascii_case("page");
                            }
                        } else if cls == Some("endnote") {
                            if let Some(nf) = attrs.get("style:num-format") {
                                out.en_opts.style = parse_odf_num_format(nf);
                            }
                            if let Some(sv) = attrs
                                .get("text:start-value")
                                .and_then(|v| v.parse::<u32>().ok())
                            {
                                out.en_opts.start_num = sv.saturating_add(1).clamp(1, 9999);
                            }
                        }
                    }
                    "text:page-number" if in_hf_p => {
                        cur_hf_text.push_str("{page}");
                        cur_hf_has_pg = true;
                    }
                    "text:page-count" if in_hf_p => {
                        cur_hf_text.push_str("{pages}");
                    }
                    "text:s" if in_hf_p => {
                        let cnt = attrs
                            .get("text:c")
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(1);
                        for _ in 0..cnt {
                            cur_hf_text.push(' ');
                        }
                    }
                    "text:tab" if in_hf_p => cur_hf_text.push('\t'),
                    _ => {}
                }
            }
            Ok(Event::Text(e)) if in_hf_p => {
                if let Ok(t) = e.xml10_content() {
                    cur_hf_text.push_str(&t);
                }
            }
            Ok(Event::GeneralRef(e)) if in_hf_p => {
                if let Ok(r) = e.decode() {
                    if let Some(ch) = resolve_xml_ref(&r) {
                        cur_hf_text.push_str(&ch);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                match tag.as_str() {
                    "style:default-style" => in_default_para = false,
                    "style:style" => {
                        cur_style_id = None;
                        cur_cell_style = None;
                        cur_col_style = None;
                        cur_table_style = None;
                    }
                    "style:tab-stops" => {
                        if let Some(tabs) = cur_tabs.take() {
                            if in_default_para {
                                out.default_para.tab_stops = Some(tabs);
                            } else if let Some(id) = &cur_style_id {
                                if let Some(def) = out.styles.get_mut(id) {
                                    def.para.tab_stops = Some(tabs);
                                }
                            }
                        }
                    }
                    "style:page-layout" => {
                        in_page_layout = false;
                        cur_page_layout_name = None;
                    }
                    "text:p" if in_hf_p => {
                        in_hf_p = false;
                        if !cur_hf_text.trim().is_empty() {
                            hf_band_paras.push((
                                std::mem::take(&mut cur_hf_text),
                                cur_hf_align,
                                cur_hf_has_pg,
                            ));
                        }
                    }
                    "style:header" | "style:header-left" | "style:footer" | "style:footer-left" => {
                        let is_first = cur_mp
                            .as_deref()
                            .is_some_and(|n| n == "First_20_Page" || n.eq_ignore_ascii_case("First Page"));
                        if let Some(slot) = cur_hf_slot.take() {
                            let items = std::mem::take(&mut hf_band_paras);
                            if is_first {
                                if slot == "h" && items.is_empty() {
                                    out.hdr_first_empty = true;
                                } else if slot == "f" && items.is_empty() {
                                    out.ftr_first_empty = true;
                                }
                            } else {
                                match slot {
                                    "h" => out.hdr_odd_text = items,
                                    "hl" => out.hdr_even_text = items,
                                    "f" => out.ftr_odd_text = items,
                                    "fl" => out.ftr_even_text = items,
                                    _ => {}
                                }
                            }
                        }
                    }
                    "style:master-page" => cur_mp = None,
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
}

fn resolve_style_chain(
    name: &str,
    styles: &HashMap<String, RawStyleDef>,
    fonts: &HashMap<String, (String, String)>,
    base_text: &RawTextProps,
    base_para: &RawParaProps,
) -> (Style, RawParaProps, Option<String>) {
    let mut chain: Vec<&RawStyleDef> = Vec::new();
    let mut cur = Some(name);
    let mut named_parent: Option<String> = None;
    let mut guard = 0;
    while let Some(id) = cur {
        if guard > 16 {
            break;
        }
        guard += 1;
        let Some(def) = styles.get(id) else {
            break;
        };
        if named_parent.is_none() && def.is_named && id != "Standard" {
            let label = def
                .display_name
                .clone()
                .unwrap_or_else(|| decode_style_id(id));
            if label != "Standard" {
                named_parent = Some(label);
            }
        }
        chain.push(def);
        cur = def.parent.as_deref();
    }
    chain.reverse();

    let mut tp = base_text.clone();
    let mut pp = base_para.clone();
    for def in chain {
        if def.text.font.is_some() {
            tp.font = def.text.font.clone();
        }
        if def.text.size_pt.is_some() {
            tp.size_pt = def.text.size_pt;
        }
        if def.text.bold.is_some() {
            tp.bold = def.text.bold;
        }
        if def.text.italic.is_some() {
            tp.italic = def.text.italic;
        }
        if def.text.underline.is_some() {
            tp.underline = def.text.underline;
        }
        if def.text.double_underline.is_some() {
            tp.double_underline = def.text.double_underline;
        }
        if def.text.strikeout.is_some() {
            tp.strikeout = def.text.strikeout;
        }
        if def.text.small_caps.is_some() {
            tp.small_caps = def.text.small_caps;
        }
        if def.text.superscript.is_some() {
            tp.superscript = def.text.superscript;
        }
        if def.text.subscript.is_some() {
            tp.subscript = def.text.subscript;
        }
        if def.text.redline.is_some() {
            tp.redline = def.text.redline;
        }
        if def.text.color.is_some() {
            tp.color = def.text.color;
        }
        if def.para.align.is_some() {
            pp.align = def.para.align;
        }
        if def.para.margin_left_in.is_some() {
            pp.margin_left_in = def.para.margin_left_in;
        }
        if def.para.margin_right_in.is_some() {
            pp.margin_right_in = def.para.margin_right_in;
        }
        if def.para.text_indent_in.is_some() {
            pp.text_indent_in = def.para.text_indent_in;
        }
        if def.para.margin_bottom_pt.is_some() {
            pp.margin_bottom_pt = def.para.margin_bottom_pt;
        }
        if def.para.line_height_pct.is_some() {
            pp.line_height_pct = def.para.line_height_pct;
        }
        if def.para.break_before_page.is_some() {
            pp.break_before_page = def.para.break_before_page;
        }
        if def.para.keep_together.is_some() {
            pp.keep_together = def.para.keep_together;
        }
        if def.para.keep_with_next.is_some() {
            pp.keep_with_next = def.para.keep_with_next;
        }
        if def.para.hyphenate.is_some() {
            pp.hyphenate = def.para.hyphenate;
        }
        if def.para.master_page_name.is_some() {
            pp.master_page_name = def.para.master_page_name.clone();
        }
        if def.para.page_number_start.is_some() {
            pp.page_number_start = def.para.page_number_start;
        }
        if def.para.border_bottom_solid {
            pp.border_bottom_solid = true;
        }
    }

    let style = Style {
        bold: tp.bold.unwrap_or(false),
        underline: tp.underline.unwrap_or(false),
        double_underline: tp.double_underline.unwrap_or(false),
        italic: tp.italic.unwrap_or(false),
        superscript: tp.superscript.unwrap_or(false),
        subscript: tp.subscript.unwrap_or(false),
        strikeout: tp.strikeout.unwrap_or(false),
        small_caps: tp.small_caps.unwrap_or(false),
        redline: tp.redline.unwrap_or(false),
        color: tp.color.unwrap_or(model::PrintColor::Default),
        font: tp.font.as_deref().and_then(|f| odf_font_to_urw(f, fonts)),
        size: tp.size_pt.map(|s| s.round().clamp(4.0, 96.0) as u8),
    };
    (style, pp, named_parent)
}

fn overlay_text_style(base: Style, tp: &RawTextProps, fonts: &HashMap<String, (String, String)>) -> Style {
    let mut s = base;
    if let Some(f) = tp.font.as_deref().and_then(|f| odf_font_to_urw(f, fonts)) {
        s.font = Some(f);
    }
    if let Some(sz) = tp.size_pt {
        s.size = Some(sz.round().clamp(4.0, 96.0) as u8);
    }
    if let Some(b) = tp.bold {
        s.bold = b;
    }
    if let Some(i) = tp.italic {
        s.italic = i;
    }
    if let Some(u) = tp.underline {
        s.underline = u;
    }
    if let Some(du) = tp.double_underline {
        s.double_underline = du;
    }
    if let Some(k) = tp.strikeout {
        s.strikeout = k;
    }
    if let Some(m) = tp.small_caps {
        s.small_caps = m;
    }
    if let Some(sup) = tp.superscript {
        s.superscript = sup;
    }
    if let Some(sub) = tp.subscript {
        s.subscript = sub;
    }
    if let Some(r) = tp.redline {
        s.redline = r;
    }
    if let Some(c) = tp.color {
        s.color = c;
    }
    s
}

fn parse_meta_hf(s: &str) -> Option<HeaderFooter> {
    let mut parts = s.splitn(3, '|');
    let pages = HeaderFooterPages::from_code(parts.next()?)?;
    let align = align_from_short(parts.next()?);
    let text = parts.next()?.to_string();
    Some(HeaderFooter { text, align, pages })
}

pub fn import_odt(name: &str, bytes: &[u8]) -> Result<OdtImport, String> {
    let zip = read_zip(bytes)?;
    let content_bytes = zip
        .get("content.xml")
        .ok_or_else(|| "Invalid ODT file: missing content.xml".to_string())?;
    let content_xml = String::from_utf8_lossy(content_bytes).into_owned();

    let meta = zip
        .get("meta.xml")
        .map(|b| parse_meta_xml(&String::from_utf8_lossy(b)))
        .unwrap_or_default();
    let is_docperfect = meta.generator == "DocPerfect";

    let mut st = ParsedStyles::default();
    if let Some(sb) = zip.get("styles.xml") {
        parse_styles_into(&String::from_utf8_lossy(sb), &mut st);
    }
    // Parse automatic styles and font declarations from content.xml too.
    parse_styles_into(&content_xml, &mut st);

    let mut doc = Doc::new(name);
    doc.paras.clear();
    if let Some(f) = st
        .default_text
        .font
        .as_deref()
        .and_then(|f| odf_font_to_urw(f, &st.fonts))
    {
        doc.base_font = f;
    }
    if let Some(sz) = st.default_text.size_pt {
        doc.base_size = sz.round().clamp(6.0, 72.0) as u8;
    }
    if let Some(lh) = st.default_para.line_height_pct {
        doc.spacing = match lh {
            0..=125 => 100,
            126..=175 => 150,
            _ => 200,
        };
    }
    if let Some(tabs) = st.default_para.tab_stops.clone() {
        doc.tab_stops = tabs;
    }
    if let (Some(pw), Some(ph)) = (st.paper_w_in, st.paper_h_in) {
        let (min_d, max_d) = (pw.min(ph), pw.max(ph));
        doc.landscape = st.landscape.unwrap_or(pw > ph);
        doc.paper_size = if (max_d - 14.0).abs() < 0.4 {
            PaperSize::Legal
        } else if (min_d - 8.27).abs() < 0.3 && (max_d - 11.69).abs() < 0.3 {
            PaperSize::A4
        } else {
            PaperSize::Letter
        };
    }
    if let Some(m) = st.margins {
        doc.margins = m;
    }
    doc.footnote_opts = st.fn_opts.clone();
    if let Some(ps) = st.pn_style {
        doc.page_numbering.style = ps;
    }

    // Build named styles list (keeping defaults if none present).
    if is_docperfect {
        let mut loaded_styles = Vec::new();
        for id in &st.named_order {
            if id == "Standard" {
                continue;
            }
            if let Some(def) = st.styles.get(id) {
                if def.family != "paragraph" {
                    continue;
                }
                let disp = def
                    .display_name
                    .clone()
                    .unwrap_or_else(|| decode_style_id(id));
                let font = def
                    .text
                    .font
                    .as_deref()
                    .and_then(|f| odf_font_to_urw(f, &st.fonts));
                let space_after = def.para.margin_bottom_pt.and_then(|pt| {
                    let q = (pt / (doc.base_size as f32 * 0.3)).round() as u8;
                    (q > 0).then_some(q)
                });
                let indent = def.para.margin_left_in.and_then(|inch| {
                    let c = (inch * 10.0).round() as u16;
                    (c > 0).then_some(c)
                });
                loaded_styles.push(DocStyle {
                    name: disp,
                    font,
                    size: def.text.size_pt.map(|s| s.round().clamp(4.0, 96.0) as u8),
                    bold: def.text.bold.unwrap_or(false),
                    underline: def.text.underline.unwrap_or(false),
                    double_underline: def.text.double_underline.unwrap_or(false),
                    italic: def.text.italic.unwrap_or(false),
                    small_caps: def.text.small_caps.unwrap_or(false),
                    strikeout: def.text.strikeout.unwrap_or(false),
                    redline: def.text.redline.unwrap_or(false),
                    color: def.text.color.unwrap_or(model::PrintColor::Default),
                    align: def.para.align,
                    indent,
                    space_after,
                    page_break_before: def.para.break_before_page.unwrap_or(false),
                });
            }
        }
        if !loaded_styles.is_empty() {
            doc.styles = loaded_styles;
        }
    } else {
        // For foreign ODTs, merge custom named paragraph styles on top of defaults.
        for id in &st.named_order {
            if id == "Standard" {
                continue;
            }
            if let Some(def) = st.styles.get(id) {
                if def.family != "paragraph" {
                    continue;
                }
                let disp = def
                    .display_name
                    .clone()
                    .unwrap_or_else(|| decode_style_id(id));
                if doc.find_style(&disp).is_none() && (def.text.bold == Some(true) || def.text.size_pt.is_some()) {
                    let font = def
                        .text
                        .font
                        .as_deref()
                        .and_then(|f| odf_font_to_urw(f, &st.fonts));
                    doc.styles.push(DocStyle {
                        name: disp,
                        font,
                        size: def.text.size_pt.map(|s| s.round().clamp(4.0, 96.0) as u8),
                        bold: def.text.bold.unwrap_or(false),
                        underline: def.text.underline.unwrap_or(false),
                        double_underline: def.text.double_underline.unwrap_or(false),
                        italic: def.text.italic.unwrap_or(false),
                        small_caps: def.text.small_caps.unwrap_or(false),
                        strikeout: def.text.strikeout.unwrap_or(false),
                        redline: def.text.redline.unwrap_or(false),
                        color: def.text.color.unwrap_or(model::PrintColor::Default),
                        align: def.para.align,
                        indent: def.para.margin_left_in.and_then(|i| {
                            let c = (i * 10.0).round() as u16;
                            (c > 0).then_some(c)
                        }),
                        space_after: None,
                        page_break_before: def.para.break_before_page.unwrap_or(false),
                    });
                }
            }
        }
    }

    // Headers / Footers / Page Numbers from master pages (foreign fallback).
    if !is_docperfect {
        if let Some((txt, align, _)) = st.hdr_odd_text.first() {
            doc.header_a = HeaderFooter {
                text: txt.clone(),
                align: *align,
                pages: if st.hdr_even_text.is_empty() {
                    HeaderFooterPages::Every
                } else {
                    HeaderFooterPages::Odd
                },
            };
        }
        if let Some((txt, align, _)) = st.hdr_even_text.first() {
            doc.header_b = HeaderFooter {
                text: txt.clone(),
                align: *align,
                pages: HeaderFooterPages::Even,
            };
        }
        if let Some((txt, align, has_pg)) = st.ftr_odd_text.first() {
            if *has_pg && txt.trim() == "{page}" {
                doc.page_numbering.position = match align {
                    Align::Left => PageNumPos::BottomLeft,
                    Align::Right => PageNumPos::BottomRight,
                    _ => PageNumPos::BottomCenter,
                };
            } else {
                doc.footer_a = HeaderFooter {
                    text: txt.clone(),
                    align: *align,
                    pages: if st.ftr_even_text.is_empty() {
                        HeaderFooterPages::Every
                    } else {
                        HeaderFooterPages::Odd
                    },
                };
            }
        }
        if st.hdr_first_empty {
            doc.suppress_header_first = true;
        }
        if st.ftr_first_empty {
            doc.suppress_footer_first = true;
        }
    }

    if doc.columns == 1 {
        if let Some(n) = st.columns {
            doc.columns = n.clamp(1, 4);
        }
    }
    if st.column_rule {
        doc.column_rule = true;
    }
    if st.default_para.hyphenate == Some(true) {
        doc.hyphenation = true;
    }
    doc.endnote_opts = st.en_opts.clone();

    // Restore exact DocPerfect metadata if written by DocPerfect itself.
    if is_docperfect {
        if let Some(pgn) = meta.dp_meta.get("docperfect:pgnum") {
            let mut parts = pgn.splitn(5, '|');
            if let Some(pos) = parts.next().and_then(PageNumPos::from_code) {
                doc.page_numbering.position = pos;
            }
            if let Some(sty) = parts.next().and_then(PageNumStyle::from_code) {
                doc.page_numbering.style = sty;
            }
            if let Some(start) = parts.next().and_then(|v| v.parse::<u32>().ok()) {
                doc.page_numbering.start_num = start.clamp(1, 9999);
            }
            if let Some(sup) = parts.next() {
                doc.page_numbering.suppress_first = sup == "1";
            }
            if let Some(fmt) = parts.next() {
                doc.page_numbering.format = fmt.to_string();
            }
        }
        if let Some(sup) = meta.dp_meta.get("docperfect:sup") {
            if let Some((sh, sf)) = sup.split_once(':') {
                doc.suppress_header_first = sh == "1";
                doc.suppress_footer_first = sf == "1";
            }
        }
        if let Some(hf) = meta.dp_meta.get("docperfect:hdr_a").and_then(|s| parse_meta_hf(s)) {
            doc.header_a = hf;
        }
        if let Some(hf) = meta.dp_meta.get("docperfect:hdr_b").and_then(|s| parse_meta_hf(s)) {
            doc.header_b = hf;
        }
        if let Some(hf) = meta.dp_meta.get("docperfect:ftr_a").and_then(|s| parse_meta_hf(s)) {
            doc.footer_a = hf;
        }
        if let Some(hf) = meta.dp_meta.get("docperfect:ftr_b").and_then(|s| parse_meta_hf(s)) {
            doc.footer_b = hf;
        }
        if meta.dp_meta.get("docperfect:tabs").map(|s| s.as_str()) == Some("none") {
            doc.tab_stops.clear();
        }
        if let Some(c) = meta.dp_meta.get("docperfect:columns") {
            let mut parts = c.split('|');
            if let Some(n) = parts.next().and_then(|v| v.parse::<u8>().ok()) {
                doc.columns = n.clamp(1, 4);
            }
            if let Some(r) = parts.next() {
                doc.column_rule = r == "1";
            }
        }
        if meta.dp_meta.get("docperfect:hyphen").map(|s| s.as_str()) == Some("1") {
            doc.hyphenation = true;
        }
        if let Some(eo) = meta.dp_meta.get("docperfect:enopt") {
            let mut parts = eo.splitn(4, '|');
            if let Some(start) = parts.next().and_then(|v| v.parse::<u32>().ok()) {
                doc.endnote_opts.start_num = start.clamp(1, 9999);
            }
            if let Some(sty) = parts.next().and_then(PageNumStyle::from_code) {
                doc.endnote_opts.style = sty;
            }
            if let Some(np) = parts.next() {
                doc.endnote_opts.new_page = np == "1";
            }
            if let Some(h) = parts.next() {
                doc.endnote_opts.heading = h.to_string();
            }
        }
    }

    // Parse <office:body><office:text>
    let mut reader = Reader::from_str(&content_xml);
    reader.config_mut().trim_text(false);
    let mut in_body = false;
    let mut list_depth = 0usize;
    let mut skip_depth = 0usize;
    let mut cur_para: Option<Para> = None;
    let mut style_stack: Vec<Style> = Vec::new();
    let mut in_note_citation = false;
    let mut in_note_body = false;
    let mut cur_note_id: Option<u32> = None;
    let mut cur_note_is_endnote = false;
    let mut cur_note_text = String::new();
    let mut cur_note_first_p = true;

    struct TableBuilder {
        col_widths: Vec<u16>,
        rows: Vec<Vec<TableCell>>,
        borders: bool,
        header_rule: bool,
        header_shade: bool,
        saw_any_border: bool,
        saw_any_side_border: bool,
        in_header_rows: bool,
        cur_row: Option<Vec<TableCell>>,
        cur_cell: Option<TableCell>,
        cur_cell_first_p: bool,
        cur_cell_style: String,
    }
    let mut tbl_stack: Option<TableBuilder> = None;
    let mut first_para_seen = false;

    let push_ch = |ch: Ch,
                   in_note_body: bool,
                   cur_note_text: &mut String,
                   tbl: &mut Option<TableBuilder>,
                   cur_para: &mut Option<Para>| {
        if in_note_body {
            if model::footnote_id_of(ch.c).is_none() {
                cur_note_text.push(ch.c);
            }
        } else if let Some(tb) = tbl.as_mut() {
            if let Some(cell) = tb.cur_cell.as_mut() {
                cell.chars.push(ch);
            }
        } else if let Some(p) = cur_para.as_mut() {
            p.chars.push(ch);
        }
    };

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attrs = attr_map(&e, &reader);
                if skip_depth > 0 {
                    skip_depth += 1;
                    continue;
                }
                if tag == "office:text" {
                    in_body = true;
                    continue;
                }
                if !in_body {
                    continue;
                }
                match tag.as_str() {
                    "office:annotation" => {
                        push_warning(&mut st.warnings, "comments");
                        skip_depth = 1;
                    }
                    "text:tracked-changes" => {
                        push_warning(&mut st.warnings, "tracked changes");
                        skip_depth = 1;
                    }
                    "draw:frame" | "draw:custom-shape" => {
                        push_warning(&mut st.warnings, "images/graphics");
                        skip_depth = 1;
                    }
                    "text:list" => list_depth += 1,
                    "table:table" => {
                        let tstyle = attrs.get("table:style-name").cloned().unwrap_or_default();
                        let borders = st.table_borders.get(&tstyle).copied().unwrap_or(true);
                        tbl_stack = Some(TableBuilder {
                            col_widths: Vec::new(),
                            rows: Vec::new(),
                            borders,
                            header_rule: false,
                            header_shade: false,
                            saw_any_border: false,
                            saw_any_side_border: false,
                            in_header_rows: false,
                            cur_row: None,
                            cur_cell: None,
                            cur_cell_first_p: true,
                            cur_cell_style: String::new(),
                        });
                    }
                    "table:table-column" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            let rep = attrs
                                .get("table:number-columns-repeated")
                                .and_then(|v| v.parse::<usize>().ok())
                                .unwrap_or(1)
                                .min(10);
                            let wt = attrs
                                .get("table:style-name")
                                .and_then(|cs| st.col_widths_rel.get(cs).copied())
                                .unwrap_or(100);
                            for _ in 0..rep {
                                if tb.col_widths.len() < 10 {
                                    tb.col_widths.push(wt);
                                }
                            }
                        }
                    }
                    "table:table-header-rows" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            tb.in_header_rows = true;
                            tb.header_rule = true;
                        }
                    }
                    "table:table-row" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            tb.cur_row = Some(Vec::new());
                        }
                    }
                    "table:table-cell" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            if attrs
                                .get("table:number-columns-spanned")
                                .and_then(|v| v.parse::<u32>().ok())
                                .is_some_and(|n| n > 1)
                                || attrs
                                    .get("table:number-rows-spanned")
                                    .and_then(|v| v.parse::<u32>().ok())
                                    .is_some_and(|n| n > 1)
                            {
                                push_warning(&mut st.warnings, "merged table cells");
                            }
                            let cstyle = attrs.get("table:style-name").cloned().unwrap_or_default();
                            let mut cell = TableCell::default();
                            if let Some(cs) = st.cell_styles.get(&cstyle) {
                                let has_any = cs.has_border == Some(true)
                                    || cs.border_top == Some(true)
                                    || cs.border_bottom == Some(true)
                                    || cs.border_left == Some(true)
                                    || cs.border_right == Some(true);
                                if has_any {
                                    tb.saw_any_border = true;
                                }
                                if cs.border_left == Some(true)
                                    || cs.border_right == Some(true)
                                    || cs.has_border == Some(true)
                                {
                                    tb.saw_any_side_border = true;
                                }
                                if cs.double_bottom {
                                    tb.header_rule = true;
                                }
                                if cs.border_top == Some(true) {
                                    cell.top_rule = true;
                                }
                                if cs.border_bottom == Some(true) {
                                    cell.bottom_rule = true;
                                }
                                if let Some(bg) = cs.bg_color.as_deref() {
                                    let bgl = bg.trim().to_ascii_lowercase();
                                    if !bgl.is_empty() && bgl != "transparent" && bgl != "#ffffff" {
                                        if tb.in_header_rows || tb.rows.is_empty() {
                                            tb.header_shade = true;
                                        } else {
                                            cell.shade = true;
                                        }
                                    }
                                }
                            }
                            tb.cur_cell = Some(cell);
                            tb.cur_cell_first_p = true;
                            tb.cur_cell_style = cstyle;
                        }
                    }
                    "text:p" | "text:h" => {
                        if in_note_body {
                            if !cur_note_first_p {
                                cur_note_text.push('\n');
                            }
                            cur_note_first_p = false;
                            continue;
                        }
                        if let Some(tb) = tbl_stack.as_mut() {
                            if let Some(cell) = tb.cur_cell.as_mut() {
                                if !tb.cur_cell_first_p {
                                    cell.chars.push(Ch {
                                        c: '\n',
                                        style: Style::default(),
                                    });
                                } else if let Some(sn) = attrs.get("text:style-name") {
                                    let (_, pp, _) = resolve_style_chain(
                                        sn,
                                        &st.styles,
                                        &st.fonts,
                                        &RawTextProps::default(),
                                        &RawParaProps::default(),
                                    );
                                    if let Some(a) = pp.align {
                                        cell.align = a;
                                    }
                                }
                                tb.cur_cell_first_p = false;
                                style_stack.push(Style::default());
                                continue;
                            }
                        }
                        let mut p = Para::default();
                        if let Some(sn) = attrs.get("text:style-name") {
                            let (p_style, pp, named) = resolve_style_chain(
                                sn,
                                &st.styles,
                                &st.fonts,
                                &RawTextProps::default(),
                                &RawParaProps::default(),
                            );
                            if !first_para_seen {
                                if let Some(pn_s) = pp.page_number_start {
                                    doc.page_numbering.start_num = pn_s;
                                }
                            }
                            // Keep named style if present in doc.styles; otherwise keep resolved inline style.
                            if let Some(nm) = named {
                                if doc.find_style(&nm).is_some() {
                                    p.style_name = Some(nm);
                                }
                            }
                            let eff_style_align = p
                                .style_name
                                .as_deref()
                                .and_then(|n| doc.find_style(n))
                                .and_then(|s| s.align);
                            if let Some(a) = pp.align {
                                if eff_style_align != Some(a) || !is_docperfect {
                                    p.align = a;
                                }
                            }
                            let eff_style_ind = p
                                .style_name
                                .as_deref()
                                .and_then(|n| doc.find_style(n))
                                .and_then(|s| s.indent)
                                .unwrap_or(0);
                            if let Some(ml) = pp.margin_left_in {
                                let ti = pp.text_indent_in.unwrap_or(0.0);
                                if ti < -0.02 {
                                    let base_c = ((ml + ti).max(0.0) * 10.0).round() as u16;
                                    let hang_c = ((-ti) * 10.0).round() as u16;
                                    if base_c != eff_style_ind {
                                        p.indent = base_c;
                                    }
                                    p.hanging = hang_c;
                                } else {
                                    let c = (ml.max(0.0) * 10.0).round() as u16;
                                    if c != eff_style_ind {
                                        p.indent = c;
                                    }
                                }
                            }
                            if let Some(mr) = pp.margin_right_in {
                                p.right_indent = (mr.max(0.0) * 10.0).round() as u16;
                            }
                            if pp.keep_together == Some(true) {
                                p.keep_together = true;
                            }
                            if pp.keep_with_next == Some(true) {
                                p.keep_with_next = true;
                            }
                            if !is_docperfect {
                                if let Some(mp) = &pp.master_page_name {
                                    if mp != "Standard" && mp != "First_20_Page" {
                                        if let Some(pl) = st.master_page_layouts.get(mp) {
                                            if let Some(sec) = st.page_layouts.get(pl) {
                                                if !sec.is_empty() {
                                                    p.section = Some(sec.clone());
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(mb) = pp.margin_bottom_pt {
                                let eff_sp = p
                                    .style_name
                                    .as_deref()
                                    .and_then(|n| doc.find_style(n))
                                    .and_then(|s| s.space_after)
                                    .unwrap_or(0);
                                let q = (mb / (doc.base_size as f32 * 0.3)).round() as u8;
                                if q != eff_sp && is_docperfect {
                                    p.space_after = q;
                                } else if !is_docperfect && q > 0 {
                                    p.space_after = q.min(16);
                                }
                            }
                            if pp.break_before_page == Some(true) {
                                let eff_brk = p
                                    .style_name
                                    .as_deref()
                                    .and_then(|n| doc.find_style(n))
                                    .is_some_and(|s| s.page_break_before);
                                if !eff_brk {
                                    p.page_break = true;
                                }
                            }
                            if sn == "P_HRule" || pp.border_bottom_solid {
                                p.hrule = true;
                            }
                            let _ = p_style;
                        }
                        if list_depth > 0 {
                            let indent = (list_depth as u16 * 3).min(24);
                            p.indent = p.indent.max(indent);
                            p.hanging = p.hanging.max(2);
                            for ch in "• ".chars() {
                                p.chars.push(Ch {
                                    c: ch,
                                    style: Style::default(),
                                });
                            }
                        }
                        first_para_seen = true;
                        style_stack.push(Style::default());
                        cur_para = Some(p);
                    }
                    "text:span" => {
                        let base = style_stack.last().copied().unwrap_or_default();
                        let next = if let Some(sn) = attrs.get("text:style-name") {
                            if let Some(def) = st.styles.get(sn) {
                                overlay_text_style(base, &def.text, &st.fonts)
                            } else {
                                base
                            }
                        } else {
                            base
                        };
                        style_stack.push(next);
                    }
                    "text:a" => {
                        let mut next = style_stack.last().copied().unwrap_or_default();
                        next.underline = true;
                        style_stack.push(next);
                    }
                    "text:note" => {
                        let is_en = attrs
                            .get("text:note-class")
                            .is_some_and(|c| c.eq_ignore_ascii_case("endnote"));
                        cur_note_is_endnote = is_en;
                        if is_en {
                            let id = doc.next_endnote_id.clamp(1, model::ENDNOTE_PUA_MAX - model::ENDNOTE_PUA_BASE);
                            doc.next_endnote_id = id.saturating_add(1).min(model::ENDNOTE_PUA_MAX - model::ENDNOTE_PUA_BASE);
                            cur_note_id = Some(id);
                        } else {
                            let id = doc.next_footnote_id.clamp(1, model::FOOTNOTE_PUA_MAX - model::FOOTNOTE_PUA_BASE);
                            doc.next_footnote_id = id.saturating_add(1).min(model::FOOTNOTE_PUA_MAX - model::FOOTNOTE_PUA_BASE);
                            cur_note_id = Some(id);
                        }
                        cur_note_text.clear();
                        cur_note_first_p = true;
                    }
                    "text:note-citation" => in_note_citation = true,
                    "text:note-body" => in_note_body = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                if skip_depth > 0 || !in_body || in_note_citation {
                    continue;
                }
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                let attrs = attr_map(&e, &reader);
                let cur_style = style_stack.last().copied().unwrap_or_default();
                match tag.as_str() {
                    "draw:image" | "draw:frame" => push_warning(&mut st.warnings, "images/graphics"),
                    "text:s" => {
                        let cnt = attrs
                            .get("text:c")
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(1)
                            .min(120);
                        for _ in 0..cnt {
                            push_ch(
                                Ch { c: ' ', style: cur_style },
                                in_note_body,
                                &mut cur_note_text,
                                &mut tbl_stack,
                                &mut cur_para,
                            );
                        }
                    }
                    "text:tab" => push_ch(
                        Ch { c: '\t', style: cur_style },
                        in_note_body,
                        &mut cur_note_text,
                        &mut tbl_stack,
                        &mut cur_para,
                    ),
                    "text:soft-hyphen" => push_ch(
                        Ch { c: '\u{00AD}', style: cur_style },
                        in_note_body,
                        &mut cur_note_text,
                        &mut tbl_stack,
                        &mut cur_para,
                    ),
                    "text:line-break" => {
                        if tbl_stack.is_some() || in_note_body {
                            push_ch(
                                Ch { c: '\n', style: cur_style },
                                in_note_body,
                                &mut cur_note_text,
                                &mut tbl_stack,
                                &mut cur_para,
                            );
                        } else {
                            push_ch(
                                Ch { c: ' ', style: cur_style },
                                in_note_body,
                                &mut cur_note_text,
                                &mut tbl_stack,
                                &mut cur_para,
                            );
                        }
                    }
                    "text:p" | "text:h" => {
                        if !in_note_body && tbl_stack.is_none() {
                            let mut p = Para::default();
                            if let Some(sn) = attrs.get("text:style-name") {
                                let (_, pp, _) = resolve_style_chain(
                                    sn,
                                    &st.styles,
                                    &st.fonts,
                                    &RawTextProps::default(),
                                    &RawParaProps::default(),
                                );
                                if sn == "P_HRule" || pp.border_bottom_solid {
                                    p.hrule = true;
                                }
                                if pp.break_before_page == Some(true) {
                                    p.page_break = true;
                                }
                            }
                            doc.paras.push(p);
                        }
                    }
                    "table:table-column" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            let rep = attrs
                                .get("table:number-columns-repeated")
                                .and_then(|v| v.parse::<usize>().ok())
                                .unwrap_or(1)
                                .min(10);
                            let wt = attrs
                                .get("table:style-name")
                                .and_then(|cs| st.col_widths_rel.get(cs).copied())
                                .unwrap_or(100);
                            for _ in 0..rep {
                                if tb.col_widths.len() < 10 {
                                    tb.col_widths.push(wt);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(e)) => {
                if skip_depth > 0 || !in_body || in_note_citation {
                    continue;
                }
                if let Ok(t) = e.xml10_content() {
                    let cur_style = style_stack.last().copied().unwrap_or_default();
                    for c in t.chars() {
                        push_ch(
                            Ch { c, style: cur_style },
                            in_note_body,
                            &mut cur_note_text,
                            &mut tbl_stack,
                            &mut cur_para,
                        );
                    }
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if skip_depth > 0 || !in_body || in_note_citation {
                    continue;
                }
                if let Ok(r) = e.decode() {
                    if let Some(s) = resolve_xml_ref(&r) {
                        let cur_style = style_stack.last().copied().unwrap_or_default();
                        for c in s.chars() {
                            push_ch(
                                Ch { c, style: cur_style },
                                in_note_body,
                                &mut cur_note_text,
                                &mut tbl_stack,
                                &mut cur_para,
                            );
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).into_owned();
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }
                if tag == "office:text" {
                    in_body = false;
                    continue;
                }
                if !in_body {
                    continue;
                }
                match tag.as_str() {
                    "text:list" => list_depth = list_depth.saturating_sub(1),
                    "text:span" | "text:a" => {
                        if style_stack.len() > 1 {
                            style_stack.pop();
                        }
                    }
                    "text:note-citation" => in_note_citation = false,
                    "text:note-body" => in_note_body = false,
                    "text:note" => {
                        if let Some(id) = cur_note_id.take() {
                            let text = std::mem::take(&mut cur_note_text);
                            let cur_style = style_stack.last().copied().unwrap_or_default();
                            let anchor = if cur_note_is_endnote {
                                doc.endnotes.push(Footnote { id, text });
                                model::endnote_char(id)
                            } else {
                                doc.footnotes.push(Footnote { id, text });
                                model::footnote_char(id)
                            };
                            cur_note_is_endnote = false;
                            push_ch(
                                Ch { c: anchor, style: cur_style },
                                false,
                                &mut cur_note_text,
                                &mut tbl_stack,
                                &mut cur_para,
                            );
                        }
                    }
                    "text:p" | "text:h" => {
                        if in_note_body {
                            continue;
                        }
                        if tbl_stack
                            .as_ref()
                            .is_some_and(|tb| tb.cur_cell.is_some())
                        {
                            style_stack.clear();
                            continue;
                        }
                        style_stack.clear();
                        if let Some(mut p) = cur_para.take() {
                            if !p.chars.is_empty() && !is_docperfect {
                                p.hrule = false;
                            }
                            doc.paras.push(p);
                        }
                    }
                    "table:table-cell" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            if let Some(cell) = tb.cur_cell.take() {
                                if let Some(row) = tb.cur_row.as_mut() {
                                    if row.len() < 10 {
                                        row.push(cell);
                                    } else {
                                        push_warning(&mut st.warnings, "large table truncated");
                                    }
                                }
                            }
                        }
                    }
                    "table:table-row" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            if let Some(row) = tb.cur_row.take() {
                                if tb.rows.len() < 50 {
                                    tb.rows.push(row);
                                } else {
                                    push_warning(&mut st.warnings, "large table truncated");
                                }
                            }
                        }
                    }
                    "table:table-header-rows" => {
                        if let Some(tb) = tbl_stack.as_mut() {
                            tb.in_header_rows = false;
                        }
                    }
                    "table:table" => {
                        if let Some(mut tb) = tbl_stack.take() {
                            let cols = tb
                                .col_widths
                                .len()
                                .max(tb.rows.iter().map(|r| r.len()).max().unwrap_or(1))
                                .clamp(1, 10);
                            tb.col_widths.resize(cols, 100);
                            tb.col_widths.truncate(cols);
                            if tb.rows.is_empty() {
                                tb.rows.push(vec![TableCell::default(); cols]);
                            }
                            for r in &mut tb.rows {
                                r.resize_with(cols, TableCell::default);
                                r.truncate(cols);
                            }
                            let all_rows_bordered = !tb.rows.is_empty()
                                && tb.rows.iter().all(|r| {
                                    !r.is_empty() && r.iter().all(|c| c.top_rule || c.bottom_rule)
                                });
                            let eff_borders = if tb.saw_any_side_border {
                                tb.borders
                            } else if tb.saw_any_border && all_rows_bordered {
                                tb.borders
                            } else {
                                false
                            };
                            let horiz_only = eff_borders && !tb.saw_any_side_border;
                            if eff_borders {
                                for (ri, row) in tb.rows.iter_mut().enumerate() {
                                    for cell in row.iter_mut() {
                                        if ri == 0 || !is_docperfect {
                                            cell.top_rule = false;
                                            cell.bottom_rule = false;
                                        }
                                    }
                                }
                            }
                            doc.paras.push(Para {
                                table: Some(Table {
                                    cols,
                                    col_widths: tb.col_widths,
                                    rows: tb.rows,
                                    borders: eff_borders,
                                    header_rule: tb.header_rule,
                                    horizontal_only: horiz_only,
                                    header_shade: tb.header_shade,
                                }),
                                ..Para::default()
                            });
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }

    if is_docperfect {
        if let Some(pm) = meta.dp_meta.get("docperfect:paras") {
            for entry in pm.split(';') {
                let mut parts = entry.split(':');
                let Some(idx) = parts.next().and_then(|v| v.parse::<usize>().ok()) else {
                    continue;
                };
                let Some(p) = doc.paras.get_mut(idx) else {
                    continue;
                };
                if let Some(o) = parts.next().and_then(|v| v.parse::<u8>().ok()) {
                    p.outline = o.min(3);
                }
                if let Some(cb) = parts.next() {
                    p.column_break = cb == "1";
                }
                if let Some(t) = parts.next().and_then(|v| v.parse::<u8>().ok()) {
                    p.toc = t.min(4);
                }
                if let Some(cp) = parts.next() {
                    p.center_page = cp == "1";
                }
                if let Some(kt) = parts.next() {
                    p.keep_together = kt == "1";
                }
                if let Some(kn) = parts.next() {
                    p.keep_with_next = kn == "1";
                }
                if let Some(ri) = parts.next().and_then(|v| v.parse::<u16>().ok()) {
                    p.right_indent = ri;
                }
                if let Some(hr) = parts.next() {
                    p.hrule = hr == "1";
                }
            }
        }
        if let Some(tm) = meta.dp_meta.get("docperfect:tables") {
            for entry in tm.split(';') {
                let mut parts = entry.split(':');
                let Some(idx) = parts.next().and_then(|v| v.parse::<usize>().ok()) else {
                    continue;
                };
                let Some(t) = doc.paras.get_mut(idx).and_then(|p| p.table.as_mut()) else {
                    continue;
                };
                let rest: Vec<&str> = parts.collect();
                if rest.len() >= 4 {
                    t.borders = rest[0] == "1";
                    t.header_rule = rest[1] == "1";
                    t.horizontal_only = rest[2] == "1";
                    t.header_shade = rest[3] == "1";
                    for row in &mut t.rows {
                        for cell in row {
                            cell.shade = false;
                            cell.top_rule = false;
                            cell.bottom_rule = false;
                        }
                    }
                    if let Some(flags) = rest.get(4) {
                        for tok in flags.split(',').filter(|s| !s.is_empty()) {
                            let Some((rc, fs)) = tok.split_once('=') else {
                                continue;
                            };
                            let Some((rs, cs)) = rc.split_once('.') else {
                                continue;
                            };
                            let (Ok(r), Ok(c)) = (rs.parse::<usize>(), cs.parse::<usize>()) else {
                                continue;
                            };
                            if let Some(cell) = t.rows.get_mut(r).and_then(|row| row.get_mut(c)) {
                                cell.shade = fs.contains('s');
                                cell.top_rule = fs.contains('t');
                                cell.bottom_rule = fs.contains('b');
                            }
                        }
                    }
                } else if rest.len() >= 2 {
                    t.horizontal_only = rest[0] == "1";
                    t.header_shade = rest[1] == "1";
                }
            }
        }
        if let Some(sm) = meta.dp_meta.get("docperfect:sections") {
            for entry in sm.split(';') {
                let parts: Vec<&str> = entry.split('|').collect();
                if parts.len() < 8 {
                    continue;
                }
                let Some(idx) = parts[0].parse::<usize>().ok() else {
                    continue;
                };
                let Some(p) = doc.paras.get_mut(idx) else {
                    continue;
                };
                let mut sec = model::SectionBreak::default();
                if parts[1] != "-" {
                    sec.paper_size = PaperSize::from_code(parts[1]);
                }
                if parts[2] != "-" {
                    sec.landscape = Some(parts[2] == "L");
                }
                if parts[3] != "-" {
                    let nums: Vec<f32> = parts[3]
                        .split(',')
                        .filter_map(|v| v.parse::<f32>().ok())
                        .map(|m| m.clamp(0.25, 3.0))
                        .collect();
                    if nums.len() == 4 {
                        sec.margins = Some(Margins {
                            top: nums[0],
                            bottom: nums[1],
                            left: nums[2],
                            right: nums[3],
                        });
                    }
                }
                if parts[4] != "-" {
                    sec.spacing = parts[4].parse::<u8>().ok().map(|s| s.clamp(100, 200));
                }
                if parts[5] != "-" {
                    sec.columns = parts[5].parse::<u8>().ok().map(|c| c.clamp(1, 4));
                }
                if parts[6] != "-" {
                    sec.column_rule = Some(parts[6] == "1");
                }
                if parts[7] != "-" {
                    sec.center_page = Some(parts[7] == "1");
                }
                if !sec.is_empty() {
                    p.section = Some(sec);
                }
            }
        }
    }
    if doc.paras.is_empty() {
        doc.paras.push(Para::default());
    }
    doc.ensure_valid();
    doc.dirty = false;
    Ok(OdtImport {
        doc,
        warnings: st.warnings.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_round_trip_preserves_uncompressed_mimetype() {
        let bytes = write_zip(&[
            ("mimetype", ODT_MIMETYPE, false),
            ("hello.xml", b"<root>Hello world</root>", true),
        ])
        .unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
        // Entry 0 method == 0 (Stored), extra len == 0.
        assert_eq!(read_u16(&bytes, 8), Some(0));
        assert_eq!(read_u16(&bytes, 28), Some(0));
        let map = read_zip(&bytes).unwrap();
        assert_eq!(map.get("mimetype").unwrap(), ODT_MIMETYPE);
        assert_eq!(map.get("hello.xml").unwrap(), b"<root>Hello world</root>");
    }

    #[test]
    fn odt_full_feature_round_trip() {
        let mut d = Doc::new("FULL.ODT");
        d.base_font = theme::urw_index("Palatino-Roman").unwrap();
        d.base_size = 11;
        d.spacing = 150;
        d.paper_size = PaperSize::A4;
        d.landscape = true;
        d.margins = Margins {
            top: 0.75,
            bottom: 0.5,
            left: 1.25,
            right: 1.0,
        };
        d.header_a = HeaderFooter {
            text: "Odd Header ^B/{pages}".into(),
            align: Align::Left,
            pages: HeaderFooterPages::Odd,
        };
        d.header_b = HeaderFooter {
            text: "Even Header".into(),
            align: Align::Right,
            pages: HeaderFooterPages::Even,
        };
        d.footer_a = HeaderFooter {
            text: "Confidential".into(),
            align: Align::Center,
            pages: HeaderFooterPages::Every,
        };
        d.suppress_header_first = true;
        d.page_numbering = PageNumbering {
            position: PageNumPos::AlternatingTop,
            style: PageNumStyle::LowerRoman,
            start_num: 3,
            suppress_first: true,
            format: "Page # of {pages}".into(),
        };
        d.tab_stops = vec![
            TabStop { pos_in: 2.5, kind: TabKind::Decimal, leader: TabLeader::Dots },
            TabStop { pos_in: 5.0, kind: TabKind::Right, leader: TabLeader::Underline },
        ];
        d.footnote_opts = FootnoteOptions {
            start_num: 2,
            style: PageNumStyle::LowerRoman,
            restart_each_page: true,
            rule: FootnoteRule::Full,
        };
        let mut custom = d.find_style("Heading 1").unwrap().clone();
        custom.name = "Chapter Head".into();
        custom.size = Some(20);
        custom.italic = true;
        d.upsert_style(Some("Heading 1"), custom);

        d.apply_style("Chapter Head");
        d.insert_text("Quarterly & Summary", Style::default());
        d.split_paragraph();
        d.insert_text("H", Style::default());
        d.insert_text("2", Style { superscript: true, ..Style::default() });
        d.insert_text("O", Style::default());
        d.insert_text("2", Style { subscript: true, ..Style::default() });
        d.insert_text(" ", Style::default());
        d.insert_text("old", Style { strikeout: true, ..Style::default() });
        d.insert_text(" ", Style::default());
        d.insert_text("Small", Style { small_caps: true, bold: true, italic: true, underline: true, ..Style::default() });
        d.insert_footnote("Verified source & note.".into());
        d.split_paragraph();
        d.insert_text("Item\t12.50\tOK", Style::default());
        d.split_paragraph();
        d.paras.last_mut().unwrap().align = Align::Full;
        d.insert_text("Justified  text  with  double  spaces.", Style::default());
        d.split_paragraph();
        d.insert_table(2, 2, true, true);
        d.insert_text("Col A", Style { bold: true, ..Style::default() });
        d.table_next_cell_or_add_row();
        d.set_align(Align::Right);
        d.insert_text("Col B", Style { bold: true, ..Style::default() });
        d.table_next_cell_or_add_row();
        d.insert_text("Line 1\nLine 2", Style::default());
        d.table_next_cell_or_add_row();
        d.insert_text("42", Style::default());

        let bytes = export_odt(&d).unwrap();
        let imp = import_odt("FULL.ODT", &bytes).unwrap();
        assert!(imp.warnings.is_empty(), "unexpected warnings: {:?}", imp.warnings);
        let back = imp.doc;

        assert_eq!(back.base_font, d.base_font);
        assert_eq!(back.base_size, 11);
        assert_eq!(back.spacing, 150);
        assert_eq!(back.paper_size, PaperSize::A4);
        assert!(back.landscape);
        assert!((back.margins.top - 0.75).abs() < 0.01);
        assert!((back.margins.left - 1.25).abs() < 0.01);
        assert_eq!(back.header_a, d.header_a);
        assert_eq!(back.header_b, d.header_b);
        assert_eq!(back.footer_a, d.footer_a);
        assert!(back.suppress_header_first);
        assert_eq!(back.page_numbering, d.page_numbering);
        assert_eq!(back.tab_stops.len(), 2);
        assert_eq!(back.tab_stops[0].kind, TabKind::Decimal);
        assert_eq!(back.tab_stops[0].leader, TabLeader::Dots);
        assert_eq!(back.tab_stops[1].kind, TabKind::Right);
        assert_eq!(back.tab_stops[1].leader, TabLeader::Underline);
        assert_eq!(back.footnote_opts, d.footnote_opts);
        assert!(back.find_style("Chapter Head").is_some());
        assert_eq!(back.paras[0].style_name.as_deref(), Some("Chapter Head"));
        assert_eq!(back.paras[0].text(), "Quarterly & Summary");
        assert!(back.paras[1].chars[1].style.superscript);
        assert!(back.paras[1].chars[3].style.subscript);
        assert!(back.paras[1].chars[5].style.strikeout);
        assert!(back.paras[1].chars[9].style.small_caps);
        assert!(back.paras[1].chars[9].style.bold);
        assert!(back.paras[1].chars[9].style.italic);
        assert!(back.paras[1].chars[9].style.underline);
        assert_eq!(back.footnotes.len(), 1);
        assert_eq!(back.footnotes[0].text, "Verified source & note.");
        assert_eq!(back.paras[2].chars[4].c, '\t');
        assert_eq!(back.paras[3].align, Align::Full);
        assert_eq!(back.paras[3].text(), "Justified  text  with  double  spaces.");
        let tbl = back.paras[4].table.as_ref().expect("table");
        assert_eq!(tbl.rows[0][1].align, Align::Right);
        assert!(tbl.header_rule);
        assert_eq!(tbl.rows[1][0].chars.iter().filter(|c| c.c == '\n').count(), 1);
    }

    #[test]
    fn foreign_odt_imports_content_and_warns_on_unsupported_features() {
        let meta = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-meta xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\"><office:meta><meta:generator>LibreOffice/7.6</meta:generator></office:meta></office:document-meta>";
        let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-styles xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\"><office:styles><style:style style:name=\"Heading_20_1\" style:display-name=\"Heading 1\" style:family=\"paragraph\"><style:text-properties fo:font-weight=\"bold\" fo:font-size=\"16pt\"/></style:style></office:styles></office:document-styles>";
        let content = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\"><office:automatic-styles><style:style style:name=\"T1\" style:family=\"text\"><style:text-properties fo:font-weight=\"bold\"/></style:style><style:style style:name=\"T2\" style:family=\"text\"><style:text-properties fo:font-style=\"italic\"/></style:style></office:automatic-styles><office:body><office:text><text:p>Hello <text:span text:style-name=\"T1\">bold <text:span text:style-name=\"T2\">both</text:span></text:span><text:s text:c=\"3\"/>end</text:p><text:list><text:list-item><text:p>Bullet item</text:p></text:list-item></text:list><text:p><draw:frame/><office:annotation><text:p>Note</text:p></office:annotation>After</text:p><table:table><table:table-column table:number-columns-repeated=\"2\"/><table:table-row><table:table-cell table:number-columns-spanned=\"2\"><text:p>Merged</text:p></table:table-cell></table:table-row></table:table></office:text></office:body></office:document-content>";
        let manifest = build_manifest_xml();
        let bytes = write_zip(&[
            ("mimetype", ODT_MIMETYPE, false),
            ("META-INF/manifest.xml", manifest.as_bytes(), true),
            ("meta.xml", meta.as_bytes(), true),
            ("styles.xml", styles.as_bytes(), true),
            ("content.xml", content.as_bytes(), true),
        ])
        .unwrap();

        let imp = import_odt("FOREIGN.ODT", &bytes).unwrap();
        assert_eq!(imp.doc.paras[0].text(), "Hello bold both   end");
        assert!(imp.doc.paras[0].chars[6].style.bold);
        assert!(imp.doc.paras[0].chars[11].style.bold && imp.doc.paras[0].chars[11].style.italic);
        assert_eq!(imp.doc.paras[1].text(), "• Bullet item");
        assert_eq!(imp.doc.paras[2].text(), "After");
        assert!(imp.doc.paras[3].table.is_some());
        assert!(imp.warnings.iter().any(|w| w.contains("images")));
        assert!(imp.warnings.iter().any(|w| w.contains("comments")));
        assert!(imp.warnings.iter().any(|w| w.contains("merged")));
    }

    #[test]
    fn odt_round_trip_preserves_columns_outline_and_toc_metadata() {
        let mut d = Doc::from_plain("NEW.ODT", "Introduction\nBody\nDetails\n");
        d.paras[0].style_name = Some("Heading 1".into());
        d.paras[0].outline = 1;
        d.paras[1].column_break = true;
        d.paras[1].toc = 2;
        d.paras[1].outline = 2;
        d.columns = 3;
        d.column_rule = true;
        let bytes = export_odt(&d).expect("export odt");
        let imp = import_odt("NEW.ODT", &bytes).expect("import odt");
        assert_eq!(imp.doc.columns, 3);
        assert!(imp.doc.column_rule);
        assert_eq!(imp.doc.paras[0].outline, 1);
        assert_eq!(imp.doc.paras[1].outline, 2);
        assert!(imp.doc.paras[1].column_break);
        assert_eq!(imp.doc.paras[1].toc, 2);
        assert_eq!(imp.doc.paras[0].text(), "Introduction");
        // Export writes semantic heading level for outline paragraphs.
        let xml = build_content_xml(&d, &[d.base_font]);
        assert!(xml.contains("text:outline-level=\"1\""), "missing outline level");
        // Page-layout columns are written for external ODF readers.
        let styles = build_styles_xml(&d, &[d.base_font]);
        assert!(styles.contains("fo:column-count=\"3\""), "missing columns in styles.xml");
    }

    #[test]
    fn odt_indent_and_hanging_roundtrip_matches_preview_geometry() {
        let markup = format!(
            "\\>2\\H{{3}}{}",
            "2. In a large saute pan, cook the bacon over medium heat, stirring frequently, until it turns golden brown. ".repeat(5)
        );
        let d = Doc::from_markup("IND.ODT", &markup);
        let xml = build_content_xml(&d, &[d.base_font]);
        assert!(xml.contains("fo:margin-left=\"0.500in\""), "missing margin-left: {xml}");
        assert!(xml.contains("fo:text-indent=\"-0.300in\""), "missing text-indent: {xml}");
        let bytes = export_odt(&d).expect("export odt");
        let imp = import_odt("IND.ODT", &bytes).expect("import odt");
        assert_eq!(imp.doc.paras[0].indent, 2);
        assert_eq!(imp.doc.paras[0].hanging, 3);
        let prev = crate::preview::build_for_test(&imp.doc);
        let lines: Vec<_> = prev
            .pages
            .iter()
            .flat_map(|p| p.text_lines().filter(|l| l.para == 0))
            .collect();
        assert!(lines.len() >= 2);
        assert!((lines[0].indent - 14.4).abs() < 0.05, "first line {}", lines[0].indent);
        assert!((lines[1].indent - 36.0).abs() < 0.05, "continuation {}", lines[1].indent);
    }

    #[test]
    fn odt_round_trip_preserves_zapf_dingbat_character_and_font() {
        let d = Doc::from_markup("DING.ODT", "\\F{ZapfDingbats}a\\F{}");
        let bytes = export_odt(&d).expect("export odt");
        let imp = import_odt("DING.ODT", &bytes).expect("import odt");
        assert_eq!(imp.doc.paras[0].text(), "a");
        assert_eq!(
            imp.doc.paras[0].chars[0].style.font,
            Some(theme::ZAPF_DINGBATS)
        );
    }

    #[test]
    fn odt_round_trip_preserves_phase1_and_phase3_features() {
        let mut d = Doc::new("EXT.ODT");
        d.hyphenation = true;
        d.endnote_opts = model::EndnoteOptions {
            start_num: 2,
            style: PageNumStyle::LowerRoman,
            heading: "Sources".into(),
            new_page: true,
        };
        let st = Style {
            double_underline: true,
            redline: true,
            ..Style::default()
        };
        d.insert_text("Tagged", st);
        d.insert_text("Teal", Style { color: model::PrintColor::Teal, ..Style::default() });
        d.insert_text("\u{00A0}hy\u{00AD}phen", Style::default());
        d.insert_endnote("Endnote body".into());
        d.paras[0].right_indent = 4;
        d.paras[0].keep_together = true;
        d.paras[0].keep_with_next = true;
        d.paras[0].center_page = true;
        d.paras.push(Para {
            chars: "Landscape section"
                .chars()
                .map(|c| Ch { c, style: Style::default() })
                .collect(),
            section: Some(model::SectionBreak {
                paper_size: Some(PaperSize::A4),
                landscape: Some(true),
                margins: Some(Margins {
                    top: 0.5,
                    bottom: 0.5,
                    left: 0.75,
                    right: 0.75,
                }),
                spacing: Some(150),
                columns: Some(2),
                column_rule: Some(true),
                center_page: Some(false),
            }),
            ..Para::default()
        });
        let bytes = export_odt(&d).expect("export ext odt");
        let imp = import_odt("EXT.ODT", &bytes).expect("import ext odt");
        assert!(imp.doc.hyphenation);
        assert_eq!(imp.doc.endnote_opts, d.endnote_opts);
        assert_eq!(imp.doc.endnotes.len(), 1);
        assert_eq!(imp.doc.endnotes[0].text, "Endnote body");
        assert!(imp.doc.paras[0].chars[0].style.double_underline);
        assert!(imp.doc.paras[0].chars[0].style.redline);
        assert_eq!(imp.doc.paras[0].chars[6].style.color, model::PrintColor::Teal);
        assert!(imp.doc.paras[0].chars.iter().any(|c| c.c == '\u{00A0}'));
        assert!(imp.doc.paras[0].chars.iter().any(|c| c.c == '\u{00AD}'));
        assert_eq!(imp.doc.paras[0].right_indent, 4);
        assert!(imp.doc.paras[0].keep_together);
        assert!(imp.doc.paras[0].keep_with_next);
        assert!(imp.doc.paras[0].center_page);
        assert_eq!(imp.doc.paras[1].section, d.paras[1].section);
    }

    #[test]
    fn odt_round_trip_preserves_hrule_and_table_styles() {
        let mut d = Doc::new("TBLHR.ODT");
        d.insert_text("Title", Style::default());
        assert!(d.insert_horizontal_rule());

        // Horizontal-only shaded-header table with row shade & top rule on row 1.
        d.insert_table(3, 2, true, true);
        d.table_set_border_style(true, true, true);
        assert!(d.table_toggle_header_shade());
        d.cursor = crate::model::Pos::cell(d.cursor.p, 1, 0, 0);
        assert!(d.table_toggle_row_shade());
        d.table_cycle_row_rules(1); // Top rule on row 1

        // Borderless table with top rule only on totals row.
        let last_p = d.paras.len();
        d.paras.push(Para::default());
        d.cursor = crate::model::Pos::new(last_p, 0);
        d.insert_table(2, 2, false, false);
        d.table_set_border_style(false, false, false);
        d.cursor = crate::model::Pos::cell(d.cursor.p, 1, 0, 0);
        d.table_cycle_row_rules(1); // Top rule on row 1

        let bytes = export_odt(&d).expect("export odt");
        let imp = import_odt("TBLHR.ODT", &bytes).expect("import odt");
        assert!(imp.doc.paras[1].hrule);

        let t1 = imp.doc.paras.iter().filter_map(|p| p.table.as_ref()).next().unwrap();
        assert!(t1.borders && t1.header_rule && t1.horizontal_only && t1.header_shade);
        assert!(t1.rows[1][0].shade && t1.rows[1][0].top_rule && !t1.rows[1][0].bottom_rule);

        let t2 = imp.doc.paras.iter().filter_map(|p| p.table.as_ref()).nth(1).unwrap();
        assert!(!t2.borders && !t2.header_rule && !t2.horizontal_only && !t2.header_shade);
        assert!(!t2.rows[0][0].top_rule && t2.rows[1][0].top_rule);
    }

    #[test]
    fn foreign_odt_self_closing_border_bottom_imports_as_hrule() {
        let content = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.2\">\
<office:automatic-styles>\
<style:style style:name=\"RuleP\" style:family=\"paragraph\"><style:paragraph-properties fo:border-bottom=\"0.75pt solid #000000\"/></style:style>\
</office:automatic-styles>\
<office:body><office:text><text:p text:style-name=\"Standard\">Top</text:p><text:p text:style-name=\"RuleP\"/></office:text></office:body>\
</office:document-content>";
        let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/><manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/></manifest:manifest>";
        let bytes = write_zip(&[
            ("mimetype", b"application/vnd.oasis.opendocument.text".as_slice(), false),
            ("content.xml", content.as_bytes(), true),
            ("META-INF/manifest.xml", manifest.as_bytes(), true),
        ])
        .unwrap();
        let imp = import_odt("FOREIGN.ODT", &bytes).expect("import foreign");
        assert_eq!(imp.doc.paras.len(), 2);
        assert!(imp.doc.paras[1].hrule);
    }
}
