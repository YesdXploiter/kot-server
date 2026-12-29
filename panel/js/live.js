/* Link to the server: it sends everything that changed by itself. */
import {$, opened} from "./lib/dom.js";
import {fail, say} from "./lib/notice.js";
import {during} from "./lib/press.js";
import {card, chosen, rules, world} from "./state.js";
import {drafts} from "./card/draft.js";
import {picked} from "./list/picked.js";

const LOST = {error: "Server not responding", lost: true}, SILENCE = 8000;         /* the server speaks every second; only a broken link can be silent this long */
export async function ask(path) {                                  /* read; undefined - no such thing */
  try {
    const reply = await fetch(path);
    return reply.ok ? await reply.json() : undefined;
  } catch { return LOST; }
}
export async function post(name, body) {
  try {
    const reply = await fetch("/" + name, {method: "POST", headers: {"X-Control": "1", "Content-Type": "application/json"}, body: JSON.stringify(body)});
    const answer = await reply.json();
    return reply.ok || answer.error || reply.status === 409 ? answer : {error: `Error ${reply.status}`};
  } catch { return LOST; }
}
const flying = new Map();                                          /* command -> its reply: until it arrives, the same one can't be sent again */
export function command(name, body = {}) {
  const text = name + JSON.stringify(body);
  if (!flying.has(text)) flying.set(text, during(send(name, body)).finally(() => flying.delete(text)));
  return flying.get(text);
}
async function send(name, body) {
  const answer = await post(name, body);
  if (answer.error) fail(answer.error); else say(answer.text);
  await refresh(name === "reload");
  return answer;
}
export const order = (name, body) => command(name, {account: card.id, ...body});

/* refresh asks for everything to be sent right now and waits until it is shown */
let socket, asked = 0, heard = 0, uptime = 0, stale = true;       /* stale - the rules read are wrong or none */
export let online = false;
const waiting = new Map();                                         /* question number -> who waits for the reply */
export function connect(learn, show) {
  socket = new WebSocket(`ws://${location.host}/live`);
  socket.onopen = () => refresh(true);
  socket.onmessage = ({data}) => receive(JSON.parse(data), learn, show);
  socket.onclose = () => {
    turn(false);
    waiting.forEach(done => done());
    waiting.clear();
    setTimeout(connect, 1000, learn, show);
  };
}
setInterval(() => online && performance.now() - heard > SILENCE && socket.close(), 2000);
function turn(on) {
  if (online === on && $("lost").hidden === on) return;
  online = on;
  $("lost").hidden = on;
  document.body.classList.toggle("lost", !on);
}
/* the server restarted: the page itself may have changed. Work in progress is kept: then the page stays as it was */
const busy = () => drafts.size || picked.size || opened() || document.activeElement.matches("input, textarea") && document.activeElement.value;
export function refresh(reread) {
  stale ||= !!reread;
  if (socket.readyState !== WebSocket.OPEN) return Promise.resolve();
  socket.send(JSON.stringify({ask: ++asked, account: chosen, rules: stale}));
  return new Promise(done => waiting.set(asked, done));
}
function receive({ask, who, state, account, rules: book}, learn, show) {
  if (world && state.server.uptime < uptime && !busy()) return location.reload();
  [uptime, heard] = [state.server.uptime, performance.now()];
  turn(true);
  if (book) {
    learn(book);
    stale = false;
  }
  if (rules) show(state, who, account);
  waiting.get(ask)?.();
  waiting.delete(ask);
}
