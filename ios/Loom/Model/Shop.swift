import Foundation

// The component shop on the phone (docs/weft-spec.md, "The component shop"; protocol.md,
// "The component shop"): Shop in Spools as `shop.search` gives it, a page at a time; a
// package's sheet from `shop.package`, with Install or Remove and Report; the shop_install
// and shop_publish cards an agent's install_component and publish_component leave in its
// reply, their answers, and Edit…'s form; `shop.changed`; and `loom://shop/AUTHOR/NAME`
// links. The instance does the work: the previews are views it drew from each package's
// examples, and what a card installs or publishes is what it holds.

/// The ids the shop's commands go as, before what they're for.
let shopSearchId = "app.shop_search"
let shopPackageId = "app.shop_package:"
let shopInstallId = "app.shop_install:"
let shopRemoveId = "app.shop_remove:"
let shopReportId = "app.shop_report:"
let shopComponentsId = "app.shop_components"
let shopAnswerId = "app.shop_answer:"
let shopEditId = "app.shop_edit:"
let shopLinkId = "app.shop_card_link:"

/// Whether a link card's state says what's in the way, so its line is red (protocol.md, "The
/// component shop").
func shopLinkFailed(_ state: String) -> Bool {
    ["closed", "unavailable", "refused", "expired", "banned"].contains(state)
}

/// One of a link card's buttons: its label, what it answers (`open` or `check`), and
/// whether it's the main one.
struct ShopLinkButton: Equatable, Hashable, Sendable {
    var label: String
    var answer: String
    var primary = false
}

/// A link card's buttons for its state: Check again and Open loom.rip while it isn't
/// linked; Try again when the shop couldn't be reached; Get a new code once one ended;
/// none once it's linked.
func shopLinkButtons(_ state: String) -> [ShopLinkButton] {
    switch state {
    case "start", "waiting": return [ShopLinkButton(label: "Check again", answer: "check"), ShopLinkButton(label: "Open loom.rip", answer: "open", primary: true)]
    case "closed": return [ShopLinkButton(label: "Check again", answer: "check")]
    case "unavailable": return [ShopLinkButton(label: "Try again", answer: "open", primary: true)]
    case "refused", "expired", "banned": return [ShopLinkButton(label: "Get a new code", answer: "open", primary: true)]
    default: return []
    }
}

/// One of a package's examples: its name, its Weft, and the view the instance drew of it
/// (none where it didn't build).
struct ShopExample: Equatable, Sendable {
    var name: String
    var source: String
    var view: WeftView?

    init(_ e: JSON) {
        name = e["name"].text
        source = e["source"].text
        view = WeftView(e["view"])
    }

    init(name: String, source: String = "", view: WeftView?) {
        self.name = name
        self.source = source
        self.view = view
    }
}

/// A package's name without its author: `finance-cards` of `acme/finance-cards`.
func shopShort(_ name: String) -> String {
    name.split(separator: "/", maxSplits: 1).last.map(String.init) ?? name
}

/// The letters on a package's mark: the first of each of its name's first two words,
/// `FC` for finance-cards, or its first letter.
func shopLetters(_ name: String) -> String {
    let words = shopShort(name).split(whereSeparator: { $0 == "-" || $0 == "_" }).filter { !$0.isEmpty }
    let letters = words.prefix(2).compactMap(\.first).map { String($0).uppercased() }.joined()
    return letters.isEmpty ? "?" : letters
}

/// The SF Symbol beside one of what a package can do, as the instance words it
/// (shared/weft/package.calx's `can_do`).
func shopCanDoIcon(_ line: String) -> String {
    let l = line.lowercased()
    if l.hasPrefix("only draws") { return "paintbrush" }
    if l.contains("tables") && l.contains("change") { return "square.and.pencil" }
    if l.contains("tables") { return "tablecells" }
    if l.contains("answer as you") { return "arrowshape.turn.up.left" }
    if l.contains("wake your agent") { return "bell" }
    if l.contains("routines") { return "clock" }
    if l.contains("web pages") { return "safari" }
    if l.contains("clipboard") { return "doc.on.doc" }
    if l.contains("logic") { return "gearshape" }
    return "checkmark.circle"
}

/// A count as the shop's screens say it: 1,204.
func shopCount(_ n: Int) -> String {
    n.formatted(.number.locale(Locale(identifier: "en_US")))
}

/// A package as the shop lists it (`shop.search`) or gives it (`shop.package`).
struct ShopPackage: Equatable, Sendable, Identifiable {
    var name: String
    var author = ""
    var verified = false
    var version = ""
    var description = ""
    var license = ""
    var categories: [String] = []
    var canDo: [String] = []
    var components: [String] = []
    var installs = 0
    /// Its first example, drawn, as a search lists it.
    var preview: ShopExample?
    /// Each of its examples, drawn, once `shop.package` has given them.
    var examples: [ShopExample] = []
    /// The version the person has, "" for none.
    var installed = ""
    /// Whether it's only its name, as a link names it, until `shop.package` answers.
    var bare = false

    var id: String { name }

    init(name: String) {
        self.name = name
        author = String(name.split(separator: "/").first ?? "")
        bare = true
    }

    init(_ v: JSON) {
        name = v["name"].text
        let by = v["author"].text
        author = by.isEmpty ? String(name.split(separator: "/").first ?? "") : by
        verified = v["verified"].bool ?? false
        version = v["version"].text
        description = v["description"].text
        license = v["license"].text
        categories = v["categories"].array.map(\.text)
        canDo = v["can_do"].array.map(\.text)
        components = v["components"].array.map(\.text)
        installs = v["installs"].int ?? 0
        if case .object = v["preview"] { preview = ShopExample(v["preview"]) }
        examples = v["examples"].array.map(ShopExample.init)
        installed = v["installed"].text
    }

    /// Its name without its author.
    var short: String { shopShort(name) }

    /// The examples its sheet pages through: all of them once they've come, else its
    /// first, as the grid had it.
    var pages: [ShopExample] {
        examples.isEmpty ? (preview.map { [$0] } ?? []) : examples
    }

    /// The line under Install: "acme · 1.2.0 · For every agent of yours".
    var line: String {
        [author, version, "For every agent of yours"].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// Its page on loom.rip.
    var page: URL? { URL(string: "https://loom.rip/shop/\(name)") }
}

/// Edit… on a publish card: the card, its Publish on its way, and what the instance said to it.
struct ShopEdit: Equatable, Sendable {
    var message: String
    var card: String
    var sending = false
    var error: String?
}

/// One of the person's saved components, as `shop.components` gives it.
struct ShopComponent: Equatable, Sendable {
    var name: String
    var agent: String
    var at: Int
}

/// The shop as the model keeps it.
struct ShopState {
    /// What's searched for: the words, the category picked (none for all), and newest
    /// first rather than the most installed.
    var query = ""
    var category: String?
    var newest = false
    /// The shop's categories, as its search gives them.
    var categories: [String] = []
    var packages: [ShopPackage] = []
    /// The offset of the next page, while there's more.
    var next: Int?
    /// Whether the first page came, why the shop couldn't be reached, and whether a next
    /// page is on its way.
    var came = false
    var error: String?
    var paging = false
    /// The search whose answer is taken, and the offset it asked from.
    fileprivate var asked = ""
    fileprivate var askedFrom = 0
    /// The package whose sheet is open, as the grid had it and then as `shop.package`
    /// gives it, and why that couldn't come.
    var open: ShopPackage?
    var openError: String?
    /// Install and Remove on their way, by package, and why one was refused.
    var going: Set<String> = []
    var said: [String: String] = [:]
    /// The packages reported from here.
    var reported: Set<String> = []
    /// Whether Shop is on screen, so a reconnect and a package published ask again.
    var showing = false
    /// A `loom://shop/AUTHOR/NAME` link's package, for Settings › Spools › Shop to open.
    var link: String?
    /// Whether Spools is on screen, so a link opens Shop there rather than another Spools.
    var spoolsShowing = false
    /// The answers on shop cards on their way, by card, and what the instance said to ones
    /// it refused.
    var answering: Set<String> = []
    var answerErrors: [String: String] = [:]
    /// Edit… on a publish card, while its form is open.
    var edit: ShopEdit?
    /// The person's saved components, for Edit…'s form, once `shop.components` answers.
    var saved: [ShopComponent]?
}

/// What a `shop_install` card carries beside its frame (its `call`, `state` and `said` are
/// the card's own): the package, what it can do, and its first example drawn.
struct ShopInstallCard: Equatable, Sendable {
    var name: String
    var version: String
    var description: String
    var author: String
    var verified: Bool
    var canDo: [String]
    var components: [String]
    var preview: WeftView?

    init(_ c: JSON) {
        name = c["name"].text
        version = c["version"].text
        description = c["description"].text
        let by = c["author"].text
        author = by.isEmpty ? String(c["name"].text.split(separator: "/").first ?? "") : by
        verified = c["verified"].bool ?? false
        canDo = c["can_do"].array.map(\.text)
        components = c["components"].array.map(\.text)
        preview = WeftView(c["preview"])
    }

    var short: String { shopShort(name) }

    /// "acme · 1.2.0 · Budget, Invoice, CashFlow", under its name.
    var line: String {
        [author, version, components.joined(separator: ", ")].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    /// What its foot says once it's installed: "Installed · 3 components".
    var installedLine: String {
        components.count == 1 ? "Installed · 1 component" : "Installed · \(components.count) components"
    }
}

/// What a `shop_publish` card carries beside its frame: the package as it will be
/// (`shop.prepare`'s shape) and its first two examples drawn.
struct ShopPublishCard: Equatable, Sendable {
    var name: String
    var version: String
    var license: String
    var description: String
    var categories: [String]
    var components: [String]
    var canDo: [String]
    /// Whether it only draws: no logic, no actions and no data.
    var onlyDraws: Bool
    var examples: [ShopExample]
    var previews: [ShopExample]

    init(_ c: JSON) {
        let p = c["package"]
        name = p["name"].text
        version = p["version"].text
        license = p["license"].text
        description = p["description"].text
        categories = p["categories"].array.map(\.text)
        components = p["components"].array.map(\.text)
        canDo = p["can_do"].array.map(\.text)
        let caps = p["caps"]
        onlyDraws = !(caps["logic"].bool ?? false) && caps["actions"].array.isEmpty && ["", "none"].contains(caps["data"].text)
        examples = p["examples"].array.map(ShopExample.init)
        previews = c["previews"].array.map(ShopExample.init)
    }

    var short: String { shopShort(name) }

    /// The handle it's published as: `elliot` of `elliot/trip-cards`.
    var author: String { name.contains("/") ? String(name.split(separator: "/").first ?? "") : "" }

    /// "elliot/trip-cards · 1.0.0 · MIT", under its title.
    var line: String {
        [name, version, license].filter { !$0.isEmpty }.joined(separator: " · ")
    }
}

/// What Edit…'s form sends as `shop.publish_answer`'s `package`, as `shop.prepare` takes
/// it: the short name, version, licence, description, categories and components picked,
/// and the card's examples, by name and source.
func shopEdited(name: String, version: String, license: String, description: String, categories: [String], components: [String], examples: [ShopExample]) -> JSON {
    func trimmed(_ s: String) -> JSON { JSON(s.trimmingCharacters(in: .whitespacesAndNewlines)) }
    return ["name": JSON(shopShort(name.trimmingCharacters(in: .whitespaces))), "version": trimmed(version), "license": trimmed(license), "description": trimmed(description),
            "categories": JSON(categories), "components": JSON(components),
            "examples": .array(examples.map { ["name": JSON($0.name), "source": JSON($0.source)] })]
}

/// The package a `loom://shop/AUTHOR/NAME` link names, `AUTHOR/NAME`, or none for
/// another address.
func shopLinked(_ url: URL) -> String? {
    guard url.scheme?.lowercased() == "loom", url.host?.lowercased() == "shop" else { return nil }
    let parts = url.path.split(separator: "/").map(String.init)
    guard parts.count == 2, parts.allSatisfy({ !$0.isEmpty }) else { return nil }
    return parts.joined(separator: "/")
}

extension Model {
    /// A search of the shop for what's typed (or, with none given, for what was), in the
    /// category picked and the order picked: its first page, whose answer takes the grid's
    /// place.
    func shopSearch(_ query: String? = nil) -> JSON {
        if let query { shop.query = query.trimmingCharacters(in: .whitespaces) }
        return askShop(from: 0)
    }

    /// The next page, as the grid scrolls to its end, while there's more and none is on
    /// its way.
    func shopMore() -> JSON? {
        guard let next = shop.next, !shop.paging, shop.error == nil else { return nil }
        shop.paging = true
        return askShop(from: next)
    }

    /// A category picked in Shop's filter, or none for all: the grid's first page again.
    func shopPick(category: String?) -> JSON {
        shop.category = category
        return askShop(from: 0)
    }

    /// Popular or New, picked in Shop's filter: the grid's first page again.
    func shopSort(newest: Bool) -> JSON {
        shop.newest = newest
        return askShop(from: 0)
    }

    private func askShop(from offset: Int) -> JSON {
        let id = id(shopSearchId)
        shop.asked = id
        shop.askedFrom = offset
        if offset == 0 { shop.paging = false }
        var args: [String: JSON] = [:]
        if !shop.query.isEmpty { args["query"] = JSON(shop.query) }
        if let c = shop.category { args["category"] = JSON(c) }
        if shop.newest { args["sort"] = "new" }
        if offset > 0 { args["offset"] = JSON(offset) }
        return ["t": "cmd", "id": JSON(id), "name": "shop.search", "args": .object(args)]
    }

    /// Opens the sheet of the package `name`, as the grid has it, and asks for all of it.
    func shopOpen(_ name: String) -> JSON {
        shop.open = shop.packages.first { $0.name == name } ?? ShopPackage(name: name)
        shop.openError = nil
        return shopPackage(name)
    }

    private func shopPackage(_ name: String) -> JSON {
        ["t": "cmd", "id": JSON("\(shopPackageId)\(name)"), "name": "shop.package", "args": ["name": JSON(name)]]
    }

    func shopClose() {
        shop.open = nil
        shop.openError = nil
    }

    /// Install, on a package's sheet: its latest version.
    func shopInstall(_ name: String) -> JSON {
        shop.going.insert(name)
        shop.said[name] = nil
        return ["t": "cmd", "id": JSON("\(shopInstallId)\(name)"), "name": "shop.install", "args": ["name": JSON(name)]]
    }

    /// Remove, on an installed package's sheet.
    func shopRemove(_ name: String) -> JSON {
        shop.going.insert(name)
        shop.said[name] = nil
        return ["t": "cmd", "id": JSON("\(shopRemoveId)\(name)"), "name": "shop.remove", "args": ["name": JSON(name)]]
    }

    /// Report…'s Report, with what the person said is wrong with it; none while that's empty.
    func shopReport(_ name: String, version: String, reason: String) -> JSON? {
        let why = reason.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !why.isEmpty else { return nil }
        var args: [String: JSON] = ["name": JSON(name), "reason": JSON(why)]
        if !version.isEmpty { args["version"] = JSON(version) }
        return ["t": "cmd", "id": JSON("\(shopReportId)\(name)"), "name": "shop.report", "args": .object(args)]
    }

    /// Install or Not now, on a shop_install card in reply `message`.
    func shopInstallAnswer(message: String, card: String, install: Bool) -> JSON {
        shop.answering.insert(card)
        shop.answerErrors[card] = nil
        return ["t": "cmd", "id": JSON("\(shopAnswerId)\(card)"), "name": "shop.install_answer",
                "args": ["message": JSON(message), "card": JSON(card), "answer": JSON(install ? "install" : "not_now")]]
    }

    /// Publish or Not now, on a shop_publish card in reply `message`, as the card holds it.
    func shopPublishAnswer(message: String, card: String, publish: Bool) -> JSON {
        shop.answering.insert(card)
        shop.answerErrors[card] = nil
        return ["t": "cmd", "id": JSON("\(shopAnswerId)\(card)"), "name": "shop.publish_answer",
                "args": ["message": JSON(message), "card": JSON(card), "answer": JSON(publish ? "publish" : "not_now")]]
    }

    /// Open loom.rip (`open`) or Check again (`check`) on a shop_link card in reply `message`.
    /// The instance answers Open loom.rip with loom.rip's page for the code, which opens in
    /// the browser.
    func shopLinkAnswer(message: String, card: String, answer: String) -> JSON {
        shop.answering.insert(card)
        shop.answerErrors[card] = nil
        return ["t": "cmd", "id": JSON("\(shopLinkId)\(card)"), "name": "shop.link_answer",
                "args": ["message": JSON(message), "card": JSON(card), "answer": JSON(answer)]]
    }

    /// Edit…, on a shop_publish card: its form opens, and the person's saved components
    /// and the shop's categories are asked for, to pick from.
    func shopEditOpen(message: String, card: String) -> [JSON] {
        shop.edit = ShopEdit(message: message, card: card)
        var out: [JSON] = [["t": "cmd", "id": JSON(id(shopComponentsId)), "name": "shop.components", "args": [:]]]
        if shop.categories.isEmpty { out.append(shopSearch()) }
        return out
    }

    /// Edit…'s Publish: the card's answer, with the person's changes as `package`.
    func shopEditPublish(_ package: JSON) -> JSON? {
        guard var e = shop.edit, !e.sending else { return nil }
        e.sending = true
        e.error = nil
        shop.edit = e
        return ["t": "cmd", "id": JSON("\(shopEditId)\(e.card)"), "name": "shop.publish_answer",
                "args": ["message": JSON(e.message), "card": JSON(e.card), "answer": "publish", "package": package]]
    }

    func shopEditClose() {
        shop.edit = nil
    }

    /// Shop card `c` in reply `message`, with its answer on its way and why it was refused.
    func shopCardNow(_ c: inout Card, message: String) {
        c.message = message
        c.sending = shop.answering.contains(c.id)
        c.error = shop.answerErrors[c.id] ?? ""
    }

    /// The version `name` is installed at, "" for none, wherever the shop's screens show it.
    private func shopSetInstalled(_ name: String, _ version: String) {
        for i in shop.packages.indices where shop.packages[i].name == name { shop.packages[i].installed = version }
        if shop.open?.name == name { shop.open?.installed = version }
    }

    /// `shop.changed`: a package installed, removed or taken down shows so at once, and its
    /// open sheet is asked for again; one the person published shows in a search Shop has
    /// on screen.
    func shopChanged(_ f: JSON) {
        var touched: String?
        if let name = f["installed"].string {
            shopSetInstalled(name, f["version"].text)
            touched = name
        }
        for key in ["removed", "taken_down"] {
            if let name = f[key].string {
                shopSetInstalled(name, "")
                touched = name
            }
        }
        if let name = touched, shop.open?.name == name { pending.append(shopPackage(name)) }
        // A loom linked or unlinked (`author`, `link`): its link cards follow it in their
        // replies, and nothing else the phone shows changes.
        if f["published"].string != nil, shop.showing { pending.append(askShop(from: 0)) }
    }

    /// Caught up after connecting again: what Shop has on screen is asked for again.
    func shopSynced() {
        if shop.showing { pending.append(askShop(from: 0)) }
        if let open = shop.open { pending.append(shopPackage(open.name)) }
    }

    /// The connection went: what was on its way won't be answered.
    func shopLost() {
        shop.going = []
        shop.paging = false
        shop.answering = []
        if shop.edit?.sending == true { shop.edit?.sending = false }
    }

    /// The answers to the shop's commands. Gives whether `f` was one.
    func shopResult(_ f: JSON) -> Bool {
        let id = f["id"].text
        guard id.hasPrefix("app.shop_") else { return false }
        let error = f["error"].isNull ? nil : (f["error"]["message"].string ?? f["error"]["code"].text)
        let v = f["value"]
        func after(_ prefix: String) -> String? {
            id.hasPrefix(prefix) ? String(id.dropFirst(prefix.count)) : nil
        }
        if id.hasPrefix(shopSearchId) {
            // An answer to a search asked over since is left.
            guard shop.asked == id else { return true }
            let from = shop.askedFrom
            shop.paging = false
            shop.came = true
            if let error {
                shop.error = error
                if from == 0 {
                    shop.packages = []
                    shop.next = nil
                }
                return true
            }
            shop.error = nil
            let came = v["packages"].array.map(ShopPackage.init)
            if from == 0 {
                shop.packages = came
            } else {
                shop.packages += came.filter { p in !shop.packages.contains { $0.name == p.name } }
            }
            shop.next = v["next"].int
            let cats = v["categories"].array.map(\.text)
            if !cats.isEmpty { shop.categories = cats }
            return true
        }
        if let name = after(shopPackageId) {
            guard shop.open?.name == name else { return true }
            if let error {
                shop.openError = error
            } else {
                let p = ShopPackage(v)
                shop.open = p
                shopSetInstalled(name, p.installed)
            }
            return true
        }
        if let name = after(shopInstallId) {
            shop.going.remove(name)
            if let error {
                shop.said[name] = error
            } else {
                shopSetInstalled(name, v["version"].text)
            }
            return true
        }
        if let name = after(shopRemoveId) {
            shop.going.remove(name)
            if let error {
                shop.said[name] = error
            } else {
                shopSetInstalled(name, "")
            }
            return true
        }
        if let name = after(shopReportId) {
            if let error { notice = error } else { shop.reported.insert(name) }
            return true
        }
        if id.hasPrefix(shopComponentsId) {
            if error == nil {
                shop.saved = v["components"].array.map { ShopComponent(name: $0["name"].text, agent: $0["agent"].text, at: $0["at"].int ?? 0) }
            }
            return true
        }
        if let card = after(shopLinkId) {
            shop.answering.remove(card)
            if let error {
                shop.answerErrors[card] = error
            } else if let url = URL(string: v["url"].text), !v["url"].text.isEmpty {
                toBrowse = url
            }
            return true
        }
        if let card = after(shopAnswerId) {
            shop.answering.remove(card)
            if let error { shop.answerErrors[card] = error }
            return true
        }
        if let card = after(shopEditId) {
            guard shop.edit?.card == card else { return true }
            if let error {
                shop.edit?.sending = false
                shop.edit?.error = error
            } else {
                // The card follows the publish, as edited; the form's done.
                shop.edit = nil
            }
            return true
        }
        return false
    }
}
