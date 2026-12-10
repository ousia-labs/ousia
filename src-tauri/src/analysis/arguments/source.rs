use super::*;

pub(super) fn required_text(value: &str, label: &str, issues: &mut Vec<String>) -> String {
    let value = value.trim().to_string();
    if value.is_empty() {
        issues.push(format!("{label} is empty."));
    }
    value
}

pub(super) fn resolved_proposition_spans(
    source: &str,
    proposition: &RawAnchoredProposition,
    label: &str,
    issues: &mut Vec<String>,
) -> Vec<SourceSpan> {
    let mut spans = Vec::new();
    if let Some(span) = resolved_paragraph_span(
        source,
        &proposition.draft_anchor,
        proposition.paragraph_id.as_deref(),
        &format!("{label} anchor"),
        issues,
    ) {
        spans.push(span);
    }
    for (index, anchor) in proposition.qualification_anchors.iter().enumerate() {
        if let Some(span) = resolved_paragraph_span(
            source,
            &anchor.quote,
            Some(&anchor.paragraph_id),
            &format!("{label} qualification anchor {}", index + 1),
            issues,
        ) {
            if !spans.contains(&span) {
                spans.push(span);
            }
        }
    }
    spans
}

pub(super) fn resolved_paragraph_span(
    source: &str,
    quote: &str,
    paragraph_id: Option<&str>,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<SourceSpan> {
    let Some(paragraph_id) = paragraph_id else {
        return resolved_span(source, quote, label, issues);
    };
    let paragraphs = source_paragraphs(source);
    let Some(paragraph) = paragraphs.iter().find(|p| p.id == paragraph_id) else {
        issues.push(format!(
            "{label} references unknown paragraph `{paragraph_id}`."
        ));
        return None;
    };
    resolved_span(paragraph.text, quote, label, issues)
        .map(|span| SourceSpan::new(paragraph.start + span.start, paragraph.start + span.end))
}

pub(super) fn resolved_span(
    source: &str,
    quote: &str,
    label: &str,
    issues: &mut Vec<String>,
) -> Option<SourceSpan> {
    match unique_source_span(source, quote.trim()) {
        Ok(span) => Some(span),
        Err(issue) => {
            issues.push(format!("{label} {issue}"));
            None
        }
    }
}

pub(super) fn unique_source_span(
    source: &str,
    quote: &str,
) -> std::result::Result<SourceSpan, String> {
    if quote.is_empty() {
        return Err("is empty.".to_string());
    }
    if let Some(span) = source_span_for_candidate(source, quote)? {
        return Ok(span);
    }
    if let Some(interior) = strip_outer_quotation_marks(quote) {
        if let Some(span) = source_span_for_candidate(source, interior)? {
            return Ok(span);
        }
    }
    Err(format!(
        "is not an exact or whitespace-equivalent draft quote: `{quote}`."
    ))
}

pub(super) fn source_span_for_candidate(
    source: &str,
    candidate: &str,
) -> std::result::Result<Option<SourceSpan>, String> {
    let exact = source
        .match_indices(candidate)
        .map(|(start, _)| SourceSpan::new(start, start + candidate.len()))
        .collect::<Vec<_>>();
    match exact.as_slice() {
        [span] => return Ok(Some(span.clone())),
        [_, ..] => return Err(format!("is ambiguous in the draft: `{candidate}`.")),
        [] => {}
    }

    let flexible = whitespace_equivalent_spans(source, candidate);
    match flexible.as_slice() {
        [span] => Ok(Some(span.clone())),
        [_, ..] => Err(format!("is ambiguous in the draft: `{candidate}`.")),
        [] => Ok(None),
    }
}

pub(super) fn strip_outer_quotation_marks(quote: &str) -> Option<&str> {
    let first = quote.chars().next()?;
    let last = quote.chars().next_back()?;
    let paired = matches!(
        (first, last),
        ('"', '"')
            | ('\'', '\'')
            | ('“', '”')
            | ('„', '“')
            | ('‘', '’')
            | ('‚', '‘')
            | ('«', '»')
            | ('‹', '›')
    );
    if !paired || quote.len() <= first.len_utf8() + last.len_utf8() {
        return None;
    }
    let interior = quote[first.len_utf8()..quote.len() - last.len_utf8()].trim();
    (!interior.is_empty()).then_some(interior)
}

pub(super) fn whitespace_equivalent_spans(source: &str, quote: &str) -> Vec<SourceSpan> {
    let tokens = quote.split_whitespace().collect::<Vec<_>>();
    let Some(first) = tokens.first() else {
        return Vec::new();
    };
    let mut spans = Vec::new();
    for (start, _) in source.match_indices(first) {
        let mut cursor = start + first.len();
        let mut matched = true;
        for token in tokens.iter().skip(1) {
            let whitespace_start = cursor;
            while let Some(character) = source[cursor..].chars().next() {
                if !character.is_whitespace() {
                    break;
                }
                cursor += character.len_utf8();
            }
            if cursor == whitespace_start || !source[cursor..].starts_with(token) {
                matched = false;
                break;
            }
            cursor += token.len();
        }
        if matched {
            spans.push(SourceSpan::new(start, cursor));
        }
    }
    spans
}
