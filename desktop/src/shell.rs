//! What the app reaches in the system: the tray (the menu bar on a Mac), notifications,
//! starting at login, and keeping the window in the tray when it's closed (docs/architecture.md, "An
//! instance in the desktop app": "It keeps running").

/// What the person did in the tray.
#[derive(Debug, PartialEq)]
pub enum TrayAction {
    Open,
    Quit,
    StartAtLogin(bool),
    CheckUpdates,
}

#[cfg(target_os = "linux")]
pub use sni::Tray;
#[cfg(not(target_os = "linux"))]
pub use tray::Tray;

/// The tray on Linux: a StatusNotifierItem over D-Bus (ksni), which the bar draws, as
/// Omarchy's, KDE's and waybar's do. tray-icon draws through GTK, whose loop GPUI doesn't
/// run. Its icon is the mark as a symbolic icon, which the bar tints to its own ink, with
/// a dot while a reply waits and the window is closed (`set_waiting`). A click opens the
/// window; the menu is the one Windows and the Mac have. It comes up on a thread of its
/// own, and while no bar has taken it, closing the window quits (`keeps_in_tray`); a
/// loom started in the background stays hidden, and opening it from the launchers shows it.
#[cfg(target_os = "linux")]
mod sni {
    use super::TrayAction;
    use ksni::blocking::TrayMethods as _;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    static ACTIONS: Mutex<Vec<TrayAction>> = Mutex::new(Vec::new());

    /// Whether a bar shows the tray, so the window can be closed into it.
    pub static UP: AtomicBool = AtomicBool::new(false);

    /// The icons' names, symbolic so a bar tints them: the mark, and the mark with a dot.
    pub(super) const ICON: &str = "loom-symbolic";
    pub(super) const ICON_WAITING: &str = "loom-waiting-symbolic";

    /// What the tray shows, which its D-Bus service reads.
    pub(super) struct Item {
        pub(super) login: bool,
        pub(super) waiting: bool,
        /// Where the icons are, for a bar that looks there rather than in the theme.
        pub(super) theme_path: String,
        pub(super) pixmap: Vec<ksni::Icon>,
        pub(super) pixmap_waiting: Vec<ksni::Icon>,
    }

    fn act(a: TrayAction) {
        if let Ok(mut all) = ACTIONS.lock() {
            all.push(a);
        }
        crate::wake::wake();
    }

    impl ksni::Tray for Item {
        fn id(&self) -> String {
            "loom".into()
        }

        fn title(&self) -> String {
            "loom".into()
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            act(TrayAction::Open);
        }

        fn status(&self) -> ksni::Status {
            if self.waiting {
                ksni::Status::NeedsAttention
            } else {
                ksni::Status::Active
            }
        }

        fn icon_theme_path(&self) -> String {
            self.theme_path.clone()
        }

        fn icon_name(&self) -> String {
            if self.waiting { ICON_WAITING } else { ICON }.into()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            if self.waiting {
                self.pixmap_waiting.clone()
            } else {
                self.pixmap.clone()
            }
        }

        fn attention_icon_name(&self) -> String {
            ICON_WAITING.into()
        }

        fn attention_icon_pixmap(&self) -> Vec<ksni::Icon> {
            self.pixmap_waiting.clone()
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: "loom".into(),
                ..Default::default()
            }
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::{CheckmarkItem, StandardItem};
            vec![
                StandardItem {
                    label: "Open loom".into(),
                    activate: Box::new(|_: &mut Item| act(TrayAction::Open)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                CheckmarkItem {
                    label: "Start at login".into(),
                    checked: self.login,
                    activate: Box::new(|t: &mut Item| {
                        t.login = !t.login;
                        act(TrayAction::StartAtLogin(t.login));
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Check for updates".into(),
                    activate: Box::new(|_: &mut Item| act(TrayAction::CheckUpdates)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "Quit loom".into(),
                    activate: Box::new(|_: &mut Item| act(TrayAction::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }

        fn watcher_online(&self) {
            UP.store(true, Ordering::Relaxed);
        }

        fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
            UP.store(false, Ordering::Relaxed);
            // Kept, for the bar to take it again once it's back.
            true
        }
    }

    pub struct Tray {
        handle: Arc<Mutex<Option<ksni::blocking::Handle<Item>>>>,
        waiting: AtomicBool,
    }

    impl Tray {
        pub fn new(start_at_login: bool) -> Option<Tray> {
            let handle = Arc::new(Mutex::new(None));
            let slot = handle.clone();
            // Connecting to D-Bus and the bar takes a moment, off the window's thread.
            std::thread::spawn(move || {
                let (theme_path, pixmap, pixmap_waiting) = super::tray_icons();
                let item = Item {
                    login: start_at_login,
                    waiting: false,
                    theme_path,
                    pixmap,
                    pixmap_waiting,
                };
                match item.spawn() {
                    Ok(h) => {
                        UP.store(true, Ordering::Relaxed);
                        if let Ok(mut s) = slot.lock() {
                            *s = Some(h);
                        }
                    }
                    // Started at login or by an update with no tray, the window stays
                    // hidden all the same: opening loom from the launchers shows it
                    // (single.rs), and closing it then quits.
                    Err(e) => eprintln!("loom: no tray, so closing the window quits loom: {e}"),
                }
            });
            Some(Tray {
                handle,
                waiting: AtomicBool::new(false),
            })
        }

        /// Changes what the tray shows, once it's up; `first` says whether to.
        fn update(&self, first: impl FnOnce() -> bool, f: impl FnOnce(&mut Item) + Send + 'static) {
            if let Ok(h) = self.handle.lock() {
                if let Some(h) = h.as_ref() {
                    if first() {
                        h.update(f);
                    }
                }
            }
        }

        /// Ticks "Start at login" as it is, after Settings changed it.
        pub fn set_login(&self, on: bool) {
            self.update(|| true, move |t| t.login = on);
        }

        /// Shows the dot while a reply waits and the window is closed, telling the bar
        /// only when that changes.
        pub fn set_waiting(&self, on: bool) {
            self.update(
                || self.waiting.swap(on, Ordering::Relaxed) != on,
                move |t| t.waiting = on,
            );
        }

        /// What happened in the tray since the last look.
        pub fn actions(&self) -> Vec<TrayAction> {
            taken()
        }
    }

    pub(super) fn taken() -> Vec<TrayAction> {
        ACTIONS
            .lock()
            .map(|mut a| std::mem::take(&mut *a))
            .unwrap_or_default()
    }
}

/// The tray's icons on Linux, written where every bar looks, in the person's own hicolor
/// theme (`~/.local/share/icons`), each start: the mark and the mark with a dot, 64 px, as
/// symbolic icons the bar tints. Gives that folder, for a bar that's told where to look,
/// and the same two drawn in light ink, for a bar that takes pixels and doesn't tint them.
#[cfg(target_os = "linux")]
fn tray_icons() -> (String, Vec<ksni::Icon>, Vec<ksni::Icon>) {
    let mark = include_bytes!("../../design/logo/png/light-64.png");
    let light = include_bytes!("../../design/logo/png/dark-64.png");
    let mut theme_path = String::new();
    if let Some(home) = data_home() {
        let icons = home.join("icons");
        let apps = icons.join("hicolor/64x64/apps");
        let wrote = std::fs::create_dir_all(&apps).and_then(|_| {
            for (name, png) in [
                (sni::ICON, Some(mark.to_vec())),
                (sni::ICON_WAITING, with_dot(mark)),
            ] {
                let Some(png) = png else { continue };
                let file = apps.join(format!("{name}.png"));
                if std::fs::read(&file).ok().as_deref() != Some(&png[..]) {
                    std::fs::write(&file, png)?;
                }
            }
            Ok(())
        });
        match wrote {
            Ok(()) => theme_path = icons.to_string_lossy().into_owned(),
            Err(e) => eprintln!("loom: the tray's icons weren't written: {e}"),
        }
    }
    let pixmap = |png: Option<Vec<u8>>| png.and_then(|p| argb(&p)).into_iter().collect();
    (
        theme_path,
        pixmap(Some(light.to_vec())),
        pixmap(with_dot(light)),
    )
}

/// The mark with the dot the rail shows on an agent with a reply waiting, in its top
/// right corner, cut clear of the mark around it, in the mark's own ink.
#[cfg(any(target_os = "linux", test))]
fn with_dot(png: &[u8]) -> Option<Vec<u8>> {
    let mut image = image::load_from_memory(png).ok()?.to_rgba8();
    let ink = *image.pixels().max_by_key(|p| p.0[3])?;
    let side = image.width() as f32;
    let (cx, cy) = (side * 0.8, side * 0.2);
    let (dot, clear) = (side * 0.14, side * 0.2);
    for (x, y, p) in image.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
        if d <= dot + 0.5 {
            // Smoothed over its last pixel.
            let a = ((dot + 0.5 - d).clamp(0.0, 1.0) * 255.0) as u8;
            *p = image::Rgba([ink.0[0], ink.0[1], ink.0[2], a]);
        } else if d <= clear {
            p.0[3] = 0;
        }
    }
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some(out)
}

/// A PNG as a StatusNotifierItem's pixels: ARGB, each in network byte order.
#[cfg(target_os = "linux")]
fn argb(png: &[u8]) -> Option<ksni::Icon> {
    let image = image::load_from_memory(png).ok()?.to_rgba8();
    let (width, height) = (image.width() as i32, image.height() as i32);
    let data = image
        .pixels()
        .flat_map(|p| [p.0[3], p.0[0], p.0[1], p.0[2]])
        .collect();
    Some(ksni::Icon {
        width,
        height,
        data,
    })
}

#[cfg(not(target_os = "linux"))]
mod tray {
    use super::TrayAction;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

    static MENU_EVENTS: std::sync::Mutex<Vec<MenuEvent>> = std::sync::Mutex::new(Vec::new());
    static TRAY_EVENTS: std::sync::Mutex<Vec<TrayIconEvent>> = std::sync::Mutex::new(Vec::new());

    pub struct Tray {
        _icon: TrayIcon,
        open: MenuItem,
        quit: MenuItem,
        login: CheckMenuItem,
        updates: MenuItem,
    }

    fn icon() -> Option<tray_icon::Icon> {
        // The mark in light ink, for the taskbar's dark default. On a Mac it's a template
        // image, which the menu bar draws in its own ink, so only its shape counts.
        #[cfg(not(target_os = "macos"))]
        let bytes: &[u8] = include_bytes!("../../design/logo/png/dark-32.png");
        #[cfg(target_os = "macos")]
        let bytes: &[u8] = include_bytes!("../../design/logo/png/dark-64.png");
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .ok()?;
        let mut buf = vec![0; reader.output_buffer_size()?];
        let info = reader.next_frame(&mut buf).ok()?;
        if info.color_type != png::ColorType::Rgba {
            return None;
        }
        tray_icon::Icon::from_rgba(buf[..info.buffer_size()].to_vec(), info.width, info.height).ok()
    }

    impl Tray {
        pub fn new(start_at_login: bool) -> Option<Tray> {
            let open = MenuItem::new("Open loom", true, None);
            let login = CheckMenuItem::new("Start at login", true, start_at_login, None);
            let updates = MenuItem::new("Check for updates", true, None);
            let quit = MenuItem::new("Quit loom", true, None);
            let menu = Menu::new();
            menu.append_items(&[
                &open,
                &PredefinedMenuItem::separator(),
                &login,
                &updates,
                &PredefinedMenuItem::separator(),
                &quit,
            ])
            .ok()?;
            // On Windows a click opens the window and the menu is the right button's; a Mac's
            // menu bar opens the menu on a click.
            let mut b = TrayIconBuilder::new()
                .with_tooltip("loom")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(cfg!(target_os = "macos"));
            if let Some(i) = icon() {
                #[cfg(target_os = "macos")]
                let with = b.with_icon_templated(i);
                #[cfg(not(target_os = "macos"))]
                let with = b.with_icon(i);
                b = with;
            }
            let icon = b.build().ok()?;
            // What happens in the tray waits here, and wakes the window's task to look.
            MenuEvent::set_event_handler(Some(|e: MenuEvent| {
                if let Ok(mut m) = MENU_EVENTS.lock() {
                    m.push(e);
                }
                crate::wake::wake();
            }));
            TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
                if let TrayIconEvent::Click { .. } = e {
                    if let Ok(mut t) = TRAY_EVENTS.lock() {
                        t.push(e);
                    }
                    crate::wake::wake();
                }
            }));
            Some(Tray {
                _icon: icon,
                open,
                quit,
                login,
                updates,
            })
        }

        /// Ticks "Start at login" as it is, after Settings changed it.
        pub fn set_login(&self, on: bool) {
            self.login.set_checked(on);
        }

        /// A dot on the icon is Linux's alone (`sni`).
        pub fn set_waiting(&self, _on: bool) {}

        /// What happened in the tray since the last look.
        pub fn actions(&self) -> Vec<TrayAction> {
            let mut out = Vec::new();
            let menu = MENU_EVENTS
                .lock()
                .map(|mut m| std::mem::take(&mut *m))
                .unwrap_or_default();
            let tray = TRAY_EVENTS
                .lock()
                .map(|mut t| std::mem::take(&mut *t))
                .unwrap_or_default();
            for e in menu {
                if e.id == *self.open.id() {
                    out.push(TrayAction::Open);
                } else if e.id == *self.quit.id() {
                    out.push(TrayAction::Quit);
                } else if e.id == *self.login.id() {
                    out.push(TrayAction::StartAtLogin(self.login.is_checked()));
                } else if e.id == *self.updates.id() {
                    out.push(TrayAction::CheckUpdates);
                }
            }
            for e in tray {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: tray_icon::MouseButtonState::Up,
                    ..
                } = e
                {
                    out.push(TrayAction::Open);
                }
            }
            out
        }
    }
}

/// What a notification is about: the server's folder ("" for the one on screen first),
/// the agent and the conversation, which a click on it opens; and for a view's
/// reminder, the reply it's in, which the chat goes to, or the app it's of, which
/// opens on its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub server: String,
    pub agent: String,
    pub conversation: String,
    pub message: String,
    pub app: String,
}

/// The notifications clicked since the app last looked, in the order they were.
static CLICKED: std::sync::Mutex<Vec<About>> = std::sync::Mutex::new(Vec::new());

/// The notifications clicked since the last call.
pub fn clicked() -> Vec<About> {
    CLICKED
        .lock()
        .map(|mut c| std::mem::take(&mut *c))
        .unwrap_or_default()
}

/// What a notification sounds with, as the core said (`core.notify`'s `sound`): none, the
/// system's notification sound, or one of loom's at a volume.
#[derive(Clone, Debug, PartialEq)]
pub enum Sound {
    None,
    System,
    Loom(String, f32),
}

impl Sound {
    /// The sound a `core.notify` names: "" for none, `default` for the system's, or the
    /// file of one of loom's.
    pub fn of(named: &str, volume: f32) -> Sound {
        match named {
            "" => Sound::None,
            "default" => Sound::System,
            file => Sound::Loom(file.to_string(), volume),
        }
    }
}

/// A notification showing, until the core takes it back once it's read or answered
/// (`core.unnotify`): the server it came from, the core's tag for it, the conversation
/// it's about, and the system's own id for it.
#[derive(Clone, Debug, PartialEq)]
struct Showing {
    server: String,
    tag: String,
    conversation: String,
    id: String,
}

/// The notifications showing, the oldest first, as many as `MOST_SHOWING`.
static SHOWING: std::sync::Mutex<Vec<Showing>> = std::sync::Mutex::new(Vec::new());

#[cfg(any(windows, target_os = "macos"))]
const MOST_SHOWING: usize = 200;

/// Keeps `s` until it's taken back.
#[cfg(any(windows, target_os = "macos"))]
fn keep_showing(s: Showing) {
    if s.tag.is_empty() {
        return;
    }
    if let Ok(mut showing) = SHOWING.lock() {
        showing.push(s);
        if showing.len() > MOST_SHOWING {
            showing.remove(0);
        }
    }
}

/// The system's ids of the notifications from `server` that `tags` name, and, with a
/// `conversation`, of every one about it, which stop being kept.
fn taken_back(
    showing: &mut Vec<Showing>,
    server: &str,
    tags: &[String],
    conversation: &str,
) -> Vec<String> {
    let mut ids = Vec::new();
    showing.retain(|s| {
        let gone = s.server == server
            && (tags.contains(&s.tag)
                || (!conversation.is_empty() && s.conversation == conversation));
        if gone {
            ids.push(s.id.clone());
        }
        !gone
    });
    ids
}

/// Takes back what a `core.unnotify` from the core of `server` names: from Action
/// Center on Windows, and from the Notification Centre on a Mac.
pub fn unnotify(server: &str, frame: &serde_json::Value) {
    let tags: Vec<String> = frame
        .get("tags")
        .and_then(serde_json::Value::as_array)
        .map(|t| {
            t.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let conversation = frame
        .get("conversation")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let ids = match SHOWING.lock() {
        Ok(mut showing) => taken_back(&mut showing, server, &tags, conversation),
        Err(_) => return,
    };
    if !ids.is_empty() {
        remove_shown(&ids);
    }
}

/// The group every loom toast is in, which with its tag finds it in Action Center.
#[cfg(windows)]
const GROUP: &str = "loom";

/// A toast's XML: its title and body, silent but for the system's notification sound
/// when it has it.
#[cfg(any(windows, test))]
fn toast_xml(title: &str, body: &str, system_sound: bool) -> String {
    let escape = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&apos;")
    };
    let audio = if system_sound {
        ""
    } else {
        "<audio silent=\"true\"/>"
    };
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual>{audio}</toast>",
        escape(title),
        escape(body)
    )
}

/// A system notification, with its sound or without. One of loom's own the app plays
/// itself, at its volume and not while Focus Assist or Do Not Disturb is on, so the
/// toast stays silent. A click on it, while the app runs, opens what it's about. `tag`
/// is the core's for it, which takes it back from Action Center once it's read.
#[cfg(windows)]
pub fn notify(title: &str, body: &str, about: Option<About>, sound: Sound, tag: &str) {
    use windows::core::HSTRING;
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let id = format!(
        "n{}",
        COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let server = about.as_ref().map(|a| a.server.clone()).unwrap_or_default();
    let conversation = about
        .as_ref()
        .map(|a| a.conversation.clone())
        .unwrap_or_default();
    let shown = (|| -> windows::core::Result<()> {
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(toast_xml(
            title,
            body,
            sound == Sound::System,
        )))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        toast.SetTag(&HSTRING::from(id.as_str()))?;
        toast.SetGroup(&HSTRING::from(GROUP))?;
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            if let (Some(a), Ok(mut c)) = (about.clone(), CLICKED.lock()) {
                c.push(a);
            }
            crate::wake::wake();
            Ok(())
        }))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id()))?.Show(&toast)
    })();
    match shown {
        Ok(()) => keep_showing(Showing {
            server,
            tag: tag.to_string(),
            conversation,
            id,
        }),
        Err(e) => eprintln!("loom: the notification didn't show: {e}"),
    }
    if let Sound::Loom(file, volume) = &sound {
        crate::sound::play(file, *volume);
    }
}

/// Takes the toasts `ids` back, out of Action Center too.
#[cfg(windows)]
fn remove_shown(ids: &[String]) {
    use windows::core::HSTRING;
    use windows::UI::Notifications::ToastNotificationManager;
    let Ok(history) = ToastNotificationManager::History() else {
        return;
    };
    for id in ids {
        if let Err(e) = history.RemoveGroupedTagWithId(
            &HSTRING::from(id.as_str()),
            &HSTRING::from(GROUP),
            &HSTRING::from(app_id()),
        ) {
            eprintln!("loom: the notification wasn't taken back: {e}");
        }
    }
}

/// Takes the notifications `ids` back, delivered or not yet.
#[cfg(target_os = "macos")]
fn remove_shown(ids: &[String]) {
    crate::mac::withdraw(ids);
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn remove_shown(_ids: &[String]) {}

/// The notifications waiting for the window's task to post, which on a Mac goes through
/// UNUserNotificationCenter (`mac::notify`), on the main thread.
#[cfg(target_os = "macos")]
static TO_POST: std::sync::Mutex<Vec<Note>> = std::sync::Mutex::new(Vec::new());

/// A notification waiting: its title, its body, what it's about, what it sounds with
/// and the core's tag for it.
#[cfg(target_os = "macos")]
type Note = (String, String, Option<About>, Sound, String);

/// A system notification, with the system's notification sound, one of loom's by name
/// (so Focus silences it as any app's), or none. A click on it opens what it's about. It
/// goes out from the window's task (`post_notifications`). `tag` is the core's for it,
/// which takes it back from the Notification Centre once it's read.
#[cfg(target_os = "macos")]
pub fn notify(title: &str, body: &str, about: Option<About>, sound: Sound, tag: &str) {
    if let Ok(mut n) = TO_POST.lock() {
        n.push((
            title.to_string(),
            body.to_string(),
            about,
            sound,
            tag.to_string(),
        ));
    }
    crate::wake::wake();
}

/// A notification's tag, which comes back when it's clicked: a count, so a newer one
/// doesn't replace it, and what it's about.
#[cfg(any(target_os = "macos", test))]
fn tag_of(n: u64, about: &About) -> String {
    format!(
        "{n}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}",
        about.server, about.agent, about.conversation, about.message, about.app
    )
}

/// What a clicked notification's tag says it's about.
#[cfg(any(target_os = "macos", test))]
fn about_of(tag: &str) -> Option<About> {
    let mut parts = tag.split('\u{1f}').skip(1);
    Some(About {
        server: parts.next()?.to_string(),
        agent: parts.next()?.to_string(),
        conversation: parts.next()?.to_string(),
        message: parts.next().unwrap_or_default().to_string(),
        app: parts.next().unwrap_or_default().to_string(),
    })
}

/// Posts the notifications waiting, from the window's task.
#[cfg(target_os = "macos")]
pub fn post_notifications(_cx: &gpui_kit::App) {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let waiting = TO_POST
        .lock()
        .map(|mut n| std::mem::take(&mut *n))
        .unwrap_or_default();
    for (title, body, about, sound, core_tag) in waiting {
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let about = about.unwrap_or_default();
        let id = tag_of(n, &about);
        crate::mac::notify(&id, &title, &body, &sound);
        keep_showing(Showing {
            server: about.server,
            tag: core_tag,
            conversation: about.conversation,
            id,
        });
    }
}

#[cfg(not(target_os = "macos"))]
pub fn post_notifications(_cx: &gpui_kit::App) {}

/// Hears each click on loom's notifications, for `clicked`.
#[cfg(target_os = "macos")]
pub fn hear_notifications(_cx: &gpui_kit::App) {
    crate::mac::hear_notifications(|tag| {
        if let (Some(a), Ok(mut c)) = (about_of(tag), CLICKED.lock()) {
            c.push(a);
        }
        crate::wake::wake();
    });
}

#[cfg(not(target_os = "macos"))]
pub fn hear_notifications(_cx: &gpui_kit::App) {}

/// A system notification, with the system's notification sound, or silent with one of
/// loom's, which the app plays itself at its volume (sound.rs).
#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn notify(title: &str, body: &str, _about: Option<About>, sound: Sound, _tag: &str) {
    let mut n = notify_rust::Notification::new();
    n.summary(title).body(body);
    match &sound {
        Sound::System => {
            n.sound_name("message-new-instant");
        }
        Sound::Loom(..) | Sound::None => {
            n.hint(notify_rust::Hint::SuppressSound(true));
        }
    }
    if let Err(e) = n.show() {
        eprintln!("loom: the notification didn't show: {e}");
    }
    if let Sound::Loom(file, volume) = &sound {
        crate::sound::play(file, *volume);
    }
}

/// The id loom-setup gives loom's Start menu shortcut (desktop/setup), which Windows
/// shows notifications under.
#[cfg(windows)]
const APP_ID: &str = "AaenStudios.Loom";

/// loom's own id once the installer has registered it, and otherwise PowerShell's, which
/// Windows still shows notifications for.
#[cfg(windows)]
fn app_id() -> &'static str {
    let installed = std::env::var("APPDATA").is_ok_and(|d| {
        std::path::Path::new(&d)
            .join(r"Microsoft\Windows\Start Menu\Programs\loom.lnk")
            .exists()
    });
    if installed {
        APP_ID
    } else {
        "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe"
    }
}

/// The app icon, dark or light (`Prefs::dark_icon`), only when it changes. `by_system`
/// leaves it to the system where the system can follow its own appearance, as macOS 26
/// does from the app's Assets.car (scripts/mac.calx).
pub fn follow_theme(hwnd: isize, dark: bool, by_system: bool) {
    use std::sync::atomic::{AtomicU8, Ordering};
    static SHOWN: AtomicU8 = AtomicU8::new(0);
    let now = 1 + u8::from(dark) + 2 * u8::from(by_system);
    if SHOWN.swap(now, Ordering::Relaxed) == now {
        return;
    }
    #[cfg(windows)]
    windows_icon(hwnd, dark);
    #[cfg(target_os = "macos")]
    crate::mac::set_dock_icon(dark, by_system);
    #[cfg(not(windows))]
    let _ = hwnd;
}

/// The app icon on Windows: loom.exe carries the light one first and the dark one
/// second (build.rs). The window's and the taskbar's icon change at once; loom's Start
/// menu and desktop shortcuts are pointed at the matching one, which Explorer shows
/// from then on, on a thread of their own.
#[cfg(windows)]
fn windows_icon(hwnd: isize, dark: bool) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let id: usize = if dark { 2 } else { 1 };
    // SAFETY: icons from this program's own resources, shared so they're never freed,
    // given to its own window.
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        for (which, side) in [
            (ICON_BIG, GetSystemMetrics(SM_CXICON)),
            (ICON_SMALL, GetSystemMetrics(SM_CXSMICON)),
        ] {
            let icon = LoadImageW(inst, id as _, IMAGE_ICON, side, side, LR_SHARED);
            if !icon.is_null() && hwnd != 0 {
                SendMessageW(hwnd as _, WM_SETICON, which as usize, icon as isize);
            }
        }
    }
    std::thread::spawn(move || {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut links = Vec::new();
        if let Ok(d) = std::env::var("APPDATA") {
            links.push(
                std::path::Path::new(&d).join(r"Microsoft\Windows\Start Menu\Programs\loom.lnk"),
            );
        }
        if let Ok(d) = std::env::var("USERPROFILE") {
            links.push(std::path::Path::new(&d).join(r"Desktop\Loom.lnk"));
            links.push(std::path::Path::new(&d).join(r"Desktop\loom.lnk"));
        }
        for lnk in links {
            if lnk.exists() {
                if let Err(e) = point_icon(&lnk, &exe, if dark { 1 } else { 0 }) {
                    eprintln!("loom: {} keeps its icon: {e}", lnk.display());
                }
            }
        }
    });
}

/// Points the shortcut at `lnk`, if it opens `exe`, at `exe`'s icon number `index`,
/// keeping everything else it has, such as its AppUserModelID.
#[cfg(windows)]
fn point_icon(
    lnk: &std::path::Path,
    exe: &std::path::Path,
    index: i32,
) -> windows::core::Result<()> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_UPDATEITEM, SHCNF_PATHW,
    };
    // The same file, however each path is spelt: a shortcut keeps the long path, and a
    // program's own can have short 8.3 names in it, as C:\Users\RUNNER~1 does.
    let same = |a: &[u16], b: &std::path::Path| {
        let end = a.iter().position(|&c| c == 0).unwrap_or(a.len());
        let a = std::path::PathBuf::from(String::from_utf16_lossy(&a[..end]));
        match (std::fs::canonicalize(&a), std::fs::canonicalize(b)) {
            (Ok(x), Ok(y)) => x == y,
            _ => a
                .to_string_lossy()
                .eq_ignore_ascii_case(&b.to_string_lossy()),
        }
    };
    // SAFETY: COM on this thread, for a shell link that's loaded, read, changed only
    // if it's loom's and its icon differs, saved and released.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        let path = HSTRING::from(lnk.as_os_str());
        file.Load(&path, STGM_READWRITE)?;
        let mut target = [0u16; 1024];
        link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
        if !same(&target, exe) {
            return Ok(());
        }
        let mut icon = [0u16; 1024];
        let mut now = -1;
        link.GetIconLocation(&mut icon, &mut now)?;
        if now == index && same(&icon, exe) {
            return Ok(());
        }
        link.SetIconLocation(&HSTRING::from(exe.as_os_str()), index)?;
        file.Save(&path, true)?;
        use std::os::windows::ffi::OsStrExt;
        let wide: Vec<u16> = lnk.as_os_str().encode_wide().chain(Some(0)).collect();
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW,
            Some(wide.as_ptr() as _),
            None,
        );
    }
    Ok(())
}

/// Hands the update at `setup`, the new release's loom-setup.exe that the core
/// downloaded and checked against the signed manifest, to that setup, for the app to
/// quit after. The setup waits for this program to end, checks its own signature,
/// swaps loom.exe, starts the new one (in the tray when `background`) and puts the old
/// one back if the new one doesn't start (desktop/setup).
#[cfg(windows)]
pub fn apply_update(setup: &std::path::Path, background: bool) -> std::io::Result<()> {
    let mut started = std::process::Command::new(setup);
    started
        .arg("--update")
        .arg("--pid")
        .arg(std::process::id().to_string());
    if background {
        started.arg("--background");
    }
    started.spawn()?;
    Ok(())
}

/// Hands the update at `dmg`, the new release's disk image that the core downloaded and
/// checked against the signed manifest, to the new loom in it, once it's signed as this
/// one is, for the app to quit after: the new loom puts itself in this one's place,
/// starts, and puts this one back if it doesn't (swap.rs).
#[cfg(target_os = "macos")]
pub fn apply_update(dmg: &std::path::Path, background: bool) -> std::io::Result<()> {
    let bundle = crate::mac::bundle()
        .ok_or_else(|| std::io::Error::other("this loom isn't in an app to swap"))?;
    if let Some(why) = crate::mac::cant_update(&bundle) {
        return Err(std::io::Error::other(why));
    }
    let staged = crate::swap::stage(dmg, &bundle)?;
    crate::swap::hand_over(&staged, &bundle, background)
}

/// Hands the update at `download`, the new release's AppImage or tarball that the core
/// downloaded and checked against the signed manifest, to the new loom in it, for the
/// app to quit after: the new loom puts itself in place of this one's program (the
/// AppImage, or the tarball's `loom`), starts, and puts this one back if it doesn't
/// (swap.rs).
#[cfg(target_os = "linux")]
pub fn apply_update(download: &std::path::Path, background: bool) -> std::io::Result<()> {
    if let Some(why) = crate::swap::cant_update() {
        return Err(std::io::Error::other(why));
    }
    let target = crate::swap::target()
        .ok_or_else(|| std::io::Error::other("loom can't find its own program"))?;
    let staged = crate::swap::stage(download)?;
    crate::swap::hand_over(&staged, &target, background)
}

/// Opens `url` in the person's default browser and says whether that worked, which
/// GPUI's `open_url` only logs (docs/acp.md, "Where the browser comes back to"). It waits
/// for the system, so it runs off the window's thread. On Windows it's ShellExecuteW
/// on a thread of its own with COM set up, as the shell asks of whoever calls it.
#[cfg(windows)]
pub fn browse(url: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| {
        s.encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let (verb, target) = (wide("open"), wide(url));
    // SAFETY: COM is set up for this thread only, which is the thread's own; a failure
    // to (it was already) changes nothing the shell needs.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED
                | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE,
        )
    };
    // SAFETY: both strings end in a nul and outlive the call; the rest are null.
    let done = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // Anything above 32 is the shell saying it opened it.
    if done as isize > 32 {
        Ok(())
    } else {
        Err(format!(
            "Windows couldn't open your browser ({})",
            std::io::Error::last_os_error()
        ))
    }
}

#[cfg(not(windows))]
pub fn browse(url: &str) -> Result<(), String> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    match std::process::Command::new(program).arg(url).status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{program} couldn't open your browser ({s})")),
        Err(e) => Err(format!("{program} couldn't open your browser ({e})")),
    }
}

/// Why this app can't update itself where it runs, for the update icon to say, or none
/// when it can: a Mac's app somewhere it can't, such as its disk image, or a Linux loom
/// in a folder it can't change.
pub fn cant_update() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    if let Some(bundle) = crate::mac::bundle() {
        return crate::mac::cant_update(&bundle);
    }
    #[cfg(target_os = "linux")]
    return crate::swap::cant_update();
    #[cfg(not(target_os = "linux"))]
    None
}

/// Whether closing the window keeps loom in the tray, rather than quitting it.
static KEEP_IN_TRAY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn keep_in_tray(on: bool) {
    KEEP_IN_TRAY.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// On Linux, only while a bar shows the tray (`sni`), which is the way back to the window.
pub fn keeps_in_tray() -> bool {
    #[cfg(target_os = "linux")]
    let tray = sni::UP.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(target_os = "linux"))]
    let tray = true;
    tray && KEEP_IN_TRAY.load(std::sync::atomic::Ordering::Relaxed)
}

/// Keeps the computer from sleeping, while `on`. Called from the window's thread.
#[cfg(windows)]
pub fn keep_awake(on: bool) {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };
    // SAFETY: it only sets this thread's execution state.
    unsafe {
        SetThreadExecutionState(if on {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        });
    }
}

#[cfg(target_os = "macos")]
pub fn keep_awake(on: bool) {
    crate::mac::keep_awake(on);
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn keep_awake(_on: bool) {}

/// Whether the window is on screen, rather than hidden in the tray.
#[cfg(windows)]
pub fn window_shown(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindowVisible;
    // SAFETY: IsWindowVisible only reads the window's state, and takes any handle.
    unsafe { IsWindowVisible(hwnd as _) != 0 }
}

#[cfg(target_os = "macos")]
pub fn window_shown(hwnd: isize) -> bool {
    crate::mac::window_shown(hwnd)
}

#[cfg(target_os = "linux")]
pub fn window_shown(_hwnd: isize) -> bool {
    SHOWN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether the window is shown on Linux, where it's hidden by unmapping it
/// (`Window::set_hidden`, which gpui-pre-linux has for loom).
#[cfg(target_os = "linux")]
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// The window shown or hidden from the tray or by another start, waiting for the
/// window's task to do it (`take_window_change`).
#[cfg(target_os = "linux")]
static TO_SHOW: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

/// What `show_window` last asked for that isn't done yet.
#[cfg(target_os = "linux")]
pub fn take_window_change() -> Option<bool> {
    TO_SHOW.lock().ok()?.take()
}

/// Hides the window, or shows it again where it was, in front: the window's own on
/// Linux, from its task or as it's closed.
#[cfg(target_os = "linux")]
pub fn set_shown(window: &mut gpui_kit::Window, show: bool) {
    window.set_hidden(!show);
    SHOWN.store(show, std::sync::atomic::Ordering::Relaxed);
    if show {
        window.activate_window();
    }
}

/// Whether the window is minimised to the taskbar or the Dock.
#[cfg(windows)]
pub fn minimized(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
    // SAFETY: IsIconic only reads the window's state, and takes any handle.
    unsafe { IsIconic(hwnd as _) != 0 }
}

#[cfg(target_os = "macos")]
pub fn minimized(hwnd: isize) -> bool {
    crate::mac::minimized(hwnd)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn minimized(_hwnd: isize) -> bool {
    false
}

/// Whether the window is the one in front of the person, on screen. GPUI's
/// `is_window_active` starts as its thread's active window, which a window that opened
/// behind another app, at login or in the tray, can be without being in front; so as it
/// opens, loom also asks this before it takes the chat as looked at (LOO-453).
#[cfg(windows)]
pub fn in_front(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    // SAFETY: GetForegroundWindow only reads which window is in front.
    window_shown(hwnd) && unsafe { GetForegroundWindow() } as isize == hwnd
}

#[cfg(not(windows))]
pub fn in_front(hwnd: isize) -> bool {
    window_shown(hwnd)
}

/// The name of loom's entry in HKCU's Run key, which the setup removes on uninstall.
#[cfg(not(target_os = "macos"))]
const LOGIN_NAME: &str = "loom";

/// The label of loom's LaunchAgent on a Mac, `~/Library/LaunchAgents/<it>.plist`: the
/// app's bundle identifier, so System Settings shows it under loom in Login Items.
#[cfg(target_os = "macos")]
const LOGIN_NAME: &str = BUNDLE_ID;

/// The Mac app's bundle identifier (scripts/mac.calx writes it into Info.plist).
#[cfg(target_os = "macos")]
pub const BUNDLE_ID: &str = "no.aaenz.loom.desktop";

/// Where the setup installs loom.exe: %LOCALAPPDATA%\Programs\loom (desktop/setup).
#[cfg(not(target_os = "macos"))]
fn installed_exe() -> Option<std::path::PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA")
        .filter(|d| !d.is_empty())
        .map(|d| std::path::Path::new(&d).join(r"Programs\loom\loom.exe"))
}

/// Where a Mac's loom is installed: dragged from its disk image into Applications, or
/// into the person's own ~/Applications. The one this program is, when it's either, and
/// otherwise the first that's there.
#[cfg(target_os = "macos")]
fn installed_exe() -> Option<std::path::PathBuf> {
    let inside = "loom.app/Contents/MacOS/loom";
    let mut places = vec![std::path::Path::new("/Applications").join(inside)];
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        places.push(
            std::path::Path::new(&home)
                .join("Applications")
                .join(inside),
        );
    }
    let exe = std::env::current_exe().ok();
    if let Some(here) = places
        .iter()
        .find(|p| exe.as_deref().is_some_and(|e| same_program(e, p)))
    {
        return Some(here.clone());
    }
    places
        .iter()
        .find(|p| p.is_file())
        .or(places.first())
        .cloned()
}

/// The program "Start at login" starts: the installed loom when there is one, so a dev
/// build ticking it never puts itself in the installed loom's place, and otherwise
/// this one, since the person asked. On Linux, this loom's AppImage, or its own program
/// from the tarball, not the program inside the AppImage, which is gone once it quits.
fn login_exe() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "linux")]
    return crate::swap::target();
    #[cfg(not(target_os = "linux"))]
    installed_exe()
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
}

/// The same program, however each path is spelt (case, 8.3 names).
fn same_program(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a
            .to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

/// Whether this build turns starting at login on by itself, on its first start: only a
/// release (no "-dev" in its version, not a `perf` build), not started for a test (with
/// LOOM_DATA or LOOM_SETUP_SANDBOX set), running from where the setup installs it.
/// Anything else would put itself in the installed loom's place at the next login.
fn turns_itself_on(
    version: &str,
    perf: bool,
    test: bool,
    exe: &std::path::Path,
    installed: Option<&std::path::Path>,
) -> bool {
    !version.contains("-dev") && !perf && !test && installed.is_some_and(|i| same_program(exe, i))
}

/// The program a Run entry starts: what's in its quotes, or up to its ".exe".
#[cfg(any(windows, test))]
fn run_program(entry: &str) -> &str {
    let entry = entry.trim();
    if let Some(rest) = entry.strip_prefix('"') {
        return rest.split('"').next().unwrap_or(rest);
    }
    match entry.to_ascii_lowercase().find(".exe") {
        Some(i) => &entry[..i + 4],
        None => entry,
    }
}

/// loom's entry in HKCU's Run key, as written there.
#[cfg(windows)]
fn run_entry() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide(LOGIN_NAME);
    let mut len = 0u32;
    // SAFETY: NUL-terminated wide strings; this call only asks for the value's size.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut len,
        )
    };
    if found != 0 {
        return None;
    }
    let mut buf = vec![0u16; (len as usize).div_ceil(2)];
    // SAFETY: `buf` holds `len` bytes, which the call writes at most.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as _,
            &mut len,
        )
    };
    if read != 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn launcher() -> Option<auto_launch::AutoLaunch> {
    let exe = login_exe()?;
    // Quoted on Windows, as the setup writes it, for a path with a space in it.
    let path = if cfg!(windows) {
        format!("\"{}\"", exe.display())
    } else {
        exe.to_string_lossy().into_owned()
    };
    auto_launch::AutoLaunchBuilder::new()
        .set_app_name(LOGIN_NAME)
        .set_app_path(&path)
        .set_args(&["--background"])
        // Under HKCU, as everything the setup writes, even when run as administrator.
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
        // A LaunchAgent in ~/Library/LaunchAgents, which needs no permission to ask for
        // and shows under loom in Login Items.
        .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
        .set_bundle_identifiers(&[LOGIN_NAME])
        .build()
        .ok()
}

/// The program loom's LaunchAgent starts: the first of its ProgramArguments.
#[cfg(any(target_os = "macos", test))]
fn agent_program(plist: &str) -> Option<&str> {
    let args = &plist[plist.find("<key>ProgramArguments</key>")?..];
    let start = args.find("<string>")? + "<string>".len();
    let end = args[start..].find("</string>")? + start;
    Some(&args[start..end])
}

/// Whether loom starts when the person logs in: whether the Run entry (on a Mac, the
/// LaunchAgent) starts the program "Start at login" would put there, so an entry left by
/// another build shows as off, and ticking it points it here.
pub fn starts_at_login() -> bool {
    let enabled = launcher()
        .and_then(|l| l.is_enabled().ok())
        .unwrap_or(false);
    #[cfg(windows)]
    let enabled = enabled
        && match (run_entry(), login_exe()) {
            (Some(entry), Some(exe)) => {
                same_program(std::path::Path::new(run_program(&entry)), &exe)
            }
            _ => false,
        };
    #[cfg(target_os = "macos")]
    let enabled = enabled && {
        let plist = std::env::var_os("HOME")
            .map(|h| {
                std::path::Path::new(&h)
                    .join("Library/LaunchAgents")
                    .join(format!("{LOGIN_NAME}.plist"))
            })
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        match (agent_program(&plist), login_exe()) {
            (Some(program), Some(exe)) => same_program(std::path::Path::new(program), &exe),
            _ => false,
        }
    };
    enabled
}

pub fn set_start_at_login(on: bool) {
    let Some(l) = launcher() else { return };
    let done = if on { l.enable() } else { l.disable() };
    if let Err(e) = done {
        eprintln!("loom: starting at login couldn't be changed: {e}");
    }
}

/// The first start of an installed release turns starting at login on, as the plan has
/// it; after that it's the person's choice, kept by the system. Any other build leaves
/// it alone, and leaves the first start to the installed loom.
pub fn first_start(data: &str) {
    let marker = std::path::Path::new(data).join("started");
    if marker.exists() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let test = ["LOOM_DATA", "LOOM_SETUP_SANDBOX"]
        .iter()
        .any(|v| std::env::var_os(v).is_some());
    let installed = installed_exe();
    if turns_itself_on(
        crate::VERSION,
        cfg!(feature = "perf"),
        test,
        &exe,
        installed.as_deref(),
    ) {
        set_start_at_login(true);
        let _ = std::fs::write(marker, b"");
    }
}

/// On Linux, the window opens on Wayland when the session has it, as GPUI does, and on
/// X11 when `WAYLAND_DISPLAY` names a socket that isn't there but `DISPLAY` is set, as
/// from a shell left over from another session. Run first, before any thread starts.
#[cfg(target_os = "linux")]
pub fn pick_display() {
    let Some(name) = std::env::var_os("WAYLAND_DISPLAY").filter(|n| !n.is_empty()) else {
        return;
    };
    if std::env::var_os("DISPLAY").is_none_or(|d| d.is_empty()) {
        return;
    }
    let socket = wayland_socket(
        std::path::Path::new(&name),
        std::env::var_os("XDG_RUNTIME_DIR").as_deref(),
    );
    if socket.is_some_and(|s| s.exists()) {
        return;
    }
    eprintln!("loom: no Wayland socket at WAYLAND_DISPLAY, so the window opens on X11");
    std::env::remove_var("WAYLAND_DISPLAY");
}

/// Where the Wayland socket `name` is: itself when absolute, else in the runtime folder.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn wayland_socket(
    name: &std::path::Path,
    runtime: Option<&std::ffi::OsStr>,
) -> Option<std::path::PathBuf> {
    if name.is_absolute() {
        return Some(name.to_path_buf());
    }
    runtime
        .filter(|r| !r.is_empty())
        .map(|r| std::path::Path::new(r).join(name))
}

/// loom's entry for the person's launchers on Linux, for the AppImage it runs from:
/// `~/.local/share/applications/loom.desktop`, starting `program`, which also opens
/// loom:// links, with its icon, kept up to date each start. The tarball's own
/// `loom.desktop` is the person's to put in place (desktop/README.md).
#[cfg(target_os = "linux")]
pub fn add_to_launchers() {
    let Some(program) = std::env::var_os("APPIMAGE").filter(|a| !a.is_empty()) else {
        return;
    };
    let Some(home) = data_home() else {
        return;
    };
    let entry = desktop_entry(&std::path::PathBuf::from(program).to_string_lossy());
    let icon = home.join("icons/hicolor/256x256/apps/loom.png");
    let apps = home.join("applications");
    let file = apps.join("loom.desktop");
    let write = |path: &std::path::Path, bytes: &[u8]| -> std::io::Result<bool> {
        if std::fs::read(path).is_ok_and(|now| now == bytes) {
            return Ok(false);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)?;
        Ok(true)
    };
    let done = write(&icon, LINUX_ICON).and_then(|_| write(&file, entry.as_bytes()));
    match done {
        // So loom:// links open here, where the system keeps that list.
        Ok(true) => {
            let _ = std::process::Command::new("update-desktop-database")
                .arg(&apps)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
        Ok(false) => {}
        Err(e) => eprintln!("loom: can't add loom to the launchers: {e}"),
    }
}

/// Where the person's launcher entries and icons go: `$XDG_DATA_HOME`, or
/// `~/.local/share`.
#[cfg(target_os = "linux")]
fn data_home() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .filter(|h| !h.is_empty())
                .map(|h| std::path::Path::new(&h).join(".local/share"))
        })
}

/// The program loom's launcher entry starts (`add_to_launchers`), if there's an entry.
#[cfg(target_os = "linux")]
pub fn launcher_program() -> Option<std::path::PathBuf> {
    let file = data_home()?.join("applications/loom.desktop");
    let entry = std::fs::read_to_string(file).ok()?;
    entry_program(&entry).map(std::path::PathBuf::from)
}

/// The program in a loom.desktop's Exec key, undoing `desktop_entry`'s quoting.
#[cfg(any(target_os = "linux", test))]
fn entry_program(entry: &str) -> Option<String> {
    let exec = entry.lines().find_map(|l| l.strip_prefix("Exec=\""))?;
    let mut program = String::new();
    let mut chars = exec.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '%' => match chars.next()? {
                '%' => program.push('%'),
                _ => return None,
            },
            '\\' => {
                // Two backslashes in the file are one in the Exec key, which escapes
                // the next character: a quote, a backtick, a dollar sign, or another
                // backslash, itself written as two.
                if chars.next()? != '\\' {
                    return None;
                }
                match chars.next()? {
                    '\\' => {
                        if chars.next()? != '\\' {
                            return None;
                        }
                        program.push('\\');
                    }
                    c @ ('"' | '`' | '$') => program.push(c),
                    _ => return None,
                }
            }
            c => program.push(c),
        }
    }
    (!program.is_empty()).then_some(program)
}

/// loom's icon on Linux, as the AppImage and the tarball carry it.
#[cfg(target_os = "linux")]
const LINUX_ICON: &[u8] = include_bytes!("../../design/logo/png/app-light-256.png");

/// loom.desktop, starting `program`; as scripts/linux.calx writes it, with the program.
#[cfg(any(target_os = "linux", test))]
fn desktop_entry(program: &str) -> String {
    // The Exec key's quoting: a quote, a backtick, a dollar sign and a backslash get a
    // backslash inside its double quotes, and then every backslash is doubled, as in any
    // string in the file; a percent sign is doubled.
    let mut quoted = String::new();
    for c in program.chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=loom\nExec=\"{quoted}\" %u\nIcon=loom\nTerminal=false\nCategories=Network;Chat;\nMimeType=x-scheme-handler/loom;\nStartupWMClass=loom\n"
    )
}

/// Whether the window, put in its place while hidden (started in the tray), opens
/// maximized the first time it's shown.
#[cfg(windows)]
static MAXIMIZE_WHEN_SHOWN: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Hides and shows the window, which GPUI can't do itself on Windows. Shown, it comes
/// forward, out of the tray or the taskbar.
#[cfg(windows)]
pub fn show_window(hwnd: isize, show: bool) {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWMAXIMIZED,
        SW_SHOWNA,
    };
    // A build for measuring shows its window behind what the person is doing (main.rs).
    let measuring = cfg!(feature = "perf");
    // Shown, it no longer waits to be maximized, whichever way it's shown.
    let maximize = show && MAXIMIZE_WHEN_SHOWN.swap(false, Ordering::Relaxed);
    let how = if !show {
        SW_HIDE
    } else if measuring {
        SW_SHOWNA
    } else if maximize {
        SW_SHOWMAXIMIZED
    // SAFETY: IsIconic only reads the window's state.
    } else if unsafe { IsIconic(hwnd as _) } != 0 {
        SW_RESTORE
    } else {
        SW_SHOW
    };
    // SAFETY: hwnd is the app's own window, which lives as long as the app.
    unsafe {
        ShowWindow(hwnd as _, how);
        if show && !measuring {
            SetForegroundWindow(hwnd as _);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn show_window(hwnd: isize, show: bool) {
    crate::mac::show_window(hwnd, show);
}

/// Shows or hides the window on Linux from outside it, the tray or another start: the
/// window's task does it (`take_window_change`, `set_shown`).
#[cfg(target_os = "linux")]
pub fn show_window(_hwnd: isize, show: bool) {
    if let Ok(mut s) = TO_SHOW.lock() {
        *s = Some(show);
    }
    crate::wake::wake();
}

/// Where the window is now, as Windows keeps it: its normal rectangle and whether
/// it's maximized, also while it's minimized or hidden in the tray. Hidden since it
/// was put in a maximized place (`put_window`), it counts as maximized, though Windows
/// only maximizes it once it's shown, so a move while it waits doesn't lose that.
#[cfg(windows)]
pub fn window_place(hwnd: isize) -> Option<crate::place::Place> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, IsWindowVisible, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, WINDOWPLACEMENT,
        WPF_RESTORETOMAXIMIZED,
    };
    // SAFETY: a WINDOWPLACEMENT with its length set, for the app's own window.
    let p = unsafe {
        let mut p: WINDOWPLACEMENT = std::mem::zeroed();
        p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        if GetWindowPlacement(hwnd as _, &mut p) == 0 {
            return None;
        }
        p
    };
    let r = p.rcNormalPosition;
    let show = p.showCmd as i32;
    // SAFETY: IsWindowVisible only reads the window's state.
    let waiting = unsafe { IsWindowVisible(hwnd as _) } == 0
        && MAXIMIZE_WHEN_SHOWN.load(std::sync::atomic::Ordering::Relaxed);
    Some(crate::place::Place {
        normal: crate::place::Rect {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        },
        maximized: waiting
            || show == SW_SHOWMAXIMIZED
            || (show == SW_SHOWMINIMIZED && p.flags & WPF_RESTORETOMAXIMIZED != 0),
    })
}

#[cfg(target_os = "macos")]
pub fn window_place(hwnd: isize) -> Option<crate::place::Place> {
    crate::mac::window_place(hwnd)
}

/// Where the window is on Linux, as GPUI last said (`note_place`).
#[cfg(target_os = "linux")]
pub fn window_place(_hwnd: isize) -> Option<crate::place::Place> {
    SEEN_PLACE.lock().ok()?.as_ref().copied()
}

/// The window's place on Linux, as `note_place` last read it.
#[cfg(target_os = "linux")]
static SEEN_PLACE: std::sync::Mutex<Option<crate::place::Place>> = std::sync::Mutex::new(None);

/// Reads where the window is on Linux, as its bounds change, for `window_place`.
#[cfg(target_os = "linux")]
pub fn note_place(window: &gpui_kit::Window, cx: &gpui_kit::App) {
    let tiled = match window.window_decorations() {
        gpui_kit::Decorations::Client { tiling } => tiling.is_tiled(),
        gpui_kit::Decorations::Server => false,
    };
    let screen = window.display(cx).map(|d| d.bounds());
    if let Some(p) = place_of(window.window_bounds(), window.bounds(), screen, tiled) {
        if let Ok(mut seen) = SEEN_PLACE.lock() {
            *seen = Some(p);
        }
    }
}

/// The place kept for a window on Linux, in GPUI's logical pixels, from the bounds GPUI
/// keeps for it (`kept`, its size before it was maximized), where it is now (`now`), and
/// the screen it's on: its size, its place on X11 (Wayland doesn't tell a window where it
/// is, so that's 0, 0), and whether it's maximized. Maximized only if it fills most of
/// its screen too: Hyprland says a floating window it resized is maximized. None for one
/// full screen, or tiled by a compositor that says so through client-side decorations,
/// whose size is the layout's rather than the person's; Hyprland gives loom server-side
/// ones, so there a tiled window's size is kept, which only a floating one uses.
#[cfg(any(target_os = "linux", test))]
fn place_of(
    kept: gpui_kit::WindowBounds,
    now: gpui_kit::Bounds<gpui_kit::Pixels>,
    screen: Option<gpui_kit::Bounds<gpui_kit::Pixels>>,
    tiled: bool,
) -> Option<crate::place::Place> {
    let fills = screen.is_some_and(|s| {
        now.size.width >= s.size.width * 0.9 && now.size.height >= s.size.height * 0.9
    });
    let (b, maximized) = match kept {
        gpui_kit::WindowBounds::Fullscreen(_) => return None,
        gpui_kit::WindowBounds::Maximized(b) if fills => (b, true),
        _ if tiled => return None,
        _ => (now, false),
    };
    let n = |p: gpui_kit::Pixels| f32::from(p).round() as i32;
    Some(crate::place::Place {
        normal: crate::place::Rect {
            left: n(b.origin.x),
            top: n(b.origin.y),
            right: n(b.origin.x + b.size.width),
            bottom: n(b.origin.y + b.size.height),
        },
        maximized,
    })
}

/// The bounds the window opens with on Linux: where it was (`place_of`), kept on the
/// screens there are now (`screens`, the main one first, in logical pixels), maximized if
/// it was, or `default` the first time. On Wayland the compositor places it and only its
/// size counts, and a tiling compositor gives a tiled window the layout's size.
#[cfg(any(target_os = "linux", test))]
pub fn opening_bounds(
    kept: Option<crate::place::Place>,
    default: gpui_kit::Bounds<gpui_kit::Pixels>,
    screens: &[crate::place::Rect],
) -> gpui_kit::WindowBounds {
    use gpui_kit::{point, px, size, Bounds, WindowBounds};
    let Some(p) = kept else {
        return WindowBounds::Windowed(default);
    };
    let r = p.fit(screens).normal;
    let b = Bounds {
        origin: point(px(r.left as f32), px(r.top as f32)),
        size: size(px(r.width() as f32), px(r.height() as f32)),
    };
    if p.maximized {
        WindowBounds::Maximized(b)
    } else {
        WindowBounds::Windowed(b)
    }
}

/// The screens on Linux, the main one first, in logical pixels, for `opening_bounds`.
#[cfg(target_os = "linux")]
pub fn screens_of(cx: &gpui_kit::App) -> Vec<crate::place::Rect> {
    let n = |p: gpui_kit::Pixels| f32::from(p).round() as i32;
    let main = cx.primary_display().map(|d| d.id());
    let mut all: Vec<_> = cx.displays();
    all.sort_by_key(|d| Some(d.id()) != main);
    all.iter()
        .map(|d| {
            let b = d.bounds();
            crate::place::Rect {
                left: n(b.origin.x),
                top: n(b.origin.y),
                right: n(b.origin.x + b.size.width),
                bottom: n(b.origin.y + b.size.height),
            }
        })
        .collect()
}

/// The screens' work areas, the main one first, in the workspace coordinates the
/// window's place is kept in (they start at the main screen's work area).
#[cfg(windows)]
fn screens() -> Vec<crate::place::Rect> {
    use windows_sys::Win32::Foundation::{LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    const MONITORINFOF_PRIMARY: u32 = 1;
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> i32 {
        // SAFETY: `out` is the Vec this call was given, and `info` has its size set.
        unsafe {
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(m, &mut info) != 0 {
                let list = &mut *(out as *mut Vec<(bool, RECT)>);
                list.push((info.dwFlags & MONITORINFOF_PRIMARY != 0, info.rcWork));
            }
        }
        1
    }
    let mut found: Vec<(bool, RECT)> = Vec::new();
    // SAFETY: the callback only runs during this call, while `found` lives.
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(each),
            &mut found as *mut _ as LPARAM,
        );
    }
    found.sort_by_key(|(primary, _)| !primary);
    let Some((_, main)) = found.first().copied() else {
        return Vec::new();
    };
    found
        .iter()
        .map(|(_, r)| crate::place::Rect {
            left: r.left - main.left,
            top: r.top - main.top,
            right: r.right - main.left,
            bottom: r.bottom - main.top,
        })
        .collect()
}

/// Puts the window where it was, kept on the screens there are now. Shown, it opens
/// there at once (maximized if it was); hidden, as when loom starts in the tray, it
/// waits there and opens that way when it's first shown, hidden before it's moved so
/// it never shows there for a moment. Set twice, so a screen with another scale than
/// the one the window opened on doesn't change its size.
#[cfg(windows)]
pub fn put_window(hwnd: isize, place: crate::place::Place, shown: bool) {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowPlacement, ShowWindow, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWNOACTIVATE,
        WINDOWPLACEMENT,
    };
    if !shown {
        // SAFETY: hwnd is the app's own window.
        unsafe { ShowWindow(hwnd as _, SW_HIDE) };
    }
    let place = place.fit(&screens());
    let r = place.normal;
    let p = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        flags: 0,
        showCmd: if !shown {
            SW_HIDE
        } else if place.maximized {
            SW_SHOWMAXIMIZED
        } else {
            SW_SHOWNOACTIVATE
        } as u32,
        ptMinPosition: POINT { x: -1, y: -1 },
        ptMaxPosition: POINT { x: -1, y: -1 },
        rcNormalPosition: RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        },
    };
    // SAFETY: a filled-in WINDOWPLACEMENT for the app's own window.
    unsafe {
        SetWindowPlacement(hwnd as _, &p);
        SetWindowPlacement(hwnd as _, &p);
    }
    MAXIMIZE_WHEN_SHOWN.store(
        !shown && place.maximized,
        std::sync::atomic::Ordering::Relaxed,
    );
}

#[cfg(target_os = "macos")]
pub fn put_window(hwnd: isize, place: crate::place::Place, shown: bool) {
    crate::mac::put_window(hwnd, place, shown);
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub fn put_window(_hwnd: isize, _place: crate::place::Place, _shown: bool) {}

/// Keeps a build for measuring, which opens hidden (main.rs), out of the way: its
/// window can never be the one in front, and shown, it's far off every screen, `w`
/// by `h`.
#[cfg(windows)]
pub fn out_of_the_way(hwnd: isize, w: i32, h: i32, shown: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_NOACTIVATE,
        SWP_NOZORDER, SWP_SHOWWINDOW, WS_EX_NOACTIVATE,
    };
    // SAFETY: hwnd is the app's own window.
    unsafe {
        let ex = GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd as _, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
        if shown {
            SetWindowPos(
                hwnd as _,
                std::ptr::null_mut(),
                -10000,
                -10000,
                w,
                h,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn out_of_the_way(_hwnd: isize, _w: i32, _h: i32, _shown: bool) {}

/// The window's native handle, for `show_window`: its HWND on Windows, and its NSView on
/// a Mac.
pub fn hwnd(window: &gpui_kit::Window) -> isize {
    use raw_window_handle::HasWindowHandle;
    match HasWindowHandle::window_handle(window).map(|h| h.as_raw()) {
        #[cfg(windows)]
        Ok(raw_window_handle::RawWindowHandle::Win32(h)) => h.hwnd.get(),
        #[cfg(target_os = "macos")]
        Ok(raw_window_handle::RawWindowHandle::AppKit(h)) => h.ns_view.as_ptr() as isize,
        _ => 0,
    }
}

/// Keeps a window of loom's out of pictures of the screen: the ring round what an
/// agent uses on this PC (pc_ring.rs), which the agent's own pictures would show.
pub fn keep_out_of_pictures(window: &gpui_kit::Window) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
        };
        let h = hwnd(window);
        if h != 0 {
            unsafe {
                SetWindowDisplayAffinity(h as *mut core::ffi::c_void, WDA_EXCLUDEFROMCAPTURE)
            };
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

/// An image the clipboard gave in another kind, such as a bitmap, as a PNG.
pub fn to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let image = image::load_from_memory(bytes).ok()?;
    let mut out = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .ok()?;
    Some(out)
}

/// Words on their way to the Wayland clipboard through `wl-copy` (`wayland_copy`).
#[cfg(any(target_os = "linux", all(unix, test)))]
pub struct Copying(std::process::Child);

/// How long `wl-copy` may take to take the clipboard before it's given up on.
#[cfg(any(target_os = "linux", all(unix, test)))]
const COPY_LIMIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Puts `text` on the Wayland clipboard as plain words (`text/plain`), for an agent's
/// `write_clipboard` device tool. GPUI takes the clipboard only while one of loom's
/// windows has the pointer or the keys, and an agent's call comes while the person is
/// in another app, so it goes through `wl-copy` (wl-clipboard), which uses the
/// compositor's data-control protocol. None off Wayland, or without `wl-copy`: the app
/// puts it there itself then.
#[cfg(target_os = "linux")]
pub fn wayland_copy(text: &str) -> Option<Copying> {
    std::env::var_os("WAYLAND_DISPLAY").filter(|d| !d.is_empty())?;
    copy_with(std::process::Command::new("wl-copy"), text)
}

/// `text` given to `program` (`wl-copy` or a stand-in for it), told it's plain words.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn copy_with(mut program: std::process::Command, text: &str) -> Option<Copying> {
    use std::io::Write as _;
    use std::process::Stdio;
    // What stays to serve the clipboard holds nothing of ours open: only its start is
    // waited for.
    let mut child = program
        .args(["--type", "text/plain"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let wrote = child
        .stdin
        .take()
        .is_some_and(|mut input| input.write_all(text.as_bytes()).is_ok());
    if !wrote {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    Some(Copying(child))
}

#[cfg(any(target_os = "linux", all(unix, test)))]
impl Copying {
    /// Waits, off the main thread, for the words to be on the clipboard.
    pub fn done(self) -> Result<(), String> {
        self.done_within(COPY_LIMIT)
    }

    fn done_within(mut self, limit: std::time::Duration) -> Result<(), String> {
        let start = std::time::Instant::now();
        loop {
            match self.0.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(format!("wl-copy failed ({status})")),
                Ok(None) if start.elapsed() < limit => {
                    std::thread::sleep(std::time::Duration::from_millis(10))
                }
                Ok(None) => {
                    let _ = self.0.kill();
                    let _ = self.0.wait();
                    return Err("wl-copy didn't take the clipboard in time".into());
                }
                Err(e) => return Err(e.to_string()),
            }
        }
    }
}

/// What's on the Wayland clipboard, on its way here through `wl-paste` (`wayland_paste`):
/// how to start `wl-paste` (or a stand-in for it), and the one listing the types the
/// clipboard has.
#[cfg(any(target_os = "linux", all(unix, test)))]
pub struct Pasting {
    program: Box<dyn Fn() -> std::process::Command + Send>,
    listing: std::process::Child,
}

/// How long reading the clipboard through `wl-paste` may take, both its runs together.
#[cfg(any(target_os = "linux", all(unix, test)))]
const PASTE_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The clipboard's types that are words, the first one offered taken: GPUI's on
/// Wayland, in its order, and then plain text in any other character set.
#[cfg(any(target_os = "linux", all(unix, test)))]
const TEXT_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// Reads the Wayland clipboard's words, for an agent's `read_clipboard` device tool.
/// GPUI gets the clipboard's contents only while one of loom's windows has the keys,
/// and an agent's call comes while the person is in another app, so it goes through
/// `wl-paste` (wl-clipboard), which uses the compositor's data-control protocol. None
/// off Wayland, or without `wl-paste`: the app reads it itself then.
#[cfg(target_os = "linux")]
pub fn wayland_paste() -> Option<Pasting> {
    std::env::var_os("WAYLAND_DISPLAY").filter(|d| !d.is_empty())?;
    paste_with(|| std::process::Command::new("wl-paste"))
}

/// Starts listing the clipboard's types with `program`, `wl-paste` or a stand-in for it.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn paste_with(program: impl Fn() -> std::process::Command + Send + 'static) -> Option<Pasting> {
    let listing = quiet_run(program().arg("--list-types")).ok()?;
    Some(Pasting {
        program: Box::new(program),
        listing,
    })
}

/// `command` started with nothing on its input and both its outputs kept.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn quiet_run(command: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    use std::process::Stdio;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
}

/// What `child` wrote and how it ended, read as it goes so a lot of it never blocks it;
/// or an error once `deadline` passes, with it ended.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn output_by(
    mut child: std::process::Child,
    deadline: std::time::Instant,
) -> Result<std::process::Output, String> {
    use std::io::Read;
    let (tx, rx) = std::sync::mpsc::channel();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ];
    for (which, pipe) in pipes.into_iter().enumerate() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut bytes);
            }
            let _ = tx.send((which, bytes));
        });
    }
    let give_up = |mut child: std::process::Child, why: String| {
        let _ = child.kill();
        let _ = child.wait();
        Err(why)
    };
    let mut read = [Vec::new(), Vec::new()];
    for _ in 0..2 {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(left) {
            Ok((which, bytes)) => read[which] = bytes,
            Err(_) => return give_up(child, "wl-paste didn't answer in time".into()),
        }
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            Ok(None) => return give_up(child, "wl-paste didn't answer in time".into()),
            Err(e) => return give_up(child, e.to_string()),
        }
    };
    let [stdout, stderr] = read;
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

/// What a run of `wl-paste` gave, none when the clipboard has nothing, or nothing of the
/// kind asked for, as when it changed between the two runs.
#[cfg(any(target_os = "linux", all(unix, test)))]
fn pasted(out: std::process::Output) -> Result<Option<Vec<u8>>, String> {
    if out.status.success() {
        return Ok(Some(out.stdout));
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let nothing = [
        "Nothing is copied",
        "not available as requested type",
        "No suitable type",
    ];
    if nothing.iter().any(|n| said.contains(n)) {
        return Ok(None);
    }
    Err(format!("wl-paste failed ({}): {}", out.status, said.trim()))
}

#[cfg(any(target_os = "linux", all(unix, test)))]
impl Pasting {
    /// The clipboard's words, or none when it has no words, waited for off the main
    /// thread.
    pub fn text(self) -> Result<Option<String>, String> {
        self.text_within(PASTE_LIMIT)
    }

    fn text_within(self, limit: std::time::Duration) -> Result<Option<String>, String> {
        let deadline = std::time::Instant::now() + limit;
        let Some(listed) = pasted(output_by(self.listing, deadline)?)? else {
            return Ok(None);
        };
        let listed = String::from_utf8_lossy(&listed);
        let offered: Vec<&str> = listed.lines().map(str::trim).collect();
        let Some(kind) = TEXT_TYPES
            .iter()
            .find(|t| offered.contains(t))
            .copied()
            .or_else(|| {
                offered
                    .iter()
                    .find(|t| t.starts_with("text/plain;"))
                    .copied()
            })
        else {
            return Ok(None);
        };
        let reading = quiet_run((self.program)().args(["--no-newline", "--type", kind]))
            .map_err(|e| e.to_string())?;
        Ok(pasted(output_by(reading, deadline)?)?
            .map(|words| String::from_utf8_lossy(&words).into_owned()))
    }
}

/// The longest side a screenshot is sent at: what models read a picture at best.
const SHOT_SIDE: u32 = 1568;

/// A picture of the main screen, for an agent's `screenshot` device tool: a JPEG,
/// scaled down to `SHOT_SIDE` at most, with the size it was taken at.
pub fn screenshot() -> Result<(Vec<u8>, u32, u32), String> {
    let monitors = xcap::Monitor::all().map_err(|e| e.to_string())?;
    let main = monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or_else(|| monitors.first())
        .ok_or("This computer has no screen to take.")?;
    let shot = main.capture_image().map_err(|e| e.to_string())?;
    let (w, h) = shot.dimensions();
    let longest = w.max(h).max(1);
    let shot = if longest > SHOT_SIDE {
        let scale = f64::from(SHOT_SIDE) / f64::from(longest);
        let (sw, sh) = (
            (f64::from(w) * scale).round() as u32,
            (f64::from(h) * scale).round() as u32,
        );
        image::imageops::resize(&shot, sw, sh, image::imageops::FilterType::Triangle)
    } else {
        shot
    };
    let rgb = image::DynamicImage::ImageRgba8(shot).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 80)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;
    Ok((out, w, h))
}

#[cfg(test)]
mod tests {
    /// Only an installed release, started for real, turns starting at login on by itself.
    #[test]
    fn only_an_installed_release_turns_itself_on() {
        use std::path::Path;
        let installed = Path::new(r"C:\Users\x\AppData\Local\Programs\loom\loom.exe");
        let on = |version, perf, test, exe: &str, installed: Option<&Path>| {
            super::turns_itself_on(version, perf, test, Path::new(exe), installed)
        };
        let here = r"C:\Users\x\AppData\Local\Programs\loom\loom.exe";
        assert!(on("0.3.0", false, false, here, Some(installed)));
        // However the path is spelt.
        assert!(on(
            "0.3.0",
            false,
            false,
            r"c:\users\X\appdata\local\programs\LOOM\LOOM.EXE",
            Some(installed)
        ));
        // A dev build, a perf build, or one started for a test.
        assert!(!on("0.2.0-dev", false, false, here, Some(installed)));
        assert!(!on("0.3.0", true, false, here, Some(installed)));
        assert!(!on("0.3.0", false, true, here, Some(installed)));
        // A release somewhere else: a test folder, a download, a build folder.
        let elsewhere = r"C:\Users\x\AppData\Local\Temp\loo233\loom-app.exe";
        assert!(!on("0.3.0", false, false, elsewhere, Some(installed)));
        assert!(!on(
            "0.3.0",
            false,
            false,
            r"C:\Users\x\Downloads\loom.exe",
            Some(installed)
        ));
        // Where nothing is installed.
        assert!(!on("0.3.0", false, false, here, None));
        // A Mac's: in Applications, and not run from its disk image.
        let app = Path::new("/Applications/loom.app/Contents/MacOS/loom");
        let on_mac =
            |exe: &str| super::turns_itself_on("0.3.0", false, false, Path::new(exe), Some(app));
        assert!(on_mac("/Applications/loom.app/Contents/MacOS/loom"));
        assert!(!on_mac("/Volumes/loom/loom.app/Contents/MacOS/loom"));
    }

    /// The program a Run entry starts, quoted as the setup writes it or not, as the
    /// auto-launch crate does.
    #[test]
    fn reads_the_program_a_run_entry_starts() {
        let exe = r"C:\Users\A B\AppData\Local\Programs\loom\loom.exe";
        assert_eq!(super::run_program(&format!("\"{exe}\" --background")), exe);
        assert_eq!(super::run_program(&format!("{exe} --background")), exe);
        assert_eq!(super::run_program(&format!("  {exe}  ")), exe);
        assert_eq!(
            super::run_program(r"C:\loom\LOOM.EXE --x"),
            r"C:\loom\LOOM.EXE"
        );
        assert_eq!(
            super::run_program("/Applications/loom"),
            "/Applications/loom"
        );
    }

    /// What the core takes back goes from the system, and only that server's.
    #[test]
    fn a_notification_read_is_taken_back() {
        let showing = |server: &str, tag: &str, conversation: &str, id: &str| super::Showing {
            server: server.into(),
            tag: tag.into(),
            conversation: conversation.into(),
            id: id.into(),
        };
        let mut all = vec![
            showing("", "msg_1", "c_1", "n0"),
            showing("", "msg_2", "c_1", "n1"),
            showing("", "msg_3", "c_2", "n2"),
            showing("servers/2", "msg_1", "c_1", "n3"),
        ];
        let tags = vec!["msg_1".to_string()];
        assert_eq!(super::taken_back(&mut all, "", &tags, ""), vec!["n0"]);
        assert_eq!(all.len(), 3);
        // A conversation read through takes back every one about it.
        assert_eq!(super::taken_back(&mut all, "", &[], "c_1"), vec!["n1"]);
        assert_eq!(
            super::taken_back(&mut all, "servers/2", &tags, ""),
            vec!["n3"]
        );
        assert_eq!(all, vec![showing("", "msg_3", "c_2", "n2")]);
    }

    /// A toast's words are its own, whatever they hold, and it's silent unless it has
    /// the system's sound.
    #[test]
    fn a_toast_says_its_words_as_they_are() {
        let xml = super::toast_xml("Juniper", "a < b & \"c\"", false);
        assert!(xml.contains("<text>Juniper</text><text>a &lt; b &amp; &quot;c&quot;</text>"));
        assert!(xml.contains("<audio silent=\"true\"/>"));
        assert!(!super::toast_xml("Juniper", "hi", true).contains("<audio"));
    }

    /// A Mac notification's tag carries what it's about back from a click.
    #[test]
    fn a_notification_s_tag_says_what_it_is_about() {
        let about = super::About {
            server: "servers/2".into(),
            agent: "a_1".into(),
            conversation: "c_9".into(),
            ..Default::default()
        };
        let tag = super::tag_of(7, &about);
        assert_ne!(tag, super::tag_of(8, &about));
        assert_eq!(super::about_of(&tag), Some(about.clone()));
        assert_eq!(super::about_of("nothing"), None);
        // A view's reminder's: the reply it's in, or the app it's of.
        let reminded = super::About {
            message: "msg_4".into(),
            app: "app_2".into(),
            ..about
        };
        assert_eq!(
            super::about_of(&super::tag_of(9, &reminded)),
            Some(reminded)
        );
    }

    /// The program a Mac's LaunchAgent starts, as auto-launch writes it.
    #[test]
    fn reads_the_program_a_launch_agent_starts() {
        let plist = "<plist version=\"1.0\">\n  <dict>\n  <key>Label</key>\n  <string>no.aaenz.loom.desktop</string>\n  <key>AssociatedBundleIdentifiers</key>\n  <array><string>no.aaenz.loom.desktop</string></array>\n  <key>ProgramArguments</key>\n  <array><string>/Applications/loom.app/Contents/MacOS/loom</string><string>--background</string></array>\n  </dict>\n</plist>";
        assert_eq!(
            super::agent_program(plist),
            Some("/Applications/loom.app/Contents/MacOS/loom")
        );
        assert_eq!(super::agent_program(""), None);
    }

    /// The Linux launchers' entry starts the AppImage it names, quoted as the spec has it.
    #[test]
    fn a_desktop_entry_starts_its_program() {
        let entry = super::desktop_entry("/home/a/Apps/loom.AppImage");
        assert!(entry.starts_with("[Desktop Entry]\n"));
        assert!(entry.contains("\nExec=\"/home/a/Apps/loom.AppImage\" %u\n"));
        assert!(entry.contains("\nIcon=loom\n"));
        assert!(entry.contains("\nMimeType=x-scheme-handler/loom;\n"));
        assert!(entry.contains("\nStartupWMClass=loom\n"));
        let odd = super::desktop_entry("/home/a/$x 100%/lo\"om");
        assert!(odd.contains("\nExec=\"/home/a/\\\\$x 100%%/lo\\\\\"om\" %u\n"));
    }

    /// The program an entry starts is read back as it was written, however it's quoted.
    #[test]
    fn reads_the_program_a_desktop_entry_starts() {
        for program in [
            "/home/a/Applications/loom.AppImage",
            "/home/a/$x 100%/lo\"om",
            "/home/a/`b`/c\\d/loom.AppImage",
        ] {
            let entry = super::desktop_entry(program);
            assert_eq!(super::entry_program(&entry).as_deref(), Some(program));
        }
        assert_eq!(
            super::entry_program("[Desktop Entry]\nExec=loom %u\n"),
            None
        );
        assert_eq!(
            super::entry_program("[Desktop Entry]\nExec=\"\" %u\n"),
            None
        );
        assert_eq!(super::entry_program("[Desktop Entry]\nExec=\"/a/b"), None);
    }

    /// On Linux the window's place is kept in GPUI's logical pixels: where it is and its
    /// size, maximized only when it fills its screen (Hyprland calls a floating window it
    /// resized maximized), with its size from before; nothing while it's full screen or
    /// tiled (LOO-748).
    #[test]
    fn the_linux_window_keeps_its_size_and_place() {
        use crate::place::{Place, Rect};
        use gpui_kit::{point, px, size, Bounds, WindowBounds};
        let b = |x: f32, y: f32, w: f32, h: f32| Bounds {
            origin: point(px(x), px(y)),
            size: size(px(w), px(h)),
        };
        let screen = Some(b(0., 0., 2560., 1440.));
        let floating = b(120., 80., 900., 650.4);
        let kept = Place {
            normal: Rect {
                left: 120,
                top: 80,
                right: 1020,
                bottom: 730,
            },
            maximized: false,
        };
        let place = |k, now, tiled| super::place_of(k, now, screen, tiled);
        assert_eq!(
            place(WindowBounds::Windowed(floating), floating, false),
            Some(kept)
        );
        // Hyprland's "maximized" floating window is kept at its size now.
        assert_eq!(
            place(
                WindowBounds::Maximized(b(0., 0., 1120., 760.)),
                floating,
                false
            ),
            Some(kept)
        );
        // Really maximized: the size from before, and maximized.
        let full = b(0., 0., 2560., 1400.);
        assert_eq!(
            place(WindowBounds::Maximized(floating), full, false),
            Some(Place {
                maximized: true,
                ..kept
            })
        );
        assert_eq!(place(WindowBounds::Fullscreen(floating), full, false), None);
        assert_eq!(place(WindowBounds::Windowed(full), full, true), None);
        // Opened again where it was, maximized if it was, or as it opens the first time.
        let screens = [Rect {
            left: 0,
            top: 0,
            right: 2560,
            bottom: 1440,
        }];
        let default = b(700., 340., 1120., 760.);
        let at = b(120., 80., 900., 650.);
        assert_eq!(
            super::opening_bounds(Some(kept), default, &screens),
            WindowBounds::Windowed(at)
        );
        assert_eq!(
            super::opening_bounds(
                Some(Place {
                    maximized: true,
                    ..kept
                }),
                default,
                &screens
            ),
            WindowBounds::Maximized(at)
        );
        assert_eq!(
            super::opening_bounds(None, default, &screens),
            WindowBounds::Windowed(default)
        );
        // Off every screen now, as a monitor unplugged: back on one, centred.
        let gone = Place {
            normal: Rect {
                left: 3000,
                top: 80,
                right: 3900,
                bottom: 730,
            },
            maximized: false,
        };
        assert_eq!(
            super::opening_bounds(Some(gone), default, &screens),
            WindowBounds::Windowed(b(830., 395., 900., 650.))
        );
    }

    /// The Wayland socket a session names: absolute, or in the runtime folder. Unix
    /// paths, as Linux has them.
    #[test]
    #[cfg(unix)]
    fn finds_the_wayland_socket() {
        use std::path::Path;
        let run = std::ffi::OsStr::new("/run/user/1000");
        assert_eq!(
            super::wayland_socket(Path::new("wayland-1"), Some(run)),
            Some(Path::new("/run/user/1000/wayland-1").to_path_buf())
        );
        assert_eq!(
            super::wayland_socket(Path::new("/tmp/w-0"), None),
            Some(Path::new("/tmp/w-0").to_path_buf())
        );
        assert_eq!(super::wayland_socket(Path::new("wayland-1"), None), None);
    }

    /// Reads the clipboard of the Wayland session it runs in, with no window of its own,
    /// as an agent's `read_clipboard` does while the person is in another app; it only
    /// reads. Needs a session with wl-clipboard, so CI leaves it out:
    /// `cargo test reads_the_session -- --ignored` runs it.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn reads_the_session_clipboard() {
        let read = super::wayland_paste()
            .expect("a Wayland session with wl-paste")
            .text()
            .expect("the clipboard read");
        let own = std::process::Command::new("wl-paste")
            .args(["--no-newline", "--type", "text"])
            .output()
            .unwrap();
        let expected = own
            .status
            .success()
            .then(|| String::from_utf8_lossy(&own.stdout).into_owned());
        assert_eq!(read, expected);
    }

    /// The Linux tray's menu is the one Windows and the Mac have, each item doing what
    /// theirs does, a click on the icon opens the window, and a reply waiting turns its
    /// icon to the mark with a dot, asking for attention (LOO-744).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_linux_tray_has_the_others_menu() {
        use super::sni::{Item, ICON, ICON_WAITING};
        use super::TrayAction;
        use ksni::Tray as _;
        let mut item = Item {
            login: false,
            waiting: false,
            theme_path: String::new(),
            pixmap: Vec::new(),
            pixmap_waiting: Vec::new(),
        };
        let menu = item.menu();
        let labels: Vec<String> = menu
            .iter()
            .map(|m| match m {
                ksni::MenuItem::Standard(s) => s.label.clone(),
                ksni::MenuItem::Checkmark(c) => format!("[{}] {}", c.checked, c.label),
                ksni::MenuItem::Separator => "-".into(),
                _ => "?".into(),
            })
            .collect();
        assert_eq!(
            labels,
            [
                "Open loom",
                "-",
                "[false] Start at login",
                "Check for updates",
                "-",
                "Quit loom"
            ]
        );
        let _ = super::sni::taken();
        for m in &menu {
            match m {
                ksni::MenuItem::Standard(s) => (s.activate)(&mut item),
                ksni::MenuItem::Checkmark(c) => (c.activate)(&mut item),
                _ => {}
            }
        }
        item.activate(0, 0);
        assert_eq!(
            super::sni::taken(),
            [
                TrayAction::Open,
                TrayAction::StartAtLogin(true),
                TrayAction::CheckUpdates,
                TrayAction::Quit,
                TrayAction::Open
            ]
        );
        assert!(item.login);
        assert_eq!(
            (item.icon_name(), item.status()),
            (ICON.to_string(), ksni::Status::Active)
        );
        item.waiting = true;
        assert_eq!(
            (item.icon_name(), item.status()),
            (ICON_WAITING.to_string(), ksni::Status::NeedsAttention)
        );
        assert_eq!(item.attention_icon_name(), ICON_WAITING);
    }

    /// The tray's dot sits in the mark's top right corner, in its ink, cut clear of it,
    /// and leaves the rest of the mark as it was.
    #[test]
    fn the_dot_sits_clear_of_the_mark() {
        let mark = include_bytes!("../../design/logo/png/light-64.png");
        let dotted = super::with_dot(mark).expect("a PNG");
        let before = image::load_from_memory(mark).unwrap().to_rgba8();
        let after = image::load_from_memory(&dotted).unwrap().to_rgba8();
        assert_eq!(after.dimensions(), (64, 64));
        let ink = *before.pixels().max_by_key(|p| p.0[3]).unwrap();
        // The dot's middle, at 80 % across and 20 % down.
        assert_eq!(*after.get_pixel(51, 12), ink);
        // The clear ring round it, between 14 % and 20 % of the side.
        for (x, y) in [(51, 1), (51, 23), (40, 12), (62, 12)] {
            assert_eq!(after.get_pixel(x, y).0[3], 0, "{x},{y}");
        }
        // The mark's bottom line, far from it, is as it was.
        for x in 8..30 {
            assert_eq!(after.get_pixel(x, 52), before.get_pixel(x, 52), "{x}");
        }
        assert!(before.get_pixel(15, 52).0[3] > 200);
    }

    // Needs a screen, so CI leaves it out: `cargo test -- --ignored` runs it.
    #[test]
    #[ignore]
    fn takes_the_main_screen() {
        let (jpeg, w, h) = super::screenshot().expect("a screenshot");
        assert!(w > 0 && h > 0);
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF]);
        let shot = image::load_from_memory(&jpeg).expect("a JPEG");
        assert!(shot.width().max(shot.height()) <= super::SHOT_SIDE);
    }

    /// loom.exe's icons, light then dark (build.rs), as this test program carries them too.
    #[cfg(windows)]
    #[test]
    fn carries_the_light_and_the_dark_icon() {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{LoadImageW, IMAGE_ICON, LR_SHARED};
        for id in [1usize, 2] {
            // SAFETY: an icon from this program's own resources, shared, never freed.
            let icon = unsafe {
                LoadImageW(
                    GetModuleHandleW(std::ptr::null()),
                    id as _,
                    IMAGE_ICON,
                    32,
                    32,
                    LR_SHARED,
                )
            };
            assert!(!icon.is_null(), "no icon {id}");
        }
    }

    /// A shortcut to loom is pointed at the icon for the theme and keeps the rest; one
    /// to another program is left alone.
    #[cfg(windows)]
    #[test]
    fn points_loom_s_shortcut_at_the_theme_s_icon() {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::System::Com::*;
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let dir = std::env::temp_dir().join(format!("loom-icon-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("loom.exe");
        let other = dir.join("other.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        std::fs::write(&other, b"MZ").unwrap();
        let make = |lnk: &std::path::Path, target: &std::path::Path| unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
            link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)
                .unwrap();
            link.SetDescription(&HSTRING::from("kept")).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Save(&HSTRING::from(lnk.as_os_str()), true).unwrap();
        };
        let read = |lnk: &std::path::Path| unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Load(&HSTRING::from(lnk.as_os_str()), STGM_READ)
                .unwrap();
            let mut icon = [0u16; 1024];
            let mut index = -1;
            link.GetIconLocation(&mut icon, &mut index).unwrap();
            let mut said = [0u16; 1024];
            link.GetDescription(&mut said).unwrap();
            let end = said.iter().position(|&c| c == 0).unwrap_or(0);
            (index, String::from_utf16_lossy(&said[..end]))
        };
        let ours = dir.join("loom.lnk");
        let theirs = dir.join("other.lnk");
        make(&ours, &exe);
        make(&theirs, &other);
        super::point_icon(&ours, &exe, 1).unwrap();
        super::point_icon(&theirs, &exe, 1).unwrap();
        assert_eq!(read(&ours), (1, "kept".to_string()));
        assert_eq!(read(&theirs).0, 0);
        super::point_icon(&ours, &exe, 0).unwrap();
        assert_eq!(read(&ours).0, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A window put in its place to wait hidden, as when loom starts in the tray, is
    /// hidden before it moves, reads back in that place, maximized too, and is never
    /// given the focus. It starts shown, as GPUI opens the window before loom started at
    /// login sends it to the tray, but far off screen.
    #[cfg(windows)]
    #[test]
    fn a_window_keeps_the_place_it_is_put_in() {
        use crate::place::{Place, Rect};
        use std::cell::RefCell;
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindowVisible, RegisterClassW,
            SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SW_HIDE, SW_SHOWNOACTIVATE, WINDOWPOS, WM_WINDOWPOSCHANGED, WNDCLASSW,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW,
        };
        thread_local! {
            // Each move the window made: whether it was visible, and its left edge.
            static MOVES: RefCell<Vec<(bool, i32)>> = const { RefCell::new(Vec::new()) };
        }
        unsafe extern "system" fn record(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // SAFETY: WM_WINDOWPOSCHANGED's lparam is a WINDOWPOS, for this call.
            unsafe {
                if msg == WM_WINDOWPOSCHANGED {
                    let pos = &*(l as *const WINDOWPOS);
                    if pos.flags & SWP_NOMOVE == 0 {
                        let seen = IsWindowVisible(h) != 0;
                        MOVES.with(|m| m.borrow_mut().push((seen, pos.x)));
                    }
                }
                DefWindowProcW(h, msg, w, l)
            }
        }
        let class: Vec<u16> = "loom-place-test\0".encode_utf16().collect();
        // SAFETY: a window class of this test's own, and a window of it that never takes
        // the focus or a taskbar button, destroyed at the end.
        let hwnd = unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(record);
            wc.hInstance = module;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                -10000,
                -10000,
                400,
                300,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module,
                std::ptr::null(),
            );
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            hwnd
        } as isize;
        assert_ne!(hwnd, 0);
        // SAFETY: the window made above.
        assert_ne!(unsafe { IsWindowVisible(hwnd as _) }, 0);
        // On the main screen wherever it is: its work area always holds this.
        let main = super::screens()[0];
        let normal = Rect {
            left: main.left + 40,
            top: main.top + 30,
            right: main.left + 40 + 700,
            bottom: main.top + 30 + 500,
        };
        for maximized in [false, true] {
            let place = Place { normal, maximized };
            super::put_window(hwnd, place, false);
            let back = super::window_place(hwnd).expect("a placement");
            assert_eq!(back.normal, normal);
            // Hidden, Windows maximizes it only once it's shown, but it reads as it
            // will open.
            assert_eq!(back.maximized, maximized);
            assert_eq!(
                super::MAXIMIZE_WHEN_SHOWN.load(std::sync::atomic::Ordering::Relaxed),
                maximized
            );
            // SAFETY: the window made above.
            assert_eq!(unsafe { IsWindowVisible(hwnd as _) }, 0);
        }
        // Moved while it waits hidden, as by a display change, it still reads maximized,
        // so the place kept then opens it maximized next time. Off screen again, then
        // shown there, not maximized, it reads as it is.
        // SAFETY: the window made above.
        unsafe {
            SetWindowPos(
                hwnd as _,
                std::ptr::null_mut(),
                -10000,
                -10000,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        assert!(super::window_place(hwnd).expect("a placement").maximized);
        // SAFETY: the window made above.
        unsafe { ShowWindow(hwnd as _, SW_SHOWNOACTIVATE) };
        assert!(!super::window_place(hwnd).expect("a placement").maximized);
        // SAFETY: the window made above.
        unsafe { ShowWindow(hwnd as _, SW_HIDE) };
        // It came onto the screen, and was hidden each time it did.
        let moves = MOVES.with(|m| m.borrow().clone());
        assert!(moves.iter().any(|&(_, x)| x > -5000), "{moves:?}");
        assert!(
            moves.iter().all(|&(seen, x)| !seen || x <= -5000),
            "{moves:?}"
        );
        super::MAXIMIZE_WHEN_SHOWN.store(false, std::sync::atomic::Ordering::Relaxed);
        // SAFETY: the window made above.
        unsafe { DestroyWindow(hwnd as _) };
    }

    /// `write_clipboard` on Wayland gives `wl-copy` the words on its input, told they're
    /// plain words, and is done once it has them, though what serves the clipboard
    /// stays behind; one that fails or hangs is said to, and one that isn't there is
    /// left to the app (LOO-768).
    #[cfg(unix)]
    #[test]
    fn wl_copy_is_given_the_words_as_plain_text() {
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("loom-wl-copy-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A stand-in for wl-copy: what it's told, what it's given, and a server left
        // running, as wl-copy leaves one.
        let script = dir.join("wl-copy");
        std::fs::write(
            &script,
            "printf '%s\\n' \"$@\" > \"$OUT/args\"\ncat > \"$OUT/words\"\n(sleep 30) &\nexit 0\n",
        )
        .unwrap();
        let stand_in = |body: Option<&str>| {
            let mut c = std::process::Command::new("sh");
            match body {
                Some(b) => c.arg("-c").arg(b),
                None => c.arg(&script),
            };
            c.env("OUT", &dir);
            c
        };
        let words = "com.example.loom.widget\n  npm run build";
        let started = Instant::now();
        let copying = super::copy_with(stand_in(None), words).expect("it starts");
        assert_eq!(copying.done(), Ok(()));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("args")).unwrap(),
            "--type\ntext/plain\n"
        );
        assert_eq!(std::fs::read_to_string(dir.join("words")).unwrap(), words);
        // One that fails, and one that never finishes.
        let failed = super::copy_with(stand_in(Some("cat > /dev/null; exit 1")), "x").unwrap();
        assert!(failed.done().is_err());
        let hung = super::copy_with(stand_in(Some("cat > /dev/null; sleep 30")), "x").unwrap();
        assert!(hung.done_within(Duration::from_millis(100)).is_err());
        // Not there at all.
        let missing = std::process::Command::new(dir.join("no-such-wl-copy"));
        assert!(super::copy_with(missing, "x").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `read_clipboard` on Wayland asks `wl-paste` for the types the clipboard has, and
    /// reads it as the first that's words, GPUI's first, with nothing added; one that has
    /// no words, or nothing, says so; one that fails or hangs is said to, and one that
    /// isn't there is left to the app (LOO-772).
    #[cfg(unix)]
    #[test]
    fn wl_paste_reads_the_words_as_gpui_would() {
        use std::time::{Duration, Instant};
        let dir = std::env::temp_dir().join(format!("loom-wl-paste-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A stand-in for wl-paste: the types in $TYPES, one a line, and the words in
        // $OUT/words, with what it was asked for the last time kept in $OUT/args.
        let script = dir.join("wl-paste");
        std::fs::write(
            &script,
            "if [ \"$1\" = --list-types ]; then\n  [ -n \"$TYPES\" ] || { echo 'Nothing is copied' >&2; exit 1; }\n  printf '%s\\n' $TYPES\n  exit 0\nfi\nprintf '%s\\n' \"$@\" > \"$OUT/args\"\ncat \"$OUT/words\"\n",
        )
        .unwrap();
        let words = "com.example.loom.widget\n  npm run build\n";
        std::fs::write(dir.join("words"), words).unwrap();
        let with = |types: &str| {
            let (script, dir, types) = (script.clone(), dir.clone(), types.to_string());
            move || {
                let mut c = std::process::Command::new("sh");
                c.arg(&script).env("OUT", &dir).env("TYPES", &types);
                c
            }
        };
        let read = |types: &str| super::paste_with(with(types)).expect("it starts").text();
        let asked = || std::fs::read_to_string(dir.join("args")).unwrap();

        // Every kind of words offered, as a browser offers them: GPUI's first is read,
        // and the trailing newline is the clipboard's own.
        let started = Instant::now();
        assert_eq!(
            read("text/html text/plain UTF8_STRING text/plain;charset=utf-8"),
            Ok(Some(words.to_string()))
        );
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(asked(), "--no-newline\n--type\ntext/plain;charset=utf-8\n");
        // Only plain text, as some terminals offer it, or in another character set.
        assert_eq!(read("text/plain"), Ok(Some(words.to_string())));
        assert_eq!(asked(), "--no-newline\n--type\ntext/plain\n");
        assert_eq!(
            read("text/plain;charset=iso-8859-1"),
            Ok(Some(words.to_string()))
        );
        assert_eq!(
            asked(),
            "--no-newline\n--type\ntext/plain;charset=iso-8859-1\n"
        );
        // A picture, and nothing at all.
        let _ = std::fs::remove_file(dir.join("args"));
        assert_eq!(read("image/png"), Ok(None));
        assert!(!dir.join("args").exists(), "it isn't asked for a picture");
        assert_eq!(read(""), Ok(None));
        // Words that went between the two runs, with what wl-paste says then.
        let gone = super::paste_with(|| {
            let mut c = std::process::Command::new("sh");
            c.args([
                "-c",
                "if [ \"$1\" = --list-types ]; then echo text/plain; exit 0; fi\necho 'Clipboard content is not available as requested type \"text/plain\"' >&2\nexit 1",
                "sh",
            ]);
            c
        })
        .unwrap();
        assert_eq!(gone.text(), Ok(None));
        // A lot of words, more than a pipe holds.
        let many = "loom ".repeat(200_000);
        std::fs::write(dir.join("words"), &many).unwrap();
        assert_eq!(read("UTF8_STRING"), Ok(Some(many)));
        // One that fails, and one that never answers.
        let failed = super::paste_with(|| {
            let mut c = std::process::Command::new("sh");
            c.args([
                "-c",
                "echo 'Failed to connect to a Wayland server' >&2; exit 1",
            ]);
            c
        })
        .unwrap();
        assert!(failed.text().unwrap_err().contains("Failed to connect"));
        let hung = super::paste_with(|| {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", "sleep 30"]);
            c
        })
        .unwrap();
        let started = Instant::now();
        assert!(hung.text_within(Duration::from_millis(200)).is_err());
        assert!(started.elapsed() < Duration::from_secs(5));
        // Not there at all.
        let missing = dir.join("no-such-wl-paste");
        assert!(super::paste_with(move || std::process::Command::new(&missing)).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
