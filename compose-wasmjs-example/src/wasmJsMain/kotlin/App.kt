import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

private const val WASM_URL = "./tinycjk.wasm"
private const val MODEL_SC = "./tiny_cjk_model.gz"
private const val MODEL_JP = "./tiny_cjk_model_jp.gz"
private const val MODEL_CJK = "./tiny_cjk_model_cjk.gz"

private data class PreviewModel(
    val url: String,
    val name: (UiStrings) -> String,
    val desc: (UiStrings) -> String,
)

private val PREVIEW_MODELS = listOf(
    PreviewModel(MODEL_SC, { it.modelSc }, { it.modelScDesc }),
    PreviewModel(MODEL_JP, { it.modelJp }, { it.modelJpDesc }),
    PreviewModel(MODEL_CJK, { it.modelCjk }, { it.modelCjkDesc }),
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun App() {
    var uiLanguage by remember { mutableStateOf(detectUiLanguage()) }
    val strings = uiStrings(uiLanguage)

    var isReady by remember { mutableStateOf(false) }
    var initInfo by remember { mutableStateOf(strings.loading) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    var previewModelUrl by remember { mutableStateOf(MODEL_CJK) }
    var loadedGlyphCount by remember { mutableStateOf(0) }
    var lastModelLoadMs by remember { mutableStateOf(0.0) }

    var text by remember { mutableStateOf(PRESET_MIXED) }
    var strokeWidth by remember { mutableStateOf(56f) }
    val strokeWidthInt = strokeWidth.roundToInt()

    var uiFontFamily by remember { mutableStateOf<FontFamily>(FontFamily.Default) }
    var fontResult by remember { mutableStateOf<SubsetFontResult?>(null) }

    LaunchedEffect(Unit) {
        try {
            val t0 = performanceNow()
            val count = TinyCjkFont.init(WASM_URL, MODEL_CJK)
            val dt = ((performanceNow() - t0) * 10.0).roundToInt() / 10.0
            uiFontFamily = TinyCjkFont.buildFontFamily(allUiChromeChars() + text, 56f).fontFamily
            loadedGlyphCount = count
            lastModelLoadMs = dt
            initInfo = uiStrings(uiLanguage).loadedMessage(count, dt)
            isReady = true
        } catch (e: Throwable) {
            errorMsg = uiStrings(uiLanguage).loadFailedMessage(e.message)
        }
    }

    LaunchedEffect(isReady, previewModelUrl, text, strokeWidthInt, uiLanguage) {
        if (!isReady) return@LaunchedEffect
        val copy = uiStrings(uiLanguage)
        try {
            // Keep chrome labels on the merged SC+TC+JP model so language/model
            // switches never turn UI text into missing-glyph boxes.
            TinyCjkFont.loadModel(MODEL_CJK)
            uiFontFamily = TinyCjkFont.buildFontFamily(allUiChromeChars() + text, 56f).fontFamily

            val previewLoad = TinyCjkFont.loadModel(previewModelUrl)
            loadedGlyphCount = previewLoad.glyphCount
            lastModelLoadMs = ((previewLoad.elapsedMs * 10.0).roundToInt() / 10.0)
            fontResult = TinyCjkFont.buildFontFamily(text, strokeWidthInt.toFloat())
            initInfo = copy.loadedMessage(previewLoad.glyphCount, lastModelLoadMs)
            errorMsg = null
        } catch (e: Throwable) {
            errorMsg = copy.generateFailedMessage(e.message)
        }
    }

    val activeFontFamily = fontResult?.fontFamily ?: uiFontFamily
    val activeWeight = if (strokeWidthInt >= 74) FontWeight.Bold else FontWeight.Normal

    MaterialTheme {
        CompositionLocalProvider(
            LocalTextStyle provides LocalTextStyle.current.copy(fontFamily = uiFontFamily)
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(Color.White)
                    .verticalScroll(rememberScrollState())
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = strings.title,
                        fontSize = 24.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }

                Text(strings.languageLabel, fontSize = 13.sp, color = Color(0xFF57606A))
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    UiLanguage.entries.forEach { lang ->
                        FilterChip(
                            selected = uiLanguage == lang,
                            onClick = { uiLanguage = lang },
                            label = { Text(lang.nativeName, fontFamily = uiFontFamily) },
                        )
                    }
                }

                Text(
                    text = errorMsg ?: initInfo,
                    fontSize = 13.sp,
                    color = if (errorMsg != null) Color(0xFFB00020) else Color(0xFF57606A),
                )

                Text(strings.modelSection, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    PREVIEW_MODELS.forEach { model ->
                        FilterChip(
                            selected = previewModelUrl == model.url,
                            onClick = { previewModelUrl = model.url },
                            enabled = isReady,
                            label = {
                                Text(
                                    "${model.name(strings)}  ${model.desc(strings)}",
                                    fontFamily = uiFontFamily,
                                )
                            },
                        )
                    }
                }
                Text(
                    text = strings.previewModelHint,
                    fontSize = 12.sp,
                    color = Color(0xFF57606A),
                )

                Text(strings.presetSection, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(onClick = { text = PRESET_SC }, enabled = isReady) {
                        Text(strings.presetSc, fontFamily = uiFontFamily)
                    }
                    OutlinedButton(onClick = { text = PRESET_TC }, enabled = isReady) {
                        Text(strings.presetTc, fontFamily = uiFontFamily)
                    }
                    OutlinedButton(onClick = { text = PRESET_JP }, enabled = isReady) {
                        Text(strings.presetJp, fontFamily = uiFontFamily)
                    }
                    OutlinedButton(onClick = { text = PRESET_MIXED }, enabled = isReady) {
                        Text(strings.presetMixed, fontFamily = uiFontFamily)
                    }
                }

                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    textStyle = TextStyle(fontFamily = uiFontFamily, fontSize = 16.sp),
                    label = { Text(strings.inputLabel, fontFamily = uiFontFamily) },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 110.dp),
                )

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("${strings.strokeWidth}: $strokeWidthInt", fontSize = 14.sp)
                    Slider(
                        value = strokeWidth,
                        onValueChange = { strokeWidth = it },
                        valueRange = 36f..100f,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(onClick = { strokeWidth = 56f }) {
                        Text(strings.regular, fontFamily = uiFontFamily)
                    }
                    OutlinedButton(onClick = { strokeWidth = 92f }) {
                        Text(strings.bold, fontFamily = uiFontFamily)
                    }
                }

                fontResult?.let { res ->
                    val kb = ((res.ttfByteCount / 1024.0) * 10.0).roundToInt() / 10.0
                    val ms = (res.elapsedMs * 100.0).roundToInt() / 100.0
                    val cacheTag = if (res.fromCache) " (${strings.cacheHit})" else ""
                    Text(
                        text = "${strings.uniqueChars}: ${res.uniqueCharCount} | ${strings.genTime}: ${ms} ms${cacheTag} | ${strings.subsetTtf}: ${kb} KB",
                        fontSize = 13.sp,
                        color = Color(0xFF0969DA),
                    )
                }

                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .border(1.dp, Color(0xFFD0D7DE), RoundedCornerShape(10.dp))
                        .background(Color(0xFFFAFBFC), RoundedCornerShape(10.dp))
                        .padding(20.dp),
                ) {
                    Text(
                        text = text.ifEmpty { strings.previewPlaceholder },
                        fontFamily = activeFontFamily,
                        fontWeight = activeWeight,
                        fontSize = 36.sp,
                        lineHeight = 52.sp,
                        color = Color(0xFF1F2328),
                    )
                }
            }
        }
    }
}
