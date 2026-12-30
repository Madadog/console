// Plays RUBBLE together in real browsers that find each other over the public
// relays, one kind of relay at a time. Needs web/dist and the internet:
//   npm install --no-save playwright && npx playwright install chromium firefox
//   node web/together-check.mjs [host browser] [guest browser]
import http from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as playwright from "playwright";

const dist = fileURLToPath(new URL("dist", import.meta.url));
const types = { ".js": "text/javascript", ".html": "text/html", ".css": "text/css", ".wasm": "application/wasm", ".svg": "image/svg+xml" };
const server = http.createServer(async (request, response) => {
  const { pathname } = new URL(request.url, "http://here");
  const body = await readFile(join(dist, decodeURIComponent(pathname))).catch(() => null);
  response.writeHead(body ? 200 : 404, { "content-type": types[extname(pathname)] ?? "application/octet-stream" });
  response.end(body);
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const base = `http://localhost:${server.address().port}/play.html?cart=rubble`;

const names = [process.argv[2] ?? "chromium", process.argv[3] ?? "chromium"];
const launch = (name) =>
  playwright[name].launch({
    // No answers for .local names here, which hide this computer's address.
    args: name === "chromium" ? ["--disable-features=WebRtcHideLocalIpsWithMdns"] : [],
    firefoxUserPrefs: { "media.peerconnection.ice.obfuscate_host_addresses": false },
  });
const browsers = await Promise.all(names.map(launch));

async function open(browser, who, only, url) {
  const context = await browser.newContext();
  await context.addInitScript((o) => localStorage.setItem("amigo:relays", JSON.stringify(o)), { only });
  const page = await context.newPage();
  page.on("pageerror", (e) => console.log(`  ${who}: ${e.message}`));
  await page.goto(url);
  await page.click("#go");
  return page;
}

let failed = 0;
for (const only of ["nostr", "torrent"]) {
  const host = await open(browsers[0], "host", only, base);
  await host.waitForFunction(() => window.player.running && window.player.memory);
  await host.keyboard.press("Enter");
  await host.waitForFunction(() => window.player.door, null, { timeout: 60000 });
  await host.click("#invite");
  await host.waitForFunction(() => document.getElementById("link").value);
  const from = performance.now();
  const guest = await open(browsers[1], "guest", only, await host.inputValue("#link"));
  try {
    await guest.waitForFunction(() => window.player.together?.state === "playing", null, { timeout: 60000 });
    const secs = ((performance.now() - from) / 1000).toFixed(1);
    await guest.keyboard.press("Enter");
    await guest.waitForTimeout(6000);
    const end = await guest.evaluate(() => {
      const t = window.player.together;
      return { state: t.state, seats: t.now.seats, frame: t.now.n, behind: Math.round(t.lag), repairs: t.repairs ?? 0 };
    });
    const good = end.state === "playing" && end.seats === 3 && end.repairs === 0;
    console.log(`${good ? "ok  " : "FAIL"} ${only}, ${names.join(" and ")}: in after ${secs} s, ${JSON.stringify(end)}`);
    if (!good) failed++;
  } catch (e) {
    failed++;
    console.log(`FAIL ${only}, ${names.join(" and ")}: ${await guest.evaluate(() => window.player.together?.state)}, ${e.message.split("\n")[0]}`);
  }
  await host.context().close();
  await guest.context().close();
}
await Promise.all(browsers.map((b) => b.close()));
server.close();
process.exit(failed ? 1 : 0);
