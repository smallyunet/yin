use wasm_bindgen::prelude::*;
#[wasm_bindgen]
pub fn evaluate(source: &str, input: &str, arguments_json: &str) -> String {
    let arguments = serde_json::from_str::<Vec<String>>(arguments_json).unwrap_or_default();
    match crate::Engine::new(crate::Host::browser(input, arguments))
        .run_source("playground.yin", source)
    {
        Ok(result) => serde_json::json!({
            "ok": true,
            "value": result.value.to_string(),
            "output": result.output,
        })
        .to_string(),
        Err(error) => serde_json::json!({
            "ok": false,
            "error": error.diagnostic(),
        })
        .to_string(),
    }
}

#[wasm_bindgen]
pub fn format(source: &str) -> String {
    match crate::format_source("playground.yin", source) {
        Ok(formatted) => serde_json::json!({"ok": true, "source": formatted}).to_string(),
        Err(error) => serde_json::json!({"ok": false, "error": error.diagnostic()}).to_string(),
    }
}
