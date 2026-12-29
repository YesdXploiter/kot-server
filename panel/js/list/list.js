/* Account list: only visible rows are on the page. */
import {$, isPressed, make, press, put} from "../lib/dom.js";
import {explain} from "../lib/tips.js";
import {play} from "../lib/motion.js";
import {say} from "../lib/notice.js";
import {closing, openBox} from "../lib/boxes.js";
import {card, chosen, people, seats, setChosen, world} from "../state.js";
import {command, refresh} from "../live.js";
import {view} from "../views.js";
import {filter, sorted} from "./filter.js";
import {accountLine, drawAccount, drawGroup, groupLine, tick} from "./lines.js";
import {mark, onPicked, picked, prune, setAnchor, spread, stretch, toggle} from "./picked.js";

const finger = matchMedia("(pointer: coarse), (max-width: 759.9px)"), tall = () => finger.matches ? 44 : 30;                  /* row height, same as --row in list.css */
export function who(id, ...text) {                                 /* a click opens the card if the account still exists */
  const known = people.has(id), item = make(known ? "button" : "span", known ? "link" : "");
  item.append(...text);
  if (known) Object.assign(item, {type: "button", onclick: () => visit(id)});
  return item;
}
let items = [], lines = new Map(), touched = -Infinity;            /* touched - when the mouse last moved over the list */
const idsNow = () => items.filter(item => item.one && !item.other).map(item => item.key);
export function arrange(force) {
  prune();
  if (!force && performance.now() - touched < 3000)               /* the order is not changed under a moving mouse: the click would miss */
    items = items.filter(item => item.group || people.has(item.key)).map(item => item.group ? item : {...item, one: people.get(item.key)});
  else items = sorted();
  $("nobody").hidden = items.length > 0;
  $("space").style.height = items.length * tall() + "px";
  paint(force);
}
export function paint(fresh) {
  const box = $("rows"), HEIGHT = tall(), from = Math.max(0, Math.floor(box.scrollTop / HEIGHT) - 5), to = Math.min(items.length, Math.ceil((box.scrollTop + box.clientHeight) / HEIGHT) + 5), old = lines;
  lines = new Map();
  for (let n = from; n < to; n++) {
    const item = items[n], line = old.get(item.key) || (item.group ? groupLine(item) : accountLine(item));
    old.delete(item.key);
    lines.set(item.key, line);
    line.style.transform = `translateY(${n * HEIGHT}px)`;
    if (item.group) drawGroup(line, item);
    else {
      line.setAttribute("aria-posinset", n + 1);
      line.setAttribute("aria-setsize", items.length);
      drawAccount(line, item);
    }
    if (line.isConnected) continue;
    $("space").append(line);
    if (fresh === true) play(line, [{opacity: 0}, {}], 180);
  }
  for (const line of old.values()) line.remove();
  if (lines.has(chosen)) box.setAttribute("aria-activedescendant", "row" + chosen); else box.removeAttribute("aria-activedescendant");
  $("all").setAttribute("aria-checked", spread(idsNow()));
}
export function pick(id) {
  if (id !== chosen) setAnchor(id);
  setChosen(id);
  paint();
  refresh();
}
function reveal(id, centre) {
  const n = items.findIndex(item => item.key === id), box = $("rows"), HEIGHT = tall(), head = filter.group ? HEIGHT : 0;
  if (n < 0) return;
  const above = n * HEIGHT < box.scrollTop + head, below = (n + 1) * HEIGHT > box.scrollTop + box.clientHeight;
  if (centre && (above || below)) box.scrollTop = n * HEIGHT - box.clientHeight / 2;
  else if (above) box.scrollTop = n * HEIGHT - head;
  else if (below) box.scrollTop = (n + 1) * HEIGHT - box.clientHeight;
  paint();
}
export function sift(change) {
  Object.assign(filter, change);
  for (const item of $("kinds").children) press(item, item.dataset.kind === filter.kind);
  for (const item of $("marks").children) press(item, filter.marks.has(item.dataset.mark));
  for (const item of document.querySelectorAll("[data-group]")) press(item, item.dataset.group === filter.group);
  $("list").classList.toggle("seated", filter.group === "table");
  for (const item of $("heads").querySelectorAll("[data-sort]")) {
    const on = item.dataset.sort === filter.sort && !filter.group;
    item.disabled = !!filter.group;                                /* at tables and in guilds there is one order - by places */
    item.toggleAttribute("aria-current", on);
    put(item.lastElementChild, on ? filter.down ? "↓" : "↑" : "");
  }
  if (!world) return;
  $("rows").scrollTop = 0;
  arrange(true);
}
function visit(id) {
  if (!people.has(id)) return say("This account is gone", true);
  pick(id);
  reveal(id, true);
  view("card");
}
$("more").onclick = () => openBox($("moreBox"));
$("crowd").onsubmit = () => closing("moreBox", command("bots", {count: $("crowd").count.valueAsNumber}));
$("kinds").onclick = event => { const item = event.target.closest("button"); if (item) sift({kind: item.dataset.kind}); };
$("marks").onclick = event => {
  const mark = event.target.closest("button")?.dataset.mark;
  if (!mark) return;
  if (!filter.marks.delete(mark)) filter.marks.add(mark);
  sift({});
};
$("find").oninput = () => sift({text: $("find").value.trim().toLowerCase()});
$("find").onkeydown = event => {                                   /* from search - straight to the found one */
  const first = ["Enter", "ArrowDown"].includes(event.key) && items.find(item => item.one);
  if (!first) return;
  event.preventDefault();
  $("rows").focus();
  pick(first.key);
  if (event.key === "Enter") view("card");
};
$("league").oninput = () => sift({league: +$("league").value});
for (const item of document.querySelectorAll("[data-group]")) item.onclick = () => sift({group: isPressed(item) ? "" : item.dataset.group});
$("heads").onclick = event => {
  const sort = event.target.closest("button")?.dataset.sort;
  if (sort) sift(sort === filter.sort ? {down: !filter.down} : {sort, down: !["name", "seen"].includes(sort)});
};
$("all").append(tick(""));
$("all").onclick = () => mark(idsNow(), $("all").getAttribute("aria-checked") !== "true");
onPicked(() => {
  $("list").classList.toggle("picking", picked.size > 0);
  if (world) paint();
});
$("rows").onscroll = paint;
new ResizeObserver(() => world && arrange()).observe($("rows"));
for (const name of ["pointermove", "pointerdown"]) $("rows").addEventListener(name, () => touched = performance.now());
$("rows").onpointerleave = () => touched = -Infinity;

let holding = 0, held = false;                                     /* a long press with a finger is the same as the check box */
$("space").onpointerdown = event => {
  const id = event.target.closest("[data-id]")?.dataset.id;
  held = false;
  if (event.shiftKey) event.preventDefault();                      /* otherwise Shift would select text */
  if (id && event.pointerType === "touch") holding = setTimeout(() => { held = true; navigator.vibrate?.(12); toggle(id); }, 420);
};
for (const name of ["pointerup", "pointercancel", "pointerleave"]) $("space").addEventListener(name, () => clearTimeout(holding));
$("rows").addEventListener("contextmenu", event => held && event.preventDefault());
$("space").onclick = event => {
  const id = event.target.closest("[data-id]")?.dataset.id;
  if (!id || held) return;
  if (event.shiftKey) stretch(idsNow(), id);
  else if (event.ctrlKey || event.metaKey || event.target.closest(".first") || event.pointerType === "touch" && picked.size) toggle(id);
  else {
    pick(id);
    view("card");
  }
};
$("rows").onkeydown = event => {
  const page = Math.floor($("rows").clientHeight / tall()), step = {ArrowUp: -1, ArrowDown: 1, PageUp: -page, PageDown: page, Home: -items.length, End: items.length}[event.key];
  if (event.target !== $("rows")) return;
  if (event.key === " " && people.has(chosen)) { event.preventDefault(); return toggle(chosen); }
  if (event.key === "Enter" && card) { view("card"); return $("card").focus(); }
  if ((event.ctrlKey || event.metaKey) && event.code === "KeyA") { event.preventDefault(); return mark(idsNow(), true); }
  if (!step || !items.length) return;
  event.preventDefault();
  const from = items.findIndex(item => item.key === chosen);
  let n = Math.min(items.length - 1, Math.max(0, from < 0 ? 0 : from + step));
  if (items[n].group) n += step < 0 && n > 0 ? -1 : 1;             /* past a heading: there is always a row after it */
  const {key} = items[n];
  if (event.shiftKey) {                                            /* Shift carries the selection along */
    if (!picked.size) setAnchor(chosen);
    stretch(idsNow(), key);
    setChosen(key);
    paint();
    refresh();
  } else pick(key);
  reveal(key);
  explain(lines.get(key)?.querySelector("[data-full]"));
};
document.addEventListener("keydown", event => {
  const {activeElement} = document;
  if (event.key === "Escape" && picked.size && $("list").contains(event.target)) mark([...picked], false);
  if (event.key === "/" && !activeElement.matches("input, textarea") && !document.querySelector("dialog[open]")) { event.preventDefault(); view("list"); $("find").focus(); }
});
$("seat").onclick = () => {
  const {table} = seats.get(card.id);
  $("find").value = "";
  $("league").value = 0;
  filter.marks.clear();
  sift({group: "table", kind: "", text: "", league: 0});
  view("list");
  $("rows").scrollTop = items.findIndex(item => item.group?.id === table.id) * tall();
  reveal(card.id, true);
};
