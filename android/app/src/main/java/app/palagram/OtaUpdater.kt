package app.palagram

import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Проверка обновлений через GitHub Releases.
 *
 * Манифест `ota.json` лежит в релизе `apk-latest` рядом с APK.
 * Сам APK скачивается браузером: приложение не просит разрешение
 * на установку неизвестных приложений и не запускает установщик само.
 */
class OtaUpdater(private val activity: MainActivity) {
    private data class Update(
        val versionCode: Int,
        val versionName: String,
        val apkUrl: String,
    )

    fun check() {
        Thread {
            try {
                val freshUrl = BuildConfig.OTA_URL + "?t=" + System.currentTimeMillis()
                val connection = (URL(freshUrl).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 15_000
                    instanceFollowRedirects = true
                    useCaches = false
                    setRequestProperty("Cache-Control", "no-cache")
                    setRequestProperty("User-Agent", "PalagramApp/${BuildConfig.VERSION_NAME}")
                }
                val text = connection.inputStream.bufferedReader().use { it.readText() }
                connection.disconnect()

                val json = JSONObject(text)
                val code = json.optInt("versionCode", 0)
                val apkUrl = json.optString("apk")
                if (code <= BuildConfig.VERSION_CODE || apkUrl.isBlank()) return@Thread

                val update = Update(
                    versionCode = code,
                    versionName = json.optString("versionName", "1.0.$code"),
                    apkUrl = apkUrl,
                )
                activity.runOnUiThread { showPrompt(update) }
            } catch (_: Exception) {
                // Проверка обновлений не должна мешать запуску приложения.
            }
        }.start()
    }

    private fun showPrompt(update: Update) {
        if (activity.isFinishing || activity.isDestroyed) return
        AlertDialog.Builder(activity)
            .setTitle("Обновление Palagram")
            .setMessage(
                "Доступна версия ${update.versionName}.\n\n" +
                    "APK скачается в браузере. После загрузки откройте файл " +
                    "и подтвердите установку."
            )
            .setPositiveButton("Скачать") { _, _ -> openUpdate(update) }
            .setNegativeButton("Позже", null)
            .show()
    }

    private fun openUpdate(update: Update) {
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(update.apkUrl)))
        } catch (_: ActivityNotFoundException) {
            Toast.makeText(activity, "Нечем открыть ссылку", Toast.LENGTH_LONG).show()
        }
    }
}
