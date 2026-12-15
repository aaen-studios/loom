//! What the screens show, as the core tells it. The model keeps no state of its own
//! beyond that: lists come from the core's cache (`core.get`), and are fetched again
//! when an event says they changed. Only the text of a reply still being written
//! lives here alone, from its deltas, until the finished message replaces it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub mod access_card;
pub mod acta;
pub mod agent_files;
pub mod attached;
pub mod bug_card;
pub mod chat;
pub mod computer;
pub mod context;
pub mod counts;
pub mod draft_card;
pub mod drafts;
pub mod gates;
pub mod header;
pub mod live;
pub mod live_views;
pub mod logins;
pub mod member_backup;
pub mod model_fallback;
mod older;
pub mod pc_control;
pub mod picker;
pub mod picture;
pub mod pools;
mod popover;
pub mod popup;
mod rooms;
pub mod routine_card;
pub mod routine_off;
pub mod run_failed;
pub mod spool_card;
pub mod star;
pub mod t3;
pub mod vault;
pub mod voice;
pub mod watch;
pub mod weft_apps;
pub mod weft_picks;
pub mod whatsnew;
pub use popover::pop_under;
pub mod shop;
pub mod spools;
use rooms::Making;
pub use rooms::{MembersCount, Room, RoomForm, RoomUsage, Routed, AT_ONCE_MOST, MAKE_WAIT};
mod sidebar;
pub use sidebar::{Drop, Section, SideItem, SidePart};
pub mod shortcuts;
pub mod switcher;

/// What the app asks the core for, and when.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum List {
    Agents,
    Conversations,
    Runs,
    Tools,
    Approvals,
    Outbox,
    Messages,
    Devices,
    /// How the sidebar groups the agents (`core/sidebar.calx`).
    Sidebar,
}

impl List {
    pub fn name(self) -> &'static str {
        match self {
            List::Agents => "agents",
            List::Conversations => "conversations",
            List::Runs => "runs",
            List::Tools => "tools",
            List::Approvals => "approvals",
            List::Outbox => "outbox",
            List::Messages => "messages",
            List::Devices => "devices",
            List::Sidebar => "sidebar",
        }
    }

    fn from_name(name: &str) -> Option<List> {
        Some(match name {
            "agents" => List::Agents,
            "conversations" => List::Conversations,
            "runs" => List::Runs,
            "tools" => List::Tools,
            "approvals" => List::Approvals,
            "outbox" => List::Outbox,
            "messages" => List::Messages,
            "devices" => List::Devices,
            "sidebar" => List::Sidebar,
            _ => return None,
        })
    }
}

/// The points a shape follows: one of the eight by its name, `drawing` for "drawn",
/// or None for the plain thread.
pub fn outline_of<'a>(shape: &str, drawing: &'a [(f32, f32)]) -> Option<&'a [(f32, f32)]> {
    use crate::tokens::thread_shape;
    if shape == "drawn" {
        return (drawing.len() > 1).then_some(drawing);
    }
    let i = thread_shape::NAMES.iter().position(|n| *n == shape)?;
    Some(thread_shape::ALL[i])
}

/// Pinned agents first; within each, where the person dragged them, then the ones not
/// placed yet, as they were made. Nothing else moves an agent.
fn sort_agents(agents: &mut [Agent]) {
    agents.sort_by_key(|a| {
        (
            a.pinned.is_none(),
            a.order.unwrap_or(i64::MAX),
            a.pinned.unwrap_or(0),
        )
    });
}

/// A drawing as the instance keeps it: `[[x, y], ...]`.
fn drawing_of(a: &Value) -> Vec<(f32, f32)> {
    a.get("drawing")
        .and_then(Value::as_array)
        .map(|ps| {
            ps.iter()
                .filter_map(|p| {
                    let xy = p.as_array()?;
                    Some((xy.first()?.as_f64()? as f32, xy.get(1)?.as_f64()? as f32))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub color: String,
    /// A Loop character, a strand (`thread_shape::NAMES`), "drawn" for the saved
    /// drawing, "picture" for its own picture, or "" for the automatic look.
    pub shape: String,
    /// The one the person drew, as the instance smoothed it: points along one
    /// strand in a box from -1 to 1. Empty when there's none.
    pub drawing: Vec<(f32, f32)>,
    /// Its own picture, round, as the instance keeps it: the SHA-256 of its file, or ""
    /// for none (docs/agents.md, "Its picture"), and where the file is on this computer
    /// once it's fetched.
    pub picture: String,
    pub picture_path: Option<String>,
    /// Its own permission mode, or "" when it follows the person's default.
    pub permission: String,
    /// Its own answer to a message while it's busy (queue, steer or background), or
    /// "" when it follows the person's default.
    pub busy: String,
    /// Its own workers at once and workers' tokens a day, or None where it follows
    /// the person's default.
    pub workers: Option<i64>,
    pub worker_budget: Option<Budget>,
    /// Its own answer to whether its program suggests the person's next message, or
    /// None when it follows the person's default.
    pub suggest: Option<bool>,
    /// The program it runs on.
    pub program: String,
    /// Its own backup program, which takes over when its own runs out of usage or
    /// doesn't start: "" when it follows the person's default, "none" for none.
    pub backup: String,
    pub instructions: String,
    /// What it's for, in one line: what a group chat's router reads to pick it.
    pub for_line: String,
    /// The names of the person's MCP servers it has.
    pub mcp: Vec<String>,
    /// What its program offers to pick: its model, reasoning effort and the like.
    pub options: Vec<ConfigOption>,
    /// What the person picked, by option id; the rest follow the defaults.
    pub config: Vec<(String, String)>,
    /// The person's defaults it follows where it has nothing of its own: the picks
    /// for its program, and the permission mode.
    pub defaulted: Vec<(String, String)>,
    pub default_mode: String,
    /// When it was pinned to the top of the list, if it is.
    pub pinned: Option<i64>,
    /// Its place in the list, where the person dragged it; None for one that hasn't
    /// been placed, which goes after those that have, in the order they were made.
    pub order: Option<i64>,
    /// The sidebar folder it's in, if any, and whether it's hidden there.
    pub group: Option<String>,
    pub hidden: bool,
    /// Whether its replies, questions and posts make no sound (`agent.mute`).
    pub muted: bool,
    /// Whether it reaches tools through scripts, search_tools and run_code (Code
    /// Mode, the default), rather than each tool plainly.
    pub code_mode: bool,
    /// Whether it runs in a sandbox: every member's agent does, and the owner's marked
    /// isolated.
    pub isolated: bool,
    /// Whether it's secluded: cut off from everything the person's other agents share,
    /// and they from it (docs/agents.md, "Secluded agents"). A lock marks it in the sidebar.
    pub private: bool,
    /// The hosts it may reach from its sandbox, or None for everything; empty is none.
    pub network: Option<Vec<String>>,
    /// Whether its computer is on, as it is unless the person turned it off
    /// (docs/computers.md, "Agent computers").
    pub computer: bool,
    /// The system its computer is made on, "" for the default's.
    pub computer_system: String,
    /// The folders outside its own its person let it attach files from, on an access
    /// card (LOO-804), each as the instance has it.
    pub folders: Vec<String>,
}

/// One of the things an agent's program lets the person pick, such as its model.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigOption {
    pub id: String,
    pub name: String,
    /// "model", "thought_level", "mode" or another the program names.
    pub category: String,
    /// What a new session starts on.
    pub default: String,
    /// Each value: what's sent, and its name.
    pub values: Vec<(String, String)>,
}

impl Agent {
    /// The points its thread follows in the sidebar, or None for the plain thread.
    pub fn outline(&self) -> Option<&[(f32, f32)]> {
        outline_of(&self.shape, &self.drawing)
    }

    /// The value option `id` is on: the agent's own pick, or the person's default for
    /// its program where the program offers it, or what the program starts on.
    pub fn chosen(&self, id: &str) -> String {
        if let Some((_, v)) = self.config.iter().find(|(k, _)| k == id) {
            return v.clone();
        }
        self.followed(id)
    }

    /// The value option `id` is on while it follows the default.
    pub fn followed(&self, id: &str) -> String {
        let option = self.options.iter().find(|o| o.id == id);
        if let Some((_, v)) = self.defaulted.iter().find(|(k, _)| k == id) {
            if option.is_some_and(|o| o.values.iter().any(|(value, _)| value == v)) {
                return v.clone();
            }
        }
        option.map(|o| o.default.clone()).unwrap_or_default()
    }

    /// Whether option `id` follows the default, with no pick of the agent's own.
    #[cfg(test)]
    pub fn follows(&self, id: &str) -> bool {
        !self.config.iter().any(|(k, _)| k == id)
    }

    /// The permission mode it works in: its own, or the default's.
    pub fn mode(&self) -> &str {
        if self.permission.is_empty() {
            &self.default_mode
        } else {
            &self.permission
        }
    }

    /// The options the picker shows: the model, then the reasoning effort.
    pub fn picks(&self) -> Vec<ConfigOption> {
        let mut out: Vec<ConfigOption> = Vec::new();
        for category in ["model", "thought_level"] {
            out.extend(
                self.options
                    .iter()
                    .filter(|o| o.category == category && !o.values.is_empty())
                    .cloned(),
            );
        }
        out
    }
    /// What the header's brain chip says, as "Opus · High"; None when there's nothing
    /// to pick.
    pub fn picked(&self) -> Option<String> {
        let names: Vec<String> = self.picked_names().into_iter().map(|(_, n)| n).collect();
        if names.is_empty() {
            None
        } else {
            Some(names.join(" · "))
        }
    }

    /// What the brain chip says once a narrow header drops its effort: the model alone
    /// (`model::header`). None when the program has no model to pick.
    pub fn picked_model(&self) -> Option<String> {
        self.picked_names()
            .into_iter()
            .find_map(|(category, name)| (category == "model").then_some(name))
    }

    /// The name of the value each of `picks` is on, the model first, with its category.
    fn picked_names(&self) -> Vec<(String, String)> {
        self.picks()
            .iter()
            .map(|o| {
                let v = self.chosen(&o.id);
                let name = o
                    .values
                    .iter()
                    .find(|(value, _)| *value == v)
                    .map_or(v, |(_, name)| name.clone());
                (o.category.clone(), name)
            })
            .filter(|(_, n)| !n.is_empty())
            .collect()
    }
}

fn config_options(a: &Value) -> Vec<ConfigOption> {
    a.get("options")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|o| ConfigOption {
                    id: s(o, "id"),
                    name: s(o, "name"),
                    category: s(o, "category"),
                    default: s(o, "value"),
                    values: o
                        .get("options")
                        .and_then(Value::as_array)
                        .map(|vs| vs.iter().map(|v| (s(v, "value"), s(v, "name"))).collect())
                        .unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn config_values(a: &Value) -> Vec<(String, String)> {
    a.get("config")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// A server an agent offered, that the person said yes to on this device, as the
/// core says it (`core.offer`). With a link code, the app signs in with it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub address: String,
    pub code: String,
    /// The person's username where it was offered, for the owner a code makes.
    pub username: String,
}

/// How many workers an agent runs at once where nothing says (server/defaults.calx).
pub const WORKERS: i64 = 3;

/// Tokens a day: no limit, or at most so many. The instance keeps no limit as
/// `"none"`, apart from `null` (following the default) and 0 (in a chat app's
/// place, nothing may be spent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budget {
    /// No limit, what workers have until the person sets a number.
    #[default]
    NoLimit,
    Tokens(i64),
}

impl Budget {
    /// As the instance gives it: `"none"` or a number; None for anything else.
    pub fn of(v: &Value) -> Option<Budget> {
        if v.as_str() == Some("none") {
            Some(Budget::NoLimit)
        } else {
            v.as_i64().map(Budget::Tokens)
        }
    }

    /// As the instance takes it.
    pub fn json(self) -> Value {
        match self {
            Budget::NoLimit => json!("none"),
            Budget::Tokens(n) => json!(n),
        }
    }

    /// As a menu's value: "none", or the number.
    pub fn key(self) -> String {
        match self {
            Budget::NoLimit => "none".into(),
            Budget::Tokens(n) => n.to_string(),
        }
    }

    /// From a menu's value, as `key` gives it.
    pub fn from_key(key: &str) -> Option<Budget> {
        if key == "none" {
            Some(Budget::NoLimit)
        } else {
            key.parse().ok().map(Budget::Tokens)
        }
    }

    /// As the app says it: No limit, None (nothing may be spent), 200k, 1M.
    pub fn words(self) -> String {
        match self {
            Budget::NoLimit => "No limit".into(),
            Budget::Tokens(n) if n <= 0 => "None".into(),
            Budget::Tokens(n) => tokens_short(n),
        }
    }
}

/// What an agent's workers used today, as Daily tokens says it under its name and in
/// its menu: "120k used today".
pub fn used_today(n: i64) -> String {
    format!("{} used today", tokens_short(n))
}

/// The person's agent defaults: what every agent of theirs follows where it has
/// nothing of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Defaults {
    /// The program a new agent runs on, or "" for none.
    pub brain: String,
    /// The program an agent's turns move to when its own runs out of usage or
    /// doesn't start, for agents without a backup of their own; "" for none.
    pub backup: String,
    /// Per program, the picks its agents start on, by option id.
    pub config: Vec<(String, Vec<(String, String)>)>,
    pub permission: String,
    pub instructions: String,
    /// "queue", "steer" or "background".
    pub busy: String,
    /// In Background mode, how many workers an agent runs at once, and how many
    /// tokens its workers may use a day.
    pub workers: i64,
    pub worker_budget: Budget,
    /// Whether agents' programs suggest the person's next message, off until they
    /// turn it on (docs/chat.md, "A suggested next message").
    pub suggest: bool,
    /// Whether agents offer to report bugs they find in loom itself (their
    /// `report_loom_bug` tool, `model/bug_card.rs`), on until the person turns it off.
    pub report_bugs: bool,
    /// Whether the server's defaults have `report_bugs` at all: a server older than
    /// 0.7.1 has no bug reports, so Defaults leaves the switch out.
    pub has_report_bugs: bool,
    /// The program group chats' router runs on, "" for the one loom picks, and its model.
    pub router_brain: String,
    pub router_model: String,
    /// The system new agents' computers are made on, "" for loom's (Debian).
    pub computer_system: String,
    /// The size of the agents' computers' screens and browsers' pages, as `WxH`, ""
    /// for loom's (docs/computers.md, "Its screen").
    pub computer_screen: String,
    /// What a message that starts something new in a long chat does: "fresh", "ask"
    /// or "keep" (docs/acp.md, "One endless chat").
    pub new_topic: String,
    pub revision: i64,
}

impl Defaults {
    pub fn of(d: &Value) -> Defaults {
        let config = d
            .get("config")
            .and_then(Value::as_object)
            .map(|m| {
                m.iter()
                    .map(|(program, picks)| {
                        (program.clone(), config_values(&json!({"config": picks})))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let or = |v: String, fallback: &str| {
            if v.is_empty() {
                fallback.to_string()
            } else {
                v
            }
        };
        Defaults {
            brain: s(d, "brain"),
            backup: s(d, "backup"),
            config,
            permission: or(s(d, "permission"), "auto"),
            instructions: s(d, "instructions"),
            busy: or(s(d, "busy"), "steer"),
            workers: d.get("workers").and_then(Value::as_i64).unwrap_or(WORKERS),
            worker_budget: d
                .get("worker_budget")
                .and_then(Budget::of)
                .unwrap_or_default(),
            suggest: d.get("suggest").and_then(Value::as_bool).unwrap_or(false),
            report_bugs: d
                .get("report_bugs")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            has_report_bugs: d.get("report_bugs").is_some(),
            router_brain: s(d, "router_brain"),
            router_model: or(s(d, "router_model"), "haiku"),
            computer_system: s(d, "computer_system"),
            computer_screen: s(d, "computer_screen"),
            new_topic: or(s(d, "new_topic"), "fresh"),
            revision: d.get("revision").and_then(Value::as_i64).unwrap_or(0),
        }
    }

    /// The picks for `program`'s agents, by option id.
    pub fn picks(&self, program: &str) -> Vec<(String, String)> {
        self.config
            .iter()
            .find(|(p, _)| p == program)
            .map(|(_, picks)| picks.clone())
            .unwrap_or_default()
    }

    /// The pick for `program`'s option `option`, if there is one.
    pub fn pick(&self, program: &str, option: &str) -> Option<String> {
        self.picks(program)
            .into_iter()
            .find(|(k, _)| k == option)
            .map(|(_, v)| v)
    }
}

/// One of the person's rules on what agents touch, as the instance gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rule {
    pub id: String,
    /// The agent it's for, or "" for every agent.
    pub agent: String,
    /// allow, ask or deny.
    pub then: String,
    /// The rule in words, as the instance says it.
    pub said: String,
    pub note: String,
}

impl Rule {
    pub fn of(r: &Value) -> Rule {
        Rule {
            id: s(r, "id"),
            agent: s(r, "agent"),
            then: s(r, "then"),
            said: s(r, "said"),
            note: s(r, "note"),
        }
    }

    pub fn all(list: &Value) -> Vec<Rule> {
        list.as_array()
            .map(|l| l.iter().map(Rule::of).collect())
            .unwrap_or_default()
    }
}

/// What the what-if said an action would get.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhatIf {
    /// allow, ask or deny, or loom when loom's own rules decide.
    pub outcome: String,
    /// rule, mode or loom: what decided.
    pub decided: String,
    pub why: String,
}

impl WhatIf {
    pub fn of(v: &Value) -> WhatIf {
        WhatIf {
            outcome: s(v, "outcome"),
            decided: s(v, "decided"),
            why: s(v, "why"),
        }
    }

    /// The outcome in a word or two.
    pub fn verdict(&self) -> &'static str {
        match self.outcome.as_str() {
            "allow" => "Allowed",
            "ask" => "Asks you",
            "deny" => "Denied",
            _ => "Loom's own rules",
        }
    }
}

/// What a permission mode is, in words.
pub fn mode_name(mode: &str) -> &'static str {
    match mode {
        "allow" => "Doesn't ask",
        "auto" | "" => "Asks when it's risky",
        "ask" => "Asks first",
        _ => "Allows some kinds",
    }
}

/// What testing an MCP server found: it's starting, the tools it offers (and whether
/// it's signed in, as whom when the sign-in said), that it needs a sign-in, or why it
/// didn't start.
#[derive(Clone, Debug, PartialEq)]
pub enum McpTest {
    Testing,
    Works(Vec<String>, Option<String>),
    NeedsSignIn,
    Failed(String),
}

impl McpTest {
    /// What its row says, as "3 tools: read, write, list".
    pub fn said(&self) -> String {
        match self {
            McpTest::Testing => "Testing…".into(),
            McpTest::Works(tools, signed) => {
                let listed = if tools.is_empty() {
                    "Started, with no tools".to_string()
                } else {
                    let shown: Vec<&str> = tools.iter().take(6).map(String::as_str).collect();
                    let more = if tools.len() > 6 { ", …" } else { "" };
                    let count = if tools.len() == 1 {
                        "1 tool".to_string()
                    } else {
                        format!("{} tools", tools.len())
                    };
                    format!("{count}: {}{more}", shown.join(", "))
                };
                match signed {
                    None => listed,
                    Some(who) if who.is_empty() => format!("Signed in · {listed}"),
                    Some(who) => format!("Signed in as {who} · {listed}"),
                }
            }
            McpTest::NeedsSignIn => "Needs you to sign in".into(),
            McpTest::Failed(why) => why.clone(),
        }
    }
}

/// Whether an MCP server over HTTP signs in, as the instance knows it: it hasn't asked,
/// it needs the person to, or they did (as whom, when the sign-in said).
#[derive(Clone, Debug, PartialEq, Default)]
pub enum SignIn {
    #[default]
    No,
    Needed,
    SignedIn(String),
}

/// One of the person's MCP servers.
#[derive(Clone, Debug, Default)]
pub struct McpServer {
    pub name: String,
    /// The command line, for one the agent starts; empty for one over HTTP.
    pub command: String,
    pub url: String,
    /// Its env or headers: each name, and its text or the secret it names.
    pub settings: Vec<(String, Setting)>,
    pub sign_in: SignIn,
    /// A client of the person's own, for a server whose sign-in lets no app sign up
    /// by itself, and its secret when it names one of their keys.
    pub client_id: String,
    pub client_secret: Option<String>,
    /// How it stands, as its last test found it (Spools' Installed list), and why,
    /// for one failing.
    pub status: McpStatus,
    pub why: String,
    /// The tools its last test found, while it's connected.
    pub tools: Vec<String>,
    /// The ids of the person's agents that have it.
    pub agents: Vec<String>,
    /// The id of the catalog entry it came from, or whose fixed address it has.
    pub catalog: String,
    /// Its badge, with the icons it gave of its own once it has.
    pub badge: Option<Badge>,
    /// Its mark, one colour in currentColor: its entry's, or the one loom knows it by,
    /// by its host or its name; none for one loom knows nothing of.
    pub icon_svg: Option<String>,
    /// For a T3, the computers it reaches (its `t3_environment_links`), once loom asked.
    pub machines: Vec<spool_card::Machine>,
}

/// How one of the person's MCP servers stands, as `mcp.list` says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum McpStatus {
    Connected,
    SignIn,
    Failing,
    #[default]
    Untested,
}

/// A value in a server's env or headers: text, or one of the person's secrets by name,
/// with any text sent before it, such as `Bearer `.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Text(String),
    Secret { name: String, prefix: String },
}

impl McpServer {
    fn of(v: &Value) -> McpServer {
        let mut command = s(v, "command");
        if let Some(args) = v.get("args").and_then(Value::as_array) {
            for a in args.iter().filter_map(Value::as_str) {
                command.push(' ');
                command.push_str(a);
            }
        }
        let pairs = v
            .get("env")
            .or_else(|| v.get("headers"))
            .and_then(Value::as_object);
        let settings = pairs
            .map(|m| {
                m.iter()
                    .map(|(k, v)| {
                        let value = match v.get("secret").and_then(Value::as_str) {
                            Some(name) => Setting::Secret {
                                name: name.to_string(),
                                prefix: s(v, "prefix"),
                            },
                            None => Setting::Text(v.as_str().unwrap_or_default().to_string()),
                        };
                        (k.clone(), value)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let sign_in = match v.get("sign_in").and_then(Value::as_str) {
            Some("signed_in") => SignIn::SignedIn(s(v, "signed_in_as")),
            Some("needed") => SignIn::Needed,
            _ => SignIn::No,
        };
        let client_secret = v
            .pointer("/client_secret/secret")
            .and_then(Value::as_str)
            .map(|n| format!("secret:{n}"));
        let names = |key: &str| -> Vec<String> {
            v.get(key)
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default()
        };
        McpServer {
            name: s(v, "name"),
            command,
            url: s(v, "url"),
            settings,
            sign_in,
            client_id: s(v, "client_id"),
            client_secret,
            status: match s(v, "status").as_str() {
                "connected" => McpStatus::Connected,
                "sign_in" => McpStatus::SignIn,
                "failing" => McpStatus::Failing,
                _ => McpStatus::Untested,
            },
            why: s(v, "why"),
            tools: names("tools"),
            agents: names("agents"),
            catalog: s(v, "catalog"),
            badge: v.get("badge").and_then(Badge::of),
            icon_svg: v
                .get("icon_svg")
                .and_then(Value::as_str)
                .filter(|svg| !svg.is_empty())
                .map(str::to_string),
            machines: v
                .get("machines")
                .and_then(Value::as_array)
                .map(|ms| {
                    ms.iter()
                        .map(|m| spool_card::Machine {
                            name: s(m, "name"),
                            reachable: m["reachable"] == true,
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Its settings as the form shows them, one `NAME=value` or `NAME=secret:KEY` a
    /// line, a secret's prefix before it, as `Authorization=Bearer secret:GITHUB_TOKEN`.
    pub fn settings_text(&self) -> String {
        self.settings
            .iter()
            .map(|(k, v)| match v {
                Setting::Text(t) => format!("{k}={t}"),
                Setting::Secret { name, prefix } => format!("{k}={prefix}secret:{name}"),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A setting's value as the form has it: `secret:KEY`, with any prefix before it
/// (`Bearer secret:KEY`), names one of the person's secrets; anything else is text.
/// A prefix is the text before `secret:` and ends in a space, and a secret's name is
/// letters, digits, `_`, `-` and `.`.
fn setting_value(v: &str) -> Value {
    if let Some(at) = v.rfind("secret:") {
        let (prefix, name) = (&v[..at], v[at + "secret:".len()..].trim());
        let named = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
        if named && (prefix.is_empty() || prefix.ends_with(char::is_whitespace)) {
            return if prefix.is_empty() {
                json!({"secret": name})
            } else {
                json!({"secret": name, "prefix": prefix})
            };
        }
    }
    json!(v)
}

/// The `mcp.put` arguments for a server as the form has it: a command line, or an http(s)
/// address, and its settings, one `NAME=value` or `NAME=secret:KEY` a line, a secret's
/// prefix kept before it (`NAME=Bearer secret:KEY`).
pub fn server_args(name: &str, line: &str, settings: &str) -> Value {
    let mut pairs = serde_json::Map::new();
    for l in settings.lines() {
        let Some((k, v)) = l.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            continue;
        }
        pairs.insert(k.to_string(), setting_value(v));
    }
    let line = line.trim();
    if line.starts_with("http://") || line.starts_with("https://") {
        return json!({"name": name.trim(), "url": line, "headers": pairs});
    }
    let mut words = line.split_whitespace();
    let command = words.next().unwrap_or_default();
    let args: Vec<&str> = words.collect();
    json!({"name": name.trim(), "command": command, "args": args, "env": pairs})
}

/// `mcp.put`'s arguments with a client of the person's own, for a server over HTTP:
/// its id, and its secret as text or `secret:KEY`. A secret left empty stays as it was.
pub fn with_client(mut args: Value, client_id: &str, client_secret: &str) -> Value {
    let (id, secret) = (client_id.trim(), client_secret.trim());
    if args.get("url").is_none() || id.is_empty() {
        return args;
    }
    args["client_id"] = json!(id);
    if !secret.is_empty() {
        args["client_secret"] = match secret.strip_prefix("secret:") {
            Some(n) => json!({"secret": n.trim()}),
            None => json!(secret),
        };
    }
    args
}

/// An MCP server's or a skill's `args` with `was`, the name a saved one is saved
/// under: the instance renames it when `args` names another (protocol.md, `mcp.put`).
fn renaming(mut args: Value, was: Option<&str>) -> Value {
    if let (Some(was), Some(o)) = (was, args.as_object_mut()) {
        o.insert("was".into(), json!(was));
    }
    args
}

/// The frame that sends the instance what the browser brought back from a sign-in.
pub fn signed_in_frame(query: &str) -> Value {
    json!({"t": "cmd", "id": "app.mcp_signed_in", "name": "mcp.signed_in", "args": {"query": query}})
}

/// One of the person's hosts, a server this device reaches with ssh: its name, what ssh
/// is given, where it came from (`ssh` or `tailscale`), and what agents may do there
/// (`off`, `ask` or `allow`; empty for one only found).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Host {
    pub name: String,
    pub target: String,
    pub via: String,
    pub mode: String,
}

fn hosts_of(v: Option<&Value>) -> Vec<Host> {
    v.and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|h| Host {
                    name: s(h, "name"),
                    target: s(h, "target"),
                    via: s(h, "via"),
                    mode: s(h, "mode"),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The tools a device offers agents, as the core names them.
pub const DEVICE_TOOLS: [&str; 8] = [
    "run_command",
    "read_file",
    "list_files",
    "open",
    "screenshot",
    "read_clipboard",
    "write_clipboard",
    "control",
];

/// An agent program on the instance. Its settings' values stay there: only their names
/// come.
#[derive(Clone, Debug)]
pub struct Program {
    pub name: String,
    pub source: String,
    pub version: String,
    pub settings: Vec<String>,
    /// Its settings shared with everyone but the owner: tokens a person may use each
    /// day or month, and, for someone it applies to, how many are left.
    pub share: Option<Share>,
    /// To the owner, the people it's kept to, by id; none is everyone.
    pub members: Option<Vec<String>>,
    /// The limits of the person's plan with it, where it reports them.
    pub limits: Option<PlanLimits>,
    /// To the owner, the usage pool it draws from, with its newest reading.
    pub pool: Option<pools::Pool>,
    /// To the owner, how it.s signed in on the instance.s computer.
    pub login: Option<logins::Login>,
}

/// The limits of the person's plan with an agent program, as it last reported them
/// (docs/agents-that-do-things.md, "Usage limits"): the plan's name, and the session's and the week's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PlanLimits {
    pub plan: String,
    pub session: Option<LimitWindow>,
    pub week: Option<LimitWindow>,
}

/// One window of a plan's limits: how much of it is used, in percent, and when it
/// resets (Unix ms).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LimitWindow {
    pub used: i64,
    pub resets: i64,
}

impl PlanLimits {
    /// The `limits` the instance keeps, or none when they say nothing of the session or
    /// the week, as for a login that isn't a plan's.
    pub fn of(v: &Value) -> Option<PlanLimits> {
        let window = |k: &str| {
            let w = v.get(k)?;
            Some(LimitWindow {
                used: w.get("used")?.as_i64()?,
                resets: w.get("resets").and_then(Value::as_i64).unwrap_or(0),
            })
        };
        let limits = PlanLimits {
            plan: s(v, "plan"),
            session: window("session"),
            week: window("week"),
        };
        (limits.session.is_some() || limits.week.is_some()).then_some(limits)
    }
}

impl LimitWindow {
    /// As it is at `now` (Unix ms): once it has reset, none of it is used, until the
    /// program says more.
    pub fn at(self, now: i64) -> LimitWindow {
        if self.resets > 0 && now >= self.resets {
            LimitWindow { used: 0, resets: 0 }
        } else {
            self
        }
    }

    /// How much of the ring is filled, from 0 to 1.
    pub fn fraction(self) -> f32 {
        (self.used.clamp(0, 100) as f32) / 100.0
    }

    /// What its line says on the right: how much is used, and when it resets, as a time
    /// within a day and a weekday after: "42% · 15:30", "78% · Mon".
    pub fn words<Tz: chrono::TimeZone>(self, now: chrono::DateTime<Tz>) -> String
    where
        Tz::Offset: std::fmt::Display,
    {
        let used = format!("{}%", self.used.max(0));
        if self.resets <= 0 {
            return used;
        }
        let Some(at) = now.timezone().timestamp_millis_opt(self.resets).single() else {
            return used;
        };
        let when = if self.resets - now.timestamp_millis() < 24 * 60 * 60 * 1000 {
            at.format("%H:%M").to_string()
        } else {
            at.format("%a").to_string()
        };
        format!("{used} · {when}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub tokens: i64,
    pub per: String,
    pub left: Option<i64>,
    /// To the owner, the people the settings go to, by id; none is everyone.
    pub members: Option<Vec<String>>,
}

/// The ids in a JSON list, or none when it isn't one: everyone.
fn ids(v: Option<&Value>) -> Option<Vec<String>> {
    v.and_then(Value::as_array).map(|list| {
        list.iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect()
    })
}

/// Who a program or its settings go to once `who` is clicked: everyone for none,
/// otherwise that person added or taken away. From everyone, it's that person alone.
pub fn toggle_member(now: Option<&[String]>, who: Option<&str>) -> Option<Vec<String>> {
    let who = who?;
    let Some(list) = now else {
        return Some(vec![who.to_string()]);
    };
    let mut list = list.to_vec();
    match list.iter().position(|id| id == who) {
        Some(at) => {
            list.remove(at);
        }
        None => list.push(who.to_string()),
    }
    Some(list)
}

/// An agent in the ACP Registry.
#[derive(Clone, Debug)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub description: String,
    /// How it would run on the instance (`binary`, `npx` or `uvx`), or none.
    pub how: Option<String>,
    /// The runtime (`npx` or `uvx`) it needs when `how` is none.
    pub needs: Option<String>,
    /// The version installed, if it is.
    pub installed: Option<String>,
    /// Its icon, an SVG in currentColor, as the instance fetched it.
    pub icon: Option<String>,
}

/// A note an agent keeps, or one shared by all of the person's agents.
#[derive(Clone, Debug)]
pub struct Note {
    pub id: i64,
    pub text: String,
    pub shared: bool,
    pub by: String,
    pub at: i64,
}

/// Someone with an account on the instance, for the People page.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: String,
    pub username: String,
    /// owner, admin or member.
    pub role: String,
    /// How many computers they may have awake at once, and how many are; None from an
    /// instance from before computers.
    pub computers: Option<i64>,
    pub computers_awake: i64,
}

/// An invite still open: its id, the role it gives, the uses it has left, and when it
/// expires (Unix ms).
#[derive(Clone, Debug, PartialEq)]
pub struct Invite {
    pub id: String,
    pub role: String,
    pub uses: i64,
    pub expires: i64,
}

/// An entry of the people log: what happened, who did it ("" for the command line), and
/// when (Unix ms).
#[derive(Clone, Debug, PartialEq)]
pub struct PeopleEntry {
    pub text: String,
    pub by: String,
    pub at: i64,
}

/// What an agent has, counted, for its settings panel (`agent.summary`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub memories: i64,
    pub skills: i64,
    pub tables: i64,
    pub files: i64,
    pub bytes: i64,
    pub routines: i64,
    pub tokens_today: i64,
    pub tokens_month: i64,
    /// This month's tokens on each model (`models_month`), most first.
    pub models: Vec<ModelTokens>,
    /// The person's secrets it may use without asking, and the others, for Add
    /// (LOO-702).
    pub secrets: Vec<KnowsSecret>,
    pub others: Vec<KnowsSecret>,
}

/// One of the person's secrets as an agent's settings show it under Knows, as
/// `agent.summary` gives it: its name, its kind, where it may use it (`line`, empty
/// for one of the others) and whether a use of its own lets it, which Take off takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KnowsSecret {
    pub name: String,
    pub kind: String,
    pub line: String,
    pub own: bool,
}

fn knows_secrets(v: Option<&Value>) -> Vec<KnowsSecret> {
    v.and_then(Value::as_array)
        .map(|xs| {
            xs.iter()
                .map(|x| KnowsSecret {
                    name: s(x, "name"),
                    kind: s(x, "kind"),
                    line: s(x, "line"),
                    own: x.get("own").and_then(Value::as_bool).unwrap_or(false),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// This month's tokens on one model, as `agent.summary` names it: `model` is its
/// program's value, or "" for turns from before models were kept ("Earlier").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelTokens {
    pub model: String,
    pub name: String,
    pub tokens: i64,
    pub fallback: bool,
}

/// One model's part of the Tokens bar under an agent's Tokens row: its name, its
/// tokens, its share of the bar (0 to 1) and its colour, a thread colour's name, or
/// "warn" for a model its chats were moved onto.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelShare {
    pub name: String,
    pub tokens: i64,
    pub share: f32,
    pub color: &'static str,
}

/// The thread colours the bar gives models in turn, most used first.
const MODEL_COLORS: [&str; 8] = [
    "periwinkle",
    "mint",
    "pink",
    "sky",
    "lavender",
    "teal",
    "gold",
    "plum",
];

/// The Tokens bar's parts, most used first, or none while this month's tokens are on
/// one model or none (LOO-465).
pub fn model_split(models: &[ModelTokens]) -> Vec<ModelShare> {
    let mut used: Vec<&ModelTokens> = models.iter().filter(|m| m.tokens > 0).collect();
    if used.len() < 2 {
        return Vec::new();
    }
    used.sort_by_key(|m| std::cmp::Reverse(m.tokens));
    let total: i64 = used.iter().map(|m| m.tokens).sum();
    let mut next = 0;
    used.into_iter()
        .map(|m| {
            let color = if m.fallback {
                "warn"
            } else if m.model.is_empty() {
                "grey"
            } else {
                next += 1;
                MODEL_COLORS[(next - 1) % MODEL_COLORS.len()]
            };
            ModelShare {
                name: m.name.clone(),
                tokens: m.tokens,
                share: m.tokens as f32 / total as f32,
                color,
            }
        })
        .collect()
}

/// A count of tokens as the panel shows it: "850", "12.4k", "1.2M".
pub fn tokens_text(n: i64) -> String {
    match n {
        n if n < 1000 => n.to_string(),
        n if n < 1_000_000 => format!("{:.1}k", n as f64 / 1000.0),
        n => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

/// One of the person's skills.
#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub body: String,
}

/// A skill picked from the + menu, as the composer holds it: its link and its words
/// (docs/chat.md, "The composer's + menu").
pub fn skill_mention(name: &str) -> (String, String) {
    (format!("loom:skill/{name}"), name.to_string())
}

/// A file sent or received lately in one of the person's chats (`files.recent`).
#[derive(Clone, Debug, PartialEq)]
pub struct RecentFile {
    pub file: FileRef,
    pub at: i64,
}

/// What a row of the + menu opens beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlusSub {
    Recent,
    Skills,
    Routines,
}

/// One row of the composer's + menu.
#[derive(Clone, Debug, PartialEq)]
pub enum PlusRow {
    Attach,
    PasteImage,
    /// Opens the emoji picker.
    Emoji,
    /// Opens a list beside the menu.
    Open(PlusSub),
    File(RecentFile),
    Skill(Skill),
    Routine(Box<Routine>),
    /// The end of a list beside the menu: its settings page.
    Manage(PlusSub),
    /// Opens Spools in Settings, for the agent.
    Spools,
    /// Opens the form that starts a T3 thread (docs/integrations.md, "T3 threads").
    StartT3,
    /// Opens a board of the person's Acta beside the chat, with Acta connected.
    Boards,
}

impl PlusRow {
    /// The list it opens beside the menu, for a row that opens one.
    pub fn opens(&self) -> Option<PlusSub> {
        match self {
            PlusRow::Open(s) => Some(*s),
            _ => None,
        }
    }
}

/// Whether `name` (or `also`) has `q` in it, and whether it starts with it.
fn plus_match(q: &str, name: &str, also: &str) -> Option<bool> {
    let name = name.to_lowercase();
    if name.contains(q) {
        return Some(name.starts_with(q));
    }
    also.to_lowercase().contains(q).then_some(false)
}

/// Those of `rows` that match `q`, by `name_of`, those whose names start with it first.
fn plus_found<T: Clone>(
    q: &str,
    rows: &[T],
    name_of: impl Fn(&T) -> (&str, &str),
    row: impl Fn(T) -> PlusRow,
) -> Vec<PlusRow> {
    let mut found: Vec<(bool, &T)> = rows
        .iter()
        .filter_map(|r| {
            let (name, also) = name_of(r);
            plus_match(q, name, also).map(|first| (!first, r))
        })
        .collect();
    found.sort_by_key(|(later, _)| *later);
    found.into_iter().map(|(_, r)| row(r.clone())).collect()
}

/// A routine's own agent's first: the routines the + menu lists for `agent`.
fn routines_for(routines: &[Routine], agent: &str) -> Vec<Routine> {
    let mut out: Vec<Routine> = routines.to_vec();
    out.sort_by_key(|r| r.agent != agent);
    out
}

impl Model {
    /// The + menu's groups, in order: what adds to the message, and what it does. With
    /// something typed in its search, every group's rows that match it instead, the
    /// lists beside the menu among them. `paste` is whether the clipboard holds a picture.
    pub fn plus_groups(&self, query: &str, paste: bool) -> Vec<Vec<PlusRow>> {
        let q = query.trim().to_lowercase();
        let agent = self.selected.clone().unwrap_or_default();
        if q.is_empty() {
            let mut add = vec![PlusRow::Attach];
            if paste {
                add.push(PlusRow::PasteImage);
            }
            add.push(PlusRow::Open(PlusSub::Recent));
            add.push(PlusRow::Emoji);
            let mut act = vec![
                PlusRow::Open(PlusSub::Skills),
                PlusRow::Open(PlusSub::Routines),
                PlusRow::Spools,
            ];
            if !self.t3.servers.is_empty() {
                act.push(PlusRow::StartT3);
            }
            if self.has_acta() {
                act.push(PlusRow::Boards);
            }
            return vec![add, act];
        }
        let mut add: Vec<PlusRow> = [(PlusRow::Attach, "Attach files")]
            .into_iter()
            .chain(paste.then_some((PlusRow::PasteImage, "Paste image")))
            .chain([(PlusRow::Emoji, "Emoji")])
            .filter(|(_, title)| title.to_lowercase().contains(&q))
            .map(|(r, _)| r)
            .collect();
        add.extend(plus_found(
            &q,
            &self.recent_files,
            |f| (f.file.name.as_str(), ""),
            PlusRow::File,
        ));
        let mut act = plus_found(
            &q,
            &self.skills,
            |k| (k.name.as_str(), k.description.as_str()),
            PlusRow::Skill,
        );
        act.extend(plus_found(
            &q,
            &routines_for(&self.routines, &agent),
            |r| (r.name.as_str(), ""),
            |r| PlusRow::Routine(Box::new(r)),
        ));
        if plus_match(&q, "Spools", "integrations mcp").is_some() {
            act.push(PlusRow::Spools);
        }
        if !self.t3.servers.is_empty() && "start a t3 thread".contains(&q) {
            act.push(PlusRow::StartT3);
        }
        if self.has_acta() && "boards".contains(&q) {
            act.push(PlusRow::Boards);
        }
        vec![add, act]
            .into_iter()
            .filter(|g| !g.is_empty())
            .collect()
    }

    /// The list a row of the + menu opens beside it, ending in its settings page. Empty
    /// but for that, the menu says there's nothing yet.
    pub fn plus_sub(&self, which: PlusSub) -> Vec<PlusRow> {
        let agent = self.selected.clone().unwrap_or_default();
        let mut out: Vec<PlusRow> = match which {
            PlusSub::Recent => self
                .recent_files
                .iter()
                .cloned()
                .map(PlusRow::File)
                .collect(),
            PlusSub::Skills => self.skills.iter().cloned().map(PlusRow::Skill).collect(),
            PlusSub::Routines => routines_for(&self.routines, &agent)
                .into_iter()
                .map(|r| PlusRow::Routine(Box::new(r)))
                .collect(),
        };
        if which != PlusSub::Recent {
            out.push(PlusRow::Manage(which));
        }
        out
    }

    /// Asks for what the + menu lists: the person's skills, their routines, and the files
    /// sent lately in their chats.
    pub fn load_plus(&mut self) -> Vec<Value> {
        let id = self.id("app.recent_files");
        vec![
            self.load_skills(),
            self.load_routines(),
            json!({"t": "cmd", "id": id, "name": "files.recent", "args": {"limit": 50}}),
            self.ask_t3_servers(),
        ]
    }

    /// A file from the + menu's recent files, for the next message: it's on the
    /// instance already, so nothing goes up. Gives whether it was added, which it isn't
    /// when it's waiting already.
    pub fn attach_sent(&mut self, f: &FileRef) -> bool {
        if self
            .attachments
            .iter()
            .any(|a| a.file.as_ref().is_some_and(|x| x.file == f.file))
        {
            return false;
        }
        let id = self.id("app.sent");
        self.attachments.push(Attachment {
            id,
            name: f.name.clone(),
            path: String::new(),
            file: Some(f.clone()),
            error: None,
        });
        true
    }
}

/// One of the person's shared tables (docs/agents-that-do-things.md, "Shared tables").
#[derive(Clone, Debug, PartialEq)]
pub struct SharedTable {
    pub name: String,
    pub description: String,
    /// The agent that made it, or empty for the person.
    pub owner: String,
    pub rows: u64,
}

/// A row of the open shared table: its fields as JSON, who last wrote it, and whether
/// that was another agent than the table's owner.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub id: i64,
    pub by: String,
    pub untrusted: bool,
    pub data: String,
}

/// A row's fields as a person reads them: `title: Emma · read: false`, a string as it
/// is and anything else as JSON.
fn fields_of(data: &Value) -> String {
    let Some(fields) = data.as_object() else {
        return data.to_string();
    };
    fields
        .iter()
        .map(|(k, v)| match v.as_str() {
            Some(text) => format!("{k}: {text}"),
            None => format!("{k}: {v}"),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// One of the person's plugins (protocol.md, "Plugins").
#[derive(Clone, Debug, Default)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    /// Its panel's first page, when it has a panel.
    pub entry: Option<String>,
    pub tools: bool,
    /// What it asks for that the person hasn't allowed yet.
    pub waiting: Vec<String>,
}

impl Plugin {
    fn of(p: &Value) -> Plugin {
        let list = |key: &str| -> Vec<String> {
            p.get(key)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        Plugin {
            id: s(p, "id"),
            name: s(p, "name"),
            version: s(p, "version"),
            description: s(p, "description"),
            entry: p
                .pointer("/panel/entry")
                .and_then(Value::as_str)
                .map(String::from),
            tools: p.get("tools").is_some_and(|t| !t.is_null()),
            waiting: list("waiting"),
        }
    }
}

/// A plugin's panel that's open: the plugin, and its files.
#[derive(Clone, Debug)]
pub struct OpenPanel {
    pub plugin: Plugin,
    pub files: Vec<(String, String)>,
}

/// What `asks` means, in words, for the plugins page.
pub fn asking(asks: &[String]) -> String {
    asks.iter()
        .map(|a| match a.as_str() {
            "tools" => String::from("run its tool server for your agents"),
            "agents" => String::from("message your agents"),
            other => match other.strip_prefix("cmd:") {
                Some(c) => format!("send {c}"),
                None => other.to_string(),
            },
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// One of the person's routines: a prompt an agent is sent on a schedule.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Routine {
    pub id: String,
    pub name: String,
    pub agent: String,
    pub prompt: String,
    /// Its schedule, as the routine form edits it.
    pub schedule: Schedule,
    /// When it runs, in words: "every 30 minutes".
    pub when: String,
    /// When it runs the next three times (Unix ms), the first `next`; empty while it's off.
    pub upcoming: Vec<i64>,
    pub notify: bool,
    pub on: bool,
    /// Whether a run missed while the instance was off happens once it starts again.
    pub catch_up: bool,
    /// Its webhook's id and secret, when it has one.
    pub hook: String,
    pub secret: String,
    /// When it runs next (Unix ms), or 0 while it's paused.
    pub next: i64,
    /// How its last run went: waiting (for its chat), running, done, quiet (nothing new),
    /// failed, skipped, or "" before the first.
    pub last_status: String,
    pub last_at: i64,
    pub last_error: String,
    /// Where it posts: "chat", its agent's chat, or "thread", a thread of its own.
    pub post: String,
    /// The conversation it last posted in: its thread, for one that posts into one.
    pub conversation: String,
    /// What happens to its answer (docs/routines.md, "Routine flows"): the steps after it.
    pub flow: Vec<FlowStep>,
    /// What outside loom it runs on, if anything (docs/routines.md, "Watching outside events").
    pub event: Option<watch::RoutineEvent>,
    /// Its gate (docs/routines.md, "Routines"): a command or a Calx script that runs before its
    /// agent wakes, and the seconds it may take. Both empty for none.
    pub gate: String,
    pub calx: String,
    pub gate_seconds: i64,
    /// Whether it runs its script only, never waking its agent.
    pub script_only: bool,
    /// What its gate may choose for a run, in words: "The gate may choose model: …".
    pub gate_may_said: String,
    /// The model and effort its runs use, as values its agent's program takes. Empty for
    /// its agent's own.
    pub model: String,
    pub effort: String,
    /// What its runs cost over the last week.
    pub cost: RoutineCost,
    /// Its gate, when it's a ready-made one (`model/gates.rs`).
    pub ready: Option<gates::ReadyGate>,
    /// What it will cost, as the instance works it out.
    pub estimate: gates::Estimate,
}

/// What a routine's runs cost over the last week (protocol.md, `routine.list`): tokens a
/// run and a day, how many ran and how many of them were quiet, and whether it spends a
/// lot for nothing, its runs mostly quiet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutineCost {
    pub run: i64,
    pub day: i64,
    pub runs: i64,
    pub quiet: i64,
    pub wasted: bool,
    /// What its script saves, in words: "80% of runs used no tokens · 1.2M tokens saved
    /// by its script". Empty before it has run.
    pub saves: String,
    /// Its last week in a line, for under its history: "Last 7 days, a day: 71 checks ·
    /// 68 quiet · 3 woke Assistant · 38k tokens". Empty before it has run.
    pub history: String,
}

impl RoutineCost {
    fn of(v: &Value) -> RoutineCost {
        let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
        RoutineCost {
            run: n("run"),
            day: n("day"),
            runs: n("runs"),
            quiet: n("quiet"),
            wasted: v.get("wasted").and_then(Value::as_bool).unwrap_or(false),
            saves: v.get("saves").map(|x| s(x, "said")).unwrap_or_default(),
            history: s(v, "history"),
        }
    }

    /// What it costs, for its page's head: "1.4M tokens a run · 5.4M a day · mostly
    /// quiet". Empty before it has run.
    pub fn words(&self) -> String {
        if self.runs == 0 {
            return String::new();
        }
        let mut words = if self.day == 0 {
            "No tokens this week".to_string()
        } else {
            format!(
                "{} tokens a run · {} a day",
                tokens_short(self.run),
                tokens_short(self.day)
            )
        };
        if self.quiet * 2 > self.runs {
            words.push_str(" · mostly quiet");
        }
        if !self.saves.is_empty() {
            words = format!("{words} · {}", self.saves);
        }
        words
    }

    /// Its row's line in the list, for one that spends a lot for nothing: "5.4M tokens a
    /// day, mostly quiet". Empty for any other.
    pub fn warning(&self) -> String {
        if !self.wasted {
            return String::new();
        }
        format!("{} tokens a day, mostly quiet", tokens_short(self.day))
    }
}

/// A step of a routine's flow: its agent is asked `prompt` once the steps it comes
/// `after` have answered ("routine" is the routine itself).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FlowStep {
    pub name: String,
    pub agent: String,
    pub prompt: String,
    pub after: Vec<String>,
}

impl FlowStep {
    fn of(v: &Value) -> FlowStep {
        FlowStep {
            name: s(v, "name"),
            agent: s(v, "agent"),
            prompt: s(v, "prompt"),
            after: v
                .get("after")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// Whether `flow` goes one step after another, each after the one before it: what the
/// routine form edits. A flow an agent made with steps side by side is shown, not edited.
pub fn flow_is_chain(flow: &[FlowStep]) -> bool {
    let mut before = "routine";
    for step in flow {
        if step.after != [before.to_string()] {
            return false;
        }
        before = &step.name;
    }
    true
}

/// A routine's flow while it runs: how far each step has got.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunningFlow {
    pub id: String,
    pub routine: String,
    pub stopped: bool,
    /// Each step's name, agent and status: waiting, running, done, failed or skipped.
    /// The routine's own run is first, named "routine".
    pub steps: Vec<(String, String, String)>,
}

impl RunningFlow {
    fn of(v: &Value) -> RunningFlow {
        RunningFlow {
            id: s(v, "id"),
            routine: s(v, "routine"),
            stopped: v.get("stopped").and_then(Value::as_bool).unwrap_or(false),
            steps: v
                .get("steps")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|x| (s(x, "name"), s(x, "agent"), s(x, "status")))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// The days of the week as a schedule names them, Monday first: bit 0 is Monday.
pub const DAY_KEYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const EVERY_DAY: u8 = 0b111_1111;
pub const WEEKDAYS: u8 = 0b001_1111;

/// A routine's schedule as the routine form edits it (protocol.md, `routine.put`). The
/// instance reads it and works out when it runs; this only carries the fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    /// "hours" (every few hours or minutes), "days" (at times on chosen days), or "" for
    /// none: a routine that only runs by webhook. The routine form has "event" too, for
    /// one that runs on an event and has no schedule.
    pub repeat: String,
    /// The days it runs on, bit 0 Monday to bit 6 Sunday.
    pub days: u8,
    /// Its times of day, "HH:MM", for "days".
    pub times: Vec<String>,
    /// Minutes apart, for "hours".
    pub every: i64,
    /// The window of the day it runs in, "HH:MM", for "hours". Both empty for one every
    /// N minutes from when it was made.
    pub from: String,
    pub to: String,
}

impl Default for Schedule {
    /// A new routine's: every 2 hours from 08:00 to 20:00, every day.
    fn default() -> Schedule {
        Schedule {
            repeat: "hours".into(),
            days: EVERY_DAY,
            times: vec!["08:00".into()],
            every: 120,
            from: "08:00".into(),
            to: "20:00".into(),
        }
    }
}

impl Schedule {
    /// A schedule as the instance gives it, in any of its forms.
    pub fn of(v: &Value) -> Schedule {
        let days = match v.get("days").and_then(Value::as_array) {
            Some(names) => names
                .iter()
                .filter_map(|n| n.as_str())
                .filter_map(|n| {
                    DAY_KEYS
                        .iter()
                        .position(|k| n.to_lowercase().starts_with(k))
                })
                .fold(0u8, |m, k| m | (1 << k)),
            None => EVERY_DAY,
        };
        let new = Schedule::default();
        if let Some(every) = v.get("every").and_then(Value::as_i64) {
            return Schedule {
                repeat: "hours".into(),
                days,
                every,
                from: s(v, "from"),
                to: s(v, "to"),
                ..new
            };
        }
        let (times, days) = if let Some(t) = v.get("times").and_then(Value::as_array) {
            let times = t.iter().filter_map(|x| x.as_str().map(String::from));
            (times.collect(), days)
        } else if let Some(t) = v.get("daily").and_then(Value::as_str) {
            (vec![t.to_string()], EVERY_DAY)
        } else if let Some(t) = v.get("weekdays").and_then(Value::as_str) {
            (vec![t.to_string()], WEEKDAYS)
        } else {
            return Schedule {
                repeat: String::new(),
                ..new
            };
        };
        Schedule {
            repeat: "days".into(),
            days,
            times,
            ..new
        }
    }

    /// The schedule as `routine.put` takes it, or null for none.
    pub fn to_json(&self) -> Value {
        let days: Vec<&str> = (0..7)
            .filter(|k| self.days & (1 << k) != 0)
            .map(|k| DAY_KEYS[k])
            .collect();
        match self.repeat.as_str() {
            "days" => {
                let mut v = json!({"times": self.times});
                if self.days != EVERY_DAY {
                    v["days"] = json!(days);
                }
                v
            }
            "hours" => {
                let mut v = json!({"every": self.every});
                if !self.from.trim().is_empty() {
                    v["from"] = json!(self.from.trim());
                }
                if !self.to.trim().is_empty() {
                    v["to"] = json!(self.to.trim());
                }
                if self.days != EVERY_DAY {
                    v["days"] = json!(days);
                }
                v
            }
            _ => Value::Null,
        }
    }

    /// Whether it runs often, every few hours or minutes, which the week shows as thin
    /// ticks rather than blocks.
    pub fn frequent(&self) -> bool {
        self.repeat == "hours"
    }
}

/// A time of day as typed, "8:05", "08:05" or "0805", as a schedule has it: "08:05".
pub fn clock_of(typed: &str) -> Option<String> {
    let t = typed.trim();
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    let ok = t.chars().all(|c| c.is_ascii_digit() || c == ':') && t.matches(':').count() <= 1;
    let (h, m) = match (ok, digits.len()) {
        (true, 1 | 2) if !t.contains(':') => (digits.parse::<u32>().ok()?, 0),
        (true, 3 | 4) => {
            let (h, m) = digits.split_at(digits.len() - 2);
            (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)
        }
        _ => return None,
    };
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

impl Routine {
    fn of(r: &Value) -> Routine {
        let last = r.get("last").cloned().unwrap_or(Value::Null);
        Routine {
            id: s(r, "id"),
            name: s(r, "name"),
            agent: s(r, "agent"),
            prompt: s(r, "prompt"),
            schedule: Schedule::of(r.get("schedule").unwrap_or(&Value::Null)),
            when: s(r, "when"),
            upcoming: r
                .get("upcoming")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default(),
            notify: r.get("notify").and_then(Value::as_bool).unwrap_or(false),
            on: r.get("on").and_then(Value::as_bool).unwrap_or(true),
            catch_up: r.get("catch_up").and_then(Value::as_bool).unwrap_or(true),
            hook: s(r, "hook"),
            secret: s(r, "secret"),
            next: r.get("next").and_then(Value::as_i64).unwrap_or(0),
            last_status: s(&last, "status"),
            last_at: last.get("at").and_then(Value::as_i64).unwrap_or(0),
            last_error: s(&last, "error"),
            post: r
                .get("post")
                .and_then(Value::as_str)
                .unwrap_or("chat")
                .to_string(),
            conversation: s(r, "conversation"),
            flow: r
                .get("flow")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(FlowStep::of).collect())
                .unwrap_or_default(),
            event: watch::RoutineEvent::of(r.get("event").unwrap_or(&Value::Null)),
            gate: r.get("gate").map(|g| s(g, "command")).unwrap_or_default(),
            calx: r.get("gate").map(|g| s(g, "calx")).unwrap_or_default(),
            script_only: r
                .get("script_only")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            gate_may_said: s(r, "gate_may_said"),
            gate_seconds: r
                .get("gate")
                .and_then(|g| g.get("timeout"))
                .and_then(Value::as_i64)
                .unwrap_or(0),
            model: s(r, "model"),
            effort: s(r, "effort"),
            cost: RoutineCost::of(r.get("cost").unwrap_or(&Value::Null)),
            ready: r.get("gate").and_then(gates::ReadyGate::of),
            estimate: gates::Estimate::of(r.get("estimate").unwrap_or(&Value::Null)),
        }
    }
}

/// One of a routine's versions, as `routine.revisions` gives it (LOO-455): its number,
/// when, and who made it and what it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutineVersion {
    pub revision: i64,
    pub at: i64,
    /// Who made it and what it changed: "Hermes changed its script".
    pub line: String,
}

impl RoutineVersion {
    fn of(v: &Value) -> RoutineVersion {
        RoutineVersion {
            revision: v.get("revision").and_then(Value::as_i64).unwrap_or(0),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            line: s(v, "line"),
        }
    }
}

/// One of a routine's runs, as `routine.runs` gives it: when it ran, how it ended, and
/// what its agent posted and answered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutineRun {
    pub run: String,
    /// When it was due, when its turn started (0 for one that never did, or was kept
    /// before runs had it), and when it ended (0 while it goes on).
    pub at: i64,
    pub started: i64,
    pub ended: i64,
    /// waiting (for its chat), running, done, quiet, failed, limit, cancelled or skipped.
    pub status: String,
    pub error: String,
    /// For one that failed or was skipped, what the person can do about it.
    pub hint: String,
    pub said: String,
    pub posted: Vec<String>,
    /// Whether its gate found nothing new, so its agent wasn't woken.
    pub gate_quiet: bool,
    /// What its gate or script printed, what the gate chose for it in words, and
    /// whether it ran a script only.
    pub printed: String,
    pub chosen: String,
    pub script: bool,
    /// Whether it ended quiet, with no post, while its answer reads like a report.
    pub unposted: bool,
}

/// A routine's script run as a test (protocol.md, `routine.test`): how it would have
/// gone, in a line, and what it printed, posted and wrote.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoutineTest {
    /// wake, quiet or failed; "running" until it's back.
    pub status: String,
    pub said: String,
    pub printed: String,
    pub errors: String,
    pub posted: Vec<String>,
    pub wrote: Vec<String>,
}

impl RoutineTest {
    fn of(v: &Value) -> RoutineTest {
        let list = |k: &str| {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default()
        };
        let status = s(v, "status");
        let said = match s(v, "said") {
            said if said.is_empty() => s(v, "error"),
            said => said,
        };
        RoutineTest {
            status,
            said,
            printed: s(v, "printed"),
            errors: s(v, "errors"),
            posted: list("posted"),
            wrote: list("wrote"),
        }
    }

    /// Its status in a word, for its pill.
    pub fn pill(&self) -> &'static str {
        match self.status.as_str() {
            "running" => "Running",
            "wake" => "Wakes",
            "quiet" => "Quiet",
            _ => "Failed",
        }
    }
}

/// How a run ended, as the history colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunMark {
    Posted,
    Quiet,
    Failed,
    Skipped,
    Going,
}

impl RoutineRun {
    fn of(v: &Value) -> RoutineRun {
        let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
        RoutineRun {
            run: s(v, "run"),
            at: n("at"),
            started: n("started"),
            ended: n("ended"),
            status: s(v, "status"),
            error: s(v, "error"),
            hint: s(v, "hint"),
            said: s(v, "said"),
            posted: v
                .get("posted")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
            gate_quiet: v.get("status").and_then(Value::as_str) == Some("quiet")
                && v.get("woke").and_then(Value::as_bool) == Some(false),
            printed: s(v, "printed"),
            chosen: s(v, "chosen"),
            script: v.get("script").and_then(Value::as_bool).unwrap_or(false),
            unposted: v.get("unposted").and_then(Value::as_bool).unwrap_or(false),
        }
    }

    /// How it ended, for its mark and pill: a run that handed its answer on to its flow
    /// counts as posted, and one stopped as quiet.
    pub fn mark(&self) -> RunMark {
        match self.status.as_str() {
            "done" => RunMark::Posted,
            "quiet" | "cancelled" => RunMark::Quiet,
            "skipped" => RunMark::Skipped,
            "running" | "waiting" => RunMark::Going,
            _ => RunMark::Failed,
        }
    }

    /// Its status in a word, for its pill.
    pub fn pill(&self) -> &'static str {
        match self.status.as_str() {
            "done" if self.posted.is_empty() => "Done",
            "done" => "Posted",
            "quiet" => "Quiet",
            "skipped" => "Skipped",
            "running" => "Running",
            "waiting" => "Waiting",
            "cancelled" => "Stopped",
            "limit" => "Limit",
            _ => "Failed",
        }
    }

    /// Its line in the history: the first line of what it posted, or why it failed or
    /// was skipped, or else of what its agent answered, or "Nothing new" for one whose
    /// gate found nothing.
    pub fn line(&self) -> String {
        if self.gate_quiet && self.said.trim().is_empty() {
            return "Nothing new".into();
        }
        let text = match self.mark() {
            RunMark::Failed | RunMark::Skipped if !self.error.is_empty() => self.error.clone(),
            _ => self
                .posted
                .first()
                .cloned()
                .unwrap_or_else(|| self.said.clone()),
        };
        text.lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("")
            .to_string()
    }

    /// How long it took, from when its turn started (or was due) until it ended: "8 s",
    /// "2 min 5 s", "1 h 3 min". Empty while it goes on, and for one that never ran.
    pub fn took(&self) -> String {
        let from = if self.started > 0 {
            self.started
        } else {
            self.at
        };
        if self.ended <= 0 || from <= 0 || self.status == "skipped" {
            return String::new();
        }
        let secs = (self.ended - from).max(0) / 1000;
        match secs {
            0..=59 => format!("{secs} s"),
            60..=3599 if secs % 60 == 0 => format!("{} min", secs / 60),
            60..=3599 => format!("{} min {} s", secs / 60, secs % 60),
            _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
        }
    }
}

/// What the routine form says, to save.
#[derive(Clone, Debug, Default)]
pub struct RoutineForm {
    /// Empty for a new routine.
    pub id: String,
    pub name: String,
    pub agent: String,
    pub prompt: String,
    /// Its schedule as `routine.put` takes it (`Schedule::to_json`), or null for a
    /// routine that only runs by webhook. The instance checks it.
    pub schedule: Value,
    pub notify: bool,
    pub on: bool,
    pub catch_up: bool,
    pub webhook: bool,
    /// "chat" or "thread". Empty leaves it as it is.
    pub post: String,
    /// The flow after it, or none to leave it as it is. An empty one takes it off.
    pub flow: Option<Vec<FlowStep>>,
    /// Its event as `routine.put` takes it, null to take it off, or none to leave it.
    pub event: Option<Value>,
    /// Its gate's command or Calx script (the command when `calx` is empty), and the
    /// seconds it may take (0 for the instance's default). Both empty take the gate off.
    pub gate: String,
    pub calx: String,
    pub gate_seconds: i64,
    /// Its ready-made gate, when Ready-made is picked: it, not `gate` or `calx`.
    pub ready: Option<gates::ReadyGate>,
    /// Whether it runs its script only, never waking its agent.
    pub script_only: bool,
    /// Its runs' model and effort, values its agent's program takes; empty for its
    /// agent's own.
    pub model: String,
    pub effort: String,
}

impl RoutineForm {
    /// Its gate as `routine.put` and `routine.test` take it, or null for none.
    pub fn gate_json(&self) -> Value {
        if let Some(ready) = &self.ready {
            return ready.to_json(self.gate_seconds);
        }
        let (key, text) = match self.calx.trim() {
            "" => ("command", self.gate.trim()),
            _ => ("calx", self.calx.as_str()),
        };
        if text.is_empty() {
            return Value::Null;
        }
        let mut g = json!({ key: text });
        if self.gate_seconds > 0 {
            g["timeout"] = json!(self.gate_seconds);
        }
        g
    }
}

/// One entry of the activity log.
#[derive(Clone, Debug)]
pub struct Activity {
    pub kind: String,
    pub text: String,
    /// Who did it: a device, an agent's id, "auto" for the permission mode, or "" for the
    /// agent itself.
    pub by: String,
    pub at: i64,
    /// For an action recorded before it happened: started, done, failed or refused. Empty for
    /// an entry that only says what happened.
    pub status: String,
    /// Why it failed or was refused; a refusal's starts with its rule.
    pub why: String,
    /// For a note or a fix that was kept, its proposal, and whether Undo can still undo it.
    pub proposal: String,
    pub undo: bool,
}

/// One revision of an agent, for the edit page.
#[derive(Clone, Debug)]
pub struct Revision {
    pub revision: i64,
    /// Who made it: a device or an agent's id.
    pub by: String,
    pub at: i64,
    pub instructions: String,
}

/// A conversation's newest message, the person's or an agent's, as the core lists it
/// beside the conversation: its words on one line (`one_line`), or a file's name.
#[derive(Clone, Debug, PartialEq)]
pub struct Newest {
    pub text: String,
    /// The person wrote it, or another agent did (`message_agent`, `from`).
    pub person: bool,
    /// For a message another agent sent, its id.
    pub from: Option<String>,
}

impl Newest {
    fn of(n: &Value) -> Option<Newest> {
        let role = n.get("role")?.as_str()?;
        let text = one_line(n.get("text")?.as_str()?);
        if text.is_empty() {
            return None;
        }
        Some(Newest {
            text,
            person: role == "person",
            from: n
                .get("from")
                .and_then(Value::as_str)
                .filter(|f| f.starts_with("a_"))
                .map(String::from),
        })
    }
}

#[derive(Clone, Debug)]
pub struct Conversation {
    pub id: String,
    pub agent: String,
    /// The task it's the conversation of, if it's one: not the agent's chat.
    pub task: Option<String>,
    /// Where side questions about the agent's chat are asked: not its chat either.
    pub side: bool,
    /// For a branch: the chat it goes on from, and the message it branches at.
    pub branch_of: Option<String>,
    pub branch_at: Option<String>,
    /// For a routine's thread of its own: the routine. Not the agent's chat either.
    pub routine: Option<String>,
    /// The program it was moved to, by hand or to its agent's backup, in place of
    /// its agent's own.
    pub program: Option<String>,
    /// For another agent's thread with it (`message_agent`), that agent's id, or
    /// `plugin:ID` for a plugin's panel. Not the agent's chat either.
    pub asked_by: Option<String>,
    /// Whether it's its agent's chat with the person (`main`): the one the chat shows,
    /// however new any other is.
    pub main: bool,
    /// For a thread an agent made with conversation.create, that agent's id (or a
    /// plugin's or a script's): a thread beside the chat, never the chat.
    pub made_by: Option<String>,
    /// The model its agent program moved it to after a model's safeguards flagged a
    /// request (`model_now` with `fallback`; `model/model_fallback.rs`), while it's
    /// there.
    pub model_now: Option<model_fallback::ModelNow>,
    pub title: String,
}

/// Where a `loom://chat/CONVERSATION` link opens (`Model::link_to`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTo {
    /// The agent's chat with the person.
    Chat(String),
    /// A task's conversation, by the task.
    Task(String),
    /// Any other thread of an agent's: the agent, and the thread.
    Thread(String, String),
}

/// Another agent's thread with an agent, or a thread an agent made beside its chat, as
/// the sidebar lists it under that agent.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub conversation: String,
    /// The agent that asks or made it, when it's one of the person's agents still: its look.
    pub by: Option<String>,
    /// "From Casper", by the asking agent's name now, or the thread's own title.
    pub label: String,
    /// A reply came in it while it wasn't open.
    pub unread: bool,
    /// One an agent made (`made_by`), which the person writes in too, rather than
    /// another agent's, which is read only.
    pub made: bool,
}

/// A side question about an agent's chat, and its answer once it's come
/// (protocol.md, "Side questions"). Kept while the app runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Aside {
    pub id: String,
    pub agent: String,
    pub question: String,
    pub answer: Option<String>,
    pub error: Option<String>,
}

/// A long job an agent works on in a conversation of its own (protocol.md, "Tasks").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub agent: String,
    pub conversation: String,
    pub title: String,
    /// running, paused, done, failed or cancelled.
    pub status: String,
    pub result: String,
    pub error: String,
    pub attempts: i64,
    pub updated: i64,
}

impl Task {
    fn of(t: &Value) -> Task {
        Task {
            id: s(t, "id"),
            agent: s(t, "agent"),
            conversation: s(t, "conversation"),
            title: s(t, "title"),
            status: s(t, "status"),
            result: s(t, "result"),
            error: s(t, "error"),
            attempts: t.get("attempts").and_then(Value::as_i64).unwrap_or(1),
            updated: t.get("updated").and_then(Value::as_i64).unwrap_or(0),
        }
    }
}

/// A skill or a note an agent proposes, which waits for the person to keep or drop it
/// (protocol.md, "Teaching a task, and proposals").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proposal {
    pub id: String,
    pub agent: String,
    /// skill or note.
    pub kind: String,
    /// A skill's name, when it's for, and how; or a note's text, its site and whether
    /// every agent reads it.
    pub name: String,
    pub description: String,
    pub body: String,
    pub text: String,
    pub site: String,
    pub shared: bool,
    pub why: String,
    /// What the person did, a line a step, for a skill written from a recording.
    pub steps: Vec<String>,
    /// For a fix to a skill that failed: the step it failed at and why, and its change.
    pub failed_step: String,
    pub failed_why: String,
    pub lines: Vec<ChangeLine>,
}

impl Proposal {
    fn of(p: &Value) -> Proposal {
        let kind = s(p, "kind");
        // A fix is a skill's name and body, with why it failed and what it changes.
        let skill = p
            .get(if kind == "fix" { "fix" } else { "skill" })
            .cloned()
            .unwrap_or(Value::Null);
        let note = p.get("note").cloned().unwrap_or(Value::Null);
        let steps = p
            .get("steps")
            .and_then(Value::as_array)
            .map(|ss| ss.iter().filter_map(step_line).collect())
            .unwrap_or_default();
        let fixed = if kind == "fix" {
            Learned::of(p)
        } else {
            Learned::default()
        };
        Proposal {
            id: s(p, "id"),
            agent: s(p, "agent"),
            kind,
            name: s(&skill, "name"),
            description: s(&skill, "description"),
            body: s(&skill, "body"),
            text: s(&note, "text"),
            site: s(&note, "site"),
            shared: note.get("shared").and_then(Value::as_bool).unwrap_or(false),
            why: s(p, "why"),
            steps,
            failed_step: fixed.failed_step,
            failed_why: fixed.failed_why,
            lines: fixed.lines,
        }
    }

    /// What it's called in the list: a skill's name, or the note.
    pub fn title(&self) -> String {
        if self.is_skill() {
            self.name.clone()
        } else {
            self.text.clone()
        }
    }

    /// Whether it's a skill or a fix to one, which waits on Skills; a note waits on
    /// About you.
    pub fn is_skill(&self) -> bool {
        self.kind == "skill" || self.kind == "fix"
    }

    /// Why a fix's skill failed, in a line.
    pub fn failed_line(&self) -> String {
        failed_line(&self.failed_step, &self.failed_why)
    }
}

/// Why a skill failed, in a line: the step, and what went wrong there.
fn failed_line(step: &str, why: &str) -> String {
    match (step.is_empty(), why.is_empty()) {
        (false, false) => format!("Failed at \u{201c}{step}\u{201d}: {why}"),
        (false, true) => format!("Failed at \u{201c}{step}\u{201d}"),
        (true, false) => why.to_string(),
        (true, true) => String::new(),
    }
}

/// One step of a recording, as the person reads it.
fn step_line(step: &Value) -> Option<String> {
    let what = match s(step, "kind").as_str() {
        "page" => format!("On {}", s(step, "title")),
        "click" => format!("Clicked {}", s(step, "on")),
        "type" if step.get("secret").and_then(Value::as_bool) == Some(true) => {
            format!("Typed something secret into {}", s(step, "into"))
        }
        "type" => format!(
            "Typed \u{201c}{}\u{201d} into {}",
            s(step, "text"),
            s(step, "into")
        ),
        "key" => format!("Pressed {}", s(step, "key")),
        "scroll" => format!("Scrolled {}", s(step, "direction")),
        _ => return None,
    };
    Some(what)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: String,
    pub text: String,
    pub call: Option<String>,
    pub file: Option<FileRef>,
    pub card: Option<Card>,
    /// The subagent call a tool call, words or a thought sit inside: the call of the
    /// Task or Agent call that made them, drawn in it rather than in the reply.
    pub parent: Option<String>,
    /// A watch's line, a `loom` message's `update` block (`model/watch.rs`).
    pub update: Option<std::sync::Arc<watch::WatchLine>>,
    /// A `loom` line's mark (`compacted`, `fresh`, `t3_thread`), or empty.
    pub mark: String,
    /// How a page or a file the agent placed sits among its words (protocol.md, "Where
    /// things go in a reply").
    pub fit: Fit,
    /// Words of the answer cut around something placed between them, shown as the
    /// answer rather than folded with the steps.
    pub answer: bool,
    /// A view the agent showed (docs/weft.md, "Weft"), as the instance built it.
    pub view: Option<std::sync::Arc<crate::weft::View>>,
    /// What the person filtered and sorted in it here, with the tree for that, which
    /// is drawn in place of its own (`weft_picks`).
    pub picked: Option<std::sync::Arc<crate::weft::picks::Picked>>,
    /// The fields of a form of its view the instance refused, with their words.
    pub invalid: Option<std::sync::Arc<crate::weft::Invalid>>,
    /// The app a reply saved (`app` block, protocol.md "Apps"), which opens it.
    pub app: Option<std::sync::Arc<crate::weft::AppChip>>,
    /// Someone else's ask from a chat app, a `loom` message's `chat` block
    /// (`model/chat.rs`).
    pub chat: Option<std::sync::Arc<chat::ChatLine>>,
    /// A notice's worker: the one a lead's turn was handed on to, which its line links to.
    pub worker: Option<String>,
}

/// What a view's script copied from a press on this device (protocol.md, "Views",
/// `view.copy`): words, or a picture, by where its file is once it's fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copied {
    Text(String),
    /// A picture, by where its file is, and whether the app says it's copied: from the
    /// view's menu it does; from a script, the view says what it likes.
    Picture(String, bool),
}

/// Where a picture of a view from its menu goes once `view.export` makes it: the
/// clipboard, or the file the person picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewOut {
    Copy,
    Save(String),
}

/// How a page or a file sits among a reply's words (docs/agents-that-do-things.md, "Where things go in a
/// reply"): across the reply, outside them, as before; inside their bubble, which
/// widens to hold it; or beside them, next to the words after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Across,
    Inside,
    Beside,
}

impl Fit {
    fn of(v: &Value) -> Fit {
        match v.get("fit").and_then(Value::as_str) {
            Some("inside") => Fit::Inside,
            Some("beside") => Fit::Beside,
            _ => Fit::Across,
        }
    }
}

impl Block {
    fn text(kind: &str, text: String) -> Block {
        Block {
            kind: kind.into(),
            text,
            call: None,
            file: None,
            card: None,
            parent: None,
            update: None,
            mark: String::new(),
            fit: Fit::Across,
            answer: false,
            view: None,
            picked: None,
            invalid: None,
            app: None,
            chat: None,
            worker: None,
        }
    }

    fn file(f: FileRef) -> Block {
        Block {
            file: Some(f),
            ..Block::text("file", String::new())
        }
    }

    fn of(b: &Value) -> Block {
        let kind = s(b, "kind");
        Block {
            text: if kind == "plan" {
                plan_text(b)
            } else if kind == "mark" {
                mark_text(b, None)
            } else {
                s(b, "text")
            },
            call: b.get("call").and_then(Value::as_str).map(str::to_string),
            file: (kind == "file").then(|| FileRef::of(b)),
            card: if kind == "card" {
                b.get("card").and_then(Card::of)
            } else {
                None
            },
            parent: b.get("parent").and_then(Value::as_str).map(str::to_string),
            update: (kind == "update").then(|| std::sync::Arc::new(watch::WatchLine::of(b))),
            mark: if kind == "mark" {
                s(b, "mark")
            } else {
                String::new()
            },
            fit: Fit::of(b),
            answer: b.get("answer").and_then(Value::as_bool) == Some(true),
            view: if kind == "view" {
                b.get("view")
                    .and_then(crate::weft::View::of)
                    .map(std::sync::Arc::new)
            } else {
                None
            },
            picked: None,
            invalid: None,
            app: if kind == "app" {
                crate::weft::AppChip::of(b).map(std::sync::Arc::new)
            } else {
                None
            },
            chat: (kind == "chat").then(|| std::sync::Arc::new(chat::ChatLine::of(b))),
            worker: b
                .get("worker")
                .and_then(Value::as_str)
                .filter(|w| !w.is_empty())
                .map(str::to_string),
            kind,
        }
    }
}

/// What a line across the chat from loom says (a `loom` message's `mark` block): where
/// the program compacted the context, with its tokens before and after where it said,
/// or where loom started a fresh session for a full one (docs/acp.md, "One endless chat").
/// In a group chat either is a member's session, `member`, named by the line.
fn mark_text(b: &Value, member: Option<&str>) -> String {
    match s(b, "mark").as_str() {
        "fresh" => {
            let line = match member {
                Some(name) => format!("{name}'s fresh session starts here"),
                None => "A fresh session starts here".into(),
            };
            // One a new topic started (docs/acp.md, "One endless chat").
            if s(b, "why") == "topic" {
                format!("{line}, for a new topic")
            } else {
                line
            }
        }
        "compacted" => {
            let what = match member {
                Some(name) => format!("{name}'s context compacted"),
                None => "Context compacted".into(),
            };
            let n = |k: &str| b.get(k).and_then(Value::as_i64).unwrap_or(0);
            match (n("before"), n("after")) {
                (0, _) | (_, 0) => what,
                (before, after) => format!(
                    "{what} · {} → {}",
                    tokens_short(before),
                    tokens_short(after)
                ),
            }
        }
        "t3_thread" => "T3 thread started".into(),
        _ => String::new(),
    }
}

/// A count of tokens as the context's ring and lines say it: 900, 16k, 182k, 1M, 1.5M.
pub fn tokens_short(n: i64) -> String {
    if n >= 1_000_000 {
        let tenths = (n + 50_000) / 100_000;
        if tenths % 10 == 0 {
            format!("{}M", tenths / 10)
        } else {
            format!("{}.{}M", tenths / 10, tenths % 10)
        }
    } else if n >= 1000 {
        format!("{}k", (n + 500) / 1000)
    } else {
        n.max(0).to_string()
    }
}

/// How full the open chat's session context is, as its agent program last said
/// (docs/acp.md, "One endless chat"). Its program says only how many tokens are in it of
/// its window, not what they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextFill {
    pub used: i64,
    pub size: i64,
    /// When its program last compacted the session, in Unix ms.
    pub compacted: Option<i64>,
    /// Whether its program compacts a session when asked, for Compact now.
    pub compacts: bool,
    /// In a group chat, the member whose session it is: the one that answered last.
    pub agent: Option<String>,
    /// What the chat costs, in tokens: its person's last turn there, and every turn
    /// there in the last 24 hours. 0 for not known.
    pub turn: i64,
    pub day: i64,
    /// What fills it, as loom counted each turn (docs/acp.md, "One endless chat"): None
    /// before a turn of its session was counted.
    pub parts: Option<Parts>,
}

/// What fills a session, in tokens: its tools' output, and its biggest turns, biggest
/// first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub tools: i64,
    pub turns: Vec<TurnFill>,
}

/// A turn in a session: the person's message it answered, by its id and first words,
/// what its tools gave back and the rest it put in, in tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnFill {
    pub message: String,
    pub text: String,
    pub tools: i64,
    pub words: i64,
}

impl Parts {
    fn of(x: &Value) -> Option<Parts> {
        let turns: Vec<TurnFill> = x
            .get("turns")?
            .as_array()?
            .iter()
            .map(|t| TurnFill {
                message: s(t, "message"),
                text: s(t, "text"),
                tools: t.get("tools").and_then(Value::as_i64).unwrap_or(0),
                words: t.get("words").and_then(Value::as_i64).unwrap_or(0),
            })
            .collect();
        Some(Parts {
            tools: x.get("tools").and_then(Value::as_i64).unwrap_or(0),
            turns,
        })
    }
}

impl TurnFill {
    pub fn total(&self) -> i64 {
        self.tools + self.words
    }
}

impl ContextFill {
    pub fn of(x: &Value) -> Option<ContextFill> {
        let n = |k: &str| x.get(k).and_then(Value::as_i64).unwrap_or(0);
        let tokens = |k: &str| {
            x.get("tokens")
                .and_then(|t| t.get(k))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        };
        let fill = ContextFill {
            used: n("used"),
            size: n("size"),
            turn: tokens("turn"),
            day: tokens("day"),
            compacted: x.get("compacted").and_then(Value::as_i64),
            compacts: x.get("compacts").and_then(Value::as_bool).unwrap_or(false),
            agent: x
                .get("agent")
                .and_then(Value::as_str)
                .filter(|a| !a.is_empty())
                .map(String::from),
            parts: x.get("fill").and_then(Parts::of),
        };
        (fill.size > 0).then_some(fill)
    }

    /// The card's split of what fills the session: its tools' output, and the rest, in
    /// tokens. None before loom counted a turn of it.
    pub fn split(&self) -> Option<(i64, i64)> {
        let parts = self.parts.as_ref()?;
        let tools = parts.tools.clamp(0, self.used.max(0));
        Some((tools, self.used.max(0) - tools))
    }

    /// How much of the bar each of the split's parts fills, from 0 to 1.
    pub fn split_fractions(&self) -> Option<(f32, f32)> {
        let (tools, rest) = self.split()?;
        if self.size <= 0 {
            return None;
        }
        let of = |n: i64| (n as f32 / self.size as f32).clamp(0.0, 1.0);
        Some((of(tools), of(rest).min(1.0 - of(tools))))
    }

    /// The card's turns, biggest first, each with how much of its row's bar its tools'
    /// output and the rest fill, the biggest filling the row.
    pub fn turn_rows(&self) -> Vec<(TurnFill, f32, f32)> {
        let Some(parts) = &self.parts else {
            return Vec::new();
        };
        let most = parts.turns.iter().map(TurnFill::total).max().unwrap_or(0);
        if most <= 0 {
            return Vec::new();
        }
        parts
            .turns
            .iter()
            .map(|t| {
                (
                    t.clone(),
                    t.tools.max(0) as f32 / most as f32,
                    t.words.max(0) as f32 / most as f32,
                )
            })
            .collect()
    }

    pub fn percent(&self) -> i64 {
        if self.size <= 0 {
            return 0;
        }
        (self.used.max(0) * 100 / self.size).min(100)
    }

    /// How much of the ring is filled, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        if self.size <= 0 {
            return 0.0;
        }
        (self.used.max(0) as f32 / self.size as f32).clamp(0.0, 1.0)
    }

    /// What a screen reader says of the ring.
    pub fn tip(&self) -> String {
        format!(
            "Context {}%, {} of {}",
            self.percent(),
            tokens_short(self.used),
            tokens_short(self.size)
        )
    }

    /// Its tokens of its window, beside the card's title: "82k of 200k".
    pub fn amount(&self) -> String {
        format!("{} of {}", tokens_short(self.used), tokens_short(self.size))
    }

    /// The card's rows of what the chat costs, each a title and its tokens: "Last
    /// turn" "410k", "Last 24 hours" "6.2M". None that isn't known.
    pub fn costs(&self) -> Vec<(&'static str, String)> {
        let mut rows = Vec::new();
        if self.turn > 0 {
            rows.push(("Last turn", tokens_short(self.turn)));
        }
        if self.day > 0 {
            rows.push(("Last 24 hours", tokens_short(self.day)));
        }
        rows
    }

    /// The card's line over its buttons, at `now` (Unix ms): when the session was last
    /// compacted, if it was.
    pub fn line(&self, now: i64) -> Option<String> {
        self.compacted
            .map(|at| format!("Compacted {}", ago(now - at)))
    }
}

/// When a message was sent, as its hover shows it: "14:05" today, "Yesterday 14:05",
/// "21 Nov 14:05" this year, and "21 Nov 2025 14:05" before.
pub fn when_sent(ms: i64, now: chrono::DateTime<chrono::Local>) -> String {
    use chrono::{Datelike, TimeZone};
    if ms <= 0 || ms == i64::MAX {
        return String::new();
    }
    let chrono::LocalResult::Single(t) = chrono::Local.timestamp_millis_opt(ms) else {
        return String::new();
    };
    let (day, today) = (t.date_naive(), now.date_naive());
    if day == today {
        t.format("%H:%M").to_string()
    } else if today.pred_opt() == Some(day) {
        t.format("Yesterday %H:%M").to_string()
    } else if day.year() == today.year() {
        t.format("%-d %b %H:%M").to_string()
    } else {
        t.format("%-d %b %Y %H:%M").to_string()
    }
}

/// How a routine's last run went, for the + menu and the switcher: "Ran 14:05 ✓",
/// "Failed yesterday 09:30", and whether it went wrong.
pub fn routine_went(r: &Routine) -> (String, bool) {
    let when = when_sent(r.last_at, chrono::Local::now());
    let when = match when.strip_prefix("Yesterday") {
        Some(rest) => format!("yesterday{rest}"),
        None => when,
    };
    match r.last_status.as_str() {
        "" => ("Not run yet".into(), false),
        "running" => ("Running now".into(), false),
        "waiting" => ("Waiting for its chat".into(), false),
        "done" | "quiet" => (format!("Ran {when} ✓"), false),
        "skipped" => (format!("Skipped {when}"), false),
        _ => (format!("Failed {when}"), true),
    }
}

/// How long ago something was, `ms` before now, in a few words: "just now", "5 min
/// ago", "2 h ago", "yesterday", "3 days ago".
pub fn ago(ms: i64) -> String {
    let minutes = ms.max(0) / 60_000;
    match minutes {
        0 => "just now".into(),
        m if m < 60 => format!("{m} min ago"),
        m if m < 24 * 60 => format!("{} h ago", m / 60),
        m if m < 48 * 60 => "yesterday".into(),
        m => format!("{} days ago", m / (24 * 60)),
    }
}

/// A title as it reads after other words: "Clean out the build" goes on "Wants to clean
/// out the build". A first word in capitals, such as "README" or "PR", stays as it is.
fn mid_sentence(title: &str) -> String {
    let mut c = title.chars();
    match (c.next(), c.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && !second.is_uppercase() => {
            first.to_lowercase().chain(title.chars().skip(1)).collect()
        }
        _ => title.to_string(),
    }
}

/// A plan's entries (ACP's `plan`, kept in its block as `entries`), a line each, starting
/// with how far it is: `done`, `doing` or `todo`, then a space and what it is.
fn plan_text(b: &Value) -> String {
    let Some(entries) = b.get("entries").and_then(Value::as_array) else {
        return s(b, "text");
    };
    entries
        .iter()
        .map(|e| {
            let state = match s(e, "status").as_str() {
                "completed" => "done",
                "in_progress" => "doing",
                _ => "todo",
            };
            format!("{state} {}", s(e, "content").trim())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A card an agent put in its reply with show_card (docs/agents-that-do-things.md, "Cards in the chat"),
/// as the instance tidied it.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub body: CardBody,
    /// Loom's own cards' server's badge (`shared/badge.calx`).
    pub badge: Option<Badge>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardBody {
    /// Answers, each a button that sends it as the person's answer, and the answer the
    /// card keeps once they have (docs/agents-that-do-things.md, "An answer stays on its card"): the option
    /// they picked, or their own words; when, in ms; and whether it's on its way still.
    /// With the reply it's in, for the answer to name.
    Choices {
        message: String,
        options: Vec<String>,
        chosen: Option<usize>,
        own: Option<String>,
        answered: Option<i64>,
        sending: bool,
    },
    Checklist(Vec<(String, bool)>),
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// How far along, 0 to 1, and what's going on.
    Progress {
        label: String,
        value: f32,
    },
    Facts(Vec<(String, String)>),
    /// One of the person's MCP servers needs them to sign in (loom's own card, never
    /// an agent's): its name, for Sign in; once they have since, as whom (empty when
    /// the sign-in didn't say); whether its sign-in page is open now; and whether the
    /// chat has gone on past the reply it's in, when it only waits quietly.
    SignIn {
        server: String,
        signed: Option<String>,
        signing: bool,
        passed: bool,
        /// A sign-in page that didn't open, or a sign-in the instance refused.
        page: Option<SignInPage>,
        /// Its address and its mark (one-colour SVG), as Spools draws it.
        address: String,
        icon_svg: String,
    },
    /// An MCP server an agent proposed with add_mcp_server (loom's own card): what
    /// would be added, how it stands (protocol.md), a line in plain words, and whether
    /// the person has signed in to it since, for one left waiting at Later, and whether
    /// its sign-in page is open now.
    McpAdd {
        call: String,
        server: String,
        url: String,
        command: String,
        args: Vec<String>,
        settings: Vec<McpSetting>,
        state: String,
        said: String,
        signed: bool,
        signing: bool,
        /// Once it's ready, the tools it offers.
        tools: Vec<String>,
        page: Option<SignInPage>,
        icon_svg: String,
    },
    /// Several questions an agent asks at once (show_card's `form`): its fields, the
    /// reply it's in, for Send; what's picked on each choice and toggle so far; the
    /// answers, by label, once they're sent, and when, in ms; whether they're on their
    /// way; and what the instance said to ones it refused.
    Form {
        message: String,
        fields: Vec<FormField>,
        picks: Vec<Value>,
        answers: Option<Value>,
        answered: Option<i64>,
        sending: bool,
        error: String,
    },
    /// Something an agent's page wants that only the person knows, asked for with
    /// browser_ask_secret (loom's own card): which agent and call, the site, the
    /// fields, how it stands (`asking`, `filled`, `declined` or `closed`), the names
    /// what was given is kept as, whether the answer is on its way, and what the
    /// instance said to one it refused.
    SecretAsk {
        call: String,
        agent: String,
        site: String,
        fields: Vec<Field>,
        state: String,
        saved: Vec<String>,
        sending: bool,
        error: String,
    },
    /// A secret an agent asks the person for, not tied to a page (ask_secret, loom's
    /// own card; `model/vault.rs`).
    SecretNew(Box<vault::Ask>),
    /// An email or a message an agent drafted, for the person to send, edit or reject
    /// (loom's own card; `model/draft_card.rs`).
    Draft(Box<draft_card::Draft>),
    /// A routine turned off by something other than its person (loom's own card, in a
    /// `loom` message; `model/routine_off.rs`): which routine, why, the agent that
    /// paused it (its id, and its name) or how many failures did, how it stands (`off`,
    /// `on` or `deleted`), whether Turn on is on its way, and what the instance said to
    /// one it refused.
    RoutineOff {
        routine: String,
        why: String,
        paused_by: String,
        agent: String,
        failures: i64,
        state: String,
        sending: bool,
        error: String,
    },
    /// A chat its agent program moved to another model (loom's own card, in a `loom`
    /// message; `model/model_fallback.rs`): its agent, the model it was on, how it stands
    /// (`fallback`, `back`, `moved` or `picked`), what happened once it's done, which
    /// button is on its way, and what the instance said to one it refused.
    ModelFallback {
        agent: String,
        from_name: String,
        state: String,
        said: String,
        going: Option<model_fallback::Going>,
        error: String,
    },
    /// A group chat member on its backup program there (loom's own card, in a `loom`
    /// message; `model/member_backup.rs`): the group chat, the member and its name, the
    /// program it was on (its value and its name), how it stands (`backup`, `back`,
    /// `moved`, `removed` or `deleted`), what happened once it's done, whether Move back
    /// is on its way, and what the instance said to one it refused.
    MemberBackup {
        room: String,
        agent: String,
        name: String,
        from: String,
        from_name: String,
        state: String,
        said: String,
        going: bool,
        error: String,
    },
    /// One of Spools' entries an agent asked its person to connect with spool_connect
    /// (loom's own card; `model/spool_card.rs`): the entry, its name and mark, the
    /// server it becomes and its address, the agents it's for, the keys the person
    /// types, how it stands (`asking`, `connecting`, `sign_in`, `connected` or
    /// `failed`), why, its tools, the reply it's in, whether Sign in is on its way, and
    /// what the instance said to one it refused. For T3, the T3s loom found, the one
    /// picked (the card's, or another the person picked here), whether its address is
    /// typed in (`manual`, or picked so from the menu), whether the menu is open, and the
    /// computers it reaches once connected (docs/acp.md, "T3 Code, found on its own").
    SpoolConnect {
        entry: String,
        name: String,
        icon_svg: String,
        server: String,
        address: String,
        agents: Vec<String>,
        secrets: Vec<spool_card::Secret>,
        state: String,
        said: String,
        tools: Vec<String>,
        message: String,
        sending: bool,
        error: String,
        found: Vec<spool_card::Found>,
        picked: String,
        manual: bool,
        typing: bool,
        menu: bool,
        machines: Vec<spool_card::Machine>,
        /// Composio's apps, each a row with Connect or Linked (docs/acp.md, "Composio's apps").
        apps: Vec<spool_card::App>,
        /// Whether all its apps show, or the first few.
        more_apps: bool,
        /// A server of the person's own, and one whose key the server turned away.
        own: bool,
        rekey: bool,
        /// What its sign-in replaced, for one Remove, and whether Remove is on its way.
        leftovers: Option<spool_card::Leftovers>,
        tidying: bool,
        page: Option<SignInPage>,
    },
    /// The engine an agent set up with voice_setup (loom's own card; `model/voice.rs`):
    /// its tile, its rows as set, and whether it waits for the person's key.
    VoiceSetup(Box<voice::Card>),
    /// A turn that failed (loom's own card, at the end of its reply; `model/run_failed.rs`).
    RunFailed(Box<run_failed::Failed>),
    /// One of a device's tools that's off, which the agent's call waits on (loom's own
    /// card; `model/access_card.rs`).
    Access(Box<access_card::Access>),
    /// A routine an agent made or changed (loom's own card; `model/routine_card.rs`).
    Routine(Box<routine_card::Card>),
    /// A package an agent's install_component asks the person to install, and one its
    /// publish_component asks them to publish (loom's own cards; `model/shop.rs`).
    ShopInstall(Box<shop::InstallCard>),
    ShopPublish(Box<shop::PublishCard>),
    /// A bug in loom an agent offers to report (loom's own card, at the end of its
    /// reply; `model/bug_card.rs`).
    LoomBug(Box<bug_card::Bug>),
}

/// A sign-in that didn't get to the person's browser: why, and the page, to open again
/// or copy (empty when the instance refused it).
#[derive(Clone, Debug, PartialEq)]
pub struct SignInPage {
    pub url: String,
    pub why: String,
}

/// A field the person fills in on a card: what it's for, whether it's hidden as it's
/// typed, the name it's offered to be kept as among their secrets ("" for none), and
/// whether Save as is ticked.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub label: String,
    pub kind: String,
    pub masked: bool,
    pub save: String,
    pub keep: bool,
}

/// A field of an agent's form: what it asks, its kind (`text`, `choice`, `toggle` or
/// `number`), whether it must be answered, a choice's options, what a text or a number
/// says while it's empty, and what it starts as.
#[derive(Clone, Debug, PartialEq)]
pub struct FormField {
    pub label: String,
    pub kind: String,
    pub required: bool,
    pub options: Vec<String>,
    pub placeholder: String,
    pub value: Value,
}

impl FormField {
    /// What it starts as, as text in its box: a number as it's written, nothing for null.
    pub fn start_text(&self) -> String {
        match &self.value {
            Value::String(t) => t.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        }
    }
}

/// A form's answers, by label, from what's typed in its text and number fields
/// (`typed`, one for each field, "" for a choice or a toggle) and what's picked on its
/// choices and toggles (`picks`); or the label of the first required field with nothing
/// in it, so Send waits. An optional field left empty is left out.
pub fn form_answers(
    fields: &[FormField],
    typed: &[String],
    picks: &[Value],
) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for (k, f) in fields.iter().enumerate() {
        let pick = picks.get(k).cloned().unwrap_or(Value::Null);
        let answer = match f.kind.as_str() {
            "toggle" => Value::Bool(pick.as_bool().unwrap_or(false)),
            "choice" => match pick.as_str() {
                Some(o) if !o.is_empty() => Value::String(o.to_string()),
                _ => Value::Null,
            },
            _ => match typed.get(k).map(|t| t.trim()) {
                Some(t) if !t.is_empty() => Value::String(t.to_string()),
                _ => Value::Null,
            },
        };
        if answer.is_null() {
            if f.required {
                return Err(f.label.clone());
            }
            continue;
        }
        out.insert(f.label.clone(), answer);
    }
    Ok(Value::Object(out))
}

/// How long Allow on a risky question is held before it allows (docs/acp.md, "Permissions").
pub const HOLD: Duration = Duration::from_millis(1200);
/// How long the hint to hold stays after a plain click.
pub const HOLD_HINT: Duration = Duration::from_millis(2400);

/// Allow on a risky question, held down: which question, and since when. It allows once
/// it's been held for `HOLD`; let go sooner, it only says to hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Hold {
    pub call: String,
    pub since: Instant,
}

impl Hold {
    /// How far along it is, from 0 to 1.
    pub fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.since).as_secs_f32() / HOLD.as_secs_f32()).min(1.0)
    }

    pub fn done(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= HOLD
    }
}

/// One of the person's secrets (`model/vault.rs`).
pub use vault::Secret;

/// A header or environment variable a proposed MCP server is given: its text, or the
/// name of one of the person's secrets, and whether they have that secret yet.
#[derive(Clone, Debug, PartialEq)]
pub struct McpSetting {
    pub name: String,
    pub value: String,
    pub secret: String,
    pub have: bool,
}

impl McpSetting {
    /// A secret the person types on the card before Add.
    pub fn wanted(&self) -> bool {
        !self.secret.is_empty() && !self.have
    }
}

impl CardBody {
    /// A choices card with its answer: picked, typed, or on its way.
    pub fn choice_answered(&self) -> bool {
        matches!(self, CardBody::Choices { chosen, own, .. } if chosen.is_some() || own.is_some())
    }
}

impl Card {
    pub fn of(v: &Value) -> Option<Card> {
        let strings = |v: Option<&Value>| -> Vec<String> {
            v.and_then(Value::as_array)
                .map(|xs| {
                    xs.iter()
                        .map(|x| x.as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        let items = v.get("items").and_then(Value::as_array);
        let body = match v.get("type").and_then(Value::as_str)? {
            "choices" => {
                let options = strings(v.get("options"));
                let said = v.get("chosen").and_then(Value::as_str);
                let own = v.get("own") == Some(&Value::Bool(true));
                CardBody::Choices {
                    message: String::new(),
                    chosen: said
                        .filter(|_| !own)
                        .and_then(|t| options.iter().position(|o| o.trim() == t.trim())),
                    own: said.filter(|_| own).map(str::to_string),
                    options,
                    answered: v.get("answered").and_then(Value::as_i64),
                    sending: false,
                }
            }
            "checklist" => CardBody::Checklist(
                items?
                    .iter()
                    .map(|i| (s(i, "text"), i.get("done") == Some(&Value::Bool(true))))
                    .collect(),
            ),
            "sign_in" => CardBody::SignIn {
                server: s(v, "server"),
                signed: None,
                signing: false,
                passed: false,
                page: None,
                address: s(v, "address"),
                icon_svg: s(v, "icon_svg"),
            },
            "mcp_add" => CardBody::McpAdd {
                call: s(v, "call"),
                server: s(v, "server"),
                url: s(v, "url"),
                command: s(v, "command"),
                args: strings(v.get("args")),
                settings: v
                    .get("settings")
                    .and_then(Value::as_array)
                    .map(|xs| {
                        xs.iter()
                            .map(|x| McpSetting {
                                name: s(x, "name"),
                                value: s(x, "value"),
                                secret: s(x, "secret"),
                                have: x.get("have") == Some(&Value::Bool(true)),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                state: s(v, "state"),
                said: s(v, "said"),
                signed: false,
                signing: false,
                tools: strings(v.get("tools")),
                page: None,
                icon_svg: s(v, "icon_svg"),
            },
            "routine_off" => routine_off::body_of(v),
            "routine" => routine_card::body_of(v),
            "model_fallback" => model_fallback::body_of(v),
            "run_failed" => run_failed::body_of(v),
            "access" => access_card::body_of(v),
            "member_backup" => member_backup::body_of(v),
            "draft" => draft_card::body_of(v),
            "loom_bug" => bug_card::body_of(v),
            "spool_connect" => spool_card::body_of(v),
            "shop_install" => shop::install_of(v),
            "shop_publish" => shop::publish_of(v),
            "voice_setup" => CardBody::VoiceSetup(Box::new(voice::card_of(v, ""))),
            "secret_new" => vault::body_of(v),
            "secret_ask" => CardBody::SecretAsk {
                call: s(v, "call"),
                agent: s(v, "agent"),
                site: s(v, "site"),
                fields: v
                    .get("fields")
                    .and_then(Value::as_array)
                    .map(|xs| {
                        xs.iter()
                            .map(|x| Field {
                                label: s(x, "label"),
                                kind: s(x, "kind"),
                                masked: x.get("masked") == Some(&Value::Bool(true)),
                                save: s(x, "save"),
                                keep: !s(x, "save").is_empty(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                state: s(v, "state"),
                saved: strings(v.get("saved")),
                sending: false,
                error: String::new(),
            },
            "form" => {
                let fields: Vec<FormField> = v
                    .get("fields")
                    .and_then(Value::as_array)
                    .map(|xs| {
                        xs.iter()
                            .map(|x| FormField {
                                label: s(x, "label"),
                                kind: s(x, "kind"),
                                required: x.get("required") == Some(&Value::Bool(true)),
                                options: strings(x.get("options")),
                                placeholder: s(x, "placeholder"),
                                value: x.get("value").cloned().unwrap_or(Value::Null),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                CardBody::Form {
                    message: String::new(),
                    picks: fields.iter().map(|f| f.value.clone()).collect(),
                    fields,
                    answers: v.get("answers").filter(|a| a.is_object()).cloned(),
                    answered: v.get("answered").and_then(Value::as_i64),
                    sending: false,
                    error: String::new(),
                }
            }
            "facts" => CardBody::Facts(
                items?
                    .iter()
                    .map(|i| (s(i, "label"), s(i, "value")))
                    .collect(),
            ),
            "table" => CardBody::Table {
                columns: strings(v.get("columns")),
                rows: v
                    .get("rows")
                    .and_then(Value::as_array)
                    .map(|rs| rs.iter().map(|r| strings(Some(r))).collect())
                    .unwrap_or_default(),
            },
            "progress" => CardBody::Progress {
                label: s(v, "label"),
                value: v
                    .get("value")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0) as f32,
            },
            _ => return None,
        };
        Some(Card {
            id: s(v, "id"),
            title: s(v, "title"),
            body,
            badge: v.get("badge").and_then(Badge::of),
        })
    }
}

/// A file in a message, or one sent: its SHA-256, name, type and size.
#[derive(Clone, Debug, PartialEq)]
pub struct FileRef {
    pub file: String,
    pub name: String,
    pub mime: String,
    pub size: u64,
    /// A picture's width and height in pixels as it shows, as the instance read them from
    /// its header (protocol.md, "Files"); 0 where they aren't known, for any other file
    /// and a picture kept before pictures kept them.
    pub width: u32,
    pub height: u32,
    /// A page's pictures, as the instance had the agent's browser take them, in the
    /// light and in the dark (docs/agents-that-do-things.md, "Pages in the chat"): drawn where the page
    /// isn't running, and what its place in the message is sized by.
    pub picture: Option<PagePicture>,
    pub picture_dark: Option<PagePicture>,
}

/// A picture of a page: its file, the width and height of what's drawn in the page in
/// CSS pixels, which is the picture's size, and the width the page was laid out at, which
/// is more than the picture's for a page narrower than its place (design/page.js).
#[derive(Clone, Debug, PartialEq)]
pub struct PagePicture {
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub page_width: u32,
}

impl PagePicture {
    fn of(v: Option<&Value>) -> Option<PagePicture> {
        let v = v?;
        let file = s(v, "file");
        let n = |k: &str| {
            v.get(k)
                .and_then(Value::as_u64)
                .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32)
        };
        let (width, height) = (n("width"), n("height"));
        // One taken before it was said is as wide as the page was laid out.
        let page_width = n("page_width").max(width);
        (!file.is_empty() && width > 0 && height > 0).then_some(PagePicture {
            file,
            width,
            height,
            page_width,
        })
    }
}

/// How big an agent's page said it is (design/page.js), in CSS pixels: how tall it is,
/// the width it's laid out at, and how wide what's drawn in it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub tall: f32,
    pub laid: f32,
    pub wide: f32,
}

/// How tall a page's place in a message is before anything's known of it: a pixel, for
/// it to be in view and its web view made, which then says its size, so it isn't drawn
/// at a size it then leaves.
pub const PAGE_UNKNOWN: f32 = 1.0;

impl FileRef {
    fn of(v: &Value) -> FileRef {
        FileRef {
            file: s(v, "file"),
            name: s(v, "name"),
            mime: s(v, "mime"),
            size: v.get("size").and_then(Value::as_u64).unwrap_or(0),
            width: v
                .get("width")
                .and_then(Value::as_u64)
                .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32),
            height: v
                .get("height")
                .and_then(Value::as_u64)
                .map_or(0, |n| n.min(u64::from(u32::MAX)) as u32),
            picture: PagePicture::of(v.get("picture")),
            picture_dark: PagePicture::of(v.get("picture_dark")),
        }
    }

    /// A page's picture for the app's theme: the one in the dark when it's dark, or
    /// the other where there's only one.
    pub fn page_picture(&self, dark: bool) -> Option<&PagePicture> {
        let (first, second) = if dark {
            (&self.picture_dark, &self.picture)
        } else {
            (&self.picture, &self.picture_dark)
        };
        first.as_ref().or(second.as_ref())
    }

    /// How big a page's place in the message is, its page laid out `room` wide: as tall
    /// as all of the page, since it never scrolls, and as wide as what's drawn in it, at
    /// most `room` (LOO-481). That's as the page `said` once it ran at that width, or as
    /// its picture shows, which was laid out at the width the desktop usually gives it,
    /// and is drawn smaller in a narrower place.
    pub fn page_size(&self, room: f32, said: Option<PageSize>) -> (f32, f32) {
        if let Some(s) = said.filter(|s| s.tall > 0.0) {
            let wide = if (s.laid - room).abs() <= 1.0 {
                s.wide
            } else {
                room
            };
            return (wide.min(room).ceil(), s.tall.ceil());
        }
        let Some(p) = self.page_picture(false) else {
            return (room, PAGE_UNKNOWN);
        };
        let k = (room / p.page_width as f32).min(1.0);
        let wide = if p.width < p.page_width {
            p.width as f32 * k
        } else {
            room
        };
        (wide.min(room).ceil(), (p.height as f32 * k).ceil())
    }

    /// A picture's width and height, where the instance said them.
    pub fn shown_size(&self) -> Option<(u32, u32)> {
        (self.width > 0 && self.height > 0).then_some((self.width, self.height))
    }

    /// Whether the chat shows it as a picture.
    pub fn image(&self) -> bool {
        matches!(
            self.mime.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        )
    }

    /// Whether it's a video loom's player plays (docs/chat.md, "Videos"): an MP4, a MOV
    /// or an M4V, as a view's `<video>` takes. A WebM is a file.
    pub fn video_type(&self) -> bool {
        matches!(
            self.mime.as_str(),
            "video/mp4" | "video/quicktime" | "video/x-m4v"
        )
    }

    /// Whether the chat shows it with loom's player: a video, where the app has the
    /// system's decoder for its pictures (`weft::video`). On Linux it's a file, which
    /// opens in the person's own player.
    pub fn video(&self) -> bool {
        self.video_type() && crate::weft::video::DECODES
    }

    /// The name a video is fetched by: its own, with the end its type says where it has
    /// none of the three, since the system's decoder goes by it.
    pub fn video_name(&self) -> String {
        let low = self.name.to_ascii_lowercase();
        if [".mp4", ".mov", ".m4v"].iter().any(|e| low.ends_with(e)) {
            return self.name.clone();
        }
        let end = match self.mime.as_str() {
            "video/quicktime" => "mov",
            "video/x-m4v" => "m4v",
            _ => "mp4",
        };
        format!("{}.{end}", self.name)
    }

    /// The Weft view `id` a video in the chat is drawn as: one `<video>` (`media` in
    /// docs/weft-ir.md), with loom's own player and its bar, its corners a picture's,
    /// its picture's shape the instance said, or 16:9.
    /// It plays once it's pressed, muted until its volume is (docs/weft-spec.md, "Audio
    /// and video").
    pub fn video_view(&self, id: &str) -> Option<crate::weft::View> {
        let r = crate::tokens::radius::BUBBLE;
        let mut node = json!({
            "t": "media",
            "id": "video",
            "kind": "video",
            "file": self.file,
            "name": self.video_name(),
            "s": {"r": [r, r, r, r]},
        });
        if let Some((w, h)) = self.shown_size() {
            node["aspect"] = (f64::from(w) / f64::from(h)).into();
        }
        crate::weft::View::of(&json!({"id": id, "v": 2, "tree": node}))
    }

    /// Whether it's a page, as an agent's html_render makes: the chat opens it beside
    /// itself, walled off, not in a browser.
    pub fn page(&self) -> bool {
        self.mime.split(';').next().map(str::trim) == Some("text/html")
    }

    /// What a page is called: its name without ".html".
    pub fn title(&self) -> String {
        let t = self.name.strip_suffix(".html").unwrap_or(&self.name);
        if t.is_empty() {
            "Page".into()
        } else {
            t.to_string()
        }
    }
}

/// The id of the view a video sent in a message is drawn as, by its file: what its
/// player and its sound go by, with the message's id (`weft::audio::key`).
pub fn video_view_id(file: &str) -> String {
    format!("video-{file}")
}

/// A file picked to go with the next message.
#[derive(Clone, Debug)]
pub struct Attachment {
    pub id: String,
    pub name: String,
    /// Where it is on this computer, which a picture's thumbnail is drawn from.
    pub path: String,
    /// Once it's up.
    pub file: Option<FileRef>,
    pub error: Option<String>,
}

impl Attachment {
    /// A picture, by its name, which the composer shows as a thumbnail.
    pub fn image(&self) -> bool {
        let name = self.name.to_ascii_lowercase();
        [".png", ".jpg", ".jpeg", ".gif", ".webp"]
            .iter()
            .any(|e| name.ends_with(e))
    }
}

/// How a file's name reads in a message's words, where it was attached: `[image.png]`.
pub fn file_mark(name: &str) -> String {
    format!("[{name}]")
}

/// A name for a pasted file that no attachment waiting has yet: `image.png`, then
/// `image 2.png`, so each reads as itself in the message.
pub fn free_name(stem: &str, ext: &str, attachments: &[Attachment]) -> String {
    let taken = |n: &str| attachments.iter().any(|a| a.name == n);
    let mut name = format!("{stem}.{ext}");
    let mut k = 2;
    while taken(&name) {
        name = format!("{stem} {k}.{ext}");
        k += 1;
    }
    name
}

/// A person's words with each of the message's files marked where it was attached
/// (`file_mark`) made a link to it, `loom-file:` and its SHA-256, which the chat opens.
/// A name that can't be a link's words is left as it is.
pub fn link_files(text: &str, files: &[FileRef]) -> String {
    let mut out = text.to_string();
    for f in files {
        if f.name.is_empty() || f.name.contains([']', '[', '`', '\n']) {
            continue;
        }
        let mark = file_mark(&f.name);
        out = out.replacen(&mark, &format!("{mark}(loom-file:{})", f.file), 1);
    }
    out
}

/// A person's message's files as they're drawn, above its words: each on its own, and
/// two or more pictures as one stack, wherever they were among the others.
pub fn file_parts(m: &Message) -> Vec<Part> {
    let files: Vec<usize> = (0..m.blocks.len())
        .filter(|&i| m.blocks[i].file.is_some())
        .collect();
    let (pictures, others): (Vec<usize>, Vec<usize>) = files
        .iter()
        .partition(|&&i| m.blocks[i].file.as_ref().is_some_and(FileRef::image));
    let mut out = lay_out(m, &pictures);
    out.extend(others.into_iter().map(Part::Block));
    out
}

/// A person's words without the marks (`file_mark`) of the pictures in a stack where
/// they only list them: two or more standing together with nothing but spaces between,
/// or one alone on its line. The stack shows those pictures, and the viewer their
/// names. A mark among other words is part of what was said, and stays.
pub fn unmark_stacked(text: &str, stacked: &[FileRef]) -> String {
    let mut left: Vec<String> = stacked
        .iter()
        .filter(|f| !f.name.is_empty())
        .map(|f| file_mark(&f.name))
        .collect();
    if left.is_empty() {
        return text.to_string();
    }
    let mut lines: Vec<String> = Vec::new();
    for line in text.split('\n') {
        // The stacked pictures' marks on this line, each picture's first, in order.
        let mut marks: Vec<(usize, usize)> = Vec::new();
        let mut from = 0;
        while let Some(open) = line[from..].find('[') {
            let at = from + open;
            match left
                .iter()
                .position(|mark| line[at..].starts_with(mark.as_str()))
            {
                Some(k) => {
                    let end = at + left.remove(k).len();
                    marks.push((at, end));
                    from = end;
                }
                None => from = at + 1,
            }
        }
        // Marks with only spaces between them stand together.
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for (start, end) in marks {
            match runs.last_mut() {
                Some(run) if line[run.1..start].trim().is_empty() => {
                    run.1 = end;
                    run.2 += 1;
                }
                _ => runs.push((start, end, 1)),
            }
        }
        let mut out = String::new();
        let mut at = 0;
        for (start, end, count) in runs {
            let alone = line[..start].trim().is_empty() && line[end..].trim().is_empty();
            if count >= 2 || alone {
                out.push_str(&line[at..start]);
                let rest = &line[end..];
                at = end + (rest.len() - rest.trim_start().len());
            }
        }
        if at == 0 {
            lines.push(line.to_string());
            continue;
        }
        out.push_str(&line[at..]);
        // A line that was only marks goes with them.
        if !out.trim().is_empty() {
            lines.push(out.trim_end().to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

/// A message search found.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub agent: String,
    /// Where it is: its conversation and the message.
    pub conversation: String,
    pub message: String,
    /// The words around the match, and where in them the matched words are.
    pub snippet: String,
    pub marks: Vec<std::ops::Range<usize>>,
    pub person: bool,
    pub at: i64,
}

/// Finding in the open chat (docs/chat.md, "Finding in a chat").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Find {
    /// What's typed in the find box.
    pub query: String,
    /// Each match in the chat, in its order: its message, the piece of the message's
    /// words it's in (`find_pieces`), and which match in that piece it is.
    pub matches: Vec<Found>,
    /// The match it's on.
    pub at: usize,
    /// The search for `query` is on its way.
    pub asking: bool,
    id: String,
}

/// One match of a find in the chat.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Found {
    pub message: String,
    pub piece: usize,
    pub nth: usize,
}

/// The pieces of a message's words that finding marks, as the chat draws them: the
/// person's words as one, by 0, and each bubble of a reply's answer by its block.
pub fn find_pieces(m: &Message, tools: &Tools) -> Vec<(usize, String)> {
    if m.role == "person" {
        let text = m
            .blocks
            .iter()
            .filter(|b| b.kind == "text")
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        return vec![(0, spoken(&text))];
    }
    let shows = Shows {
        tools: false,
        thoughts: false,
    };
    parts(m, tools, shows)
        .iter()
        .flat_map(|part| part.words(m))
        .map(|i| (i, spoken(&m.blocks[i].text)))
        .collect()
}

/// Where `query` comes in `text`, as a browser's find has it: the whole of it, any case,
/// each place on from the end of the last.
pub fn find_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let want: Vec<char> = query.trim().chars().flat_map(char::to_lowercase).collect();
    if want.is_empty() {
        return Vec::new();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        // Compared a character at a time, lowercased, so the ranges are the text's own.
        let mut k = 0;
        let mut j = i;
        while j < chars.len() && k < want.len() {
            let lower: Vec<char> = chars[j].1.to_lowercase().collect();
            if want.len() - k < lower.len() || want[k..k + lower.len()] != lower[..] {
                break;
            }
            k += lower.len();
            j += 1;
        }
        if k == want.len() {
            let end = chars.get(j).map_or(text.len(), |c| c.0);
            out.push(chars[i].0..end);
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

/// A snippet without the instance's marks (U+0002 before a matched word, U+0003 after),
/// and the byte ranges of the matched words in what's left.
pub fn unmark(snippet: &str) -> (String, Vec<std::ops::Range<usize>>) {
    let mut out = String::new();
    let mut marks = Vec::new();
    let mut start = None;
    for c in snippet.chars() {
        match c {
            '\u{2}' => start = Some(out.len()),
            '\u{3}' => {
                if let Some(s) = start.take() {
                    marks.push(s..out.len());
                }
            }
            '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    (out, marks)
}

/// What a person typed, for the Markdown view to show as they typed it: each `<` outside
/// code is escaped, so HTML shows as its tags instead of being dropped. Fenced code blocks
/// and code spans keep their text, since Markdown shows those as they are already.
pub fn literal_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // The open fence's character and length, inside a fenced code block.
    let mut fence: Option<(char, usize)> = None;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start_matches(' ');
        let indented = line.len() - trimmed.len() >= 4;
        let marker = trimmed.chars().next().filter(|c| *c == '`' || *c == '~');
        let run = marker.map_or(0, |m| trimmed.chars().take_while(|c| *c == m).count());
        if let Some((m, n)) = fence {
            out.push_str(line);
            if !indented && marker == Some(m) && run >= n && trimmed[run..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(m) = marker.filter(|_| !indented && run >= 3) {
            fence = Some((m, run));
            out.push_str(line);
            continue;
        }
        escape_tags(line, &mut out);
    }
    out
}

/// One line of `literal_html` outside a fence: `<` escaped, but not in a code span or after
/// a backslash.
fn escape_tags(line: &str, out: &mut String) {
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        match c {
            '\\' => {
                // An escape the person wrote stays theirs, with what it escapes.
                let n = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
                out.push_str(&rest[..n]);
                rest = &rest[n..];
            }
            '`' => {
                let n = rest.chars().take_while(|c| *c == '`').count();
                // A code span runs to the next run of exactly as many backticks.
                let mut end = None;
                let mut at = n;
                while let Some(found) = rest[at..].find('`') {
                    let start = at + found;
                    let len = rest[start..].chars().take_while(|c| *c == '`').count();
                    if len == n {
                        end = Some(start + len);
                        break;
                    }
                    at = start + len;
                }
                let n = end.unwrap_or(n);
                out.push_str(&rest[..n]);
                rest = &rest[n..];
            }
            '<' => {
                out.push_str("\\<");
                rest = &rest[1..];
            }
            c => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
}

/// A folder's path as the person reads it, their home as `~`, where the instance runs
/// on this computer.
pub fn home_shown(path: &str) -> String {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_default();
    shown_under(path, &home)
}

fn shown_under(path: &str, home: &str) -> String {
    let home = home.trim_end_matches(['/', '\\']);
    match path.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(['/', '\\'])) => {
            format!("~{rest}")
        }
        _ => path.to_string(),
    }
}

#[cfg(test)]
mod home_tests {
    use super::shown_under;

    #[test]
    fn a_folder_under_home_reads_with_a_tilde() {
        assert_eq!(
            shown_under("/home/ann/Documents/Invoices", "/home/ann/"),
            "~/Documents/Invoices"
        );
        assert_eq!(shown_under("/home/anna/x", "/home/ann"), "/home/anna/x");
        assert_eq!(
            shown_under("C:\\Users\\Ann\\Documents", "C:\\Users\\Ann"),
            "~\\Documents"
        );
        assert_eq!(shown_under("/srv/files", ""), "/srv/files");
    }
}

/// A size as people read it.
pub fn size_of(bytes: u64) -> String {
    match bytes {
        b if b < 1000 => format!("{b} B"),
        b if b < 1_000_000 => format!("{:.0} KB", b as f64 / 1000.0),
        b => format!("{:.1} MB", b as f64 / 1_000_000.0),
    }
}

/// How many of a chat's newest messages it shows, and how many more it reaches back for
/// as the person scrolls up or a quote jumps, a page at a time (the core gives 2,000 at
/// most).
const MESSAGES_PAGE: usize = 200;
const MESSAGES_FURTHEST: usize = 1800;

/// How many pins the Pinned popover asks for at a time.
const PINS_PAGE: usize = 30;

/// A pinned message, with when it was pinned.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub message: Message,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: String,
    pub role: String,
    pub at: i64,
    pub blocks: Vec<Block>,
    /// Still being written, from deltas.
    pub live: bool,
    /// Written here and waiting in the outbox.
    pub queued: bool,
    /// How it came to the open chat, for whether a long one is cut (`Model::shown`).
    pub came: Came,
    /// For a message another agent sent with message_agent, that agent's name.
    pub from_agent: Option<String>,
    /// For what a routine's agent posted with routine_post, the routine's id, and its
    /// name: as it was when posted, or as it is now (`Model::shown`).
    pub routine: String,
    pub routine_name: String,
    /// Deleted (docs/chat.md, "Deleting a message"): a mark in its place, with no blocks.
    pub deleted: bool,
    /// Pinned in its conversation.
    pub pinned: bool,
    /// The emoji on it, in the order they came (docs/chat.md, "Reactions").
    pub reactions: Vec<Reaction>,
    /// Files the reply names that are in its agent's folder, shown as chips.
    pub mentions: Vec<Mention>,
    /// The Sources list the instance took off the end of a reply's words, shown on a tab
    /// under its bubble.
    pub sources: Vec<Source>,
    /// The pages it links to that the instance has looked up, by address.
    pub links: HashMap<String, Link>,
    /// The Acta cards it names that the instance has looked up, by id. Shared, so a
    /// message stays small.
    pub cards: std::sync::Arc<HashMap<String, ActaCard>>,
    /// The T3 threads it names or its agent's T3 tool calls started, as the instance
    /// looked them up, in the order its words link them (docs/integrations.md, "T3 threads").
    pub threads: std::sync::Arc<Vec<t3::ThreadCard>>,
    /// How an agent's turn ended (`done`, `cancelled`, `failed` or `limit`), or empty
    /// when the message doesn't say: a person's, one still being written, or one kept
    /// before messages said.
    pub status: String,
    /// For a person's message that replies to another, what it replies to.
    pub reply: Option<ReplyTo>,
    /// For a reply in a group chat, its agent and how it came to it.
    pub routed: Option<Routed>,
    /// For an agent's reply, the notes and fixes its agent kept or proposed from it,
    /// oldest first (docs/agents-that-do-things.md, "Sharing and learning").
    pub learned: Vec<Learned>,
    /// For a person's message, whether it's their answer to a card or a view in the reply
    /// before it, which that card shows in place of a bubble (docs/agents-that-do-things.md, "An answer stays
    /// on its card").
    pub answers: bool,
    /// For the person's message asked from a chat app, where (protocol.md, "Chat apps").
    pub via: Option<chat::Via>,
    /// For a reply that went back to the chat app it was asked from, where.
    pub sent_to: Option<chat::Via>,
    /// For someone else's message from a chat app, in a thread of the agent's, who wrote
    /// it (`chat::outside_of`).
    pub outside: Option<chat::Who>,
}

/// A note or a fix to a skill that an agent kept or proposed from a reply, as the reply
/// has it under it (protocol.md, "Messages and streaming").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Learned {
    pub id: String,
    pub agent: String,
    /// `note` or `fix`.
    pub kind: String,
    /// waiting, kept, dropped or undone.
    pub status: String,
    /// Who decided: a device, or `auto` for the permission mode.
    pub by: String,
    /// Put off on the card, to wait on the Proposals page.
    pub later: bool,
    pub why: String,
    /// A note's words, and whether every agent reads it.
    pub text: String,
    pub shared: bool,
    /// A fix's skill, as fixed, the step it failed at and why, and its change.
    pub name: String,
    pub body: String,
    pub failed_step: String,
    pub failed_why: String,
    pub lines: Vec<ChangeLine>,
}

/// A line of a fix's change: `-` removed, `+` added, ` ` around them, `…` left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChangeLine {
    pub op: String,
    pub text: String,
}

/// What the agent kept or proposed from a reply (`Message::learned_view`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LearnedView {
    /// Notes available from the message menu, including ones since forgotten.
    pub notes: Vec<Learned>,
    /// Each fix kept, or undone since, with its line: "Fixed the skill …".
    pub fixes: Vec<(Learned, String)>,
    /// Each fix that waits for the person, on a card of its own.
    pub fix_asks: Vec<Learned>,
    /// How many were put off, and wait on the Proposals page.
    pub later: usize,
}

impl Learned {
    fn of(v: &Value) -> Learned {
        let note = v.get("note").cloned().unwrap_or(Value::Null);
        let fix = v.get("fix").cloned().unwrap_or(Value::Null);
        let failed = fix.get("failed").cloned().unwrap_or(Value::Null);
        Learned {
            id: s(v, "id"),
            agent: s(v, "agent"),
            kind: s(v, "kind"),
            status: s(v, "status"),
            by: s(v, "by"),
            later: v.get("later").and_then(Value::as_bool).unwrap_or(false),
            why: s(v, "why"),
            text: s(&note, "text"),
            shared: note.get("shared").and_then(Value::as_bool).unwrap_or(false),
            name: s(&fix, "name"),
            body: s(&fix, "body"),
            failed_step: s(&failed, "step"),
            failed_why: s(&failed, "why"),
            lines: fix
                .get("lines")
                .and_then(Value::as_array)
                .map(|ls| {
                    ls.iter()
                        .map(|l| ChangeLine {
                            op: s(l, "op"),
                            text: s(l, "text"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Who a note is for, as its card says it: the agent, or every agent.
    pub fn for_whom(&self, agent_name: &str) -> String {
        if self.shared {
            "For all agents".into()
        } else {
            format!("For {agent_name}")
        }
    }

    /// Why a fix's skill failed, in a line: the step, and what went wrong there.
    pub fn failed_line(&self) -> String {
        failed_line(&self.failed_step, &self.failed_why)
    }

    /// The proposal it is, for the Proposals page to open and change.
    pub fn proposal(&self) -> Proposal {
        Proposal {
            id: self.id.clone(),
            agent: self.agent.clone(),
            kind: self.kind.clone(),
            name: self.name.clone(),
            body: self.body.clone(),
            text: self.text.clone(),
            shared: self.shared,
            why: self.why.clone(),
            failed_step: self.failed_step.clone(),
            failed_why: self.failed_why.clone(),
            lines: self.lines.clone(),
            ..Proposal::default()
        }
    }
}

fn learned_of(m: &Value) -> Vec<Learned> {
    m.get("learned")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(Learned::of)
                .filter(|l| !l.id.is_empty() && (l.kind == "note" || l.kind == "fix"))
                .collect()
        })
        .unwrap_or_default()
}

/// What a person's message replies to (docs/chat.md, "Replying to a message"), as the
/// instance keeps it with the message: the message, who said it, and what's quoted.
/// While a reply is written, the same, as the composer's bar shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReplyTo {
    pub message: String,
    /// `agent` or `person`.
    pub role: String,
    /// The agent that said it, for an agent's.
    pub agent: String,
    /// The device or the agent that sent it, for a person's.
    pub from: String,
    /// The part selected, or the message's words.
    pub text: String,
    /// Only a part of it, selected.
    pub part: bool,
    /// Asking about that part.
    pub ask: bool,
    /// Its files, for the whole message.
    pub files: Vec<FileRef>,
    /// The original was deleted since: who said it is kept, and its words are gone.
    pub deleted: bool,
}

impl ReplyTo {
    /// The `reply` of a message, or of a message waiting to go.
    pub fn of(m: &Value) -> Option<ReplyTo> {
        let r = m.get("reply")?;
        let message = s(r, "message");
        if message.is_empty() {
            return None;
        }
        Some(ReplyTo {
            message,
            role: s(r, "role"),
            agent: s(r, "agent"),
            from: s(r, "from"),
            text: s(r, "text"),
            part: r.get("part").and_then(Value::as_bool).unwrap_or(false),
            ask: r.get("ask").and_then(Value::as_bool).unwrap_or(false),
            deleted: r.get("deleted").and_then(Value::as_bool).unwrap_or(false),
            files: r
                .get("files")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(FileRef::of).collect())
                .unwrap_or_default(),
        })
    }

    /// Starts a reply to `m`, in `agent`'s chat: to a part of it, `quote`, when one was
    /// selected, asking about it with `ask`. Its words are a reply's answer, its last
    /// words as `parts` has them, or a person's whole message, as the instance keeps them.
    pub fn to(m: &Message, agent: &str, quote: Option<&str>, ask: bool) -> ReplyTo {
        let quote = quote.map(str::trim).filter(|q| !q.is_empty());
        let words: Vec<&str> = m
            .blocks
            .iter()
            .filter(|b| b.kind == "text" && b.parent.is_none() && !b.text.trim().is_empty())
            .map(|b| b.text.trim())
            .collect();
        let text = match quote {
            Some(q) => q.to_string(),
            None if m.role == "agent" => words.last().copied().unwrap_or_default().to_string(),
            None => words.join("\n"),
        };
        ReplyTo {
            message: m.id.clone(),
            role: m.role.clone(),
            agent: if m.role == "agent" {
                agent.to_string()
            } else {
                String::new()
            },
            from: String::new(),
            text,
            part: quote.is_some(),
            ask: ask && quote.is_some(),
            deleted: false,
            files: if quote.is_some() {
                Vec::new()
            } else {
                m.blocks.iter().filter_map(|b| b.file.clone()).collect()
            },
        }
    }

    /// What a quote shows of its words: its first line with something in it, links and
    /// mentions as their words.
    pub fn line(&self) -> String {
        spoken(&crate::emoji::as_names(&self.text))
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or_default()
            .to_string()
    }
}

/// A person's answer on its way to a choices card or a view (`send`'s `answer`): the
/// reply it's in, the card or the view, the words, and whether they typed them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answering {
    pub message: String,
    pub card: String,
    pub view: String,
    pub text: String,
    pub typed: bool,
}

impl Answering {
    /// The answer a send or a `core.queued` frame carries.
    fn of(f: &Value) -> Option<Answering> {
        let a = f.get("answer").filter(|a| a.is_object())?;
        Some(Answering {
            message: s(a, "message"),
            card: s(a, "card"),
            view: s(a, "view"),
            text: s(f, "text"),
            typed: false,
        })
    }
}

/// How a form card in a reply stands, as its card draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormStands {
    /// Its fields and Send, while its questions answer (`Message::takes_answers`).
    Open,
    /// Its reply is still being written: it answers once that's finished, so it waits
    /// rather than reading as passed by (`Message::answers_later`).
    Waiting,
    Sent,
    /// The chat went on without it.
    NotSent,
}

impl FormStands {
    /// How a form stands: whether it's `answered`, whether its reply `takes` answers now,
    /// and whether it will `later`, once the reply is finished.
    pub fn of(answered: bool, takes: bool, later: bool) -> Self {
        match (answered, takes, later) {
            (true, _, _) => Self::Sent,
            (false, true, _) => Self::Open,
            (false, false, true) => Self::Waiting,
            (false, false, false) => Self::NotSent,
        }
    }
}

impl Message {
    /// Who wrote it when it's someone else's from a chat app, which sits on the left with
    /// their avatar and name, as a group chat's member's would; None for the person's own,
    /// which sit on the right, and for an agent's.
    pub fn theirs(&self) -> Option<&chat::Who> {
        self.outside.as_ref().filter(|_| self.role == "person")
    }

    /// Whether its questions (choices and forms) answer now, and their keys pick: it's the
    /// chat's newest message (`newest`), and it's finished, so the person has read it all
    /// before answering.
    pub fn takes_answers(&self, newest: bool) -> bool {
        newest && !self.live
    }

    /// Whether its questions will answer once it's finished: it's the chat's newest
    /// message, still being written. A form placed `here` shows then, waiting.
    pub fn answers_later(&self, newest: bool) -> bool {
        newest && self.live
    }

    /// Whether one of its cards waits for the person, so its thread moves: choices, or a
    /// form not sent, while it takes answers (`takes_answers`), a sign-in not done while
    /// the chat hasn't gone on, an access card that's asking, or an MCP server an agent
    /// proposed that's asking, being added or wants a sign-in.
    pub fn card_waits(&self, newest: bool) -> bool {
        // A T3 thread still going: its strand moves and its time counts.
        self.threads.iter().any(t3::ThreadCard::moving)
            || self
                .blocks
                .iter()
                .any(|b| match b.card.as_ref().map(|c| &c.body) {
                    Some(c @ CardBody::Choices { .. }) => {
                        !c.choice_answered() && self.takes_answers(newest)
                    }
                    Some(CardBody::Form { answers, .. }) => {
                        answers.is_none() && self.takes_answers(newest)
                    }
                    Some(CardBody::SignIn { signed, passed, .. }) => signed.is_none() && !passed,
                    Some(CardBody::VoiceSetup(c)) => c.asking,
                    Some(CardBody::Access(a)) => a.live(),
                    Some(CardBody::ShopInstall(c)) => {
                        matches!(c.state.as_str(), "asking" | "installing")
                    }
                    Some(CardBody::ShopPublish(c)) => {
                        matches!(c.state.as_str(), "asking" | "publishing")
                    }
                    Some(CardBody::McpAdd { state, .. })
                    | Some(CardBody::SpoolConnect { state, .. }) => {
                        matches!(
                            state.as_str(),
                            "asking" | "adding" | "connecting" | "sign_in"
                        )
                    }
                    _ => false,
                })
    }

    /// A turn that didn't end by itself: stopped, failed, or out of tokens. Such a reply
    /// keeps everything it had in view, since there's no answer to fold its steps under.
    pub fn cut_short(&self) -> bool {
        !self.live && matches!(self.status.as_str(), "cancelled" | "failed" | "limit")
    }

    /// The line over a routine's post that says which routine it's from, or none for
    /// any other message.
    pub fn routine_line(&self) -> Option<String> {
        if self.routine.is_empty() {
            return None;
        }
        Some(if self.routine_name.trim().is_empty() {
            "From a routine".into()
        } else {
            format!("From the routine {}", self.routine_name.trim())
        })
    }

    /// A finished reply of an agent's with nothing to show: no words, thoughts, tool
    /// calls, plan, files or cards, and nothing it names or pins. A deleted one isn't:
    /// its mark stays where it was.
    pub fn is_empty_reply(&self) -> bool {
        self.role == "agent"
            && !self.deleted
            && !self.live
            && !self.pinned
            && self.mentions.is_empty()
            && self.sources.is_empty()
            && self
                .blocks
                .iter()
                .all(|b| matches!(b.kind.as_str(), "text" | "thought") && b.text.trim().is_empty())
    }
}

/// A file a reply names, as `notes/hours.md`, in its agent's folder or the shared one.
#[derive(Clone, Debug, PartialEq)]
pub struct Mention {
    pub agent: String,
    /// As the reply wrote it.
    pub path: String,
    pub name: String,
    pub size: u64,
    /// For a picture, its thumbnail, kept as the person's file, once the instance has
    /// made it: the reply shows the picture (docs/chat.md, "Mentions").
    pub thumb: Option<String>,
}

impl Mention {
    /// Its type, as the chip shows it: "MD" for hours.md.
    pub fn kind(&self) -> String {
        self.name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_uppercase())
            .unwrap_or_default()
    }

    /// Its thumbnail as a picture in the chat draws it, a file like any other.
    pub fn picture(&self) -> Option<FileRef> {
        Some(FileRef {
            file: self.thumb.clone()?,
            name: self.name.clone(),
            mime: "image/jpeg".into(),
            size: self.size,
            // Not known from a mention: the viewer goes by the thumbnail's shape.
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        })
    }
}

/// One of a reply's sources (docs/chat.md, "Links and sources").
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub url: String,
    /// As the reply wrote it, maybe empty.
    pub title: String,
    pub site: String,
}

/// A page a message links to, as the instance looked it up.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Link {
    /// The page's own, maybe empty.
    pub title: String,
    pub site: String,
    /// Its site's icon, a file to fetch.
    pub icon: Option<String>,
    /// Its preview picture (its `og:image`), a file to fetch: only for a page pasted in
    /// the composer.
    pub image: Option<String>,
}

impl Message {
    /// A source as the tab and its list show it: the title the reply gave, or else the
    /// page's own, or else its site; and the site's icon, if the instance found one.
    pub fn source_shown(&self, s: &Source) -> (String, String, Option<String>) {
        let link = self.links.get(&s.url);
        let title = [
            s.title.trim(),
            link.map(|l| l.title.trim()).unwrap_or(""),
            s.site.as_str(),
        ]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or(s.url.as_str())
        .to_string();
        (title, s.site.clone(), link.and_then(|l| l.icon.clone()))
    }

    /// What it shows under it of the notes and fixes its agent kept or proposed (docs/agents-that-do-things.md,
    /// "Sharing and learning"). One dropped shows nothing.
    pub fn learned_view(&self) -> LearnedView {
        let mut v = LearnedView::default();
        for l in &self.learned {
            let done = l.status == "kept" || l.status == "undone";
            match (l.kind.as_str(), done, l.status == "waiting") {
                ("note", true, _) => v.notes.push(l.clone()),
                ("fix", true, _) => {
                    let line = if l.status == "undone" {
                        format!("Undid the fix to the skill {}", l.name)
                    } else {
                        format!("Fixed the skill {}", l.name)
                    };
                    v.fixes.push((l.clone(), line));
                }
                (_, _, true) if l.later => v.later += 1,
                ("fix", _, true) => v.fix_asks.push(l.clone()),
                _ => {}
            }
        }
        v
    }

    /// The site icons and preview pictures its sources and links need.
    pub fn link_icons(&self) -> impl Iterator<Item = &String> {
        self.links
            .values()
            .flat_map(|l| l.icon.iter().chain(l.image.iter()))
    }
}

fn sources_of(m: &Value) -> Vec<Source> {
    m.get("sources")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|v| Source {
                    url: s(v, "url"),
                    title: s(v, "title"),
                    site: s(v, "site"),
                })
                .filter(|s| !s.url.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn links_of(m: &Value) -> HashMap<String, Link> {
    m.get("links")
        .and_then(Value::as_object)
        .map(|o| o.iter().map(|(url, v)| (url.clone(), link_of(v))).collect())
        .unwrap_or_default()
}

/// A page as the instance looked it up: `{title, site, icon?, image?}`.
fn link_of(v: &Value) -> Link {
    let file = |key: &str| Some(s(v, key)).filter(|f| !f.is_empty());
    Link {
        title: s(v, "title"),
        site: s(v, "site"),
        icon: file("icon"),
        image: file("image"),
    }
}

/// A link pasted in the composer, as it's looked up (`Model::preview_link`).
#[derive(Clone, Debug, PartialEq)]
pub enum Preview {
    Loading,
    Ready(Link),
    /// It couldn't be looked up: it shows as its site.
    Failed,
}

/// How long the code, Markdown link or `<…>` at the start of `s` is, which a bare
/// address isn't looked for in.
fn skipped_span(s: &str) -> Option<usize> {
    if let Some(after) = s.strip_prefix('`') {
        return Some(after.find('`').map_or(s.len(), |e| e + 2));
    }
    if s.starts_with('[') {
        return md_link(s).map(|(len, _, _)| len);
    }
    if s.starts_with("<http://") || s.starts_with("<https://") {
        return s.find('>').map(|e| e + 1);
    }
    None
}

/// Whether `c` ends an address in a message's words, as server/links.calx's `url_end`
/// says: a space, `<`, `>`, `"`, a backtick or a backslash. A backslash after an address
/// is an escape, as `\"` in a JSON string, and a link written with it would never close
/// (LOO-598).
fn ends_address(c: char) -> bool {
    c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`' | '\\')
}

/// The bare address at the start of `s`, without what usually ends a sentence after
/// it, or None.
fn bare_link(s: &str) -> Option<&str> {
    if !(s.starts_with("https://") || s.starts_with("http://")) {
        return None;
    }
    let end = s.find(ends_address).unwrap_or(s.len());
    let url = s[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'']);
    Some(if url.len() > "https://".len() {
        url
    } else {
        &s[..end]
    })
}

/// What the person wrote with each bare address as plain text, `<https://…>`, so it
/// shows as written in the chat (docs/chat.md, "Links in the composer"): only a link pasted
/// as a preview goes bare. Code, Markdown links and `<…>` stay as they are.
pub fn plain_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    let mut fenced = false;
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            out.push_str(line);
            continue;
        }
        if fenced {
            out.push_str(line);
            continue;
        }
        let mut rest = line;
        while let Some(c) = rest.chars().next() {
            if let Some(len) = skipped_span(rest) {
                out.push_str(&rest[..len]);
                rest = &rest[len..];
                continue;
            }
            if let Some(url) = bare_link(rest) {
                out.push('<');
                out.push_str(url);
                out.push('>');
                rest = &rest[url.len()..];
                continue;
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The site an address is on, as it's shown: its host without `www.`.
pub fn site_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let host = host.split(':').next().unwrap_or(host);
    host.strip_prefix("www.").unwrap_or(host).to_lowercase()
}

/// A file's name cut in the middle to at most `most` characters, keeping its start
/// and its end with its type: `__ayanami_rei_neon_gen…6102b.jpg`.
pub fn middle_cut(name: &str, most: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= most || most < 5 {
        return name.to_string();
    }
    // Its type, and a few characters before it, stay whole.
    let ext = name
        .rfind('.')
        .map(|at| name[at..].chars().count())
        .filter(|&n| n > 1 && n <= 8)
        .unwrap_or(0);
    let tail = (ext + 5).min(most / 2);
    let head = most - 1 - tail;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{}…{}", start.trim_end(), end.trim_start())
}

/// How long a file's name is shown in a pill, in characters (`middle_cut`).
pub const PILL_NAME: usize = 28;

// --- What the composer holds (docs/chat.md, "Mentions" and "Links in the composer") ---

/// An attached file as the composer holds it, an inline token: its id and its text,
/// the file's whole name.
pub fn attach_token(a: &Attachment) -> (String, String) {
    (format!("{ATTACH}{}", a.id), a.name.clone())
}

/// A link pasted as a preview, as the composer holds it: its id and its text, the
/// address.
pub fn link_token(url: &str) -> (String, String) {
    (format!("{LINK}{url}"), url.to_string())
}

/// How the id of an attached file's token starts, then the attachment's id.
pub const ATTACH: &str = "loom-attach:";
/// How the id of a link preview's token starts, then its address.
pub const LINK: &str = "loom-link:";
/// How the id of an emoji's token starts, then the emoji: the character, or the person's
/// own token (docs/chat.md, "Emoji").
pub const EMOJI: &str = "loom:emoji/";

/// The address a whole paste is, when it's one http or https address and nothing
/// else: what a paste turns into a preview.
pub fn pasted_link(text: &str) -> Option<&str> {
    let t = text.trim();
    let url = bare_link(t)?;
    (url.len() == t.len() && !t.contains(char::is_whitespace)).then_some(url)
}

/// What a message's words need to show their links and mentions (`with_link_icons`).
pub struct Inline<'a> {
    /// The pages it links to that the instance has looked up.
    pub links: &'a HashMap<String, Link>,
    /// The Acta cards it names that the instance has looked up, by id.
    pub cards: &'a HashMap<String, ActaCard>,
    /// Where a fetched thumbnail is, by its file: a site's icon, or a picture's.
    pub icon_src: &'a dyn Fn(&str) -> Option<String>,
    /// For an agent it mentions, by id: its name's colour, as #rrggbb, and where its
    /// thread's picture is. None for one that's gone.
    pub agent: &'a dyn Fn(&str) -> Option<(String, String)>,
    /// Where the icon for a file of this name is.
    pub file_icon: &'a dyn Fn(&str) -> String,
    /// For a picture it mentions, by its `loom:file/` link, where its tiny copy is, drawn
    /// in place of the icon.
    pub file_thumb: &'a dyn Fn(&str) -> Option<String>,
    /// For a picture sent with it, by its file, where its tiny copy is: a square of its
    /// middle, so a tall or a wide picture fills its box as an icon does.
    pub picture: &'a dyn Fn(&str) -> Option<String>,
}

/// A message's words with its links and mentions as the chat shows them (docs/chat.md,
/// "Links and sources" and "Mentions"), as Markdown the view draws:
/// - a looked-up link with its site's icon before it, and a bare address as its
///   page's title;
/// - an agent it mentions as its thread and its name in its colour, a little
///   weathered;
/// - a file it mentions, or one sent with it, with a tiny picture of it or its type's
///   icon before its name;
/// - a skill picked from the + menu as its name, a little weathered;
/// - an Acta card it names, by its id or its link, as a link the chat draws as the
///   card's pill (`card_mark`).
///
/// Code stays as it is.
pub fn with_link_icons(text: &str, inline: &Inline) -> String {
    if inline.links.is_empty() && inline.cards.is_empty() && !text.contains("](loom") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 64);
    let mut fenced = false;
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
            out.push_str(line);
            continue;
        }
        if fenced {
            out.push_str(line);
            continue;
        }
        out.push_str(&line_links(line, inline));
    }
    out
}

fn img(src: &str, w: u32, h: u32) -> String {
    format!("<img src=\"{src}\" width=\"{w}\" height=\"{h}\" /> ")
}

fn line_links(line: &str, inline: &Inline) -> String {
    let links = inline.links;
    let icon = |url: &str| -> String {
        links
            .get(url)
            .and_then(|l| l.icon.as_deref())
            .and_then(inline.icon_src)
            .map(|src| img(&src, 14, 14))
            .unwrap_or_default()
    };
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while !rest.is_empty() {
        // Inline code stays as written.
        if let Some(after) = rest.strip_prefix('`') {
            match after.find('`') {
                Some(end) => {
                    out.push_str(&rest[..end + 2]);
                    rest = &after[end + 1..];
                }
                None => {
                    out.push_str(rest);
                    rest = "";
                }
            }
            continue;
        }
        // A Markdown link, [words](url).
        if rest.starts_with('[') {
            if let Some((len, words, url)) = md_link(rest) {
                let whole = &rest[..len];
                if let Some(id) = card_in(url, inline.cards) {
                    // A link to a card the instance looked up: its pill.
                    out.push_str(&card_mark(&id));
                } else if url.starts_with("http://") || url.starts_with("https://") {
                    out.push_str(&icon(url));
                    out.push_str(whole);
                } else if let Some(id) = url.strip_prefix("loom:agent/") {
                    let name = words.trim().trim_start_matches('@').replace(['<', '>'], "");
                    // A link, which opens its chat (LOO-301), its thread and its name in it.
                    match (inline.agent)(id) {
                        Some((color, thread)) => {
                            out.push_str(&format!(
                                "[{}<span style=\"color: {color}; font-weight: 500\">{name}</span>]({url})",
                                img(&thread, 14, 14)
                            ));
                        }
                        None => out.push_str(&format!("@{name}")),
                    }
                } else if url.starts_with("loom:skill/") {
                    let name = words.trim().replace(['<', '>'], "");
                    out.push_str(&format!("<span style=\"font-weight: 500\">{name}</span>"));
                } else if url.starts_with("loom:file/") {
                    let src = (inline.file_thumb)(url).unwrap_or_else(|| (inline.file_icon)(words));
                    out.push_str(&img(&src, 14, 14));
                    out.push_str(&format!("[{}]({url})", middle_cut(words, PILL_NAME)));
                } else if let Some(sha) = url.strip_prefix("loom-file:") {
                    let src = (inline.picture)(sha)
                        .filter(|_| is_picture(words))
                        .unwrap_or_else(|| (inline.file_icon)(words));
                    out.push_str(&img(&src, 14, 14));
                    out.push_str(&format!("[{}]({url})", middle_cut(words, PILL_NAME)));
                } else {
                    out.push_str(whole);
                }
                rest = &rest[len..];
                continue;
            }
        }
        // An address the person sent as plain text: itself, linking to it, with no title.
        if rest.starts_with("<http://") || rest.starts_with("<https://") {
            if let Some(len) = skipped_span(rest) {
                let url = &rest[1..len - 1];
                out.push_str(&format!("[{url}]({url})"));
                rest = &rest[len..];
                continue;
            }
        }
        // A bare address: its icon, and its page's title linking to it.
        if rest.starts_with("https://") || rest.starts_with("http://") {
            let end = rest.find(ends_address).unwrap_or(rest.len());
            let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '\'']);
            let url = if url.is_empty() { &rest[..end] } else { url };
            if let Some(id) = card_in(url, inline.cards) {
                out.push_str(&card_mark(&id));
                rest = &rest[url.len()..];
                continue;
            }
            match links.get(url).filter(|l| !l.title.trim().is_empty()) {
                Some(l) => {
                    // A backslash in it stays one, not an escape of what follows it.
                    let title = short_title(l.title.trim())
                        .replace(['[', ']'], "")
                        .replace('\\', "\\\\");
                    out.push_str(&icon(url));
                    out.push_str(&format!("[{title}]({url})"));
                }
                None => {
                    out.push_str(&icon(url));
                    out.push_str(url);
                }
            }
            rest = &rest[url.len()..];
            continue;
        }
        // A card's id at the start of a word, for a card the instance looked up: its pill.
        if !inline.cards.is_empty() {
            let before = line[..line.len() - rest.len()].chars().last();
            if let Some(len) = card_id_len(rest).filter(|_| card_starts_after(before)) {
                let id = &rest[..len];
                if inline.cards.contains_key(id) && card_ends_before(&rest[len..]) {
                    out.push_str(&card_mark(id));
                    rest = &rest[len..];
                    continue;
                }
            }
        }
        let c = rest.chars().next().unwrap_or(' ');
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The card `url` links to, when it's a card's link and the instance looked it up.
fn card_in(url: &str, cards: &HashMap<String, ActaCard>) -> Option<String> {
    let (board, id) = card_link(url)?;
    cards
        .get(&id)
        .filter(|c| c.board.is_empty() || c.board == board)
        .map(|_| id)
}

/// Whether a file of this name is a picture, by its type.
fn is_picture(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".heic"]
        .iter()
        .any(|t| lower.ends_with(t))
}

/// A page's title as a bare address shows it: at most 60 characters, cut at a word.
pub fn short_title(title: &str) -> String {
    const MOST: usize = 60;
    if title.chars().count() <= MOST {
        return title.to_string();
    }
    let cut: String = title.chars().take(MOST).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |(w, _)| w);
    format!(
        "{}…",
        words.trim_end_matches([' ', '·', '-', '|', ',', ':', '.'])
    )
}

/// A Markdown link at the start of `s`: its length, its words and its address.
fn md_link(s: &str) -> Option<(usize, &str, &str)> {
    let close = s.find("](")?;
    if s[1..close].contains('\n') {
        return None;
    }
    let after = &s[close + 2..];
    let end = after.find(')')?;
    let url = after[..end].trim();
    let url = url.split_whitespace().next().unwrap_or("");
    (!url.is_empty()).then_some((close + 2 + end + 1, &s[1..close], url))
}

// --- Cards from Acta (docs/chat.md, "Cards in messages") ---

/// Where Acta is: its card links are on it.
pub const ACTA: &str = "acta.aaenz.no";
/// A card looked up longer ago than this is looked up again when its message shows.
pub const CARD_FRESH_MS: i64 = 300_000;
/// The person's boards are asked for again once they're this old.
const BOARDS_FRESH_MS: i64 = 600_000;
/// How a card's link in a message's Markdown starts, then the card's id (`with_link_icons`).
pub const CARD_LINK: &str = "loom-card:";
/// How the id of a card's piece in the composer starts, then what it names: the card's
/// id, or its link.
pub const CARD: &str = "loom-card:";
/// The least room a card pill's cut title is left (`pill_fit`); with less, its pill
/// shows its id alone.
pub const PILL_TITLE_LEAST: f32 = 40.0;

/// How wide a card's pill is on a line of a message's words (docs/chat.md, "Cards in
/// messages"), from its own width, its width with no title (`bare`), the room left on
/// the line where it would start and the line's width. One that fits there keeps its
/// width, and one that fits a whole line starts the next (None). Wider than a line, its
/// title is cut to the room left; with no room there for some of its title, it starts
/// the next line (None), where it's asked again with the whole line's room, and a line
/// with no room for any of its title shows its id alone.
pub fn pill_fit(natural: f32, bare: f32, room: f32, line: f32) -> Option<f32> {
    if natural <= room {
        Some(natural)
    } else if natural <= line {
        None
    } else if pill_titled(room, bare) {
        Some(room)
    } else if room < line {
        None
    } else {
        Some(bare)
    }
}

/// Whether a card's pill cut to `width` keeps its title (`pill_fit`).
pub fn pill_titled(width: f32, bare: f32) -> bool {
    width >= bare + PILL_TITLE_LEAST
}

/// A card on one of the person's Acta boards that a message names, as the instance
/// looked it up (protocol.md, "Messages and streaming"), or one that isn't there or that
/// the person can't see (`missing`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActaCard {
    pub id: String,
    /// Its board, `workspace/board`, and the board's name.
    pub board: String,
    pub board_name: String,
    pub title: String,
    /// todo, in_progress, review, done or canceled.
    pub status: String,
    pub url: String,
    pub assignee: String,
    pub size: String,
    pub labels: Vec<String>,
    /// The start of its description, as plain words.
    pub text: String,
    pub subtasks: u32,
    pub subtasks_done: u32,
    pub missing: bool,
    /// When it was looked up, in Unix ms.
    pub at: i64,
    /// Made from the message (its `made_cards`): its place among those, whose pills show
    /// under it (docs/integrations.md, "Acta beside the chat").
    pub made: Option<usize>,
}

/// The colour a card's status is drawn in: its dot, and its chip in the preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardInk {
    /// To do, or canceled: the quiet ink.
    Quiet,
    /// In progress.
    Sky,
    /// In review.
    Gold,
    /// Done.
    Ok,
}

impl ActaCard {
    pub fn of(v: &Value) -> ActaCard {
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
        ActaCard {
            id: s(v, "id"),
            board: s(v, "board"),
            board_name: s(v, "board_name"),
            title: s(v, "title"),
            status: s(v, "status"),
            url: s(v, "url"),
            assignee: s(v, "assignee"),
            size: s(v, "size"),
            labels: v
                .get("labels")
                .and_then(Value::as_array)
                .map(|l| {
                    l.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            text: s(v, "text"),
            subtasks: n("subtasks"),
            subtasks_done: n("subtasks_done"),
            missing: v.get("missing").and_then(Value::as_bool).unwrap_or(false),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            made: None,
        }
    }

    pub fn ink(&self) -> CardInk {
        match self.status.as_str() {
            "in_progress" => CardInk::Sky,
            "review" => CardInk::Gold,
            "done" => CardInk::Ok,
            _ => CardInk::Quiet,
        }
    }

    /// A canceled card's title is struck through.
    pub fn struck(&self) -> bool {
        self.status == "canceled"
    }

    /// Its status in words, as its chip says it.
    pub fn status_words(&self) -> String {
        match self.status.as_str() {
            "todo" | "" => "Todo".into(),
            "in_progress" => "In progress".into(),
            "review" => "Review".into(),
            "done" => "Done".into(),
            "canceled" => "Canceled".into(),
            other => {
                let words = other.replace('_', " ");
                let mut c = words.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
        }
    }

    /// Its board's name, as the preview's top line has it before the id, `loom`, which
    /// opens the board: as Acta names it, or the board's part after its workspace.
    pub fn board_label(&self) -> String {
        if self.board_name.is_empty() {
            self.board
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string()
        } else {
            self.board_name.clone()
        }
    }

    /// The preview's chips after its status: its assignee, its size and its labels.
    pub fn chips(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.assignee.is_empty() {
            out.push(self.assignee.clone());
        }
        if !self.size.is_empty() {
            out.push(self.size.to_uppercase());
        }
        out.extend(self.labels.iter().filter(|l| !l.is_empty()).cloned());
        out
    }

    /// "Subtasks 3 of 5", for a card with subtasks.
    pub fn subtasks_line(&self) -> Option<String> {
        (self.subtasks > 0).then(|| format!("Subtasks {} of {}", self.subtasks_done, self.subtasks))
    }

    /// How much of its subtasks' bar is filled, from 0 to 1.
    pub fn subtasks_part(&self) -> f32 {
        if self.subtasks == 0 {
            return 0.0;
        }
        (self.subtasks_done as f32 / self.subtasks as f32).clamp(0.0, 1.0)
    }

    /// Where it opens: its page in Acta.
    pub fn link(&self) -> String {
        if !self.url.is_empty() {
            return self.url.clone();
        }
        format!("https://{ACTA}/{}#{}", self.board, self.id)
    }

    /// Looked up long enough ago to be looked up again when it shows.
    pub fn stale(&self, now: i64) -> bool {
        now - self.at >= CARD_FRESH_MS
    }
}

fn cards_of(m: &Value) -> std::sync::Arc<HashMap<String, ActaCard>> {
    // Those made from it, in the order they were.
    let made: Vec<String> = m
        .get("made_cards")
        .and_then(Value::as_array)
        .map(|l| l.iter().map(|c| s(c, "id")).collect())
        .unwrap_or_default();
    let cards: HashMap<String, ActaCard> = m
        .get("cards")
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .map(|(id, v)| {
                    let mut card = ActaCard::of(v);
                    card.made = made.iter().position(|x| x == id);
                    (id.clone(), card)
                })
                .collect()
        })
        .unwrap_or_default();
    std::sync::Arc::new(cards)
}

/// How long the card id at the start of `s` is, `PREFIX-N` (an upper-case letter, up to
/// nine more letters or digits, a hyphen and a number with no leading zero), as the
/// instance reads one (server/acta.calx).
fn card_id_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if !b.first()?.is_ascii_uppercase() {
        return None;
    }
    let mut j = 1;
    while j < b.len() && j < 10 && (b[j].is_ascii_uppercase() || b[j].is_ascii_digit()) {
        j += 1;
    }
    if b.get(j) != Some(&b'-') {
        return None;
    }
    j += 1;
    let start = j;
    if !b.get(j).is_some_and(|c| c.is_ascii_digit() && *c != b'0') {
        return None;
    }
    while j < b.len() && j - start < 7 && b[j].is_ascii_digit() {
        j += 1;
    }
    Some(j)
}

/// Whether `s` is a whole card id, such as `LOO-206`.
pub fn is_card_id(s: &str) -> bool {
    card_id_len(s) == Some(s.len())
}

/// The card a link points at, its board and its id: `https://acta.aaenz.no/<workspace>/<board>#ID`,
/// or with `?task=ID` in its query.
pub fn card_link(url: &str) -> Option<(String, String)> {
    let rest = url.strip_prefix(&format!("https://{ACTA}/"))?;
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
    let path = rest[..path_end].trim_end_matches('/');
    let (workspace, board) = path.split_once('/')?;
    if workspace.is_empty() || board.is_empty() || board.contains('/') {
        return None;
    }
    let hash = rest
        .find('#')
        .map(|h| &rest[h + 1..])
        .filter(|id| is_card_id(id));
    let id = hash.or_else(|| {
        let query = rest[path_end..].strip_prefix('?')?;
        let query = query.split('#').next().unwrap_or("");
        query
            .split('&')
            .find_map(|p| p.strip_prefix("task="))
            .filter(|id| is_card_id(id))
    })?;
    Some((format!("{workspace}/{board}"), id.to_string()))
}

/// Whether a card id can start after `c`, the character before it: not inside a word, a
/// path or an address.
fn card_starts_after(c: Option<char>) -> bool {
    !c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.' | '@'))
}

/// Whether a card id that ends before `rest` is a whole one: not a piece of `LOO-3-b`,
/// `LOO-3.5` or `LOO-3_x`.
fn card_ends_before(rest: &str) -> bool {
    let mut c = rest.chars();
    match c.next() {
        None => true,
        Some(x) if x.is_alphanumeric() || x == '_' => false,
        Some('-' | '.') => !c.next().is_some_and(|y| y.is_alphanumeric() || y == '_'),
        _ => true,
    }
}

/// A message's card as its words show it: a link the chat draws as the card's pill.
fn card_mark(id: &str) -> String {
    format!("[{id}]({CARD_LINK}{id})")
}

/// A card's piece in the composer: its id and its text, the card's id or its link.
pub fn card_token(r: &str) -> (String, String) {
    (format!("{CARD}{r}"), r.to_string())
}

/// A card pasted in the composer, or typed for one of the person's boards, as it's
/// looked up (`Model::preview_card`).
#[derive(Clone, Debug, PartialEq)]
pub enum CardPreview {
    Loading,
    Ready(Box<ActaCard>),
    /// It couldn't be looked up: it shows as its id.
    Failed,
}

/// The card id the person just finished typing in the composer: what's before the
/// cursor ends with a space or a mark that ends a word, after an id whose prefix is one of
/// `prefixes`, which isn't in a piece already. Its range and the id.
pub fn typed_card(
    before: &str,
    prefixes: &[String],
    pieces: &[std::ops::Range<usize>],
) -> Option<(std::ops::Range<usize>, String)> {
    let last = before.chars().last()?;
    if !(last.is_whitespace() || matches!(last, ',' | '.' | ';' | ':' | '!' | '?' | ')')) {
        return None;
    }
    let end = before.len() - last.len_utf8();
    let word = &before[..end];
    let start = word
        .rfind(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'))
        .map_or(0, |k| {
            k + word[k..].chars().next().map_or(1, char::len_utf8)
        });
    let id = &word[start..];
    if !is_card_id(id) || !card_starts_after(word[..start].chars().last()) {
        return None;
    }
    let prefix = id.split('-').next().unwrap_or("");
    if !prefixes.iter().any(|p| p == prefix) {
        return None;
    }
    let range = start..end;
    if pieces
        .iter()
        .any(|p| p.start < range.end && range.start < p.end)
    {
        return None;
    }
    Some((range, id.to_string()))
}

/// The card link a whole paste is, when it's one and nothing else.
pub fn pasted_card(text: &str) -> Option<&str> {
    let url = pasted_link(text)?;
    card_link(url).map(|_| url)
}

impl Model {
    /// Looks up a card pasted or typed in the composer (`card.preview`), unless it has
    /// been: `r` is its id or its link.
    pub fn preview_card(&mut self, r: &str) -> Option<Value> {
        if matches!(
            self.card_previews.get(r),
            Some(CardPreview::Loading | CardPreview::Ready(_))
        ) {
            return None;
        }
        self.card_previews
            .insert(r.to_string(), CardPreview::Loading);
        let id = format!("app.card:{r}#{}", self.next_id);
        self.next_id += 1;
        Some(json!({"t": "cmd", "id": id, "name": "card.preview", "args": {"ref": r}}))
    }

    /// The prefixes of the person's boards, which a typed card id becomes a piece for.
    pub fn board_prefixes(&self) -> Vec<String> {
        self.acta_boards.iter().map(|(p, _)| p.clone()).collect()
    }

    /// What the cards need asked of the instance (docs/chat.md, "Cards in messages"): the
    /// person's boards, every 10 minutes, for the composer's typed ids; and each message
    /// of the shown chat, once it shows, whose cards were looked up over 5 minutes ago,
    /// for their status as it is now.
    pub fn card_fetches(&mut self, now: i64) -> Vec<Value> {
        let mut out: Vec<Value> = self.line_refresh().into_iter().collect();
        if !self.boards_asking && self.boards_at.is_none_or(|t| now - t >= BOARDS_FRESH_MS) {
            self.boards_asking = true;
            let id = self.id("app.acta_boards");
            out.push(json!({"t": "cmd", "id": id, "name": "acta.boards", "args": {}}));
        }
        let mut stale = Vec::new();
        for m in &self.messages {
            if m.cards.is_empty() || !self.cards_looked.insert(m.id.clone()) {
                continue;
            }
            if m.cards.values().any(|c| c.stale(now)) {
                stale.push(m.id.clone());
            }
        }
        // And those whose pills a panel beside the chat redrew, for the instance to keep.
        for id in std::mem::take(&mut self.acta.again) {
            if !stale.contains(&id) {
                stale.push(id);
            }
        }
        for ids in stale.chunks(100) {
            let id = self.id("app.cards_refresh");
            out.push(
                json!({"t": "cmd", "id": id, "name": "cards.refresh", "args": {"messages": ids}}),
            );
        }
        out
    }

    /// The answers to what `card_fetches` and `preview_card` asked. Gives whether `id` was one.
    fn take_card_answer(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with("app.acta_boards") {
            self.boards_asking = false;
            self.boards_at = Some(now_ms());
            if let Some(list) = f.pointer("/value/boards").and_then(Value::as_array) {
                self.acta_boards = list
                    .iter()
                    .map(|b| (s(b, "prefix"), s(b, "board")))
                    .filter(|(p, _)| !p.is_empty())
                    .collect();
                // Their names, for Acta's panels beside the chat.
                self.acta.names = list.iter().map(|b| (s(b, "board"), s(b, "name"))).collect();
            }
            return true;
        }
        if let Some(r) = id.strip_prefix("app.card:") {
            let r = r.rsplit_once('#').map_or(r, |(r, _)| r).to_string();
            let preview = match f.pointer("/value/card") {
                Some(v) if f.get("error").is_none() => {
                    CardPreview::Ready(Box::new(ActaCard::of(v)))
                }
                _ => CardPreview::Failed,
            };
            self.card_previews.insert(r, preview);
            return true;
        }
        id.starts_with("app.cards_refresh")
    }
}

#[cfg(test)]
mod card_tests {
    use super::*;

    fn card(v: Value) -> ActaCard {
        ActaCard::of(&v)
    }

    fn loo_206() -> ActaCard {
        card(json!({
            "id": "LOO-206", "board": "aaen-studios/loom", "board_name": "loom",
            "title": "Show agents' usage limits in the sidebar", "status": "in_progress",
            "url": "https://acta.aaenz.no/aaen-studios/loom#LOO-206", "assignee": "Elliot",
            "size": "m", "labels": ["desktop"], "text": "The plan's usage limits.",
            "subtasks": 5, "subtasks_done": 3, "at": 1000
        }))
    }

    #[test]
    fn a_card_says_how_it_is_drawn() {
        let c = loo_206();
        assert_eq!(c.ink(), CardInk::Sky);
        assert!(!c.struck());
        assert_eq!(c.status_words(), "In progress");
        assert_eq!(c.board_label(), "loom");
        assert_eq!(c.chips(), vec!["Elliot", "M", "desktop"]);
        assert_eq!(c.subtasks_line().as_deref(), Some("Subtasks 3 of 5"));
        assert!((c.subtasks_part() - 0.6).abs() < 1e-6);
        assert_eq!(c.link(), "https://acta.aaenz.no/aaen-studios/loom#LOO-206");
        assert!(!c.stale(1000 + CARD_FRESH_MS - 1) && c.stale(1000 + CARD_FRESH_MS));
        let ink = |status: &str| card(json!({"id": "X-1", "status": status})).ink();
        assert_eq!(ink("todo"), CardInk::Quiet);
        assert_eq!(ink("review"), CardInk::Gold);
        assert_eq!(ink("done"), CardInk::Ok);
        assert_eq!(ink("canceled"), CardInk::Quiet);
        let canceled = card(json!({"id": "X-1", "board": "w/b", "status": "canceled"}));
        assert!(canceled.struck());
        assert_eq!(canceled.status_words(), "Canceled");
        assert_eq!(canceled.board_label(), "b");
        assert_eq!(canceled.subtasks_line(), None);
        assert_eq!(canceled.link(), "https://acta.aaenz.no/w/b#X-1");
        let gone = card(json!({"id": "LOO-9", "board": "aaen-studios/loom", "missing": true}));
        assert!(gone.missing);
    }

    #[test]
    fn a_pill_wider_than_its_line_has_its_title_cut() {
        // A pill 380 wide, 100 with no title.
        let fit = |room: f32, line: f32| pill_fit(380.0, 100.0, room, line);
        // It fits where it is, or starts the next line whole.
        assert_eq!(fit(400.0, 500.0), Some(380.0));
        assert_eq!(fit(200.0, 500.0), None);
        // Wider than its line: its title is cut to the room left there.
        assert_eq!(fit(300.0, 320.0), Some(300.0));
        assert_eq!(fit(320.0, 320.0), Some(320.0));
        assert!(pill_titled(300.0, 100.0));
        // Room there for less than a few letters of it: the next line, where its title
        // is cut to the whole line.
        assert!(!pill_titled(139.0, 100.0) && pill_titled(140.0, 100.0));
        assert_eq!(fit(120.0, 320.0), None);
        assert_eq!(fit(60.0, 320.0), None);
        assert_eq!(fit(320.0, 320.0), Some(320.0));
        // A line with no room for any of its title: its id alone, even past a line
        // narrower than that.
        assert_eq!(fit(130.0, 130.0), Some(100.0));
        assert_eq!(fit(90.0, 90.0), Some(100.0));
    }

    #[test]
    fn reads_card_ids_and_links() {
        assert!(is_card_id("LOO-206") && is_card_id("CLX-4"));
        assert!(!is_card_id("LOO-0") && !is_card_id("loo-2") && !is_card_id("LOO-2a"));
        let link = |u: &str| card_link(u).map(|(b, i)| format!("{b} {i}"));
        assert_eq!(
            link("https://acta.aaenz.no/aaen-studios/loom#LOO-342").as_deref(),
            Some("aaen-studios/loom LOO-342")
        );
        assert_eq!(
            link("https://acta.aaenz.no/aaen-studios/loom/?view=list&task=LOO-1").as_deref(),
            Some("aaen-studios/loom LOO-1")
        );
        assert_eq!(link("https://acta.aaenz.no/aaen-studios/loom"), None);
        assert_eq!(link("https://example.com/aaen-studios/loom#LOO-1"), None);
        assert_eq!(
            pasted_card(" https://acta.aaenz.no/aaen-studios/loom#LOO-342 "),
            Some("https://acta.aaenz.no/aaen-studios/loom#LOO-342")
        );
        assert_eq!(pasted_card("https://acta.aaenz.no/docs"), None);
    }

    #[test]
    fn a_message_shows_its_cards_as_pills() {
        let mut cards = HashMap::new();
        cards.insert("LOO-206".to_string(), loo_206());
        let mut cal = loo_206();
        cal.id = "CAL-338".into();
        cal.board = "aaen-studios/calcite".into();
        cards.insert("CAL-338".to_string(), cal);
        let links = HashMap::new();
        let none = |_: &str| None;
        let file = |_: &str| String::new();
        let inline = Inline {
            links: &links,
            cards: &cards,
            icon_src: &none,
            agent: &|_| None,
            file_icon: &file,
            file_thumb: &none,
            picture: &none,
        };
        let shown = |t: &str| with_link_icons(t, &inline);
        assert_eq!(
            shown("LOO-206 is nearly done, and so is https://acta.aaenz.no/aaen-studios/calcite#CAL-338."),
            "[LOO-206](loom-card:LOO-206) is nearly done, and so is [CAL-338](loom-card:CAL-338)."
        );
        assert_eq!(
            shown("See [the card](https://acta.aaenz.no/aaen-studios/loom#LOO-206) (LOO-206)"),
            "See [LOO-206](loom-card:LOO-206) ([LOO-206](loom-card:LOO-206))"
        );
        // Ids it hasn't looked up, code, a plain address, and ids inside something longer.
        assert_eq!(
            shown("UTF-8, LOO-207, `LOO-206`, x-LOO-206, LOO-206-b and <https://acta.aaenz.no/aaen-studios/loom#LOO-206>"),
            "UTF-8, LOO-207, `LOO-206`, x-LOO-206, LOO-206-b and [https://acta.aaenz.no/aaen-studios/loom#LOO-206](https://acta.aaenz.no/aaen-studios/loom#LOO-206)"
        );
        // A link to the same id on another board isn't that card.
        assert_eq!(
            shown("https://acta.aaenz.no/aaen-studios/other#LOO-206"),
            "https://acta.aaenz.no/aaen-studios/other#LOO-206"
        );
    }

    #[test]
    fn a_typed_id_for_a_known_board_becomes_a_piece() {
        let prefixes = vec!["LOO".to_string(), "CAL".to_string()];
        let typed = |t: &str, pieces: &[std::ops::Range<usize>]| typed_card(t, &prefixes, pieces);
        assert_eq!(
            typed("see LOO-206 ", &[]),
            Some((4..11, "LOO-206".to_string()))
        );
        assert_eq!(typed("CAL-338,", &[]), Some((0..7, "CAL-338".to_string())));
        assert_eq!(typed("see LOO-206", &[]), None);
        assert_eq!(typed("UTF-8 ", &[]), None);
        assert_eq!(typed("xLOO-206 ", &[]), None);
        assert_eq!(typed("CLX-450 ", &[]), None);
        assert_eq!(typed("see LOO-206 ", std::slice::from_ref(&(4..11))), None);
        let token = card_token("LOO-206");
        assert_eq!(
            token,
            ("loom-card:LOO-206".to_string(), "LOO-206".to_string())
        );
        assert_eq!(
            with_mention_links("see LOO-206 now", &[(4..11, token.0, token.1)]),
            "see LOO-206 now"
        );
    }

    #[test]
    fn cards_are_asked_for_as_they_show() {
        let mut m = Model::new();
        let now = 10_000_000;
        let asked = m.card_fetches(now);
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["name"], "acta.boards");
        let id = asked[0]["id"].as_str().unwrap_or_default().to_string();
        assert!(
            m.card_fetches(now).is_empty(),
            "the boards are asked for once at a time"
        );
        m.take(
            &json!({"t": "result", "id": id, "ok": true, "value": {"boards": [
                {"board": "aaen-studios/loom", "prefix": "LOO", "name": "loom"}
            ]}}),
        );
        assert_eq!(m.board_prefixes(), vec!["LOO"]);
        let message = |id: &str, at: i64| {
            let mut c = loo_206();
            c.at = at;
            let mut cards = HashMap::new();
            cards.insert(c.id.clone(), c);
            Message {
                id: id.into(),
                role: "agent".into(),
                at: 0,
                blocks: Vec::new(),
                live: false,
                queued: false,
                came: Came::Before,
                from_agent: None,
                routine: String::new(),
                routine_name: String::new(),
                deleted: false,
                pinned: false,
                reactions: Vec::new(),
                mentions: Vec::new(),
                sources: Vec::new(),
                links: HashMap::new(),
                cards: std::sync::Arc::new(cards),
                threads: Default::default(),
                status: String::new(),
                reply: None,
                routed: None,
                learned: Vec::new(),
                answers: false,
                via: None,
                sent_to: None,
                outside: None,
            }
        };
        m.messages.push(message("m_old", now - CARD_FRESH_MS));
        m.messages.push(message("m_new", now - 1000));
        let refresh = m.card_fetches(now);
        assert_eq!(refresh.len(), 1);
        assert_eq!(refresh[0]["name"], "cards.refresh");
        assert_eq!(refresh[0]["args"]["messages"], json!(["m_old"]));
        assert!(
            m.card_fetches(now).is_empty(),
            "each message is looked at once while it shows"
        );
        m.select(Some("a_2".into()));
        m.messages.push(message("m_old", now - CARD_FRESH_MS));
        assert_eq!(
            m.card_fetches(now).len(),
            1,
            "and again when its chat shows again"
        );
    }

    #[test]
    fn a_card_in_the_composer_is_looked_up_once() {
        let mut m = Model::new();
        let f = m.preview_card("LOO-206").expect("a card.preview");
        assert_eq!(f["name"], "card.preview");
        assert_eq!(f["args"]["ref"], "LOO-206");
        assert_eq!(m.preview_card("LOO-206"), None);
        let id = f["id"].as_str().unwrap_or_default().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": true, "value": {"card": {"id": "LOO-206", "title": "T", "status": "done"}}}));
        let Some(CardPreview::Ready(c)) = m.card_previews.get("LOO-206") else {
            panic!("no card");
        };
        assert_eq!(c.title, "T");
        let g = m.preview_card("UTF-8").expect("a card.preview");
        let gid = g["id"].as_str().unwrap_or_default().to_string();
        m.take(&json!({"t": "result", "id": gid, "ok": false, "error": {"code": "not_found", "message": "No."}}));
        assert_eq!(m.card_previews.get("UTF-8"), Some(&CardPreview::Failed));
    }
}

// --- Mentions (docs/chat.md, "Mentions") ---

/// The id an @everyone mention links to, which the instance takes as every member of
/// the group chat (`loom:agent/everyone`).
pub const EVERYONE: &str = "everyone";

/// A mention as the composer holds it, an inline token: its id, the `loom:` link it
/// goes as, and its text.
pub fn agent_mention(id: &str, name: &str) -> (String, String) {
    (format!("loom:agent/{id}"), format!("@{name}"))
}

/// A file in `agent`'s folder or the shared one, its path as a reply would name it.
pub fn file_mention(agent: &str, path: &str, name: &str) -> (String, String) {
    let mut escaped = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            ' ' | '(' | ')' | '%' | '[' | ']' | '<' | '>' | '\\' => {
                let mut b = [0u8; 4];
                for byte in c.encode_utf8(&mut b).bytes() {
                    escaped.push_str(&format!("%{byte:02X}"));
                }
            }
            _ => escaped.push(c),
        }
    }
    (format!("loom:file/{agent}/{escaped}"), name.to_string())
}

/// What the person wrote, with each piece the composer holds (an inline token: its
/// range, its id and its text) as it's sent:
/// - a mention as its Markdown link;
/// - an attached file as its name in brackets, `[image.png]`, which the chat makes a
///   link to it (`link_files`);
/// - a link pasted as a preview as its bare address;
/// - an Acta card as its id, or its link as a bare address.
///
/// An address typed or pasted as plain text goes as `<https://…>` (`plain_links`).
pub fn with_mention_links(
    text: &str,
    tokens: &[(std::ops::Range<usize>, String, String)],
) -> String {
    let mut sorted: Vec<_> = tokens.iter().collect();
    sorted.sort_by_key(|(r, _, _)| r.start);
    let mut out = String::with_capacity(text.len() + 32 * tokens.len());
    let mut at = 0;
    for (range, link, words) in sorted {
        if range.start < at || range.end > text.len() {
            continue;
        }
        out.push_str(&plain_links(&text[at..range.start]));
        if link.starts_with(ATTACH) {
            out.push_str(&file_mark(words));
        } else if link.starts_with(EMOJI) {
            // An emoji goes as itself: the character, or the person's own token.
            out.push_str(words);
        } else if let Some(url) = link.strip_prefix(LINK) {
            out.push_str(url);
        } else if link.starts_with(CARD) {
            // A card goes as its id or its link, which the instance looks up.
            out.push_str(words);
        } else {
            out.push_str(&format!("[{}]({link})", words.replace(['[', ']'], "")));
        }
        at = range.end;
    }
    out.push_str(&plain_links(&text[at..]));
    out
}

/// A reply's words with what it mentions as the person's messages have it (docs/chat.md,
/// "Mentions"): an agent reads a mention as `@Casper` or `` `notes/hours.md` `` and writes
/// it back that way, so `@` and the name of one of the person's `agents` (id, name)
/// becomes that agent's link, and a path in code that the reply's `mentions` has becomes
/// the file's. The longest name wins, so `@Main agent` isn't `@Main`. Code blocks stay as
/// they are.
pub fn with_reply_mentions(
    text: &str,
    agents: &[(String, String)],
    mentions: &[Mention],
) -> String {
    if !text.contains('@') && (mentions.is_empty() || !text.contains('`')) {
        return text.to_string();
    }
    let mut names: Vec<&(String, String)> = agents.iter().filter(|(_, n)| !n.is_empty()).collect();
    names.sort_by_key(|(_, n)| std::cmp::Reverse(n.len()));
    let mut out = String::with_capacity(text.len() + 64);
    let mut fenced = false;
    for (k, line) in text.split('\n').enumerate() {
        if k > 0 {
            out.push('\n');
        }
        if line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            fenced = !fenced;
        }
        if fenced || line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~") {
            out.push_str(line);
            continue;
        }
        let mut rest = line;
        let mut before: Option<char> = None;
        while let Some(c) = rest.chars().next() {
            // A path in code: the file's link when the reply named a file there.
            if c == '`' {
                let end = rest[1..].find('`').map(|e| e + 1);
                let Some(end) = end else {
                    out.push_str(rest);
                    break;
                };
                let inside = &rest[1..end];
                match mentions.iter().find(|m| m.path == inside) {
                    Some(m) => {
                        let (link, name) = file_mention(&m.agent, &m.path, &m.name);
                        out.push_str(&format!("[{}]({link})", name.replace(['[', ']'], "")));
                    }
                    None => out.push_str(&rest[..=end]),
                }
                before = Some('`');
                rest = &rest[end + 1..];
                continue;
            }
            // A link stays as it is.
            if c == '[' {
                if let Some((len, _, _)) = md_link(rest) {
                    out.push_str(&rest[..len]);
                    before = Some(')');
                    rest = &rest[len..];
                    continue;
                }
            }
            // @ and an agent's name, not in the middle of a word or an address.
            if c == '@' && before.is_none_or(|b| !b.is_alphanumeric() && b != '.' && b != '/') {
                let after = &rest[1..];
                let found = names.iter().find(|(_, n)| {
                    after.starts_with(n.as_str())
                        && after[n.len()..]
                            .chars()
                            .next()
                            .is_none_or(|e| !e.is_alphanumeric() && e != '_')
                });
                if let Some((id, name)) = found {
                    let (link, words) = agent_mention(id, name);
                    out.push_str(&format!("[{}]({link})", words.replace(['[', ']'], "")));
                    before = name.chars().last();
                    rest = &after[name.len()..];
                    continue;
                }
            }
            out.push(c);
            before = Some(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// The @ being typed just before the cursor, for the picker: where it is, and what
/// comes after it. None unless it starts the text or follows a space, with no space
/// since.
pub fn mention_query(text: &str, cursor: usize) -> Option<(usize, String)> {
    let before = text.get(..cursor)?;
    let at = before.rfind('@')?;
    let query = &before[at + 1..];
    if query.chars().any(char::is_whitespace) || query.chars().count() > 40 {
        return None;
    }
    let starts = before[..at]
        .chars()
        .next_back()
        .is_none_or(|c| c.is_whitespace() || c == '(');
    starts.then(|| (at, query.to_string()))
}

/// The path a file mention's `loom:file/AGENT/PATH` link names, as written.
pub fn mention_path(link: &str) -> Option<String> {
    let rest = link.strip_prefix("loom:file/")?;
    let (_, path) = rest.split_once('/')?;
    Some(unescape(path))
}

/// `%2F` and the like as the characters they stand for.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && b[i + 1].is_ascii_hexdigit()
            && b[i + 2].is_ascii_hexdigit()
        {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// A file the composer's @ picker found (`agent.files`).
#[derive(Clone, Debug, PartialEq)]
pub struct FoundFile {
    /// As a reply would name it.
    pub path: String,
    pub name: String,
    /// Its folder, as the picker shows it.
    pub place: String,
}

/// One of the @ picker's choices.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Agent {
        id: String,
        name: String,
        color: String,
        about: String,
    },
    File(FoundFile),
}

fn mentions_of(m: &Value) -> Vec<Mention> {
    let agent = s(m, "agent");
    m.get("mentions")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|v| Mention {
                    agent: agent.clone(),
                    path: s(v, "path"),
                    name: s(v, "name"),
                    size: v.get("size").and_then(Value::as_u64).unwrap_or(0),
                    thumb: Some(s(v, "thumb")).filter(|t| !t.is_empty()),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What of an agent's work its replies show, from the person's prefs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shows {
    pub tools: bool,
    pub thoughts: bool,
}

/// One piece of a reply as it's drawn, its blocks named by their place in the message.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// Words, one bubble each, with nothing else between them: a group whose bubbles
    /// join (`joined`).
    Bubbles(Vec<usize>),
    /// A run of tool calls, drawn as the person's prefs say.
    Tools(Vec<usize>),
    /// Anything else on its own: a thought, a plan, a notice, a file or a card.
    Block(usize),
    /// Two or more pictures next to each other, drawn as one stack the viewer opens.
    Pictures(Vec<usize>),
    /// Words with pages or files placed `inside` them, in order: one bubble across the
    /// reply that holds them all.
    Held(Vec<usize>),
    /// A page or a file placed `beside` words, and those words: side by side, or the
    /// page or file over them where the reply is narrow.
    Beside { item: usize, words: Vec<usize> },
    /// Steps, folded under one quiet line that opens to show them. While the turn runs
    /// (`working`), one holds them all, its line the step it's on, changing as it goes,
    /// after its kind's icon when it's a call (`icon`), and it's there even with no steps
    /// to open yet, with how many there have been (`count`). Once it's done, each run of
    /// steps between its words is one, in its place, its line saying how many it took.
    /// `nth` is which of the reply's folds it is, from 0, which keeps it open or shut.
    Fold {
        words: String,
        icon: String,
        working: bool,
        nth: usize,
        parts: Vec<Part>,
    },
    /// A finished turn that only used tools the person's prefs hide, said in a line.
    Quiet(String),
}

impl Part {
    /// The blocks of words it draws as words, in order: a group of bubbles', and the
    /// words with a page or file inside or beside them.
    pub fn words(&self, m: &Message) -> Vec<usize> {
        match self {
            Part::Bubbles(run) | Part::Beside { words: run, .. } => run.clone(),
            Part::Held(run) => run
                .iter()
                .copied()
                .filter(|&i| m.blocks[i].kind == "text")
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// What Copy puts on the clipboard for a message: the words it shows, a paragraph each.
/// For a reply that's its answer, all its words in order, not its steps. The
/// person's own emoji are their `:name:`, but in code they stay as written, as copying a
/// selection gives them (LOO-373).
pub fn copy_text(m: &Message, tools: &Tools) -> String {
    let shows = Shows {
        tools: false,
        thoughts: false,
    };
    let words = parts(m, tools, shows)
        .iter()
        .flat_map(|part| part.words(m))
        .map(|i| m.blocks[i].text.trim())
        .collect::<Vec<_>>()
        .join("\n\n");
    crate::emoji::names_outside_code(&words)
}

/// Whether `selected`, words selected in the chat, are all in `m`, as it shows them: a
/// selection that ran on past it into the next message isn't one of its own.
pub fn selected_in(m: &Message, selected: &str) -> bool {
    let squash = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let picked = squash(selected);
    if picked.is_empty() {
        return false;
    }
    // An emoji is selected as it copies: one of the person's own the chat draws as its
    // name, and one in code or not drawn yet as written (LOO-347).
    let shown = m
        .blocks
        .iter()
        .filter(|b| b.kind == "text" && b.parent.is_none())
        .map(|b| spoken(&crate::emoji::as_copied(&b.text)))
        .collect::<Vec<_>>()
        .join(" ");
    squash(&shown).contains(&picked)
}

/// Markdown as a screen reader should say it: its words, without the marks around
/// them, and a link as its words alone.
pub fn spoken(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    for (n, line) in md.lines().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        let line = line.trim_start();
        let line = line.trim_start_matches('#').trim_start_matches('>');
        let mut rest = line.trim_start();
        while let Some(c) = rest.chars().next() {
            // [words](address), or ![words](address) for a picture: the words.
            let link = rest.strip_prefix("![").or_else(|| rest.strip_prefix('['));
            if let Some((words, after)) = link.and_then(|r| r.split_once("](")) {
                if let Some((_, tail)) = after.split_once(')') {
                    out.push_str(words);
                    rest = tail;
                    continue;
                }
            }
            if !matches!(c, '*' | '`' | '~') && !rest.starts_with("__") {
                out.push(c);
            }
            rest = &rest[c.len_utf8()..];
            if c == '_' && rest.starts_with('_') {
                rest = &rest[1..];
            }
        }
    }
    out
}

/// The most characters a quote's line keeps; the app cuts it to its width with "…".
pub const QUOTE_MOST: usize = 240;

/// A piece of a reply's words, as the chat draws them (docs/chat.md, "Long messages and tables"):
/// words, or a Markdown table with the line under it that counts its rows and copies it.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Words(String),
    Table {
        markdown: String,
        rows: Vec<Vec<String>>,
    },
}

/// A Markdown table row's cells, as written: `| a | b |` or `a | b`, a `\|` kept in
/// its cell. None for a line that isn't one.
fn table_cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if !line.contains('|') {
        return None;
    }
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line
        .strip_suffix('|')
        .filter(|l| !l.ends_with('\\'))
        .unwrap_or(line);
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cell.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cell.trim().to_string());
            cell.clear();
        } else {
            cell.push(c);
        }
    }
    cells.push(cell.trim().to_string());
    Some(cells)
}

/// Whether `line` is a table's divider, under its header: `|---|:--:|`.
fn table_divider(line: &str) -> bool {
    table_cells(line).is_some_and(|cells| {
        cells.iter().all(|c| {
            let c = c.trim_start_matches(':').trim_end_matches(':');
            !c.is_empty() && c.chars().all(|ch| ch == '-')
        })
    })
}

/// How a message reached this chat, for arrival motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Came {
    /// There when the chat opened, and read.
    #[default]
    Before,
    /// Came while the person was elsewhere, and not read yet: under the "3 new" line.
    Unread,
    /// Came, or was written, while the chat is open, or is still being written.
    Live,
}

/// Whether words hold something wide, a Markdown table or a fenced code block, so the
/// bubble they're in takes the chat column's width rather than hugging its words, and
/// the table or code isn't squeezed into a narrow column (LOO-534).
pub fn wide_words(md: &str) -> bool {
    md.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("```") || t.starts_with("~~~")
    }) || pieces(md).iter().any(|p| matches!(p, Piece::Table { .. }))
}

/// A reply's words in pieces: each Markdown table (a header, its divider and the rows
/// under them) on its own, outside code blocks, with its cells as plain words; and the
/// words between them. One piece, the words, when there's no table.
pub fn pieces(md: &str) -> Vec<Piece> {
    let lines: Vec<&str> = md.lines().collect();
    let mut out = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut fence: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if let Some(f) = &fence {
            if trimmed.starts_with(f.as_str()) {
                fence = None;
            }
            words.push(line);
            i += 1;
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(trimmed[..3].to_string());
            words.push(line);
            i += 1;
            continue;
        }
        let header = table_cells(line);
        if let Some(head) = header.filter(|_| i + 1 < lines.len() && table_divider(lines[i + 1])) {
            let mut end = i + 2;
            while end < lines.len()
                && !lines[end].trim().is_empty()
                && table_cells(lines[end]).is_some()
            {
                end += 1;
            }
            let said = words.join("\n");
            if !said.trim().is_empty() {
                out.push(Piece::Words(said));
            }
            words.clear();
            let plain = |cells: Vec<String>| -> Vec<String> {
                cells.iter().map(|c| spoken(c).trim().to_string()).collect()
            };
            let mut rows = vec![plain(head)];
            for l in &lines[i + 2..end] {
                rows.push(plain(table_cells(l).unwrap_or_default()));
            }
            out.push(Piece::Table {
                markdown: lines[i..end].join("\n"),
                rows,
            });
            i = end;
            continue;
        }
        words.push(line);
        i += 1;
    }
    let said = words.join("\n");
    if !said.trim().is_empty() || out.is_empty() {
        out.push(Piece::Words(if out.is_empty() {
            md.to_string()
        } else {
            said
        }));
    }
    out
}

/// How a table is copied, from the menu by its Copy button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableAs {
    Csv,
    Markdown,
    Text,
}

/// A table's rows, its header first, as CSV (RFC 4180, a cell with a comma, a quote or
/// a line break in quotes), as a Markdown table, or as plain text in columns.
pub fn table_copy(rows: &[Vec<String>], how: TableAs) -> String {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let cell = |r: &Vec<String>, c: usize| r.get(c).cloned().unwrap_or_default();
    match how {
        TableAs::Csv => rows
            .iter()
            .map(|r| {
                (0..width)
                    .map(|c| {
                        let v = cell(r, c);
                        if v.contains([',', '"', '\n', '\r']) {
                            format!("\"{}\"", v.replace('"', "\"\""))
                        } else {
                            v
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .collect::<Vec<_>>()
            .join("\r\n"),
        TableAs::Markdown => {
            let line = |cells: Vec<String>| format!("| {} |", cells.join(" | "));
            let mut out = Vec::new();
            for (n, r) in rows.iter().enumerate() {
                out.push(line(
                    (0..width).map(|c| cell(r, c).replace('|', "\\|")).collect(),
                ));
                if n == 0 {
                    out.push(line(vec!["---".to_string(); width]));
                }
            }
            out.join("\n")
        }
        TableAs::Text => {
            let wide: Vec<usize> = (0..width)
                .map(|c| {
                    rows.iter()
                        .map(|r| cell(r, c).chars().count())
                        .max()
                        .unwrap_or(0)
                })
                .collect();
            rows.iter()
                .map(|r| {
                    (0..width)
                        .map(|c| {
                            let v = cell(r, c);
                            if c + 1 == width {
                                v
                            } else {
                                let pad = wide[c] - v.chars().count();
                                format!("{v}{}", " ".repeat(pad))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("  ")
                        .trim_end()
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

/// "3 rows" under a table: its rows under the header.
pub fn table_rows(rows: &[Vec<String>]) -> String {
    match rows.len().saturating_sub(1) {
        1 => "1 row".to_string(),
        n => format!("{n} rows"),
    }
}

/// Markdown on one plain line, as a quote over a message shows it: its words without
/// their marks, list marks and rules, its lines run together with spaces, and cut at
/// `QUOTE_MOST` characters with "…".
pub fn one_line(md: &str) -> String {
    let mut out = String::new();
    for line in spoken(&crate::emoji::as_names(md)).lines() {
        let line = line.trim();
        // A rule, or a table's divider, says nothing.
        if line
            .chars()
            .all(|c| matches!(c, '-' | '=' | '_' | '|' | ':' | ' '))
        {
            continue;
        }
        let mut line = line;
        for mark in ["- ", "+ ", "• "] {
            if let Some(rest) = line.strip_prefix(mark) {
                line = rest.trim_start();
                break;
            }
        }
        for mark in ["[ ] ", "[x] ", "[X] "] {
            if let Some(rest) = line.strip_prefix(mark) {
                line = rest.trim_start();
                break;
            }
        }
        for word in line.split(|c: char| c.is_whitespace() || c == '|') {
            if word.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(word);
            if out.chars().count() > QUOTE_MOST {
                let mut cut: String = out.chars().take(QUOTE_MOST).collect();
                cut.push('…');
                return cut;
            }
        }
    }
    out
}

/// Plain words for the Markdown view to show as they are, as a quote's `one_line` is:
/// each ASCII mark escaped, so none of them makes formatting, a link or a tag.
pub fn plain_md(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    for c in text.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// A tool call's title, as its agent named it.
pub fn tool_title(call: Option<&String>, tools: &Tools) -> String {
    call.and_then(|c| tools.get(c))
        .map(|t| t.title.clone())
        .unwrap_or_else(|| "Using a tool".to_string())
}

/// What a tool call is doing, in plain words, as the instance put it, or its title from
/// an instance before it did.
pub fn tool_doing(call: Option<&String>, tools: &Tools) -> String {
    match call.and_then(|c| tools.get(c)) {
        Some(t) if t.awaiting_approval => "Waiting for approval".to_string(),
        Some(t) if !t.doing.is_empty() => t.doing.clone(),
        _ => tool_title(call, tools),
    }
}

/// What a tool call did, in plain words, as the instance put it, or its title from an
/// instance before it did.
pub fn tool_did(call: Option<&String>, tools: &Tools) -> String {
    match call.and_then(|c| tools.get(c)) {
        // The instance writes `did` before the call runs. Only use it for a success.
        Some(t) if matches!(t.status.as_deref(), Some("denied" | "failed" | "cancelled")) => {
            t.title.clone()
        }
        Some(t) if !t.did.is_empty() => t.did.clone(),
        _ => tool_title(call, tools),
    }
}

/// A done turn's fold line: how many steps it took.
pub fn took(n: usize) -> String {
    if n == 1 {
        "Took 1 step".to_string()
    } else {
        format!("Took {n} steps")
    }
}

/// How long a running step has taken, as its line says it: "6s", then "1m 5s".
pub fn step_time(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s}s")
    } else {
        format!("{}m {}s", s / 60, s % 60)
    }
}

/// How a tool call went, as its line marks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    Running,
    Done,
    Failed,
    Denied,
    /// Its turn ended first: cancelled, or never finished in a reply that's kept.
    Stopped,
}

/// How a tool call went: as it finished, or for one nothing finished, running while
/// its reply is written (`live`) and stopped once the reply is kept.
pub fn tool_went(t: &Tool, live: bool) -> Went {
    match t.status.as_deref() {
        Some("done") => Went::Done,
        Some("failed") => Went::Failed,
        Some("denied") => Went::Denied,
        Some("cancelled") => Went::Stopped,
        _ if live => Went::Running,
        _ => Went::Stopped,
    }
}

/// Words that ask the person something, which stay in view though they came mid-turn.
fn asks(text: &str) -> bool {
    text.trim_end().ends_with('?')
}

/// How a reply reads, as a chat does (docs/design.md, "Words in order, steps folded"). Once its turn
/// is done, its words are the answer, wherever they came in the turn, in the order they
/// came: each run of steps between them (its thoughts and tool calls) folds under a line
/// of its own, where it happened. While it works, what it said and did so far are steps,
/// folded under one line that is the latest step. Cards, files, plans, notices and words
/// that ask the person something stay in view, in their places. A turn cut short keeps
/// all it had in view, and so does a person's message.
pub fn parts(m: &Message, tools: &Tools, shows: Shows) -> Vec<Part> {
    let n = m.blocks.len();
    // A subagent's calls and words are drawn inside the call that started it, not here.
    let nested = inside_a_call(m);
    let said =
        |i: usize| m.blocks[i].kind == "text" && !nested[i] && !m.blocks[i].text.trim().is_empty();
    // Whether a block has anything to draw, as the prefs have it.
    let drawn = |i: usize| {
        !nested[i]
            && match m.blocks[i].kind.as_str() {
                "text" => said(i),
                "thought" => shows.thoughts && !m.blocks[i].text.trim().is_empty(),
                "tool" => shows.tools,
                "plan" => !m.blocks[i].text.trim().is_empty(),
                "file" => m.blocks[i].file.is_some(),
                "card" => m.blocks[i].card.is_some(),
                "view" => m.blocks[i].view.is_some(),
                live_views::FOLDED => m.blocks[i].view.is_some(),
                "app" => m.blocks[i].app.is_some(),
                "notice" => true,
                _ => false,
            }
    };
    let all: Vec<usize> = (0..n).filter(|&i| drawn(i)).collect();
    let quiet = |out: Vec<Part>| {
        if !out.is_empty() || m.live {
            return out;
        }
        let top = |&(i, b): &(usize, &Block)| b.kind == "tool" && !nested[i];
        let used = m.blocks.iter().enumerate().filter(top).count();
        match used {
            0 => out,
            1 => {
                let call = m
                    .blocks
                    .iter()
                    .enumerate()
                    .find(top)
                    .and_then(|(_, b)| b.call.as_ref());
                // What it did, in plain words, or its title from an instance before them.
                let words = match call.and_then(|c| tools.get(c)) {
                    Some(t) if t.status.as_deref() == Some("denied") => "Denied".into(),
                    Some(t) if t.status.as_deref() == Some("failed") => "Failed".into(),
                    Some(t) if t.status.as_deref() == Some("cancelled") => "Stopped".into(),
                    Some(t) if !t.did.is_empty() => t.did.clone(),
                    _ => format!("Used {}", tool_title(call, tools)),
                };
                vec![Part::Quiet(words)]
            }
            many => vec![Part::Quiet(format!("Used {many} tools"))],
        }
    };
    if m.role != "agent" || m.cut_short() {
        return quiet(lay_out(m, &all));
    }
    // Words the call after them says as its step (`Tool::said`) aren't the answer's or a
    // step of their own.
    let worded = |i: usize| {
        m.blocks[i].kind == "text"
            && m.blocks[i + 1..]
                .iter()
                .find(|b| b.kind != "thought" && b.parent == m.blocks[i].parent)
                .and_then(|b| b.call.as_ref().filter(|_| b.kind == "tool"))
                .and_then(|c| tools.get(c))
                .is_some_and(|t| t.said)
    };
    // Its last words are the answer's even where a call after them said them, so a turn
    // that ends on a call still has words.
    let last = if m.live {
        None
    } else {
        (0..n).rev().find(|&i| said(i))
    };
    // What stays in view. While the turn runs, words that ask only count once more has
    // come after them, so words still coming don't show and then fold away. Once it's
    // done, its words all do.
    let stays = |i: usize| match m.blocks[i].kind.as_str() {
        "text" if m.live => asks(&m.blocks[i].text) && i + 1 < n,
        "text" => Some(i) == last || m.blocks[i].answer || !worded(i),
        "thought" | "tool" => false,
        _ => true,
    };
    if m.live {
        let kept: Vec<usize> = all.iter().copied().filter(|&i| stays(i)).collect();
        let steps: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| !stays(i) && !worded(i))
            .collect();
        // The plan sits just over the line of the step it's on, whatever came after it,
        // so what's done and what's next is read with it (docs/design.md, "The plan on
        // top").
        let (plans, kept): (Vec<usize>, Vec<usize>) =
            kept.into_iter().partition(|&i| m.blocks[i].kind == "plan");
        let mut out = lay_out(m, &kept);
        out.extend(lay_out(m, &plans));
        let (words, icon) = working_line(m, tools);
        out.push(Part::Fold {
            words,
            icon,
            working: true,
            nth: 0,
            parts: lay_out(m, &steps),
        });
        return out;
    }
    // In the order it came: what stays in view, and each run of steps between, folded
    // under its own line.
    let mut out = Vec::new();
    let mut kept: Vec<usize> = Vec::new();
    let mut steps: Vec<usize> = Vec::new();
    let mut folds = 0;
    let mut fold = |out: &mut Vec<Part>, steps: &mut Vec<usize>| {
        if !steps.is_empty() {
            out.push(Part::Fold {
                words: took(steps.len()),
                icon: String::new(),
                working: false,
                nth: folds,
                parts: lay_out(m, steps),
            });
            folds += 1;
            steps.clear();
        }
    };
    for &i in &all {
        if stays(i) {
            fold(&mut out, &mut steps);
            kept.push(i);
        } else if !worded(i) {
            out.extend(lay_out(m, &kept));
            kept.clear();
            steps.push(i);
        }
    }
    fold(&mut out, &mut steps);
    out.extend(lay_out(m, &kept));
    quiet(out)
}

/// How a reply reads as a pin in the Pinned popover: as in the chat, without the lines its
/// steps fold under, so the pin is what was said (docs/chat.md, "Pinned messages").
pub fn pin_parts(m: &Message, tools: &Tools, shows: Shows) -> Vec<Part> {
    parts(m, tools, shows)
        .into_iter()
        .filter(|part| !matches!(part, Part::Fold { .. }))
        .collect()
}

/// Which of a reply's blocks sit inside a subagent call of the same reply: their
/// parent is the call of one of its tool blocks. A block whose parent isn't there is
/// drawn in the reply, as any other.
fn inside_a_call(m: &Message) -> Vec<bool> {
    inside_a_call_blocks(&m.blocks)
}

fn inside_a_call_blocks(blocks: &[Block]) -> Vec<bool> {
    let calls: HashSet<&str> = blocks
        .iter()
        .filter(|b| b.kind == "tool")
        .filter_map(|b| b.call.as_deref())
        .collect();
    blocks
        .iter()
        .map(|b| b.parent.as_deref().is_some_and(|p| calls.contains(p)))
        .collect()
}

/// What sits inside the subagent call at block `i`: the calls, words and thoughts its
/// subagent made, in order, laid out as a reply's are, with how many there are. Nothing
/// for a call that started no subagent.
pub fn inside(m: &Message, i: usize, shows: Shows) -> (Vec<Part>, usize) {
    let Some(call) = m.blocks.get(i).and_then(|b| b.call.as_deref()) else {
        return (Vec::new(), 0);
    };
    let shown: Vec<usize> = m
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.parent.as_deref() == Some(call))
        .filter(|(_, b)| match b.kind.as_str() {
            "tool" => true,
            "thought" => shows.thoughts && !b.text.trim().is_empty(),
            "text" | "plan" => !b.text.trim().is_empty(),
            "file" => b.file.is_some(),
            "card" => b.card.is_some(),
            "view" => b.view.is_some(),
            "app" => b.app.is_some(),
            _ => false,
        })
        .map(|(j, _)| j)
        .collect();
    let n = shown.len();
    (lay_out(m, &shown), n)
}

/// The blocks `shown`, in order, with words next to each other as one group of
/// bubbles, tool calls next to each other as one run, and two or more pictures next to
/// each other as one stack. Words with pages or files placed `inside` them are one
/// bubble holding them all, and one placed `beside` words goes next to those after it,
/// or else those before it (docs/agents-that-do-things.md, "Where things go in a reply").
fn lay_out(m: &Message, shown: &[usize]) -> Vec<Part> {
    let fit = |i: usize| {
        if m.blocks[i].file.is_some() || m.blocks[i].view.is_some() {
            m.blocks[i].fit
        } else {
            Fit::Across
        }
    };
    let picture =
        |i: usize| fit(i) == Fit::Across && m.blocks[i].file.as_ref().is_some_and(FileRef::image);
    let mut out: Vec<Part> = Vec::new();
    for &i in shown {
        if fit(i) == Fit::Inside {
            match out.last_mut() {
                Some(Part::Held(run)) => run.push(i),
                Some(last @ Part::Bubbles(_)) => {
                    if let Part::Bubbles(run) = std::mem::replace(last, Part::Held(Vec::new())) {
                        *last = Part::Held(run.into_iter().chain([i]).collect());
                    }
                }
                _ => out.push(Part::Held(vec![i])),
            }
            continue;
        }
        if m.blocks[i].kind == "text" {
            if let Some(Part::Held(run)) = out.last_mut() {
                run.push(i);
                continue;
            }
        }
        if picture(i) {
            match out.last_mut() {
                Some(Part::Pictures(run)) => {
                    run.push(i);
                    continue;
                }
                Some(last) => {
                    if let Part::Block(j) = *last {
                        if picture(j) {
                            *last = Part::Pictures(vec![j, i]);
                            continue;
                        }
                    }
                }
                None => {}
            }
        }
        match (m.blocks[i].kind.as_str(), out.last_mut()) {
            ("text", Some(Part::Bubbles(run))) | ("tool", Some(Part::Tools(run))) => run.push(i),
            ("text", _) => out.push(Part::Bubbles(vec![i])),
            ("tool", _) => out.push(Part::Tools(vec![i])),
            _ => out.push(Part::Block(i)),
        }
    }
    // Pages or files inside no words are each on their own, as across.
    let worded = |run: &[usize]| run.iter().any(|&i| m.blocks[i].kind == "text");
    let mut held = Vec::with_capacity(out.len());
    for part in out {
        match part {
            Part::Held(run) if !worded(&run) => held.extend(run.into_iter().map(Part::Block)),
            other => held.push(other),
        }
    }
    // One beside words goes next to those after it, or else before it.
    let mut out: Vec<Part> = Vec::with_capacity(held.len());
    let mut parts = held.into_iter().peekable();
    while let Some(part) = parts.next() {
        let item = match part {
            Part::Block(i) if fit(i) == Fit::Beside => i,
            other => {
                out.push(other);
                continue;
            }
        };
        if let Some(Part::Bubbles(_)) = parts.peek() {
            if let Some(Part::Bubbles(words)) = parts.next() {
                out.push(Part::Beside { item, words });
            }
        } else if let Some(Part::Bubbles(_)) = out.last() {
            if let Some(Part::Bubbles(words)) = out.pop() {
                out.push(Part::Beside { item, words });
            }
        } else {
            out.push(Part::Block(item));
        }
    }
    out
}

/// The most characters of a reply's first line its "working" line takes.
const WORKING_MOST: usize = 160;

/// Which step a running turn is on, for its live timer: a new block, a running
/// call (unchanged as updates reword it), or thinking after a call has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
enum StepKey {
    Start,
    Block(usize),
    Call(String),
    AfterCall(String),
}

/// The step a running turn is on, in a line, with its kind of step when it's a call
/// ("" otherwise): the first line of what it last said, the tool it last called, or
/// that it's thinking.
fn working_line(m: &Message, tools: &Tools) -> (String, String) {
    let (words, icon, _) = working_state(&m.blocks, tools);
    (words, icon)
}

fn working_step(blocks: &[Block], tools: &Tools) -> StepKey {
    working_state(blocks, tools).2
}

fn working_state(blocks: &[Block], tools: &Tools) -> (String, String, StepKey) {
    // While a subagent works, the line is its call, not what it says or does inside.
    let nested = inside_a_call_blocks(blocks);
    for (i, b) in blocks.iter().enumerate().rev().filter(|(i, _)| !nested[*i]) {
        match b.kind.as_str() {
            "text" => {
                if let Some(line) = b.text.lines().map(str::trim).find(|l| !l.is_empty()) {
                    // More than the line can show is cut here: the whole of a long one
                    // would be shaped again at every frame, only to be truncated.
                    let words = match line.char_indices().nth(WORKING_MOST) {
                        Some((end, _)) => format!("{}…", &line[..end]),
                        None => line.to_string(),
                    };
                    return (words, String::new(), StepKey::Block(i));
                }
            }
            // A call while it runs; once it has ended, with nothing after it yet, the
            // agent is thinking about what it gave, though no thoughts stream.
            "tool" => {
                let call = b.call.clone().unwrap_or_default();
                let ended = b
                    .call
                    .as_ref()
                    .and_then(|c| tools.get(c))
                    .is_some_and(|t| tool_went(t, true) != Went::Running);
                if ended {
                    return (
                        THINKING.to_string(),
                        "think".to_string(),
                        StepKey::AfterCall(call),
                    );
                }
                return (
                    format!("{}…", tool_doing(b.call.as_ref(), tools)),
                    tool_icon(b.call.as_ref(), tools),
                    StepKey::Call(call),
                );
            }
            "thought" => {
                return (
                    thought_line(&b.text),
                    "think".to_string(),
                    StepKey::Block(i),
                )
            }
            _ => {}
        }
    }
    (THINKING.to_string(), "think".to_string(), StepKey::Start)
}

/// The working line while the agent thinks with nothing to say what about.
const THINKING: &str = "Thinking";

/// The most characters of a thought's first sentence its working line takes.
const THOUGHT_MOST: usize = 60;

/// What the agent is thinking about, in one short line, from its thoughts as they
/// stream: the newest of the bold headings Claude's summarised thoughts start each
/// part with ("**Checking the CI run**"), or else the first sentence of their newest
/// part, cut at about 60 characters. Never more of the thought than that.
pub fn thought_line(text: &str) -> String {
    let mut heading = None;
    let mut part = "";
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        part = para;
        let first = para.lines().next().unwrap_or("").trim();
        if let Some(h) = first
            .strip_prefix("**")
            .and_then(|r| r.split_once("**"))
            .map(|(h, _)| h.trim())
            .filter(|h| !h.is_empty())
        {
            heading = Some(h);
        }
    }
    let line = match heading {
        Some(h) => h.trim_end_matches(['.', ':', '…']).to_string(),
        None => {
            let flat = part.split_whitespace().collect::<Vec<_>>().join(" ");
            let flat = flat.replace("**", "");
            let end = flat
                .char_indices()
                .find(|&(i, c)| {
                    matches!(c, '.' | '!' | '?')
                        && flat[i + c.len_utf8()..]
                            .chars()
                            .next()
                            .is_none_or(char::is_whitespace)
                })
                .map(|(i, _)| i)
                .unwrap_or(flat.len());
            flat[..end].trim().to_string()
        }
    };
    if line.is_empty() {
        return THINKING.to_string();
    }
    match line.char_indices().nth(THOUGHT_MOST) {
        Some((cut, _)) => {
            // At a word, where there's one in the last third.
            let head = &line[..cut];
            let at = head.rfind(' ').filter(|&i| i > cut * 2 / 3).unwrap_or(cut);
            format!("{}…", head[..at].trim_end())
        }
        None => line,
    }
}

/// A tool call's kind of step, for the icon before its words, as the instance put it,
/// or "" from an instance before it did.
pub fn tool_icon(call: Option<&String>, tools: &Tools) -> String {
    call.and_then(|c| tools.get(c))
        .map(|t| t.icon.clone())
        .unwrap_or_default()
}

/// Where a bubble sits in its group of bubbles from the same sender, one after another:
/// whether one comes just before it and just after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Joined {
    pub above: bool,
    pub below: bool,
}

impl Joined {
    /// The bubble at `i` of a group of `n`.
    pub fn at(i: usize, n: usize) -> Joined {
        Joined {
            above: i > 0,
            below: i + 1 < n,
        }
    }
}

/// A bubble's corners, as radii: top left, top right, bottom right, bottom left.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corners {
    pub tl: f32,
    pub tr: f32,
    pub br: f32,
    pub bl: f32,
}

/// The corners of a bubble, the person's own (`mine`) on the right or an agent's on the
/// left. The corners on the sender's side are smaller where the bubble joins another,
/// as a messaging app's are: every bubble but the last at the bottom, and every bubble but
/// the first at the top. An agent's first is small at the top anyway, its corner by the
/// thread squared off as a speech bubble's tail.
pub fn corners(mine: bool, joined: Joined) -> Corners {
    use crate::tokens::radius::{BUBBLE, BUBBLE_JOINED};
    let top = if joined.above || !mine {
        BUBBLE_JOINED
    } else {
        BUBBLE
    };
    let bottom = if joined.below { BUBBLE_JOINED } else { BUBBLE };
    if mine {
        Corners {
            tl: BUBBLE,
            tr: top,
            br: bottom,
            bl: BUBBLE,
        }
    } else {
        Corners {
            tl: top,
            tr: BUBBLE,
            br: BUBBLE,
            bl: bottom,
        }
    }
}

/// How each of the chat's rows joins the ones beside it (`None` for a row that isn't a
/// message): the person's messages next to each other, each with words, are one group,
/// and so are those another agent sent with message_agent, each its own sender's, and
/// those someone else wrote on a chat app, each their own. An agent's reply joins only
/// its own bubbles (`parts`). A watch's lines one after another join too, so they stack
/// tight.
pub fn person_joins(rows: &[Option<&Message>]) -> Vec<Joined> {
    let sender = |m: &Message| {
        if watch::line_of(m).is_some() {
            return Some(String::from("loom:watch"));
        }
        (m.role == "person"
            && m.blocks
                .iter()
                .any(|b| b.kind == "text" && !b.text.trim().is_empty()))
        .then(|| match (m.theirs(), &m.from_agent) {
            (Some(who), _) => format!("chat:{}", who.key()),
            (None, Some(agent)) => format!("agent:{agent}"),
            (None, None) => String::from("person"),
        })
    };
    let senders: Vec<Option<String>> = rows.iter().map(|r| r.and_then(sender)).collect();
    (0..rows.len())
        .map(|i| {
            let Some(me) = &senders[i] else {
                return Joined::default();
            };
            Joined {
                above: i > 0 && senders[i - 1].as_ref() == Some(me),
                below: senders.get(i + 1).and_then(Option::as_ref) == Some(me),
            }
        })
        .collect()
}

/// How the chat's rows moved from `old` to `new`, by their ids, so the list keeps the
/// rows it has and the place being read: `drop` rows gone from the start, `front` new
/// ones before the rows kept, then `kept` rows that stay, in order. Rows after those are
/// replaced. None when none stay, as for another chat.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shift {
    pub drop: usize,
    pub front: usize,
    pub kept: usize,
}

pub fn shift<T: PartialEq>(old: &[T], new: &[T]) -> Option<Shift> {
    let first = old.first()?;
    let (drop, front) = match new.iter().position(|k| k == first) {
        Some(front) => (0, front),
        None => (old.iter().position(|k| Some(k) == new.first())?, 0),
    };
    let kept = old[drop..]
        .iter()
        .zip(&new[front..])
        .take_while(|(a, b)| a == b)
        .count();
    Some(Shift { drop, front, kept })
}

impl Shift {
    /// Where the row at `ix` of the old rows is in the new, with how far into it, for a
    /// place in the list: a row that's gone leaves the place at the first row kept.
    pub fn place(&self, ix: usize, into: f32) -> (usize, f32) {
        if ix < self.drop {
            (self.front, 0.0)
        } else {
            (ix - self.drop + self.front, into)
        }
    }
}

/// How long a pause between messages has a time line drawn across the chat.
pub const LINE_GAP_MS: i64 = 30 * 60 * 1000;

/// How one of the chat's rows sits among the rows around it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Flow {
    pub joined: Joined,
    /// A time line goes above it: it's the chat's first message, or it came on a new
    /// day or after a pause of [`LINE_GAP_MS`] or more.
    pub line: bool,
    /// A reply that has its agent's name above it: the first reply since the last time
    /// line. The rest of a stretch go without, since the name would say nothing new.
    pub head: bool,
    /// Someone else's message from a chat app that has their name above it: their first
    /// since the last time line, or since someone else on the chat app wrote. The rest
    /// of their stretch go without, as an agent's replies do.
    pub named: bool,
    /// A reply to another agent's message just before it (message_agent): that agent's
    /// name, as its answer went back to it.
    pub sent_back: Option<String>,
}

/// How each of the chat's rows sits among the rows around it (`None` for a row that
/// isn't a message). `day` gives the day a time falls on, in the person's own time zone.
/// Bubbles don't join across a time line. A message still waiting in the outbox has
/// no time line of its own.
pub fn flow(rows: &[Option<&Message>], day: impl Fn(i64) -> i64) -> Vec<Flow> {
    let joins = person_joins(rows);
    let mut out: Vec<Flow> = joins
        .into_iter()
        .map(|joined| Flow {
            joined,
            ..Flow::default()
        })
        .collect();
    let mut last: Option<i64> = None;
    let mut replied = false;
    // Who on a chat app wrote last since the time line.
    let mut outsider: Option<&str> = None;
    for (i, row) in rows.iter().enumerate() {
        let Some(m) = row else { continue };
        // A reply still being written has no time yet (`i64::MAX`, so it sorts last). It
        // would otherwise start a time line of its own, an empty one, with its agent's
        // name again, both gone once it's done.
        if !m.queued && m.at > 0 && m.at != i64::MAX {
            let line = match last {
                None => true,
                Some(t) => m.at - t >= LINE_GAP_MS || day(m.at) != day(t),
            };
            if line {
                out[i].line = true;
                out[i].joined.above = false;
                if i > 0 {
                    out[i - 1].joined.below = false;
                }
                replied = false;
                outsider = None;
            }
            last = Some(m.at);
        }
        if let Some(who) = m.theirs().filter(|_| !m.deleted) {
            out[i].named = outsider != Some(who.key());
            outsider = Some(who.key());
        }
        // A deleted reply's mark doesn't take its agent's name from the next, and a
        // line from loom across the chat is no one's reply.
        if m.role != "person" && m.role != "loom" && !m.deleted {
            out[i].head = !replied;
            replied = true;
            // An answer to the agent's message just before it, which went back to it.
            if !m.live {
                let before = rows[..i].iter().rev().flatten().next();
                if let Some(asker) = before
                    .filter(|b| b.role == "person")
                    .and_then(|b| b.from_agent.clone())
                {
                    out[i].sent_back = Some(asker);
                }
            }
        }
    }
    out
}

/// A reply still being written: its run's tool calls among the blocks the deltas built.
/// A delta for a block past the end fills the gap with empty blocks, so the words after a
/// call come at their own place; each call goes in its gap, at the block tool.started
/// named, and words written after it come after it. A call with no block, from an older
/// instance, or whose place has something else, goes on the end.
fn place_tools<'a>(blocks: &mut Vec<Block>, tools: impl Iterator<Item = &'a Tool>) {
    let mut have: HashSet<String> = blocks.iter().filter_map(|b| b.call.clone()).collect();
    for t in tools {
        if !have.insert(t.call.clone()) {
            continue;
        }
        let mut b = Block::text("tool", String::new());
        b.call = Some(t.call.clone());
        b.parent = t.parent.clone();
        match t.block {
            Some(i) => {
                while blocks.len() <= i {
                    blocks.push(Block::text("", String::new()));
                }
                let gap = &blocks[i];
                if gap.call.is_none()
                    && gap.card.is_none()
                    && gap.file.is_none()
                    && gap.text.is_empty()
                {
                    blocks[i] = b;
                } else {
                    blocks.push(b);
                }
            }
            None => blocks.push(b),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tool {
    pub call: String,
    pub run: String,
    pub title: String,
    pub status: Option<String>,
    pub awaiting_approval: bool,
    /// Its block in the reply, as tool.started says: where a reply still being written
    /// draws it among its words.
    pub block: Option<usize>,
    /// The subagent call it sits inside, as tool.started says.
    pub parent: Option<String>,
    /// Its step in plain words, as the instance put it (server/steps.calx): the tool's
    /// name, what it's doing and what it did. Empty from an instance before them.
    pub name: String,
    pub doing: String,
    pub did: String,
    /// Its words came from all the agent said just before it, which the steps leave out.
    pub said: bool,
    /// Its kind of step, for the icon before its words, as the instance put it
    /// (server/steps.calx, `KINDS`): `command`, `script`, `web`, `device`… Empty from an
    /// instance before them.
    pub icon: String,
    /// For a message_agent call, who it asked, where, and once answered, the answer
    /// (protocol.md, "Tool calls").
    pub asked: Option<Asked>,
}

/// A message_agent call's message in the other agent's chat with the person, and its
/// answer there, as `asked` on the call says.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Asked {
    /// The agent asked, by id.
    pub agent: String,
    pub conversation: String,
    pub message: String,
    pub text: String,
    /// `done`, `failed` or `cancelled` once it's answered; `None` while it waits or runs.
    pub status: Option<String>,
    pub answer: String,
}

impl Asked {
    fn of(v: &Value) -> Option<Asked> {
        if !v.is_object() {
            return None;
        }
        Some(Asked {
            agent: s(v, "agent"),
            conversation: s(v, "conversation"),
            message: s(v, "message"),
            text: s(v, "text"),
            status: v.get("status").and_then(Value::as_str).map(str::to_string),
            answer: v.get("reply").map(|r| s(r, "text")).unwrap_or_default(),
        })
    }
}

/// The tool calls, in order, and found by call: a reply's tool blocks look theirs up
/// each frame, and a heavy user has thousands.
#[derive(Clone, Default, Debug)]
pub struct Tools {
    list: Vec<Tool>,
    by_call: HashMap<String, usize>,
}

impl Tools {
    pub fn new(list: Vec<Tool>) -> Tools {
        let by_call = list
            .iter()
            .enumerate()
            .map(|(i, t)| (t.call.clone(), i))
            .collect();
        Tools { list, by_call }
    }

    pub fn get(&self, call: &str) -> Option<&Tool> {
        self.by_call.get(call).map(|&i| &self.list[i])
    }
}

impl std::ops::Deref for Tools {
    type Target = [Tool];

    fn deref(&self) -> &[Tool] {
        &self.list
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub call: String,
    pub run: String,
    /// Resolved when shown: in a group this can differ from the selected agent.
    pub requester: Option<String>,
    /// The kind of tool it is, as `tool.started` says: `execute`, `delete`, `other`…
    pub kind: String,
    pub title: String,
    /// What the card shows of the call, as the core shaped it (`core/asks.calx`).
    pub shown: Shown,
    pub can_always: bool,
    /// Loom counts it risky: Allow is held, not clicked (`Hold`).
    pub risky: bool,
    /// How the person answered it here, while the instance hasn't said yet: allowed,
    /// and always.
    pub answered: Option<(bool, bool)>,
    /// A secret's first use in a place, which the chat asks with the call it would
    /// make (`model/vault.rs`).
    pub secret: Option<vault::FirstUse>,
    /// What its buttons say in place of Allow and Deny, where the instance names
    /// them, as a new topic's Fresh session and Keep here.
    pub yes: Option<String>,
    pub no: Option<String>,
    /// For a worker's call, its job and its lead's chat, where the question shows; for a
    /// view's tool call, the view's title and its chat.
    pub worker: Option<(String, String)>,
}

/// What an approval's card shows of the call: what kind of call it is, its arguments as
/// labelled lines, how many more there were, the command or script it runs, and
/// everything for Details.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Shown {
    /// `script`, `mcp`, `plugin`, `device`, `install`, or empty.
    pub what: String,
    pub lines: Vec<AskLine>,
    pub more: u64,
    pub code: String,
    pub raw: String,
    /// What it does in plain words, and where it goes, small ("acta · search").
    pub title: String,
    pub place: String,
    /// The services it reaches, at most two.
    pub badges: Vec<Badge>,
    /// What loom knows it does: `reads`, `changes`, `deletes` or `runs`, and how the
    /// card says it, or both empty.
    pub effect: (String, String),
    /// The tools it runs, and how many more there were than these.
    pub steps: Vec<Step>,
    pub steps_more: u64,
    /// Why the agent makes the call, in its own words.
    pub reason: String,
}

/// One of what a call is given, on its card: what it is and its value. A value that was
/// an id the instance named (LOO-514) is the name, with the `id`, for hover, what it's
/// the id of (`agent`, `routine`, `conversation`, …), for the mark before it, and an
/// agent's thread colour.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct AskLine {
    pub label: String,
    pub value: String,
    pub id: String,
    pub kind: String,
    pub color: String,
}

impl AskLine {
    fn of(v: &Value) -> AskLine {
        AskLine {
            label: s(v, "label"),
            value: s(v, "value"),
            id: s(v, "id"),
            kind: s(v, "kind"),
            color: s(v, "color"),
        }
    }
}

/// A service's badge on a card (`shared/badge.calx`): its initial on one of the thread
/// colours, by name, or an MCP server's own icon, a file's SHA-256, with the one it gave
/// for a dark background when it gave one.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Badge {
    pub name: String,
    pub initial: String,
    pub color: String,
    pub icon: String,
    pub icon_dark: String,
}

impl Badge {
    pub fn of(v: &Value) -> Option<Badge> {
        let name = s(v, "name");
        if name.is_empty() {
            return None;
        }
        Some(Badge {
            initial: s(v, "initial"),
            color: s(v, "color"),
            icon: s(v, "icon"),
            icon_dark: s(v, "icon_dark"),
            name,
        })
    }

    /// The icon it's drawn with in the theme, or "" for its initial.
    pub fn icon_for(&self, dark: bool) -> &str {
        if dark && !self.icon_dark.is_empty() {
            &self.icon_dark
        } else {
            &self.icon
        }
    }

    /// Every icon it has, for fetching.
    fn icons(&self) -> impl Iterator<Item = &String> {
        [&self.icon, &self.icon_dark]
            .into_iter()
            .filter(|i| !i.is_empty())
    }
}

/// One tool a call runs: what it does, the service it reaches, a few of its arguments
/// as chips, and how many more it was given.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Step {
    pub title: String,
    pub badge: Option<Badge>,
    pub chips: Vec<(String, String)>,
    pub more: u64,
}

impl Shown {
    /// From the core's `shown`, or, for a question kept before the core shaped them,
    /// its `detail` as it came, for Details.
    fn of(a: &Value) -> Shown {
        let Some(v) = a.get("shown") else {
            let raw = match a.get("detail") {
                Some(Value::String(d)) => d.clone(),
                Some(Value::Null) | None => String::new(),
                Some(other) => serde_json::to_string_pretty(other).unwrap_or_default(),
            };
            return Shown {
                raw,
                title: s(a, "title"),
                ..Shown::default()
            };
        };
        let pairs = |v: Option<&Value>| -> Vec<(String, String)> {
            v.and_then(Value::as_array)
                .map(|ls| ls.iter().map(|l| (s(l, "label"), s(l, "value"))).collect())
                .unwrap_or_default()
        };
        let effect = v.get("effect").unwrap_or(&Value::Null);
        Shown {
            what: s(v, "what"),
            lines: v
                .get("lines")
                .and_then(Value::as_array)
                .map(|ls| ls.iter().map(AskLine::of).collect())
                .unwrap_or_default(),
            more: v.get("more").and_then(Value::as_u64).unwrap_or(0),
            code: s(v, "code"),
            raw: s(v, "raw"),
            // A question shaped before the core said its title keeps the one it came with.
            title: Some(s(v, "title"))
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| s(a, "title")),
            place: s(v, "place"),
            badges: v
                .get("badges")
                .and_then(Value::as_array)
                .map(|bs| bs.iter().filter_map(Badge::of).collect())
                .unwrap_or_default(),
            effect: (s(effect, "kind"), s(effect, "words")),
            steps: v
                .get("steps")
                .and_then(Value::as_array)
                .map(|ss| {
                    ss.iter()
                        .map(|st| Step {
                            title: s(st, "title"),
                            badge: st.get("badge").and_then(Badge::of),
                            chips: pairs(st.get("chips")),
                            more: st.get("more").and_then(Value::as_u64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            steps_more: v.get("steps_more").and_then(Value::as_u64).unwrap_or(0),
            reason: s(v, "reason"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Run {
    pub id: String,
    pub conversation: String,
    pub agent: String,
    pub message: String,
    /// A routine's quiet run, or a step of its flow: the chat shows only what its agent
    /// posts, never the run itself.
    pub quiet: bool,
}

/// What an agent's thread shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Idle,
    Thinking,
    Writing,
    Tool,
    Waiting,
    Failed,
}

/// Where the connection to the instance is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Conn {
    Starting,
    Connecting,
    Live,
    Offline(u64),
    SignedOut,
    UpdateNeeded,
}

/// A message waiting for its agent to finish (protocol.md, "The queue").
#[derive(Clone, Debug, PartialEq)]
pub struct QueueItem {
    pub id: String,
    pub text: String,
    pub files: usize,
    pub steered: bool,
}

/// A worker an agent in Background mode started (protocol.md, "Background mode").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Worker {
    pub id: String,
    pub agent: String,
    pub job: String,
    /// `running`, `waiting`, `done`, `failed` or `stopped`.
    pub state: String,
    /// How long it had run when the instance said, and when that was here (ms).
    pub ms: i64,
    pub seen: i64,
    pub at: i64,
    /// `folder`, `worktree` or `computer`.
    pub place: String,
    pub lead: String,
    /// What it asked its lead, while it waits.
    pub asked: String,
}

impl Worker {
    fn of(w: &Value, now: i64) -> Worker {
        Worker {
            id: s(w, "id"),
            agent: s(w, "agent"),
            job: s(w, "job"),
            state: s(w, "state"),
            ms: w.get("ms").and_then(Value::as_i64).unwrap_or(0),
            seen: now,
            at: w.get("at").and_then(Value::as_i64).unwrap_or(0),
            place: w
                .pointer("/place/kind")
                .and_then(Value::as_str)
                .unwrap_or("folder")
                .to_string(),
            lead: s(w, "lead"),
            asked: s(w, "asked"),
        }
    }

    /// Whether it's still at work: running, or waiting on its lead.
    pub fn open(&self) -> bool {
        self.state == "running" || self.state == "waiting"
    }

    /// How long it's run by `now`, in ms.
    pub fn ran(&self, now: i64) -> i64 {
        if self.state == "running" {
            self.ms + (now - self.seen).max(0)
        } else {
            self.ms
        }
    }
}

/// How the worker a handed-on turn's line names stands (docs/agents.md, "The lead and
/// its workers"): what the line says after "Carried on in the background".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Handed {
    /// Not among the workers this app has heard of, as one that ended over a day ago.
    Unknown,
    /// Running or waiting on its lead: the line has Peek.
    Working,
    /// Ended `done`, `failed` or `stopped`, and how long it ran, in ms.
    Ended(String, i64),
}

impl Handed {
    /// How `id` stands among `workers`.
    pub fn of(workers: &[Worker], id: &str) -> Handed {
        match workers.iter().find(|w| w.id == id) {
            None => Handed::Unknown,
            Some(w) if w.open() => Handed::Working,
            Some(w) => Handed::Ended(w.state.clone(), w.ms),
        }
    }
}

/// Whether a reply is nothing but lines saying its turn went on in the background:
/// loom's words, not the agent's, which the chat draws across the column with no
/// thread or name of the agent's beside them.
pub fn only_handed(m: &Message, parts: &[Part]) -> bool {
    !parts.is_empty()
        && parts.iter().all(|p| {
            matches!(p, Part::Block(i) if m.blocks[*i].kind == "notice" && m.blocks[*i].worker.is_some())
        })
}
/// An agent's workers' limits, as `worker.list` says: how many at once, and the
/// day's tokens used and allowed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorkerRoom {
    pub most: i64,
    pub tokens_today: i64,
    pub budget: Budget,
}

/// A worker's newest steps and what it's said, as `worker.peek` gives them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peek {
    pub worker: String,
    pub steps: Vec<String>,
    pub words: String,
}

/// An agent's browser, as `browser.state` says it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Browser {
    pub open: bool,
    /// Whether the person has taken it over.
    pub person: bool,
    /// What the agent asked the person for, while it waits. A secret it asks for is a
    /// card in its reply (`CardBody::SecretAsk`).
    pub asked: String,
    /// Whether what the person does in it is recorded, to teach the agent a task, and
    /// how many steps the recording has.
    pub recording: bool,
    pub steps: i64,
}

/// The newest picture of the watched browser's page.
#[derive(Clone, Debug)]
pub struct PageFrame {
    pub jpeg: Vec<u8>,
    pub width: f32,
    pub height: f32,
    /// Counts up with each frame, so the window decodes only a new one.
    pub seq: u64,
}

/// One device that's behind, or whose update is under way or failed, as the first
/// core says it (`core.updates`): the app itself (`device` "app"), a server, by its
/// folder, or one of a server's brains (`brain`, its program's name, and `name`, the
/// name people know it by). The core decides all of it; the update icon and its popup
/// draw it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Behind {
    pub device: String,
    pub app: bool,
    pub brain: String,
    pub name: String,
    pub version: String,
    pub latest: String,
    /// This person may update it.
    pub may: bool,
    /// It can update itself where it runs, and why not when it can't.
    pub can: bool,
    pub why: String,
    /// Its update under way: asked, downloading, waiting, restarting or failed.
    pub state: String,
    pub error: String,
    /// A server in a container, whose updater swaps it: Update opens its steps.
    pub container: bool,
    /// In a container, the step its update is at: backup, pull, wait, switch or check.
    pub step: String,
    /// Its updater went back to the release before, which `error` says.
    pub back: bool,
}

impl Behind {
    fn of(v: &Value) -> Behind {
        Behind {
            device: s(v, "device"),
            app: s(v, "kind") == "app",
            brain: if s(v, "kind") == "brain" {
                s(v, "brain")
            } else {
                String::new()
            },
            name: s(v, "name"),
            version: s(v, "version"),
            latest: s(v, "latest"),
            may: v.get("may").and_then(Value::as_bool) == Some(true),
            can: v.get("can").and_then(Value::as_bool) != Some(false),
            why: s(v, "why"),
            state: s(v, "state"),
            error: s(v, "error"),
            container: v.get("container").and_then(Value::as_bool) == Some(true),
            step: s(v, "step"),
            back: v.get("back").and_then(Value::as_bool) == Some(true),
        }
    }
}

/// One of this server's brains with a newer version, or whose update is under way or
/// failed, as its core says it (`core.server`'s `brains`, from `acp.updates`): only an
/// owner or admin hears of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrainBehind {
    pub name: String,
    pub version: String,
    pub latest: String,
    /// Its update under way: asked, waiting, downloading or failed; empty while it's
    /// only behind.
    pub state: String,
    pub why: String,
}

impl BrainBehind {
    fn of(v: &Value) -> BrainBehind {
        let update = v.get("update").cloned().unwrap_or(Value::Null);
        BrainBehind {
            name: s(v, "name"),
            version: s(v, "version"),
            latest: s(v, "latest"),
            state: s(&update, "state"),
            why: s(&update, "why"),
        }
    }

    /// Whether it can be updated now: nothing under way, or the last try failed.
    pub fn offered(&self) -> bool {
        matches!(self.state.as_str(), "" | "failed")
    }
}

/// The instance's version against loom's newest release, as the core says it
/// (`core.server`): the core decides whether it's behind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerVersion {
    pub loom: String,
    pub latest: String,
    pub behind: bool,
}

/// An update of the instance under way, as `instance.update` says it: its state
/// (downloading, waiting, restarting, failed or latest), the release and why it failed.
/// In a container, where its updater swaps it, the step it's at and each step's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerUpdate {
    pub state: String,
    pub version: String,
    pub why: String,
    pub container: bool,
    /// backup, pull, wait, switch, check, or done.
    pub step: String,
    /// The release it ran before.
    pub from: String,
    pub steps: Vec<UpdateStep>,
    /// Its updater went back to `from`, which `why` says.
    pub back: bool,
    /// The release's notes, for the steps' sheet and What's new.
    pub release: Option<whatsnew::Release>,
}

/// One step of an update in a container, as the instance lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UpdateStep {
    /// backup, pull, wait, switch or check.
    pub step: String,
    /// done, now, failed or later.
    pub state: String,
    /// The backup's file name, or what runs while it waits.
    pub detail: String,
}

impl ServerUpdate {
    fn of(v: &Value) -> ServerUpdate {
        let steps = v
            .get("steps")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| UpdateStep {
                        step: s(x, "step"),
                        state: s(x, "state"),
                        detail: s(x, "detail"),
                    })
                    .collect()
            })
            .unwrap_or_default();
        ServerUpdate {
            state: s(v, "state"),
            version: s(v, "version"),
            why: s(v, "why"),
            container: v.get("container").and_then(Value::as_bool) == Some(true),
            step: s(v, "step"),
            from: s(v, "from"),
            steps,
            back: v.get("back").and_then(Value::as_bool) == Some(true),
            release: v
                .get("release")
                .filter(|r| r.is_object())
                .map(whatsnew::Release::of),
        }
    }

    /// Whether an update in a container is going: not failed, nor done.
    pub fn container_going(&self) -> bool {
        self.container && !self.step.is_empty() && self.state != "failed" && self.step != "done"
    }
}

/// What `instance.updates` said: whether the instance updates itself, whether this
/// person may update it (an owner or admin) or turn that on (the owner), and whether
/// it can, with why not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Updates {
    pub auto: bool,
    pub may: bool,
    pub owner: bool,
    pub can: bool,
    pub why: String,
    /// It runs in a container, whose updater swaps it.
    pub container: bool,
    /// Its updater is there.
    pub updater: bool,
    /// With none, the compose service to add for it.
    pub add_updater: String,
}

/// A line of Free up space's popup: what goes, and the room it frees.
pub type SpaceLine = (String, i64);

/// What Free up space found (`core.space`, docs/updates.md "Room on the disk"): how full the
/// server's disk is, the server's container images loom no longer needs and this app's
/// old downloaded updates, each with the room it frees, and once Remove has gone, the
/// room that freed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Space {
    pub disk_free: Option<i64>,
    pub disk_total: Option<i64>,
    pub images: Vec<(String, i64)>,
    pub downloads: Vec<(String, i64)>,
    /// Why the server's images couldn't be looked at, or "".
    pub error: String,
    pub freed: Option<i64>,
}

impl Space {
    fn of(f: &Value) -> Space {
        let list = |k: &str, name: &str| -> Vec<(String, i64)> {
            f.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .map(|i| {
                            (
                                s(i, name),
                                i.get("size").and_then(Value::as_i64).unwrap_or(0),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let int = |k: &str| f.get(k).and_then(Value::as_i64);
        let free = f.get("free").and_then(Value::as_bool) == Some(true);
        Space {
            disk_free: int("disk_free"),
            disk_total: int("disk_total"),
            images: list("images", "name"),
            downloads: list("downloads", "version"),
            error: s(f, "images_error"),
            freed: free.then(|| int("freed").unwrap_or(0) + int("downloads_freed").unwrap_or(0)),
        }
    }

    /// The room removing it all frees.
    pub fn total(&self) -> i64 {
        self.images
            .iter()
            .chain(self.downloads.iter())
            .map(|(_, n)| n)
            .sum()
    }

    /// What the popup lists, in its two parts: the server's, with loom's own server
    /// images on one line and the computers' on another, and this computer's, the app's
    /// old updates on one line. Each line with the room it frees.
    pub fn lines(&self) -> (Vec<SpaceLine>, Vec<SpaceLine>) {
        let mut server = Vec::new();
        let (mut tags, mut tags_size) = (Vec::new(), 0);
        let (mut computers, mut computers_size) = (0, 0);
        for (name, size) in &self.images {
            match name.strip_prefix("ghcr.io/aaen-studios/loom:") {
                Some(tag) => {
                    tags.push(tag.to_string());
                    tags_size += size;
                }
                None => {
                    computers += 1;
                    computers_size += size;
                }
            }
        }
        if !tags.is_empty() {
            server.push((format!("loom {}", tags.join(", ")), tags_size));
        }
        if computers > 0 {
            server.push((plural(computers, "Old computer image"), computers_size));
        }
        let mut here = Vec::new();
        if !self.downloads.is_empty() {
            let size = self.downloads.iter().map(|(_, n)| n).sum();
            here.push((plural(self.downloads.len(), "Old app update"), size));
        }
        (server, here)
    }
}

fn plural(n: usize, what: &str) -> String {
    if n == 1 {
        what.to_string()
    } else {
        format!("{what}s ({n})")
    }
}

/// `n` bytes, as a person reads them, as `shared/space.calx` says them: "1.6 GB",
/// "376 MB".
pub fn size_text(n: i64) -> String {
    if n >= 1_000_000_000 {
        let tenths = (n + 50_000_000) / 100_000_000;
        return format!("{}.{} GB", tenths / 10, tenths % 10);
    }
    if n >= 1_000_000 {
        return format!("{} MB", (n + 500_000) / 1_000_000);
    }
    if n >= 1000 {
        return format!("{} KB", (n + 500) / 1000);
    }
    format!("{} bytes", n.max(0))
}

/// One of the person's devices signed in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// When it was last connected (Unix ms), or 0 for never.
    pub seen: i64,
    pub online: bool,
}

/// A device asking to be added to the account (protocol.md, "Adding a device").
#[derive(Clone, Debug, PartialEq)]
pub struct LinkAsk {
    pub id: String,
    pub name: String,
    pub kind: String,
    /// The four digits the new device shows too.
    pub check: String,
    pub expires: i64,
}

/// Files a person picked, dropped or pasted into a view, going up as the composer's
/// do (`file.upload`): what takes them (a `files` act's spec: the view's `key`, the
/// `node`, and where they go, `to`), each file's path here, and each once it's up,
/// as the core gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewUpload {
    pub message: String,
    pub view: String,
    pub spec: Value,
    pub paths: Vec<String>,
    pub got: Vec<Option<Value>>,
    pub failed: usize,
}

impl ViewUpload {
    /// The files that went up, as a view gets them: `{file, name, mime, size, w, h}`.
    pub fn files(&self) -> Vec<Value> {
        self.got
            .iter()
            .flatten()
            .map(|f| {
                let mut g = json!({"file": s(f, "file"), "name": s(f, "name"), "mime": s(f, "mime"), "size": f.get("size").and_then(Value::as_i64).unwrap_or(0)});
                if let (Some(w), Some(h)) = (f.get("width").and_then(Value::as_i64), f.get("height").and_then(Value::as_i64)) {
                    g["w"] = json!(w);
                    g["h"] = json!(h);
                }
                g
            })
            .collect()
    }

    /// Each picture that went up, by its SHA-256, and its file here, which the field
    /// draws small.
    pub fn local(&self) -> Vec<(String, String)> {
        self.got
            .iter()
            .zip(&self.paths)
            .filter_map(|(f, path)| {
                let f = f.as_ref()?;
                s(f, "mime")
                    .starts_with("image/")
                    .then(|| (s(f, "file"), path.clone()))
            })
            .collect()
    }
}

#[derive(Default)]
pub struct Model {
    pub picker: picker::Picker,
    pub picker_saved: bool,
    preview_wanted: Option<String>,
    chip_key: Option<(String, String)>,
    chip_request: String,
    chip: Option<picker::Brain>,
    /// The person's own emoji, the suggestion row and the picker (src/emoji.rs).
    pub emoji: crate::emoji::Emojis,
    /// The files the composer's @ picker last found: for which agent and query, and
    /// the files (`agent.files`).
    pub found_files: (String, String, Vec<FoundFile>),
    /// The agent.files asked last: its id, agent and query.
    files_asking: Option<(String, String, String)>,
    /// The instance's version against the newest release, once the core has said.
    pub version: Option<ServerVersion>,
    /// An update of the instance under way, while there's one.
    pub server_update: Option<ServerUpdate>,
    /// How the instance's updates are set, once asked.
    pub updates: Option<Updates>,
    updates_stale: bool,
    /// What Free up space last found, once asked; asked again after each welcome and
    /// after Remove.
    pub space: Option<Space>,
    space_stale: bool,
    /// Whether its popup is open, and whether a look or Remove is under way.
    pub space_open: bool,
    pub space_busy: bool,
    /// The newest release's version, as this server's core found it, for the app to
    /// hand to its other servers' cores.
    pub release: Option<String>,
    /// The last `core.server`, for the app to hand the first core (`server.state`).
    pub server_said: Option<Value>,
    /// What's behind across the app, from the first core alone (`core.updates`), and
    /// whether "update everything" has something to do.
    pub behind: Vec<Behind>,
    pub behind_all: bool,
    /// This server's brains with a newer version, from its own core (`core.server`).
    pub brains: Vec<BrainBehind>,
    /// Frames the first core asks the app to hand another server's core, by its folder.
    pub relays: Vec<(String, Value)>,
    /// The app's update to run now, through its setup, once the servers have gone.
    pub restart: Option<String>,
    /// Each agent's browser, by agent id.
    pub browsers: HashMap<String, Browser>,
    /// The agent whose browser this device watches.
    pub watching: Option<String>,
    /// Whether it only follows the agent's browsing, in the small window, which
    /// leaves the browser to close when the agent's turn ends.
    pub watch_follows: bool,
    /// The next watch is the person opening the browser from the chat's header, which
    /// starts it if it isn't open (`open`); said once.
    pub watch_open: bool,
    /// The size the window shows the page at, in the screen's pixels, as the
    /// instance was last told: its frames come no bigger.
    pub watch_size: Option<(u32, u32)>,
    pub frame: Option<PageFrame>,
    /// A frame came since the window was last drawn.
    pub page_moved: bool,
    rewatch: bool,
    /// The agents whose browser this device has asked about since it connected: a
    /// browser's state isn't kept, so an app that connects while one waits for the
    /// person asks, for the agent on screen.
    browsers_asked: HashSet<String>,
    /// Each agent's computer, and the one this device watches (model/computer.rs).
    pub computers: computer::Computers,
    /// Each conversation's queue, by conversation id.
    pub queues: HashMap<String, Vec<QueueItem>>,
    queue_stale: bool,
    /// The workers this device knows of, every agent's, and each agent's limits.
    pub workers: Vec<Worker>,
    pub worker_rooms: HashMap<String, WorkerRoom>,
    /// The agents whose workers to ask for again.
    workers_stale: HashSet<String>,
    /// The worker whose steps show, and asking for them again.
    pub peek: Option<Peek>,
    peek_stale: bool,
    pub conn: Option<Conn>,
    /// The instance's address, as the core says it.
    pub server: Option<String>,
    /// Which instance it is, as `loom://chat` links name it, once the core has heard
    /// its key (core/README.md, `core.conn`).
    pub instance: Option<String>,
    /// Servers an agent offered and the person said yes to on this device, for the
    /// app to add.
    pub offered: Vec<Offer>,
    pub synced: bool,
    pub login_error: Option<String>,
    pub logging_in: bool,
    pub agents: Rc<Vec<Agent>>,
    pub legacy_looks: crate::loops::LegacyLooks,
    /// A picture going up for an agent, and its crop (src/model/picture.rs).
    pub picture: picture::Picture,
    /// How the sidebar groups them, as the core says.
    pub sidebar: Rc<Vec<Section>>,
    /// An agent to put in the folder the app asked the instance to make, once it's made.
    folder_for: Option<String>,
    /// The folder the app asked the instance to make last, once it's made, for the app
    /// to name it.
    pub made_folder: Option<String>,
    /// Newest first, as the core orders them: by when each one's newest message is from.
    pub conversations: Vec<Conversation>,
    /// That time, by conversation id, so a message keeps the order without reading the
    /// list again.
    conversation_last: HashMap<String, i64>,
    /// When the newest message the person has read in each conversation is from, as
    /// the instance keeps it for every device (protocol.md, "Unread"), and what this
    /// app has marked since.
    conversation_read: HashMap<String, i64>,
    /// The instance keeps what's read: some conversation came with `read`.
    reads_known: bool,
    /// No one is looking at this model's chat: the window isn't focused (minimised, in
    /// the tray or behind another), or its server isn't the one on screen. Nothing is
    /// marked read meanwhile, so the person's other devices still notify, until they
    /// look again.
    unseen: bool,
    /// How full each conversation's session context is, as its program last said.
    contexts: HashMap<String, ContextFill>,
    /// The next message each conversation's program suggests, where it has one.
    suggestions: HashMap<String, String>,
    /// What each conversation's newest message says, as the core keeps it beside the
    /// conversation (`newest`, core/cache.calx), for the sidebar (`said`).
    newest: HashMap<String, Newest>,
    /// The suggestion the person set aside in each conversation, which stays aside
    /// until another comes.
    suggestions_aside: HashMap<String, String>,
    /// The list has come, so a chat with no conversation is known to be empty.
    conversations_known: bool,
    /// The conversation `messages` are of, once they've come.
    messages_for: Option<String>,
    pub runs: Vec<Run>,
    pub tools: Rc<Tools>,
    pub approvals: Vec<Approval>,
    /// Answers given here, by call, until the instance takes them.
    answering: HashMap<String, (bool, bool)>,
    pub programs: Vec<String>,
    /// Each program's name as people know it, the registry's ("Claude Agent" for
    /// `claude-acp`), by its name, for those acp.list gave a `title`.
    pub program_titles: HashMap<String, String>,
    /// Whether the instance has said which programs it has, since the last ask.
    pub programs_known: bool,
    /// The selected agent's messages, oldest first, with the queued ones last.
    pub messages: Vec<Message>,
    pub more_messages: bool,
    /// How many of the chat's newest messages it asks for beyond the first page, as the
    /// person scrolls up or a quote jumps to one far back.
    messages_more: usize,
    /// Asked for more of them, which haven't come yet.
    reaching: bool,
    /// The message the next message replies to, while it's written.
    replying: Option<ReplyTo>,
    pub selected: Option<String>,
    /// Agents with a reply that came while their chat wasn't open, until it is: their
    /// row in the sidebar is bold.
    pub unread: HashSet<String>,
    /// Each unread agent's first reply that came while its chat was shut, and how many
    /// came.
    first_unread: HashMap<String, (String, usize)>,
    /// Other agents' threads with an agent with a reply that came while they weren't
    /// open, until they are: the sidebar marks them, and the agent's row.
    pub asks_unread: HashSet<String>,
    /// The message the open chat's "3 new" line is above, and how many came, while that
    /// chat stays open.
    pub new_line: Option<(String, usize)>,
    /// The messages that came to the open chat, or were written in it, since it opened.
    came_live: HashSet<String>,
    /// Finding in the open chat, while the find box is open (Ctrl+F).
    pub find: Option<Find>,
    /// Replies being written, by message id: their blocks so far.
    live: HashMap<String, Vec<Block>>,
    /// When each running reply's current step started, by message id, with the step it
    /// was on (`sync_step_times`). Cleared with `live` when its turn ends.
    step_since: HashMap<String, (StepKey, Instant)>,
    /// Elapsed step times from `synced.runs` (`step_ms`), held until the reconnect's
    /// runs and tools have loaded so they seed `step_since` for the actual step.
    synced_step_since: HashMap<String, Instant>,
    /// The views with logic the instance was told are on screen (`view.watch`), or
    /// none since it connected.
    watched: Option<BTreeSet<crate::weft::logic::Shown>>,
    /// The person's filters and sorts in views, on this device (`weft_picks`).
    picks: weft_picks::Picks,
    /// The person's saved apps, and the one open on its own (`weft_apps`).
    pub apps: weft_apps::Apps,
    /// The person's live views, and which are updating (`live_views`).
    pub lives: live_views::Lives,
    last_delta: HashMap<String, Instant>,
    failed: HashMap<String, Instant>,
    finished: HashMap<String, Instant>,
    queued: Vec<Queued>,
    dirty: HashSet<List>,
    next_id: u64,
    /// The id of the agent the app just asked the instance to make.
    pub made_agent: Option<String>,
    /// The instance refused to make the agent asked for last.
    pub make_failed: bool,
    /// What went wrong, for the window to show.
    pub notices: Vec<String>,
    /// Good news for the window to show, such as that something was done.
    pub said: Vec<String>,
    /// Where the instance is moving to, while the owner's instance.move is under way.
    pub moving: Option<String>,
    /// Files for the next message.
    pub attachments: Vec<Attachment>,
    /// Files for chats the person left with them unsent (the app's drafts), which
    /// may still be going up.
    pub parked: Vec<Attachment>,
    /// Files whose piece in the composer was taken out, kept until the message goes
    /// in case an undo puts the piece back (`sync_attachments`).
    pub dropped: Vec<Attachment>,
    /// The links pasted in the composer, by address, as they're looked up.
    pub link_previews: HashMap<String, Preview>,
    /// The cards pasted or typed in the composer, by their id or link, as they're
    /// looked up.
    pub card_previews: HashMap<String, CardPreview>,
    /// The person's Acta boards, each its prefix and its board, for the composer's typed
    /// card ids; when they were last given, and whether they're being asked for.
    pub acta_boards: Vec<(String, String)>,
    boards_at: Option<i64>,
    boards_asking: bool,
    /// Acta beside the chat: a card's side preview, making a card, a board (model/acta.rs).
    pub acta: acta::Acta,
    /// The messages of the shown chat whose cards were looked at since it showed
    /// (`card_fetches`).
    cards_looked: HashSet<String>,
    /// T3's threads: which messages the instance follows, answers on their way, and the
    /// start form (src/model/t3.rs).
    pub t3: t3::T3,
    /// Files the core has fetched, by SHA-256, or SHA-256 and ".thumb": where they are.
    pub files: Rc<HashMap<String, String>>,
    /// file.get requests on their way: what they fetch, and whether to open it.
    getting: HashMap<String, (String, bool)>,
    /// Files fetched to be opened, for the app to open.
    pub to_open: Vec<String>,
    /// Files going up for a view (docs/weft-spec.md, "Files"), by their batch, and
    /// those whose files are all up, for the app to give the view and send on.
    view_uploads: HashMap<String, ViewUpload>,
    pub views_given: Vec<ViewUpload>,
    /// What a view's script copied, from a press on this device (`view.copy`), for the
    /// app to put on the clipboard; and the file.get requests of pictures it copied.
    pub to_copy: Vec<Copied>,
    copy_gets: HashMap<String, bool>,
    /// Pictures of views asked for from their menu (`view.export`), by the command's
    /// id; those to save, by their file.get request, where they go; and those fetched,
    /// from where they are to where they go, for the app to save.
    view_outs: HashMap<String, ViewOut>,
    save_gets: HashMap<String, String>,
    pub to_save: Vec<(String, String)>,
    /// Frames an answer led to, for the app to send.
    pub to_send: Vec<Value>,
    /// The picture shown big over the window, from the chat.
    pub viewing: Option<FileRef>,
    /// The stack of pictures the viewer was opened on, which it steps through instead
    /// of the chat's; empty for a picture opened on its own.
    viewing_stack: Vec<FileRef>,
    /// The pictures a reply names that the viewer waits for the instance to keep as the
    /// person's (`view_mentions`): the ask's id, and each one's file once it's answered,
    /// or none for one that couldn't be kept.
    mention_stack: Option<(String, Vec<Option<Option<FileRef>>>)>,
    /// The files of messages this app sent, by SHA-256, so one waiting to be sent shows
    /// them.
    sent_files: HashMap<String, FileRef>,
    /// Whether the person's scripts are on (docs/agents-that-do-things.md, "Scripts"), and the port the
    /// instance listens on, once asked; and a new script token, shown once.
    pub scripts: Option<(bool, u64)>,
    pub script_token: Option<String>,
    /// Whether the person has a status token, which only reads their agents' and
    /// routines' status (`GET /api/scripts/status`), once asked; and a new one, shown once.
    pub status_token: Option<bool>,
    pub new_status_token: Option<String>,
    /// Where an agent had the status token saved on the instance's computer, and
    /// which agent asked (`token.make_to_file`), for one saved to a file.
    pub status_saved: Option<(String, String)>,
    /// What's typed in search, and what the newest search found.
    pub query: String,
    pub hits: Vec<Hit>,
    search_id: String,
    /// The quick switcher's own search, apart from the sidebar's (`switcher.rs`).
    pub switch: switcher::SwitchSearch,
    /// A newer release, downloaded and checked: its version and where it is.
    pub update: Option<(String, String)>,
    /// Whether that release may go in on its own, with "put updates in on their own":
    /// not one that didn't start the last time it went in, as the core says.
    pub update_auto: bool,
    /// What a check the person asked for found, for the app to say.
    pub checked: Option<String>,
    /// The activity log as CSV, once `activity.export` gives it, for the app to save.
    pub exported: Option<String>,
    /// The agent the edit page shows, and its revisions, newest first.
    pub editing: Option<String>,
    pub revisions: Vec<Revision>,
    revisions_stale: bool,
    revisions_request: String,
    /// What the agent the edit page shows has, counted.
    pub summary: Option<Summary>,
    summary_request: String,
    /// The activity page's entries, newest first.
    pub activity: Vec<Activity>,
    /// The person's skills, by name, for the skills page.
    pub skills: Vec<Skill>,
    skills_stale: bool,
    /// What agents propose that waits for the person, newest first.
    pub proposals: Vec<Proposal>,
    proposals_stale: bool,
    /// The person's shared tables, for the tables page, and the one open on it, with
    /// its newest rows and whether there are more.
    pub tables: Vec<SharedTable>,
    pub table_open: Option<String>,
    pub table_rows: Vec<TableRow>,
    pub table_more: bool,
    /// Whether the tables page is showing, so a change to a table reloads it.
    pub tables_open: bool,
    tables_stale: bool,
    /// The person's routines, oldest first.
    pub routines: Vec<Routine>,
    routines_stale: bool,
    /// Turn on, on the cards routines leave when they turn off on their own
    /// (`model/routine_off.rs`).
    routine_off: routine_off::Turning,
    /// Details and Test the gate on the cards agents' routines leave in their replies
    /// (`model/routine_card.rs`).
    routine_cards: routine_card::Cards,
    /// Switch back and New chat, on the cards of chats on a fallback model
    /// (`model/model_fallback.rs`).
    fallback_ui: model_fallback::Pending,
    /// Try again and Details, on failed replies' cards (`model/run_failed.rs`).
    failed_ui: run_failed::Pending,
    /// Answers on access cards (`model/access_card.rs`).
    access_ui: access_card::Pending,
    /// Move back, on the cards of group chat members on their backup
    /// (`model/member_backup.rs`).
    member_ui: member_backup::Pending,
    /// What the app keeps of the chat's draft cards (`model/draft_card.rs`).
    draft_ui: draft_card::DraftUi,
    /// What the app keeps of the chat's bug cards (`model/bug_card.rs`).
    bug_ui: bug_card::BugUi,
    /// Sign in on the cards of spools agents asked to connect (`model/spool_card.rs`).
    spool: spool_card::Pending,
    /// MCP servers whose sign-in a spool card wants opened here, in the person's browser.
    pub spool_sign_ins: Vec<String>,
    /// The person's watches, and the cards their lines show (`model/watch.rs`).
    pub watch: watch::Watches,
    /// Chat apps: the person's Discord bot and the places it answers in (`chat`).
    pub chat: chat::ChatApps,
    /// The files sent or received lately in the person's chats, newest first, for the
    /// composer's + menu.
    pub recent_files: Vec<RecentFile>,
    /// The open routine's runs, newest first, and which routine they're for.
    pub routine_runs: Vec<RoutineRun>,
    routine_runs_for: Option<String>,
    /// The open routine's versions, newest first (`routine.revisions`, LOO-455).
    pub routine_versions: Vec<RoutineVersion>,
    /// What the open routine's script keeps between runs, key and value, by key.
    pub routine_state: Vec<(String, String)>,
    /// The routine form's last test run, and the ask, so a late answer to an older one
    /// is dropped.
    pub routine_test: Option<RoutineTest>,
    routine_test_id: String,
    /// When the schedule in the routine form would run next (`routine.next`), the
    /// schedule that was asked about, and the ask, so a late answer to an older one is
    /// dropped.
    pub schedule_next: Vec<i64>,
    /// What the routine in the form would cost, as `routine.next` answers it.
    pub schedule_estimate: gates::Estimate,
    schedule_next_for: Value,
    schedule_next_id: String,
    /// When each routine runs in the week on the Routines page (`routine.calendar`): its
    /// id and its times, for the span asked about, from and to in Unix ms.
    pub routine_week: Vec<(String, Vec<i64>)>,
    pub routine_week_span: (i64, i64),
    routine_week_id: String,
    /// The routine flows running.
    pub flows: Vec<RunningFlow>,
    /// The person's tasks, newest first, a page at a time, and whether there are older ones.
    pub tasks: Vec<Task>,
    pub tasks_more: bool,
    /// The open conversation's pinned messages, the newest pin first, as far as they've
    /// been loaded, how many it has, whether there are more, and whether more are being
    /// asked for (docs/chat.md, "Pinned messages").
    pub pins: Vec<Pin>,
    pub pins_count: usize,
    pub pins_more: bool,
    pins_asked: bool,
    /// The pin last taken off, where it was among the pins, for Undo.
    pub unpinned: Option<(Pin, usize)>,
    /// Side questions asked while the app runs, oldest first.
    pub asides: Vec<Aside>,
    pins_stale: bool,
    tasks_stale: bool,
    /// The task whose conversation the chat shows instead of the agent's chat.
    pub open_task: Option<String>,
    /// The branch the chat shows, by conversation, instead of the agent's chat.
    pub open_branch: Option<String>,
    /// The group chats, as the conversations list has them (docs/chat.md, "Group chats").
    pub rooms: Vec<Room>,
    /// Every agent and group chat in the person's order, as the core gives it
    /// (`core/sidebar.calx`), for a drag to rearrange.
    side_order: Vec<String>,
    /// The group chat the chat shows, by conversation, instead of the agent's chat.
    pub open_room: Option<String>,
    /// The room.create the app sent last, to show the group chat once it's made, and
    /// Make does nothing while it waits.
    making_room: Option<Making>,
    /// Why the last group chat couldn't be made.
    pub room_error: Option<String>,
    /// The form in the panel for group chats, for one being made.
    pub room_form: RoomForm,
    /// What the open group chat used, as `room.summary` gives it, for its settings.
    pub room_usage: Option<RoomUsage>,
    /// How each reply still being written in a group chat came to its agent, by its
    /// message.
    routed_live: HashMap<String, Routed>,
    /// The person's plugins, by id.
    pub plugins: Vec<Plugin>,
    plugins_stale: bool,
    /// The plugin whose panel is open, once its files have come.
    pub panel: Option<OpenPanel>,
    /// Answers for the open panel's door: the message's id, and its value or why not.
    pub door_answers: Vec<(i64, Result<Value, String>)>,
    /// The panel's messages sent on as commands: the command's id, the message's id, and
    /// where its answer is in the command's value.
    door_waiting: HashMap<String, (i64, &'static str)>,
    /// The QR code that adds a device, while one is shown: its text, and when it expires
    /// (Unix ms).
    pub link: Option<(String, i64)>,
    /// And the code to paste on a computer: the code and where the instance is.
    pub link_text: Option<String>,
    /// Devices asking to be added to the account, until they're answered or run out.
    pub asks: Vec<LinkAsk>,
    /// This device used a code and waits for a yes on another: the check both show, and
    /// when it stops waiting.
    pub adding: Option<(String, i64)>,
    /// What's new: the releases the person hasn't seen, and the popup (model/whatsnew.rs).
    pub whatsnew: whatsnew::WhatsNew,
    /// Usage counts: what the owner said, the last report and the next, and whether
    /// What's sent is open (model/counts.rs).
    pub counts: counts::Counts,
    /// An agent's files, as the tree beside the chat shows them (model/agent_files.rs).
    pub agent_files: agent_files::AgentFiles,
    /// Commands this server answered `unknown_command` for: an older server, whose
    /// optional pages leave out what needs them (model/older.rs).
    pub lacking: HashSet<String>,
    /// The star card: whether the instance says it may come up, and whether it's up here
    /// (model/star.rs).
    pub star: star::Star,
    /// While it waits: the apps signed in to the account that can say yes, the one that
    /// made the code first, each with its name and whether it's connected now.
    pub ask_on: Vec<(String, bool)>,
    /// When it started waiting, Unix ms, which the bar under the check runs out from.
    pub adding_since: i64,
    /// The code of the last sign-in that failed, so the screen can turn to what's left:
    /// `no_device` to the password, `not_set_up` to the setup code.
    pub login_failed: Option<String>,
    /// Whether the account has a password, as welcome says it.
    pub has_password: Option<bool>,
    /// Why the password wasn't set, as the instance said it.
    pub password_error: Option<String>,
    /// The name of the device that joined with it, once one has.
    pub joined: Option<String>,
    /// Whether phones reach the instance in this app over the network, once it has said.
    pub phones: Option<bool>,
    /// The push relay the instance sends iPhone notifications through, once it has said:
    /// its address while it's on, or an empty one while it's off.
    pub relay: Option<String>,
    /// The People page: everyone with an account, the invites still open, and the newest
    /// invite made here, to pass on: its link (or code), the role it gives and when it expires.
    pub people: Vec<Person>,
    pub invites: Vec<Invite>,
    pub invite_made: Option<(String, String, i64)>,
    /// The newest password reset link made here: whose, the link, and when it expires.
    pub reset_made: Option<(String, String, i64)>,
    /// Why the People page shows nothing, when the instance said no.
    pub people_refused: Option<String>,
    /// The people log, newest first (docs/accounts.md, "Accounts and invites").
    pub people_log: Vec<PeopleEntry>,
    pub people_open: bool,
    people_stale: bool,
    /// The person's devices signed in, as `device.list` gives them.
    pub devices: Vec<DeviceRow>,
    /// This device's id, once the instance has welcomed it.
    pub me: String,
    /// What the selected agent remembers, for the memory page, newest first.
    pub notes: Vec<Note>,
    notes_stale: bool,
    /// The person's profile: its text, revision and who wrote it, once it's come.
    pub profile: Option<(String, i64, String)>,
    /// The profile came, and the page's text should show it.
    pub profile_came: bool,
    /// The person's agent defaults, once they've come, asked for on each connect and
    /// kept up to date by `defaults.updated`.
    pub defaults: Defaults,
    defaults_stale: bool,
    /// The defaults came anew, and the Defaults page's instructions should show them.
    pub defaults_came: bool,
    /// The person's rules on what agents touch, asked for on each connect and kept up
    /// to date by `rules.updated`.
    pub rules: Vec<Rule>,
    rules_stale: bool,
    /// What the Rules page's what-if last said, until it asks again.
    pub what_if: Option<WhatIf>,
    /// The agent programs on the instance, for the programs page.
    pub installed: Vec<Program>,
    /// Whether this person is the instance's owner, who gives programs and their settings
    /// to people, as acp.list said.
    pub programs_owner: bool,
    /// Whether the instance runs sandboxes, which an isolated agent needs, as acp.list said.
    pub sandboxes: bool,
    /// Whether this computer keeps a secluded agent to its own folder, so an agent can be
    /// made secluded here (LOO-462), as acp.list said.
    pub can_private: bool,
    /// The ACP Registry's agents, once it's been read.
    pub registry: Vec<Listed>,
    /// Which registry agent each program on the instance is, by the program's name.
    pub program_ids: HashMap<String, String>,
    pub registry_loading: bool,
    pub registry_error: Option<String>,
    /// The registry agent being installed, while it is.
    pub installing: Option<String>,
    programs_stale: bool,
    /// What this device offers agents, each tool with `off`, `ask` or `allow`.
    pub device_tools: Vec<(String, String)>,
    /// The mouse and keys on the person's PCs, and the ring on this one (LOO-858).
    pub pc: pc_control::PcControl,
    /// The person's hosts this device reaches with ssh, as the core keeps them, and
    /// the ones it found in the ssh config and on the tailnet that aren't added yet.
    pub hosts: Vec<Host>,
    pub hosts_found: Vec<Host>,
    /// The person's MCP servers, and their secrets, by name, with where each may be
    /// filled in.
    pub mcp_servers: Vec<McpServer>,
    pub secrets: Vec<Secret>,
    /// The Secrets page's own state, and the ask cards' answers on their way.
    pub vault: vault::Vault,
    mcp_stale: bool,
    /// Spools, the integrations catalog, and connecting from it.
    pub spools: spools::Spools,
    /// The component shop: Spools' Shop tab, Publish…, and its cards' answers.
    pub shop: shop::Shop,
    /// Voice: the settings and tiles, the page's state, and dictation on screen.
    pub voice: voice::Voice,
    /// Live mode, while it runs: what the core says, for the view in the chat's place.
    pub talk: live::Live,
    /// The settings list pages' forms, each item's as the person left it, changed and
    /// not saved (`drafts`).
    pub drafts: drafts::Drafts,
    /// The fields of secret cards the person unticked Save as on, as `call/field`; the
    /// cards whose answer went and hasn't come back; and what the instance said to one
    /// it refused.
    secret_unkept: HashSet<String>,
    secret_sending: HashSet<String>,
    secret_errors: HashMap<String, String>,
    /// What's picked on the choices and toggles of forms not sent yet, by
    /// `message/card/field`; the forms whose answers went and haven't come back, by
    /// their send's cid, with their `message/card`; and what the instance said to ones
    /// it refused, by `message/card`.
    form_picks: HashMap<String, Value>,
    form_sending: HashMap<String, String>,
    form_errors: HashMap<String, String>,
    /// Answers to choices cards and views that went and haven't come back, by their
    /// send's cid: so the card shows the answer while it's on its way. Words the person
    /// typed as an answer that the instance refused go back in the composer.
    answers_going: HashMap<String, Answering>,
    pub answer_back: Option<String>,
    /// How many forms in views the instance refused, which tells one refusal from the
    /// next (`view.invalid`).
    refusals: u64,
    /// Allow on a risky question, held down now (`Hold`), and the question a plain click
    /// on it said to hold for, and when.
    hold: Option<Hold>,
    hold_hint: Option<(String, Instant)>,
    /// The last test of each MCP server, by its name.
    pub mcp_tests: HashMap<String, McpTest>,
    /// MCP servers whose sign-in is under way, while the person's browser is away.
    pub mcp_signing: std::collections::HashSet<String>,
    /// Each sign-in under way: the page it opens, by server, so its card can offer it
    /// again to open or copy, and why it didn't open or was refused, once it says.
    pub sign_in_pages: HashMap<String, String>,
    pub sign_in_why: HashMap<String, String>,
    /// Addresses to open in the person's browser: a sign-in page, or one a view's
    /// script opened from a press on this device (`view.open`).
    pub to_browse: Vec<String>,
    /// The Import page: what each other app has on the instance's computer, once it has
    /// said, the app being imported from while it is, and how the last import went.
    pub import_sources: Vec<ImportSource>,
    pub import_loading: bool,
    pub importing: Option<String>,
    pub import_done: Option<ImportDone>,
}

/// Another agent app the instance can import from, as import.scan says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportSource {
    /// openbot or grokbot.
    pub from: String,
    pub name: String,
    pub found: bool,
    /// What it holds, in words, such as "3 agents, 120 messages".
    pub text: String,
}

impl ImportSource {
    fn of(v: &Value) -> ImportSource {
        ImportSource {
            from: s(v, "from"),
            name: s(v, "name"),
            found: v.get("found").and_then(Value::as_bool).unwrap_or(false),
            text: s(v, "text"),
        }
    }
}

/// How an import went: from where, what came in words, and what couldn't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportDone {
    pub from: String,
    pub text: String,
    pub not: Vec<String>,
    pub error: bool,
}

#[derive(Clone, Debug)]
struct Queued {
    cid: String,
    agent: Option<String>,
    conversation: Option<String>,
    text: String,
    /// Its files: what the app knows of each from sending it, or only which file.
    files: Vec<FileRef>,
    /// What it replies to, as the core worked it out.
    reply: Option<ReplyTo>,
}

impl Queued {
    fn of(q: &Value) -> Queued {
        Queued {
            reply: ReplyTo::of(q),
            cid: s(q, "cid"),
            agent: q.get("agent").and_then(Value::as_str).map(str::to_string),
            conversation: q
                .get("conversation")
                .and_then(Value::as_str)
                .map(str::to_string),
            text: s(q, "text"),
            files: q
                .get("files")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(|sha| FileRef {
                            file: sha.to_string(),
                            name: "A file".into(),
                            mime: String::new(),
                            size: 0,
                            width: 0,
                            height: 0,
                            picture: None,
                            picture_dark: None,
                        })
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// A thread beside an agent's chat, which marks its own row rather than the
/// agent's: another agent's with it, or one the agent made.
fn thread_beside(c: &Conversation) -> bool {
    !c.main && (c.asked_by.is_some() || c.made_by.is_some())
}

fn s(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// A host as it's typed, as the list keeps it: `https://GitHub.com/x` is
/// `github.com`. The instance says whether it's a host at all.
fn host_entry(typed: &str) -> Option<String> {
    let mut h = typed.trim().to_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = h.strip_prefix(scheme) {
            h = rest.to_string();
        }
    }
    if let Some(cut) = h.find('/') {
        h.truncate(cut);
    }
    let h = h.trim_end_matches('.').to_string();
    (!h.is_empty()).then_some(h)
}

/// A routine's prompt that an instance kept in the chat before routines ran quietly
/// (docs/routines.md, "Routines"): stored, but not shown.
fn routine_prompt(m: &Value) -> bool {
    s(m, "role") == "person" && s(m, "from").starts_with("rt_")
}

fn blocks_of(v: &Value) -> Vec<Block> {
    v.get("blocks")
        .and_then(Value::as_array)
        .map(|bs| bs.iter().map(Block::of).collect())
        .unwrap_or_default()
}

impl Model {
    pub fn for_server(folder: std::path::PathBuf) -> Model {
        let mut model = Self::new();
        model.legacy_looks = crate::loops::LegacyLooks::load(folder);
        model
    }

    pub fn new() -> Model {
        let mut m = Model::default();
        for l in [
            List::Agents,
            List::Conversations,
            List::Runs,
            List::Tools,
            List::Approvals,
            List::Outbox,
        ] {
            m.dirty.insert(l);
        }
        m
    }

    fn id(&mut self, prefix: &str) -> String {
        self.next_id += 1;
        format!("{prefix}_{}", self.next_id)
    }

    /// The frames to send the core for the lists that changed.
    pub fn fetches(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        if let Some(name) = self.preview_wanted.take() {
            out.extend(self.refresh_models(&name));
        }
        if self.synced && self.open_room.is_none() {
            if let (Some(chat), Some(program)) = (self.conversation(), self.chat_program()) {
                let key = (chat, program);
                if self.chip_key.as_ref() != Some(&key) {
                    self.chip_request = self.id("app.chip");
                    self.chip = None;
                    out.push(json!({"t":"cmd","name":"acp.picker","id":self.chip_request,"args":{"agent":self.selected,"conversation":key.0,"current_only":true}}));
                    self.chip_key = Some(key);
                }
            }
        }
        if std::mem::take(&mut self.revisions_stale) && self.editing.is_some() {
            out.push(self.revisions_cmd());
        }
        out.extend(self.shop_fetches());
        if std::mem::take(&mut self.mcp_stale) {
            out.extend(self.load_mcp());
        }
        if std::mem::take(&mut self.programs_stale) {
            out.push(self.programs());
            out.push(self.registry_cmd());
        }
        // The brain chip shows its program's icon, which comes with the registry, so
        // it's asked for once the app has caught up, not only when Settings opens. A
        // registry that couldn't be reached isn't asked for again until it does.
        if self.synced && self.registry_error.is_none() {
            if let Some(asked) = self.warm_programs() {
                out.extend(asked);
            }
        }
        if std::mem::take(&mut self.notes_stale) {
            if let Some(f) = self.load_notes() {
                out.push(f);
            }
        }
        if std::mem::take(&mut self.skills_stale) {
            out.push(self.load_skills());
        }
        if std::mem::take(&mut self.proposals_stale) {
            out.push(self.load_proposals());
        }
        if std::mem::take(&mut self.tables_stale) && self.tables_open {
            out.extend(self.load_tables());
        }
        if std::mem::take(&mut self.routines_stale) {
            out.push(self.load_routines());
            out.push(self.load_flows());
            if let Some(routine) = self.routine_runs_for.clone() {
                out.extend(self.load_routine_runs(Some(&routine)));
                out.push(self.load_routine_state(&routine));
                out.push(self.load_routine_versions(&routine));
            }
            let (from, to) = self.routine_week_span;
            if to > from {
                out.push(self.load_routine_week(from, to));
            }
        }
        if std::mem::take(&mut self.plugins_stale) {
            out.push(self.load_plugins());
        }
        if self.pins_stale {
            out.extend(self.load_pins());
        }
        if std::mem::take(&mut self.people_stale) {
            out.extend(self.load_people());
        }
        if std::mem::take(&mut self.defaults_stale) {
            out.push(self.load_defaults());
        }
        if std::mem::take(&mut self.rules_stale) {
            out.push(self.load_rules());
        }
        if std::mem::take(&mut self.tasks_stale) {
            out.push(self.load_tasks());
        }
        if std::mem::take(&mut self.updates_stale) {
            out.push(self.load_updates());
        }
        if std::mem::take(&mut self.space_stale) {
            out.push(self.load_space(false));
        }
        if std::mem::take(&mut self.queue_stale) {
            if let Some(conversation) = self.conversation() {
                out.push(json!({"t": "cmd", "id": format!("app.queue:{conversation}"), "name": "queue.list", "args": {"conversation": conversation}}));
            }
        }
        for agent in std::mem::take(&mut self.workers_stale) {
            out.push(json!({"t": "cmd", "id": format!("app.workers:{agent}"), "name": "worker.list", "args": {"agent": agent}}));
        }
        if std::mem::take(&mut self.peek_stale) {
            if let Some(p) = &self.peek {
                out.push(json!({"t": "cmd", "id": "app.peek", "name": "worker.peek", "args": {"worker": p.worker}}));
            }
        }
        // After a reconnect the instance has forgotten what this device watched.
        if std::mem::take(&mut self.rewatch) {
            if let Some(agent) = self.watching.clone() {
                out.push(self.watch_frame(&agent));
            }
        }
        // How the agent on screen's browser is, without watching it: open, or asking
        // for the person, from before this device connected.
        if let Some(agent) = self.selected.clone().filter(|_| self.synced) {
            if self.watching.as_ref() != Some(&agent) && self.browsers_asked.insert(agent.clone()) {
                let id = self.id("browser.watch");
                out.push(json!({"t": "cmd", "id": id, "name": "browser.watch", "args": {"agent": agent, "on": false}}));
            }
        }
        self.computer_fetches(&mut out);
        // The sidebar groups the agents by what they are, and who's waiting by the
        // questions open in their runs.
        if [
            List::Agents,
            List::Runs,
            List::Approvals,
            List::Conversations,
        ]
        .iter()
        .any(|l| self.dirty.contains(l))
        {
            self.dirty.insert(List::Sidebar);
        }
        let dirty: Vec<List> = self.dirty.drain().collect();
        for l in dirty {
            if l == List::Messages {
                let Some(conversation) = self.conversation() else {
                    self.messages.clear();
                    self.messages_for = None;
                    continue;
                };
                // Named by its conversation, so a page that comes after the chat changed
                // isn't shown in it.
                out.push(json!({"t": "core.get", "id": format!("app.messages:{conversation}"), "what": "messages", "conversation": conversation, "limit": MESSAGES_PAGE + self.messages_more}));
            } else if l == List::Tools {
                // Only the calls the shown chat's blocks name, and the runs going on: a
                // heavy user has tens of thousands of calls, and this comes at each one.
                let calls: Vec<&str> = self
                    .messages
                    .iter()
                    .flat_map(|m| m.blocks.iter().filter_map(|b| b.call.as_deref()))
                    .collect();
                let runs: Vec<&str> = self.runs.iter().map(|r| r.id.as_str()).collect();
                out.push(json!({"t": "core.get", "id": "app.tools", "what": "tools", "calls": calls, "runs": runs}));
            } else if l == List::Devices && self.synced {
                // From the instance, with when each was last connected.
                out.push(self.list_devices());
            } else {
                out.push(
                    json!({"t": "core.get", "id": format!("app.{}", l.name()), "what": l.name()}),
                );
            }
        }
        out.extend(self.emoji.fetches());
        out
    }

    /// How full the open chat's session context is, once its program has said. In a
    /// group chat, the session of the member that answered last.
    pub fn context(&self) -> Option<ContextFill> {
        self.contexts.get(&self.conversation()?).cloned()
    }

    /// The card's row for what fills the session but its tools' output: the program's own
    /// prompt and tools, the chat's words and loom's instructions, as "Claude Agent,
    /// words and instructions".
    pub fn context_rest_label(&self) -> String {
        match self.chat_program() {
            Some(program) => format!("{}, words and instructions", self.program_title(&program)),
            None => "Words and instructions".into(),
        }
    }

    /// The next message the open conversation's program suggests, unless the person
    /// set it aside (docs/chat.md, "A suggested next message").
    pub fn suggestion(&self) -> Option<String> {
        let id = self.conversation()?;
        let words = self.suggestions.get(&id)?;
        (self.suggestions_aside.get(&id) != Some(words)).then(|| words.clone())
    }

    /// Sets the open conversation's suggestion aside, until another comes.
    pub fn set_suggestion_aside(&mut self) {
        let Some(id) = self.conversation() else {
            return;
        };
        if let Some(words) = self.suggestions.get(&id).cloned() {
            self.suggestions_aside.insert(id, words);
        }
    }

    /// Turns suggesting the person's next message on or off for every agent that
    /// follows the default.
    pub fn set_suggest_default(&mut self, on: bool) -> Value {
        self.defaults.suggest = on;
        self.put_defaults(json!({ "suggest": on }))
    }

    /// Turns agents offering to report bugs in loom on or off.
    pub fn set_report_bugs_default(&mut self, on: bool) -> Value {
        self.defaults.report_bugs = on;
        self.put_defaults(json!({ "report_bugs": on }))
    }

    /// The context card's title: "Context", or in a group chat, whose it is.
    pub fn context_title(&self, fill: &ContextFill) -> String {
        match fill.agent.as_deref().and_then(|a| self.agent(a)) {
            Some(a) if self.open_room.is_some() => format!("{}'s context", a.name),
            _ => "Context".into(),
        }
    }

    /// Compacts the open chat's session now, in a turn the person doesn't see: the
    /// chat gets the compaction's line (docs/acp.md, "One endless chat").
    pub fn compact_now(&mut self) -> Option<Value> {
        self.context_cmd("conversation.compact")
    }

    /// Starts the open chat's next turn in a fresh session, given the newest of the chat.
    pub fn fresh_session(&mut self) -> Option<Value> {
        self.context_cmd("conversation.fresh")
    }

    fn context_cmd(&mut self, name: &str) -> Option<Value> {
        let conversation = self.conversation()?;
        let fill = self.context()?;
        let mut args = json!({"conversation": conversation});
        if let Some(agent) = fill.agent.filter(|_| self.open_room.is_some()) {
            args["agent"] = json!(agent);
        }
        let id = self.id("app.context");
        Some(json!({"t": "cmd", "id": id, "name": name, "args": args}))
    }

    /// The conversation the chat shows: the open task's, group chat or thread, or else
    /// the selected agent's chat (`chat_of`).
    pub fn conversation(&self) -> Option<String> {
        // A group chat by its id, as a branch is.
        if let Some(room) = &self.open_room {
            return Some(room.clone());
        }
        if let Some(task) = self.task_open() {
            return Some(task.conversation.clone());
        }
        // By its id, even before the list of conversations has it.
        if let Some(branch) = &self.open_branch {
            return Some(branch.clone());
        }
        self.chat_of(self.selected.as_ref()?)
    }

    /// `agent`'s chat with the person: the conversation the instance marks `main`,
    /// however new any other is. An instance from before `main` marks none, and its
    /// chat is then its newest that isn't a task's, a branch, a routine's thread or a
    /// thread an agent keeps with it or made beside it.
    pub fn chat_of(&self, agent: &str) -> Option<String> {
        let mine = || self.conversations.iter().filter(|c| c.agent == agent);
        if let Some(c) = mine().find(|c| c.main) {
            return Some(c.id.clone());
        }
        mine()
            .find(|c| {
                c.task.is_none()
                    && !c.side
                    && c.branch_of.is_none()
                    && c.routine.is_none()
                    && c.asked_by.is_none()
                    && c.made_by.is_none()
            })
            .map(|c| c.id.clone())
    }

    /// The threads other agents (and plugins' panels) keep with `agent`, and the ones
    /// agents made beside its chat, newest first.
    pub fn asks(&self, agent: &str) -> Vec<Ask> {
        self.conversations
            .iter()
            .filter(|c| c.agent == agent && !c.main)
            .filter_map(|c| {
                if let Some(by) = c.asked_by.as_deref() {
                    let asker = self.agent(by);
                    return Some(Ask {
                        conversation: c.id.clone(),
                        by: asker.map(|a| a.id.clone()),
                        label: asker
                            .map(|a| format!("From {}", a.name))
                            .unwrap_or_else(|| c.title.clone()),
                        unread: self.asks_unread.contains(&c.id),
                        made: false,
                    });
                }
                // One an agent made is labelled with its own title.
                let by = c.made_by.as_deref()?;
                Some(Ask {
                    conversation: c.id.clone(),
                    by: self.agent(by).map(|a| a.id.clone()),
                    label: if c.title.trim().is_empty() {
                        "New conversation".into()
                    } else {
                        c.title.clone()
                    },
                    unread: self.asks_unread.contains(&c.id),
                    made: true,
                })
            })
            .collect()
    }

    /// The thread the chat shows, when it's another agent's with the selected one.
    pub fn ask_open(&self) -> Option<Ask> {
        let open = self.branch_open()?;
        if open.asked_by.is_none() && open.made_by.is_none() {
            return None;
        }
        self.asks(&open.agent)
            .into_iter()
            .find(|a| a.conversation == open.id)
    }

    /// Whether the chat shown is as the cache has it: it has no conversation yet, or its
    /// messages have come. Until then an empty chat may only be waiting for them, so the
    /// window doesn't show the empty chat's hero for the moment that takes.
    pub fn chat_known(&self) -> bool {
        match self.conversation() {
            None => self.conversations_known,
            Some(c) => self.messages_for.as_deref() == Some(c.as_str()),
        }
    }

    /// Puts conversation `id` where a message from `at` leaves it, as the core orders
    /// them, rather than reading the list again. False for one the list doesn't have yet.
    fn bump(&mut self, id: &str, at: i64) -> bool {
        if !self.conversations.iter().any(|c| c.id == id) {
            return false;
        }
        let last = self.conversation_last.entry(id.to_string()).or_insert(0);
        if at <= *last {
            return true;
        }
        *last = at;
        let before = self.conversation();
        let lasts = &self.conversation_last;
        // Stable, so the ones it doesn't pass keep their order.
        self.conversations
            .sort_by_key(|c| std::cmp::Reverse(lasts.get(&c.id).copied().unwrap_or(0)));
        if self.conversation() != before {
            self.dirty.insert(List::Messages);
        }
        true
    }

    /// The task the chat shows, if it shows one.
    pub fn task_open(&self) -> Option<&Task> {
        let id = self.open_task.as_ref()?;
        self.tasks
            .iter()
            .find(|t| &t.id == id && Some(&t.agent) == self.selected.as_ref())
    }

    /// Shows a task's conversation in the chat, or the agent's chat again.
    /// Where a `loom://chat/CONVERSATION` link opens on this server: the agent's chat, a
    /// task, or a thread of an agent's; none when this server hasn't that conversation.
    pub fn link_to(&self, conversation: &str) -> Option<LinkTo> {
        let c = self.conversations.iter().find(|c| c.id == conversation)?;
        if let Some(task) = &c.task {
            return Some(LinkTo::Task(task.clone()));
        }
        if c.main {
            return Some(LinkTo::Chat(c.agent.clone()));
        }
        Some(LinkTo::Thread(c.agent.clone(), c.id.clone()))
    }

    pub fn show_task(&mut self, task: Option<String>) {
        if let Some(agent) = task
            .as_ref()
            .and_then(|id| self.tasks.iter().find(|t| &t.id == id))
            .map(|t| t.agent.clone())
        {
            self.select(Some(agent));
        }
        if self.open_task != task {
            self.open_task = task;
            self.open_branch = None;
            self.messages.clear();
            self.messages_for = None;
            self.cards_looked.clear();
            self.first_page();
            self.dirty.insert(List::Messages);
            self.queue_stale = true;
            self.stale_workers();
            self.forget_pins();
            self.pins_stale = true;
        }
    }

    /// The branch the chat shows, if it shows one.
    pub fn branch_open(&self) -> Option<&Conversation> {
        let id = self.open_branch.as_ref()?;
        self.conversations
            .iter()
            .find(|c| &c.id == id && Some(&c.agent) == self.selected.as_ref())
    }

    /// Shows a branch in the chat, or the agent's chat again.
    pub fn show_branch(&mut self, branch: Option<String>) {
        if let Some(b) = &branch {
            self.asks_unread.remove(b);
            let at = self.conversation_last.get(b).copied().unwrap_or(0);
            self.mark_read(b, at);
        }
        if self.open_branch != branch {
            self.open_task = None;
            self.open_branch = branch;
            self.messages.clear();
            self.messages_for = None;
            self.cards_looked.clear();
            self.first_page();
            self.dirty.insert(List::Messages);
            self.queue_stale = true;
            self.stale_workers();
            self.forget_pins();
            self.pins_stale = true;
        }
    }

    /// Opens what a notification was about: the agent, and the conversation in the chat's
    /// place when it's a task's, a branch or a routine's thread rather than the chat itself.
    /// A side question opens the agent's chat, which it's about.
    pub fn open_about(&mut self, agent: &str, conversation: &str) {
        if self.agent(agent).is_none() {
            return;
        }
        self.select(Some(agent.to_string()));
        let about = self
            .conversations
            .iter()
            .find(|c| c.id == conversation && c.agent == agent)
            .cloned();
        match about {
            Some(c) if c.task.is_some() => {
                self.show_branch(None);
                self.open_task = c.task;
                self.dirty.insert(List::Messages);
            }
            Some(c)
                if !c.main
                    && (c.branch_of.is_some()
                        || c.routine.is_some()
                        || c.asked_by.is_some()
                        || c.made_by.is_some()) =>
            {
                self.show_branch(Some(c.id));
            }
            _ => self.show_branch(None),
        }
    }

    /// Branches the chat at a message: once it's made, the chat shows it.
    pub fn branch(&mut self, message: &str) -> Value {
        json!({"t": "cmd", "id": self.id("app.branch"), "name": "conversation.branch", "args": {"message": message}})
    }

    /// The branches that go on from each message of the open chat, by message: their
    /// ids and titles.
    pub fn branches(&self) -> HashMap<String, Vec<(String, String)>> {
        let mut out: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let Some(chat) = self.conversation() else {
            return out;
        };
        for c in &self.conversations {
            if c.branch_of.as_deref() == Some(chat.as_str()) {
                if let Some(at) = &c.branch_at {
                    out.entry(at.clone())
                        .or_default()
                        .push((c.id.clone(), c.title.clone()));
                }
            }
        }
        out
    }

    /// Asks for the person's newest tasks.
    pub fn load_tasks(&mut self) -> Value {
        json!({"t": "cmd", "id": "app.tasks", "name": "task.list"})
    }

    /// Asks for the next page of tasks, older than those shown.
    pub fn load_older_tasks(&mut self) -> Option<Value> {
        let last = self.tasks.last()?;
        Some(
            json!({"t": "cmd", "id": "app.tasks_older", "name": "task.list", "args": {"before": last.id}}),
        )
    }

    /// task.start, task.pause, task.resume, task.cancel or task.retry.
    pub fn task_cmd(&mut self, name: &str, args: Value) -> Value {
        let id = self.id("app.task_cmd");
        json!({"t": "cmd", "id": id, "name": name, "args": args})
    }

    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|a| a.id == id)
    }

    /// Asks for the files in the shown agent's folder and the shared one that match
    /// `query`, for the composer's @ picker, unless it has them or is asking already.
    pub fn find_files(&mut self, query: &str) -> Option<Value> {
        let agent = self.selected.clone()?;
        let (had_agent, had_query, _) = &self.found_files;
        if (had_agent, had_query) == (&agent, &query.to_string()) {
            return None;
        }
        if let Some((_, a, q)) = &self.files_asking {
            if (a, q.as_str()) == (&agent, query) {
                return None;
            }
        }
        let id = self.id("app.agent_files");
        self.files_asking = Some((id.clone(), agent.clone(), query.to_string()));
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.files", "args": {"agent": agent, "query": query}}),
        )
    }

    /// The @ picker's choices for `query`: the person's other agents whose names match,
    /// then the files found for it.
    pub fn picks(&self, query: &str) -> Vec<Pick> {
        let q = query.to_lowercase();
        let mut agents: Vec<(bool, &Agent)> = self
            .agents
            .iter()
            .filter(|a| match self.room_open() {
                Some(r) => r.members.contains(&a.id),
                None => Some(&a.id) != self.selected.as_ref(),
            })
            .filter_map(|a| {
                let name = a.name.to_lowercase();
                name.contains(&q).then(|| (!name.starts_with(&q), a))
            })
            .collect();
        agents.sort_by_key(|(later, _)| *later);
        let mut out: Vec<Pick> = Vec::new();
        // In a group chat, @everyone first: every member answers (docs/chat.md, "The router").
        if let Some(r) = self.room_open() {
            if ["everyone", "alle", "all"]
                .iter()
                .any(|w| w.starts_with(&q))
            {
                out.push(Pick::Agent {
                    id: EVERYONE.to_string(),
                    name: "everyone".to_string(),
                    color: String::new(),
                    about: format!("all {}", r.members.len()),
                });
            }
        }
        out.extend(agents.into_iter().take(5).map(|(_, a)| {
            Pick::Agent {
                id: a.id.clone(),
                name: a.name.clone(),
                color: a.color.clone(),
                about: a
                    .instructions
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty())
                    .map(|l| l.trim_start_matches(['#', ' ']).chars().take(48).collect())
                    .unwrap_or_default(),
            }
        }));
        let (agent, found_for, files) = &self.found_files;
        if Some(agent) == self.selected.as_ref() && found_for == query {
            out.extend(files.iter().take(8).cloned().map(Pick::File));
        }
        out
    }

    /// Opens a file a message mentions, from its `loom:file/AGENT/PATH` link: the
    /// instance keeps it as the person's first.
    pub fn open_file_mention(&mut self, link: &str) -> Option<Value> {
        let rest = link.strip_prefix("loom:file/")?;
        let (agent, path) = rest.split_once('/')?;
        let path = unescape(path);
        let id = self.id("app.agent_file");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.file", "args": {"agent": agent, "path": path}}),
        )
    }

    /// The person has read `conversation` up to a message from `at`: the instance
    /// keeps it for every device, once it's further than it had (protocol.md,
    /// "Unread").
    fn mark_read(&mut self, conversation: &str, at: i64) {
        if at <= 0 || conversation.is_empty() || self.unseen {
            return;
        }
        let had = self
            .conversation_read
            .entry(conversation.to_string())
            .or_insert(0);
        if at <= *had {
            return;
        }
        *had = at;
        let id = self.id("app.read");
        self.to_send.push(json!({"t": "cmd", "id": id, "name": "conversation.read", "args": {"conversation": conversation, "at": at}}));
    }

    /// Someone started or stopped looking at this model's chat: its window was focused
    /// or left, or its server came on screen or went away. Looking again reads what's
    /// open.
    pub fn set_looked_at(&mut self, looked_at: bool) {
        let was = !self.unseen;
        self.unseen = !looked_at;
        if looked_at && !was {
            self.read_open();
        }
    }

    /// Opening an agent's chat reads every conversation of its that marks it unread:
    /// all but the threads beside it (another agent's with it, or one it made),
    /// group chats and side questions.
    fn read_agent(&mut self, agent: &str) {
        let read: Vec<(String, i64)> = self
            .conversations
            .iter()
            .filter(|c| c.agent == agent && !c.side && !thread_beside(c))
            .filter(|c| self.room(&c.id).is_none())
            .map(|c| {
                let last = self.conversation_last.get(&c.id).copied().unwrap_or(0);
                (c.id.clone(), last)
            })
            .collect();
        for (c, at) in read {
            self.mark_read(&c, at);
        }
    }

    /// What's open now is read: the group chat, the thread or branch, or the
    /// selected agent's chats.
    fn read_open(&mut self) {
        let open = self.open_room.clone().or_else(|| self.open_branch.clone());
        if let Some(c) = open {
            let at = self.conversation_last.get(&c).copied().unwrap_or(0);
            self.mark_read(&c, at);
        } else if let Some(a) = self.selected.clone() {
            self.read_agent(&a);
        }
    }

    /// The dots, from what the instance keeps the person has read and when each
    /// conversation's newest reply is from (`replied`, from the core), so they're
    /// where they were after a restart and agree with the person's other devices.
    /// What's open is read first. An instance that keeps no reads leaves the dots
    /// as replies came.
    fn take_reads(&mut self, items: &[Value]) {
        let read: Vec<(String, i64)> = items
            .iter()
            .filter_map(|c| Some((s(c, "id"), c.get("read")?.as_i64()?)))
            .collect();
        self.reads_known |= !read.is_empty();
        if !self.reads_known {
            return;
        }
        // Kept here as the instance has it, or as this app marked it since, whichever
        // is further: a mark on its way isn't undone by the list it crossed.
        for (c, at) in read {
            let had = self.conversation_read.entry(c).or_insert(0);
            *had = (*had).max(at);
        }
        self.read_open();
        let replied: HashMap<String, i64> = items
            .iter()
            .map(|c| {
                (
                    s(c, "id"),
                    c.get("replied").and_then(Value::as_i64).unwrap_or(0),
                )
            })
            .collect();
        let mut unread = HashSet::new();
        let mut asks = HashSet::new();
        for c in self.conversations.iter().filter(|c| !c.side) {
            let new = replied.get(&c.id).copied().unwrap_or(0)
                > self.conversation_read.get(&c.id).copied().unwrap_or(0);
            if !new {
                continue;
            }
            if thread_beside(c) {
                asks.insert(c.id.clone());
            } else if self.room(&c.id).is_some() {
                unread.insert(c.id.clone());
            } else {
                unread.insert(c.agent.clone());
            }
        }
        // The open group chat's lead keeps the dot it had (show_room).
        if let (Some(_), Some(lead)) = (&self.open_room, &self.selected) {
            if self.unread.contains(lead) {
                unread.insert(lead.clone());
            }
        }
        self.first_unread.retain(|a, _| unread.contains(a));
        self.unread = unread;
        self.asks_unread = asks;
    }

    pub fn select(&mut self, agent: Option<String>) {
        if let Some(a) = &agent {
            self.read_agent(a);
        }
        self.select_keeping(agent);
    }

    /// Selects `agent` as `select` does, but without marking its chats read on the
    /// instance: a group chat selects its lead only for the screen's agent parts.
    fn select_keeping(&mut self, agent: Option<String>) {
        if let Some(a) = &agent {
            self.unread.remove(a);
            // Its chat shows the failed reply's card, so the sidebar needn't say it (LOO-508).
            self.failed.remove(a);
            // The "3 new" line goes above the first reply that came while the chat was
            // shut, and stays while it's open.
            if let Some(first) = self.first_unread.remove(a) {
                self.new_line = Some(first);
            } else if self.selected != agent {
                self.new_line = None;
            }
        } else {
            self.new_line = None;
        }
        // Picking an agent leaves a group chat, whichever agent it is. The group chat
        // is left first: while it's open, `selected` is one of its members (show_room),
        // so any other agent differs and a `take()` after `||` would never run.
        let left_room = self.open_room.take().is_some();
        if self.selected != agent || left_room {
            self.selected = agent;
            self.find = None;
            self.open_task = None;
            self.open_branch = None;
            self.messages.clear();
            self.messages_for = None;
            self.cards_looked.clear();
            self.first_page();
            self.replying = None;
            self.dirty.insert(List::Messages);
            self.queue_stale = true;
            self.stale_workers();
            self.forget_pins();
            self.pins_stale = true;
        }
    }

    /// Asks for the open agent's workers again, and the one peeked at.
    fn stale_workers(&mut self) {
        if let Some(agent) = self.selected.clone() {
            self.workers_stale.insert(agent);
        }
        self.peek = None;
    }

    /// The workers at work for the open chat, oldest first.
    pub fn workers_here(&self) -> Vec<Worker> {
        let Some(conversation) = self.conversation() else {
            return Vec::new();
        };
        let mut out: Vec<Worker> = self
            .workers
            .iter()
            .filter(|w| w.open() && w.lead == conversation)
            .cloned()
            .collect();
        out.sort_by_key(|w| w.at);
        out
    }

    /// Shows worker `id`'s steps, or with the same one again, stops showing them.
    pub fn toggle_peek(&mut self, id: &str) {
        if self.peek.as_ref().is_some_and(|p| p.worker == id) {
            self.peek = None;
            return;
        }
        self.peek = Some(Peek {
            worker: id.to_string(),
            ..Default::default()
        });
        self.peek_stale = true;
    }

    /// Stops worker `id`.
    pub fn stop_worker(&mut self, id: &str) -> Value {
        let cmd = self.id("app.worker_cmd");
        json!({"t": "cmd", "id": cmd, "name": "worker.stop", "args": {"worker": id}})
    }

    /// Stops all of `agent`'s workers.
    pub fn stop_workers(&mut self, agent: &str) -> Value {
        let cmd = self.id("app.worker_cmd");
        json!({"t": "cmd", "id": cmd, "name": "worker.stop_all", "args": {"agent": agent}})
    }

    fn take_worker(&mut self, w: Worker) {
        if self.peek.as_ref().is_some_and(|p| p.worker == w.id) {
            if w.open() {
                self.peek_stale = true;
            } else {
                self.peek = None;
            }
        }
        if !w.open() {
            self.workers_stale.insert(w.agent.clone());
        }
        match self.workers.iter_mut().find(|o| o.id == w.id) {
            Some(o) => *o = w,
            None => self.workers.push(w),
        }
    }

    /// What waits for the open conversation's agent, first first.
    pub fn queue(&self) -> Vec<QueueItem> {
        self.conversation()
            .and_then(|c| self.queues.get(&c).cloned())
            .unwrap_or_default()
    }

    fn queue_of(v: &Value) -> Vec<QueueItem> {
        v.get("queue")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|q| QueueItem {
                        id: s(q, "id"),
                        text: s(q, "text"),
                        files: q.get("files").and_then(Value::as_array).map_or(0, Vec::len),
                        steered: q.get("steered").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A command on one item of the open conversation's queue:
    /// `queue.drop`, `queue.steer` or `queue.edit` with its new text.
    pub fn queue_cmd(&mut self, name: &str, item: &str, text: Option<&str>) -> Value {
        let id = self.id("app.queue_cmd");
        let mut args = json!({"id": item});
        if let Some(t) = text {
            args["text"] = json!(t);
        }
        json!({"t": "cmd", "id": id, "name": name, "args": args})
    }

    /// Moves an item of the open conversation's queue one place up.
    pub fn queue_up(&mut self, item: &str) -> Option<Value> {
        let conversation = self.conversation()?;
        let mut ids: Vec<String> = self.queue().into_iter().map(|q| q.id).collect();
        let k = ids.iter().position(|i| i == item)?;
        if k == 0 {
            return None;
        }
        ids.swap(k, k - 1);
        let id = self.id("app.queue_cmd");
        Some(
            json!({"t": "cmd", "id": id, "name": "queue.order", "args": {"conversation": conversation, "ids": ids}}),
        )
    }

    /// A stored message, as the instance keeps it.
    fn message_of(&self, m: &Value) -> Message {
        Message {
            id: s(m, "id"),
            role: s(m, "role"),
            at: m.get("at").and_then(Value::as_i64).unwrap_or(0),
            blocks: self.marks_named(m, blocks_of(m)),
            live: false,
            queued: false,
            came: Came::Before,
            pinned: m.get("pinned").is_some_and(|p| !p.is_null()),
            reactions: reactions_of(m),
            reply: ReplyTo::of(m),
            mentions: mentions_of(m),
            sources: sources_of(m),
            learned: learned_of(m),
            answers: s(m, "role") == "person"
                && ["answer", "form"]
                    .iter()
                    .any(|k| m.get(*k).is_some_and(|a| a.is_object())),
            links: links_of(m),
            cards: cards_of(m),
            threads: t3::threads_of(m),
            status: s(m, "status"),
            routed: Routed::of(m),
            routine: s(m, "routine"),
            routine_name: s(m, "routine_name"),
            deleted: m.get("deleted").is_some_and(|d| !d.is_null()),
            // `from` is a device, or the agent that sent it.
            from_agent: m
                .get("from")
                .and_then(Value::as_str)
                .filter(|f| f.starts_with("a_"))
                .map(|f| {
                    self.agent(f)
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| "Another agent".into())
                }),
            via: chat::Via::of(m.get("via")),
            sent_to: chat::Via::of(m.get("sent_to")),
            outside: chat::outside_of(m),
        }
    }

    /// A line from loom for one member of a group chat (its mark's `agent`) names the
    /// member, by its name now: "Ledger's context compacted · 120k → 76k", "Ledger's
    /// fresh session starts here".
    fn marks_named(&self, m: &Value, mut blocks: Vec<Block>) -> Vec<Block> {
        let raw = m.get("blocks").and_then(Value::as_array);
        for (b, v) in blocks.iter_mut().zip(raw.into_iter().flatten()) {
            let agent = v.get("agent").and_then(Value::as_str);
            if let Some(a) = agent
                .filter(|_| b.kind == "mark")
                .and_then(|id| self.agent(id))
            {
                b.text = mark_text(v, Some(&a.name));
            }
        }
        blocks
    }

    /// Another chat opened: its pins are asked for again.
    fn forget_pins(&mut self) {
        self.pins.clear();
        self.pins_count = 0;
        self.pins_more = false;
        self.pins_asked = false;
        self.unpinned = None;
    }

    /// The open conversation's pinned messages, for the count on the chat's header and
    /// the Pinned popover: as many as are loaded already, and at least a page.
    pub fn load_pins(&mut self) -> Option<Value> {
        let conversation = self.conversation()?;
        self.pins_stale = false;
        let limit = self.pins.len().clamp(PINS_PAGE, 100);
        Some(
            json!({"t": "cmd", "id": "app.pins", "name": "messages.pinned", "args": {"conversation": conversation, "limit": limit}}),
        )
    }

    /// The next page of older pins, while there are more and none are being asked for.
    pub fn load_more_pins(&mut self) -> Option<Value> {
        if !self.pins_more || self.pins_asked {
            return None;
        }
        let conversation = self.conversation()?;
        let before = self.pins.last()?.message.id.clone();
        self.pins_asked = true;
        Some(
            json!({"t": "cmd", "id": "app.pins.more", "name": "messages.pinned", "args": {"conversation": conversation, "before": before, "limit": PINS_PAGE}}),
        )
    }

    /// Whether older pins are being loaded.
    pub fn pins_loading(&self) -> bool {
        self.pins_asked
    }

    /// Takes a pin off from the Pinned popover: it goes from the list at once, kept for
    /// Undo, which puts it back where it was.
    pub fn unpin(&mut self, message: &str) -> Option<Value> {
        let at = self.pins.iter().position(|p| p.message.id == message)?;
        let m = self.pins.remove(at);
        self.pins_count = self.pins_count.saturating_sub(1);
        self.unpinned = Some((m, at));
        Some(self.pin(message, false))
    }

    /// Puts the pin last taken off back, at its place and with its time.
    pub fn undo_unpin(&mut self) -> Option<Value> {
        let (pin, at) = self.unpinned.take()?;
        let when = pin.at;
        let id = pin.message.id.clone();
        if !self.pins.iter().any(|p| p.message.id == id) {
            self.pins.insert(at.min(self.pins.len()), pin);
            self.pins_count += 1;
        }
        Some(
            json!({"t": "cmd", "id": self.id("app.pin"), "name": "message.pin", "args": {"message": id, "pinned": true, "at": when}}),
        )
    }

    /// Asks the selected agent a side question about its chat.
    pub fn ask_aside(&mut self, question: &str) -> Option<Value> {
        let question = question.trim();
        if question.is_empty() {
            return None;
        }
        let conversation = self.conversation()?;
        let agent = self.selected.clone()?;
        let id = self.id("app.aside");
        self.asides.push(Aside {
            id: id.clone(),
            agent,
            question: question.to_string(),
            answer: None,
            error: None,
        });
        Some(
            json!({"t": "cmd", "id": id, "name": "chat.ask", "args": {"conversation": conversation, "question": question}}),
        )
    }

    /// Pins a message, or takes its pin off.
    pub fn pin(&mut self, message: &str, pinned: bool) -> Value {
        json!({"t": "cmd", "id": self.id("app.pin"), "name": "message.pin", "args": {"message": message, "pinned": pinned}})
    }

    /// Deletes a message for every device, leaving a mark in its place (docs/chat.md,
    /// "Deleting a message"). The mark comes back as `message.updated`.
    pub fn delete_message(&mut self, message: &str) -> Value {
        json!({"t": "cmd", "id": self.id("app.unsay"), "name": "message.delete", "args": {"message": message}})
    }

    /// Takes a frame from the core. Gives whether the screen should redraw.
    pub fn take(&mut self, f: &Value) -> bool {
        let took = self.take_frame(f);
        // A view the person filtered or sorted draws the tree for their picks, asked
        // again when the view itself changed (`weft_picks`).
        self.settle_picks(Instant::now()) || took
    }

    fn take_frame(&mut self, f: &Value) -> bool {
        let t = s(f, "t");
        // Voice's frames, from the core and the instance, are the voice module's.
        if self.voice.take(f) {
            return true;
        }
        if self.talk.take(f) {
            return true;
        }
        // The emoji frames are the emoji module's alone; `synced` is everyone's.
        if self.emoji.take(f) {
            return true;
        }
        match t.as_str() {
            "core.conn" => {
                if let Some(server) = f.get("server").and_then(Value::as_str) {
                    self.server = Some(server.to_string());
                }
                if let Some(instance) = f.get("instance").and_then(Value::as_str) {
                    self.instance = Some(instance.to_string());
                }
                let state = s(f, "state");
                self.conn = Some(match state.as_str() {
                    "connecting" => Conn::Connecting,
                    "live" => Conn::Live,
                    "offline" => {
                        Conn::Offline(f.get("retry_ms").and_then(Value::as_u64).unwrap_or(0))
                    }
                    "signed_out" => Conn::SignedOut,
                    "update_needed" => Conn::UpdateNeeded,
                    _ => Conn::Starting,
                });
                if state != "live" {
                    self.synced = false;
                    // The instance hears which views are on screen again once it's back.
                    self.watched = None;
                    self.apps.lost();
                    // What was sent on the connection that went is never answered.
                    self.room_create_lost(None);
                    self.legacy_looks.disconnected();
                }
                if state == "signed_out" {
                    self.logging_in = false;
                }
            }
            // An agent offered another server, and the person said yes here: the core
            // decided it's this device's to add.
            "core.offer" => {
                self.offered.push(Offer {
                    address: s(f, "address"),
                    code: s(f, "code"),
                    username: s(f, "username"),
                });
            }
            "core.login" => {
                self.logging_in = false;
                // A code was used, and waits for a yes on the person's other device.
                if f.get("waiting").and_then(Value::as_bool) == Some(true) {
                    if self.adding.is_none() {
                        self.adding_since = now_ms();
                    }
                    self.adding = Some((
                        s(f, "check"),
                        f.get("expires").and_then(Value::as_i64).unwrap_or(0),
                    ));
                    if let Some(on) = f.get("ask_on").and_then(Value::as_array) {
                        self.ask_on = on
                            .iter()
                            .map(|d| {
                                (
                                    s(d, "name"),
                                    d.get("online").and_then(Value::as_bool).unwrap_or(false),
                                )
                            })
                            .collect();
                    }
                    self.login_error = None;
                } else if let Some(e) = f.get("error") {
                    self.adding = None;
                    self.login_error = Some(s(e, "message"));
                    self.login_failed = Some(s(e, "code"));
                } else {
                    self.adding = None;
                    self.login_error = None;
                }
            }
            "synced" => {
                self.synced = true;
                self.caught_up(f);
                // What waits for the person, for the badges in the settings' nav.
                self.proposals_stale = true;
                self.routines_stale = true;
                self.lives_synced();
                self.defaults_stale = true;
                self.rules_stale = true;
                self.rewatch = true;
                self.browsers_asked.clear();
                self.computers_synced();
                self.queue_stale = true;
                self.stale_workers();
                self.tasks_stale = true;
                self.updates_stale = true;
                self.space_stale = true;
                // The programs, for the limits of the person's plans in the context card.
                self.programs_stale = true;
                for l in [
                    List::Agents,
                    List::Conversations,
                    List::Runs,
                    List::Tools,
                    List::Approvals,
                    List::Outbox,
                    List::Messages,
                ] {
                    self.dirty.insert(l);
                }
            }
            "welcome" => {
                self.me = s(f, "device");
                self.older_welcome();
                self.has_password = f.get("has_password").and_then(Value::as_bool);
                self.whatsnew_welcome(f);
                self.counts_welcome(f);
                self.star_said(f);
                // An update under way, to an owner or admin; none once it's done.
                self.server_update = f.get("update").map(ServerUpdate::of);
            }
            // Release notes the instance read after this connection's welcome.
            "whatsnew" => self.whatsnew_came(f),
            // Usage counts changed, or a report went.
            "counts" => self.counts_came(f),
            // How the star card stands, told to the desktop apps as it changes.
            "star" => self.star_said(f),
            "acp.changed" => {
                self.programs_stale = true;
                self.chip_key = None;
            }
            "core.server" => {
                self.version = Some(ServerVersion {
                    loom: s(f, "loom"),
                    latest: s(f, "latest"),
                    behind: f.get("behind").and_then(Value::as_bool) == Some(true),
                });
                self.brains = f
                    .get("brains")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().map(BrainBehind::of).collect())
                    .unwrap_or_default();
                self.server_said = Some(f.clone());
            }
            "core.space" => {
                let said = Space::of(f);
                self.space_busy = false;
                // After Remove, it's looked at again, for the disk as it is now.
                if said.freed.is_some() {
                    self.space_stale = true;
                }
                let freed = said.freed.or(self
                    .space
                    .as_ref()
                    .and_then(|s| s.freed)
                    .filter(|_| self.space_open));
                self.space = Some(Space { freed, ..said });
            }
            "core.updates" => {
                self.behind = f
                    .get("devices")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().map(Behind::of).collect())
                    .unwrap_or_default();
                self.behind_all = f.get("all").and_then(Value::as_bool) == Some(true);
            }
            "core.relay" => {
                if let Some(frame) = f.get("frame") {
                    self.relays.push((s(f, "to"), frame.clone()));
                }
            }
            "core.restart" => self.restart = Some(s(f, "path")),
            "core.release" => self.release = Some(s(f, "version")),
            "instance.update" => self.server_update = Some(ServerUpdate::of(f)),
            "core.data" => self.data(f),
            // Older messages of a conversation came: the shown one is read again.
            "core.filled" => {
                if self.conversation().as_deref() == Some(s(f, "conversation").as_str()) {
                    self.dirty.insert(List::Messages);
                }
            }
            // A form's answers, or an answer to a choices card or a view, wait on their
            // card, not as a message in the queue: since the app opened, too.
            "core.queued" if self.form_sending.contains_key(&s(f, "cid")) => {}
            "core.queued" if f.get("form").is_some_and(Value::is_object) => {
                let form = &f["form"];
                let key = format!("{}/{}", s(form, "message"), s(form, "card"));
                self.form_sending.insert(s(f, "cid"), key);
                self.dirty.insert(List::Messages);
            }
            "core.queued" if Answering::of(f).is_some() => {
                if let Some(a) = Answering::of(f) {
                    self.answers_going.entry(s(f, "cid")).or_insert(a);
                }
                self.dirty.insert(List::Messages);
            }
            "core.queued" => {
                let mut q = Queued::of(f);
                for file in &mut q.files {
                    if let Some(known) = self.sent_files.get(&file.file) {
                        *file = known.clone();
                    }
                }
                self.queued.push(q);
                self.place_queued();
            }
            "core.file" => self.file_came(f),
            "core.moved" => {
                self.moving = None;
                self.said.push(format!(
                    "Your instance moved to {}. The app is connected there now.",
                    s(f, "address")
                ));
            }
            "core.device" => {
                if let Some(tools) = f.get("tools").and_then(Value::as_object) {
                    // The mouse and keys only where the core offers them: where this app drives them.
                    self.device_tools = DEVICE_TOOLS
                        .iter()
                        .filter(|t| **t != "control" || tools.contains_key(**t))
                        .map(|t| {
                            let mode = tools.get(*t).and_then(Value::as_str).unwrap_or("off");
                            (t.to_string(), mode.to_string())
                        })
                        .collect();
                }
                if f.get("hosts").is_some() {
                    self.hosts = hosts_of(f.get("hosts"));
                    let added: Vec<String> = self.hosts.iter().map(|h| h.name.clone()).collect();
                    self.hosts_found.retain(|h| !added.contains(&h.name));
                }
            }
            "core.hosts_found" => {
                self.hosts_found = hosts_of(f.get("found"));
            }
            "core.update" => {
                let asked = f.get("id").is_some();
                if let Some(path) = f.get("path").and_then(Value::as_str) {
                    let version = s(f, "version");
                    if asked {
                        self.checked = Some(format!(
                            "loom {version} is ready. The update icon beside the gear puts it in."
                        ));
                    }
                    self.update = Some((version, path.to_string()));
                    self.update_auto = f.get("auto").and_then(Value::as_bool) != Some(false);
                } else if asked {
                    self.checked = Some(match f.get("error") {
                        // A build that doesn't update itself says so plainly.
                        Some(e) if s(e, "code") == "not_here" => s(e, "message"),
                        Some(e) => format!("The update check didn't work: {}", s(e, "message")),
                        None => format!("loom {} is the newest.", s(f, "version")),
                    });
                }
            }
            "ack" => {
                let cid = s(f, "cid");
                self.queued.retain(|q| q.cid != cid);
                self.form_sending.remove(&cid);
                // Its card has it by now: the instance changed the reply first.
                self.answers_going.remove(&cid);
                self.dirty.insert(List::Messages);
            }
            "delta" => self.delta(f),
            "card" => self.card(f),
            "plan" => self.plan(f),
            "view" => self.view_frame(f),
            "view.frame" => self.view_changed(f),
            "view.copy" => self.view_copy(f, false),
            "view.invalid" => self.view_invalid(f),
            "view.open" => {
                let url = s(f, "url");
                if url.starts_with("https://") || url.starts_with("http://") {
                    self.to_browse.push(url);
                }
            }
            "event" => self.event(f),
            "result" => self.result(f),
            // An update of a live view started: its line says so (`live_views`).
            "live" => return self.live_frame(f),
            "browser.state" => self.browser_state(f),
            "control.state" => self.pc.state(f),
            "core.control" => self.pc.ring(f),
            "computer.state" => self.computer_state(f),
            "computer.setup" => self.computers_set_up(f),
            "computer.frame" => {
                // From an instance of protocol version 1; later ones send it as a
                // binary message (`take_screen`).
                self.computer_frame_text(f);
                return false;
            }
            "connect" => self.connect_frame(f),
            "apps" => self.apps_frame(f),
            "t3.found" => self.t3_found_frame(f),
            "browser.frame" => {
                // From an instance of protocol version 1, the JPEG in base64; later
                // ones send it as a binary message (`take_page`).
                if self.watching.as_deref() != Some(s(f, "agent").as_str()) {
                    return false;
                }
                use base64::Engine as _;
                let data = f.get("data").and_then(Value::as_str).unwrap_or_default();
                if let Ok(jpeg) = base64::engine::general_purpose::STANDARD.decode(data) {
                    self.take_page(f, jpeg);
                }
                return false;
            }
            // A form's answers the instance refused: its card says why.
            "error" if self.form_sending.contains_key(&s(f, "ref")) => {
                if let Some(key) = self.form_sending.remove(&s(f, "ref")) {
                    self.form_errors.insert(key, s(f, "message"));
                }
                self.dirty.insert(List::Messages);
            }
            // An answer the instance refused, as the card was answered already: the card
            // goes back to how it stands, and the words wait in the composer again.
            "error" if self.answers_going.contains_key(&s(f, "ref")) => {
                if let Some(a) = self.answers_going.remove(&s(f, "ref")).filter(|a| a.typed) {
                    self.answer_back = Some(a.text);
                }
                // A form with fields that aren't right says so under them (`view.invalid`).
                if s(f, "code") != "invalid" {
                    self.notices.push(s(f, "message"));
                }
                self.dirty.insert(List::Messages);
            }
            "error" => {
                let code = s(f, "code");
                if code == "local" {
                    // The instance on this computer didn't start: the sign-in page says why.
                    self.login_error = Some(s(f, "message"));
                } else if code != "offline" {
                    self.notices.push(s(f, "message"));
                } else {
                    // A room.create that didn't go: Make is on again.
                    self.room_create_lost(Some(&s(f, "for")));
                }
            }
            _ => return false,
        }
        true
    }

    /// What catching up brought, which the core tells at `synced` rather than an event
    /// at a time (core/README.md): each kind of event it held marks what it changes to be
    /// read again, with the lists `synced` reads anyway; an agent whose last run failed
    /// shows it; and the text of replies that ended meanwhile goes.
    fn caught_up(&mut self, f: &Value) {
        let going: HashSet<&str> = f
            .get("runs")
            .and_then(Value::as_array)
            .map(|rs| {
                rs.iter()
                    .filter_map(|r| r.get("message")?.as_str())
                    .collect()
            })
            .unwrap_or_default();
        self.live.retain(|m, _| going.contains(m.as_str()));
        self.step_since.retain(|m, _| going.contains(m.as_str()));
        self.synced_step_since
            .retain(|m, _| going.contains(m.as_str()));
        let now = Instant::now();
        if let Some(rs) = f.get("runs").and_then(Value::as_array) {
            for r in rs {
                if let (Some(msg), Some(ms)) = (
                    r.get("message").and_then(Value::as_str),
                    r.get("step_ms").and_then(Value::as_u64),
                ) {
                    let at = now.checked_sub(Duration::from_millis(ms)).unwrap_or(now);
                    self.synced_step_since.insert(msg.to_string(), at);
                    self.step_since.remove(msg);
                }
            }
        }
        let Some(held) = f.get("held") else {
            return;
        };
        for e in held
            .get("ended")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if s(e, "status") == "failed" {
                self.failed.insert(s(e, "agent"), Instant::now());
            } else {
                self.failed.remove(&s(e, "agent"));
            }
        }
        for kind in held
            .get("kinds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let (family, _) = kind.split_once('.').unwrap_or((kind, ""));
            match family {
                "table" => self.tables_stale = true,
                "device" => {
                    self.dirty.insert(List::Devices);
                }
                "agent" if self.editing.is_some() => self.revisions_stale = true,
                "proposal" => self.proposals_stale = true,
                "shop" => self.shop.stale = true,
                "watch" => self.watches_changed(),
                "chat" => self.chat_changed(),
                "plugin" if kind != "plugin.data" => self.plugins_stale = true,
                "user" | "people" if self.people_open => self.people_stale = true,
                _ => {}
            }
        }
    }

    fn event(&mut self, f: &Value) {
        let kind = s(f, "kind");
        if kind == "message.created" || kind == "message.updated" {
            self.cards_in_message(&f["message"]);
        }
        let (family, _) = kind.split_once('.').unwrap_or((kind.as_str(), ""));
        match family {
            "table" => {
                if s(f, "table") == self.table_open.clone().unwrap_or_default()
                    && f.get("dropped").and_then(Value::as_bool) == Some(true)
                {
                    self.table_open = None;
                    self.table_rows.clear();
                }
                self.tables_stale = true;
            }
            // A device that joined with the QR code being shown: the code is used up.
            "device" => {
                self.dirty.insert(List::Devices);
                if kind == "device.added" && self.link.is_some() {
                    self.link = None;
                    self.link_text = None;
                    self.joined = Some(s(f.get("device").unwrap_or(&Value::Null), "name"));
                }
            }
            // A device used a code, and the person is asked here, until one of their
            // devices answers.
            "link" => {
                if kind == "link.asked" {
                    let a = f.get("ask").unwrap_or(&Value::Null);
                    let ask = LinkAsk {
                        id: s(a, "id"),
                        name: s(a, "name"),
                        kind: s(a, "kind"),
                        check: s(a, "check"),
                        expires: a.get("expires").and_then(Value::as_i64).unwrap_or(0),
                    };
                    if ask.expires > now_ms() && !self.asks.iter().any(|x| x.id == ask.id) {
                        self.asks.push(ask);
                    }
                } else if kind == "link.answered" {
                    let id = s(f, "ask");
                    self.asks.retain(|a| a.id != id);
                }
            }
            "whatsnew" => self.whatsnew_hidden(f),
            "view" if kind == "view.changed" => self.view_changed(f),
            "shop" => self.shop_changed(f),
            "app" if kind == "app.changed" => self.app_changed(f),
            "app" if kind == "app.removed" => self.app_removed(f),
            "live" if kind == "live.changed" => self.live_changed(f),
            "account" => {
                if let Some(has) = f.get("has_password").and_then(Value::as_bool) {
                    self.has_password = Some(has);
                }
            }
            // A program's usage pool was read again, or linked or unlinked.
            "pool" => self.pool_updated(f),
            // How a program is signed in changed, or its sign-in moved on.
            "login" => self.login_updated(f),
            // A program reported the limits of the person's plan with it.
            "limits" => {
                let name = s(f, "program");
                let limits = f.get("limits").and_then(PlanLimits::of);
                match self.installed.iter_mut().find(|p| p.name == name) {
                    Some(p) => p.limits = limits,
                    None => self.programs_stale = true,
                }
            }
            "agent" => {
                self.dirty.insert(List::Agents);
                // A change to the agent being edited is a new revision to list.
                if self.editing.is_some()
                    && f.pointer("/agent/id").and_then(Value::as_str) == self.editing.as_deref()
                {
                    self.revisions_stale = true;
                }
            }
            "group" => {
                self.dirty.insert(List::Sidebar);
            }
            "conversation" => {
                if f.pointer("/conversation/program").is_some() {
                    self.chip_key = None;
                }
                self.dirty.insert(List::Conversations);
                self.dirty.insert(List::Messages);
            }
            "message" => {
                let message = f.get("message").cloned().unwrap_or(Value::Null);
                let id = s(&message, "id");
                self.live.remove(&id);
                self.step_since.remove(&id);
                self.synced_step_since.remove(&id);
                self.lives_message_came(&id);
                let conversation = s(f, "conversation");
                if Some(conversation.clone()) == self.conversation() {
                    // What comes while it's open is read.
                    if kind == "message.created" {
                        let at = message.get("at").and_then(Value::as_i64).unwrap_or(0);
                        self.mark_read(&conversation, at);
                    }
                    // The event carries the message, or the id of one gone: it goes in
                    // its place, without asking the core for the whole page again.
                    if kind == "message.deleted" {
                        let gone = message.as_str().unwrap_or_default();
                        self.messages.retain(|m| m.queued || m.id != gone);
                    } else if !routine_prompt(&message) {
                        let m = self.message_of(&message);
                        if let Some(old) =
                            self.messages.iter_mut().find(|o| !o.queued && o.id == m.id)
                        {
                            *old = m;
                        } else if kind == "message.created" {
                            self.messages.push(m);
                            self.place_queued();
                        }
                        // Came while the chat is open: a long one shows whole. Catch-up
                        // is what came before.
                        if kind == "message.created" && self.synced {
                            self.came_live.insert(id.clone());
                        }
                        // The tool calls it names.
                        self.dirty.insert(List::Tools);
                    }
                    // A pin put on or taken off here, a pinned message changed, or a
                    // message gone, which may have been pinned.
                    let pinned = message.get("pinned").is_some_and(|p| !p.is_null());
                    if kind == "message.deleted"
                        || (kind == "message.updated"
                            && (pinned || self.pins.iter().any(|p| p.message.id == id)))
                    {
                        self.pins_stale = true;
                    }
                } else if kind == "message.created" && self.synced && s(&message, "role") == "agent"
                    // A side question's answer is shown where it was asked.
                    && !self.conversations.iter().any(|c| c.id == conversation && c.side)
                {
                    // A reply in another chat, as it comes; catch-up is what was seen before.
                    let about = self.conversations.iter().find(|c| c.id == conversation);
                    let asked = about.is_some_and(thread_beside);
                    let agent = about
                        .map(|c| c.agent.clone())
                        .unwrap_or_else(|| s(&message, "agent"));
                    // One in another agent's thread with it, or one an agent made, marks
                    // that thread, not the agent's chat with the person; one in a group
                    // chat marks that.
                    if asked {
                        self.asks_unread.insert(conversation.clone());
                    } else if self.room(&conversation).is_some() {
                        self.unread.insert(conversation.clone());
                    } else if !agent.is_empty() {
                        self.first_unread.entry(agent.clone()).or_insert((id, 0)).1 += 1;
                        self.unread.insert(agent);
                    }
                }
                // A message moves its conversation up, as the core orders them: done here,
                // rather than reading the whole list again at each one. A deleted message
                // doesn't move it back, in the core either.
                if kind != "message.deleted" {
                    let at = message.get("at").and_then(Value::as_i64).unwrap_or(0);
                    if !self.bump(&conversation, at) {
                        self.dirty.insert(List::Conversations);
                    }
                }
            }
            "run" => {
                self.dirty.insert(List::Runs);
                if kind == "run.finished" {
                    let run = s(f, "run");
                    if let Some(r) = self.runs.iter().find(|r| r.id == run) {
                        let at = Instant::now();
                        let status = s(f, "status");
                        if (status == "failed" || status == "limit") && !r.quiet {
                            // The sidebar says Couldn't finish as the reply's card does,
                            // unless the chat is in front, where the card is seen already;
                            // a routine's quiet run leaves no card, so it doesn't either.
                            if self.selected.as_deref() != Some(r.agent.as_str()) {
                                self.failed.insert(r.agent.clone(), at);
                            }
                        } else if !r.quiet {
                            // A routine's quiet run never showed working, so it doesn't snap.
                            self.finished.insert(r.agent.clone(), at);
                            // A turn that ended well is past the one that failed (LOO-508).
                            self.failed.remove(&r.agent);
                        }
                        // What streamed, for a reply that never comes as message.created,
                        // such as a quiet routine's.
                        self.live.remove(&r.message);
                        self.step_since.remove(&r.message);
                        self.synced_step_since.remove(&r.message);
                    }
                    self.dirty.insert(List::Tools);
                    self.dirty.insert(List::Approvals);
                }
            }
            "tool" => {
                self.dirty.insert(List::Tools);
                // A step of the worker peeked at shows as it starts.
                if kind == "tool.started" && self.peek.is_some() {
                    self.peek_stale = true;
                }
            }
            "worker" => {
                let w = Worker::of(f.get("worker").unwrap_or(&Value::Null), now_ms());
                self.take_worker(w);
            }
            "approval" => {
                self.dirty.insert(List::Approvals);
            }
            "routine" => {
                self.routines_stale = true;
            }
            "watch" => self.watch_event(&kind, f),
            "chat" if kind == "chat.updated" => self.chat_event(f),
            "proposal" => {
                self.proposals_stale = true;
            }
            // A flow that finished goes from the list.
            "flow" => {
                let flow = RunningFlow::of(f.get("flow").unwrap_or(&Value::Null));
                let finished = f
                    .pointer("/flow/finished")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.flows.retain(|x| x.id != flow.id);
                if !finished {
                    self.flows.push(flow);
                }
            }
            "defaults" => {
                if let Some(d) = f.get("defaults") {
                    self.take_defaults(d, false);
                }
            }
            "rules" => {
                if let Some(list) = f.get("rules") {
                    self.rules = Rule::all(list);
                    // What the what-if said may be stale now.
                    self.what_if = None;
                }
            }
            "queue" => {
                self.queues.insert(s(f, "conversation"), Model::queue_of(f));
            }
            "task" => {
                let task = Task::of(f.get("task").unwrap_or(&Value::Null));
                match self.tasks.iter_mut().find(|t| t.id == task.id) {
                    Some(t) => *t = task,
                    None => self.tasks.insert(0, task),
                }
            }
            "plugin" if kind != "plugin.data" => {
                self.plugins_stale = true;
            }
            // Someone joined with an invite: the People page lists them, and the invite's uses;
            // and the people log grew.
            "user" | "people" if self.people_open => {
                self.people_stale = true;
            }
            _ => {}
        }
    }

    fn delta(&mut self, f: &Value) {
        let message = s(f, "message");
        let block = f.get("block").and_then(Value::as_u64).unwrap_or(0) as usize;
        let blocks = self.live.entry(message.clone()).or_default();
        let added = block >= blocks.len();
        while blocks.len() <= block {
            blocks.push(Block::text(&s(f, "kind"), String::new()));
        }
        // The core sends only what adds to the text, so the piece goes on the end.
        let pos = f.get("pos").and_then(Value::as_u64).unwrap_or(0) as usize;
        let text = s(f, "text");
        let b = &mut blocks[block];
        let was_blank = b.text.trim().is_empty();
        // A subagent's words, which go inside the call that started it.
        if let Some(parent) = f.get("parent").and_then(Value::as_str) {
            b.parent = Some(parent.to_string());
        }
        // A handed-on turn's line, and the worker it went to.
        if let Some(worker) = f.get("worker").and_then(Value::as_str) {
            b.worker = Some(worker.to_string());
        }
        if pos <= b.text.len() {
            b.text.truncate(pos);
            b.text.push_str(&text);
        }
        let now_shown = !b.text.trim().is_empty();
        if let Some(run) = self.runs.iter().find(|r| r.message == message) {
            self.last_delta.insert(run.agent.clone(), Instant::now());
        }
        if added || (was_blank && now_shown) {
            self.sync_step_time(&message, false);
        }
    }

    fn card_seen(&mut self, card: &Card, raw: &Value) {
        self.spool_seen(raw);
        // Whether the person signed in since, for a sign-in card, and the servers and
        // secrets as they are once one an agent proposed is added.
        if matches!(card.body, CardBody::SignIn { .. } | CardBody::McpAdd { .. }) {
            self.mcp_stale = true;
        }
        // A secret card that's answered isn't waiting on its answer any more, and the
        // secrets are read again once one is kept.
        if let CardBody::SecretAsk {
            call, state, saved, ..
        } = &card.body
        {
            if state != "asking" {
                self.secret_sending.remove(call);
                self.secret_errors.remove(call);
            }
            if !saved.is_empty() {
                self.mcp_stale = true;
            }
        }
        self.vault_card(card);
    }

    fn cards_in_message(&mut self, message: &Value) {
        if let Some(blocks) = message.get("blocks").and_then(Value::as_array) {
            for b in blocks {
                let raw = &b["card"];
                if let Some(card) = Card::of(raw) {
                    self.card_seen(&card, raw);
                }
            }
        }
    }

    /// A card in a reply that's still being written, new or changed: it takes its
    /// block's place whole.
    fn card(&mut self, f: &Value) {
        let Some(card) = f.get("card").and_then(Card::of) else {
            return;
        };
        self.card_seen(&card, &f["card"]);
        let message = s(f, "message");
        let block = f.get("block").and_then(Value::as_u64).unwrap_or(0) as usize;
        let blocks = self.live.entry(message).or_default();
        while blocks.len() <= block {
            blocks.push(Block::text("", String::new()));
        }
        blocks[block] = Block {
            card: Some(card),
            ..Block::text("card", String::new())
        };
    }

    /// The agent's plan while its reply is written (protocol.md, "Messages and
    /// streaming"): its block, the whole of it each time it changes.
    fn plan(&mut self, f: &Value) {
        let message = s(f, "message");
        let block = f.get("block").and_then(Value::as_u64).unwrap_or(0) as usize;
        let blocks = self.live.entry(message).or_default();
        while blocks.len() <= block {
            blocks.push(Block::text("", String::new()));
        }
        blocks[block] = Block::of(&json!({"kind": "plan", "entries": f["entries"]}));
    }

    /// When the current step of the running reply `message` started, or `None` once
    /// its turn isn't running.
    pub fn step_started(&self, message: &str) -> Option<Instant> {
        self.step_since
            .get(message)
            .map(|(_, at)| *at)
            .or_else(|| self.synced_step_since.get(message).copied())
    }

    /// Every running reply's current step start time, by message id, for the chat list.
    pub fn step_times(&self) -> Vec<(String, Instant)> {
        self.runs
            .iter()
            .filter(|r| !r.quiet)
            .filter_map(|r| Some((r.message.clone(), self.step_started(&r.message)?)))
            .collect()
    }

    /// Updates `step_since` for every live run from its current blocks and tool calls.
    /// With `use_synced`, seeds runs waiting on reconnect's `step_ms` once tools are in.
    fn sync_step_times(&mut self, use_synced: bool) {
        let msgs: Vec<String> = self
            .runs
            .iter()
            .filter(|r| !r.quiet)
            .map(|r| r.message.clone())
            .collect();
        for msg in msgs {
            self.sync_step_time(&msg, use_synced);
        }
    }

    fn sync_step_time(&mut self, message: &str, use_synced: bool) {
        if !use_synced && self.synced_step_since.contains_key(message) {
            return;
        }
        let Some(run_id) = self
            .runs
            .iter()
            .find(|r| !r.quiet && r.message == message)
            .map(|r| r.id.clone())
        else {
            return;
        };
        let mut blocks = self.live.get(message).cloned().unwrap_or_default();
        place_tools(&mut blocks, self.tools.iter().filter(|t| t.run == run_id));
        let key = working_step(&blocks, &self.tools);
        if self
            .step_since
            .get(message)
            .is_some_and(|(at, _)| *at == key)
        {
            return;
        }
        let since = self
            .synced_step_since
            .remove(message)
            .unwrap_or_else(Instant::now);
        self.step_since.insert(message.to_string(), (key, since));
    }

    /// A view the agent showed or changed while its reply is written (protocol.md,
    /// "Views"): in its place among the reply's blocks, the whole of it each time.
    fn view_frame(&mut self, f: &Value) {
        let Some(view) = f.get("view").and_then(crate::weft::View::of) else {
            return;
        };
        let message = s(f, "message");
        let block = f.get("block").and_then(Value::as_u64).unwrap_or(0) as usize;
        let blocks = self.live.entry(message).or_default();
        while blocks.len() <= block {
            blocks.push(Block::text("", String::new()));
        }
        blocks[block] = Block {
            view: Some(std::sync::Arc::new(view)),
            fit: Fit::of(&f["view"]),
            ..Block::text("view", String::new())
        };
    }

    fn browser_state(&mut self, f: &Value) {
        let agent = s(f, "agent");
        let b = Browser {
            open: f.get("open").and_then(Value::as_bool).unwrap_or(false),
            person: f.get("person").and_then(Value::as_bool).unwrap_or(false),
            asked: s(f, "asked"),
            recording: f.get("recording").and_then(Value::as_bool).unwrap_or(false),
            steps: f.get("steps").and_then(Value::as_i64).unwrap_or(0),
        };
        if !b.open && self.watching.as_deref() == Some(agent.as_str()) {
            self.frame = None;
        }
        self.browsers.insert(agent, b);
    }

    /// The agent's browser, as last heard.
    pub fn browser(&self, agent: &str) -> Browser {
        self.browsers.get(agent).cloned().unwrap_or_default()
    }

    /// Watches `agent`'s browser, or stops watching with None. With `follow`, it
    /// only follows the agent's browsing, and doesn't keep the browser open
    /// past the agent's turn, as the person watching it does.
    pub fn watch(&mut self, agent: Option<String>, follow: bool) -> Option<Value> {
        if self.watching == agent && (agent.is_none() || self.watch_follows == follow) {
            self.watch_open = false;
            return None;
        }
        // The same browser, from following to watching or back, keeps its frame.
        if self.watching != agent {
            self.frame = None;
        }
        self.watch_follows = follow;
        let frame = if let Some(a) = agent.clone() {
            self.watch_frame(&a)
        } else {
            let old = self.watching.clone()?;
            let id = self.id("browser.watch");
            json!({"t": "cmd", "id": id, "name": "browser.watch", "args": {"agent": old, "on": false}})
        };
        self.watching = agent;
        Some(frame)
    }

    /// browser.watch for `agent`, as this device watches it: following or not, and
    /// at the size the window shows it, once that's known.
    fn watch_frame(&mut self, agent: &str) -> Value {
        let id = self.id("browser.watch");
        let mut args = json!({"agent": agent, "on": true, "follow": self.watch_follows});
        if std::mem::take(&mut self.watch_open) && !self.watch_follows {
            args["open"] = json!(true);
        }
        if let Some((w, h)) = self.watch_size {
            args["width"] = json!(w);
            args["height"] = json!(h);
        }
        json!({"t": "cmd", "id": id, "name": "browser.watch", "args": args})
    }

    /// The window shows the watched page `width` × `height` pixels of the screen: the
    /// instance is told when that changes, so its frames are no bigger than that.
    /// Rounded up to 32 pixels, so a panel being dragged wider asks again only now
    /// and then.
    pub fn show_page_at(&mut self, width: f32, height: f32) -> Option<Value> {
        let up = |v: f32| ((v.max(1.0) / 32.0).ceil() as u32) * 32;
        let size = (up(width), up(height));
        if self.watch_size == Some(size) {
            return None;
        }
        self.watch_size = Some(size);
        let agent = self.watching.clone()?;
        Some(self.watch_frame(&agent))
    }

    /// A picture of the watched browser's page: `head` says whose, and the page's
    /// size, which the person's clicks are in, whatever the picture's own size.
    pub fn take_page(&mut self, head: &Value, jpeg: Vec<u8>) {
        if self.watching.as_deref() != Some(s(head, "agent").as_str()) {
            return;
        }
        let seq = self.frame.as_ref().map_or(0, |p| p.seq) + 1;
        let size = |k: &str| head.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        self.frame = Some(PageFrame {
            jpeg,
            width: size("width"),
            height: size("height"),
            seq,
        });
        // Only the page is drawn again: the chat's rows are as they were.
        self.page_moved = true;
    }

    /// Ticks or unticks Save as on field `field` of the secret card for `call`.
    pub fn toggle_secret_keep(&mut self, call: &str, field: usize) {
        let key = format!("{call}/{field}");
        if !self.secret_unkept.remove(&key) {
            self.secret_unkept.insert(key);
        }
    }

    /// What the person filled in on the secret card for `call`, which `agent` asked
    /// for: each field's value, and the name to keep it as where Save as is ticked
    /// (`names`, as the card's Save as fields read now). None, saying so on the card,
    /// while a field is empty, since Fill with nothing would be a no.
    pub fn answer_secret(
        &mut self,
        agent: &str,
        call: &str,
        values: &[String],
        names: &[String],
    ) -> Option<Value> {
        if values.is_empty() || values.iter().any(|v| v.is_empty()) {
            self.secret_errors.insert(
                call.to_string(),
                "Fill in each field, or say Not now.".into(),
            );
            return None;
        }
        let fields: Vec<Value> = values
            .iter()
            .enumerate()
            .map(|(k, value)| {
                let kept = !self.secret_unkept.contains(&format!("{call}/{k}"));
                let name = names.get(k).map(|n| n.trim()).unwrap_or_default();
                if kept && !name.is_empty() {
                    json!({"value": value, "save": name})
                } else {
                    json!({"value": value})
                }
            })
            .collect();
        self.secret_errors.remove(call);
        self.secret_sending.insert(call.to_string());
        Some(
            json!({"t": "cmd", "id": format!("app.secret_fill:{call}"), "name": "browser.secret", "args": {"agent": agent, "fields": fields}}),
        )
    }

    /// Not now, on the secret card for `call`.
    pub fn decline_secret(&mut self, agent: &str, call: &str) -> Value {
        self.secret_errors.remove(call);
        self.secret_sending.insert(call.to_string());
        json!({"t": "cmd", "id": format!("app.secret_fill:{call}"), "name": "browser.secret", "args": {"agent": agent, "fields": []}})
    }

    /// Starts or stops recording what the person does in the watched browser, which
    /// they've taken over, to teach its agent the task.
    pub fn record_browser(&mut self, on: bool) -> Option<Value> {
        let agent = self.watching.clone()?;
        let id = self.id("browser.hand");
        Some(
            json!({"t": "cmd", "id": id, "name": "browser.record", "args": {"agent": agent, "on": on}}),
        )
    }

    /// Takes over the watched browser, or hands it back.
    pub fn take_browser(&mut self, take: bool) -> Option<Value> {
        let agent = self.watching.clone()?;
        let id = self.id("browser.hand");
        let name = if take { "browser.take" } else { "browser.give" };
        Some(json!({"t": "cmd", "id": id, "name": name, "args": {"agent": agent}}))
    }

    /// A command on the watched browser was refused because it isn't the person's, or
    /// isn't open: what the app took it to be is put right.
    fn not_theirs(&mut self, code: &str) {
        let Some(b) = self
            .watching
            .clone()
            .and_then(|a| self.browsers.get_mut(&a))
        else {
            return;
        };
        match code {
            "not_open" => {
                b.open = false;
                b.person = false;
            }
            "not_yours" => b.person = false,
            _ => {}
        }
    }

    /// The person's click, wheel, key or text, on the watched browser. A click takes
    /// the browser over first, if they haven't yet, in the same go: the instance
    /// handles a session's commands in order, so the click lands once it's theirs.
    /// Anything else waits for them to have it.
    pub fn browser_input(&mut self, mut input: Value) -> Vec<Value> {
        let Some(agent) = self.watching.clone() else {
            return Vec::new();
        };
        let b = self.browser(&agent);
        let click = input["kind"] == "click";
        if !b.open || !(b.person || click) {
            return Vec::new();
        }
        let mut frames = Vec::new();
        if !b.person {
            frames.extend(self.take_browser(true));
            // Theirs until the instance says otherwise, so the keys after the
            // click go to the page while browser.take's answer is on its way.
            if let Some(b) = self.browsers.get_mut(&agent) {
                b.person = true;
            }
        }
        input["agent"] = json!(agent);
        let id = self.id("browser.input");
        frames.push(json!({"t": "cmd", "id": id, "name": "browser.input", "args": input}));
        frames
    }

    fn result(&mut self, f: &Value) {
        let id = s(f, "id");
        if self.picker_result(&id, f) {
            return;
        }
        if id.starts_with("app.shape_")
            || id.starts_with("app.drawing_")
            || id.starts_with(picture::SAVE)
        {
            self.picture_saved(&id, f);
            self.legacy_looks.answered(
                &id,
                Rc::make_mut(&mut self.agents).as_mut_slice(),
                f.get("error").map(|e| s(e, "message")),
                f["local_shape"] == true,
            );
            self.dirty.insert(List::Agents);
            return;
        }
        if self.whatsnew_result(&id, f) {
            return;
        }
        if self.agent_files_result(&id, f) {
            return;
        }
        if self.counts_result(&id, f) {
            return;
        }
        // A list page's Save: saved, its draft goes; refused, it stays, and the branch
        // for its command says why.
        self.drafts.answered(&id, f.get("error").is_none());
        if self.shop_result(&id, f) {
            return;
        }
        if id.starts_with("app.spools_") {
            self.spools_result(&id, f);
            return;
        }
        // A group chat made here: the chat shows it.
        if id.starts_with("app.room_create") {
            self.room_create_answered(&id, f);
            return;
        }
        if id.starts_with("app.room_summary") {
            self.room_usage_came(f);
            return;
        }
        // What's read, kept on the instance: nothing to say of it, even from an
        // instance that doesn't keep it.
        if id.starts_with("app.read") {
            return;
        }
        if self.take_app_answer(&id, f) {
            return;
        }
        if self.take_live_answer(&id, f) {
            return;
        }
        if self.take_watch_answer(&id, f) {
            return;
        }
        if self.take_clip_answer(&id, f) {
            return;
        }
        if self.take_chat_answer(&id, f) {
            return;
        }
        // The tree for a view's filters and sorts; a refusal shows nothing new.
        if self.take_filter_answer(&id, f) {
            return;
        }
        // Compact now, or Start a fresh session: the chat shows what came of it, and
        // a refusal, as while the agent is answering, is said.
        if id.starts_with("app.context") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        // A folder made: the agent it was made for goes in, and the app has it named.
        if id.starts_with("app.folder_new") {
            if let Some(g) = f.pointer("/value/group/id").and_then(Value::as_str) {
                self.made_folder = Some(g.to_string());
                if let Some(agent) = self.folder_for.take() {
                    let f = self.group_agent(&agent, Some(g));
                    self.to_send.push(f);
                }
            } else if let Some(e) = f.get("error") {
                self.folder_for = None;
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if id.starts_with("browser.watch") || id.starts_with("browser.hand") {
            if let Some(v) = f.get("value") {
                if v.get("agent").is_some() {
                    self.browser_state(v);
                }
            }
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                self.not_theirs(&s(e, "code"));
            }
            return;
        }
        if id.starts_with("browser.input") {
            if let Some(e) = f.get("error") {
                self.not_theirs(&s(e, "code"));
            }
            return;
        }
        if self.take_computer_answer(&id, f) {
            return;
        }
        // The answer on a secret card: the card's own frame says how it went, and a
        // refusal shows on the card, which still asks.
        if let Some(call) = id.strip_prefix("app.secret_fill:") {
            if let Some(e) = f.get("error") {
                self.secret_sending.remove(call);
                self.secret_errors.insert(call.to_string(), s(e, "message"));
            }
            return;
        }
        // A value shown on the Secrets page, and an ask card's answer.
        if self.take_vault_answer(&id, f) {
            return;
        }
        // A card for the composer, the person's boards, or a refresh of cards.
        if self.take_card_answer(&id, f) {
            return;
        }
        // Sign in on a spool card (src/model/spool_card.rs).
        if self.take_spool_app_answer(&id, f) {
            return;
        }
        if self.take_spool_answer(&id, f) {
            return;
        }
        // Turn on, on a routine's card (src/model/routine_off.rs).
        if self.take_routine_on_answer(&id, f) {
            return;
        }
        // Test the gate, on a routine's card (src/model/routine_card.rs).
        if self.take_routine_card_answer(&id, f) {
            return;
        }
        // Switch back or New chat, on a chat's fallback card (src/model/model_fallback.rs).
        if self.take_fallback_answer(&id, f) {
            return;
        }
        // Try again, on a failed reply's card (src/model/run_failed.rs).
        if self.take_retry_answer(&id, f) {
            return;
        }
        // Allow, Ask each time or Not now, on an access card (src/model/access_card.rs).
        if self.take_access_answer(&id, f) {
            return;
        }
        // Move back, on a group chat member's backup card (src/model/member_backup.rs).
        if self.take_member_back_answer(&id, f) {
            return;
        }
        // An answer on a draft card (src/model/draft_card.rs).
        if self.take_draft_answer(&id, f) {
            return;
        }
        // An answer on a bug card (src/model/bug_card.rs).
        if self.take_bug_answer(&id, f) {
            return;
        }
        // A T3 thread's answer, the start form's, or the threads followed (src/model/t3.rs).
        if self.take_t3_answer(&id, f) {
            return;
        }
        // What Acta's panels beside the chat asked.
        if self.take_panel_answer(&id, f) {
            return;
        }
        // A link pasted in the composer, looked up: its preview, or its site when the
        // lookup failed.
        if let Some(url) = id.strip_prefix("app.preview:") {
            let url = url.rsplit_once('#').map_or(url, |(u, _)| u).to_string();
            let preview = match f.pointer("/value/link") {
                Some(v) if f.get("error").is_none() => Preview::Ready(link_of(v)),
                _ => Preview::Failed,
            };
            self.link_previews.insert(url, preview);
            return;
        }
        // The files the @ picker asked for, unless it has asked for others since.
        if id.starts_with("app.agent_files") {
            if let Some((asked, agent, query)) = self.files_asking.take() {
                if asked != id {
                    self.files_asking = Some((asked, agent, query));
                    return;
                }
                let files = f
                    .pointer("/value/files")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .map(|v| FoundFile {
                                path: s(v, "path"),
                                name: s(v, "name"),
                                place: s(v, "where"),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.found_files = (agent, query, files);
            }
            return;
        }
        // One of the pictures a reply names, for the viewer: it opens on them once
        // they're all kept, without those that couldn't be.
        if let Some((group, got)) = self.mention_stack.as_mut() {
            if let Some(k) = id
                .strip_prefix(group.as_str())
                .and_then(|r| r.strip_prefix('#'))
                .and_then(|k| k.parse::<usize>().ok())
            {
                if let Some(slot) = got.get_mut(k) {
                    *slot = Some(f.pointer("/value/file").map(FileRef::of));
                }
                if got.iter().all(Option::is_some) {
                    let stack: Vec<FileRef> = got.iter().flatten().flatten().cloned().collect();
                    self.mention_stack = None;
                    if let Some(frame) = self.view_stack(&stack) {
                        self.to_send.push(frame);
                    }
                }
                return;
            }
        }
        // A file a reply named, kept as the person's: a picture opens in the viewer
        // as the chat's do, anything else in its own program once it's here.
        if id.starts_with("app.agent_file") {
            match (f.get("error"), f.pointer("/value/file")) {
                (Some(e), _) => self.notices.push(s(e, "message")),
                (None, Some(file)) => {
                    let file = FileRef::of(file);
                    let frame = if file.image() {
                        self.view(&file)
                    } else {
                        self.open_file(&file)
                    };
                    if let Some(frame) = frame {
                        self.to_send.push(frame);
                    }
                }
                _ => {}
            }
            return;
        }
        if let Some(name) = id.strip_prefix("app.mcp_test:") {
            // The instance keeps what it found, which Spools' Installed list shows.
            if self.spools.loaded {
                self.mcp_stale = true;
            }
            let found = match f.get("error") {
                Some(e) if s(e, "code") == "sign_in_needed" => {
                    self.mcp_stale = true;
                    McpTest::NeedsSignIn
                }
                Some(e) => McpTest::Failed(s(e, "message")),
                None => McpTest::Works(
                    f.pointer("/value/tools")
                        .and_then(Value::as_array)
                        .map(|l| {
                            l.iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default(),
                    (f.pointer("/value/signed_in") == Some(&Value::Bool(true))).then(|| {
                        f.pointer("/value/signed_in_as")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string()
                    }),
                ),
            };
            self.mcp_tests.insert(name.to_string(), found);
            return;
        }
        // The address the person's browser opens to sign in to an MCP server.
        if let Some(name) = id.strip_prefix("app.mcp_sign_in:") {
            match f.get("error") {
                Some(e) => {
                    self.mcp_signing.remove(name);
                    // The card says it too, where the person looks.
                    self.sign_in_why.insert(name.to_string(), s(e, "message"));
                    self.notices.push(s(e, "message"));
                }
                None => {
                    if let Some(url) = f.pointer("/value/url").and_then(Value::as_str) {
                        self.sign_in_pages.insert(name.to_string(), url.to_string());
                        self.sign_in_why.remove(name);
                        self.to_browse.push(url.to_string());
                    }
                }
            }
            return;
        }
        if id == "app.mcp_signed_in" {
            self.mcp_signing.clear();
            match f.get("error") {
                Some(e) => self.notices.push(s(e, "message")),
                None => {
                    let server = f
                        .pointer("/value/server")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    self.mcp_tests.remove(server);
                    self.notices.push(format!("Signed in to {server}"));
                }
            }
            self.mcp_stale = true;
            return;
        }
        if let Some(agent) = id.strip_prefix("app.workers:") {
            if let Some(v) = f.get("value") {
                let now = now_ms();
                let listed: Vec<Worker> = v
                    .get("workers")
                    .and_then(Value::as_array)
                    .map(|ws| ws.iter().map(|w| Worker::of(w, now)).collect())
                    .unwrap_or_default();
                self.workers.retain(|w| w.agent != agent);
                self.workers.extend(listed);
                let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
                self.worker_rooms.insert(
                    agent.to_string(),
                    WorkerRoom {
                        most: n("most"),
                        tokens_today: n("tokens_today"),
                        budget: v.get("budget").and_then(Budget::of).unwrap_or_default(),
                    },
                );
            }
            return;
        }
        if id == "app.peek" {
            if let (Some(v), Some(p)) = (f.get("value"), self.peek.as_mut()) {
                if s(&v["worker"], "id") == p.worker {
                    p.steps = v
                        .get("steps")
                        .and_then(Value::as_array)
                        .map(|l| {
                            l.iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default();
                    p.words = s(v, "words");
                }
            }
            return;
        }
        if id.starts_with("app.worker_cmd") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if let Some(conversation) = id.strip_prefix("app.queue:") {
            if let Some(v) = f.get("value") {
                self.queues
                    .insert(conversation.to_string(), Model::queue_of(v));
            }
            return;
        }
        if id == "app.pins" || id == "app.pins.more" {
            let Some(v) = f.get("value") else {
                self.pins_asked = false;
                return;
            };
            let pins: Vec<Pin> = v
                .get("messages")
                .and_then(Value::as_array)
                .map(|ms| {
                    ms.iter()
                        .map(|m| Pin {
                            message: self.message_of(m),
                            at: m.pointer("/pinned/at").and_then(Value::as_i64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
            if id == "app.pins" {
                self.pins = pins;
            } else {
                for p in pins {
                    if !self.pins.iter().any(|o| o.message.id == p.message.id) {
                        self.pins.push(p);
                    }
                }
            }
            self.pins_more = v.get("more").and_then(Value::as_bool).unwrap_or(false);
            self.pins_count = v
                .get("count")
                .and_then(Value::as_u64)
                .map_or(self.pins.len(), |n| n as usize);
            self.pins_asked = false;
            return;
        }
        if id.starts_with("app.branch_") {
            match f.get("error") {
                Some(e) => self.notices.push(s(e, "message")),
                None => {
                    let made = f
                        .pointer("/value/conversation")
                        .and_then(Value::as_str)
                        .map(String::from);
                    self.show_branch(made);
                }
            }
            return;
        }
        if id.starts_with("app.aside_") {
            if let Some(a) = self.asides.iter_mut().find(|a| a.id == id) {
                match f.get("error") {
                    Some(e) => a.error = Some(s(e, "message")),
                    None => {
                        a.answer = Some(
                            f.pointer("/value/reply")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string(),
                        )
                    }
                }
            }
            return;
        }
        if id.starts_with("app.unsay_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if id.starts_with("app.pin_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if id.starts_with("app.import_scan") {
            self.import_loading = false;
            self.import_sources = f
                .pointer("/value/sources")
                .and_then(Value::as_array)
                .map(|ss| ss.iter().map(ImportSource::of).collect())
                .unwrap_or_default();
            if let Some(e) = f.get("error") {
                self.import_done = Some(ImportDone {
                    text: s(e, "message"),
                    error: true,
                    ..ImportDone::default()
                });
            }
            return;
        }
        if id.starts_with("app.import_run") {
            let from = self.importing.take().unwrap_or_default();
            self.import_done = Some(match f.get("error") {
                Some(e) => ImportDone {
                    from,
                    text: s(e, "message"),
                    not: Vec::new(),
                    error: true,
                },
                None => ImportDone {
                    from,
                    text: f
                        .pointer("/value/text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    not: f
                        .pointer("/value/not")
                        .and_then(Value::as_array)
                        .map(|ns| {
                            ns.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_default(),
                    error: false,
                },
            });
            return;
        }
        if id == "app.tasks" || id == "app.tasks_older" {
            let page: Vec<Task> = f
                .pointer("/value/tasks")
                .and_then(Value::as_array)
                .map(|ts| ts.iter().map(Task::of).collect())
                .unwrap_or_default();
            if id == "app.tasks" {
                self.tasks = page;
            } else {
                for t in page {
                    if !self.tasks.iter().any(|k| k.id == t.id) {
                        self.tasks.push(t);
                    }
                }
            }
            self.tasks_more = f
                .pointer("/value/more")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            return;
        }
        if id.starts_with("app.task_cmd") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if id.starts_with("app.queue_cmd") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            return;
        }
        if id.starts_with("app.find") {
            let results = f
                .pointer("/value/results")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            self.take_found(&id, &results);
            return;
        }
        if id.starts_with("app.switch") {
            if id == self.switch.asked {
                let results = f
                    .pointer("/value/results")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                self.switch.hits = self.hits_of(&results);
                self.switch.found = std::mem::take(&mut self.switch.asked_for);
                self.switch.asked.clear();
            }
            return;
        }
        if id.starts_with("app.search") {
            if id != self.search_id {
                return;
            }
            let results = f
                .pointer("/value/results")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            self.hits = self.hits_of(&results);
        } else if id.starts_with("app.door") {
            let Some((message, at)) = self.door_waiting.remove(&id) else {
                return;
            };
            let answer = match f.get("error") {
                Some(e) => Err(s(e, "message")),
                None => Ok(f.pointer(at).cloned().unwrap_or(Value::Null)),
            };
            self.door_answers.push((message, answer));
        } else if id.starts_with("app.plugins") {
            self.plugins = f
                .pointer("/value/plugins")
                .and_then(Value::as_array)
                .map(|ps| ps.iter().map(Plugin::of).collect())
                .unwrap_or_default();
            // The open panel's plugin may have been allowed more, or less.
            if let Some(open) = &mut self.panel {
                match self.plugins.iter().find(|p| p.id == open.plugin.id) {
                    Some(p) => open.plugin = p.clone(),
                    None => self.panel = None,
                }
            }
        } else if id.starts_with("app.move") {
            // Once it's there, the core says so (core.moved); a failure is said now.
            if let Some(e) = f.get("error") {
                self.moving = None;
                self.notices
                    .push(format!("The move didn't happen: {}", s(e, "message")));
            }
        } else if id.starts_with("app.plugin_get") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            let Some(v) = f.get("value") else { return };
            let plugin = Plugin::of(v.get("plugin").unwrap_or(&Value::Null));
            let files = v
                .get("files")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                        .collect()
                })
                .unwrap_or_default();
            self.panel = Some(OpenPanel { plugin, files });
        } else if id.starts_with("app.plugin_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.plugins_stale = true;
        } else if id.starts_with("app.updates") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            if let Some(v) = f.get("value") {
                let yes = |k: &str| v.get(k).and_then(Value::as_bool) == Some(true);
                self.updates = Some(Updates {
                    auto: yes("auto"),
                    may: yes("may"),
                    owner: yes("owner"),
                    can: yes("can"),
                    why: s(v, "why"),
                    container: yes("container"),
                    updater: yes("updater"),
                    add_updater: s(v, "add_updater"),
                });
                if let Some(u) = v.get("update").filter(|u| !s(u, "state").is_empty()) {
                    self.server_update = Some(ServerUpdate::of(u));
                }
            }
        } else if id.starts_with("app.update_now") {
            match (f.get("error"), f.get("value")) {
                (Some(e), _) => self.notices.push(s(e, "message")),
                (None, Some(v)) => self.server_update = Some(ServerUpdate::of(v)),
                _ => {}
            }
        } else if id.starts_with("app.status_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            self.new_status_token = f
                .pointer("/value/token")
                .and_then(Value::as_str)
                .map(String::from);
            self.status_token = Some(id.starts_with("app.status_on"));
            // One made here was saved to no file.
            self.status_saved = None;
        } else if id.starts_with("app.scripts_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            if id.starts_with("app.scripts_get") {
                self.status_token = Some(
                    f.pointer("/value/status_since")
                        .is_some_and(|v| !v.is_null()),
                );
                let text = |key: &str| {
                    f.pointer(key)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string()
                };
                let (path, by) = (text("/value/status_path"), text("/value/status_by"));
                self.status_saved =
                    (self.status_token == Some(true) && !path.is_empty()).then_some((path, by));
            }
            let port = f
                .pointer("/value/port")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let on = if id.starts_with("app.scripts_get") {
                f.pointer("/value/on").and_then(Value::as_bool) == Some(true)
            } else {
                id.starts_with("app.scripts_on")
            };
            self.script_token = f
                .pointer("/value/token")
                .and_then(Value::as_str)
                .map(String::from);
            self.scripts = Some((on, port));
        } else if id.starts_with("app.tables") {
            self.tables = f
                .pointer("/value/tables")
                .and_then(Value::as_array)
                .map(|ts| {
                    ts.iter()
                        .map(|t| SharedTable {
                            name: s(t, "name"),
                            description: s(t, "description"),
                            owner: s(t, "owner"),
                            rows: t.get("rows").and_then(Value::as_u64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.table_rows") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                self.table_open = None;
                return;
            }
            self.table_more = f.pointer("/value/more").and_then(Value::as_bool) == Some(true);
            self.table_rows = f
                .pointer("/value/rows")
                .and_then(Value::as_array)
                .map(|rs| {
                    rs.iter()
                        .map(|r| TableRow {
                            id: r.get("id").and_then(Value::as_i64).unwrap_or(0),
                            by: s(r, "by"),
                            untrusted: r.get("untrusted").and_then(Value::as_bool) == Some(true),
                            data: fields_of(r.get("data").unwrap_or(&Value::Null)),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.table_drop") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
        } else if id.starts_with("app.skills") {
            self.skills = f
                .pointer("/value/skills")
                .and_then(Value::as_array)
                .map(|ss| {
                    ss.iter()
                        .map(|k| Skill {
                            name: s(k, "name"),
                            description: s(k, "description"),
                            body: s(k, "body"),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.device_revoke") || id.starts_with("app.account_delete") {
            // A deleted account's sessions close with 4001 and the core signs out, so only
            // a refusal needs saying.
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
        } else if id.starts_with("app.phones") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else {
                self.phones = f.pointer("/value/on").and_then(Value::as_bool);
            }
        } else if id.starts_with("app.relay") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if f.pointer("/value/on").and_then(Value::as_bool) == Some(true) {
                self.relay = Some(
                    f.pointer("/value/url")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                );
            } else {
                self.relay = Some(String::new());
            }
        } else if id.starts_with("app.people") {
            if let Some(e) = f.get("error") {
                self.people_refused = Some(s(e, "message"));
                self.people.clear();
            } else {
                self.people_refused = None;
                self.people = f
                    .pointer("/value/users")
                    .and_then(Value::as_array)
                    .map(|us| {
                        us.iter()
                            .map(|u| Person {
                                id: s(u, "user"),
                                username: s(u, "username"),
                                role: s(u, "role"),
                                computers: u.get("computers").and_then(Value::as_i64),
                                computers_awake: u
                                    .get("computers_awake")
                                    .and_then(Value::as_i64)
                                    .unwrap_or(0),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
        } else if id.starts_with("app.plog") {
            self.people_log = f
                .pointer("/value/entries")
                .and_then(Value::as_array)
                .map(|es| {
                    es.iter()
                        .map(|e| PeopleEntry {
                            text: s(e, "text"),
                            by: s(e, "by"),
                            at: e.get("at").and_then(Value::as_i64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.invites") {
            self.invites = f
                .pointer("/value/invites")
                .and_then(Value::as_array)
                .map(|is| {
                    is.iter()
                        .map(|i| Invite {
                            id: s(i, "invite"),
                            role: s(i, "role"),
                            uses: i.get("uses").and_then(Value::as_i64).unwrap_or(0),
                            expires: i.get("expires").and_then(Value::as_i64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.invite_made") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if let Some(v) = f.get("value") {
                // The core adds the link, for an instance at an http:// or https:// address.
                let link = v
                    .get("link")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| s(v, "code"));
                self.invite_made = Some((
                    link,
                    s(v, "role"),
                    v.get("expires").and_then(Value::as_i64).unwrap_or(0),
                ));
            }
            self.people_stale = true;
        } else if let Some(who) = id.strip_prefix("app.reset:") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if let Some(v) = f.get("value") {
                let who = who.rsplit_once('_').map_or(who, |(w, _)| w);
                let link = v
                    .get("link")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| s(v, "code"));
                self.reset_made = Some((
                    who.to_string(),
                    link,
                    v.get("expires").and_then(Value::as_i64).unwrap_or(0),
                ));
            }
        } else if id.starts_with("app.person") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.people_stale = true;
        } else if id.starts_with("app.link") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if let Some(v) = f.get("value") {
                self.link = Some((
                    s(v, "qr"),
                    v.get("expires").and_then(Value::as_i64).unwrap_or(0),
                ));
                self.link_text = Some(s(v, "text")).filter(|t| !t.is_empty());
                self.joined = None;
            }
        } else if id.starts_with("app.link_answer") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
        } else if id.starts_with("app.device_list") {
            if let Some(ds) = f.pointer("/value/devices").and_then(Value::as_array) {
                self.devices = ds
                    .iter()
                    .map(|d| DeviceRow {
                        id: s(d, "id"),
                        name: s(d, "name"),
                        kind: s(d, "kind"),
                        seen: d.get("seen").and_then(Value::as_i64).unwrap_or(0),
                        online: d.get("online").and_then(Value::as_bool) == Some(true),
                    })
                    .collect();
            }
        } else if id.starts_with("app.password_set") {
            if let Some(e) = f.get("error") {
                self.password_error = Some(s(e, "message"));
            } else {
                self.password_error = None;
                self.has_password = Some(true);
            }
        } else if id.starts_with("app.flows") {
            self.flows = f
                .pointer("/value/flows")
                .and_then(Value::as_array)
                .map(|fs| fs.iter().map(RunningFlow::of).collect())
                .unwrap_or_default();
        } else if id.starts_with("app.routines") {
            self.routines = f
                .pointer("/value/routines")
                .and_then(Value::as_array)
                .map(|rs| rs.iter().map(Routine::of).collect())
                .unwrap_or_default();
            self.dirty.insert(List::Messages);
        } else if id.starts_with("app.recent_files") {
            self.recent_files = f
                .pointer("/value/files")
                .and_then(Value::as_array)
                .map(|fs| {
                    fs.iter()
                        .map(|v| RecentFile {
                            file: FileRef::of(v),
                            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.runs_of_routine") {
            self.routine_runs = f
                .pointer("/value/runs")
                .and_then(Value::as_array)
                .map(|rs| rs.iter().map(RoutineRun::of).collect())
                .unwrap_or_default();
            // Its versions come with its runs, the first time it opens.
            if self.routine_versions.is_empty() {
                if let Some(routine) = self.routine_runs_for.clone() {
                    let frame = self.load_routine_versions(&routine);
                    self.to_send.push(frame);
                }
            }
        } else if id.starts_with("app.routine_versions") {
            self.routine_versions = f
                .pointer("/value/revisions")
                .and_then(Value::as_array)
                .map(|vs| vs.iter().map(RoutineVersion::of).collect())
                .unwrap_or_default();
        } else if id.starts_with("app.routine_rollback") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
        } else if id.starts_with("app.routine_test") {
            if id == self.routine_test_id {
                self.routine_test = Some(match (f.get("value"), f.get("error")) {
                    (Some(v), _) => RoutineTest::of(v),
                    (None, e) => RoutineTest {
                        status: "failed".into(),
                        said: e.map(|e| s(e, "message")).unwrap_or_default(),
                        ..RoutineTest::default()
                    },
                });
            }
        } else if id.starts_with("app.routine_state") {
            match (
                f.pointer("/value/state").and_then(Value::as_object),
                f.get("error"),
            ) {
                (Some(state), _) => {
                    let mut kept: Vec<(String, String)> = state
                        .iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                        .collect();
                    kept.sort();
                    self.routine_state = kept;
                }
                (None, Some(e)) => self.notices.push(s(e, "message")),
                _ => {}
            }
        } else if id.starts_with("app.schedule_next") {
            // A schedule that isn't one yet, while it's typed, has no next runs.
            if id == self.schedule_next_id {
                self.schedule_next = f
                    .pointer("/value/next")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_i64).collect())
                    .unwrap_or_default();
                self.schedule_estimate =
                    gates::Estimate::of(f.pointer("/value/estimate").unwrap_or(&Value::Null));
            }
        } else if id.starts_with("app.calendar_routines") {
            if id == self.routine_week_id {
                self.routine_week = f
                    .pointer("/value/routines")
                    .and_then(Value::as_array)
                    .map(|rs| {
                        rs.iter()
                            .map(|r| {
                                let times = r.get("times").and_then(Value::as_array);
                                let times = times.map(|a| a.iter().filter_map(Value::as_i64));
                                (s(r, "id"), times.map(Iterator::collect).unwrap_or_default())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
            }
        } else if id.starts_with("app.routine_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if f.pointer("/value/waiting") == Some(&Value::Bool(true)) {
                self.notices.push("It runs once the chat is free".into());
            }
            self.routines_stale = true;
        } else if id.starts_with("app.proposals") {
            self.proposals = f
                .pointer("/value/proposals")
                .and_then(Value::as_array)
                .map(|ps| ps.iter().map(Proposal::of).collect())
                .unwrap_or_default();
        } else if id.starts_with("app.proposal_") {
            // A kept skill or note is in its list now; a refusal says why.
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.proposals_stale = true;
            self.skills_stale = true;
            self.notes_stale = true;
        } else if id.starts_with("app.skill_put") || id.starts_with("app.skill_delete") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.skills_stale = true;
            // A skill renamed: the fixes proposed for it name it by its new name.
            self.proposals_stale = true;
        } else if id.starts_with("app.memory_list") {
            self.notes = f
                .pointer("/value/memories")
                .and_then(Value::as_array)
                .map(|ns| {
                    ns.iter()
                        .map(|n| Note {
                            id: n.get("id").and_then(Value::as_i64).unwrap_or(0),
                            text: s(n, "text"),
                            shared: n.get("shared").and_then(Value::as_bool).unwrap_or(false),
                            by: s(n, "by"),
                            at: n.get("at").and_then(Value::as_i64).unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.memory_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.notes_stale = true;
        } else if id.starts_with("app.rule") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            if let Some(list) = f.pointer("/value/rules") {
                self.rules = Rule::all(list);
            }
            if id.starts_with("app.rule_check") {
                if let Some(v) = f.get("value") {
                    self.what_if = Some(WhatIf::of(v));
                }
            }
        } else if id.starts_with("app.defaults") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            if let Some(d) = f.pointer("/value/defaults") {
                self.take_defaults(d, id.starts_with("app.defaults_get"));
            }
        } else if id.starts_with("app.profile") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                return;
            }
            let pr = f.pointer("/value/profile").cloned().unwrap_or(Value::Null);
            self.profile = Some((
                s(&pr, "text"),
                pr.get("revision").and_then(Value::as_i64).unwrap_or(0),
                s(&pr, "by"),
            ));
            self.profile_came = true;
        } else if id.starts_with("app.activity") {
            self.activity = f
                .pointer("/value/activity")
                .and_then(Value::as_array)
                .map(|es| {
                    es.iter()
                        .map(|e| Activity {
                            kind: s(e, "kind"),
                            text: s(e, "text"),
                            by: s(e, "by"),
                            at: e.get("at").and_then(Value::as_i64).unwrap_or(0),
                            status: s(e, "status"),
                            why: s(e, "why"),
                            proposal: s(e, "proposal"),
                            undo: e.get("undo").and_then(Value::as_bool).unwrap_or(false),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.vexport") {
            self.view_exported(&id, f);
        } else if id.starts_with("app.actexport") {
            if let Some(csv) = f.pointer("/value/csv").and_then(Value::as_str) {
                self.exported = Some(csv.to_string());
            }
        } else if id.starts_with("app.summary") {
            if id != self.summary_request {
                return;
            }
            self.summary = f.get("value").map(|v| {
                let n = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
                Summary {
                    memories: n("memories"),
                    skills: n("skills"),
                    tables: n("tables"),
                    files: n("files"),
                    bytes: n("bytes"),
                    routines: n("routines"),
                    tokens_today: n("tokens_today"),
                    tokens_month: n("tokens_month"),
                    models: v
                        .get("models_month")
                        .and_then(Value::as_array)
                        .map(|ms| {
                            ms.iter()
                                .map(|m| {
                                    let model = s(m, "model");
                                    // The instance names each; one from before it did,
                                    // by its value, and "" as Earlier.
                                    let name = match s(m, "name") {
                                        n if !n.is_empty() => n,
                                        _ if model.is_empty() => "Earlier".to_string(),
                                        _ => model.clone(),
                                    };
                                    ModelTokens {
                                        model,
                                        name,
                                        tokens: m
                                            .get("tokens")
                                            .and_then(Value::as_i64)
                                            .unwrap_or(0),
                                        fallback: m
                                            .get("fallback")
                                            .and_then(Value::as_bool)
                                            .unwrap_or(false),
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                    secrets: knows_secrets(v.get("secrets")),
                    others: knows_secrets(v.get("others")),
                }
            });
        } else if id.starts_with("app.secret_give") {
            // Given or taken off: its Knows as the instance has it now.
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            if let Some(agent) = self.editing.clone() {
                let cmd = self.summary_cmd(&agent);
                self.to_send.push(cmd);
            }
        } else if id.starts_with("app.revisions") {
            if id != self.revisions_request {
                return;
            }
            self.revisions = f
                .pointer("/value/revisions")
                .and_then(Value::as_array)
                .map(|rs| {
                    rs.iter()
                        .map(|r| Revision {
                            revision: r.get("revision").and_then(Value::as_i64).unwrap_or(0),
                            by: s(r, "by"),
                            at: r.get("at").and_then(Value::as_i64).unwrap_or(0),
                            instructions: r
                                .pointer("/agent/instructions")
                                .and_then(Value::as_str)
                                .unwrap_or_default()
                                .to_string(),
                        })
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.mcp_list") {
            self.mcp_servers = f
                .pointer("/value/servers")
                .and_then(Value::as_array)
                .map(|ss| ss.iter().map(McpServer::of).collect())
                .unwrap_or_default();
        } else if id.starts_with("app.secrets") {
            self.take_secrets(f);
        } else if id.starts_with("app.mcp_") || id.starts_with("app.secret_") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.mcp_stale = true;
        } else if id.starts_with("app.registry") {
            self.registry_loading = false;
            if let Some(e) = f.get("error") {
                self.registry_error = Some(s(e, "message"));
                return;
            }
            self.registry_error = None;
            self.registry = f
                .pointer("/value/agents")
                .and_then(Value::as_array)
                .map(|as_| {
                    as_.iter()
                        .map(|a| Listed {
                            id: s(a, "id"),
                            name: s(a, "name"),
                            description: s(a, "description"),
                            how: a.get("how").and_then(Value::as_str).map(str::to_string),
                            needs: a.get("needs").and_then(Value::as_str).map(str::to_string),
                            installed: a
                                .get("installed")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            icon: a
                                .get("icon_svg")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.program_ids = f
                .pointer("/value/programs")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| v.as_str().map(|id| (k.clone(), id.to_string())))
                        .collect()
                })
                .unwrap_or_default();
        } else if id.starts_with("app.login") {
            self.login_answered(f);
        } else if id.starts_with("app.install") || id.starts_with("app.program") {
            if id.starts_with("app.install") {
                self.installing = None;
            }
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            }
            self.programs_stale = true;
        } else if id.starts_with("app.acp") {
            self.programs_known = true;
            self.programs = f
                .pointer("/value/programs")
                .and_then(Value::as_array)
                .map(|ps| ps.iter().map(|p| s(p, "name")).collect())
                .unwrap_or_default();
            self.program_titles = f
                .pointer("/value/programs")
                .and_then(Value::as_array)
                .map(|ps| {
                    ps.iter()
                        .filter_map(|p| {
                            let title = p.get("title").and_then(Value::as_str)?;
                            Some((s(p, "name"), title.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.installed = f
                .pointer("/value/programs")
                .and_then(Value::as_array)
                .map(|ps| {
                    ps.iter()
                        .map(|p| Program {
                            name: s(p, "name"),
                            source: s(p, "source"),
                            version: s(p, "version"),
                            settings: p
                                .get("settings")
                                .and_then(Value::as_array)
                                .map(|ks| {
                                    ks.iter()
                                        .filter_map(Value::as_str)
                                        .map(str::to_string)
                                        .collect()
                                })
                                .unwrap_or_default(),
                            share: p.get("share").filter(|v| v.is_object()).map(|sh| Share {
                                tokens: sh.get("tokens").and_then(Value::as_i64).unwrap_or(0),
                                per: s(sh, "per"),
                                left: sh.get("left").and_then(Value::as_i64),
                                members: ids(sh.get("members")),
                            }),
                            members: ids(p.get("members")),
                            limits: p.get("limits").and_then(PlanLimits::of),
                            pool: p.get("pool").and_then(pools::Pool::of),
                            login: p.get("login").and_then(logins::Login::of),
                        })
                        .collect()
                })
                .unwrap_or_default();
            self.programs_owner = f
                .pointer("/value/owner")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            self.sandboxes = f
                .pointer("/value/sandboxes")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            self.can_private = f
                .pointer("/value/private")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if let Some(v) = f.get("value") {
                self.computers_listed(v);
            }
        } else if id.starts_with("app.place") || id.starts_with("app.private") {
            // Where it runs was refused, as on an instance without sandboxes, or
            // while it answers, or making it secluded, while it's in a group chat:
            // the list as the instance has it again.
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                self.dirty.insert(List::Agents);
            }
        } else if id.starts_with("app.new_agent") {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                self.make_failed = true;
            } else {
                self.made_agent = f
                    .pointer("/value/agent/id")
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
        } else if let Some(e) = f.get("error") {
            // A form with fields that aren't right says so under them (`view.invalid`).
            if s(e, "code") != "invalid" {
                self.notices.push(s(e, "message"));
            }
        }
    }

    fn data(&mut self, f: &Value) {
        let Some(what) = f
            .get("what")
            .and_then(Value::as_str)
            .and_then(List::from_name)
        else {
            return;
        };
        let items: Vec<Value> = f
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        match what {
            List::Sidebar => self.take_sidebar(&items),
            // Offline, from the cache, until device.list says when each was last on.
            List::Devices => {
                self.devices = items
                    .iter()
                    .map(|d| DeviceRow {
                        id: s(d, "id"),
                        name: s(d, "name"),
                        kind: s(d, "kind"),
                        ..Default::default()
                    })
                    .collect();
            }
            List::Agents => {
                self.chip_key = None;
                self.agents = items
                    .iter()
                    .map(|a| Agent {
                        id: s(a, "id"),
                        name: s(a, "name"),
                        color: s(a, "color"),
                        shape: s(a, "shape"),
                        drawing: drawing_of(a),
                        picture: s(a, "picture"),
                        picture_path: self.files.get(&s(a, "picture")).cloned(),
                        permission: s(a, "permission"),
                        busy: s(a, "busy"),
                        workers: a.get("workers").and_then(Value::as_i64),
                        worker_budget: a.get("worker_budget").and_then(Budget::of),
                        suggest: a.get("suggest").and_then(Value::as_bool),
                        program: s(a, "acp_agent"),
                        backup: s(a, "backup"),
                        defaulted: self.defaults.picks(&s(a, "acp_agent")),
                        default_mode: self.defaults.permission.clone(),
                        instructions: s(a, "instructions"),
                        for_line: s(a, "for"),
                        mcp: a
                            .get("mcp")
                            .and_then(Value::as_array)
                            .map(|ns| {
                                ns.iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default(),
                        options: config_options(a),
                        config: config_values(a),
                        pinned: a.get("pinned").and_then(Value::as_i64),
                        order: a.get("order").and_then(Value::as_i64),
                        group: a.get("group").and_then(Value::as_str).map(str::to_string),
                        hidden: a.get("hidden").is_some_and(|h| !h.is_null()),
                        muted: a.get("muted").is_some_and(|m| !m.is_null()),
                        code_mode: a.get("code_mode").and_then(Value::as_bool).unwrap_or(true),
                        isolated: a.get("isolated").and_then(Value::as_bool).unwrap_or(false),
                        private: a.get("private").and_then(Value::as_bool).unwrap_or(false),
                        network: a.get("network").and_then(Value::as_array).map(|hs| {
                            hs.iter()
                                .filter_map(Value::as_str)
                                .map(str::to_string)
                                .collect()
                        }),
                        computer: a.get("computer").and_then(Value::as_bool) != Some(false),
                        computer_system: s(a, "computer_system"),
                        folders: a
                            .get("folders")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect(),
                    })
                    .collect::<Vec<_>>()
                    .into();
                let agents = Rc::<Vec<Agent>>::make_mut(&mut self.agents);
                self.legacy_looks.apply(agents);
                sort_agents(agents);
                if let Some(made) = self.made_agent.take() {
                    if self.agent(&made).is_some() {
                        self.select(Some(made));
                    } else {
                        self.made_agent = Some(made);
                    }
                }
                if self
                    .selected
                    .as_ref()
                    .is_none_or(|id| self.agent(id).is_none())
                {
                    let first = self
                        .agents
                        .iter()
                        .find(|a| !a.hidden)
                        .or(self.agents.first())
                        .map(|a| a.id.clone());
                    self.select(first);
                }
            }
            List::Conversations => {
                let before = self.conversation();
                self.conversations_known = true;
                self.conversation_last = items
                    .iter()
                    .map(|c| {
                        (
                            s(c, "id"),
                            c.get("last").and_then(Value::as_i64).unwrap_or(0),
                        )
                    })
                    .collect();
                self.contexts = items
                    .iter()
                    .filter_map(|c| Some((s(c, "id"), ContextFill::of(c.get("context")?)?)))
                    .collect();
                self.suggestions = items
                    .iter()
                    .map(|c| (s(c, "id"), s(c, "suggestion")))
                    .filter(|(_, words)| !words.trim().is_empty())
                    .collect();
                self.newest = items
                    .iter()
                    .filter_map(|c| Some((s(c, "id"), Newest::of(c.get("newest")?)?)))
                    .collect();
                self.conversations = items
                    .iter()
                    .map(|c| Conversation {
                        id: s(c, "id"),
                        agent: s(c, "agent"),
                        task: c.get("task").and_then(Value::as_str).map(String::from),
                        side: c.get("side").and_then(Value::as_bool).unwrap_or(false),
                        branch_of: c.get("branch_of").and_then(Value::as_str).map(String::from),
                        branch_at: c.get("branch_at").and_then(Value::as_str).map(String::from),
                        routine: c.get("routine").and_then(Value::as_str).map(String::from),
                        program: c.get("program").and_then(Value::as_str).map(String::from),
                        asked_by: c.get("asked_by").and_then(Value::as_str).map(String::from),
                        main: c.get("main").and_then(Value::as_bool).unwrap_or(false),
                        made_by: c.get("made_by").and_then(Value::as_str).map(String::from),
                        model_now: model_fallback::model_now_of(c.get("model_now")),
                        title: s(c, "title"),
                    })
                    .collect();
                self.take_rooms(&items);
                self.take_reads(&items);
                if self.conversation() != before {
                    self.dirty.insert(List::Messages);
                }
            }
            List::Runs => {
                let runs: Vec<Run> = items
                    .iter()
                    .map(|r| Run {
                        id: s(r, "run"),
                        conversation: s(r, "conversation"),
                        agent: s(r, "agent"),
                        message: s(r, "message"),
                        // A routine's run, an agent looking back over its chat, or a
                        // worker's turn, which "Working on N things" shows instead.
                        quiet: !s(r, "routine").is_empty()
                            || !s(r, "worker").is_empty()
                            || r.get("quiet").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect();
                self.routed_live = items
                    .iter()
                    .filter_map(|r| Some((s(r, "message"), Routed::of(r)?)))
                    .collect();
                // A run new here may have started calls already: the calls asked for with
                // the runs before it, in the same burst as its run.started, left them out,
                // and a call that waits on an approval sends nothing more to ask again.
                if runs.iter().any(|r| !self.runs.iter().any(|o| o.id == r.id)) {
                    self.dirty.insert(List::Tools);
                }
                self.runs = runs;
                self.step_since
                    .retain(|m, _| self.runs.iter().any(|r| !r.quiet && r.message == *m));
                self.synced_step_since
                    .retain(|m, _| self.runs.iter().any(|r| !r.quiet && r.message == *m));
                self.sync_step_times(false);
            }
            List::Tools => {
                let waiting: HashSet<&str> =
                    self.approvals.iter().map(|a| a.call.as_str()).collect();
                let list: Vec<Tool> = items
                    .iter()
                    .map(|t| Tool {
                        awaiting_approval: t["call"]
                            .as_str()
                            .is_some_and(|id| waiting.contains(id)),
                        call: s(t, "call"),
                        run: s(t, "run"),
                        title: s(t, "title"),
                        status: t.get("status").and_then(Value::as_str).map(str::to_string),
                        block: t.get("block").and_then(Value::as_u64).map(|b| b as usize),
                        parent: t.get("parent").and_then(Value::as_str).map(str::to_string),
                        name: s(t, "name"),
                        doing: s(t, "doing"),
                        did: s(t, "did"),
                        said: t.get("said").and_then(Value::as_bool).unwrap_or(false),
                        icon: s(t, "icon"),
                        asked: t.get("asked").and_then(Asked::of),
                    })
                    .collect();
                // A tool call in another chat asks again too: the chat keeps what it
                // drew from when nothing it shows changed.
                if self.tools.list != list {
                    self.tools = Rc::new(Tools::new(list));
                }
                self.sync_step_times(true);
            }
            List::Approvals => {
                let previous = std::mem::take(&mut self.approvals);
                self.approvals = items
                    .iter()
                    .map(|a| Approval {
                        call: s(a, "call"),
                        run: s(a, "run"),
                        requester: None,
                        kind: s(a, "tool"),
                        title: s(a, "title"),
                        shown: Shown::of(a),
                        can_always: a
                            .get("can_always")
                            .and_then(Value::as_bool)
                            .unwrap_or(false),
                        risky: a.get("risky") == Some(&Value::Bool(true)),
                        answered: None,
                        secret: vault::FirstUse::of(a),
                        yes: a.get("yes").and_then(Value::as_str).map(String::from),
                        no: a.get("no").and_then(Value::as_str).map(String::from),
                        worker: a
                            .get("worker")
                            .filter(|w| w.is_object())
                            .map(|w| (s(w, "job"), s(w, "lead")))
                            // A view's tool call shows in the view's chat, under its title.
                            .or_else(|| {
                                a.get("view")
                                    .filter(|v| v.is_object())
                                    .map(|v| (s(v, "title"), s(v, "conversation")))
                            }),
                    })
                    .collect();
                // An answer given here is for a question that's still open.
                let open: HashSet<&str> = self.approvals.iter().map(|a| a.call.as_str()).collect();
                // Tool and approval snapshots arrive separately, in either order.
                // Touch only the affected rows, not every tool in the history.
                for a in previous.iter().chain(&self.approvals) {
                    if let Some(&i) = self.tools.by_call.get(&a.call) {
                        let waiting = open.contains(a.call.as_str());
                        if self.tools.list[i].awaiting_approval != waiting {
                            Rc::make_mut(&mut self.tools).list[i].awaiting_approval = waiting;
                        }
                    }
                }
                self.answering
                    .retain(|call, _| open.contains(call.as_str()));
            }
            List::Outbox => {
                self.queued = items.iter().map(Queued::of).collect();
                self.place_queued();
            }
            List::Messages => {
                // A page asked for before the chat changed is another conversation's.
                let current = self.conversation();
                if let Some(of) = f
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| id.strip_prefix("app.messages:"))
                {
                    if current.as_deref() != Some(of) {
                        return;
                    }
                }
                self.messages_for = current;
                self.more_messages = f.get("more").and_then(Value::as_bool).unwrap_or(false);
                // The page asked for is here when it's as long as asked, or the chat has
                // no more. A shorter one with more is an earlier ask's, or the core's
                // while it fetches older ones from the instance, and `core.filled` reads
                // the chat again once they're in.
                if !self.more_messages || items.len() >= MESSAGES_PAGE + self.messages_more {
                    self.reaching = false;
                }
                let messages: Vec<Message> = items
                    .iter()
                    .filter(|m| !routine_prompt(m))
                    .map(|m| self.message_of(m))
                    .collect();
                self.messages = messages;
                self.place_queued();
                // The tool calls these messages name.
                self.dirty.insert(List::Tools);
                // A sign-in card for a server not known to be signed in: whether it is
                // since, as on another device.
                let unsigned = self.messages.iter().flat_map(|m| &m.blocks).any(|b| {
                    matches!(&b.card, Some(Card { body: CardBody::SignIn { server, .. }, .. })
                        if self.mcp_signed_as(server).is_none())
                });
                if unsigned {
                    self.mcp_stale = true;
                }
            }
        }
    }

    /// The queued messages for the shown chat go after its stored ones.
    fn place_queued(&mut self) {
        self.messages.retain(|m| !m.queued);
        let conversation = self.conversation();
        let agent = self.selected.clone();
        for q in &self.queued {
            let here = match &q.conversation {
                Some(c) => Some(c) == conversation.as_ref(),
                None => q.agent.is_some() && q.agent == agent,
            };
            if here {
                let mut blocks: Vec<Block> = q.files.iter().cloned().map(Block::file).collect();
                blocks.push(Block::text("text", q.text.clone()));
                self.messages.push(Message {
                    id: q.cid.clone(),
                    role: "person".into(),
                    at: i64::MAX,
                    blocks,
                    live: false,
                    queued: true,
                    came: Came::Before,
                    from_agent: None,
                    routed: None,
                    routine: String::new(),
                    routine_name: String::new(),
                    deleted: false,
                    mentions: Vec::new(),
                    sources: Vec::new(),
                    learned: Vec::new(),
                    answers: false,
                    via: None,
                    sent_to: None,
                    outside: None,
                    links: HashMap::new(),
                    cards: Default::default(),
                    threads: Default::default(),
                    status: String::new(),
                    pinned: false,
                    reactions: Vec::new(),
                    reply: q.reply.clone(),
                });
            }
        }
    }

    /// The selected chat's messages, with the replies still being written at the end.
    pub fn shown(&self) -> Vec<Message> {
        // A finished reply with nothing in it, such as a turn that only changed a
        // setting, would be the agent's name and time over nothing: it's left out. So is
        // a person's answer to a card or a view, which shows on that card (docs/agents-that-do-things.md, "An
        // answer stays on its card").
        let mut out: Vec<Message> = self
            .messages
            .iter()
            .filter(|m| !m.is_empty_reply() && !m.answers)
            .cloned()
            .collect();
        // A routine's post says which routine it's from, by the name it has now, or else
        // the one it had when posted. In the routine's own thread, the strip over the
        // chat says so already.
        let thread_of = self.branch_open().and_then(|c| c.routine.clone());
        for m in out.iter_mut().filter(|m| !m.routine.is_empty()) {
            if thread_of.as_deref() == Some(m.routine.as_str()) {
                m.routine.clear();
            } else if let Some(r) = self.routines.iter().find(|r| r.id == m.routine) {
                m.routine_name = r.name.clone();
            }
        }
        self.line_cards(&mut out);
        self.routine_off_cards(&mut out);
        self.routine_cards(&mut out);
        self.fallback_cards(&mut out);
        self.failed_cards(&mut out);
        self.member_backup_cards(&mut out);
        self.draft_cards(&mut out);
        self.bug_cards(&mut out);
        let conversation = self.conversation();
        for r in &self.runs {
            // A routine's quiet run shows only what its agent posts, which comes as messages.
            if r.quiet || Some(&r.conversation) != conversation.as_ref() {
                continue;
            }
            if out.iter().any(|m| m.id == r.message) {
                continue;
            }
            let mut blocks = self.live.get(&r.message).cloned().unwrap_or_default();
            place_tools(&mut blocks, self.tools.iter().filter(|t| t.run == r.id));
            out.push(Message {
                id: r.message.clone(),
                role: "agent".into(),
                at: i64::MAX,
                blocks,
                live: true,
                queued: false,
                came: Came::Before,
                from_agent: None,
                routed: self.routed_live.get(&r.message).cloned(),
                routine: String::new(),
                routine_name: String::new(),
                deleted: false,
                mentions: Vec::new(),
                sources: Vec::new(),
                learned: Vec::new(),
                answers: false,
                via: None,
                sent_to: None,
                outside: None,
                links: HashMap::new(),
                cards: Default::default(),
                threads: Default::default(),
                status: String::new(),
                pinned: false,
                reactions: Vec::new(),
                reply: None,
            });
        }
        // A live view being updated says so (`live_views`).
        self.place_updating(&mut out);
        // An ask card, in a finished reply or one still being written.
        self.vault_cards(&mut out);
        // An access card, which its reply waits on as it's written.
        self.access_cards(&mut out);
        // A sign-in card says Signed in once the person has, and only waits quietly once
        // the chat has gone on past its reply; a choices card shows the answer it keeps,
        // one on its way, or, from an instance before cards kept them, the message
        // after it.
        let last = out.len().saturating_sub(1);
        for i in 0..out.len() {
            if !out[i].blocks.iter().any(|b| b.card.is_some()) {
                continue;
            }
            let sent: Option<String> = out[i]
                .blocks
                .iter()
                .any(|b| {
                    matches!(
                        b.card.as_ref().map(|c| &c.body),
                        Some(CardBody::Choices { answered: None, .. })
                    )
                })
                .then(|| {
                    out.get(i + 1).filter(|n| n.role == "person").map(|n| {
                        n.blocks
                            .iter()
                            .filter(|b| b.kind == "text")
                            .map(|b| b.text.trim())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                })
                .flatten();
            let m = &mut out[i];
            let reply = m.id.clone();
            for b in m.blocks.iter_mut() {
                let card_id = b.card.as_ref().map(|c| c.id.clone()).unwrap_or_default();
                match b.card.as_mut().map(|c| &mut c.body) {
                    Some(CardBody::SignIn {
                        server,
                        signed,
                        signing,
                        passed,
                        page,
                        ..
                    }) => {
                        *signed = self.mcp_signed_as(server);
                        *signing = self.mcp_signing.contains(server.as_str());
                        *page = self.sign_in_trouble(server);
                        *passed = i < last;
                    }
                    Some(CardBody::Choices {
                        message,
                        options,
                        chosen,
                        own,
                        answered,
                        sending,
                    }) => {
                        *message = reply.clone();
                        if answered.is_some() {
                            continue;
                        }
                        let going = self
                            .answers_going
                            .values()
                            .find(|a| a.message == reply && a.card == card_id);
                        if let Some(a) = going {
                            let text = a.text.trim();
                            *chosen = options.iter().position(|o| o.trim() == text);
                            *own = chosen.is_none().then(|| text.to_string());
                            *sending = true;
                        } else {
                            *chosen = sent
                                .as_deref()
                                .and_then(|t| options.iter().position(|o| o.trim() == t));
                        }
                    }
                    // A form keeps what's picked on it, and says while its answers are
                    // on the way, or what the instance said to them.
                    Some(CardBody::Form {
                        message,
                        picks,
                        sending,
                        error,
                        ..
                    }) => {
                        let key = format!("{reply}/{card_id}");
                        *message = reply.clone();
                        for (k, pick) in picks.iter_mut().enumerate() {
                            if let Some(v) = self.form_picks.get(&format!("{key}/{k}")) {
                                *pick = v.clone();
                            }
                        }
                        *sending = self.form_sending.values().any(|v| *v == key);
                        *error = self.form_errors.get(&key).cloned().unwrap_or_default();
                    }
                    // A voice card's Add goes with the reply it's in, and a model's card
                    // shows its download as this computer has it.
                    Some(CardBody::VoiceSetup(c)) => {
                        c.message = reply.clone();
                        if let Some(t) = self.voice.tile(c.kind, &c.tile.id) {
                            if t.model.is_some() {
                                c.tile.model = t.model.clone();
                                c.tile.have = t.have;
                            }
                        }
                    }
                    Some(body @ (CardBody::ShopInstall(_) | CardBody::ShopPublish(_))) => {
                        self.shop_card_seen(&reply, &card_id, body);
                    }
                    // A spool card's Sign in goes with the reply it's in.
                    Some(CardBody::SpoolConnect {
                        message,
                        sending,
                        error,
                        picked,
                        manual,
                        typing,
                        menu,
                        apps,
                        more_apps,
                        tidying,
                        page,
                        server,
                        ..
                    }) => {
                        *message = reply.clone();
                        (*sending, *error) = self.spool_sending(&card_id);
                        (*picked, *typing) = self.spool_pick(&card_id, picked, *manual);
                        *menu = self.spool_menu_open(&card_id);
                        self.spool_apps_seen(&card_id, apps);
                        *more_apps = self.spool_more_apps_open(&card_id);
                        *tidying = self.spool_tidying(&card_id);
                        *page = self.sign_in_trouble(server);
                    }
                    // A proposed server's card left waiting for a sign-in says Signed in
                    // once the person has, too.
                    Some(CardBody::McpAdd {
                        server,
                        signed,
                        signing,
                        page,
                        ..
                    }) => {
                        *signed = self.mcp_signed_as(server).is_some();
                        *signing = self.mcp_signing.contains(server.as_str());
                        *page = self.sign_in_trouble(server);
                    }
                    // A secret card keeps what the person unticked, and says while its
                    // answer is on the way, or what the instance said to it.
                    Some(CardBody::SecretAsk {
                        call,
                        fields,
                        sending,
                        error,
                        ..
                    }) => {
                        for (k, f) in fields.iter_mut().enumerate() {
                            f.keep = !f.save.is_empty()
                                && !self.secret_unkept.contains(&format!("{call}/{k}"));
                        }
                        *sending = self.secret_sending.contains(call.as_str());
                        *error = self
                            .secret_errors
                            .get(call.as_str())
                            .cloned()
                            .unwrap_or_default();
                    }
                    _ => {}
                }
            }
        }
        // How each came, for the arrival animation: one still being
        // written, waiting to go, or come since the chat opened, while it's open; one
        // from the "3 new" line on, unread.
        let unread: HashSet<&str> = self
            .new_line
            .as_ref()
            .and_then(|(first, _)| self.messages.iter().position(|m| &m.id == first))
            .map(|from| {
                self.messages[from..]
                    .iter()
                    .map(|m| m.id.as_str())
                    .collect()
            })
            .unwrap_or_default();
        for m in &mut out {
            m.came = if m.live || m.queued || self.came_live.contains(&m.id) {
                Came::Live
            } else if unread.contains(m.id.as_str()) {
                Came::Unread
            } else {
                Came::Before
            };
        }
        out
    }

    /// Only the active streaming reply messages for the open conversation, without
    /// cloning or re-processing finished messages. Used by the O(1) delta fast path.
    pub fn live_messages(&self) -> Vec<Message> {
        let mut out = Vec::new();
        let conversation = self.conversation();
        for r in &self.runs {
            if r.quiet || Some(&r.conversation) != conversation.as_ref() {
                continue;
            }
            if self.messages.iter().any(|m| m.id == r.message) {
                continue;
            }
            let mut blocks = self.live.get(&r.message).cloned().unwrap_or_default();
            place_tools(&mut blocks, self.tools.iter().filter(|t| t.run == r.id));
            out.push(Message {
                id: r.message.clone(),
                role: "agent".into(),
                at: i64::MAX,
                blocks,
                live: true,
                queued: false,
                came: Came::Live,
                from_agent: None,
                routed: self.routed_live.get(&r.message).cloned(),
                routine: String::new(),
                routine_name: String::new(),
                deleted: false,
                mentions: Vec::new(),
                sources: Vec::new(),
                learned: Vec::new(),
                answers: false,
                via: None,
                sent_to: None,
                outside: None,
                links: HashMap::new(),
                cards: Default::default(),
                threads: Default::default(),
                status: String::new(),
                pinned: false,
                reactions: Vec::new(),
                reply: None,
            });
        }
        if !out.is_empty() {
            self.place_updating(&mut out);
            self.vault_cards(&mut out);
            self.access_cards(&mut out);
        }
        out
    }

    /// The questions waiting in the shown chat, each with the answer given here while
    /// the instance hasn't taken it yet.
    pub fn shown_approvals(&self) -> Vec<Approval> {
        let conversation = self.conversation();
        self.approvals
            .iter()
            .filter(|a| {
                // A worker's question shows in its lead's chat.
                if let Some((_, lead)) = &a.worker {
                    return Some(lead) == conversation.as_ref();
                }
                self.runs
                    .iter()
                    .any(|r| r.id == a.run && Some(&r.conversation) == conversation.as_ref())
            })
            .map(|a| Approval {
                requester: self
                    .runs
                    .iter()
                    .find(|r| r.id == a.run)
                    .and_then(|r| self.agent(&r.agent))
                    .map(|agent| agent.name.clone()),
                answered: self.answering.get(&a.call).copied(),
                ..a.clone()
            })
            .collect()
    }

    /// The person answered a question here: its card says so until the instance has it.
    pub fn answer(&mut self, call: &str, allow: bool, always: bool) -> Value {
        self.answering.insert(call.to_string(), (allow, always));
        approve(call, allow, always)
    }

    /// Allow on question `call` pressed down. A risky one starts being held; any other
    /// is answered at once, as a click.
    pub fn press_allow(&mut self, call: &str, now: Instant) -> Option<Value> {
        let risky = self.approvals.iter().any(|a| a.call == call && a.risky);
        if !risky {
            return Some(self.answer(call, true, false));
        }
        self.hold = Some(Hold {
            call: call.to_string(),
            since: now,
        });
        self.hold_hint = None;
        None
    }

    /// Allow let go, or the pointer gone off it: held long enough, the question is
    /// allowed; let go sooner, its card says to hold.
    pub fn release_allow(&mut self, now: Instant) -> Option<Value> {
        let hold = self.hold.take()?;
        if hold.done(now) {
            return Some(self.answer(&hold.call, true, false));
        }
        self.hold_hint = Some((hold.call, now));
        None
    }

    /// Allow held for long enough while it's still down: the question is allowed then,
    /// without waiting for the pointer to let go.
    pub fn hold_tick(&mut self, now: Instant) -> Option<Value> {
        if !self.hold.as_ref().is_some_and(|h| h.done(now)) {
            return None;
        }
        self.release_allow(now)
    }

    /// The Allow held now, and how far along it is; and the question a plain click
    /// just said to hold for.
    pub fn hold_shown(&self, now: Instant) -> (Option<(String, f32)>, Option<String>) {
        let held = self
            .hold
            .as_ref()
            .map(|h| (h.call.clone(), h.progress(now)));
        let hint = self
            .hold_hint
            .as_ref()
            .filter(|(_, at)| now.saturating_duration_since(*at) < HOLD_HINT)
            .map(|(call, _)| call.clone());
        (held, hint)
    }

    /// Whether Allow is held down now.
    pub fn is_held(&self) -> bool {
        self.hold.is_some()
    }

    /// Whether anything about holding still moves: a hold, or a hint that hasn't gone.
    pub fn holding(&self, now: Instant) -> bool {
        let (held, hint) = self.hold_shown(now);
        held.is_some() || hint.is_some()
    }

    /// Picks `value` on field `field` of the form `card` in reply `message`: an option of
    /// a choice, or a toggle on or off.
    pub fn pick_form(&mut self, message: &str, card: &str, field: usize, value: Value) {
        self.form_picks
            .insert(format!("{message}/{card}/{field}"), value);
        self.form_errors.remove(&format!("{message}/{card}"));
    }

    /// Send on the form `card` in reply `message`, with what's typed in its text and
    /// number fields: its answers go as the person's next message. None, saying which on
    /// the card, while a required field has nothing in it.
    pub fn send_form(&mut self, message: &str, card: &str, typed: &[String]) -> Option<Value> {
        let key = format!("{message}/{card}");
        let fields = self
            .messages
            .iter()
            .find(|m| m.id == message)
            .and_then(|m| {
                m.blocks.iter().find_map(|b| match b.card.as_ref() {
                    Some(Card {
                        id,
                        body: CardBody::Form { fields, .. },
                        ..
                    }) if id == card => Some(fields.clone()),
                    _ => None,
                })
            })?;
        let picks: Vec<Value> = fields
            .iter()
            .enumerate()
            .map(|(k, f)| {
                self.form_picks
                    .get(&format!("{key}/{k}"))
                    .cloned()
                    .unwrap_or_else(|| f.value.clone())
            })
            .collect();
        let answers = match form_answers(&fields, typed, &picks) {
            Ok(a) => a,
            Err(label) => {
                self.form_errors
                    .insert(key, format!("{label} needs an answer."));
                return None;
            }
        };
        let agent = self.selected.clone()?;
        let cid = self.id("m_form");
        let mut frame = self.send_frame(agent, "");
        frame["cid"] = json!(cid);
        frame["form"] = json!({"message": message, "card": card, "answers": answers});
        self.form_errors.remove(&key);
        self.form_sending.insert(cid, key);
        Some(frame)
    }

    /// What an agent's thread shows now.
    pub fn mood(&self, agent: &str) -> Mood {
        // A question waits for the person whoever's run asked, a routine's quiet one too.
        if self
            .runs
            .iter()
            .any(|r| r.agent == agent && self.approvals.iter().any(|a| a.run == r.id))
        {
            return Mood::Waiting;
        }
        // Otherwise a routine's quiet run isn't shown as working.
        let mut has_active = false;
        for r in &self.runs {
            if r.agent != agent || r.quiet {
                continue;
            }
            has_active = true;
            if self
                .tools
                .iter()
                .any(|t| t.run == r.id && t.status.is_none())
            {
                return Mood::Tool;
            }
        }
        if has_active {
            let writing = self
                .last_delta
                .get(agent)
                .is_some_and(|at| at.elapsed() < Duration::from_millis(700));
            return if writing {
                Mood::Writing
            } else {
                Mood::Thinking
            };
        }
        if self
            .failed
            .get(agent)
            .is_some_and(|at| at.elapsed() < Duration::from_secs(600))
        {
            return Mood::Failed;
        }
        Mood::Idle
    }

    /// When the agent last finished a run, for the thread's one-time snap.
    pub fn finished_at(&self, agent: &str) -> Option<Instant> {
        self.finished.get(agent).copied()
    }

    /// The newest message of `agent`'s chat on one line, for the sidebar under its name
    /// while it isn't doing anything: an agent's words as they are, the person's after
    /// "You: ", and another agent's after its name. None before anything's said.
    pub fn said(&self, agent: &Agent) -> Option<String> {
        let n = self.newest.get(&self.chat_of(&agent.id)?)?;
        if !n.person {
            return Some(n.text.clone());
        }
        let by = n
            .from
            .as_deref()
            .and_then(|f| self.agent(f))
            .map_or_else(|| "You".to_string(), |a| a.name.clone());
        Some(format!("{by}: {}", n.text))
    }

    /// The newest text of an agent's chat, for the sidebar.
    pub fn preview(&self, agent: &Agent) -> String {
        // A question from any of its runs, a routine's quiet one too.
        if let Some(a) = self.approvals.iter().find(|a| {
            self.runs
                .iter()
                .any(|r| r.agent == agent.id && r.id == a.run)
        }) {
            return format!("Wants to {}", mid_sentence(&a.title));
        }
        let Some(r) = self.runs.iter().find(|r| r.agent == agent.id && !r.quiet) else {
            return match self.mood(&agent.id) {
                Mood::Failed => "Couldn't finish".into(),
                _ => String::new(),
            };
        };
        if let Some(t) = self
            .tools
            .iter()
            .rev()
            .find(|t| t.run == r.id && t.status.is_none())
        {
            // In plain words where the instance gave them.
            return if t.doing.is_empty() {
                t.title.clone()
            } else {
                t.doing.clone()
            };
        }
        "Thinking".into()
    }

    // --- What the app sends ---

    /// The next message, with the attachments that are up. None while one is still going
    /// up, or with nothing to send.
    pub fn send(&mut self, text: &str) -> Option<Value> {
        let agent = self.selected.clone()?;
        let text = text.trim();
        if self.uploading() {
            return None;
        }
        let refs: Vec<FileRef> = self
            .attachments
            .iter()
            .filter_map(|a| a.file.clone())
            .collect();
        let files: Vec<String> = refs.iter().map(|f| f.file.clone()).collect();
        if text.is_empty() && files.is_empty() {
            return None;
        }
        self.attachments.clear();
        self.dropped.clear();
        // So the message shows its files while it waits to be sent, not just how many.
        for f in refs {
            self.sent_files.insert(f.file.clone(), f);
        }
        // Words typed while a choices card waits answer it, in the person's own words; a
        // message with files, or one replying to something, is a message of its own.
        let answers = if files.is_empty() && self.replying().is_none() {
            self.choices_waiting()
        } else {
            None
        };
        let mut frame = self.send_frame(agent, text);
        if !files.is_empty() {
            frame["files"] = json!(files);
        }
        if let Some(answer) = answers {
            self.answer_with(&mut frame, answer, true);
        }
        if let Some(r) = self.replying() {
            let mut reply = json!({"message": r.message});
            if r.part {
                reply["quote"] = json!(r.text);
            }
            if r.ask {
                reply["ask"] = json!(true);
            }
            frame["reply"] = reply;
        }
        self.replying = None;
        Some(frame)
    }

    // --- Replying to a message (docs/chat.md, "Replying to a message") ---

    /// Starts a reply to the chat's message `message`: to a part of it, `quote`, when
    /// one was selected, asking about it with `ask`. False for one that can't be
    /// replied to, still written or waiting to go.
    pub fn reply_to(&mut self, message: &str, quote: Option<&str>, ask: bool) -> bool {
        let agent = self.selected.clone().unwrap_or_default();
        let Some(m) = self
            .messages
            .iter()
            .find(|m| m.id == message && !m.live && !m.queued)
        else {
            return false;
        };
        self.replying = Some(ReplyTo::to(m, &agent, quote, ask));
        true
    }

    /// Starts a reply to the chat's newest message, as ↑ in an empty composer does.
    pub fn reply_to_last(&mut self) -> bool {
        let Some(id) = self
            .shown()
            .iter()
            .rev()
            .find(|m| !m.live && !m.queued)
            .map(|m| m.id.clone())
        else {
            return false;
        };
        self.reply_to(&id, None, false)
    }

    /// What the message being written replies to, while it's in the chat on screen.
    pub fn replying(&self) -> Option<&ReplyTo> {
        let r = self.replying.as_ref()?;
        self.messages.iter().any(|m| m.id == r.message).then_some(r)
    }

    /// Stops replying: the message goes as one of its own. Gives whether it was a reply.
    pub fn cancel_reply(&mut self) -> bool {
        self.replying.take().is_some()
    }

    /// Asks for the next page of the chat's older messages, as the person scrolls up to
    /// them or a quote jumps to one further back. True while a page is on its way, the
    /// one asked for now or one asked for already; false when the chat has no more.
    pub fn load_further_back(&mut self) -> bool {
        if self.reaching {
            return true;
        }
        if !self.more_messages || self.messages_more >= MESSAGES_FURTHEST {
            return false;
        }
        self.messages_more += MESSAGES_PAGE;
        self.reaching = true;
        self.dirty.insert(List::Messages);
        true
    }

    /// A chat just opened shows its newest page, with nothing on its way.
    fn first_page(&mut self) {
        self.more_messages = false;
        self.messages_more = 0;
        self.reaching = false;
        self.came_live.clear();
    }

    /// Whether older messages asked for with `load_further_back` are still to come.
    pub fn reaching_back(&self) -> bool {
        self.reaching
    }

    /// An answer the person picked on an agent's choices card, or a reply action in a
    /// view (`answer`: the reply's `message`, and its `card`, or its `view` and the
    /// `node` pressed). It goes as the person's answer, which the card keeps (docs/agents-that-do-things.md,
    /// "An answer stays on its card"), without what waits attached in the composer.
    pub fn send_choice(&mut self, text: &str, answer: Value) -> Option<Value> {
        let agent = self.selected.clone()?;
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let mut frame = self.send_frame(agent, text);
        self.answer_with(&mut frame, answer, false);
        Some(frame)
    }

    /// A send that answers a card or a view: it says which, and the card shows it while
    /// it's on its way.
    fn answer_with(&mut self, frame: &mut Value, answer: Value, typed: bool) {
        if !answer.is_object() {
            return;
        }
        let cid = self.id("m_answer");
        frame["cid"] = json!(cid);
        frame["answer"] = answer;
        if let Some(mut a) = Answering::of(frame) {
            a.typed = typed;
            self.answers_going.insert(cid, a);
        }
    }

    /// The choices card of the chat's newest message, while it waits for an answer:
    /// words typed then answer it, in the person's own words (`send`).
    fn choices_waiting(&self) -> Option<Value> {
        let shown = self.shown();
        let newest = shown.iter().rev().find(|m| !m.queued && m.role != "loom")?;
        if !newest.takes_answers(true) {
            return None;
        }
        newest.blocks.iter().find_map(|b| {
            let card = b.card.as_ref()?;
            (matches!(card.body, CardBody::Choices { .. }) && !card.body.choice_answered())
                .then(|| json!({"message": newest.id, "card": card.id}))
        })
    }

    fn send_frame(&self, agent: String, text: &str) -> Value {
        let chat = self.chat_of(&agent);
        let mut frame = json!({"t": "send", "agent": agent, "text": text});
        // Into the conversation the chat shows: the task's, the branch's or the thread's
        // when it shows one, and the agent's chat otherwise, which the core finds (and
        // makes) while the app has none. Into a group chat, the instance picks who answers.
        if let Some(room) = &self.open_room {
            frame["conversation"] = json!(room);
            if let Some(o) = frame.as_object_mut() {
                o.remove("agent");
            }
        } else if let Some(task) = self.task_open() {
            frame["conversation"] = json!(task.conversation);
        } else if let Some(branch) = &self.open_branch {
            frame["conversation"] = json!(branch);
        } else if let Some(chat) = chat {
            frame["conversation"] = json!(chat);
        }
        frame
    }

    /// Starts sending a file for the next message.
    pub fn attach(&mut self, path: &str) -> Value {
        let id = self.id("app.up");
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string());
        self.attachments.push(Attachment {
            id: id.clone(),
            name,
            path: path.to_string(),
            file: None,
            error: None,
        });
        json!({"t": "file.upload", "id": id, "path": path})
    }

    /// Keeps the files for the next message in step with their pieces in the composer,
    /// `shown` (the attachments' ids, in the order they're written): a file whose piece
    /// was taken out is dropped, and comes back when an undo puts it back. Gives whether
    /// anything changed.
    pub fn sync_attachments(&mut self, shown: &[String]) -> bool {
        let had: Vec<String> = self.attachments.iter().map(|a| a.id.clone()).collect();
        let mut all = std::mem::take(&mut self.attachments);
        all.append(&mut self.dropped);
        let (mut kept, dropped): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|a| shown.contains(&a.id));
        kept.sort_by_key(|a| shown.iter().position(|id| id == &a.id));
        self.attachments = kept;
        self.dropped = dropped;
        had.len() != self.attachments.len()
            || had.iter().zip(&self.attachments).any(|(id, a)| id != &a.id)
    }

    /// Looks up a link pasted in the composer (`link.preview`), unless it has been.
    pub fn preview_link(&mut self, url: &str) -> Option<Value> {
        if matches!(
            self.link_previews.get(url),
            Some(Preview::Loading | Preview::Ready(_))
        ) {
            return None;
        }
        self.link_previews.insert(url.to_string(), Preview::Loading);
        let id = format!("app.preview:{url}#{}", self.next_id);
        self.next_id += 1;
        Some(json!({"t": "cmd", "id": id, "name": "link.preview", "args": {"url": url}}))
    }

    /// Whether an attachment is still going up.
    pub fn uploading(&self) -> bool {
        self.attachments
            .iter()
            .any(|a| a.file.is_none() && a.error.is_none())
    }

    /// The blocks of the shown chat, in order, as `shown` has them but without copying
    /// any: its stored messages, then what its runs are streaming.
    fn shown_blocks(&self) -> Vec<&Block> {
        let conversation = self.conversation();
        let mut out: Vec<&Block> = self
            .messages
            .iter()
            .filter(|m| !m.is_empty_reply())
            .flat_map(|m| m.blocks.iter())
            .collect();
        for r in &self.runs {
            if r.quiet
                || Some(&r.conversation) != conversation.as_ref()
                || self.messages.iter().any(|m| m.id == r.message)
            {
                continue;
            }
            if let Some(blocks) = self.live.get(&r.message) {
                out.extend(blocks.iter());
            }
        }
        out
    }

    /// What a view's script copied from a press on this device (protocol.md, "Views"):
    /// words go on the clipboard at once, and a picture once its file is here.
    fn view_copy(&mut self, f: &Value, said: bool) {
        if let Some(text) = f.get("text").and_then(Value::as_str) {
            self.to_copy.push(Copied::Text(text.to_string()));
            return;
        }
        let sha = s(f, "file");
        if sha.is_empty() {
            return;
        }
        if let Some(path) = self.files.get(&sha) {
            self.to_copy.push(Copied::Picture(path.clone(), said));
            return;
        }
        let id = self.id("app.get");
        self.getting.insert(id.clone(), (sha.clone(), false));
        self.copy_gets.insert(id.clone(), said);
        self.to_send
            .push(json!({"t": "file.get", "id": id, "file": sha, "name": s(f, "name")}));
    }

    /// Asks the instance for a PNG of a view in `scheme`, from its menu, for `out`
    /// (protocol.md, "Views", `view.export`).
    pub fn export_view(&mut self, message: &str, view: &str, scheme: &str, out: ViewOut) -> Value {
        let id = self.id("app.vexport");
        self.view_outs.insert(id.clone(), out);
        json!({"t": "cmd", "id": id, "name": "view.export", "args": {
            "message": message, "view": view, "format": "png", "scheme": scheme}})
    }

    /// Stops one of a view's reminders, from its menu (protocol.md, "Views",
    /// `view.unremind`): the view says its reminders again once it has.
    pub fn unremind(&mut self, message: &str, view: &str, reminder: &str) -> Value {
        let id = self.id("app.unremind");
        json!({"t": "cmd", "id": id, "name": "view.unremind", "args": {
            "message": message, "view": view, "id": reminder}})
    }

    /// The picture `view.export` made, or why it didn't: onto the clipboard, or
    /// fetched to be saved where the person picked.
    fn view_exported(&mut self, id: &str, f: &Value) {
        let Some(out) = self.view_outs.remove(id) else {
            return;
        };
        if let Some(e) = f.get("error") {
            self.notices
                .push(format!("The picture couldn't be made: {}", s(e, "message")));
            return;
        }
        let made = f.get("value").cloned().unwrap_or(Value::Null);
        let to = match out {
            ViewOut::Copy => return self.view_copy(&made, true),
            ViewOut::Save(to) => to,
        };
        let sha = s(&made, "file");
        if sha.is_empty() {
            return;
        }
        if let Some(path) = self.files.get(&sha) {
            self.to_save.push((path.clone(), to));
            return;
        }
        let get = self.id("app.get");
        self.getting.insert(get.clone(), (sha.clone(), false));
        self.save_gets.insert(get.clone(), to);
        self.to_send
            .push(json!({"t": "file.get", "id": get, "file": sha, "name": s(&made, "name")}));
    }

    /// The thumbnails the shown chat needs and doesn't have yet: its pictures', the
    /// icons of the badges on its cards and its questions, and its links' sites'.
    pub fn file_fetches(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        let blocks = self.shown_blocks();
        // Each page in it whole, with its pictures, which it's drawn from in the
        // message (docs/agents-that-do-things.md, "Pages in the chat"), fetched below.
        let mut whole: Vec<(String, String)> = Vec::new();
        let mut whole_seen: HashSet<String> = HashSet::new();
        for f in blocks
            .iter()
            .filter_map(|b| b.file.as_ref())
            .filter(|f| f.page())
        {
            if whole_seen.insert(f.file.clone()) {
                whole.push((f.file.clone(), f.name.clone()));
            }
            for p in f.picture.iter().chain(f.picture_dark.iter()) {
                if whole_seen.insert(p.file.clone()) {
                    whole.push((p.file.clone(), format!("{}.jpg", f.title())));
                }
            }
        }
        // The pictures each view shows, whole, as the iPhone fetches them: the instance
        // keeps each it fetched, read or was given as the person's file, at a size
        // for a view (docs/weft.md, "Weft"). Those of the tree picked here too.
        for b in &blocks {
            let picked = b.picked.as_ref().and_then(|p| p.tree.as_ref());
            for v in b.view.iter().chain(picked) {
                // A sound or a video by its own name, which its player's decoder needs.
                let named = v.media_names();
                for sha in v.pictures() {
                    if whole_seen.insert(sha.clone()) {
                        let name = named.get(&sha).cloned();
                        whole.push((sha, name.unwrap_or_else(|| "picture".to_string())));
                    }
                }
            }
        }
        // The videos sent in the chat, whole and by a name with their end, as a view's
        // are: their player's decoder needs the file (docs/chat.md, "Videos").
        for f in blocks
            .iter()
            .filter_map(|b| b.file.as_ref())
            .filter(|f| f.video())
        {
            if whole_seen.insert(f.file.clone()) {
                whole.push((f.file.clone(), f.video_name()));
            }
        }
        // And the agents' own pictures, wherever they show (docs/agents.md, "Its picture").
        for sha in self.agent_pictures() {
            if whole_seen.insert(sha.clone()) {
                whole.push((sha, "picture.png".to_string()));
            }
        }
        let mut wanted_seen: HashSet<String> = HashSet::new();
        let mut wanted: Vec<String> = Vec::new();
        for sha in blocks
            .iter()
            .filter_map(|b| b.file.as_ref())
            .filter(|f| f.image())
            .map(|f| f.file.clone())
        {
            if wanted_seen.insert(sha.clone()) {
                wanted.push(sha);
            }
        }
        // And the thumbnails of the pictures its replies name.
        let named = self
            .messages
            .iter()
            .flat_map(|m| m.mentions.iter().filter_map(|x| x.thumb.clone()));
        // And those of pictures sent before and picked to go again, which the composer
        // has no file of its own to draw.
        let again = self
            .attachments
            .iter()
            .filter(|a| a.path.is_empty() && a.image())
            .filter_map(|a| a.file.as_ref().map(|f| f.file.clone()));
        for sha in named.chain(again) {
            if wanted_seen.insert(sha.clone()) {
                wanted.push(sha);
            }
        }
        let cards = blocks
            .iter()
            .filter_map(|b| b.card.as_ref()?.badge.as_ref());
        let asks = self.approvals.iter().flat_map(|a| {
            a.shown
                .badges
                .iter()
                .chain(a.shown.steps.iter().filter_map(|s| s.badge.as_ref()))
        });
        let sites = self.messages.iter().flat_map(Message::link_icons);
        let previews = self.link_previews.values().flat_map(|p| match p {
            Preview::Ready(l) => l.icon.iter().chain(l.image.iter()).collect(),
            _ => Vec::new(),
        });
        let sites = sites.chain(previews);
        // And the icons Spools shows: those the person's servers gave of their own, and
        // those the MCP Registry gave the servers its search found.
        let spools = self
            .spools
            .entries
            .iter()
            .chain(&self.spools.search.entries)
            .filter_map(|e| e.badge.as_ref())
            .chain(self.mcp_servers.iter().filter_map(|m| m.badge.as_ref()));
        for icon in cards
            .chain(asks)
            .chain(spools)
            .flat_map(Badge::icons)
            .chain(sites)
        {
            if wanted_seen.insert(icon.clone()) {
                wanted.push(icon.clone());
            }
        }
        let mut getting_keys: HashSet<String> =
            self.getting.values().map(|(k, _)| k.clone()).collect();
        for sha in wanted {
            let key = format!("{sha}.thumb");
            if self.files.contains_key(&key) || !getting_keys.insert(key.clone()) {
                continue;
            }
            let id = self.id("app.get");
            self.getting.insert(id.clone(), (key, false));
            out.push(json!({"t": "file.get", "id": id, "file": sha, "thumb": true}));
        }
        for (sha, name) in whole {
            if self.files.contains_key(&sha) || !getting_keys.insert(sha.clone()) {
                continue;
            }
            let id = self.id("app.get");
            self.getting.insert(id.clone(), (sha.clone(), false));
            out.push(json!({"t": "file.get", "id": id, "file": sha, "name": name}));
        }
        out
    }

    /// Opens a file in its own program: at once if it's here, or once it's fetched.
    pub fn open_file(&mut self, f: &FileRef) -> Option<Value> {
        if let Some(path) = self.files.get(&f.file) {
            self.to_open.push(path.clone());
            return None;
        }
        let id = self.id("app.get");
        self.getting.insert(id.clone(), (f.file.clone(), true));
        Some(json!({"t": "file.get", "id": id, "file": f.file, "name": f.name}))
    }

    /// Opens a file a reply named: the instance keeps it as the person's first. A
    /// picture opens in the viewer, anything else in its own program.
    pub fn open_mention(&mut self, m: &Mention) -> Value {
        let id = self.id("app.agent_file");
        json!({"t": "cmd", "id": id, "name": "agent.file", "args": {"agent": m.agent, "path": m.path}})
    }

    /// Opens the viewer on the pictures a reply names, at the first, to step through
    /// them: the instance keeps each as the person's first, and the viewer opens once
    /// they're all kept.
    pub fn view_mentions(&mut self, list: &[Mention]) -> Vec<Value> {
        let group = self.id("app.agent_file.pictures");
        self.mention_stack = Some((group.clone(), vec![None; list.len()]));
        list.iter()
            .enumerate()
            .map(|(k, m)| {
                json!({"t": "cmd", "id": format!("{group}#{k}"), "name": "agent.file", "args": {"agent": m.agent, "path": m.path}})
            })
            .collect()
    }

    /// Shows a picture big over the window, fetched whole unless it's here already. Its
    /// thumbnail shows until then.
    pub fn view(&mut self, f: &FileRef) -> Option<Value> {
        self.viewing_stack.clear();
        self.show_picture(f)
    }

    /// Opens the viewer on a stack of pictures, at its first, to step through them.
    pub fn view_stack(&mut self, stack: &[FileRef]) -> Option<Value> {
        let first = stack.first()?.clone();
        self.viewing_stack = stack.to_vec();
        self.show_picture(&first)
    }

    fn show_picture(&mut self, f: &FileRef) -> Option<Value> {
        self.viewing = Some(f.clone());
        if self.files.contains_key(&f.file) || self.getting.values().any(|(k, _)| *k == f.file) {
            return None;
        }
        let id = self.id("app.get");
        self.getting.insert(id.clone(), (f.file.clone(), false));
        Some(json!({"t": "file.get", "id": id, "file": f.file, "name": f.name}))
    }

    /// The pictures in the chat on screen, in order, for the viewer to step through.
    pub fn pictures(&self) -> Vec<FileRef> {
        self.shown_blocks()
            .into_iter()
            .filter_map(|b| b.file.clone())
            .filter(FileRef::image)
            .collect()
    }

    /// What the viewer steps through: the stack it was opened on, or else the chat's
    /// pictures.
    pub fn viewer_pictures(&self) -> Vec<FileRef> {
        if self.viewing_stack.is_empty() {
            self.pictures()
        } else {
            self.viewing_stack.clone()
        }
    }

    /// The viewer's next picture (`by` 1) or the one before (-1), if there is one.
    pub fn view_step(&mut self, by: i32) -> Option<Value> {
        let now = self.viewing.clone()?;
        let all = self.viewer_pictures();
        let at = all.iter().position(|f| f.file == now.file)?;
        let next = all.get(at.checked_add_signed(by as isize)?)?.clone();
        self.show_picture(&next)
    }

    /// Puts the files for the next message aside, for a chat the person leaves, and
    /// gives their ids.
    pub fn park_attachments(&mut self) -> Vec<String> {
        self.dropped.clear();
        let ids = self.attachments.iter().map(|a| a.id.clone()).collect();
        self.parked.append(&mut self.attachments);
        ids
    }

    /// Takes back the files with `ids` that were put aside, for the next message.
    pub fn unpark_attachments(&mut self, ids: &[String]) {
        let (back, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.parked)
            .into_iter()
            .partition(|a| ids.contains(&a.id));
        self.parked = kept;
        self.attachments = back;
    }

    fn file_came(&mut self, f: &Value) {
        let id = s(f, "id");
        if self.picture_up(&id, f) {
            return;
        }
        let error = f.get("error").map(|e| s(e, "message"));
        // One of a view's files, up: once all of its batch are, the view has them.
        if let Some((batch, at)) = id
            .rsplit_once(':')
            .filter(|(b, _)| self.view_uploads.contains_key(*b))
        {
            let at = at.parse::<usize>().unwrap_or(usize::MAX);
            let batch = batch.to_string();
            if let Some(u) = self.view_uploads.get_mut(&batch) {
                match (f.get("file"), &error) {
                    (Some(file), None) if at < u.got.len() => u.got[at] = Some(file.clone()),
                    _ => u.failed += 1,
                }
                let done = u.got.iter().filter(|g| g.is_some()).count() + u.failed >= u.paths.len();
                if done {
                    if let Some(u) = self.view_uploads.remove(&batch) {
                        if u.failed > 0 {
                            self.notices.push(if u.failed == u.paths.len() {
                                error.unwrap_or_else(|| "The files didn't go up.".into())
                            } else {
                                format!("{} of the files didn't go up.", u.failed)
                            });
                        }
                        if u.got.iter().any(Option::is_some) {
                            self.views_given.push(u);
                        }
                    }
                }
            }
            return;
        }
        if let Some(a) = self
            .attachments
            .iter_mut()
            .chain(self.parked.iter_mut())
            .chain(self.dropped.iter_mut())
            .find(|a| a.id == id)
        {
            match f.get("file") {
                Some(file) if error.is_none() => a.file = Some(FileRef::of(file)),
                _ => a.error = Some(error.unwrap_or_else(|| "It didn't go up.".into())),
            }
            return;
        }
        let Some((key, open)) = self.getting.remove(&id) else {
            return;
        };
        let copy = self.copy_gets.remove(&id);
        let save = self.save_gets.remove(&id);
        match (error, f.get("path").and_then(Value::as_str)) {
            (None, Some(path)) => {
                if open {
                    self.to_open.push(path.to_string());
                }
                if let Some(said) = copy {
                    self.to_copy.push(Copied::Picture(path.to_string(), said));
                }
                if let Some(to) = save {
                    self.to_save.push((path.to_string(), to));
                }
                self.picture_came(&key, path);
                Rc::make_mut(&mut self.files).insert(key, path.to_string());
            }
            (e, _) => {
                let viewed = self.viewing.as_ref().is_some_and(|v| v.file == key);
                if viewed {
                    self.viewing = None;
                }
                if open || viewed || copy.is_some() || save.is_some() {
                    self.notices
                        .push(e.unwrap_or_else(|| "The file couldn't be fetched.".into()));
                }
            }
        }
    }

    pub fn hit_author(&self, h: &Hit) -> String {
        let agent = self
            .agent(&h.agent)
            .map(|a| a.name.as_str())
            .unwrap_or_default();
        if let Some(room) = self.room(&h.conversation) {
            return if h.person {
                format!("You, to {}", room.name)
            } else {
                format!("{agent} in {}", room.name)
            };
        }
        if h.person {
            format!("You, to {agent}")
        } else {
            agent.to_owned()
        }
    }

    /// A person's message in a group belongs to the room, not to one of its agents.
    fn hits_of(&self, results: &[Value]) -> Vec<Hit> {
        results
            .iter()
            .filter_map(|r| {
                let m = r.get("message")?;
                let conversation = s(m, "conversation");
                let person = s(m, "role") == "person";
                let agent = if person {
                    let id = &self
                        .conversations
                        .iter()
                        .find(|c| c.id == conversation)?
                        .agent;
                    if self.room(&conversation).is_none() {
                        self.agent(id)?;
                    }
                    id.clone()
                } else {
                    self.agent(&s(m, "agent"))?.id.clone()
                };
                let (snippet, marks) = unmark(&s(r, "snippet"));
                Some(Hit {
                    agent,
                    conversation,
                    message: s(m, "id"),
                    snippet,
                    marks,
                    person,
                    at: m.get("at").and_then(Value::as_i64).unwrap_or(0),
                })
            })
            .collect()
    }

    /// Searches every chat for `query`. None when it's too short to search.
    pub fn search(&mut self, query: &str) -> Option<Value> {
        self.query = query.to_string();
        if query.trim().chars().count() < 2 {
            self.hits.clear();
            self.search_id.clear();
            return None;
        }
        let id = self.id("app.search");
        self.search_id = id.clone();
        Some(
            json!({"t": "cmd", "id": id, "name": "messages.search", "args": {"query": query.trim(), "limit": 30}}),
        )
    }

    /// Finds `query` in the open chat, the whole of it on the instance: the messages that
    /// have its words come back in the chat's order (`take_found`). None when there's
    /// nothing to find, or no chat.
    pub fn find(&mut self, query: &str) -> Option<Value> {
        let id = self.id("app.find");
        let conversation = self.conversation();
        let find = self.find.get_or_insert_with(Find::default);
        find.query = query.to_string();
        if query.trim().is_empty() || conversation.is_none() {
            *find = Find {
                query: query.to_string(),
                ..Find::default()
            };
            return None;
        }
        find.id = id.clone();
        find.asking = true;
        Some(
            json!({"t": "cmd", "id": id, "name": "messages.search", "args": {"query": query.trim(), "conversation": conversation}}),
        )
    }

    /// The matches in the messages a find's search gave, `results` in the chat's order:
    /// each place its words come in what a message shows. It starts on the newest.
    fn take_found(&mut self, id: &str, results: &[Value]) {
        let Some(query) = self
            .find
            .as_ref()
            .filter(|f| f.id == id)
            .map(|f| f.query.clone())
        else {
            return;
        };
        let mut matches = Vec::new();
        for r in results {
            let Some(m) = r.get("message") else { continue };
            // As the chat shows it.
            let message = self.message_of(m);
            for (piece, words) in find_pieces(&message, &self.tools) {
                for nth in 0..find_ranges(&words, &query).len() {
                    matches.push(Found {
                        message: message.id.clone(),
                        piece,
                        nth,
                    });
                }
            }
        }
        if let Some(f) = self.find.as_mut() {
            f.at = matches.len().saturating_sub(1);
            f.matches = matches;
            f.asking = false;
        }
    }

    /// Steps `by` matches on (1) or back (-1), round from the last to the first. The
    /// match it's on now, to scroll to.
    pub fn find_step(&mut self, by: i32) -> Option<Found> {
        let f = self.find.as_mut()?;
        let n = f.matches.len();
        if n == 0 {
            return None;
        }
        f.at = (f.at as i64 + by as i64).rem_euclid(n as i64) as usize;
        f.matches.get(f.at).cloned()
    }

    /// The match the find is on.
    pub fn found(&self) -> Option<&Found> {
        let f = self.find.as_ref()?;
        f.matches.get(f.at)
    }

    pub fn login(&mut self, server: &str, username: &str, password: &str, code: &str) -> Value {
        self.logging_in = true;
        self.login_error = None;
        let device = this_device();
        if code.trim().is_empty() {
            json!({"t": "login", "server": server.trim(), "username": username.trim(), "password": password, "device": device})
        } else {
            json!({"t": "setup", "server": server.trim(), "code": code.trim(), "username": username.trim(), "password": password, "device": device})
        }
    }

    /// Signs in to an offered server with its link code, for the core of that server:
    /// on a new one the code makes the owner, as the person's username.
    pub fn link_offered(&mut self, offer: &Offer) -> Value {
        self.logging_in = true;
        self.login_error = None;
        let device = this_device();
        let mut frame = json!({"t": "link", "server": offer.address.trim(), "code": offer.code, "device": device});
        if !offer.username.is_empty() {
            frame["username"] = json!(offer.username);
        }
        frame
    }

    /// The limits of the person's plan with a program on the instance, where it reports
    /// them: its page under Brains shows them.
    pub fn program_limits(&self, program: &str) -> Option<&PlanLimits> {
        self.installed
            .iter()
            .find(|p| p.name == program)?
            .limits
            .as_ref()
    }

    /// The plan the context card shows under Context: that of the program the open chat
    /// runs on, or in a group chat, of the member whose session the ring is for. None
    /// while that program has reported no plan.
    pub fn context_plan(&self, fill: &ContextFill) -> Option<(String, PlanLimits)> {
        let program = if self.open_room.is_some() {
            self.agent(fill.agent.as_deref()?)?.program.clone()
        } else {
            self.chat_program()?
        };
        let limits = self.program_limits(&program)?.clone();
        Some((program, limits))
    }

    pub fn programs(&mut self) -> Value {
        let id = self.id("app.acp");
        json!({"t": "cmd", "id": id, "name": "acp.list"})
    }

    /// Makes an agent, in the sidebar folder `group` when it was made from that folder's
    /// menu (#428).
    pub fn new_agent(
        &mut self,
        name: &str,
        program: &str,
        instructions: &str,
        color: &str,
        private: bool,
        group: Option<&str>,
    ) -> Value {
        let id = self.id("app.new_agent");
        let mut args =
            json!({"name": name.trim(), "acp_agent": program, "instructions": instructions.trim()});
        if !color.is_empty() {
            args["color"] = json!(color);
        }
        if private {
            args["private"] = json!(true);
        }
        if let Some(g) = group.filter(|g| !g.is_empty()) {
            args["group"] = json!(g);
        }
        json!({"t": "cmd", "id": id, "name": "agent.create", "args": args})
    }

    /// Makes `agent` private, or normal again (docs/agents.md, "Secluded agents"). The
    /// instance refuses one in a group chat, or where nothing keeps it to its own
    /// folder, and the list goes back to what it has. Made secluded, the instance runs
    /// it in a sandbox of its own (LOO-462), whose answer says so.
    pub fn set_private(&mut self, agent: &str, on: bool) -> Value {
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.private = on;
        }
        let id = self.id("app.private");
        json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "private": on}})
    }

    pub fn start_fresh(&mut self) -> Option<Value> {
        let agent = self.editing.clone()?;
        let id = self.id("app.fresh");
        Some(json!({"t": "cmd", "id": id, "name": "conversation.create", "args": {"agent": agent}}))
    }

    pub fn delete_agent(&mut self) -> Option<Value> {
        let agent = self.selected.clone()?;
        let id = self.id("app.delete");
        Some(json!({"t": "cmd", "id": id, "name": "agent.delete", "args": {"agent": agent}}))
    }

    /// Opens the edit page for the selected agent: asks for its revisions.
    /// Gives the agent on the edit page another thread colour.
    /// Turns Code Mode on or off for the agent being edited, from its next session.
    pub fn set_code_mode(&mut self, on: bool) -> Option<Value> {
        let agent = self.editing.clone()?;
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.code_mode = on;
        }
        let id = self.id("app.code_mode");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "code_mode": on}}),
        )
    }

    /// Runs the agent being edited in a sandbox, or not. Out of one, it has the
    /// network of the instance's computer, so its own list goes.
    pub fn set_isolated(&mut self, on: bool) -> Option<Value> {
        let agent = self.editing.clone()?;
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.isolated = on;
            if !on {
                a.network = None;
            }
        }
        let id = self.id("app.place");
        let args = if on {
            json!({"agent": agent, "isolated": true})
        } else {
            json!({"agent": agent, "isolated": false, "network": null})
        };
        Some(json!({"t": "cmd", "id": id, "name": "agent.update", "args": args}))
    }

    /// Sets what the agent being edited reaches from its sandbox: None for
    /// everything, or the hosts on a list, none when it's empty.
    pub fn set_network(&mut self, hosts: Option<Vec<String>>) -> Option<Value> {
        let agent = self.editing.clone()?;
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.network = hosts.clone();
        }
        let id = self.id("app.place");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "network": hosts}}),
        )
    }

    /// Adds `host` to the list of the agent being edited, as the instance keeps
    /// it: lowercase, without a scheme, a path or a trailing dot. None when it's
    /// empty, or on the list already.
    pub fn add_host(&mut self, host: &str) -> Option<Value> {
        let agent = self.agent(self.editing.as_ref()?)?;
        let host = host_entry(host)?;
        let mut hosts = agent.network.clone().unwrap_or_default();
        if hosts.contains(&host) {
            return None;
        }
        hosts.push(host);
        self.set_network(Some(hosts))
    }

    pub fn remove_host(&mut self, host: &str) -> Option<Value> {
        let agent = self.agent(self.editing.as_ref()?)?;
        let mut hosts = agent.network.clone().unwrap_or_default();
        hosts.retain(|h| h != host);
        self.set_network(Some(hosts))
    }

    pub fn set_color(&mut self, color: &str) -> Option<Value> {
        let agent = self.editing.clone()?;
        if let Some(a) = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.color = color.to_string();
        }
        let id = self.id("app.color");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "color": color}}),
        )
    }

    /// Choose a Loop, strand, saved drawing or the automatic face.
    pub fn set_shape(&mut self, shape: &str) -> Option<Value> {
        let agent = self.editing.clone()?;
        let id = self.id("app.shape");
        self.legacy_looks.picking(&agent, &id, shape);
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "shape": shape}}),
        )
    }

    /// Gives the agent being edited the stroke the person drew, which the instance
    /// smooths and keeps as its shape.
    pub fn set_drawing(&mut self, stroke: &[(f32, f32)]) -> Option<Value> {
        let agent = self.editing.clone()?;
        if stroke.len() < 8 {
            return None;
        }
        let points: Vec<Value> = stroke.iter().map(|(x, y)| json!([x, y])).collect();
        let id = self.id("app.drawing");
        self.legacy_looks.picking(&agent, &id, "drawn");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "drawing": points}}),
        )
    }

    /// Opens the agent's settings: its revisions, and what it has, counted.
    pub fn edit_agent(&mut self, agent: String) -> Vec<Value> {
        self.editing = Some(agent.clone());
        self.revisions.clear();
        self.revisions_stale = false;
        self.summary = None;
        vec![
            self.revisions_cmd(),
            self.summary_cmd(&agent),
            // Whether it can be isolated here, and whether it's the owner's.
            self.programs(),
            // What its routines cost, as their page has it.
            self.load_routines(),
            // What its workers used today, by Workers' tokens a day.
            json!({"t": "cmd", "id": format!("app.workers:{agent}"), "name": "worker.list", "args": {"agent": agent}}),
        ]
    }

    /// Gives the agent whose settings are open the person's secret `name` to use
    /// anywhere without asking, or with `give` false takes every place of its own off
    /// (LOO-702). Its Knows is asked for again once the instance answers.
    pub fn give_secret(&mut self, name: &str, give: bool) -> Option<Value> {
        let agent = self.editing.clone()?;
        let cmd = if give { "secret.give" } else { "secret.take" };
        let id = self.id("app.secret_give");
        Some(json!({"t": "cmd", "id": id, "name": cmd, "args": {"name": name, "agent": agent}}))
    }

    /// What `agent`'s settings panel says its routines cost (LOO-391): their tokens a
    /// day together, "6.2M tokens a day", empty before any of them used any, and each of
    /// them that spends a lot for nothing, with its line ("5.4M tokens a day, mostly
    /// quiet").
    pub fn routines_cost(&self, agent: &str) -> (String, Vec<(Routine, String)>) {
        let own: Vec<&Routine> = self.routines.iter().filter(|r| r.agent == agent).collect();
        let day: i64 = own.iter().map(|r| r.cost.day).sum();
        let words = if day > 0 {
            format!("{} tokens a day", tokens_short(day))
        } else {
            String::new()
        };
        let wasted = own
            .into_iter()
            .filter(|r| r.cost.wasted)
            .map(|r| (r.clone(), r.cost.warning()))
            .collect();
        (words, wasted)
    }

    fn summary_cmd(&mut self, agent: &str) -> Value {
        self.summary_request = self.id("app.summary");
        json!({"t":"cmd","id":self.summary_request,"name":"agent.summary","args":{"agent":agent}})
    }

    fn revisions_cmd(&mut self) -> Value {
        self.revisions_request = self.id("app.revisions");
        json!({"t": "cmd", "id": self.revisions_request, "name": "agent.revisions", "args": {"agent": self.editing}})
    }

    /// A role alone is not a revision. Never send untouched instructions
    /// back over a newer version from the agent or another device.
    pub fn save_agent(&mut self) -> Option<Value> {
        let agent = self.editing.clone()?;
        let draft = self.drafts.profile(&agent)?.clone();
        let mut args = json!({"agent": agent});
        if let Some(name) = &draft.name {
            args["name"] = name.trim().into();
        }
        if let Some(role) = &draft.role {
            args["for"] = role.trim().into();
        }
        if let Some(instructions) = &draft.instructions {
            args["instructions"] = instructions.clone().into();
        }
        let id = self.id("app.save");
        self.drafts.saving(
            id.clone(),
            (drafts::Page::Agents, Some(agent)),
            drafts::Form::Profile(draft),
        );
        Some(json!({"t":"cmd","id":id,"name":"agent.update","args":args}))
    }

    /// Goes back to `revision`, as a new revision.
    pub fn roll_back(&mut self, revision: i64) -> Option<Value> {
        let agent = self.editing.clone()?;
        let id = self.id("app.rollback");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.rollback", "args": {"agent": agent, "revision": revision}}),
        )
    }

    /// Asks for the person's MCP servers and their secrets' names, and the catalog
    /// once Spools has been opened, whose entries say which they have.
    pub fn load_mcp(&mut self) -> Vec<Value> {
        let (a, b) = (self.id("app.mcp_list"), self.id("app.secrets"));
        let mut out = vec![
            json!({"t": "cmd", "id": a, "name": "mcp.list"}),
            json!({"t": "cmd", "id": b, "name": "secret.list"}),
        ];
        if self.spools.loaded {
            out.extend(self.load_catalog());
        }
        out
    }

    /// Starts the MCP server `name` on the instance and asks for its tools.
    pub fn test_mcp(&mut self, name: &str) -> Value {
        self.mcp_tests.insert(name.to_string(), McpTest::Testing);
        json!({"t": "cmd", "id": format!("app.mcp_test:{name}"), "name": "mcp.test", "args": {"name": name}})
    }

    /// Saves an MCP server as its form has it. `was` is the name a saved one is
    /// saved under, so a new name in the form renames it.
    pub fn put_mcp(&mut self, args: Value, was: Option<&str>) -> Value {
        let id = self.id("app.mcp_put");
        json!({"t": "cmd", "id": id, "name": "mcp.put", "args": renaming(args, was)})
    }

    pub fn delete_mcp(&mut self, name: &str) -> Value {
        let id = self.id("app.mcp_delete");
        json!({"t": "cmd", "id": id, "name": "mcp.delete", "args": {"name": name}})
    }

    /// Asks the instance where to sign in to the MCP server `name`, with the browser
    /// coming back to `redirect`; the answer's address goes to `to_browse`.
    pub fn sign_in_mcp(&mut self, name: &str, redirect: &str) -> Value {
        self.mcp_signing.insert(name.to_string());
        self.sign_in_why.remove(name);
        self.sign_in_pages.remove(name);
        json!({"t": "cmd", "id": format!("app.mcp_sign_in:{name}"), "name": "mcp.sign_in", "args": {"name": name, "redirect": redirect}})
    }

    /// The system wouldn't open the sign-in page `url`: the card of the server it's for
    /// says why, and keeps the page to open or copy.
    pub fn browse_failed(&mut self, url: &str, why: &str) {
        let servers: Vec<String> = self
            .sign_in_pages
            .iter()
            .filter(|(_, page)| page.as_str() == url)
            .map(|(server, _)| server.clone())
            .collect();
        for server in servers {
            self.sign_in_why.insert(
                server,
                format!("{why}. Open the sign-in page from here, or copy its link."),
            );
        }
    }

    /// A sign-in to `server` that didn't get to the browser, for its card: why, and its
    /// page, if the instance gave one.
    pub fn sign_in_trouble(&self, server: &str) -> Option<SignInPage> {
        let why = self.sign_in_why.get(server)?;
        Some(SignInPage {
            url: self.sign_in_pages.get(server).cloned().unwrap_or_default(),
            why: why.clone(),
        })
    }

    pub fn sign_out_mcp(&mut self, name: &str) -> Value {
        self.mcp_tests.remove(name);
        let id = self.id("app.mcp_sign_out");
        json!({"t": "cmd", "id": id, "name": "mcp.sign_out", "args": {"name": name}})
    }

    /// The person's answer to the MCP server an agent proposed on card `call`: `add`,
    /// with each secret it needs that they don't have yet, `cancel`, or `later`, for one
    /// waiting on a sign-in.
    pub fn answer_mcp_add(
        &mut self,
        call: &str,
        answer: &str,
        secrets: &[(String, String)],
    ) -> Value {
        let id = self.id("app.mcp_add");
        let secrets: serde_json::Map<String, Value> = secrets
            .iter()
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect();
        json!({"t": "cmd", "id": id, "name": "mcp.add_answer", "args": {"call": call, "answer": answer, "secrets": secrets}})
    }

    /// Whom the person is signed in to their MCP server `name` as, once they are: empty
    /// when the sign-in didn't say.
    pub fn mcp_signed_as(&self, name: &str) -> Option<String> {
        self.mcp_servers
            .iter()
            .find(|m| m.name == name)
            .and_then(|m| match &m.sign_in {
                SignIn::SignedIn(who) => Some(who.clone()),
                _ => None,
            })
    }

    pub fn delete_secret(&mut self, name: &str) -> Value {
        let id = self.id("app.secret_delete");
        json!({"t": "cmd", "id": id, "name": "secret.delete", "args": {"name": name}})
    }

    /// Takes the site `site` off where the secret `name` may be filled in.
    pub fn remove_secret_site(&mut self, name: &str, site: &str) -> Option<Value> {
        let secret = self.secrets.iter_mut().find(|s| s.name == name)?;
        secret.sites.retain(|s| s != site);
        let sites = secret.sites.clone();
        let id = self.id("app.secret_sites");
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.sites", "args": {"name": name, "sites": sites}}),
        )
    }

    /// Gives the agent being edited the MCP server `name`, or takes it away.
    pub fn toggle_mcp(&mut self, name: &str) -> Option<Value> {
        let agent = self.editing.clone()?;
        let mut names = self.agent(&agent)?.mcp.clone();
        if let Some(i) = names.iter().position(|n| n == name) {
            names.remove(i);
        } else {
            names.push(name.to_string());
        }
        let id = self.id("app.save");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "mcp": names}}),
        )
    }

    /// Asks the core what this device offers agents.
    pub fn device_get(&self) -> Value {
        json!({"t": "device.get"})
    }

    /// Sets how agents may use one of this device's tools: `off`, `ask` or `allow`.
    pub fn set_device_tool(&self, tool: &str, mode: &str) -> Value {
        json!({"t": "device.tools", "tools": {tool: mode}})
    }

    /// Asks the core to find the person's hosts: in the ssh config and on the tailnet.
    pub fn scan_hosts(&self) -> Value {
        json!({"t": "hosts.scan"})
    }

    /// Adds a host by what ssh is given (an alias, a name, or user@name), from where it
    /// was found. None for nothing typed. The core checks the rest.
    pub fn add_ssh_host(&self, target: &str, via: &str) -> Option<Value> {
        let target = target.trim();
        if target.is_empty() {
            return None;
        }
        let via = if via == "tailscale" {
            "tailscale"
        } else {
            "ssh"
        };
        Some(json!({"t": "host.add", "target": target, "via": via}))
    }

    /// Sets what agents may do on a host: `off`, `ask` or `allow`.
    pub fn set_ssh_host(&self, name: &str, mode: &str) -> Value {
        json!({"t": "host.set", "name": name, "mode": mode})
    }

    /// Takes back a folder `agent` was let attach files from (LOO-804). The agent's own
    /// update follows, without it.
    pub fn remove_agent_folder(&mut self, agent: &str, folder: &str) -> Value {
        let id = self.id("app.folder_remove");
        json!({"t": "cmd", "id": id, "name": "agent.folder_remove", "args": {"agent": agent, "folder": folder}})
    }

    /// Takes a host away.
    pub fn remove_ssh_host(&self, name: &str) -> Value {
        json!({"t": "host.remove", "name": name})
    }

    /// Asks for the programs page: the instance's programs, and the registry's.
    pub fn load_programs(&mut self) -> Vec<Value> {
        self.registry_loading = self.registry.is_empty();
        self.registry_error = None;
        vec![self.programs(), self.registry_cmd()]
    }

    /// Reads the registry and this computer's runtimes again, then lists what's installed.
    pub fn refresh_programs(&mut self) -> Vec<Value> {
        self.registry_loading = true;
        self.registry_error = None;
        let id = self.id("app.registry");
        vec![
            json!({"t": "cmd", "id": id, "name": "acp.registry", "args": {"again": true}}),
            self.programs(),
        ]
    }

    /// Registry agents not yet installed, filtered by `query`, installable ones first
    /// (binaries before npx/uvx), then those missing a runtime.
    pub fn registry_available(&self, query: &str) -> Vec<Listed> {
        let q = query.trim().to_lowercase();
        let mut out: Vec<Listed> = self
            .registry
            .iter()
            .filter(|l| l.installed.is_none() && !self.program_ids.values().any(|id| *id == l.id))
            .filter(|l| {
                q.is_empty()
                    || l.name.to_lowercase().contains(&q)
                    || l.id.to_lowercase().contains(&q)
                    || l.description.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        out.sort_by_key(|l| match (l.how.as_deref(), l.needs.as_deref()) {
            (Some("binary"), _) => 0,
            (Some(_), _) => 1,
            (None, Some("npx")) => 2,
            (None, Some("uvx")) => 3,
            _ => 4,
        });
        out
    }

    /// Asks for the Brains page's lists ahead of it, once, when the settings open on
    /// another page, so they're there by the time it's opened. None once they're asked.
    pub fn warm_programs(&mut self) -> Option<Vec<Value>> {
        if !self.registry.is_empty() || self.registry_loading {
            return None;
        }
        Some(self.load_programs())
    }

    fn registry_cmd(&mut self) -> Value {
        let id = self.id("app.registry");
        json!({"t": "cmd", "id": id, "name": "acp.registry"})
    }

    /// A program's name as people know it: the title the instance gave, or the
    /// registry's name for it, or else its own with a capital, as `claude` is Claude.
    pub fn program_title(&self, program: &str) -> String {
        if let Some(t) = self.program_titles.get(program) {
            return t.clone();
        }
        if let Some(l) = self.program_listed(program) {
            return l.name.clone();
        }
        let mut c = program.chars();
        match c.next() {
            Some(f) => f.to_uppercase().chain(c).collect(),
            None => String::new(),
        }
    }

    /// The registry agent a program on the instance is, for its icon: the one the instance
    /// matched it to, or the one with its name.
    pub fn program_listed(&self, program: &str) -> Option<&Listed> {
        let id = self
            .program_ids
            .get(program)
            .map(String::as_str)
            .unwrap_or(program);
        self.registry.iter().find(|l| l.id == id)
    }

    /// Installs an agent from the registry, or updates it to the registry's version.
    pub fn install(&mut self, registry_id: &str) -> Value {
        self.installing = Some(registry_id.to_string());
        let id = self.id("app.install");
        json!({"t": "cmd", "id": id, "name": "acp.install", "args": {"id": registry_id}})
    }

    /// Updates brain `program` to its newest version, or with none, every brain of this
    /// server's that has one: its core asks the server (`brains.update`) and says how it
    /// goes in `core.server`'s `brains`.
    pub fn update_brains(&self, program: Option<&str>) -> Value {
        match program {
            Some(p) => json!({"t": "brains.update", "name": p}),
            None => json!({"t": "brains.update"}),
        }
    }

    /// Sets a program's setting, or removes it with `None`.
    pub fn set_setting(&mut self, program: &str, key: &str, value: Option<&str>) -> Value {
        let id = self.id("app.program");
        let mut env = serde_json::Map::new();
        env.insert(
            key.trim().to_string(),
            value.map_or(Value::Null, |v| json!(v)),
        );
        json!({"t": "cmd", "id": id, "name": "acp.settings", "args": {"name": program, "env": env}})
    }

    /// Shares a program's settings with everyone but the owner, `tokens` each `per` day
    /// or month; 0 stops sharing them.
    pub fn share_program(&mut self, program: &str, tokens: i64, per: &str) -> Value {
        let id = self.id("app.program");
        json!({"t": "cmd", "id": id, "name": "acp.share", "args": {"name": program, "tokens": tokens, "per": per}})
    }

    /// Gives a program's shared settings to `members` (by id), or everyone, on the
    /// budget they have.
    pub fn share_to(
        &mut self,
        program: &str,
        share: &Share,
        members: Option<Vec<String>>,
    ) -> Value {
        let id = self.id("app.program");
        json!({"t": "cmd", "id": id, "name": "acp.share", "args": {"name": program, "tokens": share.tokens, "per": share.per, "members": members}})
    }

    /// Gives a program to `members` (by id), or everyone.
    pub fn program_members(&mut self, program: &str, members: Option<Vec<String>>) -> Value {
        let id = self.id("app.program");
        json!({"t": "cmd", "id": id, "name": "acp.members", "args": {"name": program, "members": members}})
    }

    pub fn remove_program(&mut self, program: &str) -> Value {
        let id = self.id("app.program");
        json!({"t": "cmd", "id": id, "name": "acp.remove", "args": {"name": program}})
    }

    /// Asks what OpenBot and Grok Bot keep on the instance's computer, for the Import page.
    pub fn load_imports(&mut self) -> Value {
        self.import_loading = true;
        let id = self.id("app.import_scan");
        json!({"t": "cmd", "id": id, "name": "import.scan"})
    }

    /// Imports from `from` (openbot or grokbot): the answer says what came.
    pub fn run_import(&mut self, from: &str) -> Value {
        self.importing = Some(from.to_string());
        self.import_done = None;
        let id = self.id("app.import_run");
        json!({"t": "cmd", "id": id, "name": "import.run", "args": {"from": from}})
    }

    /// Asks for the person's plugins, for the plugins page.
    pub fn load_plugins(&mut self) -> Value {
        let id = self.id("app.plugins");
        json!({"t": "cmd", "id": id, "name": "plugin.list"})
    }

    /// Asks for a plugin's files, to open its panel.
    /// The owner's instance.move to `to`, with the move code `loom receive` printed there.
    pub fn move_instance(&mut self, to: &str, code: &str) -> Option<Value> {
        if to.is_empty() || code.is_empty() {
            self.notices
                .push("Give the new place's address and its move code.".into());
            return None;
        }
        self.moving = Some(to.to_string());
        let id = self.id("app.move");
        Some(
            json!({"t": "cmd", "id": id, "name": "instance.move", "args": {"to": to, "code": code}}),
        )
    }

    pub fn open_plugin(&mut self, plugin: &str) -> Value {
        self.panel = None;
        self.door_answers.clear();
        self.door_waiting.clear();
        let id = self.id("app.plugin_get");
        json!({"t": "cmd", "id": id, "name": "plugin.get", "args": {"id": plugin}})
    }

    pub fn close_panel(&mut self) {
        self.panel = None;
        self.door_answers.clear();
        self.door_waiting.clear();
    }

    /// Allows all a plugin asks for.
    pub fn allow_plugin(&mut self, plugin: &str) -> Value {
        let id = self.id("app.plugin_allow");
        json!({"t": "cmd", "id": id, "name": "plugin.allow", "args": {"id": plugin}})
    }

    pub fn delete_plugin(&mut self, plugin: &str) -> Value {
        if self.panel.as_ref().is_some_and(|p| p.plugin.id == plugin) {
            self.close_panel();
        }
        let id = self.id("app.plugin_delete");
        json!({"t": "cmd", "id": id, "name": "plugin.delete", "args": {"id": plugin}})
    }

    /// A message through the open panel's door (protocol.md, "Plugins"): the command it
    /// becomes, or why it's refused. Its answer comes in `door_answers`, by `message`.
    pub fn door(&mut self, message: i64, op: &str, args: &Value) -> Result<Value, String> {
        let Some(open) = &self.panel else {
            return Err(String::from("The panel isn't open."));
        };
        let plugin = open.plugin.id.clone();
        let key = args.get("key").cloned().unwrap_or(Value::Null);
        let (name, cmd_args, answer_at) = match op {
            "data.get" => (
                String::from("plugin.data.get"),
                json!({"plugin": plugin, "key": key}),
                "/value/value",
            ),
            "data.put" => (
                String::from("plugin.data.put"),
                json!({"plugin": plugin, "key": key, "value": args.get("value").cloned().unwrap_or(Value::Null)}),
                "/value",
            ),
            // The instance checks what the person allowed the plugin.
            "cmd" => (
                String::from("plugin.cmd"),
                json!({"plugin": plugin, "name": s(args, "name"), "args": args.get("args").cloned().unwrap_or(json!({}))}),
                "/value",
            ),
            "message_agent" => (
                String::from("plugin.message"),
                json!({"plugin": plugin, "agent": s(args, "agent"), "text": s(args, "text")}),
                "/value/reply",
            ),
            other => return Err(format!("A panel can't {other}.")),
        };
        let id = self.id("app.door");
        self.door_waiting.insert(id.clone(), (message, answer_at));
        Ok(json!({"t": "cmd", "id": id, "name": name, "args": cmd_args}))
    }

    /// Asks how the instance's updates stand.
    pub fn load_updates(&mut self) -> Value {
        let id = self.id("app.updates");
        json!({"t": "cmd", "id": id, "name": "instance.updates", "args": {}})
    }

    /// Asks the core what Free up space would remove, or with `free`, to remove it.
    pub fn load_space(&mut self, free: bool) -> Value {
        self.space_busy = true;
        let id = self.id("app.space");
        json!({"t": "space", "id": id, "free": free})
    }

    /// Opens Free up space's popup, looking again at what it would remove.
    pub fn open_space(&mut self) -> Value {
        self.space_open = true;
        if let Some(s) = self.space.as_mut() {
            s.freed = None;
        }
        self.load_space(false)
    }

    /// Lets the instance update itself, or stops it: the owner's alone.
    pub fn set_auto_update(&mut self, on: bool) -> Value {
        let id = self.id("app.updates_set");
        json!({"t": "cmd", "id": id, "name": "instance.updates", "args": {"auto": on}})
    }

    /// Updates the instance to the newest release: once nothing runs, or with `now`,
    /// stopping what runs.
    pub fn update_server(&mut self, now: bool) -> Value {
        let id = self.id("app.update_now");
        json!({"t": "cmd", "id": id, "name": "instance.update", "args": {"now": now}})
    }

    /// Asks whether the person's scripts are on.
    pub fn load_scripts(&mut self) -> Value {
        self.script_token = None;
        self.new_status_token = None;
        let id = self.id("app.scripts_get");
        json!({"t": "cmd", "id": id, "name": "scripts.get", "args": {}})
    }

    /// Turns scripts on, or off, or with `on` again, makes a new token.
    pub fn set_scripts(&mut self, on: bool) -> Value {
        self.script_token = None;
        let (id, name) = if on {
            (self.id("app.scripts_on"), "scripts.on")
        } else {
            (self.id("app.scripts_off"), "scripts.off")
        };
        json!({"t": "cmd", "id": id, "name": name, "args": {}})
    }

    /// Makes a status token, which ends the last, or with `on` false, ends it.
    pub fn set_status_token(&mut self, on: bool) -> Value {
        self.new_status_token = None;
        let (id, name) = if on {
            (self.id("app.status_on"), "scripts.status_on")
        } else {
            (self.id("app.status_off"), "scripts.status_off")
        };
        json!({"t": "cmd", "id": id, "name": name, "args": {}})
    }

    /// Asks for the person's shared tables, and the open one's newest rows.
    pub fn load_tables(&mut self) -> Vec<Value> {
        let mut out = vec![
            json!({"t": "cmd", "id": self.id("app.tables"), "name": "table.list", "args": {}}),
        ];
        if let Some(table) = self.table_open.clone() {
            out.push(json!({"t": "cmd", "id": self.id("app.table_rows"), "name": "table.rows", "args": {"table": table, "desc": true, "limit": 200}}));
        }
        out
    }

    /// Opens a table on the tables page, or with None, the list again.
    pub fn open_table(&mut self, table: Option<String>) -> Vec<Value> {
        self.table_open = table;
        self.table_rows.clear();
        self.table_more = false;
        self.load_tables()
    }

    pub fn drop_table(&mut self, table: &str) -> Value {
        let id = self.id("app.table_drop");
        json!({"t": "cmd", "id": id, "name": "table.drop", "args": {"table": table}})
    }

    /// Asks for the person's skills, with what each says, for the skills page.
    pub fn load_skills(&mut self) -> Value {
        let id = self.id("app.skills");
        json!({"t": "cmd", "id": id, "name": "skill.list", "args": {"bodies": true}})
    }

    /// Saves a skill, new or changed; `was`, as for `put_mcp`, renames a saved one.
    pub fn save_skill(
        &mut self,
        name: &str,
        description: &str,
        body: &str,
        was: Option<&str>,
    ) -> Value {
        let id = self.id("app.skill_put");
        let args = json!({"name": name.trim(), "description": description.trim(), "body": body});
        json!({"t": "cmd", "id": id, "name": "skill.put", "args": renaming(args, was)})
    }

    pub fn delete_skill(&mut self, name: &str) -> Value {
        let id = self.id("app.skill_delete");
        json!({"t": "cmd", "id": id, "name": "skill.delete", "args": {"name": name}})
    }

    /// The skills and fixes agents propose that wait, for the top of Skills' list.
    pub fn proposed_skills(&self) -> Vec<Proposal> {
        self.proposals
            .iter()
            .filter(|k| k.is_skill())
            .cloned()
            .collect()
    }

    /// How many proposals wait for the person: skills and fixes, on Skills, and notes, on
    /// About you, for their badges in the settings' nav.
    pub fn waiting(&self) -> (usize, usize) {
        let skills = self.proposals.iter().filter(|k| k.is_skill()).count();
        (skills, self.proposals.len() - skills)
    }

    /// Asks for what agents propose that waits for the person.
    pub fn load_proposals(&mut self) -> Value {
        let id = self.id("app.proposals");
        json!({"t": "cmd", "id": id, "name": "proposal.list", "args": {"status": "waiting"}})
    }

    /// Keeps a proposal, with what the person changed in it: a skill's name, when it's
    /// for and how, or a note's text.
    pub fn keep_proposal(&mut self, p: &Proposal) -> Value {
        let id = self.id("app.proposal_keep");
        self.proposals.retain(|q| q.id != p.id);
        let changed = if p.kind == "skill" {
            json!({"skill": {"name": p.name.trim(), "description": p.description.trim(), "body": p.body}})
        } else if p.kind == "fix" {
            json!({"fix": {"body": p.body}})
        } else {
            json!({"note": {"text": p.text.trim()}})
        };
        let mut args = changed;
        args["id"] = json!(p.id);
        json!({"t": "cmd", "id": id, "name": "proposal.keep", "args": args})
    }

    pub fn drop_proposal(&mut self, proposal: &str) -> Value {
        let id = self.id("app.proposal_drop");
        self.proposals.retain(|q| q.id != proposal);
        json!({"t": "cmd", "id": id, "name": "proposal.drop", "args": {"id": proposal}})
    }

    /// Undoes a note or a fix that was kept: the note is forgotten, the skill put back.
    pub fn undo_proposal(&mut self, proposal: &str) -> Value {
        let id = self.id("app.proposal_undo");
        for a in self.activity.iter_mut().filter(|a| a.proposal == proposal) {
            a.undo = false;
        }
        json!({"t": "cmd", "id": id, "name": "proposal.undo", "args": {"id": proposal}})
    }

    /// Asks an agent to look over its past chats and propose skills and notes, as a task.
    pub fn ask_proposals(&mut self, agent: &str) -> Value {
        let id = self.id("app.proposal_ask");
        json!({"t": "cmd", "id": id, "name": "proposal.ask", "args": {"agent": agent}})
    }

    /// Asks the instance for a one-time code that adds a phone; the core gives it back with
    /// the QR code's text.
    pub fn create_link(&mut self) -> Value {
        let id = self.id("app.link");
        self.link = None;
        self.joined = None;
        json!({"t": "cmd", "id": id, "name": "link.create"})
    }

    /// Asks whether phones reach the instance in this app over the network, or with `on`,
    /// lets them or stops them. Turning them off takes the code away, since phones can't
    /// use it.
    pub fn set_phones(&mut self, on: Option<bool>) -> Value {
        let id = self.id("app.phones");
        let args = match on {
            Some(on) => {
                if !on {
                    self.link = None;
                }
                json!({"on": on})
            }
            None => json!({}),
        };
        json!({"t": "cmd", "id": id, "name": "instance.phones", "args": args})
    }

    /// Asks which push relay the instance sends iPhone notifications through, or with
    /// `url`, has it use that one (the owner only; an empty one stops it).
    pub fn set_relay(&mut self, url: Option<&str>) -> Value {
        let id = self.id("app.relay");
        let args = match url {
            Some(url) => json!({"url": url}),
            None => json!({}),
        };
        json!({"t": "cmd", "id": id, "name": "instance.relay", "args": args})
    }

    /// Reads everyone with an account, the invites still open and the newest of the people
    /// log, for the People page.
    pub fn load_people(&mut self) -> Vec<Value> {
        let people = self.id("app.people");
        let invites = self.id("app.invites");
        // Not "app.people…", which is user.list's.
        let log = self.id("app.plog");
        vec![
            json!({"t": "cmd", "id": people, "name": "user.list", "args": {}}),
            json!({"t": "cmd", "id": invites, "name": "invite.list", "args": {}}),
            json!({"t": "cmd", "id": log, "name": "people.log", "args": {"limit": 30}}),
        ]
    }

    /// Makes an invite that gives `role` (member or admin), good for `uses` accounts.
    pub fn create_invite(&mut self, role: &str, uses: i64) -> Value {
        let id = self.id("app.invite_made");
        self.invite_made = None;
        json!({"t": "cmd", "id": id, "name": "invite.create", "args": {"role": role, "uses": uses}})
    }

    pub fn delete_invite(&mut self, invite: &str) -> Value {
        let id = self.id("app.person");
        json!({"t": "cmd", "id": id, "name": "invite.delete", "args": {"invite": invite}})
    }

    /// Makes someone an admin or a member again.
    pub fn set_role(&mut self, user: &str, role: &str) -> Value {
        let id = self.id("app.person");
        json!({"t": "cmd", "id": id, "name": "user.role", "args": {"user": user, "role": role}})
    }

    /// The most computers anyone may have awake at once.
    pub const COMPUTERS_MOST: i64 = 8;

    /// Lets `user` have `most` computers awake at once, from 0 to 8: the owner's, on
    /// People. None where it's already that, or out of range.
    pub fn set_person_computers(&mut self, user: &str, most: i64) -> Option<Value> {
        if !(0..=Self::COMPUTERS_MOST).contains(&most) {
            return None;
        }
        let p = self.people.iter_mut().find(|p| p.id == user)?;
        if p.computers == Some(most) {
            return None;
        }
        p.computers = Some(most);
        let id = self.id("app.person");
        Some(
            json!({"t": "cmd", "id": id, "name": "user.computers", "args": {"user": user, "most": most}}),
        )
    }

    /// Makes a link that sets a new password for `user`, whose name is `username`.
    pub fn reset_password(&mut self, user: &str, username: &str) -> Value {
        let id = self.id(&format!("app.reset:{username}"));
        self.reset_made = None;
        json!({"t": "cmd", "id": id, "name": "password.reset", "args": {"user": user}})
    }

    /// Removes someone, and everything of theirs.
    pub fn remove_person(&mut self, user: &str) -> Value {
        let id = self.id("app.person");
        json!({"t": "cmd", "id": id, "name": "user.remove", "args": {"user": user}})
    }

    /// Deletes the person's own account and everything of theirs. The instance refuses
    /// the owner's.
    pub fn delete_account(&mut self) -> Value {
        let id = self.id("app.account_delete");
        json!({"t": "cmd", "id": id, "name": "account.delete", "args": {}})
    }

    /// Reads the person's devices from the cache.
    pub fn load_devices(&mut self) -> Value {
        json!({"t": "core.get", "id": "app.devices", "what": "devices"})
    }

    /// Asks the instance for the person's devices, with when each was last connected.
    pub fn list_devices(&mut self) -> Value {
        let id = self.id("app.device_list");
        json!({"t": "cmd", "id": id, "name": "device.list"})
    }

    /// The person's yes or no, here, to a device asking to be added. It stops being
    /// asked at once; the other devices stop with link.answered.
    pub fn answer_ask(&mut self, ask: &str, allow: bool) -> Value {
        self.asks.retain(|a| a.id != ask);
        let id = self.id("app.link_answer");
        json!({"t": "cmd", "id": id, "name": "link.answer", "args": {"ask": ask, "allow": allow}})
    }

    /// The asks still waiting, the ones that ran out let go.
    pub fn open_asks(&mut self) -> Vec<LinkAsk> {
        let now = now_ms();
        self.asks.retain(|a| a.expires > now);
        self.asks.clone()
    }

    /// Adds this computer to an account with a code another device shows: its QR code's
    /// text, the link, or the code to paste. It waits for a yes on that device.
    pub fn use_code(&mut self, text: &str) -> Value {
        self.logging_in = true;
        self.login_error = None;
        self.adding = None;
        self.ask_on.clear();
        let mut f =
            json!({"t": "link", "id": "app.add", "qr": text.trim(), "device": this_device()});
        // A link code that makes the owner names them; any other code ignores it.
        if let Some(name) = my_username() {
            f["username"] = json!(name);
        }
        f
    }

    /// What the check says while this device waits, in parts so the app can set the
    /// names apart: before them, the names (joined with " or "), and after. "Say yes in
    /// loom on" the apps when one is connected, else "Open loom on" them "and say yes".
    /// At most two are named, the one that made the code first.
    pub fn ask_on_words(&self) -> (&'static str, Vec<String>, &'static str) {
        let names: Vec<String> = self.ask_on.iter().take(2).map(|(n, _)| n.clone()).collect();
        if names.is_empty() {
            return (
                "Say yes in loom on your other device",
                names,
                " if it shows the same four digits",
            );
        }
        if self.ask_on.iter().any(|(_, online)| *online) {
            (
                "Say yes in loom on ",
                names,
                " if it shows the same four digits",
            )
        } else {
            (
                "Open loom on ",
                names,
                " and say yes if it shows the same four digits",
            )
        }
    }

    /// How much of the wait is left, from 1 down to 0, for the bar under the check.
    pub fn adding_left(&self) -> f32 {
        let Some((_, expires)) = self.adding else {
            return 0.0;
        };
        let whole = (expires - self.adding_since).max(1);
        ((expires - now_ms()) as f32 / whole as f32).clamp(0.0, 1.0)
    }

    /// Stops waiting for a yes on the other device.
    pub fn cancel_adding(&mut self) -> Value {
        self.adding = None;
        self.logging_in = false;
        json!({"t": "link.cancel"})
    }

    /// The first password of an account a link code made, which has none.
    pub fn set_password(&mut self, password: &str) -> Value {
        self.password_error = None;
        let id = self.id("app.password_set");
        json!({"t": "cmd", "id": id, "name": "password.set", "args": {"password": password}})
    }

    /// Signs one of the person's devices out, for good: its token stops working.
    pub fn revoke_device(&mut self, device: &str) -> Value {
        let id = self.id("app.device_revoke");
        json!({"t": "cmd", "id": id, "name": "device.revoke", "args": {"device": device}})
    }

    /// Asks for the person's routines.
    pub fn load_routines(&mut self) -> Value {
        let id = self.id("app.routines");
        json!({"t": "cmd", "id": id, "name": "routine.list"})
    }

    /// Saves a routine, new (`id` empty) or changed.
    pub fn save_routine(&mut self, f: &RoutineForm) -> Value {
        let cmd = self.id("app.routine_put");
        let mut args = json!({"name": f.name.trim(), "agent": f.agent, "prompt": f.prompt, "schedule": f.schedule, "notify": f.notify, "on": f.on, "catch_up": f.catch_up, "webhook": f.webhook});
        if !f.post.is_empty() {
            args["post"] = json!(f.post);
        }
        if !f.id.is_empty() {
            args["id"] = json!(f.id);
        }
        if let Some(flow) = &f.flow {
            args["flow"] = flow
                .iter()
                .map(|s| json!({"name": s.name, "agent": s.agent, "prompt": s.prompt, "after": s.after}))
                .collect();
        }
        if let Some(event) = &f.event {
            args["event"] = event.clone();
        }
        args["gate"] = f.gate_json();
        args["script_only"] = json!(f.script_only);
        args["model"] = json!(f.model);
        args["effort"] = json!(f.effort);
        json!({"t": "cmd", "id": cmd, "name": "routine.put", "args": args})
    }

    /// Runs the routine form's script once as a test (`routine.test`): routine `f.id`'s,
    /// or one not kept yet, as it's typed. Nothing of it is kept.
    pub fn test_routine(&mut self, f: &RoutineForm) -> Value {
        let cmd = self.id("app.routine_test");
        self.routine_test_id = cmd.clone();
        self.routine_test = Some(RoutineTest {
            status: "running".into(),
            ..RoutineTest::default()
        });
        let mut args =
            json!({"gate": f.gate_json(), "agent": f.agent, "script_only": f.script_only});
        if !f.id.is_empty() {
            args["id"] = json!(f.id);
        }
        json!({"t": "cmd", "id": cmd, "name": "routine.test", "args": args})
    }

    /// Asks for what routine `id`'s script keeps between runs (`routine.state`).
    pub fn load_routine_state(&mut self, id: &str) -> Value {
        let cmd = self.id("app.routine_state");
        json!({"t": "cmd", "id": cmd, "name": "routine.state", "args": {"id": id}})
    }

    /// Takes key `key` out of routine `id`'s state.
    pub fn forget_routine_state(&mut self, id: &str, key: &str) -> Value {
        let cmd = self.id("app.routine_state");
        json!({"t": "cmd", "id": cmd, "name": "routine.state", "args": {"id": id, "set": {key: Value::Null}}})
    }

    /// Asks for the routine flows running.
    pub fn load_flows(&mut self) -> Value {
        let id = self.id("app.flows");
        json!({"t": "cmd", "id": id, "name": "flow.list"})
    }

    /// Stops routine `id`'s running flow.
    pub fn stop_flow(&mut self, id: &str) -> Value {
        let cmd = self.id("app.routine_stop");
        json!({"t": "cmd", "id": cmd, "name": "routine.stop", "args": {"id": id}})
    }

    /// Asks for routine `id`'s versions (LOO-455).
    pub fn load_routine_versions(&mut self, id: &str) -> Value {
        let cmd = self.id("app.routine_versions");
        json!({"t": "cmd", "id": cmd, "name": "routine.revisions", "args": {"id": id}})
    }

    /// Roll back, on one of the open routine's versions: the routine as that version
    /// had it, as a new version.
    pub fn roll_back_routine(&mut self, revision: i64) -> Option<Value> {
        let id = self.routine_runs_for.clone()?;
        let cmd = self.id("app.routine_rollback");
        Some(
            json!({"t": "cmd", "id": cmd, "name": "routine.rollback", "args": {"id": id, "revision": revision}}),
        )
    }

    /// Asks for routine `id`'s runs, and keeps them fresh while it's open; `None` when
    /// no routine is open, which forgets them.
    pub fn load_routine_runs(&mut self, id: Option<&str>) -> Option<Value> {
        if self.routine_runs_for.as_deref() != id {
            self.routine_runs.clear();
            self.routine_versions.clear();
            self.routine_state.clear();
            self.routine_test = None;
            self.routine_test_id.clear();
        }
        self.routine_runs_for = id.map(String::from);
        let id = id?;
        let cmd = self.id("app.runs_of_routine");
        Some(
            json!({"t": "cmd", "id": cmd, "name": "routine.runs", "args": {"id": id, "limit": 100}}),
        )
    }

    /// Asks when `schedule` (as `routine.put` takes it) would run next, for the routine
    /// form's "Next", and what it would cost with the form's gate, agent and Script
    /// only, unless that's what it last asked. A null schedule forgets them.
    pub fn ask_schedule_next(
        &mut self,
        schedule: &Value,
        gate: &Value,
        agent: &str,
        script_only: bool,
    ) -> Option<Value> {
        let mut args = json!({"schedule": schedule, "gate": gate, "script_only": script_only});
        if !agent.is_empty() {
            args["agent"] = json!(agent);
        }
        if args == self.schedule_next_for {
            return None;
        }
        // Only the cost changed: the times stay while it's asked again.
        if self.schedule_next_for.get("schedule") != Some(schedule) {
            self.schedule_next.clear();
        }
        self.schedule_next_for = args.clone();
        if schedule.is_null() {
            self.schedule_next.clear();
            self.schedule_estimate = gates::Estimate::default();
            self.schedule_next_id.clear();
            return None;
        }
        let cmd = self.id("app.schedule_next");
        self.schedule_next_id = cmd.clone();
        Some(json!({"t": "cmd", "id": cmd, "name": "routine.next", "args": args}))
    }

    /// Asks when each routine runs from `from` up to `to` (Unix ms), for the week on the
    /// Routines page, and asks again whenever the routines change.
    pub fn load_routine_week(&mut self, from: i64, to: i64) -> Value {
        if self.routine_week_span != (from, to) {
            self.routine_week.clear();
        }
        self.routine_week_span = (from, to);
        let cmd = self.id("app.calendar_routines");
        self.routine_week_id = cmd.clone();
        json!({"t": "cmd", "id": cmd, "name": "routine.calendar", "args": {"from": from, "to": to}})
    }

    /// A press in a view that the instance does (protocol.md, "Views"): one of its
    /// actions that wakes the agent or runs a routine, what a handler of its logic
    /// heard, from which node, with what value, or a kept field's new value.
    pub fn view_action(
        &mut self,
        message: &str,
        view: &str,
        action: &str,
        value: Value,
        node: &str,
    ) -> Value {
        let cmd = self.id("app.view_action");
        let part = |k: &str| value.get(k).cloned().unwrap_or(Value::Null);
        let (name, args) = if action == "event" {
            (
                "view.event",
                json!({"message": message, "view": view, "node": part("node"), "handler": part("handler"), "value": part("value")}),
            )
        } else if action == "keep" {
            (
                "view.keep",
                json!({"message": message, "view": view, "name": part("name"), "value": part("value")}),
            )
        } else {
            // The node pressed: a form sent to the agent is the view's answer, which it
            // keeps, locked (docs/agents-that-do-things.md, "An answer stays on its card").
            let mut args =
                json!({"message": message, "view": view, "action": action, "value": value});
            if !node.is_empty() {
                args["node"] = json!(node);
            }
            ("view.action", args)
        };
        json!({"t": "cmd", "id": cmd, "name": name, "args": args})
    }

    /// Files the person picked, dropped or pasted into view `view` of `message`, for
    /// what `spec` says takes them: each goes up as the composer's do, and once they're
    /// all up, they're in `views_given`. The frames that send them.
    pub fn view_upload(
        &mut self,
        message: &str,
        view: &str,
        spec: Value,
        paths: Vec<String>,
    ) -> Vec<Value> {
        let batch = self.id("app.view.up");
        let frames = paths
            .iter()
            .enumerate()
            .map(|(i, p)| json!({"t": "file.upload", "id": format!("{batch}:{i}"), "path": p}))
            .collect();
        let got = vec![None; paths.len()];
        self.view_uploads.insert(
            batch,
            ViewUpload {
                message: message.to_string(),
                view: view.to_string(),
                spec,
                paths,
                got,
                failed: 0,
            },
        );
        frames
    }

    /// What a view's files that are up are sent as (docs/weft-spec.md, "Files"), as
    /// what takes them says: its logic's handler hears them (`view.event`), a field
    /// the view keeps keeps them (`view.keep`), a box without a script sends its
    /// action with them, to the agent (`view.action`) or as the person's answer
    /// (`send`). A form's field holds them until the form is sent: nothing yet.
    pub fn view_given(&mut self, u: &ViewUpload) -> Option<Value> {
        let files = Value::Array(u.files());
        let node = s(&u.spec, "node");
        let (message, view) = (u.message.as_str(), u.view.as_str());
        match crate::weft::FilesTo::of(u.spec.get("to").unwrap_or(&Value::Null))? {
            crate::weft::FilesTo::Handler(h) => Some(self.view_action(
                message,
                view,
                "event",
                json!({"node": node, "handler": h, "value": files}),
                "",
            )),
            crate::weft::FilesTo::Keep(k) => Some(self.view_action(
                message,
                view,
                "keep",
                json!({"name": k, "value": files}),
                "",
            )),
            crate::weft::FilesTo::Form => None,
            crate::weft::FilesTo::Action(a, value) if a == "agent" => {
                let cmd = self.id("app.view_action");
                Some(
                    json!({"t": "cmd", "id": cmd, "name": "view.action", "args": {"message": message, "view": view, "action": a, "value": value, "node": node, "files": files}}),
                )
            }
            crate::weft::FilesTo::Action(a, value) if a == "reply" => {
                // Its words, or the files' names.
                let words = match value.as_str().map(str::trim) {
                    Some(w) if !w.is_empty() => w.to_string(),
                    _ => u
                        .files()
                        .iter()
                        .map(|f| s(f, "name"))
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                self.send_choice(
                    &words,
                    json!({"message": message, "view": view, "node": node, "files": files}),
                )
            }
            crate::weft::FilesTo::Action(..) => None,
        }
    }

    /// The person's Allow, or Not now, on a view's ask to read `host` (protocol.md,
    /// "Views"): `view.allow`.
    pub fn view_allow(&mut self, message: &str, view: &str, host: &str, allow: bool) -> Value {
        let cmd = self.id("app.view_allow");
        json!({"t": "cmd", "id": cmd, "name": "view.allow", "args": {"message": message, "view": view, "host": host, "allow": allow}})
    }

    /// Which views with logic or data from outside are on screen (protocol.md, "Views"),
    /// for the instance's timers and live data: `view.watch`, when that's not what it
    /// was told last. Only while connected; it's told again after each reconnect.
    pub fn watch_views(&mut self, views: &BTreeSet<crate::weft::logic::Shown>) -> Option<Value> {
        if self.conn != Some(Conn::Live) {
            return None;
        }
        let same = match &self.watched {
            Some(w) => w == views,
            None => views.is_empty(),
        };
        if same {
            return None;
        }
        self.watched = Some(views.clone());
        let list: Vec<Value> = views
            .iter()
            .map(|(message, view)| json!({"message": message, "view": view}))
            .collect();
        let cmd = self.id("app.view_watch");
        Some(json!({"t": "cmd", "id": cmd, "name": "view.watch", "args": {"views": list}}))
    }

    /// What the instance was told last of the views on screen, if anything.
    pub fn watched(&self) -> Option<&BTreeSet<crate::weft::logic::Shown>> {
        self.watched.as_ref()
    }

    /// This server's chat isn't on screen any more: none of its views are.
    pub fn unwatch(&mut self) -> Option<Value> {
        self.watch_views(&BTreeSet::new())
    }

    /// A form in a view the instance refused (`view.invalid`, protocol.md "Views"): the
    /// view, wherever this app shows it, draws each field that isn't right with its
    /// words under it, until the field changes.
    fn view_invalid(&mut self, f: &Value) {
        self.refusals += 1;
        let invalid = std::sync::Arc::new(crate::weft::Invalid::of(f, self.refusals));
        let (message, view, app) = (s(f, "message"), s(f, "view"), s(f, "app"));
        if !app.is_empty() {
            if let Some(o) = self.apps.open.as_mut().filter(|o| o.app.id == app) {
                o.invalid = Some(invalid);
            }
            return;
        }
        let mark = |blocks: &mut [Block]| {
            for b in blocks.iter_mut() {
                if b.view.as_ref().is_some_and(|v| v.id == view) {
                    b.invalid = Some(invalid.clone());
                }
            }
        };
        for m in self.messages.iter_mut().filter(|m| m.id == message) {
            mark(&mut m.blocks);
        }
        for p in self.pins.iter_mut().filter(|p| p.message.id == message) {
            mark(&mut p.message.blocks);
        }
        if let Some(blocks) = self.live.get_mut(&message) {
            mark(blocks);
        }
        self.dirty.insert(List::Messages);
    }

    /// A view changed by its logic or its data (`view.changed`): its new tree, state or
    /// data in the message it's in, kept as it is, open or still being written.
    fn view_changed(&mut self, f: &Value) {
        let (message, view) = (s(f, "message"), s(f, "view"));
        // The message's copies (the chat, pins, a reply being written) that show the
        // same view get the same new one, built once.
        let mut made: Vec<(u64, std::sync::Arc<crate::weft::View>)> = Vec::new();
        let mut change = |blocks: &mut [Block]| {
            for b in blocks.iter_mut() {
                let Some(v) = b.view.as_ref().filter(|v| v.id == view) else {
                    continue;
                };
                // A form refused before it changed isn't shown refused again when its
                // view is drawn afresh: the view on screen keeps what it took.
                b.invalid = None;
                if let Some((_, new)) = made.iter().find(|(sum, _)| *sum == v.sum) {
                    b.view = Some(new.clone());
                    continue;
                }
                if let Some(new) = v.changed(f) {
                    let new = std::sync::Arc::new(new);
                    made.push((v.sum, new.clone()));
                    b.view = Some(new);
                }
            }
        };
        for m in self.messages.iter_mut().filter(|m| m.id == message) {
            change(&mut m.blocks);
        }
        for p in self.pins.iter_mut().filter(|p| p.message.id == message) {
            change(&mut p.message.blocks);
        }
        if let Some(blocks) = self.live.get_mut(&message) {
            change(blocks);
        }
    }

    pub fn run_routine(&mut self, id: &str) -> Value {
        let cmd = self.id("app.routine_run");
        json!({"t": "cmd", "id": cmd, "name": "routine.run", "args": {"id": id}})
    }

    pub fn delete_routine(&mut self, id: &str) -> Value {
        let cmd = self.id("app.routine_delete");
        json!({"t": "cmd", "id": cmd, "name": "routine.delete", "args": {"id": id}})
    }

    /// Asks for the person's rules on what agents touch.
    pub fn load_rules(&mut self) -> Value {
        let id = self.id("app.rules_list");
        json!({"t": "cmd", "id": id, "name": "rule.list"})
    }

    /// Adds a rule, or changes one with an `id` in `args`. `rules.updated` brings the list.
    pub fn put_rule(&mut self, args: Value) -> Value {
        let id = self.id("app.rule_put");
        json!({"t": "cmd", "id": id, "name": "rule.put", "args": args})
    }

    pub fn delete_rule(&mut self, rule: &str) -> Value {
        self.rules.retain(|r| r.id != rule);
        let id = self.id("app.rule_delete");
        json!({"t": "cmd", "id": id, "name": "rule.delete", "args": {"id": rule}})
    }

    /// Asks what an action would get, for the what-if: `args` as rule.check takes them.
    pub fn check_rule(&mut self, args: Value) -> Value {
        self.what_if = None;
        let id = self.id("app.rule_check");
        json!({"t": "cmd", "id": id, "name": "rule.check", "args": args})
    }

    /// Asks for the person's agent defaults.
    pub fn load_defaults(&mut self) -> Value {
        let id = self.id("app.defaults_get");
        json!({"t": "cmd", "id": id, "name": "defaults.get"})
    }

    /// Changes the person's agent defaults: the fields in `args`, the rest as they are.
    pub fn put_defaults(&mut self, args: Value) -> Value {
        let id = self.id("app.defaults_put");
        json!({"t": "cmd", "id": id, "name": "defaults.put", "args": args})
    }

    /// The defaults came: every agent follows them anew. `fresh` shows their
    /// instructions on the Defaults page, as they also are when they changed.
    fn take_defaults(&mut self, d: &Value, fresh: bool) {
        let now = Defaults::of(d);
        if fresh || now.instructions != self.defaults.instructions {
            self.defaults_came = true;
        }
        if now != self.defaults {
            self.defaults = now;
            self.dirty.insert(List::Agents);
        }
    }

    pub fn load_profile(&mut self) -> Value {
        let id = self.id("app.profile_get");
        json!({"t": "cmd", "id": id, "name": "profile.get"})
    }

    pub fn save_profile(&mut self, text: &str) -> Value {
        let id = self.id("app.profile_put");
        json!({"t": "cmd", "id": id, "name": "profile.put", "args": {"text": text}})
    }

    /// Asks for what the selected agent remembers, for the memory page.
    pub fn load_notes(&mut self) -> Option<Value> {
        let agent = self.selected.clone()?;
        let id = self.id("app.memory_list");
        Some(
            json!({"t": "cmd", "id": id, "name": "memory.list", "args": {"agent": agent, "limit": 500}}),
        )
    }

    /// Adds a note for the selected agent, or for all of them.
    pub fn add_note(&mut self, text: &str, shared: bool) -> Option<Value> {
        let agent = if shared {
            String::new()
        } else {
            self.selected.clone()?
        };
        let id = self.id("app.memory_put");
        Some(
            json!({"t": "cmd", "id": id, "name": "memory.put", "args": {"text": text.trim(), "agent": agent}}),
        )
    }

    pub fn delete_note(&mut self, note: i64) -> Value {
        let id = self.id("app.memory_delete");
        json!({"t": "cmd", "id": id, "name": "memory.delete", "args": {"id": note}})
    }

    /// Asks for the selected agent's activity, for the activity page.
    pub fn load_activity(&mut self) -> Option<Value> {
        let agent = self.selected.clone()?;
        self.activity.clear();
        let id = self.id("app.activity");
        Some(
            json!({"t": "cmd", "id": id, "name": "activity.list", "args": {"agent": agent, "limit": 200}}),
        )
    }

    /// Asks for the selected agent's activity log as CSV, to save.
    pub fn export_activity(&mut self) -> Option<Value> {
        let agent = self.selected.clone()?;
        let id = self.id("app.actexport");
        Some(json!({"t": "cmd", "id": id, "name": "activity.export", "args": {"agent": agent}}))
    }

    /// Who made a revision, as the edit page says it.
    pub fn made_by(&self, by: &str) -> String {
        if let Some(a) = self.agent(by) {
            return a.name.clone();
        }
        if by.starts_with("a_") {
            return "An agent".into();
        }
        "You".into()
    }

    /// Pins the open agent to the top of the list, or takes its pin off.
    pub fn pin_agent(&mut self, pinned: bool) -> Option<Value> {
        let agent = self.selected.clone()?;
        let id = self.id("app.pin_agent");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.pin", "args": {"agent": agent, "pinned": pinned}}),
        )
    }

    /// Mutes an agent's sounds on every device and in push, or unmutes them.
    pub fn mute_agent(&mut self, agent: &str, muted: bool) -> Value {
        let id = self.id("app.mute_agent");
        json!({"t": "cmd", "id": id, "name": "agent.mute", "args": {"agent": agent, "muted": muted}})
    }

    /// Hides an agent in the sidebar, or shows it again.
    pub fn hide_agent(&mut self, agent: &str, hidden: bool) -> Value {
        let id = self.id("app.hide_agent");
        json!({"t": "cmd", "id": id, "name": "agent.hide", "args": {"agent": agent, "hidden": hidden}})
    }

    /// Makes a sidebar folder, with `agent` in it once it's made. `made_folder` says
    /// which it is, so the app can have it named.
    pub fn new_folder(&mut self, name: &str, agent: Option<&str>) -> Value {
        self.folder_for = agent.map(str::to_string);
        let id = self.id("app.folder_new");
        json!({"t": "cmd", "id": id, "name": "group.create", "args": {"name": name}})
    }

    /// Renames a sidebar folder. A blank name keeps the one it has.
    pub fn rename_folder(&mut self, folder: &str, name: &str) -> Option<Value> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        for sec in Rc::make_mut(&mut self.sidebar).iter_mut() {
            if let SidePart::Folder { id, name: n, .. } = &mut sec.part {
                if id == folder {
                    *n = name.to_string();
                }
            }
        }
        let id = self.id("app.folder");
        Some(
            json!({"t": "cmd", "id": id, "name": "group.update", "args": {"group": folder, "name": name}}),
        )
    }

    /// Opens or shuts a sidebar folder, at once here, and on every device of the person's.
    pub fn collapse_folder(&mut self, folder: &str, collapsed: bool) -> Value {
        for sec in Rc::make_mut(&mut self.sidebar).iter_mut() {
            if let SidePart::Folder {
                id, collapsed: c, ..
            } = &mut sec.part
            {
                if id == folder {
                    *c = collapsed;
                }
            }
        }
        let id = self.id("app.folder");
        json!({"t": "cmd", "id": id, "name": "group.update", "args": {"group": folder, "collapsed": collapsed}})
    }

    /// Deletes a sidebar folder. Its agents stay, out of any folder.
    pub fn delete_folder(&mut self, folder: &str) -> Value {
        let id = self.id("app.folder");
        json!({"t": "cmd", "id": id, "name": "group.delete", "args": {"group": folder}})
    }

    /// Sets an agent's permission mode, or with None, has it follow the default.
    pub fn set_permission(&mut self, agent: &str, permission: Option<&str>) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.permission = permission.unwrap_or_default().to_string();
        let id = self.id("app.permission");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "permission": permission}}),
        )
    }

    /// Sets what a message to an agent while it's busy does, queue or steer, or with
    /// None, has it follow the default.
    pub fn set_busy(&mut self, agent: &str, busy: Option<&str>) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.busy = busy.unwrap_or_default().to_string();
        let id = self.id("app.busy");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "busy": busy}}),
        )
    }

    /// Sets how many workers an agent runs at once, "1" to "5", or with None, has it
    /// follow the default.
    pub fn set_workers(&mut self, agent: &str, n: Option<&str>) -> Option<Value> {
        let n = n.and_then(|v| v.parse::<i64>().ok());
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.workers = n;
        self.workers_stale.insert(agent.to_string());
        let id = self.id("app.busy");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "workers": n}}),
        )
    }

    /// Sets the tokens an agent's workers may use a day, a number or no limit, or with
    /// None, has it follow the default.
    pub fn set_worker_budget(&mut self, agent: &str, tokens: Option<Budget>) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.worker_budget = tokens;
        self.workers_stale.insert(agent.to_string());
        let id = self.id("app.busy");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "worker_budget": tokens.map(Budget::json)}}),
        )
    }

    /// Sets whether an agent's program suggests the person's next message, "on" or
    /// "off", or with None, has it follow the default.
    pub fn set_suggest(&mut self, agent: &str, suggest: Option<&str>) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        let on = suggest.map(|s| s == "on");
        a.suggest = on;
        let id = self.id("app.suggest");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "suggest": on}}),
        )
    }

    /// Sets an agent's backup program: a program, "none" for none, or with None, the
    /// person's default.
    pub fn set_backup(&mut self, agent: &str, backup: Option<&str>) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.backup = backup.unwrap_or_default().to_string();
        let id = self.id("app.backup");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "backup": backup}}),
        )
    }

    /// The program the open chat runs on: the one it was moved to, or its agent's own.
    pub fn chat_program(&self) -> Option<String> {
        self.program_for(self.selected.as_deref()?, self.conversation())
    }

    fn program_for(&self, agent: &str, conversation: Option<String>) -> Option<String> {
        let agent = self.agent(agent)?;
        let moved = conversation
            .and_then(|id| self.conversations.iter().find(|c| c.id == id))
            .and_then(|c| c.program.clone());
        Some(moved.unwrap_or_else(|| agent.program.clone()))
    }

    /// An editor opened from the roster must not retarget the chat behind it.
    fn editor_chat(&self) -> Option<String> {
        let agent = self.editing.as_deref()?;
        if self.selected == self.editing && self.open_room.is_none() {
            self.conversation()
        } else {
            self.chat_of(agent)
        }
    }

    pub fn editor_program(&self) -> Option<String> {
        self.program_for(self.editing.as_deref()?, self.editor_chat())
    }

    /// Moves the edited agent's chat to another program.
    pub fn move_chat(&mut self, program: &str) -> Option<Value> {
        let conversation = self.editor_chat()?;
        if self.editor_program().as_deref() == Some(program) {
            return None;
        }
        let id = self.id("app.move");
        Some(
            json!({"t": "cmd", "id": id, "name": "conversation.move", "args": {"conversation": conversation, "program": program}}),
        )
    }

    #[cfg(test)]
    pub fn follow_config(&mut self, agent: &str, option: &str) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.config.retain(|(k, _)| k != option);
        let id = self.id("app.config");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "config": {option: null}}}),
        )
    }

    #[cfg(test)]
    pub fn set_config(&mut self, agent: &str, option: &str, value: &str) -> Option<Value> {
        let a = Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)?;
        a.config.retain(|(k, _)| k != option);
        a.config.push((option.to_string(), value.to_string()));
        let id = self.id("app.config");
        Some(
            json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "config": {option: value}}}),
        )
    }

    /// Stops the one reply `message` while it's going, as its Stop in a group chat
    /// does where several answer at once.
    pub fn cancel_reply_run(&self, message: &str) -> Option<Value> {
        let run = self
            .runs
            .iter()
            .find(|r| !r.quiet && r.message == message)?;
        Some(json!({"t": "cancel", "run": run.id}))
    }

    /// How many replies are going in the shown chat.
    pub fn answering(&self) -> usize {
        let Some(conversation) = self.conversation() else {
            return 0;
        };
        self.runs
            .iter()
            .filter(|r| !r.quiet && r.conversation == conversation)
            .count()
    }

    /// Stops every reply going in the shown chat: one in an agent's chat, each
    /// member's in a group chat where several answer at once.
    pub fn cancel(&self) -> Vec<Value> {
        let Some(conversation) = self.conversation() else {
            return Vec::new();
        };
        self.runs
            .iter()
            .filter(|r| !r.quiet && r.conversation == conversation)
            .map(|r| json!({"t": "cancel", "run": r.id}))
            .collect()
    }

    /// Whether the agent is answering in the shown chat, so the button stops it. A
    /// routine's quiet run isn't shown, so it isn't stopped from here.
    pub fn busy(&self) -> bool {
        let conversation = self.conversation();
        self.runs
            .iter()
            .any(|r| !r.quiet && Some(&r.conversation) == conversation.as_ref())
    }
}

fn device_name() -> String {
    #[cfg(target_os = "macos")]
    {
        // The name the Mac goes by in Sharing settings, such as "Elliot's MacBook".
        if let Ok(out) = std::process::Command::new("scutil")
            .args(["--get", "ComputerName"])
            .output()
        {
            let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if out.status.success() && !name.is_empty() {
                return name;
            }
        }
    }
    pc_name(
        &std::env::var("COMPUTERNAME").unwrap_or_default(),
        &std::env::var("USERNAME").unwrap_or_default(),
    )
}

/// What a Windows PC goes by: its own name, unless that's the one Windows made up
/// (`DESKTOP-7QK3F2`), which no one would know it by, when it's "Trygve's PC".
fn pc_name(computer: &str, user: &str) -> String {
    let made_up = ["DESKTOP-", "LAPTOP-"].iter().any(|p| {
        computer.len() > p.len()
            && computer.starts_with(p)
            && computer[p.len()..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric())
    });
    if computer.is_empty() || made_up {
        if user.is_empty() {
            return "Desktop".into();
        }
        return format!("{user}'s PC");
    }
    computer.to_string()
}

/// A username for this person on a server their link code makes them the owner of:
/// their name on this computer, in what a username takes (a-z, 0-9, _ and -), or none.
fn my_username() -> Option<String> {
    let name = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let name: String = name
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(32)
        .collect();
    (!name.is_empty()).then_some(name)
}

/// Now, in Unix ms.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// The kind of device this app is (protocol.md, "Devices").
pub const DEVICE_KIND: &str = if cfg!(target_os = "macos") {
    "macos"
} else if cfg!(target_os = "linux") {
    "linux"
} else {
    "windows"
};

/// This computer, as a login, a setup or a code that adds it names it.
fn this_device() -> Value {
    json!({"name": device_name(), "kind": DEVICE_KIND})
}

pub fn approve(call: &str, allow: bool, always: bool) -> Value {
    json!({"t": "approve", "call": call, "allow": allow, "always": always})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_message_stays_as_its_mark_and_its_quotes_say_so() {
        let model = Model::new();
        let gone = model.message_of(&json!({
            "id": "m1", "role": "agent", "at": 1, "blocks": [],
            "deleted": {"at": 2, "by": "d_1"}
        }));
        assert!(gone.deleted && !gone.is_empty_reply());
        let quoting = model.message_of(&json!({
            "id": "m2", "role": "person", "at": 3, "blocks": [],
            "reply": {"message": "m1", "role": "agent", "agent": "a_1", "text": "", "deleted": true}
        }));
        assert!(quoting
            .reply
            .is_some_and(|r| r.deleted && r.message == "m1" && r.text.is_empty()));
        let kept = model.message_of(&json!({"id": "m3", "role": "agent", "at": 4, "blocks": []}));
        assert!(!kept.deleted && kept.is_empty_reply());
        let mut model = model;
        let f = model.delete_message("m1");
        assert_eq!(
            (&f["name"], &f["args"]["message"]),
            (&json!("message.delete"), &json!("m1"))
        );
    }

    #[test]
    fn a_table_or_code_makes_a_bubble_take_the_column() {
        // Trygve's message, which stayed a narrow bubble with its words broken letter by
        // letter (LOO-534).
        let trygve = "| | |\n|---|---|\n| From your devices (over Tailscale) | 443 (HTTPS). Just use `https://trygveserver.tail47a1b2.ts.net` |\n| T3 itself, inside the server | 3773, on `127.0.0.1` (localhost) only |";
        assert!(wide_words(trygve));
        // As the person bubble has it, each line break kept.
        assert!(wide_words(&trygve.replace('\n', "  \n")));
        assert!(wide_words(
            "Run this:\n\n```\ncurl -fsSL https://example.com\n```"
        ));
        assert!(!wide_words("Just words, with a | pipe and `code`."));
        // A table written inside a code block is the code block's.
        assert!(wide_words("```\n| a | b |\n|---|---|\n```"));
    }

    #[test]
    fn a_table_in_a_reply_is_its_own_piece_with_its_cells_as_words() {
        let md = "Here are the builds:\n\n| Build | Time |\n|---|:--:|\n| **main** | 14:02 |\n| fix\\|x | `3 s` |\n\nAll green.\n\n```\n| not | a table |\n|---|---|\n```";
        let ps = pieces(md);
        assert_eq!(ps.len(), 3);
        assert_eq!(ps[0], Piece::Words("Here are the builds:\n".into()));
        let Piece::Table { markdown, rows } = &ps[1] else {
            panic!("no table: {ps:?}")
        };
        assert!(
            markdown.starts_with("| Build | Time |") && markdown.ends_with("| fix\\|x | `3 s` |")
        );
        assert_eq!(
            rows,
            &vec![
                vec!["Build".to_string(), "Time".into()],
                vec!["main".into(), "14:02".into()],
                vec!["fix|x".into(), "3 s".into()],
            ]
        );
        assert!(
            matches!(&ps[2], Piece::Words(w) if w.contains("All green.") && w.contains("| not | a table |"))
        );
        assert_eq!(table_rows(rows), "2 rows");
        // Words with no table are one piece, as they were.
        assert_eq!(pieces("a | b"), vec![Piece::Words("a | b".into())]);
    }

    #[test]
    fn a_table_copies_as_csv_markdown_or_text() {
        let rows = vec![
            vec!["Name".to_string(), "Note".into()],
            vec!["Ada".into(), "says \"hi\", twice".into()],
            vec!["Bo".into(), "a|b".into()],
        ];
        assert_eq!(
            table_copy(&rows, TableAs::Csv),
            "Name,Note\r\nAda,\"says \"\"hi\"\", twice\"\r\nBo,a|b"
        );
        assert_eq!(
            table_copy(&rows, TableAs::Markdown),
            "| Name | Note |\n| --- | --- |\n| Ada | says \"hi\", twice |\n| Bo | a\\|b |"
        );
        assert_eq!(
            table_copy(&rows, TableAs::Text),
            "Name  Note\nAda   says \"hi\", twice\nBo    a|b"
        );
        assert_eq!(table_rows(&rows[..2]), "1 row");
    }

    #[test]
    fn a_replys_sources_and_links_come_with_it() {
        let m = Model::new().message_of(&json!({
            "id": "m1", "role": "agent", "at": 1, "blocks": [],
            "sources": [
                {"url": "https://a.example/x", "title": "", "site": "a.example"},
                {"url": "https://b.example/y", "title": "B's own", "site": "b.example"}
            ],
            "links": {"https://a.example/x": {"title": "A page", "site": "a.example", "icon": "abc"}}
        }));
        assert_eq!(m.sources.len(), 2);
        assert_eq!(
            m.source_shown(&m.sources[0]),
            ("A page".into(), "a.example".into(), Some("abc".into()))
        );
        assert_eq!(
            m.source_shown(&m.sources[1]),
            ("B's own".into(), "b.example".into(), None)
        );
        assert_eq!(m.link_icons().collect::<Vec<_>>(), vec!["abc"]);
    }

    #[test]
    fn a_link_shows_its_sites_icon_and_a_bare_address_its_pages_title() {
        let mut links = HashMap::new();
        let page = |title: &str, icon: Option<&str>| Link {
            title: title.into(),
            site: "a.example".into(),
            icon: icon.map(Into::into),
            image: None,
        };
        links.insert(
            "https://a.example/x".to_string(),
            page("A page", Some("abc")),
        );
        links.insert("https://a.example/y".to_string(), page("", None));
        let src = |sha: &str| (sha == "abc").then(|| "/icons/abc".to_string());
        let img = "<img src=\"/icons/abc\" width=\"14\" height=\"14\" /> ";
        let none = |_: &str| None;
        let file = |_: &str| String::from("/icons/file");
        let no_thumb = |_: &str| None::<String>;
        let mut inline = Inline {
            links: &links,
            cards: &HashMap::new(),
            icon_src: &src,
            agent: &none,
            file_icon: &file,
            file_thumb: &no_thumb,
            picture: &no_thumb,
        };
        assert_eq!(
            with_link_icons("See https://a.example/x.", &inline),
            format!("See {img}[A page](https://a.example/x).")
        );
        assert_eq!(
            with_link_icons("Read [this](https://a.example/x) now", &inline),
            format!("Read {img}[this](https://a.example/x) now")
        );
        // A long title is cut at a word.
        let mut links = links.clone();
        links.insert(
            "https://a.example/z".to_string(),
            page(
                "GitHub · Change is constant. GitHub keeps you ahead. · GitHub",
                None,
            ),
        );
        inline.links = &links;
        assert_eq!(
            with_link_icons("https://a.example/z", &inline),
            "[GitHub · Change is constant. GitHub keeps you ahead…](https://a.example/z)"
        );
        // Not looked up, or no title: as written.
        assert_eq!(
            with_link_icons("at https://a.example/y and https://c.example/", &inline),
            "at https://a.example/y and https://c.example/"
        );
        // An address ends at a backslash, as in a JSON string, so its link closes; and a
        // backslash in a title stays one (LOO-598).
        let mut escaped = links.clone();
        escaped.insert(
            "https://a.example/a.jpg".to_string(),
            page("a.example/a.jpg\\", None),
        );
        inline.links = &escaped;
        assert_eq!(
            with_link_icons("<img src=\\\"https://a.example/a.jpg\\\" />", &inline),
            "<img src=\\\"[a.example/a.jpg\\\\](https://a.example/a.jpg)\\\" />"
        );
        // Code stays as it is.
        assert_eq!(
            with_link_icons(
                "`https://a.example/x`\n```\nhttps://a.example/x\n```",
                &inline
            ),
            "`https://a.example/x`\n```\nhttps://a.example/x\n```"
        );
    }

    #[test]
    fn a_mention_shows_its_agent_in_its_colour_and_a_file_with_its_icon() {
        let links = HashMap::new();
        // A site's icon by its file, which a picture sent with a message doesn't use: it
        // shows its square copy (LOO-585).
        let src = |sha: &str| (sha == "pic").then(|| "/site-icons/pic".to_string());
        let square = |sha: &str| (sha == "pic").then(|| "/thumbs/pic".to_string());
        let agent =
            |id: &str| (id == "a1").then(|| ("#9c8636".to_string(), "/thread/a1".to_string()));
        let file = |name: &str| format!("/icons/{name}");
        let thumb =
            |url: &str| (url == "loom:file/a1/chart.png").then(|| "/thumbs/chart".to_string());
        let inline = Inline {
            links: &links,
            cards: &HashMap::new(),
            icon_src: &src,
            agent: &agent,
            file_icon: &file,
            file_thumb: &thumb,
            picture: &square,
        };
        // A link to its chat, its thread and its name in it (LOO-301).
        assert_eq!(
            with_link_icons("Ask [@Casper](loom:agent/a1) now", &inline),
            "Ask [<img src=\"/thread/a1\" width=\"14\" height=\"14\" /> \
             <span style=\"color: #9c8636; font-weight: 500\">Casper</span>](loom:agent/a1) now"
        );
        // An agent that's gone is its name, which opens nothing.
        assert_eq!(with_link_icons("[@Old](loom:agent/zz)", &inline), "@Old");
        // A skill from the + menu is its name.
        assert_eq!(
            with_link_icons("[review](loom:skill/review) this", &inline),
            "<span style=\"font-weight: 500\">review</span> this"
        );
        assert_eq!(
            with_link_icons("[hours.md](loom:file/a1/notes%2Fhours.md)", &inline),
            "<img src=\"/icons/hours.md\" width=\"14\" height=\"14\" /> \
             [hours.md](loom:file/a1/notes%2Fhours.md)"
        );
        // A picture sent with a message shows a tiny copy of itself; another file its icon.
        assert_eq!(
            with_link_icons("[cat.png](loom-file:pic) [a.pdf](loom-file:pdf)", &inline),
            "<img src=\"/thumbs/pic\" width=\"14\" height=\"14\" /> [cat.png](loom-file:pic) \
             <img src=\"/icons/a.pdf\" width=\"14\" height=\"14\" /> [a.pdf](loom-file:pdf)"
        );
        // A long name is cut in the middle, its type kept.
        let long = "__ayanami_rei_neon_genesis_evangelion_drawn_by_dino__3c5bf84e6656cd005691551e17c6102b.jpg";
        assert_eq!(
            with_link_icons(&format!("[{long}](loom-file:pic)"), &inline),
            "<img src=\"/thumbs/pic\" width=\"14\" height=\"14\" /> \
             [__ayanami_rei_neon…6102b.jpg](loom-file:pic)"
        );
        // So does a picture a reply names, once its thumbnail is here.
        assert_eq!(
            with_link_icons("[chart.png](loom:file/a1/chart.png)", &inline),
            "<img src=\"/thumbs/chart\" width=\"14\" height=\"14\" /> [chart.png](loom:file/a1/chart.png)"
        );
        // An address sent as plain text stays as written.
        assert_eq!(
            with_link_icons("see <https://a.example/x> [@Old](loom:agent/zz)", &inline),
            "see [https://a.example/x](https://a.example/x) @Old"
        );
    }

    #[test]
    fn a_long_file_name_is_cut_in_the_middle() {
        let long = "__ayanami_rei_neon_genesis_evangelion_drawn_by_dino_dinoartforame__3c5bf84e6656cd005691551e17c6102b.jpg";
        let cut = middle_cut(long, 32);
        assert_eq!(cut, "__ayanami_rei_neon_gen…6102b.jpg");
        assert_eq!(cut.chars().count(), 32);
        assert_eq!(middle_cut("notes.md", 28), "notes.md");
        // No type: its last few characters.
        assert_eq!(
            middle_cut("abcdefghijklmnopqrstuvwxyz0123", 12),
            "abcdef…z0123"
        );
        assert_eq!(
            middle_cut("a very long title for a page", 12),
            "a very…page"
        );
    }

    #[test]
    fn the_composer_sends_its_files_links_and_plain_addresses() {
        let text = "Look image.png https://a.example/x and https://b.example/y.";
        let tokens = vec![
            (5..14, format!("{ATTACH}app.up_1"), "image.png".to_string()),
            (
                15..34,
                format!("{LINK}https://a.example/x"),
                "https://a.example/x".to_string(),
            ),
        ];
        assert_eq!(
            with_mention_links(text, &tokens),
            "Look [image.png] https://a.example/x and <https://b.example/y>."
        );
        // Code, Markdown links and what's already plain stay as they are.
        assert_eq!(
            plain_links("`https://a.example` [x](https://b.example) <https://c.example>\n```\nhttps://d.example\n```"),
            "`https://a.example` [x](https://b.example) <https://c.example>\n```\nhttps://d.example\n```"
        );
        // An address ends at a backslash (LOO-598).
        assert_eq!(
            plain_links("src=\\\"https://a.example/a.jpg\\\""),
            "src=\\\"<https://a.example/a.jpg>\\\""
        );
        assert_eq!(
            pasted_link(" https://a.example/x?y=1 "),
            Some("https://a.example/x?y=1")
        );
        assert_eq!(pasted_link("see https://a.example/x"), None);
        assert_eq!(pasted_link("ftp://a.example"), None);
        assert_eq!(site_of("https://www.Example.com:8443/a?b"), "example.com");
    }

    #[test]
    fn a_file_whose_piece_is_taken_out_comes_back_with_an_undo() {
        let mut m = Model::new();
        m.selected = Some("a1".into());
        let up = |m: &mut Model, path: &str| s(&m.attach(path), "id");
        let (a, b) = (up(&mut m, "C:/x/a.png"), up(&mut m, "C:/x/b.pdf"));
        // Both pieces in the composer, b first.
        assert!(m.sync_attachments(&[b.clone(), a.clone()]));
        assert_eq!(m.attachments[0].id, b);
        // Backspace takes a's piece: a is off the message, but kept.
        assert!(m.sync_attachments(std::slice::from_ref(&b)));
        assert_eq!(m.attachments.len(), 1);
        assert_eq!(m.dropped[0].id, a);
        // An undo puts it back, where it's written.
        assert!(m.sync_attachments(&[a.clone(), b.clone()]));
        assert_eq!(m.attachments[0].id, a);
        assert!(m.dropped.is_empty());
        assert!(!m.sync_attachments(&[a.clone(), b.clone()]));
        // A dropped one isn't sent, and goes once the message does.
        m.sync_attachments(std::slice::from_ref(&a));
        m.file_came(&json!({"id": a, "file": {"file": "sha_a", "name": "a.png", "mime": "image/png", "size": 3}}));
        let sent = m.send("look [a.png]").unwrap();
        assert_eq!(sent["files"], json!(["sha_a"]));
        assert!(m.dropped.is_empty() && m.attachments.is_empty());
    }

    #[test]
    fn a_link_pasted_in_the_composer_is_looked_up_once() {
        let mut m = Model::new();
        let f = m.preview_link("https://a.example/x").unwrap();
        assert_eq!(f["name"], "link.preview");
        assert_eq!(m.link_previews["https://a.example/x"], Preview::Loading);
        assert!(m.preview_link("https://a.example/x").is_none());
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": true, "value": {"link": {"title": "A page", "site": "a.example", "icon": "ic", "image": "im"}}}));
        let Preview::Ready(l) = &m.link_previews["https://a.example/x"] else {
            panic!("not ready");
        };
        assert_eq!(
            (l.title.as_str(), l.image.as_deref()),
            ("A page", Some("im"))
        );
        // Its icon and picture are fetched as a message's are.
        let gets: Vec<String> = m.file_fetches().iter().map(|g| s(g, "file")).collect();
        assert!(gets.contains(&"ic".to_string()) && gets.contains(&"im".to_string()));
        // One that failed shows as its site.
        let f = m.preview_link("https://b.example/").unwrap();
        m.take(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "x", "message": "no"}}));
        assert_eq!(m.link_previews["https://b.example/"], Preview::Failed);
    }

    #[test]
    fn a_reply_shows_what_it_mentions_as_the_persons_messages_do() {
        let agents = vec![
            ("a1".to_string(), "Main".to_string()),
            ("a2".to_string(), "Casper".to_string()),
            ("a3".to_string(), "Main agent".to_string()),
        ];
        let hours = Mention {
            agent: "a1".into(),
            path: "notes/hours.md".into(),
            name: "hours.md".into(),
            size: 7,
            thumb: None,
        };
        let mentions = vec![hours];
        assert_eq!(
            with_reply_mentions(
                "Ask @Casper about `notes/hours.md` please.",
                &agents,
                &mentions
            ),
            "Ask [@Casper](loom:agent/a2) about [hours.md](loom:file/a1/notes/hours.md) please."
        );
        // The longest name; not an address, a word or someone unknown; code it didn't
        // name, links and code blocks as they are.
        assert_eq!(
            with_reply_mentions("@Main agent, me@Casper.no, @Caspers, @Bob", &agents, &[]),
            "[@Main agent](loom:agent/a3), me@Casper.no, @Caspers, @Bob"
        );
        assert_eq!(
            with_reply_mentions(
                "`other.md` [@Casper](loom:agent/a2)\n```\n@Casper `notes/hours.md`\n```",
                &agents,
                &mentions
            ),
            "`other.md` [@Casper](loom:agent/a2)\n```\n@Casper `notes/hours.md`\n```"
        );
    }

    #[test]
    fn the_composer_finds_the_at_being_typed_and_sends_mentions_as_links() {
        assert_eq!(mention_query("hi @cas", 7), Some((3, "cas".into())));
        assert_eq!(mention_query("@", 1), Some((0, String::new())));
        assert_eq!(mention_query("me@mail", 7), None);
        assert_eq!(mention_query("@cas per", 8), None);
        let (link, words) = agent_mention("a1", "Casper");
        let (file, name) = file_mention("a1", "my notes/h(1).md", "h(1).md");
        assert_eq!(file, "loom:file/a1/my%20notes/h%281%29.md");
        let text = "Ask @Casper about h(1).md.";
        let sent = with_mention_links(text, &[(18..25, file.clone(), name), (4..11, link, words)]);
        assert_eq!(
            sent,
            "Ask [@Casper](loom:agent/a1) about [h(1).md](loom:file/a1/my%20notes/h%281%29.md)."
        );
        assert_eq!(unescape("my%20notes/h%281%29.md"), "my notes/h(1).md");
    }

    #[test]
    fn a_file_put_aside_still_goes_up_and_comes_back() {
        let mut m = Model::new();
        let _ = m.attach("C:/notes.txt");
        let id = m.attachments[0].id.clone();
        let parked = m.park_attachments();
        assert!(m.attachments.is_empty() && parked == vec![id.clone()]);
        m.file_came(&json!({"id": id, "file": {"id": "f1", "name": "notes.txt", "size": 3}}));
        m.unpark_attachments(&parked);
        assert!(m.parked.is_empty() && m.attachments.len() == 1 && m.attachments[0].file.is_some());
    }

    #[test]
    fn a_list_pages_draft_stays_until_the_instance_says_its_saved() {
        use drafts::{Form, Page};
        let mut m = Model::new();
        let key = (Page::Mcp, Some("acta".to_string()));
        let own = Form::Fields(vec![
            "acta".into(),
            "https://acta.example/mcp".into(),
            String::new(),
            String::new(),
            String::new(),
        ]);
        let edited = Form::Fields(vec![
            "acta".into(),
            "https://acta.example/api/mcp".into(),
            String::new(),
            String::new(),
            String::new(),
        ]);
        m.drafts.open(key.clone(), own);
        m.drafts.edit(edited.clone());
        // Refused: the draft stays, with its dot, and the window says why.
        let f = m.put_mcp(
            json!({"name": "acta", "url": "https://acta.example/api/mcp"}),
            Some("acta"),
        );
        let id = s(&f, "id");
        m.drafts.saving(id.clone(), key.clone(), edited.clone());
        assert!(m.drafts.has(Page::Mcp, Some("acta")));
        m.take(&json!({"t": "result", "id": id, "ok": false, "error": {"code": "invalid", "message": "That address doesn't answer."}}));
        assert!(m.drafts.has(Page::Mcp, Some("acta")));
        assert_eq!(m.notices, vec!["That address doesn't answer.".to_string()]);
        // Saved: it goes.
        let f = m.put_mcp(
            json!({"name": "acta", "url": "https://acta.example/api/mcp"}),
            Some("acta"),
        );
        let id = s(&f, "id");
        m.drafts.saving(id.clone(), key, edited);
        m.take(
            &json!({"t": "result", "id": "app.mcp_list_99", "ok": true, "value": {"servers": []}}),
        );
        assert!(m.drafts.has(Page::Mcp, Some("acta")));
        m.take(&json!({"t": "result", "id": id, "ok": true, "value": {}}));
        assert!(!m.drafts.has(Page::Mcp, Some("acta")));
    }

    #[test]
    fn a_saved_ones_save_says_the_name_its_saved_under() {
        let mut m = Model::new();
        let f = m.put_mcp(
            json!({"name": "gh", "url": "https://api.github.example/mcp"}),
            Some("github"),
        );
        assert_eq!(
            (s(&f["args"], "name"), s(&f["args"], "was")),
            ("gh".into(), "github".into())
        );
        let f = m.put_mcp(
            json!({"name": "acta", "url": "https://acta.example/mcp"}),
            None,
        );
        assert!(f["args"].get("was").is_none());
        let f = m.save_skill(
            " changelog ",
            "Notes.",
            "Keep them short.",
            Some("release-notes"),
        );
        assert_eq!(
            (s(&f["args"], "name"), s(&f["args"], "was")),
            ("changelog".into(), "release-notes".into())
        );
        assert!(m.save_skill("new", "New.", "", None)["args"]
            .get("was")
            .is_none());
    }

    #[test]
    fn a_rename_to_a_name_another_has_keeps_its_draft_and_says_why() {
        use drafts::{Form, Page};
        let mut m = Model::new();
        let fields = |name: &str| {
            Form::Fields(vec![
                name.into(),
                "https://api.github.example/mcp".into(),
                String::new(),
                String::new(),
                String::new(),
            ])
        };
        m.drafts
            .open((Page::Mcp, Some("github".into())), fields("github"));
        m.drafts.edit(fields("acta"));
        let f = m.put_mcp(
            json!({"name": "acta", "url": "https://api.github.example/mcp"}),
            Some("github"),
        );
        let id = s(&f, "id");
        m.drafts
            .saving(id.clone(), (Page::Mcp, Some("acta".into())), fields("acta"));
        m.take(&json!({"t": "result", "id": id, "ok": false, "error": {"code": "name_taken", "message": "There's an MCP server named acta already."}}));
        assert!(m.drafts.has(Page::Mcp, Some("github")) && !m.drafts.has(Page::Mcp, Some("acta")));
        assert!(m.drafts.is_open(Page::Mcp, Some("github")));
        assert!(m.drafts.moved_in(Page::Mcp, &["acta", "github"]).is_empty());
        assert_eq!(
            m.notices,
            vec!["There's an MCP server named acta already.".to_string()]
        );
    }

    #[test]
    fn an_mcp_server_that_signs_in() {
        let mut m = Model::new();
        m.take(&json!({"t": "result", "id": "app.mcp_list1", "ok": true, "value": {"servers": [
            {"name": "acta", "url": "https://acta.example/api/mcp", "headers": {}, "sign_in": "signed_in", "signed_in_as": "ada@example.com"},
            {"name": "fixed", "url": "https://x.example/mcp", "headers": {}, "sign_in": "needed", "client_id": "c1", "client_secret": {"secret": "X_SECRET"}},
            {"name": "local", "command": "npx", "args": ["-y", "thing"], "env": {}}
        ]}}));
        assert_eq!(
            m.mcp_servers[0].sign_in,
            SignIn::SignedIn("ada@example.com".into())
        );
        assert_eq!(m.mcp_servers[1].sign_in, SignIn::Needed);
        assert_eq!(m.mcp_servers[1].client_id, "c1");
        assert_eq!(
            m.mcp_servers[1].client_secret.as_deref(),
            Some("secret:X_SECRET")
        );
        assert_eq!(m.mcp_servers[2].sign_in, SignIn::No);
        assert_eq!(m.mcp_signed_as("acta").as_deref(), Some("ada@example.com"));
        assert!(m.mcp_signed_as("fixed").is_none());

        // Sign in: the address goes to the browser, and the answer reloads the list.
        let f = m.sign_in_mcp("fixed", "http://127.0.0.1:47251/callback");
        assert_eq!(f["name"], "mcp.sign_in");
        assert_eq!(f["args"]["redirect"], "http://127.0.0.1:47251/callback");
        assert!(m.mcp_signing.contains("fixed"));
        m.take(&json!({"t": "result", "id": "app.mcp_sign_in:fixed", "ok": true, "value": {"server": "fixed", "url": "https://x.example/authorize?state=s"}}));
        assert_eq!(
            m.to_browse,
            vec![String::from("https://x.example/authorize?state=s")]
        );
        assert!(m.to_open.is_empty(), "it isn't a file to open");
        m.take(&json!({"t": "result", "id": "app.mcp_signed_in", "ok": true, "value": {"server": "fixed"}}));
        assert!(
            m.mcp_signing.is_empty()
                && m.notices.last().map(String::as_str) == Some("Signed in to fixed")
        );
        assert_eq!(
            signed_in_frame("code=a&state=b")["args"]["query"],
            "code=a&state=b"
        );

        // Test says whether it's signed in, or that it needs a sign-in.
        m.take(&json!({"t": "result", "id": "app.mcp_test:acta", "ok": true, "value": {"tools": ["a", "b"], "signed_in": true, "signed_in_as": "ada@example.com"}}));
        assert_eq!(
            m.mcp_tests["acta"].said(),
            "Signed in as ada@example.com · 2 tools: a, b"
        );
        m.take(&json!({"t": "result", "id": "app.mcp_test:fixed", "ok": false, "error": {"code": "sign_in_needed", "message": "fixed needs you to sign in."}}));
        assert_eq!(m.mcp_tests["fixed"], McpTest::NeedsSignIn);
        assert_eq!(m.mcp_tests["fixed"].said(), "Needs you to sign in");

        // The form's client goes with a server over HTTP only, and an empty secret stays.
        let put = with_client(
            server_args("fixed", "https://x.example/mcp", ""),
            "c1",
            "secret:X",
        );
        assert_eq!(put["client_id"], "c1");
        assert_eq!(put["client_secret"], json!({"secret": "X"}));
        let kept = with_client(server_args("fixed", "https://x.example/mcp", ""), "c1", "");
        assert!(kept.get("client_secret").is_none());
        let local = with_client(server_args("local", "npx thing", ""), "c1", "s");
        assert!(local.get("client_id").is_none());
    }

    #[test]
    fn an_mcp_server_says_how_it_stands_for_the_installed_list() {
        let mut m = Model::new();
        m.take(&json!({"t": "result", "id": "app.mcp_list1", "ok": true, "value": {"servers": [
            {"name": "acta", "url": "https://acta.aaenz.no/api/mcp", "headers": {}, "status": "connected",
             "tools": ["list_tasks"], "agents": ["a1", "a2"], "catalog": "acta"},
            {"name": "t3", "url": "https://pc.ts.net/mcp", "headers": {}, "status": "failing", "why": "It didn't answer."},
            {"name": "linear", "url": "https://mcp.linear.app/mcp", "headers": {}, "status": "sign_in"},
            {"name": "local", "command": "npx", "args": ["thing"], "env": {}}
        ]}}));
        let acta = &m.mcp_servers[0];
        assert_eq!(acta.status, McpStatus::Connected);
        assert_eq!(acta.tools, ["list_tasks"]);
        assert_eq!(acta.agents, ["a1", "a2"]);
        assert_eq!(acta.catalog, "acta");
        assert_eq!(
            (m.mcp_servers[1].status, m.mcp_servers[1].why.as_str()),
            (McpStatus::Failing, "It didn't answer.")
        );
        assert_eq!(m.mcp_servers[2].status, McpStatus::SignIn);
        assert_eq!(m.mcp_servers[3].status, McpStatus::Untested);
    }

    #[test]
    fn the_mcp_form_keeps_a_secrets_prefix() {
        // LOO-364: a header that's `Bearer ` and a secret shows with its prefix, and
        // saving the form sends it back as it was.
        let mut m = Model::new();
        m.take(
            &json!({"t": "result", "id": "app.mcp_list1", "ok": true, "value": {"servers": [
                {"name": "github", "url": "https://api.githubcopilot.com/mcp/", "headers": {
                    "Authorization": {"secret": "GITHUB_TOKEN", "prefix": "Bearer "},
                    "X-Plain": {"secret": "PLAIN"},
                    "X-Text": "hello"
                }}
            ]}}),
        );
        let text = m.mcp_servers[0].settings_text();
        assert!(text.contains("Authorization=Bearer secret:GITHUB_TOKEN"));
        assert!(text.contains("X-Plain=secret:PLAIN"));
        assert!(text.contains("X-Text=hello"));
        let put = server_args("github", "https://api.githubcopilot.com/mcp/", &text);
        assert_eq!(
            put["headers"],
            json!({
                "Authorization": {"secret": "GITHUB_TOKEN", "prefix": "Bearer "},
                "X-Plain": {"secret": "PLAIN"},
                "X-Text": "hello"
            })
        );
        // Text that only has secret: in it stays text.
        let odd = server_args(
            "x",
            "npx x",
            "URL=https://x.example/secret:y\nEMPTY=Bearer secret:\nNAME=my secret:has space",
        );
        assert_eq!(odd["env"]["URL"], "https://x.example/secret:y");
        assert_eq!(odd["env"]["EMPTY"], "Bearer secret:");
        assert_eq!(odd["env"]["NAME"], "my secret:has space");
    }

    #[test]
    fn a_sign_in_card_says_once_its_person_signed_in() {
        let card = Card::of(&json!({"id": "sign_in_acta", "type": "sign_in", "title": "acta needs you to sign in", "server": "acta"})).unwrap();
        assert_eq!(
            card.body,
            CardBody::SignIn {
                server: "acta".into(),
                signed: None,
                signing: false,
                passed: false,
                page: None,
                address: String::new(),
                icon_svg: String::new()
            }
        );
        let mut m = Model::new();
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": {"id": "sign_in_acta", "type": "sign_in", "title": "acta needs you to sign in", "server": "acta"}}));
        assert!(
            m.mcp_stale,
            "the servers are loaded, for whether it's signed in"
        );
    }

    #[test]
    fn a_chat_link_opens_the_chat_task_or_thread_it_names() {
        let mut m = Model::new();
        let conv = |id: &str, task: Option<&str>, main: bool| Conversation {
            id: id.into(),
            agent: "a_1".into(),
            task: task.map(Into::into),
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main,
            made_by: None,
            model_now: None,
            title: String::new(),
        };
        m.conversations = vec![
            conv("c_1", None, true),
            conv("c_2", Some("t_4"), false),
            conv("c_3", None, false),
        ];
        assert_eq!(m.link_to("c_1"), Some(LinkTo::Chat("a_1".into())));
        assert_eq!(m.link_to("c_2"), Some(LinkTo::Task("t_4".into())));
        assert_eq!(
            m.link_to("c_3"),
            Some(LinkTo::Thread("a_1".into(), "c_3".into()))
        );
        assert_eq!(m.link_to("c_9"), None);
        // The core says which instance it is.
        m.take(&json!({"t": "core.conn", "state": "live", "instance": "66687aadf862bd77"}));
        assert_eq!(m.instance.as_deref(), Some("66687aadf862bd77"));
    }

    #[test]
    fn a_secret_card_fills_and_keeps_what_the_person_says() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        let card = json!({"id": "secret_bc_7", "type": "secret_ask", "title": "Your NTNU sign-in", "call": "bc_7", "agent": "a_1", "site": "innsida.ntnu.no", "fields": [
            {"label": "Email", "kind": "username", "masked": false, "save": "ntnu-username"},
            {"label": "Password", "kind": "password", "masked": true, "save": "ntnu-password"},
            {"label": "Code", "kind": "code", "masked": false, "save": ""}], "state": "asking", "saved": []});
        let reply = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 1, "blocks": [{"kind": "card", "card": card}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": reply}));
        let shown = |m: &Model| -> (Vec<bool>, bool, String) {
            match m.shown()[0].blocks[0].card.clone().map(|c| c.body) {
                Some(CardBody::SecretAsk {
                    fields,
                    sending,
                    error,
                    ..
                }) => (fields.iter().map(|f| f.keep).collect(), sending, error),
                other => panic!("a secret card, not {other:?}"),
            }
        };
        // Save as is ticked where there's a name to keep it as.
        assert_eq!(shown(&m), (vec![true, true, false], false, String::new()));
        m.toggle_secret_keep("bc_7", 0);
        assert_eq!(shown(&m).0, vec![false, true, false]);
        // Fill with a field left empty would be a no, so it says so on the card instead.
        let names = vec![
            "ntnu-username".to_string(),
            " ntnu-password ".to_string(),
            String::new(),
        ];
        assert!(m
            .answer_secret(
                "a_1",
                "bc_7",
                &["ada".into(), "pw".into(), String::new()],
                &names
            )
            .is_none());
        assert_eq!(shown(&m).2, "Fill in each field, or say Not now.");
        let f = m
            .answer_secret(
                "a_1",
                "bc_7",
                &["ada".into(), "pw".into(), "123456".into()],
                &names,
            )
            .unwrap();
        assert_eq!(f["name"], "browser.secret");
        assert_eq!(
            f["args"],
            json!({"agent": "a_1", "fields": [{"value": "ada"}, {"value": "pw", "save": "ntnu-password"}, {"value": "123456"}]})
        );
        assert_eq!(shown(&m), (vec![false, true, false], true, String::new()));
        // A refusal shows on the card, which still asks.
        m.take(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "bad_request", "message": "Fill in each field, or say Not now."}}));
        assert_eq!(
            shown(&m),
            (
                vec![false, true, false],
                false,
                "Fill in each field, or say Not now.".to_string()
            )
        );
        assert_eq!(
            m.decline_secret("a_1", "bc_7")["args"],
            json!({"agent": "a_1", "fields": []})
        );
        // Filled, the secrets are read again for the one kept.
        let mut filled = card.clone();
        filled["state"] = json!("filled");
        filled["saved"] = json!(["ntnu-password"]);
        m.take(
            &json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": filled}),
        );
        assert!(m.mcp_stale && !m.secret_sending.contains("bc_7"));
        m.take(&json!({"t": "result", "id": "app.secrets_1", "ok": true, "value": {"secrets": [{"name": "ntnu-password", "at": 1, "sites": ["innsida.ntnu.no", ""]}]}}));
        assert_eq!(m.secrets.len(), 1);
        assert_eq!(m.secrets[0].name, "ntnu-password");
        assert_eq!(
            m.secrets[0].sites,
            vec!["innsida.ntnu.no".to_string(), String::new()]
        );
        let f = m.remove_secret_site("ntnu-password", "").unwrap();
        assert_eq!(f["name"], "secret.sites");
        assert_eq!(
            f["args"],
            json!({"name": "ntnu-password", "sites": ["innsida.ntnu.no"]})
        );
        assert!(m.remove_secret_site("nope", "").is_none());
    }

    #[test]
    fn cards_go_quiet_once_the_chat_goes_on() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        let reply = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 1, "status": "done", "blocks": [
            {"kind": "card", "card": {"id": "sign_in_acta", "type": "sign_in", "title": "acta needs you to sign in", "server": "acta"}},
            {"kind": "card", "card": {"id": "card_1", "type": "choices", "title": "Which?", "options": ["Red", "Blue"]}}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": reply}));
        let cards = |m: &Model| -> Vec<CardBody> {
            m.shown()[0]
                .blocks
                .iter()
                .filter_map(|b| b.card.clone().map(|c| c.body))
                .collect()
        };
        let sign_in = |signed: Option<&str>, passed: bool| CardBody::SignIn {
            server: "acta".into(),
            signed: signed.map(str::to_string),
            signing: false,
            passed,
            page: None,
            address: String::new(),
            icon_svg: String::new(),
        };
        let choices = |chosen: Option<usize>| CardBody::Choices {
            message: "msg_1".into(),
            options: vec!["Red".into(), "Blue".into()],
            chosen,
            own: None,
            answered: None,
            sending: false,
        };
        assert_eq!(cards(&m), vec![sign_in(None, false), choices(None)]);
        // The person answers: the sign-in only waits quietly, and the answer they sent
        // stays marked.
        let answer = json!({"id": "msg_2", "conversation": "c_1", "role": "person", "at": 2, "blocks": [{"kind": "text", "text": "Blue "}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": answer}));
        assert_eq!(cards(&m), vec![sign_in(None, true), choices(Some(1))]);
        // Signed in, it says as whom.
        m.take(&json!({"t": "result", "id": "app.mcp_list1", "ok": true, "value": {"servers": [
            {"name": "acta", "url": "https://acta.example/api/mcp", "headers": {}, "sign_in": "signed_in", "signed_in_as": "ada@example.com"}]}}));
        assert_eq!(
            cards(&m),
            vec![sign_in(Some("ada@example.com"), true), choices(Some(1))]
        );
    }

    /// A model showing agent a_1's chat c_1.
    fn in_chat() -> Model {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            program: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m
    }

    /// Agent a_1's reply msg_1 in chat c_1, with choices card card_1 and what `more` adds
    /// to the card.
    fn asking(more: Value) -> Value {
        let mut card = json!({"id": "card_1", "type": "choices", "title": "Which?", "options": ["Red", "Blue"]});
        for (k, v) in more.as_object().cloned().unwrap_or_default() {
            card[k] = v;
        }
        json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": {
            "id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1,
            "status": "done", "blocks": [{"kind": "card", "card": card}]}})
    }

    fn choices_of(m: &Model) -> CardBody {
        m.shown()[0].blocks[0].card.clone().unwrap().body
    }

    // LOO-510: an answer to a card shows on the card, not as a message of the person's
    // (docs/agents-that-do-things.md, "An answer stays on its card").
    #[test]
    fn an_answer_stays_on_its_card() {
        let mut m = in_chat();
        m.take(&asking(json!({})));
        assert!(m.shown()[0].card_waits(true));
        // Picked: the send names the card, which shows it while it's on its way.
        let about = json!({"message": "msg_1", "card": "card_1"});
        let f = m.send_choice("Blue", about.clone()).unwrap();
        assert_eq!((&f["text"], &f["answer"]), (&json!("Blue"), &about));
        let cid = f["cid"].as_str().unwrap().to_string();
        m.take(&json!({"t": "core.queued", "cid": cid, "agent": "a_1", "text": "Blue", "answer": about}));
        assert!(m.queued.is_empty(), "an answer doesn't wait as a message");
        assert!(matches!(
            choices_of(&m),
            CardBody::Choices {
                chosen: Some(1),
                sending: true,
                ..
            }
        ));
        assert!(!m.shown()[0].card_waits(true));
        // The instance keeps it on the card, then the message, which isn't shown.
        let mut kept = asking(json!({"chosen": "Blue", "answered": 1_796_216_520_000_i64}));
        kept["kind"] = json!("message.updated");
        m.take(&kept);
        m.take(&json!({"t": "ack", "cid": cid, "message": "msg_2"}));
        m.take(
            &json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": {
            "id": "msg_2", "conversation": "c_1", "role": "person", "from": "d_1", "at": 2,
            "blocks": [{"kind": "text", "text": "Blue"}],
            "answer": {"message": "msg_1", "card": "card_1", "how": "picked"}}}),
        );
        assert_eq!(m.shown().len(), 1, "the answer isn't a bubble of its own");
        assert_eq!(
            choices_of(&m),
            CardBody::Choices {
                message: "msg_1".into(),
                options: vec!["Red".into(), "Blue".into()],
                chosen: Some(1),
                own: None,
                answered: Some(1_796_216_520_000),
                sending: false,
            }
        );
        // Answered, it takes no more: words typed go as a message of their own.
        assert!(m
            .send("And one more thing")
            .unwrap()
            .get("answer")
            .is_none());
        // A form's answers, as an instance before answers named their card kept them,
        // show on the form too.
        m.take(
            &json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": {
            "id": "msg_3", "conversation": "c_1", "role": "person", "from": "d_1", "at": 3,
            "blocks": [{"kind": "text", "text": "Size: Large"}],
            "form": {"message": "msg_1", "card": "card_2", "answers": {"Size": "Large"}}}}),
        );
        assert_eq!(m.shown().len(), 1);
        // A view's reply names the view and the node pressed.
        let view = json!({"message": "msg_1", "view": "pick", "node": "b2"});
        let f = m.send_choice("Book Myrkdalen", view.clone()).unwrap();
        assert_eq!(f["answer"], view);
    }

    // LOO-510: words typed while a choices card waits are the person's own answer to it.
    #[test]
    fn words_typed_while_a_question_waits_answer_it() {
        let mut m = in_chat();
        m.take(&asking(json!({})));
        let f = m.send("Green, if there is one").unwrap();
        assert_eq!(f["answer"], json!({"message": "msg_1", "card": "card_1"}));
        assert!(matches!(
            choices_of(&m),
            CardBody::Choices { chosen: None, own: Some(o), sending: true, .. } if o == "Green, if there is one"
        ));
        // Refused, as another device answered first: the words go back in the composer.
        m.take(&json!({"t": "error", "code": "bad_answer", "ref": f["cid"], "message": "That question was answered already."}));
        assert_eq!(m.answer_back.as_deref(), Some("Green, if there is one"));
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("That question was answered already.")
        );
        assert!(matches!(
            choices_of(&m),
            CardBody::Choices {
                own: None,
                sending: false,
                ..
            }
        ));
        // A typed answer the card keeps.
        m.take(&asking(
            json!({"chosen": "Green, if there is one", "own": true, "answered": 5}),
        ));
        assert!(matches!(
            choices_of(&m),
            CardBody::Choices { chosen: None, own: Some(o), answered: Some(5), .. } if o == "Green, if there is one"
        ));
        // A reply to something is a message of its own, even while a card waits.
        let mut m = in_chat();
        m.take(&asking(json!({})));
        assert!(m.reply_to("msg_1", Some("Red"), true));
        assert!(m.send("Why red?").unwrap().get("answer").is_none());
    }

    // LOO-198 and LOO-200: a reply to a message, the whole of it or a part selected,
    // goes with the next message, and the message keeps what it replies to.
    #[test]
    fn a_reply_goes_with_the_next_message_and_the_message_keeps_it() {
        let mut m = in_chat();
        m.take(&json!({"t": "core.data", "id": "app.messages:c_1", "what": "messages", "items": [
            {"id": "msg_1", "role": "agent", "at": 1, "blocks": [
                {"kind": "text", "text": "Let me look."},
                {"kind": "tool", "call": "tc_1"},
                {"kind": "text", "text": "The build passed at **14:02**."}
            ]},
            {"id": "msg_2", "role": "person", "from": "d_1", "at": 2,
             "blocks": [{"kind": "text", "text": "Which build?"}],
             "reply": {"message": "msg_1", "role": "agent", "agent": "a_1", "text": "14:02", "part": true}}
        ]}));
        let kept = m.messages[1]
            .reply
            .clone()
            .expect("it keeps what it replies to");
        assert_eq!(
            (kept.message.as_str(), kept.text.as_str(), kept.part),
            ("msg_1", "14:02", true)
        );
        // The whole reply: its answer, its last words.
        assert!(m.reply_to("msg_1", None, false));
        let r = m.replying().unwrap();
        assert_eq!(
            (r.agent.as_str(), r.line()),
            ("a_1", "The build passed at 14:02.".to_string())
        );
        let f = m.send("Thanks").unwrap();
        assert_eq!(f["reply"], json!({"message": "msg_1"}));
        assert!(m.replying().is_none());
        // A part selected, asked about.
        assert!(model_selected(&m, "msg_1", "build passed"));
        assert!(!model_selected(&m, "msg_1", "passed at 14:02. Which"));
        assert!(m.reply_to("msg_1", Some(" passed at "), true));
        let f = m.send("Why?").unwrap();
        assert_eq!(
            f["reply"],
            json!({"message": "msg_1", "quote": "passed at", "ask": true})
        );
        // ↑ replies to the newest; Esc takes it away; another chat has none.
        assert!(m.reply_to_last());
        assert_eq!(m.replying().unwrap().message, "msg_2");
        assert!(m.cancel_reply());
        assert!(m.send("On its own").unwrap().get("reply").is_none());
        assert!(m.reply_to("msg_1", None, false));
        m.select(Some("a_2".into()));
        assert!(m.replying().is_none());
        // One still being written can't be replied to.
        assert!(!m.reply_to("msg_9", None, false));
    }

    // LOO-347: words selected with emoji in them are the message's, one of the person's
    // own selected as its name.
    #[test]
    fn words_selected_with_emoji_are_the_messages() {
        let mut e = crate::emoji::Emojis::default();
        for (id, name) in [("e_3", "party_cat"), ("e_9", "gone")] {
            e.own.push(crate::emoji::Custom {
                id: id.into(),
                name: name.into(),
                file: "ab".into(),
                animated: false,
            });
        }
        e.paths.insert("e_3".into(), "/f/e_3".into());
        crate::emoji::sync_own(&e);
        let mut m = in_chat();
        m.take(
            &json!({"t": "core.data", "id": "app.messages:c_1", "what": "messages", "items": [
                {"id": "msg_1", "role": "person", "from": "d_1", "at": 1, "blocks": [
                    {"kind": "text", "text": "Word 😭 word <:party_cat:e_3> 👨‍👩‍👧 wad"}
                ]},
                {"id": "msg_2", "role": "person", "from": "d_1", "at": 2, "blocks": [
                    {"kind": "text", "text": "a <:gone:e_9> b `<:party_cat:e_3>` c"}
                ]}
            ]}),
        );
        assert!(model_selected(&m, "msg_1", "Word 😭 word"));
        assert!(model_selected(&m, "msg_1", "😭 word :party_cat: 👨‍👩‍👧 wad"));
        assert!(!model_selected(&m, "msg_1", "<:party_cat:e_3> wad x"));
        // Not drawn yet, or in code: as written, as it's shown and copied.
        assert!(model_selected(&m, "msg_2", "a <:gone:e_9> b"));
        assert!(model_selected(&m, "msg_2", "b <:party_cat:e_3> c"));
    }

    fn model_selected(m: &Model, id: &str, words: &str) -> bool {
        m.messages
            .iter()
            .find(|x| x.id == id)
            .is_some_and(|x| selected_in(x, words))
    }

    // LOO-296: scrolling up and a quote's jump share the same pages.
    #[test]
    fn older_messages_come_a_page_at_a_time() {
        let page = |n: usize, more: bool| {
            let items: Vec<Value> = (0..n)
                .map(|i| json!({"id": format!("msg_{i}"), "role": "agent", "at": i, "blocks": []}))
                .collect();
            json!({"t": "core.data", "id": "app.messages:c_1", "what": "messages", "more": more, "items": items})
        };
        let asked_for = |m: &mut Model| {
            m.fetches()
                .iter()
                .find(|f| f["what"] == "messages")
                .map(|f| f["limit"].clone())
        };
        let mut m = in_chat();
        _ = m.fetches();
        m.take(&page(200, true));
        assert!(m.load_further_back());
        assert!(m.reaching_back());
        assert_eq!(asked_for(&mut m), Some(json!(400)));
        // Asked again while it comes, as a jump does while scrolling asked: the same page.
        assert!(m.load_further_back());
        assert_eq!(asked_for(&mut m), None);
        // The core's own 300 while it fetches the rest from the instance: still coming.
        m.take(&page(300, true));
        assert!(m.reaching_back());
        // Once they're in, the page is whole.
        m.take(&page(400, true));
        assert!(!m.reaching_back());
        assert!(m.load_further_back());
        assert_eq!(asked_for(&mut m), Some(json!(600)));
        // The oldest of all: nothing more to ask for.
        m.take(&page(450, false));
        assert!(!m.reaching_back());
        assert!(!m.load_further_back());
        // Another chat starts from its newest page.
        m.select(Some("a_2".into()));
        assert!(!m.reaching_back());
        _ = m.fetches();
        m.select(Some("a_1".into()));
        assert_eq!(asked_for(&mut m), Some(json!(200)));
    }

    #[test]
    fn questions_answer_once_the_reply_is_finished() {
        let mut m = in_chat();
        let reply = |live: bool| Message {
            id: "msg_1".into(),
            role: "agent".into(),
            at: 1,
            blocks: Vec::new(),
            live,
            queued: false,
            came: Came::Before,
            from_agent: None,
            routed: None,
            routine: String::new(),
            routine_name: String::new(),
            deleted: false,
            mentions: Vec::new(),
            sources: Vec::new(),
            learned: Vec::new(),
            answers: false,
            via: None,
            sent_to: None,
            outside: None,
            links: HashMap::new(),
            cards: Default::default(),
            threads: Default::default(),
            status: String::new(),
            pinned: false,
            reactions: Vec::new(),
            reply: None,
        };
        // While it's written, its choices don't answer and their keys don't pick.
        assert!(!reply(true).takes_answers(true));
        assert!(reply(false).takes_answers(true));
        assert!(!reply(false).takes_answers(false));
        // A form waits while it takes answers and isn't sent.
        let form = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 1, "status": "done", "blocks": [
            {"kind": "text", "text": "A few things."},
            {"kind": "card", "card": {"id": "card_1", "type": "form", "title": "Your order", "fields": [
                {"label": "Name", "kind": "text", "required": true, "value": "", "placeholder": "Your name"},
                {"label": "Size", "kind": "choice", "required": true, "options": ["Small", "Large"], "value": "", "placeholder": ""},
                {"label": "Gift wrap", "kind": "toggle", "required": false, "value": false}]}}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": form}));
        let shown = m.shown();
        assert!(shown[0].card_waits(true) && !shown[0].card_waits(false));
        let Some(CardBody::Form {
            message,
            fields,
            picks,
            answers,
            ..
        }) = shown[0].blocks[1].card.clone().map(|c| c.body)
        else {
            panic!("no form");
        };
        assert_eq!(message, "msg_1");
        assert_eq!(fields[0].placeholder, "Your name");
        assert_eq!(
            fields[1].options,
            vec!["Small".to_string(), "Large".to_string()]
        );
        assert_eq!(picks, vec![json!(""), json!(""), json!(false)]);
        assert!(answers.is_none());
    }

    #[test]
    fn a_plan_shows_while_its_reply_is_written() {
        let mut m = in_chat();
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        let plan = |done: &str| {
            json!({"t": "plan", "run": "run_1", "message": "msg_1", "block": 0, "entries": [
                {"content": "Read the notes", "status": done},
                {"content": "Write a summary", "status": "pending"}]})
        };
        m.take(&plan("in_progress"));
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": 1, "kind": "text", "pos": 0, "text": "Reading"}));
        assert_eq!(
            m.shown()[0].blocks[0].text,
            "doing Read the notes\ntodo Write a summary"
        );
        // Each change comes whole, in the same place.
        m.take(&plan("completed"));
        let shown = m.shown();
        assert_eq!(
            shown[0].blocks[0].text,
            "done Read the notes\ntodo Write a summary"
        );
        assert_eq!(shown[0].blocks[1].text, "Reading");
    }

    #[test]
    fn step_timer_tracks_calls_blocks_and_reconnect_step_ms() {
        assert_eq!(step_time(Duration::from_secs(0)), "0s");
        assert_eq!(step_time(Duration::from_secs(59)), "59s");
        assert_eq!(step_time(Duration::from_secs(60)), "1m 0s");
        assert_eq!(step_time(Duration::from_secs(65)), "1m 5s");

        let mut m = in_chat();
        let run =
            json!({"run": "run_1", "conversation": "c_1", "agent": "a_1", "message": "msg_1"});
        // Reconnecting mid-turn seeds the current step's start from `synced.runs`'s `step_ms`.
        m.take(&json!({"t": "synced", "seq": 10, "runs": [{"run": "run_1", "conversation": "c_1", "agent": "a_1", "message": "msg_1", "step_ms": 15_000}]}));
        assert!(m.step_started("msg_1").unwrap().elapsed() >= Duration::from_secs(14));
        m.take(&json!({"t": "core.data", "what": "runs", "items": [run.clone()]}));
        m.take(&json!({"t": "core.data", "what": "tools", "items": [
            {"call": "tc_1", "run": "run_1", "block": 0, "title": "Read a.rs", "doing": "Reading a.rs", "icon": ""}
        ]}));
        let t1 = m.step_started("msg_1").unwrap();
        assert!(t1.elapsed() >= Duration::from_secs(14));

        // Rewording or refining the same call's icon does not reset its timer.
        m.take(&json!({"t": "core.data", "what": "tools", "items": [
            {"call": "tc_1", "run": "run_1", "block": 0, "title": "Read a.rs", "doing": "Reading a.rs", "icon": "file"}
        ]}));
        assert_eq!(m.step_started("msg_1"), Some(t1));

        // Updating the plan in place does not reset the step timer either.
        m.take(
            &json!({"t": "plan", "run": "run_1", "message": "msg_1", "block": 1, "entries": [
                {"content": "Read", "status": "in_progress"}
            ]}),
        );
        assert_eq!(m.step_started("msg_1"), Some(t1));

        // Starting another call of the same kind ("file" -> "file") resets the timer.
        m.take(&json!({"t": "core.data", "what": "tools", "items": [
            {"call": "tc_1", "run": "run_1", "block": 0, "title": "Read a.rs", "doing": "Reading a.rs", "icon": "file", "status": "done"},
            {"call": "tc_2", "run": "run_1", "block": 2, "title": "Read b.rs", "doing": "Reading b.rs", "icon": "file"}
        ]}));
        let t2 = m.step_started("msg_1").unwrap();
        assert!(t2 > t1);

        // Finishing the call leaves the agent thinking, which starts a new step.
        m.take(&json!({"t": "core.data", "what": "tools", "items": [
            {"call": "tc_1", "run": "run_1", "block": 0, "title": "Read a.rs", "doing": "Reading a.rs", "icon": "file", "status": "done"},
            {"call": "tc_2", "run": "run_1", "block": 2, "title": "Read b.rs", "doing": "Reading b.rs", "icon": "file", "status": "done"}
        ]}));
        let t3 = m.step_started("msg_1").unwrap();
        assert!(t3 >= t2);

        // Streaming into a new text block starts a step, and later deltas keep it.
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": 3, "kind": "text", "pos": 0, "text": "Looking"}));
        let t4 = m.step_started("msg_1").unwrap();
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": 3, "kind": "text", "pos": 7, "text": " closely"}));
        assert_eq!(m.step_started("msg_1"), Some(t4));

        // Ending the turn drops its entry so nothing leaks.
        m.take(&json!({"t": "event", "kind": "run.finished", "run": "run_1", "status": "done"}));
        assert!(m.step_started("msg_1").is_none());
    }

    #[test]
    fn a_form_waits_while_its_reply_is_written() {
        let mut m = in_chat();
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        // A form placed here, in a reply still being written.
        let card = json!({"id": "card_1", "type": "form", "title": "Your order", "fields": [
            {"label": "Name", "kind": "text", "required": true, "value": ""}]});
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card}));
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": 1, "kind": "text", "pos": 0, "text": "While you fill that in"}));
        let stands = |m: &Model, newest: bool| {
            let shown = m.shown();
            let r = &shown[0];
            let form = r
                .blocks
                .iter()
                .find_map(|b| match b.card.as_ref().map(|c| &c.body) {
                    Some(CardBody::Form { answers, .. }) => Some(answers.is_some()),
                    _ => None,
                });
            let answered = form.expect("no form");
            FormStands::of(answered, r.takes_answers(newest), r.answers_later(newest))
        };
        assert!(m.shown()[0].live);
        // It waits, rather than reading as passed by, and its thread isn't asking yet.
        assert_eq!(stands(&m, true), FormStands::Waiting);
        assert!(!m.shown()[0].card_waits(true));
        // Finished, it opens.
        let kept = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 2, "status": "done", "blocks": [
            {"kind": "card", "card": card},
            {"kind": "text", "text": "While you fill that in"}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": kept}));
        m.runs.clear();
        assert!(!m.shown()[0].live);
        assert_eq!(stands(&m, true), FormStands::Open);
        // Once the chat has gone on without it, it wasn't sent.
        assert_eq!(stands(&m, false), FormStands::NotSent);
        // And sent is sent, whatever else.
        assert_eq!(FormStands::of(true, false, true), FormStands::Sent);
        assert_eq!(FormStands::of(true, false, false), FormStands::Sent);
    }

    #[test]
    fn a_form_sends_its_answers_as_one() {
        let fields = vec![
            FormField {
                label: "Name".into(),
                kind: "text".into(),
                required: true,
                options: Vec::new(),
                placeholder: String::new(),
                value: json!(""),
            },
            FormField {
                label: "Size".into(),
                kind: "choice".into(),
                required: true,
                options: vec!["Small".into(), "Large".into()],
                placeholder: String::new(),
                value: json!(""),
            },
            FormField {
                label: "Gift wrap".into(),
                kind: "toggle".into(),
                required: false,
                options: Vec::new(),
                placeholder: String::new(),
                value: json!(false),
            },
            FormField {
                label: "Note".into(),
                kind: "text".into(),
                required: false,
                options: Vec::new(),
                placeholder: String::new(),
                value: json!(""),
            },
        ];
        let typed = |name: &str| {
            vec![
                name.to_string(),
                String::new(),
                String::new(),
                String::new(),
            ]
        };
        // A required field with nothing in it holds Send, naming it.
        assert_eq!(
            form_answers(
                &fields,
                &typed(" "),
                &[json!(""), json!("Large"), json!(true), Value::Null]
            ),
            Err("Name".into())
        );
        assert_eq!(
            form_answers(
                &fields,
                &typed("Ada"),
                &[json!(""), json!(""), json!(true), Value::Null]
            ),
            Err("Size".into())
        );
        // An optional one left empty is left out, and a toggle is on or off.
        assert_eq!(
            form_answers(
                &fields,
                &typed(" Ada "),
                &[json!(""), json!("Large"), json!(false), Value::Null]
            ),
            Ok(json!({"Name": "Ada", "Size": "Large", "Gift wrap": false}))
        );

        let mut m = in_chat();
        let form = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 1, "status": "done", "blocks": [
            {"kind": "card", "card": {"id": "card_1", "type": "form", "title": "Your order", "fields": [
                {"label": "Name", "kind": "text", "required": true, "value": ""},
                {"label": "Size", "kind": "choice", "required": true, "options": ["Small", "Large"], "value": ""}]}}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": form}));
        let error = |m: &Model| match m.shown()[0].blocks[0].card.clone().map(|c| c.body) {
            Some(CardBody::Form { error, sending, .. }) => (error, sending),
            _ => panic!("no form"),
        };
        // Send with nothing picked says which needs an answer, and sends nothing.
        assert!(m
            .send_form("msg_1", "card_1", &["Ada".into(), String::new()])
            .is_none());
        assert_eq!(error(&m), ("Size needs an answer.".to_string(), false));
        // Picked, it goes as one answer, the card saying so until the instance has it.
        m.pick_form("msg_1", "card_1", 1, json!("Small"));
        assert_eq!(error(&m).0, "");
        let f = m
            .send_form("msg_1", "card_1", &["Ada".into(), String::new()])
            .unwrap();
        assert_eq!(f["t"], "send");
        assert_eq!(
            f["form"],
            json!({"message": "msg_1", "card": "card_1", "answers": {"Name": "Ada", "Size": "Small"}})
        );
        assert_eq!(error(&m), (String::new(), true));
        let cid = f["cid"].as_str().unwrap().to_string();
        // It isn't a message waiting in the queue.
        m.take(&json!({"t": "core.queued", "cid": cid, "agent": "a_1", "text": ""}));
        assert!(m.queued.is_empty());
        // Refused, the card says why.
        m.take(&json!({"t": "error", "code": "bad_form", "message": "That form was sent already.", "ref": cid}));
        assert_eq!(
            error(&m),
            ("That form was sent already.".to_string(), false)
        );
        assert!(m.notices.is_empty());
    }

    #[test]
    fn a_risky_allow_is_held() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "run_1", "tool": "delete", "title": "Delete the agent Pip", "detail": null, "risky": true},
            {"call": "tc_2", "run": "run_1", "tool": "read", "title": "Read a file", "detail": null}]}));
        assert!(m.approvals[0].risky && !m.approvals[1].risky);
        let t0 = Instant::now();
        // A plain click on a question that isn't risky answers it.
        assert_eq!(m.press_allow("tc_2", t0).unwrap()["call"], "tc_2");
        // On a risky one, pressing only starts the hold, which fills as it's held.
        assert!(m.press_allow("tc_1", t0).is_none());
        let (held, hint) = m.hold_shown(t0 + HOLD / 2);
        assert_eq!(held.as_ref().map(|(c, _)| c.as_str()), Some("tc_1"));
        assert!((held.unwrap().1 - 0.5).abs() < 0.01 && hint.is_none());
        // Let go too soon: nothing's answered, and the card says to hold.
        assert!(m.release_allow(t0 + HOLD / 2).is_none());
        assert_eq!(m.hold_shown(t0 + HOLD / 2), (None, Some("tc_1".into())));
        assert!(!m.answering.contains_key("tc_1"));
        // The hint goes after a moment.
        assert_eq!(m.hold_shown(t0 + HOLD / 2 + HOLD_HINT), (None, None));
        // Held all the way, it's allowed then, without waiting to be let go.
        let t1 = t0 + Duration::from_secs(10);
        assert!(m.press_allow("tc_1", t1).is_none());
        assert!(m.hold_tick(t1 + HOLD / 3).is_none());
        let allowed = m.hold_tick(t1 + HOLD).unwrap();
        assert_eq!(
            (allowed["call"].clone(), allowed["allow"].clone()),
            (json!("tc_1"), json!(true))
        );
        assert_eq!(m.answering.get("tc_1"), Some(&(true, false)));
        assert!(m.release_allow(t1 + HOLD * 2).is_none() && !m.holding(t1 + HOLD * 2));
    }

    #[test]
    fn a_picture_sent_before_and_picked_again_has_its_thumbnail_fetched() {
        let mut m = Model::new();
        let picture = FileRef {
            file: "ab12".into(),
            name: "monday.png".into(),
            mime: "image/png".into(),
            size: 10,
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        };
        let notes = FileRef {
            file: "cd34".into(),
            name: "notes.md".into(),
            mime: "text/markdown".into(),
            ..picture.clone()
        };
        assert!(m.attach_sent(&picture) && m.attach_sent(&notes));
        let asked = m.file_fetches();
        let files: Vec<&str> = asked.iter().filter_map(|f| f["file"].as_str()).collect();
        // The picture's, for the composer to draw it from; not the notes'.
        assert_eq!(files, vec!["ab12"]);
        assert!(asked.iter().all(|f| f["thumb"] == true));
        assert!(m.file_fetches().is_empty());
    }

    #[test]
    fn a_badge_s_own_icons_are_fetched_as_thumbnails() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "run_1", "tool": "other", "title": "x", "detail": {},
             "shown": {"what": "mcp", "lines": [], "more": 0, "code": "", "raw": "", "title": "Search", "place": "acta · search",
                       "badges": [{"name": "acta", "initial": "A", "color": "mint", "icon": "ab12", "icon_dark": "cd34"}]}}]}));
        let b = &m.approvals[0].shown.badges[0];
        assert_eq!((b.icon_for(false), b.icon_for(true)), ("ab12", "cd34"));
        let asked = m.file_fetches();
        let files: Vec<&str> = asked.iter().filter_map(|f| f["file"].as_str()).collect();
        assert_eq!(files, vec!["ab12", "cd34"]);
        assert!(asked.iter().all(|f| f["thumb"] == true));
        // Asked for once, not again while they come.
        assert!(m.file_fetches().is_empty());
        // A badge without a dark one draws its own in both themes.
        let plain = Badge {
            icon: "ab12".into(),
            ..Badge::default()
        };
        assert_eq!(plain.icon_for(true), "ab12");
    }

    #[test]
    fn a_new_topic_asks_with_its_own_buttons_as_the_default_says() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "run_1", "tool": "other", "title": "Start this in a fresh session",
             "detail": {"reason": "This session holds 142k tokens. A fresh one starts from the chat's summary."},
             "yes": "Fresh session", "no": "Keep here"},
            {"call": "tc_2", "run": "run_1", "tool": "execute", "title": "Run ls", "detail": {"command": "ls"}}]}));
        assert_eq!(m.approvals[0].yes.as_deref(), Some("Fresh session"));
        assert_eq!(m.approvals[0].no.as_deref(), Some("Keep here"));
        assert_eq!(
            (m.approvals[1].yes.clone(), m.approvals[1].no.clone()),
            (None, None),
            "Allow and Deny"
        );
        assert_eq!(Defaults::of(&json!({})).new_topic, "fresh");
        assert_eq!(Defaults::of(&json!({"new_topic": "ask"})).new_topic, "ask");
    }

    #[test]
    fn a_question_shows_what_the_core_put_in_words() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "run_1", "tool": "other", "title": "Use search on the MCP server acta", "can_always": true,
             "detail": {"server": "acta", "tool": "search", "arguments": {"query": "invoices"}},
             "shown": {"what": "mcp", "lines": [{"label": "Query", "value": "invoices"}], "more": 0, "code": "", "raw": "",
                       "title": "Search", "place": "acta · search", "badges": [{"name": "acta", "initial": "A", "color": "mint"}],
                       "effect": {"kind": "changes", "words": "Can change"}, "reason": "To total them",
                       "steps": [{"title": "Fetch emails in Gmail", "badge": {"name": "gmail", "initial": "G", "color": "teal"},
                                  "chips": [{"label": "query", "value": "from:billing"}], "more": 2}], "steps_more": 1}},
            {"call": "tc_2", "run": "run_1", "tool": "execute", "title": "Run ls", "detail": {"command": "ls"}}]}));
        assert_eq!(m.approvals[0].kind, "other");
        let acta = Badge {
            name: "acta".into(),
            initial: "A".into(),
            color: "mint".into(),
            ..Badge::default()
        };
        let gmail = Badge {
            name: "gmail".into(),
            initial: "G".into(),
            color: "teal".into(),
            ..Badge::default()
        };
        assert_eq!(
            m.approvals[0].shown,
            Shown {
                what: "mcp".into(),
                lines: vec![AskLine {
                    label: "Query".into(),
                    value: "invoices".into(),
                    ..AskLine::default()
                }],
                title: "Search".into(),
                place: "acta · search".into(),
                badges: vec![acta],
                effect: ("changes".into(), "Can change".into()),
                steps: vec![Step {
                    title: "Fetch emails in Gmail".into(),
                    badge: Some(gmail),
                    chips: vec![("query".into(), "from:billing".into())],
                    more: 2,
                }],
                steps_more: 1,
                reason: "To total them".into(),
                ..Shown::default()
            }
        );
        // One the core didn't title takes the question's own title.
        assert_eq!(m.approvals[1].shown.title, "Run ls");
        // An id the instance named is its name, with what it is and the id (LOO-514).
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_3", "run": "run_1", "tool": "other", "title": "Changes a routine", "detail": {"id": "rt_2", "agent": "a_1", "note": "x"},
             "shown": {"what": "", "more": 0, "code": "", "raw": "", "title": "Changes a routine", "lines": [
                {"label": "Routine", "value": "Morning brief", "id": "rt_2", "kind": "routine"},
                {"label": "Agent", "value": "Juniper", "id": "a_1", "kind": "agent", "color": "sky"},
                {"label": "Note", "value": "x"}]}}]}));
        let lines = &m.approvals[0].shown.lines;
        assert_eq!(
            lines
                .iter()
                .map(|l| (
                    l.value.as_str(),
                    l.id.as_str(),
                    l.kind.as_str(),
                    l.color.as_str()
                ))
                .collect::<Vec<_>>(),
            vec![
                ("Morning brief", "rt_2", "routine", ""),
                ("Juniper", "a_1", "agent", "sky"),
                ("x", "", "", "")
            ]
        );
        assert_eq!(lines[0].label, "Routine");
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "run_1", "tool": "other", "title": "Use search on the MCP server acta", "can_always": true,
             "detail": {"server": "acta", "tool": "search", "arguments": {"query": "invoices"}},
             "shown": {"what": "mcp", "lines": [{"label": "Query", "value": "invoices"}], "more": 0, "code": "", "raw": "", "title": "Search"}},
            {"call": "tc_2", "run": "run_1", "tool": "execute", "title": "Run ls", "detail": {"command": "ls"}}]}));
        // One the core didn't put in words still shows all of it, under Details.
        assert_eq!(m.approvals[1].shown.raw, "{\n  \"command\": \"ls\"\n}");
        // Answered here, it says how until the instance takes it away.
        assert_eq!(
            m.answer("tc_1", true, false),
            json!({"t": "approve", "call": "tc_1", "allow": true, "always": false})
        );
        assert_eq!(m.answering.get("tc_1"), Some(&(true, false)));
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_2", "run": "run_1", "tool": "execute", "title": "Run ls", "detail": {"command": "ls"}}]}));
        assert!(m.answering.is_empty());
    }

    #[test]
    fn a_proposed_mcp_server_is_added_on_its_card() {
        let card = json!({"id": "mcp_add_tc_4", "type": "mcp_add", "title": "Add the MCP server acta", "call": "tc_4", "server": "acta", "command": "npx", "args": ["-y", "@acta/mcp"], "settings": [{"name": "ACTA_KEY", "in": "env", "secret": "ACTA_KEY", "have": false}, {"name": "ACTA_URL", "in": "env", "value": "https://acta.example"}], "state": "asking", "said": ""});
        let CardBody::McpAdd {
            call,
            command,
            args,
            settings,
            state,
            ..
        } = Card::of(&card).unwrap().body
        else {
            panic!("an mcp_add card");
        };
        assert_eq!(
            (call.as_str(), command.as_str(), state.as_str()),
            ("tc_4", "npx", "asking")
        );
        assert_eq!(args, vec![String::from("-y"), String::from("@acta/mcp")]);
        assert!(settings[0].wanted() && !settings[1].wanted());
        assert_eq!(settings[1].value, "https://acta.example");

        let mut m = Model::new();
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card}));
        assert!(m.mcp_stale, "the servers and secrets are loaded again");
        let f = m.answer_mcp_add(
            "tc_4",
            "add",
            &[(String::from("ACTA_KEY"), String::from("k"))],
        );
        assert_eq!(f["name"], "mcp.add_answer");
        assert_eq!(
            f["args"],
            json!({"call": "tc_4", "answer": "add", "secrets": {"ACTA_KEY": "k"}})
        );
        assert_eq!(
            m.answer_mcp_add("tc_4", "cancel", &[])["args"]["secrets"],
            json!({})
        );
        // A refusal, such as a secret not filled in, is said.
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": false, "error": {"code": "bad_request", "message": "Fill in ACTA_KEY first."}}));
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("Fill in ACTA_KEY first.")
        );
    }

    fn with_panel() -> Model {
        let mut m = Model::new();
        m.panel = Some(OpenPanel {
            plugin: Plugin {
                id: String::from("board"),
                ..Plugin::default()
            },
            files: Vec::new(),
        });
        m
    }

    #[test]
    fn hosts_as_the_core_keeps_them_and_finds_them() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.hosts_found", "found": [
            {"name": "vps", "target": "vps", "via": "ssh"},
            {"name": "box", "target": "box", "via": "tailscale"}
        ]}));
        assert_eq!(m.hosts_found.len(), 2);
        assert_eq!(m.hosts_found[1].via, "tailscale");
        // Adding one sends the core its target, and where it was found.
        assert_eq!(
            m.add_ssh_host(" box ", "tailscale"),
            Some(json!({"t": "host.add", "target": "box", "via": "tailscale"}))
        );
        assert_eq!(m.add_ssh_host("  ", "ssh"), None);
        // Once the core has it, it isn't offered any more.
        m.take(
            &json!({"t": "core.device", "tools": {"run_command": "ask"}, "hosts": [
                {"name": "box", "target": "box", "via": "tailscale", "mode": "ask"}
            ]}),
        );
        assert_eq!(
            m.hosts,
            vec![Host {
                name: "box".into(),
                target: "box".into(),
                via: "tailscale".into(),
                mode: "ask".into()
            }]
        );
        assert_eq!(m.hosts_found.len(), 1);
        assert_eq!(m.hosts_found[0].name, "vps");
        assert_eq!(
            m.set_ssh_host("box", "allow"),
            json!({"t": "host.set", "name": "box", "mode": "allow"})
        );
        assert_eq!(
            m.remove_ssh_host("box"),
            json!({"t": "host.remove", "name": "box"})
        );
        assert_eq!(m.scan_hosts(), json!({"t": "hosts.scan"}));
        // A core.device without hosts leaves them as they are.
        m.take(&json!({"t": "core.device", "tools": {}}));
        assert_eq!(m.hosts.len(), 1);
    }

    #[test]
    fn what_is_behind_across_the_app_as_the_first_core_says() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.updates", "all": true, "devices": [
            {"device": "app", "kind": "app", "version": "0.2.0", "latest": "0.2.1", "may": true, "can": true, "state": ""},
            {"device": "servers/2", "kind": "server", "version": "0.2.0", "latest": "0.2.1", "may": true, "can": false, "why": "In a container", "state": ""}
        ]}));
        assert!(m.behind_all && m.behind.len() == 2);
        assert!(m.behind[0].app && m.behind[0].may && m.behind[0].can);
        assert!(!m.behind[1].app && !m.behind[1].can && m.behind[1].why == "In a container");
        // What it asks the app to carry, and the app's own update once it's time.
        m.take(&json!({"t": "core.relay", "to": "servers/3", "frame": {"t": "server.update"}}));
        assert_eq!(m.relays.len(), 1);
        assert_eq!(m.relays[0].0, "servers/3");
        m.take(&json!({"t": "core.restart", "version": "0.2.1", "path": "C:/u/loom-setup.exe"}));
        assert_eq!(m.restart.as_deref(), Some("C:/u/loom-setup.exe"));
        // A core.server is kept for the app to hand the first core.
        m.take(&json!({"t": "core.server", "loom": "0.2.0", "latest": "0.2.1", "behind": true}));
        assert!(m.server_said.take().is_some());
    }

    #[test]
    fn brains_behind_are_rows_and_the_brains_page_hears_its_own() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.updates", "all": true, "devices": [
            {"device": "", "kind": "brain", "brain": "claude-acp", "name": "Claude Agent", "version": "0.11.2", "latest": "0.12.0", "may": true, "can": true, "state": ""}
        ]}));
        let b = &m.behind[0];
        assert!(!b.app && b.brain == "claude-acp" && b.name == "Claude Agent");
        assert_eq!(
            (b.version.as_str(), b.latest.as_str()),
            ("0.11.2", "0.12.0")
        );
        // A server's own row has no brain.
        m.take(&json!({"t": "core.updates", "all": true, "devices": [
            {"device": "servers/2", "kind": "server", "brain": "x", "version": "0.2.0", "latest": "0.2.1", "may": true, "can": true, "state": ""}
        ]}));
        assert!(m.behind[0].brain.is_empty());
        // This server's brains, from its core.server, with how each update stands.
        m.take(&json!({"t": "core.server", "loom": "0.7.1", "latest": "0.7.1", "behind": false, "brains": [
            {"name": "claude-acp", "version": "0.11.2", "latest": "0.12.0"},
            {"name": "gemini", "version": "0.9.0", "latest": "0.10.1", "update": {"state": "waiting"}},
            {"name": "amp", "version": "1.0", "latest": "1.1", "update": {"state": "failed", "why": "no build"}}
        ]}));
        assert_eq!(m.brains.len(), 3);
        assert!(m.brains[0].offered() && !m.brains[1].offered() && m.brains[2].offered());
        assert_eq!(m.brains[2].why, "no build");
        assert_eq!(
            m.update_brains(Some("gemini")),
            json!({"t": "brains.update", "name": "gemini"})
        );
        assert_eq!(m.update_brains(None), json!({"t": "brains.update"}));
        // None left: the page has nothing to update.
        m.take(&json!({"t": "core.server", "loom": "0.7.1", "latest": "0.7.1", "behind": false}));
        assert!(m.brains.is_empty());
    }

    #[test]
    fn an_update_in_a_container_says_its_steps() {
        let mut m = Model::new();
        // Without the updater: what to add for it.
        m.take(
            &json!({"t": "result", "id": "app.updates1", "ok": true, "value": {
            "version": "0.7.1", "auto": false, "may": true, "owner": true, "can": false,
            "why": "This instance runs in a container.", "container": true, "updater": false,
            "add_updater": "  loom-updater:\n    command: updater --service loom"}}),
        );
        let u = m.updates.clone().unwrap();
        assert!(u.container && !u.updater && !u.can);
        assert!(u.add_updater.contains("updater --service loom"));
        // Under way: each step, and the release's notes.
        m.take(&json!({"t": "instance.update", "state": "waiting", "version": "0.7.2",
            "container": true, "step": "wait", "from": "0.7.1",
            "steps": [
                {"step": "backup", "state": "done", "detail": "loom-2026-12-05-081200.tar.zst"},
                {"step": "pull", "state": "done"},
                {"step": "wait", "state": "now", "detail": "Pip is replying"},
                {"step": "switch", "state": "later"},
                {"step": "check", "state": "later"}],
            "release": {"version": "0.7.2", "date": 1, "url": "", "intro": "Signed on the Mac.", "sections": []}}));
        let su = m.server_update.clone().unwrap();
        assert!(su.container_going() && su.step == "wait" && su.from == "0.7.1");
        assert_eq!(su.steps.len(), 5);
        assert_eq!(su.steps[0].detail, "loom-2026-12-05-081200.tar.zst");
        assert_eq!(su.steps[2].state, "now");
        assert_eq!(su.release.as_ref().unwrap().intro, "Signed on the Mac.");
        // Gone back: not going, and why.
        m.take(
            &json!({"t": "instance.update", "state": "failed", "version": "0.7.2",
            "container": true, "step": "check", "back": true,
            "why": "Went back to 0.7.1: 0.7.2 didn't answer within 180 seconds"}),
        );
        let back = m.server_update.clone().unwrap();
        assert!(!back.container_going() && back.back && back.why.starts_with("Went back"));
        // The popup's row says the same.
        m.take(&json!({"t": "core.updates", "all": true, "devices": [
            {"device": "servers/2", "kind": "server", "version": "0.7.1", "latest": "0.7.2", "may": true, "can": true,
             "state": "failed", "container": true, "step": "check", "back": true, "error": "Went back to 0.7.1: 0.7.2 didn't answer"}]}));
        assert!(m.behind[0].container && m.behind[0].back && m.behind[0].step == "check");
        // What's new opens on that release.
        m.show_release(su.release.unwrap());
        assert!(m.whatsnew.open && m.whatsnew.shown()[0].version == "0.7.2");
    }

    #[test]
    fn a_check_the_person_asked_for_says_what_it_found() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.update", "id": "app.update", "error": {"code": "not_here", "message": "This build doesn't update itself."}}));
        assert_eq!(
            m.checked.take().as_deref(),
            Some("This build doesn't update itself.")
        );
        m.take(&json!({"t": "core.update", "id": "app.update", "error": {"code": "update", "message": "no network"}}));
        assert_eq!(
            m.checked.take().as_deref(),
            Some("The update check didn't work: no network")
        );
        m.take(
            &json!({"t": "core.update", "id": "app.update", "latest": true, "version": "0.2.4"}),
        );
        assert_eq!(
            m.checked.take().as_deref(),
            Some("loom 0.2.4 is the newest.")
        );
    }

    #[test]
    fn a_release_that_didnt_start_isnt_put_in_on_its_own() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.update", "version": "0.2.5", "path": "/u/0.2.5/loom-mac.dmg", "auto": true}));
        assert!(m.update.is_some() && m.update_auto);
        m.take(&json!({"t": "core.update", "version": "0.2.5", "path": "/u/0.2.5/loom-mac.dmg", "auto": false, "failed": "ended at once, exit status: 3"}));
        assert!(m.update.is_some() && !m.update_auto);
    }

    #[test]
    fn a_server_behind_and_its_update() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.server", "loom": "0.2.0", "latest": "0.2.1", "behind": true}));
        let v = m.version.clone().unwrap();
        assert!(v.behind && v.loom == "0.2.0" && v.latest == "0.2.1");
        m.take(&json!({"t": "core.release", "version": "0.2.1"}));
        assert_eq!(m.release.take().as_deref(), Some("0.2.1"));
        // How updates stand comes with each connection.
        m.take(&json!({"t": "synced", "seq": 0}));
        let asked = m.fetches();
        let ask = asked
            .iter()
            .find(|f| f["name"] == "instance.updates")
            .unwrap();
        m.take(&json!({"t": "result", "id": ask["id"], "ok": true, "value": {"version": "0.2.0", "auto": false, "may": true, "owner": true, "can": true, "update": {"state": ""}}}));
        let u = m.updates.clone().unwrap();
        assert!(u.may && u.owner && u.can && !u.auto);
        assert!(m.server_update.is_none(), "no update under way");
        let go = m.update_server(false);
        assert_eq!(go["name"], "instance.update");
        assert_eq!(go["args"]["now"], false);
        m.take(&json!({"t": "instance.update", "state": "waiting", "version": "0.2.1"}));
        assert_eq!(m.server_update.clone().unwrap().state, "waiting");
        // After the restart, welcome has no update under way.
        m.take(&json!({"t": "welcome", "device": "d_1", "loom": "0.2.1"}));
        assert!(m.server_update.is_none());
        let auto = m.set_auto_update(true);
        assert_eq!(auto["args"]["auto"], true);
    }

    #[test]
    fn the_door_sends_as_its_plugin() {
        let mut m = with_panel();
        let put = m
            .door(1, "data.put", &json!({"key": "k", "value": 3}))
            .unwrap();
        assert_eq!(put["name"], "plugin.data.put");
        assert_eq!(put["args"]["plugin"], "board");
        let cmd = m.door(2, "cmd", &json!({"name": "routine.list"})).unwrap();
        assert_eq!(cmd["name"], "plugin.cmd");
        assert_eq!(cmd["args"]["plugin"], "board");
        assert_eq!(cmd["args"]["name"], "routine.list");
        let said = m
            .door(3, "message_agent", &json!({"agent": "Main", "text": "hi"}))
            .unwrap();
        assert_eq!(said["name"], "plugin.message");
        assert_eq!(said["args"]["text"], "hi");
        assert!(m.door(4, "fetch", &json!({})).is_err());
    }

    #[test]
    fn an_empty_reply_is_left_out() {
        let reply = |blocks: Vec<Block>| Message {
            id: "msg_1".into(),
            role: "agent".into(),
            at: 1,
            blocks,
            live: false,
            queued: false,
            came: Came::Before,
            from_agent: None,
            routed: None,
            routine: String::new(),
            routine_name: String::new(),
            deleted: false,
            mentions: Vec::new(),
            sources: Vec::new(),
            learned: Vec::new(),
            answers: false,
            via: None,
            sent_to: None,
            outside: None,
            links: HashMap::new(),
            cards: Default::default(),
            threads: Default::default(),
            status: String::new(),
            pinned: false,
            reactions: Vec::new(),
            reply: None,
        };
        assert!(reply(Vec::new()).is_empty_reply());
        assert!(reply(vec![Block::text("text", "  \n".into())]).is_empty_reply());
        assert!(!reply(vec![Block::text("text", "Done.".into())]).is_empty_reply());
        assert!(!reply(vec![Block::text("tool", String::new())]).is_empty_reply());
        let live = Message {
            live: true,
            ..reply(Vec::new())
        };
        assert!(!live.is_empty_reply());
    }

    /// An agent's reply of these blocks: `text:…`, `thought:…`, `tool:CALL`, `card`.
    fn turn(blocks: &[&str], live: bool, status: &str) -> Message {
        let blocks = blocks
            .iter()
            .map(|b| match b.split_once(':') {
                Some(("tool", call)) => Block::of(&json!({"kind": "tool", "call": call})),
                Some((kind, text)) => Block::text(kind, text.to_string()),
                None => Block::of(
                    &json!({"kind": "card", "card": {"id": "card_1", "type": "facts", "title": "", "items": [{"label": "a", "value": "b"}]}}),
                ),
            })
            .collect();
        Message {
            id: "msg_1".into(),
            role: "agent".into(),
            at: 1,
            blocks,
            live,
            queued: false,
            came: Came::Before,
            from_agent: None,
            routed: None,
            routine: String::new(),
            routine_name: String::new(),
            deleted: false,
            mentions: Vec::new(),
            sources: Vec::new(),
            learned: Vec::new(),
            answers: false,
            via: None,
            sent_to: None,
            outside: None,
            links: HashMap::new(),
            cards: Default::default(),
            threads: Default::default(),
            pinned: false,
            reactions: Vec::new(),
            reply: None,
            status: status.into(),
        }
    }

    fn tools() -> Tools {
        let tool = |call: &str, title: &str| Tool {
            call: call.into(),
            run: "run_1".into(),
            title: title.into(),
            status: Some("done".into()),
            block: None,
            parent: None,
            ..Tool::default()
        };
        Tools::new(vec![tool("tc_1", "Search the web"), tool("tc_2", "ls")])
    }

    /// The same, with tc_1 still running.
    fn running_tools() -> Tools {
        let mut list = tools().list.clone();
        list[0].status = None;
        Tools::new(list)
    }

    const QUIET: Shows = Shows {
        tools: false,
        thoughts: false,
    };
    const EVERYTHING: Shows = Shows {
        tools: true,
        thoughts: true,
    };

    fn fold(words: &str, working: bool, parts: Vec<Part>) -> Part {
        Part::Fold {
            words: words.into(),
            icon: String::new(),
            working,
            nth: 0,
            parts,
        }
    }

    /// A done turn's fold of the steps that came after `nth` others.
    fn nth_fold(words: &str, nth: usize, parts: Vec<Part>) -> Part {
        Part::Fold {
            words: words.into(),
            icon: String::new(),
            working: false,
            nth,
            parts,
        }
    }

    #[test]
    fn a_finished_turn_reads_in_order_with_each_run_of_steps_folded() {
        let m = turn(
            &[
                "text:Checking first whether there's a release.",
                "thought:The person wants the newest.",
                "tool:tc_1",
                "text:OpenBot's data is in its folder.",
                "tool:tc_2",
                "text:Installed, and moved over.",
            ],
            false,
            "done",
        );
        // All its words are the answer; with the thought and tools hidden there are no
        // steps between them, and they're one group.
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![Part::Bubbles(vec![0, 3, 5])]
        );
        // Shown, each run of steps folds where it happened, between the words.
        assert_eq!(
            parts(&m, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                nth_fold(
                    "Took 2 steps",
                    0,
                    vec![Part::Block(1), Part::Tools(vec![2])]
                ),
                Part::Bubbles(vec![3]),
                nth_fold("Took 1 step", 1, vec![Part::Tools(vec![4])]),
                Part::Bubbles(vec![5]),
            ]
        );
        // A turn that only answered is the answer alone.
        let one = turn(&["thought:Easy.", "text:Yes."], false, "done");
        assert_eq!(parts(&one, &tools(), QUIET), vec![Part::Bubbles(vec![1])]);
        // One that starts with its steps folds them first, as one line.
        let first = turn(&["tool:tc_1", "tool:tc_2", "text:Found it."], false, "done");
        assert_eq!(
            parts(&first, &tools(), EVERYTHING),
            vec![
                fold("Took 2 steps", false, vec![Part::Tools(vec![0, 1])]),
                Part::Bubbles(vec![2]),
            ]
        );
        // A message kept before messages said how their turn ended reads as done.
        let old = turn(&["text:Looking.", "tool:tc_1", "text:Found it."], false, "");
        assert_eq!(
            parts(&old, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                fold("Took 1 step", false, vec![Part::Tools(vec![1])]),
                Part::Bubbles(vec![2]),
            ]
        );
    }

    /// The answer written before a call, and a line after it, are both the answer, with
    /// the call folded between them (#573).
    #[test]
    fn words_before_a_tool_call_are_the_answer_too() {
        let m = turn(
            &[
                "text:Back up nightly to the NAS, and weekly to B2.\n\nI'll add the restore test to your checklist.",
                "tool:tc_1",
                "text:I've added it to the checklist.",
            ],
            false,
            "done",
        );
        assert_eq!(
            parts(&m, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                fold("Took 1 step", false, vec![Part::Tools(vec![1])]),
                Part::Bubbles(vec![2]),
            ]
        );
        // Copy and the find box take both.
        assert_eq!(
            copy_text(&m, &tools()),
            "Back up nightly to the NAS, and weekly to B2.\n\nI'll add the restore test to your checklist.\n\nI've added it to the checklist."
        );
        assert_eq!(
            find_pieces(&m, &tools())
                .iter()
                .map(|(i, _)| *i)
                .collect::<Vec<_>>(),
            vec![0, 2]
        );
    }

    #[test]
    fn a_running_turns_plan_sits_just_over_its_working_line() {
        // A plan made early, then a card: while the turn runs, the card stays where it
        // came and the plan moves down to sit on the line of the step it's on.
        let m = turn(
            &[
                "plan:doing Read the notes",
                "tool:tc_1",
                "card",
                "tool:tc_2",
            ],
            true,
            "",
        );
        let shown = parts(&m, &tools(), EVERYTHING);
        assert_eq!(shown[..2], [Part::Block(2), Part::Block(0)]);
        assert!(matches!(&shown[2], Part::Fold { working: true, .. }));
        // Once it's done, the plan is back where it came, before its steps.
        let done = turn(
            &["plan:done Read the notes", "tool:tc_1", "card", "tool:tc_2"],
            false,
            "done",
        );
        assert_eq!(parts(&done, &tools(), EVERYTHING)[0], Part::Block(0));
    }

    #[test]
    fn a_pin_starts_with_what_was_said() {
        let m = turn(
            &[
                "text:Checking first whether there's a release.",
                "tool:tc_1",
                "text:Asked the shop; the notes are due at 15:00.",
                "plan:Read the notes",
                "text:Installed, and moved over.",
            ],
            false,
            "done",
        );
        // In the chat its steps fold under a line; as a pin, the line is left out and what
        // stays in view stays.
        assert!(matches!(
            parts(&m, &tools(), EVERYTHING)[1],
            Part::Fold { .. }
        ));
        assert_eq!(
            pin_parts(&m, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                Part::Bubbles(vec![2]),
                Part::Block(3),
                Part::Bubbles(vec![4]),
            ]
        );
        // A turn that only used tools still says so.
        let quiet = turn(&["tool:tc_1", "tool:tc_2"], false, "done");
        assert_eq!(
            pin_parts(&quiet, &tools(), QUIET),
            vec![Part::Quiet("Used 2 tools".into())]
        );
    }

    #[test]
    fn while_a_turn_runs_one_line_shows_the_step_it_is_on() {
        let tools = tools();
        let empty = turn(&[], true, "");
        assert_eq!(
            parts(&empty, &tools, QUIET),
            vec![thinking_fold("Thinking", vec![])]
        );
        let said = turn(&["text:Checking first.\nThen more."], true, "");
        assert_eq!(
            parts(&said, &tools, QUIET),
            vec![fold("Checking first.", true, vec![Part::Bubbles(vec![0])])]
        );
        let calling = turn(&["text:Checking first.", "tool:tc_1"], true, "");
        assert_eq!(
            parts(&calling, &running_tools(), QUIET),
            vec![fold("Search the web…", true, vec![Part::Bubbles(vec![0])])]
        );
        // Once that call has ended, with nothing after it yet, the agent is thinking.
        assert_eq!(
            parts(&calling, &tools, QUIET),
            vec![thinking_fold("Thinking", vec![Part::Bubbles(vec![0])])]
        );
        let thinking = turn(
            &["text:Checking first.", "tool:tc_1", "thought:Hm."],
            true,
            "",
        );
        assert_eq!(
            parts(&thinking, &tools, EVERYTHING),
            vec![thinking_fold(
                "Hm",
                vec![Part::Bubbles(vec![0]), Part::Tools(vec![1]), Part::Block(2)]
            )]
        );
    }

    /// A running turn's fold while its agent thinks: the brain, and its line.
    fn thinking_fold(words: &str, parts: Vec<Part>) -> Part {
        Part::Fold {
            words: words.into(),
            icon: "think".into(),
            working: true,
            nth: 0,
            parts,
        }
    }

    #[test]
    fn a_thought_is_one_short_line_of_what_its_about() {
        // The newest of the bold headings Claude's summarised thoughts have.
        assert_eq!(
            thought_line("**Checking the CI run**\n\nThe last run on main failed in the e2e job."),
            "Checking the CI run"
        );
        assert_eq!(
            thought_line("**Checking the CI run**\n\nIt failed.\n\n**Reading the e2e log**\n\nThe"),
            "Reading the e2e log"
        );
        // One still streaming keeps the heading before it.
        assert_eq!(
            thought_line("**Checking the CI run**\n\nIt failed.\n\n**Reading the e2"),
            "Checking the CI run"
        );
        // Without one, the first sentence of its newest part, cut at about 60 characters.
        assert_eq!(
            thought_line("The user wants the cabins compared. I should look at prices first."),
            "The user wants the cabins compared"
        );
        let long = thought_line(
            "I need to figure out whether the upload failed because the token expired or because the file was too large",
        );
        assert!(long.ends_with('…') && long.chars().count() <= 61, "{long}");
        assert!(!long.contains("too large"));
        // Nothing to go on yet.
        assert_eq!(thought_line(""), "Thinking");
        assert_eq!(thought_line("  \n\n "), "Thinking");
    }

    #[test]
    fn an_answer_before_the_last_tool_call_is_still_the_answer() {
        let m = turn(&["text:I'll tidy up after.", "tool:tc_2"], false, "done");
        assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Bubbles(vec![0])]);
        assert_eq!(
            parts(&m, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                fold("Took 1 step", false, vec![Part::Tools(vec![1])]),
            ]
        );
    }

    #[test]
    fn a_turn_cut_short_keeps_what_it_had() {
        for status in ["cancelled", "failed", "limit"] {
            let m = turn(
                &["text:Looking.", "tool:tc_1", "text:Found two."],
                false,
                status,
            );
            // With the tool hidden, the two are one group of bubbles.
            assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Bubbles(vec![0, 2])]);
            assert_eq!(
                parts(&m, &tools(), EVERYTHING),
                vec![
                    Part::Bubbles(vec![0]),
                    Part::Tools(vec![1]),
                    Part::Bubbles(vec![2]),
                ]
            );
        }
    }

    #[test]
    fn cards_and_questions_stay_in_view() {
        let m = turn(
            &[
                "text:Looking.",
                "card",
                "tool:tc_1",
                "text:Which one do you want?",
                "tool:tc_2",
                "text:Done.",
            ],
            false,
            "done",
        );
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![
                Part::Bubbles(vec![0]),
                Part::Block(1),
                Part::Bubbles(vec![3, 5]),
            ]
        );
        // A card between steps keeps its place, with a fold each side.
        assert_eq!(
            parts(&m, &tools(), EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                Part::Block(1),
                nth_fold("Took 1 step", 0, vec![Part::Tools(vec![2])]),
                Part::Bubbles(vec![3]),
                nth_fold("Took 1 step", 1, vec![Part::Tools(vec![4])]),
                Part::Bubbles(vec![5]),
            ]
        );
        // While it runs, the card shows, and so does a question once more came after it.
        let running = turn(
            &["text:Looking.", "card", "text:Which one?", "tool:tc_1"],
            true,
            "",
        );
        assert_eq!(
            parts(&running, &running_tools(), QUIET),
            vec![
                Part::Block(1),
                Part::Bubbles(vec![2]),
                fold("Search the web…", true, vec![Part::Bubbles(vec![0])]),
            ]
        );
        // Words still coming that end in a question mark for now aren't one yet.
        let coming = turn(&["text:Which one?"], true, "");
        assert_eq!(
            parts(&coming, &tools(), QUIET),
            vec![fold("Which one?", true, vec![Part::Bubbles(vec![0])])]
        );
    }

    #[test]
    fn a_turn_that_only_used_hidden_tools_says_so() {
        let one = turn(&["tool:tc_2"], false, "done");
        assert_eq!(
            parts(&one, &tools(), QUIET),
            vec![Part::Quiet("Used ls".into())]
        );
        let two = turn(&["tool:tc_1", "tool:tc_2"], false, "done");
        assert_eq!(
            parts(&two, &tools(), QUIET),
            vec![Part::Quiet("Used 2 tools".into())]
        );
        assert_eq!(
            parts(&two, &tools(), EVERYTHING),
            vec![fold("Took 2 steps", false, vec![Part::Tools(vec![0, 1])])]
        );
    }

    #[test]
    fn waiting_for_permission_is_not_running_the_command() {
        let mut m = Model::new();
        let call = "tc_1".to_string();
        let tools = json!({"t":"core.data","what":"tools","items":[
            {"call":"tc_1","title":"cargo test","doing":"Running a command"}
        ]});
        let asks = json!({"t":"core.data","what":"approvals","items":[{"call":"tc_1"}]});
        let cleared = json!({"t":"core.data","what":"approvals","items":[]});
        for snapshots in [[&tools, &asks], [&asks, &tools]] {
            for snapshot in snapshots {
                m.take(snapshot);
            }
            assert_eq!(tool_doing(Some(&call), &m.tools), "Waiting for approval");
            m.take(&cleared);
            assert_eq!(tool_doing(Some(&call), &m.tools), "Running a command");
        }
    }

    #[test]
    fn a_refused_step_does_not_say_the_action_happened() {
        let turn = turn(&["tool:tc_1"], false, "done");
        let denied = Tools::new(vec![Tool {
            call: "tc_1".into(),
            title: "cargo test".into(),
            did: "Ran a command".into(),
            status: Some("denied".into()),
            ..Tool::default()
        }]);
        assert_eq!(tool_did(Some(&"tc_1".into()), &denied), "cargo test");
        assert_eq!(
            parts(&turn, &denied, QUIET),
            vec![Part::Quiet("Denied".into())]
        );
    }

    #[test]
    fn steps_say_what_they_do_in_plain_words() {
        let worded = Tools::new(vec![Tool {
            call: "tc_1".into(),
            run: "run_1".into(),
            title: "Run on aaen-vps: tailscale serve --https=8444".into(),
            name: "run_command".into(),
            doing: "Turning on HTTPS for port 8444".into(),
            did: "Turned on HTTPS for port 8444".into(),
            ..Tool::default()
        }]);
        // While it runs, the line is what the call is doing, not its command.
        let running = turn(&["text:Done reading.", "tool:tc_1"], true, "");
        assert_eq!(
            parts(&running, &worded, EVERYTHING),
            vec![fold(
                "Turning on HTTPS for port 8444…",
                true,
                vec![Part::Bubbles(vec![0]), Part::Tools(vec![1])]
            )]
        );
        // Words the call's step was made of are the step, not one more.
        let said = Tools::new(vec![Tool {
            said: true,
            ..worded[0].clone()
        }]);
        let done = turn(
            &[
                "text:Let me turn on HTTPS for port 8444.",
                "tool:tc_1",
                "text:Done.",
            ],
            false,
            "done",
        );
        assert_eq!(
            parts(&done, &said, EVERYTHING),
            vec![
                fold("Took 1 step", false, vec![Part::Tools(vec![1])]),
                Part::Bubbles(vec![2]),
            ]
        );
        // Done with only hidden calls, it says what the one did.
        let one = turn(&["tool:tc_1"], false, "done");
        assert_eq!(
            parts(&one, &worded, QUIET),
            vec![Part::Quiet("Turned on HTTPS for port 8444".into())]
        );
        // A call from an instance before the words keeps its title.
        assert_eq!(tool_doing(Some(&"tc_2".into()), &tools()), "ls");
        assert_eq!(took(1), "Took 1 step");
    }

    #[test]
    fn a_step_shows_the_agents_own_line_after_its_kind() {
        let lines = Tools::new(vec![
            Tool {
                call: "tc_1".into(),
                run: "run_1".into(),
                title: "Check train times from Oslo to Voss".into(),
                name: "Bash".into(),
                doing: "Checking train times from Oslo to Voss".into(),
                did: "Checked train times from Oslo to Voss".into(),
                icon: "command".into(),
                status: Some("done".into()),
                ..Tool::default()
            },
            Tool {
                call: "tc_2".into(),
                run: "run_1".into(),
                title: "mcp__loom__run_code".into(),
                name: "run_code".into(),
                doing: "Comparing the three cabins by price and distance".into(),
                did: "Compared the three cabins by price and distance".into(),
                icon: "script".into(),
                ..Tool::default()
            },
        ]);
        // While it runs, the line is the call it's on, after its kind's icon.
        let running = turn(&["tool:tc_1", "tool:tc_2"], true, "");
        assert_eq!(
            parts(&running, &lines, EVERYTHING),
            vec![Part::Fold {
                words: "Comparing the three cabins by price and distance…".into(),
                icon: "script".into(),
                working: true,
                nth: 0,
                parts: vec![Part::Tools(vec![0, 1])],
            }]
        );
        // Words, or thinking, have no icon.
        let words = turn(&["tool:tc_1", "text:Two cabins are free."], true, "");
        assert!(
            matches!(&parts(&words, &lines, EVERYTHING)[0], Part::Fold { icon, .. } if icon.is_empty())
        );
        // Once its newest call has ended, with nothing after it yet, the agent is
        // thinking, and not still on that call, though no thoughts stream.
        let after = turn(&["tool:tc_2", "tool:tc_1"], true, "");
        assert_eq!(
            parts(&after, &lines, EVERYTHING),
            vec![thinking_fold("Thinking", vec![Part::Tools(vec![0, 1])])]
        );
        // Each step in the list has its own.
        assert_eq!(tool_icon(Some(&"tc_1".into()), &lines), "command");
        assert_eq!(
            tool_did(Some(&"tc_1".into()), &lines),
            "Checked train times from Oslo to Voss"
        );
        // And one from an instance before kinds has none.
        assert_eq!(tool_icon(Some(&"tc_2".into()), &tools()), "");
    }

    #[test]
    fn a_persons_message_keeps_all_it_has() {
        let m = Message {
            role: "person".into(),
            ..turn(&["text:One.", "text:Two."], false, "")
        };
        assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Bubbles(vec![0, 1])]);
    }

    #[test]
    fn joined_bubbles_round_only_their_outer_corners() {
        use crate::tokens::radius::{BUBBLE as B, BUBBLE_JOINED as J};
        assert_eq!(Joined::at(0, 1), Joined::default());
        assert_eq!(
            [Joined::at(0, 3), Joined::at(1, 3), Joined::at(2, 3)],
            [
                Joined {
                    above: false,
                    below: true
                },
                Joined {
                    above: true,
                    below: true
                },
                Joined {
                    above: true,
                    below: false
                },
            ]
        );
        let c = |tl, tr, br, bl| Corners { tl, tr, br, bl };
        // The person's on the right: round alone, smaller on the right where it joins.
        assert_eq!(corners(true, Joined::at(0, 1)), c(B, B, B, B));
        assert_eq!(corners(true, Joined::at(0, 3)), c(B, B, J, B));
        assert_eq!(corners(true, Joined::at(1, 3)), c(B, J, J, B));
        assert_eq!(corners(true, Joined::at(2, 3)), c(B, J, B, B));
        // An agent's on the left, its top corner by the thread always small.
        assert_eq!(corners(false, Joined::at(0, 1)), c(J, B, B, B));
        assert_eq!(corners(false, Joined::at(0, 3)), c(J, B, B, J));
        assert_eq!(corners(false, Joined::at(1, 3)), c(J, B, B, J));
        assert_eq!(corners(false, Joined::at(2, 3)), c(J, B, B, B));
        const { assert!(J < B) };
    }

    #[test]
    fn a_file_reads_as_a_link_where_it_was_attached() {
        let file = |sha: &str, name: &str| FileRef {
            file: sha.into(),
            name: name.into(),
            mime: "image/png".into(),
            size: 13,
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        };
        let attached = |name: &str| Attachment {
            id: name.into(),
            name: name.into(),
            path: String::new(),
            file: None,
            error: None,
        };
        assert_eq!(free_name("image", "png", &[]), "image.png");
        let waiting = [attached("image.png"), attached("image 2.png")];
        assert_eq!(free_name("image", "png", &waiting), "image 3.png");
        let files = [file("aa", "image.png"), file("bb", "odd]name.png")];
        assert_eq!(
            link_files("look [image.png] and [odd]name.png]", &files),
            "look [image.png](loom-file:aa) and [odd]name.png]"
        );
    }

    fn picture(sha: &str, name: &str) -> FileRef {
        FileRef {
            file: sha.into(),
            name: name.into(),
            mime: "image/png".into(),
            size: 13,
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        }
    }

    #[test]
    fn two_or_more_pictures_together_are_one_stack() {
        let doc = FileRef {
            file: "dd".into(),
            name: "notes.txt".into(),
            mime: "text/plain".into(),
            size: 4,
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        };
        let mut m = turn(&["text:Here."], false, "done");
        m.blocks.push(Block::file(picture("aa", "a.png")));
        m.blocks.push(Block::file(picture("bb", "b.png")));
        m.blocks.push(Block::file(picture("cc", "c.png")));
        m.blocks.push(Block::file(doc.clone()));
        m.blocks.push(Block::file(picture("ee", "e.png")));
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![
                Part::Bubbles(vec![0]),
                Part::Pictures(vec![1, 2, 3]),
                Part::Block(4),
                Part::Block(5),
            ]
        );
        // A person's: every picture in one stack, the other files after it.
        m.role = "person".into();
        m.blocks.remove(0);
        assert_eq!(
            file_parts(&m),
            vec![Part::Pictures(vec![0, 1, 2, 4]), Part::Block(3)]
        );
        // One picture stays as it is.
        m.blocks = vec![Block::file(picture("aa", "a.png")), Block::file(doc)];
        assert_eq!(file_parts(&m), vec![Part::Block(0), Part::Block(1)]);
    }

    /// A file block as a finished reply has it, placed with `fit`.
    fn fitted(f: FileRef, fit: &str) -> Block {
        let mut b = Block::file(f);
        b.fit = Fit::of(&json!({ "fit": fit }));
        b
    }

    /// A piece of the answer, as a finished reply has it cut around what's placed in it.
    fn piece(text: &str) -> Block {
        Block {
            answer: true,
            ..Block::text("text", text.into())
        }
    }

    #[test]
    fn placed_files_sit_inside_or_beside_the_words() {
        let page = FileRef {
            mime: "text/html".into(),
            ..picture("pp", "Voss weather.html")
        };
        let mut m = turn(&[], false, "done");
        m.blocks = vec![
            piece("A weekend that works."),
            fitted(page.clone(), "inside"),
            piece("Saturday looks dry."),
            fitted(picture("aa", "voss.png"), "beside"),
            piece("Sunday rains."),
        ];
        // The page in the bubble with the words around it, each piece of the answer in
        // view, and the picture beside the words after it.
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![
                Part::Held(vec![0, 1, 2]),
                Part::Beside {
                    item: 3,
                    words: vec![4]
                },
            ]
        );
        assert_eq!(parts(&m, &tools(), QUIET)[0].words(&m), vec![0, 2]);
        // With no words after it, beside those before it.
        m.blocks.truncate(4);
        m.blocks.remove(1);
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![Part::Beside {
                item: 2,
                words: vec![0, 1]
            }]
        );
        // Beside or inside no words at all, it's across, as a picture across is.
        m.blocks = vec![
            fitted(page, "inside"),
            fitted(picture("aa", "a.png"), "beside"),
        ];
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![Part::Block(0), Part::Block(1)]
        );
        // Pictures inside or beside words aren't stacked with those across.
        m.blocks = vec![
            Block::file(picture("aa", "a.png")),
            fitted(picture("bb", "b.png"), "inside"),
            Block::file(picture("cc", "c.png")),
        ];
        assert_eq!(
            parts(&m, &tools(), QUIET),
            vec![Part::Block(0), Part::Block(1), Part::Block(2)]
        );
    }

    #[test]
    fn a_view_placed_inside_the_words_is_held_with_them() {
        let view = json!({"id": "view_1", "v": 1, "title": "T", "width": "fill", "rev": 0,
            "tree": {"t": "box", "id": "n0", "c": []}});
        let mut m = turn(&[], false, "done");
        m.blocks = vec![
            piece("Here's the week."),
            Block::of(&json!({"kind": "view", "view": view, "fit": "inside"})),
            piece("Saturday looks dry."),
        ];
        assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Held(vec![0, 1, 2])]);
        assert_eq!(parts(&m, &tools(), QUIET)[0].words(&m), vec![0, 2]);
        // Inside no words, it's across.
        m.blocks.retain(|b| b.kind == "view");
        assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Block(0)]);
    }

    #[test]
    fn a_reply_with_nothing_placed_shows_only_its_answer() {
        // All its words are the answer, one group of bubbles.
        let m = turn(&["text:Looking.", "text:Here it is."], false, "done");
        assert_eq!(parts(&m, &tools(), QUIET), vec![Part::Bubbles(vec![0, 1])]);
    }

    #[test]
    fn a_stacks_names_leave_the_words_where_they_only_list_it() {
        let stack = [
            picture("aa", "a.png"),
            picture("bb", "b.png"),
            picture("cc", "Screenshot 2026-11-24 at 02.11.35.png"),
        ];
        let names = "[a.png] [b.png] [Screenshot 2026-11-24 at 02.11.35.png]";
        assert_eq!(unmark_stacked(names, &stack), "");
        assert_eq!(
            unmark_stacked(&format!("{names} what changed?"), &stack),
            "what changed?"
        );
        assert_eq!(
            unmark_stacked(&format!("Look at these:\n{names}"), &stack),
            "Look at these:"
        );
        assert_eq!(
            unmark_stacked("[a.png]\n[b.png]\nwhich is better?", &stack),
            "which is better?"
        );
        // One among other words is part of what was said.
        assert_eq!(
            unmark_stacked("compare [a.png] with [b.png]", &stack),
            "compare [a.png] with [b.png]"
        );
        // A name that isn't the stack's stays, and so do the lines it doesn't touch.
        assert_eq!(
            unmark_stacked("  code\n[a.png] [b.png] [other.png]", &stack),
            "code\n[other.png]"
        );
        assert_eq!(unmark_stacked("hi [a.png]", &[]), "hi [a.png]");
    }

    #[test]
    fn a_pictures_size_comes_with_it() {
        let f = FileRef::of(
            &json!({"file": "aa", "name": "a.png", "mime": "image/png", "size": 9, "width": 4000, "height": 3000}),
        );
        assert_eq!(f.shown_size(), Some((4000, 3000)));
        let old =
            FileRef::of(&json!({"file": "aa", "name": "a.png", "mime": "image/png", "size": 9}));
        assert_eq!(old.shown_size(), None);
    }

    #[test]
    fn a_video_is_drawn_as_a_view_of_one_player_and_fetched_whole() {
        let clip = FileRef::of(
            &json!({"file": "ab12", "name": "IMG_0042", "mime": "video/quicktime",
            "size": 9, "width": 1080, "height": 1920}),
        );
        assert!(clip.video_type() && !clip.image());
        assert_eq!(clip.video_name(), "IMG_0042.mov");
        let named = FileRef::of(&json!({"file": "cd34", "name": "Demo.MP4", "mime": "video/mp4"}));
        assert_eq!(named.video_name(), "Demo.MP4");
        // A WebM is a file: the iPhone's and a Mac's decoders don't read it.
        assert!(
            !FileRef::of(&json!({"file": "ef", "name": "a.webm", "mime": "video/webm"}))
                .video_type()
        );
        // One `<video>`, with its bar, its picture's shape, and nothing playing by itself.
        let view = clip.video_view(&video_view_id(&clip.file)).expect("a view");
        assert_eq!(view.id, "video-ab12");
        assert_eq!(view.pictures(), vec!["ab12"]);
        assert_eq!(view.media_names()["ab12"], "IMG_0042.mov");
        let crate::weft::Kind::Media {
            video,
            controls,
            autoplay,
            looped,
            aspect,
            ..
        } = &view.tree.kind
        else {
            panic!("not a player: {:?}", view.tree.kind);
        };
        assert!(*video && *controls && !*autoplay && !*looped);
        assert!((aspect - 1080.0 / 1920.0).abs() < 1e-6);
        let square = named.video_view("v").expect("a view");
        assert!(
            matches!(&square.tree.kind, crate::weft::Kind::Media { aspect, .. } if (aspect - 16.0 / 9.0).abs() < 1e-6)
        );
        // Shown in the chat, it's fetched whole, by its name, where the app plays it.
        let mut m = Model::new();
        let block = json!({"kind": "file", "file": "ab12", "name": "IMG_0042", "mime": "video/quicktime", "size": 9});
        let msg =
            m.message_of(&json!({"id": "msg_1", "role": "person", "at": 1, "blocks": [block]}));
        m.messages.push(msg);
        let asked = m.file_fetches();
        let whole: Vec<(&str, &str)> = asked
            .iter()
            .filter(|f| f["thumb"].is_null())
            .filter_map(|f| Some((f["file"].as_str()?, f["name"].as_str()?)))
            .collect();
        if crate::weft::video::DECODES {
            assert_eq!(whole, vec![("ab12", "IMG_0042.mov")]);
        } else {
            assert!(whole.is_empty());
        }
        assert!(asked.iter().all(|f| f["thumb"].is_null()));
    }

    #[test]
    fn the_viewer_steps_through_the_stack_it_opened_on() {
        let mut m = Model::new();
        let stack = [picture("aa", "a.png"), picture("bb", "b.png")];
        assert!(m.view_stack(&stack).is_some());
        assert_eq!(m.viewing.as_ref().map(|f| f.file.as_str()), Some("aa"));
        assert_eq!(m.viewer_pictures(), stack.to_vec());
        assert!(m.view_step(-1).is_none());
        assert!(m.view_step(1).is_some());
        assert_eq!(m.viewing.as_ref().map(|f| f.file.as_str()), Some("bb"));
        assert!(m.view_step(1).is_none());
        // A picture opened on its own goes back to the chat's.
        m.view(&picture("zz", "z.png"));
        assert!(m.viewer_pictures().is_empty());
    }

    #[test]
    fn a_message_waiting_to_be_sent_shows_its_files() {
        let mut m = Model::new();
        m.selected = Some("a_1".into());
        let up = m.attach("C:/x/image.png");
        let id = up["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "core.file", "id": id, "file": {"file": "aa", "name": "image.png", "mime": "image/png", "size": 13}}));
        assert!(m.attachments[0].image());
        let sent = m.send("look [image.png]").unwrap();
        assert_eq!(sent["files"], json!(["aa"]));
        m.take(&json!({"t": "core.queued", "cid": "m_1", "agent": "a_1", "text": "look [image.png]", "files": ["aa"]}));
        let shown = m.shown();
        let waiting = shown.iter().find(|x| x.queued).unwrap();
        let f = waiting.blocks.iter().find_map(|b| b.file.clone()).unwrap();
        assert_eq!((f.name.as_str(), f.image()), ("image.png", true));
        assert_eq!(m.pictures().len(), 1);
    }

    #[test]
    fn the_persons_messages_next_to_each_other_join() {
        let person = |text: &str, from: Option<&str>| Message {
            role: "person".into(),
            from_agent: from.map(str::to_string),
            routed: None,
            routine: String::new(),
            routine_name: String::new(),
            deleted: false,
            ..turn(&[text], false, "")
        };
        let rows = [
            person("text:One", None),
            person("text:Two", None),
            turn(&["text:Hi."], false, "done"),
            person("text:Three", None),
            person("text:From Ann", Some("Ann")),
            person("file:", None),
            person("text:Four", None),
        ];
        let mut with_approval: Vec<Option<&Message>> = rows.iter().map(Some).collect();
        with_approval.push(None);
        let j = person_joins(&with_approval);
        let (alone, first, last) = (
            Joined::default(),
            Joined::at(0, 2),
            Joined {
                above: true,
                below: false,
            },
        );
        // Another agent's isn't the person's, and a message without words has no bubble.
        assert_eq!(
            j,
            vec![first, last, alone, alone, alone, alone, alone, alone]
        );
    }

    #[test]
    fn copy_takes_a_messages_words_and_a_replys_answer() {
        let person = Message {
            role: "person".into(),
            ..turn(&["text:One", "text:Two "], false, "")
        };
        assert_eq!(copy_text(&person, &Tools::default()), "One\n\nTwo");
        let reply = turn(
            &["text:Looking.", "tool:", "text:Here it is."],
            false,
            "done",
        );
        assert_eq!(
            copy_text(&reply, &Tools::default()),
            "Looking.\n\nHere it is."
        );
        // The person's own emoji copy as their names, but in code as written, as a
        // selection copies them (LOO-373).
        let emoji = Message {
            role: "person".into(),
            ..turn(
                &["text:so <:party_cat:e_3> and `<:party_cat:e_3>`"],
                false,
                "",
            )
        };
        assert_eq!(
            copy_text(&emoji, &Tools::default()),
            "so :party_cat: and `<:party_cat:e_3>`"
        );
    }

    #[test]
    fn a_screen_reader_hears_the_words_without_their_marks() {
        assert_eq!(
            spoken("## Found\nhere is **what I found** in `notes/hours.md`, with a [link](https://example.com)."),
            "Found\nhere is what I found in notes/hours.md, with a link."
        );
        assert_eq!(
            spoken("> __bold__ and ![a chart](x.png)"),
            "bold and a chart"
        );
        assert_eq!(
            spoken("snake_case [stays] ~~gone~~"),
            "snake_case [stays] gone"
        );
        assert_eq!(spoken("日本語の*テスト*"), "日本語のテスト");
    }

    #[test]
    fn a_quote_is_one_plain_line() {
        assert_eq!(
            one_line("I can:\n\n- create agents\n* **pin** them\n1. first\n- [ ] later\n\n---\n## Next\n| a | b |\n|---|---|"),
            "I can: create agents pin them 1. first later Next a b"
        );
        assert_eq!(one_line("  \n\n "), "");
        let long = one_line(&"word ".repeat(200));
        assert_eq!(long.chars().count(), QUOTE_MOST + 1);
        assert!(long.ends_with('…') && !long.contains('\n'));
    }

    #[test]
    fn plain_words_keep_their_marks_in_markdown() {
        assert_eq!(plain_md("2 * 3 = 6"), "2 \\* 3 \\= 6");
        assert_eq!(
            plain_md("# see <b> at https://x.no_y"),
            "\\# see \\<b\\> at https\\:\\/\\/x\\.no\\_y"
        );
        assert_eq!(plain_md("“quoted” æøå 🙂"), "“quoted” æøå 🙂");
    }

    #[test]
    fn someone_elses_messages_join_as_theirs_and_are_named_once_in_their_stretch() {
        const MIN: i64 = 60 * 1000;
        let from = |who: Option<(&str, &str)>, text: &str, at: i64| Message {
            role: "person".into(),
            at,
            outside: who.map(|(id, name)| chat::Who {
                id: id.into(),
                name: name.into(),
            }),
            ..turn(&[text], false, "")
        };
        let reply = |at: i64| Message {
            at,
            ..turn(&["text:On it."], false, "done")
        };
        let ola = Some(("9002", "Ola"));
        let kari = Some(("9003", "Kari"));
        let start = 10 * MIN;
        let rows = [
            from(ola, "text:Can you whitelist my cousin?", start),
            from(ola, "text:Sondre_09", start + MIN),
            from(None, "text:Go ahead.", start + 2 * MIN),
            reply(start + 3 * MIN),
            from(ola, "text:Thanks!", start + 4 * MIN),
            from(kari, "text:Me too?", start + 5 * MIN),
            from(ola, "text:And me again", start + 6 * MIN),
            from(ola, "text:After a pause", start + 60 * MIN),
        ];
        let list: Vec<Option<&Message>> = rows.iter().map(Some).collect();
        let f = flow(&list, |_| 0);
        // Ola's two join, but not with the person's own, nor with Kari's.
        assert_eq!(f[0].joined, Joined::at(0, 2));
        assert_eq!(f[1].joined, Joined::at(1, 2));
        assert_eq!(f[2].joined, Joined::default());
        assert_eq!(f[5].joined, Joined::default());
        assert_eq!(f[6].joined, Joined::default());
        // Named over the first of their stretch, again once someone else on Discord
        // wrote, and after a time line; never the person's own or a reply.
        let named: Vec<usize> = (0..f.len()).filter(|&i| f[i].named).collect();
        assert_eq!(named, vec![0, 5, 6, 7]);
        assert!(rows[0].theirs().is_some() && rows[2].theirs().is_none());
        // The agent's reply is still named as the first after the line.
        assert!(f[3].head);
    }

    #[test]
    fn a_time_line_goes_where_the_chat_paused_and_a_reply_is_named_once_after_it() {
        const MIN: i64 = 60 * 1000;
        let at = |m: Message, at: i64| Message { at, ..m };
        let person = |text: &str| Message {
            role: "person".into(),
            ..turn(&[text], false, "")
        };
        let reply = || turn(&["text:Hi."], false, "done");
        // A day is 1000 minutes here, so the last message is on a new day.
        let start = 10 * MIN;
        let rows = [
            at(person("text:One"), start),
            at(reply(), start + MIN),
            at(person("text:Two"), start + 2 * MIN),
            at(reply(), start + 3 * MIN),
            at(person("text:Three"), start + 40 * MIN),
            at(person("text:Four"), start + 41 * MIN),
            at(reply(), start + 42 * MIN),
            Message {
                queued: true,
                came: Came::Before,
                ..at(person("text:Waiting"), 0)
            },
            at(person("text:Five"), 1000 * MIN + 5 * MIN),
        ];
        let mut list: Vec<Option<&Message>> = rows.iter().map(Some).collect();
        list.insert(7, None);
        let f = flow(&list, |t| t / (1000 * MIN));
        let lines: Vec<usize> = (0..f.len()).filter(|&i| f[i].line).collect();
        let heads: Vec<usize> = (0..f.len()).filter(|&i| f[i].head).collect();
        // The first message, a pause of half an hour, and a new day; not the queued one.
        assert_eq!(lines, vec![0, 4, 9]);
        // The first reply after each line has its name; the next in the stretch doesn't.
        assert_eq!(heads, vec![1, 6]);
        // Three and Four join, since no line comes between them.
        assert_eq!(f[4].joined, Joined::at(0, 2));
        assert_eq!(f[5].joined, Joined::at(1, 2));
        // Waiting and Five would join, but a line comes between them.
        assert_eq!(f[8].joined, Joined::default());
        assert_eq!(f[9].joined, Joined::default());

        // A reply still being written, after a steered message, sits in its stretch: no
        // empty time line above it, and no name again.
        let live = [
            at(person("text:Fix it"), start),
            at(reply(), start + MIN),
            at(person("text:Does it work?"), start + 2 * MIN),
            Message {
                live: true,
                ..at(reply(), i64::MAX)
            },
        ];
        let list: Vec<Option<&Message>> = live.iter().map(Some).collect();
        let f = flow(&list, |t| t / (1000 * MIN));
        assert!(!f[3].line && !f[3].head);
    }

    #[test]
    fn a_message_event_in_the_open_chat_goes_in_its_place() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m.dirty.clear();
        let msg = |id: &str, text: &str| json!({"id": id, "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 1, "blocks": [{"kind": "text", "text": text}]});
        let event = |kind: &str, message: Value| json!({"t": "event", "kind": kind, "conversation": "c_1", "message": message});
        m.take(&event("message.created", msg("msg_1", "one")));
        m.take(&event("message.created", msg("msg_2", "two")));
        let ids = |m: &Model| m.messages.iter().map(|x| x.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&m), vec!["msg_1", "msg_2"]);
        m.take(&event("message.updated", msg("msg_1", "one, pinned")));
        assert_eq!(m.messages[0].blocks[0].text, "one, pinned");
        m.take(&event("message.deleted", json!("msg_2")));
        assert_eq!(ids(&m), vec!["msg_1"]);
        // None of it asked the core for the page again, or for the conversations.
        assert!(!m.dirty.contains(&List::Messages));
        assert!(!m.dirty.contains(&List::Conversations));
    }

    #[test]
    fn the_pins_come_a_page_at_a_time_and_undo_puts_one_back_in_its_place() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        let pin = |id: &str, at: i64| json!({"id": id, "conversation": "c_1", "role": "agent", "at": 1, "blocks": [], "pinned": {"at": at, "by": "d_1"}});
        let ask = m.load_pins().unwrap();
        assert_eq!(ask["args"]["limit"], 30);
        m.take(&json!({"t": "result", "id": "app.pins", "ok": true, "value": {"messages": [pin("m_3", 30), pin("m_2", 20)], "more": true, "count": 3}}));
        assert_eq!((m.pins.len(), m.pins_count, m.pins_more), (2, 3, true));
        // Older ones as the list scrolls, after the last shown, once at a time.
        let more = m.load_more_pins().unwrap();
        assert_eq!(more["args"]["before"], "m_2");
        assert!(m.pins_loading() && m.load_more_pins().is_none());
        m.take(&json!({"t": "result", "id": "app.pins.more", "ok": true, "value": {"messages": [pin("m_1", 10)], "more": false, "count": 3}}));
        let ids = |m: &Model| {
            m.pins
                .iter()
                .map(|p| p.message.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&m), vec!["m_3", "m_2", "m_1"]);
        assert!(!m.pins_loading() && m.load_more_pins().is_none());
        // Unpinned, it's gone at once; Undo puts it back where it was, with its time.
        let off = m.unpin("m_2").unwrap();
        assert_eq!(off["args"]["pinned"], false);
        assert_eq!(
            (ids(&m), m.pins_count),
            (vec!["m_3".into(), "m_1".into()], 2)
        );
        let back = m.undo_unpin().unwrap();
        assert_eq!(
            (back["args"]["pinned"].clone(), back["args"]["at"].clone()),
            (json!(true), json!(20))
        );
        assert_eq!(
            (ids(&m), m.pins_count),
            (vec!["m_3".into(), "m_2".into(), "m_1".into()], 3)
        );
        assert!(m.undo_unpin().is_none());
        // A pinned message changing asks for the pins again; another one doesn't.
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "c_1", "message": {"id": "m_9", "conversation": "c_1", "role": "agent", "at": 1, "blocks": []}}));
        assert!(!m.pins_stale);
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "c_1", "message": pin("m_9", 40)}));
        assert!(m.pins_stale);
    }

    fn conversations(items: Value) -> Value {
        json!({"t": "core.data", "what": "conversations", "items": items})
    }

    #[test]
    fn the_sidebar_says_each_chats_newest_message_on_one_line() {
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "color": "violet"},
            {"id": "a_2", "name": "Redstone", "color": "red"},
            {"id": "a_3", "name": "Hermes", "color": "blue"},
            {"id": "a_4", "name": "Quiet", "color": "green"}
        ]});
        let mut m = Model::new();
        m.take(&agents);
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "main": true, "last": 50,
                "newest": {"role": "agent", "at": 50, "text": "## Done\n\nThe **PR** is up."}},
            {"id": "c_2", "agent": "a_2", "main": true, "last": 40,
                "newest": {"role": "person", "at": 40, "text": "Is it green?"}},
            {"id": "c_3", "agent": "a_3", "main": true, "last": 30,
                "newest": {"role": "person", "at": 30, "from": "a_1", "text": "Casper here"}},
            {"id": "c_4", "agent": "a_4", "main": true, "last": 20, "newest": null}
        ])));
        let said = |id: &str| m.said(m.agent(id).unwrap());
        assert_eq!(said("a_1").as_deref(), Some("Done The PR is up."));
        assert_eq!(said("a_2").as_deref(), Some("You: Is it green?"));
        assert_eq!(said("a_3").as_deref(), Some("Casper: Casper here"));
        assert_eq!(said("a_4"), None, "nothing said yet");
    }

    /// The conversation.read marks the model has to send, as (conversation, at).
    fn reads(m: &Model) -> Vec<(String, i64)> {
        m.to_send
            .iter()
            .filter(|f| f["name"] == "conversation.read")
            .map(|f| {
                (
                    f["args"]["conversation"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    f["args"]["at"].as_i64().unwrap_or(0),
                )
            })
            .collect()
    }

    #[test]
    fn the_dots_come_back_after_a_restart_from_what_the_instance_keeps_read() {
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "color": "violet"},
            {"id": "a_2", "name": "Redstone", "color": "red"},
            {"id": "a_3", "name": "Hermes", "color": "blue"}
        ]});
        let money = json!({"name": "Money", "members": ["a_1", "a_2"], "default": "a_2"});
        let listed = |money_read: i64| {
            conversations(json!([
                {"id": "c_9", "agent": "", "title": "Money", "room": money, "last": 70, "replied": 70, "read": money_read},
                {"id": "c_19", "agent": "a_2", "title": "From Casper", "asked_by": "a_1", "last": 60, "replied": 60},
                {"id": "c_1", "agent": "a_1", "title": "", "last": 50, "replied": 50, "read": 10},
                {"id": "c_2", "agent": "a_2", "title": "", "last": 40, "replied": 40, "read": 40},
                {"id": "c_3", "agent": "a_3", "title": "", "last": 30, "replied": 30, "read": 20}
            ]))
        };
        let mut m = Model::new();
        m.take(&agents);
        m.take(&listed(5));
        assert_eq!(m.selected.as_deref(), Some("a_1"));
        assert!(!m.unread.contains("a_1"), "the chat that's open is read");
        assert_eq!(
            reads(&m),
            vec![("c_1".to_string(), 50)],
            "and the instance is told"
        );
        assert!(
            m.unread.contains("a_3"),
            "a reply read nowhere yet has its dot"
        );
        assert!(!m.unread.contains("a_2"), "one read already has none");
        assert!(m.room_unread("c_9"));
        assert!(m.asks("a_2")[0].unread);
        m.to_send.clear();
        m.select(Some("a_3".into()));
        assert_eq!(
            reads(&m),
            vec![("c_3".to_string(), 30)],
            "opening a chat reads it"
        );
        // The person read the group chat on another device.
        m.take(&listed(70));
        assert!(!m.room_unread("c_9"), "its dot goes here too");
        // What comes while the chat is open is read at once.
        m.synced = true;
        m.to_send.clear();
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_3", "message": {"id": "msg_5", "conversation": "c_3", "role": "agent", "agent": "a_3", "at": 80}}));
        assert_eq!(reads(&m), vec![("c_3".to_string(), 80)]);
        // Away from the window, what comes isn't read, so the person's other devices
        // still notify for it; looking again reads it.
        m.set_looked_at(false);
        m.to_send.clear();
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_3", "message": {"id": "msg_6", "conversation": "c_3", "role": "agent", "agent": "a_3", "at": 90}}));
        assert!(
            reads(&m).is_empty(),
            "what comes while no one looks at the window isn't read"
        );
        m.set_looked_at(true);
        assert_eq!(
            reads(&m),
            vec![("c_3".to_string(), 90)],
            "and it's read once someone does"
        );
        // An instance that keeps no reads leaves the dots as replies come.
        let mut old = Model::new();
        old.take(&agents);
        old.take(&conversations(json!([
            {"id": "c_3", "agent": "a_3", "title": "", "last": 30, "replied": 30}
        ])));
        assert!(old.unread.is_empty());
    }

    #[test]
    fn opening_a_group_chat_reads_it_but_not_its_leads_chat() {
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "color": "violet"},
            {"id": "a_2", "name": "Redstone", "color": "red"}
        ]});
        let mut m = Model::new();
        m.take(&agents);
        m.take(&conversations(json!([
            {"id": "c_9", "agent": "", "title": "Money", "room": {"name": "Money", "members": ["a_1", "a_2"], "default": "a_2"}, "last": 70, "replied": 70, "read": 5},
            {"id": "c_2", "agent": "a_2", "title": "", "last": 40, "replied": 40, "read": 10},
            {"id": "c_1", "agent": "a_1", "title": "", "last": 30, "replied": 30, "read": 30}
        ])));
        m.to_send.clear();
        m.show_room("c_9");
        assert_eq!(reads(&m), vec![("c_9".to_string(), 70)]);
        assert!(m.unread.contains("a_2"), "its lead keeps its dot");
    }

    #[test]
    fn the_open_chat_says_how_full_its_context_is() {
        let mut m = Model::new();
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "context": {"used": 112_000, "size": 200_000}},
            {"id": "c_2", "agent": "a_2", "at": 1},
        ])));
        m.select(Some("a_1".into()));
        let fill = m.context().expect("its program said");
        assert_eq!(fill.percent(), 56);
        assert_eq!(fill.tip(), "Context 56%, 112k of 200k");
        assert_eq!(fill.amount(), "112k of 200k");
        assert_eq!(fill.line(0), None);
        assert!(
            fill.costs().is_empty(),
            "nothing it costs until a turn says"
        );
        assert_eq!(m.context_title(&fill), "Context");
        m.select(Some("a_2".into()));
        assert_eq!(m.context(), None, "nothing until its program says");
        let at = |used| ContextFill {
            used,
            size: 1_000_000,
            compacted: None,
            compacts: false,
            agent: None,
            turn: 0,
            day: 0,
            parts: None,
        };
        assert_eq!(at(750_000).percent(), 75);
        assert_eq!(at(-5).fraction(), 0.0);
        assert_eq!(at(2_000_000).fraction(), 1.0);
        assert_eq!(tokens_short(900), "900");
        assert_eq!(tokens_short(15_600), "16k");
        assert_eq!(tokens_short(1_000_000), "1M");
        assert_eq!(tokens_short(1_480_000), "1.5M");
    }

    #[test]
    fn the_context_card_splits_what_fills_it_by_turn() {
        let mut m = Model::new();
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "context": {"used": 142_000, "size": 200_000, "fill": {"tools": 82_000, "turns": [
                {"message": "m_1", "text": "Set up the inbox bot", "tools": 37_000, "words": 11_000},
                {"message": "m_2", "text": "Connect Vercel and PostHog", "tools": 24_000, "words": 9_000},
            ]}}},
            {"id": "c_2", "agent": "a_2", "at": 1, "context": {"used": 5_000, "size": 200_000}},
        ])));
        m.select(Some("a_1".into()));
        let fill = m.context().expect("its program said");
        assert_eq!(fill.split(), Some((82_000, 60_000)));
        let (tools, rest) = fill.split_fractions().unwrap();
        assert!((tools - 0.41).abs() < 0.001 && (rest - 0.30).abs() < 0.001);
        let rows = fill.turn_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0.message, "m_1");
        assert_eq!((rows[0].1, rows[0].2), (37.0 / 48.0, 11.0 / 48.0));
        assert_eq!(rows[1].0.total(), 33_000);
        // A chat with no turn counted yet has no split.
        m.select(Some("a_2".into()));
        let plain = m.context().expect("its program said");
        assert_eq!(plain.split(), None);
        assert!(plain.turn_rows().is_empty());
    }

    #[test]
    fn the_open_chat_offers_its_programs_suggestion_until_set_aside() {
        let mut m = Model::new();
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "suggestion": "Run the tests too"},
            {"id": "c_2", "agent": "a_2", "at": 1, "suggestion": ""},
        ])));
        m.select(Some("a_1".into()));
        assert_eq!(m.suggestion().as_deref(), Some("Run the tests too"));
        m.set_suggestion_aside();
        assert_eq!(m.suggestion(), None, "set aside");
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "suggestion": "Run the tests too"},
        ])));
        assert_eq!(m.suggestion(), None, "it stays aside while it's the same");
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "suggestion": "Ship it"},
        ])));
        assert_eq!(
            m.suggestion().as_deref(),
            Some("Ship it"),
            "until another comes"
        );
        m.select(Some("a_2".into()));
        assert_eq!(m.suggestion(), None, "\"\" is none");
        // Off by default, and an agent's own wins.
        assert!(!Defaults::of(&json!({})).suggest);
        let f = m.set_suggest_default(true);
        assert_eq!(f["name"], "defaults.put");
        assert_eq!(f["args"]["suggest"], true);
        assert!(m.defaults.suggest);
        // Offering to report bugs in loom is on where nothing says.
        assert!(Defaults::of(&json!({})).report_bugs);
        assert!(!Defaults::of(&json!({"report_bugs": false})).report_bugs);
        // A server older than 0.7.1 has no report_bugs, so Defaults leaves the switch out.
        assert!(!Defaults::of(&json!({"busy": "steer"})).has_report_bugs);
        assert!(Defaults::of(&json!({"report_bugs": true})).has_report_bugs);
        let f = m.set_report_bugs_default(false);
        assert_eq!(f["name"], "defaults.put");
        assert_eq!(f["args"], json!({"report_bugs": false}));
        assert!(!m.defaults.report_bugs);
        m.take(&json!({"t": "core.data", "what": "agents", "items": [{"id": "a_1", "name": "Juniper", "suggest": false}]}));
        assert_eq!(m.agent("a_1").map(|a| a.suggest), Some(Some(false)));
        let f = m.set_suggest("a_1", None).expect("it's there");
        assert_eq!(
            f["args"]["suggest"],
            Value::Null,
            "null follows the default"
        );
        let f = m.set_suggest("a_1", Some("on")).expect("it's there");
        assert_eq!(f["args"]["suggest"], true);
    }

    #[test]
    fn the_context_card_says_when_it_was_compacted_and_compacts_or_starts_fresh() {
        let mut m = Model::new();
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "context": {"used": 82_000, "size": 200_000, "compacted": 1_000, "compacts": true, "tokens": {"turn": 410_000, "day": 6_200_000}}},
        ])));
        m.select(Some("a_1".into()));
        let fill = m.context().expect("its program said");
        assert!(fill.compacts);
        let hour = 3_600_000;
        assert_eq!(
            fill.line(1_000 + 2 * hour).as_deref(),
            Some("Compacted 2 h ago")
        );
        // What the chat costs: its last turn and its last 24 hours, a title and tokens each.
        assert_eq!(
            fill.costs(),
            vec![
                ("Last turn", "410k".to_string()),
                ("Last 24 hours", "6.2M".to_string())
            ]
        );
        assert_eq!(ago(30_000), "just now");
        assert_eq!(ago(5 * 60_000), "5 min ago");
        assert_eq!(ago(30 * hour), "yesterday");
        assert_eq!(ago(80 * hour), "3 days ago");
        let f = m.compact_now().expect("a chat with a context");
        assert_eq!(f["name"], "conversation.compact");
        assert_eq!(f["args"], json!({"conversation": "c_1"}));
        let f = m.fresh_session().expect("a chat with a context");
        assert_eq!(f["name"], "conversation.fresh");
        // A refusal is said.
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "error": {"code": "busy", "message": "The agent is answering in it. Try again once the turn is over."}}));
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("The agent is answering in it. Try again once the turn is over.")
        );
    }

    #[test]
    fn a_line_from_loom_says_where_the_context_was_compacted_or_started_fresh() {
        let line = |block: Value| Block::of(&block).text;
        assert_eq!(
            line(json!({"kind": "mark", "mark": "compacted", "before": 182_000, "after": 16_000})),
            "Context compacted · 182k → 16k"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "compacted", "before": 182_000})),
            "Context compacted"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "fresh"})),
            "A fresh session starts here"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "fresh", "why": "topic"})),
            "A fresh session starts here, for a new topic"
        );
        // It's no one's reply: the agent's name goes over the reply after it.
        let mark = Message {
            role: "loom".into(),
            at: 2,
            ..turn(&[], false, "")
        };
        let reply = Message {
            at: 3,
            ..turn(&["text:Hi."], false, "done")
        };
        let f = flow(&[Some(&mark), Some(&reply)], |_| 0);
        assert!(!f[0].head && f[1].head);
    }

    #[test]
    fn a_calls_kind_of_step_comes_with_it() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "tools", "items": [
            {"call": "tc_1", "run": "run_1", "title": "Check train times", "name": "Bash", "doing": "Checking train times", "did": "Checked train times", "icon": "command"},
            {"call": "tc_2", "run": "run_1", "title": "ls"},
        ]}));
        assert_eq!(
            m.tools.get("tc_1").map(|t| t.icon.as_str()),
            Some("command")
        );
        assert_eq!(m.tools.get("tc_2").map(|t| t.icon.as_str()), Some(""));
    }

    #[test]
    fn a_group_chat_members_line_names_the_member() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Ledger", "acp_agent": "claude"},
        ]}));
        let line = |mark: Value| {
            m.message_of(&json!({"id": "m_1", "role": "loom", "at": 1, "blocks": [mark]}))
                .blocks[0]
                .text
                .clone()
        };
        assert_eq!(
            line(
                json!({"kind": "mark", "mark": "compacted", "agent": "a_1", "before": 120_000, "after": 76_000})
            ),
            "Ledger's context compacted · 120k → 76k"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "compacted", "agent": "a_1", "before": 120_000})),
            "Ledger's context compacted"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "fresh", "agent": "a_1"})),
            "Ledger's fresh session starts here"
        );
        // A member that's gone since: the line as an agent's own chat has it.
        assert_eq!(
            line(
                json!({"kind": "mark", "mark": "compacted", "agent": "a_9", "before": 120_000, "after": 76_000})
            ),
            "Context compacted · 120k → 76k"
        );
        assert_eq!(
            line(json!({"kind": "mark", "mark": "fresh", "agent": "a_9"})),
            "A fresh session starts here"
        );
    }

    #[test]
    fn a_programs_page_has_the_limits_of_its_plan() {
        let mut m = Model::new();
        let limits = json!({"plan": "Claude Max", "session": {"used": 42, "resets": 1_795_620_600_000i64}, "week": {"used": 78, "resets": 1_795_900_000_000i64}});
        m.take(
            &json!({"t": "result", "id": "app.acp_1", "ok": true, "value": {"programs": [
                {"name": "claude", "limits": limits},
                {"name": "codex"},
            ]}}),
        );
        let shown = m.program_limits("claude").expect("it reported them");
        assert_eq!(shown.plan, "Claude Max");
        assert_eq!(
            shown.session,
            Some(LimitWindow {
                used: 42,
                resets: 1_795_620_600_000
            })
        );
        assert_eq!(m.program_limits("codex"), None, "it reports none");
        assert_eq!(m.program_limits("gone"), None);
        // A later report changes them in place.
        m.take(&json!({"t": "event", "kind": "limits.updated", "program": "claude", "limits": {"plan": "Claude Max", "session": {"used": 50, "resets": 1_795_620_600_000i64}}}));
        let shown = m.program_limits("claude").expect("still a plan's");
        assert_eq!(shown.session.map(|w| w.used), Some(50));
        assert_eq!(shown.week, None);
        // A login that isn't a plan's has none to show.
        m.take(&json!({"t": "event", "kind": "limits.updated", "program": "claude", "limits": {}}));
        assert_eq!(m.program_limits("claude"), None);
    }

    #[test]
    fn the_context_card_has_the_plan_of_the_program_the_chat_runs_on() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Main", "acp_agent": "claude"},
            {"id": "a_2", "name": "Coder", "acp_agent": "codex"},
            {"id": "a_3", "name": "Scribe", "acp_agent": "claude"},
        ]}));
        let max = json!({"plan": "Claude Max", "session": {"used": 42, "resets": 0}, "week": {"used": 78, "resets": 0}});
        let pro = json!({"plan": "ChatGPT Pro", "week": {"used": 10, "resets": 0}});
        m.take(
            &json!({"t": "result", "id": "app.acp_1", "ok": true, "value": {"programs": [
                {"name": "claude", "limits": max},
                {"name": "codex", "limits": pro},
                {"name": "gemini"},
            ]}}),
        );
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "context": {"used": 82_000, "size": 200_000}},
            {"id": "c_2", "agent": "a_2", "at": 1, "context": {"used": 9_000, "size": 200_000}},
            {"id": "c_3", "agent": "a_3", "at": 1, "context": {"used": 9_000, "size": 200_000}, "program": "gemini"},
            {"id": "r_1", "agent": "", "room": "r_1", "at": 1, "context": {"used": 5_000, "size": 200_000, "agent": "a_2"}},
        ])));
        let plan = |m: &Model| {
            let fill = m.context()?;
            m.context_plan(&fill)
                .map(|(program, limits)| (program, limits.plan))
        };
        m.select(Some("a_1".into()));
        assert_eq!(plan(&m), Some(("claude".into(), "Claude Max".into())));
        m.select(Some("a_2".into()));
        assert_eq!(plan(&m), Some(("codex".into(), "ChatGPT Pro".into())));
        // A chat moved to another program has that one's, and one with no plan, none.
        m.select(Some("a_3".into()));
        assert_eq!(plan(&m), None);
        // In a group chat, the program of the member the ring is for, not the lead's.
        m.select(Some("a_1".into()));
        m.open_room = Some("r_1".into());
        assert_eq!(plan(&m), Some(("codex".into(), "ChatGPT Pro".into())));
    }

    #[test]
    fn a_limit_says_how_much_is_used_and_when_it_resets() {
        use chrono::TimeZone;
        let utc = chrono::FixedOffset::east_opt(0).unwrap();
        let now = utc.with_ymd_and_hms(2026, 11, 25, 10, 0, 0).unwrap();
        let at = |h: i64| now.timestamp_millis() + h * 60 * 60 * 1000;
        let soon = LimitWindow {
            used: 42,
            resets: at(5) + 30 * 60 * 1000,
        };
        assert_eq!(soon.words(now), "42% · 15:30");
        // Past a day, its weekday: Monday 30 November.
        let week = LimitWindow {
            used: 78,
            resets: at(5 * 24),
        };
        assert_eq!(week.words(now), "78% · Mon");
        // Once it has reset, none of it is used.
        assert_eq!(soon.at(at(6)), LimitWindow { used: 0, resets: 0 });
        assert_eq!(soon.at(at(6)).words(now), "0%");
        assert_eq!(soon.at(at(1)), soon);
        assert_eq!(week.fraction(), 0.78);
    }

    #[test]
    fn a_message_moves_its_conversation_up_without_reading_the_list() {
        let mut m = Model::new();
        m.take(&conversations(json!([
            {"id": "c_new", "agent": "a_1", "at": 5, "last": 50},
            {"id": "c_old", "agent": "a_1", "at": 1, "last": 10},
            {"id": "c_b", "agent": "a_2", "at": 2, "last": 5},
        ])));
        m.select(Some("a_1".into()));
        m.dirty.clear();
        assert_eq!(m.conversation().as_deref(), Some("c_new"));
        let message = |conversation: &str, at: i64| json!({"t": "event", "kind": "message.created", "conversation": conversation, "message": {"id": format!("m_{at}"), "conversation": conversation, "role": "person", "at": at, "blocks": []}});
        // Another agent's chat moves up; the one shown stays.
        m.take(&message("c_b", 60));
        let order = |m: &Model| {
            m.conversations
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&m), vec!["c_b", "c_new", "c_old"]);
        assert!(m.dirty.is_empty());
        // A message in the agent's older chat makes it the newest, and the chat shows it.
        m.take(&message("c_old", 70));
        assert_eq!(order(&m), vec!["c_old", "c_b", "c_new"]);
        assert_eq!(m.conversation().as_deref(), Some("c_old"));
        assert!(m.dirty.contains(&List::Messages) && !m.dirty.contains(&List::Conversations));
        // One the list doesn't have yet reads the list again.
        m.dirty.clear();
        m.take(&message("c_unknown", 80));
        assert!(m.dirty.contains(&List::Conversations));
    }

    #[test]
    fn switching_agents_waits_for_the_chat_rather_than_showing_it_empty() {
        let mut m = Model::new();
        assert!(!m.chat_known());
        m.take(&conversations(json!([
            {"id": "c_1", "agent": "a_1", "at": 1, "last": 1},
            {"id": "c_2", "agent": "a_2", "at": 1, "last": 1},
        ])));
        m.select(Some("a_1".into()));
        let asked = m.fetches();
        assert!(asked.iter().any(|f| f["id"] == "app.messages:c_1"));
        assert!(!m.chat_known());
        let page = |id: &str, text: &str| json!({"t": "core.data", "id": id, "what": "messages", "items": [{"id": "m", "role": "person", "at": 1, "blocks": [{"kind": "text", "text": text}]}]});
        m.take(&page("app.messages:c_1", "one"));
        assert!(m.chat_known());
        // Switched on before the first agent's page came: it isn't shown in the second's chat.
        m.select(Some("a_2".into()));
        assert!(!m.chat_known() && m.messages.is_empty());
        m.take(&page("app.messages:c_1", "one"));
        assert!(!m.chat_known() && m.messages.is_empty());
        m.take(&page("app.messages:c_2", "two"));
        assert!(m.chat_known() && m.messages[0].blocks[0].text == "two");
        // Back to a chat read before: it waits for its page again, as it was cleared.
        m.select(Some("a_1".into()));
        assert!(!m.chat_known() && m.messages.is_empty());
        // An agent with no chat yet is known to be empty at once.
        m.select(Some("a_3".into()));
        assert!(m.chat_known());
    }

    #[test]
    fn what_catching_up_held_comes_with_synced() {
        let mut m = Model::new();
        m.live
            .insert("msg_done".into(), vec![Block::text("text", "said".into())]);
        m.live.insert(
            "msg_going".into(),
            vec![Block::text("text", "saying".into())],
        );
        m.dirty.clear();
        m.take(&json!({"t": "synced", "seq": 9, "runs": [{"run": "r_2", "message": "msg_going", "agent": "a_2"}], "held": {"kinds": ["device.added", "run.finished", "plugin.updated"], "ended": [{"agent": "a_1", "run": "r_1", "status": "failed"}]}}));
        assert_eq!(m.mood("a_1"), Mood::Failed);
        assert!(m.dirty.contains(&List::Devices) && m.dirty.contains(&List::Runs));
        assert!(m.plugins_stale);
        // A reply that ended while catching up leaves no text behind; one still going keeps it.
        assert!(!m.live.contains_key("msg_done") && m.live.contains_key("msg_going"));
    }

    #[test]
    fn a_reply_reads_as_one_answer_while_it_runs_and_once_it_is_kept() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        let delta = |block: u64, kind: &str, text: &str| json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": block, "kind": kind, "pos": 0, "text": text});
        m.take(&delta(
            0,
            "text",
            "Checking first whether there's a release.",
        ));
        m.tools = Rc::new(Tools::new(vec![Tool {
            call: "tc_1".into(),
            run: "run_1".into(),
            title: "Search the web".into(),
            status: Some("running".into()),
            block: None,
            parent: None,
            ..Tool::default()
        }]));
        let now = |m: &Model| {
            let shown = m.shown();
            parts(&shown[0], &m.tools, QUIET)
        };
        assert_eq!(
            now(&m),
            vec![fold("Search the web…", true, vec![Part::Bubbles(vec![0])])]
        );
        // The turn ends: its message, whole, takes the place of what the deltas built.
        let kept = |status: &str| {
            json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 2, "status": status, "blocks": [
                {"kind": "text", "text": "Checking first whether there's a release."},
                {"kind": "tool", "call": "tc_1"},
                {"kind": "text", "text": "Installed."}]})
        };
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": kept("done")}));
        m.runs.clear();
        m.messages = vec![m.message_of(&kept("done"))];
        assert_eq!(now(&m), vec![Part::Bubbles(vec![0, 2])]);
        assert_eq!(
            parts(&m.shown()[0], &m.tools, EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                fold("Took 1 step", false, vec![Part::Tools(vec![1])]),
                Part::Bubbles(vec![2]),
            ]
        );
        // Stopped, it keeps both, and the call between them in view.
        m.messages = vec![m.message_of(&kept("cancelled"))];
        assert_eq!(now(&m), vec![Part::Bubbles(vec![0, 2])]);
        assert_eq!(
            parts(&m.shown()[0], &m.tools, EVERYTHING),
            vec![
                Part::Bubbles(vec![0]),
                Part::Tools(vec![1]),
                Part::Bubbles(vec![2]),
            ]
        );
    }

    #[test]
    fn a_new_run_asks_for_its_calls_again() {
        // run.started and a call's tool.started can come in one burst: the calls are then
        // asked for with the runs from before, and a call waiting on an approval sends
        // nothing more, so a run new here asks again.
        let mut m = Model::new();
        let runs = |ids: &[&str]| {
            let items: Vec<Value> = ids
                .iter()
                .map(|id| json!({"run": id, "conversation": "c_1", "agent": "a_1", "message": "msg_1"}))
                .collect();
            json!({"t": "core.data", "what": "runs", "items": items})
        };
        m.take(&runs(&["run_1"]));
        assert!(m.dirty.contains(&List::Tools));
        m.dirty.clear();
        m.take(&runs(&["run_1"]));
        assert!(!m.dirty.contains(&List::Tools));
        m.take(&runs(&[]));
        assert!(!m.dirty.contains(&List::Tools));
    }

    #[test]
    fn a_call_its_turn_ended_first_is_stopped_not_running() {
        let tool = |status: Option<&str>| Tool {
            call: "tc_1".into(),
            run: "run_1".into(),
            title: "Watch the build".into(),
            status: status.map(str::to_string),
            block: Some(0),
            parent: None,
            ..Tool::default()
        };
        assert_eq!(tool_went(&tool(None), true), Went::Running);
        assert_eq!(tool_went(&tool(Some("done")), true), Went::Done);
        assert_eq!(tool_went(&tool(Some("failed")), false), Went::Failed);
        assert_eq!(tool_went(&tool(Some("denied")), false), Went::Denied);
        // The instance ends a call nothing finished as its turn ends.
        assert_eq!(tool_went(&tool(Some("cancelled")), false), Went::Stopped);
        // And a kept reply from before it did still never shows one running.
        assert_eq!(tool_went(&tool(None), false), Went::Stopped);
    }

    #[test]
    fn a_subagents_calls_and_words_sit_inside_the_call_that_started_it() {
        // Claude's adapter tags a subagent's calls and words with its Task call: they
        // go inside that call, and the reply's answer is the agent's own words.
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        let tool = |call: &str, title: &str, block: usize, parent: Option<&str>| Tool {
            call: call.into(),
            run: "run_1".into(),
            title: title.into(),
            status: None,
            block: Some(block),
            parent: parent.map(str::to_string),
            ..Tool::default()
        };
        m.tools = Rc::new(Tools::new(vec![
            tool("tc_1", "Explore the notes", 0, None),
            tool("tc_2", "Read notes.md", 1, Some("tc_1")),
        ]));
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": 2, "kind": "text", "pos": 0, "text": "Three notes.", "parent": "tc_1"}));
        let shown = m.shown();
        // While the subagent works, the turn's line is its call, not its words.
        assert_eq!(
            parts(&shown[0], &m.tools, EVERYTHING),
            vec![fold("Explore the notes…", true, vec![Part::Tools(vec![0])])]
        );
        assert_eq!(
            inside(&shown[0], 0, EVERYTHING),
            (vec![Part::Tools(vec![1]), Part::Bubbles(vec![2])], 2)
        );
        // Kept, its words aren't the answer, and only the agent's own call is a step.
        let kept = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 2, "status": "done", "blocks": [
            {"kind": "tool", "call": "tc_1"},
            {"kind": "tool", "call": "tc_2", "parent": "tc_1"},
            {"kind": "text", "text": "Three notes.", "parent": "tc_1"},
            {"kind": "text", "text": "Done exploring."}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": kept}));
        let shown = m.shown();
        assert_eq!(
            parts(&shown[0], &m.tools, EVERYTHING),
            vec![
                fold("Took 1 step", false, vec![Part::Tools(vec![0])]),
                Part::Bubbles(vec![3]),
            ]
        );
        assert_eq!(
            inside(&shown[0], 0, EVERYTHING),
            (vec![Part::Tools(vec![1]), Part::Bubbles(vec![2])], 2)
        );
        assert_eq!(inside(&shown[0], 1, EVERYTHING), (vec![], 0));
        assert_eq!(copy_text(&shown[0], &m.tools), "Done exploring.");
        // With tool calls hidden, a reply that only had a subagent says its one call.
        let only = Message {
            blocks: shown[0].blocks[..3].to_vec(),
            ..shown[0].clone()
        };
        let hidden = Shows {
            tools: false,
            thoughts: false,
        };
        assert_eq!(
            parts(&only, &m.tools, hidden),
            vec![Part::Quiet("Used Explore the notes".into())]
        );
        // A block whose parent isn't in the reply is drawn in it, as any other.
        let mut lost = shown[0].clone();
        lost.blocks[3].parent = Some("tc_9".into());
        assert_eq!(
            parts(&lost, &m.tools, EVERYTHING),
            vec![
                fold("Took 1 step", false, vec![Part::Tools(vec![0])]),
                Part::Bubbles(vec![3]),
            ]
        );
    }

    #[test]
    fn words_after_a_tool_call_come_after_it_while_the_reply_is_written() {
        // A turn as Claude's adapter plays one: a command, a thought, a command, a few
        // words, a command that saves a memory, then the answer. The calls don't stream,
        // so the deltas skip their blocks.
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_1".into(),
            quiet: false,
        }];
        let delta = |block: u64, kind: &str, text: &str| json!({"t": "delta", "run": "run_1", "message": "msg_1", "block": block, "kind": kind, "pos": 0, "text": text});
        m.take(&delta(1, "thought", "Five entries."));
        m.take(&delta(3, "text", "Now save this as a standing rule."));
        m.take(&delta(5, "text", "Noted: your spoons are always heaped."));
        let tool = |call: &str, title: &str, block: usize| Tool {
            call: call.into(),
            run: "run_1".into(),
            title: title.into(),
            status: Some("done".into()),
            block: Some(block),
            parent: None,
            ..Tool::default()
        };
        m.tools = Rc::new(Tools::new(vec![
            tool("tc_1", "Read the food log", 0),
            tool("tc_2", "Find the spoon entries", 2),
            tool("tc_3", "Save a memory", 4),
        ]));
        let shown = m.shown();
        let kinds: Vec<&str> = shown[0].blocks.iter().map(|b| b.kind.as_str()).collect();
        assert_eq!(kinds, ["tool", "thought", "tool", "text", "tool", "text"]);
        // The line the turn shows is its newest words, not the call before them, and
        // opened, the steps are in the order they came.
        assert_eq!(
            parts(&shown[0], &m.tools, EVERYTHING),
            vec![fold(
                "Noted: your spoons are always heaped.",
                true,
                vec![
                    Part::Tools(vec![0]),
                    Part::Block(1),
                    Part::Tools(vec![2]),
                    Part::Bubbles(vec![3]),
                    Part::Tools(vec![4]),
                    Part::Bubbles(vec![5]),
                ]
            )]
        );
        // A call the instance gave no place, or one whose place has words, goes on the end.
        let mut old = vec![Block::text("text", "Hi.".into())];
        let unplaced = Tool {
            block: None,
            ..tool("tc_9", "ls", 0)
        };
        place_tools(&mut old, [unplaced, tool("tc_8", "cat", 0)].iter());
        let calls: Vec<Option<&str>> = old.iter().map(|b| b.call.as_deref()).collect();
        assert_eq!(calls, [None, Some("tc_9"), Some("tc_8")]);
        // Kept, its words are the answer, each after the steps before it.
        let kept = json!({"id": "msg_1", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 2, "status": "done", "blocks": [
            {"kind": "tool", "call": "tc_1"},
            {"kind": "thought", "text": "Five entries."},
            {"kind": "tool", "call": "tc_2"},
            {"kind": "text", "text": "Now save this as a standing rule."},
            {"kind": "tool", "call": "tc_3"},
            {"kind": "text", "text": "Noted: your spoons are always heaped."}]});
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": kept}));
        let shown = m.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(
            parts(&shown[0], &m.tools, EVERYTHING),
            vec![
                fold(
                    "Took 3 steps",
                    false,
                    vec![Part::Tools(vec![0]), Part::Block(1), Part::Tools(vec![2]),]
                ),
                Part::Bubbles(vec![3]),
                nth_fold("Took 1 step", 1, vec![Part::Tools(vec![4])]),
                Part::Bubbles(vec![5]),
            ]
        );
    }

    #[test]
    fn a_routines_quiet_run_shows_only_what_it_posts() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_2".into(),
            quiet: true,
        }];
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_2", "block": 0, "kind": "text", "pos": 0, "text": "Nothing new."}));
        assert!(m.shown().is_empty() && !m.busy() && m.cancel().is_empty());
        // Nor is it the agent working, in the sidebar.
        assert_eq!(m.mood("a_1"), Mood::Idle);
        // A prompt kept in the chat before routines ran quietly isn't shown; a post is.
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message":
            {"id": "msg_1", "conversation": "c_1", "role": "person", "from": "rt_1", "at": 1, "blocks": [{"kind": "text", "text": "Check for a new release."}]}}));
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message":
            {"id": "msg_3", "conversation": "c_1", "role": "agent", "agent": "a_1", "routine": "rt_1", "at": 2, "status": "done", "blocks": [{"kind": "text", "text": "26.4 is out."}]}}));
        let shown = m.shown();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].id, "msg_3");
    }

    #[test]
    fn a_routines_post_says_which_routine_its_from() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        let post = |id: &str, routine: &str, name: Option<&str>| {
            let mut message = json!({"id": id, "conversation": "c_1", "role": "agent", "agent": "a_1", "routine": routine, "at": 2, "status": "done", "blocks": [{"kind": "text", "text": "26.4 is out."}]});
            if let Some(n) = name {
                message["routine_name"] = json!(n);
            }
            json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message": message})
        };
        m.take(&post("msg_1", "rt_1", Some("Release watch")));
        // Posted before posts kept their routine's name, by a routine that's gone since.
        m.take(&post("msg_2", "rt_2", None));
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_1", "message":
            {"id": "msg_3", "conversation": "c_1", "role": "agent", "agent": "a_1", "run": "run_1", "at": 3, "status": "done", "blocks": [{"kind": "text", "text": "Hi."}]}}));
        let lines = |m: &Model| {
            m.shown()
                .iter()
                .map(Message::routine_line)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            lines(&m),
            vec![
                Some("From the routine Release watch".to_string()),
                Some("From a routine".to_string()),
                None
            ]
        );
        // Renamed since: the name it has now.
        let list = m.load_routines();
        m.take(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"routines": [
            {"id": "rt_1", "name": "Version check", "agent": "a_1", "prompt": "Check.", "schedule": {"every": 30}}]}}));
        assert_eq!(
            lines(&m)[0].as_deref(),
            Some("From the routine Version check")
        );
    }

    #[test]
    fn a_routines_runs_say_how_each_went() {
        let run = |v: Value| RoutineRun::of(&v);
        assert_eq!(
            run(json!({"run": "run_1", "status": "waiting"})).pill(),
            "Waiting"
        );
        let skipped = run(
            json!({"run": "run_2", "status": "skipped", "error": "Its chat was busy for 10 minutes."}),
        );
        assert_eq!(
            (skipped.pill(), skipped.line()),
            ("Skipped", "Its chat was busy for 10 minutes.".into())
        );
        assert_eq!(
            run(json!({"run": "run_3", "status": "done", "posted": ["26.4 is out."]})).pill(),
            "Posted"
        );
        let unposted = run(
            json!({"run": "run_4", "status": "quiet", "said": "# Digest\nTwo joined.", "unposted": true}),
        );
        assert_eq!(
            (unposted.pill(), unposted.mark(), unposted.unposted),
            ("Quiet", RunMark::Quiet, true)
        );
        assert!(!run(json!({"run": "run_5", "status": "quiet"})).unposted);
    }

    #[test]
    fn a_view_takes_its_blocks_place() {
        let mut m = Model::new();
        let view = |words: &str| {
            json!({"id": "view_1", "v": 1, "title": "T", "width": "fill", "rev": 0,
            "tree": {"t": "box", "id": "n0", "c": [{"t": "text", "id": "n1", "runs": [{"text": words}]}]}})
        };
        m.view_frame(&json!({"t": "view", "message": "msg_1", "block": 1, "view": view("One")}));
        m.view_frame(&json!({"t": "view", "message": "msg_1", "block": 1, "view": view("Two")}));
        let blocks = &m.live["msg_1"];
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1].kind, "view");
        let shown = blocks[1].view.as_ref().unwrap();
        assert_eq!(shown.id, "view_1");
        assert!(
            matches!(&shown.tree.c[0].kind, crate::weft::Kind::Text { runs } if runs[0].text == "Two")
        );
        // Kept in the finished reply, with where it was placed.
        let kept = Block::of(&json!({"kind": "view", "view": view("Three"), "fit": "inside"}));
        assert!(kept.view.is_some());
        assert_eq!(kept.fit, Fit::Inside);
        // One the app can't draw is no block to draw.
        assert!(Block::of(&json!({"kind": "view", "view": {"id": "v"}}))
            .view
            .is_none());
    }

    #[test]
    fn a_view_s_pictures_are_fetched_whole() {
        let mut m = Model::new();
        let avatar = |id: &str| {
            json!({"t": "img", "id": id, "file": "ab12", "fit": "cover",
                "s": {"w": 40, "h": 40, "r": [9999, 9999, 9999, 9999]}})
        };
        // And a canvas's picture, which it draws among its other ops (LOO-594).
        let canvas = json!({"t": "draw", "id": "n4", "vb": [0, 0, 100, 50], "ops": [
            {"op": "path", "d": [["M", 0, 0], ["L", 100, 50]], "stroke": "@ink"},
            {"op": "image", "file": "cd34", "x": 10, "y": 5, "w": 40, "h": 40},
            {"op": "image", "file": "ab12", "x": 60, "y": 5, "w": 40, "h": 40}]});
        let block = json!({"kind": "view", "view": {"id": "x_post", "v": 1, "rev": 1,
            "tree": {"t": "box", "id": "n0", "c": [avatar("n1"),
                {"t": "img", "id": "n2", "url": "https://pbs.twimg.com/a.jpg"}, avatar("n3"),
                canvas]}}});
        let msg =
            m.message_of(&json!({"id": "msg_1", "role": "agent", "at": 1, "blocks": [block]}));
        m.messages.push(msg);
        assert_eq!(
            m.messages[0].blocks[0].view.as_ref().unwrap().pictures(),
            vec!["ab12", "cd34"]
        );
        let asked = m.file_fetches();
        let files: Vec<&str> = asked.iter().filter_map(|f| f["file"].as_str()).collect();
        // The person's files, each once and whole, which the view draws from; one still
        // by its address isn't theirs yet.
        assert_eq!(files, vec!["ab12", "cd34"]);
        assert!(asked.iter().all(|f| f["thumb"].is_null()));
        assert!(m.file_fetches().is_empty());
        // Until it's here, or when it can't be had, a quiet picture icon sized to its box.
        use crate::weft::draw::placeholder_icon;
        assert_eq!(
            (
                placeholder_icon(40.0),
                placeholder_icon(120.0),
                placeholder_icon(20.0)
            ),
            (16.0, 24.0, 12.0)
        );
    }

    #[test]
    fn a_view_changes_by_its_logic() {
        let mut m = Model::new();
        let tree = |words: &str| {
            json!({"t": "box", "id": "n0", "c": [
                {"t": "input", "id": "n1", "kind": "number", "value": 640, "on": "h1"},
                {"t": "text", "id": "n2", "runs": [{"text": words}]}]})
        };
        let block = json!({"kind": "view", "view": {"id": "view_1", "v": 1, "title": "Tip",
            "width": "fill", "rev": 3, "logic": true, "tree": tree("368 kr each")}});
        let msg =
            m.message_of(&json!({"id": "msg_1", "role": "agent", "at": 1, "blocks": [block]}));
        m.messages.push(msg);
        let words = |m: &Model| {
            let v = m.messages[0].blocks[0].view.clone().unwrap();
            let crate::weft::Kind::Text { runs } = &v.tree.c[1].kind else {
                panic!("not text")
            };
            (runs[0].text.clone(), v.rev)
        };
        let first = m.messages[0].blocks[0].view.clone().unwrap();
        assert!(first.logic);
        assert_eq!(first.tree.c[0].on.as_deref(), Some("h1"));
        let changed = |rev: i64, w: &str| {
            json!({"t": "event", "kind": "view.changed", "message": "msg_1", "view": "view_1",
                "rev": rev, "tree": tree(w), "state": {"bill": 640}})
        };
        assert!(m.take(&changed(4, "400 kr each")));
        assert_eq!(words(&m), ("400 kr each".to_string(), 4));
        // The row draws again: the message is not what it was.
        assert!(**m.messages[0].blocks[0].view.as_ref().unwrap() != *first);
        // An older change, come late, doesn't undo a newer one.
        m.take(&changed(2, "1 kr each"));
        assert_eq!(words(&m), ("400 kr each".to_string(), 4));
        // State alone keeps the tree; a stop keeps it too, and says why.
        m.take(
            &json!({"t": "event", "kind": "view.changed", "message": "msg_1", "view": "view_1",
            "rev": 5, "state": {"bill": 1}, "stopped": "it took too long"}),
        );
        let v = m.messages[0].blocks[0].view.clone().unwrap();
        assert_eq!(words(&m), ("400 kr each".to_string(), 5));
        assert_eq!(v.stopped.as_deref(), Some("it took too long"));
        assert_eq!(
            crate::weft::draw::stopped_words("it took too long"),
            "This view stopped: it took too long"
        );
        // Another view's change leaves it be.
        m.take(
            &json!({"t": "event", "kind": "view.changed", "message": "msg_1", "view": "view_2",
            "rev": 9, "tree": tree("no")}),
        );
        assert_eq!(words(&m), ("400 kr each".to_string(), 5));
        // One still being written changes where it's written.
        m.view_frame(&json!({"t": "view", "message": "msg_2", "block": 0, "view":
            {"id": "view_3", "rev": 0, "logic": true, "tree": tree("a")}}));
        m.take(
            &json!({"t": "event", "kind": "view.changed", "message": "msg_2", "view": "view_3",
            "rev": 1, "tree": tree("b")}),
        );
        let live = m.live["msg_2"][0].view.clone().unwrap();
        assert!(
            matches!(&live.tree.c[1].kind, crate::weft::Kind::Text { runs } if runs[0].text == "b")
        );
    }

    #[test]
    fn a_views_copy_and_open_go_to_the_app() {
        let mut m = Model::new();
        // Words go on the clipboard at once.
        m.take(&json!({"t": "view.copy", "message": "msg_1", "view": "v", "text": "#e11d48"}));
        assert_eq!(m.to_copy, vec![Copied::Text("#e11d48".into())]);
        // A picture once its file is fetched.
        m.take(
            &json!({"t": "view.copy", "message": "msg_1", "view": "v", "file": "aa",
            "name": "art.png", "mime": "image/png", "width": 400, "height": 200}),
        );
        let get = m.to_send.pop().unwrap();
        assert_eq!(
            (get["t"].as_str(), get["file"].as_str()),
            (Some("file.get"), Some("aa"))
        );
        assert_eq!(m.to_copy.len(), 1);
        m.take(&json!({"t": "core.file", "id": get["id"], "path": "C:/x/art.png"}));
        assert_eq!(m.to_copy[1], Copied::Picture("C:/x/art.png".into(), false));
        // One fetched already goes at once.
        m.take(&json!({"t": "view.copy", "message": "msg_1", "view": "v", "file": "aa"}));
        assert_eq!(m.to_copy[2], Copied::Picture("C:/x/art.png".into(), false));
        assert!(m.to_send.is_empty());
        // An address opens in the browser; anything else doesn't.
        m.take(&json!({"t": "view.open", "message": "msg_1", "view": "v", "url": "https://example.com/art"}));
        m.take(&json!({"t": "view.open", "message": "msg_1", "view": "v", "url": "file:///C:/x"}));
        assert_eq!(m.to_browse, vec!["https://example.com/art".to_string()]);
    }

    #[test]
    fn a_views_menu_copies_and_saves_its_picture() {
        let mut m = Model::new();
        // Copy as picture: view.export, then the file, then the clipboard, said.
        let f = m.export_view("msg_1", "v", "dark", ViewOut::Copy);
        assert_eq!(f["name"], "view.export");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "view": "v", "format": "png", "scheme": "dark"})
        );
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {
            "file": "bb", "name": "Art.png", "mime": "image/png", "width": 800, "height": 400}}));
        let get = m.to_send.pop().unwrap();
        assert_eq!(get["file"], "bb");
        m.take(&json!({"t": "core.file", "id": get["id"], "path": "C:/x/Art.png"}));
        assert_eq!(
            m.to_copy,
            vec![Copied::Picture("C:/x/Art.png".into(), true)]
        );
        // Save as picture…: once it's here, from where it is to where the person picked.
        let f = m.export_view("msg_1", "v", "light", ViewOut::Save("D:/Art.png".into()));
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"file": "bb"}}));
        assert!(m.to_send.is_empty());
        assert_eq!(
            m.to_save,
            vec![("C:/x/Art.png".to_string(), "D:/Art.png".to_string())]
        );
        // Refused: why, and nothing else.
        let f = m.export_view("msg_1", "v", "light", ViewOut::Copy);
        m.take(
            &json!({"t": "result", "id": f["id"], "ok": false, "error": {
            "code": "export", "message": "the browser didn't start"}}),
        );
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("The picture couldn't be made: the browser didn't start")
        );
        assert_eq!(m.to_copy.len(), 1);
    }

    #[test]
    fn a_views_files_go_up_then_on_as_what_takes_them_says() {
        let mut m = in_chat();
        let spec = |to: Value| json!({"key": "msg_1-0", "node": "n2", "accept": "image/*", "multiple": true, "to": to});
        // Each goes up as the composer's do.
        let frames = m.view_upload(
            "msg_1",
            "split",
            spec(json!({"handler": "h1"})),
            vec!["C:/p/a.jpg".into(), "C:/p/b.csv".into()],
        );
        assert_eq!(frames.len(), 2);
        assert_eq!(
            (&frames[0]["t"], &frames[1]["path"]),
            (&json!("file.upload"), &json!("C:/p/b.csv"))
        );
        m.take(&json!({"t": "core.file", "id": frames[0]["id"], "file": {"file": "aa", "name": "a.jpg", "mime": "image/jpeg", "size": 9, "width": 4, "height": 3}}));
        assert!(m.views_given.is_empty(), "not until they're all up");
        m.take(&json!({"t": "core.file", "id": frames[1]["id"], "file": {"file": "bb", "name": "b.csv", "mime": "text/csv", "size": 5}}));
        let u = m.views_given.pop().unwrap();
        assert!(m.attachments.is_empty(), "they aren't the composer's");
        assert_eq!(
            u.files(),
            vec![
                json!({"file": "aa", "name": "a.jpg", "mime": "image/jpeg", "size": 9, "w": 4, "h": 3}),
                json!({"file": "bb", "name": "b.csv", "mime": "text/csv", "size": 5})
            ]
        );
        assert_eq!(
            u.local(),
            vec![("aa".to_string(), "C:/p/a.jpg".to_string())]
        );
        // A handler hears them; a kept field keeps them; a form's field holds them.
        let f = m.view_given(&u).unwrap();
        assert_eq!(
            (
                f["name"].as_str(),
                &f["args"]["handler"],
                &f["args"]["value"][1]["file"]
            ),
            (Some("view.event"), &json!("h1"), &json!("bb"))
        );
        let kept = ViewUpload {
            spec: spec(json!({"keep": "photos"})),
            ..u.clone()
        };
        let f = m.view_given(&kept).unwrap();
        assert_eq!(
            (f["name"].as_str(), &f["args"]["name"]),
            (Some("view.keep"), &json!("photos"))
        );
        assert_eq!(
            m.view_given(&ViewUpload {
                spec: spec(json!({"form": true})),
                ..u.clone()
            }),
            None
        );
        // A box without a script sends its action with them: to the agent, or as the answer.
        let f = m
            .view_given(&ViewUpload {
                spec: spec(json!({"action": "agent", "value": "the export"})),
                ..u.clone()
            })
            .unwrap();
        assert_eq!(f["name"], "view.action");
        assert_eq!(
            (
                &f["args"]["node"],
                &f["args"]["value"],
                f["args"]["files"].as_array().map(Vec::len)
            ),
            (&json!("n2"), &json!("the export"), Some(2))
        );
        let f = m
            .view_given(&ViewUpload {
                spec: spec(json!({"action": "reply", "value": null})),
                ..u.clone()
            })
            .unwrap();
        assert_eq!(
            (f["t"].as_str(), f["text"].as_str()),
            (Some("send"), Some("a.jpg, b.csv"))
        );
        assert_eq!(f["answer"]["files"][0]["file"], "aa");
        // One that didn't go up says so, and the rest still go.
        let frames = m.view_upload(
            "msg_1",
            "split",
            spec(json!({"form": true})),
            vec!["C:/p/a.jpg".into(), "C:/p/c.jpg".into()],
        );
        m.take(&json!({"t": "core.file", "id": frames[0]["id"], "error": {"message": "too big"}}));
        m.take(&json!({"t": "core.file", "id": frames[1]["id"], "file": {"file": "cc", "name": "c.jpg", "mime": "image/jpeg", "size": 9}}));
        assert_eq!(m.views_given.pop().map(|u| u.files().len()), Some(1));
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("1 of the files didn't go up.")
        );
    }

    #[test]
    fn a_views_events_and_watch_go_as_commands() {
        let mut m = Model::new();
        let press = crate::weft::draw::Act::event("n4", "h2", Value::Null);
        let f = m.view_action("msg_1", "view_1", &press.action, press.value, &press.node);
        assert_eq!(f["name"], "view.event");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "view": "view_1", "node": "n4", "handler": "h2", "value": null})
        );
        let typed = crate::weft::draw::Act::event("n1", "h1", json!(64));
        let f = m.view_action("msg_1", "view_1", &typed.action, typed.value, &typed.node);
        assert_eq!(
            (&f["args"]["node"], &f["args"]["value"]),
            (&json!("n1"), &json!(64))
        );
        let f = m.view_action("msg_1", "view_1", "agent", json!({"approve": "pr-418"}), "");
        assert_eq!(f["name"], "view.action");
        assert!(f["args"].get("node").is_none());
        // A form sent to the agent names itself, for the view to keep as its answer.
        let f = m.view_action("msg_1", "view_1", "agent", json!({"Ship": true}), "ship");
        assert_eq!(f["args"]["node"], "ship");
        // A kept field's new value, and an answer to an ask to read a host.
        let kept = crate::weft::draw::Act::keep("boots", json!(true));
        let f = m.view_action("msg_1", "view_1", &kept.action, kept.value, &kept.node);
        assert_eq!(f["name"], "view.keep");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "view": "view_1", "name": "boots", "value": true})
        );
        let f = m.view_allow("msg_1", "view_1", "api.example.com", false);
        assert_eq!(f["name"], "view.allow");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "view": "view_1", "host": "api.example.com", "allow": false})
        );

        let one: BTreeSet<_> = [("msg_1".to_string(), "view_1".to_string())].into();
        // Not while offline.
        assert!(m.watch_views(&one).is_none());
        m.take(&json!({"t": "core.conn", "state": "live"}));
        // Nothing on screen, and nothing told: nothing to say.
        assert!(m.watch_views(&BTreeSet::new()).is_none());
        let f = m.watch_views(&one).unwrap();
        assert_eq!(f["name"], "view.watch");
        assert_eq!(
            f["args"],
            json!({"views": [{"message": "msg_1", "view": "view_1"}]})
        );
        // The same again isn't sent again.
        assert!(m.watch_views(&one).is_none());
        // After a reconnect, it's told again.
        m.take(&json!({"t": "core.conn", "state": "offline", "retry_ms": 1000}));
        m.take(&json!({"t": "core.conn", "state": "live"}));
        assert!(m.watch_views(&one).is_some());
        // Its chat off screen: none.
        assert_eq!(m.unwatch().unwrap()["args"], json!({"views": []}));
        assert!(m.unwatch().is_none());
    }

    #[test]
    fn a_card_takes_its_blocks_place() {
        let mut m = Model::new();
        let progress = |v: f64| json!({"id": "card_1", "type": "progress", "title": "", "label": "Copying", "value": v});
        m.card(&json!({"t": "card", "message": "msg_1", "block": 2, "card": progress(0.2)}));
        m.card(&json!({"t": "card", "message": "msg_1", "block": 2, "card": progress(0.7)}));
        let blocks = &m.live["msg_1"];
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[2].kind, "card");
        assert_eq!(
            blocks[2].card.as_ref().map(|c| &c.body),
            Some(&CardBody::Progress {
                label: "Copying".into(),
                value: 0.7
            })
        );
        let kept = Block::of(
            &json!({"kind": "card", "card": {"id": "card_2", "type": "choices", "title": "Which?", "options": ["Red", "Blue"]}}),
        );
        assert_eq!(
            kept.card.map(|c| c.body),
            Some(CardBody::Choices {
                message: String::new(),
                options: vec!["Red".into(), "Blue".into()],
                chosen: None,
                own: None,
                answered: None,
                sending: false,
            })
        );
        assert!(Card::of(&json!({"type": "chart"})).is_none());
    }

    #[test]
    fn proposals_wait_and_are_kept_as_changed() {
        let mut m = Model::new();
        let list = m.load_proposals();
        m.result(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"proposals": [
            {"id": "prop_2", "agent": "a_1", "kind": "skill", "why": "You showed me.",
             "skill": {"name": "shop-search", "description": "Searching.", "body": "1. Search."},
             "recording": "rec_1", "steps": [
                {"kind": "page", "title": "Shop", "url": "https://shop.example"},
                {"kind": "type", "into": "textbox \"Password\"", "secret": true},
                {"kind": "click", "on": "button \"Go\""}]},
            {"id": "prop_1", "agent": "a_1", "kind": "note", "note": {"text": "Ann likes wool.", "site": "", "shared": false}}
        ]}}));
        assert_eq!(m.proposals.len(), 2);
        assert_eq!(m.proposals[0].title(), "shop-search");
        assert_eq!(
            m.proposals[0].steps,
            vec![
                "On Shop".to_string(),
                "Typed something secret into textbox \"Password\"".to_string(),
                "Clicked button \"Go\"".to_string()
            ]
        );
        assert_eq!(m.proposals[1].title(), "Ann likes wool.");
        let mut changed = m.proposals[0].clone();
        changed.description = "Searching the shop.".into();
        let keep = m.keep_proposal(&changed);
        assert_eq!(keep["name"], "proposal.keep");
        assert_eq!(keep["args"]["id"], "prop_2");
        assert_eq!(keep["args"]["skill"]["description"], "Searching the shop.");
        assert_eq!(m.proposals.len(), 1);
        let dropped = m.drop_proposal("prop_1");
        assert_eq!(dropped["args"]["id"], "prop_1");
        assert!(m.proposals.is_empty());
    }

    /// A reply with what its agent kept or proposed under it (docs/agents-that-do-things.md, "Sharing and
    /// learning"), as the instance sends it.
    fn learned_reply() -> Value {
        json!({"id": "msg_9", "conversation": "c_1", "role": "agent", "agent": "a_1", "at": 2, "status": "done",
        "blocks": [{"kind": "text", "text": "Done."}],
        "learned": [
            {"id": "prop_1", "agent": "a_1", "kind": "note", "status": "kept", "by": "auto", "why": "",
             "note": {"text": "Ann buys wool socks.", "site": "", "shared": false}},
            {"id": "prop_2", "agent": "a_1", "kind": "note", "status": "undone", "by": "d_1", "why": "",
             "note": {"text": "Ann's sister is Bea.", "site": "", "shared": false}},
            {"id": "prop_3", "agent": "a_1", "kind": "fix", "status": "kept", "by": "auto", "why": "The button moved.",
             "fix": {"name": "post-release-notes", "body": "fixed", "failed": {"step": "Press Publish", "why": "There's no Publish button."},
                     "lines": [{"op": "-", "text": "3. Press Publish."}, {"op": "+", "text": "3. Press Release."}]}},
            {"id": "prop_4", "agent": "a_1", "kind": "note", "status": "waiting", "why": "",
             "note": {"text": "Ann works at NTNU.", "site": "", "shared": false}},
            {"id": "prop_5", "agent": "a_1", "kind": "note", "status": "waiting", "why": "",
             "note": {"text": "Ann's team is Platform.", "site": "", "shared": true}},
            {"id": "prop_6", "agent": "a_1", "kind": "fix", "status": "waiting", "why": "",
             "fix": {"name": "order-socks", "body": "new", "failed": {"step": "Pay", "why": "No card."}, "lines": []}},
            {"id": "prop_7", "agent": "a_1", "kind": "note", "status": "waiting", "later": true, "why": "",
             "note": {"text": "Put off.", "site": "", "shared": false}},
            {"id": "prop_8", "agent": "a_1", "kind": "note", "status": "dropped", "why": "",
             "note": {"text": "Dropped.", "site": "", "shared": false}}
        ]})
    }

    #[test]
    fn a_reply_keeps_its_notes_separate_from_skill_fixes_and_proposals() {
        let m = Model::new();
        let msg = m.message_of(&learned_reply());
        let v = msg.learned_view();
        assert_eq!(v.notes.len(), 2);
        assert_eq!(v.fixes.len(), 1);
        assert_eq!(v.fixes[0].1, "Fixed the skill post-release-notes");
        assert_eq!(
            v.fixes[0].0.failed_line(),
            "Failed at \u{201c}Press Publish\u{201d}: There's no Publish button."
        );
        assert_eq!(v.fixes[0].0.lines[1].op, "+");
        // A note waiting from before every note was kept at once shows nothing: the
        // instance keeps it when it starts (LOO-399).
        assert!(v.notes.iter().all(|l| l.status != "waiting"));
        assert_eq!(v.notes[0].for_whom("Juniper"), "For Juniper");
        assert_eq!(v.fix_asks.len(), 1);
        assert_eq!(v.later, 1);
        // Forgotten notes still belong to this reply.
        let mut all_undone = learned_reply();
        all_undone["learned"][0]["status"] = json!("undone");
        assert_eq!(m.message_of(&all_undone).learned_view().notes.len(), 2);
    }

    #[test]
    fn a_fix_on_its_card_is_kept_as_the_person_changed_it_and_undone() {
        let mut m = Model::new();
        let msg = m.message_of(&learned_reply());
        let mut fix = msg.learned_view().fix_asks[0].proposal();
        fix.body = "changed".into();
        let keep = m.keep_proposal(&fix);
        assert_eq!(keep["args"]["fix"]["body"], "changed");
        let undo = m.undo_proposal("prop_3");
        assert_eq!(undo["name"], "proposal.undo");
        assert_eq!(undo["args"]["id"], "prop_3");
    }

    #[test]
    fn a_kept_note_in_the_activity_log_can_be_undone() {
        let mut m = Model::new();
        m.selected = Some("a_1".into());
        let f = m.load_activity().unwrap();
        m.result(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"activity": [
            {"id": 2, "agent": "a_1", "kind": "memory", "text": "Remembered: Ann buys wool socks.", "by": "auto", "at": 1, "proposal": "prop_1", "undo": true},
            {"id": 1, "agent": "a_1", "kind": "tool", "text": "Ran notify", "by": "", "at": 1}
        ]}}));
        assert!(m.activity[0].undo && m.activity[0].proposal == "prop_1");
        assert!(!m.activity[1].undo);
        _ = m.undo_proposal("prop_1");
        assert!(!m.activity[0].undo);
    }

    #[test]
    fn looking_back_over_a_chat_isnt_shown_working() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "runs", "items": [
            {"run": "run_1", "conversation": "c_1", "agent": "a_1", "message": "msg_1", "quiet": true},
            {"run": "run_2", "conversation": "c_2", "agent": "a_1", "message": "msg_2"}
        ]}));
        assert!(m.runs[0].quiet && !m.runs[1].quiet);
    }

    #[test]
    fn the_small_window_only_follows_the_browser() {
        let mut m = Model::new();
        let followed = m.watch(Some("a_1".into()), true).unwrap();
        assert_eq!(followed["args"]["follow"], true);
        assert!(m.watch(Some("a_1".into()), true).is_none());
        // Opened beside the chat, the same browser is watched, which keeps it open.
        let watched = m.watch(Some("a_1".into()), false).unwrap();
        assert_eq!(watched["args"]["follow"], false);
        assert_eq!(watched["args"]["on"], true);
        let off = m.watch(None, true).unwrap();
        assert_eq!(off["args"]["on"], false);
        assert!(m.watch(None, false).is_none());
    }

    #[test]
    fn the_instance_hears_the_size_the_page_is_shown_at() {
        let mut m = Model::new();
        // Before anything's watched, the size is kept for the watch to come.
        assert!(m.show_page_at(420.0, 262.5).is_none());
        let watched = m.watch(Some("a_1".into()), true).unwrap();
        assert_eq!(watched["args"]["width"], 448);
        assert_eq!(watched["args"]["height"], 288);
        // Opened in the panel, wider: asked again; the same size again asks nothing.
        let wider = m.show_page_at(720.0, 450.0).unwrap();
        assert_eq!(wider["name"], "browser.watch");
        assert_eq!(wider["args"]["width"], 736);
        assert_eq!(wider["args"]["follow"], true);
        assert!(m.show_page_at(730.0, 456.0).is_none());
        // A frame as a binary message's head and JPEG, for the browser watched alone.
        m.take_page(
            &json!({"agent": "a_2", "width": 1264, "height": 705}),
            vec![1],
        );
        assert!(m.frame.is_none());
        m.take_page(
            &json!({"agent": "a_1", "width": 1264, "height": 705}),
            vec![0xFF, 0xD8],
        );
        let f = m.frame.as_ref().unwrap();
        assert!(f.jpeg == [0xFF, 0xD8] && f.width == 1264.0 && f.height == 705.0);
        assert!(m.page_moved);
        // An instance of protocol version 1 sends it in base64.
        assert!(!m.take(&json!({"t": "browser.frame", "agent": "a_1", "data": "/9j/", "width": 1264, "height": 705})));
        assert_eq!(m.frame.as_ref().unwrap().jpeg, [0xFF, 0xD8, 0xFF]);
    }

    #[test]
    fn the_browser_says_when_it_records() {
        let mut m = Model::new();
        m.watching = Some("a_1".into());
        m.browser_state(&json!({"agent": "a_1", "open": true, "person": true, "asked": "", "secret": "", "recording": true, "steps": 4}));
        let b = m.browser("a_1");
        assert!(b.recording && b.steps == 4);
        let f = m.record_browser(false).unwrap();
        assert_eq!(f["name"], "browser.record");
        assert_eq!(f["args"]["on"], false);
    }

    // LOO-279: an app started while the agent waited for the person in its browser
    // showed nothing of it, since a browser's state isn't kept for it to catch up on.
    #[test]
    fn an_app_that_connects_asks_how_the_browser_is() {
        let mut m = Model::new();
        m.selected = Some("a_1".into());
        let asks = |m: &mut Model| -> Vec<Value> {
            m.fetches()
                .into_iter()
                .filter(|f| f["name"] == "browser.watch")
                .collect()
        };
        assert!(asks(&mut m).is_empty(), "not before it's connected");
        m.take(&json!({"t": "synced", "seq": 0}));
        let asked = asks(&mut m);
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["args"], json!({"agent": "a_1", "on": false}));
        assert!(asks(&mut m).is_empty(), "once");
        // Its answer is the browser's state, which shows the ask.
        m.result(&json!({"t": "result", "id": asked[0]["id"], "ok": true, "value": {"agent": "a_1", "open": true, "person": false, "asked": "Sign in for me", "secret": "", "recording": false, "steps": 0}}));
        assert_eq!(m.browser("a_1").asked, "Sign in for me");
        // Another agent on screen is asked about too; one watched is watched again.
        m.selected = Some("a_2".into());
        assert_eq!(asks(&mut m)[0]["args"]["agent"], "a_2");
        m.watching = Some("a_2".into());
        m.take(&json!({"t": "synced", "seq": 0}));
        let again = asks(&mut m);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0]["args"]["on"], true);
    }

    // LOO-279: clicks and keys on the page did nothing until the person had pressed
    // Take over, which a long line beside it had pushed out of sight.
    #[test]
    fn a_click_on_the_page_takes_the_browser_over() {
        let mut m = Model::new();
        m.watching = Some("a_1".into());
        let click = json!({"kind": "click", "x": 40.0, "y": 60.0});
        // A browser that isn't open takes nothing.
        assert!(m.browser_input(click.clone()).is_empty());
        m.browser_state(&json!({"agent": "a_1", "open": true, "person": false, "asked": "Sign in for me", "secret": "", "recording": false, "steps": 0}));
        // Keys, text and the wheel wait for the person to have it.
        assert!(m
            .browser_input(json!({"kind": "key", "key": "Tab"}))
            .is_empty());
        assert!(m
            .browser_input(json!({"kind": "wheel", "x": 1.0, "y": 1.0, "dy": 40.0}))
            .is_empty());
        // A click takes it over and lands, in that order.
        let sent = m.browser_input(click);
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0]["name"], "browser.take");
        assert_eq!(sent[0]["args"]["agent"], "a_1");
        assert_eq!(sent[1]["name"], "browser.input");
        assert_eq!(sent[1]["args"]["kind"], "click");
        assert_eq!(sent[1]["args"]["agent"], "a_1");
        // What's typed next goes straight to the page.
        assert!(m.browser("a_1").person);
        let typed = m.browser_input(json!({"kind": "text", "text": "ann"}));
        assert_eq!(typed.len(), 1);
        assert_eq!(typed[0]["name"], "browser.input");
        assert_eq!(typed[0]["args"]["text"], "ann");
        // Refused as not theirs, keys wait again.
        m.result(&json!({"t": "result", "id": typed[0]["id"], "ok": false, "error": {"code": "not_yours", "message": "Take over the browser first."}}));
        assert!(!m.browser("a_1").person);
        assert!(m
            .browser_input(json!({"kind": "key", "key": "Enter"}))
            .is_empty());
    }

    #[test]
    fn a_message_is_answered_with_the_reply() {
        let mut m = with_panel();
        let said = m
            .door(8, "message_agent", &json!({"agent": "Main", "text": "hi"}))
            .unwrap();
        m.result(
            &json!({"t": "result", "id": said["id"], "ok": true, "value": {"reply": "hello"}}),
        );
        assert_eq!(m.door_answers, vec![(8, Ok(json!("hello")))]);
    }

    #[test]
    fn the_door_answers_by_message() {
        let mut m = with_panel();
        let get = m.door(7, "data.get", &json!({"key": "k"})).unwrap();
        m.result(&json!({"t": "result", "id": get["id"], "ok": true, "value": {"value": 41}}));
        assert_eq!(m.door_answers, vec![(7, Ok(json!(41)))]);
    }

    #[test]
    fn a_move_waits_for_the_core_and_a_failure_is_said() {
        let mut m = Model::new();
        assert!(m.move_instance("", "loom-move-1").is_none());
        let f = m
            .move_instance("https://new.example", "loom-move-1")
            .unwrap();
        assert_eq!(f["name"], "instance.move");
        assert_eq!(m.moving.as_deref(), Some("https://new.example"));
        m.result(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "move_failed", "message": "refused"}}));
        assert!(m.moving.is_none());
        assert!(m.notices.last().unwrap().contains("refused"));
        m.move_instance("https://new.example", "loom-move-1");
        m.take(&json!({"t": "core.moved", "address": "https://new.example"}));
        assert!(m.moving.is_none());
        // Good news, said as such rather than as something that went wrong.
        assert!(m
            .said
            .last()
            .unwrap()
            .contains("moved to https://new.example"));
    }

    #[test]
    fn imports_are_scanned_run_and_said() {
        let mut m = Model::new();
        let scan = m.load_imports();
        assert_eq!(scan["name"], "import.scan");
        assert!(m.import_loading);
        m.result(&json!({"t": "result", "id": scan["id"], "ok": true, "value": {"sources": [
            {"from": "openbot", "name": "OpenBot", "found": true, "text": "2 agents, 3 messages"},
            {"from": "grokbot", "name": "Grok Bot", "found": false, "why": "There's no Grok Bot data here"}
        ]}}));
        assert!(!m.import_loading);
        assert_eq!(m.import_sources.len(), 2);
        assert!(m.import_sources[0].found && !m.import_sources[1].found);
        let run = m.run_import("openbot");
        assert_eq!(run["args"], json!({"from": "openbot"}));
        assert_eq!(m.importing.as_deref(), Some("openbot"));
        m.result(&json!({"t": "result", "id": run["id"], "ok": true, "value": {"text": "Brought over from OpenBot: 2 agents.", "not": ["Keys stay in OpenBot."]}}));
        let done = m.import_done.clone().unwrap();
        assert!(m.importing.is_none() && !done.error && done.from == "openbot");
        assert_eq!(done.not, vec!["Keys stay in OpenBot.".to_string()]);
        let again = m.run_import("grokbot");
        m.result(&json!({"t": "result", "id": again["id"], "ok": false, "error": {"code": "not_allowed", "message": "Only the instance's owner imports"}}));
        assert!(m.import_done.unwrap().error);
    }

    #[test]
    fn the_push_relay_is_asked_set_and_turned_off() {
        let mut m = Model::new();
        let ask = m.set_relay(None);
        assert_eq!(ask["name"], "instance.relay");
        assert_eq!(ask["args"], json!({}));
        m.result(&json!({"t": "result", "id": ask["id"], "ok": true, "value": {"on": false}}));
        assert_eq!(m.relay.as_deref(), Some(""));
        let on = m.set_relay(Some("https://push.loom.example"));
        assert_eq!(on["args"], json!({"url": "https://push.loom.example"}));
        m.result(&json!({"t": "result", "id": on["id"], "ok": true, "value": {"on": true, "url": "https://push.loom.example", "key": "k"}}));
        assert_eq!(m.relay.as_deref(), Some("https://push.loom.example"));
        let off = m.set_relay(Some(""));
        m.result(&json!({"t": "result", "id": off["id"], "ok": false, "error": {"code": "not_allowed", "message": "Only the instance's owner"}}));
        assert_eq!(m.relay.as_deref(), Some("https://push.loom.example"));
        assert!(m
            .notices
            .last()
            .unwrap()
            .contains("Only the instance's owner"));
    }

    #[test]
    fn find_marks_the_whole_query_in_any_case() {
        assert_eq!(
            find_ranges("Build the build, BUILD!", "build"),
            vec![0..5, 10..15, 17..22]
        );
        assert_eq!(find_ranges("main passed", "  main pa "), vec![0..7]);
        assert_eq!(find_ranges("aaa", "aa"), vec![0..2]);
        assert_eq!(find_ranges("Café", "CAFÉ"), vec![0..5]);
        assert!(find_ranges("anything", "   ").is_empty());
    }

    #[test]
    fn finding_in_a_chat_steps_through_each_match_from_the_newest() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        let frame = m.find("build").expect("asks the instance");
        assert_eq!(frame["args"]["conversation"], "c_1");
        let id = frame["id"].as_str().unwrap().to_string();
        let msg = |id: &str, role: &str, text: &str| json!({"message": {"id": id, "conversation": "c_1", "role": role, "blocks": [{"kind": "text", "text": text}]}, "snippet": ""});
        m.take(&json!({"t": "result", "id": id, "value": {"results": [
            msg("msg_1", "person", "Did the build pass? The **build** on main."),
            msg("msg_2", "agent", "No build words here, only buil"),
        ]}}));
        let f = m.find.clone().unwrap();
        // The person's words are one piece; the answer's bubble is its block.
        assert_eq!(f.matches.len(), 3);
        assert_eq!(
            f.matches[2],
            Found {
                message: "msg_2".into(),
                piece: 0,
                nth: 0
            }
        );
        assert_eq!(m.found(), Some(&f.matches[2]));
        assert_eq!(m.find_step(-1).unwrap().nth, 1);
        m.find_step(-1);
        // Round from the oldest to the newest.
        assert_eq!(m.find_step(-1).unwrap().message, "msg_2");
        // Another chat closes it.
        m.select(Some("a_2".into()));
        assert!(m.find.is_none());
    }

    #[test]
    fn a_reply_in_another_chat_is_unread_until_it_is_opened() {
        let mut m = Model::new();
        m.conversations = vec![
            Conversation {
                id: "c_1".into(),
                agent: "a_1".into(),
                task: None,
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
            Conversation {
                id: "c_2".into(),
                agent: "a_2".into(),
                task: None,
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
        ];
        m.select(Some("a_1".into()));
        let reply = |conversation: &str, agent: &str| json!({"t": "event", "kind": "message.created", "conversation": conversation, "message": {"id": "msg_1", "conversation": conversation, "role": "agent", "agent": agent}});
        // During catch-up, replies were seen before.
        m.take(&reply("c_2", "a_2"));
        assert!(m.unread.is_empty());
        m.synced = true;
        m.take(&reply("c_1", "a_1"));
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_2", "message": {"id": "msg_2", "conversation": "c_2", "role": "person"}}));
        assert!(m.unread.is_empty());
        m.take(&reply("c_2", "a_2"));
        assert!(m.unread.contains("a_2"));
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_2", "message": {"id": "msg_3", "conversation": "c_2", "role": "agent", "agent": "a_2"}}));
        m.select(Some("a_2".into()));
        assert!(m.unread.is_empty());
        // The "2 new" line is above the first of them, while the chat stays open.
        assert_eq!(m.new_line, Some(("msg_1".into(), 2)));
        m.select(Some("a_2".into()));
        assert_eq!(m.new_line, Some(("msg_1".into(), 2)));
        m.select(Some("a_1".into()));
        assert_eq!(m.new_line, None);
    }

    /// A model with agent a_1's chat c_1 and a_2's c_2, a_1's open, caught up.
    fn two_chats() -> Model {
        let mut m = Model::new();
        m.conversations = ["1", "2"]
            .iter()
            .map(|n| Conversation {
                id: format!("c_{n}"),
                agent: format!("a_{n}"),
                task: None,
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            })
            .collect();
        m.select(Some("a_1".into()));
        m.synced = true;
        m
    }

    fn came(m: &Model) -> Vec<(String, Came)> {
        m.shown().into_iter().map(|x| (x.id, x.came)).collect()
    }

    fn created(conversation: &str, id: &str, role: &str) -> Value {
        json!({"t": "event", "kind": "message.created", "conversation": conversation, "message": {"id": id, "conversation": conversation, "role": role, "agent": "a_1", "at": 9, "blocks": [{"kind": "text", "text": "Words"}]}})
    }

    fn page(conversation: &str, ids: &[&str]) -> Value {
        let items: Vec<Value> = ids
            .iter()
            .map(|id| json!({"id": id, "role": "agent", "at": 1, "blocks": [{"kind": "text", "text": "Words"}]}))
            .collect();
        json!({"t": "core.data", "id": format!("app.messages:{conversation}"), "what": "messages", "items": items})
    }

    #[test]
    fn what_comes_while_a_chat_is_open_is_live_and_what_was_there_came_before() {
        use Came::*;
        let mut m = two_chats();
        // What was there when it opened.
        m.take(&page("c_1", &["msg_1"]));
        assert_eq!(came(&m), vec![("msg_1".into(), Before)]);
        // A reply being written, as it streams in, and once it's come.
        m.runs = vec![Run {
            id: "run_1".into(),
            conversation: "c_1".into(),
            agent: "a_1".into(),
            message: "msg_2".into(),
            quiet: false,
        }];
        m.take(&json!({"t": "delta", "run": "run_1", "message": "msg_2", "block": 0, "kind": "text", "pos": 0, "text": "Long words"}));
        assert_eq!(came(&m)[1], ("msg_2".into(), Live));
        m.take(&created("c_1", "msg_2", "agent"));
        m.runs.clear();
        assert_eq!(came(&m)[1], ("msg_2".into(), Live));
        // The person's own, waiting to go, and once it's stored.
        m.send("Thanks").unwrap();
        assert_eq!(came(&m).last().unwrap().1, Live);
        m.take(&created("c_1", "msg_3", "person"));
        assert_eq!(
            came(&m),
            vec![
                ("msg_1".into(), Before),
                ("msg_2".into(), Live),
                ("msg_3".into(), Live)
            ]
        );
        // The page read again keeps them so, while the chat stays open, and so does
        // picking the same chat again.
        m.take(&page("c_1", &["msg_1", "msg_2", "msg_3"]));
        m.select(Some("a_1".into()));
        assert_eq!(came(&m)[1], ("msg_2".into(), Live));
        // Away and back, it opens again: what came last time came before now.
        m.select(Some("a_2".into()));
        m.select(Some("a_1".into()));
        m.take(&page("c_1", &["msg_1", "msg_2", "msg_3"]));
        assert!(came(&m).iter().all(|(_, c)| *c == Before));
        // What catching up brings came before, too.
        m.synced = false;
        m.take(&created("c_1", "msg_4", "agent"));
        assert_eq!(came(&m)[3], ("msg_4".into(), Before));
    }

    #[test]
    fn replies_that_came_while_away_are_unread_until_the_chat_opens_again() {
        use Came::*;
        let mut m = two_chats();
        m.take(&page("c_1", &["msg_1"]));
        m.select(Some("a_2".into()));
        m.take(&created("c_1", "msg_2", "agent"));
        m.take(&created("c_1", "msg_3", "agent"));
        m.select(Some("a_1".into()));
        m.take(&page("c_1", &["msg_1", "msg_2", "msg_3"]));
        assert_eq!(
            came(&m),
            vec![
                ("msg_1".into(), Before),
                ("msg_2".into(), Unread),
                ("msg_3".into(), Unread)
            ]
        );
        // One that comes now is live; opened again later, they were all read before.
        m.take(&created("c_1", "msg_4", "agent"));
        assert_eq!(came(&m)[3], ("msg_4".into(), Live));
        m.select(Some("a_2".into()));
        m.select(Some("a_1".into()));
        m.take(&page("c_1", &["msg_1", "msg_2", "msg_3", "msg_4"]));
        assert!(came(&m).iter().all(|(_, c)| *c == Before));
    }

    #[test]
    fn a_routines_thread_is_shown_only_when_opened() {
        let mut m = Model::new();
        let conversation = |id: &str, routine: Option<&str>| Conversation {
            id: id.into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: routine.map(String::from),
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        };
        // The thread first, as if it were newer than the chat.
        m.conversations = vec![
            conversation("c_thread", Some("rt_1")),
            conversation("c_chat", None),
        ];
        m.select(Some("a_1".into()));
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_chat"),
            "a routine's thread isn't the chat"
        );
        m.show_branch(Some("c_thread".into()));
        assert_eq!(m.conversation().as_deref(), Some("c_thread"));
        assert!(m
            .branch_open()
            .is_some_and(|c| c.routine.as_deref() == Some("rt_1")));
    }

    #[test]
    fn another_agents_thread_never_takes_the_chats_place() {
        // As the core gives them, newest first: Casper's thread with Redstone, from
        // message_agent, newer than the person's chat with Redstone.
        let items = json!({"t": "core.data", "what": "conversations", "items": [
            {"id": "c_19", "agent": "a_2", "title": "From Casper", "asked_by": "a_1"},
            {"id": "c_3", "agent": "a_2", "title": ""},
            {"id": "c_1", "agent": "a_1", "title": ""}
        ]});
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "color": "violet"},
            {"id": "a_2", "name": "Redstone", "color": "red"}
        ]});
        let mut m = Model::new();
        m.take(&agents);
        m.take(&items);
        m.select(Some("a_2".into()));
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_3"),
            "opening Redstone shows the person's chat with it"
        );
        let asks = m.asks("a_2");
        assert_eq!(asks.len(), 1);
        assert_eq!(asks[0].label, "From Casper");
        assert_eq!(asks[0].by.as_deref(), Some("a_1"));
        assert!(m.asks("a_1").is_empty());
        // A reply in the thread marks the thread, not Redstone's chat.
        m.select(Some("a_1".into()));
        m.synced = true;
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_19", "message": {"id": "msg_9", "conversation": "c_19", "role": "agent", "agent": "a_2"}}));
        assert!(m.unread.is_empty());
        assert!(m.asks("a_2")[0].unread);
        // It opens in the chat's place, and the chat comes back.
        m.select(Some("a_2".into()));
        m.show_branch(Some("c_19".into()));
        assert_eq!(m.conversation().as_deref(), Some("c_19"));
        assert_eq!(
            m.ask_open().map(|k| k.label).as_deref(),
            Some("From Casper")
        );
        assert!(!m.asks("a_2")[0].unread);
        m.show_branch(None);
        assert_eq!(m.conversation().as_deref(), Some("c_3"));
        // So does a notification about it.
        m.open_about("a_2", "c_19");
        assert_eq!(m.conversation().as_deref(), Some("c_19"));
        // After a restart, from the same lists.
        let mut again = Model::new();
        again.take(&agents);
        again.take(&items);
        again.select(Some("a_2".into()));
        assert_eq!(again.conversation().as_deref(), Some("c_3"));
    }

    #[test]
    fn an_agents_row_opens_its_marked_chat_whatever_it_makes() {
        // As the core gives them, newest first: a conversation Casper made for itself
        // mid-task, with the newest message, an older chat from before the person started
        // a new one, and the person's chat with Casper, marked main.
        let items = json!({"t": "core.data", "what": "conversations", "items": [
            {"id": "c_22", "agent": "a_2", "title": "Plenpartner warm-up", "made_by": "a_2"},
            {"id": "c_4", "agent": "a_2", "title": ""},
            {"id": "c_5", "agent": "a_2", "title": "", "main": true},
            {"id": "c_1", "agent": "a_1", "title": "", "main": true}
        ]});
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Redstone", "color": "red"},
            {"id": "a_2", "name": "Casper", "color": "violet"}
        ]});
        let mut m = Model::new();
        m.take(&agents);
        m.take(&items);
        m.select(Some("a_2".into()));
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_5"),
            "opening Casper shows the person's chat with it"
        );
        // What it made is a row under it, by its own title, that the person writes in.
        let threads = m.asks("a_2");
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].conversation, "c_22");
        assert_eq!(threads[0].label, "Plenpartner warm-up");
        assert_eq!(threads[0].by.as_deref(), Some("a_2"));
        assert!(threads[0].made);
        // A message the person sends goes to the chat they see, named.
        let sent = m.send("hello").unwrap();
        assert_eq!(sent["conversation"], "c_5");
        // A reply in the thread marks the thread, not Casper's chat.
        m.select(Some("a_1".into()));
        m.synced = true;
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_22", "message": {"id": "msg_9", "conversation": "c_22", "role": "agent", "agent": "a_2"}}));
        assert!(m.unread.is_empty());
        assert!(m.asks("a_2")[0].unread);
        // Opened on purpose, it shows in the chat's place and takes what's sent; and the
        // chat comes back.
        m.select(Some("a_2".into()));
        m.show_branch(Some("c_22".into()));
        assert_eq!(m.conversation().as_deref(), Some("c_22"));
        assert!(m.ask_open().is_some_and(|k| k.made));
        assert_eq!(m.send("for the thread").unwrap()["conversation"], "c_22");
        m.show_branch(None);
        assert_eq!(m.conversation().as_deref(), Some("c_5"));
        // A notification about it opens it; one about the chat, the chat.
        m.open_about("a_2", "c_22");
        assert_eq!(m.conversation().as_deref(), Some("c_22"));
        m.open_about("a_2", "c_5");
        assert_eq!(m.conversation().as_deref(), Some("c_5"));
        // The person's new chat is the chat once the instance marks it, and the old one
        // is neither the chat nor a thread.
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_30", "agent": "a_2", "title": "", "main": true},
                {"id": "c_22", "agent": "a_2", "title": "Plenpartner warm-up", "made_by": "a_2"},
                {"id": "c_5", "agent": "a_2", "title": ""},
                {"id": "c_1", "agent": "a_1", "title": "", "main": true}
            ]}),
        );
        assert_eq!(m.conversation().as_deref(), Some("c_30"));
        assert_eq!(m.asks("a_2").len(), 1);
        // After a restart, from the same lists.
        let mut again = Model::new();
        again.take(&agents);
        again.take(&items);
        again.select(Some("a_2".into()));
        assert_eq!(again.conversation().as_deref(), Some("c_5"));
        // From an instance before chats were marked, the newest that may be the chat.
        let mut older = Model::new();
        older.take(&agents);
        older.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_22", "agent": "a_2", "title": "Plenpartner warm-up", "made_by": "a_2"},
                {"id": "c_5", "agent": "a_2", "title": ""}
            ]}),
        );
        older.select(Some("a_2".into()));
        assert_eq!(older.conversation().as_deref(), Some("c_5"));
    }

    #[test]
    fn rules_come_with_each_change_and_the_what_if_answers() {
        let mut m = Model::new();
        m.take(&json!({"t": "event", "kind": "rules.updated", "rules": [
            {"id": "r_1", "agent": "", "then": "deny", "command": "rm", "said": "Deny commands like rm"},
            {"id": "r_2", "agent": "a_1", "then": "ask", "site": "github.com", "said": "Ask before the site github.com", "note": "Mine"}
        ]}));
        assert_eq!(m.rules.len(), 2);
        assert_eq!(m.rules[1].agent, "a_1");
        assert_eq!(m.rules[1].note, "Mine");
        let f = m.check_rule(json!({"command": "rm -rf x"}));
        assert_eq!(f["name"], "rule.check");
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "value": {"outcome": "deny", "decided": "rule", "why": "Denied by rule r_1."}}));
        let w = m.what_if.clone().unwrap();
        assert_eq!((w.verdict(), w.decided.as_str()), ("Denied", "rule"));
        let f = m.delete_rule("r_1");
        assert_eq!(f["args"]["id"], "r_1");
        assert_eq!(m.rules.len(), 1);
        let f = m.put_rule(json!({"then": "allow", "command": "ls"}));
        let id = f["id"].as_str().unwrap().to_string();
        m.take(
            &json!({"t": "result", "id": id, "error": {"code": "bad_request", "message": "no"}}),
        );
        assert!(m.notices.iter().any(|n| n == "no"));
    }

    #[test]
    fn an_agents_model_and_effort_are_picked() {
        let mut m = Model::new();
        let agent = json!({"id": "a_1", "name": "Main", "options": [
            {"id": "mode", "name": "Mode", "category": "mode", "value": "default", "options": [{"value": "default", "name": "Default"}]},
            {"id": "effort", "name": "Effort", "category": "thought_level", "value": "medium", "options": [{"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}]},
            {"id": "model", "name": "Model", "category": "model", "value": "opus", "options": [{"value": "opus", "name": "Opus"}, {"value": "sonnet", "name": "Sonnet"}]}
        ], "config": {"effort": "high"}});
        m.take(&json!({"t": "core.data", "what": "agents", "items": [agent]}));
        let a = m.agent("a_1").cloned().unwrap();
        let ids: Vec<String> = a.picks().iter().map(|o| o.id.clone()).collect();
        assert_eq!(ids, ["model", "effort"]);
        assert_eq!(a.picked().as_deref(), Some("Opus · High"));
        // A narrow header's brain chip drops the effort.
        assert_eq!(a.picked_model().as_deref(), Some("Opus"));
        let f = m.set_config("a_1", "model", "sonnet").unwrap();
        assert_eq!(f["args"]["config"]["model"], "sonnet");
        assert_eq!(
            m.agent("a_1").unwrap().picked().as_deref(),
            Some("Sonnet · High")
        );
        // A program with an effort and no model has nothing to show once that's dropped.
        m.take(&json!({"t": "core.data", "what": "agents", "items": [{"id": "a_1", "name": "Main", "options": [
            {"id": "effort", "name": "Effort", "category": "thought_level", "value": "medium", "options": [{"value": "medium", "name": "Medium"}]}
        ]}]}));
        let a = m.agent("a_1").unwrap();
        assert_eq!(
            (a.picked().as_deref(), a.picked_model()),
            (Some("Medium"), None)
        );
        // A program that offers nothing to pick shows no picker.
        m.take(
            &json!({"t": "core.data", "what": "agents", "items": [{"id": "a_1", "name": "Main"}]}),
        );
        assert_eq!(m.agent("a_1").unwrap().picked(), None);
    }

    #[test]
    fn an_agent_follows_the_defaults_it_has_nothing_of_its_own_for() {
        let mut m = Model::new();
        let options = json!([
            {"id": "effort", "name": "Effort", "category": "thought_level", "value": "medium", "options": [{"value": "medium", "name": "Medium"}, {"value": "high", "name": "High"}]},
            {"id": "model", "name": "Model", "category": "model", "value": "opus", "options": [{"value": "opus", "name": "Opus"}, {"value": "sonnet", "name": "Sonnet"}]}
        ]);
        let agents = json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Main", "acp_agent": "claude", "options": options, "config": {"effort": "high"}},
            {"id": "a_2", "name": "Careful", "acp_agent": "claude", "options": options, "permission": "ask"}
        ]});
        m.take(&agents);
        assert_eq!(
            m.agent("a_1").unwrap().mode(),
            "",
            "before the defaults come"
        );
        assert!(m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {
            "brain": "claude", "permission": "auto", "busy": "steer", "instructions": "Be brief.",
            "config": {"claude": {"model": "sonnet", "effort": "medium"}, "codex": {"model": "gpt"}}
        }})));
        assert!(m.defaults_came && m.defaults.busy == "steer");
        // The instance says the agents changed by sending them again.
        m.take(&agents);
        let main = m.agent("a_1").cloned().unwrap();
        assert_eq!(main.mode(), "auto");
        assert_eq!(main.picked().as_deref(), Some("Sonnet · High"));
        assert!(main.follows("model") && !main.follows("effort"));
        assert_eq!(m.agent("a_2").unwrap().mode(), "ask");
        // A default its program doesn't offer leaves what the program starts on.
        m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {"config": {"claude": {"model": "haiku"}}}}));
        m.take(&agents);
        assert_eq!(m.agent("a_1").unwrap().followed("model"), "opus");
        assert_eq!(m.agent("a_1").unwrap().mode(), "auto");
        // Null sends a field back to following the default.
        let f = m.set_permission("a_2", None).unwrap();
        assert!(f["args"]["permission"].is_null());
        assert_eq!(m.agent("a_2").unwrap().permission, "");
        let f = m.follow_config("a_1", "effort").unwrap();
        assert!(f["args"]["config"]["effort"].is_null());
        assert!(m.agent("a_1").unwrap().follows("effort"));
        let f = m.set_busy("a_1", Some("queue")).unwrap();
        assert_eq!(f["args"]["busy"], "queue");
    }

    #[test]
    fn a_chat_moves_to_another_program_and_an_agent_has_a_backup() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Main", "acp_agent": "claude", "backup": "none"}
        ]}));
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_1", "agent": "a_1", "title": "Chat"}
            ]}),
        );
        m.select(Some("a_1".into()));
        assert_eq!(m.agent("a_1").unwrap().backup, "none");
        m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {"backup": "codex"}}));
        assert_eq!(m.defaults.backup, "codex");
        let f = m.set_backup("a_1", None).unwrap();
        assert!(f["args"]["backup"].is_null());
        assert_eq!(m.agent("a_1").unwrap().backup, "");
        let f = m.set_backup("a_1", Some("opencode")).unwrap();
        assert_eq!(f["args"]["backup"], "opencode");
        // The chat runs on its agent's program until it's moved.
        m.edit_agent("a_1".into());
        assert_eq!(m.chat_program().as_deref(), Some("claude"));
        assert!(m.move_chat("claude").is_none(), "it's there already");
        let f = m.move_chat("codex").unwrap();
        assert_eq!(f["name"], "conversation.move");
        assert_eq!(f["args"]["conversation"], "c_1");
        assert_eq!(f["args"]["program"], "codex");
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_1", "agent": "a_1", "title": "Chat", "program": "codex"}
            ]}),
        );
        assert_eq!(m.chat_program().as_deref(), Some("codex"));
    }

    #[test]
    fn tasks_come_a_page_at_a_time() {
        let mut m = Model::new();
        assert!(m.load_older_tasks().is_none(), "nothing to go on from");
        m.take(&json!({"t": "result", "id": "app.tasks", "ok": true, "value": {"more": true, "tasks": [
            {"id": "k_3", "agent": "a_1", "conversation": "c_3", "title": "Three", "status": "done"},
            {"id": "k_2", "agent": "a_1", "conversation": "c_2", "title": "Two", "status": "done"}
        ]}}));
        assert!(m.tasks_more);
        let older = m.load_older_tasks().unwrap();
        assert_eq!(older["name"], "task.list");
        assert_eq!(older["args"]["before"], "k_2");
        m.take(&json!({"t": "result", "id": older["id"], "ok": true, "value": {"more": false, "tasks": [
            {"id": "k_1", "agent": "a_1", "conversation": "c_1", "title": "One", "status": "done"}
        ]}}));
        let ids: Vec<&str> = m.tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["k_3", "k_2", "k_1"]);
        assert!(!m.tasks_more);
        // Asked again from the start, it's the newest page again.
        m.take(&json!({"t": "result", "id": "app.tasks", "ok": true, "value": {"more": true, "tasks": [
            {"id": "k_3", "agent": "a_1", "conversation": "c_3", "title": "Three", "status": "done"}
        ]}}));
        assert_eq!(m.tasks.len(), 1);
        assert!(m.tasks_more);
    }

    #[test]
    fn rows_that_move_keep_their_place() {
        // Older messages came before those shown.
        let s = shift(&["c", "d"], &["a", "b", "c", "d"]).unwrap();
        assert_eq!(
            s,
            Shift {
                drop: 0,
                front: 2,
                kept: 2
            }
        );
        assert_eq!(s.place(1, 12.0), (3, 12.0), "the row read stays in view");
        // A new message at the end, and the oldest shown let go.
        let s = shift(&["a", "b", "c"], &["b", "c", "d"]).unwrap();
        assert_eq!(
            s,
            Shift {
                drop: 1,
                front: 0,
                kept: 2
            }
        );
        assert_eq!(s.place(2, 5.0), (1, 5.0));
        assert_eq!(s.place(0, 5.0), (0, 0.0), "a row gone: the first kept");
        // Added at the end, as a reply comes.
        assert_eq!(
            shift(&["a", "b"], &["a", "b", "c"]),
            Some(Shift {
                drop: 0,
                front: 0,
                kept: 2
            })
        );
        // The last replaced, as a message waiting to send is sent.
        assert_eq!(
            shift(&["a", "b", "q"], &["a", "b", "m"]),
            Some(Shift {
                drop: 0,
                front: 0,
                kept: 2
            })
        );
        // Another chat, or none.
        assert_eq!(shift(&["a", "b"], &["x", "y"]), None);
        assert_eq!(shift::<&str>(&[], &["x"]), None);
        assert_eq!(shift(&["a"], &[]), None);
    }

    #[test]
    fn older_messages_coming_read_the_shown_chat_again() {
        let mut m = Model::new();
        m.take(
            &json!({"t": "core.data", "what": "agents", "items": [{"id": "a_1", "name": "Main"}]}),
        );
        m.take(
            &json!({"t": "core.data", "what": "conversations", "items": [
                {"id": "c_1", "agent": "a_1", "title": "Chat"}
            ]}),
        );
        m.select(Some("a_1".into()));
        _ = m.fetches();
        // Another conversation's are none of the shown chat's business.
        m.take(&json!({"t": "core.filled", "conversation": "c_2"}));
        assert!(!m.fetches().iter().any(|f| f["what"] == "messages"));
        m.take(&json!({"t": "core.filled", "conversation": "c_1"}));
        let asked = m.fetches();
        assert!(asked
            .iter()
            .any(|f| f["id"] == "app.messages:c_1" && f["conversation"] == "c_1"));
    }

    #[test]
    fn the_plus_menu_has_its_groups_and_search_finds_every_row() {
        let mut m = Model::new();
        m.selected = Some("a1".into());
        let skill = |name: &str, about: &str| Skill {
            name: name.into(),
            description: about.into(),
            body: String::new(),
        };
        m.skills = vec![
            skill("release-notes", "When a version ships"),
            skill("review", "Before a pull request merges"),
        ];
        let routine = |id: &str, name: &str, agent: &str| Routine {
            id: id.into(),
            name: name.into(),
            agent: agent.into(),
            ..Routine::default()
        };
        m.routines = vec![
            routine("r1", "Morning news", "a2"),
            routine("r2", "Review inbox", "a1"),
        ];
        let file = |name: &str| RecentFile {
            file: FileRef {
                file: format!("sha-{name}"),
                name: name.into(),
                mime: "text/plain".into(),
                size: 3,
                width: 0,
                height: 0,
                picture: None,
                picture_dark: None,
            },
            at: 1,
        };
        m.recent_files = vec![file("notes.md"), file("preview.png")];
        // Shut, it's two groups, Paste image only when there's a picture to paste.
        assert_eq!(
            m.plus_groups("", false),
            vec![
                vec![
                    PlusRow::Attach,
                    PlusRow::Open(PlusSub::Recent),
                    PlusRow::Emoji
                ],
                vec![
                    PlusRow::Open(PlusSub::Skills),
                    PlusRow::Open(PlusSub::Routines),
                    PlusRow::Spools
                ],
            ]
        );
        assert!(m.plus_groups("", true)[0].contains(&PlusRow::PasteImage));
        // Spools is found by its name, or what it's for.
        assert_eq!(m.plus_groups("spo", false), vec![vec![PlusRow::Spools]]);
        assert_eq!(m.plus_groups("mcp", false), vec![vec![PlusRow::Spools]]);
        // Typed, each group's rows that match: names that start with it first, then a
        // skill's when-to-use, and this agent's routines before another's.
        let found = m.plus_groups("rev", false);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], vec![PlusRow::File(file("preview.png"))]);
        assert_eq!(
            found[1],
            vec![
                PlusRow::Skill(m.skills[1].clone()),
                PlusRow::Routine(Box::new(m.routines[1].clone()))
            ]
        );
        let by_use = m.plus_groups("ships", false);
        assert_eq!(by_use, vec![vec![PlusRow::Skill(m.skills[0].clone())]]);
        assert_eq!(m.plus_groups("attach", false), vec![vec![PlusRow::Attach]]);
        assert!(m.plus_groups("nothing like it", true).is_empty());
        // The lists beside it end in their settings page; recent files has none.
        let routines = m.plus_sub(PlusSub::Routines);
        assert_eq!(
            routines[0],
            PlusRow::Routine(Box::new(m.routines[1].clone()))
        );
        assert_eq!(routines.last(), Some(&PlusRow::Manage(PlusSub::Routines)));
        assert_eq!(m.plus_sub(PlusSub::Recent).len(), 2);
        m.skills.clear();
        assert_eq!(
            m.plus_sub(PlusSub::Skills),
            vec![PlusRow::Manage(PlusSub::Skills)]
        );
        // Many, they're all there to scroll and find.
        m.skills = (0..40).map(|n| skill(&format!("skill-{n}"), "x")).collect();
        assert_eq!(m.plus_sub(PlusSub::Skills).len(), 41);
        assert_eq!(m.plus_groups("skill-39", false)[0].len(), 1);
    }

    #[test]
    fn a_recent_file_goes_with_the_message_without_going_up_again() {
        let mut m = Model::new();
        let f = FileRef {
            file: "abc".into(),
            name: "notes.md".into(),
            mime: "text/markdown".into(),
            size: 9,
            width: 0,
            height: 0,
            picture: None,
            picture_dark: None,
        };
        assert!(m.attach_sent(&f));
        assert!(!m.attach_sent(&f));
        assert_eq!(m.attachments.len(), 1);
        assert!(!m.uploading());
        assert_eq!(skill_mention("review").0, "loom:skill/review");
    }

    #[test]
    fn a_file_a_reply_names_is_a_chip_that_opens_it() {
        let mut m = Model::new();
        let reply = m.message_of(
            &json!({"id": "msg_1", "role": "agent", "agent": "a_1", "blocks": [],
            "mentions": [{"path": "notes/hours.md", "name": "hours.md", "size": 7}]}),
        );
        assert_eq!(reply.mentions.len(), 1);
        let chip = reply.mentions[0].clone();
        assert_eq!((chip.agent.as_str(), chip.kind().as_str()), ("a_1", "MD"));
        let asked = m.open_mention(&chip);
        assert_eq!(asked["name"], "agent.file");
        assert_eq!(asked["args"]["path"], "notes/hours.md");
        // Kept as the person's file, it's fetched to be opened.
        m.result(&json!({"t": "result", "id": asked["id"], "ok": true, "value": {"file": {"kind": "file", "file": "ab12", "name": "hours.md", "mime": "text/markdown", "size": 7}}}));
        assert_eq!(m.to_send.len(), 1);
        assert_eq!(m.to_send[0]["t"], "file.get");
        assert_eq!(m.to_send[0]["file"], "ab12");
    }

    #[test]
    fn a_side_question_is_answered_beside_the_chat_and_not_in_it() {
        let mut m = Model::new();
        m.conversations = vec![
            Conversation {
                id: "c_side".into(),
                agent: "a_1".into(),
                task: None,
                side: true,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
            Conversation {
                id: "c_chat".into(),
                agent: "a_1".into(),
                task: None,
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
        ];
        m.select(Some("a_1".into()));
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_chat"),
            "the side questions' conversation isn't the chat"
        );
        let f = m
            .ask_aside("what was the word?")
            .expect("a question for the chat");
        assert_eq!(f["name"], "chat.ask");
        assert_eq!(f["args"]["conversation"], "c_chat");
        let id = f["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": true, "value": {"reply": "teapot"}}));
        assert_eq!(m.asides[0].answer.as_deref(), Some("teapot"));
        m.synced = true;
        m.take(&json!({"t": "event", "kind": "message.created", "conversation": "c_side", "message": {"id": "msg_9", "conversation": "c_side", "role": "agent", "agent": "a_1"}}));
        assert!(
            !m.unread.contains("a_1"),
            "its answer doesn't mark the agent unread"
        );
    }

    #[test]
    fn scripts_are_turned_on_with_a_token_shown_once() {
        let mut m = Model::new();
        let f = m.load_scripts();
        assert_eq!(f["name"], "scripts.get");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": false, "since": null, "port": 8790}}));
        assert_eq!(m.scripts, Some((false, 8790)));
        let f = m.set_scripts(true);
        assert_eq!(f["name"], "scripts.on");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"token": "loom-script-ab", "port": 8790}}));
        assert_eq!(m.scripts, Some((true, 8790)));
        assert_eq!(m.script_token.as_deref(), Some("loom-script-ab"));
        // Coming back to the page, it's on, and the token isn't shown again.
        let f = m.load_scripts();
        assert!(m.script_token.is_none());
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": true, "since": 1, "port": 8790}}));
        assert_eq!(m.scripts, Some((true, 8790)));
        let f = m.set_scripts(false);
        assert_eq!(f["name"], "scripts.off");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {}}));
        assert_eq!(m.scripts, Some((false, 0)));
    }

    #[test]
    fn a_status_token_is_made_apart_from_scripts_and_shown_once() {
        let mut m = Model::new();
        let f = m.load_scripts();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": false, "since": null, "port": 8790, "status_since": null}}));
        assert_eq!(m.status_token, Some(false));
        let f = m.set_status_token(true);
        assert_eq!(f["name"], "scripts.status_on");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"token": "loom-status-ab", "port": 8790}}));
        assert_eq!(m.status_token, Some(true));
        assert_eq!(m.new_status_token.as_deref(), Some("loom-status-ab"));
        assert_eq!(m.scripts, Some((false, 8790)), "scripts stay off");
        // Coming back to the page, there's one, and it isn't shown again.
        let f = m.load_scripts();
        assert!(m.new_status_token.is_none());
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": false, "since": null, "port": 8790, "status_since": 5}}));
        assert_eq!(m.status_token, Some(true));
        let f = m.set_status_token(false);
        assert_eq!(f["name"], "scripts.status_off");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {}}));
        assert_eq!(m.status_token, Some(false));
        assert!(m.new_status_token.is_none());
    }

    #[test]
    fn a_status_token_an_agent_saved_says_where_and_who_asked() {
        let mut m = Model::new();
        let f = m.load_scripts();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": false, "since": null, "port": 8790, "status_since": 5, "status_path": "/srv/dash/token", "status_by": "Ada"}}));
        assert_eq!(m.status_token, Some(true));
        assert_eq!(
            m.status_saved,
            Some(("/srv/dash/token".to_string(), "Ada".to_string()))
        );
        assert!(m.new_status_token.is_none());
        // A new one made in the app was saved nowhere.
        let f = m.set_status_token(true);
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"token": "loom-status-cd", "port": 8790}}));
        assert!(m.status_saved.is_none());
        let f = m.load_scripts();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"on": false, "since": null, "port": 8790, "status_since": 6, "status_path": "", "status_by": ""}}));
        assert!(m.status_saved.is_none());
    }

    #[test]
    fn tables_are_listed_opened_and_reloaded_when_they_change() {
        let mut m = Model::new();
        m.tables_open = true;
        let asked = m.open_table(None);
        assert_eq!(asked.len(), 1, "just the list, with no table open");
        m.take(&json!({"t": "result", "id": asked[0]["id"], "ok": true, "value": {"tables": [{"name": "reading-list", "description": "Books", "owner": "a_1", "rows": 2}]}}));
        assert_eq!(m.tables[0].name, "reading-list");
        let asked = m.open_table(Some("reading-list".into()));
        assert_eq!(asked[1]["name"], "table.rows");
        assert_eq!(asked[1]["args"]["desc"], true);
        m.take(&json!({"t": "result", "id": asked[1]["id"], "ok": true, "value": {"owner": "a_1", "more": false, "rows": [
            {"id": 2, "by": "a_2", "untrusted": true, "data": {"title": "Emma"}},
            {"id": 1, "by": "a_1", "data": {"title": "Dune"}}
        ]}}));
        assert_eq!(m.table_rows.len(), 2);
        assert!(m.table_rows[0].untrusted && !m.table_rows[1].untrusted);
        assert_eq!(m.table_rows[1].data, "title: Dune");
        // A change reloads it, and dropping it closes it.
        m.take(
            &json!({"t": "event", "kind": "table.changed", "table": "reading-list", "by": "a_2"}),
        );
        let again = m.fetches();
        assert!(again.iter().any(|f| f["name"] == "table.rows"));
        m.take(&json!({"t": "event", "kind": "table.changed", "table": "reading-list", "by": "d_1", "dropped": true}));
        assert!(m.table_open.is_none() && m.table_rows.is_empty());
        assert_eq!(m.drop_table("x")["name"], "table.drop");
    }

    #[test]
    fn a_page_is_sized_by_what_it_said_or_its_picture() {
        let page = FileRef::of(&json!({
            "file": "ab12", "name": "Sales this week.html", "mime": "text/html", "size": 90,
            "picture": {"file": "p1", "width": 720, "height": 400},
            "picture_dark": {"file": "p2", "width": 720, "height": 400},
        }));
        assert!(page.page() && !page.image());
        assert_eq!(page.title(), "Sales this week");
        assert_eq!(page.page_picture(true).map(|p| p.file.as_str()), Some("p2"));
        assert_eq!(
            page.page_picture(false).map(|p| p.file.as_str()),
            Some("p1")
        );
        // Laid out where the desktop usually draws it, its picture's size, or smaller in
        // a narrower place; and across a wider one.
        assert_eq!(page.page_size(720.0, None), (720.0, 400.0));
        assert_eq!(page.page_size(360.0, None), (360.0, 200.0));
        assert_eq!(page.page_size(900.0, None), (900.0, 400.0));
        // Once it has run at the place's width, as big as it said, all of a tall one
        // too: it never scrolls inside (LOO-481).
        let said = |tall, laid, wide| Some(PageSize { tall, laid, wide });
        assert_eq!(
            page.page_size(740.0, said(512.4, 740.0, 740.0)),
            (740.0, 513.0)
        );
        assert_eq!(
            page.page_size(740.0, said(2000.0, 740.0, 740.0)),
            (740.0, 2000.0)
        );
        // A small chart is as wide as it is; at another width than it was laid out at,
        // its place is all of it until it says again.
        assert_eq!(
            page.page_size(740.0, said(120.0, 740.0, 240.5)),
            (241.0, 120.0)
        );
        assert_eq!(
            page.page_size(600.0, said(120.0, 740.0, 240.0)),
            (600.0, 120.0)
        );
        // A small chart's picture: as wide as the chart, from a page laid out at 682.
        let chart = FileRef::of(&json!({"file": "c", "mime": "text/html",
            "picture": {"file": "p", "width": 240, "height": 120, "page_width": 682}}));
        assert_eq!(chart.page_size(682.0, None), (240.0, 120.0));
        assert_eq!(chart.page_size(341.0, None), (120.0, 60.0));
        // With no picture and no word from it yet, a pixel, until it says its size.
        let bare = FileRef::of(&json!({"file": "cd34", "name": "x.html", "mime": "text/html"}));
        assert!(bare.picture.is_none() && bare.page_picture(false).is_none());
        assert_eq!(bare.page_size(740.0, None), (740.0, PAGE_UNKNOWN));
        // A picture missing its size isn't one.
        let odd = FileRef::of(
            &json!({"file": "x", "mime": "text/html", "picture": {"file": "p", "width": 0, "height": 10}}),
        );
        assert!(odd.picture.is_none());
    }

    #[test]
    fn html_a_person_typed_shows_as_they_typed_it() {
        assert_eq!(
            literal_html("<style>body{}</style><h1>Hi</h1>"),
            r"\<style>body{}\</style>\<h1>Hi\</h1>"
        );
        assert_eq!(
            literal_html("a `<b>` and ``x ` <i>`` c <d>"),
            r"a `<b>` and ``x ` <i>`` c \<d>",
            "code spans keep theirs"
        );
        assert_eq!(
            literal_html("see\n```html\n<p>hi</p>\n```\n<p>"),
            "see\n```html\n<p>hi</p>\n```\n\\<p>",
            "so does a fenced block, up to its end"
        );
        assert_eq!(literal_html(r"\<b> 1 < 2 ✓"), r"\<b> 1 \< 2 ✓");
        assert_eq!(literal_html("an open `tick <b>"), r"an open `tick \<b>");
    }

    #[test]
    fn a_routine_schedule_reads_and_saves_in_every_form() {
        let days = Schedule::of(&json!({"times": ["08:00", "17:00"], "days": ["mon", "fri"]}));
        assert_eq!(
            (days.repeat.as_str(), days.days, days.times.len()),
            ("days", 0b1_0001, 2)
        );
        assert_eq!(
            days.to_json(),
            json!({"times": ["08:00", "17:00"], "days": ["mon", "fri"]})
        );
        // As routines had them first: one time, every day or Monday to Friday.
        let weekdays = Schedule::of(&json!({"weekdays": "09:30"}));
        assert_eq!(
            weekdays.to_json(),
            json!({"times": ["09:30"], "days": ["mon", "tue", "wed", "thu", "fri"]})
        );
        assert_eq!(
            Schedule::of(&json!({"daily": "07:00"})).to_json(),
            json!({"times": ["07:00"]})
        );
        let window = json!({"every": 120, "from": "08:00", "to": "20:00", "days": ["sat", "sun"]});
        assert_eq!(Schedule::of(&window).to_json(), window);
        assert!(Schedule::of(&window).frequent());
        // Every N minutes from when it was made stays so.
        assert_eq!(
            Schedule::of(&json!({"every": 30})).to_json(),
            json!({"every": 30})
        );
        // None at all: it only runs by webhook.
        assert_eq!(Schedule::of(&Value::Null).repeat, "");
        assert_eq!(Schedule::of(&Value::Null).to_json(), Value::Null);
        assert_eq!(clock_of("8"), Some("08:00".into()));
        assert_eq!(clock_of("8:05"), Some("08:05".into()));
        assert_eq!(clock_of(" 1730 "), Some("17:30".into()));
        assert_eq!(clock_of("24:00"), None);
        assert_eq!(clock_of("8:5"), None);
        assert_eq!(clock_of("noon"), None);
    }

    #[test]
    fn a_routine_run_says_how_it_went_and_how_long_it_took() {
        let run = |v: Value| RoutineRun::of(&v);
        let posted = run(
            json!({"run": "r1", "at": 1000, "started": 2000, "ended": 127000, "status": "done", "said": "x", "posted": ["\n Rain at 3.\nTake a coat."]}),
        );
        assert_eq!(
            (posted.mark(), posted.pill(), posted.line(), posted.took()),
            (
                RunMark::Posted,
                "Posted",
                "Rain at 3.".into(),
                "2 min 5 s".into()
            )
        );
        let failed = run(
            json!({"run": "r2", "at": 1000, "ended": 9000, "status": "failed", "error": "The shop was down.", "hint": "Run it again.", "said": "Trying"}),
        );
        assert_eq!(
            (
                failed.mark(),
                failed.line(),
                failed.took(),
                failed.hint.as_str()
            ),
            (
                RunMark::Failed,
                "The shop was down.".into(),
                "8 s".into(),
                "Run it again."
            )
        );
        let skipped = run(
            json!({"run": "r3", "at": 1000, "ended": 1000, "status": "skipped", "error": "It was missed while the instance was off."}),
        );
        assert_eq!(
            (skipped.mark(), skipped.took()),
            (RunMark::Skipped, String::new())
        );
        let going = run(json!({"run": "r4", "at": 1000, "status": "running"}));
        assert_eq!(
            (going.mark(), going.took()),
            (RunMark::Going, String::new())
        );
        // A gate that found nothing new: quiet, and it says so.
        let gated =
            run(json!({"run": "r5", "at": 1000, "ended": 1500, "status": "quiet", "woke": false}));
        assert_eq!(
            (gated.mark(), gated.pill(), gated.line()),
            (RunMark::Quiet, "Quiet", "Nothing new".into())
        );
        // One its agent was woken for, that posted nothing, says what it answered.
        let woken =
            run(json!({"run": "r6", "at": 1000, "status": "quiet", "said": "Still 1.21.4."}));
        assert_eq!(woken.line(), "Still 1.21.4.");
    }

    #[test]
    fn a_routines_gate_model_effort_and_cost_are_read_and_saved() {
        let r = Routine::of(&json!({
            "id": "rt_1", "name": "Watch PR", "agent": "a_1", "prompt": "Post what's new.",
            "gate": {"command": "gh pr view 8006 | ./changed.sh", "timeout": 90},
            "model": "haiku", "effort": "low",
            "cost": {"run": 1_350_000, "day": 5_400_000, "runs": 28, "quiet": 27, "wasted": true}
        }));
        assert_eq!(
            (
                r.gate.as_str(),
                r.gate_seconds,
                r.model.as_str(),
                r.effort.as_str()
            ),
            ("gh pr view 8006 | ./changed.sh", 90, "haiku", "low")
        );
        assert_eq!(
            r.cost.words(),
            "1.4M tokens a run · 5.4M a day · mostly quiet"
        );
        assert_eq!(r.cost.warning(), "5.4M tokens a day, mostly quiet");
        let plain = Routine::of(
            &json!({"id": "rt_2", "cost": {"run": 40_000, "day": 80_000, "runs": 2, "quiet": 0, "wasted": false}}),
        );
        // Its agent's settings panel says what they cost together, and names the one
        // that spends a lot for nothing (LOO-391).
        let mut panel = Model::new();
        let other = Routine::of(
            &json!({"id": "rt_4", "agent": "a_2", "cost": {"run": 9_000_000, "day": 9_000_000, "runs": 1, "quiet": 1, "wasted": true}}),
        );
        let theirs = Routine {
            agent: "a_1".into(),
            ..plain.clone()
        };
        panel.routines = vec![r.clone(), theirs, other];
        let (words, wasted) = panel.routines_cost("a_1");
        assert_eq!(words, "5.5M tokens a day");
        assert_eq!(wasted.len(), 1);
        assert_eq!(
            (wasted[0].0.id.as_str(), wasted[0].1.as_str()),
            ("rt_1", "5.4M tokens a day, mostly quiet")
        );
        assert_eq!(panel.routines_cost("a_3"), (String::new(), Vec::new()));
        assert_eq!(
            (
                plain.gate.as_str(),
                plain.cost.words(),
                plain.cost.warning()
            ),
            ("", "40k tokens a run · 80k a day".into(), String::new())
        );
        assert_eq!(Routine::of(&json!({"id": "rt_3"})).cost.words(), "");
        let asleep = RoutineCost {
            runs: 4,
            quiet: 4,
            ..RoutineCost::default()
        };
        assert_eq!(asleep.words(), "No tokens this week · mostly quiet");
        let mut m = Model::new();
        let form = RoutineForm {
            name: "Watch PR".into(),
            agent: "a_1".into(),
            prompt: "Post what's new.".into(),
            gate: " ./changed.sh ".into(),
            gate_seconds: 90,
            model: "haiku".into(),
            effort: "low".into(),
            ..RoutineForm::default()
        };
        let args = &m.save_routine(&form)["args"];
        assert_eq!(
            (&args["gate"], &args["model"], &args["effort"]),
            (
                &json!({"command": "./changed.sh", "timeout": 90}),
                &json!("haiku"),
                &json!("low")
            )
        );
        // No command takes the gate off; no seconds leaves them to the instance; no
        // model or effort is its agent's own.
        let off = RoutineForm {
            gate: " ".into(),
            model: String::new(),
            ..form.clone()
        };
        let args = &m.save_routine(&off)["args"];
        assert_eq!((&args["gate"], &args["model"]), (&Value::Null, &json!("")));
        let default_seconds = RoutineForm {
            gate_seconds: 0,
            ..form
        };
        assert_eq!(
            m.save_routine(&default_seconds)["args"]["gate"],
            json!({"command": "./changed.sh"})
        );
    }

    #[test]
    fn a_routines_script_is_saved_tested_and_keeps_state() {
        let r = Routine::of(&json!({
            "id": "rt_6", "name": "Label new mail", "agent": "a_1", "prompt": "",
            "gate": {"calx": "fn main() {}", "timeout": 60}, "script_only": true,
            "gate_may_said": "The gate may choose model: Haiku 5.5",
            "cost": {"run": 0, "day": 0, "runs": 10, "quiet": 10,
                     "saves": {"said": "100% of runs used no tokens"}}
        }));
        assert_eq!(
            (r.gate.as_str(), r.calx.as_str(), r.script_only),
            ("", "fn main() {}", true)
        );
        assert_eq!(r.gate_may_said, "The gate may choose model: Haiku 5.5");
        assert_eq!(
            r.cost.words(),
            "No tokens this week · mostly quiet · 100% of runs used no tokens"
        );
        // A Calx script is saved as one, with its seconds, and the routine runs it alone.
        let mut m = Model::new();
        let form = RoutineForm {
            id: "rt_6".into(),
            agent: "a_1".into(),
            calx: "fn main() {}".into(),
            gate_seconds: 60,
            script_only: true,
            ..RoutineForm::default()
        };
        let args = &m.save_routine(&form)["args"];
        assert_eq!(
            (&args["gate"], &args["script_only"]),
            (
                &json!({"calx": "fn main() {}", "timeout": 60}),
                &json!(true)
            )
        );
        // Run test sends the script as the form has it; the answer to the last one asked
        // shows, and a refusal says why.
        let f = m.test_routine(&form);
        assert_eq!(f["name"], "routine.test");
        assert_eq!(f["args"]["id"], "rt_6");
        assert_eq!(
            f["args"]["gate"],
            json!({"calx": "fn main() {}", "timeout": 60})
        );
        assert_eq!(
            m.routine_test.as_ref().map(RoutineTest::pill),
            Some("Running")
        );
        let id = s(&f, "id");
        m.result(
            &json!({"id": id, "value": {"status": "quiet", "printed": "{\"wake\": false}",
            "posted": ["3 labelled"], "wrote": ["set since"], "said": "3 labelled"}}),
        );
        let t = m.routine_test.clone().unwrap_or_default();
        assert_eq!((t.pill(), t.said.as_str()), ("Quiet", "3 labelled"));
        assert_eq!((t.posted.len(), t.wrote.len()), (1, 1));
        let again = m.test_routine(&form);
        m.result(&json!({"id": id, "value": {"status": "wake", "said": "late"}}));
        assert_eq!(
            m.routine_test.as_ref().map(RoutineTest::pill),
            Some("Running")
        );
        m.result(&json!({"id": s(&again, "id"), "error": {"code": "bad_request", "message": "No script."}}));
        let t = m.routine_test.clone().unwrap_or_default();
        assert_eq!((t.pill(), t.said.as_str()), ("Failed", "No script."));
        // Its state, by key; Forget takes a key away.
        let ask = m.load_routine_state("rt_6");
        m.result(&json!({"id": s(&ask, "id"), "value": {"state": {"since": "17", "count": "4"}}}));
        assert_eq!(
            m.routine_state,
            vec![
                ("count".to_string(), "4".to_string()),
                ("since".to_string(), "17".to_string())
            ]
        );
        let forget = m.forget_routine_state("rt_6", "since");
        assert_eq!(forget["args"]["set"], json!({"since": null}));
        // A run says what its gate chose and printed.
        let run = RoutineRun::of(
            &json!({"run": "rr_1", "status": "done", "printed": "{\"wake\": true}",
            "chosen": "Ran on Haiku 5.5, chosen by the gate"}),
        );
        assert_eq!(run.chosen, "Ran on Haiku 5.5, chosen by the gate");
        assert_eq!(run.printed, "{\"wake\": true}");
    }

    #[test]
    fn a_ready_made_gate_is_read_saved_and_tested() {
        let r = Routine::of(&json!({
            "id": "rt_7", "name": "Sort the inbox", "agent": "a_1", "prompt": "Sort it.",
            "gate": {"kind": "mail", "server": "composio", "mailbox": "gmail",
                     "query": "is:unread in:inbox", "wake": "new", "timeout": 60},
            "estimate": {"checks": 72, "gated": true, "when": "Every 15 min",
                         "hours": "06:00–00:00, every day",
                         "gate": "Wakes Assistant only for new mail",
                         "detail": "Gmail · is:unread in:inbox",
                         "said": "72 checks a day, no tokens · Assistant runs only for new mail",
                         "warn": false},
            "cost": {"runs": 71, "quiet": 68,
                     "history": "Last 7 days, a day: 71 checks · 68 quiet · 3 woke Assistant · 38k tokens"}
        }));
        let ready = r.ready.clone().expect("a ready-made gate");
        assert_eq!(
            (
                ready.kind.as_str(),
                ready.server.as_str(),
                ready.query.as_str()
            ),
            ("mail", "composio", "is:unread in:inbox")
        );
        assert_eq!(
            (r.gate.as_str(), r.calx.as_str(), r.gate_seconds),
            ("", "", 60)
        );
        assert_eq!(r.estimate.checks, 72);
        assert!(r.estimate.gated && !r.estimate.warn);
        assert_eq!(
            r.cost.history,
            "Last 7 days, a day: 71 checks · 68 quiet · 3 woke Assistant · 38k tokens"
        );
        // Saved and tested as the form has it, in place of a command.
        let mut m = Model::new();
        let form = RoutineForm {
            id: "rt_7".into(),
            agent: "a_1".into(),
            gate: "ignored".into(),
            gate_seconds: 60,
            ready: Some(ready),
            ..RoutineForm::default()
        };
        let gate = json!({"kind": "mail", "server": "composio", "mailbox": "gmail",
                          "query": "is:unread in:inbox", "wake": "new", "timeout": 60});
        assert_eq!(m.save_routine(&form)["args"]["gate"], gate);
        assert_eq!(m.test_routine(&form)["args"]["gate"], gate);
        // A routine with a command has none.
        assert_eq!(
            Routine::of(&json!({"id": "rt_8", "gate": {"command": "true"}})).ready,
            None
        );
    }

    #[test]
    fn the_routine_form_asks_when_it_runs_and_the_week_follows_the_routines() {
        let mut m = Model::new();
        let schedule = json!({"times": ["08:00"]});
        let ask = m
            .ask_schedule_next(&schedule, &Value::Null, "a_1", false)
            .expect("asks");
        assert_eq!(ask["name"], "routine.next");
        assert_eq!(
            ask["args"],
            json!({"schedule": schedule, "gate": null, "agent": "a_1", "script_only": false})
        );
        assert!(
            m.ask_schedule_next(&schedule, &Value::Null, "a_1", false)
                .is_none(),
            "the same schedule isn't asked about twice"
        );
        let later = m
            .ask_schedule_next(&json!({"times": ["09:00"]}), &Value::Null, "a_1", false)
            .expect("a change asks again");
        // The answer to the first ask comes late, and is dropped.
        m.take(&json!({"t": "result", "id": ask["id"], "ok": true, "value": {"next": [1, 2, 3]}}));
        assert!(m.schedule_next.is_empty());
        m.take(
            &json!({"t": "result", "id": later["id"], "ok": true, "value": {"next": [4, 5, 6],
                    "estimate": {"checks": 1, "gated": false, "when": "08:00", "said": "1 turns a day"}}}),
        );
        assert_eq!(m.schedule_next, vec![4, 5, 6]);
        assert_eq!(m.schedule_estimate.said, "1 turns a day");
        // A gate picked asks what it would cost then, and the times stay meanwhile.
        let gate = json!({"kind": "mail", "server": "composio", "mailbox": "gmail", "wake": "new"});
        let gated = m
            .ask_schedule_next(&json!({"times": ["09:00"]}), &gate, "a_1", false)
            .expect("a gate asks again");
        assert_eq!(gated["args"]["gate"], gate);
        assert_eq!(m.schedule_next, vec![4, 5, 6]);
        let week = m.load_routine_week(100, 200);
        assert_eq!(week["args"], json!({"from": 100, "to": 200}));
        m.take(&json!({"t": "result", "id": week["id"], "ok": true, "value": {"routines": [{"id": "rt_1", "times": [120, 150], "more": false}]}}));
        assert_eq!(m.routine_week, vec![("rt_1".to_string(), vec![120, 150])]);
        // A routine changed: the week is asked for again.
        m.take(
            &json!({"t": "event", "kind": "routine.updated", "seq": 1, "routine": {"id": "rt_1"}}),
        );
        let again = m.fetches();
        assert!(again.iter().any(|f| f["name"] == "routine.calendar"));
    }

    #[test]
    fn a_routine_flow_is_saved_shown_while_it_runs_and_stopped() {
        let mut m = Model::new();
        let chain = vec![
            FlowStep {
                name: "1".into(),
                agent: "a_2".into(),
                prompt: "Sum it up".into(),
                after: vec!["routine".into()],
            },
            FlowStep {
                name: "2".into(),
                agent: "a_3".into(),
                prompt: "Post it".into(),
                after: vec!["1".into()],
            },
        ];
        assert!(flow_is_chain(&chain));
        let mut side_by_side = chain.clone();
        side_by_side[1].after = vec!["routine".into(), "1".into()];
        assert!(!flow_is_chain(&side_by_side));
        let form = RoutineForm {
            name: "Morning".into(),
            agent: "a_1".into(),
            prompt: "news".into(),
            schedule: json!({"every": 30}),
            flow: Some(chain),
            ..RoutineForm::default()
        };
        let f = m.save_routine(&form);
        assert_eq!(f["args"]["flow"][1]["after"], json!(["1"]));
        assert_eq!(f["args"]["schedule"], json!({"every": 30}));
        let kept = RoutineForm { flow: None, ..form };
        assert!(
            m.save_routine(&kept)["args"].get("flow").is_none(),
            "no flow leaves it as it is"
        );
        let status = |finished: bool| json!({"t": "event", "kind": "flow.updated", "flow": {"id": "fl_1", "routine": "rt_1", "stopped": false, "finished": finished, "steps": [{"name": "routine", "agent": "a_1", "status": "done"}, {"name": "1", "agent": "a_2", "status": "running"}]}});
        m.take(&status(false));
        m.take(&status(false));
        assert_eq!(m.flows.len(), 1, "a flow is listed once while it runs");
        assert_eq!(
            m.flows[0].steps[1],
            ("1".into(), "a_2".into(), "running".into())
        );
        let stop = m.stop_flow("rt_1");
        assert_eq!(stop["name"], "routine.stop");
        assert_eq!(stop["args"]["id"], "rt_1");
        m.take(&status(true));
        assert!(m.flows.is_empty(), "a finished flow goes");
    }

    #[test]
    fn the_people_page_reads_the_people_log_and_reads_it_again_when_it_grows() {
        let mut m = Model::new();
        m.people_open = true;
        let frames = m.load_people();
        assert_eq!(frames[2]["name"], "people.log");
        let id = frames[2]["id"].as_str().unwrap().to_string();
        m.take(
            &json!({"t": "result", "id": id, "ok": true, "value": {"entries": [
                {"id": 2, "kind": "role", "text": "Made ann an admin", "by": "elliot", "at": 5},
                {"id": 1, "kind": "joined", "text": "ann joined as a member", "by": "ann", "at": 4},
            ]}}),
        );
        assert_eq!(m.people_log.len(), 2);
        assert_eq!(m.people_log[0].text, "Made ann an admin");
        assert!(
            m.people.is_empty(),
            "the log's answer isn't taken for user.list's"
        );
        m.take(&json!({"t": "event", "kind": "people.logged", "entry": {"kind": "invited", "text": "Took back an invite", "by": "elliot", "at": 6}}));
        assert!(
            m.fetches().iter().any(|f| f["name"] == "people.log"),
            "a new entry reads the log again"
        );
    }

    #[test]
    fn a_branch_opens_once_made_and_is_listed_under_its_message() {
        let chat = Conversation {
            id: "c_chat".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        };
        let mut m = Model::new();
        m.conversations = vec![chat.clone()];
        m.select(Some("a_1".into()));
        let f = m.branch("msg_3");
        assert_eq!(f["name"], "conversation.branch");
        let id = f["id"].as_str().unwrap().to_string();
        m.take(
            &json!({"t": "result", "id": id, "ok": true, "value": {"conversation": "c_branch"}}),
        );
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_branch"),
            "the branch shows before the list has it"
        );
        assert!(m.branch_open().is_none());
        m.conversations.push(Conversation {
            id: "c_branch".into(),
            branch_of: Some("c_chat".into()),
            branch_at: Some("msg_3".into()),
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: "Socks, again".into(),
            ..chat
        });
        assert_eq!(m.branch_open().unwrap().title, "Socks, again");
        assert_eq!(m.send("hi").unwrap()["conversation"], "c_branch");
        m.show_branch(None);
        assert_eq!(m.conversation().as_deref(), Some("c_chat"));
        let under = m.branches();
        assert_eq!(
            under.get("msg_3"),
            Some(&vec![("c_branch".to_string(), "Socks, again".to_string())])
        );
        // Another agent closes it.
        m.show_branch(Some("c_branch".into()));
        m.select(Some("a_2".into()));
        assert!(m.open_branch.is_none());
    }

    #[test]
    fn a_server_says_where_it_is_and_an_offered_one_is_kept_for_this_device() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.conn", "state": "live", "server": "https://loom.example.com"}));
        assert_eq!(m.server.as_deref(), Some("https://loom.example.com"));
        // The core says which offers are this device's; the event alone adds nothing.
        m.take(&json!({"t": "event", "kind": "server.offered", "address": "https://two.example.com", "by": "d_1"}));
        assert!(m.offered.is_empty(), "the core decides, not the event");
        m.take(&json!({"t": "core.offer", "address": "https://two.example.com"}));
        assert_eq!(
            m.offered,
            vec![Offer {
                address: "https://two.example.com".into(),
                ..Offer::default()
            }]
        );
    }

    #[test]
    fn one_yes_to_a_server_with_a_link_code_signs_in_there() {
        // The yes card: the agent's add_server asks, as one of loom's own tools.
        let mut here = Model::new();
        here.take(&json!({"t": "event", "kind": "approval.needed", "call": "tc_1", "run": "run_1", "title": "Add the server https://two.example.com to your app, and sign in there", "can_always": false}));
        // The person's yes there is the only one: the core of the device that gave it
        // says core.offer with the code.
        here.take(&json!({"t": "core.offer", "address": "https://two.example.com", "code": "loom-link-3f2a", "username": "elliot"}));
        let offer = here.offered.pop().expect("an offer for this device");
        assert_eq!(offer.code, "loom-link-3f2a");
        // The new server's own model signs in with it, as the person, with nothing typed.
        let mut there = Model::new();
        let frame = there.link_offered(&offer);
        assert_eq!(frame["t"], "link");
        assert_eq!(frame["server"], "https://two.example.com");
        assert_eq!(frame["code"], "loom-link-3f2a");
        assert_eq!(frame["username"], "elliot");
        assert!(frame.get("password").is_none());
        assert!(
            there.logging_in,
            "the add-a-server popup says it's signing in"
        );
        // A code that didn't work leaves the form, with why, to sign in by hand.
        there.take(&json!({"t": "core.login", "error": {"code": "expired", "message": "That code has expired. Ask for a new one."}}));
        assert!(!there.logging_in);
        assert_eq!(
            there.login_error.as_deref(),
            Some("That code has expired. Ask for a new one.")
        );
        // With no username, the server names the owner itself.
        let bare = there.link_offered(&Offer {
            address: "https://three.example.com".into(),
            code: "loom-link-9b".into(),
            username: String::new(),
        });
        assert!(bare.get("username").is_none());
    }

    #[test]
    fn a_task_has_its_own_conversation_beside_the_chat() {
        let mut m = Model::new();
        m.conversations = vec![
            Conversation {
                id: "c_task".into(),
                agent: "a_1".into(),
                task: Some("task_1".into()),
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
            Conversation {
                id: "c_chat".into(),
                agent: "a_1".into(),
                task: None,
                side: false,
                branch_of: None,
                branch_at: None,
                routine: None,
                program: None,
                asked_by: None,
                main: false,
                made_by: None,
                model_now: None,
                title: String::new(),
            },
        ];
        m.select(Some("a_1".into()));
        // The newest conversation is the task's, but the chat is the chat.
        assert_eq!(m.conversation().as_deref(), Some("c_chat"));
        m.take(&json!({"t": "event", "kind": "task.updated", "task": {"id": "task_1", "agent": "a_1", "conversation": "c_task", "title": "Count", "status": "running"}}));
        assert_eq!(m.tasks.len(), 1);
        m.show_task(Some("task_1".into()));
        assert_eq!(m.conversation().as_deref(), Some("c_task"));
        let sent = m.send("more socks").unwrap();
        assert_eq!(
            sent["conversation"], "c_task",
            "a message goes into the task"
        );
        m.take(&json!({"t": "event", "kind": "task.updated", "task": {"id": "task_1", "agent": "a_1", "conversation": "c_task", "title": "Count", "status": "failed", "error": "no socks"}}));
        assert_eq!(m.tasks.len(), 1, "an update replaces the task");
        assert_eq!(m.tasks[0].error, "no socks");
        // Another agent closes it, and the chat's send goes to the chat.
        m.select(Some("a_2".into()));
        assert!(m.task_open().is_none());
        m.select(Some("a_1".into()));
        assert_eq!(m.conversation().as_deref(), Some("c_chat"));
        assert_eq!(m.send("hi").unwrap()["conversation"], "c_chat");
    }

    #[test]
    fn the_queue_is_heard_asked_and_reordered() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        // Opening the chat asks for its queue.
        let asked = m.fetches();
        assert!(asked
            .iter()
            .any(|f| f["name"] == "queue.list" && f["args"]["conversation"] == "c_1"));
        m.take(&json!({"t": "result", "id": "app.queue:c_1", "value": {"queue": [{"id": "q_1", "text": "first"}]}}));
        assert_eq!(m.queue().len(), 1);
        m.take(
            &json!({"t": "event", "kind": "queue.changed", "conversation": "c_1", "queue": [
                {"id": "q_1", "text": "first"},
                {"id": "q_2", "text": "", "files": ["f_1", "f_2"], "steered": true},
            ]}),
        );
        let q = m.queue();
        assert_eq!(q[1].files, 2);
        assert!(q[1].steered);
        assert!(m.queue_up("q_1").is_none(), "the first can't go higher");
        let up = m.queue_up("q_2").unwrap();
        assert_eq!(up["name"], "queue.order");
        assert_eq!(up["args"]["ids"], json!(["q_2", "q_1"]));
        let edit = m.queue_cmd("queue.edit", "q_1", Some("changed"));
        assert_eq!(edit["args"], json!({"id": "q_1", "text": "changed"}));
        // Another conversation's queue isn't this chat's.
        m.take(&json!({"t": "event", "kind": "queue.changed", "conversation": "c_9", "queue": []}));
        assert_eq!(m.queue().len(), 2);
    }

    #[test]
    fn a_leads_workers_show_in_its_chat_with_peek_and_stop() {
        let mut m = Model::new();
        m.conversations = vec![Conversation {
            id: "c_1".into(),
            agent: "a_1".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        }];
        m.select(Some("a_1".into()));
        // Opening the chat asks for its agent's workers.
        let asked = m.fetches();
        assert!(asked
            .iter()
            .any(|f| f["name"] == "worker.list" && f["args"]["agent"] == "a_1"));
        m.take(&json!({"t": "result", "id": "app.workers:a_1", "value": {"workers": [
            {"id": "w_1", "agent": "a_1", "job": "Compare the quotes", "state": "running", "ms": 1000, "at": 10, "place": {"kind": "folder", "path": "workers/w_1"}, "conversation": "c_2", "lead": "c_1"},
            {"id": "w_0", "agent": "a_1", "job": "Done before", "state": "done", "ms": 5000, "at": 5, "place": {"kind": "folder"}, "conversation": "c_3", "lead": "c_1"},
        ], "most": 3, "tokens_today": 41000, "budget": 1000000}}));
        let here = m.workers_here();
        assert_eq!(here.len(), 1, "only those at work show");
        assert_eq!(here[0].job, "Compare the quotes");
        assert_eq!(m.worker_rooms["a_1"].tokens_today, 41000);
        // One more starts, on the computer; another chat's worker isn't this one's.
        m.take(&json!({"t": "event", "kind": "worker.updated", "worker": {"id": "w_2", "agent": "a_1", "job": "Check the invoice", "state": "running", "ms": 0, "at": 20, "place": {"kind": "computer"}, "conversation": "c_4", "lead": "c_1"}}));
        m.take(&json!({"t": "event", "kind": "worker.updated", "worker": {"id": "w_9", "agent": "a_1", "job": "Elsewhere", "state": "running", "ms": 0, "at": 30, "place": {"kind": "folder"}, "conversation": "c_5", "lead": "c_8"}}));
        let here = m.workers_here();
        assert_eq!(
            here.iter().map(|w| w.id.as_str()).collect::<Vec<_>>(),
            ["w_1", "w_2"]
        );
        assert_eq!(here[1].place, "computer");
        // Peek asks for its steps, and shows them.
        m.toggle_peek("w_1");
        let asked = m.fetches();
        assert!(asked
            .iter()
            .any(|f| f["name"] == "worker.peek" && f["args"]["worker"] == "w_1"));
        m.take(&json!({"t": "result", "id": "app.peek", "value": {"worker": {"id": "w_1"}, "steps": ["Read quote-acme.pdf", "Writing comparison.ods"], "words": ""}}));
        assert_eq!(m.peek.as_ref().unwrap().steps.len(), 2);
        // A step it starts shows too.
        m.take(&json!({"t": "event", "kind": "tool.started", "run": "run_9", "call": "tc_1"}));
        assert!(m.fetches().iter().any(|f| f["name"] == "worker.peek"));
        // Stop and Stop everything.
        assert_eq!(m.stop_worker("w_1")["args"], json!({"worker": "w_1"}));
        assert_eq!(m.stop_workers("a_1")["args"], json!({"agent": "a_1"}));
        // Once it's stopped it goes, with its Peek, and its agent's tokens are asked again.
        m.take(&json!({"t": "event", "kind": "worker.updated", "worker": {"id": "w_1", "agent": "a_1", "job": "Compare the quotes", "state": "stopped", "ms": 3000, "at": 10, "place": {"kind": "folder"}, "conversation": "c_2", "lead": "c_1"}}));
        assert_eq!(m.workers_here().len(), 1);
        assert!(m.peek.is_none());
        assert!(m.fetches().iter().any(|f| f["name"] == "worker.list"));
        // A worker's question shows in its lead's chat, naming its job.
        m.take(&json!({"t": "result", "id": "app.list:approvals", "value": []}));
        m.approvals = vec![Approval {
            call: "tc_7".into(),
            run: "run_7".into(),
            requester: None,
            kind: "execute".into(),
            title: "Run rm".into(),
            shown: Shown::default(),
            can_always: false,
            risky: false,
            answered: None,
            secret: None,
            yes: None,
            no: None,
            worker: Some(("Check the invoice".into(), "c_1".into())),
        }];
        assert_eq!(m.shown_approvals().len(), 1);
    }

    #[test]
    fn a_views_tool_call_asks_in_its_chat_under_its_title() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "approvals", "items": [
            {"call": "tc_1", "run": "", "tool": "other", "title": "Use add on the MCP server remote",
             "view": {"message": "msg_1", "view": "sums", "title": "Sums", "conversation": "c_1", "agent": "a_1"}}
        ]}));
        assert_eq!(
            m.approvals[0].worker,
            Some(("Sums".to_string(), "c_1".to_string()))
        );
    }

    #[test]
    fn background_is_a_third_choice_with_its_limits() {
        let mut m = Model::new();
        m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {"busy": "background", "workers": 5, "worker_budget": 200000}}));
        assert_eq!(m.defaults.busy, "background");
        assert_eq!(
            (m.defaults.workers, m.defaults.worker_budget),
            (5, Budget::Tokens(200000))
        );
        m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {"worker_budget": "none"}}));
        assert_eq!(m.defaults.worker_budget, Budget::NoLimit);
        m.take(&json!({"t": "event", "kind": "defaults.updated", "defaults": {}}));
        assert_eq!(
            (m.defaults.workers, m.defaults.worker_budget),
            (WORKERS, Budget::NoLimit)
        );
    }

    #[test]
    fn workers_tokens_a_day_are_no_limit_or_a_number() {
        // No limit is its own value, apart from following the default and from 0.
        assert_eq!(Budget::of(&json!("none")), Some(Budget::NoLimit));
        assert_eq!(Budget::of(&json!(500000)), Some(Budget::Tokens(500000)));
        assert_eq!(Budget::of(&Value::Null), None);
        assert_eq!(Budget::NoLimit.json(), json!("none"));
        for b in [Budget::NoLimit, Budget::Tokens(0), Budget::Tokens(200_000)] {
            assert_eq!(Budget::from_key(&b.key()), Some(b));
        }
        assert_eq!(Budget::from_key("lots"), None);
        assert_eq!(Budget::Tokens(0).words(), "None");
        assert_eq!(Budget::NoLimit.words(), "No limit");
        assert_eq!(Budget::Tokens(500_000).words(), "500k");
        // Daily tokens says what was used today, with a limit or without.
        assert_eq!(used_today(120_000), "120k used today");
        assert_eq!(used_today(0), "0 used today");
        // An agent's own no limit goes as "none", and following the default as null.
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [{"id": "a_1", "name": "Moss", "worker_budget": "none"}]}));
        assert_eq!(
            m.agent("a_1").map(|a| a.worker_budget),
            Some(Some(Budget::NoLimit))
        );
        let f = m
            .set_worker_budget("a_1", Some(Budget::Tokens(500_000)))
            .unwrap();
        assert_eq!(f["args"]["worker_budget"], json!(500000));
        let f = m.set_worker_budget("a_1", Some(Budget::NoLimit)).unwrap();
        assert_eq!(f["args"]["worker_budget"], json!("none"));
        let f = m.set_worker_budget("a_1", None).unwrap();
        assert_eq!(f["args"]["worker_budget"], Value::Null);
        // worker.list's no limit.
        m.take(&json!({"t": "result", "id": "app.workers:a_1", "value": {"workers": [], "most": 3, "tokens_today": 120000, "budget": "none"}}));
        assert_eq!(m.worker_rooms["a_1"].budget, Budget::NoLimit);
    }

    #[test]
    fn phones_are_asked_turned_on_and_off() {
        let mut m = Model::new();
        let ask = m.set_phones(None);
        assert_eq!(ask["name"], "instance.phones");
        assert_eq!(ask["args"], json!({}));
        m.result(&json!({"t": "result", "id": ask["id"], "ok": true, "value": {"on": false}}));
        assert_eq!(m.phones, Some(false));
        let on = m.set_phones(Some(true));
        m.result(&json!({"t": "result", "id": on["id"], "ok": true, "value": {"on": true, "port": 47420, "key": "k"}}));
        assert_eq!(m.phones, Some(true));
        m.link = Some(("loom://link?c=1".into(), 0));
        let off = m.set_phones(Some(false));
        assert!(m.link.is_none());
        m.result(&json!({"t": "result", "id": off["id"], "ok": false, "error": {"code": "not_allowed", "message": "Only the owner"}}));
        assert_eq!(m.phones, Some(true));
        assert!(m.notices.last().unwrap().contains("Only the owner"));
    }

    #[test]
    fn a_device_asking_to_be_added_is_asked_here_until_it_is_answered() {
        let mut m = Model::new();
        let later = now_ms() + 60_000;
        let asked = |id: &str, expires: i64| json!({"t": "event", "kind": "link.asked", "ask": {"id": id, "name": "Elliot's MacBook", "kind": "macos", "check": "4821", "expires": expires}});
        m.take(&asked("la_1", later));
        m.take(&asked("la_1", later));
        m.take(&asked("la_old", 1));
        let open = m.open_asks();
        assert_eq!(open.len(), 1, "once each, and not one that ran out");
        assert_eq!(
            (open[0].name.as_str(), open[0].check.as_str()),
            ("Elliot's MacBook", "4821")
        );
        let yes = m.answer_ask("la_1", true);
        assert_eq!(yes["name"], "link.answer");
        assert_eq!(yes["args"], json!({"ask": "la_1", "allow": true}));
        assert!(m.open_asks().is_empty());
        // Another device answered.
        m.take(&asked("la_2", later));
        m.take(&json!({"t": "event", "kind": "link.answered", "ask": "la_2", "allow": false}));
        assert!(m.open_asks().is_empty());
    }

    #[test]
    fn a_pc_goes_by_a_name_its_person_knows() {
        assert_eq!(pc_name("DESKTOP-7QK3F2", "Trygve"), "Trygve's PC");
        assert_eq!(pc_name("LAPTOP-A1B2C3", "anna"), "anna's PC");
        assert_eq!(pc_name("IPOD_2GB", "Ellio"), "IPOD_2GB");
        assert_eq!(pc_name("DESKTOP-", "Ellio"), "DESKTOP-");
        assert_eq!(pc_name("", ""), "Desktop");
    }

    #[test]
    fn a_code_used_here_waits_with_its_check_until_the_other_device_answers() {
        let mut m = Model::new();
        let f = m.use_code(" K7QF-M2XD@loom.example.com ");
        assert_eq!(f["t"], "link");
        assert_eq!(f["qr"], "K7QF-M2XD@loom.example.com");
        assert!(m.logging_in);
        m.take(&json!({"t": "core.login", "id": "app.add", "waiting": true, "check": "0472", "expires": 9}));
        assert_eq!(m.adding, Some(("0472".into(), 9)));
        assert!(!m.logging_in);
        // The apps that can say yes are named: open loom there while none is connected,
        // and say yes there once one is.
        m.take(&json!({"t": "core.login", "id": "app.add", "waiting": true, "check": "0472", "expires": 9, "ask_on": [{"name": "Trygve's iPhone", "kind": "ios", "online": false}]}));
        assert_eq!(
            m.ask_on_words(),
            (
                "Open loom on ",
                vec!["Trygve's iPhone".to_string()],
                " and say yes if it shows the same four digits"
            )
        );
        m.take(&json!({"t": "core.login", "id": "app.add", "waiting": true, "check": "0472", "expires": 9, "ask_on": [{"name": "Trygve's iPhone", "online": false}, {"name": "Desk PC", "online": true}, {"name": "Old Mac", "online": false}]}));
        assert_eq!(
            m.ask_on_words(),
            (
                "Say yes in loom on ",
                vec!["Trygve's iPhone".to_string(), "Desk PC".to_string()],
                " if it shows the same four digits"
            )
        );
        m.take(&json!({"t": "core.login", "id": "app.add", "error": {"code": "refused", "message": "That was turned down on your other device."}}));
        assert!(m.adding.is_none());
        assert!(m.login_error.as_deref().unwrap().contains("turned down"));
        assert_eq!(m.login_failed.as_deref(), Some("refused"));
        m.take(&json!({"t": "core.login", "id": "app.add", "waiting": true, "check": "1111", "expires": 9}));
        assert_eq!(m.cancel_adding(), json!({"t": "link.cancel"}));
        assert!(m.adding.is_none());
    }

    #[test]
    fn the_devices_say_when_each_was_last_on_and_a_first_password_is_set() {
        let mut m = Model::new();
        let listed = m.list_devices();
        m.result(&json!({"t": "result", "id": listed["id"], "ok": true, "value": {"devices": [
            {"id": "d_1", "name": "Desk PC", "kind": "windows", "at": 1, "seen": 5, "online": true},
            {"id": "d_2", "name": "MacBook", "kind": "macos", "at": 2, "seen": 0, "online": false},
        ]}}));
        assert_eq!(m.devices.len(), 2);
        assert!(m.devices[0].online && m.devices[0].seen == 5);
        assert_eq!(m.devices[1].kind, "macos");
        m.take(&json!({"t": "welcome", "device": "d_1", "has_password": false}));
        assert_eq!(m.has_password, Some(false));
        let weak = m.set_password("short");
        m.result(&json!({"t": "result", "id": weak["id"], "ok": false, "error": {"code": "weak_password", "message": "A password needs at least 8 characters."}}));
        assert_eq!(
            m.password_error.as_deref(),
            Some("A password needs at least 8 characters.")
        );
        assert_eq!(m.has_password, Some(false));
        let set = m.set_password("a fine password");
        assert_eq!(set["args"], json!({"password": "a fine password"}));
        m.result(&json!({"t": "result", "id": set["id"], "ok": true, "value": {}}));
        assert_eq!(
            (m.has_password, m.password_error.clone()),
            (Some(true), None)
        );
        // Set on another device.
        m.has_password = Some(false);
        m.take(&json!({"t": "event", "kind": "account.updated", "has_password": true}));
        assert_eq!(m.has_password, Some(true));
    }

    #[test]
    fn people_and_invites_are_listed_and_an_invite_is_kept_to_pass_on() {
        let mut m = Model::new();
        let [people, invites, _log] = m.load_people().try_into().unwrap();
        assert_eq!(people["name"], "user.list");
        m.result(&json!({"t": "result", "id": people["id"], "ok": true, "value": {"users": [{"user": "u_1", "username": "elliot", "role": "owner"}, {"user": "u_2", "username": "ann", "role": "member"}]}}));
        m.result(&json!({"t": "result", "id": invites["id"], "ok": true, "value": {"invites": [{"invite": "inv_1", "role": "member", "uses": 2, "expires": 9}]}}));
        assert_eq!(m.people.len(), 2);
        assert_eq!(m.people[1].username, "ann");
        assert_eq!(m.invites[0].uses, 2);
        let made = m.create_invite("admin", 1);
        assert_eq!(made["args"], json!({"role": "admin", "uses": 1}));
        m.result(&json!({"t": "result", "id": made["id"], "ok": true, "value": {"invite": "inv_2", "code": "ab", "link": "https://loom.example.com/join/ab", "role": "admin", "uses": 1, "expires": 5}}));
        assert_eq!(
            m.invite_made,
            Some(("https://loom.example.com/join/ab".into(), "admin".into(), 5))
        );
        let reset = m.reset_password("u_2", "ann_b");
        assert_eq!(reset["name"], "password.reset");
        m.result(&json!({"t": "result", "id": reset["id"], "ok": true, "value": {"code": "cd", "link": "https://loom.example.com/reset/cd", "expires": 7}}));
        assert_eq!(
            m.reset_made,
            Some((
                "ann_b".into(),
                "https://loom.example.com/reset/cd".into(),
                7
            ))
        );
        // A member is told why there's nothing to see.
        let [people, _, _] = m.load_people().try_into().unwrap();
        m.result(&json!({"t": "result", "id": people["id"], "ok": false, "error": {"code": "not_allowed", "message": "Only the owner and admins"}}));
        assert!(m.people.is_empty());
        assert!(m
            .people_refused
            .as_deref()
            .unwrap()
            .contains("Only the owner"));
    }

    #[test]
    fn a_persons_computers_limit_is_read_and_stepped_from_0_to_8() {
        let mut m = Model::new();
        let [people, _invites, _log] = m.load_people().try_into().unwrap();
        m.result(&json!({"t": "result", "id": people["id"], "ok": true, "value": {"users": [
            {"user": "u_1", "username": "elliot", "role": "owner", "computers": 2, "computers_awake": 1},
            {"user": "u_2", "username": "ann", "role": "member"}]}}));
        assert_eq!(m.people[0].computers, Some(2));
        assert_eq!(m.people[0].computers_awake, 1);
        // Where computers don't run, there's no limit to show.
        assert_eq!(m.people[1].computers, None);
        let cmd = m.set_person_computers("u_1", 3).unwrap();
        assert_eq!(cmd["name"], "user.computers");
        assert_eq!(cmd["args"], json!({"user": "u_1", "most": 3}));
        assert_eq!(m.people[0].computers, Some(3));
        assert!(m.set_person_computers("u_1", 3).is_none());
        assert!(m.set_person_computers("u_1", -1).is_none());
        assert!(m.set_person_computers("u_1", 9).is_none());
        assert!(m.set_person_computers("u_1", 0).is_some());
    }

    #[test]
    fn deleting_the_account_says_why_when_refused() {
        let mut m = Model::new();
        let f = m.delete_account();
        assert_eq!(f["name"], "account.delete");
        m.result(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "not_allowed", "message": "The owner's account goes with the instance."}}));
        assert!(m
            .notices
            .iter()
            .any(|n| n.contains("goes with the instance")));
    }

    #[test]
    fn a_program_shows_by_the_name_people_know() {
        let mut m = Model::new();
        let list = m.programs();
        m.result(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"programs": [
            {"name": "claude-acp", "title": "Claude Agent", "source": "claude-acp", "version": "1", "settings": []},
            {"name": "codex", "source": "", "version": "", "settings": []}
        ]}}));
        assert_eq!(m.program_title("claude-acp"), "Claude Agent");
        assert_eq!(m.program_title("codex"), "Codex");
    }

    #[test]
    fn a_program_shared_with_a_budget() {
        let mut m = Model::new();
        let list = m.programs();
        m.result(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"programs": [
            {"name": "claude", "source": "", "version": "", "settings": ["ANTHROPIC_API_KEY"], "share": {"tokens": 5000, "per": "day", "left": 1200}},
            {"name": "codex", "source": "", "version": "", "settings": []}
        ]}}));
        assert_eq!(
            m.installed[0].share,
            Some(Share {
                tokens: 5000,
                per: "day".into(),
                left: Some(1200),
                members: None,
            })
        );
        assert_eq!(m.installed[1].share, None);
        assert!(!m.programs_owner);
        let shared = m.share_program("codex", 100, "month");
        assert_eq!(shared["name"], "acp.share");
        assert_eq!(
            shared["args"],
            json!({"name": "codex", "tokens": 100, "per": "month"})
        );
    }

    #[test]
    fn the_owner_gives_a_program_to_some_people() {
        let mut m = Model::new();
        let list = m.programs();
        m.result(&json!({"t": "result", "id": list["id"], "ok": true, "value": {"owner": true, "programs": [
            {"name": "claude", "source": "", "version": "", "settings": ["ANTHROPIC_API_KEY"], "members": ["u_ann"], "share": {"tokens": 5000, "per": "day", "members": []}},
            {"name": "codex", "source": "", "version": "", "settings": []}
        ]}}));
        assert!(m.programs_owner);
        assert_eq!(m.installed[0].members, Some(vec!["u_ann".to_string()]));
        assert_eq!(m.installed[0].share.as_ref().unwrap().members, Some(vec![]));
        assert_eq!(m.installed[1].members, None);

        // From everyone, a person clicked is the only one; then each click adds or takes away.
        let ann = "u_ann".to_string();
        let bo = "u_bo".to_string();
        assert_eq!(toggle_member(None, Some("u_ann")), Some(vec![ann.clone()]));
        assert_eq!(
            toggle_member(Some(std::slice::from_ref(&ann)), Some("u_bo")),
            Some(vec![ann.clone(), bo.clone()])
        );
        assert_eq!(
            toggle_member(Some(&[ann.clone(), bo]), Some("u_ann")),
            Some(vec!["u_bo".to_string()])
        );
        assert_eq!(toggle_member(Some(std::slice::from_ref(&ann)), None), None);

        let given = m.program_members("claude", Some(vec![ann.clone()]));
        assert_eq!(given["name"], "acp.members");
        assert_eq!(
            given["args"],
            json!({"name": "claude", "members": ["u_ann"]})
        );
        let everyone = m.program_members("claude", None);
        assert_eq!(everyone["args"], json!({"name": "claude", "members": null}));
        let share = m.installed[0].share.clone().unwrap();
        let keys = m.share_to("claude", &share, Some(vec![ann]));
        assert_eq!(
            keys["args"],
            json!({"name": "claude", "tokens": 5000, "per": "day", "members": ["u_ann"]})
        );
    }

    #[test]
    fn a_brain_has_its_registry_icon() {
        let mut m = Model::new();
        let asked = m.load_programs();
        let reg = asked.iter().find(|f| f["name"] == "acp.registry").unwrap();
        m.result(&json!({"t": "result", "id": reg["id"], "ok": true, "value": {
            "agents": [
                {"id": "claude-acp", "name": "Claude Agent", "version": "1", "description": "", "how": "npx", "icon_svg": "<svg/>"},
                {"id": "amp-acp", "name": "Amp", "version": "1", "description": "", "how": null}
            ],
            "programs": {"claude": "claude-acp"},
            "platform": "windows-x86_64"
        }}));
        assert_eq!(m.registry[0].icon.as_deref(), Some("<svg/>"));
        assert_eq!(m.registry[1].icon, None);
        // A program added by hand has the icon of the registry agent it is.
        assert_eq!(
            m.program_listed("claude").map(|l| l.name.as_str()),
            Some("Claude Agent")
        );
        assert!(m.program_listed("codex").is_none());
    }

    #[test]
    fn registry_available_orders_binaries_and_missing_runtimes() {
        let mut m = Model::new();
        let asked = m.refresh_programs();
        assert_eq!(asked[0]["name"], "acp.registry");
        assert_eq!(asked[0]["args"]["again"], true);
        assert_eq!(asked[1]["name"], "acp.list");
        m.result(&json!({"t": "result", "id": asked[0]["id"], "ok": true, "value": {
            "agents": [
                {"id": "claude-acp", "name": "Claude Agent", "version": "1", "description": "Anthropic", "how": null, "needs": "npx"},
                {"id": "gemini", "name": "Gemini CLI", "version": "1", "description": "Google", "how": "npx"},
                {"id": "opencode", "name": "OpenCode", "version": "1", "description": "Open", "how": "binary"},
                {"id": "goose", "name": "Goose", "version": "1", "description": "Block", "how": "binary", "installed": "1"},
                {"id": "weird", "name": "Weird", "version": "1", "description": "", "how": null}
            ],
            "programs": {},
            "platform": "linux-x86_64"
        }}));
        let all: Vec<String> = m.registry_available("").into_iter().map(|l| l.id).collect();
        assert_eq!(all, vec!["opencode", "gemini", "claude-acp", "weird"]);
        assert_eq!(m.registry[0].needs.as_deref(), Some("npx"));
        let hit = m.registry_available("anthro");
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0].id, "claude-acp");
    }

    #[test]
    fn roster_edits_beside_a_different_chat_never_target_that_chat() {
        let mut m = Model::new();
        m.take(&json!({"t":"core.data","what":"agents","items":[
            {"id":"a","name":"June","acp_agent":"claude"},
            {"id":"b","name":"Moss","acp_agent":"codex"}
        ]}));
        m.take(&json!({"t":"core.data","what":"conversations","items":[
            {"id":"first","agent":"a"},{"id":"second","agent":"b","program":"devin"}
        ]}));
        m.select(Some("a".into()));
        let old = m.edit_agent("a".into());
        let new = m.edit_agent("b".into());
        assert_eq!(m.conversation().as_deref(), Some("first"));
        assert_eq!(m.editor_program().as_deref(), Some("devin"));
        assert_eq!(
            m.move_chat("claude").unwrap()["args"]["conversation"],
            "second"
        );
        assert_eq!(m.start_fresh().unwrap()["args"]["agent"], "b");
        for (requests, n) in [(new, 2), (old, 1)] {
            m.result(&json!({"id":requests[0]["id"],"value":{"revisions":[{"revision":n}]}}));
            m.result(&json!({"id":requests[1]["id"],"value":{"memories":n}}));
        }
        assert_eq!(m.revisions[0].revision, 2);
        assert_eq!(m.summary.unwrap().memories, 2);
    }

    #[test]
    fn profile_drafts_are_per_agent_and_save_only_the_fields_edited() {
        use super::drafts::{Form, Page, ProfileDraft};
        let mut m = Model::new();
        let own = Form::Profile(ProfileDraft::default());
        let key = |agent: &str| (Page::Agents, Some(agent.to_string()));
        let role = Form::Profile(ProfileDraft {
            role: Some("Plan the week".into()),
            ..Default::default()
        });
        m.edit_agent("a".into());
        m.drafts.open(key("a"), own.clone());
        m.drafts.edit(role.clone());
        m.drafts.leave();
        m.edit_agent("b".into());
        assert_eq!(m.drafts.open(key("b"), own.clone()), own);
        assert!(m.save_agent().is_none());
        m.edit_agent("a".into());
        assert_eq!(m.drafts.open(key("a"), own.clone()), role);
        let save = m.save_agent().unwrap();
        assert_eq!(save["args"], json!({"agent":"a","for":"Plan the week"}));
        m.drafts.leave();
        m.result(&json!({"id":save["id"],"error":{"message":"busy"}}));
        assert_eq!(m.drafts.open(key("a"), own.clone()), role);
        let save = m.save_agent().unwrap();
        m.result(&json!({"id":save["id"],"ok":true}));
        assert_eq!(m.drafts.open(key("a"), own.clone()), own);
        m.drafts.edit(role);
        m.drafts.discard();
        assert!(!m.drafts.has(Page::Agents, Some("a")));
    }

    #[test]
    fn knows_lists_the_secrets_an_agent_may_use_and_gives_another() {
        let mut m = Model::new();
        m.select(Some("a_1".into()));
        let asked = m.edit_agent("a_1".into());
        m.result(
            &json!({"t": "result", "id": asked[1]["id"], "ok": true, "value": {
            "memories": 0, "secrets": [{"name": "FIKEN_TOKEN", "kind": "key", "line": "Anywhere", "own": true}],
            "others": [{"name": "github-password", "kind": "password"}]}}),
        );
        let s = m.summary.clone().unwrap();
        assert_eq!(s.secrets[0].line, "Anywhere");
        assert!(s.secrets[0].own);
        assert_eq!(
            (s.others[0].name.as_str(), s.others[0].kind.as_str()),
            ("github-password", "password")
        );
        let give = m.give_secret("github-password", true).unwrap();
        assert_eq!(give["name"], "secret.give");
        assert_eq!(
            give["args"],
            json!({"name": "github-password", "agent": "a_1"})
        );
        assert_eq!(
            m.give_secret("FIKEN_TOKEN", false).unwrap()["name"],
            "secret.take"
        );
        // Once it's given, its Knows is asked for again.
        m.to_send.clear();
        m.result(&json!({"t": "result", "id": give["id"], "ok": true, "value": {}}));
        assert_eq!(m.to_send.len(), 1);
        assert_eq!(m.to_send[0]["name"], "agent.summary");
        assert_eq!(m.to_send[0]["args"]["agent"], "a_1");
    }

    #[test]
    fn a_routines_versions_come_with_its_runs_and_roll_back() {
        let mut m = Model::new();
        let runs = m.load_routine_runs(Some("rt_1")).unwrap();
        m.result(&json!({"t": "result", "id": runs["id"], "ok": true, "value": {"runs": []}}));
        let asked = m.to_send.pop().unwrap();
        assert_eq!(asked["name"], "routine.revisions");
        assert_eq!(asked["args"]["id"], "rt_1");
        m.result(&json!({"t": "result", "id": asked["id"], "ok": true, "value": {"revisions": [
            {"revision": 2, "by": "a_1", "by_name": "Hermes", "at": 2000, "what": "changed its script", "line": "Hermes changed its script"},
            {"revision": 1, "by": "d_1", "by_name": "You", "at": 1000, "what": "made it", "line": "You made it"}]}}));
        assert_eq!(m.routine_versions.len(), 2);
        assert_eq!(m.routine_versions[0].line, "Hermes changed its script");
        let back = m.roll_back_routine(1).unwrap();
        assert_eq!(back["name"], "routine.rollback");
        assert_eq!(back["args"], json!({"id": "rt_1", "revision": 1}));
        // Another routine opened forgets them.
        _ = m.load_routine_runs(Some("rt_2"));
        assert!(m.routine_versions.is_empty());
    }

    #[test]
    fn the_settings_panel_counts_what_an_agent_has() {
        let mut m = Model::new();
        m.select(Some("a_1".into()));
        let asked = m.edit_agent("a_1".into());
        assert_eq!(asked.len(), 5);
        assert_eq!(asked[1]["name"], "agent.summary");
        assert_eq!(asked[2]["name"], "acp.list");
        assert_eq!(asked[3]["name"], "routine.list");
        assert_eq!(asked[4]["name"], "worker.list");
        assert_eq!(m.summary, None);
        m.result(
            &json!({"t": "result", "id": asked[1]["id"], "ok": true, "value": {
            "memories": 3, "skills": 2, "tables": 1, "files": 9, "bytes": 2048,
            "routines": 4, "tokens_today": 850, "tokens_month": 12400}}),
        );
        let s = m.summary.clone().unwrap();
        assert_eq!((s.memories, s.routines, s.bytes), (3, 4, 2048));
        assert_eq!(tokens_text(850), "850");
        assert_eq!(tokens_text(12_400), "12.4k");
        assert_eq!(tokens_text(1_200_000), "1.2M");
        let f = m.set_color("teal").unwrap();
        assert_eq!(f["args"]["color"], "teal");
        let f = m.set_shape("yarn").unwrap();
        assert_eq!(f["args"]["shape"], "yarn");
        assert!(m.set_drawing(&[(1.0, 2.0); 3]).is_none());
        let f = m.set_drawing(&[(1.0, 2.0); 9]).unwrap();
        assert_eq!(f["args"]["drawing"][8], json!([1.0, 2.0]));
    }

    #[test]
    fn the_tokens_bar_splits_the_month_by_model() {
        let mut m = Model::new();
        m.select(Some("a_1".into()));
        let asked = m.edit_agent("a_1".into());
        m.result(
            &json!({"t": "result", "id": asked[1]["id"], "ok": true, "value": {
            "tokens_today": 12400, "tokens_month": 1_860_000, "models_month": [
                {"model": "default", "name": "Opus 5.5", "tokens": 1_620_000, "fallback": false},
                {"model": "", "name": "Earlier", "tokens": 28_000, "fallback": false},
                {"model": "sonnet", "name": "Sonnet 5.5", "tokens": 212_000, "fallback": true},
                {"model": "claude-haiku-5-5", "tokens": 50_000}]}}),
        );
        let s = m.summary.clone().unwrap();
        let split = model_split(&s.models);
        let names: Vec<&str> = split.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["Opus 5.5", "Sonnet 5.5", "claude-haiku-5-5", "Earlier"]
        );
        let colors: Vec<&str> = split.iter().map(|p| p.color).collect();
        assert_eq!(colors, ["periwinkle", "warn", "mint", "grey"]);
        let total = 1_620_000.0 + 212_000.0 + 50_000.0 + 28_000.0;
        assert!((split[0].share - 1_620_000.0 / total).abs() < 1e-6);
        assert!((split.iter().map(|p| p.share).sum::<f32>() - 1.0).abs() < 1e-5);
        assert_eq!(tokens_text(split[1].tokens), "212.0k");
        // "" with no name is Earlier.
        let old = |v: Value| {
            let mut m = Model::new();
            m.select(Some("a_1".into()));
            let asked = m.edit_agent("a_1".into());
            m.result(&json!({"t": "result", "id": asked[1]["id"], "ok": true, "value": v}));
            m.summary.unwrap().models
        };
        let kept =
            old(json!({"models_month": [{"model": "", "tokens": 5}, {"model": "x", "tokens": 9}]}));
        assert_eq!(kept[0].name, "Earlier");
        // Hidden with one model, or none.
        let one =
            old(json!({"models_month": [{"model": "default", "name": "Opus 5.5", "tokens": 900}]}));
        assert!(model_split(&one).is_empty());
        assert!(model_split(&old(json!({}))).is_empty());
        let unused = old(
            json!({"models_month": [{"model": "a", "tokens": 900}, {"model": "b", "tokens": 0}]}),
        );
        assert!(model_split(&unused).is_empty());
    }

    #[test]
    fn folio_keeps_saved_drawings_and_respects_later_choices_across_restarts() {
        let dir = std::env::temp_dir().join(format!("loom-looks-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut roster = json!({"t":"core.data", "what":"agents", "items":[
            {"id":"a", "name":"Casper", "shape":"star", "color":"teal"},
            {"id":"b", "name":"June", "shape":"drawn", "drawing":[[0,0],[1,1]]},
            {"id":"c", "name":"Moss", "shape":"Pip"}
        ]});
        let mut m = Model::for_server(dir.clone());
        m.take(&roster);
        assert_eq!(
            crate::loops::character(m.agent("a").unwrap()),
            Some("Casper")
        );
        assert_eq!(m.agent("a").unwrap().color, "teal");
        assert_eq!(crate::loops::character(m.agent("c").unwrap()), Some("Pip"));
        assert!(m.agent("b").unwrap().outline().is_none());
        assert_eq!(m.agent("b").unwrap().drawing, [(0., 0.), (1., 1.)]);
        m.editing = Some("a".into());
        let request = m.set_shape("star").unwrap();
        m.take(&json!({"t":"result","id":request["id"],"ok":true}));
        assert_eq!(m.agent("a").unwrap().shape, "star");
        let mut again = Model::for_server(dir.clone());
        again.take(&roster);
        assert!(again.agent("a").unwrap().outline().is_some());
        assert!(again.agent("b").unwrap().outline().is_none());
        roster["items"][1]["drawing"] = json!([[0, 0], [1, -1]]);
        again.take(&roster);
        assert!(again.agent("b").unwrap().outline().is_some());
        std::fs::remove_file(dir.join("loop-defaults.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn old_server_keeps_only_the_latest_loop_here_until_the_server_look_changes() {
        let dir = std::env::temp_dir().join(format!("loom-local-face-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let mut roster = json!({"t":"core.data","what":"agents","items":[
            {"id":"a","name":"June","shape":"drawn","drawing":[[0,0],[1,1]]}
        ]});
        let mut m = Model::for_server(dir.clone());
        m.take(&roster);
        m.editing = Some("a".into());
        let old = m.set_shape("Moss").unwrap();
        let new = m.set_shape("Bun").unwrap();
        let refused = |req: Value| {
            json!({"t":"result","id":req["id"],"ok":false,
            "local_shape":true,"error":{"code":"bad_request","message":"old server"}})
        };
        m.editing = None;
        m.take(&refused(new));
        m.take(&refused(old));
        assert!(m.notices.is_empty());
        assert_eq!(m.agent("a").unwrap().shape, "Bun");
        let mut again = Model::for_server(dir.clone());
        again.take(&roster);
        assert_eq!(again.agent("a").unwrap().shape, "Bun");
        assert_eq!(again.agent("a").unwrap().drawing.len(), 2);
        again.editing = Some("a".into());
        let denied = again.set_shape("Pip").unwrap();
        again.take(&json!({"t":"result","id":denied["id"],"error":{"message":"No access"}}));
        assert_eq!(again.legacy_looks.errors["a"], "No access");
        assert_eq!(again.legacy_looks.local("a"), Some("Bun"));
        roster["items"][0]["shape"] = json!("Clover");
        again.take(&roster);
        assert_eq!(again.agent("a").unwrap().shape, "Clover");
        assert_eq!(again.legacy_looks.local("a"), None);
        std::fs::remove_file(dir.join("loop-defaults.json")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_shape_is_one_of_the_eight_or_its_drawing() {
        let drawn = [(0.0, 0.0), (1.0, -1.0)];
        assert_eq!(
            outline_of("yarn", &drawn).map(<[_]>::len),
            Some(crate::tokens::thread_shape::YARN.len())
        );
        assert_eq!(outline_of("drawn", &drawn), Some(&drawn[..]));
        assert_eq!(outline_of("drawn", &[]), None);
        assert_eq!(outline_of("", &drawn), None);
        assert_eq!(outline_of("leaf", &drawn), None);
    }

    #[test]
    fn an_agent_runs_isolated_with_a_list_of_hosts() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One", "isolated": true, "network": ["github.com"]},
            {"id": "a_2", "name": "Two"},
        ]}));
        assert_eq!(m.agents[0].network, Some(vec!["github.com".to_string()]));
        assert!(!m.agents[1].isolated && m.agents[1].network.is_none());
        m.select(Some("a_1".into()));
        let asked = m.edit_agent("a_1".into());
        m.result(&json!({"t": "result", "id": asked[2]["id"], "ok": true, "value": {"programs": [], "owner": true, "sandboxes": true}}));
        assert!(m.sandboxes);
        let f = m.add_host(" https://Registry.NPMJS.org/x ").unwrap();
        assert_eq!(
            f["args"]["network"],
            json!(["github.com", "registry.npmjs.org"])
        );
        assert!(m.add_host("github.com").is_none());
        let f = m.remove_host("github.com").unwrap();
        assert_eq!(f["args"]["network"], json!(["registry.npmjs.org"]));
        let f = m.set_isolated(false).unwrap();
        assert_eq!(f["args"]["isolated"], false);
        assert_eq!(f["args"]["network"], Value::Null);
        assert!(m.agents[0].network.is_none());
        // Refused, as without sandboxes: the list as the instance has it comes again.
        m.result(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "not_here", "message": "No sandboxes."}}));
        assert_eq!(m.notices.last().map(String::as_str), Some("No sandboxes."));
        assert!(m.dirty.contains(&List::Agents));
    }

    #[test]
    fn an_agent_is_made_private_and_back() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One", "private": true},
            {"id": "a_2", "name": "Two"},
        ]}));
        assert!(m.agents[0].private && !m.agents[1].private);
        let f = m.set_private("a_2", true);
        assert_eq!(f["name"], "agent.update");
        assert_eq!(f["args"], json!({"agent": "a_2", "private": true}));
        assert!(m.agents[1].private);
        // Refused, as for one in a group chat: the list as the instance has it comes again.
        m.dirty.clear();
        m.result(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "in_group", "message": "Two is in Shop."}}));
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("Two is in Shop.")
        );
        assert!(m.dirty.contains(&List::Agents));
        let made = m.new_agent("Three", "fake", "", "", true, None);
        assert_eq!(made["args"]["private"], true);
        assert!(m.new_agent("Four", "fake", "", "", false, None)["args"]
            .get("private")
            .is_none());
    }

    /// New agent from a folder's menu makes it in that folder (#428); from anywhere else,
    /// in none.
    #[test]
    fn an_agent_made_from_a_folder_is_made_in_it() {
        let mut m = Model::new();
        let f = m.new_agent("Nook", "fake", "", "", false, Some("g_1"));
        assert_eq!(f["name"], "agent.create");
        assert_eq!(f["args"]["group"], "g_1");
        assert!(m.new_agent("Den", "fake", "", "", false, None)["args"]
            .get("group")
            .is_none());
        assert!(m.new_agent("Den", "fake", "", "", false, Some(""))["args"]
            .get("group")
            .is_none());
    }

    #[test]
    fn private_is_offered_only_where_the_computer_keeps_it_apart() {
        let mut m = Model::new();
        // No sandboxes, as on the desktop's own instance on Windows: nothing keeps a
        // secluded agent to its own folder, so it can't be made secluded.
        m.result(&json!({"t": "result", "id": "app.acp_1", "ok": true, "value": {"programs": [], "owner": true, "sandboxes": false, "private": false}}));
        assert!(!m.can_private);
        m.result(&json!({"t": "result", "id": "app.acp_2", "ok": true, "value": {"programs": [], "owner": true, "sandboxes": true, "private": true}}));
        assert!(m.sandboxes && m.can_private);
    }

    #[test]
    fn a_plan_shows_its_entries_and_how_far_each_is() {
        let b = Block::of(&json!({"kind": "plan", "entries": [
            {"content": "Read the notes", "status": "completed", "priority": "high"},
            {"content": " Check the files ", "status": "in_progress"},
            {"content": "Write a summary", "status": "pending"},
        ]}));
        assert_eq!(
            b.text,
            "done Read the notes\ndoing Check the files\ntodo Write a summary"
        );
    }

    #[test]
    fn a_title_reads_on_after_other_words() {
        assert_eq!(
            mid_sentence("Clean out the old build"),
            "clean out the old build"
        );
        assert_eq!(mid_sentence("README check"), "README check");
        assert_eq!(mid_sentence("run git push"), "run git push");
        assert_eq!(mid_sentence(""), "");
    }

    #[test]
    fn no_door_without_a_panel() {
        let mut m = Model::new();
        assert!(m.door(1, "data.get", &json!({"key": "k"})).is_err());
    }

    #[test]
    fn pinned_agents_come_first_in_the_order_they_were_pinned() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One"},
            {"id": "a_2", "name": "Two", "pinned": 200},
            {"id": "a_3", "name": "Three"},
            {"id": "a_4", "name": "Four", "pinned": 100}
        ]}));
        let order: Vec<&str> = m.agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(order, ["a_4", "a_2", "a_1", "a_3"]);
        m.select(Some("a_1".into()));
        let f = m.pin_agent(true).unwrap();
        assert_eq!(f["name"], "agent.pin");
        assert_eq!(f["args"]["agent"], "a_1");
    }

    #[test]
    fn the_sidebar_comes_grouped_from_the_core() {
        let mut m = Model::new();
        let asked: Vec<Value> = m.fetches();
        assert!(asked.iter().any(|f| f["what"] == "sidebar"));
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One"}, {"id": "a_2", "name": "Two"}, {"id": "a_3", "name": "Three"}, {"id": "a_4", "name": "Four", "hidden": 2}
        ]}));
        m.take(&json!({"t": "core.data", "what": "sidebar", "items": [
            {"kind": "pinned", "agents": []},
            {"kind": "waiting", "agents": ["a_3"]},
            {"kind": "list", "items": [{"kind": "agent", "id": "a_1"}]},
            {"kind": "group", "id": "g_1", "name": "Work", "collapsed": false, "items": [{"kind": "agent", "id": "a_2"}]},
            {"kind": "hidden", "agents": ["a_4"]},
            {"kind": "order", "items": ["a_3", "a_1", "a_2", "a_4"]}
        ]}));
        let shown = |m: &Model| -> Vec<String> {
            m.rail_parts()
                .iter()
                .flat_map(|s| s.items.iter().map(|i| i.id().to_string()))
                .collect()
        };
        assert_eq!(m.folders(), [("g_1".to_string(), "Work".to_string())]);
        assert_eq!(shown(&m), ["a_3", "a_1", "a_2"]);
        assert_eq!(m.part_of("a_4"), Some(SidePart::Hidden));
        // Put in the folder, it's there at once.
        let f = m.group_agent("a_1", Some("g_1"));
        assert_eq!(f["name"], "agent.group");
        assert_eq!(f["args"], json!({"agent": "a_1", "group": "g_1"}));
        assert_eq!(shown(&m), ["a_3", "a_2", "a_1"]);
        let f = m.collapse_folder("g_1", true);
        assert_eq!(f["args"], json!({"group": "g_1", "collapsed": true}));
        assert!(m.rename_folder("g_1", "  ").is_none());
        // A folder made for an agent: the agent goes in, and the app names it.
        let f = m.new_folder("New folder", Some("a_3"));
        assert_eq!(f["name"], "group.create");
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"group": {"id": "g_2", "name": "New folder"}}}));
        assert_eq!(m.made_folder.as_deref(), Some("g_2"));
        assert_eq!(m.to_send.len(), 1);
        assert_eq!(
            m.to_send[0]["args"],
            json!({"agent": "a_3", "group": "g_2"})
        );
        // A folder changed on another device: the sidebar is read again.
        m.fetches();
        m.take(&json!({"t": "event", "seq": 9, "kind": "group.updated", "group": {"id": "g_1"}}));
        assert!(m.fetches().iter().any(|f| f["what"] == "sidebar"));
    }

    #[test]
    fn a_hidden_agent_isnt_opened_first() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One", "hidden": 5},
            {"id": "a_2", "name": "Two", "group": "g_1"}
        ]}));
        assert_eq!(m.selected.as_deref(), Some("a_2"));
        assert!(m.agents[0].hidden && m.agents[1].group.as_deref() == Some("g_1"));
        let f = m.hide_agent("a_2", true);
        assert_eq!(f["args"], json!({"agent": "a_2", "hidden": true}));
    }

    #[test]
    fn a_muted_agent_says_so_and_unmutes() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One", "muted": 7},
            {"id": "a_2", "name": "Two"}
        ]}));
        assert!(m.agents[0].muted && !m.agents[1].muted);
        let f = m.mute_agent("a_1", false);
        assert_eq!(f["name"], "agent.mute");
        assert_eq!(f["args"], json!({"agent": "a_1", "muted": false}));
    }

    #[test]
    fn agents_are_listed_where_they_were_dragged() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One", "order": 2},
            {"id": "a_2", "name": "Two", "order": 0},
            {"id": "a_3", "name": "Three"},
            {"id": "a_4", "name": "Four", "order": 1}
        ]}));
        let order = |m: &Model| m.agents.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
        assert_eq!(order(&m), ["a_2", "a_4", "a_1", "a_3"]);
    }

    #[test]
    fn a_clicked_notification_opens_what_it_was_about() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One"},
            {"id": "a_2", "name": "Two"}
        ]}));
        let chat = Conversation {
            id: "c_chat".into(),
            agent: "a_2".into(),
            task: None,
            side: false,
            branch_of: None,
            branch_at: None,
            routine: None,
            program: None,
            asked_by: None,
            main: false,
            made_by: None,
            model_now: None,
            title: String::new(),
        };
        m.conversations = vec![
            chat.clone(),
            Conversation {
                id: "c_thread".into(),
                routine: Some("r_1".into()),
                ..chat.clone()
            },
            Conversation {
                id: "c_task".into(),
                task: Some("t_1".into()),
                ..chat.clone()
            },
        ];
        m.select(Some("a_1".into()));
        m.open_about("a_2", "c_chat");
        assert_eq!(m.selected.as_deref(), Some("a_2"));
        assert_eq!(m.conversation().as_deref(), Some("c_chat"));
        m.open_about("a_2", "c_thread");
        assert_eq!(
            m.conversation().as_deref(),
            Some("c_thread"),
            "a routine's thread"
        );
        m.open_about("a_2", "c_task");
        assert_eq!(m.open_task.as_deref(), Some("t_1"), "a task");
        m.open_about("a_9", "c_chat");
        assert_eq!(
            m.selected.as_deref(),
            Some("a_2"),
            "an agent that's gone opens nothing"
        );
    }

    #[test]
    fn free_up_space_lists_what_goes_and_says_what_it_freed() {
        let mut m = Model::default();
        let ask = m.open_space();
        assert_eq!(ask["t"], "space");
        assert_eq!(ask["free"], false);
        assert!(m.space_open && m.space_busy);
        m.take(&json!({"t": "core.space", "id": ask["id"], "free": false,
            "images": [
                {"name": "ghcr.io/aaen-studios/loom:0.5.3", "size": 1_200_000_000i64},
                {"name": "ghcr.io/aaen-studios/loom:latest", "size": 0},
                {"name": "localhost/loom-computer:0123456789ab", "size": 2_400_000_000i64}
            ],
            "downloads": [{"version": "0.6.0", "size": 15_000_000}, {"version": "unfinished", "size": 1_000_000}],
            "disk_free": 38_000_000_000i64, "disk_total": 150_000_000_000i64}));
        let s = m.space.clone().unwrap();
        assert!(!m.space_busy);
        assert_eq!(s.total(), 3_616_000_000);
        let (server, here) = s.lines();
        assert_eq!(
            server,
            vec![
                ("loom 0.5.3, latest".to_string(), 1_200_000_000),
                ("Old computer image".to_string(), 2_400_000_000)
            ]
        );
        assert_eq!(here, vec![("Old app updates (2)".to_string(), 16_000_000)]);
        assert_eq!(size_text(s.total()), "3.6 GB");
        assert_eq!(size_text(s.disk_free.unwrap()), "38.0 GB");
        // Remove: what it freed stays in the popup while it's looked at again.
        let remove = m.load_space(true);
        assert_eq!(remove["free"], true);
        m.take(&json!({"t": "core.space", "free": true, "images": [], "downloads": [], "freed": 3_600_000_000i64, "downloads_freed": 16_000_000}));
        assert_eq!(m.space.as_ref().unwrap().freed, Some(3_616_000_000));
        let again = m.fetches();
        assert!(again
            .iter()
            .any(|f| f["t"] == "space" && f["free"] == false));
        m.take(&json!({"t": "core.space", "free": false, "images": [], "downloads": [], "disk_free": 41_000_000_000i64, "disk_total": 150_000_000_000i64}));
        assert_eq!(m.space.as_ref().unwrap().freed, Some(3_616_000_000));
        assert_eq!(m.space.as_ref().unwrap().disk_free, Some(41_000_000_000));
    }
}

/// An emoji on a message (docs/chat.md, "Reactions"): the person's, or an agent's by its
/// id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reaction {
    pub emoji: String,
    pub by: String,
}

impl Reaction {
    /// Whether it's the person's own, which a click takes off.
    pub fn mine(&self) -> bool {
        !self.by.starts_with("a_")
    }
}

/// A message's reactions, as it's kept.
fn reactions_of(m: &Value) -> Vec<Reaction> {
    m.get("reactions")
        .and_then(Value::as_array)
        .map(|l| {
            l.iter()
                .map(|r| Reaction {
                    emoji: s(r, "emoji"),
                    by: s(r, "by"),
                })
                .filter(|r| !r.emoji.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

impl Model {
    /// Puts the person's `emoji` on `message`, or takes it off.
    pub fn react(&mut self, message: &str, emoji: &str, on: bool) -> Value {
        let id = self.id("app.react");
        json!({"t": "cmd", "id": id, "name": "message.react", "args": {"message": message, "emoji": emoji, "on": on}})
    }
}

#[cfg(test)]
mod reaction_tests {
    use super::{reactions_of, Model};
    use serde_json::json;

    #[test]
    fn a_message_keeps_its_reactions_and_knows_the_persons() {
        let r = reactions_of(&json!({"reactions": [
            {"emoji": "👍", "by": "u_1", "at": 1},
            {"emoji": "✅", "by": "a_1", "at": 2},
            {"emoji": "", "by": "u_1", "at": 3},
        ]}));
        assert_eq!(r.len(), 2);
        assert!(r[0].mine() && !r[1].mine());
        assert!(reactions_of(&json!({})).is_empty());
    }

    #[test]
    fn a_reaction_is_a_command() {
        let mut m = Model::default();
        let f = m.react("msg_1", "👍", false);
        assert_eq!(f["name"], "message.react");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "emoji": "👍", "on": false})
        );
    }
}
