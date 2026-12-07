//! An agent's files (docs/chat.md, "An agent's files"): its folder, the shared folder and
//! the files sent in its chats, as one tree in the panel beside the chat. Each folder is
//! listed as it's opened (`agent.folder`), and a file opens in its program, goes on the
//! next message, or is saved where the person picks, each through `agent.file`, which
//! keeps it as the person's first.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, FileRef, Model};

const LIST: &str = "app.agent_folder";
const SENT: &str = "app.agent_sent";
const ATTACH: &str = "app.folder_attach";
const SAVE: &str = "app.folder_save";
const PREVIEW: &str = "app.folder_preview";
/// The command, which a server older than 0.7.5 doesn't have.
pub const COMMAND: &str = "agent.folder";
/// The section of the files sent in its chats, by the key the tree keeps it open under.
pub const SENT_KEY: &str = "sent";

/// A folder or a file in one of the agent's folders, as `agent.folder` gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    /// As `agent.folder` and `agent.file` take it: in the agent's folder, inside it; in
    /// the shared one, whole.
    pub path: String,
    pub size: i64,
    pub at: i64,
    pub mime: String,
}

impl Entry {
    fn of(v: &Value) -> Entry {
        Entry {
            name: s(v, "name"),
            folder: s(v, "kind") == "folder",
            path: s(v, "path"),
            size: v.get("size").and_then(Value::as_i64).unwrap_or(0),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            mime: s(v, "mime"),
        }
    }
}

/// What a folder holds, once it's listed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// There were more than the instance gives.
    pub more: bool,
    /// Why it couldn't be listed, as the instance said.
    pub why: Option<String>,
}

/// The tree's state: whose files, what's open, what's listed, and what's asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentFiles {
    pub agent: String,
    /// The shared folder's whole path, once the agent's folder is listed: empty for a
    /// secluded agent, which has none.
    pub shared: String,
    /// The folders and sections open, by their path (`""` for the agent's folder, the
    /// shared folder's own for it) or `SENT_KEY`.
    pub open: HashSet<String>,
    /// What each folder holds, by its path.
    pub listed: HashMap<String, Listing>,
    /// The files sent and received in its chats, newest first, once they're in.
    pub sent: Option<Vec<FileRef>>,
    /// Folders asked for, by the command's id.
    asking: HashMap<String, String>,
    /// The file shown in the tree's place (docs/chat.md, "Previews"), with ‹ Files back.
    pub preview: Option<Preview>,
    /// The tree as rows, made again only once something in it changes (`tree_rows`).
    rows: Option<std::rc::Rc<Vec<TreeRow>>>,
}

/// A row of the tree, as it's drawn: each the same height, so only those on screen are
/// built (`uniform_list`).
#[derive(Clone, Debug, PartialEq)]
pub enum TreeRow {
    /// A section, by its key: `""` for the agent's folder, the shared folder's path, or
    /// `SENT_KEY`.
    Section {
        key: String,
        open: bool,
    },
    Folder {
        entry: Entry,
        depth: usize,
        open: bool,
    },
    File {
        entry: Entry,
        depth: usize,
    },
    /// A file sent or received in one of its chats, its place among them.
    Sent {
        file: FileRef,
        nth: usize,
    },
    /// Loading, empty, or why a folder couldn't be listed.
    Quiet {
        depth: usize,
        words: String,
    },
}

/// A file previewed beside the chat: one of the agent's by its path, kept as the
/// person's first, or one already theirs, from a chat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub name: String,
    /// As `agent.file` takes it, for one of the agent's.
    pub agent_path: Option<String>,
    /// The file, once it's the person's.
    pub file: Option<FileRef>,
    /// Where it really is, when the instance said: Show in folder shows it there, in
    /// an app on the instance's own computer.
    pub real: Option<String>,
    /// Why it can't be shown, as the instance said.
    pub why: Option<String>,
}

/// What a preview draws, by the file's name and type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Picture,
    Markdown,
    /// Code, drawn with the chat's highlighting, in this language.
    Code(&'static str),
    /// Rows and columns, split on commas or, for `tsv`, tabs.
    Table(char),
    Text,
    /// Nothing loom draws, such as a PDF: its bar alone, with Open.
    Not,
}

/// The most of a file a preview reads: past it, its bar alone, with Open.
pub const PREVIEW_MOST: u64 = 2 * 1024 * 1024;
/// The most rows a table's preview draws.
pub const TABLE_ROWS: usize = 500;

/// How a file named `name` of type `mime` previews.
pub fn shown(name: &str, mime: &str) -> Shown {
    let ext = name
        .rsplit_once('.')
        .map_or("", |(_, e)| e)
        .to_ascii_lowercase();
    let code = |lang: &'static str| Shown::Code(lang);
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" => Shown::Picture,
        "md" | "markdown" => Shown::Markdown,
        "csv" => Shown::Table(','),
        "tsv" => Shown::Table('\t'),
        "rs" => code("rust"),
        "py" => code("python"),
        "js" | "mjs" => code("javascript"),
        "ts" | "tsx" => code("typescript"),
        "json" => code("json"),
        "toml" => code("toml"),
        "yaml" | "yml" => code("yaml"),
        "sh" | "bash" => code("bash"),
        "swift" => code("swift"),
        "go" => code("go"),
        "html" | "htm" => code("html"),
        "css" => code("css"),
        "sql" => code("sql"),
        "calx" => code("calx"),
        "txt" | "log" | "ini" | "conf" | "env" => Shown::Text,
        _ if mime.starts_with("image/") && mime != "image/svg+xml" => Shown::Picture,
        _ if mime.starts_with("text/") => Shown::Text,
        _ => Shown::Not,
    }
}

fn quiet(depth: usize, words: &str) -> TreeRow {
    TreeRow::Quiet {
        depth,
        words: words.to_string(),
    }
}

/// The rows of what the folder `key` holds, `depth` levels in.
fn folder_rows(t: &AgentFiles, key: &str, depth: usize, out: &mut Vec<TreeRow>) {
    let Some(listing) = t.listed.get(key) else {
        out.push(quiet(depth, "…"));
        return;
    };
    if let Some(why) = &listing.why {
        out.push(quiet(depth, why));
        return;
    }
    if listing.entries.is_empty() {
        out.push(quiet(depth, "Empty"));
        return;
    }
    for e in &listing.entries {
        if e.folder {
            let open = t.open.contains(&e.path);
            out.push(TreeRow::Folder {
                entry: e.clone(),
                depth,
                open,
            });
            if open {
                folder_rows(t, &e.path, depth + 1, out);
            }
        } else {
            out.push(TreeRow::File {
                entry: e.clone(),
                depth,
            });
        }
    }
    if listing.more {
        out.push(quiet(depth, "And more, not shown"));
    }
}

/// The agent and the path a `loom:file/<agent>/<path>` link names, and the file's name.
pub fn file_link(link: &str) -> Option<(String, String, String)> {
    let rest = link.strip_prefix("loom:file/")?;
    let (agent, path) = rest.split_once('/')?;
    let path = super::unescape(path);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_string();
    Some((agent.to_string(), path, name))
}

/// A table's rows as Markdown, for the chat's table drawing: its first row the header,
/// at most `TABLE_ROWS` after it, with a cell's pipes kept as words. Quotes around a cell
/// are taken off, and a comma inside them stays in it.
pub fn table_markdown(text: &str, sep: char) -> (String, usize) {
    let rows: Vec<Vec<String>> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| split_row(l, sep))
        .collect();
    let Some(head) = rows.first() else {
        return (String::new(), 0);
    };
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let cell = |c: &str| c.replace('|', "\\|");
    let line = |r: &[String]| {
        let mut cells: Vec<String> = r.iter().map(|c| cell(c)).collect();
        cells.resize(cols, String::new());
        format!("| {} |", cells.join(" | "))
    };
    let mut out = vec![line(head), format!("|{}", " --- |".repeat(cols))];
    let body = &rows[1..];
    for r in body.iter().take(TABLE_ROWS) {
        out.push(line(r));
    }
    (out.join("\n"), body.len().saturating_sub(TABLE_ROWS))
}

fn split_row(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

impl Model {
    /// Shows a file of the agent's in the tree's place: the instance keeps it as the
    /// person's, and it's fetched to be drawn.
    pub fn preview_agent_file(&mut self, path: &str, name: &str) -> Value {
        self.agent_files.preview = Some(Preview {
            name: name.to_string(),
            agent_path: Some(path.to_string()),
            ..Default::default()
        });
        let id = self.id(PREVIEW);
        json!({"t": "cmd", "id": id, "name": "agent.file", "args": {"agent": self.agent_files.agent, "path": path}})
    }

    /// Shows a file already the person's in the tree's place, fetched unless it's here.
    pub fn preview_kept(&mut self, f: &FileRef) -> Option<Value> {
        self.agent_files.preview = Some(Preview {
            name: f.name.clone(),
            file: Some(f.clone()),
            ..Default::default()
        });
        self.fetch_for_preview(f)
    }

    fn fetch_for_preview(&mut self, f: &FileRef) -> Option<Value> {
        let drawn = shown(&f.name, &f.mime);
        let big = f.size > PREVIEW_MOST;
        if drawn == Shown::Not
            || big
            || self.files.contains_key(&f.file)
            || self.getting.values().any(|(k, _)| *k == f.file)
        {
            return None;
        }
        let get = self.id("app.get");
        self.getting.insert(get.clone(), (f.file.clone(), false));
        Some(json!({"t": "file.get", "id": get, "file": f.file, "name": f.name}))
    }

    /// The tree as rows, top to bottom: each section, and under one that's open what it
    /// holds, each folder that's open with what it holds under it. Made again only once
    /// something opens, shuts or comes in.
    pub fn tree_rows(&mut self) -> std::rc::Rc<Vec<TreeRow>> {
        if let Some(rows) = &self.agent_files.rows {
            return rows.clone();
        }
        let t = &self.agent_files;
        let mut out = Vec::new();
        let mut sections = vec![String::new()];
        if !t.shared.is_empty() {
            sections.push(t.shared.clone());
        }
        for key in sections {
            let open = t.open.contains(&key);
            out.push(TreeRow::Section {
                key: key.clone(),
                open,
            });
            if open {
                folder_rows(t, &key, 1, &mut out);
            }
        }
        let open = t.open.contains(SENT_KEY);
        out.push(TreeRow::Section {
            key: SENT_KEY.into(),
            open,
        });
        if open {
            match &t.sent {
                None => out.push(quiet(1, "…")),
                Some(sent) if sent.is_empty() => out.push(quiet(1, "None yet")),
                Some(sent) => {
                    for (nth, f) in sent.iter().enumerate() {
                        out.push(TreeRow::Sent {
                            file: f.clone(),
                            nth,
                        });
                    }
                }
            }
        }
        let rows = std::rc::Rc::new(out);
        self.agent_files.rows = Some(rows.clone());
        rows
    }

    /// Back to the tree from a preview.
    pub fn close_preview(&mut self) {
        self.agent_files.preview = None;
    }

    /// Where the previewed file is on this device, once it's fetched.
    pub fn preview_here(&self) -> Option<String> {
        let f = self.agent_files.preview.as_ref()?.file.as_ref()?;
        self.files.get(&f.file).cloned()
    }
    /// Opens the tree on `agent`'s files: its folder open, as it was if it was its
    /// already. Gives what to ask the instance.
    pub fn open_agent_files(&mut self, agent: &str) -> Vec<Value> {
        if self.agent_files.agent != agent {
            self.agent_files = AgentFiles {
                agent: agent.to_string(),
                ..Default::default()
            };
            self.agent_files.open.insert(String::new());
            self.agent_files.rows = None;
        }
        // Listed again each time it opens, for what changed since.
        let mut frames = Vec::new();
        let open: Vec<String> = self.agent_files.open.iter().cloned().collect();
        for key in open {
            frames.extend(self.ask_files(&key));
        }
        frames
    }

    /// Opens or shuts a folder or a section of the tree, asking for what it holds the
    /// first time.
    pub fn toggle_files(&mut self, key: &str) -> Vec<Value> {
        self.agent_files.rows = None;
        if self.agent_files.open.remove(key) {
            return Vec::new();
        }
        self.agent_files.open.insert(key.to_string());
        let listed = if key == SENT_KEY {
            self.agent_files.sent.is_some()
        } else {
            self.agent_files.listed.contains_key(key)
        };
        if listed {
            return Vec::new();
        }
        self.ask_files(key)
    }

    fn ask_files(&mut self, key: &str) -> Vec<Value> {
        let agent = self.agent_files.agent.clone();
        if key == SENT_KEY {
            let id = self.id(SENT);
            return vec![
                json!({"t": "cmd", "id": id, "name": "files.recent", "args": {"agent": agent, "limit": 50}}),
            ];
        }
        let id = self.id(LIST);
        self.agent_files.asking.insert(id.clone(), key.to_string());
        vec![json!({"t": "cmd", "id": id, "name": COMMAND, "args": {"agent": agent, "path": key}})]
    }

    /// Puts a file of the agent's on the next message: the instance keeps it as the
    /// person's, and it's attached once it has.
    pub fn attach_agent_file(&mut self, path: &str) -> Value {
        let id = self.id(ATTACH);
        json!({"t": "cmd", "id": id, "name": "agent.file", "args": {"agent": self.agent_files.agent, "path": path}})
    }

    /// Saves a file of the agent's to `to`: the instance keeps it as the person's, and it's
    /// fetched to be saved there.
    pub fn save_agent_file(&mut self, path: &str, to: String) -> Value {
        let id = self.id(SAVE);
        self.save_gets.insert(id.clone(), to);
        json!({"t": "cmd", "id": id, "name": "agent.file", "args": {"agent": self.agent_files.agent, "path": path}})
    }

    /// Saves a file already the person's to `to`, fetched first unless it's here.
    pub fn save_kept_file(&mut self, f: &FileRef, to: String) -> Option<Value> {
        if let Some(path) = self.files.get(&f.file) {
            self.to_save.push((path.clone(), to));
            return None;
        }
        let get = self.id("app.get");
        self.getting.insert(get.clone(), (f.file.clone(), false));
        self.save_gets.insert(get.clone(), to);
        Some(json!({"t": "file.get", "id": get, "file": f.file, "name": f.name}))
    }

    pub(super) fn agent_files_result(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with(LIST) {
            let Some(key) = self.agent_files.asking.remove(id) else {
                return true;
            };
            let listing = match (f.get("error"), f.get("value")) {
                (Some(e), _) => Listing {
                    why: Some(s(e, "message")),
                    ..Default::default()
                },
                (None, Some(v)) => {
                    if key.is_empty() {
                        self.agent_files.shared = s(v, "shared");
                    }
                    Listing {
                        entries: v
                            .get("entries")
                            .and_then(Value::as_array)
                            .map(|l| l.iter().map(Entry::of).collect())
                            .unwrap_or_default(),
                        more: v.get("more").and_then(Value::as_bool) == Some(true),
                        why: None,
                    }
                }
                _ => return true,
            };
            self.agent_files.listed.insert(key, listing);
            self.agent_files.rows = None;
            return true;
        }
        if id.starts_with(SENT) {
            self.agent_files.rows = None;
            self.agent_files.sent = Some(
                f.pointer("/value/files")
                    .and_then(Value::as_array)
                    .map(|l| l.iter().map(FileRef::of).collect())
                    .unwrap_or_default(),
            );
            return true;
        }
        if id.starts_with(PREVIEW) {
            let Some(preview) = self.agent_files.preview.as_mut() else {
                return true;
            };
            match (f.get("error"), f.pointer("/value/file")) {
                (Some(e), _) => preview.why = Some(s(e, "message")),
                (None, Some(file)) => {
                    let file = FileRef::of(file);
                    preview.real = f
                        .pointer("/value/path")
                        .and_then(Value::as_str)
                        .map(str::to_string);
                    preview.file = Some(file.clone());
                    if let Some(frame) = self.fetch_for_preview(&file) {
                        self.to_send.push(frame);
                    }
                }
                _ => {}
            }
            return true;
        }
        let attach = id.starts_with(ATTACH);
        if !attach && !id.starts_with(SAVE) {
            return false;
        }
        match (f.get("error"), f.pointer("/value/file")) {
            (Some(e), _) => {
                self.save_gets.remove(id);
                self.notices.push(s(e, "message"));
            }
            (None, Some(file)) => {
                let file = FileRef::of(file);
                if attach {
                    self.attach_sent(&file);
                } else if let Some(to) = self.save_gets.remove(id) {
                    if let Some(frame) = self.save_kept_file(&file, to) {
                        self.to_send.push(frame);
                    }
                }
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Model, SENT_KEY};
    use serde_json::json;

    #[test]
    fn the_tree_lists_a_folder_as_it_opens_and_keeps_it() {
        let mut m = Model::default();
        let asked = m.open_agent_files("a_1");
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["name"], "agent.folder");
        assert_eq!(asked[0]["args"], json!({"agent": "a_1", "path": ""}));
        let id = asked[0]["id"].as_str().unwrap().to_string();
        m.result(&json!({"t": "result", "id": id, "ok": true, "value": {
            "where": "own", "path": "", "shared": "/data/shared/u_1", "more": false,
            "entries": [
                {"name": "notes", "kind": "folder", "path": "notes"},
                {"name": "hours.csv", "kind": "file", "path": "hours.csv", "size": 3000, "at": 1, "mime": "text/csv"},
            ],
        }}));
        let top = &m.agent_files.listed[""];
        assert_eq!(top.entries.len(), 2);
        assert!(top.entries[0].folder && !top.entries[1].folder);
        assert_eq!(m.agent_files.shared, "/data/shared/u_1");
        // A folder opens, asked for once; shut and opened again, it's as it was.
        let notes = m.toggle_files("notes");
        assert_eq!(notes[0]["args"]["path"], "notes");
        assert!(m.toggle_files("notes").is_empty());
        assert!(!m.agent_files.open.contains("notes"));
        // The files sent in its chats are only its.
        let sent = m.toggle_files(SENT_KEY);
        assert_eq!(sent[0]["name"], "files.recent");
        assert_eq!(sent[0]["args"]["agent"], "a_1");
    }

    #[test]
    fn a_folder_that_cant_be_listed_says_why() {
        let mut m = Model::default();
        m.open_agent_files("a_1");
        let asked = m.toggle_files("/elsewhere");
        let id = asked[0]["id"].as_str().unwrap().to_string();
        m.result(&json!({"t": "result", "id": id, "ok": false, "error": {"code": "not_found", "message": "Not a folder there."}}));
        assert_eq!(
            m.agent_files.listed["/elsewhere"].why.as_deref(),
            Some("Not a folder there.")
        );
    }

    #[test]
    fn a_file_saved_from_the_tree_goes_where_the_person_picked() {
        let mut m = Model::default();
        m.open_agent_files("a_1");
        let ask = m.save_agent_file("hours.csv", "/home/me/hours.csv".into());
        let id = ask["id"].as_str().unwrap().to_string();
        m.result(&json!({"t": "result", "id": id, "ok": true, "value": {"file": {"kind": "file", "file": "abc", "name": "hours.csv", "mime": "text/csv", "size": 3000}}}));
        let get = m.to_send.last().expect("it's fetched");
        assert_eq!(get["t"], "file.get");
        assert_eq!(get["file"], "abc");
    }
}

#[cfg(test)]
mod preview_tests {
    use super::{file_link, shown, table_markdown, Shown};

    #[test]
    fn a_file_previews_by_its_kind() {
        assert_eq!(shown("plan.md", "text/markdown"), Shown::Markdown);
        assert_eq!(shown("count.calx", ""), Shown::Code("calx"));
        assert_eq!(shown("main.RS", ""), Shown::Code("rust"));
        assert_eq!(shown("hours.csv", ""), Shown::Table(','));
        assert_eq!(shown("hours.tsv", ""), Shown::Table('\t'));
        assert_eq!(shown("chart.png", "image/png"), Shown::Picture);
        assert_eq!(shown("notes", "text/plain"), Shown::Text);
        assert_eq!(shown("invoice.pdf", "application/pdf"), Shown::Not);
        assert_eq!(shown("logo.svg", "image/svg+xml"), Shown::Not);
    }

    #[test]
    fn a_table_previews_as_markdown_with_its_quotes_and_pipes_kept() {
        let (md, cut) = table_markdown("day,note\nMon,\"a, b\"\nTue,x|y\n", ',');
        assert_eq!(
            md,
            "| day | note |\n| --- | --- |\n| Mon | a, b |\n| Tue | x\\|y |"
        );
        assert_eq!(cut, 0);
        let long: String = std::iter::once("n".to_string())
            .chain((0..510).map(|k| k.to_string()))
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(table_markdown(&long, ',').1, 10);
    }

    #[test]
    fn a_file_link_names_its_agent_path_and_name() {
        assert_eq!(
            file_link("loom:file/a_1/notes%2Fhours.md"),
            Some(("a_1".into(), "notes/hours.md".into(), "hours.md".into()))
        );
        assert_eq!(file_link("loom:agent/a_1"), None);
    }
}
