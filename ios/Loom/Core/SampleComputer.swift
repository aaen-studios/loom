import Foundation
import UIKit

/// What the sample keeps of agents' computers: which are awake, whether the person has
/// one, and what they typed into its Writer, which its screen shows.
struct SampleComputer {
    var awake: Set<String> = []
    var person: Set<String> = []
    var typed = "Notes from Tuesday"
}

extension SampleCore {
    /// `computer.watch`, `computer.take`, `computer.give` and `computer.input`, as an
    /// instance answers them (protocol.md, "Agent computers").
    func computerCmd(_ f: JSON) {
        let args = f["args"]
        let agent = args["agent"].text
        switch f["name"].text {
        case "computer.watch":
            guard args["on"].bool != false else {
                tell(["t": "result", "id": f["id"], "ok": true, "value": .object(computerState(agent))])
                return
            }
            if computer.awake.contains(agent) {
                tell(["t": "result", "id": f["id"], "ok": true, "value": .object(computerState(agent))])
                drawScreen(agent)
                return
            }
            var waking = computerState(agent)
            waking["state"] = "waking"
            tell(["t": "result", "id": f["id"], "ok": true, "value": .object(waking)])
            later(0.8) { [self] in
                computer.awake.insert(agent)
                tell(computerFrame(agent))
                drawScreen(agent)
            }
        case "computer.take", "computer.give":
            if f["name"].text == "computer.take" {
                computer.person.insert(agent)
            } else {
                computer.person.remove(agent)
            }
            tell(["t": "result", "id": f["id"], "ok": true, "value": .object(computerState(agent))])
            tell(computerFrame(agent))
        case "computer.input":
            tell(["t": "result", "id": f["id"], "ok": true, "value": [:]])
            switch args["kind"].text {
            case "text": computer.typed += args["text"].text
            case "key" where args["key"].text == "Backspace": _ = computer.typed.popLast()
            case "key" where args["key"].text == "Enter": computer.typed += "\n"
            default: return
            }
            drawScreen(agent)
        default:
            break
        }
    }

    private func computerState(_ agent: String) -> [String: JSON] {
        ["agent": JSON(agent), "available": true, "why": "", "state": JSON(computer.awake.contains(agent) ? "running" : "asleep"),
         "person": JSON(computer.person.contains(agent)), "asked": ""]
    }

    private func computerFrame(_ agent: String) -> JSON {
        var f = computerState(agent)
        f["t"] = "computer.state"
        return .object(f)
    }

    /// A picture of a desktop with Writer open, and what the person typed in it.
    private func drawScreen(_ agent: String) {
        let size = CGSize(width: 1280, height: 800)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let typed = computer.typed
        let jpeg = UIGraphicsImageRenderer(size: size, format: format).jpegData(withCompressionQuality: 0.8) { c in
            UIColor(red: 0.16, green: 0.22, blue: 0.33, alpha: 1).setFill()
            c.fill(CGRect(origin: .zero, size: size))
            UIColor(white: 0.12, alpha: 1).setFill()
            c.fill(CGRect(x: 0, y: 0, width: 1280, height: 28))
            func text(_ s: String, _ at: CGPoint, _ size: CGFloat, _ color: UIColor, width: CGFloat = 1000) {
                (s as NSString).draw(in: CGRect(origin: at, size: CGSize(width: width, height: 600)),
                                     withAttributes: [.font: UIFont.systemFont(ofSize: size), .foregroundColor: color])
            }
            text("Applications", CGPoint(x: 12, y: 5), 14, .white)
            text("10:42", CGPoint(x: 1220, y: 5), 14, .white)
            // Writer's window.
            UIColor(white: 0.93, alpha: 1).setFill()
            c.fill(CGRect(x: 120, y: 70, width: 1040, height: 680))
            UIColor(white: 0.85, alpha: 1).setFill()
            c.fill(CGRect(x: 120, y: 70, width: 1040, height: 34))
            text("Untitled 1 — LibreOffice Writer", CGPoint(x: 140, y: 78), 15, .darkGray)
            UIColor.white.setFill()
            c.fill(CGRect(x: 330, y: 140, width: 620, height: 590))
            text(typed + "|", CGPoint(x: 380, y: 190), 22, .black, width: 520)
        }
        tell(Picture(head: ["t": "computer.frame", "agent": JSON(agent), "width": 1280, "height": 800], jpeg: jpeg))
    }
}
