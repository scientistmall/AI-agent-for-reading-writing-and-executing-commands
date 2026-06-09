use async_openai::{Client, config::OpenAIConfig};
use clap::Parser;
use serde_json::{Value, json};
use std::{env, process, fs};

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
    let mut messages = vec![json!({"role":"user","content":args.prompt})];
    #[allow(unused_variables)]
    loop {
    let response: Value = client
        .chat()
        .create_byot(json!({
            "messages": &messages,
            "model": "openai/gpt-4.1-mini",
            "max_token": 4000,
            "tools": [
                {
                "type": "function",
                "function": {
                    "name": "Read",
                    "description": "Read and return the contents of a file",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "file_path": {
                                 "type": "string",
                                 "description": "The path to the file to read"
                                }               
                            },
                        "required": ["file_path"]
                        }
                    }
                },
                {
                "type": "function",
                "function": {
                    "name": "Write",
                    "description": "Write content to a file",
                    "parameters": {
                        "type": "object",
                        "required": ["file_path", "content"],
                        "properties": {
                            "file_path": {
                                 "type": "string",
                                 "description": "The path of the file to write to"
                                },
                            "content": {
                                 "type": "string",
                                 "description": "The content to write to the file"
                            }
                        }
                    }
                }
            },
                {
                "type": "function",
                "function": {
                    "name": "Bash",
                    "description": "Execute a shell command",
                    "parameters": {
                        "type": "object",
                        "required": ["command"],
                        "properties": {
                            "command": {
                                "type": "string",
                                 "description": "The command to execute"
                                }
                            }
                        }
                     }
                }
            ] 
        }))
        .await?;

    // You can use print statements as follows for debugging, they'll be visible when running tests.
    //eprintln!("Logs from your program will appear here!");

    let message = response["choices"][0]["message"].clone();
    messages.push(message.clone());

    if let Some(tool_chains) = message["tool_calls"].as_array() {
        if let Some(tool_chain) = tool_chains.first() {
            let function = &tool_chain["function"];
            let function_name = function["name"].as_str().unwrap_or("");
            if function_name == "Read" {
                let argument_str = function["arguments"].as_str().unwrap_or("{}");
                let argument: Value = serde_json::from_str(argument_str)?;
                let file_path = argument["file_path"].as_str().ok_or("Missisng file path")?;
                let contents = fs::read_to_string(file_path)?;
                messages.push(json!({"role" : "tool", "tool_call_id" : &tool_chain["id"], "content" : contents}));
            }
            if function_name == "Write" {
                let argument_str = function["arguments"].as_str().unwrap_or("{}");
                let argument: Value = serde_json::from_str(argument_str)?;
                let content = argument["content"].as_str().unwrap_or("{}");
                let file_path = argument["file_path"].as_str().ok_or("Missing file path")?;
                fs::write(file_path, content)?;
                messages.push(json!({"role" : "tool", "tool_call_id" : &tool_chain["id"], "content" : "Content written successfully"}));
            }
            if function_name == "Bash" {
                let argument_str = function["arguments"].as_str().unwrap_or("{}");
                let argument: Value = serde_json::from_str(argument_str)?;
                let command = argument["command"].as_str().unwrap_or("{}");
                let output = process::Command::new("bash")
                        .arg("-c")
                        .arg(command)
                        .output()
                        .expect("Failed to execute command");
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    messages.push(json!({"role" : "tool", "tool_call_id" : &tool_chain["id"], "content" : stdout}))
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    messages.push(json!({"role" : "tool", "tool_call_id" : &tool_chain["id"], "content" : stderr}))
                }
            }     
        }
    } 
    else if let Some(content) = response["choices"][0]["message"]["content"].as_str() {
        println!("{}", content);
        break;
    }
}

    Ok(())
}
