# Private server for King of Thieves 2.85

[![build](https://github.com/YesdXploiter/kot-server/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/YesdXploiter/kot-server/actions/workflows/build.yml) [![release](https://img.shields.io/github/v/release/YesdXploiter/kot-server)](https://github.com/YesdXploiter/kot-server/releases/latest)

A server for the original King of Thieves client, written from scratch in Rust. Raids, rituals, guilds, leagues, events, contracts, mail and chat work, and bots live in the world like ordinary players. It is made for playing at home, alone or with friends.

This is an unofficial fan project. King of Thieves, its name, art and texts belong to Nazara Technologies, which bought the game from its developer, ZeptoLab, in 2025. The project is not connected with either of them.

**Nothing of the game is here**: no APK, library, pictures, sounds, texts or room layouts. You need your own copy of the game, version 2.85 for arm64-v8a. The patcher changes it on your computer. Do not publish the result.

There are no ads and no purchases for real money. What the original sold only for money is either sold for orbs or missing ([invented.md](docs/invented.md)).

![Control panel](docs/panel.jpg)

## Quick start

You need a phone with the game installed and [`adb`](https://developer.android.com/tools/releases/platform-tools). Everything was made and tested on Windows; the code has nothing that ties it to Windows, but nobody has tried other systems yet. The commands are for PowerShell or a Unix shell.

1. Download the archive for Windows from [Releases](https://github.com/YesdXploiter/kot-server/releases) and unpack it. Its programs lie beside the README: write `./patcher` and `./kot` instead of `target/release/patcher` and `target/release/kot` below.

   Or build them yourself with [Rust](https://rustup.rs) 1.95 or newer:

       cargo build --release

2. Make a copy of the game that knows your computer. `192.168.1.10` stands for its address in the home network:

       target/release/patcher --phone --server 192.168.1.10

   The game is taken from the phone, the result is in `apk`. If you have the APK files in a folder, use `--from folder` instead of `--phone`. The patching itself takes a second. The original stays in `data/game/apk`, so when the address changes, `--phone` is not needed again.

3. Put the copy on the phone. It has another signature, so Android will not install it over the game from the store: **remove that one first, and first make sure you can get back into its account**.

       adb install-multiple apk/base.apk apk/split_config.arm64_v8a.apk apk/split_config.xxhdpi.apk

   Name every file that is in `apk`, or let `patcher ... --install` do it. Later copies are installed over this one, and the account stays.

4. Start the server and open the game:

       target/release/kot --lan

   On the first start Windows asks whether to let the program through the firewall: allow it for private networks. Every new phone gets its own account. A hundred bots move in by themselves as soon as the first player gets into a league; more can be added in the panel. The control panel is at http://127.0.0.1:8379/, on this computer only. The server window is a console: `help` lists the commands, `quit` saves everything and stops.

Without `--lan` the server is reachable only over the cable. For that make the copy without `--server` and run after every reconnection:

    adb reverse tcp:8377 tcp:8377
    adb reverse tcp:8378 tcp:8378

`adb reverse tcp:8380 tcp:8380` is needed as well if the copy is a `--stock` one.

## Without changes to the game's code

`patcher --stock` leaves the code of the game as it is and changes only two pieces of data in it: the address and the certificate. `patcher --routed` even keeps the game's own address, and the router (or this server, with `--dns`) leads it to your computer.
A completely untouched copy from the store can't connect: it trusts only the certificate built into it. How it all works, how to set up the redirection and what such copies lack is in [connect.md](docs/connect.md).

## Your own files

These are private: `.gitignore` keeps them out of the repository, leave it that way.

| Folder | What is in it |
|---|---|
| `certs` | the keys the patcher made: of the server and of your copies. If they are lost, every phone needs a new copy, and the accounts on phones start anew |
| `apk` | your copies of the game |
| `data` | accounts, the world, logs |
| `data/game/apk` | the original taken from the phone |
| `data/game/strings.json` | the texts of your copy of the game, taken by the patcher. With them letters, tasks and the panel speak the words of the game, and phones get them in their own language. Without them the server makes do with plain English names |
| `data/game/own.json` | your translations of what the server says on its own: `{"Steal gold from other players.": {"fr": "..."}}`. A phrase with values is written as `Door: %1` |
| `data/game/img`, `data/game/feast` | your own pictures for the panel and the festival instead of `panel/img` and `content/feast`, with the same names |
| `data/content` | your own tables instead of those in `content`, with the same names, for example `homes.json` |

## What is where

| Folder | What is in it |
|---|---|
| `server/src/net` | connections: balancer, game (TLS), HTTP, names |
| `server/src/game` | requests of the game, a file for each side of it: raid, ritual, league... Big events of the week are in `events`, rare ones in `rare`, weekend ones in `rush.rs` |
| `server/src/bots` | bots: their day, raids, population, orders |
| `server/src/control` | the owner of the server: `commands` - commands of the panel and the console, `fields` - what can be changed in an account, `draft.rs` - saving the changes, `state.rs` - data for the panel |
| `server/src/rules` | rules and numbers, events have their own `events` and `rare` here too; big tables are in `content` |
| `server/src/{account,guild,world,store}.rs` | account (its parts are in `account`), guild, world, saving |
| `server/src/texts.rs` | words of the game by their keys |
| `server/src/designer.rs` | places traps: when the owner asks, and in spare time for every bot |
| `server/src/tests` | checks of the server, a file per topic |
| `sim` | physics of dungeons: playing (`player`), rating (`crowd.rs`, `rating.rs`), placing traps (`design.rs`). `sim/src/bin/homes.rs` makes homes, `sim/src/bin/maps.rs` makes event maps |
| `patcher` | makes a copy of the game for your server; `fixes` are its changes to the game's code |
| `content` | tables and the protocol; `homes.json` - homes with two sets of traps, `levels.json` - single levels, `maps.json` - rooms of the Catacombs and maps of the Mystic Realm, `physics.json` - physics the server sends to the game, `feast` - pictures of festival souvenirs. `reload` reads them again on the fly |
| `panel` | the panel page: `index.html`, `css`, `img`, `js`. There is no build step, the server gives the files as they are |
| `tools` | `install.py` puts a new version from `next` in place, `side.py` runs a trial copy next to the live server, `pack.py` makes the archive for a release |
| `docs` | descriptions, below |

| Description | What about |
|---|---|
| [connect.md](docs/connect.md) | how the game finds the server, redirection, kinds of copies |
| [protocol.md](docs/protocol.md) | fields of messages and settings |
| [protocol_events.md](docs/protocol_events.md) | the same for events and tournaments |
| [original.md](docs/original.md) | what the real game shows |
| [wiki.md](docs/wiki.md) | numbers from the fan wikis |
| [numbers.md](docs/numbers.md) | numbers from videos of 2026 |
| [events.md](docs/events.md) | events and tournaments of the original |
| [calendar.md](docs/calendar.md) | what ran when in the original, and here |
| [leagues.md](docs/leagues.md) | leagues: goals, places, rewards, the throne |
| [physics.md](docs/physics.md) | how the thief and the traps move |
| [random_traps.md](docs/random_traps.md) | the "Random Traps" set |
| [exchange.md](docs/exchange.md) | currency exchange and the theft roulette |
| [invented.md](docs/invented.md) | what is made up because no source has it |

## Main rules

- People and bots are the same kind of account; a bot is led by a script (`script` in its file).
- You can attack someone who is not in the game, not under a shield, not a friend, not in your guild and not being robbed right now. A home is locked from the first lock pick, but for no longer than 15 minutes.
- After a raid, even a failed one, the owner gets a shield for 45-68 minutes, after a stolen gem for 4-6 hours. Looking for a rival takes your own shield off.
- A ritual starts only when every socket of the totem is taken. A gem can be stolen only while a ritual is running.
- Everyone sits at a league table. People of one league sit together, bots take the other places; at tables of bots alone the seasons run in the same way.
- An account keeps only those it calls friends itself; friendship is when both do. A gem the owner could not get back can be won back by friends and guild mates, one try each.
- An account has two technical names: the number (`1002`, everything is linked by it) and the "Player ID" (like `#ABCD2345`), which the game shows in the settings and by which friends are found.
- Members, roles, contributions and chat are kept by the guild; an account has only Honor, and it burns when the member leaves.
- A guild battle runs for everyone at once, 3 days; the one whose rating grew more wins. 10 battles make an arena season.
- A bot has a skill, its own ceiling, a spread from level to level and strength. It learns and gets tired while playing and rests while offline (`bots/strength.rs`). It rebuilds a home that is too weak for it once it beats it.
- At a hard jump a bot starts tapping too much from the strain: more often when it is weak or tired and the window is narrow. A jump that works only at the right moment also has to be guessed by eye (`sim/src/player.rs`).
- Experience crystals are not kept in homes: the server puts them on the owner's way when a thief comes.
- A letter opens as a window as soon as the player is home and is not kept. News is the same for everyone and stays until the owner of the server removes it.
- Lock picks refill only up to the limit; gifted ones are kept apart and spent first.
- Rating is the sum of the gems. It and everything else that is counted from something can't be changed directly.
- A change from the panel is written at once and disconnects the player. If the player has changed the same thing meanwhile, the account is frozen until the owner of the server decides; after 5 minutes without a decision everything stays as the player has it (`control/draft.rs`).
- The game disconnects whoever does not touch the screen for 2 minutes.
- Bots live on while the server is off: at the start they catch up. `--still` starts a server where time stands still for them.

## Checks

    cargo test --release

They take a few minutes: they play dungeons and live through two weeks of the world.

A new version is built into `next`, tried on a copy and only then installed: the commands are at the top of `tools/install.py` and `tools/side.py`.

## License

[MIT](LICENSE). It covers what is in this repository, not the game: King of Thieves belongs to Nazara Technologies.
