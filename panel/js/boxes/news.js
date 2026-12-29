/* News and its picture. */
import {$, make} from "../lib/dom.js";
import {figure} from "../lib/icons.js";
import {act} from "../lib/tips.js";
import {fail} from "../lib/notice.js";
import {openBox} from "../lib/boxes.js";
import {roster} from "../lib/roster.js";
import {world} from "../state.js";
import {command} from "../live.js";

$("news").onclick = () => { showNews(); openBox($("newsBox")); };
export function showNews() {
  roster($("newsList"), world.news.map(({ago, ...one}) => one), one => {
    const line = make("div", "item"), seen = figure("eye", one.read);
    if (one.picture) { const picture = make("img"); picture.src = "/news/" + one.picture; picture.alt = ""; line.append(picture); }
    seen.title = "How many players read it";
    line.append(make("span", "cut", one.title || one.text), seen, act("trash", "Remove news item", () => command("news_delete", {news: one.id})));
    return line;
  });
}
const PHOTO = {width: 640, height: 480, most: 7e5};                /* the game draws news in a window of 960 by 640 */
let photo = null;
function hold(next) {
  photo = next;
  $("photoSeen").hidden = $("photoOff").hidden = !photo;
  $("photoSeen").src = photo ? photo.url : "";
}
$("photo").onclick = () => $("photoFile").click();
$("photoOff").onclick = () => hold(null);
$("photoFile").onchange = async ({target}) => {
  const [file] = target.files;
  target.value = "";
  if (!file) return;
  try {
    const picture = await createImageBitmap(file), scale = Math.min(1, PHOTO.width / picture.width, PHOTO.height / picture.height), canvas = make("canvas");
    [canvas.width, canvas.height] = [picture.width * scale, picture.height * scale].map(Math.round);
    canvas.getContext("2d").drawImage(picture, 0, 0, canvas.width, canvas.height);
    const png = file.type === "image/png" && canvas.toDataURL("image/png");
    hold({url: png && png.length < PHOTO.most ? png : canvas.toDataURL("image/jpeg", .88), width: canvas.width, height: canvas.height});
  } catch { fail("Can't open this picture"); }
};
$("newsForm").oninput = $("newsForm").onreset = ({type}) => {      /* only the button needs the link */
  const {button, link} = $("newsForm").elements;
  link.disabled = type === "reset" || !button.value.trim();
};
$("newsForm").onsubmit = async () => {
  const {title, text, button, link} = $("newsForm").elements, picture = photo && {picture: photo.url.split(",")[1], width: photo.width, height: photo.height};
  const answer = await command("news", {title: title.value.trim(), text: text.value.trim(), button: button.value.trim(), link: link.value.trim(), ...picture});
  if (answer.error) return;
  $("newsForm").reset();
  hold(null);
};
