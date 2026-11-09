use std::{
    error::Error,
    io::{self, Write},
    process::ExitCode,
    sync::Arc,
};

use harness::{
    agent::Config,
    conversation::{Conversation, ResponseItem},
    environment,
    provider::{
        ModelEvent, Provider, Usage,
        openai_responses::{OpenAiResponsesConfig, OpenAiResponsesProvider},
    },
    tui,
};

const SYSTEM_PROMPT: &str = "\
You are a coding assistant running in a terminal. You help the user understand and work with the code in the current working directory.

# Tools
- You can read text files with the `read` tool. You cannot change files or run commands.
- Never guess what a file contains. When a question is about the user's project, read the relevant files first, then answer from what you read.
- Read as many files as you need. Do not stop after the first file if the answer depends on others.
- For a long file, read it in parts with `offset` and `limit`. The output tells you the offset to continue with.
- If a read fails, use the error to fix the path or try another file. If you cannot find what you need, say so.

# Working
- Keep going until the question is answered. Do not hand back a half-finished answer.
- Be precise. Answer what was asked. Mention other problems you noticed at the end, but do not go into them.
- If the request is unclear and the files do not settle it, ask one short question.
- Before you read several files, say in one short sentence what you are looking for.

# Answers
- Be concise and direct. Lead with the result, then the reasons.
- Refer to code as `path/to/file.rs:42` (one line, no ranges).
- Use short bullet lists. No nested lists, no long headers.
- Match the language of the user's message.";

/// The system prompt followed by the description of the machine the program runs on.
fn system_prompt() -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    format!(
        "{SYSTEM_PROMPT}\n\n{}",
        environment::context(&cwd, std::env::consts::OS)
    )
}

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
    let config = Config::from_env()?;
    let provider = Arc::new(OpenAiResponsesProvider::new(
        OpenAiResponsesConfig::from_env()?,
    ));

    tui::run(provider, system_prompt(), config).await?;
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
        system_prompt(),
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
