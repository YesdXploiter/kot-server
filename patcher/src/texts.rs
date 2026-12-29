//! The game's texts for the server: `<string name="KEY"><en>...</en><ru>...</ru></string>` become `{"KEY": {"en": ..., "ru": ...}}`.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use crate::Outcome;

pub const NAME: &str = "assets/strings.xml";

pub fn save(xml: &[u8], path: &Path) -> Outcome<()> {
    let table = parse(&String::from_utf8_lossy(xml));
    if table.is_empty() {
        return Err(format!("{NAME} looks different in this game"));
    }
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder).and_then(|()| fs::write(path, Value::from(table).to_string())).map_err(|error| format!("{}: {error}", path.display()))
}

fn parse(xml: &str) -> Map<String, Value> {
    let mut table = Map::new();
    for part in xml.split("<string name=\"").skip(1) {
        let Some((key, rest)) = part.split_once("\">") else { continue };
        let (mut row, mut rest) = (Map::new(), rest.split("</string>").next().unwrap_or(""));
        while let Some((language, after)) = rest.split_once('<').and_then(|(_, tail)| tail.split_once('>')) {
            let Some((text, tail)) = after.split_once(&format!("</{language}>")) else { break };
            row.insert(language.into(), plain(text).into());
            rest = tail;
        }
        table.insert(key.into(), row.into());
    }
    table
}

fn plain(text: &str) -> String {
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")].iter().fold(text.trim().to_owned(), |text, (code, sign)| text.replace(code, sign))
}

#[test]
fn every_language_is_read() {
    let table = parse("<strings>\n <string name=\"GO\">\n  <en>Go &amp; run </en>\n  <br>Vai &lt;br&gt;</br>\n </string>\n <string name=\"NO\">\n </string>\n</strings>");
    assert_eq!(Value::from(table).to_string(), r#"{"GO":{"br":"Vai <br>","en":"Go & run"},"NO":{}}"#);
}
