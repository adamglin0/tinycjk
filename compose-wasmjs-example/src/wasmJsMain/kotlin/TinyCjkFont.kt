import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.platform.Font
import kotlinx.coroutines.await
import org.khronos.webgl.Int8Array
import org.khronos.webgl.Uint8Array
import org.khronos.webgl.get
import kotlin.js.Promise
import kotlin.math.roundToInt

/**
 * Low-level Kotlin/Wasm -> JS interop bridge to `globalThis.TinyCjk`
 * (provided by `src/wasmJsMain/resources/tinycjk-loader.mjs`).
 */
@JsFun("(wasmUrl, modelUrl) => globalThis.TinyCjk.init(wasmUrl, modelUrl)")
private external fun jsInitTinyCjk(wasmUrl: String, modelUrl: String): Promise<JsNumber>

@JsFun("(text, strokeWidth) => globalThis.TinyCjk.buildSubsetTtf(text, strokeWidth)")
private external fun jsBuildSubsetTtf(text: String, strokeWidth: Float): Uint8Array

@JsFun("() => Boolean(globalThis.TinyCjk && globalThis.TinyCjk.isReady())")
private external fun jsIsTinyCjkReady(): Boolean

@JsFun("(u8) => new Int8Array(u8.buffer, u8.byteOffset, u8.byteLength)")
private external fun asInt8Array(u8: Uint8Array): Int8Array

@JsFun("() => performance.now()")
internal external fun performanceNow(): Double

data class SubsetFontResult(
    val fontFamily: FontFamily,
    val ttfByteCount: Int,
    val uniqueCharCount: Int,
    val elapsedMs: Double,
    val fromCache: Boolean,
)

/**
 * High-level helper for Compose Multiplatform (wasmJs):
 * dynamically builds an in-memory subset .ttf via tinycjk.wasm and wraps it as a Compose FontFamily.
 */
object TinyCjkFont {
    private val cache = LinkedHashMap<String, Pair<FontFamily, Int>>()
    private const val MAX_CACHE_ENTRIES = 32

    /**
     * Load tinycjk.wasm and gunzip tiny_cjk_model.gz via browser DecompressionStream.
     * Safe to call multiple times; returns loaded Chinese character count (9574).
     */
    suspend fun init(
        wasmUrl: String = "./tinycjk.wasm",
        modelUrl: String = "./tiny_cjk_model.gz",
    ): Int {
        val count: JsNumber = jsInitTinyCjk(wasmUrl, modelUrl).await()
        return count.toInt()
    }

    fun isReady(): Boolean = jsIsTinyCjkReady()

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
        val cacheKey = "$swKey:$uniqueChars"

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
        val identity = "TinyCJK-Heiti-$swKey-${cacheKey.hashCode()}"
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
