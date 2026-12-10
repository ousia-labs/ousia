#[derive(Debug, Clone)]
pub struct SourceParagraph<'a> {
    pub id: String,
    pub index: usize,
    pub start: usize,
    pub end: usize,
    pub text: &'a str,
}

pub fn source_paragraphs(source_text: &str) -> Vec<SourceParagraph<'_>> {
    let mut paragraphs = Vec::new();
    let mut cursor: usize = 0;

    for block in source_text.split("\n\n") {
        let block_start = cursor;
        cursor = cursor.saturating_add(block.len());
        if cursor < source_text.len() {
            cursor = cursor.saturating_add(2);
        }

        let trimmed = block.trim();
        if trimmed.is_empty() {
            continue;
        }
        let leading = block.find(trimmed).unwrap_or(0);
        let index = paragraphs.len();
        let start = block_start + leading;
        let end = start + trimmed.len();
        paragraphs.push(SourceParagraph {
            id: format!("paragraph-{}", index + 1),
            index,
            start,
            end,
            text: &source_text[start..end],
        });
    }

    paragraphs
}

pub fn indexed_draft(source: &str) -> String {
    let mut indexed = String::new();
    let mut cursor = 0;
    for paragraph in source_paragraphs(source) {
        indexed.push_str(&source[cursor..paragraph.start]);
        indexed.push_str(&format!("<source-paragraph id=\"{}\">\n", paragraph.id));
        indexed.push_str(paragraph.text);
        indexed.push_str("\n</source-paragraph>");
        cursor = paragraph.end;
    }
    indexed.push_str(&source[cursor..]);
    indexed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_ids_and_spans_are_stable_with_unicode_blanks_and_repetition() {
        let source = "  Café.\nA second line.  \n\n \n\nRepeated.\n\n\n\nRepeated.\n";
        let paragraphs = source_paragraphs(source);
        assert_eq!(paragraphs.len(), 3);
        for (index, paragraph) in paragraphs.iter().enumerate() {
            assert_eq!(paragraph.id, format!("paragraph-{}", index + 1));
            assert_eq!(paragraph.index, index);
            assert_eq!(&source[paragraph.start..paragraph.end], paragraph.text);
            assert_eq!(source_paragraphs(source)[index].start, paragraph.start);
        }
        assert_eq!(paragraphs[0].text, "Café.\nA second line.");
        assert_eq!(paragraphs[1].text, paragraphs[2].text);
        assert_ne!(paragraphs[1].start, paragraphs[2].start);
        assert!(source_paragraphs(" \n\n \n").is_empty());
    }
}
