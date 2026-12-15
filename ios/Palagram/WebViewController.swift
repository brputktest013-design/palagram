import UIKit
import WebKit

@MainActor
final class WeakScriptHandler: NSObject, WKScriptMessageHandler {
    weak var target: WKScriptMessageHandler?

    init(_ target: WKScriptMessageHandler) {
        self.target = target
        super.init()
    }

    func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage
    ) {
        target?.userContentController(userContentController, didReceive: message)
    }
}

@MainActor
final class WebViewController: UIViewController {
    private struct DownloadAssembly {
        var name: String
        var total: Int
        var parts: [Int: String]
    }

    private var webView: WKWebView!
    private var server: LocalServer?
    private let bridge = NativeBridge()
    private var downloadAssemblies: [String: DownloadAssembly] = [:]
    private var pendingPromptCompletion: ((String?) -> Void)?

    override func viewDidLoad() {
        super.viewDidLoad()
        let background = UIColor(red: 5.0 / 255.0, green: 5.0 / 255.0, blue: 6.0 / 255.0, alpha: 1)
        view.backgroundColor = background

        let config = makeConfiguration()
        let web = WKWebView(frame: view.bounds, configuration: config)
        web.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        web.navigationDelegate = self
        web.uiDelegate = self
        web.scrollView.contentInsetAdjustmentBehavior = .never
        web.scrollView.keyboardDismissMode = .interactive
        web.scrollView.backgroundColor = background
        web.isOpaque = false
        web.backgroundColor = background
        web.allowsBackForwardNavigationGestures = true
        #if DEBUG
        if #available(iOS 16.4, *) {
            web.isInspectable = true
        }
        #endif
        view.addSubview(web)
        self.webView = web
        bridge.onResult = { [weak self] id, status, text, error in
            guard let self = self else { return }
            if let status = status, let text = text {
                self.sendNativeCallback("__palagramNativeDone", arguments: [id, status, text])
            } else {
                self.sendNativeCallback("__palagramNativeFail", arguments: [id, error ?? "NetworkError"])
            }
        }
        startContent()
    }

    private func sendNativeCallback(_ name: String, arguments: [Any]) {
        guard let data = try? JSONSerialization.data(withJSONObject: arguments, options: []),
              let json = String(data: data, encoding: .utf8) else {
            return
        }
        let script = "window.\(name) && window.\(name).apply(null, \(json));"
        webView.evaluateJavaScript(script, completionHandler: nil)
    }

    override var preferredStatusBarStyle: UIStatusBarStyle {
        .lightContent
    }

    override var prefersHomeIndicatorAutoHidden: Bool {
        false
    }

    private func makeConfiguration() -> WKWebViewConfiguration {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        config.allowsInlineMediaPlayback = true
        config.mediaTypesRequiringUserActionForPlayback = []
        config.preferences.javaScriptCanOpenWindowsAutomatically = true
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "1.0"
        config.applicationNameForUserAgent = "PalagramIOS/\(version)"
        config.defaultWebpagePreferences.allowsContentJavaScript = true

        let controller = WKUserContentController()
        controller.add(bridge, contentWorld: .page, name: "palagramRequest")
        controller.add(WeakScriptHandler(self), contentWorld: .page, name: "palagramDownload")
        controller.addUserScript(
            WKUserScript(
                source: NativeBridge.bridgeScript,
                injectionTime: .atDocumentStart,
                forMainFrameOnly: true
            )
        )
        config.userContentController = controller
        return config
    }

    private func startContent() {
        guard let www = Bundle.main.resourceURL?.appendingPathComponent("www"),
              FileManager.default.fileExists(
                  atPath: www.appendingPathComponent("index.html").path
              ) else {
            showFatal("В приложении нет встроенных файлов.")
            return
        }
        do {
            let server = LocalServer(root: www)
            try server.start()
            self.server = server
            let stamp = Int(Date().timeIntervalSince1970)
            guard let url = URL(string: "http://localhost:\(server.port)/index.html?app=ios&v=\(stamp)") else {
                showFatal("Не удалось сформировать адрес приложения.")
                return
            }
            webView.load(URLRequest(url: url))
        } catch {
            // Резервный вариант, если локальный сервер не поднялся.
            let index = www.appendingPathComponent("index.html")
            webView.loadFileURL(index, allowingReadAccessTo: www)
        }
    }

    private func showFatal(_ message: String) {
        let html = """
        <!doctype html><html><head><meta name="viewport" content="width=device-width,initial-scale=1">
        <style>body{margin:0;background:#050506;color:#fff;font-family:-apple-system,sans-serif;display:grid;place-items:center;height:100vh;text-align:center;padding:24px}small{color:#9a9aa2}</style>
        </head><body><div><h2>Palagram</h2><p>\(message)</p><small>Переустановите приложение.</small></div></body></html>
        """
        webView.loadHTMLString(html, baseURL: nil)
    }

    /* ------------------------------ скачивание --------------------------- */

    private func handleDownload(href: String, name: String) {
        let safeName = WebViewController.sanitize(name)
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            guard let data = WebViewController.decodeDataURL(href) else { return }
            let url = FileManager.default.temporaryDirectory.appendingPathComponent(safeName)
            do {
                try data.write(to: url, options: .atomic)
            } catch {
                return
            }
            Task { @MainActor in
                guard let self = self else { return }
                let activity = UIActivityViewController(activityItems: [url], applicationActivities: nil)
                if let popover = activity.popoverPresentationController {
                    popover.sourceView = self.view
                    popover.sourceRect = CGRect(
                        x: self.view.bounds.midX,
                        y: self.view.bounds.midY,
                        width: 1,
                        height: 1
                    )
                    popover.permittedArrowDirections = []
                }
                self.present(activity, animated: true)
            }
        }
    }

    static func decodeDataURL(_ href: String) -> Data? {
        guard href.hasPrefix("data:"), let comma = href.firstIndex(of: ",") else {
            return nil
        }
        let metaStart = href.index(href.startIndex, offsetBy: 5)
        let meta = String(href[metaStart..<comma])
        let payload = String(href[href.index(after: comma)...])
        if meta.contains(";base64") {
            return Data(base64Encoded: payload, options: .ignoreUnknownCharacters)
        }
        return payload.removingPercentEncoding?.data(using: .utf8) ?? payload.data(using: .utf8)
    }

    static func sanitize(_ name: String) -> String {
        let base = (name as NSString).lastPathComponent
        let cleaned = base
            .components(separatedBy: CharacterSet(charactersIn: "/\\:*?\"<>|\0"))
            .joined(separator: "_")
            .trimmingCharacters(in: .whitespacesAndNewlines)
        return cleaned.isEmpty ? "file" : cleaned
    }

    private func presentAlert(title: String, message: String, ok: String = "ОК", cancel: String? = nil, completion: @escaping (Bool) -> Void) {
        guard presentedViewController == nil else {
            completion(cancel == nil)
            return
        }
        let alert = UIAlertController(title: title, message: message, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: ok, style: .default) { _ in completion(true) })
        if let cancel = cancel {
            alert.addAction(UIAlertAction(title: cancel, style: .cancel) { _ in completion(false) })
        }
        present(alert, animated: true)
    }
}

/* ------------------------------- JS-диалоги ----------------------------- */

extension WebViewController: WKUIDelegate {
    func webView(
        _ webView: WKWebView,
        runJavaScriptAlertPanelWithMessage message: String,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping () -> Void
    ) {
        presentAlert(title: "Palagram", message: message) { _ in completionHandler() }
    }

    func webView(
        _ webView: WKWebView,
        runJavaScriptConfirmPanelWithMessage message: String,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping (Bool) -> Void
    ) {
        presentAlert(title: "Palagram", message: message, ok: "ОК", cancel: "Отмена", completion: completionHandler)
    }

    func webView(
        _ webView: WKWebView,
        runJavaScriptTextInputPanelWithPrompt prompt: String,
        defaultText: String?,
        initiatedByFrame frame: WKFrameInfo,
        completionHandler: @escaping (String?) -> Void
    ) {
        guard presentedViewController == nil else {
            completionHandler(defaultText)
            return
        }
        pendingPromptCompletion = completionHandler
        let alert = UIAlertController(title: "Palagram", message: prompt, preferredStyle: .alert)
        alert.addTextField { field in
            field.text = defaultText
        }
        alert.addAction(UIAlertAction(title: "ОК", style: .default) { [weak self] _ in
            let text = alert.textFields?.first?.text
            let completion = self?.pendingPromptCompletion
            self?.pendingPromptCompletion = nil
            completion?(text)
        })
        alert.addAction(UIAlertAction(title: "Отмена", style: .cancel) { [weak self] _ in
            let completion = self?.pendingPromptCompletion
            self?.pendingPromptCompletion = nil
            completion?(nil)
        })
        present(alert, animated: true)
    }

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if navigationAction.targetFrame == nil, let url = navigationAction.request.url {
            let scheme = url.scheme?.lowercased() ?? ""
            if scheme == "http" || scheme == "https" || scheme == "mailto" || scheme == "tel" || scheme == "tg" {
                UIApplication.shared.open(url, options: [:], completionHandler: nil)
            }
        }
        return nil
    }

    func webView(
        _ webView: WKWebView,
        requestMediaCapturePermissionFor origin: WKSecurityOrigin,
        initiatedByFrame frame: WKFrameInfo,
        type: WKMediaCaptureType,
        decisionHandler: @escaping (WKPermissionDecision) -> Void
    ) {
        if origin.host == "localhost" || origin.host == "127.0.0.1" {
            decisionHandler(.grant)
        } else {
            decisionHandler(.deny)
        }
    }
}

/* ------------------------------ навигация ------------------------------- */

extension WebViewController: WKNavigationDelegate {
    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.allow)
            return
        }
        let scheme = url.scheme?.lowercased() ?? ""
        if scheme == "about" {
            decisionHandler(.allow)
            return
        }
        if let host = url.host, host == "localhost" || host == "127.0.0.1" {
            decisionHandler(.allow)
            return
        }
        if scheme == "data" || scheme == "blob" {
            if navigationAction.shouldPerformDownload {
                handleDownload(href: url.absoluteString, name: "file")
            }
            decisionHandler(.cancel)
            return
        }
        if scheme == "http" || scheme == "https" || scheme == "mailto" || scheme == "tel" || scheme == "tg" {
            UIApplication.shared.open(url, options: [:], completionHandler: nil)
        }
        decisionHandler(.cancel)
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationResponse: WKNavigationResponse,
        decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void
    ) {
        if !navigationResponse.isForMainFrame, let http = navigationResponse.response as? HTTPURLResponse {
            let disposition = http.value(forHTTPHeaderField: "Content-Disposition") ?? ""
            if disposition.lowercased().contains("attachment") {
                decisionHandler(.cancel)
                return
            }
        }
        decisionHandler(.allow)
    }
}

/* --------------------------- сообщения из JS ----------------------------- */

extension WebViewController: WKScriptMessageHandler {
    func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage
    ) {
        guard message.name == "palagramDownload",
              let body = message.body as? [String: Any] else {
            return
        }
        if let href = body["href"] as? String {
            let name = (body["name"] as? String) ?? "file"
            handleDownload(href: href, name: name)
            return
        }
        guard let id = body["id"] as? String,
              let chunk = body["chunk"] as? String,
              let index = body["index"] as? Int,
              let total = body["total"] as? Int,
              total > 0, index >= 0, index < total else {
            return
        }
        let name = (body["name"] as? String) ?? "file"
        var assembly = downloadAssemblies[id] ?? DownloadAssembly(name: name, total: total, parts: [:])
        assembly.parts[index] = chunk
        if assembly.parts.count >= total {
            downloadAssemblies.removeValue(forKey: id)
            var href = ""
            for partIndex in 0..<total {
                if let part = assembly.parts[partIndex] {
                    href += part
                }
            }
            handleDownload(href: href, name: assembly.name)
        } else {
            downloadAssemblies[id] = assembly
        }
    }
}
