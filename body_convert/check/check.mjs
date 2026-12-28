// Reads the GLB and VRM written by examples/convert.rs with the official validator (gltf-validator), three.js and three-vrm, and compares them with the numbers before conversion (.tables).
// Usage: node check.mjs <output name> ...      Exits with an error if anything fails
import fs from 'node:fs';
import zlib from 'node:zlib';
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { VRMLoaderPlugin } from '@pixiv/three-vrm';
import validator from 'gltf-validator';

globalThis.self = globalThis;
// Image contents are not needed here (the validator reads them). Just let loading succeed
globalThis.createImageBitmap = async () => ({ width: 1, height: 1, close() {} });

const LIMIT = 0.01; // mm
const SUNK = 1; // mm²
// A small overhang remains at the inner corner when looking fully diagonally down (13 to 15 on the standard body). This value flags increases
const OUT = 20;
let failed = 0;
const expect = (ok, text) => { console.log(`  ${ok ? 'PASS' : 'FAIL'}  ${text}`); if (!ok) failed++; };
const same = (text, got, want) => { const ok = JSON.stringify(got) === JSON.stringify(want); expect(ok, text); if (!ok) console.log('       file', JSON.stringify(got), '\n       expected', JSON.stringify(want)); };

function tables(file) {
  const b = fs.readFileSync(file), n = b.readUInt32LE(0), head = JSON.parse(b.subarray(4, 4 + n)), at = b.byteOffset + 4 + n, out = { ...head };
  for (const t of head.tables) out[t.name] = new (t.kind === 'f' ? Float32Array : Uint32Array)(b.buffer.slice(at + t.at, at + t.at + 4 * t.size));
  return out;
}

// allow: warning knowingly left in
async function official(name, bytes, allow) {
  const { issues } = await validator.validateBytes(new Uint8Array(bytes), { maxIssues: 1000 });
  const count = {};
  for (const m of issues.messages) count[`${['error', 'warning', 'info', 'hint'][m.severity]} ${m.code}`] = (count[`${['error', 'warning', 'info', 'hint'][m.severity]} ${m.code}`] ?? 0) + 1;
  const warnings = issues.messages.filter((m) => m.severity === 1 && m.code !== allow);
  expect(issues.numErrors === 0 && warnings.length === 0, `${name}: official validator, errors ${issues.numErrors}, warnings ${issues.numWarnings}  ${JSON.stringify(count)}`);
  for (const m of issues.messages.filter((m) => m.severity < 2 && m.code !== allow).slice(0, 5)) console.log('      ', m.code, m.message, m.pointer);
}

async function load(bytes, vrm) {
  const loader = new GLTFLoader();
  if (vrm) loader.register((p) => new VRMLoaderPlugin(p));
  return loader.parseAsync(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.length), '');
}

// Helper bone index, source and share
const NOBODY = 0xffffffff, helpers = (t) => t.bones.flatMap((name, i) => (t.bone_twist_of[i] === NOBODY ? [] : [{ name, i, of: t.bones[t.bone_twist_of[i]], share: t.bone_twist_share[i] }]));
// Only the twist of rotation r about the x axis, times share
const rolled = (r, share) => { const a = 2 * Math.atan2(r.x, r.w); return new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), share * (a > Math.PI ? a - 2 * Math.PI : a < -Math.PI ? a + 2 * Math.PI : a)); };
/** Pose turn plus the helper bone rotations */
const twisted = (t, turn) => ({ ...turn, ...Object.fromEntries(helpers(t).filter((h) => turn[h.of]).map((h) => [h.name, rolled(turn[h.of], h.share)])) });

// Shape computed here from the numbers before conversion. weights: {expression: strength}, turn: {bone: rotation}
function mine(t, weights, turn) {
  const P = Float64Array.from(t.points);
  for (const [k, w] of Object.entries(weights)) {
    const at = t[`${k} points`], d = t[`${k} moves`];
    at.forEach((i, r) => { for (let c = 0; c < 3; c++) P[3 * i + c] += w * d[3 * r + c]; });
  }
  const M = t.bones.map(() => null), place = (i) => new THREE.Vector3(...t.bone_place.subarray(3 * i, 3 * i + 3));
  t.bones.forEach((name, i) => {
    const p = t.bone_parent[i], own = new THREE.Matrix4().makeRotationFromQuaternion(turn[name] ?? new THREE.Quaternion());
    const here = place(i), m = new THREE.Matrix4().makeTranslation(here).multiply(own).multiply(new THREE.Matrix4().makeTranslation(here.clone().negate()));
    M[i] = p === 0xffffffff ? m : M[p].clone().multiply(m);
  });
  const out = new Float64Array(P.length), v = new THREE.Vector3(), s = new THREE.Vector3();
  for (let i = 0; i < P.length / 3; i++) {
    s.set(0, 0, 0);
    for (let k = 0; k < 4; k++) { const w = t.bone_weight[4 * i + k]; if (w) s.addScaledVector(v.set(P[3 * i], P[3 * i + 1], P[3 * i + 2]).applyMatrix4(M[t.bone_index[4 * i + k]]), w); }
    out.set([s.x, s.y, s.z], 3 * i);
  }
  return out;
}

// Compares the loaded shape in triangle corner order. Returns the largest deviation (mm)
function worst(scene, t, want) {
  scene.updateMatrixWorld(true);
  let at = 0, far = 0; const v = new THREE.Vector3();
  const meshes = []; scene.traverse((o) => { if (o.isSkinnedMesh && !o.userData.outline) meshes.push(o); });
  for (const m of meshes) {
    m.skeleton.update();
    const seen = new Map();
    for (const i of m.geometry.index.array) {
      let p = seen.get(i);
      if (!p) { m.getVertexPosition(i, v).applyMatrix4(m.matrixWorld); seen.set(i, p = [v.x, v.y, v.z]); }
      const k = 3 * t.triangles[at++];
      far = Math.max(far, Math.hypot(p[0] - want[k], p[1] - want[k + 1], p[2] - want[k + 2]));
    }
  }
  if (at !== t.triangles.length) return Infinity;
  return far * 1e3;
}

const q = (x, y, z) => new THREE.Quaternion().setFromEuler(new THREE.Euler(...[x, y, z].map((d) => d * Math.PI / 180)));
const POSES = {
  armsDown: { leftUpperArm: q(0, 0, -70), rightUpperArm: q(0, 0, 70), leftLowerArm: q(0, -20, 0) },
  sit: { leftUpperLeg: q(-90, 0, 0), rightUpperLeg: q(-90, 0, 10), leftLowerLeg: q(90, 0, 0), rightLowerLeg: q(80, 0, 0), spine: q(10, 15, 0), head: q(10, 30, 5) },
  twistArmsAndHands: { leftUpperArm: q(0, 0, -40), leftLowerArm: q(80, 0, 0), leftHand: q(-80, 0, 0), rightLowerArm: q(-60, 40, 0), rightHand: q(80, 0, 20) },
  armsUp: { leftShoulder: q(0, 0, 15), leftUpperArm: q(-120, -60, 20), rightUpperArm: q(-150, 80, 30), rightLowerArm: q(20, 30, 0) },
  fist: Object.fromEntries(['Index', 'Middle', 'Ring', 'Little'].flatMap((f) => ['Proximal', 'Intermediate', 'Distal'].map((j) => [`left${f}${j}`, q(0, 0, -60)]))),
};
// Open a PNG (RGB, 8 bits per channel)
function open(b) {
  const [w, h] = [b.readUInt32BE(16), b.readUInt32BE(20)], parts = []; if (b[24] !== 8 || b[25] !== 2 || b[28]) throw new Error('Not an RGB PNG');
  for (let at = 8; at < b.length;) { const n = b.readUInt32BE(at); if (b.toString('latin1', at + 4, at + 8) === 'IDAT') parts.push(b.subarray(at + 8, at + 8 + n)); at += 12 + n; }
  const raw = zlib.inflateSync(Buffer.concat(parts)), row = 3 * w, data = new Uint8Array(row * h);
  for (let y = 0; y < h; y++) for (let x = 0; x < row; x++) {
    const a = x < 3 ? 0 : data[y * row + x - 3], up = y ? data[(y - 1) * row + x] : 0, c = x < 3 || !y ? 0 : data[(y - 1) * row + x - 3], p = a + up - c, [da, du, dc] = [a, up, c].map((v) => Math.abs(p - v));
    data[y * row + x] = raw[y * (row + 1) + 1 + x] + [0, a, up, (a + up) >> 1, da <= du && da <= dc ? a : du <= dc ? up : c][raw[y * (row + 1)]];
  }
  return { w, h, data };
}
const inside = (bytes, name) => {
  const n = bytes.readUInt32LE(12), json = JSON.parse(bytes.subarray(20, 20 + n)), v = json.bufferViews[json.images.find((i) => i.name === name).bufferView];
  return open(bytes.subarray(28 + n + (v.byteOffset ?? 0), 28 + n + (v.byteOffset ?? 0) + v.byteLength));
};
// The VRM normal map is flat by the shadow direction share, unchanged where it is 0. Checked at a pixel near the middle of each triangle
function flattened(t, glb, vrm) {
  const n = Object.fromEntries(t.parts), body = n.body, head = n.head + n.mouth; // t.triangles is ordered body, head, parts
  for (const [picture, from, to] of [['normal_body', 0, body], ['normal_head', body, body + head]]) {
    const was = inside(glb, picture), is = inside(vrm, picture); let far = 0, seen = [0, 0];
    for (let f = from; f < to; f++) {
      const k = [0, 1, 2].map((c) => t.triangles[3 * f + c]), P = k.map((i) => [t.uv[2 * i] * was.w, (1 - t.uv[2 * i + 1]) * was.h]);
      const [x, y] = [0, 1].map((c) => Math.floor((P[0][c] + P[1][c] + P[2][c]) / 3)), cross = (a, b, c, d) => a * d - b * c, area = cross(P[1][0] - P[0][0], P[1][1] - P[0][1], P[2][0] - P[0][0], P[2][1] - P[0][1]);
      const w = [0, 1, 2].map((c) => { const [a, b] = [P[(c + 1) % 3], P[(c + 2) % 3]]; return cross(a[0] - x - 0.5, a[1] - y - 0.5, b[0] - x - 0.5, b[1] - y - 0.5) / area; });
      if (!w.every((v) => v > 0.01)) continue;
      const share = w.reduce((s, v, c) => s + v * t.shade[4 * k[c] + 3], 0), at = 3 * (y * was.w + x); seen[+(share > 0)]++;
      [127.5, 127.5, 255].forEach((flat, c) => { far = Math.max(far, Math.abs(is.data[at + c] - was.data[at + c] - share * (flat - was.data[at + c]))); });
    }
    expect(far < 0.6 && seen.every((n) => n > 100), `VRM: ${picture} is flat by the share moved toward the shadow direction (max deviation ${far.toFixed(2)}/255, pixels with share ${seen[1]}, without ${seen[0]})`);
  }
}
// Per-point normals and image coordinates, and material/image pairs. glTF image coordinates have 0 at the top
function surface(file, t, bytes, vrm) {
  const { json } = file.parser, n = bytes.readUInt32LE(12), bin = bytes.subarray(28 + n); let at = 0, normal = 0, uv = 0, shade = 0;
  file.scene.traverse((o) => {
    if (!o.isSkinnedMesh || o.userData.outline) return;
    const { index, attributes: { normal: N, uv: U, _shade: S } } = o.geometry;
    for (const i of index.array) {
      const k = t.triangles[at++];
      // VRM normals are moved toward the shadow direction by its share
      const share = vrm ? t.shade[4 * k + 3] : 0, want = new THREE.Vector3(...[0, 1, 2].map((c) => t.normals[3 * k + c] * (1 - share) + t.shade[4 * k + c] * share));
      if (share) want.normalize();
      normal = Math.max(normal, want.distanceTo(new THREE.Vector3().fromBufferAttribute(N, i)));
      if (S) shade = Math.max(shade, ...[0, 1, 2, 3].map((c) => Math.abs(S.array[4 * i + c] - t.shade[4 * k + c])));
      uv = Math.max(uv, Math.hypot(U.getX(i) - t.uv[2 * k], 1 - U.getY(i) - t.uv[2 * k + 1]));
    }
  });
  const name = vrm ? 'VRM' : 'GLB';
  expect(at === t.triangles.length && normal < 1e-5 && uv < 1e-5, `${name}: max deviation of normals and image coordinates ${normal.toExponential(1)}, ${uv.toExponential(1)}`);
  const skins = json.meshes.flatMap((m) => m.primitives).slice(0, 2);
  expect(skins.every((p) => ('_SHADE' in p.attributes) === !vrm) && shade < 1e-6, `${name}: the shadow direction table ${vrm ? 'is left out' : `matches the one before conversion (max ${shade.toExponential(1)})`}`);
  const picture = (at) => (at ? json.images[json.textures[at.index].source].name : null), inner = json.images.some((i) => i.name === 'colour_inner') ? 'colour_inner' : null;
  const used = json.materials.map((m) => { const x = m.extensions?.VRMC_materials_mtoon, p = [m.pbrMetallicRoughness.baseColorTexture, m.normalTexture]; if (vrm) p.push(x.shadeMultiplyTexture, x.matcapTexture, x.rimMultiplyTexture); else p.push(m.emissiveTexture); return [m.name, ...p.map(picture)]; });
  same(`${name}: material and image pairs`, used, vrm
    ? [['skin_body', inner, 'normal_body', inner, 'matcap_rest', inner], ['skin_head', 'colour_head_lit', 'normal_head', 'colour_head', 'matcap_rest', 'colour_head'], ['features', 'colour_features', null, 'colour_features', null, null]]
    : [['skin_body', inner, 'normal_body', inner], ['skin_head', 'colour_head_lit', 'normal_head', 'colour_head'], ['features', 'colour_features', null, null]]);
  same(`${name}: mesh and material pairs`, json.meshes.flatMap((m) => m.primitives.map((p) => p.material)), [0, 1, 2]);
  const mark = (i) => { const v = json.bufferViews[i.bufferView]; let h = 0x811c9dc5; for (const b of bin.subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength)) h = Math.imul(h ^ b, 0x01000193); return h >>> 0; };
  // VRM normal maps differ from the originals. flattened checks them
  const whole = json.images.filter((i) => i.name in t.pictures && !(vrm && i.name.startsWith('normal_')));
  same(`${name}: contents of ${whole.length} images`, whole.map(mark), whole.map((i) => t.pictures[i.name]));
}

const EYES = ['joy', 'wide', 'narrow', 'half', 'glare', 'droop', 'squint', 'shrink'], sides = (e) => [`${e}Left`, `${e}Right`];
// VRM-specific parts, which the validator does not check. Compare each with the expected value
function extension(json, t, moves) {
  const { expressions: { preset, custom }, lookAt } = json.extensions.VRMC_vrm;
  const stops = { angry: ['Blink'], happy: ['Blink', 'LookAt', 'Mouth'], relaxed: ['Mouth'], sad: ['Blink'], surprised: ['Blink'] };
  same('VRM: preset expressions', Object.keys(preset).sort(), [...Object.keys(moves), 'blinkLeft', 'blinkRight', 'lookUp', 'lookDown', 'lookLeft', 'lookRight'].sort());
  same('VRM: custom expressions', Object.keys(custom).sort(), ['frown', 'raise', 'smile', 'soft', 'worry', ...EYES.flatMap((e) => [e, ...sides(e)])].sort());
  same('VRM: custom expressions that block the blink', Object.keys(custom).filter((k) => custom[k].overrideBlink === 'blend').sort(), EYES.filter((e) => e !== 'shrink').flatMap((e) => [e, ...sides(e)]).sort());
  same('VRM: what expressions block', Object.fromEntries(Object.entries(preset).map(([k, e]) => [k, ['Blink', 'LookAt', 'Mouth'].filter((s) => e[`override${s}`] === 'blend')]).filter(([, v]) => v.length).sort()), stops);
  const eye = lookAt.offsetFromHeadBone;
  expect(lookAt.type === 'expression' && eye?.length === 3 && eye[0] === 0 && eye[1] > 0.02 && eye[1] < 0.12 && eye[2] > 0.02 && eye[2] < 0.15, `VRM: eye position ${eye?.map((v) => v.toFixed(3))}`);
  const mtoon = json.materials.map((m) => m.extensions.VRMC_materials_mtoon), colour = (c) => Array.isArray(c) && c.length === 3 && c.every((v) => v >= 0 && v <= 1);
  const near = (a, b) => typeof a === 'number' && Math.abs(a - b) < 1e-5;
  expect(mtoon.every((m) => m.specVersion === '1.0' && colour(m.shadeColorFactor)) && mtoon.slice(0, 2).every((m) => near(m.shadingToonyFactor, 1 - t.blur) && near(m.shadingShiftFactor, 1 - 2 * t.border) && colour(m.matcapFactor)), 'VRM: skin material (MToon) values');
}

// Expression normals. Recompute surface directions from the moved shape and compare the change with that of the file normals
function bending(scene) {
  let head; scene.traverse((o) => { if (o.isSkinnedMesh && !o.userData.outline && o.morphTargetDictionary && !head) head = o; });
  const { index, attributes: { position: P, normal: N }, morphAttributes: M } = head.geometry, one = new Map(), id = [];
  for (let i = 0; i < P.count; i++) { const k = `${P.getX(i)},${P.getY(i)},${P.getZ(i)}`; if (!one.has(k)) one.set(k, i); id.push(one.get(k)); }
  const read = (a, i) => new THREE.Vector3().fromBufferAttribute(a, i);
  const turn = (D) => {
    const at = id.map((k) => (D ? read(P, k).add(read(D, k)) : read(P, k))), sum = id.map(() => new THREE.Vector3());
    for (let f = 0; f < index.count; f += 3) { const [a, b, c] = [0, 1, 2].map((k) => id[index.array[f + k]]); const n = at[b].clone().sub(at[a]).cross(at[c].clone().sub(at[a])); for (const k of [a, b, c]) sum[k].add(n); }
    return sum.map((v) => v.normalize());
  };
  const before = turn(null); let low = 1, name = '';
  for (const [k, m] of Object.entries(head.morphTargetDictionary)) {
    const after = turn(M.position[m]); let ab = 0, aa = 0, bb = 0;
    for (let i = 0; i < P.count; i++) { const want = after[id[i]].clone().sub(before[id[i]]), n = read(N, i); want.add(n).normalize().sub(n); const got = read(M.normal[m], i); ab += want.dot(got); aa += want.dot(want); bb += got.dot(got); }
    const fit = aa < 1e-6 && bb < 1e-6 ? 1 : 1 - Math.abs(1 - ab / aa) - Math.abs(1 - bb / aa); if (!(fit > low)) { low = fit; name = k; }
  }
  expect(low > 0.98, `GLB: expression normals match the moved shape (lowest ${low.toFixed(3)} at ${name})`);
}

// Seen from the front, the iris area buried more than 0.05 mm in the white, and the area in front of the eyelid skin (mm²)
function sunk(head, features) {
  const part = Object.fromEntries(features.geometry.userData.parts.map((p) => [p.name, p])), STEP = 0.2, v = new THREE.Vector3();
  const corner = (o, i) => o.getVertexPosition(o.geometry.index.array[i], v).multiplyScalar(1e3).toArray();
  const range = (o, first, count) => Array.from({ length: count / 3 }, (_, f) => [0, 1, 2].map((k) => corner(o, first + 3 * f + k)));
  const iris = range(features, part.iris.first, part.iris.count), all = iris.flat();
  const low = [0, 1].map((c) => Math.min(...all.map((p) => p[c]))), size = [0, 1].map((c) => Math.ceil((Math.max(...all.map((p) => p[c])) - low[c]) / STEP) + 1);
  const front = (triangles) => {
    const z = new Float32Array(size[0] * size[1]).fill(-Infinity);
    for (const [a, b, c] of triangles) {
      const d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]); if (!d) continue;
      const [x0, y0] = [0, 1].map((k) => Math.max(0, Math.ceil((Math.min(a[k], b[k], c[k]) - low[k]) / STEP))), [x1, y1] = [0, 1].map((k) => Math.min(size[k] - 1, Math.floor((Math.max(a[k], b[k], c[k]) - low[k]) / STEP)));
      for (let j = y0; j <= y1; j++) for (let i = x0; i <= x1; i++) {
        const x = low[0] + i * STEP, y = low[1] + j * STEP, s = ((b[0] - x) * (c[1] - y) - (c[0] - x) * (b[1] - y)) / d, u = ((c[0] - x) * (a[1] - y) - (a[0] - x) * (c[1] - y)) / d, w = 1 - s - u;
        if (s >= 0 && u >= 0 && w >= 0) z[j * size[0] + i] = Math.max(z[j * size[0] + i], s * a[2] + u * b[2] + w * c[2]);
      }
    }
    return z;
  };
  const [I, W, S] = [iris, range(features, part.white.first, part.white.count), range(head, 0, head.geometry.index.count)].map(front);
  let deep = 0, out = 0; I.forEach((z, k) => { if (z > -Infinity && W[k] > z + 0.05 && S[k] < W[k]) deep++; if (z > S[k] && S[k] > W[k]) out++; });
  return [deep * STEP * STEP, out * STEP * STEP];
}

const set = (scene, name, value) => scene.traverse((o) => { if (o.morphTargetDictionary && name in o.morphTargetDictionary) o.morphTargetInfluences[o.morphTargetDictionary[name]] = value; });

if (process.argv.length < 3) { console.error('Usage: node check.mjs <output name> ...'); process.exit(2); }
for (const name of process.argv.slice(2)) {
  const t = tables(`${name}.tables`), still = mine(t, {}, {});
  console.log(`${name}: ${t.points.length / 3} points, ${t.triangles.length / 3} triangles`);
  const glb = fs.readFileSync(`${name}.glb`), vrmBytes = fs.readFileSync(`${name}.vrm`);
  await official('GLB', glb);
  // Warning that there are no tangents (TANGENT). Left out on purpose because three-vrm 3.7.0 cannot draw MToon skin with tangents
  await official('VRM', vrmBytes, 'MESH_PRIMITIVE_GENERATED_TANGENT_SPACE');

  const file = await load(glb), g = file.scene;
  surface(file, t, glb, false); bending(g);
  expect(worst(g, t, still) < LIMIT, `GLB: deviation of the rest shape ${worst(g, t, still).toFixed(5)} mm`);
  let far = 0;
  for (const e of t.expressions) {
    const keys = e === 'blink' || EYES.includes(e) ? sides(e) : [e];
    keys.forEach((k) => set(g, k, 1)); far = Math.max(far, worst(g, t, mine(t, { [e]: 1 }, {}))); keys.forEach((k) => set(g, k, 0));
  }
  expect(far < LIMIT, `GLB: max deviation of ${t.expressions.length} expressions ${far.toFixed(5)} mm`);
  far = 0;
  for (const turn of Object.values(POSES)) for (const pose of [turn, twisted(t, turn)]) {
    for (const [b, r] of Object.entries(pose)) g.getObjectByName(b).quaternion.copy(r);
    far = Math.max(far, worst(g, t, mine(t, {}, pose)));
    for (const b of Object.keys(pose)) g.getObjectByName(b).quaternion.identity();
  }
  expect(far < LIMIT, `GLB: max deviation of ${Object.keys(POSES).length} poses, with helper bones still and moved ${far.toFixed(5)} mm`);
  const H = helpers(t), node = (json, i) => json.nodes.find((n) => n.name === t.bones[i]), roll = ({ source, rollAxis, weight }, json) => [json.nodes[source].name, rollAxis, weight.toFixed(6)];
  const right = H.map((h) => [h.of, 'X', h.share.toFixed(6)]);
  same(`GLB: twist copied by ${H.length} helper bones`, H.map((h) => roll(node(file.parser.json, h.i).extras.twist, file.parser.json)), right);

  const loaded = await load(vrmBytes, true), vrm = loaded.userData.vrm;
  expect(vrm?.meta.metaVersion === '1', 'VRM: three-vrm reads it as VRM 1.0');
  expect(Object.keys(vrm.humanoid.humanBones).length === t.bones.length - H.length && H.length === 36, `VRM: ${Object.keys(vrm.humanoid.humanBones).length} humanoid bones`);
  expect(worst(vrm.scene, t, still) < LIMIT, `VRM: deviation of the rest shape ${worst(vrm.scene, t, still).toFixed(5)} mm`);
  // A bone undoing arm twist aims at the side marker of that arm, or copies the rest below the aimed bone
  const how = ({ aim, roll: r }, json) => (aim ? ['aim', json.nodes[aim.source].name, aim.aimAxis, aim.weight] : roll(r, json));
  same('VRM: twist copied by helper bones', H.map((h) => how(node(loaded.parser.json, h.i).extensions.VRMC_node_constraint.constraint, loaded.parser.json)),
    H.map((h) => (h.share === -1 ? ['aim', `${h.of}Aim`, h.of.startsWith('left') ? 'PositiveX' : 'NegativeX', 1] : [h.of, 'X', (h.share < 0 ? 1 + h.share : h.share).toFixed(6)])));
  // Shape with the copied twist computed by three-vrm itself
  far = 0;
  for (const turn of Object.values(POSES)) {
    vrm.humanoid.setRawPose(Object.fromEntries(Object.entries(turn).map(([b, r]) => [b, { rotation: r.toArray() }]))); vrm.nodeConstraintManager.update();
    far = Math.max(far, worst(vrm.scene, t, mine(t, {}, twisted(t, turn))));
    vrm.humanoid.resetRawPose(); vrm.nodeConstraintManager.update();
  }
  expect(far < LIMIT, `VRM: max deviation of ${Object.keys(POSES).length} poses ${far.toFixed(5)} mm`);
  surface(loaded, t, vrmBytes, true); flattened(t, glb, vrmBytes);
  // Drive by VRM names
  const E = vrm.expressionManager, face = (values) => { for (const e of E.expressions) E.setValue(e.expressionName, values[e.expressionName] ?? 0); E.update(); };
  const pairs = { aa: { a: 1 }, ih: { i: 1 }, ou: { u: 1 }, ee: { e: 1 }, oh: { o: 1 }, blink: { blink: 1 }, happy: { joy: 1, soft: 1, smile: 1 }, angry: { frown: 1, glare: 1 }, sad: { worry: 1, droop: 1 }, relaxed: { soft: 1, smile: 0.5 }, surprised: { wide: 1, raise: 1 } };
  extension(loaded.parser.json, t, pairs);
  for (const e of ['frown', 'raise', 'smile', 'soft', 'worry', ...EYES]) pairs[e] = { [e]: 1 };
  far = 0;
  for (const [k, w] of Object.entries(pairs)) { if (!E.getExpression(k)) { far = Infinity; console.log('       missing:', k); continue; } face({ [k]: 1 }); far = Math.max(far, worst(vrm.scene, t, mine(t, w, {}))); }
  expect(far < LIMIT, `VRM: max deviation of expressions ${Object.keys(pairs).join(', ')}: ${far.toFixed(5)} mm`);
  // A movement of one eye matches that of both eyes on its side only
  far = 0;
  for (const e of ['blink', ...EYES]) {
    const both = mine(t, { [e]: 1 }, {});
    sides(e).forEach((k, n) => { face({ [k]: 1 }); far = Math.max(far, worst(vrm.scene, t, still.map((v, i) => ((n ? -1 : 1) * still[3 * Math.floor(i / 3)] > 0 ? both[i] : v)))); });
  }
  expect(far < LIMIT, `VRM: max deviation of the movements of one eye ${far.toFixed(5)} mm`);
  face({});
  // Gaze. Does the middle of the iris triangles move the way it looks
  const last = []; vrm.scene.traverse((o) => { if (o.isSkinnedMesh && !o.userData.outline) last.push(o); });
  const features = last.at(-1), part = Object.fromEntries(features.geometry.userData.parts?.map((p) => [p.name, p]) ?? []);
  const middle = () => { const s = new THREE.Vector3(), v = new THREE.Vector3(), { first, count } = part.iris; for (let i = first; i < first + count; i++) s.add(features.getVertexPosition(features.geometry.index.array[i], v)); return s.multiplyScalar(1e3 / count); };
  const rest = middle(), look = vrm.lookAt;
  for (const [k, yaw, pitch, x, y] of [['left', 45, 0, 3, 0], ['right', -45, 0, -3, 0], ['down', 0, 45, 0, -2], ['half left', 15, 0, 1.5, 0]]) {
    look.yaw = yaw; look.pitch = pitch; look.update(0); E.update();
    const d = middle().sub(rest); expect(Math.hypot(d.x - x, d.y - y) < LIMIT, `VRM: gaze ${k}: iris x ${d.x.toFixed(2)}, y ${d.y.toFixed(2)} mm`);
  }
  // Looking up, the iris bottom (cut straight behind the lower lid) stays, and points over 10 mm above it rise 3 mm
  const corners = () => { const v = new THREE.Vector3(), { first, count } = part.iris; return Array.from({ length: count }, (_, i) => features.getVertexPosition(features.geometry.index.array[first + i], v).clone().multiplyScalar(1e3)); };
  look.yaw = 0; look.pitch = 0; look.update(0); E.update(); const before = corners();
  look.pitch = -45; look.update(0); E.update(); const after = corners();
  const low = [1, -1].map((side) => Math.min(...before.filter((p) => side * p.x > 0).map((p) => p.y)));
  let side = 0, rise = 0; before.forEach((p, i) => { const share = Math.min(1, Math.max(0, (p.y - low[p.x > 0 ? 0 : 1]) / 10)); side = Math.max(side, Math.abs(after[i].x - p.x)); rise = Math.max(rise, Math.abs(after[i].y - p.y - 3 * share)); });
  expect(side < LIMIT && rise < LIMIT, `VRM: gaze up: iris point movement. Deviation from the height-based amount (3 mm from 10 mm up) ${rise.toFixed(3)} mm, sideways ${side.toFixed(3)} mm`);
  // At partial strengths and diagonals too, is the iris not buried in the white
  const most = [0, 0], where = ['', ''];
  for (const x of [-1, -0.5, 0, 0.5, 1]) for (const y of [-1, -0.75, -0.5, -0.25, 0, 0.25, 0.5, 1]) {
    look.yaw = 30 * x; look.pitch = 20 * y; look.update(0); E.update();
    sunk(last.at(-2), features).forEach((area, k) => { if (area > most[k]) { most[k] = area; where[k] = `x ${x}, down ${y}`; } });
  }
  expect(most[0] < SUNK, `VRM: max iris area buried in the white over 40 gazes ${most[0].toFixed(2)} mm² ${where[0]}`);
  expect(most[1] < OUT, `VRM: max iris area in front of the eyelid skin over 40 gazes ${most[1].toFixed(2)} mm² ${where[1]}`);
}
if (failed) { console.log(`FAIL ${failed}`); process.exit(1); }
console.log('all passed');
