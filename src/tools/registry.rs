use crate::tools::{Tool, ToolResult};
use async_openai::types::chat::{ChatCompletionTool, ChatCompletionTools, FunctionObject};
use serde_json::Value;
use std::collections::HashMap;
use std::error::Error;

pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    /// Register a tool in the registry
    pub fn register(&mut self, tool: Box<dyn Tool>) {
        let name = tool.name().to_string();
        self.tools.insert(name, tool);
    }

    /// Gets a tool by name
    pub fn get(&self, name: &str) -> Option<&Box<dyn Tool>> {
        self.tools.get(name)
    }

    pub async fn execute(
        &self,
        name: &str,
        args: Value,
    ) -> Result<ToolResult, Box<dyn Error + Send + Sync>> {
        match self.get(name) {
            None => Err(format!("Tool '{}' not found in registry", name).into()),
            Some(tool) => tool.execute(args).await,
        }
    }

    /// Converts all registered tools to the format required by the OpenAI API
    pub fn to_api_tools(&self) -> Vec<ChatCompletionTools> {
        self.tools
            .values()
            .map(|tool| {
                ChatCompletionTools::Function(ChatCompletionTool {
                    function: FunctionObject {
                        name: tool.name().to_string(),
                        description: Some(tool.description().to_string()),
                        parameters: Some(tool.parameters()),
                        strict: None,
                    },
                })
            })
            .collect()
    }

    #[allow(unused)]
    /// Return the number of registered tools
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    #[allow(unused)]
    /// Checks if the registry is empty
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}
