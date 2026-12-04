import Foundation

// A turn that failed (docs/agents-that-do-things.md, "When a turn fails"), as desktop/src/model/run_failed.rs
// works it out: loom's `run_failed` card at the end of the reply, its why in one line,
// what the program said behind Details, and its buttons: Try again (`run.retry`), Sign in
// (the program under Brains), Switch brain (the chat's brain picker) and New session
// (`conversation.create`). Once it's tried again the instance says so on the card
// (`message.updated`), and it keeps its line with no buttons.

/// The id Try again's command goes as, before the reply's id.
let runRetryAnswer = "app.run_retry:"

/// One of a failed reply's buttons.
enum FailedAction: String, CaseIterable {
    case retry
    case signIn = "sign_in"
    case switchBrain = "switch"
    case newSession = "new"

    var label: String {
        switch self {
        case .retry: "Try again"
        case .signIn: "Sign in"
        case .switchBrain: "Switch brain"
        case .newSession: "New session"
        }
    }
}

extension Card {
    /// A run_failed card's buttons, the main one first.
    var failedActions: [FailedAction] { actions.compactMap(FailedAction.init(rawValue:)) }
}

extension Model {
    /// Try again, on reply `message`'s card: the person's message goes to the agent again.
    func retryFailed(_ message: String) -> JSON {
        retryErrors[message] = nil
        retrySending.insert(message)
        return ["t": "cmd", "id": JSON("\(runRetryAnswer)\(message)"), "name": "run.retry", "args": ["message": JSON(message)]]
    }

    /// New session, on a failed reply's card: a new chat with `agent`.
    func newSession(with agent: String) -> JSON {
        ["t": "cmd", "id": JSON(id("app.fresh")), "name": "conversation.create", "args": ["agent": JSON(agent)]]
    }

    /// Try again's answer: the card's own message.updated says it went, and a refusal
    /// shows on the card, which keeps its buttons.
    func takeRetryAnswer(_ id: String, error: String?) {
        let message = String(id.dropFirst(runRetryAnswer.count))
        retrySending.remove(message)
        if let error { retryErrors[message] = error }
    }
}
