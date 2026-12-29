/* List rows: account, league table and guild. */
import {make, put} from "../lib/dom.js";
import {number, span} from "../lib/text.js";
import {putSum, sum} from "../lib/sums.js";
import {icon} from "../lib/icons.js";
import {act, caption} from "../lib/tips.js";
import {chosen, leagues, stateOf} from "../state.js";
import {drafts} from "../card/draft.js";
import {endSeason} from "../boxes/season.js";
import {openGuild} from "../card/guild.js";
import {mark, picked, spread} from "./picked.js";

const STATES = {ice: "Frozen", on: "Online", off: "Offline"};
export function tick(name) {
  const item = make("span", "tick");
  item.append(icon("check"));
  item.title = name;
  return item;
}
const badge = kind => { const item = make("span", "badge"); item.append(icon(kind), make("span")); return item; };
export function accountLine({key}) {
  const line = make("div"), first = make("span", "first"), name = make("span", "name");
  line.id = "row" + key;
  line.dataset.id = key;
  line.setAttribute("role", "option");
  first.append(make("span"), tick(""));
  name.append(make("span", "place"), make("span", "cut"), badge("report"), badge("ban"));
  line.append(first, name, make("span", "number"), make("span", "number sum"), make("span", "league cut"), make("span"), make("span"));
  return line;
}
export function drawAccount(line, {one, place, other}) {
  const [first, name, level, rating, league, shield, seen] = line.children, [dot] = first.children, state = stateOf(one), on = picked.has(one.id), draft = drafts.has(one.id);
  line.className = `line${draft ? " draft" : ""}${one.bot ? "" : " human"}${other ? " other" : ""}${on ? " picked" : ""}`;
  line.setAttribute("aria-selected", one.id === chosen);
  line.setAttribute("aria-checked", on);
  first.setAttribute("aria-checked", on);
  dot.className = "dot " + state;
  caption(first, state === "war" ? `Raiding ${one.siege}` : STATES[state]);
  const [seat, title, reports, ban] = name.children;
  seat.hidden = !place;
  put(seat, String(place || ""));
  put(title, one.name);
  reports.hidden = !one.reports;
  put(reports.lastChild, String(one.reports));
  ban.hidden = !one.banned;
  caption(name, [`${one.name}, ${one.bot ? "bot" : "player"} ${one.code}`, one.banned && "banned", one.reports && `reports ${one.reports}`, draft && "has unsaved edits"].filter(Boolean).join(", "));
  put(level, String(one.level));
  putSum(rating, one.rating);
  put(league, leagues[one.league - 1] || "–");
  put(shield, one.shield > 0 ? span(one.shield) : "");
  put(seen, one.online ? "now" : span(one.seen));
}
export function groupLine({group: {id, league, name}}) {
  const line = make("div", "line table"), all = make("button", "all");
  all.type = "button";
  all.setAttribute("role", "checkbox");
  all.append(tick("Select all from here"));
  line.setAttribute("role", "presentation");
  line.append(all, make("span", "cut"), make("span", "dim cut"), make("span", "dim push"), name ? act("tune", "Edit guild", () => openGuild(name)) : act("finish", "End season", () => endSeason({id, league})));
  return line;
}
export function drawGroup(line, {group, ids}) {
  const [all, title, size, state] = line.children, on = spread(ids);
  all.setAttribute("aria-checked", on);
  all.onclick = () => mark(ids, on !== "true");
  if (group.name) {
    const {name, level, members, seats, score, rival, left} = group;
    put(title, name);
    put(size, `lvl ${level}, ${members.length} / ${seats}`);
    const seal = JSON.stringify([rival, score, span(left)]);
    if (state.dataset.seal === seal) return;
    state.dataset.seal = seal;
    state.replaceChildren(...rival ? [sum(score), " : ", sum(rival.score), `, ${span(left)} left`] : ["no rival"]);
    caption(state, rival ? `Vs “${rival.name}”` : "");
  } else {
    put(title, leagues[group.league - 1]);
    put(size, `${number(group.members.length)} at the table`);
    put(state, `${span(group.left)} left`);
  }
}
