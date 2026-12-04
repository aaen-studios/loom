// Whether an agent's page keeps a wheel turned over `target`, `up` or down, rather than
// passing it on to the chat it sits in (docs/agents-that-do-things.md, "Pages in the chat"). The desktop's web
// view for a page puts this in it (desktop/src/panel.rs) and passes on every wheel it
// doesn't keep.
//
// The page as a whole never scrolls (loom's theme keeps its root from it), so its root is
// never what keeps a wheel, even where what's in it reaches past its place, as a hidden
// tooltip does. Only a box the page made scroll, under the pointer, that can still scroll
// that way keeps it; at its end the wheel goes on to the chat, as a box inside a page does
// (LOO-483).
((target, up) => {
  const top = [document.scrollingElement, document.documentElement, document.body];
  const can = (n) => (up ? n.scrollTop > 0 : n.scrollTop + n.clientHeight < n.scrollHeight - 1);
  for (let n = target; n && n.nodeType === 1 && !top.includes(n); n = n.parentNode) {
    if (/(auto|scroll|overlay)/.test(getComputedStyle(n).overflowY) && can(n)) return true;
  }
  return false;
})
