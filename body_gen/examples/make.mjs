// Sample of building one person from a browser or Node.js. Calls the same functions as C through WebAssembly.
//   rustup target add wasm32-unknown-unknown
//   cargo build --release --target wasm32-unknown-unknown
//   node examples/make.mjs target/wasm32-unknown-unknown/release/body_gen.wasm body_gen.bin height_cm=165 waist_cm=52
// In a browser, read the two files with fetch(...).then(r => r.arrayBuffer()) and pass them to load.

const NUMBERS = { f32: Float32Array, u32: Uint32Array, i32: Int32Array, u8: Uint8Array, f64: Float64Array };

/** wasm and data are the contents of body_gen.wasm and body_gen.bin (ArrayBuffer or Uint8Array) */
export async function load(wasm, data) {
  const c = (await WebAssembly.instantiate(wasm, {})).instance.exports;
  // The memory location can change after long work, so read from c.memory.buffer every time
  const words = (at) => {
    const bytes = new Uint8Array(c.memory.buffer);
    return new TextDecoder().decode(bytes.slice(at, bytes.indexOf(0, at)));
  };
  const failed = () => new Error(words(c.body_gen_error()));
  /** Puts bytes in the library's memory and calls use(location) */
  const lend = (bytes, use) => {
    if (!bytes.length) throw new Error("The data is empty");
    const at = c.body_gen_alloc(bytes.length);
    if (!at) throw new Error("Not enough memory");
    try {
      new Uint8Array(c.memory.buffer, at, bytes.length).set(bytes);
      return use(at);
    } finally {
      c.body_gen_alloc_free(at, bytes.length);
    }
  };
  const text = (s, use) => lend(new TextEncoder().encode(s + "\0"), use);

  const library = lend(new Uint8Array(data), (at) => c.body_gen_load(at, data.byteLength));
  if (!library) throw failed();

  /** items has the form { height_cm: 165 }; triangles is "light", "standard" or "original" */
  function build(items = {}, triangles = "light") {
    const fine = { original: 0, light: 1, standard: 2 };
    if (!Object.hasOwn(fine, triangles)) throw new Error(`triangles must be light, standard or original (the value given is ${triangles})`);
    const params = c.body_gen_params_new();
    let model = 0;
    try {
      for (const [name, value] of Object.entries(items)) {
        if (text(name, (at) => c.body_gen_set(params, at, value))) throw failed();
      }
      model = c.body_gen_build(library, params, fine[triangles]);
      if (!model) throw failed();
    } finally {
      c.body_gen_params_free(params);
    }
    return {
      /** A copy of a table. Names, number kinds and counts per row are in include/body_gen.h */
      table: (name, kind, columns = 1) =>
        lend(new Uint8Array(4), (rows) => {
          const at = text(name, (n) => c.body_gen_table(model, n, rows));
          if (!at) throw failed();
          const count = new Uint32Array(c.memory.buffer, rows, 1)[0];
          return new NUMBERS[kind](c.memory.buffer, at, count * columns).slice();
        }),
      free: () => c.body_gen_model_free(model),
    };
  }
  return { build, names: words(c.body_gen_item_names()).split("\n"), labels: words(c.body_gen_item_labels()).split("\n"), free: () => c.body_gen_free(library) };
}

if (typeof process !== "undefined" && process.argv[1]?.endsWith("make.mjs")) {
  const { readFile } = await import("node:fs/promises");
  const [wasm, data, ...words] = process.argv.slice(2);
  if (!data) {
    console.error("Usage: node make.mjs <body_gen.wasm> <body_gen.bin> [height_cm=165 ...]");
    process.exit(1);
  }
  const library = await load(await readFile(wasm), await readFile(data));
  const items = Object.fromEntries(words.map((w) => w.split("=")).map(([name, value]) => [name, Number(value)]));
  const start = performance.now();
  const model = library.build(items);
  const time = performance.now() - start;
  const points = model.table("points", "f32", 3);
  const top = points.reduce((most, v, i) => (i % 3 === 1 ? Math.max(most, v) : most), 0);
  console.log(`${model.table("triangles", "u32", 3).length / 3} triangles, ${points.length / 3} points, height ${(100 * top).toFixed(2)} cm, ${time.toFixed(0)} ms`);
  model.free();
  library.free();
}
