// Page checks. Runs the screen in a real browser and checks values, ranges, looks and export. Split into 5 independent groups run at once
//   node check.mjs [folder for pictures and model]     (needs playwright and Chromium)
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
let playwright;
try { playwright = require("playwright"); } catch { playwright = createRequire(join(process.execPath, "../../lib/node_modules/"))("playwright"); }
const HOME = fileURLToPath(new URL(".", import.meta.url)), [OUT, PART] = process.argv.slice(2);
if (!PART) {
  const ends = await Promise.all([1, 2, 3, 4, 5].map((n) => new Promise((done) => spawn(process.execPath, [fileURLToPath(import.meta.url), OUT ?? "", n], { stdio: "inherit" }).on("close", done))));
  const failed = ends.flatMap((code, i) => code === 0 ? [] : [i + 1]);
  console.log(failed.length ? `Failed groups: ${failed.join(", ")}` : "all passed");
  process.exit(failed.length ? 1 : 0);
}
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const server = createServer(async (q, r) => {
  try {
    const name = decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/^\/$/, "/index.html"), bytes = await readFile(join(HOME, name));
    r.writeHead(200, { "content-type": TYPES[extname(name)] ?? "application/octet-stream" }).end(bytes);
  } catch { r.writeHead(404).end(); }
}).listen(0);
await new Promise((done) => server.on("listening", done));

const browser = await playwright.chromium.launch({ env: { ...process.env, LANG: "C.UTF-8", LC_ALL: "C.UTF-8" }, args: ["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true, permissions: ["clipboard-read", "clipboard-write"] }), p = await context.newPage(), errors = [], address = `http://localhost:${server.address().port}/`;
p.on("pageerror", (e) => errors.push(e.message));
p.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
let bad = 0;
const check = (what, good, more = "") => { console.log(good ? "PASS" : "FAIL", what, more); if (!good) bad++; };
const run = (f, a) => p.evaluate(f, a);
const open = async (at = address) => { await p.goto("about:blank"); await p.goto(at); await p.waitForFunction(() => globalThis.page); await run(() => page.ready); };
/** Waits for calculation and drawing to finish */
const still = async () => { await run(async () => { await page.remake(); while (page.busy) await new Promise((r) => setTimeout(r, 20)); await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); }); };

/** Waits for drawing only */
const still2 = () => run(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
const value = (name) => run((n) => page.S.values[n], name);
const state = () => run(() => { const { person, values, yaw, pose, compare, look, faces } = page.S; return JSON.stringify([person, Object.values(values).map((v) => v.toFixed(3)), yaw, pose, compare, look, faces]); });

if (PART === "1") {
// choose a person before loading ends
await p.goto(address); await p.waitForSelector("nav button"); await p.click("nav button:nth-child(3)"); await run(() => page.ready);
check("choosing a person while loading shows that person and the 10 small pictures", await run(() => page.S.person === 2 && page.made.all.length === 10 && !!page.made.now && Math.abs(page.S.values.height_cm - 166) < 1e-6));
await open();
check("the notice goes away after loading", (await p.textContent("#message")) === "");

// items
const rows = await run(() => ({ all: Object.keys(page.items), shown: [...document.querySelectorAll(".row .number")].map((e) => e.id.slice(5)) }));
if (await p.locator(".thick input[type=range]").count() === 1) rows.shown.push("body_fat_pct"); // a slider without a number
if (await p.locator(".drawings button").count() === 3) rows.shown.push("iris_detail"); // chosen by pictures, not by a slider
if (await p.locator("#eyes .choice[aria-label=Highlights] button").count() === 2) rows.shown.push("iris_highlight");
check("every library item appears exactly once", JSON.stringify([...rows.all].sort()) === JSON.stringify([...rows.shown].sort()), `${rows.all.length} items`);
const people = await run(async () => { const r = []; for (let i = 0; i < 10; i++) { try { await page.person(page.valuesOf(i), "light").then((m) => page.view.remove(m)); r.push(""); } catch (e) { r.push(e.message); } } return r; });
check("all 10 people can be built", people.every((e) => !e), people.filter(Boolean).join());

const top = () => run(() => { const q = page.made.now.points; let y = 0; for (let i = 1; i < q.length; i += 3) y = Math.max(y, q[i]); return 100 * y; });
await p.fill("#item-height_cm", "170"); await p.press("#item-height_cm", "Enter"); await still();
check("typing a height gives that height", Math.abs(await top() - 170) < 0.1, (await top()).toFixed(2));
await p.fill("#item-height_cm", "300"); await p.press("#item-height_cm", "Enter");
check("an out-of-range number keeps the previous value", await value("height_cm") === 170 && (await p.textContent("#why")).includes("300"));
await p.fill("#item-height_cm", ""); await p.press("#item-height_cm", "Enter");
check("an empty number keeps the previous value", await value("height_cm") === 170);
const box = await p.locator(".row", { has: p.locator("#item-thigh_cm") }).locator("input[type=range]").boundingBox();
await p.mouse.move(box.x + box.width / 2, box.y + 11); await p.mouse.down(); await p.mouse.move(box.x + box.width + 30, box.y + 11, { steps: 8 }); await p.mouse.up(); await still();
const thigh = await value("thigh_cm"), why = await p.textContent("#why");
check("the slider stops at the current range and says why", thigh > 47.4 && thigh < 47.6 && why.includes("Hips is"), `${thigh.toFixed(2)} ${why}`);
check("the touched item's size is the marked one next to the model", (await p.textContent("#sizes .now")) === `Thigh${thigh.toFixed(1)}`);
check("the arrow of an item is there from the start, but only works on changed ones", await p.locator(".row .back").count() > 20 && await p.locator("#body .row .back:enabled").count() === 2);
await p.click('button[aria-label="Reset Height to 156.1cm"]');
check("the arrow takes one item back", Math.abs(await value("height_cm") - 156.09) < 1e-6);
const step = (label) => p.click(`.thick .words button:has-text("${label}")`), girths = () => run(() => ["neck_cm", "bust_cm", "waist_cm", "hip_cm", "thigh_cm", "calf_cm"].map((n) => page.S.values[n] / page.items[n].std));
await run(() => page.resetAll()); await step("Thin");
check("the thin end makes all girths 10% thinner, as one change", (await girths()).every((v) => Math.abs(v - 0.9) < 1e-9) && await run(() => page.S.values.body_fat_pct === 0 && page.S.thin === -10) && (await p.textContent("#tabs span")) === "1");
await step("Full");
check("the full end gives the standard girths and all the fullness", (await girths()).every((v) => Math.abs(v - 1) < 1e-9) && await value("body_fat_pct") === 50);
await step("Standard");
check("the middle is the sample again", await p.isDisabled("#reset-tab"));
// one part stays apart, whatever the thickness
await run(() => page.setItem("hip_cm", 80)); const apart = 80 / 77.58, rest = async () => { await still(); await p.waitForTimeout(700); await still(); };
await step("Thick"); await rest(); const thickHip = Number(await p.inputValue("#item-hip_cm")), undo = await p.textContent(".row:has(#item-hip_cm) .back"), plain = 86.6;
check("a part that was changed stays apart when the body gets thicker, and its button says by how much on the finished body", Math.abs(await value("hip_cm") - 80) < 1e-6 && Math.abs(thickHip - plain - Number(undo.match(/[\d.]+/)[0])) < 0.15, `${thickHip} ${undo}`);
await step("Thin"); check("and in % when it gets thinner", Math.abs(await value("hip_cm") / (0.9 * 77.58) - apart) < 1e-3);
await p.click(".group button:has-text('Clear all differences')"); check("one button clears the differences and leaves the thickness", (await girths()).every((v) => Math.abs(v - 0.9) < 1e-9) && await run(() => page.S.thin) === -10);
await step("Thick"); await rest(); await p.fill("#item-hip_cm", "93"); await p.press("#item-hip_cm", "Enter"); await rest(); await p.waitForTimeout(700); await still();
check("a typed girth is that of the finished body", Math.abs(await run(async () => { const { girth } = await import("./tape.js"); return girth("hip_cm", page.made.now, page.made.standard.get("light").points); }) - 93) < 0.1 && (await p.inputValue("#item-hip_cm")) === "93.0", `item ${(await value("hip_cm")).toFixed(2)}`);
await p.click("#sizes button:nth-child(5)");
check("pressing a size next to the body chooses that item", await run(() => page.S.touched === "thigh_cm" && document.activeElement.getAttribute("aria-label") === "Thigh"));
check("the sizes next to the body are those on the right", await run(() => { const at = ["neck", "bust", "waist", "hip", "thigh", "calf"]; return [...document.querySelectorAll("#sizes button")].every((b, i) => b.lastChild.textContent === document.getElementById(`item-${at[i]}_cm`).value); }));
for (let i = 0; i < 3; i++) { await step("Full"); await step("Thin"); await step("Thick"); } await rest();
check("back and forth in thickness loses nothing", Math.abs(await run(() => page.S.values.neck_cm / page.items.neck_cm.std) - 1) < 1e-9);
// nobody gets stuck at the ends of the scale, whatever the ranges of the single items are
const ends = [];
for (let i = 0; i < 10; i++) for (const label of ["Thin", "Full"]) {
  await run((n) => { page.resetAll(); page.choose(n); }, i); await step(label);
  ends.push([i + 1, label, await run(() => page.S.values.body_fat_pct || page.S.thin), await p.textContent("#why")]);
}
check("all 10 people reach both ends of the thickness", ends.every(([, label, at, why]) => at === (label === "Thin" ? -10 : 50) && !why), ends.filter(([, label, at, why]) => at !== (label === "Thin" ? -10 : 50) || why).join(" / "));
await run(() => { page.choose(0); page.resetAll(); page.setItem("waist_cm", 45); }); await step("Thin");
check("a part near the end of its range stops the thickness and says so", await run(() => page.S.thin < 0 && page.S.thin > -10 && page.S.values.waist_cm >= page.items.waist_cm.min) && (await p.textContent("#why")).includes("differ"), `${await run(() => page.S.thin)}`);
await run(() => { page.resetAll(); page.choose(5); page.setItem("bust_cm", 0); page.setItem("shoulder_width", 0.95); }); // the bust of this sample cannot be reached with such narrow shoulders
const narrow = await value("bust_cm"), clear = () => p.click(".group button:has-text('Clear all differences')"); await clear(); await still(); const cleared = await value("bust_cm");
check("clearing differences goes as far as can be built, and says so", !(await p.textContent("#message")).trim() && cleared > narrow + 1 && (await p.textContent("#why")).includes("all the way"), `${narrow} ${cleared}`);
await clear(); await p.click(".undo:visible"); await still();
check("clearing again, which moves nothing, keeps the way back", await value("bust_cm") === narrow);
await run(() => page.choose(0));
await run(() => { location.hash = "person=12"; }); await p.waitForFunction(() => page.S.warning);
check("a link to a person who is no longer there says so", (await p.textContent("#why")).includes("no longer there") && await run(() => page.S.person) === 0);
await run(() => page.resetAll());
const half = () => run(() => { const c = document.getElementById("picture"), d = c.getContext("2d").getImageData(c.width / 2, 0, c.width / 2, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] !== d[0]) n++; return n; }), beside = await half();
await p.click("[data-choice=both] button:nth-child(2)"); await still2();
check("two views at first, one larger on request", beside > 5000 && !(await run(() => page.S.both)) && await half() !== beside);
await p.click("[data-choice=both] button:nth-child(1)"); await run(() => page.resetAll()); await still();
const fast = await run(async () => { const n = 12; for (let i = 0; i < n; i++) { page.setItem("height_cm", 150 + i); await new Promise((r) => setTimeout(r, 5)); } while (page.busy) await new Promise((r) => setTimeout(r, 10)); const q = page.made.now.points; let y = 0; for (let i = 1; i < q.length; i += 3) y = Math.max(y, q[i]); return 100 * y; });
check("rapid changes end with the shape of the last value", Math.abs(fast - 161) < 0.1, fast.toFixed(2));

for (const name of rows.all.filter((n) => !["body_fat_pct", "iris_detail", "iris_highlight"].includes(n))) {
  const tab = await run((n) => [...document.querySelectorAll(".rows")].findIndex((e) => e.querySelector("#item-" + n)) + 1, name);
  await p.click(`#tabs button:nth-child(${tab})`);
  if (name.startsWith("iris_right") || name.startsWith("iris_left")) { await p.click("#eyes .choice[aria-label=\"Colors of the two eyes\"] button:nth-child(2)"); await p.click(`.sides button:nth-child(${name.startsWith("iris_right") ? 1 : 2})`); }
  const slider = p.locator(".row", { has: p.locator("#item-" + name) }).locator("input[type=range]"), from = await value(name), key = name === "body_fat_pct" || (await run((n) => page.S.values[n] < (page.items[n].min + page.items[n].max) / 2, name)) ? "ArrowRight" : "ArrowLeft";
  await slider.focus(); await p.keyboard.press(key);
  if (await value(name) === from) check("moves with arrow keys " + name, false);
}
await p.click("#tabs button:nth-child(1)");
await run(() => page.resetAll()); await p.focus(".thick input[type=range]"); await p.keyboard.press("ArrowRight"); const more = await value("body_fat_pct"); await p.keyboard.press("ArrowLeft"); await p.keyboard.press("ArrowLeft");
check("every slider moves with arrow keys", !bad && more === 1 && await run(() => page.S.thin) === -1);

// sizes over the model, compared with values measured separately on the original mesh
const TAPED = { neck_cm: [23.52, 25.87], bust_cm: [65.9, 82.62], waist_cm: [49.91, 75.03], hip_cm: [77.58, 93.32], thigh_cm: [45.17, 50.09], calf_cm: [29.38, 33.39] };
await run(() => page.resetAll()); await still();
for (const [name, [thin, fat]] of Object.entries(TAPED)) for (const [amount, want] of [[0, thin], [50, fat]]) {
  await run((v) => page.setItem("body_fat_pct", v), amount); await still(); await still2();
  const got = Number(await p.inputValue("#item-" + name));
  check(`body fullness ${amount}: size on the right matches the built body ${name}`, Math.abs(got - want) < 0.2, `${got} (check ${want})`);
}
await run(() => page.setItem("body_fat_pct", 0));
// extreme body: tall, thick waist, narrow hips and legs
const EDGE = { height_cm: 180, leg_length: 0.95, arm_length: 0.93, bust_cm: 68.5, waist_cm: 57.7, hip_cm: 69.8, thigh_cm: 40.6, calf_cm: 25.8, neck_cm: 27.1, shoulder_width: 1.12, body_fat_pct: 50 };
await run((v) => { page.change({ values: { ...page.S.values, ...v } }); }, EDGE); await still(); await still2();
const edge = Number(await p.inputValue("#item-waist_cm"));
check("matches the built body even for an extreme body", Math.abs(edge - 82.70) < 0.2, `${edge} (check 82.70)`);
}

if (PART === "2") {
await open();
// angle and framing
const stage = await p.locator("#picture").boundingBox(), middle = [stage.x + stage.width / 2, stage.y + stage.height / 2];
await p.mouse.move(...middle); await p.mouse.down(); await p.mouse.move(middle[0] + 90, middle[1], { steps: 5 }); await p.mouse.up();
check("dragging rotates", Math.abs(await run(() => page.S.yaw) + 45) < 1);
await p.mouse.wheel(0, -600);
check("the wheel zooms in", await run(() => page.S.scale) > 2);
await p.click('#ways [data-choice=range] button:first-child');
check("pressing a framing resets the zoom", await run(() => page.S.scale) === 1);

// the camera goes from the eyes to the whole body and back, the same way in every tab
const camera = () => run(() => { const { range, scale, shift } = page.S; return { range, scale, shift, tab: page.S.tab, high: page.shown().high, at: page.shown().at, pressed: document.querySelectorAll("#ways [data-choice=range] [aria-pressed=true]").length }; });
const same = (a, b) => Math.abs(a.high / b.high - 1) < 0.01 && a.at.every((v, k) => Math.abs(v - b.at[k]) < 0.002), stops = [], ways = [];
for (const n of [1, 2, 3]) { await p.click(`#ways [data-choice=range] button:nth-child(${n})`); await still2(); stops.push(await camera()); }
check("framings: whole body, face, eyes", stops.map((s) => s.range).join() === "body,face,eyes" && stops[0].high > 3 * stops[1].high && stops[1].high > 1.5 * stops[2].high);
for (const n of [1, 2, 3, 4]) {
  await p.click(`#tabs button:nth-child(${n})`); await still2();
  const start = await camera(), out = [start], back = [];
  while (!(await p.isDisabled("#farther")) && out.length < 30) { await p.click("#farther"); await still2(); out.push(await camera()); }
  for (let i = 0; i < 30 && (!back.length || back.at(-1).high > 0.7 * stops[2].high); i++) { await p.click("#nearer"); await still2(); back.push(await camera()); }
  const down = out.every((c, i) => !i || c.high > 1.01 * out[i - 1].high && c.high < 1.3 * out[i - 1].high), up = back.every((c, i) => c.high < (i ? back[i - 1] : out.at(-1)).high);
  // the head stays on the screen all the way
  const seen = [...out, ...back].every((c) => Math.abs(stops[1].at[1] - c.at[1]) < 0.5 * c.high);
  check(`tab ${start.tab}: − goes back to the whole body and + comes to the eyes`, same(out.at(-1), stops[0]) && down && up && seen && Math.abs(back.at(-1).at[1] - stops[2].at[1]) < 0.002 && [...out, ...back].every((c) => c.tab === start.tab), `${out.length - 1} and ${back.length} steps`);
  await p.click(`#ways [data-choice=range] button:nth-child(3)`); await p.mouse.move(...middle);
  for (let i = 0; i < 3; i++) { await p.mouse.wheel(0, 200); await p.waitForTimeout(60); }
  const wheel = await camera(); ways.push(wheel);
  check(`tab ${start.tab}: the wheel goes back from the eyes`, wheel.high > 2 * stops[2].high && !wheel.pressed);
}
check("the wheel and the buttons lead to the same place in every tab", ways.every((c) => same(c, ways[0])));
await p.focus("#picture"); const key = await camera(); await p.keyboard.press("-"); const less = await camera(); await p.keyboard.press("+"); const more = await camera();
check("the keys + and − too", less.high > 1.1 * key.high && same(more, key));
await p.click("#tabs button:nth-child(3)"); await run(() => page.change({ compare: "side", yaw: 90 })); await still2(); const beside = (await camera()).high; await p.click("#farther"); await still2();
check("also side by side and from the side", (await camera()).high > 1.1 * beside);
await run(() => page.change({ compare: "none", yaw: -45 }));
await p.click("#ways [data-choice=range] button:nth-child(1)"); await p.click("#nearer"); await still2();
check("a little nearer than the whole body: a link and the 10 people still show the whole body", await run(() => page.S.range === "face" && !page.link().includes("range=")) && (await p.click("header [data-choice=view] button:nth-child(2)"), await run(() => page.S.range)) === "body");
await p.click("header [data-choice=view] button:nth-child(1)"); await p.click("#ways [data-choice=range] button:nth-child(1)"); await still2(); await p.mouse.move(...middle);
for (let i = 0; i < 4; i++) { await p.mouse.wheel(0, -900); await p.waitForTimeout(60); }
check("the wheel comes from the whole body as near as the eyes and nearer", (await camera()).high < 0.5 * stops[2].high);
await p.click("#ways [data-choice=range] button:nth-child(1)"); await p.click("#tabs button:nth-child(1)");

// underwear: affects only the body color image, so count gray pixels
const grey = () => run(() => { const c = document.getElementById("picture"), d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] < 175 && Math.abs(d[i] - d[i + 2]) < 25) n++; return n; });
const wearing = (n) => p.click(`#ways [data-choice=wear] button:nth-child(${n})`); // clothes, underwear, nothing
await wearing(2); await still2(); const on = await grey();
await wearing(3); await still2(); const off = await grey();
await wearing(2); await still2();
check("the bottom menu removes and restores the underwear color", on > 3000 && off < on / 20 && await grey() === on, `gray pixels ${on} → ${off}`);

// poses
const poses = await run(async () => { const r = {}; for (const { value } of document.getElementById("pose").options) { page.change({ pose: value }); await new Promise((d) => requestAnimationFrame(() => requestAnimationFrame(d))); r[value] = page.made.now.bones.flatMap(([m, t]) => [...m, ...t]).every(Number.isFinite); } page.change({ pose: "stand" }); return r; });
const twist = await run(async () => {
  const { moves, rolled } = await import("./pose.js"), q = page.made.now, s = q.shape, of = [...s.bone_twist_of]; let far = 0, most = 0;
  // against a shape with idle helper bones, only helper bones move. A share of 0.5 gives half the angle
  const idle = moves("sit", { ...s, bone_twist_of: s.bone_twist_of.map(() => -1) }, q.bone_place), bones = moves("sit", s, q.bone_place);
  bones.forEach(([r], i) => { const d = Math.max(...r.map((v, k) => Math.abs(v - idle[i][0][k]))); if (of[i] < 0) far = Math.max(far, d); else most = Math.max(most, d); });
  const x80 = [1, 0, 0, 0, Math.cos(1.4), -Math.sin(1.4), 0, Math.sin(1.4), Math.cos(1.4)], x40 = rolled(x80, 0.5);
  return { helpers: of.filter((i) => i >= 0).length, far, most, half: Math.atan2(x40[7], x40[4]), bones: of.length };
});
check("twist helper bones copy the arm twist", twist.helpers === 36 && twist.bones === 90 && twist.far === 0 && twist.most > 0.05 && Math.abs(twist.half - 0.7) < 1e-9, JSON.stringify(twist));
check("6 poses", Object.keys(poses).length === 6 && Object.values(poses).every(Boolean), Object.keys(poses).join(", "));
const floor = await run(async () => { const { lowest } = await import("./view.js"), r = []; for (const { value } of document.getElementById("pose").options) { page.change({ pose: value }); r.push(lowest(page.made.now, page.bonesOf(page.made.now, value))); } page.change({ pose: "stand" }); return r; });
check("in every pose the lowest point touches the floor", floor.every((y) => Math.abs(y) < 1e-3));

const wider = () => run(async () => { const { room } = await import("./pose.js"); return Object.fromEntries(["stand", "walk", "sit", "squat"].map((k) => [k, room(k, page.made.now)])); });
// an arm with room enough stays as it is (0)
const plain = await wider(), arms = [];
for (let fat = 30; fat <= 50; fat += 2) { await run((v) => page.setItem("body_fat_pct", v), fat); await still(); arms.push((await wider()).walk.rightUpperArm?.z ?? 0); }
await run(() => page.setItem("body_fat_pct", 0)); await still();
check("standard body poses are not widened", Object.values(plain).every((w) => !Object.keys(w).length));
check("fuller bodies swing walking arms wider, without jumps", arms.at(-1) < 0 && arms.every((v, i) => !i || ((v < arms[i - 1] || !v && !arms[i - 1]) && v > arms[i - 1] - 3)), arms.map((v) => (-v).toFixed(1)).join(", "));

// expressions
await p.click("#tabs button:nth-child(4)"); await p.click('[data-face=smile]'); await p.click('[data-face=joy]'); await p.click('[data-face=a]');
check("one each from mouth, eyes and eyebrows", JSON.stringify(await run(() => page.S.faces)) === '{"mouth":["a",100],"eyes":["joy",100]}');
await p.click('[data-face=a]');
check("pressing again removes it", !("mouth" in await run(() => page.S.faces)));

await still2();
check("expressions move model points", await run(() => page.made.now.now.some((v, i) => Math.abs(v - page.made.now.points[i]) > 1e-3)));

// eyes: one of them alone, smaller irises on top
const sides = () => run(() => { const { now, points } = page.made.now; let left = 0, right = 0; for (let i = 0; i < points.length; i += 3) if (Math.hypot(now[i] - points[i], now[i + 1] - points[i + 1], now[i + 2] - points[i + 2]) > 1e-4) points[i] > 0 ? left++ : right++; return [left, right]; });
for (const [i, name, good] of [[1, "right", ([l, r]) => !l && r > 100], [3, "left", ([l, r]) => l > 100 && !r], [2, "both", ([l, r]) => l > 100 && r > 100]]) { await p.click(`.which button:nth-child(${i})`); await still2(); const n = await sides(); check(`expression of the eyes: ${name}`, good(n), n.join(" / ")); }
await p.focus(".shrink input"); await p.keyboard.press("End"); await still2();
check("smaller irises go together with an expression of the eyes", JSON.stringify(await run(() => page.S.faces)) === '{"eyes":["joy",100],"iris":["shrink",100]}');
await p.keyboard.press("Home");
check("at 0 nothing is left of it", !("iris" in await run(() => page.S.faces)));

// the colors of the irises, as they are drawn
await run(() => { page.resetAll(); page.choose(0); }); await p.click("#tabs button:nth-child(3)"); await still();
check("the tab of the eyes comes near them", await run(() => page.S.range) === "eyes" && !(await p.isVisible("#eye-left")));
const irises = () => run(() => { const c = document.getElementById("picture"), g = c.getContext("2d"), sum = (x) => { const d = g.getImageData(x, 0, c.width / 2, c.height).data, s = [0, 0, 0]; for (let i = 0; i < d.length; i += 4) { const m = Math.max(d[i], d[i + 1], d[i + 2]); if (m > 90 && m - Math.min(d[i], d[i + 1], d[i + 2]) > 70 && !(d[i] === m && d[i + 1] < 0.7 * m)) s[d[i + 2] === m ? 2 : d[i + 1] === m ? 1 : 0]++; } return s; }; return [sum(0), sum(c.width / 2)]; });
await still2(); const green = await irises();
await p.click('.swatches button:nth-child(3)'); await still(); const blue = await irises();
check("a color goes to both eyes", blue.every((s, i) => s[2] > 2000 && green[i][2] < s[2] / 20), JSON.stringify([green, blue]));
await p.click("#eyes .choice[aria-label=\"Colors of the two eyes\"] button:nth-child(2)"); await p.click(".sides button:nth-child(1)"); await p.click('.swatches button:nth-child(1)'); await still(); const odd = await irises();
check("with one color each, only the chosen eye changes: right, on the left of the screen", odd[0][2] < blue[0][2] / 20 && Math.abs(odd[1][2] - blue[1][2]) < 100 && await p.isVisible("#eye-left") && await run(() => { const at = (id) => document.getElementById(id).getBoundingClientRect().left; return at("eye-right") < at("eye-left"); }), JSON.stringify(odd));
await p.click(".drawings button:nth-child(3)"); await still(); const drawing = await irises();
check("the drawing of the iris changes the picture", Math.abs(drawing[1][2] - odd[1][2]) > 200 && await value("iris_detail") === 2, JSON.stringify(drawing));
const white = () => run(() => { const c = document.getElementById("picture"), g = c.getContext("2d"), d = g.getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (Math.min(d[i], d[i + 1], d[i + 2]) > 253) n++; return n; }), lit = await white(), mesh = async () => { await p.click("#ways [data-choice=look] button:nth-child(3)"); await still2(); const n = await run(() => document.getElementById("picture").toDataURL()); await p.click("#ways [data-choice=look] button:nth-child(1)"); return n; }, lines = await mesh();
await p.click("#eyes .choice[aria-label=Highlights] button:nth-child(2)"); await still(); const unlit = await white();
check("without highlights the white spots go", lit - unlit > 300 && await value("iris_highlight") === 0 && await mesh() !== lines, `${lit} to ${unlit}`);
await run(() => page.change({ which: "left", faces: { eyes: ["half", 80], iris: ["shrink", 40] } }));
const eyes = await run(() => [page.link(), JSON.stringify([page.S.values, page.S.faces, page.S.which, page.S.range, page.S.tab])]);
await open(address + "#" + eyes[0]); await still();
check("a link keeps colors, drawing and which eye moves", await run(() => page.S.apart && JSON.stringify([page.S.values, page.S.faces, page.S.which, page.S.range, page.S.tab])) === eyes[1], eyes[0]);
await p.click("#eyes .choice[aria-label=\"Colors of the two eyes\"] button:nth-child(1)"); await still();
check("back to one color: both eyes get that of the chosen one", await run(() => ["hue_deg", "saturation_pct", "brightness_pct"].every((k) => page.S.values["iris_left_" + k] === page.S.values["iris_right_" + k])) && await value("iris_left_hue_deg") === 212);
for (let i = 0; i < 30; i++) await run((h) => { page.setItem("iris_left_hue_deg", h); return page.remake(); }, 10 * i);
check("many colors one after the other", (await irises()).every((s) => s[0] + s[1] + s[2] > 1000) && (await p.textContent("#message")) === "");
await p.click("#reset-person"); await still();
check("resetting a person takes back eyes, colors and expressions too", await run(() => Object.values(page.items).every((i) => page.S.values[i.name] === i.std) && page.S.which === "both" && !Object.keys(page.S.faces).length));
await open(address + "#person=1&iris_detail=0.6&iris_highlight=0.4"); await still();
check("a link with half a drawing of the iris opens with a whole one", await value("iris_detail") === 1 && await value("iris_highlight") === 0);
await p.click("#tabs button:nth-child(1)");

}

if (PART === "5") {
await open();
// what is changed belongs to one person, and only the reset buttons take it back
const tab = (n) => p.click(`#tabs button:nth-child(${n})`), pick = (n) => p.click(`#people button:nth-child(${n})`), marks = () => run(() => [...document.querySelectorAll("#people b i")].map((e) => e.textContent).join()), counts = () => run(() => [...document.querySelectorAll("#tabs span")].map((e) => e.textContent).join());
const mine = () => run(() => JSON.stringify([page.S.person, page.S.values, page.S.faces, page.S.which, page.S.apart])), picture = (n) => run((k) => document.querySelector(`#people button:nth-child(${k}) canvas`).toDataURL(), n);
const drawnAll = async () => { await still(); await run(() => page.drawPeople()); };
await run(() => page.resetAll()); await pick(5); await drawnAll(); const plainFuller = await mine(), plainPicture = await picture(5);
check("a sample as it comes counts as unchanged", await marks() === ",,,,,,,,," && await counts() === ",,," && await p.isDisabled("#reset-person") && await p.isDisabled("nav .reset-all"));
await run(() => { page.setItem("height_cm", 165); page.setItem("nose_forward_mm", 2); page.setItem("eye_size_pct", 6); page.change({ faces: { mouth: ["smile", 80] }, which: "left" }); page.change({ pose: "walk" }); }); const fuller = await mine();
check("changes are counted in their tabs and on the person", await counts() === "1,1,1,2" && await marks() === ",,,,5,,,,,");
await pick(3); check("another person comes as the sample, in the same pose", await run(() => JSON.stringify(page.S.values) === JSON.stringify(page.valuesOf(2)) && !Object.keys(page.S.faces).length && page.S.pose === "walk"));
await run(() => page.setItem("waist_cm", 52)); const legs = await mine();
await pick(5); check("coming back, everything is as it was left", await mine() === fuller);
await pick(5); check("choosing the same person again changes nothing", await mine() === fuller && await marks() === ",,1,,5,,,,,");
await drawnAll(); check("the small picture shows the changed person", await picture(5) !== plainPicture);
await p.click("header [data-choice=view] button:nth-child(2)"); await p.click("#cards button:nth-child(3)"); check("also from the 10-person view", await mine() === legs);
await pick(5);
for (const [n, left] of [[1, ",1,1,2"], [2, "1,,1,2"], [3, "1,1,,2"], [4, "1,1,1,"]]) {
  await tab(n); await p.click("#reset-tab"); const now = await counts(), off = await p.isDisabled("#reset-tab");
  await p.click(".undo:visible");
  check(`reset of tab ${n} alone, and undo`, now === left && off && await mine() === fuller && !(await p.isVisible(".undo:visible")), now);
}
await p.click("#reset-person"); check("reset of one person leaves the others", await mine() === plainFuller && await marks() === ",,1,,,,,,,");
await p.click(".undo:visible"); check("undo of it", await mine() === fuller && await marks() === ",,1,,5,,,,,");
await p.click("nav .reset-all"); check("reset of all 10", await mine() === plainFuller && await marks() === ",,,,,,,,,");
await p.click(".undo:visible"); await pick(3); check("undo of it", await mine() === legs && await marks() === ",,1,,5,,,,,");
await p.click("#reset-person"); await run(() => page.setItem("height_cm", 160)); check("no undo once something else is changed", !(await p.isVisible(".undo:visible")));
await run(() => { location.hash = "person=2&height_cm=150"; }); await p.waitForFunction(() => page.S.person === 1);
check("a link opened meanwhile leaves the others", await value("height_cm") === 150 && await marks() === ",1,1,,5,,,,,");
await run(() => page.resetAll()); await pick(5); await drawnAll(); check("the small picture goes back too", await picture(5) === plainPicture);
await run(() => { page.change({ pose: "stand" }); page.choose(0); });

await p.click("header [data-choice=view] button:nth-child(2)"); await run(() => page.setItem("height_cm", 160)); const taller = await mine();
await p.click("#all .reset-all"); const gone = await mine() !== taller; await p.click("#all .undo"); check("undo in the 10-person view too", gone && await mine() === taller);
await p.click("header [data-choice=view] button:nth-child(1)");
await p.focus("#reset-person"); await p.keyboard.press("Enter"); const onUndo = await run(() => document.activeElement.matches(".undo")); await p.keyboard.press("Enter");
check("reset and undo by keyboard, and the focus stays", onUndo && await mine() === taller && await run(() => document.activeElement.id === "reset-person"));
await run(() => { location.hash = "person=2"; }); await p.waitForFunction(() => page.S.person === 1); await run(() => page.setItem("height_cm", 151)); await p.goBack(); await p.waitForTimeout(200);
const kept = await run(() => page.valuesOf(0).height_cm !== 160 && JSON.stringify([page.S.others[0]?.values.height_cm, page.S.person === 0 ? page.S.values.height_cm : 0]).includes("160"));
await p.goForward(); await p.waitForTimeout(200); check("back and forward in the browser lose no changes", kept && await value("height_cm") === 151);
await p.focus("#reset-person"); await p.keyboard.press("Enter"); await p.evaluate(() => page.change({ view: "all" })); await p.focus("#all .undo"); await p.keyboard.press("Enter");
check("the focus is not lost when the reset button is out of sight", await run(() => document.activeElement !== document.body)); await run(() => page.change({ view: "one" }));
await run(() => { page.resetAll(); page.choose(0); page.change({ which: "left" }); }); check("which eyes to move counts as a change, so it can be reset", await marks() === "1,,,,,,,,," && await p.isEnabled("#reset-person"));
await run(() => { page.resetAll(); for (const [n, v] of [["thigh_cm", 41], ["bust_cm", 60.63], ["hip_cm", 69.8], ["thigh_cm", 41]]) page.setItem(n, v); }); const thigh = p.locator('.row .back[aria-label^="Bring Thigh"]');
const said = await thigh.count() === 1; if (said) await thigh.click(); check("an arrow that cannot go all the way back says so", said && await thigh.isDisabled());
await run(() => page.resetAll());

// links
await open(address + "#triangles=140000"); check("a link of 0.1.0 opens the same number of triangles", await run(() => page.S.triangles) === "standard" && await run(() => page.link().includes("triangles=standard")));
check("an unknown number of triangles is an error", await run(() => page.person(page.valuesOf(0), 70000).then(() => false, (e) => /light, standard or original/.test(e.message))));
await run(() => page.choose(2)); await still(); await run(() => { page.setItem("thigh_cm", 99); page.setItem("chin_length_mm", 2); }); await still();
const edge = await run(() => [page.link(), page.S.values.thigh_cm]);
await open(address + "#" + edge[0]);
check("a value at the end of its range is restored from a link", await value("thigh_cm") === edge[1] && await value("chin_length_mm") === 2);
await run(() => page.change({ scale: 5, warning: "x" })); await run(() => { location.hash = "person=2"; }); await p.waitForFunction(() => page.S.person === 1);
check("changing the link while open clears zoom and warning", await run(() => page.S.scale === 1 && !page.S.warning));
await open(address + "#person=1&view=all&tab=expression"); await p.click("header [data-choice=view] button:nth-child(1)"); await still2();
check("starting from the 10-person view, expression pictures keep their aspect", await run(() => [...document.querySelectorAll("[data-face] canvas")].every((c) => Math.abs(c.width / c.height / (c.clientWidth / c.clientHeight) - 1) < 0.03)));
await run(() => { page.choose(8, { yaw: 45, pose: "walk", compare: "shadow", look: "gray" }); page.setItem("nose_length_mm", 2.5); page.change({ faces: { mouth: ["o", 70] } }); }); await still();
await p.click("#copy");
const link = await run(() => navigator.clipboard.readText()), before = await state();
await open(link);
check("the copied link opens the same state", await state() === before, link.split("#")[1]);
await open(address + "#person=99&waist_cm=9999&yaw=abc&pose=x&look=toString&constructor=1&face.a=-5");
check("a broken link still opens", (await p.textContent("#message")) === "");
await open(address + "#person=2&height_cm=150"); await run(() => { location.hash = "person=3"; }); await p.waitForFunction(() => page.S.person === 2); await p.reload(); await p.waitForFunction(() => globalThis.page); await run(() => page.ready); await p.goBack(); await p.waitForFunction(() => page.S.person === 1);
check("after a reload, going back opens the link", await value("height_cm") === 150);

}

if (PART === "3") {
await open();
// export
await run(() => page.choose(2)); await still();
await p.click("#open-save");
check("VRM cannot be saved while name etc. are empty", await p.isDisabled("#do-save"));
await p.fill("#vrm-name", "確認 1/2"); await p.fill("#vrm-author", "作者");
const saved = async () => { const [d] = await Promise.all([p.waitForEvent("download"), p.click("#do-save")]), b = await readFile(await d.path()); return { name: d.suggestedFilename(), json: b.toString("latin1", 0, 4) === "glTF" && b.readUInt32LE(8) === b.length && JSON.parse(b.subarray(20, 20 + b.readUInt32LE(12)).toString()) }; };
const vrm = await saved(), meta = vrm.json.extensions?.VRMC_vrm?.meta;
check("saves VRM", vrm.name === "確認 1_2.vrm" && meta?.name === "確認 1/2" && meta.authors.join() === "作者,anime-body", vrm.name);
check("VRM terms of use are as written on screen", meta?.avatarPermission === "onlyAuthor" && meta.commercialUsage === "corporation" && meta.modification === "allowModification" && meta.creditNotation === "required" && ["allowRedistribution", "allowExcessivelyViolentUsage", "allowExcessivelySexualUsage", "allowPoliticalOrReligiousUsage", "allowAntisocialOrHateUsage"].every((k) => meta[k] === false));
check("after saving, asks to include the credit", (await p.textContent("#save-note")).includes("include the credit above"));
await p.click("#copy-credit");
const credit = await run(() => navigator.clipboard.readText()), terms = await p.getAttribute("#terms-link", "href"), written = (file) => credit.split("\n").every((l) => file.asset.copyright.includes(l)) && file.asset.copyright.includes(terms);
check("credit can be copied; VRM holds the same credit and terms URL", credit.split("\n").length === 2 && credit === (await p.innerText("#credit")) && (await p.textContent("#copy-credit")) === "Copied" && written(vrm.json) && meta.copyrightInformation === vrm.json.asset.copyright && meta.otherLicenseUrl === terms, credit);
await p.click("#save [data-choice=format] button:nth-child(2)");
const glb = await saved();
check("saves GLB", glb.name === "Long legs.glb" && !!glb.json.meshes?.length, glb.name);
check("GLB also holds the credit and terms URL, shown on screen too", written(glb.json) && await p.isVisible("#credit"));
check("the export panel fits the screen down to the save button", await run(() => document.querySelector("#do-save").getBoundingClientRect().bottom <= innerHeight));

check("exported number of triangles matches the screen", glb.json.meshes?.flatMap((m) => m.primitives).reduce((n, q) => n + glb.json.accessors[q.indices].count / 3, 0) === await run(() => page.made.now.shape.triangles.length / 3));
await p.click("#save [data-choice=format] button:nth-child(1)"); await p.fill("#vrm-name", "");
check("switching to VRM after saving GLB shows what is missing", (await p.textContent("#save-note")).includes("a model name"));

// number of triangles (higher by separately reduced parts, data/keep.npz points and nail backsides; see README) and the 10-person view
await p.click("#close-save");
for (const [i, least, most] of [[2, 140000, 157000], [3, 500000, 530716], [1, 70000, 86000]]) { await p.click(`#ways [data-choice=triangles] button:nth-child(${i})`); await still(); const n = await run(() => page.made.now.shape.triangles.length / 3); check(`number of triangles ${n}`, n <= most && n > 0.9 * least); }
await p.click("header [data-choice=view] button:nth-child(2)"); await still2();
const drawn = () => run(() => [...document.querySelectorAll("#cards canvas")].filter((c) => { const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] - d[i + 2] > 12) n++; return n > 500; }).length);
check("10 people are lined up", await drawn() === 10);
const card = await p.locator("#cards button:nth-child(2)").boundingBox();
await p.mouse.move(card.x + 60, card.y + 100); await p.mouse.down(); await p.mouse.move(card.x + 120, card.y + 100, { steps: 4 }); await p.mouse.up();
check("dragging in the 10-person view rotates without opening", await run(() => page.S.view === "all" && page.S.yaw !== 0));
await p.focus("#cards button:nth-child(4)"); await p.keyboard.press("Enter");
check("the keyboard can still open after dragging", await run(() => page.S.view === "one" && page.S.person === 3));
await p.click("header [data-choice=view] button:nth-child(2)");
await p.click("#cards button:nth-child(5)");
check("pressing opens that person", await run(() => page.S.view === "one" && page.S.person === 4));

for (const [w, h] of [[1440, 900], [1280, 720], [820, 1100], [390, 800]]) { await p.setViewportSize({ width: w, height: h }); await still2(); check(`no horizontal overflow at width ${w}`, await run(() => document.documentElement.scrollWidth <= innerWidth)); }
await p.setViewportSize({ width: 1280, height: 660 }); await run(() => scrollTo(0, 1e5)); await still2();
check("on a short screen, model and bottom menu stay visible when scrolled to the last item", await run(() => ["picture", "ways"].every((id) => { const b = document.getElementById(id).getBoundingClientRect(); return b.height > 60 && b.top >= 0 && b.bottom <= innerHeight; })));
await run(() => scrollTo(0, 0)); await p.setViewportSize({ width: 1440, height: 900 });

}

if (PART === "4") {
if (OUT) {
  await open();
  await mkdir(OUT, { recursive: true });
  await run(() => page.choose(0)); await still();
  const { files, shots } = await run(async () => {
    const { camera } = await import("./view.js"), q = page.made.now, s = q.shape, of = (a) => { const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength); let t = ""; for (let i = 0; i < b.length; i += 32768) t += String.fromCharCode(...b.subarray(i, i + 32768)); return btoa(t); };
    const files = Object.fromEntries([["points", q.points], ["normals", q.normals], ["shade", s.shade], ["tangents", q.tangents], ["uv", s.uv], ["triangles", s.triangles], ["part_start", s.part_start], ["part_picture", s.part_picture], ["normal_body", s.normal_body], ["normal_head", s.normal_head], ["normal_parts", s.normal_parts], ...Object.entries(page.look)].map(([k, a]) => [k, of(a)]));
    const bones = s.bone_name.map(() => [[1, 0, 0, 0, 1, 0, 0, 0, 1], [0, 0, 0]]), at = (bone, x, y, z) => { const i = 3 * s.bone_name.indexOf(bone); return [q.bone_place[i] + x, q.bone_place[i + 1] + y, q.bone_place[i + 2] + z]; }, shots = [];
    for (const [name, where, high] of [["head", at("head", 0, 0.07, 0), 0.27], ["neck", at("neck", 0, 0, 0), 0.2], ["shoulder", at("leftUpperArm", 0, 0, 0), 0.2], ["hand", at("leftHand", 0.08, 0, 0), 0.2], ["foot", at("leftFoot", 0, -0.03, 0.03), 0.2]]) for (const yaw of [0, 45]) for (const [side, light] of [["front light", [-0.3, 0.45, 0.85]], ["side-angle light", [-1, 0.35, 0.25]]]) {
      const c = Object.assign(document.createElement("canvas"), { width: 1024, height: 1024 }), cam = camera({ yaw, at: where, high });
      page.view.draw(c, [{ person: q, bones, cam }], { light, clothes: false });
      shots.push({ name: `${name} ${yaw}deg ${side}`, light, cam, png: c.toDataURL().split(",")[1] });
    }
    return { files, shots };
  });
  for (const [k, b] of Object.entries(files)) await writeFile(join(OUT, k), Buffer.from(b, "base64"));
  for (const [i, s] of shots.entries()) await writeFile(join(OUT, `shot${i}.png`), Buffer.from(s.png, "base64"));
  await writeFile(join(OUT, "shots.json"), JSON.stringify(shots.map(({ png, ...s }) => s)));
}
}

if (PART === "4") {
// two languages: gather all screen text and look for leftovers of the other one
await open();
const texts = () => run(() => {
  const all = [document.title], walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) if (!walk.currentNode.parentElement.closest("header [data-choice=language]")) all.push(walk.currentNode.data);
  for (const e of document.querySelectorAll("[aria-label], [title], [aria-valuetext]")) for (const k of ["aria-label", "title", "aria-valuetext"]) if (e.hasAttribute(k)) all.push(e.getAttribute(k));
  return all.map((t) => t.trim()).filter(Boolean);
});
const tight = () => run(() => [...document.querySelectorAll("button, label, h1, h2, h3, b, small, dt, .unit, .quiet, #note, #why")].filter((e) => e.clientWidth && e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent));
check("first open is in English", await run(() => document.documentElement.lang) === "en");
check("every item has names in both languages", await run(async () => { const { LABELS } = await import("./people.js"); return Object.keys(page.items).every((n) => LABELS[n]?.length === 2) && Object.keys(LABELS).length === Object.keys(page.items).length; }));
const views = [{ view: "one", tab: "body" }, { tab: "face", range: "face" }, { tab: "eyes", range: "eyes" }, { apart: true }, { tab: "expression", range: "face" }, { saveOpen: true, range: "body", format: "vrm" }, { format: "glb" }, { saveOpen: false, compare: "side" }, { view: "all" }];
await run(() => page.setItem("thigh_cm", 99)); await run(() => page.setItem("eye_tilt_deg", 2)); await run(() => page.change({ faces: { mouth: ["a", 60] } })); await still(); await p.fill("#item-height_cm", "x"); await p.press("#item-height_cm", "Enter");
const kept = await run(() => JSON.stringify([page.S.values, page.S.faces, page.S.name]));
for (const [button, lang, other] of [[2, "ja", /^[^ぁ-んァ-ヶ一-龠]*[a-z]{4,}/], [1, "en", /[ぁ-んァ-ヶ一-龠、。（）「」]/]]) {
  await p.click(`header [data-choice=language] button:nth-child(${button})`);
  const left = new Set(), cut = new Set();
  for (const more of views) { await run((v) => page.change(v), more); await still2(); for (const t of await texts()) if (other.test(t) && !/^(anime-body|https:)/.test(t)) left.add(t); for (const t of await tight()) cut.add(t); }
  check(`${lang}: no text left in the other language`, !left.size && await run(() => document.documentElement.lang) === lang, [...left].join(" / "));
  check(`${lang}: no text is cut off`, !cut.size, [...cut].join(" / "));
}
check("values stay when the language changes", await run(() => JSON.stringify([page.S.values, page.S.faces, page.S.name])) === kept);
await p.click("header [data-choice=language] button:nth-child(2)"); await open();
check("the chosen language persists after reopening", await run(() => document.documentElement.lang) === "ja" && (await p.textContent("#open-save")) === "書き出す");
for (const [w, h] of [[1280, 720], [820, 1100], [390, 800]]) { await p.setViewportSize({ width: w, height: h }); await still2(); check(`no horizontal overflow at width ${w} in Japanese`, await run(() => document.documentElement.scrollWidth <= innerWidth)); }
await p.route("**/lib/body_gen.bin", (r) => r.fulfill({ status: 404 })); await p.goto("about:blank"); await p.goto(address); await p.waitForFunction(() => /404/.test(document.getElementById("message").textContent));
check("with no data, the explanation appears in the chosen language", (await p.textContent("#message")).includes("を読めません"));
errors.length = 0; // the 404 caused on purpose
}

check(`Group ${PART}: no browser errors`, !errors.length, errors.join(" / "));
await browser.close();
server.close();
process.exit(bad ? 1 : 0);
