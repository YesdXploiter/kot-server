//! Your own keys, created once: `server.crt` and `server.key` for the connection of the game, `apk.crt` and `apk.key` for the signature of the copy.
//! They must stay private. With another `apk.key` Android won't install a new copy over the old one.

use std::fs;
use std::path::Path;

use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair, RSA_PKCS1_SHA256, RsaKeyPair};

use crate::Outcome;

const CERTIFICATE: &str = "CERTIFICATE";
const KEY: &str = "PRIVATE KEY";

// Kinds of signatures in an APK
const RSA_SHA256: u32 = 0x0103;
const ECDSA_SHA256: u32 = 0x0201;

pub struct Keys {
    /// Certificate of the server, PEM.
    pub server: String,
    pub apk: Signer,
}

pub fn open(folder: &Path) -> Outcome<Keys> {
    let whole = |name: &str| fs::read_to_string(folder.join(name)).map(|text| text.replace('\r', ""));
    for name in ["server", "apk"] {
        let [certificate, key] = [format!("{name}.crt"), format!("{name}.key")];
        if !folder.join(&certificate).exists() && !folder.join(&key).exists() {
            let signer = Signer::new("kot-private")?;
            let write = |name: &str, text: String| fs::write(folder.join(name), text);
            fs::create_dir_all(folder).and_then(|()| write(&certificate, pem(CERTIFICATE, &signer.certificate))).and_then(|()| write(&key, pem(KEY, &signer.private)))
                .map_err(|error| format!("{}: {error}", folder.display()))?;
            println!("new keys: {} and {key}, keep them private", folder.join(&certificate).display());
        }
    }
    let read = |name: &str| whole(name).map_err(|error| format!("{}: {error}", folder.join(name).display()));
    let der = |name: &str| read(name).and_then(|text| unpem(&text).ok_or_else(|| format!("{name} is not PEM")));
    Ok(Keys { server: read("server.crt")?, apk: Signer::of(der("apk.crt")?, der("apk.key")?)? })
}

enum Pair {
    Ecdsa(EcdsaKeyPair),
    Rsa(RsaKeyPair),
}

pub struct Signer {
    pub certificate: Vec<u8>,
    /// The public key as it stands in the certificate.
    pub public: Vec<u8>,
    private: Vec<u8>,
    pair: Pair,
}

impl Signer {
    /// A key pair with a certificate signed by itself.
    pub fn new(name: &str) -> Outcome<Signer> {
        let luck = SystemRandom::new();
        let private = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &luck).map_err(|_| "the key was not created")?.as_ref().to_vec();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &private, &luck).map_err(|error| error.to_string())?;
        let certificate = self_signed(name, &pair)?;
        Signer::of(certificate, private)
    }

    fn of(certificate: Vec<u8>, private: Vec<u8>) -> Outcome<Signer> {
        let ecdsa = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &private, &SystemRandom::new()).map(Pair::Ecdsa);
        let pair = ecdsa.or_else(|_| RsaKeyPair::from_pkcs8(&private).map(Pair::Rsa)).map_err(|error| format!("apk.key: {error}"))?;
        let public = public_key(&certificate).ok_or("apk.crt can't be read")?.to_vec();
        let own = match &pair {
            Pair::Ecdsa(pair) => pair.public_key().as_ref(),
            Pair::Rsa(pair) => pair.public_key().as_ref(),
        };
        if public.ends_with(own) { Ok(Signer { certificate, public, private, pair }) } else { Err("apk.crt and apk.key are not a pair".into()) }
    }

    pub fn kind(&self) -> u32 {
        if matches!(self.pair, Pair::Ecdsa(_)) { ECDSA_SHA256 } else { RSA_SHA256 }
    }

    pub fn sign(&self, data: &[u8]) -> Outcome<Vec<u8>> {
        let luck = SystemRandom::new();
        let done = match &self.pair {
            Pair::Ecdsa(pair) => pair.sign(&luck, data).map(|signature| signature.as_ref().to_vec()),
            Pair::Rsa(pair) => {
                let mut out = vec![0; pair.public().modulus_len()];
                pair.sign(&RSA_PKCS1_SHA256, &luck, data, &mut out).map(|()| out)
            }
        };
        done.map_err(|_| "signing failed".into())
    }
}

// --- certificate --------------------------------------------------------------------------------------------------------
const SEQUENCE: u8 = 0x30;
const SET: u8 = 0x31;
const INTEGER: u8 = 0x02;
const BITS: u8 = 0x03;
const TEXT: u8 = 0x0c;
const TIME: u8 = 0x18;
const VERSION: u8 = 0xa0;

// Object identifiers with their tags
const ECDSA_WITH_SHA256: &[u8] = &[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
const EC_KEY: &[u8] = &[0x06, 7, 0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1];
const P256: &[u8] = &[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
const COMMON_NAME: &[u8] = &[0x06, 3, 0x55, 4, 3];

/// An ASN.1 element: tag, length, contents.
fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let inside = parts.concat();
    let size = inside.len().to_be_bytes().into_iter().skip_while(|byte| *byte == 0).collect::<Vec<_>>();
    let long = if inside.len() < 128 { vec![] } else { vec![0x80 | size.len() as u8] };
    let size = if inside.is_empty() { vec![0] } else { size };
    [&[tag][..], &long, &size, &inside].concat()
}

fn self_signed(name: &str, pair: &EcdsaKeyPair) -> Outcome<Vec<u8>> {
    let whose = der(SEQUENCE, &[&der(SET, &[&der(SEQUENCE, &[COMMON_NAME, &der(TEXT, &[name.as_bytes()])])])]);
    let how = der(SEQUENCE, &[ECDSA_WITH_SHA256]);
    let key = der(SEQUENCE, &[&der(SEQUENCE, &[EC_KEY, P256]), &der(BITS, &[&[0], pair.public_key().as_ref()])]);
    let term = der(SEQUENCE, &[&der(TIME, &[b"20200101000000Z"]), &der(TIME, &[b"21200101000000Z"])]);
    let mut number = [0; 8];
    ring::rand::SecureRandom::fill(&SystemRandom::new(), &mut number).map_err(|_| "no random numbers")?;
    number[0] = number[0] & 0x3f | 0x40; // positive and always of the same length
    let body = der(SEQUENCE, &[&der(VERSION, &[&der(INTEGER, &[&[2]])]), &der(INTEGER, &[&number]), &how, &whose, &term, &whose, &key]);
    let signature = pair.sign(&SystemRandom::new(), &body).map_err(|_| "signing failed")?;
    Ok(der(SEQUENCE, &[&body, &how, &der(BITS, &[&[0], signature.as_ref()])]))
}

/// The first element: its contents, the whole of it and what follows.
fn element(data: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let (head, size) = match *data.get(1)? {
        size @ 0..128 => (2, usize::from(size)),
        long => {
            let count = usize::from(long & 0x7f);
            (2 + count, data.get(2..2 + count)?.iter().fold(0, |size, byte| size << 8 | usize::from(*byte)))
        }
    };
    let whole = data.get(..head + size)?;
    Some((&whole[head..], whole, &data[whole.len()..]))
}

fn public_key(certificate: &[u8]) -> Option<&[u8]> {
    let (body, ..) = element(element(certificate)?.0)?;
    let mut rest = body;
    let skipped = if body.first() == Some(&VERSION) { 6 } else { 5 }; // version, number, algorithm, issuer, term, owner
    for _ in 0..skipped {
        rest = element(rest)?.2;
    }
    Some(element(rest)?.1)
}

// --- PEM ----------------------------------------------------------------------------------------------------------------
const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const LINE: usize = 48; // bytes in a line of 64 letters

fn pem(what: &str, data: &[u8]) -> String {
    let four = |three: &[u8]| {
        let bits = (0..3).fold(0, |bits, n| bits << 8 | u32::from(three.get(n).copied().unwrap_or(0)));
        (0..4).map(|n| if n > three.len() { '=' } else { SIGNS[(bits >> (18 - 6 * n) & 63) as usize] as char }).collect::<String>()
    };
    let lines: String = data.chunks(LINE).map(|line| line.chunks(3).map(four).collect::<String>() + "\n").collect();
    format!("-----BEGIN {what}-----\n{lines}-----END {what}-----\n")
}

fn unpem(text: &str) -> Option<Vec<u8>> {
    let inside = text.split("-----").nth(2)?;
    let (mut out, mut bits, mut count) = (Vec::new(), 0_u32, 0);
    for letter in inside.bytes().filter(|letter| !letter.is_ascii_whitespace() && *letter != b'=') {
        bits = bits << 6 | SIGNS.iter().position(|sign| *sign == letter)? as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((bits >> count) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};

    #[test]
    fn a_new_certificate_holds_its_key() {
        let signer = Signer::new("test").unwrap();
        let key = signer.public[signer.public.len() - 65..].to_vec();
        let signature = signer.sign(b"data").unwrap();
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &key).verify(b"data", &signature).unwrap();
        let (body, _, rest) = element(element(&signer.certificate).unwrap().0).map(|(_, whole, rest)| (whole, (), rest)).unwrap();
        let own = element(element(rest).unwrap().2).unwrap().0;
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &key).verify(body, &own[1..]).unwrap();
        assert!(Signer::of(signer.certificate, Signer::new("other").unwrap().private).is_err());
    }

    #[test]
    fn pem_there_and_back() {
        for size in [1, 2, 3, 48, 100] {
            let data: Vec<u8> = (0..size).collect();
            assert_eq!(unpem(&pem(KEY, &data)).unwrap(), data);
        }
    }

    #[test]
    fn lengths_of_elements() {
        for size in [0, 5, 127, 128, 255, 256, 70000] {
            let made = der(TEXT, &[&vec![7; size]]);
            assert_eq!(element(&made).map(|(inside, whole, rest)| (inside.len(), whole.len(), rest.len())), Some((size, made.len(), 0)));
        }
    }
}
