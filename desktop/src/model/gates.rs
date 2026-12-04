//! A routine's ready-made gate as the routine form edits it (docs/routines.md, "Routines";
//! protocol.md, `routine.put`): new mail, new items from a tool, a page that changes, or
//! GitHub issues and pull requests; and what a routine will cost, as the instance works
//! it out (`estimate`, on `routine.list` and `routine.next`). The instance checks a gate
//! and says what's wrong with one; this only keeps what's picked and typed.

use serde_json::{json, Map, Value};

use super::s;

/// The kinds of ready-made gate, as `kind` names them, and their chips' words.
pub const KINDS: [(&str, &str); 4] = [
    ("mail", "New mail"),
    ("items", "New items from a tool"),
    ("url", "A page changes"),
    ("github", "GitHub issues or PRs"),
];

/// A ready-made gate: its kind ("" while none is picked), and each kind's fields, as
/// picked and typed. `args` is the items tool's arguments as JSON text. `account` and
/// `id` aren't on the form, and stay as the gate had them.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadyGate {
    pub kind: String,
    pub server: String,
    pub mailbox: String,
    pub query: String,
    pub account: String,
    pub wake: String,
    pub tool: String,
    pub args: String,
    pub path: String,
    pub id: String,
    pub url: String,
    pub find: String,
    pub repo: String,
    pub what: String,
}

impl Default for ReadyGate {
    /// A new one: no kind picked, Gmail, waking for what's new, and both issues and PRs.
    fn default() -> ReadyGate {
        let none = String::new;
        ReadyGate {
            kind: none(),
            server: none(),
            mailbox: "gmail".into(),
            query: none(),
            account: none(),
            wake: "new".into(),
            tool: none(),
            args: none(),
            path: none(),
            id: none(),
            url: none(),
            find: none(),
            repo: none(),
            what: "both".into(),
        }
    }
}

impl ReadyGate {
    /// A routine's gate as `routine.list` gives it, when it's a ready-made one.
    pub fn of(g: &Value) -> Option<ReadyGate> {
        let kind = s(g, "kind");
        if kind.is_empty() {
            return None;
        }
        let args = match g.get("args") {
            Some(Value::Object(o)) if !o.is_empty() => Value::Object(o.clone()).to_string(),
            _ => String::new(),
        };
        let or = |key: &str, default: &str| match s(g, key) {
            v if v.is_empty() => default.to_string(),
            v => v,
        };
        Some(ReadyGate {
            kind,
            server: s(g, "server"),
            mailbox: or("mailbox", "gmail"),
            query: s(g, "query"),
            account: s(g, "account"),
            wake: or("wake", "new"),
            tool: s(g, "tool"),
            args,
            path: s(g, "path"),
            id: s(g, "id"),
            url: s(g, "url"),
            find: s(g, "find"),
            repo: s(g, "repo"),
            what: or("what", "both"),
        })
    }

    /// The chips its "Wakes for" has, for its kind: each value and its words.
    pub fn wakes(&self) -> &'static [(&'static str, &'static str)] {
        match self.kind.as_str() {
            "mail" => &[("new", "Mail it hasn't seen"), ("any", "Any that match")],
            "items" => &[
                ("new", "New items"),
                ("any", "Any there are"),
                ("changed", "Any change"),
            ],
            _ => &[],
        }
    }

    /// Why it can't be sent as typed: arguments that aren't a JSON object.
    pub fn missing(&self) -> Option<&'static str> {
        (self.kind == "items" && self.args_json().is_none())
            .then_some("Write the tool's arguments as a JSON object.")
    }

    /// The items tool's arguments, as typed: `{}` for none, none for what isn't an object.
    fn args_json(&self) -> Option<Value> {
        let typed = self.args.trim();
        if typed.is_empty() {
            return Some(json!({}));
        }
        serde_json::from_str::<Value>(typed)
            .ok()
            .filter(Value::is_object)
    }

    /// It as `routine.put`, `routine.test` and `routine.next` take it, with the seconds
    /// it may take (0 for the instance's default), its optional fields left out while
    /// empty; null while no kind is picked. Arguments that aren't an object go as `{}`
    /// (`missing` says so before a save).
    pub fn to_json(&self, seconds: i64) -> Value {
        let mut g = Map::new();
        let mut put = |key: &str, value: &str| {
            g.insert(key.into(), json!(value.trim()));
        };
        match self.kind.as_str() {
            "mail" => {
                put("server", &self.server);
                put("mailbox", &self.mailbox);
                put("wake", &self.wake);
                for (key, value) in [("query", &self.query), ("account", &self.account)] {
                    if !value.trim().is_empty() {
                        put(key, value);
                    }
                }
            }
            "items" => {
                put("server", &self.server);
                put("tool", &self.tool);
                put("wake", &self.wake);
                for (key, value) in [("path", &self.path), ("id", &self.id)] {
                    if !value.trim().is_empty() {
                        put(key, value);
                    }
                }
                g.insert("args".into(), self.args_json().unwrap_or_else(|| json!({})));
            }
            "url" => {
                put("url", &self.url);
                if !self.find.trim().is_empty() {
                    put("find", &self.find);
                }
            }
            "github" => {
                put("repo", &self.repo);
                put("what", &self.what);
            }
            _ => return Value::Null,
        }
        g.insert("kind".into(), json!(self.kind));
        if seconds > 0 {
            g.insert("timeout".into(), json!(seconds));
        }
        Value::Object(g)
    }
}

/// What a routine will cost, before it has run (protocol.md, `routine.list`'s
/// `estimate`): its checks on a day it runs, whether a gate decides when its agent
/// wakes, and in words when it runs and its hours, what its gate wakes its agent for and
/// what it checks, and the day in a line; and whether it runs often and wakes its agent
/// each time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estimate {
    pub checks: i64,
    pub gated: bool,
    pub when: String,
    pub hours: String,
    pub gate: String,
    pub detail: String,
    pub said: String,
    pub warn: bool,
}

impl Estimate {
    pub fn of(v: &Value) -> Estimate {
        let yes = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
        Estimate {
            checks: v.get("checks").and_then(Value::as_i64).unwrap_or(0),
            gated: yes("gated"),
            when: s(v, "when"),
            hours: s(v, "hours"),
            gate: s(v, "gate"),
            detail: s(v, "detail"),
            said: s(v, "said"),
            warn: yes("warn"),
        }
    }

    /// Whether the instance gave one.
    pub fn is_empty(&self) -> bool {
        self.when.is_empty() && self.gate.is_empty() && self.said.is_empty()
    }
}

/// What a gate wakes its agent for, split where it's said: "Wakes Assistant only for "
/// and "new mail", for the second to stand out; all of it first when it doesn't say.
pub fn gate_parts(gate: &str) -> (String, String) {
    const AT: &str = "only for ";
    match gate.find(AT) {
        Some(i) => {
            let (lead, rest) = gate.split_at(i + AT.len());
            (lead.to_string(), rest.to_string())
        }
        None => (gate.to_string(), String::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mail_gate_drops_its_empty_fields() {
        let g = ReadyGate {
            kind: "mail".into(),
            server: "composio".into(),
            ..ReadyGate::default()
        };
        assert_eq!(
            g.to_json(60),
            json!({"kind": "mail", "server": "composio", "mailbox": "gmail", "wake": "new", "timeout": 60})
        );
        let g = ReadyGate {
            query: " is:unread in:inbox ".into(),
            mailbox: "outlook".into(),
            wake: "any".into(),
            ..g
        };
        assert_eq!(
            g.to_json(0),
            json!({"kind": "mail", "server": "composio", "mailbox": "outlook", "wake": "any", "query": "is:unread in:inbox"})
        );
    }

    #[test]
    fn each_kind_sends_its_own_fields() {
        let items = ReadyGate {
            kind: "items".into(),
            server: "acta".into(),
            tool: "list_tasks".into(),
            args: r#"{"board": "aaen-studios/loom"}"#.into(),
            path: "data.items".into(),
            wake: "changed".into(),
            ..ReadyGate::default()
        };
        assert_eq!(
            items.to_json(0),
            json!({"kind": "items", "server": "acta", "tool": "list_tasks", "args": {"board": "aaen-studios/loom"}, "path": "data.items", "wake": "changed"})
        );
        assert_eq!(items.missing(), None);
        let no_args = ReadyGate {
            args: String::new(),
            path: String::new(),
            ..items.clone()
        };
        assert_eq!(no_args.to_json(0)["args"], json!({}));
        assert!(no_args.to_json(0).get("path").is_none());
        let bad = ReadyGate {
            args: "[1, 2]".into(),
            ..items
        };
        assert!(bad.missing().is_some());
        let url = ReadyGate {
            kind: "url".into(),
            url: "https://example.com/sale".into(),
            ..ReadyGate::default()
        };
        assert_eq!(
            url.to_json(30),
            json!({"kind": "url", "url": "https://example.com/sale", "timeout": 30})
        );
        let github = ReadyGate {
            kind: "github".into(),
            repo: "owner/name".into(),
            what: "prs".into(),
            ..ReadyGate::default()
        };
        assert_eq!(
            github.to_json(0),
            json!({"kind": "github", "repo": "owner/name", "what": "prs"})
        );
        assert_eq!(ReadyGate::default().to_json(60), Value::Null);
    }

    #[test]
    fn a_kept_gate_opens_as_it_was() {
        let kept = json!({"kind": "items", "server": "acta", "tool": "list_tasks",
                          "args": {"board": "x"}, "id": "key", "wake": "any", "timeout": 60});
        let g = ReadyGate::of(&kept).expect("a ready-made gate");
        assert_eq!(g.args, r#"{"board":"x"}"#);
        assert_eq!((g.wake.as_str(), g.id.as_str()), ("any", "key"));
        // Sent back as it came.
        assert_eq!(g.to_json(60), kept);
        assert_eq!(ReadyGate::of(&json!({"command": "true"})), None);
        assert_eq!(ReadyGate::of(&Value::Null), None);
    }

    #[test]
    fn the_gate_line_splits_at_what_it_wakes_for() {
        assert_eq!(
            gate_parts("Wakes Assistant only for new mail"),
            ("Wakes Assistant only for ".into(), "new mail".into())
        );
        assert_eq!(
            gate_parts("Wakes Hermes every time, with something new or not"),
            (
                "Wakes Hermes every time, with something new or not".into(),
                String::new()
            )
        );
    }
}
