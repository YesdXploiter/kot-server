/* Guild: members and its settings dialog. */
import {$, make, put} from "../lib/dom.js";
import {sum} from "../lib/sums.js";
import {icon} from "../lib/icons.js";
import {act, tell} from "../lib/tips.js";
import {closing, openBox, sure} from "../lib/boxes.js";
import {roster} from "../lib/roster.js";
import {menu} from "../lib/menu.js";
import {card, clans, people, stateOf, world} from "../state.js";
import {command, order} from "../live.js";
import {who} from "../list/list.js";

const ROLES = {leader: "leader", officer: "officer", member: ""};
export function showGuild() {
  const guild = clans.get(card.id), members = guild?.members || [];
  $("loner").hidden = !!guild;
  $("tuneGuild").hidden = !guild;
  $("enlist").value = guild?.name || "";
  tell($("enlist"), guild?.name || "No guild");
  roster($("mates"), members, member => mate(member), {seal: one => [one, stateOf(people.get(one.id) || {}), people.get(one.id)?.name, one.id === card.id]});
}
function mate({id, role, gain, fresh}) {
  const one = people.get(id) || {}, line = make("div", "bond"), text = make("span", "cut"), worth = make("span", "number push"), rule = (name, body = {}) => command(name, {account: id, ...body});
  text.append(id === card.id ? make("b", "", one.name) : who(id, one.name));
  if (gain) worth.append(sum(gain, gain > 0 ? "+" : ""));
  line.append(make("span", "dot " + stateOf(one)), icon(one.bot ? "bot" : "person"), text, make("span", "dim", fresh ? "waits for next battle" : ROLES[role]), worth);
  line.append(act(fresh ? "swords" : "clock", fresh ? "Add to battle" : "Wait for next battle", () => rule("fights", {on: fresh})));
  if (role !== "leader") line.append(act("crown", "Make leader", () => rule("role", {role: "leader"})),
    act(role === "officer" ? "dropShield" : "gemShield", role === "officer" ? "Demote officer" : "Make officer", () => rule("role", {role: role === "officer" ? "member" : "officer"})));
  line.append(act("cross", "Remove from guild", () => rule("guild")));
  return line;
}
let ruled = "";                                                    /* which guild is being edited */
export function openGuild(name) {
  const guild = world.guilds.find(one => one.name === name), form = $("guild").elements;
  ruled = name;
  put($("guildTitle"), name);
  form.xp.max = guild.xp_needed - 1;
  for (const key of ["name", "level", "xp", "least"]) form[key].value = guild[key];
  form.arena.value = guild.arena;
  wear(guild.badge);
  openBox($("guildBox"));
}
$("guild").elements.level.oninput = () => $("guild").elements.xp.max = "";            /* only the server knows how much XP another level holds */
function wear(badge) {                                             /* the game has no crest number 1 */
  $("badges").replaceChildren(...Array.from({length: 17}, (_, n) => {
    const item = make("button"), number = n && n + 1;
    item.type = "button";
    item.value = number;
    item.style.setProperty("--n", n);
    item.setAttribute("role", "radio");
    item.setAttribute("aria-checked", number === badge);
    item.setAttribute("aria-label", `Crest ${n + 1}`);
    item.onclick = () => wear(number);
    return item;
  }));
}
$("guild").onsubmit = () => {
  const {name, level, xp, least, arena} = $("guild").elements;
  closing("guildBox", command("guild_set", {guild: ruled, name: name.value.trim(), level: +level.value, xp: +xp.value, least: +least.value, arena: +arena.value, badge: +$("badges").querySelector("[aria-checked=true]")?.value}));
};
const rule = async (name, body) => { const answer = await command(name, body); if (!answer.error) $("guildBox").close(); return answer; };
$("battle").onclick = () => sure("End the guild battle?", "There is one for all. Rewards are handed out now, guild players get disconnected.", "End", () => rule("battle"));
$("disband").onclick = () => sure(`Disband “${ruled}”?`, "Members' Honor is lost, the guild can't be restored.", "Disband", () => rule("disband", {guild: ruled}));
$("tuneGuild").onclick = () => openGuild(clans.get(card.id).name);
/* guild list with search; a missing one can be created. Used by the card and the selected accounts */
export const guildLines = (text, mine, leave = clans.has(mine)) => {                     /* mine - whose current guild is offered even if full; leave - someone has one to leave */
  const typed = $("seek").value.trim(), known = world.guilds.some(({name}) => name.toLowerCase() === text);
  const list = world.guilds.filter(({name}) => name.toLowerCase().includes(text)).map(({name, members, seats}) => ({value: name, text: name, side: `${members.length} / ${seats}`, why: members.length >= seats && name !== clans.get(mine)?.name && "full"}));
  return {list: [...!text && leave ? [{value: "", text: "No guild", kind: "cross"}] : [], ...list, ...typed.length >= 3 && !known ? [{value: typed, text: `Create “${typed}”`, kind: "plus"}] : []], rest: ""};
};
menu($("enlist"), text => guildLines(text, card.id), name => name !== (clans.get(card.id)?.name || "") && order("guild", {guild: name}), {hint: "Name"});
