/* A number on the page: a big one is short, the full one on hover, on keyboard focus and on touch. */
import {make, put} from "./dom.js";
import {roll} from "./motion.js";
import {brief, number} from "./text.js";

export function putSum(item, value, sign = "") {
  const was = item.sum, short = sign + brief(value), full = sign + number(value);
  if (was === value && item.textContent === short) return item;
  item.sum = value;
  put(item, short);
  if (short === full) delete item.dataset.full; else item.dataset.full = full;
  if (was !== undefined) roll(item, value > was ? 1 : -1);
  return item;
}
export function putText(item, text) {                              /* a word now stands in place of the number */
  put(item, text);
  delete item.dataset.full;
  item.sum = undefined;
}
export const sum = (value, sign) => putSum(make("span", "sum"), value, sign);
export function cell(value) {                                      /* a number in a table: joins the keyboard order itself if not shown in full */
  const item = make("td", "number");
  if (value === undefined || value === null) return item.append("–"), item;
  item.append(sum(value));
  if (item.firstChild.dataset.full) item.firstChild.tabIndex = 0;
  return item;
}
/* long numbers in server text are short too */
export const prose = text => text.split(/(\d{1,3}(?:\u00a0\d{3})+)/).filter(Boolean).map(part => /^\d+\u00a0/.test(part) ? sum(+part.replaceAll("\u00a0", "")) : part);
