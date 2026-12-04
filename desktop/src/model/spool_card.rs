//! The card an agent's spool_connect puts in its reply (docs/acp.md, "An agent connects a
//! spool"): Spools' card for the entry, loom's knot tied to its logo, its name, address
//! and the agents it's for, with Sign in. Sign in is `spool.connect`; the instance
//! moves the card along in place, and once it waits for the sign-in, the app that sent
//! Sign in opens the person's browser, as Spools does. Connected, it says how many
//! tools, with Change…, which opens the entry in Spools; failed, why, with Try again.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, CardBody, Model};

/// A key the entry takes, which the person types on the card.
#[derive(Clone, Debug, PartialEq)]
pub struct Secret {
    pub name: String,
    pub label: String,
    pub placeholder: String,
}

/// A T3 loom found for a T3 card: its computer's name, its address, and whether it's
/// on the computer loom runs on.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub address: String,
    pub here: bool,
}

/// A computer a connected T3 reaches (`t3_environment_links`), and whether it answers.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    pub name: String,
    pub reachable: bool,
}

/// The Sign ins on their way, by card id, what the instance said to ones it refused,
/// and the cards whose Sign in this app sent, with their server, whose sign-in opens
/// here once the card waits for it; and on a T3 card, another T3 the person picked from
/// its menu ("" for typing an address in), and the card whose menu is open.
#[derive(Clone, Debug, Default)]
pub struct Pending {
    sending: HashSet<String>,
    errors: HashMap<String, String>,
    waiting: HashMap<String, String>,
    picks: HashMap<String, String>,
    menu: Option<String>,
    /// Connect on an app on its way, as "card\ttoolkit", what the instance said to one
    /// it refused, the cards showing all their apps, and the cards whose Remove is on its way.
    apps_sending: HashSet<String>,
    apps_why: HashMap<String, String>,
    more_apps: HashSet<String>,
    tidying: HashSet<String>,
}

const ANSWER: &str = "app.spool_connect:";
const APP_ANSWER: &str = "app.spool_app:";
const TIDY_ANSWER: &str = "app.spool_tidy:";

/// One of Composio's apps on its card: its toolkit and name, whether the agent asked for
/// it, how it stands (`linking`, `linked`, `failed` or "" before it's asked about), why
/// it failed, and whether its Connect is on its way from here.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub toolkit: String,
    pub name: String,
    pub asked: bool,
    pub status: String,
    pub why: String,
    pub sending: bool,
}

/// What Spools' pane keeps its apps' Connect under, as a card keeps them by its id.
pub fn pane_key(server: &str) -> String {
    format!("pane:{server}")
}

/// Composio's apps as a card, `catalog.list` or an `apps` frame gives them.
pub(super) fn apps_of(v: &Value) -> Vec<App> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|a| App {
            toolkit: s(a, "toolkit"),
            name: match s(a, "name") {
                n if n.is_empty() => s(a, "toolkit"),
                n => n,
            },
            asked: a["asked"] == true,
            status: s(a, "status"),
            why: s(a, "why"),
            sending: false,
        })
        .collect()
}

/// What a sign-in replaced: the person's old servers and their keys nothing else uses.
#[derive(Clone, Debug, PartialEq)]
pub struct Leftovers {
    pub servers: Vec<String>,
    pub secrets: Vec<String>,
}

impl Leftovers {
    /// "2 old servers and 2 keys it replaced", as the card says it.
    pub fn line(&self) -> String {
        let count = |n: usize, one: &str, many: &str| {
            if n == 1 {
                format!("1 {one}")
            } else {
                format!("{n} {many}")
            }
        };
        let servers = count(self.servers.len(), "old server", "old servers");
        if self.secrets.is_empty() {
            format!("{servers} it replaced")
        } else {
            format!(
                "{servers} and {} it replaced",
                count(self.secrets.len(), "key", "keys")
            )
        }
    }

    /// Their names, for the line's tooltip.
    pub fn names(&self) -> String {
        self.servers
            .iter()
            .chain(self.secrets.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// How many of a card's apps show before More apps.
pub const APPS_SHOWN: usize = 4;

/// The key of a T3 card's address field among the cards' fields (`Loom::card_secrets`),
/// after the card's id and a slash; never sent as a secret.
pub const ADDRESS_FIELD: &str = "-address";

/// What a T3 card's chip says for the one picked: its computer's name, and "where loom
/// runs" for one on loom's own computer; its address's host for one loom didn't find.
pub fn chip_of(found: &[Found], picked: &str) -> (String, String) {
    match found.iter().find(|f| f.address == picked) {
        Some(f) if f.here => (f.name.clone(), "where loom runs".into()),
        Some(f) => (f.name.clone(), String::new()),
        None if picked.is_empty() => ("Enter address manually".into(), String::new()),
        None => (short_address(picked), String::new()),
    }
}

/// The card's body, from the instance's `spool_connect` card.
pub(super) fn body_of(v: &Value) -> CardBody {
    let list = |key: &str| {
        v.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    CardBody::SpoolConnect {
        entry: s(v, "entry"),
        name: s(v, "name"),
        icon_svg: s(v, "icon_svg"),
        server: s(v, "server"),
        address: s(v, "address"),
        agents: list("agents").iter().map(|a| s(a, "name")).collect(),
        secrets: list("secrets")
            .iter()
            .map(|x| Secret {
                name: s(x, "name"),
                label: s(x, "label"),
                placeholder: s(x, "placeholder"),
            })
            .collect(),
        state: s(v, "state"),
        said: s(v, "said"),
        tools: list("tools")
            .iter()
            .map(|t| t.as_str().unwrap_or_default().to_string())
            .collect(),
        message: String::new(),
        sending: false,
        error: String::new(),
        found: list("found")
            .iter()
            .map(|f| Found {
                name: s(f, "name"),
                address: s(f, "address"),
                here: s(f, "where") == "here",
            })
            .collect(),
        // The T3 the card signs in to: its fields' address, as Spools' Find takes it.
        picked: s(&v["fields"], "address"),
        manual: v["manual"] == true,
        typing: false,
        menu: false,
        machines: list("machines")
            .iter()
            .map(|m| Machine {
                name: s(m, "name"),
                reachable: m["reachable"] == true,
            })
            .collect(),
        apps: apps_of(&v["apps"]),
        more_apps: false,
        own: v["own"] == true,
        rekey: v["rekey"] == true,
        leftovers: v
            .get("leftovers")
            .filter(|l| l.is_object())
            .map(|l| Leftovers {
                servers: l["servers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect(),
                secrets: l["secrets"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect(),
            }),
        tidying: false,
        page: None,
    }
}

/// What the foot of the card says, beside its button.
#[derive(Clone, Debug, PartialEq)]
pub enum Foot {
    /// Asking: whom it's for, with Sign in.
    For(String),
    /// Being added and tried, or waiting for the browser.
    Connecting,
    SigningIn,
    /// Connected, with how many tools, and Change….
    Connected(usize),
    /// Failed, why, and Try again.
    Failed(String),
}

/// The foot of a card in `state`, for `agents`, with `said` and `tools`, and the
/// refusal the instance gave its last Sign in.
pub fn foot(state: &str, agents: &[String], said: &str, tools: usize, error: &str) -> Foot {
    match state {
        "connecting" => Foot::Connecting,
        "sign_in" if said.is_empty() => Foot::SigningIn,
        "sign_in" | "failed" => Foot::Failed(said.to_string()),
        "connected" => Foot::Connected(tools),
        _ if !error.is_empty() => Foot::Failed(error.to_string()),
        _ => Foot::For(format!("For {}", agents.join(", "))),
    }
}

/// "Connected · 12 tools", as the card says it.
pub fn connected_line(tools: usize) -> String {
    match tools {
        0 => "Connected".into(),
        1 => "Connected · 1 tool".into(),
        n => format!("Connected · {n} tools"),
    }
}

/// The address as the card shows it: the server's, without `https://` and the path
/// loom adds (`/mcp`).
pub fn short_address(address: &str) -> String {
    let bare = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"))
        .unwrap_or(address);
    bare.strip_suffix("/mcp").unwrap_or(bare).to_string()
}

impl Model {
    /// Connect on the app `toolkit` of the Composio card `card` in reply `message`: the
    /// instance answers with the app's link, which opens in the person's browser here.
    pub fn spool_app(&mut self, message: &str, card: &str, toolkit: &str) -> Value {
        let key = format!("{card}\t{toolkit}");
        self.spool.apps_why.remove(&key);
        self.spool.apps_sending.insert(key.clone());
        json!({"t": "cmd", "id": format!("{APP_ANSWER}{key}"), "name": "spool.app", "args": {"message": message, "card": card, "toolkit": toolkit}})
    }

    /// Connect on one of Composio's apps in Spools' pane, for the person's server
    /// `server`: answered as a card's is, its link opening in the browser.
    pub fn spool_pane_app(&mut self, server: &str, toolkit: &str) -> Value {
        let key = format!("{}\t{toolkit}", pane_key(server));
        self.spool.apps_why.remove(&key);
        self.spool.apps_sending.insert(key.clone());
        json!({"t": "cmd", "id": format!("{APP_ANSWER}{key}"), "name": "catalog.app", "args": {"server": server, "toolkit": toolkit}})
    }

    /// Remove, on a card's leftovers.
    pub fn spool_tidy(&mut self, message: &str, card: &str) -> Value {
        self.spool.errors.remove(card);
        self.spool.tidying.insert(card.to_string());
        json!({"t": "cmd", "id": format!("{TIDY_ANSWER}{card}"), "name": "spool.tidy", "args": {"message": message, "card": card}})
    }

    /// Sign in instead, on a card for a Composio server of the person's own whose key
    /// was turned away: the entry's own sign-in, which opens here once it waits for it.
    pub fn spool_sign_in_instead(&mut self, message: &str, card: &str, server: &str) -> Value {
        let mut f = self.spool_sign_in(message, card, server, &[], "");
        f["args"]["own"] = json!(false);
        f
    }

    /// More apps, or fewer, on a card.
    pub fn spool_more_apps(&mut self, card: &str) {
        if !self.spool.more_apps.remove(card) {
            self.spool.more_apps.insert(card.to_string());
        }
    }

    pub(super) fn spool_more_apps_open(&self, card: &str) -> bool {
        self.spool.more_apps.contains(card)
    }

    pub(super) fn spool_tidying(&self, card: &str) -> bool {
        self.spool.tidying.contains(card)
    }

    /// A card's apps as this app has them: Connect on its way, and why one was refused.
    pub(super) fn spool_apps_seen(&self, card: &str, apps: &mut [App]) {
        for a in apps {
            let key = format!("{card}\t{}", a.toolkit);
            a.sending = self.spool.apps_sending.contains(&key);
            if let Some(why) = self.spool.apps_why.get(&key) {
                a.why = why.clone();
            }
        }
    }

    /// The answer to Connect on an app, or to Remove: an app's link opens in the
    /// person's browser; a refusal shows on the card.
    pub(super) fn take_spool_app_answer(&mut self, id: &str, f: &Value) -> bool {
        if let Some(card) = id.strip_prefix(TIDY_ANSWER) {
            self.spool.tidying.remove(card);
            if let Some(e) = f.get("error") {
                self.spool.errors.insert(card.to_string(), s(e, "message"));
            } else {
                self.mcp_stale = true;
            }
            return true;
        }
        let Some(key) = id.strip_prefix(APP_ANSWER) else {
            return false;
        };
        self.spool.apps_sending.remove(key);
        match f.get("error") {
            Some(e) => {
                self.spool.apps_why.insert(key.to_string(), s(e, "message"));
            }
            None => {
                if let Some(link) = f.pointer("/value/link").and_then(Value::as_str) {
                    self.to_browse.push(link.to_string());
                }
            }
        }
        true
    }

    /// Sign in, or Try again, on the spool card `card` in reply `message`, for its
    /// server `server`, with the keys typed on it: the instance connects it, and the
    /// person's browser opens here once it waits for the sign-in.
    pub fn spool_sign_in(
        &mut self,
        message: &str,
        card: &str,
        server: &str,
        secrets: &[(String, String)],
        address: &str,
    ) -> Value {
        self.spool.errors.remove(card);
        self.spool.sending.insert(card.to_string());
        self.spool.menu = None;
        self.spool
            .waiting
            .insert(card.to_string(), server.to_string());
        let secrets: serde_json::Map<String, Value> = secrets
            .iter()
            .filter(|(name, _)| name != ADDRESS_FIELD)
            .map(|(name, value)| (name.clone(), json!(value)))
            .collect();
        let mut args = json!({"message": message, "card": card, "secrets": secrets});
        if !address.trim().is_empty() {
            args["address"] = json!(address.trim());
        }
        json!({"t": "cmd", "id": format!("{ANSWER}{card}"), "name": "spool.connect", "args": args})
    }

    /// The T3 a T3 card signs in to, as the card has it (`card_pick`) or as the person
    /// picked here, and whether its address is typed in: a card with none found
    /// (`manual`), or "Enter address manually…" picked from the menu.
    pub fn spool_pick(&self, card: &str, card_pick: &str, manual: bool) -> (String, bool) {
        match self.spool.picks.get(card) {
            Some(a) if a.is_empty() => (String::new(), true),
            Some(a) => (a.clone(), false),
            None => (card_pick.to_string(), manual),
        }
    }

    /// Another T3 picked from a T3 card's menu, or "" for typing its address in.
    pub fn spool_pick_set(&mut self, card: &str, address: &str) {
        self.spool
            .picks
            .insert(card.to_string(), address.to_string());
        self.spool.menu = None;
        self.spool.errors.remove(card);
    }

    /// Opens a T3 card's menu, or closes it when it's open.
    pub fn spool_menu_toggle(&mut self, card: &str) {
        self.spool.menu = match self.spool.menu.take() {
            Some(open) if open == card => None,
            _ => Some(card.to_string()),
        };
    }

    pub fn spool_menu_close(&mut self) {
        self.spool.menu = None;
    }

    pub fn spool_menu_open(&self, card: &str) -> bool {
        self.spool.menu.as_deref() == Some(card)
    }

    /// Sign in's answer: the card's own changes say how it goes, a connect already
    /// waiting for the sign-in opens the browser now, and a refusal shows on the card.
    pub(super) fn take_spool_answer(&mut self, id: &str, f: &Value) -> bool {
        let Some(card) = id.strip_prefix(ANSWER) else {
            return false;
        };
        self.spool.sending.remove(card);
        if let Some(e) = f.get("error") {
            self.spool.waiting.remove(card);
            self.spool.errors.insert(card.to_string(), s(e, "message"));
        } else if f["value"]["connect"]["step"] == "sign_in" {
            if let Some(server) = self.spool.waiting.remove(card) {
                self.spool_sign_ins.push(server);
            }
        }
        true
    }

    /// A spool card as the instance sent it: once one this app signed in from waits for
    /// the sign-in, its server's sign-in opens here, once.
    pub(super) fn spool_seen(&mut self, card: &Value) {
        if s(card, "type") != "spool_connect" {
            return;
        }
        let id = s(card, "id");
        match s(card, "state").as_str() {
            "sign_in" => {
                if let Some(server) = self.spool.waiting.remove(&id) {
                    self.spool_sign_ins.push(server);
                }
            }
            "connected" | "failed" => {
                self.spool.waiting.remove(&id);
                // Spools and an agent's servers show it as it is now.
                self.mcp_stale = true;
            }
            _ => {}
        }
    }

    /// Each spool card in a message the instance sent.
    pub(super) fn spool_cards_in(&mut self, message: &Value) {
        if let Some(blocks) = message.get("blocks").and_then(Value::as_array) {
            for b in blocks {
                if let Some(c) = b.get("card") {
                    self.spool_seen(c);
                }
            }
        }
    }

    /// Whether Sign in on card `card` is on its way, and what the instance said to the
    /// last one it refused.
    pub(super) fn spool_sending(&self, card: &str) -> (bool, String) {
        (
            self.spool.sending.contains(card),
            self.spool.errors.get(card).cloned().unwrap_or_default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Card;

    fn card(state: &str) -> Value {
        json!({"id": "spool_tc_9", "type": "spool_connect", "title": "Connect T3 Code", "call": "tc_9",
               "entry": "t3", "name": "T3 Code", "server": "t3-vps", "address": "https://vps.example.com:8444/mcp",
               "agents": [{"id": "a_1", "name": "Casper"}], "secrets": [], "state": state, "said": "", "tools": ["a", "b"]})
    }

    #[test]
    fn reads_the_card() {
        let c = Card::of(&card("asking")).unwrap();
        let CardBody::SpoolConnect {
            name,
            server,
            agents,
            tools,
            ..
        } = c.body
        else {
            panic!("a spool card");
        };
        assert_eq!(
            (name.as_str(), server.as_str(), agents, tools.len()),
            ("T3 Code", "t3-vps", vec!["Casper".to_string()], 2)
        );
    }

    #[test]
    fn says_how_it_stands() {
        let agents = vec!["Casper".to_string()];
        assert_eq!(
            foot("asking", &agents, "", 0, ""),
            Foot::For("For Casper".into())
        );
        assert_eq!(foot("connecting", &agents, "", 0, ""), Foot::Connecting);
        assert_eq!(foot("sign_in", &agents, "", 0, ""), Foot::SigningIn);
        assert_eq!(
            foot("failed", &agents, "The address didn't answer.", 0, ""),
            Foot::Failed("The address didn't answer.".into())
        );
        assert_eq!(foot("connected", &agents, "", 12, ""), Foot::Connected(12));
        assert_eq!(connected_line(12), "Connected · 12 tools");
        assert_eq!(
            short_address("https://vps.example.com:8444/mcp"),
            "vps.example.com:8444"
        );
    }

    #[test]
    fn opens_the_sign_in_once_the_card_waits_for_it() {
        let mut m = Model::default();
        let f = m.spool_sign_in("msg_1", "spool_tc_9", "t3-vps", &[], "");
        assert_eq!(f["name"], "spool.connect");
        assert_eq!(f["args"]["card"], "spool_tc_9");
        assert!(m.spool_sending("spool_tc_9").0);
        m.take(&json!({"t": "result", "id": f["id"], "ok": true, "value": {"connect": {"step": "adding"}}}));
        assert!(m.spool_sign_ins.is_empty());
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card("connecting")}));
        assert!(m.spool_sign_ins.is_empty());
        m.take(&json!({"t": "event", "seq": 1, "kind": "message.updated", "conversation": "c_1",
                       "message": {"id": "msg_1", "conversation": "c_1", "role": "agent", "at": 1, "blocks": [{"kind": "card", "card": card("sign_in")}]}}));
        assert_eq!(m.spool_sign_ins, vec!["t3-vps".to_string()]);
        m.take(&json!({"t": "card", "run": "run_1", "message": "msg_1", "block": 0, "card": card("sign_in")}));
        assert_eq!(m.spool_sign_ins.len(), 1);
    }

    #[test]
    fn a_t3_card_picks_from_what_loom_found() {
        let mut v = card("asking");
        v["found"] = json!([
            {"address": "https://vps.ts.net:8444", "name": "aaen-vps", "where": "here", "server": "t3-aaen-vps"},
            {"address": "https://pc.ts.net", "name": "iPod_2GB", "where": "tailnet", "server": "t3-ipod2gb"}
        ]);
        v["fields"] = json!({"address": "https://vps.ts.net:8444"});
        v["machines"] =
            json!([{"name": "Elliot's MacBook Pro", "environment": "e1", "reachable": true}]);
        let CardBody::SpoolConnect {
            found,
            picked,
            manual,
            machines,
            ..
        } = Card::of(&v).unwrap().body
        else {
            panic!("a spool card");
        };
        assert_eq!(
            (found.len(), picked.as_str(), manual),
            (2, "https://vps.ts.net:8444", false)
        );
        assert_eq!(machines[0].name, "Elliot's MacBook Pro");
        assert_eq!(
            chip_of(&found, &picked),
            ("aaen-vps".to_string(), "where loom runs".to_string())
        );
        assert_eq!(chip_of(&found, "https://pc.ts.net").1, "");
        // Another picked from the menu, then the address typed in instead.
        let mut m = Model::default();
        m.spool_menu_toggle("spool_tc_9");
        assert!(m.spool_menu_open("spool_tc_9"));
        m.spool_pick_set("spool_tc_9", "https://pc.ts.net");
        assert!(!m.spool_menu_open("spool_tc_9"));
        assert_eq!(
            m.spool_pick("spool_tc_9", &picked, false),
            ("https://pc.ts.net".to_string(), false)
        );
        m.spool_pick_set("spool_tc_9", "");
        assert_eq!(
            m.spool_pick("spool_tc_9", &picked, false),
            (String::new(), true)
        );
        // Sign in sends the pick; the address field is never a secret.
        let f = m.spool_sign_in(
            "msg_1",
            "spool_tc_9",
            "t3-aaen-vps",
            &[(ADDRESS_FIELD.to_string(), "https://mac.ts.net".to_string())],
            "https://mac.ts.net",
        );
        assert_eq!(f["args"]["address"], "https://mac.ts.net");
        assert_eq!(f["args"]["secrets"], json!({}));
    }

    #[test]
    fn a_refusal_shows_on_the_card() {
        let mut m = Model::default();
        let f = m.spool_sign_in("msg_1", "spool_tc_9", "t3-vps", &[], "");
        m.take(&json!({"t": "result", "id": f["id"], "ok": false, "error": {"code": "bad_request", "message": "Fill in Token first."}}));
        assert_eq!(
            m.spool_sending("spool_tc_9"),
            (false, "Fill in Token first.".to_string())
        );
    }
}
