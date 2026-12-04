//! The component shop (docs/weft-spec.md, "The component shop"; protocol.md, "The component
//! shop"): Spools' Shop tab, its search, pills and tiles and the package opened beside them;
//! Publish…, which links this loom to the person's shop account the first time; and the
//! install and publish cards an agent puts in its reply, and the link card publish_component
//! puts in instead while this loom isn't linked. The instance asks the shop and draws each
//! example as a view; this keeps what came and says what to send.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde_json::{json, Value};

use super::{ago, now_ms, s, CardBody, Model};
use crate::weft::View;

const SEARCH: &str = "app.shop_search";
const MORE: &str = "app.shop_more";
const PACKAGE: &str = "app.shop_package";
const INSTALL: &str = "app.shop_install:";
const REMOVE: &str = "app.shop_remove:";
const REPORT: &str = "app.shop_report:";
const ACCOUNT: &str = "app.shop_account";
const LINK: &str = "app.shop_link";
const COMPONENTS: &str = "app.shop_components";
const PREPARE: &str = "app.shop_prepare";
const PUBLISH: &str = "app.shop_publish";
const ANSWER: &str = "app.shop_answer:";
const LINK_CARD: &str = "app.shop_card_link:";

/// The licences Publish… offers.
pub const LICENSES: [&str; 5] = ["MIT", "Apache-2.0", "BSD-3-Clause", "MPL-2.0", "GPL-3.0"];

/// A view as the instance drew it, for a tile, the pane, Publish… or a card.
pub fn view_of(v: &Value) -> Option<Arc<View>> {
    View::of(v).map(Arc::new)
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|xs| {
            xs.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Examples as the instance drew them: each name and its view.
fn examples_of(v: Option<&Value>) -> Vec<(String, Option<Arc<View>>)> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|e| (s(e, "name"), e.get("view").and_then(view_of)))
        .collect()
}

/// A count as a tile says it: 860, 1.2k, 41k.
pub fn installs_short(n: i64) -> String {
    match n {
        n if n < 1000 => n.to_string(),
        n if n < 10_000 => {
            let tenths = (n + 50) / 100;
            if tenths % 10 == 0 {
                format!("{}k", tenths / 10)
            } else {
                format!("{}.{}k", tenths / 10, tenths % 10)
            }
        }
        n => format!("{}k", (n + 500) / 1000),
    }
}

/// A count in full, with commas: 1,204.
pub fn thousands(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// What a package does beyond drawing, as its tile's corner shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Tables,
    Actions,
    Logic,
}

/// A package as the shop lists it (`shop.search`), or as `shop.package` gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Package {
    /// AUTHOR/NAME.
    pub name: String,
    pub author: String,
    pub verified: bool,
    pub version: String,
    pub description: String,
    pub categories: Vec<String>,
    /// What it can do, a line each, in the shop's words.
    pub can_do: Vec<String>,
    /// `read`, `write` or `none`.
    pub data: String,
    pub actions: bool,
    pub logic: bool,
    pub installs: i64,
    pub updated: i64,
    pub components: Vec<String>,
    /// Its first example, drawn.
    pub preview: Option<Arc<View>>,
    /// The version the person has, or "".
    pub installed: String,
}

impl Package {
    pub fn of(v: &Value) -> Package {
        let caps = v.get("capabilities").or_else(|| v.get("caps"));
        Package {
            name: s(v, "name"),
            author: s(v, "author"),
            verified: v["verified"] == true,
            version: s(v, "version"),
            description: s(v, "description"),
            categories: strings(v.get("categories")),
            can_do: strings(v.get("can_do")),
            data: caps.map(|c| s(c, "data")).unwrap_or_default(),
            actions: caps
                .and_then(|c| c.get("actions"))
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty()),
            logic: caps.is_some_and(|c| c["logic"] == true),
            installs: v.get("installs").and_then(Value::as_i64).unwrap_or(0),
            updated: v.get("updated").and_then(Value::as_i64).unwrap_or(0),
            components: strings(v.get("components")),
            preview: v.pointer("/preview/view").and_then(view_of),
            installed: s(v, "installed"),
        }
    }

    /// Its name without its author's: `finance-cards`.
    pub fn short(&self) -> &str {
        self.name
            .split_once('/')
            .map_or(self.name.as_str(), |(_, n)| n)
    }

    /// The most it does beyond drawing: its tables first, then its buttons, then logic.
    pub fn does(&self) -> Option<Does> {
        if self.data == "read" || self.data == "write" {
            Some(Does::Tables)
        } else if self.actions {
            Some(Does::Actions)
        } else if self.logic {
            Some(Does::Logic)
        } else {
            None
        }
    }

    /// Its tile's line: "acme · 1.2k installs".
    pub fn line(&self) -> String {
        let installs = if self.installs == 1 {
            "1 install".to_string()
        } else {
            format!("{} installs", installs_short(self.installs))
        };
        format!("{} · {installs}", self.author)
    }
}

/// Two letters for a package's mark: `finance-cards` is FC, `poll` PO.
pub fn initials(name: &str) -> String {
    let short = name.split_once('/').map_or(name, |(_, n)| n);
    let words: Vec<&str> = short.split(['-', '_']).filter(|w| !w.is_empty()).collect();
    let letters: String = if words.len() >= 2 {
        words
            .iter()
            .take(2)
            .filter_map(|w| w.chars().next())
            .collect()
    } else {
        short.chars().take(2).collect()
    };
    letters.to_uppercase()
}

/// A package opened beside the tiles, as `shop.package` gave it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub package: Package,
    pub license: String,
    pub examples: Vec<(String, Option<Arc<View>>)>,
    pub versions: usize,
}

impl Detail {
    fn of(v: &Value) -> Detail {
        Detail {
            package: Package::of(v),
            license: s(v, "license"),
            examples: examples_of(v.get("examples")),
            versions: v
                .get("versions")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        }
    }

    /// "3 days ago · 3 versions", for Updated.
    pub fn updated(&self) -> String {
        let when = if self.package.updated > 0 {
            ago(now_ms() - self.package.updated)
        } else {
            String::new()
        };
        let versions = match self.versions {
            0 => String::new(),
            1 => "1 version".to_string(),
            n => format!("{n} versions"),
        };
        [when, versions]
            .into_iter()
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// The package picked: its name, what `shop.package` gave, the example shown, the preview's
/// light or dark picked here (none follows the app), and Report….
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened {
    pub name: String,
    pub detail: Option<Detail>,
    pub error: Option<String>,
    pub example: usize,
    pub dark: Option<bool>,
    /// Report… open, for a reason.
    pub reporting: bool,
    pub reported: bool,
    /// Why an install, a removal or a report was refused.
    pub said: Option<String>,
    asked: String,
}

/// Where Publish… is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Editing,
    /// Publish was pressed before this loom was linked: loom.rip has its code, and it goes
    /// once the person says yes there.
    Linking,
    Sending,
    /// The shop's answer: live, or waiting for its review, and why.
    Done {
        live: bool,
        line: String,
    },
    Failed(String),
}

/// The package as it would be published, from `shop.prepare`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prepared {
    pub name: String,
    pub can_do: Vec<String>,
    pub examples: Vec<(String, Option<Arc<View>>)>,
    pub problems: Vec<String>,
}

/// Publish…: the person's saved components and those ticked, what they fill in, and the
/// package as it would be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Publish {
    pub components: Vec<String>,
    /// The saved components have come.
    pub listed: bool,
    pub picked: Vec<String>,
    pub name: String,
    pub version: String,
    pub license: String,
    pub description: String,
    pub categories: Vec<String>,
    pub prepared: Option<Prepared>,
    pub stage: Stage,
    /// Edit… on a card: the reply it's in and its id. Publish answers it.
    pub card: Option<(String, String)>,
    asked: String,
}

impl Publish {
    /// What `shop.prepare`, `shop.publish` and a card's edit take.
    pub fn fields(&self) -> Value {
        let mut f = json!({
            "components": self.picked,
            "name": self.name.trim(),
            "version": self.version.trim(),
            "license": self.license,
            "description": self.description.trim(),
            "categories": self.categories,
        });
        if self.version.trim().is_empty() {
            f["version"] = json!("1.0.0");
        }
        f
    }

    /// Whether Publish can be pressed: components ticked, a name and a description, and
    /// nothing the checks would refuse.
    pub fn ready(&self) -> bool {
        !self.picked.is_empty()
            && !self.name.trim().is_empty()
            && !self.description.trim().is_empty()
            && self
                .prepared
                .as_ref()
                .is_some_and(|p| p.problems.is_empty())
            && matches!(self.stage, Stage::Editing | Stage::Failed(_))
    }
}

/// The shop as the model keeps it.
#[derive(Default)]
pub struct Shop {
    /// The Shop tab has been opened, so `shop.changed` brings it up to date.
    pub loaded: bool,
    pub came: bool,
    pub error: Option<String>,
    pub query: String,
    /// The category pill picked; none is All.
    pub category: Option<String>,
    /// New, rather than Popular.
    pub new_first: bool,
    pub packages: Vec<Package>,
    pub categories: Vec<String>,
    /// Where the next page starts, when there's more.
    pub next: Option<i64>,
    asked: String,
    more: String,
    pub open: Option<Opened>,
    /// Installs and removals on their way, by package.
    pub busy: HashSet<String>,
    /// The shop handle this loom is linked to, or "".
    pub author: String,
    /// loom.rip's page for the code while a link waits for the person's yes there, and
    /// the code as loom.rip shows it: KQ4M-7TXD.
    pub linking: Option<String>,
    pub code: String,
    /// How the link that waits stands, in the instance's words, and whether that's a
    /// problem (signing in on loom.rip isn't open, or the shop couldn't be reached).
    pub link_said: String,
    pub link_bad: bool,
    pub publish: Option<Publish>,
    /// Cards' answers on their way, by card id, and what the instance said to one it
    /// refused.
    sending: HashSet<String>,
    refused: HashMap<String, String>,
    /// Link cards' answers on their way: which button, by card id.
    link_sending: HashMap<String, String>,
    pub(super) stale: bool,
}

/// An agent's `install_component` card (`shop_install`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstallCard {
    pub call: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub verified: bool,
    pub can_do: Vec<String>,
    pub components: Vec<String>,
    pub preview: Option<Arc<View>>,
    pub state: String,
    pub said: String,
    /// The reply it's in, its answer on its way, and why it was refused.
    pub message: String,
    pub sending: bool,
    pub refused: String,
}

/// An agent's `publish_component` card (`shop_publish`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PublishCard {
    pub call: String,
    /// The package as `shop.prepare` gives it, for Edit….
    pub package: Value,
    pub name: String,
    pub version: String,
    pub license: String,
    pub description: String,
    pub components: Vec<String>,
    pub can_do: Vec<String>,
    pub previews: Vec<(String, Option<Arc<View>>)>,
    pub state: String,
    pub said: String,
    pub message: String,
    pub sending: bool,
    pub refused: String,
}

/// The card publish_component puts in an agent's reply while this loom isn't linked to the
/// shop (`shop_link`): how the link stands, in the instance's words, and the code while one
/// waits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkCard {
    pub call: String,
    /// `start`, `waiting`, `linked`, or what's in the way: `closed`, `unavailable`,
    /// `refused`, `expired` or `banned`.
    pub state: String,
    pub said: String,
    /// As loom.rip shows it, KQ4M-7TXD, while it waits.
    pub code: String,
    pub message: String,
    /// Which button's answer is on its way (`open` or `check`), and why it was refused.
    pub sending: String,
    pub refused: String,
}

impl LinkCard {
    /// Whether the line says what's in the way, in red.
    pub fn failed(&self) -> bool {
        matches!(
            self.state.as_str(),
            "closed" | "unavailable" | "refused" | "expired" | "banned"
        )
    }

    /// Its buttons, each its label, what it answers and whether it's the main one: Check
    /// again and Open loom.rip while it isn't linked; Try again when the shop couldn't be
    /// reached; Get a new code once one ended; none once it's linked.
    pub fn buttons(&self) -> Vec<(&'static str, &'static str, bool)> {
        match self.state.as_str() {
            "start" | "waiting" => vec![
                ("Check again", "check", false),
                ("Open loom.rip", "open", true),
            ],
            "closed" => vec![("Check again", "check", false)],
            "unavailable" => vec![("Try again", "open", true)],
            "refused" | "expired" | "banned" => vec![("Get a new code", "open", true)],
            _ => Vec::new(),
        }
    }
}

/// The `shop_link` card's body.
pub(super) fn link_of(v: &Value) -> CardBody {
    CardBody::ShopLink(Box::new(LinkCard {
        call: s(v, "call"),
        state: s(v, "state"),
        said: s(v, "said"),
        code: s(v, "code"),
        ..LinkCard::default()
    }))
}

/// The `shop_install` card's body.
pub(super) fn install_of(v: &Value) -> CardBody {
    CardBody::ShopInstall(Box::new(InstallCard {
        call: s(v, "call"),
        name: s(v, "name"),
        version: s(v, "version"),
        description: s(v, "description"),
        author: s(v, "author"),
        verified: v["verified"] == true,
        can_do: strings(v.get("can_do")),
        components: strings(v.get("components")),
        preview: v.get("preview").and_then(view_of),
        state: s(v, "state"),
        said: s(v, "said"),
        ..InstallCard::default()
    }))
}

/// The `shop_publish` card's body.
pub(super) fn publish_of(v: &Value) -> CardBody {
    let pkg = v.get("package").cloned().unwrap_or(Value::Null);
    CardBody::ShopPublish(Box::new(PublishCard {
        call: s(v, "call"),
        name: s(&pkg, "name"),
        version: s(&pkg, "version"),
        license: s(&pkg, "license"),
        description: s(&pkg, "description"),
        components: strings(pkg.get("components")),
        can_do: strings(pkg.get("can_do")),
        previews: examples_of(v.get("previews")),
        state: s(v, "state"),
        said: s(v, "said"),
        package: pkg,
        ..PublishCard::default()
    }))
}

/// A refusal's words.
fn refusal(f: &Value) -> Option<String> {
    f.get("error").map(|e| s(e, "message"))
}

fn code(f: &Value) -> String {
    f.get("error").map(|e| s(e, "code")).unwrap_or_default()
}

impl Model {
    /// The Shop tab opened: what the shop has, and whose this loom is there.
    pub fn open_shop(&mut self) -> Vec<Value> {
        self.shop.loaded = true;
        let mut out = vec![self.shop_account()];
        if !self.shop.came {
            out.push(self.shop_search());
        }
        out
    }

    /// `shop.search` for what's typed, the pill and the order, whose answer is the only
    /// one taken.
    pub fn shop_search(&mut self) -> Value {
        let id = self.id(SEARCH);
        self.shop.asked = id.clone();
        self.shop.more.clear();
        let mut args = json!({"query": self.shop.query});
        if let Some(c) = &self.shop.category {
            args["category"] = json!(c);
        }
        if self.shop.new_first {
            args["sort"] = json!("new");
        }
        json!({"t": "cmd", "id": id, "name": "shop.search", "args": args})
    }

    /// What's typed in the search, once typing pauses.
    pub fn shop_query(&mut self, query: &str) -> Option<Value> {
        let query = query.trim();
        if self.shop.query == query {
            return None;
        }
        self.shop.query = query.to_string();
        Some(self.shop_search())
    }

    /// A pill picked: a category, or All.
    pub fn shop_pill(&mut self, category: Option<String>) -> Value {
        self.shop.category = category;
        self.shop_search()
    }

    /// Popular or New.
    pub fn shop_order(&mut self, new_first: bool) -> Value {
        self.shop.new_first = new_first;
        self.shop_search()
    }

    /// The next page, when there's more and it isn't asked for already.
    pub fn shop_more(&mut self) -> Option<Value> {
        let next = self.shop.next?;
        if !self.shop.more.is_empty() {
            return None;
        }
        let id = self.id(MORE);
        self.shop.more = id.clone();
        let mut args = json!({"query": self.shop.query, "offset": next});
        if let Some(c) = &self.shop.category {
            args["category"] = json!(c);
        }
        if self.shop.new_first {
            args["sort"] = json!("new");
        }
        Some(json!({"t": "cmd", "id": id, "name": "shop.search", "args": args}))
    }

    /// A package opened beside the tiles.
    pub fn shop_open(&mut self, name: &str) -> Value {
        let id = self.id(PACKAGE);
        self.shop.open = Some(Opened {
            name: name.to_string(),
            asked: id.clone(),
            ..Opened::default()
        });
        json!({"t": "cmd", "id": id, "name": "shop.package", "args": {"name": name}})
    }

    pub fn shop_close(&mut self) {
        self.shop.open = None;
    }

    /// An example tab picked in the package's preview.
    pub fn shop_example(&mut self, n: usize) {
        if let Some(o) = self.shop.open.as_mut() {
            o.example = n;
        }
    }

    /// The preview's light or dark.
    pub fn shop_scheme(&mut self, dark: bool) {
        if let Some(o) = self.shop.open.as_mut() {
            o.dark = Some(dark);
        }
    }

    /// A package as the tiles have it, or as it's open.
    pub fn shop_package(&self, name: &str) -> Option<&Package> {
        self.shop
            .open
            .as_ref()
            .and_then(|o| o.detail.as_ref())
            .map(|d| &d.package)
            .filter(|p| p.name == name)
            .or_else(|| self.shop.packages.iter().find(|p| p.name == name))
    }

    pub fn shop_install(&mut self, name: &str) -> Value {
        self.shop.busy.insert(name.to_string());
        if let Some(o) = self.shop.open.as_mut() {
            o.said = None;
        }
        json!({"t": "cmd", "id": format!("{INSTALL}{name}"), "name": "shop.install", "args": {"name": name}})
    }

    pub fn shop_remove(&mut self, name: &str) -> Value {
        self.shop.busy.insert(name.to_string());
        if let Some(o) = self.shop.open.as_mut() {
            o.said = None;
        }
        json!({"t": "cmd", "id": format!("{REMOVE}{name}"), "name": "shop.remove", "args": {"name": name}})
    }

    /// Report… opened or put away.
    pub fn shop_reporting(&mut self, on: bool) {
        if let Some(o) = self.shop.open.as_mut() {
            o.reporting = on;
            o.said = None;
        }
    }

    pub fn shop_report(&mut self, name: &str, reason: &str) -> Option<Value> {
        let reason = reason.trim();
        if reason.is_empty() {
            return None;
        }
        let version = self
            .shop_package(name)
            .map(|p| p.version.clone())
            .unwrap_or_default();
        Some(
            json!({"t": "cmd", "id": format!("{REPORT}{name}"), "name": "shop.report", "args": {"name": name, "version": version, "reason": reason}}),
        )
    }

    pub fn shop_account(&mut self) -> Value {
        json!({"t": "cmd", "id": self.id(ACCOUNT), "name": "shop.account"})
    }

    /// Publish…, from the Shop tab, or from Edit… on an agent's card with its package
    /// filled in.
    pub fn publish_open(&mut self, card: Option<(String, String, Value)>) -> Vec<Value> {
        let mut p = Publish {
            version: "1.0.0".into(),
            license: "MIT".into(),
            ..Publish::default()
        };
        if let Some((message, card_id, pkg)) = card {
            p.picked = strings(pkg.get("components"));
            let name = s(&pkg, "name");
            p.name = name
                .split_once('/')
                .map_or(name.clone(), |(_, n)| n.to_string());
            p.version = s(&pkg, "version");
            p.license = s(&pkg, "license");
            p.description = s(&pkg, "description");
            p.categories = strings(pkg.get("categories"));
            p.card = Some((message, card_id));
        }
        self.shop.publish = Some(p);
        let mut out = vec![
            json!({"t": "cmd", "id": self.id(COMPONENTS), "name": "shop.components"}),
            self.shop_account(),
        ];
        out.extend(self.publish_prepare());
        out
    }

    pub fn publish_close(&mut self) {
        self.shop.publish = None;
    }

    /// A component ticked or unticked.
    pub fn publish_tick(&mut self, component: &str) -> Option<Value> {
        let p = self.shop.publish.as_mut()?;
        match p.picked.iter().position(|c| c == component) {
            Some(i) => {
                p.picked.remove(i);
            }
            None => p.picked.push(component.to_string()),
        }
        self.publish_prepare()
    }

    /// A category picked or unpicked; three at most, as the shop takes.
    pub fn publish_category(&mut self, category: &str) -> Option<Value> {
        let p = self.shop.publish.as_mut()?;
        match p.categories.iter().position(|c| c == category) {
            Some(i) => {
                p.categories.remove(i);
            }
            None if p.categories.len() < 3 => p.categories.push(category.to_string()),
            None => return None,
        }
        self.publish_prepare()
    }

    /// What's typed in one of Publish…'s fields.
    pub fn publish_field(&mut self, field: &str, value: &str) {
        let Some(p) = self.shop.publish.as_mut() else {
            return;
        };
        let to = match field {
            "name" => &mut p.name,
            "version" => &mut p.version,
            "license" => &mut p.license,
            _ => &mut p.description,
        };
        *to = value.to_string();
        if matches!(p.stage, Stage::Failed(_)) {
            p.stage = Stage::Editing;
        }
    }

    /// `shop.prepare` for what Publish… has, once it has components and a name.
    pub fn publish_prepare(&mut self) -> Option<Value> {
        let fields = {
            let p = self.shop.publish.as_ref()?;
            if p.picked.is_empty() || p.name.trim().is_empty() {
                return None;
            }
            p.fields()
        };
        let id = self.id(PREPARE);
        if let Some(p) = self.shop.publish.as_mut() {
            p.asked = id.clone();
        }
        Some(json!({"t": "cmd", "id": id, "name": "shop.prepare", "args": fields}))
    }

    /// Publish pressed: what Publish… has goes to the shop, or answers the card it was
    /// opened from. Before this loom is linked it asks for a code first, and loom.rip
    /// opens to say yes; it goes once the person has.
    pub fn publish_send(&mut self) -> Vec<Value> {
        let linked = !self.shop.author.is_empty();
        let Some(p) = self.shop.publish.as_mut() else {
            return Vec::new();
        };
        if !linked {
            p.stage = Stage::Linking;
            return vec![json!({"t": "cmd", "id": self.id(LINK), "name": "shop.link"})];
        }
        p.stage = Stage::Sending;
        let fields = p.fields();
        match p.card.clone() {
            Some((message, card)) => {
                self.shop.sending.insert(card.clone());
                vec![
                    json!({"t": "cmd", "id": format!("{PUBLISH}:{card}"), "name": "shop.publish_answer", "args": {"message": message, "card": card, "answer": "publish", "package": fields}}),
                ]
            }
            None => vec![
                json!({"t": "cmd", "id": self.id(PUBLISH), "name": "shop.publish", "args": fields}),
            ],
        }
    }

    /// Open again, while a link waits: loom.rip's page for the code once more.
    pub fn publish_link_again(&mut self) {
        if let Some(code) = self.shop.linking.clone() {
            self.to_browse.push(code);
        }
    }

    /// Install or Not now on an install card, Publish or Not now on a publish card.
    pub fn shop_card_answer(
        &mut self,
        message: &str,
        card: &str,
        kind: &str,
        answer: &str,
    ) -> Value {
        self.shop.sending.insert(card.to_string());
        self.shop.refused.remove(card);
        let name = if kind == "install" {
            "shop.install_answer"
        } else {
            "shop.publish_answer"
        };
        json!({"t": "cmd", "id": format!("{ANSWER}{card}"), "name": name, "args": {"message": message, "card": card, "answer": answer}})
    }

    /// Open loom.rip (`open`) or Check again (`check`) on a link card. The instance answers
    /// Open loom.rip with loom.rip's page for the code, which opens in the browser.
    pub fn shop_link_answer(&mut self, message: &str, card: &str, answer: &str) -> Value {
        self.shop
            .link_sending
            .insert(card.to_string(), answer.to_string());
        self.shop.refused.remove(card);
        json!({"t": "cmd", "id": format!("{LINK_CARD}{card}"), "name": "shop.link_answer", "args": {"message": message, "card": card, "answer": answer}})
    }

    /// Each shop card in the chat with the reply it's in, its answer on its way, and why
    /// it was refused.
    pub(super) fn shop_card_seen(&self, reply: &str, card: &str, body: &mut CardBody) {
        let sending = self.shop.sending.contains(card);
        let refused = self.shop.refused.get(card).cloned().unwrap_or_default();
        match body {
            CardBody::ShopLink(c) => {
                c.message = reply.to_string();
                c.sending = self
                    .shop
                    .link_sending
                    .get(card)
                    .cloned()
                    .unwrap_or_default();
                c.refused = refused;
            }
            CardBody::ShopInstall(c) => {
                c.message = reply.to_string();
                c.sending = sending && c.state == "asking";
                c.refused = refused;
            }
            CardBody::ShopPublish(c) => {
                c.message = reply.to_string();
                c.sending = sending && c.state == "asking";
                c.refused = refused;
            }
            _ => {}
        }
    }

    /// The answers to the shop's commands; whether `id` was one.
    pub(super) fn shop_result(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with("app.shop_") {
            return false;
        }
        let v = f.get("value").cloned().unwrap_or(Value::Null);
        let error = refusal(f);
        if let Some(card) = id.strip_prefix(LINK_CARD) {
            self.shop.link_sending.remove(card);
            match error {
                Some(e) => {
                    self.shop.refused.insert(card.to_string(), e);
                }
                None => {
                    let url = s(&v, "url");
                    if !url.is_empty() {
                        self.to_browse.push(url);
                    }
                }
            }
            return true;
        }
        if id.starts_with(SEARCH) {
            if self.shop.asked != id {
                return true;
            }
            match error {
                Some(e) => {
                    self.shop.error = Some(e);
                    self.shop.came = !self.shop.packages.is_empty();
                }
                None => {
                    self.shop.packages = packages_of(&v);
                    let cats = strings(v.get("categories"));
                    if !cats.is_empty() {
                        self.shop.categories = cats;
                    }
                    self.shop.next = v.get("next").and_then(Value::as_i64);
                    self.shop.error = None;
                    self.shop.came = true;
                }
            }
        } else if id.starts_with(MORE) {
            if self.shop.more != id {
                return true;
            }
            self.shop.more.clear();
            if error.is_none() {
                let more = packages_of(&v);
                for p in more {
                    if !self.shop.packages.iter().any(|q| q.name == p.name) {
                        self.shop.packages.push(p);
                    }
                }
                self.shop.next = v.get("next").and_then(Value::as_i64);
            }
        } else if id.starts_with(PACKAGE) {
            if let Some(o) = self.shop.open.as_mut().filter(|o| o.asked == id) {
                match error {
                    Some(e) => o.error = Some(e),
                    None => {
                        let d = Detail::of(&v);
                        if o.example >= d.examples.len() {
                            o.example = 0;
                        }
                        o.detail = Some(d);
                        o.error = None;
                    }
                }
            }
        } else if let Some(name) = id.strip_prefix(INSTALL).or_else(|| id.strip_prefix(REMOVE)) {
            self.shop.busy.remove(name);
            match error {
                Some(e) => self.shop_said(name, e),
                None => self.shop.stale = true,
            }
        } else if let Some(name) = id.strip_prefix(REPORT) {
            if let Some(o) = self.shop.open.as_mut().filter(|o| o.name == name) {
                match error {
                    Some(e) => o.said = Some(e),
                    None => {
                        o.reporting = false;
                        o.reported = true;
                    }
                }
            }
        } else if id.starts_with(ACCOUNT) {
            if error.is_none() {
                self.shop.author = s(&v, "author");
                self.shop.linking = v.get("linking").map(|l| s(l, "url"));
                self.shop.code = v.get("linking").map(|l| s(l, "shown")).unwrap_or_default();
                let link = v.get("linking").cloned().unwrap_or(Value::Null);
                self.link_stands(&s(&link, "state"), &s(&link, "said"));
            }
        } else if id.starts_with(LINK) {
            if self.shop.publish.is_none() {
                return true;
            }
            match error {
                Some(e) => self.publish_stage(Stage::Failed(e)),
                None if s(&v, "state") == "linked" => {
                    self.shop.author = s(&v, "author");
                    let again = self.publish_send();
                    self.to_send.extend(again);
                }
                None => {
                    let url = s(&v, "url");
                    self.shop.linking = Some(url.clone());
                    self.shop.code = s(&v, "shown");
                    self.link_stands(&s(&v, "link"), &s(&v, "said"));
                    self.publish_stage(Stage::Linking);
                    self.to_browse.push(url);
                }
            }
        } else if id.starts_with(COMPONENTS) {
            if let Some(p) = self.shop.publish.as_mut() {
                p.listed = true;
                p.components = v
                    .get("components")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|c| s(c, "name"))
                    .collect();
            }
        } else if id.starts_with(PREPARE) {
            if let Some(p) = self.shop.publish.as_mut().filter(|p| p.asked == id) {
                p.prepared = match error {
                    Some(e) => Some(Prepared {
                        problems: vec![e],
                        ..Prepared::default()
                    }),
                    None => Some(Prepared {
                        name: s(&v, "name"),
                        can_do: strings(v.get("can_do")),
                        examples: examples_of(v.get("examples")),
                        problems: strings(v.get("problems")),
                    }),
                };
            }
        } else if id.starts_with(PUBLISH) {
            if let Some(card) = id.strip_prefix(PUBLISH).and_then(|c| c.strip_prefix(':')) {
                self.shop.sending.remove(card);
            }
            if self.shop.publish.is_none() {
                return true;
            }
            if code(f) == "not_linked" {
                self.shop.author.clear();
                let frames = self.publish_send();
                self.to_send.extend(frames);
                return true;
            }
            let stage = match error {
                Some(e) => Stage::Failed(e),
                // A card's edit is answered at once; the card follows what the shop says.
                None if v.get("state").is_none() => Stage::Done {
                    live: true,
                    line: String::new(),
                },
                None => {
                    let live = s(&v, "state") == "live";
                    let what = format!("{} {}", s(&v, "name"), s(&v, "version"));
                    Stage::Done {
                        live,
                        line: if live {
                            format!("{what} is in the shop.")
                        } else {
                            format!("{what} waits for the shop's review: {}", s(&v, "why"))
                        },
                    }
                }
            };
            let from_card = self.shop.publish.as_ref().is_some_and(|p| p.card.is_some());
            if from_card && matches!(stage, Stage::Done { .. }) {
                self.shop.publish = None;
            } else {
                self.publish_stage(stage);
            }
        } else if let Some(card) = id.strip_prefix(ANSWER) {
            self.shop.sending.remove(card);
            if let Some(e) = error {
                self.shop.refused.insert(card.to_string(), e);
            }
        }
        true
    }

    /// How the code that waits stands (`state`, `waiting`, `closed` or `unavailable`), in
    /// the instance's words.
    fn link_stands(&mut self, state: &str, said: &str) {
        self.shop.link_said = said.to_string();
        self.shop.link_bad = matches!(state, "closed" | "unavailable");
    }

    fn publish_stage(&mut self, stage: Stage) {
        if let Some(p) = self.shop.publish.as_mut() {
            p.stage = stage;
        }
    }

    /// Why an install or a removal of `name` was refused, on its pane while it's open.
    fn shop_said(&mut self, name: &str, why: String) {
        match self.shop.open.as_mut().filter(|o| o.name == name) {
            Some(o) => o.said = Some(why),
            None => self.notices.push(why),
        }
    }

    /// `shop.changed`: the person's packages, what they published, or this loom's link.
    pub(super) fn shop_changed(&mut self, f: &Value) {
        if let Some(author) = f.get("author").and_then(Value::as_str) {
            self.shop.author = author.to_string();
            self.shop.linking = None;
            self.link_stands("", "");
            let waiting = self
                .shop
                .publish
                .as_ref()
                .is_some_and(|p| p.stage == Stage::Linking);
            if waiting && !author.is_empty() {
                let frames = self.publish_send();
                self.to_send.extend(frames);
            }
            return;
        }
        if let Some(link) = f.get("link").and_then(Value::as_str) {
            let said = s(f, "said");
            // A code that still waits: how it stands now, the dialog still linking.
            if matches!(link, "waiting" | "closed" | "unavailable") {
                if let Some(url) = f.get("url").and_then(Value::as_str) {
                    self.shop.linking = Some(url.to_string());
                    self.shop.code = s(f, "shown");
                }
                self.link_stands(link, &said);
                return;
            }
            // One that ended, or a code that couldn't be had: the dialog says why.
            self.shop.linking = None;
            self.link_stands("", "");
            if let Some(p) = self
                .shop
                .publish
                .as_mut()
                .filter(|p| p.stage == Stage::Linking)
            {
                p.stage = Stage::Failed(if !said.is_empty() {
                    format!("{said}.")
                } else if link == "refused" {
                    "Linking was refused on loom.rip.".into()
                } else {
                    "The code ran out. Press Publish for a new one.".into()
                });
            }
            return;
        }
        self.shop.stale = true;
    }

    /// The shop's lists again, as what's installed changed.
    pub(super) fn shop_fetches(&mut self) -> Vec<Value> {
        if !std::mem::take(&mut self.shop.stale) || !self.shop.loaded {
            return Vec::new();
        }
        let mut out = vec![self.shop_search()];
        if let Some(name) = self.shop.open.as_ref().map(|o| o.name.clone()) {
            let id = self.id(PACKAGE);
            if let Some(o) = self.shop.open.as_mut() {
                o.asked = id.clone();
            }
            out.push(json!({"t": "cmd", "id": id, "name": "shop.package", "args": {"name": name}}));
        }
        out
    }
}

fn packages_of(v: &Value) -> Vec<Package> {
    v.get("packages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(Package::of)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(id: &str, value: Value) -> Value {
        json!({"t": "result", "id": id, "ok": true, "value": value})
    }

    fn refused(id: &str, code: &str, message: &str) -> Value {
        json!({"t": "result", "id": id, "ok": false, "error": {"code": code, "message": message}})
    }

    fn view() -> Value {
        json!({"v": 1, "id": "shop-preview", "width": "fill", "tree": {"t": "box", "id": "n0", "s": {}, "c": []}})
    }

    fn listed(name: &str, installs: i64) -> Value {
        json!({"name": name, "author": name.split('/').next().unwrap(), "verified": name.starts_with("north"), "version": "1.2.0", "description": "Cards", "categories": ["finance"], "capabilities": {"logic": false, "actions": [], "data": "read"}, "can_do": ["Can read your tables"], "installs": installs, "updated": 0, "components": ["Budget"], "preview": {"name": "A month", "source": "", "view": view()}, "installed": ""})
    }

    fn id_of(f: &Value) -> String {
        s(f, "id")
    }

    #[test]
    fn counts_read_as_tiles_and_the_pane_say_them() {
        assert_eq!(installs_short(860), "860");
        assert_eq!(installs_short(1204), "1.2k");
        assert_eq!(installs_short(4000), "4k");
        assert_eq!(installs_short(41_300), "41k");
        assert_eq!(thousands(1204), "1,204");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(initials("acme/finance-cards"), "FC");
        assert_eq!(initials("tally/poll"), "PO");
    }

    #[test]
    fn the_tab_searches_and_takes_only_the_newest_answer() {
        let mut m = Model::default();
        let frames = m.open_shop();
        assert_eq!(frames.len(), 2);
        let first = frames[1].clone();
        assert_eq!(s(&first, "name"), "shop.search");
        let second = m.shop_pill(Some("finance".into()));
        assert_eq!(second["args"]["category"], "finance");
        m.take(&result(
            &id_of(&first),
            json!({"packages": [listed("acme/old", 1)]}),
        ));
        assert!(
            !m.shop.came,
            "an answer to a search asked over since is left"
        );
        m.take(&result(
            &id_of(&second),
            json!({"packages": [listed("acme/finance-cards", 1204), listed("north/kpi-row", 4100)], "categories": ["dashboards", "finance"], "next": 2}),
        ));
        assert!(m.shop.came);
        assert_eq!(m.shop.packages.len(), 2);
        assert_eq!(m.shop.categories, ["dashboards", "finance"]);
        let p = &m.shop.packages[0];
        assert_eq!(p.line(), "acme · 1.2k installs");
        assert_eq!(p.does(), Some(Does::Tables));
        assert!(p.preview.is_some());
        let more = m.shop_more().expect("a next page");
        assert_eq!(more["args"]["offset"], 2);
        assert!(m.shop_more().is_none(), "asked once");
        m.take(&result(
            &id_of(&more),
            json!({"packages": [listed("mira/habit-grid", 540)]}),
        ));
        assert_eq!(m.shop.packages.len(), 3);
        assert_eq!(m.shop.next, None);
        assert_eq!(m.shop_order(true)["args"]["sort"], "new");
    }

    #[test]
    fn a_package_opens_and_installs() {
        let mut m = Model::default();
        let ask = m.shop_open("acme/finance-cards");
        let mut detail = listed("acme/finance-cards", 1204);
        detail["license"] = json!("MIT");
        detail["examples"] = json!([{"name": "A month's budget", "view": view()}, {"name": "An invoice", "view": view()}]);
        detail["versions"] = json!([{"version": "1.0.0"}, {"version": "1.2.0"}]);
        m.take(&result(&id_of(&ask), detail));
        let d = m.shop.open.as_ref().and_then(|o| o.detail.clone()).unwrap();
        assert_eq!(d.examples.len(), 2);
        assert_eq!(d.license, "MIT");
        assert_eq!(d.updated(), "2 versions");
        m.shop_example(1);
        m.shop_scheme(true);
        assert_eq!(m.shop.open.as_ref().unwrap().example, 1);
        let install = m.shop_install("acme/finance-cards");
        assert_eq!(s(&install, "name"), "shop.install");
        assert!(m.shop.busy.contains("acme/finance-cards"));
        m.take(&refused(
            &id_of(&install),
            "install_failed",
            "Its signature doesn't check out.",
        ));
        assert!(m.shop.busy.is_empty());
        assert_eq!(
            m.shop.open.as_ref().unwrap().said.as_deref(),
            Some("Its signature doesn't check out.")
        );
        let report = m.shop_report("acme/finance-cards", "  ").is_none();
        assert!(report, "a report needs a reason");
        let report = m.shop_report("acme/finance-cards", "It's a copy").unwrap();
        assert_eq!(report["args"]["version"], "1.2.0");
    }

    #[test]
    fn publishing_links_this_loom_first_and_goes_once_it_is() {
        let mut m = Model::default();
        let frames = m.publish_open(None);
        assert_eq!(s(&frames[0], "name"), "shop.components");
        m.take(&result(
            &id_of(&frames[0]),
            json!({"components": [{"name": "TripCard"}, {"name": "Itinerary"}]}),
        ));
        assert_eq!(
            m.shop.publish.as_ref().unwrap().components,
            ["TripCard", "Itinerary"]
        );
        assert!(m.publish_tick("TripCard").is_none(), "no name yet");
        m.publish_field("name", "trip-cards");
        m.publish_field("description", "Trips at a glance");
        let prepare = m.publish_tick("Itinerary").unwrap();
        assert_eq!(
            prepare["args"]["components"],
            json!(["TripCard", "Itinerary"])
        );
        m.take(&result(&id_of(&prepare), json!({"name": "you/trip-cards", "can_do": ["Only draws: no actions, no data"], "examples": [{"name": "Voss", "view": view()}], "problems": []})));
        assert!(m.shop.publish.as_ref().unwrap().ready());
        let link = m.publish_send();
        assert_eq!(s(&link[0], "name"), "shop.link");
        m.take(&result(&id_of(&link[0]), json!({"state": "waiting", "code": "abc", "shown": "KQ4M-7TXD", "url": "https://loom.rip/shop/link?code=abc"})));
        assert_eq!(m.shop.publish.as_ref().unwrap().stage, Stage::Linking);
        assert_eq!(m.shop.code, "KQ4M-7TXD");
        assert_eq!(m.to_browse, ["https://loom.rip/shop/link?code=abc"]);
        m.take(&json!({"t": "event", "kind": "shop.changed", "author": "elliot"}));
        let publish = m.to_send.pop().expect("Publish goes once it's linked");
        assert_eq!(s(&publish, "name"), "shop.publish");
        assert_eq!(publish["args"]["name"], "trip-cards");
        m.take(&result(&id_of(&publish), json!({"state": "review", "name": "elliot/trip-cards", "version": "1.0.0", "why": "An author's first package is looked at by a person."})));
        assert_eq!(
            m.shop.publish.as_ref().unwrap().stage,
            Stage::Done {
                live: false,
                line: "elliot/trip-cards 1.0.0 waits for the shop's review: An author's first package is looked at by a person.".into()
            }
        );
    }

    #[test]
    fn a_link_refused_says_so() {
        let mut m = Model::default();
        m.publish_open(None);
        m.shop.publish.as_mut().unwrap().stage = Stage::Linking;
        m.take(&json!({"t": "event", "kind": "shop.changed", "link": "expired"}));
        assert!(matches!(
            m.shop.publish.as_ref().unwrap().stage,
            Stage::Failed(_)
        ));
    }

    #[test]
    fn the_dialog_says_how_a_code_stands_and_why_it_ended() {
        let mut m = Model::default();
        m.publish_open(None);
        m.shop.publish.as_mut().unwrap().stage = Stage::Linking;
        m.take(&json!({"t": "event", "kind": "shop.changed", "link": "closed", "said": "Signing in on loom.rip isn't open yet", "shown": "KQ4M-7TXD", "url": "https://loom.rip/shop/link?code=abc"}));
        assert_eq!(m.shop.link_said, "Signing in on loom.rip isn't open yet");
        assert!(m.shop.link_bad);
        assert_eq!(
            m.shop.publish.as_ref().unwrap().stage,
            Stage::Linking,
            "a code that still waits keeps the dialog linking"
        );
        m.take(&json!({"t": "event", "kind": "shop.changed", "link": "waiting", "said": "Waiting for your yes to this loom on loom.rip", "shown": "KQ4M-7TXD", "url": "https://loom.rip/shop/link?code=abc"}));
        assert!(!m.shop.link_bad);
        m.take(&json!({"t": "event", "kind": "shop.changed", "link": "banned", "said": "Your shop account can't publish, so it can't link this loom"}));
        assert_eq!(
            m.shop.publish.as_ref().unwrap().stage,
            Stage::Failed("Your shop account can't publish, so it can't link this loom.".into())
        );
        assert!(m.shop.linking.is_none());
    }

    #[test]
    fn a_link_card_reads_answers_and_opens_loom_rip() {
        let body = link_of(
            &json!({"type": "shop_link", "call": "sl_1", "state": "waiting", "said": "Waiting for your yes to this loom on loom.rip", "code": "KQ4M-7TXD"}),
        );
        let CardBody::ShopLink(c) = &body else {
            panic!("a link card")
        };
        assert_eq!(c.code, "KQ4M-7TXD");
        assert!(!c.failed());
        assert_eq!(
            c.buttons(),
            [
                ("Check again", "check", false),
                ("Open loom.rip", "open", true)
            ]
        );
        let ended = LinkCard {
            state: "expired".into(),
            ..LinkCard::default()
        };
        assert!(ended.failed());
        assert_eq!(ended.buttons(), [("Get a new code", "open", true)]);
        assert!(LinkCard {
            state: "linked".into(),
            ..LinkCard::default()
        }
        .buttons()
        .is_empty());
        let mut m = Model::default();
        let f = m.shop_link_answer("msg_1", "shop_link_sl_1", "open");
        assert_eq!(s(&f, "name"), "shop.link_answer");
        assert_eq!(f["args"]["answer"], "open");
        let mut seen = body.clone();
        m.shop_card_seen("msg_1", "shop_link_sl_1", &mut seen);
        let CardBody::ShopLink(c) = &seen else {
            panic!()
        };
        assert_eq!(c.sending, "open");
        assert_eq!(c.message, "msg_1");
        m.take(&result(
            &id_of(&f),
            json!({"state": "waiting", "said": "Waiting for your yes to this loom on loom.rip", "url": "https://loom.rip/shop/link?code=abc"}),
        ));
        assert_eq!(m.to_browse, ["https://loom.rip/shop/link?code=abc"]);
        let check = m.shop_link_answer("msg_1", "shop_link_sl_1", "check");
        m.take(&refused(
            &id_of(&check),
            "not_found",
            "There's no such card.",
        ));
        let mut seen = body;
        m.shop_card_seen("msg_1", "shop_link_sl_1", &mut seen);
        let CardBody::ShopLink(c) = &seen else {
            panic!()
        };
        assert!(c.sending.is_empty());
        assert_eq!(c.refused, "There's no such card.");
        assert_eq!(m.to_browse.len(), 1, "Check again opens nothing");
    }

    #[test]
    fn edit_on_a_card_answers_it_with_the_changes() {
        let mut m = Model::default();
        m.shop.author = "elliot".into();
        let pkg = json!({"name": "elliot/trip-cards", "version": "1.0.0", "license": "MIT", "description": "Trips", "categories": ["travel"], "components": ["TripCard"]});
        m.publish_open(Some(("msg_4".into(), "shop_publish_sp_1".into(), pkg)));
        let p = m.shop.publish.as_ref().unwrap();
        assert_eq!(p.name, "trip-cards");
        assert_eq!(p.picked, ["TripCard"]);
        m.publish_field("version", "1.0.1");
        let sent = m.publish_send();
        assert_eq!(s(&sent[0], "name"), "shop.publish_answer");
        assert_eq!(sent[0]["args"]["card"], "shop_publish_sp_1");
        assert_eq!(sent[0]["args"]["answer"], "publish");
        assert_eq!(sent[0]["args"]["package"]["version"], "1.0.1");
        m.take(&result(&id_of(&sent[0]), json!({"ok": true})));
        assert!(m.shop.publish.is_none(), "the card follows the publish");
    }

    #[test]
    fn cards_read_and_answer() {
        let install = install_of(
            &json!({"type": "shop_install", "call": "si_1", "name": "acme/poll", "version": "1.0.0", "author": "acme", "can_do": ["Can answer as you when you press its buttons"], "components": ["Poll"], "preview": view(), "state": "asking"}),
        );
        let CardBody::ShopInstall(c) = &install else {
            panic!("an install card")
        };
        assert_eq!(c.name, "acme/poll");
        assert!(c.preview.is_some());
        let publish = publish_of(
            &json!({"type": "shop_publish", "call": "sp_1", "package": {"name": "elliot/trip-cards", "version": "1.0.0", "license": "MIT", "components": ["TripCard", "Itinerary"], "can_do": ["Only draws: no actions, no data"]}, "previews": [{"name": "Voss", "view": view()}], "state": "asking"}),
        );
        let CardBody::ShopPublish(c) = &publish else {
            panic!("a publish card")
        };
        assert_eq!(c.components.len(), 2);
        assert_eq!(c.previews.len(), 1);
        let mut m = Model::default();
        let f = m.shop_card_answer("msg_1", "shop_install_si_1", "install", "install");
        assert_eq!(s(&f, "name"), "shop.install_answer");
        let mut body = install.clone();
        m.shop_card_seen("msg_1", "shop_install_si_1", &mut body);
        let CardBody::ShopInstall(c) = &body else {
            panic!()
        };
        assert!(c.sending);
        assert_eq!(c.message, "msg_1");
        m.take(&refused(
            &id_of(&f),
            "not_now",
            "That card's been answered.",
        ));
        let mut body = install;
        m.shop_card_seen("msg_1", "shop_install_si_1", &mut body);
        let CardBody::ShopInstall(c) = &body else {
            panic!()
        };
        assert!(!c.sending);
        assert_eq!(c.refused, "That card's been answered.");
    }
}
