# What is made up on the server

The server takes rules and numbers from the recording of the game ([original.md](original.md)), the wiki ([wiki.md](wiki.md)), videos ([numbers.md](numbers.md), [events.md](events.md)) and the publisher's help ([leagues.md](leagues.md),
[calendar.md](calendar.md), [random_traps.md](random_traps.md), [exchange.md](exchange.md)). Listed here is what none of them has: these numbers were chosen by us, and the real ones, if found, should replace them.
The numbers themselves are in `server/src/rules`, the file is named in parentheses.

## Instead of money and ads
| What | In the original | Here |
|---|---|---|
| Architect, 30 days (`architect.rs`) | 9.99 dollars | 300 orbs |
| Lock Breaker Cards, 30 days (`cards.rs`) | money | Silver 250, Gold 1000 orbs |
| Doors of six skins (`skins.rs`) | money | 700, 1500, 1500, 3000, 3000 and 7500 orbs: that many were given for the same money |
| Suns (`shop.rs`) | money and events | 300 for 60 orbs, 1000 and one Supersun for 200 |
| Event stickers (`stickers.rs`) | money or a draw | 500 orbs |
| Personal Craze Pass (`rare/craze.rs`) | money | 500 orbs |
| Trap costumes (`trap_costumes.rs`) | price not found | 500 orbs each |
| Video in big events (`events/mod.rs`) | ad | 10 orbs |
| Calling a god ahead of time (`blessings.rs`) | ad | 10 orbs |

## Raid and home
- The server picks the rival out of the 40 closest by rating, more often from those who have a ritual running (`raid.rs`).
- Finds in a false keyhole: a potion in 5% of cases, 1 orb in 4%, 3 orbs in 1% (`raid.rs`).
- A gem is obtained with a chance of no more than 95%: the sources have no limit (`raid.rs`).
- After leaving the game the home is not touched for 3 minutes. The publisher only says it is the first few minutes (`raid.rs`).
- Which gems the fourth to seventh totems accept and how many teeth they have: the first three have 3, 5 and 7, as on the screenshots, after that also 7 (`totem.rs`).
- The ready-made sets have no three identical traps. They are chosen so that each one gets in the thief's way. Over time every bot gets a layout of its own (`designer.rs`).
- The letter saying the dungeon was reset: the game has no such badge, its ordinary letter and the title "Attention" are used, and the text is ours (`designer.rs`).
- The homes: the rooms were drawn and the traps placed by the `homes` program (`content/homes.json`), and so were the home a newcomer starts with, the lesson rivals (`content/lessons.json`) and the single levels (`content/levels.json`). The layouts of the original are not here. Your own tables go into `data/content` and are read instead of these.
- The first home is drawn from three and the second from two, with equal chances. The other homes are any.
- Everything about bots: how many there are, how often they raid, how well they play (`bots.rs`), with what chance they notice the owner's route and an easy detour (`sim/src/ideas.rs`).

Rules that are not in the sources:
- A shield is given after a failed attack too: the server owner asked for this, the help speaks only of a successful one.
- The storage is full and a gem drops: it goes into an empty totem socket, and if that is taken too, the weakest gem is sold. This is also the owner's request.
- Winning the roulette after misses does not take away what the misses added to the ritual.

## Leagues
- A table with only bots may have fewer than 25 places. Then the place is counted as if the table were full: a lone bot comes out average, not first (`game/league.rs`).
- How much the goals vary (10%), the rating of table neighbours and that above the ninth league they get 1.15 times stronger with each league (`league.rs`).

## Treasure Hall and spells
- How many emeralds a ritual gives, apart from the limit of 175; the price of sealing (three times higher); after how much rating an artifact is given (`hall.rs`).
- The rarity of unique gems, except the ten named on the wiki.
- The strength and price of "Potion Thief" and "Master Miner", how long before the end a temporary spell can be bought again (`spells.rs`).
- Boosting a fully learned spell: 500 emeralds and one unique gem of each kind, for a day and a fifth stronger. The original had it, but the numbers are nowhere; a day and 20% are as
  for the Gem Wizard spells in the game's own texts (`spells.rs`).

## Every day
- Daily rewards: chest growth with level and doubling in 5% of cases (`daily.rs`).
- Daily quests: how much of what is asked, in part (`quests.rs`). Maze: from which level it is bigger and what level the traps in it are (`maze.rs`).
- Wheel: prizes, chances, two more attempts for 10 and 20 orbs (`spinner.rs`).
- Bazaar: chances and quantities, except those named on the wiki (`bazaar.rs`).
- Star Master: sector chances (6 : 3 : 1) and everything between levels 10 and 45 (`stars.rs`).
- Shop: a daily gift of 5 orbs, gold, potion of the day, a special outfit for 2999 orbs, lock pick growth from level 11 to 45 (`shop.rs`). The discounts of the day are from videos, but go in a cycle.
- The platform outfit ("Greendroid") arrives at the first login after the outfit lesson. It is not in the tutorial recording, and the game's text says it can be put on in the Outfits tab; the exact moment is unknown.
- Friends: 50 friends, a token once a day, as a gift 10 orbs and gold by level (`friends.rs`).

## Blessings, races, secret socket
- Blessings: 25 minutes of rest after helping (`blessings.rs`).
- Races: the goals "give experience to the guild" (20 for each thief level plus 200) and "retrieve gems for allies" (two). How much is needed in the others, except stars and gems, how many tokens per deed, prize growth after level 9, 15 minutes for other people to join a race (`race.rs`).
- Secret socket: opening for 100 orbs, each failure raises the chance by 5% (`secret.rs`).

## Pass and Contracts
- Pass: 40 milestones, the rewards after the tenth, their growth with thief level, one day for the last boost step (`pass.rs`).
- Contracts: all tasks, tokens, milestones and rewards, start from level 7 (`contracts.rs`). Only the window is known from the game.

## Guilds
- The chance of being asked for something rare after a contribution; how many gems are needed for Honor at 11 and 12 times more; arena rewards, except the two visible on screenshots; one guild for each Crown Arena medal (the game draws thrones for all three); what is in the chest of each kind of arena (`guild.rs`).
- Orbs for 5 Honor reappear in the Armory after 2 days.
- Which Armory items unlock at levels 1, 5 and from 20: the wiki only has their count.
- How much experience a guild keeps when it drops a level: for levels after 40 experience drains by itself, per the wiki.

## Big events
- Reward growth with thief level, the length of the far stages of the bar, prizes of the middle championship groups, places as shares of participants: the original has thousands of thieves in a group, we have dozens (`events/mod.rs`).
- Tickets in another player's chest: in 30% of raids, from one to three.
- Living Totem: the dungeons after the first ones, which are visible in videos. Joe's Game: the last level. Unique gems in the prizes of the Totem, the Catacombs and the vault.
- Catacombs: rooms, trap strength, saw speed, shares of skulls, what drops from chests.
- Mystic Realm: the maps (the game's three bosses take turns on them), how many samples are on them, what the traps hit with.
- Vault: all chances, both of the hidden floor and of doubling.

## Postcard festival
- Holiday dates, except the winter one: it ends on January 3, as this year. Winter from December 19, Love Anniversary February 7-16, Birthday February 19-28, Solstice from June 19 to July 4 (`feast.rs`).
- Which souvenir pays for what, postcard prices (25, 60, 120, one free), rewards for them, 5 souvenirs to the home owner, a day in another player's home.
- Where to get souvenirs: 40 a day free, 200 for 60 orbs, 15 for a mark on the big event bar. The contents and prices of gifts, the holiday outfit for 100.
- Which postcards belong to which holiday and which of them are rare: judged from the drawings.

## Weekend events
- They take turns on Saturdays, 48 hours where the game says it is for a short time (`rush.rs`).
- A 10% discount on traps, upgrades and magic items. 50% on Lock Breaker Cards is taken from another promotion of the game, version 2.56.
- Three stars instead of five, twice as many tickets and Maze rewards, a special item in half of the Bazaar places.

## Rare events and the tournament
- Dates ([calendar.md](calendar.md)).
- Gold Fever: expensive gems in 75% of homes, the shares of their kinds, rating for levels, except 26 and 45 (`rare/fever.rs`).
- Craze: from which milestone the step is bigger, unique gems instead of magic orbs (`rare/craze.rs`).
- Tournament: prizes of the middle groups and the consolation prize, places as shares of participants (`tournament.rs`).
