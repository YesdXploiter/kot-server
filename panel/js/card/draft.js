/* Draft: edits pile up here and go to the server at once, otherwise they would clash with the game. */
import {$} from "../lib/dom.js";
import {say} from "../lib/notice.js";
import {card, people, rules} from "../state.js";
import {paint} from "../list/list.js";
import {CLOSETS, owns} from "./closets.js";
import {showEdits} from "./edits.js";
import {showTotem} from "./gems.js";
import {showHome} from "./home.js";
import {showProfile} from "./profile.js";

export const field = name => $("profile").elements[name];
export const drafts = new Map();                                   /* id -> {set, seen, name}: what we change; the card as it was when each part of the account was first touched */
/* the server says which parts a field depends on */
const tied = name => rules.parts[name], levelsOf = (list, key) => Object.fromEntries(list.map(one => [one[key], one.level]));
const READ = {mind: one => one.script?.mind || {}, slots: one => one.stuff.slots, stickers: one => one.stuff.stickers, spells: one => one.stuff.spells, boosts: one => one.stuff.boosts, cells: one => one.gems.bought, totem: one => one.totem.level, teeth: one => one.totem.broken, restored: one => one.totem.restored, emeralds: one => one.stuff.hall.emeralds, vault: one => one.stuff.hall.rating, spheres: one => one.stuff.hall.spheres, uniques: one => one.stuff.hall.uniques, throne: one => one.throne.step, tokens: one => one.social.tokens, glory: one => one.social.glory, castle: one => levelsOf(one.castle, "id"),
  traps: one => levelsOf(one.traps, "kind"), ...Object.fromEntries(["artifacts", "potions", "costumes", "costume", "skins", "skin", "solo", "tears", "key", "days", "weeks", "stars", "suns", "strong", "secret", "trap_costumes", "doors", "blessings", "spins", "race", "pause", "pass", "premium", "boost", "fame", "tickets", "points", "booster", "sticks", "coins", "postcards", "score", "architect", "silver_card", "golden_card", "trap_set"].map(name => [name, one => one.stuff[name]])), contracts: one => Object.fromEntries(one.stuff.contracts.map(one => [one.id, one.have])), missions: one => Object.fromEntries(one.stuff.missions.map(one => [one.id, one.have])), quests: one => Object.fromEntries(one.stuff.quests.map(quest => [quest.slot, quest.have]))};
export const valueOf = (one, name) => READ[name] ? READ[name](one) : one[name];
export const marksOf = (names, seen) => Object.fromEntries(names.flatMap(tied).map(part => [part, seen(part).marks[part]]));                   /* marks of the parts these fields depend on */
export const plain = list => list.map(({slot, value, colour}) => ({slot, value, colour})).sort((a, b) => a.slot - b.slot), sameGems = (a, b) => JSON.stringify(plain(a)) === JSON.stringify(plain(b));
export const alike = (a, b) => a?.value === b?.value && a?.colour === b?.colour;
export const edited = () => drafts.get(card.id)?.set || {};
export function seenOf(part) {                                     /* the card an edit of this part is computed from */
  const draft = drafts.get(card.id);
  return draft && Object.keys(draft.set).some(name => tied(name).includes(part)) ? draft.seen[part] : card;
}
export const wasOf = name => valueOf(seenOf(tied(name)[0]), name);
/* totem sockets follow right after the cells, so a new cell shifts their numbers */
export const frame = () => { const {gems: {cells, bought}, totem: {sockets}} = seenOf("gems"); return {cells: cells - bought + (edited().cells ?? bought), sockets}; };
const shift = (list, from, to) => plain(list).map(gem => gem.slot < from ? gem : {...gem, slot: gem.slot - from + to});
export const gemsWas = () => { const {cells, list} = seenOf("gems").gems; return shift(list, cells, frame().cells); };
export const gemsNow = () => edited().gems || gemsWas(), vaultNow = () => +(edited().vault ?? wasOf("vault"));
export const SETS = ["doors", "trap_costumes", "mind", "stickers", "artifacts", "potions", "castle", "traps", "spheres", "uniques", "quests", "blessings", "missions", "contracts", "spells", "boosts", "coins", "postcards"];           /* sets of numbers: only the changed ones go into the draft and to the server */
const sameSet = (value, was) => value.length === was.length && value.every(id => was.includes(id));
const SAME = {gems: value => sameGems(value, gemsWas()), shield: (value, was) => !value && was <= 0, ritual: () => false, costumes: sameSet, skins: sameSet};
export function edit(name, value, seen = card) {                   /* undefined - remove from the draft; seen - what was on screen at the start */
  const draft = drafts.get(card.id) || {set: {}, seen: {}, name: card.name}, {set} = draft, before = set[name], busy = Object.keys(set).flatMap(tied);
  for (const part of tied(name)) if (!busy.includes(part)) draft.seen[part] = seen;
  drafts.set(card.id, draft);
  set[name] = value ?? before;
  if (value === undefined || (SAME[name] || ((now, was) => typeof now !== "object" && String(now) === String(was ?? "")))(value, wasOf(name))) delete set[name];
  for (const [list, {worn}] of Object.entries(CLOSETS)) if (worn in set && !owns(list, set[worn])) delete set[worn];     /* was going to wear what is already gone */
  if (!Object.keys(set).length) drafts.delete(card.id);
  redraw();
}
export function editOne(name, key, value) {                        /* one number of a set: the draft keeps only changed ones; undefined - remove */
  const next = {...edited()[name]};
  if (value === undefined || value === String(wasOf(name)[key])) delete next[key]; else next[key] = value;
  edit(name, Object.keys(next).length ? next : undefined);
}
export function resize(bought) {
  const list = edited().gems, {cells} = frame();
  edit("cells", bought);
  if (list) edit("gems", shift(list, cells, frame().cells));
}
document.addEventListener("input", ({target: {form, name, value, dataset: {key}}}) => {
  if (form !== $("profile") || !name) return;
  if (key) editOne(name, key, value);
  else edit(name, value);
});
let quiet = false;
export function batch(run) {                                       /* many edits at once, but one redraw */
  quiet = true;
  try { run(); } finally { quiet = false; }
  redraw();
}
export function redraw() {
  if (quiet) return;
  showProfile();
  showTotem();
  showHome();
  showEdits();
  paint();
}
export function settle(id, one, names) {                           /* these fields were already changed bypassing the draft: it takes the new value and won't argue with it */
  const draft = drafts.get(id);
  if (!draft) return;
  for (const name of names) delete draft.set[name];
  for (const part of names.flatMap(tied)) draft.seen[part] = one;
  if (!Object.keys(draft.set).length) drafts.delete(id);
}
export function dropLost() {                                       /* the account was deleted while being edited */
  const lost = [...drafts].filter(([id]) => !people.has(id));
  for (const [id] of lost) drafts.delete(id);
  if (lost.length) say(`Edits lost, the account is gone: ${lost.map(([, {name}]) => name).join(", ")}`, true);
}
$("undo").onclick = () => { drafts.delete(card.id); redraw(); };
addEventListener("beforeunload", event => drafts.size && event.preventDefault());
