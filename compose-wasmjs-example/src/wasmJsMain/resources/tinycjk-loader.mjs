/**
 * TinyCJK Wasm Loader (Browser & Compose wasmJs)
 * - Instantiates tinycjk.wasm once
 * - Decompresses model .gz files with native DecompressionStream('gzip')
 * - Caches decompressed model bytes per URL so runtime switching is cheap
 * - Exposes initTinyCjk / loadModel / buildSubsetTtf
 */

let wasmExports = null;
let wasmLoadPromise = null;
let loadedCharCount = 0;
let currentModelUrl = null;
let lastLoadElapsedMs = 0;
let lastLoadFromCache = false;
let switchChain = Promise.resolve();
const modelCache = new Map();
const encoder = new TextEncoder();

async function gunzip(arrayBuffer) {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("This browser does not support native DecompressionStream('gzip').");
  }
  const stream = new Blob([arrayBuffer]).stream().pipeThrough(new DecompressionStream("gzip"));
  const resp = new Response(stream);
  return new Uint8Array(await resp.arrayBuffer());
}

function enqueue(task) {
  const next = switchChain.then(task, task);
  switchChain = next.catch(() => {});
  return next;
}

async function ensureWasm(wasmUrl = "./tinycjk.wasm") {
  if (wasmExports) return wasmExports;
  if (wasmLoadPromise) return wasmLoadPromise;

  wasmLoadPromise = (async () => {
    const wasmResp = await fetch(wasmUrl);
    if (!wasmResp.ok) throw new Error(`Failed to fetch ${wasmUrl}: ${wasmResp.status}`);
    const wasmBuf = await wasmResp.arrayBuffer();
    const { instance } = await WebAssembly.instantiate(wasmBuf, {});
    wasmExports = instance.exports;
    return wasmExports;
  })();

  try {
    return await wasmLoadPromise;
  } catch (err) {
    wasmLoadPromise = null;
    throw err;
  }
}

async function loadModelBytes(modelUrl) {
  const cached = modelCache.get(modelUrl);
  if (cached) return { bytes: cached, fromCache: true };

  const modelResp = await fetch(modelUrl);
  if (!modelResp.ok) throw new Error(`Failed to fetch ${modelUrl}: ${modelResp.status}`);
  const modelRaw = await gunzip(await modelResp.arrayBuffer());
  modelCache.set(modelUrl, modelRaw);
  return { bytes: modelRaw, fromCache: false };
}

function applyModelBytes(modelRaw) {
  const exp = wasmExports;
  const ptr = exp.alloc(modelRaw.length);
  new Uint8Array(exp.memory.buffer, ptr, modelRaw.length).set(modelRaw);
  const count = exp.init_model(ptr, modelRaw.length);
  exp.dealloc(ptr, modelRaw.length);
  if (count <= 0) {
    throw new Error(`TinyCJK init_model failed with code ${count}`);
  }
  return count;
}

/**
 * Switch the active outline model. Reuses the instantiated Wasm module and
 * cached decompressed bytes. Returns glyph count and load latency.
 * @param {string} modelUrl
 * @returns {Promise<{count: number, elapsedMs: number, fromCache: boolean, modelUrl: string}>}
 */
export async function loadModel(modelUrl = "./tiny_cjk_model.gz") {
  return enqueue(async () => {
    if (!wasmExports) {
      throw new Error("TinyCJK Wasm is not initialized. Call initTinyCjk() first.");
    }
    const t0 = performance.now();
    const { bytes, fromCache } = await loadModelBytes(modelUrl);
    const count = applyModelBytes(bytes);
    loadedCharCount = count;
    currentModelUrl = modelUrl;
    lastLoadFromCache = fromCache;
    lastLoadElapsedMs = performance.now() - t0;
    return {
      count,
      elapsedMs: lastLoadElapsedMs,
      fromCache,
      modelUrl,
    };
  });
}

/**
 * Load tinycjk.wasm (once) and initialize the selected gzipped model.
 * Safe to call again with a different modelUrl to switch models at runtime.
 * @param {string} wasmUrl
 * @param {string} modelUrl
 * @returns {Promise<number>} Number of loaded glyphs
 */
export async function initTinyCjk(wasmUrl = "./tinycjk.wasm", modelUrl = "./tiny_cjk_model.gz") {
  await ensureWasm(wasmUrl);
  const result = await loadModel(modelUrl);
  return result.count;
}

/**
 * Build a minimal TrueType (.ttf) subset font for the unique characters in `text`.
 * @param {string} text
 * @param {number} strokeWidth
 * @returns {Uint8Array}
 */
export function buildSubsetTtf(text, strokeWidth = 56.0) {
  if (!wasmExports || !currentModelUrl) {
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
  return new Uint8Array(wasmExports.memory.buffer, outPtr, outLen).slice();
}

export function isTinyCjkReady() {
  return wasmExports !== null && currentModelUrl !== null;
}

export function getLoadedCharCount() {
  return loadedCharCount;
}

export function getCurrentModelUrl() {
  return currentModelUrl;
}

export function getLastLoadElapsedMs() {
  return lastLoadElapsedMs;
}

export function getLastLoadFromCache() {
  return lastLoadFromCache;
}

if (typeof globalThis !== "undefined") {
  globalThis.TinyCjk = {
    init: initTinyCjk,
    loadModel,
    buildSubsetTtf,
    isReady: isTinyCjkReady,
    getLoadedCharCount,
    getCurrentModelUrl,
    getLastLoadElapsedMs,
    getLastLoadFromCache,
  };
}
