# TinyCJK v3 Compose Multiplatform (wasmJs) 示例

这个项目演示如何在 **Compose Multiplatform (`wasmJs`)** 中，仅下载 **38.6 KiB 的 `tinycjk.wasm`（gzip 17.8 KiB）+ 765.6 KiB 的 `tiny_cjk_model.gz`**，在浏览器端毫秒级按需拼装真实 TrueType (`.ttf`) 子集字体，并直接喂给 Compose 的 `FontFamily(Font(identity, data))` 渲染中文。模型覆盖 **7,062** 个 Noto Sans CJK SC 真实二次贝塞尔字形（全部 6,763 个 GB2312 汉字、ASCII、CJK 标点，以及 140 个常用现代 / 繁体字）。

已按 **Kotlin 2.5.0 + Compose Multiplatform 1.13.0 + Gradle 9.8.1** 实测通过 `wasmJsBrowserDistribution` 构建，并内置 Gradle Wrapper（`./gradlew`）。

字形轮廓来自 Noto Sans CJK SC，以 SIL Open Font License 1.1 授权。

## 目录结构

```text
compose-wasmjs-example/
├── build.gradle.kts
├── settings.gradle.kts
├── gradle.properties
├── gradlew / gradlew.bat
├── gradle/wrapper/
└── src/wasmJsMain/
    ├── kotlin/
    │   ├── TinyCjkFont.kt      # Kotlin/Wasm 标准 js() 互操作封装 + 缓存 + FontFamily 构建
    │   ├── App.kt              # 完整演示页（输入框 + 粗细滑块 + 实时耗时统计 + 预览，全页无豆腐块）
    │   └── Main.kt             # ComposeViewport 入口
    └── resources/
        ├── index.html          # 引入 tinycjk-loader.mjs 与 Compose 应用脚本
        ├── tinycjk-loader.mjs  # Wasm 加载 + 浏览器原生 DecompressionStream('gzip') 解压
        ├── tinycjk.wasm        # Noto Sans SC 轮廓解码与 TTF 打包 Wasm (38.6 KiB, gzip 17.8 KiB)
        └── tiny_cjk_model.gz   # 7,062 字 Noto Sans CJK SC 轮廓模型 (765.6 KiB)
```

## 快速运行

在项目根目录（需要 JDK 17+）：

```bash
./gradlew :wasmJsBrowserDevelopmentRun
```

打包生产静态站点：

```bash
./gradlew :wasmJsBrowserDistribution
# 产物位于 build/dist/wasmJs/productionExecutable/
```

## 集成到你自己的 Compose `wasmJs` 项目

1. 将 `tinycjk.wasm`、`tiny_cjk_model.gz` 和 `tinycjk-loader.mjs` 复制到 `src/wasmJsMain/resources/`。
2. 将 `TinyCjkFont.kt` 复制到你的 `wasmJsMain` 源码目录（采用标准 `js(...)` 语法，不依赖已移除的 `@JsFun`，并自带 `import('./tinycjk-loader.mjs')` 兜底，无需担心 `index.html` 加载竞态）。
3. 在应用启动时调用 `TinyCjkFont.init()`，需要渲染中文时调用 `TinyCjkFont.buildFontFamily(text, strokeWidth = 56f)` 即可。

## Wasm C-ABI 导出函数

如果你希望自己封装 JS/Kotlin 胶水层，`tinycjk.wasm` 导出以下 6 个函数（零外部导入）：

- `alloc(len: usize) -> *mut u8`
- `dealloc(ptr: *mut u8, len: usize)`
- `init_model(ptr: *const u8, len: usize) -> i32`（传入解压后的模型字节，返回加载字数 7062，失败返回负数）
- `build_subset_ttf(utf8_ptr: *const u8, utf8_len: usize, stroke_width: f32) -> i32`（返回生成的 TTF 字节数）
- `get_ttf_ptr() -> *const u8`
- `get_ttf_len() -> usize`
