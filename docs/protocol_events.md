# Protocol: events

Big weekly events, rare events and tournaments. Common things (player record, parcels, `GameReward`) are in [protocol.md](protocol.md), rules and numbers of the original in [events.md](events.md),
our calendar in [calendar.md](calendar.md). Code: `server/src/game/events`, `game/rare`, `game/tournament.rs`.

This is what our server sends and reads. What else the game can do is listed at the end of each section under "Not used". Ads (request 203 and parcel 104) work nowhere:
all the "for an ad" fields are "no" or 0 with us.

## Common

- **Setting 172**: which events are running: 2 Living Totem, 3 Gold Fever, 4 Vault Heist, 5 Catacombs, 6 Joe's Game, 7 Mystic Realm, 8 color Festival, 10 Guild Craziness,
  11 Pass. The game asks for settings only at login, so when no big event is on we send the next one; for a rare one only the running one.
- **`EventActivity`** {1 enabled, 2 {1 ms until start, 2 ms until end}}. Without field 2 the event counts as finished.
- **`UserInfo.106`**: the player's state in events: 2 Living Totem, 3 vault, 4 Catacombs, 5 Fever, 6 Joe's Game, 8 Mystic Realm, 9 Festival, 10 Craziness. No field means no button at home.
  The numbers do not match the setting numbers.
- **Tickets and points as a reward** (`GameReward`, 2 is the amount):

  | Event | Tickets | Points |
  |---|---|---|
  | Living Totem | amethysts {1 = 11, 11 = 2} | runes {1 = 11, 11 = 1} |
  | Joe's Game | tickets {1 = 24, 19 = 2} | coins {1 = 24, 19 = 1} |
  | Mystic Realm | Corrupted Eyes {1 = 28, 26 = 1} | - |
  | Catacombs | pickaxes {1 = 14, 13 = 1} | bones {1 = 14, 13 = 2} |
  | Vault Heist | bombs {1 = 13} | - |

- **Buying more tickets**: request 20 {1 kind, 2 amount}: 3 amethysts, 4 bombs, 5 pickaxes, 6 Joe's tickets, 7 Eyes. The game deducts the orbs itself and immediately sends "start".
- **Daily gift.** The event state says "gift waiting", and the game opens the window itself. The button sends 133 (Totem), 135 (vault), 143 (Catacombs) or 171 (Joe), the answer is 68 with parcel 59, 61, 65 or 77.
  The Mystic Realm asks nothing: its parcel 89 must be in the player record. Tickets in a parcel are field 30.
- **After a raid** there is no room for tickets in answer 13. The game sees what was found in the next player record.
- **Bar** (`EventProgressBar`) {1 has, 2 needs, 3 marks {1 where, 3 taken, 4 reward}, 4 main reward {1 always given, 2 the rest {1 chance, 2 reward}, 3 how many of it drop}, 5 and 6 no, 7 stage from zero}.
- **Multiplier** {1 = 2 (event points), 2 bonus}: the "x1.0" sign: fields 106.2.5, 106.4.6, 106.6.7 and 106.8.5. We send exactly one. The "+" on it leads to the `EVENT` shop tab, where the booster is.
- **Booster**: a regular shop offer with the reward {1 = 26, 21 = 2, 22 event: 1 Totem, 4 Catacombs, 5 Joe, 6 Realm, 23 value} and tickets. 23 is the bonus of this step: 0.2, 0.3, 0.5.
- **Championship.** Request 181 {135 {1: 1 Catacombs, 2 Joe's Game, 3 Mystic Realm}}, answer 99 {2 top places {1 player, 2 guild, 4 place, 5 points}, 3 prizes {1 from place, 2 to place, 3 prize, 4 and 5 empty strings},
  4 and 5 group levels, 8 own row, 9 empty string}. A prize is {1 = 1, 2 one reward} or {1 = 2, 3 several}. Without prizes or without the own row the game crashes, so even one who scored nothing has a place.
  Living Totem has its own request: 139, answer 74 {1 {2-5 and 8 the same, 6 ms until start, 7 ms until end}}.
  The result arrives as a regular letter (kind 20).
- **Trap damage** in events comes from the same table as at home (setting 47): kind and level.

Not used: `EventActivity.3` (which lesson is needed, without the field none), multiplier kind 1 (championship points), parcels 63 and 78 (results of the Totem and Joe championships).

## Living Totem

- Setting 172.2 {1 `EventActivity`, 2 entry price, 3 skip prices, 4 "Revive" prices, 5 "Next Dungeon" prices, 6 show the rune bag, 7 amethysts in the gift, 10 share of runes for an ad, 12 and 13 whether there are the buttons
  "Revive" (no) and "Next Dungeon" (yes), 14 amethyst limit, 15 orbs per missing one, 17 pictures (empty means the usual)}. Prices are lists {1 which time, 2 orbs}; key 0 is required, and empty 4 and 5 crash the game.
- `UserInfo.106.2` {1 amethysts, 2 rune bar, 3 run, 4 gift waiting, 5 multiplier, 6 ad}. Run {1: 1 none, 2 in progress, 5 over and runes not collected; 2 dungeon from zero, 3 total, 4 health, 6 full health,
  5 collected {1 runes, 2 items}, 8 no, 9 deaths, 10 enabled potions, 11 how many times played on, 13 how many skipped}.
- Request 132 (field 109 {1 what to do, 2 trap kind, 3 and 4 potions}), answer 71 {1 {1 dungeon, 2 level of all traps, 3 its reward {1 runes, 2 items}}, 2 state 106.2, 3 parcels}.

  | Action | What |
  |---|---|
  | 1 | start |
  | 3 | skip the dungeon |
  | 5 | completed |
  | 6 | death; field 2 holds the trap kind, without it the thief died on his own: the average trap damage of the dungeon is taken off |
  | 7 | potions: 3 enable, 4 disable (by gem color number) |
  | 10 | play on after death: another dungeon, same number |
  | 4, 12 | take and leave, parcel 58 |
  | 9 | give up |

  Other actions are answered with the state.
- Bar rewards: request 131, answer 68 with parcels 56 (mark) and 57 (the whole bar).

Not used: action 8 "Revive" (same dungeon), 11 (share of runes for an ad), field 11 of the setting and field 12 of the run (which traps to disable), field 5 of the request (the thief's path).

## Joe's Game

- Setting 172.6 {3 full health, 6 `EventActivity`, 7 orbs per missing ticket, 8 number of levels, 9 ticket limit, 10 entry price, 11 tickets in the gift, 13 help {1 kind, 2 price, 3 = 0, 4 number in the description},
  14 pictures (empty means the usual), 15 has a championship}. Help: 1 Torch, 2 Eye, 3 Sword, 4 Bloodhound.
- `UserInfo.106.6` {1 bar, 2 tickets, 4 gift waiting, 5 ad, 6 a game is in progress, 7 multiplier}. The bar here is of another kind: {1 has, 2 needs, 3 no, 4 marks {1 where, 2 reward, 3 taken}, 5 no, 6 stage from zero}.
- Requests:

  | Request | What | Answer |
  |---|---|---|
  | 176 (field 132 {1}) | 1 next level, 2 open the table, 3 the cards are shuffled. We deduct tickets on 3: the game also sends request 2 when it merely opens the event window | 90: the table |
  | 169 (127 {1 column, 2 row}) | a card was tapped | 91 {1 table, 2 this card face up, 5 player} |
  | 170 (126 {1 kind}) | help, the game deducts the orbs itself | 96 {1 kind, 2 table, 3 places of the flash} |
  | 172 (128 {1}) | yes: give up, no: leave with the loot | 92 {1 parcel 76, 2 player}: without the player the game zeroes him |
  | 175 | revive | 94 {2 table, 3 player} |
  | 174 | bar rewards | 68: 79 mark, 80 the whole bar |

- **Table** {1: 1 in progress, 2 died, 3 no game, 4 new deal; 2 cards, 3 health, 5 collected, 6 level, 7 help {1 = 0, 2 kind}, 8 exit key found, 9 level key found, 10 ad, 11 price to revive,
  12 price to leave, 13 bar chest}. In a deal (4) the cards lie face up, then the game shuffles them and sends 176 {3}. An empty field 5 means no "Take & Leave" button. Field 7 needs all kinds at once: if a new one appears, it crashes.
- **Card** {1 {1 column 0-5, 2 row 0-3}, 2 which enemies hold it, 3 whether it can be opened, 4 marked as useful, 5 frame 1-3, 6 kind: 1 reward (field 9), 2 enemy, 3 trap, 4 heart, 5 exit key, 6 level key, 7 coins;
  7 number}. A closed one has no field 6. An open enemy needs "no" in field 3: the game itself allows tapping it, and with our "yes" it cannot be killed.

Not used: the help card (kind 8), accumulated help (the number in field 7 of the table).

## Catacombs

- Setting 172.5 {1 `EventActivity`, 2 pickaxes in the gift, 4 chests {1 color 1-4, 2 {2 how many skulls, 3 the same number from then on}}, 5 entry price, 6 orbs per missing pickaxe, 7 ms past a checkpoint, 8 pickaxe limit, 9 how many checkpoints,
  10 show their number, 12 pictures (empty means the usual), 13 texts: 1 catacombs, 2 Christmas, 14 has a championship}. Field 4 needs all four colors.
- `UserInfo.106.4` {1 pickaxes, 2 bone bar, 3 gift waiting, 4 run, 5 ad, 6 multiplier}. Run {1: 1 none, 2 in progress, 3 died; 2 chests {1 color, 2 {1 skulls, 2 needed, 3 no, 6 full ones}}, 3 health,
  4 full health, 5 trap level, 6 ad, 7 price to revive, 8 checkpoints passed, 9 = 0}. Send chests of all colors and with field 6: without it the count starts at -1.
- Request 142 (field 114 {1 what to do, 2 collected skulls {1 color, 2 amount}, 3 lost health}), answer 78 {1 {1 rooms}, 2 state 106.4, 3 parcels}.

  | Action | What |
  |---|---|
  | 1 | start |
  | 2, 10 | reached a checkpoint; without an answer the door will not open |
  | 3 | returned to an interrupted run |
  | 4 | died |
  | 5 | revive |
  | 7 | leave: from a checkpoint with the chests, after death without them |

- **Rooms**: the whole road to the next checkpoint at once: {1 dungeon, 2 how the road ends (1 checkpoint, only on the last one), 3 name}. On 1, 3 and 5 it crashes without them. A room is 7x4 cells of 128, rooms stand flush against each other.
  - Walls are not items but bits of the dungeon's field 5: cell x + 7y.
  - The first room needs a door and a totem, though they are not visible on the road: without them it crashes.
  - A skull is an item {1 = 45, 2 and 3 position, 16 color 1-4}.
- **Rewards**: parcel 66 for each chest {31 {1 yes, 2 one reward}, 32 color}. With field 30 instead of 31 the window is empty.
- Bar rewards: request 141, answer 68 with parcel 64.
- The **saw** that runs behind is fields 70 {1 from which checkpoint, 2 meters per second} and 71 {1 from which checkpoint, 2 seconds to accelerate} of setting 168. Without them it stands still. A meter is one hundred pixels.
  Setting 168 is all the game's physics: whatever is missing from it the game zeroes, so we send it whole from `content/physics.json`.

Not used: the merchant (field 2 next to the rooms, action 9), actions 6 (revive for an ad) and 8 ("Take all" after death, the price is field 9 of the run), field 4 of the request (room log).

## Mystic Realm

- Setting 172.7 {1 `EventActivity`, 2 entry price, 3 orbs per missing Eye (fractional), 4 limit, 5 health, 6 trap level, 7 for how many ms a trap goes dark after a hit, 10 boss level, 14 Eyes in the gift,
  16 points for samples {1 kind, 2 points}, 17 pictures `PACK_MYSTIC_REALM`, 18 has a championship}.
- `UserInfo.106.8` {1 Eyes, 2 gift waiting, 5 multiplier}. We do not send field 4 (there is an unfinished attempt): with it the game checks whether the Catacombs are running and says the event is over.
- Request 183 (field 137 {1 what to do, 5 numbers of the collected samples, 7 ms elapsed}), actions: 1 open the window, 2 start, 3 started running, 4 time ran out, 5 died, 6 revive, 7 left after death. After the result the game sends 4 and then 7, and on a new entry 1.
  The server deducts the Eyes for entry, the game deducts the orbs for "revive" itself.
- Answer 101 {1 height and 2 width of the map in cells, 3 walls as bits, 32 cells each, 4 items, 5 what is happening: 1 nothing, 2 waiting for the start, 3 running, 4 result, 5 died; 6 Eyes, 8 flasks, 9 the same before the attempt, 10 ms left,
  11 total ms, 12 price to revive, 13 number of the boss item, 16 parcels, 17 boss bird {1 size, 2 strength, 3 speed}: without the field it stands still}.
  - The boss can be a bird (kind 14), a homing cannon (6) or a Warder (42): they have their own pictures and hits.
  - Items are as in a dungeon: kind 1 is where the thief runs from, 45 is a sample {16 kind: 1-3}, the rest are traps. We number samples from 2: the game skips the first.
  - The game itself adds a two-cell frame around the map.
  - Flask {1 kind, 2 collected during the attempt, 3 points for them, 4 {1 filled, 2 needed}, 5 {1 added, 2 was}}.
- A full flask is parcel 87 {31 rewards, 32 sample kind}. The game takes one of each kind at a time.

Not used: field 6 of the request (which traps were touched).

## Vault Heist

- Setting 172.4 {1 `EventActivity`, 2 entry price, 3 bomb limit, 4 prices of feeding the guard (after that the last one repeats; an empty list crashes), 5 number of floors, 6 green floors from zero, 7 bombs in the gift, 9 orbs per
  missing bomb, 10 = 2 (how many times "double"), 11 hidden floor price, 12 doubling price, 13 double for an ad}.
- `UserInfo.106.3` {1 bombs, 2 heist, 3 gift waiting, 4 = 1 (usual window), 5 no, 8 ad}. Heist {1: 1 none, 2 choosing a chest, 3 hidden floor offered, 4 it is open, 6 met the guard; 2 floor from zero (-1 means no heist),
  3 chests {1 reward, 2 can be doubled}, 4 which of them will be given, from zero, 5 how many times fed, 6 bag {1 yes, 2 rewards}, 7 ad}. The guard is an empty reward {1 = 1}. There are 3 or 4 chests.
- The server decides in advance what will be given (field 4): the game does not report which chest was tapped.
- Request 134 (field 111 {1 what to do, 2 what is paid with: 2 orbs, 3 nothing}), answer 72 {1 the whole state 106.3, 2 parcel 60}. The game deducts orbs itself, but not bombs.

  | Action | What |
  |---|---|
  | 1 | start |
  | 2 | take and go on; with 2 = 2, double |
  | 3 | feed the guard: he leaves, and the thief chooses among the remaining chests |
  | 5 | take everything and leave |
  | 6 | run from the guard without loot |
  | 8, 9 | open the hidden floor or pass by |

Not used: window kind 2 with look bars (106.3.6, parcel 70), actions 4 and 7 (for an ad).

## Gold Fever

- Setting 172.3 {1 `EventActivity`, 2 gems {1 from which thief level, 2 four ranges {1 from, 2 to}}, 3 wand limit, 4 times {1 activation, 2 extension, 3 rest reduction {1 ms, 2 the same for an ad, 3 wands}}}.
  The gems are needed only by the window: if there is no row from level zero or one, or there are fewer than four ranges, it crashes.
- `UserInfo.106.5` {1 wands, 2 {1: 1 rest, 2 ready, 3 running; 2 ms left, 3 can be extended or shortened, 4 ad}, 3 gift {1 how many are there, 2 ms until the next}}.
  The time in 3.2 is always above zero, even when a gift is waiting: at zero the game keeps asking without pause.
- Request 149 (field 117 {1: 1 activate, 2 shorten the rest, 4 extend, 6 take the gift, 7 refresh}), answer 80 is the whole state 106.5; an empty one closes the window. Only the server counts wands.
- The game knows nothing about the expensive gems: while the Fever is on, the server puts them into the rival's totem (answer 8, field 13), and the owner does not lose them.
- Wands in the shop are the reward {1 = 15, 2 amount} in the `EVENT` tab.

Not used: actions 3 and 5 (for an ad).

## Color Festival

- Setting 172.8 {1 `EventActivity`, 3 {2: 1 any color, 2 a given one; 3 color, 4 how many gems, 5 bonus share}}. Colors here are numbered differently from gems: 1 red, 2 blue, 3 purple, 4 yellow, 5 green.
- `UserInfo.106.9` {1 how much rating has been received, 2 opened}.
- The bonus is drawn at the totem: `TotemInfo.7` is the rating itself, not a percentage. It also arrives in answer 107, when a gem is moved.
- It has no requests or parcels of its own.

## Guild Craziness

- Setting 172.10 {1 `EventActivity`, 2 Personal Pass price {1 kind: 1 real money, 2 orbs, 4 amount}, 3 how often an open window asks for fresh data, ms (at zero, without pause), 4 the Pass bonus to stars, 0.5 = 50 %}.
- `UserInfo.106.10` {1 bar for everyone, 2 how many quests can be collected, 3 Pass bar}. A player without a guild needs it too: by this record the game invites him to join, and without it crashes.
- Request 192 (field 141 {1: 1 show, 2 buy a boost, 3 buy the Pass, 4 collect, 5 finish at once; 2 quest number}). The game deducts the orbs itself. The answer is always the whole 105:
  - 1 quests {1 number, 2 kind (the same as Pass missions), 3 size 1-3, 4 how much is needed, 5 how much is left, 6 stars, 9: 1 in progress, 2 ready, 3 collected; 10 price to finish {1 kind, 2 orbs}}, in the order they are to be drawn;
  - 2 when new ones arrive (a time in ms, not the remainder);
  - 4 bar for everyone, 6 Pass bar, 5 whether the Pass is bought, 7 how many stars the player has already seen;
  - 8 boost {1 points, 2 how many ms the last step lasts, 3 how much a purchase gives, 4 price, 5 ad, 6 = 2, 7 steps {1 from, 2 to, 3 bonus, 4 has}, 8 whether it can be bought}. There are exactly four steps, otherwise it crashes;
  - 9 own place among participants, 10 current bonus, 11 parcels 83 with milestone rewards.
- Bar {1 stars, 2 total, 3 no, 4 milestones {1 at how many stars, 2 rewards, 3 received}}. Both have the same milestones, the bar for everyone shows one reward, the Pass one up to three.
- Request 194: participants, answer 106 {1 rows {1 place, 2 with the Pass, 3 name, 4 stars, 5 quests, 6 boost points}, 2 own row}. For the game to highlight it, it must be identical to the one in the table.
- Entering home when the event is not running also sends 192: we answer with empty lists and with what was not yet handed out.

Not used: parcel 81 (Pass for money), quest kind 17 (gems of a color). The game has no kinds 16 and 18.

## Postcard festival

The game has no themes of its own: winter, Valentine's, anniversary and summer are one and the same window, the server sends the differences. Verified on a phone on 26.12.2026. Times here are in ms since 1970.

- **Souvenirs**: `UserInfo.121` [{1 kind 1-4, 2 start, 3 end, 4 how many owned, 5 name, 6 picture address}]. Without a name and picture the game takes the Valentine ones. The other pictures are in `common/icons.psd`, but the game
  does not show them by itself, so the server hands them out from `content/feast`. To give a souvenir: `GameReward` {1 = 31, 2 amount, 28 kind}.
- **Postcards**: `UserInfo.123` {1 whether running, 2 cards {1 id `CARD_1`-`CARD_38`, 2: 1 locked, 2 can be bought, 3 bought, 4 selected, 5 free; 3 what the sender gets [{1 kind, 2 amount}], 4 price {1 kind, 2 amount}, 6 rarity 1-3, 7 name},
  3 ones left in my home {1 id, 2 until when, 5 and 6 cell, 7 from whom}}. Only the first of those left is drawn and only at home; the game avoids an occupied cell itself, but not walls.
- Request 197 (field 145 {1 what to do, 2 id, 4 rival}), answer 108 {1 parcels, 2 the same as `UserInfo.123`}. The game deducts the price itself, and so does the server on its side:

  | Action | What |
  |---|---|
  | 1 | a left card has expired, a fresh list is needed |
  | 2 | remove a card left at one's home |
  | 3 | buy, including for free |
  | 4, 5 | select, deselect |
  | 6 | leave for a rival, a button on the victory screen |

- The prize for actions 2 and 6 is a parcel of kind 96 with the reward in field 31, the game claims it at once with request 39.
- The shop tab and prices in souvenirs are in [protocol.md](protocol.md), section "Shop". The "New Cards!" button at home appears by itself if there is at least one postcard.

Not used: 123.2.5 (price in orbs, works only when there are no souvenirs).

## Tournaments

Their texts are `CHALLENGE...`, the screen is the flag at home. Not related to Thieves Racing.

- **Setting 94**: all tasks {1 id, 2 name, 3 description, 4 picture}. The game prints the texts as they are, and by id finds the running, past and next tournaments. The picture is a number 1-15, anything else crashes:

  | Picture | id | Task |
  |---|---|---|
  | 1 | `gold` | gold |
  | 2 | `stones` | gems |
  | 3 | `three_stars` | three-star streak |
  | 4 | `red` | red gems |
  | 5 | `blue` | blue |
  | 6 | `green` | green |
  | 7 | `purple` | purple |
  | 8 | `yellow` | yellow |
  | 10 | `flawless` | without deaths |
  | 11 | `stars` | stars |
  | 12 | `streak` | stolen gem streak |
  | 13 | `raids` | number of raids |

  The ids are ours: the game has none.
- **`UserInfo`**: 65 tournament id, 66 timer {1 elapsed, 2 total, 3 = 3600}, 67 own place, 68 color and 101 rating of the first place gem. The next one: 71 id, 69 timer until start, 70 when it starts (time in ms).
- **"Previous challenge"**: the button exists while field 65 is not empty, so we send 65 and 66 after the end too. It is finished when 66 has as much elapsed as the total; without 66 the game considers it running.
- **Table**: request 78, answer 40 {2 top places {1 player, 2 guild, 4 place, 5 points}, 3 own place (if absent: "You haven't participated in this challenge"), 4 prizes {1 from place, 2 to place, 3 prize, 4 name, 5 description}, 6 and 7 group levels}.
  A prize here is a `Reward`, as in a letter, not a `GameReward`. The "Previous challenge" button sends the same request.
- **Result**: a parcel of kind 23 {3 prize, 22 {1 id, 2 place, 3 points}}, it opens by itself at home.

Not used: 72 (prize name for a notification) and 100 (kind of unique gem on the flag).
