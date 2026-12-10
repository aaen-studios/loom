//! The person's secrets (docs/agents-that-do-things.md, "Secrets"), as `model/vault.rs` works them out. The
//! Secrets page: the kinds as pills over the list, and the secret picked beside it, each
//! field changed where it is; a value shows only once the system's own check has passed
//! (`system_check`). Its … menu has Export, a popup whose Include values asks the same
//! check before the file is saved, and Import, which says what it added and skipped. In
//! the chat, the card an agent asks for a new secret on, and a secret's first use in a
//! place, asked with the call it would make.

use super::*;
use crate::model::vault::{self, FirstUse, Form, Secret, KINDS, PILLS};

/// How wide the list is beside the one picked, at most.
const LIST_W: f32 = 230.0;
/// What a menu item does when it's clicked.
type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How wide a field's name is in the one picked.
const LABEL_W: f32 = 92.0;
/// How far a small box's words are from its edge.
const INPUT_INSET: f32 = 8.0;
/// How tall the ask card's Kind is, as its boxes are.
const ASK_BOX_H: f32 = 27.0;

/// The Secrets page's boxes and what's open on it: the picked secret's fields, filled
/// from the secret named in `filled`; the site box, while + Site is open; the kind
/// menu; and a new secret's form.
pub(super) struct VaultUi {
    pub name_in: Entity<InputState>,
    pub username_in: Entity<InputState>,
    pub note_in: Entity<InputState>,
    pub value_in: Entity<InputState>,
    pub site_in: Entity<InputState>,
    pub filled: Option<String>,
    pub adding_site: bool,
    pub kind_menu: bool,
    pub new_name_in: Entity<InputState>,
    pub new_username_in: Entity<InputState>,
    pub new_value_in: Entity<InputState>,
    pub new_site_in: Entity<InputState>,
    pub new_note_in: Entity<InputState>,
    pub new_kind: String,
    /// When a press outside the … menu last closed it.
    pub menu_closed: Option<Instant>,
}

/// Which of the picked secret's fields a box is.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Name,
    Username,
    Note,
    Value,
    Site,
}

impl VaultUi {
    pub fn new(window: &mut Window, cx: &mut Context<Loom>) -> VaultUi {
        let field = |window: &mut Window,
                     cx: &mut Context<Loom>,
                     placeholder: &'static str,
                     masked: bool| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .masked(masked)
            })
        };
        let name_in = field(window, cx, "FIKEN_TOKEN", false);
        let username_in = field(window, cx, "Add a username", false);
        let note_in = field(window, cx, "Add a note", false);
        let value_in = field(window, cx, "Paste it here", false);
        let site_in = field(window, cx, "github.com", false);
        // Enter, or leaving the box, keeps what's in it.
        for (state, which) in [
            (&name_in, Field::Name),
            (&username_in, Field::Username),
            (&note_in, Field::Note),
            (&value_in, Field::Value),
            (&site_in, Field::Site),
        ] {
            cx.subscribe_in(
                state,
                window,
                move |this: &mut Loom, state, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        let typed = state.read(cx).value().to_string();
                        this.secret_field_done(which, &typed, cx);
                    }
                },
            )
            .detach();
        }
        VaultUi {
            name_in,
            username_in,
            note_in,
            value_in,
            site_in,
            filled: None,
            adding_site: false,
            kind_menu: false,
            new_name_in: field(window, cx, "FIKEN_TOKEN", false),
            new_username_in: field(window, cx, "Optional", false),
            new_value_in: field(window, cx, "Paste it here", true),
            new_site_in: field(window, cx, "github.com, api.fiken.no", false),
            new_note_in: field(window, cx, "Optional", false),
            new_kind: "key".into(),
            menu_closed: None,
        }
    }
}

/// In the perf build, the file in `var` (`LOOM_IMPORT`, `LOOM_EXPORT`), taken in place
/// of the system's file dialog, so Import and Export can be checked off screen.
fn perf_file(var: &str) -> Option<std::path::PathBuf> {
    if !cfg!(feature = "perf") {
        return None;
    }
    std::env::var(var).ok().map(std::path::PathBuf::from)
}

/// A secret's icon, by its kind: a site's globe for a password, as the render has it.
fn kind_icon(kind: &str) -> Ico {
    match kind {
        "password" => Ico::Globe,
        "card" => Ico::CreditCard,
        "note" => Ico::StickyNote,
        _ => Ico::Key,
    }
}

impl Loom {
    /// Readies the Secrets page before it's drawn: the picked secret's boxes hold what
    /// it has, each time another is picked or it changes.
    pub(super) fn ready_secrets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let split = self.list_split();
        let open = match &self.model.vault.open {
            Some(Some(name)) => Some(name.clone()),
            Some(None) => None,
            // Side by side, the first the pill shows is open until another is picked.
            None if split => self
                .model
                .shown_secrets()
                .first()
                .map(|&i| self.model.secrets[i].name.clone()),
            None => None,
        };
        let Some(name) = open else {
            self.vault_ui.filled = None;
            return;
        };
        let Some(k) = self.model.secrets.iter().find(|k| k.name == name).cloned() else {
            return;
        };
        let shown = self
            .model
            .vault
            .shown
            .get(&name)
            .cloned()
            .unwrap_or_default();
        if self.vault_ui.filled.as_deref() == Some(name.as_str()) {
            // The value box holds the value once it's shown.
            let value = self.vault_ui.value_in.read(cx).value().to_string();
            if value.is_empty() && !shown.is_empty() {
                self.vault_ui
                    .value_in
                    .update(cx, |s, cx| s.set_value(shown.clone(), window, cx));
            }
            return;
        }
        self.vault_ui.filled = Some(name.clone());
        self.vault_ui.adding_site = false;
        self.vault_ui.kind_menu = false;
        for (state, text) in [
            (&self.vault_ui.name_in, k.name.clone()),
            (&self.vault_ui.username_in, k.username.clone()),
            (&self.vault_ui.note_in, k.note.clone()),
            (&self.vault_ui.value_in, shown),
            (&self.vault_ui.site_in, String::new()),
        ] {
            state.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// The name of the secret open beside the list, as `ready_secrets` filled it.
    fn secret_open(&self) -> Option<Secret> {
        let name = self.vault_ui.filled.as_ref()?;
        self.model.secrets.iter().find(|k| &k.name == name).cloned()
    }

    /// A box of the open secret's left with Enter or by leaving it: what changed is
    /// kept.
    fn secret_field_done(&mut self, which: Field, typed: &str, cx: &mut Context<Self>) {
        let Some(k) = self.secret_open() else {
            return;
        };
        let frame = match which {
            Field::Name => self.model.rename_secret(&k.name, typed),
            Field::Username if typed.trim() != k.username => {
                self.model.change_secret(&k.name, "username", typed)
            }
            Field::Note if typed != k.note => self.model.change_secret(&k.name, "note", typed),
            Field::Value => {
                let had = self.model.vault.shown.get(&k.name).cloned();
                if had.is_some_and(|v| v != typed) {
                    self.model.change_secret(&k.name, "value", typed)
                } else {
                    None
                }
            }
            Field::Site => {
                self.vault_ui.adding_site = false;
                self.model.add_secret_site(&k.name, typed)
            }
            _ => None,
        };
        if let Some(f) = frame {
            self.send(f);
        }
        if which == Field::Name {
            self.vault_ui.filled = None;
        }
        cx.notify();
    }

    /// Show, on the open secret: the system's own check first, off the app's thread,
    /// then its value from the instance.
    fn show_secret(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.vault.checking.is_some() {
            return;
        }
        self.model.vault.checking = Some(name.clone());
        let handle = shell::hwnd(window);
        let why = format!("Show your secret {name}");
        let task = cx
            .background_executor()
            .spawn(async move { crate::system_check::confirm(handle, &why) });
        cx.spawn(async move |this, cx| {
            let passed = task.await;
            let _ = this.update(cx, |loom, cx| {
                match passed {
                    Ok(true) => {
                        let f = loom.model.reveal_secret(&name);
                        loom.send(f);
                    }
                    Ok(false) => loom.model.vault.checking = None,
                    Err(e) => {
                        loom.model.vault.checking = None;
                        loom.model.notices.push(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Export, in the Export popup: with Include values, the system's own check first, off
    /// the app's thread, as Show has it; then the export from the instance, which the app
    /// saves where the person says (`save_secrets`).
    fn export_secrets(&mut self, values: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !values {
            let f = self.model.export_secrets(false);
            self.send(f);
            cx.notify();
            return;
        }
        if self.model.vault.export_checking {
            return;
        }
        self.model.vault.export_checking = true;
        let handle = shell::hwnd(window);
        let task = cx.background_executor().spawn(async move {
            crate::system_check::confirm(handle, "Export your secrets with their values")
        });
        cx.spawn(async move |this, cx| {
            let passed = task.await;
            let _ = this.update(cx, |loom, cx| {
                match passed {
                    Ok(true) => {
                        let f = loom.model.export_secrets(true);
                        loom.send(f);
                    }
                    Ok(false) => loom.model.vault.export_checking = false,
                    Err(e) => {
                        loom.model.vault.export_checking = false;
                        loom.model.notices.push(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks where to save the export `secret.export` gave, and saves it there.
    pub(super) fn save_secrets(&mut self, file: vault::Exported, cx: &mut Context<Self>) {
        if let Some(path) = perf_file("LOOM_EXPORT") {
            self.write_secrets(&file, &path);
            return;
        }
        let name = vault::export_file(&chrono::Local::now().format("%Y-%m-%d").to_string());
        let picked = cx.prompt_for_new_path(&downloads(), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = picked.await {
                let _ = this.update(cx, |loom, cx| {
                    loom.write_secrets(&file, &path);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The export written to `path`, and what came of it said.
    fn write_secrets(&mut self, file: &vault::Exported, path: &std::path::Path) {
        match std::fs::write(path, file.text.as_bytes()) {
            Ok(()) => self.model.said.push(format!(
                "Saved {} to {}",
                vault::secrets_words(file.count),
                path.display()
            )),
            Err(e) => self
                .model
                .notices
                .push(format!("The secrets couldn't be saved: {e}")),
        }
    }

    /// Import…, in the … menu: the system's file picker, then the file's secrets to the
    /// instance, which says what it added and skipped.
    fn import_secrets(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = perf_file("LOOM_IMPORT") {
            self.import_from(&path);
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |loom, cx| {
                loom.import_from(&path);
                cx.notify();
            });
        })
        .detach();
    }

    /// The secrets in the file at `path`, sent to the instance to import.
    fn import_from(&mut self, path: &std::path::Path) {
        let file = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        match std::fs::read_to_string(path) {
            Ok(text) => {
                if let Some(f) = self.model.import_secrets(&file, &text) {
                    self.send(f);
                }
            }
            Err(e) => self
                .model
                .notices
                .push(format!("{file} couldn't be read: {e}")),
        }
    }

    /// The … button beside New secret, and its menu: Export… and Import….
    fn secrets_more(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let open = self.model.vault.menu;
        let button = div()
            .id("secrets-more")
            .role(Role::Button)
            .aria_label("More")
            .size(px(control::ICON))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::ROW))
            .cursor_pointer()
            .when(open, |d| d.bg(p.active).text_color(p.ink))
            .when(!open, |d| {
                d.text_color(p.ink_2).soft_hover(
                    transparent_black(),
                    p.hover,
                    Some((p.ink_2, p.ink)),
                )
            })
            .child(Icon::new(Ico::Ellipsis).small())
            .on_click(cx.listener(|this, _, _, cx| {
                // The press that just closed it was on this button, which leaves it closed.
                let just_closed = this
                    .vault_ui
                    .menu_closed
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
                this.model.vault.menu = !this.model.vault.menu && !just_closed;
                this.model.vault.export = None;
                cx.notify();
            }));
        let menu = open.then(|| {
            div()
                .occlude()
                .w(px(180.0))
                .p(px(space::XS))
                .flex()
                .flex_col()
                .menu_look(p)
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    this.model.vault.menu = false;
                    this.vault_ui.menu_closed = Some(Instant::now());
                    cx.notify();
                }))
                .child(
                    self.menu_item("secrets-export", Ico::ArrowUpFromLine, "Export…", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.vault.menu = false;
                            this.model.vault.export = Some(false);
                            cx.notify();
                        })),
                )
                .child(
                    self.menu_item("secrets-import", Ico::ArrowDownToLine, "Import…", false)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.vault.menu = false;
                            this.import_secrets(cx);
                            cx.notify();
                        })),
                )
        });
        div().relative().child(button).when_some(menu, |d, menu| {
            d.child(
                div()
                    .absolute()
                    .top(px(control::ICON + space::XS))
                    .right_0()
                    .child(
                        deferred(anchored().anchor(Anchor::TopRight).child(menu)).with_priority(1),
                    ),
            )
        })
    }

    /// The Export popup under the head: "Export 6 secrets", Include values (off at first),
    /// and Cancel and Export, which carries the face check while the values go too.
    fn export_popup(&mut self, values: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let checking = self.model.vault.export_checking;
        let tick = div()
            .id("export-values")
            .role(Role::CheckBox)
            .aria_label("Include values")
            .flex()
            .items_center()
            .gap(px(space::S))
            .cursor_pointer()
            .text_size(px(size::SMALL))
            .text_color(p.ink)
            .child(
                div()
                    .size(px(16.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .border_1()
                    .when(values, |d| {
                        d.border_color(p.button)
                            .bg(p.button)
                            .text_color(p.button_ink)
                            .child(Icon::new(Ico::Check).xsmall())
                    })
                    .when(!values, |d| d.border_color(p.line_strong)),
            )
            .child("Include values")
            .on_click(cx.listener(|this, _, _, cx| {
                if !this.model.vault.export_checking {
                    if let Some(v) = this.model.vault.export.as_mut() {
                        *v = !*v;
                    }
                }
                cx.notify();
            }));
        let mut export = self.small_button(
            "export-go",
            if checking { "Checking…" } else { "Export" },
            true,
        );
        if values {
            export = export
                .child(Icon::new(Ico::ScanFace).xsmall())
                .flex_row_reverse()
                .gap(px(space::XS + 2.0));
        }
        div()
            .occlude()
            .w(px(260.0))
            .p(px(space::L - 2.0))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if !this.model.vault.export_checking {
                    this.model.vault.export = None;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(vault::export_title(self.model.secrets.len())),
            )
            .child(tick)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::S))
                    .child(
                        self.small_button("export-cancel", "Cancel", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.vault.export = None;
                                this.model.vault.export_checking = false;
                                cx.notify();
                            })),
                    )
                    .child(export.on_click(cx.listener(move |this, _, window, cx| {
                        this.export_secrets(values, window, cx)
                    }))),
            )
    }

    /// What an import did, over the page until Done: "Imported loom-secrets.json", then
    /// Added with the names it added and Skipped with those the person keeps already.
    fn imported_popup(&mut self, done: &vault::Imported, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let group = |icon: Ico, title: String, names: &[String]| {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::XS + 2.0))
                        .text_size(px(size::SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(Icon::new(icon).small())
                        .child(title),
                )
                .when(!names.is_empty(), |d| {
                    // Each name whole on its line, a comma after each but the last.
                    let mut listed = div()
                        .pl(px(20.0))
                        .flex()
                        .flex_wrap()
                        .gap_x(px(space::XS))
                        .text_size(px(size::SMALL))
                        .text_color(p.ink_2);
                    for (k, name) in names.iter().enumerate() {
                        let last = k + 1 == names.len();
                        listed = listed.child(div().whitespace_nowrap().child(if last {
                            name.clone()
                        } else {
                            format!("{name},")
                        }));
                    }
                    d.child(listed)
                })
        };
        let mut card = div()
            .id("imported")
            .occlude()
            .w(px(320.0))
            .p(px(space::L - 2.0))
            .flex()
            .flex_col()
            .gap(px(space::M))
            .bg(p.raised)
            .border_1()
            .border_color(p.line_strong)
            .rounded(px(radius::CARD))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.model.vault.imported = None;
                cx.notify();
            }))
            .child(
                div()
                    .truncate()
                    .text_size(px(size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(format!("Imported {}", done.file)),
            );
        if !done.added.is_empty() || done.skipped.is_empty() {
            card = card.child(group(
                Ico::CircleCheck,
                format!("Added {}", done.added.len()),
                &done.added,
            ));
        }
        if !done.skipped.is_empty() {
            card = card.child(group(
                Ico::CircleMinus,
                format!("Skipped {} you keep already", done.skipped.len()),
                &done.skipped,
            ));
        }
        card = card.child(
            div().flex().justify_end().child(
                self.small_button("imported-done", "Done", true)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.vault.imported = None;
                        cx.notify();
                    })),
            ),
        );
        let dim: Hsla = rgb(0x000000).into();
        // Over the popup's whole pane, the room over the page too.
        div()
            .absolute()
            .top(px(-space::L))
            .bottom_0()
            .left_0()
            .right_0()
            .occlude()
            .flex()
            .justify_center()
            .pt(px(space::L + space::XL + control::BUTTON + space::S))
            .bg(dim.opacity(if p.dark { 0.5 } else { 0.18 }))
            .child(div().child(card))
    }

    /// The Secrets page (docs/agents-that-do-things.md, "Secrets"): its title, the … menu and New secret, then
    /// the kinds as pills over the list, and the secret picked beside it; or, without room
    /// for both, the list until one is picked, and then the one picked with the way back.
    /// The Export popup opens under the head, and what an import did over the page.
    pub(super) fn secrets_page(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let split = self.list_split();
        let new = self
            .small_button("new-secret", "New secret", true)
            .child(Icon::new(Ico::Plus).xsmall())
            .flex_row_reverse()
            .gap(px(space::XS + 2.0))
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.vault.open = Some(None);
                this.vault_ui.filled = None;
                cx.notify();
            }));
        let more = self.secrets_more(cx);
        let export = self
            .model
            .vault
            .export
            .map(|values| self.export_popup(values, cx));
        let head = div()
            .min_h(px(control::BUTTON))
            .flex()
            .items_center()
            .gap(px(space::M))
            .child(
                div()
                    .flex_1()
                    .text_size(px(size::HEADING - 2.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("Secrets"),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(space::XS + 2.0))
                    .child(more)
                    .child(new)
                    .when_some(export, |d, pop| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(control::BUTTON_SMALL + space::S))
                                .right_0()
                                .child(
                                    deferred(
                                        anchored()
                                            .anchor(Anchor::TopRight)
                                            .snap_to_window_with_margin(px(space::S))
                                            .child(pop),
                                    )
                                    .with_priority(1),
                                ),
                        )
                    }),
            );
        let picking_new = self.model.vault.open == Some(None);
        let open = self.vault_ui.filled.clone();
        let detail_shown = picking_new || open.is_some();
        let mut body = div().flex_1().min_h_0().flex().gap(px(space::L));
        if split || !detail_shown {
            body = body.child(self.secrets_list(split, cx));
        }
        if detail_shown && (split || self.model.vault.open.is_some()) {
            let mut column = div().flex().flex_col().gap(px(space::M));
            if !split {
                column = column.child(
                    div()
                        .id("secret-back")
                        .size(px(control::ICON))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(radius::ROW))
                        .text_color(p.ink_2)
                        .cursor_pointer()
                        .soft_hover(transparent_black(), p.hover, Some((p.ink_2, p.ink)))
                        .child(Icon::new(Ico::ArrowLeft).small())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.vault.open = None;
                            this.vault_ui.filled = None;
                            cx.notify();
                        })),
                );
            }
            let pane = if picking_new {
                self.new_secret_pane(cx)
            } else {
                match self.secret_open() {
                    Some(k) => self.secret_pane(&k, cx),
                    None => div(),
                }
            };
            body = body.child(
                div()
                    .id(SharedString::from(format!(
                        "secret-pane-{}",
                        open.unwrap_or_else(|| "new".into())
                    )))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(column.child(pane)),
            );
        }
        let imported = self
            .model
            .vault
            .imported
            .clone()
            .map(|done| self.imported_popup(&done, cx));
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .child(
                div()
                    .id("secrets-page")
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(px(space::L))
                    .p(px(space::XL))
                    .child(head)
                    .child(body),
            )
            .children(imported)
    }

    /// The list: the kinds as pills, then each secret of the kind picked, with its icon,
    /// its name and its line.
    fn secrets_list(&mut self, split: bool, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut pills = div().flex().flex_wrap().gap(px(space::XS));
        for (k, (label, _)) in PILLS.iter().enumerate() {
            let on = self.model.vault.pill == k;
            pills = pills.child(
                div()
                    .id(SharedString::from(format!("secret-pill-{k}")))
                    .role(Role::Tab)
                    .aria_label(label.to_string())
                    .h(px(26.0))
                    .px(px(space::S + 2.0))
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
                    .when(!on, |d| {
                        d.text_color(p.ink_2)
                            .soft_hover(transparent_black(), p.hover, None)
                    })
                    .child(label.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.vault.pill = k;
                        cx.notify();
                    })),
            );
        }
        let now = model::now_ms();
        let shown = self.model.shown_secrets();
        let open = self.vault_ui.filled.clone();
        let mut rows = div()
            .id("secret-rows")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(self.card_fill());
        if shown.is_empty() {
            rows = rows.child(
                div()
                    .px(px(space::L))
                    .py(px(space::M))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("None yet"),
            );
        }
        for (n, &i) in shown.iter().enumerate() {
            let k = self.model.secrets[i].clone();
            let picked = open.as_deref() == Some(k.name.as_str());
            let name = k.name.clone();
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("secret-row-{}", k.name)))
                    .min_h(px(52.0))
                    .flex()
                    .items_center()
                    .gap(px(space::M))
                    .px(px(space::L - 2.0))
                    .py(px(space::S + 1.0))
                    .cursor_pointer()
                    .when(n > 0, |d| d.border_t_1().border_color(p.line))
                    .when(picked, |d| d.bg(p.active))
                    .when(!picked, |d| {
                        d.soft_hover(transparent_black(), p.hover, None)
                    })
                    .child(self.tile(kind_icon(&k.kind)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(size::BODY))
                                    .text_color(p.ink)
                                    .truncate()
                                    .child(k.name.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(size::CAPTION))
                                    .text_color(p.ink_3)
                                    .truncate()
                                    .child(k.line(now)),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.vault.open = Some(Some(name.clone()));
                        cx.notify();
                    })),
            );
        }
        let width = self
            .list_ui
            .shape
            .and_then(|s| s.list)
            .map(|w| w.min(LIST_W));
        div()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(space::S + 2.0))
            .map(|d| match (split, width) {
                (true, Some(w)) => d.w(px(w)).flex_none(),
                _ => d.flex_1().min_w_0(),
            })
            .child(pills)
            .child(rows)
    }

    /// A field of the one picked: its name, quiet, then what it is, and at its end what
    /// can be done with it.
    fn secret_field(
        &self,
        label: &str,
        value: impl IntoElement,
        side: Option<AnyElement>,
    ) -> AnyElement {
        let p = self.p;
        div()
            .min_h(px(44.0))
            .flex()
            .items_center()
            .gap(px(space::M))
            .px(px(space::L - 2.0))
            .py(px(space::XS + 1.0))
            .text_size(px(size::SMALL + 0.5))
            .child(
                div()
                    .w(px(LABEL_W))
                    .flex_none()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_2)
                    .child(label.to_string()),
            )
            .child(div().flex_1().min_w_0().child(value))
            .children(side)
            .into_any_element()
    }

    /// A box that reads as the field's text until it's clicked into, its words where
    /// the other fields' are.
    fn plain_input(&self, state: &Entity<InputState>) -> AnyElement {
        div()
            .ml(px(-INPUT_INSET))
            .child(Input::new(state).appearance(false).small())
            .into_any_element()
    }

    /// The secret picked: its name, kind, username, value, sites and note, each changed
    /// where it is, then where agents may use it, each with Take off, and Delete.
    fn secret_pane(&mut self, k: &Secret, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let mut rows: Vec<AnyElement> = Vec::new();
        rows.push(self.secret_field("Name", self.plain_input(&self.vault_ui.name_in), None));
        // Kind, and its menu of the four.
        let kind = {
            let menu_open = self.vault_ui.kind_menu;
            let mut menu = div()
                .flex()
                .flex_col()
                .p(px(space::XS))
                .min_w(px(160.0))
                .rounded(px(radius::CARD))
                .border_1()
                .border_color(p.line_strong)
                .bg(p.raised)
                .shadow(card_shadow(p));
            for (id, words) in KINDS {
                let name = k.name.clone();
                menu = menu.child(
                    div()
                        .id(SharedString::from(format!("secret-kind-{id}")))
                        .role(Role::MenuItem)
                        .aria_label(words.to_string())
                        .px(px(space::M))
                        .py(px(space::S))
                        .rounded(px(radius::ROW))
                        .cursor_pointer()
                        .text_size(px(size::SMALL))
                        .text_color(p.ink)
                        .soft_hover(transparent_black(), p.hover, None)
                        .child(words.to_string())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vault_ui.kind_menu = false;
                            if let Some(f) = this.model.change_secret(&name, "kind", id) {
                                this.send(f);
                            }
                            cx.notify();
                        })),
                );
            }
            div()
                .relative()
                .child(
                    div()
                        .id("secret-kind")
                        .role(Role::Button)
                        .aria_label("Kind")
                        .flex()
                        .items_center()
                        .gap(px(space::XS))
                        .cursor_pointer()
                        .text_color(p.ink)
                        .child(vault::kind_words(&k.kind))
                        .child(
                            div()
                                .text_color(p.ink_3)
                                .child(Icon::new(Ico::ChevronDown).xsmall()),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_ui.kind_menu = !this.vault_ui.kind_menu;
                            cx.notify();
                        })),
                )
                .when(menu_open, |d| {
                    d.child(
                        deferred(
                            anchored()
                                .anchor(Anchor::TopLeft)
                                .snap_to_window_with_margin(px(space::S))
                                .child(div().occlude().mt(px(space::L)).child(menu)),
                        )
                        .with_priority(1),
                    )
                })
        };
        rows.push(self.secret_field("Kind", kind, None));
        if k.kind == "password" || !k.username.is_empty() {
            rows.push(self.secret_field(
                "Username",
                self.plain_input(&self.vault_ui.username_in),
                None,
            ));
        }
        // The value: hidden, with Show, which asks the system first; shown, in mono,
        // changed where it is, with Copy and Hide.
        let shown = self.model.vault.shown.get(&k.name).cloned();
        let checking = self.model.vault.checking.as_deref() == Some(k.name.as_str());
        let value_side =
            match &shown {
                Some(v) => {
                    let (copied, hidden) = (v.clone(), k.name.clone());
                    div()
                        .flex()
                        .gap(px(space::XS + 2.0))
                        .child(self.small_button("secret-copy", "Copy", false).on_click(
                            cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            }),
                        ))
                        .child(self.small_button("secret-hide", "Hide", false).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.model.vault.shown.remove(&hidden);
                                this.vault_ui
                                    .value_in
                                    .update(cx, |s, cx| s.set_value("", window, cx));
                                cx.notify();
                            }),
                        ))
                        .into_any_element()
                }
                None => {
                    let name = k.name.clone();
                    self.small_button(
                        "secret-show",
                        if checking { "Checking…" } else { "Show" },
                        false,
                    )
                    .child(
                        div()
                            .text_color(p.ink_2)
                            .child(Icon::new(Ico::Lock).xsmall()),
                    )
                    .flex_row_reverse()
                    .gap(px(space::XS + 2.0))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_secret(name.clone(), window, cx)
                    }))
                    .into_any_element()
                }
            };
        let value = match &shown {
            Some(_) => div()
                .font_family(crate::prefs::mono_font())
                .child(self.plain_input(&self.vault_ui.value_in))
                .into_any_element(),
            None if !k.set => div()
                .text_color(p.ink_3)
                .child("No value yet")
                .into_any_element(),
            None => div()
                .text_color(p.ink_2)
                .child("••••••••••••")
                .into_any_element(),
        };
        rows.push(self.secret_field("Value", value, Some(value_side)));
        // Sites: a chip each, taken off with its ×, and + Site.
        if k.kind == "password" || !k.sites.is_empty() {
            let mut chips = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(space::XS + 2.0));
            for site in &k.sites {
                let (name, site) = (k.name.clone(), site.clone());
                chips = chips.child(
                    div()
                        .h(px(24.0))
                        .pl(px(space::S))
                        .pr(px(space::XS + 2.0))
                        .flex()
                        .items_center()
                        .gap(px(space::XS + 1.0))
                        .rounded(px(radius::CHIP))
                        .border_1()
                        .border_color(p.line_strong)
                        .text_size(px(size::CAPTION))
                        .child(vault::site_words(&site))
                        .child(
                            div()
                                .id(SharedString::from(format!("site-off-{site}")))
                                .role(Role::Button)
                                .aria_label("Take the site off")
                                .text_color(p.ink_3)
                                .cursor_pointer()
                                .soft_ink(p.ink_3, p.ink)
                                .child(Icon::new(Ico::X).xsmall())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(f) = this.model.remove_secret_site(&name, &site) {
                                        this.send(f);
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
            if self.vault_ui.adding_site {
                chips = chips.child(
                    div()
                        .w(px(160.0))
                        .child(Input::new(&self.vault_ui.site_in).small()),
                );
            } else {
                chips = chips.child(
                    div()
                        .id("site-add")
                        .role(Role::Button)
                        .aria_label("Add a site")
                        .h(px(24.0))
                        .px(px(space::S))
                        .flex()
                        .items_center()
                        .gap(px(space::XS + 1.0))
                        .rounded(px(radius::CHIP))
                        .border_1()
                        .border_color(p.line_strong)
                        .text_size(px(size::CAPTION))
                        .text_color(p.ink_3)
                        .cursor_pointer()
                        .soft_hover(transparent_black(), p.hover, None)
                        .child(Icon::new(Ico::Plus).xsmall())
                        .child("Site")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.vault_ui.adding_site = true;
                            this.vault_ui.site_in.update(cx, |s, cx| {
                                s.set_value("", window, cx);
                                s.focus(window, cx);
                            });
                            cx.notify();
                        })),
                );
            }
            rows.push(self.secret_field("Sites", chips, None));
        }
        rows.push(self.secret_field("Note", self.plain_input(&self.vault_ui.note_in), None));
        // Where agents may use it: a use a row, drawn as Spools' Agents list draws an
        // agent, with where under its name and Take off.
        let mut uses = div().flex().flex_col().pb(px(space::XS));
        uses = uses.child(
            div()
                .px(px(space::L - 2.0))
                .pt(px(space::S + 2.0))
                .pb(px(space::XS + 2.0))
                .text_size(px(size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink_3)
                .child("Agents may use it"),
        );
        if k.uses.is_empty() {
            uses = uses.child(
                div()
                    .px(px(space::L - 2.0))
                    .pb(px(space::S))
                    .text_size(px(size::SMALL))
                    .text_color(p.ink_3)
                    .child("Nowhere yet. An agent asks you the first time."),
            );
        } else {
            let mut list = self.switch_box();
            for (n, u) in k.uses.iter().enumerate() {
                let agent = self.model.agent(&u.agent).cloned();
                let who = if u.agent.is_empty() {
                    "Every agent".to_string()
                } else if u.agent_name.is_empty() {
                    self.who(&u.agent)
                } else {
                    u.agent_name.clone()
                };
                let name = k.name.clone();
                list = list.child(
                    self.agent_list_row(format!("secret-use-{n}"), agent.as_ref(), n == 0)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(size::SMALL))
                                        .text_color(p.ink)
                                        .child(who),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(size::CAPTION))
                                        .text_color(p.ink_3)
                                        .child(u.words.clone()),
                                ),
                        )
                        .child(
                            self.small_button(format!("use-off-{n}"), "Take off", false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(f) = this.model.take_secret_use_off(&name, n) {
                                        this.send(f);
                                    }
                                    cx.notify();
                                })),
                        ),
                );
            }
            uses = uses.child(div().px(px(space::M)).child(list));
        }
        rows.push(uses.into_any_element());
        let name = k.name.clone();
        rows.push(
            div()
                .flex()
                .justify_end()
                .px(px(space::L - 2.0))
                .py(px(space::M - 2.0))
                .child(
                    self.small_button("delete-secret", "Delete", false)
                        .text_color(p.bad)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let f = this.model.delete_secret(&name);
                            this.send(f);
                            this.model.vault.open = None;
                            this.vault_ui.filled = None;
                            cx.notify();
                        })),
                )
                .into_any_element(),
        );
        self.secret_box(rows)
    }

    /// The picked secret's box: its rows with a line between each.
    fn secret_box(&self, rows: Vec<AnyElement>) -> Div {
        let p = self.p;
        let mut boxed = div()
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line)
            .bg(self.card_fill());
        for (i, row) in rows.into_iter().enumerate() {
            boxed = boxed.child(
                div()
                    .when(i > 0, |d| d.border_t_1().border_color(p.line))
                    .child(row),
            );
        }
        boxed
    }

    /// A new secret: the same fields as one picked, each a box, and Save.
    fn new_secret_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let boxed = |s: &Entity<InputState>| Input::new(s).small().into_any_element();
        let mut kinds = div().flex().flex_wrap().gap(px(space::XS));
        for (id, words) in KINDS {
            let on = self.vault_ui.new_kind == id;
            kinds = kinds.child(
                div()
                    .id(SharedString::from(format!("new-kind-{id}")))
                    .role(Role::RadioButton)
                    .aria_label(words.to_string())
                    .h(px(26.0))
                    .px(px(space::S + 2.0))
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
                    .when(!on, |d| {
                        d.text_color(p.ink_2)
                            .soft_hover(transparent_black(), p.hover, None)
                    })
                    .child(words.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.vault_ui.new_kind = id.to_string();
                        cx.notify();
                    })),
            );
        }
        let rows =
            vec![
                self.secret_field("Name", boxed(&self.vault_ui.new_name_in), None),
                self.secret_field("Kind", kinds, None),
                self.secret_field("Username", boxed(&self.vault_ui.new_username_in), None),
                self.secret_field(
                    "Value",
                    Input::new(&self.vault_ui.new_value_in)
                        .small()
                        .mask_toggle(),
                    None,
                ),
                self.secret_field("Sites", boxed(&self.vault_ui.new_site_in), None),
                self.secret_field("Note", boxed(&self.vault_ui.new_note_in), None),
                div()
                    .flex()
                    .justify_end()
                    .gap(px(space::S))
                    .px(px(space::L - 2.0))
                    .py(px(space::M - 2.0))
                    .child(
                        self.small_button("cancel-secret", "Cancel", false)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.vault.open = None;
                                cx.notify();
                            })),
                    )
                    .child(self.small_button("save-secret", "Save", true).on_click(
                        cx.listener(|this, _, window, cx| this.save_new_secret(window, cx)),
                    ))
                    .into_any_element(),
            ];
        self.secret_box(rows)
    }

    /// Save, on a new secret: kept as its form has it, and its form emptied.
    fn save_new_secret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let read = |s: &Entity<InputState>, cx: &App| s.read(cx).value().to_string();
        let sites = read(&self.vault_ui.new_site_in, cx)
            .split([',', ' '])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        let form = Form {
            name: read(&self.vault_ui.new_name_in, cx),
            kind: self.vault_ui.new_kind.clone(),
            username: read(&self.vault_ui.new_username_in, cx),
            value: read(&self.vault_ui.new_value_in, cx),
            sites,
            note: read(&self.vault_ui.new_note_in, cx),
        };
        let Some(f) = self.model.new_secret(&form) else {
            cx.notify();
            return;
        };
        self.send(f);
        for s in [
            &self.vault_ui.new_name_in,
            &self.vault_ui.new_username_in,
            &self.vault_ui.new_value_in,
            &self.vault_ui.new_site_in,
            &self.vault_ui.new_note_in,
        ] {
            s.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.vault_ui.new_kind = "key".into();
        self.vault_ui.filled = None;
        cx.notify();
    }

    /// Save, with the kind and place the card shows, or Not now, on an ask card.
    pub(super) fn answer_asked_secret(
        &mut self,
        call: &str,
        save: Option<(String, Option<usize>)>,
        cx: &mut Context<Self>,
    ) {
        let frame = match save {
            Some((kind, place)) => {
                let read = |k: String| {
                    self.card_secrets
                        .get(&k)
                        .map(|i| i.read(cx).value().to_string())
                        .unwrap_or_default()
                };
                let name = read(format!("{call}/name"));
                let value = read(format!("{call}/value"));
                self.model
                    .save_asked_secret(call, &name, &kind, &value, place)
            }
            None => Some(self.model.not_now_asked_secret(call)),
        };
        if let Some(f) = frame {
            self.send(f);
        }
        self.rows_dirty = true;
        cx.notify();
    }

    /// A kind or a place picked on an ask card, which showed `had` until then.
    pub(super) fn pick_on_ask(
        &mut self,
        call: &str,
        had: (String, Option<usize>),
        kind: Option<&str>,
        place: Option<Option<usize>>,
        cx: &mut Context<Self>,
    ) {
        self.model.pick_on_ask(call, had, kind, place);
        self.rows_dirty = true;
        cx.notify();
    }

    /// The ask card's kind menu, opened or closed.
    pub(super) fn toggle_ask_menu(&mut self, call: &str, cx: &mut Context<Self>) {
        self.model.toggle_ask_menu(call);
        self.rows_dirty = true;
        cx.notify();
    }
}

/// The ask card for `card`, as the chat draws it: a key on the agent's colour, what's
/// asked for, the agent and why; Name and Kind side by side, the Value masked with an
/// eye, where the agent may use it (the places it offered and Ask each time); Save and
/// Not now. Answered, it's one quiet line.
#[allow(clippy::too_many_arguments)]
pub(super) fn ask_card(
    p: Palette,
    card: &model::Card,
    key: &str,
    tint: Hsla,
    scale: f32,
    secrets: &HashMap<String, Entity<InputState>>,
    this: WeakEntity<Loom>,
) -> Div {
    let model::CardBody::SecretNew(a) = &card.body else {
        return div();
    };
    let menu_open = a.menu;
    let done = |icon: Ico, how: &str, what: String| {
        div().child(card_done(p, done_lead(p, None, icon), how, &what, scale))
    };
    match a.state.as_str() {
        "saved" if a.used.is_empty() => return done(Ico::Check, "Saved", a.saved.clone()),
        "saved" => {
            return done(
                Ico::Check,
                "Saved",
                format!("{}, {}", a.saved, a.used.to_lowercase()),
            )
        }
        "declined" => return done(Ico::X, "Not now", card.title.clone()),
        "closed" => return done(Ico::X, "Not answered", card.title.clone()),
        _ => {}
    }
    let (kind, place) = (a.kind.clone(), a.place);
    let had = (kind.clone(), place);
    let small = px(size::SMALL * scale);
    let label = |text: &str| {
        div()
            .mb(px(3.0))
            .text_color(p.ink_3)
            .child(text.to_string())
    };
    let name_box = secrets
        .get(&format!("{}/name", a.call))
        .map(|i| Input::new(i).into_any_element());
    let value_box = secrets
        .get(&format!("{}/value", a.call))
        .map(|i| Input::new(i).mask_toggle().into_any_element());
    // Kind, a box that opens its menu of the four.
    let kind_box = {
        let toggle = this.clone();
        let call = a.call.clone();
        let mut menu = div()
            .flex()
            .flex_col()
            .p(px(space::XS))
            .min_w(px(160.0))
            .rounded(px(radius::CARD))
            .border_1()
            .border_color(p.line_strong)
            .bg(p.raised)
            .shadow(card_shadow(p));
        for (id, words) in KINDS {
            let pick = this.clone();
            let call = a.call.clone();
            let had = had.clone();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("ask-kind-{key}-{id}")))
                    .role(Role::MenuItem)
                    .aria_label(words.to_string())
                    .px(px(space::M))
                    .py(px(space::S))
                    .rounded(px(radius::ROW))
                    .cursor_pointer()
                    .text_size(px(size::SMALL))
                    .text_color(p.ink)
                    .soft_hover(transparent_black(), p.hover, None)
                    .child(words.to_string())
                    .on_click(move |_, _, cx| {
                        let _ = pick.update(cx, |loom, cx| {
                            loom.pick_on_ask(&call, had.clone(), Some(id), None, cx)
                        });
                    }),
            );
        }
        div()
            .relative()
            .child(
                div()
                    .id(SharedString::from(format!("ask-kind-{key}")))
                    .role(Role::Button)
                    .aria_label("Kind")
                    .h(px(ASK_BOX_H))
                    .px(px(space::M - 2.0))
                    .flex()
                    .items_center()
                    .gap(px(space::S))
                    .rounded(px(radius::INPUT))
                    .border_1()
                    .border_color(p.line_strong)
                    .bg(p.bg)
                    .cursor_pointer()
                    .child(div().flex_1().child(vault::kind_words(&kind)))
                    .child(
                        div()
                            .text_color(p.ink_3)
                            .child(Icon::new(Ico::ChevronDown).xsmall()),
                    )
                    .on_click(move |_, _, cx| {
                        let _ = toggle.update(cx, |loom, cx| loom.toggle_ask_menu(&call, cx));
                    }),
            )
            .when(menu_open, |d| {
                d.child(
                    deferred(
                        anchored()
                            .anchor(Anchor::TopLeft)
                            .snap_to_window_with_margin(px(space::S))
                            .child(div().occlude().mt(px(34.0)).child(menu)),
                    )
                    .with_priority(1),
                )
            })
    };
    // Where it may use it: each offer, and Ask each time, as one segmented control.
    let who = if a.agent_name.is_empty() {
        "The agent".to_string()
    } else {
        a.agent_name.clone()
    };
    let mut seg = div()
        .flex()
        .flex_wrap()
        .gap(px(2.0))
        .p(px(2.0))
        .rounded(px(radius::BUTTON))
        .bg(card_inset(p));
    let choices: Vec<(String, Option<usize>)> = a
        .offers
        .iter()
        .enumerate()
        .map(|(k, o)| (o.clone(), Some(k)))
        .chain(std::iter::once(("Ask each time".to_string(), None)))
        .collect();
    for (n, (words, at)) in choices.into_iter().enumerate() {
        let on = place == at;
        let pick = this.clone();
        let call = a.call.clone();
        let had = had.clone();
        seg = seg.child(
            div()
                .id(SharedString::from(format!("ask-use-{key}-{n}")))
                .role(Role::RadioButton)
                .aria_label(words.clone())
                .h(px(24.0))
                .px(px(space::S + 1.0))
                .flex()
                .items_center()
                .rounded(px(radius::ROW))
                .cursor_pointer()
                .text_size(px(size::CAPTION * scale))
                .when(on, |d| {
                    d.bg(p.bg)
                        .text_color(p.ink)
                        .font_weight(FontWeight::MEDIUM)
                        .border_1()
                        .border_color(p.line)
                })
                .when(!on, |d| d.text_color(p.ink_2))
                .child(words)
                .on_click(move |_, _, cx| {
                    let _ = pick.update(cx, |loom, cx| {
                        loom.pick_on_ask(&call, had.clone(), None, Some(at), cx)
                    });
                }),
        );
    }
    let body = div()
        .flex()
        .flex_col()
        .gap(px(space::S + 1.0))
        .text_size(small)
        .child(
            div()
                .flex()
                .gap(px(space::S))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(label("Name"))
                        .children(name_box),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(label("Kind"))
                        .child(kind_box),
                ),
        )
        .child(div().child(label("Value")).children(value_box))
        .child(
            div()
                .child(label(&format!("{who} may use it")))
                .child(div().flex().child(seg)),
        );
    let sub = if a.why.is_empty() {
        who.clone()
    } else {
        format!("{who} · {}", a.why)
    };
    let mut frame = CardFrame::new()
        .lead(card_icon(p, Ico::Key, tint))
        .title(card.title.clone())
        .sub_words(sub)
        .mark(card_mark(key, true, tint))
        .waits(tint)
        .row(body);
    if !a.error.is_empty() {
        frame = frame.row(
            div()
                .text_size(small)
                .text_color(p.bad)
                .child(a.error.clone()),
        );
    }
    let answer = |label: &str, save: bool| {
        let this = this.clone();
        let call = a.call.clone();
        let picked = save.then(|| had.clone());
        card_button(p, format!("ask-{save}-{key}"), label, save).on_click(move |_, _, cx| {
            let _ = this.update(cx, |loom, cx| {
                loom.answer_asked_secret(&call, picked.clone(), cx)
            });
        })
    };
    frame = frame
        .action(answer(if a.sending { "Saving…" } else { "Save" }, true))
        .action(answer("Not now", false));
    div().max_w(px(CARD_MOST)).child(frame.draw(p, scale))
}

/// A secret's first use in a place, as the chat asks it: a terminal for a command, a
/// globe for a call or a site, the question, the agent and that it's the first time,
/// the call as it would go with the secret marked in it, and how the value goes in.
/// Allow is a split button, its menu holding Allow once and Allow every agent; then
/// Deny. Answered here, it's one quiet line.
#[allow(clippy::too_many_arguments)]
pub(super) fn first_use_card(
    p: Palette,
    a: &Approval,
    u: &FirstUse,
    agent: &str,
    tint: Hsla,
    open: &HashSet<String>,
    scale: f32,
    this: WeakEntity<Loom>,
) -> Div {
    let place = div().max_w(px(CARD_MOST));
    if let Some((allow, kept)) = a.answered {
        let (icon, how) = match (allow, kept) {
            (false, _) => (Ico::X, "Denied"),
            (true, true) => (Ico::Check, "Allowed"),
            (true, false) => (Ico::Check, "Allowed once"),
        };
        return place.child(card_done(p, done_lead(p, None, icon), how, &a.title, scale));
    }
    let icon = if u.how == "env" {
        Ico::Terminal
    } else {
        Ico::Globe
    };
    // The call as one text, wrapping as words do, with each secret's name marked.
    let mut text = String::new();
    let mut marks = Vec::new();
    for (run, marked) in u.runs() {
        if marked {
            marks.push(text.len()..text.len() + run.len());
        }
        text.push_str(&run);
    }
    let mark = HighlightStyle {
        color: Some(tint),
        font_weight: Some(FontWeight::MEDIUM),
        ..Default::default()
    };
    let code = div()
        .w_full()
        .px(px(space::M))
        .py(px(space::S))
        .rounded(px(radius::INPUT))
        .border_1()
        .border_color(p.line)
        .bg(p.bg)
        .font_family(crate::prefs::mono_font())
        .text_size(px(size::CAPTION * scale))
        .line_height(relative(1.5))
        .text_color(p.ink_2)
        .child(StyledText::new(text).with_highlights(marks.into_iter().map(|r| (r, mark))));
    let call = a.call.clone();
    let answer = |once: bool, every: bool| {
        let this = this.clone();
        let call = call.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |loom, cx| loom.allow_secret_use(&call, once, every, cx));
        }
    };
    let menu_key = format!("always/{}", a.call);
    let menu_open = open.contains(&menu_key);
    let item = |id: &str, label: &str, click: Click| {
        let close = this.clone();
        let key = menu_key.clone();
        div()
            .id(SharedString::from(format!("{id}-{}", a.call)))
            .role(Role::MenuItem)
            .aria_label(label.to_string())
            .px(px(space::M))
            .py(px(space::S))
            .rounded(px(radius::ROW))
            .cursor_pointer()
            .text_size(px(size::SMALL))
            .text_color(p.ink)
            .soft_hover(transparent_black(), p.hover, None)
            .child(label.to_string())
            .on_click(move |e, w, cx| {
                let _ = close.update(cx, |loom, cx| loom.toggle_thought(key.clone(), cx));
                click(e, w, cx);
            })
    };
    let caret = {
        let toggle = this.clone();
        let key = menu_key.clone();
        div()
            .id(SharedString::from(format!("allow-more-{}", a.call)))
            .role(Role::Button)
            .aria_label("More ways to allow")
            .ml(px(1.0))
            .w(px(control::BUTTON_SMALL - 4.0))
            .h(px(control::BUTTON_SMALL))
            .flex()
            .items_center()
            .justify_center()
            .rounded_r(px(radius::BUTTON))
            .text_color(p.button_ink)
            .cursor_pointer()
            .soft_hover(p.button, motion::mix(p.button, p.bg, 0.18), None)
            .child(Icon::new(Ico::ChevronDown).xsmall())
            .on_click(move |_, _, cx| {
                let _ = toggle.update(cx, |loom, cx| loom.toggle_thought(key.clone(), cx));
            })
    };
    let menu = menu_open.then(|| {
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .snap_to_window_with_margin(px(space::S))
                .child(
                    div()
                        .occlude()
                        .mt(px(space::XS))
                        .p(px(space::XS))
                        .min_w(px(180.0))
                        .rounded(px(radius::CARD))
                        .border_1()
                        .border_color(p.line_strong)
                        .bg(p.raised)
                        .shadow(card_shadow(p))
                        .child(item(
                            "allow-once",
                            "Allow once",
                            Box::new(answer(true, false)),
                        ))
                        .child(item(
                            "allow-every",
                            "Allow every agent",
                            Box::new(answer(false, true)),
                        )),
                ),
        )
    });
    let split = div()
        .flex()
        .items_center()
        .child(
            card_button(p, format!("allow-{}", a.call), "Allow", true)
                .rounded_r(px(0.0))
                .on_click(answer(false, false)),
        )
        .child(
            div()
                .relative()
                .child(caret)
                .children(menu.map(|m| div().absolute().top_full().left_0().child(m))),
        );
    let deny = {
        let this = this.clone();
        let call = a.call.clone();
        card_button(p, format!("deny-{}", a.call), "Deny", false).on_click(move |_, _, cx| {
            let _ = this.update(cx, |loom, cx| loom.answer(call.clone(), false, false, cx));
        })
    };
    let who = if agent.is_empty() { "The agent" } else { agent };
    let card = CardFrame::new()
        .lead(card_icon(p, icon, tint))
        .title(a.title.clone())
        .sub_words(format!("{who} · first time here"))
        .mark(card_mark(&a.call, true, tint))
        .waits(tint)
        .row(code)
        .row(
            div()
                .text_size(px(size::CAPTION * scale))
                .text_color(p.ink_3)
                .child(u.note(who)),
        )
        .action(split)
        .action(deny);
    place.child(card.draw(p, scale))
}

impl Loom {
    /// Allow, Allow once or Allow every agent on a secret's first use.
    pub(super) fn allow_secret_use(
        &mut self,
        call: &str,
        once: bool,
        every: bool,
        cx: &mut Context<Self>,
    ) {
        let f = self.model.allow_secret_use(call, once, every);
        self.send(f);
        self.rows_dirty = true;
        cx.notify();
    }
}

impl Loom {
    /// The edit page's Secrets, under Knows (LOO-702): the person's secrets the agent
    /// may use without asking, each its kind's icon, its name and where under it, with
    /// Take off on one a place of its own lets it; and Add, a menu of the others, the
    /// one picked its to use anywhere. None until its summary comes, for a secluded
    /// agent, and when the person keeps no secrets.
    pub(super) fn knows_secrets(&self, cx: &mut Context<Self>) -> Option<Div> {
        let summary = self.model.summary.as_ref()?;
        if summary.secrets.is_empty() && summary.others.is_empty() {
            return None;
        }
        let p = self.p;
        let mut list = div().flex().flex_col();
        for (k, s) in summary.secrets.iter().enumerate() {
            let take = s.own.then(|| {
                let name = s.name.clone();
                self.small_button(format!("knows-secret-{k}-off"), "Take off", false)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(f) = this.model.give_secret(&name, false) {
                            this.send(f);
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            });
            list = list.child(self.row(
                Some(self.tile(kind_icon(&s.kind))),
                s.name.clone(),
                Some(s.line.clone()),
                take,
            ));
        }
        let add = (!summary.others.is_empty()).then(|| {
            let menu = self.secret_menu.then(|| {
                let mut items = div()
                    .id("knows-secret-menu")
                    .max_h(px(300.0))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col();
                for (k, o) in summary.others.iter().enumerate() {
                    let name = o.name.clone();
                    items = items.child(
                        self.menu_item(
                            format!("knows-secret-add-{k}"),
                            kind_icon(&o.kind),
                            &o.name,
                            false,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.secret_menu = false;
                            if let Some(f) = this.model.give_secret(&name, true) {
                                this.send(f);
                            }
                            cx.notify();
                        })),
                    );
                }
                menu_card(p, 240.0)
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.secret_menu = false;
                        cx.notify();
                    }))
                    .child(items)
            });
            div().flex().child(
                self.small_button("knows-secret-add", "Add", false)
                    .relative()
                    .when(self.secret_menu, |d| d.bg(p.hover))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.secret_menu = !this.secret_menu;
                        cx.notify();
                    }))
                    .when_some(menu, |d, menu| {
                        d.child(
                            div().absolute().bottom_0().left_0().child(deferred(
                                anchored()
                                    .anchor(Anchor::TopLeft)
                                    .snap_to_window_with_margin(px(space::S))
                                    .child(div().pt(px(space::XS)).child(menu)),
                            )),
                        )
                    }),
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(space::S))
                .child(list)
                .children(add),
        )
    }
}
