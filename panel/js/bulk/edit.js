/* Change one field for all selected. */
import {$, isPressed, press, put} from "../lib/dom.js";
import {accounts, count, number} from "../lib/text.js";
import {call, tell} from "../lib/tips.js";
import {openBox} from "../lib/boxes.js";
import {choices, menu} from "../lib/menu.js";
import {people} from "../state.js";
import {post} from "../live.js";
import {alter, changedOnly} from "./alter.js";
import {bulkFields, counted} from "./fields.js";
import {runAll} from "./run.js";

let whom = [], spec = null;
const form = $("edit").elements, modes = [...$("editModes").children], modeNow = () => modes.find(isPressed).dataset.mode;
const fits = one => !spec.bots || one.bot;
function turn(id) {
  spec = bulkFields().find(one => one.id === id);
  $("editWhat").value = id;
  tell($("editWhat"), spec.text);
  call($("editWhat"), "What to change", spec.kind);
  const input = form.count, list = !!spec.list;
  $("editModes").hidden = $("editCount").hidden = list || false;
  $("editChoice").hidden = !list;
  $("editMost").hidden = true;
  input.disabled = list;
  if (list) {
    $("editChoice").value = spec.list[0].value;
    choices($("editChoice"), spec.list);
  } else {
    call($("editCount"), "How much", spec.kind);
    input.stops = spec.stops;
    input.value = "";
    setMode("set");
  }
  note();
}
function setMode(mode) {
  for (const item of modes) {
    press(item, item.dataset.mode === mode);
    item.hidden = spec.only && item.dataset.mode !== "set";        /* nothing to add to a dungeon number */
  }
  form.count.min = mode === "set" ? spec.least : 1;
  form.count.max = spec.most;
  $("editMost").hidden = !!spec.list || mode !== "set" || spec.most > 1000 || !!spec.only;
}
function note() {
  const own = whom.map(id => people.get(id)).filter(Boolean), able = own.filter(fits), skipped = own.length - able.length, online = able.filter(one => one.online && !one.bot).length;
  put($("editNote"), [spec.note, skipped && `Bots only, will skip: ${number(skipped)}`, (spec.many || spec.limit) && "Lower limits cap the value", online && `Disconnects ${count(online, "player", "players")}`].filter(Boolean).join(". "));
  $("editNote").hidden = !$("editNote").textContent;
  put($("editSend").lastElementChild, `Change, ${number(able.length)}`);
}
export function openEdit(ids) {
  whom = ids;
  put($("editTitle"), `Change: ${accounts(ids.length)}`);
  turn($("editWhat").value);
  openBox($("editBox"));
}
menu($("editWhat"), text => bulkFields().filter(one => one.text.toLowerCase().includes(text)).filter(one => !one.bots || whom.some(id => people.get(id)?.bot)).map(({id, text, kind}) => ({value: id, text, kind})), turn, {hint: "Field"});
$("editModes").onclick = event => { const item = event.target.closest("button"); if (item) setMode(item.dataset.mode); };
$("editMost").onclick = () => form.count.value = spec.most;
$("edit").onsubmit = () => {
  const {text, command, list, write} = spec, now = spec, ids = whom.filter(id => people.has(id) && fits(people.get(id))), value = list ? $("editChoice").value : form.count.valueAsNumber, mode = list ? "" : modeNow();
  const run = (ids, interrupt) => runAll(text, ids, command ? id => { const [name, body] = command(value); return post(name, {account: id, ...body}); }
    : id => alter(id, one => {
      const error = now.deny?.(one, value), set = error || (list ? write(one, value) : counted(now, one, mode, value));
      return error ? {error} : changedOnly(one, Object.fromEntries(Object.entries(set).filter(([, part]) => typeof part !== "object" || Object.keys(part).length)));
    }, interrupt), ids => run(ids, true));
  $("editBox").close();
  run(ids);
};
