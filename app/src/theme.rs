//! Colours and embedded fonts. The terminal screen uses Terminus, a crisp
//! character-cell typeface with the same 12-by-24 cell as the original
//! terminal display; the printed page keeps a serif face.

use crate::model::Style;
use eframe::egui::{Color32, FontData, FontDefinitions, FontFamily};
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy)]
pub struct Palette {
    pub name: &'static str,
    pub bg: Color32,
    pub fg: Color32,
    pub bright: Color32,
    pub dim: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
    /// Dashed underline under a word the spelling checker does not know.
    pub mark: Color32,
    /// Program-interface chrome (menu bar, dropdowns, status bar, dialogs).
    pub ui_bg: Color32,
    pub ui_fg: Color32,
    pub ui_bright: Color32,
    pub ui_dim: Color32,
    pub ui_hotkey: Color32,
    pub ui_sel_bg: Color32,
    pub ui_sel_fg: Color32,
    pub ui_border: Color32,
    pub ui_hi: Color32,
    /// Reveal Codes pane background beneath its ruler bar.
    pub codes_bg: Color32,
    pub paper: Color32,
    pub paper_ink: Color32,
    pub paper_dim: Color32,
}

impl Palette {
    /// Returns a palette whose document fields are mapped to the program's
    /// interface chrome colours, so modal dialogs and popups share one
    /// consistent visual layer distinct from the document canvas.
    pub fn chrome_palette(&self) -> Self {
        Self {
            bg: self.ui_bg,
            fg: self.ui_fg,
            bright: self.ui_bright,
            dim: self.ui_dim,
            sel_bg: self.ui_sel_bg,
            sel_fg: self.ui_sel_fg,
            mark: self.ui_hotkey,
            ..*self
        }
    }
}

/// The look the program opens with: the classic WordPerfect editing screen,
/// white letters on the standard VGA blue (0, 0, 170).
pub const DEFAULT_THEME: usize = 0;

pub const PALETTES: [Palette; 5] = [
    Palette {
        name: "WordPerfect Blue",
        bg: Color32::from_rgb(0, 0, 170),
        fg: Color32::from_rgb(255, 255, 255),
        bright: Color32::from_rgb(255, 255, 255),
        dim: Color32::from_rgb(190, 198, 236),
        sel_bg: Color32::from_rgb(255, 255, 255),
        sel_fg: Color32::from_rgb(0, 0, 170),
        mark: Color32::from_rgb(255, 138, 138),
        ui_bg: Color32::from_rgb(204, 204, 204),
        ui_fg: Color32::from_rgb(20, 20, 24),
        ui_bright: Color32::from_rgb(0, 0, 0),
        ui_dim: Color32::from_rgb(84, 84, 92),
        ui_hotkey: Color32::from_rgb(176, 0, 0),
        ui_sel_bg: Color32::from_rgb(0, 0, 170),
        ui_sel_fg: Color32::from_rgb(255, 255, 255),
        ui_border: Color32::from_rgb(56, 56, 64),
        ui_hi: Color32::from_rgb(238, 238, 238),
        codes_bg: Color32::from_rgb(0, 0, 124),
        paper: Color32::from_rgb(252, 250, 243),
        paper_ink: Color32::from_rgb(32, 32, 38),
        paper_dim: Color32::from_rgb(120, 120, 125),
    },
    Palette {
        name: "Terminal",
        bg: Color32::from_rgb(26, 27, 38),
        fg: Color32::from_rgb(191, 201, 244),
        bright: Color32::from_rgb(217, 225, 252),
        dim: Color32::from_rgb(145, 153, 187),
        sel_bg: Color32::from_rgb(191, 201, 244),
        sel_fg: Color32::from_rgb(26, 27, 38),
        mark: Color32::from_rgb(250, 120, 135),
        ui_bg: Color32::from_rgb(42, 45, 62),
        ui_fg: Color32::from_rgb(224, 230, 252),
        ui_bright: Color32::from_rgb(255, 255, 255),
        ui_dim: Color32::from_rgb(146, 154, 188),
        ui_hotkey: Color32::from_rgb(247, 118, 142),
        ui_sel_bg: Color32::from_rgb(122, 162, 247),
        ui_sel_fg: Color32::from_rgb(18, 20, 30),
        ui_border: Color32::from_rgb(78, 84, 114),
        ui_hi: Color32::from_rgb(58, 62, 86),
        codes_bg: Color32::from_rgb(18, 19, 28),
        paper: Color32::from_rgb(252, 250, 243),
        paper_ink: Color32::from_rgb(32, 32, 38),
        paper_dim: Color32::from_rgb(120, 120, 125),
    },
    Palette {
        name: "Amber",
        bg: Color32::from_rgb(28, 16, 0),
        fg: Color32::from_rgb(255, 178, 40),
        bright: Color32::from_rgb(255, 226, 150),
        dim: Color32::from_rgb(150, 100, 25),
        sel_bg: Color32::from_rgb(255, 178, 40),
        sel_fg: Color32::from_rgb(32, 16, 0),
        mark: Color32::from_rgb(255, 110, 96),
        ui_bg: Color32::from_rgb(58, 36, 6),
        ui_fg: Color32::from_rgb(255, 196, 76),
        ui_bright: Color32::from_rgb(255, 236, 176),
        ui_dim: Color32::from_rgb(186, 126, 36),
        ui_hotkey: Color32::from_rgb(255, 244, 196),
        ui_sel_bg: Color32::from_rgb(255, 178, 40),
        ui_sel_fg: Color32::from_rgb(28, 16, 0),
        ui_border: Color32::from_rgb(132, 84, 18),
        ui_hi: Color32::from_rgb(86, 54, 12),
        codes_bg: Color32::from_rgb(18, 10, 0),
        paper: Color32::from_rgb(252, 250, 243),
        paper_ink: Color32::from_rgb(32, 32, 38),
        paper_dim: Color32::from_rgb(120, 120, 125),
    },
    Palette {
        name: "Mono",
        bg: Color32::from_rgb(12, 12, 12),
        fg: Color32::from_rgb(205, 205, 205),
        bright: Color32::WHITE,
        dim: Color32::from_rgb(115, 115, 115),
        sel_bg: Color32::from_rgb(220, 220, 220),
        sel_fg: Color32::from_rgb(10, 10, 10),
        mark: Color32::from_rgb(235, 130, 130),
        ui_bg: Color32::from_rgb(46, 46, 46),
        ui_fg: Color32::from_rgb(228, 228, 228),
        ui_bright: Color32::from_rgb(255, 255, 255),
        ui_dim: Color32::from_rgb(152, 152, 152),
        ui_hotkey: Color32::from_rgb(255, 255, 255),
        ui_sel_bg: Color32::from_rgb(220, 220, 220),
        ui_sel_fg: Color32::from_rgb(12, 12, 12),
        ui_border: Color32::from_rgb(110, 110, 110),
        ui_hi: Color32::from_rgb(72, 72, 72),
        codes_bg: Color32::from_rgb(4, 4, 4),
        paper: Color32::from_rgb(252, 250, 243),
        paper_ink: Color32::from_rgb(32, 32, 38),
        paper_dim: Color32::from_rgb(120, 120, 125),
    },
    Palette {
        name: "Paper",
        bg: Color32::from_rgb(238, 234, 222),
        fg: Color32::from_rgb(48, 45, 40),
        bright: Color32::from_rgb(0, 0, 0),
        dim: Color32::from_rgb(128, 120, 100),
        sel_bg: Color32::from_rgb(48, 45, 40),
        sel_fg: Color32::from_rgb(238, 234, 222),
        mark: Color32::from_rgb(184, 28, 28),
        ui_bg: Color32::from_rgb(212, 206, 194),
        ui_fg: Color32::from_rgb(32, 30, 26),
        ui_bright: Color32::from_rgb(0, 0, 0),
        ui_dim: Color32::from_rgb(100, 94, 84),
        ui_hotkey: Color32::from_rgb(168, 24, 24),
        ui_sel_bg: Color32::from_rgb(48, 45, 40),
        ui_sel_fg: Color32::from_rgb(246, 243, 236),
        ui_border: Color32::from_rgb(138, 132, 120),
        ui_hi: Color32::from_rgb(232, 227, 216),
        codes_bg: Color32::from_rgb(224, 219, 207),
        paper: Color32::WHITE,
        paper_ink: Color32::from_rgb(32, 32, 38),
        paper_dim: Color32::from_rgb(120, 120, 125),
    },
];

fn family(name: &str) -> FontFamily {
    FontFamily::Name(name.into())
}

/// One selectable base font. `ps_name` is the document-format and internal
/// name; `wp_name` is the name WordPerfect's Base Font list uses (for example
/// "Times Roman" and "URW Gothic Book"), so the chooser reads like the
/// installed original. The file beside it is the URW substitute.
pub struct UrwFace {
    pub ps_name: &'static str,
    pub wp_name: &'static str,
    pub family: &'static str,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub is_ttf: bool,
    pub bytes: &'static [u8],
}

macro_rules! urw {
    ($name:literal, $shown:literal, $family:literal, $bold:literal, $italic:literal, $mono:literal, $file:literal) => {
        UrwFace {
            ps_name: $name,
            wp_name: $shown,
            family: $family,
            bold: $bold,
            italic: $italic,
            mono: $mono,
            is_ttf: true,
            bytes: include_bytes!(concat!("../assets/fonts/urw/", $file, ".ttf")),
        }
    };
}

// The symbol faces are OpenType/CFF in the URW repository. The platform
// cmap of their TrueType build is not readable by the text shaper, so the
// OpenType files are embedded instead.
macro_rules! urw_otf {
    ($name:literal, $shown:literal, $family:literal, $bold:literal, $italic:literal, $mono:literal, $file:literal) => {
        UrwFace {
            ps_name: $name,
            wp_name: $shown,
            family: $family,
            bold: $bold,
            italic: $italic,
            mono: $mono,
            is_ttf: false,
            bytes: include_bytes!(concat!("../assets/fonts/urw/", $file, ".otf")),
        }
    };
}

/// The 35 base faces in the same alphabetical order the installed
/// WordPerfect uses, with its display names.
pub const URW_FACES: [UrwFace; 35] = [
    urw!("Courier", "Courier", "Courier", false, false, true, "NimbusMonoPS-Regular"),
    urw!("Courier-Bold", "Courier Bold", "Courier", true, false, true, "NimbusMonoPS-Bold"),
    urw!("Courier-BoldOblique", "Courier Bold Oblique", "Courier", true, true, true, "NimbusMonoPS-BoldItalic"),
    urw!("Courier-Oblique", "Courier Oblique", "Courier", false, true, true, "NimbusMonoPS-Italic"),
    urw!("Helvetica", "Helvetica", "Helvetica", false, false, false, "NimbusSans-Regular"),
    urw!("Helvetica-Bold", "Helvetica Bold", "Helvetica", true, false, false, "NimbusSans-Bold"),
    urw!("Helvetica-BoldOblique", "Helvetica Bold Oblique", "Helvetica", true, true, false, "NimbusSans-BoldItalic"),
    urw!("Helvetica-Oblique", "Helvetica Oblique", "Helvetica", false, true, false, "NimbusSans-Italic"),
    urw!("Helvetica-Narrow", "Helvetica Narrow", "Helvetica Narrow", false, false, false, "NimbusSansNarrow-Regular"),
    urw!("Helvetica-Narrow-Bold", "Helvetica Narrow Bold", "Helvetica Narrow", true, false, false, "NimbusSansNarrow-Bold"),
    urw!("Helvetica-Narrow-BoldOblique", "Helvetica Narrow Bold Oblique", "Helvetica Narrow", true, true, false, "NimbusSansNarrow-BoldOblique"),
    urw!("Helvetica-Narrow-Oblique", "Helvetica Narrow Oblique", "Helvetica Narrow", false, true, false, "NimbusSansNarrow-Oblique"),
    urw!("NewCenturySchlbk-Roman", "New Century Schoolbook", "NewCenturySchlbk", false, false, false, "C059-Roman"),
    urw!("NewCenturySchlbk-Bold", "New Century Schoolbook Bold", "NewCenturySchlbk", true, false, false, "C059-Bold"),
    urw!("NewCenturySchlbk-BoldItalic", "New Century Schoolbook Bold Italic", "NewCenturySchlbk", true, true, false, "C059-BdIta"),
    urw!("NewCenturySchlbk-Italic", "New Century Schoolbook Italic", "NewCenturySchlbk", false, true, false, "C059-Italic"),
    urw_otf!("Symbol", "Symbol", "Symbol", false, false, false, "StandardSymbolsPS"),
    urw!("Times-Roman", "Times Roman", "Times", false, false, false, "NimbusRoman-Regular"),
    urw!("Times-Bold", "Times Roman Bold", "Times", true, false, false, "NimbusRoman-Bold"),
    urw!("Times-BoldItalic", "Times Roman Bold Italic", "Times", true, true, false, "NimbusRoman-BoldItalic"),
    urw!("Times-Italic", "Times Roman Italic", "Times", false, true, false, "NimbusRoman-Italic"),
    urw!("Bookman-Demi", "URW Bookman Demi Bold", "Bookman", true, false, false, "URWBookman-Demi"),
    urw!("Bookman-DemiItalic", "URW Bookman Demi Bold Italic", "Bookman", true, true, false, "URWBookman-DemiItalic"),
    urw!("Bookman-Light", "URW Bookman Light", "Bookman", false, false, false, "URWBookman-Light"),
    urw!("Bookman-LightItalic", "URW Bookman Light Italic", "Bookman", false, true, false, "URWBookman-LightItalic"),
    urw!("ZapfChancery-MediumItalic", "URW Chancery Medium Italic", "ZapfChancery", false, true, false, "Z003-MediumItalic"),
    urw!("AvantGarde-Book", "URW Gothic Book", "AvantGarde", false, false, false, "URWGothic-Book"),
    urw!("AvantGarde-BookOblique", "URW Gothic Book Oblique", "AvantGarde", false, true, false, "URWGothic-BookOblique"),
    urw!("AvantGarde-Demi", "URW Gothic Demi", "AvantGarde", true, false, false, "URWGothic-Demi"),
    urw!("AvantGarde-DemiOblique", "URW Gothic Demi Oblique", "AvantGarde", true, true, false, "URWGothic-DemiOblique"),
    urw!("Palatino-Bold", "URW Palatino Bold", "Palatino", true, false, false, "P052-Bold"),
    urw!("Palatino-BoldItalic", "URW Palatino Bold Italic", "Palatino", true, true, false, "P052-BoldItalic"),
    urw!("Palatino-Italic", "URW Palatino Italic", "Palatino", false, true, false, "P052-Italic"),
    urw!("Palatino-Roman", "URW Palatino Roman", "Palatino", false, false, false, "P052-Roman"),
    urw_otf!("ZapfDingbats", "Zapf Dingbats", "ZapfDingbats", false, false, false, "D050000L"),
];

pub const DEFAULT_FONT: usize = 17;

pub fn urw_name(index: usize) -> &'static str {
    URW_FACES[index.min(URW_FACES.len() - 1)].ps_name
}

#[cfg(test)]
pub fn urw_display(index: usize) -> &'static str {
    URW_FACES[index.min(URW_FACES.len() - 1)].wp_name
}

pub fn urw_index(name: &str) -> Option<usize> {
    let name = name.trim();
    URW_FACES
        .iter()
        .position(|f| f.ps_name.eq_ignore_ascii_case(name))
}

/// The face index to draw with when the document's base font is `index` and
/// a run asks for bold and/or italic. The base face's own weight and slant are
/// honoured first, then the matching family variation is used.
pub fn urw_pick(index: usize, style: Style) -> usize {
    let index = index.min(URW_FACES.len() - 1);
    let base = &URW_FACES[index];
    let want_bold = base.bold || style.bold;
    let want_italic = base.italic || style.italic;
    URW_FACES
        .iter()
        .position(|f| f.family == base.family && f.bold == want_bold && f.italic == want_italic)
        .or_else(|| {
            URW_FACES
                .iter()
                .position(|f| f.family == base.family && f.bold == want_bold)
        })
        .or_else(|| {
            URW_FACES
                .iter()
                .position(|f| f.family == base.family && f.italic == want_italic)
        })
        .or_else(|| URW_FACES.iter().position(|f| f.family == base.family))
        .unwrap_or(index)
}

pub fn urw_family(index: usize, style: Style) -> FontFamily {
    family(URW_FACES[urw_pick(index, style)].ps_name)
}

struct TtfMetrics {
    data: &'static [u8],
    units_per_em: u16,
    hmtx_off: usize,
    num_h_metrics: usize,
    cmap4_off: Option<usize>,
    cmap12_off: Option<usize>,
}

fn be_u16(b: &[u8], off: usize) -> Option<u16> {
    let slice = b.get(off..off + 2)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

fn be_i16(b: &[u8], off: usize) -> Option<i16> {
    let slice = b.get(off..off + 2)?;
    Some(i16::from_be_bytes([slice[0], slice[1]]))
}

fn be_u32(b: &[u8], off: usize) -> Option<u32> {
    let slice = b.get(off..off + 4)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

impl TtfMetrics {
    fn parse(data: &'static [u8]) -> Option<Self> {
        let num_tables = be_u16(data, 4)? as usize;
        let mut head = None;
        let mut hhea = None;
        let mut hmtx = None;
        let mut cmap = None;
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            let tag = data.get(rec..rec + 4)?;
            let off = be_u32(data, rec + 8)? as usize;
            let len = be_u32(data, rec + 12)? as usize;
            if off.checked_add(len)? > data.len() {
                return None;
            }
            match tag {
                b"head" => head = Some((off, len)),
                b"hhea" => hhea = Some((off, len)),
                b"hmtx" => hmtx = Some((off, len)),
                b"cmap" => cmap = Some((off, len)),
                _ => {}
            }
        }
        let (head_off, _) = head?;
        let (hhea_off, _) = hhea?;
        let (hmtx_off, hmtx_len) = hmtx?;
        let (cmap_off, _) = cmap?;

        let units_per_em = be_u16(data, head_off + 18)?;
        let num_h_metrics = be_u16(data, hhea_off + 34)? as usize;
        if units_per_em == 0 || num_h_metrics == 0 || num_h_metrics * 4 > hmtx_len {
            return None;
        }

        let num_cmaps = be_u16(data, cmap_off + 2)? as usize;
        let mut cmap4_off = None;
        let mut cmap4_prio = 0u8;
        let mut cmap12_off = None;
        let mut cmap12_prio = 0u8;

        for i in 0..num_cmaps {
            let rec = cmap_off + 4 + i * 8;
            let pid = be_u16(data, rec)?;
            let eid = be_u16(data, rec + 2)?;
            let sub_rel = be_u32(data, rec + 4)? as usize;
            let sub = cmap_off.checked_add(sub_rel)?;
            let fmt = be_u16(data, sub)?;
            let prio = if pid == 3 && (eid == 1 || eid == 10) {
                2
            } else if pid == 0 {
                1
            } else {
                0
            };
            if prio == 0 {
                continue;
            }
            if fmt == 4 && prio > cmap4_prio {
                let seg_count = (be_u16(data, sub + 6)? / 2) as usize;
                let end_needed = sub + 16 + 8 * seg_count;
                if seg_count > 0 && end_needed <= data.len() {
                    cmap4_off = Some(sub);
                    cmap4_prio = prio;
                }
            } else if fmt == 12 && prio > cmap12_prio {
                let n_groups = be_u32(data, sub + 12)? as usize;
                if sub + 16 + n_groups * 12 <= data.len() {
                    cmap12_off = Some(sub);
                    cmap12_prio = prio;
                }
            }
        }
        if cmap4_off.is_none() && cmap12_off.is_none() {
            return None;
        }
        Some(Self {
            data,
            units_per_em,
            hmtx_off,
            num_h_metrics,
            cmap4_off,
            cmap12_off,
        })
    }

    fn glyph_id_fmt4(&self, cp: u16) -> Option<u16> {
        let sub = self.cmap4_off?;
        let seg_count = (be_u16(self.data, sub + 6)? / 2) as usize;
        let end_off = sub + 14;
        let start_off = sub + 16 + 2 * seg_count;
        let delta_off = sub + 16 + 4 * seg_count;
        let ro_off = sub + 16 + 6 * seg_count;

        let mut lo = 0usize;
        let mut hi = seg_count;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if be_u16(self.data, end_off + 2 * mid)? < cp {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo >= seg_count {
            return None;
        }
        let start = be_u16(self.data, start_off + 2 * lo)?;
        if cp < start {
            return None;
        }
        let id_ro = be_u16(self.data, ro_off + 2 * lo)? as usize;
        let id_delta = be_i16(self.data, delta_off + 2 * lo)?;
        if id_ro == 0 {
            Some((cp as i32 + id_delta as i32) as u16)
        } else {
            let addr = ro_off + 2 * lo + id_ro + 2 * (cp - start) as usize;
            let gid = be_u16(self.data, addr)?;
            if gid == 0 {
                Some(0)
            } else {
                Some((gid as i32 + id_delta as i32) as u16)
            }
        }
    }

    fn glyph_id_fmt12(&self, cp: u32) -> Option<u16> {
        let sub = self.cmap12_off?;
        let n_groups = be_u32(self.data, sub + 12)? as usize;
        let groups = sub + 16;
        let mut lo = 0usize;
        let mut hi = n_groups;
        while lo < hi {
            let mid = (lo + hi) / 2;
            if be_u32(self.data, groups + mid * 12 + 4)? < cp {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo >= n_groups {
            return None;
        }
        let g_off = groups + lo * 12;
        let start = be_u32(self.data, g_off)?;
        if cp < start {
            return None;
        }
        let start_gid = be_u32(self.data, g_off + 8)?;
        Some((start_gid + (cp - start)) as u16)
    }

    fn glyph_id(&self, ch: char) -> u16 {
        let cp = ch as u32;
        if cp <= 0xFFFF {
            if let Some(g) = self.glyph_id_fmt4(cp as u16) {
                if g != 0 {
                    return g;
                }
            }
        }
        self.glyph_id_fmt12(cp).unwrap_or(0)
    }

    fn advance_1000(&self, ch: char) -> u32 {
        let gid = self.glyph_id(ch) as usize;
        let metric_idx = gid.min(self.num_h_metrics - 1);
        let raw_adv = be_u16(self.data, self.hmtx_off + metric_idx * 4).unwrap_or(0) as u32;
        // Match printpdf's `/W` integer scaling so PDF and layout agree to the
        // exact PDF width unit.
        (raw_adv * 1000) / self.units_per_em as u32
    }

    fn text_width(&self, text: &str, pt: f32) -> f32 {
        let total_1000: u32 = text.chars().map(|ch| self.advance_1000(ch)).sum();
        total_1000 as f32 * pt / 1000.0
    }
}

fn ttf_metrics_cache() -> &'static [Option<TtfMetrics>] {
    static CACHE: OnceLock<Vec<Option<TtfMetrics>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        URW_FACES
            .iter()
            .map(|f| if f.is_ttf { TtfMetrics::parse(f.bytes) } else { None })
            .collect()
    })
}

/// Exact horizontal advance width (in points) for `text` using the bundled
/// TrueType `hmtx` table and PDF 1000-unit scaling. Returns `None` for the two
/// OpenType symbol faces (`Symbol`, `ZapfDingbats`).
pub fn ttf_text_width(face_idx: usize, text: &str, pt: f32) -> Option<f32> {
    let metrics = ttf_metrics_cache().get(face_idx)?.as_ref()?;
    Some(metrics.text_width(text, pt))
}

pub fn mono_family(style: Style) -> FontFamily {
    match (style.bold, style.italic) {
        (true, true) => family("wpmonobi"),
        (true, false) => family("wpmonob"),
        (false, true) => family("wpmonoi"),
        (false, false) => family("wpmono"),
    }
}



pub fn install_fonts(ctx: &eframe::egui::Context) {
    let mut fonts = FontDefinitions::default();

    let faces: [(&str, &'static [u8]); 8] = [
        ("wpmono", include_bytes!("../assets/fonts/Terminus.ttf")),
        ("wpmonob", include_bytes!("../assets/fonts/Terminus-Bold.ttf")),
        ("wpmonoi", include_bytes!("../assets/fonts/Terminus-Italic.ttf")),
        (
            "wpmonobi",
            include_bytes!("../assets/fonts/Terminus-BoldItalic.ttf"),
        ),
        ("wpserif", include_bytes!("../assets/fonts/DejaVuSerif.ttf")),
        (
            "wpserifb",
            include_bytes!("../assets/fonts/DejaVuSerif-Bold.ttf"),
        ),
        (
            "wpserifi",
            include_bytes!("../assets/fonts/DejaVuSerif-Italic.ttf"),
        ),
        (
            "wpserifbi",
            include_bytes!("../assets/fonts/DejaVuSerif-BoldItalic.ttf"),
        ),
    ];

    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        fonts
            .families
            .insert(family(name), vec![name.to_owned()]);
    }

    // Each PostScript name is its own family so the chooser can list and draw
    // every face exactly as WordPerfect named it.
    for face in URW_FACES.iter() {
        fonts.font_data.insert(
            face.ps_name.to_owned(),
            Arc::new(FontData::from_static(face.bytes)),
        );
        fonts
            .families
            .insert(family(face.ps_name), vec![face.ps_name.to_owned()]);
    }

    fonts
        .families
        .insert(FontFamily::Monospace, vec!["wpmono".to_owned()]);

    ctx.set_fonts(fonts);
}

pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
pub const SPLASH_JPG: &[u8] = include_bytes!("../assets/splash.jpg");

pub fn decode_rgba(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Some((w as usize, h as usize, img.into_raw()))
}

pub fn window_icon() -> Option<eframe::egui::IconData> {
    let (w, h, rgba) = decode_rgba(ICON_PNG)?;
    Some(eframe::egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    })
}

pub fn version_os_lines() -> (String, String) {
    let ver = format!("Version {}", env!("CARGO_PKG_VERSION"));
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        other => other,
    };
    let os_line = format!("{} ({})", os, std::env::consts::ARCH);
    (ver, os_line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_on_the_wordperfect_blue_screen() {
        let palette = PALETTES[DEFAULT_THEME];
        assert_eq!(palette.name, "WordPerfect Blue");
        assert_eq!(palette.bg, Color32::from_rgb(0, 0, 170));
        assert_eq!(palette.fg, Color32::WHITE);
        assert_eq!(palette.bright, Color32::WHITE);
        // The status line and the document share the same blue and white.
        assert_eq!(palette.sel_bg, Color32::WHITE);
        assert_eq!(palette.sel_fg, Color32::from_rgb(0, 0, 170));
    }

    #[test]
    fn chrome_separates_interface_from_document() {
        for p in &PALETTES {
            assert_ne!(p.ui_bg, p.bg, "{} ui_bg must differ from bg", p.name);
            assert_ne!(p.codes_bg, p.bg, "{} codes_bg must differ from bg", p.name);
        }
        assert_eq!(PALETTES[DEFAULT_THEME].ui_hotkey, Color32::from_rgb(176, 0, 0));
    }

    #[test]
    fn embedded_icon_and_splash_decode() {
        let (iw, ih, irgba) = decode_rgba(ICON_PNG).expect("icon.png must decode");
        assert_eq!((iw, ih), (256, 256));
        assert_eq!(irgba[3], 0, "icon corner should be transparent");
        let center = (128 * iw + 128) * 4 + 3;
        assert_eq!(irgba[center], 255, "icon center should be opaque");

        let (sw, sh, _) = decode_rgba(SPLASH_JPG).expect("splash.jpg must decode");
        assert_eq!((sw, sh), (1280, 720));

        assert!(window_icon().is_some());
        let (ver, os_line) = version_os_lines();
        assert!(ver.contains(env!("CARGO_PKG_VERSION")));
        assert!(os_line.contains(std::env::consts::ARCH));
    }

    #[test]
    fn lists_all_35_faces_in_wordperfect_order() {
        assert_eq!(URW_FACES.len(), 35);
        assert_eq!(urw_name(DEFAULT_FONT), "Times-Roman");
        assert_eq!(urw_display(DEFAULT_FONT), "Times Roman");
        assert_eq!(urw_index("Helvetica-Narrow-BoldOblique"), Some(10));
        assert_eq!(urw_index("ZapfDingbats"), Some(34));
        for (i, face) in URW_FACES.iter().enumerate() {
            assert_eq!(urw_index(face.ps_name), Some(i));
            assert!(!face.bytes.is_empty());
        }
        let mut names: Vec<&str> = URW_FACES.iter().map(|f| f.ps_name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 35);
        let shown: Vec<&str> = URW_FACES.iter().map(|f| f.wp_name).collect();
        let mut unique = shown.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), 35, "display names must be unique");
        // Landmarks from the installed WordPerfect's Base Font screen: the
        // families are grouped, and each family runs base, bold, bold
        // oblique, oblique.
        assert_eq!(shown[0], "Courier");
        assert_eq!(shown[4], "Helvetica");
        assert_eq!(shown[8], "Helvetica Narrow");
        assert_eq!(shown[11], "Helvetica Narrow Oblique");
        assert_eq!(shown[12], "New Century Schoolbook");
        assert_eq!(shown[16], "Symbol");
        assert_eq!(shown[17], "Times Roman");
        assert_eq!(shown[21], "URW Bookman Demi Bold");
        assert_eq!(shown[25], "URW Chancery Medium Italic");
        assert_eq!(shown[26], "URW Gothic Book");
        assert_eq!(shown[30], "URW Palatino Bold");
        assert_eq!(shown[34], "Zapf Dingbats");
    }

    #[test]
    fn every_face_loads_in_egui() {
        let ctx = eframe::egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            for face in URW_FACES.iter() {
                let font = eframe::egui::FontId::new(
                    16.0,
                    FontFamily::Name(face.ps_name.into()),
                );
                let sample = match face.ps_name {
                    "Symbol" | "ZapfDingbats" => "ABC 123",
                    _ => "Handgloves 12345",
                };
                let galley = ctx.fonts(|f| {
                    f.layout_no_wrap(
                        sample.to_owned(),
                        font,
                        Color32::WHITE,
                    )
                });
                assert!(galley.size().x > 0.0, "{} did not measure", face.ps_name);
            }
        });
    }

    #[test]
    fn styles_pick_the_family_variation() {
        let roman = urw_index("Times-Roman").unwrap();
        assert_eq!(
            urw_family(roman, Style { bold: true, ..Style::default() }),
            FontFamily::Name("Times-Bold".into())
        );
        assert_eq!(
            urw_family(roman, Style { bold: true, italic: true, ..Style::default() }),
            FontFamily::Name("Times-BoldItalic".into())
        );
        let symbol = urw_index("Symbol").unwrap();
        assert_eq!(
            urw_family(symbol, Style { bold: true, italic: true, ..Style::default() }),
            FontFamily::Name("Symbol".into())
        );
    }

    #[test]
    fn ttf_metrics_match_urw_faces() {
        for (i, face) in URW_FACES.iter().enumerate() {
            let w = ttf_text_width(i, "Handgloves 12345", 12.0);
            if face.is_ttf {
                assert!(w.unwrap_or(0.0) > 0.0, "{} should have TTF metrics", face.ps_name);
            } else {
                assert!(w.is_none(), "{} is OTF and should return None", face.ps_name);
            }
        }
        let courier = urw_index("Courier").unwrap();
        let cw = ttf_text_width(courier, "Hello World!", 12.0).unwrap();
        assert!((cw - 12.0 * 7.2).abs() < 1e-4, "Courier 12pt should be 7.2pt/char, got {cw}");

        let times = urw_index("Times-Roman").unwrap();
        let tw = ttf_text_width(times, " ", 12.0).unwrap();
        assert!((tw - 3.0).abs() < 1e-4, "Times space at 12pt should be 3.0pt, got {tw}");
    }
}