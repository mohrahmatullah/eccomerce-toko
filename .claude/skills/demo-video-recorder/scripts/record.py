"""Record one demo video of a web app running on a LOCAL copy. Usage: record.py <video dir> [--dry] [--config config.yaml]

The video dir holds steps.json (captions + narration), audio/<id>.wav (from tts.py, optional) and flow.py (the clicks).
Without audio/<id>.wav (no voice engine) a step lasts its "hold_seconds", or the reading time of its caption
(timing.silent_*). Per step in steps.json: "highlight": true highlights every element the step points at or clicks;
"highlight": "<selector>" or {"target", "when": "start"|"end", "hold_ms", "shape", "color", "dim"} highlights one element
before ("start") or after ("end") the step's clicks; "card": {"label", "title"} shows a small step card at the bottom left only when style.step_card.enabled is true
(off by default; compose.py adds a mini nav bar above the video instead).
flow.py defines optionally STORAGE (dict written to localStorage before the app loads, for example a demo login key) and
steps(h) -> {step id: function}. Each function gets the helper `h` (see Helper). The first step id "intro" is the title card
and needs no function. Writes raw/<video>.webm and marks.json (start/end of each step, used by compose.py).
--dry writes dry/<id>.png instead of a video, and dry/FAIL-<id>.png on an error.

Safety: point app.base_url at a LOCAL copy with throwaway data. Never record against production: every click is real.
Needs `playwright` (for example: uv run --with playwright python record.py <dir>). With browser.executable_path unset,
Playwright's own Chromium is used (installed once with `playwright install chromium`); or set the path to an installed Chrome.
"""
import contextlib
import importlib.util
import json
import os
import sys
import time
import wave

from playwright.sync_api import sync_playwright

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _cfg  # noqa: E402

cfg, argv = _cfg.arg_config(sys.argv[1:])
DRY = "--dry" in argv
V = os.path.abspath([a for a in argv if not a.startswith("--")][0])
BASE = os.environ.get("DEMO_BASE_URL", cfg["app"]["base_url"])
B, S = cfg["browser"], cfg["style"]
W, H = B["width"], B["height"]
PAD = cfg["timing"]["pad_seconds"]

STEPS = json.load(open(os.path.join(V, "steps.json"), encoding="utf-8"))
spec = importlib.util.spec_from_file_location("flow", os.path.join(V, "flow.py"))
flow = importlib.util.module_from_spec(spec)
spec.loader.exec_module(flow)
TM, HL, CL = cfg["timing"], cfg["highlight"], cfg["click"]
DUR = {}
for n, s in enumerate(STEPS):
    wav = os.path.join(V, "audio", s["id"] + ".wav")
    if os.path.isfile(wav):
        with contextlib.closing(wave.open(wav)) as w:
            DUR[s["id"]] = w.getnframes() / w.getframerate()
    else:  # silent video: time from the caption length
        DUR[s["id"]] = float(s.get("hold_seconds") or _cfg.silent_seconds(cfg, " ".join(x for x in _cfg.caption_lines(cfg, s, n) if x)))

RING = _cfg.rgb_hex(S["ring"])
OUTL = _cfg.rgb_hex(S["ring_outline"])
# Click marker: a ring with an outline (visible on any button colour) that glides to each target. On every click it presses
# in and sends out click.pulse_count expanding rings (the pulse). Hidden on file:// pages (the title card). No arrow cursor.
# Highlight: a rounded box tight around the element plus a circle centred on it, in highlight.color, optional page dim.
CURSOR = r"""
(() => {
  const P = __PULSE__, HL = __HL__;
  const ring = (id, z) => { const r = document.createElement('div'); r.id = id;
    Object.assign(r.style,{position:'fixed',width:'54px',height:'54px',marginLeft:'-27px',marginTop:'-27px',borderRadius:'50%',
      boxSizing:'border-box',border:'4px solid #RING',background:'rgba(0,0,0,.10)',zIndex:z,pointerEvents:'none'}); return r; };
  const add = () => {
    if (location.protocol === 'file:' || document.getElementById('__cur')) return;
    const c = ring('__cur', 2147483647);
    Object.assign(c.style,{boxShadow:'0 0 0 3px #OUTL, 0 3px 12px rgba(0,0,0,.35)',left:(window.__cx||720)+'px',top:(window.__cy||450)+'px',
      transition:'left .7s cubic-bezier(.4,0,.2,1), top .7s cubic-bezier(.4,0,.2,1), transform .14s ease-out'});
    document.documentElement.appendChild(c);
  };
  window.__move = (x,y) => { add(); window.__cx=x; window.__cy=y; const c=document.getElementById('__cur'); if(c){c.style.left=x+'px'; c.style.top=y+'px';} };
  window.__ripple = () => { add(); const c=document.getElementById('__cur'); if(!c||!P.on) return;
    c.animate([{transform:'scale(1)'},{transform:'scale(.78)'},{transform:'scale(1)'}],{duration:P.press*2,easing:'ease-out'});
    for (let i=0;i<P.count;i++) { const r = ring('', 2147483646);
      Object.assign(r.style,{left:window.__cx+'px',top:window.__cy+'px',background:'transparent',boxShadow:'0 0 0 2px #OUTL'});
      document.documentElement.appendChild(r);
      const a = r.animate([{transform:'scale(.4)',opacity:1},{transform:'scale('+P.scale+')',opacity:0}],
        {duration:P.ms,delay:i*P.gap,easing:'cubic-bezier(.2,.6,.3,1)',fill:'both'});
      a.onfinish = () => r.remove(); } };
  window.__hl = (b, o) => { o = Object.assign({}, HL, o||{}); window.__hlclear();
    const pad=o.padding, x=b.x-pad, y=b.y-pad, w=b.width+2*pad, h=b.height+2*pad, cx=b.x+b.width/2, cy=b.y+b.height/2;
    const g = document.createElement('div'); g.id='__hl';
    Object.assign(g.style,{position:'fixed',inset:'0',pointerEvents:'none',zIndex:2147483645,opacity:0,transition:'opacity '+o.fade_ms+'ms'});
    if (o.dim>0) { const d=document.createElement('div');
      Object.assign(d.style,{position:'fixed',left:x+'px',top:y+'px',width:w+'px',height:h+'px',borderRadius:o.radius+'px',
        boxShadow:'0 0 0 200vmax rgba(0,0,0,'+o.dim+')'}); g.appendChild(d); }
    if (o.shape!=='circle') { const r=document.createElement('div');
      Object.assign(r.style,{position:'fixed',left:x+'px',top:y+'px',width:w+'px',height:h+'px',boxSizing:'border-box',
        border:o.width+'px solid '+o.color,borderRadius:o.radius+'px'}); g.appendChild(r); }
    if (o.shape!=='box') { const dia=Math.max(w,h)*o.circle_scale; const c=document.createElement('div');
      Object.assign(c.style,{position:'fixed',left:(cx-dia/2)+'px',top:(cy-dia/2)+'px',width:dia+'px',height:dia+'px',boxSizing:'border-box',
        border:o.width+'px solid '+o.color,borderRadius:'50%',boxShadow:'0 0 0 1px rgba(255,255,255,.7)'}); g.appendChild(c);
      c.animate([{transform:'scale(1.35)',opacity:0},{transform:'scale(1)',opacity:1}],{duration:o.fade_ms*2,easing:'cubic-bezier(.2,.7,.3,1)'}); }
    document.documentElement.appendChild(g); g.offsetWidth; g.style.opacity=1; };
  // Step card: dark rounded card at the bottom left, coloured bar, small label line and a title line.
  window.__card = (label, title) => { const old=document.getElementById('__card'); if(old) old.remove();
    if ((!title && !label) || location.protocol === 'file:') return; const C = __CARD__;
    const k=document.createElement('div'); k.id='__card';
    Object.assign(k.style,{position:'fixed',left:'24px',bottom:'24px',maxWidth:'38%',background:C.bg,borderLeft:'6px solid '+C.bar,
      borderRadius:'12px',padding:'12px 18px',zIndex:2147483644,pointerEvents:'none',boxShadow:'0 6px 18px rgba(0,0,0,.25)',fontFamily:C.font});
    const a=document.createElement('div'); a.textContent=label||''; Object.assign(a.style,{color:C.label,fontSize:'15px',marginBottom:'4px'});
    const b=document.createElement('div'); b.textContent=title||''; Object.assign(b.style,{color:C.text,fontSize:'20px',fontWeight:600});
    k.appendChild(a); k.appendChild(b); document.documentElement.appendChild(k); };
  window.__hlclear = () => { const g=document.getElementById('__hl'); if(!g) return; g.id=''; g.style.opacity=0; setTimeout(()=>g.remove(), 400); };
  document.addEventListener('DOMContentLoaded', add); if (document.readyState !== 'loading') add();
})();
""".replace("#RING", "#" + RING).replace("#OUTL", "#" + OUTL).replace("__PULSE__", json.dumps(
    {"on": bool(CL["pulse"]), "count": int(CL["pulse_count"]), "ms": int(CL["pulse_ms"]), "gap": int(CL["pulse_gap_ms"]),
     "scale": float(CL["pulse_scale"]), "press": int(CL["press_ms"])})).replace("__HL__", json.dumps(
    {k: HL[k] for k in ("color", "width", "padding", "radius", "shape", "circle_scale", "fade_ms", "dim")})).replace(
    "__CARD__", json.dumps(dict(S["step_card"], font=S["title_font_stack"])))

# Title card: full frame, bar on the left, big title, grey subtitle. Loaded as a file:// page: about:blank records shrunk to a corner.
TITLE = """<!doctype html><html><head><meta charset="utf-8"></head><body style="margin:0">
<div style="position:fixed;inset:0;background:{bg};border-left:28px solid {bar};display:flex;flex-direction:column;justify-content:center;padding-left:140px;font-family:{fonts}">
<div style="font-size:{size}px;font-weight:500;color:{ink};letter-spacing:.02em">{title}</div>
<div style="font-size:40px;color:{sub};margin-top:28px">{subtitle}</div></div></body></html>"""


class Helper:
    """What a flow step can use. Locators are Playwright locators (page.get_by_role(...), page.get_by_text(...), ...)."""

    def __init__(self, page):
        self.page = page
        self.base = BASE
        self.step = {}

    def begin(self, step):
        """Called before each step: clears the last highlight and shows this step's card."""
        self.step = step
        self.page.evaluate("window.__hlclear && window.__hlclear()")
        self._card()

    def _card(self):
        c = (self.step.get("card") or {}) if S["step_card"].get("enabled") else {}
        self.page.evaluate("([a,b]) => window.__card && window.__card(a,b)", [c.get("label", ""), c.get("title", "")])

    def goto(self, path, ms=1200):
        self.page.goto(BASE + path)
        self.settle(ms)

    def settle(self, ms=900):
        self.page.wait_for_load_state("networkidle")
        self._card()  # a new page loses the overlays: show the step card again
        self.page.wait_for_timeout(ms)

    def wait(self, ms):
        self.page.wait_for_timeout(ms)

    def point(self, loc):
        """Glide the ring to an element (scrolls it into view first)."""
        loc.scroll_into_view_if_needed()
        self.page.wait_for_timeout(250)
        bb = loc.bounding_box()
        x, y = bb["x"] + bb["width"] / 2, bb["y"] + bb["height"] / 2
        self.page.evaluate("window.__move(%s,%s)" % (x, y))
        self.page.mouse.move(x, y, steps=12)
        if self.step.get("highlight") is True:  # "highlight": true = every element the step points at
            self.page.evaluate("([b,o]) => window.__hl(b,o)", [bb, {}])
        self.page.wait_for_timeout(800)

    def click(self, loc, settle_ms=None):
        """Point at it, pulse the ring, click; optionally wait for the next page."""
        self.point(loc)
        self.page.evaluate("window.__ripple()")
        self.page.wait_for_timeout(int(CL["press_ms"]) + 60)
        loc.click()
        if settle_ms is not None:
            self.settle(settle_ms)

    def highlight(self, loc, hold_ms=None, **style):
        """Draw the highlight (box + circle, see config highlight) around an element, hold it, then fade it out.
        `loc` is a Playwright locator or a selector string; style keys override config highlight (shape, color, dim, ...).
        hold_ms=0 leaves it on until the next highlight or h.unhighlight()."""
        if isinstance(loc, str):
            loc = self.page.locator(loc).first
        loc.scroll_into_view_if_needed()
        self.page.wait_for_timeout(200)
        self.page.evaluate("([b,o]) => window.__hl(b,o)", [loc.bounding_box(), style])
        hold = HL["hold_ms"] if hold_ms is None else hold_ms
        if hold:
            self.page.wait_for_timeout(int(hold))
            self.unhighlight()

    def unhighlight(self):
        self.page.evaluate("window.__hlclear && window.__hlclear()")
        self.page.wait_for_timeout(int(HL["fade_ms"]) + 50)

    def type(self, loc, text):
        self.click(loc)
        loc.fill("")
        self.page.keyboard.type(text, delay=60)

    def button(self, name):
        return self.page.get_by_role("button", name=name).or_(self.page.get_by_role("link", name=name)).first

    def link(self, name):
        return self.page.get_by_role("link", name=name).first

    def text(self, t):
        return self.page.get_by_text(t).first

    def scroll(self, dy, ms=1400):
        self.page.evaluate("window.scrollBy({top:%d,behavior:'smooth'})" % dy)
        self.page.wait_for_timeout(ms)


def main():
    os.makedirs(os.path.join(V, "dry"), exist_ok=True)
    with sync_playwright() as p:
        kw = {"headless": B["headless"]}
        if B.get("executable_path"):
            kw["executable_path"] = os.path.expanduser(B["executable_path"])
        elif B.get("channel"):
            kw["channel"] = B["channel"]
        b = p.chromium.launch(**kw)
        ctx = b.new_context(viewport={"width": W, "height": H}, locale=cfg["app"]["locale"],
                            record_video_dir=None if DRY else os.path.join(V, "raw"), record_video_size={"width": W, "height": H})
        storage = dict(cfg["app"]["local_storage"])
        storage.update(getattr(flow, "STORAGE", {}))
        ctx.add_init_script("try{const kv=%s;for(const k in kv)localStorage.setItem(k,kv[k]);}catch(e){}" % json.dumps(storage))
        ctx.add_init_script(CURSOR)
        page = ctx.new_page()
        t0 = time.monotonic()
        h = Helper(page)
        fns = flow.steps(h)

        def intro():
            t = STEPS[0]
            card = os.path.join(V, "title-card.html")
            # Fit the title on one line: CJK characters are about 1 em wide, Latin about 0.56 em.
            em = sum(1.0 if _cfg.has_cjk(ch) else 0.56 for ch in t["title"]) or 1
            size = int(max(56, min(118, (W - 168 - 80) / em)))
            open(card, "w", encoding="utf-8").write(TITLE.format(
                bg=S["title_bg"], bar=S["title_bar"], ink=S["title_ink"], sub=S["title_sub"], fonts=S["title_font_stack"],
                title=t["title"], subtitle=t.get("sub", ""), size=size))
            page.goto("file://" + card)
            page.wait_for_timeout(600)

        marks = []
        for s in STEPS:
            start = time.monotonic() - t0
            hl = s.get("highlight")
            hl = ({"target": hl} if isinstance(hl, str) else dict(hl)) if hl and hl is not True else None
            when = (hl or {}).pop("when", HL["when"]) if hl else None
            try:
                if s["id"] != "intro":
                    h.begin(s)
                if hl and when == "start":
                    h.highlight(hl.pop("target"), **hl)
                (intro if s["id"] == "intro" else fns[s["id"]])()
                if hl and when == "end":
                    h.highlight(hl.pop("target"), **hl)
            except Exception:
                page.screenshot(path=os.path.join(V, "dry", "FAIL-" + s["id"] + ".png"))
                print("FAIL", s["id"], page.url, flush=True)
                raise
            left = DUR[s["id"]] + PAD - (time.monotonic() - t0 - start)
            if left > 0 and not DRY:
                page.wait_for_timeout(int(left * 1000))
            end = time.monotonic() - t0
            marks.append({"id": s["id"], "start": round(start, 3), "end": round(end, 3), "url": page.url})
            if DRY:
                page.screenshot(path=os.path.join(V, "dry", s["id"] + ".png"))
            print(s["id"], round(start, 1), round(end, 1), page.url, flush=True)
        page.wait_for_timeout(1200)
        video = None if DRY else str(page.video.path())
        ctx.close()
        b.close()
        if not DRY:
            json.dump({"video": video, "marks": marks}, open(os.path.join(V, "marks.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
