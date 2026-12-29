/* A letter: to one, to the selected or to all players. */
import {$, put} from "../lib/dom.js";
import {openBox} from "../lib/boxes.js";
import {card, world} from "../state.js";
import {command} from "../live.js";

let post = null, reader = "";                                      /* how to send and the last addressee: a draft for someone else won't resurface */
export function compose(title, whom, send) {
  if (reader !== whom) $("letter").reset();
  [reader, post] = [whom, send];
  put($("letterTitle"), title);
  openBox($("letterBox"));
}
$("letters").onclick = () => compose(`To all players: ${world.server.people}`, "*", body => command("letters", body));
$("letterTo").onclick = () => { const {id, name} = card; compose(`Letter: ${name}`, id, body => command("letter", {account: id, ...body})); };
$("letter").onsubmit = async () => {
  const {title, text, gold, orbs} = $("letter").elements, answer = await post({title: title.value.trim(), text: text.value.trim(), gold: +gold.value, orbs: +orbs.value});
  if (answer.error) return;
  $("letter").reset();
  $("letterBox").close();
};
