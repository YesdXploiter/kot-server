/* What is changed in the draft: a list under the button, each edit can be undone separately. */
import {$, changed, make} from "../lib/dom.js";
import {icon} from "../lib/icons.js";
import {prose} from "../lib/sums.js";
import {act, call, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {online} from "../live.js";
import {card} from "../state.js";
import {PARTS, words} from "../names.js";
import {drafts, edit, edited, editOne, SETS, wasOf} from "./draft.js";
import {thingsOf} from "./parts.js";

const hours = value => value * 3600;                               /* the shield in the draft is in hours */
function lines() {
  return Object.entries(edited()).flatMap(([name, value]) => {
    const [sign, title] = PARTS[name], was = wasOf(name);
    if (SETS.includes(name)) return Object.entries(value).map(([key, value]) => ({...thingsOf(name).find(one => one.key === key), was: words(name, was[key]), now: words(name, value), drop: () => editOne(name, key)}));
    const now = name === "gems" ? "changed" : name === "bazaar" ? "new goods" : words(name, name === "shield" ? hours(value) : value);
    return [{sign, title, was: ["gems", "bazaar", "ritual"].includes(name) ? "" : words(name, was), now, drop: () => edit(name)}];
  });
}
export function showEdits() {
  const list = drafts.has(card.id) ? lines() : [], any = list.length > 0;
  $("edits").closest(".save").classList.toggle("on", any);
  tell($("edits"), String(list.length || ""));
  call($("keep"), card.online ? "Save (Ctrl+S). New things arrive as a gift, any other edit disconnects the player" : "Save (Ctrl+S)");
  lock($("keep"), !any ? "No changes" : !online && "No connection to the server");
  if (!changed("edits", list)) return;
  $("editsBox").replaceChildren(...list.map(({sign, title, was, now, drop}) => {
    const line = make("div", "suit own"), name = make("span", "cut", title), worth = make("span", "from"), next = make("b");
    next.append(...prose(now));
    worth.append(...was ? [...prose(was), " → "] : [], next);
    line.append(icon(sign), name, worth, act("undo", `Undo: ${title}`, drop));
    return line;
  }));
}
