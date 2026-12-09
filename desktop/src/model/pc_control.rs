//! The mouse and keys on the person's PCs (LOO-858, docs/accounts.md, "The mouse and
//! keys"), as the app shows them: who has them on each of the person's PCs, which every
//! app hears from the instance as `control.state`, for the chat header's Using Desk PC
//! and Stop; and on this PC, what the core says the ring shows (`core.control`). The
//! core decides all of it; this keeps what it said.

use serde_json::{json, Value};

/// Who has the mouse and keys on one of the person's PCs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub device: String,
    pub device_name: String,
    pub agent: String,
    /// The app they're in, or "" for all of the PC.
    pub app: String,
    /// The person is using it themselves, so the agent waits.
    pub paused: bool,
}

/// What the ring on this PC's screen shows, as the core says it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ring {
    pub agent: String,
    pub app: String,
    /// Round the whole screen, not one window.
    pub all: bool,
    /// The window it's round, as the system names it, or "".
    pub window: String,
    pub paused: bool,
}

#[derive(Default)]
pub struct PcControl {
    pub held: Vec<Held>,
    /// On this PC: the ring, while an agent has its mouse and keys.
    pub ring: Option<Ring>,
}

fn s(f: &Value, k: &str) -> String {
    f.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

impl PcControl {
    /// The instance's `control.state`: who has a PC's mouse and keys now, or no one.
    pub fn state(&mut self, f: &Value) {
        let device = s(f, "device");
        self.held.retain(|h| h.device != device);
        let agent = s(f, "agent");
        if agent.is_empty() {
            return;
        }
        self.held.push(Held {
            device,
            device_name: s(f, "device_name"),
            agent,
            app: s(f, "app"),
            paused: f.get("paused").and_then(Value::as_bool).unwrap_or(false),
        });
    }

    /// The core's `core.control`: what the ring on this PC shows, or none.
    pub fn ring(&mut self, f: &Value) {
        self.ring = f
            .get("on")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            .then(|| Ring {
                agent: s(f, "agent"),
                app: s(f, "app"),
                all: f.get("all").and_then(Value::as_bool).unwrap_or(false),
                window: s(f, "window"),
                paused: f.get("paused").and_then(Value::as_bool).unwrap_or(false),
            });
    }

    /// The PC `agent` has the mouse and keys on, for its chat's header.
    pub fn of_agent(&self, agent: &str) -> Option<&Held> {
        self.held.iter().find(|h| h.agent == agent)
    }

    /// Stop, from this app, for the agent on the PC `device`.
    pub fn stop(device: &str) -> Value {
        json!({"t": "cmd", "id": format!("app.control_stop.{device}"), "name": "control.stop", "args": {"device": device}})
    }

    /// The ring's Resume and Stop, to this PC's core.
    pub fn resume() -> Value {
        json!({"t": "control.resume"})
    }

    pub fn stop_here() -> Value {
        json!({"t": "control.stop"})
    }

    /// The header's words: "Using Desk PC", or that it waits while the person uses it.
    pub fn header_words(h: &Held) -> String {
        if h.paused {
            format!("Waiting on {}", h.device_name)
        } else {
            format!("Using {}", h.device_name)
        }
    }

    /// The ring's label: the agent's name, or that it waits.
    pub fn label_words(name: &str, ring: &Ring) -> String {
        if ring.paused {
            format!("{name} waits")
        } else {
            name.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_who_has_each_pc_and_what_the_ring_shows() {
        let mut c = PcControl::default();
        c.state(&json!({"t": "control.state", "device": "d_1", "device_name": "Desk PC", "agent": "a_1", "app": "Microsoft Excel", "paused": false}));
        let h = c.of_agent("a_1").cloned().unwrap();
        assert_eq!(PcControl::header_words(&h), "Using Desk PC");
        c.state(&json!({"t": "control.state", "device": "d_1", "device_name": "Desk PC", "agent": "a_1", "app": "", "paused": true}));
        assert_eq!(c.held.len(), 1);
        assert_eq!(
            PcControl::header_words(c.of_agent("a_1").unwrap()),
            "Waiting on Desk PC"
        );
        c.state(&json!({"t": "control.state", "device": "d_1", "agent": ""}));
        assert!(c.of_agent("a_1").is_none());
        c.ring(&json!({"t": "core.control", "on": true, "agent": "a_1", "app": "Microsoft Excel", "all": false, "window": "0x10", "paused": true}));
        let r = c.ring.clone().unwrap();
        assert_eq!(
            (r.window.as_str(), PcControl::label_words("Juniper", &r)),
            ("0x10", "Juniper waits".to_string())
        );
        c.ring(&json!({"t": "core.control", "on": false}));
        assert!(c.ring.is_none());
        assert_eq!(PcControl::stop("d_1")["name"], "control.stop");
    }
}
