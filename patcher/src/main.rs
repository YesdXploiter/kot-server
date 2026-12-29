//! Makes your own copy of King of Thieves 2.85 connect to your own server. You bring the game: nothing of it is in this project.
//!
//!     patcher [--from <folder with the APK files> | --phone] [--server <address>] [--routed] [--stock] [--out <folder>] [--install]
//!
//! `--phone` takes the game from the phone over adb and keeps it: the next time neither `--phone` nor `--from` is needed. `--install` puts
//! the copy on the phone. `--server` is the address of the computer with the
//! server; without it the copy works over the cable. `--routed` keeps the game's own address: the router must lead it to the server.
//! `--stock` leaves the game's code alone and changes only two pieces of data, the address and the certificate.
//!
//! Along the way it creates the keys in `certs` and takes the game's texts for the server into `data/game`.

mod apk;
mod keys;
mod library;
mod phone;
mod texts;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use apk::Apk;
use library::Change;

pub type Outcome<T> = Result<T, String>;

/// Where the game itself looks for its server. Only the scheme is ours: nobody but its owners has a certificate for this name.
const GAME_ADDRESS: &str = "balancer.kingofthieves.com";
const CABLE: &str = "127.0.0.1";
const PORT: u16 = 8377; // the server's balancer, see `--http-port` there
/// By this path the server tells clients with the game's own code from the fixed ones.
const FIXED: &str = "/appserver";
const STOCK: &str = "/stock";

struct Options {
    from: Option<PathBuf>,
    phone: bool,
    server: String,
    routed: bool,
    stock: bool,
    out: PathBuf,
    install: bool,
    adb: String,
}

/// Project folder: the nearest one that has the server's tables.
fn home() -> PathBuf {
    let near = |start: PathBuf| start.ancestors().find(|folder| folder.join("content/protocol.json").exists()).map(Path::to_path_buf);
    std::env::current_dir().ok().and_then(near).or_else(|| std::env::current_exe().ok().and_then(near)).unwrap_or_default()
}

fn options(home: &Path, mut words: impl Iterator<Item = String>) -> Outcome<Options> {
    let mut options = Options {
        from: None, phone: false, server: CABLE.into(), routed: false, stock: false, out: home.join("apk"), install: false, adb: "adb".into(),
    };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word}: the value is missing"));
        match word.as_str() {
            "--from" => options.from = Some(value()?.into()),
            "--phone" => options.phone = true,
            "--server" => options.server = value()?,
            "--routed" => options.routed = true,
            "--stock" => options.stock = true,
            "--out" => options.out = value()?.into(),
            "--install" => options.install = true,
            "--adb" => options.adb = value()?,
            _ => return Err(format!("unknown option {word}\n\n{}", usage())),
        }
    }
    Ok(options)
}

fn usage() -> String {
    "patcher [--from <folder with the APK files> | --phone]\n        \
     [--server <address>] [--routed] [--stock] [--out <folder>] [--install] [--adb <program>]".into()
}

fn address(options: &Options) -> String {
    let path = if options.stock { STOCK } else { FIXED };
    let place = match (options.routed, options.server.contains(':')) {
        (true, _) => GAME_ADDRESS.into(),
        (false, true) => options.server.clone(),
        (false, false) => format!("{}:{PORT}", options.server),
    };
    format!("http://{place}{path}")
}

fn work() -> Outcome<()> {
    let (begin, home) = (Instant::now(), home());
    let options = options(&home, std::env::args().skip(1))?;
    let kept = home.join("data/game/apk");
    let folder = match &options.from {
        Some(folder) => folder.clone(),
        None if options.phone => phone::pull(&options.adb, &kept)?,
        None if kept.exists() => kept,
        None => return Err(format!("where is the game? Use --phone or --from\n\n{}", usage())),
    };
    let keys = keys::open(&home.join("certs"))?;
    let change = Change { address: address(&options), certificate: keys.server.clone(), fixes: !options.stock };

    let sources = files(&folder)?;
    fs::create_dir_all(&options.out).map_err(|error| format!("{}: {error}", options.out.display()))?;
    let (mut made, mut patched, mut texts) = (Vec::new(), false, false);
    for source in &sources {
        let target = options.out.join(source.file_name().unwrap_or_default());
        if same(source, &target) {
            return Err("the copy would replace the original: choose another --out".into());
        }
        let mut apk = Apk::open(source)?;
        for name in apk.names_ending(library::NAME) {
            apk.replace(&name, &library::change(apk.read(&name)?, &change)?)?;
            patched = true;
        }
        if let Some(name) = apk.names_ending(texts::NAME).first() {
            texts::save(&apk.read(name)?, &home.join("data/game/strings.json"))?;
            texts = true;
        }
        apk.sign(&keys.apk)?.write(&target)?;
        println!("{}", target.display());
        made.push(target);
    }
    if !patched {
        return Err(format!("there is no {} in these files: the split for arm64-v8a is needed too", library::NAME));
    }
    if !texts {
        println!("the game's texts were not found: the server will make up names from their keys");
    }
    println!("the copy asks {}, done in {:.1} s", change.address, begin.elapsed().as_secs_f64());
    if options.install {
        phone::install(&options.adb, &made)?;
    }
    Ok(())
}

pub fn files(folder: &Path) -> Outcome<Vec<PathBuf>> {
    let list = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut files: Vec<PathBuf> = list.flatten().map(|file| file.path()).filter(|path| path.extension().is_some_and(|kind| kind == "apk")).collect();
    files.sort();
    if files.is_empty() { Err(format!("there are no APK files in {}", folder.display())) } else { Ok(files) }
}

fn same(one: &Path, two: &Path) -> bool {
    matches!((one.canonicalize(), two.canonicalize()), (Ok(one), Ok(two)) if one == two)
}

fn main() -> ExitCode {
    match work() {
        Ok(()) => ExitCode::SUCCESS,
        Err(text) => {
            eprintln!("{text}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_the_copy_goes() {
        let asks = |line: &str| address(&options(Path::new(""), line.split_whitespace().map(String::from)).unwrap());
        assert_eq!(asks(""), "http://127.0.0.1:8377/appserver");
        assert_eq!(asks("--server 192.168.1.10 --stock"), "http://192.168.1.10:8377/stock");
        assert_eq!(asks("--server 192.168.1.10:8000"), "http://192.168.1.10:8000/appserver");
        assert_eq!(asks("--routed --stock"), "http://balancer.kingofthieves.com/stock");
        assert!(options(Path::new(""), ["--server"].map(String::from).into_iter()).is_err());
    }
}
