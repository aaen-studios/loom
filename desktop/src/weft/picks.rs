//! What the person picked in a view's filters and sorts (docs/weft-spec.md, "Interaction
//! without logic"), kept on this device only. The instance filters and sorts the view's
//! data and sends the tree for the picks (`view.filter`); this only keeps the picks and
//! says what goes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::View;

/// A search field's typing goes at most this often.
pub const EVERY: Duration = Duration::from_millis(150);
/// How long a view's last filtered tree stays drawn after the view itself changed,
/// while the tree for its new self is on its way.
pub const KEEP: Duration = Duration::from_millis(300);

/// A view's picks, and the tree the instance gave for them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picked {
    /// Each filter set now, by `name.field`.
    pub filters: BTreeMap<String, Value>,
    /// Each sorted table, by its node's id: `field`, or `-field` reversed.
    pub sorts: BTreeMap<String, String>,
    /// The view with the instance's tree for these picks, drawn in place of its own.
    pub tree: Option<Arc<View>>,
}

impl Picked {
    /// Nothing picked: the view's own tree shows, and nothing is asked.
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty() && self.sorts.is_empty()
    }

    /// What a filter control shows: its pick, as words, when it has one.
    pub fn filter(&self, key: &str) -> Option<String> {
        self.filters.get(key).map(super::logic::plain)
    }

    /// How table `table` is sorted, when it is.
    pub fn sort(&self, table: &str) -> Option<&str> {
        self.sorts.get(table).map(String::as_str)
    }

    /// A pick from the view (`filter` with `{filter, value}`, `sort` with `{table,
    /// field}`), kept. Says whether it changed anything.
    pub fn pick(&mut self, action: &str, value: &Value) -> bool {
        let text = |k: &str| value.get(k).and_then(Value::as_str).unwrap_or_default();
        match action {
            "filter" => {
                let key = text("filter");
                if key.is_empty() {
                    return false;
                }
                let v = value.get("value").cloned().unwrap_or(Value::Null);
                let cleared = v.is_null() || v.as_str() == Some("");
                if cleared {
                    self.filters.remove(key).is_some()
                } else if self.filters.get(key) == Some(&v) {
                    false
                } else {
                    self.filters.insert(key.to_string(), v);
                    true
                }
            }
            "sort" => {
                let (table, field) = (text("table"), text("field"));
                if table.is_empty() || field.is_empty() {
                    return false;
                }
                match next_sort(self.sort(table), field) {
                    Some(s) => {
                        self.sorts.insert(table.to_string(), s);
                    }
                    None => {
                        self.sorts.remove(table);
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// `view.filter`'s arguments for the view `view` in `message`.
    pub fn args(&self, message: &str, view: &str) -> Value {
        json!({"message": message, "view": view, "filters": self.filters, "sort": self.sorts})
    }

    /// `view.filter`'s arguments for the app `app` open on its own.
    pub fn app_args(&self, app: &str) -> Value {
        json!({"app": app, "filters": self.filters, "sort": self.sorts})
    }
}

/// A sortable column clicked: sorted by it, then reversed, then not sorted. A table
/// sorted by another column starts again at this one.
pub fn next_sort(now: Option<&str>, field: &str) -> Option<String> {
    match now {
        Some(s) if s == field => Some(format!("-{field}")),
        Some(s) if s.strip_prefix('-') == Some(field) => None,
        _ => Some(field.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_sorts_up_down_and_off() {
        assert_eq!(next_sort(None, "total").as_deref(), Some("total"));
        assert_eq!(next_sort(Some("total"), "total").as_deref(), Some("-total"));
        assert_eq!(next_sort(Some("-total"), "total"), None);
        // Another column of the same table starts at its first.
        assert_eq!(next_sort(Some("-day"), "total").as_deref(), Some("total"));
        let mut p = Picked::default();
        let click = |p: &mut Picked| p.pick("sort", &json!({"table": "n4", "field": "total"}));
        assert!(click(&mut p));
        assert_eq!(p.sort("n4"), Some("total"));
        click(&mut p);
        assert_eq!(p.sort("n4"), Some("-total"));
        click(&mut p);
        assert_eq!(p.sort("n4"), None);
        assert!(p.is_empty());
    }

    #[test]
    fn picks_make_the_commands_arguments() {
        let mut p = Picked::default();
        assert!(p.pick("filter", &json!({"filter": "sales.region", "value": "EU"})));
        // The same again changes nothing.
        assert!(!p.pick("filter", &json!({"filter": "sales.region", "value": "EU"})));
        assert!(p.pick("filter", &json!({"filter": "sales.year", "value": 2026})));
        p.pick("sort", &json!({"table": "n9", "field": "day"}));
        assert_eq!(
            p.args("msg_1", "view_1"),
            json!({"message": "msg_1", "view": "view_1",
                "filters": {"sales.region": "EU", "sales.year": 2026}, "sort": {"n9": "day"}})
        );
        assert_eq!(p.filter("sales.year").as_deref(), Some("2026"));
        // Cleared, by nothing or by empty words, it's left out.
        assert!(p.pick("filter", &json!({"filter": "sales.region", "value": ""})));
        assert!(p.pick("filter", &json!({"filter": "sales.year", "value": null})));
        assert_eq!(p.args("m", "v")["filters"], json!({}));
        assert!(!p.pick("filter", &json!({"filter": "sales.year", "value": null})));
    }
}
