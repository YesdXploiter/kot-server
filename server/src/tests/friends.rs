//! Friends.

use super::*;

#[test]
fn friends_do_not_rob_each_other() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    let (a, b) = (ann.id.clone(), bob.id.clone());
    ann.off(&mut world);
    let why = |world: &World| world.refusal(&world.accounts[&a], &world.accounts[&b]);
    friends_of(&mut ann, &mut world, 2, &b);
    ann.off(&mut world);
    assert_eq!(why(&world), None); // an invitation is not enough
    friends_of(&mut bob, &mut world, 4, &a);
    assert_eq!(why(&world), Some(raids::FRIENDS));
}

#[test]
fn friends_are_found_by_id_and_exchange_tokens_for_a_gift() {
    let mut world = world(0);
    let (mut ann, mut bob) = (Phone::grown(&mut world, "Ann", 2, &[500, 400]), Phone::grown(&mut world, "Bob", 2, &[]));
    let (a, b) = (ann.id.clone(), bob.id.clone());
    let find = |phone: &mut Phone, world: &mut World, id: &str| phone.ask(world, 213, 104, msg! { 1 => id }).sub(fields::PLAYER).text(2).to_owned();
    let code = bob.login(&mut world).sub(5).text(52).to_owned(); // what Bob sees in the settings
    assert!(code.len() == 9 && code.starts_with('#'), "{code}");
    for typed in [code.clone(), code[1..].to_lowercase(), format!(" {code} ")] {
        assert_eq!(find(&mut ann, &mut world, &typed), "Bob");
    }
    assert_eq!((find(&mut ann, &mut world, "#777"), find(&mut ann, &mut world, "")), (String::new(), String::new()));
    assert_eq!(friends_of(&mut ann, &mut world, 2, "777").0, 2); // no such player
    assert_eq!(friends_of(&mut ann, &mut world, 2, &a).0, 2); // one cannot invite oneself
    assert_eq!(friends_of(&mut ann, &mut world, 2, &code).1, [(b.clone(), 2)]); // by "Player ID"
    assert_eq!(friends_of(&mut bob, &mut world, 1, "").1, [(a.clone(), 3)]);
    assert_eq!(friends_of(&mut bob, &mut world, 5, &a).1, []); // declined
    assert_eq!(friends_of(&mut ann, &mut world, 1, "").1, []);
    friends_of(&mut ann, &mut world, 2, &b);
    assert_eq!(friends_of(&mut bob, &mut world, 4, &a).1, [(a.clone(), 1)]);
    // A token once a day: a second time in a row changes nothing
    for day in 0..10 {
        clock::at(now() + f64::from(day) * (DAY + 60.0), || {
            for phone in [&mut ann, &mut bob] {
                phone.login(&mut world);
                (0..2).for_each(|_| drop(friends_of(phone, &mut world, 6, "")));
            }
        });
    }
    let list = friends_of(&mut bob, &mut world, 1, "").2;
    assert_eq!((list.sub(4).int(2), list.sub(4).int(3)), (Some(0), Some(10)));
    let gift = list.msgs(5).next().expect("gift").clone();
    assert_eq!(gift.int(2), Some(110));
    let (gold, orbs) = (bob.me(&mut world).gold, bob.me(&mut world).orbs);
    bob.ask(&mut world, 39, 41, msg! { 1 => gift.text(1) });
    assert!(bob.me(&mut world).gold > gold && bob.me(&mut world).orbs > orbs);
    assert_eq!(friends_of(&mut bob, &mut world, 1, "").2.msgs(5).count(), 0);
    assert_eq!(ann.me(&mut world).tokens, 9); // Bob's last token is still waiting for her
    friends_of(&mut ann, &mut world, 5, &b);
    assert!(friends_of(&mut bob, &mut world, 1, "").1.is_empty());
}
