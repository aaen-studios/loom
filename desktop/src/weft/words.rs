//! A text node's words in a view, selectable as a message's are: a drag selects them,
//! on into the texts around them in the chat, and Ctrl+C (⌘C) or the message's menu
//! copies what's selected as plain words (docs/weft-spec.md, "Selecting and copying").
//! A click on a link that didn't drag opens it. Words in something a press acts on,
//! a button or a row that drags, aren't drawn this way, so a press there is the
//! control's (`Draw::presses`).

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};
use gpui_kit::{
    fill, point, px, App, Bounds, CursorStyle, Element, ElementId, GlobalElementId, HighlightStyle,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, StyledText,
    Subscription, Window,
};

/// How far a press on a link may move before its let-go is a drag, not a click.
const CLICK_SLOP: f32 = 4.0;

/// One paragraph of a view's words, selectable, with its links.
pub struct Words {
    id: ElementId,
    text: SharedString,
    styled: StyledText,
    links: Rc<[(Range<usize>, String)]>,
    selection: Hsla,
}

impl Words {
    /// `text` styled by `highlights`, with `links` (each its range and address), whose
    /// selection is painted in `selection`. `id` is stable while it's drawn.
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        highlights: Vec<(Range<usize>, HighlightStyle)>,
        links: Vec<(Range<usize>, String)>,
        selection: Hsla,
    ) -> Self {
        let text = text.into();
        Words {
            id: id.into(),
            styled: StyledText::new(text.clone())
                .with_highlights(highlights)
                .least_a_word(),
            text,
            links: links.into(),
            selection,
        }
    }
}

/// Where a press on one of the words' links went down, and which link it was: a let-go
/// on the same link, near there, opens it.
type LinkPress = Rc<Cell<Option<(Point<Pixels>, usize)>>>;

/// What the words keep from frame to frame: their part in the window's selection, made
/// again when they change, and a press on a link.
struct Kept {
    handle: TextSelectionHandle,
    text: SharedString,
    // A drag changes the selection without a frame of its own.
    _refresh: Subscription,
    press: LinkPress,
}

/// What the words were laid out with, for painting.
pub struct Laid {
    handle: TextSelectionHandle,
    press: LinkPress,
}

impl IntoElement for Words {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Words {
    type RequestLayoutState = Laid;
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Laid) {
        let text = self.text.clone();
        let laid = window.with_element_state(
            global_id.expect("a view's words have an id"),
            |kept: Option<Kept>, window| {
                let kept = match kept {
                    Some(k) if k.text == text => k,
                    _ => {
                        let handle = TextSelectionHandle::new(text.to_string(), cx);
                        let refresh = handle.refresh_window_on_change(window, cx);
                        Kept {
                            handle,
                            text: text.clone(),
                            _refresh: refresh,
                            press: Rc::default(),
                        }
                    }
                };
                let laid = Laid {
                    handle: kept.handle.clone(),
                    press: kept.press.clone(),
                };
                (laid, kept)
            },
        );
        let (layout, ()) = self
            .styled
            .request_layout(global_id, inspector_id, window, cx);
        (layout, laid)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.styled
            .prepaint(global_id, inspector_id, bounds, &mut (), window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid: &mut Laid,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        let projection = laid.handle.update_runs(
            &[TextSelectionRun::new(
                self.text.clone(),
                layout.clone(),
                bounds,
            )],
            cx,
        );
        // Under the words, as a message's selection is.
        for range in projection.ranges().iter().flatten() {
            let (Some(start), Some(end)) = (
                layout.position_for_index(range.start),
                layout.position_for_index(range.end),
            ) else {
                continue;
            };
            for b in selected_boxes(start, end, layout.bounds(), layout.line_height()) {
                window.paint_quad(fill(b, self.selection));
            }
        }
        self.styled.paint(
            global_id,
            inspector_id,
            bounds,
            &mut (),
            &mut (),
            window,
            cx,
        );
        self.links_and_cursor(hitbox, &laid.press, window);
        // After its words, in the order the window's texts are painted, so a selection
        // takes the texts between its ends, here and in the chat, as they read.
        let registration = TextSelectionRegistration::new(hitbox.clone(), bounds)
            .in_paint_order()
            .with_text_bounds(vec![bounds])
            .with_rendered_element(&laid.handle, window, cx);
        laid.handle.register(registration, window, cx);
    }
}

impl Words {
    /// The I-beam over the words, and a hand over a link, which a click that didn't
    /// drag opens.
    fn links_and_cursor(&self, hitbox: &Hitbox, press: &LinkPress, window: &mut Window) {
        if self.links.is_empty() {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
            return;
        }
        let layout = self.styled.layout().clone();
        let links = self.links.clone();
        let link_at = Rc::new(move |p: Point<Pixels>| -> Option<usize> {
            let at = layout.index_for_position(p).ok()?;
            links.iter().position(|(r, _)| r.contains(&at))
        });
        let over = if hitbox.is_hovered(window) {
            link_at(window.mouse_position())
        } else {
            None
        };
        window.set_cursor_style(
            if over.is_some() {
                CursorStyle::PointingHand
            } else {
                CursorStyle::IBeam
            },
            hitbox,
        );
        // Onto a link or off it: drawn again, for its cursor.
        {
            let (hitbox, link_at) = (hitbox.clone(), link_at.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                let now = if hitbox.is_hovered(window) {
                    link_at(e.position)
                } else {
                    None
                };
                if phase.bubble() && now != over {
                    window.refresh();
                }
            });
        }
        {
            let (hitbox, link_at, press) = (hitbox.clone(), link_at.clone(), press.clone());
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, _| {
                if phase.bubble() && e.button == MouseButton::Left && hitbox.is_hovered(window) {
                    press.set(if e.click_count == 1 {
                        link_at(e.position).map(|i| (e.position, i))
                    } else {
                        None
                    });
                }
            });
        }
        let (links, press) = (self.links.clone(), press.clone());
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if !phase.bubble() || e.button != MouseButton::Left {
                return;
            }
            let Some((at, i)) = press.take() else {
                return;
            };
            let moved = (e.position.x - at.x).abs().max((e.position.y - at.y).abs());
            if moved < px(CLICK_SLOP) && link_at(e.position) == Some(i) {
                if let Some((_, href)) = links.get(i) {
                    cx.open_url(href);
                }
            }
        });
    }
}

/// The boxes a selection from `start` to `end` (each where a character's line starts)
/// fills in words laid out in `bounds`, `line` tall a line: the rest of the first line,
/// the whole of the lines between, and the last line up to its end.
fn selected_boxes(
    start: Point<Pixels>,
    end: Point<Pixels>,
    bounds: Bounds<Pixels>,
    line: Pixels,
) -> Vec<Bounds<Pixels>> {
    if start.y == end.y {
        return vec![Bounds::from_corners(start, point(end.x, end.y + line))];
    }
    let mut boxes = vec![Bounds::from_corners(
        start,
        point(bounds.right(), start.y + line),
    )];
    if end.y > start.y + line {
        boxes.push(Bounds::from_corners(
            point(bounds.left(), start.y + line),
            point(bounds.right(), end.y),
        ));
    }
    boxes.push(Bounds::from_corners(
        point(bounds.left(), end.y),
        point(end.x, end.y + line),
    ));
    boxes
}

#[cfg(test)]
mod tests {
    use super::selected_boxes;
    use gpui_kit::{point, px, size, Bounds};

    #[test]
    fn a_selection_over_three_lines_fills_the_middle_one_across() {
        let at = Bounds::new(point(px(10.0), px(20.0)), size(px(100.0), px(60.0)));
        let boxes = selected_boxes(
            point(px(40.0), px(20.0)),
            point(px(30.0), px(60.0)),
            at,
            px(20.0),
        );
        assert_eq!(
            boxes,
            vec![
                Bounds::from_corners(point(px(40.0), px(20.0)), point(px(110.0), px(40.0))),
                Bounds::from_corners(point(px(10.0), px(40.0)), point(px(110.0), px(60.0))),
                Bounds::from_corners(point(px(10.0), px(60.0)), point(px(30.0), px(80.0))),
            ]
        );
        // On one line, only what's between its ends.
        let one = selected_boxes(
            point(px(40.0), px(20.0)),
            point(px(70.0), px(20.0)),
            at,
            px(20.0),
        );
        assert_eq!(
            one,
            vec![Bounds::from_corners(
                point(px(40.0), px(20.0)),
                point(px(70.0), px(40.0))
            )]
        );
    }
}
