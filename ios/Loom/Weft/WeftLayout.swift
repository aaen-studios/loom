import SwiftUI

// A view's boxes laid out by CSS's rules, as Taffy lays them out on the desktop
// (docs/weft-spec.md, "Layout"): blocks, flex rows and columns, grids, stacks and
// absolute positioning, sizes in pixels, percents, fractions and `fit`, with their
// minimums and maximums, padding and margins. The instance resolved every class to these
// numbers; this only places the boxes, as SwiftUI `Layout`s of loom's own.
//
// The maths is in `WeftFlow`, over a box's items and a way to measure each, so it's
// tested on its own (LoomTests/WeftLayoutTests.swift). A width proposed as `nil` asks
// for the box's max-content width, `0` for its min-content width, as CSS's intrinsic
// sizes; any other width is the box's own.

/// What a child is to the box it's in: its own sizes, how it flexes, and where it sits.
struct WItem: Equatable, Sendable {
    var w: WLen?
    var h: WLen?
    var minw: WLen?
    var minh: WLen?
    var maxw: WLen?
    var maxh: WLen?
    var basis: WLen?
    var grow: Double = 0
    var shrink: Double = 1
    var alignSelf: String?
    /// Margins, top, right, bottom, left; nil for `auto`.
    var m: [Double?] = [0, 0, 0, 0]
    var aspect: Double?
    var abs = false
    var inset: [WLen?] = [nil, nil, nil, nil]
    var col: [Int]?
    var row: [Int]?
    /// Whether it can be squeezed under what's in it (`overflow` other than visible):
    /// CSS's automatic minimum size is then 0.
    var clips = false

    init() {}

    init(_ s: WStyle) {
        w = s.w
        h = s.h
        minw = s.minw
        minh = s.minh
        maxw = s.maxw
        maxh = s.maxh
        basis = s.basis
        grow = s.grow ?? 0
        shrink = s.shrink ?? 1
        alignSelf = s.alignSelf
        if let mm = s.m { m = mm }
        aspect = s.aspect
        abs = s.abs == true
        if let i = s.inset { inset = i }
        col = s.col
        row = s.row
        clips = s.overflow != nil
    }
}

/// A box as it lays out what's in it.
struct WBox: Equatable, Sendable {
    enum Mode: Equatable, Sendable { case flex, grid }
    var mode: Mode = .flex
    /// Whether its main axis is across.
    var row = false
    var reverse = false
    var wrap = false
    /// The gap between rows, and between columns.
    var gap: [Double] = [0, 0]
    var align: String?
    var justify: String?
    var content: String?
    var cols: [WTrack] = []
    var rows: [WTrack] = []
    var dense = false
    /// Padding, top, right, bottom, left.
    var pad: [Double] = [0, 0, 0, 0]
    /// Border widths, inside the padding's edge.
    var border: [Double] = [0, 0, 0, 0]

    init() {}

    /// A box laid out as its style says: a block is a column whose items fill its width,
    /// as the desktop lays it out.
    init(_ s: WStyle) {
        if s.display == "grid" {
            mode = .grid
        } else {
            mode = .flex
            let d = s.display == nil || s.display == "flex" ? (s.dir ?? (s.display == "flex" ? "row" : "col")) : "col"
            row = d == "row" || d == "row-rev"
            reverse = d.hasSuffix("-rev")
            wrap = s.wrap == true
        }
        gap = s.gap ?? [0, 0]
        align = s.align
        justify = s.justify
        content = s.content
        cols = s.cols ?? []
        rows = s.rows ?? []
        dense = s.flow?.hasSuffix("dense") == true
        pad = s.p ?? [0, 0, 0, 0]
        border = s.bw ?? [0, 0, 0, 0]
    }

    /// Padding and border together, on each side.
    var inner: [Double] { (0..<4).map { pad[$0] + border[$0] } }
}

/// How wide a box is asked to be.
enum WSizing: Equatable {
    case maxContent
    case minContent
    case exactly(Double)

    init(_ w: CGFloat?) {
        guard let w, w.isFinite else { self = .maxContent; return }
        self = w <= 0 ? .minContent : .exactly(Double(w))
    }

    var definite: Double? {
        if case .exactly(let w) = self { return w }
        return nil
    }
}

/// Measures a box's item `i` asked to be `w` wide (`nil` for its max-content width, `0`
/// for its min-content width) and `h` tall (`nil` for as tall as what's in it): its
/// size, with its margins left out.
typealias WMeasure = (_ i: Int, _ w: Double?, _ h: Double?) -> CGSize
/// Where an item's first line of text sits from its top, at a size.
typealias WBaseline = (_ i: Int, _ w: Double, _ h: Double) -> Double?

enum WeftFlow {
    struct Out: Equatable {
        var size: CGSize
        /// Each item's frame, in the box's own space, its border's outer edge at 0.
        var frames: [CGRect]
    }

    /// A box `box` with `items` laid out `width` (as `WSizing` says) by `height` (nil
    /// for as tall as what's in it).
    static func layout(_ box: WBox, _ items: [WItem], width: WSizing, height: Double?, measure: WMeasure, baseline: WBaseline? = nil) -> Out {
        let inset = box.inner
        let iw: Double? = width.definite.map { max($0 - inset[1] - inset[3], 0) }
        let ih: Double? = height.map { max($0 - inset[0] - inset[2], 0) }
        let flowing = items.indices.filter { !items[$0].abs }
        var frames = Array(repeating: CGRect.zero, count: items.count)
        let content: CGSize
        switch box.mode {
        case .flex:
            content = flex(box, items, flowing, iw: iw, ih: ih, sizing: width, measure: measure, baseline: baseline, frames: &frames)
        case .grid:
            content = grid(box, items, flowing, iw: iw, ih: ih, sizing: width, measure: measure, frames: &frames)
        }
        let outW = width.definite ?? (content.width + inset[1] + inset[3])
        let outH = height ?? (content.height + inset[0] + inset[2])
        for i in flowing { frames[i] = frames[i].offsetBy(dx: inset[3], dy: inset[0]) }
        // Absolutely placed items, against the box's padding edge.
        let (pw, ph) = (outW - box.border[1] - box.border[3], outH - box.border[0] - box.border[2])
        for i in items.indices where items[i].abs {
            frames[i] = place(items[i], i, pw: pw, ph: ph, measure: measure).offsetBy(dx: box.border[3], dy: box.border[0])
        }
        return Out(size: CGSize(width: outW, height: outH), frames: frames)
    }

    /// An absolutely placed item in a padding box `pw` by `ph`.
    static func place(_ it: WItem, _ i: Int, pw: Double, ph: Double, measure: WMeasure) -> CGRect {
        let t = it.inset[0]?.resolve(ph), r = it.inset[1]?.resolve(pw), b = it.inset[2]?.resolve(ph), l = it.inset[3]?.resolve(pw)
        let m = it.m.map { $0 ?? 0 }
        var w = it.w?.resolve(pw)
        var h = it.h?.resolve(ph)
        if w == nil, let l, let r { w = max(pw - l - r - m[1] - m[3], 0) }
        if h == nil, let t, let b { h = max(ph - t - b - m[0] - m[2], 0) }
        if w == nil, let hh = h, let a = it.aspect { w = hh * a }
        if w == nil {
            let most = pw - (l ?? 0) - (r ?? 0) - m[1] - m[3]
            let natural = Double(measure(i, nil, h).width)
            w = min(natural, max(Double(measure(i, 0, h).width), most))
        }
        w = clamp(w!, it.minw?.resolve(pw), it.maxw?.resolve(pw))
        if h == nil, let a = it.aspect, a > 0 { h = w! / a }
        if h == nil { h = Double(measure(i, w, nil).height) }
        h = clamp(h!, it.minh?.resolve(ph), it.maxh?.resolve(ph))
        let x = l.map { $0 + m[3] } ?? r.map { pw - $0 - m[1] - w! } ?? m[3]
        let y = t.map { $0 + m[0] } ?? b.map { ph - $0 - m[2] - h! } ?? m[0]
        return CGRect(x: x, y: y, width: w!, height: h!)
    }

    static func clamp(_ v: Double, _ lo: Double?, _ hi: Double?) -> Double {
        var x = v
        if let hi { x = min(x, hi) }
        if let lo { x = max(x, lo) }
        return max(x, 0)
    }

    // MARK: Flex

    private struct Flexed {
        var i: Int
        var base: Double
        var hyp: Double
        var minMain: Double
        var maxMain: Double?
        var main: Double = 0
        var cross: Double = 0
        var crossDef: Double?
        var minCross: Double?
        var maxCross: Double?
        /// Margins along the main axis, before and after, nil for auto; and across.
        var mm: [Double?]
        var mc: [Double?]
        var align: String
        var grow: Double
        var shrink: Double
        var frozen = false
        var outerMain: Double { main + (mm[0] ?? 0) + (mm[1] ?? 0) }
        var outerCross: Double { cross + (mc[0] ?? 0) + (mc[1] ?? 0) }
    }

    private static func flex(_ box: WBox, _ items: [WItem], _ flowing: [Int], iw: Double?, ih: Double?, sizing: WSizing, measure: WMeasure, baseline: WBaseline?, frames: inout [CGRect]) -> CGSize {
        let row = box.row
        let mainAvail = row ? iw : ih
        let crossAvail = row ? ih : iw
        let mainGap = row ? box.gap[1] : box.gap[0]
        let crossGap = row ? box.gap[0] : box.gap[1]
        let minMode = sizing == .minContent
        var fl: [Flexed] = []
        for i in flowing {
            let it = items[i]
            let m = it.m
            let mm = row ? [m[3], m[1]] : [m[0], m[2]]
            let mc = row ? [m[0], m[2]] : [m[3], m[1]]
            var dw = it.w?.resolve(iw)
            var dh = it.h?.resolve(ih)
            if dw == nil, let h = dh, let a = it.aspect { dw = h * a }
            if dh == nil, let w = dw, let a = it.aspect, a > 0 { dh = w / a }
            let minW = it.minw?.resolve(iw), maxW = it.maxw?.resolve(iw)
            let minH = it.minh?.resolve(ih), maxH = it.maxh?.resolve(ih)
            var align = it.alignSelf ?? box.align ?? "stretch"
            // A fit box in a column sits at its start, as the desktop has it.
            if !row && it.w == .fit && it.alignSelf == nil { align = "start" }
            let crossMargins = (mc[0] ?? 0) + (mc[1] ?? 0)
            var f = Flexed(i: i, base: 0, hyp: 0, minMain: 0, maxMain: row ? maxW : maxH, crossDef: row ? dh : dw, minCross: row ? minH : minW, maxCross: row ? maxH : maxW, mm: mm, mc: mc, align: align, grow: it.grow, shrink: it.shrink)
            if row {
                let basis = it.basis?.resolve(mainAvail)
                let content: Double
                if let b = basis ?? dw {
                    content = b
                } else if minMode {
                    content = Double(measure(i, 0, dh).width)
                } else {
                    content = Double(measure(i, nil, dh).width)
                }
                f.base = content
                let autoMin = it.clips ? 0 : min(Double(measure(i, 0, dh).width), dw ?? .infinity, maxW ?? .infinity)
                f.minMain = minW ?? autoMin
            } else {
                // A column's item: as wide as the column (stretched), or as what's in it.
                let width: Double?
                if let d = dw {
                    width = d
                } else if align == "stretch" && mc[0] != nil && mc[1] != nil, let ca = crossAvail {
                    width = max(ca - crossMargins, 0)
                } else if let ca = crossAvail {
                    let most = Double(measure(i, nil, nil).width)
                    let least = Double(measure(i, 0, nil).width)
                    width = min(most, max(least, ca - crossMargins))
                } else {
                    width = minMode ? 0 : nil
                }
                let w = width.map { clamp($0, minW, maxW) }
                f.crossDef = w
                let basis = it.basis?.resolve(mainAvail)
                let content = basis ?? dh ?? Double(measure(i, w, nil).height)
                f.base = content
                f.minMain = minH ?? (it.clips ? 0 : min(dh ?? Double(measure(i, w, nil).height), maxH ?? .infinity))
                if basis != nil || dh != nil, minH == nil { f.minMain = min(f.minMain, content) }
            }
            f.hyp = clamp(f.base, f.minMain, f.maxMain)
            fl.append(f)
        }
        // Lines.
        var lines: [[Int]] = []
        if box.wrap, let avail = mainAvail {
            var cur: [Int] = []
            var used = 0.0
            for (k, f) in fl.enumerated() {
                let outer = f.hyp + (f.mm[0] ?? 0) + (f.mm[1] ?? 0)
                if !cur.isEmpty && used + mainGap + outer > avail + 0.0001 {
                    lines.append(cur)
                    cur = []
                    used = 0
                }
                used += (cur.isEmpty ? 0 : mainGap) + outer
                cur.append(k)
            }
            if !cur.isEmpty { lines.append(cur) }
        } else if box.wrap && minMode {
            lines = fl.indices.map { [$0] }
        } else {
            lines = [Array(fl.indices)]
        }
        // Main sizes.
        for line in lines {
            if let avail = mainAvail {
                resolveFlexible(&fl, line, avail: avail, gap: mainGap)
            } else {
                for k in line { fl[k].main = fl[k].hyp }
            }
        }
        // Cross sizes.
        for k in fl.indices {
            let it = items[fl[k].i]
            if let c = fl[k].crossDef {
                fl[k].cross = c
            } else if row {
                fl[k].cross = Double(measure(fl[k].i, fl[k].main, nil).height)
                if let a = it.aspect, a > 0 { fl[k].cross = fl[k].main / a }
            } else {
                fl[k].cross = Double(measure(fl[k].i, nil, fl[k].main).width)
            }
            fl[k].cross = clamp(fl[k].cross, fl[k].minCross, fl[k].maxCross)
        }
        var lineCross: [Double] = lines.map { line in line.map { fl[$0].outerCross }.max() ?? 0 }
        var lineBase: [Double] = Array(repeating: 0, count: lines.count)
        if row, let baseline {
            for (n, line) in lines.enumerated() {
                let bs = line.filter { fl[$0].align == "baseline" }.map { k in (baseline(fl[k].i, fl[k].main, fl[k].cross) ?? fl[k].cross) + (fl[k].mc[0] ?? 0) }
                if let top = bs.max() {
                    lineBase[n] = top
                    let deepest = line.filter { fl[$0].align == "baseline" }.map { k in top - ((baseline(fl[k].i, fl[k].main, fl[k].cross) ?? fl[k].cross) + (fl[k].mc[0] ?? 0)) + fl[k].outerCross }.max() ?? 0
                    lineCross[n] = max(lineCross[n], deepest)
                }
            }
        }
        if lines.count == 1, let ca = crossAvail { lineCross[0] = ca }
        // Stretched items take their line's cross size.
        for (n, line) in lines.enumerated() {
            for k in line where fl[k].align == "stretch" && fl[k].crossDef == nil && fl[k].mc[0] != nil && fl[k].mc[1] != nil {
                fl[k].cross = clamp(lineCross[n] - (fl[k].mc[0] ?? 0) - (fl[k].mc[1] ?? 0), fl[k].minCross, fl[k].maxCross)
            }
        }
        let usedMain = lines.map { line in line.reduce(0) { $0 + fl[$1].outerMain } + mainGap * Double(max(line.count - 1, 0)) }
        let boxMain = mainAvail ?? (usedMain.max() ?? 0)
        let crossSum = lineCross.reduce(0, +) + crossGap * Double(max(lines.count - 1, 0))
        let boxCross = crossAvail ?? crossSum
        // Lines across: align-content.
        var crossAt = 0.0
        var between = crossGap
        let spare = boxCross - crossSum
        if lines.count > 1 && spare > 0 {
            switch box.content ?? "stretch" {
            case "center": crossAt = spare / 2
            case "end": crossAt = spare
            case "between": between += spare / Double(lines.count - 1)
            case "around":
                let each = spare / Double(lines.count)
                crossAt = each / 2
                between += each
            case "evenly":
                let each = spare / Double(lines.count + 1)
                crossAt = each
                between += each
            case "stretch":
                let each = spare / Double(lines.count)
                for n in lineCross.indices { lineCross[n] += each }
                for (n, line) in lines.enumerated() {
                    for k in line where fl[k].align == "stretch" && fl[k].crossDef == nil {
                        fl[k].cross = clamp(lineCross[n] - (fl[k].mc[0] ?? 0) - (fl[k].mc[1] ?? 0), fl[k].minCross, fl[k].maxCross)
                    }
                }
            default: break
            }
        }
        for (n, line) in lines.enumerated() {
            // Along the line: auto margins first, then justify.
            let free = boxMain - usedMain[n]
            let autos = line.reduce(0) { $0 + (fl[$1].mm[0] == nil ? 1 : 0) + (fl[$1].mm[1] == nil ? 1 : 0) }
            var at = 0.0
            var gapNow = mainGap
            let perAuto = autos > 0 ? max(free, 0) / Double(autos) : 0
            if autos == 0 && free > 0 {
                let count = Double(line.count)
                switch box.justify ?? "start" {
                case "center": at = free / 2
                case "end": at = free
                case "between": if line.count > 1 { gapNow += free / (count - 1) }
                case "around":
                    at = free / count / 2
                    gapNow += free / count
                case "evenly":
                    at = free / (count + 1)
                    gapNow += free / (count + 1)
                default: break
                }
            } else if autos == 0 && free < 0 && (box.justify == "center") {
                at = free / 2
            }
            let order = box.reverse ? Array(line.reversed()) : line
            for (j, k) in order.enumerated() {
                let f = fl[k]
                at += f.mm[0] ?? perAuto
                var pos = at
                if box.reverse { pos = boxMain - at - f.main }
                // Across the line.
                var cpos: Double
                let lc = lineCross[n]
                if f.mc[0] == nil || f.mc[1] == nil {
                    let room = lc - f.cross - (f.mc[0] ?? 0) - (f.mc[1] ?? 0)
                    if f.mc[0] == nil && f.mc[1] == nil {
                        cpos = room / 2
                    } else if f.mc[0] == nil {
                        cpos = room
                    } else {
                        cpos = f.mc[0] ?? 0
                    }
                } else {
                    let room = lc - f.outerCross
                    switch f.align {
                    case "center": cpos = (f.mc[0] ?? 0) + room / 2
                    case "end": cpos = (f.mc[0] ?? 0) + room
                    case "baseline" where row:
                        let b = baseline?(f.i, f.main, f.cross) ?? f.cross
                        cpos = lineBase[n] - b
                    default: cpos = f.mc[0] ?? 0
                    }
                }
                cpos += crossAt
                frames[f.i] = row ? CGRect(x: pos, y: cpos, width: f.main, height: f.cross) : CGRect(x: cpos, y: pos, width: f.cross, height: f.main)
                at += f.main + (f.mm[1] ?? perAuto)
                if j < order.count - 1 { at += gapNow }
            }
            crossAt += lineCross[n] + between
        }
        return row ? CGSize(width: boxMain, height: boxCross) : CGSize(width: boxCross, height: boxMain)
    }

    /// CSS's flexible lengths, for one line `avail` long: each item's base size grown or
    /// shrunk by its factors, frozen where its minimum or maximum holds it.
    private static func resolveFlexible(_ fl: inout [Flexed], _ line: [Int], avail: Double, gap: Double) {
        let gaps = gap * Double(max(line.count - 1, 0))
        let margins = line.reduce(0.0) { $0 + (fl[$1].mm[0] ?? 0) + (fl[$1].mm[1] ?? 0) }
        let hypSum = line.reduce(0.0) { $0 + fl[$1].hyp }
        let growing = hypSum + margins + gaps < avail
        for k in line {
            fl[k].main = fl[k].hyp
            fl[k].frozen = false
            let it = fl[k]
            let factor = growing ? grow(of: k, fl) : shrink(of: k, fl)
            if factor == 0 || (growing && it.base > it.hyp) || (!growing && it.base < it.hyp) {
                fl[k].frozen = true
            }
        }
        for _ in 0..<(line.count + 1) {
            let open = line.filter { !fl[$0].frozen }
            if open.isEmpty { break }
            let used = line.reduce(0.0) { $0 + (fl[$1].frozen ? fl[$1].main : fl[$1].base) } + margins + gaps
            var free = avail - used
            if growing {
                let sum = open.reduce(0.0) { $0 + grow(of: $1, fl) }
                if sum < 1 { free = min(free, (avail - hypSum - margins - gaps) * sum) }
                for k in open { fl[k].main = fl[k].base + free * grow(of: k, fl) / max(sum, 1e-9) }
            } else {
                let sum = open.reduce(0.0) { $0 + shrink(of: $1, fl) * fl[$1].base }
                for k in open {
                    let share = sum > 0 ? shrink(of: k, fl) * fl[k].base / sum : 0
                    fl[k].main = fl[k].base + free * share
                }
            }
            var total = 0.0
            var violation: [Int: Double] = [:]
            for k in open {
                let c = clamp(fl[k].main, fl[k].minMain, fl[k].maxMain)
                violation[k] = c - fl[k].main
                total += c - fl[k].main
                fl[k].main = c
            }
            if abs(total) < 0.0001 {
                for k in open { fl[k].frozen = true }
                break
            }
            for k in open where (total > 0 && (violation[k] ?? 0) > 0) || (total < 0 && (violation[k] ?? 0) < 0) {
                fl[k].frozen = true
            }
        }
    }

    private static func grow(of k: Int, _ fl: [Flexed]) -> Double { fl[k].grow }
    private static func shrink(of k: Int, _ fl: [Flexed]) -> Double { fl[k].shrink }

    // MARK: Grid

    private static func grid(_ box: WBox, _ items: [WItem], _ flowing: [Int], iw: Double?, ih: Double?, sizing: WSizing, measure: WMeasure, frames: inout [CGRect]) -> CGSize {
        let colTracks = box.cols.isEmpty ? [WTrack.auto] : box.cols
        let ncols = colTracks.count
        // Placement.
        var taken = Set<[Int]>()
        var spots: [Int: (c: Int, r: Int, cs: Int, rs: Int)] = [:]
        var cursor = (r: 0, c: 0)
        func free(_ r: Int, _ c: Int, _ cs: Int, _ rs: Int) -> Bool {
            if c + cs > ncols { return false }
            for y in r..<(r + rs) { for x in c..<(c + cs) where taken.contains([y, x]) { return false } }
            return true
        }
        func take(_ i: Int, _ r: Int, _ c: Int, _ cs: Int, _ rs: Int) {
            for y in r..<(r + rs) { for x in c..<(c + cs) { taken.insert([y, x]) } }
            spots[i] = (c, r, cs, rs)
        }
        // Items placed where their style says go first; a stack's all share one cell.
        var autos: [Int] = []
        for i in flowing {
            let it = items[i]
            let cs0 = it.col.map { $0[1] } ?? 1
            let rs0 = it.row.map { $0[1] } ?? 1
            let cstart = (it.col?[0] ?? 0) - 1
            let rstart = (it.row?[0] ?? 0) - 1
            let cs = cs0 < 0 ? ncols - max(cstart, 0) : max(min(cs0, ncols), 1)
            let rs = max(rs0, 1)
            if cstart >= 0 && rstart >= 0 {
                for y in rstart..<(rstart + rs) { for x in cstart..<min(cstart + cs, ncols) { taken.insert([y, x]) } }
                spots[i] = (min(cstart, ncols - 1), rstart, min(cs, ncols - min(cstart, ncols - 1)), rs)
            } else {
                autos.append(i)
            }
        }
        for i in autos {
            let it = items[i]
            let cs0 = it.col.map { $0[1] } ?? 1
            let cstart = (it.col?[0] ?? 0) - 1
            let cs = cs0 < 0 ? ncols - max(cstart, 0) : max(min(cs0, ncols), 1)
            let rs = max(it.row.map { $0[1] } ?? 1, 1)
            if box.dense { cursor = (0, 0) }
            if cstart >= 0 {
                var r = cursor.r
                if cstart < cursor.c { r += 1 }
                while !free(r, cstart, cs, rs) { r += 1 }
                take(i, r, cstart, cs, rs)
                cursor = (r, cstart + cs)
                continue
            }
            var (r, c) = cursor
            while !free(r, c, cs, rs) {
                c += 1
                if c + cs > ncols { c = 0; r += 1 }
            }
            take(i, r, c, cs, rs)
            cursor = (r, c + cs)
        }
        let nrows = max(spots.values.map { $0.r + $0.rs }.max() ?? 0, box.rows.count)
        // Columns.
        let gapC = box.gap[1], gapR = box.gap[0]
        func contentOf(_ c: Int, min useMin: Bool) -> Double {
            var most = 0.0
            for (i, s) in spots where s.c == c && s.cs == 1 {
                let it = items[i]
                // A width in points; a percentage is of the cell, not yet known, so it's
                // as wide as what's in it, as CSS sizes a track.
                if let w = it.w?.resolve(nil) { most = max(most, w + margins(it, row: true)); continue }
                most = max(most, Double(measure(i, useMin ? 0 : nil, nil).width) + margins(it, row: true))
            }
            return most
        }
        var widths = Array(repeating: 0.0, count: ncols)
        var frs = Array(repeating: 0.0, count: ncols)
        var mins = Array(repeating: 0.0, count: ncols)
        let minMode = sizing == .minContent
        for (c, t) in colTracks.enumerated() {
            switch t {
            case .px(let p): widths[c] = p; mins[c] = p
            case .fr(let f):
                frs[c] = f
                mins[c] = contentOf(c, min: true)
            case .minmax(let lo, .fr(let f)):
                frs[c] = f
                mins[c] = lo ?? contentOf(c, min: true)
            case .minmax(let lo, .px(let p)):
                widths[c] = p
                mins[c] = lo ?? 0
            case .min:
                widths[c] = contentOf(c, min: true); mins[c] = widths[c]
            default:
                widths[c] = contentOf(c, min: minMode)
                mins[c] = contentOf(c, min: true)
            }
        }
        let gapsW = gapC * Double(max(ncols - 1, 0))
        if let avail = iw {
            let frSum = frs.reduce(0, +)
            if frSum > 0 {
                var fixed = Set(frs.indices.filter { frs[$0] == 0 })
                for _ in 0...ncols {
                    let used = fixed.reduce(0.0) { $0 + widths[$1] } + gapsW
                    let open = frs.indices.filter { !fixed.contains($0) }
                    let sum = open.reduce(0.0) { $0 + frs[$1] }
                    if sum <= 0 { break }
                    let unit = max(avail - used, 0) / sum
                    var again = false
                    for c in open {
                        widths[c] = unit * frs[c]
                        if widths[c] < mins[c] {
                            widths[c] = mins[c]
                            fixed.insert(c)
                            again = true
                        }
                    }
                    if !again { break }
                }
            } else {
                let used = widths.reduce(0, +) + gapsW
                let stretchy = colTracks.indices.filter { if case .px = colTracks[$0] { return false }; return true }
                if used > avail {
                    // Too wide: the content-sized tracks give back toward what's in them at least.
                    let give = stretchy.reduce(0.0) { $0 + max(widths[$1] - mins[$1], 0) }
                    let over = used - avail
                    if give > 0 {
                        for c in stretchy { widths[c] -= max(widths[c] - mins[c], 0) * min(over / give, 1) }
                    }
                } else if !stretchy.isEmpty && box.justify == nil {
                    for c in stretchy { widths[c] += (avail - used) / Double(stretchy.count) }
                }
            }
        } else {
            // As wide as what's in them: a fraction's unit is the largest any item needs.
            let unit = frs.indices.filter { frs[$0] > 0 }.map { contentOf($0, min: minMode) / frs[$0] }.max() ?? 0
            for c in frs.indices where frs[c] > 0 { widths[c] = unit * frs[c] }
        }
        // Items spanning columns widen the content-sized ones they span, when they must.
        if iw == nil {
            for (i, s) in spots where s.cs > 1 {
                let need = Double(measure(i, minMode ? 0 : nil, nil).width) + margins(items[i], row: true)
                let have = (s.c..<(s.c + s.cs)).reduce(0.0) { $0 + widths[$1] } + gapC * Double(s.cs - 1)
                if need > have {
                    for c in s.c..<(s.c + s.cs) { widths[c] += (need - have) / Double(s.cs) }
                }
            }
        }
        var colAt = Array(repeating: 0.0, count: ncols)
        var x = 0.0
        let totalW = widths.reduce(0, +) + gapsW
        if let avail = iw, totalW < avail {
            switch box.justify {
            case "center": x = (avail - totalW) / 2
            case "end": x = avail - totalW
            default: break
            }
        }
        for c in 0..<ncols {
            colAt[c] = x
            x += widths[c] + gapC
        }
        func spanW(_ s: (c: Int, r: Int, cs: Int, rs: Int)) -> Double {
            (s.c..<(s.c + s.cs)).reduce(0.0) { $0 + widths[$1] } + gapC * Double(s.cs - 1)
        }
        // Rows.
        var heights = Array(repeating: 0.0, count: nrows)
        var rowFr = Array(repeating: 0.0, count: nrows)
        for r in 0..<nrows {
            let t = r < box.rows.count ? box.rows[r] : .auto
            switch t {
            case .px(let p): heights[r] = p
            case .fr(let f), .minmax(_, .fr(let f)): rowFr[r] = f
            default: break
            }
        }
        var cellW: [Int: Double] = [:]
        var itemH: [Int: Double] = [:]
        for (i, s) in spots {
            let it = items[i]
            let cw = spanW(s)
            let w: Double
            if let d = it.w?.resolve(cw) {
                w = d
            } else if (it.alignSelf ?? "stretch") == "stretch" && it.w != .fit {
                w = max(cw - margins(it, row: true), 0)
            } else {
                w = min(Double(measure(i, nil, nil).width), max(cw - margins(it, row: true), 0))
            }
            cellW[i] = clamp(w, it.minw?.resolve(cw), it.maxw?.resolve(cw))
            var h = it.h?.resolve(nil) ?? (it.aspect.map { a in a > 0 ? cellW[i]! / a : 0 } ?? Double(measure(i, cellW[i], nil).height))
            h = clamp(h, it.minh?.resolve(nil), it.maxh?.resolve(nil))
            itemH[i] = h
        }
        for (i, s) in spots.sorted(by: { $0.value.rs < $1.value.rs }) {
            let need = (itemH[i] ?? 0) + margins(items[i], row: false)
            let r0 = s.r, r1 = s.r + s.rs
            let have = (r0..<r1).reduce(0.0) { $0 + heights[$1] } + gapR * Double(s.rs - 1)
            if need > have {
                let fixedRow: (Int) -> Bool = { r in
                    if r < box.rows.count, case .px = box.rows[r] { return true }
                    return false
                }
                let open = (r0..<r1).filter { !fixedRow($0) }
                if let last = open.last {
                    if s.rs == 1 { heights[last] = max(heights[last], need) } else { heights[last] += need - have }
                }
            }
        }
        let gapsH = gapR * Double(max(nrows - 1, 0))
        if let avail = ih {
            let frSum = rowFr.reduce(0, +)
            let used = heights.reduce(0, +) + gapsH
            if frSum > 0 && avail > used {
                for r in rowFr.indices where rowFr[r] > 0 { heights[r] += (avail - used) * rowFr[r] / frSum }
            } else if avail > used && nrows > 0 && (box.content == nil || box.content == "stretch") {
                let autosRows = (0..<nrows).filter { r in
                    if r < box.rows.count, case .px = box.rows[r] { return false }
                    return true
                }
                for r in autosRows { heights[r] += (avail - used) / Double(autosRows.count) }
            }
        }
        var rowAt = Array(repeating: 0.0, count: nrows)
        var y = 0.0
        for r in 0..<nrows {
            rowAt[r] = y
            y += heights[r] + gapR
        }
        for (i, s) in spots {
            let it = items[i]
            let m = it.m.map { $0 ?? 0 }
            let cw = spanW(s)
            let ch = (s.r..<(s.r + s.rs)).reduce(0.0) { $0 + heights[$1] } + gapR * Double(s.rs - 1)
            let w = cellW[i] ?? 0
            var h = itemH[i] ?? 0
            let alignV = it.alignSelf ?? box.align ?? "stretch"
            if alignV == "stretch" && it.h == nil && it.aspect == nil {
                h = clamp(ch - m[0] - m[2], it.minh?.resolve(nil), it.maxh?.resolve(nil))
            }
            var dx = m[3]
            if it.m[3] == nil && it.m[1] == nil { dx = (cw - w) / 2 } else if it.m[3] == nil { dx = cw - w - m[1] }
            var dy = m[0]
            switch alignV {
            case "center": dy = (ch - h) / 2
            case "end": dy = ch - h - m[2]
            default: break
            }
            frames[i] = CGRect(x: colAt[s.c] + dx, y: rowAt[s.r] + dy, width: w, height: h)
        }
        let boxW = iw ?? totalW
        let boxH = ih ?? (heights.reduce(0, +) + gapsH)
        return CGSize(width: boxW, height: boxH)
    }

    private static func margins(_ it: WItem, row: Bool) -> Double {
        row ? (it.m[1] ?? 0) + (it.m[3] ?? 0) : (it.m[0] ?? 0) + (it.m[2] ?? 0)
    }

    /// Lays out `box` with `items`.
    static func run(_ box: WBox, _ items: [WItem], width: WSizing, height: Double?, measure: WMeasure, baseline: WBaseline? = nil) -> Out {
        layout(box, items, width: width, height: height, measure: measure, baseline: baseline)
    }
}

// MARK: SwiftUI

struct WItemKey: LayoutValueKey {
    static let defaultValue = WItem()
}

/// A box of a view: its items laid out by `WeftFlow`, its padding and border inside the
/// size it's given.
struct WeftBoxLayout: Layout {
    var box: WBox

    struct Cache {
        var sizes: [String: CGSize] = [:]
    }

    func makeCache(subviews: Subviews) -> Cache { Cache() }

    private func run(_ subviews: Subviews, _ width: WSizing, _ height: Double?, _ cache: inout Cache) -> WeftFlow.Out {
        let items = subviews.map { $0[WItemKey.self] }
        var sizes = cache.sizes
        let measure: WMeasure = { i, w, h in
            let key = "\(i)|\(w.map { String($0) } ?? "-")|\(h.map { String($0) } ?? "-")"
            if let s = sizes[key] { return s }
            let s = subviews[i].sizeThatFits(ProposedViewSize(width: w.map { CGFloat($0) }, height: h.map { CGFloat($0) }))
            sizes[key] = s
            return s
        }
        let baseline: WBaseline = { i, w, h in
            let d = subviews[i].dimensions(in: ProposedViewSize(width: w, height: h))
            let b = d[VerticalAlignment.firstTextBaseline]
            return b.isFinite ? Double(b) : nil
        }
        let out = WeftFlow.run(box, items, width: width, height: height, measure: measure, baseline: baseline)
        cache.sizes = sizes
        return out
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        let h = proposal.height.flatMap { $0.isFinite ? Double($0) : nil }
        return run(subviews, WSizing(proposal.width), h, &cache).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        let out = run(subviews, .exactly(Double(bounds.width)), Double(bounds.height), &cache)
        for (i, s) in subviews.enumerated() {
            let f = out.frames[i]
            s.place(at: CGPoint(x: bounds.minX + f.minX, y: bounds.minY + f.minY), anchor: .topLeading, proposal: ProposedViewSize(width: f.width, height: f.height))
        }
    }

    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGFloat? {
        guard guide == .firstTextBaseline, let first = subviews.first else { return nil }
        let out = run(subviews, .exactly(Double(bounds.width)), Double(bounds.height), &cache)
        let f = out.frames[0]
        let d = first.dimensions(in: ProposedViewSize(width: f.width, height: f.height))
        let b = d[VerticalAlignment.firstTextBaseline]
        return b.isFinite ? bounds.minY + f.minY + b : nil
    }
}

/// What a node that isn't a box shows in the size it's given: as wide as it's given,
/// what's in it at its start, its middle or its end as its text is aligned. `least` is its
/// min-content width, which SwiftUI's text can't say (it breaks words to fit any width);
/// `fixed` gives its own width whatever it's asked, as a picture or a switch has.
struct WeftLeafLayout: Layout {
    var least: Double?
    var align: HorizontalAlignment = .leading
    /// Where it sits in a taller box: at the top, or in the middle, as a text node laid out
    /// as a flex box centred across has it.
    var middle = false
    /// A drawing's shape, its width over its height, when nothing sets its height.
    var aspect: Double?
    /// Its height when nothing sets it, as a chart's 200 points.
    var height: Double?
    /// As wide as nothing, when nothing sets its width: a chart or a drawing, which takes
    /// the width it's given.
    var flexible = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let child = subviews.first else { return .zero }
        let sizing = WSizing(proposal.width)
        let w: Double
        switch sizing {
        case .exactly(let x): w = x
        case .minContent: w = flexible ? 0 : least ?? Double(child.sizeThatFits(ProposedViewSize(width: 0, height: proposal.height)).width)
        case .maxContent: w = flexible ? 0 : Double(child.sizeThatFits(ProposedViewSize(width: nil, height: proposal.height)).width)
        }
        if let ph = proposal.height, ph.isFinite { return CGSize(width: w, height: ph) }
        if let a = aspect, a > 0 { return CGSize(width: w, height: w / a) }
        if let h = height { return CGSize(width: w, height: h) }
        // At the width it's given: words wider than that break, as `overflow-wrap: break-word` has it.
        let measured = child.sizeThatFits(ProposedViewSize(width: CGFloat(w > 0 ? w : least ?? 0), height: nil))
        return CGSize(width: w, height: Double(measured.height))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let child = subviews.first else { return }
        let size = child.sizeThatFits(ProposedViewSize(width: bounds.width, height: bounds.height))
        let x: CGFloat
        switch align {
        case .center: x = bounds.minX + (bounds.width - min(size.width, bounds.width)) / 2
        case .trailing: x = bounds.maxX - min(size.width, bounds.width)
        default: x = bounds.minX
        }
        let y = middle ? bounds.minY + max(bounds.height - size.height, 0) / 2 : bounds.minY
        child.place(at: CGPoint(x: x, y: y), anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: middle ? size.height : bounds.height))
    }

    func explicitAlignment(of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGFloat? {
        guard guide == .firstTextBaseline, let child = subviews.first else { return nil }
        let d = child.dimensions(in: ProposedViewSize(width: bounds.width, height: bounds.height))
        let b = d[VerticalAlignment.firstTextBaseline]
        return b.isFinite ? bounds.minY + b : nil
    }
}

/// A box that scrolls: measured by what's in it (its first view, never drawn), and drawn
/// as its scroll view (its second) at the size it's given.
struct WeftScrollLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let content = subviews.first else { return .zero }
        let s = content.sizeThatFits(proposal)
        return CGSize(width: proposal.width.flatMap { $0.isFinite && $0 > 0 ? $0 : nil } ?? s.width, height: proposal.height.flatMap { $0.isFinite ? $0 : nil } ?? s.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for s in subviews {
            s.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(bounds.size))
        }
    }
}
