/* Who to show in the list and in what order. */
import {letters} from "../lib/text.js";
import {holds, people, world} from "../state.js";

export const filter = {kind: "", text: "", league: 0, marks: new Set(), group: "", sort: "rating", down: true};
export const MARKS = {online: one => one.online, raids: one => !!one.siege, shield: one => one.shield > 0, reports: one => one.reports > 0, banned: one => one.banned};
const fits = one => (!filter.kind || one.bot === (filter.kind === "bots")) && (!filter.league || one.league === filter.league)
  && [...filter.marks].every(mark => MARKS[mark](one)) && (!filter.text || holds(one, filter.text));
const groups = () => filter.group === "guild" ? world.guilds.map(guild => ["guild" + guild.name, guild, guild.members.map(member => member.id)])
  : world.tables.filter(table => !filter.league || table.league === filter.league).sort((a, b) => b.league - a.league || a.id - b.id).map(table => ["table" + table.id, table, table.members]);
/* list rows: {key, one, place, other} - account, {key, group, ids} - table or guild heading */
export function sorted() {
  if (!filter.group) {
    const compare = filter.sort === "name" ? (a, b) => letters.compare(a.name, b.name) : (a, b) => a[filter.sort] - b[filter.sort], side = filter.down ? -1 : 1;
    return world.accounts.filter(fits).sort((a, b) => compare(a, b) * side || letters.compare(a.name, b.name)).map(one => ({key: one.id, one}));
  }
  const strict = filter.text || filter.kind || filter.marks.size || filter.group === "guild" && filter.league;
  return groups().flatMap(([key, group, ids]) => {
    const members = ids.map(id => people.get(id)).filter(Boolean), fit = members.map(fits);
    return fit.includes(true) ? [{key, group, ids: members.filter((_, n) => fit[n]).map(one => one.id)}, ...members.map((one, n) => ({key: one.id, one, place: n + 1, other: strict && !fit[n]}))] : [];
  });
}
