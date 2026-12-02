import Foundation

// What the sample core says of the component shop (protocol.md, "The component shop"), in
// the instance's shapes: a dozen packages across the shop's categories, each example a view
// of Weft's gallery (SampleViews.json), north a verified author and north/kpi-row
// installed; installing, removing and reporting; the person's saved components; and, with
// `-shopCards`, a turn in Builder's chat with an install card and a publish card, which
// Install, Publish and Edit… move along as the instance would.

/// What the sample keeps of the shop as the person uses it.
struct SampleShop {
    /// The versions installed, by package.
    var installed: [String: String] = ["north/kpi-row": "2.0.1"]
}

extension Sample {
    /// How many packages a search gives at a time: fewer than the shop's 24, so the
    /// sample's dozen come in pages.
    static let shopPage = 8

    /// The shop's categories (shared/weft/package.calx's `CATEGORIES`).
    static let shopCategories: [String] = ["dashboards", "charts", "finance", "travel", "forms", "work", "health", "home", "fun"]

    /// A view of the gallery's, by its name there.
    static func galleryView(_ name: String) -> JSON {
        views.first { $0.name == name }?.view ?? .null
    }

    /// An example of a package's: its name, its Weft as the shop keeps it, and the
    /// gallery's view as the instance draws it.
    static func shopExample(_ name: String, _ gallery: String) -> JSON {
        ["name": JSON(name), "source": JSON("<view title=\"\(name)\">\n  <!-- examples/\(gallery).weft -->\n</view>"), "view": galleryView(gallery)]
    }

    /// One package as the shop gives it, with what it can do as shared/weft/package.calx
    /// words it.
    private static func shopPackage(_ name: String, _ version: String, _ description: String, categories: [String], components: [String], installs: Int, updated: Int,
                                    examples: [(String, String)], data: String = "none", actions: [String] = [], verified: Bool = false, license: String = "MIT") -> JSON {
        var canDo: [String] = []
        if data == "read" { canDo.append("Can read your tables") }
        if actions.contains("reply") { canDo.append("Can answer as you when you press its buttons") }
        if canDo.isEmpty { canDo.append("Only draws: no actions, no data") }
        let author = String(name.split(separator: "/").first ?? "")
        return ["name": JSON(name), "author": JSON(author), "verified": JSON(verified), "version": JSON(version), "description": JSON(description),
                "categories": JSON(categories), "capabilities": ["logic": false, "actions": JSON(actions), "data": JSON(data)], "can_do": JSON(canDo),
                "installs": JSON(installs), "updated": JSON(updated), "components": JSON(components), "license": JSON(license),
                "examples": .array(examples.map { shopExample($0.0, $0.1) })]
    }

    /// The shop's packages, most installed first.
    static let shopPackages: [JSON] = [
        shopPackage("north/kpi-row", "2.0.1", "A row of numbers, each with what changed", categories: ["dashboards"], components: ["KpiRow", "Kpi"], installs: 4120, updated: 1795100000000,
                    examples: [("This week", "stats-row"), ("A month's revenue", "stat")], verified: true),
        shopPackage("north/line-charts", "3.1.0", "Lines over time, with a band for what's normal", categories: ["charts"], components: ["LineChart", "Sparkline"], installs: 2310, updated: 1794900000000,
                    examples: [("Latency", "line-chart")], verified: true),
        shopPackage("ledger/sales-board", "1.1.0", "Sales by day, product and region", categories: ["dashboards", "charts"], components: ["SalesBoard"], installs: 1830, updated: 1795150000000,
                    examples: [("Sales", "dashboard"), ("Orders as they come", "live")], data: "read"),
        shopPackage("acme/finance-cards", "1.2.0", "Cards for budgets, invoices and cash flow", categories: ["finance", "dashboards"], components: ["Budget", "Invoice", "CashFlow"], installs: 1204, updated: 1795000000000,
                    examples: [("A month's budget", "budget"), ("A quarter's review", "report")], data: "read"),
        shopPackage("ridge/trip-cards", "1.4.0", "Trips at a glance: where, when, and how you get there", categories: ["travel"], components: ["TripCard", "Itinerary"], installs: 860, updated: 1795180000000,
                    examples: [("Cabins to pick from", "compare"), ("The weather there", "weather")]),
        shopPackage("ops/pipeline", "0.6.0", "A build's steps and how each went", categories: ["work"], components: ["Pipeline", "Step"], installs: 730, updated: 1794800000000,
                    examples: [("Build #418", "pipeline"), ("Services", "services")]),
        shopPackage("plan/release-timeline", "1.0.0", "What a release is waiting on, day by day", categories: ["work"], components: ["Timeline"], installs: 620, updated: 1795120000000,
                    examples: [("0.5.9 release", "timeline")]),
        shopPackage("mira/habit-grid", "0.9.2", "A year of a habit, a square a day", categories: ["health"], components: ["HabitGrid"], installs: 540, updated: 1795060000000,
                    examples: [("Eight weeks of it", "heatmap")], data: "read"),
        shopPackage("tally/poll", "1.0.3", "Questions with buttons to answer them", categories: ["forms", "fun"], components: ["Poll", "Choice"], installs: 410, updated: 1794700000000,
                    examples: [("Trip details", "form")], actions: ["reply"]),
        shopPackage("kokk/recipe", "2.0.0", "A recipe with its steps and timings", categories: ["home"], components: ["Recipe"], installs: 380, updated: 1794600000000,
                    examples: [("Fiskesuppe", "recipe")]),
        shopPackage("tide/countdown", "1.3.1", "Days, hours and minutes until something", categories: ["fun"], components: ["Countdown"], installs: 290, updated: 1795170000000,
                    examples: [("Until the tag", "countdown")]),
        shopPackage("pen/loan", "0.3.0", "What a loan costs a month", categories: ["finance", "forms"], components: ["Loan"], installs: 150, updated: 1795160000000,
                    examples: [("A loan", "calculator")], license: "Apache-2.0"),
    ]

    /// The person's saved components, as `shop.components` gives them.
    static let shopSaved: [JSON] = [
        ["name": "TripCard", "agent": "a_1", "at": 1795100000000],
        ["name": "Itinerary", "agent": "a_1", "at": 1795100100000],
        ["name": "PackingList", "agent": "a_2", "at": 1795140000000],
    ]

    /// `-shopCards`' turn in Builder's chat: a package to install that reads the person's
    /// tables, on its card, installed already with `-shopCards installed`; and the
    /// person's trip cards, on a card to publish.
    static func shopTurn(installed: Bool) -> [JSON] {
        let finance = shopPackages.first { $0["name"] == "acme/finance-cards" } ?? .null
        let install: JSON = ["id": "shop_install_si_1", "type": "shop_install", "title": "Install acme/finance-cards", "call": "si_1",
                             "name": "acme/finance-cards", "version": "1.2.0", "description": finance["description"], "author": "acme", "verified": false,
                             "can_do": finance["can_do"], "components": finance["components"], "preview": galleryView("budget"),
                             "state": JSON(installed ? "installed" : "asking"), "said": ""]
        let examples: [JSON] = [shopExample("Cabins near Voss", "compare"), shopExample("Voss, Saturday", "weather")]
        let publish: JSON = ["id": "shop_publish_sp_1", "type": "shop_publish", "title": "Publish elliot/trip-cards", "call": "sp_1",
                             "package": ["name": "elliot/trip-cards", "version": "1.0.0", "license": "MIT", "description": "Trips at a glance: where, when, and how you get there.",
                                         "categories": ["travel"], "components": ["TripCard", "Itinerary"], "caps": ["logic": false, "actions": [], "data": "none"],
                                         "can_do": ["Only draws: no actions, no data"], "examples": .array(examples), "problems": []],
                             "previews": .array(examples), "state": "asking", "said": ""]
        return [
            ["id": "msg_shop_ask", "conversation": "c_1", "role": "person", "from": "d_4", "at": 1795187200000,
             "blocks": [["kind": "text", "text": "Is there something for my budget table? And put my trip cards in the shop."]]],
            ["id": "msg_shop_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_shop_1", "at": 1795187210000,
             "blocks": [["kind": "text", "text": "acme's finance-cards has a Budget card that reads your expenses table. It needs your yes to install, since it reads your tables."],
                        ["kind": "card", "card": install]]],
            ["id": "msg_shop_2", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_shop_2", "at": 1795187220000,
             "blocks": [["kind": "text", "text": "And your trip cards, as they'd be in the shop:"],
                        ["kind": "card", "card": publish]]],
        ]
    }
}

extension SampleCore {
    /// What the instance answers the shop's commands with, if it's one of them.
    func shopCmd(_ f: JSON) -> Bool {
        let a = f["args"]
        func ok(_ value: JSON) { shopAnswer(f, value) }
        func refuse(_ code: String, _ message: String) { tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": JSON(code), "message": JSON(message)]]) }
        switch f["name"].text {
        case "shop.search":
            let q = a["query"].text.lowercased().split(whereSeparator: \.isWhitespace)
            let category = a["category"].text
            var found = Sample.shopPackages.filter { p in
                let words = "\(p["name"].text) \(p["description"].text) \(p["components"].array.map(\.text).joined(separator: " "))".lowercased()
                return q.allSatisfy { words.contains($0) } && (category.isEmpty || p["categories"].array.contains(JSON(category)))
            }
            if a["sort"].text == "new" { found.sort { ($0["updated"].int ?? 0) > ($1["updated"].int ?? 0) } }
            let from = a["offset"].int ?? 0
            let page = Array(found.dropFirst(from).prefix(Sample.shopPage))
            var value: [String: JSON] = ["packages": .array(page.map { listed($0) }), "categories": JSON(Sample.shopCategories)]
            if from + page.count < found.count { value["next"] = JSON(from + page.count) }
            let answer = JSON.object(value)
            later(0.3) { [self] in shopAnswer(f, answer) }
        case "shop.package":
            guard let p = Sample.shopPackages.first(where: { $0["name"] == a["name"] }) else {
                refuse("not_found", "The shop has no \(a["name"].text).")
                return true
            }
            var o = objectOf(listed(p))
            o["examples"] = p["examples"]
            o["license"] = p["license"]
            o["readme"] = JSON("# \(p["name"].text)\n\n\(p["description"].text).")
            o["versions"] = [["version": p["version"], "created": p["updated"], "capabilities": p["capabilities"]]]
            let answer = JSON.object(o)
            later(0.3) { [self] in shopAnswer(f, answer) }
        case "shop.install":
            guard let p = Sample.shopPackages.first(where: { $0["name"] == a["name"] }) else {
                refuse("install_failed", "The shop has no \(a["name"].text).")
                return true
            }
            later(0.6) { [self] in shopInstalled(p, f) }
        case "shop.remove":
            let name = a["name"].text
            guard shop.installed.removeValue(forKey: name) != nil else {
                refuse("not_found", "\(name) isn't installed.")
                return true
            }
            ok(["removed": true])
            event("shop.changed", ["removed": JSON(name)])
        case "shop.installed":
            ok(["packages": .array(shop.installed.keys.sorted().compactMap { n in Sample.shopPackages.first { $0["name"].text == n }.map { entry($0) } })])
        case "shop.report":
            ok(["reported": true])
        case "shop.account":
            ok(["author": "elliot", "shop": "https://shop.loom.rip"])
        case "shop.components":
            ok(["components": .array(Sample.shopSaved)])
        case "shop.install_answer", "shop.publish_answer":
            shopCardAnswer(f)
        default:
            return false
        }
        return true
    }

    private func shopAnswer(_ f: JSON, _ value: JSON) {
        tell(["t": "result", "id": f["id"], "ok": true, "value": value])
    }

    /// A package as a search lists it: without its examples, with its first drawn as its
    /// preview and the version the person has.
    private func listed(_ p: JSON) -> JSON {
        var o = objectOf(p)
        o["examples"] = nil
        o["license"] = nil
        o["preview"] = p["examples"].array.first ?? .null
        o["installed"] = JSON(shop.installed[p["name"].text] ?? "")
        return .object(o)
    }

    /// A package's installed entry, without its sources.
    private func entry(_ p: JSON) -> JSON {
        ["name": p["name"], "version": p["version"], "sha256": "5e1f…", "author_key": "c2FtcGxl", "description": p["description"],
         "caps": p["capabilities"], "can_do": p["can_do"], "components": p["components"], "at": JSON(Sample.now())]
    }

    private func shopInstalled(_ p: JSON, _ f: JSON) {
        let name = p["name"].text
        shop.installed[name] = p["version"].text
        tell(["t": "result", "id": f["id"], "ok": true, "value": entry(p)])
        event("shop.changed", ["installed": JSON(name), "version": p["version"]])
    }

    private func objectOf(_ j: JSON) -> [String: JSON] {
        if case .object(let o) = j { return o }
        return [:]
    }

    /// Install or Not now, Publish or Not now, on a shop card: the card says so at once,
    /// and how it went once it's done, each with message.updated, as the instance does.
    private func shopCardAnswer(_ f: JSON) {
        let a = f["args"]
        let message = a["message"].text, cardId = a["card"].text
        guard let card = shopCard(message, cardId) else {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_found", "message": "There's no such card."]])
            return
        }
        guard card["state"] == "asking" else {
            tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "not_now", "message": "That card's been answered."]])
            return
        }
        let answer = a["answer"].text
        if answer != "install" && answer != "publish" {
            setShopCard(message, cardId, ["state": "declined"])
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["state": "declined"]])
            return
        }
        if f["name"] == "shop.install_answer" {
            setShopCard(message, cardId, ["state": "installing"])
            tell(["t": "result", "id": f["id"], "ok": true, "value": ["ok": true]])
            later(0.8) { [self] in
                let name = card["name"].text
                shop.installed[name] = card["version"].text
                setShopCard(message, cardId, ["state": "installed", "said": ""])
                event("shop.changed", ["installed": JSON(name), "version": card["version"]])
            }
            return
        }
        var change: [String: JSON] = ["state": "publishing"]
        if case .object = a["package"] {
            // Edit…'s changes, checked as shop.prepare checks them: a name and a component.
            let p = a["package"]
            let short = p["name"].text.split(separator: "/").last.map(String.init) ?? ""
            let okName = !short.isEmpty && short.allSatisfy { ($0.isLetter && $0.isLowercase && $0.isASCII) || $0.isNumber || $0 == "-" }
            if !okName {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "bad_request", "message": JSON("\(short.isEmpty ? "It" : short) can't be a package's name: lowercase letters, digits and hyphens, 2 to 64.")]])
                return
            }
            if p["components"].array.isEmpty {
                tell(["t": "result", "id": f["id"], "ok": false, "error": ["code": "bad_request", "message": "Pick the components it has."]])
                return
            }
            var pkg = objectOf(card["package"])
            pkg["name"] = JSON("elliot/\(short)")
            for k in ["version", "license", "description"] where !p[k].text.isEmpty { pkg[k] = p[k] }
            pkg["categories"] = p["categories"]
            pkg["components"] = p["components"]
            change["package"] = .object(pkg)
        }
        setShopCard(message, cardId, change)
        tell(["t": "result", "id": f["id"], "ok": true, "value": ["ok": true]])
        let name = (change["package"] ?? card["package"])["name"]
        let version = (change["package"] ?? card["package"])["version"]
        later(0.8) { [self] in
            setShopCard(message, cardId, ["state": "review", "said": "Waiting for the shop's review: an author's first package is reviewed."])
            event("shop.changed", ["published": name, "version": version, "state": "review"])
        }
    }

    /// The shop card `card` in reply `message`.
    private func shopCard(_ message: String, _ card: String) -> JSON? {
        for (_, list) in messages {
            guard let m = list.first(where: { $0["id"].text == message }) else { continue }
            return m["blocks"].array.first { $0["card"]["id"].text == card }?["card"]
        }
        return nil
    }

    /// Changes the shop card `card` in reply `message`, and says so with message.updated.
    private func setShopCard(_ message: String, _ card: String, _ change: [String: JSON]) {
        for (c, list) in messages {
            guard let i = list.firstIndex(where: { $0["id"].text == message }), case .object(var m) = list[i], case .array(var blocks) = m["blocks"],
                  let k = blocks.firstIndex(where: { $0["card"]["id"].text == card }), case .object(var b) = blocks[k], case .object(var o) = b["card"] else { continue }
            for (key, value) in change { o[key] = value }
            b["card"] = .object(o)
            blocks[k] = .object(b)
            m["blocks"] = .array(blocks)
            messages[c]![i] = .object(m)
            event("message.updated", ["conversation": JSON(c), "message": .object(m)])
            return
        }
    }
}
