/* Home: shield, throne, skin, Bazaar. */
import {$, changed, make, press, put} from "../lib/dom.js";
import {span} from "../lib/text.js";
import {sum} from "../lib/sums.js";
import {icon} from "../lib/icons.js";
import {caption, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {menu} from "../lib/menu.js";
import {card, rules} from "../state.js";
import {POTIONS, titleOf} from "../names.js";
import {CLOSETS, showCloset, sieve, wornNow} from "./closets.js";
import {batch, edit, edited, editOne, field} from "./draft.js";
import {showLayout} from "./layout.js";

/* which fields hide behind which button: it is outlined if any is touched */
const BEHIND = {shield: ["shield"], levels: ["traps", "trap_set", "castle"], suit: ["costumes", "costume"], mind: ["mind"], door: ["stickers", "slots", "skins", "skin", "trap_costumes", "doors"], magic: ["spells", "boosts"],
  things: ["potions", "artifacts", "tokens", "glory", "solo", "restored", "tears", "key", "quests", "days", "weeks", "bazaar", "stars", "suns", "strong", "secret", "blessings", "spins", "race", "pause", "pass", "premium", "boost", "missions", "fame", "contracts", "tickets", "points", "booster", "sticks", "coins", "postcards", "score", "architect", "silver_card", "golden_card"]};
export const SHIELDS = [["1", "1 hour"], ["8", "8 hours"], ["24", "1 day"], ["72", "3 days"], ["168", "7 days"]].map(([value, text]) => ({value, text}));         /* hours */
export const teethMost = one => one.totem.teeth - (one.ritual.now !== "none");          /* the last tooth is broken only by the ritual itself */
const learnt = (id, level = edited().spells?.[id] ?? card.stuff.spells[id]) => +level === rules.spells.find(one => one.id === id).most;
export function showHome() {
  const set = edited(), {shield = card.shield / 3600} = set;
  tell($("shield"), shield > 0 ? span(Math.round(shield * 3600)) : "");
  tell($("health"), card.health);
  $("health").classList.toggle("dim", "throne" in set);
  caption($("health"), `Health, depends on the throne${"throne" in set ? ". Changes after saving" : ""}`);
  $("teeth").style.setProperty("--share", field("teeth").value / card.totem.teeth);
  caption($("teeth"), `Broken totem teeth, total ${card.totem.teeth}`);
  field("teeth").max = set.ritual === "drop" ? card.totem.teeth : teethMost(card);
  field("gold").max = card.stuff.purse;
  lock(field("totem"), !("totem" in set) && ("gems" in set || set.ritual === "start" ? "Save the gems first" : card.ritual.now !== "none" && set.ritual !== "drop" && "Break off the ritual first"));
  tell($("suit"), titleOf("costumes", wornNow("costumes")));
  if (card.bot) tell($("mind"), `${set.mind?.skill ?? card.script.mind.skill} %`);
  tell($("magic"), String(Object.values({...card.stuff.spells, ...set.spells}).filter(count => +count).length || ""));
  const boosts = [...$("magicBox").querySelectorAll("[name=boosts]")];                 /* only fully learned ones can be boosted */
  for (const input of boosts) input.closest(".amount").hidden = input.disabled = !learnt(input.dataset.key);
  boosts[0].closest(".set").hidden = boosts.every(input => input.disabled);
  const grades = card.traps.map(({kind, level}) => +(set.traps?.[kind] ?? level));
  tell($("levels"), grades.length ? String(Math.round(grades.reduce((sum, level) => sum + level, 0) / grades.length)) : "");
  caption($("levels"), `Traps, Tower and Tree of Tears${grades.length ? ". Average trap level" : ""}`);
  tell($("door"), titleOf("skins", wornNow("skins")));
  caption($("door"), `Dungeon skin, door stickers (${card.stuff.stuck} of ${set.slots ?? card.stuff.slots}) and trap costumes`);
  for (const [item, names] of Object.entries(BEHIND)) $(item).classList.toggle("edited", names.some(name => name in set));
  Object.keys(CLOSETS).forEach(showCloset);
  sieve();
  showLayout();
  const {left, lots} = card.stuff.bazaar;
  put($("stall").querySelector("h3"), lots.length ? `Bazaar, new goods in ${span(left)}` : "Bazaar: goods appear when the player logs in");
  press($("restock"), "bazaar" in set);
  if (changed("lots", [lots, "bazaar" in set])) $("lots").replaceChildren(...lots.map(({rank, kind, title, count, minutes, gone}) => {
    const line = make("div", `suit own${gone || "bazaar" in set ? " off" : ""}`), text = make("label");
    text.append(icon(POTIONS[kind] || kind), make("span", "cut", title));
    const much = make("span", "from", gone ? "taken" : minutes ? `${count} min` : "");
    if (!gone && !minutes) much.append(sum(count));
    line.append(text, much, make("span", "stars", "★".repeat(rank)));
    return line;
  }));
}
$("mindBox").addEventListener("input", ({target}) => {             /* skill never exceeds the ceiling: the second number follows */
  const {value} = target, both = ["skill", "peak"].map(key => $("mindBox").querySelector(`[data-key=${key}]`)), [skill, peak] = both;
  if (both.includes(target) && value !== "" && +skill.value > +peak.value) batch(() => both.forEach(({dataset: {key}}) => editOne("mind", key, value)));
});
$("magicBox").addEventListener("input", ({target: {name, value, dataset: {key}}}) => {      /* level lowered - nothing left to boost */
  if (name === "spells" && edited().boosts?.[key] && !learnt(key, value)) batch(() => { editOne("boosts", key); editOne("spells", key, value); });
});
$("restock").onclick = () => edit("bazaar", edited().bazaar ? undefined : true);
menu($("shield"), () => [...SHIELDS,
  ...card.shield > 0 ? [{value: "0", text: "Remove shield", kind: "dropShield"}] : [], ..."shield" in edited() ? [{value: "", text: "As before", kind: "undo"}] : []], hours => edit("shield", hours ? +hours : undefined));
