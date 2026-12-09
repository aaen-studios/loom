import Foundation

/// Who has the mouse and keys on one of the person's PCs (LOO-858, docs/accounts.md,
/// "The mouse and keys"), as the instance's `control.state` says, for the chat's bar with
/// Stop. The phone lends nothing itself; the core decides it all.
struct PcHeld: Equatable {
    var device: String
    var deviceName: String
    var agent: String
    /// The app it's in, or "" for all of the PC.
    var app: String
    /// The person is using the PC themselves, so the agent waits.
    var paused: Bool

    /// "Using Desk PC", or that it waits while the person uses it.
    var words: String {
        paused ? "Waiting on \(deviceName)" : "Using \(deviceName)"
    }
}

extension Model {
    /// `control.state`. Whether `f` was one.
    func pcFrame(_ f: JSON) -> Bool {
        guard f["t"].text == "control.state" else { return false }
        let device = f["device"].text
        pcHeld.removeAll { $0.device == device }
        let agent = f["agent"].text
        if !agent.isEmpty {
            pcHeld.append(PcHeld(device: device, deviceName: f["device_name"].text, agent: agent, app: f["app"].text, paused: f["paused"].bool ?? false))
        }
        return true
    }

    /// The PC `agent` has the mouse and keys on, for its chat.
    func pcHeld(_ agent: String) -> PcHeld? {
        pcHeld.first { $0.agent == agent }
    }

    /// Stop, from the phone, for the agent on the PC `device`.
    func stopPc(_ device: String) -> JSON {
        ["t": "cmd", "id": JSON("app.control_stop.\(device)"), "name": "control.stop", "args": ["device": JSON(device)]]
    }
}
