use std::{
    error::Error,
    io::{self, Write},
    process::ExitCode,
    sync::Arc,
};

use harness::{
    conversation::{Conversation, ResponseItem},
    provider::{
        ModelEvent, Provider, Usage,
        openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider},
    },
    tui,
};

const PRINT_SYSTEM_PROMPT: &str = "You are a helpful assistant.";
const CHAT_SYSTEM_PROMPT: &str = PRINT_SYSTEM_PROMPT;

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), Box<dyn Error>> {
    load_dotenv()?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [flag, prompt] if flag == "--print" => {
            tokio::runtime::Runtime::new()?.block_on(print_answer(prompt))
        }
        [flag, ..] if flag == "--print" => Err("usage: harness --print \"<prompt>\"".into()),
        _ => tokio::runtime::Runtime::new()?.block_on(chat()),
    }
}

async fn chat() -> Result<(), Box<dyn Error>> {
    let provider = Arc::new(OpenAiResponsesProvider::new(
        OpenAiResponsesConfig::from_env()?,
    ));

    tui::run(provider, CHAT_SYSTEM_PROMPT.to_owned()).await?;
    Ok(())
}

/// Loads `.env` into the environment, if the file exists. Must run before the
/// runtime starts its threads, because changing the environment is not thread-safe.
fn load_dotenv() -> Result<(), dotenvy::Error> {
    match dotenvy::dotenv() {
        Ok(_) => Ok(()),
        Err(error) if error.not_found() => Ok(()),
        Err(error) => Err(error),
    }
}

/// Streams the answer to `prompt` to stdout and the token usage to stderr,
/// so that stdout holds only the answer (not even a final newline).
async fn print_answer(prompt: &str) -> Result<(), Box<dyn Error>> {
    let provider = OpenAiResponsesProvider::new(OpenAiResponsesConfig::from_env()?);
    let mut events = provider.stream(&question(prompt)).await?;
    let mut stdout = io::stdout();

    while let Some(event) = events.recv().await {
        match event? {
            ModelEvent::TextChunk(text) => {
                stdout.write_all(text.as_bytes())?;
                stdout.flush()?;
            }
            ModelEvent::ItemCompleted(_) => {}
            ModelEvent::Done { usage, .. } => eprintln!("\n{}", usage_line(&usage)),
        }
    }

    Ok(())
}

fn question(prompt: &str) -> Conversation {
    Conversation::new(
        PRINT_SYSTEM_PROMPT.to_owned(),
        vec![ResponseItem::User {
            text: prompt.to_owned(),
        }],
    )
}

fn usage_line(usage: &Usage) -> String {
    format!(
        "tokens: input {}, output {}, reasoning {}",
        usage.input_tokens, usage.output_tokens, usage.reasoning_tokens
    )
}
