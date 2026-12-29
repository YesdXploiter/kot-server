/* One action on many accounts: several at a time, with progress, stop and a summary - who succeeded and why others did not. */
import {$, make, put} from "../lib/dom.js";
import {accounts, number} from "../lib/text.js";
import {say} from "../lib/notice.js";
import {openBox} from "../lib/boxes.js";
import {people} from "../state.js";
import {refresh} from "../live.js";
import {who} from "../list/list.js";
import {only} from "../list/picked.js";

const ATONCE = 4, NAMES = 40;
export let working = false;
let stopped = false;
/* act(id) returns {text}, {same} - nothing to change - or {error}; again - how to help those blocked by a raid */
export async function runAll(title, ids, act, again) {
  if (working) return;
  [working, stopped] = [true, false];
  const queue = [...ids], names = new Map(ids.map(id => [id, people.get(id)?.name || id])), good = [], same = [], bad = [];
  let why = "Not reached";
  const work = async () => {
    for (let id; !stopped && (id = queue.shift());) {
      const answer = await act(id);
      if (answer.lost) { queue.unshift(id); stopped = why = answer.error; break; }                                       /* no connection: the rest will fail too */
      if (answer.error) bad.push({id, why: answer.error, busy: !!answer.busy}); else (answer.same ? same : good).push(id);
      progress(ids.length - queue.length, ids.length);
    }
  };
  progress(0, ids.length);
  await Promise.all(Array.from({length: ATONCE}, work));
  working = false;
  progress();
  await refresh();
  for (const id of queue) bad.push({id, why});
  if (!bad.length) return say(`${title}: ${good.length ? accounts(good.length) : "nothing to change"}${good.length && same.length ? `, unchanged: ${number(same.length)}` : ""}`);
  report(title, good.length + same.length, ids.length, bad, names, again);
}
function progress(done, all) {
  const on = all !== undefined;
  $("bulk").classList.toggle("working", on);
  $("bulkWork").hidden = !on;
  $("bulkActs").hidden = on;
  if (on) put($("bulkWork").firstChild, `${number(done)} / ${number(all)}`);
  $("bulkFill").style.transform = `scaleX(${on ? done / all : 0})`;
}
function report(title, done, all, bad, names, again) {
  const groups = new Map(), busy = again ? bad.filter(one => one.busy).map(one => one.id) : [];
  for (const one of bad) {                                         /* reasons that differ only in numbers count as one */
    const why = one.why.replace(/\d[\d\u00a0]*/g, "…");
    groups.set(why, [...groups.get(why) || [], one]);
  }
  put($("doneTitle"), `${title}: done for ${number(done)} of ${accounts(all)}`);
  $("doneList").replaceChildren(...[...groups].map(([why, list]) => {
    const part = make("div", "why"), text = make("p", "cast");
    for (const [n, {id}] of list.slice(0, NAMES).entries()) {
      const name = who(id, names.get(id));
      name.addEventListener("click", () => $("doneBox").close());
      text.append(...n ? [", ", name] : [name]);
    }
    if (list.length > NAMES) text.append(` and more: ${list.length - NAMES}`);
    part.append(make("b", "", list.length > 1 ? `${why} · ${number(list.length)}` : list[0].why), text);
    return part;
  }));
  $("doneMark").hidden = !bad.some(one => people.has(one.id));
  $("doneMark").onclick = () => { only(bad.map(one => one.id).filter(id => people.has(id))); $("doneBox").close(); };
  $("doneAgain").hidden = !busy.length;
  put($("doneAgain"), `Break off raids and retry, ${busy.length}`);
  $("done").onsubmit = () => { $("doneBox").close(); if (busy.length) again(busy); };
  openBox($("doneBox"));
}
$("bulkStop").onclick = () => stopped = true;
addEventListener("beforeunload", event => working && event.preventDefault());
