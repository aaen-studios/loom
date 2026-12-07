//! An agent's files beside the chat (docs/chat.md, "An agent's files"): its folder, the
//! shared folder and the files sent in its chats, as one tree whose sections and folders
//! open in place. A file opens with a click, in the viewer for a picture and in its
//! program for anything else; its Attach puts it on the next message, and its Save saves
//! it where the person picks. What the tree holds is the model's (`model/agent_files.rs`).

use super::*;
use crate::model::agent_files::{self, Entry, Preview, Shown, TreeRow, SENT_KEY};

/// How far a level of the tree sits in from the one above it.
const INDENT: f32 = 22.0;
/// A row's height.
const ROW: f32 = 34.0;

impl Loom {
    /// Opens the selected agent's files beside the chat.
    pub(super) fn open_files(&mut self, cx: &mut Context<Self>) {
        let Some(agent) = self.model.selected.clone() else {
            return;
        };
        for f in self.model.open_agent_files(&agent) {
            self.send(f);
        }
        self.show_side(Screen::Files, cx);
    }

    fn toggle_files(&mut self, key: &str, cx: &mut Context<Self>) {
        for f in self.model.toggle_files(key) {
            self.send(f);
        }
        cx.notify();
    }

    /// Asks where to save `name`, then saves it there: a file of the agent's by its path,
    /// or one of the person's already.
    fn save_from_tree(&mut self, name: String, from: Saved, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_new_path(&downloads(), Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = picked.await {
                let to = path.display().to_string();
                let _ = this.update(cx, |loom, cx| {
                    let frame = match &from {
                        Saved::Agent(path) => Some(loom.model.save_agent_file(path, to)),
                        Saved::Kept(f) => loom.model.save_kept_file(f, to),
                    };
                    if let Some(f) = frame {
                        loom.send(f);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Previews a file from the chat beside it, in its agent's Files: one already the
    /// person's.
    pub(super) fn preview_file(&mut self, f: &model::FileRef, cx: &mut Context<Self>) {
        let Some(agent) = self.model.selected.clone() else {
            return;
        };
        for frame in self.model.open_agent_files(&agent) {
            self.send(frame);
        }
        if let Some(frame) = self.model.preview_kept(f) {
            self.send(frame);
        }
        self.show_side(Screen::Files, cx);
    }

    /// Opens a file from the chat: beside it where loom draws its kind, or else in its
    /// program, as before.
    pub(super) fn open_chat_file(&mut self, f: &model::FileRef, cx: &mut Context<Self>) {
        if agent_files::shown(&f.name, &f.mime) == Shown::Not {
            self.open_file(f, cx);
        } else {
            self.preview_file(f, cx);
        }
    }

    /// Opens a file a reply names, from its agent's folder or the shared one: beside the
    /// chat where loom draws its kind, or else in its program, as before.
    pub(super) fn open_named(
        &mut self,
        agent: &str,
        path: &str,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        if agent_files::shown(name, "") == Shown::Not {
            self.open_mention(&model::Mention {
                agent: agent.to_string(),
                path: path.to_string(),
                name: name.to_string(),
                size: 0,
                thumb: None,
            });
            return;
        }
        for frame in self.model.open_agent_files(agent) {
            self.send(frame);
        }
        let frame = self.model.preview_agent_file(path, name);
        self.send(frame);
        self.show_side(Screen::Files, cx);
    }

    /// Opens a `loom:file/` link in the words, as `open_named`.
    pub(super) fn open_file_link(&mut self, link: &str, cx: &mut Context<Self>) {
        if let Some((agent, path, name)) = agent_files::file_link(link) {
            self.open_named(&agent, &path, &name, cx);
        }
    }

    /// The tree: the agent's folder, Shared (for an agent that isn't secluded) and Sent in
    /// chats, each a section that opens in place. A file previewed takes its place.
    pub(super) fn files_panel(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        if let Some(preview) = self.model.agent_files.preview.clone() {
            return self.preview_panel(preview, width, cx);
        }
        // Each row the same height, so the list builds only those on screen, from rows
        // the model makes again only once something opens, shuts or comes in.
        let rows = self.model.tree_rows();
        let this = cx.entity().downgrade();
        let drawn = rows.clone();
        let list = uniform_list("files-rows", rows.len(), move |range, _, cx| {
            range
                .filter_map(|i| {
                    let row = drawn.get(i)?.clone();
                    this.update(cx, |loom, cx| loom.tree_row(row, cx)).ok()
                })
                .collect::<Vec<_>>()
        })
        .size_full()
        .pt(px(space::S))
        .px(px(space::L))
        .pb(px(space::XXL));
        div().size_full().child(list)
    }

    /// One row of the tree.
    fn tree_row(&mut self, row: TreeRow, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p;
        match row {
            TreeRow::Section { key, .. } => {
                let tree = &self.model.agent_files;
                let (label, meta) = if key.is_empty() {
                    let name = self
                        .model
                        .agent(&tree.agent)
                        .map_or_else(String::new, |a| a.name.clone());
                    // With what its settings count in it.
                    let counted = self
                        .model
                        .summary
                        .as_ref()
                        .filter(|_| self.model.editing.as_deref() == Some(tree.agent.as_str()))
                        .map(|s| {
                            format!(
                                "{} files · {}",
                                s.files,
                                model::size_of(s.bytes.max(0) as u64)
                            )
                        });
                    (format!("{name}'s folder"), counted.unwrap_or_default())
                } else if key == SENT_KEY {
                    let n = tree
                        .sent
                        .as_ref()
                        .map_or_else(String::new, |s| items(s.len(), false));
                    ("Sent in chats".to_string(), n)
                } else {
                    let n = tree
                        .listed
                        .get(&key)
                        .map_or_else(String::new, |l| items(l.entries.len(), l.more));
                    ("Shared".to_string(), n)
                };
                self.files_section(&key, label, meta, cx)
            }
            TreeRow::Folder { entry, depth, open } => {
                let tint = self
                    .model
                    .agent(&self.model.agent_files.agent)
                    .map_or(p.ink_3, |a| thread::color(&a.color, p.dark));
                self.folder_row(&entry, depth, open, tint, cx)
            }
            TreeRow::File { entry, depth } => self.file_row(&entry, depth, cx),
            TreeRow::Sent { file, nth } => self.sent_row(nth, &file, cx),
            TreeRow::Quiet { depth, words } => quiet_row(p, depth, &words),
        }
    }

    /// A file in the tree's place: a bar with ‹ Files back, its name, and Attach, Save
    /// as…, Show in folder (where the instance is on this computer) and Open; under it,
    /// the file as loom draws it.
    fn preview_panel(&mut self, pv: Preview, width: f32, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let here = self.model.preview_here();
        let tool = |id: &'static str, icon: Ico, words: &'static str| {
            div()
                .id(id)
                .tooltip(tip(words))
                .size(px(control::ICON_SMALL))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .text_color(p.ink_2)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.hover, Some((p.ink_2, p.ink)))
                .child(Icon::new(icon).small())
        };
        let mut bar = div()
            .h(px(40.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(space::S))
            .pl(px(space::L))
            .pr(px(space::M))
            .border_b_1()
            .border_color(p.line)
            .text_size(px(size::SMALL))
            .child(
                div()
                    .id("preview-back")
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .cursor_pointer()
                    .soft_ink(p.ink_3, p.ink)
                    .child(Icon::new(IconName::ChevronLeft).xsmall())
                    .child("Files")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.close_preview();
                        cx.notify();
                    })),
            )
            .child(div().flex_none().text_color(p.line_strong).child("/"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(pv.name.clone()),
            );
        // Attach and Save as…, by its path for one of the agent's, or as it's kept.
        let from = match (&pv.agent_path, &pv.file) {
            (Some(path), _) => Some(Saved::Agent(path.clone())),
            (None, Some(f)) => Some(Saved::Kept(f.clone())),
            _ => None,
        };
        if let Some(from) = from {
            let (attach, save, name) = (from.clone(), from, pv.name.clone());
            bar = bar
                .child(
                    tool("preview-attach", Ico::Paperclip, "Attach to the message").on_click(
                        cx.listener(move |this, _, _, cx| {
                            match &attach {
                                Saved::Agent(path) => {
                                    let f = this.model.attach_agent_file(path);
                                    this.send(f);
                                }
                                Saved::Kept(f) => {
                                    this.model.attach_sent(f);
                                }
                            }
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    tool("preview-save", Ico::Download, "Save as…").on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.save_from_tree(name.clone(), save.clone(), cx);
                        },
                    )),
                );
        }
        // Show in folder, where the instance is this computer's and the file is there.
        let real = pv
            .real
            .clone()
            .filter(|r| local_mode() && std::path::Path::new(r).exists());
        if let Some(real) = real {
            bar = bar.child(
                tool("preview-show", Ico::FolderOpen, "Show in folder")
                    .on_click(move |_, _, cx| cx.reveal_path(std::path::Path::new(&real))),
            );
        }
        if let Some(f) = pv.file.clone() {
            bar = bar.child(
                tool("preview-open", Ico::ExternalLink, "Open").on_click(cx.listener(
                    move |this, _, _, cx| {
                        if let Some(frame) = this.model.open_file(&f) {
                            this.send(frame);
                        }
                        cx.notify();
                    },
                )),
            );
        }
        let room = (width - 2.0 * space::XL).max(120.0);
        let body = preview_body(p, &pv, here, self.prefs.text_scale(), room);
        div().size_full().flex().flex_col().child(bar).child(
            div()
                .id("preview-page")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(space::XL))
                .py(px(space::L))
                .child(body),
        )
    }

    /// A section's row: its chevron, its name and what it holds.
    fn files_section(
        &self,
        key: &str,
        label: String,
        meta: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let open = self.model.agent_files.open.contains(key);
        let k = key.to_string();
        div()
            .id(SharedString::from(format!("files-section-{key}")))
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(space::S))
            .px(px(space::S))
            .rounded(px(radius::ROW))
            .text_size(px(size::SMALL))
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .xsmall()
                .text_color(p.ink_3),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .child(meta),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_files(&k, cx)))
            .into_any_element()
    }

    fn folder_row(
        &self,
        e: &Entry,
        depth: usize,
        open: bool,
        tint: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p;
        let key = e.path.clone();
        div()
            .id(SharedString::from(format!("files-folder-{}", e.path)))
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(space::S))
            .pl(px(space::S + depth as f32 * INDENT))
            .pr(px(space::S))
            .rounded(px(radius::ROW))
            .text_size(px(size::SMALL))
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .xsmall()
                .text_color(p.ink_3),
            )
            .child(
                Icon::new(if open { Ico::FolderOpen } else { Ico::Folder })
                    .small()
                    .text_color(tint),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.ink)
                    .child(e.name.clone()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_files(&key, cx)))
            .into_any_element()
    }

    /// A file of the agent's: a click opens it, and on hover Attach and Save take the
    /// place of its size.
    fn file_row(&self, e: &Entry, depth: usize, cx: &mut Context<Self>) -> AnyElement {
        let key = format!("files-file-{}", e.path);
        let (open, attach, save) = (e.path.clone(), e.path.clone(), e.path.clone());
        let (name, shown_name) = (e.name.clone(), e.name.clone());
        self.tree_file(
            key,
            depth,
            file_icon(&e.name, &e.mime),
            e.name.clone(),
            model::size_of(e.size.max(0) as u64),
            cx.listener(move |this, _, _, cx| {
                let f = this.model.preview_agent_file(&open, &shown_name);
                this.send(f);
                cx.notify();
            }),
            cx.listener(move |this, _, _, cx| {
                let f = this.model.attach_agent_file(&attach);
                this.send(f);
                cx.notify();
            }),
            cx.listener(move |this, _, _, cx| {
                this.save_from_tree(name.clone(), Saved::Agent(save.clone()), cx);
            }),
        )
    }

    /// A file sent or received in one of its chats, already the person's.
    fn sent_row(&self, k: usize, f: &model::FileRef, cx: &mut Context<Self>) -> AnyElement {
        let (open, attach, save) = (f.clone(), f.clone(), f.clone());
        self.tree_file(
            format!("files-sent-{k}"),
            1,
            file_icon(&f.name, &f.mime),
            f.name.clone(),
            model::size_of(f.size),
            cx.listener(move |this, _, _, cx| {
                if let Some(frame) = this.model.preview_kept(&open) {
                    this.send(frame);
                }
                cx.notify();
            }),
            cx.listener(move |this, _, _, cx| {
                this.model.attach_sent(&attach);
                cx.notify();
            }),
            cx.listener(move |this, _, _, cx| {
                this.save_from_tree(save.name.clone(), Saved::Kept(save.clone()), cx);
            }),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_file(
        &self,
        key: String,
        depth: usize,
        icon: Ico,
        name: String,
        size: String,
        on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_attach: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_save: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let p = self.p;
        let group = SharedString::from(key.clone());
        let tool = |id: String, icon: Ico, words: &'static str| {
            div()
                .id(SharedString::from(id))
                .tooltip(tip(words))
                .size(px(control::ICON_SMALL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(radius::ROW))
                .text_color(p.ink_2)
                .cursor_pointer()
                .soft_hover(transparent_black(), p.active, Some((p.ink_2, p.ink)))
                .child(Icon::new(icon).xsmall())
        };
        div()
            .id(group.clone())
            .group(group.clone())
            .relative()
            .w_full()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(space::S))
            // Past the chevron's place, as its folder's rows are.
            .pl(px(space::S + depth as f32 * INDENT + 14.0 + space::S))
            .pr(px(space::S))
            .rounded(px(radius::ROW))
            .text_size(px(size::SMALL))
            .cursor_pointer()
            .soft_hover(transparent_black(), p.hover, None)
            .on_click(on_open)
            .child(Icon::new(icon).small().text_color(p.ink_3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.ink)
                    .child(name),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(size::CAPTION))
                    .text_color(p.ink_3)
                    .group_hover(group.clone(), |s| s.opacity(0.0))
                    .child(size),
            )
            .child(
                div()
                    .absolute()
                    .right(px(space::XS))
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .opacity(0.0)
                    .group_hover(group, |s| s.opacity(1.0))
                    .child(
                        tool(
                            format!("{key}-attach"),
                            Ico::Paperclip,
                            "Attach to the message",
                        )
                        .on_click(move |e, w, cx| {
                            cx.stop_propagation();
                            on_attach(e, w, cx);
                        }),
                    )
                    .child(
                        tool(format!("{key}-save"), Ico::Download, "Save as…").on_click(
                            move |e, w, cx| {
                                cx.stop_propagation();
                                on_save(e, w, cx);
                            },
                        ),
                    ),
            )
            .into_any_element()
    }
}

/// The file as loom draws it: a picture, Markdown, code or text with the chat's drawing of
/// words and highlighting, or a table; or a quiet line while it comes, for a file it
/// doesn't draw, or why it can't be shown.
fn preview_body(
    p: Palette,
    pv: &Preview,
    here: Option<String>,
    scale: f32,
    room: f32,
) -> AnyElement {
    let quiet = |words: String| {
        div()
            .text_size(px(size::SMALL))
            .text_color(p.ink_3)
            .child(words)
            .into_any_element()
    };
    if let Some(why) = &pv.why {
        return quiet(why.clone());
    }
    let Some(f) = &pv.file else {
        return quiet("…".into());
    };
    let drawn = agent_files::shown(&f.name, &f.mime);
    if drawn == Shown::Not || f.size > agent_files::PREVIEW_MOST {
        return quiet(format!(
            "No preview for this file ({}). Open shows it in its program.",
            model::size_of(f.size)
        ));
    }
    let Some(path) = here else {
        return quiet("…".into());
    };
    if drawn == Shown::Picture {
        // Across the panel at most, its shape kept, and never past its own size.
        let (w, h) = f
            .shown_size()
            .or_else(|| picture_size(&path))
            .map_or((room, room * 0.75), |(w, h)| fit(w, h, room, 4.0 * room));
        return img(std::path::PathBuf::from(path))
            .w(px(w))
            .h(px(h))
            .object_fit(ObjectFit::Contain)
            .rounded(px(radius::ROW))
            .into_any_element();
    }
    let Some(made) = prepared(&path, drawn) else {
        return quiet(format!(
            "No preview for this file ({}). Open shows it in its program.",
            model::size_of(f.size)
        ));
    };
    let mut out = div().flex().flex_col().gap(px(space::S)).child(
        div()
            .text_size(px(size::REPLY * scale))
            .line_height(relative(line::REPLY))
            .text_color(p.ink)
            .child(KeptText::new(
                SharedString::from(format!("preview-{}", f.file)),
                made.md.clone(),
                |v| v.selectable(true),
            )),
    );
    if made.rows_cut > 0 {
        out = out.child(quiet(format!("And {} more rows", made.rows_cut)));
    }
    if made.clipped {
        out = out.child(quiet(format!(
            "The first {} of it. Open shows the rest.",
            model::size_of(TEXT_MOST as u64)
        )));
    }
    out.into_any_element()
}

/// The most of a file's words a preview draws, so a long one is drawn and highlighted
/// at once.
const TEXT_MOST: usize = 256 * 1024;

/// A file's words as the preview draws them, made once.
#[derive(Clone)]
struct Prepared {
    md: SharedString,
    rows_cut: usize,
    clipped: bool,
}

thread_local! {
    /// The file previewed last, by where it is, as Markdown, so a frame neither reads it
    /// nor makes it again.
    static PREPARED: RefCell<Option<(String, Prepared)>> = const { RefCell::new(None) };
}

/// The file at `path` as Markdown to draw as `drawn`: at most `TEXT_MOST` of its words, cut
/// at a line; or none for one that isn't UTF-8.
fn prepared(path: &str, drawn: Shown) -> Option<Prepared> {
    PREPARED.with(|r| {
        if let Some((at, made)) = r.borrow().as_ref() {
            if at == path {
                return Some(made.clone());
            }
        }
        let text = std::fs::read_to_string(path).ok()?;
        let clipped = text.len() > TEXT_MOST && !matches!(drawn, Shown::Table(_));
        let text = if clipped {
            let mut end = TEXT_MOST;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            let end = text[..end].rfind('\n').unwrap_or(end);
            &text[..end]
        } else {
            &text[..]
        };
        let (md, rows_cut) = match drawn {
            Shown::Markdown => (text.to_string(), 0),
            Shown::Code(lang) => (fenced(lang, text), 0),
            Shown::Table(sep) => agent_files::table_markdown(text, sep),
            _ => (fenced("", text), 0),
        };
        let made = Prepared {
            md: md.into(),
            rows_cut,
            clipped,
        };
        *r.borrow_mut() = Some((path.to_string(), made.clone()));
        Some(made)
    })
}

/// `text` as a fenced block of `lang`, with a fence longer than any run of backticks in it.
fn fenced(lang: &str, text: &str) -> String {
    let mut most = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            most = most.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((most + 1).max(3));
    format!("{fence}{lang}\n{}\n{fence}", text.trim_end_matches('\n'))
}

/// What a file Save takes: one of the agent's by its path, or one already the person's.
#[derive(Clone)]
enum Saved {
    Agent(String),
    Kept(model::FileRef),
}

/// A quiet line in the tree, `depth` levels in: loading, empty, or why it couldn't be.
fn quiet_row(p: Palette, depth: usize, words: &str) -> AnyElement {
    div()
        .w_full()
        .h(px(ROW))
        .flex()
        .items_center()
        .pl(px(space::S + depth as f32 * INDENT + 14.0 + space::S))
        .text_size(px(size::CAPTION))
        .text_color(p.ink_3)
        .child(words.to_string())
        .into_any_element()
}

/// How many things a section holds, in words.
fn items(n: usize, more: bool) -> String {
    match (n, more) {
        (_, true) => format!("{n}+ items"),
        (0, _) => String::new(),
        (1, _) => "1 item".into(),
        _ => format!("{n} items"),
    }
}

/// A file's icon, by its type.
fn file_icon(name: &str, mime: &str) -> Ico {
    let ext = name
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    if mime.starts_with("image/") {
        Ico::Image
    } else if matches!(ext.as_str(), "csv" | "tsv" | "xlsx" | "xls" | "ods") {
        Ico::Sheet
    } else if matches!(
        ext.as_str(),
        "rs" | "calx"
            | "py"
            | "js"
            | "ts"
            | "json"
            | "toml"
            | "yaml"
            | "yml"
            | "sh"
            | "swift"
            | "go"
            | "html"
            | "css"
    ) {
        Ico::Code
    } else {
        Ico::FileText
    }
}
