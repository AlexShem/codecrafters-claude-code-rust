mod tools;

use crate::tools::{BashTool, ReadTool, ToolRegistry, WriteTool};
use async_openai::types::chat::{
    ChatCompletionMessageToolCalls, ChatCompletionRequestAssistantMessageArgs,
    ChatCompletionRequestMessage, ChatCompletionRequestToolMessage,
    ChatCompletionRequestUserMessage, CreateChatCompletionRequestArgs,
    CreateChatCompletionResponse,
};
use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde_json::json;
use std::sync::Arc;
use std::{env, process};

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    #[arg(short = 'p', long)]
    prompt: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    let base_url = env::var("OPENROUTER_BASE_URL")
        .unwrap_or_else(|_| "https://openrouter.ai/api/v1".to_string());

    let api_key = env::var("OPENROUTER_API_KEY").unwrap_or_else(|_| {
        eprintln!("OPENROUTER_API_KEY is not set");
        process::exit(1);
    });

    let config = OpenAIConfig::new()
        .with_api_base(base_url)
        .with_api_key(api_key);

    let client = Client::with_config(config);

    // Initialize the conversation with the user's prompt
    let mut messages: Vec<ChatCompletionRequestMessage> =
        ChatCompletionRequestUserMessage::from(args.prompt).into();

    let mut tool_registry = ToolRegistry::new();
    tool_registry.register(Box::new(ReadTool::new()));
    tool_registry.register(Box::new(WriteTool::new()));
    tool_registry.register(Box::new(BashTool::new()));

    // Wrap in Arc to share across tasks
    let tool_registry = Arc::new(tool_registry);

    let api_tools = tool_registry.to_api_tools();

    // Extract the first (and only) tool for now
    let read_tool = api_tools.clone();

    // Agent loop: continue until the model responds without tool calls
    loop {
        // Create the request with current messages and tools
        let request = CreateChatCompletionRequestArgs::default()
            .model("anthropic/claude-haiku-4.5")
            .messages(messages.clone())
            .tools(read_tool.clone())
            .build()?;

        let response: CreateChatCompletionResponse = client.chat().create(request).await?;

        // You can use print statements as follows for debugging, they'll be visible when running tests.
        // eprintln!("Logs from your program will appear here!");

        let response_message = response
            .choices
            .first()
            .ok_or("No choices")?
            .message
            .clone();

        // Check if the model wants to use tools
        if let Some(tool_calls) = response_message.tool_calls.clone() {
            // Model decided to call tools - execute them
            let mut handles = Vec::new();

            for tool_call_enum in tool_calls {
                // Extract the function tool call from the enum
                if let ChatCompletionMessageToolCalls::Function(tool_call) = tool_call_enum {
                    let name = tool_call.function.name.clone();
                    let args_str = tool_call.function.arguments.clone();
                    let tool_call_clone = tool_call.clone();
                    let registry = Arc::clone(&tool_registry);

                    let handle = tokio::spawn(async move {
                        // Parse arguments as JSON
                        let args: serde_json::Value = args_str.parse().unwrap_or_default();

                        // Execute the tool using the registry
                        match registry.execute(&name, args).await {
                            Ok(tool_result) => json!({ "file_content": tool_result.content }),
                            Err(e) => json!({ "error": e.to_string() }),
                        }
                    });
                    handles.push((handle, tool_call_clone));
                }
            }

            // Collect all tool execution results
            let mut function_responses = Vec::new();

            for (handle, tool_call_clone) in handles {
                if let Ok(response_content) = handle.await {
                    function_responses.push((tool_call_clone, response_content));
                }
            }

            // Convert tool calls back to the enum format
            let tool_calls_for_message: Vec<ChatCompletionMessageToolCalls> = function_responses
                .iter()
                .map(|(tool_call, _response_content)| {
                    ChatCompletionMessageToolCalls::Function(tool_call.clone())
                })
                .collect();

            // Add the assistant's message with tool calls to the conversation
            let assistant_message: ChatCompletionRequestMessage =
                ChatCompletionRequestAssistantMessageArgs::default()
                    .tool_calls(tool_calls_for_message)
                    .build()?
                    .into();

            messages.push(assistant_message);

            // Add each tool result to the conversation
            let tool_messages: Vec<ChatCompletionRequestMessage> = function_responses
                .iter()
                .map(|(tool_call, response_content)| {
                    ChatCompletionRequestMessage::Tool(ChatCompletionRequestToolMessage {
                        content: response_content.to_string().into(),
                        tool_call_id: tool_call.id.clone(),
                    })
                })
                .collect();

            messages.extend(tool_messages);

            // Continue the loop to get the next response from the model
        } else {
            // No tool calls - the model has finished, print the final response
            if let Some(content) = response_message.content {
                println!("{}", content);
            }
            break;
        }
    }

    Ok(())
}
