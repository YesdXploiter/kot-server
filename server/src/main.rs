//! Private server for King of Thieves 2.85.
//!
//!     kot [--lan] [--routed] [--dns 192.168.1.1] [--data folder] [--certs folder] [--still]
//!         [--http-port 8377] [--game-port 8378] [--panel-port 8379] [--stock-port 8380]
//!
//! `--routed` is for copies of the game that keep its own address: the balancer also answers on port 80. `--dns` starts a name server that
//! leads this address here and passes everything else on to the given one.

#![recursion_limit = "256"] // the account card for the panel is one big json!

mod account;
mod bots;
mod clock;
mod control;
mod designer;
mod fair;
mod game;
mod guild;
mod journal;
mod luck;
mod net;
mod proto;
mod rules;
mod server;
mod store;
mod texts;
#[cfg(test)]
mod tests;
mod world;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use journal::Journal;
use net::Ports;
use server::Server;
use store::Store;

struct Options {
    data: PathBuf,
    certs: PathBuf,
    ports: Ports,
    /// Bots exist, but time stands still for them (for checks).
    still: bool,
}

/// Project folder: the nearest one to the program that has `content`.
fn home() -> PathBuf {
    let near = |start: PathBuf| start.ancestors().find(|folder| folder.join("content/protocol.json").exists()).map(Path::to_path_buf);
    std::env::current_dir().ok().and_then(near).or_else(|| std::env::current_exe().ok().and_then(near)).unwrap_or_default()
}

fn options(home: &Path) -> Result<Options, String> {
    let ports = Ports { lan: false, routed: false, dns: None, http: 8377, game: 8378, stock: 8380, panel: 8379 };
    let mut options = Options { data: home.join("data"), certs: home.join("certs"), ports, still: false };
    let ports = &mut options.ports;
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word}: the value is missing"));
        let port = |text: String| text.parse().map_err(|_| format!("{word}: \"{text}\" is not a port"));
        match word.as_str() {
            "--lan" => ports.lan = true,
            "--routed" => (ports.lan, ports.routed) = (true, true),
            "--dns" => {
                let text = value()?;
                ports.dns = Some(text.parse().map_err(|_| format!("{word}: \"{text}\" is not an address"))?);
                (ports.lan, ports.routed) = (true, true);
            }
            "--still" => options.still = true,
            "--data" => options.data = value()?.into(),
            "--certs" => options.certs = value()?.into(),
            "--http-port" => ports.http = port(value()?)?,
            "--game-port" => ports.game = port(value()?)?,
            "--panel-port" => ports.panel = port(value()?)?,
            "--stock-port" => ports.stock = port(value()?)?,
            _ => return Err(format!("unknown option {word}")),
        }
    }
    Ok(options)
}

fn start() -> Result<(), String> {
    let home = home();
    let options = options(&home)?;
    let text = |path: PathBuf| std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()));
    proto::load(&text(home.join("content/protocol.json"))?)?;
    rules::load(&home.join("content"), &options.data.join("content"))?;
    texts::load(&options.data.join("game"))?;
    let tls = net::game::certificate(&options.certs)?;

    let store = Store::open(&options.data).map_err(|error| error.to_string())?;
    let mut world = store.load()?;
    (world.still, world.door) = (options.still, options.ports.http);
    bots::create::renew_homes(&mut world);
    bots::plan_all(&mut world);
    let server = Server::new(world, store, Journal::open(&options.data.join("logs")), &home, &options.data);

    let doors = options.ports.open()?;
    if !options.still {
        let begin = clock::real();
        server.catch_up(); // what happened while the server was not running
        println!("bots: {}, caught up in {:.1} s", server.world().bots().count(), clock::real() - begin);
        let server = server.clone();
        thread::spawn(move || server.live());
    }
    println!("{}, commands: help", doors.ports);
    doors.serve(tls, &server);
    control::console::save_on_close(&server);
    thread::spawn({ let server = server.clone(); move || control::console::listen(&server) });
    while !server.stopping() {
        thread::sleep(Duration::from_millis(200));
    }
    server.save().map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    }
}
