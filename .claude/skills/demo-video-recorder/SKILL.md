---
name: demo-video-recorder
description: Record a demo video of the DariDanKe web dashboards (/seller PWA, /admin) by itself - a Playwright script clicks through one user story on the LOCAL dev stack with throwaway data, then a title card, a blue click ring that pulses on every click, a mini nav bar above the video, a blue highlight on the element each step talks about, Indonesian captions ("Langkah N: ...", optional English line) and an optional AI voice-over (Gemini TTS only when GEMINI_API_KEY is set; otherwise a silent video with captions) are added, producing an MP4 plus step screenshots. Use when someone says "buat video demo", "rekam video alur penjual / admin", "video walkthrough dashboard", "tambah voice-over dan caption", "record a demo video of this flow", or after the UI changed and the videos must be re-recorded. Mobile (Flutter) apps are NOT covered: use adb screenrecord or Maestro for those.
---

# Demo video recorder

One video = one user story (one role doing one group of actions), recorded automatically on a **local copy** of the app with
throwaway data, then dressed with a title card, a pulsing click ring, highlights, numbered captions and (optionally) a voice-over.

What the viewer sees:
- **Click pulse.** A blue ring (`style.ring`, default #1A73E8) with a white outline glides to each target; on every `h.click` it presses in and sends out
  `click.pulse_count` expanding rings (`click.pulse_ms`, `click.pulse_scale`). `click.pulse: false` turns it off.
- **Highlight.** A rounded box tight around an element plus a circle centred on it (`highlight.shape`: `both`, `box` or
  `circle`), in `highlight.color` (default blue #1A73E8, like the click ring), shown for `highlight.hold_ms`, fading in and out; the page is not dimmed unless
  `highlight.dim` (0 to 1) is set. Use it to show where to look before a click or what changed after one.
- **Mini nav bar, on top.** A dark bar is ADDED above the recording (the frame grows by `nav.height`, 64 px by default), so
  it never covers or crops the app. Left: the video title (the intro step's `title`). Right: the steps, the current one on a
  filled blue chip; a step's name comes from steps.json `"nav"` (shown as "1 Buka login"), else "Langkah N". When the
  steps do not fit, it shows the current step and "2 / 7". `nav.enabled: false` removes the bar (frame = recording size).
- **Small step card: off by default.** `style.step_card.enabled: true` brings back a small per-step card at the bottom left
  from steps.json `"card": {"label", "title"}`; it is not shown otherwise, so nothing sits in the corners.
- **Captions.** Dark box at the bottom centre, white bold text, one per step. `captions.mode`: `id` (default in this
  project: only the Indonesian `cap` line), `bilingual` (`cap`, then the English `cap_en` line smaller) or `en` (only `cap_en`).
  "Langkah N: " / "Step N: " (`captions.step_prefix`, `step_prefix_en`; `{n}`) is added when a line has no step number. Font
  `style.caption_font` (Inter, bundled in `mobile-*/assets/fonts`, the only font the design system allows).
- **Voice (optional).** `tts.engine: auto` (default) uses Gemini TTS when the key is found (env var `tts.api_key_env`, default
  `GEMINI_API_KEY`, or the KEY=value file `tts.env_file`); with no key `tts.py` writes nothing and exits 0, each step then lasts
  its `hold_seconds` or the reading time of its caption (`timing.silent_*`), and the MP4 has a silent track. `engine:
  macos-say` only works on macOS (this host is Linux), `none` forces a silent video. Gemini reads Indonesian; run `check_voice.py` on every line.

Files here:
- `config.example.yaml`: app URL, browser, title-card and caption style, timing, voice engine, output (JSON works too).
- `scripts/record.py`: Playwright engine: title card, click ring and pulse, highlights, timing per step, step screenshots
  (`--dry`), `marks.json`.
- `scripts/tts.py`: narration per step (Gemini when its key is set, macOS `say` (not on Linux), or none: silent video).
- `scripts/check_voice.py`: transcribes each line back (faster-whisper) to catch extra or missing words.
- `scripts/compose.py`: ffmpeg: voice placed at each step start (or a silent track), captions burned in, H.264 + AAC.
- `templates/`: `steps.example.json`, `flow.example.py`, `start-local.example.sh`, `config.example.json`.

Needs Python 3, `playwright` (and its Chromium, or an installed Chrome via `browser.executable_path`), `ffmpeg` with libass and
libx264, and for the voice check `faster-whisper`. Run Python scripts through your tool runner of choice (`uv run --with
playwright python scripts/record.py ...` or a venv).

## Rules that never bend

- **Record on the local dev stack, never on production or staging.** Every click is real. `templates/start-local.example.sh`
  starts the E2E API (`APP_ENV=test`, fixed OTP `123456`, WhatsApp/FCM pointed at stubs so no real message goes out) on a
  fresh throwaway database; run it before every take so each take starts clean. Refuse any `app.base_url` that is not
  `localhost` / `127.0.0.1`.
- **Only film actions the product really has.** Check the FRD (`FRD.md`) and the screens in `design-system/daridanke/mockups.html`
  first; never film a missing feature, and report what the recording found that looks wrong in the product (put FRD gaps in
  `openspec/frd-review.md`, do not invent requirements).
- **Project privacy rules apply on screen.** Handover PIN, tokens and TOTP secrets never appear in a frame, caption or voice line.
  Buyer phone and address stay hidden from the seller until the order is `ACCEPTED` (SEC-25/27). Use fake names and numbers
  (`0812000000NN`); never real people's data, never the owner's real WhatsApp number. Money is shown as `Rp 12.500`.
- **No secrets anywhere.** Demo accounts only. The speech API key lives in the environment variable named by `tts.api_key_env`
  (or the private file `tts.env_file`), never in the config, the repo or the chat, and is never printed. `config.yaml`, `videos/`
  and `*.mp4` are git-ignored.
- **Locators are role, label, text or `data-testid`, never CSS classes or coordinates** (same rule as the E2E tests).
- **Caption and narration say the same thing,** with product words exactly as on screen (Indonesian UI copy).
- **Mobile apps are out of scope here.** This skill drives a browser. For the Flutter apps use `adb shell screenrecord` or a
  Maestro flow; Playwright never drives a native app.
- **Sending or publishing the video is a separate step:** show the file, the steps and what it contains, and wait for the user's yes.

## Setup (once per session)

1. Infra up: `docker compose -f infra/docker-compose.yml up -d`. Build the API once (`cargo build -p api` with `CARGO_BUILD_JOBS=2`).
2. Python deps through uv (no global install): `uv run --with playwright --with pyyaml python scripts/record.py ...`. To avoid a
   browser download, set `browser.executable_path` to the Chromium already in `~/.cache/ms-playwright/chromium-*/chrome-linux64/chrome`.
   ffmpeg needs libass and libx264 (present on this host).
3. Run `bash .claude/skills/demo-video-recorder/templates/start-local.example.sh` (copy it into the video folder if you change
   accounts). It starts API on :8080, web on :5173 and creates the demo seller and admin. Stop only the processes it started when done.
4. Copy `config.example.yaml` to `config.yaml` beside it; run all scripts from the repo root.

## Make one video

Video folder: `videos/NN-<role>-<action>/` with `steps.json`, `flow.py`, then `audio/`, `dry/`, `raw/` created by the scripts.

1. **Story first.** Pick the role (seller or admin), a demo account and a target that fits that account's data. 5 to 8 steps, one action each.
2. **steps.json** (copy `templates/steps.example.json`): first item `{"id":"intro","title","sub","say"}`, then
   `{"id":"s1","cap":"Buka…","cap_en":"Open …","nav":"Buka login","say":"Langkah pertama. …","highlight":{...}}`. `cap` without a step number gets
   "Langkah N: " added. Keep each `say` short (8 to 14 seconds). Optional per step: `hold_seconds` (length when there is no voice),
   `card` (only shown with `style.step_card.enabled`), and `highlight`: `true` (every element the step points at or clicks is highlighted), a selector string, or `{"target": "<css or text=… selector>", "when": "start"|"end", "hold_ms": 2200, "shape":
   "both"|"box"|"circle", "color": "#1A73E8", "dim": 0.35}`. `start` draws it before the step's clicks (the element must already
   be on the page from the previous step); `end` after them. For a highlight in the middle of a step use `h.highlight(loc)` in
   flow.py.
3. **Voice (optional).** `python scripts/tts.py <dir> --config config.yaml` (one step: add its id). No key = no audio and no
   error; skip to step 4. Delete `audio/` when you switch a video from voiced to silent (old wav files would still be used).
   With voice, check every line with `python scripts/check_voice.py <dir> --config config.yaml`; a
   transcript much longer than the line means the model read extra words (often the style prefix): regenerate that id.
4. **flow.py** (copy `templates/flow.example.py`): optional `STORAGE` (demo login written to localStorage) and `steps(h)` returning
   one function per step id. Use `h.goto / h.point / h.click(loc, settle_ms=...) / h.type / h.highlight(loc, hold_ms=...,
   shape=..., dim=...) / h.unhighlight() / h.button(name) / h.link(name) / h.text(t) / h.scroll / h.wait`; `h.page` is the
   Playwright page. Point at what the narration talks about; click only what
   the step says.
5. **Dry run.** Reset the data, then `python scripts/record.py <dir> --dry --config config.yaml` writes `dry/<id>.png` per step
   (and `dry/FAIL-<id>.png` on an error). Read the screenshots: right page, right state, nothing cut off. Fix and repeat until
   every step passes.
6. **Record.** Reset the data again, run the same command without `--dry`: `raw/*.webm` and `marks.json` (each step lasts its
   narration plus the pad).
7. **Compose.** `python scripts/compose.py <dir> <out.mp4> --config config.yaml`.
8. **Check before sending, all four, every time:**
   - frames: `ffmpeg -ss <t> -i out.mp4 -frames:v 1 -vf scale=720:-1 f.png` at 0.1 s (the title card fills the frame) and one per
     step; a contact sheet around a click (`-ss <t> -t 2 -vf fps=10,tile=6x4`) shows the pulse rings, one during a highlight
     shows box and circle, every caption reads "Langkah N: …" (plus its English line when `captions.mode` is `bilingual`) in the dark box at the bottom centre,
     and the nav bar sits above the recording with the right step on the blue chip;
   - volume: `ffmpeg -i out.mp4 -af volumedetect -vn -f null -` (with voice: mean about -22 dB, max under 0 dB; silent video:
     max about -91 dB);
   - length is about the sum of the step lengths and no step ends before its narration;
   - the flow did what the caption says (after paying, the item really opens).
9. **Hand over** the MP4, the list of steps, and what the recording found that looks wrong in the product.

## Gotchas

- `about:blank` and `page.set_content` record at a smaller scale: the title card is a `file://` page (the script does this).
- localStorage on a `file://` page throws: the init script is wrapped in try/catch.
- `page.video.path()` returns a Path: convert to `str` before writing JSON.
- Demo data changes as people test (a buyer may already own the item): pick the target from current data, then refresh the copy.
- Layouts squeeze at narrow widths: record at 1440 x 900 or wider.
- Pages fade in: `settle()` waits for network idle plus a short pause before pointing.
- Headless Playwright video is VP9 at 25 fps and sharp enough for 1440 x 900; no screen capture needed.
- A speech model that reads its style prefix aloud needs a different model or a shorter prefix; the voice check catches it.
- A `when: "start"` highlight on the first step of a page fails (the page is not open yet): use `when: "end"` or `h.highlight`.
- Highlights and the pulse are page elements: a navigation removes them, so draw them after `h.goto` / a settle.
- A circle around a wide element (a long input) is large and may leave the frame, like a marker circle drawn by hand; use
  `shape: "box"` for very wide targets.
