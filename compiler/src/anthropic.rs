use serde::{Deserialize, Serialize};
use crate::backend::{ToolBackend, ToolResponse};

const API_URL: &str = "https://api.anthropic.com/v1/messages";
const MODEL: &str = "claude-haiku-4-5-20251001";

pub struct AnthropicBackend {
    api_key: String,
}

impl AnthropicBackend {
    pub fn new(api_key: String) -> Self {
        Self { api_key }
    }
}

impl ToolBackend for AnthropicBackend {
    fn call(&self, func: &str, args: &[String]) -> Result<ToolResponse, String> {
        let prompt = build_tool_prompt(func, args);
        let request = Request {
            model: MODEL,
            max_tokens: 512,
            messages: vec![Message { role: "user", content: prompt }],
        };

        let client = reqwest::blocking::Client::new();
        let response = client
            .post(API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .map_err(|e| format!("HTTP error: {e}"))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().unwrap_or_default();
            return Err(format!("API error {status}: {body}"));
        }

        let api_resp: Response = response
            .json()
            .map_err(|e| format!("Parse error: {e}"))?;

        let text = api_resp.content.first()
            .map(|b| b.text.trim().to_string())
            .unwrap_or_default();

        let json_text = extract_json(&text);
        let tool_result: ToolResult = serde_json::from_str(&json_text)
            .map_err(|e| format!("Tool JSON parse error: {e}\nRaw: {json_text}"))?;

        let llm_confidence = tool_result.confidence.clamp(0.0, 1.0);
        let schema_score = validate_schema(func, &tool_result.result);
        let confidence = round3(llm_confidence * schema_score);

        Ok(ToolResponse {
            value: tool_result.result,
            confidence,
            schema_score,
            tokens_used: api_resp.usage.input_tokens + api_resp.usage.output_tokens,
        })
    }

    fn name(&self) -> &'static str { "anthropic" }
}

pub fn get_api_key() -> Option<String> {
    std::env::var("ANTHROPIC_API_KEY").ok()
}

fn round3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }

fn validate_schema(func: &str, result: &serde_json::Value) -> f64 {
    match func {
        "search"               => validate_search(result),
        "read_url"             => validate_object_fields(result, &["url", "content", "word_count"]),
        "summarize"            => validate_summarize(result),
        "write_file" | "deploy" => if result.is_boolean() { 1.0 } else { 0.0 },
        "http_get" | "http_post" => validate_http(result),
        "classify"             => validate_classify(result),
        "extract"              => validate_extract(result),
        _                      => 1.0,
    }
}

fn field_present(obj: &serde_json::Map<String, serde_json::Value>, key: &str) -> bool {
    obj.get(key)
        .map(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true))
        .unwrap_or(false)
}

fn validate_object_fields(result: &serde_json::Value, fields: &[&str]) -> f64 {
    match result.as_object() {
        None => 0.0,
        Some(obj) => {
            let filled = fields.iter().filter(|&&f| field_present(obj, f)).count();
            filled as f64 / fields.len() as f64
        }
    }
}

fn validate_search(result: &serde_json::Value) -> f64 {
    let arr = match result.as_array() {
        Some(a) if !a.is_empty() => a,
        _ => return 0.0,
    };
    let required = ["url", "title", "snippet"];
    let scores: Vec<f64> = arr.iter().take(3).map(|item| {
        let filled = required.iter().filter(|&&f| {
            item.get(f)
                .map(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true))
                .unwrap_or(false)
        }).count();
        filled as f64 / required.len() as f64
    }).collect();
    scores.iter().sum::<f64>() / scores.len() as f64
}

fn validate_summarize(result: &serde_json::Value) -> f64 {
    let base = validate_object_fields(result, &["topic", "summary", "word_count"]);
    let summary_long_enough = result.get("summary")
        .and_then(|s| s.as_str())
        .map(|s| s.len() >= 20)
        .unwrap_or(false);
    if summary_long_enough { base } else { base * 0.5 }
}

fn validate_http(result: &serde_json::Value) -> f64 {
    let base = validate_object_fields(result, &["url", "status", "body"]);
    let is_success_status = result.get("status")
        .and_then(|s| s.as_u64())
        .map(|s| (200..300).contains(&s))
        .unwrap_or(false);
    if is_success_status { base } else { base * 0.7 }
}

fn validate_classify(result: &serde_json::Value) -> f64 {
    match result.as_str() {
        Some(s) if !s.is_empty() => 1.0,
        _ => 0.0,
    }
}

fn validate_extract(result: &serde_json::Value) -> f64 {
    match result.as_array() {
        Some(arr) if !arr.is_empty() => 1.0,
        _ => 0.0,
    }
}

fn build_tool_prompt(tool: &str, args: &[String]) -> String {
    let args_str = args.join(", ");
    format!(
        r#"You are a tool executor for an AI agent runtime. Execute the tool "{tool}" with these arguments: {args_str}

Respond ONLY with valid JSON matching this exact schema:
{{
  "result": <tool output — string, array, or object appropriate for {tool}>,
  "confidence": <float 0.0-1.0 representing your confidence in the result accuracy>
}}

Tool descriptions:
- search(query): returns array of {{url, title, snippet}} results
- read_url(url): returns {{url, content, word_count}} page object
- summarize(content, topic): returns {{topic, summary, word_count}} summary object
- write_file(path, content): returns true/false
- deploy(service): returns true/false
- http_get(url): returns {{url, status, body}} response object
- http_post(url, body): returns {{url, status, body}} response object
- classify(text): returns a category label string
- extract(text): returns array of key facts

No explanation. JSON only."#
    )
}

fn extract_json(text: &str) -> String {
    if let Some(start) = text.find('{') {
        if let Some(end) = text.rfind('}') {
            return text[start..=end].to_string();
        }
    }
    text.to_string()
}

#[derive(Debug, Serialize)]
struct Message {
    role: &'static str,
    content: String,
}

#[derive(Debug, Serialize)]
struct Request {
    model: &'static str,
    max_tokens: u32,
    messages: Vec<Message>,
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    text: String,
}

#[derive(Debug, Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct Response {
    content: Vec<ContentBlock>,
    usage: Usage,
}

#[derive(Debug, Deserialize)]
struct ToolResult {
    result: serde_json::Value,
    confidence: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn search_full_schema_scores_one() {
        let result = json!([
            { "url": "https://example.com", "title": "Example", "snippet": "Some snippet here" }
        ]);
        assert_eq!(validate_schema("search", &result), 1.0);
    }

    #[test]
    fn search_missing_snippet_penalized() {
        let result = json!([{ "url": "https://example.com", "title": "Example" }]);
        let score = validate_schema("search", &result);
        assert!(score < 1.0, "missing snippet should penalize score");
        assert!((score - 0.667).abs() < 0.01);
    }

    #[test]
    fn search_empty_array_scores_zero() {
        assert_eq!(validate_schema("search", &json!([])), 0.0);
    }

    #[test]
    fn summarize_full_schema_scores_one() {
        let result = json!({ "topic": "AI", "summary": "AI is transforming many industries rapidly.", "word_count": 7 });
        assert_eq!(validate_schema("summarize", &result), 1.0);
    }

    #[test]
    fn summarize_short_summary_penalized() {
        let result = json!({ "topic": "AI", "summary": "ok", "word_count": 1 });
        let score = validate_schema("summarize", &result);
        assert!(score < 1.0, "short summary should penalize score");
    }

    #[test]
    fn read_url_missing_content_penalized() {
        let result = json!({ "url": "https://example.com", "word_count": 100 });
        let score = validate_schema("read_url", &result);
        assert!((score - 0.667).abs() < 0.01);
    }

    #[test]
    fn write_file_bool_scores_one() {
        assert_eq!(validate_schema("write_file", &json!(true)), 1.0);
        assert_eq!(validate_schema("write_file", &json!(false)), 1.0);
    }

    #[test]
    fn write_file_non_bool_scores_zero() {
        assert_eq!(validate_schema("write_file", &json!("ok")), 0.0);
        assert_eq!(validate_schema("write_file", &json!(null)), 0.0);
    }

    #[test]
    fn http_success_status_scores_full() {
        let result = json!({ "url": "https://api.example.com", "status": 200, "body": "{}" });
        assert_eq!(validate_schema("http_get", &result), 1.0);
    }

    #[test]
    fn http_error_status_penalized() {
        let result = json!({ "url": "https://api.example.com", "status": 500, "body": "error" });
        let score = validate_schema("http_get", &result);
        assert!(score < 1.0, "5xx status should penalize score");
    }

    #[test]
    fn classify_empty_string_scores_zero() {
        assert_eq!(validate_schema("classify", &json!("")), 0.0);
        assert_eq!(validate_schema("classify", &json!(null)), 0.0);
    }

    #[test]
    fn classify_non_empty_scores_one() {
        assert_eq!(validate_schema("classify", &json!("science")), 1.0);
    }

    #[test]
    fn extract_empty_array_scores_zero() {
        assert_eq!(validate_schema("extract", &json!([])), 0.0);
    }

    #[test]
    fn extract_non_empty_scores_one() {
        assert_eq!(validate_schema("extract", &json!(["fact1", "fact2"])), 1.0);
    }

    #[test]
    fn unknown_tool_scores_one() {
        assert_eq!(validate_schema("custom_tool", &json!(null)), 1.0);
    }

    #[test]
    fn blended_confidence_applies_schema_penalty() {
        // validate_schema is applied in `call()` but we can test the math:
        // llm_conf=0.9, schema_score=0.667 → blended = round3(0.9 * 0.667) = 0.600
        let blended = round3(0.9 * (2.0 / 3.0));
        assert!((blended - 0.6).abs() < 0.001);
    }
}
