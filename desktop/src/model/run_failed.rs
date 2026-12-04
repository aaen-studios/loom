//! A turn that failed (docs/agents-that-do-things.md, "When a turn fails"): loom's `run_failed` card at the end
//! of the reply, its why in one line, what the program said behind Details, and its
//! buttons: Try again (`run.retry`), Sign in (the program under Brains), Switch brain (the
//! chat's brain picker) and New session (`conversation.create`). Once it's tried again
//! the instance says so on the card (`message.updated`), and it keeps its line with no
//! buttons.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, CardBody, Message, Model};

/// One of the card's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Retry,
    SignIn,
    Switch,
    New,
}

impl Action {
    fn of(name: &str) -> Option<Action> {
        match name {
            "retry" => Some(Action::Retry),
            "sign_in" => Some(Action::SignIn),
            "switch" => Some(Action::Switch),
            "new" => Some(Action::New),
            _ => None,
        }
    }

    /// Its label on the card.
    pub fn label(self) -> &'static str {
        match self {
            Action::Retry => "Try again",
            Action::SignIn => "Sign in",
            Action::Switch => "Switch brain",
            Action::New => "New session",
        }
    }
}

/// The card's body, from the instance's `run_failed` card. `message` and the rest of
/// what the app knows are filled in as the chat is shown.
pub(super) fn body_of(v: &Value) -> CardBody {
    CardBody::RunFailed(Box::new(Failed {
        message: String::new(),
        agent: String::new(),
        program: s(v, "program"),
        kind: s(v, "kind"),
        details: s(v, "details"),
        actions: v
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|a| a.as_str().and_then(Action::of))
            .collect(),
        state: s(v, "state"),
        open: false,
        going: false,
        error: String::new(),
    }))
}

/// A failed turn's card, as the chat draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Failed {
    /// The reply it ends.
    pub message: String,
    /// The agent whose reply it is.
    pub agent: String,
    pub program: String,
    pub kind: String,
    pub details: String,
    pub actions: Vec<Action>,
    /// `failed`, or `retried` once Try again sent the message again.
    pub state: String,
    /// Whether Details is open.
    pub open: bool,
    /// Whether Try again is on its way.
    pub going: bool,
    /// What the instance said to a Try again it refused.
    pub error: String,
}

impl Failed {
    /// Whether it still has its buttons.
    pub fn live(&self) -> bool {
        self.state == "failed"
    }
}

/// Try again on its way, Details opened, and what the instance said to refusals, by reply.
#[derive(Clone, Debug, Default)]
pub struct Pending {
    going: HashSet<String>,
    open: HashSet<String>,
    errors: HashMap<String, String>,
}

const RETRY: &str = "app.run_retry:";

/// The run_failed card in a message, if it ends with one.
#[cfg(test)]
pub fn card_of(m: &Message) -> Option<&super::Card> {
    m.blocks
        .iter()
        .filter_map(|b| b.card.as_ref())
        .find(|c| matches!(c.body, CardBody::RunFailed(_)))
}

impl Model {
    /// Try again, on reply `message`'s card: the person's message goes to the agent again.
    pub fn retry_failed(&mut self, message: &str) -> Value {
        self.failed_ui.errors.remove(message);
        self.failed_ui.going.insert(message.to_string());
        json!({"t": "cmd", "id": format!("{RETRY}{message}"), "name": "run.retry", "args": {"message": message}})
    }

    /// Opens or closes Details on reply `message`'s card.
    pub fn toggle_failed_details(&mut self, message: &str) {
        if !self.failed_ui.open.remove(message) {
            self.failed_ui.open.insert(message.to_string());
        }
    }

    /// New session, on a failed reply's card: a new chat with `agent`.
    pub fn new_session_with(&mut self, agent: &str) -> Value {
        let id = self.id("app.fresh");
        json!({"t": "cmd", "id": id, "name": "conversation.create", "args": {"agent": agent}})
    }

    /// Try again's answer: the card's own message.updated says it went, and a refusal
    /// shows on the card, which keeps its buttons.
    pub(super) fn take_retry_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(message) = id.strip_prefix(RETRY) else {
            return false;
        };
        self.failed_ui.going.remove(message);
        if let Some(e) = f.get("error") {
            self.failed_ui
                .errors
                .insert(message.to_string(), s(e, "message"));
        }
        true
    }

    /// Each failed reply's card in the chat with its reply, its agent, and what the
    /// person did on it.
    pub(super) fn failed_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut() {
            let id = m.id.clone();
            // A group chat's reply is its member's; any other is the open chat's agent's.
            let agent = m
                .routed
                .as_ref()
                .map(|r| r.agent.clone())
                .or_else(|| self.selected.clone())
                .unwrap_or_default();
            for b in m.blocks.iter_mut() {
                if let Some(CardBody::RunFailed(f)) = b.card.as_mut().map(|c| &mut c.body) {
                    f.message = id.clone();
                    f.agent = agent.clone();
                    f.open = self.failed_ui.open.contains(&id);
                    f.going = self.failed_ui.going.contains(&id);
                    f.error = self.failed_ui.errors.get(&id).cloned().unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(state: &str, actions: Value) -> Value {
        json!({"id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 5, "status": "failed",
               "blocks": [{"kind": "card", "card": {
                   "id": "run_failed", "type": "run_failed", "title": "Claude Code's sign-in ran out, so this reply stopped.",
                   "kind": "auth", "details": "OAuth token has expired.", "program": "claude", "program_name": "Claude Code",
                   "actions": actions, "answering": "msg_8", "state": state}}]})
    }

    fn open(m: &mut Model, messages: Vec<Value>) {
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Main", "acp_agent": "claude"},
        ]}));
        m.take(&json!({"t": "core.data", "what": "conversations", "items": [{"id": "c_1", "agent": "a_1", "at": 1}]}));
        m.select(Some("a_1".into()));
        for v in messages {
            m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": v}));
        }
    }

    fn failed(m: &Model) -> Failed {
        let out = m.shown();
        let msg = out.iter().find(|x| x.id == "msg_9").expect("the reply");
        match &card_of(msg).expect("a run_failed card").body {
            CardBody::RunFailed(f) => (**f).clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_card_has_its_line_details_and_buttons() {
        let mut m = Model::new();
        open(
            &mut m,
            vec![reply("failed", json!(["retry", "sign_in", "switch"]))],
        );
        let f = failed(&m);
        assert_eq!(f.message, "msg_9");
        assert_eq!(f.agent, "a_1");
        assert_eq!(f.program, "claude");
        assert_eq!(f.details, "OAuth token has expired.");
        assert_eq!(
            f.actions,
            vec![Action::Retry, Action::SignIn, Action::Switch]
        );
        assert!(f.live() && !f.open && !f.going);
        let msg = m.shown().into_iter().find(|x| x.id == "msg_9").unwrap();
        assert_eq!(
            card_of(&msg).unwrap().title,
            "Claude Code's sign-in ran out, so this reply stopped."
        );
        m.toggle_failed_details("msg_9");
        assert!(failed(&m).open);
        m.toggle_failed_details("msg_9");
        assert!(!failed(&m).open);
    }

    #[test]
    fn try_again_sends_run_retry() {
        let mut m = Model::new();
        open(&mut m, vec![reply("failed", json!(["retry", "switch"]))]);
        let f = m.retry_failed("msg_9");
        assert_eq!(f["name"], "run.retry");
        assert_eq!(f["args"], json!({"message": "msg_9"}));
        assert!(failed(&m).going);
        m.take(&json!({"t": "result", "id": f["id"], "ok": false,
                       "error": {"code": "busy", "message": "The agent is answering in this chat."}}));
        let refused = failed(&m);
        assert!(!refused.going && refused.error == "The agent is answering in this chat.");
        let again = m.retry_failed("msg_9");
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "c_1", "message": reply("retried", json!([]))}));
        m.take(&json!({"t": "result", "id": again["id"], "ok": true, "value": {"run": "run_2"}}));
        let done = failed(&m);
        assert!(!done.live() && done.actions.is_empty() && done.error.is_empty());
    }

    #[test]
    fn new_session_makes_a_chat_with_the_agent() {
        let mut m = Model::new();
        let f = m.new_session_with("a_1");
        assert_eq!(f["name"], "conversation.create");
        assert_eq!(f["args"], json!({"agent": "a_1"}));
    }
}
