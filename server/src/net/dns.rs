//! A small name server for the phones at home. The game's address leads to this computer, every other question goes to the real
//! name server. It is an alternative to a record in the router.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

/// Where the game looks for its server.
const GAME: &str = "balancer.kingofthieves.com";
const PATIENCE: Duration = Duration::from_secs(4);
const AT_ONCE: usize = 64; // questions passed on
const PACKET_MOST: usize = 4096;
const SECONDS: u32 = 60; // how long the phone may remember the answer

const HEAD: usize = 12;
const ADDRESS: u16 = 1; // record kind A

/// Takes the port only at the address in the home network. The system often has a name server of its own at the others: Windows for
/// sharing the internet, Linux for its programs.
pub fn open(real: SocketAddr) -> io::Result<UdpSocket> {
    UdpSocket::bind((address_for(real)?, real.port()))
}

pub fn serve(socket: UdpSocket, real: SocketAddr) {
    let (socket, open, mut packet) = (Arc::new(socket), Arc::new(AtomicUsize::new(0)), [0; PACKET_MOST]);
    loop {
        // Windows reports an error here when a phone has already left
        let Ok((size, phone)) = socket.recv_from(&mut packet) else { continue };
        if !is_home(phone.ip()) {
            continue;
        }
        let ask = &packet[..size];
        if let Some((GAME, kind, end)) = question(ask).as_ref().map(|(name, kind, end)| (name.as_str(), *kind, *end)) {
            if let Ok(IpAddr::V4(here)) = address_for(phone) {
                let _ = socket.send_to(&reply(&ask[..end], (kind == ADDRESS).then_some(here)), phone);
            }
        } else if open.load(Ordering::Relaxed) < AT_ONCE {
            open.fetch_add(1, Ordering::Relaxed);
            let (socket, open, ask) = (socket.clone(), open.clone(), ask.to_vec());
            thread::spawn(move || {
                if let Ok(answer) = pass_on(&ask, real) {
                    let _ = socket.send_to(&answer, phone);
                }
                open.fetch_sub(1, Ordering::Relaxed);
            });
        }
    }
}

/// Strangers from the internet get no answers.
fn is_home(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local())
}

/// The address of this computer in the network of the phone or the router.
fn address_for(phone: SocketAddr) -> io::Result<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(phone)?;
    Ok(socket.local_addr()?.ip())
}

/// The only question of the packet: name, record kind and where the question ends.
fn question(packet: &[u8]) -> Option<(String, u16, usize)> {
    let (mut name, mut at) = (Vec::new(), HEAD);
    if packet.get(2)? & 0x80 != 0 || packet.get(4..6)? != [0, 1] {
        return None;
    }
    loop {
        let size = usize::from(*packet.get(at)?);
        at += 1;
        match size {
            0 => break,
            1..64 => name.push(String::from_utf8_lossy(packet.get(at..at + size)?).to_lowercase()),
            _ => return None,
        }
        at += size;
    }
    let kind = packet.get(at..at + 2)?;
    packet.get(at + 2..at + 4)?;
    Some((name.join("."), u16::from_be_bytes([kind[0], kind[1]]), at + 4))
}

/// The answer to a question about the game. Without an address it means "there are no such records", for example for IPv6.
fn reply(ask: &[u8], here: Option<Ipv4Addr>) -> Vec<u8> {
    let mut out = ask.to_vec();
    out[2] = 0x84 | ask[2] & 1; // an answer from the owner of the name
    out[3] = 0x80;
    out[6..HEAD].copy_from_slice(&[0, u8::from(here.is_some()), 0, 0, 0, 0]);
    if let Some(here) = here {
        out.extend([0xC0, HEAD as u8, 0, ADDRESS as u8, 0, 1]); // the name is the one from the question
        out.extend(SECONDS.to_be_bytes());
        out.extend([0, 4]);
        out.extend(here.octets());
    }
    out
}

fn pass_on(ask: &[u8], real: SocketAddr) -> io::Result<Vec<u8>> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(real)?;
    socket.set_read_timeout(Some(PATIENCE))?;
    socket.send(ask)?;
    let mut answer = vec![0; PACKET_MOST];
    let size = socket.recv(&mut answer)?;
    answer.truncate(size);
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(name: &str, kind: u8) -> Vec<u8> {
        let mut packet = vec![7, 7, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for word in name.split('.') {
            packet.push(word.len() as u8);
            packet.extend(word.bytes());
        }
        packet.extend([0, 0, kind, 0, 1]);
        packet
    }

    #[test]
    fn leads_the_game_here_and_passes_on_the_rest() {
        let bind = || UdpSocket::bind("127.0.0.1:0").unwrap();
        let (ours, real, phone) = (bind(), bind(), bind());
        let (address, upstream) = (ours.local_addr().unwrap(), real.local_addr().unwrap());
        thread::spawn(move || serve(ours, upstream));
        thread::spawn(move || {
            let mut packet = [0; 512];
            let (_, from) = real.recv_from(&mut packet).unwrap();
            real.send_to(b"from the real one", from).unwrap();
        });
        phone.set_read_timeout(Some(PATIENCE)).unwrap();
        let get = |name: &str, kind| {
            phone.send_to(&ask(name, kind), address).unwrap();
            let mut answer = vec![0; 512];
            let size = phone.recv(&mut answer).unwrap();
            answer.truncate(size);
            answer
        };
        let found = get("Balancer.KingOfThieves.com", 1);
        assert_eq!((&found[..4], &found[4..8], &found[found.len() - 4..]), (&[7, 7, 0x85, 0x80][..], &[0, 1, 0, 1][..], &[127, 0, 0, 1][..]));
        assert_eq!(get(GAME, 28)[4..8], [0, 1, 0, 0]);
        assert_eq!(get("example.com", 1), b"from the real one");
        assert_eq!(question(&ask(GAME, 1)[..20]), None);
    }
}
