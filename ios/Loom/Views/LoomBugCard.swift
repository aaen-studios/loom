import SwiftUI
import UIKit

/// A bug report for loom itself at the end of an agent's reply (LoomBug.swift). As a
/// draft: a ladybug, its title and where it's for, the body's first lines with Show all,
/// a similar open issue with Add to it instead, and Report on GitHub, Edit, Not now and
/// Don't ask again. Edit makes the title and the body editable in place, the body in
/// mono, and Done keeps the changes. Once answered, its head and how it went, quiet.
struct LoomBugCard: View {
    @Environment(Session.self) private var session
    var card: Card

    @State private var editing = false
    @State private var expanded = false
    @State private var titleText = ""
    @State private var bodyText = ""

    var body: some View {
        if let bug = card.bug {
            let shape = RoundedRectangle(cornerRadius: Tokens.Radius.bubble, style: .continuous)
            VStack(alignment: .leading, spacing: Tokens.Space.m) {
                if let status = bug.status {
                    head(bug.title, sub: bug.sub)
                    Text(status).font(Fonts.small).foregroundStyle(P.ink3)
                } else if editing {
                    head("Report a bug in loom", sub: bug.repo)
                    TextField("Title", text: $titleText, axis: .vertical)
                        .font(Fonts.small)
                        .foregroundStyle(P.ink)
                        .lineLimit(1...3)
                        .padding(.vertical, Tokens.Space.s)
                        .boxed()
                    TextEditor(text: $bodyText)
                        .font(Fonts.code)
                        .foregroundStyle(P.ink2)
                        .scrollContentBackground(.hidden)
                        .autocorrectionDisabled()
                        .frame(minHeight: 160, maxHeight: 260)
                        .padding(.horizontal, Tokens.Space.s)
                        .padding(.vertical, Tokens.Space.xs)
                        .background(P.bg, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
                        .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
                    similar(bug)
                    buttons(bug)
                } else {
                    head(bug.title, sub: bug.sub)
                    words(bug)
                    similar(bug)
                    buttons(bug)
                }
                if !card.error.isEmpty {
                    Text(card.error).font(Fonts.small).foregroundStyle(P.bad)
                }
            }
            .padding(Tokens.Space.l)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(P.cardFill, in: shape)
            .overlay(shape.strokeBorder(P.cardEdge, lineWidth: 1))
            .shadow(color: .black.opacity(0.07), radius: 14, y: 8)
            .accessibilityElement(children: .contain)
        }
    }

    /// The ladybug, then its title with the line under it.
    private func head(_ title: String, sub: String) -> some View {
        HStack(alignment: .top, spacing: Tokens.Space.m) {
            CardIcon(icon: "ladybug", tint: P.ink2)
            VStack(alignment: .leading, spacing: 3) {
                Text(title)
                    .font(Fonts.ui(Tokens.PhoneSize.body, .semibold))
                    .foregroundStyle(P.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if !sub.isEmpty {
                    Text(sub)
                        .font(Fonts.caption)
                        .foregroundStyle(P.ink3)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    /// The body: its first lines, or all of it once Show all is pressed.
    @ViewBuilder private func words(_ bug: LoomBug) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Space.xs) {
            if expanded {
                MarkdownView(bug.body, font: Fonts.small, ink: P.ink2)
            } else {
                Text(bug.prose)
                    .font(Fonts.small)
                    .foregroundStyle(P.ink2)
                    .lineSpacing(3)
                    .lineLimit(3)
                    .truncationMode(.tail)
            }
            if bug.folds {
                Button(expanded ? "Show less" : "Show all") {
                    withAnimation(.easeOut(duration: 0.15)) { expanded.toggle() }
                }
                .font(Fonts.caption)
                .foregroundStyle(P.ink3)
                .buttonStyle(.plain)
            }
        }
    }

    /// The open issue that looks like the same bug, with Add to it instead.
    @ViewBuilder private func similar(_ bug: LoomBug) -> some View {
        if let s = bug.similar {
            VStack(spacing: Tokens.Space.s) {
                Divider().overlay(P.line)
                HStack(spacing: Tokens.Space.s) {
                    (Text("Similar: ").foregroundStyle(P.ink3) + Text("#\(s.number) \(s.title)").foregroundStyle(P.ink2))
                        .lineLimit(1)
                        .truncationMode(.tail)
                    Spacer(minLength: Tokens.Space.s)
                    Button("Add to it instead") { answer("similar") }
                        .foregroundStyle(P.ink)
                        .fontWeight(.medium)
                        .buttonStyle(.plain)
                        .disabled(card.sending)
                }
                .font(Fonts.caption)
            }
        }
    }

    /// Report on GitHub, Edit (Done while it's edited), Not now, and Don't ask again,
    /// quiet.
    private func buttons(_ bug: LoomBug) -> some View {
        Flow {
            Button("Report on GitHub") { answer("report") }
                .buttonStyle(CardButtonStyle(primary: true))
            if editing {
                Button("Done") { answer("keep") }
                    .buttonStyle(CardButtonStyle())
            } else {
                Button("Edit") {
                    titleText = bug.title
                    bodyText = bug.body
                    editing = true
                }
                .buttonStyle(CardButtonStyle())
            }
            Button("Not now") { answer("not_now") }
                .buttonStyle(CardButtonStyle())
            Button("Don't ask again") { answer("never") }
                .font(Fonts.caption)
                .foregroundStyle(P.ink3)
                .frame(minHeight: Tokens.Control.button)
                .buttonStyle(.plain)
        }
        .disabled(card.sending)
        .padding(.top, Tokens.Space.xs)
    }

    /// Sends the person's answer: Done and Report on GitHub with the title and the body
    /// while it's edited. Done, Report on GitHub and Add to it instead leave Edit.
    private func answer(_ what: String) {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let edited = editing && (what == "keep" || what == "report")
        session.send(session.model.answerBug(message: card.message, card: card.id, answer: what,
                                             title: edited ? titleText : nil, body: edited ? bodyText : nil))
        if what == "keep" || what == "report" || what == "similar" { editing = false }
    }
}
