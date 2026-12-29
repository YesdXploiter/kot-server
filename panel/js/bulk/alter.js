/* Edit of one account out of many: takes it as it is now, computes the new value and saves with the same check as the card. */
import {ask, post} from "../live.js";
import {drafts, marksOf, settle, valueOf} from "../card/draft.js";

const TRIES = 3;
/* make(account) returns {field: value}, {error} or nothing if there is nothing to change */
export async function alter(id, make, interrupt) {
  for (let turn = 0; turn < TRIES; turn++) {
    const one = await ask("account?id=" + id);
    if (!one) return {error: "The account is gone"};
    if (one.lost) return one;
    const set = make(one), names = Object.keys(set);
    if (set.error) return set;
    if (!names.length) return {same: true};
    const answer = await post("change", {account: id, marks: marksOf(names, () => one), set, ...interrupt && {interrupt}});
    if (answer.busy) return {error: answer.busy, busy: true};
    if (answer.conflict) continue;                                 /* the game got there first: recompute from the new state */
    if (answer.text && drafts.has(id)) settle(id, await ask("account?id=" + id), names);
    return answer;
  }
  await post("release", {account: id});                            /* the conflict froze the account, there is nobody to resolve it */
  return {error: "The player is changing the same thing"};
}
export const changedOnly = (one, set) => Object.fromEntries(Object.entries(set).filter(([name, value]) => JSON.stringify(valueOf(one, name)) !== JSON.stringify(value)));
