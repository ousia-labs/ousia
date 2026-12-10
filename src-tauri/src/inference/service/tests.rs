use super::*;
use uuid::Uuid;

#[test]
fn language_and_selection_persist_independently_and_atomically() {
    let root = std::env::temp_dir().join(format!("ousia-settings-{}", Uuid::new_v4()));
    let path = root.join("settings.json");
    assert_eq!(load_open_ai_selection(&path).unwrap(), None);
    assert_eq!(
        initialize_application_language(&path, AppLanguage::Fr).unwrap(),
        AppLanguage::Fr
    );
    assert_eq!(
        initialize_application_language(&path, AppLanguage::Es).unwrap(),
        AppLanguage::Fr
    );
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for index in 0..20 {
                save_setting(
                    &path,
                    "openAiSelection",
                    json!({"model":format!("model-{index}"),"reasoningEffort":"high"}),
                )
                .unwrap();
            }
        });
        scope.spawn(|| {
            for _ in 0..20 {
                save_setting(&path, "applicationLanguage", json!("de")).unwrap();
            }
        });
    });
    assert_eq!(
        load_open_ai_selection(&path).unwrap(),
        Some(OpenAiSelection {
            model: "model-19".into(),
            reasoning_effort: "high".into()
        })
    );
    assert_eq!(
        load_application_language(&path).unwrap(),
        Some(AppLanguage::De)
    );
    let saved: Value = serde_json::from_reader(File::open(&path).unwrap()).unwrap();
    assert_eq!(saved.as_object().unwrap().len(), 2);
    save_setting(&path, "applicationLanguage", json!("invalid")).unwrap();
    assert!(load_application_language(&path).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
