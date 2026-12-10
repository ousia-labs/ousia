use super::*;
use crate::codex::OpenAiReasoningEffortOption;

fn model(id: &str, efforts: &[&str], default: bool) -> OpenAiModelOption {
    OpenAiModelOption {
        id: id.into(),
        display_name: id.into(),
        description: "Advertised description".into(),
        is_default: default,
        default_reasoning_effort: efforts.first().unwrap_or(&"").to_string(),
        supported_reasoning_efforts: efforts
            .iter()
            .map(|id| OpenAiReasoningEffortOption {
                id: (*id).into(),
                description: format!("{id} description"),
            })
            .collect(),
    }
}

#[test]
fn advertised_defaults_are_concrete_and_all_levels_survive_serialization() {
    let levels = [
        "minimal",
        "xhigh",
        "max",
        "ultra",
        "persistent",
        "future-depth",
    ];
    let catalog = OpenAiCatalog::new(vec![model("new-model", &levels, true)], None);
    assert_eq!(catalog.status, SelectionStatus::Ready);
    assert_eq!(
        catalog.selection,
        Some(OpenAiSelection {
            model: "new-model".into(),
            reasoning_effort: "minimal".into()
        })
    );
    assert_eq!(
        catalog.models[0]
            .model
            .supported_reasoning_efforts
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        levels
    );
    let json = serde_json::to_value(catalog).unwrap();
    assert_eq!(
        json["models"][0]["supportedReasoningEfforts"][5]["id"],
        "future-depth"
    );
    assert_eq!(json["freshness"], "codex_managed_snapshot");
}

#[test]
fn saved_choices_are_never_substituted_and_model_changes_keep_only_supported_depth() {
    let selection = OpenAiSelection {
        model: "first".into(),
        reasoning_effort: "xhigh".into(),
    };
    let catalog = OpenAiCatalog::new(
        vec![
            model("first", &["medium", "xhigh"], false),
            model("second", &["xhigh"], true),
            model("third", &["low"], false),
        ],
        Some(selection.clone()),
    );
    assert_eq!(catalog.selection, Some(selection.clone()));
    assert_eq!(
        catalog.models[1].reasoning_effort_on_select.as_deref(),
        Some("xhigh")
    );
    assert_eq!(catalog.models[2].reasoning_effort_on_select, None);
    let removed = OpenAiCatalog::new(
        vec![model("second", &["low"], true)],
        Some(selection.clone()),
    );
    assert_eq!(removed.selection, Some(selection));
    assert_eq!(removed.status, SelectionStatus::NeedsSelection);
}

#[test]
fn invalid_missing_empty_and_failed_catalogs_do_not_enable_inference() {
    let models = vec![model("m", &["ultra"], true)];
    for effort in ["", "automatic", "medium"] {
        let selection = OpenAiSelection {
            model: "m".into(),
            reasoning_effort: effort.into(),
        };
        assert!(selection.validate(&models).is_err());
        assert_eq!(
            OpenAiCatalog::new(models.clone(), Some(selection)).status,
            SelectionStatus::NeedsSelection
        );
    }
    assert_eq!(
        OpenAiCatalog::new(vec![], None).status,
        SelectionStatus::Unavailable
    );
    assert_eq!(
        OpenAiCatalog::new(vec![model("m", &[], true)], None).status,
        SelectionStatus::NeedsSelection
    );
    assert_eq!(
        OpenAiCatalog::new(vec![model("m", &["high"], false)], None).status,
        SelectionStatus::NeedsSelection
    );
    let failed = OpenAiCatalog::failed(Some(OpenAiSelection::incompatible()), "unavailable".into());
    assert_eq!(failed.status, SelectionStatus::Error);
    assert_eq!(failed.freshness, "unknown");
    assert!(failed.models.is_empty());
}

#[test]
fn saved_pair_round_trips_and_incomplete_or_legacy_values_require_choice() {
    let selection = OpenAiSelection {
        model: "m".into(),
        reasoning_effort: "future".into(),
    };
    assert_eq!(
        OpenAiSelection::decode_saved(Some(serde_json::to_value(&selection).unwrap())),
        Some(selection)
    );
    for value in [
        serde_json::json!({"model":"m"}),
        serde_json::json!("old"),
        serde_json::json!({"model":"m","effort":"high"}),
    ] {
        assert_eq!(
            OpenAiSelection::decode_saved(Some(value)),
            Some(OpenAiSelection::incompatible())
        );
    }
}
