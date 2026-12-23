use super::*;
use serde_json::{Map as JsonMap, Value as JsonValue};

impl Engine {
    pub(super) fn eval_decode_json(
        &mut self,
        values: &[Expr],
        env: &Environment,
    ) -> Result<Value, YinError> {
        expect_len(values, 3, "decode-json")?;
        let text = string(&self.eval(&values[2], env)?)?.to_owned();
        Ok(match serde_json::from_str::<JsonValue>(&text) {
            Ok(json) => match from_json_typed(&values[1], json, env) {
                Ok(value) => Value::Result {
                    ok: true,
                    value: Box::new(value),
                },
                Err(error) => Value::Result {
                    ok: false,
                    value: Box::new(decode_contract_error(&error.to_string())),
                },
            },
            Err(e) => Value::Result {
                ok: false,
                value: Box::new(decode_error(e.to_string())),
            },
        })
    }
    pub(super) fn eval_encode_json(
        &mut self,
        values: &[Expr],
        env: &Environment,
    ) -> Result<Value, YinError> {
        expect_len(values, 2, "encode-json")?;
        let value = self.eval(&values[1], env)?;
        match to_json(&value) {
            Ok(json) => Ok(Value::Result {
                ok: true,
                value: Box::new(Value::String(serde_json::to_string(&json).unwrap())),
            }),
            Err(e) => Ok(Value::Result {
                ok: false,
                value: Box::new(encode_error(&e.to_string())),
            }),
        }
    }
    pub(super) fn eval_json_schema(
        &self,
        values: &[Expr],
        env: &Environment,
    ) -> Result<Value, YinError> {
        expect_len(values, 2, "json-schema")?;
        let mut schema = schema_for(&values[1], env)?;
        let JsonValue::Object(ref mut object) = schema else {
            unreachable!("schemas are JSON objects")
        };
        let mut with_draft = JsonMap::new();
        with_draft.insert(
            "$schema".into(),
            JsonValue::String("https://json-schema.org/draft/2020-12/schema".into()),
        );
        with_draft.append(object);
        Ok(Value::String(serde_json::to_string(&with_draft).unwrap()))
    }
}

fn decode_error(message: String) -> Value {
    let mut fields = IndexMap::new();
    fields.insert("code".into(), Value::String("invalid-json".into()));
    fields.insert("path".into(), Value::String("$".into()));
    fields.insert("message".into(), Value::String(message));
    Value::Record {
        name: "DecodeError".into(),
        fields,
        parents: vec![],
        variant: None,
    }
}
fn json_contract_error(code: &str, path: &str, message: impl AsRef<str>) -> YinError {
    YinError::language(format!(
        "JSON_CONTRACT::{code}::{path}::{}",
        message.as_ref()
    ))
}

fn decode_contract_error(message: &str) -> Value {
    let payload = message
        .split_once("JSON_CONTRACT::")
        .map(|(_, payload)| payload)
        .unwrap_or(message);
    let mut parts = payload.splitn(3, "::");
    let code = parts.next().unwrap_or("invalid-json");
    let path = parts.next().unwrap_or("$");
    let detail = parts.next().unwrap_or(message);
    let mut fields = IndexMap::new();
    fields.insert("code".into(), Value::String(code.into()));
    fields.insert("path".into(), Value::String(path.into()));
    fields.insert("message".into(), Value::String(detail.into()));
    Value::Record {
        name: "DecodeError".into(),
        fields,
        parents: vec![],
        variant: None,
    }
}
fn encode_error(message: &str) -> Value {
    let code = if message.contains("expected String") {
        "non-string-key"
    } else if message.contains("not JSON encodable") {
        "unsupported-value"
    } else if message.contains("non-finite") {
        "non-finite-number"
    } else {
        "encoding-error"
    };
    let mut fields = IndexMap::new();
    fields.insert("code".into(), Value::String(code.into()));
    fields.insert("path".into(), Value::String("$".into()));
    fields.insert("message".into(), Value::String(message.into()));
    Value::Record {
        name: "EncodeError".into(),
        fields,
        parents: vec![],
        variant: None,
    }
}
fn from_json(value: JsonValue) -> Value {
    match value {
        JsonValue::Null => Value::Option(None),
        JsonValue::Bool(v) => Value::Bool(v),
        JsonValue::Number(v) => v
            .as_i64()
            .map(|i| Value::Int(i.into()))
            .or_else(|| v.as_u64().map(|i| Value::Int(i.into())))
            .unwrap_or_else(|| Value::Float(v.as_f64().unwrap())),
        JsonValue::String(v) => Value::String(v),
        JsonValue::Array(v) => Value::Vector(v.into_iter().map(from_json).collect()),
        JsonValue::Object(v) => Value::Dict(
            v.into_iter()
                .map(|(k, v)| (Value::String(k), from_json(v)))
                .collect(),
        ),
    }
}

fn from_json_typed(kind: &Expr, value: JsonValue, env: &Environment) -> Result<Value, YinError> {
    match kind {
        Expr::Atom(name, _) => match name.as_str() {
            "Any" => Ok(from_json(value)),
            "Int" => value
                .as_i64()
                .map(|v| Value::Int(v.into()))
                .or_else(|| value.as_u64().map(|v| Value::Int(v.into())))
                .ok_or_else(|| YinError::language("expected JSON integer")),
            "Float" => value
                .as_f64()
                .map(Value::Float)
                .ok_or_else(|| YinError::language("expected JSON number")),
            "Bool" => value
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| YinError::language("expected JSON boolean")),
            "String" => value
                .as_str()
                .map(|v| Value::String(v.to_owned()))
                .ok_or_else(|| YinError::language("expected JSON string")),
            _ => {
                if let Some(Value::RecordDefinition(definition)) = env.get(name) {
                    return decode_record(&definition, value, env);
                }
                if let Some(Value::VariantDefinition { cases, .. }) = env.get(name) {
                    let tag = value
                        .as_object()
                        .and_then(|object| object.get("tag"))
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| YinError::language("variant JSON requires tag"))?;
                    if !cases.iter().any(|case| case == tag) {
                        return Err(json_contract_error(
                            "unknown-tag",
                            "$.tag",
                            format!("unknown variant tag: {tag}"),
                        ));
                    }
                    let Some(Value::RecordDefinition(definition)) = env.get(tag) else {
                        return Err(YinError::language(format!(
                            "unknown variant constructor: {tag}"
                        )));
                    };
                    return decode_record(&definition, value, env);
                }
                if let JsonValue::Object(object) = &value {
                    if let Some(tag) = object.get("tag").and_then(JsonValue::as_str) {
                        if let Some(Value::RecordDefinition(definition)) = env.get(tag) {
                            if definition.variant.as_deref() == Some(name) {
                                return decode_record(&definition, value, env);
                            }
                        }
                    }
                }
                Err(YinError::language(format!(
                    "unknown JSON contract type: {name}"
                )))
            }
        },
        Expr::Form(Form::Tuple, parts, _) => {
            let operation = parts.first().and_then(Expr::atom).unwrap_or("");
            match operation {
                "Vector" => {
                    let element = parts
                        .get(1)
                        .ok_or_else(|| YinError::language("Vector requires an element type"))?;
                    let JsonValue::Array(values) = value else {
                        return Err(YinError::language("expected JSON array"));
                    };
                    Ok(Value::Vector(
                        values
                            .into_iter()
                            .map(|value| from_json_typed(element, value, env))
                            .collect::<Result<_, _>>()?,
                    ))
                }
                "Set" => {
                    let element = parts
                        .get(1)
                        .ok_or_else(|| YinError::language("Set requires an element type"))?;
                    let JsonValue::Array(values) = value else {
                        return Err(YinError::language("expected JSON array"));
                    };
                    Ok(Value::Set(unique(
                        values
                            .into_iter()
                            .map(|value| from_json_typed(element, value, env))
                            .collect::<Result<_, _>>()?,
                    )))
                }
                "Dict" => {
                    let key = parts
                        .get(1)
                        .ok_or_else(|| YinError::language("Dict requires a key type"))?;
                    if key.atom() != Some("String") {
                        return Err(YinError::language("JSON dictionaries require String keys"));
                    }
                    let element = parts
                        .get(2)
                        .ok_or_else(|| YinError::language("Dict requires a value type"))?;
                    let JsonValue::Object(values) = value else {
                        return Err(YinError::language("expected JSON object"));
                    };
                    Ok(Value::Dict(
                        values
                            .into_iter()
                            .map(|(key, value)| {
                                Ok((Value::String(key), from_json_typed(element, value, env)?))
                            })
                            .collect::<Result<_, YinError>>()?,
                    ))
                }
                "Option" => {
                    if value.is_null() {
                        Ok(Value::Option(None))
                    } else {
                        Ok(Value::Option(Some(Box::new(from_json_typed(
                            parts
                                .get(1)
                                .ok_or_else(|| YinError::language("Option requires a type"))?,
                            value,
                            env,
                        )?))))
                    }
                }
                "Result" => {
                    let JsonValue::Object(mut object) = value else {
                        return Err(YinError::language("expected JSON Result object"));
                    };
                    let tag = object
                        .remove("tag")
                        .and_then(|value| value.as_str().map(str::to_owned))
                        .ok_or_else(|| YinError::language("Result JSON requires tag"))?;
                    let (ok, field, kind) = match tag.as_str() {
                        "Ok" => (true, "value", parts.get(1)),
                        "Err" => (false, "error", parts.get(2)),
                        _ => return Err(YinError::language(format!("unknown Result tag: {tag}"))),
                    };
                    let kind =
                        kind.ok_or_else(|| YinError::language("Result requires two types"))?;
                    let payload = object.remove(field).ok_or_else(|| {
                        YinError::language(format!("Result JSON requires {field}"))
                    })?;
                    if !object.is_empty() {
                        return Err(YinError::language("unknown Result JSON field"));
                    }
                    Ok(Value::Result {
                        ok,
                        value: Box::new(from_json_typed(kind, payload, env)?),
                    })
                }
                _ => Err(YinError::language(format!(
                    "unsupported JSON contract: {operation}"
                ))),
            }
        }
        _ => Err(YinError::language("invalid JSON contract type")),
    }
}

fn schema_for(kind: &Expr, env: &Environment) -> Result<JsonValue, YinError> {
    let object = |pairs: Vec<(&str, JsonValue)>| {
        JsonValue::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.into(), value))
                .collect(),
        )
    };
    match kind {
        Expr::Atom(name, _) => Ok(match name.as_str() {
            "Int" => object(vec![
                ("type", JsonValue::String("integer".into())),
                ("minimum", JsonValue::from(i32::MIN)),
                ("maximum", JsonValue::from(i32::MAX)),
            ]),
            "Float" => object(vec![("type", JsonValue::String("number".into()))]),
            "Bool" => object(vec![("type", JsonValue::String("boolean".into()))]),
            "String" => object(vec![("type", JsonValue::String("string".into()))]),
            "Any" => object(vec![("x-yin-type", JsonValue::String("Any".into()))]),
            other => {
                if let Some(Value::RecordDefinition(definition)) = env.get(other) {
                    schema_record(&definition, env)?
                } else if let Some(Value::VariantDefinition { cases, .. }) = env.get(other) {
                    object(vec![(
                        "oneOf",
                        JsonValue::Array(
                            cases
                                .iter()
                                .map(|case| {
                                    let Some(Value::RecordDefinition(definition)) = env.get(case)
                                    else {
                                        return Err(YinError::language("missing variant case"));
                                    };
                                    schema_record(&definition, env)
                                })
                                .collect::<Result<Vec<_>, _>>()?,
                        ),
                    )])
                } else {
                    return Err(YinError::language(format!("unknown schema type: {other}")));
                }
            }
        }),
        Expr::Form(Form::Tuple, parts, _) => match parts.first().and_then(Expr::atom) {
            Some("Vector") => Ok(object(vec![
                ("type", JsonValue::String("array".into())),
                ("items", schema_for(&parts[1], env)?),
            ])),
            Some("Set") => Ok(object(vec![
                ("type", JsonValue::String("array".into())),
                ("items", schema_for(&parts[1], env)?),
                ("uniqueItems", JsonValue::Bool(true)),
            ])),
            Some("Dict") => {
                if parts.get(1).and_then(Expr::atom) != Some("String") {
                    return Err(YinError::language(
                        "json-schema non-string-key: JSON object schemas require Dict String keys",
                    ));
                }
                Ok(object(vec![
                    ("type", JsonValue::String("object".into())),
                    ("additionalProperties", schema_for(&parts[2], env)?),
                ]))
            }
            Some("Option") => Ok(object(vec![(
                "anyOf",
                JsonValue::Array(vec![
                    schema_for(&parts[1], env)?,
                    object(vec![("type", JsonValue::String("null".into()))]),
                ]),
            )])),
            Some("Result") => Ok(object(vec![(
                "oneOf",
                JsonValue::Array(vec![
                    tagged_schema("Ok", "value", schema_for(&parts[1], env)?),
                    tagged_schema("Err", "error", schema_for(&parts[2], env)?),
                ]),
            )])),
            Some("U") => Ok(object(vec![(
                "anyOf",
                JsonValue::Array(
                    parts[1..]
                        .iter()
                        .map(|part| schema_for(part, env))
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            )])),
            _ => Err(YinError::language("unsupported schema type")),
        },
        _ => Err(YinError::language("invalid schema type")),
    }
}

fn tagged_schema(tag: &str, payload: &str, schema: JsonValue) -> JsonValue {
    serde_json::json!({
        "type":"object",
        "properties": {"tag":{"const":tag}, payload:schema},
        "required":["tag",payload],
        "additionalProperties":false
    })
}

fn schema_record(definition: &RecordDefinition, env: &Environment) -> Result<JsonValue, YinError> {
    let mut properties = JsonMap::new();
    let mut required = Vec::new();
    if definition.variant.is_some() {
        properties.insert("tag".into(), serde_json::json!({"const":definition.name}));
        required.push(JsonValue::String("tag".into()));
    }
    for (name, kind, default) in &definition.fields {
        properties.insert(name.clone(), schema_for(kind, env)?);
        if default.is_none() {
            required.push(JsonValue::String(name.clone()));
        }
    }
    Ok(serde_json::json!({
        "type":"object",
        "properties":properties,
        "required":required,
        "additionalProperties":false
    }))
}

fn decode_record(
    definition: &RecordDefinition,
    value: JsonValue,
    env: &Environment,
) -> Result<Value, YinError> {
    let JsonValue::Object(mut object) = value else {
        return Err(YinError::language(format!(
            "expected JSON object for {}",
            definition.name
        )));
    };
    if definition.variant.is_some() {
        let tag = object
            .remove("tag")
            .and_then(|v| v.as_str().map(str::to_owned))
            .ok_or_else(|| YinError::language("variant JSON requires tag"))?;
        if tag != definition.name {
            return Err(YinError::language(format!(
                "expected variant tag {}, got {tag}",
                definition.name
            )));
        }
    }
    let mut fields = IndexMap::new();
    for (name, kind, default) in &definition.fields {
        if let Some(field) = object.remove(name) {
            let decoded = from_json_typed(kind, field, env).map_err(|error| {
                json_contract_error("type-mismatch", &format!("$.{name}"), error.to_string())
            })?;
            fields.insert(name.clone(), decoded);
        } else if let Some(default) = default {
            fields.insert(name.clone(), default.clone());
        } else {
            return Err(json_contract_error(
                "missing-field",
                &format!("$.{name}"),
                format!("missing JSON field: {name}"),
            ));
        }
    }
    if let Some(name) = object.keys().next() {
        return Err(json_contract_error(
            "unknown-field",
            &format!("$.{name}"),
            format!("unknown JSON field: {name}"),
        ));
    }
    Ok(Value::Record {
        name: definition.name.clone(),
        fields,
        parents: definition.parents.clone(),
        variant: definition.variant.clone(),
    })
}

fn to_json(value: &Value) -> Result<JsonValue, YinError> {
    Ok(match value {
        Value::Void => JsonValue::Null,
        Value::Int(v) => serde_json::from_str(&v.to_string())
            .map_err(|_| YinError::language("integer is outside JSON range"))?,
        Value::Float(v) => serde_json::Number::from_f64(*v)
            .map(JsonValue::Number)
            .ok_or_else(|| YinError::language("non-finite Float"))?,
        Value::Bool(v) => JsonValue::Bool(*v),
        Value::String(v) => JsonValue::String(v.clone()),
        Value::Vector(v) | Value::Set(v) => {
            JsonValue::Array(v.iter().map(to_json).collect::<Result<_, _>>()?)
        }
        Value::Dict(v) => {
            let mut m = JsonMap::new();
            for (k, v) in v {
                m.insert(string(k)?.into(), to_json(v)?);
            }
            JsonValue::Object(m)
        }
        Value::Record {
            name,
            fields,
            variant,
            ..
        } => {
            let mut m = JsonMap::new();
            if variant.is_some() {
                m.insert("tag".into(), JsonValue::String(name.clone()));
            }
            for (k, v) in fields {
                m.insert(k.clone(), to_json(v)?);
            }
            JsonValue::Object(m)
        }
        Value::Result { ok, value } => {
            let mut m = JsonMap::new();
            m.insert(
                "tag".into(),
                JsonValue::String(if *ok { "Ok" } else { "Err" }.into()),
            );
            m.insert(if *ok { "value" } else { "error" }.into(), to_json(value)?);
            JsonValue::Object(m)
        }
        Value::Option(Some(v)) => to_json(v)?,
        Value::Option(None) => JsonValue::Null,
        _ => return Err(YinError::language("value is not JSON encodable")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(source: &str) -> Value {
        Engine::new(Host::default())
            .run_source("test.yin", source)
            .unwrap()
            .value
    }
    #[test]
    fn arithmetic_and_closures() {
        assert_eq!(
            run("(define twice (fun (x) (* x 2))) (twice 21)"),
            Value::Int(42.into())
        )
    }
    #[test]
    fn collections_are_immutable() {
        assert_eq!(
            run("(define d (dict \"a\" 1)) (dict/get (dict/put d \"b\" 2) \"b\")"),
            Value::Option(Some(Box::new(Value::Int(2.into()))))
        )
    }
}
