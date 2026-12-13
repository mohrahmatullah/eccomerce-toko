"""Mux narration and burn captions. Usage: compose.py <video dir> <out.mp4> [--config config.yaml]
Top: a mini nav bar ADDED above the recording (config nav; the frame grows by nav.height, nothing is covered): the video
title on the left, the steps on the right with the current one on a filled chip (steps.json "nav" names a step).
Captions: one dark box at the bottom centre per step, bilingual by default (captions.mode "bilingual": cap, then cap_en
smaller; "id" or "en" for one language), "Langkah N: " / "Step N: " added when missing. Narration: audio/<id>.wav where it exists; with no
audio at all the MP4 gets a silent track (a silent video with captions is a normal result, not an error).
Needs ffmpeg built with libass (the `subtitles` filter) and libx264."""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _cfg  # noqa: E402

cfg, argv = _cfg.arg_config(sys.argv[1:])
if len(argv) < 2 or argv[0] in ("-h", "--help"):
    sys.exit(__doc__.strip())
V, OUT = argv[0], argv[1]
S, TM = cfg["style"], cfg["timing"]
W, H = cfg["browser"]["width"], cfg["browser"]["height"]
m = json.load(open(os.path.join(V, "marks.json")))
STEP_LIST = json.load(open(os.path.join(V, "steps.json"), encoding="utf-8"))
steps = {s["id"]: s for s in STEP_LIST}
num = {s["id"]: i for i, s in enumerate(STEP_LIST)}  # intro = 0, then 1, 2, 3 ...
C = cfg["captions"]


def ts(t):
    h = int(t // 3600)
    t -= h * 3600
    mi = int(t // 60)
    return "%d:%02d:%05.2f" % (h, mi, t - mi * 60)


def ass_colour(hexcol, alpha="00"):
    h = _cfg.rgb_hex(hexcol)
    return "&H%s%s%s%s" % (alpha, h[4:6], h[2:4], h[0:2])  # ASS is BBGGRR


def esc(t):
    return t.replace("\\", "\uFF3C").replace("{", "(").replace("}", ")").replace("\n", "\\N")


def em(t):
    return sum(1.0 if _cfg.has_cjk(ch) else 0.56 for ch in t)


NAV = cfg["nav"]
NB = int(NAV["height"]) // 2 * 2 if NAV.get("enabled") else 0  # bar height (even, for H.264)
FH = H + NB                                                      # final frame height
INTRO = STEP_LIST[0] if STEP_LIST and STEP_LIST[0]["id"] == "intro" else {}
CAP_M = int(W * 0.11)
style = "Style: %s,%s,%d,%s,%s,%s,%s,%d,0,0,0,100,100,%d,0,%d,%d,0,%d,%d,%d,%d,1"
ass = ["[Script Info]", "ScriptType: v4.00+", "PlayResX: %d" % W, "PlayResY: %d" % FH, "WrapStyle: 0", "", "[V4+ Styles]",
       "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, "
       "StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
       style % ("Cap", S["caption_font"], S["caption_size"], ass_colour(S["caption_text"]), ass_colour(S["caption_text"]),
                ass_colour(S["caption_box"], "1E"), ass_colour(S["caption_box"], "1E"), 1, 1, 3, 14, 2, CAP_M, CAP_M, 56),
       style % ("NavT", S["caption_font"], NAV["size"], ass_colour(NAV["title"]), ass_colour(NAV["title"]),
                ass_colour(NAV["bg"]), ass_colour(NAV["bg"]), 1, 0, 1, 0, 4, NAV["margin"], 0, 0),
       style % ("NavS", S["caption_font"], int(NAV["size"] * 0.8), ass_colour(NAV["step"]), ass_colour(NAV["step"]),
                ass_colour(NAV["active_bg"]), ass_colour(NAV["active_bg"]), 0, 0, 1, 0, 6, 0, NAV["margin"], 0),
       "", "[Events]", "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text"]

for mk in m["marks"]:
    if mk["id"] == "intro" or not C.get("enabled", True):
        continue  # no caption on the title card
    main, sub = _cfg.caption_lines(cfg, steps[mk["id"]], num[mk["id"]])
    text = esc(main) + ("\\N{\\fs%d}%s" % (S["caption_sub_size"], esc(sub)) if sub else "")
    ass.append("Dialogue: 0,%s,%s,Cap,,0,0,0,,%s" % (ts(mk["start"]), ts(mk["end"]), text))

if NB:
    # Mini nav: video title on the left, the step list on the right with the current step on a filled chip.
    # Both sit in the added bar (vertical centre NB/2), so nothing of the recording is covered.
    yc = NB // 2
    marks = [mk for mk in m["marks"] if mk["id"] != "intro"]
    names = [("%d " % (i + 1) + steps[mk["id"]]["nav"]) if steps[mk["id"]].get("nav") else (NAV.get("label_id", "Langkah {n}") if C.get("mode") != "en"
             else NAV.get("label_en", "Step {n}")).format(n=i + 1, n_zh=_cfg.zh_num(i + 1)) for i, mk in enumerate(marks)]
    title = INTRO.get("title", "")
    step_sz = int(NAV["size"] * 0.8)
    room = W - 2 * NAV["margin"] - em(title) * NAV["size"] - 48
    compact = sum(em(n) * step_sz + 40 for n in names) > room  # too many steps for the bar: show "2 / 7" instead
    end = ts(m["marks"][-1]["end"] + 2)
    if title:
        ass.append("Dialogue: 0,%s,%s,NavT,,0,0,0,,{\\an4\\pos(%d,%d)}%s" % (ts(0), end, NAV["margin"], yc, esc(title)))
    act = "{\\c%s\\3c%s\\bord6\\b1}" % (ass_colour(NAV["active"]), ass_colour(NAV["active_bg"]))
    rest = "{\\c%s\\bord0\\b0}" % ass_colour(NAV["step"])
    for i, mk in enumerate(marks):
        if compact:
            row = act + " %s " % esc(names[i]) + rest + "  %d / %d" % (i + 1, len(names))
        else:
            row = "   ".join((act + " %s " + rest) % esc(nm) if j == i else rest + esc(nm) for j, nm in enumerate(names))
        ass.append("Dialogue: 1,%s,%s,NavS,,0,0,0,,{\\an6\\pos(%d,%d)}%s" % (
            ts(mk["start"]), ts(mk["end"] if i < len(marks) - 1 else m["marks"][-1]["end"] + 2), W - NAV["margin"], yc, row))
open(os.path.join(V, "captions.ass"), "w", encoding="utf-8").write("\n".join(ass) + "\n")
inputs, filt, labels = ["-i", m["video"]], [], []
for mk in m["marks"]:
    wav = os.path.join(V, "audio", mk["id"] + ".wav")
    if not os.path.isfile(wav):
        continue
    inputs += ["-i", wav]
    i = len(labels) + 1
    d = int((mk["start"] + TM["voice_lead_seconds"]) * 1000)
    filt.append("[%d:a]aresample=48000,adelay=%d|%d[a%d]" % (i, d, d, i))
    labels.append("[a%d]" % i)
if labels:
    filt.append("".join(labels) + "amix=inputs=%d:normalize=0,apad[aout]" % len(labels))
else:  # silent video: a silent track keeps players and editors happy
    inputs += ["-f", "lavfi", "-i", "anullsrc=channel_layout=stereo:sample_rate=48000"]
    filt.append("[1:a]anull[aout]")
    print("no narration found: silent video with captions")
ass_path = os.path.join(V, "captions.ass").replace(":", r"\:")
fonts = ":fontsdir=%s" % S["fonts_dir"] if S.get("fonts_dir") and os.path.isdir(S["fonts_dir"]) else ""
pad = "pad=%d:%d:0:%d:color=0x%s," % (W, FH, NB, _cfg.rgb_hex(NAV["bg"])) if NB else ""
filt.append("[0:v]%ssubtitles='%s'%s,format=yuv420p[vout]" % (pad, ass_path, fonts))
cmd = ["ffmpeg", "-v", "error", "-y", *inputs, "-filter_complex", ";".join(filt), "-map", "[vout]", "-map", "[aout]",
       "-c:v", "libx264", "-preset", "slow", "-crf", str(cfg["output"]["crf"]), "-c:a", "aac", "-b:a", "160k", "-shortest",
       "-movflags", "+faststart", OUT]
subprocess.run(cmd, check=True)
print("wrote", OUT)
