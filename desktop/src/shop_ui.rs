//! Spools' Shop tab (docs/weft-spec.md, "The component shop"): Search the shop and
//! Publish…, the category pills with Popular and New, and the packages as tiles three
//! across, each with its first example drawn small and live. A tile opens its package
//! beside them, as Find's entries open: its examples drawn by tab, in light or dark,
//! Install, what it can do, its components, licence, installs and when it was updated,
//! its page on loom.rip and Report…. Publish… opens over the page: the person's saved
//! components to tick, the package's name, version, licence, description and categories,
//! and how it will look and what it can do; the first time, its foot has the code
//! loom.rip shows while it links this loom. `model::shop` keeps it all; this draws it.

use super::*;
use crate::model::shop::{self, Detail, Does, Package, Stage, LICENSES};
use shop_card_view::{can_do_lines, component_chip, package_mark, preview, shop_tint};

/// How many tiles a row has.
const ACROSS: u16 = 3;
/// A tile's preview: how tall, and how small its view is drawn.
const PREVIEW_H: f32 = 104.0;
const PREVIEW_SCALE: f32 = 0.72;
/// The Publish… popup's width, and its components' column.
const PUBLISH_W: f32 = 560.0;
const PICK_W: f32 = 168.0;

/// The Shop tab's boxes: its search, Report…'s reason, and Publish…'s fields.
pub(super) struct ShopUi {
    pub search: Entity<InputState>,
    typed: u64,
    pub reason: Entity<InputState>,
    pub name: Entity<InputState>,
    pub version: Entity<InputState>,
    pub description: Entity<InputState>,
    /// Publish…'s fields were filled for the one open now.
    filled: bool,
    edited: u64,
    /// The licence's menu is open.
    pub licences: bool,
    /// How wide the popup's page is, for the tiles' previews.
    pub room: f32,
}

impl ShopUi {
    pub fn new(window: &mut Window, cx: &mut Context<Loom>) -> ShopUi {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the shop"));
        cx.subscribe_in(
            &search,
            window,
            |this: &mut Loom, state, event: &InputEvent, _, cx| {
                if let InputEvent::Change = event {
                    // The shop is asked once typing pauses, not at each letter.
                    let query = state.read(cx).value().to_string();
                    this.shop_ui.typed += 1;
                    let typed = this.shop_ui.typed;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(300))
                            .await;
                        let _ = this.update(cx, |loom, cx| {
                            if loom.shop_ui.typed != typed {
                                return;
                            }
                            if let Some(f) = loom.model.shop_query(&query) {
                                loom.send(f);
                            }
                            cx.notify();
                        });
                    })
                    .detach();
                }
            },
        )
        .detach();
        let reason = cx.new(|cx| InputState::new(window, cx).placeholder("What's wrong with it?"));
        let field = |placeholder: &'static str,
                     name: &'static str,
                     window: &mut Window,
                     cx: &mut Context<Loom>| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
            cx.subscribe_in(
                &input,
                window,
                move |this: &mut Loom, state, event: &InputEvent, _, cx| {
                    if let InputEvent::Change = event {
                        let value = state.read(cx).value().to_string();
                        this.model.publish_field(name, &value);
                        this.publish_typed(cx);
                    }
                },
            )
            .detach();
            input
        };
        let name = field("trip-cards", "name", window, cx);
        let version = field("1.0.0", "version", window, cx);
        let description = field("What it's for, in a line", "description", window, cx);
        ShopUi {
            search,
            typed: 0,
            reason,
            name,
            version,
            description,
            filled: false,
            edited: 0,
            licences: false,
            room: 900.0,
        }
    }
}

impl Loom {
    /// Readies the Shop tab before it's drawn: how wide its page is, and Publish…'s fields
    /// filled from what it opened with.
    pub(super) fn ready_shop(&mut self, page_w: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.shop_ui.room = page_w;
        let Some(p) = self.model.shop.publish.clone() else {
            self.shop_ui.filled = false;
            return;
        };
        if self.shop_ui.filled {
            return;
        }
        self.shop_ui.filled = true;
        for (input, value) in [
            (&self.shop_ui.name, p.name),
            (&self.shop_ui.version, p.version),
            (&self.shop_ui.description, p.description),
        ] {
            input.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        self.shop_ui.name.update(cx, |s, cx| s.focus(window, cx));
    }

    /// Asks again for the package as it would be, once typing in Publish… pauses.
    fn publish_typed(&mut self, cx: &mut Context<Self>) {
        self.shop_ui.edited += 1;
        let edited = self.shop_ui.edited;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            let _ = this.update(cx, |loom, cx| {
                if loom.shop_ui.edited != edited {
                    return;
                }
                if let Some(f) = loom.model.publish_prepare() {
                    loom.send(f);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Publish…, from the Shop tab.
    pub(super) fn open_publish(&mut self, cx: &mut Context<Self>) {
        for f in self.model.publish_open(None) {
            self.send(f);
        }
        self.shop_ui.filled = false;
        cx.notify();
    }

    /// Edit… on a publish card: Settings › Spools › Shop, with Publish… filled in from it.
    pub(super) fn shop_edit_card(
        &mut self,
        message: &str,
        card: &str,
        package: Value,
        cx: &mut Context<Self>,
    ) {
        self.open(Screen::Shop, cx);
        for f in self
            .model
            .publish_open(Some((message.to_string(), card.to_string(), package)))
        {
            self.send(f);
        }
        self.shop_ui.filled = false;
        cx.notify();
    }

    /// Install or Not now, Publish or Not now, on a shop card.
    pub(super) fn shop_card_answer(
        &mut self,
        message: &str,
        card: &str,
        kind: &str,
        answer: &str,
        cx: &mut Context<Self>,
    ) {
        let f = self.model.shop_card_answer(message, card, kind, answer);
        self.send(f);
        self.rows_dirty = true;
        cx.notify();
    }

    /// Open loom.rip or Check again on a link card.
    pub(super) fn shop_link_answer(
        &mut self,
        message: &str,
        card: &str,
        answer: &str,
        cx: &mut Context<Self>,
    ) {
        let f = self.model.shop_link_answer(message, card, answer);
        self.send(f);
        self.rows_dirty = true;
        cx.notify();
    }

    /// `loom://shop/AUTHOR/NAME`: Settings › Spools › Shop, with that package open.
    pub(super) fn open_shop_package(&mut self, name: &str, cx: &mut Context<Self>) {
        self.open(Screen::Shop, cx);
        let f = self.model.shop_open(name);
        self.send(f);
        cx.notify();
    }

    fn shop_send(&mut self, f: Value, cx: &mut Context<Self>) {
        self.send(f);
        cx.notify();
    }

    /// The Shop tab.
    pub(super) fn shop_page(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let head = self.spools_head(Screen::Shop, cx);
        let search = div().flex_1().text_size(px(size::SMALL)).child(
            Input::new(&self.shop_ui.search)
                .prefix(Icon::new(IconName::Search).small().text_color(p.ink_3))
                .cleanable(true),
        );
        let publish = self
            .small_button("shop-publish", "Publish…", false)
            .child(Icon::new(Ico::Upload).xsmall())
            .flex_row_reverse()
            .gap(px(space::XS + 2.0))
            .on_click(cx.listener(|this, _, _, cx| this.open_publish(cx)));
        // The pills: All, then each category; Popular and New at the far end.
        let mut pills = div()
            .flex()
            .flex_wrap()
            .gap(px(space::XS + 2.0))
            .flex_1()
            .min_w_0();
        let picked = self.model.shop.category.clone();
        let all = std::iter::once(None).chain(self.model.shop.categories.iter().cloned().map(Some));
        for (n, c) in all.enumerate() {
            let on = c == picked;
            let label = c.as_deref().map_or("All".to_string(), capitalized);
            pills = pills.child(
                self.shop_pill(SharedString::from(format!("shop-pill-{n}")), &label, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let f = this.model.shop_pill(c.clone());
                        this.shop_send(f, cx);
                    })),
            );
        }
        let new_first = self.model.shop.new_first;
        let order = |id: &'static str, label: &'static str, on: bool, new: bool| {
            div()
                .id(id)
                .role(Role::Tab)
                .h(px(control::SEGMENT))
                .px(px(space::M))
                .flex()
                .items_center()
                .rounded(px(radius::ROW))
                .text_size(px(size::SMALL))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(p.active)
                        .text_color(p.ink)
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!on, |d| d.soft_ink(p.ink_2, p.ink))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = this.model.shop_order(new);
                    this.shop_send(f, cx);
                }))
        };
        let orders = div()
            .flex()
            .flex_none()
            .gap(px(space::XS))
            .child(order("shop-popular", "Popular", !new_first, false))
            .child(order("shop-new", "New", new_first, true));
        let top = div()
            .pt(px(space::XL))
            .px(px(space::XL))
            .pb(px(space::M))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .child(head)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .child(search)
                    .child(publish),
            )
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(space::M))
                    .child(pills)
                    .child(orders),
            );
        let popup = self
            .model
            .shop
            .publish
            .clone()
            .map(|pb| self.publish_popup(&pb, cx));
        let page = div()
            .flex_1()
            .min_h_0()
            .relative()
            .flex()
            .flex_col()
            .child(top);
        if !self.model.shop.came {
            let body = match self.model.shop.error.clone() {
                Some(e) => self.empty(Ico::Store, &e, None, None),
                None => div().into_any_element(),
            };
            return page
                .child(div().px(px(space::XL)).child(body))
                .children(popup);
        }
        let open = self.model.shop.open.clone();
        let narrow = open.is_some();
        let mut column = div()
            .px(px(space::XL))
            .pt(px(space::S))
            .pb(px(space::XXL))
            .flex()
            .flex_col()
            .gap(px(space::M));
        if let Some(e) = self.model.shop.error.clone() {
            column = column.child(div().text_size(px(size::SMALL)).text_color(p.bad).child(e));
        }
        let packages = self.model.shop.packages.clone();
        if packages.is_empty() {
            column = column.child(
                div()
                    .py(px(space::M))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("Nothing found"),
            );
        } else if narrow {
            let mut list = div().flex().flex_col().gap(px(space::S));
            for pkg in &packages {
                let on = open.as_ref().is_some_and(|o| o.name == pkg.name);
                list = list.child(self.shop_row(pkg, on, cx));
            }
            column = column.child(list);
        } else {
            let gap = space::S;
            let cell = ((self.shop_ui.room - 2.0 * space::XL - gap * (ACROSS as f32 - 1.0))
                / ACROSS as f32)
                .max(160.0);
            let mut grid = div().grid().grid_cols(ACROSS).gap(px(gap));
            for pkg in &packages {
                grid = grid.child(self.shop_tile(pkg, cell, cx));
            }
            column = column.child(grid);
        }
        if self.model.shop.next.is_some() {
            column = column.child(
                div().flex().justify_center().child(
                    self.small_button("shop-more", "More", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(f) = this.model.shop_more() {
                                this.shop_send(f, cx);
                            }
                        })),
                ),
            );
        }
        let pane = open.map(|o| self.shop_pane(&o, cx));
        page.child(
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    div()
                        .id("shop-tiles")
                        .h_full()
                        .when(narrow, |d| d.w(px(layout::LIST)).flex_none())
                        .when(!narrow, |d| d.flex_1())
                        .min_w_0()
                        .overflow_y_scroll()
                        .child(column),
                )
                .children(pane),
        )
        .children(popup)
    }

    /// A category pill, filled while it's the one picked, as Find's are.
    fn shop_pill(&self, id: SharedString, label: &str, on: bool) -> Stateful<Div> {
        let p = self.p;
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.to_string())
            .h(px(control::SEGMENT))
            .px(px(space::M))
            .flex()
            .items_center()
            .rounded_full()
            .text_size(px(size::SMALL))
            .cursor_pointer()
            .when(on, |d| d.bg(p.button).text_color(p.button_ink))
            .when(!on, |d| {
                d.border_1().border_color(p.line).soft_hover(
                    transparent_black(),
                    p.hover,
                    Some((p.ink_2, p.ink)),
                )
            })
            .child(label.to_string())
    }

    /// What a package does beyond drawing, as a small icon in its tile's corner.
    fn does_icon(&self, pkg: &Package) -> Option<Div> {
        let icon = match pkg.does()? {
            Does::Tables => Ico::Table,
            Does::Actions => Ico::MessageSquare,
            Does::Logic => Ico::Cpu,
        };
        Some(
            div()
                .flex_none()
                .text_color(self.p.ink_3)
                .child(Icon::new(icon).xsmall()),
        )
    }

    /// A package's name, with Verified's mark after it for an author the shop verified.
    fn shop_name(&self, pkg: &Package, ink: Hsla) -> Div {
        div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(space::XS))
            .text_size(px(size::SMALL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .child(div().truncate().child(pkg.short().to_string()))
            .when(pkg.verified, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(self.p.ink_2)
                        .child(Icon::new(Ico::BadgeCheck).xsmall()),
                )
            })
    }

    /// A package as a tile: its first example drawn small and live, its name, and its
    /// author and installs under it.
    fn shop_tile(&self, pkg: &Package, cell: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let name = pkg.name.clone();
        let inner = cell - 2.0 * space::S - 2.0;
        let shown = pkg.preview.as_ref().map(|v| {
            preview(
                p,
                shop_tint(p),
                v,
                format!("shop-tile-{name}"),
                inner / PREVIEW_SCALE - 2.0 * space::S,
                PREVIEW_SCALE,
            )
        });
        div()
            .id(SharedString::from(format!("shop-tile-{name}")))
            .role(Role::Button)
            .aria_label(pkg.short().to_string())
            .min_w_0()
            .p(px(space::S))
            .flex()
            .flex_col()
            .gap(px(space::S))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .cursor_pointer()
            .soft_hover(self.card_fill(), p.hover, None)
            .child(
                div()
                    .h(px(PREVIEW_H))
                    .p(px(space::S))
                    .rounded(px(radius::ROW + 2.0))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.line)
                    .overflow_hidden()
                    .children(shown),
            )
            .child(
                div()
                    .px(px(space::XS))
                    .pb(px(space::XS))
                    .flex()
                    .items_end()
                    .gap(px(space::S))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(self.shop_name(pkg, p.ink))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(size::CAPTION))
                                    .text_color(p.ink_3)
                                    .child(pkg.line()),
                            ),
                    )
                    .children(self.does_icon(pkg)),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let f = this.model.shop_open(&name);
                this.shop_send(f, cx);
            }))
            .into_any_element()
    }

    /// A package as a row, while one is open beside the tiles: its mark, name and author.
    fn shop_row(&self, pkg: &Package, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let name = pkg.name.clone();
        div()
            .id(SharedString::from(format!("shop-row-{name}")))
            .role(Role::Button)
            .aria_label(pkg.short().to_string())
            .p(px(space::M))
            .flex()
            .flex_col()
            .gap(px(space::S))
            .rounded(px(radius::CARD))
            .border_1()
            .cursor_pointer()
            .when(on, |d| d.border_color(p.line_strong).bg(p.active))
            .when(!on, |d| {
                d.border_color(p.line).soft_hover(p.bg, p.hover, None)
            })
            .child(package_mark(p, &pkg.name, BADGE_STEP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(self.shop_name(pkg, p.ink))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(size::CAPTION))
                            .text_color(p.ink_3)
                            .child(pkg.author.clone()),
                    ),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                let f = this.model.shop_open(&name);
                this.shop_send(f, cx);
            }))
            .into_any_element()
    }

    /// The package opened, beside the tiles.
    fn shop_pane(&mut self, o: &shop::Opened, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        let k = motion::arrive(&SharedString::from("shop-pane"), motion::SLIDE);
        let close = self
            .close_button("shop-pane-close")
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.shop_close();
                cx.notify();
            }));
        let listed = self
            .model
            .shop
            .packages
            .iter()
            .find(|q| q.name == o.name)
            .cloned();
        let detail = o.detail.clone();
        let pkg = detail
            .as_ref()
            .map(|d| d.package.clone())
            .or(listed)
            .unwrap_or_else(|| Package {
                name: o.name.clone(),
                ..Package::default()
            });
        let by = [format!("by {}", pkg.author), pkg.version.clone()]
            .into_iter()
            .filter(|w| !w.trim().is_empty() && w != "by ")
            .collect::<Vec<_>>()
            .join(" · ");
        let head = div()
            .flex()
            .items_center()
            .gap(px(space::M))
            .child(package_mark(p, &pkg.name, BADGE))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::XS + 2.0))
                            .text_size(px(size::BODY + 2.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(div().truncate().child(pkg.short().to_string()))
                            .when(pkg.verified, |d| {
                                d.child(
                                    div()
                                        .text_color(p.ink_2)
                                        .child(Icon::new(Ico::BadgeCheck).small()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(size::CAPTION))
                            .text_color(p.ink_3)
                            .truncate()
                            .child(by),
                    ),
            )
            .child(close);
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(space::L))
            .p(px(space::XL))
            .child(head);
        if !pkg.description.is_empty() {
            body = body.child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_2)
                    .child(pkg.description.clone()),
            );
        }
        if let Some(e) = &o.error {
            body = body.child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.bad)
                    .child(e.clone()),
            );
        }
        if let Some(d) = &detail {
            body = body.child(self.shop_stage(o, d, cx));
        }
        // Install, or Installed with Remove, for every agent of the person's.
        let busy = self.model.shop.busy.contains(&o.name);
        let action = if busy {
            self.small_button(
                "shop-install",
                if pkg.installed.is_empty() {
                    "Installing…"
                } else {
                    "Removing…"
                },
                true,
            )
        } else if pkg.installed.is_empty() {
            let name = o.name.clone();
            self.small_button("shop-install", "Install", true)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = this.model.shop_install(&name);
                    this.shop_send(f, cx);
                }))
        } else {
            let name = o.name.clone();
            self.small_button("shop-install", "Remove", false)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = this.model.shop_remove(&name);
                    this.shop_send(f, cx);
                }))
        };
        let note = if pkg.installed.is_empty() {
            "For every agent of yours".to_string()
        } else {
            format!("Installed {} · for every agent of yours", pkg.installed)
        };
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(space::M))
                .child(action)
                .child(
                    div()
                        .text_size(px(size::SMALL))
                        .text_color(p.ink_3)
                        .child(note),
                ),
        );
        if let Some(said) = &o.said {
            body = body.child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.bad)
                    .child(said.clone()),
            );
        }
        body = body.child(self.shop_facts(&pkg, detail.as_ref()));
        body = body.child(self.shop_links(o, cx));
        div()
            .id("shop-pane")
            .flex_1()
            .min_w(px(layout::DETAIL_LEAST))
            .h_full()
            .opacity(k)
            .border_l_1()
            .border_color(p.line)
            .child(
                div()
                    .id(SharedString::from(format!("shop-pane-{}", o.name)))
                    .size_full()
                    .overflow_y_scroll()
                    .child(body),
            )
            .into_any_element()
    }

    /// The package's examples on a stage: a tab for each, the light and dark switch, and
    /// the one picked drawn as loom draws it.
    fn shop_stage(&self, o: &shop::Opened, d: &Detail, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let dark = o.dark.unwrap_or(p.dark);
        let shown = Palette::new(dark);
        let mut tabs = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .gap(px(space::XS));
        for (n, (name, _)) in d.examples.iter().enumerate() {
            let on = n == o.example;
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("shop-example-{n}")))
                    .role(Role::Tab)
                    .h(px(control::SEGMENT))
                    .px(px(space::M))
                    .flex()
                    .items_center()
                    .rounded(px(radius::ROW))
                    .text_size(px(size::SMALL))
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(p.bg)
                            .text_color(p.ink)
                            .font_weight(FontWeight::MEDIUM)
                            .border_1()
                            .border_color(p.line)
                    })
                    .when(!on, |d| d.soft_ink(p.ink_2, p.ink))
                    .child(name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.shop_example(n);
                        cx.notify();
                    })),
            );
        }
        let scheme = |id: &'static str, icon: Ico, is_dark: bool| {
            let on = dark == is_dark;
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(if is_dark { "Dark" } else { "Light" })
                .size(px(control::ICON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(p.bg).text_color(p.ink).border_1().border_color(p.line)
                })
                .when(!on, |d| d.soft_ink(p.ink_3, p.ink))
                .child(Icon::new(icon).xsmall())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.model.shop_scheme(is_dark);
                    cx.notify();
                }))
        };
        let room =
            (self.shop_ui.room - layout::LIST - 2.0 * space::XL - 2.0 * space::M - 2.0 * space::L)
                .max(320.0);
        let drawn = d
            .examples
            .get(o.example)
            .and_then(|(_, v)| v.as_ref())
            .map(|v| {
                preview(
                    shown,
                    shop_tint(shown),
                    v,
                    format!("shop-stage-{}-{}-{dark}", o.name, o.example),
                    room,
                    1.0,
                )
            });
        div()
            .p(px(space::M))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .rounded(px(radius::CARD))
            .bg(p.raised)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .child(tabs)
                    .child(scheme("shop-light", Ico::Sun, false))
                    .child(scheme("shop-dark", Ico::Moon, true)),
            )
            .child(
                div()
                    .p(px(space::L))
                    .rounded(px(radius::ROW + 2.0))
                    .border_1()
                    .border_color(shown.line)
                    .bg(shown.bg)
                    .overflow_hidden()
                    .children(drawn),
            )
    }

    /// Can do, Components, Licence, Installs and Updated, each its label then its value.
    fn shop_facts(&self, pkg: &Package, d: Option<&Detail>) -> Div {
        let p = self.p;
        let fact = |label: &str, value: AnyElement| {
            div()
                .flex()
                .items_start()
                .gap(px(space::M))
                .child(
                    div()
                        .w(px(84.0))
                        .flex_none()
                        .text_size(px(size::SMALL))
                        .text_color(p.ink_3)
                        .child(label.to_string()),
                )
                .child(div().flex_1().min_w_0().child(value))
        };
        let words = |text: String| {
            div()
                .text_size(px(size::SMALL))
                .text_color(p.ink)
                .child(text)
                .into_any_element()
        };
        let mut chips = div().flex().flex_wrap().gap(px(space::XS));
        for c in &pkg.components {
            chips = chips.child(component_chip(p, c).bg(p.raised));
        }
        let mut facts = div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .child(fact(
                "Can do",
                can_do_lines(p, &pkg.can_do, 1.0).into_any_element(),
            ))
            .child(fact("Components", chips.into_any_element()));
        if let Some(d) = d {
            if !d.license.is_empty() {
                facts = facts.child(fact("Licence", words(d.license.clone())));
            }
        }
        facts = facts.child(fact("Installs", words(shop::thousands(pkg.installs))));
        if let Some(d) = d {
            let updated = d.updated();
            if !updated.is_empty() {
                facts = facts.child(fact("Updated", words(updated)));
            }
        }
        facts
    }

    /// On loom.rip, and Report…, which opens a reason that goes to the shop's review.
    fn shop_links(&self, o: &shop::Opened, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let link = |id: &'static str, icon: Ico, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .flex()
                .items_center()
                .gap(px(space::XS + 2.0))
                .text_size(px(size::SMALL))
                .cursor_pointer()
                .soft_ink(p.ink_3, p.ink)
                .child(Icon::new(icon).xsmall())
                .child(label)
        };
        let page = format!("https://loom.rip/shop/{}", o.name);
        let mut out = div().flex().flex_col().gap(px(space::M)).child(
            div()
                .flex()
                .items_center()
                .gap(px(space::L))
                .child(
                    link("shop-on-site", Ico::ExternalLink, "On loom.rip")
                        .on_click(move |_, _, cx| cx.open_url(&page)),
                )
                .when(!o.reported, |d| {
                    d.child(
                        link("shop-report", Ico::Flag, "Report…").on_click(cx.listener(
                            |this, _, _, cx| {
                                let on =
                                    !this.model.shop.open.as_ref().is_some_and(|o| o.reporting);
                                this.model.shop_reporting(on);
                                cx.notify();
                            },
                        )),
                    )
                })
                .when(o.reported, |d| {
                    d.child(
                        div()
                            .text_size(px(size::SMALL))
                            .text_color(p.ink_3)
                            .child("Reported"),
                    )
                }),
        );
        if o.reporting {
            let name = o.name.clone();
            out = out.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(size::SMALL))
                            .child(Input::new(&self.shop_ui.reason)),
                    )
                    .child(
                        self.small_button("shop-report-send", "Report", true)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let reason = this.shop_ui.reason.read(cx).value().to_string();
                                if let Some(f) = this.model.shop_report(&name, &reason) {
                                    this.shop_send(f, cx);
                                }
                            })),
                    ),
            );
        }
        out
    }

    /// Publish…, over the Shop tab until Cancel, Done or a click outside it.
    fn publish_popup(&mut self, pb: &shop::Publish, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let label = |text: &str| {
            div()
                .text_size(px(size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink_2)
                .child(text.to_string())
        };
        // The person's saved components, to tick.
        let mut picks = div()
            .flex()
            .flex_col()
            .gap(px(space::S))
            .child(label("Components"));
        if pb.listed && pb.components.is_empty() {
            picks = picks.child(
                div()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("No saved components yet. Ask an agent to save one."),
            );
        }
        for (n, c) in pb.components.iter().enumerate() {
            let on = pb.picked.contains(c);
            let name = c.clone();
            picks = picks.child(
                div()
                    .id(SharedString::from(format!("publish-pick-{n}")))
                    .role(Role::CheckBox)
                    .aria_label(c.clone())
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .cursor_pointer()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink)
                    .child(tick_box(p, on))
                    .child(div().truncate().child(c.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.model.publish_tick(&name) {
                            this.shop_send(f, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let author = if self.model.shop.author.is_empty() {
            "you".to_string()
        } else {
            self.model.shop.author.clone()
        };
        let name_field = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(label("Name"))
            .child(
                div().text_size(px(size::SMALL)).child(
                    Input::new(&self.shop_ui.name)
                        .prefix(div().text_color(p.ink_3).child(format!("{author}/"))),
                ),
            );
        let version_field = div()
            .w(px(96.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(label("Version"))
            .child(
                div()
                    .text_size(px(size::SMALL))
                    .font_family(crate::prefs::mono_font())
                    .child(Input::new(&self.shop_ui.version)),
            );
        let licence_field = div()
            .w(px(112.0))
            .flex_none()
            .relative()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(label("Licence"))
            .child(self.licence_menu(&pb.license, cx));
        let description = div()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(label("Description"))
            .child(
                div()
                    .text_size(px(size::SMALL))
                    .child(Input::new(&self.shop_ui.description)),
            );
        let mut cats = div().flex().flex_wrap().gap(px(space::XS));
        for (n, c) in self.model.shop.categories.clone().into_iter().enumerate() {
            let on = pb.categories.contains(&c);
            let label = capitalized(&c);
            cats = cats.child(
                self.shop_pill(SharedString::from(format!("publish-cat-{n}")), &label, on)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.model.publish_category(&c) {
                            this.shop_send(f, cx);
                        }
                        cx.notify();
                    })),
            );
        }
        let categories = div()
            .flex()
            .flex_col()
            .gap(px(space::XS))
            .child(label("Categories"))
            .child(cats);
        // How it will look and what it can do, from shop.prepare.
        let prepared = pb.prepared.clone().unwrap_or_default();
        let shown = prepared
            .examples
            .first()
            .and_then(|(_, v)| v.clone())
            .map(|v| {
                div()
                    .w(px(176.0))
                    .flex_none()
                    .h(px(96.0))
                    .p(px(space::S))
                    .rounded(px(radius::ROW + 2.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .overflow_hidden()
                    .child(preview(
                        p,
                        shop_tint(p),
                        &v,
                        "publish-preview".to_string(),
                        220.0,
                        0.7,
                    ))
            });
        let can = (!prepared.can_do.is_empty()).then(|| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(space::XS))
                .child(label("Can do"))
                .child(can_do_lines(p, &prepared.can_do, 1.0))
        });
        let problems = (!prepared.problems.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .text_size(px(size::SMALL))
                .text_color(p.bad)
                .children(prepared.problems.iter().map(|w| div().child(w.clone())))
        });
        let fields = div()
            .flex_1()
            .min_w_0()
            .p(px(space::L))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(space::S))
                    .child(name_field)
                    .child(version_field)
                    .child(licence_field),
            )
            .child(description)
            .child(categories)
            .when(shown.is_some() || can.is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(space::M))
                        .children(shown)
                        .children(can),
                )
            })
            .children(problems);
        let close = self
            .close_button("publish-close")
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.publish_close();
                cx.notify();
            }));
        let card = div()
            .id("publish")
            .occlude()
            .w(px(PUBLISH_W))
            .flex()
            .flex_col()
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .child(
                div()
                    .px(px(space::L))
                    .py(px(space::M))
                    .flex()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(p.line)
                    .child(
                        div()
                            .text_size(px(size::BODY))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(if pb.card.is_some() {
                                "Publish from the card"
                            } else {
                                "Publish to the shop"
                            }),
                    )
                    .child(close),
            )
            .child(
                div()
                    .flex()
                    .child(
                        div()
                            .id("publish-picks")
                            .w(px(PICK_W))
                            .flex_none()
                            .max_h(px(360.0))
                            .overflow_y_scroll()
                            .p(px(space::L))
                            .border_r_1()
                            .border_color(p.line)
                            .child(picks),
                    )
                    .child(fields),
            )
            .child(self.publish_foot(pb, cx));
        let dim: Hsla = rgb(0x000000).into();
        // Over the popup's whole pane, the room over the page too, as Secrets' import does.
        div()
            .absolute()
            .top(px(-space::L))
            .bottom_0()
            .left_0()
            .right_0()
            .occlude()
            .flex()
            .justify_center()
            .pt(px(space::L + space::XL + control::BUTTON))
            .bg(dim.opacity(if p.dark { 0.5 } else { 0.18 }))
            .child(div().child(card))
    }

    /// The licence picked, which opens the licences to pick from.
    fn licence_menu(&self, license: &str, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let button = div()
            .id("publish-licence")
            .role(Role::Button)
            .h(px(control::BUTTON_SMALL))
            .px(px(space::S + 2.0))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(radius::INPUT))
            .border_1()
            .border_color(p.line_strong)
            .bg(p.bg)
            .text_size(px(size::SMALL))
            .text_color(p.ink)
            .cursor_pointer()
            .child(license.to_string())
            .child(
                div()
                    .text_color(p.ink_3)
                    .child(Icon::new(Ico::ChevronDown).xsmall()),
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.shop_ui.licences = !this.shop_ui.licences;
                cx.notify();
            }));
        let menu = self.shop_ui.licences.then(|| {
            let mut list = div()
                .id("publish-licences")
                .occlude()
                .w(px(140.0))
                .p(px(space::XS))
                .flex()
                .flex_col()
                .bg(p.raised)
                .border_1()
                .border_color(p.line_strong)
                .rounded(px(radius::ROW + 2.0))
                .shadow_lg()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.shop_ui.licences = false;
                    cx.notify();
                }));
            for (n, l) in LICENSES.iter().enumerate() {
                let on = *l == license;
                list = list.child(
                    div()
                        .id(SharedString::from(format!("publish-licence-{n}")))
                        .px(px(space::S))
                        .h(px(control::BUTTON_SMALL))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(radius::ROW))
                        .text_size(px(size::SMALL))
                        .text_color(p.ink)
                        .cursor_pointer()
                        .soft_hover(transparent_black(), p.hover, None)
                        .child(l.to_string())
                        .when(on, |d| d.child(Icon::new(Ico::Check).xsmall()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.shop_ui.licences = false;
                            this.model.publish_field("license", l);
                            this.publish_typed(cx);
                        })),
                );
            }
            deferred(
                anchored()
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(px(space::S))
                    .child(list),
            )
            .with_priority(2)
        });
        div().relative().child(button).when_some(menu, |d, m| {
            d.child(
                div()
                    .absolute()
                    .top(px(control::BUTTON_SMALL + space::XS))
                    .left_0()
                    .child(m),
            )
        })
    }

    /// Publish…'s foot: Cancel and Publish; the code while loom.rip links this loom; what
    /// the shop said once it has.
    fn publish_foot(&mut self, pb: &shop::Publish, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let cancel = self
            .small_button("publish-cancel", "Cancel", false)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.publish_close();
                cx.notify();
            }));
        let quiet = |text: String| {
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(size::SMALL))
                .text_color(p.ink_3)
                .child(text)
        };
        let foot = div()
            .px(px(space::L))
            .py(px(space::M))
            .flex()
            .items_center()
            .gap(px(space::M))
            .border_t_1()
            .border_color(p.line);
        match &pb.stage {
            Stage::Linking => {
                let code = div()
                    .flex_none()
                    .px(px(space::S + 2.0))
                    .py(px(space::XS))
                    .rounded(px(radius::ROW))
                    .bg(p.active)
                    .font_family(crate::prefs::mono_font())
                    .text_size(px(size::SMALL))
                    .text_color(p.ink)
                    .child(self.model.shop.code.clone());
                // How the code stands, in the instance's words: red when signing in on
                // loom.rip isn't open, or the shop couldn't be reached.
                let shop = &self.model.shop;
                let line = if shop.link_said.is_empty() {
                    quiet("Say yes on loom.rip to link this loom to your account.".into())
                } else if shop.link_bad {
                    quiet(format!("{}.", shop.link_said)).text_color(p.bad)
                } else {
                    quiet(format!("{}.", shop.link_said))
                };
                foot.child(code).child(line).child(cancel).child(
                    self.small_button("publish-open-again", "Open again", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.publish_link_again();
                            cx.notify();
                        })),
                )
            }
            Stage::Sending => foot.child(quiet("Publishing…".into())).child(cancel),
            Stage::Done { line, .. } => foot
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(size::SMALL))
                        .text_color(p.ink)
                        .child(line.clone()),
                )
                .child(
                    self.small_button("publish-done", "Done", true)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.publish_close();
                            cx.notify();
                        })),
                ),
            Stage::Editing | Stage::Failed(_) => {
                let said = match &pb.stage {
                    Stage::Failed(why) => div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(size::SMALL))
                        .text_color(p.bad)
                        .child(why.clone()),
                    _ => quiet(
                        "Your first package is looked at by a person before it's listed.".into(),
                    ),
                };
                let ready = pb.ready();
                let publish = self
                    .small_button("publish-send", "Publish", true)
                    .when(!ready, |d| d.opacity(0.45).cursor_default())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.model.shop.publish.as_ref().is_some_and(|p| p.ready()) {
                            return;
                        }
                        for f in this.model.publish_send() {
                            this.send(f);
                        }
                        cx.notify();
                    }));
                foot.child(said).child(cancel).child(publish)
            }
        }
    }
}

/// A tick box, filled with a check while it's on.
fn tick_box(p: Palette, on: bool) -> Div {
    div()
        .size(px(16.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .border_1()
        .when(on, |d| {
            d.border_color(p.button)
                .bg(p.button)
                .text_color(p.button_ink)
                .child(Icon::new(Ico::Check).xsmall())
        })
        .when(!on, |d| d.border_color(p.line_strong))
}

/// A category as a pill says it: "finance" is Finance.
fn capitalized(word: &str) -> String {
    let mut c = word.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
