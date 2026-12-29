/* Bar under the list: what to do with all selected. */
import {$, put} from "../lib/dom.js";
import {accounts, number} from "../lib/text.js";
import {label} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {sure} from "../lib/boxes.js";
import {menu} from "../lib/menu.js";
import {clans, people, seats, world} from "../state.js";
import {post} from "../live.js";
import {compose} from "../boxes/letters.js";
import {endSeasons} from "../boxes/season.js";
import {guildLines} from "../card/guild.js";
import {SHIELDS} from "../card/home.js";
import {mark, onPicked, picked} from "../list/picked.js";
import {alter} from "./alter.js";
import {openEdit} from "./edit.js";
import {openGift} from "./gift.js";
import {runAll, working} from "./run.js";

const button = name => $("bulkActs").querySelector(`[data-deed="${name}"]`);
const chosen = (fits = () => true) => [...picked].filter(id => people.has(id) && fits(people.get(id))), names = ids => ids.map(id => people.get(id).name);
const each = (title, ids, name, body = {}) => runAll(title, ids, id => post(name, {account: id, ...body}));
const asked = (title, text, yes, ids, run) => sure(title, text, yes, () => { run(); return {}; }, names(ids));
/* whom the action fits and what to say if nobody */
const FITS = {raid: [one => !one.banned && !one.frozen && !one.siege, "Nobody to raid"], season: [one => seats.has(one.id), "Nobody sits at a league table"], kick: [one => one.online, "Nobody is online"]};
const FULL = "The guild is full";
async function join(id, guild, run) {                              /* the server is not bothered with what surely can't work */
  const now = clans.get(id), next = guild && world.guilds.find(({name}) => name === guild);
  if (now === next || !now && !guild) return {same: true};
  if (guild && people.get(id)?.league === 1) return {error: "Guilds open after the first league"};
  if (run.full ||= next && next.members.length >= next.seats) return {error: FULL};
  const answer = await post("guild", {account: id, guild});
  run.full ||= answer.error === FULL;
  return answer;
}
const DEEDS = {
  letter: () => { const ids = chosen(); compose(`Letter: ${accounts(ids.length)}`, ids.join(), letter => { runAll("Letter", ids, id => post("letter", {account: id, ...letter})); return {}; }); },
  gift: () => openGift(chosen()),
  edit: () => openEdit(chosen()),
  raid: () => { const ids = chosen(FITS.raid[0]); asked(`Send thieves to raid ${accounts(ids.length)}?`, "Each gets a bot of similar strength. Those online get it after they leave.", "Send", ids, () => each("Raid", ids, "raid", {thief: "", outcome: "", gem: ""})); },
  season: () => endSeasons(chosen(FITS.season[0])),
  kick: () => { const ids = chosen(FITS.kick[0]); asked(`Kick out ${accounts(ids.length)}?`, "They can log in again right away.", "Kick out", ids, () => each("Kicked out", ids, "kick")); },
  delete: () => { const ids = chosen(); asked(`Delete ${accounts(ids.length)}?`, "They can't be restored.", `Delete forever, ${ids.length}`, ids, () => each("Deleted", ids, "delete")); },
};
for (const [name, run] of Object.entries(DEEDS)) button(name).onclick = run;
menu(button("shield"), () => [...SHIELDS, ...chosen(one => one.shield > 0).length ? [{value: "0", text: "Remove shield", kind: "dropShield"}] : []], (hours, {text}) => {
  const give = (ids, interrupt) => runAll(+hours ? `Shield, ${text}` : text, ids, id => alter(id, () => ({shield: +hours}), interrupt), ids => give(ids, true));
  give(chosen(one => +hours || one.shield > 0));
});
menu(button("guild"), text => guildLines(text, null, chosen(one => clans.has(one.id)).length), guild => {
  const ids = chosen(one => guild || clans.has(one.id)), seats = {full: false}, run = () => runAll(guild ? `In guild “${guild}”` : "No guild", ids, id => join(id, guild, seats));
  if (guild) run(); else asked(`Remove from guilds ${accounts(ids.length)}?`, "Honor earned in the guild will be lost.", "Remove", ids, run);
}, {hint: "Name"});
menu(button("ban"), () => [[true, "Ban", "ban"], [false, "Unban", "check"]].map(([on, text, kind]) => ({value: on ? "1" : "", kind, text, count: chosen(one => one.banned !== on).length})).filter(one => one.count).map(one => ({...one, side: number(one.count)})), value => {
  const on = !!value, ids = chosen(one => one.banned !== on), run = () => each(on ? "Banned" : "Unbanned", ids, "ban", {on});
  if (on) asked(`Ban ${accounts(ids.length)}?`, "Those online get disconnected. Bots stop logging in and raiding.", "Ban", ids, run); else run();
});
export function showBulk() {
  const count = picked.size;
  $("bulk").hidden = !count && !working;
  if (!count) return;
  put($("bulkNone").lastElementChild, number(count));
  label($("bulkNone"), `Clear selection of ${accounts(count)}`);
  for (const [name, [fits, why]] of Object.entries(FITS)) lock(button(name), !chosen(fits).length && why);
}
$("bulkNone").onclick = () => { if (!working) mark([...picked], false); };
onPicked(showBulk);
