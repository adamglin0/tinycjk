# TinyCJK Heiti Wasm

TinyCJK v2 在浏览器里按需生成黑体 TrueType 子集字体。页面只需下载约 **38 KiB**（gzip）的 `tinycjk.wasm` 和 **271.6 KiB** 的 `tiny_cjk_model.gz`，即可为任意中文文本现场拼出可下载的 `.ttf`。

**Live demo / 在线演示:** [https://adamglin0.github.io/tinycjk/](https://adamglin0.github.io/tinycjk/)

在演示页可以输入任意中文、调节 Regular / Bold 笔画粗细、查看生成耗时与子集 TTF 大小，并下载当前子集字体。

## Size and performance

| Asset | Size | Role |
| --- | --- | --- |
| `tinycjk.wasm` | 96.6 KiB (gzip ~38 KiB) | Rust Wasm runtime: stroke assembly + TTF packing |
| `tiny_cjk_model.gz` | 271.6 KiB | TinyCJK v2 Heiti model (TCJK2) |
| `tinycjk-loader.mjs` | 3.6 KiB | ES module loader (`DecompressionStream` + Wasm C ABI) |

The runtime exports a small C ABI with no host imports: `alloc`, `dealloc`, `init_model`, `build_subset_ttf`, `get_ttf_ptr`, `get_ttf_len`. Subset generation is typically a few milliseconds in the browser; the demo page reports live latency and TTF size.

Stroke width is in UPM units: **56 = Regular**, **92 = Bold**.

## Repository layout

```text
site/                         GitHub Pages static demo
  index.html
  tinycjk.wasm
  tiny_cjk_model.gz
  tinycjk-loader.mjs
  .nojekyll
wasm-src/                     Rust source for tinycjk.wasm
compose-wasmjs-example/       Compose Multiplatform wasmJs sample
.github/workflows/pages.yml   Deploy site/ to GitHub Pages
```

GitHub Pages is published from the official Actions workflow (`configure-pages` with `enablement: true`, `upload-pages-artifact`, `deploy-pages`). Asset URLs in the demo are relative (`./tinycjk.wasm`, `./tiny_cjk_model.gz`, `./tinycjk-loader.mjs`) so they work under the `/tinycjk/` project path.

### Local preview

```bash
python3 -m http.server 8080 --directory site
# open http://localhost:8080/
```

To simulate the GitHub Pages subpath:

```bash
mkdir -p /tmp/pages-root/tinycjk
cp -a site/. /tmp/pages-root/tinycjk/
python3 -m http.server 8080 --directory /tmp/pages-root
# open http://localhost:8080/tinycjk/
```

### Rebuild the Wasm runtime

```bash
cd wasm-src
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
# output: target/wasm32-unknown-unknown/release/tinycjk_wasm.wasm
```

Copy the rebuilt `.wasm` over `site/tinycjk.wasm` and `compose-wasmjs-example/src/wasmJsMain/resources/tinycjk.wasm`.

## Compose Multiplatform `wasmJs` integration

The sample project in [`compose-wasmjs-example/`](compose-wasmjs-example/) loads TinyCJK once, then builds a Compose `FontFamily` from the generated subset TTF bytes.

1. Copy `tinycjk.wasm`, `tiny_cjk_model.gz`, and `tinycjk-loader.mjs` into `src/wasmJsMain/resources/`.
2. Load the ES module from your `index.html`:

   ```html
   <script type="module" src="./tinycjk-loader.mjs"></script>
   ```

   The loader also publishes `globalThis.TinyCjk` for Kotlin/Wasm interop.

3. Copy [`TinyCjkFont.kt`](compose-wasmjs-example/src/wasmJsMain/kotlin/TinyCjkFont.kt) into `wasmJsMain`.
4. Initialize at startup, then request a font family for the text you need to draw:

   ```kotlin
   TinyCjkFont.init("./tinycjk.wasm", "./tiny_cjk_model.gz")
   val result = TinyCjkFont.buildFontFamily(text, strokeWidth = 56f)
   // result.fontFamily can be passed to Compose Text / MaterialTheme
   ```

Run the sample (JDK 17+):

```bash
cd compose-wasmjs-example
gradle wasmJsBrowserDevelopmentRun
```

See [`compose-wasmjs-example/README.md`](compose-wasmjs-example/README.md) for the full sample notes and Wasm export list.
