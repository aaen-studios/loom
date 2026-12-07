//! An agent's files beside the chat (docs/chat.md, "An agent's files"): its folder, the
//! shared folder and the files sent in its chats, as one tree whose sections and folders
//! open in place. A file opens with a click, in the viewer for a picture and in its
//! program for anything else; its Attach puts it on the next message, and its Save saves
//! it where the person picks. What the tree holds is the model's (`model/agent_files.rs`).

use super::*;
use crate::model::agent_files::{Entry, SENT_KEY};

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

    /// The tree: the agent's folder, Shared (for an agent that isn't secluded) and Sent in
    /// chats, each a section that opens in place.
    pub(super) fn files_panel(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.p;
        let tree = self.model.agent_files.clone();
        let agent = self.model.agent(&tree.agent).cloned();
        let tint = agent
            .as_ref()
            .map_or(p.ink_3, |a| thread::color(&a.color, p.dark));
        let name = agent.as_ref().map_or_else(String::new, |a| a.name.clone());
        let mut list = div().flex().flex_col();
        // The agent's own folder, with what its settings count in it.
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
        list = list.child(self.files_section(
            "",
            format!("{name}'s folder"),
            counted.unwrap_or_default(),
            cx,
        ));
        if tree.open.contains("") {
            list = self.files_folder(list, "", 1, tint, cx);
        }
        if !tree.shared.is_empty() {
            let shared = tree.shared.clone();
            let count = tree
                .listed
                .get(&shared)
                .map_or_else(String::new, |l| items(l.entries.len(), l.more));
            list = list.child(self.files_section(&shared, "Shared".into(), count, cx));
            if tree.open.contains(&shared) {
                list = self.files_folder(list, &shared, 1, tint, cx);
            }
        }
        let sent_count = tree
            .sent
            .as_ref()
            .map_or_else(String::new, |s| items(s.len(), false));
        list = list.child(self.files_section(SENT_KEY, "Sent in chats".into(), sent_count, cx));
        if tree.open.contains(SENT_KEY) {
            match &tree.sent {
                None => list = list.child(quiet_row(p, 1, "…")),
                Some(sent) if sent.is_empty() => {
                    list = list.child(quiet_row(p, 1, "None yet"));
                }
                Some(sent) => {
                    for (k, f) in sent.iter().enumerate() {
                        list = list.child(self.sent_row(k, f, cx));
                    }
                }
            }
        }
        div().size_full().child(
            div()
                .id("files-page")
                .size_full()
                .overflow_y_scroll()
                .pt(px(space::S))
                .px(px(space::L))
                .pb(px(space::XXL))
                .child(list),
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

    /// What the folder `key` holds, `depth` levels in, each folder that's open with what
    /// it holds under it.
    fn files_folder(
        &self,
        mut list: Div,
        key: &str,
        depth: usize,
        tint: Hsla,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.p;
        let Some(listing) = self.model.agent_files.listed.get(key).cloned() else {
            return list.child(quiet_row(p, depth, "…"));
        };
        if let Some(why) = &listing.why {
            return list.child(quiet_row(p, depth, why));
        }
        if listing.entries.is_empty() {
            return list.child(quiet_row(p, depth, "Empty"));
        }
        for e in &listing.entries {
            if e.folder {
                let open = self.model.agent_files.open.contains(&e.path);
                list = list.child(self.folder_row(e, depth, open, tint, cx));
                if open {
                    list = self.files_folder(list, &e.path, depth + 1, tint, cx);
                }
            } else {
                list = list.child(self.file_row(e, depth, cx));
            }
        }
        if listing.more {
            list = list.child(quiet_row(p, depth, "And more, not shown"));
        }
        list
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
        let name = e.name.clone();
        self.tree_file(
            key,
            depth,
            file_icon(&e.name, &e.mime),
            e.name.clone(),
            model::size_of(e.size.max(0) as u64),
            cx.listener(move |this, _, _, cx| {
                let f = this.model.open_agent_file(&open);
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
                if open.image() {
                    this.view(&open, cx);
                } else if let Some(frame) = this.model.open_file(&open) {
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

/// What a file Save takes: one of the agent's by its path, or one already the person's.
enum Saved {
    Agent(String),
    Kept(model::FileRef),
}

/// A quiet line in the tree, `depth` levels in: loading, empty, or why it couldn't be.
fn quiet_row(p: Palette, depth: usize, words: &str) -> AnyElement {
    div()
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
