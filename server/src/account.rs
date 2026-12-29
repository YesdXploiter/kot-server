//! Account: everything the server knows about one player. People and bots have the same record; a bot is driven by `script`.
//!
//! Times are in seconds since 1970. Whatever is missing from the file is taken from `Account::default()`.

mod gems;
mod goals;
mod home;
mod raids;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sim::Dungeon;

use crate::bots::Script;
use crate::clock::now;
use crate::fair::{Fair, Guest, Party, Postcard};
use crate::guild::{Banner, Battle, Cost};
use crate::luck;
use crate::rules::rush::{self, MORE, Rush};
use crate::rules::spells::{self, Effect, Power};
use crate::rules::{self, bazaar::Ware, cards, castle, costumes, events::Event, goals::Goal, league, skins, totem};

pub use gems::{Gem, GemMine, Hall, Ritual, Secret, Spun, Suns, Totem};
pub use goals::{Bazaar, Blessing, Contracts, Cup, Daily, Deal, Lot, MazeRun, Missions, Pass, Quest, QuestState, Quests, Runner, Solo, Spinner, Stars, Task};
pub use home::{Layout, Skulls, Slot, Stickers, Stuck, TrapCostumes, TrapState, Work};
pub use raids::{Find, GemWish, Kept, LogEntry, Loot, Met, Order, Raid, Run, Siege, Stone, Target, Theft, Wish};

pub type Id = String;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: Id,
    /// "Player ID" in the game: friends are found by it.
    pub code: String,
    pub name: String,
    /// Key the game signs its requests with.
    pub secret: String,
    /// Language of the phone: the game's texts are sent in it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// The phone runs the game without our fixes. Set by every request.
    #[serde(skip)]
    pub stock: bool,
    pub created: f64,
    /// Which platform's costume has already been given: google, apple, amazon or windows.
    pub platform: String,
    /// When last seen in the game.
    pub seen: f64,
    pub script: Option<Script>,

    pub level: i64,
    pub xp: i64,
    pub gold: i64,
    pub orbs: i64,
    pub emeralds: i64,
    /// Crystal tears: the Tree is grown with them.
    pub tears: i64,
    pub lock_picks: Stock,
    /// Gifted lock picks above the limit.
    pub spare_picks: i64,
    pub mine: Stock,

    pub gems: Vec<Gem>,
    /// Bought storage cells.
    pub cells: i64,
    pub totem: Totem,
    pub ritual: Option<Ritual>,
    pub rituals: i64,
    pub artifact: Option<Spun>,
    pub artifacts: BTreeMap<i64, i64>,
    pub potions: BTreeMap<String, i64>,
    pub hall: Hall,
    pub spells: Spells,
    /// Which spells have just triggered. Lives until the request is answered.
    #[serde(skip)]
    pub sparks: BTreeMap<Effect, Power>,
    pub stickers: Stickers,
    /// Dungeon skin and the ones bought or gifted. The rest unlock with level.
    pub skin: String,
    pub skins: Vec<String>,
    /// Skins the improved door has been bought for.
    pub doors: Vec<String>,
    pub trap_costumes: TrapCostumes,
    pub bazaar: Bazaar,
    pub stars: Stars,
    pub suns: Suns,
    /// Blessings by god number.
    pub blessings: BTreeMap<i64, Blessing>,
    pub spinner: Spinner,
    pub runner: Runner,
    pub cup: Cup,
    pub fair: Fair,
    pub guest: Guest,
    pub party: Party,
    /// Short event: the running one or the last one.
    pub rush: Option<crate::world::Slot>,
    /// Postcards left in this player's home.
    pub postcards: Vec<Postcard>,
    pub pass: Pass,
    pub contracts: Contracts,

    pub thrones: BTreeMap<String, i64>,
    /// Winner's thrones and when they were received.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub honours: BTreeMap<String, f64>,
    /// Levels of Tower and Tree upgrades, and what is being upgraded now.
    pub castle: BTreeMap<String, i64>,
    pub works: Vec<Work>,
    /// Until when the Architect is hired.
    pub architect: f64,
    /// Which "Lock Breaker Cards" are active and until when.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cards: BTreeMap<String, f64>,
    pub traps: BTreeMap<i64, TrapState>,
    pub costume: String,
    pub costumes: Vec<String>,
    pub machine: BTreeMap<i64, i64>,
    pub machine_runs: i64,

    /// Own home, one entry per trap set. Empty means the very first one.
    pub home: Vec<Dungeon>,
    pub next_home: Vec<Dungeon>,
    /// How many offered dungeons have been skipped since the last move.
    pub skips: i64,
    /// Rooms of previous homes.
    pub rooms: Vec<Vec<String>>,
    pub trap_set: i64,
    pub trap_sets: Vec<i64>,
    /// What came up in "Random Traps". Empty until the set is bought.
    pub slots: Vec<Slot>,
    /// Editor changes: trap set -> dungeon.
    pub layouts: BTreeMap<i64, Layout>,
    /// Unfinished layouts from the editor, per trap set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub drafts: BTreeMap<i64, String>,
    pub skulls: Option<Skulls>,

    pub solo: BTreeMap<i64, Solo>,
    pub gem_mines: BTreeMap<i64, GemMine>,
    pub mined: i64,
    pub missions: Option<Missions>,
    pub quests: Quests,
    pub daily: Daily,
    /// The thief in the maze or at the wheel.
    pub maze: Option<MazeRun>,
    pub counts: BTreeMap<String, i64>,
    pub parcels: Vec<Parcel>,
    /// Last news item seen.
    pub news: i64,
    pub tutorial: Vec<i64>,
    pub preferences: BTreeMap<String, String>,

    pub league: Option<League>,
    /// The rival that was found waits until robbed.
    pub rival: Option<Met>,
    pub recent: Vec<Id>,
    pub raid: Option<Raid>,

    /// Who is robbing this home right now.
    pub siege: Option<Siege>,
    /// Until when the home is shielded.
    pub shield: f64,
    pub log: Vec<LogEntry>,
    pub log_next: i64,
    /// Which raids the game has already reported.
    pub told: i64,
    pub thefts: Vec<Theft>,
    pub stolen: i64,
    /// Whom this account invites to be friends. It is a friendship when both invite each other.
    pub friends: BTreeMap<Id, Friend>,
    /// Tokens from friends, saved up towards the next gift.
    pub tokens: i64,
    /// Honor from guild battles. Burns on leaving the guild.
    pub glory: i64,
    /// When the Armory will sell again what has already been bought.
    pub rests: BTreeMap<String, f64>,
    /// Closed arena chests: which arena each one is from.
    pub chests: Vec<i64>,
    /// Which daily shop gift was taken last.
    pub gift: String,
    pub deal: Deal,
    /// Bots do not attack on their own, only on order.
    pub peace: bool,
    pub order: Option<Order>,
    /// The game has to log in again: other requests get an error.
    pub relogin: bool,
    /// The record was edited by the server owner: until login the game shows "Servers are down for maintenance", not "Connection lost".
    pub edited: bool,
    /// Until when the account is frozen while the server owner decides whose record is right.
    pub frozen: f64,
    pub banned: bool,
    /// Reports against this player.
    pub reports: Vec<Report>,
}

impl Default for Account {
    fn default() -> Account {
        Account {
            id: String::new(), code: String::new(), name: rules::START_NAME.into(), secret: String::new(), language: String::new(), stock: false, created: 0.0, platform: String::new(), seen: 0.0, script: None,
            level: 1, xp: 0, gold: rules::START_GOLD, orbs: rules::START_ORBS, emeralds: 0, tears: 0,
            lock_picks: Stock { left: 10.0, at: 0.0 }, spare_picks: 0, mine: Stock { left: castle::MINE_START, at: 0.0 },
            gems: vec![], cells: 0, totem: Totem::new(1), ritual: None, rituals: 0,
            artifact: None, artifacts: BTreeMap::new(), potions: BTreeMap::new(), hall: Hall::default(), spells: Spells::default(), sparks: BTreeMap::new(), stickers: Stickers::default(), skin: skins::START.into(), skins: vec![], doors: vec![], trap_costumes: TrapCostumes::default(), bazaar: Bazaar::default(),
            thrones: BTreeMap::new(), honours: BTreeMap::new(), castle: BTreeMap::new(), works: vec![], architect: 0.0, cards: BTreeMap::new(), traps: BTreeMap::new(),
            costume: costumes::START.into(), costumes: vec![costumes::START.into()], machine: BTreeMap::new(), machine_runs: 0,
            home: vec![], next_home: vec![], skips: 0, rooms: vec![], trap_set: 1, trap_sets: vec![1], slots: vec![], layouts: BTreeMap::new(), drafts: BTreeMap::new(), skulls: None,
            solo: BTreeMap::new(), gem_mines: BTreeMap::new(), mined: 0, missions: None, quests: Quests::default(), daily: Daily::default(), maze: None, counts: BTreeMap::new(),
            stars: Stars::default(), suns: Suns::default(), blessings: BTreeMap::new(), spinner: Spinner::default(), runner: Runner::default(), cup: Cup::default(), fair: Fair::default(), guest: Guest::default(), party: Party::default(), rush: None, postcards: vec![], pass: Pass::default(), contracts: Contracts::default(),
            parcels: vec![], news: 0, tutorial: vec![], preferences: BTreeMap::new(),
            league: None, rival: None, recent: vec![], raid: None,
            siege: None, shield: 0.0, log: vec![], log_next: 100, told: 0, thefts: vec![], stolen: 1, friends: BTreeMap::new(), tokens: 0, glory: 0, rests: BTreeMap::new(), chests: vec![], gift: String::new(), deal: Deal::default(), peace: false, order: None,
            relogin: false, edited: false, frozen: 0.0, banned: false, reports: vec![],
        }
    }
}

/// What accumulates over time: gold in the mine, lock picks, a bot's stamina.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stock {
    pub left: f64,
    pub at: f64,
}

/// Spells: levels of the permanent ones, and until when temporary ones and boosts last.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spells {
    pub levels: BTreeMap<String, i64>,
    pub until: BTreeMap<String, f64>,
}

impl Spells {
    /// How many more seconds a temporary spell or a boost of a permanent one lasts.
    pub fn left(&self, id: &str) -> f64 {
        self.until.get(id).map_or(0.0, |until| (until - now()).max(0.0))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parcel {
    pub id: String,
    #[serde(flatten)]
    pub what: What,
}

/// What the game will congratulate on or hand out when the parcel is opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum What {
    League { league: i64, place: usize, gold: i64, orbs: i64, early: bool },
    Mined { mined: Vec<Gem>, #[serde(default)] all: bool },
    Throne { throne: String },
    Castle { castle: String },
    Costume { costume: String },
    /// Unique gems from a Treasure Hall artifact.
    Sphere { uniques: Vec<i64> },
    /// Bought artifact: which one, the unique gems.
    Case { case: String, inside: Vec<i64> },
    /// Extra reward from the "Lucky Thief" spell: gold, orbs, emeralds or a potion.
    Found { found: i64, orbs: i64, emeralds: i64, potion: Option<String> },
    Level { level: i64, orbs: i64 },
    Trap { trap: i64 },
    /// Reward for tokens: gold and orbs.
    Gift { gift: i64, orbs: i64 },
    /// Drawn from a "Chanced Bundle": what and from which place.
    Lucky { lucky: Ware, place: usize },
    /// Guild battle result, Honor and orbs for it.
    Battle { battle: Battle, won: bool, glory: i64, orbs: i64, rating: i64, xp: i64 },
    /// Arena season result: guild's place, new arena, wins and chests. The reward depends on the arena and the place.
    Arena { season: i64, arena: i64, next: i64, rank: i64, wins: i64, chests: i64 },
    /// Expelled from this guild.
    Expelled { expelled: Banner },
    /// Gem from the totem's secret slot.
    Secret { secret: Gem },
    /// Thieves Racing result: place counting from zero and the prize.
    Race { race: usize, prize: Option<Ware> },
    /// Daily gift during a big event: what entry is paid with.
    Tickets { tickets: i64, event: Event },
    /// Loot from a big event, and Living Totem runes with it.
    Loot { loot: Vec<Ware>, event: Event, points: i64 },
    /// Catacombs chest: its colour and what is inside - bones or an item.
    Skulls { skulls: i64, bones: i64, prize: Option<Ware> },
    /// Rewards for Guild Madness milestones.
    Craze { craze: Vec<Ware> },
    /// Full Mystic Realm flask: its kind and what is given for it.
    Flask { flask: i64, prizes: Vec<Ware> },
    /// Reward from the event bar: at which mark and whether it is the last.
    Mark { mark: i64, prizes: Vec<Ware>, full: bool, event: Event },
    /// Place in a big event's championship and the prize.
    Champion { champion: usize, event: Event, prizes: Vec<Ware> },
    /// Place in a tournament and the prize.
    Cup { cup: String, place: usize, score: i64, prize: Ware },
    /// Rewards for Thief Pass milestones.
    Pass { pass: Vec<Ware>, premium: bool },
    /// A friend retrieved the gem. `of` - the friend's guild.
    Returned { returned: Gem, by: String, #[serde(default)] of: Option<Banner> },
    /// An item from the server owner.
    Present { present: Vec<Ware> },
    /// Reward for a promo code.
    Promo { promo: Vec<Ware> },
    /// Letter from the server owner, possibly with a gift.
    Letter { title: String, letter: String, gold: i64, orbs: i64 },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Friend {
    /// When a token was last sent to this friend.
    pub sent: f64,
    /// Their token has arrived but has not been collected yet.
    pub token: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub by: Id,
    /// What the report is about: number from `rules::REPORTS`.
    pub reason: i64,
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct League {
    pub number: i64,
    pub season: i64,
    pub started: f64,
    pub ends: f64,
    /// Rating at the start of the season.
    #[serde(default)]
    pub from: i64,
    /// Which league the account came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    /// The table the account stands in. Bots far from people have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<u64>,
}

impl Account {
    pub fn is_bot(&self) -> bool {
        self.script.is_some()
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen > now()
    }
    /// No logging in or changing anything, and no robbing this home either.
    pub fn is_closed(&self) -> bool {
        self.banned || self.is_frozen()
    }

    pub fn rating(&self) -> i64 {
        self.gems.iter().map(|gem| gem.value).sum::<i64>() + self.hall.rating
    }

    pub fn league_number(&self) -> i64 {
        self.league.as_ref().map_or(1, |league| league.number)
    }

    /// What the league place is counted by: rating at the bottom, and from `BY_GROWTH` up, how much it has grown over the season.
    pub fn league_points(&self) -> i64 {
        let start = self.league.as_ref().filter(|league| league.number >= league::BY_GROWTH).map_or(0, |league| league.from);
        self.rating() - start
    }

    /// The rating at which the league is left early this season.
    pub fn league_goal(&self, number: i64) -> Option<i64> {
        league::goal(number, self.league.as_ref().map_or(0.0, |league| league.ends))
    }

    /// Power of a spell, if it is learned and still active.
    pub fn power(&self, effect: Effect) -> Option<Power> {
        let spell = spells::of(effect);
        let burns = self.spells.left(spell.id) > 0.0;
        if spell.lasting { self.spells.levels.get(spell.id).map(|level| if burns { spell.boosted() } else { spell.power(*level) }) } else { burns.then(|| spell.power(1)) }
    }

    pub fn gold_most(&self) -> i64 {
        let bonus = self.power(Effect::Purse).map_or(0.0, |power| power.bonus);
        rules::GOLD_MOST + (rules::GOLD_MOST as f64 * bonus) as i64
    }
    /// The excess is lost, but what was saved up under a bigger limit stays.
    pub fn add_gold(&mut self, amount: i64) {
        self.gold = (self.gold + amount).clamp(0, self.gold_most().max(self.gold));
    }

    pub fn count(&mut self, what: &str, amount: i64) {
        *self.counts.entry(what.into()).or_default() += amount;
    }

    /// How much has been done in total of what missions and contracts ask for.
    pub fn total(&self, goal: Goal) -> i64 {
        let counter = match goal {
            Goal::Rituals => return self.rituals,
            Goal::Stones => "stones",
            Goal::Merged => "ritual rating",
            Goal::Gold => "gold",
            Goal::Crystals => "crystals",
            Goal::Flawless => "flawless",
            Goal::Stars => "stars",
            Goal::Mazes => "mazes",
            Goal::Sober => "sober",
            Goal::Raids => "raids",
            Goal::Upgrades => "upgrades",
            Goal::Donations => "donations",
            Goal::GuildXp => "guild xp",
            Goal::Kept => "kept rating",
            Goal::Skulls => "skulls",
            Goal::Returned => "returned",
            Goal::GlorySpent => "glory spent",
            Goal::GoldSpent => "gold spent",
        };
        self.counts.get(counter).copied().unwrap_or(0)
    }

    /// How much of the task is done.
    pub fn done(&self, task: &Task) -> i64 {
        match task {
            Task { taken: true, .. } => task.need,
            Task { missed: true, .. } => 0, // the counter keeps growing, and what it was can no longer be known
            _ => (self.total(task.kind) - task.from).clamp(0, task.need),
        }
    }

    // --- storage and totem ---
    pub fn cell_count(&self) -> i64 {
        totem::STORAGE + self.cells
    }
    pub fn totem_spec(&self) -> totem::Totem {
        totem::totem(self.totem.level)
    }
    /// Gems in the totem sockets. The last one inserted comes last: it sets the colour of the reward.
    pub fn socket_gems(&self) -> impl Iterator<Item = &Gem> {
        let cells = self.cell_count();
        self.gems.iter().filter(move |gem| gem.slot >= cells)
    }
    pub fn free_slot(&self, slots: std::ops::Range<i64>) -> Option<i64> {
        slots.into_iter().find(|slot| !self.gems.iter().any(|gem| gem.slot == *slot))
    }
    pub fn free_cell(&self) -> Option<i64> {
        self.free_slot(0..self.cell_count())
    }
    pub fn free_socket(&self) -> Option<i64> {
        self.free_slot(self.cell_count()..self.cell_count() + self.totem_spec().sockets)
    }

    // --- what accumulates --
    pub fn castle_level(&self, id: &str) -> i64 {
        self.castle.get(id).copied().unwrap_or(0)
    }
    pub fn castle_value(&self, id: &str) -> i64 {
        castle::value(id, self.castle_level(id)) as i64
    }
    /// Whether the Tree skill triggered this time.
    pub fn lucky(&self, id: &str) -> bool {
        luck::chance(castle::value(id, self.castle_level(id)) / 100.0)
    }
    /// How many times more lock picks with a "Lock Breaker Card". Of two cards the better one applies.
    fn picks_times(&self) -> i64 {
        self.cards.keys().filter_map(|id| cards::card(id)).map(|card| card.times).max().unwrap_or(1)
    }
    /// Limit of lock picks that accumulate on their own.
    pub fn picks_most(&self) -> i64 {
        self.castle_value(castle::PICKS_MOST) * self.picks_times()
    }
    /// How many lock picks are added per hour.
    pub fn picks_speed(&self) -> i64 {
        self.castle_value(castle::PICKS_SPEED) * self.picks_times()
    }
    fn picks_at(&self, moment: f64) -> f64 {
        let grown = self.lock_picks.left + self.picks_speed() as f64 * (moment - self.lock_picks.at).max(0.0) / 3600.0;
        grown.min(self.picks_most() as f64)
    }
    /// Lock picks that have accumulated on their own.
    pub fn grown_picks(&self) -> f64 {
        self.picks_at(now())
    }
    /// Speed and limit change at this moment. What does not fit into the new limit goes on top of it.
    pub fn settle_picks(&mut self, moment: f64, change: impl FnOnce(&mut Account)) {
        let grown = self.picks_at(moment);
        change(self);
        let left = grown.min(self.picks_most() as f64);
        self.spare_picks += (grown - left) as i64;
        self.lock_picks = Stock { left, at: moment };
    }
    pub fn picks(&self) -> i64 {
        self.grown_picks() as i64 + self.spare_picks
    }
    /// A gift first fills up the stock, the rest goes on top of it.
    pub fn add_picks(&mut self, count: i64) {
        let (grown, most) = (self.grown_picks(), self.picks_most() as f64);
        let left = (grown + count as f64).min(most);
        self.spare_picks += count + grown as i64 - left as i64;
        self.lock_picks = Stock { left, at: now() };
    }
    /// Those above the stock are spent first.
    pub fn spend_picks(&mut self, count: i64) {
        let spare = self.spare_picks.min(count);
        self.spare_picks -= spare;
        self.lock_picks = Stock { left: (self.grown_picks() - (count - spare) as f64).max(0.0), at: now() };
    }
    pub fn set_picks(&mut self, count: i64) {
        (self.lock_picks, self.spare_picks) = (Stock { left: 0.0, at: now() }, 0);
        self.add_picks(count);
    }
    pub fn fill_picks(&mut self) {
        self.lock_picks = Stock { left: self.picks_most() as f64, at: now() };
    }
    pub fn mine_gold(&self) -> f64 {
        // "Mines are overcharged!": these hours count double
        let rush = self.rush.as_ref().filter(|slot| rush::named(&slot.what).is_some_and(|spec| spec.rush == Rush::Mine)).map_or(0.0, |slot| (slot.ends.min(now()) - slot.starts.max(self.mine.at)).max(0.0));
        let time = (now() - self.mine.at).max(0.0) + rush * (MORE - 1) as f64;
        let grown = self.mine.left + self.castle_value(castle::MINE_SPEED) as f64 * time / 3600.0;
        grown.min(self.castle_value(castle::MINE_SIZE) as f64)
    }
    /// Before changing speed or limit: up to this moment the mine and the lock picks accumulated the old way.
    pub fn settle_stocks(&mut self) {
        (self.mine, self.lock_picks) = (Stock { left: self.mine_gold(), at: now() }, Stock { left: self.grown_picks(), at: now() });
    }

    /// Takes `amount`, if there is that much.
    pub fn pay_orbs(&mut self, amount: i64) -> bool {
        let enough = self.orbs >= amount;
        self.orbs -= if enough { amount } else { 0 };
        enough
    }
    pub fn pay_tears(&mut self, amount: i64) -> bool {
        let enough = self.tears >= amount;
        self.tears -= if enough { amount } else { 0 };
        enough
    }
    pub fn pay_gold(&mut self, amount: i64) -> bool {
        let enough = self.gold >= amount;
        if enough {
            self.gold -= amount;
            self.count("gold spent", amount);
        }
        enough
    }

    pub fn pay(&mut self, cost: Cost) -> bool {
        match cost {
            Cost::Gold(gold) => self.pay_gold(gold),
            Cost::Orbs(orbs) => self.pay_orbs(orbs),
            Cost::Tears(tears) => self.pay_tears(tears),
            Cost::Emeralds(emeralds) => {
                let enough = self.emeralds >= emeralds;
                self.emeralds -= if enough { emeralds } else { 0 };
                enough
            }
            Cost::Artifact(kind, count) => {
                let stock = self.artifacts.entry(kind).or_default();
                let enough = *stock >= count;
                *stock -= if enough { count } else { 0 };
                enough
            }
        }
    }

    pub fn parcel(&mut self, id: impl Into<String>, what: What) {
        self.parcels.push(Parcel { id: id.into(), what });
    }

    pub fn learned(&self, lesson: i64) -> bool {
        self.tutorial.contains(&lesson)
    }

    /// A new person. The tutorial is still ahead.
    pub fn person(id: Id, name: &str) -> Account {
        let name = if name.is_empty() { rules::START_NAME } else { name };
        let start = Account::default();
        let (picks, mine) = (Stock { at: now(), ..start.lock_picks.clone() }, Stock { at: now(), ..start.mine.clone() });
        Account { id, code: luck::code(), name: name.into(), secret: luck::token(16), created: now(), seen: now(), lock_picks: picks, mine, ..start }
    }
}
