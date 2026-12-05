//! Access on a card (docs/agents-that-do-things.md, "Access on a card"): loom's `access`
//! card in an agent's reply, for one of a device's tools that's off, while the agent's
//! call waits. Only the device the tool is on can allow it, so this device draws Allow,
//! Ask each time and Not now only when it's the card's `device`, and Not now alone
//! elsewhere. A button sends `access.answer` with the card's `device`, `tool` and
//! `host`, for the core to turn the tool on here first. Once it's answered, or the turn
//! ended first, the instance says so on the card, and it keeps one line.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::{s, CardBody, Message, Model};

/// One of the card's buttons, and the answer it sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Allow,
    Ask,
    /// Just this file, on a folder's card.
    Once,
    NotNow,
}

impl Answer {
    fn of(name: &str) -> Option<Answer> {
        match name {
            "allow" => Some(Answer::Allow),
            "ask" => Some(Answer::Ask),
            "once" => Some(Answer::Once),
            "not_now" => Some(Answer::NotNow),
            _ => None,
        }
    }

    /// As `access.answer` takes it.
    pub fn name(self) -> &'static str {
        match self {
            Answer::Allow => "allow",
            Answer::Ask => "ask",
            Answer::Once => "once",
            Answer::NotNow => "not_now",
        }
    }

    /// Its label on the card, and while it's on its way.
    pub fn label(self, going: bool) -> &'static str {
        match (self, going) {
            (Answer::Allow, false) => "Allow",
            (Answer::Ask, false) => "Ask each time",
            (Answer::Once, false) => "Just this file",
            (Answer::Allow | Answer::Ask | Answer::Once, true) => "Allowing…",
            (Answer::NotNow, _) => "Not now",
        }
    }
}

/// The card's body, from the instance's `access` card. Whether it's this device's, and
/// what the person did on it, are filled in as the chat is shown.
pub(super) fn body_of(v: &Value) -> CardBody {
    CardBody::Access(Box::new(Access {
        call: s(v, "call"),
        kind: s(v, "kind"),
        agent: s(v, "agent"),
        device: s(v, "device"),
        device_name: s(v, "device_name"),
        host: s(v, "host"),
        tool: s(v, "tool"),
        note: s(v, "note"),
        folder: s(v, "folder"),
        actions: v
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().and_then(Answer::of))
            .collect(),
        state: s(v, "state"),
        here: false,
        going: None,
        error: String::new(),
    }))
}

/// An access card, as the chat draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Access {
    /// The agent's call that waits for it.
    pub call: String,
    /// `device`, or `folder` for a file outside the agent's folders (LOO-804).
    pub kind: String,
    pub agent: String,
    /// The device the tool is on, or that reaches the host, and its name.
    pub device: String,
    pub device_name: String,
    /// The host whose commands it turns on, or "" for the device itself.
    pub host: String,
    pub tool: String,
    /// One line where Allow means more than it says, or "".
    pub note: String,
    /// A `folder` card's folder, as the person reads it (`~/Documents/Invoices`).
    pub folder: String,
    pub actions: Vec<Answer>,
    /// `asking`, then `allowed`, `ask`, `once`, `declined` or `closed`.
    pub state: String,
    /// Whether this device can say yes: the card's `device`, or any for a folder's.
    pub here: bool,
    /// The answer on its way.
    pub going: Option<Answer>,
    /// What the instance said to an answer it refused.
    pub error: String,
}

impl Access {
    /// Whether it still has its buttons.
    pub fn live(&self) -> bool {
        self.state == "asking"
    }

    /// The buttons this device draws, main first: all of them on the card's device,
    /// and Not now alone on any other.
    pub fn buttons(&self) -> Vec<Answer> {
        self.actions
            .iter()
            .copied()
            .filter(|a| self.here || *a == Answer::NotNow)
            .collect()
    }

    /// Whether `answer` is the card's main button, the first of its actions, which is
    /// drawn filled. Not now alone, on another device, isn't.
    pub fn main(&self, answer: Answer) -> bool {
        self.actions.first() == Some(&answer)
    }

    /// Its line once it's answered, or closed with its turn.
    pub fn done(&self) -> &'static str {
        match self.state.as_str() {
            "allowed" => "Allowed",
            "ask" => "Asks each time",
            "once" => "Just this file",
            "declined" => "Not now",
            _ => "Closed",
        }
    }

    /// The line on another device, which can't say yes.
    pub fn elsewhere(&self) -> String {
        format!("Allow it on {}.", self.device_name)
    }
}

/// The answers on their way, and what the instance said to refusals, by call.
#[derive(Clone, Debug, Default)]
pub struct Pending {
    going: HashMap<String, Answer>,
    errors: HashMap<String, String>,
}

const ANSWER: &str = "app.access_answer:";

impl Model {
    /// A button on the access card `a`: `access.answer` with the card's device, tool
    /// and host, for the core on that device to turn the tool on first.
    pub fn answer_access(&mut self, a: &Access, answer: Answer) -> Value {
        self.access_ui.errors.remove(&a.call);
        self.access_ui.going.insert(a.call.clone(), answer);
        json!({"t": "cmd", "id": format!("{ANSWER}{}", a.call), "name": "access.answer", "args": {
            "call": a.call, "answer": answer.name(), "device": a.device, "tool": a.tool,
            "host": a.host,
        }})
    }

    /// An answer's result: the card's own update says it went, and a refusal shows on
    /// the card, which keeps its buttons.
    pub(super) fn take_access_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(call) = id.strip_prefix(ANSWER) else {
            return false;
        };
        self.access_ui.going.remove(call);
        if let Some(e) = f.get("error") {
            self.access_ui
                .errors
                .insert(call.to_string(), s(e, "message"));
        }
        true
    }

    /// Each access card in the chat, in a finished reply or one still being written,
    /// with whether it's this device's, and what the person did on it.
    pub(super) fn access_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut() {
            for b in m.blocks.iter_mut() {
                if let Some(CardBody::Access(a)) = b.card.as_mut().map(|c| &mut c.body) {
                    a.here = a.kind == "folder" || (!self.me.is_empty() && a.device == self.me);
                    a.going = self.access_ui.going.get(&a.call).copied();
                    a.error = self
                        .access_ui
                        .errors
                        .get(&a.call)
                        .cloned()
                        .unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Run;

    fn card(state: &str, actions: Value, note: &str) -> Value {
        json!({"id": "access_tc_9", "type": "access", "title": "Let Juniper open things on Desk PC",
               "kind": "device", "call": "tc_9", "agent": "a_1", "device": "d_pc", "device_name": "Desk PC",
               "host": "", "tool": "open", "note": note,
               "actions": actions, "state": state})
    }

    fn reply(state: &str, actions: Value) -> Value {
        json!({"id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 5, "status": "done",
               "blocks": [{"kind": "card", "card": card(state, actions, "")}]})
    }

    /// Chat c_1 with Juniper open, on device `me`.
    fn open(me: &str) -> Model {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "device": me}));
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Juniper", "acp_agent": "claude"},
        ]}));
        m.take(&json!({"t": "core.data", "what": "conversations", "items": [{"id": "c_1", "agent": "a_1", "at": 1}]}));
        m.select(Some("a_1".into()));
        m
    }

    /// The reply's card as the chat draws it, finished or still being written.
    fn access(m: &Model, message: &str) -> Access {
        let out = m.shown();
        let msg = out.iter().find(|x| x.id == message).expect("the reply");
        msg.blocks
            .iter()
            .find_map(|b| match b.card.as_ref().map(|c| &c.body) {
                Some(CardBody::Access(a)) => Some((**a).clone()),
                _ => None,
            })
            .expect("an access card")
    }

    /// The card in reply msg_1, while its turn waits on it.
    fn waiting(m: &mut Model, card: Value) {
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card}));
    }

    #[test]
    fn the_card_reads_its_call_and_buttons() {
        let mut m = open("d_pc");
        waiting(
            &mut m,
            card(
                "asking",
                json!(["allow", "ask", "not_now"]),
                "With Allow, it runs any command without asking.",
            ),
        );
        let a = access(&m, "msg_1");
        assert_eq!(
            (a.call.as_str(), a.kind.as_str(), a.agent.as_str()),
            ("tc_9", "device", "a_1")
        );
        assert_eq!(
            (a.device.as_str(), a.device_name.as_str(), a.tool.as_str()),
            ("d_pc", "Desk PC", "open")
        );
        assert_eq!(a.note, "With Allow, it runs any command without asking.");
        assert!(a.live() && a.here && a.going.is_none() && a.error.is_empty());
        assert!(a.main(Answer::Allow) && !a.main(Answer::Ask) && !a.main(Answer::NotNow));
        assert_eq!(
            a.buttons(),
            vec![Answer::Allow, Answer::Ask, Answer::NotNow]
        );
        assert_eq!(
            a.buttons()
                .iter()
                .map(|b| b.label(false))
                .collect::<Vec<_>>(),
            vec!["Allow", "Ask each time", "Not now"]
        );
    }

    #[test]
    fn any_device_answers_a_folders_card() {
        let mut m = open("d_laptop");
        waiting(
            &mut m,
            json!({"id": "access_tc_4", "type": "access", "title": "Let Juniper attach files from Invoices",
                   "kind": "folder", "call": "tc_4", "agent": "a_1", "folder": "~/Documents/Invoices",
                   "file": "2026-11.pdf", "device": "", "device_name": "", "host": "", "tool": "", "note": "",
                   "actions": ["allow", "once", "not_now"], "state": "asking"}),
        );
        let a = access(&m, "msg_1");
        assert!(a.here && a.folder == "~/Documents/Invoices");
        assert_eq!(
            a.buttons()
                .iter()
                .map(|b| b.label(false))
                .collect::<Vec<_>>(),
            vec!["Allow", "Just this file", "Not now"]
        );
        let sent = m.answer_access(&a, Answer::Once);
        assert_eq!(sent["args"]["answer"], "once");
        let done = Access {
            state: "once".into(),
            ..a
        };
        assert_eq!(done.done(), "Just this file");
    }

    #[test]
    fn another_device_only_says_not_now() {
        let mut m = open("d_laptop");
        waiting(
            &mut m,
            card("asking", json!(["allow", "ask", "not_now"]), ""),
        );
        let a = access(&m, "msg_1");
        assert!(!a.here);
        assert_eq!(a.buttons(), vec![Answer::NotNow]);
        assert!(!a.main(Answer::NotNow));
        assert_eq!(a.elsewhere(), "Allow it on Desk PC.");
        // Before the instance has welcomed it, it isn't any device's.
        let mut fresh = Model::new();
        fresh.take(&json!({"t": "core.data", "what": "conversations", "items": [{"id": "c_1", "agent": "a_1", "at": 1}]}));
        fresh.select(Some("a_1".into()));
        waiting(&mut fresh, card("asking", json!(["allow", "not_now"]), ""));
        assert!(!access(&fresh, "msg_1").here);
    }

    #[test]
    fn an_answer_sends_the_card_with_it() {
        let mut m = open("d_pc");
        waiting(
            &mut m,
            card("asking", json!(["allow", "ask", "not_now"]), ""),
        );
        let a = access(&m, "msg_1");
        let f = m.answer_access(&a, Answer::Ask);
        assert_eq!(f["t"], "cmd");
        assert_eq!(f["id"], "app.access_answer:tc_9");
        assert_eq!(f["name"], "access.answer");
        assert_eq!(
            f["args"],
            json!({"call": "tc_9", "answer": "ask", "device": "d_pc", "tool": "open", "host": ""})
        );
        let going = access(&m, "msg_1");
        assert_eq!(going.going, Some(Answer::Ask));
        assert_eq!(Answer::Ask.label(true), "Allowing…");
    }

    #[test]
    fn a_refusal_shows_on_the_card() {
        let mut m = open("d_pc");
        waiting(
            &mut m,
            card("asking", json!(["allow", "ask", "not_now"]), ""),
        );
        let a = access(&m, "msg_1");
        let f = m.answer_access(&a, Answer::Allow);
        m.take(&json!({"t": "result", "id": f["id"], "ok": false,
                       "error": {"code": "not_now", "message": "open is still off on Desk PC."}}));
        let refused = access(&m, "msg_1");
        assert!(refused.live() && refused.going.is_none());
        assert_eq!(refused.error, "open is still off on Desk PC.");
        // Another try clears it while it's on its way.
        m.answer_access(&refused, Answer::Allow);
        assert!(access(&m, "msg_1").error.is_empty());
    }

    #[test]
    fn answered_it_keeps_one_line() {
        let mut m = open("d_pc");
        waiting(
            &mut m,
            card("asking", json!(["allow", "ask", "not_now"]), ""),
        );
        let a = access(&m, "msg_1");
        let f = m.answer_access(&a, Answer::Allow);
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card("allowed", json!([]), "")}));
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {}}));
        let done = access(&m, "msg_1");
        assert!(!done.live() && done.actions.is_empty() && done.going.is_none());
        assert_eq!(done.done(), "Allowed");
        // Kept in the finished reply, each state has its line.
        m.runs.clear();
        for (k, (state, line)) in [
            ("allowed", "Allowed"),
            ("ask", "Asks each time"),
            ("declined", "Not now"),
            ("closed", "Closed"),
        ]
        .into_iter()
        .enumerate()
        {
            let kind = if k == 0 {
                "message.created"
            } else {
                "message.updated"
            };
            m.take(&json!({"t": "event", "kind": kind, "conversation": "c_1", "message": reply(state, json!([]))}));
            let a = access(&m, "msg_9");
            assert!(!a.live() && a.buttons().is_empty());
            assert_eq!(a.done(), line);
        }
    }
}
