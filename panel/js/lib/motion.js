/* Motion on events: a number changed, a thing appeared, a locked one was pressed. Only position and opacity. */

const calm = matchMedia("(prefers-reduced-motion: reduce)"), EASE = "cubic-bezier(.2, .8, .2, 1)";
let hushed = false;                                                /* card switched: its numbers are new, not changed */
export function hush(run) {
  hushed = true;
  try { return run(); } finally { hushed = false; }
}
export const play = (item, frames, duration = 160, more) => calm.matches || hushed || !item?.isConnected ? null : item.animate(frames, {duration, easing: EASE, ...more});
export const roll = (item, way) => play(item, [{transform: `translateY(${way * 6}px)`, opacity: .2}, {}]);           /* number grew - it came from below */
export const rise = (item, delay = 0) => play(item, [{transform: "translateY(6px)", opacity: 0}, {}], 180, {delay, fill: "backwards"});
export const pop = item => play(item, [{transform: "scale(.6)", opacity: 0}, {}], 200);
export const shake = item => play(item, [0, -4, 4, -3, 2, 0].map(x => ({transform: `translateX(${x}px)`})), 240, {easing: "ease-out"});
export const slide = (item, x, y) => (x || y) && play(item, [{transform: `translate(${x}px, ${y}px)`}, {}], 200);
