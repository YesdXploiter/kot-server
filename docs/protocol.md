# The 2.85 game protocol

Message numbers and field types are in `content/protocol.json`, the code is in `server/src/proto.rs`.
Events (big, rare and tournaments) are described separately: [protocol_events.md](protocol_events.md).

Field names are not preserved in the game, only numbers and types are known. "Request 18 (field 29 {...})" means a request of type 18 whose data is in field 29 of the `Request` message. `{}` holds the fields
of a message, `[]` or a plural means a list.

## Connection and login

1. An HTTP request to the balancer. The reply is XML with the attributes `host`, `port`, `maintenance`, `update_client`.
2. TLS 1.2 to `host:port`. The game trusts only the certificate built into it and does not check the host name.
3. Packet: length (varint) + content. A request is a `Request` message + 32 bytes of HMAC-SHA256,
   a reply is a `Response` message without a signature.
4. `Request` fields: 1 type, 2 player, 3 device, 5 request number. The nested message depends on the type.
5. Registration (type 11) returns field 24: an identifier and a secret for signing. Before it, a client without an account checks the connection: type 66 with an empty player, any reply without an error will do.
   "Delete account" in the settings is type 195 (field 104 {1 id}), reply 96; an empty 89 comes along. After that the client forgets the account and starts over.
   Login (type 9) returns field 6 {1 code, 2 thief name, 6 support {1 where to write, 2 Player ID}}. Codes: 0 logged in, 1 the dungeon is being
   raided right now, 2 no such player (the client registers again), 3 account suspended.

An error is reply 4 {1 code, 2 text, 3 number}. Code 1 is the "Connection lost" window, 1000 is the server maintenance window, 51 is "Something went wrong. Please reconnect to the game."; each has a retry button, which logs in again.
The client shows the countdown to the end of maintenance only from the balancer's reply: `maintenance="true" left=milliseconds`.

- Request 8 is an empty connection check. The client reads from the connection only replies to its own requests, so it learns of an edit from the control panel or of
  a break through it. How often is setting 56, in seconds: 30 in the original, 1 here. Without touches the client disconnects itself ("You have been disconnected due to inactivity."): the time in
  milliseconds is set by setting 189, 2 minutes here, the same as the game has without it. Before that it says goodbye with request 10 (reply 47) but keeps the connection: after it the player is no longer online.
- News for the player. Field 2 (yes or no) in any reply means "the player has something new": seeing it at home, the client itself asks 38, gets the player record and
  opens the parcel windows. There is no live link from the server to the client, but it sends 8 every second (setting 56), so this is enough.
  The client does not read the player in replies to 8 and 192.
- The thief's name arrives in field 46 of a request.
- Settings: request 14, reply 11 `GameConfigData`. They are the same for everyone, except live events (172). The client asks for them at login.
- A completed lesson is request 47 {1 number}, a setting of the player's own is 72 (field 69 {1 {1 name, 2 value}}).
- An unfinished lesson starts from the beginning after a restart, so the server rolls back an interrupted theft at login.
- To a request the server does not know it replies with an empty message of the kind the client expects. There is no code of its own for 203 (ads),
  200 and 207 (offers that pop up by themselves), 208 (whether to show ads often), 182 (temporary castle upgrades: the game's texts do not have them), 90 (social networks), 60 (notifications),
  66 (whether to ask for age) and 23 (closed the view of a rival).
- Request 17 means left a locked lock, 51 means left the dungeon after the result. After them the rival's dungeon is open right away.

## Player record

- `UserInfo`: 4 money, 5 shield in seconds (the client adds up the rating from the gems itself), 6 level, 7 experience, 8 lock picks that accumulate by themselves, 9 door level, 32 trap
  upgrades (0 = level 1), 36 completed tutorial parts, 39 league, 53 settings, 75 thief's look.
  11 is the trader's discount, a fraction. 60 is lock picks over the limit: the client adds them to field 8, spends them first, and puts won ones here when the stock is full.
  After a raid (replies 13 to requests 3, 11 and 73) the record is cut down, `AttackUserInfo`, and whatever it lacks the client zeroes. Its fields = `UserInfo` fields: 1 = 3, 2 = 4, 3 = 5, 4 = 6, 5 = 7,
  6 = 8, 7 = 60, 8 = 15, 9 = 16, 10 = 26, 11 = 34, 12 = 35, 13 = 40, 14 = 54, 15 = 56, 16 = 59, 17 = 81, 18 = 82, 19 = 84, 20 = 67. Without 14 the player "drops out" of the guild.
  52 is "Player ID" in the settings: a string separate from field 1, the client prints it as is, so the hash sign at the start is part of the ID.
  Also 44 health, 17 throne, 48 the magic item that dropped and 15 storage (1 gems in the totem, sockets counted from zero, 2 all gems, 3 cells opened, 12 potions,
  15 broken teeth, 16 thrones).
- **Money** (`Resources`, field 4 of the player and field 2 of rewards): 1 gold, 2 orbs, 3 magic items {1 kind, 2 how many}, 4 tears, 5 emeralds, 6 Honor, 7 Suns, 8 Supersuns.
- **`Reward`** is the reward in letters and parcels: 2 money, 4 gems, 5 potions {1 id, 2 how many}, 9 experience, 12 lock picks, 15 unique gems {1 kind, 2 how many}.
- **`GameReward`** is a newer reward, one thing {1 kind, 2 how many, further by kind}. Kinds: 2 money {3: 1 gold, 2 orbs, 3 tears, 4 emeralds, 5 Honor, 6 lock picks, 7 Suns, 8 Supersuns}, 3 potion {4: 1 gold,
  2 trap, 3 ghost, 4 slowdown, 5 gang}, 4 magic item {5}, 5 gem {6}, 6 unique gem {7}, 9 costume {9 id}, 16 temporary spell {2 minutes, 14 which}, 23 skin {18}, 33 place in the race,
  37 Thief Pass premium, 11, 13, 14, 15, 24, 26 and 28 are event things. Several at once are `CompoundReward` {1 yes, 2 [`GameReward`]}.
- `Item` (gem): 1 rating, 2 cell number from zero (the totem sockets come after the storage, and -1 means no place was found: the client shows the gem being sold), 3 takes part in a ritual (also an interrupted one: by
  this mark the client asks whether to cancel the ritual, and after "Yes" it sends the ordinary request 32; the server does the cancelling itself),
  4 color (1 red, 2 blue, 3 green, 4 yellow, 5 purple). `UserInfo.15.17` is the color of the gem inserted last: by it
  the client draws the reward before the start, and after each move it works it out itself (a gem taken and put back is also the last one).

## Raid

- Request 6 {1 whether "Skip" was pressed} looks for a rival. The client computes the price of "Skip" itself: thief level * setting 14, but no
  more than setting 90, and takes the gold off on its side; the server takes off the same amount.
- `Response_RivalDungeon` (reply 8 to request 6): 1 id, 2 gold, 4 door level, 5 dungeon (without a door the game
  crashes), 7 name, 10 rival level, 13 gems in the totem, 14 guild emblem, 16 sockets in the totem, 17 chance to steal a gem together with the thief's own bonus (the client only multiplies it by the share of stars and clamps it to the bounds 68 and 73),
  20 trap upgrades, 21 dungeon number from zero, 23 door stickers, 24 trap costumes. By 21 the client draws the other player's totem: if it has fewer places
  than there are gems in reply 13, the loot window crashes. The places of totems in order: 1, 2, 2, then 3.
- `Response_AttackPermission` (reply 10 to request 12): 1 allowed, 2 reason for refusal, 4 on which attempts (from zero) something lies in a dummy keyhole, 5 what exactly, 6 on which attempt the lock will open. The client adds finds
  to itself when they are reached. The server also decides thieves' skills in advance: 9 is on which attempts the pick survives (request 16 arrives for it too), 10 is after which deaths health comes back, from zero. There is also field 7,
  keyholes already removed, we do not send it.
- Setting 11 is {how many deaths per raid: what share of traps to disable}. Without it traps are not disabled. The first to go out is the one
  that killed most often. In request 31 field 35.4 is {1 number, 2 kind, 3 state, 4 deaths}: 1 working, 3 disabled by a potion,
  4 disabled because of deaths.
- Potions. Setting 17 is a list {1 id, 3 name, 4 description},
  18 is the price in orbs. Without setting 17 the client shows no potions, and writes their count from `UserInfo.15.12` into memory that is not its own.
  Request 31 at the start of each attempt: 1 potions just switched on, 2 switched off; reply 41 is empty. The server does not switch on more than three per raid. Request 27
  {1 id} is a purchase: the client has already counted the orbs and the potion on its side. "Ghost" goes separately: request 177 {1 id}, reply 95
  {1 run recording}; without a recording in the reply the client will just keep waiting. Recording: 1 pauses between jumps.
- `Request_MultiplayerAttackResult` (request 3): 3 success, 4 deaths, 5 health left, 6 places of death,
  7 run recording, 8 by the look of the code the collected crystals, 10 and 12 attempts in which "Disable Trap" was switched
  on and off. A roulette retry is the same request once more.
- `Response_GameResult` (reply 13): 1 player after the robbery (10 is parcels: new level and rewards), 2 loot (gold 2.1, gem 4, experience 9), 3 gems in the rival's totem and 6 the socket of the one being stolen (without them there is no
  roulette), 5 price of a retry (0 = free), 10 lock picks for flawlessness, 11 the run {1 pauses, 3 = 0}: with it the client offers someone who left with nothing to watch the solution, 12 by how many seconds "Rituals berserker" brought the end of the ritual closer (the numbers accumulate, and at home by the totem the client shows the time decreasing),
  17 Star Master, 18 chance. Fields 3 and 6 are sent only while the roulette is still being spun. Fields 7, 9, 13 do not affect the look of the roulette (checked on a phone).
- Purple roulette: setting 156 switches it on, 155 {1 retries, 2 percent}; 156 without 155 is a crash. The client shows it only when your own ritual is running and not finished, in an ordinary raid and in revenge, and computes the bonus itself:
  gem * percent / 100. At login the whole bonus collected is given by field 93 of the player (the badge is a one-eyed totem); the server writes it into the ritual reward. Checked on a phone.
- The experience above a crystal ("+1") is setting 22.

## Log, revenge and gem retrieval

- The dungeon is being raided right now: login reply 6 {1 = 1, 2 thief name} gives a message that X is attacking your dungeon right now, and a button to try again.
- New raids: request 5, reply 9 {1 number of the last one, 2 [{1 name, 2 gold, 5 gem, 11 level, 12 stars, 15 throne, 16 costume}]}. By it the client opens the "Your dungeon was raided by:" window and adds their number to the badge on the log
  button. The window does not scroll and holds four, we send no more. The badge is stored in the phone and goes out when the log has been opened.
- Log: request 25, reply 17 {1 [entry]}. An entry is {1 number, 2 name, 3 gold, 4 stars, 6 gem, 7 deaths, 8 seconds ago, 9 the button can be pressed, 11 there is a replay, 12 level, 14 lock picks, 18 button: 3 "Revenge",
  5 "Retrieve", 0 no button; 19 what to retrieve, 20 with what chance the gem was stolen, 21 throne, 22 "Online" and 23 "Under shield" instead of "Revenge", 24 how the retrieval ended ("Retrieved" or "Failed", we do not send it), 25 id, 26 costume}. Fields 13 and 16 are mandatory.
- Replay: request 24 {1 number}, reply 18 {1 dungeon, 2 attempts {1 path, 3 with the thieves' team}, 4 potions, 5 deaths, 6 disabled traps {1 number, as in field 4 of the item, 2 = 2}, 7 dungeon number, 8 throne, 9 trap levels, 10 costume}.
- Revenge: request 26 {1 number}, the reply is a dungeon (8) or a refusal (10 {1 no, 2 text}).
- Retrieval: request 73 {1 player, 2 what to retrieve} gives the thief's dungeon (reply 8), 12 with kind 5 starts the run, 4 sends the result {3 success, 4 deaths, 5 health}, reply 13, as for an ordinary robbery. To this reply we attach both logs (17 and 36), and to the help log the defence log: the client itself asks for them only when the window is opened again.
- Help log: request 71, reply 36 {1 entries {1 what to retrieve, 2 whose gem, 4 gem, 5 seconds ago, 6 who retrieved it, 7 who tried {1 id, 2 name, 3 guild emblem number, without it the client draws a face}, 8 there is a "Retrieve" button}}. Here go the gems the owner
  could not get back alone: your own, friends' and guildmates'. From there on it is as with your own gem, only request 73 also has 2, whose it is.
- Theft lesson: request 50 asks to stage it, the reply is the player.
- Skulls are items of kind 17 in your own dungeon, their fields 2 and 6 are how much is given for them and how many there are, request 15 collects them.

## Dungeon and traps

- Dungeon: request 18 (field 29 {1 number from zero, your own or the next one; 2: yes - as thieves see it, no - the editor's draft}), reply 16 {1 [trap set {1 dungeon, 2 run recording {1 pauses, 3 no}, 3 set
  number}], 2 random set}. Without a run recording the theft scene crashes.
- Draft: the client sends every moved thing with request 28 (field 30 {1 thing number, 2 and 3 place, 4 and 5 where the guard turns, 6 where the cannon looks}). The server stores it separately for each set, and it survives leaving
  the game. The dungeon meanwhile stays as before. The draft is erased by saving, moving and new random traps. "Reset" in the test run only starts the run over.
- Save: request 13 (field 10 {1 number, 3 run recording, 6 the whole dungeon, 7 how many ms each pass took, 8 passed once}) arrives when the owner has passed
  the dungeon themselves twice in a row, reply 66 {1 saved, 2 player}. With a spell of kind 17 the client also sends it after the first pass, with field 8. If it did not trigger, the reply has no player and the client waits for the second pass. A refusal with a player
  the client shows as "Success". The walls in this dungeon are not items but a number: field 5, bit 7 * row + column.
- Moving and changing the set: request 30 (field 34 {1 number, 2 free, 3 set}), the reply is the player. Sets: 1 and 2 are ready-made, 3 is random traps. The window shows them in order of numbers, the order in lists changes nothing. `UserInfo`: 29 number of your dungeon, 47 set, 12 bought sets
  {1 number, 2 sets}. Settings: 15.4 set prices, 169 which to show. The lesson about moving starts in dungeon 0, when all teeth are broken: the client takes them from the `TotemInfo` whose field 1 equals `UserInfo.29`.
- "Skip" while looking at the next dungeon means taking another one for orbs. The button is there if setting 152 (prices by count, then the last one) and `UserInfo.45`, the number of the next one, are set. With field 45 the client draws the last totem
  from the settings, so we send it only when the described dungeons have run out. The client takes the orbs off itself, sends 106 {1 number} and right away 18 with the same number. `UserInfo.90` is how many have already been skipped, moving resets it.
- Random traps (set 3, the number is given by setting 167):
  - request 122 (field 107 {1 dungeon number, 2 places to hold, from zero}) is a spin, reply 64 {1 [{1 kind, 2 held}]}. The same lies in field 2 of reply 16. The first three traps must be there even before the purchase: without them the window
    crashes;
  - request 123 ("USE TRAPS") puts them into the dungeon, the reply is the player. Until then the dungeon is as before;
  - setting 167 {1 trap kinds: as many times as a kind is listed, that many identical ones can occur, 2 spin prices {2 orbs} by the number held, 3 set number};
  - whether the set is closed is seen from two things: no lesson 33 in `UserInfo.36` gives "Save a gem in the Treasure Hall to use Random Traps"; the lesson is there but there is no set in reply 16 gives "Move into the next dungeon to use Random Traps". The rules are in [random_traps.md](random_traps.md).
- Traps: request 57 {1 kind, 2 free} starts an upgrade, 58 {1 kind, 2 free} speeds it up, the reply is the player. `UserInfo.32` {1 kind, 2 upgrade time, 3 how many times upgraded}. The "Upgrade complete" window is a parcel of kind 11,
  field 13 is the trap kind.
- Trap costumes are a tab in the upgrade window, from level 10. `UserInfo.116` [{1 id, 2 name, 3 question on purchase, 4 trap kind, 5 price {1 = 1, 4 orbs}, 7 bought, 8 worn}]. Request 187 (field 140 {1: 1 put on, 2 buy,
  3 bought with real money; 2 id, 3 trap kind}), the reply is the player. "None" arrives as `<trap>_default`. Here the server takes off the orbs. Other players' ones are rival field 24 [{1 id, 2 kind}]. The ids from the game are in `rules/trap_costumes.rs`. Setting 196
  (from which level) is not sent. On a reply the client builds the tab anew and the scroll goes back to the start: the server cannot change this.
- Dungeon items: 1 door, 2 totem, 3 wall, 4 cannon, 6 homing cannon, 7 gravity switch, 8 saw, 9 red guard, 10 blue guard, 11 platform, 12 trampoline,
  13 crumbling platform, 14 Seeker Bird, 17 skull, 18 green crystal, 21 ricochet, 39 Lil' Scorcher, 40 Roaster, 42 Warder, 44 Bloodhound, 46 Electro Cannon, 47 spider, 48 hopblob.
  Item fields: 1 kind, 2 and 3 place, 4 number, 10 rotation, 11 and 12 offset. Rotation: for the cannon and everything that shoots it is a number (0 left, 1 up, 2 right, 3 down, 4-7 diagonal), for the Bloodhound likewise what
  it is attached to, for the ricochet degrees, for the hopblob 1 right or -1 left. Offset: for the red guard and the Warder to the second end of the way, for the blue guard to the middle of the circle, always exactly sideways, up or down.
  Rival trap levels are field 20 {1 kind, 2 upgrade time {1 passed, 2 total}, 3 level}, one entry for each kind in the dungeon.
  If field 2 is there and the time has not run out, the client itself draws the trap under repair and does not let it touch the thief.
- Dungeon skins: request 168 (field 125 {1: 1 buy, 2 put on, 3 list; 2 which}), reply 89 {1 bought, 2 list {1 id, 2 price, 5 owned, 7 name, 9 caption about the level, 10 door bought, 11 its bonuses {1 kind, 2 fraction}},
  3: 1 bought, 3 list; 4 parcels}. Fields 1, 5 and 10 are mandatory. Without the list the screen loads forever, the current skin (`Dungeon.3`, 1 - CAVE) must be in it. After a purchase the client waits for a parcel of kind 75, then puts the skin on itself.
  An unknown id is a crash, the 13 it knows are in `rules/skins.rs`.
- Upgraded skin door: `Dungeon.7` means draw it. Bonus kinds: 2 gold, 3 chance to steal, 5 protection, 13 best gem, 34 retrieve your own, 35 retrieve for a friend, 36 best gem in a ritual. The client only displays the bonuses.
  When building its own dungeon itself (skulls removed, editor closed) the client forgets about this field, and the door is ordinary again until the next login. Fixed in the patched client.
  Field 11 is sent only when the door is bought: before that the client draws a real-money purchase button. The shop sells the door. After a skin is bought for orbs the client enables the door button and crashes without the field, this is fixed in the patched client.

## Totem and storage

- Ritual. Request 32 {1 from, 2 to} moves a gem, reply 107
  `TotemInfo` {1 dungeon number from zero, 2 destroyed, 4 broken teeth, 5 restore for free, 7 bonus of the Color Festival; 6 how many magic items a spell adds to the one from the wheel ("x2" on the sectors); 6, 9 and 10 are mandatory}. Request 41 starts a ritual, reply 19 {1 time, 2 all gems of the totem, as in `UserInfo` 15.1: from them
  the client draws the totem at home}.
  Request 43 {1 free} speeds it up, 38 asks for a fresh player record when the time has run out.
  Time is `UserInfo.3` {1 seconds passed, 2 total, 3 speed per hour: 3600; 0 means stopped}. The length is sent even before the start: with zero
  the whole bar is grey, as if the ritual had been interrupted.
  The end of a ritual is a parcel in `UserInfo.26` {1 id, 2 kind: 1, 3 rewards}, 14 the tooth whose turn it is to break, 12 it survived: each case has its own animation, and it starts when the magic item wheel has been closed. A surviving tooth trembles for half a second, then a ring flashes around it. Request 63 tells about this: the item from the wheel (`UserInfo.48`) is credited only on it, otherwise the counter grows too early. There are no more than eight teeth on screen, extra ones are not visible. Request 39 {1 id} takes it,
  reply 37 {1 player, 2 burned gems, 4 new gems}. `UserInfo.38` is totems, 15.12 is potions.
- Restore the totem: request 105, the reply is the player. Prices are setting 151 {1 how many times already, 2 orbs}; how many times already is `UserInfo.15` field 18.
- Storage. Request 40 {1 cell} sells a gem, 56 (no fields) buys
  the next cell for orbs, the reply is the player. The client computes the selling price itself: rating * the gem kind's coefficient from
  setting 26, rounded down. Cell prices are setting 46, `UserInfo.15.3` is how many are open. The totem sockets
  are numbered right after the open cells, so after a purchase the numbers of the gems in the totem grow by one.
- Secret slot: setting 182 {1 enabled, 2 opening price}. Request 180 (field 134 {1: 1 open, 2 put in, 3 show; 2 whether with a Supersun}), reply 98 {1 open, 2 whether a gem is growing, 3 chance as a word: 2 low, 3 medium, 4 high,
  5 very high, 6 success guaranteed; 4 Suns per attempt, 5 price in Supersuns, 6 gem (rating 0 gives "Place gems in all totem slots in the front"), 7 player, 8 guaranteed rating, 9 scale in percent, 10 whether the totem has the slot}. The gem
  is given out by a parcel of kind 84, reward {4 gem}.

## Thrones and magic items

- Thrones. Setting 50 {1 id, 2 levels {1 actions {1 kind, 2 number, 3 percents}, 2 price {1 gold, 3 items}}, 3 name, 4 which throne
  and level are needed, 8 order}, 51 action descriptions {1 kind, 2 long, 3 short}: 1 health, 2 gold, 3 chance, 4 best gem,
  5-8 guild bonuses: without them the guild bonus window is empty.
  `UserInfo.15.16` is only the last throne: the client learns the ones passed from the order, and crashes on two at once. Request 62
  {1 free, 2 with buying the rest} is one button for upgrading and creating. The throne's gold bonus is already included in the loot from reply 13.
- Buying what is missing for orbs: request 20 (field 24 {1 [{1 kind, 2 how many}]}). Kinds: 1 money {3: 1 gold, 4 emeralds}, 2 magic item {4 which}, 3-7 event tickets. The client takes the orbs off itself. Prices: setting 4 is gold per orb,
  158.4 items (without them there is a crash after creating a throne), 158.5 emeralds.
- Magic items: 1 leaf, 2 purple mound, 3 mushroom, 4 eye. Setting 15.7 is the shares on the wheel, 49 retry prices (empty means a crash),
  request 61 is a retry, reply 47. The new item replaces the one that dropped.

## Level maps and mines

- Single-player levels. Setting 16 is maps {1 levels, 2 from which
  value of `UserInfo.14` the map is open, 3 design}; a level is {1 id, 4 dungeon with a totem nearby, 5 mine nearby,
  6 design}. A map has 16 places for levels and one for a mine, an extra level will keep the map from being built. Progress is
  `UserInfo.13` {1 id, 2 open, 3 stars, 4 door already broken}. Request 22 {1 id} gives the dungeon (reply 8), 12 with kind
  0 starts the break-in, 2 sends the result with the same fields as request 3. In reply 13 the progress is in 1.21
  {1 trap sets, 2 levels, 3 the same as `UserInfo.14`, 4 and 5 mines, like `UserInfo.28` and `33`} and replaces the old one
  entirely.
- Gem mines. Setting 27 {1 mine, 2 thief level from which
  it is open}, 44 the price of speeding up in orbs per hour. `UserInfo.28` {1 mine, 2 timer as for a ritual}, `UserInfo.33` {1 mine,
  2 the gem it is digging}. Mines that are not here although the level is already enough stand boarded up on the map. Request 42 {1 mine} takes the gem, 55 {1 mine} speeds up, 93 collects everything; reply
  5 is the player. The client shows the gem from a parcel: kind 5 is the window with a gem from one mine, kind 26 means the client itself takes it
  with request 39 and opens the storage; the new gems there are taken from field 4 of reply 37.
- Gold mine: request 1 {1 mine number, 2 how much collected}. `UserInfo`: 16 mines {1 number, 3 time}, 118 gold limit (without it gold cannot be collected from a mine).

## Castle, missions, daily quests

- Castle upgrades. Setting 20 is a tree {1 id, 2 what is under it in the Tower, 3 name, 4 description, 6 values, 7 prices, 8 seconds, 9 caption},
  129 is a second one like it. Ids only from the game's list (`KNOWN` in `server/src/rules/castle.rs`): the picture is taken by it,
  and without one there is a crash. The first upgrade has exactly two children, the others no more than one, otherwise it also crashes. The price and time of a level
  lie under its own number (from zero), so the first ones in the lists are zeros. The client puts the Tower's roof over an upgrade
  without children, and always draws the Trader on the left, so he stands on the gem protection chance. `UserInfo`: 15.13 levels {1 id, 2 level from zero, 3 state:
  1 closed, 3 open}, 30 running upgrade {1 id, 2 time}, 9 castle level, 11 discount. Request 29 {1 id, 2 free} buys,
  44 {1 free, 2 id} speeds up, the reply is the player. The end is a parcel of kind 8, field 10 is the id.
- Missions. Setting 33 {1 id, 2 text with %1, 3 goals by level}, `UserInfo.34` open ones {1 id, 2 level from one, 3 done, 4 reward
  {2.2 orbs, 9 experience}}, 35 received ones {1 id, 2 level}; after a robbery fields 11 and 12. Request 45 {1 id} takes the reward.
  Ids again only from the game's list. After `TUTORIAL_STEAL_GOLD` the lesson about the costume machine starts: in the game it is
  17, in `UserInfo.36` and request 47 it is 19. Without setting 115 the client skips it and considers it completed right away.
- Daily quests, Maze, Tree of Tears. They are opened by the mission `REACH_LEVEL` ("Reach level %1"), followed by `PASS_MAZE`. Tears are field 4 of money.
  The Tree is the second branch of the upgrade list, price {4 tears}; the Tower and the Tree are built at the same time, request 44 speeds up {1 free, 2 what}.
  - Daily quests: `UserInfo.81` {1 place, 2 kind, 3 state: 2 new, 3 in progress, 4 done, 5 collected, 5 {1 done, 2 needed}}, 82 key parts. Places from zero, the list is in order of places.
    Setting 125 how many places, 126 key parts, 127 kinds {1 name, 2 picture, 3 title, 4 description, 5 parts}, 128 price of a new one.
    Request 92 means the list was looked at (the client adds the parts itself; the reply is the whole player, otherwise a crash), 91 (field 90 {1 place}) buys a new one. After a raid: `AttackUserInfo` 17 daily quests,
    18 parts, 19 wheels.
  - Maze: requests 94 enter, 95 result (field 91 {1 stars}), 96 spin again, 97 collect. Replies 48 {1 money, 2 wheel}, 49 {1 wheel};
    a wheel is {1 kind, 2 sector, 3 retry price}. Setting 130 the wheel (shares in percent; lock picks in a reward are field 12, field 11 crashes), 131 sizes {1 from which level, 2 {1 and 2 sides in cells including walls, 3 and 4 trap levels, 5 traps are never closer than this many cells, 6 the same for saws, 7 = 1}}, 132 tears for stars.
  - Lessons 20 (the Tree and the Maze, at least one daily quest and a completed `REACH_LEVEL` are needed) and 21.

## League and top players

- Table: request 54 (81 is the table of the King of Kings League, opened by the badge above one's own), reply 27 {1 rows {1 `ShortUserInfo` {1 id, 2 name, 3 rating, 4 level}, 4 place, 5 rating gain over the season}, 2 rewards {1 from which place, 2 to which, 3 reward, 4 draw a cup,
  5 the "Demotion to the previous league" caption}, 3 league, 4 the current King of Kings (`ShortUserInfo`, his name on the throne card), 5 goal {1 rating, 2 reward}}. The client recognizes its own row by id. The gain is sent from the eleventh league:
  there places are counted by it.
- `UserInfo`: 40 place, 41 timer {1 passed, 2 total, 3 speed per hour}, 39 league (the name in the league window comes from here, not from reply 27), 42 previous league (by it the result window decides whether there was a promotion), 73 the player is the King of Kings, 85 how many gems retrieved (in another player's profile this number is taken from the card).
  In the record after a robbery the place is field 13.
- A rival's dungeon from the table: request 36 (field 39 {1 id}), reply 8.
- The season result is a parcel of kind 10, an early promotion one of kind 49: field 20 is the place, 3 the reward. Several leagues can be passed early at once, then there is one parcel for all. The server moves the player at login and on request 38, and first waits until
  the previous result window is closed.
- "Top players". Request 101 {1, 2 the whole world or own country}, reply 51 {1 rows, as for friends, 2 own place, 3 how many in total}.

## Friends and player card

- Friends. Request 212 (field 154 {1 what to do, 2 or 4 id or "Player ID"}): 1 show, 2 and 3 invite, 4 accept, 5 decline or unfriend,
  6 "Send" tokens. The reply is always 115 {1 entries {1 {1 player, as in the league, 2 throne, 3 costume}, 3 has a token, 5 hours since last
  in the game, 6 kind: 1 friend, 2 I invited, 3 they invite me}, 2 result: 1 succeeded, 2 no, 3 list full; 3 how many friends are allowed,
  4 tokens {2 owned, 3 needed}, 5 parcels with a gift}. The "Send" button is colored if at least one friend has a token.
  Request 213 (field 104 {1 id}) is a search, reply 116 {1 id, 2 name, 3 rating, 4 level}; an empty name means "Player not found".
- Inspection. Request 68 (field 65 {1 id}) is "Inspect dungeon" in the log and in the card, reply 8, as for a rival; on an empty
  dungeon the game hangs. Inspecting costs nothing. Request 100 (field 93 {1 id}) is the player card, reply 50 {1 {1 id, 2 name,
  3 rating, 4 level}, 3 throne, 4 costume, 5 league, 6 online, 7 a caption about how long ago they were in the game, 8 guild (`GuildInfo`), 9 how many gems retrieved,
  10 gems, 11 crown on the portrait, 13 how many big gems}. As long as the id in the reply
  is not the one in the question, the window loads forever. What is in field 2 has not been figured out.
- A magic item from the shop. Request 48 (field 48 {1 `COMMON`, `UNCOMMON`, `RARE` or `LEGENDARY`}), reply 53 {1 bought, 2 player}. Without a player in the reply the client zeroes on screen everything it has.
- Report. Request 77 (field 79 {1 on whom, 2 what for: 0 impassable dungeon, 1 cheating, 2 name, 3 guild name}), reply 48.

## Parcels, letters, news

- A parcel (`UserInfo.26`) is {1 id, 2 kind, further by kind}. Request 39 {1 id} takes it. Common fields: 3 [`Reward`], 30 a single `GameReward`, 31 `CompoundReward`. The client will not show a seen id a second time.
  Inside the game the kind numbers are different (13 for a throne, 16 for a level, 19 for a season result), they must not be confused: on a kind that is not in its table the game crashes.
  Known are 1-113, except 3, 4, 6, 7, 9, 14, 15, 18, 22, 31, 32, 43, 45, 46, 52, 91-93 and 101.
- Kinds the server sends (besides events):

  | Kind | What | Fields |
  |---|---|---|
  | 1 | ritual | 3, 12 the tooth survived, 14 which tooth |
  | 5, 26 | a gem from one mine, from all | 3 |
  | 8 | castle upgrade | 10 id |
  | 10, 49 | league | 3, 20 place |
  | 11 | trap upgraded | 13 kind |
  | 12 | "Throne crafted!" | 10 id |
  | 13 | "Level Up!" | - |
  | 19 | your gem was retrieved for you | 3, 17 who retrieved it, 15 their guild: instead of a face the client draws its emblem (it takes a face only from a social network, field 16) |
  | 20 | letter | 18 title, 19 text, 3 |
  | 24 | costume | 10 id |
  | 44, 47, 48 | Treasure Hall artifact: perfect, bought, ordinary | 3, for a bought one 28 id |
  | 55 | Star Master | 30, 37 sector from zero |
  | 62 | "sold" | 31 |
  | 71 | Bazaar | 30 |
  | 72 | promo code | 31 |
  | 73, 74, 75 | sticker, place for it, skin | - |
  | 84 | secret slot | 3 |
  | 94 | "Chanced Bundle" | 31, 38 place from zero |
  | 95 | a spell find after a raid | 3 |
  | 100 | race | 31 |
  | 105, 106 | Thief Pass, its premium | 31 |
  | 107 | shop gift | 3 |
  | 110 | gift for tokens | 3 |
  | 2, 16, 40 | guild: battle, "you were kicked" (15 is the guild), arena | [below](#guilds) |

- A letter draws from `Reward` everything for which the client has a picture. Suns and spells the server adds as a line in the text, a costume it puts in a separate parcel 24.
- The envelope is only for news: the "MESSAGES" tab exists in the code but is not created in 2.85. Request 99 is how many there are, reply 46 {1 unread, 2 read}; with two zeros the envelope itself disappears. 98 gets reply 45 {1 {1 number, 2 picture
  {1 address, 2 kind 1-2, 3 width, 4 height}, 3 title, 4 text, 5 button {1 kind: 1 - open an address, 2 - share, 2 caption, 3 text for "Share", 4 address}, 6 link for "Share"}}. The client does not remember what has been read, the server does.
- Promo codes: setting 179 = yes gives the "Promo" button in the game settings. Request 151 (field 119 {1 code}), reply 82 {2 [parcel 72], 3 result: 1 succeeded, 2 already activated, 3 not found}. The server also calls an expired code not found.
  Other results in the game: 6 asks to slow down, 8 like 3, 4, 5, 7 and 9 say something went wrong. The server owner creates codes with the `code` command.

## Shop

- Setting 192 switches on the big shop. Tabs are `UserInfo.126` {1 id, 2 name, 3 picture address (no shorter than 21 characters), 4 offers, 5 order, 6 [marks: 2 "Free"]};
  the same offers must also be in `UserInfo.61`. A tab with an unfamiliar id the client draws from the name and picture sent, and these it knows itself: `SPECIAL` ("Special Offers"),
  `SUBSCRIPTION` ("Subscriptions", below), `ARTIFACT` ("Magic Items", it fills it itself), `MAGICSPHERES` ("Magical Spheres", without it the Treasure Hall artifact cannot be opened), `EVENT` (event things, present while there is something to sell). There is also `GEMS` ("Orbs"), it
  is for real money only.
- **Offer** {1 id, 2 time {1 passed, 2 total, 3 = 3600}, 4 {1 no, 2 [`GameReward`]}, 5 price {1 = 1, 4 orbs, or only 5 souvenir kind from one and 6 how many}, 6 text (mandatory, may be empty), 7 discount in percent, as a string, 12 header, 14 "Chanced Bundle", 16 which window
  opens 1-4, 17 card type: 3 wide, without it the content decides the width, and on a narrow one text 6 is not visible; 24 gift: 1 free, 2 for an ad; 26 no}. The client computes the crossed-out price itself: price * 100 / (100 - discount).
- **"Chanced Bundle"** {2 [{1 place, 2 percent, 3 `GameReward`, 4 already obtained}], 3 hide percents, 4 what has been obtained does not drop a second time}. The purchase window shows not this but field 4 of the offer itself, as it was before the purchase. So
  the server decides in advance what will drop and puts it there. On the card field 4 of a bundle is not visible.
- Not sent: 8 picture by address, 10 and 11 how many are left and were, 13 color "#RRGGBB" (other text crashes), 19 background, 20 explanation, 21 "i" button, 23 label (1 "Best Value", 2 "Most Popular").
- Request 206 {1 tab} means a tab was opened. A purchase is 138 (field 104 {1 id}), the client takes the orbs off itself. Reply 68 {1 parcels}: kind 62 ("sold") opens the window with the purchase, without it the client considers the purchase failed; for a "Chanced
  Bundle" 94 is added. Their id is new every time. A purchase for festival souvenirs is 199 with the same field, parcel kind 97. When there are not enough souvenirs the client is silent and sends the server nothing: how many there are is written in the offer text. There are no parcels for the Architect and the Lock Breaker Cards.
- A free gift is an offer without a price with field 24 = 1. Request 205 (field 151 {1 offer, 2 tab}), the reply is the player with a parcel of kind 107 (orbs in field 3, souvenirs in field 31). The client does not tell the server about "Collect", so the gift is credited right away, and the parcel
  is needed only for the window.

### Architect and Lock Breaker Cards

- The "Subscriptions" tab is visible only with `UserInfo.115` = yes. In the original everything in it is for real money; in the patched client the buttons lead to the ordinary purchase for orbs (138).
- **Lock Breaker Cards**: `UserInfo.120` {1 [{1 id, 2 active, 3 bonuses {1: 16 lock pick limit, 17 speed; 2 by what factor, 3 no}, 4 ms left, 5 price {1 = 1, 2 id, 3 caption, 4 orbs}, 6 picture: 1 gold, 2 silver; 7 name,
  8 duration ms}]}. Without this field the tab crashes the game. Setting 188 {1 yes, 2 [{1 id, 4 bonuses, 5 duration ms, 6 price}]}. `silver_card` and `golden_card` are bought.
- **Architect**: setting 184 {1 duration in ms, 2 costume as a gift for the first purchase, 3 price {1 kind, 2 product number, 3 caption, 4 how much}, 5 renewal price,
  6 bonuses {1 kind (13 = upgrade speed), 2 fraction, 3 yes}}.
- `UserInfo.114` {1 timer {1 passed, 2 total, 3 = 3600}, 2 how many traps are being upgraded, 3 how many Tower skills are being upgraded}. With the Architect the client allows two at once,
  in the Tree always one. Renewal is possible when less than a full duration is left.
- `architect` is what is bought. The client does not read the player in the reply to 138 (field 5),
  so the patched client sets the new duration itself.
- Speeding up: a skill is 44 (field 51 {1 free, 2 skill}), a trap is 58 (field 56 {1 kind, 2 free}). From the "Builders are busy" window the trap kind does not arrive,
  and the price in it is for the one that will be ready sooner, so the server speeds that one up.
- When there are not enough orbs, the game used to open the list of orbs for real money, which is empty on a private server. The patched client leads to the ordinary shop, and in the middle of a raid and at the chests
  shows "You don't have enough orbs": going to the shop from there breaks off the raid.

## Bazaar, Star Master, wheel, blessings, races

- Bazaar: request 150, field 118 {1 kind: 1 collect, 2 throw away, 3 show, 4 replace for orbs (the client writes them off itself); 2 place from
  zero}, reply 81 {1 counter {1 places {1 `GameReward`, 2: 1 there, 2 empty; 3 frame 1-3, 4 caption under the goods}, 2 in how many ms
  new ones come, 3 how many were collected}, 2 parcels}. The reward window is a parcel of kind 71 with the reward in field 30. Setting 178 {1 after which lesson
  it is open, 2 enabled, 3 places, 4 duration in ms, 5 price of replacing, 8 how many can be collected per day (no limit here)}, `UserInfo.111` {1 goods, 2 in how many ms
  new ones come, 3 collected; without it or with a full count "We're closed"}. Without ads the client hides the button on the map, writes "We're closed" and does not give out
  the goods, so these places are fixed in the patched client (`patcher/fixes/client.s`).
- Star Master: setting 187 {1 enabled}, `UserInfo.119` (also field 17 in reply 13) {2 stars owned, 3 needed, 4 without ads, 5 ten sectors
  {1 frame 1-3, 2 `GameReward`}, 6 in how many ms they disappear, 7 window: 1 old, 2 with a wheel}. Request 196, field 143 {1: 1 spin, 2 the window was opened
  near the end of the term; 2 whether an ad was watched}, reply 68 {1 parcels}. A parcel of kind 55: 30 prize, 37 sector from zero, the client stops the wheel on it.
- Daily wheel: `UserInfo.129`, also reply 117 {1: 3 can spin, 2 wait; 2 in how many ms, 4 how many attempts are left, 6 wheel {1 number,
  2 free, 4 sectors {1 name, 2 chance in percent, 3 color "#RRGGBB", 4 `GameReward`}, 5 price {1: 2 orbs, 1 real money; 4 how much}}, 9 free}.
  The wheel is empty if the chances do not add up to 100. Requests: 214 open, 215 (field 156 {2 wheel number, 3 sector}) collect, 216 close, 217 (field 158) pay.
  The client chooses the sector itself. The button in the dungeon is there only in state 2 or 3.
- Blessing of Thieves: request 211 (field 153 {1: 1 show, 3 summon for orbs; 2 god: 1 Spherus (chance), 2 Invinsius (gold), 3 Totemius (rating)}), reply 114, also `UserInfo.128`: {1 yes, 2 price, 3 gods {1 who, 2: 1 helping, 2 resting, 3 waiting (the badge is dim, a "RECEIVE" button for an ad, grey here);
  3 {1 who, 2 percent, 3 yes}, 4 in how many ms will help again, 5 how many more ms helping, 6 and 7 done and needed to the next level, 8 level, 9 costume, 10 the level is the last one, 12 how many ms the help lasts}, 4 yes}. The costume for full
  levelling is a parcel of kind 24.
- Thieves Racing: request 202 (field 149 {1: 1 show, 2 start for orbs}), reply 111:
  - 1 participants {1 place from zero, 2 name, 3 done, 4 = 0, 5 and 11 this is me, 6 prize, 7 level, 8 number, 9 costume, 10 reached the goal}, 2 how many ms left, 3 goal kind, 4 how much is needed, 5 in how many ms the next one, 8 price of not waiting,
    9 {1 = 1, 2 tokens per one deed}, 10 matchmaking, ms, 11 [color], 12 waiting can be skipped, 13 race number, 15 in how many ms to ask again;
  - without field 15 the client sends the request nonstop. Fields 5 and 10 in a running race must be empty. The number must not repeat: the client does not announce a race it has seen;
  - the flag is `UserInfo.125` {1 number, 2 show the flag (rather than "a race is on"), 3 done, 4 needed, 5 goal kind, 6 [color]};
  - the result is a parcel of kind 100 with field 31; the place is in a reward of kind 33 {31 place from zero, 32 always 2, 33 whether the goal was reached}, without it the client writes "Unranked";
  - goals: 1 gems, 3 gold, 5 guild experience, 6 rating from rituals, 8 without dying, 9 stars, 13 retrieve gems for allies, 17 gems of a color, 18 rating of stolen ones, 19 the same for a color. The other numbers have no ready-made text.

## Thief costumes

- Costumes. Setting 110 is a list {1 id, 2 name, 3 rank (1 wood, 2 stone, 3 silver, 4 gold, 0 diamond), 4 place {1 column, 2 row}, 5 description, 6 is in the machine,
  7 price, 8 lines on how to get it}. Ids are built into the game. `UserInfo`: 75 worn, 76 owned, 77 {3 what is loaded into the machine},
  78 how full it is. Requests: 82 put on (field 84), 83 buy (83), 84 put in an item (82), 86 take out (85), 87 take out everything
  (the window was closed), 85 lever (86). Settings: 111 orbs for a duplicate by rank, 112 from which filling the lever is open, 113 weight
  of an item, 114 {1 filling, 2 chances of ranks 1-4}, 116 how many items of a kind fit. A win is a parcel of kind 24, field 10 is the id.
  The client recognizes a duplicate itself from the list of its own, so the costume is added only when the parcel has been opened. In the lesson
  there are no 84 requests, only the lever with the mark 86.1: the server counts five leaves itself and records the lesson as completed right away,
  otherwise the client will not go to the wardrobe to the new costume and gets stuck.

## Thief Pass

- Setting 172.11 {1 {1 whether it is open, 2 {1 in how many ms it starts, 2 in how many it ends}}, 2 premium price {1 kind: 2 orbs, 4 how much}, 3 how often an open window asks for fresh data, ms, 4 addition to stars from premium,
  5 main premium reward}. Between seasons 1.1 holds "no", and there is no button.
- Request 209 (field 152 {1 what to do, 2 mission number, 3 for an ad}): 1 show, 2 boost, 3 buy premium, 4 collect stars, 5 finish a mission for orbs.
- Reply 113: 1 missions, 2 when new ones come (time in ms, not the remainder), 4 reward strip, 5 whether premium is bought, 6 premium strip, 8 boost, 9 unknown, not visible on screen,
  10 addition (0.25 = 25 %), 11 parcels.
  - Mission {1 number, 2 kind, 3 difficulty 1-3, 4 needed, 5 left, 6 stars, 9 state: 1 in progress, 2 ready, 3 collected, 10 price to finish}. Kinds: 1 steal gems, 2 rituals, 3 steal gold, 4 experience crystals,
    5 guild experience, 6 rating from rituals, 7 keep rating, 8 flawless raids, 9 stars, 10 Maze, 11 skulls, 12 raids without potions, 13 retrieve gems, 14 spend Honor, 15 spend gold,
    16 and 17 steal gems of a color (colors in field 11). We give 1-15.
  - Strip {1 now, 2 total, 4 milestones {1 at how many, 2 rewards, 3 received}}.
  - Boost {1 now, 2 how many ms the last step holds, 3 how much a purchase gives, 4 price, 5 whether possible for an ad, 6 how much an ad gives, 7 steps {1 from, 2 to, 3 addition, 4 owned}}. There are exactly four steps, otherwise a crash.
- The client sells premium only through an offer that holds a reward of kind 37: without it "Buy now" in the window does not respond. The purchase is request 138,
  the window is closed only by a parcel of kind 62 in the reply; the client takes it right away with request 39.
- Rewards come in parcels 105 and 106 (premium).

## Contracts

- Player record, field 130, and reply 118 to request 218 are the same thing: {1 event number, 2 days, 3 milestones, 4 tokens, 5 when it ends (time in ms, not the remainder), 6 today's day}. No field, no button.
  - By field 5 the client remembers that the button was pressed, and on any shift draws an arrow on it again, so the server rounds it to 10 minutes.
  - Day {1 number from one, 2 tasks, 3 whether all is collected, 4 whether open}. The client places the ticks and locks itself according to today's day.
  - Task {1 number, 2 done, 3 needed, 4 tokens, 5 whether collected, 6 whether done, 7 reward, 8 kind, 9 missed (the "FAIL" button), 10 title}. By a word in the kind the client chooses where "GO" leads:
    STEAL, PASS, STAR, PERFECT, ATTACK go to raids, TOTEM, RITUAL to the totem, UPGRADE to the castle, GUILD, DONATE to the guild, LEAGUE to the league, MAZE to the Maze (the last two were not checked on a phone). Without such a word there is no button.
  - Milestone {1 how many tokens, 2 whether collected, 3 whether reached, 4 reward}. The client collects a reached one itself.
- Collecting: 219 (field 160 {1 event, 2 day, 3 task number}) and 220 (161 {1 event, 2 milestone from zero}), the reply is the player record.
- The badge on the button is how many rewards are waiting. Without them the game always drew "!" there, this is fixed in the patched client.
- The client announces a completed task with a banner at home when it sees a difference between two records. After a raid the record is cut down and has no contracts, so the server asks to refresh it.

## Daily rewards

- Request 121 without fields is collecting. Reply 60: 1 player, 2 reward, 3 how many times bigger (from two up the client writes "x2"), 4 and 5 lists of gems.
- `UserInfo.102`: 1 {1 how many days of the week are collected, 2 which day can be collected, -1 means come tomorrow}, 2 {1 keys inserted, 2 locks on the chest}.
- Setting 166: 1 milliseconds to the next reward (for the phone reminder), 2 six rewards. The seventh day, the key, the client draws itself.
- The button with a crown on the map, from level 2. Checked on a phone on 25.12.2026, together with the seventh-day chest.

## Treasure Hall

Setting 163 itself switches it on.

- `UserInfo.96` {1 saved rating, 2 gems from 1 000 000 {1 color, 2 how many}, all five colors, 3 how many perfect ones (from 2 999 997),
  4 unique gems {1 kind 1-73, 2 how many}, 5 ordinary artifacts waiting, 6 perfect ones, 7 rating that does not go into the bar}.
  The player card (reply 50) has the same: 12, 13 and 14 are fields 2, 3 and 4. A saved gem disappears, only these numbers remain.
- Setting 163 {1 emeralds per ritual and 2 price of saving {1 from what rating, 2 how much}, 3 smallest gem, 4 exchange,
  5 goods {1 id, 2 price, 3 {1 rarity, 2 how many gems}},
  6 {1 from what Treasure Hall rating, 2 how much rating per artifact}, 7 artifact kinds}. Tables 1, 2 and 6 need a row from zero.
  164 {1 unique gem kind, 2 rarity from one}: all 73 are needed. 158.5 {1 orbs per emerald, 2 with a subscription}.
- Requests: 80 (field 81 {1 gem place}) saves, 112 opens an ordinary artifact, 119 a perfect one; the reply to all is the player.
  Gems from an artifact are a parcel of kind 48, from a perfect one 44 (by the kind the client draws the artifact), reward 15 {1 kind, 2 how many}. 118 (field 104 {1 id}) -
  buy the artifact `SILVER_SPHERE`, `GOLD_SPHERE` or `PLATINUM_SPHERE` (the game also knows `RUBIES_SPHERE` with emeralds, but it was no longer sold), the reply is the player with a parcel of kind 47
  (28 is the artifact id, the picture is chosen by it),
  reward 15 or 2 {5 emeralds}. There is no exchange of unique gems (103) in 2.85: the client does not send such a request.
- Emeralds for a ritual are in its parcel, reward 2 {5 how many}. Request 20 {1 = 1, 3 = 4} buys the missing ones.
- Lessons: 32 is the introduction (third dungeon), 33 the first gem, starting from the "Ritual finished" window where there are emeralds;
  it is saved for free. The gem is dragged from the storage onto the "Save" mound. 35 is the first artifact. 36 and 37 are spells:
  without them there is no way out of lesson 37. From the third dungeon the throne leads to the Treasure Hall.

## Spells

- Requests (field 104 {1 id}): 113 learns or upgrades a permanent one, 114 boosts at the last level (we do not have it), 115 buys a temporary one. Reply 63 is the new
  list, then the client writes off the price itself, or 5, the whole player.
- `UserInfo.97` {1 permanent, 2 temporary} = {1 id, 2 effect, 3 level, 4 last level, 5 strength of the permanent one, 6 strength of the temporary one or of the boost}.
  Strength is {1 addition, 2 chance, 3 how much longer, ms}. A temporary one needs field 6 with a duration. Requests (field 104 {1 id}): 113 learn or raise the level, 114 boost, 115 take for a day.
- Setting 165 {1 how many ms before the end a temporary one can be bought again, 2 permanent, 3 temporary} = {1 id, 2 effect, 3 {1 name, 2 text},
  4 levels of the permanent one, 5 the single level of the temporary one (without it the game crashes) or the boost of the permanent one, 6 whether it can be bought (without it there is no button)}.
  In the text the client puts the chance in place of %1 and the addition in place of %2, multiplying both by a hundred: 25 minutes go as 0.25. A level is {1 price {1 {5 emeralds}, 2 {1 gem kind, 2 how many}}, 2 {1 addition, 2 chance}, 3 duration, ms, 4 experience}.
- Field 62 of any reply {1 effect, 2 addition, 3 chance} is the "SPELL EFFECT" popup with the game's own text. For effect 15 the addition is a fraction
  of the finished gem: by it the client writes under a stolen gem how much of it comes from the spell.
- Lesson 37 is `TEMPORARY_FREE_MATCHMAKING_SKIP` for free. Free totem restoration is `TotemInfo` field 5.
- Effects: 1 rating of a saved gem, 2 retrieve your own gem, 3 another's, 4 Maze, 6 theft, 7 protection, 8 discount on emeralds, 9 upgrade time, 10 trap time, 11 "Skip" for free,
  12 an extra magic item, 13 free totem restoration,
  14 a gem comes back by itself, 15 a stolen gem is more valuable, 16 reward after a raid (a parcel of kind 95, no window), 17 the layout on the first try, 18 gold limit, 19 gems of mines,
  20 potions, 21 red, 22 yellow, 23 blue, 24 green, 25 purple, 26 any color. The client itself applies only 8 and 11, the server counts the rest.

## Door stickers

- Setting 181 {1 stickers {1 id `sticker_1`...`sticker_133`, 2 tab `common`, `rare`, `legendary` or `event`, 3 how to get it, 4 price {1 = 1, 2 how much,
  3: 1 gold, 2 orbs, 3 tears, 4 emeralds}, 5 name, 6 order}, 2 price of a place, 4 how many places at first, 5 total}. The client prints the texts as they are.
- `UserInfo.112` {1 owned {1 id, 2 how many more are not on the door}, 2 how many places, 3 stuck ones {1 and 2 place, 3 rotation, 4 id}, 4 price of the next place}.
  Another player's door is rival field 23 {1 {1 and 2 place, 3 id, 4 rotation}, 2 places}. Place: a column is about 39 pixels, a row about 14, counted from the top.
- Request 166 (field 124): 1 is what to do: 1 stick or move {4 id, 2 and 3 from where, 8 and 6 where to}, 2 rotate {5 degrees}, 3 remove, 4 buy a sticker,
  5 buy a place. Reply 88 {1 whether it succeeded (1 - yes), 2 places, 6 parcels}: the client shows what was bought only when a parcel of kind 73
  (sticker) or 74 (place) arrives, and takes it right away with request 39. A sticker for which there is no place the client returns to the collection itself, even before
  the offer to buy a place, and does not tell the server about it: after the purchase it is stuck on again.

## Guilds

A guild's number is its name. `UserInfo`: 51 guilds are open (otherwise "You need to win the Wooden League in order to create and join guilds."), 23 the `GuildInfo` of your guild,
54 your place in the member list from one; the client considers itself in a guild only if both 23 and 54 are there. 49 is chat banned, 58 time to the end of
the battle, 91 {1 how many gems were stolen during this battle}, 4.6 is Honor.

- `GuildInfo` {1 name, 2 emblem, 3 level}. The emblem is an offset from the picture `guild_icon_01`: 0 and 2-17 will do, 1 means "no emblem", further in the sheet come thrones. `Guild` {1 `GuildInfo`, 2 rating, 3 required rating, 4 members, 5 = 1, 6 battles won, 7 language "ru",
  8 medals {1 which, 2 how many}, 9 {1 guild experience}}. A member is {1 player {1 id, 2 name, 3 rating, 4 level}, 2 newcomer (skips the battle), 3 rating gain during the battle,
  4 rank (a figure), 5 experience for the battle, 6 all experience donated, 7 role: 1 member, 2 deputy head, 3 head}.
  Your own bonus, the "+N" on the map above the rating, is field 59 of the player (16 in the cut-down record), it can also be negative.
- `MyGuild` {1 `Guild`, 2 members, 3 invitations (`Guild`), 5 battle {1 us, 2 them, 3 and 4 score}, 6 arena {1 battles {1 number, 2 win}, 2 battles in total,
  3 rewards, 4, 5, 6}, 7 number, 8 arena id}. There are no applications in this version: everyone with enough rating can join.
- Requests without a guild: 65 (field 70) gets reply 29 {1 recommended, 2 friends' guilds, 3 invitations}; 35 (75 {1 page from zero}) is the top, reply 21
  {1 guilds, 2 place of your own, 3 total}; 33 (78) is a search, reply 39 {1 guilds}; 34 (38 {1 name}) is another guild, reply 20 {1 `Guild`, 2 members, 5 battle, 6 arena id};
  52 (63 {1 name, 2 kind, 3 emblem, 4 required rating, 5 language}) creates one, reply 31 `MyGuild`. The price is setting 37, gold.
- Request 69 (66 {1 guild, 2 action, 3 player}), reply 32 {1 succeeded, 2 `MyGuild`, 3 the current guild: with it and 1 = no the client asks whether to leave it}. Actions: 6 join, 7 leave your own and join, 8 kick, 9 leave,
  10 hand over leadership, 11 appoint a deputy, 12 remove a deputy. A refusal is error 4 with a code: 7 and 16 no such guild, 18 full, 19 closed, 22 rating too low, 54 recently kicked, field 3 is how long to wait.
- Requests in a guild: 67 gets `MyGuild` (reply 31; without a guild it is error 4 {1 = 16}), 37 is the battle (reply 22 {1 battle}), 53 (64) saves the requirements and language.
- Chat. Settings: 88 enabled, 84 message length, 85 and 86 polling frequency, 87 how many messages to keep (without them the chat is empty and mute).
  Request 76 (77 {1 since what time}) asks for new ones, 75 (76 {1 text, 2 since what time}) writes. Reply 38 {1 server time, by it the client writes how long ago, 2 messages, newest first {1 kind,
  2 time, ms, 3 text, 4 name, 5 level, 6 words, 7 battle result {1 battle, 2 best {1 name, 2 rating gain, 3 level}}, 8 author id}}. If old messages are sent again, the list disappears.
  Kinds: 0 text, 1 joined, 2 left, 3 banished, 4 new requirements (word 1), 5 became head by themselves, 6 appointed head, 7 new level (word 2),
  8 victory, 9 defeat, 10 "Has changed the dungeon. Test it out!", 11 level dropped (word 2), 12 became deputy, 13 no longer deputy,
  14 banished by a deputy, 15 banished by the head. With fewer words than needed the game crashes.
- Battle. Setting 153 {1 gems stolen over the arena season, 2 by what factor Honor is bigger}: without it the tab crashes. 139 ranks {1 number, 2 from, 3 up to how many battles, 4 fraction, 5 number}.
- Arena. Request 108 gets reply 55 {1 arena id, 2 our score, 3 our place, 4 how many places in the arena, 6 battles left, 8 crown color (0 red, 1 white, 2 green; without it there are keys instead of the crown), 5 guilds {1 `GuildInfo`, 2 members, 3 score, 4 place}}; an empty reply
  crashes. Setting 160 {1 arenas {1 id, 2 name, 3 kind: 0 keys, 1 gauntlet, 2 mask, 3 crown, 4 step (stars, 0 for the crown),
  6 and 7 shares of guilds that go up and down (the client multiplies them by the number of places), 9 how many top ones not to demote, 8 rewards in groups {1 from which place, 2 reward, 3 chest}, above each group the client writes a header, 10 one such group for those who go down}, 2 how many battles,
  3 up to which place is gold, silver and bronze of the Crown Arena {1, 2, 3}},
  77 {1 arena id, 2 reward: Honor, which is multiplied by table 153}, 78 is what share of a guild is in the "Top Contributors" list. With the arena result (parcel 40) the client asks 108 {98 {2 {1 season, 2 arena id}}} for
  the table of the past season, then 111 for the chests, reply 58 {1 player, 2 reward from each chest}. 110 is "Crown Champions", reply 83 {1 {1 medal: 1 gold, 2 silver, 3 bronze, 2 guilds {1 `GuildInfo`, 2 members, 3 score, 4 place}}} is the past season, the "Top Guilds" tab.
- Levelling. Setting 171 {1 limit, 2 levels {1 level, 2 experience, 3 members}, 3 bonuses {1 level, 4 {1 kind: 5 ritual, 6 theft, 7 retrieval,
  8 mines, 2 percents}}}. Requests 152 and 153 are cards, reply 84 {1 {1 [{1 {1 price, 2 experience}, 2 rarity from one}]}}, rarities can be skipped; a price is {1 = 1 money (3: 1 gold,
  2 orbs, 3 tears, 4 emeralds) or 2 item (4 which), 2 how much}. 128 (108 {1 rarity}) donates, reply 69 {1 player, 2 level, 3 experience, 4 new cards}.
- Armory. Request 126 gets reply 67 {1 goods {1 id, 2 name, 3 description, 4 {1 = 1, 2 reward} or {1 = 2, 3 artifact id}, 5 price in Honor, 6 conditions {1 kind: 2 rank, 3 guild level, 2 met, 3 {1 rank}, 4 {1 level}},
  7 order, 8 department: `resources`, `artifacts`, `boosts` or `unique_items`, the game knows no others, 9 how many are left (no field means any number),
  10 in how many ms it appears again}}, 127 (104 {1 id}) is a purchase, reply 68 {1 new parcels}. The client credits the goods itself, only an artifact has a parcel.
- Parcels: 2 is the battle result {21 {1 own experience and 2 own rating for the battle, 3 win, 4 and 5 score, 6 and 7 guilds}, 3 reward}, 40 is the arena result {27 {1 season number, 2 arena, 3 new arena, 5 place, 6 wins}, 3 reward}.
  The client shows both when the guild is opened.

## Settings

- `GameConfigData`: 23 and 24 the largest and smallest number of keyholes, 25 attempt price by door levels,
  10 share of health -> stars, 12 and 13 stars -> share of gold and of chance, 68 and 73 bounds of the chance, 19 storage cells
  from the start, 46 prices of closed cells, 47 trap upgrades (4 damage, 5 price, 6 seconds), 2 experience for each level,
  15 totems (2 ritual hours, 3 the biggest gem kind, 5 teeth, 6 sockets, 8 multiplier), 59 gem color -> potion,
  60 bounds of gem kinds, 168 all the physics (whatever is missing in it the client zeroes), 105 and 106 limits of the red guard's way in the editor, 107 and 108 of the blue guard's circle radius (without them the guard does not move; exactly the smallest
  the client does not allow, so the limits are wider by one), 158 prices in orbs: 1 an hour of ritual speed-up, 2 of traps and upgrades, 3 roulette retries, 4 magic items, 5 emerald.
- Discounts. 159 {1 prices, as in 158, 3 how many ms left}. While the field is there, the client shows the "Discount Time" window, a "%" button at home and a mark at every price. A line appears in the window if the discount in percent
  (field 2 of each price) is above zero. The client takes the price of an hour as an integer and multiplies by the time itself. The roulette discount applies only in a raid: the magic item wheel shows the prices from 49.
- Setting 176 ("GIFT CENTER") the server does not send: gifts in the game are bought only for real money, through Google Play.
