import SwiftUI
import UIKit

/// Markdown as the chat draws it: paragraphs, headings, lists with their task boxes,
/// quotes, rules, code blocks and tables, with Foundation's inline Markdown (bold,
/// italics, strikethrough, code, links) inside each, and footnotes as the desktop shows
/// them. Lines of pipes that aren't a table show as they were written, in mono.
struct MarkdownView: View {
    var text: String
    /// What a person typed keeps its line breaks.
    var keepBreaks = false
    var font: Font = Fonts.reply
    /// The colour of its words: quieter for what a reply said on its way.
    var ink: Color = P.ink
    /// Still being written, so it grows at the end.
    var live = false
    /// What its links and mentions show: the small pictures before links, and the agents
    /// it mentions.
    var links = Inline()
    /// How big an emoji among its words is drawn, in points.
    var emojiSide = Emoji.side(Tokens.PhoneSize.reply)
    /// Its bold words in the chat's ink over quieter words, as What's new draws each
    /// item's headline.
    var strongInk = false
    /// The colour of a list's items inside an item, each after a hollow dot, when they're
    /// quieter than the rest, as in What's new.
    var quiet: Color?
    /// Whether it takes the column's whole width, or only as much as its words need, as
    /// a bubble does, which hugs them.
    var fill = true

    var body: some View {
        // A message of only one to three emoji shows them big (docs/chat.md, "Emoji").
        if !live, Emoji.jumbo(text) {
            MarkdownView.text(text.trimmingCharacters(in: .whitespacesAndNewlines), links: links, side: Emoji.jumboSide)
                .font(font)
                .foregroundStyle(ink)
                .fixedSize()
        } else {
            blocks
        }
    }

    private var blocks: some View {
        let parts = live && !keepBreaks ? MarkdownView.growing(text) : MarkdownView.parse(text, keepBreaks: keepBreaks)
        let lastIndex = parts.count - 1
        return VStack(alignment: .leading, spacing: 10) {
            // Each part is its own view, compared before it's drawn again: as a reply is
            // written, only its last part changes.
            ForEach(parts.indices, id: \.self) { i in
                PartView(part: parts[i], font: font, ink: ink, links: links, side: emojiSide, strongInk: strongInk, quiet: quiet, cache: !live || i < lastIndex).equatable()
            }
        }
        // Wide words take the column, a bubble's too (docs/chat.md, "Long messages and tables").
        .frame(maxWidth: fill || parts.contains(where: \.wide) ? .infinity : nil, alignment: .leading)
    }

    enum Part: Equatable {
        case paragraph(String)
        case heading(Int, String)
        case item(indent: Int, mark: String, text: String)
        case quote(String)
        case code(language: String, text: String)
        case table(MarkdownTable)
        case raw(String)
        case rule

        /// A table or a code block, which takes the column rather than hugging the words.
        var wide: Bool {
            switch self {
            case .code, .table, .raw: true
            default: false
            }
        }
    }

    /// A task list item's marks (`- [ ]`, `- [x]`), drawn as boxes.
    static let taskOpen = "[ ]"
    static let taskDone = "[x]"

    /// The parts of a reply that may be growing as it's written. What's before its last
    /// blank line outside a code block is parsed once and kept, and only what follows
    /// it is parsed again: a blank line there ends every part, so the parts come out
    /// the same as parsing the whole.
    static func growing(_ text: String) -> [Part] {
        let bytes = text.utf8
        // A carriage return would put a line's end inside a character.
        if bytes.contains(13) { return parse(text) }
        var parts: [Part] = []
        var from = bytes.startIndex
        if let idx = grown.firstIndex(where: { bytes.count >= $0.bytes && text.hasPrefix($0.text) }) {
            let g = grown[idx]
            parts = g.parts
            from = bytes.index(bytes.startIndex, offsetBy: g.bytes)
            if idx != 0 {
                grown.remove(at: idx)
                grown.insert(g, at: 0)
            }
        }
        // The last place in what's left that follows a blank line outside a fence.
        var split: String.Index?
        var fence: Substring?
        var lineStart = from
        var blank = true
        var i = from
        while i < bytes.endIndex {
            if bytes[i] == 10 {
                let line = text[lineStart..<i].trimmingCharacters(in: .whitespaces)
                if let f = fence {
                    if line.hasPrefix(f) { fence = nil }
                } else if line.hasPrefix("```") || line.hasPrefix("~~~") {
                    fence = Substring(line.prefix(3))
                } else if line.isEmpty && !blank {
                    split = bytes.index(after: i)
                }
                blank = line.isEmpty
                lineStart = bytes.index(after: i)
            }
            i = bytes.index(after: i)
        }
        guard let split else {
            return parts + parse(String(text[from...]))
        }
        parts += parse(String(text[from..<split]))
        let entry = Grown(text: String(text[..<split]), bytes: bytes.distance(from: bytes.startIndex, to: split), parts: parts)
        if let idx = grown.firstIndex(where: { entry.text.hasPrefix($0.text) }) {
            grown[idx] = entry
        } else {
            grown.insert(entry, at: 0)
            if grown.count > 4 { grown.removeLast() }
        }
        return parts + parse(String(text[split...]))
    }

    private struct Grown {
        var text: String
        var bytes: Int
        var parts: [Part]
    }

    /// The replies last parsed by `growing`, up to each one's last blank line.
    nonisolated(unsafe) private static var grown: [Grown] = []

    /// Inline Markdown as the chat draws it. Kept per string, so a part that's drawn
    /// again, or a row that scrolls back, isn't parsed again. Streaming prefixes pass
    /// `cache: false` so throwaway partial paragraphs don't evict completed ones.
    static func inline(_ s: String, strongInk: Bool = false, cache: Bool = true) -> AttributedString {
        let key: NSString? = cache ? ((strongInk ? "\u{1}" + s : s) as NSString) : nil
        if let key, let kept = inlineKept.object(forKey: key) { return kept.value }
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace, failurePolicy: .returnPartiallyParsedIfPossible)
        let feet = footnotes(s)
        let marked = smalls(feet)
        var out = (try? AttributedString(markdown: marked, options: options)) ?? AttributedString(marked)
        if feet != s { italicFootnotes(&out) }
        for run in out.runs {
            if let intent = run.inlinePresentationIntent, intent.contains(.code) {
                out[run.range].font = Fonts.code
                out[run.range].backgroundColor = P.raised2
            }
            if let intent = run.inlinePresentationIntent, intent.contains(.strikethrough) {
                out[run.range].strikethroughStyle = .single
            }
            if strongInk, let intent = run.inlinePresentationIntent, intent.contains(.stronglyEmphasized) {
                out[run.range].foregroundColor = P.ink
            }
            if run.link != nil {
                out[run.range].foregroundColor = P.ink
                out[run.range].underlineStyle = .single
            }
        }
        if marked != feet { quietSmalls(&out) }
        if let key { inlineKept.setObject(Kept(out), forKey: key, cost: s.utf8.count) }
        return out
    }

    nonisolated(unsafe) private static let footnoteRegex = try! NSRegularExpression(pattern: #"\[\^([^\]\s]+)\]"#)
    private static let footnoteTemplate = "\(footOpen)$1\(footClose)"

    /// A footnote's mark, `[^1]`, between two characters of the private use area, which
    /// `inline` makes `[1]` in italics, as the desktop shows it: Markdown's own `*` can't
    /// make it italic straight after a word. Code is left as it is.
    static func footnotes(_ s: String) -> String {
        guard s.contains("[^") else { return s }
        // Outside code: the even pieces between backticks.
        return s.components(separatedBy: "`").enumerated().map { i, piece in
            if i % 2 == 1 || !piece.contains("[^") { return piece }
            let range = NSRange(piece.startIndex..<piece.endIndex, in: piece)
            return footnoteRegex.stringByReplacingMatches(in: piece, range: range, withTemplate: footnoteTemplate)
        }.joined(separator: "`")
    }

    static let footOpen: Character = "\u{E000}"
    static let footClose: Character = "\u{E001}"

    /// Each footnote's mark that `footnotes` made, as `[1]` in italics.
    private static func italicFootnotes(_ out: inout AttributedString) {
        while let open = out.characters.firstIndex(of: footOpen),
              let close = out.characters[open...].firstIndex(of: footClose) {
            let inner = AttributedString(out[out.characters.index(after: open)..<close])
            var mark = AttributedString("[") + inner + AttributedString("]")
            mark.inlinePresentationIntent = (out[open..<close].inlinePresentationIntent ?? []).union(.emphasized)
            out.replaceSubrange(open...close, with: mark)
        }
    }

    /// `<small>` and `</small>`, as release notes' credits use them (release-notes/README.md,
    /// "Credits"), as two characters of the private use area, which `inline` draws smaller
    /// and quieter, as the desktop does. Code is left as it is.
    static func smalls(_ s: String) -> String {
        guard s.contains("<small>") else { return s }
        return s.components(separatedBy: "`").enumerated().map { i, piece in
            i % 2 == 1 ? piece : piece.replacingOccurrences(of: "<small>", with: String(smallOpen)).replacingOccurrences(of: "</small>", with: String(smallClose))
        }.joined(separator: "`")
    }

    static let smallOpen: Character = "\u{E002}"
    static let smallClose: Character = "\u{E003}"

    /// What `smalls` marked, small and in the quietest ink, its links too, up to its end or
    /// the end of the words.
    private static func quietSmalls(_ out: inout AttributedString) {
        while let open = out.characters.firstIndex(of: smallOpen) {
            let close = out.characters[open...].firstIndex(of: smallClose)
            var words = AttributedString(out[out.characters.index(after: open)..<(close ?? out.endIndex)])
            words.font = Fonts.small
            words.foregroundColor = P.ink3
            if let close {
                out.replaceSubrange(open...close, with: words)
            } else {
                out.replaceSubrange(open..<out.endIndex, with: words)
            }
        }
        // A close without its open.
        while let stray = out.characters.firstIndex(of: smallClose) {
            out.removeSubrange(stray...stray)
        }
    }

    /// Inline Markdown with its links and mentions as the chat shows them (docs/chat.md,
    /// "Links and sources" and "Mentions"), as desktop/src/model.rs's `with_link_icons`:
    /// - a link with its site's icon before it, where `links` has one;
    /// - an agent it mentions as its thread and its name in its colour, a little
    ///   weathered, with no @, or `@Name` for one that's gone;
    /// - a file it mentions, or one sent with it, with its icon before its name, or a
    ///   tiny copy of a picture sent with it or a reply names once it's fetched;
    /// - each emoji outside code drawn with Twemoji, `side` points square, and the
    ///   person's own as their pictures once fetched (docs/chat.md, "Emoji").
    static func text(_ s: String, links: Inline, side: CGFloat = Emoji.side(Tokens.PhoneSize.reply), strongInk: Bool = false, cache: Bool = true) -> Text {
        let emoji = Emoji.mayHave(s)
        let s = emoji ? Emoji.linkTokens(s) : s
        let a = inline(s, strongInk: strongInk, cache: cache)
        guard emoji || !links.icons.isEmpty || s.contains("](loom") else { return Text(a) }
        var out = Text("")
        var last: URL?
        for run in a.runs {
            let piece = AttributedString(a[run.range])
            let code = run.inlinePresentationIntent?.contains(.code) == true
            guard let url = run.link else {
                last = nil
                out = Text("\(out)\(emoji && !code ? Emoji.text(piece, side: side) : Text(piece))")
                continue
            }
            // A link's words can be more than one run, as when part of them is bold: what
            // goes before it goes before its first.
            let first = url != last
            last = url
            let address = url.absoluteString
            // An Acta card the message names: its pill (docs/chat.md, "Cards in messages").
            if address.hasPrefix(cardLink) {
                guard first else { continue }
                let id = String(address.dropFirst(cardLink.count))
                out = Text("\(out)\(Pill.text(links.cards[id], id: id, url: url))")
                continue
            }
            // One of the person's own: its picture, or its name until that's here.
            if address.hasPrefix(Emoji.link) {
                guard first else { continue }
                let name = String(piece.characters)
                if let path = links.emoji[String(address.dropFirst(Emoji.link.count))], let image = Emoji.picture(path: path, side: side) {
                    out = Text("\(out)\(Emoji.inline(image, side: side, label: name))")
                } else {
                    out = Text("\(out)\(Text(verbatim: name))")
                }
                continue
            }
            // An icon and its name are joined by a no-break space, so a line never ends
            // between them.
            switch LinkTo(address) {
            case .agent(let id):
                var name = String(piece.characters)
                if first { name = String(name.drop { $0 == "@" || $0.isWhitespace }) }
                guard let agent = links.agents[id] else {
                    out = Text("\(out)\(Text(verbatim: first ? "@\(name)" : name))")
                    continue
                }
                let ink = P.mention(agent.color)
                if first {
                    out = Text("\(out)\(Text(Image(uiImage: MentionGlyph.agent(agent)).renderingMode(.template)).foregroundStyle(ink).baselineOffset(-1))\u{00A0}")
                }
                // A link to its chat (LOO-301), in its colour with nothing under it.
                var linked = AttributedString(name)
                linked.link = url
                linked.foregroundColor = ink
                out = Text("\(out)\(Text(linked).fontWeight(.medium))")
                continue
            case .skill:
                // A skill from the + menu: its name, a little weathered, not a link.
                out = Text("\(out)\(Text(verbatim: String(piece.characters)).fontWeight(.medium))")
                continue
            case .file(_, let path) where first:
                // A picture a reply names shows a tiny copy of itself once it's fetched.
                if let thumb = links.icons[address], let icon = siteIcon(thumb) {
                    out = Text("\(out)\(Text(Image(uiImage: icon)).baselineOffset(-2))\u{00A0}")
                } else {
                    out = Text("\(out)\(fileIcon(path))\u{00A0}")
                }
            case .attached where first:
                if let path = links.icons[address], let icon = siteIcon(path) {
                    out = Text("\(out)\(Text(Image(uiImage: icon)).baselineOffset(-2))\u{00A0}")
                } else {
                    out = Text("\(out)\(fileIcon(String(piece.characters)))\u{00A0}")
                }
            case .page where first:
                if let path = links.icons[address], let icon = siteIcon(path) {
                    out = Text("\(out)\(Text(Image(uiImage: icon)).baselineOffset(-2))\u{00A0}")
                }
            default:
                break
            }
            out = Text("\(out)\(emoji && !code ? Emoji.text(piece, side: side) : Text(piece))")
        }
        return out
    }

    /// The icon before a file's name in a message: a picture's, or a page's, in the
    /// quiet ink.
    private static func fileIcon(_ name: String) -> Text {
        Text(Image(systemName: isPicture(name) ? "photo" : "doc"))
            .font(.system(size: 12))
            .foregroundStyle(P.ink3)
    }

    /// A site's icon, or a picture's tiny copy, at 14 points with loom's small radius,
    /// kept once it's made. It fills its square, its middle kept, so a tall or a wide
    /// picture never reaches past its line (LOO-585).
    static func siteIcon(_ path: String) -> UIImage? {
        let key = path as NSString
        if let kept = siteIcons.object(forKey: key) { return kept }
        guard let image = UIImage(contentsOfFile: path) else { return nil }
        let side: CGFloat = 14
        let made = UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { _ in
            Pictures.drawFilling(image, in: CGRect(x: 0, y: 0, width: side, height: side))
        }
        siteIcons.setObject(made, forKey: key)
        return made
    }

    nonisolated(unsafe) private static let siteIcons = NSCache<NSString, UIImage>()

    private final class Kept {
        let value: AttributedString
        init(_ value: AttributedString) { self.value = value }
    }

    nonisolated(unsafe) private static let inlineKept: NSCache<NSString, Kept> = {
        let c = NSCache<NSString, Kept>()
        c.totalCostLimit = 4 << 20
        return c
    }()
}

/// One part of a Markdown text.
private struct PartView: View, Equatable {
    var part: MarkdownView.Part
    var font: Font
    var ink: Color
    var links: Inline
    var side: CGFloat
    var strongInk = false
    var quiet: Color?
    var cache = true

    var body: some View {
        switch part {
        case .paragraph(let s):
            MarkdownView.text(s, links: links, side: side, strongInk: strongInk, cache: cache).font(font).foregroundStyle(ink).lineSpacing(4)
                .pillFrames(s.contains(cardLink))
        case .heading(let level, let s):
            MarkdownView.text(s, links: links, side: side, cache: cache)
                .font(Fonts.ui(level == 1 ? 21 : level == 2 ? 19 : 17, .semibold, relativeTo: .headline))
                .foregroundStyle(P.ink)
                .padding(.top, 4)
                .pillFrames(s.contains(cardLink))
        case .item(let indent, let mark, let s):
            // An item inside an item, quieter where the text asks for it.
            let inner = indent > 0 ? quiet : nil
            let task = mark == MarkdownView.taskOpen || mark == MarkdownView.taskDone
            let done = mark == MarkdownView.taskDone
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                if task {
                    // A task's box, as the desktop draws it: filled with a tick once it's
                    // done, and its words a step back.
                    Image(systemName: done ? "checkmark.square.fill" : "square")
                        .font(.system(size: 15, weight: .regular))
                        .foregroundStyle(done ? P.ink : P.ink3)
                        .frame(minWidth: 14, alignment: .trailing)
                        .accessibilityLabel(done ? "Done" : "Not done")
                } else {
                    Text(inner != nil && mark == "•" ? "◦" : mark).font(font).foregroundStyle(P.ink3).frame(minWidth: 14, alignment: .trailing)
                }
                MarkdownView.text(s, links: links, side: side, strongInk: strongInk, cache: cache).font(font).foregroundStyle(done ? P.ink3 : inner ?? ink).lineSpacing(4)
                    .pillFrames(s.contains(cardLink))
            }
            .padding(.leading, CGFloat(indent) * 16)
        case .quote(let s):
            MarkdownView.text(s, links: links, side: side, cache: cache)
                .font(font).foregroundStyle(P.ink2).lineSpacing(4)
                .pillFrames(s.contains(cardLink))
                .padding(.leading, 12)
                .overlay(alignment: .leading) { Rectangle().fill(P.lineStrong).frame(width: 2) }
        case .code(let language, let s):
            CodeBlock(language: language, text: s)
        case .table(let t):
            TableView(table: t, links: links, side: side)
        case .raw(let s):
            Sideways {
                Text(s).font(Fonts.code).foregroundStyle(P.ink2).fixedSize()
            }
        case .rule:
            Rectangle().fill(P.line).frame(height: 1).padding(.vertical, 4)
        }
    }
}

/// Its content as it is when it fits across, and in a sideways scroll only when it's
/// wider: most code blocks and tables need no scroll view of their own.
struct Sideways<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        ViewThatFits(in: .horizontal) {
            content
            ScrollView(.horizontal, showsIndicators: false) { content }
        }
    }
}

extension MarkdownView {

    /// The text's blocks, in order.
    static func parse(_ text: String, keepBreaks: Bool = false) -> [Part] {
        var parts: [Part] = []
        var para: [String] = []
        let lines = text.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")
        var i = 0

        func flush() {
            if !para.isEmpty {
                parts.append(.paragraph(para.joined(separator: keepBreaks ? "\n" : " ")))
                para = []
            }
        }

        while i < lines.count {
            let line = lines[i]
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            let indent = line.prefix { $0 == " " }.count / 2

            if trimmed.hasPrefix("```") || trimmed.hasPrefix("~~~") {
                flush()
                let fence = String(trimmed.prefix(3))
                let language = trimmed.dropFirst(3).trimmingCharacters(in: .whitespaces)
                var body: [String] = []
                i += 1
                while i < lines.count, !lines[i].trimmingCharacters(in: .whitespaces).hasPrefix(fence) {
                    body.append(lines[i])
                    i += 1
                }
                parts.append(.code(language: language, text: body.joined(separator: "\n")))
                i += 1
                continue
            }
            // A table: a header, then its divider (docs/chat.md, "Long messages and tables").
            if trimmed.contains("|"), let (table, end) = MarkdownTable.at(lines, i) {
                flush()
                parts.append(.table(table))
                i = end
                continue
            }
            if trimmed.isEmpty {
                flush()
            } else if let (id, rest) = footnote(trimmed) {
                // A footnote, as the desktop shows it: its own line, `[1]` in italics,
                // then its words.
                flush()
                parts.append(.paragraph("[^\(id)]: \(rest)"))
            } else if let level = heading(trimmed) {
                flush()
                parts.append(.heading(level, String(trimmed.dropFirst(level + 1))))
            } else if trimmed == "---" || trimmed == "***" || trimmed == "___" {
                flush()
                parts.append(.rule)
            } else if let (mark, rest) = item(trimmed) {
                flush()
                parts.append(.item(indent: indent, mark: mark, text: rest))
            } else if trimmed.hasPrefix(">") {
                flush()
                parts.append(.quote(String(trimmed.dropFirst()).trimmingCharacters(in: .whitespaces)))
            } else if trimmed.hasPrefix("|") {
                flush()
                var table: [String] = []
                while i < lines.count, lines[i].trimmingCharacters(in: .whitespaces).hasPrefix("|") {
                    table.append(lines[i].trimmingCharacters(in: .whitespaces))
                    i += 1
                }
                parts.append(.raw(table.joined(separator: "\n")))
                continue
            } else {
                para.append(trimmed)
            }
            i += 1
        }
        flush()
        return parts
    }

    private static func heading(_ s: String) -> Int? {
        let hashes = s.prefix { $0 == "#" }.count
        guard (1...6).contains(hashes), s.dropFirst(hashes).first == " " else { return nil }
        return hashes
    }

    /// A footnote's line, `[^1]: Its words`: its id and its words.
    private static func footnote(_ s: String) -> (String, String)? {
        guard s.hasPrefix("[^"), let close = s.firstIndex(of: "]") else { return nil }
        let id = s[s.index(s.startIndex, offsetBy: 2)..<close]
        let after = s[s.index(after: close)...]
        guard !id.isEmpty, !id.contains(where: \.isWhitespace), after.hasPrefix(":") else { return nil }
        return (String(id), after.dropFirst().trimmingCharacters(in: .whitespaces))
    }

    static func item(_ s: String) -> (String, String)? {
        var found: (String, String)?
        for bullet in ["- ", "* ", "+ "] where s.hasPrefix(bullet) {
            found = ("•", String(s.dropFirst(2)))
            break
        }
        if found == nil {
            let digits = s.prefix { $0.isNumber }
            let after = s.dropFirst(digits.count)
            if !digits.isEmpty, digits.count < 4, after.hasPrefix(". ") || after.hasPrefix(") ") {
                found = ("\(digits).", String(after.dropFirst(2)))
            }
        }
        // A task list's item, its box in place of its mark.
        guard let (mark, rest) = found else { return nil }
        if rest.hasPrefix("[ ] ") { return (taskOpen, String(rest.dropFirst(4))) }
        if rest.hasPrefix("[x] ") || rest.hasPrefix("[X] ") { return (taskDone, String(rest.dropFirst(4))) }
        return (mark, rest)
    }
}

extension MarkdownView {
    init(_ text: String, keepBreaks: Bool = false, font: Font = Fonts.reply, ink: Color = P.ink, live: Bool = false, links: Inline = Inline(), emojiSide: CGFloat = Emoji.side(Tokens.PhoneSize.reply), strongInk: Bool = false, quiet: Color? = nil, fill: Bool = true) {
        self.fill = fill
        self.emojiSide = emojiSide
        self.strongInk = strongInk
        self.quiet = quiet
        self.text = text
        self.keepBreaks = keepBreaks
        self.font = font
        self.ink = ink
        self.live = live
        self.links = links
    }
}

/// A code block: mono, scrolling sideways, with its language and a copy button.
struct CodeBlock: View {
    var language: String
    var text: String
    @State private var copied = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(language.isEmpty ? "code" : language)
                    .font(Fonts.caption)
                    .foregroundStyle(P.ink3)
                Spacer()
                Button {
                    UIPasteboard.general.string = text
                    copied = true
                    Task {
                        try? await Task.sleep(for: .seconds(1.5))
                        copied = false
                    }
                } label: {
                    Label(copied ? "Copied" : "Copy", systemImage: copied ? "checkmark" : "doc.on.doc")
                        .labelStyle(.iconOnly)
                        .font(.system(size: 12))
                        .foregroundStyle(P.ink3)
                        .frame(width: 28, height: 24)
                }
                .accessibilityLabel(copied ? "Copied" : "Copy code")
            }
            .padding(.leading, 12)
            .padding(.trailing, 4)
            .padding(.top, 4)
            Sideways {
                Text(text)
                    .font(Fonts.code)
                    .foregroundStyle(P.ink)
                    .lineSpacing(3)
                    .fixedSize()
                    .padding(.horizontal, 12)
                    .padding(.bottom, 12)
                    .padding(.top, 2)
            }
        }
        .background(P.raised, in: RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: Tokens.Radius.input, style: .continuous).strokeBorder(P.line, lineWidth: 1))
    }
}

#Preview {
    ScrollView {
        MarkdownView(Sample.finished + "\n\n## A list\n\n- one `code`\n- two\n  - nested\n1. first\n2. second\n\n> A quote.\n\n| a | b |\n|---|---|\n| 1 | 2 |")
            .padding()
    }
}

/// The small pictures of mentions (docs/chat.md, "Mentions").
enum MentionGlyph {
    static func agent(_ agent: Agent) -> UIImage {
        if let outline = agent.outline { return thread(outline) }
        let name = LoopFace.character(agent.face)
        let key = name as NSString
        if let image = kept.object(forKey: key) { return image }
        let image = UIGraphicsImageRenderer(size: CGSize(width: 16, height: 16)).image { _ in
            let path = UIBezierPath(cgPath: LoopFace.path(name, side: 16).cgPath)
            path.lineWidth = 1.4
            path.lineCapStyle = .round
            path.lineJoinStyle = .round
            path.stroke()
        }.withRenderingMode(.alwaysTemplate)
        kept.setObject(image, forKey: key)
        return image
    }

    /// An agent's thread in its shape, 14 by 14 points, still, as a template image to be
    /// drawn in the agent's colour, as the desktop's `mention_thread`: fitted into the box
    /// by its widest side, so a round shape stands a little taller than the capitals, or
    /// for the plain thread a small wave. Kept per shape.
    static func thread(_ outline: [CGPoint]?) -> UIImage {
        let key = (outline.map { $0.map { "\($0.x),\($0.y)" }.joined(separator: " ") } ?? "") as NSString
        if let kept = kept.object(forKey: key) { return kept }
        let made = UIGraphicsImageRenderer(size: CGSize(width: 14, height: 14)).image { _ in
            let path = UIBezierPath()
            if let pts = outline, pts.count > 1 {
                let sx = pts.map { abs($0.x) }.max() ?? 0
                let sy = pts.map { abs($0.y) }.max() ?? 0
                let scale = min(6 / max(sx, 0.1), 6 / max(sy, 0.1))
                for (i, p) in pts.enumerated() {
                    let q = CGPoint(x: 7 + p.x * scale, y: 7 + p.y * scale)
                    if i == 0 { path.move(to: q) } else { path.addLine(to: q) }
                }
            } else {
                path.move(to: CGPoint(x: 1, y: 8))
                path.addCurve(to: CGPoint(x: 7, y: 7), controlPoint1: CGPoint(x: 3.5, y: 4), controlPoint2: CGPoint(x: 5.5, y: 4))
                path.addCurve(to: CGPoint(x: 13, y: 6), controlPoint1: CGPoint(x: 8.5, y: 10), controlPoint2: CGPoint(x: 10.5, y: 10.5))
            }
            path.lineWidth = 1.6
            path.lineCapStyle = .round
            path.lineJoinStyle = .round
            UIColor.black.setStroke()
            path.stroke()
        }.withRenderingMode(.alwaysTemplate)
        kept.setObject(made, forKey: key)
        return made
    }

    nonisolated(unsafe) private static let kept = NSCache<NSString, UIImage>()
}
