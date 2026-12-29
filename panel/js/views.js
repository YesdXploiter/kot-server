/* Narrow window: one thing on screen - list, card or events. A wide screen shows all at once. */
import {$, press} from "./lib/dom.js";
import {spreadNone} from "./lib/drawers.js";

export const single = matchMedia("(max-width: 859.9px)");         /* same number as in desk.css */

export function view(name) {
  if ($("desk").dataset.view === name) return;
  $("desk").dataset.view = name;
  show();
  if (!single.matches) return;
  spreadNone();
  if (name !== "list") history.pushState({view: name}, "");       /* "back" on a phone returns to the list instead of closing the panel */
}
function show() {
  for (const item of $("views").children) press(item, item.dataset.view === $("desk").dataset.view);
}
$("views").onclick = event => { const item = event.target.closest("button"); if (item) view(item.dataset.view); };
$("back").onclick = () => view("list");
addEventListener("popstate", () => { $("desk").dataset.view = "list"; show(); });
show();
