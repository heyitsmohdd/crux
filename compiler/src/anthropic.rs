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

        Ok(ToolResponse {
            value: tool_result.result,
            confidence: tool_result.confidence.clamp(0.0, 1.0),
            tokens_used: api_resp.usage.input_tokens + api_resp.usage.output_tokens,
        })
    }

    fn name(&self) -> &'static str { "anthropic" }
}

pub fn get_api_key() -> Option<String> {
    std::env::var("ANTHROPIC_API_KEY").ok()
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
