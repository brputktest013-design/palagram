package app.palagram

import android.webkit.JavascriptInterface
import android.webkit.WebView
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Мост для запросов к боту.
 *
 * WebView в этой сборке загружает страницу с virtual-host `appassets`.
 * На некоторых прошивках CORS/fetch из такого origin до внешнего API
 * работает нестабильно. Поэтому запросы к tgbot.php идут через
 * системный HttpURLConnection, а в JS возвращается обычный Response.
 */
class ApiBridge(private val web: WebView) {
    @JavascriptInterface
    fun request(url: String, method: String, body: String, id: String) {
        if (!allowed(url)) {
            fail(id, "Запрос к неразрешённому адресу")
            return
        }
        Thread {
            var status = 0
            var text = ""
            try {
                val connection = (URL(url).openConnection() as HttpURLConnection).apply {
                    requestMethod = method.ifBlank { "GET" }
                    connectTimeout = 15_000
                    readTimeout = 25_000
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
                status = connection.responseCode
                val stream = if (status in 200..299) connection.inputStream else connection.errorStream
                text = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: ""
                connection.disconnect()
            } catch (error: Exception) {
                fail(id, error.message ?: error.javaClass.simpleName)
                return@Thread
            }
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
}
