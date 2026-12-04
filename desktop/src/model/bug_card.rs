//! A bug in loom an agent offers to report (its `report_loom_bug` tool): loom's
//! `loom_bug` card at the end of the reply. While it's a draft: the title, where it's
//! from (the repository, loom's version and where it runs), the body folded to its
//! first lines with Show all, the issue already open that looks like it with Add to it
//! instead, and Don't ask again, Not now, Edit and Report on GitHub. Edit makes the
//! title and the body editable in place, and Done keeps the changes. Once answered,
//! the title and one line of how it went. `bug.answer` does each (protocol.md); the
//! instance says how the card stands with `message.updated`.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, Card, CardBody, Message, Model};

/// The issue on GitHub that looks like the bug: its number, title and address.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Similar {
    pub number: i64,
    pub title: String,
    pub url: String,
}

/// A bug report as the instance keeps it on the card, with what the app keeps of it:
/// the reply it's in, whether it's being edited, whether the whole body shows, the
/// answer on its way, and what the instance said to one it refused.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bug {
    pub message: String,
    pub title: String,
    pub body: String,
    pub repo: String,
    pub version: String,
    pub place: String,
    pub similar: Option<Similar>,
    /// `draft`, `reported`, `added`, `closed` or `never`.
    pub state: String,
    pub editing: bool,
    pub open: bool,
    pub sending: String,
    pub error: String,
}

/// How many characters of the body the folded card shows before Show all.
const FOLDED: usize = 220;

const ANSWER: &str = "app.bug:";

/// The card's body, from the instance's `loom_bug` card.
pub(super) fn body_of(v: &Value) -> CardBody {
    let similar = v.get("similar").filter(|x| x.is_object()).map(|x| Similar {
        number: x.get("number").and_then(Value::as_i64).unwrap_or(0),
        title: s(x, "title"),
        url: s(x, "url"),
    });
    CardBody::LoomBug(Box::new(Bug {
        title: s(v, "title"),
        body: s(v, "body"),
        repo: s(v, "repo"),
        version: s(v, "version"),
        place: s(v, "where"),
        similar,
        state: s(v, "state"),
        ..Bug::default()
    }))
}

impl Bug {
    /// Whether it still waits for the person, with its buttons.
    pub fn open_draft(&self) -> bool {
        self.state == "draft"
    }

    /// The line under the title: "Bug report for aaen-studios/loom · loom 0.7.0 ·
    /// desktop on Linux", leaving out what it doesn't say.
    pub fn sub(&self) -> String {
        let mut parts = vec![format!("Bug report for {}", self.repo)];
        if !self.version.is_empty() {
            parts.push(format!("loom {}", self.version));
        }
        if !self.place.is_empty() {
            parts.push(self.place.clone());
        }
        parts.join(" · ")
    }

    /// The body folded: its words with the headings left out, on one run of text.
    pub fn preview(&self) -> String {
        let flat = self
            .body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join(" ");
        match flat.char_indices().nth(FOLDED) {
            Some((at, _)) => format!("{}…", flat[..at].trim_end()),
            None => flat,
        }
    }

    /// Whether folded leaves anything out, so Show all is there.
    pub fn folds(&self) -> bool {
        let shown = self.preview();
        shown.ends_with('…') || shown != self.body.trim()
    }

    /// How it went, once it's answered: "Opened on GitHub" and the rest.
    pub fn status(&self) -> String {
        match self.state.as_str() {
            "reported" => "Opened on GitHub".into(),
            "added" => match &self.similar {
                Some(x) if x.number > 0 => format!("Opened #{} on GitHub", x.number),
                _ => "Opened on GitHub".into(),
            },
            "closed" => "Not reported".into(),
            "never" => "Not reported · Won't ask again".into(),
            _ => String::new(),
        }
    }
}

/// What the app keeps of the chat's bug cards, by `message/card`: those being edited,
/// those with their whole body showing, the answer on its way, and what the instance
/// said to ones it refused.
#[derive(Clone, Debug, Default)]
pub struct BugUi {
    editing: HashSet<String>,
    open: HashSet<String>,
    sending: HashMap<String, String>,
    errors: HashMap<String, String>,
}

/// A bug card's key, as the app keeps it.
pub fn key(message: &str, card: &str) -> String {
    format!("{message}/{card}")
}

/// What `toggle_bug` turns on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Edit,
    Open,
}

impl Model {
    /// The person's answer on a bug card: `keep` (Done, with the title and body as
    /// edited), `report` (with them too while it's edited), `similar`, `not_now` or
    /// `never`. `edits` is what the title and body boxes say, where they're open.
    pub fn answer_bug(
        &mut self,
        message: &str,
        card: &str,
        answer: &str,
        edits: Option<(String, String)>,
    ) -> Value {
        let k = key(message, card);
        let editing = self.bug_ui.editing.contains(&k);
        self.bug_ui.errors.remove(&k);
        self.bug_ui.sending.insert(k.clone(), answer.to_string());
        let mut args = json!({"message": message, "card": card, "answer": answer});
        if let Some((title, body)) = edits {
            if answer == "keep" || (answer == "report" && editing) {
                args["title"] = json!(title.trim());
                args["body"] = json!(body);
            }
        }
        json!({"t": "cmd", "id": format!("{ANSWER}{answer}:{k}"), "name": "bug.answer", "args": args})
    }

    /// Edit, or the whole body, on or off.
    pub fn toggle_bug(&mut self, message: &str, card: &str, what: Toggle, on: bool) {
        let k = key(message, card);
        let set = match what {
            Toggle::Edit => &mut self.bug_ui.editing,
            Toggle::Open => &mut self.bug_ui.open,
        };
        if on {
            set.insert(k);
        } else {
            set.remove(&k);
        }
    }

    /// Whether the bug card `card` in reply `message` is being edited.
    pub fn bug_editing(&self, message: &str, card: &str) -> bool {
        self.bug_ui.editing.contains(&key(message, card))
    }

    /// An answer came: a refusal shows on the card, which stays as it was. Once it's
    /// taken, Edit closes, the card the answer brings takes the old one's place, and
    /// its link, for Report and Add to it instead, opens in the person's browser.
    pub(super) fn take_bug_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(rest) = id.strip_prefix(ANSWER) else {
            return false;
        };
        let (_, k) = rest.split_once(':').unwrap_or(("", rest));
        self.bug_ui.sending.remove(k);
        if let Some(e) = f.get("error") {
            self.bug_ui.errors.insert(k.to_string(), s(e, "message"));
            return true;
        }
        self.bug_ui.errors.remove(k);
        self.bug_ui.editing.remove(k);
        if let Some(card) = f.pointer("/value/card").and_then(Card::of) {
            let message = k.rsplit_once('/').map_or(k, |(m, _)| m);
            for m in self.messages.iter_mut().filter(|m| m.id == message) {
                for b in m.blocks.iter_mut() {
                    if b.card.as_ref().is_some_and(|c| c.id == card.id) {
                        b.card = Some(card.clone());
                    }
                }
            }
        }
        if let Some(link) = f.pointer("/value/link").and_then(Value::as_str) {
            if !link.is_empty() {
                self.to_browse.push(link.to_string());
            }
        }
        true
    }

    /// Each bug card in the chat with the reply it's in and what the app keeps of it.
    pub(super) fn bug_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut() {
            let reply = m.id.clone();
            for b in m.blocks.iter_mut() {
                let Some(card) = b.card.as_mut() else {
                    continue;
                };
                let k = key(&reply, &card.id);
                if let CardBody::LoomBug(d) = &mut card.body {
                    d.message = reply.clone();
                    let open = d.open_draft();
                    d.editing = open && self.bug_ui.editing.contains(&k);
                    d.open = self.bug_ui.open.contains(&k);
                    d.sending = self.bug_ui.sending.get(&k).cloned().unwrap_or_default();
                    d.error = self.bug_ui.errors.get(&k).cloned().unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "## What happens\nA Steps item with a long meta crushes its title to one letter a line.\n\n## Where\nloom 0.7.0 · desktop app on Linux";

    fn card(state: &str, similar: bool) -> Value {
        let mut v = json!({"id": "bug_7", "type": "loom_bug",
            "title": "Steps template: a long meta squeezes the title",
            "body": BODY, "repo": "aaen-studios/loom", "version": "0.7.0",
            "where": "desktop on Linux", "state": state});
        if similar {
            v["similar"] = json!({"number": 588, "title": "Steps template: a long meta squeezes the title into a column",
                "url": "https://github.com/aaen-studios/loom/issues/588"});
        }
        v
    }

    fn bug_of(v: Value) -> (Card, Bug) {
        let c = Card::of(&v).expect("a card");
        match &c.body {
            CardBody::LoomBug(b) => {
                let b = (**b).clone();
                (c, b)
            }
            _ => panic!("a bug"),
        }
    }

    #[test]
    fn reads_the_whole_report() {
        let (c, b) = bug_of(card("draft", true));
        assert_eq!(c.id, "bug_7");
        assert_eq!(c.title, "Steps template: a long meta squeezes the title");
        assert_eq!(b.title, c.title);
        assert_eq!(b.body, BODY);
        assert_eq!(
            b.sub(),
            "Bug report for aaen-studios/loom · loom 0.7.0 · desktop on Linux"
        );
        assert!(b.open_draft());
        let similar = b.similar.expect("a similar issue");
        assert_eq!(similar.number, 588);
        assert_eq!(
            similar.url,
            "https://github.com/aaen-studios/loom/issues/588"
        );
        assert!(similar.title.starts_with("Steps template"));
        // Folded, the words without the headings, and Show all for the rest.
        let (_, b) = bug_of(card("draft", false));
        assert!(b.similar.is_none());
        assert_eq!(
            b.preview(),
            "A Steps item with a long meta crushes its title to one letter a line. loom 0.7.0 · desktop app on Linux"
        );
        assert!(b.folds());
        let mut short = b.clone();
        short.body = "It crashes.".into();
        assert!(!short.folds());
    }

    #[test]
    fn says_how_it_went() {
        let status = |state: &str, similar: bool| bug_of(card(state, similar)).1.status();
        assert_eq!(status("reported", false), "Opened on GitHub");
        assert_eq!(status("added", true), "Opened #588 on GitHub");
        assert_eq!(status("closed", false), "Not reported");
        assert_eq!(status("never", false), "Not reported · Won't ask again");
        assert_eq!(status("draft", false), "");
        assert!(!bug_of(card("reported", false)).1.open_draft());
    }

    #[test]
    fn answers_go_as_bug_answer() {
        let mut m = Model::default();
        let edits = || {
            Some((
                " A long meta squeezes the title ".to_string(),
                "## What happens\nIt squeezes.".to_string(),
            ))
        };
        // Done keeps the edits.
        m.toggle_bug("msg_1", "bug_7", Toggle::Edit, true);
        let f = m.answer_bug("msg_1", "bug_7", "keep", edits());
        assert_eq!(f["t"], "cmd");
        assert_eq!(f["name"], "bug.answer");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "card": "bug_7", "answer": "keep",
                "title": "A long meta squeezes the title", "body": "## What happens\nIt squeezes."})
        );
        // Report from Edit sends what's typed; folded, the card as it is.
        let f = m.answer_bug("msg_1", "bug_7", "report", edits());
        assert_eq!(f["args"]["answer"], "report");
        assert_eq!(f["args"]["title"], "A long meta squeezes the title");
        assert_eq!(f["args"]["body"], "## What happens\nIt squeezes.");
        m.toggle_bug("msg_1", "bug_7", Toggle::Edit, false);
        let f = m.answer_bug("msg_1", "bug_7", "report", edits());
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "card": "bug_7", "answer": "report"})
        );
        for answer in ["not_now", "never", "similar"] {
            let f = m.answer_bug("msg_1", "bug_7", answer, None);
            assert_eq!(f["name"], "bug.answer");
            assert_eq!(
                f["args"],
                json!({"message": "msg_1", "card": "bug_7", "answer": answer})
            );
        }
    }

    #[test]
    fn an_answer_opens_its_link_and_closes_edit() {
        let mut m = Model::default();
        m.take(&json!({"t": "core.data", "what": "conversations", "items": [{"id": "c_1", "agent": "a_1", "at": 1}]}));
        m.select(Some("a_1".into()));
        m.take(
            &json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": {
            "id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1,
            "blocks": [{"kind": "card", "card": card("draft", true)}]}}),
        );
        let drawn = |m: &Model| -> Bug {
            let out = m.shown();
            let msg = out.iter().find(|x| x.id == "msg_1").expect("the reply");
            match &msg
                .blocks
                .iter()
                .find_map(|b| b.card.as_ref())
                .expect("its card")
                .body
            {
                CardBody::LoomBug(b) => (**b).clone(),
                _ => panic!("a bug"),
            }
        };
        m.toggle_bug("msg_1", "bug_7", Toggle::Edit, true);
        m.toggle_bug("msg_1", "bug_7", Toggle::Open, true);
        let f = m.answer_bug("msg_1", "bug_7", "report", None);
        let id = f["id"].as_str().unwrap().to_string();
        let b = drawn(&m);
        assert_eq!(b.message, "msg_1");
        assert!(b.editing && b.open);
        assert_eq!(b.sending, "report");
        // Refused: the card stays as it was, with why.
        assert!(m.take_bug_answer(
            &id,
            &json!({"ok": false, "error": {"code": "refused", "message": "Couldn't reach GitHub."}})
        ));
        let b = drawn(&m);
        assert!(b.editing && b.sending.is_empty());
        assert_eq!(b.error, "Couldn't reach GitHub.");
        assert!(m.to_browse.is_empty());
        // Taken: Edit closes, the card it brings shows, and its link opens.
        let f = m.answer_bug("msg_1", "bug_7", "report", None);
        let id = f["id"].as_str().unwrap().to_string();
        let mut done = card("reported", true);
        done["title"] = json!("A long meta squeezes the title");
        assert!(m.take_bug_answer(
            &id,
            &json!({"ok": true, "value": {"card": done,
                "link": "https://github.com/aaen-studios/loom/issues/new?title=x"}})
        ));
        let b = drawn(&m);
        assert!(!b.editing && b.error.is_empty());
        assert_eq!(b.state, "reported");
        assert_eq!(b.title, "A long meta squeezes the title");
        assert_eq!(
            m.to_browse,
            vec!["https://github.com/aaen-studios/loom/issues/new?title=x".to_string()]
        );
        assert!(!m.take_bug_answer("app.draft:send:msg_1/bug_7", &json!({"ok": true})));
    }
}
