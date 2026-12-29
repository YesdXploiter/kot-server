/* Drawers: rare things hide behind buttons and open over the card. */
import {$, opened} from "./dom.js";
import {hang, spend} from "./menu.js";
import {explain} from "./tips.js";

document.addEventListener("wheel", event => {                      /* scrolled to the end - the page under the drawer stays put */
  const top = event.target.closest?.("#menu, .drawer, dialog");
  if (!top || event.ctrlKey) return;
  for (let item = event.target; item !== top.parentNode; item = item.parentNode) if (item.scrollHeight > item.clientHeight && getComputedStyle(item).overflowY === "auto") return;
  event.preventDefault();
}, {passive: false});
const drawers = new Map([...document.querySelectorAll(".pick[aria-controls]")].map(item => [item, $(item.getAttribute("aria-controls"))]));
const isOpen = item => item.getAttribute("aria-expanded") === "true";
export function spread(item, open) {
  const box = drawers.get(item), back = !open && box.contains(document.activeElement);
  item.setAttribute("aria-expanded", open);
  explain(null);                                                   /* the button's name would land on its own drawer */
  if (open) box.showPopover({source: item}); else box.hidePopover();              /* source - so that Tab from the button leads inside */
  if (open) {
    hang(box, item, 600);
    box.querySelector(".suit [aria-pressed=true]")?.scrollIntoView({block: "nearest"});
  }
  if (back) item.focus();
}
export const spreadNone = () => { for (const item of drawers.keys()) if (isOpen(item)) spread(item, false); };
function follow() {                                         /* window or page moved - the drawer follows the button while it is visible */
  for (const item of drawers.keys()) if (isOpen(item)) {
    const {top, bottom, width} = item.getBoundingClientRect();
    if (width && bottom > 0 && top < innerHeight) hang(drawers.get(item), item, 600); else spread(item, false);
  }
}
for (const [item, box] of drawers) {
  item.onclick = () => spread(item, !isOpen(item));
  document.addEventListener("pointerdown", event => {
    if (!isOpen(item) || opened() || [box, item, $("menu"), $("said")].some(part => part.contains(event.target))) return;
    spread(item, false);
    spend();
  }, true);
}
document.addEventListener("scroll", event => event.target.contains($("levels")) && follow(), true);
addEventListener("resize", follow);
document.addEventListener("keydown", event => event.key === "Escape" && !opened() && spreadNone());
document.addEventListener("invalid", event => {                    /* the browser could not show an error in a closed drawer */
  for (const [item, box] of drawers) if (box.contains(event.target) && !isOpen(item)) spread(item, true);
}, true);
/* search over the rows of a big drawer: empty sections hide with their headings */
for (const seeker of document.querySelectorAll(".seeker input")) seeker.oninput = () => {
  const text = seeker.value.trim().toLowerCase();
  for (const set of seeker.closest(".drawer").querySelectorAll(".set")) {
    const whole = set.querySelector("h3").textContent.toLowerCase().includes(text), lines = [...set.querySelectorAll(".amount, .suit")];
    for (const line of lines) line.classList.toggle("sifted", !whole && !line.textContent.toLowerCase().includes(text));
    set.classList.toggle("sifted", !whole && lines.every(line => line.classList.contains("sifted")));
  }
};
