//! An APK in memory: reading files from it, replacing an uncompressed one in place and signing the whole.
//!
//! The signature is APK Signature Scheme v2. Android has known it since 7.0, and the game needs 7.0 anyway.
//! https://source.android.com/docs/security/features/apksigning/v2

use std::fs;
use std::path::Path;

use ring::digest::{Context, SHA256};

use crate::Outcome;
use crate::keys::Signer;

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END_SIZE: usize = 22;
const MAGIC: &[u8] = b"APK Sig Block 42";
const SCHEME_V2: u32 = 0x7109_871a;
const CHUNK: usize = 1 << 20;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

pub struct Apk {
    data: Vec<u8>,
    entries: Vec<Entry>,
}

struct Entry {
    name: String,
    /// Its record in the list of files.
    record: usize,
    /// Its header before the contents.
    header: usize,
    packing: u16,
    packed: usize,
    size: usize,
}

fn u16_at(data: &[u8], at: usize) -> usize {
    data.get(at..at + 2).map_or(0, |bytes| usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4).map_or(0, |bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

impl Apk {
    pub fn open(path: &Path) -> Outcome<Apk> {
        let data = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Apk::parse(data).ok_or_else(|| format!("{} is not an APK", path.display()))
    }

    fn parse(data: Vec<u8>) -> Option<Apk> {
        let end = end(&data)?;
        let (mut at, mut entries) = (u32_at(&data, end + 16) as usize, Vec::new());
        for _ in 0..u16_at(&data, end + 10) {
            if u32_at(&data, at) != CENTRAL {
                return None;
            }
            let [name, extra, comment] = [28, 30, 32].map(|field| u16_at(&data, at + field));
            entries.push(Entry {
                name: String::from_utf8_lossy(data.get(at + 46..at + 46 + name)?).into_owned(), record: at, header: u32_at(&data, at + 42) as usize,
                packing: u16_at(&data, at + 10) as u16, packed: u32_at(&data, at + 20) as usize, size: u32_at(&data, at + 24) as usize,
            });
            at += 46 + name + extra + comment;
        }
        Some(Apk { data, entries })
    }

    pub fn names_ending(&self, end: &str) -> Vec<String> {
        self.entries.iter().filter(|entry| entry.name.ends_with(end)).map(|entry| entry.name.clone()).collect()
    }

    fn entry(&self, name: &str) -> Outcome<(&Entry, usize)> {
        let entry = self.entries.iter().find(|entry| entry.name == name).ok_or_else(|| format!("there is no {name}"))?;
        let start = entry.header + 30 + u16_at(&self.data, entry.header + 26) + u16_at(&self.data, entry.header + 28);
        let fits = u32_at(&self.data, entry.header) == LOCAL && start + entry.packed <= self.data.len();
        fits.then_some((entry, start)).ok_or_else(|| format!("{name} is damaged"))
    }

    pub fn read(&self, name: &str) -> Outcome<Vec<u8>> {
        let (entry, start) = self.entry(name)?;
        let packed = &self.data[start..start + entry.packed];
        match entry.packing {
            STORED => Ok(packed.to_vec()),
            DEFLATED => miniz_oxide::inflate::decompress_to_vec_with_limit(packed, entry.size).map_err(|error| format!("{name}: {error}")),
            other => Err(format!("{name}: unknown packing {other}")),
        }
    }

    /// Puts new contents of the same size in place, so that nothing moves and the library stays aligned.
    pub fn replace(&mut self, name: &str, new: &[u8]) -> Outcome<()> {
        let (entry, start) = self.entry(name)?;
        let described_later = u16_at(&self.data, entry.header + 6) & 8 != 0;
        if entry.packing != STORED || entry.size != new.len() || described_later {
            return Err(format!("{name} can't be changed in place"));
        }
        let (sum, header, record) = (crc32fast::hash(new).to_le_bytes(), entry.header, entry.record);
        self.data[start..start + new.len()].copy_from_slice(new);
        self.data[header + 14..header + 18].copy_from_slice(&sum);
        self.data[record + 16..record + 20].copy_from_slice(&sum);
        Ok(())
    }

    /// Our signature in place of the old one.
    pub fn sign(self, signer: &Signer) -> Outcome<Signed> {
        let data = self.data;
        let end = end(&data).ok_or("the APK is damaged")?;
        let list = u32_at(&data, end + 16) as usize;
        let files = &data[..old_signature(&data, list).unwrap_or(list)];
        // The list of files is counted as if it started where the signature does
        let mut tail = data[end..].to_vec();
        tail[16..20].copy_from_slice(&(files.len() as u32).to_le_bytes());
        let block = block(signer, &digest(&[files, &data[list..end], &tail]))?;
        tail[16..20].copy_from_slice(&((files.len() + block.len()) as u32).to_le_bytes());
        Ok(Signed([files, &block, &data[list..end], &tail].concat()))
    }
}

pub struct Signed(Vec<u8>);

impl Signed {
    pub fn write(&self, path: &Path) -> Outcome<()> {
        fs::write(path, &self.0).map_err(|error| format!("{}: {error}", path.display()))
    }
}

/// The record at the very end; a comment may follow it.
fn end(data: &[u8]) -> Option<usize> {
    let last = data.len().checked_sub(END_SIZE)?;
    (last.saturating_sub(usize::from(u16::MAX))..=last).rev().find(|at| u32_at(data, *at) == END && at + END_SIZE + u16_at(data, at + 20) == data.len())
}

fn old_signature(data: &[u8], list: usize) -> Option<usize> {
    let size = data.get(list.checked_sub(24)?..list).filter(|foot| foot.ends_with(MAGIC)).map(|foot| u32_at(foot, 0) as usize)?;
    list.checked_sub(size + 8)
}

/// Digest of the whole APK: of its pieces of one megabyte, then of all the digests together.
fn digest(parts: &[&[u8]]) -> Vec<u8> {
    let (mut all, mut count) = (Vec::new(), 0_u32);
    for piece in parts.iter().flat_map(|part| part.chunks(CHUNK)) {
        let mut sum = Context::new(&SHA256);
        sum.update(&[0xa5]);
        sum.update(&(piece.len() as u32).to_le_bytes());
        sum.update(piece);
        all.extend(sum.finish().as_ref());
        count += 1;
    }
    ring::digest::digest(&SHA256, &[&[0x5a], &count.to_le_bytes()[..], &all].concat()).as_ref().to_vec()
}

/// Bytes with their length in front.
fn sized(parts: &[&[u8]]) -> Vec<u8> {
    let inside = parts.concat();
    [&(inside.len() as u32).to_le_bytes()[..], &inside].concat()
}

fn block(signer: &Signer, digest: &[u8]) -> Outcome<Vec<u8>> {
    let kind = signer.kind().to_le_bytes();
    let signed = [sized(&[&sized(&[&kind, &sized(&[digest])])]), sized(&[&sized(&[&signer.certificate])]), sized(&[])].concat();
    let signature = sized(&[&kind, &sized(&[&signer.sign(&signed)?])]);
    let value = sized(&[&sized(&[&sized(&[&signed]), &sized(&[&signature]), &sized(&[&signer.public])])]);
    let pair = [&(value.len() as u64 + 4).to_le_bytes()[..], &SCHEME_V2.to_le_bytes(), &value].concat();
    let size = (pair.len() as u64 + 24).to_le_bytes();
    Ok([&size[..], &pair, &size, MAGIC].concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny APK with one uncompressed file and one packed file.
    fn tiny() -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, packing, size, body) in [("lib/a.so", STORED, 4, b"code".to_vec()), ("a.xml", DEFLATED, 5, miniz_oxide::deflate::compress_to_vec(b"hello", 6))] {
            let at = out.len() as u32;
            let sizes = [&0_u32.to_le_bytes()[..], &(body.len() as u32).to_le_bytes(), &(size as u32).to_le_bytes(), &(name.len() as u16).to_le_bytes(), &[0, 0]].concat();
            out.extend([&LOCAL.to_le_bytes()[..], &[10, 0, 0, 0], &packing.to_le_bytes(), &[0; 4], &sizes, name.as_bytes(), &body].concat());
            list.extend([&CENTRAL.to_le_bytes()[..], &[10, 0, 10, 0, 0, 0], &packing.to_le_bytes(), &[0; 4], &sizes, &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let start = out.len() as u32;
        let end = [&END.to_le_bytes()[..], &[0, 0, 0, 0, 2, 0, 2, 0], &(list.len() as u32).to_le_bytes(), &start.to_le_bytes(), &[0, 0]].concat();
        [out, list, end].concat()
    }

    #[test]
    fn a_file_changes_in_place_and_the_signature_replaces_the_old_one() {
        let signer = Signer::new("test").unwrap();
        let mut apk = Apk::parse(tiny()).unwrap();
        assert_eq!(apk.names_ending(".xml"), ["a.xml"]);
        assert_eq!(apk.read("a.xml").unwrap(), b"hello");
        assert!(apk.replace("lib/a.so", b"longer").is_err() && apk.replace("a.xml", b"HELLO").is_err());
        apk.replace("lib/a.so", b"CODE").unwrap();
        let once = apk.sign(&signer).unwrap().0;
        let again = Apk::parse(once.clone()).unwrap();
        assert_eq!((again.read("lib/a.so").unwrap(), again.read("a.xml").unwrap()), (b"CODE".to_vec(), b"hello".to_vec()));
        let twice = again.sign(&signer).unwrap().0;
        assert!(once.len().abs_diff(twice.len()) < 9, "signatures pile up"); // an ECDSA signature is a few bytes longer or shorter
        assert_eq!(twice.windows(MAGIC.len()).filter(|part| *part == MAGIC).count(), 1);
    }
}
