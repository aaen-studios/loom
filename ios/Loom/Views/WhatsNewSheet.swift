import SwiftUI

/// What's new (docs/updates.md, "What's new"): a sheet from the bottom with a thread over its
/// title, the version and date in mono and the release's one line, each area of its notes
/// under its name as Markdown, the releases before the newest collapsed under it, and a
/// wide Got it.
struct WhatsNewSheet: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        VStack(spacing: 0) {
            ScrollView {
                WhatsNewNotes(releases: model.whatsNew.shown, expanded: Binding(get: { model.whatsNew.expanded }, set: { model.whatsNew.expanded = $0 }))
                    .padding(.horizontal, Tokens.PhoneSpace.gutter)
                    .padding(.top, Tokens.Space.xl)
                    .padding(.bottom, Tokens.Space.l)
            }
            Button {
                if let f = model.hideWhatsNew() { session.send(f) }
            } label: {
                Text("Got it")
                    .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                    .foregroundStyle(P.buttonInk)
                    .frame(maxWidth: .infinity, minHeight: 50)
                    .background(P.button, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            .buttonStyle(.plain)
            .padding(.horizontal, Tokens.PhoneSpace.gutter)
            .padding(.top, Tokens.Space.s)
            .padding(.bottom, Tokens.Space.l)
        }
        .background(P.bg)
        .presentationDragIndicator(.visible)
        .presentationDetents([.large])
    }
}

/// Settings → What's new: the newest releases, as the sheet shows them.
struct WhatsNewView: View {
    @Environment(Session.self) private var session

    var body: some View {
        let model = session.model
        ScrollView {
            WhatsNewNotes(releases: model.whatsNew.listed, expanded: Binding(get: { model.whatsNew.expanded }, set: { model.whatsNew.expanded = $0 }), titled: false)
                .padding(.horizontal, Tokens.PhoneSpace.gutter)
                .padding(.vertical, Tokens.Space.l)
        }
        .background(P.bg)
        .navigationTitle("What's new")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { session.send(model.openWhatsNew()) }
        .onDisappear {
            // Read here, the releases it showed that the person hadn't seen are seen.
            if let f = model.hideWhatsNew() { session.send(f) }
        }
    }
}

/// The releases' notes: the newest open, with the thread, title and date over it, and the
/// ones before it as rows that open in place.
struct WhatsNewNotes: View {
    var releases: [Release]
    @Binding var expanded: Set<String>
    /// The sheet has the thread and title; the settings page has its own title.
    var titled = true

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let newest = releases.first {
                if titled {
                    ThreadView(mood: .idle, color: P.thread("periwinkle"), large: true)
                        .frame(width: 72, height: 14)
                    Text("What's new")
                        .font(Fonts.heading)
                        .foregroundStyle(P.ink)
                        .padding(.top, Tokens.Space.m)
                }
                Text("loom \(newest.version) · \(newest.day)")
                    .font(Fonts.mono(Tokens.PhoneSize.small - 0.5))
                    .foregroundStyle(P.ink3)
                    .padding(.top, Tokens.Space.xs)
                if !newest.intro.isEmpty {
                    MarkdownView(newest.intro, font: Fonts.body, ink: P.ink2)
                        .padding(.top, Tokens.Space.s + 2)
                }
                ReleaseNotes(release: newest, intro: false)
                    .padding(.top, Tokens.Space.m)
                ForEach(Array(releases.dropFirst().enumerated()), id: \.element.id) { i, r in
                    let open = expanded.contains(r.version)
                    Rectangle().fill(P.line).frame(height: 1)
                        .padding(.top, i == 0 ? Tokens.Space.xl : 0)
                    Button {
                        withAnimation(.easeOut(duration: 0.2)) {
                            if open { expanded.remove(r.version) } else { expanded.insert(r.version) }
                        }
                    } label: {
                        HStack(spacing: Tokens.Space.s) {
                            Image(systemName: open ? "chevron.down" : "chevron.right")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(P.ink3)
                                .frame(width: 16)
                            Text("loom \(r.version)").font(Fonts.ui(Tokens.PhoneSize.body, .semibold)).foregroundStyle(P.ink)
                            Spacer()
                            Text(r.day).font(Fonts.mono(Tokens.PhoneSize.small - 0.5)).foregroundStyle(P.ink3)
                        }
                        .padding(.vertical, Tokens.Space.m)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if open {
                        ReleaseNotes(release: r)
                            .padding(.leading, Tokens.Space.xl)
                            .padding(.bottom, Tokens.Space.l)
                            .transition(.opacity)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// One release's areas: each area's name in small capitals in the thread's colour, then
/// what's under it as the chat draws Markdown, each item's bold headline in ink over
/// quieter words, and an item's own items quieter still (docs/updates.md, "What's new").
struct ReleaseNotes: View {
    var release: Release
    /// Its one line first, as for a release under the newest, whose own line is under the
    /// version.
    var intro = true

    var body: some View {
        let hasIntro = intro && !release.intro.isEmpty
        VStack(alignment: .leading, spacing: 0) {
            if hasIntro {
                MarkdownView(release.intro, font: Fonts.body, ink: P.ink2)
            }
            ForEach(release.sections.indices, id: \.self) { k in
                let s = release.sections[k]
                let first = k == 0 && !hasIntro
                if !s.title.isEmpty {
                    AreaName(title: s.title, first: first)
                } else if !first {
                    Color.clear.frame(height: Tokens.Space.m)
                }
                if !s.markdown.isEmpty {
                    MarkdownView(s.markdown, font: Fonts.body, ink: P.ink2, strongInk: true, quiet: P.ink3)
                }
            }
            if !release.thanks.isEmpty {
                AreaName(title: "Thanks", first: !hasIntro && release.sections.isEmpty)
                ForEach(release.thanks.indices, id: \.self) { k in
                    ThanksRow(thanks: release.thanks[k])
                }
            }
        }
        .textSelection(.enabled)
    }
}

/// An area's name in What's new, in small capitals in the thread's colour.
private struct AreaName: View {
    var title: String
    var first: Bool

    var body: some View {
        Text(title)
            .font(Fonts.ui(Tokens.PhoneSize.caption, .semibold))
            .textCase(.uppercase)
            .tracking(0.75)
            .foregroundStyle(P.thread("periwinkle"))
            .padding(.top, first ? Tokens.Space.xs : Tokens.Space.xl - 2)
            .padding(.bottom, Tokens.Space.s)
    }
}

/// A person in Thanks: their GitHub picture, or their initial on a tile without one, then
/// their name in ink and what they did.
private struct ThanksRow: View {
    var thanks: Thanks

    var body: some View {
        HStack(alignment: .top, spacing: Tokens.Space.s + 2) {
            Group {
                if let picture = UIImage(data: thanks.avatar) {
                    Image(uiImage: picture).resizable().interpolation(.high)
                } else {
                    Text(thanks.initial)
                        .font(Fonts.ui(Tokens.PhoneSize.caption - 1, .semibold))
                        .foregroundStyle(P.ink2)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(P.raised)
                        .overlay(RoundedRectangle(cornerRadius: 5, style: .continuous).strokeBorder(P.line, lineWidth: 1))
                }
            }
            .frame(width: 22, height: 22)
            .clipShape(RoundedRectangle(cornerRadius: 5, style: .continuous))
            .padding(.top, 1)
            .accessibilityHidden(true)
            MarkdownView(thanks.markdown, font: Fonts.body, ink: P.ink2, strongInk: true)
        }
        .padding(.bottom, Tokens.Space.xs + 2)
    }
}
