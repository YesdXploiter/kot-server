/* Account card and actions on it as a whole. */
import {$, make, press, put} from "../lib/dom.js";
import {countdown, exact, span} from "../lib/text.js";
import {hush, rise} from "../lib/motion.js";
import {call, caption, tell} from "../lib/tips.js";
import {say} from "../lib/notice.js";
import {sure} from "../lib/boxes.js";
import {shut} from "../lib/menu.js";
import {spreadNone} from "../lib/drawers.js";
import {card, keepCard, setChosen, stateOf} from "../state.js";
import {command, order} from "../live.js";
import {single, view} from "../views.js";
import {endSeasons} from "../boxes/season.js";
import {paint} from "../list/list.js";
import {drafts, redraw} from "./draft.js";
import {showEdits} from "./edits.js";
import {showTotem} from "./gems.js";
import {showGuild} from "./guild.js";
import {showLog} from "./history.js";
import {showHome} from "./home.js";
import {showProfile} from "./profile.js";
import {aimAnew, showRaids} from "./raids.js";
import {saving} from "./save.js";
import {showSocial} from "./social.js";

export let shown = null;                                           /* whose card is on the page */
const OWN = ["stoneBox", "busyBox", "clashBox"];                   /* dialogs that are useless without their account */
export function showCard(account) {
  keepCard(account);
  $("blank").hidden = !!card;
  $("sheet").hidden = !card;
  const fresh = shown !== card?.id;
  if (fresh && shown !== null) {                                   /* what was started with one account must not pass to another */
    shut();
    for (const id of OWN) $(id).close();
  }
  if (!card) {                                                     /* account deleted */
    setChosen("");
    shown &&= "";
    spreadNone();
    if (single.matches) view("list");
    return paint();
  }
  if (!fresh) return draw();
  shown = card.id;
  aimAnew();
  $("card").scrollTop = 0;
  hush(draw);
  [...$("sheet").children].forEach((part, n) => rise(part, n * 30));
}
function draw() {
  for (const part of $("sheet").querySelectorAll("[data-bot]")) part.hidden = !card.bot;
  for (const input of $("mindBox").querySelectorAll("input")) input.disabled = !card.bot;
  call($("kind"), card.bot ? `Bot. Logs in ${card.script.visits}× a day, next step in ${span(card.script.next)}` : "Player", card.bot ? "bot" : "person");
  put($("code"), card.code);
  caption($("code"), `Copy player ID. Number on the server: ${card.id}`);
  thawAt = performance.now() + card.frozen * 1000;
  $("thaw").hidden = !card.frozen;
  tick();
  caption($("about"), `${$("about").textContent} · created ${span(card.created)} ago`);
  $("mark").className = "dot " + stateOf(card);
  $("kick").hidden = !card.online;
  $("graduate").hidden = card.ready;
  call($("ban"), card.banned ? "Unban from the game" : "Ban from the game");
  press($("ban"), card.banned);
  showProfile();
  showTotem();
  showRaids();
  showHome();
  showEdits();
  showLog();
  showSocial();
  showGuild();
  if ($("clashBox").open && !card.frozen && !saving) {             /* the server owner did not decide in time */
    drafts.delete(card.id);
    $("clashBox").close();
    redraw();
    say("The account is already unfrozen, edits discarded", true);
  }
}
let thawAt = 0;
function tick() {                                                  /* the freeze countdown also runs between server replies */
  if (!card) return;
  const clock = countdown(Math.max(0, Math.round((thawAt - performance.now()) / 1000)));
  put($("about"), [card.banned ? "banned" : "", card.frozen ? `frozen ${clock}` : card.online ? "online" : `offline ${exact(card.seen)}`, card.raiding ? "raiding" : "", card.ready ? "" : "in tutorial"].filter(Boolean).join(" · "));
  tell($("clashLeft"), `${clock}, then the player's version`);
}
setInterval(tick, 1000);
$("remove").onclick = () => {
  const {id, name} = card;
  sure(`Delete “${name}”?`, "The account can't be restored.", "Delete forever", () => command("delete", {account: id}));
};
$("ban").onclick = () => {
  const {id, name, banned, bot} = card;
  if (banned) return order("ban", {on: false});
  sure(`Ban “${name}”?`, bot ? "The bot stops logging in and raiding until unbanned." : "The game won't let the player in until unbanned.", "Ban", () => command("ban", {account: id, on: true}));
};
$("kick").onclick = () => order("kick");
$("graduate").onclick = () => order("graduate");
$("season").onclick = () => endSeasons([card.id]);
$("code").onclick = async () => {
  const {code} = card, done = await navigator.clipboard.writeText(code).then(() => true, () => {        /* the browser may forbid the new way, but not the old one */
    const box = make("textarea", "", code);
    document.body.append(box);
    box.select();
    const done = document.execCommand("copy");
    box.remove();
    $("code").focus();
    return done;
  });
  say(done ? `${code} copied` : "The browser did not allow copying", !done);
};
