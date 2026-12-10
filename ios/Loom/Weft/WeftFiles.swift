import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

// Files in views (docs/weft-spec.md, "Files"): a file field and a box that takes files,
// each opening the system's menu, Photo Library, Take Photo and Choose File (LOO-656,
// option A), with what's picked written into the composer's outbox and sent to the chat
// as a `files` act. The session sends each up as the composer's attachments go, and once
// they're all up, gives them to the field and sends them on as what takes them says
// (WeftModel.swift, `viewGiven`), as desktop/src/weft/draw.rs has it.

enum WeftFiles {
    /// The most files a view takes at once, and the most bytes of each.
    static let most = 10
    static let bytesMost = 25_000_000

    /// Whether `accept` (`image/*,.csv`, as the tree has it) takes a file called `name`, by
    /// its ending and the type that ending has. An empty one takes any.
    static func accepts(_ accept: String, name: String) -> Bool {
        let parts = parts(accept)
        if parts.isEmpty { return true }
        let lower = name.lowercased()
        let type = mime(lower)
        return parts.contains { p in
            if p.hasPrefix(".") { return lower.hasSuffix(p) }
            if p.hasSuffix("/*") { return type.split(separator: "/").first.map(String.init) == String(p.dropLast(2)) }
            return type == p
        }
    }

    /// The type a file's name says it is, by its ending, as the instance would take it.
    static func mime(_ name: String) -> String {
        let ext = name.split(separator: ".").last.map { $0.lowercased() } ?? ""
        switch ext {
        case "jpg", "jpeg": return "image/jpeg"
        case "png": return "image/png"
        case "gif": return "image/gif"
        case "webp": return "image/webp"
        case "heic": return "image/heic"
        case "heif": return "image/heif"
        case "avif": return "image/avif"
        case "tif", "tiff": return "image/tiff"
        case "bmp": return "image/bmp"
        case "svg": return "image/svg+xml"
        case "csv": return "text/csv"
        case "json": return "application/json"
        case "txt", "md": return "text/plain"
        case "pdf": return "application/pdf"
        case "mp3": return "audio/mpeg"
        case "wav": return "audio/wav"
        case "mp4": return "video/mp4"
        case "mov": return "video/quicktime"
        default: return "application/octet-stream"
        }
    }

    /// What a list of files says in one line: the one's name, or how many.
    static func said(_ files: [JSON]) -> String {
        switch files.count {
        case 0: return ""
        case 1: return files[0]["name"].string ?? "file"
        default:
            let pictures = files.allSatisfy { $0["mime"].text.hasPrefix("image/") }
            return "\(files.count) \(pictures ? "photos" : "files")"
        }
    }

    /// What a field that's empty says: the agent's words, or what it takes.
    static func hint(_ accept: String, multiple: Bool, placeholder: String) -> String {
        if !placeholder.isEmpty { return placeholder }
        let p = parts(accept)
        let pictures = !p.isEmpty && p.allSatisfy { $0.hasPrefix("image/") }
        switch (pictures, multiple) {
        case (true, true): return "Choose photos"
        case (true, false): return "Choose a photo"
        case (false, true): return "Choose files"
        case (false, false): return "Choose a file"
        }
    }

    /// Whether it takes a photo, so the menu offers Photo Library and Take Photo.
    static func takesPhotos(_ accept: String) -> Bool {
        let p = parts(accept)
        return p.isEmpty || p.contains { $0.hasPrefix("image/") || mime($0).hasPrefix("image/") }
    }

    /// The types Files offers for `accept`: any, or each part's.
    static func types(_ accept: String) -> [UTType] {
        let out: [UTType] = parts(accept).compactMap { p in
            if p.hasPrefix(".") { return UTType(filenameExtension: String(p.dropFirst())) }
            switch p {
            case "image/*": return .image
            case "audio/*": return .audio
            case "video/*": return .movie
            case "text/*": return .text
            default: return UTType(mimeType: p)
            }
        }
        return out.isEmpty ? [.item] : out
    }

    /// The files of `paths` a field or a box takes: of a kind it takes, 25 MB at most
    /// each, 10 at most, one unless it takes more.
    static func taken(_ paths: [String], accept: String, multiple: Bool) -> [String] {
        let fit = paths.filter { p in
            let size = (try? FileManager.default.attributesOfItem(atPath: p)[.size] as? Int) ?? nil
            return accepts(accept, name: (p as NSString).lastPathComponent) && size.map { $0 <= bytesMost } == true
        }
        return Array(fit.prefix(multiple ? most : 1))
    }

    /// What takes files in a node, as a pick tells the app: its view's state, the node,
    /// the kinds it takes, whether more than one, and where they go.
    @MainActor
    static func spec(_ ui: WeftUi, node: String, accept: String, multiple: Bool, to: WFilesTo) -> [String: JSON] {
        ["key": JSON(ui.id), "node": JSON(node), "accept": JSON(accept), "multiple": .bool(multiple), "to": to.json]
    }

    /// Where a file field's files go: its logic's handler, the field the view keeps, or
    /// the form it's in. None for one that takes none.
    static func fieldTo(_ n: WNode, inForm: Bool) -> WFilesTo? {
        if let h = n.on { return .handler(h) }
        if let k = n.keep { return .keep(k) }
        return inForm ? .form : nil
    }

    private static func parts(_ accept: String) -> [String] {
        accept.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces).lowercased() }.filter { !$0.isEmpty }
    }

    /// Files picked in `ui`, each at a path here, going to the chat as a `files` act for
    /// what `spec` says takes them.
    @MainActor
    static func send(_ ui: WeftUi, spec: [String: JSON], paths: [String]) {
        WeftUi.hold(ui)
        var v = spec
        v["paths"] = JSON(paths)
        ui.act(WAct(action: "files", value: .object(v), node: spec["node"]?.text ?? ""))
    }

    /// A photo's bytes as a JPEG in a folder of its own in the outbox, as the composer
    /// writes them, off the main thread.
    @MainActor
    static func jpeg(_ data: Data, name: String) async -> String? {
        let folder = Composer.outbox().appendingPathComponent(UUID().uuidString, isDirectory: true)
        let url = folder.appendingPathComponent(name)
        guard (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil else { return nil }
        let made = await Task.detached(priority: .userInitiated) { Pictures.jpeg(data, to: url) }.value
        return made ? url.path : nil
    }

    #if DEBUG
    @MainActor private static var launchPicked = false

    /// With no one to tap, `-pick a,b,…` is the person's pick in the first file field
    /// drawn, each a path or one of the sample's pictures (`sample-dusk`), made a JPEG
    /// as Photo Library's are, for screenshots of one picked.
    @MainActor
    static func pickFromLaunch(_ ui: WeftUi, spec: [String: JSON]) async {
        let args = ProcessInfo.processInfo.arguments
        guard !launchPicked, let i = args.firstIndex(of: "-pick"), i + 1 < args.count else { return }
        launchPicked = true
        var paths: [String] = []
        for (k, item) in args[i + 1].split(separator: ",").map(String.init).enumerated() {
            guard let from = item.hasPrefix("sample-") ? Sample.picture(item) : item,
                  let data = FileManager.default.contents(atPath: from),
                  let p = await jpeg(data, name: "photo-\(k + 1).jpg")
            else { continue }
            paths.append(p)
        }
        if !paths.isEmpty { send(ui, spec: spec, paths: paths) }
    }
    #endif
}

extension WeftUi {
    private final class Held {
        weak var ui: WeftUi?
        init(_ ui: WeftUi) { self.ui = ui }
    }

    /// Each view state files were picked in, by its id, until they're given back.
    private static var held: [String: Held] = [:]

    /// Keeps a way back to `ui` for the files picked in it.
    static func hold(_ ui: WeftUi) {
        held = held.filter { $0.value.ui != nil }
        held[ui.id] = Held(ui)
    }

    /// The files field `node` of the view state `key` now has, as the view gets them,
    /// with each picture's own file here, drawn small in it until the view's pictures
    /// have it.
    static func give(_ key: String, node: String, files: [JSON], local: [String: String]) {
        guard let ui = held[key]?.ui else { return }
        ui.values[node] = .array(files)
        ui.local.merge(local) { _, b in b }
        keepUnsent(ui)
    }
}

/// The system's pull-down menu of a file field or a box that takes files: Photo Library,
/// Take Photo and Choose File, as Safari's file field has them, the photos as far as what
/// it takes allows. What's picked goes to the chat as a `files` act.
struct WPickMenu<Face: View>: View {
    let spec: [String: JSON]
    let accept: String
    let multiple: Bool
    let ui: WeftUi
    @ViewBuilder let face: () -> Face

    @State private var choosingPhotos = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var choosingFiles = false
    @State private var shooting = false
    @State private var cameraOff = false

    var body: some View {
        Menu {
            if WeftFiles.takesPhotos(accept) {
                Button { choosingPhotos = true } label: { Label("Photo Library", systemImage: "photo.on.rectangle") }
                Button { openCamera() } label: { Label("Take Photo", systemImage: "camera") }
            }
            Button { choosingFiles = true } label: { Label("Choose File", systemImage: "folder") }
        } label: {
            face()
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuOrder(.fixed)
        .photosPicker(isPresented: $choosingPhotos, selection: $photos, maxSelectionCount: multiple ? WeftFiles.most : 1, matching: .images)
        .onChange(of: photos) { _, items in
            guard !items.isEmpty else { return }
            photos = []
            Task { await took(items) }
        }
        .fileImporter(isPresented: $choosingFiles, allowedContentTypes: WeftFiles.types(accept), allowsMultipleSelection: multiple) { result in
            guard case .success(let urls) = result else { return }
            chose(urls)
        }
        .fullScreenCover(isPresented: $shooting) {
            CameraPicker(photosOnly: true, took: { t in
                shooting = false
                guard case .photo(let data, _) = t.kind else { return }
                Task {
                    if let p = await WeftFiles.jpeg(data, name: "Photo \(Composer.stamp()).jpg") {
                        send([p])
                    } else {
                        say("That photo couldn't be read.")
                    }
                }
            }, cancel: { shooting = false })
            .ignoresSafeArea()
        }
        .alert("Camera access is off for loom", isPresented: $cameraOff) {
            Button("Open Settings") { Camera.openSettings() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func openCamera() {
        Task {
            switch await Camera.access() {
            case .allowed: shooting = true
            case .refused: cameraOff = true
            case .none: say("This iPhone has no camera.")
            }
        }
    }

    /// Photos from the library, each as a JPEG, as the composer's go.
    private func took(_ items: [PhotosPickerItem]) async {
        let stamp = Composer.stamp()
        var paths: [String] = []
        for (i, item) in items.prefix(multiple ? WeftFiles.most : 1).enumerated() {
            let name = items.count > 1 ? "Photo \(stamp)-\(i + 1).jpg" : "Photo \(stamp).jpg"
            guard let data = try? await item.loadTransferable(type: Data.self), let p = await WeftFiles.jpeg(data, name: name) else { continue }
            paths.append(p)
        }
        if paths.count < items.count { say(paths.isEmpty ? "Those photos couldn't be read." : "\(items.count - paths.count) of the photos couldn't be read.") }
        if !paths.isEmpty { send(paths) }
    }

    /// Files from Files, copied in first, since their own place is only open for a moment.
    private func chose(_ urls: [URL]) {
        var paths: [String] = []
        for url in urls {
            let open = url.startAccessingSecurityScopedResource()
            defer { if open { url.stopAccessingSecurityScopedResource() } }
            let folder = Composer.outbox().appendingPathComponent(UUID().uuidString, isDirectory: true)
            let copy = folder.appendingPathComponent(url.lastPathComponent)
            do {
                try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
                try FileManager.default.copyItem(at: url, to: copy)
                paths.append(copy.path)
            } catch {
                say("\(url.lastPathComponent) couldn't be read.")
            }
        }
        let taken = WeftFiles.taken(paths, accept: accept, multiple: multiple)
        if taken.isEmpty {
            if !paths.isEmpty { say(accept.isEmpty ? "Those files are over 25 MB." : "It takes \(accept), 25 MB at most.") }
            return
        }
        send(taken)
    }

    private func send(_ paths: [String]) {
        WeftFiles.send(ui, spec: spec, paths: paths)
    }

    private func say(_ words: String) {
        ui.act(WAct(action: "notice", value: JSON(words)))
    }
}

/// A file field: a paperclip and what it takes, or the files in it, pictures small, with
/// × to clear them, drawn as the other fields are; a tap opens the menu (LOO-656, A).
struct WFileField: View {
    let node: WNode
    let input: WInput
    let ctx: WCtx

    var body: some View {
        let files = shown
        let to = WeftFiles.fieldTo(node, inForm: ctx.form != nil)
        WeftLeafLayout(least: 0, flexible: true) {
            HStack(spacing: 8) {
                if let to, !node.disabled {
                    WPickMenu(spec: WeftFiles.spec(ctx.ui, node: node.id, accept: input.accept, multiple: input.multiple, to: to),
                              accept: input.accept, multiple: input.multiple, ui: ctx.ui) {
                        face(files).contentShape(Rectangle())
                    }
                    .accessibilityLabel(WeftFiles.hint(input.accept, multiple: input.multiple, placeholder: input.placeholder))
                } else {
                    face(files)
                }
                if !files.isEmpty && !node.disabled {
                    Button(action: clear) {
                        Image(systemName: "xmark")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(P.ink3)
                            .frame(width: 22, height: 22)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Clear")
                }
            }
            .frame(maxHeight: .infinity)
        }
        // The tree's own files win once they change, as the view kept or its logic set them.
        .onChange(of: input.files) { ctx.ui.values[node.id] = nil }
        .task {
            #if DEBUG
            if let to, !node.disabled {
                await WeftFiles.pickFromLaunch(ctx.ui, spec: WeftFiles.spec(ctx.ui, node: node.id, accept: input.accept, multiple: input.multiple, to: to))
            }
            #endif
        }
    }

    /// The files it has: as the person picked them here, or as its tree says.
    private var shown: [JSON] {
        if !node.disabled, case .array(let a)? = ctx.ui.values[node.id] { return a }
        return input.files
    }

    private func face(_ files: [JSON]) -> some View {
        let t = ctx.text
        return HStack(spacing: 8) {
            if files.isEmpty {
                Image(systemName: "paperclip")
                    .font(.system(size: 13))
                    .foregroundStyle(P.ink3)
                Text(WeftFiles.hint(input.accept, multiple: input.multiple, placeholder: input.placeholder))
                    .foregroundStyle(P.ink3)
            } else {
                ForEach(Array(files.prefix(4).enumerated()), id: \.offset) { _, f in
                    let sha = f["file"].text
                    if f["mime"].text.hasPrefix("image/") {
                        WThumb(path: ctx.ui.local[sha] ?? ctx.files[sha])
                    } else {
                        Image(systemName: "doc").font(.system(size: 13)).foregroundStyle(P.ink3)
                    }
                }
                Text(WeftFiles.said(files)).foregroundStyle(t.fg)
            }
        }
        .font(weftFont(t.size, t.weight, mono: t.mono))
        .lineLimit(1)
        .truncationMode(.middle)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
    }

    private func clear() {
        ctx.ui.values[node.id] = .array([])
        if let h = node.on {
            ctx.ui.act(.event(node.id, h, .array([])))
        } else if let k = node.keep {
            ctx.ui.act(.keep(k, .array([])))
        }
    }
}

/// A picture in a file field, 20 points, decoded off the main thread.
struct WThumb: View {
    let path: String?
    @State private var image: UIImage?

    var body: some View {
        Group {
            if let image {
                Image(uiImage: image).resizable().scaledToFill()
            } else {
                P.raised2
            }
        }
        .frame(width: 20, height: 20)
        .clipShape(RoundedRectangle(cornerRadius: 4, style: .continuous))
        .task(id: path) {
            guard let path else { return }
            image = Pictures.kept(path, side: 20)
            if image == nil { image = await Pictures.load(path, side: 20) }
        }
    }
}
