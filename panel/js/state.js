/* What the server sent and which account is chosen. Everyone reads, only functions here change it. */

/* people: accounts by id, seats: id -> {table, place}, clans: id -> guild */
export let world = null, people = new Map(), seats = new Map(), clans = new Map();
export let rules = null, leagues = [];                                    /* what exists at all: names and limits */
export let chosen = localStorage.account || "", card = null;
export function keepWorld(state) {
  world = state;
  people = new Map(state.accounts.map(one => [one.id, one]));
  seats = new Map(state.tables.flatMap(table => table.members.map((id, n) => [id, {table, place: n + 1}])));
  clans = new Map(state.guilds.flatMap(guild => guild.members.map(member => [member.id, guild])));
}
export function keepRules(book) {
  rules = book;
  leagues = book.leagues.map(name => name.replace(/ League$/, ""));
}
export const keepCard = account => card = account;
export const setChosen = id => chosen = localStorage.account = id;
export const holds = (one, text) => [one.name, one.id, one.code].some(word => word.toLowerCase().includes(text));
export const stateOf = one => one.frozen ? "ice" : one.siege ? "war" : one.online ? "on" : "off";
