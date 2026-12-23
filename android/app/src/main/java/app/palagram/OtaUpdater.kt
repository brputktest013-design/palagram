package app.palagram

import android.app.Dialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.net.Uri
import android.os.Build
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.TextView
import android.widget.Toast
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale

/**
 * Проверка обновлений через GitHub Releases.
 *
 * Манифест `ota.json` лежит в релизе `apk-latest` рядом с APK.
 * Обновление показывается нижней шторкой в стиле приложения: версия, вес
 * установочного файла и кнопка «Обновить». Сам APK скачивается браузером:
 * приложение не просит разрешение на установку неизвестных приложений.
 */
class OtaUpdater(private val activity: MainActivity) {
    private data class Update(
        val versionCode: Int,
        val versionName: String,
        val apkUrl: String,
        val sizeBytes: Long,
        val notes: List<String>,
    )

    private var sheet: Dialog? = null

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

                val manifestSize = json.optLong("size", 0L)
                val size = if (manifestSize > 0L) manifestSize else fetchSize(apkUrl)
                val notesArray = json.optJSONArray("notes")
                val notes = if (notesArray != null) {
                    (0 until notesArray.length()).mapNotNull { index ->
                        notesArray.optString(index).trim().takeIf { it.isNotEmpty() }
                    }
                } else {
                    listOfNotNull(json.optString("notes").trim().takeIf { it.isNotEmpty() })
                }
                val update = Update(
                    versionCode = code,
                    versionName = json.optString("versionName", "1.0.$code"),
                    apkUrl = apkUrl,
                    sizeBytes = size,
                    notes = notes,
                )
                activity.runOnUiThread { showPrompt(update) }
            } catch (_: Exception) {
                // Проверка обновлений не должна мешать запуску приложения.
            }
        }.start()
    }

    private fun fetchSize(apkUrl: String): Long {
        return try {
            val connection = (URL(apkUrl).openConnection() as HttpURLConnection).apply {
                requestMethod = "HEAD"
                connectTimeout = 10_000
                readTimeout = 10_000
                instanceFollowRedirects = true
                useCaches = false
                setRequestProperty("User-Agent", "PalagramApp/${BuildConfig.VERSION_NAME}")
            }
            val length = connection.contentLengthLong
            connection.disconnect()
            if (length > 0L) length else 0L
        } catch (_: Exception) {
            0L
        }
    }

    private fun formatSize(bytes: Long): String {
        if (bytes <= 0L) return ""
        val kb = bytes / 1024.0
        if (kb < 1024.0) {
            return String.format(Locale.US, "%.0f КБ", kb)
        }
        val mb = kb / 1024.0
        return String.format(Locale.US, "%.1f", mb).replace('.', ',') + " МБ"
    }

    private fun showPrompt(update: Update) {
        if (activity.isFinishing || activity.isDestroyed) return
        val current = sheet
        if (current != null && current.isShowing) return

        val view = LayoutInflater.from(activity).inflate(R.layout.view_update_sheet, null)
        val dialog = Dialog(activity, android.R.style.Theme_Translucent_NoTitleBar)
        dialog.setContentView(view)
        dialog.setCanceledOnTouchOutside(true)
        dialog.setCancelable(true)

        val window = dialog.window ?: return
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
        window.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isNavigationBarContrastEnforced = false
            window.isStatusBarContrastEnforced = false
        }
        val attrs = window.attributes
        attrs.gravity = Gravity.BOTTOM
        attrs.width = WindowManager.LayoutParams.MATCH_PARENT
        attrs.height = WindowManager.LayoutParams.WRAP_CONTENT
        attrs.dimAmount = 0.55f
        attrs.windowAnimations = R.style.UpdateSheetAnimation
        window.attributes = attrs

        val root = view.findViewById<View>(R.id.sheetRoot)
        val baseLeft = root.paddingLeft
        val baseTop = root.paddingTop
        val baseRight = root.paddingRight
        val baseBottom = root.paddingBottom
        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            v.setPadding(
                baseLeft + bars.left,
                baseTop,
                baseRight + bars.right,
                baseBottom + bars.bottom
            )
            WindowInsetsCompat.CONSUMED
        }

        val metaParts = mutableListOf("Версия ${update.versionName}")
        val sizeText = formatSize(update.sizeBytes)
        if (sizeText.isNotEmpty()) metaParts.add("Вес $sizeText")
        view.findViewById<TextView>(R.id.updateMeta).text = metaParts.joinToString(" · ")

        val notesBox = view.findViewById<View>(R.id.updateNotesBox)
        if (update.notes.isEmpty()) {
            notesBox.visibility = View.GONE
        } else {
            notesBox.visibility = View.VISIBLE
            view.findViewById<TextView>(R.id.updateNotes).text =
                update.notes.joinToString("\n") { "• $it" }
        }

        view.findViewById<Button>(R.id.updateLater).setOnClickListener { dialog.dismiss() }
        view.findViewById<Button>(R.id.updateInstall).setOnClickListener {
            dialog.dismiss()
            openUpdate(update)
        }
        dialog.setOnDismissListener {
            if (sheet === dialog) sheet = null
        }
        sheet = dialog
        dialog.show()
        window.setLayout(
            WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.WRAP_CONTENT
        )
        ViewCompat.requestApplyInsets(root)
    }

    private fun openUpdate(update: Update) {
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(update.apkUrl)))
        } catch (_: ActivityNotFoundException) {
            Toast.makeText(activity, "Нечем открыть ссылку", Toast.LENGTH_LONG).show()
        }
    }
}
