/* Drop-down lists: one for the whole page, no native ones. */
import {$, make, put} from "./dom.js";
import {number} from "./text.js";
import {figure, icon} from "./icons.js";
import {explain, tell} from "./tips.js";
import {isLocked} from "./press.js";
import {shake} from "./motion.js";
import {stateOf} from "../state.js";

const menus = new Map();                                           /* button -> {options: text => rows, choose, seek}; row - {value, text, side, kind, why: why not} or {value, one: account} */
export const narrow = matchMedia("(max-width: 759.9px)");         /* phone */
export let owner = null, options = [], active = -1;
export function menu(item, options, choose, seek) {                /* choose(value, option) */
  menus.set(item, {options, choose, seek});
  item.setAttribute("aria-haspopup", "listbox");
  item.setAttribute("aria-expanded", false);
  item.onclick = () => owner === item ? shut() : unfold(item);
}
export function choices(item, list) {                              /* a choice field: the value lives in item.value, as in a normal field */
  const lines = () => typeof list === "function" ? list() : list, face = () => tell(item, lines().find(one => one.value === item.value)?.text || "");
  if (!menus.has(item)) new MutationObserver(() => item.face()).observe(item, {attributeFilter: ["value"]});
  menu(item, lines, value => { item.value = value; item.dispatchEvent(new Event("input", {bubbles: true})); });
  item.face = face;
  face();
}
function unfold(item) {
  const {seek} = menus.get(item);
  shut();
  explain(null);
  owner = item;
  item.setAttribute("aria-expanded", true);
  $("seekBox").hidden = !seek;
  $("sorts").hidden = !seek?.sorts;
  $("seek").value = "";
  $("seek").placeholder = seek?.hint || "Name or ID";
  for (const one of $("sorts").children) one.setAttribute("aria-pressed", false);
  $("menu").style.cssText = `min-width: ${Math.max(item.offsetWidth, seek ? 320 : 0)}px`;
  (item.closest("dialog") || document.body).append($("menu"));     /* the browser won't let anything outside an open dialog be clicked */
  $("menu").showPopover();
  fill();
  hang($("menu"), item, 360);
  if (seek && !narrow.matches) $("seek").focus();                  /* on a phone the keyboard would pop up */
  point(active);
}
export function hang(list, item, most) {                           /* below the button, or above if tight; on a phone - at the bottom, under the finger */
  list.style.maxHeight = list.style.left = "";                     /* the old place must not affect the size */
  if (narrow.matches) { list.style.top = list.style.bottom = ""; return; }
  const box = item.getBoundingClientRect(), under = innerHeight - box.bottom - 10, above = box.top - 10, down = under >= Math.min(most, list.offsetHeight) || under >= above;
  list.style.maxHeight = Math.min(most, down ? under : above) + "px";
  list.style.left = Math.max(6, Math.min(box.left, innerWidth - list.offsetWidth - 6)) + "px";
  list.style.setProperty("--from", down ? "-6px" : "6px");
  [list.style.top, list.style.bottom] = down ? [box.bottom + 4 + "px", "auto"] : ["auto", innerHeight - box.top + 4 + "px"];
}
export function shut() {
  if (!owner) return;
  const item = owner, back = $("menu").contains(document.activeElement);
  owner = null;
  item.setAttribute("aria-expanded", false);
  item.removeAttribute("aria-activedescendant");
  $("menu").hidePopover();
  if (back) item.focus();
}
function fill() {
  const sort = $("sorts").querySelector("[aria-pressed=true]")?.dataset.sort, {list = [], rest = ""} = [menus.get(owner).options($("seek").value.trim().toLowerCase(), sort)].map(found => Array.isArray(found) ? {list: found} : found)[0];
  options = list;
  $("options").replaceChildren(...options.map((option, n) => {
    const line = make("div", "option"), {one} = option;
    line.id = "option" + n;
    line.setAttribute("role", "option");
    line.setAttribute("aria-selected", option.value === owner.value);
    if (one) line.append(make("span", "dot " + stateOf(one)), icon(one.bot ? "bot" : "person"), make("span", `name cut${one.bot ? "" : " human"}`, one.name), ...one.shield > 0 ? [icon("shield")] : [], figure("level", String(one.level)), figure("gem", one.rating));
    else line.append(...option.kind ? [icon(option.kind)] : [], make("span", "name cut", option.text), ...option.side && !option.why ? [make("span", "figure", option.side)] : []);
    if (option.why) {
      line.classList.add("off");
      line.setAttribute("aria-disabled", true);
      line.append(make("span", "figure", option.why));
    }
    line.onpointermove = () => active !== n && point(n, true);
    line.onclick = () => choose(n);
    return line;
  }));
  $("options").scrollTop = 0;
  put($("rest"), options.length ? rest : "Nothing found");
  $("rest").hidden = !$("rest").textContent;
  point(Math.max(0, options.findIndex(option => option.value === owner.value)));
}
function point(n, still) {
  const holder = $("seekBox").hidden ? owner : $("seek"), line = $("options").children[n];
  $("options").children[active]?.classList.remove("on");
  active = line ? n : -1;
  if (!line) return holder.removeAttribute("aria-activedescendant");
  line.classList.add("on");
  if (!still) line.scrollIntoView({block: "nearest"});
  holder.setAttribute("aria-activedescendant", line.id);
}
function choose(n) {
  const option = options[n], {choose} = menus.get(owner);
  if (!option) return;
  if (option.why) return shake($("options").children[n]);
  shut();
  choose(option.value, option);
}
$("seek").oninput = fill;
$("sorts").onclick = event => {
  const item = event.target.closest("button");
  if (!item) return;
  for (const one of $("sorts").children) one.setAttribute("aria-pressed", one === item && item.getAttribute("aria-pressed") !== "true");
  fill();
  $("seek").focus();
};
document.addEventListener("keydown", event => {
  if (!owner) {
    const item = event.target.closest?.(".pick");
    if (menus.has(item) && ["ArrowDown", "ArrowUp"].includes(event.key) && !item.disabled && !isLocked(item)) { event.preventDefault(); unfold(item); }
    return;
  }
  const step = {ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8}[event.key], typing = event.target === $("seek");
  if (step) point(Math.min(options.length - 1, Math.max(0, active + step)));
  else if (event.key === "Enter" || event.key === " " && !typing) { if (event.target.closest("#sorts")) return; choose(active); }
  else if (event.key === "Escape") shut();
  else if (event.key === "Tab" && $("sorts").hidden) return shut();
  else if (!typing && event.key.length === 1) {                    /* a letter jumps to the row starting with it */
    const n = [...options.keys()].map(n => (n + active + 1) % options.length).find(n => options[n].text?.toLowerCase().startsWith(event.key.toLowerCase()));
    if (n !== undefined) point(n);
  } else return;
  event.preventDefault();
  event.stopPropagation();
}, true);
let spent = false;                                                 /* on a phone a tap outside the sheet only closes it */
export const spend = () => spent = narrow.matches;
document.addEventListener("pointerdown", event => {
  spent = false;
  if (!owner || $("menu").contains(event.target) || owner.contains(event.target)) return;
  shut();
  spend();
}, true);
for (const name of ["mousedown", "click"]) document.addEventListener(name, event => {
  if (!spent) return;
  spent = name !== "click";
  event.preventDefault();
  event.stopImmediatePropagation();
}, true);
document.addEventListener("scroll", event => { if (owner && !narrow.matches && event.target.contains(owner)) shut(); }, true);
addEventListener("resize", () => narrow.matches || shut());         /* on a phone the popping keyboard also changes the size */
export const MOST = 40;
export const more = list => list.length > MOST ? `and more: ${number(list.length - MOST)}, search by name` : "";
