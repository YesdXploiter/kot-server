# The "Random Traps" set and the two ready-made sets

Collected on December 26, 2026 from two fan wikis, the publisher's help, the texts of the 2.85 game and videos. Prices by dungeon and links to the videos are in [numbers.md](numbers.md), section 10. What was not found is marked as such: there are no guesses here except where the word "guess" appears.

## In short
- The "Random Traps" set costs **1 emerald**.
- One more spin: **20 orbs**, with one held trap 75, with two 135. The price does not grow from spin to spin.
- The prices of the two ready-made sets grow with the dungeon number: the common one is paid in gold, the Pro one in orbs.

## Prices of the three sets
| Set | Price | What is inside | Source |
|---|---|---|---|
| Common Set | gold, 10 000 on the screenshot | Usually three different traps and a ready-made easy layout | [screenshot, 2022](https://king-of-thieves.fandom.com/wiki/File:DungeonTraps1.png), [Dungeons](https://king-of-thieves.fandom.com/wiki/Dungeons) |
| Pro Set | orbs, 100 on the screenshot | Three different ones or two identical and one other, a ready-made hard layout | same |
| Random Traps | 1 emerald | Three random traps without a layout | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/56-can-i-choose-what-traps-to-set/), [Resources](https://king-of-thieves.fandom.com/ru/wiki/%D0%A0%D0%B5%D1%81%D1%83%D1%80%D1%81%D1%8B) |

- The help names three currencies for the three sets: gold, orbs and emeralds. The description of the emerald in the game says the same: emeralds are needed to save gems and to get random traps (`EMERALD_DESC`).
- Once, in the tutorial about moving, the Pro Set is given for free (`TUTORIAL_MOVE_IN_CHAT_10`).
- Whether the price differs between moving in and changing the set later is not written. Ready-made sets are [bought anew](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/57-if-i-buy-a-set-of-traps-will-they-apply-to-the-next-dungeon/) every time.

## One more spin
| Traps held | Price | Source |
|---|---|---|
| 0 | 20 orbs | [screenshot, 2022](https://king-of-thieves.fandom.com/wiki/File:DungeonTrapsRandom.png): none of the three "HOLD" buttons is pressed |
| 1 | 75 orbs | [numbers.md](numbers.md) |
| 2 | 135 orbs | same |

- Held traps stay, only the others change ([Dungeons](https://king-of-thieves.fandom.com/wiki/Dungeons), `RANDOM_TRAPS_HELP1`).
- There is no free spin in the sources. The first three are included in the price of the set.
- Something else is free: **opening the window of a bought set again**, as long as you have not moved (`RANDOM_TRAPS_HELP3`).

## Which traps drop
- The wiki names four as exclusive to this set: Bloodhound, Roaster, Electro Cannon and Warder ([Roaster](https://king-of-thieves.fandom.com/wiki/Roaster), [Warder](https://king-of-thieves.fandom.com/wiki/Warder), [Electro cannon](https://king-of-thieves.fandom.com/wiki/Electro_cannon)).
- About the Warder the help says otherwise: it can also turn up [in the two ready-made sets](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/165-new-trap---warden/).
- Ordinary traps drop too: the screenshot of the window shows the red and blue guards. There is no full list and no chances.
- The Spider appeared in 2.68 in the ready-made sets as well from the start. The game's news says so (`NEWS_TEXT_2_68`).

## What never happens
- **Three identical** ones are impossible, two identical are possible. This is written in the game window and in the [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/56-can-i-choose-what-traps-to-set/).
- Some traps also have their own limit: the game has the text "You can't get another ..." (`RANDOM_TRAPS_RESTRICTIONS`). There is never a second Spider ([numbers.md](numbers.md)); about the others **nothing was found**.
- The [King Of Builders](https://king-of-thieves.fandom.com/wiki/King_Of_Builders) page says "no more than one Roaster and one Electro Cannon". It cannot be trusted: it is a player's invention about a different game, and it is labeled so there.

## When the set is available
- It appeared in update 2.24, in early 2018 ([Version History](https://king-of-thieves.fandom.com/wiki/Version_History)).
- The sources give no dungeon number. There are two conditions from the game's texts:
  - first a gem must be saved in the Treasure Hall (`RANDOM_TRAPS_STOP2`), which opens [from the third dungeon](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/154-treasure-hall/);
  - the set opens after moving into a new dungeon (`RANDOM_TRAPS_STOP1`).
- Guess: so not earlier than the fourth dungeon, if the gem was saved in the third.

## What about the layout
- The random set has no ready-made layout, you place the traps yourself ([help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/56-can-i-choose-what-traps-to-set/), `RANDOM_TRAPS_HELP2`).
- With the other two sets the layout comes together with the traps.
- The set can also be changed later, in dungeon edit mode (the same help article).
- The set works only in this dungeon. In the next one it is [bought anew](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/57-if-i-buy-a-set-of-traps-will-they-apply-to-the-next-dungeon/).
- What happens to the old layout if the set is changed to the random one is not written.

## In this server
The code is `server/src/rules/random_traps.rs`, `game/random_traps.rs` and `gives` in `game/home.rs`.
- Prices are as in the videos: 1 emerald for the set and 20, 75, 135 orbs for a spin.
- All fourteen kinds drop. The chances are equal, no more than two identical, one spider. Bloodhound, Roaster, Electro Cannon and Warder appear only here, the others also in the ready-made sets.
- The set is given from the second dungeon and only after a gem has been saved in the Treasure Hall in an earlier dungeon. A bought set stays until moving.
- You can buy the set and spin without touching the dungeon: the traps go into it on the "USE TRAPS" button. The server tries twelve layouts in which the dungeon can be passed and takes the hardest one, and after that the owner moves the traps. It cannot be applied while a trap is being upgraded.

## Where we looked
Both wikis with their pages, discussions, forum and screenshots, the Russian section of the first wiki, the whole publisher's help (187 articles), the game's texts, a web search. The videos the prices were taken from are named in [numbers.md](numbers.md).
