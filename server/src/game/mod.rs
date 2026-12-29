//! Client requests. Each file is one side of the game: at the top what both bots and commands call, at the bottom the replies to the phone.

pub mod architect;
pub mod bazaar;
pub mod blessings;
pub mod card;
pub mod cards;
pub mod castle;
pub mod contracts;
pub mod costumes;
pub mod daily;
pub mod events;
pub mod feast;
pub mod friends;
pub mod gems;
pub mod guild;
pub mod hall;
pub mod home;
pub mod league;
pub mod log;
pub mod login;
pub mod maze;
pub mod mines;
pub mod missions;
pub mod news;
pub mod pass;
pub mod promo;
pub mod quests;
pub mod race;
pub mod rare;
pub mod rush;
pub mod raid;
pub mod random_traps;
pub mod reports;
pub mod ritual;
pub mod secret;
pub mod shop;
pub mod skins;
pub mod solo;
pub mod spells;
pub mod spinner;
pub mod stars;
pub mod stickers;
pub mod theft;
pub mod throne;
pub mod top;
pub mod tournament;
pub mod trap_costumes;
pub mod traps;
pub mod user;

use crate::account::Account;
use crate::clock::now;
use crate::msg;
use crate::proto::{self, Msg, protocol};
use crate::rules::rules;
use crate::world::World;

/// Fields of the common reply.
pub mod answer {
    /// "The player has something new": on seeing this at home, the client asks for a fresh player record itself.
    pub const FRESH: u32 = 2;
    pub const OK: u32 = 3;
    pub const ERROR: u32 = 4;
    pub const USER: u32 = 5;
    pub const LOGIN: u32 = 6;
    pub const RIVAL: u32 = 8;
    pub const NEW_RAIDS: u32 = 9;
    pub const ATTACK: u32 = 10;
    pub const CONFIG: u32 = 11;
    pub const RAID_RESULT: u32 = 13;
    pub const MY_DUNGEON: u32 = 16;
    pub const GUILD_MEMBERS: u32 = 20;
    pub const GUILDS_TOP: u32 = 21;
    pub const GUILD_BATTLE: u32 = 22;
    pub const LOG: u32 = 17;
    pub const REPLAY: u32 = 18;
    pub const RITUAL: u32 = 19;
    pub const REGISTER: u32 = 24;
    pub const LEAGUE: u32 = 27;
    pub const GUILDS_ADVISED: u32 = 29;
    pub const MY_GUILD: u32 = 31;
    pub const GUILD_MANAGED: u32 = 32;
    pub const HELP: u32 = 36;
    pub const CLAIM: u32 = 37;
    pub const CHAT: u32 = 38;
    pub const GUILDS_FOUND: u32 = 39;
    pub const TOURNAMENT: u32 = 40;
    pub const ATTEMPT: u32 = 41;
    pub const NEWS: u32 = 45;
    pub const NEWS_COUNT: u32 = 46;
    pub const ARTIFACT: u32 = 47;
    pub const REPORTED: u32 = 48;
    pub const MAZE: u32 = 48;
    pub const MAZE_SPIN: u32 = 49;
    pub const CARD: u32 = 50;
    pub const TOP: u32 = 51;
    pub const STORE: u32 = 53;
    pub const ARENA: u32 = 55;
    pub const ARENA_CHESTS: u32 = 58;
    pub const DAILY: u32 = 60;
    pub const SLOTS: u32 = 64;
    pub const DUNGEON_SAVED: u32 = 66;
    pub const ARSENAL: u32 = 67;
    pub const SPARKS: u32 = 62;
    pub const SPELLS: u32 = 63;
    pub const TOWER: u32 = 71;
    pub const TOWER_CHAMPIONSHIP: u32 = 74;
    pub const VAULT: u32 = 72;
    pub const CATACOMBS: u32 = 78;
    pub const FEVER: u32 = 80;
    pub const PROMO: u32 = 82;
    pub const JOE: u32 = 90;
    pub const JOE_CARD: u32 = 91;
    pub const JOE_EXIT: u32 = 92;
    pub const JOE_REVIVED: u32 = 94;
    pub const JOE_SKILL: u32 = 96;
    pub const CHAMPIONSHIP: u32 = 99;
    pub const REALM: u32 = 101;
    pub const CRAZE: u32 = 105;
    pub const CRAZE_MEMBERS: u32 = 106;
    pub const POSTCARDS: u32 = 108;
    pub const PARCELS: u32 = 68;
    pub const GUILD_GIVEN: u32 = 69;
    pub const BAZAAR: u32 = 81;
    pub const CHAMPIONS: u32 = 83;
    pub const GUILD_CARDS: u32 = 84;
    pub const STICKERS: u32 = 88;
    pub const SKINS: u32 = 89;
    pub const GHOST: u32 = 95;
    pub const DELETED: u32 = 96;
    pub const SECRET: u32 = 98;
    pub const TOTEM: u32 = 107;
    pub const OFFER: u32 = 110;
    pub const RACE: u32 = 111;
    pub const PASS: u32 = 113;
    pub const BLESSINGS: u32 = 114;
    pub const FRIENDS: u32 = 115;
    pub const PLAYER: u32 = 116;
    pub const SPINNER: u32 = 117;
    pub const CONTRACTS: u32 = 118;
    /// Replies that contain the whole player record.
    pub const WITH_USER: [u32; 6] = [USER, CLAIM, DUNGEON_SAVED, ARENA_CHESTS, GUILD_GIVEN, SECRET];
}

pub const BEAT: i64 = 8;
pub const LOGIN: i64 = 9;
/// The game closed itself, for example after two minutes without touches. It does not drop the connection when doing so.
const BYE: i64 = 10;
const REGISTER: i64 = 11;
const DELETE: i64 = 195; // "Delete account" in the settings: 104 {1 id}
const CONFIG: i64 = 14;
const REFRESH: i64 = 38;
/// After a trip to retrieve a gem the client returns to the log but does not re-request it itself: with these replies we send both, defence and
/// help.
const BACK_TO_LOG: [i64; 2] = [4, 71];
const OFFER_TRIGGER: i64 = 200; // only this request needs a reply in field 110, it was attributed to the others by mistake
const SET_NAME: u32 = 46; // request field with the new name

type Handler = fn(&mut World, &mut Account, &Msg) -> Msg;

fn handler(kind: i64) -> Option<Handler> {
    Some(match kind {
        1 => mines::collect_gold,
        2 => solo::result,
        3 => raid::result,
        4 => theft::result,
        5 => log::new_raids,
        6 => raid::find,
        BEAT => |_, _, _| ok(),
        LOGIN => login::login,
        12 => raid::start,
        13 => home::save,
        15 => home::collect_skulls,
        16 => raid::pick_spent,
        17 => raid::walk_away,
        18 => home::show,
        20 => throne::buy_missing,
        21 => raid::refill,
        22 => solo::open,
        24 => log::replay,
        25 => log::show,
        26 => log::revenge,
        27 => raid::buy_potion,
        28 => home::sketch,
        29 => castle::upgrade,
        30 => home::switch,
        31 => raid::attempt,
        32 => ritual::move_gem,
        33 => guild::search,
        34 => guild::look,
        35 => guild::top,
        36 => league::rival,
        37 => guild::fight,
        REFRESH => user::refresh,
        39 => user::claim,
        40 => gems::sell,
        41 => ritual::start,
        42 => mines::collect,
        43 => ritual::speed_up,
        44 => castle::speed_up,
        45 => missions::collect,
        47 => login::save_tutorial,
        48 => throne::buy_artifact,
        50 => theft::lesson,
        51 => raid::walk_out,
        52 => guild::create,
        53 => guild::update,
        54 => league::show,
        55 => mines::speed_up,
        56 => gems::buy_cell,
        57 => traps::upgrade,
        58 => traps::speed_up,
        61 => throne::spin,
        62 => throne::craft,
        63 => throne::close_wheel,
        65 => guild::advise,
        67 => guild::show,
        68 => card::inspect,
        69 => guild::manage,
        71 => friends::help,
        72 => login::save_preference,
        73 => theft::open,
        75 => guild::write,
        76 => guild::read,
        77 => reports::report,
        80 => hall::save,
        82 => costumes::select,
        83 => costumes::buy,
        84 => costumes::load_machine,
        85 => costumes::run_machine,
        86 => costumes::unload_machine,
        87 => costumes::empty_machine,
        91 => quests::buy,
        92 => quests::seen,
        93 => mines::collect_all,
        78 => tournament::show,
        81 => league::show_kings,
        94 => maze::start,
        95 => maze::result,
        96 => maze::respin,
        97 => maze::collect,
        98 => news::list,
        99 => news::count,
        100 => card::show,
        101 => top::show,
        105 => ritual::restore_totem,
        106 => home::skip_next,
        108 => guild::arena,
        110 => guild::champions,
        111 => guild::chests,
        112 => hall::open_common,
        113..=115 => spells::buy, // learn or upgrade, boost, buy for a day
        118 => hall::buy,
        119 => hall::open_perfect,
        121 => daily::take,
        122 => random_traps::ask_spin,
        123 => random_traps::ask_build,
        126 => guild::arsenal,
        127 => guild::buy,
        128 => guild::give,
        134 => events::vault::turn,
        131 => events::tower::bar,
        132 => events::tower::turn,
        139 => events::tower_champions,
        141 => events::maze::bar,
        142 => events::maze::turn,
        149 => rare::fever::turn,
        133 | 135 | 143 | 171 => events::take_gift,
        138 | 199 => shop::buy, // for orbs and for festival souvenirs
        181 => events::champions,
        150 => bazaar::change,
        151 => promo::ask,
        152 => guild::replace_card,
        153 => guild::show_cards,
        166 => stickers::change,
        168 => skins::change,
        169 => events::joe::pick,
        170 => events::joe::use_skill,
        172 => events::joe::exit,
        174 => events::joe::bar,
        175 => events::joe::rise,
        176 => events::joe::look,
        183 => events::realm::turn,
        187 => trap_costumes::change,
        192 => rare::craze::act,
        194 => rare::craze::members,
        177 => raid::call_ghost,
        180 => secret::change,
        196 => stars::turn,
        197 => feast::ask,
        202 => race::ask,
        205 => shop::take_gift,
        209 => pass::ask,
        211 => blessings::ask,
        212 => friends::request,
        213 => friends::search,
        214 => spinner::show,
        215 => spinner::claim,
        216 => |_, _, _| ok(), // the wheel window was closed
        217 => spinner::buy,
        218 => contracts::show,
        219 => contracts::take,
        220 => contracts::take_mark,
        _ => return None,
    })
}

/// Live events: the Pass and the big event of the week.
fn live(world: &World, user: &str) -> Msg {
    let (mut out, me) = (pass::config(), world.accounts.get(user));
    out.0.extend(events::config(world, me).0);
    out.0.extend(rare::config(world, me).0);
    out
}

pub fn ok() -> Msg {
    msg! { answer::OK => Msg::default() }
}

pub fn error(text: &str) -> Msg {
    msg! { answer::ERROR => msg! { 1 => 1, 2 => text } }
}

/// The "Servers are down for maintenance" window with a "Try again" button and a countdown, if the number of seconds left is known.
const MAINTENANCE: i64 = 1000;
fn maintenance(left: f64) -> Msg {
    msg! { answer::ERROR => msg! { 1 => MAINTENANCE, 2 => "maintenance", 3 => (left.max(0.0) * 1000.0) as i64 } }
}

/// Settings of the Architect and the Lock Breaker Cards. Without our fixes the client sells them only for real money.
/// Removed, they go out empty, and the game takes it for a server that does not know them.
const FOR_MONEY: [u32; 2] = [184, 188];

/// What is known about the connection besides the player.
#[derive(Default)]
pub struct Visitor {
    /// The client runs the game's own code, without our fixes (`patcher/fixes/client.s`).
    pub stock: bool,
    /// Language of the phone.
    pub language: String,
    /// The login was answered with "the home is being robbed": until let in, the player does not count as in the game.
    pub refused: bool,
    /// What the client already knows of the things that others change.
    pub known: user::Outside,
}

pub struct Answered {
    pub kind: i64,
    pub user: String,
    pub request: Msg,
    pub response: Msg,
    /// The player has logged in, and the connection is now theirs.
    pub inside: bool,
    pub known: bool,
}

/// Tournaments, events and holidays start and end on their days, and guilds lose XP.
pub fn calendar(world: &mut World) {
    guild::drain(world);
    tournament::turn(world);
    events::turn(world);
    rare::turn(world);
    feast::turn(world);
    rush::turn(world);
}

pub fn answer(world: &mut World, packet: &[u8], visitor: &mut Visitor) -> Result<Answered, String> {
    let split = packet.len().checked_sub(proto::SIGNATURE).ok_or("the packet is shorter than its signature")?;
    let (body, signature) = packet.split_at(split);
    let request = proto::decode("Request", body)?;
    let (kind, user) = (request.int(1).unwrap_or(0), request.text(2).to_owned());
    if let Some(one) = world.accounts.get(&user) {
        visitor.language.clone_from(&one.language);
    }
    let known = handler(kind).is_some() || matches!(kind, REGISTER | CONFIG | DELETE);
    let done = |response, inside| Ok(Answered { kind, user: user.clone(), request: request.clone(), response, inside, known });
    match kind {
        REGISTER => return done(login::register(world, &request), false),
        // The settings are the same for everyone, except for events: they have deadlines
        CONFIG => {
            let mut config = rules().config.clone().with(168, events::maze::physics()).with(172, live(world, &user));
            config.0.extend(rush::config(world).0);
            if visitor.stock {
                FOR_MONEY.iter().for_each(|field| config.remove(*field));
            }
            return done(msg! { answer::CONFIG => config }, false);
        }
        _ => {}
    }
    if let Some(left) = world.closed_for() {
        return done(maintenance(left), false);
    }
    if user.is_empty() {
        return done(ok(), false); // there is no account on the phone: the client only checks the connection before registering
    }
    league::close_due(world);
    guild::close_due(world);
    race::close_due(world);
    calendar(world);
    let Some(one) = world.accounts.get(&user).filter(|one| !one.is_bot()) else {
        return done(if kind == LOGIN && world.gone.contains(&user) { login::unknown() } else { error("unknown user") }, false);
    };
    if !proto::signature_is_good(&one.secret, body, signature) {
        return done(error("wrong signature"), false); // friends play from neighbouring phones: one cannot call oneself by another's name
    }
    // The account is closed: no request is executed, whatever the client sends
    if one.banned {
        return done(if kind == LOGIN { login::banned(one) } else { error("login again") }, false);
    }
    if one.is_frozen() {
        return done(maintenance(one.frozen - now()), false);
    }
    // After this the game starts over by itself, now without an account
    if kind == DELETE && request.sub(104).text(1) == user {
        let name = login::delete(world, &user).map_or(String::new(), |one| one.name);
        world.tell(None, format!("{name}: account {user} was deleted from the game"));
        return done(msg! { answer::DELETED => Msg::default() }, false);
    }
    let edited = one.edited;
    let refused = visitor.refused;
    let response = world.with(&user, |world, me| {
        me.stock = visitor.stock;
        user::settle(world, me);
        if matches!(kind, LOGIN | REFRESH) {
            league::go_through(world, me);
        }
        // After a disconnect the client continues from where it was, without logging in again. If the home was robbed meanwhile or the server owner
        // edited the record, that is not allowed: on the error the client shows "Connection lost" and logs in properly.
        if me.relogin && kind != LOGIN && !refused {
            return None;
        }
        if request.has(SET_NAME) {
            login::rename(me, request.sub(SET_NAME).text(1));
        }
        let mut response = match handler(kind) {
            Some(handle) => handle(world, me, &request),
            None => stub(world, me, kind),
        };
        if BACK_TO_LOG.contains(&kind) {
            response.0.extend(log::show(world, me, &request).0);
            response.0.extend(friends::help(world, me, &request).0);
        }
        let sparks = spells::sparks(me);
        if kind != LOGIN && !sparks.is_empty() {
            response.set(answer::SPARKS, sparks);
        }
        let outside = user::outside(world, me);
        let told = answer::WITH_USER.iter().any(|field| response.has(*field));
        if (!told && outside != visitor.known) || league::is_through(me) {
            response.set(answer::FRESH, true);
        }
        if told {
            visitor.known = outside;
        }
        visitor.language.clone_from(&me.language); // the phone has just told it if this is a login
        Some(response)
    });
    let Some(Some(response)) = response else { return done(if edited { maintenance(0.0) } else { error("login again") }, false) };
    visitor.refused = if kind == LOGIN { response.sub(answer::LOGIN).int(1) == Some(login::ATTACKED) } else { refused };
    let inside = !visitor.refused && kind != BYE;
    done(response, inside)
}

/// The rest: an empty reply of the kind the client expects.
fn stub(world: &World, me: &Account, kind: i64) -> Msg {
    let field = protocol().requests.get(&kind).and_then(|asked| {
        asked.answers.iter().copied().find(|field| *field != answer::OFFER || kind == OFFER_TRIGGER)
    });
    match field.filter(|field| protocol().answers_with_message(*field)) {
        None => ok(),
        Some(answer::USER) => user::fresh(world, me),
        Some(field) => msg! { field => Msg::default() },
    }
}
