use serde_json::Value;
use std::error::Error;
use std::future::Future;
use std::pin::Pin;

mod bash;
mod read;
mod registry;
mod write;

pub use bash::BashTool;
pub use read::ReadTool;
pub use registry::ToolRegistry;
pub use write::WriteTool;

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub content: String,
    #[allow(unused)]
    pub metadata: Option<Value>,
}

impl ToolResult {
    #[allow(unused)]
    pub fn new(content: String) -> Self {
        Self {
            content,
            metadata: None,
        }
    }

    pub fn with_metadata(content: String, metadata: Value) -> Self {
        Self {
            content,
            metadata: Some(metadata),
        }
    }
}

/// Trait that all tools must implement
pub trait Tool: Send + Sync {
    /// Returns the name of the tool
    fn name(&self) -> &str;

    /// Returns the description of the tool
    fn description(&self) -> &str;

    /// Returns the JSON schema for the tool's parameters
    fn parameters(&self) -> Value;

    /// Executes the tool with the given arguments
    fn execute(
        &self,
        args: Value,
    ) -> Pin<Box<dyn Future<Output = Result<ToolResult, Box<dyn Error + Send + Sync>>> + Send + '_>>;
}
