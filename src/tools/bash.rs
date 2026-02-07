use crate::tools::{Tool, ToolResult};
use serde_json::{Value, json};
use std::error::Error;
use std::future::Future;
use std::pin::Pin;
use tokio::process::Command;

pub struct BashTool;

impl BashTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BashTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for BashTool {
    fn name(&self) -> &str {
        "Bash"
    }

    fn description(&self) -> &str {
        "Execute a shell command and return its output"
    }

    fn parameters(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "The shell command to execute"
                }
            },
            "required": ["command"],
            "additionalProperties": false
        })
    }

    fn execute(
        &self,
        args: Value,
    ) -> Pin<Box<dyn Future<Output = Result<ToolResult, Box<dyn Error + Send + Sync>>> + Send + '_>>
    {
        Box::pin(async move {
            // Extract command from arguments
            let command_str = args
                .get("command")
                .and_then(|v| v.as_str())
                .ok_or("Missing or invalid 'command' parameter")?;

            // Execute command asynchronously using tokio's async process
            let output = Command::new("sh")
                .arg("-c")
                .arg(command_str)
                .output()
                .await
                .map_err(|e| format!("Failed to execute command: {}", e))?;

            let stdout = String::from_utf8_lossy(&output.stdout).to_string();
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            let exit_code = output.status.code();

            // Prepare metadata with execution details
            let metadata = json!({
                "command": args.get("command"),
                "exit_code": exit_code,
                "stderr": stderr,
                "success": output.status.success()
            });

            // Format the content based on success/failure
            let content = if output.status.success() {
                // Success case: return stdout, mention stderr if present
                if stderr.is_empty() {
                    stdout
                } else {
                    format!("{}\n[stderr]: {}", stdout, stderr.trim())
                }
            } else {
                // Failure case: show both stdout and stderr with clear labeling
                let exit_info = match exit_code {
                    Some(code) => format!("Exit code: {}", code),
                    None => "Exit code: unknown (terminated by signal)".to_string(),
                };

                let mut parts = vec![format!("Command failed. {}", exit_info)];

                if !stdout.is_empty() {
                    parts.push(format!("stdout: {}", stdout.trim()));
                }

                if !stderr.is_empty() {
                    parts.push(format!("stderr: {}", stderr.trim()));
                }

                parts.join("\n")
            };

            Ok(ToolResult::with_metadata(content, metadata))
        })
    }
}
