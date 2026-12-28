# TinyCJK-Heiti Compose Multiplatform (wasmJs) 示例

这个项目演示如何在 **Compose Multiplatform (`wasmJs`)** 中，仅下载 **~38 KB (gzip) 的 `tinycjk.wasm` + 271 KB 的 `tiny_cjk_model.gz`**，在浏览器端毫秒级按需拼装真实 TrueType (`.ttf`) 子集字体，并直接喂给 Compose 的 `FontFamily(Font(identity, data))` 渲染中文，彻底避开十几 MB 中文字体下载。

## 目录结构

```text
compose-wasmjs-example/
├── build.gradle.kts
├── settings.gradle.kts
├── gradle.properties
└── src/wasmJsMain/
    ├── kotlin/
    │   ├── TinyCjkFont.kt      # Kotlin/Wasm 互操作封装 + 缓存 + FontFamily 构建
    │   ├── App.kt              # 完整演示页（输入框 + 粗细滑块 + 实时耗时统计 + 预览）
    │   └── Main.kt             # ComposeViewport 入口
    └── resources/
        ├── index.html          # 引入 tinycjk-loader.mjs 与 Compose 应用脚本
        ├── tinycjk-loader.mjs  # Wasm 加载 + 浏览器原生 DecompressionStream('gzip') 解压
        ├── tinycjk.wasm        # 独立黑体拼字与 TTF 打包 Wasm (~96.6 KiB, gzip ~38 KiB)
        └── tiny_cjk_model.gz   # 9,574 汉字结构与权重模型 (271.6 KiB)
```

## 快速运行

在项目根目录（需要 JDK 17+ 与 Gradle / Gradle Wrapper）：

```bash
gradle wasmJsBrowserDevelopmentRun
```

或用任意静态服务器直接体验纯浏览器 Demo（无需 Gradle，仓库 `site/` 目录）：

```bash
python3 -m http.server 8080 --directory ../site
# 打开 http://localhost:8080/
```

在线演示：https://adamglin0.github.io/tinycjk/

## 集成到你自己的 Compose `wasmJs` 项目

1. 将 `tinycjk.wasm`、`tiny_cjk_model.gz` 和 `tinycjk-loader.mjs` 复制到 `src/wasmJsMain/resources/`。
2. 在你的 `index.html` 的 `<head>` 中加入：
   ```html
   <script type="module" src="./tinycjk-loader.mjs"></script>
   ```
3. 将 `TinyCjkFont.kt` 复制到你的 `wasmJsMain` 源码目录，在应用启动时调用 `TinyCjkFont.init()`，需要渲染中文时调用 `TinyCjkFont.buildFontFamily(text, strokeWidth = 56f)` 即可。

## Wasm C-ABI 导出函数

如果你希望自己封装 JS/Kotlin 胶水层，`tinycjk.wasm` 导出以下 6 个函数（零外部导入）：

- `alloc(len: usize) -> *mut u8`
- `dealloc(ptr: *mut u8, len: usize)`
- `init_model(ptr: *const u8, len: usize) -> i32`（传入解压后的模型字节，返回加载字数 9574，失败返回负数）
- `build_subset_ttf(utf8_ptr: *const u8, utf8_len: usize, stroke_width: f32) -> i32`（返回生成的 TTF 字节数）
- `get_ttf_ptr() -> *const u8`
- `get_ttf_len() -> usize`
