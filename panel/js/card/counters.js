/* Drawer with rows "icon, name, number or choice". */
import {changed, make} from "../lib/dom.js";
import {number} from "../lib/text.js";
import {icon} from "../lib/icons.js";
import {choices, owner, shut} from "../lib/menu.js";
import {dial} from "../lib/dial.js";
import {NAMES} from "../names.js";
import {groupTools} from "./tools.js";

export function counters(box, groups) {                            /* [title, [[field, key, icon, name, min, max]]] */
  if (!changed(box.id, groups)) return;
  if (box.contains(owner)) shut();
  box.replaceChildren(...groups.filter(([, list]) => list.length).map(([title, list]) => {
    const group = make("div", "set"), head = make("div", "cap"), inputs = [];
    const lines = list.map(([name, key, kind, title, min, max]) => {
      const line = make("label", "amount"), names = NAMES[name], input = make(names ? "button" : "input", names ? "pick" : "");
      Object.assign(input, names ? {type: "button", name} : {type: "number", name, min, max, required: true});
      input.setAttribute("form", "profile");
      if (key) input.dataset.key = key;
      line.dataset.icon = kind;
      line.append(icon(kind), make("span", "", title), input);
      if (names) {
        input.dataset.name = title;
        input.append(make("span"));
        choices(input, names.slice(0, max + 1).map((text, n) => ({value: String(n), text})).filter(Boolean));
      } else {
        line.title = `${title}: from ${number(min)} to ${number(max)}`;
        dial(input);
      }
      inputs.push(input);
      return line;
    });
    head.append(make("h3", "", title));
    const [[first]] = list;
    if (list.length > 1 && first !== "mind" && list.every(([name, key]) => name === first && key)) head.append(groupTools(inputs));
    group.append(head, ...lines);
    return group;
  }));
}
