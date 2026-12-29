@file:OptIn(ExperimentalWasmJsInterop::class)

import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.platform.Font
import kotlinx.coroutines.await
import org.khronos.webgl.Int8Array
import org.khronos.webgl.Uint8Array
import org.khronos.webgl.get
import kotlin.js.ExperimentalWasmJsInterop
import kotlin.js.JsNumber
import kotlin.js.Promise
import kotlin.math.roundToInt

private fun jsInitTinyCjk(wasmUrl: String, modelUrl: String): Promise<JsNumber> = js(
    """
    (globalThis.TinyCjk
        ? globalThis.TinyCjk.init(wasmUrl, modelUrl)
        : import('./tinycjk-loader.mjs').then(m => m.initTinyCjk(wasmUrl, modelUrl)))
    """
)

private fun jsLoadModel(modelUrl: String): Promise<JsNumber> = js(
    """
    (globalThis.TinyCjk
        ? globalThis.TinyCjk.loadModel(modelUrl).then(r => r.count)
        : import('./tinycjk-loader.mjs').then(m => m.loadModel(modelUrl)).then(r => r.count))
    """
)

private fun jsLastLoadElapsedMs(): Double =
    js("globalThis.TinyCjk && globalThis.TinyCjk.getLastLoadElapsedMs ? globalThis.TinyCjk.getLastLoadElapsedMs() : 0")

private fun jsLastLoadFromCache(): Boolean =
    js("Boolean(globalThis.TinyCjk && globalThis.TinyCjk.getLastLoadFromCache && globalThis.TinyCjk.getLastLoadFromCache())")

private fun jsCurrentModelUrl(): String =
    js("String((globalThis.TinyCjk && globalThis.TinyCjk.getCurrentModelUrl && globalThis.TinyCjk.getCurrentModelUrl()) || '')")

private fun jsBuildSubsetTtf(text: String, strokeWidth: Float): Uint8Array =
    js("globalThis.TinyCjk.buildSubsetTtf(text, strokeWidth)")

private fun jsIsTinyCjkReady(): Boolean =
    js("Boolean(globalThis.TinyCjk && globalThis.TinyCjk.isReady())")

private fun asInt8Array(u8: Uint8Array): Int8Array =
    js("new Int8Array(u8.buffer, u8.byteOffset, u8.byteLength)")

internal fun performanceNow(): Double =
    js("performance.now()")

internal fun navigatorLanguage(): String =
    js("String((typeof navigator !== 'undefined' && (navigator.language || navigator.userLanguage)) || '')")

data class SubsetFontResult(
    val fontFamily: FontFamily,
    val ttfByteCount: Int,
    val uniqueCharCount: Int,
    val elapsedMs: Double,
    val fromCache: Boolean,
)

data class ModelLoadResult(
    val glyphCount: Int,
    val elapsedMs: Double,
    val fromCache: Boolean,
    val modelUrl: String,
)

/**
 * High-level helper for Compose Multiplatform (wasmJs):
 * dynamically builds an in-memory subset .ttf via tinycjk.wasm and wraps it as a Compose FontFamily.
 */
object TinyCjkFont {
    private val cache = LinkedHashMap<String, Pair<FontFamily, Int>>()
    private const val MAX_CACHE_ENTRIES = 64

    /**
     * Load tinycjk.wasm once and gunzip the selected model via browser DecompressionStream.
     * Safe to call again with another [modelUrl] to switch models at runtime.
     */
    suspend fun init(
        wasmUrl: String = "./tinycjk.wasm",
        modelUrl: String = "./tiny_cjk_model_cjk.gz",
    ): Int {
        val count: JsNumber = jsInitTinyCjk(wasmUrl, modelUrl).await()
        return count.toInt()
    }

    /**
     * Switch the active outline model without reinstantiating Wasm.
     * Decompressed bytes are cached per [modelUrl], so switching back is instant.
     */
    suspend fun loadModel(modelUrl: String): ModelLoadResult {
        val t0 = performanceNow()
        val count: JsNumber = jsLoadModel(modelUrl).await()
        val elapsed = jsLastLoadElapsedMs().takeIf { it > 0.0 } ?: (performanceNow() - t0)
        return ModelLoadResult(
            glyphCount = count.toInt(),
            elapsedMs = elapsed,
            fromCache = jsLastLoadFromCache(),
            modelUrl = jsCurrentModelUrl().ifEmpty { modelUrl },
        )
    }

    fun isReady(): Boolean = jsIsTinyCjkReady()

    fun currentModelUrl(): String = jsCurrentModelUrl()

    /**
     * Generate raw subset .ttf bytes for the unique characters in [text].
     * [strokeWidth]: ~56f for Regular, ~92f for Bold.
     */
    fun buildSubsetTtfBytes(text: String, strokeWidth: Float = 56f): ByteArray {
        val u8: Uint8Array = jsBuildSubsetTtf(text, strokeWidth)
        val i8: Int8Array = asInt8Array(u8)
        val len = i8.length
        return ByteArray(len) { idx -> i8[idx] }
    }

    /**
     * Build (or fetch from cache) a Compose [FontFamily] covering every unique character in [text].
     */
    fun buildFontFamily(text: String, strokeWidth: Float = 56f): SubsetFontResult {
        val uniqueChars = text.toCharArray().distinct().sorted().joinToString("")
        val swKey = strokeWidth.roundToInt()
        val modelKey = currentModelUrl().ifEmpty { "unknown" }
        val cacheKey = "$modelKey|$swKey:$uniqueChars"

        cache[cacheKey]?.let { (family, bytes) ->
            return SubsetFontResult(
                fontFamily = family,
                ttfByteCount = bytes,
                uniqueCharCount = uniqueChars.length,
                elapsedMs = 0.0,
                fromCache = true,
            )
        }

        val t0 = performanceNow()
        val ttfBytes = buildSubsetTtfBytes(uniqueChars, strokeWidth)
        val elapsed = performanceNow() - t0

        val weight = if (strokeWidth >= 74f) FontWeight.Bold else FontWeight.Normal
        val identity = "TinyCJK-$modelKey-$swKey-${cacheKey.hashCode()}"
        val family = FontFamily(
            Font(
                identity = identity,
                data = ttfBytes,
                weight = weight,
                style = FontStyle.Normal,
            )
        )

        if (cache.size >= MAX_CACHE_ENTRIES) {
            val firstKey = cache.keys.firstOrNull()
            if (firstKey != null) cache.remove(firstKey)
        }
        cache[cacheKey] = family to ttfBytes.size

        return SubsetFontResult(
            fontFamily = family,
            ttfByteCount = ttfBytes.size,
            uniqueCharCount = uniqueChars.length,
            elapsedMs = elapsed,
            fromCache = false,
        )
    }
}
