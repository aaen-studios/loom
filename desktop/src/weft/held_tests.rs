// A form the person filled in part of and didn't send, in a chat they left and came back
// to (GH #725): its fields still hold what they picked until it's sent, and only on the
// server it was filled in on.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// Not `super::*`: GPUI Kit's `test` would stand for the `#[test]` `gpui::test` makes.
use gpui::{
    div, px, size, Context, Entity, IntoElement, Modifiers, ParentElement as _, Render,
    Styled as _, TestAppContext, VisualTestContext, Window,
};
use serde_json::{json, Value};

use super::draw::{here, Act, WeftView};
use super::View;
use crate::app::Palette;

/// A form whose sending wakes its agent: a list of choices and a Send row.
fn form() -> Arc<View> {
    let field = json!({"h": 34, "fg": "@ink", "size": 13, "p": [0, 12, 0, 12],
                       "bw": [1, 1, 1, 1], "r": [8, 8, 8, 8], "bc": "@line-strong"});
    let tree = json!({"t": "box", "id": "n0", "form": {"action": "agent"},
                      "s": {"display": "flex", "dir": "col", "gap": [12, 12]}, "c": [
        {"t": "select", "id": "ride", "name": "Ride", "s": field, "style": "menu", "value": "Bus",
         "options": [{"value": "Bus", "label": "Bus"}, {"value": "Bike", "label": "Bike"},
                     {"value": "Train", "label": "Train"}]},
        {"t": "box", "id": "send", "press": {"submit": true},
         "c": [{"t": "text", "id": "send-t", "runs": [{"text": "Send"}]}]},
    ]});
    Arc::new(View::of(&json!({"id": "trip", "rev": 1, "tree": tree})).unwrap())
}

struct Host {
    view: Arc<View>,
    /// Whether its chat is the one on screen.
    shown: bool,
    acts: Rc<RefCell<Vec<Act>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::new(false);
        let acts = self.acts.clone();
        let mut d = div().size_full().p(px(16.0));
        if self.shown {
            d = d.child(WeftView::new(
                self.view.clone(),
                None,
                "m1/0",
                p,
                p.ink,
                560.0,
                1.0,
                &HashMap::new(),
                Rc::new(move |a: Act, _| acts.borrow_mut().push(a)),
            ));
        }
        d
    }
}

type Opened = (VisualTestContext, Entity<Host>, Rc<RefCell<Vec<Act>>>);

fn open(cx: &mut TestAppContext) -> Opened {
    cx.update(gpui_kit::init);
    let acts: Rc<RefCell<Vec<Act>>> = Rc::default();
    let heard = acts.clone();
    let window = cx.open_window(size(px(600.0), px(500.0)), move |_, _| Host {
        view: form(),
        shown: true,
        acts: heard,
    });
    let host = window.root(cx).expect("the window has its host");
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    (cx, host, acts)
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    cx.run_until_parked();
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// Its chat left for `frames` frames, then opened again.
fn leave_and_come_back(cx: &mut VisualTestContext, host: &Entity<Host>, frames: usize) {
    host.update(cx, |h, cx| {
        h.shown = false;
        cx.notify();
    });
    for _ in 0..frames {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
    }
    cx.run_until_parked();
    host.update(cx, |h, cx| {
        h.shown = true;
        cx.notify();
    });
    cx.run_until_parked();
}

/// What the form said its Ride was the last time it was sent.
fn sent_ride(acts: &Rc<RefCell<Vec<Act>>>) -> Option<Value> {
    acts.borrow()
        .iter()
        .rev()
        .find(|a| a.action == "agent")
        .map(|a| a.values["Ride"].clone())
}

#[gpui::test]
fn a_pick_not_sent_is_still_there_after_its_chat_is_left(cx: &mut TestAppContext) {
    let (mut cx, host, acts) = open(cx);
    press(&mut cx, "weft-select-ride");
    press(&mut cx, "weft-option-ride-1");
    leave_and_come_back(&mut cx, &host, 3);
    press(&mut cx, "weft-text-send-t");
    assert_eq!(sent_ride(&acts), Some(json!("Bike")));
}

#[gpui::test]
fn a_form_sent_is_let_go_once_its_chat_is_left(cx: &mut TestAppContext) {
    let (mut cx, host, acts) = open(cx);
    press(&mut cx, "weft-select-ride");
    press(&mut cx, "weft-option-ride-2");
    press(&mut cx, "weft-text-send-t");
    assert_eq!(sent_ride(&acts), Some(json!("Train")));
    // Sent, it's the instance's to lock and show; nothing of it is held here.
    leave_and_come_back(&mut cx, &host, 3);
    press(&mut cx, "weft-text-send-t");
    assert_eq!(sent_ride(&acts), Some(json!("Bus")));
}

#[gpui::test]
fn another_servers_view_with_the_same_ids_starts_as_its_tree_says(cx: &mut TestAppContext) {
    let (mut cx, host, acts) = open(cx);
    press(&mut cx, "weft-select-ride");
    press(&mut cx, "weft-option-ride-1");
    host.update(&mut cx, |h, cx| {
        h.shown = false;
        cx.notify();
    });
    cx.run_until_parked();
    here("work");
    leave_and_come_back(&mut cx, &host, 1);
    press(&mut cx, "weft-text-send-t");
    assert_eq!(sent_ride(&acts), Some(json!("Bus")));
    // Back on the first server, its pick is there.
    here("");
    leave_and_come_back(&mut cx, &host, 1);
    press(&mut cx, "weft-text-send-t");
    assert_eq!(sent_ride(&acts), Some(json!("Bike")));
}
