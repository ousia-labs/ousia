use serde_json::Value;

pub(crate) fn openai_json_schema(schema: &Value) -> Value {
    const UNSUPPORTED: &[&str] = &[
        "minLength",
        "maxLength",
        "pattern",
        "format",
        "minimum",
        "maximum",
        "exclusiveMinimum",
        "exclusiveMaximum",
        "multipleOf",
        "minItems",
        "maxItems",
        "uniqueItems",
        "contains",
        "minContains",
        "maxContains",
        "minProperties",
        "maxProperties",
        "patternProperties",
        "propertyNames",
    ];
    match schema {
        Value::Object(object) => {
            let mut normalized = object
                .iter()
                .map(|(key, value)| (key.clone(), openai_json_schema(value)))
                .collect::<serde_json::Map<_, _>>();
            for keyword in UNSUPPORTED {
                normalized.remove(*keyword);
            }
            if !normalized.contains_key("type")
                && normalized
                    .get("enum")
                    .and_then(Value::as_array)
                    .is_some_and(|values| !values.is_empty() && values.iter().all(Value::is_string))
            {
                normalized.insert("type".to_string(), Value::String("string".to_string()));
            }
            Value::Object(normalized)
        }
        Value::Array(values) => Value::Array(values.iter().map(openai_json_schema).collect()),
        value => value.clone(),
    }
}
