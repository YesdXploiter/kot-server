/* Events and console in one feed. */
import {$, make} from "./lib/dom.js";
import {rise} from "./lib/motion.js";
import {prose} from "./lib/sums.js";
import {people, world} from "./state.js";
import {post, refresh} from "./live.js";
import {who} from "./list/list.js";
import {crowd} from "./lib/boxes.js";

let last = 0, uptime = 0, low = true;                              /* low - the feed is at the bottom; while scrolled, it stays */
const echoes = new Set();                                          /* console replies that will also arrive as an event */
const sink = () => { if (low) $("out").scrollTop = $("out").scrollHeight; };
$("out").onscroll = () => low = $("out").scrollHeight - $("out").scrollTop - $("out").clientHeight < 40;
new ResizeObserver(sink).observe($("out"));
function write(...news) {
  $("out").append(...news);
  while ($("out").children.length > 500) $("out").firstChild.remove();
  sink();
}
function merge() {                                                 /* an event takes the place of the same reply */
  for (const reply of echoes) {
    let twin = reply.nextElementSibling;
    while (twin && twin.querySelector("time ~ *")?.textContent !== reply.textContent) twin = twin.nextElementSibling;
    if (twin || !reply.isConnected) echoes.delete(reply);
    if (twin) reply.replaceWith(twin);
  }
  sink();
}
/* the same thing in a row for many is one line: “letter sent · 150” */
const TOGETHER = 2500, timeOf = event => Date.now() - event.ago * 1000;
const split = text => { const [, name, deed] = text.match(/^(.*?): (.*)$/) || []; return {name, deed}; };
const bare = deed => deed.replace(/^gift, |\. The player is disconnected$/g, "").replace(/ \d[\d\u00a0]*(?=,|$)/g, "");           /* without what differs for each */
function fold(event) {
  const line = $("out").lastElementChild, now = split(event.text), old = line?.event && split(line.event.text);
  if (!old?.name || !now.name || old.name === now.name || Math.abs(line.at - timeOf(event)) > TOGETHER) return false;
  const was = line.deed || old.deed, deed = was === now.deed ? was : bare(was) === bare(now.deed) && bare(was);
  if (!deed) return false;
  line.names ||= [old.name];
  line.names.push(now.name);
  Object.assign(line, {event, deed, at: timeOf(event)});
  const text = make("span");
  text.append(...prose(deed), ` · ${line.names.length}`);
  text.title = crowd(line.names);
  line.lastElementChild.replaceWith(text);
  return true;
}
function eventLine(event) {
  const line = make("p", `event${people.get(event.account)?.bot ? " quiet" : ""}`);
  Object.assign(line, {event, at: timeOf(event)});
  line.append(make("time", "", new Date(line.at).toLocaleTimeString("en-US", {hour: "2-digit", minute: "2-digit", hourCycle: "h23"})), who(event.account, ...prose(event.text)));
  return line;
}
export function showEvents() {
  if (world.server.uptime < uptime) {                              /* the server restarted, event count began anew */
    last = 0;
    echoes.clear();
  }
  uptime = world.server.uptime;
  const fresh = world.events.filter(event => event.n > last).reverse(), first = !last;
  if (!fresh.length) return;
  last = fresh.at(-1).n;
  for (const event of fresh) if (!fold(event)) {
    const line = eventLine(event);
    write(line);
    if (!first) rise(line);
  }
  $("views").querySelector("[data-view=log]").classList.toggle("ask", !first && $("desk").dataset.view !== "log");
  merge();
}
$("views").addEventListener("click", event => event.target.closest("[data-view=log]")?.classList.remove("ask"));
const typed = [];
let at = 0, draft = "";
$("console").onsubmit = async () => {
  const line = $("line").value.trim(), reply = make("p", "dim", "…");
  if (!line) return;
  if (typed.at(-1) !== line) typed.push(line);
  at = typed.length;
  $("line").value = "";
  low = true;
  write(make("p", "asked", line), reply);
  const answer = await post("console", {line});
  reply.className = answer.error ? "bad" : "";
  reply.replaceChildren(...prose((answer.error || answer.text).replace(/(\S) {3,}/g, "$1 – ")));
  if (!answer.error) echoes.add(reply);
  merge();
  refresh(line.startsWith("reload"));
};
$("line").onkeydown = event => {
  const step = {ArrowUp: -1, ArrowDown: 1}[event.key];
  if (!step) return;
  event.preventDefault();
  if (at + step < 0 || at + step > typed.length) return;
  if (at === typed.length) draft = $("line").value;
  at += step;
  $("line").value = typed[at] ?? draft;
};
