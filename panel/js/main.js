/* Start: builds the page and opens the link to the server. */
import {$} from "./lib/dom.js";
import {retell} from "./lib/tips.js";
import {owner, shut} from "./lib/menu.js";
import {chosen, keepWorld} from "./state.js";
import {connect} from "./live.js";
import {learn} from "./rules.js";
import {showServer} from "./top.js";
import {arrange, pick, sift} from "./list/list.js";
import {showEvents} from "./log.js";
import {showCodes} from "./boxes/codes.js";
import {showNews} from "./boxes/news.js";
import {showCard, shown} from "./card/card.js";
import {dropLost} from "./card/draft.js";
import {turnTo} from "./card/social.js";
import {showBulk} from "./bulk/bar.js";
import "./lib/dial.js";
import "./lib/drawers.js";
import "./lib/check.js";
import "./boxes/letters.js";
import "./views.js";

function show(state, id, account) {
  keepWorld(state);
  dropLost();
  if ($("newsBox").open) showNews();
  if ($("codeBox").open) showCodes();
  showServer();
  showEvents();
  arrange();
  showBulk();
  if (id && id === chosen) showCard(account);
  if (owner && !owner.getClientRects().length) shut();
  retell();
  if (!chosen && shown === null && state.accounts.length) {        /* first - the player who logged in last */
    const people = state.accounts.filter(one => !one.bot);
    pick((people.length ? people : state.accounts).reduce((last, one) => one.seen < last.seen ? one : last).id);
  }
}
document.addEventListener("submit", event => event.preventDefault());           /* a form goes nowhere, its work is done by onsubmit */
turnTo("raids");
sift({});
connect(learn, show);
