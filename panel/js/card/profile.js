/* Account numbers and things. */
import {$} from "../lib/dom.js";
import {brief, capital, number} from "../lib/text.js";
import {caption, tell} from "../lib/tips.js";
import {choices} from "../lib/menu.js";
import {card, leagues, rules, seats} from "../state.js";
import {CASTLE, POTIONS, TRAPS} from "../names.js";
import {counters} from "./counters.js";
import {edit, edited, field, gemsNow, valueOf, vaultNow} from "./draft.js";

const worthNow = () => gemsNow().reduce((sum, gem) => sum + gem.value, vaultNow());
const grow = (item, have, need) => item.style.setProperty("--share", need ? Math.min(1, have / need) : 1);
/* a league closed to such gems is locked and says why */
const leagueLines = () => leagues.map((text, n) => {
  const goal = card?.goals[n];
  return {value: String(n + 1), text, side: goal ? `up to ${brief(goal)}` : "", why: goal && worthNow() >= goal && `gems must be under ${brief(goal)}`};
});
export function showProfile() {
  const form = $("profile"), set = edited(), now = {};
  showLevels();
  showThings();
  for (const input of form.elements) {
    const {name, dataset: {key}} = input;
    if (!name) continue;
    now[name] ??= valueOf(card, name) ?? "";
    const was = key ? now[name][key] ?? "" : now[name], value = String((key ? set[name]?.[key] : set[name]) ?? was);
    if (input.max && +was > +input.max) input.max = was;           /* what was earned in the game may stay even if above what the panel gives */
    if (input.value !== value) input.value = value;
    (input.closest(".field, .amount") || input).classList.toggle("edited", key ? key in (set[name] || {}) : name in set);
  }
  field("home").required = card.home !== null;                     /* a dungeon set up before the current list lives without a number */
  caption(field("home").closest("label"), card.home === null ? "Dungeon, not in the list" : "Dungeon");
  showRating();
  const level = field("level").closest("label"), left = card.xp_needed;
  caption(level, `Level. XP ${number(card.xp)}${left ? ` of ${number(left)}` : ""}`);
  grow(level, "level" in set ? 0 : card.xp, left);
  caption($("picks"), `Lock picks. Refill on their own up to ${card.picks_most}`);
  grow($("picks"), +field("picks").value, card.picks_most);
}
function showRating() {
  const set = edited(), seat = seats.get(card.id), worth = worthNow(), goal = card.goals[field("league").value - 1], over = !!goal && worth >= goal;
  tell($("rating"), worth);
  grow($("rating"), worth, goal);
  caption($("rating"), over ? `Not allowed in this league: gems must be worth less than ${number(goal)}` : goal ? `Rating. Next league from ${number(goal)}` : "Rating");
  $("rating").classList.toggle("bad", over);
  $("rating").classList.toggle("edited", "gems" in set || "vault" in set);
  choices(field("league"), leagueLines);
  $("seat").hidden = $("season").hidden = !seat;
  if (seat) tell($("seat"), `${seat.place} / ${seat.table.members.length}`);
}
function showLevels() {
  const upgrades = tree => rules.castle.filter(one => one.tree === tree).map(({id, title, most}) => ["castle", id, CASTLE[id] || "other", title, 1, most]);
  counters($("levelBox"), [["Set", [["trap_set", "", "dice", "Trap set", 1, rules.most.sets]]],
    ["Traps", card.traps.map(({kind, title}) => ["traps", String(kind), TRAPS[kind] || "other", title, 1, rules.traps.find(one => one.kind === kind).most])],
    ["Tower", upgrades(false)], ["Tree of Tears", upgrades(true)]]);
}
function showThings() {                                            /* an event section exists only while the player takes part */
  const {most} = rules, {stuff} = card, feast = rules.feasts.find(one => one.id === stuff.feast), one = (name, kind, title, limit = most[name]) => [name, "", kind, title, 0, limit];
  counters($("thingCounts"), [
    ["Potions", rules.potions.map(({id, title}) => ["potions", id, POTIONS[id] || "other", title, 0, most.things])],
    ["Artifacts", rules.artifacts.map(({kind, title}) => ["artifacts", String(kind), "artifact", capital(title), 0, most.things])],
    ["Maze", [one("tears", "tear", "Tears"), one("key", "maze", "Key parts"), ...stuff.quests.filter(quest => quest.open).map(({slot, title, need}) => ["quests", String(slot), "task", title, 0, need])]],
    ["Daily reward", [one("days", "gift", "Days of week collected"), one("weeks", "chest", "Weekly keys, total", most.things)]],
    ["Days left", [one("architect", "hammer", "Architect"), one("silver_card", "keyMore", "Silver Lock Breaker Card", most.architect), one("golden_card", "keyFast", "Golden Lock Breaker Card", most.architect)]],
    ["Other", [one("tokens", "token", "Friend tokens"), one("glory", "glory", "Honor"), one("solo", "map", "Levels completed"), one("stars", "star", "Wheel stars"), one("spins", "wheel", "Wheel spins used"), one("restored", "ritual", "Totem restores")]],
    ["Secret slot", [one("suns", "sun", "Suns"), one("strong", "sun", "Supersuns"), one("secret", "ritual", "Failed attempts")]],
    ["Blessings, times helped", rules.gods.map(({id, title}) => ["blessings", id, "wand", title, 0, most.blessings])],
    ["Thieves Racing", [stuff.run ? one("race", "outcome", `${capital(stuff.run.title)}, tokens out of ${number(stuff.run.need)}`, stuff.run.need) : one("pause", "clock", "Rest before next, min")]],
    ["Thief Pass", stuff.pass === null ? [] : [one("pass", "star", "Season stars"), one("premium", "ticket", "Premium", 1), one("boost", "wand", "Boost points"),
      ...stuff.missions.filter(task => task.open).map(({id, title, need}) => ["missions", id, "task", `${capital(title)}, out of ${number(need)}`, 0, need])]],
    ["Contracts", stuff.fame === null ? [] : [one("fame", "token", "Tokens this week"),
      ...stuff.contracts.filter(task => task.open).map(({id, day, title, need}) => ["contracts", id, "task", `Day ${day}: ${title}, out of ${number(need)}`, 0, need])]],
    [stuff.fair?.title, stuff.fair ? [one("tickets", "ticket", stuff.fair.ticket, most.things), ...stuff.fair.id === "vault" ? [] : [one("points", "flag", "Championship points"), one("booster", "wand", "Booster step")]] : []],
    ["Gold Fever", stuff.fever ? [one("sticks", "wand", "Magic wands", most.things)] : []],
    [feast?.title, feast?.coins.map((title, n) => ["coins", String(n), "gift", title, 0, most.things]) || []],
    ["Postcards", feast?.cards.map(({id, title}) => ["postcards", String(id), "letter", title, 0, 2]) || []],
    ["Tournament", stuff.cup ? [one("score", "cup", stuff.cup, most.points)] : []]]);
}
$("place").onclick = () => {                                       /* any other from the list */
  const others = rules.homes.filter(number => number !== +field("home").value);
  edit("home", others[Math.floor(Math.random() * others.length)]);
};
