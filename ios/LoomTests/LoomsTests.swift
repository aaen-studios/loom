import Foundation
import Testing
@testable import Loom

/// Several looms on one phone (LOO-811): each its own session and folder, adding one
/// beside the first, switching, notifications that say which loom, and signing out of
/// one alone.
@MainActor
struct LoomsTests {
    @Test func aLoomIsNamedByItsAddress() {
        #expect(Looms.host("https://home.tail0c1d.ts.net") == "home.tail0c1d.ts.net")
        #expect(Looms.host("http://10.0.0.4:8787/") == "10.0.0.4:8787")
        #expect(Looms.host("") == nil)
        #expect(Looms.isDir("servers/2") && Looms.isDir("servers/12"))
        #expect(!Looms.isDir("") && !Looms.isDir("servers/") && !Looms.isDir("servers/../x") && !Looms.isDir("other/2"))
    }

    @Test func theLoomsAreKeptAsTheDesktopKeepsThem() {
        let (dirs, last) = (Looms.keptDirs(), Looms.lastDir())
        defer {
            Looms.keep(dirs: dirs)
            Looms.keep(last: last)
        }
        Looms.keep(dirs: ["servers/2", "servers/4"])
        Looms.keep(last: "servers/4")
        #expect(Looms.keptDirs() == ["servers/2", "servers/4"] && Looms.lastDir() == "servers/4")
        // Anything but a folder the app made for a loom is passed over.
        try? "servers/2\n../x\nservers/\n\nservers/3".write(to: Session.dataFolder().appendingPathComponent("server-list"), atomically: true, encoding: .utf8)
        #expect(Looms.keptDirs() == ["servers/2", "servers/3"])
        Looms.keep(last: "/etc")
        #expect(Looms.lastDir() == "")
    }

    @Test func itsYarnComesFromItsAddressAsTheDesktopsDoes() {
        // desktop/src/app.rs's `server_name`: no scheme, no closing slash.
        #expect(Yarn.name("https://loom.example.com/") == "loom.example.com")
        #expect(Yarn.name("http://10.0.0.4:8787") == "10.0.0.4:8787")
        // FNV-1a, as `thread::seed_of`.
        #expect(Yarn.seed("") == 0xcbf2_9ce4_8422_2325)
        #expect(Yarn.seed("a") == 0xaf63_dc4c_8601_ec8c)
        #expect(Yarn.seed("loom.example.com") == Yarn.seed(Yarn.name("https://loom.example.com")))
    }

    @Test func aNotificationNamesItsLoomWhileThereAreSeveral() {
        #expect(Notifications.titled("Ops", label: "work") == "work · Ops")
        #expect(Notifications.titled("Ops", label: nil) == "Ops")
        #expect(Notifications.titled("", label: "work") == "work")
    }

    @Test func aNotificationIsFromTheLoomThatSentIt() {
        // One a core showed says its loom's folder.
        let shown = Said(["agent": "a_1", "conversation": "c_1", "loom": "servers/2"])
        #expect(!shown.pushed && shown.from(loom: "servers/2", instance: nil) && !shown.from(loom: "", instance: nil))
        // A push says its instance, as loom://chat links name it.
        let pushed = Said(["aps": ["alert": ["title": "Ops"]], "loom": ["kind": "reply", "conversation": "c_9", "instance": "8f2c41d09a7be310"]])
        #expect(pushed.pushed && pushed.conversation == "c_9")
        #expect(pushed.from(loom: "servers/2", instance: "8f2c41d09a7be310") && !pushed.from(loom: "", instance: "66687aadf862bd77"))
        // An instance before 0.7.4 doesn't say: it's the first loom's.
        let older = Said(["loom": ["kind": "approval", "call": "tc_1"]])
        #expect(older.call == "tc_1" && older.from(loom: "", instance: "66687aadf862bd77") && !older.from(loom: "servers/2", instance: "8f2c41d09a7be310"))
    }

    @Test func aLoomAddedComesOnScreenBesideTheFirstAndSigningOutTakesItAlone() async throws {
        Looms.keep(dirs: [])
        Looms.keep(last: "")
        let looms = Looms(sample: true)
        defer {
            Looms.keep(dirs: [])
            Looms.keep(last: "")
        }
        let first = looms.current
        try #require(await eventually { first.model.synced && first.model.server == "https://loom.example.com" })
        #expect(looms.listed.count == 1 && !looms.several && first.label == nil)

        // Add a loom: a core of its own, in a new folder, signed out.
        looms.startAdding()
        let added = try #require(looms.adding)
        #expect(added.dir == "servers/2" && added !== first && looms.sessions.count == 1)
        try #require(await eventually { added.model.conn == .signedOut })
        added.send(added.model.login(server: "https://work.example.com", username: "sam", password: "a password", device: Session.device))

        // Once it's in, it's listed, kept and on screen, and the first stays signed in.
        try #require(await eventually { looms.adding == nil && looms.here == "servers/2" })
        #expect(looms.sessions.map(\.dir) == ["", "servers/2"])
        #expect(looms.several && looms.current === added && first.model.conn != .signedOut)
        #expect(looms.name(added) == "work.example.com" && looms.line(added) == "sam · work.example.com")
        // Notifications say which loom, and only the one on screen reads what's open.
        #expect(added.label == "work.example.com" && first.label == "loom.example.com")
        #expect(!added.model.unseen && first.model.unseen)

        // Switching signs nothing out.
        looms.show("")
        #expect(looms.current === first && added.model.conn != .signedOut)
        looms.rename(added, to: "work")
        #expect(looms.name(added) == "work" && added.label == "work")
        looms.rename(added, to: "")
        #expect(looms.name(added) == "work.example.com")

        // Signing out of the one on screen takes it alone, with its folder.
        looms.show("servers/2")
        looms.signOut()
        try #require(await eventually { looms.sessions.count == 1 })
        #expect(looms.here == "" && first.model.conn != .signedOut && !looms.several)
        #expect(!FileManager.default.fileExists(atPath: Session.dataFolder().appendingPathComponent("servers/2").path))
    }

    @Test func cancellingAddALoomForgetsItsFolder() async throws {
        Looms.keep(dirs: [])
        let looms = Looms(sample: true)
        looms.startAdding()
        let added = try #require(looms.adding)
        try #require(await eventually { added.model.conn == .signedOut })
        looms.cancelAdding()
        #expect(looms.adding == nil && looms.sessions.count == 1)
        #expect(!FileManager.default.fileExists(atPath: Session.dataFolder().appendingPathComponent(added.dir).path))
    }
}
