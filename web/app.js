// Screen and controls
import { open } from "./library.js";
import { read, address, query, keep } from "./local.js";
import { GIRTHS, GROUPS, LABELS, PEOPLE, FACES, PLACES, POSE_NAMES, kind } from "./people.js";
import { POSES, moves, placed, room } from "./pose.js";
import { girth } from "./tape.js";
import { CREDIT, TERMS } from "./terms.js";
import { View, camera, seen, lowest } from "./view.js";
import { language, put, readPage, reason, say, speak, Trouble } from "./words.js";

const $ = (id) => document.getElementById(id);
const make = (tag, props = {}, ...inside) => { const e = Object.assign(document.createElement(tag), props); e.append(...inside); return e; };
const ANGLES = [[0, ["Front", "正面"]], [45, ["Angled", "斜め"]], [90, ["Side", "横"]], [180, ["Back", "後ろ"]]];
const CHOICES = {
  language: [["Language", "言語"], [["en", "English"], ["ja", "日本語"]]],
  view: [["View", "画面の切り替え"], [["one", ["One person", "1人を見る"]], ["all", ["All 12", "12人を並べる"]]]],
  compare: [["Compare with standard", "標準と比べる"], [["none", ["Off", "しない"]], ["side", ["Side by side", "横に並べる"]], ["shadow", ["Overlay", "影を重ねる"]]]],
  angle: [["Angle", "向き"], ANGLES],
  range: [["Framing", "見る範囲"], [["body", ["Body", "全身"]], ["face", ["Face", "顔"]]]],
  look: [["Display", "見せ方"], [["skin", ["Skin", "肌"]], ["gray", ["Gray", "灰色"]], ["net", ["Mesh", "網"]]]],
  inner: [["Underwear", "インナー"], [[true, ["On", "あり"]], [false, ["Off", "なし"]]]],
  triangles: [["Triangles", "三角形の数"], [[70000, ["70k", "7万"]], [140000, ["140k", "14万"]], [0, ["~530k", "約53万"]]]],
  format: [["Format", "形式"], [["vrm", "VRM 1.0"], ["glb", "GLB"]]],
};
const FACE_OF = Object.fromEntries(FACES.flatMap(([group, , list]) => Object.keys(list).map((k) => [k, group])));

// ---- loading

function helper() {
  const worker = new Worker(new URL("worker.js", import.meta.url), { type: "module" }), waiting = new Map();
  let count = 0;
  worker.onmessage = ({ data: { id, result, error } }) => { const [done, failed] = waiting.get(id); waiting.delete(id); if (error) failed(new Trouble(error)); else done(result); };
  worker.onerror = (e) => { for (const [, failed] of waiting.values()) failed(e.message ? new Error(e.message) : new Trouble(["Could not start the calculation", "計算を始められません"])); waiting.clear(); };
  return (what, rest = {}, give = []) => new Promise((done, failed) => { waiting.set(++count, [done, failed]); worker.postMessage({ id: count, what, ...rest }, give); });
}

let library, ask, view, ITEMS, NAMES;
const standard = () => Object.fromEntries(NAMES.map((n) => [n, ITEMS[n].std]));
const valuesOf = (i) => ({ ...standard(), ...PEOPLE[i].values(ITEMS) });

// ---- current state

const S = {
  person: 0, values: {}, view: "one", tab: "body", yaw: 0, pitch: 0, range: "body", scale: 1, shift: [0, 0], compare: "none", look: "skin", inner: true, triangles: 70000, pose: "stand",
  touched: null, warning: "", faces: {}, saving: false, saveOpen: false, saveNote: "", format: "vrm", name: "", author: "",
};
const LINKED = { view: "one", tab: "body", yaw: 0, pitch: 0, range: "body", compare: "none", look: "skin", inner: true, triangles: 70000, pose: "stand" };

function link() {
  const q = new URLSearchParams({ person: S.person + 1 }), own = valuesOf(S.person);
  for (const n of NAMES) if (S.values[n] !== own[n]) q.set(n, S.values[n]); // rounding would push a value at the end of its range outside
  for (const [k, v] of Object.entries(LINKED)) if (S[k] !== v) q.set(k, typeof S[k] === "number" ? Math.round(S[k]) : S[k]);
  for (const [k, amount] of Object.values(S.faces)) q.set("face." + k, amount);
  return String(q);
}
function follow(text) {
  const q = new URLSearchParams(text), person = Number(q.get("person"));
  S.person = PEOPLE[person - 1] ? person - 1 : 0;
  S.values = valuesOf(S.person);
  S.faces = {};
  Object.assign(S, LINKED, { scale: 1, shift: [0, 0], touched: null, warning: "", saveNote: "" });
  for (const [k, text] of q) {
    const v = Number(text);
    if (NAMES.includes(k) && Number.isFinite(v)) S.values[k] = Math.min(ITEMS[k].max, Math.max(ITEMS[k].min, v));
    else if (k.startsWith("face.")) { const face = k.slice(5); if (Object.hasOwn(FACE_OF, face) && v >= 0 && v <= 100) S.faces[FACE_OF[face]] = [face, v]; }
    else if (k === "yaw" || k === "pitch") { if (Number.isFinite(v)) S[k] = v; }
    else if (k === "pose") { if (Object.hasOwn(POSES, text)) S.pose = text; }
    else if (k === "tab") { if (["body", "face", "expression"].includes(text)) S.tab = text; }
    else if (Object.hasOwn(LINKED, k)) { const found = CHOICES[k][1].find(([value]) => String(value) === text); if (found) S[k] = found[0]; }
  }
  const outside = beyond(S.values);
  if (outside) { S.values = valuesOf(S.person); S.warning = [`A value in the link was out of range (${LABELS[outside][0]}).`, `リンクの値が、作れる範囲の外でした（${LABELS[outside][1]}）。`]; }
}
/** An item that is out of range in the current combination */
function beyond(values) {
  const ranges = library.ranges(values);
  return NAMES.find((n) => values[n] < ranges[n].min - 1e-9 || values[n] > ranges[n].max + 1e-9);
}

let message = ["Loading…", "読み込んでいます…"];
/** Notice over the model */
function tell(words) { message = words; $("message").textContent = say(message); }
function change(more) { Object.assign(S, more); show(); }
function setItem(name, value) {
  const { min, max } = library.ranges(S.values)[name];
  change({ values: { ...S.values, [name]: Math.min(max, Math.max(min, value)) }, touched: name, warning: "" });
  remake();
}
function choose(i, more = {}) { change({ person: i, values: valuesOf(i), touched: null, warning: "", ...more }); remake(); }
function scaleGirths(factor) {
  const values = { ...S.values };
  for (const n of GIRTHS) values[n] *= factor;
  const outside = GIRTHS.find((n) => values[n] < ITEMS[n].min || values[n] > ITEMS[n].max) ?? beyond(values);
  if (outside) return change({ touched: outside, warning: ["Changing all six would push this item out of its current range.", "まとめて変えると、この項目が今の範囲を越えます。"] });
  change({ values, warning: "" });
  remake();
}

// ---- model

const made = { now: null, standard: new Map(), all: [] };
const shapes = new Map();
async function person(values, triangles) {
  const model = await ask("build", { values, triangles });
  if (model.look) { inside.look = model.look; await view.setLook(model.look); }
  if (model.shape) shapes.set(triangles, view.setShape(triangles, model.shape));
  await shapes.get(triangles);
  return view.add(model);
}
let wanted = 0, running = null;
/** Rebuild the model for the current values. If they change during the calculation, only the last ones are built again. Can be awaited until the last is done */
function remake() {
  wanted++;
  S.saveNote = "";
  return running ??= (async () => {
    let done;
    do {
      done = wanted;
      const { values, triangles } = S;
      try {
        if (!made.standard.has(triangles)) { if (made.now) tell(["Building…", "作っています…"]); made.standard.set(triangles, await person(standard(), triangles)); }
        const next = await person(values, triangles);
        if (made.now) view.remove(made.now);
        made.now = next;
        tell("");
        redraw();
      } catch (e) {
        const [en, ja] = reason(e);
        tell([`Could not build the model. ${en}`, `モデルを作れませんでした。${ja}`]);
      }
    } while (done !== wanted);
    running = null;
  })();
}

/** Bone movement. Lowers the model so the lowest point touches the floor */
function bonesOf(p, pose) {
  if (p.pose !== pose) {
    p.pose = pose;
    p.bones = moves(pose, p.shape, p.bone_place, room(pose, p));
    if (POSES[pose]) { const y = lowest(p, p.bones); for (const [, t] of p.bones) t[1] -= y; }
  }
  return p.bones;
}
function cameraOf(p, range, pose, wide, extra = {}) {
  const { yaw, pitch, scale = 1, shift = [0, 0] } = extra;
  if (range === "face") {
    const i = p.shape.bone_name.indexOf("head"), [r, t] = bonesOf(p, pose)[i], q = [p.bone_place[3 * i], p.bone_place[3 * i + 1] + 0.079, p.bone_place[3 * i + 2] + 0.012];
    return camera({ yaw, pitch, at: [shift[0], shift[1], 0].map((v, k) => (k === 1 ? v : 0) + r[3 * k] * q[0] + r[3 * k + 1] * q[1] + r[3 * k + 2] * q[2] + t[k]), side: shift[0], high: 0.355 * Math.max(1, 0.85 / wide) / scale, far: 1.6 });
  }
  const low = S.compare === "side" && S.view === "one" ? -0.12 : -0.06, high = pose === "arms_up" ? 2.35 : 1.89, across = pose === "arms_out" ? 1.75 : 1.15;
  return camera({ yaw, pitch, at: [0, (low + high) / 2 + shift[1], 0], side: shift[0], high: Math.max(high - low, across / wide) / scale, far: 5 });
}
/** Place of the touched item (m, after posing). Located on the standard body, using the same point */
function placeOf(name, p) {
  const place = PLACES[name], s = p.shape;
  if (!place) return null;
  if (place.bone) { const i = s.bone_name.indexOf(place.bone), [r, t] = p.bones[i], q = p.bone_place.subarray(3 * i, 3 * i + 3); return [0, 1, 2].map((k) => r[3 * k] * q[0] + r[3 * k + 1] * q[1] + r[3 * k + 2] * q[2] + t[k]); }
  const marks = s.marks ??= {}, base = made.standard.get(p.triangles).points;
  if (!marks[name]) {
    const parts = place.part ? [place.part] : ["head", "body"], points = new Set(parts.flatMap((part) => { const i = s.part_name.indexOf(part); return [...s.triangles.subarray(3 * s.part_start[i], 3 * s.part_start[i + 1])]; }));
    // smaller is better. The marker is a front point near the middle of the body (left leg at leg height)
    const y = (k) => base[3 * k + 1], x = (k) => Math.abs(base[3 * k]), z = (k) => base[3 * k + 2], leg = place.y < 0.8;
    const fit = place.top ? (k) => -y(k) : place.nose ? (k) => -z(k) : place.part ? null : place.chin ? (k) => (x(k) < 0.004 && z(k) > 0.06 && y(k) > 1.3 ? y(k) : 9) : (k) => Math.abs(y(k) - place.y) + 0.05 * (leg ? Math.abs(base[3 * k] - 0.07) : x(k)) - 0.05 * z(k);
    marks[name] = fit ? [[...points].reduce((a, b) => (fit(b) < fit(a) ? b : a))] : [...points];
  }
  const all = marks[name].map((k) => placed(k, p.now ?? p.points, s.bone_index, s.bone_weight, p.bones));
  return [0, 1, 2].map((a) => all.reduce((sum, q) => sum + q[a], 0) / all.length);
}

// ---- drawing

const sharp = () => Math.min(2, devicePixelRatio || 1);
function fitted(canvas) {
  const w = Math.round(canvas.clientWidth * sharp()), h = Math.round(canvas.clientHeight * sharp());
  if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
  return w && h ? w / h : 0;
}
const facesNow = () => Object.fromEntries(Object.values(S.faces).map(([k, amount]) => [k, amount / 100]));
let planned = false, tall = 1; // tall: length that fits the screen height when not zoomed in (m)
function redraw() {
  if (planned) return;
  planned = true;
  requestAnimationFrame(() => { planned = false; if (S.view === "one") drawOne(); else drawAll(); });
}
function drawOne() {
  const canvas = $("picture"), wide = fitted(canvas), p = made.now;
  $("line").hidden = true;
  if (!p || !wide) return;
  const base = made.standard.get(p.triangles), side = S.compare === "side", part = side ? wide / 2 : wide;
  const shot = (q) => { view.setFaces(q, facesNow()); return { person: q, bones: bonesOf(q, S.pose), cam: cameraOf(q, S.range, S.pose, part, S) }; };
  const mine = shot(p), shots = side ? [{ ...shot(base), left: 0, width: 0.5 }, { ...mine, left: 0.5, width: 0.5 }] : [mine];
  if (S.compare === "shadow") { const other = shot(base); mine.ghost = other; }
  view.draw(canvas, shots, S);
  tall = mine.cam.high * S.scale;
  const at = !S.saveOpen && S.tab !== "expression" && S.touched && placeOf(S.touched, p);
  if (!at) return;
  const w = canvas.clientWidth / (side ? 2 : 1), h = canvas.clientHeight, [x, y] = seen(mine.cam, at, w, h), half = Math.min(w / 2 - 60, (S.range === "face" ? 0.52 : 0.3) * h);
  if (y < 0 || y > h) return;
  Object.assign($("line").style, { left: `${(side ? w : 0) + Math.max(0, Math.min(w - 2 * half - 90, x - half))}px`, width: `${2 * half}px`, top: `${y}px` });
  $("line").firstChild.textContent = `${say(LABELS[S.touched]).replace(/ ?[（(].*/, "")} ${written(S.touched, (S.values.body_fat_pct && girth(S.touched, p, base.points)) || S.values[S.touched])}${say(kind(S.touched).unit)}`;
  $("line").hidden = false;
}
function drawAll() {
  made.all.forEach((p, i) => {
    const canvas = $("cards").children[i].firstChild, wide = fitted(canvas);
    if (p && wide) view.draw(canvas, [{ person: p, bones: bonesOf(p, "stand"), cam: cameraOf(p, S.range, "stand", wide, { yaw: S.yaw, pitch: S.pitch }) }], { look: S.look, inner: S.inner, back: [0.961, 0.965, 0.976] });
  });
}
/** Small pictures for lists. The 12 people on the left, and expressions */
function drawSmall(p, canvas, cam, back) {
  canvas.width = 2 * canvas.clientWidth || 60;
  canvas.height = 2 * canvas.clientHeight || 104;
  view.draw(canvas, [{ person: p, bones: bonesOf(p, "stand"), cam: cam(canvas.width / canvas.height) }], { back });
}
async function drawPeople() {
  for (let i = 0; i < PEOPLE.length; i++) {
    const p = await person(valuesOf(i), 70000);
    made.all[i] = p;
    drawSmall(p, $("people").children[i].firstChild, (wide) => cameraOf(p, "body", "stand", wide * 2, {}), [1, 1, 1]);
    redraw();
  }
}
let facesDrawn = false;
function drawFaces() {
  const p = made.all[0];
  if (facesDrawn || !p || !document.querySelector(".faces canvas").clientWidth) return;
  facesDrawn = true;
  for (const button of document.querySelectorAll(".faces button")) {
    view.setFaces(p, { [button.dataset.face]: 1 });
    const mouth = FACE_OF[button.dataset.face] === "mouth", i = p.shape.bone_name.indexOf("head");
    drawSmall(p, button.firstChild, () => camera({ at: [0, p.bone_place[3 * i + 1] + (mouth ? 0.018 : 0.072), 0.05], high: mouth ? 0.095 : 0.125, far: 1.6 }), [0.957, 0.965, 0.976]);
  }
  view.setFaces(p, {});
}

// ---- screen

const digits = (name, v) => (Math.abs(v) < 5e-7 ? 0 : v).toFixed(kind(name).digits).replace("-", "−");
const written = (name, v) => (kind(name).signed && Number(v.toFixed(kind(name).digits)) > 0 ? "+" : "") + digits(name, v);
const rows = {}, updates = [];

function choices() {
  for (const place of document.querySelectorAll("[data-choice]")) {
    const key = place.dataset.choice, [label, list] = CHOICES[key];
    place.className = "choice";
    place.setAttribute("role", "group");
    put(place, "aria-label", label);
    for (const [value, text] of list) {
      const button = put(make("button", { type: "button" }), "textContent", text);
      if (key === "language") button.lang = value;
      button.onclick = () => pick(key, value);
      updates.push(() => button.setAttribute("aria-pressed", key === "language" ? language() === value : key === "angle" ? turnedTo(S.yaw) === value && Math.abs(S.pitch) < 0.5 : S[key] === value));
      place.append(button);
    }
  }
}
const turnedTo = (yaw) => { const a = ((Math.round(yaw) % 360) + 360) % 360; return a; };
function pick(key, value) {
  if (key === "language") { speak(value); tell(message); show(); }
  else if (key === "angle") change({ yaw: value, pitch: 0 });
  else if (key === "range") change({ range: value, scale: 1, shift: [0, 0] });
  else if (key === "view") change({ view: value, saveOpen: false, scale: 1, shift: [0, 0] });
  else change({ [key]: value, saveNote: "" });
  if (key === "triangles") remake();
}

function row(name) {
  const { unit, step } = kind(name), item = ITEMS[name], label = LABELS[name], id = "item-" + name, part = (c) => make("i", { className: c });
  const number = make("input", { type: "text", inputMode: "decimal", className: "number", id, autocomplete: "off" }), back = put(make("button", { type: "button", className: "back" }), "title", ["Back to standard", "標準に戻す"]);
  const range = make("input", { type: "range", min: item.min, max: item.max, step: "any" }), moved = part("moved"), low = part("cut"), high = part("cut"), std = part("standard"), over = part("over");
  put(range, "aria-label", label);
  put(back, "aria-label", [`Reset ${label[0]} to standard`, `${label[1]}を標準に戻す`]);
  low.style.left = high.style.right = 0;
  over.append(moved, low, high, std);
  const all = make("div", { className: "row" }, make("div", {}, put(make("label", { htmlFor: id }), "textContent", label), back, number, put(make("span", { className: "unit" }), "textContent", unit)), make("div", { className: "slider" }, part("rail"), over, range));
  const touch = () => { if (S.touched !== name) change({ touched: name, warning: "" }); };
  number.onfocus = range.onfocus = range.onpointerdown = touch;
  range.oninput = () => { const v = Number(range.value); setItem(name, Math.abs(v - item.std) < 0.6 * step ? item.std : Math.round(v / step) * step); range.value = S.values[name]; };
  range.onkeydown = (e) => {
    const steps = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -10, PageUp: 10 }[e.key];
    if (!steps) return;
    e.preventDefault();
    setItem(name, (Math.round(S.values[name] / step) + steps) * step);
  };
  back.onclick = () => setItem(name, item.std);
  number.onchange = () => {
    const text = number.value.trim(), v = text === "" ? NaN : Number(text.replace("−", "-").replace("＋", "+")), r = library.ranges(S.values)[name];
    // also accept an end value rounded to the digits on screen
    const slack = 0.5 * 10 ** -kind(name).digits + 1e-9;
    if (v >= r.min - slack && v <= r.max + slack) setItem(name, v);
    else change({ touched: name, warning: [`"${text}" cannot be used, so the value stays as it was.`, `「${text}」は使えないので、前の値のままにしました。`] });
    number.value = written(name, S.values[name]);
  };
  number.onkeydown = (e) => { if (e.key === "Enter") number.blur(); };
  const at = (v) => 100 * (v - item.min) / (item.max - item.min), near = 0.5 * step;
  rows[name] = (r) => {
    const v = S.values[name], changed = Math.abs(v - item.std) > 1e-6;
    all.classList.toggle("changed", changed);
    all.classList.toggle("touched", S.touched === name);
    if (document.activeElement !== number || S.values[name] !== number.shown) number.value = written(name, v);
    number.shown = v;
    range.value = v;
    range.setAttribute("aria-valuetext", written(name, v) + say(unit));
    back.hidden = !changed;
    back.textContent = say(["Standard ", "標準 "]) + digits(name, item.std);
    moved.style.left = at(Math.min(v, item.std)) + "%";
    moved.style.width = Math.abs(at(v) - at(item.std)) + "%";
    std.style.left = at(item.std) + "%";
    low.style.width = (r.min - item.min > near ? Math.min(100, at(r.min)) : 0) + "%";
    high.style.width = (item.max - r.max > near ? Math.min(100, 100 - at(r.max)) : 0) + "%";
  };
  return all;
}

/** Name of a sample person, with its number */
const named = (i) => put(make("b"), "textContent", PEOPLE[i].name.map((name) => `${i + 1}　${name}`));

function build() {
  choices();
  $("people").append(...PEOPLE.map((p, i) => {
    const b = make("button", { type: "button", onclick: () => choose(i) }, make("canvas"), make("span", {}, named(i), put(make("small"), "textContent", p.what)));
    updates.push(() => b.setAttribute("aria-pressed", S.person === i));
    return b;
  }));
  $("cards").append(...PEOPLE.map((p, i) => make("button", { type: "button", onclick: (e) => { if (!dragged || !e.detail) choose(i, { view: "one" }); } }, make("canvas"), named(i), put(make("small"), "textContent", [`${p.what[0]}. Look at: ${p.check[0]}`, `${p.what[1]}。確かめる所: ${p.check[1]}`]))));
  for (const [tab, label] of [["body", ["Body", "体"]], ["face", ["Face", "顔"]], ["expression", ["Expression", "表情"]]]) {
    const count = make("span"), b = make("button", { type: "button", onclick: () => change({ tab, range: tab === "body" ? "body" : "face", scale: 1, shift: [0, 0], touched: null, warning: "" }) }, put(make("b"), "textContent", label), count);
    updates.push(() => {
      b.setAttribute("aria-pressed", S.tab === tab);
      count.textContent = (tab === "expression" ? Object.keys(S.faces).length : GROUPS[tab].flatMap((g) => g[1]).filter((n) => Math.abs(S.values[n] - ITEMS[n].std) > 1e-6).length) || "";
      $(tab).hidden = S.tab !== tab;
    });
    $("tabs").append(b);
  }
  for (const [tab, groups] of Object.entries(GROUPS)) for (const [title, names] of groups) {
    const head = make("div", { className: "group" }, put(make("h2"), "textContent", title));
    if (names === GIRTHS) {
      const one = (text, factor, label) => { const b = make("button", { type: "button", textContent: text, onclick: () => scaleGirths(factor) }); return put(b, "aria-label", label); };
      head.append(make("span", {}, put(make("span"), "textContent", ["All six", "6つまとめて"]), one("−1%", 0.99, ["Make all girths 1% thinner", "まわりの長さを全部1%細く"]), one("+1%", 1.01, ["Make all girths 1% thicker", "まわりの長さを全部1%太く"])));
    }
    $(tab).append(head);
    if (names === GIRTHS) {
      const note = put(make("p", { className: "before" }), "textContent", ["These set the body before fullness is added. Select an item to see its final size on the model.", "太らせる前の体を決める値です。できた体の寸法は、項目を選ぶとモデルの上に出ます。"]);
      updates.push(() => { note.hidden = !S.values.body_fat_pct; });
      $(tab).append(note);
    }
    $(tab).append(...names.map(row));
  }
  for (const [group, title, list] of FACES) {
    const range = make("input", { type: "range", min: 0, max: 100, step: 1 }), name = make("b"), out = make("output"), amount = make("label", { className: "amount" }, name, make("span", { className: "slider" }, make("i", { className: "rail" }), range), out);
    const grid = make("div", { className: "faces" }, ...Object.entries(list).map(([key, label]) => {
      const b = make("button", { type: "button", onclick: () => { const faces = { ...S.faces }; if (faces[group]?.[0] === key) delete faces[group]; else faces[group] = [key, 100]; change({ faces, range: "face" }); } }, make("canvas"), put(make("span"), "textContent", label));
      b.dataset.face = key;
      updates.push(() => b.setAttribute("aria-pressed", S.faces[group]?.[0] === key));
      return b;
    }));
    range.oninput = () => change({ faces: { ...S.faces, [group]: [S.faces[group][0], Number(range.value)] } });
    updates.push(() => { const now = S.faces[group]; amount.hidden = !now; if (now) { name.textContent = say(list[now[0]]); range.value = now[1]; out.textContent = now[1] + "%"; } });
    $("expression").append(make("div", { className: "group" }, put(make("h2"), "textContent", title)), grid, amount);
  }
  $("expression").append(put(make("p"), "textContent", ["Mix one each from mouth, eyes and eyebrows. Press the same one again to remove it.", "口・目・眉から1つずつ選んで混ぜます。同じものをもう一度押すと外れます。"]));
  $("pose").append(...Object.keys(POSES).map((name) => put(make("option", { value: name }), "textContent", POSE_NAMES[name])));
  $("pose").onchange = () => change({ pose: $("pose").value });
  $("reset").onclick = () => choose(0, { faces: {} });
  $("copy").onclick = copy;
  $("open-save").onclick = () => change({ saveOpen: !S.saveOpen, view: "one", saveNote: "" });
  $("close-save").onclick = () => change({ saveOpen: false });
  for (const key of ["name", "author"]) $("vrm-" + key).oninput = (e) => change({ [key]: e.target.value, saveNote: "" });
  put($("terms-link"), "href", TERMS);
  put($("credit"), "textContent", CREDIT.map((lines) => lines.join("\n")));
  $("copy-credit").onclick = copyCredit;
  $("do-save").onclick = save;
  hands($("picture"), true);
  hands($("cards"), false);
  new ResizeObserver(redraw).observe($("stage"));
  new ResizeObserver(redraw).observe($("cards"));
  addEventListener("hashchange", () => { follow(query()); show(); remake(); });
}

/** Bring everything shown in line with the current state */
function show() {
  updates.forEach((f) => f());
  const all = S.view === "all", ranges = library.ranges(S.values), changed = NAMES.filter((n) => Math.abs(S.values[n] - ITEMS[n].std) > 1e-6).length;
  $("one").hidden = all;
  $("all").hidden = !all;
  $("items").hidden = S.saveOpen;
  $("save").hidden = !S.saveOpen;
  $("open-save").setAttribute("aria-expanded", S.saveOpen);
  for (const n of NAMES) rows[n]?.(ranges[n]);
  $("title").textContent = `${S.person + 1}　${say(PEOPLE[S.person].name)}`;
  $("changed").textContent = say(changed ? [`${changed} ${changed === 1 ? "item differs" : "items differ"} from standard`, `標準から ${changed} 項目を変えています`] : ["Same as standard", "標準体型のままです"]);
  $("caption-left").textContent = S.compare === "side" ? say(["Standard", "標準体型"]) : "";
  $("caption-right").textContent = S.compare === "side" ? say(["This person", "この人"]) : "";
  $("pose").value = S.pose;
  notes(ranges);
  const vrm = S.format === "vrm", missing = vrm ? [[["a model name", "モデルの名前"], S.name], [["an author", "作者"], S.author]].filter(([, v]) => !v.trim()).map(([k]) => k) : [];
  $("vrm").hidden = !vrm;
  $("format-note").textContent = say(vrm ? ["For avatar apps and games.", "アバター用のアプリやゲームで使う形式です。"] : ["Opens in most 3D software.", "多くの3Dソフトで開ける形式です。"]);
  $("save-note").textContent = say(missing.length ? [`Enter ${missing.map(([en]) => en).join(" and ")} to save.`, `あと ${missing.map(([, ja]) => ja).join("・")} を入れると書き出せます。`] : S.saveNote || ["Includes bones, expressions, terms and credit.", "骨と表情、利用条件と表記も入ります。"]);
  $("save-note").classList.toggle("warn", !!missing.length);
  $("do-save").textContent = say(S.saving ? ["Building…", "作っています…"] : vrm ? ["Save VRM", "VRM を保存"] : ["Save GLB", "GLB を保存"]);
  $("do-save").disabled = S.saving || !!missing.length;
  drawFaces();
  redraw();
}
function notes(ranges) {
  const n = S.touched, by = n && S.tab !== "expression" ? library.narrowedBy(S.values, n) : null, cuts = [];
  if (by) {
    const near = 0.5 * kind(n).step;
    const cut = (en, ja, end, other) => {
      const at = other && `${written(other, S.values[other])}`, unit = other && kind(other).unit, one = (k) => say([unit].flat()[k] ?? unit);
      cuts.push([`${en} ${digits(n, end)}${other ? ` (${LABELS[other][0]} is ${at}${one(0)})` : ""}`, `${ja} ${digits(n, end)} まで${other ? `（${LABELS[other][1]}が ${at}${one(1)} のため）` : ""}`]);
    };
    if (ranges[n].min - ITEMS[n].min > near) cut("at least", "下は", ranges[n].min, by.min);
    if (ITEMS[n].max - ranges[n].max > near) cut("at most", "上は", ranges[n].max, by.max);
  }
  $("note").textContent = say(S.tab === "expression" ? ["“Reset all” returns the body, face and expression to standard.", "「全部を標準に戻す」で、体・顔・表情が標準に戻ります。"] : n ? [0, 1].map((k) => `${LABELS[n][k]}${[": full range ", " 全体の範囲 "][k]}${digits(n, ITEMS[n].min)}${["–", "〜"][k]}${written(n, ITEMS[n].max)}${[kind(n).unit].flat()[k] ?? kind(n).unit}`) : ["The vertical line marks standard. Striped parts are out of reach now.", "縦の線が標準の値、斜線は今は動かせない所です。"]);
  $("why").textContent = [say(S.warning), cuts.length ? say([`For now, ${cuts.map(([en]) => en).join(", ")}.`, `今は、${cuts.map(([, ja]) => ja).join("、")}`]) : ""].join(" ").trim();
}

let copied;
const COPY = ["Copy link to this", "この状態のリンクをコピー"];
async function copy() {
  const url = address(link());
  history.replaceState(null, "", "#" + url.split("#")[1]);
  let text = ["Copied", "コピーしました"];
  try { await navigator.clipboard.writeText(url); } catch { text = ["Could not copy. Use the address bar", "コピーできません。アドレス欄から写してください"]; }
  $("copy").textContent = say(text);
  clearTimeout(copied);
  copied = setTimeout(() => { $("copy").textContent = say(COPY); }, 3000);
}
let creditCopied;
async function copyCredit() {
  let text = ["Copied", "コピー済み"];
  try { await navigator.clipboard.writeText(say(CREDIT).join("\n")); } catch {
    // if the browser cannot copy, select the text so it can be copied by hand
    getSelection().selectAllChildren($("credit"));
    text = ["Copy by hand", "手で写す"];
  }
  $("copy-credit").textContent = say(text);
  clearTimeout(creditCopied);
  creditCopied = setTimeout(() => { $("copy-credit").textContent = say(["Copy", "コピー"]); }, 3000);
}
async function save() {
  const vrm = S.format === "vrm" ? { name: S.name.trim(), author: S.author.trim() } : null;
  change({ saving: true, saveNote: "" });
  let saveNote;
  try {
    const bytes = await ask("save", { values: S.values, triangles: S.triangles, inner: S.inner, vrm });
    await keep((vrm?.name || say(PEOPLE[S.person].name)).replace(/[\\/:*?"<>|]/g, "_") + (vrm ? ".vrm" : ".glb"), bytes);
    saveNote = ["Saved. When you publish, include the credit above.", "書き出しました。公開するときは、上の表記を書いてください。"];
  } catch (e) {
    const [en, ja] = reason(e);
    saveNote = [`Could not save. ${en}`, `書き出せませんでした。${ja}`];
  }
  change({ saving: false, saveNote });
}

let dragged = false;
/** Drag to rotate. In the one-person view, the wheel zooms, and right-drag or Shift-drag moves. Arrow keys also rotate */
function hands(place, near) {
  let from = null;
  place.addEventListener("pointerdown", (e) => { dragged = false; from = [e.clientX, e.clientY, near && (e.button === 2 || e.shiftKey)]; if (near) place.setPointerCapture(e.pointerId); });
  addEventListener("pointermove", (e) => {
    if (!from) return;
    const dx = e.clientX - from[0], dy = e.clientY - from[1];
    if (!dragged && Math.hypot(dx, dy) < 4) return;
    dragged = true;
    [from[0], from[1]] = [e.clientX, e.clientY];
    if (from[2]) { const m = tall / S.scale / place.clientHeight; change({ shift: [S.shift[0] - dx * m, S.shift[1] + dy * m] }); }
    else change({ yaw: S.yaw - 0.5 * dx, pitch: near ? Math.max(-85, Math.min(85, S.pitch + 0.4 * dy)) : S.pitch });
  });
  for (const end of ["pointerup", "pointercancel"]) addEventListener(end, () => { from = null; });
  if (!near) return;
  place.addEventListener("contextmenu", (e) => e.preventDefault());
  place.addEventListener("wheel", (e) => {
    e.preventDefault();
    const box = place.getBoundingClientRect(), side = S.compare === "side", w = box.width / (side ? 2 : 1), base = tall / box.height;
    const scale = Math.max(1, Math.min(14, S.scale * Math.exp(-0.0015 * e.deltaY))), x = ((e.clientX - box.left) % w) - w / 2, y = e.clientY - box.top - box.height / 2, k = base * (1 / S.scale - 1 / scale);
    change({ scale, shift: scale === 1 ? [0, 0] : [S.shift[0] + x * k, S.shift[1] - y * k] });
  }, { passive: false });
  place.addEventListener("keydown", (e) => {
    const step = { ArrowLeft: [15, 0], ArrowRight: [-15, 0], ArrowUp: [0, -10], ArrowDown: [0, 10] }[e.key];
    if (!step) return;
    e.preventDefault();
    change({ yaw: S.yaw + step[0], pitch: Math.max(-85, Math.min(85, S.pitch + step[1])) });
  });
}

// ---- start

async function start() {
  readPage();
  tell(message);
  const [wasm, data] = await Promise.all([read("body_convert.wasm"), read("body_gen.bin")]);
  library = await open(wasm);
  ITEMS = library.items;
  NAMES = Object.keys(ITEMS);
  view = new View();
  view.canvas.addEventListener("webglcontextlost", () => { tell(["3D drawing stopped. Reload the page.", "3D の描画が止まりました。ページを読み込み直してください。"]); });
  ask = helper();
  const opened = ask("open", { wasm: wasm.buffer, data: data.buffer }, [data.buffer]);
  follow(query());
  build();
  show();
  await opened;
  await remake();
  await drawPeople();
  drawFaces();
}
/** For the checks (check.mjs) to look inside */
export const inside = { S, made, get view() { return view; }, get items() { return ITEMS; }, change, choose, setItem, remake, person, valuesOf, bonesOf, link, get busy() { return !!running; }, look: null, ready: null };
globalThis.page = inside;
inside.ready = start().catch((e) => { tell(reason(e)); throw e; });
