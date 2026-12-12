// Weft's web renderer: draws the tree the instance resolves for a view (docs/weft-ir.md)
// into a page, as the desktop's GPUI renderer (desktop/src/weft/) draws it natively.
//
//   weft.render(view, root, opts)  draws `view` into `root`, replacing what's there.
//     opts.onPress(press, value, nodeId)  a press: {action, value}, {handler} (value null),
//       a form sent ({submit: true, action | handler}, its fields by name: lines of
//       "Name: value" for a reply, an object otherwise; its nodeId the form's, which the
//       instance checks the fields of), a field's `on` ({handler}, its
//       new value), a field a view keeps ({keep: its name}, its new value, for
//       view.keep), or a table's cell changed ({action: "rows"}, or {handler} for its
//       onEdit, with the cell's new value and the cell's field's id, sent as view.action
//       or view.event with that `node`). Return false to leave it to the page: `confirm`
//       is then asked with window.confirm, `open` opens and `copy` copies. A file field's
//       value, and what a box that takes a drop hears ({handler}, or {drop: true, action,
//       value} without a script), is its files: [{file, name, mime, size, w, h}]. A
//       sortable box let go in a new order comes as {handler} or {action: "rows"} with
//       {from, to}, and something dropped on a box of its group as {handler} or {action}
//       with {drag: the dragged node's id}, both with the box's id (docs/weft-ir.md,
//       "Dragging").
//     opts.upload(file)  puts a File the person picked, dropped or pasted where the view
//       can have it (POST /files), resolving with its answer, {file, name, mime, size,
//       width, height}. Without it, a view takes no files.
//     opts.accent  the agent's colour, for @accent: "#rrggbb", "@mint" or "mint".
//     opts.files  where a person's file is drawn from, by its SHA, for a page that can't
//       fetch /files/ (the instance's pictures of a view): {sha: "data:image/png;base64,…"}.
//     A pointer, wheel or key handler (`ptr`, `keys`) comes to onPress as {handler} with
//     what it heard: a pointer's {x, y, id, kind, buttons, shift, alt, ctrl, meta}, a
//     wheel's {x, y, dx, dy, …}, a key's {key, code, shift, alt, ctrl, meta, repeat}, or
//     null when a hover leaves. Moves, hovers and wheels come at most once a frame.
//     A chart's pick or brush comes as {filter: "name.field"} (its own id for its own
//     brush), for the page's view.filter, or {handler}, with the x pressed ({x, series}
//     for a handler), the range brushed ({from, to}), or null to let go. A drawing's or a
//     picture's `on_zoom` comes as {handler} with the part on show, {x, y, w, h}.
//     A range being dragged keeps its drag through the view drawn again.
//     opts.drums  where loom's drums are (design/sounds/weft/): a folder's address, or
//       {kick: url, …}. Without it a view's drums are silent.
//     opts.sound  false: the view plays no sound, and nothing for its sounds is set up or
//       fetched (loom.rip).
//     opts.message  the message the view is in, which its `view.sound` frames name.
//     opts.reply  add Loom's surface to unframed interactive content in a reply,
//       never to a picture, export or standalone app.
//     opts.live  for a page where someone can act on a live view (docs/weft.md, "Live views"):
//       its line under the view, from `view.live`, as the apps draw it, its controls
//       calling opts.live.act(command, live) with "live.run", "live.renew", "live.pause",
//       "live.resume" or "live.stop". `view.live.updating` true says "updating…" (the
//       `live` frame). Without it, as in pictures and exports, a live view has no line.
//     opts.tiles  where a map's tiles are, as "https://…/{z}/{x}/{y}.mvt", fetched without
//       credentials. tiles.loom.rip's otherwise.
//   weft.frame(root, frame)  draws a view.frame over the view drawn in `root`: its whole
//     tree, or its changes (`ops`) to the tree at `base`. False when it was left, as one
//     older than what's drawn or changes to a tree it doesn't have.
//   weft.sound(frame)  a `view.sound` frame (protocol.md, "Views"): a sound played or stopped.
//   weft.invalid(root, errors)  a refused form's fields, from view.invalid: each one's
//     words drawn under it, with its `invalid:` variant, until it changes.
//   weft.lint(root)  what's wrong with the view drawn in `root`: [{kind, node, text}].
//   weft.copy(frame, files)  a view.copy (protocol.md, "Views") on the clipboard, where the
//     browser lets it: its words, or its picture, fetched from files(sha), an address
//     (/files/<sha> otherwise). Resolves with whether it went.
(() => {
  "use strict";
  const SVG = "http://www.w3.org/2000/svg";
  const THREAD = {
    light: { periwinkle: "#5763e0", mint: "#18a06a", apricot: "#e07a3d", pink: "#cf4f9d", sky: "#1f8fc7", gold: "#b8961a", lavender: "#7d5fd6", grey: "#6b7078", coral: "#d9534a", moss: "#6b8f23", teal: "#11998e", plum: "#9b4fb5" },
    dark: { periwinkle: "#9ea8ff", mint: "#74d6a6", apricot: "#f2a77a", pink: "#e893c9", sky: "#7cc8f0", gold: "#e8d27a", lavender: "#b49cff", grey: "#9aa0a6", coral: "#f29286", moss: "#b3d47a", teal: "#6fd4c8", plum: "#d39ae8" },
  };
  // loom's own tokens in each theme (design/tokens.toml), for a view drawn in a theme of
  // its own (`scheme`) whatever the page's.
  const TOKENS = {
    light: { bg: "#ffffff", side: "#f7f7f8", raised: "#f3f3f4", "raised-2": "#ececee", hover: "#f0f0f2", active: "#e8e8eb", line: "#ebebed", "line-strong": "#dcdce0", ink: "#111113", "ink-2": "#4a4a52", "ink-3": "#707079", button: "#111113", "button-ink": "#ffffff", bubble: "#f1f1f3", ok: "#1f8a55", bad: "#d4442f", warn: "#c2621f" },
    dark: { bg: "#0b0b0c", side: "#0f0f10", raised: "#161618", "raised-2": "#1c1c1f", hover: "#18181b", active: "#202024", line: "#222226", "line-strong": "#2e2e33", ink: "#ededee", "ink-2": "#b4b4ba", "ink-3": "#86868f", button: "#ededee", "button-ink": "#0b0b0c", bubble: "#1c1c1f", ok: "#6ccf9a", bad: "#ff7a6b", warn: "#f2a77a" },
  };
  const CHART = ["periwinkle", "mint", "apricot", "pink", "sky", "gold", "lavender", "coral"];
  // The most particles alive in a view, and how far past their box they may fly.
  const PARTICLES_MOST = 2000;
  const SPILL_MOST = 240;
  // Moves, hovers and wheels go at most this often, in ms: 60 a second.
  const FRAME_MS = 16;
  const ITEMS = { start: "flex-start", end: "flex-end", center: "center", stretch: "stretch", baseline: "baseline" };
  const SPREAD = { start: "flex-start", end: "flex-end", center: "center", between: "space-between", around: "space-around", evenly: "space-evenly", stretch: "stretch" };
  const STATES = { hover: ":hover", pressed: ":active", focus: ":focus-within", disabled: "[data-disabled]", selected: '[aria-selected="true"]', checked: "[data-checked]", open: "[data-open]", current: "[data-current]", invalid: "[data-invalid]" };
  const RANK = ["sm", "md", "lg", "dark", "light", "hover", "group-hover", "focus", "pressed", "disabled", "selected", "checked", "open", "current", "invalid"];
  const CHEVRON = { down: "M6 9l6 6 6-6", right: "M9 18l6-6-6-6" };
  let seq = 0;

  // ---- The page's own CSS, added once.

  function ensureCss() {
    if (document.getElementById("weft-css")) return;
    const vars = (t) => Object.entries(THREAD[t]).map(([k, v]) => `--weft-${k}:${v};`).join("");
    const css = `
:root{${vars("light")}}
@media (prefers-color-scheme: dark){:root:not([data-loom-theme="light"]){${vars("dark")}}}
:root[data-loom-theme="dark"]{${vars("dark")}}
.weft-view{--weft-accent:var(--weft-periwinkle);position:relative;font-family:var(--font,system-ui,sans-serif);font-size:14px;line-height:1.55;color:var(--ink);text-align:left;min-width:0;overflow-wrap:break-word;-webkit-user-select:text;user-select:text}
.weft-view [data-weft-control],.weft-view .weft-b{-webkit-user-select:none;user-select:none}
.weft-view input,.weft-view textarea{-webkit-user-select:text;user-select:text}
.weft-view,.weft-view *,.weft-view *::before,.weft-view *::after{box-sizing:border-box}
.weft-view ::placeholder{color:var(--ink-3);opacity:1}
.weft-b{font:inherit;color:inherit;background:none;border:0;border-radius:0;padding:0;margin:0;cursor:pointer;text-align:inherit;line-height:inherit}
.weft-view [tabindex]:focus-visible,.weft-b:focus-visible{outline:2px solid var(--weft-accent);outline-offset:2px}
.weft-field{font:inherit;color:inherit;background:transparent;border:0;padding:0;margin:0;outline:none;width:100%;min-width:0;height:100%;border-radius:0}
.weft-view [data-weft-lit]{box-shadow:inset 0 0 0 2px var(--weft-accent)!important;background-image:linear-gradient(color-mix(in srgb,var(--weft-accent) 9%,transparent),color-mix(in srgb,var(--weft-accent) 9%,transparent))!important}
.weft-view [data-weft-over]{outline:1.5px solid var(--weft-accent)!important;outline-offset:-1.5px;border-color:transparent!important;background-image:linear-gradient(color-mix(in srgb,var(--weft-accent) 9%,transparent),color-mix(in srgb,var(--weft-accent) 9%,transparent))!important}
.weft-view [data-weft-file]:not([data-disabled]){cursor:pointer}
.weft-view [data-weft-plain][data-invalid]{border-color:var(--bad)!important}
.weft-cell{display:flex;align-items:center;min-height:22px;cursor:text;border-radius:4px;outline-offset:2px}
.weft-cell:hover{background:var(--hover)}
.weft-tab:hover:not([aria-selected="true"]){color:var(--ink-2)!important}
.weft-seg:not([aria-checked="true"]):hover{color:var(--ink)!important}
.weft-md>:first-child{margin-top:0}.weft-md>:last-child{margin-bottom:0}
.weft-md p,.weft-md ul,.weft-md ol,.weft-md pre,.weft-md blockquote{margin:0 0 10px}
.weft-md h1,.weft-md h2,.weft-md h3,.weft-md h4,.weft-md h5,.weft-md h6{font-weight:600;line-height:1.3;margin:14px 0 6px;color:inherit}
.weft-md h1{font-size:19px}.weft-md h2{font-size:16px}.weft-md h3{font-size:14.5px}.weft-md h4,.weft-md h5,.weft-md h6{font-size:14px}
.weft-md ul,.weft-md ol{padding-left:20px}.weft-md li+li{margin-top:2px}
.weft-md code{font-family:var(--font-mono,monospace);font-size:.9em;background:var(--raised-2);border-radius:4px;padding:1px 4px}
.weft-md pre{font-family:var(--font-mono,monospace);font-size:12.5px;background:var(--raised);border:0;border-radius:8px;padding:10px 12px;overflow:auto;white-space:pre}
.weft-md pre code{background:none;padding:0;font-size:inherit}
.weft-md a{color:var(--weft-accent);text-decoration:underline}
.weft-md blockquote{border-left:2px solid var(--line-strong);padding-left:12px;color:var(--ink-2)}
.weft-md hr{border:0;border-top:1px solid var(--line);margin:12px 0}
.weft-tip{position:absolute;z-index:50;pointer-events:none;background:var(--raised);color:var(--ink);border:1px solid var(--line);border-radius:8px;padding:6px 10px;font-size:12px;line-height:18px;white-space:nowrap;box-shadow:0 4px 12px rgba(0,0,0,.08)}
@keyframes weft-spin{to{transform:rotate(360deg)}}
@keyframes weft-pulse{50%{opacity:.5}}
@keyframes weft-bounce{0%,100%{transform:translateY(-25%);animation-timing-function:cubic-bezier(.8,0,1,1)}50%{transform:none;animation-timing-function:cubic-bezier(0,0,.2,1)}}
@keyframes weft-ping{75%,100%{transform:scale(2);opacity:0}}
@keyframes weft-shimmer{0%,100%{opacity:1}50%{opacity:.55}}
.weft-card{border-radius:22px;background:color-mix(in srgb,var(--weft-accent) 6.5%,var(--bg))}
.weft-live{display:flex;flex-wrap:wrap;align-items:center;gap:var(--space-m,12px);min-height:22px;padding-top:var(--space-s,8px);font-size:var(--size-caption,12px);line-height:16px;color:var(--ink-3)}
.weft-live-words{position:relative;display:flex;align-items:center;gap:6px;flex:1 1 240px;min-width:0}
.weft-live-words svg{flex:none;overflow:visible}
.weft-live-dot{padding:0 5px}
.weft-live-acts{display:flex;align-items:center;gap:2px;flex-wrap:wrap;margin-left:auto}
.weft-live-b{padding:5px var(--space-s,8px);border-radius:var(--radius-row,10px);font-size:var(--size-caption,12px);font-weight:500;color:var(--ink-2)}
.weft-live-b:hover{background:var(--hover);color:var(--ink)}
@keyframes weft-spin-slow{to{transform:rotate(360deg)}}
@keyframes weft-pop{0%{transform:scale(.5);opacity:0}100%{transform:scale(1);opacity:1}}
@keyframes weft-float{0%,100%{transform:translateY(0)}50%{transform:translateY(-6px)}}
@keyframes weft-wiggle{0%,100%{transform:rotate(-3deg)}50%{transform:rotate(3deg)}}
@keyframes weft-shake{0%,100%{transform:translateX(0)}20%,60%{transform:translateX(-4px)}40%,80%{transform:translateX(4px)}}
@keyframes weft-twinkle{0%,100%{opacity:1;transform:scale(1)}50%{opacity:.35;transform:scale(.85)}}
@keyframes weft-draw{0%{--weft-draw:0}100%{--weft-draw:1}}
.weft-drawin path{stroke-dasharray:1 1;stroke-dashoffset:calc(1 - var(--weft-draw,1))}
.weft-view[data-weft-off] *{animation-play-state:paused!important}
.weft-menu{position:fixed;inset:auto;margin:0;width:230px;padding:4px;display:flex;flex-direction:column;background:var(--raised);color:var(--ink);border:1px solid var(--line-strong);border-radius:var(--radius-card,12px);box-shadow:0 10px 30px rgba(0,0,0,.12);font-family:var(--font,system-ui,sans-serif);font-size:var(--size-small,13px);line-height:18px;overflow:visible;z-index:60}
.weft-menu-sub{position:absolute}
.weft-menu-row{display:flex;align-items:center;gap:8px;padding:6px 12px;border-radius:var(--radius-row,6px);cursor:pointer;outline:none;white-space:nowrap}
.weft-menu-row:hover,.weft-menu-row:focus-visible{background:var(--hover)}
.weft-menu-row[aria-disabled]{opacity:.45;cursor:default;background:none}
.weft-menu-row[data-danger]{color:var(--bad)}
.weft-menu-icon{width:14px;height:14px;flex:none;color:var(--ink-2)}
.weft-menu-row[data-danger] .weft-menu-icon{color:var(--bad)}
.weft-menu-icon svg{display:block;width:14px;height:14px}
.weft-menu-words{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis}
.weft-menu-keys{color:var(--ink-3);font-size:var(--size-caption,12px)}
.weft-menu-end{width:14px;height:14px;flex:none;color:var(--ink-2)}
.weft-menu-end svg{display:block;width:14px;height:14px}
.weft-menu-line{margin:4px 0;height:1px;background:var(--line)}
.weft-menu-ask{padding:8px 12px 4px;color:var(--ink)}
.weft-menu-acts{display:flex;justify-content:flex-end;gap:4px;padding:8px}
.weft-menu-cancel,.weft-menu-yes{padding:4px 10px!important;border-radius:var(--radius-row,6px)!important;font-weight:500}
.weft-menu-cancel{color:var(--ink-2)}.weft-menu-cancel:hover{background:var(--hover)}
.weft-menu-yes{background:var(--button)!important;color:var(--button-ink)!important}
.weft-menu-bad{background:var(--bad)!important;color:#fff!important}
.weft-sheet{padding:0;border:1px solid var(--line);border-radius:var(--radius-card,12px);background:var(--bg);color:var(--ink);width:min(480px,calc(100vw - 32px));min-width:min(280px,calc(100vw - 32px));max-height:calc(100vh - 96px);overflow:hidden;box-shadow:0 20px 50px rgba(0,0,0,.18);font-family:var(--font,system-ui,sans-serif);font-size:14px;line-height:1.55}
.weft-sheet[open]{display:flex;flex-direction:column}
.weft-sheet::backdrop{background:color-mix(in srgb,var(--bg,#fff) 70%,transparent)}
.weft-sheet-head{display:flex;align-items:center;gap:8px;height:48px;flex:none;padding:0 8px 0 16px;border-bottom:1px solid var(--line)}
.weft-sheet-who{flex:1;min-width:0;font-size:var(--size-small,13px);font-weight:500;color:var(--ink-2);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.weft-sheet-x{width:32px;height:32px;display:flex;align-items:center;justify-content:center;border-radius:var(--radius-row,6px)!important;color:var(--ink-2)}
.weft-sheet-x:hover{background:var(--hover)}
.weft-sheet-body{display:flex;flex-direction:column;gap:12px;padding:16px 20px 20px;overflow:auto}
.weft-sheet-title{font-size:20px;line-height:26px;font-weight:600}
.weft-media:fullscreen{width:100vw!important;height:100vh!important;border-radius:0!important}
.weft-media:fullscreen>[data-weft-picture]{flex:1;aspect-ratio:auto!important}
`;
    const s = document.createElement("style");
    s.id = "weft-css";
    s.textContent = css;
    document.head.appendChild(s);
    // What keyframes ease that CSS can't on its own: a stroke drawn in, and a
    // gradient's angle, stops and colours, stop by stop.
    if (window.CSS && typeof CSS.registerProperty === "function") {
      const reg = (name, syntax, initialValue, inherits) => {
        try {
          CSS.registerProperty({ name, syntax, inherits, initialValue });
        } catch (e) {
          // Registered already, by another copy of this file.
        }
      };
      reg("--weft-draw", "<number>", "1", true);
      reg("--weft-ga", "<angle>", "180deg", false);
      for (let i = 0; i < GRADIENT_STOPS; i++) {
        reg(`--weft-gs${i}`, "<color>", "transparent", false);
        reg(`--weft-gp${i}`, "<percentage>", "0%", false);
      }
    }
  }

  // ---- Motion: easings, springs, and what changes, enters and leaves.

  // loom's own animations, as the apps have them (desktop/src/weft/mod.rs, `own_keys`).
  const OWN = { spin: 1, "spin-slow": 1, pulse: 1, bounce: 1, ping: 1, shimmer: 1, pop: 1, float: 1, wiggle: 1, shake: 1, twinkle: 1, draw: 1 };
  // The most stops a gradient eases stop by stop in keyframes.
  const GRADIENT_STOPS = 8;
  const CURVES = { linear: [0, 0, 1, 1], in: [0.42, 0, 1, 1], out: [0, 0, 0.58, 1], "in-out": [0.42, 0, 0.58, 1], spring: [0.34, 1.56, 0.64, 1], ease: [0.25, 0.1, 0.25, 1] };

  // A spring of stiffness `k` and damping `c` (mass 1) let go from 0 towards 1, at rest:
  // where it is `t` seconds on, how long it takes to settle (within a thousandth, 2 s at
  // most), and that path as CSS's `linear()`. The apps work it out alike.
  const springs = new Map();
  function spring(k, c) {
    const key = k + "," + c;
    if (springs.has(key)) return springs.get(key);
    const w = Math.sqrt(Math.max(+k || 0, 1e-6));
    const z = Math.max(+c || 0, 0) / (2 * w);
    const at = (t) => {
      if (z < 1) {
        const wd = w * Math.sqrt(1 - z * z);
        return 1 - Math.exp(-z * w * t) * (Math.cos(wd * t) + ((z * w) / wd) * Math.sin(wd * t));
      }
      if (z === 1) return 1 - Math.exp(-w * t) * (1 + w * t);
      const s = Math.sqrt(z * z - 1);
      const r1 = -w * (z - s);
      const r2 = -w * (z + s);
      return 1 - (r2 * Math.exp(r1 * t) - r1 * Math.exp(r2 * t)) / (r2 - r1);
    };
    let ms = 1;
    for (let t = 1; t <= 2000; t++) if (Math.abs(1 - at(t / 1000)) >= 0.001) ms = t + 1;
    ms = Math.min(ms, 2000);
    const pts = [];
    for (let i = 0; i <= 60; i++) pts.push(+at(((i / 60) * ms) / 1000).toFixed(4));
    pts[60] = 1;
    const out = { at: (p) => (p >= 1 ? 1 : at((p * ms) / 1000)), ms, css: `linear(${pts.join(", ")})` };
    springs.set(key, out);
    return out;
  }

  // CSS's cubic-bezier as a function of how far through, as the apps solve it.
  function bezier([x1, y1, x2, y2]) {
    const curve = (a, b, s) => {
      const r = 1 - s;
      return 3 * r * r * s * a + 3 * r * s * s * b + s * s * s;
    };
    return (t) => {
      if (t <= 0) return 0;
      if (t >= 1) return 1;
      let lo = 0, hi = 1, s = t;
      for (let i = 0; i < 30; i++) {
        const x = curve(x1, x2, s);
        if (Math.abs(x - t) < 1e-5) break;
        if (x < t) lo = s;
        else hi = s;
        s = (lo + hi) / 2;
      }
      return curve(y1, y2, s);
    };
  }

  // An easing (docs/weft-ir.md, "Style"): a name, `{"bezier": [x1, y1, x2, y2]}` or
  // `{"spring": [k, c]}`. `easeCss` is it as CSS, `easeFn` as a function, and `lasts`
  // how long it takes given `ms`, a spring taking its own time.
  function curveOf(e, or) {
    if (typeof e === "string" && CURVES[e]) return CURVES[e];
    if (e && Array.isArray(e.bezier) && e.bezier.length === 4 && e.bezier.every((x) => typeof x === "number")) return e.bezier;
    return CURVES[or] || CURVES.ease;
  }
  function springOf(e) {
    return e && Array.isArray(e.spring) && e.spring.length === 2 ? spring(e.spring[0], e.spring[1]) : null;
  }
  function easeCss(e, or) {
    const s = springOf(e);
    if (s) return s.css;
    return `cubic-bezier(${curveOf(e, or).join(", ")})`;
  }
  function easeFn(e, or) {
    const s = springOf(e);
    return s ? s.at : bezier(curveOf(e, or));
  }
  function lasts(e, ms) {
    const s = springOf(e);
    return s ? s.ms : ms;
  }

  // A transform with every part, so two ease part by part (a wheel turning five times
  // goes round five times) rather than as matrices. `extra` comes first: an entrance's or
  // an exit's move, or a `layout` move from where it was.
  function fullTransform(t, extra) {
    t = t && typeof t === "object" ? t : {};
    const n = (v, or) => (typeof v === "number" && isFinite(v) ? v : or);
    const l = (v) => (typeof v === "string" && /%$/.test(v) ? v : n(v, 0) + "px");
    const scale = Array.isArray(t.scale) ? t.scale : typeof t.scale === "number" ? [t.scale, t.scale] : [1, 1];
    const skew = Array.isArray(t.skew) ? t.skew : [0, 0];
    const e = extra || {};
    return `translate(${n(e.x, 0)}px, ${n(e.y, 0)}px) rotate(${n(e.rotate, 0)}deg) scale(${n(e.scale, 1)}) translate(${l(t.tx)}, ${l(t.ty)}) translateZ(${n(t.tz, 0)}px) rotateX(${n(t.rx, 0)}deg) rotateY(${n(t.ry, 0)}deg) rotate(${n(t.rotate, 0)}deg) scale(${n(scale[0], 1)}, ${n(scale[1], 1)}) skew(${n(skew[0], 0)}deg, ${n(skew[1], 0)}deg)`;
  }

  // A transform `k` of the way from `a` to `b`, part by part.
  function mixTf(a, b, k) {
    a = a || {};
    b = b || {};
    const n = (v, or) => (typeof v === "number" && isFinite(v) ? v : or);
    const pair = (v, or) => (Array.isArray(v) ? v : typeof v === "number" ? [v, v] : or);
    const m = (x, y) => x + (y - x) * k;
    const out = Object.assign({}, b);
    for (const f of ["rotate", "rx", "ry", "tz"]) out[f] = m(n(a[f], 0), n(b[f], 0));
    for (const f of ["tx", "ty"]) if (typeof a[f] !== "string" && typeof b[f] !== "string") out[f] = m(n(a[f], 0), n(b[f], 0));
    const sa = pair(a.scale, [1, 1]), sb = pair(b.scale, [1, 1]);
    out.scale = [m(sa[0], sb[0]), m(sa[1], sb[1])];
    const ka = pair(a.skew, [0, 0]), kb = pair(b.skew, [0, 0]);
    out.skew = [m(ka[0], kb[0]), m(ka[1], kb[1])];
    return out;
  }

  // What a node's transition was doing: its transform now, `at` ms in.
  function tfNow(run, at) {
    if (!run) return null;
    const p = (at - run.t0 - run.delay) / Math.max(1, run.ms);
    if (p >= 1) return run.to;
    return mixTf(run.from, run.to, p <= 0 ? 0 : run.ease(p));
  }

  // ---- Colours and lengths.

  function tokenVar(name) {
    const m = /^chart-(\d+)$/.exec(name);
    if (m) name = CHART[Math.min(8, Math.max(1, +m[1])) - 1];
    if (name === "accent") return "var(--weft-accent)";
    if (name in THREAD.light) return `var(--weft-${name})`;
    return `var(--${name.replace(/[^a-z0-9-]/gi, "")})`;
  }

  function color(c) {
    if (typeof c !== "string") return null;
    if (c === "current" || c === "currentColor") return "currentColor";
    if (c === "transparent") return "transparent";
    if (c[0] === "@") {
      const [name, a] = c.slice(1).split("/");
      const v = tokenVar(name);
      if (a === undefined) return v;
      const p = Math.max(0, Math.min(1, parseFloat(a) || 0)) * 100;
      return `color-mix(in srgb, ${v} ${+p.toFixed(2)}%, transparent)`;
    }
    if (/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(c)) return c;
    if (/^[a-z]+$/i.test(c) || /^(rgb|hsl)a?\([^;{}]*\)$/i.test(c)) return c;
    return null;
  }

  function stopsCss(stops) {
    return (Array.isArray(stops) ? stops : []).map((s) => `${color(s[1]) || "transparent"} ${+(s[0] * 100).toFixed(2)}%`).join(", ");
  }

  function paint(p) {
    if (typeof p === "string") return color(p);
    if (!p || typeof p !== "object") return null;
    if (typeof p.linear === "number") return `linear-gradient(${p.linear}deg, ${stopsCss(p.stops)})`;
    if (Array.isArray(p.radial)) return `radial-gradient(circle at ${p.radial[0] * 100}% ${p.radial[1] * 100}%, ${stopsCss(p.stops)})`;
    if (Array.isArray(p.conic) && p.conic.length === 3) return `conic-gradient(from ${p.conic[2]}deg at ${p.conic[0] * 100}% ${p.conic[1] * 100}%, ${stopsCss(p.stops)})`;
    return null;
  }

  function len(v) {
    if (typeof v === "number" && isFinite(v)) return v + "px";
    if (v === "fit") return "fit-content";
    if (v === "full") return "100%";
    if (v === "auto") return "auto";
    if (typeof v === "string" && /^-?\d+(\.\d+)?%$/.test(v)) return v;
    return null;
  }

  function px4(a) {
    return Array.isArray(a) && a.length === 4 ? a.map((x) => (typeof x === "number" ? x : 0) + "px").join(" ") : null;
  }

  function track(t) {
    if (typeof t === "number") return t + "px";
    if (typeof t === "string") {
      if (/^\d+(\.\d+)?fr$/.test(t)) return `minmax(0, ${t})`;
      return { auto: "auto", min: "min-content", max: "max-content" }[t] || "auto";
    }
    if (t && Array.isArray(t.minmax)) return `minmax(${track1(t.minmax[0])}, ${track1(t.minmax[1])})`;
    return "auto";
  }
  function track1(t) {
    return typeof t === "string" && /fr$/.test(t) ? t : track(t);
  }

  function place(p) {
    if (!Array.isArray(p)) return null;
    const [start, span] = p;
    if (span < 0) return `${start > 0 ? start : 1} / -1`;
    const end = `span ${Math.max(1, span || 1)}`;
    return `${start > 0 ? start : "auto"} / ${end}`;
  }

  function transform(t) {
    if (!t || typeof t !== "object") return null;
    const out = [];
    if (t.tx || t.ty) out.push(`translate(${t.tx || 0}px, ${t.ty || 0}px)`);
    // In 3D as the desktop has them: toward the eye, about x, then y, then in the plane.
    if (t.tz) out.push(`translateZ(${t.tz}px)`);
    if (t.rx) out.push(`rotateX(${t.rx}deg)`);
    if (t.ry) out.push(`rotateY(${t.ry}deg)`);
    if (t.rotate) out.push(`rotate(${t.rotate}deg)`);
    if (Array.isArray(t.scale)) out.push(`scale(${t.scale[0]}, ${t.scale[1]})`);
    else if (typeof t.scale === "number") out.push(`scale(${t.scale})`);
    if (Array.isArray(t.skew)) out.push(`skew(${t.skew[0]}deg, ${t.skew[1]}deg)`);
    return out.length ? out.join(" ") : "none";
  }

  // A style (docs/weft-ir.md, "Style") as CSS declarations, but for `display` and
  // `clamp`, which each kind of node sets for itself.
  function decls(s, cx) {
    const d = [];
    const put = (k, v) => {
      if (v !== null && v !== undefined && v !== "") d.push([k, String(v)]);
    };
    if (!s || typeof s !== "object") return d;
    if (s.dir) put("flex-direction", { row: "row", col: "column", "row-rev": "row-reverse", "col-rev": "column-reverse" }[s.dir]);
    if (s.wrap !== undefined) put("flex-wrap", s.wrap ? "wrap" : "nowrap");
    if (Array.isArray(s.gap)) {
      put("row-gap", s.gap[0] + "px");
      put("column-gap", s.gap[1] + "px");
    }
    if (s.align) put("align-items", ITEMS[s.align]);
    if (s.justify) put("justify-content", SPREAD[s.justify]);
    if (s.self) put("align-self", ITEMS[s.self]);
    if (s.content) put("align-content", SPREAD[s.content]);
    if (typeof s.grow === "number") put("flex-grow", s.grow);
    if (typeof s.shrink === "number") put("flex-shrink", s.shrink);
    if (s.basis !== undefined) put("flex-basis", len(s.basis));
    if (Array.isArray(s.cols)) put("grid-template-columns", s.cols.map(track).join(" "));
    if (Array.isArray(s.rows)) put("grid-template-rows", s.rows.map(track).join(" "));
    if (s.flow) put("grid-auto-flow", { row: "row", col: "column", "row-dense": "row dense", "col-dense": "column dense" }[s.flow]);
    if (s.col) put("grid-column", place(s.col));
    if (s.row) put("grid-row", place(s.row));
    if (s.pos) put("position", s.pos === "abs" ? "absolute" : "relative");
    if (Array.isArray(s.inset)) ["top", "right", "bottom", "left"].forEach((k, i) => s.inset[i] !== null && put(k, len(s.inset[i])));
    if (typeof s.z === "number") put("z-index", Math.round(s.z));
    for (const [k, p] of [["w", "width"], ["h", "height"], ["minw", "min-width"], ["minh", "min-height"], ["maxw", "max-width"], ["maxh", "max-height"]]) {
      if (s[k] !== undefined) put(p, len(s[k]));
    }
    if (typeof s.aspect === "number" && s.aspect > 0) put("aspect-ratio", s.aspect);
    if (s.p) put("padding", px4(s.p));
    if (Array.isArray(s.m) && s.m.length === 4) put("margin", s.m.map((x) => (typeof x === "number" ? x + "px" : "auto")).join(" "));
    if (s.overflow === "hidden") put("overflow", "hidden");
    else if (s.overflow === "scroll") put("overflow", "auto");
    else if (s.overflow === "scroll-x") (put("overflow-x", "auto"), put("overflow-y", "hidden"));
    else if (s.overflow === "scroll-y") (put("overflow-y", "auto"), put("overflow-x", "hidden"));
    if (s.bg !== undefined) put("background", paint(s.bg));
    if (s.fg !== undefined) put("color", color(s.fg));
    if (Array.isArray(s.bw)) {
      put("border-width", px4(s.bw));
      put("border-style", s.bs || "solid");
    } else if (s.bs) put("border-style", s.bs);
    if (s.bc !== undefined) put("border-color", color(s.bc));
    if (s.r) put("border-radius", px4(s.r));
    if (s.ring && typeof s.ring === "object") {
      put("outline", `${s.ring.w || 1}px solid ${color(s.ring.color) || "currentColor"}`);
      put("outline-offset", (s.ring.offset || 0) + "px");
    }
    if (Array.isArray(s.shadow)) put("box-shadow", s.shadow.map((h) => `${h.x || 0}px ${h.y || 0}px ${h.blur || 0}px ${h.spread || 0}px ${color(h.color) || "transparent"}`).join(", ") || "none");
    if (typeof s.opacity === "number") put("opacity", s.opacity);
    const filters = [];
    if (typeof s.blur === "number") filters.push(`blur(${s.blur}px)`);
    if (typeof s.hue === "number") filters.push(`hue-rotate(${s.hue}deg)`);
    if (s.filter && typeof s.filter === "object") {
      if (typeof s.filter.grayscale === "number") filters.push(`grayscale(${s.filter.grayscale})`);
      if (typeof s.filter.brightness === "number") filters.push(`brightness(${s.filter.brightness})`);
      if (typeof s.filter.invert === "number") filters.push(`invert(${s.filter.invert})`);
    }
    if (filters.length) put("filter", filters.join(" "));
    if (typeof s.bblur === "number") put("backdrop-filter", `blur(${s.bblur}px)`);
    if (s.tf) {
      put("transform", transform(s.tf));
      if (Array.isArray(s.tf.origin)) put("transform-origin", `${s.tf.origin[0] * 100}% ${s.tf.origin[1] * 100}%`);
      // A box's perspective is its children's, as CSS's.
      if (typeof s.tf.persp === "number" && s.tf.persp > 0) put("perspective", s.tf.persp + "px");
      if (s.tf.backface === false) put("backface-visibility", "hidden");
    }
    if (s.tr && typeof s.tr === "object") {
      const props = { colors: "color, background-color, border-color, outline-color, fill, stroke, box-shadow", opacity: "opacity", transform: "transform", size: "width, height" };
      const list = (Array.isArray(s.tr.props) ? s.tr.props : ["colors"]).map((p) => props[p]).filter(Boolean).join(", ");
      if (list) {
        put("transition-property", list);
        put("transition-duration", lasts(s.tr.ease, typeof s.tr.ms === "number" ? s.tr.ms : 150) + "ms");
        put("transition-timing-function", easeCss(s.tr.ease, "ease"));
        put("transition-delay", (s.tr.delay || 0) + "ms");
      }
    }
    // With less motion, keyframes don't play: the node is as its style says.
    if (s.anim && typeof s.anim === "object" && s.anim.name && !(cx && cx.still)) {
      const own = cx && cx.view && cx.view.keyframes && Object.prototype.hasOwnProperty.call(cx.view.keyframes, s.anim.name);
      if (own || OWN[s.anim.name]) {
        const name = own ? `weft-${cx.uid}-${clean(s.anim.name)}` : `weft-${clean(s.anim.name)}`;
        const iter = s.anim.iter === "inf" ? "infinite" : typeof s.anim.iter === "number" ? s.anim.iter : 1;
        put("animation", `${name} ${lasts(s.anim.ease, s.anim.ms || 1000)}ms ${easeCss(s.anim.ease, "ease")} ${s.anim.delay || 0}ms ${iter} ${s.anim.dir || "normal"} backwards`);
        // Keyframes that ease a gradient stop by stop paint it from what they set.
        const g = own && cx.gradients ? cx.gradients[s.anim.name] : null;
        if (g) put("background-image", g);
      }
    }
    if (typeof s.size === "number") put("font-size", s.size + "px");
    if (typeof s.weight === "number") put("font-weight", s.weight);
    if (s.font) put("font-family", s.font === "mono" ? "var(--font-mono, monospace)" : "var(--font, system-ui, sans-serif)");
    if (s.italic !== undefined) put("font-style", s.italic ? "italic" : "normal");
    if (typeof s.lhpx === "number") put("line-height", s.lhpx + "px");
    else if (typeof s.lh === "number") put("line-height", s.lh);
    if (typeof s.track === "number") put("letter-spacing", s.track + "em");
    if (s.talign) put("text-align", s.talign);
    if (s.case) put("text-transform", { upper: "uppercase", lower: "lowercase", cap: "capitalize" }[s.case]);
    if (s.deco) put("text-decoration-line", { underline: "underline", strike: "line-through", none: "none" }[s.deco]);
    if (s.num === "tabular") put("font-variant-numeric", "tabular-nums");
    if (s.ws) put("white-space", s.ws);
    if (s.wbreak === "words") put("overflow-wrap", "anywhere");
    else if (s.wbreak === "all") put("word-break", "break-all");
    if (s.select === false) put("user-select", "none");
    if (s.display === "none") put("display", "none");
    return d;
  }

  function clean(name) {
    return String(name).replace(/[^a-z0-9_-]/gi, "_");
  }

  function apply(el, list) {
    for (const [k, v] of list) el.style.setProperty(k, v);
  }

  // A node's style as it holds now (its own, with the variants for the theme and the
  // view's width over it), and the variants that wait on the pointer or a state.
  function resolve(n, cx) {
    const base = Object.assign({}, n.s && typeof n.s === "object" ? n.s : {});
    const states = [];
    if (n.v && typeof n.v === "object") {
      const rank = (parts) => Math.min(...parts.map((p) => (RANK.indexOf(p) + 1) || 99));
      const keys = Object.keys(n.v)
        .map((k) => ({ k, parts: k.split("+") }))
        .sort((a, b) => a.parts.length - b.parts.length || rank(a.parts) - rank(b.parts));
      for (const { k, parts } of keys) {
        let holds = true;
        const st = [];
        for (const p of parts) {
          if (p === "dark") holds = holds && cx.dark;
          else if (p === "light") holds = holds && !cx.dark;
          else if (p === "sm") holds = holds && cx.width >= 420;
          else if (p === "md") holds = holds && cx.width >= 600;
          else if (p === "lg") holds = holds && cx.width >= 800;
          else if (p in STATES || p === "group-hover") st.push(p);
          else holds = false;
        }
        if (!holds) continue;
        if (!st.length) {
          const tf = tfOver(base.tf, n.v[k].tf);
          Object.assign(base, n.v[k]);
          if (tf) base.tf = tf;
        } else states.push([st, n.v[k]]);
      }
    }
    // A state's transform is over the box's own, and a press's over its hover's too (every
    // hover that holds, `dark+hover` in the dark too, in order), as the desktop and the
    // iPhone put them.
    const hovers = states.filter(([st]) => st.length === 1 && st[0] === "hover");
    const over = states.map(([st, s]) => {
      if (!s || !s.tf) return [st, s];
      let own = base.tf;
      if (st.includes("pressed")) for (const [, h] of hovers) if (h !== s) own = tfOver(own, h.tf);
      return [st, Object.assign({}, s, { tf: tfOver(own, s.tf) })];
    });
    return { base, states: over };
  }

  // A transform with the parts `over` gives over `own`'s, as Tailwind keeps a box's
  // rotate, scale and translate apart: `rotate-12 hover:scale-110` keeps the turn.
  function tfOver(own, over) {
    if (!over || typeof over !== "object") return own;
    if (!own || typeof own !== "object") return over;
    return Object.assign({}, own, over);
  }

  function stateRules(n, states, cx) {
    for (const [st, style] of states) {
      const list = decls(style, cx);
      if (style.display && style.display !== "none") list.push(["display", style.display === "block" ? "flex" : style.display]);
      if (!list.length) continue;
      const own = st.filter((p) => p !== "group-hover").map((p) => STATES[p]).join("");
      const group = st.includes("group-hover") ? "[data-weft-group]:hover " : "";
      const sel = `[data-weft-view="${cx.uid}"] ${group}[data-weft="${cssId(n.id)}"]${own}`;
      cx.rules.push(`${sel}{${list.map(([k, v]) => `${k}:${v} !important`).join(";")}}`);
    }
  }

  function cssId(id) {
    return String(id).replace(/["\\]/g, "");
  }

  // ---- Building the tree.

  function div(cls) {
    const e = document.createElement("div");
    if (cls) e.className = cls;
    return e;
  }

  function svgEl(tag, attrs) {
    const e = document.createElementNS(SVG, tag);
    if (attrs) for (const k in attrs) if (attrs[k] !== null && attrs[k] !== undefined) e.setAttribute(k, attrs[k]);
    return e;
  }

  function node(n, cx) {
    if (!n || typeof n !== "object") return div();
    const { base, states } = resolve(n, cx);
    const make = KINDS[n.t] || other;
    const el = make(n, base, cx);
    el.setAttribute("data-weft", String(n.id || ""));
    el.setAttribute("data-weft-kind", KINDS[n.t] ? n.t : "other");
    if (base.display === "none") el.style.display = "none";
    if (base.group) el.setAttribute("data-weft-group", "");
    if (typeof n.label === "string") el.setAttribute("aria-label", n.label);
    if (n.heading >= 1 && n.heading <= 6 && !el.hasAttribute("role")) {
      el.setAttribute("role", "heading");
      el.setAttribute("aria-level", String(n.heading));
    }
    if ((n.t === "input" || n.t === "select" || n.t === "toggle") && errorOf(n, cx)) {
      el.setAttribute("data-invalid", "");
      el.setAttribute("aria-invalid", "true");
    }
    stateRules(n, states, cx);
    // Words a press on is the control's aren't words to select, as a button's aren't
    // (docs/weft-spec.md, "Selecting and copying").
    if (presses(n)) el.setAttribute("data-weft-control", "");
    if ((n.press && typeof n.press === "object") || (n.fx && typeof n.fx.burst === "string")) pressable(el, n, cx);
    if (n.ptr && typeof n.ptr === "object") pointable(el, n, cx);
    if (n.drop && typeof n.drop === "object") {
      if (typeof n.drop.group === "string") groupDrop(el, n);
      else dropBox(el, n, cx);
    }
    if (n.sort && typeof n.sort === "object" && n.disabled !== true) sortable(el, n, cx);
    if (n.drag && typeof n.drag === "object" && typeof n.drag.group === "string" && n.disabled !== true) draggable(el, n, cx);
    if (n.menu && typeof n.menu === "object") menuOn(el, n, cx);
    if (Array.isArray(n.step) && n.t !== "input") el.setAttribute("data-weft-step", JSON.stringify(n.step));
    if (n.fx && typeof n.fx.sound === "string" && typeof cx.view.id === "string") {
      const name = n.fx.sound;
      el.style.cursor = "pointer";
      el.addEventListener("click", () => {
        const d = deckOf(deckKey(cx.opts.message, cx.view.id));
        pressed(d);
        if (mayPlay(d)) voice(d, name, AUDIO.ctx.currentTime, 1, 0);
      });
    }
    if (n.keys && typeof n.keys === "object") {
      el.setAttribute("data-weft-keys", "");
      cx.state.keyed[n.id] = n.keys;
    }
    if (typeof n.tip === "string" && n.tip) tipOn(el, n.tip, cx);
    cx.present.add(String(n.id));
    // An entrance, once each time the node comes into the tree: from its look to its own,
    // after its delay. With less motion, only its fade.
    if (base.enter && typeof base.enter === "object" && !cx.state.entered.has(n.id)) {
      cx.state.entered.add(n.id);
      const e = base.enter;
      const fade = typeof e.fade === "number" ? e.fade : 1;
      const own = base.opacity === undefined ? 1 : +base.opacity;
      const timing = { duration: lasts(e.ease, typeof e.ms === "number" ? e.ms : 200), easing: easeCss(e.ease, "out"), delay: (e.delay || 0) + (cx.ranks.get(n.id) || 0), fill: "backwards" };
      cx.after.push(() => {
        if (!el.animate) return;
        if (cx.still) {
          if (fade < 1) el.animate([{ opacity: fade * own }, { opacity: own }], timing);
          return;
        }
        const ownFilter = el.style.filter || "";
        el.animate(
          [
            { opacity: fade * own, transform: fullTransform(base.tf, { x: e.x, y: e.y, rotate: e.rotate, scale: e.scale }), filter: `${ownFilter} blur(${e.blur || 0}px)`.trim() },
            { opacity: own, transform: fullTransform(base.tf), filter: `${ownFilter} blur(0px)`.trim() },
          ],
          timing,
        );
      });
    }
    // What its changes ease, and how it leaves, for the next drawing (`carry`).
    if ((base.tr && typeof base.tr === "object") || (base.exit && typeof base.exit === "object")) el.__weft = { tr: base.tr, exit: base.exit, tf: base.tf || null, opacity: base.opacity };
    if (base.anim && !cx.still && animates(cx.view, base.anim.name, "draw")) {
      el.classList.add("weft-drawin");
      cx.after.push(() => el.querySelectorAll("path").forEach((p) => p.setAttribute("pathLength", "1")));
    }
    return el;
  }

  // Whether a press on `n` does something, or a drag from it lifts it: a button, a box
  // with an action, a sound or particles, pointer handlers, a menu it opens, files it
  // picks, a cell it changes, something that drags, or a switch. A field selects its own
  // words as a browser has it, which the CSS keeps so. A sortable's children lift too
  // (`sortable`).
  function presses(n) {
    const obj = (v) => !!v && typeof v === "object";
    return obj(n.press) || obj(n.fx) || obj(n.ptr) || obj(n.drop) || obj(n.edit) || obj(n.drag) || (obj(n.menu) && n.menu.on !== "context") || n.t === "toggle";
  }

  // What a copy of a selection in a view puts on the clipboard: the words alone, as
  // plain text, with no markup, no spaces left at the ends of its lines and no empty
  // lines before or after it (docs/weft-spec.md, "Selecting and copying").
  function plainWords(s) {
    const lines = String(s).replace(/\u00a0/g, " ").replace(/\r\n?/g, "\n").split("\n").map((l) => l.replace(/[ \t]+$/, ""));
    const out = [];
    for (const l of lines) if (l || (out.length && out[out.length - 1])) out.push(l);
    while (out.length && !out[out.length - 1]) out.pop();
    return out.join("\n");
  }

  // A copy of words selected in a view: plain text only, never the page's markup, so it
  // pastes as words wherever it goes. A copy from a field, or of a selection that isn't
  // all in one view, is the browser's.
  function copyPlain(e) {
    const sel = document.getSelection ? document.getSelection() : null;
    if (!sel || sel.isCollapsed || !sel.rangeCount || !e.clipboardData) return;
    const at = e.target && e.target.nodeType === 1 ? e.target : null;
    if (at && (at.closest("input,textarea,select,[contenteditable]") || at.isContentEditable)) return;
    const common = sel.getRangeAt(0).commonAncestorContainer;
    const host = common && (common.nodeType === 1 ? common : common.parentElement);
    if (!host || !host.closest(".weft-view")) return;
    e.clipboardData.clearData();
    e.clipboardData.setData("text/plain", plainWords(sel.toString()));
    e.preventDefault();
  }

  // Whether the keyframes `name` (the view's, or loom's own) animate `prop`.
  function animates(view, name, prop) {
    if (name === "draw") return prop === "draw";
    const frames = view && view.keyframes && view.keyframes[name];
    return Array.isArray(frames) && frames.some((f) => Array.isArray(f) && f[1] && typeof f[1] === "object" && prop in f[1]);
  }

  function kids(n) {
    return Array.isArray(n.c) ? n.c : [];
  }

  // How long each node that enters now waits after its siblings that enter with it
  // (`stagger`), in ms, by id: those that entered already don't count.
  function staggered(n, entered, out) {
    out = out || new Map();
    if (!n || typeof n !== "object") return out;
    let rank = 0;
    for (const k of kids(n)) {
      const e = k && k.s && k.s.enter;
      if (e && typeof e === "object" && e.stagger > 0 && !entered.has(k.id)) {
        out.set(k.id, rank * e.stagger);
        rank++;
      }
      staggered(k, entered, out);
    }
    if (Array.isArray(n.rows)) for (const r of n.rows) for (const c of (r && r.cells) || []) for (const k of (c && c.c) || []) staggered(k, entered, out);
    return out;
  }

  function box(n, s, cx) {
    const el = div();
    el.style.display = s.display === "grid" ? "grid" : "flex";
    if (s.display !== "grid" && !s.dir) el.style.flexDirection = "column";
    apply(el, decls(s, cx));
    if (typeof n.role === "string" && /^(list|listitem|form|group)$/.test(n.role)) el.setAttribute("role", n.role);
    let inner = cx;
    if (n.form && typeof n.form === "object") {
      const fields = [];
      fieldsOf(n, fields);
      inner = Object.assign({}, cx, { form: { press: n.form, fields, node: n.id } });
    }
    for (const k of kids(n)) {
      el.appendChild(node(k, inner));
      const line = errorLine(k, inner);
      if (line) el.appendChild(line);
    }
    return el;
  }

  function fieldsOf(n, out) {
    const list = kids(n).slice();
    if (n.t === "table" && Array.isArray(n.rows)) for (const r of n.rows) for (const c of (r && r.cells) || []) list.push(...((c && c.c) || []));
    for (const k of list) {
      if (!k || typeof k !== "object") continue;
      if ((k.t === "input" || k.t === "select" || k.t === "toggle") && typeof k.name === "string" && k.name) {
        // A check list's value is a list, a radio's null until one's picked, a date
        // range's {from, to}, and a file field's its files.
        const kept = (k.t === "select" && (k.style === "checks" || k.style === "radio")) || (k.t === "input" && k.range === true);
        out.push({ id: k.id, name: k.name, start: k.t === "toggle" ? k.value === true : k.kind === "checkbox" ? k.value === true || k.value === "true" : k.kind === "file" ? (Array.isArray(k.value) ? k.value : []) : kept ? (k.value === undefined ? null : k.value) : k.value === undefined || k.value === null ? "" : String(k.value) });
      }
      fieldsOf(k, out);
    }
  }

  function runs(list, into) {
    for (const r of Array.isArray(list) ? list : []) {
      if (!r || typeof r.text !== "string") continue;
      const href = typeof r.href === "string" && /^https?:\/\//i.test(r.href) ? r.href : null;
      const plain = !href && !r.b && !r.i && !r.u && !r.strike && !r.code && !r.kbd && !r.mark && !r.sub && !r.sup && !r.fg && !r.bg && !r.size && !r.font;
      let el = into;
      if (!plain) {
        el = document.createElement(href ? "a" : "span");
        if (href) {
          el.href = href;
          el.target = "_blank";
          el.rel = "noopener noreferrer";
          el.style.color = "var(--weft-accent)";
          el.style.textDecoration = "underline";
        }
        const st = el.style;
        if (r.b) st.fontWeight = r.b === true ? "700" : String(r.b);
        if (r.i) st.fontStyle = "italic";
        const lines = [r.u && "underline", r.strike && "line-through"].filter(Boolean);
        if (lines.length) st.textDecorationLine = lines.join(" ");
        if (r.code || r.kbd) {
          st.fontFamily = "var(--font-mono, monospace)";
          st.fontSize = "0.9em";
          st.padding = "1px 4px";
          st.borderRadius = "4px";
          st.background = "var(--raised-2)";
          if (r.kbd) st.border = "1px solid var(--line-strong)";
        }
        if (r.mark) st.background = "color-mix(in srgb, var(--warn) 25%, transparent)";
        if (r.sub || r.sup) {
          st.verticalAlign = r.sub ? "sub" : "super";
          st.fontSize = "0.75em";
        }
        if (r.fg) st.color = color(r.fg) || "";
        if (r.bg) st.background = color(r.bg) || "";
        if (typeof r.size === "number") st.fontSize = r.size + "px";
        if (r.font === "mono") st.fontFamily = "var(--font-mono, monospace)";
        into.appendChild(el);
      }
      r.text.split("\n").forEach((part, i) => {
        if (i) el.appendChild(document.createElement("br"));
        if (part) el.appendChild(document.createTextNode(part));
      });
    }
  }

  function text(n, s, cx) {
    const el = div();
    const display = s.display === "flex" || s.display === "grid" ? s.display : "block";
    el.style.display = display;
    apply(el, decls(s, cx));
    let into = el;
    if (display !== "block") {
      into = document.createElement("span");
      into.style.minWidth = "0";
      el.appendChild(into);
    }
    runs(n.runs, into);
    if (typeof s.clamp === "number" && s.clamp > 0) {
      into.setAttribute("data-weft-clamp", "");
      if (into !== el) into.style.display = "block";
      if (s.clamp === 1) {
        into.style.overflow = "hidden";
        into.style.textOverflow = "ellipsis";
        into.style.whiteSpace = "nowrap";
      } else {
        into.style.display = "-webkit-box";
        into.style.webkitBoxOrient = "vertical";
        into.style.webkitLineClamp = String(s.clamp);
        into.style.overflow = "hidden";
      }
    }
    return el;
  }

  // Where the person's file `file` is drawn from: the page's own copy of it, where
  // opts.files has one, else /files/.
  function fileSrc(file, cx) {
    const sha = file.replace(/[^0-9a-f]/gi, "");
    const given = cx && cx.opts && cx.opts.files ? cx.opts.files[sha] : undefined;
    return typeof given === "string" ? given : "/files/" + sha;
  }

  function img(n, s, cx) {
    const el = div();
    el.style.display = "block";
    el.style.overflow = "hidden";
    const src = !n.missing && typeof n.file === "string" && /^[0-9a-f]{16,}$/i.test(n.file) ? fileSrc(n.file, cx) : typeof n.url === "string" && /^https?:\/\//i.test(n.url) ? n.url : null;
    // A picture that didn't load says which source and why (`missing`, from the
    // instance's page), which the lint tells the agent.
    const given = typeof n.file === "string" && n.file ? "loom:file/" + n.file : typeof n.url === "string" ? n.url : "";
    const missed = (why) => {
      el.setAttribute("data-weft-missing", (n.missing && typeof n.missing.why === "string" && n.missing.why) || why);
      el.setAttribute("data-weft-src", (n.missing && typeof n.missing.src === "string" && n.missing.src) || given);
    };
    // Not here, or it couldn't be had: a quiet picture on the grey, two fifths of the
    // box's shorter side (12 to 24 px; none in a box under 20), with its alt under
    // it where there's room, as the desktop and the iPhone draw it.
    const placeholder = (why) => {
      missed(typeof why === "string" ? why : "the browser couldn't draw it");
      el.replaceChildren();
      el.style.display = "flex";
      el.style.flexDirection = "column";
      el.style.gap = "6px";
      el.style.alignItems = "center";
      el.style.justifyContent = "center";
      el.style.background = "var(--raised-2)";
      el.style.color = "var(--ink-3)";
      el.style.fontSize = "12px";
      if (!s.h && !(n.iw && n.ih)) el.style.height = "120px";
      const w = typeof s.w === "number" ? s.w : null;
      const h = typeof s.h === "number" ? s.h : s.h === undefined ? 120 : null;
      const side = w !== null && h !== null ? Math.min(w, h) : w !== null ? w : h !== null ? h : 120;
      if (side >= 20) {
        const size = Math.min(24, Math.max(12, side * 0.4));
        const svg = document.createElementNS(SVG, "svg");
        svg.setAttribute("viewBox", "0 0 24 24");
        svg.setAttribute("width", String(size));
        svg.setAttribute("height", String(size));
        svg.setAttribute("fill", "none");
        svg.setAttribute("stroke", "currentColor");
        svg.setAttribute("stroke-width", "2");
        svg.setAttribute("stroke-linecap", "round");
        svg.setAttribute("stroke-linejoin", "round");
        svg.style.flex = "none";
        // Lucide's image.
        for (const [tag, attrs] of [["rect", { x: 3, y: 3, width: 18, height: 18, rx: 2 }], ["circle", { cx: 9, cy: 9, r: 2 }], ["path", { d: "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" }]]) {
          const part = document.createElementNS(SVG, tag);
          for (const [k, v] of Object.entries(attrs)) part.setAttribute(k, String(v));
          svg.appendChild(part);
        }
        el.appendChild(svg);
      }
      if (n.alt && (h === null || h >= 64) && (w === null || w >= 64)) {
        const words = document.createElement("span");
        words.textContent = n.alt;
        el.appendChild(words);
      }
    };
    if (s.w === undefined && s.h === undefined) {
      if (n.iw > 0 && n.ih > 0) {
        el.style.width = n.iw + "px";
        el.style.maxWidth = "100%";
        el.style.aspectRatio = `${n.iw} / ${n.ih}`;
      } else {
        el.style.width = "100%";
        el.style.height = src ? "160px" : "120px";
      }
    }
    apply(el, decls(s, cx));
    if (!src) {
      placeholder(given ? "it hasn't come in" : "it has no source");
      return el;
    }
    const i = document.createElement("img");
    i.src = src;
    i.alt = typeof n.alt === "string" ? n.alt : "";
    i.style.cssText = `display:block;width:100%;height:100%;max-width:none;object-fit:${{ cover: "cover", contain: "contain", fill: "fill" }[n.fit] || "fill"}`;
    i.addEventListener("error", placeholder, { once: true });
    el.appendChild(i);
    if (i.alt) el.setAttribute("role", "img");
    // Zoomed, drawn bigger and moved in its box, the part on show in it.
    if (Array.isArray(n.zoom)) {
      el.style.overflow = "hidden";
      i.style.transformOrigin = "0 0";
      zoomable(el, n, cx, null, false, (z) => {
        i.style.transform = `translate(${-z.x * z.s * 100}%, ${-z.y * z.s * 100}%) scale(${z.s})`;
      });
    }
    return el;
  }

  // ---- Zoom (docs/weft-ir.md, "Zoom"): a drawing or a picture zoomed and panned here
  // alone, as desktop/src/weft/zoom.rs works it out.

  // A zoom kept in the whole: zoomed in, the part on show stays inside it; zoomed out,
  // the whole sits in the middle.
  function zoomKept(z) {
    const s = Math.min(Math.max(z.s, z.min), z.max);
    const side = 1 / s;
    const keep = (v) => (side <= 1 ? Math.min(Math.max(v, 0), 1 - side) : (1 - side) / 2);
    return { ...z, s, x: keep(z.x), y: keep(z.y) };
  }

  // Zoomed by `by` about `at`, fractions of its box, which stays where it is.
  function zoomAbout(z, at, by) {
    if (!isFinite(by) || by <= 0) return z;
    const s = Math.min(Math.max(z.s * by, z.min), z.max);
    const px = z.x + at[0] / z.s, py = z.y + at[1] / z.s;
    return zoomKept({ ...z, s, x: px - at[0] / s, y: py - at[1] / s });
  }

  const zoomShown = (z, vb) => [vb[0] + z.x * vb[2], vb[1] + z.y * vb[3], vb[2] / z.s, vb[3] / z.s];

  // `el`, drawn as node `n`, zoomed by the person: Ctrl or ⌘ with the wheel, or a pinch,
  // zooms about the pointer; a double press zooms in, then back; a drag pans while it's
  // zoomed in, unless its logic hears the pointer's drags, and the wheel pans then too.
  // `vb` is a drawing's space, fitted in its box unless `fill`; a picture has none.
  // `show(z)` draws it so. Its logic's `on_zoom` hears the part on show, at most once a
  // frame.
  function zoomable(el, n, cx, vb, fill, show) {
    const min = Math.min(Math.max(+n.zoom[0] || 1, 0.1), 1), max = Math.max(+n.zoom[1] || 4, min);
    const zooms = (cx.state.zooms = cx.state.zooms || {});
    let z = zooms[n.id];
    if (!z || z.min !== min || z.max !== max) z = zooms[n.id] = zoomKept({ s: 1, x: 0, y: 0, min, max });
    const whole = vb || [0, 0, 1, 1];
    const fitted = vb && !fill ? vb : null;
    // The box's size the whole takes, and where it starts in it.
    const area = () => {
      const r = el.getBoundingClientRect();
      if (!fitted) return { x: r.left, y: r.top, w: Math.max(r.width, 1), h: Math.max(r.height, 1) };
      const k = Math.max(Math.min(r.width / Math.max(fitted[2], 1e-6), r.height / Math.max(fitted[3], 1e-6)), 1e-6);
      const w = fitted[2] * k, h = fitted[3] * k;
      return { x: r.left + (r.width - w) / 2, y: r.top + (r.height - h) / 2, w, h };
    };
    const frac = (e) => {
      const a = area();
      return [(e.clientX - a.x) / a.w, (e.clientY - a.y) / a.h];
    };
    let due = 0;
    const set = (next) => {
      z = zooms[n.id] = next;
      if (vb) el.__weftVb = zoomShown(z, vb);
      show(z);
      touch();
      if (typeof n.on_zoom === "string" && n.on_zoom && !due) {
        due = requestAnimationFrame(() => {
          due = 0;
          const v = zoomShown(z, whole).map(round2);
          emit(cx, { handler: n.on_zoom }, { x: v[0], y: v[1], w: v[2], h: v[3] }, n.id);
        });
      }
    };
    if (vb) el.__weftVb = zoomShown(z, vb);
    show(z);
    const drags = !!(n.ptr && (n.ptr.down || n.ptr.move || n.ptr.up));
    // Zoomed in, a finger's drag pans it, not the page.
    const touch = () => (el.style.touchAction = drags || z.s > 1.001 ? "none" : "pan-y");
    // Zoomed in, a mouse's drag pans a picture, not the browser's own drag of it, which
    // would take the pointer away after its first move.
    el.addEventListener("dragstart", (e) => {
      if (z.s > 1.001 && !drags) e.preventDefault();
    });
    el.addEventListener("wheel", (e) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        set(zoomAbout(z, frac(e), Math.exp(e.deltaY * -0.004)));
      } else if (z.s > 1.001) {
        e.preventDefault();
        const a = area();
        set(zoomKept({ ...z, x: z.x + e.deltaX / a.w / z.s, y: z.y + e.deltaY / a.h / z.s }));
      }
    }, { passive: false });
    el.addEventListener("dblclick", (e) => {
      e.preventDefault();
      set(z.s > 1.001 ? zoomKept({ ...z, s: 1 }) : zoomAbout(z, frac(e), 2));
    });
    // Fingers down on it, for a pinch, and the drag that pans.
    const down = new Map();
    let pinch = null;
    el.addEventListener("pointerdown", (e) => {
      down.set(e.pointerId, [e.clientX, e.clientY]);
      if (down.size === 2) {
        const [a, b] = [...down.values()];
        pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1, z, at: frac({ clientX: (a[0] + b[0]) / 2, clientY: (a[1] + b[1]) / 2 }) };
      }
      if (down.size === 2 || (z.s > 1.001 && !drags)) {
        e.stopPropagation();
        el.setPointerCapture(e.pointerId);
      }
    });
    el.addEventListener("pointermove", (e) => {
      const was = down.get(e.pointerId);
      if (!was) return;
      down.set(e.pointerId, [e.clientX, e.clientY]);
      if (pinch && down.size === 2) {
        const [a, b] = [...down.values()];
        set(zoomAbout(pinch.z, pinch.at, (Math.hypot(a[0] - b[0], a[1] - b[1]) || 1) / pinch.d));
      } else if (down.size === 1 && z.s > 1.001 && !drags) {
        const a = area();
        set(zoomKept({ ...z, x: z.x - (e.clientX - was[0]) / a.w / z.s, y: z.y - (e.clientY - was[1]) / a.h / z.s }));
      }
    });
    const up = (e) => {
      down.delete(e.pointerId);
      if (down.size < 2) pinch = null;
    };
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    touch();
  }

  function icon(n, s, cx) {
    const el = div();
    el.style.display = "block";
    el.style.flex = "none";
    const size = typeof n.size === "number" ? n.size + "px" : "1.15em";
    el.style.width = size;
    el.style.height = size;
    apply(el, decls(s, cx));
    const svg = drawing(n.ops, [0, 0, 24, 24], false, cx);
    svg.setAttribute("aria-hidden", "true");
    el.appendChild(svg);
    return el;
  }

  function draw(n, s, cx) {
    const el = div();
    el.style.display = "block";
    const vb = Array.isArray(n.vb) && n.vb.length === 4 ? n.vb : [0, 0, 100, 100];
    if (s.w === undefined) el.style.width = "100%";
    if (s.h === undefined && s.aspect === undefined) el.style.aspectRatio = `${Math.max(vb[2], 0.001)} / ${Math.max(vb[3], 0.001)}`;
    apply(el, decls(s, cx));
    if (s.r) el.style.overflow = "hidden";
    if (Array.isArray(n.ops) && n.ops.some((o) => motionOf(o))) play(el, n, s, vb, cx);
    else {
      // Its groups that moved are gone: each starts again if it comes back.
      if (cx.state.drawn) forgetGroups(cx.state.drawn, n.id, new Set());
      el.appendChild(drawing(n.ops, vb, n.fit === "fill", cx));
    }
    // Zoomed, drawn with its viewBox narrowed to the part on show.
    if (Array.isArray(n.zoom)) {
      el.style.overflow = "hidden";
      zoomable(el, n, cx, vb, n.fit === "fill", (z) => {
        const svg = el.querySelector("svg");
        if (svg) svg.setAttribute("viewBox", zoomShown(z, vb).join(" "));
      });
    }
    return el;
  }

  // A drawing's ops as SVG, its `vb` scaled into the box. A group or an op with effects
  // is drawn as one layer: blurred, over its shadow, mixed by its blend with what's in
  // the drawing only. With `els`, each op's element goes in it at the op's place (a
  // group's outer one), for a moving drawing's next frames.
  function drawing(ops, vb, fill, cx, els) {
    const svg = svgEl("svg", { viewBox: vb.join(" "), preserveAspectRatio: fill ? "none" : "xMidYMid meet", width: "100%", height: "100%" });
    svg.style.display = "block";
    svg.style.overflow = "visible";
    svg.style.isolation = "isolate";
    const defs = svgEl("defs");
    svg.appendChild(defs);
    const stack = [svg];
    const uid = (what) => `weft-${cx.uid}-${what}${++cx.ids}`;
    const stopsOf = (p) => (Array.isArray(p.stops) ? p.stops : []).filter((s) => Array.isArray(s) && typeof s[0] === "number");
    const ink = (p) => {
      if (typeof p === "string") return color(p) || "none";
      if (!p || typeof p !== "object") return "none";
      // A colour a keyframe has eased to, as CSS already.
      if (typeof p.mix === "string") return p.mix;
      const id = uid("g");
      let g;
      if (Array.isArray(p.linear) && p.linear.length === 4) {
        g = svgEl("linearGradient", { id, gradientUnits: "userSpaceOnUse", x1: p.linear[0], y1: p.linear[1], x2: p.linear[2], y2: p.linear[3] });
      } else if (Array.isArray(p.radial) && p.radial.length === 3) {
        g = svgEl("radialGradient", { id, gradientUnits: "userSpaceOnUse", cx: p.radial[0], cy: p.radial[1], r: p.radial[2] });
      } else if (Array.isArray(p.conic) && p.conic.length === 3) {
        defs.appendChild(conic(id, p.conic, stopsOf(p), vb));
        return `url(#${id})`;
      } else return "none";
      for (const st of stopsOf(p)) {
        const e = svgEl("stop", { offset: st[0] });
        e.style.stopColor = color(st[1]) || "transparent";
        g.appendChild(e);
      }
      defs.appendChild(g);
      return `url(#${id})`;
    };
    // An op's or a group's effects, on the element that draws it.
    const effects = (o, e) => {
      const blur = typeof o.blur === "number" && o.blur > 0 ? o.blur : 0;
      const sh = o.shadow && typeof o.shadow === "object" ? o.shadow : null;
      if (blur || sh) {
        const pad = 3 * blur + (sh ? Math.abs(sh.x || 0) + Math.abs(sh.y || 0) + 2 * (sh.blur || 0) : 0);
        const [x, y, w, h] = vb;
        const id = uid("f");
        const f = svgEl("filter", { id, filterUnits: "userSpaceOnUse", x: x - w - pad, y: y - h - pad, width: 3 * w + 2 * pad, height: 3 * h + 2 * pad });
        f.setAttribute("color-interpolation-filters", "sRGB");
        let from = "SourceGraphic";
        if (blur) {
          f.appendChild(svgEl("feGaussianBlur", { in: from, stdDeviation: blur, result: "blurred" }));
          from = "blurred";
        }
        if (sh) {
          const d = svgEl("feDropShadow", { in: from, dx: sh.x || 0, dy: sh.y || 0, stdDeviation: Math.max(0, sh.blur || 0) / 2 });
          d.style.floodColor = color(sh.color) || "transparent";
          f.appendChild(d);
        }
        defs.appendChild(f);
        e.setAttribute("filter", `url(#${id})`);
      }
      const mode = { multiply: 1, screen: 1, overlay: 1, darken: 1, lighten: 1, difference: 1 }[o.blend] ? o.blend : o.blend === "plus" ? "plus-lighter" : null;
      if (mode) e.style.mixBlendMode = mode;
    };
    const hasFx = (o) => (typeof o.blur === "number" && o.blur > 0) || !!(o.shadow && typeof o.shadow === "object") || (typeof o.blend === "string" && o.blend !== "normal");
    const n = (x) => (typeof x === "number" && isFinite(x) ? +x.toFixed(3) : 0);
    for (const [i, o] of (Array.isArray(ops) ? ops : []).entries()) {
      if (!o || typeof o !== "object") continue;
      const at = stack[stack.length - 1];
      const alpha = typeof o.alpha === "number" ? o.alpha : null;
      if (o.op === "path") {
        // A path whose stroke draws in (`draw`) has its stroke apart, cut to how much of
        // it is drawn, in a group with its fill.
        const apart = typeof o.draw === "number" && o.stroke !== undefined;
        const e = svgEl("path", { d: pathD(o.d) });
        const s = apart ? svgEl("path", { d: pathD(trimmed(o.d, o.draw)) }) : e;
        e.style.fill = o.fill !== undefined ? ink(o.fill) : "none";
        e.style.stroke = "none";
        if (apart) s.style.fill = "none";
        s.style.stroke = o.stroke !== undefined ? ink(o.stroke) : "none";
        if (o.stroke !== undefined) {
          s.style.strokeWidth = String(typeof o.sw === "number" ? o.sw : 1);
          if (o.cap) s.style.strokeLinecap = o.cap;
          if (o.join) s.style.strokeLinejoin = o.join;
          if (Array.isArray(o.dash) && o.dash.length) s.style.strokeDasharray = o.dash.join(" ");
        }
        if (o.even) e.style.fillRule = "evenodd";
        const el = apart ? svgEl("g") : e;
        if (apart) el.append(e, s);
        if (alpha !== null) el.style.opacity = String(alpha);
        effects(o, el);
        at.appendChild(el);
        if (els) els[i] = el;
      } else if (o.op === "text") {
        const e = svgEl("text", { x: o.x || 0, y: o.y || 0 });
        e.textContent = String(o.text || "").replace(/\n/g, " ");
        e.style.fontSize = (typeof o.size === "number" ? o.size : 12) + "px";
        e.style.fontWeight = String(o.weight || 400);
        e.style.fontFamily = o.font === "mono" ? "var(--font-mono, monospace)" : "inherit";
        e.style.fill = o.fill !== undefined ? ink(o.fill) : "currentColor";
        e.style.textAnchor = { middle: "middle", end: "end" }[o.anchor] || "start";
        if (o.base === "middle") e.style.dominantBaseline = "central";
        else if (o.base === "hanging") e.style.dominantBaseline = "hanging";
        if (alpha !== null) e.style.opacity = String(alpha);
        effects(o, e);
        at.appendChild(e);
      } else if (o.op === "image" || o.op === "tiles") {
        const e = drawnPicture(o, cx);
        if (alpha !== null) e.style.opacity = String(alpha);
        at.appendChild(e);
      } else if (o.op === "dots" || o.op === "rects") {
        // A path a colour: a batch's shapes of one colour are drawn together.
        const dots = o.op === "dots";
        const per = dots ? 3 : 4;
        const list = (Array.isArray(dots ? o.xyr : o.xywh) ? (dots ? o.xyr : o.xywh) : []).map((v) => (typeof v === "number" && isFinite(v) ? v : 0));
        const fills = Array.isArray(o.fills) ? o.fills.filter((c) => typeof c === "string") : [];
        const r = typeof o.r === "number" && o.r > 0 ? o.r : 0;
        const by = new Map();
        for (let k = 0; k + per <= list.length; k += per) {
          const i = k / per;
          const key = fills.length ? fills[Math.min(i, fills.length - 1)] : "";
          let d;
          if (dots) {
            const [x, y, rr] = list.slice(k, k + 3);
            if (rr <= 0) continue;
            d = `M${n(x - rr)} ${n(y)}a${n(rr)} ${n(rr)} 0 1 0 ${n(2 * rr)} 0a${n(rr)} ${n(rr)} 0 1 0 ${n(-2 * rr)} 0Z`;
          } else {
            const [x, y, w, h] = list.slice(k, k + 4);
            if (w <= 0 || h <= 0) continue;
            const c = Math.min(r, w / 2, h / 2);
            d = c > 0
              ? `M${n(x + c)} ${n(y)}h${n(w - 2 * c)}a${n(c)} ${n(c)} 0 0 1 ${n(c)} ${n(c)}v${n(h - 2 * c)}a${n(c)} ${n(c)} 0 0 1 ${n(-c)} ${n(c)}h${n(2 * c - w)}a${n(c)} ${n(c)} 0 0 1 ${n(-c)} ${n(-c)}v${n(2 * c - h)}a${n(c)} ${n(c)} 0 0 1 ${n(c)} ${n(-c)}Z`
              : `M${n(x)} ${n(y)}h${n(w)}v${n(h)}h${n(-w)}Z`;
          }
          if (!by.has(key)) by.set(key, []);
          by.get(key).push(d);
        }
        const into = hasFx(o) ? svgEl("g") : at;
        for (const [key, ds] of by) {
          const e = svgEl("path", { d: ds.join("") });
          e.style.fill = key ? color(key) || "none" : o.fill !== undefined ? ink(o.fill) : "currentColor";
          if (alpha !== null) e.style.opacity = String(alpha);
          into.appendChild(e);
        }
        if (into !== at) {
          effects(o, into);
          at.appendChild(into);
        }
      } else if (o.op === "pixels") {
        const e = pixels(o, defs, uid);
        if (!e) continue;
        if (alpha !== null) e.style.opacity = String(alpha);
        effects(o, e);
        at.appendChild(e);
      } else if (o.op === "push") {
        const g = svgEl("g");
        if (els) els[i] = g;
        if (Array.isArray(o.m) && o.m.length === 6) g.setAttribute("transform", `matrix(${o.m.join(" ")})`);
        if (alpha !== null) g.style.opacity = String(alpha);
        if (Array.isArray(o.clip)) {
          const id = uid("c");
          const c = svgEl("clipPath", { id });
          c.appendChild(svgEl("path", { d: pathD(o.clip) }));
          defs.appendChild(c);
          g.setAttribute("clip-path", `url(#${id})`);
        }
        if (hasFx(o)) {
          // Effects come after the group's clip, as on the apps: a layer in the clip.
          const layer = svgEl("g");
          effects(o, layer);
          g.appendChild(layer);
          at.appendChild(g);
          stack.push(layer);
        } else {
          at.appendChild(g);
          stack.push(g);
        }
      } else if (o.op === "pop") {
        if (stack.length > 1) stack.pop();
      }
    }
    return svg;
  }

  // The first `k` (0 to 1) of a path's length, as its stroke draws in: the whole pieces
  // before the cut and the one it falls in cut there (de Casteljau's), each curve
  // measured in 24 steps, as the apps cut it. A dash restarts at each subpath in SVG,
  // so the path itself is cut.
  function trimmed(d, k) {
    if (!Array.isArray(d) || !(k < 1)) return d;
    if (!(k > 0)) return [];
    const STEPS = 24;
    const point = (p0, s, t) => {
      const r = 1 - t;
      if (s[0] === "C") return [0, 1].map((j) => r * r * r * p0[j] + 3 * r * r * t * s[1 + j] + 3 * r * t * t * s[3 + j] + t * t * t * s[5 + j]);
      if (s[0] === "Q") return [0, 1].map((j) => r * r * p0[j] + 2 * r * t * s[1 + j] + t * t * s[3 + j]);
      return [0, 1].map((j) => p0[j] + (s[1 + j] - p0[j]) * t);
    };
    // Each piece as it's drawn, from where it starts, a closing Z as a line back.
    const pieces = [];
    let at = [0, 0], start = [0, 0];
    for (const c of d) {
      if (!Array.isArray(c)) continue;
      const v = c.slice(1).map((x) => (typeof x === "number" && isFinite(x) ? x : 0));
      if (c[0] === "M") {
        at = start = [v[0], v[1]];
        pieces.push({ s: ["M", v[0], v[1]] });
        continue;
      }
      const s = c[0] === "Z" ? ["L", start[0], start[1]] : [c[0]].concat(v);
      const lens = [];
      let total = 0, prev = at;
      for (let i = 1; i <= STEPS; i++) {
        const p = point(at, s, i / STEPS);
        total += Math.hypot(p[0] - prev[0], p[1] - prev[1]);
        lens.push(total);
        prev = p;
      }
      pieces.push({ p0: at, s, lens, len: total, closing: c[0] === "Z" });
      at = c[0] === "Z" ? start : [v[v.length - 2], v[v.length - 1]];
    }
    let left = k * pieces.reduce((a, p) => a + (p.len || 0), 0);
    const out = [];
    for (const p of pieces) {
      if (p.s[0] === "M") {
        out.push(p.s);
        continue;
      }
      if (left >= p.len) {
        out.push(p.closing ? ["Z"] : p.s);
        left -= p.len;
        continue;
      }
      // Where along it the cut falls, between its steps.
      let i = p.lens.findIndex((x) => x >= left);
      if (i < 0) i = STEPS - 1;
      const before = i ? p.lens[i - 1] : 0;
      const t = (i + (p.lens[i] > before ? (left - before) / (p.lens[i] - before) : 0)) / STEPS;
      const l = (a, b) => a + (b - a) * t;
      const [x0, y0] = p.p0, s = p.s;
      if (s[0] === "C") {
        const a = [l(x0, s[1]), l(y0, s[2])], b = [l(s[1], s[3]), l(s[2], s[4])], c = [l(s[3], s[5]), l(s[4], s[6])];
        const e = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], f = [b[0] + (c[0] - b[0]) * t, b[1] + (c[1] - b[1]) * t];
        out.push(["C", a[0], a[1], e[0], e[1], e[0] + (f[0] - e[0]) * t, e[1] + (f[1] - e[1]) * t]);
      } else if (s[0] === "Q") {
        const a = [l(x0, s[1]), l(y0, s[2])], b = [l(s[1], s[3]), l(s[2], s[4])];
        out.push(["Q", a[0], a[1], a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
      } else out.push(["L", l(x0, s[1]), l(y0, s[2])]);
      break;
    }
    return out;
  }

  // --- Motion inside drawings (docs/weft-ir.md, "Drawings") ---
  // A drawing whose groups move is drawn again each frame, as the apps draw it: each
  // group's animation, entrance and transition worked out, its matrix and alpha
  // changed, and the shapes, colours and drawn part of the paths in it from its
  // keyframes. One with a group that turns in 3D is projected into its plane, each
  // point through the 4 × 4 matrices of the groups it's in.

  const BEZ = { linear: [0, 0, 1, 1], in: [0.42, 0, 1, 1], out: [0, 0, 0.58, 1], "in-out": [0.42, 0, 0.58, 1], spring: [0.34, 1.56, 0.64, 1], ease: [0.25, 0.1, 0.25, 1] };
  const bez = (v, or) => (typeof v === "string" && (BEZ[v] || BEZ[v.replace(/^ease-/, "")])) || or;
  const num = (v) => (typeof v === "number" && isFinite(v) ? v : undefined);
  const pair = (v) => (num(v) !== undefined ? [v, v] : Array.isArray(v) && v.length === 2 && v.every((x) => num(x) !== undefined) ? v : undefined);
  const lerp = (a, b, k) => a + (b - a) * k;
  const lerp2 = (a, b, k) => [lerp(a[0], b[0], k), lerp(a[1], b[1], k)];
  const clamp01 = (x) => Math.max(0, Math.min(1, x));

  // How far an easing (cubic-bezier's four numbers) has got at `t`.
  function eased(e, t) {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    const [x1, y1, x2, y2] = e;
    if (x1 === 0 && y1 === 0 && x2 === 1 && y2 === 1) return t;
    const curve = (a, b, s) => 3 * (1 - s) * (1 - s) * s * a + 3 * (1 - s) * s * s * b + s * s * s;
    let s = t;
    for (let i = 0; i < 8; i++) {
      const x = curve(x1, x2, s) - t;
      if (Math.abs(x) < 1e-5) return curve(y1, y2, s);
      const dx = 3 * (1 - s) * (1 - s) * x1 + 6 * (1 - s) * s * (x2 - x1) + 3 * s * s * (1 - x2);
      if (Math.abs(dx) < 1e-6) break;
      s -= x / dx;
    }
    let lo = 0, hi = 1;
    s = t;
    for (let i = 0; i < 30; i++) {
      const x = curve(x1, x2, s);
      if (Math.abs(x - t) < 1e-5) break;
      if (x < t) lo = s;
      else hi = s;
      s = (lo + hi) / 2;
    }
    return curve(y1, y2, s);
  }

  // A keyframe as a drawing's groups and paths read it.
  function keyOf(f) {
    if (!Array.isArray(f) || num(f[0]) === undefined) return null;
    const s = f[1] && typeof f[1] === "object" ? f[1] : {};
    const tf = s.tf && typeof s.tf === "object" ? s.tf : {};
    const get = (k) => (tf[k] !== undefined ? tf[k] : s[k]);
    return {
      at: clamp01(f[0]),
      opacity: num(s.opacity),
      tx: num(get("tx")),
      ty: num(get("ty")),
      rotate: num(get("rotate")),
      scale: pair(get("scale")),
      skew: pair(get("skew")),
      rx: num(get("rx")),
      ry: num(get("ry")),
      tz: num(get("tz")),
      draw: num(s.draw) === undefined ? undefined : clamp01(s.draw),
      d: Array.isArray(s.d) ? s.d : undefined,
      fill: typeof s.fill === "string" ? s.fill : undefined,
      stroke: typeof s.stroke === "string" ? s.stroke : undefined,
    };
  }
  const keysOf = (frames) => frames.map(keyOf).filter(Boolean).sort((a, b) => a.at - b.at);

  // loom's own animations, as a drawing's groups play them.
  const OWN_KEYS = {
    spin: keysOf([[1, { rotate: 360 }]]),
    "spin-slow": keysOf([[1, { rotate: 360 }]]),
    pulse: keysOf([[0.5, { opacity: 0.5 }]]),
    ping: keysOf([[0.75, { scale: 2, opacity: 0 }], [1, { scale: 2, opacity: 0 }]]),
    shimmer: keysOf([[0, { opacity: 1 }], [0.5, { opacity: 0.55 }], [1, { opacity: 1 }]]),
    pop: keysOf([[0, { opacity: 0, scale: 0.5 }], [1, { opacity: 1, scale: 1 }]]),
    float: keysOf([[0, { ty: 0 }], [0.5, { ty: -6 }], [1, { ty: 0 }]]),
    wiggle: keysOf([[0, { rotate: -3 }], [0.5, { rotate: 3 }], [1, { rotate: -3 }]]),
    shake: keysOf([0, -4, 4, -4, 4, 0].map((x, i) => [i / 5, { tx: x }])),
    twinkle: keysOf([[0, { opacity: 1, scale: 1 }], [0.5, { opacity: 0.35, scale: 0.85 }], [1, { opacity: 1, scale: 1 }]]),
    draw: keysOf([[0, { draw: 0 }], [1, { draw: 1 }]]),
  };

  // A property through keyframes at `p`: from frame to frame, eased as the animation
  // is, with `own` at the start and end where no frame says it. Undefined when none does.
  function along(keys, get, own, p, e, mix) {
    const pts = [];
    for (const k of keys) {
      const v = get(k);
      if (v !== undefined) pts.push([k.at, v]);
    }
    if (!pts.length) return undefined;
    if (own !== undefined) {
      if (pts[0][0] > 0) pts.unshift([0, own]);
      if (pts[pts.length - 1][0] < 1) pts.push([1, own]);
    }
    if (p <= pts[0][0]) return pts[0][1];
    for (let i = 0; i + 1 < pts.length; i++) {
      const [aAt, a] = pts[i], [bAt, b] = pts[i + 1];
      if (p <= bAt) return mix(a, b, eased(e, bAt > aAt ? (p - aAt) / (bAt - aAt) : 1));
    }
    return pts[pts.length - 1][1];
  }

  function tfOf(t) {
    t = t && typeof t === "object" ? t : {};
    const or = (v, d) => (num(v) === undefined ? d : v);
    return { tx: or(t.tx, 0), ty: or(t.ty, 0), rotate: or(t.rotate, 0), scale: pair(t.scale) || [1, 1], skew: pair(t.skew) || [0, 0], rx: or(t.rx, 0), ry: or(t.ry, 0), tz: or(t.tz, 0), persp: Math.max(0, or(t.persp, 0)), backface: t.backface !== false };
  }

  function tfMix(a, b, k) {
    const near = (d) => (d > 0 ? 1 / d : 0);
    const n = lerp(near(a.persp), near(b.persp), k);
    return { tx: lerp(a.tx, b.tx, k), ty: lerp(a.ty, b.ty, k), rotate: lerp(a.rotate, b.rotate, k), scale: lerp2(a.scale, b.scale, k), skew: lerp2(a.skew, b.skew, k), rx: lerp(a.rx, b.rx, k), ry: lerp(a.ry, b.ry, k), tz: lerp(a.tz, b.tz, k), persp: n > 0 ? 1 / n : 0, backface: b.backface };
  }

  // What moves a group: its id, animation, entrance, transition, transform and origin.
  const MOTIONS = new WeakMap();
  function motionOf(o) {
    if (!o || o.op !== "push") return null;
    if (MOTIONS.has(o)) return MOTIONS.get(o);
    const ob = (v) => (v && typeof v === "object" ? v : null);
    const a = ob(o.anim) && typeof o.anim.name === "string" ? o.anim : null;
    const en = ob(o.enter), tr = ob(o.tr), t = ob(o.tf);
    const or = (v, d) => (num(v) === undefined ? d : v);
    const m = !a && !en && !tr && !t ? null : {
      id: String(o.id || ""),
      anim: a && { name: a.name, ms: Math.max(0, or(a.ms, 1000)), ease: bez(a.ease, BEZ.ease), delay: or(a.delay, 0), iter: a.iter === "inf" ? Infinity : Math.max(0, or(a.iter, 1)), dir: String(a.dir || "") },
      enter: en && { fade: clamp01(or(en.fade, 1)), x: or(en.x, 0), y: or(en.y, 0), scale: or(en.scale, 1), rotate: or(en.rotate, 0), ms: Math.max(0, or(en.ms, 200)), delay: Math.max(0, or(en.delay, 0)), ease: bez(en.ease, BEZ.out) },
      tr: tr && { ms: Math.max(0, or(tr.ms, 150)), ease: bez(tr.ease, BEZ.ease), delay: Math.max(0, or(tr.delay, 0)) },
      tf: tfOf(t),
      origin: pair(o.origin) || [0, 0],
    };
    MOTIONS.set(o, m);
    return m;
  }

  // Where an animation is `ms` after it started, 0 to 1, or null before and after.
  function phase(a, ms) {
    const t = ms - a.delay;
    if (t < 0 || a.ms <= 0) return null;
    const n = t / a.ms;
    if (n >= a.iter) return null;
    const f = n - Math.floor(n), odd = Math.floor(n) % 2 === 1;
    return a.dir === "reverse" || (a.dir === "alternate" && odd) || (a.dir === "alternate-reverse" && !odd) ? 1 - f : f;
  }

  // A moving group at this frame: its transform, alpha and where its keyframes are.
  function groupNow(m, keyframes, c, still, moved) {
    let tf = Object.assign({}, m.tf), alpha = 1, keys = null;
    if (still) return { tf, alpha, keys };
    if (m.tr && c.from && c.from[1] < 1) {
      moved();
      tf = tfMix(c.from[0], m.tf, eased(m.tr.ease, c.from[1]));
    }
    const a = m.anim;
    const list = a ? keyframes[a.name] || OWN_KEYS[a.name] || [] : [];
    if (list.length) {
      if (a.iter === Infinity || c.anim - a.delay < a.ms * a.iter) moved();
      const p = phase(a, c.anim);
      if (p !== null) {
        const e = a.ease, own = tf;
        const one = (k) => {
          const v = along(list, (x) => x[k], own[k], p, e, lerp);
          return v === undefined ? own[k] : v;
        };
        const two = (k) => along(list, (x) => x[k], own[k], p, e, lerp2) || own[k];
        const opacity = along(list, (x) => x.opacity, 1, p, e, lerp);
        alpha = opacity === undefined ? 1 : opacity;
        tf = Object.assign({}, own, { tx: one("tx"), ty: one("ty"), rotate: one("rotate"), rx: one("rx"), ry: one("ry"), tz: one("tz"), scale: two("scale"), skew: two("skew") });
        keys = [list, p, e];
      }
    }
    if (m.enter) {
      // From its entrance's look, held there through its delay.
      const { ms, delay } = m.enter;
      const raw = ms <= 0 ? (c.enter < delay ? -1 : 1) : (c.enter - delay) / ms;
      if (raw < 1) {
        moved();
        const k = eased(m.enter.ease, Math.max(0, raw)), s = lerp(m.enter.scale, 1, k);
        alpha *= lerp(m.enter.fade, 1, k);
        tf = Object.assign({}, tf, { tx: tf.tx + (1 - k) * m.enter.x, ty: tf.ty + (1 - k) * m.enter.y, rotate: tf.rotate + (1 - k) * m.enter.rotate, scale: [tf.scale[0] * s, tf.scale[1] * s] });
      }
    }
    return { tf, alpha, keys };
  }

  // 4 × 4 matrices, row by row, as the apps have them.
  const M4 = () => [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]];
  const m4mul = (a, b) => a.map((row) => [0, 1, 2, 3].map((c) => row[0] * b[0][c] + row[1] * b[1][c] + row[2] * b[2][c] + row[3] * b[3][c]));
  function m4move(x, y, z) {
    const m = M4();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    return m;
  }
  // A turn about x, y or z (0, 1, 2) as CSS's rotateX, rotateY and rotate.
  function m4turn(axis, deg) {
    const r = (deg * Math.PI) / 180, [a, b] = axis === 0 ? [1, 2] : axis === 1 ? [2, 0] : [0, 1];
    const m = M4();
    m[a][a] = Math.cos(r);
    m[a][b] = -Math.sin(r);
    m[b][a] = Math.sin(r);
    m[b][b] = Math.cos(r);
    return m;
  }
  // A group's own transform about `o`: moved, turned about x, y, then in the plane,
  // scaled and skewed, as a box's is.
  function turned(tf, o) {
    const skew = M4(), scaled = M4();
    skew[0][1] = Math.tan((tf.skew[0] * Math.PI) / 180);
    skew[1][0] = Math.tan((tf.skew[1] * Math.PI) / 180);
    scaled[0][0] = tf.scale[0];
    scaled[1][1] = tf.scale[1];
    return [m4move(o[0] + tf.tx, o[1] + tf.ty, tf.tz), m4turn(0, tf.rx), m4turn(1, tf.ry), m4turn(2, tf.rotate), scaled, skew, m4move(-o[0], -o[1], 0)].reduce(m4mul, M4());
  }
  const deepen = (m) => [[m[0], m[2], 0, m[4]], [m[1], m[3], 0, m[5]], [0, 0, 1, 0], [0, 0, 0, 1]];
  const flatten = (m) => [m[0][0], m[1][0], m[0][1], m[1][1], m[0][3], m[1][3]];
  const times = (a, b) => [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]];
  // Seen from `d` units in front of `eye`, as CSS's perspective.
  function seenFrom(d, eye) {
    const p = M4();
    p[3][2] = -1 / d;
    return m4mul(m4mul(m4move(eye[0], eye[1], 0), p), m4move(-eye[0], -eye[1], 0));
  }
  function project(m, x, y) {
    const w = Math.max(0.01, m[3][0] * x + m[3][1] * y + m[3][3]);
    return [(m[0][0] * x + m[0][1] * y + m[0][3]) / w, (m[1][0] * x + m[1][1] * y + m[1][3]) / w];
  }
  function facing(m, o) {
    const a = project(m, o[0], o[1]), b = project(m, o[0] + 1, o[1]), c = project(m, o[0], o[1] + 1);
    return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  }
  // How much `m` scales lengths near (x, y), as much as it does either way.
  function spreadAt(m, x, y) {
    const a = project(m, x, y), b = project(m, x + 1, y), c = project(m, x, y + 1);
    return Math.max(Math.hypot(b[0] - a[0], b[1] - a[1]), Math.hypot(c[0] - a[0], c[1] - a[1]));
  }
  const projectD = (d, m) => d.map((c) => (Array.isArray(c) && c[0] !== "Z" ? [c[0]].concat(...Array.from({ length: (c.length - 1) >> 1 }, (_, i) => project(m, c[1 + 2 * i], c[2 + 2 * i]))) : c));

  // Two paths of the same commands `k` of the way from `a` to `b`.
  function blendD(a, b, k) {
    const same = a.length === b.length && a.every((c, i) => Array.isArray(c) && Array.isArray(b[i]) && c[0] === b[i][0] && c.length === b[i].length);
    if (!same) return k < 0.5 ? a : b;
    return a.map((c, i) => [c[0]].concat(c.slice(1).map((x, j) => lerp(x, b[i][j + 1], k))));
  }

  // A path through the animations of the groups it's in, the nearest first.
  function keyedPath(o, levels) {
    let d, draw, fill, stroke;
    const paint = (keys, get, own, p, e) => {
      if (!keys.some((k) => get(k) !== undefined)) return undefined;
      const css = (c) => color(c) || "transparent";
      const mixed = along(keys, (k) => (get(k) === undefined ? undefined : css(get(k))), typeof own === "string" ? css(own) : "transparent", p, e, (a, b, k) => (k <= 0 ? a : k >= 1 ? b : `color-mix(in srgb, ${a} ${+((1 - k) * 100).toFixed(2)}%, ${b})`));
      return { mix: mixed };
    };
    for (let i = levels.length - 1; i >= 0; i--) {
      if (!levels[i].keys) continue;
      const [keys, p, e] = levels[i].keys;
      if (d === undefined && Array.isArray(o.d)) d = along(keys, (k) => k.d, o.d, p, e, blendD);
      if (draw === undefined) draw = along(keys, (k) => k.draw, typeof o.draw === "number" ? o.draw : 1, p, e, lerp);
      if (fill === undefined) fill = paint(keys, (k) => k.fill, o.fill, p, e);
      if (stroke === undefined) stroke = paint(keys, (k) => k.stroke, o.stroke, p, e);
    }
    if (d === undefined && draw === undefined && fill === undefined && stroke === undefined) return o;
    const out = Object.assign({}, o);
    if (d !== undefined) out.d = d;
    if (draw !== undefined) out.draw = draw;
    if (fill !== undefined) out.fill = fill;
    if (stroke !== undefined) out.stroke = stroke;
    return out;
  }

  // An op in a group's plane as it shows in the drawing's, through `m`.
  function projected(o, m) {
    const fx = { blur: o.blur, shadow: o.shadow, blend: o.blend, alpha: o.alpha };
    const shape = (d, fill) => Object.assign({ op: "path", d: projectD(d, m), fill }, fx);
    const box = (x, y, w, h) => {
      const pts = [project(m, x, y), project(m, x + w, y), project(m, x, y + h), project(m, x + w, y + h)];
      const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
      return { x: Math.min(...xs), y: Math.min(...ys), w: Math.max(...xs) - Math.min(...xs), h: Math.max(...ys) - Math.min(...ys) };
    };
    const fills = Array.isArray(o.fills) ? o.fills : [];
    const inkAt = (i) => (fills.length ? fills[Math.min(i, fills.length - 1)] : o.fill !== undefined ? o.fill : "current");
    const list = (v, per) => (Array.isArray(v) ? v : []).map((x) => num(x) || 0).reduce((out, x, i) => (i % per ? out[out.length - 1].push(x) : out.push([x]), out), []).filter((c) => c.length === per);
    if (o.op === "path") {
      const first = Array.isArray(o.d) && Array.isArray(o.d[0]) && o.d[0][0] === "M" ? o.d[0] : null;
      const k = first ? spreadAt(m, first[1], first[2]) : 1;
      return [Object.assign({}, o, { d: projectD(Array.isArray(o.d) ? o.d : [], m), sw: (typeof o.sw === "number" ? o.sw : 1) * k, dash: Array.isArray(o.dash) ? o.dash.map((x) => x * k) : o.dash })];
    }
    if (o.op === "text") {
      const [x, y] = project(m, o.x || 0, o.y || 0);
      return [Object.assign({}, o, { x, y, size: (typeof o.size === "number" ? o.size : 12) * spreadAt(m, o.x || 0, o.y || 0) })];
    }
    if (o.op === "dots") {
      return list(o.xyr, 3).map(([cx, cy, r], i) => {
        const k = 0.5522848 * r;
        return shape([["M", cx + r, cy], ["C", cx + r, cy + k, cx + k, cy + r, cx, cy + r], ["C", cx - k, cy + r, cx - r, cy + k, cx - r, cy], ["C", cx - r, cy - k, cx - k, cy - r, cx, cy - r], ["C", cx + k, cy - r, cx + r, cy - k, cx + r, cy], ["Z"]], inkAt(i));
      });
    }
    if (o.op === "rects") return list(o.xywh, 4).map(([x, y, w, h], i) => shape([["M", x, y], ["L", x + w, y], ["L", x + w, y + h], ["L", x, y + h], ["Z"]], inkAt(i)));
    if (o.op === "image" || o.op === "pixels" || o.op === "tiles") return [Object.assign({}, o, box(o.x || 0, o.y || 0, o.w || 0, o.h || 0))];
    return [o];
  }

  // A drawing's ops at one frame. `keyframes` are the view's, parsed; `persp` the
  // drawing's own perspective, the eye over `eye`; `still` holds everything as its
  // style says; `clock` says how far along each moving group is.
  function motionFrame(ops, keyframes, persp, eye, still, clock) {
    let moving = false, deep = false;
    const moved = () => (moving = true);
    const nows = [];
    for (const o of ops) {
      if (!o || o.op !== "push") continue;
      const m = motionOf(o), n = m ? groupNow(m, keyframes, clock(m), still, moved) : null;
      if (n) deep = deep || n.tf.rx !== 0 || n.tf.ry !== 0 || n.tf.tz !== 0 || n.tf.persp > 0;
      nows.push([m, n]);
    }
    const out = [];
    const levels = [{ keys: null, m: M4(), flat: [1, 0, 0, 1, 0, 0], gives: persp > 0 ? [persp, eye] : null, hidden: false }];
    let pushes = 0;
    for (const o of ops) {
      if (!o || typeof o !== "object") continue;
      const top = levels[levels.length - 1];
      if (o.op === "push") {
        const [mo, n] = nows[pushes++] || [null, null];
        const tf = n ? n.tf : tfOf(null), org = n ? mo.origin : [0, 0];
        const m6 = Array.isArray(o.m) && o.m.length === 6 ? o.m : [1, 0, 0, 1, 0, 0];
        const own = m4mul(deepen(m6), turned(tf, org));
        const seenIn = top.gives ? m4mul(top.m, seenFrom(top.gives[0], top.gives[1])) : top.m;
        const flat = times(top.flat, times(m6, flatten(turned(Object.assign({}, tf, { rx: 0, ry: 0, tz: 0 }), org))));
        const whole = m4mul(seenIn, own);
        const away = !tf.backface && facing(whole, org) * (flat[0] * flat[3] - flat[1] * flat[2]) < 0;
        levels.push({ keys: n ? n.keys : null, m: whole, flat, gives: tf.persp > 0 ? [tf.persp, org] : null, hidden: top.hidden || away });
        if (top.hidden || away) continue;
        const p = Object.assign({}, o, { m: deep ? [1, 0, 0, 1, 0, 0] : flatten(own).map((x) => +x.toFixed(5)) });
        // In 3D its clip, in the group's plane, is projected as what's in it is.
        if (deep && Array.isArray(o.clip)) p.clip = projectD(o.clip, whole);
        const alpha = (typeof o.alpha === "number" ? o.alpha : 1) * (n ? n.alpha : 1);
        if (alpha < 1) p.alpha = alpha;
        else delete p.alpha;
        out.push(p);
      } else if (o.op === "pop") {
        if (levels.length > 1 && !levels.pop().hidden) out.push(o);
      } else if (!top.hidden) {
        const k = o.op === "path" ? keyedPath(o, levels) : o;
        if (deep) out.push(...projected(k, top.m));
        else out.push(k);
      }
    }
    return { ops: out, moving };
  }

  // Forgets the clocks of drawing `node`'s groups (`{node}#{group}`, and
  // `{node}#{group}/{animation}`) but those in `seen`.
  function forgetGroups(mem, node, seen) {
    for (const map of [mem.started, mem.entered, mem.eased]) {
      for (const k of [...map.keys()]) if (k.startsWith(`${node}#`) && !seen.has(k)) map.delete(k);
    }
  }

  // A moving drawing in `el`, drawn again each frame while it moves and is on the page:
  // in place while its ops are the same kinds as the last frame's, afresh when not.
  function play(el, n, s, vb, cx) {
    if (!cx.drawKeys) {
      cx.drawKeys = {};
      for (const [name, frames] of Object.entries(cx.view.keyframes && typeof cx.view.keyframes === "object" ? cx.view.keyframes : {})) {
        if (Array.isArray(frames)) cx.drawKeys[name] = keysOf(frames);
      }
    }
    const mem = cx.state.drawn || (cx.state.drawn = { started: new Map(), entered: new Map(), eased: new Map() });
    const persp = s.tf && num(s.tf.persp) !== undefined ? Math.max(0, s.tf.persp) : 0;
    const eye = [vb[0] + vb[2] / 2, vb[1] + vb[3] / 2];
    const since = (map, key, t, seen) => {
      seen.add(key);
      if (!map.has(key)) map.set(key, t);
      return t - map.get(key);
    };
    // `seen` gathers the clocks this frame asks for: the rest of this drawing's are
    // its groups' that have gone, forgotten after it.
    const clockAt = (t, seen) => (m) => {
      const key = `${n.id}#${m.id}`;
      let from = null;
      if (m.tr) {
        seen.add(key);
        let e = mem.eased.get(key);
        if (!e) mem.eased.set(key, (e = { to: m.tf, from: m.tf, at: null }));
        const k = (at) => (at !== null && m.tr.ms > 0 ? clamp01((t - at - m.tr.delay) / m.tr.ms) : 1);
        if (JSON.stringify(e.to) !== JSON.stringify(m.tf)) {
          // From where it shows now, partway through the last one.
          const shown = tfMix(e.from, e.to, eased(m.tr.ease, k(e.at)));
          Object.assign(e, { to: m.tf, from: shown, at: t });
        }
        from = [e.from, k(e.at)];
      }
      return { anim: m.anim ? since(mem.started, `${key}/${m.anim.name}`, t, seen) : 0, enter: m.enter ? since(mem.entered, key, t, seen) : 0, from };
    };
    // A path whose stroke draws in has it apart (`drawing`), so one that starts or
    // stops drawing in is drawn afresh.
    const apart = (o) => o.op === "path" && typeof o.draw === "number" && o.stroke !== undefined;
    let last = null, els = [];
    const paint = (t) => {
      const seen = new Set();
      const f = motionFrame(n.ops, cx.drawKeys, persp, eye, still(), clockAt(t, seen));
      forgetGroups(mem, n.id, seen);
      const same = last && last.length === f.ops.length && f.ops.every((o, i) => o.op === last[i].op && apart(o) === apart(last[i]) && (o.op === "path" || o.op === "push" || o.op === "pop" || o === last[i]));
      if (!same) {
        els = [];
        el.replaceChildren(drawing(f.ops, el.__weftVb || vb, n.fit === "fill", cx, els));
      } else {
        f.ops.forEach((o, i) => {
          const e = els[i];
          if (!e) return;
          e.style.opacity = typeof o.alpha === "number" ? String(o.alpha) : "";
          if (o.op === "push") {
            e.setAttribute("transform", `matrix(${o.m.join(" ")})`);
            // Its clip, which moves with it in 3D.
            const ref = Array.isArray(o.clip) && /url\(#([^)]+)\)/.exec(e.getAttribute("clip-path") || "");
            const c = ref && el.querySelector(`clipPath[id="${ref[1]}"] path`);
            if (c) c.setAttribute("d", pathD(o.clip));
          }
          if (o.op !== "path") return;
          // A path drawing in is its fill and its stroke apart, in a group.
          const apart = e.tagName === "g", f = apart ? e.firstChild : e, st = apart ? e.lastChild : e;
          f.setAttribute("d", pathD(o.d));
          // Its colours as eased, or its own again once they aren't; a gradient
          // doesn't ease, so it stays as it was drawn.
          const plain = (p) => (typeof p === "string" ? color(p) || "none" : p && typeof p.mix === "string" ? p.mix : null);
          const fill = o.fill === undefined ? "none" : plain(o.fill);
          if (fill !== null) f.style.fill = fill;
          if (o.stroke === undefined) return;
          const stroke = plain(o.stroke);
          if (stroke !== null) st.style.stroke = stroke;
          st.style.strokeWidth = String(typeof o.sw === "number" ? o.sw : 1);
          if (Array.isArray(o.dash) && o.dash.length) st.style.strokeDasharray = o.dash.join(" ");
          if (apart) st.setAttribute("d", pathD(typeof o.draw === "number" ? trimmed(o.d, o.draw) : o.d));
        });
      }
      last = f.ops;
      return f.moving;
    };
    const go = (t) => {
      if (el.isConnected && paint(t)) requestAnimationFrame(go);
    };
    if (paint(performance.now()) && !still()) requestAnimationFrame(go);
  }

  // A conic gradient, which SVG hasn't got: a pattern of thin wedges about its middle,
  // each the colour at its angle, from the top and clockwise as CSS has it.
  function conic(id, at, stops, vb) {
    const [x, y, from] = at.map((v) => (typeof v === "number" && isFinite(v) ? v : 0));
    const far = Math.hypot(Math.max(Math.abs(vb[0] - x), Math.abs(vb[0] + vb[2] - x)), Math.max(Math.abs(vb[1] - y), Math.abs(vb[1] + vb[3] - y)));
    const R = 2 * far + 1;
    // Its viewBox puts what's in it in the drawing's space, not from the tile's corner.
    const p = svgEl("pattern", { id, patternUnits: "userSpaceOnUse", x: x - R, y: y - R, width: 2 * R, height: 2 * R, viewBox: `${x - R} ${y - R} ${2 * R} ${2 * R}` });
    const sorted = stops.slice().sort((a, b) => a[0] - b[0]);
    const at01 = (t) => {
      if (!sorted.length) return "transparent";
      if (t <= sorted[0][0]) return color(sorted[0][1]) || "transparent";
      for (let i = 0; i < sorted.length - 1; i++) {
        const [pa, ca] = sorted[i], [pb, cb] = sorted[i + 1];
        if (t <= pb) {
          const f = pb > pa ? (t - pa) / (pb - pa) : 1;
          return `color-mix(in srgb, ${color(ca) || "transparent"} ${+((1 - f) * 100).toFixed(2)}%, ${color(cb) || "transparent"})`;
        }
      }
      return color(sorted[sorted.length - 1][1]) || "transparent";
    };
    const N = 120;
    const pt = (deg) => {
      const a = (deg * Math.PI) / 180;
      return `${+(x + R * Math.sin(a)).toFixed(3)} ${+(y - R * Math.cos(a)).toFixed(3)}`;
    };
    for (let k = 0; k < N; k++) {
      // Each a little wider than its share, so no seam shows between them.
      const w = svgEl("path", { d: `M${x} ${y}L${pt(from + (k * 360) / N - 0.3)}L${pt(from + ((k + 1) * 360) / N + 0.3)}Z` });
      w.style.fill = at01((k + 0.5) / N);
      p.appendChild(w);
    }
    return p;
  }

  // A pixels op: its cells, a pixel a cell, sharp unless `smooth`. A cell of a fixed
  // colour goes in one picture; a theme's colour is a mask of its cells over that
  // colour, so it follows the theme as the rest of the view does.
  function pixels(o, defs, uid) {
    const cols = o.cols | 0, rows = o.rows | 0;
    if (cols < 1 || rows < 1 || cols > 256 || rows > 256) return null;
    const box = { x: o.x || 0, y: o.y || 0, width: o.w || 0, height: o.h || 0 };
    const sharp = o.smooth ? "auto" : "pixelated";
    const picture = (bytes) => {
      const c = document.createElement("canvas");
      c.width = cols;
      c.height = rows;
      const g = c.getContext("2d");
      if (!g) return null;
      const data = g.createImageData(cols, rows);
      data.data.set(bytes);
      g.putImageData(data, 0, 0);
      const e = svgEl("image", { href: c.toDataURL("image/png"), ...box, preserveAspectRatio: "none" });
      e.style.imageRendering = sharp;
      return e;
    };
    if (typeof o.rgba === "string") {
      let raw;
      try {
        raw = atob(o.rgba);
      } catch {
        return null;
      }
      if (raw.length !== cols * rows * 4) return null;
      const bytes = new Uint8ClampedArray(raw.length);
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
      return picture(bytes);
    }
    const palette = Array.isArray(o.palette) ? o.palette : [];
    const cells = typeof o.cells === "string" ? o.cells : "";
    const ALPHABET = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
    const fixed = palette.map((c) => {
      const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(typeof c === "string" ? c : "");
      if (!m) return null;
      const v = parseInt(m[1], 16);
      return [v >> 16, (v >> 8) & 255, v & 255, m[2] ? parseInt(m[2], 16) : 255];
    });
    const base = new Uint8ClampedArray(cols * rows * 4);
    const masks = new Map();
    let any = false;
    for (let i = 0; i < Math.min(cells.length, cols * rows); i++) {
      const k = ALPHABET.indexOf(cells[i]);
      if (k < 0 || k >= palette.length) continue;
      if (fixed[k]) {
        base.set(fixed[k], i * 4);
        any = true;
      } else {
        if (!masks.has(k)) masks.set(k, new Uint8ClampedArray(cols * rows * 4));
        masks.get(k).set([255, 255, 255, 255], i * 4);
      }
    }
    const g = svgEl("g");
    if (any) {
      const e = picture(base);
      if (e) g.appendChild(e);
    }
    for (const [k, bytes] of masks) {
      const e = picture(bytes);
      if (!e) continue;
      const id = uid("m");
      const m = svgEl("mask", { id, maskUnits: "userSpaceOnUse", ...box });
      m.style.maskType = "alpha";
      m.appendChild(e);
      defs.appendChild(m);
      const r = svgEl("rect", box);
      r.style.fill = color(palette[k]) || "transparent";
      r.setAttribute("mask", `url(#${id})`);
      g.appendChild(r);
    }
    return g;
  }

  // The pictures drawings draw from, by where they're drawn from, once loaded: a
  // sprite sheet or a tile set is read once however often a script draws it.
  const sheets = new Map();
  function loadSheet(href, then) {
    let s = sheets.get(href);
    if (!s) {
      if (sheets.size > 64) sheets.clear();
      const im = new Image();
      s = { im, ready: false, waiting: [] };
      sheets.set(href, s);
      im.onload = () => {
        s.ready = true;
        for (const f of s.waiting.splice(0)) f(im);
      };
      im.onerror = () => sheets.delete(href);
      im.src = href;
    }
    if (s.ready) then(s.im);
    else s.waiting.push(then);
  }
  // A tile map drawn at its tiles' own pixels, by what it draws, kept for the next
  // drawing of the same map.
  const maps = new Map();

  // A drawing's picture, an `image` or `tiles` op: one of the person's files, or one
  // by its address before the instance has kept it. One that isn't here draws
  // nothing, and says which and why for the lint.
  function drawnPicture(o, cx) {
    const href = !o.missing && typeof o.file === "string" && /^[0-9a-f]{16,}$/i.test(o.file) ? fileSrc(o.file, cx) : !o.missing && typeof o.url === "string" && /^https:\/\//i.test(o.url) ? o.url : null;
    const box = { x: o.x || 0, y: o.y || 0, width: Math.max(0, o.w || 0), height: Math.max(0, o.h || 0) };
    if (!href) {
      const g = svgEl("g");
      g.setAttribute("data-weft-missing", (o.missing && o.missing.why) || "it hadn't been kept yet when the view was drawn");
      g.setAttribute("data-weft-src", (o.missing && o.missing.src) || (o.file ? "loom:file/" + o.file : o.url || ""));
      g.setAttribute("data-weft-in", "canvas");
      return g;
    }
    if (o.op === "tiles") {
      const cols = o.cols | 0, rows = o.rows | 0, tw = o.tw || 0, th = o.th || 0;
      const cells = Array.isArray(o.cells) ? o.cells : [];
      const e = svgEl("image", { ...box, preserveAspectRatio: "none" });
      e.style.imageRendering = o.smooth ? "auto" : "pixelated";
      if (cols < 1 || rows < 1 || cols > 256 || rows > 256 || tw <= 0 || th <= 0) return e;
      const key = JSON.stringify([href, tw, th, cols, rows, !!o.smooth, cells]);
      const had = maps.get(key);
      if (had) {
        e.setAttribute("href", had);
        return e;
      }
      loadSheet(href, (im) => {
        const across = Math.floor(im.naturalWidth / tw), down = Math.floor(im.naturalHeight / th);
        // At the tiles' own pixels, no more than 4,096 a side.
        const k = Math.min(1, 4096 / (cols * tw), 4096 / (rows * th));
        const c = document.createElement("canvas");
        c.width = Math.max(1, Math.round(cols * tw * k));
        c.height = Math.max(1, Math.round(rows * th * k));
        const g = c.getContext("2d");
        if (!g || across < 1) return;
        g.imageSmoothingEnabled = !!o.smooth;
        for (let i = 0; i < cols * rows; i++) {
          const t = cells[i];
          if (typeof t !== "number" || t < 0) continue;
          const sx = (t % across) * tw, sy = Math.floor(t / across) * th;
          if (Math.floor(t / across) >= down) continue;
          const x = Math.round((i % cols) * tw * k), y = Math.round(Math.floor(i / cols) * th * k);
          const x2 = Math.round(((i % cols) + 1) * tw * k), y2 = Math.round((Math.floor(i / cols) + 1) * th * k);
          g.drawImage(im, sx, sy, tw, th, x, y, x2 - x, y2 - y);
        }
        const url = c.toDataURL("image/png");
        if (maps.size > 16) maps.delete(maps.keys().next().value);
        maps.set(key, url);
        e.setAttribute("href", url);
      });
      return e;
    }
    // An image: part of its picture stretched over its box, or the whole cut to fill it.
    const sharp = o.smooth === false ? "pixelated" : "auto";
    let e;
    if (Array.isArray(o.src) && o.src.length === 4) {
      const [sx, sy, sw, sh] = o.src;
      e = svgEl("svg", { ...box, viewBox: `${sx} ${sy} ${Math.max(sw, 0.001)} ${Math.max(sh, 0.001)}`, preserveAspectRatio: "none" });
      e.style.overflow = "hidden";
      const im = svgEl("image", { href, x: 0, y: 0 });
      im.style.imageRendering = sharp;
      // At its own size, which the instance says of one it kept, or once it's loaded.
      if (o.iw > 0 && o.ih > 0) {
        im.setAttribute("width", o.iw);
        im.setAttribute("height", o.ih);
      } else {
        loadSheet(href, (p) => {
          im.setAttribute("width", p.naturalWidth);
          im.setAttribute("height", p.naturalHeight);
        });
      }
      e.appendChild(im);
    } else {
      e = svgEl("image", { href, ...box, preserveAspectRatio: "xMidYMid slice" });
      e.style.imageRendering = sharp;
    }
    if (o.flip === "x" || o.flip === "y" || o.flip === "xy") {
      const fx = o.flip.includes("x"), fy = o.flip.includes("y");
      const g = svgEl("g", { transform: `matrix(${fx ? -1 : 1} 0 0 ${fy ? -1 : 1} ${fx ? 2 * box.x + box.width : 0} ${fy ? 2 * box.y + box.height : 0})` });
      g.appendChild(e);
      return g;
    }
    return e;
  }

  function pathD(d) {
    if (!Array.isArray(d)) return "";
    const n = (x) => (typeof x === "number" && isFinite(x) ? +x.toFixed(3) : 0);
    return d
      .map((c) => {
        if (!Array.isArray(c) || !/^[MLCQZ]$/.test(c[0])) return "";
        return c[0] + c.slice(1).map(n).join(" ");
      })
      .join("");
  }

  function table(n, s, cx) {
    const el = div();
    const cols = Math.max(1, Math.floor(n.cols) || 1);
    el.style.display = "grid";
    // With each column's least width, it's at least as wide as they add up to,
    // and scrolls sideways when that's wider than it has, so words stay whole.
    const mins = n.scroll === "x" && Array.isArray(n.mins) ? n.mins : null;
    el.style.gridTemplateColumns = mins ? Array.from({ length: cols }, (_, i) => `minmax(${Math.max(0, Number(mins[i]) || 0)}px, 1fr)`).join(" ") : `repeat(${cols}, minmax(0, 1fr))`;
    apply(el, decls(s, cx));
    if (mins) el.style.overflowX = "auto";
    el.setAttribute("role", "table");
    // A table the person changes: its cells' fields, in order, for the keys.
    const edits = n.edit && typeof n.edit === "object" ? { press: typeof n.edit.handler === "string" ? { handler: n.edit.handler } : { action: "rows" }, cells: [] } : null;
    let y = 0;
    for (const r of Array.isArray(n.rows) ? n.rows : []) {
      const row = div();
      row.style.display = "contents";
      row.setAttribute("role", "row");
      let x = 0;
      for (const cell of (r && r.cells) || []) {
        const c = div();
        c.style.display = "flex";
        c.style.flexDirection = "column";
        c.style.minWidth = "0";
        apply(c, decls(cell.s, cx));
        if (cell.span > 1) c.style.gridColumn = `span ${Math.floor(cell.span)}`;
        if (cell.rowspan > 1) c.style.gridRow = `span ${Math.floor(cell.rowspan)}`;
        if (cell.align) c.style.textAlign = cell.align;
        c.setAttribute("role", cell.head || r.head ? "columnheader" : "cell");
        for (const k of Array.isArray(cell.c) ? cell.c : []) {
          const field = edits && k && typeof k === "object" && k.edit && typeof k.edit.field === "string";
          c.appendChild(field ? cellField(k, cell.s || {}, edits, x, y, cx) : node(k, cx));
          const line = errorLine(k, cx);
          if (line) c.appendChild(line);
        }
        row.appendChild(c);
        x += 1;
      }
      el.appendChild(row);
      y += 1;
    }
    if (edits) cx.after.push(() => reopen(edits, cx));
    return el;
  }

  // A cell's field (docs/weft-ir.md, "Tables"): drawn as the cell's words until it's
  // pressed, then the field, written when the person leaves it or presses Enter. Tab
  // and Shift+Tab move across, Enter and the arrows down and up, and Escape puts the
  // cell back. A check box is a check box, written as it's ticked.
  function cellField(k, cs, edits, x, y, cx) {
    const kind = k.t === "select" ? "select" : typeof k.kind === "string" ? k.kind : "text";
    const start = k.value === undefined ? null : k.value;
    const send = (v) => emit(cx, edits.press, v, k.id);
    if (kind === "checkbox") {
      const f = document.createElement("input");
      f.type = "checkbox";
      f.checked = start === true;
      f.style.cssText = "width:16px;height:16px;margin:0;accent-color:var(--weft-accent);cursor:pointer";
      if (typeof k.label === "string") f.setAttribute("aria-label", k.label);
      f.setAttribute("data-weft", String(k.id || ""));
      f.addEventListener("change", () => {
        cleared(k.id, cx);
        send(f.checked);
      });
      return f;
    }
    const options = (Array.isArray(k.options) ? k.options : []).filter((o) => o && typeof o === "object");
    const words = (v) => {
      if (kind === "select") {
        const o = options.find((o) => String(o.value) === String(v));
        return o ? String(o.label ?? o.value) : said(v);
      }
      return said(v);
    };
    const el = div("weft-cell");
    el.tabIndex = 0;
    el.setAttribute("data-weft", String(k.id || ""));
    el.setAttribute("role", "button");
    if (cs.talign === "right") el.style.justifyContent = "flex-end";
    const show = (v) => {
      el.replaceChildren();
      const t = document.createElement("span");
      t.style.cssText = "min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap";
      const w = words(v);
      if (w) t.textContent = w;
      else if (typeof k.placeholder === "string") {
        t.textContent = k.placeholder;
        t.style.color = "var(--ink-3)";
      }
      el.appendChild(t);
    };
    show(start);
    let open = false;
    const at = { id: k.id, x, y, el };
    edits.cells.push(at);
    // What's typed, as the field's value: a number's as a number when it is one.
    const valueOf = (typed) => {
      if (kind !== "number") return typed;
      const t = String(typed).trim().replace(",", ".");
      if (t === "") return null;
      return isFinite(Number(t)) ? Number(t) : typed;
    };
    const go = (typed) => {
      if (open) return;
      open = true;
      const f = kind === "select" ? document.createElement("select") : document.createElement("input");
      f.className = "weft-field";
      f.style.cssText = "height:22px;width:100%";
      if (cs.talign === "right") f.style.textAlign = "right";
      if (kind === "select") {
        for (const o of options) {
          const op = document.createElement("option");
          op.value = String(o.value);
          op.textContent = String(o.label ?? o.value);
          f.appendChild(op);
        }
      } else {
        f.type = FIELD[kind] || "text";
        for (const a of ["min", "max", "step"]) if (k[a] !== undefined && k[a] !== null) f.setAttribute(a, String(k[a]));
        if (typeof k.placeholder === "string") f.placeholder = k.placeholder;
      }
      f.value = typed !== null ? typed : start === null ? "" : String(start);
      if (typeof k.label === "string") f.setAttribute("aria-label", k.label);
      cx.state.cell = { id: k.id, typed: f.value };
      let done = false;
      const close = (keep, then) => {
        if (done) return;
        done = true;
        open = false;
        if (cx.state.cell && cx.state.cell.id === k.id) cx.state.cell = null;
        const v = kind === "select" ? (options.find((o) => String(o.value) === f.value) || {}).value : valueOf(f.value);
        const changed = keep && String(v ?? "") !== String(start ?? "");
        show(changed ? v : start);
        if (changed && !(k.edit.row === null && (v === null || v === ""))) {
          cleared(k.id, cx);
          send(v);
        }
        if (then) then();
        else el.focus({ preventScroll: true });
      };
      f.addEventListener("input", () => {
        if (cx.state.cell && cx.state.cell.id === k.id) cx.state.cell.typed = f.value;
      });
      // A choice is written once it's picked.
      if (kind === "select") f.addEventListener("change", () => close(true));
      f.addEventListener("blur", () => close(true, () => {}));
      f.addEventListener("keydown", (e) => {
        const to = (dx, dy) => () => move(edits, at, dx, dy, true);
        if (e.key === "Escape") close(false);
        else if (e.key === "Enter") close(true, to(0, e.shiftKey ? -1 : 1));
        else if (e.key === "Tab") close(true, to(e.shiftKey ? -1 : 1, 0));
        else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && kind !== "select") close(true, to(0, e.key === "ArrowDown" ? 1 : -1));
        else return;
        e.preventDefault();
        e.stopPropagation();
      });
      el.replaceChildren(f);
      f.focus({ preventScroll: true });
      if (f.select && typed === null) f.select();
    };
    el.addEventListener("click", () => go(null));
    el.addEventListener("keydown", (e) => {
      if (open) return;
      if (e.key === "Enter" || e.key === "F2") go(null);
      else if (e.key === "ArrowDown" || e.key === "ArrowUp") move(edits, at, 0, e.key === "ArrowDown" ? 1 : -1, false);
      else if (e.key === "ArrowRight" || e.key === "ArrowLeft") move(edits, at, e.key === "ArrowRight" ? 1 : -1, 0, false);
      else return;
      e.preventDefault();
    });
    at.reopen = (typed) => go(typed);
    return el;
  }

  // The next cell from `at` across (dx) or down (dy), opened or only focused.
  function move(edits, at, dx, dy, opening) {
    const cells = edits.cells;
    const i = cells.indexOf(at);
    let next = null;
    if (dx) next = cells[i + dx] || null;
    else {
      const below = cells.filter((c) => (dy > 0 ? c.y > at.y : c.y < at.y) && c.x === at.x);
      next = dy > 0 ? below[0] || null : below[below.length - 1] || null;
    }
    if (!next) return at.el.focus({ preventScroll: true });
    if (opening && next.reopen) next.reopen(null);
    else next.el.focus({ preventScroll: true });
  }

  // A cell the person was in when the view was drawn again opens again, with what
  // they'd typed.
  function reopen(edits, cx) {
    const c = cx.state.cell;
    if (!c) return;
    const at = edits.cells.find((x) => x.id === c.id);
    if (at && at.reopen) at.reopen(c.typed);
  }

  // What a field's handler hears as it changes, or, for a field a view keeps, what the
  // instance is sent to keep: text at most every 50 ms. A field kept through a redraw
  // (transplant) sends to the handler the newest tree names, and nothing once it names none.
  function onChange(n, cx) {
    cx.state.fields[n.id] = typeof n.on === "string" && n.on ? n.on : null;
    let timer = 0, last = 0;
    return (value, now) => {
      cx.state.values[n.id] = value;
      cleared(n.id, cx);
      const press = typeof n.on === "string" && n.on ? { handler: n.on } : typeof n.keep === "string" && n.keep ? { keep: n.keep } : null;
      if (!press) return;
      const send = () => {
        last = Date.now();
        timer = 0;
        if (press.handler) {
          const h = cx.state.fields[n.id];
          if (h === null) return;
          if (typeof h === "string") press.handler = h;
        }
        emit(cx.state.cx || cx, press, cx.state.values[n.id], n.id);
      };
      clearTimeout(timer);
      if (now || Date.now() - last >= 50) send();
      else timer = setTimeout(send, 50 - (Date.now() - last));
    };
  }

  // A field's words after a refused send (weft.invalid), under it, and the field
  // marked for its `invalid:` variant; both go once it changes.
  function errorOf(n, cx) {
    const e = cx.state.errors;
    return e && typeof e[n.id] === "string" && e[n.id] ? e[n.id] : "";
  }

  function errorLine(n, cx) {
    const words = n && (n.t === "input" || n.t === "select" || n.t === "toggle") ? errorOf(n, cx) : "";
    if (!words) return null;
    const line = div();
    line.setAttribute("data-weft-error", String(n.id));
    line.setAttribute("role", "alert");
    line.style.cssText = "display:flex;align-items:center;column-gap:5px;font-size:12px;line-height:1.3;color:var(--bad)";
    const svg = svgEl("svg", { viewBox: "0 0 24 24", "aria-hidden": "true" });
    svg.style.cssText = "flex:none;width:13px;height:13px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round";
    for (const d of ["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20z", "M12 8v4", "M12 16h.01"]) svg.appendChild(svgEl("path", { d }));
    const label = document.createElement("span");
    label.textContent = words;
    line.append(svg, label);
    return line;
  }

  function cleared(id, cx) {
    const e = cx.state.errors;
    if (!e || !(id in e)) return;
    delete e[id];
    const sel = cssId(id);
    cx.container.querySelector(`[data-weft="${sel}"][data-invalid]`)?.removeAttribute("data-invalid");
    cx.container.querySelector(`[data-weft-error="${sel}"]`)?.remove();
  }

  // The browser's own field for each kind.
  const FIELD = { number: "number", range: "range", checkbox: "checkbox", color: "color", search: "search", date: "date", time: "time", datetime: "datetime-local", month: "month", email: "email", tel: "tel", url: "url" };

  function input(n, s, cx) {
    if (n.kind === "file") return fileField(n, s, cx);
    const el = div();
    el.style.display = "flex";
    el.style.alignItems = "center";
    const plain = (!n.s || !Object.keys(n.s).length) && !/^(checkbox|range|color)$/.test(n.kind);
    if (plain) {
      apply(el, [["height", "34px"], ["padding", "0 12px"], ["border", "1px solid var(--line-strong)"], ["border-radius", "8px"], ["background", "var(--bg)"], ["font-size", "13px"]]);
      el.setAttribute("data-weft-plain", "");
    }
    apply(el, decls(s, cx));
    const kind = typeof n.kind === "string" ? n.kind : "text";
    const changed = onChange(n, cx);
    if (kind === "date" && n.range === true) return dates(n, el, cx, changed);
    const now = n.id in cx.state.values ? cx.state.values[n.id] : kind === "checkbox" ? n.value === true || n.value === "true" : n.value === undefined || n.value === null ? "" : String(n.value);
    let f;
    // A check box's words, after it.
    let words = null;
    if (kind === "area") {
      f = document.createElement("textarea");
      f.rows = n.rows > 0 ? n.rows : 3;
      f.style.resize = "vertical";
      f.style.height = "auto";
      f.style.paddingBlock = "8px";
      el.style.alignItems = "stretch";
    } else {
      f = document.createElement("input");
      f.type = FIELD[kind] || "text";
      // A date's, a time's and a month's are ISO, and a time's step is in seconds, as
      // the browser's own pickers take them.
      for (const k of ["min", "max", "step"]) if (n[k] !== undefined && n[k] !== null) f.setAttribute(k, String(n[k]));
    }
    f.className = "weft-field";
    if (n.name) f.name = n.name;
    const hint = typeof n.placeholder === "string" && n.placeholder ? n.placeholder : "";
    if (hint && kind !== "checkbox" && kind !== "range" && kind !== "color") f.placeholder = hint;
    if (typeof n.label === "string") f.setAttribute("aria-label", n.label);
    if (kind === "checkbox") {
      f.checked = now === true;
      f.style.cssText = "width:16px;height:16px;margin:0;accent-color:var(--weft-accent)";
      if (f.checked) el.setAttribute("data-checked", "");
      f.addEventListener("change", () => {
        el.toggleAttribute("data-checked", f.checked);
        changed(f.checked, true);
      });
      // Its words beside it, as a switch has them: the box on their first line, and a
      // press on them ticks it.
      if (Array.isArray(n.runs) && n.runs.length) {
        apply(el, [["align-items", "flex-start"], ["column-gap", "10px"]]);
        f.style.marginTop = "max(0px,calc((1lh - 16px) / 2))";
        f.style.flex = "none";
        words = document.createElement("span");
        words.style.cssText = "flex:1;min-width:0;cursor:pointer";
        runs(n.runs, words);
        words.addEventListener("click", () => {
          if (f.disabled) return;
          f.checked = !f.checked;
          f.dispatchEvent(new Event("change"));
        });
        if (typeof n.label !== "string") f.setAttribute("aria-label", words.textContent);
      }
    } else {
      f.value = String(now);
      if (kind === "range") {
        f.style.accentColor = "var(--weft-accent)";
        f.addEventListener("pointerdown", () => hold(cx.state, n.id));
      }
      if (kind === "color") f.style.cssText = "width:28px;height:24px;padding:0;border:0;background:none";
      // A slider's logic hears it as it slides, at most every 50 ms and always where it
      // was left; a colour as it's picked.
      f.addEventListener("input", () => changed(f.value, kind === "color"));
    }
    el.appendChild(f);
    if (words) el.appendChild(words);
    // An answered form's field holds what was sent, and can't change (docs/weft-ir.md, "Pressing").
    if (n.disabled === true) {
      f.disabled = true;
      // Its words read as they were sent, not greyed as a browser greys a field.
      f.style.cssText += ";opacity:1;color:inherit;-webkit-text-fill-color:currentColor;cursor:default";
      el.setAttribute("data-disabled", "");
    }
    return el;
  }

  // A date range: the browser's date field for each end, its value {from, to}.
  function dates(n, el, cx, changed) {
    const given = n.id in cx.state.values ? cx.state.values[n.id] : n.value;
    let now = { from: String((given && given.from) || ""), to: String((given && given.to) || "") };
    el.style.columnGap = "8px";
    const end = (k) => {
      const f = document.createElement("input");
      f.type = "date";
      f.className = "weft-field";
      f.style.width = "auto";
      f.style.flex = "1 1 0";
      for (const a of ["min", "max", "step"]) if (n[a] !== undefined && n[a] !== null) f.setAttribute(a, String(n[a]));
      f.value = now[k];
      f.setAttribute("aria-label", (typeof n.label === "string" ? n.label + ", " : "") + (k === "from" ? "from" : "to"));
      f.addEventListener("input", () => {
        now = Object.assign({}, now, { [k]: f.value });
        // The end can't be picked before the start.
        if (k === "from") to.min = f.value || (n.min ? String(n.min) : "");
        changed(now, true);
      });
      if (n.disabled === true) {
        f.disabled = true;
        f.style.cssText += ";opacity:1;color:inherit;-webkit-text-fill-color:currentColor;cursor:default";
      }
      return f;
    };
    const from = end("from");
    const to = end("to");
    if (now.from) to.min = now.from;
    const dash = document.createElement("span");
    dash.textContent = "–";
    dash.style.color = "var(--ink-3)";
    el.append(from, dash, to);
    if (n.disabled === true) el.setAttribute("data-disabled", "");
    return el;
  }

  // Radio and check lists: a column of choices, one picked (its value the option's,
  // or null) or several (a list), each with the mark the app's check box has.
  function choices(n, s, cx, options) {
    const el = div();
    apply(el, [["display", "flex"], ["flex-direction", "column"], ["row-gap", "8px"]]);
    apply(el, decls(s, cx));
    const many = n.style === "checks";
    const changed = onChange(n, cx);
    const given = n.id in cx.state.values ? cx.state.values[n.id] : n.value;
    let picked = many ? (Array.isArray(given) ? given.slice() : []) : given === undefined ? null : given;
    const same = (a, b) => a !== null && a !== undefined && String(a) === String(b);
    el.setAttribute("role", many ? "group" : "radiogroup");
    if (n.label) el.setAttribute("aria-label", n.label);
    const rows = options.map((o) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "weft-b";
      b.setAttribute("role", many ? "checkbox" : "radio");
      b.style.cssText = "display:flex;align-items:flex-start;column-gap:10px;text-align:left;min-width:0";
      // Its mark on the first line of its words, which wrap under themselves.
      const mark = document.createElement("span");
      mark.style.cssText = `flex:none;display:grid;place-items:center;width:16px;height:16px;margin-top:max(0px,calc((1lh - 16px) / 2));border-radius:${many ? "4px" : "50%"};color:var(--bg)`;
      const label = document.createElement("span");
      label.style.cssText = "flex:1;min-width:0";
      label.textContent = o.label;
      b.append(mark, label);
      b.addEventListener("click", () => {
        if (n.disabled === true) return;
        if (many) {
          const on = picked.some((x) => same(x, o.raw));
          picked = options.filter((x) => (x === o ? !on : picked.some((p) => same(p, x.raw)))).map((x) => x.raw);
        } else picked = o.raw;
        paint();
        changed(many ? picked.slice() : picked, true);
      });
      el.appendChild(b);
      return { b, mark, o };
    });
    const paint = () => {
      for (const { b, mark, o } of rows) {
        const on = many ? picked.some((x) => same(x, o.raw)) : same(picked, o.raw);
        b.setAttribute("aria-checked", String(on));
        if (many) {
          mark.style.border = on ? "0" : "1px solid var(--line-strong)";
          mark.style.background = on ? "var(--weft-accent)" : "var(--bg)";
          mark.replaceChildren();
          if (on) {
            const svg = svgEl("svg", { viewBox: "0 0 24 24", "aria-hidden": "true" });
            svg.style.cssText = "width:12px;height:12px;fill:none;stroke:currentColor;stroke-width:3;stroke-linecap:round;stroke-linejoin:round";
            svg.appendChild(svgEl("path", { d: "M20 6L9 17l-5-5" }));
            mark.appendChild(svg);
          }
        } else {
          // Picked: the accent with a dot of the page in it.
          mark.style.border = on ? "5px solid var(--weft-accent)" : "1px solid var(--line-strong)";
          mark.style.background = "var(--bg)";
        }
      }
    };
    paint();
    if (n.disabled === true) {
      for (const { b } of rows) {
        b.disabled = true;
        b.style.cursor = "default";
      }
      el.setAttribute("data-disabled", "");
    }
    return el;
  }

  function select(n, s, cx) {
    const options = (Array.isArray(n.options) ? n.options : []).filter((o) => o && typeof o === "object").map((o) => ({ raw: o.value ?? null, value: String(o.value ?? ""), label: String(o.label ?? o.value ?? "") }));
    if (n.style === "radio" || n.style === "checks") return choices(n, s, cx, options);
    const el = div();
    const changed = onChange(n, cx);
    let now = n.id in cx.state.values ? cx.state.values[n.id] : String(n.value ?? "");
    if (n.style === "segmented" || options.length <= 1) {
      // The app's own segments, as settings has them, on its track.
      apply(el, [["display", "flex"], ["flex-direction", "row"], ["padding", "2px"], ["gap", "2px"], ["border-radius", "12px"], ["background", "var(--raised-2)"], ["width", "100%"]]);
      apply(el, decls(s, cx));
      el.setAttribute("role", "radiogroup");
      if (n.label) el.setAttribute("aria-label", n.label);
      const segs = options.map((o) => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = "weft-b weft-seg";
        b.setAttribute("role", "radio");
        b.textContent = o.label;
        b.style.cssText = "flex:1 1 0;display:flex;align-items:center;justify-content:center;height:26px;padding:0 12px;border-radius:10px;font-size:var(--size-small,14px);min-width:0;white-space:nowrap";
        b.addEventListener("click", () => {
          now = o.value;
          paintSegs();
          changed(now, true);
        });
        el.appendChild(b);
        return b;
      });
      const paintSegs = () =>
        segs.forEach((b, i) => {
          const on = options[i].value === now;
          b.setAttribute("aria-checked", String(on));
          b.style.background = on ? (cx.dark ? "var(--line-strong)" : "var(--bg)") : "transparent";
          b.style.color = on ? "var(--ink)" : "var(--ink-2)";
          b.style.fontWeight = on ? "500" : "400";
          b.style.boxShadow = on ? "0 1px 2px rgba(0,0,0,.06)" : "none";
        });
      paintSegs();
      if (n.disabled === true) {
        for (const b of segs) b.disabled = true;
        el.setAttribute("data-disabled", "");
      }
      return el;
    }
    el.style.display = "flex";
    el.style.flexDirection = "column";
    // With no style of its own, a field's box, as an input has and the apps draw one.
    if (!n.s || !Object.keys(n.s).length) apply(el, [["height", "34px"], ["padding", "0 12px"], ["border", "1px solid var(--line-strong)"], ["border-radius", "8px"], ["background", "var(--bg)"], ["font-size", "13px"]]);
    apply(el, decls(s, cx));
    const wrap = div();
    wrap.style.cssText = "position:relative;display:flex;align-items:center;flex:1 1 auto;min-height:0";
    const sel = document.createElement("select");
    sel.className = "weft-field";
    // The node's own style is the field's box (its border, padding and height), so the
    // select inside only fills it.
    sel.style.cssText = "appearance:none;-webkit-appearance:none;height:100%;padding:0 22px 0 0;border:0;border-radius:0;background:transparent;color:inherit;font:inherit;cursor:pointer;width:100%";
    if (n.name) sel.name = n.name;
    if (n.label) sel.setAttribute("aria-label", n.label);
    for (const o of options) {
      const op = document.createElement("option");
      op.value = o.value;
      op.textContent = o.label;
      sel.appendChild(op);
    }
    sel.value = now;
    sel.addEventListener("change", () => changed(sel.value, true));
    if (n.disabled === true) {
      sel.disabled = true;
      sel.style.cursor = "default";
      el.setAttribute("data-disabled", "");
    }
    const chev = chevron("down");
    chev.style.cssText = "position:absolute;right:0;width:14px;height:14px;pointer-events:none;color:var(--ink-3)";
    wrap.append(sel, chev);
    el.appendChild(wrap);
    return el;
  }

  function chevron(which) {
    const svg = svgEl("svg", { viewBox: "0 0 24 24", "aria-hidden": "true" });
    const p = svgEl("path", { d: CHEVRON[which] });
    p.style.cssText = "fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round";
    svg.appendChild(p);
    return svg;
  }

  // A switch with its words beside it, wrapping under themselves, the switch on their
  // first line unless its classes line them up otherwise; a press on the words flips it.
  function toggle(n, s, cx) {
    const el = div();
    apply(el, [["display", "flex"], ["flex-direction", "row"], ["align-items", "flex-start"], ["column-gap", "10px"]]);
    apply(el, decls(s, cx));
    const changed = onChange(n, cx);
    let on = n.id in cx.state.values ? cx.state.values[n.id] === true : n.value === true;
    // The app's own switch, as settings has it.
    const sw = document.createElement("button");
    sw.type = "button";
    sw.className = "weft-b";
    sw.setAttribute("role", "switch");
    sw.style.cssText = "position:relative;flex:none;width:38px;height:22px;margin-top:max(0px,calc((1lh - 22px) / 2));border-radius:12px;transition:background-color .15s";
    const knob = div();
    knob.style.cssText = "position:absolute;top:3px;width:16px;height:16px;border-radius:50%;box-shadow:0 1px 2px rgba(0,0,0,.15);transition:left .15s,background-color .15s";
    sw.appendChild(knob);
    const show = () => {
      sw.setAttribute("aria-checked", String(on));
      sw.style.background = on ? "var(--button)" : "var(--line-strong)";
      knob.style.left = on ? "19px" : "3px";
      knob.style.background = on ? "var(--button-ink)" : "var(--bg)";
      el.toggleAttribute("data-checked", on);
    };
    const flip = () => {
      if (n.disabled === true) return;
      on = !on;
      show();
      changed(on, true);
    };
    sw.addEventListener("click", flip);
    el.appendChild(sw);
    if (Array.isArray(n.runs) && n.runs.length) {
      const label = document.createElement("span");
      label.style.cssText = "flex:1;min-width:0;cursor:pointer";
      runs(n.runs, label);
      label.addEventListener("click", flip);
      el.appendChild(label);
      if (!n.label) sw.setAttribute("aria-label", label.textContent);
    }
    show();
    if (n.disabled === true) {
      sw.disabled = true;
      sw.style.cursor = "default";
      el.querySelector("span")?.style.setProperty("cursor", "default");
      el.setAttribute("data-disabled", "");
    }
    return el;
  }

  function tabs(n, s, cx) {
    const el = div();
    el.style.display = "flex";
    el.style.flexDirection = "column";
    apply(el, decls(s, cx));
    const titles = Array.isArray(n.titles) ? n.titles.map(String) : [];
    const bar = div();
    bar.setAttribute("role", "tablist");
    bar.style.cssText = "display:flex;flex-wrap:wrap;align-self:flex-start;max-width:100%;gap:2px;padding:2px;border-radius:12px;background:var(--raised-2)";
    const panels = kids(n).map((k) => {
      const p = div();
      p.setAttribute("role", "tabpanel");
      p.appendChild(node(k, cx));
      return p;
    });
    const picked = () => (n.id in cx.state.picked ? cx.state.picked[n.id] : Math.max(0, Math.floor(n.picked) || 0));
    const buttons = titles.map((t, i) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "weft-b weft-tab";
      b.setAttribute("role", "tab");
      b.textContent = t;
      b.style.cssText = "padding:0 10px;min-height:26px;border-radius:10px;font-size:13px;transition:color .15s";
      b.addEventListener("click", () => {
        cx.state.picked[n.id] = i;
        show();
      });
      bar.appendChild(b);
      return b;
    });
    const show = () => {
      const now = picked();
      buttons.forEach((b, i) => {
        const on = i === now;
        b.setAttribute("aria-selected", String(on));
        b.tabIndex = on ? 0 : -1;
        b.style.color = on ? "var(--ink)" : "var(--ink-2)";
        b.style.fontWeight = on ? "500" : "400";
        b.style.background = on ? (cx.dark ? "var(--line-strong)" : "var(--bg)") : "transparent";
        b.style.boxShadow = on ? "0 1px 2px rgba(0,0,0,.06)" : "none";
      });
      panels.forEach((p, i) => (p.style.display = i === now ? "contents" : "none"));
    };
    el.appendChild(bar);
    panels.forEach((p) => el.appendChild(p));
    show();
    return el;
  }

  function details(n, s, cx) {
    const el = div();
    apply(el, [["display", "flex"], ["flex-direction", "column"], ["row-gap", "8px"]]);
    apply(el, decls(s, cx));
    const head = document.createElement("button");
    head.type = "button";
    head.className = "weft-b";
    head.style.cssText = "display:flex;align-items:center;column-gap:6px;font-weight:500;align-self:flex-start";
    const mark = div();
    mark.style.cssText = "width:12px;height:12px;flex:none;color:var(--ink-3)";
    const label = document.createElement("span");
    runs(n.summary, label);
    head.append(mark, label);
    const body = div();
    for (const k of kids(n)) body.appendChild(node(k, cx));
    const show = () => {
      const open = n.id in cx.state.open ? cx.state.open[n.id] : n.open === true;
      head.setAttribute("aria-expanded", String(open));
      el.toggleAttribute("data-open", open);
      mark.replaceChildren(chevron(open ? "down" : "right"));
      body.style.display = open ? "contents" : "none";
    };
    head.addEventListener("click", () => {
      cx.state.open[n.id] = !(n.id in cx.state.open ? cx.state.open[n.id] : n.open === true);
      show();
    });
    el.append(head, body);
    show();
    return el;
  }

  function progress(n, s, cx) {
    const el = div();
    el.style.display = "block";
    apply(el, [["height", "6px"], ["width", "100%"], ["border-radius", "9999px"], ["background", "var(--raised-2)"]]);
    apply(el, decls(s, cx));
    el.style.overflow = "hidden";
    const v = Math.max(0, Math.min(1, +n.value || 0));
    el.setAttribute("role", "progressbar");
    el.setAttribute("aria-valuenow", String(Math.round(v * 100)));
    el.setAttribute("aria-valuemin", "0");
    el.setAttribute("aria-valuemax", "100");
    const bar = div();
    bar.style.cssText = `height:100%;width:${v * 100}%;border-radius:9999px;background:${color(n.color) || "var(--weft-accent)"}`;
    el.appendChild(bar);
    return el;
  }

  function ring(n, s, cx) {
    const el = div();
    const size = typeof n.size === "number" ? n.size : 64;
    const w = typeof n.width === "number" ? n.width : 6;
    apply(el, decls(s, cx));
    apply(el, [["position", "relative"], ["flex", "none"], ["width", size + "px"], ["height", size + "px"], ["display", "block"]]);
    const v = Math.max(0, Math.min(1, +n.value || 0));
    const r = (size - w) / 2;
    const svg = svgEl("svg", { width: size, height: size, viewBox: `0 0 ${size} ${size}`, "aria-hidden": "true" });
    svg.style.cssText = "position:absolute;inset:0;display:block";
    const back = svgEl("circle", { cx: size / 2, cy: size / 2, r });
    back.style.cssText = `fill:none;stroke:var(--raised-2);stroke-width:${w}`;
    svg.appendChild(back);
    if (v > 0) {
      const arc = svgEl("circle", { cx: size / 2, cy: size / 2, r, pathLength: 100, transform: `rotate(-90 ${size / 2} ${size / 2})` });
      arc.style.cssText = `fill:none;stroke:${color(n.color) || "var(--weft-accent)"};stroke-width:${w};stroke-dasharray:${v * 100} 100`;
      svg.appendChild(arc);
    }
    const mid = div();
    mid.style.cssText = "position:absolute;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center";
    for (const k of kids(n)) mid.appendChild(node(k, cx));
    el.append(svg, mid);
    el.setAttribute("role", "progressbar");
    el.setAttribute("aria-valuenow", String(Math.round(v * 100)));
    // The room inside its stroke, which the lint holds what's in its middle to.
    el.setAttribute("data-weft-inside", String(Math.max(0, size - 2 * w)));
    return el;
  }

  function code(n, s, cx) {
    const el = div();
    apply(el, [["display", "block"], ["background", "var(--raised)"], ["padding", "12px"], ["border-radius", "8px"], ["overflow-x", "auto"]]);
    apply(el, decls(s, cx));
    el.style.fontFamily = "var(--font-mono, monospace)";
    el.style.fontSize = "12.5px";
    el.style.whiteSpace = "pre";
    el.textContent = typeof n.text === "string" ? n.text : "";
    if (typeof n.lang === "string") el.setAttribute("data-lang", n.lang);
    return el;
  }

  function md(n, s, cx) {
    const el = div("weft-md");
    el.style.display = "block";
    apply(el, decls(s, cx));
    el.innerHTML = markdown(typeof n.text === "string" ? n.text : "");
    for (const a of el.querySelectorAll("a")) {
      a.target = "_blank";
      a.rel = "noopener noreferrer";
    }
    return el;
  }

  function web(n, s, cx) {
    const el = div();
    apply(el, [["display", "block"], ["width", "100%"], ["height", "320px"], ["border-radius", "10px"], ["overflow", "hidden"]]);
    apply(el, decls(s, cx));
    if (typeof n.html === "string") {
      const f = document.createElement("iframe");
      f.setAttribute("sandbox", "allow-scripts");
      f.srcdoc = n.html;
      f.title = typeof n.label === "string" ? n.label : "Page";
      f.style.cssText = "display:block;width:100%;height:100%;border:0;background:transparent";
      el.appendChild(f);
    } else {
      apply(el, [["display", "flex"], ["align-items", "center"], ["justify-content", "center"], ["background", "var(--raised-2)"], ["color", "var(--ink-2)"], ["font-size", "12px"]]);
      el.textContent = "Page";
    }
    return el;
  }

  function other(n, s, cx) {
    const el = div();
    el.style.display = "flex";
    el.style.flexDirection = "column";
    apply(el, decls(s, cx));
    return el;
  }

  // ---- Maps (docs/weft-ir.md, "Maps"): the basemap's vector tiles drawn into a canvas in
  // Protomaps' grayscale flavour, or its dark one in the dark, each tile once at its zoom
  // and kept; the view's area, route and markers over them. Panning and zooming are the
  // page's: a drag, Ctrl or ⌘ with the wheel or a pinch, a double press. The world is 512
  // pixels wide at zoom 0, as Protomaps' styles have it. opts.tiles is where the tiles
  // are, `{z}/{x}/{y}` filled in; loom.rip's otherwise.

  const TILES = "https://tiles.loom.rip/v4/{z}/{x}/{y}.mvt";
  const TILE_ZOOM_MOST = 15;
  const MAP_ZOOM_MOST = 18;
  const MAP_PAD = [48, 60, 24, 60];
  const FLAVORS = {
    light: { background: "#a3a3a3", earth: "#cccccc", park: "#c2c2c2", wood: "#c2c2c2", scrub: "#c2c2c2", glacier: "#d2d2d2", sand: "#d2d2d2", zoo: "#c7c7c7", hospital: "#d0d0d0", industrial: "#c6c6c6", school: "#d0d0d0", beach: "#d2d2d2", aerodrome: "#c9c9c9", pedestrian: "#c4c4c4", pier: "#b8b8b8", water: "#a3a3a3", buildings: "#e0e0e0", other: "#e0e0e0", minor: "#ebebeb", link: "#ebebeb", major: "#ebebeb", highway: "#ebebeb", casing: "#cccccc", railway: "#f5f5f5", boundaries: "#5c5c5c", label: "#474747", halo: "#cccccc", landcover: {} },
    dark: { background: "#34373d", earth: "#1f1f1f", park: "#192a24", wood: "#202121", scrub: "#222323", glacier: "#1c1c1c", sand: "#212123", zoo: "#222323", hospital: "#252424", industrial: "#222222", school: "#262323", beach: "#28282a", aerodrome: "#1e1e1e", pedestrian: "#1e1e1e", pier: "#333333", water: "#31353f", buildings: "#111111", other: "#333333", minor: "#3d3d3d", link: "#3d3d3d", major: "#3d3d3d", highway: "#474747", casing: "#1f1f1f", railway: "#000000", boundaries: "#5b6374", label: "#7a7a7a", halo: "#212121", landcover: { grassland: "#1e291f", barren: "#262624", urban_area: "#1c1c1c", farmland: "#1f2420", glacier: "#2b2b2b", scrub: "#22241e", forest: "#1c2925" } },
  };
  const MAP_TILES = { files: new Map(), pics: new Map(), order: [] };

  function worldOf(lat, lon) {
    const la = (Math.max(-85.05112878, Math.min(85.05112878, lat)) * Math.PI) / 180;
    return [(lon + 180) / 360, (1 - Math.log(Math.tan(la) + 1 / Math.cos(la)) / Math.PI) / 2];
  }

  function worldPx(zoom) {
    return 512 * Math.pow(2, zoom);
  }

  // Where a map starts in a box w × h: its `fit` with room round it, or its centre and zoom.
  function mapStart(n, w, h) {
    const cam = { x: 0.5, y: 0.5, zoom: typeof n.zoom === "number" ? n.zoom : 1, moved: false };
    if (Array.isArray(n.center)) [cam.x, cam.y] = worldOf(n.center[0], n.center[1]);
    if (Array.isArray(n.fit) && n.fit.length === 4) {
      const [x0, y1] = worldOf(n.fit[0], n.fit[1]);
      const [x1, y0] = worldOf(n.fit[2], n.fit[3]);
      const rw = Math.max(32, w - 2 * MAP_PAD[1]), rh = Math.max(32, h - MAP_PAD[0] - MAP_PAD[2]);
      let zoom = 12;
      if (x1 - x0 > 1e-9 || y1 - y0 > 1e-9) zoom = Math.max(0, Math.min(12, Math.log2(rw / (512 * Math.max(x1 - x0, 1e-9))), Math.log2(rh / (512 * Math.max(y1 - y0, 1e-9)))));
      cam.zoom = zoom;
      cam.x = (x0 + x1) / 2;
      cam.y = Math.max(0, Math.min(1, (y0 + y1) / 2 - (MAP_PAD[0] - MAP_PAD[2]) / 2 / worldPx(zoom)));
    }
    return cam;
  }

  // A vector tile's layers (Mapbox Vector Tile 2.1): each feature's kind of shape, what of
  // its properties the styles read, and its parts in the tile's units, 0 to 1.
  function mvt(buf) {
    const b = new Uint8Array(buf);
    const pb = (from, to) => ({ i: from, end: to });
    const varint = (p) => {
      let out = 0, mul = 1;
      for (let k = 0; k < 10; k++) {
        if (p.i >= p.end) throw new Error("short");
        const byte = b[p.i++];
        out += (byte & 0x7f) * mul;
        if (!(byte & 0x80)) return out;
        mul *= 128;
      }
      throw new Error("varint");
    };
    const skip = (p, w) => {
      if (w === 0) varint(p);
      else if (w === 1) p.i += 8;
      else if (w === 2) p.i += varint(p);
      else if (w === 5) p.i += 4;
      else throw new Error("wire");
    };
    const sub = (p) => {
      const n = varint(p);
      const s = pb(p.i, p.i + n);
      p.i += n;
      return s;
    };
    const text = (s) => new TextDecoder().decode(b.subarray(s.i, s.end));
    const packed = (s) => {
      const out = [];
      while (s.i < s.end) out.push(varint(s));
      return out;
    };
    const zz = (n) => (n % 2 ? -(n + 1) / 2 : n / 2);
    const value = (s) => {
      let v = null;
      const dv = new DataView(b.buffer, b.byteOffset);
      while (s.i < s.end) {
        const k = varint(s), f = Math.floor(k / 8), w = k & 7;
        if (f === 1 && w === 2) v = text(sub(s));
        else if (f === 2 && w === 5) { v = dv.getFloat32(s.i, true); s.i += 4; }
        else if (f === 3 && w === 1) { v = dv.getFloat64(s.i, true); s.i += 8; }
        else if ((f === 4 || f === 5) && w === 0) v = varint(s);
        else if (f === 6 && w === 0) v = zz(varint(s));
        else if (f === 7 && w === 0) v = !!varint(s);
        else skip(s, w);
      }
      return v;
    };
    const layers = {};
    const top = pb(0, b.length);
    while (top.i < top.end) {
      const k = varint(top), f = Math.floor(k / 8), w = k & 7;
      if (f !== 3 || w !== 2) { skip(top, w); continue; }
      const l = sub(top);
      let name = "", extent = 4096;
      const keys = [], vals = [], raw = [];
      while (l.i < l.end) {
        const k2 = varint(l), f2 = Math.floor(k2 / 8), w2 = k2 & 7;
        if (f2 === 1 && w2 === 2) name = text(sub(l));
        else if (f2 === 2 && w2 === 2) raw.push(sub(l));
        else if (f2 === 3 && w2 === 2) keys.push(text(sub(l)));
        else if (f2 === 4 && w2 === 2) vals.push(value(sub(l)));
        else if (f2 === 5 && w2 === 0) extent = varint(l) || 4096;
        else skip(l, w2);
      }
      const feats = layers[name] || (layers[name] = []);
      for (const r of raw) {
        const ft = { shape: 0, props: {}, parts: [] };
        let tags = [], geom = [];
        while (r.i < r.end) {
          const k3 = varint(r), f3 = Math.floor(k3 / 8), w3 = k3 & 7;
          if (f3 === 2 && w3 === 2) tags = packed(sub(r));
          else if (f3 === 3 && w3 === 0) ft.shape = varint(r);
          else if (f3 === 4 && w3 === 2) geom = packed(sub(r));
          else skip(r, w3);
        }
        for (let t = 0; t + 1 < tags.length; t += 2) if (keys[tags[t]] !== undefined) ft.props[keys[tags[t]]] = vals[tags[t + 1]];
        let x = 0, y = 0, part = [];
        for (let g = 0; g < geom.length; ) {
          const c = geom[g++], id = c & 7, count = c >> 3;
          if (id === 1 || id === 2) {
            for (let m = 0; m < count && g + 1 < geom.length; m++) {
              x += zz(geom[g++]);
              y += zz(geom[g++]);
              if (ft.shape === 1) ft.parts.push([[x / extent, y / extent]]);
              else {
                if (id === 1 && part.length) { ft.parts.push(part); part = []; }
                part.push([x / extent, y / extent]);
              }
            }
          } else if (id === 7) {
            if (part.length) part.push(part[0]);
            ft.parts.push(part);
            part = [];
          } else break;
        }
        if (part.length) ft.parts.push(part);
        feats.push(ft);
      }
    }
    return layers;
  }

  // MapLibre's exponential interpolation of [zoom, value] stops at z.
  function interp(z, base, stops) {
    if (z <= stops[0][0]) return stops[0][1];
    for (let i = 1; i < stops.length; i++) {
      const [z0, v0] = stops[i - 1], [z1, v1] = stops[i];
      if (z <= z1) {
        const t = base === 1 ? (z - z0) / (z1 - z0) : (Math.pow(base, z - z0) - 1) / (Math.pow(base, z1 - z0) - 1);
        return v0 + (v1 - v0) * t;
      }
    }
    return stops[stops.length - 1][1];
  }

  // A tile drawn `side` pixels square in a flavour, at k pixels a CSS pixel, with the
  // names of its places for the map to place.
  function drawTile(layers, z, side, k, fl) {
    const c = document.createElement("canvas");
    c.width = c.height = side;
    const g = c.getContext("2d");
    g.fillStyle = fl.background;
    g.fillRect(0, 0, side, side);
    const of = (name) => layers[name] || [];
    const path = (f, closed) => {
      g.beginPath();
      for (const part of f.parts) {
        if (!part.length) continue;
        g.moveTo(part[0][0] * side, part[0][1] * side);
        for (let i = 1; i < part.length; i++) g.lineTo(part[i][0] * side, part[i][1] * side);
        if (closed) g.closePath();
      }
    };
    const fill = (f, col, a) => {
      if (f.shape !== 3) return;
      path(f, true);
      g.globalAlpha = a;
      g.fillStyle = col;
      g.fill("nonzero");
      g.globalAlpha = 1;
    };
    const stroke = (f, col, a, w, dash) => {
      if (f.shape !== 2 || w <= 0.05) return;
      path(f, false);
      g.globalAlpha = a;
      g.strokeStyle = col;
      g.lineWidth = w;
      g.lineCap = "round";
      g.lineJoin = "round";
      g.setLineDash(dash || []);
      g.stroke();
      g.setLineDash([]);
      g.globalAlpha = 1;
    };
    for (const f of of("earth")) fill(f, fl.earth, 1);
    if (z <= 7) for (const f of of("landcover")) if (fl.landcover[f.props.kind]) fill(f, fl.landcover[f.props.kind], interp(z, 1, [[5, 1], [7, 0]]));
    const park = interp(z, 1, [[6, 0], [11, 1]]);
    const USE = { national_park: ["park", park], park: ["park", park], cemetery: ["park", park], protected_area: ["park", park], nature_reserve: ["park", park], forest: ["park", park], golf_course: ["park", park], wood: ["wood", park], scrub: ["scrub", park], grassland: ["scrub", park], grass: ["scrub", park], glacier: ["glacier", park], sand: ["sand", park], military: ["zoo", park], naval_base: ["zoo", park], airfield: ["zoo", park], allotments: ["park", 0.7], village_green: ["park", 0.7], playground: ["park", 0.7], hospital: ["hospital", 1], industrial: ["industrial", 1], school: ["school", 1], university: ["school", 1], college: ["school", 1], beach: ["beach", 1], zoo: ["zoo", 1], aerodrome: ["aerodrome", 1], pedestrian: ["pedestrian", 1], dam: ["pedestrian", 1], pier: ["pier", 1] };
    for (const f of of("landuse")) {
      const u = USE[f.props.kind];
      if (u) fill(f, fl[u[0]], u[1]);
    }
    for (const f of of("water")) {
      fill(f, fl.water, 1);
      if (f.props.kind === "river" && z >= 9) stroke(f, fl.water, 1, interp(z, 1.6, [[9, 0], [9.5, 1], [18, 12]]) * k);
      else if (f.props.kind === "stream" && z >= 14) stroke(f, fl.water, 1, 0.5 * k);
    }
    if (z >= 14) for (const f of of("buildings")) fill(f, fl.buildings, 0.5);
    const HIGHWAY = [[3, 0], [6, 1.1], [12, 1.6], [15, 5], [18, 15]];
    const MAJOR = [[6, 0], [12, 1.6], [15, 3], [18, 13]];
    const roads = of("roads");
    if (z < 12) {
      for (const f of roads) {
        if (f.props.is_link) continue;
        const kind = f.props.kind;
        const base = kind === "highway" ? interp(z, 1.6, HIGHWAY) : kind === "major_road" && z >= 9 ? interp(z, 1.6, MAJOR) : -1;
        if (base < 0) continue;
        stroke(f, fl.casing, 1, (base + 2 * interp(z, 1.6, [[7, 0], [7.5, 1]])) * k);
      }
    }
    for (const f of roads) {
      const kind = f.props.kind;
      let col, w, dash = null, a = 1;
      if (f.props.is_link) { col = fl.link; w = interp(z, 1.6, [[13, 0], [13.5, 1], [18, 11]]); }
      else if ((kind === "other" || kind === "path") && f.props.kind_detail !== "pier") { col = fl.other; w = interp(z, 1.6, [[14, 0.5], [20, 12]]); }
      else if (kind === "minor_road") { col = fl.minor; w = interp(z, 1.6, [[11, 0], [12.5, 0.5], [15, 2], [18, 11]]); }
      else if (kind === "major_road") { col = fl.major; w = interp(z, 1.6, MAJOR); }
      else if (kind === "highway") { col = fl.highway; w = interp(z, 1.6, HIGHWAY); }
      else if (kind === "rail") { col = fl.railway; w = interp(z, 1.6, [[3, 0], [6, 0.15], [18, 9]]); dash = [0.3 * w * k, 0.75 * w * k]; a = 0.5; }
      else continue;
      if (f.props.is_tunnel) a *= 0.6;
      stroke(f, col, a, w * k, dash && dash.every((d) => d > 0.05) ? dash : null);
    }
    for (const f of of("boundaries")) stroke(f, fl.boundaries, 1, ((+f.props.kind_detail || 0) <= 2 ? 0.7 : 0.4) * k, z >= 4 ? [2 * k, 1 * k] : null);
    const labels = [];
    for (const f of of("places")) {
      const p = f.props, name = p.name;
      if (!name || f.shape !== 1) continue;
      const shows = p.kind === "locality" || (p.kind === "country" && z <= 5) || (p.kind === "region" && z >= 4 && z <= 7);
      if (!shows || (+p.min_zoom || 0) > z + 1) continue;
      const [x, y] = f.parts[0][0];
      if (x < 0 || x >= 1 || y < 0 || y >= 1) continue;
      const rank = (+p.population_rank || 0) + (p.kind === "country" ? 100 : 0);
      labels.push({ x, y, text: String(name), rank, min: +p.min_zoom || 0, big: p.kind !== "locality" || rank >= 11 });
    }
    labels.sort((a, b) => b.rank - a.rank);
    return { canvas: c, labels };
  }

  // A tile's file, fetched once: its bytes inflated, or null when it can't be had.
  function tileFile(url) {
    let f = MAP_TILES.files.get(url);
    if (f) return f;
    f = fetch(url, { credentials: "omit" })
      .then((r) => (r.status === 204 || r.status === 404 ? new ArrayBuffer(0) : r.ok ? r.arrayBuffer() : Promise.reject(new Error(String(r.status)))))
      .then((buf) => {
        const b = new Uint8Array(buf);
        if (b.length > 2 && b[0] === 0x1f && b[1] === 0x8b && typeof DecompressionStream === "function") return new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer();
        return buf;
      })
      .catch(() => {
        // Asked for again after a while.
        setTimeout(() => MAP_TILES.files.delete(url), 30000);
        return null;
      });
    MAP_TILES.files.set(url, f);
    return f;
  }

  // A tile's picture, drawn once, or null while it comes; `then` when it has come.
  function tilePic(tmpl, z, x, y, side, k, dark, then) {
    const key = `${z}/${x}/${y}/${side}/${dark ? 1 : 0}`;
    const had = MAP_TILES.pics.get(key);
    if (had) return had.ready ? had : null;
    const pic = { ready: false, canvas: null, labels: [] };
    MAP_TILES.pics.set(key, pic);
    MAP_TILES.order.push(key);
    while (MAP_TILES.order.length > 64) MAP_TILES.pics.delete(MAP_TILES.order.shift());
    const url = tmpl.replace("{z}", z).replace("{x}", x).replace("{y}", y);
    tileFile(url).then((buf) => {
      if (!buf) {
        MAP_TILES.pics.delete(key);
        return;
      }
      try {
        const drawn = drawTile(mvt(buf), z, side, k, FLAVORS[dark ? "dark" : "light"]);
        pic.canvas = drawn.canvas;
        pic.labels = drawn.labels;
        pic.ready = true;
      } catch (e) {
        MAP_TILES.pics.delete(key);
        return;
      }
      then();
    });
    return null;
  }

  function map(n, s, cx) {
    const el = div();
    el.style.position = "relative";
    el.style.overflow = "hidden";
    el.style.touchAction = "none";
    el.style.cursor = "grab";
    el.style.userSelect = "none";
    if (s.w === undefined) el.style.width = "100%";
    if (s.h === undefined) el.style.height = "288px";
    apply(el, decls(s, cx));
    const canvas = document.createElement("canvas");
    canvas.setAttribute("aria-hidden", "true");
    canvas.style.cssText = "position:absolute;inset:0;width:100%;height:100%;display:block";
    el.appendChild(canvas);
    // Its markers' labels and its credit are loom's, drawn as design C has them, so
    // the lint leaves them out (data-weft-chrome).
    const pins = div();
    pins.style.cssText = "position:absolute;inset:0;pointer-events:none";
    pins.setAttribute("data-weft-chrome", "");
    el.appendChild(pins);
    // Its credit: plain words over a fade from the view's background, each linked.
    const credit = div();
    credit.setAttribute("data-weft-chrome", "");
    credit.style.cssText = "position:absolute;left:0;right:0;bottom:0;height:30px;display:flex;align-items:flex-end;gap:3px;padding:0 0 5px 8px;font-size:10.5px;line-height:13px;color:var(--ink-3);background:linear-gradient(to bottom,transparent,color-mix(in srgb,var(--bg) 78%,transparent));pointer-events:none";
    for (const [words, href] of [["Protomaps", "https://github.com/protomaps/basemaps"], ["© OpenStreetMap", "https://www.openstreetmap.org/copyright"]]) {
      const a = document.createElement("a");
      a.textContent = words;
      a.href = href;
      a.target = "_blank";
      a.rel = "noopener";
      a.style.cssText = "color:inherit;text-decoration:none;pointer-events:auto;cursor:pointer";
      a.addEventListener("pointerdown", (e) => e.stopPropagation());
      credit.appendChild(a);
    }
    el.appendChild(credit);
    const maps = cx.state.maps || (cx.state.maps = new Map());
    const frame = JSON.stringify([n.center, n.zoom, n.fit]);
    let st = maps.get(n.id);
    if (!st || (!st.cam.moved && st.frame !== frame)) {
      st = { frame, cam: null, size: null, shown: null };
      maps.set(n.id, st);
    }
    const markers = Array.isArray(n.markers) ? n.markers.filter((m) => m && typeof m.lat === "number" && typeof m.lon === "number") : [];
    const tmpl = typeof cx.opts.tiles === "string" && /\{z\}/.test(cx.opts.tiles) ? cx.opts.tiles : TILES;
    const dark = cx.dark;
    const fl = FLAVORS[dark ? "dark" : "light"];
    let queued = false;
    const paint = () => {
      queued = false;
      const w = el.clientWidth, h = el.clientHeight;
      if (!w || !h) return;
      if (!st.cam || (!st.cam.moved && (st.size || "") !== `${w}x${h}`)) {
        st.cam = mapStart(n, w, h);
        st.size = `${w}x${h}`;
      }
      const cam = st.cam;
      const k = Math.min(3, Math.max(1, window.devicePixelRatio || 1));
      if (canvas.width !== Math.round(w * k) || canvas.height !== Math.round(h * k)) {
        canvas.width = Math.round(w * k);
        canvas.height = Math.round(h * k);
      }
      const g = canvas.getContext("2d");
      g.setTransform(k, 0, 0, k, 0, 0);
      g.fillStyle = fl.background;
      g.fillRect(0, 0, w, h);
      if (!Array.isArray(n.center) && !Array.isArray(n.fit)) return;
      const scr = (x, y) => [w / 2 + (x - cam.x) * worldPx(cam.zoom), h / 2 + (y - cam.y) * worldPx(cam.zoom)];
      const near = (x) => (x - cam.x > 0.5 ? x - 1 : x - cam.x < -0.5 ? x + 1 : x);
      const tz = Math.max(0, Math.min(TILE_ZOOM_MOST, Math.round(cam.zoom)));
      const count = Math.pow(2, tz);
      const tilePx = worldPx(cam.zoom) / count;
      const over = Math.max(0, Math.min(2, Math.round(cam.zoom) - tz));
      const side = Math.min(2048, Math.round(512 * k * Math.pow(2, over)));
      const x0 = cam.x - w / 2 / worldPx(cam.zoom), x1 = cam.x + w / 2 / worldPx(cam.zoom);
      const y0 = cam.y - h / 2 / worldPx(cam.zoom), y1 = cam.y + h / 2 / worldPx(cam.zoom);
      const names = [];
      for (let ty = Math.max(0, Math.floor(y0 * count)); ty <= Math.min(count - 1, Math.floor(y1 * count)); ty++) {
        for (let tx = Math.floor(x0 * count); tx <= Math.floor(x1 * count); tx++) {
          const [sx, sy] = scr(tx / count, ty / count);
          const wx = ((tx % count) + count) % count;
          const pic = tilePic(tmpl, tz, wx, ty, side, k * Math.pow(2, over), dark, () => { if (!queued) { queued = true; requestAnimationFrame(paint); } });
          if (pic) {
            g.drawImage(pic.canvas, sx, sy, tilePx, tilePx);
            for (const l of pic.labels) names.push([sx + l.x * tilePx, sy + l.y * tilePx, l]);
          } else {
            // Its nearest parent drawn already, the part of it that's this tile's.
            for (let up = 1; up <= Math.min(tz, 6); up++) {
              const pz = tz - up, n2 = Math.pow(2, up);
              const ppic = MAP_TILES.pics.get(`${pz}/${Math.floor(wx / n2)}/${Math.floor(ty / n2)}/${side}/${dark ? 1 : 0}`);
              if (ppic && ppic.ready) {
                const sub = ppic.canvas.width / n2;
                g.drawImage(ppic.canvas, (wx % n2) * sub, (ty % n2) * sub, sub, sub, sx, sy, tilePx, tilePx);
                break;
              }
            }
          }
        }
      }
      // The area, then the route, in the agent's colour.
      const accent = getComputedStyle(el).getPropertyValue("--weft-accent").trim() || "#7cc8f0";
      const line = (pts) => pts.map((p) => { const [x, y] = worldOf(p[0], p[1]); return scr(near(x), y); });
      if (Array.isArray(n.area) && n.area.length >= 3) {
        const pts = line(n.area);
        g.beginPath();
        pts.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])));
        g.closePath();
        g.globalAlpha = 0.16;
        g.fillStyle = accent;
        g.fill();
        g.globalAlpha = 0.7;
        g.strokeStyle = accent;
        g.lineWidth = 1.5;
        g.stroke();
        g.globalAlpha = 1;
      }
      if (Array.isArray(n.route) && n.route.length >= 2) {
        const pts = line(n.route);
        g.beginPath();
        pts.forEach((p, i) => (i ? g.lineTo(p[0], p[1]) : g.moveTo(p[0], p[1])));
        g.globalAlpha = 0.9;
        g.strokeStyle = accent;
        g.lineWidth = 2;
        g.lineJoin = "round";
        g.lineCap = "round";
        g.stroke();
        g.globalAlpha = 1;
      }
      // The markers, placed; then the places' names where nothing is yet.
      pins.textContent = "";
      const taken = [];
      const titles = new Set(markers.map((m) => String(m.title || "").toLowerCase()));
      markers.forEach((m, i) => {
        const [x, y] = worldOf(m.lat, m.lon);
        const [sx, sy] = scr(near(x), y);
        const tone = color(m.color || "@accent") || "var(--weft-accent)";
        const dot = div();
        dot.style.cssText = `position:absolute;left:${sx - 3.5}px;top:${sy - 3.5}px;width:7px;height:7px;border-radius:2px;background:${tone};border:1px solid var(--bg);box-sizing:border-box;box-shadow:0 1px 2px rgba(0,0,0,.25)`;
        dot.dataset.i = String(i);
        taken.push([sx - 8, sy - 8, 16, 16]);
        pins.appendChild(dot);
        const labelled = (n.labels !== false || st.shown === i) && typeof m.title === "string" && m.title;
        if (!labelled) return;
        const lab = div();
        lab.style.cssText = `position:absolute;left:${sx}px;top:${sy - 11}px;transform:translate(-50%,-100%);display:flex;align-items:center;gap:4px;height:22px;padding:0 8px;box-sizing:border-box;border-radius:7px;background:var(--bg);border:1px solid var(--line-strong);color:var(--ink);font-size:11.5px;font-weight:500;white-space:nowrap;box-shadow:0 2px 6px rgba(0,0,0,${dark ? 0.5 : 0.14})`;
        if (Array.isArray(m.ops)) {
          const ic = drawing(m.ops, [0, 0, 24, 24], false, cx);
          ic.setAttribute("aria-hidden", "true");
          ic.style.cssText = `width:12px;height:12px;flex:none;color:${tone}`;
          lab.appendChild(ic);
        }
        lab.appendChild(document.createTextNode(m.title));
        const tail = div();
        tail.style.cssText = "position:absolute;left:50%;bottom:-5px;width:8px;height:8px;margin-left:-4px;transform:rotate(45deg);background:var(--bg);border-right:1px solid var(--line-strong);border-bottom:1px solid var(--line-strong)";
        lab.appendChild(tail);
        lab.dataset.i = String(i);
        pins.appendChild(lab);
        const r = lab.getBoundingClientRect(), o = el.getBoundingClientRect();
        taken.push([r.left - o.left, r.top - o.top, r.width, r.height]);
      });
      names.sort((a, b) => b[2].rank - a[2].rank);
      let drawn = 0;
      for (const [x, y, l] of names) {
        if (drawn >= 40 || l.min > cam.zoom + 1 || titles.has(l.text.toLowerCase())) continue;
        const size = l.big ? 12 : 11;
        g.font = `400 ${size}px ${getComputedStyle(el).fontFamily}`;
        const tw = g.measureText(l.text).width;
        const box = [x - tw / 2 - 3, y - size * 0.8, tw + 6, size * 1.6];
        if (box[0] < 0 || box[1] < 0 || box[0] + box[2] > w || box[1] + box[3] > h) continue;
        if (taken.some((t) => box[0] < t[0] + t[2] && t[0] < box[0] + box[2] && box[1] < t[1] + t[3] && t[1] < box[1] + box[3])) continue;
        taken.push(box);
        drawn++;
        g.textAlign = "center";
        g.textBaseline = "middle";
        g.lineWidth = 2;
        g.strokeStyle = fl.halo;
        g.strokeText(l.text, x, y);
        g.fillStyle = fl.label;
        g.fillText(l.text, x, y);
      }
    };
    const redraw = () => {
      if (!queued) {
        queued = true;
        requestAnimationFrame(paint);
      }
    };
    // What's under a press: a marker's label or point, the last drawn first.
    const hit = (px, py) => {
      for (const k of Array.from(pins.children).reverse()) {
        const r = k.getBoundingClientRect();
        if (px >= r.left - 4 && px <= r.right + 4 && py >= r.top - 4 && py <= r.bottom + 4) return +k.dataset.i;
      }
      return -1;
    };
    const pointers = new Map();
    let drag = null, lastPress = null, pinch = null;
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      el.setPointerCapture(e.pointerId);
      pointers.set(e.pointerId, [e.clientX, e.clientY]);
      if (pointers.size === 2) {
        const [a, b] = Array.from(pointers.values());
        pinch = { d: Math.hypot(a[0] - b[0], a[1] - b[1]), zoom: st.cam && st.cam.zoom };
        drag = null;
        return;
      }
      if (st.cam) drag = { x: e.clientX, y: e.clientY, cx: st.cam.x, cy: st.cam.y, moved: false };
      el.style.cursor = "grabbing";
    });
    el.addEventListener("pointermove", (e) => {
      if (!pointers.has(e.pointerId) || !st.cam) return;
      pointers.set(e.pointerId, [e.clientX, e.clientY]);
      if (pinch && pointers.size === 2) {
        const [a, b] = Array.from(pointers.values());
        const d = Math.hypot(a[0] - b[0], a[1] - b[1]);
        if (pinch.d > 0) zoomAt(pinch.zoom + Math.log2(d / pinch.d) - st.cam.zoom, (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
        return;
      }
      if (!drag) return;
      const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
      if (!drag.moved && Math.max(Math.abs(dx), Math.abs(dy)) < 3) return;
      drag.moved = true;
      st.cam.x = (((drag.cx - dx / worldPx(st.cam.zoom)) % 1) + 1) % 1;
      st.cam.y = Math.max(0, Math.min(1, drag.cy - dy / worldPx(st.cam.zoom)));
      st.cam.moved = true;
      redraw();
    });
    const up = (e) => {
      if (!pointers.has(e.pointerId)) return;
      pointers.delete(e.pointerId);
      el.style.cursor = "grab";
      if (pinch) {
        if (pointers.size < 2) pinch = null;
        return;
      }
      const d = drag;
      drag = null;
      if (!d || d.moved || e.type === "pointercancel") return;
      const i = hit(e.clientX, e.clientY);
      if (i >= 0) {
        const m = markers[i];
        if (n.labels === false) st.shown = st.shown === i ? null : i;
        if (typeof n.on === "string") emit(cx, { handler: n.on }, m.value !== undefined ? m.value : { title: m.title, lat: m.lat, lon: m.lon }, n.id);
        else if (m.press && typeof m.press === "object") emit(cx, m.press, m.press.value, n.id);
        lastPress = null;
        redraw();
        return;
      }
      const now = performance.now();
      if (lastPress && now - lastPress.t < 400 && Math.abs(lastPress.x - e.clientX) < 8 && Math.abs(lastPress.y - e.clientY) < 8) {
        zoomAt(1, e.clientX, e.clientY);
        lastPress = null;
      } else {
        lastPress = { t: now, x: e.clientX, y: e.clientY };
        if (st.shown !== null) { st.shown = null; redraw(); }
      }
    };
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    const zoomAt = (by, clientX, clientY) => {
      if (!st.cam) return;
      const r = el.getBoundingClientRect();
      const sx = clientX - r.left - r.width / 2, sy = clientY - r.top - r.height / 2;
      const px = st.cam.x + sx / worldPx(st.cam.zoom), py = st.cam.y + sy / worldPx(st.cam.zoom);
      const z = Math.max(0, Math.min(MAP_ZOOM_MOST, st.cam.zoom + by));
      const k = worldPx(st.cam.zoom) / worldPx(z);
      st.cam.x = (((px - (px - st.cam.x) * k) % 1) + 1) % 1;
      st.cam.y = Math.max(0, Math.min(1, py - (py - st.cam.y) * k));
      st.cam.zoom = z;
      st.cam.moved = true;
      redraw();
    };
    // Ctrl or ⌘ with the wheel, or a pinch on a trackpad, zooms; the wheel alone scrolls.
    el.addEventListener("wheel", (e) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      e.stopPropagation();
      const dy = e.deltaMode === 1 ? e.deltaY * 20 : e.deltaY;
      zoomAt(-dy / 120, e.clientX, e.clientY);
    }, { passive: false });
    cx.after.push(() => {
      paint();
      if (typeof ResizeObserver === "function") {
        if (st.watch) st.watch.disconnect();
        st.watch = new ResizeObserver(() => redraw());
        st.watch.observe(el);
      }
    });
    return el;
  }

  const KINDS = { box, text, img, icon, draw, chart, table, input, select, toggle, tabs, details, progress, ring, md, code, web, particles, sheet, media, map };

  // ---- Markdown, the small part of it a view's `md` needs.

  function esc(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  }

  function inline(s) {
    const codes = [];
    s = s.replace(/`([^`]+)`/g, (_, c) => (codes.push(c), `\u0000${codes.length - 1}\u0000`));
    s = esc(s);
    s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2">$1</a>');
    s = s.replace(/\*\*(?=\S)(.+?)\*\*/g, "<strong>$1</strong>").replace(/__(?=\S)(.+?)__/g, "<strong>$1</strong>");
    s = s.replace(/(^|[^*\w])\*(?=\S)(.+?)\*(?!\w)/g, "$1<em>$2</em>").replace(/(^|[^_\w])_(?=\S)(.+?)_(?!\w)/g, "$1<em>$2</em>");
    s = s.replace(/~~(?=\S)(.+?)~~/g, "<del>$1</del>");
    return s.replace(/\u0000(\d+)\u0000/g, (_, k) => `<code>${esc(codes[+k])}</code>`);
  }

  function markdown(text) {
    const lines = text.replace(/\r\n?/g, "\n").split("\n");
    const item = /^\s*([-*+]|\d+[.)])\s+(.*)$/;
    const starts = /^(#{1,6}\s|\s*```|\s*>|\s*([-*+]|\d+[.)])\s)/;
    let html = "", i = 0;
    while (i < lines.length) {
      const l = lines[i];
      let m;
      if (/^\s*```/.test(l)) {
        const buf = [];
        for (i++; i < lines.length && !/^\s*```/.test(lines[i]); i++) buf.push(lines[i]);
        i++;
        html += `<pre><code>${esc(buf.join("\n"))}</code></pre>`;
      } else if (!l.trim()) i++;
      else if ((m = /^(#{1,6})\s+(.*?)\s*#*\s*$/.exec(l))) {
        html += `<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`;
        i++;
      } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(l)) {
        html += "<hr>";
        i++;
      } else if (/^\s*>/.test(l)) {
        const buf = [];
        for (; i < lines.length && /^\s*>/.test(lines[i]); i++) buf.push(lines[i].replace(/^\s*>\s?/, ""));
        html += `<blockquote>${inline(buf.join(" "))}</blockquote>`;
      } else if ((m = item.exec(l))) {
        const ordered = /\d/.test(m[1]);
        const items = [];
        while (i < lines.length && (m = item.exec(lines[i])) && /\d/.test(m[1]) === ordered) {
          let t = m[2];
          for (i++; i < lines.length && lines[i].trim() && !item.test(lines[i]) && /^\s/.test(lines[i]); i++) t += " " + lines[i].trim();
          items.push(`<li>${inline(t)}</li>`);
        }
        html += ordered ? `<ol>${items.join("")}</ol>` : `<ul>${items.join("")}</ul>`;
      } else {
        const buf = [];
        for (; i < lines.length && lines[i].trim() && !(buf.length && starts.test(lines[i])); i++) buf.push(lines[i].trim());
        html += `<p>${inline(buf.join(" "))}</p>`;
      }
    }
    return html;
  }

  // ---- Charts (docs/weft-ir.md, "Charts"), drawn once their box is laid out.

  function chart(n, s, cx) {
    const el = div();
    if (s.h === undefined) el.style.height = "200px";
    if (s.w === undefined) el.style.width = "100%";
    apply(el, decls(s, cx));
    el.style.display = "flex";
    const round = n.kind === "pie" || n.kind === "donut";
    const surface = div();
    surface.style.cssText = "position:relative;flex:1 1 0;min-width:0;min-height:40px;height:100%";
    const items = Array.isArray(n.legend_items) ? n.legend_items : [];
    // A pie is as wide as it is tall, its legend beside it.
    if (round && items.length && n.legend === "right") surface.style.flex = `0 1 ${typeof s.h === "number" ? s.h : 200}px`;
    const legend = (vertical) => {
      const l = div();
      l.style.cssText = `display:flex;flex-direction:${vertical ? "column" : "row"};${vertical ? "justify-content:center" : "flex-wrap:wrap"};gap:${vertical ? 6 : 14}px;font-size:12px;line-height:1.5;color:var(--ink-2)`;
      for (const it of items) {
        const row = div();
        row.style.cssText = "display:flex;align-items:center;column-gap:6px";
        const sw = div();
        sw.style.cssText = `width:8px;height:8px;border-radius:2px;flex:none;background:${color(it && it.color) || "var(--ink)"}`;
        const name = document.createElement("span");
        name.textContent = String((it && it.name) || "");
        row.append(sw, name);
        l.appendChild(row);
      }
      return l;
    };
    const where = items.length ? n.legend : "none";
    if (where === "right") {
      el.style.flexDirection = "row";
      el.style.columnGap = "16px";
      el.append(surface, legend(true));
    } else if (where === "bottom" || where === "top") {
      el.style.flexDirection = "column";
      el.style.rowGap = "8px";
      if (where === "top") el.append(legend(false), surface);
      else el.append(surface, legend(false));
    } else {
      el.style.flexDirection = "column";
      el.appendChild(surface);
    }
    el.setAttribute("role", "img");
    if (!n.label) el.setAttribute("aria-label", (n.kind || "chart") + (items.length ? ": " + items.map((i) => i.name).join(", ") : ""));
    let size = "";
    const redraw = () => {
      size = surface.clientWidth + "x" + surface.clientHeight;
      plot(n, surface, cx);
    };
    surface.addEventListener("mousemove", (e) => {
      const k = hit(n, surface, e);
      if (k !== cx.state.hover[n.id]) {
        if (k === null) delete cx.state.hover[n.id];
        else cx.state.hover[n.id] = k;
        redraw();
      }
    });
    surface.addEventListener("mouseleave", () => {
      if (n.id in cx.state.hover) {
        delete cx.state.hover[n.id];
        redraw();
      }
    });
    // A press picks the bar, slice or point under it; a drag across one that brushes
    // shows its band, and picks the range it holds once it's let go.
    if (n.pick || n.brush) {
      surface.style.cursor = "pointer";
      const bands = (cx.state.bands = cx.state.bands || {});
      surface.addEventListener("mousedown", (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        const band = { from: chartFrac(n, surface, e)[0], x: e.clientX, moved: false };
        const move = (m) => {
          band.moved = band.moved || Math.abs(m.clientX - band.x) > 4;
          if (band.moved && n.brush) {
            bands[n.id] = [band.from, chartFrac(n, surface, m)[0]];
            redraw();
          }
        };
        const up = (u) => {
          document.removeEventListener("mousemove", move);
          document.removeEventListener("mouseup", up);
          const [fx, fy] = chartFrac(n, surface, u);
          delete bands[n.id];
          if (band.moved && n.brush) {
            redraw();
            const t = bandTips(n, band.from, fx);
            if (t) chartSend(cx, n, n.brush, { from: n.keys[t[0]], to: n.keys[t[1]] });
          } else if (n.pick) {
            const p = pickAt(n, fx, fy);
            const keys = Array.isArray(n.keys) ? n.keys : [];
            if (!p || keys[p[0]] === undefined || keys[p[0]] === null) return;
            const name = p[1] !== null && n.series && n.series[p[1]] ? n.series[p[1]].name : null;
            if (typeof n.pick.on === "string") chartSend(cx, n, n.pick, { x: keys[p[0]], series: name ?? null });
            else chartSend(cx, n, n.pick, n.picked === p[0] ? null : keys[p[0]]);
          }
        };
        document.addEventListener("mousemove", move);
        document.addEventListener("mouseup", up);
      });
    }
    // Zoomed to a brush's range: a quiet Reset at its top right lets it go.
    if (n.brush && n.range && typeof n.range === "object") {
      el.style.position = "relative";
      const reset = document.createElement("button");
      reset.type = "button";
      reset.className = "weft-b";
      reset.textContent = "Reset";
      reset.style.cssText = "position:absolute;top:0;right:0;z-index:1;height:24px;padding:0 9px;border-radius:6px;background:var(--raised);color:var(--ink-2);font-size:12px;font-weight:500;line-height:24px";
      reset.addEventListener("click", (e) => {
        e.stopPropagation();
        chartSend(cx, n, n.brush, null);
      });
      el.appendChild(reset);
    }
    cx.after.push(() => {
      redraw();
      if (typeof ResizeObserver === "function") {
        new ResizeObserver(() => {
          if (surface.clientWidth + "x" + surface.clientHeight !== size) redraw();
        }).observe(surface);
      }
    });
    return el;
  }

  let measurer = null;
  function textWidth(t, size, family, weight) {
    measurer = measurer || document.createElement("canvas").getContext("2d");
    measurer.font = `${weight || 400} ${size}px ${family}`;
    return measurer.measureText(t).width;
  }

  function axes(ch) {
    const ticks = (a) => (a && Array.isArray(a.ticks) ? a.ticks.filter((t) => t && typeof t.at === "number").map((t) => [t.at, String(t.label ?? "")]) : []);
    return { x: ticks(ch.x), y: ticks(ch.y), xl: !!ch.x && ch.x.labels !== false, yl: !!ch.y && ch.y.labels !== false };
  }

  // Where the plot goes in a W x H surface, with room for its ticks' words.
  function plotBox(ch, W, H, family) {
    if (ch.kind === "pie" || ch.kind === "donut") return { x: 0, y: 0, w: W, h: H };
    if (ch.kind === "sparkline") return { x: 2, y: 2, w: Math.max(1, W - 4), h: Math.max(1, H - 4) };
    const a = axes(ch);
    const left = a.yl && a.y.length ? Math.max(0, ...a.y.map((t) => textWidth(t[1], 11, family))) + 8 : 4;
    const bottom = a.xl && a.x.length ? 20 : 4;
    // More room over bars across with a goal, whose words go at the top of its line.
    const top = ch.kind === "hbar" && ch.goal && typeof ch.goal.at === "number" ? 20 : 6;
    return { x: left, y: top, w: Math.max(1, W - left - 6), h: Math.max(1, H - top - bottom) };
  }

  // Where the event `e` is on a chart drawn in `surface`, as fractions of its plot from
  // its bottom left, or for a pie from its middle, in its radius.
  function chartFrac(ch, surface, e) {
    const r = surface.getBoundingClientRect();
    const P = plotBox(ch, r.width, r.height, getComputedStyle(surface).fontFamily);
    const x = e.clientX - r.left, y = e.clientY - r.top;
    if (ch.kind === "pie" || ch.kind === "donut") {
      const rad = Math.max(1, Math.min(P.w, P.h) / 2 - 2);
      return [(x - (P.x + P.w / 2)) / rad, (y - (P.y + P.h / 2)) / rad];
    }
    return [(x - P.x) / P.w, 1 - (y - P.y) / P.h];
  }

  // Which tip is at `(fx, fy)`, as chartFrac gives them.
  function tipAt(ch, fx, fy) {
    const tips = Array.isArray(ch.tips) ? ch.tips : [];
    if (!tips.length) return null;
    if (ch.kind === "pie" || ch.kind === "donut") {
      const d = Math.hypot(fx, fy);
      if (d > 1 || d < (ch.hole || 0)) return null;
      const turn = (((Math.atan2(fx, -fy) / (2 * Math.PI)) % 1) + 1) % 1;
      const sl = (ch.series && ch.series[0] && ch.series[0].slices) || [];
      const k = sl.findIndex((s) => turn >= s[0] && turn < s[1]);
      return k < 0 ? null : k;
    }
    if (fx < 0 || fx > 1 || fy < 0 || fy > 1) return null;
    // Bars across are found by their rows, how far up; the rest by how far across.
    const along = ch.kind === "hbar" ? fy : fx;
    let best = null, d = Infinity;
    tips.forEach((t, i) => {
      if (t && typeof t.at === "number" && Math.abs(t.at - along) < d) (d = Math.abs(t.at - along)), (best = i);
    });
    return best;
  }

  function hit(ch, surface, e) {
    const [fx, fy] = chartFrac(ch, surface, e);
    return tipAt(ch, fx, fy);
  }

  // The tip a bar is at: the one nearest its middle along x (for bars across, up).
  function tipOfBar(ch, q) {
    const mid = ch.kind === "hbar" ? (q[2] + q[3]) / 2 : (q[0] + q[1]) / 2;
    let best = null, d = Infinity;
    (ch.tips || []).forEach((t, i) => {
      if (t && typeof t.at === "number" && Math.abs(t.at - mid) < d) (d = Math.abs(t.at - mid)), (best = i);
    });
    return best;
  }

  // What a press at `(fx, fy)` picks: [tip, series of the bar under it or the point
  // nearest it], or null.
  function pickAt(ch, fx, fy) {
    if (ch.kind === "pie" || ch.kind === "donut") {
      const k = tipAt(ch, fx, fy);
      return k === null ? null : [k, null];
    }
    const across = ch.kind === "hbar";
    const series = Array.isArray(ch.series) ? ch.series : [];
    for (let si = 0; si < series.length; si++) {
      for (const q of (series[si] && series[si].bars) || []) {
        const [along, up] = across ? [fy, fx] : [fx, fy];
        const [a0, a1, v0, v1] = across ? [q[2], q[3], q[0], q[1]] : [q[0], q[1], q[2], q[3]];
        if (along >= a0 && along <= a1 && up >= Math.min(v0, v1) - 0.02 && up <= Math.max(v0, v1) + 0.02) {
          const k = tipOfBar(ch, q);
          return k === null ? null : [k, si];
        }
      }
    }
    const k = tipAt(ch, fx, fy);
    if (k === null || typeof ch.tips[k].at !== "number") return null;
    const at = ch.tips[k].at;
    let best = null, d = Infinity;
    series.forEach((s, i) => {
      const q = ((s && s.points) || []).find((p) => Math.abs(p[0] - at) < 0.0001);
      if (q && Math.abs(q[1] - fy) < d) (d = Math.abs(q[1] - fy)), (best = i);
    });
    return [k, best];
  }

  // The first and last tips inside a brush from `a` to `b`, fractions across the plot.
  function bandTips(ch, a, b) {
    const lo = Math.min(a, b), hi = Math.max(a, b);
    const inside = (ch.tips || []).map((t, i) => (t && typeof t.at === "number" && t.at >= lo - 0.0001 && t.at <= hi + 0.0001 ? i : -1)).filter((i) => i >= 0);
    return inside.length ? [inside[0], inside[inside.length - 1]] : null;
  }

  // A chart's pick or brush, gone where `to` says: its filter ({filter: "name.field"},
  // or its own id for its own brush), for the page's view.filter, or its logic's handler.
  function chartSend(cx, ch, to, value) {
    if (typeof to.on === "string") emit(cx, { handler: to.on }, value, ch.id);
    else emit(cx, { filter: typeof to.filter === "string" ? to.filter : ch.id }, value, ch.id);
  }

  // A line through points, curved through them when smooth (Catmull-Rom).
  function through(pts, smooth) {
    if (!pts.length) return "";
    const f = (v) => +v.toFixed(2);
    let d = `M${f(pts[0][0])} ${f(pts[0][1])}`;
    if (!smooth || pts.length < 3) {
      for (const p of pts.slice(1)) d += `L${f(p[0])} ${f(p[1])}`;
      return d;
    }
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[Math.max(0, i - 1)], p1 = pts[i], p2 = pts[i + 1], p3 = pts[Math.min(pts.length - 1, i + 2)];
      d += `C${f(p1[0] + (p2[0] - p0[0]) / 6)} ${f(p1[1] + (p2[1] - p0[1]) / 6)} ${f(p2[0] - (p3[0] - p1[0]) / 6)} ${f(p2[1] - (p3[1] - p1[1]) / 6)} ${f(p2[0])} ${f(p2[1])}`;
    }
    return d;
  }

  function plot(ch, surface, cx) {
    const W = surface.clientWidth, H = surface.clientHeight;
    surface.replaceChildren();
    if (!W || !H) return;
    const family = getComputedStyle(surface).fontFamily;
    const svg = svgEl("svg", { width: W, height: H, viewBox: `0 0 ${W} ${H}` });
    svg.style.cssText = "display:block;overflow:visible";
    surface.appendChild(svg);
    const P = plotBox(ch, W, H, family);
    const fx = (f) => P.x + f * P.w, fy = (f) => P.y + P.h - f * P.h;
    const series = (Array.isArray(ch.series) ? ch.series : []).slice(0, 12);
    const scol = (i) => color(series[i] && series[i].color) || tokenVar(`chart-${(i % 8) + 1}`);
    const hover = ch.id in cx.state.hover ? cx.state.hover[ch.id] : null;
    // The tip picked, its words in ink, and the rest faded beside it.
    const picked = Number.isInteger(ch.picked) && Array.isArray(ch.tips) && ch.picked < ch.tips.length ? ch.picked : null;
    const pickedAt = picked !== null && ch.tips[picked] && typeof ch.tips[picked].at === "number" ? ch.tips[picked].at : null;
    const lit = (at) => pickedAt !== null && Math.abs(pickedAt - at) < 0.0001;
    const faded = (on) => (picked !== null && !on ? ";fill-opacity:.28" : "");
    const round = ch.kind === "pie" || ch.kind === "donut";
    const add = (tag, attrs, style) => {
      const e = svgEl(tag, attrs);
      if (style) e.style.cssText = style;
      svg.appendChild(e);
      return e;
    };
    const words = (t, x, y, anchor, fill, weight) => {
      const e = add("text", { x, y, "text-anchor": anchor, "dominant-baseline": "central" }, `font-size:11px;font-weight:${weight || 400};fill:${fill}`);
      e.textContent = t;
    };
    const a = axes(ch);
    if (!round && ch.kind !== "sparkline") {
      if (ch.grid === "y" || ch.grid === "both") for (const [at] of a.y) add("rect", { x: P.x, y: fy(at), width: P.w, height: 1 }, "fill:var(--line);fill-opacity:.8");
      if (ch.grid === "x" || ch.grid === "both") for (const [at] of a.x) add("rect", { x: fx(at), y: P.y, width: 1, height: P.h }, "fill:var(--line);fill-opacity:.8");
      if (a.yl) for (const [at, label] of a.y) words(label, P.x - 8, fy(at), "end", ch.kind === "hbar" && lit(at) ? "var(--ink)" : "var(--ink-3)", ch.kind === "hbar" && lit(at) ? 600 : 400);
      if (a.xl && a.x.length) {
        // Where each tick's words would sit. Every one is drawn where they fit; where they'd run
        // together, every second, third and so on, the fewest skipped that clear each other,
        // and always the first and the last.
        const last = a.x.length - 1;
        const spans = a.x.map(([at, label], i) => {
          const anchor = a.x.length > 1 && i === 0 && at < 0.02 ? "start" : a.x.length > 1 && i === last && at > 0.98 ? "end" : "middle";
          const w = textWidth(label, 11, family);
          const from = anchor === "start" ? fx(at) : anchor === "end" ? fx(at) - w : fx(at) - w / 2;
          return { at, label, anchor, from, to: from + w };
        });
        const pick = (k) => {
          const kept = spans.filter((t, i) => i % k === 0 && (i === last || t.to + 6 <= spans[last].from));
          if (kept[kept.length - 1] !== spans[last]) kept.push(spans[last]);
          return kept.every((t, i) => i === 0 || t.from >= kept[i - 1].to + 6) ? kept : null;
        };
        let shown = null;
        for (let k = 1; !shown && k <= spans.length; k++) shown = pick(k);
        for (const t of shown || [spans[0]]) words(t.label, fx(t.at), P.y + P.h + 12, t.anchor, ch.kind !== "hbar" && lit(t.at) ? "var(--ink)" : "var(--ink-3)", ch.kind !== "hbar" && lit(t.at) ? 600 : 400);
      }
    }
    series.forEach((s, i) => {
      if (!s || typeof s !== "object") return;
      const c = scol(i);
      const rows = (k) => (Array.isArray(s[k]) ? s[k].slice(0, 2000).filter(Array.isArray) : []);
      if (s.mark === "line" || s.mark === "area") {
        const raw = rows("points");
        const pts = raw.map((q) => [fx(+q[0] || 0), fy(+q[1] || 0)]);
        const markers = () => {
          if (s.dots === true) for (const [cx, cy] of pts) add("circle", { cx, cy, r: 3 }, `fill:var(--bg);stroke:${c};stroke-width:1.6`);
        };
        if (pts.length < 2) return markers();
        const smooth = s.curve === "smooth";
        if (s.mark === "area") {
          let d = through(pts, smooth);
          if (raw.some((q) => q[2])) for (const q of raw.slice().reverse()) d += `L${fx(+q[0] || 0).toFixed(2)} ${fy(+q[2] || 0).toFixed(2)}`;
          else d += `L${pts[pts.length - 1][0]} ${fy(0)}L${pts[0][0]} ${fy(0)}`;
          add("path", { d: d + "Z" }, `fill:${c};fill-opacity:.18;stroke:none`);
        }
        add("path", { d: through(pts, smooth) }, `fill:none;stroke:${c};stroke-width:${ch.kind === "sparkline" ? 1.5 : 2};stroke-linejoin:round;stroke-linecap:round`);
        markers();
      } else if (s.mark === "bar") {
        for (const q of rows("bars")) {
          const l = fx(+q[0] || 0), r = fx(+q[1] || 0), top = fy(+q[3] || 0), bot = fy(+q[2] || 0);
          const w = Math.max(1, r - l), h = Math.max(0, bot - top);
          if (ch.kind === "hbar") {
            // A bar across, its right end rounded.
            const rr = Math.max(0, Math.min(h / 4, 3, w));
            add("path", { d: `M${l} ${top}L${l + w - rr} ${top}Q${l + w} ${top} ${l + w} ${top + rr}L${l + w} ${bot - rr}Q${l + w} ${bot} ${l + w - rr} ${bot}L${l} ${bot}Z` }, `fill:${c}${faded(tipOfBar(ch, q) === picked)}`);
            continue;
          }
          const rr = Math.max(0, Math.min((r - l) / 4, 3, h));
          add("path", { d: `M${l} ${bot}L${l} ${top + rr}Q${l} ${top} ${l + rr} ${top}L${l + w - rr} ${top}Q${l + w} ${top} ${l + w} ${top + rr}L${l + w} ${bot}Z` }, `fill:${c}${faded(tipOfBar(ch, q) === picked)}`);
        }
      } else if (s.mark === "dot") {
        for (const q of rows("points")) add("circle", { cx: fx(+q[0] || 0), cy: fy(+q[1] || 0), r: q[2] > 0 ? q[2] : 3.5 }, `fill:${c};fill-opacity:${picked !== null && !lit(+q[0]) ? 0.24 : 0.85}`);
      } else if (s.mark === "slices") {
        const cxp = P.x + P.w / 2, cyp = P.y + P.h / 2;
        const r = Math.max(1, Math.min(P.w, P.h) / 2 - 2);
        const hole = Math.max(0, Math.min(0.95, +ch.hole || 0));
        const colors = Array.isArray(s.colors) ? s.colors : [];
        const pt = (rad, f) => [cxp + rad * Math.sin(f * 2 * Math.PI), cyp - rad * Math.cos(f * 2 * Math.PI)];
        rows("slices").forEach((sl, k) => {
          const from = +sl[0] || 0, to = Math.min(+sl[1] || 0, from + 0.99999);
          if (to <= from) return;
          const ro = r + (hover === k || picked === k ? 3 : 0);
          const big = to - from > 0.5 ? 1 : 0;
          const [ax, ay] = pt(ro, from), [bx, by] = pt(ro, to);
          let d = `M${ax} ${ay}A${ro} ${ro} 0 ${big} 1 ${bx} ${by}`;
          if (hole > 0) {
            const [cx2, cy2] = pt(r * hole, to), [dx, dy] = pt(r * hole, from);
            d += `L${cx2} ${cy2}A${r * hole} ${r * hole} 0 ${big} 0 ${dx} ${dy}Z`;
          } else d += `L${cxp} ${cyp}Z`;
          add("path", { d }, `fill:${color(colors[k]) || scol(k)}${faded(picked === k)}`);
        });
        rows("slices").forEach((sl) => {
          const [ax, ay] = pt(r * hole, +sl[0] || 0), [bx, by] = pt(r + 3, +sl[0] || 0);
          add("path", { d: `M${ax} ${ay}L${bx} ${by}` }, "stroke:var(--bg);stroke-width:1.5;fill:none");
        });
      } else if (s.mark === "cells") {
        const colors = Array.isArray(s.colors) ? s.colors : [];
        const from = color(colors[0]) || "var(--raised-2)", to = color(colors[1]) || c;
        for (const q of rows("cells")) {
          const l = fx(+q[0] || 0), r = fx(+q[1] || 0), top = fy(+q[3] || 0), bot = fy(+q[2] || 0);
          const t = Math.max(0, Math.min(1, +q[4] || 0));
          add("rect", { x: l + 1, y: top + 1, width: Math.max(1, r - l - 2), height: Math.max(1, bot - top - 2), rx: 3 }, `fill:color-mix(in srgb, ${to} ${+(t * 100).toFixed(1)}%, ${from})`);
        }
      }
    });
    const across = ch.kind === "hbar";
    // The point picked on a line: a line down at its x, and each line's point there.
    if (pickedAt !== null && !round && !across && series.some((s) => s && (s.mark === "line" || s.mark === "area"))) {
      add("rect", { x: fx(pickedAt), y: P.y, width: 1, height: P.h }, "fill:var(--ink-3);fill-opacity:.6");
      series.forEach((s, i) => {
        if (!s || (s.mark !== "line" && s.mark !== "area")) return;
        const q = (Array.isArray(s.points) ? s.points : []).find((p) => Array.isArray(p) && Math.abs(p[0] - pickedAt) < 0.0001);
        if (q) add("circle", { cx: fx(q[0]), cy: fy(q[1]), r: 4 }, `fill:${scol(i)};stroke:var(--bg);stroke-width:2`);
      });
    }
    // A brush being dragged: a band across the plot, and the tips it holds, first and
    // last, in a box at its top.
    const band = cx.state.bands && cx.state.bands[ch.id];
    if (band && !round) {
      const l = fx(Math.min(Math.max(Math.min(band[0], band[1]), 0), 1)), r = fx(Math.min(Math.max(Math.max(band[0], band[1]), 0), 1));
      add("rect", { x: l, y: P.y, width: Math.max(1, r - l), height: P.h }, "fill:var(--ink);fill-opacity:.07");
      add("rect", { x: l, y: P.y, width: 1, height: P.h }, "fill:var(--ink-3)");
      add("rect", { x: r, y: P.y, width: 1, height: P.h }, "fill:var(--ink-3)");
      const t = bandTips(ch, band[0], band[1]);
      if (t) {
        const label = t[0] === t[1] ? ch.tips[t[0]].title : `${ch.tips[t[0]].title} – ${ch.tips[t[1]].title}`;
        const bw = textWidth(label, 12, family, 600) + 20;
        const mid = Math.min(Math.max((l + r) / 2, bw / 2), W - bw / 2);
        add("rect", { x: mid - bw / 2 + 0.5, y: P.y + 4.5, width: bw - 1, height: 25, rx: 8 }, "fill:var(--raised);stroke:var(--line);stroke-width:1");
        const e = add("text", { x: mid, y: P.y + 17, "text-anchor": "middle", "dominant-baseline": "central" }, "font-size:12px;font-weight:600;fill:var(--ink)");
        e.textContent = label;
      }
    }
    if (ch.goal && typeof ch.goal.at === "number") {
      if (across) {
        // Down a chart of bars across, its words at the top, on the side with room.
        const x = fx(ch.goal.at);
        add("path", { d: `M${x} ${P.y - 4}L${x} ${P.y + P.h}` }, "stroke:var(--ink-3);stroke-width:1;stroke-dasharray:4 3;fill:none");
        if (ch.goal.label) words(String(ch.goal.label), ch.goal.at > 0.7 ? x - 4 : x + 4, P.y - 8, ch.goal.at > 0.7 ? "end" : "start", "var(--ink-2)", 500);
      } else {
        const y = fy(ch.goal.at);
        add("path", { d: `M${P.x} ${y}L${P.x + P.w} ${y}` }, "stroke:var(--ink-3);stroke-width:1;stroke-dasharray:4 3;fill:none");
        if (ch.goal.label) words(String(ch.goal.label), P.x + P.w - 2, y - 8, "end", "var(--ink-2)", 500);
      }
    }
    // What's under the pointer, unless a brush is being dragged.
    const tip = hover !== null && !band && Array.isArray(ch.tips) ? ch.tips[hover] : null;
    if (!tip) return;
    let anchor = P.x + P.w / 2;
    let tipTop = 2;
    let row = null;
    if (across && typeof tip.at === "number") {
      // A line along its row; the box goes off the row (tipAcross).
      const y = fy(tip.at);
      add("rect", { x: P.x, y, width: P.w, height: 1 }, "fill:var(--ink-3);fill-opacity:.6");
      row = rowOf(series, tip.at, fx, fy);
    } else if (!round && typeof tip.at === "number") {
      anchor = fx(tip.at);
      add("rect", { x: anchor, y: P.y, width: 1, height: P.h }, "fill:var(--ink-3);fill-opacity:.6");
      series.forEach((s, i) => {
        if (s.mark !== "line" && s.mark !== "area") return;
        const q = (s.points || []).find((q) => Array.isArray(q) && Math.abs(q[0] - tip.at) < 0.0001);
        if (q) add("circle", { cx: fx(q[0]), cy: fy(q[1]), r: 3 }, `fill:${scol(i)};stroke:var(--bg);stroke-width:2`);
      });
    }
    const box = div("weft-tip");
    const title = div();
    title.style.fontWeight = "600";
    title.textContent = String(tip.title ?? "");
    box.appendChild(title);
    (Array.isArray(tip.values) ? tip.values : []).forEach((v, i) => {
      const line = div();
      line.style.cssText = "display:flex;align-items:center;column-gap:6px;color:var(--ink-2)";
      const sw = div();
      const sc = round ? color(series[0] && series[0].colors && series[0].colors[hover]) : scol(i);
      sw.style.cssText = `width:8px;height:8px;border-radius:2px;flex:none;background:${sc || "var(--ink-3)"}`;
      const name = round || series.length < 2 || !(series[i] && series[i].name) ? String(v) : `${series[i].name}  ${v}`;
      const t = document.createElement("span");
      t.style.whiteSpace = "pre";
      t.textContent = name;
      line.append(sw, t);
      box.appendChild(line);
    });
    surface.appendChild(box);
    const bw = box.offsetWidth, bh = box.offsetHeight;
    if (row) {
      const [l, t] = tipAcross(row, bw, bh, W, H, anchor);
      box.style.left = l + "px";
      box.style.top = t + "px";
      return;
    }
    let left = anchor + 10;
    if (left + bw > W) left = anchor - 10 - bw;
    box.style.left = Math.max(0, left) + "px";
    box.style.top = Math.max(2, Math.min(tipTop, P.y + P.h - bh)) + "px";
  }

  // The row of bars across at `at`, a fraction up the plot, in pixels: its top and
  // bottom, and where its bars start and end.
  function rowOf(series, at, fx, fy) {
    let lo = at, hi = at, start = Infinity, end = -Infinity;
    for (const s of series) {
      if (!s || s.mark !== "bar" || !Array.isArray(s.bars)) continue;
      for (const q of s.bars) {
        if (!Array.isArray(q) || at < q[2] - 1e-6 || at > q[3] + 1e-6) continue;
        lo = Math.min(lo, q[2]);
        hi = Math.max(hi, q[3]);
        start = Math.min(start, q[0]);
        end = Math.max(end, q[1]);
      }
    }
    if (start === Infinity) start = end = 0;
    return { top: fy(hi), bottom: fy(lo), start: fx(start), end: fx(end) };
  }

  // Where a tip `bw` by `bh` goes in a chart `W` by `H` so it never covers the row of bars
  // across it's for: under the row where it fits, else over it, beside `anchor`; else
  // level with the row, beside its bars' end, or before their start.
  function tipAcross(row, bw, bh, W, H, anchor) {
    const beside = (x) => Math.max(0, x + 10 + bw <= W ? x + 10 : x - 10 - bw);
    if (row.bottom + 6 + bh <= H) return [beside(anchor), row.bottom + 6];
    if (row.top - 6 - bh >= 0) return [beside(anchor), row.top - 6 - bh];
    const top = Math.max(0, Math.min(H - bh, (row.top + row.bottom - bh) / 2));
    if (row.end + 10 + bw <= W) return [row.end + 10, top];
    if (row.start - 10 - bw >= 0) return [row.start - 10 - bw, top];
    return [W - row.end >= row.start ? Math.max(0, W - bw) : 0, top];
  }

  // ---- Pressing and tips.

  function formValues(form, cx) {
    return form.fields.map((f) => [f.name, f.id in cx.state.values ? cx.state.values[f.id] : f.start]);
  }

  // A field's value as a reply's line says it: a list as "a, b", a date range as
  // "from – to".
  function said(v) {
    if (Array.isArray(v)) return v.map((f) => (f && typeof f === "object" ? String(f.name ?? "") : said(f))).join(", ");
    if (v && typeof v === "object" && "from" in v && "to" in v) return `${said(v.from)} – ${said(v.to)}`;
    return v === true ? "yes" : v === false ? "no" : v === null || v === undefined ? "" : String(v);
  }

  // ---- Files (docs/weft-spec.md, "Files"): a file field, a box that takes a drop, and
  // a paste into a view the person pressed in. Each file goes up with opts.upload.

  const FILES_MOST = 10;
  const FILE_BYTES_MOST = 25000000;
  // Lucide's, as the apps draw them.
  const GLYPHS = {
    paperclip: ["m21.44 11.05-9.19 9.19a6 6 0 0 1-8.49-8.49l8.57-8.57A4 4 0 1 1 18 8.84l-8.59 8.57a2 2 0 0 1-2.83-2.83l8.49-8.48"],
    file: ["M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z", "M14 2v4a2 2 0 0 0 2 2h4"],
    x: ["M18 6 6 18", "m6 6 12 12"],
    check: ["M20 6 9 17l-5-5"],
  };

  function glyph(name, size) {
    const svg = svgEl("svg", { viewBox: "0 0 24 24", width: String(size), height: String(size), fill: "none", stroke: "currentColor", "stroke-width": "2", "stroke-linecap": "round", "stroke-linejoin": "round", "aria-hidden": "true" });
    svg.style.flex = "none";
    svg.style.display = "block";
    for (const d of GLYPHS[name]) svg.appendChild(svgEl("path", { d }));
    return svg;
  }

  // Whether `accept` ("image/*,.csv", as the tree has it) takes the File `f`.
  function takes(accept, f) {
    if (typeof accept !== "string" || !accept.trim()) return true;
    const name = String(f.name || "").toLowerCase(), type = String(f.type || "").toLowerCase();
    return accept.split(",").some((p) => {
      p = p.trim().toLowerCase();
      if (!p) return false;
      if (p[0] === ".") return name.endsWith(p);
      if (p.endsWith("/*")) return type.startsWith(p.slice(0, -1));
      return type === p;
    });
  }

  // The Files in `list` a field or a box takes (of a kind it takes, 25 MB at most each,
  // 10 at most, one unless it takes more), uploaded with opts.upload, as a view gets
  // them: [{file, name, mime, size, w, h}], `w` and `h` for a picture.
  async function uploaded(list, accept, multiple, cx) {
    const up = cx.opts && typeof cx.opts.upload === "function" ? cx.opts.upload : null;
    if (!up) return [];
    const chosen = Array.from(list || []).filter((f) => f && f.size <= FILE_BYTES_MOST && takes(accept, f)).slice(0, multiple ? FILES_MOST : 1);
    const out = [];
    for (const f of chosen) {
      try {
        const r = await up(f);
        if (!r || typeof r.file !== "string") continue;
        const g = { file: r.file, name: String(r.name ?? f.name), mime: String(r.mime ?? f.type), size: Number(r.size ?? f.size) };
        const w = r.w ?? r.width, h = r.h ?? r.height;
        if (w > 0 && h > 0) Object.assign(g, { w, h });
        out.push(g);
      } catch (e) {
        console.error(e);
      }
    }
    return out;
  }

  // Asks the browser for files, as `accept` and `multiple` say.
  function pick(accept, multiple, then) {
    const f = document.createElement("input");
    f.type = "file";
    if (typeof accept === "string" && accept) f.accept = accept;
    f.multiple = !!multiple;
    f.addEventListener("change", () => {
      if (f.files && f.files.length) then(f.files);
    });
    f.click();
  }

  // `el` takes files dropped on it, lit in the agent's colour while one is over it, and
  // pasted into the view when it's the nearest to what the person pressed (pasteOn).
  function droppable(el, take) {
    el.setAttribute("data-weft-drop", "");
    el.__weftTake = take;
    let depth = 0;
    const files = (e) => e.dataTransfer && Array.from(e.dataTransfer.types || []).includes("Files");
    const off = () => {
      depth = 0;
      el.removeAttribute("data-weft-over");
    };
    el.addEventListener("dragenter", (e) => {
      if (!files(e)) return;
      e.preventDefault();
      e.stopPropagation();
      depth += 1;
      el.setAttribute("data-weft-over", "");
    });
    el.addEventListener("dragover", (e) => {
      if (!files(e)) return;
      e.preventDefault();
      e.stopPropagation();
      e.dataTransfer.dropEffect = "copy";
    });
    el.addEventListener("dragleave", (e) => {
      if (!files(e)) return;
      e.stopPropagation();
      depth -= 1;
      if (depth <= 0) off();
    });
    el.addEventListener("drop", (e) => {
      if (!files(e)) return;
      e.preventDefault();
      e.stopPropagation();
      off();
      take(e.dataTransfer.files);
    });
  }

  // A file field: the frame the other fields have, a paperclip and its words in it, and
  // once files are picked, each picture small, its name or how many, and an × to clear.
  function fileField(n, s, cx) {
    const el = div();
    el.style.display = "flex";
    el.style.alignItems = "center";
    el.style.gap = "8px";
    if (!n.s || !Object.keys(n.s).length) apply(el, [["height", "34px"], ["padding", "0 12px"], ["border", "1px solid var(--line-strong)"], ["border-radius", "8px"], ["background", "var(--bg)"], ["font-size", "13px"]]);
    apply(el, decls(s, cx));
    el.setAttribute("data-weft-file", "");
    const off = n.disabled === true;
    if (off) el.setAttribute("data-disabled", "");
    const multiple = n.multiple === true;
    const pictures = typeof n.accept === "string" && n.accept.split(",").every((p) => p.trim().startsWith("image/"));
    const hint = typeof n.placeholder === "string" && n.placeholder ? n.placeholder : pictures ? (multiple ? "Choose photos" : "Choose a photo") : multiple ? "Choose files" : "Choose a file";
    const changed = onChange(n, cx);
    if (!(n.id in cx.state.values)) cx.state.values[n.id] = Array.isArray(n.value) ? n.value : [];
    const paint = () => {
      const list = Array.isArray(cx.state.values[n.id]) ? cx.state.values[n.id] : [];
      el.replaceChildren();
      if (!list.length) {
        const clip = glyph("paperclip", 15);
        clip.style.color = "var(--ink-3)";
        const words = document.createElement("span");
        words.textContent = hint;
        words.style.cssText = "flex:1;min-width:0;color:var(--ink-3);white-space:nowrap;overflow:hidden;text-overflow:ellipsis";
        el.append(clip, words);
        return;
      }
      for (const f of list.slice(0, 4)) {
        if (/^image\//.test(String(f.mime || "")) && typeof f.file === "string") {
          const t = document.createElement("img");
          t.src = fileSrc(f.file, cx);
          t.alt = "";
          t.style.cssText = "width:20px;height:20px;border-radius:4px;object-fit:cover;flex:none;background:var(--raised-2)";
          el.appendChild(t);
        } else {
          const g = glyph("file", 15);
          g.style.color = "var(--ink-3)";
          el.appendChild(g);
        }
      }
      const words = document.createElement("span");
      const all = list.every((f) => /^image\//.test(String(f.mime || "")));
      words.textContent = list.length === 1 ? String(list[0].name || "") : `${list.length} ${all ? "photos" : "files"}`;
      words.style.cssText = "flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis";
      el.appendChild(words);
      if (!off) {
        const x = document.createElement("button");
        x.type = "button";
        x.className = "weft-b";
        x.setAttribute("aria-label", "Clear");
        x.style.cssText = "display:flex;color:var(--ink-3);flex:none";
        x.appendChild(glyph("x", 13));
        x.addEventListener("click", (e) => {
          e.stopPropagation();
          changed([], true);
          paint();
        });
        el.appendChild(x);
      }
    };
    paint();
    if (off) return el;
    const take = (list) =>
      uploaded(list, n.accept, multiple, cx).then((got) => {
        if (!got.length) return;
        changed(got, true);
        paint();
      });
    el.tabIndex = 0;
    el.setAttribute("role", "button");
    el.setAttribute("aria-label", typeof n.label === "string" ? n.label : hint);
    el.addEventListener("click", () => pick(n.accept, multiple, take));
    el.addEventListener("keydown", (e) => {
      if (e.target !== el || (e.key !== "Enter" && e.key !== " ")) return;
      e.preventDefault();
      pick(n.accept, multiple, take);
    });
    droppable(el, take);
    return el;
  }

  // A box that takes a drop: its script hears the files ({handler}), or, without a
  // script, its action goes with them ({drop: true, action, value}). Pressed, when it
  // has no press of its own, it asks for files as a field does.
  function dropBox(el, n, cx) {
    const d = n.drop;
    const multiple = d.multiple !== false;
    const take = (list) =>
      uploaded(list, d.accept, multiple, cx).then((got) => {
        if (!got.length) return;
        if (typeof d.on === "string") emit(cx, { handler: d.on }, got, n.id);
        else if (d.press && typeof d.press.action === "string") emit(cx, Object.assign({ drop: true }, d.press), got, n.id);
      });
    droppable(el, take);
    if (n.press || n.disabled === true) return;
    el.style.cursor = "pointer";
    el.addEventListener("click", (e) => {
      if (e.target.closest && e.target.closest("[data-weft-drop],a[href]") !== el) return;
      pick(d.accept, multiple, take);
    });
  }

  // ---- Dragging (docs/weft-ir.md, "Dragging"): a sortable box's children dragged into a
  // new order, and a node with `drag` onto a box whose `drop` has its group. The page does
  // the drag at its own rate and sends only where it was let go: {from, to} for a sort, as
  // {handler} or {action: "rows"}; {drag: the dragged node's id} for a drop, as {handler}
  // or {action} of its press. The instance decides what comes of it.
  const LIFT_PX = 4;
  const TOUCH_MS = 300;
  const HOLD_MS = 3000;
  function liftShadow(cx) {
    return cx.dark ? "0 10px 24px #0000008c, 0 2px 6px #00000066" : "0 10px 24px #11111324, 0 2px 6px #11111314";
  }

  // Whether a press at `t` is one a drag shouldn't take: a field, a link or a control.
  function ownPress(t, el) {
    const c = t && t.closest && t.closest("input,select,textarea,a[href],[data-weft-file],[data-weft-drag-skip]");
    return !!(c && el.contains(c));
  }

  // A drawing of `el` over everything at its place, lifted, which follows the pointer.
  function ghostOf(el, cx) {
    const r = el.getBoundingClientRect();
    const g = el.cloneNode(true);
    for (const x of [g, ...g.querySelectorAll("[data-weft]")]) x.removeAttribute("data-weft");
    g.setAttribute("data-weft-lifted", "");
    Object.assign(g.style, { position: "fixed", left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px", margin: "0", zIndex: "1000", pointerEvents: "none", boxShadow: liftShadow(cx), transition: "none", transform: cx.still ? "none" : "scale(1.02)", opacity: "1", visibility: "visible", boxSizing: "border-box" });
    cx.container.appendChild(g);
    return { g, r };
  }

  // A press on `el` that moves LIFT_PX lifts it, or with a finger, one held TOUCH_MS
  // without moving, so a swipe still scrolls: `lift(e)` starts the drag and gives its
  // moves and let-go, `{move(e), up(e), cancel()}`, or null when it doesn't lift.
  function liftable(el, cx, lift) {
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || ownPress(e.target, el)) return;
      // The innermost that drags takes it.
      e.stopPropagation();
      const x0 = e.clientX, y0 = e.clientY, pid = e.pointerId;
      const touch = e.pointerType === "touch";
      let drag = null;
      const start = () => {
        drag = lift(e);
        if (!drag) return end();
        document.body.style.userSelect = "none";
        if (touch && navigator.vibrate) navigator.vibrate(10);
      };
      const timer = touch ? setTimeout(start, TOUCH_MS) : 0;
      const move = (m) => {
        if (m.pointerId !== pid) return;
        if (!drag) {
          if (Math.hypot(m.clientX - x0, m.clientY - y0) < LIFT_PX) return;
          // A finger that moves before it's held scrolls.
          if (touch) return end();
          start();
          if (!drag) return;
        }
        m.preventDefault();
        drag.move(m);
      };
      // Once lifted, a finger's moves drag rather than scroll.
      const still = (t) => {
        if (drag) t.preventDefault();
      };
      const end = () => {
        clearTimeout(timer);
        window.removeEventListener("pointermove", move, true);
        window.removeEventListener("pointerup", up, true);
        window.removeEventListener("pointercancel", cancel, true);
        window.removeEventListener("keydown", key, true);
        window.removeEventListener("touchmove", still, { capture: true });
        document.body.style.userSelect = "";
      };
      const up = (u) => {
        if (u.pointerId !== pid) return;
        end();
        if (!drag) return;
        // The click a let-go makes isn't a press.
        const swallow = (c) => {
          c.stopPropagation();
          c.preventDefault();
        };
        window.addEventListener("click", swallow, { capture: true, once: true });
        setTimeout(() => window.removeEventListener("click", swallow, true), 60);
        // Where it was let go, which the last move may not have been.
        drag.move(u);
        drag.up(u);
      };
      const cancel = (c) => {
        if (c.pointerId !== pid) return;
        end();
        if (drag) drag.cancel();
      };
      const key = (k) => {
        if (k.key !== "Escape" || !drag) return;
        k.preventDefault();
        end();
        drag.cancel();
      };
      window.addEventListener("pointermove", move, true);
      window.addEventListener("pointerup", up, true);
      window.addEventListener("pointercancel", cancel, true);
      window.addEventListener("keydown", key, true);
      if (touch) window.addEventListener("touchmove", still, { capture: true, passive: false });
    });
  }

  // The `scroll` around `el` the pointer `y`, `x` is near the edge of, scrolled toward it.
  function edgeScroll(el, x, y) {
    for (let up = el.parentElement; up && !up.classList.contains("weft-view"); up = up.parentElement) {
      const cs = getComputedStyle(up);
      const sy = /(auto|scroll)/.test(cs.overflowY) && up.scrollHeight > up.clientHeight;
      const sx = /(auto|scroll)/.test(cs.overflowX) && up.scrollWidth > up.clientWidth;
      if (!sy && !sx) continue;
      const r = up.getBoundingClientRect();
      const by = (d) => Math.max(-12, Math.min(12, d));
      if (sy && y < r.top + 40) up.scrollTop -= by(12 * (1 - (y - r.top) / 40));
      else if (sy && y > r.bottom - 40) up.scrollTop += by(12 * (1 - (r.bottom - y) / 40));
      if (sx && x < r.left + 40) up.scrollLeft -= by(12 * (1 - (x - r.left) / 40));
      else if (sx && x > r.right - 40) up.scrollLeft += by(12 * (1 - (r.right - x) / 40));
      return;
    }
  }

  // After a let-go, the view drawn again shows what came of it; if none comes, the one
  // drawn now is drawn again.
  function holdUntilDrawn(cx) {
    const root = cx.root, view = cx.view, opts = cx.opts;
    setTimeout(() => {
      if (root.__weft && root.__weft.state && root.__weft.state.cx === cx) render(view, root, opts);
    }, HOLD_MS);
  }

  // A sortable box: each child lifts, and the others ease aside to open its gap where
  // it'd land.
  function sortable(el, n, cx) {
    const items = () => [...el.children].filter((c) => c.hasAttribute("data-weft"));
    // Its children lift to sort, not to drag elsewhere, and their words don't select.
    el.__weftSorts = true;
    for (const child of items()) {
      child.setAttribute("data-weft-control", "");
      liftable(child, cx, (e) => {
        // A new order that shows before the view is drawn again waits for it: its places
        // now aren't the instance's.
        if (el.__weftHeld) return null;
        const list = items();
        const from = list.indexOf(child);
        if (from < 0) return null;
        const rects = list.map((c) => c.getBoundingClientRect());
        const cs = getComputedStyle(el);
        const grid = cs.display.includes("grid") || cs.flexWrap === "wrap";
        const across = !grid && cs.display.includes("flex") && cs.flexDirection.startsWith("row");
        const size = across ? rects[from].width + (parseFloat(cs.columnGap) || 0) : rects[from].height + (parseFloat(cs.rowGap) || 0);
        const { g, r } = ghostOf(child, cx);
        const dx0 = e.clientX - r.left, dy0 = e.clientY - r.top;
        child.style.visibility = "hidden";
        const ease = cx.still ? "none" : "transform 200ms cubic-bezier(0, 0, 0.58, 1)";
        for (const c of list) if (c !== child) c.style.transition = ease;
        let to = from;
        const place = (m) => {
          if (grid) {
            let best = from, far = Infinity;
            rects.forEach((q, k) => {
              const d = Math.hypot(m.clientX - (q.left + q.width / 2), m.clientY - (q.top + q.height / 2));
              if (d < far) { far = d; best = k; }
            });
            return best;
          }
          const p = across ? m.clientX : m.clientY;
          let k = 0;
          rects.forEach((q, i) => {
            if (i !== from && (across ? q.left + q.width / 2 : q.top + q.height / 2) < p) k += 1;
          });
          return k;
        };
        const lay = () => {
          list.forEach((c, k) => {
            if (c === child) return;
            let shift = "";
            if (grid) {
              const at = k > from && k <= to ? k - 1 : k < from && k >= to ? k + 1 : k;
              if (at !== k) shift = `translate(${rects[at].left - rects[k].left}px, ${rects[at].top - rects[k].top}px)`;
            } else if (from < to && k > from && k <= to) shift = across ? `translateX(${-size}px)` : `translateY(${-size}px)`;
            else if (from > to && k >= to && k < from) shift = across ? `translateX(${size}px)` : `translateY(${size}px)`;
            c.style.transform = shift;
          });
        };
        // Where the gap is, in the page: the slot the lifted one eases into.
        const slot = () => {
          if (grid || to === from) return rects[to];
          const q = rects[from];
          const off = from < to ? rects[to][across ? "right" : "bottom"] - q[across ? "right" : "bottom"] : rects[to][across ? "left" : "top"] - q[across ? "left" : "top"];
          return across ? { left: q.left + off, top: q.top } : { left: q.left, top: q.top + off };
        };
        const settle = () => {
          for (const c of list) {
            c.style.transition = "none";
            c.style.transform = "";
          }
          child.style.visibility = "";
          g.remove();
        };
        return {
          move(m) {
            g.style.left = m.clientX - dx0 + "px";
            g.style.top = m.clientY - dy0 + "px";
            edgeScroll(el, m.clientX, m.clientY);
            const k = place(m);
            if (k !== to) {
              to = k;
              lay();
            }
          },
          up() {
            const s = slot();
            const done = () => {
              settle();
              if (to === from) return;
              // The new order shows until the view is drawn again with it.
              const now = items();
              const moved = now[from];
              now.splice(from, 1);
              el.insertBefore(moved, now[to] || null);
              el.__weftHeld = true;
              if (n.sort.on) emit(cx, { handler: n.sort.on }, { from, to }, n.id);
              else emit(cx, { action: "rows" }, { from, to }, n.id);
              holdUntilDrawn(cx);
            };
            if (cx.still || !g.animate) return done();
            g.animate([{ left: g.style.left, top: g.style.top, transform: g.style.transform }, { left: s.left + "px", top: s.top + "px", transform: "none" }], { duration: 150, easing: "ease-out", fill: "forwards" }).onfinish = done;
          },
          cancel() {
            to = from;
            lay();
            settle();
          },
        };
      });
    }
  }

  // A node that drags to a box of its group: lifted at the pointer, faded where it was,
  // and the drop of its group under the pointer lit.
  function draggable(el, n, cx) {
    const group = String(n.drag.group || "");
    liftable(el, cx, (e) => {
      // A sortable's child sorts, as the desktop and the iPhone have it.
      if (el.parentElement && el.parentElement.__weftSorts) return null;
      const { g, r } = ghostOf(el, cx);
      const dx0 = e.clientX - r.left, dy0 = e.clientY - r.top;
      el.style.opacity = "0.35";
      let lit = null;
      const light = (to) => {
        if (lit === to) return;
        if (lit) lit.removeAttribute("data-weft-lit");
        lit = to;
        if (lit) lit.setAttribute("data-weft-lit", "");
      };
      const under = (m) => {
        const at = document.elementFromPoint(m.clientX, m.clientY);
        let box = at && at.closest && at.closest("[data-weft-drop-group]");
        while (box && box.getAttribute("data-weft-drop-group") !== group) box = box.parentElement && box.parentElement.closest("[data-weft-drop-group]");
        return box && cx.container.contains(box) && !el.contains(box) ? box : null;
      };
      const back = () => {
        light(null);
        const done = () => {
          g.remove();
          el.style.opacity = "";
        };
        if (cx.still || !g.animate) return done();
        g.animate([{ left: g.style.left, top: g.style.top }, { left: r.left + "px", top: r.top + "px", transform: "none" }], { duration: 200, easing: "ease-out", fill: "forwards" }).onfinish = done;
      };
      return {
        move(m) {
          g.style.left = m.clientX - dx0 + "px";
          g.style.top = m.clientY - dy0 + "px";
          edgeScroll(el, m.clientX, m.clientY);
          light(under(m));
        },
        up() {
          const box = lit;
          if (!box) return back();
          light(null);
          const id = box.getAttribute("data-weft");
          const d = box.__weftDrop;
          if (cx.still || !g.animate) g.remove();
          else g.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 150, fill: "forwards" }).onfinish = () => g.remove();
          if (d && typeof d.on === "string") emit(cx, { handler: d.on }, { drag: n.id }, id);
          else if (d && d.press && typeof d.press.action === "string") emit(cx, { action: d.press.action }, { drag: n.id }, id);
          holdUntilDrawn(cx);
        },
        cancel: back,
      };
    });
  }

  // A box that takes what's dragged of its group, lit while it's over it.
  function groupDrop(el, n) {
    el.setAttribute("data-weft-drop-group", String(n.drop.group));
    el.__weftDrop = n.drop;
  }

  // A paste of files into a view the person last pressed in goes to the drop nearest
  // what they pressed, or its first.
  // The views that take a paste, and the one pressed in last with the nodes the press
  // was in, innermost first. One pair of listeners for all of them; a view gone from
  // the page is let go at the next press.
  const pasting = { roots: new Set(), armed: null, ids: [] };
  function pasteOn(root) {
    if (pasting.roots.has(root)) return;
    if (!pasting.roots.size && !pasting.listening) {
      pasting.listening = true;
      document.addEventListener(
        "pointerdown",
        (e) => {
          pasting.armed = null;
          pasting.ids = [];
          for (const r of [...pasting.roots]) {
            if (!r.isConnected) pasting.roots.delete(r);
            else if (r.contains(e.target)) pasting.armed = r;
          }
          for (let at = pasting.armed ? e.target : null; at && at !== pasting.armed; at = at.parentElement) {
            if (at.hasAttribute && at.hasAttribute("data-weft")) pasting.ids.push(at.getAttribute("data-weft"));
          }
        },
        true,
      );
      document.addEventListener("paste", (e) => {
        const root = pasting.armed;
        if (!root || !root.isConnected) return;
        const files = e.clipboardData && e.clipboardData.files;
        if (!files || !files.length) return;
        let to = null;
        for (const id of pasting.ids) {
          const at = id ? root.querySelector(`[data-weft="${CSS.escape(id)}"]`) : null;
          if (at && at.hasAttribute("data-weft-drop")) {
            to = at;
            break;
          }
        }
        to = to || root.querySelector("[data-weft-drop]");
        if (!to || typeof to.__weftTake !== "function") return;
        e.preventDefault();
        to.__weftTake(files);
      });
    }
    pasting.roots.add(root);
  }

  function emit(cx, press, value, id) {
    const on = cx.opts && typeof cx.opts.onPress === "function" ? cx.opts.onPress : null;
    if (on) {
      try {
        if (on(press, value, id) !== false) return;
      } catch (e) {
        console.error(e);
        return;
      }
    }
    if (press.confirm && !window.confirm(String(press.confirm))) return;
    if (press.action === "open" && typeof value === "string" && /^https?:\/\//i.test(value)) window.open(value, "_blank", "noopener");
    else if (press.action === "copy" && navigator.clipboard) navigator.clipboard.writeText(said(typeof value === "object" && value ? JSON.stringify(value) : value)).catch(() => {});
    cx.root.dispatchEvent(new CustomEvent("weft:press", { bubbles: true, detail: { press, value, node: id } }));
  }

  function pressable(el, n, cx) {
    const p = n.press && typeof n.press === "object" ? n.press : {};
    el.style.cursor = "pointer";
    if (!el.hasAttribute("role")) el.setAttribute("role", "button");
    el.tabIndex = 0;
    const go = (e) => {
      e.stopPropagation();
      // Its particles burst at once, here, before what the press asks of the view.
      if (n.fx && typeof n.fx.burst === "string") burst(cx.state, n.fx.burst);
      if (p.submit === true) {
        const form = cx.form;
        if (!form) return;
        const fp = form.press;
        const vals = formValues(form, cx);
        const press = { submit: true };
        if (typeof fp.handler === "string") press.handler = fp.handler;
        else press.action = fp.action;
        if (p.confirm || fp.confirm) press.confirm = p.confirm || fp.confirm;
        const value = press.action === "reply" ? vals.map(([k, v]) => `${k}: ${said(v)}`).join("\n") : Object.fromEntries(vals);
        // Sent as the form, which the instance checks by its fields.
        emit(cx, press, value, form.node || n.id);
        sentFrom(el);
      } else if (typeof p.sheet === "string") openSheet(cx, p.sheet);
      else if (typeof p.handler === "string") emit(cx, { handler: p.handler }, null, n.id);
      else if (typeof p.action === "string") emit(cx, Object.assign({}, p), p.value === undefined ? null : p.value, n.id);
    };
    el.addEventListener("click", (e) => {
      if (e.target.closest && e.target.closest("a[href]")) return;
      go(e);
    });
    el.addEventListener("keydown", (e) => {
      if (e.target !== el || (e.key !== "Enter" && e.key !== " ")) return;
      e.preventDefault();
      go(e);
    });
  }

  // ---- Menus and sheets (docs/weft-spec.md, "Menus and sheets"): a node's menu, as a
  // popover under its button or at a right click, and a sheet, as a dialog over the page.

  // The menu open now, one in the page at a time.
  let menuOpen = null;

  function closeMenu() {
    if (!menuOpen) return;
    const m = menuOpen;
    menuOpen = null;
    if (m.isConnected) {
      try {
        if (m.matches(":popover-open")) m.hidePopover();
      } catch (e) {
        // Not a popover where the browser has none.
      }
      m.remove();
    }
  }

  function menuOn(el, n, cx) {
    const m = n.menu;
    // A locked node's menu doesn't open, as its press doesn't go.
    if (n.disabled === true) return;
    if (!Array.isArray(m.items)) return;
    const open = (x, y, under) => {
      closeMenu();
      const panel = div("weft-menu");
      panel.setAttribute("role", "menu");
      panel.setAttribute("popover", "auto");
      // The view's own colours, as its theme has them.
      for (const k of ["bg", "raised", "raised-2", "hover", "line", "line-strong", "ink", "ink-2", "ink-3", "bad", "button", "button-ink"]) {
        const v = getComputedStyle(cx.container).getPropertyValue(`--${k}`);
        if (v) panel.style.setProperty(`--${k}`, v);
      }
      panel.style.setProperty("--weft-accent", getComputedStyle(cx.container).getPropertyValue("--weft-accent"));
      menuRows(panel, m.items, n, cx, 0);
      (el.closest("dialog") || document.body).appendChild(panel);
      menuOpen = panel;
      panel.addEventListener("toggle", (e) => {
        if (e.newState === "closed" && menuOpen === panel) closeMenu();
      });
      try {
        panel.showPopover();
      } catch (e) {
        // Without popovers it's an ordinary box over the page, closed by a press outside.
        setTimeout(() => document.addEventListener("pointerdown", (d) => !panel.contains(d.target) && closeMenu(), { once: true }));
      }
      const w = panel.offsetWidth, h = panel.offsetHeight, M = 8;
      const left = under ? x - w : x;
      const top = y + h + M > innerHeight && under ? under.top - h - 4 : y;
      panel.style.left = Math.max(M, Math.min(left, innerWidth - w - M)) + "px";
      panel.style.top = Math.max(M, Math.min(top, innerHeight - h - M)) + "px";
      if (!cx.still && panel.animate) panel.animate([{ opacity: 0, transform: "translateY(-4px)" }, { opacity: 1, transform: "none" }], { duration: 120, easing: "ease-out" });
      const first = panel.querySelector("[role=menuitem]:not([aria-disabled])");
      if (first) first.focus({ preventScroll: true });
    };
    if (m.on === "context") {
      el.addEventListener("contextmenu", (e) => {
        e.preventDefault();
        e.stopPropagation();
        open(e.clientX, e.clientY, null);
      });
      return;
    }
    el.style.cursor = "pointer";
    if (!el.hasAttribute("role")) el.setAttribute("role", "button");
    el.setAttribute("aria-haspopup", "menu");
    if (el.tabIndex < 0) el.tabIndex = 0;
    const go = (e) => {
      e.stopPropagation();
      if (menuOpen && menuOpen.__weftOn === el) return closeMenu();
      const r = el.getBoundingClientRect();
      open(r.right, r.bottom + 4, r);
      if (menuOpen) menuOpen.__weftOn = el;
    };
    el.addEventListener("click", go);
    el.addEventListener("keydown", (e) => {
      if (e.target !== el || (e.key !== "Enter" && e.key !== " ")) return;
      e.preventDefault();
      go(e);
    });
  }

  // The rows of a menu's `items` into `panel`: an item's icon, words, keys and check, a
  // submenu beside it on hover, and an item that asks first asking in the menu.
  function menuRows(panel, items, n, cx, depth) {
    for (const it of items) {
      if (!it || typeof it !== "object") continue;
      if (it.divider === true) {
        panel.appendChild(div("weft-menu-line"));
        continue;
      }
      const row = document.createElement("div");
      row.className = "weft-menu-row";
      row.setAttribute("role", it.checked === undefined ? "menuitem" : "menuitemcheckbox");
      if (it.checked !== undefined) row.setAttribute("aria-checked", String(it.checked === true));
      row.tabIndex = -1;
      if (it.danger === true) row.setAttribute("data-danger", "");
      if (it.disabled === true) row.setAttribute("aria-disabled", "true");
      const mark = div("weft-menu-icon");
      if (Array.isArray(it.ops) && it.ops.length) mark.appendChild(drawing(it.ops, [0, 0, 24, 24], false, cx));
      row.appendChild(mark);
      const words = div("weft-menu-words");
      words.textContent = String(it.label || "");
      row.appendChild(words);
      if (typeof it.keys === "string" && it.keys) {
        const k = div("weft-menu-keys");
        k.textContent = it.keys;
        row.appendChild(k);
      }
      if (it.checked === true) {
        const c = div("weft-menu-end");
        c.appendChild(glyph("check", 14));
        row.appendChild(c);
      }
      const subs = Array.isArray(it.items) && depth === 0 ? it.items : null;
      if (subs) {
        const c = div("weft-menu-end");
        c.appendChild(chevron("right"));
        row.appendChild(c);
        row.setAttribute("aria-haspopup", "menu");
        let sub = null;
        const show = () => {
          panel.querySelectorAll(":scope > .weft-menu-sub").forEach((s) => s !== sub && s.remove());
          if (sub && sub.isConnected) return;
          sub = div("weft-menu weft-menu-sub");
          sub.setAttribute("role", "menu");
          menuRows(sub, subs, n, cx, 1);
          panel.appendChild(sub);
          const r = row.getBoundingClientRect(), p = panel.getBoundingClientRect();
          const right = p.right + sub.offsetWidth + 8 < innerWidth;
          sub.style.left = (right ? p.width - 1 : -sub.offsetWidth + 1) + "px";
          sub.style.top = r.top - p.top - 5 + "px";
        };
        row.addEventListener("mouseenter", show);
        row.addEventListener("click", (e) => {
          e.stopPropagation();
          show();
          const f = sub && sub.querySelector("[role^=menuitem]:not([aria-disabled])");
          if (f) f.focus({ preventScroll: true });
        });
      } else {
        row.addEventListener("mouseenter", () => panel.querySelectorAll(":scope > .weft-menu-sub").forEach((s) => s.remove()));
        if (it.disabled !== true && it.press && typeof it.press === "object") {
          const run = () => {
            closeMenu();
            const p = it.press;
            if (typeof p.handler === "string") emit(cx, { handler: p.handler }, null, n.id);
            else if (typeof p.sheet === "string") openSheet(cx, p.sheet);
            else if (typeof p.action === "string") {
              const press = Object.assign({}, p);
              delete press.confirm;
              emit(cx, press, p.value === undefined ? null : p.value, n.id);
            }
          };
          row.addEventListener("click", (e) => {
            e.stopPropagation();
            const q = it.press.confirm;
            if (typeof q === "string" && q) ask(panel, q, it, run);
            else run();
          });
        }
      }
      row.addEventListener("keydown", (e) => {
        const rows = [...row.parentElement.querySelectorAll(":scope > [role^=menuitem]:not([aria-disabled])")];
        const at = rows.indexOf(row);
        if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const to = rows[(at + (e.key === "ArrowDown" ? 1 : rows.length - 1)) % rows.length];
          if (to) to.focus({ preventScroll: true });
        } else if (e.key === "Enter" || e.key === " " || (e.key === "ArrowRight" && subs)) {
          e.preventDefault();
          row.click();
        } else if (e.key === "ArrowLeft" && depth > 0) {
          e.preventDefault();
          const up = row.parentElement;
          up.remove();
        } else if (e.key === "Escape") closeMenu();
      });
      panel.appendChild(row);
    }
  }

  // An item that asks first: its question in the menu, in place of its rows, with Cancel
  // and the item's own words.
  function ask(panel, words, it, run) {
    const kept = [...panel.childNodes];
    const q = div("weft-menu-ask");
    q.textContent = words;
    const acts = div("weft-menu-acts");
    const b = (words, cls, then) => {
      const e = document.createElement("button");
      e.type = "button";
      e.className = "weft-b " + cls;
      e.textContent = words;
      e.addEventListener("click", (ev) => {
        ev.stopPropagation();
        then();
      });
      acts.appendChild(e);
      return e;
    };
    b("Cancel", "weft-menu-cancel", () => panel.replaceChildren(...kept));
    const yes = b(String(it.label || "OK"), it.danger === true ? "weft-menu-yes weft-menu-bad" : "weft-menu-yes", run);
    panel.replaceChildren(q, acts);
    yes.focus({ preventScroll: true });
  }

  // A sheet: a dialog over the page, the agent's thread and the view's title at its top,
  // which the view can't draw over, then its title and what's in it.
  function sheet(n, s, cx) {
    const d = document.createElement("dialog");
    d.className = "weft-sheet";
    const name = typeof n.name === "string" && n.name ? n.name : null;
    const key = name || String(n.id);
    if (!cx.state.sheets) cx.state.sheets = { open: new Set(), shut: new Set(), shown: new Set(), els: {} };
    const st = cx.state.sheets;
    st.els[key] = d;
    d.__weftState = st;
    if (name) d.setAttribute("data-weft-sheet", name);
    const head = div("weft-sheet-head");
    const mark = liveMark("slow");
    head.appendChild(mark);
    const who = div("weft-sheet-who");
    who.textContent = String(cx.view.title || "");
    head.appendChild(who);
    const x = document.createElement("button");
    x.type = "button";
    x.className = "weft-b weft-sheet-x";
    x.setAttribute("aria-label", "Close");
    x.appendChild(glyph("x", 16));
    x.addEventListener("click", () => d.close());
    head.appendChild(x);
    d.appendChild(head);
    const body = div("weft-sheet-body");
    const h = div("weft-sheet-title");
    h.setAttribute("role", "heading");
    h.setAttribute("aria-level", "2");
    h.textContent = String(n.title || "");
    body.appendChild(h);
    const inside = div();
    inside.style.display = "flex";
    inside.style.flexDirection = "column";
    apply(inside, decls(s, cx));
    for (const k of kids(n)) inside.appendChild(node(k, cx));
    body.appendChild(inside);
    d.appendChild(body);
    // A press on the dim around it closes it.
    d.addEventListener("click", (e) => {
      if (e.target !== d) return;
      const r = d.getBoundingClientRect();
      if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close();
    });
    d.addEventListener("close", () => {
      // Taken out of the page by a new drawing: that drawing has it.
      if (!d.isConnected) return;
      // Closed by a form sent in it: nothing more to do, this once.
      if (d.__weftQuiet) {
        d.__weftQuiet = false;
        return;
      }
      st.open.delete(key);
      st.shown.delete(key);
      if (n.open === true) st.shut.add(key);
      if (typeof n.close === "string" && n.close) emit(cx, { handler: n.close }, null, n.id);
    });
    if (n.open !== true) st.shut.delete(key);
    const shown = n.open === true ? !st.shut.has(key) : name !== null && st.open.has(name);
    if (shown) cx.after.push(() => showSheet(d, key, cx));
    else st.shown.delete(key);
    return d;
  }

  function showSheet(d, key, cx) {
    const st = cx.state.sheets;
    if (!d.isConnected || d.open) return;
    try {
      d.showModal();
    } catch (e) {
      d.setAttribute("open", "");
    }
    if (st.shown.has(key)) return;
    st.shown.add(key);
    if (!cx.still && d.animate) d.animate([{ opacity: 0, transform: "translateY(8px)" }, { opacity: 1, transform: "none" }], { duration: 180, easing: "cubic-bezier(0, 0, 0.58, 1)" });
    const f = d.querySelector(".weft-sheet-body input, .weft-sheet-body select, .weft-sheet-body textarea, .weft-sheet-body [tabindex='0']");
    if (f) f.focus({ preventScroll: true });
  }

  // A press asks for the sheet `name`: it opens, as the person's own.
  function openSheet(cx, name) {
    const st = cx.state.sheets;
    if (!st || !st.els[name]) return;
    st.open.add(name);
    showSheet(st.els[name], name, cx);
  }

  // A form sent from inside a sheet opened by its name closes it.
  function sentFrom(el) {
    const d = el.closest && el.closest("dialog.weft-sheet[data-weft-sheet]");
    if (!d) return;
    const st = d.__weftState;
    d.__weftQuiet = true;
    if (st) {
      st.open.delete(d.getAttribute("data-weft-sheet"));
      st.shown.delete(d.getAttribute("data-weft-sheet"));
    }
    d.close();
  }

  function tipOn(el, words, cx) {
    let box = null;
    el.addEventListener("mouseenter", () => {
      box = div("weft-tip");
      box.textContent = words;
      box.style.whiteSpace = "normal";
      box.style.maxWidth = "280px";
      cx.container.appendChild(box);
      const c = cx.container.getBoundingClientRect(), r = el.getBoundingClientRect();
      const left = Math.max(0, Math.min(r.left - c.left + r.width / 2 - box.offsetWidth / 2, c.width - box.offsetWidth));
      box.style.left = left + "px";
      box.style.top = r.bottom - c.top + 6 + "px";
    });
    el.addEventListener("mouseleave", () => {
      if (box) box.remove();
      box = null;
    });
  }

  // ---- Pointers, wheels and keys (docs/weft-ir.md, "Input").

  const round2 = (v) => Math.round(v * 100) / 100;

  // Where the event `e` is on the node `n` drawn as `el`: in its own pixels from its top
  // left, or in a drawing's viewBox space.
  function local(el, n, e) {
    const r = el.getBoundingClientRect();
    let x = e.clientX - r.left, y = e.clientY - r.top;
    if (n.t === "draw" && Array.isArray(n.vb) && n.vb.length === 4) {
      // Zoomed, in the part of its drawing on show.
      const [vx, vy, vw, vh] = (Array.isArray(el.__weftVb) ? el.__weftVb : n.vb).map(Number);
      const w = Math.max(r.width, 1e-6), h = Math.max(r.height, 1e-6);
      if (n.fit === "fill") {
        x = vx + (x / w) * vw;
        y = vy + (y / h) * vh;
      } else {
        const k = Math.max(Math.min(w / Math.max(vw, 1e-6), h / Math.max(vh, 1e-6)), 1e-6);
        x = vx + (x - (w - vw * k) / 2) / k;
        y = vy + (y - (h - vh * k) / 2) / k;
      }
    }
    return { x: round2(x), y: round2(y), shift: e.shiftKey, alt: e.altKey, ctrl: e.ctrlKey, meta: e.metaKey };
  }

  function pointer(el, n, e) {
    return Object.assign(local(el, n, e), { id: e.pointerId ?? 1, kind: e.pointerType || "mouse", buttons: e.buttons ?? 0 });
  }

  // A move, hover or wheel, sent once a frame at most: the newest for each handler and
  // pointer, a wheel's turns added up.
  function soon(state, handler, value, id, add) {
    const key = handler + " " + ((value && value.id) ?? 1);
    const had = state.queued.get(key);
    if (add && had && had.value && value) value = Object.assign({}, value, { dx: round2(had.value.dx + value.dx), dy: round2(had.value.dy + value.dy) });
    state.queued.set(key, { handler, value, id });
    if (state.flushing) return;
    state.flushing = true;
    const go = () => {
      const wait = FRAME_MS - (performance.now() - state.flushed);
      if (wait > 0) return setTimeout(go, wait);
      state.flushing = false;
      flush(state);
    };
    requestAnimationFrame(go);
  }

  function flush(state) {
    if (!state.queued.size) return;
    state.flushed = performance.now();
    const all = [...state.queued];
    state.queued.clear();
    for (const [, q] of all) emit(state.cx, { handler: q.handler }, q.value, q.id);
  }

  // What's sent at once (a press, a let-go, a key) goes after the moves before it.
  function now(state, handler, value, id) {
    flush(state);
    emit(state.cx, { handler }, value, id);
  }

  // The node drawn now with id `id`, and its element, after the view drew again.
  function drawnNow(state, id) {
    const el = state.root && state.root.querySelector(`[data-weft="${cssId(id)}"]`);
    const n = state.pointed[id];
    return el && n ? { el, n } : null;
  }

  function pointable(el, n, cx) {
    const ptr = n.ptr;
    const state = cx.state;
    state.pointed[n.id] = n;
    if (typeof ptr.move === "string") el.style.touchAction = "none";
    if (typeof ptr.down === "string" || typeof ptr.move === "string" || typeof ptr.up === "string") {
      el.addEventListener("pointerdown", (e) => {
        // A drag keeps its pointer: its moves come here until it lets go, wherever it is,
        // and the page under it neither scrolls nor selects.
        e.stopPropagation();
        if (typeof ptr.move === "string" || e.pointerType !== "mouse") e.preventDefault();
        state.drags.set(e.pointerId, n.id);
        follow(state);
        if (typeof ptr.down === "string") now(state, ptr.down, pointer(el, n, e), n.id);
      });
    }
    if (typeof ptr.hover === "string") {
      el.addEventListener("pointermove", (e) => {
        if (state.drags.size || e.buttons) return;
        soon(state, ptr.hover, pointer(el, n, e), n.id, false);
      });
      el.addEventListener("pointerleave", () => {
        if (state.drags.size) return;
        // Its leaving comes after the last place it was.
        for (const k of [...state.queued.keys()]) if (state.queued.get(k).handler === ptr.hover) state.queued.delete(k);
        now(state, ptr.hover, null, n.id);
      });
    }
    if (typeof ptr.wheel === "string") {
      el.addEventListener(
        "wheel",
        (e) => {
          e.preventDefault();
          e.stopPropagation();
          const k = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? 400 : 1;
          soon(state, ptr.wheel, Object.assign(local(el, n, e), { dx: round2(e.deltaX * k), dy: round2(e.deltaY * k) }), n.id, true);
        },
        { passive: false },
      );
    }
  }

  // While a pointer is held, the window's moves and let-gos go to the node it pressed.
  function follow(state) {
    if (state.following) return;
    const move = (e) => {
      const id = state.drags.get(e.pointerId);
      if (id === undefined) return;
      const p = drawnNow(state, id);
      if (!p || typeof p.n.ptr.move !== "string") return;
      e.preventDefault();
      soon(state, p.n.ptr.move, pointer(p.el, p.n, e), id, false);
    };
    const up = (e) => {
      const id = state.drags.get(e.pointerId);
      if (id === undefined) return;
      state.drags.delete(e.pointerId);
      const p = drawnNow(state, id);
      if (p && typeof p.n.ptr.up === "string") now(state, p.n.ptr.up, pointer(p.el, p.n, e), id);
      else flush(state);
      if (!state.drags.size) {
        window.removeEventListener("pointermove", move, true);
        window.removeEventListener("pointerup", up, true);
        window.removeEventListener("pointercancel", up, true);
        state.following = false;
      }
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
    state.following = true;
  }

  // Keys go to the view once the person has pressed inside it, until they press
  // elsewhere or press Escape: to the node pressed last with a key handler, or its
  // nearest one above. The page keeps its own shortcuts, and typing in a field.
  function keyable(container, state) {
    if (container.__weftKeys) return;
    container.__weftKeys = true;
    container.addEventListener(
      "pointerdown",
      (e) => {
        const at = e.target.closest && e.target.closest("[data-weft-keys]");
        state.keyTo = at && container.contains(at) ? at.getAttribute("data-weft") : null;
        if (state.keyTo !== null && !(e.target.closest && e.target.closest("input, textarea, select"))) {
          // Its element takes the keys, as a field would, without the page scrolling to it.
          requestAnimationFrame(() => container.focus({ preventScroll: true }));
        }
      },
      true,
    );
    const key = (down) => (e) => {
      if (state.keyTo === null || e.ctrlKey || e.metaKey) return;
      if (e.target.closest && e.target.closest("input, textarea, select")) return;
      if (down && e.key === "Escape") {
        state.keyTo = null;
        container.blur();
        return;
      }
      const keys = state.keyed[state.keyTo];
      const h = keys && keys[down ? "down" : "up"];
      if (typeof h !== "string") return;
      e.preventDefault();
      now(state, h, { key: e.key, code: e.code, shift: e.shiftKey, alt: e.altKey, ctrl: e.ctrlKey, meta: e.metaKey, repeat: !!e.repeat }, state.keyTo);
    };
    container.addEventListener("keydown", key(true));
    container.addEventListener("keyup", key(false));
    container.addEventListener("focusout", (e) => {
      if (!container.contains(e.relatedTarget)) state.keyTo = null;
    });
  }

  // ---- Particles (docs/weft-ir.md, "Particles"): moved here, at the display's rate.

  // The same numbers for the same seed, so a picture of a view is the same each time.
  function seeded(seed) {
    let a = seed >>> 0;
    return () => {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function hashOf(s) {
    let h = 2166136261;
    for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
    return h >>> 0;
  }

  const still = () => !!(window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches);

  function span(v, or) {
    if (Array.isArray(v) && v.length === 2 && v.every((x) => typeof x === "number" && isFinite(x))) return v;
    if (typeof v === "number" && isFinite(v)) return [v, v];
    return or;
  }

  // What an `emit` says, with what it leaves out as the instance starts it.
  function emitOf(e) {
    e = e && typeof e === "object" ? e : {};
    const list = (v, or) => (Array.isArray(v) && v.length ? v : or);
    return {
      count: Math.max(0, Math.min(PARTICLES_MOST, Number(e.count ?? 80) || 0)),
      rate: Math.max(0, Math.min(PARTICLES_MOST, Number(e.rate ?? 0) || 0)),
      x: span(e.x, [0.5, 0.5]), y: span(e.y, [0.5, 0.5]), angle: span(e.angle, [0, 360]), speed: span(e.speed, [100, 300]),
      gravity: span(e.gravity, [0, 0]), wind: span(e.wind, [0, 0]), drag: span(e.drag, [0, 0]), wobble: span(e.wobble, [0, 0]),
      spin: span(e.spin, [0, 0]), life: span(e.life, [1, 2]), size: span(e.size, [4, 8]), fade: span(e.fade, [0.3, 0.3]),
      shape: list(e.shape, ["circle"]), colors: list(e.colors, ["@accent"]), shrink: e.shrink === true,
    };
  }

  // A particles node's system, kept by its id as the view draws again: what's alive,
  // where it last burst, and its canvas.
  function systemOf(state, n) {
    let s = state.fx[n.id];
    if (!s) {
      s = state.fx[n.id] = { id: n.id, parts: [], rand: seeded(hashOf(String(n.id))), carry: 0, seen: false, last: undefined, at: 0, canvas: null, box: null, emit: null, inks: [], raf: 0, shown: true, warm: false };
    }
    s.emit = emitOf(n.emit);
    s.spill = Math.max(0, Math.min(SPILL_MOST, Number(n.spill) || 0));
    s.name = n.name;
    // A burst comes when `burst` changes, not when the view first shows it.
    const b = n.burst === undefined ? undefined : JSON.stringify(n.burst);
    if (s.seen && b !== s.last) s.burstDue = true;
    s.seen = true;
    s.last = b;
    return s;
  }

  function alive(state) {
    let n = 0;
    for (const k in state.fx) n += state.fx[k].parts.length;
    return n;
  }

  // One particle, from where its emitter says, in its box's pixels.
  function spawn(s, w, h) {
    const e = s.emit, r = s.rand;
    const pick = (v) => v[0] + (v[1] - v[0]) * r();
    const a = (pick(e.angle) * Math.PI) / 180, v = pick(e.speed);
    return {
      x: pick(e.x) * w, y: pick(e.y) * h, vx: Math.cos(a) * v, vy: Math.sin(a) * v,
      g: pick(e.gravity), wind: pick(e.wind), drag: Math.min(1, Math.max(0, pick(e.drag))), wob: pick(e.wobble), sway: 0.6 + 0.8 * r(), phase: r() * Math.PI * 2,
      rot: r() * 360, spin: pick(e.spin), age: 0, life: Math.max(0.05, pick(e.life)), size: pick(e.size), fade: Math.min(1, Math.max(0, pick(e.fade))),
      shape: e.shape[Math.floor(r() * e.shape.length)], ink: Math.floor(r() * e.colors.length),
    };
  }

  function step(s, dt, w, h) {
    const out = [];
    for (const p of s.parts) {
      p.vx += p.wind * dt;
      p.vy += p.g * dt;
      const k = Math.pow(1 - p.drag, dt);
      p.vx *= k;
      p.vy *= k;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.rot += p.spin * dt;
      p.age += dt;
      const m = s.spill + p.size + p.wob;
      const gone = p.age >= p.life || (p.y > h + m && p.vy >= 0) || (p.x < -m && p.vx <= 0) || (p.x > w + m && p.vx >= 0);
      if (!gone) out.push(p);
    }
    s.parts = out;
  }

  function burst(state, id) {
    const s = state.fx[id];
    if (!s || still() || !s.box) return;
    const w = s.box.clientWidth, h = s.box.clientHeight;
    const room = Math.max(0, PARTICLES_MOST - alive(state));
    for (let i = 0; i < Math.min(s.emit.count, room); i++) s.parts.push(spawn(s, w, h));
    run(state, s);
  }

  // A stream's particles as they'd be had it been throwing them all along, so snow is
  // already falling when it shows.
  function warm(state, s, w, h) {
    if (s.warm || s.emit.rate <= 0) return;
    s.warm = true;
    const most = s.emit.life[1];
    for (let t = 0; t < most; t += 1 / 30) {
      s.carry += s.emit.rate / 30;
      while (s.carry >= 1 && alive(state) < PARTICLES_MOST) {
        s.carry -= 1;
        s.parts.push(spawn(s, w, h));
      }
      step(s, 1 / 30, w, h);
    }
  }

  function paintParticles(s) {
    const c = s.canvas, box = s.box;
    if (!c || !box) return;
    const w = box.clientWidth, h = box.clientHeight, ratio = window.devicePixelRatio || 1;
    const cw = Math.round((w + 2 * s.spill) * ratio), ch = Math.round((h + 2 * s.spill) * ratio);
    if (c.width !== cw || c.height !== ch) {
      c.width = cw;
      c.height = ch;
    }
    const g = c.getContext("2d");
    if (!g) return;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, cw, ch);
    g.setTransform(ratio, 0, 0, ratio, s.spill * ratio, s.spill * ratio);
    for (const p of s.parts) {
      const left = p.life - p.age, fading = p.life * p.fade;
      const a = fading > 0 && left < fading ? Math.max(0, left / fading) : 1;
      const size = p.size * (s.emit.shrink ? a : 1);
      if (size <= 0 || a <= 0) continue;
      g.globalAlpha = a;
      g.fillStyle = g.strokeStyle = s.inks[p.ink] || "#888";
      g.save();
      g.translate(p.x + (p.wob ? Math.sin(p.age * p.sway * Math.PI * 2 + p.phase) * p.wob : 0), p.y);
      g.rotate((p.rot * Math.PI) / 180);
      shapeOf(g, p.shape, size);
      g.restore();
    }
    g.globalAlpha = 1;
  }

  function shapeOf(g, shape, size) {
    const r = size / 2;
    g.beginPath();
    if (shape === "rect") g.rect(-r, -r * 0.6, size, size * 0.6);
    else if (shape === "triangle") {
      g.moveTo(0, -r);
      g.lineTo(r * 0.866, r * 0.5);
      g.lineTo(-r * 0.866, r * 0.5);
      g.closePath();
    } else if (shape === "star") {
      for (let i = 0; i < 10; i++) {
        const k = i % 2 ? r * 0.45 : r, a = (i * Math.PI) / 5 - Math.PI / 2;
        g.lineTo(Math.cos(a) * k, Math.sin(a) * k);
      }
      g.closePath();
    } else if (shape === "line") {
      g.lineWidth = Math.max(1, size / 6);
      g.lineCap = "round";
      g.moveTo(-r, 0);
      g.lineTo(r, 0);
      g.stroke();
      return;
    } else g.arc(0, 0, r, 0, Math.PI * 2);
    g.fill();
  }

  // Its frames, while it's on screen and has something to move.
  function run(state, s) {
    if (s.raf || still()) return;
    s.at = performance.now();
    const frame = (t) => {
      s.raf = 0;
      if (!s.canvas || !s.canvas.isConnected) return;
      const dt = Math.min(0.05, Math.max(0, (t - s.at) / 1000));
      s.at = t;
      const w = s.box.clientWidth, h = s.box.clientHeight;
      if (s.emit.rate > 0 && s.shown) {
        s.carry += s.emit.rate * dt;
        while (s.carry >= 1) {
          s.carry -= 1;
          if (alive(state) < PARTICLES_MOST) s.parts.push(spawn(s, w, h));
        }
      }
      step(s, dt, w, h);
      paintParticles(s);
      if (s.shown && (s.parts.length || s.emit.rate > 0)) s.raf = requestAnimationFrame(frame);
    };
    s.raf = requestAnimationFrame(frame);
  }

  function particles(n, s, cx) {
    const el = div();
    el.style.display = "block";
    el.style.pointerEvents = "none";
    if (s.pos !== "abs") el.style.position = "relative";
    apply(el, decls(s, cx));
    const sys = systemOf(cx.state, n);
    const c = document.createElement("canvas");
    c.setAttribute("aria-hidden", "true");
    c.style.cssText = `position:absolute;left:${-sys.spill}px;top:${-sys.spill}px;width:calc(100% + ${2 * sys.spill}px);height:calc(100% + ${2 * sys.spill}px);pointer-events:none`;
    el.appendChild(c);
    cx.after.push(() => {
      sys.canvas = c;
      sys.box = el;
      // Its colours as the theme it's in has them, which a canvas can't look up.
      const probe = document.createElement("span");
      el.appendChild(probe);
      sys.inks = sys.emit.colors.map((k) => {
        probe.style.color = color(k) || "";
        return getComputedStyle(probe).color;
      });
      probe.remove();
      const w = el.clientWidth, h = el.clientHeight;
      warm(cx.state, sys, w, h);
      if (sys.burstDue) {
        sys.burstDue = false;
        burst(cx.state, sys.id);
      }
      paintParticles(sys);
      if (typeof IntersectionObserver === "function") {
        if (sys.watch) sys.watch.disconnect();
        sys.watch = new IntersectionObserver((seen) => {
          sys.shown = seen.some((x) => x.isIntersecting);
          if (sys.shown) run(cx.state, sys);
        });
        sys.watch.observe(el);
      }
      run(cx.state, sys);
    });
    return el;
  }

  // ---- Sound (docs/weft-spec.md, "Sound"): a view's sounds and sequencers played with
  // WebAudio against its clock, every second step late by the swing, the steps heard
  // now lit by `current`. A view sounds only after a press in it, while it's on screen,
  // the page is shown and opts.sound isn't false.

  const AUDIO = { ctx: null, out: null, decks: new Map(), buffers: new Map(), looks: new Map(), raf: 0, timer: 0 };
  const VOICES = 32;
  const AHEAD = 0.12;
  const WAVES = { sine: "sine", square: "square", saw: "sawtooth", triangle: "triangle" };
  const FILTERS = { lowpass: "lowpass", highpass: "highpass", bandpass: "bandpass" };

  function audio() {
    if (AUDIO.ctx) return AUDIO.ctx;
    const C = window.AudioContext || window.webkitAudioContext;
    if (!C) return null;
    AUDIO.ctx = new C({ latencyHint: "interactive" });
    AUDIO.out = AUDIO.ctx.createGain();
    AUDIO.out.connect(AUDIO.ctx.destination);
    document.addEventListener("visibilitychange", regate);
    return AUDIO.ctx;
  }

  // What a view's sounds go by: its message and its id, as `view.sound` names them.
  function deckKey(message, id) {
    return (typeof message === "string" ? message : "") + "\u001f" + id;
  }

  // The view's deck: what it plays, kept from one drawing of it to the next.
  function deckOf(key) {
    let d = AUDIO.decks.get(key);
    if (!d) {
      d = { key, sounds: {}, runs: new Map(), voices: [], pressed: false, seen: false, gain: null, opts: {}, container: null, watch: null };
      AUDIO.decks.set(key, d);
    }
    return d;
  }

  function mayPlay(d) {
    return d.pressed && d.seen && !document.hidden && d.opts.sound !== false;
  }

  function regate() {
    const ctx = AUDIO.ctx;
    if (!ctx) return;
    for (const d of AUDIO.decks.values()) {
      if (!d.gain) continue;
      const open = mayPlay(d);
      d.gain.gain.setTargetAtTime(open ? 1 : 0, ctx.currentTime, 0.01);
    }
  }

  // A drum's or a file's samples, fetched and decoded once.
  function buffer(url) {
    const ctx = audio();
    if (!ctx || !url) return null;
    let b = AUDIO.buffers.get(url);
    if (!b) {
      b = { ready: null };
      AUDIO.buffers.set(url, b);
      fetch(url)
        .then((r) => r.arrayBuffer())
        .then((a) => new Promise((ok, bad) => ctx.decodeAudioData(a, ok, bad)))
        .then((decoded) => (b.ready = decoded))
        .catch(() => {});
    }
    return b.ready;
  }

  function drumUrl(name, opts) {
    const d = opts.drums;
    if (typeof d === "string") return d.replace(/\/?$/, "/") + name + ".wav";
    if (d && typeof d === "object" && typeof d[name] === "string") return d[name];
    return null;
  }

  function srcOf(s, cx) {
    if (typeof s.src === "string" && s.src.startsWith("drum:")) return drumUrl(s.src.slice(5), cx.opts);
    if (typeof s.file === "string") return fileSrc(s.file, cx);
    return null;
  }

  // Plays the view's sound `name` at `when` on the clock.
  function voice(d, name, when, volume, pitch) {
    const ctx = AUDIO.ctx;
    const s = d.sounds[name];
    if (!ctx || !s || !d.gain) return;
    const out = ctx.createGain();
    out.gain.value = (typeof s.volume === "number" ? s.volume : 1) * volume;
    out.connect(d.gain);
    const rate = Math.pow(2, (pitch || 0) / 12);
    let src, end;
    if (s.synth && typeof s.synth === "object") {
      const y = s.synth;
      const num = (k, or) => (typeof y[k] === "number" ? y[k] : or);
      const [a, dk, su, ho, re] = [num("attack", 0.005), num("decay", 0.25), num("sustain", 0), num("hold", 0), num("release", 0.08)];
      const f0 = num("freq", 440) * rate;
      if (y.wave === "noise") {
        const len = Math.ceil(ctx.sampleRate * (a + dk + ho + re + 0.05));
        const nb = ctx.createBuffer(1, len, ctx.sampleRate);
        const ch = nb.getChannelData(0);
        for (let i = 0; i < len; i++) ch[i] = Math.random() * 2 - 1;
        src = ctx.createBufferSource();
        src.buffer = nb;
      } else {
        src = ctx.createOscillator();
        src.type = WAVES[y.wave] || "sine";
        src.frequency.setValueAtTime(f0, when);
        if (typeof y.to === "number" && y.to > 0) src.frequency.exponentialRampToValueAtTime(y.to * rate, when + (typeof y.glide === "number" ? y.glide : a + dk + ho));
      }
      const env = ctx.createGain();
      const peak = num("volume", 1);
      env.gain.setValueAtTime(0, when);
      env.gain.linearRampToValueAtTime(peak, when + a);
      env.gain.linearRampToValueAtTime(peak * su, when + a + dk);
      env.gain.setValueAtTime(peak * su, when + a + dk + ho);
      env.gain.linearRampToValueAtTime(0, when + a + dk + ho + re);
      let head = src;
      if (y.filter && typeof y.filter === "object") {
        const f = ctx.createBiquadFilter();
        f.type = FILTERS[y.filter.type] || "lowpass";
        f.frequency.value = typeof y.filter.freq === "number" ? y.filter.freq : 2000;
        f.Q.value = typeof y.filter.q === "number" ? y.filter.q : 0.7;
        head.connect(f);
        head = f;
      }
      head.connect(env);
      env.connect(out);
      end = when + a + dk + ho + re + 0.02;
    } else {
      const b = buffer(srcOf(s, d.cx));
      if (!b) return;
      src = ctx.createBufferSource();
      src.buffer = b;
      src.playbackRate.value = rate;
      src.connect(out);
      end = when + b.duration / rate;
    }
    src.start(Math.max(when, ctx.currentTime));
    src.stop(end);
    const v = { name, src, out, end };
    src.onended = () => {
      d.voices = d.voices.filter((x) => x !== v);
      out.disconnect();
    };
    d.voices.push(v);
    while (d.voices.length > VOICES) {
      const old = d.voices.shift();
      try {
        old.out.gain.setTargetAtTime(0, ctx.currentTime, 0.003);
        old.src.stop(ctx.currentTime + 0.02);
      } catch (e) {}
    }
  }

  // Each sequencer's steps that start before the clock is AHEAD further on.
  function schedule() {
    const ctx = AUDIO.ctx;
    if (!ctx) return;
    let going = false;
    for (const d of AUDIO.decks.values()) {
      for (const r of d.runs.values()) {
        if (!r.playing) continue;
        going = true;
        const seq = r.seq;
        const step = 240 / Math.min(300, Math.max(20, seq.bpm || 120)) / Math.max(1, seq.steps || 16);
        if (r.fresh) {
          r.fresh = false;
          r.next = 0;
          r.grid = ctx.currentTime + 0.03;
        }
        for (;;) {
          const late = r.next % 2 === 1 ? (seq.swing || 0) * step : 0;
          const at = r.grid + late;
          if (at >= ctx.currentTime + AHEAD) break;
          if (mayPlay(d) && at >= ctx.currentTime - 0.01) {
            for (const t of seq.tracks || []) {
              const hit = Array.isArray(t.steps) ? +t.steps[r.next] || 0 : 0;
              if (hit > 0) voice(d, t.sound, at, hit * (typeof t.volume === "number" ? t.volume : 1) * (typeof seq.volume === "number" ? seq.volume : 1), t.pitch || 0);
            }
          }
          r.heads.push([at, r.next]);
          if (r.heads.length > 32) r.heads.shift();
          r.grid += step;
          r.next++;
          if (r.next >= (seq.steps || 16)) {
            r.next = 0;
            if (seq.loop === false) {
              r.playing = false;
              break;
            }
          }
        }
      }
    }
    if (!going && AUDIO.timer) {
      clearInterval(AUDIO.timer);
      AUDIO.timer = 0;
    }
  }

  // The steps heard now lit (`current`): the clock less the output's latency.
  function light() {
    AUDIO.raf = 0;
    const ctx = AUDIO.ctx;
    if (!ctx) return;
    const heard = ctx.currentTime - (ctx.outputLatency || ctx.baseLatency || 0);
    let again = false;
    for (const d of AUDIO.decks.values()) {
      if (!d.container || !d.container.isConnected) continue;
      const now = {};
      for (const [name, r] of d.runs) {
        if (!r.playing) continue;
        again = true;
        let at = null;
        for (const [t, i] of r.heads) if (t <= heard) at = i;
        if (at !== null) now[name] = at;
      }
      for (const el of d.container.querySelectorAll("[data-weft-step]")) {
        const [seq, i] = JSON.parse(el.getAttribute("data-weft-step"));
        const on = now[seq] === i;
        if (on !== el.hasAttribute("data-current")) el.toggleAttribute("data-current", on);
      }
    }
    if (again) AUDIO.raf = requestAnimationFrame(light);
  }

  function wake() {
    if (!AUDIO.timer) AUDIO.timer = setInterval(schedule, 25);
    schedule();
    if (!AUDIO.raf) AUDIO.raf = requestAnimationFrame(light);
  }

  // The person pressed in the view: from now on it may sound.
  function pressed(d) {
    const ctx = audio();
    if (!ctx) return;
    if (ctx.state === "suspended") ctx.resume();
    if (!d.gain) {
      d.gain = ctx.createGain();
      d.gain.gain.value = 0;
      d.gain.connect(AUDIO.out);
    }
    d.pressed = true;
    // Its drums and files fetched now, so they're there for the press's own sound.
    for (const s of Object.values(d.sounds)) if (s && !s.synth && d.cx) buffer(srcOf(s, d.cx));
    regate();
    wake();
  }

  // A view drawn: its sounds and sequencers as it has them now. A change plays from the
  // next step; a sequencer that starts playing starts its bar. Only the view's `playing`
  // turning true starts it (`asked`), so one that doesn't loop plays once a start.
  // With opts.sound false nothing is set up: no audio, nothing fetched, a press starts nothing.
  function syncSound(view, container, cx) {
    if (typeof view.id !== "string") return;
    const key = deckKey(cx.opts.message, view.id);
    if (cx.opts.sound === false) {
      const d = AUDIO.decks.get(key);
      if (d) {
        d.opts = cx.opts;
        regate();
      }
      return;
    }
    const has = (view.sounds && typeof view.sounds === "object") || (view.seqs && typeof view.seqs === "object");
    if (!has && !AUDIO.decks.has(key)) return;
    const d = deckOf(key);
    d.cx = cx;
    d.opts = cx.opts || {};
    d.sounds = view.sounds && typeof view.sounds === "object" ? view.sounds : {};
    const seqs = view.seqs && typeof view.seqs === "object" ? view.seqs : {};
    for (const name of [...d.runs.keys()]) if (!(name in seqs)) d.runs.delete(name);
    for (const [name, seq] of Object.entries(seqs)) {
      const r = d.runs.get(name);
      if (!r) d.runs.set(name, { seq, playing: !!seq.playing, asked: !!seq.playing, fresh: !!seq.playing, next: 0, grid: 0, heads: [] });
      else {
        if (seq.playing && !r.asked) {
          r.playing = true;
          r.fresh = true;
          r.heads = [];
        }
        if (!seq.playing) {
          r.playing = false;
          r.heads = [];
        }
        r.asked = !!seq.playing;
        r.seq = seq;
        if (r.next >= (seq.steps || 16)) r.next = 0;
      }
    }
    // A container kept through a drag (transplant) has its listener already.
    if (d.container !== container) container.addEventListener("pointerdown", () => pressed(d), true);
    d.container = container;
    if (d.watch) d.watch.disconnect();
    if (typeof IntersectionObserver === "function") {
      d.watch = new IntersectionObserver((es) => {
        d.seen = es.some((e) => e.isIntersecting);
        regate();
      });
      d.watch.observe(container);
    } else d.seen = true;
    if (AUDIO.ctx && [...d.runs.values()].some((r) => r.playing)) wake();
  }

  // `view.sound` from the instance: the view's logic played or stopped a sound.
  function sound(f) {
    if (!f || typeof f !== "object") return;
    const d = AUDIO.decks.get(deckKey(f.message, f.view));
    const ctx = AUDIO.ctx;
    if (!d || !ctx) return;
    if (f.op === "stop") {
      for (const v of d.voices) if (!f.sound || v.name === f.sound) v.out.gain.setTargetAtTime(0, ctx.currentTime, 0.003), v.src.stop(ctx.currentTime + 0.02);
      return;
    }
    if (!mayPlay(d)) return;
    voice(d, f.sound, ctx.currentTime + (typeof f.at === "number" ? f.at / 1000 : 0), typeof f.volume === "number" ? f.volume : 1, f.pitch || 0);
  }

  // ---- A live view's line (docs/weft.md, "Live views"), as desktop/src/model/live_views.rs
  // words it: its thread, how it stands, until when, and its controls.

  const LIVE_ACTS = { now: ["Update now", "live.run"], renew: ["Renew", "live.renew"], pause: ["Pause", "live.pause"], resume: ["Resume", "live.resume"], stop: ["Stop", "live.stop"] };
  const ALERT = '<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>';

  // How long ago, in a few words: "just now", "5 min ago", "2 h ago".
  function ago(ms) {
    const m = Math.floor(Math.max(0, ms) / 60000);
    if (m === 0) return "just now";
    if (m < 60) return `${m} min ago`;
    if (m < 24 * 60) return `${Math.floor(m / 60)} h ago`;
    if (m < 48 * 60) return "yesterday";
    return `${Math.floor(m / (24 * 60))} days ago`;
  }

  // A time as the clock has it: "14:05", "yesterday 14:05", "21 Nov 14:05".
  function liveClock(ms, now) {
    const t = new Date(ms), n = new Date(now);
    const hm = `${String(t.getHours()).padStart(2, "0")}:${String(t.getMinutes()).padStart(2, "0")}`;
    const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    const days = Math.round((day(n) - day(t)) / 86400000);
    if (days === 0) return hm;
    if (days === 1) return `yesterday ${hm}`;
    const mon = t.toLocaleString("en", { month: "short" });
    return `${t.getDate()} ${mon}${t.getFullYear() === n.getFullYear() ? "" : " " + t.getFullYear()} ${hm}`;
  }

  // Why it paused or ended, as part of the line: "you stopped it", or nothing for a pause
  // the person asked for or a time that was up.
  function whyWords(why) {
    const first = String(why || "").split(". ")[0].trim().replace(/\.$/, "");
    if (!first || first === "Paused" || first === "Its time was up") return "";
    if (first.startsWith("Your person ")) return "you " + first.slice(12);
    return first[0].toLowerCase() + first.slice(1);
  }

  // What the line says: its mark ("wave", "fast", "warn" or "flat"), its words, each with
  // whether it warns, its controls and why its last update failed.
  function liveLine(l, now) {
    const num = (k) => (typeof l[k] === "number" ? l[k] : 0);
    const [updated, failed, failures, ended, until] = ["updated", "failed", "failures", "ended", "until"].map(num);
    const parts = [];
    const add = (w, warn) => w && parts.push([w, !!warn]);
    const showing = updated > 0 ? `showing ${liveClock(updated, now)}` : "";
    const error = String(l.error || "").split("\n").map((s) => s.trim()).find(Boolean) || "";
    const tip = failures > 0 ? error : "";
    const state = l.state === "paused" || l.state === "ended" ? l.state : "live";
    let mark, acts;
    if (state === "live") {
      add("Live");
      if (l.updating) {
        add("updating…");
        mark = "fast";
      } else if (failures > 0) {
        add(failed > 0 ? `couldn't update at ${liveClock(failed, now)}` : "couldn't update", true);
        add(showing);
        mark = "warn";
      } else {
        if (updated > 0) add(`updated ${ago(now - updated)}`);
        mark = "wave";
      }
      acts = failures > 0 ? ["now", "pause", "stop"] : ["renew", "pause", "stop"];
    } else if (state === "paused") {
      add("Paused");
      const why = whyWords(l.why);
      if (!why) {
        if (updated > 0) add(`updated ${liveClock(updated, now)}`);
      } else {
        add(why);
        if (failures > 0) add(showing);
      }
      mark = "flat";
      acts = until > 0 && now >= until ? ["renew", "stop"] : ["resume", "stop"];
    } else {
      add(ended > 0 ? `Ended at ${liveClock(ended, now)}` : "Ended");
      add(whyWords(l.why));
      const count = num("count");
      if (count > 0) add(count === 1 ? "1 update" : `${count} updates`);
      mark = "flat";
      acts = ["renew"];
    }
    if (state !== "ended" && l.ends && l.ends !== "ended") add(String(l.ends));
    return { mark, parts, acts, tip };
  }

  // Updating is already in the text. A still mark needs no animation loop.
  function liveMark(mark) {
    if (mark === "warn") {
      const s = svgEl("svg", { width: 16, height: 12, viewBox: "-4 0 32 24", fill: "none", stroke: "var(--warn)", "stroke-width": 2, "stroke-linecap": "round", "stroke-linejoin": "round" });
      s.innerHTML = ALERT;
      return s;
    }
    const s = svgEl("svg", { width: 7, height: 7 });
    s.appendChild(svgEl("circle", { cx: 3.5, cy: 3.5, r: 3.5, fill: mark === "flat" ? "var(--ink-3)" : "var(--weft-accent)" }));
    return s;
  }

  function liveRow(view, cx) {
    const l = view.live, on = cx.opts.live;
    const line = liveLine(l, typeof on.now === "number" ? on.now : Date.now());
    const row = div("weft-live");
    row.setAttribute("data-weft-live", l.state || "live");
    const words = div("weft-live-words");
    words.appendChild(liveMark(line.mark));
    const said = div();
    said.style.minWidth = "0";
    line.parts.forEach(([w, warn], i) => {
      if (i) {
        const dot = document.createElement("span");
        dot.className = "weft-live-dot";
        dot.textContent = "·";
        said.appendChild(dot);
      }
      const span = document.createElement("span");
      span.textContent = w;
      if (warn) span.style.color = "var(--warn)";
      said.appendChild(span);
    });
    words.appendChild(said);
    if (line.tip) tipOn(words, line.tip, cx);
    const acts = div("weft-live-acts");
    for (const a of line.acts) {
      const [title, command] = LIVE_ACTS[a];
      const b = document.createElement("button");
      b.type = "button";
      b.className = "weft-b weft-live-b";
      b.textContent = title;
      b.addEventListener("click", () => typeof on.act === "function" && on.act(command, l));
      acts.appendChild(b);
    }
    row.append(words, acts);
    return row;
  }

  // ---- Audio and video (docs/weft-spec.md, "Audio and video"): a person's file played
  // with loom's own player, the same as the desktop's and the iPhone's. A sound is a
  // row: a round play button, its waveform as the scrubber (the played part in ink, the
  // rest faint) and the time. A video is its picture with a bar under it, never over it:
  // play, a scrubber, the time, volume and full screen. Each plays once the person
  // presses its play (a video with `autoplay` plays muted by itself), only while it's on
  // screen and the page is shown; a video is muted until its volume is pressed, and
  // where opts.sound is false nothing is heard and a sound's file isn't fetched (loom.rip,
  // LOO-694). The element is kept from one drawing of
  // the view to the next, so a change to the view doesn't stop it.

  const PLAYERS = new Map();
  const PLAYER_ICONS = {
    play: '<path d="M7 4.5v15l12-7.5z" fill="currentColor" stroke="none"/>',
    pause: '<rect x="6" y="4.5" width="4" height="15" rx="1" fill="currentColor" stroke="none"/><rect x="14" y="4.5" width="4" height="15" rx="1" fill="currentColor" stroke="none"/>',
    volume: '<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>',
    muted: '<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><line x1="22" x2="16" y1="9" y2="15"/><line x1="16" x2="22" y1="9" y2="15"/>',
    full: '<path d="M3 7V5a2 2 0 0 1 2-2h2"/><path d="M17 3h2a2 2 0 0 1 2 2v2"/><path d="M21 17v2a2 2 0 0 1-2 2h-2"/><path d="M7 21H5a2 2 0 0 1-2-2v-2"/><rect width="10" height="8" x="7" y="8" rx="1"/>',
  };
  const PLAYER_WORDS = { play: "Play", pause: "Pause", volume: "Mute", muted: "Unmute", full: "Full screen" };

  // "m:ss", as the players say a time.
  function clock(secs) {
    const s = Math.max(0, Math.floor(isFinite(secs) ? secs : 0));
    return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
  }

  // One of the players' buttons: an icon `size` square, its words for a screen reader.
  function playerButton(name, size, onPress) {
    const b = document.createElement("button");
    b.className = "weft-b";
    b.type = "button";
    b.style.cssText = `display:grid;place-items:center;flex:none;width:${size}px;height:${size}px`;
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      onPress();
    });
    b.addEventListener("pointerdown", (e) => e.stopPropagation());
    setPlayerIcon(b, name, size);
    return b;
  }

  function setPlayerIcon(b, name, size) {
    if (b.getAttribute("data-icon") === name) return;
    b.setAttribute("data-icon", name);
    b.setAttribute("aria-label", PLAYER_WORDS[name]);
    b.innerHTML = `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${PLAYER_ICONS[name]}</svg>`;
  }

  // Where a media node's file is played from: none on a page that fetches nothing
  // and wasn't given it (the instance's pictures of a view).
  function mediaSrc(file, cx) {
    if (typeof file !== "string" || !/^[0-9a-f]{16,}$/i.test(file)) return null;
    if (cx.opts && cx.opts.files && typeof cx.opts.files === "object" && !(file in cx.opts.files)) return null;
    return fileSrc(file, cx);
  }

  // How loud each twentieth of a second of a file is, 0 to 1 of its loudest, for the
  // waveform: fetched and decoded once.
  const LOOKS = new Map();
  function peaksOf(url, done) {
    let l = LOOKS.get(url);
    if (l) return l.peaks ? done(l.peaks) : l.wait.push(done);
    l = { peaks: null, wait: [done] };
    LOOKS.set(url, l);
    const C = window.OfflineAudioContext || window.webkitOfflineAudioContext;
    if (!C) return;
    fetch(url)
      .then((r) => r.arrayBuffer())
      .then((a) => new Promise((ok, bad) => new C(1, 1, 44100).decodeAudioData(a, ok, bad)))
      .then((b) => {
        const per = Math.max(1, Math.floor(b.sampleRate * 0.05));
        const chans = [];
        for (let c = 0; c < b.numberOfChannels; c++) chans.push(b.getChannelData(c));
        const peaks = [];
        let most = 1e-4;
        for (let i = 0; i < b.length; i += per) {
          let m = 0;
          for (const ch of chans) for (let j = i; j < Math.min(b.length, i + per); j++) m = Math.max(m, Math.abs(ch[j]));
          peaks.push(m);
          most = Math.max(most, m);
        }
        l.peaks = peaks.map((p) => p / most);
        for (const f of l.wait) f(l.peaks);
      })
      .catch(() => {});
  }

  // The waveform's bars for `width`: each 2 px apart, about 3 wide, each the loudest of
  // its part of the file, 3 px at least, as the apps draw it.
  function waveBars(peaks, width) {
    const count = Math.max(8, Math.round((width + 2) / 5));
    const bars = [];
    for (let i = 0; i < count; i++) {
      let lv = 0;
      if (peaks && peaks.length) {
        const a = Math.floor((i * peaks.length) / count);
        const z = Math.max(a + 1, Math.floor(((i + 1) * peaks.length) / count));
        for (let j = a; j < Math.min(z, peaks.length); j++) lv = Math.max(lv, peaks[j]);
      }
      bars.push(lv);
    }
    return bars;
  }

  // Whether a player plays now, and whether it's heard.
  function gatePlayer(m) {
    const may = m.wanted && m.seen && !document.hidden && m.src;
    // Muted first: a browser lets a muted video play by itself, and decides at play().
    m.el.muted = m.opts.sound === false || (m.kind === "video" && m.quiet);
    if (may && m.el.paused) m.el.play().catch(() => {});
    else if (!may && !m.el.paused) m.el.pause();
  }

  function gatePlayers() {
    for (const m of PLAYERS.values()) gatePlayer(m);
  }

  // Draws a player as it is now, and again each frame while it plays.
  function tickPlayer(m) {
    if (m.draw) m.draw();
    if (!m.el.paused && !m.raf) {
      m.raf = requestAnimationFrame(() => {
        m.raf = 0;
        tickPlayer(m);
      });
    }
  }

  function media(n, s, cx) {
    const video = n.kind === "video";
    const outer = div("weft-media");
    outer.style.display = "flex";
    outer.style.minWidth = "0";
    apply(outer, decls(s, cx));
    // Where nothing sounds a sound's row is drawn, and its file isn't fetched.
    const src = video || cx.opts.sound !== false ? mediaSrc(n.file, cx) : null;
    const key = deckKey(cx.opts.message, String(cx.view.id || "")) + "\u001f" + String(n.id || "");
    let m = PLAYERS.get(key);
    if (!m || m.src !== src || m.kind !== n.kind) {
      if (m) m.el.pause();
      const el = document.createElement(video ? "video" : "audio");
      el.preload = "metadata";
      if (src) el.src = src;
      if (video) {
        el.playsInline = true;
        el.muted = true;
      }
      m = { key, src, kind: n.kind, el, wanted: video && !!n.autoplay, quiet: true, seen: false, opts: cx.opts, draw: null, watch: null, raf: 0, peaks: null };
      PLAYERS.set(key, m);
      el.addEventListener("ended", () => {
        if (!el.loop) m.wanted = false;
        tickPlayer(m);
      });
      for (const ev of ["play", "pause", "loadedmetadata", "seeked"]) el.addEventListener(ev, () => tickPlayer(m));
    }
    m.opts = cx.opts || {};
    m.el.loop = !!n.loop;
    const el = m.el;
    if (video) el.poster = typeof n.poster === "string" && mediaSrc(n.poster, cx) ? mediaSrc(n.poster, cx) : "";
    if (!cx.state.players) cx.state.players = new Set();
    cx.state.players.add(key);
    const toggle = () => {
      m.wanted = el.paused || !m.wanted;
      if (m.wanted && el.ended) el.currentTime = 0;
      gatePlayer(m);
      tickPlayer(m);
    };
    const seekTo = (e, over) => {
      const r = over.getBoundingClientRect();
      if (!isFinite(el.duration) || r.width <= 0) return;
      el.currentTime = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * el.duration;
      tickPlayer(m);
    };
    const scrubs = (over) => {
      over.style.cursor = "pointer";
      over.style.touchAction = "none";
      over.addEventListener("pointerdown", (e) => {
        e.stopPropagation();
        try {
          over.setPointerCapture(e.pointerId);
        } catch (_) {}
        seekTo(e, over);
        const move = (ev) => seekTo(ev, over);
        const up = () => (over.removeEventListener("pointermove", move), over.removeEventListener("pointerup", up));
        over.addEventListener("pointermove", move);
        over.addEventListener("pointerup", up);
      });
    };
    const time = document.createElement("span");
    time.style.cssText = "flex:none;white-space:nowrap;font-family:var(--font-mono,ui-monospace,monospace);font-size:11.5px;line-height:1;color:var(--ink-3)";
    const said = () => `${clock(el.currentTime)} / ${clock(el.duration)}`;
    if (video) {
      outer.style.flexDirection = "column";
      outer.style.overflow = "hidden";
      const pic = div();
      pic.setAttribute("data-weft-picture", "");
      pic.style.cssText = `position:relative;width:100%;min-height:0;background:#000;${s.h ? "flex:1" : `aspect-ratio:${typeof n.aspect === "number" && n.aspect > 0 ? n.aspect : 16 / 9}`}`;
      el.style.cssText = `position:absolute;inset:0;width:100%;height:100%;display:block;object-fit:${n.fit === "cover" || n.fit === "fill" ? n.fit : "contain"}`;
      pic.appendChild(el);
      pic.style.cursor = src ? "pointer" : "default";
      pic.addEventListener("click", (e) => (e.stopPropagation(), src && toggle()));
      outer.appendChild(pic);
      if (n.controls !== false) {
        const bar = div();
        bar.style.cssText = "flex:none;display:flex;align-items:center;gap:10px;height:38px;padding:0 10px;background:var(--raised-2);color:var(--ink-2)";
        const play = playerButton("play", 15, toggle);
        const track = div();
        track.style.cssText = "position:relative;flex:1;min-width:0;height:16px;display:flex;align-items:center";
        track.innerHTML = '<div style="position:relative;width:100%;height:4px;border-radius:2px;background:var(--line-strong)"><b style="position:absolute;left:0;top:0;bottom:0;border-radius:2px;background:var(--ink-2);width:0"></b><i style="position:absolute;top:50%;width:12px;height:12px;margin:-6px 0 0 -6px;border-radius:50%;background:var(--ink);left:0"></i></div>';
        scrubs(track);
        const vol = playerButton(m.quiet ? "muted" : "volume", 15, () => {
          m.quiet = !m.quiet;
          gatePlayer(m);
          tickPlayer(m);
        });
        const full = playerButton("full", 15, () => {
          if (document.fullscreenElement === outer) document.exitFullscreen();
          else if (outer.requestFullscreen) outer.requestFullscreen().catch(() => {});
          else if (el.webkitEnterFullscreen) el.webkitEnterFullscreen();
        });
        bar.append(play, track, time, vol, full);
        outer.appendChild(bar);
        m.draw = () => {
          const f = isFinite(el.duration) && el.duration > 0 ? el.currentTime / el.duration : 0;
          track.querySelector("b").style.width = f * 100 + "%";
          track.querySelector("i").style.left = f * 100 + "%";
          time.textContent = said();
          setPlayerIcon(play, el.paused ? "play" : "pause", 15);
          setPlayerIcon(vol, m.quiet ? "muted" : "volume", 15);
        };
      } else m.draw = null;
    } else {
      outer.style.alignItems = "center";
      outer.style.gap = "10px";
      const play = playerButton("play", 13, toggle);
      play.style.cssText += ";width:30px;height:30px;border-radius:50%;background:var(--button);color:var(--button-ink)";
      const wave = document.createElement("canvas");
      wave.style.cssText = "flex:1;min-width:0;height:30px;display:block";
      if (src) scrubs(wave);
      const paint = () => {
        const w = wave.clientWidth, h = 30, dpr = window.devicePixelRatio || 1;
        if (!w) return;
        if (wave.width !== Math.round(w * dpr)) (wave.width = Math.round(w * dpr)), (wave.height = h * dpr);
        const g = wave.getContext("2d");
        g.setTransform(dpr, 0, 0, dpr, 0, 0);
        g.clearRect(0, 0, w, h);
        const cs = getComputedStyle(wave);
        const bars = waveBars(m.peaks, w);
        const bw = (w - 2 * (bars.length - 1)) / bars.length;
        const f = isFinite(el.duration) && el.duration > 0 ? el.currentTime / el.duration : 0;
        bars.forEach((lv, i) => {
          const tall = Math.max(3, lv * h);
          const lit = (i + 0.5) / bars.length <= f;
          g.globalAlpha = lit ? 1 : 0.45;
          g.fillStyle = cs.getPropertyValue(lit ? "--ink" : "--ink-3").trim() || (lit ? "#111113" : "#707079");
          g.beginPath();
          if (g.roundRect) g.roundRect(i * (bw + 2), (h - tall) / 2, bw, tall, 1);
          else g.rect(i * (bw + 2), (h - tall) / 2, bw, tall);
          g.fill();
        });
      };
      if (src && !m.peaks) peaksOf(src, (p) => ((m.peaks = p), paint()));
      outer.append(play, wave, time);
      m.draw = () => {
        paint();
        time.textContent = said();
        setPlayerIcon(play, el.paused ? "play" : "pause", 13);
      };
      cx.after.push(paint);
    }
    time.textContent = said();
    if (m.draw) cx.after.push(m.draw);
    // On screen or not, as the sound's views are.
    if (m.watch) m.watch.disconnect();
    if (typeof IntersectionObserver === "function") {
      m.watch = new IntersectionObserver((es) => {
        m.seen = es.some((e) => e.isIntersecting);
        gatePlayer(m);
      });
      m.watch.observe(outer);
    } else m.seen = true;
    if (!PLAYERS.listening) {
      PLAYERS.listening = true;
      document.addEventListener("visibilitychange", gatePlayers);
    }
    return outer;
  }

  // The players a view drew before and not now are let go.
  function dropPlayers(view, cx, had) {
    const now = cx.state.players || new Set();
    for (const key of had) {
      if (now.has(key)) continue;
      const m = PLAYERS.get(key);
      if (!m) continue;
      m.el.pause();
      if (m.watch) m.watch.disconnect();
      PLAYERS.delete(key);
    }
  }

  // ---- Drawing a view.

  function contentWidth(el) {
    const cs = getComputedStyle(el);
    return Math.max(0, el.clientWidth - (parseFloat(cs.paddingLeft) || 0) - (parseFloat(cs.paddingRight) || 0));
  }

  function rgba(s) {
    s = String(s || "").trim();
    let m;
    if ((m = /^#([0-9a-f]{3,8})$/i.exec(s))) {
      let h = m[1];
      if (h.length <= 4) h = h.split("").map((c) => c + c).join("");
      const n = parseInt(h.slice(0, 6), 16);
      return [(n >> 16) & 255, (n >> 8) & 255, n & 255, h.length === 8 ? parseInt(h.slice(6), 16) / 255 : 1];
    }
    if ((m = /^rgba?\(([^)]*)\)$/i.exec(s))) {
      const p = m[1].split(/[\s,/]+/).filter(Boolean).map(parseFloat);
      return [p[0], p[1], p[2], p.length > 3 ? p[3] : 1];
    }
    if ((m = /^color\(srgb\s+([^)]*)\)$/i.exec(s))) {
      const p = m[1].split(/[\s/]+/).filter(Boolean).map(parseFloat);
      return [p[0] * 255, p[1] * 255, p[2] * 255, p.length > 3 ? p[3] : 1];
    }
    return null;
  }

  function isDark(el) {
    const c = rgba(getComputedStyle(el).getPropertyValue("--bg"));
    if (c) return lum(c) < 0.4;
    return !!(window.matchMedia && matchMedia("(prefers-color-scheme: dark)").matches);
  }

  function lum(c) {
    const f = (v) => {
      v /= 255;
      return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
  }

  // Whether a tree is within what an app draws (docs/weft-ir.md, "Limits").
  function fits(tree) {
    if (!tree || typeof tree !== "object") return false;
    let nodes = 0, pictures = 0;
    const walk = (n, depth) => {
      if (!n || typeof n !== "object") return true;
      if (++nodes > 5000 || depth > 64) return false;
      if (Array.isArray(n.ops) && n.ops.length > 5000) return false;
      if (n.t === "img" && ++pictures > 30) return false;
      if (n.t === "chart" && Array.isArray(n.series)) {
        if (n.series.length > 12) return false;
        for (const s of n.series) for (const k of ["points", "bars", "slices", "cells"]) if (s && Array.isArray(s[k]) && s[k].length > 2000) return false;
      }
      for (const k of kids(n)) if (!walk(k, depth + 1)) return false;
      if (n.t === "table" && Array.isArray(n.rows)) for (const r of n.rows) for (const c of (r && r.cells) || []) for (const k of (c && c.c) || []) if (!walk(k, depth + 1)) return false;
      return true;
    };
    return walk(tree, 0);
  }

  function bands(w) {
    return (w >= 420 ? 1 : 0) + (w >= 600 ? 1 : 0) + (w >= 800 ? 1 : 0);
  }

  // ---- A range held through a redraw.

  // A range pressed is held until the pointer lets go.
  // A let-go that never reaches the page, as when its window loses focus mid-drag, lets go
  // at the next press anywhere or the window's blur.
  function hold(state, id) {
    state.held = id;
    const ends = ["pointerup", "pointercancel", "pointerdown"];
    const go = () => {
      if (state.held === id) state.held = null;
      for (const e of ends) window.removeEventListener(e, go, true);
      window.removeEventListener("blur", go);
    };
    for (const e of ends) window.addEventListener(e, go, true);
    // The window's own blur, not its elements' (which don't bubble).
    window.addEventListener("blur", go);
  }

  // The range held in the view drawn in `root`, and the view's element, or null.
  function heldField(root, state) {
    if (state.held === null || state.held === undefined) return null;
    const container = root.querySelector(":scope > .weft-view");
    const field = container && container.querySelector(`[data-weft="${cssId(state.held)}"] input[type="range"]`);
    return field ? { container, field } : null;
  }

  // The new drawing, `container`, put into the old one around the held range, which stays
  // where it is in the page, so the browser keeps its drag: each element from the view down
  // to the range takes the new one's attributes and, beside the next one down, its
  // children. False when the range isn't in the new drawing at the same depth.
  function transplant(held, container, id) {
    const fresh = container.querySelector(`[data-weft="${cssId(id)}"] input[type="range"]`);
    const chain = (top, el) => {
      const out = [];
      for (let e = el; e; e = e.parentElement) {
        out.unshift(e);
        if (e === top) return out;
      }
      return null;
    };
    const had = chain(held.container, held.field), now = fresh && chain(container, fresh);
    if (!had || !now || had.length !== now.length || had.some((e, i) => e.tagName !== now[i].tagName)) return false;
    for (let i = 0; i < had.length; i++) {
      const last = i === had.length - 1;
      for (const a of [...had[i].attributes]) if (!now[i].hasAttribute(a.name)) had[i].removeAttribute(a.name);
      for (const a of [...now[i].attributes]) if (!(last && a.name === "value") && had[i].getAttribute(a.name) !== a.value) had[i].setAttribute(a.name, a.value);
      if (last) break;
      const keep = had[i + 1], kids = [...now[i].childNodes], at = kids.indexOf(now[i + 1]);
      for (const c of [...had[i].childNodes]) if (c !== keep) c.remove();
      keep.before(...kids.slice(0, at));
      keep.after(...kids.slice(at + 1));
    }
    return true;
  }

  // ---- Frames.

  // `tree` with a view.frame's changes (docs/weft-ir.md, "Changes"), by node id, in order:
  // `set` a node whole, `style` its style and variants, `runs` a text's words, `draw` a
  // drawing's ops.
  function withChanges(tree, ops) {
    const out = JSON.parse(JSON.stringify(tree));
    const byId = new Map();
    const index = (v) => {
      if (Array.isArray(v)) return v.forEach(index);
      if (!v || typeof v !== "object") return;
      if (typeof v.id === "string" && typeof v.t === "string") byId.set(v.id, v);
      for (const [k, x] of Object.entries(v)) if (k !== "ops" && k !== "runs" && k !== "s" && k !== "v") index(x);
    };
    index(out);
    for (const op of ops) {
      const n = op && byId.get(op.id);
      if (!n) continue;
      if (op.op === "set" && op.node && typeof op.node === "object") {
        for (const k of Object.keys(n)) delete n[k];
        Object.assign(n, JSON.parse(JSON.stringify(op.node)));
        index(n);
      } else if (op.op === "style") {
        for (const k of ["s", "v"]) {
          if (op[k] === null || op[k] === undefined) delete n[k];
          else n[k] = op[k];
        }
      } else if (op.op === "runs") n.runs = op.runs;
      else if (op.op === "draw") n.ops = op.ops;
    }
    return out;
  }

  // A view.frame (protocol.md, "Views") drawn in `root`, over the view drawn there: its
  // whole tree, or its changes to the tree at `base`, at its `rev`. One older than what's
  // drawn, or changes to a tree it doesn't have, are left for the next whole one. True
  // when it was drawn.
  function frame(root, f) {
    const kept = root && root.__weft;
    if (!kept || !kept.view || !f || typeof f !== "object") return false;
    const had = kept.view, at = typeof had.rev === "number" ? had.rev : 0;
    const rev = typeof f.rev === "number" ? f.rev : at;
    if (rev < at) return false;
    let tree;
    if (f.tree && typeof f.tree === "object") tree = f.tree;
    else if (Array.isArray(f.ops) && f.base === at) tree = withChanges(had.tree, f.ops);
    else return false;
    render(Object.assign({}, had, { tree, rev }), root, kept.opts);
    return true;
  }

  // A view's keyframes as CSS's: each frame's style, its transform with every part and its
  // filter with each part the frames use (so they ease part by part), a gradient as the
  // registered properties its angle and stops ease through, a stroke drawn in as
  // `--weft-draw`, and each stretch's own easing.
  function keyframesCss(name, frames, own, cx) {
    const list = frames.filter((f) => Array.isArray(f) && typeof f[0] === "number" && f[1] && typeof f[1] === "object");
    const has = (k) => list.some(([, st]) => k in st);
    const TURNS = ["tx", "ty", "tz", "rx", "ry", "rotate", "scale", "skew"];
    const blur = has("blur"), hue = has("hue");
    const first = list.map(([, st]) => st.bg).find((p) => p && typeof p === "object" && Array.isArray(p.stops));
    const count = first ? Math.min(GRADIENT_STOPS, first.stops.length) : 0;
    if (first) {
      const vars = Array.from({ length: count }, (_, i) => `var(--weft-gs${i}) var(--weft-gp${i})`).join(", ");
      const at = (xy) => `${(+xy[0] || 0) * 100}% ${(+xy[1] || 0) * 100}%`;
      cx.gradients[own] =
        typeof first.linear === "number" ? `linear-gradient(var(--weft-ga), ${vars})`
        : Array.isArray(first.radial) ? `radial-gradient(circle at ${at(first.radial)}, ${vars})`
        : Array.isArray(first.conic) ? `conic-gradient(from var(--weft-ga) at ${at(first.conic)}, ${vars})`
        : null;
    }
    const body = list
      .map(([at, st]) => {
        const s = Object.assign({}, st);
        const grad = first && s.bg && typeof s.bg === "object" && Array.isArray(s.bg.stops) ? s.bg : null;
        for (const k of ["blur", "hue", "ease", "draw", "d", "fill", "stroke"]) delete s[k];
        if (grad) delete s.bg;
        const d = decls(s, null);
        if (TURNS.some((k) => k in st)) d.push(["transform", fullTransform(st)]);
        const fx = [];
        if (blur && "blur" in st) fx.push(`blur(${st.blur}px)`);
        else if (blur && "hue" in st) fx.push("blur(0px)");
        if (hue && "hue" in st) fx.push(`hue-rotate(${st.hue}deg)`);
        else if (hue && "blur" in st) fx.push("hue-rotate(0deg)");
        if (fx.length) d.push(["filter", fx.join(" ")]);
        if (typeof st.draw === "number") d.push(["--weft-draw", st.draw]);
        if (grad) {
          d.push(["--weft-ga", `${typeof grad.linear === "number" ? grad.linear : Array.isArray(grad.conic) ? +grad.conic[2] || 0 : 180}deg`]);
          for (let i = 0; i < count; i++) {
            const stop = grad.stops[Math.min(i, grad.stops.length - 1)] || [1, "transparent"];
            d.push([`--weft-gs${i}`, color(stop[1]) || "transparent"]);
            d.push([`--weft-gp${i}`, `${+(stop[0] * 100).toFixed(3)}%`]);
          }
        }
        if (st.ease !== undefined) d.push(["animation-timing-function", easeCss(st.ease, "ease")]);
        return `${+(at * 100).toFixed(3)}%{${d.map(([k, v]) => `${k}:${v}`).join(";")}}`;
      })
      .join("");
    return `@keyframes ${name}{${body}}`;
  }

  // The nodes drawn in `root` whose changes ease or that leave with an exit, by id: where
  // each is (from the nearest box around it that moves with `layout`, or the view), how
  // it looks now, and its element; and the exits still playing, to carry on with.
  function snapshot(root) {
    const view = root.querySelector(":scope > .weft-view");
    if (!view) return null;
    const at = view.getBoundingClientRect();
    const nodes = new Map();
    for (const el of view.querySelectorAll("[data-weft]")) {
      if (!el.__weft) continue;
      const r = el.getBoundingClientRect();
      const cs = getComputedStyle(el);
      nodes.set(el.getAttribute("data-weft"), {
        el, m: el.__weft, x: r.left - at.left, y: r.top - at.top, w: r.width, h: r.height,
        look: { color: cs.color, backgroundColor: cs.backgroundColor, borderColor: cs.borderColor, opacity: cs.opacity, width: cs.width, height: cs.height, transform: cs.transform, filter: cs.filter },
      });
    }
    // Where each is from the nearest box around it that moves with `layout`.
    for (const [, o] of nodes) {
      const up = layoutAbove(o.el);
      const u = up && nodes.get(up.getAttribute("data-weft"));
      o.rx = u ? o.x - u.x : o.x;
      o.ry = u ? o.y - u.y : o.y;
    }
    return { nodes, ghosts: [...view.querySelectorAll(":scope > [data-weft-ghost]")] };
  }

  function layoutAbove(el) {
    for (let up = el.parentElement && el.parentElement.closest("[data-weft]"); up; up = up.parentElement && up.parentElement.closest("[data-weft]")) {
      const m = up.__weft;
      if (m && m.tr && Array.isArray(m.tr.props) && m.tr.props.includes("layout")) return up;
    }
    return null;
  }

  // What was drawn before carried into the view drawn now in `container`: a node whose
  // style changed eases from how it looked, as its `tr` says (its transform part by part,
  // from where its last transition had it); one with `layout` moves from where it was;
  // and one that left with an `exit` is drawn where it was, over the rest, easing out,
  // then dropped. With less motion, only colours and opacity ease, and exits fade.
  function carry(before, container, state, still) {
    const at = container.getBoundingClientRect();
    const now = performance.now();
    const seen = new Set();
    const fresh = new Map();
    for (const el of container.querySelectorAll("[data-weft]")) {
      const id = el.getAttribute("data-weft");
      seen.add(id);
      if (!el.__weft) continue;
      const r = el.getBoundingClientRect();
      fresh.set(id, { el, x: r.left - at.left, y: r.top - at.top });
    }
    for (const [, o] of fresh) {
      const up = layoutAbove(o.el);
      const u = up && fresh.get(up.getAttribute("data-weft"));
      o.rx = u ? o.x - u.x : o.x;
      o.ry = u ? o.y - u.y : o.y;
    }
    // A node back while it was leaving comes back as it is.
    for (const g of before.ghosts) {
      if (!seen.has(g.getAttribute("data-weft-ghost"))) container.appendChild(g);
      else g.remove();
    }
    for (const [id, o] of fresh) {
      const el = o.el;
      const m = el.__weft;
      const tr = m.tr;
      const old = before.nodes.get(id);
      const run = state.motion[id];
      delete state.motion[id];
      if (!old || !tr || !el.animate) continue;
      const props = Array.isArray(tr.props) ? tr.props : ["colors"];
      const cs = getComputedStyle(el);
      const keys = [];
      if (props.includes("colors")) keys.push("color", "backgroundColor", "borderColor");
      if (props.includes("opacity")) keys.push("opacity");
      if (!still && props.includes("size")) keys.push("width", "height");
      const target = {};
      for (const k of keys) target[k] = cs[k];
      const tf = m.tf || {};
      let moved = null;
      if (!still && props.includes("layout")) {
        const dx = old.rx - o.rx, dy = old.ry - o.ry;
        if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) moved = { x: dx, y: dy };
      }
      const timing = { duration: lasts(tr.ease, typeof tr.ms === "number" ? tr.ms : 150), easing: easeCss(tr.ease, "in-out"), delay: tr.delay || 0, fill: "backwards" };
      // Drawn again on its way to the same look: it carries on where it was.
      if (run && !moved && now < run.t0 + run.delay + run.ms && JSON.stringify(run.target) === JSON.stringify(target) && JSON.stringify(run.to) === JSON.stringify(tf)) {
        el.animate(run.frames, run.timing).currentTime = now - run.t0;
        state.motion[id] = run;
        continue;
      }
      const from = {}, to = {};
      for (const k of keys) {
        if (old.look[k] !== target[k]) {
          from[k] = old.look[k];
          to[k] = target[k];
        }
      }
      // Its transform from where its last transition had it, part by part.
      const was = (run && tfNow(run, now)) || old.m.tf || {};
      const turns = !still && props.includes("transform") && JSON.stringify(mixTf(was, was, 0)) !== JSON.stringify(mixTf(tf, tf, 0));
      if (moved || turns) {
        from.transform = fullTransform(turns ? was : tf, moved);
        to.transform = fullTransform(tf);
      }
      if (!Object.keys(from).length) continue;
      const frames = [from, to];
      el.animate(frames, timing);
      state.motion[id] = { from: turns ? was : tf, to: tf, target, frames, timing, t0: now, delay: timing.delay, ms: timing.duration, ease: easeFn(tr.ease, "in-out") };
    }
    // What leaves with an exit; one inside another that does goes with it.
    const going = new Set();
    for (const [id, old] of before.nodes) if (!seen.has(id) && old.m.exit && old.el.animate) going.add(id);
    const outermost = [...going].filter((id) => {
      for (let up = before.nodes.get(id).el.parentElement; up && up !== container; up = up.parentElement) {
        if (going.has(up.getAttribute("data-weft"))) return false;
      }
      return true;
    });
    for (const id of outermost) {
      const old = before.nodes.get(id);
      const e = old.m.exit;
      const ghost = old.el;
      ghost.setAttribute("data-weft-ghost", id);
      for (const x of [ghost, ...ghost.querySelectorAll("[data-weft]")]) x.removeAttribute("data-weft");
      Object.assign(ghost.style, { position: "absolute", left: old.x + "px", top: old.y + "px", width: old.w + "px", height: old.h + "px", margin: "0", pointerEvents: "none", zIndex: "20", transition: "none" });
      container.appendChild(ghost);
      for (const a of ghost.getAnimations()) a.cancel();
      const o = +old.look.opacity;
      const timing = { duration: lasts(e.ease, typeof e.ms === "number" ? e.ms : 150), easing: easeCss(e.ease, "in"), delay: e.delay || 0, fill: "forwards" };
      const fade = typeof e.fade === "number" ? e.fade : 1;
      const tf = state.motion[id] ? tfNow(state.motion[id], now) : old.m.tf;
      delete state.motion[id];
      const out = still
        ? ghost.animate([{ opacity: o }, { opacity: 0 }], timing)
        : ghost.animate(
            [
              { opacity: o, transform: fullTransform(tf), filter: "blur(0px)" },
              { opacity: fade * o, transform: fullTransform(tf, { x: e.x, y: e.y, rotate: e.rotate, scale: e.scale }), filter: `blur(${e.blur || 0}px)` },
            ],
            timing,
          );
      out.onfinish = () => ghost.remove();
    }
  }

  // Match View::reply_card on desktop. Look through single-child layout wrappers
  // so an author's own frame (even a dark-only one) never gets a second frame.
  function replyCard(view) {
    if (view.scheme || (view.width && view.width !== "fill")) return false;
    for (let n = view.tree; n; n = kids(n).length === 1 ? kids(n)[0] : null) {
      const framed = (s) => s && (s.bg || s.ring || s.shadow?.length || s.bw?.some?.((w) => w > 0));
      if (framed(n.s) || Object.values(n.v || {}).some(framed)) return false;
    }
    const controls = (n) => !!n && (n.press || n.drop || n.sort || n.form ||
      ["input", "select", "toggle", "tabs"].includes(n.t) ||
      (n.t === "chart" && (n.pick || n.brush)) ||
      (n.t === "table" && (n.edit || n.rows?.some((r) => r.cells?.some((c) => c.c?.some(controls))))) ||
      kids(n).some(controls));
    return view.live || controls(view.tree);
  }

  function render(view, root, opts) {
    if (!root || !view || typeof view !== "object") return;
    ensureCss();
    // Once a page: a copy of words selected in a view is plain text.
    if (!document.__weftCopy) {
      document.__weftCopy = true;
      document.addEventListener("copy", copyPlain);
    }
    opts = opts || {};
    const prev = root.__weft;
    if (prev && prev.watch) prev.watch.disconnect();
    if (prev && prev.seen) prev.seen.disconnect();
    const still = !!(window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches);
    // The same view drawn again: how its nodes looked and where they were, so what
    // changed eases and what left plays out (carry).
    const before = prev && prev.id === view.id ? snapshot(root) : null;
    const state = prev && prev.id === view.id && prev.state ? prev.state : { picked: {}, open: {}, values: {}, hover: {}, entered: new Set(), drags: new Map(), queued: new Map(), flushed: 0, fx: {}, keyTo: null, motion: {}, errors: {}, cell: null };
    // What the tree drawn now has: the nodes that hear pointers and keys, and the
    // fields' handlers, by id, and its players.
    state.pointed = {};
    state.keyed = {};
    state.fields = {};
    // Those of the view drawn here before, this one or another, so another's go too.
    const hadPlayers = prev && prev.state && prev.state.players ? [...prev.state.players] : [];
    state.players = new Set();
    state.root = root;
    // A range the pointer holds keeps its element, so its drag goes on (transplant).
    const held = prev && prev.state === state ? heldField(root, state) : null;
    const uid = (++seq).toString(36) + Math.random().toString(36).slice(2, 6);
    const container = div("weft-view");
    container.setAttribute("data-weft-view", uid);
    if (typeof view.id === "string") container.setAttribute("data-weft-id", view.id);
    // A view in a theme of its own takes that theme's tokens, whatever the page's.
    if (view.scheme === "light" || view.scheme === "dark") {
      for (const [k, v] of Object.entries(TOKENS[view.scheme])) container.style.setProperty(`--${k}`, v);
      for (const [k, v] of Object.entries(THREAD[view.scheme])) container.style.setProperty(`--weft-${k}`, v);
      container.style.colorScheme = view.scheme;
      container.setAttribute("data-weft-scheme", view.scheme);
    }
    const valid = fits(view.tree);
    const card = opts.reply && valid && replyCard(view);
    const inset = (w) => card ? (w < 400 ? 12 : 20) : 0;
    const available = (w) => Math.max(0, w - 2 * inset(w));
    const outer = contentWidth(root);
    const room = available(outer);
    if (card) {
      container.classList.add("weft-card");
      container.style.padding = `16px ${inset(outer)}px`;
    }
    if (view.width === "fit") {
      container.style.width = "fit-content";
      container.style.maxWidth = "100%";
    } else if (typeof view.width === "number" && view.width > 0) {
      container.style.width = view.width + "px";
      container.style.maxWidth = "100%";
    }
    if (typeof opts.accent === "string") {
      const a = opts.accent[0] === "@" || opts.accent[0] === "#" ? color(opts.accent) : color("@" + opts.accent);
      if (a) container.style.setProperty("--weft-accent", a);
    }
    // The keys stay with a view drawn again while they come to it.
    const keyed = state.keyTo !== null && document.activeElement && root.contains(document.activeElement) && document.activeElement.hasAttribute("data-weft-view");
    // While a range is held the new drawing is laid out beside the old, out of sight, and
    // moved into it around the range.
    let aside = null;
    if (held) {
      // One left by a drawing that failed goes first.
      for (const old of root.querySelectorAll(":scope > [data-weft-aside]")) old.remove();
      aside = div();
      aside.setAttribute("data-weft-aside", "");
      aside.style.cssText = `position:absolute;left:0;top:0;width:${room}px;visibility:hidden;pointer-events:none`;
      aside.appendChild(container);
      root.appendChild(aside);
    } else root.replaceChildren(container);
    const width = typeof view.width === "number" ? Math.min(view.width, room) : room;
    const cx = { uid, ids: 0, state, dark: view.scheme === "light" || view.scheme === "dark" ? view.scheme === "dark" : isDark(container), width, opts, rules: [], after: [], view, container, root, form: null, still, present: new Set(), gradients: {}, ranks: staggered(view.tree, state.entered) };
    state.cx = cx;
    if (!state.motion) state.motion = {};
    if (view.keyframes && typeof view.keyframes === "object") {
      for (const [name, frames] of Object.entries(view.keyframes)) {
        if (!Array.isArray(frames)) continue;
        cx.rules.push(keyframesCss(`weft-${uid}-${clean(name)}`, frames, name, cx));
      }
    }
    let tree = null;
    try {
      if (valid) tree = node(view.tree, cx);
    } catch (e) {
      console.error(e);
    }
    if (!tree) {
      tree = div();
      tree.textContent = "This view couldn't be drawn";
      tree.style.color = "var(--ink-2)";
    }
    if (cx.rules.length) {
      const style = document.createElement("style");
      style.textContent = cx.rules.join("\n");
      container.appendChild(style);
    }
    container.appendChild(tree);
    if (opts.live && view.live && typeof view.live === "object") container.appendChild(liveRow(view, cx));
    if (Object.keys(state.keyed).length) {
      container.tabIndex = -1;
      container.style.outline = "none";
      keyable(container, state);
      if (keyed) container.focus({ preventScroll: true });
    } else state.keyTo = null;
    for (const f of cx.after) f();
    if (aside) {
      if (transplant(held, container, state.held)) {
        cx.container = held.container;
        aside.remove();
        // The kept view hears keys once it has nodes that take them.
        if (Object.keys(state.keyed).length) keyable(held.container, state);
      } else root.replaceChildren(container);
    }
    syncSound(view, cx.container, cx);
    dropPlayers(view, cx, hadPlayers);
    if (before) carry(before, cx.container, state, still);
    // A node that left the tree enters again when it comes back.
    for (const id of [...state.entered]) if (!cx.present.has(String(id))) state.entered.delete(id);
    if (typeof opts.upload === "function") pasteOn(root);
    const kept = { id: view.id, state, watch: null, seen: null, view, opts };
    root.__weft = kept;
    // Nothing moves off screen.
    if (typeof IntersectionObserver === "function") {
      kept.seen = new IntersectionObserver((es) => {
        for (const e of es) cx.container.toggleAttribute("data-weft-off", !e.isIntersecting);
      });
      kept.seen.observe(cx.container);
    }
    if (typeof ResizeObserver === "function" && view.width !== "fit") {
      const band = bands(width);
      kept.watch = new ResizeObserver(() => {
        const now = contentWidth(root);
        const w = typeof view.width === "number" ? Math.min(view.width, now) : available(now);
        if ((bands(w) !== band || inset(now) !== inset(outer)) && root.__weft === kept) render(view, root, opts);
      });
      kept.watch.observe(root);
    }
  }

  // A refused form's fields (view.invalid's `errors`, each field's words by its id),
  // drawn under each with its `invalid:` variant, until it changes.
  function invalid(root, errors) {
    const k = root && root.__weft;
    if (!k) return;
    k.state.errors = Object.assign({}, errors && typeof errors === "object" ? errors : {});
    render(k.view, root, k.opts);
  }

  // ---- Checking what's drawn.

  function snippet(el) {
    const t = (el.textContent || "").replace(/\s+/g, " ").trim();
    const words = t.split(" ").slice(0, 6).join(" ");
    return words.length > 48 ? words.slice(0, 47) + "…" : words + (words.length < t.length ? "…" : "");
  }

  // A node as an agent knows it: a text by its words, anything else by what it is.
  function named(el) {
    const id = el.getAttribute("data-weft");
    const kind = el.getAttribute("data-weft-kind") || "box";
    const s = kind === "text" || kind === "toggle" ? snippet(el) : "";
    return s ? `"${s}" (${id})` : `${kind} ${id}`;
  }

  function nodeOf(el, top) {
    const n = el.closest("[data-weft]");
    return n && top.contains(n) ? n : null;
  }

  // Turned, scaled or moved by a transform, whose box isn't where it's laid out.
  function moved(el, cs) {
    return (cs || getComputedStyle(el)).transform !== "none";
  }

  function lint(root) {
    const out = [];
    const seen = new Set();
    const add = (kind, node, text) => {
      if (out.length >= 30 || !node || seen.has(kind + " " + node)) return;
      seen.add(kind + " " + node);
      out.push({ kind, node, text });
    };
    const view = root && root.querySelector(".weft-view");
    if (!view) return out;
    // Measured as it settles: what plays once (a node's entrance, a transition) is
    // played to its end first.
    for (const a of view.getAnimations({ subtree: true })) {
      const t = a.effect && a.effect.getComputedTiming ? a.effect.getComputedTiming() : null;
      if (t && isFinite(t.endTime)) a.finish();
    }
    const shown = (el) => el.getClientRects().length > 0;
    const els = [...view.querySelectorAll("[data-weft]")].filter(shown);
    const top = els[0];
    const probe = div();
    probe.style.display = "none";
    view.appendChild(probe);
    const resolveColor = (css) => {
      probe.style.color = "";
      probe.style.color = css;
      return rgba(getComputedStyle(probe).color);
    };
    try {
      // Pictures that didn't load: which source, and why.
      for (const el of view.querySelectorAll("[data-weft-missing]")) {
        const src = el.getAttribute("data-weft-src") || "";
        const shown = src.length > 120 ? src.slice(0, 117) + "…" : src;
        if (el.getAttribute("data-weft-in") === "canvas") {
          const node = el.closest("[data-weft]");
          add("picture", node ? node.getAttribute("data-weft") : null, `the canvas's picture "${shown}" didn't load: ${el.getAttribute("data-weft-missing")}. Nothing is drawn there.`);
          continue;
        }
        add("picture", el.getAttribute("data-weft"), `img src="${shown}" didn't load: ${el.getAttribute("data-weft-missing")}. The person sees a grey box with a picture icon there.`);
      }
      // The view wider than what holds it.
      const room = contentWidth(root);
      const wide = Math.max(view.getBoundingClientRect().width, view.scrollWidth);
      if (top && wide > room + 1) {
        // The node that reaches furthest, the innermost of those that reach as far.
        const edge = root.getBoundingClientRect().left + root.clientLeft + (parseFloat(getComputedStyle(root).paddingLeft) || 0) + room;
        let far = top, most = -Infinity;
        for (const el of els) {
          const right = el.getBoundingClientRect().right;
          if (right > most + 0.5 || (right > most - 0.5 && far.contains(el))) (far = el), (most = Math.max(most, right));
        }
        const past = most > edge + 1 && far !== top ? `; ${named(far)} reaches ${Math.round(most - edge)}px past its edge` : "";
        add("overflow", far.getAttribute("data-weft"), `The view is ${Math.round(wide)}px wide but has ${Math.round(room)}px${past}. Make it narrower, or let it wrap or shrink.`);
      }
      // Before the overflow check, whose finding for the same words says less.
      rings(view, add);
      overflow(els, add);
      textChecks(view, els, add, resolveColor);
      crowding(els, add);
      crushed(els, add);
    } finally {
      probe.remove();
    }
    return out;
  }

  const OPAQUE = new Set(["chart", "draw", "icon", "input", "select", "web", "img", "ring", "progress", "code", "map"]);

  // What doesn't fit its box: a text wider or taller than its own box, and a node that
  // reaches past the room the box it's in gives it, up to the first box that scrolls or
  // cuts it off. Only the deepest box is told, which the ones around it overflow by.
  function overflow(els, add) {
    const boxes = new Map();
    const boxOf = (el) => {
      let b = boxes.get(el);
      if (b) return b;
      const cs = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      const p = (k) => parseFloat(cs[k]) || 0;
      b = {
        cs,
        r,
        room: { left: r.left + p("borderLeftWidth") + p("paddingLeft"), right: r.right - p("borderRightWidth") - p("paddingRight"), top: r.top + p("borderTopWidth") + p("paddingTop"), bottom: r.bottom - p("borderBottomWidth") - p("paddingBottom") },
        sx: /auto|scroll/.test(cs.overflowX),
        sy: /auto|scroll/.test(cs.overflowY),
        cx: cs.overflowX !== "visible",
        cy: cs.overflowY !== "visible",
      };
      boxes.set(el, b);
      return b;
    };
    const found = new Map();
    const note = (box, axis, by, worst, side) => {
      const had = found.get(box);
      if (!had || by > had.by) found.set(box, { axis, by, worst, side });
    };
    const up = (el) => (el.parentElement ? el.parentElement.closest("[data-weft]") : null);
    for (const el of els) {
      const kind = el.getAttribute("data-weft-kind");
      const b = boxOf(el);
      if (b.cs.display === "contents" || b.cs.display === "inline") continue;
      // Its own text, past its box.
      if (!OPAQUE.has(kind) && !el.querySelector("[data-weft]") && !el.matches("[data-weft-clamp], :has([data-weft-clamp])")) {
        // A line's glyphs may reach past a tight line height; that's not overflow.
        const size = parseFloat(b.cs.fontSize) || 14, lh = parseFloat(b.cs.lineHeight) || size * 1.2;
        const x = b.sx ? 0 : el.scrollWidth - el.clientWidth;
        const y = b.sy ? 0 : el.scrollHeight - el.clientHeight - Math.max(0, size * 1.4 - lh);
        if (x > 1) note(el, "x", x, null, "right");
        else if (y > 1) note(el, "y", y, null, "bottom");
      }
      if (b.cs.position === "absolute" || b.cs.position === "fixed" || (!b.r.width && !b.r.height) || moved(el, b.cs)) continue;
      // Itself, past the boxes it's in.
      for (let a = up(el); a; a = up(a)) {
        const p = boxOf(a);
        if (moved(a, p.cs)) break;
        if (p.cs.display !== "contents") {
          const right = b.r.right - p.room.right, left = p.room.left - b.r.left;
          const bottom = b.r.bottom - p.room.bottom, top = p.room.top - b.r.top;
          const x = p.sx ? 0 : Math.max(right, left), y = p.sy ? 0 : Math.max(bottom, top);
          if (x > 1 && x >= y) note(a, "x", x, el, right >= left ? "right" : "left");
          else if (y > 1) note(a, "y", y, el, bottom >= top ? "bottom" : "top");
          if (p.cx || p.cy) break;
        }
      }
    }
    const all = [...found.keys()];
    for (const box of all) {
      if (all.some((o) => o !== box && box.contains(o))) continue;
      const f = found.get(box);
      const b = boxOf(box);
      let how = "spills out";
      for (let a = box; a; a = up(a)) {
        const p = boxOf(a);
        if (f.axis === "x" ? p.cx : p.cy) {
          how = a === box ? "is cut off" : `is cut off by ${a.getAttribute("data-weft")}`;
          break;
        }
      }
      if (f.worst) {
        const room = f.axis === "x" ? b.room.right - b.room.left : b.room.bottom - b.room.top;
        add("overflow", f.worst.getAttribute("data-weft"), `${named(f.worst)} reaches ${Math.round(f.by)}px past the ${f.axis === "x" ? "width" : "height"} of ${named(box)}, which has ${Math.round(room)}px for it, and ${how}.`);
      } else {
        const dim = f.axis === "x" ? `${box.scrollWidth}px wide in a ${box.clientWidth}px box` : `${box.scrollHeight}px tall in a ${box.clientHeight}px box`;
        add("overflow", box.getAttribute("data-weft"), `The text of ${named(box)} is ${dim}, and ${how === "spills out" ? "spills out" : "the rest " + how}.`);
      }
    }
  }


  // What's in a ring's middle wider than the circle inside its stroke: its words run into
  // the ring, or past it, on every app. Measured by what it draws, so a box as wide as
  // the ring with short words in it is fine.
  function rings(view, add) {
    for (const ring of view.querySelectorAll("[data-weft-kind=ring][data-weft-inside]")) {
      const inside = +ring.getAttribute("data-weft-inside");
      const mid = ring.lastElementChild;
      if (!mid || !(inside > 0)) continue;
      for (const k of mid.children) {
        if (!k.hasAttribute("data-weft")) continue;
        const r = document.createRange();
        r.selectNodeContents(k);
        const wide = r.getBoundingClientRect().width;
        if (wide > inside + 1) add("overflow", k.getAttribute("data-weft"), `${named(k)} is ${Math.round(wide)}px wide, but ring ${ring.getAttribute("data-weft")} has ${Math.round(inside)}px inside its stroke, so it runs into the ring. Make its words smaller or fewer, or the ring bigger (size, or w- and h- classes).`);
      }
    }
  }

  // The colour behind a point of an element: its backgrounds, nearest last, laid over
  // the page's.
  function behind(el, x, y, resolveColor) {
    const layers = [];
    for (let e = el; e && e.nodeType === 1; e = e.parentElement) {
      const cs = getComputedStyle(e);
      if (cs.backgroundImage && cs.backgroundImage.includes("gradient")) {
        const g = gradientAt(cs.backgroundImage, e.getBoundingClientRect(), x, y);
        if (g) {
          layers.push(g);
          if (g[3] >= 1) break;
        }
      }
      const c = rgba(cs.backgroundColor);
      if (c && c[3] > 0) {
        layers.push(c);
        if (c[3] >= 1) break;
      }
    }
    let base = [255, 255, 255, 1];
    if (!layers.length || layers[layers.length - 1][3] < 1) {
      const page = rgba(getComputedStyle(document.body).backgroundColor);
      const html = rgba(getComputedStyle(document.documentElement).backgroundColor);
      base = page && page[3] >= 1 ? page : html && html[3] >= 1 ? html : resolveColor("var(--bg, #fff)") || base;
    } else base = layers.pop();
    for (let i = layers.length - 1; i >= 0; i--) base = over(layers[i], base);
    return base;
  }

  function over(a, b) {
    const t = a[3];
    return [a[0] * t + b[0] * (1 - t), a[1] * t + b[1] * (1 - t), a[2] * t + b[2] * (1 - t), 1];
  }

  // A linear gradient's colour at a point of its box, from its computed value.
  function gradientAt(image, r, x, y) {
    const body = /linear-gradient\((.*)\)$/i.exec(image.trim());
    const cols = [...image.matchAll(/(rgba?\([^)]*\)|color\(srgb[^)]*\))\s*(-?[\d.]+%)?/gi)].map((m) => [rgba(m[1]), m[2] ? parseFloat(m[2]) / 100 : null]).filter((c) => c[0]);
    if (!cols.length) return null;
    cols.forEach((c, i) => c[1] === null && (c[1] = cols.length > 1 ? i / (cols.length - 1) : 0));
    let t = 0.5;
    if (body) {
      const m = /^\s*(-?[\d.]+)deg/.exec(body[1]);
      const a = ((m ? parseFloat(m[1]) : 180) * Math.PI) / 180;
      const dx = Math.sin(a), dy = -Math.cos(a);
      const length = Math.abs(r.width * dx) + Math.abs(r.height * dy) || 1;
      t = ((x - (r.left + r.width / 2)) * dx + (y - (r.top + r.height / 2)) * dy) / length + 0.5;
    }
    t = Math.max(0, Math.min(1, t));
    for (let i = 0; i < cols.length - 1; i++) {
      const [ca, pa] = cols[i], [cb, pb] = cols[i + 1];
      if (t <= pb || i === cols.length - 2) {
        const f = pb > pa ? Math.max(0, Math.min(1, (t - pa) / (pb - pa))) : 0;
        return ca.map((v, k) => v + (cb[k] - v) * f);
      }
    }
    return cols[0][0];
  }

  function ratio(a, b) {
    const la = lum(a), lb = lum(b);
    return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
  }

  // Whether text's colour is one of loom's own (a token, or the default ink), which
  // the theme already pairs with its surfaces: only a view's own colours are held to
  // WCAG's 4.5:1, and loom's to 3:1, so a view built from loom's pieces isn't told
  // about loom's palette.
  function tokenInk(pe, view) {
    for (let e = pe; e && e !== view.parentElement; e = e.parentElement) {
      const c = e.style && e.style.color;
      if (c) return /^(var\(--|color-mix\(in srgb, var\(--)/.test(c) || c === "currentcolor";
    }
    return true;
  }

  // Text in loom's own chrome (data-weft-chrome: a map's labels and credit) isn't the
  // agent's, so it isn't checked.
  function textChecks(view, els, add, resolveColor) {
    const walk = document.createTreeWalker(view, NodeFilter.SHOW_TEXT, {
      acceptNode: (t) => (!t.data.trim() || t.parentElement.closest("svg, style, script, select, textarea, iframe, .weft-tip, [data-weft-chrome]") ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    const range = document.createRange();
    for (let t = walk.nextNode(); t; t = walk.nextNode()) {
      const pe = t.parentElement;
      range.selectNodeContents(t);
      const r = range.getBoundingClientRect();
      if (!r.width || !r.height) continue;
      const host = nodeOf(pe, view);
      if (!host) continue;
      const id = host.getAttribute("data-weft");
      const cs = getComputedStyle(pe);
      const size = parseFloat(cs.fontSize) || 14;
      const weight = parseFloat(cs.fontWeight) || 400;
      const words = `"${snip(t.data)}"`;
      if (size < 10.95) add("small", id, `${words} (${id}) is ${+size.toFixed(1)}px; text should be at least 11px.`);
      const fg = rgba(cs.color);
      if (!fg) continue;
      let alpha = fg[3];
      for (let e = pe; e && e !== view.parentElement; e = e.parentElement) {
        // What an endless animation does to it now is not how it looks.
        const o = e.getAnimations().length ? e.style.opacity || "1" : getComputedStyle(e).opacity;
        alpha *= isNaN(parseFloat(o)) ? 1 : parseFloat(o);
      }
      const bg = behind(pe, r.left + r.width / 2, r.top + r.height / 2, resolveColor);
      const ink = over([fg[0], fg[1], fg[2], alpha], bg);
      const c = ratio(ink, bg);
      const large = size >= 18 || (weight >= 600 && size >= 14);
      const need = large || tokenInk(pe, view) ? 3 : 4.5;
      if (c < need) add("contrast", id, `${words} (${id}) has a contrast of ${c.toFixed(1)}:1 against what's behind it; it needs ${need}:1.`);
      touching((range.getClientRects()[0] || r).height, r, pe, host, view, id, words, add);
    }
    // A drawing's words, at the size its box scales them to.
    for (const t of view.querySelectorAll('[data-weft-kind="draw"] text')) {
      const m = t.getScreenCTM && t.getScreenCTM();
      if (!m || !t.getClientRects().length || !t.textContent.trim()) continue;
      const size = (parseFloat(getComputedStyle(t).fontSize) || 12) * Math.hypot(m.a, m.b);
      const host = nodeOf(t, view);
      if (host && size < 10.95) {
        const id = host.getAttribute("data-weft");
        add("small", id, `"${snip(t.textContent)}" in drawing ${id} shows at ${+size.toFixed(1)}px; text should be at least 11px.`);
      }
    }
  }

  function snip(s) {
    const t = s.replace(/\s+/g, " ").trim();
    const w = t.split(" ").slice(0, 6).join(" ");
    return w.length > 48 ? w.slice(0, 47) + "…" : w + (w.length < t.length ? "…" : "");
  }

  function drawnSides(cs) {
    const bg = rgba(cs.backgroundColor);
    const filled = (bg && bg[3] > 0.02) || (cs.backgroundImage && cs.backgroundImage !== "none");
    const side = (k) => filled || ((parseFloat(cs[`border${k}Width`]) || 0) > 0 && cs[`border${k}Style`] !== "none" && (rgba(cs[`border${k}Color`]) || [0, 0, 0, 1])[3] > 0.02);
    return { top: side("Top"), right: side("Right"), bottom: side("Bottom"), left: side("Left") };
  }

  // Text that touches the drawn edge of the box it's in.
  function touching(line, r, pe, host, view, id, words, add) {
    let box = null;
    for (let e = pe; e && e !== view; e = e.parentElement) {
      const cs = getComputedStyle(e);
      // A run's chip or highlight is drawn round its glyphs; it isn't a box.
      if (cs.display === "contents" || cs.display === "inline") continue;
      const d = drawnSides(cs);
      if (d.top || d.right || d.bottom || d.left) {
        box = { e, cs, d };
        break;
      }
    }
    if (!box) return;
    const b = box.e.getBoundingClientRect(), cs = box.cs;
    // The line's own room above and below its glyphs.
    const lh = parseFloat(getComputedStyle(pe).lineHeight) || r.height * 1.2;
    const lead = Math.max(0, (lh - line) / 2);
    const gaps = {
      top: r.top - lead - (b.top + (parseFloat(cs.borderTopWidth) || 0)),
      bottom: b.bottom - (parseFloat(cs.borderBottomWidth) || 0) - (r.bottom + lead),
      left: r.left - (b.left + (parseFloat(cs.borderLeftWidth) || 0)),
      right: b.right - (parseFloat(cs.borderRightWidth) || 0) - r.right,
    };
    for (const side of ["top", "right", "bottom", "left"]) {
      if (box.d[side] && gaps[side] < 1 && gaps[side] > -3) {
        const owner = nodeOf(box.e, view);
        const where = owner && owner !== host ? `its box ${owner.getAttribute("data-weft")}` : "its own box";
        add("crowding", id, `${words} (${id}) touches the ${side} edge of ${where}; give that box some padding.`);
        return;
      }
    }
  }

  function crowding(els, add) {
    for (const el of els) {
      const cs = getComputedStyle(el);
      if (!/flex|grid/.test(cs.display)) continue;
      const items = [];
      const gather = (p) => {
        for (const k of p.children) {
          if (k.hasAttribute("data-weft")) items.push(k);
          else if (getComputedStyle(k).display === "contents") gather(k);
        }
      };
      gather(el);
      const drawn = items.filter((k) => k.getClientRects().length && getComputedStyle(k).position !== "absolute");
      for (let i = 0; i + 1 < drawn.length; i++) {
        const a = drawn[i], b = drawn[i + 1];
        const ra = a.getBoundingClientRect(), rb = b.getBoundingClientRect();
        if (!ra.width || !ra.height || !rb.width || !rb.height) continue;
        const da = drawnSides(getComputedStyle(a)), db = drawnSides(getComputedStyle(b));
        const side = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top) > 0;
        let gap, faces;
        if (side) {
          const [l, r, dl, dr] = ra.left <= rb.left ? [ra, rb, da, db] : [rb, ra, db, da];
          gap = r.left - l.right;
          faces = dl.right && dr.left;
        } else {
          const [t, u, dt, du] = ra.top <= rb.top ? [ra, rb, da, db] : [rb, ra, db, da];
          gap = u.top - t.bottom;
          faces = dt.bottom && du.top;
        }
        if (faces && gap < 3.5) {
          add("crowding", b.getAttribute("data-weft"), `${named(a)} and ${named(b)} are ${Math.max(0, Math.round(gap))}px apart; give them at least 4px between them.`);
        }
      }
    }
  }

  // Text a flex row squeezes: narrower than its longest word, which the row has room
  // for, or wrapped to far more lines than the text beside it, in a sliver of the row
  // (#588, a Steps title one letter a line beside a long meta).
  function crushed(els, add) {
    const measure = document.createElement("canvas").getContext("2d");
    const rowOf = (el) => {
      for (let p = el.parentElement; p; p = p.parentElement) {
        const cs = getComputedStyle(p);
        if (cs.display === "contents") continue;
        return /flex/.test(cs.display) && /^row/.test(cs.flexDirection) ? p : null;
      }
      return null;
    };
    const textOf = (el) => !OPAQUE.has(el.getAttribute("data-weft-kind")) && !el.querySelector("[data-weft]") && el.textContent.trim().length > 0;
    const linesOf = (el, cs) => {
      const lh = parseFloat(cs.lineHeight) || (parseFloat(cs.fontSize) || 14) * 1.2;
      return Math.round((el.clientHeight - (parseFloat(cs.paddingTop) || 0) - (parseFloat(cs.paddingBottom) || 0)) / lh);
    };
    for (const el of els) {
      if (!textOf(el)) continue;
      const row = rowOf(el);
      if (!row) continue;
      const cs = getComputedStyle(el);
      // Cut on purpose, or broken anywhere on purpose.
      if (cs.whiteSpace === "nowrap" || cs.whiteSpace === "pre" || cs.textOverflow === "ellipsis" || el.matches("[data-weft-clamp], :has([data-weft-clamp])")) continue;
      if (cs.wordBreak === "break-all" || cs.overflowWrap === "anywhere") continue;
      const width = contentWidth(el);
      const room = contentWidth(row);
      // Built from its parts: the shorthand is empty when tabular-nums is set.
      measure.font = `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
      let word = "", longest = 0;
      for (const w of el.textContent.split(/\s+/).slice(0, 200)) {
        const ww = measure.measureText(w).width;
        if (ww > longest) (longest = ww), (word = w);
      }
      const others = [...row.querySelectorAll("[data-weft]")].filter((k) => k !== el && !el.contains(k) && rowOf(k) === row && textOf(k) && k.getClientRects().length);
      const lines = linesOf(el, cs);
      const most = Math.max(1, ...others.map((k) => linesOf(k, getComputedStyle(k))));
      const fix = "give it a min-w, or let what's beside it shrink-0 or take a max-w, or put that under it";
      const id = el.getAttribute("data-weft");
      if (longest > width + 1 && longest + 40 <= room) {
        add("crushed", id, `${named(el)} is squeezed to ${Math.round(width)}px in its row, narrower than its longest word "${snip(word)}" (${Math.round(longest)}px), so it breaks inside words; ${fix}.`);
      } else if (others.length && lines >= 5 && lines >= 3 * most && width * 4 < room) {
        add("crushed", id, `${named(el)} wraps to ${lines} lines in ${Math.round(width)}px of its ${Math.round(room)}px row, beside text of ${most}; ${fix}.`);
      }
    }
  }

  // ---- What a view's script copied, from a press here.

  async function copy(frame, files) {
    if (!frame || typeof navigator === "undefined" || !navigator.clipboard) return false;
    try {
      if (typeof frame.text === "string") {
        await navigator.clipboard.writeText(frame.text);
        return true;
      }
      if (typeof frame.file !== "string" || typeof ClipboardItem !== "function") return false;
      const at = typeof files === "function" ? files(frame.file) : "/files/" + frame.file;
      const blob = await (await fetch(at)).blob();
      await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
      return true;
    } catch (e) {
      return false;
    }
  }

  window.weft = { render, frame, lint, copy, sound, invalid };
})();
