import Foundation
import Testing
@testable import Loom

// Files in views (docs/weft-spec.md, "Files"): a file field and a box that takes files
// read from the tree, what each takes, and the files picked going up and on as what
// takes them says, as desktop/src/weft/mod.rs and model.rs have it.

@MainActor
struct WeftFilesTests {
    private let photo: JSON = ["file": "aa", "name": "IMG_1.jpg", "mime": "image/jpeg", "size": 9, "w": 4, "h": 3]

    private func opened() -> Model {
        let m = caughtUp()
        m.select("a_1")
        return m
    }

    @Test func aFileFieldAndBoxesThatTakeADropRead() throws {
        let tree: JSON = ["t": "box", "id": "n0", "c": [
            ["t": "box", "id": "n1", "form": ["action": "reply"], "c": [
                ["t": "input", "id": "n2", "kind": "file", "name": "receipt", "accept": "image/*", "value": [photo]],
            ]],
            ["t": "box", "id": "n3", "drop": ["accept": ".csv", "multiple": false, "press": ["action": "agent", "value": "the export"]], "c": []],
            ["t": "box", "id": "n4", "drop": ["on": "h1"], "c": []],
        ]]
        let v = try #require(WeftView(["id": "split", "v": 2, "title": "Split", "tree": tree]))
        let field = v.tree.c[0].c[0]
        guard case .input(let i) = field.kind else { Issue.record("not a field"); return }
        #expect(i.kind == "file" && i.accept == "image/*" && !i.multiple)
        #expect(i.files == [photo])
        #expect(i.value == "")
        // Its picture is fetched to draw small, and its form sends its files.
        #expect(v.pictures == ["aa"])
        var fields: [WField] = []
        v.tree.c[0].fields(&fields)
        #expect(fields == [WField(node: "n2", name: "receipt", start: .array([photo]))])
        #expect(replyLines([("receipt", [["name": "a.jpg"], ["name": "b.jpg"]])]) == "receipt: a.jpg, b.jpg")
        // A box without a script sends an action with them; one with a script, its handler.
        #expect(v.tree.c[1].drop == WDrop(["accept": ".csv", "multiple": false, "press": ["action": "agent", "value": "the export"]]))
        #expect(v.tree.c[1].drop?.to == .action("agent", "the export"))
        #expect(v.tree.c[1].drop?.multiple == false)
        #expect(v.tree.c[2].drop?.to == .handler("h1"))
        #expect(v.tree.c[2].drop?.multiple == true)
        #expect(v.tree.c[0].drop == nil)
        // What takes them goes to the app and back as it says.
        for to in [WFilesTo.handler("h1"), .keep("photos"), .form, .action("reply", .null)] {
            #expect(WFilesTo(to.json) == to)
        }
    }

    @Test func aFieldTakesTheFilesItSaysItTakes() throws {
        #expect(WeftFiles.accepts("image/*, .csv", name: "IMG_1.HEIC"))
        #expect(WeftFiles.accepts("image/*,.csv", name: "march.csv"))
        #expect(!WeftFiles.accepts("image/*,.csv", name: "notes.txt"))
        #expect(WeftFiles.accepts("application/json", name: "a.json"))
        #expect(WeftFiles.accepts("", name: "anything.bin"))
        #expect(WeftFiles.hint("image/*", multiple: false, placeholder: "") == "Choose a photo")
        #expect(WeftFiles.hint("image/*", multiple: true, placeholder: "") == "Choose photos")
        #expect(WeftFiles.hint(".csv", multiple: false, placeholder: "") == "Choose a file")
        #expect(WeftFiles.hint("", multiple: true, placeholder: "Add receipts") == "Add receipts")
        #expect(WeftFiles.said([photo]) == "IMG_1.jpg")
        #expect(WeftFiles.said([photo, photo]) == "2 photos")
        #expect(WeftFiles.said([photo, ["name": "a.csv", "mime": "text/csv"]]) == "2 files")
        // The menu offers photos only where it takes them.
        #expect(WeftFiles.takesPhotos(""))
        #expect(WeftFiles.takesPhotos(".jpg"))
        #expect(!WeftFiles.takesPhotos(".csv,application/json"))
        #expect(WeftFiles.types("") == [.item])
        #expect(WeftFiles.types("image/*,.csv") == [.image, .commaSeparatedText])
        // One unless it takes more, ten at most, 25 MB at most each.
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("weft-files-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let paths = (0..<12).map { dir.appendingPathComponent("p\($0).jpg").path }
        for p in paths { FileManager.default.createFile(atPath: p, contents: Data([1, 2, 3])) }
        let csv = dir.appendingPathComponent("a.csv").path
        FileManager.default.createFile(atPath: csv, contents: Data([1]))
        #expect(WeftFiles.taken(paths + [csv], accept: "image/*", multiple: true).count == 10)
        #expect(WeftFiles.taken([csv] + paths, accept: "image/*", multiple: false) == [paths[0]])
        #expect(WeftFiles.taken(paths + ["/nowhere/x.jpg"], accept: "", multiple: true).count == 10)
    }

    @Test func aViewsFilesGoUpThenOnAsWhatTakesThemSays() throws {
        let m = opened()
        let spec = { (to: JSON) -> JSON in ["key": "ui_1", "node": "n2", "accept": "image/*", "multiple": true, "to": to] }
        // Each goes up as the composer's do.
        let frames = m.viewUpload(message: "m_1", view: "split", spec: spec(["handler": "h1"]), paths: ["/p/a.jpg", "/p/b.csv"])
        #expect(frames.count == 2)
        #expect(frames[0]["t"] == "file.upload")
        #expect(frames[1]["path"] == "/p/b.csv")
        m.take(["t": "core.file", "id": frames[0]["id"], "file": ["file": "aa", "name": "a.jpg", "mime": "image/jpeg", "size": 9, "width": 4, "height": 3]])
        #expect(m.weft.given.isEmpty, "not until they're all up")
        m.take(["t": "core.file", "id": frames[1]["id"], "file": ["file": "bb", "name": "b.csv", "mime": "text/csv", "size": 5]])
        let u = try #require(m.weft.given.last)
        m.weft.given = []
        #expect(m.attachments.isEmpty, "they aren't the composer's")
        #expect(u.files == [["file": "aa", "name": "a.jpg", "mime": "image/jpeg", "size": 9, "w": 4, "h": 3], ["file": "bb", "name": "b.csv", "mime": "text/csv", "size": 5]])
        #expect(u.local == ["aa": "/p/a.jpg"])
        // A handler hears them; a kept field keeps them; a form's field holds them.
        let heard = try #require(m.viewGiven(u))
        #expect(heard["name"] == "view.event")
        #expect(heard["args"]["handler"] == "h1")
        #expect(heard["args"]["value"].array.map { $0["file"] } == ["aa", "bb"])
        var kept = u
        kept.spec = spec(["keep": "photos"])
        let k = try #require(m.viewGiven(kept))
        #expect(k["name"] == "view.keep")
        #expect(k["args"]["name"] == "photos")
        var form = u
        form.spec = spec(["form": true])
        #expect(m.viewGiven(form) == nil)
        // A box without a script sends its action with them: to the agent, or as the answer.
        var agent = u
        agent.spec = spec(["action": "agent", "value": "the export"])
        let a = try #require(m.viewGiven(agent))
        #expect(a["name"] == "view.action")
        #expect(a["args"]["node"] == "n2")
        #expect(a["args"]["value"] == "the export")
        #expect(a["args"]["files"].array.count == 2)
        var reply = u
        reply.spec = spec(["action": "reply", "value": .null])
        let r = try #require(m.viewGiven(reply))
        #expect(r["t"] == "send")
        #expect(r["text"] == "a.jpg, b.csv")
        #expect(r["answer"]["files"].array.first?["file"] == "aa")
        // In the app open on its own, it's the app's.
        var app = u
        app.app = "app_1"
        let inApp = try #require(m.viewGiven(app))
        #expect(inApp["args"]["app"] == "app_1")
        #expect(inApp["args"]["message"] == .null)
        // One that didn't go up says so, and the rest still go.
        let more = m.viewUpload(message: "m_1", view: "split", spec: spec(["form": true]), paths: ["/p/a.jpg", "/p/c.jpg"])
        m.take(["t": "core.file", "id": more[0]["id"], "error": ["message": "too big"]])
        m.take(["t": "core.file", "id": more[1]["id"], "file": ["file": "cc", "name": "c.jpg", "mime": "image/jpeg", "size": 9]])
        #expect(m.weft.given.last?.files.count == 1)
        #expect(m.notice == "1 of the files didn't go up.")
        #expect(m.viewUpload(message: "m_1", view: "split", spec: spec(["form": true]), paths: []).isEmpty)
    }

    @Test func filesGivenBackReachTheFieldTheyWerePickedIn() {
        let ui = WeftUi()
        WeftUi.hold(ui)
        WeftUi.give(ui.id, node: "n2", files: [photo], local: ["aa": "/p/a.jpg"])
        #expect(ui.values["n2"] == .array([photo]))
        #expect(ui.local["aa"] == "/p/a.jpg")
        // A view no longer drawn is let go.
        WeftUi.give("gone", node: "n2", files: [photo], local: [:])
    }
}
