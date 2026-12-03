//! A view's own items in its message's menu (docs/weft-spec.md, "Export"). A right
//! click on a view opens the message's menu with these first, then a line and the
//! message's own. Each part of Weft that gives a view an item adds it to `items`.

use chrono::{DateTime, Local, TimeZone};
use gpui_kit::assets::IconName as Ico;

use crate::model::live_views::Act;

/// One of a view's items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// What a live view can do now (protocol.md, "Live views"): Update now, Renew,
    /// Pause or Resume, and Stop.
    Live(Act),
    /// A picture of it on the clipboard, in the app's theme (`view.export`).
    CopyPicture,
    /// A picture of it saved where the person picks (`view.export`).
    SavePicture,
    /// It kept as one of the person's apps, by the name they give it where the menu was
    /// (`app.save`; docs/weft-spec.md, "Apps"). Not for a view that's an app already.
    SaveApp,
    /// For a view with sounds: it sounds no more here, or sounds again
    /// (docs/weft-spec.md, "Sound"), as the chat header's chip does for every view
    /// playing in the chat.
    Mute,
    Unmute,
    /// For a view with reminders: the menu lists them in its place, each with when it
    /// comes and × to stop it (docs/weft-spec.md, "Reminders").
    Reminders,
}

impl Item {
    pub fn title(self) -> &'static str {
        match self {
            Item::Live(act) => act.title(),
            Item::CopyPicture => "Copy as picture",
            Item::SavePicture => "Save as picture…",
            Item::SaveApp => "Save as app…",
            Item::Mute => "Mute",
            Item::Unmute => "Unmute",
            Item::Reminders => "Reminders",
        }
    }

    pub fn icon(self) -> Ico {
        match self {
            Item::Live(Act::UpdateNow) => Ico::RotateCw,
            Item::Live(Act::Renew) => Ico::RefreshCw,
            Item::Live(Act::Pause) => Ico::Pause,
            Item::Live(Act::Resume) => Ico::Play,
            Item::Live(Act::Stop) => Ico::Square,
            Item::CopyPicture => Ico::Image,
            Item::SavePicture => Ico::ImageDown,
            Item::SaveApp => Ico::AppWindow,
            Item::Mute => Ico::VolumeX,
            Item::Unmute => Ico::Volume2,
            Item::Reminders => Ico::Bell,
        }
    }

    /// Its element's id in the menu.
    pub fn key(self) -> &'static str {
        match self {
            Item::Live(Act::UpdateNow) => "ctx-view-live-run",
            Item::Live(Act::Renew) => "ctx-view-live-renew",
            Item::Live(Act::Pause) => "ctx-view-live-pause",
            Item::Live(Act::Resume) => "ctx-view-live-resume",
            Item::Live(Act::Stop) => "ctx-view-live-stop",
            Item::CopyPicture => "ctx-view-copy",
            Item::SavePicture => "ctx-view-save",
            Item::SaveApp => "ctx-view-app",
            Item::Mute => "ctx-view-mute",
            Item::Unmute => "ctx-view-unmute",
            Item::Reminders => "ctx-view-reminders",
        }
    }

    /// Whether it opens a list of its own in the menu's place, with a chevron.
    pub fn opens(self) -> bool {
        self == Item::Reminders
    }
}

/// What the menu of `view` has, in order, `None` being a line between two groups: a
/// live view's controls first, at `now` (Unix ms), then its pictures, Save as app… for
/// a view that isn't one, and with sounds, Mute after a line, or Unmute where the
/// person `muted` it here; with reminders, Reminders after them.
pub fn items(view: &crate::weft::View, muted: bool, now: i64) -> Vec<Option<Item>> {
    let mut out: Vec<Option<Item>> = Vec::new();
    if let Some(live) = &view.live {
        out.extend(live.menu(now).into_iter().map(|a| Some(Item::Live(a))));
        out.push(None);
    }
    out.extend([Some(Item::CopyPicture), Some(Item::SavePicture)]);
    if view.app.is_none() {
        out.push(Some(Item::SaveApp));
    }
    let sounds = !view.sounds.is_empty() || !view.seqs.is_empty();
    if sounds || !view.reminders.is_empty() {
        out.push(None);
    }
    if sounds {
        out.push(Some(if muted { Item::Unmute } else { Item::Mute }));
    }
    if !view.reminders.is_empty() {
        out.push(Some(Item::Reminders));
    }
    out
}

/// When a reminder comes, on this computer's clock, under its words in the menu:
/// "Every day 20:00", "Every weekday 09:00", "Every Monday 09:00" for one that comes
/// again, and "Today 14:35", "Tomorrow 09:00", "Fri 09:00" within the week or
/// "3 Dec 09:00" after for one that comes once, and "Now" for one whose time has come.
pub fn when_words(r: &crate::weft::Reminder, now: DateTime<Local>) -> String {
    let Some(t) = Local.timestamp_millis_opt(r.at).single() else {
        return String::new();
    };
    let clock = t.format("%H:%M");
    match r.every.as_str() {
        "day" => format!("Every day {clock}"),
        "weekday" => format!("Every weekday {clock}"),
        "week" => t.format("Every %A %H:%M").to_string(),
        _ if t <= now => "Now".into(),
        _ => match (t.date_naive() - now.date_naive()).num_days() {
            0 => format!("Today {clock}"),
            1 => format!("Tomorrow {clock}"),
            2..=6 => t.format("%a %H:%M").to_string(),
            _ => t.format("%-d %b %H:%M").to_string(),
        },
    }
}

/// The name a saved picture of a view is offered under: its title, as a file's name.
pub fn picture_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches('.').trim();
    format!("{}.png", if name.is_empty() { "View" } else { name })
}

/// The name Save as app… offers: the view's title on one line, at most 60 bytes as
/// the instance takes, or "App" for a view without one.
pub fn app_name(title: &str) -> String {
    let mut name = title.split_whitespace().collect::<Vec<_>>().join(" ");
    while name.len() > 60 {
        name.pop();
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        "App".to_string()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_views_menu_offers_its_picture_and_saving_it_as_an_app() {
        let v = crate::weft::View::of(&serde_json::json!({"id": "v1", "title": "Pixel art", "tree": {"t": "box", "id": "n0"}})).unwrap();
        assert_eq!(
            items(&v, false, 0),
            vec![
                Some(Item::CopyPicture),
                Some(Item::SavePicture),
                Some(Item::SaveApp)
            ]
        );
        assert_eq!(Item::SavePicture.title(), "Save as picture…");
        assert_eq!(Item::SaveApp.title(), "Save as app…");
        // A view that's one of the person's apps already isn't saved again.
        let app = crate::weft::View::of(
            &serde_json::json!({"id": "v1", "title": "Drums", "tree": {"t": "box", "id": "n0"},
            "app": {"id": "app_1", "name": "drum machine", "icon": "drum"}}),
        )
        .unwrap();
        assert_eq!(
            items(&app, false, 0),
            vec![Some(Item::CopyPicture), Some(Item::SavePicture)]
        );
    }

    #[test]
    fn a_view_with_sounds_can_be_muted_from_its_menu() {
        let v = crate::weft::View::of(
            &serde_json::json!({"id": "v1", "title": "Beat", "tree": {"t": "box", "id": "n0"},
            "sounds": {"kick": {"src": "drum:kick"}}}),
        )
        .unwrap();
        let first = [
            Some(Item::CopyPicture),
            Some(Item::SavePicture),
            Some(Item::SaveApp),
        ];
        assert_eq!(
            items(&v, false, 0),
            [&first[..], &[None, Some(Item::Mute)]].concat()
        );
        assert_eq!(
            items(&v, true, 0),
            [&first[..], &[None, Some(Item::Unmute)]].concat()
        );
    }

    #[test]
    fn a_live_views_menu_has_its_controls_first() {
        let v = crate::weft::View::of(
            &serde_json::json!({"id": "v1", "title": "Phase 6", "tree": {"t": "box", "id": "n0"},
            "live": {"id": "rt_1", "state": "live"}}),
        )
        .unwrap();
        assert_eq!(
            items(&v, false, 0),
            vec![
                Some(Item::Live(Act::UpdateNow)),
                Some(Item::Live(Act::Renew)),
                Some(Item::Live(Act::Pause)),
                Some(Item::Live(Act::Stop)),
                None,
                Some(Item::CopyPicture),
                Some(Item::SavePicture),
                Some(Item::SaveApp)
            ]
        );
        assert_eq!(Item::Live(Act::Renew).title(), "Renew");
    }

    #[test]
    fn a_view_with_reminders_lists_them_from_its_menu() {
        let at = Local
            .with_ymd_and_hms(2026, 12, 3, 14, 35, 0)
            .single()
            .unwrap()
            .timestamp_millis();
        let v = crate::weft::View::of(&serde_json::json!({"id": "v1", "title": "Pomodoro",
            "tree": {"t": "box", "id": "n0"},
            "reminders": [{"id": "break", "at": at, "every": "", "text": "Break's over"},
                {"id": "plan", "at": at, "every": "weekday", "text": "Plan the day"}]}))
        .unwrap();
        assert_eq!(
            items(&v, false, 0),
            vec![
                Some(Item::CopyPicture),
                Some(Item::SavePicture),
                Some(Item::SaveApp),
                None,
                Some(Item::Reminders)
            ]
        );
        assert!(Item::Reminders.opens());
        let today = Local
            .with_ymd_and_hms(2026, 12, 3, 9, 0, 0)
            .single()
            .unwrap();
        assert_eq!(v.reminders[0].text, "Break's over");
        assert_eq!(when_words(&v.reminders[0], today), "Today 14:35");
        assert_eq!(when_words(&v.reminders[1], today), "Every weekday 14:35");
        let earlier = Local
            .with_ymd_and_hms(2026, 12, 2, 9, 0, 0)
            .single()
            .unwrap();
        assert_eq!(when_words(&v.reminders[0], earlier), "Tomorrow 14:35");
        // One whose time has come, its notification waiting its turn.
        let after = Local
            .with_ymd_and_hms(2026, 12, 4, 0, 1, 0)
            .single()
            .unwrap();
        assert_eq!(when_words(&v.reminders[0], after), "Now");
        let week = crate::weft::Reminder {
            every: "week".into(),
            ..v.reminders[0].clone()
        };
        assert_eq!(when_words(&week, today), "Every Thursday 14:35");
        // A change of its reminders says all of them; one without keeps them.
        let none = v
            .changed(&serde_json::json!({"rev": 0, "reminders": []}))
            .unwrap();
        assert!(none.reminders.is_empty());
        assert_eq!(
            items(&none, false, 0),
            vec![
                Some(Item::CopyPicture),
                Some(Item::SavePicture),
                Some(Item::SaveApp)
            ]
        );
        let kept = v
            .changed(&serde_json::json!({"rev": 1, "tree": {"t": "box", "id": "n0"}}))
            .unwrap();
        assert_eq!(kept.reminders.len(), 2);
    }

    #[test]
    fn a_saved_picture_is_named_by_its_title() {
        assert_eq!(picture_name("Pixel art"), "Pixel art.png");
        assert_eq!(picture_name("Sales: Q3 / Q4"), "Sales Q3 Q4.png");
        assert_eq!(picture_name("  ...  "), "View.png");
    }

    #[test]
    fn an_app_is_offered_its_views_title() {
        assert_eq!(app_name("  This   week "), "This week");
        assert_eq!(app_name(""), "App");
        assert_eq!(app_name(&"a".repeat(80)).len(), 60);
    }
}
