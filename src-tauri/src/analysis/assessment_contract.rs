use crate::analysis::types::{
    cause_opening_uses_internal_label, Assessment, CauseAdequacy, CauseArticulation, CauseLens,
    GlobalFit, LensHealth, RiskLevel,
};
use anyhow::{anyhow, Result};
use serde_json::{Map, Value};

fn normalize_lens_health(mut lens: LensHealth) -> LensHealth {
    lens.summary = lens.summary.trim().to_string();
    lens.opening = lens.opening.trim().to_string();
    lens.watchouts = lens
        .watchouts
        .into_iter()
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect();
    lens.tensions = lens
        .tensions
        .into_iter()
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect();
    lens
}

fn normalize_global_fit(mut global_fit: GlobalFit) -> GlobalFit {
    global_fit.summary = global_fit.summary.trim().to_string();
    global_fit.coherence = global_fit.coherence.trim().to_string();
    global_fit.cohesion = global_fit.cohesion.trim().to_string();
    global_fit.tensions = global_fit
        .tensions
        .into_iter()
        .map(|entry| entry.trim().to_string())
        .filter(|entry| !entry.is_empty())
        .collect();
    global_fit.recommended_lens = None;
    global_fit
}

pub fn normalize_assessment(assessment: Assessment) -> Assessment {
    let lenses = CauseLens::all()
        .into_iter()
        .map(|lens| {
            let next = assessment
                .lenses
                .get(&lens)
                .cloned()
                .unwrap_or_else(|| empty_lens(lens));
            (lens, normalize_lens_health(next))
        })
        .collect();

    Assessment {
        lenses,
        global_fit: normalize_global_fit(assessment.global_fit),
    }
}

pub fn assessment_is_complete(assessment: &Assessment) -> bool {
    assessment_completion_issues(assessment, "assessment").is_empty()
}

pub(crate) fn assessment_completion_issues(assessment: &Assessment, root: &str) -> Vec<String> {
    let mut issues = Vec::new();
    for lens in CauseLens::all() {
        let path = format!("{root}.lenses.{}", lens.as_str());
        let Some(state) = assessment.lenses.get(&lens) else {
            issues.push(format!(
                "`{path}` is missing; all four cause lenses are required."
            ));
            continue;
        };
        for (field, value) in [("summary", &state.summary), ("opening", &state.opening)] {
            if value.is_empty() {
                issues.push(format!("`{path}.{field}` must be a non-empty string."));
            }
        }
        if cause_opening_uses_internal_label(&state.opening) {
            issues.push(format!(
                "`{path}.opening` starts with an internal cause label; write the opening without that label."
            ));
        }
        if state.articulation == CauseArticulation::Absent
            && !matches!(
                state.adequacy,
                CauseAdequacy::Underdefined | CauseAdequacy::NotRequired
            )
        {
            issues.push(format!(
                "`{path}.adequacy` is {}, but `{path}.articulation` is \"absent\"; absent articulation requires adequacy \"underdefined\" or \"not_required\".",
                serde_json::json!(state.adequacy)
            ));
        }
        if matches!(
            state.adequacy,
            CauseAdequacy::Sufficient | CauseAdequacy::NotRequired
        ) && state.risk != RiskLevel::Low
        {
            issues.push(format!(
                "`{path}.risk` is {}, but `{path}.adequacy` is {}; adequacy \"sufficient\" or \"not_required\" requires risk \"low\". Reassess both judgments against the source.",
                serde_json::json!(state.risk),
                serde_json::json!(state.adequacy)
            ));
        }
    }

    for (field, value) in [
        ("summary", &assessment.global_fit.summary),
        ("coherence", &assessment.global_fit.coherence),
        ("cohesion", &assessment.global_fit.cohesion),
    ] {
        if value.is_empty() {
            issues.push(format!(
                "`{root}.globalFit.{field}` must be a non-empty string."
            ));
        }
    }
    issues
}

fn empty_lens(lens: CauseLens) -> LensHealth {
    LensHealth {
        lens,
        summary: String::new(),
        opening: String::new(),
        articulation: CauseArticulation::Absent,
        adequacy: CauseAdequacy::Underdefined,
        risk: RiskLevel::Low,
        watchouts: Vec::new(),
        tensions: Vec::new(),
    }
}

pub fn assessment_from_json_response(raw: &Map<String, Value>) -> Result<Assessment> {
    // Model lens objects are keyed by cause; the persisted type also stores that key.
    let mut typed = Value::Object(raw.clone());
    if let Some(lenses) = typed.get_mut("lenses").and_then(Value::as_object_mut) {
        for (key, lens) in lenses {
            if let Some(lens) = lens.as_object_mut() {
                lens.insert("lens".to_string(), Value::String(key.clone()));
            }
        }
    }
    let assessment = serde_json::from_value::<Assessment>(typed)
        .map_err(|error| anyhow!("JSON does not match the assessment schema: {error}"))?;
    let concerns = assessment
        .lenses
        .values()
        .flat_map(|lens| lens.watchouts.iter().chain(&lens.tensions))
        .chain(&assessment.global_fit.tensions);
    if concerns
        .into_iter()
        .any(|concern| concern.trim().is_empty())
    {
        return Err(anyhow!(
            "Concern arrays may be empty, but their entries must be non-empty strings."
        ));
    }
    Ok(normalize_assessment(assessment))
}

pub fn parse_json_response(text: &str) -> Result<Map<String, Value>> {
    let mut raw = text.trim().to_string();
    if raw.starts_with("```") {
        let lines: Vec<&str> = raw.lines().collect();
        let mut trimmed = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if index == 0 && line.starts_with("```") {
                continue;
            }
            if index == lines.len().saturating_sub(1) && line.starts_with("```") {
                continue;
            }
            trimmed.push(*line);
        }
        raw = trimmed.join("\n").trim().to_string();
    }

    match serde_json::from_str::<Value>(&raw) {
        Ok(Value::Object(map)) => Ok(map),
        _ => {
            let start = raw
                .find('{')
                .ok_or_else(|| anyhow!("Model response did not contain valid JSON."))?;
            let end = raw
                .rfind('}')
                .ok_or_else(|| anyhow!("Model response did not contain valid JSON."))?;
            if end <= start {
                return Err(anyhow!("Model response did not contain valid JSON."));
            }
            match serde_json::from_str::<Value>(&raw[start..=end])? {
                Value::Object(map) => Ok(map),
                _ => Err(anyhow!("Model response JSON must be an object.")),
            }
        }
    }
}
