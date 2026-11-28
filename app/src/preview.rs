//! Print preview: lays the document out on letter-size pages with a
//! proportional serif face, then paints one page at a time.

use crate::model::{Align, Doc, Style};
use crate::theme::{self, Palette};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, Vec2};

const FOOTER: f32 = 34.0;
const LINE_LEADING: f32 = 1.2;

fn line_height_for(size: f32, spacing: u8) -> f32 {
    size * LINE_LEADING * (spacing as f32 / 100.0)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub style: Style,
    pub width: f32,
}

#[derive(Clone)]
pub struct Line {
    pub runs: Vec<Run>,
    pub align: Align,
    pub indent: f32,
    pub width: f32,
}

#[derive(Clone, Default)]
pub struct Page {
    pub lines: Vec<Line>,
}

pub struct Preview {
    pub pages: Vec<Page>,
    pub size: f32,
    pub spacing: u8,
    pub title: String,
    pub base_font: usize,
    pub base_size: u8,
    pub paper_w: f32,
    pub paper_h: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

fn measure(ctx: &egui::Context, text: &str, style: Style, size: f32, base_font: usize, base_size: u8) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let font_idx = style.font.unwrap_or(base_font);
    let pt = style
        .size
        .map(|s| (s as f32 / base_size as f32) * size)
        .unwrap_or(size);
    ctx.fonts(|f| {
        f.layout_no_wrap(
            text.to_owned(),
            FontId::new(pt, theme::urw_family(font_idx, style)),
            Color32::WHITE,
        )
        .size()
        .x
    })
}

fn push_run(runs: &mut Vec<Run>, text: &str, style: Style, width: f32) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = runs.last_mut() {
        if last.style == style {
            last.text.push_str(text);
            last.width += width;
            return;
        }
    }
    runs.push(Run {
        text: text.to_string(),
        style,
        width,
    });
}

fn start_page(pages: &mut Vec<Page>, page: &mut Page, y: &mut f32) {
    if !page.lines.is_empty() {
        pages.push(std::mem::take(page));
    }
    *y = 0.0;
}

fn flush_line(
    line: &mut Vec<Run>,
    width: &mut f32,
    align: Align,
    indent: f32,
    page: &mut Page,
    y: &mut f32,
    line_h: f32,
) {
    page.lines.push(Line {
        runs: std::mem::take(line),
        align,
        indent,
        width: *width,
    });
    *y += line_h;
    *width = 0.0;
}

pub fn build(ctx: &egui::Context, doc: &Doc, size: f32, title: &str) -> Preview {
    let base_font = doc.base_font;
    let base_size = doc.base_size;
    let (paper_w, paper_h) = doc.page_dimensions();
    let margin_top = doc.margins.top * 72.0;
    let margin_bottom = doc.margins.bottom * 72.0;
    let margin_left = doc.margins.left * 72.0;
    let margin_right = doc.margins.right * 72.0;
    let space_w = measure(ctx, " ", Style::default(), size, base_font, base_size);
    let usable = (paper_w - margin_left - margin_right).max(size * 6.0);
    let line_h = line_height_for(size, doc.spacing);
    let bottom = (paper_h - margin_top - margin_bottom - FOOTER).max(line_h);

    let mut pages: Vec<Page> = Vec::new();
    let mut page = Page::default();
    let mut y = 0.0f32;

    for para in &doc.paras {
        if para.page_break && !page.lines.is_empty() {
            start_page(&mut pages, &mut page, &mut y);
        }
        let indent_px = para.indent as f32 * size * 0.5;
        let avail = (usable - indent_px).max(size * 6.0);

        // Split into word tokens, each made of styled runs.
        let mut tokens: Vec<Vec<Run>> = Vec::new();
        let mut cur: Vec<Run> = Vec::new();
        for ch in &para.chars {
            if ch.c == ' ' {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            } else {
                let s = ch.c.to_string();
                let w = measure(ctx, &s, ch.style, size, base_font, base_size);
                push_run(&mut cur, &s, ch.style, w);
            }
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }

        let mut line: Vec<Run> = Vec::new();
        let mut width = 0.0f32;

        for tok in tokens {
            let tw: f32 = tok.iter().map(|r| r.width).sum();
            let gap = if width > 0.0 { space_w } else { 0.0 };
            if width + gap + tw > avail && width > 0.0 {
                if y + line_h > bottom {
                    start_page(&mut pages, &mut page, &mut y);
                }
                flush_line(
                    &mut line,
                    &mut width,
                    para.align,
                    indent_px,
                    &mut page,
                    &mut y,
                    line_h,
                );
            }
            if width == 0.0 && tw > avail {
                // Very long token: break it by characters.
                let mut chunk: Vec<Run> = Vec::new();
                let mut chunk_w = 0.0f32;
                for r in tok {
                    for c in r.text.chars() {
                        let s = c.to_string();
                        let cw = measure(ctx, &s, r.style, size, base_font, base_size);
                        if chunk_w + cw > avail && chunk_w > 0.0 {
                            if y + line_h > bottom {
                                start_page(&mut pages, &mut page, &mut y);
                            }
                            page.lines.push(Line {
                                runs: std::mem::take(&mut chunk),
                                align: para.align,
                                indent: indent_px,
                                width: chunk_w,
                            });
                            y += line_h;
                            chunk_w = 0.0;
                        }
                        push_run(&mut chunk, &s, r.style, cw);
                        chunk_w += cw;
                    }
                }
                line = chunk;
                width = chunk_w;
                continue;
            }
            if width > 0.0 {
                push_run(&mut line, " ", Style::default(), space_w);
                width += space_w;
            }
            for r in tok {
                width += r.width;
                push_run(&mut line, &r.text, r.style, r.width);
            }
        }

        if y + line_h > bottom && !page.lines.is_empty() {
            start_page(&mut pages, &mut page, &mut y);
        }
        page.lines.push(Line {
            runs: std::mem::take(&mut line),
            align: para.align,
            indent: indent_px,
            width,
        });
        y += line_h;
    }

    if !page.lines.is_empty() || pages.is_empty() {
        pages.push(page);
    }

    Preview {
        pages,
        size,
        spacing: doc.spacing,
        title: title.to_string(),
        base_font,
        base_size,
        paper_w,
        paper_h,
        margin_top,
        margin_bottom,
        margin_left,
        margin_right,
    }
}

pub fn build_for_test(doc: &Doc) -> Preview {
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut prev = None;
    let _ = ctx.run(Default::default(), |ctx| {
        prev = Some(build(ctx, doc, 12.0, &doc.name));
    });
    prev.expect("preview build")
}

impl Preview {
    pub fn line_height(&self) -> f32 {
        line_height_for(self.size, self.spacing)
    }
}

pub fn draw(
    _ctx: &egui::Context,
    painter: &egui::Painter,
    preview: &Preview,
    page_index: usize,
    area: Rect,
    pal: &Palette,
) {
    let max_w = area.width() - 100.0;
    let max_h = area.height() - 96.0;
    let scale = (max_w / preview.paper_w)
        .min(max_h / preview.paper_h)
        .clamp(0.2, 1.25);
    let size = Vec2::new(preview.paper_w * scale, preview.paper_h * scale);
    let center = Pos2::new(area.center().x, area.center().y - 8.0);
    let paper = Rect::from_center_size(center, size);

    painter.rect_filled(
        Rect::from_min_max(paper.min + Vec2::new(8.0, 10.0), paper.max + Vec2::new(8.0, 10.0)),
        1.0,
        Color32::from_black_alpha(90),
    );
    painter.rect_filled(paper, 1.0, pal.paper);
    painter.rect_stroke(
        paper,
        1.0,
        Stroke::new(1.0_f32, Color32::from_rgb(150, 150, 150)),
        egui::StrokeKind::Inside,
    );

    let clip = painter.with_clip_rect(paper);
    let page = preview.pages.get(page_index.min(preview.pages.len().saturating_sub(1)));
    if let Some(page) = page {
        let mut y = paper.top() + preview.margin_top * scale;
        let line_h = preview.line_height();
        let usable = (preview.paper_w - preview.margin_left - preview.margin_right).max(preview.size * 6.0);
        for line in &page.lines {
            let align_offset = match line.align {
                Align::Left => 0.0,
                Align::Center => ((usable - line.indent - line.width) * 0.5).max(0.0),
                Align::Right => (usable - line.indent - line.width).max(0.0),
            };
            let mut x = paper.left() + (preview.margin_left + line.indent + align_offset) * scale;
            for run in &line.runs {
                let font_idx = run.style.font.unwrap_or(preview.base_font);
                let pt = run
                    .style
                    .size
                    .map(|s| (s as f32 / preview.base_size as f32) * preview.size * scale)
                    .unwrap_or(preview.size * scale);
                let font = FontId::new(
                    pt,
                    theme::urw_family(font_idx, run.style),
                );
                clip.text(
                    Pos2::new(x, y),
                    Align2::LEFT_TOP,
                    &run.text,
                    font.clone(),
                    pal.paper_ink,
                );
                let w = run.width * scale;
                if run.style.underline {
                    let uy = y + preview.size * scale * 1.03;
                    clip.line_segment(
                        [Pos2::new(x, uy), Pos2::new(x + w, uy)],
                        Stroke::new((preview.size * scale * 0.055).max(0.6), pal.paper_ink),
                    );
                }
                x += w;
            }
            y += line_h * scale;
        }
        // Page number in the quiet area at the foot of the sheet.
        let num_y = (preview.margin_bottom * 0.42).clamp(16.0, 30.0) * scale;
        clip.text(
            Pos2::new(paper.center().x, paper.bottom() - num_y),
            Align2::CENTER_CENTER,
            format!("{}", page_index + 1),
            FontId::new(
                10.0 * scale,
                theme::urw_family(preview.base_font, Style::default()),
            ),
            pal.paper_dim,
        );
    }
}