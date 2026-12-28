package com.outube.companion.state

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import com.outube.companion.data.UrlSecurity
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.ConcurrentHashMap

/**
 * Lightweight async LRU bitmap cache for public YouTube video thumbnails.
 * Security hardening:
 * - Restricts fetches strictly to HTTPS allowlisted YouTube thumbnail CDN hosts.
 * - Disables automatic redirects to prevent open-redirect host bypasses.
 * - Enforces Content-Type starts with "image/" and a 2 MB maximum response size to prevent OOM.
 */
object ThumbnailLoader {
    private const val MAX_IMAGE_BYTES = 2 * 1024 * 1024
    private val maxCacheKb = (Runtime.getRuntime().maxMemory() / 1024L).toInt() / 10
    private val memoryCache = object : LruCache<String, Bitmap>(maxCacheKb.coerceIn(4 * 1024, 24 * 1024)) {
        override fun sizeOf(key: String, value: Bitmap): Int = value.byteCount / 1024
    }
    private val failedUrls = ConcurrentHashMap.newKeySet<String>()

    fun getCached(url: String): Bitmap? = memoryCache.get(url)

    suspend fun load(url: String): Bitmap? {
        if (!UrlSecurity.isAllowedThumbnailUrl(url)) return null
        memoryCache.get(url)?.let { return it }
        if (failedUrls.contains(url)) return null

        return withContext(Dispatchers.IO) {
            var connection: HttpURLConnection? = null
            try {
                val parsed = URL(url)
                connection = (parsed.openConnection() as HttpURLConnection).apply {
                    connectTimeout = 5000
                    readTimeout = 6000
                    doInput = true
                    instanceFollowRedirects = false
                }
                if (connection.responseCode !in 200..299) {
                    failedUrls.add(url)
                    return@withContext null
                }
                val contentType = connection.contentType?.lowercase().orEmpty()
                if (contentType.isNotEmpty() && !contentType.startsWith("image/")) {
                    failedUrls.add(url)
                    return@withContext null
                }
                val contentLength = connection.contentLength
                if (contentLength > MAX_IMAGE_BYTES) {
                    failedUrls.add(url)
                    return@withContext null
                }

                val bytes = connection.inputStream.use { input ->
                    val buffer = ByteArray(8192)
                    val out = ByteArrayOutputStream()
                    var total = 0
                    while (true) {
                        val read = input.read(buffer)
                        if (read == -1) break
                        total += read
                        if (total > MAX_IMAGE_BYTES) {
                            failedUrls.add(url)
                            return@withContext null
                        }
                        out.write(buffer, 0, read)
                    }
                    out.toByteArray()
                }
                val opts = BitmapFactory.Options().apply {
                    inJustDecodeBounds = true
                }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, opts)
                val targetW = 480
                var sampleSize = 1
                while (opts.outWidth / sampleSize > targetW * 2) {
                    sampleSize *= 2
                }
                val decodeOpts = BitmapFactory.Options().apply {
                    inSampleSize = sampleSize
                    inPreferredConfig = Bitmap.Config.RGB_565
                }
                val bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, decodeOpts)
                if (bitmap != null) {
                    memoryCache.put(url, bitmap)
                } else {
                    failedUrls.add(url)
                }
                bitmap
            } catch (_: Exception) {
                failedUrls.add(url)
                null
            } finally {
                connection?.disconnect()
            }
        }
    }
}
