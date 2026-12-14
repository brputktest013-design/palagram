package app.palagram

import android.app.PendingIntent
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.widget.Toast
import androidx.appcompat.app.AlertDialog
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Обновление APK через GitHub Releases.
 *
 * Манифест `ota.json` лежит в релизе `apk-latest` рядом с APK:
 * versionCode, versionName, apk (URL), sha256.
 */
class OtaUpdater(private val activity: MainActivity) {
    private data class Update(
        val versionCode: Int,
        val versionName: String,
        val apkUrl: String,
        val sha256: String,
    )

    private var pending: Update? = null
    private var downloading = false

    fun check() {
        Thread {
            try {
                val connection = (URL(BuildConfig.OTA_URL).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 15_000
                    instanceFollowRedirects = true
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
                    sha256 = json.optString("sha256"),
                )
                activity.runOnUiThread { showPrompt(update) }
            } catch (_: Exception) {
                // Проверка обновлений не должна мешать запуску приложения.
            }
        }.start()
    }

    /** Вызывается из onResume: продолжает установку после выдачи разрешения. */
    fun onResume() {
        val update = pending ?: return
        if (canInstall()) {
            pending = null
            download(update)
        }
    }

    private fun showPrompt(update: Update) {
        if (activity.isFinishing || activity.isDestroyed) return
        AlertDialog.Builder(activity)
            .setTitle("Обновление Palagram")
            .setMessage("Доступна версия ${update.versionName}. Скачать и установить?")
            .setPositiveButton("Обновить") { _, _ -> install(update) }
            .setNegativeButton("Позже", null)
            .show()
    }

    private fun install(update: Update) {
        if (!canInstall()) {
            pending = update
            Toast.makeText(
                activity,
                "Разрешите установку приложений из этого источника",
                Toast.LENGTH_LONG,
            ).show()
            val intent = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES).apply {
                data = Uri.parse("package:${activity.packageName}")
            }
            try {
                activity.startActivity(intent)
            } catch (_: ActivityNotFoundException) {
                try {
                    activity.startActivity(Intent(Settings.ACTION_SECURITY_SETTINGS))
                } catch (_: ActivityNotFoundException) {
                    pending = null
                    Toast.makeText(
                        activity,
                        "Не удалось открыть настройки установки",
                        Toast.LENGTH_LONG,
                    ).show()
                }
            }
            return
        }
        download(update)
    }

    private fun canInstall(): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.O ||
            activity.packageManager.canRequestPackageInstalls()

    private fun download(update: Update) {
        if (downloading) return
        downloading = true
        Toast.makeText(activity, "Скачиваем обновление…", Toast.LENGTH_SHORT).show()

        Thread {
            var connection: HttpURLConnection? = null
            try {
                val conn = (URL(update.apkUrl).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 20_000
                    readTimeout = 60_000
                    instanceFollowRedirects = true
                    setRequestProperty("User-Agent", "PalagramApp/${BuildConfig.VERSION_NAME}")
                }
                connection = conn
                val status = conn.responseCode
                if (status !in 200..299) throw IOException("HTTP $status")
                val total = conn.contentLengthLong

                val installer = activity.packageManager.packageInstaller
                val params = PackageInstaller.SessionParams(
                    PackageInstaller.SessionParams.MODE_FULL_INSTALL
                )
                params.setAppPackageName(activity.packageName)
                val sessionId = installer.createSession(params)
                val session = installer.openSession(sessionId)
                var committed = false
                try {
                    val digest = MessageDigest.getInstance("SHA-256")
                    session.openWrite("palagram.apk", 0, if (total > 0) total else -1L).use { output ->
                        conn.inputStream.use { input ->
                            val buffer = ByteArray(64 * 1024)
                            while (true) {
                                val read = input.read(buffer)
                                if (read < 0) break
                                output.write(buffer, 0, read)
                                digest.update(buffer, 0, read)
                            }
                        }
                        session.fsync(output)
                    }

                    val hash = digest.digest().joinToString("") { "%02x".format(it.toInt() and 0xff) }
                    if (update.sha256.isNotBlank() && !hash.equals(update.sha256, ignoreCase = true)) {
                        throw IOException("контрольная сумма не совпала")
                    }

                    val mutableFlag = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        PendingIntent.FLAG_MUTABLE
                    } else {
                        0
                    }
                    val flags = PendingIntent.FLAG_UPDATE_CURRENT or mutableFlag
                    val callback = PendingIntent.getBroadcast(
                        activity,
                        sessionId,
                        Intent(activity, InstallResultReceiver::class.java),
                        flags,
                    )
                    session.commit(callback.intentSender)
                    committed = true
                } finally {
                    if (!committed) {
                        runCatching { session.abandon() }
                    }
                    session.close()
                }

                activity.runOnUiThread {
                    Toast.makeText(
                        activity,
                        "Загрузка готова. Подтвердите установку.",
                        Toast.LENGTH_LONG,
                    ).show()
                }
            } catch (error: Exception) {
                activity.runOnUiThread {
                    Toast.makeText(
                        activity,
                        "Не удалось скачать обновление: ${error.message}",
                        Toast.LENGTH_LONG,
                    ).show()
                }
            } finally {
                downloading = false
                connection?.disconnect()
            }
        }.start()
    }
}
