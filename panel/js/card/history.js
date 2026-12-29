/* Dungeon defence log. */
import {$, make, put} from "../lib/dom.js";
import {ago} from "../lib/text.js";
import {cell} from "../lib/sums.js";
import {roster} from "../lib/roster.js";
import {card, people} from "../state.js";
import {who} from "../list/list.js";

export function showLog() {
  const {log} = card, turns = {};
  $("quiet").hidden = log.length > 0;
  $("logBox").hidden = !log.length;
  /* an entry has no number: it is recognised by content, equal ones are counted from the end */
  const list = log.map(({ago, ...raid}) => ({...raid, known: people.has(raid.id)})).reverse().map(raid => { const text = JSON.stringify(raid); turns[text] = (turns[text] || 0) + 1; return {...raid, turn: turns[text]}; }).reverse();
  roster($("log"), list, raid => {
    const line = make("tr"), thief = make("td");
    thief.append(who(raid.id, raid.name));
    line.append(thief, make("td"), make("td", raid.stars ? "stars" : "dim", raid.stars ? "★".repeat(raid.stars) : "not reached"), cell(raid.gold), cell(raid.gem), cell(raid.deaths));
    return line;
  }, {key: raid => JSON.stringify(raid)});
  log.forEach((raid, n) => put($("log").rows[n].cells[1], ago(raid.ago)));
}
