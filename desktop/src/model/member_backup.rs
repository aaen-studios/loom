//! A group chat member that went on on its backup program there (docs/agents-that-do-things.md, "A backup
//! brain"). Loom's card under the reply where it happened shows the member's thread and
//! name, that it's on its backup in this group chat now, and Move back
//! (`conversation.move` with the group chat, the member as `agent` and the program it
//! was on). Once the member is moved, from the card or any other way, or leaves the group
//! chat or is deleted, the instance says so on the card (`message.updated`), and it's one
//! quiet line with no button.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, Card, CardBody, Message, Model};

/// What the card says, as the chat draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// On its backup: the member (its id and name), the rest of the title after its
    /// name, the program it was on, whether Move back is on its way, and what the
    /// instance said to one it refused.
    On {
        agent: String,
        name: String,
        rest: String,
        from: String,
        going: bool,
        error: String,
    },
    /// Done with: the member and what happened, in one line.
    Done { agent: String, said: String },
}

/// Move back, on its way by card, and what the instance said to ones it refused.
#[derive(Clone, Debug, Default)]
pub struct Pending {
    going: HashSet<String>,
    errors: HashMap<String, String>,
}

const BACK: &str = "app.member_back:";

/// The card's body, from the instance's `member_backup` card.
pub(super) fn body_of(v: &Value) -> CardBody {
    CardBody::MemberBackup {
        room: s(v, "room"),
        agent: s(v, "agent"),
        name: s(v, "name"),
        from: s(v, "from"),
        from_name: s(v, "from_name"),
        state: s(v, "state"),
        said: s(v, "said"),
        going: false,
        error: String::new(),
    }
}

/// The member_backup card a message is: a `loom` message with that one card.
pub fn card_of(m: &Message) -> Option<&Card> {
    if m.role != "loom" {
        return None;
    }
    m.blocks
        .iter()
        .find_map(|b| b.card.as_ref())
        .filter(|c| matches!(c.body, CardBody::MemberBackup { .. }))
}

/// What a member_backup card says now.
pub fn shown(card: &Card) -> Option<Shown> {
    let CardBody::MemberBackup {
        agent,
        name,
        from_name,
        state,
        said,
        going,
        error,
        ..
    } = &card.body
    else {
        return None;
    };
    Some(if state == "backup" {
        let rest = card
            .title
            .strip_prefix(name.as_str())
            .unwrap_or(&card.title)
            .trim_start()
            .to_string();
        Shown::On {
            agent: agent.clone(),
            name: name.clone(),
            rest,
            from: from_name.clone(),
            going: *going,
            error: error.clone(),
        }
    } else {
        Shown::Done {
            agent: agent.clone(),
            said: said.clone(),
        }
    })
}

/// Move back's label: "Move Bob back to Claude Code", or while it's on its way, "Moving
/// Bob back…".
pub fn back_label(name: &str, from: &str, going: bool) -> String {
    if going {
        format!("Moving {name} back…")
    } else {
        format!("Move {name} back to {from}")
    }
}

impl Model {
    /// Move back, on card `card`: its member goes back to the program it was on, in its
    /// group chat.
    pub fn move_member_back(&mut self, card: &Card) -> Option<Value> {
        let CardBody::MemberBackup {
            room, agent, from, ..
        } = &card.body
        else {
            return None;
        };
        self.member_ui.errors.remove(&card.id);
        self.member_ui.going.insert(card.id.clone());
        Some(
            json!({"t": "cmd", "id": format!("{BACK}{}", card.id), "name": "conversation.move", "args": {"conversation": room, "agent": agent, "program": from}}),
        )
    }

    /// Move back's answer: the card's own message.updated says what happened, and a
    /// refusal shows on the card, which keeps its button.
    pub(super) fn take_member_back_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(card) = id.strip_prefix(BACK) else {
            return false;
        };
        self.member_ui.going.remove(card);
        if let Some(e) = f.get("error") {
            self.member_ui
                .errors
                .insert(card.to_string(), s(e, "message"));
        }
        true
    }

    /// Each card in the chat with whether Move back is on its way, or was refused.
    pub(super) fn member_backup_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut().filter(|m| m.role == "loom") {
            for b in m.blocks.iter_mut() {
                let Some(c) = b.card.as_mut() else { continue };
                let id = c.id.clone();
                if let CardBody::MemberBackup { going, error, .. } = &mut c.body {
                    *going = self.member_ui.going.contains(&id);
                    *error = self.member_ui.errors.get(&id).cloned().unwrap_or_default();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(state: &str, said: &str) -> Value {
        json!({"id": "msg_9", "conversation": "c_room", "role": "loom", "at": 5,
               "blocks": [{"kind": "card", "card": {
                   "id": "msg_9", "type": "member_backup", "title": "Bob is on Codex in this group chat now.",
                   "room": "c_room", "agent": "a_1", "name": "Bob", "from": "claude", "from_name": "Claude Code",
                   "to": "codex", "to_name": "Codex", "state": state, "said": said}}]})
    }

    /// The group chat, open, with `messages` come into it.
    fn open(m: &mut Model, messages: Vec<Value>) {
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Bob", "acp_agent": "claude"},
            {"id": "a_2", "name": "Ann", "acp_agent": "codex"},
        ]}));
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_room", "agent": "", "title": "Pair", "at": 1,
                 "room": {"name": "Pair", "members": ["a_1", "a_2"], "default": "a_1"}},
            ]}),
        );
        m.show_room("c_room");
        for v in messages {
            m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_room", "message": v}));
        }
    }

    fn the_card(m: &Model) -> Card {
        let out = m.shown();
        let msg = out
            .iter()
            .find(|x| x.id == "msg_9")
            .expect("the card's message");
        card_of(msg).expect("a member_backup card").clone()
    }

    #[test]
    fn it_names_the_member_and_moves_it_back() {
        let mut m = Model::new();
        open(&mut m, vec![card("backup", "")]);
        let c = the_card(&m);
        assert_eq!(
            shown(&c),
            Some(Shown::On {
                agent: "a_1".into(),
                name: "Bob".into(),
                rest: "is on Codex in this group chat now.".into(),
                from: "Claude Code".into(),
                going: false,
                error: String::new()
            })
        );
        assert_eq!(
            back_label("Bob", "Claude Code", false),
            "Move Bob back to Claude Code"
        );
        let back = m.move_member_back(&c).expect("a command");
        assert_eq!(back["name"], "conversation.move");
        assert_eq!(
            back["args"],
            json!({"conversation": "c_room", "agent": "a_1", "program": "claude"})
        );
        assert!(matches!(
            shown(&the_card(&m)),
            Some(Shown::On { going: true, .. })
        ));
        m.take(&json!({"t": "result", "id": back["id"], "ok": false,
                       "error": {"code": "busy", "message": "The agent is answering in it."}}));
        assert!(
            matches!(shown(&the_card(&m)), Some(Shown::On { going: false, error, .. }) if error == "The agent is answering in it.")
        );
    }

    #[test]
    fn once_moved_it_says_so() {
        let mut m = Model::new();
        open(&mut m, vec![card("backup", "")]);
        let back = m.move_member_back(&the_card(&m)).expect("a command");
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "c_room", "message": card("back", "Bob is back on Claude Code.")}));
        m.take(&json!({"t": "result", "id": back["id"], "ok": true, "value": {}}));
        assert_eq!(
            shown(&the_card(&m)),
            Some(Shown::Done {
                agent: "a_1".into(),
                said: "Bob is back on Claude Code.".into()
            })
        );
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "c_room", "message": card("deleted", "Bob was deleted.")}));
        assert!(
            matches!(shown(&the_card(&m)), Some(Shown::Done { said, .. }) if said == "Bob was deleted.")
        );
    }

    #[test]
    fn show_context_off_keeps_it() {
        let mut m = Model::new();
        open(&mut m, vec![card("backup", "")]);
        assert!(m.shown_with(false).iter().any(|x| x.id == "msg_9"));
    }
}
