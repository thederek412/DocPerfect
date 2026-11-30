//! Colours and embedded fonts. The terminal screen uses Terminus, a crisp
//! character-cell typeface with the same 12-by-24 cell as the original
//! terminal display; the printed page keeps a serif face.

use crate::model::Style;
use eframe::egui::{Color32, FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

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
    pub paper: Color32,
    pub paper_ink: Color32,
    pub paper_dim: Color32,
}

/// The look the program opens with: the classic WordPerfect editing screen,
/// white letters on the standard VGA blue (0, 0, 170). The status line at the
/// foot uses the same blue and white.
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
}