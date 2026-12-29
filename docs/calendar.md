# What the original always had and what ran on a schedule

Collected on December 26, 2026. All times are Greenwich time (UTC).

Where the information comes from:
- **Stores.** In the App Store and Google Play the game has event cards with dates. Old cards were taken from the web archive: 32 snapshots of the Google Play page from January 2025 to December 2026. This is the most reliable source for dates. A store shows only the date, starting at 00:00; in the game itself the hour could differ.
- **Publisher's help** and **two fan wikis**. The first has a Russian section with 2026 screenshots of the game, it was read later than the rest and added the blessing numbers.
- **Texts of game 2.85 itself** (`assets/strings.xml` from the APK): dated news about events and labels in windows.
- **Code of client 2.85**: what the game draws for which data.

How sure we are: **exact** - stated directly in a source; **likely** - put together from several signs; **guess** - a conclusion without direct confirmation.

## Table

| Feature | Permanent or timed | Schedule | Confidence | Source |
|---|---|---|---|---|
| Contracts | By weeks, the weeks follow one another | From Tuesday 00:00 to Tuesday 00:00. Appeared in 2.84 (September 28, 2026) | exact about the days; that every week follows the previous one - likely | [App Store: December 22-29](https://apps.apple.com/us/app/id952715194?eventid=6831149961), [snapshot October 11](https://web.archive.org/web/20261011192813/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google), [snapshot December 7](https://web.archive.org/web/20261207104405/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| Thief Pass | In seasons | In 2026, 28 days and a break of about 3 days: July 1-29, until November 30, December 3-31. In 2025 seasons lasted about 31 days each. New quests every day. For December the App Store names January 2, two days later | dates exact, the break was seen once | [App Store](https://apps.apple.com/us/app/id952715194?eventid=6836663595), [Google Play](https://play.google.com/store/apps/eventdetails/4830024270286590568) |
| Big events: Living Totem, Joe's Game, Mystic Realm, Catacombs, Vault Heist | Timed, in turn | In 2026 two a week: Tuesday - Thursday (2 days) and Friday - Monday (3 days) | exact | section "Weekly rhythm" |
| Tournaments (Challenges, the flag with a gem at home) | Timed, every week | From Friday, 66 hours | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/202-challenges/) |
| Guild Craziness | Timed, several times a year | 10 days. Ended around January 31, May 1 and December 27, 2025; in 2026 seen in videos in January-February ([V4 20:50](https://www.youtube.com/watch?v=u1y4OT6eI5Y&t=1250s), [V5 13:28](https://www.youtube.com/watch?v=qYzQBBWU8wA&t=808s)) and in August ([V6 21:50](https://www.youtube.com/watch?v=wF7L0mCWm0A&t=1310s)) | length and rarity - exact, there is no pattern | [wiki](https://king-of-thieves.fandom.com/wiki/Events), [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/198-guild-craziness/), [snapshot December 24, 2025](https://web.archive.org/web/20251224032115/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| Gold Fever | Timed | Wiki: twice a year, February and November. In fact more often: May 2022, midsummer (24 hours), April 2025, April 2026, June 2026. A 5-minute start costs 5 wands, then a 30-minute rest | exact that it is timed; the dates do not follow the rule (June 2026 - according to a [player](https://www.youtube.com/watch?v=w3YkT_LF_xs)) | [wiki](https://king-of-thieves.fandom.com/wiki/Events), [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/231-golden-fever/), [screenshot, April 2026](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:Fever.jpg), in-game news |
| Color Festival | Timed | In autumn 2022 it started on Tuesdays. A ritual has to both start and end during the festival | exact; runs for at least 2 days 8 hours, that much was on the timer | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/224-%D1%81olor-festival/), 2.55 news in the game, [V6 82:50](https://www.youtube.com/watch?v=wF7L0mCWm0A&t=4970s) |
| Holidays (Halloween, Christmas, the game's birthday) | Timed, once a year | Ordinary events in holiday dress, outfits, discounts. The winter festival ended on January 3, 2025 | exact | [version history](https://king-of-thieves.fandom.com/wiki/Version_History), [snapshot](https://web.archive.org/web/20250103183809/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| Double gold mine | Timed | "For a short period of time", no other information | exact that it is timed | string `GOLD_MINE_RUSH` in the game |
| Sales | Timed | 24 hours of the roulette in raids 40% cheaper, 48 hours of ritual speed-up 10% cheaper, 48 hours of cheaper Lock Breaker Cards. The "Discount Time" window gathers discounts on ritual, traps, upgrades, roulette and magic items | exact | 2.55-2.58 news in the game (`NEWS_2_57_RESPINS_TEXT`, `NEWS_2_57_SPEEDUP_TEXT`, `NEWS_KEYCARDS_WEEKEND_TEXT_IV`), [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/95-what-are-limited-time-offers/) |
| Special Bazaar and Star Master weekends | Timed | 48 hours: the Bazaar has unique gems (White Gloves, Gold Pouches, Legendary Amulets), the Star Master needs fewer stars | exact, except the number of stars | `NEWS_BAZAAR_WEEKEND_TEXT`, `NEWS_STAR_MASTER_WEEKEND_TEXT` |
| Ticketfall, Labyrinth is shining, Costume Master | Timed | "For a short period of time", no other information | exact that they are timed | game texts |
| Thieves Racing | Permanent, each player has an own timer | A race, a rest, the next race. The rest can be skipped for orbs. There is no calendar. Appeared in 2.61. A race likely lasts 4 hours, the rest - a day | likely | [numbers.md](numbers.md), section 4; game texts; the 32 store snapshots have no races |
| Thieves' blessings (Orbeuseus, Invinsius, Totemius) | Permanent | Asked for by watching an ad, the help lasts from 5 minutes (longer with the level), each god has an own timer. With the paid pack they come by themselves. Appeared in 2.71 (February 2025) | likely; help duration - exact, the pause is unknown | [App Store, version history](https://apps.apple.com/us/app/king-of-thieves/id952715194), game texts, [screenshot of the window, April 2026](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:%D0%91%D0%BB%D0%B0%D0%B3%D0%BE%D1%81%D0%BB%D0%BE%D0%B2%D0%B5%D0%BD%D0%B8%D1%8F.png), [a player's video](https://www.youtube.com/watch?v=I-OpWvIzwVs) |
| Guild battles | Permanent, round after round | 72 hours, together with the league round | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/200-guild-battle/) |
| Guild arenas, the Crown Arena | Permanent | A cycle of 10 battles, 30 days. A late guild waits for the next cycle | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/150-arenas/) |
| Bazaar | Permanent | The goods change every 23 hours or for 10 orbs. Sometimes special ones were brought for weekends (48 hours) | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/188-bazaar/) |
| Star Master | Permanent | A spin costs stars: seven according to the help, five in 2026 videos. Sometimes for 48 hours fewer stars are needed. The number of ads per day is limited | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/197-star-master/), in-game news, [numbers.md](numbers.md) |
| Wheel of fortune | Permanent | From level 10, free once a day, then paid spins. Appeared in 2.75 (August 2025) | exact | [App Store, version history](https://apps.apple.com/us/app/king-of-thieves/id952715194), string `SPINNER_NEWS` |
| Daily quests and the Maze | Permanent | Three quests, new ones at 02:00 | exact | [wiki](https://king-of-thieves.fandom.com/wiki/The_Maze), [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/226-the-maze/) |
| Secret slot of the totem | Permanent | Needs a totem with a 12-hour ritual. The Suns themselves were only handed out at events and sold | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/195-secret-slot), [Suns](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/185-how-to-get-suns/) |
| Purple roulette | Permanent, but conditional | Only while one's own ritual is running. When paused, without a ritual and when retrieving a gem, the roulette is the ordinary one | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/152-respin-bonus/) |
| Treasure Hall | Permanent | From the third dungeon | exact | [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/154-treasure-hall/) |
| Lock Breaker Cards | Paid, last for a while | 30 days, pick stock and speed x2 with Silver and x8 with Gold. In 2022-2023 these were promotion terms (November 22 - December 7, 2022, February 14-28, 2023), and the normal term was 14 days | exact | [numbers.md](numbers.md), section 1; 2.56 and 2.58 news in the game |
| Architect | Paid, lasts for a while | 30 days for 9.99 dollars, can be extended by another 30 | exact | [wiki](https://king-of-thieves.fandom.com/wiki/Talented_Architect) |

## Weekly rhythm in 2026

Reconstructed from the store cards, all known dates fit into it except one (February 26).

| Day | What happens |
|---|---|
| Tuesday 00:00 | A short event begins (2 days). A new week of Contracts begins |
| Thursday 00:00 | The short event ends, a day without a big event |
| Friday 00:00 | A long event begins (3 days). The tournament also starts on Friday |
| Monday 00:00 | The long event ends, a day without a big event |

What ran recently:

| Dates | Event | From |
|---|---|---|
| October 9-12 | Joe's Game | [snapshot](https://web.archive.org/web/20261011192813/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| from October 13 | Living Totem | same snapshot |
| until November 23 | Catacombs | [snapshot](https://web.archive.org/web/20261120065414/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| from December 8 | Living Totem | [snapshot](https://web.archive.org/web/20261207104405/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| from December 11 | Vault Heist | [snapshot](https://web.archive.org/web/20261210021659/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| until December 17 | Joe's Game | [snapshot](https://web.archive.org/web/20261216193402/https://play.google.com/store/apps/details?id=com.zeptolab.thieves.google) |
| from December 18 | Catacombs | same snapshot |
| December 25-28 | Mystic Realm | [App Store](https://apps.apple.com/us/app/id952715194?eventid=6831189925) |
| December 29-31 | Catacombs | [Google Play](https://play.google.com/store/apps/eventdetails/4828259084458524104) |

- There is no strict order. The wiki names the usual one: Living Totem, Joe's Game, Mystic Realm, Catacombs, Vault Heist, and adds that it was broken.
- In 2025 events ran without empty days: Tuesday - Friday and Friday - Tuesday.
- In 2021-2022 there was one event a week: Thursday 10:00 - Monday 19:00. The [wiki](https://king-of-thieves.fandom.com/wiki/Events) says so, and the game's news for February and May 2022 says the same.

## Answers to questions

### Contracts: are the tasks of past days lost
**Most likely the unfinished ones were lost at the end of their day. This is not stated directly anywhere.**

What was found in client 2.85:
- A task button has five states: "Claim", "Done", "Locked", **"Fail"**, "Go".
- "Fail" appears only on a flag from the server, and it outranks the other states. It is almost certainly field 9 of a task: of the three yes/no fields only this one has no other purpose.
- The game itself closes the days that have not come yet. It does not close past days by itself: without the flag they keep "Go" or "Claim".

Conclusion (a guess, but a strong one): since a task has "Fail", the original server marked that way what was not done in time. A task has one term - its day: after the week ends the window is gone.

Whether a **finished** but unclaimed task could be claimed the next day is unknown. The client allows it if there is no flag.

### Thieves' blessing
- It is not a calendar event but a permanent feature. None of the 32 store snapshots has it among the events. A player in May 2026 advises upgrading it to the maximum with ads and calls the bonus permanent.
- Nothing changes by day of the week. There are three gods, each with an own timer.
- **Numbers from a [screenshot of the window](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:%D0%91%D0%BB%D0%B0%D0%B3%D0%BE%D1%81%D0%BB%D0%BE%D0%B2%D0%B5%D0%BD%D0%B8%D1%8F.png)** (Russian wiki, uploaded on April 8, 2026):

  | God | Help | Level on the screenshot | Bonus | Lasts | To the next level |
  |---|---|---|---|---|---|
  | Totemius | rating of stolen gems | 3 | +9% | 5 minutes | 3 times |
  | Orbeuseus | chance to steal a gem | 1 | +7% | 5 minutes | 2 times |
  | Invinsius | stolen gold | 1 | +7% | 5 minutes | 2 times |

- The bonus grows by 1% per level, there are 24 levels, the duration grows with them: from 5 to 25 minutes ([numbers.md](numbers.md), section 11). Under each god there is a "Receive" button with an ad.
- How long to wait for the next help was not found.
- **There was another, old "Blessing of Thieves"**, and that one is timed: the "Age of Open Doors" promotion, during which gems were retrieved without lock picks. Texts about it remain in the game (`EVENT_RETRIEVE_...`). Possibly it is this one that is remembered as scheduled.

### Thieves Racing
- Exact (rules in the game itself): whoever reaches the goal earlier gets the better prize; a race ends when all prize places are taken or the time runs out.
- Three compete, both in the videos and on the [Russian wiki](https://king-of-thieves.fandom.com/ru/wiki/%D0%93%D0%BE%D0%BD%D0%BA%D0%B0_%D0%B2%D0%BE%D1%80%D0%BE%D0%B2).
- Exact: after a race the game shows "Next Thieves Racing will start in ..." and a button to start now for orbs.
- Likely: there was no common start day, each player has an own countdown.
- Time, goals and prizes are in [numbers.md](numbers.md), section 4.

### Guild battles
- **When contribution counts.** From the start of the round: the [help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/200-guild-battle/) and the rules in the game say the same. What was earned earlier does not count.
- **Alternation.** There is no preparation and no break. The help says directly: at the start of a new round a guild [is assigned a rival automatically and the battle begins](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/196-guilds/). A round is 72 hours and ends together with the league round. An arena cycle is 10 battles and exactly 30 days, that is 10 times 72 hours: there is no room for a noticeable break.
- **"Looking for a match. Guild battle will begin soon!"** The client has this label. The game shows it when the server sent a guild without a battle. How long it lasted was not found. Judging by the help and the calculation above - not long, while the pair is being picked (a guess). Also, a new guild does not take part in battles for some time, its label could stay longer (also a guess).
- **Did contribution count during the search.** There is no direct answer. Guess: yes, because the count goes from the start of the round, not from the appearance of the rival.
- A newcomer skips the round they joined in. Exceptions: the first guild ever, or a guild with fewer than five members ([help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/232-guild-newcomers/)).

### Theft roulette: what is on the losing field
**Neither the screenshots nor the descriptions show guild experience (GXP), Honor or other guild rewards there. But the icon looks very much like a guild one, which may be where that memory came from.**

| When | Field color | What is drawn | What the player gets |
|---|---|---|---|
| One's own ritual is running | purple | a pink circle with a totem and a number, for example "+91" | a bonus to the rating of one's own ritual |
| No ritual of one's own, it is paused, or this is a gem retrieval | maroon | a cross | nothing |

- Sources: help [Spinner](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/190-spinner/) and [Respin Bonus](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/152-respin-bonus/), wiki [Attacking](https://king-of-thieves.fandom.com/wiki/Attacking).
- What it looked like: [screenshot with the purple field and "+91"](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:Screenshot_20180221-142807.jpg) (February 2018), [screenshot with the cross](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:%D0%A0%D0%BE%D1%83%D0%BB%D0%B5%D1%82%D0%BA%D0%B0.JPG) (also February 2018), [recording with the cross](https://king-of-thievez.fandom.com/wiki/File:Spinner1.gif) (2022).
- The bonus depends on the other player's gem and the number of respins: 5% of its rating without a respin, then 10, 20, 40, 55, 65, 72, 75, 78 and 81%. If the ritual is cancelled, it is lost. A gem cannot be raised above 999 999 this way.
- **Why it looks like a guild thing.** In the guild window the ritual bonus is marked by [the same pink circle with a totem](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:Screenshot_20180221-092827.jpg). There is one difference: there the totem's eye is empty, while on the roulette the eye holds a blue gem.
- **The second addition at the totem** is the guild level bonus (Totem Gem Bonus). It is added to the finished gem and has nothing to do with the roulette. On a [screenshot of the totem](https://king-of-thieves.fandom.com/ru/wiki/%D0%A4%D0%B0%D0%B9%D0%BB:Screenshot_20180221-141721.jpg) the same circle and "+4000" stand next to the future gem 64 498. Back then it was a fixed number, later it became a percentage: from 1% at guild level one to 20% at level forty and 35% at level forty-five ([Guilds](https://king-of-thieves.fandom.com/wiki/Guilds)).
- A guild has four such bonuses: to the ritual, to the stolen gem, to the retrieved gem and to the gem from the mine ([help](https://nazara.helpshift.com/hc/en/4-king-of-thieves/faq/105-what-is-a-gem-rating-bonus/)). The bonus to the stolen gem is added only if the gem was obtained.
- The third possible addition is the "Enhanced Totem" spell: with some chance the gem's rating grows after the ritual (game text `SPELL_TEXT_RITUAL_BONUS`).
- Not found: a screenshot of the purple field newer than 2018. The help describes the same look.

## What the game shows when there is no event
| Feature | What is seen |
|---|---|
| Contracts | No button if the server sent no record (`protocol.md`) |
| Tournaments | A different flag icon; tapping it gives the results of the last one and a note on when to check back, with a date |
| Thieves Racing | A timer to the next one and a button to start for orbs |
| Guild battle | "Looking for a match. Guild battle will begin soon!" |
| Bazaar | "We're closed" and "New options in" |
| Living Totem and similar | "There is no championship yet", after the end - "The event has ended" |
| Color Festival | "Event has ended", the amount collected can be viewed |

## How our server differs
Numbers that the sources did not have are collected in [invented.md](invented.md). Time is UTC.

**As in the original**
- **Big events.** Two a week: from Friday for 3 days and from Tuesday for 2 days, starting at 00:00. The order is the usual one from the wiki, in a cycle; counted from the Mystic Realm of December 25, 2026.
- **Tournament.** Every Friday from 09:00, 66 hours ([events.md](events.md)).
- **Pass.** 28 days and a 3-day break, new missions every day.
- **Contracts.** A week starting on Tuesday. What is not done on its day is lost ("Fail"), what is done can be claimed until the end of the week.
- **Guild Craziness** runs for 10 days, as there.
- **Races.** Each player has an own countdown: a 4-hour race, a day of rest, three participants.
- **Blessings.** 24 levels, from +7 to +30%, from 5 to 25 minutes.
- **Guild battles and arenas, Bazaar, quests, Wheel, Architect and Lock Breaker Cards** - the same terms as in the table.

**Different**
- There are no ads. What was given for watching one costs orbs here, comes by itself or is given once a day.
- Big events always go in the same order, while there it was broken.
- A new day, and with it a week of Contracts, begins at 02:00 together with the quests, there - at 00:00.
- Blessings come by themselves while the map is open; earlier than that - for orbs.
- The Architect, Lock Breaker Cards, Premium Pass and skin doors are sold for orbs, not for money.

**Rare events** are collected into a yearly calendar based on the 2025-2026 runs, the festival dates are set by eye. They start at 00:00 and end after 3 days, Craziness after 10.

| When | What |
|---|---|
| January 12 | Blue gem festival |
| January 21 | Guild Craziness |
| February 14 | Gold Fever |
| March 16 | Red festival |
| April 10 | Gold Fever |
| April 21 | Guild Craziness |
| May 18 | Yellow festival |
| June 12 | Gold Fever |
| July 6 | Green festival |
| August 3 | Blue festival |
| August 17 | Purple festival |
| October 5 | Festival of any one color |
| November 13 | Gold Fever |
| December 17 | Guild Craziness |

**The postcard festival** comes four times a year: the winter one December 19 - January 3, the Love Anniversary February 7-16, the Birthday February 19-28, the Solstice June 19 - July 4. Only the end of the winter one is known exactly.

**Weekend events** start on Saturday at 00:00, each week the next one in the cycle. They last 48 hours, the roulette one 24. The order is made up, as are the discounts where the game has no number ([invented.md](invented.md)).

| Week | Event | What it gives |
|---|---|---|
| 1 | Discount Time | roulette -40%, ritual, trap and upgrade speed-up and magic items -10% |
| 2 | Special Star Master event! | a spin for 3 stars, a Legendary Amulet in the rarest sector |
| 3 | Mines are overcharged! | the gold mine is twice as fast |
| 4 | Thief's boon! | roulette in raids -40% |
| 5 | Special Bazaar event! | the counter is restocked at once, with White Gloves, Gold Pouches and Amulets on it |
| 6 | Ticketfall! | tickets drop twice as often, the booster comes with 20 instead of 10 |
| 7 | Totem rush! | ritual speed-up -10% |
| 8 | Costume Master! | the rare sectors of the Star wheel hold outfits not yet owned |
| 9 | Special Lock Breaker! | Lock Breaker Cards at half price |
| 10 | Labyrinth is shining! | tears and Maze wheel prizes are doubled |

The server owner can start any event and the tournament early: commands `fair`, `rare`, `feast`, `rush` and `cup`.

## What could not be found out
- Contracts: direct confirmation that past days were lost; whether yesterday's finished tasks can be claimed; the access level; numbers and rewards.
- Blessings: how long to wait for the next help.
- Guild battles: how long the match search label stayed and whether contribution counted during that time.
- Double mine: when and for how long it was turned on. Color Festival: the exact length.
- The exact start hour of events in 2026: a store shows only the date.

Where we did not look: Reddit blocks this browser, and Discord and Facebook need signing in. The numbers were most likely discussed in the game's Discord: only someone with an own account can look there. The numbers are also visible in the official game itself, in the windows of races, blessings and contracts.
