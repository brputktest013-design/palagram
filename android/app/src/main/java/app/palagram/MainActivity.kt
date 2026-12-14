package app.palagram

import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Toast
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import androidx.webkit.WebViewAssetLoader
import java.io.IOException

class MainActivity : AppCompatActivity() {
    private lateinit var web: WebView
    private lateinit var swipe: SwipeRefreshLayout
    private lateinit var ota: OtaUpdater
    private var fileCallback: ValueCallback<Array<Uri>>? = null

    private val assetLoader by lazy {
        WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", AssetHandler())
            .build()
    }

    private val filePicker = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        val callback = fileCallback
        fileCallback = null
        if (callback == null) return@registerForActivityResult
        if (result.resultCode != RESULT_OK || result.data == null) {
            callback.onReceiveValue(null)
            return@registerForActivityResult
        }
        val data = result.data!!
        val uris = if (data.clipData != null) {
            val count = data.clipData!!.itemCount
            Array(count) { data.clipData!!.getItemAt(it).uri }
        } else if (data.data != null) {
            arrayOf(data.data!!)
        } else {
            emptyArray()
        }
        callback.onReceiveValue(uris)
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        window.statusBarColor = Color.parseColor("#050506")
        window.navigationBarColor = Color.parseColor("#050506")

        swipe = findViewById(R.id.swipe)
        web = findViewById(R.id.web)
        swipe.setColorSchemeColors(Color.parseColor("#b98cff"))
        ota = OtaUpdater(this)

        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        web.setBackgroundColor(Color.parseColor("#050506"))
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            loadWithOverviewMode = true
            useWideViewPort = true
            builtInZoomControls = false
            displayZoomControls = false
            mediaPlaybackRequiresUserGesture = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            userAgentString = "$userAgentString PalagramApp/${BuildConfig.VERSION_NAME}"
        }

        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(
                view: WebView?,
                request: WebResourceRequest?
            ): Boolean {
                val uri = request?.url ?: return false
                val baseHost = if (BuildConfig.BUNDLED_WEB) {
                    "appassets.androidplatform.net"
                } else {
                    Uri.parse(BuildConfig.WEB_URL).host
                }
                if (uri.host == baseHost) return false
                openExternal(uri)
                return true
            }

            override fun shouldInterceptRequest(
                view: WebView?,
                request: WebResourceRequest?
            ): WebResourceResponse? {
                return request?.let { assetLoader.shouldInterceptRequest(it.url) }
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                swipe.isRefreshing = false
            }

            override fun onReceivedError(
                view: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?
            ) {
                swipe.isRefreshing = false
            }
        }

        web.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(
                webView: WebView?,
                callback: ValueCallback<Array<Uri>>?,
                params: FileChooserParams?
            ): Boolean {
                fileCallback?.onReceiveValue(null)
                fileCallback = callback
                return try {
                    val intent = params?.createIntent() ?: Intent(Intent.ACTION_GET_CONTENT).apply {
                        type = "*/*"
                    }
                    filePicker.launch(intent)
                    true
                } catch (error: ActivityNotFoundException) {
                    fileCallback = null
                    false
                }
            }
        }

        swipe.setOnRefreshListener { web.reload() }
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (web.canGoBack()) web.goBack() else finish()
            }
        })

        if (savedInstanceState == null) {
            web.loadUrl(entryUrl())
        } else {
            web.restoreState(savedInstanceState)
        }
        web.postDelayed({ ota.check() }, 2_000)
    }

    private fun entryUrl(): String {
        if (BuildConfig.BUNDLED_WEB) {
            return "https://appassets.androidplatform.net/assets/www/index.html?v=${BuildConfig.VERSION_CODE}"
        }
        val separator = if (BuildConfig.WEB_URL.contains("?")) "&" else "?"
        return BuildConfig.WEB_URL + separator + "v=" + System.currentTimeMillis()
    }

    private inner class AssetHandler : WebViewAssetLoader.PathHandler {
        override fun handle(path: String): WebResourceResponse? {
            val assetPath = path.trimStart('/')
            if (assetPath.isEmpty() || assetPath.contains("..")) return null
            return try {
                val mime = when {
                    assetPath.endsWith(".html") -> "text/html"
                    assetPath.endsWith(".js") -> "application/javascript"
                    assetPath.endsWith(".css") -> "text/css"
                    assetPath.endsWith(".wasm") -> "application/wasm"
                    assetPath.endsWith(".json") -> "application/json"
                    assetPath.endsWith(".svg") -> "image/svg+xml"
                    assetPath.endsWith(".png") -> "image/png"
                    assetPath.endsWith(".ico") -> "image/x-icon"
                    else -> "application/octet-stream"
                }
                val encoding = if (
                    mime.startsWith("text/") ||
                    mime == "application/javascript" ||
                    mime == "application/json" ||
                    mime == "image/svg+xml"
                ) "utf-8" else null
                WebResourceResponse(mime, encoding, assets.open(assetPath))
            } catch (_: IOException) {
                null
            }
        }
    }

    private fun openExternal(uri: Uri) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, uri))
        } catch (error: ActivityNotFoundException) {
            Toast.makeText(this, "Нечем открыть ссылку", Toast.LENGTH_SHORT).show()
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        web.saveState(outState)
    }
}
