# What the original shows (King of Thieves 2.85)

Recorded on December 23, 2026 from the screen of the official game, new player, tutorial.
Only what is shown on screen or in the game's own events is listed here. No names of other players.

## New player
- Level 1, 500 gold, 20 orbs, 10 lock picks.
- Thief health 40 (MULTI_LEVEL_WON event: hp_left 40 with no damage taken).
- Rating 0, Wooden league, the place in the table is shown on the cup.

## Tutorial order
TUTORIAL_STEP_COMPLETED event, steps in order:
1_name_added, 1_firstdungeon_shown, 1_firstdingeon_completed, 1_seconddungeon_completed,
1_home_pressed, 1_raiting_button_pressed, 1_back_button_pressed, 2_totem_pressed,
2_attack_pressed, 2_door_unlocked, 2_enemy_dungeon_completed, 2_spinner_completed,
2_ritual_started, 3_edit_moved, 3_edit_completed, 3_gold_collected, 3_trapupgrade_started,
3_user_gem_stolen, 3_retrieve_pressed, 3_retrieve_completed, 3_trapuppgrade_accelerated
(this is how the game itself spells it), 3_ritual_ends, 3_secondritual_started, 3_secondritual_accelerated,
4_missions_started. After this the shop, log, friends, guilds and mail open.
Up to that point there is not a single gift window: right after the name comes the first dungeon.
Between the name and the first dungeon the future home with the shop and buttons is visible for a split second; the game itself does this ([V1 0:54](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=54s)).
The first home is not the same for everyone. Three were seen, they are in `content/lessons.json`: the home from this recording, number 2 ([V1 13:20](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=800s)) and a home from the 2018 version
([video](https://www.youtube.com/watch?v=TC5VPgFxjOA&t=330s)). The second one also differs: 53 in this recording and a home without a number in V1 ([15:46](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=946s)), for us it is 104.

## What opens for a newcomer and when
From video V1 (January 2026 version, the game from the very beginning). The lesson number from the protocol is in parentheses.

| What | When | Where seen |
|---|---|---|
| Blessing of Thieves (icons are dim until you ask for help yourself), Star Master (0 of 5 stars) | at once, on the very first map | [4:10](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=250s) |
| Shop, logs, friends, mail | after the missions lesson (24) | [10:02](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=602s) |
| "%" discount at the top | with the first raid after it | [11:15](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=675s) |
| Joe's Bazaar | after the lessons on the throne (12) and the new outfit (28) | [22:55](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=1375s) |
| Thief Pass, the "Free" mark on the shop | after the lesson on the outfit machine (19) | [30:36](https://www.youtube.com/watch?v=FBEqFUmdUDw&t=1836s) |
| Race, big event, festival | the next login at level 5; in the same session where it is reached they are not there yet | [V2 0:04](https://www.youtube.com/watch?v=xNrTtU_uE9E&t=4s) |
| Tournament | level 5, new dungeon | [V2 16:18](https://www.youtube.com/watch?v=xNrTtU_uE9E&t=978s) |

## The first dungeon of your own
Screen 2400x1080, one cell = 216 pixels (128 map units).
- Two level 1 saws in the room and a spare one outside.

## The totem of the first dungeon
- 3 teeth, 1 gem socket. Storage: 9 cells and 3 closed ones.
- A ritual with one gem of 100: the reward is a gem of 200 and a "gold x2" potion, time 30 minutes,
  speeding up at once costs 5 orbs.

- Each finished ritual breaks one tooth (3 -> 2 -> 1): first the middle one, then the right one. After the ritual there is a "New standing" window.
- A ritual with one gem doubles it: 100 -> 200 (30 minutes), 200 -> 400 (4 minutes),
  400 -> 800 (4 minutes). A "gold x2" potion comes with the gem. The speed-up button for the last
  minutes says "Free", but the confirmation window asks for 1 orb.
- After the third ritual the totem is destroyed: the window says it is depleted and that you can move to a new
  dungeon by tapping "Move next". The league place rose from 15 to 11.

## The second dungeon (offered for moving)
- Totem: 5 teeth, 2 sockets. A door with 4 keyholes. No traps on the preview.
- Order: reward for the third ritual -> "New standing" window (league table) -> the totem crumbles -> Jeffy: totems
  are fragile, let's move there -> "Let's move to a new, better dungeon!", the "Move next" button (with a cart) ->
  preview "Make this dungeon your new home.", "Tap to move in". We did not go further in the original: the window with trap
  sets and the prices are known only from the game's code.

## League
- Wooden league (Jace): collect 61,000 rating OR be among the first by the end of the term (timer).
- Rewards: places 1-4 cup + 50 orbs + 50,000 gold; 5-10 cup + 20 orbs + 25,000 gold;
  below place 10, 1,000 gold. Rating = sum of gems.
- At the top a row of cups of five leagues, sections: League, Best players, Friends, Invite, Tips.
- Place at rating 100, 200, 400 and 800: 20, 17, 15 and 11. The season ended at exactly 01:00 UTC, its length is unknown.
- "New standing" window right after the reward for the third ritual: your own row on top and the next four below it.

## Map
- Next to the home there is single-player level 1 (three stars), the wheel of fortune opens at 5 stars.

## The first robbery (tutorial)
- A door with 4 keyholes, each attempt costs 1 lock pick. The first one was false, the lock opened on the second.
- Two level 1 saws, 3 green crystals (experience), 5000 gold, a gem with rating 100.
- 3 stars if you never die. Chance to steal the gem 50% (event: chance 0.5).
- The gem of 100 is yellow, in the only socket.
- Health bar: the stars are at 0, 27 and 69% of its length, a little key (flawlessness) at the end.
- A flawless break-in gives 2 lock picks. The first roulette retry is free.

## Thief movement
- Running 186 pixels per second at a screen width of 1200; a jump is 0.67 s, 112 long, 74 high.
- Exact numbers and trap movement, from the game's code: [physics.md](physics.md).

## Editor
- A grid cell is 108 pixels = 64 map units, the field is 14 by 8, from (444, 84) to (1956, 948).
- The spare saw was moved into the room. Saving without a test run,
  window "Your dungeon was successfully saved."

## Mine
- Appears in the tutorial after the editor, before the trap upgrade. It stands inside the left block (center 1200, 624).
  The first collection gave 1678 gold (5500 -> 7178).

## The "Saw" trap (ROUND in the game's events)
- Level 1 -> 2: 3000 gold (event), 30 minutes, damage 5 -> 6. Free in the tutorial.
- Level 2 -> 3: 6000 gold, 30 minutes, damage 6 -> 7.
- Speeding up 30 minutes costs 5 orbs. The look changes at levels 7, 15, 36.
- All saws are upgraded at once, during the upgrade they do not work.

## Gem theft and retrieval
- Order: "Someone broke into your dungeon!" -> a thief runs through the home -> log -> "Retrieve" -> a door with 4 keyholes
  -> the run -> the gem in the first cell -> the gem into the totem -> the "Resume" button. No lock picks were spent on the lock (10 -> 10).
- The ritual is paused after the theft, the rating drops by the gem's value (100 -> 0).
- Time bar: before "Start" it is empty brown with the label "Time: 30m", during the ritual a green part grows from the left,
  on pause the passed part is gray, label "Paused", button "Resume".
- The roulette on this run shows 30%, there are only 3 crystals in the chest.
- Defence log: who, when, gem, gold, stars, lock picks, deaths, a "Retrieve" button.
  The caption explains that retrieve attacks are not real attacks: you get back a copy of your gem.
- The retrieval dungeon (tutorial scenario): two level 2 saws (damage 6), 3 crystals, 0 gold.
  A death took 6 health (40 -> 34), and it was still 3 stars after that.
- The totem on a gem retrieval run has one eye, it holds only the stolen gem (according to a player). How much gold is there is unknown:
  the server puts into the chest as much as the thief who owns the home would show in an ordinary raid, but nothing is taken from them. The game itself removes the number on the chest during this
  run (`TotemSkin`: raid kind 3), the coins are visible only when the chest is opened.
- The bonus to a retrieved gem is given by the guild of the one who retrieved it ([publisher's help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/201-retrieve-logs)).

## Players raiding each other (from the game's texts and code, not from observation)
- While a home is being robbed, its owner cannot enter: an "Attack" window, "... is attacking your dungeon right now, please wait.", a
  "try again" button. No time limit was found in the code, in the texts or online.
- You cannot attack someone who is online, under a shield or already under attack: each case has its own message.
- "Revenge" is a real attack. "Retrieve" is not: after it the button disappears. The game's texts have "Retrieved" and "Failed" badges, but the server owner does not remember them in the game, and we do not show them.
- On login after raids the game itself opens "Defense Results" with the list "Your dungeon was raided by:", and their number is lit on the log button.
- Thieves who die leave skulls, which pay gold; a castle upgrade increases it.
- Only a gem that takes part in a ritual can be stolen ([publisher's help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/25-what-gems-can-be-stolen/)).

## Guilds (from the [publisher's help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/) and the game's texts, not from observation)
- They open after the Wooden league. Creating your own costs 200,000 gold. From 25 to 30 places, level up to 45, after 40 a contribution is needed.
- A battle every 72 hours against a random guild. The members' rating gain is counted; only the winners get a reward, and it
  depends on how many gems the thief stole during the battle. Whoever joins in the middle of a battle misses it.
- Arenas: Keys, Glove and Mask with 4 tiers each, then Crown. An arena has 25 guilds and 10 battles: places 1-6 move up, 15-25 move down.
- Ranks by number of battles: Newcomer, Apprentice (1), Initiate (2), Regular (4), Trusted (6), Elder (8). The rank decides how many
  arena chests you can get: up to 0, 2, 5, 7, 9 and 10; there are never more of them than wins.
- By the rules in the game itself: the largest reward for a battle depends on the arena, and there are three Crown Arenas, running at the same time (we have one).
- Arena chests are opened by a tap, one per win. The game shows the results of the battle and the arena when the guild is opened.
- One leader and one deputy. Leaving burns all Honor. Season winners get special outfits.

## After the tutorial
- Jeffy's missions: the first is "Finish 1 totem rituals", reward 20 orbs.
- Door: 4 keyholes and ward stickers (one each of 4 kinds are there at once), sticker slot 0/1.
- Editor after the tutorial: "Skins" and "Save" buttons.
- Mine: about 5 minutes after the first collection 127 gold had accumulated.
- Map: "Find a Match", thieves' blessings (3), single-player levels, the wheel at 5 stars.
- Next to level 1 on the map there is a boarded-up mine entrance. The first map is yellow, a desert with cacti.
- The door and the chest of level 1 hang on ledges with no floor.
- Single-player level 1: a chest of 500 gold, 2 level 1 saws, 3 crystals, 4 keyholes.
