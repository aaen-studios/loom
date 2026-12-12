import Photos
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// Where the person writes: text, photos and files, and Send, or Stop while the agent
/// answers. What's attached, mentioned or pasted as a link shows as the sent message will
/// (docs/chat.md, "Files and images", "Mentions" and "Links in the composer"): each one piece
/// in the words, and over them its picture, its fan, its pill or its card.
struct Composer: View {
    @Environment(Session.self) private var session
    @Environment(\.colorScheme) private var scheme
    var agentName: String
    /// The chat it writes in, as its draft's key (`Unsent.key`), or nil for one that keeps
    /// no draft, as the chat drawn ahead of time.
    var draftKey: String?
    var sent: () -> Void
    @State private var box = ComposerBox()
    /// Whether the chat's draft was put back in it, once the model had that chat open.
    @State private var restored = false
    @State private var photos: [PhotosPickerItem] = []
    @State private var choosingPhotos = false
    @State private var choosingFiles = false
    /// Whether the + sheet is up, and whether it opened with its search, from a /.
    @State private var plusOpen = false
    @State private var plusSearch = false
    /// The camera (LOO-584): whether it's up, what it just took, on its way to the review
    /// sheet once the camera has gone, what the review sheet shows, and whether the
    /// camera's permission is off.
    @State private var shooting = false
    @State private var justTaken: Taken?
    @State private var taken: Taken?
    @State private var cameraOff = false
    /// How tall the keyboard was when it last came up, for the emoji picker in its place,
    /// and before it has, as tall as an iPhone's with its suggestions.
    @MainActor private static var keyboard: CGFloat = 336
    @AppStorage(Prefs.emojiButton) private var emojiButton = true
    @AppStorage(Prefs.emoticons) private var emoticons = false
    @AppStorage(Prefs.skinTone) private var skinTone = 0
    @AppStorage(Prefs.holdToTalk) private var holdToTalk = false
    /// loom's dictation (docs/voice.md, "Voice"): which one puts its words here, where they are
    /// in the field, what they took the place of, and whether the mic is held.
    @State private var dictating = 0
    @State private var dictated: NSRange?
    @State private var dictReplaced = NSAttributedString()
    @State private var holding = false
    /// The dictated words as they're drawn (LOO-445).
    @State private var heard = HeardWords()

    var body: some View {
        let model = session.model
        let mention = mentionQuery(box.typed)
        let picks = mention.map { model.picks($0.query) } ?? []
        VStack(spacing: Tokens.Space.xs) {
            if let row = model.emoji.row, picks.isEmpty {
                EmojiRowView(items: row.items, paths: model.emoji.paths) { takeEmoji($0) }
                    .padding(.horizontal, Tokens.Space.m)
                    .padding(.top, Tokens.Space.xs)
            }
            if let mention, !picks.isEmpty {
                MentionPicker(picks: picks) { pick in
                    guard let agent = model.selected else { return }
                    let m: Mention
                    switch pick {
                    case .agent(let a, _): m = agentMention(id: a.id, name: a.name)
                    case .everyone: m = agentMention(id: everyoneId, name: "everyone")
                    case .file(let f): m = fileMention(agent: agent, path: f.path, name: f.name)
                    }
                    box.put(Piece(id: m.link, text: m.words), replacingFrom: mention.at)
                }
                .padding(.horizontal, Tokens.Space.m)
                .padding(.top, Tokens.Space.xs)
            }
            composerBox
            // The emoji picker, in the keyboard's place and as tall, under the composer,
            // which stays where the keyboard had it (docs/chat.md, "Emoji").
            if model.emoji.up {
                EmojiPicker(close: closeEmoji) { pickEmoji($0) }
                    .frame(height: max(Composer.keyboard - homeIndicator, 200))
                    .transition(.move(edge: .bottom))
            }
        }
        .background(P.bg)
        // Leaving the chat puts the emoji picker away.
        .onDisappear { session.model.emoji.shutPicker() }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { note in
            if let end = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect, end.height > 100 {
                Composer.keyboard = end.height
            }
        }
        .onChange(of: box.typed) { before, now in
            // Typing sets the suggested next message aside.
            if before.isEmpty, !now.isEmpty, model.suggestion != nil, now != model.suggestion {
                model.setSuggestionAside()
            }
            // A / alone opens the + sheet with its search.
            if now == "/" && box.attached.isEmpty && box.links.isEmpty {
                box.clear()
                plusSearch = true
                plusOpen = true
                return
            }
            // Follows the @ being typed, and asks for the files that match it.
            if let q = mentionQuery(now) { session.send(model.findFiles(q.query)) }
            trackCard()
            trackEmoji()
        }
        .onChange(of: model.emoji.replace) { _, now in
            if let now { replaceEmoji(now) }
        }
        .onChange(of: model.voice.heard) { _, now in dictation(now) }
        // Words a card's button started, such as Change on a new routine's card.
        .onChange(of: model.startWords) { _, words in
            guard let words else { return }
            box.view?.insertText(words)
            box.view?.becomeFirstResponder()
            model.startWords = nil
        }
        // Words typed as an answer that the instance refused, back to send again.
        .onChange(of: model.answerBack) { _, now in
            guard let now else { return }
            box.fill(now)
            model.answerBack = nil
        }
        // The mic or Live with no engine set up opens Settings › Voice, on the tab of the
        // one missing.
        .sheet(isPresented: Binding(get: { session.model.voice.open }, set: { session.model.voice.open = $0 })) {
            NavigationStack { VoiceView(kind: session.model.voice.openKind) }
        }
        .onChange(of: box.attached) { _, ids in model.syncAttachments(ids) }
        // The chat's draft back in it, once the model has the chat open with its files
        // and reply (`Model.swapUnsent`).
        .onChange(of: draftKey != nil && model.unsentFor == draftKey, initial: true) { _, here in
            guard here, !restored, let key = draftKey else { return }
            restored = true
            let parts = model.unsentParts(key)
            guard !parts.isEmpty else { return }
            box.restore(parts)
            // A link's preview and a card's pill, looked up again.
            for case .piece(let p) in parts {
                if p.id.hasPrefix(PieceKind.link) {
                    session.send(model.previewLink(String(p.id.dropFirst(PieceKind.link.count))))
                } else if p.id.hasPrefix(PieceKind.card) {
                    session.send(model.previewCard(String(p.id.dropFirst(PieceKind.card.count))))
                }
            }
        }
        // Starting a reply puts the cursor in the composer.
        .onChange(of: model.replying) { _, now in
            if now != nil { box.view?.becomeFirstResponder() }
        }
        // Continue in your own chat, from a thread: the cursor too, once the thread has
        // slid away, since the field takes none while it moves.
        .onChange(of: model.writeNow) { _, now in
            if now { takeCursor() }
        }
        .onAppear {
            if model.writeNow { takeCursor() }
            box.opened = { piece in open(piece) }
            box.pasted = { url in session.send(model.previewLink(url)) }
            box.cardPasted = { ref in session.send(model.previewCard(ref)) }
            box.picturePasted = { data in Task { await attachPhoto(data: data) } }
            box.pictureFailed = { model.notice = "That picture couldn't be read." }
            box.videoPasted = { url in Task { await attachVideo(url) } }
            box.videoFailed = { model.notice = "That video couldn't be read." }
            // The keyboard coming back for the field takes the emoji picker's place.
            box.focused = { closeEmoji() }
            // Each change is kept as the chat's draft, once its draft is back in the field.
            box.edited = {
                guard restored, let key = draftKey else { return }
                model.keepUnsent(key, parts: box.parts())
                if model.unsentChanged { session.draftsChanged() }
            }
            #if DEBUG
            // Once the chat has selected its agent and the field is made.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { fromLaunch() }
            #endif
        }
    }

    /// Puts the cursor in the field after the screen's move, for `Model.writeNow`.
    private func takeCursor() {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) {
            box.view?.becomeFirstResponder()
            session.model.writeNow = false
        }
    }

    #if DEBUG
    /// Whether the launch arguments were done, once for the app, not each time a chat opens.
    @MainActor private static var launchDone = false

    /// `-skill <name>`, `-attach <path>` and `-paste <url>` at launch, with `-open`, do
    /// what picking that skill in the + sheet, attaching that file and pasting that link
    /// do, for screenshots of the composer (ios/README.md). Each can be given again.
    private func fromLaunch() {
        guard !Composer.launchDone else { return }
        Composer.launchDone = true
        let args = ProcessInfo.processInfo.arguments
        func values(_ flag: String) -> [String] {
            args.indices.filter { args[$0] == flag && $0 + 1 < args.count }.map { args[$0 + 1] }
        }
        for name in values("-skill") { take(.skill(name)) }
        // `-camera <path>` opens the camera's review sheet with that picture as if it had
        // just been taken, as the simulator has no camera, and `-cameraOff` says the
        // camera's permission is off.
        if let path = values("-camera").first, let data = FileManager.default.contents(atPath: path), let image = UIImage(data: data) {
            taken = Taken(kind: .photo(data, image))
        }
        if args.contains("-cameraOff") { cameraOff = true }
        // A recent file, once the + menu's lists have come.
        let recent = values("-recent")
        if !recent.isEmpty {
            for f in session.model.loadPlus() { session.send(f) }
            DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
                for case .file(let f) in session.model.plusSub(.recent) where recent.contains(f.file.name) { take(.sent(f.file)) }
            }
        }
        Task {
            for path in values("-attach") { await attach(path: path, name: (path as NSString).lastPathComponent) }
            for url in values("-paste") {
                if pastedCard(url) != nil { box.view?.pasteCard(url) } else { box.view?.pasteLink(url) }
            }
            // What's typed, as the keyboard types it, and the emoji picker, with `-pick <n>`
            // its first n emoji picked once its groups have come, as n taps pick them.
            for text in values("-type") { box.view?.insertText(text) }
            if args.contains("-emoji") {
                openEmoji()
                if let n = values("-pick").first.flatMap(Int.init) {
                    try? await Task.sleep(for: .seconds(1.5))
                    for item in session.model.emoji.groups.flatMap(\.emoji).prefix(n) { pickEmoji(item) }
                }
            }
        }
    }
    #endif

    /// The composer itself: what's attached over the field, with + before it and Send
    /// after.
    private var composerBox: some View {
        let model = session.model
        let empty = box.typed.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && model.attachments.isEmpty
        let main = MainButton.of(busy: model.busy, empty: empty, live: model.room == nil)
        // One icon fades and grows into the next, in the same place.
        let swap = AnyTransition.scale(scale: 0.6).combined(with: .opacity)
        return VStack(alignment: .leading, spacing: Tokens.Space.s) {
            if let r = model.replyingHere {
                ReplyBar(reply: r) { model.replying = nil }
            }
            if !model.attachments.isEmpty {
                AttachedRow(take: { box.take($0) }, view: { ids in model.viewAttached(ids) { box.take($0) } })
            }
            HStack(alignment: .bottom, spacing: Tokens.Space.s) {
                Button {
                    plusSearch = false
                    plusOpen = true
                } label: {
                    Image(systemName: "paperclip")
                        .font(.system(size: 17, weight: .medium))
                        .foregroundStyle(P.ink2)
                        .frame(width: Tokens.Control.iconComposer, height: Tokens.Control.iconComposer)
                        .contentShape(Circle())
                }
                .accessibilityLabel("Attach, skills and routines")

                ComposerField(box: box, art: PieceArt(model: model, dark: scheme == .dark))
                    .overlay(alignment: .topLeading) {
                        if box.typed.isEmpty, model.attachments.isEmpty, let words = model.suggestion {
                            // The next message the chat's program suggests, in the
                            // placeholder's place, with Use to fill it in (docs/chat.md, "A
                            // suggested next message").
                            HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s) {
                                Text(words)
                                    .font(Fonts.ui(Tokens.PhoneSize.composer))
                                    .foregroundStyle(P.ink3)
                                    .lineLimit(1)
                                    .truncationMode(.tail)
                                    .allowsHitTesting(false)
                                Spacer(minLength: 0)
                                Button("Use") {
                                    box.view?.insertText(words)
                                }
                                .font(Fonts.ui(Tokens.PhoneSize.composer).weight(.medium))
                                .foregroundStyle(P.ink2)
                                .accessibilityLabel("Use \(words)")
                            }
                            .padding(.top, 8)
                            .padding(.leading, 2)
                        } else if box.typed.isEmpty {
                            Text("Reply to \(agentName)")
                                .font(Fonts.ui(Tokens.PhoneSize.composer))
                                .foregroundStyle(P.ink3)
                                .padding(.top, 8)
                                .allowsHitTesting(false)
                        }
                    }
                    // As far from the plus as the plus is from the edge.
                    .padding(.leading, Tokens.Space.xs - Tokens.Space.s)

                // The smiley, or while the emoji picker is up, the keyboard to go back to.
                if emojiButton {
                    let picking = model.emoji.up
                    Button {
                        if picking {
                            box.view?.becomeFirstResponder()
                        } else {
                            openEmoji()
                        }
                    } label: {
                        Image(systemName: picking ? "keyboard" : "face.smiling")
                            .font(.system(size: picking ? 16 : 18))
                            .foregroundStyle(P.ink2)
                            .frame(width: Tokens.Control.iconComposer, height: Tokens.Control.iconComposer)
                            .contentShape(Circle())
                    }
                    .accessibilityLabel(picking ? "Keyboard" : "Emoji")
                    // For the UI tests: the system keyboard has an Emoji key of its own.
                    .accessibilityIdentifier("smiley")
                    .contextMenu {
                        Button("Hide emoji button", systemImage: "eye.slash") { emojiButton = false }
                    }
                }

                mic

                // The main button (LOO-443): voice mode while the composer is empty, which
                // starts live mode with the agent (docs/voice.md, "Live mode"), Send once there's
                // something to send, and Stop while the agent answers.
                Button {
                    switch main {
                    case .stop:
                        model.cancel().forEach { session.send($0) }
                    case .live:
                        UIImpactFeedbackGenerator(style: .light).impactOccurred()
                        box.view?.resignFirstResponder()
                        model.emoji.shutPicker()
                        session.startLive()
                    case .send:
                        if let frame = model.send(composerText(box.parts())) {
                            session.send(frame)
                            endDictationSent()
                            box.clear()
                            sent()
                        }
                    }
                } label: {
                    ZStack {
                        switch main {
                        case .stop:
                            Image(systemName: "stop.fill").transition(swap)
                        case .send:
                            Image(systemName: "arrow.up").transition(swap)
                        case .live:
                            Image(systemName: "waveform").transition(swap)
                        }
                    }
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(P.buttonInk)
                    .frame(width: Tokens.Control.iconComposer, height: Tokens.Control.iconComposer)
                    .background(P.button, in: Circle())
                    .opacity(main != .send || canSend ? 1 : 0.35)
                    .animation(.easeOut(duration: 0.13), value: main)
                }
                .disabled(main == .send && !canSend)
                .accessibilityLabel(main.name)
                .accessibilityIdentifier("send")
                .padding(.bottom, 1)
            }
        }
        .padding(.leading, Tokens.Space.m)
        .padding([.trailing, .vertical], Tokens.Space.s)
        .background {
            RoundedRectangle(cornerRadius: 26, style: .continuous)
                .fill(P.cardFill)
                .strokeBorder(P.line, lineWidth: 1)
                .shadow(color: .black.opacity(0.1), radius: 5, y: 2)
        }
        .padding(.horizontal, Tokens.Space.m)
        .padding(.top, Tokens.Space.xs)
        .padding(.bottom, Tokens.Space.s)
        .photosPicker(isPresented: $choosingPhotos, selection: $photos, maxSelectionCount: 10, matching: .any(of: [.images, .videos]))
        .onChange(of: photos) { _, items in
            photos = []
            for item in items { Task { await attachPhoto(item) } }
        }
        .fileImporter(isPresented: $choosingFiles, allowedContentTypes: [.item], allowsMultipleSelection: true) { result in
            if case .success(let urls) = result {
                for url in urls { attachFile(url) }
            }
        }
        .sheet(isPresented: $plusOpen) {
            PlusSheet(take: take, searchFirst: plusSearch)
        }
        // The camera, then what it took in its review sheet, once the camera has gone.
        .fullScreenCover(isPresented: $shooting, onDismiss: {
            if let t = justTaken {
                justTaken = nil
                taken = t
            }
        }) {
            CameraPicker(took: { justTaken = $0; shooting = false }, cancel: { shooting = false })
                .ignoresSafeArea()
        }
        .sheet(item: $taken) { t in
            CameraReview(taken: t, retake: {
                taken = nil
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { openCamera() }
            }, attach: { save in
                taken = nil
                Task { await attachTaken(t, save: save) }
            })
        }
        .alert("Camera access is off for loom", isPresented: $cameraOff) {
            Button("Open Settings") { Camera.openSettings() }
            Button("Cancel", role: .cancel) {}
        }
        // `-plus` at launch opens the sheet, for screenshots (ios/README.md).
        .onAppear {
            if ProcessInfo.processInfo.arguments.contains("-plus") { plusOpen = true }
        }
    }

    // MARK: Dictation

    /// The mic: a tap starts loom's dictation and another stops it, or with Hold to talk,
    /// it records while it's held. Filled in ink while it hears.
    private var mic: some View {
        let on = session.listening
        let glyph = Image(systemName: on ? "mic.fill" : "mic")
            .font(.system(size: 17, weight: .medium))
            .foregroundStyle(on ? P.buttonInk : P.ink2)
            .frame(width: Tokens.Control.iconComposer, height: Tokens.Control.iconComposer)
            .background(on ? P.button : Color.clear, in: Circle())
            .contentShape(Circle())
            .accessibilityLabel(on ? "Stop dictating" : "Dictate")
            .accessibilityAddTraits(.isButton)
        return Group {
            if holdToTalk {
                glyph.gesture(DragGesture(minimumDistance: 0)
                    .onChanged { _ in
                        guard !holding else { return }
                        holding = true
                        startDictating()
                    }
                    .onEnded { _ in
                        holding = false
                        session.stopDictation()
                    })
            } else {
                Button {
                    if session.listening { session.stopDictation() } else { startDictating() }
                } label: {
                    glyph
                }
            }
        }
    }

    /// Its words go in at the caret, in place of what's selected.
    private func startDictating() {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        if let v = box.view {
            let range = v.selectedRange
            dictated = range
            dictReplaced = v.textStorage.attributedSubstring(from: range)
        } else {
            dictated = nil
        }
        dictating = session.model.voice.heard.n + 1
        heard.reset()
        session.startDictation()
    }

    /// The message sent while dictating (LOO-448): the dictation ends with it, and the
    /// words still to come go nowhere.
    private func endDictationSent() {
        guard dictating != 0 || session.listening else { return }
        dictating = 0
        dictated = nil
        heard.drop()
        session.dictationSent()
    }

    /// The words the core has heard so far, in place of what this dictation put in before.
    /// Once it's over, one undo takes them all out.
    private func dictation(_ d: Dictation) {
        guard d.n == dictating, let range = dictated, let v = box.view else { return }
        let have = v.textStorage.length
        let at = min(range.location, have)
        let count = min(range.length, have - at)
        let (put, _) = dictationSplice(v.textStorage.string, at: at, count: count, words: d.text)
        if v.textStorage.attributedSubstring(from: NSRange(location: at, length: count)).string != put {
            v.textStorage.replaceCharacters(in: NSRange(location: at, length: count), with: NSAttributedString(string: put, attributes: v.typingAttributes))
            v.selectedRange = NSRange(location: at + (put as NSString).length, length: 0)
            v.delegate?.textViewDidChange?(v)
        }
        let now = NSRange(location: at, length: (put as NSString).length)
        dictated = now
        heard.draw(v, at: at, put: put, kept: d.over ? put : d.kept)
        if d.over {
            heard.reset()
            let before = dictReplaced
            if now.length > 0 || before.length > 0 {
                v.undoManager?.registerUndo(withTarget: v) { v in
                    if now.upperBound <= v.textStorage.length { v.edit(now, before) }
                }
            }
            dictated = nil
            dictating = 0
        }
    }

    /// Does what the + sheet picked, and shuts it.
    private func take(_ what: PlusTake) {
        let model = session.model
        plusOpen = false
        switch what {
        case .photos:
            choosingPhotos = true
        case .files:
            choosingFiles = true
        case .photo(let asset):
            let options = PHImageRequestOptions()
            options.isNetworkAccessAllowed = true
            options.version = .current
            PHImageManager.default().requestImageDataAndOrientation(for: asset, options: options) { data, _, _, _ in
                guard let data else { return }
                Task { @MainActor in await attachPhoto(data: data) }
            }
        case .sent(let f):
            // Its piece where the person was writing, as an attachment's: the composer
            // keeps only the files whose pieces are in the words.
            if model.attachSent(f), let a = model.attachments.last {
                box.put(attachPiece(a))
                session.flush()
            }
        case .skill(let name):
            // Where the person was writing, as the @ picker puts a mention.
            let mention = skillMention(name)
            box.put(Piece(id: mention.link, text: mention.words))
            box.view?.becomeFirstResponder()
        case .emoji:
            // Once the + sheet has gone.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { openEmoji() }
        case .boards:
            // The chat pushes the board's screen, once the + sheet has gone.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                for f in session.model.openBoard() { session.send(f) }
            }
        case .startT3:
            // The chat opens the start sheet, once the + sheet has gone.
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                session.send(session.model.openT3Form())
            }
        case .camera:
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { openCamera() }
        }
    }

    // MARK: The camera

    /// Opens the camera, asking for it the first time, or says it's off with a way to
    /// Settings.
    private func openCamera() {
        Task {
            switch await Camera.access() {
            case .allowed: shooting = true
            case .refused: cameraOff = true
            case .none: session.model.notice = "This iPhone has no camera."
            }
        }
    }

    /// Attaches what the camera took: a photo as a JPEG, as a picked one goes, or a video
    /// made smaller. Saved to Photos too when the person said so.
    private func attachTaken(_ t: Taken, save: Bool) async {
        if save, !(await Camera.save(t)) {
            session.model.notice = "That couldn't be saved to Photos."
        }
        switch t.kind {
        case .photo(let data, _):
            await attachPhoto(data: data)
        case .video(let url):
            await attachVideo(url)
        }
    }

    /// A video taken, picked or pasted goes up made smaller, as HEVC at most 1080p in a
    /// MOV (docs/chat.md, "Videos"), from a copy in the outbox: the one at `url` as it
    /// is where that can't be done.
    private func attachVideo(_ url: URL) async {
        let name = "Video \(Composer.stamp()).mov"
        let folder = Composer.outbox().appendingPathComponent(UUID().uuidString, isDirectory: true)
        guard (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil else {
            session.model.notice = "That video couldn't be kept to send."
            return
        }
        let out = folder.appendingPathComponent(name)
        let made = await Camera.smaller(url, to: out)
        if made != out {
            guard (try? FileManager.default.copyItem(at: made, to: out)) != nil else {
                session.model.notice = "That video couldn't be kept to send."
                return
            }
        }
        await attach(path: out.path, name: name)
    }

    // MARK: Emoji

    /// Opens the emoji picker in the keyboard's place, with its groups in the person's
    /// skin tone. It comes up as the keyboard goes down, so the composer stays put. It
    /// stays up while emoji are tapped and messages sent, as the keyboard does.
    private func openEmoji() {
        let model = session.model
        model.emoji.tone = skinTone
        withAnimation(EmojiPicker.swap) { session.send(model.emoji.openPicker()) }
        box.view?.resignFirstResponder()
    }

    /// Puts the emoji picker away: for the keyboard, a swipe down on it, or a tap in the
    /// chat.
    private func closeEmoji() {
        guard session.model.emoji.up else { return }
        withAnimation(EmojiPicker.swap) { session.model.emoji.shutPicker() }
    }

    /// What's under the screen's foot that the picker reaches down over, as the keyboard
    /// does: the home indicator's room.
    private var homeIndicator: CGFloat {
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
        return scene?.keyWindow?.safeAreaInsets.bottom ?? 0
    }

    /// An emoji picked in the picker goes where the person was writing, and the caret
    /// goes on past it, for the next.
    private func pickEmoji(_ item: EmojiItem) {
        box.put(emojiPiece(item.emoji), space: false)
        session.send(session.model.emoji.used(item.emoji))
    }

    /// A card's id typed for one of the person's boards, then a space or a mark that ends
    /// a word, becomes its piece, its pill as the message will show it, and is looked up
    /// (docs/chat.md, "Cards in messages").
    private func trackCard() {
        let model = session.model
        guard model.hasActa, box.view?.markedTextRange == nil, let before = box.beforeCaret(),
              let typed = typedCard(before, prefixes: model.boardPrefixes) else { return }
        session.send(model.previewCard(typed.id))
        box.make(cardPiece(typed.id), from: typed.start, count: typed.id.count)
    }

    /// Follows what's typed for emoji (docs/chat.md, "Emoji"): an emoji from the keyboard
    /// becomes its piece, drawn with Twemoji, and the words up to the cursor go to the
    /// core, which answers with the suggestion row or a replacement.
    private func trackEmoji() {
        let model = session.model
        model.emoji.tone = skinTone
        // Its edit comes back here, once the field says it changed.
        if box.view?.pieceEmoji() == true { return }
        guard let before = box.beforeCaret() else { return }
        if before.contains(":") || (emoticons && before.hasSuffix(" ")) {
            session.send(model.emoji.typed(before, emoticons: emoticons))
        } else {
            model.emoji.untyped()
        }
    }

    /// Takes an emoji from the suggestion row, in place of the name being typed.
    private func takeEmoji(_ item: EmojiItem) {
        let model = session.model
        guard let row = model.emoji.row, let before = box.beforeCaret(), before.hasSuffix(row.suffix) else { return }
        box.put(emojiPiece(item.emoji), replacingFrom: before.count - row.suffix.count)
        model.emoji.untyped()
        session.send(model.emoji.used(item.emoji))
    }

    /// Makes the replacement the core said: `:sob:` closed with its colon, or `:) ` when
    /// emoticons turn into emoji.
    private func replaceEmoji(_ r: EmojiReplace) {
        let model = session.model
        model.emoji.replace = nil
        guard let before = box.beforeCaret(), before.hasSuffix(r.suffix) else { return }
        let with = r.with.trimmingCharacters(in: .whitespaces)
        box.put(emojiPiece(with), replacingFrom: before.count - r.suffix.count, space: r.with.hasSuffix(" "))
        session.send(model.emoji.used(with))
    }

    private var canSend: Bool {
        let model = session.model
        let hasText = !box.typed.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let ready = model.attachments.contains { $0.file != nil }
        return !model.uploading && (hasText || ready)
    }

    /// Opens what a tapped piece is: an agent's chat, a file, a picture, a page.
    private func open(_ piece: Piece) {
        let model = session.model
        switch LinkTo(piece.id) {
        case .agent(let id) where model.agent(id) != nil:
            model.openAgent = id
        case .file:
            session.send(model.openFileMention(piece.id))
        default:
            if piece.id.hasPrefix(PieceKind.card) {
                // Its preview, once it's been looked up.
                let ref = String(piece.id.dropFirst(PieceKind.card.count))
                if case .ready(let c) = model.acta.previews[ref], !c.missing, !c.board.isEmpty {
                    session.send(model.openCard(board: c.board, id: c.id))
                }
            } else if piece.id.hasPrefix(PieceKind.link), let url = URL(string: String(piece.id.dropFirst(PieceKind.link.count))) {
                UIApplication.shared.open(url)
            } else if piece.id.hasPrefix(PieceKind.attach),
                      let a = model.attachments.first(where: { PieceKind.attach + $0.id == piece.id }),
                      isPicture(a.name), a.error == nil {
                model.viewAttached([a.id]) { box.take($0) }
            }
        }
    }

    /// Sends a file for the next message, and puts its piece in the words at the caret. A
    /// picture's tiny copy is made first, so its piece is drawn with it, from Photos or
    /// from Files.
    private func attach(path: String, name: String) async {
        if isPicture(name) { _ = await Pictures.load(path, side: AttachedRow.picture) }
        let model = session.model
        session.send(model.attach(path: path, name: name))
        if let a = model.attachments.last { box.put(attachPiece(a)) }
    }

    /// A photo goes up as a JPEG, which every agent's model takes (docs/chat.md, "Files and
    /// images"), from a copy in the app's temporary folder.
    private func attachPhoto(_ item: PhotosPickerItem) async {
        // A video picked goes as a video taken does.
        if item.supportedContentTypes.contains(where: { $0.conforms(to: .movie) }) {
            guard let movie = try? await item.loadTransferable(type: PickedVideo.self) else {
                session.model.notice = "That video couldn't be read."
                return
            }
            await attachVideo(movie.url)
            return
        }
        guard let data = try? await item.loadTransferable(type: Data.self) else {
            session.model.notice = "That photo couldn't be read."
            return
        }
        await attachPhoto(data: data)
    }

    /// A photo's bytes, from the picker or the + sheet's row of newest photos.
    private func attachPhoto(data: Data) async {
        // The core names the file by its path, so each photo gets a folder of its own.
        let name = "Photo \(Composer.stamp()).jpg"
        let folder = Composer.outbox().appendingPathComponent(UUID().uuidString, isDirectory: true)
        let url = folder.appendingPathComponent(name)
        guard (try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)) != nil else {
            session.model.notice = "That photo couldn't be kept to send."
            return
        }
        // Decoded and written as a JPEG off the main thread, and its pictures made
        // there too.
        let made = await Task.detached(priority: .userInitiated) { Pictures.jpeg(data, to: url) }.value
        guard made else {
            session.model.notice = "That photo couldn't be read."
            return
        }
        await attach(path: url.path, name: name)
    }

    /// A file from Files is copied in first, since its own place is only open for a
    /// moment.
    private func attachFile(_ url: URL) {
        let open = url.startAccessingSecurityScopedResource()
        defer { if open { url.stopAccessingSecurityScopedResource() } }
        let folder = Composer.outbox().appendingPathComponent(UUID().uuidString, isDirectory: true)
        let copy = folder.appendingPathComponent(url.lastPathComponent)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: url, to: copy)
            Task { await attach(path: copy.path, name: url.lastPathComponent) }
        } catch {
            session.model.notice = "\(url.lastPathComponent) couldn't be read."
        }
    }

    /// Now, as a photo's or a video's name has it: `20261202-184501`.
    static func stamp() -> String {
        Date.now.formatted(.verbatim("\(year: .defaultDigits)\(month: .twoDigits)\(day: .twoDigits)-\(hour: .twoDigits(clock: .twentyFourHour, hourCycle: .zeroBased))\(minute: .twoDigits)\(second: .twoDigits)", timeZone: .current, calendar: .current))
    }

    /// Where files wait to go up.
    static func outbox() -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("outgoing", isDirectory: true)
        try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }
}

// MARK: The words and their pieces

/// The composer's words, each piece in them one attachment character, so it moves and
/// goes as one: the caret can't land inside it, Backspace takes it out whole, and the
/// field's undo puts it back. What the screen reads of it: the words as typed, with each
/// piece as U+FFFC, the attached files' ids and the links, in the order they're written.
@MainActor @Observable
final class ComposerBox {
    private(set) var typed = ""
    private(set) var attached: [String] = []
    private(set) var links: [String] = []
    @ObservationIgnored weak var view: PieceTextView?
    /// Set by the composer: opens a tapped piece, looks up a pasted link, and hears the
    /// field take the keyboard.
    @ObservationIgnored var opened: (Piece) -> Void = { _ in }
    @ObservationIgnored var pasted: (String) -> Void = { _ in }
    @ObservationIgnored var cardPasted: (String) -> Void = { _ in }
    /// A picture pasted, as its bytes, to attach; or one that couldn't be read.
    @ObservationIgnored var picturePasted: (Data) -> Void = { _ in }
    @ObservationIgnored var pictureFailed: () -> Void = {}
    /// A video pasted, as a copy of its file, to attach; or one that couldn't be read.
    @ObservationIgnored var videoPasted: (URL) -> Void = { _ in }
    @ObservationIgnored var videoFailed: () -> Void = {}
    @ObservationIgnored var focused: () -> Void = {}
    /// Hears each change to what the field holds, to keep it as the chat's draft.
    @ObservationIgnored var edited: () -> Void = {}
    /// The pieces put in before the field was made, and a draft put back before it was.
    @ObservationIgnored private var waiting: [Piece] = []
    @ObservationIgnored private var waitingDraft: [Either]?

    /// Reads the field again after it changed.
    func changed() {
        guard let v = view else { return }
        typed = v.text ?? ""
        var att: [String] = []
        var lin: [String] = []
        for case .piece(let p) in parts() {
            if p.id.hasPrefix(PieceKind.attach) { att.append(String(p.id.dropFirst(PieceKind.attach.count))) }
            if p.id.hasPrefix(PieceKind.link) { lin.append(String(p.id.dropFirst(PieceKind.link.count))) }
        }
        if att != attached { attached = att }
        if lin != links { links = lin }
        edited()
    }

    /// A chat's draft back in the empty field, as it was left, with the caret after it.
    /// It's no edit for the field's undo to take back.
    func restore(_ parts: [Either]) {
        guard let v = view else {
            waitingDraft = parts
            return
        }
        guard v.textStorage.length == 0 else { return }
        let made = NSMutableAttributedString()
        for part in parts {
            switch part {
            case .words(let w): made.append(NSAttributedString(string: w, attributes: v.typingAttributes))
            case .piece(let p): made.append(v.piece(p))
            }
        }
        v.attributedText = made
        v.selectedRange = NSRange(location: made.length, length: 0)
        v.undoManager?.removeAllActions()
        v.redraw()
        changed()
    }

    /// The field's words and pieces, in order.
    func parts() -> [Either] {
        guard let v = view else { return [] }
        return v.parts(in: NSRange(location: 0, length: v.textStorage.length))
    }

    /// Puts a piece in at the caret, or in place of what's typed from character `from`
    /// to the caret (an @ and what follows it), with a space after it.
    func put(_ piece: Piece, replacingFrom from: Int? = nil, space: Bool = true) {
        guard let v = view else {
            waiting.append(piece)
            return
        }
        var range = v.selectedRange
        if let from {
            let text = v.text ?? ""
            let start = text.index(text.startIndex, offsetBy: min(from, text.count))
            let at = NSRange(start..<start, in: text).location
            range = NSRange(location: at, length: max(0, v.selectedRange.location - at))
        }
        let made = NSMutableAttributedString(attributedString: v.piece(piece))
        if space { made.append(NSAttributedString(string: " ", attributes: v.typingAttributes)) }
        v.edit(range, made)
    }

    /// Words back in the field while it's empty: an answer the instance refused.
    func fill(_ words: String) {
        guard let v = view, (v.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        v.edit(NSRange(location: 0, length: v.textStorage.length), NSAttributedString(string: words, attributes: v.typingAttributes))
    }

    /// Makes the `count` characters from character `from` the piece, as an edit the undo
    /// puts back, the caret staying after what followed them.
    func make(_ piece: Piece, from: Int, count: Int) {
        guard let v = view else { return }
        let text = v.text ?? ""
        let start = text.index(text.startIndex, offsetBy: min(from, text.count))
        let at = NSRange(start..<start, in: text).location
        let caret = v.selectedRange.location
        guard at + count <= v.textStorage.length, caret >= at + count else { return }
        let made = v.piece(piece)
        v.edit(NSRange(location: at, length: count), made)
        v.selectedRange = NSRange(location: min(caret - count + made.length, v.textStorage.length), length: 0)
    }

    /// The field's words up to the caret, each piece as U+FFFC.
    func beforeCaret() -> String? {
        guard let v = view else { return nil }
        let s = v.textStorage.string as NSString
        return s.substring(to: min(v.selectedRange.location, s.length))
    }

    /// Takes out the piece of the attached file `id`, and the space after it, as an edit
    /// the field's undo puts back.
    func take(_ id: String) {
        guard let v = view, let range = v.range(of: PieceKind.attach + id) else { return }
        let s = v.textStorage.string as NSString
        let end = range.upperBound < s.length && s.substring(with: NSRange(location: range.upperBound, length: 1)) == " " ? range.length + 1 : range.length
        v.edit(NSRange(location: range.location, length: end), NSAttributedString())
    }

    /// Empties the field once the message has gone.
    func clear() {
        guard let v = view else { return }
        v.attributedText = NSAttributedString(string: "", attributes: v.typingAttributes)
        v.undoManager?.removeAllActions()
        changed()
    }

    /// The draft and the pieces waiting for the field, once it's made.
    func adopt(_ v: PieceTextView) {
        view = v
        if let d = waitingDraft {
            waitingDraft = nil
            restore(d)
        }
        for p in waiting { put(p) }
        waiting = []
        changed()
    }
}

/// A piece in the field: one character, drawn as the sent message draws what it is.
final class PieceAttachment: NSTextAttachment {
    var piece = Piece(id: "", text: "")
    /// What it was last drawn as, so it's drawn again only when that changes.
    var drawn = ""
}

/// The composer's field: a text view whose pieces are attachments, which pastes a link
/// on its own as its preview. What's copied from it is its words, each piece as words
/// (`copiedText`), with its emoji and mentions kept beside them (`keptParts`), so a paste
/// here puts them back.
final class PieceTextView: UITextView {
    weak var box: ComposerBox?
    var art = PieceArt()

    /// The pasteboard type the pieces copied from the field are kept in, as JSON.
    static let piecesType = "no.aaenz.loom.pieces"

    /// The words and pieces in `range`, in order.
    func parts(in range: NSRange) -> [Either] {
        var out: [Either] = []
        let s = textStorage.string as NSString
        textStorage.enumerateAttribute(.attachment, in: range) { value, range, _ in
            if let a = value as? PieceAttachment {
                out.append(.piece(a.piece))
            } else {
                let words = s.substring(with: range).replacingOccurrences(of: "\u{FFFC}", with: "")
                if !words.isEmpty { out.append(.words(words)) }
            }
        }
        return out
    }

    override func copy(_ sender: Any?) {
        guard selectedRange.length > 0 else { return super.copy(sender) }
        let parts = parts(in: selectedRange)
        var item: [String: Any] = [UTType.utf8PlainText.identifier: copiedText(parts)]
        if let kept = keptParts(parts).flatMap({ try? JSONEncoder().encode($0) }) {
            item[Self.piecesType] = kept
        }
        UIPasteboard.general.setItems([item])
    }

    override func cut(_ sender: Any?) {
        guard selectedRange.length > 0 else { return super.cut(sender) }
        copy(sender)
        edit(selectedRange, NSAttributedString())
    }

    override func paste(_ sender: Any?) {
        let board = UIPasteboard.general
        if let parts = pastedParts(board.string, kept: board.data(forPasteboardType: Self.piecesType)) {
            let made = NSMutableAttributedString()
            for part in parts {
                switch part {
                case .words(let w): made.append(NSAttributedString(string: w, attributes: typingAttributes))
                case .piece(let p): made.append(piece(p))
                }
            }
            edit(selectedRange, made)
            return
        }
        if let text = board.string, let url = pastedCard(text) {
            pasteCard(url)
            return
        }
        if let text = board.string, let url = pastedLink(text) {
            pasteLink(url)
            return
        }
        let video = board.contains(pasteboardTypes: [UTType.movie.identifier])
        if !board.hasStrings, board.hasImages || video, pastePictures(board.itemProviders) { return }
        super.paste(sender)
    }

    // MARK: Pictures pasted

    // A picture pasted, with Paste or from the keyboard's suggestion of the newest
    // screenshot or photo, is attached as a photo picked is. Each way it may come is
    // taken: Paste, item providers (`paste(itemProviders:)`), and the text paste the
    // field does itself (`pasteDelegate`).

    /// Lets the field take pictures and videos as well as words.
    func takePictures() {
        let words = pasteConfiguration?.acceptableTypeIdentifiers ?? [UTType.text.identifier]
        pasteConfiguration = UIPasteConfiguration(acceptableTypeIdentifiers: words + [UTType.image.identifier, UTType.movie.identifier])
        pasteDelegate = self
    }

    /// Whether what came is a picture rather than words.
    static func isPicture(_ p: NSItemProvider) -> Bool {
        p.hasItemConformingToTypeIdentifier(UTType.image.identifier) && !p.hasItemConformingToTypeIdentifier(UTType.text.identifier)
    }

    /// Whether what came is a video rather than words or a picture (docs/chat.md, "Videos").
    static func isVideo(_ p: NSItemProvider) -> Bool {
        p.hasItemConformingToTypeIdentifier(UTType.movie.identifier) && !p.hasItemConformingToTypeIdentifier(UTType.text.identifier) && !isPicture(p)
    }

    /// Whether what came is attached rather than put in the words: a picture or a video.
    static func isAttached(_ p: NSItemProvider) -> Bool { isPicture(p) || isVideo(p) }

    /// Attaches each picture and video among `providers`. Gives whether there was one.
    func pastePictures(_ providers: [NSItemProvider]) -> Bool {
        let pictures = providers.filter(Self.isPicture)
        for p in pictures { pastePicture(p) }
        let videos = providers.filter(Self.isVideo)
        for p in videos { pasteVideo(p) }
        return !pictures.isEmpty || !videos.isEmpty
    }

    private func pasteVideo(_ p: NSItemProvider) {
        // Its file is there only while the handler runs, on the provider's own thread:
        // copied to the temporary folder first, which `attachVideo` copies on from.
        _ = p.loadFileRepresentation(forTypeIdentifier: UTType.movie.identifier) { @Sendable [weak self] url, _ in
            let copy = url.flatMap { url -> URL? in
                let to = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "-" + url.lastPathComponent)
                return (try? FileManager.default.copyItem(at: url, to: to)) == nil ? nil : to
            }
            Task { @MainActor [weak self] in
                guard let box = self?.box else { return }
                if let copy {
                    box.videoPasted(copy)
                } else {
                    box.videoFailed()
                }
            }
        }
    }

    private func pastePicture(_ p: NSItemProvider) {
        // The bytes come on the provider's own thread.
        _ = p.loadDataRepresentation(forTypeIdentifier: UTType.image.identifier) { @Sendable [weak self] data, _ in
            Task { @MainActor [weak self] in
                guard let box = self?.box else { return }
                if let data {
                    box.picturePasted(data)
                } else {
                    box.pictureFailed()
                }
            }
        }
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(paste(_:)), UIPasteboard.general.hasImages || UIPasteboard.general.contains(pasteboardTypes: [UTType.movie.identifier]) { return true }
        return super.canPerformAction(action, withSender: sender)
    }

    override func canPaste(_ itemProviders: [NSItemProvider]) -> Bool {
        itemProviders.contains(where: Self.isAttached) || super.canPaste(itemProviders)
    }

    override func paste(itemProviders: [NSItemProvider]) {
        _ = pastePictures(itemProviders)
        let words = itemProviders.filter { !Self.isAttached($0) }
        if !words.isEmpty { super.paste(itemProviders: words) }
    }

    /// A link pasted on its own: first as its address, then, as an edit of its own, as
    /// its piece, so an undo right after takes it back to the address.
    func pasteLink(_ url: String) {
        let at = selectedRange.location
        edit(selectedRange, NSAttributedString(string: url, attributes: typingAttributes))
        box?.pasted(url)
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            let range = NSRange(location: at, length: (url as NSString).length)
            guard range.upperBound <= self.textStorage.length,
                  self.textStorage.attributedSubstring(from: range).string == url else { return }
            self.edit(range, self.piece(linkPiece(url)))
        }
    }

    /// An Acta card's link pasted on its own: first as its address, then, as an edit of
    /// its own, as its pill, as the desktop's composer makes it (docs/chat.md, "Cards in
    /// messages").
    func pasteCard(_ url: String) {
        let at = selectedRange.location
        edit(selectedRange, NSAttributedString(string: url, attributes: typingAttributes))
        box?.cardPasted(url)
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            let range = NSRange(location: at, length: (url as NSString).length)
            guard range.upperBound <= self.textStorage.length,
                  self.textStorage.attributedSubstring(from: range).string == url else { return }
            self.edit(range, self.piece(cardPiece(url)))
        }
    }

    /// The first emoji typed as a character, from the keyboard's emoji or a paste, made
    /// its piece, so it's drawn with Twemoji as the message will show it (docs/chat.md,
    /// "Emoji"). Gives whether there was one; the field's change brings the next.
    func pieceEmoji() -> Bool {
        guard markedTextRange == nil else { return false }
        let text = textStorage.string
        var found: (NSRange, String)?
        text.enumerateSubstrings(in: text.startIndex..., options: .byComposedCharacterSequences) { sub, range, _, stop in
            guard let sub, let c = sub.first, Emoji.name(c) != nil else { return }
            let r = NSRange(range, in: text)
            if self.textStorage.attribute(.attachment, at: r.location, effectiveRange: nil) == nil {
                found = (r, sub)
                stop = true
            }
        }
        guard let (range, emoji) = found else { return false }
        let caret = selectedRange.location
        edit(range, piece(emojiPiece(emoji)))
        // The caret stays where it was among the words.
        let at = range.location < caret ? caret - range.length + 1 : caret
        selectedRange = NSRange(location: min(at, textStorage.length), length: 0)
        return true
    }

    /// How wide a piece may be: the field's line, once it has one.
    private var line: CGFloat {
        let w = bounds.width - textContainerInset.left - textContainerInset.right - textContainer.lineFragmentPadding * 2
        return w > 40 ? w.rounded(.down) : .greatestFiniteMagnitude
    }

    /// The width the pieces were last drawn for.
    private var drawnFor: CGFloat = 0

    override func layoutSubviews() {
        super.layoutSubviews()
        // A piece drawn before the field had its width is cut to it now.
        if bounds.width != drawnFor {
            drawnFor = bounds.width
            redraw()
        }
    }

    /// A piece as its attachment, drawn in the field's font.
    func piece(_ p: Piece) -> NSAttributedString {
        let a = PieceAttachment()
        a.piece = p
        art.draw(a, font: font ?? UIFont.systemFont(ofSize: 17), most: line)
        let made = NSMutableAttributedString(attachment: a)
        made.addAttributes(typingAttributes, range: NSRange(location: 0, length: made.length))
        return made
    }

    /// Where the piece with this id is.
    func range(of id: String) -> NSRange? {
        var found: NSRange?
        textStorage.enumerateAttribute(.attachment, in: NSRange(location: 0, length: textStorage.length)) { value, range, stop in
            if let a = value as? PieceAttachment, a.piece.id == id {
                found = range
                stop.pointee = true
            }
        }
        return found
    }

    /// Replaces `range` with `new`, as an edit the undo puts back, the caret after it.
    func edit(_ range: NSRange, _ new: NSAttributedString) {
        let old = textStorage.attributedSubstring(from: range)
        let back = NSRange(location: range.location, length: new.length)
        undoManager?.registerUndo(withTarget: self) { v in v.edit(back, old) }
        textStorage.replaceCharacters(in: range, with: new)
        selectedRange = NSRange(location: range.location + new.length, length: 0)
        delegate?.textViewDidChange?(self)
    }

    /// Draws each piece again, as what it shows changed: a link's page was looked up, a
    /// picture's tiny copy was made, or files came to stand side by side.
    func redraw() {
        let all = NSRange(location: 0, length: textStorage.length)
        guard all.length > 0 else { return }
        art.together = together()
        textStorage.beginEditing()
        textStorage.enumerateAttribute(.attachment, in: all) { value, range, _ in
            guard let a = value as? PieceAttachment else { return }
            if art.draw(a, font: font ?? UIFont.systemFont(ofSize: 17), most: line) {
                textStorage.edited(.editedAttributes, range: range, changeInLength: 0)
            }
        }
        textStorage.endEditing()
    }

    /// The attached files that stand beside another, with only spaces between them.
    private func together() -> Set<String> {
        var spans: [(NSRange, String)] = []
        textStorage.enumerateAttribute(.attachment, in: NSRange(location: 0, length: textStorage.length)) { value, range, _ in
            if let a = value as? PieceAttachment, a.piece.id.hasPrefix(PieceKind.attach) { spans.append((range, a.piece.id)) }
        }
        let s = textStorage.string as NSString
        var out: Set<String> = []
        for (a, b) in zip(spans, spans.dropFirst()) {
            let gap = s.substring(with: NSRange(location: a.0.upperBound, length: b.0.location - a.0.upperBound))
            if gap.trimmingCharacters(in: .whitespaces).isEmpty {
                out.insert(a.1)
                out.insert(b.1)
            }
        }
        return out
    }
}

extension PieceTextView: UITextPasteDelegate {
    /// A picture or a video among what the field pastes itself is attached, and leaves
    /// nothing in the words; the rest pastes as it would.
    func textPasteConfigurationSupporting(_ s: any UITextPasteConfigurationSupporting, transform item: any UITextPasteItem) {
        if Self.isAttached(item.itemProvider) {
            _ = pastePictures([item.itemProvider])
            item.setNoResult()
        } else {
            item.setDefaultResult()
        }
    }
}

/// What a piece is drawn from, read from the model as the composer is drawn: the agents'
/// colours and threads, the attached files and their tiny pictures, and the links'
/// pages.
struct PieceArt {
    var agents: [String: Agent] = [:]
    var files: [String: (name: String, path: String, picture: Bool)] = [:]
    var previews: [String: (title: String, icon: String?)] = [:]
    var together: Set<String> = []
    /// Where the person's own emoji pictures are, by id.
    var emojiPaths: [String: String] = [:]
    /// The cards pasted or typed, as they're looked up, by what names them.
    var cards: [String: CardPreview] = [:]
    /// Whether the app is dark, which a card's pill is drawn for.
    var dark = false

    init() {}

    @MainActor init(model: Model, dark: Bool = false) {
        emojiPaths = model.emoji.paths
        cards = model.acta.previews
        self.dark = dark
        for a in model.agents { agents[a.id] = a }
        for a in model.attachments + model.dropped {
            files[PieceKind.attach + a.id] = (a.name, model.picturePath(a), isPicture(a.name))
        }
        for (url, p) in model.linkPreviews {
            switch p {
            case .ready(let l):
                previews[url] = (l.title.trimmingCharacters(in: .whitespaces), l.icon.flatMap { model.files["\($0).thumb"] })
            default:
                break
            }
        }
    }

    /// Draws `a` as its piece is shown, no wider than `most` (its words cut at the end to
    /// fit), and gives whether it looks different now.
    @MainActor @discardableResult
    func draw(_ a: PieceAttachment, font: UIFont, most: CGFloat = .greatestFiniteMagnitude) -> Bool {
        let p = a.piece
        if p.id.hasPrefix(PieceKind.emoji) { return drawEmoji(a, font: font) }
        if p.id.hasPrefix(PieceKind.card) { return drawCard(a, font: font, most: most) }
        let ink = UIColor(P.ink)
        var icon: UIImage?
        // A picture's tiny copy, which fills its square; a symbol keeps its own shape.
        var picture = false
        var words = ""
        var color = ink
        var underline = true
        var medium = false
        switch LinkTo(p.id) {
        case .agent(let id):
            let name = String(p.text.drop { $0 == "@" })
            if let agent = agents[id] {
                color = UIColor(P.mention(agent.color))
                icon = MentionGlyph.agent(agent).withTintColor(color, renderingMode: .alwaysOriginal)
                underline = false
                medium = true
                words = name
            } else {
                words = "@\(name)"
                underline = false
            }
        case .file:
            icon = UIImage(systemName: isPicture(p.text) ? "photo" : "doc")?.withTintColor(UIColor(P.ink3), renderingMode: .alwaysOriginal)
            words = middleCut(p.text)
        case .skill(let name):
            // A skill picked from the + sheet: its book and its name.
            icon = UIImage(systemName: "book")?.withTintColor(UIColor(P.ink3), renderingMode: .alwaysOriginal)
            words = name
            underline = false
            medium = true
        default:
            if p.id.hasPrefix(PieceKind.attach) {
                let f = files[p.id]
                if let f, f.picture, let small = Pictures.kept(f.path, side: AttachedRow.picture) {
                    icon = small
                    picture = true
                } else {
                    icon = UIImage(systemName: f?.picture == true ? "photo" : "doc")?.withTintColor(UIColor(P.ink3), renderingMode: .alwaysOriginal)
                }
                words = together.contains(p.id) ? "" : middleCut(f?.name ?? p.text)
            } else if p.id.hasPrefix(PieceKind.link) {
                let url = String(p.id.dropFirst(PieceKind.link.count))
                let page = previews[url]
                if let path = page?.icon, let i = MarkdownView.siteIcon(path) {
                    icon = i
                } else {
                    icon = UIImage(systemName: "globe")?.withTintColor(UIColor(P.ink3), renderingMode: .alwaysOriginal)
                }
                let title = page?.title ?? ""
                words = title.isEmpty ? siteOf(url) : middleCut(title, 40)
            }
        }
        let key = "\(p.id)|\(words)|\(icon.map { ObjectIdentifier($0).hashValue } ?? 0)|\(color)|\(most)"
        if a.drawn == key { return false }
        a.drawn = key
        let face = medium ? (UIFont(name: "Geist-Medium", size: font.pointSize) ?? font) : font
        var attrs: [NSAttributedString.Key: Any] = [.font: face, .foregroundColor: color]
        if underline { attrs[.underlineStyle] = NSUnderlineStyle.single.rawValue }
        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingTail
        attrs[.paragraphStyle] = style
        let text = NSAttributedString(string: words, attributes: attrs)
        let side: CGFloat = 16
        let gap: CGFloat = words.isEmpty || icon == nil ? 0 : 3
        let textSize = text.size()
        let height = ceil(font.lineHeight)
        let before = (icon == nil ? 0 : side) + gap + 4
        let textWidth = min(ceil(textSize.width), max(0, most - before))
        let width = ceil(before + textWidth)
        let image = UIGraphicsImageRenderer(size: CGSize(width: width, height: height)).image { _ in
            var x: CGFloat = 2
            if let icon {
                let box = CGRect(x: x, y: (height - side) / 2, width: side, height: side)
                if picture {
                    Pictures.drawFilling(icon, in: box)
                } else {
                    UIBezierPath(roundedRect: box, cornerRadius: 3).addClip()
                    icon.draw(in: box)
                    UIGraphicsGetCurrentContext()?.resetClip()
                }
                x += side + gap
            }
            // One line, cut with an ellipsis where it doesn't fit.
            text.draw(with: CGRect(x: x, y: (height - textSize.height) / 2, width: textWidth, height: textSize.height),
                      options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine], context: nil)
        }
        a.image = image
        a.bounds = CGRect(x: 0, y: font.descender, width: width, height: height)
        return true
    }

    /// A card as its pill: its tile and id, and once it's looked up its title and dot.
    @MainActor
    private func drawCard(_ a: PieceAttachment, font: UIFont, most: CGFloat) -> Bool {
        let ref = String(a.piece.id.dropFirst(PieceKind.card.count))
        let preview = cards[ref]
        let key = "\(a.piece.id)|\(String(describing: preview))|\(most)|\(dark)|\(font.pointSize)"
        if a.drawn == key { return false }
        a.drawn = key
        let made = cardPieceImage(ref: ref, preview: preview, font: font, most: most, dark: dark)
        a.image = made.image
        a.bounds = made.bounds
        return true
    }

    /// An emoji as the message will show it: Twemoji's picture, or the person's own,
    /// a little bigger than the words, or its `:name:` until its picture is here.
    @MainActor
    private func drawEmoji(_ a: PieceAttachment, font: UIFont) -> Bool {
        let side = (font.pointSize * Emoji.inText).rounded()
        let image = Emoji.picture(of: a.piece.text, side: side, paths: emojiPaths)
        let key = "\(a.piece.id)|\(image != nil)|\(side)"
        if a.drawn == key { return false }
        a.drawn = key
        if let image {
            a.image = image
            a.bounds = CGRect(x: 0, y: (font.capHeight - side) / 2, width: side, height: side)
        } else {
            let text = NSAttributedString(string: Emoji.asNames(a.piece.text), attributes: [.font: font, .foregroundColor: UIColor(P.ink)])
            let size = CGSize(width: ceil(text.size().width), height: ceil(font.lineHeight))
            a.image = UIGraphicsImageRenderer(size: size).image { _ in text.draw(at: .zero) }
            a.bounds = CGRect(x: 0, y: font.descender, width: size.width, height: size.height)
        }
        return true
    }
}

/// Over the composer's words while a reply is written (docs/chat.md, "Replying to a message"):
/// whom it replies to and the first line of what, along a thin line in the colour of who
/// said it, and its ×.
private struct ReplyBar: View {
    @Environment(Session.self) private var session
    var reply: ReplyTo
    var cancel: () -> Void

    var body: some View {
        let (who, color) = quotedBy(reply, model: session.model)
        let head = reply.ask ? "Asking \(who) about" : reply.role == "person" && !reply.from.hasPrefix("a_") ? "Replying to yourself" : "Replying to \(who)"
        HStack(spacing: Tokens.Space.s) {
            RoundedRectangle(cornerRadius: 1).fill(color).frame(width: 2)
            VStack(alignment: .leading, spacing: 1) {
                Text(head).font(Fonts.ui(Tokens.PhoneSize.caption, .medium, relativeTo: .caption)).foregroundStyle(color)
                Text(reply.line.isEmpty ? reply.files.first?.name ?? "" : reply.line)
                    .font(Fonts.caption).foregroundStyle(P.ink2).lineLimit(1)
            }
            Spacer(minLength: 0)
            Button(action: cancel) {
                Image(systemName: "xmark").font(.system(size: 12, weight: .semibold)).foregroundStyle(P.ink3)
                    .frame(width: 28, height: 28).contentShape(Rectangle())
            }
            .accessibilityLabel("Cancel reply")
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.leading, Tokens.Space.s)
    }
}

/// The composer's field, growing to six lines, then scrolling.
private struct ComposerField: UIViewRepresentable {
    var box: ComposerBox
    var art: PieceArt

    func makeCoordinator() -> Coordinator { Coordinator(box: box) }

    func makeUIView(context: Context) -> PieceTextView {
        let v = PieceTextView()
        let font = UIFontMetrics(forTextStyle: .body).scaledFont(for: UIFont(name: Tokens.Font.ui, size: Tokens.PhoneSize.composer) ?? .systemFont(ofSize: Tokens.PhoneSize.composer))
        v.font = font
        v.adjustsFontForContentSizeCategory = true
        v.textColor = UIColor(P.ink)
        v.typingAttributes = [.font: font, .foregroundColor: UIColor(P.ink)]
        v.backgroundColor = .clear
        v.isScrollEnabled = false
        v.textContainerInset = UIEdgeInsets(top: 8, left: 0, bottom: 8, right: 0)
        v.textContainer.lineFragmentPadding = 2
        v.delegate = context.coordinator
        v.box = box
        v.art = art
        v.takePictures()
        v.accessibilityLabel = "Message"
        let tap = UITapGestureRecognizer(target: context.coordinator, action: #selector(Coordinator.tapped(_:)))
        tap.delegate = context.coordinator
        v.addGestureRecognizer(tap)
        v.setContentHuggingPriority(.defaultLow, for: .horizontal)
        v.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        box.adopt(v)
        return v
    }

    func updateUIView(_ v: PieceTextView, context: Context) {
        v.art = art
        v.redraw()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView v: PieceTextView, context: Context) -> CGSize? {
        let width = proposal.width ?? 240
        let fits = v.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
        let most = ceil((v.font?.lineHeight ?? 20) * 6) + v.textContainerInset.top + v.textContainerInset.bottom
        let scrolls = fits.height > most
        if v.isScrollEnabled != scrolls { v.isScrollEnabled = scrolls }
        return CGSize(width: width, height: min(fits.height, most))
    }

    @MainActor final class Coordinator: NSObject, UITextViewDelegate, UIGestureRecognizerDelegate {
        let box: ComposerBox
        init(box: ComposerBox) { self.box = box }

        func textViewDidChange(_ textView: UITextView) {
            box.changed()
            (textView as? PieceTextView)?.redraw()
        }

        func textViewDidBeginEditing(_ textView: UITextView) {
            box.focused()
        }

        /// A tap on a piece opens what it is.
        @objc func tapped(_ g: UITapGestureRecognizer) {
            guard let v = g.view as? PieceTextView else { return }
            let point = g.location(in: v)
            guard let pos = v.closestPosition(to: point) else { return }
            let at = v.offset(from: v.beginningOfDocument, to: pos)
            for i in [at, at - 1] where i >= 0 && i < v.textStorage.length {
                guard let a = v.textStorage.attribute(.attachment, at: i, effectiveRange: nil) as? PieceAttachment,
                      let start = v.position(from: v.beginningOfDocument, offset: i),
                      let end = v.position(from: start, offset: 1),
                      let range = v.textRange(from: start, to: end) else { continue }
                if v.firstRect(for: range).insetBy(dx: -4, dy: -4).contains(point) {
                    box.opened(a.piece)
                    return
                }
            }
        }

        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer) -> Bool {
            true
        }
    }
}

// MARK: What's attached, over the words

/// What's attached to the next message, as the sent message shows it: a picture as
/// itself, two or more as their fan, any other file as its pill. One row, however many
/// there are. A link is never in it: it's a piece in the words.
private struct AttachedRow: View {
    @Environment(Session.self) private var session
    var take: (String) -> Void
    /// Opens the pictures with these ids big, a tap on them (LOO-550).
    var view: ([String]) -> Void
    /// How big a piece's tiny picture is made, in points.
    static let picture: CGFloat = 32

    var body: some View {
        let model = session.model
        let pictures = model.attachments.filter { isPicture($0.name) && $0.error == nil }
        let others = model.attachments.filter { !(isPicture($0.name) && $0.error == nil) }
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(alignment: .bottom, spacing: Tokens.Space.s) {
                if pictures.count == 1, let a = pictures.first {
                    AttachedPicture(attachment: a, path: model.picturePath(a))
                        .contentShape(Rectangle())
                        .onTapGesture { view([a.id]) }
                        .accessibilityAddTraits(.isButton)
                        .overlay(alignment: .topTrailing) { cross("Remove \(a.name)") { take(a.id) } }
                } else if pictures.count > 1 {
                    AttachedFan(pictures: pictures, paths: pictures.map(model.picturePath))
                        .contentShape(Rectangle())
                        .onTapGesture { view(pictures.map(\.id)) }
                        .accessibilityAddTraits(.isButton)
                        .overlay(alignment: .topTrailing) {
                            cross("Remove \(pictures.count) pictures") { for a in pictures { take(a.id) } }
                        }
                }
                ForEach(others) { a in
                    FilePill(attachment: a) { take(a.id) }
                }
            }
            .padding(.horizontal, Tokens.Space.xs)
            .padding(.top, 2)
        }
    }

    private func cross(_ label: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: "xmark")
                .font(.system(size: 9, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 20, height: 20)
                .background(.black.opacity(0.6), in: Circle())
                .padding(3)
        }
        .accessibilityLabel(label)
    }
}

/// A picture waiting to go, as itself, faint while it goes up.
private struct AttachedPicture: View {
    var attachment: Attachment
    /// Where it's drawn from (`Model.picturePath`).
    var path: String
    @State private var image: UIImage?

    var body: some View {
        let side: CGFloat = 96
        let shown = image ?? Pictures.kept(path, side: side)
        let size = shown.map { Pictures.fit($0.size, in: CGSize(width: 200, height: side)) } ?? CGSize(width: side, height: side)
        Group {
            if let shown {
                Image(uiImage: shown).resizable().scaledToFill()
            } else {
                P.bubble
            }
        }
        .frame(width: size.width, height: size.height)
        .clipShape(RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous))
        .opacity(attachment.file == nil ? 0.6 : 1)
        .accessibilityLabel("Picture, \(attachment.name)")
        .task(id: path) {
            if !path.isEmpty, Pictures.kept(path, side: side) == nil { image = await Pictures.load(path, side: side) }
        }
    }
}

/// Two or more pictures waiting to go as the fan the message will have, at half its size.
private struct AttachedFan: View {
    var pictures: [Attachment]
    /// Where each is drawn from (`Model.picturePath`).
    var paths: [String]

    var body: some View {
        let (w, h): (CGFloat, CGFloat) = (120, 90)
        let reach = fanReach(pictures.count, aspect: h / w)
        ZStack {
            ForEach(fanCards(pictures.count), id: \.picture) { c in
                FanCard(path: paths[c.picture], size: CGSize(width: w, height: h), count: nil)
                    .scaleEffect(c.scale)
                    .rotationEffect(.degrees(c.tilt))
                    .offset(x: c.x * w)
            }
            FanCard(path: paths[0], size: CGSize(width: w, height: h), count: fanCount(pictures.count))
        }
        .frame(width: w, height: h)
        .padding(.leading, (reach.left * w).rounded(.up) + 4)
        .padding(.trailing, (reach.right * w).rounded(.up) + 4)
        .padding(.vertical, (reach.up * w).rounded(.up) + 4)
        .opacity(pictures.contains { $0.file == nil } ? 0.6 : 1)
        .accessibilityLabel("\(pictures.count) pictures")
    }

    private struct FanCard: View {
        var path: String
        var size: CGSize
        var count: String?
        @State private var image: UIImage?

        var body: some View {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
            let shown = image ?? Pictures.kept(path, side: size.width)
            Group {
                if let shown { Image(uiImage: shown).resizable().scaledToFill() } else { P.bubble }
            }
            .frame(width: size.width, height: size.height)
            .clipShape(shape)
            .overlay(shape.strokeBorder(P.line, lineWidth: 1))
            .overlay(alignment: .bottomTrailing) {
                if let count {
                    Text(count)
                        .font(Fonts.ui(Tokens.PhoneSize.caption, .medium))
                        .monospacedDigit()
                        .foregroundStyle(.white)
                        .padding(.horizontal, 5)
                        .frame(minWidth: 18, minHeight: 18)
                        .background(.black.opacity(0.6), in: Capsule())
                        .padding(Tokens.Space.xs)
                }
            }
            .shadow(color: .black.opacity(0.14), radius: 4, x: 0, y: 2)
            .task(id: path) {
                if !path.isEmpty, Pictures.kept(path, side: size.width) == nil { image = await Pictures.load(path, side: size.width) }
            }
        }
    }
}

/// Any other file waiting to go, as its pill: its icon, its name cut in the middle, its
/// size or how it's going up, and its ×.
private struct FilePill: View {
    var attachment: Attachment
    var remove: () -> Void

    var body: some View {
        HStack(spacing: Tokens.Space.s) {
            Image(systemName: "doc.text").foregroundStyle(P.ink3)
            VStack(alignment: .leading, spacing: 0) {
                Text(middleCut(attachment.name)).font(Fonts.caption).foregroundStyle(P.ink).lineLimit(1)
                Group {
                    if let error = attachment.error {
                        Text(error).foregroundStyle(P.bad)
                    } else if let f = attachment.file {
                        Text(When.size(f.size)).foregroundStyle(P.ink3)
                    } else {
                        Text("Sending…").foregroundStyle(P.ink3)
                    }
                }
                .font(Fonts.caption)
                .lineLimit(1)
            }
            Button(action: remove) {
                Image(systemName: "xmark").font(.system(size: 10, weight: .semibold)).foregroundStyle(P.ink3).frame(width: 22, height: 22)
            }
            .accessibilityLabel("Remove \(attachment.name)")
        }
        .padding(.leading, Tokens.Space.s)
        .padding(.trailing, 2)
        .padding(.vertical, 5)
        .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.row, style: .continuous).strokeBorder(P.line, lineWidth: 1))
        .accessibilityElement(children: .contain)
        .accessibilityLabel(attachment.name)
    }
}

/// The @ picker, over the composer (docs/chat.md, "Mentions"): the person's other agents that
/// match, each with its thread and its name in its colour and the first line of its
/// instructions, then the files in this agent's folder and the shared one, each with its
/// icon, its name and its folder. A tap takes one.
private struct MentionPicker: View {
    var picks: [Pick]
    var take: (Pick) -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.card, style: .continuous)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(picks.enumerated()), id: \.offset) { _, pick in
                Button {
                    take(pick)
                } label: {
                    row(pick)
                        .padding(.horizontal, Tokens.Space.m)
                        .frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .padding(.vertical, Tokens.Space.xs)
        .background(P.raised, in: shape)
        .overlay(shape.strokeBorder(P.lineStrong, lineWidth: 1))
        .shadow(color: .black.opacity(0.08), radius: 12, y: 4)
    }

    @ViewBuilder
    private func row(_ pick: Pick) -> some View {
        HStack(spacing: Tokens.Space.s) {
            switch pick {
            case .agent(let a, let about):
                Image(uiImage: MentionGlyph.agent(a))
                    .renderingMode(.template)
                    .foregroundStyle(P.mention(a.color))
                    .frame(width: 18)
                Text(a.name)
                    .font(Fonts.ui(Tokens.PhoneSize.small, .medium, relativeTo: .subheadline))
                    .foregroundStyle(P.mention(a.color))
                    .layoutPriority(1)
                Text(about).font(Fonts.small).foregroundStyle(P.ink3)
            case .everyone(let count):
                Image(systemName: "person.3")
                    .font(.system(size: 12))
                    .foregroundStyle(P.ink2)
                    .frame(width: 18)
                Text("@everyone")
                    .font(Fonts.ui(Tokens.PhoneSize.small, .medium, relativeTo: .subheadline))
                    .foregroundStyle(P.ink)
                    .layoutPriority(1)
                Text("all \(count)").font(Fonts.small).foregroundStyle(P.ink3)
            case .file(let f):

                Image(systemName: isPicture(f.name) ? "photo" : "doc")
                    .font(.system(size: 13))
                    .foregroundStyle(P.ink3)
                    .frame(width: 18)
                Text(middleCut(f.name)).font(Fonts.small).foregroundStyle(P.ink).layoutPriority(1)
                Text(f.place).font(Fonts.small).foregroundStyle(P.ink3)
            }
        }
        .lineLimit(1)
        .truncationMode(.tail)
        .accessibilityElement(children: .combine)
    }
}

/// The dictated words in the composer as they're drawn (LOO-445). Each new or changed
/// word comes into focus over its place, a little low and blurred, rising and sharpening,
/// while the field's own glyphs for it are clear; the blur is the label's shadow, as UIKit
/// blurs no text. The words the engine may still change are faint, and turn to the
/// field's ink once it keeps them. With Reduce Motion only the colour changes.
@MainActor final class HeardWords {
    private var words: [String] = []
    private var kept = 0
    private var rising: Set<Int> = []
    private var labels: [UILabel] = []
    private var ink: UIColor = .label

    private static let focus = 0.38
    private static let settle = 0.35
    private var faint: UIColor { ink.withAlphaComponent(0.4) }

    /// A new dictation: no words drawn yet.
    func reset() {
        words = []
        kept = 0
    }

    /// The message sent while dictating (LOO-448): the words still rising go with it.
    func drop() {
        for l in labels { l.removeFromSuperview() }
        labels = []
        rising = []
        reset()
    }

    /// The words this dictation has put in from `at`, the first of them as many as
    /// `keptText` has kept.
    func draw(_ v: UITextView, at: Int, put: String, kept keptText: String) {
        ink = (v.typingAttributes[.foregroundColor] as? UIColor) ?? .label
        let spans = HeardWords.spans(put)
        let keptNow = keptText.split(whereSeparator: \.isWhitespace).count
        let newlyKept = keptNow > kept
        let calm = UIAccessibility.isReduceMotionEnabled
        let before = words
        words = spans.map(\.1)
        kept = keptNow
        var colour: [(NSRange, UIColor)] = []
        for (i, (r, w)) in spans.enumerated() {
            let range = NSRange(location: at + r.location, length: r.length)
            let c = i < keptNow ? ink : faint
            let fresh = i >= before.count || before[i] != w
            if fresh && !calm {
                focusIn(v, range, w, i)
            } else if !rising.contains(i) {
                colour.append((range, c))
            }
        }
        let paint = {
            for (range, c) in colour where NSMaxRange(range) <= v.textStorage.length {
                v.textStorage.addAttribute(.foregroundColor, value: c, range: range)
            }
        }
        if newlyKept && !calm {
            UIView.transition(with: v, duration: HeardWords.settle, options: [.transitionCrossDissolve, .allowUserInteraction], animations: paint)
        } else {
            paint()
        }
    }

    /// Each word in `text`, by its range there.
    static func spans(_ text: String) -> [(NSRange, String)] {
        let ns = text as NSString
        var out: [(NSRange, String)] = []
        var start = -1
        for i in 0...ns.length {
            let space = i == ns.length || (UnicodeScalar(ns.character(at: i)).map { CharacterSet.whitespacesAndNewlines.contains($0) } ?? false)
            if space, start >= 0 {
                let r = NSRange(location: start, length: i - start)
                out.append((r, ns.substring(with: r)))
                start = -1
            } else if !space, start < 0 {
                start = i
            }
        }
        return out
    }

    private func focusIn(_ v: UITextView, _ range: NSRange, _ word: String, _ i: Int) {
        v.layoutIfNeeded()
        guard let start = v.position(from: v.beginningOfDocument, offset: range.location),
              let end = v.position(from: start, offset: range.length),
              let span = v.textRange(from: start, to: end)
        else { return }
        let rect = v.firstRect(for: span)
        let colour = i < kept ? ink : faint
        guard !rect.isNull, !rect.isInfinite, rect.width > 0 else {
            v.textStorage.addAttribute(.foregroundColor, value: colour, range: range)
            return
        }
        rising.insert(i)
        v.textStorage.addAttribute(.foregroundColor, value: UIColor.clear, range: range)
        let label = UILabel()
        label.font = (v.typingAttributes[.font] as? UIFont) ?? v.font ?? .preferredFont(forTextStyle: .body)
        label.text = word
        label.textColor = colour
        label.sizeToFit()
        label.center = CGPoint(x: rect.midX, y: rect.midY)
        label.isUserInteractionEnabled = false
        label.isAccessibilityElement = false
        label.alpha = 0
        label.transform = CGAffineTransform(translationX: 0, y: 5)
        label.layer.shadowColor = colour.cgColor
        label.layer.shadowOffset = .zero
        label.layer.shadowRadius = 0
        label.layer.shadowOpacity = 0
        let blur = CABasicAnimation(keyPath: "shadowRadius")
        blur.fromValue = 4
        blur.toValue = 0
        let haze = CABasicAnimation(keyPath: "shadowOpacity")
        haze.fromValue = 1
        haze.toValue = 0
        let both = CAAnimationGroup()
        both.animations = [blur, haze]
        both.duration = HeardWords.focus
        both.timingFunction = CAMediaTimingFunction(name: .easeOut)
        label.layer.add(both, forKey: "focus")
        v.addSubview(label)
        labels.append(label)
        UIView.animate(withDuration: HeardWords.focus, delay: 0, options: [.curveEaseOut, .allowUserInteraction]) {
            label.alpha = 1
            label.transform = .identity
        } completion: { [weak self, weak v] _ in
            label.removeFromSuperview()
            guard let self, let v else { return }
            self.labels.removeAll { $0 === label }
            self.rising.remove(i)
            guard NSMaxRange(range) <= v.textStorage.length,
                  (v.textStorage.string as NSString).substring(with: range) == word
            else { return }
            // Once the dictation is over every word is kept.
            let now = self.words.isEmpty || i < self.kept ? self.ink : self.faint
            v.textStorage.addAttribute(.foregroundColor, value: now, range: range)
        }
    }
}

/// A video picked in Photos, as a copy of its file in the temporary folder, which
/// `attachVideo` makes smaller from: Photos gives the file only while it hands it over.
struct PickedVideo: Transferable {
    let url: URL

    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(contentType: .movie) { video in
            SentTransferredFile(video.url)
        } importing: { received in
            let to = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + "-" + received.file.lastPathComponent)
            try FileManager.default.copyItem(at: received.file, to: to)
            return PickedVideo(url: to)
        }
    }
}
