//! A server older than the app (protocol.md, "A newer app, an older server"). An app
//! updates before the server it reaches can, and a command that server doesn't have yet
//! is refused with `unknown_command`. For what's optional, such as Usage counts on This
//! server, the app notes the command, says nothing, and leaves out what needs it; it
//! asks again once it connects anew, since the server may have been updated in between.
//! Any other refusal is said as it always was.

use serde_json::Value;

use super::{s, Model};

impl Model {
    /// Whether `f`, the answer to the command `name`, says this server doesn't have it.
    /// It's noted, so what needs it is left out.
    pub(super) fn lacks_command(&mut self, name: &str, f: &Value) -> bool {
        let unknown = f
            .get("error")
            .is_some_and(|e| s(e, "code") == "unknown_command");
        if unknown {
            self.lacking.insert(name.to_string());
        }
        unknown
    }

    /// Whether this server has the command `name`, as far as the app knows.
    pub fn has_command(&self, name: &str) -> bool {
        !self.lacking.contains(name)
    }

    /// A new connection: the server may have been updated since, so nothing is lacking
    /// until it says so again.
    pub(super) fn older_welcome(&mut self) {
        self.lacking.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_unknown_command_counts_as_lacking() {
        let mut m = Model::new();
        let refused = json!({"error": {"code": "not_allowed", "message": "No."}});
        assert!(!m.lacks_command("instance.counts", &refused));
        assert!(!m.lacks_command("instance.counts", &json!({"value": {}})));
        assert!(m.has_command("instance.counts"));
        let unknown = json!({"error": {"code": "unknown_command", "message": "Version 1 has no command instance.counts."}});
        assert!(m.lacks_command("instance.counts", &unknown));
        assert!(!m.has_command("instance.counts"));
        assert!(m.has_command("scripts.get"));
        // Connected again, it's asked again.
        m.take(&json!({"t": "welcome", "version": 1, "user": "u_1", "device": "d_1", "seq": 0}));
        assert!(m.has_command("instance.counts"));
    }
}
