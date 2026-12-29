/* Trap layout: the server finds it itself and shows the result. */
import {$, changed, put} from "../lib/dom.js";
import {fine, percent} from "../lib/text.js";
import {caption, fact, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {choices} from "../lib/menu.js";
import {card, rules} from "../state.js";
import {TRAPS} from "../names.js";
import {order} from "../live.js";
import {edited} from "./draft.js";

/* The map is the game's own view of the dungeon: same cells, places and pictures. */
const CELL = 128, SIDE = 160, ROW = 7;                              /* dungeon cell; picture sheet cell and how many per row */
const LOOKS = [1, 2, 7, 11, 12, 4, 6, 8, 9, 10, 14, 21, 39, 40, 42, 44, 46, 47, 48];                          /* order of pictures on the sheet */
const NAMED = {1: "Door", 2: "Totem", 7: "Gravity switch", 11: "Platform", 12: "Trampoline"};
const LIFT = {1: -40, 2: -26}, SIZES = {1: [80, 110], 2: [128, 160]};      /* for door and totem the game stores the floor spot, not the middle; traps are all about 72 */
const AIMS = {0: [-1, 0], 90: [0, -1], 180: [1, 0], 270: [0, 1]};
function shape(tag, values, ...inside) {
  const item = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [name, value] of Object.entries(values)) item.setAttribute(name, value);
  item.append(...inside);
  return item;
}
/* who walks - path, blue guard - circle, cannons - where they shoot */
function reach([kind, x, y, a = 0, b = 0, c = 0]) {
  const line = (dx, dy, look) => shape("line", {class: `reach ${look}`, x1: x, y1: y, x2: x + dx, y2: y + dy});
  if (kind === 9) return line(a, b, "walk");
  if (kind === 42) return line(b, c, "walk");
  if (kind === 10) return shape("circle", {class: "reach", cx: x + a, cy: y + b, r: Math.hypot(a, b)});
  const [dx, dy] = [4, 39, 46].includes(kind) && AIMS[a] || [0, 0], far = kind === 39 ? 200 : 2 * CELL;
  return dx || dy ? line(dx * far, dy * far, "shot") : null;
}
function thing([kind, x, y, a = 0], n) {
  const look = Math.max(0, LOOKS.indexOf(kind)), name = NAMED[kind] || rules.traps.find(one => one.kind === kind)?.title || "";
  const turn = kind === 48 ? (a > 0 ? "scale(-1 1)" : "") : ![4, 21, 39, 44, 46].includes(kind) ? "" : a === 180 ? "scale(-1 1)" : `rotate(${a})`;
  const picture = shape("svg", {x: -SIDE / 2, y: -SIDE / 2, width: SIDE, height: SIDE, viewBox: `${look % ROW * SIDE} ${Math.floor(look / ROW) * SIDE} ${SIDE} ${SIDE}`},
    shape("image", {href: "img/traps.webp", width: ROW * SIDE, height: Math.ceil(LOOKS.length / ROW) * SIDE}));
  const [width, height] = SIZES[kind] || [72, 72], face = shape("rect", {class: "face", x: -width / 2, y: -height / 2, width, height, title: name});
  face.title = name;                                               /* SVG shapes have no title of their own, the tooltip takes the name from there */
  return shape("g", {transform: `translate(${x} ${y + (LIFT[kind] || 0)})`}, shape("g", {transform: turn}, shape("g", {class: "thing", style: `--n: ${n}`}, picture)), face);
}
function drawScheme(room, things) {
  const open = room.flatMap((row, y) => [...row].flatMap((cell, x) => cell === "#" ? [] : [`M${x * CELL} ${y * CELL}h${CELL}v${CELL}h-${CELL}z`])).join("");
  const half = CELL / 2, cells = shape("pattern", {id: "schemeGrid", width: half, height: half, patternUnits: "userSpaceOnUse"}, shape("path", {d: `M0 ${half}V0H${half}`}));      /* grid, as in the game's editor */
  $("scheme").replaceChildren(cells, shape("path", {class: "edge", d: open}), shape("path", {class: "floor", d: open}), shape("path", {fill: "url(#schemeGrid)", d: open}), ...things.map(reach).filter(Boolean), ...things.map(thing));
}
const wantedTraps = () => [...$("demand").children].slice(1);
export function showLayout() {
  const {dungeon, design} = card, found = design?.found, searching = design && !design.done, title = kind => rules.traps.find(one => one.kind === kind)?.title || "";
  tell($("layout"), dungeon.difficulty === null ? "custom" : fine(dungeon.difficulty));
  caption($("layout"), `Trap layout, ${dungeon.difficulty === null ? "set by the player" : "difficulty"}`);
  put($("schemeTitle"), searching ? "Searching. Current one for now" : found ? `Found: difficulty ${fine(found.difficulty)}, was ${dungeon.difficulty === null ? "unknown" : fine(dungeon.difficulty)}`
    : design ? "Nothing found. Change the difficulty or traps" : dungeon.difficulty === null ? "Now: traps placed by the player" : `Now: difficulty ${fine(dungeon.difficulty)}`);
  const things = found?.things || dungeon.things;
  if (changed("scheme", [dungeon.room, things])) drawScheme(dungeon.room, things);
  if (changed("odds", found?.odds)) $("odds").replaceChildren(...(found?.odds || []).map((share, n) => {
    const name = ["Newcomers", "Regulars", "Masters"][n];
    return fact(["person", "swords", "crown"][n], `${name}: share that passes on the first try`, `${name} ${percent(share)}`);
  }));
  if (changed("hardness", rules.levels)) choices($("hardness"), rules.levels.map(([value, share]) => ({value: String(value), text: `Difficulty ${fine(value)}`, side: `pass ${percent(share)}`})));
  const picks = wantedTraps(), chosen = picks.map(item => +item.value).filter(Boolean);
  for (const item of picks) {                                      /* what can't go next to the chosen one is not in the list */
    const rest = chosen.filter((kind, n) => n !== chosen.indexOf(+item.value)), fits = kind => dungeon.fits.includes(kind) && !(rules.tricky.includes(kind) && rest.some(one => rules.tricky.includes(one))) && rest.filter(one => one === kind).length < 2;
    if (item.value && !fits(+item.value)) item.value = "";
    if (changed(item.title || item.dataset.name, [dungeon.fits, rest])) choices(item, [{value: "", text: "Any"}, ...dungeon.fits.filter(fits).map(kind => ({value: String(kind), text: title(kind), kind: TRAPS[kind]}))]);
    lock(item, searching && "Searching");
  }
  lock($("hardness"), searching && "Searching");
  const go = $("seekLayout"), moved = "home" in edited() || "trap_set" in edited();
  put(go.lastElementChild, searching ? "Searching…" : design ? "Another one" : "Find");
  if (searching && !go.classList.contains("busy")) go.style.cssText = `--most: ${rules.patience}s; --spent: -${design.spent}s`;
  go.classList.toggle("busy", !!searching);
  lock(go, searching ? "Searching" : moved && "Save the dungeon first");
  $("dropLayout").hidden = !design;
  caption($("dropLayout"), searching ? "Stop searching" : "Forget the found one");
  $("useLayout").hidden = !found;
  lock($("useLayout"), moved ? "Save the dungeon first" : card.siege && "The dungeon is being raided");
}
$("demand").oninput = showLayout;
$("seekLayout").onclick = () => order("design", {difficulty: +$("hardness").value, traps: wantedTraps().map(item => item.value).filter(Boolean).join(" ")});
$("dropLayout").onclick = () => order("design_drop");
$("useLayout").onclick = () => order("design_use");
