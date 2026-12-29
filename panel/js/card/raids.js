/* Raid: who on whom and how it ends. */
import {$, changed, make, put} from "../lib/dom.js";
import {span} from "../lib/text.js";
import {call, tell} from "../lib/tips.js";
import {lock} from "../lib/press.js";
import {choices, menu, more, MOST} from "../lib/menu.js";
import {card, holds, people, rules, world} from "../state.js";
import {command, order} from "../live.js";
import {who} from "../list/list.js";

/* how the raid ends; a gem is stolen only during a ritual */
const FATES = [{value: "", text: "As it goes"}, {value: "fail", text: "Dies", outcome: "fail"}, {value: "win", text: "Robs", outcome: "win"},
  {value: "take", text: "Steals a gem", outcome: "win", gem: "take"}, {value: "leave", text: "Robs, leaves gem", outcome: "win", gem: "leave"}];
let aim = {into: true, other: ""};                                 /* into - this home is robbed, else it robs; other - the second one */
export const aimAnew = () => aim = {into: !card.bot, other: ""};
export function showRaids() {
  const {siege, order} = card, {into} = aim, other = people.get(aim.other), house = into ? card : other;
  $("war").hidden = !siege && !order;
  $("stop").hidden = !siege;
  $("cancel").hidden = !!siege || !order;
  $("thief").classList.toggle("bad", !!siege);
  if (changed("thief", !!siege && [siege.id, siege.name, people.has(siege.id)]))
    $("thief").replaceChildren(...siege ? ["Raided by ", who(siege.id, siege.name)] : [], make("span"));
  put($("thief").lastChild, siege ? `, ${span(siege.left).replace(" ", "\u00a0")}\u00a0left` : !order ? "" : order.prepared ? `${order.name} waits for them to leave the game`
    : `${order.name} is studying the dungeon${order.round ? `, attempt ${order.round + 1}` : ""}`);
  if (!$("peace").disabled) $("peace").checked = !card.peace;
  $("duel").classList.toggle("into", into);
  $("turn").hidden = !card.bot;                                    /* a player can't be sent */
  $("toward").hidden = card.bot;
  call($("self"), into ? "Home" : "Thief", into ? "home" : "thief");
  tell($("self"), card.name);
  call($("other"), into ? "Thief" : "Whose home to rob", into ? "thief" : "home");
  tell($("other"), other?.name || (into ? "Similar strength" : "Choose a home"));
  $("other").value = other?.id || "";
  const doomed = $("outcome").value === "fail", {holes, price} = into ? card.lock : {holes: rules.most.tries};
  $("tries").max = holes;
  put($("perTry"), `Lock attempts${price > 1 ? `, ${price} picks each` : ""}`);
  $("deaths").min = doomed ? 1 : 0;
  lock($("send"), !house ? "Choose a home" : card.banned || other?.banned ? "Account is banned" : card.frozen || other?.frozen ? "Account is frozen" : house.siege ? "The dungeon is already being raided" : into && !card.ready ? "Tutorial not finished" : "");
  put($("hint"), house && !house.bot && house.online && !house.siege && (!into || card.ready) ? "The thief starts after they leave the game" : "");
  $("hint").hidden = !$("hint").textContent;
}
function rivals(text, sort) {                                      /* similar strength first: they are sought most often */
  const far = one => Math.abs(Math.log((one.rating + 500) / (card.rating + 500)));
  const list = world.accounts.filter(one => one.id !== card.id && (one.bot || !aim.into) && (!sort || one.bot === (sort === "bots")) && holds(one, text))
    .map(one => ({value: one.id, one, far: far(one)})).sort((a, b) => a.far - b.far);
  return {list: [...aim.into && !text ? [{value: "", text: "Similar strength", kind: "thief"}] : [], ...list.slice(0, MOST)], rest: more(list)};
}
$("stop").onclick = () => order("stop");
$("cancel").onclick = () => order("cancel");
$("peace").onchange = async () => {
  $("peace").disabled = true;                                      /* while the server replies, the old value won't come back */
  await order("peace", {on: !$("peace").checked});
  $("peace").disabled = false;
  $("peace").checked = !card.peace;
};
choices($("outcome"), FATES);
menu($("other"), rivals, id => { aim.other = id; showRaids(); }, {get sorts() { return !aim.into; }});
$("outcome").oninput = showRaids;
$("turn").onclick = () => { aim = {into: !aim.into, other: people.get(aim.other)?.bot ? aim.other : ""}; showRaids(); };
const brews = () => [...$("brews").querySelectorAll("input")];    /* 1st check box: "Bot decides"; without it and potions the thief goes sober */
const wishes = () => ({...Object.fromEntries(["deaths", "minutes", "tries"].map(name => [name, $(name).value === "" ? null : +$(name).value])),
  potions: brews()[0].checked ? null : brews().filter(tick => tick.checked).map(tick => tick.value)});
$("planBox").oninput = ({target}) => {
  const [own, ...list] = brews();
  if (target === own && own.checked) for (const tick of list) tick.checked = false;
  else if (list.includes(target) && target.checked) own.checked = false;
  const full = list.filter(tick => tick.checked).length >= rules.most.brews;
  for (const tick of list) tick.closest(".suit").classList.toggle("off", tick.disabled = full && !tick.checked);
  $("plan").classList.toggle("edited", Object.values(wishes()).some(value => value !== null));
};
$("raid").onsubmit = () => {
  const [account, thief] = aim.into ? [card.id, aim.other] : [aim.other, card.id], {outcome = "", gem = ""} = FATES.find(one => one.value === $("outcome").value);
  command("raid", {account, thief, outcome, gem, ...wishes()});
};
