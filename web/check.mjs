// Page checks. Runs the screen in a real browser and checks values, ranges, looks and export. Split into 4 independent groups run at once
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
  const ends = await Promise.all([1, 2, 3, 4].map((n) => new Promise((done) => spawn(process.execPath, [fileURLToPath(import.meta.url), OUT ?? "", n], { stdio: "inherit" }).on("close", done))));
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
check("choosing a person while loading shows that person and the 12 small pictures", await run(() => page.S.person === 2 && page.made.all.length === 12 && !!page.made.now && Math.abs(page.S.values.height_cm - 170.09) < 1e-6));
await open();
check("the notice goes away after loading", (await p.textContent("#message")) === "");

// items
const rows = await run(() => ({ all: Object.keys(page.items), shown: [...document.querySelectorAll(".row .number")].map((e) => e.id.slice(5)) }));
check("every library item appears exactly once", JSON.stringify([...rows.all].sort()) === JSON.stringify([...rows.shown].sort()), `${rows.all.length} items`);
const people = await run(async () => { const r = []; for (let i = 0; i < 12; i++) { try { await page.person(page.valuesOf(i), 70000).then((m) => page.view.remove(m)); r.push(""); } catch (e) { r.push(e.message); } } return r; });
check("all 12 people can be built", people.every((e) => !e), people.filter(Boolean).join());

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
check("the touched item's line and value show over the model", await p.isVisible("#line") && (await p.textContent("#line")).includes("Thigh"));
await p.click('button[aria-label="Reset Height to standard"]');
check("back to standard", Math.abs(await value("height_cm") - 156.09) < 1e-6);
await p.click('button[aria-label="Make all girths 1% thinner"]');
check("all 1% thinner", Math.abs(await value("waist_cm") / 49.91 - 0.99) < 1e-3);
const fast = await run(async () => { const n = 12; for (let i = 0; i < n; i++) { page.setItem("height_cm", 150 + i); await new Promise((r) => setTimeout(r, 5)); } while (page.busy) await new Promise((r) => setTimeout(r, 10)); const q = page.made.now.points; let y = 0; for (let i = 1; i < q.length; i += 3) y = Math.max(y, q[i]); return 100 * y; });
check("rapid changes end with the shape of the last value", Math.abs(fast - 161) < 0.1, fast.toFixed(2));

for (const name of rows.all) {
  const face = !(await p.isVisible(`#item-${name}`)); if (face) await p.click("#tabs button:nth-child(2)");
  const slider = p.locator(".row", { has: p.locator("#item-" + name) }).locator("input[type=range]"), from = await value(name), key = name === "body_fat_pct" || (await run((n) => page.S.values[n] < (page.items[n].min + page.items[n].max) / 2, name)) ? "ArrowRight" : "ArrowLeft";
  await slider.focus(); await p.keyboard.press(key);
  if (await value(name) === from) check("moves with arrow keys " + name, false);
  if (face) await p.click("#tabs button:nth-child(1)");
}
check("every slider moves with arrow keys", !bad);

// sizes over the model, compared with values measured separately on the original mesh
const TAPED = { neck_cm: [23.52, 25.9], bust_cm: [65.9, 80.8], waist_cm: [49.91, 74.8], hip_cm: [77.58, 96.4], thigh_cm: [45.17, 53.3], calf_cm: [29.38, 33.6] };
await run(() => page.choose(0)); await still();
for (const [name, [thin, fat]] of Object.entries(TAPED)) for (const [amount, want] of [[0, thin], [50, fat]]) {
  await p.fill("#item-body_fat_pct", String(amount)); await p.press("#item-body_fat_pct", "Enter"); await still(); await p.focus("#item-" + name); await still2();
  const got = Number((await p.textContent("#line")).match(/([\d.]+)cm/)?.[1]);
  check(`body fullness ${amount}: size over the model matches the built body ${name}`, Math.abs(got - want) < 0.2, `${got} (check ${want})`);
}
check("with fullness, a note says the values on the right are from before it", await p.isVisible(".before"));
await p.fill("#item-body_fat_pct", "0"); await p.press("#item-body_fat_pct", "Enter");
check("no note at fullness 0", !(await p.isVisible(".before")));
// extreme body: tall, thick waist, narrow hips and legs
const EDGE = { height_cm: 180, leg_length: 0.95, arm_length: 0.93, bust_cm: 68.5, waist_cm: 57.7, hip_cm: 69.8, thigh_cm: 40.6, calf_cm: 25.8, neck_cm: 27.1, shoulder_width: 1.12, body_fat_pct: 50 };
await run((v) => { page.change({ values: { ...page.S.values, ...v } }); }, EDGE); await still(); await p.focus("#item-body_fat_pct"); await p.focus("#item-waist_cm"); await still2();
const edge = Number((await p.textContent("#line")).match(/([\d.]+)cm/)?.[1]);
check("matches the built body even for an extreme body", Math.abs(edge - 82.32) < 0.2, `${edge} (check 82.32)`);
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

// underwear: affects only the body color image, so count gray pixels
const grey = () => run(() => { const c = document.getElementById("picture"), d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] < 175 && Math.abs(d[i] - d[i + 2]) < 25) n++; return n; });
await still2(); const on = await grey();
await p.click("#ways [data-choice=inner] button:nth-child(2)"); await still2(); const off = await grey();
await p.click("#ways [data-choice=inner] button:nth-child(1)"); await still2();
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
const plain = await wider(), arms = [];
for (let fat = 30; fat <= 50; fat += 2) { await run((v) => page.setItem("body_fat_pct", v), fat); await still(); arms.push((await wider()).walk.rightUpperArm.z); }
await run(() => page.setItem("body_fat_pct", 0)); await still();
check("standard body poses are not widened", Object.values(plain).every((w) => !Object.keys(w).length));
check("fuller bodies swing walking arms wider, without jumps", arms.every((v, i) => !i || (v < arms[i - 1] && v > arms[i - 1] - 3)), arms.map((v) => (-v).toFixed(1)).join(", "));

// expressions
await p.click("#tabs button:nth-child(3)"); await p.click('[data-face=smile]'); await p.click('[data-face=joy]'); await p.click('[data-face=a]');
check("one each from mouth, eyes and eyebrows", JSON.stringify(await run(() => page.S.faces)) === '{"mouth":["a",100],"eyes":["joy",100]}');
await p.click('[data-face=a]');
check("pressing again removes it", !("mouth" in await run(() => page.S.faces)));

await still2();
check("expressions move model points", await run(() => page.made.now.now.some((v, i) => Math.abs(v - page.made.now.points[i]) > 1e-3)));

// links
await run(() => page.choose(2)); await still(); await run(() => { page.setItem("thigh_cm", 99); page.setItem("chin_length_mm", 2); }); await still();
const edge = await run(() => [page.link(), page.S.values.thigh_cm]);
await open(address + "#" + edge[0]);
check("a value at the end of its range is restored from a link", await value("thigh_cm") === edge[1] && await value("chin_length_mm") === 2);
await run(() => page.change({ scale: 5, warning: "x" })); await run(() => { location.hash = "person=2"; }); await p.waitForFunction(() => page.S.person === 1);
check("changing the link while open clears zoom and warning", await run(() => page.S.scale === 1 && !page.S.warning));
await open(address + "#person=1&view=all&tab=expression"); await p.click("header [data-choice=view] button:nth-child(1)"); await still2();
check("starting from the 12-person view, expression pictures keep their aspect", await run(() => [...document.querySelectorAll(".faces canvas")].every((c) => Math.abs(c.width / c.height / (c.clientWidth / c.clientHeight) - 1) < 0.03)));
await run(() => { page.choose(10, { yaw: 45, pose: "walk", compare: "shadow", look: "gray" }); page.setItem("nose_length_mm", 2.5); page.change({ faces: { mouth: ["o", 70] } }); }); await still();
await p.click("#copy");
const link = await run(() => navigator.clipboard.readText()), before = await state();
await open(link);
check("the copied link opens the same state", await state() === before, link.split("#")[1]);
await open(address + "#person=99&waist_cm=9999&yaw=abc&pose=x&look=toString&constructor=1&face.a=-5");
check("a broken link still opens", (await p.textContent("#message")) === "");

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

// number of triangles (higher by separately reduced parts, data/keep.npz points and nail backsides; see README) and the 12-person view
await p.click("#close-save");
for (const [i, least, most] of [[2, 140000, 157000], [3, 500000, 530716], [1, 70000, 85000]]) { await p.click(`#ways [data-choice=triangles] button:nth-child(${i})`); await still(); const n = await run(() => page.made.now.shape.triangles.length / 3); check(`number of triangles ${n}`, n <= most && n > 0.9 * least); }
await p.click("header [data-choice=view] button:nth-child(2)"); await still2();
const drawn = () => run(() => [...document.querySelectorAll("#cards canvas")].filter((c) => { const d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] - d[i + 2] > 12) n++; return n > 500; }).length);
check("12 people are lined up", await drawn() === 12);
const card = await p.locator("#cards button:nth-child(2)").boundingBox();
await p.mouse.move(card.x + 60, card.y + 100); await p.mouse.down(); await p.mouse.move(card.x + 120, card.y + 100, { steps: 4 }); await p.mouse.up();
check("dragging in the 12-person view rotates without opening", await run(() => page.S.view === "all" && page.S.yaw !== 0));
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
      page.view.draw(c, [{ person: q, bones, cam }], { light });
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
const views = [{ view: "one", tab: "body" }, { tab: "face", range: "face" }, { tab: "expression" }, { saveOpen: true, range: "body", format: "vrm" }, { format: "glb" }, { saveOpen: false, compare: "side" }, { view: "all" }];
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
