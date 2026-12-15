import Foundation
import Network

/// Крошечный HTTP-сервер на loopback-интерфейсе, отдающий встроенные файлы (`www`).
/// WKWebView считает `http://localhost` безопасным origin, поэтому работают
/// IndexedDB, fetch WASM, камера, микрофон и запись кружков.
///
/// Порт по возможности фиксированный: origin `http://localhost:<порт>` должен
/// оставаться одним и тем же между запусками, иначе IndexedDB и localStorage
/// (сессия, медиакэш) будут теряться при каждом перезапуске приложения.
final class LocalServer {
    static let preferredPort: UInt16 = 47820

    private let queue = DispatchQueue(label: "app.palagram.localserver")
    private let root: URL
    private var listener: NWListener?
    private(set) var port: UInt16 = 0

    init(root: URL) {
        self.root = root
    }

    deinit {
        listener?.cancel()
    }

    func start() throws {
        let preferred = NWEndpoint.Port(rawValue: LocalServer.preferredPort) ?? .any
        do {
            try startListener(on: preferred)
        } catch {
            try startListener(on: .any)
        }
    }

    func stop() {
        listener?.cancel()
        listener = nil
    }

    private func startListener(on requestedPort: NWEndpoint.Port) throws {
        let params = NWParameters.tcp
        params.allowLocalEndpointReuse = true
        params.requiredInterfaceType = .loopback
        let listener = try NWListener(using: params, on: requestedPort)

        let semaphore = DispatchSemaphore(value: 0)
        let lock = NSLock()
        var settled = false
        var failure: Error?
        var readyPort: UInt16 = 0

        listener.stateUpdateHandler = { state in
            switch state {
            case .ready:
                lock.lock()
                if !settled {
                    settled = true
                    readyPort = listener.port?.rawValue ?? requestedPort.rawValue
                    lock.unlock()
                    semaphore.signal()
                } else {
                    lock.unlock()
                }
            case .failed(let error), .waiting(let error):
                lock.lock()
                if !settled {
                    settled = true
                    failure = error
                    lock.unlock()
                    semaphore.signal()
                } else {
                    lock.unlock()
                }
            case .cancelled:
                lock.lock()
                if !settled {
                    settled = true
                    lock.unlock()
                    semaphore.signal()
                } else {
                    lock.unlock()
                }
            default:
                break
            }
        }
        listener.newConnectionHandler = { [weak self] connection in
            self?.accept(connection)
        }
        listener.start(queue: queue)
        _ = semaphore.wait(timeout: .now() + 4)

        lock.lock()
        let didSettle = settled
        let failed = failure
        let resolvedPort = readyPort
        lock.unlock()

        guard failed == nil, didSettle, resolvedPort != 0 else {
            listener.cancel()
            throw failed ?? NSError(
                domain: "app.palagram",
                code: 1,
                userInfo: [NSLocalizedDescriptionKey: "Локальный сервер не запустился"]
            )
        }
        self.listener = listener
        self.port = resolvedPort
    }

    private func accept(_ connection: NWConnection) {
        connection.start(queue: queue)
        readRequest(connection, buffer: Data())
    }

    private func readRequest(_ connection: NWConnection, buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) {
            [weak self] data, _, isComplete, error in
            guard let self = self else {
                connection.cancel()
                return
            }
            var buffer = buffer
            if let data = data, !data.isEmpty {
                buffer.append(data)
            }
            if let headerEnd = buffer.range(of: Data("\r\n\r\n".utf8)) {
                let head = buffer.subdata(in: 0..<headerEnd.lowerBound)
                self.respond(connection, head: head)
                return
            }
            if error != nil || isComplete || buffer.count > 64 * 1024 {
                connection.cancel()
                return
            }
            self.readRequest(connection, buffer: buffer)
        }
    }

    private func respond(_ connection: NWConnection, head: Data) {
        let text = String(data: head, encoding: .utf8) ?? ""
        guard let requestLine = text.components(separatedBy: "\r\n").first else {
            sendText(connection, status: 400, reason: "Bad Request", text: "Bad Request")
            return
        }
        let parts = requestLine.split(separator: " ")
        guard parts.count >= 2 else {
            sendText(connection, status: 400, reason: "Bad Request", text: "Bad Request")
            return
        }
        let method = parts[0].uppercased()
        guard method == "GET" || method == "HEAD" else {
            sendText(connection, status: 405, reason: "Method Not Allowed", text: "Method Not Allowed")
            return
        }
        let target = String(parts[1])
        let rawPath = target
            .split(separator: "?", maxSplits: 1, omittingEmptySubsequences: false)
            .first
            .map(String.init) ?? "/"
        let decoded = rawPath.removingPercentEncoding ?? rawPath
        var relative = decoded
        while relative.hasPrefix("/") {
            relative.removeFirst()
        }
        if relative.isEmpty {
            relative = "index.html"
        }
        let segments = relative.split(separator: "/").map(String.init)
        if segments.contains("..") || relative.contains("\\") || relative.contains("\0") {
            sendText(connection, status: 403, reason: "Forbidden", text: "Forbidden")
            return
        }
        var fileURL = root.appendingPathComponent(relative)
        var isDirectory: ObjCBool = false
        if !FileManager.default.fileExists(atPath: fileURL.path, isDirectory: &isDirectory) {
            if !relative.contains(".") {
                fileURL = root.appendingPathComponent("index.html")
            } else {
                sendText(connection, status: 404, reason: "Not Found", text: "Not Found")
                return
            }
        } else if isDirectory.boolValue {
            fileURL = root.appendingPathComponent("index.html")
        }
        guard let data = try? Data(contentsOf: fileURL, options: .mappedIfSafe) else {
            sendText(connection, status: 404, reason: "Not Found", text: "Not Found")
            return
        }
        let mime = LocalServer.mimeType(for: fileURL.pathExtension.lowercased())
        send(
            connection,
            status: 200,
            reason: "OK",
            mime: mime,
            body: method == "HEAD" ? Data() : data,
            contentLength: data.count
        )
    }

    private func sendText(_ connection: NWConnection, status: Int, reason: String, text: String) {
        let body = Data(text.utf8)
        send(
            connection,
            status: status,
            reason: reason,
            mime: "text/plain; charset=utf-8",
            body: body,
            contentLength: body.count
        )
    }

    private func send(
        _ connection: NWConnection,
        status: Int,
        reason: String,
        mime: String,
        body: Data,
        contentLength: Int
    ) {
        let header = "HTTP/1.1 \(status) \(reason)\r\n" +
            "Content-Type: \(mime)\r\n" +
            "Content-Length: \(contentLength)\r\n" +
            "Cache-Control: no-store\r\n" +
            "Connection: close\r\n\r\n"
        var payload = Data(header.utf8)
        if !body.isEmpty {
            payload.append(body)
        }
        connection.send(
            content: payload,
            contentContext: .defaultMessage,
            isComplete: true,
            completion: .contentProcessed { _ in
                connection.cancel()
            }
        )
    }

    static func mimeType(for ext: String) -> String {
        switch ext {
        case "html", "htm":
            return "text/html; charset=utf-8"
        case "js", "mjs":
            return "application/javascript; charset=utf-8"
        case "css":
            return "text/css; charset=utf-8"
        case "wasm":
            return "application/wasm"
        case "json":
            return "application/json; charset=utf-8"
        case "webmanifest":
            return "application/manifest+json; charset=utf-8"
        case "svg":
            return "image/svg+xml"
        case "png":
            return "image/png"
        case "jpg", "jpeg":
            return "image/jpeg"
        case "webp":
            return "image/webp"
        case "gif":
            return "image/gif"
        case "ico":
            return "image/x-icon"
        case "woff2":
            return "font/woff2"
        case "woff":
            return "font/woff"
        case "ttf":
            return "font/ttf"
        case "tgs":
            return "application/gzip"
        case "txt":
            return "text/plain; charset=utf-8"
        default:
            return "application/octet-stream"
        }
    }
}
