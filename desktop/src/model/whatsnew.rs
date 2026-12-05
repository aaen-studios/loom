//! What's new (docs/updates.md, "What's new"): the notes of the releases the person hasn't seen,
//! which `welcome` brings, or a `whatsnew` frame when the instance reads them later,
//! shown in a popup until they hide them, which hides them on every device of theirs
//! (`whatsnew.hide`, then `whatsnew.hidden`). Opened again from
//! Settings or the quick switcher, it shows the newest releases (`whatsnew.list`). The
//! instance decides what's unseen and splits the notes into sections; this keeps what it
//! said and what's open.

use serde_json::{json, Value};

use super::{s, Model};

const LIST: &str = "app.whatsnew";

/// One release's notes, as the instance gives them.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// When its tag was made, Unix ms.
    pub date: i64,
    /// Its page on GitHub.
    pub url: String,
    /// The words before its first section, Markdown: what the release is about.
    pub intro: String,
    /// Each area of its notes, in order.
    pub sections: Vec<Section>,
    /// Thanks: a row for each person outside loom its notes credit, by name.
    pub thanks: Vec<Thanks>,
}

/// One person's row in a release's Thanks (shared/credits.calx): their picture, or their
/// initial without one, and their name and what they did, Markdown.
#[derive(Clone, Debug, PartialEq)]
pub struct Thanks {
    /// `@login`, or a name for someone without a GitHub account.
    pub name: String,
    pub initial: String,
    /// The row's words: the name in bold, then what they did, with links.
    pub markdown: String,
    /// Their GitHub picture's file, or empty.
    pub avatar: Vec<u8>,
}

impl Thanks {
    fn of(v: &Value) -> Thanks {
        use base64::Engine as _;
        let avatar = base64::engine::general_purpose::STANDARD
            .decode(s(v, "avatar"))
            .unwrap_or_default();
        Thanks {
            name: s(v, "name"),
            initial: s(v, "initial"),
            markdown: s(v, "markdown"),
            avatar,
        }
    }
}

/// One area of a release's notes.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// Its heading ("Views", "Fixes"), or empty.
    pub title: String,
    /// What's under it, Markdown.
    pub markdown: String,
}

impl Section {
    /// A section as the instance gives it. One from before `markdown` (0.6.0 and older)
    /// has only its items, made a list again here, or its words.
    fn of(sec: &Value) -> Section {
        let mut markdown = s(sec, "markdown");
        if markdown.is_empty() {
            let items: Vec<&str> = sec
                .get("items")
                .and_then(Value::as_array)
                .map(|i| i.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            markdown = if sec.get("words").and_then(Value::as_bool) == Some(true) {
                items.join("\n\n")
            } else {
                items
                    .iter()
                    .map(|i| format!("- {}", i.replace('\n', "\n  ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
        }
        Section {
            title: s(sec, "title"),
            markdown,
        }
    }
}

impl Release {
    pub fn of(v: &Value) -> Release {
        let sections = v
            .get("sections")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(Section::of).collect())
            .unwrap_or_default();
        let thanks = v
            .get("thanks")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(Thanks::of).collect())
            .unwrap_or_default();
        Release {
            version: s(v, "version"),
            date: v.get("date").and_then(Value::as_i64).unwrap_or(0),
            url: s(v, "url"),
            intro: s(v, "intro"),
            sections,
            thanks,
        }
    }
}

fn releases_of(v: Option<&Value>) -> Vec<Release> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().map(Release::of).collect())
        .unwrap_or_default()
}

/// A version's three numbers.
fn numbers(v: &str) -> (u64, u64, u64) {
    let mut n = v
        .split('-')
        .next()
        .unwrap_or("")
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0));
    (
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
        n.next().unwrap_or(0),
    )
}

/// What's new as the app has it.
#[derive(Clone, Debug, Default)]
pub struct WhatsNew {
    /// The releases the person hasn't seen, newest first, as the instance said last.
    pub unseen: Vec<Release>,
    /// The newest releases, once What's new was opened again.
    pub listed: Vec<Release>,
    /// Whether the popup is open, and whether it shows `listed` rather than `unseen`.
    pub open: bool,
    pub showing_listed: bool,
    /// The releases opened in it besides the first, by version.
    pub expanded: Vec<String>,
    /// The newest release hidden, here or on another device, so notes that were on their
    /// way as it was hidden don't open it again.
    pub hidden: String,
}

impl WhatsNew {
    /// The releases the popup shows, newest first.
    pub fn shown(&self) -> &[Release] {
        if self.showing_listed {
            &self.listed
        } else {
            &self.unseen
        }
    }

    /// Whether a release is opened in the popup: the first always is.
    pub fn is_open(&self, i: usize, version: &str) -> bool {
        i == 0 || self.expanded.iter().any(|v| v == version)
    }
}

impl Model {
    /// `welcome`'s `whatsnew`: the popup opens with the releases the person hasn't seen.
    pub(super) fn whatsnew_welcome(&mut self, f: &Value) {
        let unseen = self.not_hidden(f);
        if unseen.is_empty() {
            self.whatsnew.unseen.clear();
            if !self.whatsnew.showing_listed {
                self.whatsnew.open = false;
            }
            return;
        }
        self.whatsnew_show(unseen);
    }

    /// The `whatsnew` frame: notes the instance read after the app connected. The popup
    /// opens with them, unless it shows them already.
    pub(super) fn whatsnew_came(&mut self, f: &Value) {
        let unseen = self.not_hidden(f);
        if unseen.is_empty()
            || (self.whatsnew.open
                && !self.whatsnew.showing_listed
                && unseen == self.whatsnew.unseen)
        {
            return;
        }
        self.whatsnew_show(unseen);
    }

    /// A frame's `whatsnew`, without what was hidden already.
    fn not_hidden(&self, f: &Value) -> Vec<Release> {
        let mut unseen = releases_of(f.get("whatsnew"));
        if !self.whatsnew.hidden.is_empty() {
            let up_to = numbers(&self.whatsnew.hidden);
            unseen.retain(|r| numbers(&r.version) > up_to);
        }
        unseen
    }

    fn whatsnew_show(&mut self, unseen: Vec<Release>) {
        if unseen != self.whatsnew.unseen || !self.whatsnew.open {
            self.whatsnew.expanded.clear();
        }
        self.whatsnew.unseen = unseen;
        self.whatsnew.showing_listed = false;
        self.whatsnew.open = true;
    }

    /// Keeps `version` as hidden, when it's newer than what was.
    fn mark_hidden(&mut self, version: &str) {
        if self.whatsnew.hidden.is_empty() || numbers(version) > numbers(&self.whatsnew.hidden) {
            self.whatsnew.hidden = version.to_string();
        }
    }

    /// `whatsnew.hidden`: hidden on one of the person's devices, so it closes here too.
    pub(super) fn whatsnew_hidden(&mut self, f: &Value) {
        let version = s(f, "version");
        self.mark_hidden(&version);
        let up_to = numbers(&version);
        self.whatsnew.unseen.retain(|r| numbers(&r.version) > up_to);
        if self.whatsnew.unseen.is_empty() && !self.whatsnew.showing_listed {
            self.whatsnew.open = false;
        }
    }

    /// Opens What's new again, from Settings or the quick switcher: the newest releases,
    /// once the instance gives them.
    pub fn open_whatsnew(&mut self) -> Value {
        let id = self.id(LIST);
        json!({"t": "cmd", "id": id, "name": "whatsnew.list", "args": {}})
    }

    pub(super) fn whatsnew_result(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with(LIST) {
            return false;
        }
        if f.get("error").is_some() {
            return true;
        }
        let v = f.get("value").unwrap_or(&Value::Null);
        self.whatsnew.listed = releases_of(v.get("releases"));
        self.whatsnew.unseen = releases_of(v.get("unseen"));
        self.whatsnew.expanded.clear();
        self.whatsnew.showing_listed = true;
        self.whatsnew.open = !self.whatsnew.listed.is_empty();
        true
    }

    /// Got it, Esc or a click outside: the popup closes, and the releases it showed that
    /// the person hadn't seen are hidden on every device of theirs.
    pub fn hide_whatsnew(&mut self) -> Option<Value> {
        self.whatsnew.open = false;
        self.whatsnew.showing_listed = false;
        self.whatsnew.expanded.clear();
        let newest = self.whatsnew.unseen.first()?.version.clone();
        self.whatsnew.unseen.clear();
        self.mark_hidden(&newest);
        let id = self.id("app.whatsnew_hide");
        Some(json!({"t": "cmd", "id": id, "name": "whatsnew.hide", "args": {"version": newest}}))
    }

    /// Opens What's new on one release the server doesn't run yet, from an update's steps.
    pub fn show_release(&mut self, r: Release) {
        self.whatsnew.listed = vec![r];
        self.whatsnew.expanded.clear();
        self.whatsnew.showing_listed = true;
        self.whatsnew.open = true;
    }

    /// Opens or closes one of the releases after the first.
    pub fn toggle_whatsnew_release(&mut self, version: &str) {
        let e = &mut self.whatsnew.expanded;
        if let Some(i) = e.iter().position(|v| v == version) {
            e.remove(i);
        } else {
            e.push(version.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(v: &str) -> Value {
        json!({"version": v, "date": 1, "url": format!("https://github.com/aaen-studios/loom/releases/tag/v{v}"),
            "intro": "", "sections": [{"title": "New", "items": ["A `thing`."]}]})
    }

    #[test]
    fn unseen_notes_open_until_hidden_on_any_device() {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "device": "d_1", "whatsnew": [release("0.5.9"), release("0.5.8")]}));
        assert!(m.whatsnew.open);
        assert_eq!(m.whatsnew.shown().len(), 2);
        assert_eq!(m.whatsnew.shown()[0].sections[0].title, "New");
        assert_eq!(m.whatsnew.shown()[0].sections[0].markdown, "- A `thing`.");
        assert!(m.whatsnew.is_open(0, "0.5.9") && !m.whatsnew.is_open(1, "0.5.8"));
        m.toggle_whatsnew_release("0.5.8");
        assert!(m.whatsnew.is_open(1, "0.5.8"));
        // Hidden on the phone: it closes here too.
        m.take(&json!({"t": "event", "kind": "whatsnew.hidden", "version": "0.5.9"}));
        assert!(!m.whatsnew.open && m.whatsnew.unseen.is_empty());
        // A welcome without any stays shut.
        m.take(&json!({"t": "welcome", "device": "d_1"}));
        assert!(!m.whatsnew.open);
    }

    #[test]
    fn sections_are_markdown_under_their_titles() {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "device": "d_1", "whatsnew": [{
            "version": "0.6.1", "date": 2, "url": "", "intro": "Agents have computers.",
            "sections": [
                {"title": "Views", "items": ["**Live tables.** They update."],
                 "markdown": "- **Live tables.** They update.\n\n### More\n\nWords."},
                // From an instance before `markdown`: its items as a list, its words as words.
                {"title": "Agent computers", "items": ["**One each.** A container.\n- Watch it."]},
                {"title": "", "items": ["Thanks."], "words": true}
            ]
        }]}));
        let r = &m.whatsnew.shown()[0];
        assert_eq!(r.intro, "Agents have computers.");
        assert_eq!(
            r.sections[0].markdown,
            "- **Live tables.** They update.\n\n### More\n\nWords."
        );
        assert_eq!(
            r.sections[1].markdown,
            "- **One each.** A container.\n  - Watch it."
        );
        assert_eq!(r.sections[2].markdown, "Thanks.");
        assert!(r.thanks.is_empty());
    }

    #[test]
    fn thanks_has_a_row_for_each_person() {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "device": "d_1", "whatsnew": [{
            "version": "0.6.1", "date": 2, "url": "", "intro": "",
            "sections": [{"title": "Fixes", "markdown": "- **A crash.** Gone. <small>[@TrygveDev](https://github.com/TrygveDev) · [#482](https://github.com/aaen-studios/loom/issues/482)</small>"}],
            "thanks": [
                {"name": "Anna Berg", "initial": "A", "markdown": "**Anna Berg** reported “A crash”."},
                {"name": "@TrygveDev", "initial": "T", "login": "TrygveDev", "url": "https://github.com/TrygveDev",
                 "avatar": "iVBORw0KGgo=", "markdown": "**[@TrygveDev](https://github.com/TrygveDev)** reported [#482](https://github.com/aaen-studios/loom/issues/482)."}
            ]
        }]}));
        let t = &m.whatsnew.shown()[0].thanks;
        assert_eq!(t.len(), 2);
        assert_eq!(
            (t[0].name.as_str(), t[0].initial.as_str()),
            ("Anna Berg", "A")
        );
        assert!(t[0].avatar.is_empty());
        assert_eq!(&t[1].avatar[..4], b"\x89PNG");
        assert!(t[1]
            .markdown
            .ends_with("reported [#482](https://github.com/aaen-studios/loom/issues/482)."));
    }

    #[test]
    fn notes_that_come_late_open_once() {
        let mut m = Model::new();
        // Connected before the instance had its own release's notes.
        m.take(&json!({"t": "welcome", "device": "d_1"}));
        assert!(!m.whatsnew.open);
        m.take(&json!({"t": "whatsnew", "whatsnew": [release("0.6.0"), release("0.5.9")]}));
        assert!(m.whatsnew.open && m.whatsnew.shown()[0].version == "0.6.0");
        // The same again: still the one popup, as the person left it.
        m.toggle_whatsnew_release("0.5.9");
        m.take(&json!({"t": "whatsnew", "whatsnew": [release("0.6.0"), release("0.5.9")]}));
        assert!(m.whatsnew.open && m.whatsnew.expanded == vec!["0.5.9".to_string()]);
        // Hidden, then notes that were on their way, or a welcome from before the hide
        // reached the instance: it stays shut.
        assert!(m.hide_whatsnew().is_some());
        m.take(&json!({"t": "whatsnew", "whatsnew": [release("0.6.0")]}));
        assert!(!m.whatsnew.open);
        m.take(&json!({"t": "welcome", "device": "d_1", "whatsnew": [release("0.6.0")]}));
        assert!(!m.whatsnew.open);
        // A newer release opens it again, with only what's new since.
        m.take(&json!({"t": "whatsnew", "whatsnew": [release("0.6.1"), release("0.6.0")]}));
        assert!(m.whatsnew.open && m.whatsnew.shown().len() == 1);
    }

    #[test]
    fn hidden_on_another_device_before_the_notes_came() {
        let mut m = Model::new();
        m.take(&json!({"t": "event", "kind": "whatsnew.hidden", "version": "0.6.0"}));
        m.take(&json!({"t": "whatsnew", "whatsnew": [release("0.6.0")]}));
        assert!(!m.whatsnew.open);
    }

    #[test]
    fn got_it_hides_the_newest_shown() {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "device": "d_1", "whatsnew": [release("0.5.9"), release("0.5.8")]}));
        let f = m.hide_whatsnew().expect("a hide");
        assert_eq!(f["name"], "whatsnew.hide");
        assert_eq!(f["args"]["version"], "0.5.9");
        assert!(!m.whatsnew.open);
        // Opened again with nothing unseen: closing it sends nothing.
        let ask = m.open_whatsnew();
        let id = ask["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "value": {"releases": [release("0.5.9"), release("0.5.8")], "unseen": []}}));
        assert!(m.whatsnew.open && m.whatsnew.showing_listed);
        assert_eq!(m.whatsnew.shown().len(), 2);
        assert!(m.hide_whatsnew().is_none());
    }
}
