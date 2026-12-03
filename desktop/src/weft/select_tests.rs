// A form of selects stacked in a view, as an agent's README form had them (LOO-676): each
// select's list opens over the fields under it, where its options can be read and
// picked, one list at a time, closed by a press outside it or Escape, worked by the
// arrows and Enter, and over its field near the window's bottom. The chat draws the
// view as these windows do.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

// Not `super::*`: GPUI Kit's `test` would stand for the `#[test]` `gpui::test` makes.
use gpui::{
    div, point, px, size, Bounds, Context, IntoElement, Modifiers, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window,
};
use serde_json::{json, Value};

use super::draw::{Act, WeftView};
use super::View;
use crate::app::Palette;

/// A select's style as the core gives a `<select>` (shared/weft/tree.calx, `defaults`).
fn field_style() -> Value {
    json!({"h": 34, "fg": "@ink", "size": 13, "lh": 1.45, "p": [0, 12, 0, 12],
           "bw": [1, 1, 1, 1], "r": [8, 8, 8, 8], "bc": "@line-strong", "bg": "@bg"})
}

/// A label over select `id`, its logic hearing it as `h-ID`.
fn select(id: &str, label: &str, value: &str, options: &[&str]) -> Value {
    let options: Vec<Value> = options
        .iter()
        .map(|o| json!({"value": o, "label": o}))
        .collect();
    json!({"t": "box", "id": format!("{id}-l"), "s": {"display": "flex", "dir": "col", "gap": [6, 6]},
           "c": [{"t": "text", "id": format!("{id}-t"), "runs": [{"text": label}]},
                 {"t": "select", "id": id, "s": field_style(), "style": "menu", "on": format!("h-{id}"),
                  "options": options, "value": value}]})
}

/// The README form: two selects with a field of words between them, segments, and a
/// third select last.
fn form() -> Arc<View> {
    let tree = json!({"t": "box", "id": "n0", "s": {"display": "flex", "dir": "col", "gap": [12, 12]}, "c": [
        select("top", "Top of the README", "Launch video",
               &["Launch video", "Short GIF of a view being made", "Screenshot of the desktop app", "Text only"]),
        {"t": "box", "id": "f-l", "s": {"display": "flex", "dir": "col", "gap": [6, 6]}, "c": [
            {"t": "text", "id": "f-t", "runs": [{"text": "Features to lead with"}]},
            {"t": "input", "id": "features", "s": field_style(), "kind": "text", "name": "features"}]},
        select("contrib", "Contributions", "PRs welcome from anyone",
               &["PRs welcome from anyone", "Open an issue or idea first", "Bug fixes only", "Not taking PRs yet"]),
        {"t": "select", "id": "signoff", "style": "segmented", "value": "None",
         "options": [{"value": "None", "label": "None"}, {"value": "DCO", "label": "DCO sign-off"}]},
        select("bugs", "Where bugs and ideas go", "GitHub Issues",
               &["GitHub Issues", "GitHub Discussions", "Email only"]),
    ]});
    Arc::new(View::of(&json!({"id": "readme", "rev": 1, "tree": tree})).unwrap())
}

struct Host {
    view: Arc<View>,
    acts: Rc<RefCell<Vec<Act>>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let acts = self.acts.clone();
        let p = Palette::new(false);
        div().size_full().p(px(16.0)).child(WeftView::new(
            self.view.clone(),
            None,
            "m1",
            p,
            p.ink,
            560.0,
            1.0,
            &HashMap::new(),
            Rc::new(move |a: Act, _| acts.borrow_mut().push(a)),
        ))
    }
}

/// The form in a window `height` tall, and what its selects told their logic.
fn open(cx: &mut TestAppContext, height: f32) -> (VisualTestContext, Rc<RefCell<Vec<Act>>>) {
    cx.update(gpui_kit::init);
    let acts: Rc<RefCell<Vec<Act>>> = Rc::default();
    let heard = acts.clone();
    let window = cx.open_window(size(px(600.0), px(height)), move |_, _| Host {
        view: form(),
        acts: heard,
    });
    let cx = VisualTestContext::from_window(window.into(), cx);
    cx.run_until_parked();
    (cx, acts)
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Option<Bounds<Pixels>> {
    cx.run_until_parked();
    cx.debug_bounds(selector)
}

fn press(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

/// What select `id` told its logic it was set to last.
fn heard(acts: &Rc<RefCell<Vec<Act>>>, id: &str) -> Option<String> {
    acts.borrow()
        .iter()
        .rev()
        .find(|a| a.value["node"] == id)
        .and_then(|a| a.value["value"].as_str().map(str::to_string))
}

#[gpui::test]
fn a_selects_list_opens_over_the_fields_under_it_and_picks_there(cx: &mut TestAppContext) {
    let (mut cx, acts) = open(cx, 800.0);
    let top = bounds(&mut cx, "weft-select-top").expect("the first select is drawn");
    let next = bounds(&mut cx, "weft-select-contrib").expect("the second select is drawn");
    assert!(bounds(&mut cx, "weft-list-top").is_none());
    press(&mut cx, top.center());
    let list = bounds(&mut cx, "weft-list-top").expect("its list opens");
    // Under its field, as wide, and reaching over what's under it, down to the next
    // select: not inside the field's own box.
    assert!(list.top() >= top.bottom() && list.top() <= top.bottom() + px(8.0));
    assert_eq!(list.left(), top.left());
    assert!(list.size.width >= top.size.width);
    assert!(list.bottom() > next.top());
    // Its second option lies over the field of words, and a press there picks it, not
    // the field.
    let second = bounds(&mut cx, "weft-option-top-1").expect("its options are drawn");
    assert!(second.center().y > top.bottom() + px(12.0) && second.center().y < next.top());
    press(&mut cx, second.center());
    assert_eq!(
        heard(&acts, "top").as_deref(),
        Some("Short GIF of a view being made")
    );
    assert!(
        bounds(&mut cx, "weft-list-top").is_none(),
        "picking closes it"
    );
}

#[gpui::test]
fn one_list_is_open_at_a_time_and_a_press_outside_closes_it(cx: &mut TestAppContext) {
    let (mut cx, _) = open(cx, 800.0);
    let top = bounds(&mut cx, "weft-select-top").unwrap();
    let bugs = bounds(&mut cx, "weft-select-bugs").unwrap();
    press(&mut cx, top.center());
    assert!(bounds(&mut cx, "weft-list-top").is_some());
    // The last select is clear of the first's list: opening it closes that one.
    press(&mut cx, bugs.center());
    assert!(bounds(&mut cx, "weft-list-top").is_none());
    assert!(bounds(&mut cx, "weft-list-bugs").is_some());
    // A press on its own field closes it, and one outside the list does too.
    press(&mut cx, bugs.center());
    assert!(bounds(&mut cx, "weft-list-bugs").is_none());
    press(&mut cx, top.center());
    assert!(bounds(&mut cx, "weft-list-top").is_some());
    press(&mut cx, point(px(590.0), px(790.0)));
    assert!(bounds(&mut cx, "weft-list-top").is_none());
}

#[gpui::test]
fn the_arrows_enter_and_escape_work_its_list(cx: &mut TestAppContext) {
    let (mut cx, acts) = open(cx, 800.0);
    let contrib = bounds(&mut cx, "weft-select-contrib").unwrap();
    press(&mut cx, contrib.center());
    // From the option picked, two down and one up, then Enter picks it.
    cx.simulate_keystrokes("down down up enter");
    assert_eq!(
        heard(&acts, "contrib").as_deref(),
        Some("Open an issue or idea first")
    );
    assert!(bounds(&mut cx, "weft-list-contrib").is_none());
    // The field keeps the keys: Enter opens it again, Escape closes it with nothing
    // picked, and Down opens it too.
    cx.simulate_keystrokes("enter");
    assert!(bounds(&mut cx, "weft-list-contrib").is_some());
    cx.simulate_keystrokes("escape");
    assert!(bounds(&mut cx, "weft-list-contrib").is_none());
    cx.simulate_keystrokes("down end enter");
    assert_eq!(
        heard(&acts, "contrib").as_deref(),
        Some("Not taking PRs yet")
    );
    assert_eq!(acts.borrow().len(), 2);
}

#[gpui::test]
fn near_the_bottom_its_list_opens_over_its_field_inside_the_window(cx: &mut TestAppContext) {
    // The window cut to just under the last select: its list fits over it, not under.
    let (mut cx, _) = open(cx, 800.0);
    let bugs = bounds(&mut cx, "weft-select-bugs").unwrap();
    cx.simulate_resize(size(px(600.0), bugs.bottom() + px(40.0)));
    assert_eq!(bounds(&mut cx, "weft-select-bugs"), Some(bugs));
    press(&mut cx, bugs.center());
    let list = bounds(&mut cx, "weft-list-bugs").expect("its list opens");
    assert!(list.bottom() <= bugs.top() && list.bottom() >= bugs.top() - px(8.0));
    assert!(list.top() >= px(0.0));
    assert_eq!(list.left(), bugs.left());
}
