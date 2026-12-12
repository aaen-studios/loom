import SwiftUI
import UniformTypeIdentifiers

/// The agents and group chats, as the desktop's sidebar lists them (docs/chat.md, "The
/// sidebar"): the pinned agents as cards, who's waiting on the person, then one list of
/// agents and group chats in the person's order with the folders in it, which a long
/// press and a drag rearranges, and the hidden agents.
struct AgentsView: View {
    @Environment(Session.self) private var session
    /// The phone's looms, for the loom's yarn and its menu (none in previews).
    @Environment(Looms.self) private var looms: Looms?
    /// The loom's new name, while Rename is open.
    @State private var renaming: String?
    @State private var path: [String] = []
    @State private var settings = false
    /// Whether the hidden agents show, and the folder being named.
    @State private var hiddenOpen = false
    @State private var naming: Naming?
    /// The sheet that makes a group chat.
    @State private var newRoom = false
    /// The sheet that makes the first agent.
    @State private var newAgent = false
    @State private var editing: Agent?
    /// The agent Make secluded asks about, saying what it loses, in the system's dialog.
    @State private var makingPrivate: Agent?
    /// What's typed in the search, which finds apps and agents.
    @State private var query = ""
    /// What's sent, from the usage counts card.
    @State private var countsOpen = false

    private static let insets = EdgeInsets(top: 0, leading: Tokens.PhoneSpace.gutter, bottom: 0, trailing: Tokens.PhoneSpace.gutter)

    var body: some View {
        let model = session.model
        let sections = model.sideSections
        let pinned = Self.agents(.pinned, sections, model)
        let waiting = Self.agents(.waiting, sections, model)
        let hidden = Self.agents(.hidden, sections, model)
        NavigationStack(path: $path) {
            List {
                if !query.isEmpty {
                    found(model)
                } else {
                    // The owner of a server that hasn't said whether it sends usage counts is asked.
                    if model.counts.ask && !model.agents.isEmpty {
                        CountsCard(answer: { session.send(model.setCounts($0)) }, see: {
                            session.send(model.loadCounts())
                            countsOpen = true
                        })
                        .listRowBackground(P.bg)
                        .listRowSeparator(.hidden)
                        .listRowInsets(Self.insets)
                    }
                    if !pinned.isEmpty {
                        pinRow(pinned)
                    }
                    if !waiting.isEmpty {
                        Section {
                            GroupHead(title: "Waiting on you")
                                .padding(.top, pinned.isEmpty ? 0 : Tokens.Space.s)
                                .listRowBackground(P.bg)
                                .listRowSeparator(.hidden)
                                .listRowInsets(Self.insets)
                            ForEach(waiting) { agentLink($0) }
                        }
                    }
                    Section {
                        ForEach(model.listRows) { listRow($0) }
                            .onMove { from, to in
                                guard let f = from.first, let moved = model.rowDrop(from: f, to: to) else { return }
                                for c in model.drop(moved.0, moved.1) { session.send(c) }
                            }
                            // A folder, long pressed and dragged by its name, lands here whole.
                            .onInsert(of: [.text]) { index, providers in
                                _ = providers.first?.loadObject(ofClass: NSString.self) { got, _ in
                                    guard let s = got as? String, s.hasPrefix("folder:") else { return }
                                    let folder = String(s.dropFirst(7))
                                    Task { @MainActor in
                                        guard let to = model.folderDrop(folder, at: index), let c = model.dropFolder(folder, to) else { return }
                                        session.send(c)
                                    }
                                }
                            }
                    }
                    if !hidden.isEmpty {
                        Section {
                            if hiddenOpen { ForEach(hidden) { agentLink($0) } }
                        } header: {
                            Button {
                                hiddenOpen.toggle()
                            } label: {
                                GroupHead(title: "Hidden · \(hidden.count)", open: hiddenOpen)
                            }
                        }
                    }
                }
            }
            .alert(naming?.folder == nil ? "New folder" : "Rename folder", isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } })) {
                TextField("Name", text: Binding(get: { naming?.name ?? "" }, set: { naming?.name = $0 }))
                Button("Cancel", role: .cancel) { naming = nil }
                Button(naming?.folder == nil ? "Make" : "Rename") {
                    if let n = naming {
                        if let folder = n.folder {
                            session.send(model.renameFolder(folder, n.name))
                        } else {
                            session.send(model.newFolder(n.name, agent: n.agent))
                        }
                    }
                    naming = nil
                }
            }
            .confirmationDialog("Make \(makingPrivate?.name ?? "it") secluded?", isPresented: Binding(get: { makingPrivate != nil }, set: { if !$0 { makingPrivate = nil } }), titleVisibility: .visible) {
                Button("Make secluded") {
                    if let a = makingPrivate { session.send(model.makePrivate(a.id, true)) }
                    makingPrivate = nil
                }
                Button("Cancel", role: .cancel) { makingPrivate = nil }
            } message: {
                Text(Model.privateLoses)
            }

            .listStyle(.plain)
            .environment(\.defaultMinListHeaderHeight, 0)
            .environment(\.defaultMinListRowHeight, 0)
            .scrollContentBackground(.hidden)
            .background(P.bg)
            .overlay {
                if model.agents.isEmpty && model.synced {
                    ContentUnavailableView {
                        VStack(spacing: Tokens.Space.m) {
                            LoopFace(name: "Casper", color: "teal", side: 76)
                            Text("No agents yet").font(Fonts.ui(Tokens.PhoneSize.body + 2, .semibold)).foregroundStyle(P.ink)
                        }
                    } description: {
                        if model.programNames.isEmpty {
                            Text("Make one in loom on your computer.")
                                .font(Fonts.small).foregroundStyle(P.ink3)
                        }
                    } actions: {
                        // The first agent, made here (LOO-71).
                        if !model.programNames.isEmpty {
                            Button("Make your first agent") { newAgent = true }
                                .buttonStyle(LoomButtonStyle(primary: true, wide: false))
                        }
                    }
                }
            }
            // The update bar, floating over the list near the bottom (StoreBarView).
            .overlay(alignment: .bottom) {
                if model.storeBar.shown {
                    StoreBarView(bar: model.storeBar)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .animation(.easeOut(duration: 0.25), value: model.storeBar)
            .safeAreaInset(edge: .top, spacing: 0) {
                VStack(alignment: .leading, spacing: 2) {
                    // The loom on screen, under the title while the phone has several; iOS 26
                    // says it as the title's subtitle.
                    if #unavailable(iOS 26.0), let name = loomName {
                        Text(name).font(Fonts.small).foregroundStyle(P.ink3)
                    }
                    ConnLine(conn: model.conn)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .animation(.default, value: model.conn)
            }
            .navigationTitle("Agents")
            .modifier(Subtitle(text: loomName))
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .automatic), prompt: "Search")
            // The person's apps, asked for again each time a search starts.
            .onChange(of: query.isEmpty) { _, empty in
                if !empty { session.send(model.loadApps()) }
            }
            // Messages, a quarter second after the typing stops (LOO-643).
            .task(id: query) {
                if !query.isEmpty { try? await Task.sleep(for: .milliseconds(250)) }
                guard !Task.isCancelled else { return }
                session.send(model.searchMessages(query))
            }
            // Settings, the loom and New at the bottom, where a thumb reaches them.
            .modifier(ListBar {
                Button("Settings", systemImage: "gearshape") {
                    settings = true
                }
                if let looms, looms.several {
                    LoomMenu(looms: looms, renaming: $renaming)
                }
            } trailing: {
                Menu {
                    newItems()
                } label: {
                    Label("New", systemImage: "square.and.pencil")
                }
            })
            .alert("Rename loom", isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
                TextField("Name", text: Binding(get: { renaming ?? "" }, set: { renaming = $0 }))
                Button("Cancel", role: .cancel) { renaming = nil }
                Button("Rename") {
                    if let looms, let name = renaming { looms.rename(session, to: name) }
                    renaming = nil
                }
            } message: {
                Text("On this phone only")
            }
            .navigationDestination(for: String.self) { id in
                if id.hasPrefix("room:") {
                    ChatView(agentId: "", roomId: String(id.dropFirst(5)))
                } else {
                    ChatView(agentId: id)
                }
            }
            .toolbarBackground(P.bg, for: .navigationBar)
        }
        .sheet(isPresented: $settings) {
            SettingsView()
        }
        .sheet(isPresented: $newRoom) {
            NewRoomSheet()
        }
        .sheet(isPresented: $newAgent) {
            NewAgentSheet()
        }
        .sheet(item: $editing) { AgentEditor(agent: $0) }
        .sheet(isPresented: $countsOpen) {
            NavigationStack { CountsView() }
        }
        // A group chat made here opens.
        .onChange(of: model.room) { _, id in
            guard let id, path.last != "room:" + id, model.makingRoom == nil else { return }
            if path.isEmpty { path = ["room:" + id] }
        }
        .background {
            Warmup(agent: model.synced && path.isEmpty ? model.shownAgents.first?.id : nil)
        }
        .onAppear(perform: openFromLaunch)
        // A `loom://shop/AUTHOR/NAME` link opens Settings, on the way to Spools' Shop, unless
        // Spools is on screen already, which opens it there.
        .onChange(of: model.shop.link, initial: true) { _, name in
            if name != nil, !model.shop.spoolsShowing { settings = true }
        }
        // Back at the list, the chat is left, though its agent stays selected.
        .onChange(of: path) { _, now in
            if now.isEmpty { model.leaveChat() }
        }
        // A tap on an agent a message mentions opens its chat, in place of this one, and
        // `-live` at launch the first agent's, which may be asked for before this shows.
        // Show in chat on a live view's page in Settings puts Settings away for it.
        .onChange(of: model.openAgent, initial: true) { _, id in
            guard let id else { return }
            model.openAgent = nil
            settings = false
            path = [id]
        }
    }

    /// What the search finds: the person's apps first, then the agents by name.
    @ViewBuilder
    private func found(_ model: Model) -> some View {
        let apps = model.appsFound(query)
        let q = query.trimmingCharacters(in: .whitespaces)
        let agents = model.shownAgents.filter { $0.name.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
        // Messages from every chat, for this search only (LOO-643).
        let hits = model.hitsFor == q ? model.hits : []
        if !apps.isEmpty {
            Section {
                GroupHead(title: "Apps")
                    .listRowBackground(P.bg)
                    .listRowSeparator(.hidden)
                    .listRowInsets(Self.insets)
                ForEach(apps) { app in
                    AppRow(app: app, query: q)
                        .listRowBackground(P.bg)
                        .listRowSeparatorTint(P.line)
                        .listRowInsets(Self.insets)
                }
            }
        }
        if !hits.isEmpty {
            Section {
                GroupHead(title: "Messages")
                    .padding(.top, apps.isEmpty ? 0 : Tokens.Space.s)
                    .listRowBackground(P.bg)
                    .listRowSeparator(.hidden)
                    .listRowInsets(Self.insets)
                ForEach(hits) { hit in
                    MessageHitRow(hit: hit)
                        .listRowBackground(P.bg)
                        .listRowSeparatorTint(P.line)
                        .listRowInsets(Self.insets)
                }
            }
        }
        if !agents.isEmpty {
            Section {
                GroupHead(title: "Agents")
                    .padding(.top, apps.isEmpty && hits.isEmpty ? 0 : Tokens.Space.s)
                    .listRowBackground(P.bg)
                    .listRowSeparator(.hidden)
                    .listRowInsets(Self.insets)
                ForEach(agents) { agentLink($0) }
            }
        }
    }

    /// The agents of a part of the list, in order.
    private static func agents(_ part: SideSection.Part, _ sections: [SideSection], _ model: Model) -> [Agent] {
        (sections.first { $0.part == part }?.agents ?? []).compactMap { model.agent($0) }
    }

    /// The pinned agents as cards in one row over the list, from its start: two across,
    /// or with three or more, two and a half, scrolling sideways card by card. A tap opens
    /// its chat, a long press has its menu, and a long press and a drag moves it among the
    /// pins.
    private func pinRow(_ agents: [Agent]) -> some View {
        let model = session.model
        let more = agents.count > 2
        return ScrollView(.horizontal) {
            HStack(spacing: Self.pinGap) {
                ForEach(agents) { agent in
                    Button {
                        path = [agent.id]
                    } label: {
                        PinCard(agent: agent)
                    }
                    .buttonStyle(.plain)
                    .containerRelativeFrame(.horizontal, count: more ? 5 : min(2, agents.count), span: more ? 2 : 1, spacing: Self.pinGap)
                    .contextMenu { agentMenu(agent) }
                    .draggable(agent.id) {
                        PinCard(agent: agent).frame(width: 170)
                    }
                    .dropDestination(for: String.self) { ids, _ in
                        guard let id = ids.first else { return false }
                        let sent = model.drop(id, model.onto(id, agent.id))
                        for c in sent { session.send(c) }
                        return !sent.isEmpty
                    }
                }
            }
            .scrollTargetLayout()
        }
        .contentMargins(.horizontal, Tokens.PhoneSpace.gutter, for: .scrollContent)
        .scrollTargetBehavior(.viewAligned)
        .scrollIndicators(.hidden)
        .scrollClipDisabled()
        .padding(.top, Tokens.Space.xs)
        .padding(.bottom, Tokens.Space.s)
        .listRowBackground(P.bg)
        .listRowSeparator(.hidden)
        .listRowInsets(EdgeInsets())
    }

    private static let pinGap: CGFloat = 10

    /// A row of the list: an agent, a group chat, or a folder's name.
    @ViewBuilder
    private func listRow(_ row: SideRow) -> some View {
        let model = session.model
        switch row {
        case .item(.agent(let id)):
            if let agent = model.agent(id) { agentLink(agent) }
        case .item(.room(let id)):
            if let room = model.roomNamed(id) { roomLink(room) }
        case .folder(let id, let name, let collapsed):
            folderHead(id, name, collapsed)
        }
    }

    /// A row that opens `value`'s chat as a navigation link does, lit while it's pressed,
    /// without the link's chevron.
    private func link<Row: View>(_ value: String, @ViewBuilder _ row: () -> Row) -> some View {
        ZStack {
            NavigationLink(value: value) { EmptyView() }.opacity(0).accessibilityHidden(true)
            row()
        }
        .listRowBackground(P.bg)
        .listRowSeparatorTint(P.line)
        .listRowInsets(Self.insets)
    }

    /// An agent's row, which opens its chat, with a long press for its folder and
    /// whether it's hidden.
    private func agentLink(_ agent: Agent) -> some View {
        link(agent.id) { AgentRow(agent: agent) }
            .contextMenu { agentMenu(agent) }
    }

    /// A group chat's row, which opens it, with a long press for its folder, and to delete
    /// it.
    private func roomLink(_ room: Room) -> some View {
        let model = session.model
        return link("room:" + room.id) { RoomRow(room: room) }
            .contextMenu {
                folderMenu(room.id)
                Button("Delete group chat", systemImage: "trash", role: .destructive) {
                    session.send(model.deleteRoom(room.id))
                }
            }
    }

    /// A folder's name in the list, which a tap opens and shuts, and a long press renames
    /// or deletes, or with a drag, lifts the folder with what's in it to a new place.
    /// What's moved goes in and out under it.
    private func folderHead(_ id: String, _ name: String, _ collapsed: Bool) -> some View {
        let model = session.model
        return Button {
            session.send(model.collapseFolder(id, !collapsed))
        } label: {
            GroupHead(title: name, open: !collapsed)
                .padding(.top, Tokens.Space.m)
                .padding(.bottom, Tokens.Space.xs)
        }
        .buttonStyle(.plain)
        .listRowBackground(P.bg)
        .listRowSeparator(.hidden)
        .listRowInsets(Self.insets)
        .moveDisabled(true)
        .draggable("folder:" + id) {
            FolderCard(name: name, items: model.sideSections.first { $0.part.folder == id }?.items ?? [])
        }
        .contextMenu {
            newItems(in: id)
            Divider()
            Button("Rename", systemImage: "pencil") {
                naming = Naming(folder: id, agent: nil, name: name)
            }
            Button("Delete folder", systemImage: "trash", role: .destructive) {
                session.send(model.deleteFolder(id))
            }
        }
    }

    /// The loom on screen's name, under the title while the phone has several.
    private var loomName: String? {
        guard let looms, looms.several else { return nil }
        return looms.name(session)
    }

    /// New group chat and New folder; from a folder's menu, the group chat is made in
    /// that folder (#428).
    @ViewBuilder
    private func newItems(in folder: String? = nil) -> some View {
        Button("New group chat", systemImage: "person.2") {
            session.model.startRoomForm(in: folder)
            newRoom = true
        }
            .disabled(session.model.agents.count < 2)
        Button("New folder", systemImage: "folder.badge.plus") {
            naming = Naming(folder: nil, agent: nil, name: "")
        }
    }

    /// An agent's long-press menu: its folder, whether it's secluded, and whether it's
    /// hidden. Make secluded asks first; normal again needs no asking. Where nothing keeps
    /// a secluded agent to its own folder, Make secluded is greyed out, saying why (LOO-462).
    @ViewBuilder
    private func agentMenu(_ agent: Agent) -> some View {
        let model = session.model
        Button("Edit agent", systemImage: "pencil") { editing = agent }
        folderMenu(agent.id)
        if agent.isPrivate {
            Button("Make normal", systemImage: "lock.open") {
                session.send(model.makePrivate(agent.id, false))
            }
        } else if model.canPrivate {
            // How it starts, under its name, so it reads as the whole agent's (LOO-494).
            Button {
                makingPrivate = agent
            } label: {
                Label("Make secluded", systemImage: "lock")
                Text(Model.privateStarts)
            }
        } else {
            Button {} label: {
                Label("Make secluded", systemImage: "lock")
                Text(Model.privateNotHere)
            }
            .disabled(true)
        }
        Button(agent.hidden ? "Show" : "Hide", systemImage: agent.hidden ? "eye" : "eye.slash") {
            session.send(model.hideAgent(agent.id, !agent.hidden))
        }
    }

    /// Move to folder, for an agent or a group chat: each folder, Remove from folder, and
    /// New folder, named in an alert.
    private func folderMenu(_ item: String) -> some View {
        let model = session.model
        let current = model.folderOf(item) ?? model.agent(item)?.group
        return Menu("Move to folder", systemImage: "folder") {
            ForEach(model.folders, id: \.id) { folder in
                Button {
                    session.send(model.regroup(item, folder.id))
                } label: {
                    if current == folder.id {
                        Label(folder.name, systemImage: "checkmark")
                    } else {
                        Text(folder.name)
                    }
                }
                .disabled(current == folder.id)
            }
            if current != nil {
                Button("Remove from folder", systemImage: "folder.badge.minus") {
                    session.send(model.regroup(item, nil))
                }
            }
            Button("New folder", systemImage: "folder.badge.plus") {
                naming = Naming(folder: nil, agent: item, name: "")
            }
        }
    }

    /// `-open <agent>` and `-settings` at launch open that screen, for screenshots of each
    /// (ios/README.md).
    private func openFromLaunch() {
        let args = ProcessInfo.processInfo.arguments
        if let i = args.firstIndex(of: "-open"), i + 1 < args.count { path = [args[i + 1]] }
        if args.contains("-settings") { settings = true }
        // `-search words` types them in the search, and `-app id` opens that app's sheet
        // once the chat's there, for screenshots of apps.
        if let i = args.firstIndex(of: "-search"), i + 1 < args.count { query = args[i + 1] }
        if let i = args.firstIndex(of: "-app"), i + 1 < args.count {
            let app = args[i + 1]
            Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                session.showApp(app)
            }
        }
    }
}

/// The list's buttons at the bottom of the screen: `leading` at its left, as one group,
/// and `trailing` at its right. iOS 26 draws each as its own glass, a flexible space
/// between them; iOS 18 draws one toolbar.
private struct ListBar<Leading: View, Trailing: View>: ViewModifier {
    @ViewBuilder var leading: Leading
    @ViewBuilder var trailing: Trailing

    func body(content: Content) -> some View {
        if #available(iOS 26.0, *) {
            content.toolbar {
                ToolbarItemGroup(placement: .bottomBar) { leading }
                ToolbarSpacer(.flexible, placement: .bottomBar)
                ToolbarItem(placement: .bottomBar) { trailing }
            }
        } else {
            content.toolbar {
                ToolbarItemGroup(placement: .bottomBar) {
                    leading
                    Spacer()
                    trailing
                }
            }
        }
    }
}

/// The title's subtitle on iOS 26: the loom on screen while the phone has several.
private struct Subtitle: ViewModifier {
    var text: String?

    func body(content: Content) -> some View {
        if #available(iOS 26.0, *), let text {
            content.navigationSubtitle(text)
        } else {
            content
        }
    }
}

/// The loom on screen as its yarn, beside Settings while the phone has several: a tap
/// lists them, each with who's signed in and where, the one on screen ticked and a dot
/// on one where something new waits, then Add a loom… and Rename (LOO-811).
struct LoomMenu: View {
    let looms: Looms
    @Binding var renaming: String?
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let here = looms.current
        Menu {
            // Toggles, which a menu ticks as a picker would, and which keep their second line.
            Section {
                ForEach(looms.listed, id: \.dir) { s in
                    Toggle(isOn: Binding(get: { s.dir == looms.here }, set: { _ in looms.show(s.dir) })) {
                        // A menu's item takes two words and a picture as its title, subtitle and icon.
                        Text(looms.name(s))
                        Text(looms.line(s))
                        Image(uiImage: Yarn.image(s.model.server ?? "", state: LoomMenu.state(s), dot: s.dir != looms.here && looms.waiting(s), dark: scheme == .dark))
                    }
                }
            }
            Button("Add a loom…", systemImage: "plus") { looms.startAdding() }
            Button("Rename \u{201c}\(looms.name(here))\u{201d}…", systemImage: "pencil") {
                renaming = looms.name(here)
            }
        } label: {
            // A picture, which a toolbar draws as the button, where it would draw a view's
            // label as words.
            Image(uiImage: Yarn.image(here.model.server ?? "", state: LoomMenu.state(here), dot: false, dark: scheme == .dark))
        }
        .accessibilityLabel("Looms")
        .accessibilityValue(looms.name(here))
    }

    /// How a loom's yarn shows how it is: wound while it's connected or connecting, grey
    /// while it can't be reached, and an empty ring signed out.
    static func state(_ s: Session) -> Yarn.State {
        switch s.model.conn {
        case .signedOut: .empty
        case .offline, .updateNeeded: .loose
        default: .wound
        }
    }
}

/// A folder being named: a new one, for an agent or a group chat, or one being renamed.
private struct Naming {
    var folder: String?
    var agent: String?
    var name: String
}

/// A group's head in the agent list: its name, small and quiet, with a chevron when it
/// opens and shuts.
private struct GroupHead: View {
    var title: String
    var open: Bool?

    var body: some View {
        HStack(spacing: Tokens.Space.xs) {
            Text(title)
                .font(Fonts.ui(Tokens.PhoneSize.caption, .medium))
                .lineLimit(1)
            if let open {
                Image(systemName: open ? "chevron.down" : "chevron.right")
                    .font(.system(size: 10, weight: .semibold))
            }
            Spacer(minLength: 0)
        }
        .foregroundStyle(P.ink3)
        .textCase(nil)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(open == nil ? [.isHeader] : [.isHeader, .isButton])
    }
}

/// A folder lifted to move: its name over its rows, as one card.
private struct FolderCard: View {
    @Environment(Session.self) private var session
    var name: String
    var items: [SideItem]

    var body: some View {
        let model = session.model
        VStack(alignment: .leading, spacing: 0) {
            GroupHead(title: name, open: true)
                .padding(.top, Tokens.Space.m)
                .padding(.bottom, Tokens.Space.xs)
            ForEach(items, id: \.id) { it in
                switch it {
                case .agent(let id): if let a = model.agent(id) { AgentRow(agent: a) }
                case .room(let id): if let r = model.roomNamed(id) { RoomRow(room: r) }
                }
            }
        }
        .padding(.horizontal, Tokens.PhoneSpace.gutter)
        .frame(width: 320, alignment: .leading)
        .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.card))
    }
}

/// The chat screen drawn once, hidden, a moment after the agents are shown, so the
/// first chat opened isn't the first time SwiftUI and UIKit build one: that made its
/// push about twice as long as any later one's (LOO-228). It selects and fetches
/// nothing, and goes again half a second later.
private struct Warmup: View {
    /// The agent whose chat it draws, once there's one and no chat is open.
    var agent: String?
    @State private var drawing: String?
    @State private var done = false

    var body: some View {
        Group {
            if let drawing {
                NavigationStack { ChatView(agentId: drawing, warming: true) }
                    .opacity(0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
        .task(id: agent != nil) {
            guard agent != nil, !done else { return }
            try? await Task.sleep(for: .milliseconds(300))
            // A chat opened, or the connection went, in the meantime.
            guard !Task.isCancelled, let agent else { return }
            done = true
            drawing = agent
            try? await Task.sleep(for: .milliseconds(500))
            drawing = nil
        }
    }
}

#Preview("Agents") {
    AgentsView().environment(Session(sample: true))
}

#Preview("Agents, dark") {
    AgentsView().environment(Session(sample: true)).preferredColorScheme(.dark)
}
