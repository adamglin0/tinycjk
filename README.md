# TinyCJK v3 · Noto Sans SC Wasm

TinyCJK v3 在浏览器里按需生成 **Noto Sans CJK SC** TrueType 子集字体。字形是从 Noto Sans CJK SC 提取的真实二次贝塞尔轮廓（TrueType `glyf`）。页面只需下载 **38.6 KiB** 的 `tinycjk.wasm`（gzip **17.8 KiB**）和 **765.6 KiB** 的 `tiny_cjk_model.gz`，合计约 **783 KiB** gzipped，即可为覆盖范围内的中文文本现场拼出可下载的 `.ttf`。

**Live demo / 在线演示:** [https://adamglin0.github.io/tinycjk/](https://adamglin0.github.io/tinycjk/)

GitHub Pages 当前发布的是 Compose Multiplatform `wasmJs` 示例（[`compose-wasmjs-example/`](compose-wasmjs-example/)）。仓库中的 [`site/`](site/) 仍保留为轻量的纯 HTML + JS 演示。

在演示页可以输入中文、调节 Regular / Bold 粗细、查看生成耗时与子集 TTF 大小。资源路径均为相对路径（`./tinycjk.wasm`、`./tiny_cjk_model.gz`、`./tinycjk-loader.mjs`），因此 GitHub Pages 的 `/tinycjk/` 子路径可以直接工作。

## Coverage

模型共 **7,062** 个字形：

- 全部 **6,763** 个 GB2312 Level-1 + Level-2 汉字
- **95** 个 ASCII 字符
- **64** 个 CJK 标点 / 符号
- **140** 个高频现代用字与常用繁体字

`init_model` 成功时返回 `7062`。

## Size and performance

| Asset | Size | Role |
| --- | --- | --- |
| `tinycjk.wasm` | 38.6 KiB (gzip 17.8 KiB) | Rust Wasm runtime: TCJ3 outline decode + TTF packing |
| `tiny_cjk_model.gz` | 765.6 KiB | TinyCJK v3 Noto Sans CJK SC outline model (`TCJ3`) |
| `tinycjk-loader.mjs` | 3.6 KiB | ES module loader (`DecompressionStream` + Wasm C ABI) |

The runtime exports a small C ABI with no host imports: `alloc`, `dealloc`, `init_model`, `build_subset_ttf`, `get_ttf_ptr`, `get_ttf_len`.

Node.js subset generation (warm, after `init_model`):

| Subset | Latency |
| --- | --- |
| 50-character subset | 0.22 ms |
| 500-character subset | 1.72 ms |

The demo page reports live browser latency and TTF size.

Stroke width uses **56 = Regular** and **92 = Bold**. Values above 62 apply a synthetic outward contour offset; `>= 74` marks the generated TTF as Bold.

## Architecture

1. `tiny_cjk_model.gz` decompresses to a `TCJ3` blob: sorted code points, advances, contour metadata, and quantized quadratic outline points (on-curve / off-curve flags).
2. `tinycjk.wasm` decodes those outlines, optionally emboldens them, and packs a TrueType font (`00 01 00 00`) with `cmap` format 4 + 12, `glyf`/`loca`, and Regular/Bold name tables.
3. The browser loader gunzips the model with native `DecompressionStream('gzip')`, instantiates the Wasm module, and returns subset TTF bytes for `FontFace`.

The model stores genuine Noto Sans CJK SC quadratic Bézier outlines, so each generated TTF carries the source typeface contours.

## License and attribution

Glyph outlines are derived from **Noto Sans CJK SC**, Copyright 2014–2021 Adobe, licensed under the [SIL Open Font License, Version 1.1](https://openfontlicense.org/). This project redistributes a subset of those outlines for on-demand TTF generation. See the [Noto CJK repository](https://github.com/notofonts/noto-cjk) for the upstream font and OFL text.

## Repository layout

```text
site/                         Lightweight plain HTML + JS demo
  index.html
  tinycjk.wasm
  tiny_cjk_model.gz
  tinycjk-loader.mjs
  .nojekyll
wasm-src/                     Rust source for tinycjk.wasm (v3)
compose-wasmjs-example/       Compose Multiplatform wasmJs sample (GitHub Pages)
.github/workflows/pages.yml   Build and deploy compose-wasmjs-example/ to GitHub Pages
```

GitHub Pages is published from the official Actions workflow (`configure-pages` with `enablement: true`, `upload-pages-artifact`, `deploy-pages`). On push to `main`, the workflow builds `compose-wasmjs-example/` with `./gradlew :wasmJsBrowserDistribution` and publishes `build/dist/wasmJs/productionExecutable/` to [https://adamglin0.github.io/tinycjk/](https://adamglin0.github.io/tinycjk/). `site/` remains in the repository as the lightweight plain HTML + JS demo.

### Local preview

Compose Multiplatform `wasmJs` sample (same app as the live GitHub Pages demo):

```bash
cd compose-wasmjs-example
./gradlew :wasmJsBrowserDevelopmentRun
```

Production bundle, including the GitHub Pages `/tinycjk/` subpath:

```bash
cd compose-wasmjs-example
./gradlew :wasmJsBrowserDistribution
mkdir -p /tmp/pages-root/tinycjk
cp -a build/dist/wasmJs/productionExecutable/. /tmp/pages-root/tinycjk/
python3 -m http.server 8080 --directory /tmp/pages-root
# open http://localhost:8080/tinycjk/
```

Lightweight plain HTML + JS demo in `site/`:

```bash
python3 -m http.server 8080 --directory site
# open http://localhost:8080/
```

To simulate the GitHub Pages subpath for `site/`:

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

The sample project in [`compose-wasmjs-example/`](compose-wasmjs-example/) loads TinyCJK once, then builds a Compose `FontFamily` from the generated subset TTF bytes. It is set up for Kotlin 2.5.0 and Compose Multiplatform 1.13.0. The live GitHub Pages demo at [https://adamglin0.github.io/tinycjk/](https://adamglin0.github.io/tinycjk/) serves this Compose `wasmJs` example.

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
./gradlew :wasmJsBrowserDevelopmentRun
```

See [`compose-wasmjs-example/README.md`](compose-wasmjs-example/README.md) for the full sample notes and Wasm export list.
