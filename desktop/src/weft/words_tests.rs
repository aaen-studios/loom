// A view's words select and copy as a message's do (LOO-768): a drag selects them,
// Ctrl+C (⌘C) puts them on the clipboard as plain words and nothing else, what the
// view hides isn't taken, a button's or a row's that drags words stay the control's,
// and a link still opens. And a text in a row shrinks to its widest word and wraps, as
// CSS has it, inside its card (LOO-697).
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// Not `super::*`: GPUI Kit's `test` would stand for the `#[test]` `gpui::test` makes.
use gpui::{
    div, point, px, size, AppContext as _, Bounds, ClipboardEntry, Context, FocusHandle,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, Render, Styled as _, TestAppContext,
    VisualTestContext, Window,
};
use gpui_kit::base::{Root, TextSelection};
use serde_json::{json, Value};

use super::draw::{Act, WeftView};
use super::View;
use crate::app::Palette;

struct Host {
    view: Arc<View>,
    wide: f32,
    acts: Rc<RefCell<Vec<Act>>>,
    // Where the keys go, as the chat has them, so Ctrl+C reaches the app's root.
    keys: FocusHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let acts = self.acts.clone();
        let p = Palette::new(false);
        div()
            .size_full()
            .p(px(16.0))
            .track_focus(&self.keys)
            .child(div().w(px(self.wide)).child(WeftView::new(
                self.view.clone(),
                None,
                "m1",
                p,
                p.ink,
                self.wide,
                1.0,
                &HashMap::new(),
                Rc::new(move |a: Act, _| acts.borrow_mut().push(a)),
            )))
    }
}

fn text(id: &str, words: &str) -> Value {
    json!({"t": "text", "id": id, "runs": [{"text": words}]})
}

/// `tree` in a window, `wide` across, with the app's root around it as each of loom's
/// windows has (its selection layer and Ctrl+C), and what its presses did.
fn open(
    cx: &mut TestAppContext,
    tree: Value,
    wide: f32,
) -> (VisualTestContext, Rc<RefCell<Vec<Act>>>) {
    cx.update(gpui_kit::init);
    let acts: Rc<RefCell<Vec<Act>>> = Rc::default();
    let heard = acts.clone();
    let view = Arc::new(View::of(&json!({"id": "v1", "rev": 1, "tree": tree})).unwrap());
    let keys = cx.update(|cx| cx.focus_handle());
    let focus = keys.clone();
    let window = cx.open_window(size(px(wide + 32.0), px(600.0)), move |window, cx| {
        let host = cx.new(|_| Host {
            view,
            wide,
            acts: heard,
            keys,
        });
        Root::new(host, window, cx)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    cx.update(|window, cx| window.focus(&focus, cx));
    draw(&mut cx);
    (cx, acts)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, id: &str) -> Bounds<Pixels> {
    cx.run_until_parked();
    let selector: &'static str = Box::leak(format!("weft-text-{id}").into_boxed_str());
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("text {id} is drawn"))
}

/// A drag from `from` to `to`, and what's selected after it.
fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>) -> String {
    cx.simulate_event(MouseDownEvent {
        position: from,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        modifiers: Modifiers::default(),
        pressed_button: Some(MouseButton::Left),
    });
    cx.simulate_event(MouseUpEvent {
        position: to,
        modifiers: Modifiers::default(),
        button: MouseButton::Left,
        click_count: 1,
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        TextSelection::selected_text(window, cx)
    })
}

fn start_of(b: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(b.left() + px(1.0), b.top() + b.size.height / 2.0)
}

fn past_end_of(b: Bounds<Pixels>) -> gpui::Point<Pixels> {
    point(b.right() + px(20.0), b.bottom() - px(4.0))
}

/// A bundle id under its label, beside an icon, with a label only a screen reader has
/// and words the view hides.
fn bundle() -> Value {
    json!({"t": "box", "id": "n0", "s": {"display": "flex", "dir": "col", "gap": [6, 6]}, "c": [
        {"t": "box", "id": "n1", "label": "The app's bundle id", "s": {"display": "flex", "dir": "row", "gap": [6, 6]}, "c": [
            text("label", "Bundle ID"),
        ]},
        text("hidden", "Only for a screen reader"),
        text("value", "com.example.loom.widget"),
        {"t": "code", "id": "cmd", "text": "xcrun simctl boot 'iPhone 17'"},
    ]})
}

fn hide(mut tree: Value, id: &str) -> Value {
    if let Some(kids) = tree.get_mut("c").and_then(Value::as_array_mut) {
        for k in kids.iter_mut() {
            if k["id"] == id {
                k["s"] = json!({"display": "none"});
            } else {
                *k = hide(k.take(), id);
            }
        }
    }
    tree
}

#[gpui::test]
fn a_drag_selects_a_views_words_and_ctrl_c_copies_them_as_plain_words(cx: &mut TestAppContext) {
    let (mut cx, _) = open(cx, hide(bundle(), "hidden"), 380.0);
    let value = bounds(&mut cx, "value");
    // One text's words, whole.
    assert_eq!(
        drag(&mut cx, start_of(value), past_end_of(value)),
        "com.example.loom.widget"
    );
    cx.simulate_keystrokes("secondary-c");
    let copied = cx
        .update(|_, cx| cx.read_from_clipboard())
        .expect("Ctrl+C copied");
    match copied.entries() {
        [ClipboardEntry::String(s)] => {
            assert_eq!(s.text, "com.example.loom.widget");
            assert_eq!(s.metadata, None, "plain words, nothing with them");
        }
        other => panic!("one string, not {other:?}"),
    }
    // From the label to the value: each text on its line, in order, and not the words
    // the view hides or the label only a screen reader has.
    let label = bounds(&mut cx, "label");
    let selected = drag(&mut cx, start_of(label), past_end_of(value));
    assert_eq!(selected.trim(), "Bundle ID\ncom.example.loom.widget");
    // The command in its code block too, inside its padding.
    let cmd = bounds(&mut cx, "cmd");
    let inside = point(cmd.left() + px(13.0), cmd.center().y);
    let selected = drag(&mut cx, inside, past_end_of(cmd));
    assert_eq!(selected, "xcrun simctl boot 'iPhone 17'");
}

#[gpui::test]
fn a_buttons_and_a_dragging_rows_words_are_the_controls(cx: &mut TestAppContext) {
    let tree = json!({"t": "box", "id": "n0", "s": {"display": "flex", "dir": "col", "gap": [8, 8]}, "c": [
        {"t": "text", "id": "go", "runs": [{"text": "Book the cabin"}], "press": {"action": "reply", "value": "Book"},
         "s": {"display": "flex", "p": [0, 12, 0, 12], "h": 34}},
        {"t": "box", "id": "card", "press": {"action": "reply", "value": "Card"}, "c": [text("in-card", "Fjellro, two nights")]},
        {"t": "box", "id": "list", "sort": {"on": "moved"}, "c": [
            {"t": "box", "id": "ka", "c": [text("row-a", "First in the list")]},
            {"t": "box", "id": "kb", "c": [text("row-b", "Second in the list")]},
        ]},
    ]});
    let (mut cx, acts) = open(cx, tree, 380.0);
    for id in ["go", "in-card", "row-a"] {
        let b = bounds(&mut cx, id);
        assert_eq!(
            drag(&mut cx, start_of(b), past_end_of(b)),
            "",
            "{id} starts no selection"
        );
    }
    // A press on the button's words still presses it, and the card's too.
    acts.borrow_mut().clear();
    let go = bounds(&mut cx, "go");
    cx.simulate_click(go.center(), Modifiers::none());
    let card = bounds(&mut cx, "in-card");
    cx.simulate_click(card.center(), Modifiers::none());
    cx.run_until_parked();
    let said: Vec<String> = acts.borrow().iter().map(|a| a.value.to_string()).collect();
    assert_eq!(said, vec!["\"Book\"", "\"Card\""]);
}

#[gpui::test]
fn a_link_in_a_views_words_opens_on_a_click_and_a_drag_over_it_selects(cx: &mut TestAppContext) {
    let tree = json!({"t": "box", "id": "n0", "c": [
        {"t": "text", "id": "t1", "runs": [{"text": "Read "}, {"text": "the guide", "href": "https://loom.rip/docs"}, {"text": " first."}]},
    ]});
    let (mut cx, _) = open(cx, tree, 380.0);
    let t = bounds(&mut cx, "t1");
    // Over "the guide", a little in from "Read ".
    let on_link = point(t.left() + px(60.0), t.center().y);
    let selected = drag(&mut cx, start_of(t), past_end_of(t));
    assert_eq!(selected, "Read the guide first.");
    assert_eq!(cx.opened_url(), None, "a drag opens nothing");
    cx.simulate_click(on_link, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some("https://loom.rip/docs"));
}

const LONG: &str = "Write the release notes for 0.7.1 and say which of the fixes people asked for, with a line for each";

#[gpui::test]
fn a_text_beside_a_check_box_in_a_row_wraps_inside_its_card(cx: &mut TestAppContext) {
    // <row class="gap-2 items-start"><input type="checkbox" /><text>…</text></row>, and the
    // same with the words in a box, in a 380px card.
    let row = |id: &str, words: Value| {
        json!({"t": "box", "id": id, "s": {"display": "flex", "dir": "row", "gap": [8, 8], "align": "start"}, "c": [
            {"t": "input", "id": format!("{id}-c"), "kind": "checkbox", "name": format!("{id}-done")},
            words,
        ]})
    };
    let tree = json!({"t": "box", "id": "n0", "s": {"display": "flex", "dir": "col", "gap": [12, 12], "p": [16, 16, 16, 16],
        "bw": [1, 1, 1, 1], "r": [12, 12, 12, 12]}, "c": [
        row("r1", text("t1", LONG)),
        row("r2", json!({"t": "box", "id": "b2", "c": [text("t2", LONG), text("t2b", "Due Friday")]})),
        // The dictionary's numbered sense, without min-w-0.
        json!({"t": "box", "id": "r3", "s": {"display": "flex", "dir": "row", "gap": [10, 10], "align": "start"}, "c": [
            text("n3", "1"),
            {"t": "text", "id": "t3", "runs": [{"text": LONG}], "s": {"grow": 1, "shrink": 1, "basis": 0, "size": 13}},
        ]}),
    ]});
    let (mut cx, _) = open(cx, tree, 380.0);
    let card_right = px(16.0 + 380.0);
    for id in ["t1", "t2", "t3"] {
        let b = bounds(&mut cx, id);
        assert!(
            b.right() <= card_right - px(16.0) + px(0.5),
            "{id} ends at {:?}, past the card's padding",
            b.right()
        );
        assert!(b.size.height > px(30.0), "{id} wraps: {:?}", b.size);
    }
    // The short words keep their own width: "1" isn't squeezed by the long words.
    let n3 = bounds(&mut cx, "n3");
    assert!(
        n3.size.width >= px(6.0) && n3.size.height < px(30.0),
        "{:?}",
        n3.size
    );
}

#[gpui::test]
fn a_long_word_keeps_its_width_as_css_has_it(cx: &mut TestAppContext) {
    // A text's least width is its widest word, not its whole line, nor nothing: in a row
    // a little too narrow for a label and its words, the words wrap and the label,
    // which shrinking by its share would cut into, keeps its one word whole.
    let tree = json!({"t": "box", "id": "n0", "s": {"display": "flex", "dir": "row", "gap": [8, 8], "align": "start"}, "c": [
        text("a", "Label"),
        text("b", "short extraordinarily wonderful"),
    ]});
    let (mut cx, _) = open(cx, tree, 300.0);
    let (a, b) = (bounds(&mut cx, "a"), bounds(&mut cx, "b"));
    assert!(
        a.size.height < px(30.0),
        "the label stays on one line: {:?}",
        a.size
    );
    assert!(
        b.size.height > px(30.0),
        "the long text wraps between its words: {:?}",
        b.size
    );
    assert!(b.right() <= px(16.0 + 300.0 + 0.5), "{:?}", b);
}
