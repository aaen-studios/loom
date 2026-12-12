import Foundation
import SwiftUI
import Testing
import UIKit
import UniformTypeIdentifiers
@testable import Loom

// Views (Weft/): their trees read as docs/weft-ir.md has them, their boxes laid out, what
// a press in one sends, the filters and sorts picked here, and `view.changed` applied.

/// A view with `tree`, as a block's `view` holds it.
private func view(_ tree: JSON, id: String = "view_1", rev: Int = 0, logic: Bool = false) -> JSON {
    ["id": JSON(id), "v": 1, "title": "Sales", "width": "fill", "rev": JSON(rev), "logic": JSON(logic), "actions": ["agent"], "tree": tree]
}

private func words(_ id: String, _ text: String) -> JSON {
    ["t": "text", "id": JSON(id), "runs": [["text": JSON(text)]]]
}

private func box(_ id: String, _ c: [JSON], s: JSON = [:]) -> JSON {
    ["t": "box", "id": JSON(id), "s": s, "c": .array(c)]
}

/// A reply in `c_1` that shows `v`.
private func reply(_ id: String, _ v: JSON) -> JSON {
    ["id": JSON(id), "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1_795_187_000_000, "blocks": [["kind": "view", "view": v]]]
}

/// The words of every text node in a tree, in order.
private func said(_ n: WNode) -> String { n.words }

@MainActor
struct WeftTreeTests {
    @Test func onlyBareFluidControlsGetAReplyCard() throws {
        let field: JSON = ["t": "input", "id": "f", "name": "name", "kind": "text"]
        let bare = box("group", [words("label", "Your name"), field])
        var form = try #require(WeftView(view(bare)))
        #expect(form.replyCard)
        form.dark = false
        #expect(!form.replyCard)
        form.dark = nil
        form.width = .px(290)
        #expect(!form.replyCard)
        let custom = box("outer", [box("panel", [bare], s: ["bw": [1, 1, 1, 1]])])
        #expect(try #require(WeftView(view(custom))).replyCard == false)
        #expect(try #require(WeftView(view(words("total", "48"), logic: true))).replyCard == false)
    }

    @Test func everyGalleryViewReads() {
        let all = Sample.views
        #expect(all.count == 61)
        for (name, v) in all {
            #expect(WeftView(v) != nil, "\(name) didn't read")
        }
    }

    @Test func aTreeReadsItsKindsAndStyles() throws {
        let tree = box("n0", [
            words("n1", "Revenue"),
            ["t": "progress", "id": "n2", "value": .number(0.4)],
            ["t": "select", "id": "n3", "value": "EU", "options": [["value": "EU", "label": "EU"], ["value": "US", "label": "US"]], "style": "segmented", "filter": "sales.region"],
        ], s: ["display": "flex", "dir": "row", "gap": [8, 12], "fg": "@ink-2/0.5", "bg": "#ff000080", "w": "50%", "p": [4, 8, 4, 8]])
        let v = try #require(WeftView(view(tree)))
        #expect(v.id == "view_1")
        #expect(v.width == .fill)
        let s = v.tree.s
        #expect(s.dir == "row")
        #expect(s.gap == [8, 12])
        #expect(s.fg == .token("ink-2", 0.5))
        #expect(s.bg == .color(.rgba(0xff00_0080)))
        #expect(s.w == .pct(0.5))
        #expect(v.tree.c.count == 3)
        #expect(said(v.tree.c[0]) == "Revenue")
        if case .progress(let p, _) = v.tree.c[1].kind { #expect(p == 0.4) } else { Issue.record("not a progress") }
        if case .select(let sel) = v.tree.c[2].kind {
            #expect(sel.segmented)
            #expect(sel.options.map(\.value) == ["EU", "US"])
        } else {
            Issue.record("not a select")
        }
        #expect(v.tree.c[2].filter == "sales.region")
    }

    @Test func aTurnIn3DReadsAndHidesItsBack() throws {
        let tf = try #require(WStyle(["tf": ["rx": -8, "ry": 12, "tz": 16, "persp": 300, "backface": false]]).tf)
        #expect(tf.rx == -8 && tf.ry == 12 && tf.tz == 16 && tf.persp == 300 && !tf.backface && tf.turns3D)
        let size = CGSize(width: 100, height: 60)
        // Turned, it's no longer flat; turned past a quarter with its back hidden, none of it shows.
        #expect(WTransformEffect(tf: tf, persp: 300).effectValue(size: size) != ProjectionTransform())
        var away = tf
        away.ry = 120
        let hidden = WTransformEffect(tf: away, persp: 300).effectValue(size: size)
        #expect(abs(hidden.m11) < 0.001 && abs(hidden.m22) < 0.001)
        #expect(WStyle(["tf": ["rotate": 5]]).tf?.turns3D == false)
        // A pressed state's transform keeps the box's perspective and back.
        let pressed = WStyle(["tf": ["persp": 300, "backface": false]]).with(WStyle(["tf": ["scale": .number(1.05)]])).tf
        #expect(pressed?.persp == 300 && pressed?.backface == false && pressed?.scale == [1.05, 1.05])
        // `rotate-12 hover:scale-110`: a state changes only the parts it gives.
        let own = WStyle(["tf": ["rotate": 12]])
        let hover = own.with(WStyle(["tf": ["scale": .number(1.1)]])).tf
        #expect(hover?.rotate == 12 && hover?.scale == [1.1, 1.1])
        let held = own.with(WStyle(["tf": ["scale": .number(1.1)]])).with(WStyle(["tf": ["ty": -2]])).tf
        #expect(held?.rotate == 12 && held?.scale == [1.1, 1.1] && held?.ty == [-2, 0])
        let back = own.with(WStyle(["tf": ["rotate": 0, "backface": true]])).tf
        #expect(back?.rotate == 0 && back?.backface == true)
        let flip = WKey.all(["flip": [[0, ["ry": 0]], [1, ["ry": 180, "rx": 20]]]])["flip"] ?? []
        #expect(keyTrack(flip, { $0.ry }, own: 0, 0.5, .linear, lerp) == 90)
        #expect(keyTrack(flip, { $0.rx }, own: 0, 0.5, .linear, lerp) == 10)
    }

    @Test func aTreePastItsLimitsIsntDrawn() {
        var deep: JSON = words("leaf", "Deep")
        for i in 0..<70 { deep = box("b\(i)", [deep]) }
        #expect(WeftView(view(deep)) == nil)
    }

    @Test func aFormThatRepliesSaysItsFieldsAsLines() {
        #expect(replyLines([("From", "Oslo"), ("Bike", true), ("Late", false), ("Seats", 2)]) == "From: Oslo\nBike: yes\nLate: no\nSeats: 2")
        #expect(stoppedWords("it took too long") == "This view stopped: it took too long")
        #expect(typedValue("number", "4") == JSON(4))
        #expect(typedValue("number", "4.5") == .number(4.5))
        #expect(typedValue("number", "") == .null)
        #expect(typedValue("text", "4") == "4")
    }

    @Test func touchingBarsAcrossFindsTheRow() throws {
        // Two steps' bars across, the first at the top (shared/weft/chart.calx): a tip is
        // found by how far up the plot the finger is, whatever it is across.
        let bars: JSON = ["kind": "hbar", "series": [["name": "s", "mark": "bar", "bars": [[0, .number(0.78), .number(0.57), .number(0.93)], [0, .number(0.31), .number(0.07), .number(0.43)]]]],
                          "tips": [["at": .number(0.75), "title": "Before today", "values": ["235 s"]], ["at": .number(0.25), "title": "+ vanilla cache", "values": ["31 s"]]]]
        let ch = try #require(WChart(bars))
        #expect(WPlot.tip(ch, 0.1, 0.8) == 0)
        #expect(WPlot.tip(ch, 0.9, 0.8) == 0)
        #expect(WPlot.tip(ch, 0.1, 0.2) == 1)
        // A chart of columns still goes by how far across.
        let cols = try #require(WChart(["kind": "bar", "tips": [["at": .number(0.25), "title": "a", "values": []], ["at": .number(0.75), "title": "b", "values": []]]]))
        #expect(WPlot.tip(cols, 0.1, 0.8) == 0)
    }

    @Test func aChartPicksAndBrushes() throws {
        let bars: JSON = ["kind": "bar", "series": [["name": "total", "mark": "bar", "bars": [[.number(0.1), .number(0.4), 0, .number(0.8)], [.number(0.6), .number(0.9), 0, .number(0.4)]]]],
                          "tips": [["at": .number(0.25), "title": "EU", "values": []], ["at": .number(0.75), "title": "US", "values": []]],
                          "keys": ["EU", "US"], "pick": ["filter": "s.r"], "picked": 1, "brush": [:], "range": ["from": 1]]
        let ch = try #require(WChart(bars))
        #expect(ch.pick == .filter("s.r") && ch.picked == 1 && ch.brush == .own && ch.ranged)
        // A tap on the first bar picks it, by its own x; on the one picked, lets go.
        let (k, s) = try #require(WPlot.pickAt(ch, 0.2, 0.5))
        #expect(k == 0 && s == 0)
        #expect(WAct.chartPick("c0", ch, k, s) == .filter("s.r", "EU"))
        #expect(WAct.chartPick("c0", ch, 1, nil) == .filter("s.r", .null))
        // A pinch holds the tips inside it, its own range by the chart's id.
        #expect(WPlot.bandTips(ch, 0.9, 0.1).map { [$0.0, $0.1] } == [0, 1])
        #expect(WPlot.bandTips(ch, 0.4, 0.6) == nil)
        #expect(WAct.chartBrush("c0", ch, 0, 1) == .filter("c0", ["from": "EU", "to": "US"]))
        #expect(WAct.chartReset("c0", ch) == .filter("c0", .null))
        // With logic, its handlers hear them.
        let logic = try #require(WChart(["kind": "line", "keys": [3], "series": [["name": "api", "mark": "line", "points": [[.number(0.5), .number(0.5)]]]],
                                         "tips": [["at": .number(0.5), "title": "3", "values": []]], "pick": ["on": "h1"], "brush": ["on": "h2"]]))
        #expect(WAct.chartPick("c1", logic, 0, 0) == .event("c1", "h1", ["x": 3, "series": "api"]))
        #expect(WAct.chartReset("c1", logic) == .event("c1", "h2", .null))
    }

    @Test func aDrawingZoomsAboutTheFingersAndPans() throws {
        let n = try #require(WNode.read(["t": "draw", "id": "n1", "vb": [0, 0, 20, 10], "ops": [], "zoom": [1, 8], "on_zoom": "h0"]))
        #expect(n.zoom == WZooms(["zoom": [1, 8], "on_zoom": "h0"]))
        let z = WZoom(min: 1, max: 8).about((0.25, 0.5), 2)
        #expect(abs(z.s - 2) < 1e-9 && abs(z.x + 0.25 / z.s - 0.25) < 1e-9)
        #expect(z.shown([0, 0, 200, 100]) == [z.x * 200, z.y * 100, 100, 50])
        // A drag pans inside the whole; a double tap goes back to it.
        let left = WZoom(min: 1, max: 4).about((0, 0), 2).pan((-0.25, 0))
        #expect(abs(left.x - 0.125) < 1e-9 && abs(left.pan((-10, 0)).x - 0.5) < 1e-9)
        #expect(!left.double((0.5, 0.5)).zoomed)
        #expect(WZoom.heard([1.234, 2, 3, 4.5678])["h"] == .number(4.57))
    }

    @Test func aDrawingsGroupsMoveDrawInAndMorph() throws {
        // A group that spins about its origin, a path drawn in by the group it's in, and
        // a shape that morphs (docs/weft-ir.md, "Drawings").
        let flat: JSON = [1, 0, 0, 1, 0, 0]
        let middle: JSON = [50, 50]
        let straight: JSON = [["M", 0, 50], ["C", 30, 50, 70, 50, 100, 50]]
        let line: JSON = ["op": "path", "d": straight, "stroke": "#ff0000", "sw": 2]
        let spin: JSON = ["name": "spin", "ms": 1000, "iter": "inf", "ease": "linear"]
        let sway: JSON = ["name": "sway", "ms": 1000, "ease": "linear"]
        let outer: JSON = ["op": "push", "m": flat, "id": "g0", "anim": spin, "origin": middle]
        let inner: JSON = ["op": "push", "m": flat, "id": "g1", "anim": sway, "origin": middle]
        let pop: JSON = ["op": "pop"]
        let ops = try #require(WOp.all(.array([outer, inner, line, pop, pop])))
        let curved: JSON = [["M", 0, 40], ["C", 30, 20, 70, 60, 100, 40]]
        let first: JSON = [0, ["draw": 0, "stroke": "#0000ff"]]
        let last: JSON = [1, ["draw": 1, "d": curved]]
        let keys = WKey.all(["sway": .array([first, last])])
        let shade = { (c: WColor) -> [Double] in rgba(WTheme(dark: false, tint: .blue).color(c, .black), dark: false) }
        let f = weftFrame(ops, keyframes: keys, persp: 0, eye: [50, 50], still: false, shade: shade) { _ in WGroupClock(anim: 250) }
        #expect(f.moving)
        // A quarter turn about (50, 50).
        guard case .push(let m, _, _, _, _) = f.ops[0] else { Issue.record("not a push"); return }
        #expect(abs(m[0]) < 1e-6 && abs(m[1] - 1) < 1e-6 && abs(m[4] - 100) < 1e-6 && abs(m[5]) < 1e-6)
        guard case .path(let d, let look) = f.ops[2] else { Issue.record("not a path"); return }
        // A quarter drawn in, its shape a quarter of the way to the keyframe's.
        #expect(abs(look.draw - 0.25) < 1e-6)
        #expect(d[0] == .m(0, 47.5))
        // A quarter of the way from the keyframe's blue to its own red.
        if case .color(.rgba(let c))? = look.stroke { #expect(c & 0xff == 0xff && (c >> 8) & 0xff > 0x80 && c >> 24 < 0x80) } else { Issue.record("no stroke") }
        // Still, every group is as its own style says.
        let still = weftFrame(ops, keyframes: keys, persp: 0, eye: [50, 50], still: true, shade: shade) { _ in WGroupClock(anim: 250) }
        #expect(!still.moving && still.ops[0] == .push(m: [1, 0, 0, 1, 0, 0], clip: nil, alpha: 1, fx: WFx()))
    }

    @Test func aCanvasDrawsSpritesAndTiles() throws {
        let part: JSON = [16, 0, 16, 16]
        let sprite: JSON = ["op": "image", "file": "ab", "x": 10, "y": 20, "w": 32, "h": 32, "src": part, "flip": "x", "smooth": false, "alpha": .number(0.5)]
        let cells: JSON = [0, 1, -1, 2]
        let map: JSON = ["op": "tiles", "file": "cd", "tw": 16, "th": 8, "cols": 2, "rows": 2, "cells": cells]
        let short: JSON = ["op": "tiles", "file": "cd", "tw": 16, "th": 8, "cols": 3, "rows": 2, "cells": cells]
        let ops = try #require(WOp.all(.array([sprite, map, short])))
        #expect(ops.count == 2)
        guard case .image(let i) = ops[0], case .tiles(let t) = ops[1] else { Issue.record("not an image and tiles"); return }
        #expect(i.src == [16, 0, 16, 16] && i.flipX && !i.flipY && !i.smooth && i.alpha == 0.5)
        // Tiles at their own size where the box isn't given, sharp.
        #expect(t.at == [0, 0, 32, 16] && t.cells == [0, 1, -1, 2] && !t.smooth)
    }

    @Test func aDrawingTurnedIn3DIsProjectedAndHidesItsBack() throws {
        let corners: JSON = [["M", 0, 0], ["L", 100, 0], ["L", 100, 100], ["L", 0, 100], ["Z"]]
        let square: JSON = ["op": "path", "d": corners, "stroke": "ink", "sw": 2]
        let flat: JSON = [1, 0, 0, 1, 0, 0]
        let middle: JSON = [50, 50]
        let pop: JSON = ["op": "pop"]
        let turned = { (ry: Double, backface: Bool) throws -> [WOp] in
            let tf: JSON = ["ry": .number(ry), "backface": .bool(backface)]
            let face: JSON = ["op": "push", "m": flat, "id": "face", "tf": tf, "origin": middle]
            let ops = try #require(WOp.all(.array([face, square, pop])))
            return weftFrame(ops, keyframes: [:], persp: 200, eye: [50, 50], still: false, shade: { _ in [0, 0, 0, 1] }) { _ in WGroupClock() }.ops
        }
        // Turned 60° about y, its sides come in, the near one longer than the far.
        let ops = try turned(60, true)
        guard case .path(let d, let look) = ops[1] else { Issue.record("not a path"); return }
        guard case .m(let x0, let y0) = d[0], case .l(let x1, let y1) = d[1] else { Issue.record("not a square"); return }
        #expect(x0 > 0 && x1 < 100 && x1 - x0 < 60)
        #expect(y0 != 0 && y1 != 0)
        #expect(look.sw >= 2)
        // Turned past a quarter with its back hidden, nothing of it is drawn.
        #expect(try turned(120, false).isEmpty)
        #expect(try turned(120, true).count == 3)
        // A group's clip, in its plane, is projected as what's in it is.
        let tf60: JSON = ["ry": 60]
        let clipped: JSON = ["op": "push", "m": flat, "id": "face", "tf": tf60, "origin": middle, "clip": corners]
        let clippedOps = try #require(WOp.all(.array([clipped, square, pop])))
        let shown = weftFrame(clippedOps, keyframes: [:], persp: 200, eye: [50, 50], still: false, shade: { _ in [0, 0, 0, 1] }) { _ in WGroupClock() }.ops
        guard case .push(_, let clip, _, _, _) = shown[0], case .path(let inside, _) = shown[1] else { Issue.record("not a clipped group"); return }
        #expect(clip == inside)
    }

    @Test func aDrawingsGroupsThatWentLoseTheirClocks() {
        let ui = WeftUi()
        for k in ["n1#g0/draw", "n1#g1/spin", "n1/spin", "n2#g0/draw"] { _ = ui.firstSeen(k, entrance: false) }
        for k in ["n1#g0", "n1#g1", "n1"] { _ = ui.firstSeen(k, entrance: true) }
        ui.eased["n1#g1"] = (WTf(), WTf(), nil)
        ui.forgetGroups("n1", keeping: ["n1#g0/draw", "n1#g0"])
        // The group still drawn keeps its clocks; the one that went loses them, and the
        // node's own and other drawings' are left alone.
        #expect(Set(ui.started.keys) == ["n1#g0/draw", "n1/spin", "n2#g0/draw"])
        #expect(Set(ui.entered.keys) == ["n1", "n1#g0"])
        #expect(ui.eased.isEmpty && ui.clocked == ["n1"])
        // A drawing with nothing moving left forgets them all.
        ui.forgetGroups("n1", keeping: [])
        #expect(ui.started["n1#g0/draw"] == nil && ui.started["n1/spin"] != nil && ui.clocked.isEmpty)
    }
}

@MainActor
struct WeftMotionTests {
    @Test func aSpringTakesItsOwnTime() {
        // As design/weft.js and the desktop work it out.
        let s = WEase.spring(170, 26)
        #expect(s.lasting(150) == 702)
        #expect(WEase.ease.lasting(150) == 150)
        #expect(s.at(0) == 0 && s.at(1) == 1)
        #expect(abs(s.at(0.99) - 1) < 0.01)
        // A loose one overshoots and comes back; a critically damped one doesn't.
        let loose = WEase.spring(300, 8)
        #expect((1..<100).contains { loose.at(Double($0) / 100) > 1.05 })
        let calm = WEase.spring(100, 20)
        #expect((1..<100).allSatisfy { calm.at(Double($0) / 100) <= 1 })
        #expect(WEase.spring(1, 0).lasting(0) == 2000)
    }

    @Test func readsTheRestOfMotion() throws {
        let s = WStyle([
            "tr": ["props": ["size", "layout"], "ms": 999, "ease": ["spring": [170, 26]]],
            "enter": ["fade": 0, "rotate": -90, "blur": 4, "delay": 120, "ease": ["bezier": [.number(0.2), 0, 0, 1]]],
            "exit": ["fade": 0, "scale": .number(0.95), "y": 8],
            "hue": 45,
        ])
        let tr = try #require(s.tr)
        #expect(tr.size && tr.layout && !tr.colors && tr.changes)
        #expect(tr.ms == 702)
        #expect(WStyle(["tr": ["props": ["layout"]]]).tr?.changes == false)
        let e = try #require(s.enter)
        #expect(e.rotate == -90 && e.blur == 4 && e.delay == 120 && e.ms == 200)
        #expect(e.ease == WEase(x1: 0.2, y1: 0, x2: 0, y2: 1))
        #expect(e.raw(60) < 0 && e.raw(220) == 0.5)
        let x = try #require(s.exit)
        #expect(x.fade == 0 && x.scale == 0.95 && x.y == 8 && x.ms == 150 && x.ease == .easeIn)
        #expect(s.hue == 45)
        // A curve that isn't one, and a name that isn't, are as it'd be without them.
        for bad: JSON in [["bezier": [2, 0, 0, 1]], "wobbly", ["spring": [1]]] {
            #expect(WStyle(["tr": ["ease": bad]]).tr?.ease == .ease)
        }
        // A press over a style keeps its exit and hue where it says none.
        #expect(s.with(WStyle(["opacity": .number(0.5)])).exit == s.exit)
    }

    @Test func keyframesTurnPaintAndDraw() {
        let k = WKey.all(["glow": [
            [0, ["hue": 0, "bg": ["linear": 90, "stops": [[0, "#ff0000"], [1, "#0000ff"]]]]],
            [1, ["hue": 180, "blur": 2, "draw": .number(1.5), "ease": "out", "bg": ["linear": 180, "stops": [[0, "#00ff00"], [1, "#0000ff"]]]]],
        ]])["glow"] ?? []
        #expect(k.count == 2)
        #expect(keyTrack(k, { $0.hue }, own: 0, 0.5, .linear, lerp) == 90)
        #expect(k[1].blur == 2 && k[1].draw == 1 && k[1].ease == .easeOut)
        let ink = { (c: WColor?) -> [Double]? in
            guard case .rgba(let n)? = c else { return nil }
            return [Double((n >> 24) & 0xff) / 255, Double((n >> 16) & 0xff) / 255, Double((n >> 8) & 0xff) / 255, Double(n & 0xff) / 255]
        }
        // A gradient eases to the next one stop by stop.
        guard let a = k[0].bg, let b = k[1].bg, case .linear(let angle, let stops) = mixPaint(a, b, 0.5, ink) else {
            Issue.record("not a gradient")
            return
        }
        #expect(angle == 135 && stops.count == 2)
        // Typed apart from the #expect, which Xcode 26's type checker gives up on otherwise.
        let halfway: [Double] = [128.0 / 255, 128.0 / 255, 0, 1]
        #expect(ink(stops[0].color) == halfway)
        // A colour and a gradient change halfway.
        #expect(mixPaint(.color(.rgba(0xff00_00ff)), a, 0.4, ink) == .color(.rgba(0xff00_00ff)))
        #expect(mixPaint(.color(.rgba(0xff00_00ff)), a, 0.6, ink) == a)
    }

    @Test func playsLoomsOwnAnimations() {
        for name in ["spin", "spin-slow", "pulse", "bounce", "ping", "shimmer", "pop", "float", "wiggle", "shake", "twinkle", "draw"] {
            #expect(WKey.own(name) != nil, "\(name)")
        }
        #expect(WKey.own("jiggle") == nil)
        func at(_ name: String, _ get: (WKey) -> Double?, _ own: Double, _ p: Double) -> Double? {
            keyTrack(WKey.own(name) ?? [], get, own: own, p, .linear, lerp)
        }
        #expect(at("pop", { $0.opacity }, 1, 0) == 0)
        #expect(at("pop", { $0.scale?[0] }, 1, 0.5) == 0.75)
        #expect(at("float", { $0.ty?[0] }, 0, 0.5) == -6)
        #expect(at("wiggle", { $0.rotate }, 0, 0.5) == 3)
        #expect(at("shake", { $0.tx?[0] }, 0, 0.2) == -4)
        #expect(at("shake", { $0.tx?[0] }, 0, 1) == 0)
        #expect(abs((at("twinkle", { $0.opacity }, 1, 0.5) ?? 0) - 0.35) < 1e-9)
        #expect(at("draw", { $0.draw }, 1, 0.25) == 0.25)
        // Through its delay it shows its first frame, or its last when it plays backwards.
        let a = WAnim(["name": "pop", "ms": 400, "delay": 300])
        #expect(a?.phase(100) == 0)
        let back = WAnim(["name": "pop", "ms": 400, "delay": 300, "dir": "reverse"])
        #expect(back?.phase(100) == 1 && back?.phase(400) == 0.75)
    }

    @Test func aChangeEasesFromWhereItWas() throws {
        let tr = try #require(WTr(["props": ["opacity", "transform"], "ms": 100, "ease": "linear", "delay": 20]))
        var from = WStyle(["opacity": 0]), to = WStyle(["opacity": 1])
        from.tf = WTf()
        to.tf = { var t = WTf(); t.rotate = 1980; return t }()
        let ctx = WCtx(theme: WTheme(dark: false, tint: .blue), width: 300, text: WText(fg: .black), ui: WeftUi(), keyframes: [:], files: [:], still: false)
        let t0 = Date.now
        let tw = WTween(from: WSnap(from, ctx), to: WSnap(to, ctx), start: t0, tr: tr)
        #expect(tw.at(t0.addingTimeInterval(0.01), still: false).0 == tw.from)
        let (half, going) = tw.at(t0.addingTimeInterval(0.07), still: false)
        #expect(going && abs(half.opacity - 0.5) < 0.02)
        // A turn of many turns goes all the way round.
        #expect(abs(half.tf.rotate - 990) < 40)
        // With less motion, its transform is where it ends at once, its opacity eases.
        let still = tw.at(t0.addingTimeInterval(0.07), still: true).0
        #expect(still.tf.rotate == 1980 && abs(still.opacity - 0.5) < 0.02)
        #expect(tw.at(t0.addingTimeInterval(0.2), still: false) == (tw.to, false))
        // The view keeps one change for each node, started again when it changes.
        let ui = ctx.ui
        let first = ui.tween("n1", WSnap(from, ctx), tr, still: false)
        #expect(first.start == nil)
        let next = ui.tween("n1", WSnap(to, ctx), tr, still: false)
        #expect(next.start != nil && next.from == WSnap(from, ctx))
        // Widths ease, pixels to pixels.
        let size = WResize(from: [.px(100), .full], to: [.px(200), .px(10)], start: t0, tr: tr)
        let (wh, _) = size.at(t0.addingTimeInterval(0.07), still: false)
        guard case .px(let w)? = wh[0] else {
            Issue.record("not pixels")
            return
        }
        #expect(abs(w - 150) < 0.01 && wh[1] == .px(10))
    }

    @Test func aNodeWithLayoutEasesToItsNewPlace() throws {
        let tr = try #require(WTr(["props": ["layout"], "ms": 100, "ease": "linear"]))
        let t0 = Date.now
        let at = { (ms: Double) in t0.addingTimeInterval(ms / 1000) }
        let f = WFlip()
        // Where it's first laid out, it stays; moved without the tree changing, it jumps.
        #expect(!f.place(CGPoint(x: 0, y: 0), turn: 1, now: at(0), tr: tr, still: false))
        #expect(!f.place(CGPoint(x: 0, y: 10), turn: 1, now: at(5), tr: tr, still: false))
        // Moved 40 down by a change, it shows where it was, then eases there.
        #expect(f.place(CGPoint(x: 0, y: 50), turn: 2, now: at(10), tr: tr, still: false))
        #expect(f.offset(at(10), tr).0.height == -40)
        #expect(abs(f.offset(at(60), tr).0.height + 20) < 0.5)
        // Moved again halfway, it carries on from where it shows.
        #expect(f.place(CGPoint(x: 0, y: 70), turn: 3, now: at(60), tr: tr, still: false))
        #expect(abs(f.offset(at(60), tr).0.height + 40) < 0.5)
        #expect(!f.offset(at(200), tr).1)
        // With less motion, it jumps.
        #expect(!f.place(CGPoint(x: 0, y: 0), turn: 4, now: at(300), tr: tr, still: true))
    }

    @Test func whatLeavesWithAnExitIsDrawnWhereItWas() throws {
        let exit: JSON = ["exit": ["fade": 0]]
        let old = try #require(WNode.read(box("n0", [
            box("kgone", [box("kgone.0", [], s: exit)], s: ["exit": ["fade": 0, "x": 16], "anim": ["name": "spin"], "enter": ["fade": 0]]),
            box("kstays", [], s: exit),
            box("n1", [box("kplain", [])]),
        ])))
        let gone = goneWithExits(old, ["n0", "kstays", "n1"])
        // Only the outermost that leaves with an exit; what's in it goes with it, and one
        // without an exit just goes.
        #expect(gone.map(\.id) == ["kgone"])
        let g = ghostly(gone[0])
        #expect(g.s.exit == nil && g.s.enter == nil && g.s.anim == nil && g.c[0].s.exit == nil)
        // The view starts it leaving where it was last drawn, and drops it once its exit
        // has played, or when it comes back.
        let ui = WeftUi()
        #expect(ui.changed(old, rev: 0) == 1)
        ui.exits["kgone"] = WWas(at: CGRect(x: 4, y: 8, width: 100, height: 20), text: WText(fg: .black), persp: 0)
        let now = try #require(WNode.read(box("n0", [box("kstays", [], s: exit), box("n1", [box("kplain", [])])])))
        #expect(ui.changed(now, rev: 1) == 2)
        #expect(ui.changed(now, rev: 1) == 2)
        let ghost = try #require(ui.leaving.first)
        #expect(ghost.id == "kgone" && ghost.at.minY == 8 && ghost.exit.x == 16)
        #expect(ghost.k(ghost.start.addingTimeInterval(0.075)) != nil)
        #expect(ghost.k(ghost.start.addingTimeInterval(0.2)) == nil)
        #expect(ui.exits["kgone"] == nil)
        _ = ui.changed(old, rev: 2)
        #expect(ui.leaving.isEmpty)
        // As it leaves, it moves as far as its exit says.
        var s = WStyle()
        enteredBy(&s, try #require(WEnter(["x": 10, "y": -8, "rotate": 90, "scale": .number(0.5), "blur": 4])), 0.5)
        #expect(s.tf?.tx[0] == 5 && s.tf?.ty[0] == -4 && s.tf?.rotate == 45 && s.tf?.scale == [0.75, 0.75] && s.blur == 2)
        // One whose exit has played is done with at the next change.
        ui.leaving = [WGhost(node: ghostly(gone[0]), exit: ghost.exit, at: ghost.at, text: ghost.text, persp: 0, start: .now.addingTimeInterval(-1))]
        _ = ui.changed(now, rev: 3)
        #expect(ui.leaving.isEmpty)
    }

    @Test func aStaggerCountsOnlyWhatComesWithIt() throws {
        let enter: JSON = ["enter": ["fade": 0, "stagger": 70]]
        let three = try #require(WNode.read(box("n0", ["ka", "kb", "kc"].map { box($0, [], s: enter) } + [box("n1", [])])))
        let four = try #require(WNode.read(box("n0", ["ka", "kb", "kc", "kd"].map { box($0, [], s: enter) } + [box("n1", [])])))
        // All of it at first: one after another, what doesn't enter not counted.
        let ui = WeftUi()
        _ = ui.changed(three, rev: 0)
        #expect(ui.ranks == ["ka": 0, "kb": 70, "kc": 140])
        // One added after the rest came in comes at once.
        for id in ["ka", "kb", "kc"] { _ = ui.firstSeen(id, entrance: true) }
        _ = ui.changed(four, rev: 1)
        #expect(ui.ranks == ["kd": 0])
    }
}

@MainActor
struct WeftLayoutTests {
    /// Every item `size` big, whatever it's offered.
    private func fixed(_ size: CGSize) -> WMeasure { { _, _, _ in size } }

    private func sized(_ w: Double, grow: Double = 0) -> WItem {
        var it = WItem()
        it.w = .px(w)
        it.h = .px(20)
        it.grow = grow
        return it
    }

    @Test func aRowGrowsItsItemsIntoWhatsLeft() {
        var b = WBox()
        b.row = true
        b.gap = [0, 10]
        let out = WeftFlow.layout(b, [sized(50, grow: 1), sized(50, grow: 1)], width: .exactly(300), height: nil, measure: fixed(CGSize(width: 50, height: 20)))
        #expect(out.frames[0] == CGRect(x: 0, y: 0, width: 145, height: 20))
        #expect(out.frames[1] == CGRect(x: 155, y: 0, width: 145, height: 20))
        #expect(out.size.height == 20)
    }

    @Test func aRowSpreadsItsItemsAndKeepsInsideItsPadding() {
        var b = WBox()
        b.row = true
        b.justify = "between"
        b.pad = [8, 12, 8, 12]
        let out = WeftFlow.layout(b, [sized(40), sized(40), sized(40)], width: .exactly(224), height: nil, measure: fixed(.zero))
        #expect(out.frames.map(\.minX) == [12, 92, 172])
        #expect(out.frames.allSatisfy { $0.minY == 8 })
        #expect(out.size == CGSize(width: 224, height: 36))
    }

    @Test func aRowThatWrapsStartsANewLine() {
        var b = WBox()
        b.row = true
        b.wrap = true
        b.gap = [4, 4]
        let out = WeftFlow.layout(b, [sized(60), sized(60), sized(60)], width: .exactly(130), height: nil, measure: fixed(.zero))
        #expect(out.frames[1].minX == 64)
        #expect(out.frames[2].minX == 0)
        #expect(out.frames[2].minY == 24)
        #expect(out.size.height == 44)
    }

    @Test func aColumnStretchesAndCentres() {
        var b = WBox()
        b.align = "center"
        let out = WeftFlow.layout(b, [sized(40), WItem()], width: .exactly(200), height: nil, measure: fixed(CGSize(width: 30, height: 10)))
        #expect(out.frames[0].minX == 80)
        #expect(out.frames[1].minY == 20)
        #expect(out.frames[1].width == 30)
    }

    @Test func aGridSharesItsColumns() {
        var b = WBox()
        b.mode = .grid
        b.cols = [.fr(1), .fr(1)]
        b.gap = [6, 10]
        let items = (0..<3).map { _ in WItem() }
        let out = WeftFlow.layout(b, items, width: .exactly(210), height: nil, measure: fixed(CGSize(width: 10, height: 20)))
        #expect(out.frames[0] == CGRect(x: 0, y: 0, width: 100, height: 20))
        #expect(out.frames[1] == CGRect(x: 110, y: 0, width: 100, height: 20))
        #expect(out.frames[2] == CGRect(x: 0, y: 26, width: 100, height: 20))
    }

    @Test func aGridsItemsAsWideAsTheirCellsShareItsColumns() {
        // The collage's grid: three columns of square pictures, each `w-full`.
        var b = WBox()
        b.mode = .grid
        b.cols = [.fr(1), .fr(1), .fr(1)]
        b.gap = [4, 4]
        var cell = WItem()
        cell.w = .full
        cell.aspect = 1
        let out = WeftFlow.layout(b, Array(repeating: cell, count: 4), width: .exactly(308), height: nil, measure: fixed(.zero))
        #expect(out.frames.map(\.width) == [100, 100, 100, 100])
        #expect(out.frames.map(\.minX) == [0, 104, 208, 0])
        #expect(out.frames[3].minY == 104)
        #expect(out.size == CGSize(width: 308, height: 204))
    }

    @Test func aGridItemSpansColumns() {
        var b = WBox()
        b.mode = .grid
        b.cols = [.px(50), .fr(1), .fr(1)]
        var wide = WItem()
        wide.col = [0, 2]
        let out = WeftFlow.layout(b, [WItem(), wide], width: .exactly(250), height: nil, measure: fixed(CGSize(width: 10, height: 20)))
        #expect(out.frames[0].width == 50)
        #expect(out.frames[1] == CGRect(x: 50, y: 0, width: 200, height: 20))
    }

    @Test func aTableThatScrollsKeepsItsColumnsLeastWidths() throws {
        let rows: JSON = [["cells": [["c": []], ["c": []]]]]
        let wide = try #require(WeftView(view(box("n0", [["t": "table", "id": "t0", "cols": 2, "rows": rows, "mins": [110, 88], "scroll": "x"]]))))
        if case .table(_, _, _, let mins, _) = wide.tree.c[0].kind { #expect(mins == [110, 88]) } else { Issue.record("not a table") }
        // Without `scroll`, as an older instance sends it, its columns are even.
        let even = try #require(WeftView(view(box("n0", [["t": "table", "id": "t0", "cols": 2, "rows": rows, "mins": [110, 88]]]))))
        if case .table(_, _, _, let mins, _) = even.tree.c[0].kind { #expect(mins.isEmpty) } else { Issue.record("not a table") }
        // Given less than they add up to, the columns keep their least widths.
        var b = WBox()
        b.mode = .grid
        b.cols = [.minmax(110, .fr(1)), .minmax(88, .fr(1))]
        let out = WeftFlow.layout(b, [WItem(), WItem()], width: .exactly(150), height: nil, measure: fixed(CGSize(width: 10, height: 20)))
        #expect(out.frames.map(\.width) == [110, 88])
        #expect(out.frames[1].minX == 110)
    }

    @Test func lengthsResolveAgainstTheirBox() {
        #expect(WLen.pct(0.25).resolve(400) == 100)
        #expect(WLen.full.resolve(320) == 320)
        #expect(WLen.px(12).resolve(nil) == 12)
        #expect(WLen.fit.resolve(100) == nil)
        #expect(WeftFlow.clamp(500, 0, 300) == 300)
        #expect(WeftFlow.clamp(10, 40, nil) == 40)
    }
}

@MainActor
struct WeftModelTests {
    private func opened() -> Model {
        let m = caughtUp()
        m.select("a_1")
        return m
    }

    @Test func aViewBlockIsDrawnAndOneThatCantBeSaysSo() throws {
        let m = opened()
        came(m, [reply("m_1", view(box("n0", [words("n1", "Hi")])))])
        let b = try #require(m.shown.first?.blocks.first)
        #expect(b.kind == "view")
        #expect(b.view?.title == "Sales")
        let ps = parts(try #require(m.shown.first), tools: [])
        #expect(ps.count == 1)
        came(m, [reply("m_2", ["id": "view_2", "title": "Broken"])])
        #expect(m.shown.first?.blocks.first?.view == nil)
        #expect(parts(try #require(m.shown.first), tools: []).count == 1)
    }

    @Test func aViewsPicturesAreFetchedWhole() throws {
        let m = opened()
        // An X post's avatar, kept as the person's file, twice; one still by its address
        // isn't theirs yet.
        let avatar: JSON = ["t": "img", "id": "n1", "file": "ab12", "fit": "cover", "s": ["w": 40, "h": 40, "r": [9999, 9999, 9999, 9999]]]
        let waiting: JSON = ["t": "img", "id": "n2", "url": "https://pbs.twimg.com/a.jpg"]
        came(m, [reply("m_1", view(box("n0", [avatar, waiting, avatar])))])
        #expect(m.shown.first?.blocks.first?.view?.pictures == ["ab12", "ab12"])
        let gets = m.fetches().filter { $0["t"] == "file.get" }
        #expect(gets.filter { $0["file"] == "ab12" }.count == 1)
        #expect(gets.first { $0["file"] == "ab12" }?["thumb"] == .null)
        #expect(!m.fetches().contains { $0["t"] == "file.get" && $0["file"] == "ab12" })
        // One that can't be had shows a picture icon two fifths of its box, 12 to 24.
        #expect(WPicture.icon(40) == 16)
        #expect(WPicture.icon(120) == 24)
        #expect(WPicture.icon(20) == 12)
    }

    @Test func pressesGoAsTheirCommands() throws {
        let m = opened()
        let action = try #require(m.viewAct(message: "m_1", view: "view_1", WAct(action: "agent", value: ["ask": "why"])))
        #expect(action["name"] == "view.action")
        #expect(action["args"] == ["message": "m_1", "view": "view_1", "action": "agent", "value": ["ask": "why"]])
        let event = try #require(m.viewAct(message: "m_1", view: "view_1", .event("n4", "h2", 3)))
        #expect(event["name"] == "view.event")
        #expect(event["args"] == ["message": "m_1", "view": "view_1", "node": "n4", "handler": "h2", "value": 3])
        let said = try #require(m.viewAct(message: "m_1", view: "view_1", WAct(action: "reply", value: "From: Oslo")))
        #expect(said["t"] == "send")
        #expect(said["agent"] == "a_1")
        #expect(said["text"] == "From: Oslo")
        #expect(m.viewAct(message: "m_1", view: "view_1", WAct(action: "open", value: "https://loom.rip")) == nil)
        // What a handler heard goes with the theme it's drawn in, for an export.
        let dark = try #require(m.viewAct(message: "m_1", view: "view_1", .event("n4", "h2", 3), scheme: "dark"))
        #expect(dark["args"]["scheme"] == "dark")
        // A kept field's new value, and an answer to an ask to read a host.
        let kept = try #require(m.viewAct(message: "m_1", view: "view_1", .keep("boots", true)))
        #expect(kept["name"] == "view.keep")
        #expect(kept["args"] == ["message": "m_1", "view": "view_1", "name": "boots", "value": true])
        let allowed = m.viewAllow(message: "m_1", view: "view_1", host: "api.example.com", allow: false)
        #expect(allowed["name"] == "view.allow")
        #expect(allowed["args"] == ["message": "m_1", "view": "view_1", "host": "api.example.com", "allow": false])
    }

    @Test func datesChoicesAndATablesCellsRead() throws {
        let stay: JSON = ["t": "input", "id": "n2", "kind": "date", "range": true, "name": "Stay", "min": "2026-12-03", "value": ["from": "2026-12-19", "to": "2026-12-22"]]
        let options: JSON = [["value": "Yes", "label": "Yes"], ["value": "No", "label": "No"]]
        let coming: JSON = ["t": "select", "id": "n3", "style": "radio", "name": "Coming", "value": "No", "options": options]
        let food: JSON = ["t": "select", "id": "n4", "style": "checks", "name": "Food", "value": ["Yes"], "options": options]
        let form: JSON = ["t": "box", "id": "n1", "form": ["action": "reply"], "c": [stay, coming, food]]
        let qty: JSON = ["t": "input", "id": "n9", "kind": "number", "value": 2, "edit": ["row": 4, "field": "qty"]]
        let gone: JSON = ["t": "box", "id": "n10", "press": ["action": "rows", "value": ["table": "groceries", "where": ["id": 4], "delete": true]], "edit": ["row": 4, "delete": true]]
        let table: JSON = ["t": "table", "id": "t0", "cols": 2, "edit": ["table": "groceries", "add": true, "delete": true], "rows": [["cells": [["c": [qty]], ["c": [gone]]]]]]
        let v = try #require(WeftView(view(box("n0", [form, table]))))
        guard case .box(_, _, let f?) = v.tree.c[0].kind else { Issue.record("not a form"); return }
        #expect(f.fields.map(\.start) == [["from": "2026-12-19", "to": "2026-12-22"], "No", ["Yes"]])
        guard case .input(let i) = v.tree.c[0].c[0].kind else { Issue.record("not an input"); return }
        #expect(i.span && i.least == "2026-12-03" && i.from == "2026-12-19" && i.to == "2026-12-22")
        guard case .table(_, let rows, _, _, let edit) = v.tree.c[1].kind else { Issue.record("not a table"); return }
        #expect(edit == WTableEdit(handler: nil))
        let cell = try #require(rows.first?.cells.first?.c.first)
        #expect(cell.edit?.row == 4 && cell.edit?.field == "qty" && cell.edit?.delete == false)
        #expect(rows.first?.cells.last?.c.first?.edit?.delete == true)
    }

    @Test func aFormThatRepliesSaysListsAndRanges() {
        #expect(replyLines([("Food", ["Vegetarian", "Nut allergy"]), ("Stay", ["from": "2026-12-19", "to": "2026-12-22"])]) == "Food: Vegetarian, Nut allergy\nStay: 2026-12-19 – 2026-12-22")
    }

    @Test func aRefusedFormSaysWhichFieldsUntilTheyChange() throws {
        let m = opened()
        m.viewInvalid(["t": "view.invalid", "message": "m_1", "view": "view_1", "node": "n1", "errors": ["n5": "Fill this in"]])
        let r = try #require(m.weft.invalid[WeftState.key("m_1", "view_1")])
        #expect(r.errors == ["n5": "Fill this in"])
        let ui = WeftUi()
        ui.refusal(r)
        #expect(ui.errors["n5"] == "Fill this in")
        ui.typed("n5", text: "Ingrid", kind: "text", handler: nil, filter: nil)
        #expect(ui.errors["n5"] == nil)
        // The same refusal again changes nothing; a new one shows.
        ui.refusal(r)
        #expect(ui.errors.isEmpty)
        m.viewInvalid(["t": "view.invalid", "app": "app_1", "node": "n1", "errors": ["n8": "Not a phone number"]])
        #expect(m.weft.invalid["app app_1"]?.errors == ["n8": "Not a phone number"])
    }

    @Test func aCellsChangeGoesAsTheTablesRows() throws {
        let m = opened()
        let rows = try #require(m.viewAct(message: "m_1", view: "view_1", WAct(action: "rows", value: 3, node: "n9")))
        #expect(rows["name"] == "view.action")
        #expect(rows["args"] == ["message": "m_1", "view": "view_1", "action": "rows", "value": 3, "node": "n9"])
    }

    @Test func datesAreWrittenAsISOAndKeepTheirSteps() throws {
        let day = try #require(WeftDates.date("date", "2026-12-19"))
        #expect(WeftDates.iso("date", day) == "2026-12-19")
        #expect(WeftDates.date("date", "2026-02-30") == nil)
        #expect(WeftDates.date("time", "24:00") == nil)
        #expect(WeftDates.iso("month", try #require(WeftDates.date("month", "2026-12"))) == "2026-12")
        let at = try #require(WeftDates.date("datetime", "2026-12-19T15:31"))
        #expect(WeftDates.iso("datetime", WeftDates.snapped("datetime", at, step: 900, least: "")) == "2026-12-19T15:30")
        let fourth = try #require(WeftDates.date("date", "2026-12-06"))
        #expect(WeftDates.iso("date", WeftDates.snapped("date", fourth, step: 7, least: "2026-12-01")) == "2026-12-08")
        let bounds = WeftDates.bounds("month", "2026-11", "2026-12")
        #expect(WeftDates.iso("date", bounds.upperBound) == "2026-12-31")
    }

    @Test func aScriptsCopyAndOpenComeHere() {
        let m = opened()
        // Words go on the clipboard at once.
        m.take(["t": "view.copy", "message": "m_1", "view": "v", "text": "#e11d48"])
        #expect(m.toCopy == [.text("#e11d48")])
        // A picture once its file is fetched.
        m.pending = []
        m.take(["t": "view.copy", "message": "m_1", "view": "v", "file": "aa", "name": "art.png", "mime": "image/png"])
        let get = m.pending.last
        #expect(get?["t"] == "file.get")
        #expect(get?["file"] == "aa")
        #expect(m.toCopy.count == 1)
        m.take(["t": "core.file", "id": get?["id"] ?? .null, "path": "/tmp/art.png"])
        #expect(m.toCopy == [.text("#e11d48"), .picture("/tmp/art.png")])
        // An address opens in the browser; anything else doesn't.
        m.take(["t": "view.open", "message": "m_1", "view": "v", "url": "file:///tmp/x"])
        #expect(m.toBrowse == nil)
        m.take(["t": "view.open", "message": "m_1", "view": "v", "url": "https://example.com/art"])
        #expect(m.toBrowse == URL(string: "https://example.com/art"))
    }

    @Test func aViewsMenuCopiesAndSavesItsPicture() {
        let m = opened()
        #expect(ViewItem.items(WeftView(["id": "v", "title": "Art", "tree": ["t": "box", "id": "n0"]])!) == [.copyPicture, .savePicture, .saveApp])
        // Copy as picture: view.export, then the file, then the clipboard.
        let copy = m.exportView(message: "m_1", view: "v", scheme: "dark", .copy)
        #expect(copy["name"] == "view.export")
        #expect(copy["args"] == ["message": "m_1", "view": "v", "format": "png", "scheme": "dark"])
        m.pending = []
        m.take(["t": "result", "id": copy["id"], "ok": true, "value": ["file": "bb", "name": "Art.png", "width": 800, "height": 400]])
        let get = m.pending.last
        #expect(get?["file"] == "bb")
        m.take(["t": "core.file", "id": get?["id"] ?? .null, "path": "/tmp/Art.png"])
        #expect(m.toCopy == [.picture("/tmp/Art.png")])
        // Save as picture…: offered to Files once it's here, by its name.
        let save = m.exportView(message: "m_1", view: "v", scheme: "light", .save)
        m.pending = []
        m.take(["t": "result", "id": save["id"], "ok": true, "value": ["file": "bb", "name": "Art.png"]])
        #expect(m.pending.isEmpty)
        #expect(m.toSave == SavedPicture(path: "/tmp/Art.png", name: "Art.png"))
        // Refused: why.
        let refused = m.exportView(message: "m_1", view: "v", scheme: "light", .copy)
        m.take(["t": "result", "id": refused["id"], "ok": false, "error": ["code": "export", "message": "the browser didn't start"]])
        #expect(m.notice == "The picture couldn't be made: the browser didn't start")
    }

    @Test func aViewSaysWhatItKeepsAndWhatItsDataFromOutsideWaitsOn() throws {
        let v: JSON = ["id": "rates", "v": 1, "title": "Rates", "width": "fill", "rev": 0, "outside": true, "keep": true,
                       "asks": [["data": "rates", "host": "api.example.com", "every": 300, "often": "every 5 min"]],
                       "tree": box("n0", [["t": "toggle", "id": "n1", "name": "boots", "keep": "boots", "value": true], ["t": "input", "id": "n2", "name": "note"]])]
        let w = try #require(WeftView(v))
        #expect(w.outside && !w.logic)
        #expect(w.asks == [WAsk(data: "rates", host: "api.example.com", often: "every 5 min")])
        #expect(w.tree.c[0].keep == "boots")
        #expect(w.tree.c[1].keep == nil)
        // A change says what it waits on now; one that doesn't say keeps what it had.
        #expect(try #require(w.changed(["rev": 1, "asks": []])).asks.isEmpty)
        #expect(try #require(w.changed(["rev": 1])).asks.count == 1)
    }

    @Test func aToggleAndACheckBoxCarryTheirWords() throws {
        let v: JSON = ["id": "pick", "v": 1, "title": "Pick", "width": "fill", "rev": 0,
                       "tree": box("n0", [["t": "toggle", "id": "n1", "name": "LOO-799", "value": false, "runs": [["text": "LOO-799 · Print why a step failed"]]],
                                          ["t": "input", "id": "n2", "kind": "checkbox", "name": "pr", "value": true, "runs": [["text": "Open a pull request"]]]])]
        let w = try #require(WeftView(v))
        guard case .toggle(_, _, let words) = w.tree.c[0].kind else { Issue.record("not a toggle"); return }
        #expect(words.map(\.text) == ["LOO-799 · Print why a step failed"])
        guard case .input(let check) = w.tree.c[1].kind else { Issue.record("not an input"); return }
        #expect(check.kind == "checkbox" && check.runs.map(\.text) == ["Open a pull request"])
    }

    @Test func aSortCyclesAndAFilterClears() {
        #expect(WeftPicked.nextSort(nil, "total") == "total")
        #expect(WeftPicked.nextSort("total", "total") == "-total")
        #expect(WeftPicked.nextSort("-total", "total") == nil)
        #expect(WeftPicked.nextSort("-day", "total") == "total")
        var p = WeftPicked()
        let first = p.pick("filter", ["filter": "sales.region", "value": "EU"])
        let same = p.pick("filter", ["filter": "sales.region", "value": "EU"])
        #expect(first)
        #expect(!same)
        #expect(p.filter("sales.region") == "EU")
        let cleared = p.pick("filter", ["filter": "sales.region", "value": ""])
        #expect(cleared)
        #expect(p.isEmpty)
    }

    @Test func aPickAsksForTheViewsTreeAndDrawsIt() throws {
        let m = opened()
        let own = box("n0", [words("n1", "All rows")])
        came(m, [reply("m_1", view(own))])
        let ask = try #require(m.viewAct(message: "m_1", view: "view_1", .filter("sales.region", "EU")))
        #expect(ask["name"] == "view.filter")
        #expect(ask["args"] == ["message": "m_1", "view": "view_1", "filters": ["sales.region": "EU"], "sort": [:]])
        let v = try #require(m.shown.first?.blocks.first?.view)
        #expect(m.weftShown("m_1", v).view.tree.words == "All rows")
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": ["tree": box("n0", [words("n1", "EU rows")])]])
        let (drawn, picked, _) = m.weftShown("m_1", v)
        #expect(drawn.tree.words == "EU rows")
        #expect(picked?.filter("sales.region") == "EU")
        // An older ask's answer, come after, is left.
        let again = try #require(m.viewAct(message: "m_1", view: "view_1", .sort("n5", "total")))
        let later = try #require(m.viewAct(message: "m_1", view: "view_1", .sort("n5", "total")))
        m.take(["t": "result", "id": later["id"], "ok": true, "value": ["tree": box("n0", [words("n1", "Newest")])]])
        m.take(["t": "result", "id": again["id"], "ok": true, "value": ["tree": box("n0", [words("n1", "Older")])]])
        #expect(m.weftShown("m_1", v).view.tree.words == "Newest")
        // Nothing picked any more: the view's own tree, and nothing asked.
        #expect(m.viewAct(message: "m_1", view: "view_1", .filter("sales.region", .null)) != nil)
        #expect(m.viewAct(message: "m_1", view: "view_1", .sort("n5", "total")) == nil)
        #expect(m.weftShown("m_1", v).view.tree.words == "All rows")
    }

    @Test func aViewChangedUnderItsPicksIsAskedForAgain() throws {
        let m = opened()
        came(m, [reply("m_1", view(box("n0", [words("n1", "One")])))])
        _ = m.viewAct(message: "m_1", view: "view_1", .filter("sales.region", "EU"))
        #expect(m.weftSettle().isEmpty)
        m.take(["t": "event", "kind": "view.changed", "seq": 3, "message": "m_1", "view": "view_1", "rev": 1, "tree": box("n0", [words("n1", "Two")])])
        let again = m.weftSettle()
        #expect(again.count == 1)
        #expect(again.first?["name"] == "view.filter")
    }

    @Test func viewChangedTakesItsTreeOrItsOps() throws {
        let m = opened()
        came(m, [reply("m_1", view(box("n0", [words("n1", "Before"), words("n2", "Kept")]), rev: 2, logic: true))])
        m.take(["t": "event", "kind": "view.changed", "seq": 3, "message": "m_1", "view": "view_1", "rev": 3, "tree": box("n0", [words("n1", "After"), words("n2", "Kept")])])
        #expect(m.shown.first?.blocks.first?.view?.tree.words.contains("After") == true)
        #expect(m.shown.first?.blocks.first?.view?.rev == 3)
        // As ops, once it's long.
        m.take(["t": "event", "kind": "view.changed", "seq": 4, "message": "m_1", "view": "view_1", "rev": 4,
                "ops": [["op": "runs", "id": "n1", "runs": [["text": "Third"]]], ["op": "style", "id": "n2", "s": ["weight": 600]]]])
        let v = try #require(m.shown.first?.blocks.first?.view)
        #expect(v.tree.words.contains("Third"))
        #expect(v.tree.c[1].s.weight == 600)
        // An older one is left.
        m.take(["t": "event", "kind": "view.changed", "seq": 5, "message": "m_1", "view": "view_1", "rev": 1, "tree": box("n0", [words("n1", "Old")])])
        #expect(m.shown.first?.blocks.first?.view?.tree.words.contains("Third") == true)
        // Its logic stopped: it says why under its last tree.
        m.take(["t": "event", "kind": "view.changed", "seq": 6, "message": "m_1", "view": "view_1", "rev": 5, "stopped": "it took too long"])
        #expect(m.shown.first?.blocks.first?.view?.stopped == "it took too long")
        // Read again from a cache that hasn't caught up, it keeps its newest self.
        came(m, [reply("m_1", view(box("n0", [words("n1", "Before")]), rev: 2, logic: true))])
        #expect(m.shown.first?.blocks.first?.view?.rev == 5)
    }

    @Test func aFrameChangesTheViewFromTheTreeItHas() throws {
        let m = opened()
        let drawing: JSON = ["t": "draw", "id": "n2", "vb": [0, 0, 10, 10], "ops": []]
        came(m, [reply("m_1", view(box("n0", [words("n1", "1"), drawing]), rev: 2, logic: true))])
        m.take(["t": "view.frame", "message": "m_1", "view": "view_1", "rev": 3, "base": 2,
                "ops": [["op": "runs", "id": "n1", "runs": [["text": "2"]]],
                        ["op": "draw", "id": "n2", "ops": [["op": "path", "d": [["M", 1, 1], ["L", 2, 2]], "stroke": "@ink"]]]]])
        let v = try #require(m.shown.first?.blocks.first?.view)
        #expect(v.rev == 3)
        #expect(v.tree.words.contains("2"))
        guard case .draw(let d) = v.tree.c[1].kind else { Issue.record("not a drawing"); return }
        #expect(d.ops.count == 1)
        // Changes to a tree it doesn't have are left for the next whole one.
        m.take(["t": "view.frame", "message": "m_1", "view": "view_1", "rev": 5, "base": 4,
                "ops": [["op": "runs", "id": "n1", "runs": [["text": "9"]]]]])
        #expect(m.shown.first?.blocks.first?.view?.rev == 3)
        m.take(["t": "view.frame", "message": "m_1", "view": "view_1", "rev": 6, "tree": box("n0", [words("n1", "6")])])
        #expect(m.shown.first?.blocks.first?.view?.tree.words == "6")
    }

    @Test func aViewInAReplyBeingWrittenTakesItsPlace() throws {
        let m = opened()
        m.take(["t": "view", "message": "m_9", "block": 1, "view": view(box("n0", [words("n1", "Live")]))])
        #expect(m.live["m_9"]?.count == 2)
        #expect(m.live["m_9"]?[1].view?.tree.words == "Live")
    }

    @Test func theInstanceHearsWhichViewsAreOnScreen() throws {
        let m = opened()
        _ = m.weftOnScreen("m_1", "view_1", true)
        let watch = try #require(m.watchFrame())
        #expect(watch["name"] == "view.watch")
        #expect(watch["args"] == ["views": [["message": "m_1", "view": "view_1"]]])
        #expect(m.watchFrame() == nil)
        _ = m.weftOnScreen("m_1", "view_1", false)
        #expect(m.watchFrame()?["args"] == ["views": []])
        // After a reconnect it's told again.
        _ = m.weftOnScreen("m_1", "view_1", true)
        _ = m.watchFrame()
        m.take(["t": "core.conn", "state": "connecting"])
        #expect(m.watchFrame() == nil)
        m.take(["t": "core.conn", "state": "live"])
        m.take(["t": "synced", "seq": 9])
        #expect(m.pending.contains { $0["name"] == "view.watch" })
    }
}

struct WeftPaceTests {
    @Test func typingGoesAtMostEvery50ms() {
        let t0 = Date(timeIntervalSince1970: 1000)
        var t = WThrottle()
        #expect(t.push("a", t0) == .send("a"))
        guard case .wait(let after) = t.push("ab", t0.addingTimeInterval(0.01)) else {
            Issue.record("didn't wait")
            return
        }
        #expect(abs(after - 0.04) < 0.000_001)
        #expect(t.push("abc", t0.addingTimeInterval(0.02)) == .held)
        #expect(t.due(t0.addingTimeInterval(0.05)) == "abc")
        #expect(t.push("abcd", t0.addingTimeInterval(0.2)) == .send("abcd"))
    }

    @Test func aFieldFollowsItsTreeUnlessThePersonIsInIt() {
        let now = Date(timeIntervalSince1970: 1000)
        #expect(WFollow.of(seen: nil, tree: "1", focused: false, sent: nil, now: now) == .take)
        #expect(WFollow.of(seen: "1", tree: "1", focused: false, sent: nil, now: now) == .same)
        #expect(WFollow.of(seen: "1", tree: "2", focused: true, sent: nil, now: now) == .hold)
        #expect(WFollow.of(seen: "1", tree: "2", focused: false, sent: ("3", now.addingTimeInterval(-0.5)), now: now) == .hold)
        #expect(WFollow.of(seen: "1", tree: "2", focused: false, sent: ("3", now.addingTimeInterval(-2)), now: now) == .take)
    }

    @Test func anAnswerForTheViewsOlderSelfShowsAMoment() {
        let now = Date(timeIntervalSince1970: 1000)
        var k = WeftKept()
        k.answer = (["t": "box"], 1, 1)
        k.asked = (2, now)
        #expect(k.shown(rev: 1, now: now).tree != nil)
        let (tree, until) = k.shown(rev: 2, now: now.addingTimeInterval(0.1))
        #expect(tree != nil)
        #expect(until == now.addingTimeInterval(WeftPace.keep))
        #expect(k.shown(rev: 2, now: now.addingTimeInterval(0.4)).tree == nil)
    }
}

/// Input, a view's theme and particles (docs/weft-ir.md, "Input" and "Particles"), as the
/// desktop and the web read them.
@MainActor
struct WeftInputTests {
    @Test func pointerAndKeyHandlersReadAsTheyCame() throws {
        let tree = box("n0", [["t": "draw", "id": "n1", "vb": [0, 0, 262, 238], "ops": [], "ptr": ["down": "h1", "move": "h1"], "keys": ["down": "h2"]]])
        let v = try #require(WeftView(view(tree)))
        let n = v.tree.c[0]
        #expect(n.ptr?.down == "h1")
        #expect(n.ptr?.move == "h1")
        #expect(n.ptr?.holds == true)
        #expect(n.ptr?.hover == nil)
        #expect(n.keys?.down == "h2")
        #expect(v.tree.ptr == nil)
    }

    @Test func aTouchOnADrawingIsInItsViewBox() throws {
        let tree = box("n0", [["t": "draw", "id": "n1", "vb": [0, 0, 262, 238], "ops": []]])
        let v = try #require(WeftView(view(tree)))
        guard case .draw(let d) = v.tree.c[0].kind else { Issue.record("not a drawing"); return }
        let at = WeftInput.local(CGPoint(x: 48, y: 96), CGSize(width: 524, height: 476), drawing: d)
        #expect(at.0 == 24 && at.1 == 48)
        #expect(WeftInput.local(CGPoint(x: 10.333, y: 4), CGSize(width: 100, height: 100), drawing: nil) == (10.33, 4))
    }

    @Test func aHoverStaysQuietWhileAPressIsHeld() {
        let ui = WeftUi()
        var sent: [WAct] = []
        ui.act = { sent.append($0) }
        // An iPad's trackpad drag that leaves the node: neither its moves nor its leaving go.
        ui.press(true)
        ui.hover("n1", "h1", WeftInput.pointer((1, 2), id: 1, kind: "mouse", pressed: false, mods: []))
        ui.hover("n1", "h1", nil)
        #expect(sent.isEmpty)
        ui.press(false)
        ui.hover("n1", "h1", nil)
        #expect(sent == [WAct.event("n1", "h1", .null)])
        // Let go more often than pressed, it's still heard.
        ui.press(false)
        #expect(ui.pressing == 0)
    }

    @Test func xWordsThatWouldTouchAreSkipped() {
        // Eight days' words along a plot `w` wide, the first from its left and the last
        // to its right, the rest about their ticks.
        func days(_ w: Double) -> [(from: Double, to: Double)] {
            [27.0, 27, 27, 34, 34, 34, 34, 34].enumerated().map { i, width in
                let at = w * Double(i) / 7
                let anchor = i == 0 ? 0 : i == 7 ? 1 : 0.5
                return (from: at - width * anchor, to: at - width * anchor + width)
            }
        }
        // A phone's chart: "21 Nov" would run into "24 Nov" (LOO-734).
        #expect(WPlot.xWordsShown(days(270)) == [0, 2, 4, 7])
        // A wide one: all eight fit.
        #expect(WPlot.xWordsShown(days(600)) == Array(0..<8))
        // So narrow that the first and last don't clear each other: the last alone.
        #expect(WPlot.xWordsShown(days(40)) == [7])
        #expect(WPlot.xWordsShown([(from: 0, to: 30)]) == [0])
        #expect(WPlot.xWordsShown([]).isEmpty)
    }

    @Test func anHbarTipNeverCoversItsRow() {
        func covers(_ at: (Double, Double), _ w: Double, _ h: Double, _ r: WPlot.Row) -> Bool {
            at.1 < r.bottom && at.1 + h > r.top && at.0 < r.end && at.0 + w > r.start
        }
        // The phone's narrow chart: the bottom row's tip goes over it, the top row's under it.
        let bottom = WPlot.Row(top: 158, bottom: 190, start: 120, end: 150)
        let low = WPlot.tipAcross(bottom, 150, 48, 300, 220, 180)
        #expect(low.1 == 104)
        #expect(!covers(low, 150, 48, bottom))
        let top = WPlot.Row(top: 20, bottom: 52, start: 120, end: 290)
        let high = WPlot.tipAcross(top, 150, 48, 300, 220, 180)
        #expect(high.1 == 58)
        #expect(!covers(high, 150, 48, top))
        // One tall row: beside its bars' end.
        let only = WPlot.Row(top: 10, bottom: 60, start: 40, end: 90)
        let beside = WPlot.tipAcross(only, 150, 48, 300, 70, 180)
        #expect(beside.0 == 100)
        #expect(!covers(beside, 150, 48, only))
    }

    @Test func valuesAreNamedAsTheWebsAre() {
        let p = WeftInput.pointer((3, 4), id: 2, kind: "touch", pressed: true, mods: [.shift])
        #expect(p["id"] == 2)
        #expect(p["kind"] == "touch")
        #expect(p["buttons"] == 1)
        #expect(p["shift"] == true)
        #expect(WeftInput.names(.leftArrow, "") == ("ArrowLeft", "ArrowLeft"))
        #expect(WeftInput.names(KeyEquivalent("a"), "A") == ("A", "KeyA"))
        #expect(WeftInput.names(.space, " ") == (" ", "Space"))
    }

    @Test func aViewKeepsItsOwnTheme() throws {
        #expect(WeftView(view(box("n0", [])))?.dark == nil)
        guard case .object(var o) = view(box("n0", [])) else { Issue.record("not an object"); return }
        o["scheme"] = "light"
        #expect(WeftView(.object(o))?.dark == false)
    }

    @Test func aBurstComesWhenBurstChangesAndFalls() {
        let e = WEmit(["count": 50, "gravity": 1000, "life": [.number(0.5), .number(0.5)], "shape": ["rect", "blob"]])
        #expect(e.shape == [WEmit.Shape.rect])
        #expect(e.colors == [WColor.token("accent", 1)])
        let s = WParticles("n3")
        s.saw("0")
        #expect(!s.due)
        s.saw("1")
        #expect(s.due)
        let t = Date(timeIntervalSince1970: 0)
        #expect(s.frame(t, e, 200, 100, spill: 0, others: 0, still: false))
        #expect(s.parts.count == 50)
        var at = t
        for _ in 0..<20 {
            at = at.addingTimeInterval(0.05)
            _ = s.frame(at, e, 200, 100, spill: 0, others: 0, still: false)
        }
        #expect(s.parts.isEmpty)
    }

    @Test func aViewHoldsTwoThousandAtMostAndNothingMovesHeldStill() {
        let e = WEmit(["count": 2000])
        let s = WParticles("n1")
        s.due = true
        _ = s.frame(.now, e, 100, 100, spill: 0, others: 1500, still: false)
        #expect(s.parts.count == 500)
        let snow = WEmit(["rate": 24, "life": [6, 8], "angle": [80, 100], "speed": [45, 110]])
        let still = WParticles("n2")
        still.due = true
        #expect(!still.frame(.now, snow, 380, 240, spill: 0, others: 0, still: true))
        #expect(!still.parts.isEmpty)
        #expect(!still.due)
    }
}

@MainActor
struct WeftDragTests {
    private func ctx() -> WCtx {
        WCtx(theme: WTheme(dark: false, tint: .blue), width: 300, text: WText(fg: .black), ui: WeftUi(), keyframes: [:], files: [:], picked: nil, still: true)
    }

    @Test func readsWhatDraggingDoes() throws {
        let row: JSON = ["t": "box", "id": "k1", "drag": ["group": "card", "value": ["id": 4]]]
        let tree = box("n0", [
            ["t": "box", "id": "n1", "sort": ["on": "h0", "keys": ["a", "b"]], "c": [row]],
            ["t": "box", "id": "n2", "sort": ["write": ["table": "tasks", "field": "order"], "rows": [1, 2]]],
            ["t": "box", "id": "n3", "drop": ["group": "card", "press": ["action": "rows", "value": ["where": ["id": "{drag.id}"]]]]],
            ["t": "box", "id": "n4", "drop": ["group": "card", "on": "h1"]],
        ])
        let v = try #require(WeftView(view(tree)))
        let c = v.tree.c
        #expect(c[0].sort == .handler("h0"))
        #expect(c[0].c[0].drag == "card")
        #expect(c[1].sort == .rows)
        // A drop of a group takes what's dragged, not files.
        #expect(c[2].drop == nil)
        #expect(c[2].takes?.act("n3", dragged: "k1") == WAct(action: "rows", value: ["drag": "k1"], node: "n3"))
        #expect(c[3].takes?.act("n4", dragged: "k1") == .event("n4", "h1", ["drag": "k1"]))
        #expect(c[0].sort?.act("n1", from: 0, to: 2) == .event("n1", "h0", ["from": 0, "to": 2]))
        #expect(c[1].sort?.act("n2", from: 2, to: 0) == WAct(action: "rows", value: ["from": 2, "to": 0], node: "n2"))
    }

    @Test func aLiftedRowLeavesAGapWhereItWouldGo() {
        // Four rows 40 high with 4 between them; the first lifted and moved down past two.
        let rects = (0..<4).map { CGRect(x: 0, y: Double($0) * 44, width: 200, height: 40) }
        var l = WLift(id: "r0", copy: WNode.read(box("r0", []))!, ctx: ctx(), frame: rects[0])
        l.box = "list"
        l.sort = .handler("h0")
        l.kids = ["r0", "r1", "r2", "r3"]
        l.rects = rects
        l.step = 44
        #expect(l.place(CGSize(width: 0, height: 10)) == 0)
        l.to = l.place(CGSize(width: 0, height: 95))
        #expect(l.to == 2)
        #expect(l.shift(1) == CGSize(width: 0, height: -44))
        #expect(l.shift(2) == CGSize(width: 0, height: -44))
        #expect(l.shift(3) == .zero)
        #expect(l.slot == CGSize(width: 0, height: 88))
        // Back up from the last.
        l.from = 3
        l.frame = rects[3]
        l.to = l.place(CGSize(width: 0, height: -100))
        #expect(l.to == 1)
        #expect(l.shift(1) == CGSize(width: 0, height: 44))
        #expect(l.shift(0) == .zero)
        #expect(l.slot == CGSize(width: 0, height: -88))
    }

    @Test func aLetGoShowsItsNewOrderUntilATreeComes() throws {
        let ui = WeftUi()
        let list = try #require(WNode.read(["t": "box", "id": "list", "sort": ["on": "h0"], "c": [box("a", []), box("b", []), box("c", [])]]))
        ui.held = ("list", ["c", "a", "b"], ui.turn, .now)
        #expect(ui.order(list, list.c).map(\.id) == ["c", "a", "b"])
        ui.turn += 1
        #expect(ui.order(list, list.c).map(\.id) == ["a", "b", "c"])
    }
}

/// Item 1 a text `most` wide on one line, `least` at its widest word, `line` a line tall
/// at any width it's given; item 0 18 square, as a check box.
private func rowMeasure(most: Double, least: Double, line: Double = 22) -> WMeasure {
    { i, w, _ in
        guard i == 1 else { return CGSize(width: 18, height: 18) }
        guard let w else { return CGSize(width: most, height: line) }
        let wide = max(w, least)
        return CGSize(width: w == 0 ? least : min(w, most), height: line * (most / wide).rounded(.up))
    }
}

// A text in a row shrinks to what the row leaves it and wraps, never narrower than its
// widest word, as CSS has it (LOO-768).
@MainActor
struct WeftRowWrapTests {
    @Test func aLongTextBesideACheckBoxWrapsInsideTheRow() {
        // <row class="gap-2 items-start"><input type="checkbox" /><text>…</text></row>, 380 wide.
        var b = WBox()
        b.row = true
        b.gap = [0, 8]
        b.align = "start"
        var check = WItem()
        check.w = .px(18)
        check.h = .px(18)
        check.shrink = 0
        let out = WeftFlow.layout(b, [check, WItem()], width: .exactly(380), height: nil, measure: rowMeasure(most: 900, least: 120))
        #expect(out.frames[1].minX == 26)
        #expect(out.frames[1].maxX == 380)
        #expect(out.frames[1].height == 66)
    }

    @Test func aLabelBesideLongWordsKeepsItsWord() {
        // Its share of what doesn't fit would cut into "Label": it keeps its widest word,
        // and the long words take the rest.
        var b = WBox()
        b.row = true
        b.gap = [0, 8]
        b.align = "start"
        let text = rowMeasure(most: 260, least: 126)
        let label: WMeasure = { i, w, h in
            i == 0 ? CGSize(width: 42, height: 22) : text(i, w, h)
        }
        let out = WeftFlow.layout(b, [WItem(), WItem()], width: .exactly(300), height: nil, measure: label)
        #expect(out.frames[0].width == 42)
        #expect(out.frames[1].width == 250)
        #expect(out.frames[1].height == 44)
    }
}

// A view's words copy with a long press, as plain text, and a control's don't (LOO-768).
@MainActor
struct WeftCopyTests {
    private func ctx() -> WCtx {
        WCtx(theme: WTheme(dark: false, tint: .blue), width: 300, text: WText(fg: .black), ui: WeftUi(), keyframes: [:], files: [:], still: false)
    }

    @Test func whatsInAControlIsTheControls() throws {
        let plain = try #require(WNode.read(box("n0", [words("n1", "Fjellro")])))
        let button = try #require(WNode.read(["t": "text", "id": "n2", "runs": [["text": "Book"]], "press": ["action": "reply", "value": "Book"]]))
        let card = try #require(WNode.read(["t": "box", "id": "n3", "press": ["action": "reply", "value": "Card"], "c": [words("n4", "Two nights")]]))
        let list = try #require(WNode.read(["t": "box", "id": "n5", "sort": ["on": "moved"], "c": [box("ka", [words("n6", "First")])]]))
        let check = try #require(WNode.read(["t": "input", "id": "n7", "kind": "checkbox", "name": "done"]))
        let c = ctx()
        #expect(!c.inner(plain, plain.s).pressed)
        #expect(!plain.c[0].presses)
        #expect(button.presses && check.presses && card.presses && !list.presses)
        #expect(c.inner(button, button.s).pressed)
        // Inside a card that presses, and inside a sortable's rows, all the way down.
        let inCard = c.inner(card, card.s)
        #expect(inCard.pressed && inCard.inner(card.c[0], card.c[0].s).pressed)
        let row = c.inner(list, list.s).inner(list.c[0], list.c[0].s)
        #expect(row.pressed)
        // A long press in a node with a context menu of its own opens that menu.
        let menu: JSON = ["on": "context", "items": [["label": "Copy name", "press": ["action": "copy", "value": "Fjellro"]]]]
        let named = try #require(WNode.read(["t": "box", "id": "n8", "menu": menu, "c": [words("n9", "Fjellro")]]))
        #expect(!named.presses && c.inner(named, named.s).pressed)
    }

    @Test func aCopyIsTheWordsAsPlainTextAlone() {
        // As they show (upper case here), with nothing at the ends, whatever their style.
        var t = WText(fg: .black)
        t.textCase = "upper"
        var bold = WRun(text: "loom.")
        bold.bold = 600
        let runs = [WRun(text: "  com.example."), bold, WRun(text: "widget\n")]
        let shown = WWords.plain(runs, t: t)
        #expect(shown == "COM.EXAMPLE.LOOM.WIDGET")
        weftCopy(shown)
        #expect(UIPasteboard.general.types == [UTType.utf8PlainText.identifier])
        #expect(UIPasteboard.general.string == shown)
    }
}

// A form the person filled in part of and didn't send, in a chat they left (GH #725).
@MainActor
struct WeftUnsentTests {
    @Test func aViewPickedInIsKeptUntilItsFormIsSent() {
        let own = "servers/2\u{1f}m_1\u{1f}trip"
        let ui = WeftUi.state(own)
        // Nothing put in yet: drawn again, it's new.
        #expect(WeftUi.state(own) !== ui)
        ui.picked("ride", value: "Bike", raw: "Bike", handler: nil, filter: nil)
        let back = WeftUi.state(own)
        #expect(back === ui && back.values["ride"] == "Bike")
        // Another loom's view with the same ids isn't it.
        #expect(WeftUi.state("\u{1f}m_1\u{1f}trip") !== ui)
        WeftUi.letGoUnsent(ui)
        #expect(WeftUi.state(own) !== ui)
    }

    @Test func onlyTheNewestAreKept() {
        let all = (0...WeftUi.unsentMost).map { WeftUi.state("\u{1f}m_\($0)\u{1f}v") }
        for (k, ui) in all.enumerated() { ui.typed("n\(k)", text: "x", kind: "text", handler: nil, filter: nil) }
        #expect(WeftUi.state("\u{1f}m_0\u{1f}v") !== all[0])
        #expect(WeftUi.state("\u{1f}m_1\u{1f}v") === all[1])
        for ui in all { WeftUi.letGoUnsent(ui) }
    }

    @Test func aViewOutsideAChatIsntKept() {
        let ui = WeftUi.state("")
        ui.typed("n1", text: "x", kind: "text", handler: nil, filter: nil)
        #expect(WeftUi.state("") !== ui)
    }
}
