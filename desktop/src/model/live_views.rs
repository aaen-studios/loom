//! Live views (docs/weft.md, "Live views"; protocol.md, "Live views"): views kept up to date
//! for a while by a script, the agent or events. The instance runs them; this keeps each
//! view's badge as the view carries it (`live`), which of them are updating now (the
//! `live` frame), the person's list of them (`live.list`, `live.changed`), and says what
//! a view's line says, which controls it has, and where in the chat it shows. `live_ui`
//! draws them.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{json, Value};

use super::{ago, s, Block, Fit, Message, Model};
use crate::weft::View;

const LIST: &str = "app.lives_list";
const DO: &str = "app.live_do";

/// The chat's row for a view that follows it, at its bottom: the view's message's id
/// with this after it, so the row is its own while the view's presses still go to the
/// message it's in (`real_message`).
pub const FOLLOW: &str = "\u{1f}follow";

/// A block that a view following the chat or pinned at its top leaves in its message:
/// one line that takes the person to it.
pub const FOLDED: &str = "live_fold";

/// The message a chat row's id is of: its own, or the one a following view is in.
pub fn real_message(id: &str) -> &str {
    id.strip_suffix(FOLLOW).unwrap_or(id)
}

/// Whether a chat row's id is a following view's row.
pub fn is_follow(id: &str) -> bool {
    id.ends_with(FOLLOW)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Live,
    Paused,
    Ended,
}

/// Where a live view shows while it's on (protocol.md, "Live views", `placement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In place, where it was shown.
    Inline,
    /// After the chat's newest message, moving down as the chat grows.
    Follow,
    /// In a strip under the chat's header.
    Header,
}

/// A view's live badge, as the instance keeps it in the view (`live`), or as `live.list`
/// and `live.changed` give it.
#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    /// Its routine's id, for the commands.
    pub id: String,
    pub state: State,
    pub placement: Placement,
    /// When it ends, Unix ms, or 0.
    pub until: i64,
    /// The updates it has made.
    pub count: i64,
    /// How it updates, in words: "A script, every 5 min".
    pub runs: String,
    /// When it ends, in words: "until 22:00", "until your next message", "ended".
    pub ends: String,
    /// Its last update, and its last failure, Unix ms, or 0.
    pub updated: i64,
    pub failed: i64,
    /// Its failures in a row, and why the last one failed.
    pub failures: i64,
    pub error: String,
    /// When it ended, Unix ms, or 0, and why it paused or ended, as the instance says it.
    pub ended: i64,
    pub why: String,
    /// A line its script gave for the list.
    pub summary: String,
    /// An update is running now (the `live` frame), until the view or its badge changes.
    pub updating: bool,
}

fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

impl Live {
    /// The badge in `v`, or none when it isn't one.
    pub fn of(v: &Value) -> Option<Live> {
        let id = s(v, "id");
        if id.is_empty() {
            return None;
        }
        Some(Live {
            id,
            state: match s(v, "state").as_str() {
                "paused" => State::Paused,
                "ended" => State::Ended,
                _ => State::Live,
            },
            placement: match s(v, "placement").as_str() {
                "follow" => Placement::Follow,
                "header" => Placement::Header,
                _ => Placement::Inline,
            },
            until: int(v, "until"),
            count: int(v, "count"),
            runs: s(v, "runs"),
            ends: s(v, "ends"),
            updated: int(v, "updated"),
            failed: int(v, "failed"),
            failures: int(v, "failures"),
            error: s(v, "error"),
            ended: int(v, "ended"),
            why: s(v, "why"),
            summary: s(v, "summary"),
            updating: false,
        })
    }

    /// Whether it's on: live or paused, not ended.
    pub fn on(&self) -> bool {
        self.state != State::Ended
    }

    /// Why its last update failed, while it's failing: the error's first line, without
    /// the script's stack under it.
    pub fn failure(&self) -> Option<String> {
        let first = self.error.lines().map(str::trim).find(|l| !l.is_empty())?;
        (self.failures > 0).then(|| first.to_string())
    }

    /// Where it shows now: where it asked to while it's on, and in its own message once
    /// it has ended.
    pub fn at(&self) -> Placement {
        if self.on() {
            self.placement
        } else {
            Placement::Inline
        }
    }

    /// What its line under the view says now, `now` Unix ms, with `clock` putting a
    /// time as the person's clock has it ("14:05").
    pub fn line(&self, now: i64, clock: &dyn Fn(i64) -> String) -> Line {
        let ends = (!self.ends.is_empty() && self.ends != "ended").then(|| self.ends.clone());
        let mut parts: Vec<(String, bool)> = Vec::new();
        let mut add = |w: String, warn: bool| {
            if !w.is_empty() {
                parts.push((w, warn));
            }
        };
        let showing = (self.updated > 0).then(|| format!("showing {}", clock(self.updated)));
        let mut tip = None;
        let mark = match self.state {
            State::Live if self.updating => {
                add("Live".into(), false);
                add("updating…".into(), false);
                Mark::Fast
            }
            State::Live if self.failures > 0 => {
                add("Live".into(), false);
                let when = if self.failed > 0 {
                    format!("couldn't update at {}", clock(self.failed))
                } else {
                    "couldn't update".into()
                };
                add(when, true);
                add(showing.unwrap_or_default(), false);
                tip = self.failure();
                Mark::Warn
            }
            State::Live => {
                add("Live".into(), false);
                if self.updated > 0 {
                    add(format!("updated {}", ago(now - self.updated)), false);
                }
                Mark::Wave
            }
            State::Paused => {
                add("Paused".into(), false);
                let why = why_words(&self.why);
                if why.is_empty() {
                    if self.updated > 0 {
                        add(format!("updated {}", clock(self.updated)), false);
                    }
                } else {
                    add(why, false);
                    if self.failures > 0 {
                        add(showing.unwrap_or_default(), false);
                    }
                }
                if self.failures > 0 {
                    tip = self.failure();
                }
                Mark::Flat
            }
            State::Ended => {
                add(
                    if self.ended > 0 {
                        format!("Ended at {}", clock(self.ended))
                    } else {
                        "Ended".into()
                    },
                    false,
                );
                add(why_words(&self.why), false);
                if self.count > 0 {
                    add(updates(self.count), false);
                }
                Mark::Flat
            }
        };
        if self.on() {
            if let Some(e) = ends {
                add(e, false);
            }
        }
        Line {
            mark,
            parts,
            acts: self.acts(now),
            tip,
        }
    }

    /// The controls its line has now: Renew, Pause and Stop while it's live (Update now
    /// in Renew's place once an update failed), Resume and Stop while paused (Renew in
    /// Resume's place once its time is up), and Renew once it has ended.
    pub fn acts(&self, now: i64) -> Vec<Act> {
        match self.state {
            State::Live if self.failures > 0 => vec![Act::UpdateNow, Act::Pause, Act::Stop],
            State::Live => vec![Act::Renew, Act::Pause, Act::Stop],
            State::Paused if self.past(now) => vec![Act::Renew, Act::Stop],
            State::Paused => vec![Act::Resume, Act::Stop],
            State::Ended => vec![Act::Renew],
        }
    }

    /// What the view's menu has for it, before the view's own items.
    pub fn menu(&self, now: i64) -> Vec<Act> {
        match self.state {
            State::Live => vec![Act::UpdateNow, Act::Renew, Act::Pause, Act::Stop],
            State::Paused if self.past(now) => vec![Act::Renew, Act::Stop],
            State::Paused => vec![Act::Resume, Act::Renew, Act::Stop],
            State::Ended => vec![Act::Renew],
        }
    }

    /// Whether its time is up, which a paused one can't be resumed past.
    fn past(&self, now: i64) -> bool {
        self.until > 0 && now >= self.until
    }
}

/// "1 update", "48 updates".
fn updates(n: i64) -> String {
    if n == 1 {
        "1 update".into()
    } else {
        format!("{n} updates")
    }
}

/// Why it paused or ended, as its line says it to the person: the instance's first
/// sentence, which it words for the agent, as part of a line. "Your person stopped it."
/// is "you stopped it"; "It failed 3 updates in a row." is "it failed 3 updates in a
/// row". Nothing for a pause the person asked for, or a time that was up, which the line
/// says already.
pub fn why_words(why: &str) -> String {
    let first = why
        .split(". ")
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('.');
    if first.is_empty() || first == "Paused" || first == "Its time was up" {
        return String::new();
    }
    if let Some(rest) = first.strip_prefix("Your person ") {
        return format!("you {rest}");
    }
    let mut c = first.chars();
    match c.next() {
        Some(f) => f.to_lowercase().chain(c).collect(),
        None => String::new(),
    }
}

/// The thread mark at the start of a live view's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Live: it waves, slowly.
    Wave,
    /// Updating: it waves faster.
    Fast,
    /// Its last update failed: a warning in its place.
    Warn,
    /// Paused or ended: it lies flat.
    Flat,
}

/// A live view's line: its mark, its words (each with whether it warns), its controls,
/// and what pointing at it tells (why its last update failed).
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub mark: Mark,
    pub parts: Vec<(String, bool)>,
    pub acts: Vec<Act>,
    pub tip: Option<String>,
}

/// What the person can do to a live view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    UpdateNow,
    Renew,
    Pause,
    Resume,
    Stop,
}

impl Act {
    pub fn title(self) -> &'static str {
        match self {
            Act::UpdateNow => "Update now",
            Act::Renew => "Renew",
            Act::Pause => "Pause",
            Act::Resume => "Resume",
            Act::Stop => "Stop",
        }
    }

    /// The command it sends (protocol.md, "Live views").
    pub fn command(self) -> &'static str {
        match self {
            Act::UpdateNow => "live.run",
            Act::Renew => "live.renew",
            Act::Pause => "live.pause",
            Act::Resume => "live.resume",
            Act::Stop => "live.stop",
        }
    }

    /// A short name, for element ids.
    pub fn key(self) -> &'static str {
        match self {
            Act::UpdateNow => "run",
            Act::Renew => "renew",
            Act::Pause => "pause",
            Act::Resume => "resume",
            Act::Stop => "stop",
        }
    }
}

/// One of the person's live views, as `live.list` gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub live: Live,
    pub view: String,
    pub message: String,
    pub conversation: String,
    pub title: String,
    pub agent: String,
    pub agent_name: String,
    /// Its script, or its prompt.
    pub does: String,
    /// What it updates on besides a clock, in words.
    pub on: String,
    /// When it next updates, Unix ms, or 0.
    pub next: i64,
    pub started: i64,
    /// What its agent's turns cost.
    pub tokens: i64,
}

impl Listed {
    fn of(v: &Value) -> Option<Listed> {
        Some(Listed {
            live: Live::of(v)?,
            view: s(v, "view"),
            message: s(v, "message"),
            conversation: s(v, "conversation"),
            title: s(v, "title"),
            agent: s(v, "agent"),
            agent_name: s(v, "agent_name"),
            does: s(v, "does"),
            on: s(v, "on"),
            next: int(v, "next"),
            started: int(v, "started"),
            tokens: int(v, "tokens"),
        })
    }

    /// The line under its title in the list: whose it is, and how it stands.
    pub fn sub(&self, clock: &dyn Fn(i64) -> String) -> String {
        let how = match self.live.state {
            State::Live => self.live.ends.clone(),
            State::Paused => {
                let why = why_words(&self.live.why);
                if why.is_empty() {
                    "paused".into()
                } else {
                    format!("paused · {why}")
                }
            }
            State::Ended if self.live.ended > 0 => format!("ended at {}", clock(self.live.ended)),
            State::Ended => "ended".into(),
        };
        [self.agent_name.as_str(), how.as_str()]
            .iter()
            .filter(|w| !w.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

#[derive(Default)]
pub struct Lives {
    /// The person's live views, newest first, once `live.list` answered, kept so by
    /// `live.changed`.
    pub list: Option<Vec<Listed>>,
    /// The views updating now, by their message and view.
    updating: HashSet<(String, String)>,
    /// Why the last command was refused.
    pub refused: Option<String>,
    /// Whether the view in the chat's header is open under it.
    pub header_open: bool,
    /// The live view open on the Routines page, by its routine's id.
    pub picked: Option<String>,
    /// Whether `live.list` was asked for on this connection.
    asked: bool,
}

impl Lives {
    /// The live view `id` in the list.
    pub fn get(&self, id: &str) -> Option<&Listed> {
        self.list.iter().flatten().find(|l| l.live.id == id)
    }
}

impl Model {
    /// Asks for the person's live views (`live.list`), for the Routines page.
    pub fn load_lives(&mut self) -> Value {
        let id = self.id(LIST);
        json!({"t": "cmd", "id": id, "name": "live.list"})
    }

    /// `live.list`, once a connection, for the page that lists them: none once it's been
    /// asked for.
    pub fn lives_wanted(&mut self) -> Option<Value> {
        if self.lives.asked || self.conn != Some(super::Conn::Live) {
            return None;
        }
        self.lives.asked = true;
        Some(self.load_lives())
    }

    /// The connection is back: the list is asked for again, and what was updating isn't.
    pub(super) fn lives_synced(&mut self) {
        self.lives.asked = false;
        self.lives.updating.clear();
    }

    /// `act` on the live view `id` (its routine's id): renewed for what it lasted when
    /// it was made, paused, resumed, stopped or updated now.
    pub fn live_do(&mut self, id: &str, act: Act) -> Value {
        self.lives.refused = None;
        let cmd = self.id(DO);
        json!({"t": "cmd", "id": cmd, "name": act.command(), "args": {"id": id}})
    }

    /// The answer to `live.list` or a command, when `id` is one of theirs.
    pub(super) fn take_live_answer(&mut self, id: &str, f: &Value) -> bool {
        if id.starts_with(LIST) {
            if let Some(Value::Array(list)) = f.pointer("/value/lives") {
                let mut list: Vec<Listed> = list.iter().filter_map(Listed::of).collect();
                list.sort_by_key(|l| std::cmp::Reverse(l.started));
                self.lives.list = Some(list);
            }
            return true;
        }
        if !id.starts_with(DO) {
            return false;
        }
        if let Some(e) = f.get("error") {
            self.lives.refused = Some(s(e, "message"));
        } else if let Some(l) = f.pointer("/value/live") {
            self.lives_take(l);
        }
        true
    }

    /// A live view changed (`live.changed`): made, updated, failed, paused, resumed,
    /// renewed or ended. Its update is over, its badge changes wherever its view is,
    /// and the list has it so.
    pub(super) fn live_changed(&mut self, f: &Value) {
        if let Some(l) = f.get("live") {
            self.lives_take(l);
        }
    }

    fn lives_take(&mut self, l: &Value) {
        let Some(item) = Listed::of(l) else {
            return;
        };
        self.lives
            .updating
            .remove(&(item.message.clone(), item.view.clone()));
        let badge = Arc::new(item.live.clone());
        let change = |blocks: &mut [Block]| {
            for b in blocks.iter_mut() {
                let Some(v) = b.view.as_ref().filter(|v| v.id == item.view) else {
                    continue;
                };
                if v.live.as_deref() != Some(&*badge) {
                    b.view = Some(Arc::new(v.with_live(Some(badge.clone()))));
                }
            }
        };
        for m in self.messages.iter_mut().filter(|m| m.id == item.message) {
            change(&mut m.blocks);
        }
        for p in self
            .pins
            .iter_mut()
            .filter(|p| p.message.id == item.message)
        {
            change(&mut p.message.blocks);
        }
        if let Some(blocks) = self.live.get_mut(&item.message) {
            change(blocks);
        }
        if let Some(list) = self.lives.list.as_mut() {
            match list.iter_mut().find(|x| x.live.id == item.live.id) {
                Some(x) => {
                    // live.changed and a command's answer have the same fields as the
                    // list; what one leaves out stays as it was.
                    let does = if item.does.is_empty() {
                        x.does.clone()
                    } else {
                        item.does.clone()
                    };
                    *x = Listed { does, ..item };
                }
                None => list.insert(0, item),
            }
        }
    }

    /// An update of a live view started (the `live` frame): its line says so until the
    /// view or its badge changes.
    pub(super) fn live_frame(&mut self, f: &Value) -> bool {
        if f.get("updating").and_then(Value::as_bool) != Some(true) {
            return false;
        }
        self.lives.updating.insert((s(f, "message"), s(f, "view")));
        true
    }

    /// A message came again, its views as they are now: none of them is updating.
    pub(super) fn lives_message_came(&mut self, message: &str) {
        self.lives.updating.retain(|(m, _)| m != message);
    }

    /// The views updating now, marked so in the messages the chat shows.
    pub(super) fn place_updating(&self, out: &mut [Message]) {
        if self.lives.updating.is_empty() {
            return;
        }
        for m in out.iter_mut() {
            for b in m.blocks.iter_mut() {
                let Some(v) = b.view.as_ref() else {
                    continue;
                };
                let on = self.lives.updating.contains(&(m.id.clone(), v.id.clone()));
                if on && v.live.as_ref().is_some_and(|l| !l.updating) {
                    b.view = Some(Arc::new(v.with_updating(true)));
                }
            }
        }
    }
}

/// The view in a chat's header (protocol.md, "Live views", `header`): the message it's
/// in, and the view.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub message: String,
    pub view: Arc<View>,
}

/// Where the live views in a chat's messages show: each one that follows the chat is
/// taken out of its message, which keeps a line in its place, and given back as a row
/// of its own for the chat's bottom, in order; the newest one pinned at the top is
/// taken out too, for the header. Only one copy of a view is ever drawn.
pub fn placed(messages: &mut [Message]) -> (Vec<Message>, Option<Header>) {
    let mut header: Option<(usize, usize)> = None;
    for (i, m) in messages.iter().enumerate() {
        if m.queued || m.deleted {
            continue;
        }
        for (j, b) in m.blocks.iter().enumerate() {
            let at = b
                .view
                .as_ref()
                .and_then(|v| v.live.as_ref())
                .map(|l| l.at());
            if b.kind == "view" && at == Some(Placement::Header) {
                header = Some((i, j));
            }
        }
    }
    // The newest time any of them shows, so a following view's row brings no time line.
    let newest = messages
        .iter()
        .map(|m| m.at)
        .filter(|&at| at > 0 && at != i64::MAX)
        .max()
        .unwrap_or(0);
    let mut follow = Vec::new();
    let mut top = None;
    for (i, m) in messages.iter_mut().enumerate() {
        if m.queued || m.deleted {
            continue;
        }
        for j in 0..m.blocks.len() {
            let b = &m.blocks[j];
            let Some(v) = b.view.clone() else {
                continue;
            };
            let at = v.live.as_ref().map(|l| l.at());
            if b.kind != "view" {
                continue;
            }
            if at == Some(Placement::Follow) {
                let mut block = b.clone();
                block.fit = Fit::Across;
                follow.push(Message {
                    id: format!("{}{FOLLOW}", m.id),
                    at: if newest > 0 { newest } else { m.at },
                    blocks: vec![block],
                    live: false,
                    queued: false,
                    from_agent: None,
                    routine: String::new(),
                    routine_name: String::new(),
                    deleted: false,
                    pinned: false,
                    mentions: Vec::new(),
                    sources: Vec::new(),
                    links: Default::default(),
                    cards: Default::default(),
                    threads: Default::default(),
                    status: "done".into(),
                    reply: None,
                    routed: None,
                    learned: Vec::new(),
                    answers: false,
                    via: None,
                    sent_to: None,
                    ..m.clone()
                });
            } else if header == Some((i, j)) {
                top = Some(Header {
                    message: m.id.clone(),
                    view: v.clone(),
                });
            } else {
                continue;
            }
            let b = &mut m.blocks[j];
            b.kind = FOLDED.into();
            b.fit = Fit::Across;
        }
    }
    (follow, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(ms: i64) -> String {
        // Minutes after midnight, for the tests: 14:05 is 845 minutes.
        let m = ms / 60_000;
        format!("{:02}:{:02}", m / 60 % 24, m % 60)
    }

    const T: i64 = 845 * 60_000; // 14:05

    fn badge(extra: Value) -> Live {
        let mut v = json!({"id": "rt_1", "state": "live", "kind": "script", "every": 1,
            "until": 1320 * 60_000, "count": 48, "placement": "inline",
            "runs": "A script, every 1 min", "ends": "until 22:00"});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        Live::of(&v).unwrap()
    }

    fn words(l: &Line) -> String {
        l.parts
            .iter()
            .map(|(w, _)| w.as_str())
            .collect::<Vec<_>>()
            .join(" · ")
    }

    #[test]
    fn a_live_views_line_says_when_it_updated_and_until_when() {
        let l = badge(json!({"updated": T - 2 * 60_000}));
        let line = l.line(T, &clock);
        assert_eq!(words(&line), "Live · updated 2 min ago · until 22:00");
        assert_eq!(line.mark, Mark::Wave);
        assert_eq!(line.acts, vec![Act::Renew, Act::Pause, Act::Stop]);
        // Before its first update, it says only until when.
        assert_eq!(
            words(&badge(json!({})).line(T, &clock)),
            "Live · until 22:00"
        );
    }

    #[test]
    fn updating_and_a_failed_update_say_so_and_keep_the_last_data() {
        let mut l = badge(json!({"updated": T - 3 * 60_000}));
        l.updating = true;
        let line = l.line(T, &clock);
        assert_eq!(
            (words(&line), line.mark),
            ("Live · updating… · until 22:00".into(), Mark::Fast)
        );
        let l = badge(json!({"updated": 842 * 60_000, "failed": T, "failures": 1,
            "error": "the board is down\n    at line 1:12\n    at the start:76"}));
        let line = l.line(T, &clock);
        assert_eq!(
            words(&line),
            "Live · couldn't update at 14:05 · showing 14:02 · until 22:00"
        );
        assert!(line.parts[1].1, "the failure is in the warning's colour");
        assert_eq!(line.mark, Mark::Warn);
        assert_eq!(line.tip.as_deref(), Some("the board is down"));
        assert_eq!(line.acts, vec![Act::UpdateNow, Act::Pause, Act::Stop]);
    }

    #[test]
    fn paused_and_ended_views_say_why_and_offer_what_they_can_do() {
        let l = badge(
            json!({"state": "paused", "why": "It failed 3 updates in a row.", "failures": 3,
            "updated": 842 * 60_000, "error": "x"}),
        );
        let line = l.line(T, &clock);
        assert_eq!(
            words(&line),
            "Paused · it failed 3 updates in a row · showing 14:02 · until 22:00"
        );
        assert_eq!(
            (line.mark, line.acts.clone()),
            (Mark::Flat, vec![Act::Resume, Act::Stop])
        );
        // Paused by the person: when it last updated.
        let l = badge(json!({"state": "paused", "why": "Paused.", "updated": 842 * 60_000}));
        assert_eq!(
            words(&l.line(T, &clock)),
            "Paused · updated 14:02 · until 22:00"
        );
        // Past its time it can't be resumed, only renewed.
        let l = badge(json!({"state": "paused", "until": T - 1}));
        assert_eq!(l.acts(T), vec![Act::Renew, Act::Stop]);
        let l = badge(
            json!({"state": "ended", "ended": 1320 * 60_000, "why": "Its time was up.", "ends": "ended"}),
        );
        let line = l.line(T, &clock);
        assert_eq!(words(&line), "Ended at 22:00 · 48 updates");
        assert_eq!(line.acts, vec![Act::Renew]);
        let l = badge(
            json!({"state": "ended", "ended": T, "why": "Your person stopped it.", "count": 1}),
        );
        assert_eq!(
            words(&l.line(T, &clock)),
            "Ended at 14:05 · you stopped it · 1 update"
        );
    }

    #[test]
    fn why_reads_as_part_of_a_line() {
        assert_eq!(
            why_words("Your person wrote in the chat."),
            "you wrote in the chat"
        );
        assert_eq!(
            why_words("It has had its 24 turns. Renew it to go on."),
            "it has had its 24 turns"
        );
        assert_eq!(why_words("Its agent paused it."), "its agent paused it");
        assert_eq!(why_words("Paused."), "");
        assert_eq!(why_words(""), "");
    }

    #[test]
    fn the_menu_has_update_now_while_live() {
        assert_eq!(
            badge(json!({})).menu(T),
            vec![Act::UpdateNow, Act::Renew, Act::Pause, Act::Stop]
        );
        assert_eq!(
            badge(json!({"state": "paused"})).menu(T),
            vec![Act::Resume, Act::Renew, Act::Stop]
        );
        assert_eq!(Act::UpdateNow.command(), "live.run");
    }

    fn live_view(id: &str, placement: &str, state: &str) -> Value {
        json!({"id": id, "v": 1, "title": "Phase 6", "rev": 1, "tree": {"t": "text", "id": "n0", "runs": [{"text": "2 of 5"}]},
            "live": {"id": format!("rt_{id}"), "state": state, "placement": placement, "ends": "until 22:00"}})
    }

    fn chat(m: &mut Model, views: &[Value]) {
        let shown = json!({"id": "msg_1", "role": "agent", "at": 1000, "blocks":
            views.iter().map(|v| json!({"kind": "view", "view": v})).collect::<Vec<_>>()});
        let msg = m.message_of(&shown);
        m.messages.push(msg);
        let later = json!({"id": "msg_2", "role": "person", "at": 5000, "blocks": [{"kind": "text", "text": "and the bench?"}]});
        let msg = m.message_of(&later);
        m.messages.push(msg);
    }

    #[test]
    fn a_view_that_follows_the_chat_is_drawn_once_at_its_bottom() {
        let mut m = Model::new();
        chat(
            &mut m,
            &[
                live_view("p6", "follow", "live"),
                live_view("other", "inline", "live"),
            ],
        );
        let mut shown = m.messages.clone();
        let (follow, header) = placed(&mut shown);
        assert!(header.is_none());
        assert_eq!(follow.len(), 1);
        assert_eq!(follow[0].id, format!("msg_1{FOLLOW}"));
        assert_eq!(real_message(&follow[0].id), "msg_1");
        assert!(is_follow(&follow[0].id));
        assert_eq!(follow[0].at, 5000, "no time line over it");
        assert_eq!(follow[0].blocks[0].view.as_ref().unwrap().id, "p6");
        // Its message keeps a line in its place; the inline one stays.
        assert_eq!(shown[0].blocks[0].kind, FOLDED);
        assert_eq!(shown[0].blocks[1].kind, "view");
        // Ended, it's back in its place.
        let mut m = Model::new();
        chat(&mut m, &[live_view("p6", "follow", "ended")]);
        let mut shown = m.messages.clone();
        let (follow, _) = placed(&mut shown);
        assert!(follow.is_empty());
        assert_eq!(shown[0].blocks[0].kind, "view");
    }

    #[test]
    fn the_newest_view_pinned_at_the_top_is_in_the_header() {
        let mut m = Model::new();
        chat(
            &mut m,
            &[
                live_view("old", "header", "paused"),
                live_view("p6", "header", "live"),
            ],
        );
        let mut shown = m.messages.clone();
        let (_, header) = placed(&mut shown);
        let header = header.unwrap();
        assert_eq!(
            (header.message.as_str(), header.view.id.as_str()),
            ("msg_1", "p6")
        );
        assert_eq!(
            shown[0].blocks[0].kind, "view",
            "only the newest goes to the top"
        );
        assert_eq!(shown[0].blocks[1].kind, FOLDED);
    }

    #[test]
    fn the_updating_frame_and_live_changed_reach_the_views_line() {
        let mut m = Model::new();
        chat(&mut m, &[live_view("p6", "inline", "live")]);
        assert!(m.take(&json!({"t": "live", "id": "rt_p6", "conversation": "c_1", "message": "msg_1", "view": "p6", "updating": true})));
        let shown = m.shown();
        let v = shown[0].blocks[0].view.clone().unwrap();
        assert!(v.live.as_ref().unwrap().updating);
        // live.changed ends it, with the badge it gives.
        m.take(&json!({"t": "event", "kind": "live.changed", "live": {"id": "rt_p6", "state": "live",
            "placement": "inline", "view": "p6", "message": "msg_1", "count": 3, "updated": 9000, "ends": "until 22:00"}}));
        let shown = m.shown();
        let l = shown[0].blocks[0]
            .view
            .clone()
            .unwrap()
            .live
            .clone()
            .unwrap();
        assert!(!l.updating);
        assert_eq!((l.count, l.updated), (3, 9000));
        // A message.updated with the view ends it too.
        m.take(&json!({"t": "live", "message": "msg_1", "view": "p6", "updating": true}));
        m.take(&json!({"t": "event", "kind": "message.updated", "conversation": "", "message": {"id": "msg_1"}}));
        assert!(m.lives.updating.is_empty());
    }

    #[test]
    fn the_list_comes_from_live_list_and_keeps_up_with_live_changed() {
        let mut m = Model::new();
        let ask = m.load_lives();
        assert_eq!(ask["name"], "live.list");
        let id = ask["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "value": {"lives": [
            {"id": "rt_a", "state": "live", "view": "a", "message": "msg_1", "title": "Phase 6", "agent_name": "Casper",
             "ends": "until 22:00", "started": 2, "does": "return {}"},
            {"id": "rt_b", "state": "ended", "view": "b", "message": "msg_2", "title": "Build", "agent_name": "Casper",
             "ended": T, "started": 1}]}}));
        let list = m.lives.list.clone().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].sub(&clock), "Casper · until 22:00");
        assert_eq!(list[1].sub(&clock), "Casper · ended at 14:05");
        // Stopped from here: the answer changes it, keeping what it runs.
        let stop = m.live_do("rt_a", Act::Stop);
        assert_eq!(
            (stop["name"].as_str(), stop["args"]["id"].as_str()),
            (Some("live.stop"), Some("rt_a"))
        );
        m.take(&json!({"t": "result", "id": stop["id"], "value": {"live": {"id": "rt_a", "state": "ended",
            "view": "a", "message": "msg_1", "title": "Phase 6", "agent_name": "Casper", "started": 2}}}));
        let a = m.lives.get("rt_a").unwrap();
        assert_eq!((a.live.state, a.does.as_str()), (State::Ended, "return {}"));
        // A new one comes first.
        m.take(&json!({"t": "event", "kind": "live.changed", "live": {"id": "rt_c", "state": "live", "view": "c",
            "message": "msg_3", "title": "Queue", "started": 3}}));
        assert_eq!(m.lives.list.as_ref().unwrap()[0].live.id, "rt_c");
        // A refusal is said.
        let run = m.live_do("rt_b", Act::UpdateNow);
        m.take(&json!({"t": "result", "id": run["id"], "error": {"code": "refused", "message": "It isn't live."}}));
        assert_eq!(m.lives.refused.as_deref(), Some("It isn't live."));
    }
}
