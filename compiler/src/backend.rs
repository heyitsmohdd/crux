pub struct ToolResponse {
    pub value: serde_json::Value,
    pub confidence: f64,
    pub schema_score: f64,
    pub tokens_used: u32,
}

pub trait ToolBackend: Send + Sync {
    fn call(&self, func: &str, args: &[String]) -> Result<ToolResponse, String>;
    fn name(&self) -> &'static str;
}
