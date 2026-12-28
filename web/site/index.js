import { CARTS, shotOf } from "./carts.js";
import { Player } from "./player.js";

for (const cart of CARTS) {
  const item = document.createElement("li");
  const link = Object.assign(document.createElement("a"), { href: `play.html?cart=${cart.id}` });
  const shot = Object.assign(new Image(), { src: shotOf(cart), alt: "", loading: "lazy", width: 640, height: 360 });
  const title = Object.assign(document.createElement("h3"), { textContent: cart.title });
  const line = Object.assign(document.createElement("p"), { textContent: cart.line });
  link.append(shot, title, line);
  item.append(link);
  document.getElementById(cart.kind === "game" ? "games" : "demos").append(item);
}

// A cart at work at the top of the page, while it can be seen.
const canvas = document.getElementById("live");
const player = new Player(canvas, { interactive: false });
const still = matchMedia("(prefers-reduced-motion: reduce)");
let seen = true;
const settle = () => player.setPaused(!seen || still.matches);
player.options.onresize = () => requestAnimationFrame(settle);
new IntersectionObserver(([e]) => {
  seen = e.isIntersecting;
  if (player.running) settle();
}).observe(canvas);
still.addEventListener("change", settle);
player.start("carts/plasma.wasm").catch(() => canvas.closest(".live").remove());
