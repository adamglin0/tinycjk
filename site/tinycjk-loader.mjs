/**
 * TinyCJK-Heiti Wasm Loader (Browser & Compose wasmJs)
 * - Instantiates tinycjk.wasm
 * - Decompresses tiny_cjk_model.gz using native DecompressionStream('gzip')
 * - Exposes initTinyCjk(wasmUrl, modelUrl) and buildSubsetTtf(text, strokeWidth)
 */

let wasmExports = null;
let readyPromise = null;
let loadedCharCount = 0;
const encoder = new TextEncoder();

async function gunzip(arrayBuffer) {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("This browser does not support native DecompressionStream('gzip').");
  }
  const stream = new Blob([arrayBuffer]).stream().pipeThrough(new DecompressionStream("gzip"));
  const resp = new Response(stream);
  return new Uint8Array(await resp.arrayBuffer());
}

/**
 * Load and initialize TinyCJK Wasm + gzipped model.
 * @param {string} wasmUrl - URL to tinycjk.wasm
 * @param {string} modelUrl - URL to tiny_cjk_model.gz
 * @returns {Promise<number>} Number of loaded Chinese characters (e.g. 9574)
 */
export async function initTinyCjk(wasmUrl = "./tinycjk.wasm", modelUrl = "./tiny_cjk_model.gz") {
  if (wasmExports) return loadedCharCount;
  if (readyPromise) return readyPromise;

  readyPromise = (async () => {
    const [wasmResp, modelResp] = await Promise.all([fetch(wasmUrl), fetch(modelUrl)]);
    if (!wasmResp.ok) throw new Error(`Failed to fetch ${wasmUrl}: ${wasmResp.status}`);
    if (!modelResp.ok) throw new Error(`Failed to fetch ${modelUrl}: ${modelResp.status}`);

    const [wasmBuf, modelGzBuf] = await Promise.all([
      wasmResp.arrayBuffer(),
      modelResp.arrayBuffer(),
    ]);

    const [{ instance }, modelRaw] = await Promise.all([
      WebAssembly.instantiate(wasmBuf, {}),
      gunzip(modelGzBuf),
    ]);

    const exp = instance.exports;
    const ptr = exp.alloc(modelRaw.length);
    new Uint8Array(exp.memory.buffer, ptr, modelRaw.length).set(modelRaw);
    const count = exp.init_model(ptr, modelRaw.length);
    exp.dealloc(ptr, modelRaw.length);

    if (count <= 0) {
      throw new Error(`TinyCJK init_model failed with code ${count}`);
    }

    wasmExports = exp;
    loadedCharCount = count;
    return count;
  })();

  try {
    return await readyPromise;
  } catch (err) {
    readyPromise = null;
    throw err;
  }
}

/**
 * Build a minimal TrueType (.ttf) subset font for the unique characters in `text`.
 * @param {string} text - Input string (Chinese, ASCII, digits, punctuation)
 * @param {number} strokeWidth - Stroke thickness in UPM units (56 = Regular, 92 = Bold)
 * @returns {Uint8Array} Valid .ttf binary bytes (copied out of Wasm memory)
 */
export function buildSubsetTtf(text, strokeWidth = 56.0) {
  if (!wasmExports) {
    throw new Error("TinyCJK is not initialized. Call initTinyCjk() first.");
  }
  const utf8 = encoder.encode(text || "");
  const ptr = wasmExports.alloc(utf8.length);
  if (utf8.length > 0) {
    new Uint8Array(wasmExports.memory.buffer, ptr, utf8.length).set(utf8);
  }
  const len = wasmExports.build_subset_ttf(ptr, utf8.length, strokeWidth);
  wasmExports.dealloc(ptr, utf8.length);

  if (len <= 0) {
    throw new Error(`TinyCJK build_subset_ttf failed with code ${len}`);
  }
  const outPtr = wasmExports.get_ttf_ptr();
  const outLen = wasmExports.get_ttf_len();
  // Return an independent copy so subsequent calls cannot overwrite it
  return new Uint8Array(wasmExports.memory.buffer, outPtr, outLen).slice();
}

export function isTinyCjkReady() {
  return wasmExports !== null;
}

// Expose global bridge for Kotlin/Wasm (Compose wasmJs) interop
if (typeof globalThis !== "undefined") {
  globalThis.TinyCjk = {
    init: initTinyCjk,
    buildSubsetTtf,
    isReady: isTinyCjkReady,
  };
}
