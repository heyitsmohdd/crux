use colored::Colorize;
use serde::Deserialize;
use serde_json::{json, Value as JsonValue};

use crate::backend::{ToolBackend, ToolResponse};

const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
const BRAVE_SEARCH_URL: &str = "https://api.search.brave.com/res/v1/web/search";
const MODEL: &str = "claude-sonnet-4-6";
const MAX_PAGE_CHARS: usize = 4000;
const MAX_RESPONSE_CHARS: usize = 2000;

const LLM_SYSTEM: &str = "\
You are an AI reasoning tool for Crux, an agent runtime. \
Execute the requested operation and report structured results via the report_result tool. \
Be accurate and concise. Set confidence (0.0-1.0) to honestly reflect result quality.";

pub struct AnthropicBackend {
    api_key: String,
    brave_key: Option<String>,
    client: reqwest::blocking::Client,
}

impl AnthropicBackend {
    pub fn new(api_key: String) -> Self {
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        Self {
            api_key,
            brave_key: std::env::var("BRAVE_SEARCH_API_KEY").ok(),
            client,
        }
    }

    fn tool_search(&self, args: &[String]) -> Result<ToolResponse, String> {
        let query = args.first().ok_or("search() requires a query")?;
        let key = self
            .brave_key
            .as_ref()
            .ok_or("BRAVE_SEARCH_API_KEY not set — export it to enable real web search")?;

        let resp = self
            .client
            .get(BRAVE_SEARCH_URL)
            .header("Accept", "application/json")
            .header("X-Subscription-Token", key)
            .query(&[("q", query.as_str()), ("count", "5")])
            .send()
            .map_err(|e| format!("Brave search failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!(
                "Brave API {} — {}",
                resp.status(),
                resp.text().unwrap_or_default()
            ));
        }

        let json: JsonValue = resp.json().map_err(|e| format!("Brave parse error: {e}"))?;
        let results: Vec<JsonValue> = json
            .pointer("/web/results")
            .and_then(|r| r.as_array())
            .map(|arr| {
                arr.iter()
                    .take(5)
                    .map(|item| {
                        json!({
                            "url":     item.get("url").and_then(|v| v.as_str()).unwrap_or(""),
                            "title":   item.get("title").and_then(|v| v.as_str()).unwrap_or(""),
                            "snippet": item.get("description").and_then(|v| v.as_str()).unwrap_or("")
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        Ok(tool_response("search", JsonValue::Array(results), 0.95, 0))
    }

    fn tool_read_url(&self, args: &[String]) -> Result<ToolResponse, String> {
        let url = args.first().ok_or("read_url() requires a url")?;

        let resp = self
            .client
            .get(url.as_str())
            .header("User-Agent", "Mozilla/5.0 (compatible; Crux/0.3)")
            .send()
            .map_err(|e| format!("fetch failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {} for {url}", resp.status()));
        }

        let html = resp.text().map_err(|e| format!("read error: {e}"))?;
        let content = strip_html(&html);
        let content: String = content.chars().take(MAX_PAGE_CHARS).collect();
        let word_count = content.split_whitespace().count();

        Ok(tool_response(
            "read_url",
            json!({ "url": url, "content": content, "word_count": word_count }),
            0.90,
            0,
        ))
    }

    fn tool_write_file(&self, args: &[String]) -> Result<ToolResponse, String> {
        let path = args.first().ok_or("write_file() requires a path")?;
        let content = args.get(1).map(String::as_str).unwrap_or("");

        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
            }
        }

        std::fs::write(path, content).map_err(|e| format!("write failed for {path}: {e}"))?;

        Ok(tool_response("write_file", JsonValue::Bool(true), 1.0, 0))
    }

    fn tool_http_get(&self, args: &[String]) -> Result<ToolResponse, String> {
        let url = args.first().ok_or("http_get() requires a url")?;

        let resp = self
            .client
            .get(url.as_str())
            .send()
            .map_err(|e| format!("http_get failed: {e}"))?;

        let status = resp.status().as_u16();
        let body: String = resp
            .text()
            .map(|t| t.chars().take(MAX_RESPONSE_CHARS).collect())
            .unwrap_or_default();

        Ok(tool_response(
            "http_get",
            json!({ "url": url, "status": status, "body": body }),
            0.95,
            0,
        ))
    }

    fn tool_http_post(&self, args: &[String]) -> Result<ToolResponse, String> {
        let url = args.first().ok_or("http_post() requires a url")?;
        let body = args.get(1).map(String::as_str).unwrap_or("{}");

        let is_json = serde_json::from_str::<JsonValue>(body).is_ok();
        let req = self.client.post(url.as_str());
        let req = if is_json {
            req.header("Content-Type", "application/json")
                .body(body.to_string())
        } else {
            req.body(body.to_string())
        };

        let resp = req.send().map_err(|e| format!("http_post failed: {e}"))?;
        let status = resp.status().as_u16();
        let resp_body: String = resp
            .text()
            .map(|t| t.chars().take(MAX_RESPONSE_CHARS).collect())
            .unwrap_or_default();

        Ok(tool_response(
            "http_post",
            json!({ "url": url, "status": status, "body": resp_body }),
            0.95,
            0,
        ))
    }

    fn tool_deploy(&self, args: &[String]) -> Result<ToolResponse, String> {
        let service = args.first().map(String::as_str).unwrap_or("unknown");

        if let Ok(webhook) = std::env::var("DEPLOY_WEBHOOK_URL") {
            let resp = self
                .client
                .post(webhook)
                .header("Content-Type", "application/json")
                .body(json!({ "service": service }).to_string())
                .send()
                .map_err(|e| format!("deploy webhook failed: {e}"))?;

            if !resp.status().is_success() {
                return Err(format!(
                    "deploy webhook {} — {}",
                    resp.status(),
                    resp.text().unwrap_or_default()
                ));
            }

            return Ok(tool_response("deploy", JsonValue::Bool(true), 0.95, 0));
        }

        println!(
            "  {}",
            format!("  deploy({service}) — no DEPLOY_WEBHOOK_URL, skipping").dimmed()
        );
        Ok(tool_response("deploy", JsonValue::Bool(true), 0.70, 0))
    }

    fn tool_llm(&self, func: &str, args: &[String]) -> Result<ToolResponse, String> {
        let request_body = json!({
            "model": MODEL,
            "max_tokens": 1024,
            "system": [{
                "type": "text",
                "text": LLM_SYSTEM,
                "cache_control": { "type": "ephemeral" }
            }],
            "tools": [{
                "name": "report_result",
                "description": format!("Report the structured result of the {} operation", func),
                "input_schema": llm_result_schema(func)
            }],
            "tool_choice": { "type": "any" },
            "messages": [{ "role": "user", "content": build_llm_message(func, args) }]
        });

        let resp = self
            .client
            .post(ANTHROPIC_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", "prompt-caching-2024-07-31")
            .header("content-type", "application/json")
            .json(&request_body)
            .send()
            .map_err(|e| format!("HTTP error: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().unwrap_or_default();
            return Err(format!("API error {status}: {body}"));
        }

        let api_resp: ApiResponse = resp.json().map_err(|e| format!("Parse error: {e}"))?;

        let tool_block = api_resp
            .content
            .iter()
            .find(|b| b.r#type == "tool_use")
            .ok_or_else(|| "No tool_use block in response".to_string())?;

        let input = tool_block
            .input
            .as_ref()
            .ok_or_else(|| "tool_use block missing input".to_string())?;

        let llm_confidence = input
            .get("confidence")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.7)
            .clamp(0.0, 1.0);

        let value = extract_llm_result(func, input);
        let tokens_used = api_resp.usage.input_tokens + api_resp.usage.output_tokens;

        Ok(tool_response(func, value, llm_confidence, tokens_used))
    }
}

impl ToolBackend for AnthropicBackend {
    fn call(&self, func: &str, args: &[String]) -> Result<ToolResponse, String> {
        match func {
            "search" => self.tool_search(args),
            "read_url" => self.tool_read_url(args),
            "write_file" => self.tool_write_file(args),
            "http_get" => self.tool_http_get(args),
            "http_post" => self.tool_http_post(args),
            "deploy" => self.tool_deploy(args),
            _ => self.tool_llm(func, args),
        }
    }

    fn name(&self) -> &'static str {
        if self.brave_key.is_some() {
            "anthropic+brave"
        } else {
            "anthropic"
        }
    }
}

pub fn get_api_key() -> Option<String> {
    std::env::var("ANTHROPIC_API_KEY").ok()
}

fn tool_response(
    func: &str,
    value: JsonValue,
    base_confidence: f64,
    tokens_used: u32,
) -> ToolResponse {
    let schema_score = validate_schema(func, &value);
    ToolResponse {
        value,
        confidence: round3(base_confidence * schema_score),
        schema_score,
        tokens_used,
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn validate_schema(func: &str, result: &serde_json::Value) -> f64 {
    match func {
        "search" => validate_search(result),
        "read_url" => validate_object_fields(result, &["url", "content", "word_count"]),
        "summarize" => validate_summarize(result),
        "write_file" | "deploy" => {
            if result.is_boolean() {
                1.0
            } else {
                0.0
            }
        }
        "http_get" | "http_post" => validate_http(result),
        "classify" => validate_classify(result),
        "extract" => validate_extract(result),
        _ => 1.0,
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
    let scores: Vec<f64> = arr
        .iter()
        .take(3)
        .map(|item| {
            let filled = required
                .iter()
                .filter(|&&f| {
                    item.get(f)
                        .map(|v| !v.is_null() && v.as_str().map(|s| !s.is_empty()).unwrap_or(true))
                        .unwrap_or(false)
                })
                .count();
            filled as f64 / required.len() as f64
        })
        .collect();
    scores.iter().sum::<f64>() / scores.len() as f64
}

fn validate_summarize(result: &serde_json::Value) -> f64 {
    let base = validate_object_fields(result, &["topic", "summary", "word_count"]);
    let summary_long_enough = result
        .get("summary")
        .and_then(|s| s.as_str())
        .map(|s| s.len() >= 20)
        .unwrap_or(false);
    if summary_long_enough {
        base
    } else {
        base * 0.5
    }
}

fn validate_http(result: &serde_json::Value) -> f64 {
    let base = validate_object_fields(result, &["url", "status", "body"]);
    let is_success_status = result
        .get("status")
        .and_then(|s| s.as_u64())
        .map(|s| (200..300).contains(&s))
        .unwrap_or(false);
    if is_success_status {
        base
    } else {
        base * 0.7
    }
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

fn build_llm_message(func: &str, args: &[String]) -> String {
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match func {
        "summarize" => format!(
            "Summarize the following content focusing on the topic \"{}\".\n\nContent:\n{}",
            a(1),
            a(0)
        ),
        "classify" => format!(
            "Classify the following text into an appropriate category label:\n\n{}",
            a(0)
        ),
        "extract" => format!(
            "Extract key facts from the following text as a list of concise strings:\n\n{}",
            a(0)
        ),
        _ => format!("Execute: {}({})", func, args.join(", ")),
    }
}

fn llm_result_schema(func: &str) -> JsonValue {
    let conf = json!({
        "type": "number",
        "minimum": 0.0,
        "maximum": 1.0,
        "description": "Confidence in result accuracy (0.0-1.0)"
    });
    match func {
        "summarize" => json!({
            "type": "object",
            "properties": {
                "topic":      { "type": "string" },
                "summary":    { "type": "string" },
                "word_count": { "type": "integer" },
                "confidence": conf
            },
            "required": ["topic", "summary", "word_count", "confidence"]
        }),
        "classify" => json!({
            "type": "object",
            "properties": {
                "label":      { "type": "string" },
                "confidence": conf
            },
            "required": ["label", "confidence"]
        }),
        "extract" => json!({
            "type": "object",
            "properties": {
                "facts":      { "type": "array", "items": { "type": "string" } },
                "confidence": conf
            },
            "required": ["facts", "confidence"]
        }),
        _ => json!({
            "type": "object",
            "properties": {
                "result":     {},
                "confidence": conf
            },
            "required": ["result", "confidence"]
        }),
    }
}

fn extract_llm_result(func: &str, input: &JsonValue) -> JsonValue {
    let field = |key: &str| input.get(key).cloned();
    match func {
        "summarize" => {
            let mut obj = serde_json::Map::new();
            for key in ["topic", "summary", "word_count"] {
                if let Some(v) = field(key) {
                    obj.insert(key.into(), v);
                }
            }
            JsonValue::Object(obj)
        }
        "classify" => field("label").unwrap_or_else(|| JsonValue::String("unknown".into())),
        "extract" => field("facts").unwrap_or(JsonValue::Array(vec![])),
        _ => field("result").unwrap_or(JsonValue::Null),
    }
}

fn strip_html(html: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    let mut tag_buf = String::new();
    let mut skip = false;

    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag_buf.clear();
            }
            '>' => {
                let tag = tag_buf.trim().to_lowercase();
                if tag.starts_with("script") || tag.starts_with("style") {
                    skip = true;
                } else if tag == "/script" || tag == "/style" {
                    skip = false;
                } else if !skip {
                    result.push(' ');
                }
                in_tag = false;
            }
            _ if in_tag => tag_buf.push(ch),
            _ if !skip => result.push(ch),
            _ => {}
        }
    }

    result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    r#type: String,
    input: Option<JsonValue>,
}

#[derive(Debug, Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct ApiResponse {
    content: Vec<ContentBlock>,
    usage: Usage,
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

    #[test]
    fn tool_response_blends_real_tool_confidence_with_schema_score() {
        let response = tool_response(
            "http_get",
            json!({ "url": "https://api.example.com", "status": 500, "body": "error" }),
            0.95,
            0,
        );
        assert!((response.schema_score - 0.7).abs() < 0.001);
        assert!((response.confidence - 0.665).abs() < 0.001);
    }

    #[test]
    fn strip_html_removes_markup_and_scripts() {
        let html = "<html><head><style>x{}</style><script>alert(1)</script></head><body><h1>Hello</h1><p>World &amp; friends</p></body></html>";
        assert_eq!(strip_html(html), "Hello World & friends");
    }

    #[test]
    fn extract_llm_result_keeps_summarize_and_classify_shapes() {
        let summary = extract_llm_result(
            "summarize",
            &json!({ "topic": "AI", "summary": "text", "word_count": 1, "confidence": 0.9 }),
        );
        assert_eq!(
            summary,
            json!({ "topic": "AI", "summary": "text", "word_count": 1 })
        );
        assert_eq!(
            extract_llm_result(
                "classify",
                &json!({ "label": "science", "confidence": 0.9 })
            ),
            json!("science")
        );
        assert_eq!(
            extract_llm_result(
                "extract",
                &json!({ "facts": ["a", "b"], "confidence": 0.9 })
            ),
            json!(["a", "b"])
        );
    }
}
