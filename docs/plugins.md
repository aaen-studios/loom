# Plugins

Agents and people can extend loom itself:

- **Panels:** small web apps inside loom, such as a dashboard, a tracker or a form. They're HTML, CSS and JavaScript, shown in a web view of their own (below), the only web view in either app. Panels live on the instance, so they show on every device, the phone too.
- **Tools:** an MCP server in any language, Calx scripts included, that the instance runs.
- **A manifest**, `plugin.toml`, gives the name, version, permissions, and the panel and tool server it has.
- **Agents write plugins.** An agent makes or edits a plugin with tools, as it edits its own instructions. Each change is a revision. A plugin that asks for new permissions waits for your approval.
- **Plugins are files**, like agents. They export as folders and move with the instance.
- **The App Store.** Apple's guideline 4.7 sets conditions for HTML5 mini apps and plug-ins in an app. Check them before submitting.

## The panel sandbox

A panel is code that an agent wrote, or that came from someone else, running inside the app. The app can do everything you can: it talks to the core, which holds your login. If a panel's JavaScript could reach the app, it could act as you, or send your data anywhere. So each panel is walled off:

- **Its own web view,** and nothing else runs in it. On desktop that's WebView2 on Windows and WKWebView on macOS, embedded in the GPUI window through `wry`. On iPhone it's a WKWebView. The panel is loaded from a custom scheme with an origin of its own, and the web view has no bindings into the app beyond the one below.
- **No network.** A content security policy (`connect-src 'none'` and the like), plus the web view refusing any request outside the panel's own scheme, stops it fetching anything or sending anything out. The policy also sandboxes the page with scripts only, so its origin is no one's, and so is each blank frame's it makes, which it can't reach into. A click on a link out of the panel does nothing, and on a Mac the web view may reach no host at all.
- **One door.** The panel talks to the app only through one message handler (`window.ipc` from `wry`, a `WKScriptMessageHandler` on iPhone). The app checks each message against what the panel's manifest asked for and you allowed: its own storage, reading certain data, calling certain commands, messaging an agent. It answers only those.
- **Storage through the door.** A panel's data belongs on the instance, where it syncs to every device and moves with it, so the web view's own storage is turned off.

An embedded web view is a native window of its own, laid over the GPUI window, so GPUI can't draw menus or popovers on top of a panel. Panels are laid out so nothing needs to overlap them, and what does go over the whole window (the popup, a picture open big, the browser full size) hides the panel while it's open, which comes back where it was once that closes. It has the keyboard only once it's clicked into: a panel or a page is made without it, a press anywhere on loom's own window takes it back, and one hidden or closed while it has it gives it back, so the composer always takes typing. CI runs a panel that tries to break out, on Windows and on macOS, and checks that it can't reach the app or the network.

That test is `loom --panel-test` (`desktop/src/panel_test.rs`), in CI on Windows and on the Mac. Its first runs showed two things. The policy and WebView2's request filter each stop every HTTP request on their own. WebRTC goes around both, and around the proxy too, and WebView2 has no switch for it, so a script that runs first in every frame, blank frames included, takes it away.

On the Mac its first run got out of WKWebView in two ways. WebRTC and storage from a blank frame: WKWebView runs no script in a blank frame, so the prelude can't take them away there. The policy's sandbox closes that, since the page can't reach into the frame. And a TCP connection, from a link the page clicked: WebKit connects to a link's host as it's clicked, before the policy, the sandbox or anything else sees it. WKWebView has public ways to do what WebView2's filter and proxy do: a content rule list that blocks every load but the panel's own, and a proxy that isn't there for its data store, which keeps nothing. But the link's connection skips the rule list, and macOS never sends an address on the computer or its network to a proxy. So the prelude cancels a click on a link out of the panel: on the window, on every shadow root the page makes, and around a click the page sends into a tree of its own. With that the test passes on the Mac. A link in a closed shadow root that the page's own HTML declares still got through, when it or something in its slot was clicked, as script can't see into one, and the test now has two such links. Only WebKit's secluded settings turn that connection off, so a panel's web view sets two, each checked for first: `_allowedNetworkHosts`, an empty set, which WebKit checks before every load and before that connection, and the data store's `allowsServerPreconnect`, off. Either one stops it alone. A macOS without the first opens no panels or pages, and says so. The iPhone gets the same test with its WKWebView.

Later: Calx library plugins in the server (Calx's own `@export` plugins), once loom can build them with the Calx it was built with.
