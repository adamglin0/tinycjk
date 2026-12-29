# TinyCJK v3 Compose Multiplatform (wasmJs) 示例

这个项目演示如何在 **Compose Multiplatform (`wasmJs`)** 中，下载 **38.6 KiB 的 `tinycjk.wasm`（gzip 17.8 KiB）** 以及可选的 Noto Sans CJK 轮廓模型，在浏览器端按需拼装真实 TrueType (`.ttf`) 子集字体，并直接喂给 Compose 的 `FontFamily(Font(identity, data))` 渲染中文与日文。

GitHub Pages 在线演示：[https://adamglin0.github.io/tinycjk/](https://adamglin0.github.io/tinycjk/)

已按 **Kotlin 2.5.0 + Compose Multiplatform 1.13.0 + Gradle 9.8.1** 实测通过 `wasmJsBrowserDistribution` 构建，并内置 Gradle Wrapper（`./gradlew`）。

字形轮廓来自 Noto Sans CJK SC / TC / JP，以 SIL Open Font License 1.1 授权。

## 模型

演示页默认加载合并模型 **Noto Sans SC+TC+JP**，因此简体中文、繁體中文和日本語界面与示例文本都可以立即显示。可在运行时切换模型；Wasm 模块只实例化一次，解压后的模型字节按 URL 缓存在内存中，切回已加载模型会很快。

| 选项 | 文件 | 大小 | 字形数 | 覆盖范围 |
| --- | --- | --- | --- | --- |
| Noto Sans SC | `tiny_cjk_model.gz` | 784,004 B / 765.6 KiB | 7,062 | ASCII、GB2312 L1+L2 汉字、CJK 标点、常用现代 / 繁体字 |
| Noto Sans JP | `tiny_cjk_model_jp.gz` | 768,476 B / 750.5 KiB | 6,912 | ASCII、JIS 第 1–3 行、平假名、片假名、半角片假名、JIS X 0208 L1+L2 汉字、常用汉字 |
| Noto Sans SC+TC+JP | `tiny_cjk_model_cjk.gz` | 1,266,239 B / 1.21 MiB | 10,867 | 全部 7,062 个 SC 字形 + 5,401 个 Big5 Level 1 TC 字形 + 完整 JP 集 + 台 / 港标点 |

预览卡片使用当前所选模型生成的子集 TTF，便于对比覆盖范围与字形风格。界面文字始终用合并模型构建，因此切到 SC-only 或 JP-only 时，中文 / 日文标签不会变成缺字方框。

## 多语言界面与示例文本

顶栏可切换 `简体中文` / `繁體中文` / `日本語` / `English`。首次打开时根据 `window.navigator.language` 自动选择，无法识别时回退到简体中文。

输入框上方提供一键示例：

- 简体中文 / SC
- 繁體中文 / TC
- 日本語 / JP
- 简繁日混排 / Mixed

点击后会替换输入内容并立即重新生成子集 TTF。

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
    │   ├── TinyCjkFont.kt      # Kotlin/Wasm 互操作：init / loadModel / FontFamily 构建
    │   ├── I18n.kt             # 四语言文案、语言检测、示例文本
    │   ├── App.kt              # 演示页：语言切换、模型选择、示例按钮、预览
    │   └── Main.kt             # ComposeViewport 入口
    └── resources/
        ├── index.html
        ├── tinycjk-loader.mjs  # Wasm 加载、模型切换、gzip 解压与字节缓存
        ├── tinycjk.wasm
        ├── tiny_cjk_model.gz       # Noto Sans SC，7,062 字形
        ├── tiny_cjk_model_jp.gz    # Noto Sans JP，6,912 字形
        └── tiny_cjk_model_cjk.gz   # Noto Sans SC+TC+JP，10,867 字形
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

资源路径均为相对路径（`./tinycjk.wasm`、`./tiny_cjk_model.gz`、`./tiny_cjk_model_jp.gz`、`./tiny_cjk_model_cjk.gz`、`./tinycjk-loader.mjs`），因此 GitHub Pages 的 `/tinycjk/` 子路径可以直接工作。

## 集成到你自己的 Compose `wasmJs` 项目

1. 将 `tinycjk.wasm`、所需的 `tiny_cjk_model*.gz` 和 `tinycjk-loader.mjs` 复制到 `src/wasmJsMain/resources/`。
2. 将 `TinyCjkFont.kt` 复制到你的 `wasmJsMain` 源码目录。
3. 启动时调用 `TinyCjkFont.init("./tinycjk.wasm", "./tiny_cjk_model_cjk.gz")`。之后可用 `TinyCjkFont.loadModel("./tiny_cjk_model_jp.gz")` 切换模型，再用 `TinyCjkFont.buildFontFamily(text, strokeWidth = 56f)` 生成 Compose `FontFamily`。

## Wasm C-ABI 导出函数

如果你希望自己封装 JS/Kotlin 胶水层，`tinycjk.wasm` 导出以下 6 个函数（零外部导入）：

- `alloc(len: usize) -> *mut u8`
- `dealloc(ptr: *mut u8, len: usize)`
- `init_model(ptr: *const u8, len: usize) -> i32`（传入解压后的模型字节，返回加载字数，失败返回负数；可重复调用以切换模型）
- `build_subset_ttf(utf8_ptr: *const u8, utf8_len: usize, stroke_width: f32) -> i32`（返回生成的 TTF 字节数）
- `get_ttf_ptr() -> *const u8`
- `get_ttf_len() -> usize`
