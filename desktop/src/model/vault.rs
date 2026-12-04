//! The person's secrets as a vault (docs/agents-that-do-things.md, "Secrets"). The Secrets page: the kinds as
//! pills over a list, and the secret picked beside it, as `secret.list` gives them, with
//! what the page sends to change one; a value shows only after the system's own check
//! (`secret.reveal`). Export and Import, in the menu by New secret: an export
//! (`secret.export`) with the values only once the person ticks Include values and the
//! system's check passes, for the app to save; and a file read back in
//! (`secret.import`), with what it added and skipped. The card an agent asks for a new
//! one on (`ask_secret`'s `secret_new`), and a secret's first use in a place, which the
//! chat asks as a question with the call it would make, the secret named in it.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{ago, s, Card, CardBody, Message, Model};

/// What an agent sees in place of a value.
pub const HIDDEN: &str = "•••••";

/// The kinds a secret is, as kept and as said.
pub const KINDS: [(&str, &str); 4] = [
    ("password", "Password"),
    ("key", "Key or token"),
    ("card", "Card"),
    ("note", "Note"),
];

/// The pills over the list, each with the kind it shows ("" for every kind).
pub const PILLS: [(&str, &str); 5] = [
    ("All", ""),
    ("Passwords", "password"),
    ("Keys", "key"),
    ("Cards", "card"),
    ("Notes", "note"),
];

/// A kind as it's said: "Key or token" for `key`.
pub fn kind_words(kind: &str) -> &'static str {
    KINDS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, w)| *w)
        .unwrap_or("Key or token")
}

/// One of the person's secrets, as `secret.list` gives it: never its value.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Secret {
    pub name: String,
    pub at: i64,
    pub kind: String,
    pub username: String,
    pub note: String,
    /// Where an agent's browser may fill it in ("" for a file on the instance's
    /// computer).
    pub sites: Vec<String>,
    /// Where agents may use it without asking.
    pub uses: Vec<Use>,
    /// Where it's set up: "MCP server acta", "claude's settings".
    pub places: Vec<String>,
    /// When an agent last used it, or 0.
    pub used: i64,
    /// Whether it has a value: one imported without its value hasn't.
    pub set: bool,
}

/// A place an agent may use a secret without asking: the agent ("" for every agent)
/// and its name, the place in words ("in commands, as FIKEN_TOKEN"), and the use as
/// the instance gave it, for Take off.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub agent: String,
    pub agent_name: String,
    pub words: String,
    pub raw: Value,
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|xs| {
            xs.iter()
                .map(|x| x.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

impl Secret {
    pub fn of(v: &Value) -> Secret {
        let uses = v
            .get("uses")
            .and_then(Value::as_array)
            .map(|us| {
                us.iter()
                    .map(|u| Use {
                        agent: s(u, "agent"),
                        agent_name: s(u, "agent_name"),
                        words: s(u, "words"),
                        raw: json!({"agent": s(u, "agent"), "how": s(u, "how"), "place": s(u, "place"), "as": s(u, "as")}),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let kind = s(v, "kind");
        Secret {
            name: s(v, "name"),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            kind: if kind.is_empty() { "key".into() } else { kind },
            username: s(v, "username"),
            note: s(v, "note"),
            sites: strings(v.get("sites")),
            uses,
            places: strings(v.get("in")),
            used: v.get("used").and_then(Value::as_i64).unwrap_or(0),
            // A list from before kinds says nothing, and every secret in it had a value.
            set: v.get("set").and_then(Value::as_bool).unwrap_or(true),
        }
    }

    /// The line under its name in the list: its username and its first site, or else
    /// its kind, and when an agent last used it or where it's set up.
    pub fn line(&self, now: i64) -> String {
        let site = self.sites.first().map(|s| site_words(s));
        if !self.username.is_empty() || (self.kind == "password" && site.is_some()) {
            let mut parts = Vec::new();
            if !self.username.is_empty() {
                parts.push(self.username.clone());
            }
            parts.extend(site);
            return parts.join(" · ");
        }
        let mut parts = vec![kind_words(&self.kind).to_string()];
        if !self.set {
            parts.push("No value yet".into());
        } else if self.used > 0 {
            parts.push(format!("used {}", ago(now - self.used)));
        } else if let Some(place) = self.places.first() {
            parts.push(place.clone());
        }
        parts.join(" · ")
    }
}

/// A site as the page says it: "" is a file on the instance's computer.
pub fn site_words(site: &str) -> String {
    if site.is_empty() {
        "Files on this computer".into()
    } else {
        site.to_string()
    }
}

/// The secrets the pill `pill` shows, by their place in the list.
pub fn of_pill(secrets: &[Secret], pill: usize) -> Vec<usize> {
    let kind = PILLS.get(pill).map(|(_, k)| *k).unwrap_or("");
    (0..secrets.len())
        .filter(|&i| kind.is_empty() || secrets[i].kind == kind)
        .collect()
}

/// A new secret, or what changes on one, as the page's form has it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Form {
    pub name: String,
    pub kind: String,
    pub username: String,
    pub value: String,
    pub sites: Vec<String>,
    pub note: String,
}

/// An export the instance gave, for the app to save: the file's words, and how many
/// secrets are in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Exported {
    pub text: String,
    pub count: usize,
}

/// What an import did, until Done: the file it came from, and the secrets it added and
/// those it skipped, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    pub file: String,
    pub added: Vec<String>,
    pub skipped: Vec<String>,
}

/// The Secrets page's own state: the pill picked, the secret open beside the list (or
/// `Some(None)`, a new one's form), the values shown after the system's check, the one
/// it's checking for, the … menu, the Export popup (with whether Include values is
/// ticked) and whether it waits on the system's check, an export to save, the file an
/// import is on its way from and what it did, and the answers on their way to ask cards,
/// with what the instance said to ones it refused.
#[derive(Clone, Debug, Default)]
pub struct Vault {
    pub pill: usize,
    pub open: Option<Option<String>>,
    pub shown: HashMap<String, String>,
    pub checking: Option<String>,
    pub menu: bool,
    pub export: Option<bool>,
    pub export_checking: bool,
    pub to_save: Option<Exported>,
    importing: Option<String>,
    pub imported: Option<Imported>,
    asks_sending: HashSet<String>,
    asks_errors: HashMap<String, String>,
    /// On the ask cards, the kind and place the person picked, by call, and the card
    /// whose kind menu is open.
    asks_picked: HashMap<String, (String, Option<usize>)>,
    ask_menu: Option<String>,
}

const REVEAL: &str = "app.secret_reveal:";
const ASK: &str = "app.secret_new:";
const EXPORT: &str = "app.secret_export";
const IMPORT: &str = "app.secret_import";

/// How many secrets, in words: "1 secret", "6 secrets".
pub fn secrets_words(n: usize) -> String {
    if n == 1 {
        "1 secret".into()
    } else {
        format!("{n} secrets")
    }
}

/// The Export popup's title: "Export 6 secrets".
pub fn export_title(n: usize) -> String {
    format!("Export {}", secrets_words(n))
}

/// The name an export is offered to be saved as, on `day` (YYYY-MM-DD).
pub fn export_file(day: &str) -> String {
    format!("loom secrets {day}.json")
}

/// An agent asking for a new secret on a card (`ask_secret`): the call, the agent and
/// its name, why, the name it offers and the kind picked (the one it offers until the
/// person picks), where it would use it (each in words) and the place picked (the
/// first, until the person picks; none to ask each time), whether the kind menu is
/// open, how it stands (`asking`, `saved`, `declined` or `closed`), the name kept and
/// where it was allowed, whether Save is on its way, and what the instance said to one
/// it refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub call: String,
    pub agent: String,
    pub agent_name: String,
    pub why: String,
    pub name: String,
    pub kind: String,
    pub offers: Vec<String>,
    pub place: Option<usize>,
    pub menu: bool,
    pub state: String,
    pub saved: String,
    pub used: String,
    pub sending: bool,
    pub error: String,
}

/// The card's body, from the instance's `secret_new` card.
pub(super) fn body_of(v: &Value) -> CardBody {
    let offers = v
        .get("offers")
        .and_then(Value::as_array)
        .map(|os| os.iter().map(|o| s(o, "words")).collect::<Vec<String>>())
        .unwrap_or_default();
    CardBody::SecretNew(Box::new(Ask {
        call: s(v, "call"),
        agent: s(v, "agent"),
        agent_name: String::new(),
        why: s(v, "why"),
        name: s(v, "name"),
        kind: s(v, "kind"),
        place: (!offers.is_empty()).then_some(0),
        menu: false,
        offers,
        state: s(v, "state"),
        saved: s(v, "saved"),
        used: s(v, "use"),
        sending: false,
        error: String::new(),
    }))
}

/// What a secret's first use in a place asks (`approval.needed`'s `secret`): the
/// secrets named, their kind, how it'd be used (`site`, `env` or `header`), where (a
/// host), as what (a variable or a header), and the call as it would go.
#[derive(Clone, Debug, PartialEq)]
pub struct FirstUse {
    pub name: String,
    pub kind: String,
    pub how: String,
    pub place: String,
    pub as_name: String,
    pub call: String,
}

impl FirstUse {
    pub fn of(v: &Value) -> Option<FirstUse> {
        let d = v.get("secret").filter(|d| d.is_object())?;
        Some(FirstUse {
            name: s(d, "name"),
            kind: s(d, "kind"),
            how: s(d, "how"),
            place: s(d, "place"),
            as_name: s(d, "as"),
            call: s(d, "call"),
        })
    }

    /// The line under the call: how the value goes in, and what the agent sees of it.
    pub fn note(&self, agent: &str) -> String {
        let agent = if agent.is_empty() { "The agent" } else { agent };
        match self.how.as_str() {
            "env" => format!(
                "The value goes in as an environment variable. {agent} sees {HIDDEN} in what the command prints."
            ),
            "header" => format!(
                "The value goes in the {} header. {agent} sees {HIDDEN} in what comes back.",
                self.as_name
            ),
            _ => format!("Loom types it into the page. {agent} never sees it."),
        }
    }

    /// The call in runs, each with whether it's a secret's name as the call has it
    /// (`$FIKEN_TOKEN`, or `%FIKEN_TOKEN%` on Windows), for the card to mark.
    pub fn runs(&self) -> Vec<(String, bool)> {
        let mut marks: Vec<String> = Vec::new();
        for n in [&self.as_name, &self.name] {
            if n.is_empty() {
                continue;
            }
            for m in [format!("${{{n}}}"), format!("${n}"), format!("%{n}%")] {
                if !marks.contains(&m) {
                    marks.push(m);
                }
            }
        }
        let mut out: Vec<(String, bool)> = Vec::new();
        let mut rest = self.call.as_str();
        while !rest.is_empty() {
            // The nearest mark, the longest where two start at once.
            let next = marks
                .iter()
                .filter_map(|m| rest.find(m.as_str()).map(|at| (at, m)))
                .min_by_key(|(at, m)| (*at, usize::MAX - m.len()));
            let Some((at, m)) = next else {
                out.push((rest.to_string(), false));
                break;
            };
            if at > 0 {
                out.push((rest[..at].to_string(), false));
            }
            out.push((m.clone(), true));
            rest = &rest[at + m.len()..];
        }
        out
    }
}

impl Model {
    /// The secrets as `secret.list` gave them.
    pub(super) fn take_secrets(&mut self, f: &Value) {
        self.secrets = f
            .pointer("/value/secrets")
            .and_then(Value::as_array)
            .map(|ss| ss.iter().map(Secret::of).collect())
            .unwrap_or_default();
        // A value shown stays only while its secret does.
        let names: HashSet<String> = self.secrets.iter().map(|k| k.name.clone()).collect();
        self.vault.shown.retain(|n, _| names.contains(n));
        if let Some(Some(open)) = &self.vault.open {
            if !names.contains(open) {
                self.vault.open = None;
            }
        }
    }

    /// The secrets the pill picked shows, by their place in the list.
    pub fn shown_secrets(&self) -> Vec<usize> {
        of_pill(&self.secrets, self.vault.pill)
    }

    /// A new secret, kept as the form has it.
    pub fn new_secret(&mut self, form: &Form) -> Option<Value> {
        let name = form.name.trim();
        if name.is_empty() || form.value.is_empty() {
            self.notices
                .push("A secret needs a name and a value".into());
            return None;
        }
        let id = self.id("app.secret_put");
        self.vault.open = Some(Some(name.to_string()));
        Some(json!({"t": "cmd", "id": id, "name": "secret.put", "args": {
            "name": name, "kind": form.kind, "value": form.value, "username": form.username.trim(),
            "sites": form.sites, "note": form.note,
        }}))
    }

    /// One field of secret `name` changed where it is: `kind`, `username`, `note` or
    /// `value`.
    pub fn change_secret(&mut self, name: &str, field: &str, value: &str) -> Option<Value> {
        let secret = self.secrets.iter_mut().find(|k| k.name == name)?;
        match field {
            "kind" => secret.kind = value.to_string(),
            "username" => secret.username = value.trim().to_string(),
            "note" => secret.note = value.to_string(),
            "value" => {
                if value.is_empty() {
                    return None;
                }
                secret.set = true;
                self.vault.shown.insert(name.to_string(), value.to_string());
            }
            _ => return None,
        }
        let id = self.id("app.secret_put");
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.put", "args": {"name": name, field: value}}),
        )
    }

    /// Secret `was` renamed `name`: it keeps its value, and the settings that name it
    /// follow.
    pub fn rename_secret(&mut self, was: &str, name: &str) -> Option<Value> {
        let name = name.trim();
        if name.is_empty() || name == was {
            return None;
        }
        if self.secrets.iter().any(|k| k.name == name) {
            self.notices
                .push(format!("You keep a secret called {name} already"));
            return None;
        }
        let id = self.id("app.secret_put");
        if let Some(v) = self.vault.shown.remove(was) {
            self.vault.shown.insert(name.to_string(), v);
        }
        self.vault.open = Some(Some(name.to_string()));
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.put", "args": {"was": was, "name": name}}),
        )
    }

    /// Asks for secret `name`'s value, once the system's own check has passed.
    pub fn reveal_secret(&mut self, name: &str) -> Value {
        self.vault.checking = None;
        json!({"t": "cmd", "id": format!("{REVEAL}{name}"), "name": "secret.reveal", "args": {"name": name}})
    }

    /// Export, in the Export popup: the secrets as the instance keeps them, with their
    /// values only with `values`, once the system's own check has passed. The app saves
    /// what comes (`to_save`).
    pub fn export_secrets(&mut self, values: bool) -> Value {
        self.vault.export = None;
        self.vault.export_checking = false;
        let id = self.id(EXPORT);
        json!({"t": "cmd", "id": id, "name": "secret.export", "args": {"values": values}})
    }

    /// An export read from the file `file`, to import: its secrets as it has them, their
    /// values with them when it has them. None, with a notice, for a file that isn't one.
    pub fn import_secrets(&mut self, file: &str, text: &str) -> Option<Value> {
        let read: Option<Value> = serde_json::from_str(text).ok();
        let Some(secrets) = read
            .as_ref()
            .and_then(|v| v.get("secrets"))
            .and_then(Value::as_array)
        else {
            self.notices
                .push(format!("{file} isn't an export of loom's secrets"));
            return None;
        };
        let values = secrets.iter().any(|s| s.get("value").is_some());
        self.vault.importing = Some(file.to_string());
        let id = self.id(IMPORT);
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.import", "args": {"secrets": secrets, "values": values}}),
        )
    }

    /// Hides every value shown, as the page closes.
    pub fn hide_secrets(&mut self) {
        self.vault.shown.clear();
        self.vault.checking = None;
    }

    /// Secret `name` may be filled in on `site` too.
    pub fn add_secret_site(&mut self, name: &str, site: &str) -> Option<Value> {
        let site = site.trim().trim_end_matches('/');
        let site = site
            .strip_prefix("https://")
            .or_else(|| site.strip_prefix("http://"))
            .unwrap_or(site)
            .to_lowercase();
        if site.is_empty() {
            return None;
        }
        let secret = self.secrets.iter_mut().find(|k| k.name == name)?;
        if !secret.sites.contains(&site) {
            secret.sites.push(site);
        }
        let sites = secret.sites.clone();
        let id = self.id("app.secret_sites");
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.sites", "args": {"name": name, "sites": sites}}),
        )
    }

    /// Take off, on secret `name`'s `k`th use: the agent asks again next time.
    pub fn take_secret_use_off(&mut self, name: &str, k: usize) -> Option<Value> {
        let secret = self.secrets.iter_mut().find(|s| s.name == name)?;
        if k >= secret.uses.len() {
            return None;
        }
        let u = secret.uses.remove(k);
        let id = self.id("app.secret_use_off");
        Some(
            json!({"t": "cmd", "id": id, "name": "secret.use_off", "args": {"name": name, "use": u.raw}}),
        )
    }

    /// Save, on the ask card for `call`: what the person typed, kept as `name` of
    /// `kind`, and the place picked (the `k`th the card offers), or none, so each use
    /// asks.
    pub fn save_asked_secret(
        &mut self,
        call: &str,
        name: &str,
        kind: &str,
        value: &str,
        place: Option<usize>,
    ) -> Option<Value> {
        if name.trim().is_empty() || value.is_empty() {
            self.vault
                .asks_errors
                .insert(call.to_string(), "Give it a name, and paste it in".into());
            return None;
        }
        self.vault.asks_errors.remove(call);
        self.vault.asks_sending.insert(call.to_string());
        let mut args = json!({"call": call, "name": name.trim(), "kind": kind, "value": value});
        if let Some(k) = place {
            args["use"] = json!(k);
        }
        Some(
            json!({"t": "cmd", "id": format!("{ASK}{call}"), "name": "secret.answer", "args": args}),
        )
    }

    /// A kind, or a place (`Some(None)`: ask each time), picked on the ask card for
    /// `call`, which `had` showed until then.
    pub fn pick_on_ask(
        &mut self,
        call: &str,
        had: (String, Option<usize>),
        kind: Option<&str>,
        place: Option<Option<usize>>,
    ) {
        let picked = self
            .vault
            .asks_picked
            .entry(call.to_string())
            .or_insert(had);
        if let Some(k) = kind {
            picked.0 = k.to_string();
            self.vault.ask_menu = None;
        }
        if let Some(at) = place {
            picked.1 = at;
        }
    }

    /// The ask card's kind menu, opened or closed.
    pub fn toggle_ask_menu(&mut self, call: &str) {
        self.vault.ask_menu = if self.vault.ask_menu.as_deref() == Some(call) {
            None
        } else {
            Some(call.to_string())
        };
    }

    /// Not now, on the ask card for `call`.
    pub fn not_now_asked_secret(&mut self, call: &str) -> Value {
        self.vault.asks_errors.remove(call);
        self.vault.asks_sending.insert(call.to_string());
        json!({"t": "cmd", "id": format!("{ASK}{call}"), "name": "secret.answer", "args": {"call": call, "answer": "not_now"}})
    }

    /// Allow on a secret's first use in a place: kept for the agent, or with `every`
    /// for every agent, or with `once` not kept at all.
    pub fn allow_secret_use(&mut self, call: &str, once: bool, every: bool) -> Value {
        self.answering.insert(call.to_string(), (true, !once));
        json!({"t": "approve", "call": call, "allow": true, "always": !once, "once": once, "every": every})
    }

    /// A card frame for an ask card: answered, it isn't waiting on its answer any
    /// more, and the secrets are read again once one is kept.
    pub(super) fn vault_card(&mut self, card: &Card) {
        if let CardBody::SecretNew(a) = &card.body {
            if a.state != "asking" {
                self.vault.asks_sending.remove(&a.call);
                self.vault.asks_errors.remove(&a.call);
            }
            if !a.saved.is_empty() {
                self.mcp_stale = true;
            }
        }
    }

    /// The answers to what the page and the ask cards sent: a value shown, an export to
    /// save, what an import did, and a refusal on a card, which still asks.
    pub(super) fn take_vault_answer(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with(EXPORT) {
            match f.get("error") {
                Some(e) => self.notices.push(s(e, "message")),
                None => {
                    let value = f.get("value").cloned().unwrap_or(Value::Null);
                    let count = value
                        .get("secrets")
                        .and_then(Value::as_array)
                        .map_or(0, Vec::len);
                    self.vault.to_save = Some(Exported {
                        text: serde_json::to_string_pretty(&value).unwrap_or_default(),
                        count,
                    });
                }
            }
            return true;
        }
        if id.starts_with(IMPORT) {
            let file = self.vault.importing.take().unwrap_or_default();
            match f.get("error") {
                Some(e) => self.notices.push(s(e, "message")),
                None => {
                    self.vault.imported = Some(Imported {
                        file,
                        added: strings(f.pointer("/value/added")),
                        skipped: strings(f.pointer("/value/skipped")),
                    });
                    self.mcp_stale = true;
                }
            }
            return true;
        }
        if let Some(name) = id.strip_prefix(REVEAL) {
            match f.get("error") {
                Some(e) => self.notices.push(s(e, "message")),
                None => {
                    let value = f
                        .pointer("/value/value")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    self.vault.shown.insert(name.to_string(), value.to_string());
                }
            }
            return true;
        }
        if let Some(call) = id.strip_prefix(ASK) {
            if let Some(e) = f.get("error") {
                self.vault.asks_sending.remove(call);
                self.vault
                    .asks_errors
                    .insert(call.to_string(), s(e, "message"));
            }
            return true;
        }
        false
    }

    /// Each ask card in the chat with its agent's name, and whether its answer is on
    /// its way, or was refused.
    pub(super) fn vault_cards(&self, shown: &mut [Message]) {
        for m in shown.iter_mut() {
            for b in m.blocks.iter_mut() {
                if let Some(CardBody::SecretNew(a)) = b.card.as_mut().map(|c| &mut c.body) {
                    a.agent_name = self
                        .agent(&a.agent)
                        .map(|x| x.name.clone())
                        .unwrap_or_default();
                    if let Some((kind, place)) = self.vault.asks_picked.get(&a.call) {
                        a.kind = kind.clone();
                        a.place = *place;
                    }
                    a.menu = self.vault.ask_menu.as_deref() == Some(a.call.as_str());
                    a.sending = self.vault.asks_sending.contains(&a.call);
                    a.error = self
                        .vault
                        .asks_errors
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

    fn listed() -> Value {
        json!({"t": "result", "id": "app.secrets_1", "ok": true, "value": {"secrets": [
            {"name": "FIKEN_TOKEN", "at": 1, "kind": "key", "username": "", "note": "", "sites": [],
             "uses": [{"agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN", "agent_name": "Moss", "words": "in commands, as FIKEN_TOKEN"}],
             "in": [], "used": 1000, "set": true},
            {"name": "GitHub", "at": 2, "kind": "password", "username": "you@example.com", "note": "", "sites": ["github.com"],
             "uses": [], "in": [], "used": 0, "set": true},
            {"name": "OPENAI_API_KEY", "at": 3, "kind": "key", "username": "", "note": "", "sites": [],
             "uses": [], "in": ["MCP server openai-tools"], "used": 0, "set": true},
            {"name": "Recovery", "at": 4, "kind": "note", "username": "", "note": "", "sites": [],
             "uses": [], "in": [], "used": 0, "set": false}
        ]}})
    }

    #[test]
    fn lists_secrets_by_kind_with_a_line_each() {
        let mut m = Model::new();
        m.take(&listed());
        assert_eq!(m.secrets.len(), 4);
        let now = 1000 + 2 * 3_600_000;
        assert_eq!(m.secrets[0].line(now), "Key or token · used 2 h ago");
        assert_eq!(m.secrets[1].line(now), "you@example.com · github.com");
        assert_eq!(
            m.secrets[2].line(now),
            "Key or token · MCP server openai-tools"
        );
        assert_eq!(m.secrets[3].line(now), "Note · No value yet");
        assert_eq!(m.shown_secrets(), vec![0, 1, 2, 3]);
        m.vault.pill = 2;
        assert_eq!(m.shown_secrets(), vec![0, 2]);
        m.vault.pill = 1;
        assert_eq!(m.shown_secrets(), vec![1]);
        assert_eq!(m.secrets[0].uses[0].agent_name, "Moss");
        // An old list, without kinds, reads as keys with values.
        let old = Secret::of(&json!({"name": "ntnu-password", "sites": [""]}));
        assert!(old.set && old.kind == "key" && old.sites == vec![String::new()]);
    }

    #[test]
    fn shows_a_value_only_once_it_came_and_hides_it_as_the_page_closes() {
        let mut m = Model::new();
        m.take(&listed());
        let f = m.reveal_secret("FIKEN_TOKEN");
        assert_eq!(f["name"], "secret.reveal");
        assert!(m.vault.shown.is_empty());
        m.take(&json!({"t": "result", "id": "app.secret_reveal:FIKEN_TOKEN", "ok": true, "value": {"name": "FIKEN_TOKEN", "value": "fk-1"}}));
        assert_eq!(
            m.vault.shown.get("FIKEN_TOKEN").map(String::as_str),
            Some("fk-1")
        );
        m.hide_secrets();
        assert!(m.vault.shown.is_empty());
        // Gone from the list, it isn't shown, nor open.
        m.vault.shown.insert("Gone".into(), "x".into());
        m.vault.open = Some(Some("Gone".into()));
        m.take(&listed());
        assert!(m.vault.shown.is_empty() && m.vault.open.is_none());
    }

    #[test]
    fn changes_each_field_where_it_is() {
        let mut m = Model::new();
        m.take(&listed());
        let f = m
            .change_secret("GitHub", "username", " ada@example.com ")
            .unwrap();
        assert_eq!(
            f["args"],
            json!({"name": "GitHub", "username": " ada@example.com "})
        );
        assert_eq!(m.secrets[1].username, "ada@example.com");
        assert!(m.change_secret("GitHub", "value", "").is_none());
        let f = m.rename_secret("GitHub", "GITHUB").unwrap();
        assert_eq!(f["args"], json!({"was": "GitHub", "name": "GITHUB"}));
        assert!(m.rename_secret("GitHub", "FIKEN_TOKEN").is_none());
        let f = m
            .add_secret_site("GitHub", "https://Gist.GitHub.com/")
            .unwrap();
        assert_eq!(f["args"]["sites"], json!(["github.com", "gist.github.com"]));
        let f = m.take_secret_use_off("FIKEN_TOKEN", 0).unwrap();
        assert_eq!(f["name"], "secret.use_off");
        assert_eq!(
            f["args"]["use"],
            json!({"agent": "a_1", "how": "env", "place": "", "as": "FIKEN_TOKEN"})
        );
        assert!(m.secrets[0].uses.is_empty());
        let form = Form {
            name: "ROUTER".into(),
            kind: "password".into(),
            value: "hunter22".into(),
            ..Form::default()
        };
        let f = m.new_secret(&form).unwrap();
        assert_eq!(f["args"]["kind"], "password");
        assert_eq!(m.vault.open, Some(Some("ROUTER".into())));
        assert!(m
            .new_secret(&Form {
                name: "X".into(),
                ..Form::default()
            })
            .is_none());
    }

    #[test]
    fn exports_values_only_when_asked_and_imports_what_a_file_has() {
        let mut m = Model::new();
        m.take(&listed());
        assert_eq!(export_title(1), "Export 1 secret");
        assert_eq!(export_title(4), "Export 4 secrets");
        m.vault.export = Some(true);
        let f = m.export_secrets(false);
        assert_eq!(f["name"], "secret.export");
        assert_eq!(f["args"], json!({"values": false}));
        assert!(m.vault.export.is_none());
        m.take(
            &json!({"t": "result", "id": f["id"], "ok": true, "value": {"secrets": [
            {"name": "FIKEN_TOKEN", "kind": "key", "username": "", "sites": [], "note": ""}
        ], "values": false}}),
        );
        let saved = m.vault.to_save.take().unwrap();
        assert_eq!(saved.count, 1);
        let back: Value = serde_json::from_str(&saved.text).unwrap();
        assert_eq!(back["secrets"][0]["name"], "FIKEN_TOKEN");
        // Any other file is refused here.
        assert!(m.import_secrets("notes.txt", "hello").is_none());
        assert_eq!(
            m.notices.last().map(String::as_str),
            Some("notes.txt isn't an export of loom's secrets")
        );
        // An export without values brings none, and one with them brings them.
        let f = m.import_secrets("loom secrets.json", &saved.text).unwrap();
        assert_eq!(f["args"]["values"], false);
        let with = json!({"secrets": [{"name": "STRIPE_KEY", "kind": "key", "value": "sk-1"},
            {"name": "FIKEN_TOKEN", "kind": "key", "value": "fk-2"}], "values": true});
        let f = m
            .import_secrets("loom secrets.json", &with.to_string())
            .unwrap();
        assert_eq!(f["name"], "secret.import");
        assert_eq!(f["args"]["values"], true);
        assert_eq!(f["args"]["secrets"], with["secrets"]);
        m.fetches();
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"added": ["STRIPE_KEY"], "skipped": ["FIKEN_TOKEN"]}}));
        assert_eq!(
            m.vault.imported,
            Some(Imported {
                file: "loom secrets.json".into(),
                added: vec!["STRIPE_KEY".into()],
                skipped: vec!["FIKEN_TOKEN".into()],
            })
        );
        // And the list is read again, with what came in.
        assert!(m.fetches().iter().any(|f| f["name"] == "secret.list"));
    }

    #[test]
    fn an_ask_card_saves_with_the_place_picked() {
        let mut m = Model::new();
        let card = json!({"id": "secret_new_tc_4", "type": "secret_new", "title": "Add your Fiken token",
            "call": "tc_4", "agent": "a_1", "why": "to read this month's invoices", "name": "FIKEN_TOKEN", "kind": "key",
            "offers": [{"agent": "", "how": "env", "place": "", "as": "FIKEN_TOKEN", "words": "In commands"},
                       {"agent": "", "how": "header", "place": "api.fiken.no", "as": "Authorization", "words": "In calls to api.fiken.no"}],
            "state": "asking", "saved": "", "use": ""});
        let Some(c) = Card::of(&card) else {
            panic!("a card")
        };
        let CardBody::SecretNew(a) = &c.body else {
            panic!("an ask card")
        };
        assert_eq!(a.offers, vec!["In commands", "In calls to api.fiken.no"]);
        assert!(m
            .save_asked_secret("tc_4", "FIKEN_TOKEN", "key", "", None)
            .is_none());
        let f = m
            .save_asked_secret("tc_4", "FIKEN_TOKEN", "key", "fk-1", Some(1))
            .unwrap();
        assert_eq!(
            f["args"],
            json!({"call": "tc_4", "name": "FIKEN_TOKEN", "kind": "key", "value": "fk-1", "use": 1})
        );
        assert!(m.vault.asks_sending.contains("tc_4"));
        m.take(&json!({"t": "result", "id": "app.secret_new:tc_4", "ok": false, "error": {"code": "exists", "message": "You keep a secret called FIKEN_TOKEN already: give this one another name."}}));
        assert!(!m.vault.asks_sending.contains("tc_4"));
        assert!(m.vault.asks_errors["tc_4"].starts_with("You keep"));
        let no = m.not_now_asked_secret("tc_4");
        assert_eq!(no["args"], json!({"call": "tc_4", "answer": "not_now"}));
    }

    #[test]
    fn a_first_use_marks_the_secret_in_its_call() {
        let a = json!({"call": "tc_5", "secret": {"name": "FIKEN_TOKEN", "kind": "key", "how": "env", "place": "", "as": "FIKEN_TOKEN",
            "call": "curl -H \"Authorization: Bearer $FIKEN_TOKEN\" https://api.fiken.no"}});
        let u = FirstUse::of(&a).unwrap();
        assert_eq!(
            u.runs(),
            vec![
                ("curl -H \"Authorization: Bearer ".to_string(), false),
                ("$FIKEN_TOKEN".to_string(), true),
                ("\" https://api.fiken.no".to_string(), false),
            ]
        );
        assert_eq!(
            u.note("Moss"),
            "The value goes in as an environment variable. Moss sees ••••• in what the command prints."
        );
        assert!(FirstUse::of(&json!({"call": "tc_6"})).is_none());
        let mut m = Model::new();
        let f = m.allow_secret_use("tc_5", true, false);
        assert_eq!(
            f,
            json!({"t": "approve", "call": "tc_5", "allow": true, "always": false, "once": true, "every": false})
        );
        let f = m.allow_secret_use("tc_5", false, true);
        assert_eq!(f["every"], true);
    }
}
