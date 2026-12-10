#[path = "../drafts.rs"]
mod drafts;

use std::{env, io, path::PathBuf, process::ExitCode};

const HELP: &str = "BubbyGram\n\
    Usage:\n  bubbygram-cli draft save <chat-id> <text>\n\
    \x20 bubbygram-cli draft show <chat-id>\n\
    \x20 bubbygram-cli draft clear <chat-id>\n\
    \x20 bubbygram-cli --version";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let (chat, action) = match args.as_slice() {
        [] => {
            println!("{HELP}");
            return Ok(());
        }
        [option] if option == "--help" => {
            println!("{HELP}");
            return Ok(());
        }
        [option] if option == "--version" => {
            println!("BubbyGram {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        [group, action, chat, text] if group == "draft" && action == "save" => {
            (chat, DraftAction::Save(text))
        }
        [group, action, chat] if group == "draft" && action == "show" => (chat, DraftAction::Show),
        [group, action, chat] if group == "draft" && action == "clear" => {
            (chat, DraftAction::Clear)
        }
        _ => return Err(HELP.into()),
    };

    let chat_id = chat.parse::<i64>().map_err(|_| "Invalid chat ID")?;
    let root = env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .ok_or("LOCALAPPDATA is missing")?;
    let folder = PathBuf::from(root).join("BubbyGram").join("drafts");
    match action {
        DraftAction::Save(text) => drafts::save(&folder, chat_id, text)?,
        DraftAction::Show => {
            let text = drafts::load(&folder, chat_id)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "No draft for this chat"))?;
            print!("{text}");
        }
        DraftAction::Clear => drafts::clear(&folder, chat_id)?,
    }
    Ok(())
}

enum DraftAction<'a> {
    Save(&'a str),
    Show,
    Clear,
}
