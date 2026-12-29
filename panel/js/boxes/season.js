/* End a league season: for one table or for all where these accounts sit. */
import {accounts} from "../lib/text.js";
import {sure} from "../lib/boxes.js";
import {leagues, people, seats} from "../state.js";
import {command} from "../live.js";

export const endSeason = ({id, league}) => sure(`End season, ${leagues[league - 1]}?`, "Rewards are handed out now, players at this table get disconnected.", "End", () => command("season", {table: +id}));
export function endSeasons(ids) {
  const tables = new Map(ids.map(id => seats.get(id)?.table).filter(Boolean).map(table => [table.id, table]));
  if (tables.size === 1) return endSeason([...tables.values()][0]);
  const beside = [...tables.values()].reduce((sum, table) => sum + table.members.length, 0) - ids.length;
  sure(`End the season for ${accounts(ids.length)}?`, `Rewards are handed out now, players get disconnected.${beside ? ` The season also ends for their tablemates: ${accounts(beside)}.` : ""}`, "End", () => command("season", {accounts: ids}), ids.map(id => people.get(id).name));
}
