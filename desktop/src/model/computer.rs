//! Each agent's computer (docs/computers.md, "Agent computers", "Watching and taking over"): how
//! it is, as `computer.state` says it; the one this device watches, and its screen's
//! newest picture; and taking control, giving it back, and the person's mouse and keys
//! (`computer.input`). As the browser's watch is, beside it: a session watches one
//! browser and one computer at a time.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::{s, Copied, Model, PageFrame};

/// A screen's size until its first picture says what it is: loom's own, 1920 × 1080.
/// Every size a computer can have is 16:9, so its shape is this one's.
pub const SCREEN_W: f32 = 1920.0;
pub const SCREEN_H: f32 = 1080.0;

/// An agent's computer, as `computer.state` says it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Computer {
    /// Whether the agent has one here, and why not, the line its settings show.
    pub available: bool,
    pub why: String,
    /// `running`, `waking`, `asleep` or `off`.
    pub state: String,
    /// Whether the person has control of it.
    pub person: bool,
    /// What `computer_ask_person` said, while it waits.
    pub asked: String,
}

impl Computer {
    fn of(f: &Value) -> Computer {
        Computer {
            available: f.get("available").and_then(Value::as_bool).unwrap_or(false),
            why: s(f, "why"),
            state: s(f, "state"),
            person: f.get("person").and_then(Value::as_bool).unwrap_or(false),
            asked: s(f, "asked"),
        }
    }

    pub fn running(&self) -> bool {
        self.state == "running"
    }
}

/// A size a computer's screen can have (docs/computers.md, "Its screen"), as acp.list
/// gives it: `id` as `WxH`, its name, and whether it's loom's own.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// A system a computer can have (docs/computers.md, "Its system"), as acp.list gives it.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct System {
    pub id: String,
    pub name: String,
    /// What's on it and how big it is, the line under the tiles.
    pub about: String,
    /// Its logo, one colour.
    pub icon_svg: String,
}

#[derive(Default)]
pub struct Computers {
    /// Each agent's, by agent id, as last heard.
    pub of: HashMap<String, Computer>,
    /// The systems a computer can have, loom's default first.
    pub systems: Vec<System>,
    /// The sizes its screen can have, smallest first.
    pub screens: Vec<Screen>,
    /// Whether the instance runs computers, and why not, as acp.list said.
    pub here: bool,
    pub why: String,
    /// What the owner's Set up would do where none run yet (`wsl` or `distro`), or
    /// "", and whether it's doing it now.
    pub setup: String,
    pub setting_up: bool,
    /// Whether this person is the instance's owner, as acp.list says, who sets how many
    /// computers each person may have awake.
    pub owner: bool,
    /// The agent whose computer this device watches, and whether it only follows it,
    /// in the small window, which shows a computer only while it runs.
    pub watching: Option<String>,
    pub follows: bool,
    /// The size the window shows the screen at, in the screen's pixels, as the
    /// instance was last told.
    pub size: Option<(u32, u32)>,
    pub frame: Option<PageFrame>,
    /// A frame came since the window was last drawn.
    pub moved: bool,
    /// What the tip under ⋯ says once Copy from computer's answer came, for the
    /// window to show: "Copied", or "Nothing to copy" for a clipboard with no text.
    pub copied: Option<&'static str>,
    /// Whether the screen comes as H.264, and its access units the window's decoder
    /// hasn't taken yet, in order, from a key frame (LOO-805).
    pub video: bool,
    pub units: Vec<Vec<u8>>,
    keyed: bool,
    rewatch: bool,
    /// The agents whose computer this device has asked about since it connected.
    asked: HashSet<String>,
}

const WATCH: &str = "computer.watch";
const HAND: &str = "computer.hand";
const INPUT: &str = "computer.input";
const SETUP: &str = "computer.setup";
const CLIP: &str = "app.computer_clip";
const CLIP_SAID: &str = "app.computer_clip_said";
/// The most access units that wait for the window's decoder (LOO-805): eight seconds' worth.
const UNITS_MOST: usize = 120;

impl Computers {
    /// The window's decoder couldn't go on: what's come drops, and it watches again,
    /// which starts the cast again at a key frame (LOO-805).
    pub fn watch_again(&mut self) {
        self.units.clear();
        self.keyed = false;
        self.rewatch = true;
    }
}

impl Model {
    /// `agent`'s computer, as last heard.
    pub fn computer(&self, agent: &str) -> Computer {
        self.computers.of.get(agent).cloned().unwrap_or_default()
    }

    /// Whether `agent` has a turn going, in any of its chats.
    pub fn agent_working(&self, agent: &str) -> bool {
        self.runs.iter().any(|r| r.agent == agent)
    }

    pub(super) fn computer_state(&mut self, f: &Value) {
        let agent = s(f, "agent");
        let c = Computer::of(f);
        if !c.running() && self.computers.watching.as_deref() == Some(agent.as_str()) {
            // A screen that went to sleep or off isn't the screen any more.
            if c.state != "waking" {
                self.computers.frame = None;
            }
        }
        self.computers.of.insert(agent, c);
    }

    /// What acp.list said of computers.
    pub(super) fn computers_listed(&mut self, v: &Value) {
        self.computers.here = v.get("computers").and_then(Value::as_bool).unwrap_or(false);
        self.computers.why = s(v, "computer_why");
        self.computers.setup = s(v, "computer_setup");
        self.computers.owner = v.get("owner").and_then(Value::as_bool).unwrap_or(false);
        self.computers.setting_up = v
            .get("computer_setting_up")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.computers.systems = v
            .get("computer_systems")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|s_| System {
                        id: s(s_, "id"),
                        name: s(s_, "name"),
                        about: s(s_, "about"),
                        icon_svg: s(s_, "icon_svg"),
                    })
                    .filter(|s_| !s_.id.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        self.computers.screens = v
            .get("computer_screens")
            .and_then(Value::as_array)
            .map(|list| {
                list.iter()
                    .map(|s_| Screen {
                        id: s(s_, "id"),
                        name: s(s_, "name"),
                        default: s_.get("default").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .filter(|s_| !s_.id.is_empty())
                    .collect()
            })
            .unwrap_or_default();
    }

    /// The size the agents' computers' screens and browsers' pages are, as the
    /// defaults say, or loom's own. None where the instance names no sizes.
    pub fn default_screen(&self) -> Option<&Screen> {
        let screens = &self.computers.screens;
        screens
            .iter()
            .find(|s| s.id == self.defaults.computer_screen)
            .or_else(|| screens.iter().find(|s| s.default))
    }

    /// Puts the agents' computers' screens and browsers' pages at size `id`. The
    /// instance makes each computer again at it on its next use, with its files.
    pub fn set_default_screen(&mut self, id: &str) -> Value {
        self.defaults.computer_screen = id.to_string();
        self.put_defaults(json!({"computer_screen": id}))
    }

    /// The watched screen's own size, which the person's clicks are in: its newest
    /// picture's, or loom's own before one has come.
    pub fn screen_size(&self) -> (f32, f32) {
        self.computers
            .frame
            .as_ref()
            .filter(|f| f.width > 0.0 && f.height > 0.0)
            .map_or((SCREEN_W, SCREEN_H), |f| (f.width, f.height))
    }

    /// The system `agent`'s computer is made on): its own, or the default's, or
    /// loom's, the first. None where the instance names no systems.
    pub fn system_of(&self, agent: &str) -> Option<&System> {
        let known = |id: &str| self.computers.systems.iter().find(|s| s.id == id);
        let own = self
            .agent(agent)
            .map(|a| a.computer_system.as_str())
            .unwrap_or_default();
        known(own)
            .or_else(|| known(&self.defaults.computer_system))
            .or_else(|| self.computers.systems.first())
    }

    /// The system new agents' computers are made on, as the defaults say.
    pub fn default_system(&self) -> Option<&System> {
        self.computers
            .systems
            .iter()
            .find(|s| s.id == self.defaults.computer_system)
            .or_else(|| self.computers.systems.first())
    }

    /// Puts `agent`'s computer on system `id`. The instance makes it again from that
    /// image on its next use, with its files, and says so with `computer.state`.
    pub fn set_computer_system(&mut self, agent: &str, id: &str) -> Value {
        if let Some(a) = std::rc::Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.computer_system = id.to_string();
        }
        let cmd = self.id("app.computer");
        json!({"t": "cmd", "id": cmd, "name": "agent.update", "args": {"agent": agent, "computer_system": id}})
    }

    /// Puts new agents' computers, and those of agents that follow the default, on
    /// system `id`.
    pub fn set_default_system(&mut self, id: &str) -> Value {
        self.defaults.computer_system = id.to_string();
        self.put_defaults(json!({"computer_system": id}))
    }

    /// Set up, for what runs computers here: answered at once, and with
    /// `computer.setup` when it's over.
    pub fn set_up_computers(&mut self) -> Value {
        self.computers.setting_up = true;
        let id = self.id(SETUP);
        json!({"t": "cmd", "id": id, "name": SETUP, "args": {}})
    }

    /// `computer.setup`: it's over, and computers run here now, or why not.
    pub(super) fn computers_set_up(&mut self, f: &Value) {
        self.computers.setting_up = false;
        self.computers.here = f.get("computers").and_then(Value::as_bool).unwrap_or(false);
        self.computers.why = s(f, "computer_why");
        if self.computers.here {
            self.computers.setup.clear();
        }
    }

    /// After a reconnect: what was watched is watched again, and each agent's
    /// computer asked about again.
    pub(super) fn computers_synced(&mut self) {
        self.computers.rewatch = true;
        self.computers.asked.clear();
    }

    /// What to send for computers: the watch again after a reconnect, and how the
    /// agent on screen's computer is, without watching it, where the instance runs
    /// them. An instance from before them isn't asked, so says nothing of it.
    pub(super) fn computer_fetches(&mut self, out: &mut Vec<Value>) {
        if std::mem::take(&mut self.computers.rewatch) {
            if let Some(agent) = self.computers.watching.clone() {
                out.push(self.computer_watch_frame(&agent));
            }
        }
        if !self.synced || !self.computers.here {
            return;
        }
        if let Some(agent) = self.selected.clone() {
            if self.computers.watching.as_ref() != Some(&agent)
                && self.computers.asked.insert(agent.clone())
            {
                let id = self.id(WATCH);
                out.push(json!({"t": "cmd", "id": id, "name": WATCH, "args": {"agent": agent, "on": false}}));
            }
        }
    }

    /// Watches `agent`'s computer, or stops with None. With `follow`, as the small
    /// window does, it only shows a running computer; without, as the panel and full
    /// screen do, it makes or wakes it.
    pub fn watch_computer(&mut self, agent: Option<String>, follow: bool) -> Option<Value> {
        let c = &mut self.computers;
        if c.watching == agent && (agent.is_none() || c.follows == follow) {
            return None;
        }
        if c.watching != agent {
            c.frame = None;
            c.units.clear();
            c.keyed = false;
        }
        c.follows = follow;
        let frame = if let Some(a) = agent.clone() {
            self.computer_watch_frame(&a)
        } else {
            let old = self.computers.watching.clone()?;
            let id = self.id(WATCH);
            json!({"t": "cmd", "id": id, "name": WATCH, "args": {"agent": old, "on": false}})
        };
        self.computers.watching = agent;
        Some(frame)
    }

    fn computer_watch_frame(&mut self, agent: &str) -> Value {
        let id = self.id(WATCH);
        // It decodes H.264, so its screen comes as video where the computer can (LOO-805).
        let mut args = json!({"agent": agent, "on": true, "follow": self.computers.follows, "codecs": ["h264"]});
        if let Some((w, h)) = self.computers.size {
            args["width"] = json!(w);
            args["height"] = json!(h);
        }
        json!({"t": "cmd", "id": id, "name": WATCH, "args": args})
    }

    /// The window shows the watched screen `width` × `height` pixels of the display:
    /// the instance is told when that changes, rounded up to 32 pixels.
    pub fn show_screen_at(&mut self, width: f32, height: f32) -> Option<Value> {
        let up = |v: f32| ((v.max(1.0) / 32.0).ceil() as u32) * 32;
        let size = (up(width), up(height));
        if self.computers.size == Some(size) {
            return None;
        }
        self.computers.size = Some(size);
        let agent = self.computers.watching.clone()?;
        Some(self.computer_watch_frame(&agent))
    }

    /// A picture of the watched computer's screen: `head` says whose, and the screen's
    /// size, which the person's clicks are in.
    pub fn take_screen(&mut self, head: &Value, jpeg: Vec<u8>) {
        if self.computers.watching.as_deref() != Some(s(head, "agent").as_str()) {
            return;
        }
        let seq = self.computers.frame.as_ref().map_or(0, |p| p.seq) + 1;
        let size = |k: &str, or: f32| head.get(k).and_then(Value::as_f64).map_or(or, |v| v as f32);
        // As video (LOO-805): each access unit waits, in order, for the window's
        // decoder, the frame keeping only the screen's size. Too many waiting, the
        // window has fallen behind: they go, and it watches again, which starts the
        // cast again at a key frame.
        let video = head.get("codec").and_then(Value::as_str) == Some("h264");
        let jpeg = if video {
            let key = head.get("key").and_then(Value::as_bool) == Some(true);
            if key || self.computers.units.len() >= UNITS_MOST {
                if !key && self.computers.keyed {
                    self.computers.rewatch = true;
                }
                self.computers.units.clear();
                self.computers.keyed = key;
            }
            if self.computers.keyed {
                self.computers.units.push(jpeg);
            }
            Vec::new()
        } else {
            self.computers.units.clear();
            jpeg
        };
        self.computers.frame = Some(PageFrame {
            jpeg,
            width: size("width", SCREEN_W),
            height: size("height", SCREEN_H),
            seq,
        });
        self.computers.video = video;
        self.computers.moved = true;
    }

    /// A binary picture from the core, by what its head says it is: the browser's
    /// page or a computer's screen.
    pub fn take_picture(&mut self, head: &Value, jpeg: Vec<u8>) {
        if head.get("t").and_then(Value::as_str) == Some("computer.frame") {
            self.take_screen(head, jpeg);
        } else {
            self.take_page(head, jpeg);
        }
    }

    /// From an instance of protocol version 1, a frame with the JPEG in base64.
    pub(super) fn computer_frame_text(&mut self, f: &Value) {
        if self.computers.watching.as_deref() != Some(s(f, "agent").as_str()) {
            return;
        }
        use base64::Engine as _;
        let data = f.get("data").and_then(Value::as_str).unwrap_or_default();
        if let Ok(jpeg) = base64::engine::general_purpose::STANDARD.decode(data) {
            self.take_screen(f, jpeg);
        }
    }

    /// Takes control of the watched computer, or gives it back.
    pub fn take_computer(&mut self, take: bool) -> Option<Value> {
        let agent = self.computers.watching.clone()?;
        let id = self.id(HAND);
        let name = if take {
            "computer.take"
        } else {
            "computer.give"
        };
        if !take {
            if let Some(c) = self.computers.of.get_mut(&agent) {
                c.person = false;
            }
        }
        Some(json!({"t": "cmd", "id": id, "name": name, "args": {"agent": agent}}))
    }

    /// Copy from computer (LOO-530): asks for the watched computer's clipboard, which
    /// goes to the app's as it comes (`take_clip_answer`). From the ⋯ menu, `said`,
    /// the tip under ⋯ says so; after Ctrl+C on the screen, nothing does. None when
    /// it isn't awake.
    pub fn copy_from_computer(&mut self, said: bool) -> Option<Value> {
        let agent = self.computers.watching.clone()?;
        if !self.computer(&agent).running() {
            return None;
        }
        let id = self.id(if said { CLIP_SAID } else { CLIP });
        Some(json!({"t": "cmd", "id": id, "name": "computer.clipboard", "args": {"agent": agent}}))
    }

    /// The answer to Copy from computer: its text to the app's clipboard, and the tip
    /// for one from the menu. Whether `id` was one.
    pub(super) fn take_clip_answer(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with(CLIP) {
            return false;
        }
        if let Some(e) = f.get("error") {
            self.notices.push(s(e, "message"));
            return true;
        }
        let text = f
            .pointer("/value/text")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !text.is_empty() {
            self.to_copy.push(Copied::Text(text.to_string()));
        }
        if id.starts_with(CLIP_SAID) {
            self.computers.copied = Some(if text.is_empty() {
                "Nothing to copy"
            } else {
                "Copied"
            });
        }
        true
    }

    /// The person's mouse, wheel, key or text, on the watched computer. A press takes
    /// control first, if they haven't yet, in the same go, as the instance handles a
    /// session's commands in order. Anything else waits for them to have it.
    pub fn computer_input(&mut self, mut input: Value) -> Vec<Value> {
        let Some(agent) = self.computers.watching.clone() else {
            return Vec::new();
        };
        let c = self.computer(&agent);
        let press = matches!(input["kind"].as_str(), Some("click" | "down"));
        if !c.running() || !(c.person || press) {
            return Vec::new();
        }
        let mut frames = Vec::new();
        if !c.person {
            frames.extend(self.take_computer(true));
            if let Some(c) = self.computers.of.get_mut(&agent) {
                c.person = true;
            }
        }
        input["agent"] = json!(agent);
        let id = self.id(INPUT);
        frames.push(json!({"t": "cmd", "id": id, "name": INPUT, "args": input}));
        frames
    }

    /// Turns `agent`'s computer on or off, in its settings.
    pub fn set_computer(&mut self, agent: &str, on: bool) -> Value {
        if let Some(a) = std::rc::Rc::make_mut(&mut self.agents)
            .iter_mut()
            .find(|a| a.id == agent)
        {
            a.computer = on;
        }
        // Whether it has one here, and why not, changes with it: asked again.
        self.computers.of.remove(agent);
        self.computers.asked.remove(agent);
        let id = self.id("app.computer");
        json!({"t": "cmd", "id": id, "name": "agent.update", "args": {"agent": agent, "computer": on}})
    }

    /// Reset computer: made again from loom's image, its home kept. Remove computer
    /// (`disk`): it and its disk deleted. The instance says how it is after with
    /// `computer.state`.
    pub fn reset_computer(&mut self, agent: &str, disk: bool) -> Value {
        if self.computers.watching.as_deref() == Some(agent) {
            self.computers.frame = None;
        }
        let name = if disk {
            "computer.remove"
        } else {
            "computer.reset"
        };
        let id = self.id(name);
        json!({"t": "cmd", "id": id, "name": name, "args": {"agent": agent}})
    }

    /// A command on the watched computer was refused: what the app took it to be is
    /// put right.
    fn computer_not_theirs(&mut self, code: &str) {
        let Some(c) = self
            .computers
            .watching
            .clone()
            .and_then(|a| self.computers.of.get_mut(&a))
        else {
            return;
        };
        match code {
            "not_open" => c.person = false,
            "not_yours" => c.person = false,
            _ => {}
        }
    }

    /// The answers to computer commands. Whether `id` was one.
    pub(super) fn take_computer_answer(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with(WATCH) || id.starts_with(HAND) {
            if let Some(v) = f.get("value").filter(|v| v.get("agent").is_some()) {
                self.computer_state(v);
            }
            if let Some(e) = f.get("error") {
                // Asked of an agent on screen, a refusal isn't the person's to read.
                if id.starts_with(HAND) {
                    self.notices.push(s(e, "message"));
                }
                self.computer_not_theirs(&s(e, "code"));
            }
            return true;
        }
        if id.starts_with(INPUT) {
            if let Some(e) = f.get("error") {
                self.computer_not_theirs(&s(e, "code"));
            }
            return true;
        }
        if id.starts_with("app.computer") {
            // Refused: said, and the list as the instance has it comes again.
            if let Some(e) = f.get("error") {
                self.notices.push(s(e, "message"));
                self.dirty.insert(super::List::Agents);
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::super::Model;
    use serde_json::{json, Value};

    fn running(m: &mut Model, agent: &str, person: bool) {
        m.take(&json!({"t": "computer.state", "agent": agent, "available": true, "why": "", "state": "running", "person": person, "asked": ""}));
    }

    #[test]
    fn copy_from_computer_puts_its_clipboard_on_the_apps() {
        let mut m = Model::new();
        assert!(m.copy_from_computer(true).is_none());
        m.watch_computer(Some("a_1".into()), false).unwrap();
        // Not awake, there's nothing to ask.
        assert!(m.copy_from_computer(true).is_none());
        running(&mut m, "a_1", false);
        let asked = m.copy_from_computer(true).unwrap();
        assert_eq!(asked["name"], "computer.clipboard");
        assert_eq!(asked["args"], json!({"agent": "a_1"}));
        let id = asked["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "value": {"text": "Tracking: 0037"}}));
        assert_eq!(
            m.to_copy,
            vec![super::super::Copied::Text("Tracking: 0037".into())]
        );
        assert_eq!(m.computers.copied, Some("Copied"));
        // After Ctrl+C, it's copied without a word; with no text, nothing is.
        m.computers.copied = None;
        m.to_copy.clear();
        let quiet = m.copy_from_computer(false).unwrap();
        m.take(&json!({"t": "result", "id": quiet["id"], "value": {"text": "again"}}));
        assert_eq!(m.to_copy.len(), 1);
        assert_eq!(m.computers.copied, None);
        let empty = m.copy_from_computer(true).unwrap();
        m.take(&json!({"t": "result", "id": empty["id"], "value": {"text": ""}}));
        assert_eq!(m.to_copy.len(), 1);
        assert_eq!(m.computers.copied, Some("Nothing to copy"));
    }

    #[test]
    fn the_screen_as_video_waits_in_order_from_a_key_frame() {
        let mut m = Model::new();
        let watched = m.watch_computer(Some("a_1".into()), false).unwrap();
        assert_eq!(watched["args"]["codecs"], json!(["h264"]));
        let head = |key: bool| json!({"t": "computer.frame", "agent": "a_1", "width": 1920, "height": 1080, "codec": "h264", "key": key});
        // Before a key frame, there's nothing to decode from.
        m.take_screen(&head(false), vec![1]);
        assert!(m.computers.video && m.computers.units.is_empty());
        m.take_screen(&head(true), vec![2]);
        m.take_screen(&head(false), vec![3]);
        assert_eq!(m.computers.units, vec![vec![2], vec![3]]);
        assert!(m
            .computers
            .frame
            .as_ref()
            .is_some_and(|f| f.jpeg.is_empty() && f.width == 1920.0));
        // Fallen too far behind, it watches again, for a key frame.
        for _ in 0..super::UNITS_MOST {
            m.take_screen(&head(false), vec![4]);
        }
        assert!(m.computers.units.is_empty());
        let mut out = Vec::new();
        m.computer_fetches(&mut out);
        assert!(out.iter().any(|f| f["name"] == "computer.watch"));
        // A JPEG after it is a picture again.
        m.take_screen(
            &json!({"t": "computer.frame", "agent": "a_1", "width": 1920, "height": 1080}),
            vec![255, 216],
        );
        assert!(
            !m.computers.video
                && m.computers
                    .frame
                    .as_ref()
                    .is_some_and(|f| f.jpeg == vec![255, 216])
        );
    }

    #[test]
    fn the_small_window_only_follows_the_computer() {
        let mut m = Model::new();
        let followed = m.watch_computer(Some("a_1".into()), true).unwrap();
        assert_eq!(followed["name"], "computer.watch");
        assert_eq!(followed["args"]["follow"], true);
        assert!(m.watch_computer(Some("a_1".into()), true).is_none());
        // Opened in the panel, the same computer is watched, which wakes it.
        let opened = m.watch_computer(Some("a_1".into()), false).unwrap();
        assert_eq!(opened["args"]["follow"], false);
        assert_eq!(opened["args"]["on"], true);
        // Beside it, the browser's watch is its own.
        assert!(m.watching.is_none());
        let off = m.watch_computer(None, true).unwrap();
        assert_eq!(off["args"], json!({"agent": "a_1", "on": false}));
        assert!(m.watch_computer(None, false).is_none());
    }

    #[test]
    fn the_instance_hears_the_size_the_screen_is_shown_at() {
        let mut m = Model::new();
        assert!(m.show_screen_at(230.0, 143.75).is_none());
        let watched = m.watch_computer(Some("a_1".into()), true).unwrap();
        assert_eq!(watched["args"]["width"], 256);
        assert_eq!(watched["args"]["height"], 160);
        let wider = m.show_screen_at(720.0, 450.0).unwrap();
        assert_eq!(wider["name"], "computer.watch");
        assert_eq!(wider["args"]["width"], 736);
        assert!(m.show_screen_at(730.0, 456.0).is_none());
        // A frame for another agent's computer is no one's here.
        m.take_screen(
            &json!({"t": "computer.frame", "agent": "a_2", "width": 1280, "height": 800}),
            vec![1],
        );
        assert!(m.computers.frame.is_none());
        m.take_screen(
            &json!({"t": "computer.frame", "agent": "a_1", "width": 1280, "height": 800}),
            vec![0xFF, 0xD8],
        );
        let f = m.computers.frame.as_ref().unwrap();
        assert!(f.jpeg == [0xFF, 0xD8] && f.width == 1280.0 && f.height == 800.0 && f.seq == 1);
        assert!(m.computers.moved);
        // The browser's picture isn't touched.
        assert!(m.frame.is_none());
        // From an instance of protocol version 1, in base64.
        assert!(!m.take(&json!({"t": "computer.frame", "agent": "a_1", "data": "/9j/", "width": 1280, "height": 800})));
        assert_eq!(m.computers.frame.as_ref().unwrap().jpeg, [0xFF, 0xD8, 0xFF]);
        // Gone to sleep, its picture goes.
        m.take(&json!({"t": "computer.state", "agent": "a_1", "available": true, "why": "", "state": "asleep", "person": false, "asked": ""}));
        assert!(m.computers.frame.is_none());
    }

    #[test]
    fn an_app_that_connects_asks_how_the_computer_is_where_there_are_computers() {
        let mut m = Model::new();
        m.selected = Some("a_1".into());
        let asks = |m: &mut Model| -> Vec<Value> {
            m.fetches()
                .into_iter()
                .filter(|f| f["name"] == "computer.watch")
                .collect()
        };
        m.take(&json!({"t": "synced", "seq": 0}));
        assert!(
            asks(&mut m).is_empty(),
            "not before acp.list says it runs them"
        );
        let acp = m.fetches().into_iter().find(|f| f["name"] == "acp.list");
        let id = acp.map(|f| f["id"].clone()).unwrap_or(json!("app.acp_1"));
        m.result(&json!({"t": "result", "id": id, "ok": true, "value": {"programs": [], "owner": true, "computers": true, "computer_why": ""}}));
        assert!(m.computers.here);
        let asked = asks(&mut m);
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["args"], json!({"agent": "a_1", "on": false}));
        assert!(asks(&mut m).is_empty(), "once");
        m.result(&json!({"t": "result", "id": asked[0]["id"], "ok": true, "value": {"agent": "a_1", "available": true, "why": "", "state": "running", "person": false, "asked": "Sign in for me"}}));
        assert_eq!(m.computer("a_1").asked, "Sign in for me");
        assert!(m.computer("a_1").running());
        // A computer watched is watched again after a reconnect.
        m.watch_computer(Some("a_1".into()), false);
        m.take(&json!({"t": "synced", "seq": 0}));
        let again = asks(&mut m);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0]["args"]["on"], true);
        assert_eq!(again[0]["args"]["follow"], false);
    }

    #[test]
    fn a_press_on_the_screen_takes_control() {
        let mut m = Model::new();
        m.watch_computer(Some("a_1".into()), false);
        let click = json!({"kind": "click", "x": 40, "y": 60, "button": "left", "count": 1});
        // A computer that isn't running takes nothing.
        assert!(m.computer_input(click.clone()).is_empty());
        running(&mut m, "a_1", false);
        // Keys, text, moves and the wheel wait for the person to have it.
        for k in [
            json!({"kind": "key", "key": "Tab"}),
            json!({"kind": "move", "x": 1, "y": 1}),
            json!({"kind": "wheel", "x": 1, "y": 1, "dy": 100}),
        ] {
            assert!(m.computer_input(k).is_empty());
        }
        let sent = m.computer_input(click);
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0]["name"], "computer.take");
        assert_eq!(sent[0]["args"], json!({"agent": "a_1"}));
        assert_eq!(sent[1]["name"], "computer.input");
        assert_eq!(sent[1]["args"]["kind"], "click");
        assert_eq!(sent[1]["args"]["agent"], "a_1");
        assert!(m.computer("a_1").person);
        let typed = m.computer_input(json!({"kind": "text", "text": "ann"}));
        assert_eq!(typed.len(), 1);
        assert_eq!(typed[0]["args"]["text"], "ann");
        // Refused as not theirs, keys wait again.
        m.result(&json!({"t": "result", "id": typed[0]["id"], "ok": false, "error": {"code": "not_yours", "message": "Take control of the computer first."}}));
        assert!(!m.computer("a_1").person);
        assert!(m
            .computer_input(json!({"kind": "key", "key": "Enter"}))
            .is_empty());
        // Give back says so at once.
        running(&mut m, "a_1", true);
        let give = m.take_computer(false).unwrap();
        assert_eq!(give["name"], "computer.give");
        assert!(!m.computer("a_1").person);
    }

    #[test]
    fn the_switch_turns_the_computer_off() {
        let mut m = Model::new();
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One"},
            {"id": "a_2", "name": "Two", "computer": false},
        ]}));
        assert!(m.agent("a_1").unwrap().computer, "on when left out");
        assert!(!m.agent("a_2").unwrap().computer);
        let f = m.set_computer("a_1", false);
        assert_eq!(f["name"], "agent.update");
        assert_eq!(f["args"], json!({"agent": "a_1", "computer": false}));
        assert!(!m.agent("a_1").unwrap().computer);
        // Turned on again, what was said of it while it was off goes, and it's asked
        // about again.
        m.take(&json!({"t": "computer.state", "agent": "a_2", "available": false, "why": "Its computer is turned off in its settings.", "state": "off", "person": false, "asked": ""}));
        m.set_computer("a_2", true);
        assert!(!m.computers.of.contains_key("a_2"));
    }

    #[test]
    fn set_up_makes_computers_run_here() {
        let mut m = Model::new();
        m.computers_listed(&json!({"computers": false, "computer_why": "Computers here need WSL's distro for loom, which Set up makes.", "computer_setup": "distro", "computer_setting_up": false}));
        assert_eq!(m.computers.setup, "distro");
        let f = m.set_up_computers();
        assert_eq!(f["name"], "computer.setup");
        assert!(m.computers.setting_up);
        m.take(&json!({"t": "computer.setup", "done": true, "why": "", "computers": true, "computer_why": ""}));
        assert!(m.computers.here && !m.computers.setting_up && m.computers.setup.is_empty());
        // One that didn't work says why, and can be tried again.
        let mut n = Model::new();
        n.computers_listed(&json!({"computers": false, "computer_why": "No WSL.", "computer_setup": "wsl", "computer_setting_up": true}));
        assert!(n.computers.setting_up);
        n.take(&json!({"t": "computer.setup", "done": false, "why": "It needs a restart.", "computers": false, "computer_why": "It needs a restart."}));
        assert!(
            !n.computers.here
                && !n.computers.setting_up
                && n.computers.setup == "wsl"
                && n.computers.why == "It needs a restart."
        );
    }

    #[test]
    fn reset_and_remove_go_to_the_instance() {
        let mut m = Model::new();
        let reset = m.reset_computer("a_1", false);
        assert_eq!(reset["name"], "computer.reset");
        assert_eq!(reset["args"], json!({"agent": "a_1"}));
        let removed = m.reset_computer("a_1", true);
        assert_eq!(removed["name"], "computer.remove");
    }

    #[test]
    fn an_agent_follows_the_default_system_until_it_picks_one() {
        let mut m = Model::new();
        m.computers_listed(&json!({"computers": true, "computer_systems": [
            {"id": "debian", "name": "Debian", "about": "Xfce.", "icon_svg": "<svg/>"},
            {"id": "ubuntu", "name": "Ubuntu", "about": "Yaru.", "icon_svg": "<svg/>"},
            {"id": "fedora", "name": "Fedora", "about": "Xfce.", "icon_svg": "<svg/>"},
        ]}));
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "One"},
            {"id": "a_2", "name": "Two", "computer_system": "fedora"},
            {"id": "a_3", "name": "Three", "computer_system": "windows"},
        ]}));
        let of = |m: &Model, a: &str| m.system_of(a).map(|s| s.id.clone());
        assert_eq!(
            of(&m, "a_1").as_deref(),
            Some("debian"),
            "loom's, the first"
        );
        assert_eq!(of(&m, "a_2").as_deref(), Some("fedora"));
        assert_eq!(
            of(&m, "a_3").as_deref(),
            Some("debian"),
            "one it doesn't know is the default"
        );
        let d = m.set_default_system("ubuntu");
        assert_eq!(d["name"], "defaults.put");
        assert_eq!(d["args"], json!({"computer_system": "ubuntu"}));
        assert_eq!(of(&m, "a_1").as_deref(), Some("ubuntu"));
        assert_eq!(of(&m, "a_2").as_deref(), Some("fedora"));
        let f = m.set_computer_system("a_1", "fedora");
        assert_eq!(f["name"], "agent.update");
        assert_eq!(
            f["args"],
            json!({"agent": "a_1", "computer_system": "fedora"})
        );
        assert_eq!(of(&m, "a_1").as_deref(), Some("fedora"));
        // An instance from before systems names none.
        let mut old = Model::new();
        old.computers_listed(&json!({"computers": true}));
        assert!(old.system_of("a_1").is_none());
    }
}
