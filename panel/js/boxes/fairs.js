/* Events: which one is on, time left and what to start. */
import {$, make, put} from "../lib/dom.js";
import {exact, span} from "../lib/text.js";
import {act, call, caption, label} from "../lib/tips.js";
import {openBox, sure} from "../lib/boxes.js";
import {roster} from "../lib/roster.js";
import {choices} from "../lib/menu.js";
import {dial} from "../lib/dial.js";
import {rules, world} from "../state.js";
import {command} from "../live.js";

const FAIRS = [["fair", "flag", "Big event", 72], ["rare", "star", "Rare event", 72], ["rush", "clock", "Weekend event", 48], ["feast", "gift", "Postcard festival", 240], ["cup", "cup", "Tournament", 66]]
  .map(([what, sign, title, hours]) => ({what, sign, title, hours, ...build(what, sign, title, hours)}));
const listOf = what => rules[what + "s"], titleNow = what => listOf(what).find(one => one.id === world[what].what)?.title;
function build(what, sign, title, hours) {
  const form = make("form", "fair"), name = make("b", "sign", title), now = make("span", "dim cut"), pick = make("button", "pick"), time = make("label", "field"), input = make("input"), start = make("button", "main"), wait = make("label", "switch"), calendar = make("input");
  Object.assign(pick, {type: "button", value: ""});
  pick.append(make("span"));
  Object.assign(input, {type: "number", min: 1, max: 720, value: hours, required: true});
  time.append(input, "h");
  Object.assign(calendar, {type: "checkbox"});
  calendar.setAttribute("role", "switch");
  wait.append(calendar);
  for (const [item, text, kind] of [[name, title, sign], [pick, "Which", sign], [time, "For how many hours", "clock"], [start, "Start", "play"], [wait, "Start on their own, as in the game", "calendar"]]) call(item, text, kind);
  name.title = "";
  dial(input);
  form.append(name, now, wait, pick, time, start);
  form.onsubmit = () => { command(what, {what: pick.value, hours: input.valueAsNumber}); };
  calendar.onchange = () => {
    if (calendar.checked) return command(what, {what: "calendar"});
    const running = titleNow(what), stop = () => command(what, {what: "stop"});
    if (!running) return stop();
    calendar.checked = true;                                       /* until confirmed, all stays as it was */
    sure(`End “${running}”?`, "Without the calendar nothing new will start on its own.", "End", stop);
  };
  return {form, now, pick, calendar};
}
$("fairList").append(...FAIRS.map(one => one.form));
$("fairs").onclick = () => openBox($("fairBox"));
$("fairAll").onclick = async () => { for (const {what} of FAIRS) if (!world[what].calendar) await command(what, {what: "calendar"}); };
export function learnFairs() {
  for (const {what, pick} of FAIRS) {
    pick.value ||= listOf(what)[0].id;
    choices(pick, listOf(what).map(one => ({value: one.id, text: one.title})));
  }
}
export function showFairs() {
  const running = [];
  for (const {what, sign, now, calendar} of FAIRS) {
    const {left, calendar: waits} = world[what], title = titleNow(what);
    put(now, title ? `${title}, ${span(left)} left` : "nothing on");
    caption(now, title ? `Time left: ${exact(left)}` : "");
    if (document.activeElement !== calendar || !calendar.matches(":active")) calendar.checked = waits;
    if (title) running.push({what, sign, title, left: span(left)});
  }
  $("fairAll").hidden = FAIRS.every(({what}) => world[what].calendar);
  roster($("running"), running, ({sign, title, left}) => {         /* same in brief, in the header */
    const item = act(sign, `${title}. Time left`, () => openBox($("fairBox")));
    item.append(make("span", "", left));
    label(item, `${title}, ${left} left`);
    return item;
  }, {key: one => one.what});
}
