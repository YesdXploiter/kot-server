//! Server control. The commands are the same for the console and the panel.

pub mod commands;
pub mod console;
pub mod draft;
mod fields;
mod gifts;
pub mod panel;
pub mod state;

/// Numbers for people: `12,500`.
pub fn grouped(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let groups: Vec<&str> = digits.as_bytes().rchunks(3).rev().map(|group| std::str::from_utf8(group).unwrap_or("")).collect();
    format!("{}{}", if value < 0 { "-" } else { "" }, groups.join(","))
}
