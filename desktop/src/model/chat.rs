//! Chat apps in the app (docs/integrations.md, "Chat apps"; protocol.md, "Chat apps"): the person's
//! own Discord and Telegram bots, connected to loom, and the places they answer in, as
//! Settings → Chat apps shows them: a tile per app, each opening its page; and in an
//! agent's chat, the person's own ask from an app, the reply sent back there, and the
//! quiet line someone else's ask leaves. The instance talks to the apps; this reads what
//! it says and puts what the person picks into its commands.

use std::collections::HashMap;

use serde_json::{json, Value};

use super::popup::{self, Dot, Pane, Shows};
use super::{now_ms, s, Budget, Message, Model};

/// A place's id for the person's direct messages with the bot.
pub const DM: &str = "dm";

/// Where to make a Discord bot.
pub const DEVELOPERS: &str = "https://discord.com/developers/applications";
/// Where to make a Telegram bot.
pub const BOTFATHER: &str = "https://t.me/BotFather";

/// A chat app loom connects to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum App {
    #[default]
    Discord,
    Telegram,
}

/// The apps, as the page's tiles show them.
pub const APPS: [App; 2] = [App::Discord, App::Telegram];

impl App {
    pub fn of(s: &str) -> App {
        if s == "telegram" {
            App::Telegram
        } else {
            App::Discord
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            App::Discord => "discord",
            App::Telegram => "telegram",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            App::Discord => "Discord",
            App::Telegram => "Telegram",
        }
    }

    /// Where a bot is made, and the words that open it.
    pub fn make(self) -> (&'static str, &'static str) {
        match self {
            App::Discord => (DEVELOPERS, "Open Discord"),
            App::Telegram => (BOTFATHER, "Open BotFather"),
        }
    }

    /// Its tile's line before it's connected.
    pub fn line(self) -> &'static str {
        match self {
            App::Discord => "Your own bot, in servers and direct messages",
            App::Telegram => "Your own bot, in groups and direct messages",
        }
    }

    /// What the field that adds someone to a place asks for.
    pub fn person_hint(self) -> &'static str {
        match self {
            App::Discord => "Discord name or id",
            App::Telegram => "Telegram username or id",
        }
    }
}

/// How the connection stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// No bot yet, or it was disconnected.
    #[default]
    Off,
    Connecting,
    Connected,
    /// Its `error` says why.
    Failing,
}

impl State {
    fn of(s: &str) -> State {
        match s {
            "connecting" => State::Connecting,
            "connected" => State::Connected,
            "failing" => State::Failing,
            _ => State::Off,
        }
    }
}

/// Someone on Discord: the person, or one of those who may ask in a place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Who {
    pub id: String,
    pub name: String,
}

impl Who {
    fn of(v: &Value) -> Option<Who> {
        let w = Who {
            id: s(v, "id"),
            name: s(v, "name"),
        };
        (!w.id.is_empty() || !w.name.is_empty()).then_some(w)
    }

    /// Their name, or their id when they have none yet.
    pub fn shown(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    /// What tells them apart: their id, or their name while they have none.
    pub fn key(&self) -> &str {
        if self.id.is_empty() {
            &self.name
        } else {
            &self.id
        }
    }

    fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name})
    }
}

/// A server the bot is in, with the text channels it sees.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guild {
    pub id: String,
    pub name: String,
    pub channels: Vec<(String, String)>,
}

/// What's done with the messages of anyone else in a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Everyone {
    /// Read as the thread's context when the agents answer there.
    #[default]
    Reads,
    Ignored,
}

impl Everyone {
    fn of(s: &str) -> Everyone {
        if s == "ignored" {
            Everyone::Ignored
        } else {
            Everyone::Reads
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Everyone::Reads => "reads",
            Everyone::Ignored => "ignored",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Everyone::Reads => "Reads along",
            Everyone::Ignored => "Ignored",
        }
    }
}

/// A channel the person linked, or their direct messages with the bot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub id: String,
    pub guild: String,
    pub name: String,
    pub agents: Vec<String>,
    /// The agent `@loom` goes to, or empty for whoever fits.
    pub loom: String,
    pub people: Vec<Who>,
    pub everyone: Everyone,
    /// The tokens others' asks may use there in a day, no limit, none (0) or a
    /// number, and what they've used today.
    pub budget: Budget,
    pub used: i64,
    pub error: String,
    /// `group` for a Telegram group, called by its title.
    pub kind: String,
    /// On Telegram, each agent's command in the group (`/minecraft`), by agent.
    pub commands: HashMap<String, String>,
}

impl Place {
    fn of(v: &Value) -> Place {
        let strings = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        Place {
            id: s(v, "id"),
            guild: s(v, "guild"),
            name: s(v, "name"),
            agents: strings("agents"),
            loom: s(v, "loom"),
            people: v
                .get("people")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Who::of).collect())
                .unwrap_or_default(),
            everyone: Everyone::of(&s(v, "everyone")),
            budget: v
                .get("budget")
                .and_then(Budget::of)
                .unwrap_or(Budget::Tokens(0)),
            used: v.get("used").and_then(Value::as_i64).unwrap_or(0),
            error: s(v, "error"),
            kind: s(v, "kind"),
            commands: v
                .get("commands")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(a, c)| c.as_str().map(|c| (a.clone(), c.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    pub fn is_dm(&self) -> bool {
        self.id == DM
    }

    /// What reaches agent `id` with its name `name` there: its Telegram command, or `@Name`.
    pub fn tag(&self, id: &str, name: &str) -> String {
        self.commands
            .get(id)
            .cloned()
            .unwrap_or_else(|| format!("@{name}"))
    }

    fn is_group(&self) -> bool {
        self.kind == "group"
    }

    /// Its name as the list and its page say it: `#mc-admins`, a Telegram group's title,
    /// or Direct messages.
    pub fn title(&self) -> String {
        if self.is_dm() {
            "Direct messages".into()
        } else if self.is_group() {
            self.name.clone()
        } else {
            format!("#{}", self.name.trim_start_matches('#'))
        }
    }

    /// Where it is in its app, for Open in Discord or Telegram: a Telegram supergroup's
    /// link, or none for a direct message or a basic group there.
    pub fn link(&self) -> String {
        if self.is_group() {
            return match self.id.strip_prefix("-100") {
                Some(id) => format!("https://t.me/c/{id}"),
                None => String::new(),
            };
        }
        if self.is_dm() {
            "https://discord.com/channels/@me".into()
        } else {
            format!("https://discord.com/channels/{}/{}", self.guild, self.id)
        }
    }
}

/// The code the person sends the bot to link their account, and until when it's good.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Code {
    pub code: String,
    pub until: i64,
}

/// A connection to one app, as `chat.get` and `chat.updated` give it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connection {
    pub app: App,
    pub state: State,
    pub error: String,
    /// The bot the app says the token is: its name and its tag (`loom#2210`, or
    /// Telegram's `@aaen_loom_bot`).
    pub bot: Option<Who>,
    pub bot_tag: String,
    pub invite: String,
    pub you: Option<Who>,
    pub code: Option<Code>,
    /// Discord's servers with their channels; on Telegram each group the bot heard of,
    /// as a server of one channel, itself.
    pub guilds: Vec<Guild>,
    pub places: Vec<Place>,
}

impl Connection {
    pub fn of(v: &Value) -> Connection {
        let app = App::of(&s(v, "app"));
        let bot = v.get("bot").filter(|b| b.is_object());
        let code = v.get("code").filter(|c| c.is_object()).map(|c| Code {
            code: s(c, "code"),
            until: c.get("until").and_then(Value::as_i64).unwrap_or(0),
        });
        let bot_tag = match (app, bot) {
            (App::Telegram, Some(b)) if !s(b, "username").is_empty() => {
                format!("@{}", s(b, "username"))
            }
            (_, b) => b.map(|b| s(b, "tag")).unwrap_or_default(),
        };
        let groups = v.get("groups").and_then(Value::as_array).map(|a| {
            a.iter()
                .map(|g| Guild {
                    id: s(g, "id"),
                    name: s(g, "name"),
                    channels: vec![(s(g, "id"), s(g, "name"))],
                })
                .collect()
        });
        Connection {
            app,
            state: State::of(&s(v, "state")),
            error: s(v, "error"),
            bot: bot.and_then(Who::of),
            bot_tag,
            invite: s(v, "invite"),
            you: v.get("you").filter(|y| y.is_object()).and_then(Who::of),
            code: code.filter(|c| !c.code.is_empty()),
            guilds: groups.unwrap_or_else(|| Connection::guilds_of(v)),
            places: v
                .get("places")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(Place::of).collect())
                .unwrap_or_default(),
        }
    }

    fn guilds_of(v: &Value) -> Vec<Guild> {
        v.get("guilds")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|g| Guild {
                        id: s(g, "id"),
                        name: s(g, "name"),
                        channels: g
                            .get("channels")
                            .and_then(Value::as_array)
                            .map(|c| c.iter().map(|c| (s(c, "id"), s(c, "name"))).collect())
                            .unwrap_or_default(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The bot's name as the token step says it once the app has it: its tag, or its name.
    pub fn bot_words(&self) -> String {
        match &self.bot {
            Some(_) if !self.bot_tag.is_empty() => self.bot_tag.clone(),
            Some(b) => b.shown().to_string(),
            None => String::new(),
        }
    }

    /// The code that waits for the person to send, while it's good.
    pub fn code_now(&self, now: i64) -> Option<&str> {
        self.code
            .as_ref()
            .filter(|c| c.until == 0 || c.until > now)
            .map(|c| c.code.as_str())
    }

    /// Whether the steps are all done: connected, in a server, and the person linked.
    pub fn set_up(&self) -> bool {
        self.state == State::Connected && !self.guilds.is_empty() && self.you.is_some()
    }

    fn guild_name(&self, id: &str) -> String {
        self.guilds
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.name.clone())
            .unwrap_or_default()
    }

    fn place(&self, id: &str) -> Option<&Place> {
        self.places.iter().find(|p| p.id == id)
    }
}

/// A step of connecting, as the card numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// 1 Make a bot.
    Make,
    /// 2 Its token.
    Token,
    /// 3 Add it to a server.
    Invite,
    /// 4 Link your account.
    Link,
}

pub const STEPS: [Step; 4] = [Step::Make, Step::Token, Step::Invite, Step::Link];

impl Step {
    pub fn title(self, app: App) -> &'static str {
        match self {
            Step::Make => "Make a bot",
            Step::Token => "Its token",
            Step::Invite if app == App::Telegram => "Add it to a group",
            Step::Invite => "Add it to a server",
            Step::Link => "Link your account",
        }
    }
}

/// What a step of the card has at its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepEnd {
    /// Open Discord, quiet: where a bot is made.
    Developers,
    /// The token's masked field, and its Connect, with what Discord said of the last.
    Token(Option<String>),
    /// What it was done with, quiet, in mono for the bot's tag.
    Done(String, bool),
    /// Invite, filled, which opens the address that adds the bot to a server.
    Invite,
    /// Link: a code to send the bot.
    Link,
    /// The code to send the bot: "DM it `link 482177`".
    Code(String),
    /// Nothing yet: an earlier step comes first.
    Later,
}

/// A step as the card draws it: done (a check in ink) or its number, and its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepShown {
    pub step: Step,
    pub done: bool,
    pub end: StepEnd,
}

/// Each step of the connect card, as the connection stands (`c`, none before `chat.get`
/// answers), what Discord said of the last token (`said`), and the time now.
pub fn steps(c: Option<&Connection>, said: Option<&str>, now: i64) -> Vec<StepShown> {
    let off = Connection::default();
    let c = c.unwrap_or(&off);
    let given = matches!(c.state, State::Connecting | State::Connected);
    let connected = c.state == State::Connected;
    STEPS
        .iter()
        .map(|&step| {
            let (done, end) = match step {
                Step::Make => (
                    c.state != State::Off || c.bot.is_some(),
                    StepEnd::Developers,
                ),
                Step::Token if given => (true, StepEnd::Done(c.bot_words(), true)),
                Step::Token => (false, StepEnd::Token(said.map(str::to_string))),
                Step::Invite if !c.guilds.is_empty() => {
                    let names: Vec<&str> = c.guilds.iter().map(|g| g.name.as_str()).collect();
                    (true, StepEnd::Done(names.join(", "), false))
                }
                Step::Invite if connected && !c.invite.is_empty() => (false, StepEnd::Invite),
                Step::Invite => (false, StepEnd::Later),
                Step::Link => match &c.you {
                    Some(you) => (true, StepEnd::Done(you.shown().to_string(), false)),
                    None if !connected => (false, StepEnd::Later),
                    None => match c.code_now(now) {
                        Some(code) => (false, StepEnd::Code(code.to_string())),
                        None => (false, StepEnd::Link),
                    },
                },
            };
            StepShown { step, done, end }
        })
        .collect()
}

/// What's picked on the page.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    /// Nothing yet: the connection while it isn't set up, else the first place.
    #[default]
    Nothing,
    /// The connection, from the list's first row.
    Connection,
    /// Add, beside the find field: the channels to link.
    Add,
    Place(String),
}

/// What the whole page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageShows {
    /// A tile per app, each opening its page.
    Tiles,
    /// The connect card alone, while there's no place and the steps aren't done.
    Card,
    /// The places down the left, the connection first, and the one picked beside them.
    List,
}

/// A place as a row of the list: its title, its line (its server and agents), and its dot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub line: String,
    pub dot: Option<Dot>,
}

/// A menu open on a place's page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    /// @loom goes to.
    Loom,
    /// Add an agent.
    AddAgent,
    /// Everyone else.
    Everyone,
    /// Tokens a day.
    Budget,
}

/// Tokens a day's choices, as the menu has them: No limit at the top, apart from
/// None, which is that others' asks may use nothing.
pub const BUDGETS: [Budget; 7] = [
    Budget::NoLimit,
    Budget::Tokens(0),
    Budget::Tokens(50_000),
    Budget::Tokens(100_000),
    Budget::Tokens(200_000),
    Budget::Tokens(500_000),
    Budget::Tokens(1_000_000),
];

/// A day's tokens as the place's page says them: No limit, None, 200k, 1M.
pub fn budget_words(b: Budget) -> String {
    b.words()
}

/// The channels Add offers: each server's not linked yet, by its name, and whether the
/// person's direct messages aren't a place yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Addable {
    pub guilds: Vec<(String, Vec<(String, String)>)>,
    pub dm: bool,
}

/// Chat apps as the app keeps them: every app's connection as the instance last said it,
/// the app whose page is open (none for the tiles) and its connection, whether they've
/// been asked for and should be again, what's picked and open on the page, what the app
/// said of the last token, a token on its way, and what's typed in each place's field to
/// add someone, kept while the app runs as a list page's drafts are.
#[derive(Clone, Debug, Default)]
pub struct ChatApps {
    pub open: Option<App>,
    pub conn: Option<Connection>,
    conns: Vec<Connection>,
    /// The instance says every app's connection (`chats`): one before 0.7.5 has Discord only.
    every: bool,
    asked: bool,
    stale: bool,
    pub pick: Pick,
    pub menu: Option<Menu>,
    pub said: Option<String>,
    connecting: Option<String>,
    drafts: HashMap<String, String>,
}

impl ChatApps {
    /// The app whose page is open, or Discord's for the tiles.
    pub fn app(&self) -> App {
        self.open.unwrap_or_default()
    }

    /// The apps the tiles show: Telegram once the instance has it.
    pub fn apps(&self) -> Vec<App> {
        APPS.iter()
            .copied()
            .filter(|&a| a == App::Discord || self.every)
            .collect()
    }

    /// App `app`'s connection, as the instance last said it.
    pub fn conn_of(&self, app: App) -> Option<&Connection> {
        self.conns.iter().find(|c| c.app == app)
    }

    /// Opens app `app`'s page from its tile, or the tiles again with none.
    pub fn open_app(&mut self, app: Option<App>) {
        self.open = app;
        self.conn = app.and_then(|a| self.conn_of(a).cloned());
        self.pick = Pick::Nothing;
        self.menu = None;
        self.said = None;
    }

    /// Takes one app's connection in place of what was kept.
    fn take(&mut self, conn: Connection) {
        if self.open == Some(conn.app) {
            self.conn = Some(conn.clone());
        }
        self.conns.retain(|c| c.app != conn.app);
        self.conns.push(conn);
    }

    /// What the page is.
    pub fn page(&self) -> PageShows {
        if self.open.is_none() {
            return PageShows::Tiles;
        }
        match &self.conn {
            Some(c) if !c.places.is_empty() || c.set_up() => PageShows::List,
            _ => PageShows::Card,
        }
    }

    /// The places in the list's order: the channels as the instance has them, then the
    /// person's direct messages.
    pub fn places(&self) -> Vec<Place> {
        let Some(c) = &self.conn else {
            return Vec::new();
        };
        let mut out: Vec<Place> = c.places.iter().filter(|p| !p.is_dm()).cloned().collect();
        out.extend(c.places.iter().filter(|p| p.is_dm()).cloned());
        out
    }

    /// What the list page shows (`popup::shows`): the connection, beside the list, while
    /// it isn't set up or there are no places, until one is picked.
    pub fn shows(&self, split: bool) -> Shows {
        let places = self.places();
        let keys: Vec<&str> = places.iter().map(|p| p.id.as_str()).collect();
        let connection = self
            .conn
            .as_ref()
            .is_none_or(|c| c.state != State::Connected || c.places.is_empty());
        match &self.pick {
            Pick::Connection => Shows {
                list: split,
                pane: Pane::Overview,
            },
            Pick::Add => popup::shows(split, Some(None), &keys, connection),
            Pick::Place(id) => popup::shows(split, Some(Some(id)), &keys, connection),
            Pick::Nothing => popup::shows(split, None, &keys, connection),
        }
    }

    /// The place the page shows beside the list, by what it `shows`.
    pub fn shown_place(&self, shows: Shows) -> Option<Place> {
        match shows.pane {
            Pane::Item(i) => self.places().get(i).cloned(),
            _ => None,
        }
    }

    /// What Add offers: the channels of the bot's servers that aren't places yet, and the
    /// person's direct messages while they aren't.
    pub fn addable(&self) -> Addable {
        let Some(c) = &self.conn else {
            return Addable::default();
        };
        let linked = |id: &str| c.places.iter().any(|p| p.id == id);
        Addable {
            guilds: c
                .guilds
                .iter()
                .map(|g| {
                    let free = g
                        .channels
                        .iter()
                        .filter(|(id, _)| !linked(id))
                        .cloned()
                        .collect();
                    (g.name.clone(), free)
                })
                .filter(|(_, free): &(String, Vec<(String, String)>)| !free.is_empty())
                .collect(),
            dm: !linked(DM),
        }
    }

    /// What's typed in a place's field to add someone, kept while the app runs.
    pub fn draft(&self, place: &str) -> String {
        self.drafts.get(place).cloned().unwrap_or_default()
    }

    /// Keeps what's typed in `place`'s field, or lets it go once it's empty. Whether that
    /// changes if the place has a draft, so its row's dot comes or goes.
    pub fn keep_draft(&mut self, place: &str, typed: &str) -> bool {
        let had = self.drafts.contains_key(place);
        if typed.trim().is_empty() {
            self.drafts.remove(place);
        } else {
            self.drafts.insert(place.to_string(), typed.to_string());
        }
        had != self.drafts.contains_key(place)
    }

    /// Whether a place's field holds someone typed and not added.
    pub fn unsaved(&self, place: &str) -> bool {
        self.drafts.contains_key(place)
    }
}

/// Someone typed to add to a place: by their Discord id, all digits, or else by their
/// name, which the instance looks up. An `@` before it is left out.
pub fn typed_who(typed: &str) -> Option<Who> {
    let t = typed.trim().trim_start_matches('@').trim();
    if t.is_empty() {
        return None;
    }
    Some(if t.chars().all(|c| c.is_ascii_digit()) {
        Who {
            id: t.to_string(),
            name: String::new(),
        }
    } else {
        Who {
            id: String::new(),
            name: t.to_string(),
        }
    })
}

/// The colour a Discord avatar's initial sits on, chosen from who it is, so one person
/// always has the same.
pub fn avatar_color(who: &Who) -> &'static str {
    const COLORS: [&str; 7] = [
        "periwinkle",
        "apricot",
        "mint",
        "pink",
        "sky",
        "gold",
        "lavender",
    ];
    let sum = who
        .key()
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    COLORS[sum as usize % COLORS.len()]
}

/// A Discord avatar's initial.
pub fn initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map_or('?', |c| c.to_ascii_uppercase())
        .to_string()
}

/// Where a message came from or went, as its `via` and `sent_to` say it: the app, the
/// channel's name (`#mc-admins`, or `direct message`) and the Discord message's link.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Via {
    pub app: String,
    pub place: String,
    pub url: String,
}

impl Via {
    pub fn of(v: Option<&Value>) -> Option<Via> {
        let v = v.filter(|v| v.is_object())?;
        let via = Via {
            app: s(v, "app"),
            place: s(v, "place"),
            url: s(v, "url"),
        };
        (!via.place.is_empty()).then_some(via)
    }

    fn dm(&self) -> bool {
        self.place == "direct message"
    }

    /// Under the person's message: "in #mc-admins", "in a direct message".
    pub fn asked_words(&self) -> String {
        if self.dm() {
            "in a direct message".into()
        } else {
            format!("in {}", self.place)
        }
    }

    /// Under a reply: "Sent to #mc-admins", "Sent as a direct message".
    pub fn sent_words(&self) -> String {
        if self.dm() {
            "Sent as a direct message".into()
        } else {
            format!("Sent to {}", self.place)
        }
    }
}

/// How someone else's ask stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Working,
    /// On the person's approval.
    Waiting,
    Answered,
    Failed,
    /// Over the place's tokens for the day.
    Refused,
}

impl Status {
    fn of(s: &str) -> Status {
        match s {
            "waiting" => Status::Waiting,
            "answered" => Status::Answered,
            "failed" => Status::Failed,
            "refused" => Status::Refused,
            _ => Status::Working,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Status::Working => "Working",
            Status::Waiting => "Waiting on you",
            Status::Answered => "Answered",
            Status::Failed => "Failed",
            Status::Refused => "Over today's limit",
        }
    }
}

/// The line someone else's ask leaves in the agent's chat: a `loom` message's `chat`
/// block, who asked where, what, the thread of the agent's it opens, and how it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatLine {
    pub app: String,
    pub place: String,
    pub from: Who,
    pub text: String,
    pub conversation: String,
    pub status: Status,
    pub url: String,
}

impl ChatLine {
    pub fn of(b: &Value) -> ChatLine {
        let c = b.get("chat").unwrap_or(&Value::Null);
        ChatLine {
            app: s(c, "app"),
            place: s(c, "place"),
            from: c.get("from").and_then(Who::of).unwrap_or_default(),
            text: s(c, "text"),
            conversation: s(c, "conversation"),
            status: Status::of(&s(c, "status")),
            url: s(c, "url"),
        }
    }

    /// The ask on one line: its words with their line breaks taken out.
    pub fn ask(&self) -> String {
        self.text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// What a screen reader hears of it.
    pub fn spoken(&self) -> String {
        let place = match self.place.as_str() {
            "" => String::new(),
            "direct message" => " in a direct message".into(),
            p => format!(" in {p}"),
        };
        format!(
            "{} asked{place}: {} · {}",
            self.from.shown(),
            self.ask(),
            self.status.words()
        )
    }
}

/// Someone else who asked from a chat app, for their message in a thread of the agent's
/// (protocol.md, "Chat apps"): a `person` message `from` `discord:ID` with `outside`
/// `{name}`. The person's own message, `outside` or not, is theirs.
pub fn outside_of(m: &Value) -> Option<Who> {
    if s(m, "role") != "person" {
        return None;
    }
    let outside = m.get("outside").filter(|o| o.is_object())?;
    let from = s(m, "from");
    let id = from.split_once(':').map_or("", |(_, id)| id);
    Some(Who {
        id: id.to_string(),
        name: s(outside, "name"),
    })
}

/// Where someone else asked from, beside their name: "on Discord".
pub fn on_app(via: Option<&Via>) -> String {
    match via.map_or("discord", |v| v.app.as_str()) {
        "" | "discord" => "on Discord".into(),
        app => {
            let mut c = app.chars();
            let first = c.next().map(|f| f.to_uppercase().collect::<String>());
            format!("on {}{}", first.unwrap_or_default(), c.as_str())
        }
    }
}

/// A message's chat line, when it's one: a `loom` message with a `chat` block.
pub fn line_of(m: &Message) -> Option<&ChatLine> {
    if m.role != "loom" {
        return None;
    }
    m.blocks.first().and_then(|b| b.chat.as_deref())
}

impl Model {
    /// What chat apps need asked of the instance: the connection, once caught up, and
    /// again when it changed while the app wasn't told.
    pub fn chat_fetches(&mut self) -> Vec<Value> {
        if !self.synced || (self.chat.asked && !self.chat.stale) {
            return Vec::new();
        }
        self.chat.asked = true;
        self.chat.stale = false;
        vec![self.chat_cmd("app.chat_get", "chat.get", Value::Null)]
    }

    /// The page opened: the connection is asked for again, and nothing's picked.
    pub fn open_chat_apps(&mut self) -> Vec<Value> {
        self.chat.open_app(None);
        self.chat.stale = true;
        self.chat_fetches()
    }

    /// Catching up brought a change to the connection: it's asked for again.
    pub(super) fn chat_changed(&mut self) {
        self.chat.stale = true;
    }

    /// `chat.updated`: every app's connection (`chats`), or Discord's alone from an
    /// instance before 0.7.5.
    pub fn chat_event(&mut self, f: &Value) {
        self.take_chats(f);
    }

    /// What an answer or `chat.updated` says: `chats` where it has them, else `chat`.
    fn take_chats(&mut self, v: &Value) {
        if let Some(all) = v.get("chats").and_then(Value::as_array) {
            self.chat.every = true;
            for c in all.iter().filter(|c| c.is_object()) {
                self.take_chat(c);
            }
            return;
        }
        let c = v.get("chat").filter(|c| c.is_object()).unwrap_or(v);
        if c.get("state").is_some() {
            self.take_chat(c);
        }
    }

    fn take_chat(&mut self, c: &Value) {
        let conn = Connection::of(c);
        if conn.state != State::Off && conn.bot.is_some() && self.chat.open == Some(conn.app) {
            self.chat.said = None;
        }
        self.chat.take(conn);
    }

    /// The answers to the `chat.*` commands. Gives whether `id` was one.
    pub(super) fn take_chat_answer(&mut self, id: &str, f: &Value) -> bool {
        if !id.starts_with("app.chat_") {
            return false;
        }
        let token = self.chat.connecting.as_deref() == Some(id);
        if token {
            self.chat.connecting = None;
        }
        if let Some(e) = f.get("error") {
            // An instance that has no chat apps yet: the page shows the card, quietly,
            // and isn't asked again until something changes.
            if id.starts_with("app.chat_get") {
                return true;
            }
            let said = match s(e, "code").as_str() {
                "bad_token" => format!("{} turned that token away.", self.chat.app().name()),
                _ => s(e, "message"),
            };
            if token {
                self.chat.said = Some(said);
            } else {
                // Refused: it's said, and the connection comes again as it is.
                self.notices.push(said);
                self.chat.stale = true;
            }
            return true;
        }
        let value = f.get("value").unwrap_or(&Value::Null);
        self.take_chats(value);
        true
    }

    /// A `chat.*` command for the app whose page is open; `chat.get` asks for every app.
    fn chat_cmd(&mut self, prefix: &str, name: &str, args: Value) -> Value {
        let id = self.id(prefix);
        if name == "chat.get" {
            return json!({"t": "cmd", "id": id, "name": name});
        }
        let mut args = if args.is_object() { args } else { json!({}) };
        args["app"] = json!(self.chat.app().key());
        json!({"t": "cmd", "id": id, "name": name, "args": args})
    }

    /// Connect with the token typed: none for an empty one.
    pub fn chat_connect(&mut self, token: &str) -> Option<Value> {
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        self.chat.said = None;
        let f = self.chat_cmd("app.chat_connect", "chat.connect", json!({"token": token}));
        self.chat.connecting = f["id"].as_str().map(str::to_string);
        Some(f)
    }

    /// Whether a token is on its way, and Connect waits for it.
    pub fn chat_connecting(&self) -> bool {
        self.chat.connecting.is_some()
    }

    pub fn chat_disconnect(&mut self) -> Value {
        self.chat_cmd("app.chat_disconnect", "chat.disconnect", Value::Null)
    }

    /// A new code to link the person's account.
    pub fn chat_link(&mut self) -> Value {
        self.chat_cmd("app.chat_link", "chat.link", Value::Null)
    }

    pub fn chat_unlink(&mut self) -> Value {
        self.chat_cmd("app.chat_unlink", "chat.unlink", Value::Null)
    }

    /// Changes place `id` by `change` (its `agents`, `loom`, `people`, `everyone` or
    /// `budget`), shown at once; the instance's answer says it again, or a refusal puts it
    /// back.
    fn chat_place(
        &mut self,
        id: &str,
        change: Value,
        apply: impl FnOnce(&mut Place),
    ) -> Option<Value> {
        let place = self
            .chat
            .conn
            .as_mut()
            .and_then(|c| c.places.iter_mut().find(|p| p.id == id))?;
        apply(place);
        let mut args = json!({"id": id});
        if let (Some(a), Some(c)) = (args.as_object_mut(), change.as_object()) {
            a.extend(c.clone());
        }
        Some(self.chat_cmd("app.chat_place", "chat.place", json!({"place": args})))
    }

    /// Links a channel the bot sees, or the person's direct messages, as a place, and
    /// picks it.
    pub fn chat_add_place(&mut self, id: &str) -> Option<Value> {
        let c = self.chat.conn.as_mut()?;
        if c.place(id).is_none() {
            let (guild, name) = c
                .guilds
                .iter()
                .find_map(|g| {
                    g.channels
                        .iter()
                        .find(|(cid, _)| cid == id)
                        .map(|(_, n)| (g.id.clone(), n.clone()))
                })
                .unwrap_or_default();
            if id != DM && name.is_empty() {
                return None;
            }
            c.places.push(Place {
                id: id.to_string(),
                guild,
                name,
                ..Place::default()
            });
        }
        self.chat.pick = Pick::Place(id.to_string());
        Some(self.chat_cmd("app.chat_place", "chat.place", json!({"place": {"id": id}})))
    }

    /// Stops loom answering in place `id`: it goes from the list at once.
    pub fn chat_remove_place(&mut self, id: &str) -> Value {
        if let Some(c) = self.chat.conn.as_mut() {
            c.places.retain(|p| p.id != id);
        }
        self.chat.drafts.remove(id);
        self.chat.pick = Pick::Nothing;
        self.chat_cmd(
            "app.chat_place_remove",
            "chat.place.remove",
            json!({"id": id}),
        )
    }

    /// Where `@loom` goes in place `id`: an agent of it, or empty for whoever fits.
    pub fn chat_set_loom(&mut self, id: &str, agent: &str) -> Option<Value> {
        let agent = agent.to_string();
        self.chat_place(id, json!({"loom": agent}), |p| p.loom = agent.clone())
    }

    pub fn chat_add_agent(&mut self, id: &str, agent: &str) -> Option<Value> {
        let mut agents = self.chat.conn.as_ref()?.place(id)?.agents.clone();
        if agents.iter().any(|a| a == agent) {
            return None;
        }
        agents.push(agent.to_string());
        let now = agents.clone();
        self.chat_place(id, json!({"agents": agents}), |p| p.agents = now)
    }

    /// Takes an agent out of place `id`; `@loom` that went to it goes to whoever fits.
    pub fn chat_remove_agent(&mut self, id: &str, agent: &str) -> Option<Value> {
        let place = self.chat.conn.as_ref()?.place(id)?;
        let agents: Vec<String> = place
            .agents
            .iter()
            .filter(|a| *a != agent)
            .cloned()
            .collect();
        let mut change = json!({"agents": agents});
        let loom_gone = place.loom == agent;
        if loom_gone {
            change["loom"] = json!("");
        }
        self.chat_place(id, change, |p| {
            p.agents = agents.clone();
            if loom_gone {
                p.loom.clear();
            }
        })
    }

    /// Lets someone typed ask in place `id`, by their Discord id or name; its field's
    /// draft goes once they're added.
    pub fn chat_add_person(&mut self, id: &str, typed: &str) -> Option<Value> {
        let who = typed_who(typed)?;
        let mut people = self.chat.conn.as_ref()?.place(id)?.people.clone();
        let same = |w: &Who| {
            (!who.id.is_empty() && w.id == who.id)
                || (!who.name.is_empty() && w.name.eq_ignore_ascii_case(&who.name))
        };
        self.chat.drafts.remove(id);
        if people.iter().any(same) {
            return None;
        }
        people.push(who);
        let list: Vec<Value> = people.iter().map(Who::to_json).collect();
        self.chat_place(id, json!({"people": list}), |p| p.people = people)
    }

    /// Takes the one at `n` of place `id`'s people off it.
    pub fn chat_remove_person(&mut self, id: &str, n: usize) -> Option<Value> {
        let mut people = self.chat.conn.as_ref()?.place(id)?.people.clone();
        if n >= people.len() {
            return None;
        }
        people.remove(n);
        let list: Vec<Value> = people.iter().map(Who::to_json).collect();
        self.chat_place(id, json!({"people": list}), |p| p.people = people)
    }

    pub fn chat_set_everyone(&mut self, id: &str, everyone: Everyone) -> Option<Value> {
        self.chat_place(id, json!({"everyone": everyone.key()}), |p| {
            p.everyone = everyone
        })
    }

    pub fn chat_set_budget(&mut self, id: &str, budget: Budget) -> Option<Value> {
        self.chat_place(id, json!({"budget": budget.json()}), |p| p.budget = budget)
    }

    /// The places as rows of the list, in its order.
    pub fn chat_rows(&self) -> Vec<Row> {
        let Some(c) = &self.chat.conn else {
            return Vec::new();
        };
        self.chat
            .places()
            .iter()
            .map(|p| {
                let names: Vec<String> = p
                    .agents
                    .iter()
                    .filter_map(|a| self.agent(a).map(|a| a.name.clone()))
                    .collect();
                let guild = c.guild_name(&p.guild);
                let line = match (guild.is_empty(), names.is_empty()) {
                    (_, true) if p.is_dm() => String::new(),
                    (true, _) => names.join(", "),
                    (false, true) => guild,
                    (false, false) => format!("{guild} · {}", names.join(", ")),
                };
                let dot = if !p.error.is_empty() {
                    Some(Dot::Bad)
                } else if c.state != State::Connected || p.agents.is_empty() {
                    Some(Dot::Quiet)
                } else {
                    Some(Dot::Ok)
                };
                Row {
                    id: p.id.clone(),
                    title: p.title(),
                    line,
                    dot,
                }
            })
            .collect()
    }

    /// The connection as the list's first row: its line and dot.
    pub fn chat_connection_row(&self) -> (String, Option<Dot>) {
        let Some(c) = &self.chat.conn else {
            return (String::new(), None);
        };
        match c.state {
            State::Off => ("Off".into(), None),
            State::Connecting => ("Connecting…".into(), Some(Dot::Warn)),
            State::Failing => (first_line(&c.error), Some(Dot::Bad)),
            State::Connected if c.you.is_none() => ("Link your account".into(), Some(Dot::Warn)),
            State::Connected => (c.bot_words(), Some(Dot::Ok)),
        }
    }

    /// The place's agents, each with its name and colour, in its order.
    pub fn chat_place_agents(&self, p: &Place) -> Vec<(String, String, String)> {
        p.agents
            .iter()
            .filter_map(|id| {
                self.agent(id)
                    .map(|a| (a.id.clone(), a.name.clone(), a.color.clone()))
            })
            .collect()
    }

    /// The person's agents not in the place, for Add an agent.
    pub fn chat_other_agents(&self, p: &Place) -> Vec<(String, String)> {
        self.agents
            .iter()
            .filter(|a| !p.agents.contains(&a.id))
            .map(|a| (a.id.clone(), a.name.clone()))
            .collect()
    }

    /// `@loom goes to`'s choices: whoever fits, then each of the place's agents.
    pub fn chat_loom_choices(&self, p: &Place) -> Vec<(String, String)> {
        let mut out = vec![(String::new(), "Whoever fits".to_string())];
        out.extend(
            self.chat_place_agents(p)
                .into_iter()
                .map(|(id, name, _)| (id, name)),
        );
        out
    }

    /// The agent `@loom` goes to, by name, or whoever fits.
    pub fn chat_loom_words(&self, p: &Place) -> String {
        if p.loom.is_empty() {
            return "Whoever fits".into();
        }
        self.agent(&p.loom)
            .map_or_else(|| "Whoever fits".into(), |a| a.name.clone())
    }

    /// The connect card's steps now.
    pub fn chat_steps(&self) -> Vec<StepShown> {
        steps(self.chat.conn.as_ref(), self.chat.said.as_deref(), now_ms())
    }

    /// An app's tile: its line, and whether it's connected or on its way (Open) or not
    /// yet (Connect).
    pub fn chat_tile(&self, app: App) -> (String, bool) {
        let Some(c) = self.chat.conn_of(app) else {
            return (app.line().into(), false);
        };
        match c.state {
            State::Off => (app.line().into(), false),
            State::Connecting => ("Connecting…".into(), true),
            State::Failing => (first_line(&c.error), true),
            State::Connected => {
                let n = c.places.len();
                let places = if n == 1 {
                    "1 place".to_string()
                } else {
                    format!("{n} places")
                };
                (format!("{} · {places}", c.bot_words()), true)
            }
        }
    }
}

/// A message's first line, for a row.
fn first_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connected() -> Value {
        json!({
            "app": "discord", "state": "connected", "error": "",
            "bot": {"id": "1144", "name": "loom", "tag": "loom#2210"},
            "invite": "https://discord.com/oauth2/authorize?client_id=1144&scope=bot&permissions=2416069648",
            "you": {"id": "9001", "name": "elliot"}, "code": null,
            "guilds": [{"id": "77", "name": "Aaen", "channels": [
                {"id": "501", "name": "mc-admins"}, {"id": "502", "name": "bugs"}, {"id": "503", "name": "general"}
            ]}],
            "places": [
                {"id": "dm", "guild": "", "name": "", "agents": ["a_1"], "loom": "", "people": [], "everyone": "ignored", "budget": 0, "used": 0, "error": ""},
                {"id": "501", "guild": "77", "name": "mc-admins", "agents": ["a_1", "a_2"], "loom": "", "people": [{"id": "9002", "name": "ola_mc"}], "everyone": "reads", "budget": 200000, "used": 41000, "error": ""},
                {"id": "502", "guild": "77", "name": "bugs", "agents": [], "loom": "", "people": [], "everyone": "reads", "budget": 0, "used": 0, "error": "Missing permission: Manage Webhooks"}
            ]
        })
    }

    fn model() -> Model {
        let mut m = Model {
            synced: true,
            ..Model::default()
        };
        m.take(&json!({"t": "core.data", "what": "agents", "items": [
            {"id": "a_1", "name": "Casper", "color": "periwinkle"},
            {"id": "a_2", "name": "Minecraft", "color": "moss"},
            {"id": "a_3", "name": "Bugbot", "color": "coral"}
        ]}));
        m.chat.open_app(Some(App::Discord));
        assert!(m.take_chat_answer("app.chat_get_1", &json!({"value": {"chat": connected()}})));
        m
    }

    #[test]
    fn it_reads_the_connection_as_the_protocol_gives_it() {
        let c = Connection::of(&connected());
        assert_eq!(c.state, State::Connected);
        assert_eq!(c.bot_words(), "loom#2210");
        assert_eq!(c.you.as_ref().map(|y| y.name.as_str()), Some("elliot"));
        assert_eq!(c.code, None);
        assert_eq!(c.guilds[0].channels.len(), 3);
        let mc = &c.places[1];
        assert_eq!(mc.title(), "#mc-admins");
        assert_eq!(mc.link(), "https://discord.com/channels/77/501");
        assert_eq!(mc.everyone, Everyone::Reads);
        assert_eq!((mc.budget, mc.used), (Budget::Tokens(200_000), 41_000));
        assert_eq!(mc.people[0].shown(), "ola_mc");
        assert_eq!(c.places[0].title(), "Direct messages");
        assert!(c.set_up());
        // Nothing yet: off, with no bot.
        let off = Connection::of(
            &json!({"app": "discord", "state": "off", "bot": null, "you": null, "code": null, "guilds": [], "places": []}),
        );
        assert_eq!(off.state, State::Off);
        assert!(off.bot.is_none() && !off.set_up());
    }

    #[test]
    fn the_card_shows_until_a_place_is_linked_or_the_steps_are_done() {
        let mut m = Model::default();
        m.chat.open_app(Some(App::Discord));
        assert_eq!(m.chat.page(), PageShows::Card);
        m.take_chat(&json!({"state": "off", "places": []}));
        assert_eq!(m.chat.page(), PageShows::Card);
        // Connected, but not in a server yet: still the card.
        m.take_chat(
            &json!({"state": "connected", "bot": {"id": "1", "name": "loom"}, "places": []}),
        );
        assert_eq!(m.chat.page(), PageShows::Card);
        // Set up, with no places: the list, with Add.
        let mut set_up = connected();
        set_up["places"] = json!([]);
        m.take_chat(&set_up);
        assert_eq!(m.chat.page(), PageShows::List);
        // Disconnected with places kept: the list, its connection first.
        m.take_chat(
            &json!({"state": "off", "places": [{"id": "501", "guild": "77", "name": "mc-admins"}]}),
        );
        assert_eq!(m.chat.page(), PageShows::List);
    }

    #[test]
    fn the_steps_tick_as_the_connection_comes() {
        let at = |c: &Value, said: Option<&str>| steps(Some(&Connection::of(c)), said, 1_000);
        // Nothing yet: Open Discord, then the token's field.
        let off = steps(None, None, 0);
        assert_eq!(off.len(), 4);
        assert!(off.iter().all(|s| !s.done));
        assert_eq!(off[0].end, StepEnd::Developers);
        assert_eq!(off[1].end, StepEnd::Token(None));
        assert_eq!(off[2].end, StepEnd::Later);
        assert_eq!(off[3].end, StepEnd::Later);
        // A token Discord turned away says so in its step.
        let bad = steps(None, Some("Discord turned that token away."), 0);
        assert_eq!(
            bad[1].end,
            StepEnd::Token(Some("Discord turned that token away.".into()))
        );
        // Connected: the bot's tag, then Invite and Link.
        let bot = json!({"state": "connected", "bot": {"id": "1", "name": "loom", "tag": "loom#2210"}, "invite": "https://x"});
        let s = at(&bot, None);
        assert!(s[0].done && s[1].done);
        assert_eq!(s[1].end, StepEnd::Done("loom#2210".into(), true));
        assert_eq!(s[2].end, StepEnd::Invite);
        assert_eq!(s[3].end, StepEnd::Link);
        // A code waiting is the one to send; an old one isn't.
        let mut coded = bot.clone();
        coded["code"] = json!({"code": "482177", "until": 5_000});
        assert_eq!(at(&coded, None)[3].end, StepEnd::Code("482177".into()));
        coded["code"]["until"] = json!(500);
        assert_eq!(at(&coded, None)[3].end, StepEnd::Link);
        // All done.
        let all = at(&connected(), None);
        assert!(all.iter().all(|s| s.done));
        assert_eq!(all[2].end, StepEnd::Done("Aaen".into(), false));
        assert_eq!(all[3].end, StepEnd::Done("elliot".into(), false));
        // Failing: the token's field again, for a new one.
        let failing = json!({"state": "failing", "error": "Invalid token", "bot": {"id": "1", "name": "loom"}});
        let f = at(&failing, None);
        assert!(f[0].done && !f[1].done);
        assert_eq!(f[1].end, StepEnd::Token(None));
    }

    #[test]
    fn the_list_has_each_channel_then_direct_messages() {
        let m = model();
        let rows = m.chat_rows();
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["#mc-admins", "#bugs", "Direct messages"]);
        assert_eq!(rows[0].line, "Aaen · Casper, Minecraft");
        assert_eq!(rows[0].dot, Some(Dot::Ok));
        // A place loom can't work in is red; one with no agents is quiet.
        assert_eq!(rows[1].line, "Aaen");
        assert_eq!(rows[1].dot, Some(Dot::Bad));
        assert_eq!(rows[2].line, "Casper");
        assert_eq!(
            m.chat_connection_row(),
            ("loom#2210".to_string(), Some(Dot::Ok))
        );
    }

    #[test]
    fn the_first_place_shows_until_one_is_picked_and_the_connection_while_it_is_down() {
        let mut m = model();
        assert_eq!(m.chat.shows(true).pane, Pane::Item(0));
        m.chat.pick = Pick::Place("dm".into());
        assert_eq!(m.chat.shows(true).pane, Pane::Item(2));
        assert_eq!(
            m.chat.shown_place(m.chat.shows(true)).map(|p| p.id),
            Some("dm".into())
        );
        m.chat.pick = Pick::Connection;
        assert_eq!(m.chat.shows(true).pane, Pane::Overview);
        m.chat.pick = Pick::Add;
        assert_eq!(m.chat.shows(true).pane, Pane::New);
        // One at a time: the list, until one's picked.
        m.chat.pick = Pick::Nothing;
        assert_eq!(
            m.chat.shows(false),
            Shows {
                list: true,
                pane: Pane::Nothing
            }
        );
        // Failing: the connection shows first.
        m.chat_event(&json!({"kind": "chat.updated", "chat": {"state": "failing", "error": "Invalid token\nmore", "places": connected()["places"]}}));
        assert_eq!(m.chat.shows(true).pane, Pane::Overview);
        assert_eq!(
            m.chat_connection_row(),
            ("Invalid token".to_string(), Some(Dot::Bad))
        );
    }

    #[test]
    fn add_offers_the_channels_not_linked_yet() {
        let mut m = model();
        let a = m.chat.addable();
        assert_eq!(
            a.guilds,
            [(
                "Aaen".to_string(),
                vec![("503".to_string(), "general".to_string())]
            )]
        );
        assert!(!a.dm);
        // Linking one: in the list at once, picked, and gone from Add.
        let f = m.chat_add_place("503").unwrap();
        assert_eq!(f["name"], "chat.place");
        assert_eq!(f["args"], json!({"app": "discord", "place": {"id": "503"}}));
        assert_eq!(m.chat.pick, Pick::Place("503".into()));
        assert!(m.chat.addable().guilds.is_empty());
        assert!(m.chat_rows().iter().any(|r| r.title == "#general"));
        // A channel the bot doesn't see isn't one.
        assert!(m.chat_add_place("999").is_none());
        // Removing one: gone at once, and offered again.
        let f = m.chat_remove_place("dm");
        assert_eq!(f["name"], "chat.place.remove");
        assert_eq!(f["args"], json!({"app": "discord", "id": "dm"}));
        assert!(m.chat.addable().dm);
        assert_eq!(m.chat.pick, Pick::Nothing);
    }

    #[test]
    fn a_places_changes_go_as_chat_place_and_show_at_once() {
        let mut m = model();
        let f = m.chat_set_loom("501", "a_2").unwrap();
        assert_eq!(
            f["args"],
            json!({"app": "discord", "place": {"id": "501", "loom": "a_2"}})
        );
        let place = |m: &Model| m.chat.places().into_iter().find(|p| p.id == "501").unwrap();
        assert_eq!(m.chat_loom_words(&place(&m)), "Minecraft");
        // Taking out the agent @loom goes to sends it to whoever fits.
        let f = m.chat_remove_agent("501", "a_2").unwrap();
        assert_eq!(
            f["args"]["place"],
            json!({"id": "501", "agents": ["a_1"], "loom": ""})
        );
        assert_eq!(m.chat_loom_words(&place(&m)), "Whoever fits");
        let f = m.chat_add_agent("501", "a_3").unwrap();
        assert_eq!(f["args"]["place"]["agents"], json!(["a_1", "a_3"]));
        assert!(m.chat_add_agent("501", "a_3").is_none());
        let others: Vec<String> = m
            .chat_other_agents(&place(&m))
            .into_iter()
            .map(|(_, n)| n)
            .collect();
        assert_eq!(others, ["Minecraft"]);
        let loom: Vec<String> = m
            .chat_loom_choices(&place(&m))
            .into_iter()
            .map(|(_, n)| n)
            .collect();
        assert_eq!(loom, ["Whoever fits", "Casper", "Bugbot"]);
        let f = m.chat_set_everyone("501", Everyone::Ignored).unwrap();
        assert_eq!(f["args"]["place"]["everyone"], "ignored");
        let f = m.chat_set_budget("501", Budget::Tokens(500_000)).unwrap();
        assert_eq!(f["args"]["place"]["budget"], 500_000);
        assert_eq!(place(&m).budget, Budget::Tokens(500_000));
        let f = m.chat_set_budget("501", Budget::NoLimit).unwrap();
        assert_eq!(f["args"]["place"]["budget"], "none");
        assert_eq!(place(&m).budget, Budget::NoLimit);
        // A place that isn't there changes nothing.
        assert!(m.chat_set_budget("nope", Budget::Tokens(1)).is_none());
    }

    #[test]
    fn someone_is_added_by_their_id_or_name_and_their_draft_goes() {
        let mut m = model();
        assert!(!m.chat.unsaved("501"));
        assert!(m.chat.keep_draft("501", "@sondre"));
        assert!(m.chat.unsaved("501"));
        assert_eq!(m.chat.draft("501"), "@sondre");
        assert!(!m.chat.unsaved("502"));
        let f = m.chat_add_person("501", "@sondre").unwrap();
        assert_eq!(
            f["args"]["place"]["people"],
            json!([{"id": "9002", "name": "ola_mc"}, {"id": "", "name": "sondre"}])
        );
        assert!(!m.chat.unsaved("501"));
        let f = m.chat_add_person("501", " 9003 ").unwrap();
        assert_eq!(
            f["args"]["place"]["people"][2],
            json!({"id": "9003", "name": ""})
        );
        // Someone there already, or nothing typed, adds nothing.
        assert!(m.chat_add_person("501", "OLA_MC").is_none());
        assert!(m.chat_add_person("501", "  ").is_none());
        let f = m.chat_remove_person("501", 0).unwrap();
        assert_eq!(
            f["args"]["place"]["people"].as_array().map(Vec::len),
            Some(2)
        );
        assert!(m.chat_remove_person("501", 9).is_none());
        // Emptied, the draft goes.
        m.chat.keep_draft("502", "x");
        assert!(m.chat.keep_draft("502", ""));
        assert!(!m.chat.unsaved("502"));
    }

    #[test]
    fn a_token_discord_turns_away_is_said_on_its_step() {
        let mut m = Model::default();
        m.chat.open_app(Some(App::Discord));
        assert!(m.chat_connect("   ").is_none());
        let f = m.chat_connect(" abc.def ").unwrap();
        assert_eq!(f["name"], "chat.connect");
        assert_eq!(f["args"], json!({"app": "discord", "token": "abc.def"}));
        assert!(m.chat_connecting());
        let id = f["id"].as_str().unwrap().to_string();
        assert!(m.take_chat_answer(
            &id,
            &json!({"error": {"code": "bad_token", "message": "401"}})
        ));
        assert!(!m.chat_connecting());
        assert_eq!(
            m.chat.said.as_deref(),
            Some("Discord turned that token away.")
        );
        assert!(m.notices.is_empty());
        // Another command refused: said as a notice, and asked for again.
        m.synced = true;
        let _ = m.chat_fetches();
        assert!(m.chat_fetches().is_empty());
        assert!(m.take_chat_answer(
            "app.chat_place_9",
            &json!({"error": {"code": "bad_request", "message": "That agent isn't yours."}})
        ));
        assert_eq!(m.notices, ["That agent isn't yours."]);
        assert_eq!(m.chat_fetches()[0]["name"], "chat.get");
        // Connecting: the token went, and what Discord said goes.
        m.take_chat(&json!({"state": "connecting", "bot": {"id": "1", "name": "loom"}}));
        assert_eq!(m.chat.said, None);
        assert!(!m.take_chat_answer("app.watch_list_1", &json!({})));
    }

    #[test]
    fn the_connection_is_asked_for_once_caught_up_and_when_it_changed() {
        let mut m = Model::default();
        m.chat.open_app(Some(App::Discord));
        assert!(m.chat_fetches().is_empty());
        m.synced = true;
        assert_eq!(m.chat_fetches()[0]["name"], "chat.get");
        assert!(m.chat_fetches().is_empty());
        m.chat_changed();
        let asked = m.chat_fetches();
        assert_eq!(asked.len(), 1);
        // An instance without chat apps refuses it: nothing's said, and it isn't asked
        // again at every frame.
        let id = asked[0]["id"].as_str().unwrap().to_string();
        assert!(m.take_chat_answer(
            &id,
            &json!({"error": {"code": "unknown_command", "message": "No such command"}})
        ));
        assert!(m.notices.is_empty());
        assert!(m.chat_fetches().is_empty());
        assert_eq!(m.chat.page(), PageShows::Card);
        // Opening the page asks again, with nothing picked.
        m.chat.pick = Pick::Add;
        assert_eq!(m.open_chat_apps().len(), 1);
        assert_eq!(m.chat.pick, Pick::Nothing);
    }

    #[test]
    fn a_days_tokens_are_short() {
        assert_eq!(budget_words(Budget::NoLimit), "No limit");
        assert_eq!(budget_words(Budget::Tokens(0)), "None");
        assert_eq!(budget_words(Budget::Tokens(200_000)), "200k");
        assert_eq!(budget_words(Budget::Tokens(1_000_000)), "1M");
        // No limit is at the top, apart from None.
        assert_eq!(BUDGETS[0], Budget::NoLimit);
        assert_eq!(BUDGETS[1], Budget::Tokens(0));
        assert_eq!(Budget::of(&json!("none")), Some(Budget::NoLimit));
    }

    #[test]
    fn via_and_sent_to_say_where() {
        let v = Via::of(Some(&json!({"app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/77/501/1"}))).unwrap();
        assert_eq!(v.asked_words(), "in #mc-admins");
        assert_eq!(v.sent_words(), "Sent to #mc-admins");
        let dm = Via::of(Some(&json!({"app": "discord", "place": "direct message"}))).unwrap();
        assert_eq!(dm.asked_words(), "in a direct message");
        assert_eq!(dm.sent_words(), "Sent as a direct message");
        assert!(Via::of(None).is_none());
        assert!(Via::of(Some(&Value::Null)).is_none());
        assert!(Via::of(Some(&json!({"app": "discord"}))).is_none());
    }

    #[test]
    fn someone_elses_ask_is_a_line_with_its_status() {
        let m = Model::default();
        let msg = m.message_of(&json!({
            "id": "m_1", "role": "loom", "at": 1,
            "blocks": [{"kind": "chat", "text": "Ola asked in #mc-admins: whitelist my cousin? Sondre_09", "chat": {
                "app": "discord", "place": "#mc-admins", "from": {"id": "9002", "name": "Ola"},
                "text": "whitelist my cousin?\nSondre_09", "conversation": "c_9", "status": "answered",
                "url": "https://discord.com/channels/77/501/2"
            }}]
        }));
        let line = line_of(&msg).unwrap();
        assert_eq!(line.from.name, "Ola");
        assert_eq!(line.ask(), "whitelist my cousin? Sondre_09");
        assert_eq!(line.status, Status::Answered);
        assert_eq!(line.status.words(), "Answered");
        assert_eq!(line.conversation, "c_9");
        assert_eq!(
            line.spoken(),
            "Ola asked in #mc-admins: whitelist my cousin? Sondre_09 · Answered"
        );
        let dm = ChatLine {
            place: "direct message".into(),
            ..(*line).clone()
        };
        assert_eq!(
            dm.spoken(),
            "Ola asked in a direct message: whitelist my cousin? Sondre_09 · Answered"
        );
        // Its words stay as the block's text, for anything that draws no more.
        assert!(msg.blocks[0].text.starts_with("Ola asked"));
        for (status, words) in [
            ("working", "Working"),
            ("waiting", "Waiting on you"),
            ("failed", "Failed"),
            ("refused", "Over today's limit"),
        ] {
            assert_eq!(Status::of(status).words(), words);
        }
        // An agent's message, or another of loom's lines, isn't one.
        let other = m.message_of(
            &json!({"id": "m_2", "role": "loom", "blocks": [{"kind": "mark", "mark": "fresh"}]}),
        );
        assert!(line_of(&other).is_none());
        let reply = m.message_of(
            &json!({"id": "m_3", "role": "agent", "blocks": [{"kind": "chat", "chat": {}}]}),
        );
        assert!(line_of(&reply).is_none());
    }

    #[test]
    fn a_message_says_where_it_was_asked_and_where_its_reply_went() {
        let m = Model::default();
        let asked = m.message_of(&json!({
            "id": "m_1", "role": "person", "at": 1, "blocks": [{"kind": "text", "text": "why did the server restart?"}],
            "via": {"app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/77/501/3"}
        }));
        assert_eq!(
            asked.via.as_ref().map(|v| v.asked_words()),
            Some("in #mc-admins".into())
        );
        assert!(asked.sent_to.is_none());
        let reply = m.message_of(&json!({
            "id": "m_2", "role": "agent", "at": 2, "blocks": [{"kind": "text", "text": "It ran out of memory."}],
            "sent_to": {"app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/77/501/4"}
        }));
        assert_eq!(
            reply.sent_to.as_ref().map(|v| v.sent_words()),
            Some("Sent to #mc-admins".into())
        );
        let plain = m.message_of(&json!({"id": "m_3", "role": "person", "blocks": []}));
        assert!(plain.via.is_none() && plain.sent_to.is_none());
    }

    #[test]
    fn someone_elses_message_in_the_thread_is_theirs_and_the_persons_own_isnt() {
        let m = Model::default();
        let via = json!({"app": "discord", "place": "#mc-admins", "url": "https://discord.com/channels/77/501/5"});
        let ola = m.message_of(&json!({
            "id": "m_1", "role": "person", "from": "discord:9002", "at": 1,
            "blocks": [{"kind": "text", "text": "can you whitelist my cousin?"}],
            "outside": {"name": "Ola"}, "via": via
        }));
        assert_eq!(
            ola.theirs(),
            Some(&Who {
                id: "9002".into(),
                name: "Ola".into()
            })
        );
        assert_eq!(on_app(ola.via.as_ref()), "on Discord");
        // The person's own, from Discord too, has no `outside`.
        let own = m.message_of(&json!({
            "id": "m_2", "role": "person", "from": "discord", "at": 2,
            "blocks": [{"kind": "text", "text": "go ahead"}], "via": via
        }));
        assert!(own.theirs().is_none());
        // Nor is a message typed in the app, or an agent's.
        let typed =
            m.message_of(&json!({"id": "m_3", "role": "person", "from": "d_1", "blocks": []}));
        assert!(typed.theirs().is_none());
        let reply = m.message_of(
            &json!({"id": "m_4", "role": "agent", "outside": {"name": "Ola"}, "blocks": []}),
        );
        assert!(reply.theirs().is_none());
        // With no id in `from`, their name tells them apart.
        let nameless =
            outside_of(&json!({"role": "person", "from": "discord", "outside": {"name": "Ola"}}))
                .unwrap();
        assert_eq!((nameless.id.as_str(), nameless.key()), ("", "Ola"));
        assert_eq!(on_app(None), "on Discord");
        assert_eq!(
            on_app(Some(&Via {
                app: "slack".into(),
                place: "#ops".into(),
                url: String::new()
            })),
            "on Slack"
        );
    }

    #[test]
    fn an_avatar_keeps_its_colour_and_initial() {
        let ola = Who {
            id: "9002".into(),
            name: "Ola".into(),
        };
        assert_eq!(avatar_color(&ola), avatar_color(&ola.clone()));
        assert_eq!(initial("ola_mc"), "O");
        assert_eq!(initial("_9"), "9");
        assert_eq!(initial(""), "?");
        assert_eq!(
            typed_who("@ola"),
            Some(Who {
                id: String::new(),
                name: "ola".into()
            })
        );
        assert_eq!(
            typed_who("123"),
            Some(Who {
                id: "123".into(),
                name: String::new()
            })
        );
        assert_eq!(typed_who(" @ "), None);
    }

    #[test]
    fn the_page_opens_on_a_tile_per_app_and_each_opens_its_page() {
        let mut m = Model {
            synced: true,
            ..Model::default()
        };
        assert_eq!(m.chat.page(), PageShows::Tiles);
        // An instance before 0.7.5 says Discord alone: no Telegram tile.
        assert!(m.take_chat_answer("app.chat_get_1", &json!({"value": {"chat": connected()}})));
        assert_eq!(m.chat.apps(), vec![App::Discord]);
        assert_eq!(
            m.chat_tile(App::Discord),
            ("loom#2210 · 3 places".into(), true)
        );
        let telegram = json!({
            "app": "telegram", "state": "connected", "error": "",
            "bot": {"id": "777", "name": "loom", "username": "aaen_loom_bot", "reads": false},
            "invite": "https://t.me/aaen_loom_bot?startgroup=true",
            "you": null, "code": null, "link": "",
            "groups": [{"id": "-1001234", "name": "Minecraft crew", "kind": "supergroup", "forum": false}],
            "places": [{"id": "-1001234", "guild": "", "name": "Minecraft crew", "kind": "group", "agents": ["a_2"],
                "loom": "", "people": [{"id": "", "name": "ola_mc"}], "everyone": "reads", "budget": 200000,
                "used": 0, "error": "", "commands": {"a_2": "/minecraft"}}]
        });
        m.chat_event(&json!({"chat": connected(), "chats": [connected(), telegram]}));
        assert_eq!(m.chat.apps(), vec![App::Discord, App::Telegram]);
        assert_eq!(
            m.chat_tile(App::Telegram),
            ("@aaen_loom_bot · 1 place".into(), true)
        );
        // Telegram's page: its groups, by their titles, and its commands.
        m.chat.open_app(Some(App::Telegram));
        assert_eq!(m.chat.page(), PageShows::List);
        let place = m.chat.places()[0].clone();
        assert_eq!(place.title(), "Minecraft crew");
        assert_eq!(place.link(), "https://t.me/c/1234");
        assert_eq!(place.tag("a_2", "Minecraft"), "/minecraft");
        assert_eq!(m.chat_connection_row().0, "Link your account");
        // What's sent is Telegram's.
        let f = m.chat_link();
        assert_eq!(f["args"], json!({"app": "telegram"}));
        // Back to the tiles.
        m.chat.open_app(None);
        assert_eq!(m.chat.page(), PageShows::Tiles);
        assert!(m.chat.conn.is_none());
    }
}
