//! The star card (docs/updates.md, "Asking for a star"): once the person has used loom's desktop
//! app on three days, the instance says it's due (`welcome`'s `star`, or a `star` frame),
//! and the card comes up at the foot of the sidebar the next time the app is quiet. The
//! instance decides when it's due and keeps how it was answered, on every device of the
//! person's (`server/star.calx`); this keeps what it said, whether the card is up here,
//! and the app's part of quiet: nothing being answered, nothing waiting on the person,
//! and the first agent made.

use serde_json::{json, Value};

use super::{s, CardBody, Model, SidePart};

/// loom on GitHub, which Star on GitHub and About's link open.
pub const REPO: &str = "https://github.com/aaen-studios/loom";

/// The card as the app has it.
#[derive(Clone, Debug, Default)]
pub struct Star {
    /// The instance says it may come up here.
    pub due: bool,
    /// It's up here.
    pub open: bool,
}

/// How the person answered the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Star on GitHub, which opens loom's page there.
    Star,
    /// Not now: it may ask once more, about two weeks later.
    Later,
    /// Don't ask again.
    Never,
}

impl Answer {
    fn word(self) -> &'static str {
        match self {
            Answer::Star => "star",
            Answer::Later => "later",
            Answer::Never => "never",
        }
    }
}

impl Model {
    /// What the instance said of the card, in `welcome` or a `star` frame: `due` lets it
    /// come up; `open`, up on one of the person's devices, keeps it where it's up and
    /// opens it nowhere else; anything else, answered or not due, closes it.
    pub(super) fn star_said(&mut self, f: &Value) {
        match s(f, "star").as_str() {
            "due" => self.star.due = true,
            "open" => self.star.due = false,
            _ => {
                self.star.due = false;
                self.star.open = false;
            }
        }
    }

    /// The model's part of the app being quiet enough for the card: someone is looking
    /// at it, it has caught up and has an agent (so it's past setting up), no reply is
    /// being written, no question, approval or card in the open chat waits on the
    /// person, What's new isn't open, and the card asking about usage counts isn't up.
    pub fn star_quiet(&self) -> bool {
        if self.unseen
            || !self.synced
            || self.agents.is_empty()
            || self.whatsnew.open
            || self.counts.ask
        {
            return false;
        }
        if self.runs.iter().any(|r| !r.quiet) || !self.approvals.is_empty() {
            return false;
        }
        if self
            .sidebar
            .iter()
            .any(|sec| sec.part == SidePart::Waiting && !sec.items.is_empty())
        {
            return false;
        }
        // A question or a form in the open chat's newest message, not answered yet.
        let newest = self.messages.iter().rev().find(|m| !m.queued);
        !newest.is_some_and(|m| {
            m.blocks
                .iter()
                .any(|b| match b.card.as_ref().map(|c| &c.body) {
                    Some(body @ CardBody::Choices { answered, .. }) => {
                        answered.is_none() && !body.choice_answered()
                    }
                    Some(CardBody::Form { answered, .. }) => answered.is_none(),
                    _ => false,
                })
        })
    }

    /// Whether the card should come up now, with the app's own part of quiet: no popup,
    /// menu or form open, the composer empty and the whole sidebar showing.
    pub fn star_ready(&self, app_quiet: bool) -> bool {
        self.star.due && !self.star.open && app_quiet && self.star_quiet()
    }

    /// The card comes up here: the instance hears it was shown, so it opens on no other
    /// device of the person's.
    pub fn show_star(&mut self) -> Value {
        self.star.due = false;
        self.star.open = true;
        let id = self.id("app.star_shown");
        json!({"t": "cmd", "id": id, "name": "star.shown", "args": {}})
    }

    /// The person answered: the card goes, here and, once the instance has it, on every
    /// device of theirs.
    pub fn answer_star(&mut self, answer: Answer) -> Value {
        self.star.due = false;
        self.star.open = false;
        let id = self.id("app.star_answer");
        json!({"t": "cmd", "id": id, "name": "star.answer", "args": {"answer": answer.word()}})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(m: &mut Model, items: Value) {
        m.take(&json!({"t": "core.data", "what": "runs", "items": items}));
    }

    /// A model caught up with one agent, looked at, the card due.
    fn quiet_and_due() -> Model {
        let mut m = Model::new();
        m.set_looked_at(true);
        m.take(&json!({"t": "welcome", "device": "d_1", "star": "due"}));
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Juniper", "color": "sky"}
        ]}));
        m.take(&json!({"t": "synced", "seq": 1, "runs": []}));
        m
    }

    #[test]
    fn it_comes_up_when_due_and_quiet() {
        let mut m = quiet_and_due();
        assert!(m.star.due && m.star_quiet());
        assert!(!m.star_ready(false), "not while the app has a popup open");
        assert!(m.star_ready(true));
        let f = m.show_star();
        assert_eq!(f["name"], "star.shown");
        assert!(m.star.open && !m.star_ready(true));
    }

    #[test]
    fn not_before_its_due() {
        let mut m = quiet_and_due();
        m.take(&json!({"t": "welcome", "device": "d_1"}));
        assert!(!m.star.due && !m.star_ready(true));
    }

    #[test]
    fn not_while_a_reply_is_written_or_something_waits() {
        let mut m = quiet_and_due();
        runs(
            &mut m,
            json!([{"run": "run_1", "conversation": "c_1", "agent": "a_1", "message": "msg_2"}]),
        );
        assert!(!m.star_ready(true), "not while a reply is being written");
        runs(&mut m, json!([]));
        assert!(m.star_ready(true), "once it's done");
        // A routine's quiet run, which the person doesn't see, doesn't hold it.
        runs(
            &mut m,
            json!([{"run": "run_2", "conversation": "c_2", "agent": "a_1", "message": "msg_3", "routine": "r_1"}]),
        );
        assert!(m.star_ready(true));
        // An agent waiting on the person does.
        m.take(&json!({"t": "core.data", "what": "sidebar", "items": [
            {"kind": "waiting", "agents": ["a_1"]},
            {"kind": "list", "items": [{"kind": "agent", "id": "a_1"}]}
        ]}));
        assert!(
            !m.star_ready(true),
            "not while an agent waits on the person"
        );
        m.take(&json!({"t": "core.data", "what": "sidebar", "items": [
            {"kind": "waiting", "agents": []},
            {"kind": "list", "items": [{"kind": "agent", "id": "a_1"}]}
        ]}));
        assert!(m.star_ready(true));
        // Nor while What's new is open.
        m.whatsnew.open = true;
        assert!(!m.star_ready(true), "not over What's new");
    }

    #[test]
    fn not_while_a_question_in_the_chat_waits() {
        let mut m = quiet_and_due();
        let reply = |card: Value| {
            json!({"t": "core.data", "what": "messages", "items": [
                {"id": "msg_1", "role": "person", "at": 1, "blocks": [{"kind": "text", "text": "Which one?"}]},
                {"id": "msg_2", "role": "agent", "at": 2, "blocks": [{"kind": "card", "card": card}]}
            ]})
        };
        m.take(&reply(
            json!({"id": "card_1", "type": "choices", "options": ["Oslo", "Bergen"]}),
        ));
        assert!(!m.star_ready(true), "not while the agent's question waits");
        m.take(&reply(
            json!({"id": "card_1", "type": "choices", "options": ["Oslo", "Bergen"], "chosen": "Oslo", "answered": 3}),
        ));
        assert!(m.star_ready(true), "once it's answered");
        m.take(&reply(
            json!({"id": "card_2", "type": "form", "fields": [{"label": "Name", "type": "text"}]}),
        ));
        assert!(!m.star_ready(true), "not while a form waits");
    }

    #[test]
    fn not_before_the_first_agent_or_while_away() {
        let mut m = Model::new();
        m.set_looked_at(true);
        m.take(&json!({"t": "welcome", "device": "d_1", "star": "due"}));
        m.take(&json!({"t": "synced", "seq": 0, "runs": []}));
        assert!(
            !m.star_ready(true),
            "not while the first agent is being made"
        );
        let mut m = quiet_and_due();
        m.set_looked_at(false);
        assert!(!m.star_ready(true), "not while no one looks at the window");
    }

    #[test]
    fn open_elsewhere_it_doesnt_come_up_here_and_an_answer_closes_it() {
        let mut m = quiet_and_due();
        m.take(&json!({"t": "star", "star": "open"}));
        assert!(!m.star.due && !m.star_ready(true));
        // Up here, a reconnect that says it's open keeps it up.
        let mut m = quiet_and_due();
        m.show_star();
        m.take(&json!({"t": "welcome", "device": "d_1", "star": "open"}));
        assert!(m.star.open);
        m.take(&json!({"t": "star", "star": "open"}));
        assert!(m.star.open);
        // Answered on another device: it goes.
        m.take(&json!({"t": "star", "star": ""}));
        assert!(!m.star.open && !m.star.due);
    }

    #[test]
    fn each_answer_closes_it_and_tells_the_instance() {
        for (answer, word) in [
            (Answer::Star, "star"),
            (Answer::Later, "later"),
            (Answer::Never, "never"),
        ] {
            let mut m = quiet_and_due();
            m.show_star();
            let f = m.answer_star(answer);
            assert_eq!(f["name"], "star.answer");
            assert_eq!(f["args"]["answer"], word);
            assert!(!m.star.open && !m.star_ready(true));
        }
    }
}
