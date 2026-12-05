import SwiftUI

// A view's fields beyond words (docs/weft-spec.md, "Controls", "Forms" and "Tables the
// person changes"): dates in the person's words with the system's calendar under them,
// radio and check lists, a form's words for a field that isn't right, and a table's cells
// that change. As desktop/src/weft/dates.rs and draw.rs have them; the instance checks
// and writes, and these only draw and send.

enum WeftDates {
    /// The kinds whose value is a date or a time, ISO's whatever an app shows.
    static let kinds: Set<String> = ["date", "time", "datetime", "month"]

    /// `iso`, a `kind`'s value (`2026-12-19`, `14:30`, `2026-12-19T14:30`, `2026-12`), as a
    /// moment on the person's calendar, or nil when it isn't one.
    static func date(_ kind: String, _ iso: String) -> Date? {
        let parts = iso.split(separator: "T", maxSplits: 1).map(String.init)
        let day = kind == "time" ? "2000-01-01" : kind == "month" ? (parts.first ?? "") + "-01" : parts.first ?? ""
        let time = kind == "time" ? iso : parts.count > 1 ? parts[1] : ""
        let d = day.split(separator: "-").map { Int($0) }
        guard d.count == 3, let y = d[0], let m = d[1], let dd = d[2] else { return nil }
        var c = DateComponents(year: y, month: m, day: dd)
        if kind == "time" || kind == "datetime" {
            let t = time.split(separator: ":").map { Int($0) }
            guard t.count >= 2, let h = t[0], let mm = t[1], h < 24, mm < 60 else { return nil }
            c.hour = h
            c.minute = mm
            c.second = t.count > 2 ? t[2] ?? 0 : 0
        }
        let cal = Calendar.current
        guard let at = cal.date(from: c) else { return nil }
        // An impossible day, 30 February, isn't one.
        let back = cal.dateComponents([.month, .day], from: at)
        return back.month == m && back.day == dd ? at : nil
    }

    /// A moment as `kind`'s ISO words.
    static func iso(_ kind: String, _ at: Date) -> String {
        let c = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute], from: at)
        let month = String(format: "%04d-%02d", c.year ?? 0, c.month ?? 0)
        let day = month + String(format: "-%02d", c.day ?? 0)
        let time = String(format: "%02d:%02d", c.hour ?? 0, c.minute ?? 0)
        switch kind {
        case "month": return month
        case "time": return time
        case "datetime": return "\(day)T\(time)"
        default: return day
        }
    }

    /// `iso` as the person reads it: "Sat 19 Dec", "15:30", "Sat 19 Dec, 15:00",
    /// "December 2026". Words that aren't a date stay as they are.
    static func words(_ kind: String, _ iso: String) -> String {
        guard let at = date(kind, iso) else { return iso }
        switch kind {
        case "month": return at.formatted(.dateTime.month(.wide).year())
        case "time": return at.formatted(date: .omitted, time: .shortened)
        case "datetime": return at.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated).hour().minute())
        default: return at.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))
        }
    }

    /// A date range's two days in words, "Sat 19 Dec – Tue 22 Dec".
    static func spanWords(_ from: String, _ to: String) -> String {
        if from.isEmpty && to.isEmpty { return "" }
        return "\(words("date", from)) – \(to.isEmpty ? "…" : words("date", to))"
    }

    /// What a picker may pick, from the field's ISO `min` and `max`: a month's `max` is
    /// its last day.
    static func bounds(_ kind: String, _ least: String, _ most: String) -> ClosedRange<Date> {
        let lo = date(kind, least) ?? .distantPast
        var hi = date(kind, most) ?? .distantFuture
        if kind == "month", hi != .distantFuture {
            hi = Calendar.current.date(byAdding: DateComponents(month: 1, day: -1), to: hi) ?? hi
        }
        return lo...max(lo, hi)
    }

    /// `at` moved to the nearest moment `step` allows: seconds for a time, days for a
    /// date, counted from `least` (or 1 January 1970), as the instance checks it.
    static func snapped(_ kind: String, _ at: Date, step: Double?, least: String) -> Date {
        guard let step, step > 0 else { return at }
        let cal = Calendar.current
        switch kind {
        case "time", "datetime":
            guard step > 60 else { return at }
            let midnight = cal.startOfDay(for: at)
            let near = (at.timeIntervalSince(midnight) / step).rounded() * step
            return midnight.addingTimeInterval(near)
        case "date":
            guard step > 1 else { return at }
            let base = cal.startOfDay(for: date("date", least) ?? date("date", "1970-01-01") ?? at)
            let days = Double(cal.dateComponents([.day], from: base, to: cal.startOfDay(for: at)).day ?? 0)
            return cal.date(byAdding: .day, value: Int((days / step).rounded() * step), to: base) ?? at
        default:
            return at
        }
    }
}

/// A date, a time, a date and time, a month or two days: the field's box with its value
/// in the person's words, and the system's calendar in a popover under it, which a press
/// opens. A day or a month goes once it's picked; a time once the popover closes.
struct WDateView: View {
    let node: WNode
    let input: WInput
    let ctx: WCtx
    @State private var open = false
    @State private var draft = Date.now
    /// The first day of a range picked, while the last is still to pick.
    @State private var first: String?

    var body: some View {
        let t = ctx.text
        let shown = words
        WeftLeafLayout(least: 0, flexible: true) {
            Button {
                draft = WeftDates.date(input.kind, single) ?? WeftDates.snapped(input.kind, .now, step: input.step, least: input.least)
                first = nil
                open = true
            } label: {
                HStack(spacing: 6) {
                    Text(shown.isEmpty ? input.placeholder : shown)
                        .font(weftFont(t.size, t.weight, mono: t.mono))
                        .foregroundStyle(shown.isEmpty ? P.ink3 : t.fg)
                        .lineLimit(1)
                    Spacer(minLength: 4)
                    Image(systemName: input.kind == "time" ? "clock" : "calendar")
                        .font(.system(size: 12))
                        .foregroundStyle(P.ink3)
                }
                .frame(maxHeight: .infinity)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .popover(isPresented: $open) {
                picker
                    .padding(12)
                    .presentationCompactAdaptation(.popover)
                    .onDisappear { closed() }
            }
        }
        .allowsHitTesting(!node.disabled)
        .accessibilityValue(shown)
        .task {
            // With no one to tap, `-weftPick` opens a range's calendar, for its pictures.
            guard input.span, ProcessInfo.processInfo.arguments.contains("-weftPick") else { return }
            try? await Task.sleep(for: .seconds(1))
            draft = WeftDates.date("date", single) ?? .now
            open = true
        }
        .onAppear { _ = ctx.ui.follow(node.id, treeWords, focused: false) }
        .onChange(of: treeWords) { _, v in _ = ctx.ui.follow(node.id, v, focused: open) }
    }

    /// The value now: what the person picked here, or the tree's.
    private var now: JSON {
        if node.disabled { return tree }
        return ctx.ui.values[node.id] ?? tree
    }

    private var tree: JSON {
        input.span ? (input.from.isEmpty && input.to.isEmpty ? .null : ["from": JSON(input.from), "to": JSON(input.to)]) : .string(input.value)
    }

    private var treeWords: String { input.span ? "\(input.from)/\(input.to)" : input.value }

    private var single: String { input.span ? now["from"].text : plain(now) }

    private var words: String {
        if input.span { return WeftDates.spanWords(now["from"].text, now["to"].text) }
        return single.isEmpty ? "" : WeftDates.words(input.kind, single)
    }

    @ViewBuilder
    private var picker: some View {
        let bounds = WeftDates.bounds(input.span ? "date" : input.kind, input.least, input.most)
        if input.span {
            VStack(alignment: .leading, spacing: 8) {
                Text(first.map { WeftDates.spanWords($0, "") } ?? (words.isEmpty ? "–" : words))
                    .font(Fonts.small.weight(.medium))
                    .foregroundStyle(P.ink)
                DatePicker("", selection: Binding(get: { draft }, set: { d in day(d) }), in: bounds, displayedComponents: .date)
                    .datePickerStyle(.graphical)
                    .labelsHidden()
                    .tint(ctx.theme.tint)
            }
            .frame(width: 320)
        } else if input.kind == "time" {
            DatePicker("", selection: $draft, in: bounds, displayedComponents: .hourAndMinute)
                .datePickerStyle(.wheel)
                .labelsHidden()
                .frame(width: 260)
        } else {
            DatePicker("", selection: Binding(get: { draft }, set: { d in
                draft = d
                if input.kind != "datetime" {
                    pick(.string(WeftDates.iso(input.kind, d)))
                    open = false
                }
            }), in: bounds, displayedComponents: input.kind == "datetime" ? [.date, .hourAndMinute] : .date)
                .datePickerStyle(.graphical)
                .labelsHidden()
                .tint(ctx.theme.tint)
                .frame(width: 320)
        }
    }

    /// A day pressed in a range's calendar: its first, then its last, which sends both.
    private func day(_ d: Date) {
        draft = d
        let iso = WeftDates.iso("date", d)
        guard let start = first else {
            first = iso
            return
        }
        let (from, to) = iso < start ? (iso, start) : (start, iso)
        first = nil
        pick(["from": JSON(from), "to": JSON(to)])
        open = false
    }

    /// The popover closed: a time, or a date and time, goes as it's set, on its step.
    private func closed() {
        guard !input.span, input.kind == "time" || input.kind == "datetime" else { return }
        let iso = WeftDates.iso(input.kind, WeftDates.snapped(input.kind, draft, step: input.step, least: input.least))
        if iso != single { pick(.string(iso)) }
    }

    private func pick(_ v: JSON) {
        ctx.ui.picked(node.id, value: v, raw: v, handler: node.on, filter: nil, keep: node.keep)
    }
}

/// A choice of one as round marks, or of several as check boxes, one under the other.
struct WChoicesView: View {
    let node: WNode
    let sel: WSelect
    let ctx: WCtx

    var body: some View {
        let t = ctx.text
        let picked = now
        WeftLeafLayout(least: 0) {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(Array(sel.options.enumerated()), id: \.offset) { _, o in
                    let on = picked.contains(o.value)
                    Button { press(o, on) } label: {
                        // Its mark in the middle of the first line of its words, which wrap
                        // under themselves.
                        HStack(alignment: .top, spacing: 8) {
                            mark(on)
                                .frame(height: max(Double(weftUIFont(t.size, t.weight).lineHeight), 16))
                            Text(o.label)
                                .font(weftFont(t.size, t.weight))
                                .foregroundStyle(t.fg)
                                .multilineTextAlignment(.leading)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
        .allowsHitTesting(!node.disabled)
        .onAppear { _ = ctx.ui.follow(node.id, treeWords, focused: false) }
        .onChange(of: treeWords) { _, v in _ = ctx.ui.follow(node.id, v, focused: false) }
    }

    private var treeWords: String { sel.checks ? sel.many.joined(separator: "\n") : sel.value }

    /// The options picked now, by their words.
    private var now: [String] {
        if !node.disabled, let v = ctx.ui.values[node.id] {
            return sel.checks ? v.array.map(plain) : [plain(v)]
        }
        return sel.checks ? sel.many : [sel.value]
    }

    @ViewBuilder
    private func mark(_ on: Bool) -> some View {
        if sel.checks {
            Image(systemName: on ? "checkmark.square.fill" : "square")
                .font(.system(size: 16))
                .foregroundStyle(on ? ctx.theme.tint : P.ink3)
        } else {
            Circle()
                .strokeBorder(on ? ctx.theme.tint : P.ink3, lineWidth: on ? 5 : 1.5)
                .frame(width: 16, height: 16)
        }
    }

    private func press(_ o: WOption, _ on: Bool) {
        if sel.checks {
            let picked = now
            let list = sel.options.filter { $0.value == o.value ? !on : picked.contains($0.value) }.map(\.raw)
            ctx.ui.picked(node.id, value: .array(list), raw: .array(list), handler: node.on, filter: nil, keep: node.keep)
        } else if !on {
            ctx.ui.picked(node.id, value: o.raw, raw: o.raw, handler: node.on, filter: node.filter, keep: node.keep)
        }
    }
}

/// What's wrong with a field, under it: an alert mark and the words, in `bad`.
struct WErrorLine: View {
    let words: String

    var body: some View {
        WeftLeafLayout(least: 0) {
            HStack(alignment: .firstTextBaseline, spacing: 4) {
                Image(systemName: "exclamationmark.circle").font(.system(size: 11, weight: .medium))
                Text(words).font(weftFont(12))
            }
            .foregroundStyle(P.bad)
        }
        .accessibilityElement(children: .combine)
    }
}

/// A table cell's field (docs/weft-ir.md, "Tables"): its words until it's pressed, then
/// the field; a change is written when the person leaves it or presses return. A check box
/// and a list of choices write at once.
struct WCellField: View {
    let node: WNode
    let ctx: WCtx
    @State private var text = ""
    @FocusState private var focused: Bool

    var body: some View {
        let t = ctx.text
        Group {
            switch node.kind {
            case .input(let i) where i.kind == "checkbox":
                let on = now.bool ?? (i.value == "true")
                Button { write(.bool(!on)) } label: {
                    Image(systemName: on ? "checkmark.square.fill" : "square")
                        .font(.system(size: 16))
                        .foregroundStyle(on ? ctx.theme.tint : P.ink3)
                }
                .buttonStyle(.plain)
                .accessibilityValue(on ? "On" : "Off")
            case .select(let sel):
                let picked = plain(now)
                Menu {
                    ForEach(Array(sel.options.enumerated()), id: \.offset) { _, o in
                        Button { write(o.raw) } label: {
                            if o.value == picked { Label(o.label, systemImage: "checkmark") } else { Text(o.label) }
                        }
                    }
                } label: {
                    shown(sel.options.first { $0.value == picked }?.label ?? picked, placeholder: "", t)
                }
            case .input(let i):
                if ctx.ui.cell == node.id {
                    TextField(i.placeholder, text: $text)
                        .font(weftFont(t.size, t.weight, mono: t.mono))
                        .foregroundStyle(t.fg)
                        .keyboardType(i.kind == "number" ? .numbersAndPunctuation : .default)
                        .autocorrectionDisabled(i.kind != "text")
                        .submitLabel(.done)
                        .focused($focused)
                        .padding(.horizontal, 6)
                        .frame(minHeight: 28)
                        .overlay(RoundedRectangle(cornerRadius: 6).strokeBorder(ctx.theme.tint, lineWidth: 1.5))
                        .onAppear {
                            text = plain(now)
                            focused = true
                        }
                        .onSubmit { close(i.kind) }
                        .onChange(of: focused) { _, f in if !f { close(i.kind) } }
                } else {
                    Button {
                        ctx.ui.cell = node.id
                    } label: {
                        shown(WeftDates.kinds.contains(i.kind) ? WeftDates.words(i.kind, plain(now)) : plain(now), placeholder: i.placeholder, t)
                    }
                    .buttonStyle(.plain)
                }
            default:
                EmptyView()
            }
        }
        .onAppear { _ = ctx.ui.follow(node.id, treeWords, focused: false) }
        .onChange(of: treeWords) { _, v in _ = ctx.ui.follow(node.id, v, focused: ctx.ui.cell == node.id) }
        .task {
            // With no one to tap, `-weftCell <node>` opens that cell, for its pictures.
            let args = ProcessInfo.processInfo.arguments
            guard let i = args.firstIndex(of: "-weftCell"), i + 1 < args.count, args[i + 1] == node.id else { return }
            try? await Task.sleep(for: .seconds(1))
            ctx.ui.cell = node.id
        }
    }

    private var tree: JSON {
        switch node.kind {
        case .input(let i) where i.kind == "checkbox": return .bool(i.value == "true")
        case .input(let i): return .string(i.value)
        case .select(let s): return s.options.first { $0.value == s.value }?.raw ?? .string(s.value)
        default: return .null
        }
    }

    private var treeWords: String { plain(tree) }

    private var now: JSON { ctx.ui.values[node.id] ?? tree }

    private func shown(_ words: String, placeholder: String, _ t: WText) -> some View {
        Text(words.isEmpty ? placeholder : words)
            .font(weftFont(t.size, t.weight, mono: t.mono))
            .foregroundStyle(words.isEmpty ? P.ink3 : t.fg)
            .lineLimit(1)
            .frame(maxWidth: .infinity, minHeight: 28, alignment: t.talign == "right" ? .trailing : .leading)
            .contentShape(Rectangle())
    }

    /// The field left: what was typed goes, if it changed.
    private func close(_ kind: String) {
        guard ctx.ui.cell == node.id else { return }
        ctx.ui.cell = nil
        guard text != plain(now) else { return }
        guard let v = typedValue(kind, text) else { return }
        write(v)
    }

    /// A change to the cell: the table's logic hears it, or the view's `rows` writes it.
    /// It shows until the view comes back changed; the row that adds one starts empty again.
    private func write(_ v: JSON) {
        guard let e = node.edit else { return }
        let adds = e.row.isNull
        if adds && plain(v).trimmingCharacters(in: .whitespaces).isEmpty { return }
        if !adds {
            ctx.ui.values[node.id] = v
            ctx.ui.sent[node.id] = (plain(v), .now)
        }
        if let h = ctx.edits?.handler {
            ctx.ui.act(.event(node.id, h, v))
        } else {
            ctx.ui.act(WAct(action: "rows", value: v, node: node.id))
        }
    }
}
