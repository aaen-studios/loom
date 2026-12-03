//! A view's own items in its message's menu (docs/weft-spec.md, "Export"). A right
//! click on a view opens the message's menu with these first, then a line and the
//! message's own. Each part of Weft that gives a view an item adds it to `items`.

use gpui_kit::assets::IconName as Ico;

/// One of a view's items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// A picture of it on the clipboard, in the app's theme (`view.export`).
    CopyPicture,
    /// A picture of it saved where the person picks (`view.export`).
    SavePicture,
    /// For a view with sounds: it sounds no more here, or sounds again
    /// (docs/weft-spec.md, "Sound"), as the chat header's chip does for every view
    /// playing in the chat.
    Mute,
    Unmute,
}

impl Item {
    pub fn title(self) -> &'static str {
        match self {
            Item::CopyPicture => "Copy as picture",
            Item::SavePicture => "Save as picture…",
            Item::Mute => "Mute",
            Item::Unmute => "Unmute",
        }
    }

    pub fn icon(self) -> Ico {
        match self {
            Item::CopyPicture => Ico::Image,
            Item::SavePicture => Ico::ImageDown,
            Item::Mute => Ico::VolumeX,
            Item::Unmute => Ico::Volume2,
        }
    }

    /// Its element's id in the menu.
    pub fn key(self) -> &'static str {
        match self {
            Item::CopyPicture => "ctx-view-copy",
            Item::SavePicture => "ctx-view-save",
            Item::Mute => "ctx-view-mute",
            Item::Unmute => "ctx-view-unmute",
        }
    }
}

/// What the menu of `view` has, in order, `None` being a line between two groups:
/// with sounds, Mute after a line, or Unmute where the person `muted` it here.
pub fn items(view: &crate::weft::View, muted: bool) -> Vec<Option<Item>> {
    let mut out = vec![Some(Item::CopyPicture), Some(Item::SavePicture)];
    if !view.sounds.is_empty() || !view.seqs.is_empty() {
        out.push(None);
        out.push(Some(if muted { Item::Unmute } else { Item::Mute }));
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_views_menu_offers_its_picture() {
        let v = crate::weft::View::of(&serde_json::json!({"id": "v1", "title": "Pixel art", "tree": {"t": "box", "id": "n0"}})).unwrap();
        assert_eq!(
            items(&v, false),
            vec![Some(Item::CopyPicture), Some(Item::SavePicture)]
        );
        assert_eq!(Item::SavePicture.title(), "Save as picture…");
    }

    #[test]
    fn a_view_with_sounds_can_be_muted_from_its_menu() {
        let v = crate::weft::View::of(
            &serde_json::json!({"id": "v1", "title": "Beat", "tree": {"t": "box", "id": "n0"},
            "sounds": {"kick": {"src": "drum:kick"}}}),
        )
        .unwrap();
        let pictures = [Some(Item::CopyPicture), Some(Item::SavePicture)];
        assert_eq!(
            items(&v, false),
            [&pictures[..], &[None, Some(Item::Mute)]].concat()
        );
        assert_eq!(
            items(&v, true),
            [&pictures[..], &[None, Some(Item::Unmute)]].concat()
        );
    }

    #[test]
    fn a_saved_picture_is_named_by_its_title() {
        assert_eq!(picture_name("Pixel art"), "Pixel art.png");
        assert_eq!(picture_name("Sales: Q3 / Q4"), "Sales Q3 Q4.png");
        assert_eq!(picture_name("  ...  "), "View.png");
    }
}
