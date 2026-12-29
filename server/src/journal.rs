//! Request log: what the game asked and what it was answered, one file per run. Needed to find out what the fields mean.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};

use crate::clock;
use crate::game::{Answered, BEAT, answer};
use crate::proto::protocol;

const KEEP: usize = 10; // latest files

pub struct Journal(Mutex<Option<File>>);

impl Journal {
    pub fn open(folder: &Path) -> Journal {
        let mut old: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "jsonl")).collect();
        old.sort();
        for path in old.iter().take((old.len() + 1).saturating_sub(KEEP)) {
            let _ = fs::remove_file(path);
        }
        let file = fs::create_dir_all(folder).and_then(|()| File::create(folder.join(format!("{:.0}.jsonl", clock::real()))));
        Journal(Mutex::new(file.ok()))
    }

    pub fn write(&self, done: &Answered) {
        if done.kind == BEAT && done.response.has(answer::OK) {
            return; // connection check every second
        }
        let mut response = Value::from(&done.response);
        if done.response.has(answer::REGISTER) {
            response[answer::REGISTER.to_string()]["2"] = "***".into(); // the player's key is not written to the log
        }
        let name = protocol().requests.get(&done.kind).map_or("?", |asked| &asked.name);
        let line = json!({"time": clock::real(), "type": done.kind, "name": name, "user": done.user, "stub": !done.known,
                          "request": Value::from(&done.request), "response": response});
        if let Some(file) = self.0.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }
}
