//! Saves: `data/accounts/<number>.json` for each account, `data/news` for news pictures and `data/world.json` for the rest.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::account::{Account, Id};
use crate::clock;
use crate::guild::{Guild, Round, Season};
use crate::rules;
use crate::world::{News, Prepared, Promo, Quiet, Race, Slot, Table, World};

pub struct Store {
    accounts: PathBuf,
    pictures: PathBuf,
    world: PathBuf,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Rest {
    clock: Option<f64>,
    lag: clock::Lag,
    closed: f64,
    crowd: Option<usize>,
    gone: std::collections::BTreeSet<Id>,
    tables: std::collections::BTreeMap<u64, Table>,
    guilds: std::collections::BTreeMap<String, Guild>,
    round: Option<Round>,
    season: Option<Season>,
    races: std::collections::BTreeMap<u64, Race>,
    cup: Option<Slot>,
    fair: Option<Slot>,
    rare: Option<Slot>,
    feast: Option<Slot>,
    rush: Option<Slot>,
    quiet: Quiet,
    news: Vec<News>,
    codes: Vec<Promo>,
    prepared: std::collections::BTreeMap<Id, Prepared>,
}

/// The write is atomic: if interrupted, the old file stays.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, text)?;
    fs::rename(&part, path)
}

/// Only what differs from a new account goes into the file.
fn compact(one: &Account) -> String {
    let (mut value, start) = (serde_json::to_value(one).unwrap_or_default(), serde_json::to_value(Account::default()).unwrap_or_default());
    if let (Value::Object(fields), Value::Object(start)) = (&mut value, &start) {
        fields.retain(|name, field| start.get(name) != Some(field));
    }
    serde_json::to_string(&value).unwrap_or_default()
}

impl Store {
    pub fn open(folder: &Path) -> io::Result<Store> {
        let accounts = folder.join("accounts");
        let pictures = folder.join("news");
        fs::create_dir_all(&accounts)?;
        fs::create_dir_all(&pictures)?;
        Ok(Store { accounts, pictures, world: folder.join("world.json") })
    }

    pub fn load(&self) -> Result<World, String> {
        let mut world = World::default();
        world.crowd = rules::bots::CROWD;
        for file in fs::read_dir(&self.accounts).map_err(|error| error.to_string())? {
            let path = file.map_err(|error| error.to_string())?.path();
            if path.extension().is_some_and(|kind| kind == "json") {
                let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
                let one: Account = serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
                world.accounts.insert(one.id.clone(), one);
            }
        }
        if let Ok(text) = fs::read_to_string(&self.world) {
            let rest: Rest = serde_json::from_str(&text).map_err(|error| format!("world.json: {error}"))?;
            (world.clock, world.gone, world.tables, world.prepared) = (rest.clock, rest.gone, rest.tables, rest.prepared);
            (world.guilds, world.round, world.season, world.races) = (rest.guilds, rest.round, rest.season, rest.races);
            world.crowd = rest.crowd.unwrap_or(world.crowd);
            (world.closed, world.news, world.codes, world.cup, world.fair, world.rare, world.feast, world.rush, world.quiet) = (rest.closed, rest.news, rest.codes, rest.cup, rest.fair, rest.rare, rest.feast, rest.rush, rest.quiet);
            clock::set_lag(rest.lag);
        }
        Ok(world)
    }

    /// Writes a person's deed together with everyone it touched: otherwise after an interruption a gem would end up with two players, and a guild
    /// would be lost along with the gold.
    pub fn save_deed(&self, world: &mut World) -> io::Result<()> {
        if world.changed.is_empty() && world.removed.is_empty() { Ok(()) } else { self.save_all(world) }
    }

    /// Writes everything that has changed.
    pub fn save_all(&self, world: &mut World) -> io::Result<()> {
        while let Some(id) = world.changed.first().cloned() {
            if let Some(one) = world.accounts.get(&id) {
                write(&self.path(&id), &compact(one))?;
            }
            world.changed.remove(&id);
        }
        for id in std::mem::take(&mut world.removed) {
            let _ = fs::remove_file(self.path(&id));
        }
        let rest = Rest { clock: world.clock, lag: clock::lag(), closed: world.closed, crowd: Some(world.crowd), gone: world.gone.clone(),
                          tables: world.tables.clone(), guilds: world.guilds.clone(), round: world.round.clone(), season: world.season.clone(), races: world.races.clone(), cup: world.cup.clone(), fair: world.fair.clone(), rare: world.rare.clone(), feast: world.feast.clone(), rush: world.rush.clone(), quiet: world.quiet.clone(), news: world.news.clone(), codes: world.codes.clone(), prepared: world.prepared.clone() };
        write(&self.world, &serde_json::to_string(&rest)?)
    }

    // --- news pictures ---
    pub fn keep_picture(&self, file: &str, body: &[u8]) -> io::Result<()> {
        fs::write(self.pictures.join(file), body)
    }
    pub fn drop_picture(&self, file: &str) {
        let _ = fs::remove_file(self.pictures.join(file));
    }
    /// The picture at `/news/<file>`: both the game and the control panel ask for it. The name is checked against the news, so no other file can
    /// be fetched this way.
    pub fn picture(&self, world: &World, path: &str) -> Option<Vec<u8>> {
        let file = path.strip_prefix("/news/")?;
        let known = world.news.iter().filter_map(|one| one.picture.as_ref()).any(|picture| picture.file == file);
        known.then(|| fs::read(self.pictures.join(file)).ok())?
    }

    fn path(&self, id: &str) -> PathBuf {
        self.accounts.join(id).with_extension("json")
    }
}
