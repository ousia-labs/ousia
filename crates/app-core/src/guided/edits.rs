use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::document::{GuidedDocument, ParagraphReference, ParagraphReferenceTarget};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParagraphEdit {
    pub kind: String,
    pub paragraph_id: String,
    pub expected: String,
    pub replacement: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MovePlacement {
    Before,
    After,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParagraphMove {
    pub paragraph_id: String,
    pub expected: String,
    pub target_paragraph_id: String,
    pub target_expected: String,
    pub placement: MovePlacement,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuidedReply {
    pub message: String,
    pub references: Vec<ReplyParagraphReference>,
    pub edits: Vec<ParagraphEdit>,
    pub moves: Vec<ParagraphMove>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReplyParagraphReference {
    pub id: String,
    pub paragraph_ids: Vec<String>,
}

pub fn blocks(content: &str) -> Vec<(String, usize, usize)> {
    let mut result = crate::paragraphs::source_paragraphs(content)
        .into_iter()
        .map(|p| (format!("p{}", p.index + 1), p.start, p.end))
        .collect::<Vec<_>>();
    if result.is_empty() {
        result.push(("p1".into(), 0, 0));
    }
    result
}

pub fn source_blocks(document: &GuidedDocument) -> Value {
    paragraph_blocks(&document.content)
}

pub fn paragraph_blocks(content: &str) -> Value {
    json!(blocks(content)
        .iter()
        .map(|(id, start, end)| { json!({"id": id, "text": &content[*start..*end]}) })
        .collect::<Vec<_>>())
}

pub fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,
        "required":["message","references","edits","moves"],"properties":{
            "message":{"type":"string"},
            "references":{"type":"array","maxItems":24,"items":{
                "type":"object","additionalProperties":false,
                "required":["id","paragraphIds"],
                "properties":{
                    "id":{"type":"string","pattern":"^[A-Za-z0-9_-]{1,64}$"},
                    "paragraphIds":{"type":"array","minItems":1,"maxItems":12,
                        "items":{"type":"string"}}
                }
            }},
            "edits":{"type":"array","items":{
                "type":"object","additionalProperties":false,
                "required":["kind","paragraphId","expected","replacement"],
                "properties":{
                    "kind":{"type":"string","enum":["replace","insert_before","insert_after"]},
                    "paragraphId":{"type":"string"},
                    "expected":{"type":"string"},
                    "replacement":{"type":"string"}
                }
            }},
            "moves":{"type":"array","items":{
                "type":"object","additionalProperties":false,
                "required":["paragraphId","expected","targetParagraphId","targetExpected","placement"],
                "properties":{
                    "paragraphId":{"type":"string"},
                    "expected":{"type":"string"},
                    "targetParagraphId":{"type":"string"},
                    "targetExpected":{"type":"string"},
                    "placement":{"type":"string","enum":["before","after"]}
                }
            }}
        }
    })
}

pub fn parse_reply(
    text: &str,
    document: &GuidedDocument,
) -> Result<(GuidedReply, GuidedDocument, Vec<ParagraphReference>)> {
    let reply: GuidedReply = serde_json::from_str(text)?;
    if reply.message.trim().is_empty() || reply.message.chars().count() > 12_000 {
        bail!("A reply needs a nonempty message of at most 12000 characters.");
    }
    if reply.edits.len() + reply.moves.len() > 32 {
        bail!("Propose at most 32 paragraph operations per revision.");
    }
    let references = resolve_references(&reply.message, &reply.references, document)?;
    let result = apply_operations(document, &reply.edits, &reply.moves)?;
    Ok((reply, result, references))
}

fn message_reference_ids(message: &str) -> Result<Vec<&str>> {
    const PREFIX: &str = "](ousia-ref:";
    let mut ids = Vec::new();
    let mut remainder = message;
    while let Some(start) = remainder.find(PREFIX) {
        let value = &remainder[start + PREFIX.len()..];
        let end = value
            .find(')')
            .ok_or_else(|| anyhow!("Paragraph reference link is not closed."))?;
        let id = &value[..end];
        if id.is_empty()
            || id.len() > 64
            || !id.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
            })
        {
            bail!("Paragraph reference link has an invalid identifier.");
        }
        ids.push(id);
        remainder = &value[end + 1..];
    }
    if message.matches("ousia-ref:").count() != ids.len() {
        bail!("Paragraph references must use Markdown links, such as: The [saving discussion](ousia-ref:r1) needs a clearer connection.");
    }
    Ok(ids)
}

fn resolve_references(
    message: &str,
    references: &[ReplyParagraphReference],
    document: &GuidedDocument,
) -> Result<Vec<ParagraphReference>> {
    if references.len() > 24 {
        bail!("Use at most 24 paragraph references.");
    }
    let links = message_reference_ids(message)?;
    let linked = links.iter().copied().collect::<HashSet<_>>();
    if linked.len() != links.len() {
        bail!("Use each paragraph reference link once.");
    }

    let paragraphs = blocks(&document.content);
    let paragraph_by_id = paragraphs
        .iter()
        .enumerate()
        .map(|(index, (id, start, end))| {
            (
                id.as_str(),
                ParagraphReferenceTarget {
                    paragraph_id: id.clone(),
                    paragraph_index: index,
                    text: document.content[*start..*end].to_string(),
                },
            )
        })
        .collect::<HashMap<_, _>>();
    let mut declared = HashSet::new();
    let mut resolved = Vec::with_capacity(references.len());
    for reference in references {
        if reference.id.is_empty()
            || reference.id.len() > 64
            || !reference.id.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
            })
        {
            bail!("Paragraph reference has an invalid identifier.");
        }
        if !declared.insert(reference.id.as_str()) {
            bail!("Paragraph reference identifiers must be unique.");
        }
        if !linked.contains(reference.id.as_str()) {
            bail!(
                "Paragraph reference `{}` is not linked from the message.",
                reference.id
            );
        }
        if reference.paragraph_ids.is_empty() || reference.paragraph_ids.len() > 12 {
            bail!("Paragraph references need between one and 12 targets.");
        }
        let mut target_ids = HashSet::new();
        let targets = reference
            .paragraph_ids
            .iter()
            .map(|id| {
                if !target_ids.insert(id.as_str()) {
                    bail!(
                        "Paragraph reference `{}` repeats target `{id}`.",
                        reference.id
                    );
                }
                paragraph_by_id.get(id.as_str()).cloned().ok_or_else(|| {
                    anyhow!(
                        "Paragraph reference `{}` uses unknown target `{id}`.",
                        reference.id
                    )
                })
            })
            .collect::<Result<Vec<_>>>()?;
        resolved.push(ParagraphReference {
            id: reference.id.clone(),
            document_revision: document.revision.clone(),
            targets,
        });
    }
    if linked != declared {
        bail!("Every paragraph reference link must have a matching references entry.");
    }
    Ok(resolved)
}

#[derive(Clone)]
struct Paragraph {
    id: String,
    text: String,
}

fn source_paragraphs(document: &GuidedDocument) -> Vec<Paragraph> {
    blocks(&document.content)
        .into_iter()
        .map(|(id, start, end)| Paragraph {
            id,
            text: document.content[start..end].to_string(),
        })
        .collect()
}

fn replacement_paragraphs(value: &str) -> Vec<String> {
    value
        .split("\n\n")
        .map(str::trim)
        .filter(|paragraph| !paragraph.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn list_marker(line: &str) -> Option<bool> {
    let line = line.trim_start();
    if ["-", "*", "+"].iter().any(|marker| line == *marker || line.starts_with(&format!("{marker} "))) {
        return Some(false);
    }
    let prefix = line.split_once(". ").map(|(prefix, _)| prefix)
        .or_else(|| line.strip_suffix('.'))?;
    (!prefix.is_empty() && prefix.len() <= 9 && prefix.chars().all(|c| c.is_ascii_digit())).then_some(true)
}

fn validate_replacement(replacement: &str) -> Result<()> {
    if replacement.contains('\r') || replacement.contains('\0') {
        bail!("Replacement contains invalid characters.");
    }
    // A top-level list is one source block. Internal blank/continuation lines
    // are indented, so the shared paragraph identities do not split its items.
    if replacement.split("\n\n").any(|block| {
        let list = block.lines().next().and_then(list_marker);
        block.lines().enumerate().any(|(index, line)| {
            let indented = line.starts_with([' ', '\t']);
            let line = line.trim_start();
            (line.starts_with('#') && !(list.is_none() && index == 0 && (line == "##" || line.starts_with("## "))))
                || line.starts_with("```")
                || line.starts_with("~~~")
                || line.starts_with('>')
                || matches!(line, "---" | "***" | "___")
                || list_marker(line).is_some_and(|kind| list.is_none() || (!indented && list != Some(kind)))
                || (list.is_some() && index > 0 && !indented && list_marker(line).is_none() && !line.is_empty())
        })
    }) {
        bail!("Use paragraphs, ## subtitles, or separate bullet/numbered list blocks with indented continuations; no other block formatting.");
    }
    Ok(())
}

fn paragraph_index(paragraphs: &[Paragraph], id: &str) -> Result<usize> {
    paragraphs
        .iter()
        .position(|paragraph| paragraph.id == id)
        .ok_or_else(|| anyhow!("Unknown paragraph identifier."))
}

fn rejects_recreated_paragraphs(source: &[Paragraph], edits: &[ParagraphEdit]) -> Result<()> {
    let deleted = edits
        .iter()
        .filter(|edit| edit.kind == "replace" && edit.replacement.trim().is_empty())
        .map(|edit| edit.expected.as_str())
        .collect::<HashSet<_>>();
    if deleted.is_empty() {
        return Ok(());
    }
    let recreated = edits.iter().any(|edit| {
        replacement_paragraphs(&edit.replacement)
            .iter()
            .any(|replacement| deleted.contains(replacement.as_str()))
    });
    if recreated
        && deleted
            .iter()
            .any(|text| source.iter().any(|paragraph| paragraph.text == *text))
    {
        bail!("Move unchanged paragraphs with moves instead of deleting and reinserting them.");
    }
    Ok(())
}

fn paragraph_counts<'a>(paragraphs: impl Iterator<Item = &'a str>) -> HashMap<&'a str, usize> {
    let mut counts = HashMap::new();
    for paragraph in paragraphs.filter(|paragraph| !paragraph.is_empty()) {
        *counts.entry(paragraph).or_insert(0) += 1;
    }
    counts
}

pub fn apply_operations(
    document: &GuidedDocument,
    edits: &[ParagraphEdit],
    moves: &[ParagraphMove],
) -> Result<GuidedDocument> {
    let (result, _) = apply_operations_with_mapping(document, edits, moves)?;
    if (!edits.is_empty() || !moves.is_empty()) && result.revision == document.revision {
        bail!("The proposal makes no change.");
    }
    Ok(result)
}

/// Surviving source identities let sibling edits follow insertions and deletions.
pub(super) fn apply_operations_with_mapping(
    document: &GuidedDocument,
    edits: &[ParagraphEdit],
    moves: &[ParagraphMove],
) -> Result<(GuidedDocument, HashMap<String, String>)> {
    if edits.len() + moves.len() > 32 {
        bail!("Propose at most 32 paragraph operations per revision.");
    }
    let source = source_paragraphs(document);
    let source_by_id = source
        .iter()
        .map(|paragraph| (paragraph.id.as_str(), paragraph.text.as_str()))
        .collect::<HashMap<_, _>>();
    let mut moved = HashSet::new();
    for movement in moves {
        let expected = source_by_id
            .get(movement.paragraph_id.as_str())
            .ok_or_else(|| anyhow!("Unknown moved paragraph identifier."))?;
        let target_expected = source_by_id
            .get(movement.target_paragraph_id.as_str())
            .ok_or_else(|| anyhow!("Unknown move destination identifier."))?;
        if **expected != movement.expected || **target_expected != movement.target_expected {
            bail!("Moved paragraph text must match the captured revision exactly.");
        }
        if movement.paragraph_id == movement.target_paragraph_id {
            bail!("A paragraph cannot be moved relative to itself.");
        }
        if !moved.insert(movement.paragraph_id.as_str()) {
            bail!("Move each paragraph at most once per revision.");
        }
    }
    if moves
        .iter()
        .any(|movement| moved.contains(movement.target_paragraph_id.as_str()))
    {
        bail!("A move destination must remain in place during the revision.");
    }

    let move_related = moves
        .iter()
        .flat_map(|movement| {
            [
                movement.paragraph_id.as_str(),
                movement.target_paragraph_id.as_str(),
            ]
        })
        .collect::<HashSet<_>>();
    if edits.iter().any(|edit| {
        edit.paragraph_id != "title" && move_related.contains(edit.paragraph_id.as_str())
    }) {
        bail!("Moved paragraphs and their destinations must stay textually unchanged.");
    }

    let mut touched = std::collections::HashSet::new();
    let mut title = document.title.clone();
    for edit in edits {
        if !touched.insert(&edit.paragraph_id) {
            bail!("Combine changes to the same paragraph.");
        }
        if edit.paragraph_id == "title" {
            if edit.kind != "replace" || edit.expected != document.title {
                bail!("The title replacement does not match the current title.");
            }
            title = crate::document::validate_title(&edit.replacement)?;
            if title.contains(['\n', '\r']) {
                bail!("The title must be a single line.");
            }
            continue;
        }
        let expected = source_by_id
            .get(edit.paragraph_id.as_str())
            .ok_or_else(|| anyhow!("Unknown paragraph identifier."))?;
        if **expected != edit.expected {
            bail!("Expected text must match the complete source paragraph exactly.");
        }
        let replacement = edit.replacement.trim();
        validate_replacement(replacement)?;
        if !matches!(
            edit.kind.as_str(),
            "replace" | "insert_before" | "insert_after"
        ) || (edit.kind != "replace" && replacement.is_empty())
        {
            bail!("Unknown or empty edit operation.");
        }
    }

    rejects_recreated_paragraphs(&source, edits)?;
    let mut paragraphs = source.clone();
    for movement in moves {
        let source_index = paragraph_index(&paragraphs, &movement.paragraph_id)?;
        let paragraph = paragraphs.remove(source_index);
        let target_index = paragraph_index(&paragraphs, &movement.target_paragraph_id)?;
        let insertion_index = match movement.placement {
            MovePlacement::Before => target_index,
            MovePlacement::After => target_index + 1,
        };
        paragraphs.insert(insertion_index, paragraph);
    }

    for (edit_index, edit) in edits.iter().enumerate() {
        if edit.paragraph_id == "title" {
            continue;
        }
        let index = paragraph_index(&paragraphs, &edit.paragraph_id)?;
        let replacements = replacement_paragraphs(&edit.replacement);
        let next = replacements
            .into_iter()
            .enumerate()
            .map(|(part, text)| Paragraph {
                id: format!("inserted:{edit_index}:{part}"),
                text,
            })
            .collect::<Vec<_>>();
        match edit.kind.as_str() {
            "replace" => {
                paragraphs.splice(index..=index, next);
            }
            "insert_before" => {
                paragraphs.splice(index..index, next);
            }
            "insert_after" => {
                paragraphs.splice(index + 1..index + 1, next);
            }
            _ => unreachable!("edit kinds were validated above"),
        }
    }

    let body_changed = !moves.is_empty() || edits.iter().any(|edit| edit.paragraph_id != "title");
    if moves.is_empty() && body_changed {
        let before = source
            .iter()
            .map(|paragraph| paragraph.text.as_str())
            .filter(|paragraph| !paragraph.is_empty())
            .collect::<Vec<_>>();
        let after = paragraphs
            .iter()
            .map(|paragraph| paragraph.text.as_str())
            .filter(|paragraph| !paragraph.is_empty())
            .collect::<Vec<_>>();
        if before != after
            && paragraph_counts(before.iter().copied()) == paragraph_counts(after.iter().copied())
        {
            bail!("Reorder unchanged paragraphs with moves instead of rewriting them.");
        }
    }
    let content = if body_changed {
        paragraphs
            .iter()
            .map(|paragraph| paragraph.text.as_str())
            .filter(|paragraph| !paragraph.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    } else {
        document.content.clone()
    };
    let result = GuidedDocument::new(title, content);
    let mut mapping = paragraphs
        .iter()
        .filter(|paragraph| !paragraph.text.is_empty())
        .enumerate()
        .map(|(index, paragraph)| (paragraph.id.clone(), format!("p{}", index + 1)))
        .collect::<HashMap<_, _>>();
    if !body_changed && document.content.is_empty() {
        mapping.insert("p1".into(), "p1".into());
    }
    Ok((result, mapping))
}
