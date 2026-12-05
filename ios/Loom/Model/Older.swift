import Foundation

// A server older than the app (protocol.md, "A newer app, an older server"). An app
// updates before the server it reaches can, and a command that server doesn't have yet
// is refused with `unknown_command`. For what's optional, such as Settings' Usage counts,
// the app notes the command, says nothing, and leaves out what needs it; it asks again
// once it connects anew, since the server may have been updated in between. Any other
// refusal is said as it always was.

extension Model {
    /// Whether `f`, the answer to the command `name`, says this server doesn't have it.
    /// It's noted, so what needs it is left out.
    func lacksCommand(_ name: String, _ f: JSON) -> Bool {
        guard f["error"]["code"].text == "unknown_command" else { return false }
        lacking.insert(name)
        return true
    }

    /// Whether this server has the command `name`, as far as the app knows.
    func hasCommand(_ name: String) -> Bool {
        !lacking.contains(name)
    }

    /// A new connection: the server may have been updated since, so nothing is lacking
    /// until it says so again.
    func olderWelcome() {
        lacking = []
    }
}
