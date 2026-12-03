//! A view's filters and sorts (docs/weft-spec.md, "Interaction without logic"), kept
//! on this device only. Each pick asks the instance for the view's tree with them
//! (`view.filter`), which is drawn in place of the view's own; when the view itself
//! changes, it's asked again with the same picks. The instance filters and sorts; this
//! keeps the picks and which answer shows. An app open on its own keeps its picks by
//! its id, its key's message empty, and asks with `app` (LOO-640).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use serde_json::{json, Value};

use super::{Block, Conn, Model};
use crate::weft::picks::{Picked, KEEP};
use crate::weft::View;

const FILTER: &str = "app.view_filter";

/// A view, by its message and its id.
type Key = (String, String);

/// The picks in each view, and what's been asked for them.
#[derive(Default)]
pub struct Picks {
    by: HashMap<Key, Kept>,
    /// Each `view.filter` on its way, by its command's id.
    asks: HashMap<String, Ask>,
    seq: u64,
    /// Whether a block was given picks, so taking the last away clears it.
    placed: bool,
    /// A view changed under its filtered tree: look again once `KEEP` is over.
    wait: bool,
}

#[derive(Default)]
struct Kept {
    /// The picks, without a tree.
    picked: Picked,
    /// The newest tree the instance gave, and the view it's for.
    answer: Option<Answer>,
    /// The view the last ask was for, and when it went.
    asked: Option<(Arc<View>, Instant)>,
}

struct Answer {
    view: Arc<View>,
    own: Arc<View>,
    seq: u64,
}

struct Ask {
    key: Key,
    seq: u64,
    own: Arc<View>,
}

impl Kept {
    /// What a block with the view `own` draws: the picks, and the answer's tree while
    /// it's for this view, or for a while after the view changed, until the new answer
    /// comes, so it doesn't flicker.
    fn shown(&self, own: &View, now: Instant) -> Picked {
        let fresh = |a: &&Answer| {
            *a.own == *own
                || self
                    .asked
                    .as_ref()
                    .is_some_and(|(_, at)| now.saturating_duration_since(*at) < KEEP)
        };
        Picked {
            tree: self.answer.as_ref().filter(fresh).map(|a| a.view.clone()),
            ..self.picked.clone()
        }
    }
}

impl Model {
    /// A filter or a sort picked in the view `view` in `message`: kept, and the
    /// `view.filter` to send for it, or none when nothing's picked any more, as then
    /// the view's own tree shows.
    pub fn view_pick(
        &mut self,
        message: &str,
        view: &str,
        action: &str,
        value: &Value,
    ) -> Option<Value> {
        let key = (message.to_string(), view.to_string());
        let kept = self.picks.by.entry(key.clone()).or_default();
        if !kept.picked.pick(action, value) {
            return None;
        }
        if kept.picked.is_empty() {
            self.picks.by.remove(&key);
        }
        let now = Instant::now();
        let frame = if self.picks.by.contains_key(&key) {
            self.ask_filter(&key, now)
        } else {
            None
        };
        self.place_picks(now);
        frame
    }

    /// The picks in the app `app` on its own forgotten, as it was removed.
    pub(super) fn forget_app_picks(&mut self, app: &str) {
        self.picks.by.remove(&(String::new(), app.to_string()));
        self.picks
            .asks
            .retain(|_, a| !a.key.0.is_empty() || a.key.1 != app);
    }

    /// Whether a view changed under its filtered tree since this was last asked: the
    /// app looks again (`settle_views`) once `KEEP` is over.
    pub fn views_waiting(&mut self) -> bool {
        std::mem::take(&mut self.picks.wait)
    }

    /// Picks placed as they show now. Gives whether a block changed.
    pub fn settle_views(&mut self) -> bool {
        self.settle_picks(Instant::now())
    }

    fn ask_filter(&mut self, key: &Key, now: Instant) -> Option<Value> {
        if self.conn != Some(Conn::Live) {
            return None;
        }
        let own = self.own_view(&key.0, &key.1)?;
        let cmd = self.id(FILTER);
        let kept = self.picks.by.get_mut(key)?;
        let args = if key.0.is_empty() {
            kept.picked.app_args(&key.1)
        } else {
            kept.picked.args(&key.0, &key.1)
        };
        kept.asked = Some((own.clone(), now));
        self.picks.seq += 1;
        self.picks.asks.insert(
            cmd.clone(),
            Ask {
                key: key.clone(),
                seq: self.picks.seq,
                own,
            },
        );
        Some(json!({"t": "cmd", "id": cmd, "name": "view.filter", "args": args}))
    }

    /// The view as it is now, where the chat has it: being written, in a message, or
    /// in a pin; or, without a message, the app `view` open on its own.
    fn own_view(&self, message: &str, view: &str) -> Option<Arc<View>> {
        if message.is_empty() {
            return self
                .apps
                .open
                .as_ref()
                .filter(|o| o.app.id == view)
                .and_then(|o| o.view.clone());
        }
        let find = |blocks: &[Block]| {
            blocks
                .iter()
                .filter_map(|b| b.view.as_ref())
                .find(|v| v.id == view)
                .cloned()
        };
        self.live
            .get(message)
            .and_then(|b| find(b))
            .or_else(|| {
                self.messages
                    .iter()
                    .filter(|m| m.id == message)
                    .find_map(|m| find(&m.blocks))
            })
            .or_else(|| {
                self.pins
                    .iter()
                    .filter(|p| p.message.id == message)
                    .find_map(|p| find(&p.message.blocks))
            })
    }

    /// The instance's tree for a view's picks. A refusal, as for a view with logic,
    /// shows nothing new, and says nothing.
    pub(super) fn take_filter_answer(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with(FILTER) {
            return false;
        }
        let Some(ask) = self.picks.asks.remove(id) else {
            return true;
        };
        let Some(tree) = f
            .pointer("/value/tree")
            .filter(|_| f.get("error").is_none())
        else {
            return true;
        };
        let Some(kept) = self.picks.by.get_mut(&ask.key) else {
            return true;
        };
        // An answer to an older ask, come after a newer one's, is left.
        if kept.answer.as_ref().is_some_and(|a| a.seq > ask.seq) {
            return true;
        }
        if let Some(v) = ask.own.with_tree(tree) {
            kept.answer = Some(Answer {
                view: Arc::new(v),
                own: ask.own,
                seq: ask.seq,
            });
        }
        true
    }

    /// Asks again for each view that changed under its picks, and puts what each shows
    /// on its blocks. Gives whether a block changed.
    pub(super) fn settle_picks(&mut self, now: Instant) -> bool {
        if self.picks.by.is_empty() && !self.picks.placed {
            return false;
        }
        if self.conn != Some(Conn::Live) {
            // Asked again once it's back: what was on its way is lost.
            self.picks.asks.clear();
            for kept in self.picks.by.values_mut() {
                kept.asked = None;
            }
        } else {
            let keys: Vec<Key> = self.picks.by.keys().cloned().collect();
            for key in keys {
                let Some(own) = self.own_view(&key.0, &key.1) else {
                    continue;
                };
                let Some(kept) = self.picks.by.get(&key) else {
                    continue;
                };
                if kept.asked.as_ref().is_some_and(|(v, _)| **v == *own) {
                    continue;
                }
                let showing = kept.answer.is_some();
                if let Some(frame) = self.ask_filter(&key, now) {
                    self.to_send.push(frame);
                    self.picks.wait |= showing;
                }
            }
        }
        self.place_picks(now)
    }

    /// What each view shows for its picks, put on its blocks. Gives whether any
    /// changed.
    fn place_picks(&mut self, now: Instant) -> bool {
        let by = &self.picks.by;
        let mut changed = false;
        for m in self.messages.iter_mut() {
            changed |= place(by, &m.id, &mut m.blocks, now);
        }
        for p in self.pins.iter_mut() {
            changed |= place(by, &p.message.id, &mut p.message.blocks, now);
        }
        for (id, blocks) in self.live.iter_mut() {
            changed |= place(by, id, blocks, now);
        }
        // The app open on its own, by its id.
        let shown = self.apps.open.as_ref().and_then(|o| {
            let v = o.view.as_ref()?;
            by.get(&(String::new(), o.app.id.clone()))
                .map(|k| Arc::new(k.shown(v, now)))
        });
        if self.apps.picked != shown {
            self.apps.picked = shown;
            changed = true;
        }
        self.picks.placed = !self.picks.by.is_empty();
        changed
    }
}

fn place(by: &HashMap<Key, Kept>, message: &str, blocks: &mut [Block], now: Instant) -> bool {
    let mut changed = false;
    for b in blocks.iter_mut() {
        let Some(v) = &b.view else {
            continue;
        };
        let shown = by
            .get(&(message.to_string(), v.id.clone()))
            .map(|k| k.shown(v, now));
        if b.picked.as_deref() != shown.as_ref() {
            b.picked = shown.map(Arc::new);
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn tree(words: &str) -> Value {
        json!({"t": "box", "id": "n0", "c": [
            {"t": "select", "id": "n1", "style": "segmented", "filter": "sales.region", "value": "",
             "options": [{"value": "", "label": "All"}, {"value": "EU", "label": "EU"}, {"value": "US", "label": "US"}]},
            {"t": "text", "id": "n2", "runs": [{"text": words}]}]})
    }

    fn with_view() -> Model {
        let mut m = Model::new();
        m.take(&json!({"t": "core.conn", "state": "live"}));
        let block = json!({"kind": "view", "view": {"id": "view_1", "v": 1, "title": "Sales",
            "width": "fill", "rev": 1, "tree": tree("all rows")}});
        let msg =
            m.message_of(&json!({"id": "msg_1", "role": "agent", "at": 1, "blocks": [block]}));
        m.messages.push(msg);
        m
    }

    fn words(m: &Model) -> String {
        let b = &m.messages[0].blocks[0];
        let v = b
            .picked
            .as_ref()
            .and_then(|p| p.tree.clone())
            .or_else(|| b.view.clone())
            .unwrap();
        let crate::weft::Kind::Text { runs } = &v.tree.c[1].kind else {
            panic!("not text")
        };
        runs[0].text.clone()
    }

    fn answer(id: &Value, words: &str) -> Value {
        json!({"t": "result", "id": id, "value": {"tree": tree(words)}})
    }

    #[test]
    fn a_pick_asks_for_the_views_tree_and_draws_it() {
        let mut m = with_view();
        // Nothing picked: its own tree, nothing asked.
        assert!(m.messages[0].blocks[0].picked.is_none());
        let f = m
            .view_pick(
                "msg_1",
                "view_1",
                "filter",
                &json!({"filter": "sales.region", "value": "EU"}),
            )
            .unwrap();
        assert_eq!(f["name"], "view.filter");
        assert_eq!(
            f["args"],
            json!({"message": "msg_1", "view": "view_1", "filters": {"sales.region": "EU"}, "sort": {}})
        );
        // The control shows the pick at once; the tree is its own until the answer.
        let picked = m.messages[0].blocks[0].picked.clone().unwrap();
        assert_eq!(picked.filter("sales.region").as_deref(), Some("EU"));
        assert_eq!(words(&m), "all rows");
        assert!(m.take(&answer(&f["id"], "EU rows")));
        assert_eq!(words(&m), "EU rows");
        // A sort goes with the filter.
        let f = m
            .view_pick(
                "msg_1",
                "view_1",
                "sort",
                &json!({"table": "n5", "field": "total"}),
            )
            .unwrap();
        assert_eq!(
            (&f["args"]["filters"], &f["args"]["sort"]),
            (&json!({"sales.region": "EU"}), &json!({"n5": "total"}))
        );
        // Until it's answered, the last answer stays.
        assert_eq!(words(&m), "EU rows");
        // Everything taken off: its own tree, and nothing is asked.
        let off = m.view_pick(
            "msg_1",
            "view_1",
            "filter",
            &json!({"filter": "sales.region", "value": ""}),
        );
        assert!(off.is_some());
        m.view_pick(
            "msg_1",
            "view_1",
            "sort",
            &json!({"table": "n5", "field": "total"}),
        );
        assert!(m
            .view_pick(
                "msg_1",
                "view_1",
                "sort",
                &json!({"table": "n5", "field": "total"})
            )
            .is_none());
        assert!(m.messages[0].blocks[0].picked.is_none());
        assert_eq!(words(&m), "all rows");
        // An answer that comes after that is left.
        m.take(&answer(&f["id"], "late"));
        assert_eq!(words(&m), "all rows");
    }

    #[test]
    fn a_refusal_keeps_the_views_own_tree_quietly() {
        let mut m = with_view();
        let f = m
            .view_pick(
                "msg_1",
                "view_1",
                "filter",
                &json!({"filter": "sales.region", "value": "US"}),
            )
            .unwrap();
        m.take(&json!({"t": "result", "id": f["id"], "error": {"code": "bad_request", "message": "This view has logic"}}));
        assert_eq!(words(&m), "all rows");
        assert!(m.notices.is_empty());
    }

    #[test]
    fn the_view_changing_asks_again_with_the_same_picks() {
        let mut m = with_view();
        let f = m
            .view_pick(
                "msg_1",
                "view_1",
                "filter",
                &json!({"filter": "sales.region", "value": "EU"}),
            )
            .unwrap();
        m.take(&answer(&f["id"], "EU rows"));
        m.to_send.clear();
        // Its data changed: a new tree, with its rows, at a new rev.
        m.take(
            &json!({"t": "event", "kind": "view.changed", "message": "msg_1", "view": "view_1",
            "rev": 2, "tree": tree("all rows, new"), "data": {"sales": [{"region": "EU"}]}}),
        );
        assert_eq!(m.to_send.len(), 1);
        let again = m.to_send[0].clone();
        assert_eq!(again["name"], "view.filter");
        assert_eq!(again["args"]["filters"], json!({"sales.region": "EU"}));
        assert!(m.views_waiting());
        // The last filtered tree stays for a moment, so it doesn't flicker.
        assert_eq!(words(&m), "EU rows");
        // Its answer swaps in.
        m.take(&answer(&again["id"], "EU rows, new"));
        assert_eq!(words(&m), "EU rows, new");
        assert_eq!(m.messages[0].blocks[0].view.as_ref().unwrap().rev, 2);
        // The same view again asks nothing.
        m.to_send.clear();
        m.take(&json!({"t": "event", "kind": "view.changed", "message": "msg_2", "view": "view_1", "rev": 3}));
        assert!(m.to_send.is_empty());
    }

    #[test]
    fn a_slow_answer_shows_the_views_new_tree_meanwhile() {
        let mut m = with_view();
        let f = m
            .view_pick(
                "msg_1",
                "view_1",
                "filter",
                &json!({"filter": "sales.region", "value": "EU"}),
            )
            .unwrap();
        m.take(&answer(&f["id"], "EU rows"));
        m.take(
            &json!({"t": "event", "kind": "view.changed", "message": "msg_1", "view": "view_1",
            "rev": 2, "tree": tree("all rows, new")}),
        );
        assert_eq!(words(&m), "EU rows");
        // Once the wait is over, the view's own new tree, until the answer comes.
        assert!(m.settle_picks(Instant::now() + KEEP + Duration::from_millis(10)));
        assert_eq!(words(&m), "all rows, new");
    }

    #[test]
    fn an_app_on_its_own_keeps_its_picks_by_its_id() {
        let mut m = with_view();
        let open = m.open_app("app_1");
        let view = |words: &str, rev: i64| {
            json!({"id": "view_1", "v": 1, "title": "Sales", "width": "fill", "rev": rev,
                "tree": tree(words), "app": {"id": "app_1", "name": "Sales", "icon": "chart-line"}})
        };
        m.take(&json!({"t": "result", "id": open["id"], "value": {
            "app": {"id": "app_1", "name": "Sales", "icon": "chart-line", "agent": "a_1"},
            "view": view("all rows", 1)}}));
        let pick = json!({"filter": "sales.region", "value": "EU"});
        let f = m.app_pick("filter", &pick).unwrap();
        assert_eq!(
            f["args"],
            json!({"app": "app_1", "filters": {"sales.region": "EU"}, "sort": {}})
        );
        // Its own: the same view in a message isn't picked.
        assert!(m.messages[0].blocks[0].picked.is_none());
        let shown = |m: &Model| {
            let p = m.apps.picked.clone()?;
            let t = p.tree.clone()?;
            let crate::weft::Kind::Text { runs } = &t.tree.c[1].kind else {
                return None;
            };
            Some(runs[0].text.clone())
        };
        m.take(&answer(&f["id"], "EU rows"));
        assert_eq!(shown(&m).as_deref(), Some("EU rows"));
        // The app changed: asked again with the same picks.
        m.to_send.clear();
        m.take(
            &json!({"t": "event", "kind": "app.changed", "app": "app_1", "rev": 2,
            "tree": tree("all rows, new")}),
        );
        assert_eq!(m.to_send.len(), 1);
        assert_eq!(m.to_send[0]["args"]["app"], "app_1");
        // Closed and open again, its picks are still there on this device.
        m.close_app();
        assert!(m.apps.picked.is_none());
        let again = m.open_app("app_1");
        m.take(&json!({"t": "result", "id": again["id"], "value": {
            "app": {"id": "app_1", "name": "Sales", "icon": "chart-line", "agent": "a_1"},
            "view": view("all rows, new", 2)}}));
        let picked = m.apps.picked.clone().unwrap();
        assert_eq!(picked.filter("sales.region").as_deref(), Some("EU"));
        // Removed, they're forgotten.
        m.take(&json!({"t": "event", "kind": "app.removed", "app": "app_1"}));
        assert!(m.apps.picked.is_none() && m.picks.by.is_empty());
    }

    #[test]
    fn picks_are_asked_again_after_a_reconnect() {
        let mut m = with_view();
        m.take(&json!({"t": "core.conn", "state": "offline", "retry_ms": 1000}));
        // Picked while offline: kept, asked once it's back.
        assert!(m
            .view_pick(
                "msg_1",
                "view_1",
                "filter",
                &json!({"filter": "sales.region", "value": "EU"})
            )
            .is_none());
        m.to_send.clear();
        m.take(&json!({"t": "core.conn", "state": "live"}));
        assert_eq!(m.to_send.len(), 1);
        assert_eq!(m.to_send[0]["name"], "view.filter");
    }
}
