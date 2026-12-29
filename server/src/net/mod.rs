//! Network: the balancer (HTTP) tells the game where to connect, and the game server (TLS 1.2) answers requests.

pub mod balancer;
pub mod dns;
pub mod game;
pub mod http;
pub mod live;

use std::fmt;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use rustls::ServerConfig;

use crate::control;
use crate::server::Server;

// Ports nobody can choose: the game and the phones know only these
const HTTP: u16 = 80;
const DNS: u16 = 53;

pub struct Ports {
    /// Let in phones from the home network, not only over the cable.
    pub lan: bool,
    /// Also answer where the game's own address leads: on port 80.
    pub routed: bool,
    /// The real name server: ours passes on to it everything but the game's address.
    pub dns: Option<IpAddr>,
    pub http: u16,
    pub game: u16,
    /// The same as `game`, but for clients with the game's own code.
    pub stock: u16,
    pub panel: u16,
}

impl Ports {
    fn address(&self) -> &'static str {
        if self.lan { "0.0.0.0" } else { "127.0.0.1" }
    }
    /// Takes all the ports at once, so that a taken one is known before the world comes to life.
    pub fn open(self) -> Result<Doors, String> {
        let taken = |port: u16| move |error| format!("port {port} is taken or closed: {error}");
        let tcp = |address: &str, port: u16| TcpListener::bind((address, port)).map_err(taken(port));
        let mut balancers = vec![tcp(self.address(), self.http)?];
        if self.routed && self.http != HTTP {
            balancers.push(tcp(self.address(), HTTP)?);
        }
        let real = self.dns.map(|real| SocketAddr::from((real, DNS)));
        Ok(Doors {
            balancers, game: tcp(self.address(), self.game)?, stock: tcp(self.address(), self.stock)?, panel: tcp("127.0.0.1", self.panel)?,
            names: real.map(|real| dns::open(real).map(|socket| (socket, real)).map_err(taken(DNS))).transpose()?, ports: self,
        })
    }
}

impl fmt::Display for Ports {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let more = if self.dns.is_some() { ", port 80 and a name server" } else if self.routed { ", port 80" } else { "" };
        write!(out, "game {}:{}, {}, {}{more}; panel http://127.0.0.1:{}/", self.address(), self.http, self.game, self.stock, self.panel)
    }
}

pub struct Doors {
    pub ports: Ports,
    balancers: Vec<TcpListener>,
    game: TcpListener,
    stock: TcpListener,
    panel: TcpListener,
    names: Option<(UdpSocket, SocketAddr)>,
}

impl Doors {
    /// Lets everyone in, each door in its own thread.
    pub fn serve(self, tls: Arc<ServerConfig>, server: &Arc<Server>) {
        let Ports { game, stock, panel, .. } = self.ports;
        for listener in self.balancers {
            let server = server.clone();
            thread::spawn(move || balancer::serve(listener, game, stock, server));
        }
        for (listener, stock) in [(self.game, false), (self.stock, true)] {
            let (tls, server) = (tls.clone(), server.clone());
            thread::spawn(move || game::serve(listener, tls, server, stock));
        }
        if let Some((socket, real)) = self.names {
            thread::spawn(move || dns::serve(socket, real));
        }
        let server = server.clone();
        thread::spawn(move || control::panel::serve(self.panel, panel, server));
    }
}

/// Each connection gets its own thread, but no more than this many at once. A panic closes only its own connection.
fn each(listener: TcpListener, most: usize, talk: impl Fn(TcpStream) + Send + Sync + 'static) {
    let (talk, open) = (Arc::new(talk), Arc::new(AtomicUsize::new(0)));
    for stream in listener.incoming().flatten() {
        if open.load(Ordering::Relaxed) >= most {
            continue;
        }
        open.fetch_add(1, Ordering::Relaxed);
        let (talk, open) = (talk.clone(), open.clone());
        thread::spawn(move || {
            let _ = catch_unwind(AssertUnwindSafe(|| talk(stream)));
            open.fetch_sub(1, Ordering::Relaxed);
        });
    }
}
