import Foundation
import WebKit

/// Сетевой слой для API бота: запросы к `tgbot.php` и `api.php` идут через
/// URLSession, а при сбое основного адреса повторяются по техническому имени
/// `server180.hosting.reg.ru` с заголовком Host (как в Android-версии).
final class ApiTransport {
    private let session: URLSession
    private let queue = DispatchQueue(label: "app.palagram.bridge", qos: .userInitiated)

    init() {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 12
        config.timeoutIntervalForResource = 20
        config.requestCachePolicy = .reloadIgnoringLocalCacheData
        self.session = URLSession(configuration: config)
    }

    func send(
        _ url: URL,
        method: String,
        body: String,
        attempt: Int = 0,
        completion: @escaping (Int?, String?, String?) -> Void
    ) {
        let useTechnical = attempt > 0
        let target: URL?
        if useTechnical {
            target = ApiTransport.technicalURL(from: url)
        } else {
            target = url
        }
        guard let target = target else {
            if attempt < 2 {
                queue.asyncAfter(deadline: .now() + 0.35) {
                    self.send(url, method: method, body: body, attempt: attempt + 1, completion: completion)
                }
            } else {
                completion(nil, nil, "Bad URL")
            }
            return
        }
        var request = URLRequest(url: target)
        request.httpMethod = method
        request.setValue("PalagramApp/iOS", forHTTPHeaderField: "User-Agent")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        if useTechnical {
            request.setValue("gramcord.online", forHTTPHeaderField: "Host")
        }
        if method != "GET" && method != "HEAD" {
            request.httpBody = body.data(using: .utf8)
            request.setValue("application/json; charset=utf-8", forHTTPHeaderField: "Content-Type")
        }
        let task = session.dataTask(with: request) { [weak self] data, response, error in
            guard let self = self else {
                completion(nil, nil, "Cancelled")
                return
            }
            let http = response as? HTTPURLResponse
            let text = data.flatMap { String(data: $0, encoding: .utf8) } ?? ""
            if let http = http {
                let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
                if trimmed.hasPrefix("{") {
                    completion(http.statusCode, text, nil)
                    return
                }
            }
            let reason: String
            if let error = error {
                reason = "\(type(of: error)): \(error.localizedDescription)"
            } else if let http = http {
                reason = "HTTP \(http.statusCode)"
            } else {
                reason = "NetworkError"
            }
            if attempt < 2 {
                let delay = attempt == 0 ? 0.35 : 0.9
                self.queue.asyncAfter(deadline: .now() + delay) {
                    self.send(url, method: method, body: body, attempt: attempt + 1, completion: completion)
                }
            } else {
                completion(nil, nil, reason)
            }
        }
        task.resume()
    }

    private static func technicalURL(from url: URL) -> URL? {
        var components = URLComponents(url: url, resolvingAgainstBaseURL: false)
        components?.scheme = "https"
        components?.host = "server180.hosting.reg.ru"
        return components?.url
    }
}

/// Принимает из JS запросы к API и возвращает ответ через
/// `window.__palagramNativeDone` / `window.__palagramNativeFail`.
@MainActor
final class NativeBridge: NSObject, WKScriptMessageHandler {
    private let transport = ApiTransport()
    var onResult: ((String, Int?, String?, String?) -> Void)?

    func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage
    ) {
        guard message.name == "palagramRequest",
              let dict = message.body as? [String: Any],
              let id = dict["id"] as? String,
              let rawUrl = dict["url"] as? String,
              let url = URL(string: rawUrl),
              url.scheme?.lowercased() == "https",
              url.host == "gramcord.online",
              url.path == "/palagram/tgbot.php" || url.path == "/palagram/api.php" else {
            return
        }
        let method = ((dict["method"] as? String) ?? "GET").uppercased()
        let body = (dict["body"] as? String) ?? ""
        let callback = onResult
        transport.send(url, method: method, body: body) { status, text, error in
            Task { @MainActor in
                callback?(id, status, text, error)
            }
        }
    }

    /// Скрипт выполняется до загрузки приложения: подменяет fetch для API бота
    /// (через нативный мост с запасным адресом) и перехватывает скачивание
    /// data:/blob: ссылок из интерфейса, передавая их частями.
    static let bridgeScript = """
    (function () {
      if (window.__palagramBridgeInstalled) return;
      window.__palagramBridgeInstalled = true;
      window.__palagramNative = 'ios';
      var nativeFetch = window.fetch ? window.fetch.bind(window) : null;
      var pending = {};
      var nextId = 1;
      function isApiUrl(url) {
        return url.indexOf('https://gramcord.online/palagram/tgbot.php') === 0 ||
          url.indexOf('https://gramcord.online/palagram/api.php') === 0;
      }
      window.__palagramNativeDone = function (id, status, body) {
        var entry = pending[id];
        delete pending[id];
        if (!entry) return;
        entry.resolve(new Response(body, {
          status: status,
          headers: { 'Content-Type': 'application/json; charset=utf-8' }
        }));
      };
      window.__palagramNativeFail = function (id, message) {
        var entry = pending[id];
        delete pending[id];
        if (!entry) return;
        if (!nativeFetch) {
          entry.reject(new TypeError(message || 'NetworkError'));
          return;
        }
        nativeFetch(entry.input, entry.init).then(entry.resolve, function (webError) {
          var web = webError && webError.message ? webError.message : String(webError);
          entry.reject(new TypeError('мост: ' + (message || 'ошибка') + ' / web: ' + web));
        });
      };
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
            var handler = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.palagramRequest;
            if (!handler) {
              if (nativeFetch) {
                nativeFetch(input, init).then(resolve, reject);
              } else {
                reject(new TypeError('Native bridge unavailable'));
              }
              return;
            }
            var id = 'r' + (nextId++) + '_' + Date.now().toString(36);
            pending[id] = { resolve: resolve, reject: reject, input: input, init: init };
            handler.postMessage({
              id: id,
              url: url,
              method: method,
              body: body == null ? '' : String(body)
            });
          });
        });
      };

      function postDownload(href, name) {
        var handler = window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.palagramDownload;
        if (!handler || href.indexOf('data:') !== 0) return;
        var chunkSize = 1024 * 1024;
        var total = Math.max(1, Math.ceil(href.length / chunkSize));
        var id = 'd' + Date.now().toString(36) + Math.random().toString(36).slice(2);
        for (var i = 0; i < total; i++) {
          handler.postMessage({
            id: id,
            name: name,
            index: i,
            total: total,
            chunk: href.slice(i * chunkSize, (i + 1) * chunkSize)
          });
        }
      }

      document.addEventListener('click', function (event) {
        var node = event.target;
        while (node && node.nodeType === 1) {
          var tag = node.tagName ? node.tagName.toLowerCase() : '';
          if (tag === 'a') break;
          node = node.parentNode;
        }
        if (!node || node.nodeType !== 1) return;
        var href = node.getAttribute && node.getAttribute('href');
        if (!href) return;
        var isData = href.indexOf('data:') === 0;
        var isBlob = href.indexOf('blob:') === 0 && node.hasAttribute && node.hasAttribute('download');
        if (!isData && !isBlob) return;
        event.preventDefault();
        var name = (node.getAttribute('download') || 'file').toString();
        if (isData) {
          postDownload(href, name);
          return;
        }
        fetch(href).then(function (r) { return r.blob(); }).then(function (blob) {
          return new Promise(function (resolve) {
            var reader = new FileReader();
            reader.onload = function () { resolve(reader.result); };
            reader.onerror = function () { resolve(null); };
            reader.readAsDataURL(blob);
          });
        }).then(function (dataUrl) {
          if (typeof dataUrl === 'string') postDownload(dataUrl, name);
        }).catch(function () {});
      }, true);
    })();
    """
}
