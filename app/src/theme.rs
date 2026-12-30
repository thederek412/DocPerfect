//! Colours and embedded fonts. The terminal screen uses Adwaita Mono, a crisp
//! fixed-cell typeface with broad Unicode coverage; the printed page uses the
//! URW Base 35 faces.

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

pub const PALETTES: [Palette; 6] = [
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
    // Tokyo Night (Night variant) using the palette's canonical midnight
    // blue-black, soft periwinkle text, blue selection, and purple accents.
    Palette {
        name: "Tokyo Night",
        bg: Color32::from_rgb(26, 27, 38),
        fg: Color32::from_rgb(192, 202, 245),
        bright: Color32::from_rgb(215, 222, 255),
        dim: Color32::from_rgb(169, 177, 214),
        sel_bg: Color32::from_rgb(122, 162, 247),
        sel_fg: Color32::from_rgb(26, 27, 38),
        mark: Color32::from_rgb(247, 118, 142),
        ui_bg: Color32::from_rgb(36, 40, 59),
        ui_fg: Color32::from_rgb(192, 202, 245),
        ui_bright: Color32::WHITE,
        ui_dim: Color32::from_rgb(169, 177, 214),
        ui_hotkey: Color32::from_rgb(187, 154, 247),
        ui_sel_bg: Color32::from_rgb(122, 162, 247),
        ui_sel_fg: Color32::from_rgb(26, 27, 38),
        ui_border: Color32::from_rgb(65, 72, 104),
        ui_hi: Color32::from_rgb(84, 92, 126),
        codes_bg: Color32::from_rgb(22, 22, 30),
        paper: Color32::from_rgb(252, 250, 243),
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

/// Index of the bundled Zapf Dingbats face in `URW_FACES`.
pub const ZAPF_DINGBATS: usize = 34;

/// The Zapf Dingbats face encodes its ornaments in the font's own 8-bit
/// slots (as listed by `D050000L.otf`'s cmap), not the Unicode dingbat block.
pub fn is_zapf_dingbat_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x21..=0x7E | 0x80..=0x8D | 0xA1..=0xEF | 0xF1..=0xFE
    )
}

/// Every printable Zapf Dingbats slot, in ascending code order.
pub fn zapf_dingbat_codes() -> Vec<char> {
    (0x21u32..=0xFE)
        .filter_map(char::from_u32)
        .filter(|c| is_zapf_dingbat_char(*c))
        .collect()
}

pub fn is_dingbat_face(index: usize) -> bool {
    URW_FACES
        .get(index)
        .is_some_and(|face| face.family == "ZapfDingbats")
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

#[derive(Clone, Copy)]
struct FractionMetrics {
    half_adv: f32,
    half_x_min: f32,
    half_x_max: f32,
    half_y_min: f32,
    half_y_max: f32,
    bar_stroke: f32,
    sup_y_min: f32,
    sup_y_max: f32,
    slash_mid: f32,
    mono_slash_mid: f32,
    sup_adv: f32,
    sup_x_min: f32,
    sup_x_max: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct FractionSlashLine {
    /// Bottom-left `(x0, y0)` to top-right `(x1, y1)` in points relative to `(x, baseline_y)`,
    /// with positive `y` upward (PDF convention; egui uses `baseline_y - y * scale`).
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub stroke_pt: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ComposedFraction {
    pub num: &'static str,
    pub slash: &'static str,
    pub den: &'static str,
    pub digit_pt: f32,
    pub slash_pt: f32,
    pub num_dx: f32,
    pub slash_dx: f32,
    pub den_dx: f32,
    /// Positive upward shift in points for the numerator (PDF `y + num_rise`, egui `- num_rise`).
    pub num_rise: f32,
    /// Positive upward shift in points for the slash (PDF `y + slash_rise`, egui `- slash_rise`).
    pub slash_rise: f32,
    /// Positive downward shift in points for the denominator
    /// (egui: `y + den_drop`; PDF: `y - den_drop`).
    pub den_drop: f32,
    /// Per-digit horizontal step in points for multi-digit denominators
    /// in monospace URW faces (e.g. `⅒` in Courier); `None` means draw `den` as one string.
    pub mono_den_step: Option<f32>,
    /// Drawn stroke-weight-matched slash segment for monospace faces (`Courier`).
    /// Proportional faces leave this `None` and draw their native `⁄` glyph.
    pub slash_line: Option<FractionSlashLine>,
    pub width: f32,
}

struct TtfMetrics {
    data: &'static [u8],
    units_per_em: u16,
    hmtx_off: usize,
    num_h_metrics: usize,
    cmap4_off: Option<usize>,
    cmap12_off: Option<usize>,
    loca: Option<(usize, usize)>,
    glyf: Option<(usize, usize)>,
    index_to_loc_fmt: i16,
    fraction: Option<FractionMetrics>,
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
        let mut loca = None;
        let mut glyf = None;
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
                b"loca" => loca = Some((off, len)),
                b"glyf" => glyf = Some((off, len)),
                _ => {}
            }
        }
        let (head_off, _) = head?;
        let (hhea_off, _) = hhea?;
        let (hmtx_off, hmtx_len) = hmtx?;
        let (cmap_off, _) = cmap?;

        let units_per_em = be_u16(data, head_off + 18)?;
        let index_to_loc_fmt = be_i16(data, head_off + 50).unwrap_or(-1);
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
        let mut metrics = Self {
            data,
            units_per_em,
            hmtx_off,
            num_h_metrics,
            cmap4_off,
            cmap12_off,
            loca,
            glyf,
            index_to_loc_fmt,
            fraction: None,
        };
        metrics.fraction = metrics.compute_fraction_metrics();
        Some(metrics)
    }

    fn glyph_bbox(&self, gid: u16) -> Option<(i16, i16, i16, i16)> {
        let (loca_off, loca_len) = self.loca?;
        let (glyf_off, glyf_len) = self.glyf?;
        let (o1, o2) = match self.index_to_loc_fmt {
            0 => {
                let idx = gid as usize * 2;
                if idx + 4 > loca_len {
                    return None;
                }
                let a = be_u16(self.data, loca_off + idx)? as usize * 2;
                let b = be_u16(self.data, loca_off + idx + 2)? as usize * 2;
                (a, b)
            }
            1 => {
                let idx = gid as usize * 4;
                if idx + 8 > loca_len {
                    return None;
                }
                let a = be_u32(self.data, loca_off + idx)? as usize;
                let b = be_u32(self.data, loca_off + idx + 4)? as usize;
                (a, b)
            }
            _ => return None,
        };
        if o1 >= o2 || o2 > glyf_len || o2 - o1 < 10 {
            return None;
        }
        let base = glyf_off.checked_add(o1)?;
        let x_min = be_i16(self.data, base + 2)?;
        let y_min = be_i16(self.data, base + 4)?;
        let x_max = be_i16(self.data, base + 6)?;
        let y_max = be_i16(self.data, base + 8)?;
        Some((x_min, y_min, x_max, y_max))
    }

    fn compute_fraction_metrics(&self) -> Option<FractionMetrics> {
        let half_gid = self.glyph_id('½');
        let slash_gid = self.glyph_id('⁄');
        if half_gid == 0 || slash_gid == 0 {
            return None;
        }
        for sup in ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'] {
            if self.glyph_id(sup) == 0 {
                return None;
            }
        }
        let sup1_gid = self.glyph_id('¹');
        let sup3_gid = self.glyph_id('³');
        let (half_x_min, half_y_min, half_x_max, half_y_max) = self.glyph_bbox(half_gid)?;
        let (slash_x_min, _, slash_x_max, _) = self.glyph_bbox(slash_gid)?;
        let (sup1_x_min, sup1_y_min, _, sup1_y_max) = self.glyph_bbox(sup1_gid)?;
        let (_, _, sup3_x_max, _) = self.glyph_bbox(sup3_gid)?;

        let upem = self.units_per_em as f32;
        let bar_stroke = {
            let hyphen_gid = self.glyph_id('-');
            if hyphen_gid != 0 {
                self.glyph_bbox(hyphen_gid)
                    .map(|(_, y0, _, y1)| ((y1 - y0).max(1) as f32) / upem)
                    .unwrap_or(0.052)
            } else {
                0.052
            }
        };
        let half_raw = be_u16(
            self.data,
            self.hmtx_off + (half_gid as usize).min(self.num_h_metrics - 1) * 4,
        )? as u32;
        let sup_raw = be_u16(
            self.data,
            self.hmtx_off + (sup1_gid as usize).min(self.num_h_metrics - 1) * 4,
        )? as u32;
        // Match `advance_1000`'s PDF integer width scaling so composed fractions
        // match native `½` to the exact sub-point across all URW faces.
        let half_adv = ((half_raw * 1000) / self.units_per_em as u32) as f32 / 1000.0;
        let sup_adv = ((sup_raw * 1000) / self.units_per_em as u32) as f32 / 1000.0;
        let slash_mid = (slash_x_min as f32 + slash_x_max as f32) / (2.0 * upem);
        let ascii_slash_gid = self.glyph_id('/');
        let mono_slash_mid = if ascii_slash_gid != 0 {
            self.glyph_bbox(ascii_slash_gid)
                .map(|(x0, _, x1, _)| (x0 as f32 + x1 as f32) / (2.0 * upem))
                .unwrap_or(slash_mid)
        } else {
            slash_mid
        };
        Some(FractionMetrics {
            half_adv,
            half_x_min: half_x_min as f32 / upem,
            half_x_max: half_x_max as f32 / upem,
            half_y_min: half_y_min as f32 / upem,
            half_y_max: half_y_max as f32 / upem,
            bar_stroke,
            sup_y_min: sup1_y_min as f32 / upem,
            sup_y_max: sup1_y_max as f32 / upem,
            slash_mid,
            mono_slash_mid,
            sup_adv,
            sup_x_min: sup1_x_min as f32 / upem,
            sup_x_max: sup3_x_max as f32 / upem,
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
        if ch == '\u{00AD}' {
            return 0;
        }
        let lookup_ch = if ch == '\u{00A0}' && self.glyph_id(ch) == 0 {
            ' '
        } else {
            ch
        };
        let gid = self.glyph_id(lookup_ch) as usize;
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

const DEJAVU_SERIF_BYTES: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/DejaVuSerif.ttf"),
    include_bytes!("../assets/fonts/DejaVuSerif-Bold.ttf"),
    include_bytes!("../assets/fonts/DejaVuSerif-Italic.ttf"),
    include_bytes!("../assets/fonts/DejaVuSerif-BoldItalic.ttf"),
];

const DEJAVU_MONO_BYTES: [&[u8]; 4] = [
    include_bytes!("../assets/fonts/DejaVuSansMono.ttf"),
    include_bytes!("../assets/fonts/DejaVuSansMono-Bold.ttf"),
    include_bytes!("../assets/fonts/DejaVuSansMono-Oblique.ttf"),
    include_bytes!("../assets/fonts/DejaVuSansMono-BoldOblique.ttf"),
];

fn fallback_style_idx(bold: bool, italic: bool) -> usize {
    match (bold, italic) {
        (false, false) => 0,
        (true, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    }
}

pub fn dejavu_serif_bytes(style_idx: usize) -> &'static [u8] {
    DEJAVU_SERIF_BYTES[style_idx.min(3)]
}

pub fn dejavu_mono_bytes(style_idx: usize) -> &'static [u8] {
    DEJAVU_MONO_BYTES[style_idx.min(3)]
}

fn dejavu_serif_metrics_cache() -> &'static [Option<TtfMetrics>] {
    static CACHE: OnceLock<Vec<Option<TtfMetrics>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        DEJAVU_SERIF_BYTES
            .iter()
            .map(|b| TtfMetrics::parse(b))
            .collect()
    })
}

fn dejavu_mono_metrics_cache() -> &'static [Option<TtfMetrics>] {
    static CACHE: OnceLock<Vec<Option<TtfMetrics>>> = OnceLock::new();
    CACHE.get_or_init(|| {
        DEJAVU_MONO_BYTES
            .iter()
            .map(|b| TtfMetrics::parse(b))
            .collect()
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedFont {
    Urw(usize),
    DejaVuMono(usize),
    DejaVuSerif(usize),
}

pub fn resolve_char_font(face_idx: usize, ch: char) -> ResolvedFont {
    let face_idx = face_idx.min(URW_FACES.len() - 1);
    if matches!(ch, '\u{00AD}' | '\u{00A0}') {
        return ResolvedFont::Urw(face_idx);
    }
    let face = &URW_FACES[face_idx];
    if !face.is_ttf {
        return ResolvedFont::Urw(face_idx);
    }
    if let Some(Some(m)) = ttf_metrics_cache().get(face_idx) {
        if m.glyph_id(ch) != 0 {
            return ResolvedFont::Urw(face_idx);
        }
    }
    let sidx = fallback_style_idx(face.bold, face.italic);
    let has_mono = dejavu_mono_metrics_cache()
        .get(sidx)
        .and_then(|o| o.as_ref())
        .map(|m| m.glyph_id(ch) != 0)
        .unwrap_or(false);
    let has_serif = dejavu_serif_metrics_cache()
        .get(sidx)
        .and_then(|o| o.as_ref())
        .map(|m| m.glyph_id(ch) != 0)
        .unwrap_or(false);
    if face.mono {
        if has_mono {
            ResolvedFont::DejaVuMono(sidx)
        } else if has_serif {
            ResolvedFont::DejaVuSerif(sidx)
        } else {
            ResolvedFont::Urw(face_idx)
        }
    } else if has_serif {
        ResolvedFont::DejaVuSerif(sidx)
    } else if has_mono {
        ResolvedFont::DejaVuMono(sidx)
    } else {
        ResolvedFont::Urw(face_idx)
    }
}

fn metrics_for_resolved(resolved: ResolvedFont) -> Option<&'static TtfMetrics> {
    match resolved {
        ResolvedFont::Urw(idx) => ttf_metrics_cache().get(idx)?.as_ref(),
        ResolvedFont::DejaVuMono(sidx) => dejavu_mono_metrics_cache().get(sidx)?.as_ref(),
        ResolvedFont::DejaVuSerif(sidx) => dejavu_serif_metrics_cache().get(sidx)?.as_ref(),
    }
}

pub fn resolved_text_width(resolved: ResolvedFont, text: &str, pt: f32) -> Option<f32> {
    let metrics = metrics_for_resolved(resolved)?;
    Some(metrics.text_width(text, pt))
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

fn vulgar_fraction_parts(ch: char) -> Option<(&'static str, &'static str)> {
    match ch {
        '⅓' => Some(("¹", "³")),
        '⅔' => Some(("²", "³")),
        '⅕' => Some(("¹", "⁵")),
        '⅖' => Some(("²", "⁵")),
        '⅗' => Some(("³", "⁵")),
        '⅘' => Some(("⁴", "⁵")),
        '⅙' => Some(("¹", "⁶")),
        '⅚' => Some(("⁵", "⁶")),
        '⅐' => Some(("¹", "⁷")),
        '⅑' => Some(("¹", "⁹")),
        '⅒' => Some(("¹", "¹⁰")),
        '↉' => Some(("⁰", "³")),
        _ => None,
    }
}

/// Compose a missing vulgar fraction using the URW face's own built-in
/// superior digits and fraction slash (`⁄`), driven by its `glyf` and `hmtx`
/// metrics. Returns `None` if the face is OTF, already has a native glyph for
/// `ch`, or lacks the required fraction components.
pub fn compose_fraction(face_idx: usize, ch: char, pt: f32) -> Option<ComposedFraction> {
    let face_idx = face_idx.min(URW_FACES.len() - 1);
    let face = &URW_FACES[face_idx];
    if !face.is_ttf {
        return None;
    }
    let primary = ttf_metrics_cache().get(face_idx)?.as_ref()?;
    if primary.glyph_id(ch) != 0 {
        return None;
    }
    let (num, den) = vulgar_fraction_parts(ch)?;
    let fm = primary.fraction?;
    let den_chars = den.chars().count();
    let (
        slash,
        digit_pt,
        slash_pt,
        num_dx_em,
        slash_dx_em,
        den_dx_em,
        num_rise_em,
        slash_rise_em,
        den_drop_em,
        mono_den_step,
        slash_line,
        width_em,
    ) = if face.mono {
        let d_scale = 0.78_f32;
        let s_scale = 0.85_f32;
        let (mono_step, w_em) = if den_chars > 1 {
            let step_em = 0.24_f32;
            (
                Some(step_em * pt),
                fm.half_adv + (den_chars - 1) as f32 * step_em,
            )
        } else {
            (None, fm.half_adv)
        };
        let cx_em = (fm.half_x_min + fm.half_x_max) * 0.5;
        let half_span = if face.italic { 0.20_f32 } else { 0.175_f32 } * pt;
        let base_stroke = if fm.bar_stroke > 0.01 {
            fm.bar_stroke
        } else if face.bold {
            0.088
        } else {
            0.052
        };
        let stroke_pt = (base_stroke * if face.bold { 0.80 } else { 0.96 } * pt).max(0.048 * pt);
        let sline = FractionSlashLine {
            x0: cx_em * pt - half_span,
            y0: fm.half_y_min * pt,
            x1: cx_em * pt + half_span,
            y1: fm.half_y_max * pt,
            stroke_pt,
        };
        (
            "/",
            pt * d_scale,
            pt * s_scale,
            fm.half_x_min - fm.sup_x_min * d_scale,
            cx_em - fm.mono_slash_mid * s_scale,
            fm.half_x_max - fm.sup_x_max * d_scale,
            fm.sup_y_max * (1.0 - d_scale),
            0.055_f32,
            fm.sup_y_min * d_scale,
            mono_step,
            Some(sline),
            w_em,
        )
    } else {
        let w_em = if den_chars > 1 {
            fm.half_adv + (den_chars - 1) as f32 * fm.sup_adv
        } else {
            fm.half_adv
        };
        (
            "⁄",
            pt,
            pt,
            0.0,
            (fm.half_x_min + fm.half_x_max) * 0.5 - fm.slash_mid,
            fm.half_x_max - fm.sup_x_max,
            0.0,
            0.0,
            fm.sup_y_min,
            None,
            None,
            w_em,
        )
    };
    Some(ComposedFraction {
        num,
        slash,
        den,
        digit_pt,
        slash_pt,
        num_dx: num_dx_em * pt,
        slash_dx: slash_dx_em * pt,
        den_dx: den_dx_em * pt,
        num_rise: num_rise_em * pt,
        slash_rise: slash_rise_em * pt,
        den_drop: den_drop_em * pt,
        mono_den_step,
        slash_line,
        width: width_em * pt,
    })
}

/// Exact horizontal advance width (in points) for `text` using the bundled
/// TrueType `hmtx` table and PDF 1000-unit scaling, composing missing vulgar
/// fractions natively from the primary URW face and falling back per glyph to
/// the matching DejaVu face for other missing symbols.
/// Returns `None` for the two OpenType symbol faces (`Symbol`, `ZapfDingbats`).
pub fn ttf_text_width(face_idx: usize, text: &str, pt: f32) -> Option<f32> {
    let primary = ttf_metrics_cache().get(face_idx)?.as_ref()?;
    let mut total = 0.0_f32;
    for ch in text.chars() {
        if ch == '\u{00AD}' {
            continue;
        }
        if let Some(cf) = compose_fraction(face_idx, ch, pt) {
            total += cf.width;
        } else {
            let m = metrics_for_resolved(resolve_char_font(face_idx, ch)).unwrap_or(primary);
            total += m.advance_1000(ch) as f32 * pt / 1000.0;
        }
    }
    Some(total)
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

    let emoji_fallbacks: Vec<String> = ["NotoEmoji-Regular", "emoji-icon-font"]
        .into_iter()
        .filter(|name| fonts.font_data.contains_key(*name))
        .map(str::to_owned)
        .collect();

    let serif_names = ["wpserif", "wpserifb", "wpserifi", "wpserifbi"];
    let mono_fb_names = ["wpfbmono", "wpfbmonob", "wpfbmonoi", "wpfbmonobi"];
    let editor_faces: [(&str, &'static [u8], usize); 4] = [
        ("wpmono", include_bytes!("../assets/fonts/AdwaitaMono-Regular.ttf"), 0),
        ("wpmonob", include_bytes!("../assets/fonts/AdwaitaMono-Bold.ttf"), 1),
        ("wpmonoi", include_bytes!("../assets/fonts/AdwaitaMono-Italic.ttf"), 2),
        (
            "wpmonobi",
            include_bytes!("../assets/fonts/AdwaitaMono-BoldItalic.ttf"),
            3,
        ),
    ];

    for i in 0..4 {
        fonts.font_data.insert(
            serif_names[i].to_owned(),
            Arc::new(FontData::from_static(DEJAVU_SERIF_BYTES[i])),
        );
        fonts.font_data.insert(
            mono_fb_names[i].to_owned(),
            Arc::new(FontData::from_static(DEJAVU_MONO_BYTES[i])),
        );

        fonts.families.insert(
            family(serif_names[i]),
            vec![serif_names[i].to_owned(), mono_fb_names[i].to_owned()],
        );
        fonts.families.insert(
            family(mono_fb_names[i]),
            vec![mono_fb_names[i].to_owned(), serif_names[i].to_owned()],
        );
    }

    for (name, bytes, sidx) in editor_faces {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        let mut chain = vec![name.to_owned(), serif_names[sidx].to_owned()];
        chain.extend(emoji_fallbacks.iter().cloned());
        fonts.families.insert(family(name), chain);
    }

    // Each PostScript name is its own family so the chooser can list and draw
    // every face exactly as WordPerfect named it.
    for face in URW_FACES.iter() {
        fonts.font_data.insert(
            face.ps_name.to_owned(),
            Arc::new(FontData::from_static(face.bytes)),
        );
        let sidx = fallback_style_idx(face.bold, face.italic);
        let mono_fb = mono_fb_names[sidx];
        let serif_fb = serif_names[sidx];
        let chain = if face.mono {
            vec![
                face.ps_name.to_owned(),
                mono_fb.to_owned(),
                serif_fb.to_owned(),
            ]
        } else {
            vec![
                face.ps_name.to_owned(),
                serif_fb.to_owned(),
                mono_fb.to_owned(),
            ]
        };
        fonts.families.insert(family(face.ps_name), chain);
    }

    let mut default_mono = vec!["wpmono".to_owned(), "wpserif".to_owned()];
    default_mono.extend(emoji_fallbacks);
    fonts.families.insert(FontFamily::Monospace, default_mono);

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
    fn tokyo_night_palette_uses_canonical_colours() {
        let tokyo = PALETTES
            .iter()
            .find(|p| p.name == "Tokyo Night")
            .expect("Tokyo Night palette");
        assert_eq!(tokyo.bg, Color32::from_rgb(26, 27, 38));
        assert_eq!(tokyo.fg, Color32::from_rgb(192, 202, 245));
        assert_eq!(tokyo.sel_bg, Color32::from_rgb(122, 162, 247));
        assert_eq!(tokyo.mark, Color32::from_rgb(247, 118, 142));
        assert_eq!(tokyo.ui_sel_bg, Color32::from_rgb(122, 162, 247));
        assert_eq!(tokyo.ui_hotkey, Color32::from_rgb(187, 154, 247));
        assert_eq!(tokyo.paper, Color32::from_rgb(252, 250, 243));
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

    #[test]
    fn unicode_fractions_resolve_and_measure_without_notdef() {
        let missing_fracs = ['⅓', '⅔', '⅕', '⅖', '⅗', '⅘', '⅙', '⅚', '⅐', '⅑', '⅒'];
        for (idx, face) in URW_FACES.iter().enumerate() {
            if face.is_ttf {
                for ch in missing_fracs {
                    assert!(
                        compose_fraction(idx, ch, 12.0).is_some(),
                        "expected composed fraction for {ch} in {}",
                        face.ps_name
                    );
                }
                for native in ['¼', '½', '¾', '⅛'] {
                    assert!(
                        compose_fraction(idx, native, 12.0).is_none(),
                        "native glyph {native} should not be overridden in {}",
                        face.ps_name
                    );
                }
            } else {
                assert!(
                    compose_fraction(idx, '⅓', 12.0).is_none(),
                    "OTF face {} should not compose fractions",
                    face.ps_name
                );
            }
        }

        let times = urw_index("Times-Roman").unwrap();
        let times_third_w = ttf_text_width(times, "⅓", 12.0).unwrap();
        let times_half_w = ttf_text_width(times, "½", 12.0).unwrap();
        assert!(
            (times_third_w - times_half_w).abs() < 1e-4,
            "Times ⅓ width {times_third_w} != ½ width {times_half_w}"
        );
        assert!(
            (times_third_w - 9.0).abs() < 1e-4,
            "Times ⅓ at 12pt should be 9.0pt, got {times_third_w}"
        );

        let courier = urw_index("Courier").unwrap();
        let courier_w = ttf_text_width(courier, "⅓", 12.0).unwrap();
        let courier_half_w = ttf_text_width(courier, "½", 12.0).unwrap();
        assert!(
            (courier_w - courier_half_w).abs() < 1e-3,
            "Courier ⅓ width {courier_w} != ½ width {courier_half_w}"
        );
        assert!(
            (courier_w - 7.2).abs() < 0.01,
            "Courier ⅓ at 12pt should be ~7.2pt, got {courier_w}"
        );

        // Non-fraction symbols still fall back to DejaVu cleanly.
        assert_eq!(resolve_char_font(times, '✓'), ResolvedFont::DejaVuMono(0));

        let ctx = eframe::egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let font = eframe::egui::FontId::new(16.0, FontFamily::Name("wpmono".into()));
            let (third_g, q_g) = ctx.fonts(|f| {
                (
                    f.layout_no_wrap("⅓".to_owned(), font.clone(), Color32::WHITE),
                    f.layout_no_wrap("?".to_owned(), font, Color32::WHITE),
                )
            });
            assert!(third_g.size().x > 0.0, "wpmono ⅓ must measure > 0");
            let third_uv = third_g.rows[0].glyphs[0].uv_rect;
            let q_uv = q_g.rows[0].glyphs[0].uv_rect;
            assert_ne!(
                third_uv, q_uv,
                "wpmono ⅓ rendered with the '?' replacement glyph uv_rect"
            );
        });
    }

    #[test]
    fn zapf_dingbats_codes_and_font_render_in_egui() {
        assert_eq!(ZAPF_DINGBATS, urw_index("ZapfDingbats").unwrap());
        assert!(is_dingbat_face(ZAPF_DINGBATS));
        assert!(!is_dingbat_face(DEFAULT_FONT));
        assert!(is_zapf_dingbat_char('!'));
        assert!(is_zapf_dingbat_char('a'));
        assert!(is_zapf_dingbat_char('\u{00A1}'));
        assert!(!is_zapf_dingbat_char(' '));
        assert!(!is_zapf_dingbat_char('✂'));
        let codes = zapf_dingbat_codes();
        assert_eq!(codes.len(), 201);
        assert_eq!(codes.first().copied(), Some('!'));
        assert_eq!(codes.last().copied(), Some('\u{00FE}'));

        let ctx = eframe::egui::Context::default();
        install_fonts(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let font = eframe::egui::FontId::new(
                24.0,
                FontFamily::Name(URW_FACES[ZAPF_DINGBATS].ps_name.into()),
            );
            for c in [codes[0], codes[40], *codes.last().unwrap()] {
                let galley = ctx.fonts(|f| {
                    f.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)
                });
                assert!(galley.size().x > 0.0, "dingbat {c:?} did not measure");
                let row = &galley.rows[0];
                let glyph = &row.glyphs[0];
                assert!(
                    glyph.uv_rect.size.x > 0.0 && glyph.uv_rect.size.y > 0.0,
                    "dingbat {c:?} has empty glyph rect"
                );
            }
        });
    }

    #[test]
    fn courier_fractions_use_stroke_slash_line_and_special_spaces_stay_primary() {
        let times = urw_index("Times-Roman").unwrap();
        let cf_times = compose_fraction(times, '⅓', 12.0).unwrap();
        assert!(cf_times.slash_line.is_none(), "proportional face should keep native slash");

        for name in ["Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique"] {
            let idx = urw_index(name).unwrap();
            let cf = compose_fraction(idx, '⅓', 12.0).unwrap();
            let sl = cf.slash_line.expect("Courier face should emit vector slash line");
            assert!(sl.stroke_pt > 0.4 && sl.stroke_pt < 2.0, "{name} stroke_pt={}", sl.stroke_pt);
            assert!(sl.y1 > sl.y0 && sl.x1 > sl.x0, "{name} slash should rise left-to-right");
        }
        let reg_sl = compose_fraction(urw_index("Courier").unwrap(), '⅓', 12.0)
            .unwrap()
            .slash_line
            .unwrap();
        let bold_sl = compose_fraction(urw_index("Courier-Bold").unwrap(), '⅓', 12.0)
            .unwrap()
            .slash_line
            .unwrap();
        assert!(
            bold_sl.stroke_pt > reg_sl.stroke_pt,
            "Courier Bold slash ({}) should be heavier than Regular ({})",
            bold_sl.stroke_pt,
            reg_sl.stroke_pt
        );

        assert_eq!(resolve_char_font(times, '\u{00A0}'), ResolvedFont::Urw(times));
        assert_eq!(resolve_char_font(times, '\u{00AD}'), ResolvedFont::Urw(times));
        let shy_w = ttf_text_width(times, "\u{00AD}", 12.0).unwrap();
        assert!(shy_w.abs() < 1e-6, "soft hyphen must measure 0 width, got {shy_w}");
        let nbsp_w = ttf_text_width(times, "\u{00A0}", 12.0).unwrap();
        let sp_w = ttf_text_width(times, " ", 12.0).unwrap();
        assert!((nbsp_w - sp_w).abs() < 1e-4, "NBSP width {nbsp_w} should match space {sp_w}");
    }
}