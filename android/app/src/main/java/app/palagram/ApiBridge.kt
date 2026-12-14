package app.palagram

import android.util.Log
import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Socket
import java.net.URL
import javax.net.ssl.SNIHostName
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket

/**
 * Мост для запросов к боту.
 *
 * WebView в этой сборке загружает страницу с virtual-host `appassets`.
 * На некоторых прошивках CORS/fetch из такого origin до внешнего API
 * работает нестабильно. Поэтому запросы к tgbot.php идут через
 * системный HttpURLConnection, а в JS возвращается обычный Response.
 *
 * Дополнительно: некоторые мобильные операторы блокируют TLS по имени
 * gramcord.online. Тот же сервер доступен по техническому имени
 * server180.hosting.reg.ru, поэтому при сбое основного адреса запрос
 * повторяется туда с заголовком Host: gramcord.online.
 */
class ApiBridge(private val web: WebView) {
    @Volatile
    private var technicalUntil = 0L

    @Volatile
    private var lastTechnicalError = ""

    @JavascriptInterface
    fun request(url: String, method: String, body: String, id: String) {
        if (!allowed(url)) {
            Log.e("PalagramNet", "blocked $method $url")
            fail(id, "Запрос к неразрешённому адресу")
            return
        }
        Log.i("PalagramNet", "request $method $url")
        Thread {
            val started = System.currentTimeMillis()
            val technicalFirst = started < technicalUntil
            lastTechnicalError = ""
            var result: Pair<Int, String>? = null
            var primaryError = ""
            var usedTechnical = false

            val order = if (technicalFirst) {
                listOf("technical", "technical", "primary")
            } else {
                listOf("primary", "technical", "technical")
            }
            for ((index, kind) in order.withIndex()) {
                if (index > 0) {
                    try {
                        Thread.sleep(if (index == 1) 350L else 900L)
                    } catch (_: InterruptedException) {
                        break
                    }
                }
                if (kind == "technical") {
                    result = tryTechnical(url, method, body)
                    if (result != null) {
                        usedTechnical = true
                        break
                    }
                } else {
                    try {
                        val (status, text) = perform(url, method, body)
                        if (text.trimStart().startsWith("{")) {
                            result = status to text
                            break
                        }
                        primaryError = "HTTP $status"
                    } catch (error: Exception) {
                        primaryError = error.javaClass.simpleName + ": " + (error.message ?: "")
                        Log.e("PalagramNet", "primary fail $url $primaryError", error)
                    }
                }
            }

            if (result == null) {
                val technicalError = lastTechnicalError.ifBlank { "technical failed" }
                Log.e("PalagramNet", "fail $url $primaryError / $technicalError")
                fail(id, listOf(primaryError, technicalError).filter { it.isNotBlank() }.joinToString(" / "))
                return@Thread
            }

            val (status, text) = result
            technicalUntil = if (usedTechnical) {
                System.currentTimeMillis() + 30 * 60_000L
            } else {
                0L
            }
            Log.i("PalagramNet", "response $status ${text.take(120)}")
            web.post {
                web.evaluateJavascript(
                    "window.__palagramNativeDone(" +
                        JSONObject.quote(id) + "," +
                        status + "," +
                        JSONObject.quote(text) + ")",
                    null
                )
            }
        }.start()
    }

    private fun perform(url: String, method: String, body: String): Pair<Int, String> {
        val connection = (URL(url).openConnection() as HttpURLConnection).apply {
            requestMethod = method.ifBlank { "GET" }
            connectTimeout = 5_000
            readTimeout = 8_000
            instanceFollowRedirects = true
            useCaches = false
            setRequestProperty("Accept", "application/json")
            setRequestProperty("User-Agent", "PalagramApp/${BuildConfig.VERSION_NAME}")
        }
        if (connection.requestMethod != "GET" && connection.requestMethod != "HEAD") {
            connection.doOutput = true
            connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            connection.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
        }
        val status = connection.responseCode
        val stream = if (status in 200..299) connection.inputStream else connection.errorStream
        val text = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: ""
        connection.disconnect()
        return status to text
    }

    /**
     * Запрос на тот же сервер по техническому имени. TLS-сертификат
     * выписан на *.hosting.reg.ru и нормально проверяется Android,
     * а Host: gramcord.online направляет запрос в нужный сайт.
     */
    private fun tryTechnical(url: String, method: String, body: String): Pair<Int, String>? {
        return try {
            val parsed = URL(url)
            if (parsed.host != "gramcord.online") return null
            val target = parsed.path + (parsed.query?.let { "?$it" } ?: "")
            val raw = Socket()
            raw.connect(InetSocketAddress(TECH_HOST, 443), 12_000)
            raw.soTimeout = 25_000
            val ssl = SSLContext.getDefault().socketFactory
                .createSocket(raw, TECH_HOST, 443, true) as SSLSocket
            ssl.sslParameters = ssl.sslParameters.apply {
                endpointIdentificationAlgorithm = "HTTPS"
                serverNames = listOf(SNIHostName(TECH_HOST))
            }
            ssl.startHandshake()

            val bytes = body.toByteArray(Charsets.UTF_8)
            val head = buildString {
                append("$method $target HTTP/1.1\r\n")
                append("Host: gramcord.online\r\n")
                append("User-Agent: PalagramApp/${BuildConfig.VERSION_NAME}\r\n")
                append("Accept: application/json\r\n")
                if (method != "GET" && method != "HEAD") {
                    append("Content-Type: application/json; charset=utf-8\r\n")
                }
                append("Content-Length: ${bytes.size}\r\n")
                append("Connection: close\r\n\r\n")
            }
            ssl.outputStream.write(head.toByteArray(Charsets.UTF_8))
            ssl.outputStream.write(bytes)
            ssl.outputStream.flush()
            val all = ssl.inputStream.readBytes()
            ssl.close()

            val split = indexOfHeaderEnd(all)
            if (split < 0) return null
            val header = String(all, 0, split, Charsets.ISO_8859_1)
            val status = header.lineSequence().firstOrNull()
                ?.split(' ')?.getOrNull(1)?.toIntOrNull() ?: return null
            val rawBody = all.copyOfRange(split + 4, all.size)
            val chunked = header.contains("transfer-encoding: chunked", ignoreCase = true)
            val decoded = if (chunked) dechunk(rawBody) else rawBody
            status to String(decoded, Charsets.UTF_8)
        } catch (error: Exception) {
            lastTechnicalError = error.javaClass.simpleName + ": " + (error.message ?: "")
            Log.e(
                "PalagramNet",
                "technical fail ${error.javaClass.name}: ${error.message}",
                error
            )
            null
        }
    }

    private fun indexOfHeaderEnd(data: ByteArray): Int {
        var i = 0
        while (i + 3 < data.size) {
            if (data[i] == 13.toByte() && data[i + 1] == 10.toByte() &&
                data[i + 2] == 13.toByte() && data[i + 3] == 10.toByte()
            ) return i
            i++
        }
        return -1
    }

    private fun dechunk(data: ByteArray): ByteArray {
        val out = ByteArrayOutputStream()
        var i = 0
        while (i < data.size) {
            var j = i
            while (j + 1 < data.size &&
                !(data[j] == 13.toByte() && data[j + 1] == 10.toByte())
            ) j++
            if (j + 1 >= data.size) break
            val line = String(data, i, j - i, Charsets.ISO_8859_1).trim()
            val size = line.substringBefore(';').trim().toIntOrNull(16) ?: break
            i = j + 2
            if (size == 0) break
            val end = minOf(i + size, data.size)
            out.write(data, i, end - i)
            i = end
            if (i + 1 < data.size && data[i] == 13.toByte() &&
                data[i + 1] == 10.toByte()
            ) i += 2
        }
        return out.toByteArray()
    }

    private fun allowed(url: String): Boolean {
        return try {
            val parsed = URL(url)
            parsed.protocol == "https" &&
                parsed.host == "gramcord.online" &&
                (parsed.path == "/palagram/tgbot.php" ||
                    parsed.path == "/palagram/api.php")
        } catch (_: Exception) {
            false
        }
    }

    private fun fail(id: String, message: String) {
        web.post {
            web.evaluateJavascript(
                "window.__palagramNativeFail(" +
                    JSONObject.quote(id) + "," +
                    JSONObject.quote(message) + ")",
                null
            )
        }
    }

    companion object {
        private const val TECH_HOST = "server180.hosting.reg.ru"
    }
}
