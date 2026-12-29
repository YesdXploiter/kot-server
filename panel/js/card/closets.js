/* Costumes and dungeon skins: a check mark - owned, the button - worn. */
import {$, changed, isPressed, make, press} from "../lib/dom.js";
import {call} from "../lib/tips.js";
import {card, rules} from "../state.js";
import {edit, edited, valueOf, wasOf} from "./draft.js";
import {tools} from "./tools.js";

export const CLOSETS = {costumes: {worn: "costume", box: "suits", start: "default", act: ["Wear", "shirt"]}, skins: {worn: "skin", box: "skins", start: "CAVE", act: ["Apply", "home"]}};
const listNow = name => edited()[name] || valueOf(card, name), levelNow = () => +(edited().level ?? card.level);
const opens = (name, id) => { const {level} = rules[name].find(one => one.id === id) || {}; return !!level && level <= levelNow(); };           /* this skin unlocked with the level */
export const owns = (name, id, list = listNow(name)) => list.includes(id) || opens(name, id);
export const wornNow = name => { const {worn, start} = CLOSETS[name], id = edited()[worn] ?? card.stuff[worn]; return owns(name, id) ? id : start; };
export function showCloset(name) {
  const {worn, box, start} = CLOSETS[name], own = listNow(name), had = wasOf(name), now = wornNow(name), before = wasOf(worn);
  if (!changed(box, [own, had, now, before, name === "skins" && levelNow()])) return;
  for (const line of $(box).children) {
    const {id} = line.dataset, on = owns(name, id), text = line.firstChild;
    Object.assign(text.firstChild, {checked: on, disabled: id === start || opens(name, id)});
    line.classList.toggle("own", on);
    line.classList.toggle("edited", on !== owns(name, id, had) || (now === id) !== (before === id));
    press(line.lastChild, now === id);
  }
}
export function suitLine(name, {id, title, rank, way, note}) {
  const {worn, act} = CLOSETS[name];
  const line = make("div", "suit"), text = make("label"), mark = make("input"), wear = make("button");
  line.dataset.id = id;
  mark.type = "checkbox";
  text.append(mark, make("span", "cut", title));
  mark.onchange = () => give(name, [id], mark.checked);
  wear.type = "button";
  call(wear, ...act);
  wear.onclick = () => { give(name, [id], true); edit(worn, id); };
  const from = make("span", "from", way);
  from.title = note || "";
  line.append(text, from, ...name === "costumes" ? [make("span", "stars", rank ? "★".repeat(rank) : "◆")] : [], wear);
  return line;
}
function give(name, ids, on) {
  const {start} = CLOSETS[name], list = listNow(name);
  edit(name, on ? [...new Set([...list, ...ids.filter(id => !opens(name, id))])] : list.filter(id => id === start || !ids.includes(id)));
}
const seen = name => [...$(CLOSETS[name].box).children].filter(line => !line.hidden && !line.classList.contains("sifted")).map(line => line.dataset.id);
export function sieve() {
  const text = $("suitFind").value.trim().toLowerCase(), own = isPressed($("suitOwn")) && listNow("costumes");
  for (const line of $("suits").children) line.hidden = !line.textContent.toLowerCase().includes(text) || own && !own.includes(line.dataset.id) && !line.classList.contains("edited");
}
$("suitFind").oninput = sieve;
$("suitOwn").onclick = () => { press($("suitOwn"), !isPressed($("suitOwn"))); sieve(); };
for (const [name, box] of [["costumes", "suitTools"], ["skins", "skinTools"]]) tools($(box), {least: () => give(name, seen(name), false), most: () => give(name, seen(name), true)});
