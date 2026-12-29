//! Login, connection and writing to disk.

use super::*;

#[test]
fn numbers_and_text_survive_the_wire() {
    world(0);
    let message = msg! { 1 => 12, 2 => "Thief", 3 => "device", 5 => 7 };
    assert_eq!(proto::decode("Request", &proto::encode("Request", &message).unwrap()).unwrap(), message);
    assert!(proto::decode("Request", &[8]).is_err());
    assert!(proto::encode("Request", &msg! { 9999 => 1 }).is_err());
}

#[test]
fn new_phone_gets_its_own_account_and_others_cannot_use_it() {
    let mut world = world(0);
    let (mut ann, bob) = (Phone::new(&mut world, "Ann"), Phone::new(&mut world, "Bob"));
    assert_ne!(ann.id, bob.id);
    assert_eq!(ann.login(&mut world).sub(5).text(2), "Ann");
    ann.secret = bob.secret;
    assert_eq!(ann.login(&mut world).sub(fields::ERROR).text(2), "wrong signature");
}

#[test]
fn the_very_first_answer_is_in_the_language_of_the_phone() {
    let mut world = world(0);
    let mut ann = Phone::new(&mut world, "Ann");
    ann.ask(&mut world, 9, 15, msg! { 3 => "ru" });
    assert_eq!(ann.visitor.language, "ru");
    ann.visitor = Visitor::default(); // connected again, and asks for the settings before logging in
    ann.ask(&mut world, 14, 9, Msg::default());
    assert_eq!(ann.visitor.language, "ru");
}

#[test]
fn the_games_own_code_is_not_offered_what_breaks_it() {
    let mut world = world(0);
    let mut ann = Phone::grown(&mut world, "Ann", 3, &[]);
    let mut offered = |stock| {
        ann.visitor.stock = stock;
        let config = ann.ask(&mut world, 14, 9, Msg::default()).sub(fields::CONFIG).clone();
        let skins = ann.ask(&mut world, 168, 125, msg! { 1 => 1 }).sub(fields::SKINS).msgs(2).count();
        let me = ann.login(&mut world);
        ([config.sub(184).int(1) > Some(0), config.sub(188).flag(1)], skins, me.sub(5).flag(115))
    };
    let ((fixed, all, tab), (own, fewer, hidden)) = (offered(false), offered(true)); // Architect and cards, skins, "Subscriptions"
    assert_eq!((fixed, own, tab, hidden), ([true; 2], [false; 2], true, false));
    assert!(fewer > 0 && fewer < all, "skins with a door are for sale: {fewer} of {all}");
}

#[test]
fn an_account_deleted_in_the_game_is_gone_for_good() {
    let mut world = world(0);
    let (mut ann, bob) = (Phone::grown(&mut world, "Ann", 3, &[500]), Phone::new(&mut world, "Bob"));
    ann.ask(&mut world, 195, 104, msg! { 1 => &bob.id });
    assert!(world.accounts.contains_key(&ann.id) && world.accounts.contains_key(&bob.id), "someone else's account can't be deleted this way");
    ann.ask(&mut world, 195, 104, msg! { 1 => &ann.id.clone() });
    assert!(!world.accounts.contains_key(&ann.id) && world.tables.values().all(|table| !table.members.contains(&ann.id)));
    assert_eq!(ann.login(&mut world).sub(fields::LOGIN).int(1), Some(2), "there is no such player any more");
    let mut empty = Phone { id: String::new(), secret: String::new(), visitor: Visitor::default() };
    assert!(!empty.ask(&mut world, 66, 9, Msg::default()).has(fields::ERROR), "a game without an account checks the connection");
    assert_ne!(Phone::new(&mut world, "Ann").id, ann.id, "nobody else gets this number");
}

#[test]
fn broken_step_leaves_the_account_as_it_was() {
    let mut world = world(3);
    Phone::new(&mut world, "Thief");
    bots::advance(&mut world, now());
    let id = world.bots().next().unwrap().id.clone();
    let before = world.accounts[&id].clone();
    let broken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| world.with(&id, |_, bot| {
        bot.gold = -5;
        panic!("on purpose");
    })));
    assert!(broken.is_err());
    assert_eq!(world.accounts[&id], before);
    world.visits.clear();
    bots::plan_lost(&mut world, now());
    assert_eq!(world.visits.len(), world.bots().count());
}

#[test]
fn game_that_said_goodbye_is_offline_and_left_alone_for_a_while() {
    let mut world = world(0);
    let (mut victim, thief) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    victim.login(&mut world);
    let request = proto::encode("Request", &msg! { 1 => 10, 2 => &victim.id, 3 => "phone", 5 => 1 }).unwrap();
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(victim.secret.as_bytes()).unwrap();
    mac.update(&request);
    let done = answer(&mut world, &[request, mac.finalize().into_bytes().to_vec()].concat(), &mut victim.visitor).unwrap();
    assert!(!done.inside);
    victim.off(&mut world);
    victim.me(&mut world).seen = now();
    let refusal = |world: &World| world.refusal(&world.accounts[&victim.id], &world.accounts[&thief.id]);
    assert_eq!(refusal(&world), Some(raids::ONLINE));
    clock::at(now() + raids::JUST_LEFT + 1.0, || assert_eq!(refusal(&world), None));
}
