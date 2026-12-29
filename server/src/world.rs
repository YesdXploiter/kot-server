//! The world: all accounts, league tables and who is in the game right now.
//!
//! There is one world under one lock: one deed runs at a time - a player's request, a bot's step or the server owner's command. For the
//! duration of a deed its account is taken out of the common list (`with`), so the deed freely changes both it and the others.

use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, VecDeque};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde::{Deserialize, Serialize};

use crate::account::{Account, Id, Run};
use crate::bots::Visit;
use crate::clock::{self, now};
use crate::designer::Design;
use crate::game::friends::{self, Bond};
use crate::guild::{Banner, Guild, Round, Season};
use crate::rules::{bazaar::Ware, race::Goal, raid};
use crate::texts;

#[derive(Default)]
pub struct World {
    pub accounts: BTreeMap<Id, Account>,
    pub tables: BTreeMap<u64, Table>,
    /// Guilds by name and the current battle, one for all.
    pub guilds: BTreeMap<String, Guild>,
    pub round: Option<Round>,
    pub season: Option<Season>,
    pub races: BTreeMap<u64, Race>,
    /// Tournament: the running or the last one.
    pub cup: Option<Slot>,
    /// Big event of the week: the running or the last one.
    pub fair: Option<Slot>,
    /// Rare event: the running or the last one.
    pub rare: Option<Slot>,
    /// Postcard festival: the running or the last one.
    pub feast: Option<Slot>,
    /// Short event: the running one or the last one.
    pub rush: Option<Slot>,
    pub quiet: Quiet,
    /// News for people, old ones first, and the port the game downloads their pictures from.
    pub news: Vec<News>,
    pub door: u16,
    pub codes: Vec<Promo>,
    /// Up to what time the bots have lived.
    pub clock: Option<f64>,
    /// Bots' runs through people's dungeons, played in advance.
    pub prepared: BTreeMap<Id, Prepared>,
    /// Trap layouts being found for the control panel.
    pub designs: BTreeMap<Id, Design>,
    /// How many bots should live in the world.
    pub crowd: usize,
    /// Time stands still for bots (for tests).
    pub still: bool,
    /// Until what real time the server is closed for maintenance. The world's clock stands still meanwhile.
    pub closed: f64,
    /// Deleted people. Their phones will create a new account, and the numbers will go to nobody else.
    pub gone: BTreeSet<Id>,

    /// Latest events for the server owner.
    pub events: VecDeque<Event>,
    /// Whose deeds are running right now: they are temporarily absent from `accounts`.
    busy: Vec<Id>,

    pub links: HashMap<Id, Vec<Link>>,
    pub visits: BinaryHeap<Visit>,
    /// Who is due to be written to disk and whose files to remove.
    pub changed: BTreeSet<Id>,
    pub removed: Vec<Id>,
}

/// The server owner's news item: all people see it until the owner removes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub id: i64,
    pub at: f64,
    pub title: String,
    pub text: String,
    pub picture: Option<Picture>,
    pub button: Option<Button>,
}

/// A file from the `data/news` folder and its size in pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub file: String,
    pub width: i64,
    pub height: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub title: String,
    pub link: String,
}

/// Promo code: what it gives, how many times it can be redeemed and who already has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Promo {
    pub code: String,
    pub wares: Vec<Ware>,
    pub most: Option<usize>,
    pub used: Vec<Id>,
}

/// League table: people and bots who see each other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub league: i64,
    pub started: f64,
    pub ends: f64,
    pub members: Vec<Id>,
}

/// Thieves Racing. How much a participant has done is seen from their counters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Race {
    pub goal: Goal,
    pub need: i64,
    pub started: f64,
    pub ends: f64,
    pub racers: Vec<Id>,
    /// Who reached the goal, the first ones in front.
    pub done: Vec<Id>,
}

/// What goes by the calendar: what exactly and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub what: String,
    pub starts: f64,
    pub ends: f64,
    /// Ended, and the rewards are handed out.
    pub closed: bool,
}

impl Slot {
    pub fn now(what: &str, seconds: f64) -> Slot {
        Slot { what: what.into(), starts: now(), ends: now() + seconds, closed: false }
    }

    /// Closes what has ended and starts what is due by the calendar, if it has not happened yet.
    pub fn turn(slot: &mut Option<Slot>, due: Option<(&str, f64, f64)>) {
        if let Some(one) = slot.as_mut().filter(|one| !one.closed && one.ends <= now()) {
            one.closed = true;
        }
        if let Some((what, starts, ends)) = due.filter(|(_, starts, _)| slot.as_ref().is_none_or(|one| one.closed && one.starts < *starts)) {
            *slot = Some(Slot { what: what.into(), starts, ends, closed: false });
        }
    }
}

/// What does not start by the calendar by itself: the server owner decided so.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    pub cup: bool,
    pub fair: bool,
    pub rare: bool,
    pub feast: bool,
    pub rush: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Prepared {
    /// Marks of the dungeon the runs were played for.
    pub key: String,
    pub runs: BTreeMap<Id, Run>,
}

pub struct Event {
    pub number: u64,
    pub at: f64,
    pub account: Option<Id>, // about whom
    pub text: String,
}
const EVENTS_MOST: usize = 100;

pub struct Link {
    pub number: u64,
    pub stream: Option<TcpStream>,
}

impl World {
    /// Performs a deed on behalf of an account. `None` means there is no such account.
    pub fn with<T>(&mut self, id: &str, action: impl FnOnce(&mut World, &mut Account) -> T) -> Option<T> {
        let mut me = self.accounts.remove(id)?;
        let before = me.clone();
        self.busy.push(me.id.clone());
        let result = catch_unwind(AssertUnwindSafe(|| action(self, &mut me)));
        self.busy.pop();
        let me = if result.is_ok() { me } else { before.clone() }; // a broken deed does not spoil the account
        if me != before {
            self.changed.insert(me.id.clone());
        }
        self.accounts.insert(me.id.clone(), me);
        result.map_or_else(|panic| std::panic::resume_unwind(panic), Some)
    }

    /// Closes the server for this many seconds: time stops for both people and bots.
    pub fn close(&mut self, seconds: f64) {
        clock::stop();
        self.closed = clock::real() + seconds;
    }

    pub fn open(&mut self) {
        clock::go(clock::real().min(self.closed));
        self.closed = 0.0;
    }

    /// How many more seconds the server is closed. When the time is up, opens it.
    pub fn closed_for(&mut self) -> Option<f64> {
        let left = self.closed - clock::real();
        if self.closed > 0.0 && left <= 0.0 {
            self.open();
        }
        Some(left).filter(|left| *left > 0.0)
    }

    /// An event for the server owner: seen in the console and in the control panel.
    pub fn tell(&mut self, account: Option<&str>, text: String) {
        println!("{}", texts::english(&text));
        let number = self.events.back().map_or(1, |event| event.number + 1);
        self.events.push_back(Event { number, at: now(), account: account.map(str::to_owned), text });
        self.events.drain(..self.events.len().saturating_sub(EVENTS_MOST));
    }

    /// Another account that this deed also changes.
    pub fn edit(&mut self, id: &str) -> Option<&mut Account> {
        let found = self.accounts.get_mut(id)?;
        self.changed.insert(id.to_owned());
        Some(found)
    }

    pub fn people(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values().filter(|one| !one.is_bot())
    }
    pub fn bots(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values().filter(|one| one.is_bot())
    }
    pub fn people_ids(&self) -> Vec<Id> {
        self.people().map(|one| one.id.clone()).collect()
    }

    /// Thieves that have this score, from first place to last. The one whose deed is running is not in the world: it comes separately.
    pub fn ranked<'a>(&'a self, me: Option<&'a Account>, score: impl Fn(&Account) -> Option<i64>) -> Vec<&'a Account> {
        let mut all: Vec<(i64, &Account)> = self.accounts.values().chain(me).filter_map(|one| Some((score(one)?, one))).collect();
        all.sort_by(|one, two| two.0.cmp(&one.0).then_with(|| one.1.id.cmp(&two.1.id)));
        all.into_iter().map(|(_, one)| one).collect()
    }

    /// People's numbers start at 1001, bots' at 500001.
    pub fn next_id(&self, first: u64) -> Id {
        let last = self.accounts.keys().chain(&self.busy).chain(&self.gone).filter_map(|id| id.parse().ok()).filter(|id| (first..first + 400_000).contains(id)).max();
        last.map_or(first, |id| id + 1).to_string()
    }

    /// Account by "Player ID". The hash sign, spaces and capital letters may be left out.
    pub fn by_code(&self, code: &str) -> Option<&Account> {
        let plain = |code: &str| code.chars().filter(|sign| sign.is_alphanumeric()).collect::<String>().to_uppercase();
        let wanted = plain(code);
        self.accounts.values().find(|one| plain(&one.code) == wanted).filter(|_| !wanted.is_empty())
    }

    /// This thief's guild and its name.
    pub fn guild_of(&self, id: &str) -> Option<(&String, &Guild)> {
        self.guilds.iter().find(|(_, guild)| guild.member(id).is_some())
    }
    pub fn my_guild(&mut self, id: &str) -> Option<&mut Guild> {
        self.guilds.values_mut().find(|guild| guild.member(id).is_some())
    }
    /// Whether they are in the same guild: such thieves do not rob each other but help.
    pub fn are_mates(&self, one: &str, other: &str) -> bool {
        one != other && self.guild_of(one).is_some_and(|(_, guild)| guild.member(other).is_some())
    }

    /// The player's guild as others see it.
    pub fn banner_of(&self, id: &str) -> Option<Banner> {
        self.guild_of(id).map(|(name, guild)| guild.banner(name))
    }

    pub fn remove(&mut self, id: &str) -> Option<Account> {
        self.my_guild(id).into_iter().for_each(|guild| drop(guild.drop_member(id)));
        self.guilds.retain(|_, guild| !guild.members.is_empty());
        for table in self.tables.values_mut() {
            table.members.retain(|member| member != id);
        }
        self.tables.retain(|_, table| !table.members.is_empty());
        for race in self.races.values_mut() {
            race.racers.retain(|racer| racer != id);
            race.done.retain(|racer| racer != id);
        }
        for one in self.accounts.values_mut().filter(|one| one.friends.contains_key(id)) {
            one.friends.remove(id);
            self.changed.insert(one.id.clone());
        }
        self.prepared.remove(id);
        self.designs.remove(id);
        self.links.remove(id);
        self.changed.remove(id);
        self.removed.push(id.to_owned());
        let one = self.accounts.remove(id)?;
        if !one.is_bot() {
            self.gone.insert(one.id.clone());
        }
        Some(one)
    }

    // --- who is in the game ------------------------------------------------------------------------------------------
    pub fn online(&self, one: &Account) -> bool {
        match &one.script {
            Some(script) => script.online,
            None => self.links.get(&one.id).is_some_and(|links| !links.is_empty()),
        }
    }

    /// Where this player's game downloads pictures from: the same address it is connected to. The folders are `news` and `feast`.
    pub fn pictures(&self, id: &str, folder: &str) -> String {
        let streams = self.links.get(id).into_iter().flatten().filter_map(|link| link.stream.as_ref());
        let address = streams.filter_map(|stream| stream.local_addr().ok()).last().map_or(Ipv4Addr::LOCALHOST.into(), |address| address.ip());
        format!("http://{address}:{}/{folder}/", self.door)
    }

    /// Drops the connection: the game will show "Connection lost" and log in again.
    pub fn kick(&self, id: &str) {
        for stream in self.links.get(id).into_iter().flatten().filter_map(|link| link.stream.as_ref()) {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Why this dungeon cannot be attacked now, in the game's own words.
    pub fn refusal(&self, one: &Account, thief: &Account) -> Option<&'static str> {
        let siege = one.siege.as_ref().filter(|siege| siege.until > now());
        if self.are_mates(&one.id, &thief.id) {
            Some(raid::SAME_GUILD)
        } else if friends::bond(thief, one) == Some(Bond::Friend) {
            Some(raid::FRIENDS)
        } else if self.online(one) || now() - one.seen < raid::JUST_LEFT || one.is_closed() || !one.learned(raid::THEFT_LESSON) {
            Some(raid::ONLINE)
        } else if one.shield > now() {
            Some(raid::UNDER_SHIELD)
        } else if siege.is_some_and(|siege| siege.thief != thief.id) {
            Some(raid::UNDER_ATTACK)
        } else {
            None
        }
    }
}
