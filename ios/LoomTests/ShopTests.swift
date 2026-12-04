import Foundation
import Testing
@testable import Loom

/// The component shop on the phone (docs/weft-spec.md, "The component shop"): Shop's grid
/// and its pages, a package's sheet, Install, Remove and Report, the shop_install and
/// shop_publish cards and what each button sends, Edit…'s package, `shop.changed`, and
/// `loom://shop/` links.
@MainActor
@Suite struct ShopTests {
    /// A view as the instance draws one, the smallest that's a view.
    var view: JSON {
        ["v": 1, "title": "December budget", "width": "fill", "actions": [], "logic": false,
         "tree": ["t": "box", "id": "n0", "s": [:], "c": [["t": "text", "id": "n1", "text": "Rent 42%"]]]]
    }

    func package(_ name: String, installed: String = "", verified: Bool = false, installs: Int = 1204) -> JSON {
        ["name": JSON(name), "author": JSON(String(name.split(separator: "/")[0])), "verified": JSON(verified), "version": "1.2.0",
         "description": "Cards for budgets", "categories": ["finance"], "capabilities": ["logic": false, "actions": [], "data": "read"],
         "can_do": ["Can read your tables"], "installs": JSON(installs), "updated": 1795000000000, "components": ["Budget", "Invoice", "CashFlow"],
         "preview": ["name": "A month's budget", "source": "<view/>", "view": view], "installed": JSON(installed)]
    }

    /// The answer to the search `f`, with `packages` and, while there's more, `next`.
    func answer(_ f: JSON, _ packages: [JSON], next: Int? = nil) -> JSON {
        var v: [String: JSON] = ["packages": .array(packages), "categories": ["dashboards", "charts", "finance"]]
        if let next { v["next"] = JSON(next) }
        return ["t": "result", "id": f["id"], "ok": true, "value": .object(v)]
    }

    @Test func theGridShowsWhatTheSearchGives() throws {
        let m = caughtUp()
        let f = m.shopSearch("budget")
        #expect(f["name"] == "shop.search" && f["args"] == ["query": "budget"])
        #expect(!m.shop.came)
        m.take(answer(f, [package("acme/finance-cards"), package("north/kpi-row", installed: "2.0.1", verified: true)]))
        #expect(m.shop.came && m.shop.error == nil)
        #expect(m.shop.packages.map(\.name) == ["acme/finance-cards", "north/kpi-row"])
        let p = m.shop.packages[0]
        #expect(p.short == "finance-cards" && p.author == "acme" && !p.verified)
        #expect(p.preview?.name == "A month's budget" && p.preview?.view?.title == "December budget")
        #expect(m.shop.packages[1].verified && m.shop.packages[1].installed == "2.0.1")
        #expect(m.shop.categories == ["dashboards", "charts", "finance"])
    }

    @Test func theFilterSendsTheCategoryAndTheOrder() {
        let m = caughtUp()
        let c = m.shopPick(category: "finance")
        #expect(c["args"] == ["category": "finance"])
        let s = m.shopSort(newest: true)
        #expect(s["args"] == ["category": "finance", "sort": "new"])
        let all = m.shopPick(category: nil)
        #expect(all["args"] == ["sort": "new"])
    }

    @Test func morePagesComeAsTheGridScrolls() throws {
        let m = caughtUp()
        let f = m.shopSearch()
        m.take(answer(f, [package("a/one"), package("a/two")], next: 2))
        let more = try #require(m.shopMore())
        #expect(more["args"] == ["offset": 2])
        // One at a time.
        #expect(m.shopMore() == nil && m.shop.paging)
        m.take(answer(more, [package("a/three")]))
        #expect(m.shop.packages.map(\.name) == ["a/one", "a/two", "a/three"])
        #expect(m.shop.next == nil && !m.shop.paging && m.shopMore() == nil)
    }

    @Test func anAnswerToASearchTypedOverIsLeft() {
        let m = caughtUp()
        let first = m.shopSearch("bu")
        let second = m.shopSearch("budget")
        m.take(answer(second, [package("acme/finance-cards")]))
        m.take(answer(first, [package("a/old")]))
        #expect(m.shop.packages.map(\.name) == ["acme/finance-cards"])
    }

    @Test func aShopThatCantBeReachedSaysWhy() {
        let m = caughtUp()
        let f = m.shopSearch()
        m.take(["t": "result", "id": f["id"], "ok": false, "error": ["code": "shop_unavailable", "message": "The shop didn't answer."]])
        #expect(m.shop.came && m.shop.packages.isEmpty && m.shop.error == "The shop didn't answer.")
        #expect(m.shopMore() == nil)
    }

    @Test func aTileOpensItsSheetAndAllOfItComes() throws {
        let m = caughtUp()
        let f = m.shopSearch()
        m.take(answer(f, [package("acme/finance-cards")]))
        let ask = m.shopOpen("acme/finance-cards")
        #expect(ask["name"] == "shop.package" && ask["args"] == ["name": "acme/finance-cards"])
        // The grid's first, until the rest come.
        var open = try #require(m.shop.open)
        #expect(!open.bare && open.pages.map(\.name) == ["A month's budget"])
        var whole = package("acme/finance-cards")
        if case .object(var o) = whole {
            o["license"] = "MIT"
            o["examples"] = [["name": "A month's budget", "source": "<view/>", "view": view], ["name": "A quarter's review", "source": "<view/>", "view": view]]
            whole = .object(o)
        }
        m.take(["t": "result", "id": ask["id"], "ok": true, "value": whole])
        open = try #require(m.shop.open)
        #expect(open.pages.map(\.name) == ["A month's budget", "A quarter's review"])
        #expect(open.line == "acme · 1.2.0 · For every agent of yours")
        #expect(open.canDo == ["Can read your tables"] && open.components.count == 3 && open.license == "MIT")
        #expect(shopCount(open.installs) == "1,204")
        #expect(open.page?.absoluteString == "https://loom.rip/shop/acme/finance-cards")
        #expect(shopCanDoIcon(open.canDo[0]) == "tablecells")
        m.shopClose()
        #expect(m.shop.open == nil)
    }

    @Test func aPackageTheShopDoesntHaveSaysSo() {
        let m = caughtUp()
        let ask = m.shopOpen("nobody/nothing")
        #expect(m.shop.open?.bare == true)
        m.take(["t": "result", "id": ask["id"], "ok": false, "error": ["code": "not_found", "message": "The shop has no nobody/nothing."]])
        #expect(m.shop.openError == "The shop has no nobody/nothing.")
    }

    @Test func installAndRemoveShowAtOnceAndARefusalSaysWhy() throws {
        let m = caughtUp()
        let f = m.shopSearch()
        m.take(answer(f, [package("acme/finance-cards")]))
        _ = m.shopOpen("acme/finance-cards")
        let install = m.shopInstall("acme/finance-cards")
        #expect(install["name"] == "shop.install" && install["args"] == ["name": "acme/finance-cards"])
        #expect(m.shop.going.contains("acme/finance-cards"))
        m.take(["t": "result", "id": install["id"], "ok": true, "value": ["name": "acme/finance-cards", "version": "1.2.0"]])
        #expect(m.shop.open?.installed == "1.2.0" && m.shop.packages[0].installed == "1.2.0" && m.shop.going.isEmpty)
        let remove = m.shopRemove("acme/finance-cards")
        #expect(remove["name"] == "shop.remove")
        m.take(["t": "result", "id": remove["id"], "ok": true, "value": ["removed": true]])
        #expect(m.shop.open?.installed == "")
        let again = m.shopInstall("acme/finance-cards")
        m.take(["t": "result", "id": again["id"], "ok": false, "error": ["code": "install_failed", "message": "Its signature doesn't check out."]])
        #expect(m.shop.said["acme/finance-cards"] == "Its signature doesn't check out." && m.shop.open?.installed == "")
    }

    @Test func reportSendsWhatThePersonSaid() throws {
        let m = caughtUp()
        #expect(m.shopReport("acme/finance-cards", version: "1.2.0", reason: "  ") == nil)
        let f = try #require(m.shopReport("acme/finance-cards", version: "1.2.0", reason: "It copies another package. "))
        #expect(f["name"] == "shop.report" && f["args"] == ["name": "acme/finance-cards", "version": "1.2.0", "reason": "It copies another package."])
        m.take(["t": "result", "id": f["id"], "ok": true, "value": ["reported": true]])
        #expect(m.shop.reported.contains("acme/finance-cards"))
    }

    @Test func shopChangedShowsWhatsInstalledAndAsksForTheOpenSheetAgain() throws {
        let m = caughtUp()
        let f = m.shopSearch()
        m.take(answer(f, [package("acme/finance-cards"), package("north/kpi-row", installed: "2.0.1")]))
        _ = m.shopOpen("acme/finance-cards")
        _ = m.fetches()
        m.take(["t": "event", "kind": "shop.changed", "seq": 3, "installed": "acme/finance-cards", "version": "1.2.0"])
        #expect(m.shop.packages[0].installed == "1.2.0" && m.shop.open?.installed == "1.2.0")
        #expect(m.fetches().contains { $0["name"] == "shop.package" })
        m.take(["t": "event", "kind": "shop.changed", "seq": 4, "taken_down": "north/kpi-row"])
        #expect(m.shop.packages[1].installed == "")
        // A package published shows in the search Shop has on screen.
        m.shop.showing = true
        m.take(["t": "event", "kind": "shop.changed", "seq": 5, "published": "elliot/trip-cards", "version": "1.0.0", "state": "live"])
        #expect(m.fetches().contains { $0["name"] == "shop.search" })
    }

    @Test func aReconnectAsksForWhatShopShowsAgain() {
        let m = caughtUp()
        m.shop.showing = true
        _ = m.shopOpen("acme/finance-cards")
        _ = m.fetches()
        m.take(["t": "core.conn", "state": "offline"])
        m.take(["t": "core.conn", "state": "live"])
        m.take(["t": "synced", "seq": 9])
        let sent = m.fetches().map(\.["name"])
        #expect(sent.contains("shop.search") && sent.contains("shop.package"))
    }

    // MARK: The cards

    func installCard(_ state: String, said: String = "") -> JSON {
        ["id": "shop_install_si_1", "type": "shop_install", "title": "Install acme/finance-cards", "call": "si_1",
         "name": "acme/finance-cards", "version": "1.2.0", "description": "Cards for budgets", "author": "acme", "verified": false,
         "can_do": ["Can read your tables"], "components": ["Budget", "Invoice", "CashFlow"], "preview": view, "state": JSON(state), "said": JSON(said)]
    }

    func publishCard(_ state: String) -> JSON {
        let example: JSON = ["name": "Cabins near Voss", "source": "<view><TripCard to=\"Voss\" /></view>", "view": view]
        return ["id": "shop_publish_sp_1", "type": "shop_publish", "title": "Publish elliot/trip-cards", "call": "sp_1",
                "package": ["name": "elliot/trip-cards", "version": "1.0.0", "license": "MIT", "description": "Trips at a glance.",
                            "categories": ["travel"], "components": ["TripCard", "Itinerary"], "caps": ["logic": false, "actions": [], "data": "none"],
                            "can_do": ["Only draws: no actions, no data"], "examples": [example], "problems": []],
                "previews": [example, example], "state": JSON(state), "said": ""]
    }

    func reply(_ card: JSON) -> JSON {
        ["id": "msg_9", "conversation": "c_1", "role": "agent", "at": 1_795_187_000_000, "blocks": [["kind": "card", "card": card]]]
    }

    func shown(_ m: Model) throws -> Card {
        let msg = try #require(m.shown.first { $0.id == "msg_9" })
        return try #require(msg.blocks.compactMap(\.card).first)
    }

    @Test func theInstallCardReadsThePackageAndHowItStands() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(installCard("asking"))])
        let c = try shown(m)
        let s = try #require(c.shopInstall)
        #expect(c.message == "msg_9" && c.state == "asking")
        #expect(s.short == "finance-cards" && s.line == "acme · 1.2.0 · Budget, Invoice, CashFlow")
        #expect(s.canDo == ["Can read your tables"] && s.preview?.title == "December budget")
        #expect(shopLetters(s.name) == "FC")
        came(m, [reply(installCard("installed"))])
        #expect(try shown(m).shopInstall?.installedLine == "Installed · 3 components")
        came(m, [reply(installCard("failed", said: "Its signature doesn't check out."))])
        #expect(try shown(m).said == "Its signature doesn't check out.")
    }

    @Test func installAndNotNowAnswerTheCard() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(installCard("asking"))])
        let yes = m.shopInstallAnswer(message: "msg_9", card: "shop_install_si_1", install: true)
        #expect(yes["name"] == "shop.install_answer" && yes["args"] == ["message": "msg_9", "card": "shop_install_si_1", "answer": "install"])
        #expect(try shown(m).sending)
        m.take(["t": "result", "id": yes["id"], "ok": false, "error": ["code": "not_now", "message": "That card's been answered."]])
        let c = try shown(m)
        #expect(!c.sending && c.error == "That card's been answered.")
        let no = m.shopInstallAnswer(message: "msg_9", card: "shop_install_si_1", install: false)
        #expect(no["args"]["answer"] == "not_now")
        #expect(try shown(m).error.isEmpty)
    }

    @Test func thePublishCardReadsThePackageAsItWillBe() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(publishCard("asking"))])
        let s = try #require(try shown(m).shopPublish)
        #expect(s.short == "trip-cards" && s.author == "elliot" && s.line == "elliot/trip-cards · 1.0.0 · MIT")
        #expect(s.components == ["TripCard", "Itinerary"] && s.onlyDraws && s.previews.count == 2)
        #expect(s.examples.first?.source == "<view><TripCard to=\"Voss\" /></view>")
        let publish = m.shopPublishAnswer(message: "msg_9", card: "shop_publish_sp_1", publish: true)
        #expect(publish["name"] == "shop.publish_answer" && publish["args"] == ["message": "msg_9", "card": "shop_publish_sp_1", "answer": "publish"])
        let no = m.shopPublishAnswer(message: "msg_9", card: "shop_publish_sp_1", publish: false)
        #expect(no["args"]["answer"] == "not_now")
    }

    func linkCard(_ state: String, said: String, code: String = "") -> JSON {
        ["id": "shop_link_sl_1", "type": "shop_link", "title": "Link this loom to the shop", "call": "sl_1", "agent": "a_1",
         "state": JSON(state), "said": JSON(said), "code": JSON(code)]
    }

    @Test func theLinkCardSaysHowTheLinkStandsAndOpensLoomRip() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(linkCard("waiting", said: "Waiting for your yes to this loom on loom.rip", code: "KQ4M-7TXD"))])
        let c = try shown(m)
        #expect(c.type == "shop_link" && c.linkCode == "KQ4M-7TXD" && c.said == "Waiting for your yes to this loom on loom.rip")
        #expect(!shopLinkFailed(c.state) && shopLinkButtons(c.state).map(\.label) == ["Check again", "Open loom.rip"])
        let open = m.shopLinkAnswer(message: "msg_9", card: "shop_link_sl_1", answer: "open")
        #expect(open["name"] == "shop.link_answer" && open["args"] == ["message": "msg_9", "card": "shop_link_sl_1", "answer": "open"])
        #expect(try shown(m).sending)
        m.take(["t": "result", "id": open["id"], "ok": true, "value": ["state": "waiting", "url": "https://loom.rip/shop/link?code=KQ4M7TXD"]])
        #expect(m.toBrowse?.absoluteString == "https://loom.rip/shop/link?code=KQ4M7TXD")
        #expect(try !shown(m).sending)
        came(m, [reply(linkCard("expired", said: "The code ran out before you said yes"))])
        let ended = try shown(m)
        #expect(shopLinkFailed(ended.state) && ended.linkCode.isEmpty)
        #expect(shopLinkButtons(ended.state) == [ShopLinkButton(label: "Get a new code", answer: "open", primary: true)])
        #expect(shopLinkButtons("linked").isEmpty)
    }

    @Test func editSendsThePersonsChangesAsThePackage() throws {
        let m = caughtUp()
        m.select("a_1")
        came(m, [reply(publishCard("asking"))])
        let s = try #require(try shown(m).shopPublish)
        let asks = m.shopEditOpen(message: "msg_9", card: "shop_publish_sp_1")
        // The person's saved components, and the shop's categories it hasn't had yet.
        #expect(asks.map(\.["name"]) == ["shop.components", "shop.search"])
        m.take(["t": "result", "id": asks[0]["id"], "ok": true, "value": ["components": [["name": "TripCard", "agent": "a_1", "at": 1], ["name": "PackingList", "agent": "a_2", "at": 2]]]])
        #expect(m.shop.saved?.map(\.name) == ["TripCard", "PackingList"])
        let package = shopEdited(name: "elliot/trip-cards-2 ", version: "1.1.0", license: "MIT", description: " Trips. ", categories: ["travel", "fun"], components: ["TripCard"], examples: s.examples)
        #expect(package == ["name": "trip-cards-2", "version": "1.1.0", "license": "MIT", "description": "Trips.", "categories": ["travel", "fun"], "components": ["TripCard"],
                            "examples": [["name": "Cabins near Voss", "source": "<view><TripCard to=\"Voss\" /></view>"]]])
        let f = try #require(m.shopEditPublish(package))
        #expect(f["name"] == "shop.publish_answer")
        #expect(f["args"] == ["message": "msg_9", "card": "shop_publish_sp_1", "answer": "publish", "package": package])
        // Once is enough while it's on its way.
        #expect(m.shopEditPublish(package) == nil)
        // What the checks refuse shows in the form, which stays open.
        m.take(["t": "result", "id": f["id"], "ok": false, "error": ["code": "bad_request", "message": "TripCard isn't one of your saved components."]])
        #expect(m.shop.edit?.error == "TripCard isn't one of your saved components." && m.shop.edit?.sending == false)
        let again = try #require(m.shopEditPublish(package))
        m.take(["t": "result", "id": again["id"], "ok": true, "value": ["ok": true]])
        #expect(m.shop.edit == nil)
    }

    @Test func shopLinksNameAPackage() throws {
        #expect(shopLinked(try #require(URL(string: "loom://shop/acme/finance-cards"))) == "acme/finance-cards")
        #expect(shopLinked(try #require(URL(string: "loom://shop/acme"))) == nil)
        #expect(shopLinked(try #require(URL(string: "loom://add?code=K7QF"))) == nil)
        #expect(shopLinked(try #require(URL(string: "https://loom.rip/shop/acme/finance-cards"))) == nil)
    }

    @Test func aShopLinkOpensShopWithItsSheet() async throws {
        let session = try await sampleSession()
        session.opened(try #require(URL(string: "loom://shop/acme/finance-cards")))
        #expect(session.model.shop.link == "acme/finance-cards")
        // Spools takes it: Shop opens with its sheet, which the sample fills in.
        let link = try #require(session.model.shop.link)
        session.model.shop.link = nil
        session.send(session.model.shopOpen(link))
        session.flush()
        #expect(await eventually { session.model.shop.open?.examples.count == 2 })
        #expect(session.model.shop.open?.short == "finance-cards")
    }

    @Test func theSampleInstallsAndAnswersItsCards() async throws {
        let session = try await sampleSession()
        let m = session.model
        session.send(m.shopSearch())
        session.flush()
        #expect(await eventually { m.shop.came })
        #expect(m.shop.packages.count == Sample.shopPage && m.shop.next == Sample.shopPage)
        #expect(m.shop.packages.first { $0.name == "north/kpi-row" }?.installed == "2.0.1")
        session.send(m.shopMore())
        session.flush()
        #expect(await eventually { m.shop.packages.count == Sample.shopPackages.count })
        session.send(m.shopInstall("acme/finance-cards"))
        session.flush()
        #expect(await eventually { m.shop.packages.first { $0.name == "acme/finance-cards" }?.installed == "1.2.0" })
    }
}
