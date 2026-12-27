// Model building and export. Runs in a separate thread so the screen stays responsive
import { open, PERSON, SHAPE, LOOK, NAMES } from "./library.js";
import { reason } from "./words.js";

let library;
const sent = new Set();

const DO = {
  async open({ wasm, data }) {
    library = await open(wasm);
    library.load(new Uint8Array(data));
  },
  /** Per-person tables, plus shape if first for that number of triangles, and look if first of all */
  build({ values, triangles }) {
    const first = !sent.has(triangles), start = !sent.size;
    const all = library.build(values, triangles, [...PERSON, ...(first ? [...SHAPE, ...NAMES] : []), ...(start ? LOOK : [])]);
    sent.add(triangles);
    const some = (names) => Object.fromEntries(names.map((n) => [n, all[n]]));
    return { triangles, ...some(PERSON), shape: first ? some([...SHAPE, ...NAMES]) : null, look: start ? some(LOOK) : null };
  },
  save: ({ values, triangles, vrm, inner }) => library.save(values, triangles, vrm, inner),
};

const buffers = (v) => (ArrayBuffer.isView(v) ? [v.buffer] : v && typeof v === "object" ? Object.values(v).flatMap(buffers) : []);
let last = Promise.resolve();
self.onmessage = ({ data: { id, what, ...rest } }) => {
  last = last.then(async () => {
    try {
      const result = await DO[what](rest);
      self.postMessage({ id, result }, buffers(result));
    } catch (e) {
      self.postMessage({ id, error: reason(e) });
    }
  });
};
