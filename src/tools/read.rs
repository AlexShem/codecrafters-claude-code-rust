use crate::tools::{Tool, ToolResult};
use serde_json::{Value, json};
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use tokio::fs;

pub struct ReadTool;

impl ReadTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ReadTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for ReadTool {
    fn name(&self) -> &str {
        "Read"
    }

    fn description(&self) -> &str {
        "Read and return the contents of a file"
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "file_path": {
                    "type": "string",
                    "description": "The path to the file to read"
                }
            },
            "required": ["file_path"],
            "additionalProperties": false
        })
    }

    fn execute(
        &self,
        args: Value,
    ) -> Pin<Box<dyn Future<Output = Result<ToolResult, Box<dyn Error + Send + Sync>>> + Send + '_>>
    {
        Box::pin(async move {
            // Extract file_path from arguments
            let file_path = args
                .get("file_path")
                .and_then(|v| v.as_str())
                .ok_or("Missing or invalid 'file_path' parameter")?;

            // Read the file
            match fs::read_to_string(file_path).await {
                Ok(content) => Ok(ToolResult::with_metadata(
                    content.clone(),
                    json!({
                        "file_path": file_path,
                        "file_size": content.len()
                    }),
                )),
                Err(e) => Err(format!("Error reading file '{}': {}", file_path, e).into()),
            }
        })
    }
}
