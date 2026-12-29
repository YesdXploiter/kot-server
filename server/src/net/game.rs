//! Game server: phone connections.

use std::fs;
use std::io;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

use super::each;
use crate::clock::now;
use crate::game::{Visitor, answer};
use crate::proto::{encode, read_packet, write_packet};
use crate::server::Server;
use crate::texts;
use crate::world::Link;

/// The game makes itself known every second, and is silent when minimized; if it is silent longer than this, it is closed.
const SILENCE: Duration = Duration::from_secs(90);
const AT_ONCE: usize = 200; // connections

pub fn certificate(folder: &Path) -> Result<Arc<ServerConfig>, String> {
    let read = |name: &str| fs::read(folder.join(name)).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => format!("there is no {name} in {}: the patcher makes the keys together with your copy of the game, run it first", folder.display()),
        _ => format!("{}: {error}", folder.join(name).display()),
    });
    let chain: Vec<_> = CertificateDer::pem_slice_iter(&read("server.crt")?).collect::<Result<_, _>>().map_err(|error| error.to_string())?;
    let key = PrivateKeyDer::from_pem_slice(&read("server.key")?).map_err(|error| error.to_string())?;
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider).with_protocol_versions(&[&rustls::version::TLS12])
        .and_then(|builder| builder.with_no_client_auth().with_single_cert(chain, key)).map_err(|error| error.to_string())?;
    Ok(Arc::new(config))
}

/// `stock` - for clients with the game's own code, without our fixes.
pub fn serve(listener: TcpListener, tls: Arc<ServerConfig>, server: Arc<Server>, stock: bool) {
    static NUMBER: AtomicU64 = AtomicU64::new(1);
    each(listener, AT_ONCE, move |stream| {
        let (number, mut user) = (NUMBER.fetch_add(1, Ordering::Relaxed), None);
        let visitor = Visitor { stock, ..Visitor::default() };
        // After a panic in one request the thief also leaves the game
        let result = catch_unwind(AssertUnwindSafe(|| talk(&stream, tls.clone(), &server, visitor, number, &mut user)));
        if let Ok(Err(error)) = &result {
            if !matches!(error.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted) {
                println!("connection closed: {error}");
            }
        }
        let _ = stream.shutdown(Shutdown::Both);
        if let Some(user) = user {
            gone(&server, &user, number);
        }
    });
}

fn talk(stream: &TcpStream, tls: Arc<ServerConfig>, server: &Server, mut visitor: Visitor, number: u64, inside: &mut Option<String>) -> io::Result<()> {
    stream.set_read_timeout(Some(SILENCE))?;
    stream.set_write_timeout(Some(SILENCE))?;
    stream.set_nodelay(true)?;
    let mut secure = StreamOwned::new(ServerConnection::new(tls).map_err(io::Error::other)?, stream.try_clone()?);
    while let Some(packet) = read_packet(&mut secure)? {
        let bad = |text: String| io::Error::new(io::ErrorKind::InvalidData, text);
        let mut done = {
            let mut world = server.world();
            let done = answer(&mut world, &packet, &mut visitor).map_err(bad)?;
            if !done.inside && let Some(before) = inside.take() {
                drop_link(&mut world, &before, number);
            }
            if done.inside && inside.as_ref() != Some(&done.user) {
                if let Some(before) = inside.replace(done.user.clone()) {
                    drop_link(&mut world, &before, number);
                }
                let links = world.links.entry(done.user.clone()).or_default();
                links.push(Link { number, stream: stream.try_clone().ok() });
                if links.len() == 1 {
                    let name = world.accounts.get(&done.user).map_or(String::new(), |one| one.name.clone());
                    world.tell(Some(&done.user), format!("{name} is in the game"));
                }
            }
            server.store.save_deed(&mut world)?;
            done
        };
        server.journal.write(&done);
        texts::translate(&mut done.response, &visitor.language);
        write_packet(&mut secure, &encode("Response", &done.response).map_err(bad)?)?;
    }
    Ok(())
}

/// The last connection closed, so the player has left and thieves can come to them again.
fn drop_link(world: &mut crate::world::World, user: &str, number: u64) {
    let Some(links) = world.links.get_mut(user) else { return };
    links.retain(|link| link.number != number);
    if links.is_empty() {
        world.links.remove(user);
        if let Some(one) = world.edit(user) {
            one.seen = now();
            let name = one.name.clone();
            world.tell(Some(user), format!("{name} left the game"));
        }
    }
}

fn gone(server: &Server, user: &str, number: u64) {
    let mut world = server.world();
    drop_link(&mut world, user, number);
    let _ = server.store.save_deed(&mut world);
}
