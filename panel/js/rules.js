/* Names and limits: they arrive once, then change only with the rules. */
import {$, changed, make} from "./lib/dom.js";
import {icon} from "./lib/icons.js";
import {choices} from "./lib/menu.js";
import {keepRules, leagues, rules} from "./state.js";
import {POTIONS} from "./names.js";
import {learnFairs} from "./boxes/fairs.js";
import {learnGoods} from "./boxes/goods.js";
import {CLOSETS, suitLine} from "./card/closets.js";
import {counters} from "./card/counters.js";
import {field} from "./card/draft.js";

const numbered = list => list.map((text, n) => ({value: String(n + 1), text}));
export function learn(book) {
  keepRules(book);
  const {most, thrones} = rules, limits = {...most, picks: most.things};
  choices($("league"), [{value: "0", text: "All leagues"}, ...numbered(leagues)]);
  learnFairs();
  learnGoods();
  choices($("guild").elements.arena, numbered(rules.arenas));
  $("guild").elements.level.max = most.guild;
  choices(field("throne"), numbered(thrones.map(one => `${one.title} ${one.level}`)));
  for (const name of ["level", "orbs", "picks", "totem"]) field(name).max = limits[name];
  field("home").stops = [...rules.homes].sort((a, b) => a - b);
  field("home").max = field("home").stops.at(-1);
  for (const name of ["gold", "orbs"]) $("letter").elements[name].max = limits[name];
  $("stone").worth.max = most.gem;
  learnDrawers();
  for (const [name, limit] of [["deaths", most.deaths], ["minutes", most.minutes], ["tries", most.tries]]) $(name).max = limit;
  if (changed("brews", rules.potions)) $("brews").replaceChildren(...[{id: "", title: "Bot decides"}, ...rules.potions].map(({id, title}) => {
    const line = make("div", "suit own"), label = make("label"), tick = make("input");
    Object.assign(tick, {type: "checkbox", value: id, checked: !id});
    label.append(icon(id ? POTIONS[id] || "other" : "dice"), make("span", "cut", title), tick);
    line.append(label);
    return line;
  }));
  for (const [name, {box}] of Object.entries(CLOSETS)) if (changed(name, rules[name])) $(box).replaceChildren(...rules[name].map(one => suitLine(name, one)));
}
function learnDrawers() {                                          /* drawers where the rows are the same for everyone */
  const {most} = rules, spells = lasting => rules.spells.filter(one => one.lasting === lasting).map(({id, title, most}) => ["spells", id, "wand", title, 0, most]);
  counters($("mindBox"), [["Percent", rules.mind.map(({id, title, most}) => ["mind", id, "skill", title, 0, most])]]);
  counters($("doorCounts"), [["Door", [["slots", "", "door", "Sticker slots", 1, most.slots]]], ["Stickers", rules.stickers.map(({id, title}) => ["stickers", id, "sticker", title, 0, most.things])],
    ["Upgraded doors", rules.skins.filter(one => one.door).map(({id, title}) => ["doors", id, "door", title, 0, 1])],
    ["Trap costumes", rules.trap_costumes.map(({id, title}) => ["trap_costumes", id, "shirt", title, 0, 2])]]);
  counters($("magicBox"), [["Permanent, level", spells(true)], ["Temporary, hours left", spells(false)],
    ["Boost, hours left", rules.spells.filter(one => one.lasting).map(({id, title}) => ["boosts", id, "wand", title, 0, most.boosts])]]);
  counters($("hallCounts"), [["Stock", [["vault", "", "vault", "Treasure Hall rating", 0, most.vault], ["emeralds", "", "emerald", "Emeralds", 0, most.emeralds], ...rules.spheres.map(one => ["spheres", one.id, "orb", one.title, 0, most.things])]],
    ...rules.uniques.map(({title, kinds}) => [`Unique gems, ${title}`, kinds.map(kind => ["uniques", String(kind), "gem", String(kind), 0, most.things])])]);
}
