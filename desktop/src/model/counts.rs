//! Usage counts (docs/updates.md, "Usage counts"): whether the instance sends loom.rip its daily
//! counts, which its owner decides once, and what it sends. The instance keeps the choice,
//! sends the reports and says how they stand (`instance.counts`, and the `counts` frame
//! when the choice changes or a report goes); `welcome`'s `counts_ask` says the owner
//! hasn't answered yet, so the app asks: as a step of making the first agent, or as a card
//! in the sidebar. This keeps what the instance said and whether What's sent is open.

use serde_json::{json, Value};

use super::{s, when_sent, Model};

const GET: &str = "app.counts";
/// The command, which a server older than 0.7.1 doesn't have.
pub const COMMAND: &str = "instance.counts";

/// One report: the bytes it is, the UTC day it counts, and when it went (or goes).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub body: String,
    pub day: String,
    /// Unix ms: when it went, for the last; when it goes at the earliest, for the next.
    pub at: i64,
    /// Whether loom.rip took it (the last only).
    pub sent: bool,
    /// Why it didn't go, or empty.
    pub why: String,
}

impl Report {
    fn of(v: &Value) -> Option<Report> {
        if !v.is_object() {
            return None;
        }
        Some(Report {
            body: s(v, "body"),
            day: s(v, "day"),
            at: v.get("at").and_then(Value::as_i64).unwrap_or(0),
            sent: v.get("sent").and_then(Value::as_bool) == Some(true),
            why: s(v, "why"),
        })
    }
}

/// How usage counts stand on this server.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// What the owner said: yes, no, or nothing yet.
    pub on: Option<bool>,
    /// Whether this person may change it: the owner.
    pub may: bool,
    pub last: Option<Report>,
    pub next: Option<Report>,
    /// The owner hasn't answered, so the app asks them.
    pub ask: bool,
    /// What's sent is open over the window.
    pub open: bool,
}

impl Counts {
    /// The line under See exactly what's sent: when the last report went.
    pub fn last_line(&self, now: chrono::DateTime<chrono::Local>) -> Option<String> {
        let last = self.last.as_ref()?;
        let when = when_sent(last.at, now);
        Some(if last.sent {
            format!("Last sent {}", lower_yesterday(&when))
        } else {
            format!("Last one didn't go {}", lower_yesterday(&when))
        })
    }

    /// What's sent's line beside the last report: when it went, or why it didn't.
    pub fn last_said(&self, now: chrono::DateTime<chrono::Local>) -> String {
        let Some(last) = self.last.as_ref() else {
            return "Nothing sent yet".into();
        };
        let when = lower_yesterday(&when_sent(last.at, now));
        if last.sent {
            format!("Sent {when} to loom.rip")
        } else if last.why.is_empty() {
            format!("Didn't go {when}")
        } else {
            format!("Didn't go {when}: {}", last.why)
        }
    }

    /// What's sent's line beside the next report: when it goes, or that it doesn't while
    /// this is off.
    pub fn next_said(&self, now: chrono::DateTime<chrono::Local>) -> String {
        let Some(next) = self.next.as_ref() else {
            return String::new();
        };
        if self.on != Some(true) {
            return "Only sent if this is on".into();
        }
        if next.at <= now.timestamp_millis() {
            return "Going now".into();
        }
        format!(
            "Today's so far, sent after {}",
            lower_yesterday(&when_sent(next.at, now))
        )
    }
}

/// "Yesterday 14:05" in the middle of a line.
fn lower_yesterday(when: &str) -> String {
    match when.strip_prefix("Yesterday") {
        Some(rest) => format!("yesterday{rest}"),
        None => when.to_string(),
    }
}

impl Model {
    /// What `welcome` says: whether the owner still has to be asked.
    pub(super) fn counts_welcome(&mut self, f: &Value) {
        self.counts.ask = f.get("counts_ask").and_then(Value::as_bool) == Some(true);
    }

    /// How they stand, from `instance.counts`' answer or a `counts` frame.
    pub(super) fn counts_came(&mut self, v: &Value) {
        let on = v.get("on").and_then(Value::as_bool);
        self.counts.on = on;
        self.counts.may = v.get("may").and_then(Value::as_bool) == Some(true);
        self.counts.last = v.get("last").and_then(Report::of);
        self.counts.next = v.get("next").and_then(Report::of);
        if on.is_some() {
            self.counts.ask = false;
        }
    }

    /// Asks how usage counts stand.
    pub fn load_counts(&mut self) -> Value {
        let id = self.id(GET);
        json!({"t": "cmd", "id": id, "name": COMMAND, "args": {}})
    }

    /// The owner's yes or no. It shows at once, and the question goes.
    pub fn set_counts(&mut self, on: bool) -> Value {
        self.counts.on = Some(on);
        self.counts.ask = false;
        let id = self.id(GET);
        json!({"t": "cmd", "id": id, "name": COMMAND, "args": {"on": on}})
    }

    /// Opens What's sent, asking for the newest.
    pub fn open_counts(&mut self) -> Value {
        self.counts.open = true;
        self.load_counts()
    }

    pub(super) fn counts_result(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with(GET) {
            return false;
        }
        if self.lacks_command(COMMAND, f) {
            // An older server: This server leaves Usage counts out, quietly.
            self.counts.open = false;
        } else if let Some(e) = f.get("error") {
            self.notices.push(s(e, "message"));
        } else if let Some(v) = f.get("value") {
            self.counts_came(v);
        }
        true
    }

    /// Whether This server shows Usage counts: not on a server without them.
    pub fn shows_counts(&self) -> bool {
        self.has_command(COMMAND)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const BODY: &str = r#"{"v":1,"day":"2026-12-03","version":"0.7.1","os":"linux","kind":"desktop","counts":{"agents":4,"messages":"10-49","views":3,"routines":12}}"#;

    fn at(y: i32, m: u32, d: u32, h: u32, min: u32) -> chrono::DateTime<chrono::Local> {
        chrono::Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
    }

    #[test]
    fn the_owner_is_asked_until_they_answer() {
        let mut m = Model::new();
        m.counts_welcome(&json!({"t": "welcome", "counts_ask": true}));
        assert!(m.counts.ask);
        let f = m.set_counts(false);
        assert_eq!(f["name"], "instance.counts");
        assert_eq!(f["args"]["on"], false);
        assert!(!m.counts.ask);
        assert_eq!(m.counts.on, Some(false));
        // Answered on another device: the frame takes the question away here too.
        m.counts_welcome(&json!({"t": "welcome", "counts_ask": true}));
        m.counts_came(&json!({"t": "counts", "on": true, "may": true}));
        assert!(!m.counts.ask);
        // A welcome without it doesn't ask.
        m.counts_welcome(&json!({"t": "welcome"}));
        assert!(!m.counts.ask);
    }

    #[test]
    fn whats_sent_shows_the_bytes_the_instance_kept() {
        let mut m = Model::new();
        let sent = at(2026, 12, 4, 1, 2).timestamp_millis();
        let next = at(2026, 12, 5, 0, 30).timestamp_millis();
        let f = json!({"t": "result", "id": "app.counts_1", "value": {
            "on": true, "may": true,
            "last": {"body": BODY, "day": "2026-12-03", "at": sent, "sent": true},
            "next": {"body": BODY.replace("12-03", "12-04"), "day": "2026-12-04", "at": next},
        }});
        assert!(m.counts_result("app.counts_1", &f));
        let c = &m.counts;
        assert_eq!(c.last.as_ref().unwrap().body, BODY);
        let now = at(2026, 12, 4, 9, 0);
        assert_eq!(c.last_said(now), "Sent 01:02 to loom.rip");
        assert_eq!(c.last_line(now).unwrap(), "Last sent 01:02");
        assert_eq!(c.next_said(now), "Today's so far, sent after 5 Dec 00:30");
        assert_eq!(
            c.last_said(at(2026, 12, 5, 9, 0)),
            "Sent yesterday 01:02 to loom.rip"
        );
    }

    // A 0.7.1 app on a 0.7.0 server: This server opened, asked, and the server didn't
    // have the command. Nothing's said, and the page leaves Usage counts out.
    #[test]
    fn a_server_without_counts_leaves_them_out_quietly() {
        let mut m = Model::new();
        m.take(&json!({"t": "welcome", "version": 1, "user": "u_1", "device": "d_1", "seq": 0}));
        assert!(m.shows_counts());
        let asked = m.load_counts();
        let id = asked["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": false, "error": {
            "code": "unknown_command", "message": "Version 1 has no command instance.counts."}}));
        assert!(m.notices.is_empty(), "{:?}", m.notices);
        assert!(!m.shows_counts());
        // Any other refusal is still said.
        let asked = m.set_counts(true);
        let id = asked["id"].as_str().unwrap().to_string();
        m.take(&json!({"t": "result", "id": id, "ok": false, "error": {
            "code": "not_allowed", "message": "Only the owner says."}}));
        assert_eq!(m.notices, vec!["Only the owner says.".to_string()]);
        // Updated and connected again, it shows.
        m.take(&json!({"t": "welcome", "version": 1, "user": "u_1", "device": "d_1", "seq": 0}));
        assert!(m.shows_counts());
    }

    #[test]
    fn a_report_that_didnt_go_says_why() {
        let mut m = Model::new();
        m.counts_came(&json!({"on": false, "may": false,
            "last": {"body": BODY, "day": "2026-12-03", "at": at(2026, 12, 4, 1, 2).timestamp_millis(), "sent": false, "why": "loom.rip answered 503"},
            "next": {"body": BODY, "day": "2026-12-04", "at": 0}}));
        let now = at(2026, 12, 4, 9, 0);
        assert_eq!(
            m.counts.last_said(now),
            "Didn't go 01:02: loom.rip answered 503"
        );
        assert_eq!(m.counts.next_said(now), "Only sent if this is on");
        assert!(!m.counts.may);
        let none = Counts::default();
        assert_eq!(none.last_said(now), "Nothing sent yet");
        assert_eq!(none.last_line(now), None);
    }
}
