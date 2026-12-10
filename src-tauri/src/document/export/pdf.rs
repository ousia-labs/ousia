use anyhow::{bail, Context, Result};
use printpdf::{
    Color, Greyscale, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage,
    PdfParseErrorSeverity, PdfSaveOptions, Point, Pt, TextItem,
};
use ttf_parser::Face;

use super::ExportDocument;

const REGULAR_FONT: &[u8] = include_bytes!("fonts/FiraSans-Regular.ttf");
const BOLD_FONT: &[u8] = include_bytes!("fonts/FiraSans-Bold.ttf");
const PAGE_WIDTH_MM: f32 = 210.0;
const PAGE_HEIGHT_MM: f32 = 297.0;
const PAGE_WIDTH_PT: f32 = 595.28;
const PAGE_HEIGHT_PT: f32 = 841.89;
const MARGIN_PT: f32 = 56.0;
const TITLE_SIZE_PT: f32 = 20.0;
const TITLE_LINE_HEIGHT_PT: f32 = 26.0;
const TITLE_MAX_WIDTH_PT: f32 = 420.0;
const BODY_SIZE_PT: f32 = 11.5;
const BODY_LINE_HEIGHT_PT: f32 = 17.0;

#[derive(Clone, Copy)]
struct LineStyle<'a> {
    font: &'a printpdf::FontId,
    size: f32,
    line_height: f32,
}

struct PageLayout {
    pages: Vec<Vec<Op>>,
    y: f32,
}

impl PageLayout {
    fn new() -> Self {
        Self {
            pages: vec![Vec::new()],
            y: PAGE_HEIGHT_PT - MARGIN_PT,
        }
    }

    fn add_space(&mut self, points: f32) {
        self.y -= points;
    }

    fn add_line(&mut self, text: String, style: LineStyle<'_>, x: f32) {
        if self.y - style.line_height < MARGIN_PT {
            self.pages.push(Vec::new());
            self.y = PAGE_HEIGHT_PT - MARGIN_PT;
        }
        self.pages
            .last_mut()
            .expect("a PDF always has a page")
            .extend([
                Op::StartTextSection,
                Op::SetFillColor {
                    col: Color::Greyscale(Greyscale::new(0.12, None)),
                },
                Op::SetFont {
                    font: PdfFontHandle::External(style.font.clone()),
                    size: Pt(style.size),
                },
                Op::SetTextCursor {
                    pos: Point {
                        x: Pt(x),
                        y: Pt(self.y - style.size),
                    },
                },
                Op::ShowText {
                    items: vec![TextItem::Text(text)],
                },
                Op::EndTextSection,
            ]);
        self.y -= style.line_height;
    }
}

pub(super) fn render(document: &ExportDocument) -> Result<Vec<u8>> {
    let regular_face = Face::parse(REGULAR_FONT, 0).context("The bundled PDF font is invalid.")?;
    let bold_face = Face::parse(BOLD_FONT, 0).context("The bundled PDF title font is invalid.")?;

    let mut font_warnings = Vec::new();
    let regular = ParsedFont::from_bytes(REGULAR_FONT, 0, &mut font_warnings)
        .context("Could not load the bundled PDF font.")?;
    let bold = ParsedFont::from_bytes(BOLD_FONT, 0, &mut font_warnings)
        .context("Could not load the bundled PDF title font.")?;

    let mut pdf = PdfDocument::new(if document.title.trim().is_empty() {
        "Ousia document"
    } else {
        document.title.trim()
    });
    let regular_id = pdf.add_font(&regular);
    let bold_id = pdf.add_font(&bold);
    let max_width = PAGE_WIDTH_PT - (MARGIN_PT * 2.0);
    let mut layout = PageLayout::new();

    if !document.title.trim().is_empty() {
        for line in wrap_text(
            document.title.trim(),
            &bold_face,
            TITLE_SIZE_PT,
            TITLE_MAX_WIDTH_PT,
        ) {
            let line_width = text_width(&line, &bold_face, TITLE_SIZE_PT);
            layout.add_line(
                line,
                LineStyle {
                    font: &bold_id,
                    size: TITLE_SIZE_PT,
                    line_height: TITLE_LINE_HEIGHT_PT,
                },
                ((PAGE_WIDTH_PT - line_width) / 2.0).max(MARGIN_PT),
            );
        }
        layout.add_space(BODY_LINE_HEIGHT_PT * 2.0);
    }

    let paragraphs = document.paragraphs();
    let paragraph_count = paragraphs.len();
    for (index, paragraph) in paragraphs.into_iter().enumerate() {
        for line in wrap_text(&paragraph, &regular_face, BODY_SIZE_PT, max_width) {
            layout.add_line(
                line,
                LineStyle {
                    font: &regular_id,
                    size: BODY_SIZE_PT,
                    line_height: BODY_LINE_HEIGHT_PT,
                },
                MARGIN_PT,
            );
        }
        if index + 1 < paragraph_count {
            layout.add_space(BODY_LINE_HEIGHT_PT);
        }
    }

    let pages = layout
        .pages
        .into_iter()
        .map(|ops| PdfPage::new(Mm(PAGE_WIDTH_MM), Mm(PAGE_HEIGHT_MM), ops))
        .collect();
    pdf.with_pages(pages);

    let mut warnings = Vec::new();
    let bytes = pdf.save(&PdfSaveOptions::default(), &mut warnings);
    if let Some(error) = warnings
        .iter()
        .find(|warning| warning.severity == PdfParseErrorSeverity::Error)
    {
        bail!("Could not generate the PDF: {}", error.msg);
    }
    if bytes.is_empty() {
        bail!("PDF generation returned an empty document.");
    }
    Ok(bytes)
}

fn text_width(text: &str, face: &Face<'_>, font_size: f32) -> f32 {
    let units_per_em = face.units_per_em() as f32;
    text.chars()
        .map(|character| {
            face.glyph_index(character)
                .and_then(|glyph| face.glyph_hor_advance(glyph))
                .map(|advance| advance as f32 / units_per_em * font_size)
                .unwrap_or(font_size * 0.55)
        })
        .sum()
}

fn wrap_text(text: &str, face: &Face<'_>, font_size: f32, max_width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if text_width(&candidate, face, font_size) <= max_width {
            current = candidate;
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }

        if text_width(word, face, font_size) <= max_width {
            current = word.to_string();
            continue;
        }

        let mut fragment = String::new();
        for character in word.chars() {
            let candidate = format!("{fragment}{character}");
            if !fragment.is_empty() && text_width(&candidate, face, font_size) > max_width {
                lines.push(std::mem::take(&mut fragment));
            }
            fragment.push(character);
        }
        current = fragment;
    }

    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use printpdf::{PdfDocument, PdfParseOptions};

    use super::*;

    #[test]
    fn wraps_long_words_without_losing_characters() {
        let face = Face::parse(REGULAR_FONT, 0).unwrap();
        let word = "extraordinarilylongunbrokenword";
        let lines = wrap_text(word, &face, 12.0, 45.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), word);
    }

    #[test]
    fn generated_pdf_is_valid_and_breaks_long_content_across_pages() {
        let paragraph = "A long paragraph with Unicode: lumière, Größe, acción. ".repeat(500);
        let document = ExportDocument {
            title: "A useful title".to_string(),
            draft_number: 1,
            body: paragraph,
        };
        let bytes = render(&document).unwrap();
        let mut warnings = Vec::new();
        let parsed =
            PdfDocument::parse(&bytes, &PdfParseOptions::default(), &mut warnings).unwrap();

        assert!(parsed.page_count() > 1);
        let extracted = parsed.extract_text().concat().join(" ");
        assert!(extracted.contains("lumière"));
        assert!(extracted.contains("acción"));
    }
}
