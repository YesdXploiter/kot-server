/* Selected accounts: everything is done to them at once. */
import {people} from "../state.js";

export const picked = new Set();
const watchers = [];
let anchor = "";                                                   /* which row the stretch starts from with Shift */
export const onPicked = run => watchers.push(run);
const tellAll = () => { for (const run of watchers) run(); };
export function mark(ids, on) {
  for (const id of ids) if (on) picked.add(id); else picked.delete(id);
  tellAll();
}
export function toggle(id) {
  anchor = id;
  mark([id], !picked.has(id));
}
export function only(ids) {
  picked.clear();
  mark(ids, true);
}
export function stretch(ids, id) {                                 /* everything between the last mark and this one */
  const [from, to] = [ids.indexOf(anchor), ids.indexOf(id)].sort((a, b) => a - b);
  if (from < 0) return toggle(id);
  mark(ids.slice(from, to + 1), true);
}
export const setAnchor = id => anchor = id;
export function prune() {                                          /* deleted ones can't stay selected */
  const gone = [...picked].filter(id => !people.has(id));
  if (gone.length) mark(gone, false);
}
export const spread = ids => {                                     /* what the common check box shows */
  const own = ids.filter(id => picked.has(id)).length;
  return !own ? "false" : own === ids.length ? "true" : "mixed";
};
