//! What's new (PLAN.md, "What's new"): the notes of the releases the person hasn't seen,
//! which `welcome` brings, shown in a popup until they hide them, which hides them on
//! every device of theirs (`whatsnew.hide`, then `whatsnew.hidden`). Opened again from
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
    /// The words before its first list, Markdown.
    pub intro: String,
    /// Each list under its title ("New", "Fixes"), each item Markdown.
    pub sections: Vec<(String, Vec<String>)>,
}

impl Release {
    fn of(v: &Value) -> Release {
        let sections = v
            .get("sections")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|sec| {
                        let items = sec
                            .get("items")
                            .and_then(Value::as_array)
                            .map(|i| {
                                i.iter()
                                    .filter_map(Value::as_str)
                                    .map(str::to_string)
                                    .collect()
                            })
                            .unwrap_or_default();
                        (s(sec, "title"), items)
                    })
                    .collect()
            })
            .unwrap_or_default();
        Release {
            version: s(v, "version"),
            date: v.get("date").and_then(Value::as_i64).unwrap_or(0),
            url: s(v, "url"),
            intro: s(v, "intro"),
            sections,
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
        let unseen = releases_of(f.get("whatsnew"));
        if unseen.is_empty() {
            self.whatsnew.unseen.clear();
            if !self.whatsnew.showing_listed {
                self.whatsnew.open = false;
            }
            return;
        }
        if unseen != self.whatsnew.unseen || !self.whatsnew.open {
            self.whatsnew.expanded.clear();
        }
        self.whatsnew.unseen = unseen;
        self.whatsnew.showing_listed = false;
        self.whatsnew.open = true;
    }

    /// `whatsnew.hidden`: hidden on one of the person's devices, so it closes here too.
    pub(super) fn whatsnew_hidden(&mut self, f: &Value) {
        let up_to = numbers(&s(f, "version"));
        self.whatsnew
            .unseen
            .retain(|r| numbers(&r.version) > up_to);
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
        let id = self.id("app.whatsnew_hide");
        Some(json!({"t": "cmd", "id": id, "name": "whatsnew.hide", "args": {"version": newest}}))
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
        assert_eq!(m.whatsnew.shown()[0].sections[0].0, "New");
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
