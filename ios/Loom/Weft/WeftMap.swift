import MapKit
import SwiftUI

// A view's map (docs/weft-ir.md, "Maps"), drawn with MapKit: the system's map, muted,
// with the view's area, route and markers over it as the desktop and the web draw
// them. The instance found its places and framed it; the iPhone pans and zooms it.

/// A marker on a map: where it is, its label, and what a press of it does.
struct WMarker: Equatable, Sendable {
    var lat: Double
    var lon: Double
    var title: String
    var icon: WDraw?
    var color: WColor?
    var press: WPress?
    /// What a press sends the map's `onPick`.
    var value: JSON

    init?(_ v: JSON) {
        guard let lat = v["lat"].double, let lon = v["lon"].double, abs(lat) <= 90, abs(lon) <= 180 else { return nil }
        self.lat = lat
        self.lon = lon
        title = v["title"].text
        if let ops = WOp.all(v["ops"]) {
            icon = WDraw(vb: [0, 0, 24, 24], fill: false, ops: ops, icon: true, size: nil, name: v["icon"].text)
        }
        color = WColor(v["color"])
        press = WPress(v["press"])
        value = v["value"].isNull ? ["title": JSON(title), "lat": .number(lat), "lon": .number(lon)] : v["value"]
    }

    var at: CLLocationCoordinate2D { CLLocationCoordinate2D(latitude: lat, longitude: lon) }
}

struct WMap: Equatable, Sendable {
    /// [lat, lon], once its place is found.
    var center: [Double]
    var zoom: Double
    /// [south, west, north, east] of what it shows, for each app to fit to its own width.
    var fit: [Double]
    var markers: [WMarker]
    var route: [[Double]]
    var area: [[Double]]
    /// Whether every marker's label shows; with many, a press shows one.
    var labels: Bool

    init(_ v: JSON) {
        center = v["center"].array.compactMap(\.double)
        zoom = v["zoom"].double ?? 10
        fit = v["fit"].array.compactMap(\.double)
        markers = v["markers"].array.compactMap(WMarker.init)
        let points: (JSON) -> [[Double]] = { j in
            j.array.compactMap { p in
                let ll = p.array.compactMap(\.double)
                return ll.count == 2 ? ll : nil
            }
        }
        route = points(v["route"])
        area = points(v["area"])
        labels = v["labels"].bool != false
    }

    /// Whether its place is still being found.
    var waiting: Bool { center.count != 2 && fit.count != 4 }

    /// Where it starts: its `fit` with room round it for the labels, or its centre at its
    /// zoom in a box `width` by `height`. The world is 512 points wide at zoom 0.
    func start(width: Double, height: Double) -> MapCameraPosition {
        let world = MKMapSize.world.width
        if fit.count == 4 {
            let a = MKMapPoint(CLLocationCoordinate2D(latitude: fit[2], longitude: fit[1]))
            let b = MKMapPoint(CLLocationCoordinate2D(latitude: fit[0], longitude: fit[3]))
            let r = MKMapRect(x: min(a.x, b.x), y: min(a.y, b.y), width: abs(b.x - a.x), height: abs(b.y - a.y))
            if r.width > 1 || r.height > 1 {
                // The pads the instance frames with (shared/weft/map.calx), in points.
                let inner = (max(width - 120, 32), max(height - 72, 32))
                let k = max(r.width / inner.0, r.height / inner.1)
                let w = width * k, h = height * k
                let y = r.midY - h / 2 - (48 - 24) / 2 * k
                return .rect(MKMapRect(x: r.midX - w / 2, y: y, width: w, height: h))
            }
        }
        let c = center.count == 2 ? CLLocationCoordinate2D(latitude: center[0], longitude: center[1]) : CLLocationCoordinate2D(latitude: fit[0], longitude: fit[1])
        let k = world / (512 * pow(2, zoom))
        let m = MKMapPoint(c)
        return .rect(MKMapRect(x: m.x - width * k / 2, y: m.y - height * k / 2, width: width * k, height: height * k))
    }
}

struct WMapView: View {
    let node: WNode
    let map: WMap
    let ctx: WCtx
    @State private var position: MapCameraPosition = .automatic
    @State private var framed = ""
    @State private var shown: Int?

    var body: some View {
        if map.waiting {
            Rectangle().fill(P.raised2)
        } else {
            GeometryReader { g in
                let key = "\(map.center)\(map.zoom)\(map.fit)\(Int(g.size.width))x\(Int(g.size.height))"
                drawn
                    .onAppear { frame(key, g.size) }
                    .onChange(of: key) { frame(key, g.size) }
            }
        }
    }

    private func frame(_ key: String, _ size: CGSize) {
        guard framed != key, size.width > 0, size.height > 0 else { return }
        framed = key
        position = map.start(width: size.width, height: size.height)
    }

    private var drawn: some View {
        let tint = ctx.theme.tint
        return Map(position: $position, interactionModes: [.pan, .zoom]) {
            if map.area.count >= 3 {
                MapPolygon(coordinates: map.area.map { CLLocationCoordinate2D(latitude: $0[0], longitude: $0[1]) })
                    .foregroundStyle(tint.opacity(0.16))
                    .stroke(tint.opacity(0.7), lineWidth: 1.5)
            }
            if map.route.count >= 2 {
                MapPolyline(coordinates: map.route.map { CLLocationCoordinate2D(latitude: $0[0], longitude: $0[1]) })
                    .stroke(tint.opacity(0.9), style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
            }
            ForEach(Array(map.markers.enumerated()), id: \.offset) { i, m in
                Annotation(m.title, coordinate: m.at, anchor: .bottom) {
                    WMapPin(marker: m, labelled: (map.labels || shown == i) && !m.title.isEmpty, ctx: ctx)
                        .onTapGesture { pressed(i, m) }
                }
                .annotationTitles(.hidden)
            }
        }
        .mapStyle(.standard(emphasis: .muted, pointsOfInterest: .excludingAll))
        .mapControlVisibility(.hidden)
        .environment(\.colorScheme, ctx.theme.dark ? .dark : .light)
    }

    /// A marker pressed: its pick to the view's logic, or its own action; on a map with
    /// many markers, its label shown.
    private func pressed(_ i: Int, _ m: WMarker) {
        if !map.labels { shown = shown == i ? nil : i }
        if let on = node.on {
            ctx.ui.act(.event(node.id, on, m.value))
        } else if let p = m.press {
            ctx.press(node, p)
        }
    }
}

/// A marker: its label, the icon in its tone, pointing with a tail at a square on its spot.
struct WMapPin: View {
    let marker: WMarker
    let labelled: Bool
    let ctx: WCtx

    var body: some View {
        let tone = marker.color.map { ctx.theme.color($0, ctx.theme.tint) } ?? ctx.theme.tint
        VStack(spacing: 4) {
            if labelled {
                HStack(spacing: 4) {
                    if let d = marker.icon {
                        Group {
                            if let symbol = weftSymbol(d.name) {
                                Image(systemName: symbol).resizable().scaledToFit().fontWeight(.medium)
                            } else {
                                WDrawing(d: d, theme: ctx.theme, fg: tone, files: [:], motion: nil)
                            }
                        }
                        .foregroundStyle(tone)
                        .frame(width: 12, height: 12)
                    }
                    Text(marker.title).font(weftFont(11.5, 500)).foregroundStyle(P.ink).lineLimit(1).fixedSize()
                }
                .padding(.horizontal, 8)
                .frame(height: 22)
                .background(P.bg, in: RoundedRectangle(cornerRadius: 7, style: .continuous))
                .overlay(RoundedRectangle(cornerRadius: 7, style: .continuous).strokeBorder(P.lineStrong, lineWidth: 1))
                .overlay(alignment: .bottom) {
                    Rectangle()
                        .fill(P.bg)
                        .frame(width: 8, height: 8)
                        .overlay(alignment: .bottomTrailing) {
                            Path { p in
                                p.move(to: CGPoint(x: 8, y: 0))
                                p.addLine(to: CGPoint(x: 8, y: 8))
                                p.addLine(to: CGPoint(x: 0, y: 8))
                            }
                            .stroke(P.lineStrong, lineWidth: 1)
                        }
                        .rotationEffect(.degrees(45))
                        .offset(y: 4.5)
                }
                .compositingGroup()
                .shadow(color: .black.opacity(ctx.theme.dark ? 0.5 : 0.14), radius: 3, y: 2)
            }
            RoundedRectangle(cornerRadius: 2)
                .fill(tone)
                .overlay(RoundedRectangle(cornerRadius: 2).strokeBorder(P.bg, lineWidth: 1))
                .frame(width: 7, height: 7)
                .shadow(color: .black.opacity(0.25), radius: 1, y: 1)
        }
        // Its square's middle on the spot.
        .padding(.bottom, -3.5)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(marker.title)
        .accessibilityAddTraits(marker.press != nil ? .isButton : [])
    }
}
