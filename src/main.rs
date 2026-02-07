use async_openai::types::chat::{
    ChatCompletionMessageToolCalls, ChatCompletionRequestUserMessage, ChatCompletionTool,
    CreateChatCompletionRequestArgs, CreateChatCompletionResponse, FunctionObjectArgs,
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

    let request = CreateChatCompletionRequestArgs::default()
        .model("anthropic/claude-haiku-4.5")
        .messages([ChatCompletionRequestUserMessage::from(args.prompt).into()])
        .tools(ChatCompletionTool {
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
        })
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

    // Handle two cases: tool calls or text response
    if let Some(tool_calls) = response_message.tool_calls {
        // Case 1: Model decided to call a tool
        // For this stage, we only handle the first tool call
        if let Some(ChatCompletionMessageToolCalls::Function(tool_call)) = tool_calls.first() {
            let function_name = &tool_call.function.name;
            let arguments = &tool_call.function.arguments;

            // Execute the tool and print the result
            let result = call_fn(function_name, arguments).await?;

            // For the Read tool, extract and print the file content
            if let Some(file_content) = result.get("file_content").and_then(|v| v.as_str()) {
                println!("{}", file_content);
            }
        }
    } else if let Some(content) = response_message.content {
        // Case 2: Model responded with text
        println!("{}", content);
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
