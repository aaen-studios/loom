// GPUI's transform layer (desktop/vendor/README.md, the fifth gpui-pre change), as Weft's
// transforms use it: the pointer in a transform's plane, deferred draws moved with it, and a
// clip in a turned plane. GPUI's own tests don't build outside its repository, so these are
// here, on the same GPUI.
use gpui::{
    canvas, div, point, px, radians, size, AnyWindowHandle, AppContext as _, Bounds, Context,
    DispatchPhase, InputEvent as _, IntoElement, MouseMoveEvent, ParentElement as _, Pixels,
    PlaneClip, Point, ProjectiveTransform, Render, ScaledPixels, Styled as _, TestAppContext,
    Window,
};
use std::cell::RefCell;
use std::rc::Rc;

/// What a view drawn inside a transform hears and sees.
#[derive(Default)]
struct Seen {
    painted: Option<Point<Pixels>>,
    /// The event's position, `mouse_position` and `window_mouse_position`.
    heard: Vec<(Point<Pixels>, Point<Pixels>, Point<Pixels>)>,
    deferred: Option<Option<ProjectiveTransform>>,
}

struct Transformed {
    seen: Rc<RefCell<Seen>>,
}

/// Twice as big, then moved 100 right and 50 down.
fn twice_moved() -> ProjectiveTransform {
    ProjectiveTransform::translation(100., 50.).compose(&ProjectiveTransform::scale(2., 2.))
}

impl Render for Transformed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (prepainted, painted) = (self.seen.clone(), self.seen.clone());
        div().size_full().child(canvas(
            move |_, window, cx| {
                window.with_transform(twice_moved(), |window| {
                    let seen = prepainted.clone();
                    let mut later = canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            seen.borrow_mut().deferred = Some(window.transform());
                        },
                    )
                    .size(px(10.))
                    .into_any_element();
                    later.layout_as_root(size(px(10.), px(10.)).into(), window, cx);
                    window.defer_draw(later, Point::default(), 1, None);
                })
            },
            move |_, _, window, _| {
                window.with_transform(twice_moved(), |window| {
                    painted.borrow_mut().painted = Some(window.mouse_position());
                    let heard = painted.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, _| {
                        if phase == DispatchPhase::Bubble {
                            heard.borrow_mut().heard.push((
                                e.position,
                                window.mouse_position(),
                                window.window_mouse_position(),
                            ));
                        }
                    });
                })
            },
        ))
    }
}

#[test]
fn inside_a_transform_the_pointer_is_where_things_were_laid_out() {
    let mut cx = TestAppContext::single();
    let seen = Rc::new(RefCell::new(Seen::default()));
    let window: AnyWindowHandle = cx
        .add_window({
            let seen = seen.clone();
            move |_, _| Transformed { seen }
        })
        .into();
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            MouseMoveEvent {
                position: point(px(120.), px(70.)),
                pressed_button: None,
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
        window.draw(cx).clear(cx);
    })
    .expect("the window is open");

    let near = |a: Point<Pixels>, b: Point<Pixels>| {
        (a.x - b.x).abs() < px(0.001) && (a.y - b.y).abs() < px(0.001)
    };
    let (laid_out, on_window) = (point(px(10.), px(10.)), point(px(120.), px(70.)));
    let seen = seen.borrow();
    // A listener hears it there, and the window's position stays as it was.
    let (position, mouse, window_mouse) = *seen.heard.last().expect("the listener heard it");
    assert!(near(position, laid_out), "{position:?}");
    assert!(near(mouse, laid_out), "{mouse:?}");
    assert_eq!(window_mouse, on_window);
    // As does what's painted.
    let painted = seen.painted.expect("painted");
    assert!(near(painted, laid_out), "{painted:?}");
    // And a draw deferred inside it is drawn inside it.
    assert_eq!(seen.deferred, Some(Some(twice_moved())));
}

#[test]
fn a_clip_in_a_turned_plane_clips_where_its_box_shows() {
    let at = |x: f32, y: f32| point(ScaledPixels(x), ScaledPixels(y));
    // A 100 × 20 box turned a quarter clockwise about its corner, put at (100, 100): it shows
    // from x 80 to 100 and y 100 to 200.
    let shown = ProjectiveTransform::translation(100., 100.).compose(
        &ProjectiveTransform::rotation(radians(std::f32::consts::FRAC_PI_2)),
    );
    let clip = PlaneClip::new(
        shown.inverse().expect("a turn has an inverse"),
        Bounds::new(at(0., 0.), size(ScaledPixels(100.), ScaledPixels(20.))),
    );
    assert!(clip.contains(at(90., 150.)));
    // Inside the box as it was laid out, but not where it shows.
    assert!(!clip.contains(at(150., 105.)));
    assert!(!clip.contains(at(90., 210.)));
    assert!(PlaneClip::default().contains(at(150., 105.)));
}
