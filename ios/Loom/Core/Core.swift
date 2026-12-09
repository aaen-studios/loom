import Foundation

#if LOOM_CORE
import LoomCore
#endif

/// The core, as the app sees it: frames go in with `send`, and come out through the
/// closure it was started with, on the core's own thread. Only JSON crosses
/// (core/README.md, "Between the app and the core"), and the pictures of a screen the
/// instance sends as binary messages, which the core hands on as they came.
protocol CoreLink: AnyObject, Sendable {
    func send(_ frame: JSON)
    func stop()
}

/// A picture the instance sent as a binary message (protocol.md, "computer.frame"): its
/// JSON head, which says whose screen and its size, and the JPEG.
struct Picture: Sendable {
    var head: JSON
    var jpeg: Data

    /// A binary message as the core hands it on: the head, a newline, then the JPEG.
    /// None for what isn't one.
    init?(message data: Data) {
        guard let nl = data.firstIndex(of: 0x0A),
              let head = try? JSON(parsing: data[data.startIndex..<nl]),
              !head["t"].text.isEmpty else { return nil }
        self.head = head
        jpeg = Data(data[data.index(after: nl)...])
    }

    init(head: JSON, jpeg: Data) {
        self.head = head
        self.jpeg = jpeg
    }
}

/// What the core says, handed from its thread to the main actor in batches, so a burst of
/// deltas is one redraw rather than hundreds. Of the pictures, only the newest of each
/// screen in a batch is handed on.
final class Inbox: @unchecked Sendable {
    private let lock = NSLock()
    private var frames: [JSON] = []
    private var pictures: [String: Picture] = [:]
    private var scheduled = false
    private let deliver: @MainActor ([JSON], [Picture]) -> Void

    init(deliver: @escaping @MainActor ([JSON], [Picture]) -> Void) {
        self.deliver = deliver
    }

    func push(_ frame: JSON) {
        lock.lock()
        frames.append(frame)
        schedule()
    }

    func push(_ picture: Picture) {
        lock.lock()
        pictures["\(picture.head["t"].text) \(picture.head["agent"].text)"] = picture
        schedule()
    }

    /// Called with the lock held, which it lets go.
    private func schedule() {
        let schedule = !scheduled
        scheduled = true
        lock.unlock()
        guard schedule else { return }
        DispatchQueue.main.async { [self] in
            lock.lock()
            let batch = frames
            let shown = Array(pictures.values)
            frames = []
            pictures = [:]
            scheduled = false
            lock.unlock()
            MainActor.assumeIsolated { deliver(batch, shown) }
        }
    }
}

#if LOOM_CORE
/// The Calx core, linked as a static library (LoomCore.xcframework), through its three C
/// functions.
final class CalxCore: CoreLink, @unchecked Sendable {
    private let handle: UnsafeMutablePointer<UInt8>
    private let inbox: Unmanaged<Inbox>
    private let lock = NSLock()
    private var stopped = false

    /// The Calx runtime starts once a process (docs/architecture.md, "The core's C boundary").
    private static let runtime: Void = calx_init()

    init(config: JSON, inbox: Inbox) {
        _ = CalxCore.runtime
        let ctx = Unmanaged.passRetained(inbox)
        self.inbox = ctx
        let bytes = config.encoded
        let raw = ctx.toOpaque().assumingMemoryBound(to: UInt8.self)
        handle = bytes.withUnsafeBytes { buf in
            loom_core_start(buf.bindMemory(to: UInt8.self).baseAddress, buf.count, { json, len, ctx in
                guard let json, let ctx else { return }
                let inbox = Unmanaged<Inbox>.fromOpaque(UnsafeRawPointer(ctx)).takeUnretainedValue()
                let buf = UnsafeBufferPointer(start: json, count: len)
                if let nl = buf.firstIndex(of: 0x0A), nl + 1 < len,
                   let head = try? JSON(parsing: Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: json), count: nl, deallocator: .none)),
                   !head["t"].text.isEmpty {
                    // A computer's screen or the browser's page, as the instance sent it.
                    let payload = Data(bytes: json.advanced(by: nl + 1), count: len - nl - 1)
                    inbox.push(Picture(head: head, jpeg: payload))
                    return
                }
                let data = Data(bytesNoCopy: UnsafeMutableRawPointer(mutating: json), count: len, deallocator: .none)
                if let frame = try? JSON(parsing: data) {
                    inbox.push(frame)
                }
            }, raw)
        }
    }

    func send(_ frame: JSON) {
        lock.lock()
        defer { lock.unlock() }
        guard !stopped else { return }
        let bytes = frame.encoded
        bytes.withUnsafeBytes { buf in
            loom_core_send(handle, buf.bindMemory(to: UInt8.self).baseAddress, buf.count)
        }
    }

    /// Stops the core. It waits for the core's threads, so nothing comes after it.
    func stop() {
        lock.lock()
        defer { lock.unlock() }
        guard !stopped else { return }
        stopped = true
        loom_core_stop(handle)
        inbox.release()
    }

    deinit { stop() }
}
#endif
