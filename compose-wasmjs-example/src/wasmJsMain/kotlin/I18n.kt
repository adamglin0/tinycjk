enum class UiLanguage(val tag: String, val nativeName: String) {
    ZhHans("zh-Hans", "简体中文"),
    ZhHant("zh-Hant", "繁體中文"),
    Ja("ja", "日本語"),
    En("en", "English"),
}

data class UiStrings(
    val title: String,
    val languageLabel: String,
    val loading: String,
    val loaded: String,
    val loadFailed: String,
    val generateFailed: String,
    val modelSection: String,
    val modelSc: String,
    val modelJp: String,
    val modelCjk: String,
    val modelScDesc: String,
    val modelJpDesc: String,
    val modelCjkDesc: String,
    val previewModelHint: String,
    val presetSection: String,
    val presetSc: String,
    val presetTc: String,
    val presetJp: String,
    val presetMixed: String,
    val inputLabel: String,
    val strokeWidth: String,
    val regular: String,
    val bold: String,
    val uniqueChars: String,
    val genTime: String,
    val cacheHit: String,
    val subsetTtf: String,
    val previewPlaceholder: String,
    val glyphsUnit: String,
)

fun detectUiLanguage(raw: String = navigatorLanguage()): UiLanguage {
    val lang = raw.trim().lowercase()
    return when {
        lang.startsWith("ja") -> UiLanguage.Ja
        lang.startsWith("zh-hant") || lang.startsWith("zh-tw") ||
            lang.startsWith("zh-hk") || lang.startsWith("zh-mo") -> UiLanguage.ZhHant
        lang.startsWith("zh") -> UiLanguage.ZhHans
        lang.startsWith("en") -> UiLanguage.En
        else -> UiLanguage.ZhHans
    }
}

fun uiStrings(language: UiLanguage): UiStrings = when (language) {
    UiLanguage.ZhHans -> UiStrings(
        title = "TinyCJK × Compose WasmJs",
        languageLabel = "界面语言",
        loading = "正在加载 tinycjk.wasm 与字形模型…",
        loaded = "已加载 %COUNT% 个字形（耗时 %MS% ms）",
        loadFailed = "加载失败: %MSG%",
        generateFailed = "生成子集字体失败: %MSG%",
        modelSection = "预览模型",
        modelSc = "Noto Sans SC",
        modelJp = "Noto Sans JP",
        modelCjk = "Noto Sans SC+TC+JP",
        modelScDesc = "766 KiB · 7,062 字形",
        modelJpDesc = "750 KiB · 6,912 字形",
        modelCjkDesc = "1.21 MiB · 10,867 字形",
        previewModelHint = "预览卡片使用当前所选模型生成子集字体，便于对比覆盖范围与字形风格。界面文字始终使用合并模型，避免切换后出现缺字。",
        presetSection = "示例文本",
        presetSc = "简体中文",
        presetTc = "繁體中文",
        presetJp = "日本語",
        presetMixed = "简繁日混排",
        inputLabel = "输入任意中文或日文（实时生成子集 TTF）",
        strokeWidth = "笔画粗细",
        regular = "常规",
        bold = "粗体",
        uniqueChars = "唯一字符",
        genTime = "生成耗时",
        cacheHit = "缓存命中",
        subsetTtf = "子集 TTF",
        previewPlaceholder = "请在上方输入文本…",
        glyphsUnit = "字形",
    )
    UiLanguage.ZhHant -> UiStrings(
        title = "TinyCJK × Compose WasmJs",
        languageLabel = "介面語言",
        loading = "正在載入 tinycjk.wasm 與字形模型…",
        loaded = "已載入 %COUNT% 個字形（耗時 %MS% ms）",
        loadFailed = "載入失敗: %MSG%",
        generateFailed = "產生子集字型失敗: %MSG%",
        modelSection = "預覽模型",
        modelSc = "Noto Sans SC",
        modelJp = "Noto Sans JP",
        modelCjk = "Noto Sans SC+TC+JP",
        modelScDesc = "766 KiB · 7,062 字形",
        modelJpDesc = "750 KiB · 6,912 字形",
        modelCjkDesc = "1.21 MiB · 10,867 字形",
        previewModelHint = "預覽卡片使用目前所選模型產生子集字型，方便比較涵蓋範圍與字形風格。介面文字始終使用合併模型，避免切換後出現缺字。",
        presetSection = "範例文字",
        presetSc = "简体中文",
        presetTc = "繁體中文",
        presetJp = "日本語",
        presetMixed = "簡繁日混排",
        inputLabel = "輸入任意中文或日文（即時產生子集 TTF）",
        strokeWidth = "筆畫粗細",
        regular = "標準",
        bold = "粗體",
        uniqueChars = "唯一字元",
        genTime = "產生耗時",
        cacheHit = "快取命中",
        subsetTtf = "子集 TTF",
        previewPlaceholder = "請在上方輸入文字…",
        glyphsUnit = "字形",
    )
    UiLanguage.Ja -> UiStrings(
        title = "TinyCJK × Compose WasmJs",
        languageLabel = "表示言語",
        loading = "tinycjk.wasm と字形モデルを読み込み中…",
        loaded = "%COUNT% 字形を読み込みました（%MS% ms）",
        loadFailed = "読み込みに失敗しました: %MSG%",
        generateFailed = "サブセットフォントの生成に失敗しました: %MSG%",
        modelSection = "プレビューモデル",
        modelSc = "Noto Sans SC",
        modelJp = "Noto Sans JP",
        modelCjk = "Noto Sans SC+TC+JP",
        modelScDesc = "766 KiB · 7,062 字形",
        modelJpDesc = "750 KiB · 6,912 字形",
        modelCjkDesc = "1.21 MiB · 10,867 字形",
        previewModelHint = "プレビューカードは選択中モデルのサブセットフォントで描画し、収録範囲と字形の違いを確認できます。UI 文言は常に統合モデルを使うため、切り替え後も欠け字になりません。",
        presetSection = "サンプルテキスト",
        presetSc = "简体中文",
        presetTc = "繁體中文",
        presetJp = "日本語",
        presetMixed = "簡繁日混植",
        inputLabel = "中国語または日本語を入力（サブセット TTF を即時生成）",
        strokeWidth = "線の太さ",
        regular = "レギュラー",
        bold = "ボールド",
        uniqueChars = "ユニーク文字",
        genTime = "生成時間",
        cacheHit = "キャッシュヒット",
        subsetTtf = "サブセット TTF",
        previewPlaceholder = "上の欄にテキストを入力してください…",
        glyphsUnit = "字形",
    )
    UiLanguage.En -> UiStrings(
        title = "TinyCJK × Compose WasmJs",
        languageLabel = "Language",
        loading = "Loading tinycjk.wasm and the glyph model…",
        loaded = "Loaded %COUNT% glyphs in %MS% ms",
        loadFailed = "Load failed: %MSG%",
        generateFailed = "Subset font generation failed: %MSG%",
        modelSection = "Preview model",
        modelSc = "Noto Sans SC",
        modelJp = "Noto Sans JP",
        modelCjk = "Noto Sans SC+TC+JP",
        modelScDesc = "766 KiB · 7,062 glyphs",
        modelJpDesc = "750 KiB · 6,912 glyphs",
        modelCjkDesc = "1.21 MiB · 10,867 glyphs",
        previewModelHint = "The preview card uses the selected model so you can compare coverage and glyph style. UI labels stay on the merged model so switching preview models does not introduce missing glyphs.",
        presetSection = "Sample text",
        presetSc = "Simplified Chinese",
        presetTc = "Traditional Chinese",
        presetJp = "Japanese",
        presetMixed = "Mixed SC+TC+JP",
        inputLabel = "Enter Chinese or Japanese text (subset TTF updates live)",
        strokeWidth = "Stroke width",
        regular = "Regular",
        bold = "Bold",
        uniqueChars = "Unique characters",
        genTime = "Generation time",
        cacheHit = "cache hit",
        subsetTtf = "Subset TTF",
        previewPlaceholder = "Enter text above…",
        glyphsUnit = "glyphs",
    )
}

fun UiStrings.loadedMessage(count: Int, ms: Double): String =
    loaded.replace("%COUNT%", count.toString()).replace("%MS%", ms.toString())

fun UiStrings.loadFailedMessage(message: String?): String =
    loadFailed.replace("%MSG%", message ?: "")

fun UiStrings.generateFailedMessage(message: String?): String =
    generateFailed.replace("%MSG%", message ?: "")

const val PRESET_SC =
    "中文排版与字体渲染测试，天地玄黄宇宙洪荒。赢、餐、魔、露 Compose 2026。"
const val PRESET_TC =
    "繁體中文排版測試：臺灣、香港、國語、學習、電腦、網路與軟體字體設計。"
const val PRESET_JP =
    "日本語のフォント生成テスト。ひらがな・カタカナ、常用漢字「𠮟・塡・剝・頰」と半角ｶﾀｶﾅ。"
const val PRESET_MIXED =
    "简体：汉字字体渲染。繁體：漢字字體設計。日本語：漢字とひらがな・カタカナ。TinyCJK 2026"

fun allUiChromeChars(): String = buildString {
    UiLanguage.entries.forEach { lang ->
        val s = uiStrings(lang)
        append(s.title)
        append(s.languageLabel)
        append(s.loading)
        append(s.loaded)
        append(s.loadFailed)
        append(s.generateFailed)
        append(s.modelSection)
        append(s.modelSc)
        append(s.modelJp)
        append(s.modelCjk)
        append(s.modelScDesc)
        append(s.modelJpDesc)
        append(s.modelCjkDesc)
        append(s.previewModelHint)
        append(s.presetSection)
        append(s.presetSc)
        append(s.presetTc)
        append(s.presetJp)
        append(s.presetMixed)
        append(s.inputLabel)
        append(s.strokeWidth)
        append(s.regular)
        append(s.bold)
        append(s.uniqueChars)
        append(s.genTime)
        append(s.cacheHit)
        append(s.subsetTtf)
        append(s.previewPlaceholder)
        append(s.glyphsUnit)
        append(lang.nativeName)
    }
    append(PRESET_SC)
    append(PRESET_TC)
    append(PRESET_JP)
    append(PRESET_MIXED)
    append("0123456789.,·:+-|/()[] ")
}
