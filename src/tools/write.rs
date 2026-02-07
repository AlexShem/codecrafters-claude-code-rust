use crate::tools::{Tool, ToolResult};
use serde_json::{Value, json};
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use tokio::fs;

pub struct WriteTool;

impl WriteTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for WriteTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for WriteTool {
    fn name(&self) -> &str {
        "Write"
    }

    fn description(&self) -> &str {
        "Write content to a file"
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "file_path": {
                    "type": "string",
                    "description": "The path of the file to write to"
                },
                "content": {
                  "type": "string",
                  "description": "The content to write to the file"
                }
            },
            "required": ["file_path", "content"],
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

            // Extract content from arguments
            let content = args
                .get("content")
                .and_then(|c| c.as_str())
                .ok_or("Missing or invalid 'content' parameter")?;

            // Write the file
            match fs::write(file_path, content).await {
                Ok(_) => Ok(ToolResult::with_metadata(
                    "Success".to_string(),
                    json!({
                        "lines_written": content.lines().count()
                    }),
                )),
                Err(e) => Err(format!("Error writing file '{}': {}", file_path, e).into()),
            }

            // Read the file
            // match fs::read_to_string(file_path).await {
            //     Ok(content) => Ok(ToolResult::with_metadata(
            //         content.clone(),
            //         json!({
            //             "file_path": file_path,
            //             "file_size": content.len()
            //         }),
            //     )),
            //     Err(e) => Err(format!("Error reading file '{}': {}", file_path, e).into()),
            // }
        })
    }
}
