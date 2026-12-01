import SwiftUI

/// What's new (PLAN.md, "What's new"): a sheet from the bottom with a thread over its
/// title, the version and date in mono, each release's sections with their items as
/// Markdown, the releases before the newest collapsed under it, and a wide Got it.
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
                    .padding(.bottom, Tokens.Space.s)
                ReleaseNotes(release: newest)
                if releases.count > 1 {
                    Rectangle().fill(P.line).frame(height: 1).padding(.top, Tokens.Space.l).padding(.bottom, Tokens.Space.xs)
                }
                ForEach(releases.dropFirst()) { r in
                    let open = expanded.contains(r.version)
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
                            Text("loom \(r.version)").font(Fonts.ui(Tokens.PhoneSize.body, .medium)).foregroundStyle(P.ink)
                            Spacer()
                            Text(r.day).font(Fonts.caption).foregroundStyle(P.ink3)
                        }
                        .padding(.vertical, Tokens.Space.m)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    if open {
                        ReleaseNotes(release: r)
                            .padding(.leading, Tokens.Space.xl)
                            .padding(.bottom, Tokens.Space.m)
                            .transition(.opacity)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// One release's sections: each title small and quiet, its items as Markdown with a dot
/// before each.
struct ReleaseNotes: View {
    var release: Release

    var body: some View {
        VStack(alignment: .leading, spacing: Tokens.Space.s) {
            if !release.intro.isEmpty {
                MarkdownView(release.intro, font: Fonts.body, ink: P.ink2)
            }
            ForEach(release.sections.indices, id: \.self) { k in
                let s = release.sections[k]
                if !s.title.isEmpty {
                    Text(s.title)
                        .font(Fonts.ui(Tokens.PhoneSize.caption, .semibold))
                        .foregroundStyle(P.ink3)
                        .padding(.top, k == 0 && release.intro.isEmpty ? Tokens.Space.xs : Tokens.Space.m)
                }
                ForEach(s.items.indices, id: \.self) { j in
                    HStack(alignment: .firstTextBaseline, spacing: Tokens.Space.s + 2) {
                        Circle().fill(P.ink3).frame(width: 4, height: 4).alignmentGuide(.firstTextBaseline) { d in d[VerticalAlignment.center] + 4 }
                        MarkdownView(s.items[j], font: Fonts.body, ink: P.ink2)
                    }
                }
            }
        }
        .textSelection(.enabled)
    }
}
