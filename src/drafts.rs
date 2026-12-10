use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process,
};

pub fn save(folder: &Path, chat_id: i64, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let destination = draft_path(folder, chat_id);
    let temporary = folder.join(format!("{chat_id}.{}.tmp", process::id()));
    let mut file = fs::File::create_new(&temporary)?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all());
    drop(file);
    let result = result.and_then(|()| fs::rename(&temporary, destination));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub fn load(folder: &Path, chat_id: i64) -> io::Result<Option<String>> {
    match fs::read_to_string(draft_path(folder, chat_id)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn clear(folder: &Path, chat_id: i64) -> io::Result<()> {
    match fs::remove_file(draft_path(folder, chat_id)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn draft_path(folder: &Path, chat_id: i64) -> PathBuf {
    folder.join(format!("{chat_id}.txt"))
}
