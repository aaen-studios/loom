//! The quick switcher, Ctrl+K (PLAN.md, "Keyboard shortcuts"): what's typed finds the
//! person's agents, their chats and messages, each group ranked, and where each goes.
//! Agents and chats are found here, from what the app has of them; messages by the
//! instance's search (`messages.search`), kept apart from the sidebar's.

use std::ops::Range;

use serde_json::{json, Value};

use super::{Hit, Model, SideItem};

/// How many each group shows.
pub const AGENTS_MAX: usize = 5;
pub const CHATS_MAX: usize = 5;
pub const MESSAGES_MAX: usize = 5;

/// Where a row of the switcher goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Jump {
    /// An agent's chat.
    Agent(String),
    /// A group chat, by its conversation.
    Room(String),
    /// A task's conversation, by the task.
    Task(String),
    /// A thread beside an agent's chat, a branch or a routine's thread.
    Thread { agent: String, conversation: String },
    /// A message, in its conversation.
    Message {
        conversation: String,
        message: String,
    },
    /// The words, to the search over every chat (Ctrl+Shift+F).
    SearchAll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Agents,
    Chats,
    Messages,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Agents => "Agents",
            Group::Chats => "Chats",
            Group::Messages => "Messages",
        }
    }
}

/// One row of the switcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub jump: Jump,
    /// An agent's name, a chat's title, or a message's words around the match.
    pub title: String,
    /// The matched words in `title`, for a message.
    pub marks: Vec<Range<usize>>,
    /// What an agent is for, whose chat it is ("Group chat" for one), or who wrote a
    /// message.
    pub line: String,
    /// When a chat last had a message, or a message's: 0 for an agent.
    pub at: i64,
    /// The agent whose thread the row shows.
    pub agent: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub group: Group,
    pub rows: Vec<Row>,
}

/// The switcher's search of messages: what it asked last, and what came.
#[derive(Clone, Debug, Default)]
pub struct SwitchSearch {
    /// The command on its way, and its words.
    pub(super) asked: String,
    pub(super) asked_for: String,
    /// The words the hits are for.
    pub(super) found: String,
    pub hits: Vec<Hit>,
}

/// Where `word` starts a word in `text`, both in lower case: at its start, or after
/// anything that isn't a letter or a digit.
pub fn word_start(text: &str, word: &str) -> Option<usize> {
    text.match_indices(word).map(|(i, _)| i).find(|&i| {
        text[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric())
    })
}

/// How well `text` answers `query`, best first: the whole of it (0), its start (1), each
/// word of the query a word's start in it (2), the query in it anywhere (3), or each word
/// in it anywhere (4). None when it doesn't.
pub fn rank(text: &str, query: &str) -> Option<u8> {
    let t = text.trim().to_lowercase();
    let q = query.trim().to_lowercase();
    if q.is_empty() || t.is_empty() {
        return None;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if t == q {
        Some(0)
    } else if t.starts_with(&q) {
        Some(1)
    } else if words.iter().all(|w| word_start(&t, w).is_some()) {
        Some(2)
    } else if t.contains(&q) {
        Some(3)
    } else if words.iter().all(|w| t.contains(w)) {
        Some(4)
    } else {
        None
    }
}

impl Model {
    /// The agents and group chats in the order the sidebar shows them, once each:
    /// the tiles, who's waiting, the list and each open folder. Not the hidden ones,
    /// nor what's in a folder that's shut.
    pub fn side_shown(&self) -> Vec<SideItem> {
        let mut out: Vec<SideItem> = Vec::new();
        for sec in self.side_sections() {
            match sec.part {
                super::SidePart::Hidden => continue,
                super::SidePart::Folder {
                    collapsed: true, ..
                } => continue,
                _ => {}
            }
            for it in sec.items {
                if !out.contains(&it) {
                    out.push(it);
                }
            }
        }
        out
    }

    /// The agent or group chat `by` places on from the one open, in the sidebar's order
    /// (Alt+↓ and Alt+↑), round from the last to the first. With none of them open, the
    /// first going down and the last going up.
    pub fn side_step(&self, by: i32) -> Option<SideItem> {
        let shown = self.side_shown();
        if shown.is_empty() {
            return None;
        }
        let open = match (&self.open_room, &self.selected) {
            (Some(room), _) => Some(SideItem::Room(room.clone())),
            (None, Some(agent)) => Some(SideItem::Agent(agent.clone())),
            _ => None,
        };
        let n = shown.len() as i32;
        let at = match open.and_then(|o| shown.iter().position(|i| *i == o)) {
            Some(at) => (at as i32 + by).rem_euclid(n),
            None if by > 0 => 0,
            None => n - 1,
        };
        shown.get(at as usize).cloned()
    }

    /// Where a conversation is opened: a group chat, a task, an agent's chat, or else as
    /// a thread beside its agent's chat.
    pub fn jump_for(&self, conversation: &str) -> Option<Jump> {
        if self.room(conversation).is_some() {
            return Some(Jump::Room(conversation.to_string()));
        }
        if let Some(t) = self.tasks.iter().find(|t| t.conversation == conversation) {
            return Some(Jump::Task(t.id.clone()));
        }
        let c = self.conversations.iter().find(|c| c.id == conversation)?;
        if self.chat_of(&c.agent).as_deref() == Some(conversation) {
            return Some(Jump::Agent(c.agent.clone()));
        }
        Some(Jump::Thread {
            agent: c.agent.clone(),
            conversation: c.id.clone(),
        })
    }

    /// The chats the switcher finds, newest first: group chats, tasks, the threads
    /// beside agents' chats, branches and routines' threads. Not an agent's chat, which
    /// is the agent, nor the side questions'.
    fn chats(&self) -> Vec<Row> {
        let last = |id: &str| self.conversation_last.get(id).copied().unwrap_or(0);
        let name = |agent: &str| self.agent(agent).map(|a| a.name.clone());
        let mut out: Vec<Row> = Vec::new();
        for r in &self.rooms {
            out.push(Row {
                jump: Jump::Room(r.id.clone()),
                title: r.name.clone(),
                marks: Vec::new(),
                line: "Group chat".into(),
                at: last(&r.id),
                agent: r.members.first().cloned(),
            });
        }
        for t in &self.tasks {
            let Some(who) = name(&t.agent) else {
                continue;
            };
            out.push(Row {
                jump: Jump::Task(t.id.clone()),
                title: t.title.clone(),
                marks: Vec::new(),
                line: who,
                at: last(&t.conversation).max(t.updated),
                agent: Some(t.agent.clone()),
            });
        }
        let mut asks = std::collections::HashMap::new();
        for c in &self.conversations {
            let kept = !c.main
                && !c.side
                && c.task.is_none()
                && self.room(&c.id).is_none()
                && (c.asked_by.is_some()
                    || c.made_by.is_some()
                    || c.branch_of.is_some()
                    || c.routine.is_some());
            if !kept {
                continue;
            }
            let Some(who) = name(&c.agent) else {
                continue;
            };
            // A thread beside the chat by the label the sidebar gives it.
            if (c.asked_by.is_some() || c.made_by.is_some()) && !asks.contains_key(&c.agent) {
                asks.insert(c.agent.clone(), self.asks(&c.agent));
            }
            let label = asks
                .get(&c.agent)
                .and_then(|a| a.iter().find(|k| k.conversation == c.id))
                .map(|k| k.label.clone());
            let title = match label {
                Some(l) => l,
                None if !c.title.trim().is_empty() => c.title.clone(),
                None if c.branch_of.is_some() => "Branch".into(),
                None => "New conversation".into(),
            };
            out.push(Row {
                jump: Jump::Thread {
                    agent: c.agent.clone(),
                    conversation: c.id.clone(),
                },
                title,
                marks: Vec::new(),
                line: who,
                at: last(&c.id),
                agent: Some(c.agent.clone()),
            });
        }
        // Stable, so ones as new keep the order they came in.
        out.sort_by_key(|r| std::cmp::Reverse(r.at));
        out
    }

    /// The switcher's groups for what's typed, each ranked and none empty. With nothing
    /// typed, the agents as the sidebar shows them and the newest chats. Typed, the agents
    /// whose names (or what they're for) have it and the chats whose titles do, best
    /// first, and the messages the search found.
    pub fn switcher(&self, query: &str) -> Vec<Section> {
        let q = query.trim();
        let order = self.side_shown();
        let place = |id: &str| {
            order
                .iter()
                .position(|i| matches!(i, SideItem::Agent(a) if a == id))
                .unwrap_or(usize::MAX)
        };
        let agent_row = |a: &super::Agent| Row {
            jump: Jump::Agent(a.id.clone()),
            title: a.name.clone(),
            marks: Vec::new(),
            line: a.for_line.clone(),
            at: 0,
            agent: Some(a.id.clone()),
        };
        let mut out = Vec::new();
        let (agents, chats): (Vec<Row>, Vec<Row>) = if q.is_empty() {
            let agents = order
                .iter()
                .filter_map(|i| match i {
                    SideItem::Agent(id) => self.agent(id).map(agent_row),
                    SideItem::Room(_) => None,
                })
                .take(AGENTS_MAX)
                .collect();
            (agents, self.chats().into_iter().take(CHATS_MAX).collect())
        } else {
            let mut agents: Vec<(u8, usize, Row)> = self
                .agents
                .iter()
                .filter_map(|a| {
                    let r = rank(&a.name, q).or_else(|| rank(&a.for_line, q).map(|r| r + 10))?;
                    Some((r, place(&a.id), agent_row(a)))
                })
                .collect();
            agents.sort_by_key(|(r, at, _)| (*r, *at));
            let mut chats: Vec<(u8, Row)> = self
                .chats()
                .into_iter()
                .filter_map(|c| Some((rank(&c.title, q)?, c)))
                .collect();
            // Stable: as good a match keeps the newest first.
            chats.sort_by_key(|(r, _)| *r);
            (
                agents
                    .into_iter()
                    .map(|(_, _, a)| a)
                    .take(AGENTS_MAX)
                    .collect(),
                chats.into_iter().map(|(_, c)| c).take(CHATS_MAX).collect(),
            )
        };
        if !agents.is_empty() {
            out.push(Section {
                group: Group::Agents,
                rows: agents,
            });
        }
        if !chats.is_empty() {
            out.push(Section {
                group: Group::Chats,
                rows: chats,
            });
        }
        // Only the messages found for these very words: ones found for what was typed
        // before would change the rows under the lit one once the new ones came.
        if q.chars().count() >= 2 && self.switch.found == q {
            let messages: Vec<Row> = self
                .switch
                .hits
                .iter()
                .take(MESSAGES_MAX)
                .map(|h| {
                    let name = self
                        .agent(&h.agent)
                        .map(|a| a.name.clone())
                        .unwrap_or_default();
                    Row {
                        jump: Jump::Message {
                            conversation: h.conversation.clone(),
                            message: h.message.clone(),
                        },
                        title: h.snippet.clone(),
                        marks: h.marks.clone(),
                        line: if h.person {
                            format!("You, to {name}")
                        } else {
                            name
                        },
                        at: h.at,
                        agent: Some(h.agent.clone()),
                    }
                })
                .collect();
            if !messages.is_empty() {
                out.push(Section {
                    group: Group::Messages,
                    rows: messages,
                });
            }
        }
        out
    }

    /// Every row the switcher's arrows step through, in order: each group's, then, when
    /// something's typed, "Search every chat".
    pub fn switcher_jumps(&self, query: &str) -> Vec<Jump> {
        let mut out: Vec<Jump> = self
            .switcher(query)
            .into_iter()
            .flat_map(|s| s.rows.into_iter().map(|r| r.jump))
            .collect();
        if !query.trim().is_empty() {
            out.push(Jump::SearchAll);
        }
        out
    }

    /// Where the lit row is among `jumps`: the one that goes where `lit` does, so rows
    /// coming or going around it don't move the light to another; the first when it's
    /// gone, or none was lit.
    pub fn lit_place(jumps: &[Jump], lit: Option<&Jump>) -> usize {
        lit.and_then(|l| jumps.iter().position(|j| j == l))
            .unwrap_or(0)
    }

    /// Asks the instance for the messages with what's typed in the switcher, unless it's
    /// too short, or asked already. Too short, the messages go.
    pub fn switch_search(&mut self, query: &str) -> Option<Value> {
        let q = query.trim().to_string();
        if q.chars().count() < 2 {
            self.switch = SwitchSearch::default();
            return None;
        }
        if self.switch.found == q || self.switch.asked_for == q {
            return None;
        }
        let id = self.id("app.switch");
        self.switch.asked = id.clone();
        self.switch.asked_for = q.clone();
        Some(
            json!({"t": "cmd", "id": id, "name": "messages.search", "args": {"query": q, "limit": MESSAGES_MAX}}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three agents, one in a shut folder and one hidden; a group chat; a task; a thread
    /// Casper made beside Hermes's chat; and a branch of Juniper's.
    fn with_chats(m: &mut Model) {
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "for": "code and the build", "pinned": 5},
            {"id": "a_2", "name": "Hermes", "for": "mail"},
            {"id": "a_3", "name": "Juniper", "for": "money and the house"},
            {"id": "a_4", "name": "Nook", "group": "g_1"},
            {"id": "a_5", "name": "Old Casper", "hidden": 3}
        ]}));
        m.take(&json!({"t": "core.data", "what": "conversations", "items": [
            {"id": "c_9", "agent": "", "title": "Money", "room": {"name": "Money", "members": ["a_3", "a_2"]}, "last": 90},
            {"id": "c_1", "agent": "a_1", "title": "", "main": true, "last": 80},
            {"id": "c_2", "agent": "a_2", "title": "", "main": true, "last": 70},
            {"id": "c_5", "agent": "a_2", "title": "Inbox sweep", "made_by": "a_1", "last": 60},
            {"id": "c_6", "agent": "a_3", "title": "Budget, take two", "branch_of": "c_3", "branch_at": "m_1", "last": 50},
            {"id": "c_3", "agent": "a_3", "title": "", "main": true, "last": 40},
            {"id": "c_7", "agent": "a_1", "title": "Clean the build", "task": "t_1", "last": 30},
            {"id": "c_8", "agent": "a_1", "title": "", "side": true, "last": 20}
        ]}));
        m.tasks = vec![super::super::Task {
            id: "t_1".into(),
            agent: "a_1".into(),
            conversation: "c_7".into(),
            title: "Clean the build".into(),
            ..Default::default()
        }];
        m.take(&json!({"t": "core.data", "what": "sidebar", "items": [
            {"kind": "pinned", "agents": ["a_1"]},
            {"kind": "waiting", "agents": []},
            {"kind": "list", "items": [{"kind": "agent", "id": "a_3"}, {"kind": "room", "id": "c_9"}, {"kind": "agent", "id": "a_2"}]},
            {"kind": "group", "id": "g_1", "name": "Home", "collapsed": true, "items": [{"kind": "agent", "id": "a_4"}]},
            {"kind": "hidden", "agents": ["a_5"]},
            {"kind": "order", "items": ["a_1", "a_3", "c_9", "a_2", "a_4", "a_5"]}
        ]}));
    }

    fn titles(m: &Model, q: &str, g: Group) -> Vec<String> {
        m.switcher(q)
            .into_iter()
            .find(|s| s.group == g)
            .map(|s| s.rows.into_iter().map(|r| r.title).collect())
            .unwrap_or_default()
    }

    fn groups(m: &Model, q: &str) -> Vec<Group> {
        m.switcher(q).into_iter().map(|s| s.group).collect()
    }

    #[test]
    fn ranks_the_whole_then_the_start_then_word_starts_then_anywhere() {
        assert_eq!(rank("Casper", "casper"), Some(0));
        assert_eq!(rank("Casper", "cas"), Some(1));
        assert_eq!(rank("Old Casper", "cas"), Some(2));
        assert_eq!(rank("Budget, take two", "take bud"), Some(2));
        assert_eq!(rank("Juniper", "nip"), Some(3));
        assert_eq!(rank("Juniper", "per jun"), Some(4));
        assert_eq!(rank("Juniper", "x"), None);
        assert_eq!(rank("Juniper", "  "), None);
        assert_eq!(word_start("old casper", "cas"), Some(4));
        assert_eq!(word_start("juniper", "per"), None);
    }

    #[test]
    fn with_nothing_typed_it_shows_the_sidebars_agents_and_the_newest_chats() {
        let mut m = Model::new();
        with_chats(&mut m);
        assert_eq!(groups(&m, ""), [Group::Agents, Group::Chats]);
        // Not the one in a shut folder, nor the hidden one.
        assert_eq!(
            titles(&m, "", Group::Agents),
            ["Casper", "Juniper", "Hermes"]
        );
        // Not an agent's chat, nor the side questions'.
        assert_eq!(
            titles(&m, "", Group::Chats),
            [
                "Money",
                "Inbox sweep",
                "Budget, take two",
                "Clean the build"
            ]
        );
        let rows = &m.switcher("")[1].rows;
        assert_eq!(rows[0].line, "Group chat");
        assert_eq!(rows[1].line, "Hermes");
        assert_eq!(rows[1].at, 60);
        // No "Search every chat" without words.
        assert_eq!(m.switcher_jumps("").len(), 7);
    }

    #[test]
    fn typed_it_ranks_names_over_what_agents_are_for_and_keeps_the_sidebars_order() {
        let mut m = Model::new();
        with_chats(&mut m);
        // Casper's name starts with it, Old Casper's has it at a word's start; the
        // hidden and the folded are found too.
        assert_eq!(titles(&m, "cas", Group::Agents), ["Casper", "Old Casper"]);
        assert_eq!(titles(&m, "nook", Group::Agents), ["Nook"]);
        // A name first, then what an agent is for.
        assert_eq!(titles(&m, "mo", Group::Agents), ["Juniper"]);
        assert_eq!(titles(&m, "mo", Group::Chats), ["Money"]);
        // As good, the sidebar's order.
        assert_eq!(
            titles(&m, "e", Group::Agents),
            ["Casper", "Juniper", "Hermes", "Old Casper"]
        );
        // Chats by their titles, the best first, then the newest.
        assert_eq!(titles(&m, "the build", Group::Chats), ["Clean the build"]);
        assert_eq!(
            titles(&m, "b", Group::Chats),
            ["Budget, take two", "Clean the build", "Inbox sweep"]
        );
        assert_eq!(groups(&m, "zzz"), Vec::<Group>::new());
        assert_eq!(m.switcher_jumps("zzz"), [Jump::SearchAll]);
    }

    #[test]
    fn each_row_goes_where_its_chat_is() {
        let mut m = Model::new();
        with_chats(&mut m);
        let jumps = m.switcher_jumps("");
        assert_eq!(jumps[0], Jump::Agent("a_1".into()));
        assert_eq!(jumps[3], Jump::Room("c_9".into()));
        assert_eq!(
            jumps[4],
            Jump::Thread {
                agent: "a_2".into(),
                conversation: "c_5".into()
            }
        );
        assert_eq!(jumps[6], Jump::Task("t_1".into()));
        assert_eq!(m.jump_for("c_9"), Some(Jump::Room("c_9".into())));
        assert_eq!(m.jump_for("c_7"), Some(Jump::Task("t_1".into())));
        assert_eq!(m.jump_for("c_2"), Some(Jump::Agent("a_2".into())));
        assert_eq!(
            m.jump_for("c_6"),
            Some(Jump::Thread {
                agent: "a_3".into(),
                conversation: "c_6".into()
            })
        );
        assert_eq!(m.jump_for("c_404"), None);
    }

    #[test]
    fn messages_come_from_the_switchers_own_search_and_leave_the_sidebars_alone() {
        let mut m = Model::new();
        with_chats(&mut m);
        assert!(m.switch_search("b").is_none(), "one letter isn't searched");
        let f = m.switch_search("budget ").unwrap();
        assert_eq!(f["name"], "messages.search");
        assert_eq!(f["args"], json!({"query": "budget", "limit": MESSAGES_MAX}));
        assert!(m.switch_search("budget").is_none(), "asked already");
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": true, "value": {"results": [
            {"message": {"id": "m_7", "conversation": "c_3", "role": "agent", "agent": "a_3", "at": 33}, "snippet": "the \u{2}budget\u{3} for May"},
            {"message": {"id": "m_8", "conversation": "c_2", "role": "person", "at": 22}, "snippet": "send the \u{2}budget\u{3}"}
        ]}}));
        assert!(m.hits.is_empty(), "the sidebar's search found nothing");
        assert!(m.switch_search("budget").is_none(), "found already");
        let s = m.switcher("budget");
        let msgs = &s.iter().find(|s| s.group == Group::Messages).unwrap().rows;
        assert_eq!(msgs[0].title, "the budget for May");
        assert_eq!(msgs[0].marks, vec![Range { start: 4, end: 10 }]);
        assert_eq!(msgs[0].line, "Juniper");
        assert_eq!(msgs[1].line, "You, to Hermes");
        assert_eq!(
            msgs[1].jump,
            Jump::Message {
                conversation: "c_2".into(),
                message: "m_8".into()
            }
        );
        // Agents, chats, then messages, and last the search over every chat.
        assert_eq!(groups(&m, "budget"), [Group::Chats, Group::Messages]);
        assert_eq!(m.switcher_jumps("budget").last(), Some(&Jump::SearchAll));
        // An answer to an older search doesn't land.
        let older = m.switch_search("bud").unwrap();
        m.switch_search("budge");
        m.take(&json!({"t": "result", "id": older["id"], "ok": true, "value": {"results": []}}));
        assert_eq!(m.switch.hits.len(), 2);
        // Cleared, the messages go.
        assert!(m.switch_search("").is_none());
        assert!(m.switch.hits.is_empty());
    }

    /// Typing fast, then changing the words: what the list shows is only ever for the
    /// words typed now, and the lit row stays on what it was on as answers come in.
    #[test]
    fn the_lit_row_keeps_to_the_rows_for_what_is_typed_now() {
        let mut m = Model::new();
        with_chats(&mut m);
        let f = m.switch_search("budget").unwrap();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"results": [
            {"message": {"id": "m_7", "conversation": "c_3", "role": "agent", "agent": "a_3", "at": 33}, "snippet": "the \u{2}budget\u{3} for May"}
        ]}}));
        assert_eq!(groups(&m, "budget"), [Group::Chats, Group::Messages]);
        // Changed before the search for the new words went: the old words' messages
        // aren't shown for them.
        assert_eq!(groups(&m, "bud"), [Group::Chats]);
        assert_eq!(groups(&m, "money"), [Group::Agents, Group::Chats]);
        // The new answer lands after the person lit a row: the light stays on it.
        let jumps = m.switcher_jumps("money");
        let lit = jumps[1].clone();
        let f = m.switch_search("money").unwrap();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"results": [
            {"message": {"id": "m_9", "conversation": "c_3", "role": "agent", "agent": "a_3", "at": 95}, "snippet": "\u{2}money\u{3} talk"}
        ]}}));
        let after = m.switcher_jumps("money");
        assert_eq!(after.len(), jumps.len() + 1);
        assert_eq!(after[Model::lit_place(&after, Some(&lit))], lit);
        // A row that's gone, or none lit: the first.
        assert_eq!(
            Model::lit_place(&after, Some(&Jump::Room("c_404".into()))),
            0
        );
        assert_eq!(Model::lit_place(&after, None), 0);
        assert_eq!(Model::lit_place(&[], None), 0);
    }

    #[test]
    fn next_and_previous_go_round_the_sidebar_as_it_shows() {
        let mut m = Model::new();
        with_chats(&mut m);
        let ids = |m: &Model| -> Vec<String> {
            m.side_shown().iter().map(|i| i.id().to_string()).collect()
        };
        assert_eq!(ids(&m), ["a_1", "a_3", "c_9", "a_2"]);
        m.selected = Some("a_3".into());
        assert_eq!(m.side_step(1), Some(SideItem::Room("c_9".into())));
        assert_eq!(m.side_step(-1), Some(SideItem::Agent("a_1".into())));
        m.selected = Some("a_2".into());
        assert_eq!(m.side_step(1), Some(SideItem::Agent("a_1".into())));
        m.selected = Some("a_1".into());
        assert_eq!(m.side_step(-1), Some(SideItem::Agent("a_2".into())));
        // A group chat open is where it steps from.
        m.open_room = Some("c_9".into());
        assert_eq!(m.side_step(1), Some(SideItem::Agent("a_2".into())));
        // From one the sidebar doesn't show, the first or the last.
        m.open_room = None;
        m.selected = Some("a_4".into());
        assert_eq!(m.side_step(1), Some(SideItem::Agent("a_1".into())));
        assert_eq!(m.side_step(-1), Some(SideItem::Agent("a_2".into())));
    }
}
