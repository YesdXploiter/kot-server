//! Panel in the browser: the page from the `panel` folder, data for it and commands. Opens only from this computer.

use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::commands::{Answer, Args, run};
use super::draft::{self, Outcome};
use super::{console, state};
use crate::net::http::{self, Reply, Request};
use crate::net::live::Socket;
use crate::server::Server;
use crate::texts;

const LOOK_EVERY: Duration = Duration::from_millis(50); // whether anything has changed
const TELL_EVERY: Duration = Duration::from_secs(1); // countdowns go on even if nothing has happened

fn reply(code: u16, body: Value) -> Reply {
    Reply::Page { code, kind: "application/json", body: texts::json(&body).into_bytes() }
}

fn answered(answer: Answer) -> Reply {
    match answer {
        Ok(text) => reply(200, json!({"text": text})),
        Err(text) => reply(400, json!({"error": text})),
    }
}

/// Other sites in the same browser must neither read the page nor give commands.
fn ours(request: &Request, port: u16) -> bool {
    let ours = |host: &str| host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}");
    request.header("Host").is_some_and(ours)
        && request.header("Origin").is_none_or(|origin| origin.strip_prefix("http://").is_some_and(ours))
}

fn command(server: &Server, request: &Request) -> Reply {
    if request.header("X-Control") != Some("1") {
        return reply(403, json!({"error": "This command is not from the panel"}));
    }
    let Ok(Value::Object(args)) = serde_json::from_slice(&request.body) else { return reply(400, json!({"error": "The command could not be read"})) };
    if request.path == "/console" {
        return answered(console::execute(server, args.get("line").and_then(Value::as_str).unwrap_or("")));
    }
    if request.path == "/change" {
        return match draft::save(server, &Args(args)) {
            Outcome::Saved(text) => reply(200, json!({"text": text})),
            Outcome::Wrong(text) => reply(400, json!({"error": text})),
            Outcome::Busy(text) => reply(409, json!({"busy": text})),
            Outcome::Conflict(parts) => reply(409, json!({"conflict": parts, "left": draft::HOLD as i64})),
        };
    }
    answered(run(server, &request.path[1..], &Args(args)))
}

/// A page file. The owner may keep other pictures for it in `data/game/img`. There is no way out of its folder: a dot at the start of a name is forbidden.
fn page(folders: [&Path; 2], path: &str) -> Reply {
    let kind = match path.rsplit('.').next() {
        Some("html") => "text/html",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("webp") => "image/webp",
        _ => return reply(404, json!({"error": "There is no such page"})),
    };
    let plain = |name: &str| !name.starts_with('.') && name.bytes().all(|letter| letter.is_ascii_alphanumeric() || b"-_.".contains(&letter));
    let file = Some(&path[1..]).filter(|path| path.split('/').all(plain));
    match file.and_then(|file| folders.iter().find_map(|folder| std::fs::read(folder.join(file)).ok())) {
        Some(body) => Reply::Page { code: 200, kind, body },
        None => reply(404, json!({"error": format!("There is no file panel{path}")})),
    }
}

/// While the page is open, sends everything that has changed right away. The page asks `{ask, account, rules}`: the question number,
/// whose card to show and whether the rules are needed. A question is always answered, with the same number.
fn tell(server: &Server, socket: &Socket) {
    let (mut who, mut told, mut seen, mut at) = (String::new(), String::new(), 0, Instant::now());
    while let Ok(heard) = socket.hear(LOOK_EVERY) {
        if server.stopping() {
            return;
        }
        let ask: Option<Value> = heard.and_then(|text| serde_json::from_str(&text).ok());
        if ask.is_none() && server.touched() == seen && at.elapsed() < TELL_EVERY {
            continue;
        }
        if let Some(ask) = &ask {
            who = ask["account"].as_str().unwrap_or("").to_owned();
        }
        (seen, at) = (server.touched(), Instant::now());
        let mut news = {
            let world = server.look();
            json!({"who": who, "state": state::summary(server, &world), "account": world.accounts.get(&who).map(|one| state::account(&world, one))})
        };
        let text = news.to_string();
        if let Some(ask) = ask {
            news["ask"] = ask["ask"].clone();
            if ask["rules"] == true {
                news["rules"] = state::rulebook();
            }
        } else if text == told {
            continue;
        }
        if socket.say(&texts::json(&news)).is_err() {
            return;
        }
        told = text;
    }
}

pub fn serve(listener: TcpListener, port: u16, server: Arc<Server>) {
    let pictures = server.own.join("game");
    http::serve(listener, move |request| {
        if !ours(request, port) {
            return reply(403, json!({"error": "The panel opens only on this computer"}));
        }
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/") => page([&pictures, &server.panel], "/index.html"),
            ("GET", "/live") => {
                let server = server.clone();
                Reply::Live(Box::new(move |socket| tell(&server, &socket)))
            }
            ("GET", "/state") => reply(200, state::summary(&server, &server.look())),
            ("GET", "/rules") => reply(200, state::rulebook()),
            ("GET", "/account") => {
                let world = server.look();
                let one = request.query.strip_prefix("id=").and_then(|id| world.accounts.get(id));
                one.map_or_else(|| reply(404, json!({"error": "There is no such account"})), |one| reply(200, state::account(&world, one)))
            }
            ("GET", path) if path.starts_with("/news/") => http::picture(server.store.picture(&server.look(), path)),
            ("GET", path) => page([&pictures, &server.panel], path),
            ("POST", _) => command(&server, request),
            _ => reply(404, json!({"error": "There is no such page"})),
        }
    });
}
