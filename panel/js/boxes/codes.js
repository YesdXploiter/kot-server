/* Promo codes. */
import {$, make} from "../lib/dom.js";
import {figure} from "../lib/icons.js";
import {act} from "../lib/tips.js";
import {openBox} from "../lib/boxes.js";
import {roster} from "../lib/roster.js";
import {world} from "../state.js";
import {command} from "../live.js";
import {GOODS, goodsIn} from "./goods.js";

$("codes").onclick = () => { showCodes(); openBox($("codeBox")); };
export function showCodes() {
  roster($("codeList"), world.codes, ({code, wares, most, used}) => {
    const line = make("div", "item"), seen = figure("person", most ? `${used} / ${most}` : String(used));
    const inside = wares.map(ware => { const [[name, count]] = Object.entries(ware), item = figure(GOODS[name][0], count.value ?? count); item.title = GOODS[name][1]; return item; });
    seen.title = "How many players redeemed it";
    line.append(make("b", "cut", code), ...inside, seen, act("trash", "Remove code", () => command("code_delete", {code})));
    return line;
  }, {key: one => one.code});
}
$("codeForm").onsubmit = async () => {
  const {code, most} = $("codeForm").elements, answer = await command("code", {code: code.value.trim(), ...+most.value && {most: +most.value}, ...goodsIn($("codeGoods"))});
  if (!answer.error) $("codeForm").reset();
};
