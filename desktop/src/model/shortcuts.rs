//! The keyboard shortcuts, as Ctrl+/ lists them (docs/chat.md, "Keyboard shortcuts"), with
//! their keys as this computer writes them: Ctrl+Shift+F, or ⌘⇧F on a Mac.

/// A key in a shortcut.
#[derive(Clone, Copy, Debug, PartialEq)]
enum K {
    /// Ctrl, or ⌘ on a Mac.
    Mod,
    /// Ctrl on either.
    Ctrl,
    Alt,
    Shift,
    Key(&'static str),
}

/// One shortcut: what it does, and its keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub what: &'static str,
    pub keys: String,
}

/// The keys as a Mac writes them, ⌥⌘↓, or as Windows does, Alt+↓.
fn written(keys: &[K], mac: bool) -> String {
    if mac {
        return keys
            .iter()
            .map(|k| match k {
                K::Mod => "⌘",
                K::Ctrl => "⌃",
                K::Alt => "⌥",
                K::Shift => "⇧",
                K::Key(k) => k,
            })
            .collect();
    }
    keys.iter()
        .map(|k| match k {
            K::Mod | K::Ctrl => "Ctrl",
            K::Alt => "Alt",
            K::Shift => "Shift",
            K::Key(k) => k,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Every shortcut, in the list's order: the new ones, then those the app had.
pub fn all(mac: bool) -> Vec<Shortcut> {
    use K::*;
    // Next and previous agent hold ⌥⌘ on a Mac, where ⌥ and an arrow move the caret.
    let step: &[K] = if mac { &[Alt, Mod] } else { &[Alt] };
    let with = |held: &[K], k: &'static str| {
        let mut v = held.to_vec();
        v.push(Key(k));
        v
    };
    let list: Vec<(&'static str, Vec<K>)> = vec![
        ("Quick switcher", vec![Mod, Key("K")]),
        ("Keyboard shortcuts", vec![Mod, Key("/")]),
        ("Next agent", with(step, "↓")),
        ("Previous agent", with(step, "↑")),
        ("New agent", vec![Mod, Key("N")]),
        ("Write a message", vec![Mod, Key("L")]),
        ("Stop the reply", vec![Mod, Key(".")]),
        ("Settings", vec![Mod, Key(",")]),
        ("Search every chat", vec![Mod, Shift, Key("F")]),
        ("Find in the chat", vec![Mod, Key("F")]),
        ("Show or hide the sidebar", vec![Mod, Key("B")]),
        ("Attach files", vec![Mod, Key("U")]),
        ("Paste as plain text", vec![Mod, Shift, Key("V")]),
        ("Pick an answer on a card", vec![Mod, Key("1–9")]),
        ("Pinned messages", vec![Mod, Shift, Key("P")]),
        ("Live mode or dictation", vec![Ctrl, Shift, Key("Space")]),
    ];
    list.into_iter()
        .map(|(what, keys)| Shortcut {
            what,
            keys: written(&keys, mac),
        })
        .collect()
}

/// The shortcuts whose names have every word of `query`, each as a word's start, or
/// whose keys are what's typed: all of them while nothing is.
pub fn found(query: &str, mac: bool) -> Vec<Shortcut> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return all(mac);
    }
    all(mac)
        .into_iter()
        .filter(|s| {
            let what = s.what.to_lowercase();
            let keys = s.keys.to_lowercase();
            q.split_whitespace()
                .all(|w| super::switcher::word_start(&what, w).is_some())
                || keys.replace(' ', "").contains(&q.replace(' ', ""))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys_of(list: &[Shortcut], what: &str) -> String {
        list.iter().find(|s| s.what == what).unwrap().keys.clone()
    }

    #[test]
    fn the_list_has_every_shortcut_with_this_computers_keys() {
        let win = all(false);
        assert_eq!(win.len(), 16);
        assert_eq!(win[0].what, "Quick switcher");
        assert_eq!(keys_of(&win, "Quick switcher"), "Ctrl+K");
        assert_eq!(keys_of(&win, "Next agent"), "Alt+↓");
        assert_eq!(keys_of(&win, "Search every chat"), "Ctrl+Shift+F");
        assert_eq!(keys_of(&win, "Pick an answer on a card"), "Ctrl+1–9");
        let mac = all(true);
        assert_eq!(keys_of(&mac, "Quick switcher"), "⌘K");
        assert_eq!(keys_of(&mac, "Next agent"), "⌥⌘↓");
        assert_eq!(keys_of(&mac, "Previous agent"), "⌥⌘↑");
        assert_eq!(keys_of(&mac, "Search every chat"), "⌘⇧F");
        // Dictation's is Ctrl on a Mac too.
        assert_eq!(keys_of(&mac, "Live mode or dictation"), "⌃⇧Space");
    }

    #[test]
    fn finding_a_shortcut_goes_by_its_words_or_its_keys() {
        let names = |q: &str| -> Vec<&str> { found(q, false).iter().map(|s| s.what).collect() };
        assert_eq!(names("").len(), 16);
        assert_eq!(
            names("agent"),
            ["Next agent", "Previous agent", "New agent"]
        );
        assert_eq!(names("sea ev"), ["Search every chat"]);
        // A word's start, not the middle of one.
        assert!(names("gent").is_empty());
        assert_eq!(names("ctrl+shift+p"), ["Pinned messages"]);
        assert_eq!(found("⌘K", true)[0].what, "Quick switcher");
        assert!(names("nothing like it").is_empty());
    }
}
