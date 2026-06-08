use rand::Rng;
use serde_json::{json, Value};
use crate::backend::{ToolBackend, ToolResponse};

pub struct MockBackend;

impl ToolBackend for MockBackend {
    fn call(&self, func: &str, args: &[String]) -> Result<ToolResponse, String> {
        let mut rng = rand::thread_rng();
        let tokens_used = rng.gen_range(150..400_u32);

        let (value, confidence) = match func {
            "search"     => mock_search(args.first().map(String::as_str).unwrap_or(""), &mut rng),
            "read_url"   => mock_read_url(args.first().map(String::as_str).unwrap_or(""), &mut rng),
            "summarize"  => mock_summarize(args.get(1).or(args.first()).map(String::as_str).unwrap_or(""), &mut rng),
            "write_file" => (json!(true), 0.99),
            "deploy"     => (json!(true), rng.gen_range(0.90..=0.98_f64)),
            "http_get"   => mock_http(args.first().map(String::as_str).unwrap_or(""), 200, &mut rng),
            "http_post"  => mock_http(args.first().map(String::as_str).unwrap_or(""), 201, &mut rng),
            "classify"   => mock_classify(args.first().map(String::as_str).unwrap_or(""), &mut rng),
            "extract"    => mock_extract(args.first().map(String::as_str).unwrap_or(""), &mut rng),
            _            => (Value::Null, 0.5),
        };

        Ok(ToolResponse { value, confidence: round3(confidence), schema_score: 1.0, tokens_used })
    }

    fn name(&self) -> &'static str { "mock" }
}

fn round3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }

fn mock_search(query: &str, rng: &mut impl Rng) -> (Value, f64) {
    let q = query.replace(' ', "_");
    (json!([
        { "url": format!("https://wiki.example.com/{q}"), "title": format!("{query} — Overview"), "snippet": format!("Comprehensive overview of {query}...") },
        { "url": format!("https://papers.example.com/{q}"), "title": format!("Recent advances in {query}"), "snippet": format!("New research on {query} shows...") }
    ]), rng.gen_range(0.88..=0.96_f64))
}

fn mock_read_url(url: &str, rng: &mut impl Rng) -> (Value, f64) {
    let word_count = rng.gen_range(800..3000_u32);
    (json!({
        "url": url,
        "content": format!("<article>Content from {url}. Key points: definition, history, applications.</article>"),
        "word_count": word_count
    }), rng.gen_range(0.82..=0.94_f64))
}

fn mock_summarize(topic: &str, rng: &mut impl Rng) -> (Value, f64) {
    (json!({
        "topic": topic,
        "summary": format!("{topic} is a rapidly evolving field. Key findings indicate promising developments in efficiency and accuracy."),
        "word_count": 150
    }), rng.gen_range(0.74..=0.89_f64))
}

fn mock_http(url: &str, status: u32, rng: &mut impl Rng) -> (Value, f64) {
    (json!({ "url": url, "status": status, "body": format!("{{\"data\": \"response from {url}\"}}") }),
     rng.gen_range(0.85..=0.95_f64))
}

fn mock_classify(text: &str, rng: &mut impl Rng) -> (Value, f64) {
    let label: String = text.chars().take(10).collect();
    (json!(format!("category:{label}")), rng.gen_range(0.70..=0.88_f64))
}

fn mock_extract(text: &str, rng: &mut impl Rng) -> (Value, f64) {
    let prefix: String = text.chars().take(8).collect();
    (json!([format!("key_fact_1_{prefix}"), "key_fact_2", "key_fact_3"]),
     rng.gen_range(0.75..=0.88_f64))
}
