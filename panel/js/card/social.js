/* Card tabs: friends, stolen gems, reports. They act at once, without a draft. */
import {$, make, press, put} from "../lib/dom.js";
import {accounts, ago, letters} from "../lib/text.js";
import {rise} from "../lib/motion.js";
import {sum} from "../lib/sums.js";
import {icon} from "../lib/icons.js";
import {act, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {sure} from "../lib/boxes.js";
import {roster} from "../lib/roster.js";
import {menu, more, MOST} from "../lib/menu.js";
import {card, holds, people, rules, stateOf, world} from "../state.js";
import {command, order} from "../live.js";
import {who} from "../list/list.js";
import {gemOf} from "./gems.js";

export function turnTo(name) {
  for (const item of $("tabs").children) press(item, item.dataset.tab === name);
  for (const item of document.querySelectorAll("[data-for]")) {
    const back = item.hidden && item.dataset.for === name;
    item.hidden = item.dataset.for !== name;
    if (back) rise(item);
  }
}
const live = one => stateOf(people.get(one.id) || {});
export function showSocial() {
  const {friends, thefts, reports} = card.social, {most} = rules, lost = thefts.filter(one => !one.returned), [raids, bonds, , stolen, claims] = $("tabs").children, asks = friends.filter(one => one.bond === "asks");
  raids.classList.toggle("hot", !!card.siege);
  tell(bonds, String(friends.length || ""));
  tell(stolen, String(lost.length || ""));
  tell(claims, String(reports.length || ""));
  bonds.classList.toggle("ask", asks.length > 0);
  claims.classList.toggle("hot", reports.length > 0);
  $("lonely").hidden = friends.length > 0;
  $("theftBox").hidden = !thefts.length;
  $("whole").hidden = thefts.length > 0;
  $("reportBox").hidden = !reports.length;
  $("clean").hidden = reports.length > 0;
  lock($("forgive"), !reports.length && "No reports");
  lock($("returnAll"), !lost.length && "Nothing to return");
  lock($("acceptAll"), !asks.length ? "No requests" : friends.filter(one => one.bond === "friend").length + asks.length > most.friends && "Not all would fit");
  lock($("partAll"), !friends.length && "No friends");
  lock($("befriend"), friends.length >= most.friends && "Friend limit reached");
  tell($("befriend"), `${friends.filter(one => one.bond === "friend").length} / ${most.friends}`);
  roster($("friends"), friends, friend, {seal: one => [one, live(one)]});
  roster($("thefts"), thefts.map(({ago, ...one}) => one), theft);
  roster($("reports"), reports.map(({ago, ...one}, n) => ({...one, known: people.has(one.by), n: reports.length - n})), report, {key: one => one.n});
  for (const [list, box] of [[thefts, "thefts"], [reports, "reports"]]) list.forEach((one, n) => put($(box).rows[n].cells[2], ago(one.ago)));
}
function friend({id, name, bot, bond}) {
  const line = make("div", "bond"), text = make("span", "cut");
  text.append(who(id, name));
  line.append(make("span", "dot " + live({id})), icon(bot ? "bot" : "person"), text, make("span", "dim push", {asks: "wants to be friends", asked: "no answer yet"}[bond] || ""));
  if (bond !== "friend") line.append(act("check", bond === "asks" ? "Accept" : "Befriend now", () => order("friend", {who: id})));
  line.append(act("cross", bond === "friend" ? "Unfriend" : "Remove request", () => order("unfriend", {who: id})));
  return line;
}
function theft({id, value, colour, thief, returned, saver, tried, helpers}) {
  const line = make("tr"), gem = make("td"), robber = make("td"), back = make("td", "number");
  gem.append(gemOf(colour, value), sum(value));
  if (returned) back.append(make("span", "dim", saver ? "returned by " : "returned"), saver ? who(saver.id, saver.name) : "");
  else back.append(act("undo", "Return gem", () => order("give_back", {theft: id})));
  robber.append(thief ? who(thief.id, thief.name) : "–");
  if (!returned && tried) back.firstChild.before(make("span", "dim", helpers ? `friends searching, ${helpers} ` : "friends searching "));
  line.append(gem, robber, make("td"), back);
  return line;
}
function report({by, name, reason}) {
  const line = make("tr"), from = make("td");
  from.append(who(by, name || by));
  line.append(from, make("td", "", rules.reports[reason] || `reason ${reason}`), make("td"));
  return line;
}
async function each(list, name, body) {                            /* one command per each, until the first error */
  const account = card.id;
  let answer = {};
  for (const one of list) if ((answer = await command(name, {account, ...body(one)})).error) break;
  return answer;
}
$("forgive").onclick = () => order("forgive");
$("returnAll").onclick = () => each(card.social.thefts.filter(one => !one.returned), "give_back", ({id}) => ({theft: id}));
$("acceptAll").onclick = () => each(card.social.friends.filter(one => one.bond === "asks"), "friend", ({id}) => ({who: id}));
$("partAll").onclick = () => {
  const {friends} = card.social;
  sure(`Unfriend everyone from “${card.name}”?`, `Friends and requests: ${accounts(friends.length)}.`, "Unfriend", () => each(friends, "unfriend", ({id}) => ({who: id})), friends.map(one => one.name));
};
$("tabs").onclick = event => { const item = event.target.closest("button"); if (item) turnTo(item.dataset.tab); };
menu($("befriend"), (text, sort) => {
  const known = new Set([card.id, ...card.social.friends.map(one => one.id)]), list = world.accounts.filter(one => !known.has(one.id) && (!sort || one.bot === (sort === "bots")) && holds(one, text)).sort((a, b) => a.bot - b.bot || letters.compare(a.name, b.name));
  return {list: list.slice(0, MOST).map(one => ({value: one.id, one})), rest: more(list)};
}, id => order("friend", {who: id}), {sorts: true});
