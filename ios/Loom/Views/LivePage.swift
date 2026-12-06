import SwiftUI
import WebKit

/// An agent's page (`html_render`), live where it is in the chat, over its picture
/// (LOO-99): its tabs, buttons and scripts work, at the picture's size, while the chat
/// scrolls past it. It's walled off as the desktop walls off a plugin's panel
/// (desktop/src/panel.rs, docs/plugins.md, "The panel sandbox"): it loads from a scheme of
/// its own, `loom-page:`, which serves the page alone under the panel's content security
/// policy, so it reaches no network; it keeps nothing, in a web view with no storage of
/// its own and the storage APIs taken away before its scripts run; and it has no door to
/// the app. A link in it goes nowhere.
struct LivePage: UIViewRepresentable {
    /// The page's file on the phone, once the core has fetched it.
    var path: String
    /// How much smaller it's drawn than its picture was taken, so it lays out at the same
    /// width and fills the same place.
    var zoom: CGFloat = 1

    static let scheme = "loom-page"

    /// The panel's policy (desktop/src/panel.rs, `CSP`): its own page, its inline scripts
    /// and styles, data and blob pictures and fonts, and nothing from anywhere else.
    static let policy = "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'none'; frame-src 'none'; child-src 'none'; worker-src 'none'; object-src 'none'; manifest-src 'none'; form-action 'none'; base-uri 'none'; sandbox allow-scripts"

    /// Runs before the page's own scripts, in every frame: no storage and no WebRTC, as
    /// the desktop's prelude for an agent's page.
    static let prelude = """
    (() => {
      const off = (o, k) => { try { Object.defineProperty(o, k, { get() { throw new Error("A page in the chat keeps nothing."); }, configurable: false }); } catch (e) {} };
      for (const k of ["localStorage", "sessionStorage", "indexedDB", "caches", "openDatabase", "RTCPeerConnection", "webkitRTCPeerConnection", "RTCDataChannel"]) off(window, k);
      off(navigator, "serviceWorker");
    })();
    """

    func makeCoordinator() -> Pages { Pages() }

    func makeUIView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.setURLSchemeHandler(context.coordinator, forURLScheme: Self.scheme)
        config.userContentController.addUserScript(WKUserScript(source: Self.prelude, injectionTime: .atDocumentStart, forMainFrameOnly: false))
        config.preferences.javaScriptCanOpenWindowsAutomatically = false
        config.dataDetectorTypes = []
        let web = WKWebView(frame: .zero, configuration: config)
        web.navigationDelegate = context.coordinator
        web.isOpaque = false
        web.backgroundColor = .clear
        web.scrollView.backgroundColor = .clear
        // The page is as tall as its picture, so the chat scrolls, not the page.
        web.scrollView.isScrollEnabled = false
        web.scrollView.contentInsetAdjustmentBehavior = .never
        web.allowsLinkPreview = false
        web.alpha = 0
        web.pageZoom = zoom
        load(web, context.coordinator)
        return web
    }

    func updateUIView(_ web: WKWebView, context: Context) {
        if abs(web.pageZoom - zoom) > 0.001 { web.pageZoom = zoom }
        if context.coordinator.path != path { load(web, context.coordinator) }
    }

    private func load(_ web: WKWebView, _ pages: Pages) {
        pages.path = path
        web.load(URLRequest(url: URL(string: "\(Self.scheme)://page/index.html")!))
    }

    /// Serves the page, and only the page, and lets the web view go nowhere else.
    @MainActor
    final class Pages: NSObject, WKURLSchemeHandler, WKNavigationDelegate {
        var path = ""

        func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
            guard let url = task.request.url, Pages.isPage(url), let data = FileManager.default.contents(atPath: path) else {
                task.didFailWithError(URLError(.fileDoesNotExist))
                return
            }
            let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: [
                "Content-Type": "text/html; charset=utf-8",
                "Content-Security-Policy": LivePage.policy,
                "Cache-Control": "no-store",
            ])!
            task.didReceive(response)
            task.didReceive(data)
            task.didFinish()
        }

        func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}

        /// The page's own address, the one thing the scheme serves.
        nonisolated static func isPage(_ url: URL) -> Bool {
            url.scheme == LivePage.scheme && url.host == "page" && url.path == "/index.html"
        }

        /// The page loads; a link, a form or a script going elsewhere goes nowhere.
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
            guard let url = action.request.url else { return .cancel }
            let ownFragment = Pages.isPage(url) && action.navigationType != .linkActivated && action.navigationType != .formSubmitted
            return ownFragment ? .allow : .cancel
        }

        /// Faded in once it's drawn, over its picture, so it never shows blank.
        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
            UIView.animate(withDuration: 0.2) { webView.alpha = 1 }
        }
    }
}
