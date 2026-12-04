//! The shop's cards in an agent's reply, as `model/shop.rs` reads them. install_component's
//! is tied as a spool's card is, loom's knot to the package's mark by a thread that hangs
//! slack until it's installed, with its first example drawn, what it can do, and Not now
//! and Install. publish_component's is the package as it will be: its name, version and
//! licence, its description, its first two examples drawn, its components and what it can
//! do, with Edit…, which opens Publish… with it filled in, and Publish. While this loom isn't
//! linked to the shop, publish_component's is the link card instead: the shop's mark, one line
//! saying how the link stands, and Open loom.rip and Check again.

use super::*;
use crate::model::shop::{self, InstallCard, LinkCard, PublishCard};

/// How wide the publish card is: room for two previews side by side.
const PUBLISH_CARD_W: f32 = 460.0;

/// A package's mark: its two letters on a tile in ink, as Spools draws a logo.
pub(super) fn package_mark(p: Palette, name: &str, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(if size >= BADGE {
            radius::CARD
        } else {
            radius::ROW
        }))
        .bg(p.button)
        .text_color(p.button_ink)
        .text_size(px((size * 0.36).round()))
        .font_weight(FontWeight::SEMIBOLD)
        .child(shop::initials(name))
}

/// An example as the instance drew it, `room` wide, in `p`'s light or dark. What's
/// pressed in a preview goes nowhere.
pub(super) fn preview(
    p: Palette,
    tint: Hsla,
    view: &Arc<crate::weft::View>,
    key: String,
    room: f32,
    scale: f32,
) -> AnyElement {
    let on_act: crate::weft::draw::OnAct = Rc::new(|_, _| {});
    crate::weft::draw::WeftView::new(
        view.clone(),
        None,
        key,
        p,
        tint,
        room,
        scale,
        &HashMap::new(),
        on_act,
    )
    .into_any_element()
}

/// A line of what a package can do, after an icon for it.
pub(super) fn can_do_icon(line: &str) -> Ico {
    let l = line.to_lowercase();
    if l.contains("tables") {
        Ico::Table
    } else if l.contains("web pages") {
        Ico::ExternalLink
    } else if l.contains("logic") {
        Ico::Cpu
    } else if l.contains("only draws") {
        Ico::Brush
    } else {
        Ico::MousePointerClick
    }
}

/// What a package can do, a line each after its icon.
pub(super) fn can_do_lines(p: Palette, lines: &[String], scale: f32) -> Div {
    let mut out = div().flex().flex_col().gap(px(space::XS));
    for line in lines {
        out = out.child(
            div()
                .flex()
                .items_center()
                .gap(px(space::S))
                .text_size(px(size::SMALL * scale))
                .text_color(p.ink_2)
                .child(
                    div()
                        .flex_none()
                        .text_color(p.ink_3)
                        .child(Icon::new(can_do_icon(line)).xsmall()),
                )
                .child(div().min_w_0().child(line.clone())),
        );
    }
    out
}

/// A component's name as a chip, in mono.
pub(super) fn component_chip(p: Palette, name: &str) -> Div {
    div()
        .flex_none()
        .px(px(space::S))
        .py(px(2.0))
        .rounded(px(radius::ROW))
        .bg(card_inset(p))
        .font_family(crate::prefs::mono_font())
        .text_size(px(size::CAPTION))
        .text_color(p.ink)
        .child(name.to_string())
}

/// An example's box on a card: the view drawn on the card's inset.
fn preview_box(
    p: Palette,
    tint: Hsla,
    view: &Arc<crate::weft::View>,
    key: String,
    room: f32,
    scale: f32,
) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .p(px(space::S))
        .rounded(px(radius::ROW + 2.0))
        .border_1()
        .border_color(p.line)
        .bg(p.bg)
        .overflow_hidden()
        .child(preview(p, tint, view, key, room - 2.0 * space::S, scale))
}

/// The card install_component puts in a reply for a package that does more than draw.
pub(super) fn install_card(
    p: Palette,
    c: &InstallCard,
    id: &str,
    key: &str,
    tint: Hsla,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let installed = c.state == "installed";
    let link = spools::tied(
        p,
        &format!("shop-card-tie/{key}"),
        installed,
        package_mark(p, &c.name, BADGE),
    );
    let short = c.name.split_once('/').map_or(c.name.as_str(), |(_, n)| n);
    let mut sub = vec![c.author.clone(), c.version.clone()];
    if !c.components.is_empty() {
        sub.push(c.components.join(", "));
    }
    let head = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::XS + 2.0))
                .text_size(px(size::BODY * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(div().truncate().child(short.to_string()))
                .when(c.verified, |d| {
                    d.child(
                        div()
                            .text_color(p.ink_2)
                            .child(Icon::new(Ico::BadgeCheck).xsmall()),
                    )
                }),
        )
        .child(
            div()
                .text_size(px(size::SMALL * scale))
                .text_color(p.ink_3)
                .truncate()
                .child(sub.join(" · ")),
        );
    let mut rows = Vec::new();
    if let Some(v) = &c.preview {
        rows.push(
            div()
                .flex()
                .child(preview_box(
                    p,
                    tint,
                    v,
                    format!("shop-install-{key}"),
                    SPOOL_CARD_W - 2.0 * space::L - 2.0,
                    scale,
                ))
                .into_any_element(),
        );
    }
    rows.push(can_do_lines(p, &c.can_do, scale).into_any_element());
    let answer = |label: &str, answer: &'static str, primary: bool| {
        let this = this.clone();
        let (message, card) = (c.message.clone(), id.to_string());
        card_button(p, format!("shop-install-{answer}-{key}"), label, primary).on_click(
            move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| {
                    loom.shop_card_answer(&message, &card, "install", answer, cx)
                });
            },
        )
    };
    let (words, buttons): (Div, Vec<AnyElement>) = match c.state.as_str() {
        "asking" if c.sending => (div().text_color(p.ink_3).child("Installing…"), Vec::new()),
        "asking" => (
            div().text_color(p.ink_3).child("For every agent of yours"),
            vec![
                answer("Not now", "later", false).into_any_element(),
                answer("Install", "install", true).into_any_element(),
            ],
        ),
        "installing" => (div().text_color(p.ink_3).child("Installing…"), Vec::new()),
        "installed" => (
            server_connected(
                p,
                match c.components.len() {
                    1 => "Installed · 1 component".to_string(),
                    n => format!("Installed · {n} components"),
                },
            ),
            Vec::new(),
        ),
        "failed" => (div().text_color(p.bad).child(c.said.clone()), Vec::new()),
        _ => (div().text_color(p.ink_3).child("Not installed"), Vec::new()),
    };
    let under: Vec<AnyElement> = (!c.refused.is_empty())
        .then(|| {
            div()
                .text_size(px(size::SMALL * scale))
                .text_color(p.bad)
                .child(c.refused.clone())
                .into_any_element()
        })
        .into_iter()
        .collect();
    server_card(p, scale, key, link, head, rows, words, buttons, under)
}

/// The card publish_component puts in a reply: the package as it will be in the shop.
pub(super) fn publish_card(
    p: Palette,
    c: &PublishCard,
    id: &str,
    key: &str,
    tint: Hsla,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let short = c.name.split_once('/').map_or(c.name.as_str(), |(_, n)| n);
    let mut sub = vec![c.name.clone(), c.version.clone()];
    if !c.license.is_empty() {
        sub.push(c.license.clone());
    }
    let head = div()
        .flex()
        .items_center()
        .gap(px(space::M))
        .child(package_mark(p, &c.name, BADGE))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(size::BODY * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .truncate()
                        .child(format!("Publish {short} to the shop?")),
                )
                .child(
                    div()
                        .text_size(px(size::SMALL * scale))
                        .text_color(p.ink_3)
                        .truncate()
                        .child(sub.join(" · ")),
                ),
        );
    let room = (PUBLISH_CARD_W - 2.0 * space::L - space::S) / 2.0;
    let mut previews = div().flex().gap(px(space::S));
    for (n, (_, view)) in c.previews.iter().enumerate().take(2) {
        if let Some(v) = view {
            previews = previews.child(preview_box(
                p,
                tint,
                v,
                format!("shop-publish-{key}-{n}"),
                if c.previews.len() == 1 {
                    room * 2.0 + space::S
                } else {
                    room
                },
                scale * 0.9,
            ));
        }
    }
    let mut chips = div()
        .flex()
        .flex_wrap()
        .gap(px(space::XS))
        .flex_1()
        .min_w_0();
    for name in &c.components {
        chips = chips.child(component_chip(p, name));
    }
    let does = c.can_do.first().map(|line| {
        let short = if line.starts_with("Only draws") {
            "Only draws".to_string()
        } else {
            line.clone()
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(space::XS + 2.0))
            .text_size(px(size::SMALL * scale))
            .text_color(p.ink_2)
            .child(Icon::new(can_do_icon(line)).xsmall())
            .child(short)
    });
    let facts = div()
        .flex()
        .items_center()
        .gap(px(space::M))
        .child(chips)
        .children(does);
    let answer = |label: &str, answer: &'static str, primary: bool| {
        let this = this.clone();
        let (message, card) = (c.message.clone(), id.to_string());
        card_button(p, format!("shop-publish-{answer}-{key}"), label, primary).on_click(
            move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| {
                    loom.shop_card_answer(&message, &card, "publish", answer, cx)
                });
            },
        )
    };
    let edit = {
        let this = this.clone();
        let (message, card, pkg) = (c.message.clone(), id.to_string(), c.package.clone());
        card_button(p, format!("shop-publish-edit-{key}"), "Edit…", false).on_click(
            move |_, _, cx| {
                let _ = this.update(cx, |loom, cx| {
                    loom.shop_edit_card(&message, &card, pkg.clone(), cx)
                });
            },
        )
    };
    let (words, buttons): (Div, Vec<AnyElement>) = match c.state.as_str() {
        "asking" if c.sending => (div().text_color(p.ink_3).child("Publishing…"), Vec::new()),
        "asking" => (
            div()
                .text_color(p.ink_3)
                .child("Public on loom.rip once it's checked"),
            vec![
                edit.into_any_element(),
                answer("Publish", "publish", true).into_any_element(),
            ],
        ),
        "publishing" => (div().text_color(p.ink_3).child("Publishing…"), Vec::new()),
        "published" => (server_connected(p, "In the shop".to_string()), Vec::new()),
        "review" => (
            div()
                .text_color(p.ink_2)
                .child("Waiting for the shop's review"),
            Vec::new(),
        ),
        "failed" => (div().text_color(p.bad).child(c.said.clone()), Vec::new()),
        _ => (div().text_color(p.ink_3).child("Not published"), Vec::new()),
    };
    let foot = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(space::S))
        .min_h(px(control::BUTTON_SMALL))
        .child(
            words
                .min_w_0()
                .flex_1()
                .truncate()
                .text_size(px(size::SMALL * scale)),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(space::S))
                .children(buttons),
        );
    let why = (c.state == "review" && !c.said.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.ink_3)
            .child(c.said.clone())
    });
    let refused = (!c.refused.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.bad)
            .child(c.refused.clone())
    });
    div().max_w(px(PUBLISH_CARD_W)).child(
        div()
            .id(SharedString::from(format!("shop-publish-card-{key}")))
            .p(px(space::L))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(if p.dark { p.raised } else { p.side })
            .child(head)
            .when(!c.description.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(size::SMALL * scale))
                        .text_color(p.ink_2)
                        .child(c.description.clone()),
                )
            })
            .child(previews)
            .child(facts)
            .child(foot)
            .children(why)
            .children(refused),
    )
}

/// The accent a package's examples are drawn with outside a chat, where no agent's
/// colour is theirs: sky, as loom.rip draws its views.
pub(super) fn shop_tint(p: Palette) -> Hsla {
    thread::color("sky", p.dark)
}

/// The card publish_component puts in a reply while this loom isn't linked to the shop: the
/// shop's mark, its title, one line saying how the link stands (red when something's in the
/// way, with the code in mono while it waits), and its buttons.
pub(super) fn link_card(
    p: Palette,
    c: &LinkCard,
    id: &str,
    key: &str,
    title: &str,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let mark = div()
        .size(px(28.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::ROW + 1.0))
        .bg(card_inset(p))
        .text_color(p.ink_2)
        .child(Icon::new(Ico::Store).small());
    let line = div()
        .flex()
        .items_center()
        .gap(px(space::S))
        .min_w_0()
        .text_size(px(size::SMALL * scale))
        .text_color(if c.failed() { p.bad } else { p.ink_3 })
        .when(c.state == "linked", |d| d.text_color(p.ink_2))
        .child(div().min_w_0().child(c.said.clone()))
        .when(!c.code.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .font_family(crate::prefs::mono_font())
                    .text_color(p.ink)
                    .child(c.code.clone()),
            )
        });
    let head = div()
        .flex()
        .items_center()
        .gap(px(space::M))
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(size::BODY * scale))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .truncate()
                        .child(title.to_string()),
                )
                .child(line),
        );
    let mut buttons = Vec::new();
    for (label, answer, primary) in c.buttons() {
        let busy = c.sending == answer;
        let this = this.clone();
        let (message, card) = (c.message.clone(), id.to_string());
        buttons.push(
            card_button(p, format!("shop-link-{answer}-{key}"), label, primary)
                .when(!c.sending.is_empty(), |d| {
                    d.opacity(if busy { 0.6 } else { 0.45 })
                })
                .on_click(move |_, _, cx| {
                    let _ = this.update(cx, |loom, cx| {
                        loom.shop_link_answer(&message, &card, answer, cx)
                    });
                })
                .into_any_element(),
        );
    }
    let refused = (!c.refused.is_empty()).then(|| {
        div()
            .text_size(px(size::SMALL * scale))
            .text_color(p.bad)
            .child(c.refused.clone())
    });
    div().max_w(px(PUBLISH_CARD_W)).child(
        div()
            .id(SharedString::from(format!("shop-link-card-{key}")))
            .px(px(space::L))
            .py(px(space::M + 2.0))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(if p.dark { p.raised } else { p.side })
            .child(head)
            .when(!buttons.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .justify_end()
                        .items_center()
                        .gap(px(space::S))
                        .children(buttons),
                )
            })
            .children(refused),
    )
}
