/* Gem dialog: one gem or identical ones for several places at once. */
import {$, make, put} from "../lib/dom.js";
import {call} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {openBox} from "../lib/boxes.js";
import {capital} from "../lib/text.js";
import {card, rules} from "../state.js";
import {batch, edit, edited, frame, gemsNow, plain, vaultNow} from "./draft.js";
import {focusSlot, gemOf, kindOf} from "./gems.js";

let stone = null;                                                  /* places, the gem in them, all gems and the card as they were on opening */
export function openStone(slot, hot) {
  const {cells, sockets} = frame(), list = gemsNow(), gem = list.find(one => one.slot === slot), totem = slot >= cells, burning = totem && hot && "The gem is burning in a ritual";
  const inTotem = list.filter(one => one.slot >= cells).length;
  stone = {slots: [slot], gem, list, cells, sockets, seen: card};
  call($("stoneMove"), totem ? "Take out of totem" : "To totem", totem ? "chest" : "ritual");
  lock($("stoneSave"), burning);
  lock($("stoneMove"), burning || (totem ? list.length - inTotem >= cells && "Storage is full" : hot ? "Ritual is on" : inTotem >= sockets && "Totem is full"));
  lock($("stoneHall"), burning);
  lock($("stoneRemove"), burning);
  show(`${gem ? "Gem" : "New gem"} in ${gem ? totem ? "totem" : "storage" : totem ? "totem" : "storage"}`, () => focusSlot(slot));
}
export function openStones(slots) {                                /* identical gems for all these places */
  stone = {slots, list: gemsNow(), ...frame(), seen: card};
  lock($("stoneSave"), false);
  show(`Identical gems, ${slots.length}`, () => $("heap").focus());
}
function show(title, after) {
  const form = $("stone"), {gem} = stone;
  $("stoneTitle").textContent = title;
  call($("stoneSave"), gem ? "Change" : "Put");
  put($("stoneSave").lastElementChild, gem ? "Change" : "Put");
  $("stoneMove").hidden = $("stoneRemove").hidden = $("stoneHall").hidden = !gem;
  $("colours").replaceChildren(...rules.colours.map((name, n) => {
    const item = make("label"), input = make("input"), value = n + 1;
    Object.assign(input, {type: "radio", name: "colour", value, checked: value === (gem?.colour || 1)});
    item.title = capital(name);
    input.setAttribute("aria-label", item.title);
    item.append(input, gemOf(value));
    return item;
  }));
  form.worth.value = gem ? gem.value : 1000;
  reshape();
  $("stoneBox").onclose = after;                                   /* cells could have been redrawn */
  openBox($("stoneBox"));
}
const reshape = () => $("colours").style.setProperty("--k", kindOf($("stone").worth.valueAsNumber || 1));      /* the gem's kind changes with its value */
$("stone").worth.oninput = reshape;
/* the new gem list goes into the draft, a started ritual with an incomplete totem is cancelled */
export function putGems(list, {cells, sockets} = frame(), seen = card) {
  const next = plain(list);
  edit("gems", next, seen);
  if (edited().ritual === "start" && next.filter(gem => gem.slot >= cells).length < sockets) edit("ritual");
}
function putStone(...gems) {                                       /* instead of the gem that was in this place */
  const {slots, list, seen} = stone;
  putGems([...list.filter(gem => !slots.includes(gem.slot)), ...gems], stone, seen);
  $("stoneBox").close();
}
$("stone").onsubmit = () => putStone(...stone.slots.map(slot => ({slot, value: $("stone").worth.valueAsNumber, colour: +$("stone").colour.value})));
$("stoneMove").onclick = () => {
  const {slots: [slot], gem, list, cells, sockets} = stone, [from, to] = slot < cells ? [cells, cells + sockets] : [0, cells];
  let free = from;
  while (free < to && list.some(one => one.slot === free)) free++;
  putStone({...gem, slot: free});
};
$("stoneHall").onclick = () => {
  const {gem: {value}, seen} = stone;
  batch(() => {
    putStone();
    edit("vault", vaultNow() + value, seen);
  });
};
$("stoneRemove").onclick = () => putStone();
