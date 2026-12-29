/* Top bar and summary: numbers at the filters, what is on, closing for maintenance. */
import {$, isPressed, put} from "./lib/dom.js";
import {countdown, exact, number} from "./lib/text.js";
import {tell} from "./lib/tips.js";
import {lock} from "./lib/press.js";
import {closing, openBox} from "./lib/boxes.js";
import {world} from "./state.js";
import {command} from "./live.js";
import {showFairs} from "./boxes/fairs.js";
import {MARKS} from "./list/filter.js";

export function showServer() {
  const {server, accounts} = world, counts = {"": accounts.length, people: server.people, bots: server.bots};
  $("desk").hidden = $("tools").hidden = $("views").hidden = false;             /* nothing to show before the first server reply */
  for (const item of $("kinds").children) tell(item, number(counts[item.dataset.kind]));
  for (const item of $("marks").children) {
    const count = accounts.filter(MARKS[item.dataset.mark]).length;
    tell(item, count ? number(count) : "");
    lock(item, !count && !isPressed(item) && "None");
  }
  tell($("uptime"), exact(server.uptime) + (server.still ? ", bots paused" : ""));
  $("halt").hidden = !server.closed;
  $("close").hidden = !!server.closed;
  put($("haltLeft"), countdown(server.closed));
  showFairs();
}
$("close").onclick = () => openBox($("closeBox"));
$("open").onclick = () => command("close", {minutes: 0});
$("halt").querySelector(".group").onclick = ({target: {dataset: {add}}}) => add && command("prolong", {minutes: +add});
$("closing").onsubmit = () => closing("closeBox", command("close", {minutes: $("closing").minutes.valueAsNumber}));
$("save").onclick = () => command("save");
$("reload").onclick = () => command("reload");
