use std::io::Cursor;

use anyhow::{Context, Result};
use docx_rs::{
    AlignmentType, Docx, LineSpacing, LineSpacingType, PageMargin, Paragraph, Run, RunFonts, Style,
    StyleType,
};

use super::ExportDocument;

const FONT_NAME: &str = "Times New Roman";
const TITLE_STYLE: &str = "OusiaTitle";

fn line_spacing() -> LineSpacing {
    LineSpacing::new()
        .line_rule(LineSpacingType::Auto)
        .line(300)
}

fn spacer(fonts: RunFonts) -> Paragraph {
    Paragraph::new()
        .style("Normal")
        .align(AlignmentType::Left)
        .line_spacing(
            LineSpacing::new()
                .line_rule(LineSpacingType::Auto)
                .line(240),
        )
        .add_run(
            Run::new()
                .add_text("\u{00a0}")
                .fonts(fonts)
                .size(24)
                .disable_bold(),
        )
}

pub(super) fn render(document: &ExportDocument) -> Result<Vec<u8>> {
    let fonts = RunFonts::new()
        .ascii(FONT_NAME)
        .hi_ansi(FONT_NAME)
        .east_asia(FONT_NAME)
        .cs(FONT_NAME);
    let mut output = Docx::new()
        .page_size(11_906, 16_838)
        .page_margin(
            PageMargin::new()
                .top(1_440)
                .right(1_440)
                .bottom(1_440)
                .left(1_440),
        )
        .default_fonts(fonts.clone())
        .default_size(24)
        .add_style(
            Style::new(TITLE_STYLE, StyleType::Paragraph)
                .name("Ousia Title")
                .based_on("Normal")
                .next("Normal")
                .fonts(fonts.clone())
                .size(40)
                .bold()
                .align(AlignmentType::Center),
        );

    if !document.title.trim().is_empty() {
        output = output.add_paragraph(
            Paragraph::new()
                .style(TITLE_STYLE)
                .align(AlignmentType::Center)
                .line_spacing(line_spacing())
                .add_run(
                    Run::new()
                        .add_text(document.title.trim())
                        .fonts(fonts.clone())
                        .size(40)
                        .bold(),
                ),
        );
        output = output
            .add_paragraph(spacer(fonts.clone()))
            .add_paragraph(spacer(fonts.clone()));
    }

    let paragraphs = document.paragraphs();
    let paragraph_count = paragraphs.len();
    for (index, paragraph) in paragraphs.into_iter().enumerate() {
        output = output.add_paragraph(
            Paragraph::new()
                .style("Normal")
                .align(AlignmentType::Left)
                .line_spacing(line_spacing())
                .add_run(
                    Run::new()
                        .add_text(paragraph)
                        .fonts(fonts.clone())
                        .size(24)
                        .disable_bold(),
                ),
        );
        if index + 1 < paragraph_count {
            output = output.add_paragraph(spacer(fonts.clone()));
        }
    }

    let mut bytes = Cursor::new(Vec::new());
    output
        .pack(&mut bytes)
        .context("Could not generate the Word document.")?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use docx_rs::read_docx;

    use super::*;

    #[test]
    fn generated_docx_contains_the_title_and_ordered_paragraphs() {
        let document = ExportDocument {
            title: "Étude".to_string(),
            draft_number: 1,
            body: "First paragraph.\n\nZweiter Absatz.".to_string(),
        };
        let bytes = render(&document).unwrap();
        let parsed = read_docx(&bytes).unwrap().json();

        assert!(parsed.contains("Étude"));
        assert!(parsed.contains("Times New Roman"));
        assert!(parsed.contains("center"));
        assert!(parsed.contains("\"basedOn\": \"Normal\""));
        assert!(parsed.contains("\"alignment\": \"left\""));
        assert!(parsed.contains("\"bold\": false"));
        let first = parsed.find("First paragraph.").unwrap();
        let second = parsed.find("Zweiter Absatz.").unwrap();
        assert!(first < second);
    }
}
