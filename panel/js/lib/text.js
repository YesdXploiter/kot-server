/* Numbers and durations in words. */

const figures = new Intl.NumberFormat("en-US"), SIZES = [[1e9, "B"], [1e6, "M"], [1e3, "K"]];
export const letters = new Intl.Collator("en", {numeric: true}), number = value => figures.format(value);
export function brief(value) {                                     /* 2.1M; up to ten thousand the number is short anyway */
  const all = Math.abs(value);
  if (all < 1e4) return number(value);
  const [size, letter] = SIZES.find(([size]) => all >= size), short = all / size;
  return (value < 0 ? "-" : "") + (short < 100 ? Math.floor(short * 10) / 10 : Math.floor(short)) + letter;
}
export function span(seconds) {
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  return seconds < 84600 ? `${Math.round(seconds / 3600)} h` : `${Math.round(seconds / 86400)} d`;
}
export const ago = seconds => seconds < 60 ? "just now" : span(seconds);
export const countdown = seconds => [Math.floor(seconds / 3600), Math.floor(seconds % 3600 / 60), seconds % 60].slice(seconds < 3600 ? 1 : 0)
  .map((part, n) => n ? String(part).padStart(2, "0") : part).join(":");
export const exact = seconds => seconds >= 3600 && seconds < 86400 ? `${Math.floor(seconds / 3600)} h ${Math.floor(seconds % 3600 / 60)} min` : span(seconds);
export const fine = value => String(Math.round(value * 10) / 10), percent = share => `${Math.round(share * 100)}%`;
export const count = (value, one, many) => `${number(value)} ${value === 1 ? one : many}`;
export const accounts = value => count(value, "account", "accounts");
export const capital = text => text[0].toUpperCase() + text.slice(1);
