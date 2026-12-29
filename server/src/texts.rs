//! The game's own words. The project has none of them, only their keys: `@UPGRADE_LOCK_TITLES`, with values `@LEVEL_X(5)`.
//! The words in every language of the game come from the owner's own copy of it: the patcher writes them to `data/game/strings.json`.
//! A text gets them on its way out: to the game in the language of the phone, to the control panel in English.
//!
//! What the server says on its own is in English. The owner may add translations next to it, in `own.json`: the same table, only with the
//! whole phrase for a key: `Not enough gold`, or with values `Door: %1`. A text of several lines is looked up line by line.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use serde_json::Value as Json;

use crate::proto::{Msg, Value};

const ENGLISH: &str = "en";
/// Key -> language -> text.
type Table = HashMap<String, HashMap<String, String>>;

static TABLE: OnceLock<Table> = OnceLock::new();
static OWN: OnceLock<Own> = OnceLock::new();

struct Own {
    words: Table,
    /// Those of the phrases that have values.
    forms: Vec<String>,
}

/// Without these files the server works too, but shows names made from the keys.
pub fn load(folder: &Path) -> Result<(), String> {
    let read = |name: &str| match std::fs::read_to_string(folder.join(name)) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| format!("{}: {error}", folder.join(name).display())),
        Err(_) => Ok(Table::new()),
    };
    let table = read("strings.json")?;
    if table.is_empty() {
        println!("no game texts in {}: run the patcher, it takes them from your copy of the game", folder.display());
    }
    let words = read("own.json")?;
    let forms = words.keys().filter(|phrase| phrase.contains("%1")).cloned().collect();
    let _ = (TABLE.set(table), OWN.set(Own { words, forms }));
    Ok(())
}

fn find(key: &str, language: &str) -> Option<Cow<'static, str>> {
    match TABLE.get().filter(|table| !table.is_empty()) {
        Some(table) => table.get(key).and_then(|row| row.get(language).or_else(|| row.get(ENGLISH))).map(|text| Cow::Borrowed(text.as_str())),
        None => (key.len() > 2 && key.bytes().all(|sign| matches!(sign, b'A'..=b'Z' | b'0'..=b'9' | b'_'))).then(|| Cow::Owned(from_key(key))),
    }
}

/// `UPGRADE_GOLD_MINE_SPEED_TITLE` -> `Upgrade gold mine speed`.
fn from_key(key: &str) -> String {
    let words: Vec<&str> = key.split('_').filter(|word| !matches!(*word, "" | "STRING" | "TITLE" | "NAME" | "DESC" | "TEXT")).collect();
    sentence(&if words.is_empty() { key.replace('_', " ") } else { words.join(" ") })
}

/// The game writes many titles in capitals: `MYSTIC REALM` -> `Mystic realm`.
fn sentence(text: &str) -> String {
    let small = text.to_lowercase();
    let first = small.chars().next().map_or(0, char::len_utf8);
    small[..first].to_uppercase() + &small[first..]
}

/// Puts the words in place of the keys. What is not a key stays: a player may write `@` in the chat.
fn fill<'a>(text: &'a str, language: &str, dress: impl Fn(&str) -> String) -> Cow<'a, str> {
    if !text.contains('@') {
        return text.into();
    }
    let (mut out, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(at) = rest.find('@') {
        let (before, tail) = (&rest[..at], &rest[at + 1..]);
        out += before;
        let key = &tail[..tail.find(|sign: char| !sign.is_ascii_alphanumeric() && sign != '_').unwrap_or(tail.len())];
        rest = &tail[key.len()..];
        let Some(words) = find(key, language) else {
            out.push('@');
            out += key;
            continue;
        };
        let values = rest.strip_prefix('(').and_then(|inner| inner.split_once(')'));
        out += &dress(&match values {
            Some((values, after)) => {
                rest = after;
                insert(&words, &values.split(';').collect::<Vec<_>>())
            }
            None => words.into_owned(),
        });
    }
    (out + rest).into()
}

/// `%1`, `%2`... -> values. A value may itself be `%2`: that is how a text swaps its places.
fn insert(words: &str, values: &[&str]) -> String {
    let mut parts = words.split('%');
    let mut out = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let value = part.bytes().next().filter(|sign| (b'1'..=b'9').contains(sign)).and_then(|sign| values.get(usize::from(sign - b'1')));
        match value {
            Some(value) => out += &[*value, &part[1..]].concat(),
            None => out += &["%", part].concat(),
        }
    }
    out
}

/// `Door: %1` and `Door: Crypt` -> `Crypt`. In the phrase the values go in order.
fn values<'a>(form: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let (start, mut form) = form.split_once("%1")?;
    let (mut text, mut found) = (text.strip_prefix(start)?, vec![]);
    for n in 2.. {
        let Some((piece, after)) = form.split_once(&format!("%{n}")) else { break };
        let (value, rest) = text.split_once(piece)?;
        found.push(value);
        (text, form) = (rest, after);
    }
    found.push(text.strip_suffix(form)?);
    Some(found)
}

/// What the server says on its own, in the words of its owner.
fn own(text: &str, language: &str) -> Option<String> {
    let own = OWN.get()?;
    let words = |phrase: &str| own.words.get(phrase)?.get(language);
    let line = |line: &str| words(line).cloned().or_else(|| own.forms.iter().find_map(|form| Some(insert(words(form)?, &values(form, line)?))));
    match words(text) {
        Some(words) => Some(words.clone()),
        None if text.contains('\n') => Some(text.split('\n').map(|one| line(one).unwrap_or_else(|| one.to_owned())).collect::<Vec<_>>().join("\n")),
        None => line(text),
    }
}

/// A message for the game, in the language of the phone.
pub fn translate(message: &mut Msg, language: &str) {
    message.0.values_mut().for_each(|value| change(value, language));
}

fn change(value: &mut Value, language: &str) {
    match value {
        Value::Text(text) => {
            if let Some(words) = own(text, language) {
                *text = words;
            }
            if let Cow::Owned(new) = fill(text, language, str::to_owned) {
                *text = new;
            }
        }
        Value::Msg(inner) => translate(inner, language),
        Value::List(items) => items.iter_mut().for_each(|item| change(item, language)),
        _ => {}
    }
}

fn calm(words: &str) -> String {
    if words.chars().any(char::is_lowercase) { words.trim().to_owned() } else { sentence(words.trim()) }
}

/// A line for the owner of the server.
pub fn english(text: &str) -> Cow<'_, str> {
    fill(text, ENGLISH, calm)
}

/// Data for the control panel.
pub fn json(data: &Json) -> String {
    let quoted = |words: &str| {
        let text = Json::from(calm(words)).to_string();
        text[1..text.len() - 1].to_owned()
    };
    fill(&data.to_string(), ENGLISH, quoted).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_become_words() {
        assert_eq!(english("mail@home, a @ b, @me"), "mail@home, a @ b, @me");
        assert_eq!(english("\"@SPELL_NAME_MAZE_BONUS\" for 2 h"), "\"Spell maze bonus\" for 2 h");
        assert_eq!(insert("%2% chance to get %1 more, 100%", &["%2", "%1"]), "%1% chance to get %2 more, 100%");
        assert_eq!(insert("Level %1", &["5"]), "Level 5");
        assert_eq!(values("%1: you have %2 of %3", "@BELLS: you have 5 of 100."), Some(vec!["@BELLS", "5", "100."]));
        assert_eq!(values("+%1 % to stolen gold", "+15 % to stolen gold"), Some(vec!["15"]));
        assert_eq!(values("+%1 % to stolen gold", "+15 % to gem defence"), None);
        assert_eq!(json(&serde_json::json!({"title": "@CATACOMBS_MAIN_TITLE"})), r#"{"title":"Catacombs main"}"#);
    }
}
