/* How to name each thing of a set: its name and icon. */
import {card, rules} from "../state.js";
import {CASTLE, PARTS, POTIONS, TRAPS} from "../names.js";

const FROM = {doors: () => rules.skins, boosts: () => rules.spells.map(({id, title}) => ({id, title: `${title}, boost`})), blessings: () => rules.gods, missions: () => card.stuff.missions, contracts: () => card.stuff.contracts, quests: () => card.stuff.quests.map(({slot, title}) => ({id: slot, title})),
  uniques: () => rules.uniques.flatMap(({title, kinds}) => kinds.map(id => ({id, title: `Gem ${id}, ${title}`}))),
  coins: () => rules.feasts.find(one => one.id === card.stuff.feast)?.coins.map((title, id) => ({id, title})) || [], postcards: () => rules.feasts.find(one => one.id === card.stuff.feast)?.cards || []};
export const thingsOf = name => (FROM[name]?.() || rules[name]).map(({id, kind, title}) => ({key: String(id ?? kind), title, sign: TRAPS[kind] || CASTLE[id] || POTIONS[id] || PARTS[name][0]}));
