package app.palagram

import android.Manifest
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.util.Log
import android.view.View
import android.view.WindowManager
import android.webkit.ConsoleMessage
import android.webkit.PermissionRequest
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
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.swiperefreshlayout.widget.SwipeRefreshLayout
import androidx.webkit.WebViewAssetLoader
import java.io.IOException

class MainActivity : AppCompatActivity() {
    private lateinit var root: View
    private lateinit var splash: View
    private lateinit var web: WebView
    private lateinit var swipe: SwipeRefreshLayout
    private lateinit var ota: OtaUpdater
    private var fileCallback: ValueCallback<Array<Uri>>? = null
    private var pendingWebPermission: PermissionRequest? = null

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

    private val mediaPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions()
    ) {
        val request = pendingWebPermission
        pendingWebPermission = null
        if (request == null) return@registerForActivityResult
        val wantsVideo = request.resources.contains(PermissionRequest.RESOURCE_VIDEO_CAPTURE)
        val wantsAudio = request.resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
        val videoAllowed = !wantsVideo || ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.CAMERA
        ) == PackageManager.PERMISSION_GRANTED
        val audioAllowed = !wantsAudio || ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.RECORD_AUDIO
        ) == PackageManager.PERMISSION_GRANTED
        if (videoAllowed && audioAllowed) {
            grantWebMedia(request, wantsVideo, wantsAudio)
        } else {
            request.deny()
        }
    }

    private fun grantWebMedia(
        request: PermissionRequest,
        wantsVideo: Boolean,
        wantsAudio: Boolean
    ) {
        val allowed = request.resources.filter { resource ->
            (resource == PermissionRequest.RESOURCE_VIDEO_CAPTURE && wantsVideo) ||
                (resource == PermissionRequest.RESOURCE_AUDIO_CAPTURE && wantsAudio)
        }.toTypedArray()
        if (allowed.isEmpty()) request.deny() else request.grant(allowed)
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Рисуем под системными панелями, а отступы под них задаём сами:
        // так приложение выглядит одинаково на Android 10–15 и не уезжает
        // под статус-бар и вырез камеры.
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.isStatusBarContrastEnforced = false
            window.isNavigationBarContrastEnforced = false
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            val attrs = window.attributes
            attrs.layoutInDisplayCutoutMode =
                WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            window.attributes = attrs
        }
        WindowInsetsControllerCompat(window, window.decorView).apply {
            isAppearanceLightStatusBars = false
            isAppearanceLightNavigationBars = false
        }

        setContentView(R.layout.activity_main)
        root = findViewById(R.id.root)
        splash = findViewById(R.id.splash)
        swipe = findViewById(R.id.swipe)
        web = findViewById(R.id.web)

        ViewCompat.setOnApplyWindowInsetsListener(root) { view, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
            view.setPadding(
                bars.left,
                bars.top,
                bars.right,
                maxOf(bars.bottom, ime.bottom)
            )
            WindowInsetsCompat.CONSUMED
        }
        ViewCompat.requestApplyInsets(root)

        // Свайп вниз не должен перезагружать страницу: иначе профиль
        // сбрасывается наверх и вернуться к прежнему месту невозможно.
        swipe.isEnabled = false
        swipe.setColorSchemeColors(Color.parseColor("#b98cff"))
        ota = OtaUpdater(this)

        WebView.setWebContentsDebuggingEnabled(BuildConfig.DEBUG)
        web.setBackgroundColor(Color.parseColor("#050506"))
        // Нативное поведение: без вибрации, подсветки переполнения и
        // браузерных скроллбаров. Выделение и контекстное меню отключаются
        // в WEB-слое, чтобы в полях ввода продолжали работать курсор и вставка.
        window.decorView.isHapticFeedbackEnabled = false
        web.isHapticFeedbackEnabled = false
        web.overScrollMode = View.OVER_SCROLL_NEVER
        web.isVerticalScrollBarEnabled = false
        web.isHorizontalScrollBarEnabled = false
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            loadWithOverviewMode = true
            useWideViewPort = true
            setSupportZoom(false)
            builtInZoomControls = false
            displayZoomControls = false
            textZoom = 100
            mediaPlaybackRequiresUserGesture = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            userAgentString = "$userAgentString PalagramApp/${BuildConfig.VERSION_NAME}"
        }

        web.addJavascriptInterface(ApiBridge(web), "PalagramNative")

        web.webViewClient = object : WebViewClient() {
            override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                super.onPageStarted(view, url, favicon)
                installApiBridge()
            }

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
                installApiBridge()
                hideSplash()
            }

            override fun onReceivedError(
                view: WebView?,
                request: WebResourceRequest?,
                error: WebResourceError?
            ) {
                swipe.isRefreshing = false
                if (request?.isForMainFrame == true) hideSplash()
            }
        }

        web.webChromeClient = object : WebChromeClient() {
            override fun onConsoleMessage(message: ConsoleMessage): Boolean {
                Log.i(
                    "PalagramWeb",
                    "${message.message()} (${message.sourceId()}:${message.lineNumber()})"
                )
                return true
            }

            override fun onPermissionRequest(request: PermissionRequest?) {
                if (request == null) return
                val resources = request.resources
                val wantsVideo = resources.contains(PermissionRequest.RESOURCE_VIDEO_CAPTURE)
                val wantsAudio = resources.contains(PermissionRequest.RESOURCE_AUDIO_CAPTURE)
                if (!wantsVideo && !wantsAudio) {
                    request.deny()
                    return
                }
                val missing = mutableListOf<String>()
                if (
                    wantsVideo &&
                    ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.CAMERA) !=
                    PackageManager.PERMISSION_GRANTED
                ) {
                    missing.add(Manifest.permission.CAMERA)
                }
                if (
                    wantsAudio &&
                    ContextCompat.checkSelfPermission(this@MainActivity, Manifest.permission.RECORD_AUDIO) !=
                    PackageManager.PERMISSION_GRANTED
                ) {
                    missing.add(Manifest.permission.RECORD_AUDIO)
                }
                if (missing.isEmpty()) {
                    grantWebMedia(request, wantsVideo, wantsAudio)
                    return
                }
                pendingWebPermission?.deny()
                pendingWebPermission = request
                try {
                    mediaPermissionLauncher.launch(missing.toTypedArray())
                } catch (error: Exception) {
                    pendingWebPermission = null
                    request.deny()
                }
            }

            override fun onPermissionRequestCanceled(request: PermissionRequest?) {
                if (pendingWebPermission === request) {
                    pendingWebPermission = null
                }
            }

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

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                if (!::web.isInitialized) {
                    moveTaskToBack(true)
                    return
                }
                // Сначала отдаём «Назад» приложению: оно закроет верхний слой
                // (карточку, чат, модалку, вкладку). Если закрывать нечего,
                // сворачиваем приложение, но не завершаем его.
                web.evaluateJavascript(
                    "(function(){try{return !!(window.__palagramBack && window.__palagramBack());}catch(e){return false;}})()"
                ) { result ->
                    if (result == "true") return@evaluateJavascript
                    if (web.canGoBack()) {
                        web.goBack()
                    } else {
                        moveTaskToBack(true)
                    }
                }
            }
        })

        if (savedInstanceState == null) {
            web.loadUrl(entryUrl())
        } else {
            web.restoreState(savedInstanceState)
        }
        web.postDelayed({ ota.check() }, 2_000)
        // Страховка: если страница почему-то не прислала onPageFinished,
        // не оставляем пользователя навсегда на заставке.
        web.postDelayed({ hideSplash() }, 3_500)
        networkSelfTest()
    }

    /**
     * Проверка сети из процесса приложения, независимо от WebView и JS.
     * Результат пишется в logcat с тегом PalagramNet.
     */
    private fun networkSelfTest() {
        Thread {
            val url = "https://gramcord.online/palagram/api.php?a=info"
            try {
                val connection = (java.net.URL(url).openConnection() as java.net.HttpURLConnection).apply {
                    connectTimeout = 15_000
                    readTimeout = 20_000
                    useCaches = false
                    setRequestProperty("Accept", "application/json")
                    setRequestProperty("User-Agent", "PalagramApp/${BuildConfig.VERSION_NAME}")
                }
                val status = connection.responseCode
                val stream = if (status in 200..299) connection.inputStream else connection.errorStream
                val body = stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() } ?: ""
                connection.disconnect()
                Log.i("PalagramNet", "selftest $status ${body.take(120)}")
            } catch (error: Exception) {
                Log.e(
                    "PalagramNet",
                    "selftest fail ${error.javaClass.name}: ${error.message}",
                    error
                )
            }
        }.start()
    }

    private fun entryUrl(): String {
        if (BuildConfig.BUNDLED_WEB) {
            return "https://appassets.androidplatform.net/assets/www/index.html?v=${BuildConfig.VERSION_CODE}"
        }
        val separator = if (BuildConfig.WEB_URL.contains("?")) "&" else "?"
        return BuildConfig.WEB_URL + separator + "v=" + System.currentTimeMillis()
    }

    private fun installApiBridge() {
        web.evaluateJavascript(BRIDGE_JS, null)
    }

    private fun hideSplash() {
        if (!::splash.isInitialized) return
        if (splash.visibility != View.VISIBLE) return
        splash.animate()
            .alpha(0f)
            .setDuration(220L)
            .withEndAction {
                splash.visibility = View.GONE
                splash.alpha = 1f
            }
            .start()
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
                    assetPath.endsWith(".webp") -> "image/webp"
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

    companion object {
        private const val BRIDGE_JS = """
(function () {
  try {
    if (document.documentElement) document.documentElement.classList.add('android-app');
  } catch (e) {}
  if (!window.__palagramTouchGuard) {
    window.__palagramTouchGuard = true;
    try {
      document.addEventListener('contextmenu', function (e) {
        var t = e.target;
        if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
        e.preventDefault();
      }, false);
      document.addEventListener('selectstart', function (e) {
        var t = e.target;
        if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
        e.preventDefault();
      }, false);
      if (navigator && typeof navigator.vibrate === 'function') {
        navigator.vibrate = function () { return false; };
      }
    } catch (e) {}
  }
  if (window.__palagramBridgeInstalled) return;
  window.__palagramBridgeInstalled = true;
  var nativeFetch = window.fetch ? window.fetch.bind(window) : null;
  var pending = {};
  window.__palagramNativeDone = function (id, status, body) {
    var item = pending[id];
    if (!item) return;
    delete pending[id];
    item.resolve(new Response(body, {
      status: status,
      headers: { 'Content-Type': 'application/json; charset=utf-8' }
    }));
  };
  window.__palagramNativeFail = function (id, message) {
    var item = pending[id];
    if (!item) return;
    delete pending[id];
    item.reject(new TypeError(message || 'NetworkError'));
  };
  function isApiUrl(url) {
    return url.indexOf('https://gramcord.online/palagram/tgbot.php') === 0 ||
      url.indexOf('https://gramcord.online/palagram/api.php') === 0;
  }
  window.fetch = function (input, init) {
    var url = typeof input === 'string' ? input : (input && input.url) || '';
    if (!isApiUrl(url)) {
      return nativeFetch ? nativeFetch(input, init) : Promise.reject(new TypeError('fetch unavailable'));
    }
    var method = (init && init.method) || (input && input.method) || 'GET';
    var bodyPromise;
    if (init && init.body != null) {
      bodyPromise = Promise.resolve(init.body);
    } else if (input && method !== 'GET' && method !== 'HEAD' && input.clone) {
      bodyPromise = input.clone().text();
    } else {
      bodyPromise = Promise.resolve('');
    }
    return bodyPromise.then(function (body) {
      return new Promise(function (resolve, reject) {
        var id = 'r' + Date.now() + Math.random().toString(36).slice(2);
        pending[id] = { resolve: resolve, reject: reject };
        if (!window.PalagramNative) {
          delete pending[id];
          reject(new TypeError('Native bridge unavailable'));
          return;
        }
        window.PalagramNative.request(url, method, body == null ? '' : String(body), id);
      }).catch(function (error) {
        // Если системный мост не смог, пробуем обычный fetch WebView,
        // но показываем обе причины, чтобы было видно, где именно сбой.
        if (!nativeFetch) throw error;
        return nativeFetch(input, init).catch(function (webError) {
          var bridge = error && error.message ? error.message : String(error);
          var web = webError && webError.message ? webError.message : String(webError);
          throw new TypeError('мост: ' + bridge + ' / web: ' + web);
        });
      });
    });
  };
})();
"""
    }
}
