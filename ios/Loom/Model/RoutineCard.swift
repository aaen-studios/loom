import Foundation

// The card loom puts in an agent's reply when it makes or changes a routine (docs/routines.md,
// "Routines"), as desktop/src/model/routine_card.rs reads it: its name, whether it's on,
// where it posts, and what it will cost: when it runs, what its gate wakes its agent for
// and checks, and the day in a line. Open goes to its page; Test the gate runs its gate
// once (`routine.test`) and shows how it went on the card; one that runs often and wakes
// its agent each time offers Add a gate, a message from the person; Details shows its
// prompt. While the person's routines are loaded, the card shows the routine as it is now,
// not as it was made.

/// What a routine card carries beside its frame (its title, `routine`, `agent` and
/// `badge` are the card's own).
struct RoutineCard: Equatable, Sendable {
    var on = true
    /// Where it posts: "Routine · posts in this chat".
    var posts = ""
    var estimate = RoutineEstimate()
    var prompt = ""
    /// Its own script, for Details (LOO-455).
    var script = ""
    /// Whether it asks Keep or Change: one an agent just made, not kept yet.
    var asks = false
    /// The test its agent ran of its script before making it, which shows until Test the
    /// gate runs it again.
    var tested: RoutineTest?
    /// Whether Details is open, and how Test the gate went, once it's run.
    var details = false
    var test: RoutineTest?

    init(_ c: JSON) {
        on = c["on"].bool ?? true
        posts = c["posts"].text
        estimate = RoutineEstimate(c)
        prompt = c["prompt"].text
        script = c["script"].text
        asks = c["state"].text == "new"
        if !c["tested"].isNull { tested = RoutineTest(c["tested"]) }
    }
}

/// The answers to Test the gate, on a routine card, by routine.
let routineCardTest = "app.routine_card_test:"

/// What Add a gate sends, as the person, in the chat the card is in.
func addGateMessage(_ title: String) -> String {
    "Add a gate to the routine \(title), so it wakes you only when there's something new, and keep it to the hours it's needed."
}

/// What Change, on a new routine's card, puts in the composer, for the person to say what
/// to change.
func changeRoutineWords(_ title: String) -> String {
    "Change the routine \(title): "
}

extension Model {
    /// Routine card `c` with its routine as it is now, while the person's routines are
    /// loaded, and its Details and test.
    func routineCardNow(_ c: inout Card) {
        guard var r = c.routineCard else { return }
        if let now = routineList.first(where: { $0.id == c.routine }) {
            c.title = now.name
            r.on = now.on
            r.prompt = now.prompt
            if !now.estimate.isEmpty { r.estimate = now.estimate }
        }
        r.details = routineCardDetails.contains(c.routine)
        r.test = routineCardTests[c.routine] ?? r.tested
        c.routineCard = r
    }

    /// Test the gate, on routine `routine`'s card: its gate runs once, as it's kept.
    func testRoutineCard(_ routine: String) -> JSON {
        routineCardTests[routine] = RoutineTest()
        return ["t": "cmd", "id": JSON("\(routineCardTest)\(routine)"), "name": "routine.test", "args": ["id": JSON(routine)]]
    }

    /// Keep, on a new routine's card in `message`: the card says it's kept, on every
    /// device (`routine.keep`).
    func keepRoutineCard(message: String, card: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.routine_keep")), "name": "routine.keep", "args": ["message": JSON(message), "card": JSON(card)]]
    }

    /// Details, on routine `routine`'s card: opens it, or closes it.
    func toggleRoutineCard(_ routine: String) {
        if routineCardDetails.remove(routine) == nil { routineCardDetails.insert(routine) }
    }

    /// Add a gate, on the card of the routine `title`: the person's message asking its
    /// agent for one, in the chat the card is in.
    func addGate(_ title: String) -> JSON? {
        guard let agent = selected else { return nil }
        var frame: [String: JSON] = ["t": "send", "agent": JSON(agent), "text": JSON(addGateMessage(title))]
        if let room {
            frame.removeValue(forKey: "agent")
            frame["conversation"] = JSON(room)
        } else if let shown = conversation {
            frame["conversation"] = JSON(shown)
        }
        return .object(frame)
    }

    /// Test the gate's answer, or why it couldn't run. Gives whether it was one.
    func routineCardResult(_ id: String, _ f: JSON, error: String?) -> Bool {
        guard id.hasPrefix(routineCardTest) else { return false }
        let routine = String(id.dropFirst(routineCardTest.count))
        if let error {
            var t = RoutineTest()
            t.status = "failed"
            t.said = error
            routineCardTests[routine] = t
        } else {
            routineCardTests[routine] = RoutineTest(f["value"])
        }
        return true
    }
}
