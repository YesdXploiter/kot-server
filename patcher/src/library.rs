//! What changes in the game's library: the address of the server, the certificate it trusts and, if asked, the fixes of its code.

use ring::digest::{SHA256, digest};

use crate::Outcome;

pub const NAME: &str = "/libthieves.so";

const ADDRESS: &[u8] = b"https://balancer.kingofthieves.com/appserver\0";
const CERTIFICATE: &str = "-----BEGIN CERTIFICATE-----";

/// The fixes fit only this library, 2.85 for arm64-v8a. It is `fixes/client.s` after `fixes/assemble.py`: an address and bytes in every line.
const FIXES: &str = include_str!("../fixes/client.txt");
const FIXED: &str = "403ebfd9c4ecf4cf5862739b2f4316ca0687c468767605550a85eaf75f4865d6";

pub struct Change {
    pub address: String,
    /// PEM.
    pub certificate: String,
    pub fixes: bool,
}

pub fn change(mut library: Vec<u8>, change: &Change) -> Outcome<Vec<u8>> {
    if change.fixes {
        if hex(digest(&SHA256, &library).as_ref()) != FIXED {
            return Err("the fixes are made for 2.85 on arm64-v8a, and this library is different. Try --stock".into());
        }
        for (at, code) in fixes() {
            library[at..at + code.len()].copy_from_slice(&code);
        }
    }
    put(&mut library, ADDRESS, change.address.as_bytes(), "address")?;
    let old = certificate(&library).ok_or("there is no certificate in the library")?;
    put(&mut library, &old, &wide(&change.certificate), "certificate")?;
    Ok(library)
}

/// Nobody has changed this library yet.
pub fn is_original(library: &[u8]) -> bool {
    find(library, ADDRESS).next().is_some()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn fixes() -> impl Iterator<Item = (usize, Vec<u8>)> {
    let byte = |text: &str, n: usize| u8::from_str_radix(&text[n..n + 2], 16).expect("made by assemble.py");
    FIXES.lines().filter_map(|line| line.split_once(' ')).map(move |(at, code)| {
        (usize::from_str_radix(at, 16).expect("made by assemble.py"), (0..code.len()).step_by(2).map(|n| byte(code, n)).collect())
    })
}

/// The game keeps the certificate as text with four bytes per letter.
fn wide(text: &str) -> Vec<u8> {
    text.chars().flat_map(|letter| u32::from(letter).to_le_bytes()).collect()
}

fn certificate(library: &[u8]) -> Option<Vec<u8>> {
    let start = find(library, &wide(CERTIFICATE)).next()?;
    let size = library[start..].chunks_exact(4).position(|letter| letter == [0; 4])?;
    Some(library[start..start + 4 * (size + 1)].to_vec())
}

fn find<'a>(library: &'a [u8], what: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let first = what[0];
    (0..library.len().saturating_sub(what.len() - 1)).filter(move |at| library[*at] == first && library[*at..].starts_with(what))
}

/// Writes the new data over the old and fills the rest with zeros.
fn put(library: &mut [u8], old: &[u8], new: &[u8], what: &str) -> Outcome<()> {
    if new.len() >= old.len() {
        return Err(format!("the {what} is too long: {} bytes, and there is room for {}", new.len(), old.len() - 1));
    }
    let places: Vec<usize> = find(library, old).take(2).collect();
    let [at] = places[..] else { return Err(format!("the {what} was not found in the library")) };
    library[at..at + old.len()].fill(0);
    library[at..at + new.len()].copy_from_slice(new);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_data_changes() {
        let mut library = b"code".to_vec();
        library.extend(ADDRESS);
        library.extend([0; 3]);
        library.extend(wide(&format!("{CERTIFICATE}\nsomething long enough\n")));
        library.extend([0; 4]);
        library.extend(b"code");
        let new = Change { address: "http://10.0.0.1:8377/stock".into(), certificate: "new".into(), fixes: false };
        let made = change(library.clone(), &new).unwrap();
        assert_eq!((made.len(), &made[..4], &made[made.len() - 4..]), (library.len(), &b"code"[..], &b"code"[..]));
        assert_eq!(find(&made, b"http://10.0.0.1:8377/stock\0").count(), 1);
        assert_eq!(find(&made, &wide("new")).count(), 1);
        assert!(is_original(&library) && !is_original(&made) && certificate(&made).is_none());
        assert!(change(library.clone(), &Change { address: "http://".repeat(9), certificate: "new".into(), fixes: false }).is_err());
        assert!(change(library, &Change { fixes: true, ..new }).is_err());
    }

    #[test]
    fn the_fixes_can_be_read() {
        assert!(fixes().count() > 10);
        assert!(fixes().all(|(_, code)| !code.is_empty() && code.len() % 4 == 0));
    }
}
