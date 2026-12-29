//! The phone over adb: takes the game from it and puts the copy on it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::apk::Apk;
use crate::{Outcome, library};

const GAME: &str = "com.zeptolab.thieves.google";

fn adb(program: &str, words: &[&str]) -> Outcome<String> {
    let done = Command::new(program).args(words).output().map_err(|error| format!("{program}: {error}. Its place can be given with --adb"))?;
    let (out, complaint) = (String::from_utf8_lossy(&done.stdout).into_owned(), String::from_utf8_lossy(&done.stderr));
    if done.status.success() { Ok(out) } else { Err(format!("adb {}: {}{}", words[0], out.trim(), complaint.trim())) }
}

/// Copies the installed game, all its parts, into the folder where the original is kept. A copy made earlier never replaces it.
pub fn pull(program: &str, kept: &Path) -> Outcome<PathBuf> {
    let list = adb(program, &["shell", "pm", "path", GAME]).map_err(|error| format!("{error}\nis the game installed and the phone connected?"))?;
    let new = kept.with_extension("new");
    let _ = fs::remove_dir_all(&new);
    let broken = |error: std::io::Error| format!("{}: {error}", new.display());
    fs::create_dir_all(&new).map_err(broken)?;
    for path in list.lines().filter_map(|line| line.trim().strip_prefix("package:")) {
        let target = new.join(path.rsplit('/').next().unwrap_or(path));
        adb(program, &["pull", path, &target.to_string_lossy()])?;
    }
    if !untouched(&new)? {
        fs::remove_dir_all(&new).map_err(broken)?;
        let advice = if kept.exists() { "The original was kept, run again without --phone" } else { "Install the game from the store or use --from" };
        return Err(format!("the game on the phone has already been changed. {advice}"));
    }
    let _ = fs::remove_dir_all(kept);
    fs::rename(&new, kept).map_err(broken)?;
    Ok(kept.to_path_buf())
}

fn untouched(folder: &Path) -> Outcome<bool> {
    for file in crate::files(folder)? {
        let apk = Apk::open(&file)?;
        for name in apk.names_ending(library::NAME) {
            if !library::is_original(&apk.read(&name)?) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// Over the same copy it keeps the account. Over the game from the store Android refuses: the signature is different.
pub fn install(program: &str, files: &[PathBuf]) -> Outcome<()> {
    let names: Vec<String> = files.iter().map(|file| file.to_string_lossy().into_owned()).collect();
    let words: Vec<&str> = ["install-multiple", "-r"].into_iter().chain(names.iter().map(String::as_str)).collect();
    adb(program, &words).map_err(|error| match error.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE") {
        true => "the phone has a game with another signature. Remove it first, but make sure you can get back into its account".into(),
        false => error,
    })?;
    println!("installed");
    Ok(())
}
