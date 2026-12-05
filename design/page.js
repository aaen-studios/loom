// How big an agent's page is (docs/agents-that-do-things.md, "Pages in the chat"). The server puts it in every
// page after loom's theme (server/pages.calx), and it says the page's size to whatever
// shows it: the desktop's web view, the picture the server takes, and loom.rip's frame.
//
// A size is [height, width, content], in CSS pixels: how tall the page is laid out at
// its width, and how wide what's drawn in it is, which is less for a small chart or a
// card. The page is always laid out at all the width it's given, and its frame cut to its
// content, so it never lays out again at another width. window.__loom_size() gives it;
// window.__loom_tell, where the one showing the page set it, is told each new one once
// the page is ready (window.__loom_ready()): loaded, with its pictures and fonts.
(() => {
  const MOST = 4000;
  const clear = (c) => c === "rgba(0, 0, 0, 0)" || c === "transparent";
  // What's drawn in an element, rather than only holding what is: a picture, a control,
  // a line, or a box with a background, a border or a shadow, or one that scrolls.
  const drawn = (n, s) =>
    /^(img|svg|canvas|video|iframe|input|select|textarea|button|hr|progress|meter|object|embed)$/i.test(n.tagName) ||
    !clear(s.backgroundColor) || s.backgroundImage !== "none" || s.boxShadow !== "none" ||
    ["Top", "Right", "Bottom", "Left"].some((k) => parseFloat(s["border" + k + "Width"]) > 0 && s["border" + k + "Style"] !== "none") ||
    /(auto|scroll)/.test(s.overflowX + s.overflowY);
  // How far right what's drawn reaches, at most `room`.
  const reach = (room) => {
    const b = document.body;
    if (!b) return room;
    const bs = getComputedStyle(b);
    if (!clear(bs.backgroundColor) || bs.backgroundImage !== "none") return room;
    let right = 0, count = 0;
    const text = document.createRange();
    const walk = document.createTreeWalker(b, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; ) {
      if (right >= room || ++count > MOST) return room;
      if (n.nodeType === 3) {
        if (n.data.trim()) {
          text.selectNodeContents(n);
          for (const r of text.getClientRects()) if (r.width) right = Math.max(right, r.right);
        }
        n = walk.nextNode();
        continue;
      }
      const s = getComputedStyle(n);
      if (s.display === "none") { n = next(walk); continue; }
      const box = n.getBoundingClientRect();
      if (box.width && box.height && drawn(n, s)) right = Math.max(right, box.right);
      // What's inside a picture, a control or a scrolling box is within its box.
      n = /^(svg|canvas|video|iframe|select|textarea|object|embed)$/i.test(n.tagName) || /(auto|scroll)/.test(s.overflowX) ? next(walk) : walk.nextNode();
    }
    return Math.min(room, right);
  };
  // The node after `walk`'s, past what's in it.
  const next = (walk) => {
    for (let n = walk.currentNode; n; n = walk.parentNode()) {
      const s = walk.nextSibling();
      if (s) return s;
    }
    return null;
  };
  // Its root's own box, not its scroll height, which is never less than the view's, or
  // its body's bottom where what's in it reaches past it, as a body as tall as the window
  // (100vh) does; and what's wider than the page, which loom's theme keeps from scrolling.
  const size = () => {
    const r = document.documentElement, b = document.body;
    const room = r.clientWidth;
    let tall = r.getBoundingClientRect().height;
    if (b) tall = Math.max(tall, b.getBoundingClientRect().top + b.scrollHeight + (parseFloat(getComputedStyle(b).marginBottom) || 0));
    const wide = r.scrollWidth > room + 1 ? r.scrollWidth : reach(room);
    return [Math.ceil(tall), room, Math.min(room, Math.ceil(wide))];
  };
  Object.defineProperty(window, "__loom_size", { value: size });
  // Whether it's drawn as it will stay: loaded, with its pictures and fonts, and nothing
  // in it changed for a moment, as a script that fills it after it loads does; or a while
  // since it began, for a font or a picture that never comes, or a page that never stops
  // changing (LOO-482). Its size is only said once it is, so no one sizes its place by a
  // layout it then leaves. Once ready, it stays so, and says how it grows as it does.
  // The while is from when this script began, not from the window's start: the server
  // puts a page in a tab that was opened blank first (Page.setDocumentContent), whose
  // clock counts from then, seconds before on a busy computer (LOO-749).
  const QUIET = 300, READY_MOST = 2500, began = performance.now();
  let loaded = document.readyState === "complete" ? performance.now() : 0, changed = 0, was = false;
  addEventListener("load", () => { loaded = performance.now(); soon(); }, { once: true });
  const ready = () =>
    (was ||=
      (loaded > 0 &&
        performance.now() - Math.max(loaded, changed) > QUIET &&
        (!document.fonts || document.fonts.status === "loaded") &&
        [...document.images].every((i) => i.complete)) ||
      performance.now() - began > READY_MOST);
  if (!("__loom_ready" in window)) Object.defineProperty(window, "__loom_ready", { value: ready });
  let told = "", due = false;
  const tell = () => {
    due = false;
    const t = window.__loom_tell;
    if (typeof t !== "function") return;
    if (!ready()) {
      setTimeout(soon, 50);
      return;
    }
    const s = size();
    if (String(s) === told) return;
    told = String(s);
    t(s);
  };
  // Once a frame at most, before it's drawn, and in a while where frames don't come, as
  // in a view that's hidden.
  const soon = () => {
    if (due) return;
    due = true;
    requestAnimationFrame(() => due && tell());
    setTimeout(() => due && tell(), 200);
  };
  const watch = () => {
    const o = new ResizeObserver(soon);
    o.observe(document.documentElement);
    if (document.body) o.observe(document.body);
    new MutationObserver(() => { changed = performance.now(); soon(); }).observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true });
    addEventListener("toggle", soon, true);
    addEventListener("load", soon, true);
    addEventListener("resize", soon);
    if (document.fonts) document.fonts.ready.then(soon);
    tell();
  };
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", watch, { once: true }); else watch();
})();
