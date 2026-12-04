import Photos
import SwiftUI

/// The composer's + menu on an iPhone (docs/chat.md, "The composer's + menu"), as a system
/// sheet: medium and large, the system's grabber and background, the system's search
/// field, the newest photos in a row, and the desktop menu's groups as a list. Skills,
/// Routines and Recent files push their lists, with the system's back button.
struct PlusSheet: View {
    @Environment(Session.self) private var session
    @Environment(\.dismiss) private var dismiss
    /// What the person picked, for the composer to do.
    var take: (PlusTake) -> Void
    @State private var query = ""
    @State private var path: [PlusSub] = []
    /// The routine that asks "Run it now?" in its row, by id.
    @State private var confirm: String?
    @State private var searching = false
    var searchFirst = false

    var body: some View {
        let model = session.model
        NavigationStack(path: $path) {
            List {
                if query.isEmpty {
                    // The camera, then the newest photos, tight under the search, from the
                    // list's edge.
                    Section {
                        RecentPhotos { take(.photo($0)) } more: { take(.photos) } camera: { take(.camera) }
                            .listRowInsets(EdgeInsets(top: 0, leading: 0, bottom: 0, trailing: 0))
                            .listRowBackground(Color.clear)
                    }
                }
                let groups = model.plusGroups(query)
                if groups.isEmpty {
                    ContentUnavailableView.search(text: query.trimmingCharacters(in: .whitespaces))
                }
                ForEach(Array(groups.enumerated()), id: \.offset) { _, group in
                    Section {
                        ForEach(Array(group.enumerated()), id: \.offset) { _, row in self.row(row) }
                    }
                }
            }
            .listStyle(.insetGrouped)
            .listSectionSpacing(.compact)
            .contentMargins(.top, Tokens.Space.s, for: .scrollContent)
            .scrollContentBackground(.hidden)
            .searchable(text: $query, isPresented: $searching, placement: .navigationBarDrawer(displayMode: .always), prompt: "Find a file, skill or routine")
            .onSubmit(of: .search) {
                if let first = model.plusGroups(query).first?.first { pick(first) }
            }
            .navigationTitle("Add")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close", systemImage: "xmark") { dismiss() }
                }
            }
            .navigationDestination(for: PlusSub.self) { which in
                List {
                    sub(which)
                }
                .listStyle(.insetGrouped)
                .listSectionSpacing(.compact)
                .scrollContentBackground(.hidden)
                .navigationTitle(title(.open(which)))
                .navigationBarTitleDisplayMode(.inline)
            }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .onAppear {
            for f in model.loadPlus() { session.send(f) }
            if searchFirst { searching = true }
            // `-plus skills` or `-plus routines` at launch opens that list, for screenshots.
            let args = ProcessInfo.processInfo.arguments
            if let i = args.firstIndex(of: "-plus"), i + 1 < args.count, let which = ["skills": PlusSub.skills, "routines": .routines, "recent": .recent][args[i + 1]] {
                path = [which]
            }
        }
    }

    @ViewBuilder
    private func sub(_ which: PlusSub) -> some View {
        let rows = session.model.plusSub(which)
        if rows.isEmpty {
            switch which {
            case .recent: ContentUnavailableView("No files sent yet", systemImage: "doc")
            case .skills: ContentUnavailableView("No skills yet", systemImage: "book", description: Text("Make one in loom on your computer."))
            case .routines: ContentUnavailableView("No routines yet", systemImage: "clock", description: Text("Make one in Settings."))
            }
        }
        Section {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                self.row(row)
            }
        }
    }

    private func title(_ row: PlusRow) -> String {
        switch row {
        case .attach: "Files"
        case .emoji: "Emoji"
        case .open(.recent): "Recent files"
        case .open(.skills): "Skills"
        case .open(.routines): "Routines"
        case .file(let f): middleCut(f.file.name)
        case .skill(let k): k.name
        case .routine(let r): r.name
        case .boards: "Boards"
        case .startT3: "Start a T3 thread"
        }
    }

    private func icon(_ row: PlusRow) -> String {
        switch row {
        case .attach: "folder"
        case .emoji: "face.smiling"
        case .open(.recent): "clock.arrow.circlepath"
        case .open(.skills), .skill: "book"
        case .open(.routines), .routine: "clock"
        case .file(let f): f.file.isImage ? "photo" : "doc.text"
        case .boards: "square.3.layers.3d"
        case .startT3: "plus.bubble"
        }
    }

    /// The grey line under a row, and its colour.
    private func detail(_ row: PlusRow) -> (String, Color)? {
        let model = session.model
        switch row {
        case .file(let f): return (When.time(f.at), P.ink3)
        case .skill(let k): return k.description.isEmpty ? nil : (k.description, P.ink3)
        case .routine(let r):
            let (went, bad) = r.went
            let other = r.agent != model.selected ? model.agent(r.agent)?.name : nil
            return (other.map { "\($0) · \(went)" } ?? went, bad ? P.bad : P.ink3)
        default: return nil
        }
    }

    @ViewBuilder
    private func row(_ row: PlusRow) -> some View {
        if case .routine(let r) = row, confirm == r.id {
            HStack(spacing: Tokens.Space.s) {
                Text("Run \(r.name) now?").font(Fonts.small).foregroundStyle(P.ink).lineLimit(1)
                Spacer()
                Button("Cancel") { confirm = nil }.buttonStyle(.borderless)
                Button("Run") {
                    session.send(session.model.runRoutine(r.id))
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .tint(P.button)
                .foregroundStyle(P.buttonInk)
            }
        } else if case .open(let which) = row {
            // A list of its own: pushed, with the system's chevron.
            NavigationLink(value: which) { label(row) }
        } else {
            Button {
                pick(row)
            } label: {
                label(row)
            }
            .foregroundStyle(P.ink)
        }
    }

    private func label(_ row: PlusRow) -> some View {
        HStack(spacing: Tokens.Space.m) {
            Image(systemName: icon(row)).font(.system(size: 17)).foregroundStyle(P.ink2).frame(width: 26)
            VStack(alignment: .leading, spacing: 1) {
                Text(title(row)).font(Fonts.ui(Tokens.PhoneSize.body)).foregroundStyle(P.ink)
                if let d = detail(row) {
                    Text(d.0).font(Fonts.small).foregroundStyle(d.1)
                }
            }
            .lineLimit(1)
        }
        .accessibilityElement(children: .combine)
    }

    private func pick(_ row: PlusRow) {
        switch row {
        case .attach: take(.files)
        case .emoji: take(.emoji)
        case .open(let which): path = [which]
        case .file(let f): take(.sent(f.file))
        case .skill(let k): take(.skill(k.name))
        case .routine(let r): confirm = r.id
        case .boards: take(.boards)
        case .startT3: take(.startT3)
        }
    }
}

/// What the + sheet asks the composer to do.
enum PlusTake {
    case photos
    case emoji
    case photo(PHAsset)
    case files
    case sent(FileRef)
    case skill(String)
    /// A board of the person's Acta, on a screen of its own.
    case boards
    /// The sheet that starts a T3 thread.
    case startT3
    /// The camera, for a photo or a video (LOO-584).
    case camera
}

/// The newest photos on the phone, a row of them to tap, after a tile for the camera and
/// one that opens the system's photo picker. Only once the person lets loom see their
/// photos; before, the two tiles alone.
private struct RecentPhotos: View {
    var pick: (PHAsset) -> Void
    var more: () -> Void
    var camera: () -> Void
    @State private var assets: [PHAsset] = []
    @State private var thumbs: [String: UIImage] = [:]
    private static let side: CGFloat = 76

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                tile("Camera", icon: "camera", action: camera)
                tile("Photos", icon: "photo.on.rectangle", action: more)
                ForEach(assets, id: \.localIdentifier) { a in
                    Button {
                        pick(a)
                    } label: {
                        Group {
                            if let image = thumbs[a.localIdentifier] {
                                Image(uiImage: image).resizable().scaledToFill()
                            } else {
                                Color(uiColor: .secondarySystemGroupedBackground)
                            }
                        }
                        .frame(width: Self.side, height: Self.side)
                        .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Photo")
                }
            }
        }
        // From the list's edge, as its rows are, and past it as it scrolls.
        .scrollClipDisabled()
        .task { await load() }
    }

    private func tile(_ title: String, icon: String, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            VStack(spacing: 4) {
                Image(systemName: icon).font(.system(size: 20))
                Text(title).font(Fonts.caption)
            }
            .foregroundStyle(P.ink)
            .frame(width: Self.side, height: Self.side)
            .background(Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
    }

    private func load() async {
        var status = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        if status == .notDetermined {
            status = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        }
        guard status == .authorized || status == .limited else { return }
        let options = PHFetchOptions()
        options.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        options.fetchLimit = 12
        let found = PHAsset.fetchAssets(with: .image, options: options)
        var list: [PHAsset] = []
        found.enumerateObjects { a, _, _ in list.append(a) }
        assets = list
        let scale = UIScreen.main.scale
        let size = CGSize(width: Self.side * scale, height: Self.side * scale)
        let request = PHImageRequestOptions()
        request.deliveryMode = .opportunistic
        request.isNetworkAccessAllowed = true
        for a in list {
            let id = a.localIdentifier
            PHImageManager.default().requestImage(for: a, targetSize: size, contentMode: .aspectFill, options: request) { image, _ in
                guard let image else { return }
                Task { @MainActor in thumbs[id] = image }
            }
        }
    }
}

