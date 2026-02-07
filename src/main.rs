use async_openai::types::chat::{
    ChatCompletionMessageToolCalls, ChatCompletionRequestAssistantMessageArgs,
    ChatCompletionRequestMessage, ChatCompletionRequestToolMessage,
    ChatCompletionRequestUserMessage, ChatCompletionTool, CreateChatCompletionRequestArgs,
    CreateChatCompletionResponse, FunctionObjectArgs,
};
use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde_json::json;
use std::collections::HashMap;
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

    // Define the available tools
    let read_tool = ChatCompletionTool {
        function: FunctionObjectArgs::default()
            .name("Read")
            .description("Read and return the contents of a file")
            .parameters(json!({
                "type": "object",
                "properties": {
                    "file_path": {
                        "type": "string",
                        "description": "The path to the file to read"
                    }
                },
                "required": ["file_path"]
            }))
            .build()?,
    };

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
                    let args = tool_call.function.arguments.clone();
                    let tool_call_clone = tool_call.clone();

                    let handle =
                        tokio::spawn(
                            async move { call_fn(&name, &args).await.unwrap_or_default() },
                        );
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

async fn call_fn(name: &str, args: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let mut available_functions: HashMap<&str, fn(&str) -> serde_json::Value> = HashMap::new();
    available_functions.insert("Read", read_file);

    let function_args: serde_json::Value = args.parse()?;

    let file_path = function_args["file_path"].as_str().unwrap();
    let function = available_functions.get(name).unwrap();
    let function_response = function(file_path);

    Ok(function_response)
}

fn read_file(file_path: &str) -> serde_json::Value {
    let file_content = std::fs::read_to_string(file_path).unwrap();

    let content = json!({
        "file_content": file_content
    });

    content
}
