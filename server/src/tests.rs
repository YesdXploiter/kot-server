//! Tests: the game as the phone sees it (`Phone`) and the long life of the world.

mod clans;
mod events;
mod friends;
mod gems;
mod goals;
mod house;
mod leagues;
mod life;
mod login;
mod newcomers;
mod panel;
mod robbery;
mod trade;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Once;

use hmac::{Hmac, Mac};
use serde_json::{Value, json};

use crate::account::{Account, Blessing, Find, Gem, GemWish, Id, LogEntry, Missions, QuestState, Run, Runner, Solo, Stars, Stock, Suns, Target, Task, Theft, Totem, What, Wish};
use crate::bots::{self, Script, orders::Played, strength};
use crate::clock::{self, DAY, HOUR, now};
use crate::control::draft::{self, Outcome};
use crate::control::{commands, console, grouped};
use crate::designer::{self, Found};
use crate::game::gems::{sell_price, store};
use crate::game::{Visitor, architect, bazaar as goods, castle as builders, league as league_game, answer, answer as fields, skins as dressing, blessings, guild, hall, home, pass, quests, race as race_game, raid, ritual, secret, shop, spells, spinner, theft, traps, user};
use crate::guild::{Cost, Role, Said};
use crate::journal::Journal;
use crate::msg;
use crate::proto::{self, Msg};
use crate::rules::{self, bazaar::{LOTS, Ware}, blessings::{self as spec, GODS, God}, castle, costumes::{self, Way}, dungeon, guild as guilds, hall as halls, league, race::{Goal, Kind}, raid as raids, rules, secret as hidden, skins, solo, spells::{self as magic, Effect}, spinner as wheels, stickers, totem};
use crate::server::Server;
use crate::store::Store;
use crate::world::{Link, World};

fn world(crowd: usize) -> World {
    static READY: Once = Once::new();
    READY.call_once(|| {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        proto::load(&std::fs::read_to_string(content.join("protocol.json")).unwrap()).unwrap();
        rules::load(&content, Path::new("none")).unwrap();
    });
    let mut world = World::default();
    world.crowd = crowd;
    (world.quiet.feast, world.quiet.rush) = (true, true); // so the tests do not depend on the time of year
    world
}

/// Phone: signs requests and keeps the connection until it is switched off.
struct Phone {
    id: Id,
    secret: String,
    visitor: Visitor,
}

impl Phone {
    fn new(world: &mut World, name: &str) -> Phone {
        let mut phone = Phone { id: "0".into(), secret: String::new(), visitor: Visitor::default() };
        let answer = phone.ask(world, 11, 9, msg! { 1 => name });
        (phone.id, phone.secret) = (answer.sub(24).text(1).into(), answer.sub(24).text(2).into());
        phone.login(world);
        phone
    }
    fn ask(&mut self, world: &mut World, kind: i64, field: u32, body: Msg) -> Msg {
        let request = msg! { 1 => kind, 2 => &self.id, 3 => "phone", 5 => 1 }.with(field, body);
        let mut packet = proto::encode("Request", &request).unwrap();
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(self.secret.as_bytes()).unwrap();
        mac.update(&packet);
        packet.extend(mac.finalize().into_bytes());
        let done = answer(world, &packet, &mut self.visitor).unwrap();
        // The game must be able to parse the response: we encode it and read it back
        proto::decode("Response", &proto::encode("Response", &done.response).unwrap()).unwrap()
    }
    fn login(&mut self, world: &mut World) -> Msg {
        let answer = self.ask(world, 9, 15, Msg::default());
        if answer.sub(fields::LOGIN).int(1) == Some(0) {
            world.links.insert(self.id.clone(), vec![Link { number: 1, stream: None }]);
        }
        answer
    }
    /// Left the game, long enough ago for thieves to come.
    fn off(&self, world: &mut World) {
        world.links.remove(&self.id);
        self.me(world).seen = now() - raids::JUST_LEFT;
    }
    fn me<'a>(&self, world: &'a mut World) -> &'a mut Account {
        world.edit(&self.id).unwrap()
    }
    /// Finished the tutorial; gems burn in the totem.
    fn grown(world: &mut World, name: &str, level: i64, values: &[i64]) -> Phone {
        let phone = Phone::new(world, name);
        let me = phone.me(world);
        me.tutorial = (1..40).collect();
        me.totem.level = level;
        me.home = dungeon::random_home(&[]);
        me.seen = now() - raids::JUST_LEFT;
        me.rituals = 9;
        me.gold = 10_000;
        me.gems = values.iter().enumerate().map(|(n, value)| Gem { slot: totem::STORAGE + n as i64, value: *value, colour: 1 }).collect();
        ritual::begin(me);
        phone
    }
    /// A raid on another player: find, start, break in, reach.
    fn rob(&mut self, world: &mut World, house: &str, won: bool) -> Msg {
        world.with(&self.id, |world, me| raid::meet(world, me, house, 0));
        let started = self.ask(world, 12, 13, msg! { 1 => house, 2 => 1 });
        assert!(started.sub(fields::ATTACK).flag(1), "{started:?}");
        self.ask(world, 16, 17, Msg::default());
        let died = msg! { 1 => 8, 2 => 300, 3 => 200, 4 => 1 };
        self.ask(world, 3, 12, msg! { 1 => house, 3 => won, 4 => 1, 5 => 60, 6 => vec![died], 7 => vec![msg! { 1 => vec![10i64, 20, -1], 3 => false },
            msg! { 1 => vec![10i64, 30], 3 => false }] })
    }
}

/// A server in its own temporary folder.
fn server(world: World, name: &str) -> (std::sync::Arc<Server>, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("kot-test-{name}-{}", std::process::id()));
    (Server::new(world, Store::open(&folder).unwrap(), Journal::open(&folder), &folder, &folder), folder)
}

/// Control panel: remembers the marks it has seen and sends them along with an edit.
struct Panel<'a> {
    server: &'a Server,
    account: Id,
    seen: serde_json::Map<String, serde_json::Value>,
}

impl Panel<'_> {
    fn look(&mut self) {
        self.seen = draft::marks(&self.server.world().accounts[&self.account]);
    }
    fn save(&self, set: serde_json::Value, interrupt: bool) -> Outcome {
        let args = json!({"account": self.account, "set": set, "marks": self.seen, "interrupt": interrupt});
        draft::save(self.server, &commands::Args(args.as_object().unwrap().clone()))
    }
}

/// A level ten thief with daily quests, the maze and the Tree unlocked.
fn seeker(world: &mut World) -> Phone {
    let mut phone = Phone::grown(world, "Thief", 3, &[500, 400]);
    let me = phone.me(world);
    let done = rules::rules().missions.first.iter().filter(|one| !["level", "mazes"].contains(&one.count.as_str())).map(|one| (one.id.clone(), 1)).collect();
    (me.level, me.missions) = (9, Some(Missions { done, ..Missions::default() }));
    assert_eq!(phone.login(world).sub(fields::USER).msgs(81).count(), 0, "there are no quests before level ten");
    phone.me(world).level = 10;
    phone
}

/// The friends window: who is in the list with what kind of relation.
fn friends_of(phone: &mut Phone, world: &mut World, action: i64, id: &str) -> (i64, Vec<(String, i64)>, Msg) {
    let answer = phone.ask(world, 212, 154, msg! { 1 => action, 4 => id }).sub(fields::FRIENDS).clone();
    let rows = answer.msgs(1).map(|row| (row.sub(1).sub(1).text(1).to_owned(), row.int(6).unwrap())).collect();
    (answer.int(2).unwrap(), rows, answer)
}

/// A thief who already has guilds unlocked, with gold to create one.
fn guildsman(world: &mut World, name: &str, values: &[i64]) -> Phone {
    let phone = Phone::grown(world, name, 4, values);
    let me = phone.me(world);
    me.gold = 300_000;
    me.league = Some(crate::account::League { number: 2, season: 1, started: now(), ends: now() + 30.0 * DAY, from: 0, last: Some(1), table: None });
    phone
}
