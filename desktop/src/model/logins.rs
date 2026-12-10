//! Signing a brain in (docs/agents-that-do-things.md, "Signing a brain in"): how each agent program is signed
//! in on the instance's computer, the accounts it finds there to pick from, and the
//! program's own sign-in, which the instance runs (`server/logins.calx`). This takes in
//! what `acp.list` and `login.updated` say and sends the owner's picks.

use serde_json::{json, Value};

use super::{s, Model};

/// How a program is signed in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    SignedIn,
    #[default]
    SignedOut,
    /// Several accounts are signed in here and none was picked.
    Choose,
    ApiKey,
    /// A program loom finds no logins of, not checked yet.
    Unknown,
}

/// An account signed in on the instance's computer: the folder it's kept in, its email
/// or name, and whether it's the program's own default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub dir: String,
    pub name: String,
    pub default: bool,
}

/// A sign-in or check under way, or how it ended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signing {
    /// The sign-in page, once the program names it.
    pub url: String,
    pub checking: bool,
    pub check_only: bool,
    /// Why it didn't work, once it's done.
    pub error: String,
}

/// A model provider a program of many takes a key for: its id, its name, whether it's
/// connected, and whether its key is one loom keeps, which Remove takes away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub kept: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Login {
    pub state: State,
    pub account: String,
    /// The folder of the account it runs on.
    pub profile: String,
    pub accounts: Vec<Account>,
    /// Whether it takes an API key in loom's own field.
    pub api_key: bool,
    /// For a program of many model providers, each with a key of its own (LOO-717).
    pub providers: Vec<Provider>,
    pub signing: Option<Signing>,
}

impl Login {
    /// A program's `login`, as acp.list and login.updated give it, or none.
    pub fn of(v: &Value) -> Option<Login> {
        if !v.is_object() {
            return None;
        }
        let state = match s(v, "state").as_str() {
            "signed_in" => State::SignedIn,
            "choose" => State::Choose,
            "api_key" => State::ApiKey,
            "unknown" => State::Unknown,
            _ => State::SignedOut,
        };
        let accounts = v
            .get("profiles")
            .and_then(Value::as_array)
            .map(|ps| {
                ps.iter()
                    .map(|p| Account {
                        dir: s(p, "dir"),
                        name: s(p, "account"),
                        default: p.get("default").and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let signing = v.get("signing").filter(|g| g.is_object()).map(|g| Signing {
            url: s(g, "url"),
            checking: g.get("checking").and_then(Value::as_bool).unwrap_or(false),
            check_only: g
                .get("check_only")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            error: s(g, "error"),
        });
        Some(Login {
            state,
            account: s(v, "account"),
            profile: s(v, "profile"),
            accounts,
            api_key: v.get("api_key").and_then(Value::as_bool).unwrap_or(false),
            providers: v
                .get("providers")
                .and_then(Value::as_array)
                .map(|ps| {
                    ps.iter()
                        .map(|p| Provider {
                            id: s(p, "id"),
                            name: s(p, "name"),
                            connected: p.get("connected").and_then(Value::as_bool).unwrap_or(false),
                            kept: p.get("kept").and_then(Value::as_bool).unwrap_or(false),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            signing,
        })
    }

    /// Whether it's signed in, and so answers.
    pub fn ready(&self) -> bool {
        matches!(self.state, State::SignedIn | State::ApiKey)
    }

    /// Whether a sign-in or check is going on now.
    pub fn busy(&self) -> bool {
        self.signing.as_ref().is_some_and(|g| g.error.is_empty())
    }

    /// The failure of the last sign-in or check, if it failed.
    pub fn failed(&self) -> Option<&str> {
        self.signing
            .as_ref()
            .map(|g| g.error.as_str())
            .filter(|e| !e.is_empty())
    }

    /// How it stands, in a few words, as its row says it.
    pub fn words(&self) -> String {
        if let Some(g) = &self.signing {
            if !g.error.is_empty() {
                return if g.check_only {
                    format!("Didn't answer: {}", g.error)
                } else {
                    format!("Didn't sign in: {}", g.error)
                };
            }
            return if g.checking {
                "Checking…".into()
            } else {
                "Signing in…".into()
            };
        }
        if !self.providers.is_empty() {
            return match self.state {
                State::SignedIn => format!("Connected to {}", self.account),
                _ => "No provider connected".into(),
            };
        }
        match self.state {
            State::SignedIn if self.account.is_empty() => "Signed in".into(),
            State::SignedIn => format!("Signed in as {}", self.account),
            State::ApiKey => "Signed in with an API key".into(),
            State::Choose => "Pick an account".into(),
            State::SignedOut => "Not signed in".into(),
            State::Unknown => String::new(),
        }
    }
}

impl Model {
    /// A program's login, as login.updated says it is now.
    pub fn login_updated(&mut self, f: &Value) {
        let name = s(f, "program");
        let login = f.get("login").and_then(Login::of);
        match self.installed.iter_mut().find(|p| p.name == name) {
            Some(p) => p.login = login,
            None => self.programs_stale = true,
        }
    }

    /// The login of program `name`, where the instance said it.
    pub fn program_login(&self, name: &str) -> Option<&Login> {
        self.installed
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.login.as_ref())
    }

    /// Whether the instance runs on this computer, where a sign-in's page reaches it by
    /// itself; one on a server gives a code to paste instead.
    pub fn on_this_computer(&self) -> bool {
        let Some(url) = self.server.as_deref() else {
            return true;
        };
        let rest = url.split("://").nth(1).unwrap_or(url);
        let host = rest.split(['/', ':']).next().unwrap_or("");
        matches!(host, "127.0.0.1" | "localhost" | "[" | "") || rest.starts_with("[::1]")
    }

    fn login_cmd(&mut self, name: &str, args: Value) -> Value {
        let id = self.id("app.login");
        json!({"t": "cmd", "id": id, "name": name, "args": args})
    }

    /// Starts `program` signing in, with its own sign-in in the browser; with `another`,
    /// to an account besides those signed in here.
    pub fn sign_in(&mut self, program: &str, another: bool) -> Value {
        self.login_cmd("acp.sign_in", json!({"name": program, "another": another}))
    }

    /// Gives `program`'s sign-in the code its page showed.
    pub fn sign_in_code(&mut self, program: &str, code: &str) -> Value {
        self.login_cmd(
            "acp.sign_in_code",
            json!({"name": program, "code": code.trim()}),
        )
    }

    /// Stops `program` signing in, or being checked, and forgets how the last one ended.
    pub fn sign_in_stop(&mut self, program: &str) -> Value {
        self.login_cmd("acp.sign_in_stop", json!({"name": program}))
    }

    /// Checks that `program` is signed in and answers.
    pub fn check_brain(&mut self, program: &str) -> Value {
        self.login_cmd("acp.check", json!({"name": program}))
    }

    /// Runs `program` on the account kept in folder `dir`, or "" for its own pick.
    pub fn pick_login(&mut self, program: &str, dir: &str) -> Value {
        if let Some(l) = self
            .installed
            .iter_mut()
            .find(|p| p.name == program)
            .and_then(|p| p.login.as_mut())
        {
            if let Some(a) = l.accounts.iter().find(|a| a.dir == dir) {
                l.account = a.name.clone();
                l.profile = a.dir.clone();
                l.state = State::SignedIn;
            }
        }
        self.login_cmd("acp.login", json!({"name": program, "profile": dir}))
    }

    /// Gives `program` an API key, which the instance keeps in the setting its kind of
    /// program reads, and checks it; empty takes it away.
    pub fn set_api_key(&mut self, program: &str, key: &str) -> Value {
        self.login_cmd("acp.api_key", json!({"name": program, "key": key.trim()}))
    }

    /// A key for provider `provider` of program `program`, or "" to take it away.
    pub fn set_provider_key(&mut self, program: &str, provider: &str, key: &str) -> Value {
        self.login_cmd(
            "acp.api_key",
            json!({"name": program, "provider": provider, "key": key.trim()}),
        )
    }

    /// An answer to one of the above: the program's login as it is now, or why not.
    pub fn login_answered(&mut self, f: &Value) {
        if let Some(e) = f.get("error") {
            self.notices.push(s(e, "message"));
            return;
        }
        let login = f.pointer("/value/login").and_then(Login::of);
        // The answer doesn't name the program; login.updated does, and comes too.
        if login.is_none() {
            self.programs_stale = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_of_many_providers_shows_each_and_keys_one() {
        let v = json!({"kind": "opencode", "state": "signed_in", "account": "OpenRouter", "api_key": false,
            "providers": [{"id": "anthropic", "name": "Anthropic", "connected": false, "kept": false},
                          {"id": "openrouter", "name": "OpenRouter", "connected": true, "kept": true}],
            "profiles": []});
        let l = Login::of(&v).unwrap();
        assert_eq!(l.providers.len(), 2);
        assert!(l.providers[1].kept && !l.providers[0].connected);
        assert_eq!(l.words(), "Connected to OpenRouter");
        let mut off = v.clone();
        off["state"] = json!("signed_out");
        assert_eq!(Login::of(&off).unwrap().words(), "No provider connected");
        let mut m = Model::new();
        let f = m.set_provider_key("opencode", "anthropic", " sk-ant ");
        assert_eq!(f["name"], "acp.api_key");
        assert_eq!(
            f["args"],
            json!({"name": "opencode", "provider": "anthropic", "key": "sk-ant"})
        );
    }

    #[test]
    fn a_login_says_how_it_stands() {
        let l = Login::of(&json!({"state": "signed_in", "account": "me@example.com", "profile": "/h/.claude", "kind": "claude", "api_key": true,
            "profiles": [{"dir": "/h/.claude", "account": "me@example.com", "default": true}, {"dir": "/h/.claude_work", "account": "work@example.com", "default": false}]}))
        .unwrap();
        assert!(l.ready() && !l.busy());
        assert_eq!(l.words(), "Signed in as me@example.com");
        assert_eq!(l.accounts.len(), 2);
        let choose = Login::of(&json!({"state": "choose", "profiles": []})).unwrap();
        assert_eq!(choose.words(), "Pick an account");
        let out = Login::of(&json!({"state": "signed_out"})).unwrap();
        assert_eq!(out.words(), "Not signed in");
        let going = Login::of(&json!({"state": "signed_out", "signing": {"url": "https://claude.ai/oauth", "checking": false, "error": ""}})).unwrap();
        assert!(going.busy() && going.words() == "Signing in…");
        let failed = Login::of(&json!({"state": "signed_out", "signing": {"check_only": true, "error": "It isn't signed in."}})).unwrap();
        assert!(!failed.busy() && failed.failed().is_some());
        assert_eq!(failed.words(), "Didn't answer: It isn't signed in.");
        assert!(Login::of(&Value::Null).is_none());
        assert_eq!(Login::of(&json!({"state": "unknown"})).unwrap().words(), "");
    }
}
