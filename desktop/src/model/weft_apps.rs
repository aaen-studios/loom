//! The person's saved apps (docs/weft-spec.md, "Apps"; protocol.md, "Apps"): views kept
//! by name, with one state wherever they're open. The instance keeps them and runs each
//! one's logic; this keeps the list (`app.list`), the app open on its own (`app.open`),
//! and every view open from an app as `app.changed` says, wherever this app has it.
//! `apps_ui` draws them: the chip in a reply, the app beside the chat, Ctrl+K's Apps,
//! and Settings › Skills' Apps tab, each drawn small (`app.list` with `views`), to
//! open or remove. A view's menu saves one as an app (`app.save`).

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{json, Value};

use super::{s, Block, Conn, Model};
use crate::weft::{Op, View};

const LIST: &str = "app.apps_list";
const VIEWS: &str = "app.apps_views";
const OPEN: &str = "app.app_open";
const CLOSE: &str = "app.app_close";
const SAVE: &str = "app.app_save";
const REMOVE: &str = "app.app_remove";
const ACT: &str = "app.view_action";

/// One of the person's apps, as `app.list` gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub icon_ops: Arc<Vec<Op>>,
    /// The view's title.
    pub title: String,
    /// The agent that saved it.
    pub agent: String,
    pub at: i64,
    pub logic: bool,
}

impl App {
    fn of(v: &Value) -> App {
        App {
            id: s(v, "id"),
            name: s(v, "name"),
            icon: s(v, "icon"),
            icon_ops: crate::weft::icon_ops(v),
            title: s(v, "title"),
            agent: s(v, "agent"),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            logic: v.get("logic").and_then(Value::as_bool) == Some(true),
        }
    }
}

/// The app open on its own, and its view as it is now, once `app.open` answered.
#[derive(Clone, Debug)]
pub struct Open {
    pub app: App,
    pub view: Option<Arc<View>>,
    /// The fields of a form of it the instance refused, with their words.
    pub invalid: Option<Arc<crate::weft::Invalid>>,
}

#[derive(Default)]
pub struct Apps {
    /// The person's apps, oldest first, once `app.list` answered.
    pub list: Option<Vec<App>>,
    /// The app open on its own: its id, asked for until it's answered.
    pub open: Option<Open>,
    asked: Option<String>,
    /// The `app.open` sent last, whose answer is the one taken.
    open_cmd: Option<String>,
    /// Whether the instance was told of the app open here since it connected.
    told: bool,
    /// Why the last `app.open` was refused, for the panel to say.
    pub refused: Option<String>,
    /// Each app's view as it is now, by its id, once `app.list` with `views` answered,
    /// for Settings to draw it small.
    pub views: HashMap<String, Arc<View>>,
    /// The filters and sorts picked in the app open on its own, with the instance's
    /// tree for them (`weft_picks`, kept by the app's id).
    pub picked: Option<Arc<crate::weft::picks::Picked>>,
    /// The chat a reply in the app open on its own went to, its agent's and its own id,
    /// for the app to open beside it.
    pub chat_to_open: Option<(String, String)>,
}

impl Apps {
    /// The connection went: the instance is told of the open app again once it's back.
    pub(super) fn lost(&mut self) {
        self.told = false;
    }

    /// The id of the app open here, or asked for.
    pub fn id(&self) -> Option<String> {
        self.asked
            .clone()
            .or_else(|| self.open.as_ref().map(|o| o.app.id.clone()))
    }
}

impl Model {
    /// Asks for the person's apps (`app.list`), for Ctrl+K to find.
    pub fn load_apps(&mut self) -> Value {
        let id = self.id(LIST);
        json!({"t": "cmd", "id": id, "name": "app.list"})
    }

    /// Asks for the person's apps with each one's view as it is now, for Settings ›
    /// Skills to draw them small.
    pub fn load_app_views(&mut self) -> Value {
        let id = self.id(VIEWS);
        json!({"t": "cmd", "id": id, "name": "app.list", "args": {"views": true}})
    }

    /// Keeps the view `view` in `message` as one of the person's apps, by `name`
    /// (`app.save`): it becomes the app, with its chip after it.
    pub fn save_app(&mut self, message: &str, view: &str, name: &str) -> Value {
        let id = self.id(SAVE);
        json!({"t": "cmd", "id": id, "name": "app.save", "args": {"message": message, "view": view, "name": name}})
    }

    /// Removes the app `app` (`app.remove`), which the person said yes to. Where it was
    /// open, the view stays as it is; `app.removed` takes it off the list.
    pub fn remove_app(&mut self, app: &str) -> Value {
        let id = self.id(REMOVE);
        json!({"t": "cmd", "id": id, "name": "app.remove", "args": {"app": app}})
    }

    /// A filter or a sort picked in the app open on its own: kept by its id, and the
    /// `view.filter` to send for it (`weft_picks`), or none.
    pub fn app_pick(&mut self, action: &str, value: &Value) -> Option<Value> {
        let app = self.apps.open.as_ref()?.app.id.clone();
        self.view_pick("", &app, action, value)
    }

    /// Opens the app `app` (its id or name) on its own: the instance answers with it
    /// and its view, runs its logic while it's open, and sends its changes.
    pub fn open_app(&mut self, app: &str) -> Value {
        self.apps.asked = Some(app.to_string());
        self.apps.refused = None;
        self.apps.told = true;
        let id = self.id(OPEN);
        self.apps.open_cmd = Some(id.clone());
        json!({"t": "cmd", "id": id, "name": "app.open", "args": {"app": app}})
    }

    /// Closes the app open on its own, telling the instance, or none when none is.
    pub fn close_app(&mut self) -> Option<Value> {
        let app = self.apps.id()?;
        self.apps.open = None;
        self.apps.asked = None;
        self.apps.open_cmd = None;
        self.apps.picked = None;
        let told = std::mem::take(&mut self.apps.told);
        if !told || self.conn != Some(Conn::Live) {
            return None;
        }
        let id = self.id(CLOSE);
        Some(json!({"t": "cmd", "id": id, "name": "app.close", "args": {"app": app}}))
    }

    /// After a reconnect, the app open here is opened again, so its logic runs and
    /// its view is as it is now. None when nothing's open, or it's been said.
    pub fn reopen_app(&mut self) -> Option<Value> {
        if self.apps.told || self.conn != Some(Conn::Live) {
            return None;
        }
        let app = self.apps.id()?;
        Some(self.open_app(&app))
    }

    /// A press or a field's change in the app open on its own: `view.event` with its
    /// handler, `view.keep` for a kept field, or `view.action` for an action of a view
    /// without logic, a form's reply with its `values`, which the instance checks first.
    pub fn app_action(
        &mut self,
        action: &str,
        value: Value,
        node: &str,
        values: Value,
    ) -> Option<Value> {
        let app = self.apps.open.as_ref()?.app.id.clone();
        let cmd = self.id(ACT);
        let part = |k: &str| value.get(k).cloned().unwrap_or(Value::Null);
        let (name, args) = if action == "event" {
            (
                "view.event",
                json!({"app": app, "node": part("node"), "handler": part("handler"), "value": part("value")}),
            )
        } else if action == "keep" {
            (
                "view.keep",
                json!({"app": app, "name": part("name"), "value": part("value")}),
            )
        } else {
            let mut args = json!({"app": app, "action": action, "value": value});
            if !node.is_empty() {
                args["node"] = json!(node);
            }
            if action == "reply" && !values.is_null() {
                args["values"] = values;
            }
            ("view.action", args)
        };
        Some(json!({"t": "cmd", "id": cmd, "name": name, "args": args}))
    }

    /// The answer to `app.list`, `app.open`, `app.save`, `app.remove` or a press in the
    /// app open on its own, when `id` is one of theirs.
    pub(super) fn take_app_answer(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with(LIST) || id.starts_with(VIEWS) {
            if let Some(Value::Array(list)) = f.pointer("/value/apps") {
                self.apps.list = Some(list.iter().map(App::of).collect());
                if id.starts_with(VIEWS) {
                    self.apps.views = list
                        .iter()
                        .filter_map(|a| Some((s(a, "id"), Arc::new(View::of(a.get("view")?)?))))
                        .collect();
                }
            }
            return true;
        }
        if id.starts_with(SAVE) || id.starts_with(REMOVE) {
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
            } else if let Some(a) = f.pointer("/value/app") {
                let app = App::of(a);
                if let Some(list) = self
                    .apps
                    .list
                    .as_mut()
                    .filter(|l| !l.iter().any(|x| x.id == app.id))
                {
                    list.push(app);
                }
                // Settings › Skills drew the apps small: asked again, so the new one is too.
                if !self.apps.views.is_empty() {
                    let again = self.load_app_views();
                    self.to_send.push(again);
                }
            }
            return true;
        }
        // A reply in the app open on its own went to the chat it was saved in, which
        // opens beside it.
        if id.starts_with(ACT) {
            if let Some(e) = f.get("error") {
                // A form with fields that aren't right says so under them (`view.invalid`).
                if s(e, "code") != "invalid" {
                    self.notices.push(s(e, "message"));
                }
            } else if let Some(c) = f.pointer("/value/conversation").and_then(Value::as_str) {
                if let Some(open) = &self.apps.open {
                    self.apps.chat_to_open = Some((open.app.agent.clone(), c.to_string()));
                }
            }
            return true;
        }
        if id.starts_with(CLOSE) {
            return true;
        }
        if !id.starts_with(OPEN) {
            return false;
        }
        // An answer to an app asked for before the one asked for now is left.
        if self.apps.open_cmd.as_deref() != Some(id) {
            return true;
        }
        self.apps.open_cmd = None;
        let Some(asked) = self.apps.asked.take() else {
            return true;
        };
        if let Some(e) = f.get("error") {
            // It's closed here, so it isn't asked for again on its own.
            self.apps.refused = Some(s(e, "message"));
            self.apps.open = None;
            self.apps.told = false;
            return true;
        }
        let Some(v) = f.get("value") else {
            return true;
        };
        let app = App::of(v.get("app").unwrap_or(&Value::Null));
        // Asked by its name, it's known by its id from now on.
        if app.id.is_empty() {
            self.apps.asked = Some(asked);
            return true;
        }
        self.apps.open = Some(Open {
            app,
            view: v.get("view").and_then(View::of).map(Arc::new),
            invalid: None,
        });
        true
    }

    /// An app changed (`app.changed`): each view open from it, in every message this
    /// app has, the reply being written and the app open on its own.
    pub(super) fn app_changed(&mut self, f: &Value) {
        let app = s(f, "app");
        let change = |blocks: &mut [Block]| {
            for b in blocks.iter_mut() {
                let Some(v) = b
                    .view
                    .as_ref()
                    .filter(|v| v.app.as_ref().is_some_and(|a| a.id == app))
                else {
                    continue;
                };
                if let Some(new) = v.changed(f) {
                    b.view = Some(Arc::new(new));
                }
            }
        };
        for m in self.messages.iter_mut() {
            change(&mut m.blocks);
        }
        for p in self.pins.iter_mut() {
            change(&mut p.message.blocks);
        }
        for blocks in self.live.values_mut() {
            change(blocks);
        }
        if let Some(open) = self.apps.open.as_mut().filter(|o| o.app.id == app) {
            if let Some(new) = open.view.as_ref().and_then(|v| v.changed(f)) {
                if let Some(a) = &new.app {
                    open.app.name = a.name.clone();
                    open.app.icon = a.icon.clone();
                    open.app.icon_ops = a.icon_ops.clone();
                }
                open.view = Some(Arc::new(new));
            }
        }
        if let Some(new) = self.apps.views.get(&app).and_then(|v| v.changed(f)) {
            self.apps.views.insert(app.clone(), Arc::new(new));
        }
        // Renamed, or given a new icon: the list has it so.
        if let Some(a) = f.pointer("/view/app") {
            for item in self.apps.list.iter_mut().flatten().filter(|x| x.id == app) {
                item.name = s(a, "name");
                item.icon = s(a, "icon");
                item.icon_ops = crate::weft::icon_ops(a);
            }
        }
    }

    /// An app was removed (`app.removed`): it leaves the list, and closes here. The
    /// views it was open in come again as `message.updated`, no longer the app's.
    pub(super) fn app_removed(&mut self, f: &Value) {
        let app = s(f, "app");
        if let Some(list) = self.apps.list.as_mut() {
            list.retain(|a| a.id != app);
        }
        self.apps.views.remove(&app);
        self.forget_app_picks(&app);
        if self.apps.id().as_deref() == Some(app.as_str()) {
            self.apps.open = None;
            self.apps.asked = None;
            self.apps.told = false;
            self.apps.picked = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(words: &str) -> Value {
        json!({"t": "text", "id": "n0", "runs": [{"text": words}]})
    }

    fn words(v: &View) -> String {
        let crate::weft::Kind::Text { runs } = &v.tree.kind else {
            panic!("not text")
        };
        runs[0].text.clone()
    }

    fn app_view(id: &str, rev: i64, said: &str) -> Value {
        json!({"id": id, "v": 1, "title": "Drum machine", "width": "fill", "rev": rev, "logic": true,
            "tree": tree(said), "app": {"id": "app_1", "name": "drum machine", "icon": "drum"}})
    }

    #[test]
    fn a_view_open_from_an_app_changes_with_it_everywhere() {
        let mut m = Model::new();
        let saved = json!({"id": "msg_1", "role": "agent", "at": 1, "blocks": [
            {"kind": "view", "view": app_view("drums", 2, "102 bpm")},
            {"kind": "app", "app": {"id": "app_1", "name": "drum machine", "icon": "drum", "agent": "a_1"}}]});
        let opened = json!({"id": "msg_2", "role": "agent", "at": 2, "blocks": [
            {"kind": "view", "view": app_view("drums-2", 2, "102 bpm")},
            {"kind": "view", "view": {"id": "other", "v": 1, "rev": 0, "tree": tree("other")}}]});
        let msg = m.message_of(&saved);
        m.messages.push(msg);
        let msg = m.message_of(&opened);
        m.messages.push(msg);
        let chip = m.messages[0].blocks[1].app.clone().unwrap();
        assert_eq!(
            (chip.id.as_str(), chip.name.as_str(), chip.agent.as_str()),
            ("app_1", "drum machine", "a_1")
        );
        let v = m.messages[1].blocks[0].view.clone().unwrap();
        assert_eq!(v.app.as_ref().unwrap().icon, "drum");
        // Its state and tree, in both replies; the other view stays.
        assert!(
            m.take(&json!({"t": "event", "kind": "app.changed", "app": "app_1",
            "rev": 3, "tree": tree("103 bpm"), "state": {"bpm": 103}}))
        );
        let first = m.messages[0].blocks[0].view.clone().unwrap();
        let second = m.messages[1].blocks[0].view.clone().unwrap();
        assert_eq!((words(&first), first.rev), ("103 bpm".to_string(), 3));
        assert_eq!(
            (words(&second), second.id.as_str()),
            ("103 bpm".to_string(), "drums-2")
        );
        assert_eq!(
            words(m.messages[1].blocks[1].view.as_ref().unwrap()),
            "other"
        );
        // An older change doesn't undo a newer one.
        m.take(&json!({"t": "event", "kind": "app.changed", "app": "app_1", "rev": 1, "tree": tree("1 bpm")}));
        assert_eq!(
            words(m.messages[0].blocks[0].view.as_ref().unwrap()),
            "103 bpm"
        );
        // All of it, as update_view changes it, keeping each one's own id.
        m.take(
            &json!({"t": "event", "kind": "app.changed", "app": "app_1", "rev": 4,
            "view": app_view("drums", 4, "90 bpm")}),
        );
        let whole = m.messages[1].blocks[0].view.clone().unwrap();
        assert_eq!(
            (words(&whole), whole.id.as_str(), whole.rev),
            ("90 bpm".to_string(), "drums-2", 4)
        );
    }

    #[test]
    fn an_app_opens_on_its_own_and_closes() {
        let mut m = Model::new();
        m.conn = Some(Conn::Live);
        let list = m.load_apps();
        assert_eq!(list["name"], "app.list");
        m.take(&json!({"t": "result", "id": list["id"], "value": {"apps": [
            {"id": "app_1", "name": "drum machine", "icon": "drum", "title": "Drum machine", "agent": "a_1", "at": 5, "logic": true}]}}));
        assert_eq!(m.apps.list.as_ref().unwrap()[0].name, "drum machine");
        let open = m.open_app("drum machine");
        assert_eq!(
            (open["name"].as_str(), open["args"]["app"].as_str()),
            (Some("app.open"), Some("drum machine"))
        );
        m.take(&json!({"t": "result", "id": open["id"], "value": {
            "app": {"id": "app_1", "name": "drum machine", "icon": "drum"},
            "view": app_view("drums", 3, "102 bpm")}}));
        let o = m.apps.open.clone().unwrap();
        assert_eq!(
            (o.app.id.as_str(), words(o.view.as_ref().unwrap())),
            ("app_1", "102 bpm".to_string())
        );
        // Its changes come as app.changed, and a press goes by the app.
        m.take(&json!({"t": "event", "kind": "app.changed", "app": "app_1", "rev": 4, "tree": tree("103 bpm")}));
        assert_eq!(
            words(m.apps.open.as_ref().unwrap().view.as_ref().unwrap()),
            "103 bpm"
        );
        let press = m
            .app_action(
                "event",
                json!({"handler": "h1", "node": "n3", "value": null}),
                "",
                Value::Null,
            )
            .unwrap();
        assert_eq!(
            (press["name"].as_str(), press["args"]["app"].as_str()),
            (Some("view.event"), Some("app_1"))
        );
        // A kept field goes by the app too.
        let kept = m
            .app_action(
                "keep",
                json!({"name": "boots", "value": true}),
                "",
                Value::Null,
            )
            .unwrap();
        assert_eq!(
            (
                kept["name"].as_str(),
                kept["args"]["app"].as_str(),
                kept["args"]["name"].as_str()
            ),
            (Some("view.keep"), Some("app_1"), Some("boots"))
        );
        assert_eq!(kept["args"]["value"], true);
        // Gone, it's opened again on reconnect; then closed.
        assert!(m.reopen_app().is_none());
        m.apps.lost();
        let again = m.reopen_app().unwrap();
        assert_eq!(again["args"]["app"], "app_1");
        m.take(&json!({"t": "result", "id": again["id"], "value": {
            "app": {"id": "app_1", "name": "drum machine", "icon": "drum"},
            "view": app_view("drums", 4, "103 bpm")}}));
        let closed = m.close_app().unwrap();
        assert_eq!(
            (closed["name"].as_str(), closed["args"]["app"].as_str()),
            (Some("app.close"), Some("app_1"))
        );
        assert!(m.apps.open.is_none() && m.close_app().is_none());
        // Removed, it leaves the list.
        m.take(&json!({"t": "event", "kind": "app.removed", "app": "app_1"}));
        assert!(m.apps.list.as_ref().unwrap().is_empty());
    }

    #[test]
    fn an_app_is_saved_listed_with_its_view_and_removed() {
        let mut m = Model::new();
        m.conn = Some(Conn::Live);
        let list = m.load_app_views();
        assert_eq!(
            (list["name"].as_str(), &list["args"]),
            (Some("app.list"), &json!({"views": true}))
        );
        m.take(&json!({"t": "result", "id": list["id"], "value": {"apps": [
            {"id": "app_1", "name": "drum machine", "icon": "drum", "title": "Drum machine",
             "agent": "a_1", "at": 5, "logic": true, "view": app_view("drums", 2, "102 bpm")}]}}));
        assert_eq!(m.apps.list.as_ref().unwrap().len(), 1);
        assert_eq!(words(&m.apps.views["app_1"]), "102 bpm");
        // Drawn small as it is now.
        m.take(&json!({"t": "event", "kind": "app.changed", "app": "app_1", "rev": 3, "tree": tree("103 bpm")}));
        assert_eq!(words(&m.apps.views["app_1"]), "103 bpm");
        // Saved from a view's menu, it's listed.
        let save = m.save_app("msg_1", "view_2", "Packing");
        assert_eq!(
            (save["name"].as_str(), &save["args"]),
            (
                Some("app.save"),
                &json!({"message": "msg_1", "view": "view_2", "name": "Packing"})
            )
        );
        m.take(&json!({"t": "result", "id": save["id"], "value": {"app":
            {"id": "app_2", "name": "Packing", "icon": "app-window", "agent": "a_1", "at": 6}}}));
        assert_eq!(m.apps.list.as_ref().unwrap()[1].name, "Packing");
        // Drawn small in Settings already, the list is asked for again, so it is too.
        assert!(m
            .to_send
            .iter()
            .any(|f| f["name"] == "app.list" && f["args"]["views"] == true));
        // A name that's taken is said.
        let again = m.save_app("msg_1", "view_3", "Packing");
        m.take(
            &json!({"t": "result", "id": again["id"], "error": {"code": "bad_request",
            "message": "You have an app called Packing already."}}),
        );
        assert_eq!(m.notices, vec!["You have an app called Packing already."]);
        assert_eq!(m.apps.list.as_ref().unwrap().len(), 2);
        // Removed: asked by its id, and gone once app.removed says so.
        let remove = m.remove_app("app_1");
        assert_eq!(
            (remove["name"].as_str(), &remove["args"]),
            (Some("app.remove"), &json!({"app": "app_1"}))
        );
        m.take(&json!({"t": "result", "id": remove["id"], "value": {}}));
        m.take(&json!({"t": "event", "kind": "app.removed", "app": "app_1"}));
        assert_eq!(m.apps.list.as_ref().unwrap()[0].id, "app_2");
        assert!(m.apps.views.is_empty());
    }

    #[test]
    fn a_reply_in_an_app_on_its_own_opens_the_chat_it_was_saved_in() {
        let mut m = Model::new();
        m.conn = Some(Conn::Live);
        let open = m.open_app("app_1");
        m.take(&json!({"t": "result", "id": open["id"], "value": {
            "app": {"id": "app_1", "name": "Packing", "icon": "app-window", "agent": "a_1"},
            "view": app_view("packing", 1, "4 things")}}));
        let reply = m
            .app_action("reply", json!("Pack it all"), "n7", Value::Null)
            .unwrap();
        assert_eq!(reply["name"], "view.action");
        assert_eq!(
            reply["args"],
            json!({"app": "app_1", "action": "reply", "value": "Pack it all", "node": "n7"})
        );
        m.take(&json!({"t": "result", "id": reply["id"], "value": {"conversation": "c_1"}}));
        assert_eq!(
            m.apps.chat_to_open,
            Some(("a_1".to_string(), "c_1".to_string()))
        );
        // Its chat gone, it says so.
        let reply = m
            .app_action("reply", json!("Again"), "", Value::Null)
            .unwrap();
        m.take(
            &json!({"t": "result", "id": reply["id"], "error": {"code": "not_found",
            "message": "The chat it was saved in is gone."}}),
        );
        assert_eq!(m.notices, vec!["The chat it was saved in is gone."]);
        // A form's reply takes its values, for the instance to check; refused, its
        // fields say why, with no notice.
        let form = m
            .app_action("reply", json!("Email: "), "n9", json!({"email": ""}))
            .unwrap();
        assert_eq!(form["args"]["values"], json!({"email": ""}));
        m.take(&json!({"t": "view.invalid", "app": "app_1", "node": "n9",
            "errors": {"n10": "Fill this in"}}));
        m.take(
            &json!({"t": "result", "id": form["id"], "error": {"code": "invalid",
            "message": "Some fields aren't right."}}),
        );
        assert_eq!(m.notices.len(), 1);
        assert!(m.apps.open.as_ref().unwrap().invalid.is_some());
    }

    #[test]
    fn an_app_that_isnt_there_says_so() {
        let mut m = Model::new();
        m.conn = Some(Conn::Live);
        let open = m.open_app("nothing");
        m.take(&json!({"t": "result", "id": open["id"], "error": {"code": "not_found", "message": "There's no app nothing."}}));
        assert!(m.apps.open.is_none());
        assert_eq!(m.apps.refused.as_deref(), Some("There's no app nothing."));
    }

    #[test]
    fn only_the_app_asked_for_last_opens() {
        let mut m = Model::new();
        m.conn = Some(Conn::Live);
        let answer = |id: &Value, app: &str| {
            json!({"t": "result", "id": id, "value": {
                "app": {"id": app, "name": app, "icon": "drum"}, "view": app_view("drums", 1, app)}})
        };
        let first = m.open_app("app_1");
        let second = m.open_app("app_2");
        // The first's answer, come late, is left.
        m.take(&answer(&first["id"], "app_1"));
        assert_eq!(m.apps.id().as_deref(), Some("app_2"));
        assert!(m.apps.open.is_none());
        m.take(&answer(&second["id"], "app_2"));
        assert_eq!(m.apps.open.as_ref().unwrap().app.id, "app_2");
        // Refused when it's opened again after a reconnect, it isn't asked for again.
        m.apps.lost();
        let again = m.reopen_app().unwrap();
        m.take(&json!({"t": "result", "id": again["id"], "error": {"code": "bad_request", "message": "Views aren't on."}}));
        assert!(m.apps.open.is_none() && m.reopen_app().is_none());
        assert_eq!(m.apps.refused.as_deref(), Some("Views aren't on."));
    }
}
