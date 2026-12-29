/* Saving the draft and the conflict with the game if it changed the same thing first. */
import {$, make, opened, put} from "../lib/dom.js";
import {prose, sum} from "../lib/sums.js";
import {icon} from "../lib/icons.js";
import {fail, say} from "../lib/notice.js";
import {openBox} from "../lib/boxes.js";
import {spreadNone} from "../lib/drawers.js";
import {card} from "../state.js";
import {PARTS, words} from "../names.js";
import {order, post, refresh} from "../live.js";
import {during} from "../lib/press.js";
import {CLOSETS} from "./closets.js";
import {alike, drafts, frame, marksOf, plain, redraw, SETS, valueOf} from "./draft.js";
import {CELLS, gemOf} from "./gems.js";
import {thingsOf} from "./parts.js";

export let saving = false;
async function store(interrupt) {
  const id = card.id, draft = drafts.get(id), held = document.activeElement;
  if (!draft || saving) return;
  const pairs = list => Object.fromEntries(list), ready = (name, value) => name === "name" ? value.trim() : ["ritual", "costume", "skin", "bazaar"].includes(name) || Array.isArray(value) ? value
    : typeof value === "object" ? pairs(Object.entries(value).map(([key, value]) => [key, +value])) : +value;
  const set = pairs(Object.entries(draft.set).map(([name, value]) => [name, ready(name, value)])), marks = marksOf(Object.keys(draft.set), part => draft.seen[part]);
  spreadNone();
  saving = $("desk").inert = true;                                 /* the draft does not change while the server replies */
  const slow = setTimeout(say, 1500, "Saving…");
  const answer = await during(post("change", {account: id, marks, set, ...interrupt && {interrupt}}));
  clearTimeout(slow);
  if (answer.text) {
    drafts.delete(id);
    opened()?.close();
    say(answer.text);
  }
  if (answer.conflict || answer.busy) opened()?.close();
  await refresh();
  saving = $("desk").inert = false;
  held?.focus();
  if (!card || card.id !== id) return answer.text || fail(answer.error || "The account is gone");
  redraw();
  if (answer.busy) {
    put($("busyTitle"), answer.busy);
    openBox($("busyBox"));
  } else if (answer.conflict && card?.frozen) clash(answer.conflict);
  else if (!answer.text) fail(answer.error || "The player changed this first");
}
function clash(names) {
  const draft = drafts.get(card.id), {set} = draft, {cells: mineCells} = frame(), rows = [];
  const add = (kind, name, ...values) => {
    const line = make("tr"), head = make("td");
    head.append(icon(kind), name);
    line.append(head, ...values.map((value, n) => { const item = make("td", n === 1 ? "new" : ""); item.append(...[value].flat().flatMap(part => typeof part === "string" ? prose(part) : part)); return item; }));
    rows.push(line);
  };
  const jewel = gem => gem ? [gemOf(gem.colour, gem.value), sum(gem.value)] : "empty";
  const row = (name, was, mine = set[name]) => {                   /* a row only if the player's side changed */
    const [old, now] = [was, card].map(one => words(name, valueOf(one, name)));
    if (old !== now) add(...PARTS[name], old, now, words(name, mine));
  };
  for (const part of names) {
    const was = draft.seen[part], before = rows.length;
    if (part === "gems") {
      const places = (list, cells) => new Map(list?.map(gem => [gem.slot < cells ? gem.slot : `s${gem.slot - cells}`, gem])), {gems: {cells, bought}, totem: {sockets}} = card;
      const [old, theirs, mine] = [places(was.gems.list, was.gems.cells), places(card.gems.list, cells), places(set.gems, mineCells)], end = cells - bought + (set.cells ?? bought), next = [];
      for (const place of [...Array.from({length: CELLS}, (_, n) => n), ...Array.from({length: Math.max(sockets, was.totem.sockets)}, (_, n) => `s${n}`)]) {           /* mine - only the places I edited, the rest keep the player's gems */
        const touched = set.gems && !alike(old.get(place), mine.get(place)), gem = (touched ? mine : theirs).get(place), n = place[0] === "s" ? +place.slice(1) : null;
        if (gem) next.push({...gem, slot: n === null ? place : end + n});
        if (!alike(old.get(place), theirs.get(place))) add("gem", n === null ? `Cell ${place + 1}` : `Socket ${n + 1}`, jewel(old.get(place)), jewel(theirs.get(place)), touched ? jewel(mine.get(place)) : "–");
      }
      if (set.gems) set.gems = plain(next);
      for (const name of ["cells", "totem", "teeth", "restored"]) row(name, was);
    } else if (part === "hall") {
      row("vault", was);
    } else if (SETS.includes(part)) {                              /* set of numbers: only what changed on the player's side */
      const [old, theirs] = [was, card].map(one => valueOf(one, part));
      for (const {key, sign, title} of thingsOf(part)) if (old[key] !== theirs[key]) add(sign, title, ...[old, theirs, set[part]].map(list => words(part, list?.[key])));
      if (part === "stickers") row("slots", was);
      if (part === "quests") row("key", was);
    } else if (CLOSETS[part]) {
      row(CLOSETS[part].worn, was);
      row(part, was);
      const [old, theirs, mine] = [was.stuff[part], card.stuff[part], set[part]];
      if (mine) set[part] = [...theirs.filter(id => mine.includes(id) || !old.includes(id)), ...mine.filter(id => !old.includes(id) && !theirs.includes(id))];
    } else if (part === "level" && was.level === card.level) add("level", "XP", sum(was.xp), sum(card.xp), set.level ? `level ${set.level}` : "–");
    else row(part, was, part === "shield" && set.shield ? set.shield * 3600 : set[part]);
    if (rows.length === before) add(...PARTS[part], "–", "changed", "–");
  }
  $("parts").replaceChildren(...rows);
  for (const part of Object.keys(PARTS)) draft.seen[part] = card;  /* the new state is shown: the next save is the decision */
  redraw();
  openBox($("clashBox"));
}
async function concede() {                                         /* let it be as the player has it */
  opened()?.close();
  const answer = await order("release");
  if (answer.error && card?.frozen) return;                        /* failed: the draft is still needed */
  drafts.delete(card.id);
  redraw();
}
$("busy").onsubmit = () => store(true);
$("mine").onsubmit = () => store();
$("theirs").onclick = $("thaw").onclick = concede;
$("profile").onsubmit = () => store();
document.addEventListener("keydown", event => {                    /* Ctrl+S saves the draft, not the page */
  if (!(event.ctrlKey || event.metaKey) || event.code !== "KeyS") return;
  event.preventDefault();
  if (!opened() && card) $("profile").requestSubmit($("keep"));
});
