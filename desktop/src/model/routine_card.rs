//! The card loom puts in an agent's reply when it makes or changes a routine (docs/routines.md,
//! "Routines"): its name, whether it's on, where it posts, and what it will cost: when it
//! runs, what its gate wakes its agent for and checks, and the day in a line. Open goes
//! to its page; Test the gate runs its gate once (`routine.test`) and shows how it went
//! on the card; one that runs often and wakes its agent each time offers Add a gate, a
//! message from the person; Details shows its prompt. While the person's routines are
//! loaded, the card shows the routine as it is now, not as it was made.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::gates::Estimate;
use super::{s, CardBody, Message, Model, RoutineTest};

/// What the card shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    /// The routine's id, and its agent's.
    pub routine: String,
    pub agent: String,
    pub on: bool,
    /// Where it posts: "Routine · posts in this chat".
    pub posts: String,
    pub estimate: Estimate,
    pub prompt: String,
    /// Whether Details is open, and how Test the gate went, once it's run.
    pub details: bool,
    pub test: Option<RoutineTest>,
}

/// Each card's Details open, and Test the gate's runs, by routine, with their asks.
#[derive(Clone, Debug, Default)]
pub struct Cards {
    details: HashSet<String>,
    tests: HashMap<String, RoutineTest>,
}

const TEST: &str = "app.routine_card_test:";

/// The card's body, from the instance's `routine` card.
pub(super) fn body_of(v: &Value) -> CardBody {
    CardBody::Routine(Box::new(Card {
        routine: s(v, "routine"),
        agent: s(v, "agent"),
        on: v.get("on").and_then(Value::as_bool).unwrap_or(true),
        posts: s(v, "posts"),
        estimate: Estimate::of(v),
        prompt: s(v, "prompt"),
        details: false,
        test: None,
    }))
}

/// What Add a gate sends, as the person, in the chat the card is in.
pub fn add_gate_message(title: &str) -> String {
    format!(
        "Add a gate to the routine {title}, so it wakes you only when there's something new, and keep it to the hours it's needed."
    )
}

impl Model {
    /// Test the gate, on routine `routine`'s card: its gate runs once, as it's kept.
    pub fn test_routine_card(&mut self, routine: &str) -> Value {
        self.routine_cards.tests.insert(
            routine.to_string(),
            RoutineTest {
                status: "running".into(),
                ..RoutineTest::default()
            },
        );
        json!({"t": "cmd", "id": format!("{TEST}{routine}"), "name": "routine.test", "args": {"id": routine}})
    }

    /// Details, on routine `routine`'s card: opens it, or closes it.
    pub fn toggle_routine_card(&mut self, routine: &str) {
        if !self.routine_cards.details.remove(routine) {
            self.routine_cards.details.insert(routine.to_string());
        }
    }

    /// Test the gate's answer, or why it couldn't run.
    pub(super) fn take_routine_card_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(routine) = id.strip_prefix(TEST) else {
            return false;
        };
        let test = match (f.get("value"), f.get("error")) {
            (Some(v), _) => RoutineTest::of(v),
            (None, e) => RoutineTest {
                status: "failed".into(),
                said: e.map(|e| s(e, "message")).unwrap_or_default(),
                ..RoutineTest::default()
            },
        };
        self.routine_cards.tests.insert(routine.to_string(), test);
        true
    }

    /// Each routine card in the chat with its routine as it is now, while the person's
    /// routines are loaded, and its Details and test.
    pub(super) fn routine_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut() {
            for b in m.blocks.iter_mut() {
                let Some(card) = b.card.as_mut() else {
                    continue;
                };
                let CardBody::Routine(c) = &mut card.body else {
                    continue;
                };
                if let Some(r) = self.routines.iter().find(|r| r.id == c.routine) {
                    card.title = r.name.clone();
                    c.on = r.on;
                    c.prompt = r.prompt.clone();
                    if !r.estimate.is_empty() {
                        c.estimate = r.estimate.clone();
                    }
                }
                c.details = self.routine_cards.details.contains(&c.routine);
                c.test = self.routine_cards.tests.get(&c.routine).cloned();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> Value {
        json!({"id": "routine_rt_1", "type": "routine", "title": "Sort the inbox",
               "routine": "rt_1", "agent": "a_1", "on": true,
               "posts": "Routine · posts in this chat", "when": "Every 15 min",
               "hours": "06:00–00:00, every day", "gate": "Wakes Assistant only for new mail",
               "detail": "Gmail · is:unread in:inbox",
               "said": "72 checks a day, no tokens · Assistant runs only for new mail",
               "gated": true, "warn": false, "prompt": "Sort what came in.",
               "badge": {"name": "composio", "initial": "C", "color": "teal"}})
    }

    /// The agent's chat, open, with a reply holding `card`.
    fn open(m: &mut Model, card: Value) {
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_1", "agent": "a_1", "at": 1},
            ]}),
        );
        m.select(Some("a_1".into()));
        let message = json!({"id": "msg_9", "conversation": "c_1", "role": "agent", "at": 5,
                             "blocks": [{"kind": "card", "card": card}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": message}));
    }

    fn shown_card(m: &Model) -> (String, Card) {
        let out = m.shown();
        let msg = out.iter().find(|x| x.id == "msg_9").expect("the message");
        let c = msg
            .blocks
            .iter()
            .find_map(|b| b.card.as_ref())
            .expect("a card");
        match &c.body {
            CardBody::Routine(r) => (c.title.clone(), (**r).clone()),
            other => panic!("a routine card, not {other:?}"),
        }
    }

    #[test]
    fn it_reads_the_card_as_it_came() {
        let mut m = Model::new();
        open(&mut m, card());
        let (title, c) = shown_card(&m);
        assert_eq!(title, "Sort the inbox");
        assert_eq!((c.routine.as_str(), c.agent.as_str()), ("rt_1", "a_1"));
        assert!(c.on);
        assert_eq!(c.posts, "Routine · posts in this chat");
        assert_eq!(
            c.estimate,
            Estimate {
                checks: 0,
                gated: true,
                when: "Every 15 min".into(),
                hours: "06:00–00:00, every day".into(),
                gate: "Wakes Assistant only for new mail".into(),
                detail: "Gmail · is:unread in:inbox".into(),
                said: "72 checks a day, no tokens · Assistant runs only for new mail".into(),
                warn: false,
            }
        );
        assert_eq!(c.prompt, "Sort what came in.");
        assert!(!c.details && c.test.is_none());
        let out = m.shown();
        let badge = out
            .iter()
            .find(|x| x.id == "msg_9")
            .and_then(|x| x.blocks.iter().find_map(|b| b.card.as_ref()))
            .and_then(|c| c.badge.clone())
            .expect("its connection's badge");
        assert_eq!(badge.name, "composio");
    }

    #[test]
    fn the_routine_as_it_is_now_wins() {
        let mut m = Model::new();
        open(&mut m, card());
        let list = m.load_routines();
        m.take(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"routines": [
            {"id": "rt_1", "name": "Inbox", "agent": "a_1", "on": false, "prompt": "Sort it.",
             "estimate": {"checks": 96, "gated": false, "when": "Every 15 min", "hours": "every day",
                          "gate": "Wakes Assistant every time, with something new or not",
                          "said": "96 turns a day", "warn": true}},
        ]}}));
        let (title, c) = shown_card(&m);
        assert_eq!(title, "Inbox");
        assert!(!c.on);
        assert!(c.estimate.warn);
        assert_eq!(c.estimate.said, "96 turns a day");
        assert_eq!(c.prompt, "Sort it.");
    }

    #[test]
    fn test_the_gate_shows_how_it_went() {
        let mut m = Model::new();
        open(&mut m, card());
        let cmd = m.test_routine_card("rt_1");
        assert_eq!(cmd["name"], "routine.test");
        assert_eq!(cmd["args"], json!({"id": "rt_1"}));
        assert_eq!(
            shown_card(&m).1.test.map(|t| t.status),
            Some("running".into())
        );
        m.take(&json!({"t": "result", "id": cmd["id"], "ok": true,
                       "value": {"status": "quiet", "said": "No new mail"}}));
        let t = shown_card(&m).1.test.expect("its test");
        assert_eq!((t.pill(), t.said.as_str()), ("Quiet", "No new mail"));
        // A refusal says why.
        let cmd = m.test_routine_card("rt_1");
        m.take(&json!({"t": "result", "id": cmd["id"], "ok": false,
                       "error": {"code": "unavailable", "message": "composio didn't answer"}}));
        let t = shown_card(&m).1.test.expect("its test");
        assert_eq!(
            (t.pill(), t.said.as_str()),
            ("Failed", "composio didn't answer")
        );
    }

    #[test]
    fn details_open_and_close() {
        let mut m = Model::new();
        open(&mut m, card());
        m.toggle_routine_card("rt_1");
        assert!(shown_card(&m).1.details);
        m.toggle_routine_card("rt_1");
        assert!(!shown_card(&m).1.details);
    }

    #[test]
    fn add_a_gate_asks_in_the_persons_words() {
        assert_eq!(
            add_gate_message("Prices"),
            "Add a gate to the routine Prices, so it wakes you only when there's something new, and keep it to the hours it's needed."
        );
    }
}
