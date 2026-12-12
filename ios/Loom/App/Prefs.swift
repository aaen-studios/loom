import Foundation

/// How this phone shows loom, as the person set it in Settings, kept on the phone as the
/// desktop keeps its `prefs.json`: the keys `@AppStorage` keeps them under.
enum Prefs {
    static let appearance = "loom.appearance"
    /// How an agent's answer shows: `plain` (the default) or `bubbles`.
    static let replies = "loom.replies"
    static let bubbles = "bubbles"
    static let plain = "plain"
    /// Whether the person's bubbles are the agent's colour itself or a breath of it (the
    /// default). `@AppStorage` keeps it only once the person sets it, so a phone that never
    /// did takes the default, and one whose person picked Vibrant keeps it.
    static let vibrant = "loom.vibrant_bubbles"
    /// Settings → Emoji (docs/chat.md, "Emoji"): the smiley in the composer (on), whether `:)`
    /// and a space turn into 🙂 (off), and the skin tone, 0 for none and 1 to 5.
    static let emojiButton = "loom.emoji_button"
    static let emoticons = "loom.emoticons"
    static let skinTone = "loom.skin_tone"
    /// Settings → Chat → Show context: the chat header's ring and its card (off).
    static let showContext = "loom.show_context"
    /// Settings › Voice → Hold to talk: the composer's mic records while it's held (off),
    /// kept on the phone as a keyboard's shortcut is.
    static let holdToTalk = "loom.hold_to_talk"
    /// The + sheet's Camera → Save to Photos: what's taken is saved to the phone's Photos
    /// too (off), as the person last left it.
    static let saveTaken = "loom.save_taken"
    /// Settings → Chat → Thoughts: whether a reply shows its agent's thoughts among its
    /// steps, `hidden` (the default, as on the desktop), `folded` or `open`.
    static let thoughts = "loom.thoughts"
    static let thoughtsHidden = "hidden"
    static let thoughtsFolded = "folded"
    static let thoughtsOpen = "open"
}
