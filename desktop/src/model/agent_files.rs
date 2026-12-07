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
}

impl Model {
    /// Opens the tree on `agent`'s files: its folder open, as it was if it was its
    /// already. Gives what to ask the instance.
    pub fn open_agent_files(&mut self, agent: &str) -> Vec<Value> {
        if self.agent_files.agent != agent {
            self.agent_files = AgentFiles {
                agent: agent.to_string(),
                ..Default::default()
            };
            self.agent_files.open.insert(String::new());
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

    /// Opens a file of the agent's: a picture in the viewer, anything else in its program.
    pub fn open_agent_file(&mut self, path: &str) -> Value {
        let id = self.id("app.agent_file");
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
            return true;
        }
        if id.starts_with(SENT) {
            self.agent_files.sent = Some(
                f.pointer("/value/files")
                    .and_then(Value::as_array)
                    .map(|l| l.iter().map(FileRef::of).collect())
                    .unwrap_or_default(),
            );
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
