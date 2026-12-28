import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.roundToInt

private const val UI_CHROME_CHARS =
    "正在加载与模型已个汉字耗时失败输入任意中文实时生成子集笔画粗细唯一字符缓存命中请在上方"

@Composable
fun App() {
    var isReady by remember { mutableStateOf(false) }
    var initInfo by remember { mutableStateOf("正在加载 tinycjk.wasm 与 766 KB 模型...") }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    var text by remember {
        mutableStateOf(
            "你好世界！这是 TinyCJK 黑体 Compose WasmJs 动态子集字体示例。\n" +
                "为着团困固国问赢林休好明 2026"
        )
    }
    var strokeWidth by remember { mutableStateOf(56f) }
    val strokeWidthInt = strokeWidth.roundToInt()

    var uiFontFamily by remember { mutableStateOf<FontFamily>(FontFamily.Default) }
    var fontResult by remember { mutableStateOf<SubsetFontResult?>(null) }

    // 1. Initialize Wasm + gzipped model once, then build a small Regular font for UI labels
    LaunchedEffect(Unit) {
        try {
            val t0 = performanceNow()
            val count = TinyCjkFont.init("./tinycjk.wasm", "./tiny_cjk_model.gz")
            val dt = ((performanceNow() - t0) * 10.0).roundToInt() / 10.0
            uiFontFamily = TinyCjkFont.buildFontFamily(UI_CHROME_CHARS + text, 56f).fontFamily
            initInfo = "已加载 $count 个汉字模型（耗时 ${dt} ms）"
            isReady = true
        } catch (e: Throwable) {
            errorMsg = "加载失败: ${e.message}"
        }
    }

    // 2. Rebuild subset FontFamily whenever text or integer strokeWidth changes
    LaunchedEffect(isReady, text, strokeWidthInt) {
        if (!isReady) return@LaunchedEffect
        try {
            fontResult = TinyCjkFont.buildFontFamily(text, strokeWidthInt.toFloat())
            uiFontFamily = TinyCjkFont.buildFontFamily(UI_CHROME_CHARS + text, 56f).fontFamily
            errorMsg = null
        } catch (e: Throwable) {
            errorMsg = "生成子集字体失败: ${e.message}"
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
                Text(
                    text = "TinyCJK-Heiti × Compose WasmJs",
                    fontSize = 24.sp,
                    fontWeight = FontWeight.Bold,
                )

                Text(
                    text = errorMsg ?: initInfo,
                    fontSize = 13.sp,
                    color = if (errorMsg != null) Color(0xFFB00020) else Color(0xFF57606A),
                )

                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    textStyle = TextStyle(fontFamily = uiFontFamily, fontSize = 16.sp),
                    label = { Text("输入任意中文（实时生成子集 TTF）", fontFamily = uiFontFamily) },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 110.dp),
                )

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("笔画粗细: $strokeWidthInt", fontSize = 14.sp)
                    Slider(
                        value = strokeWidth,
                        onValueChange = { strokeWidth = it },
                        valueRange = 36f..100f,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(onClick = { strokeWidth = 56f }) { Text("Regular") }
                    OutlinedButton(onClick = { strokeWidth = 92f }) { Text("Bold") }
                }

                fontResult?.let { res ->
                    val kb = ((res.ttfByteCount / 1024.0) * 10.0).roundToInt() / 10.0
                    val ms = (res.elapsedMs * 100.0).roundToInt() / 100.0
                    val cacheTag = if (res.fromCache) " (缓存命中)" else ""
                    Text(
                        text = "唯一字符: ${res.uniqueCharCount} | 生成耗时: ${ms} ms${cacheTag} | 子集 TTF: ${kb} KB",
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
                        text = text.ifEmpty { "请在上方输入中文..." },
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
