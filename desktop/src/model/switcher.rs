//! The quick switcher, Ctrl+K (docs/chat.md, "Keyboard shortcuts"): what's typed finds the
//! person's agents, their chats, their apps, the settings pages and each skill, routine
//! and secret, the app's actions and messages, each group ranked, and where each goes. Everything
//! but messages is found here, from what the app has; messages by the instance's search
//! (`messages.search`), kept apart from the sidebar's.

use std::ops::Range;

use serde_json::{json, Value};

use super::{Hit, Model, SideItem};

/// How many each group shows.
pub const RECENT_MAX: usize = 8;
pub const AGENTS_MAX: usize = 5;
pub const CHATS_MAX: usize = 6;
pub const APPS_MAX: usize = 5;
pub const SETTINGS_MAX: usize = 6;
pub const ACTIONS_MAX: usize = 5;
pub const MESSAGES_MAX: usize = 5;
/// How many it keeps of what was opened lately.
pub const RECENT_KEPT: usize = 30;
/// The actions shown with nothing typed.
const ACTIONS_EMPTY: usize = 4;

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
    /// A page of the settings popup or the server's, by its id (`Page::id`).
    Page(String),
    /// One of an agent's own pages, beside its chat.
    AgentPage { agent: String, page: AgentPage },
    /// A skill, by its name, open on the Skills page.
    Skill(String),
    /// A routine, by its id, open on the Routines page.
    Routine(String),
    /// A secret, by its name, open on the Secrets page.
    Secret(String),
    /// Something the app does.
    Act(Act),
    /// One of the person's saved apps, by its id, open beside the chat.
    App(String),
}

/// An agent's own pages, which open beside its chat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AgentPage {
    Edit,
    Memory,
    Activity,
}

impl AgentPage {
    const ALL: [AgentPage; 3] = [AgentPage::Edit, AgentPage::Memory, AgentPage::Activity];

    fn key(self) -> &'static str {
        match self {
            AgentPage::Edit => "edit",
            AgentPage::Memory => "memory",
            AgentPage::Activity => "activity",
        }
    }

    /// Its title, as the page's own head says it.
    fn title(self, name: &str) -> String {
        match self {
            AgentPage::Edit => format!("Edit {name}"),
            AgentPage::Memory => format!("What {name} remembers"),
            AgentPage::Activity => format!("What {name} did"),
        }
    }

    fn line(self) -> &'static str {
        match self {
            AgentPage::Edit => "Settings",
            AgentPage::Memory => "Memory",
            AgentPage::Activity => "Activity",
        }
    }

    /// What's on it, for search to find besides its title.
    fn words(self) -> &'static str {
        match self {
            AgentPage::Edit => {
                "settings edit profile name role colour color what it's for instructions brain model effort permissions approval code mode backup program network hosts isolated secluded runs on connections mcp servers skills tables memories routines files tokens versions start fresh"
            }
            AgentPage::Memory => "memory memories remembers notes knows",
            AgentPage::Activity => "activity did done runs log history tools",
        }
    }
}

/// Something the app does, from the switcher.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    NewAgent,
    NewRoom,
    WriteMessage,
    StopReply,
    Settings,
    Shortcuts,
    Search,
    FindInChat,
    Sidebar,
    Pinned,
    Dark,
    Light,
    SystemTheme,
    WhatsNew,
}

impl Act {
    /// Every action, in the order the switcher lists them: its key for the recent
    /// ones, its name, the shortcut's name in Ctrl+/'s list, and other words for it.
    #[rustfmt::skip]
    const ALL: [(Act, &'static str, &'static str, Option<&'static str>, &'static str); 14] = [
        (Act::NewAgent, "new-agent", "New agent", Some("New agent"), "make create add"),
        (Act::NewRoom, "new-room", "New group chat", None, "room make create add members"),
        (Act::WriteMessage, "write", "Write a message", Some("Write a message"), "composer type focus"),
        (Act::StopReply, "stop", "Stop the reply", Some("Stop the reply"), "cancel halt interrupt"),
        (Act::Settings, "settings", "Settings", Some("Settings"), "preferences options prefs config"),
        (Act::Shortcuts, "shortcuts", "Keyboard shortcuts", Some("Keyboard shortcuts"), "keys hotkeys list"),
        (Act::Search, "search", "Search every chat", Some("Search every chat"), "find messages"),
        (Act::FindInChat, "find", "Find in the chat", Some("Find in the chat"), "search this"),
        (Act::Sidebar, "sidebar", "Show or hide the sidebar", Some("Show or hide the sidebar"), "toggle collapse"),
        (Act::Pinned, "pinned", "Pinned messages", Some("Pinned messages"), "pins"),
        (Act::Dark, "dark", "Dark theme", None, "appearance mode night colours colors"),
        (Act::Light, "light", "Light theme", None, "appearance mode day colours colors"),
        (Act::SystemTheme, "system-theme", "Theme as the system has it", None, "appearance mode auto colours colors"),
        (Act::WhatsNew, "whats-new", "What's new", None, "release notes changelog update version"),
    ];

    fn entry(
        self,
    ) -> (
        Act,
        &'static str,
        &'static str,
        Option<&'static str>,
        &'static str,
    ) {
        Act::ALL
            .into_iter()
            .find(|e| e.0 == self)
            .unwrap_or(Act::ALL[0])
    }
}

impl Jump {
    /// How the recent list keeps it; none for a message or the search over every chat.
    pub fn key(&self) -> Option<String> {
        Some(match self {
            Jump::Agent(a) => format!("agent:{a}"),
            Jump::Room(r) => format!("room:{r}"),
            Jump::Task(t) => format!("task:{t}"),
            Jump::Thread {
                agent,
                conversation,
            } => format!("thread:{agent}:{conversation}"),
            Jump::Page(p) => format!("page:{p}"),
            Jump::AgentPage { agent, page } => format!("agent-page:{agent}:{}", page.key()),
            Jump::Skill(name) => format!("skill:{name}"),
            Jump::Routine(id) => format!("routine:{id}"),
            Jump::Secret(name) => format!("secret:{name}"),
            Jump::Act(a) => format!("act:{}", a.entry().1),
            Jump::App(id) => format!("app:{id}"),
            Jump::Message { .. } | Jump::SearchAll => return None,
        })
    }

    pub fn from_key(key: &str) -> Option<Jump> {
        let (kind, rest) = key.split_once(':')?;
        let two = || {
            rest.split_once(':')
                .map(|(a, b)| (a.to_string(), b.to_string()))
        };
        Some(match kind {
            "agent" => Jump::Agent(rest.into()),
            "room" => Jump::Room(rest.into()),
            "task" => Jump::Task(rest.into()),
            "thread" => {
                let (agent, conversation) = two()?;
                Jump::Thread {
                    agent,
                    conversation,
                }
            }
            "page" => Jump::Page(rest.into()),
            "agent-page" => {
                let (agent, page) = two()?;
                let page = AgentPage::ALL.into_iter().find(|p| p.key() == page)?;
                Jump::AgentPage { agent, page }
            }
            "skill" => Jump::Skill(rest.into()),
            "routine" => Jump::Routine(rest.into()),
            "secret" => Jump::Secret(rest.into()),
            "act" => Jump::Act(Act::ALL.into_iter().find(|e| e.1 == rest)?.0),
            "app" => Jump::App(rest.into()),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Group {
    Recent,
    Agents,
    Chats,
    Apps,
    Settings,
    Actions,
    Messages,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Recent => "Recent",
            Group::Agents => "Agents",
            Group::Chats => "Chats",
            Group::Apps => "Apps",
            Group::Settings => "Settings",
            Group::Actions => "Actions",
            Group::Messages => "Messages",
        }
    }
}

/// One row of the switcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub jump: Jump,
    /// An agent's name, a chat's title, a page's or an action's name, or a message's
    /// words around the match.
    pub title: String,
    /// The matched letters in `title`.
    pub marks: Vec<Range<usize>>,
    /// What an agent is for, whose chat it is ("Group chat" for one), where a page is
    /// ("Settings · Agents", with the word on it that was found), or who wrote a message.
    pub line: String,
    /// When a chat last had a message, or a message's: 0 for the rest.
    pub at: i64,
    /// The agent whose thread the row shows.
    pub agent: Option<String>,
    /// An action's shortcut, as this computer writes it.
    pub keys: String,
}

impl Row {
    fn new(jump: Jump, title: String, line: String) -> Row {
        Row {
            jump,
            title,
            marks: Vec::new(),
            line,
            at: 0,
            agent: None,
            keys: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub group: Group,
    pub rows: Vec<Row>,
    /// How many the group found, of which `rows` are the best.
    pub found: usize,
}

/// A page the switcher opens: one of the settings popup's or the server's, as the app
/// has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub name: String,
    /// Where it is: "Settings · Agents", or "Server".
    pub place: String,
    /// What's on it, for search to find besides its name.
    pub words: String,
}

/// The switcher's search of messages: what it asked last, and what came. And the pages
/// it opens, and what it opened lately.
#[derive(Clone, Debug, Default)]
pub struct SwitchSearch {
    /// The command on its way, and its words.
    pub(super) asked: String,
    pub(super) asked_for: String,
    /// The words the hits are for.
    pub(super) found: String,
    pub hits: Vec<Hit>,
    pub pages: Vec<Page>,
    /// What was opened lately, the last first.
    pub recent: Vec<Jump>,
}

/// What's typed, split: `>` for actions only, `@` for agents only, and the words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Only {
    All,
    Actions,
    Agents,
}

pub fn only(query: &str) -> (Only, &str) {
    let q = query.trim_start();
    if let Some(rest) = q.strip_prefix('>') {
        (Only::Actions, rest.trim())
    } else if let Some(rest) = q.strip_prefix('@') {
        (Only::Agents, rest.trim())
    } else {
        (Only::All, q.trim())
    }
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

/// Ranges in order, those that touch or overlap made one.
fn merged(mut marks: Vec<Range<usize>>) -> Vec<Range<usize>> {
    marks.sort_by_key(|m| m.start);
    let mut out: Vec<Range<usize>> = Vec::new();
    for m in marks {
        match out.last_mut() {
            Some(last) if m.start <= last.end => last.end = last.end.max(m.end),
            _ => out.push(m),
        }
    }
    out
}

/// The query's letters in order in `low`, from a word's start, as close together as
/// they come: where each is, by bytes. None when they aren't, or are spread too far.
fn letters_in(low: &str, letters: &[char]) -> Option<Vec<Range<usize>>> {
    let first = *letters.first()?;
    let mut best: Option<(usize, Vec<Range<usize>>)> = None;
    for (start, _) in low.match_indices(first) {
        if low[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric())
        {
            continue;
        }
        let mut at = start + first.len_utf8();
        let mut marks = Vec::new();
        marks.push(start..at);
        let mut all = true;
        for &c in &letters[1..] {
            match low[at..].find(c) {
                Some(j) => {
                    let from = at + j;
                    at = from + c.len_utf8();
                    marks.push(from..at);
                }
                None => {
                    all = false;
                    break;
                }
            }
        }
        if !all {
            // From a later start, fewer letters are left to find them in.
            break;
        }
        let spread = at - start;
        if best.as_ref().is_none_or(|(s, _)| spread < *s) {
            best = Some((spread, marks));
        }
    }
    let (spread, marks) = best?;
    (spread <= letters.len() * 3 + 4).then(|| merged(marks))
}

/// How well `text` answers `query`, as `rank` has it, then (5) its letters in order from
/// a word's start, as "nwag" finds "New agent"; and where in `text` the matched letters
/// are, for marking them.
pub fn matched(text: &str, query: &str) -> Option<(u8, Vec<Range<usize>>)> {
    let low = text.to_lowercase();
    // Marks are places in `text`, which lower case mustn't have moved.
    let same = low.len() == text.len();
    let q = query.trim().to_lowercase();
    if let Some(r) = rank(text, query) {
        let mut marks = Vec::new();
        if same {
            match r {
                0 | 1 | 3 => {
                    if let Some(i) = low.find(&q) {
                        marks.push(i..i + q.len());
                    }
                }
                _ => {
                    for w in q.split_whitespace() {
                        let at = if r == 2 {
                            word_start(&low, w)
                        } else {
                            low.find(w)
                        };
                        if let Some(i) = at {
                            marks.push(i..i + w.len());
                        }
                    }
                }
            }
        }
        return Some((r, merged(marks)));
    }
    let letters: Vec<char> = q.chars().filter(|c| !c.is_whitespace()).collect();
    if letters.len() < 2 || !same {
        return None;
    }
    letters_in(&low, &letters).map(|m| (5, m))
}

/// How well something with a name and words about it answers `query`: by its name as
/// `matched` has it; else (10 and on) each word of the query in its name or its words,
/// with the word of its words that was found.
fn scored(
    title: &str,
    words: &str,
    query: &str,
) -> Option<(u16, Vec<Range<usize>>, Option<String>)> {
    if let Some((r, marks)) = matched(title, query) {
        return Some((u16::from(r) * 100, marks, None));
    }
    let all = format!("{title} {words}");
    let r = rank(&all, query)?;
    let low = title.to_lowercase();
    let same = low.len() == title.len();
    let q = query.trim().to_lowercase();
    let mut marks = Vec::new();
    let mut hit: Option<(usize, String)> = None;
    for w in q.split_whitespace() {
        match word_start(&low, w) {
            Some(i) if same => marks.push(i..i + w.len()),
            Some(_) => {}
            None if hit.is_none() => {
                let at = |f: &dyn Fn(&str) -> bool| {
                    words
                        .split_whitespace()
                        .enumerate()
                        .find(|(_, x)| f(&x.to_lowercase()))
                        .map(|(i, x)| (i, x.to_string()))
                };
                hit = at(&|x| x.starts_with(w)).or_else(|| at(&|x| x.contains(w)));
            }
            None => {}
        }
    }
    // As good, the page that has the word nearer the start of what's on it.
    let place = hit.as_ref().map_or(99, |(i, _)| (*i).min(99)) as u16;
    Some((
        u16::from(10 + r) * 100 + place,
        merged(marks),
        hit.map(|(_, w)| w),
    ))
}

/// `rows` that `score` finds, best first; as good, the one opened more lately, then the
/// order they came in. Each with its marks, and its line with the word that was found.
fn ranked(
    rows: Vec<Row>,
    recent: &[Jump],
    score: impl Fn(&Row) -> Option<(u16, Vec<Range<usize>>, Option<String>)>,
) -> (Vec<Row>, u16) {
    let lately = |j: &Jump| recent.iter().position(|r| r == j).unwrap_or(usize::MAX);
    let mut found: Vec<(u16, usize, usize, Row)> = rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, mut row)| {
            let (r, marks, hit) = score(&row)?;
            row.marks = marks;
            let said = |w: &str| row.line.to_lowercase().contains(&w.to_lowercase());
            if let Some(w) = hit.filter(|w| !said(w)) {
                row.line = if row.line.is_empty() {
                    w
                } else {
                    format!("{} · {w}", row.line)
                };
            }
            Some((r, lately(&row.jump), i, row))
        })
        .collect();
    found.sort_by_key(|(r, l, i, _)| (*r, *l, *i));
    let best = found.first().map_or(u16::MAX, |f| f.0);
    (found.into_iter().map(|(_, _, _, row)| row).collect(), best)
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

    fn agent_row(&self, a: &super::Agent) -> Row {
        Row {
            agent: Some(a.id.clone()),
            ..Row::new(
                Jump::Agent(a.id.clone()),
                a.name.clone(),
                a.for_line.clone(),
            )
        }
    }

    /// Every agent, as the sidebar shows them first, then the rest (hidden, or in a
    /// folder that's shut).
    fn agents_in_order(&self) -> Vec<Row> {
        let order = self.side_shown();
        let place = |id: &str| {
            order
                .iter()
                .position(|i| matches!(i, SideItem::Agent(a) if a == id))
                .unwrap_or(usize::MAX)
        };
        let mut agents: Vec<&super::Agent> = self.agents.iter().collect();
        // Stable, so the rest keep the order they came in.
        agents.sort_by_key(|a| place(&a.id));
        agents.into_iter().map(|a| self.agent_row(a)).collect()
    }

    /// The agents the sidebar shows, in its order.
    fn agents_shown(&self) -> Vec<Row> {
        self.side_shown()
            .iter()
            .filter_map(|i| match i {
                SideItem::Agent(id) => self.agent(id).map(|a| self.agent_row(a)),
                SideItem::Room(_) => None,
            })
            .collect()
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
                at: last(&r.id),
                agent: r.members.first().cloned(),
                ..Row::new(
                    Jump::Room(r.id.clone()),
                    r.name.clone(),
                    "Group chat".into(),
                )
            });
        }
        for t in &self.tasks {
            let Some(who) = name(&t.agent) else {
                continue;
            };
            out.push(Row {
                at: last(&t.conversation).max(t.updated),
                agent: Some(t.agent.clone()),
                ..Row::new(Jump::Task(t.id.clone()), t.title.clone(), who)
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
                at: last(&c.id),
                agent: Some(c.agent.clone()),
                ..Row::new(
                    Jump::Thread {
                        agent: c.agent.clone(),
                        conversation: c.id.clone(),
                    },
                    title,
                    who,
                )
            });
        }
        // Stable, so ones as new keep the order they came in.
        out.sort_by_key(|r| std::cmp::Reverse(r.at));
        out
    }

    /// The pages the switcher opens: the settings popup's and the server's, then each
    /// agent's own, with what's on each to be found by.
    fn pages(&self) -> Vec<(Row, String)> {
        let mut out: Vec<(Row, String)> = self
            .switch
            .pages
            .iter()
            .map(|p| {
                (
                    Row::new(Jump::Page(p.id.clone()), p.name.clone(), p.place.clone()),
                    format!("{} {}", p.place.to_lowercase(), p.words),
                )
            })
            .collect();
        out.extend(self.items());
        for a in self.agents_in_order() {
            let Some(id) = a.agent.clone() else {
                continue;
            };
            for page in AgentPage::ALL {
                out.push((
                    Row {
                        agent: Some(id.clone()),
                        ..Row::new(
                            Jump::AgentPage {
                                agent: id.clone(),
                                page,
                            },
                            page.title(&a.title),
                            page.line().into(),
                        )
                    },
                    page.words().into(),
                ));
            }
        }
        out
    }

    /// Each of the person's skills, routines and secrets, which open on their page with
    /// it picked (LOO-493): its name, a line that starts with the page's name and says
    /// what the page's list says of it, and what else it's found by.
    fn items(&self) -> Vec<(Row, String)> {
        let line = |page: &str, rest: &[&str]| {
            std::iter::once(page)
                .chain(rest.iter().copied().filter(|s| !s.is_empty()))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let mut out = Vec::new();
        for k in &self.skills {
            let about = k.description.lines().next().unwrap_or_default();
            out.push((
                Row::new(
                    Jump::Skill(k.name.clone()),
                    k.name.clone(),
                    line("Skills", &[about]),
                ),
                k.description.clone(),
            ));
        }
        for r in &self.routines {
            let agent = self
                .agent(&r.agent)
                .map(|a| a.name.clone())
                .unwrap_or_default();
            let (went, _) = super::routine_went(r);
            out.push((
                Row::new(
                    Jump::Routine(r.id.clone()),
                    r.name.clone(),
                    line("Routines", &[&agent, &went]),
                ),
                format!("{} {}", r.when, r.prompt),
            ));
        }
        let now = super::now_ms();
        for s in &self.secrets {
            out.push((
                Row::new(
                    Jump::Secret(s.name.clone()),
                    s.name.clone(),
                    line("Secrets", &[&s.line(now)]),
                ),
                format!(
                    "{} {} {} {}",
                    super::vault::kind_words(&s.kind),
                    s.username,
                    s.sites.join(" "),
                    s.note
                ),
            ));
        }
        out
    }

    /// The app's actions, each with its shortcut, and other words for it.
    fn acts(&self) -> Vec<(Row, &'static str)> {
        let keys = super::shortcuts::all(cfg!(target_os = "macos"));
        Act::ALL
            .into_iter()
            .map(|(act, _, name, shortcut, words)| {
                let keys = shortcut
                    .and_then(|s| keys.iter().find(|k| k.what == s))
                    .map(|k| k.keys.clone())
                    .unwrap_or_default();
                (
                    Row {
                        keys,
                        ..Row::new(Jump::Act(act), name.into(), String::new())
                    },
                    words,
                )
            })
            .collect()
    }

    /// The row a jump shows as, while it's still there to go to.
    fn row_of(&self, jump: &Jump) -> Option<Row> {
        match jump {
            Jump::Agent(a) => self.agent(a).map(|a| self.agent_row(a)),
            Jump::Room(_) | Jump::Task(_) | Jump::Thread { .. } => {
                self.chats().into_iter().find(|r| r.jump == *jump)
            }
            Jump::Page(_)
            | Jump::AgentPage { .. }
            | Jump::Skill(_)
            | Jump::Routine(_)
            | Jump::Secret(_) => self
                .pages()
                .into_iter()
                .map(|(r, _)| r)
                .find(|r| r.jump == *jump),
            Jump::Act(_) => self
                .acts()
                .into_iter()
                .map(|(r, _)| r)
                .find(|r| r.jump == *jump),
            Jump::App(_) => self.app_rows().into_iter().find(|r| r.jump == *jump),
            Jump::Message { .. } | Jump::SearchAll => None,
        }
    }

    /// The person's apps, oldest first, each with the name of the agent that saved it.
    fn app_rows(&self) -> Vec<Row> {
        self.apps
            .list
            .iter()
            .flatten()
            .map(|a| {
                let name = self
                    .agent(&a.agent)
                    .map(|x| x.name.clone())
                    .unwrap_or_default();
                Row {
                    agent: Some(a.agent.clone()),
                    ..Row::new(Jump::App(a.id.clone()), a.name.clone(), name)
                }
            })
            .collect()
    }

    /// Asks for what the switcher finds that the app may not have yet: the person's
    /// skills, routines, secrets and apps.
    pub fn load_switch_items(&mut self) -> Vec<Value> {
        let id = self.id("app.secrets");
        vec![
            self.load_skills(),
            self.load_routines(),
            json!({"t": "cmd", "id": id, "name": "secret.list"}),
            self.load_apps(),
        ]
    }

    /// Keeps that the switcher opened `jump`, the last first.
    pub fn switch_seen(&mut self, jump: &Jump) {
        if jump.key().is_none() {
            return;
        }
        self.switch.recent.retain(|j| j != jump);
        self.switch.recent.insert(0, jump.clone());
        self.switch.recent.truncate(RECENT_KEPT);
    }

    /// The switcher's groups for what's typed, each ranked and none empty.
    ///
    /// With nothing typed: Recent, what was opened lately and then the sidebar's agents
    /// and the newest chats to fill it, and the first actions. Typed: the agents whose
    /// names (or what they're for) have it, the chats whose titles do, the pages, the
    /// actions, and the messages the search found, best first. `>` finds only actions,
    /// and `@` only agents.
    pub fn switcher(&self, query: &str) -> Vec<Section> {
        let (only, q) = only(query);
        let mut out = Vec::new();
        // Each group with its best match, by which the groups typed for are in order.
        let mut push = |group: Group, (rows, best): (Vec<Row>, u16), max: usize| {
            if !rows.is_empty() {
                out.push((
                    best,
                    Section {
                        group,
                        found: rows.len(),
                        rows: rows.into_iter().take(max).collect(),
                    },
                ));
            }
        };
        let recent = &self.switch.recent;
        let acts = || self.acts().into_iter().map(|(r, _)| r).collect::<Vec<_>>();
        match (only, q.is_empty()) {
            (Only::All, true) => {
                let mut rows: Vec<Row> = Vec::new();
                let fill = recent
                    .iter()
                    .filter_map(|j| self.row_of(j))
                    .chain(self.agents_shown())
                    .chain(self.chats());
                for r in fill {
                    if rows.len() == RECENT_MAX {
                        break;
                    }
                    if !rows.iter().any(|x| x.jump == r.jump) {
                        rows.push(r);
                    }
                }
                push(Group::Recent, (rows, 0), RECENT_MAX);
                push(Group::Actions, (acts(), 0), ACTIONS_EMPTY);
            }
            (Only::Actions, true) => push(Group::Actions, (acts(), 0), usize::MAX),
            (Only::Agents, true) => push(Group::Agents, (self.agents_shown(), 0), usize::MAX),
            (_, false) => {
                let for_line: std::collections::HashMap<String, String> = self
                    .agents
                    .iter()
                    .map(|a| (a.id.clone(), a.for_line.clone()))
                    .collect();
                if only != Only::Actions {
                    let agents = ranked(self.agents_in_order(), recent, |r| {
                        let id = r.agent.as_deref().unwrap_or_default();
                        scored(&r.title, for_line.get(id).map_or("", |s| s), q)
                            .map(|(s, m, _)| (s, m, None))
                    });
                    let max = if only == Only::Agents {
                        usize::MAX
                    } else {
                        AGENTS_MAX
                    };
                    push(Group::Agents, agents, max);
                }
                if only == Only::All {
                    let chats = ranked(self.chats(), recent, |r| {
                        matched(&r.title, q).map(|(s, m)| (u16::from(s) * 100, m, None))
                    });
                    push(Group::Chats, chats, CHATS_MAX);
                    // An app by its name, or its view's title.
                    let titles: std::collections::HashMap<String, String> = self
                        .apps
                        .list
                        .iter()
                        .flatten()
                        .map(|a| (a.id.clone(), a.title.clone()))
                        .collect();
                    let apps = ranked(self.app_rows(), recent, |r| {
                        let Jump::App(id) = &r.jump else {
                            return None;
                        };
                        scored(&r.title, titles.get(id).map_or("", |s| s), q)
                            .map(|(s, m, _)| (s, m, None))
                    });
                    push(Group::Apps, apps, APPS_MAX);
                    let pages = self.pages();
                    let words: std::collections::HashMap<String, String> = pages
                        .iter()
                        .filter_map(|(r, w)| Some((r.jump.key()?, w.clone())))
                        .collect();
                    let pages = ranked(pages.into_iter().map(|(r, _)| r).collect(), recent, |r| {
                        let w = r.jump.key().and_then(|k| words.get(&k).cloned());
                        scored(&r.title, &w.unwrap_or_default(), q)
                    });
                    push(Group::Settings, pages, SETTINGS_MAX);
                }
                if only != Only::Agents {
                    let words: Vec<(Jump, &str)> =
                        self.acts().into_iter().map(|(r, w)| (r.jump, w)).collect();
                    let acts = ranked(acts(), recent, |r| {
                        let w = words.iter().find(|(j, _)| *j == r.jump).map_or("", |x| x.1);
                        scored(&r.title, w, q).map(|(s, m, _)| (s, m, None))
                    });
                    let max = if only == Only::Actions {
                        usize::MAX
                    } else {
                        ACTIONS_MAX
                    };
                    push(Group::Actions, acts, max);
                }
            }
        }
        // Only the messages found for these very words: ones found for what was typed
        // before would change the rows under the lit one once the new ones came.
        if only == Only::All && q.chars().count() >= 2 && self.switch.found == q {
            let messages: Vec<Row> = self
                .switch
                .hits
                .iter()
                .map(|h| Row {
                    marks: h.marks.clone(),
                    at: h.at,
                    agent: (!h.agent.is_empty()).then(|| h.agent.clone()),
                    ..Row::new(
                        Jump::Message {
                            conversation: h.conversation.clone(),
                            message: h.message.clone(),
                        },
                        h.snippet.clone(),
                        self.hit_author(h),
                    )
                })
                .collect();
            push(Group::Messages, (messages, u16::MAX), MESSAGES_MAX);
        }
        // Stable: as good, Agents, Chats, Apps, Settings, Actions, then Messages.
        out.sort_by_key(|(best, _)| *best);
        out.into_iter().map(|(_, s)| s).collect()
    }

    /// Every row the switcher's arrows step through, in order: each group's, then, when
    /// words are typed, "Search every chat".
    pub fn switcher_jumps(&self, query: &str) -> Vec<Jump> {
        let mut out: Vec<Jump> = self
            .switcher(query)
            .into_iter()
            .flat_map(|s| s.rows.into_iter().map(|r| r.jump))
            .collect();
        if Self::searches_all(query) {
            out.push(Jump::SearchAll);
        }
        out
    }

    /// Whether the switcher ends with "Search every chat": when words are typed, not
    /// after `>` or `@`.
    pub fn searches_all(query: &str) -> bool {
        matches!(only(query), (Only::All, q) if !q.is_empty())
    }

    /// Where the lit row is among `jumps`: the one that goes where `lit` does, so rows
    /// coming or going around it don't move the light to another; the first when it's
    /// gone, or none was lit.
    pub fn lit_place(jumps: &[Jump], lit: Option<&Jump>) -> usize {
        lit.and_then(|l| jumps.iter().position(|j| j == l))
            .unwrap_or(0)
    }

    /// Asks the instance for the messages with what's typed in the switcher, unless it's
    /// too short, for actions or agents only, or asked already. Too short, the messages
    /// go.
    pub fn switch_search(&mut self, query: &str) -> Option<Value> {
        let (only, q) = only(query);
        let q = q.to_string();
        if only != Only::All || q.chars().count() < 2 {
            self.switch.asked.clear();
            self.switch.asked_for.clear();
            self.switch.found.clear();
            self.switch.hits.clear();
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
    fn apps_are_found_by_name_or_title_with_the_agent_that_made_them() {
        let mut m = Model::new();
        with_chats(&mut m);
        let app = |id: &str, name: &str, title: &str| crate::model::weft_apps::App {
            id: id.into(),
            name: name.into(),
            icon: "drum".into(),
            icon_ops: Default::default(),
            title: title.into(),
            agent: "a_1".into(),
            at: 5,
            logic: true,
        };
        m.apps.list = Some(vec![
            app("app_1", "drum machine", "Drums"),
            app("app_2", "packing list", "Cabin"),
        ]);
        let s = m.switcher("drum");
        let apps = s.iter().find(|s| s.group == Group::Apps).unwrap();
        assert_eq!(apps.rows.len(), 1);
        let row = &apps.rows[0];
        assert_eq!(
            (&row.jump, row.line.as_str()),
            (&Jump::App("app_1".into()), "Casper")
        );
        assert_eq!(row.marks.len(), 1);
        assert_eq!(row.marks[0], 0..4);
        // Its view's title finds it too, and it's kept among what was opened lately.
        assert_eq!(titles(&m, "cabin", Group::Apps), ["packing list"]);
        let key = Jump::App("app_2".into()).key().unwrap();
        assert_eq!(Jump::from_key(&key), Some(Jump::App("app_2".into())));
        m.switch_seen(&Jump::App("app_2".into()));
        assert_eq!(titles(&m, "", Group::Recent)[0], "packing list");
        // The switcher asks for them as it opens.
        let asked = m.load_switch_items();
        assert!(asked.iter().any(|f| f["name"] == "app.list"));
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
    fn with_nothing_typed_it_shows_recent_then_the_sidebars_agents_and_the_newest_chats() {
        let mut m = Model::new();
        with_chats(&mut m);
        assert_eq!(groups(&m, ""), [Group::Recent, Group::Actions]);
        // Nothing opened yet: the sidebar's agents, not the one in a shut folder nor the
        // hidden one, then the newest chats, not an agent's chat nor the side questions'.
        assert_eq!(
            titles(&m, "", Group::Recent),
            [
                "Casper",
                "Juniper",
                "Hermes",
                "Money",
                "Inbox sweep",
                "Budget, take two",
                "Clean the build"
            ]
        );
        let rows = &m.switcher("")[0].rows;
        assert_eq!(rows[3].line, "Group chat");
        assert_eq!(rows[4].line, "Hermes");
        assert_eq!(rows[4].at, 60);
        assert_eq!(
            titles(&m, "", Group::Actions),
            [
                "New agent",
                "New group chat",
                "Write a message",
                "Stop the reply"
            ]
        );
        // No "Search every chat" without words.
        assert_eq!(m.switcher_jumps("").len(), 11);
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
    fn both_sides_of_a_room_match_open_the_room_not_the_responding_agent() {
        let mut m = Model::new();
        with_chats(&mut m);
        let results = json!({"results":[
            {"message":{"id":"first","conversation":"c_9","role":"person"},"snippet":"July"},
            {"message":{"id":"second","conversation":"c_9","role":"agent","agent":"a_3"},"snippet":"July"}
        ]});
        for cmd in [m.search("July").unwrap(), m.switch_search("July").unwrap()] {
            m.take(&json!({"t":"result","id":cmd["id"],"ok":true,"value":results}));
        }
        assert_eq!(m.hits, m.switch.hits);
        assert_eq!(m.hits.len(), 2);
        assert_eq!(m.hit_author(&m.hits[0]), "You, to Money");
        assert_eq!(m.hit_author(&m.hits[1]), "Juniper in Money");
        for hit in &m.hits {
            assert_eq!(
                m.jump_for(&hit.conversation),
                Some(Jump::Room("c_9".into()))
            );
        }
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
        // The group with the best match first: the chat called that, then the agent for it.
        assert_eq!(groups(&m, "money"), [Group::Chats, Group::Agents]);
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

    fn with_pages(m: &mut Model) {
        let page = |id: &str, name: &str, place: &str, words: &str| Page {
            id: id.into(),
            name: name.into(),
            place: place.into(),
            words: words.into(),
        };
        m.switch.pages = vec![
            page(
                "pop-appearance",
                "Appearance",
                "Settings · You",
                "theme dark light",
            ),
            page(
                "pop-app",
                "Notifications and sounds",
                "Settings · You",
                "notifications sounds volume cues quiet hours dictation preview",
            ),
            page(
                "pop-voice",
                "Voice",
                "Settings · You",
                "dictation mic speech",
            ),
            page(
                "pop-programs",
                "Brains",
                "Settings · Agents",
                "models claude codex",
            ),
            page(
                "pop-secrets",
                "Secrets",
                "Settings · Agents",
                "keys passwords",
            ),
            page("pop-server", "This server", "Server", "address devices"),
        ];
    }

    #[test]
    fn matches_mark_the_letters_found_and_letters_in_order_count_last() {
        assert_eq!(
            matched("Casper", "cas"),
            Some((1, vec![Range { start: 0, end: 3 }]))
        );
        assert_eq!(
            matched("Old Casper", "cas"),
            Some((2, vec![Range { start: 4, end: 7 }]))
        );
        assert_eq!(
            matched("Budget, take two", "take bud"),
            Some((2, vec![0..3, 8..12]))
        );
        // Letters in order from a word's start, as close as they come.
        assert_eq!(
            matched("New agent", "nwag"),
            Some((5, vec![0..1, 2..3, 4..6]))
        );
        assert_eq!(
            matched("Show or hide the sidebar", "sbar"),
            Some((5, vec![17..18, 21..24]))
        );
        // Not from the middle of a word, nor spread too far, nor one letter.
        assert_eq!(matched("Casper", "spr"), None);
        assert_eq!(matched("Keyboard shortcuts", "kz"), None);
        assert_eq!(
            matched("Casper", "c"),
            Some((1, vec![Range { start: 0, end: 1 }]))
        );
        assert_eq!(matched("Juniper", "x"), None);
    }

    #[test]
    fn settings_pages_and_each_agents_own_are_found_by_name_and_by_whats_on_them() {
        let mut m = Model::new();
        with_chats(&mut m);
        with_pages(&mut m);
        assert_eq!(titles(&m, "secr", Group::Settings), ["Secrets"]);
        assert_eq!(titles(&m, "brains", Group::Settings), ["Brains"]);
        // By what's on it, which its line says.
        let s = m.switcher("dictation");
        let voice = &s.iter().find(|s| s.group == Group::Settings).unwrap().rows[0];
        assert_eq!(voice.title, "Voice");
        assert_eq!(voice.line, "Settings · You · dictation");
        assert_eq!(voice.jump, Jump::Page("pop-voice".into()));
        // Before a page that has the word further down what's on it.
        assert_eq!(
            titles(&m, "dictation", Group::Settings),
            ["Voice", "Notifications and sounds"]
        );
        // "settings" finds every page of the popup, then the agents' own, and the action.
        let s = m.switcher("settings");
        let set = s.iter().find(|s| s.group == Group::Settings).unwrap();
        assert_eq!(set.rows.len(), SETTINGS_MAX);
        assert_eq!(set.found, 5 + 5);
        assert_eq!(set.rows[0].title, "Appearance");
        // Not "settings" again on a line that says it.
        assert_eq!(set.rows[0].line, "Settings · You");
        assert_eq!(titles(&m, "settings", Group::Actions), ["Settings"]);
        // The action is called that, so its group comes first, lit.
        assert_eq!(groups(&m, "settings")[0], Group::Actions);
        assert_eq!(m.switcher_jumps("settings")[0], Jump::Act(Act::Settings));
        // An agent's own pages, by its name and what's on them.
        let s = m.switcher("casper code mode");
        let set = s.iter().find(|s| s.group == Group::Settings).unwrap();
        assert_eq!(set.rows[0].title, "Edit Casper");
        assert_eq!(set.rows[0].marks, vec![Range { start: 5, end: 11 }]);
        assert_eq!(
            set.rows[0].jump,
            Jump::AgentPage {
                agent: "a_1".into(),
                page: AgentPage::Edit
            }
        );
        assert_eq!(
            titles(&m, "what juniper remembers", Group::Settings),
            ["What Juniper remembers"]
        );
    }

    #[test]
    fn single_skills_routines_and_secrets_are_found_with_their_pages_name() {
        let mut m = Model::new();
        with_chats(&mut m);
        with_pages(&mut m);
        m.skills = vec![super::super::Skill {
            name: "github-pr-review".into(),
            description: "Review a pull request before it merges\nThen say what to fix.".into(),
            body: String::new(),
        }];
        m.routines = vec![super::super::Routine {
            id: "r_1".into(),
            name: "GitHub digest".into(),
            agent: "a_3".into(),
            prompt: "Sum up what changed in the repos".into(),
            when: "every day at 09:00".into(),
            ..Default::default()
        }];
        m.secrets = vec![super::super::Secret {
            name: "GitHub".into(),
            kind: "password".into(),
            sites: vec!["github.com".into()],
            set: true,
            ..Default::default()
        }];
        // In Settings, the best first, each line starting with its page's name and
        // saying what the page's list says of it.
        let s = m.switcher("github");
        let set = s.iter().find(|s| s.group == Group::Settings).unwrap();
        let rows: Vec<(&str, &str, &Jump)> = set
            .rows
            .iter()
            .map(|r| (r.title.as_str(), r.line.as_str(), &r.jump))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "GitHub",
                    "Secrets · github.com",
                    &Jump::Secret("GitHub".into())
                ),
                (
                    "github-pr-review",
                    "Skills · Review a pull request before it merges",
                    &Jump::Skill("github-pr-review".into())
                ),
                (
                    "GitHub digest",
                    "Routines · Juniper · Not run yet",
                    &Jump::Routine("r_1".into())
                ),
            ]
        );
        // By what's in them too: a routine's prompt, a secret's site.
        assert_eq!(titles(&m, "sum up", Group::Settings), ["GitHub digest"]);
        assert_eq!(titles(&m, "github.com", Group::Settings), ["GitHub"]);
        // Kept among what was opened lately, and back with nothing typed.
        for j in [
            Jump::Skill("github-pr-review".into()),
            Jump::Routine("r_1".into()),
            Jump::Secret("GitHub".into()),
        ] {
            assert_eq!(Jump::from_key(&j.key().unwrap()), Some(j.clone()));
        }
        m.switch_seen(&Jump::Routine("r_1".into()));
        assert_eq!(titles(&m, "", Group::Recent)[0], "GitHub digest");
        // Gone once it's deleted.
        m.routines.clear();
        assert_ne!(titles(&m, "", Group::Recent)[0], "GitHub digest");
    }

    #[test]
    fn actions_have_their_keys_and_a_prefix_finds_only_actions_or_agents() {
        let mut m = Model::new();
        with_chats(&mut m);
        with_pages(&mut m);
        let s = m.switcher("new agent");
        let acts = &s.iter().find(|s| s.group == Group::Actions).unwrap().rows;
        assert_eq!(acts[0].title, "New agent");
        assert_eq!(
            acts[0].keys,
            if cfg!(target_os = "macos") {
                "⌘N"
            } else {
                "Ctrl+N"
            }
        );
        assert_eq!(titles(&m, "dark", Group::Actions), ["Dark theme"]);
        assert_eq!(titles(&m, "night", Group::Actions), ["Dark theme"]);
        // > is actions only, every one with nothing after it.
        assert_eq!(groups(&m, ">"), [Group::Actions]);
        assert_eq!(m.switcher(">")[0].rows.len(), Act::ALL.len());
        assert_eq!(groups(&m, "> theme"), [Group::Actions]);
        assert_eq!(
            titles(&m, "> theme", Group::Actions),
            ["Theme as the system has it", "Dark theme", "Light theme"]
        );
        // @ is agents only, as the sidebar shows them with nothing after it.
        assert_eq!(groups(&m, "@"), [Group::Agents]);
        assert_eq!(
            titles(&m, "@", Group::Agents),
            ["Casper", "Juniper", "Hermes"]
        );
        assert_eq!(titles(&m, "@cas", Group::Agents), ["Casper", "Old Casper"]);
        assert_eq!(groups(&m, "@cas"), [Group::Agents]);
        // Neither searches messages, nor ends with "Search every chat".
        assert!(m.switch_search(">dark").is_none());
        assert!(m.switch_search("@cas").is_none());
        assert!(!m.switcher_jumps("@cas").contains(&Jump::SearchAll));
        assert!(m.switcher_jumps("cas").contains(&Jump::SearchAll));
    }

    #[test]
    fn what_was_opened_lately_comes_first() {
        let mut m = Model::new();
        with_chats(&mut m);
        with_pages(&mut m);
        m.switch_seen(&Jump::Page("pop-voice".into()));
        m.switch_seen(&Jump::Agent("a_2".into()));
        m.switch_seen(&Jump::Act(Act::Dark));
        m.switch_seen(&Jump::Agent("a_404".into()));
        m.switch_seen(&Jump::SearchAll);
        m.switch_seen(&Jump::Agent("a_2".into()));
        assert_eq!(
            titles(&m, "", Group::Recent)[..5],
            ["Hermes", "Dark theme", "Voice", "Casper", "Juniper"]
        );
        // As good a match, the one opened more lately first.
        assert_eq!(
            titles(&m, "e", Group::Agents),
            ["Hermes", "Casper", "Juniper", "Old Casper"]
        );
        // Kept as keys, and read back.
        for j in [
            Jump::Agent("a_1".into()),
            Jump::Room("c_9".into()),
            Jump::Task("t_1".into()),
            Jump::Thread {
                agent: "a_2".into(),
                conversation: "c_5".into(),
            },
            Jump::Page("pop-voice".into()),
            Jump::AgentPage {
                agent: "a_1".into(),
                page: AgentPage::Memory,
            },
            Jump::Act(Act::SystemTheme),
        ] {
            assert_eq!(Jump::from_key(&j.key().unwrap()), Some(j));
        }
        assert_eq!(Jump::SearchAll.key(), None);
        assert_eq!(Jump::from_key("nonsense"), None);
        assert_eq!(Jump::from_key("act:nonsense"), None);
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
