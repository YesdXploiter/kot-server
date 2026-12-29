/* What can be changed for many at once. A field is either numbers (each has its current one, adding works too) or a choice from a list. */
import {leagues, rules} from "../state.js";
import {NAMES, PARTS} from "../names.js";
import {valueOf} from "../card/draft.js";
import {CLOSETS} from "../card/closets.js";
import {teethMost} from "../card/home.js";

const whole = (name, most, least = 0, rest) => ({id: name, kind: PARTS[name][0], text: PARTS[name][1], least, most, keys: () => [""], read: one => valueOf(one, name), write: value => ({[name]: value}), ...rest});
/* a set of numbers: one action for all at once; keys - which rows this account has and their limits */
const every = (id, name, text, keys, most, least = 0, rest) => ({id, kind: PARTS[name][0], text, least, most, keys, read: (one, key) => valueOf(one, name)[key] ?? least, write: values => ({[name]: values}), many: true, ...rest});
const pickOne = (name, list, rest) => ({id: name, kind: PARTS[name][0], text: PARTS[name][1], list, write: (_, value) => ({[name]: +value}), ...rest});
const numbered = list => list.map((text, n) => ({value: String(n + 1), text}));
const flags = (name, list) => ({id: name, kind: PARTS[name][0], text: PARTS[name][1], list: [{value: "1", text: "All"}, {value: "0", text: "None"}],
  write: (one, on) => ({[name]: Object.fromEntries(list().filter(id => +on ? !valueOf(one, name)[id] : valueOf(one, name)[id]).map(id => [id, +on]))})});
const closet = name => ({id: name, kind: PARTS[name][0], text: PARTS[name][1], list: [{value: "1", text: "All"}, {value: "", text: "Starter only"}], write: (_, all) => ({[name]: all ? rules[name].map(one => one.id) : [CLOSETS[name].start]})});
const order = (id, kind, text, list, command) => ({id, kind, text, list, command});
export function bulkFields() {
  const {most} = rules, levels = (list, key) => () => list.map(one => [String(one[key]), one.most]), tree = on => rules.castle.filter(one => one.tree === on), top = list => Math.max(...list.map(one => one.most));
  const spells = on => rules.spells.filter(one => one.lasting === on), stock = list => () => list.map(one => [String(one.id ?? one.kind), most.things]);
  return [
    whole("level", most.level, 1), pickOne("league", numbered(leagues), {deny: (one, league) => one.goals[league - 1] && one.rating >= one.goals[league - 1] && "Gems exceed what this league admits", note: "The server will replace extra bots at tables with new ones"}), whole("gold", most.gold, 0, {limit: one => one.stuff.purse}), whole("orbs", most.orbs), whole("picks", most.things), whole("tears", most.tears), whole("emeralds", most.emeralds),
    whole("vault", most.vault), whole("glory", most.glory), whole("tokens", most.tokens), whole("cells", most.cells, 0, {text: "Bought cells"}), whole("home", Math.max(...rules.homes), 1, {stops: rules.homes, only: true}), whole("totem", most.totem, 1, {deny: one => one.ritual.now !== "none" && "Ritual is on"}), whole("teeth", 20, 0, {limit: teethMost}),
    pickOne("throne", numbered(rules.thrones.map(one => `${one.title} ${one.level}`))), pickOne("trap_set", NAMES.trap_set.slice(1).map((text, n) => ({value: String(n + 1), text}))),
    every("traps", "traps", "Trap levels", one => one.traps.map(({kind}) => [String(kind), rules.traps.find(trap => trap.kind === kind).most]), top(rules.traps), 1),
    every("tower", "castle", "Tower levels", levels(tree(false), "id"), top(tree(false)), 1, {kind: "pickaxe"}), every("tree", "castle", "Tree of Tears levels", levels(tree(true), "id"), top(tree(true)), 1, {kind: "tear"}),
    ...rules.mind.map(({id, title, most}) => every("mind" + id, "mind", `${title}, %`, one => [[id, id === "skill" ? one.script.mind.peak : most]], most, 0, {bots: true})),
    every("magic", "spells", "Spell levels", levels(spells(true), "id"), top(spells(true))), every("spell", "spells", "Temporary spells, hours", levels(spells(false), "id"), top(spells(false))),
    every("boosts", "boosts", "Boost of fully learned, hours", one => spells(true).filter(({id, most}) => one.stuff.spells[id] === most).map(({id}) => [id, most.boosts]), most.boosts),
    every("potions", "potions", "Potions, each", stock(rules.potions), most.things), every("artifacts", "artifacts", "Artifacts, each", stock(rules.artifacts), most.things), every("stickers", "stickers", "Stickers, each", stock(rules.stickers), most.things),
    every("uniques", "uniques", "Unique gems, each", () => rules.uniques.flatMap(({kinds}) => kinds.map(id => [String(id), most.things])), most.things),
    closet("costumes"), closet("skins"), flags("doors", () => rules.skins.filter(one => one.door).map(one => one.id)), flags("trap_costumes", () => rules.trap_costumes.map(one => one.id)),
    whole("slots", most.slots, 1), whole("solo", most.solo), whole("architect", most.architect), whole("silver_card", most.architect), whole("golden_card", most.architect),
    order("peace", "swords", "Bots attack on their own", [{value: "", text: "Yes"}, {value: "1", text: "No"}], on => ["peace", {on: !!on}]),
    order("graduate", "cap", "Tutorial", [{value: "1", text: "Completed"}], () => ["graduate", {}]), order("forgive", "report", "Reports", [{value: "1", text: "Forget"}], () => ["forgive", {}]),
  ];
}
/* new values of the numbers: mode - set to, add or subtract */
export function counted(spec, one, mode, count) {
  const next = spec.keys(one).map(([key, limit]) => {
    const now = +spec.read(one, key), most = Math.max(now, limit ?? spec.limit?.(one) ?? spec.most), value = mode === "add" ? now + count : mode === "cut" ? now - count : count;
    return [key, now, Math.min(mode === "set" ? limit ?? spec.limit?.(one) ?? spec.most : most, Math.max(spec.least, value))];
  }).filter(([, now, value]) => now !== value);
  if (!next.length) return {};
  return spec.write(spec.many ? Object.fromEntries(next.map(([key, , value]) => [key, value])) : next[0][2]);
}
