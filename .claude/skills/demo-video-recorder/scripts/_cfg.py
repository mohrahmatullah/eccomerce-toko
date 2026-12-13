"""Load the recorder config (JSON, or YAML when PyYAML is installed) over defaults. Used by every script here."""
import copy
import json
import os
import re
import sys

DEFAULTS = {
    "app": {"base_url": "http://localhost:3000", "local_storage": {}, "locale": "id-ID"},
    "browser": {"executable_path": None, "channel": None, "width": 1440, "height": 900, "headless": True},
    "style": {
        "title_bg": "#F4F6F8", "title_bar": "#0F7B74", "title_ink": "#1D1D1F", "title_sub": "#6E6E73",
        "title_font_stack": "'Inter','Helvetica Neue',Arial,sans-serif",
        "ring": "#1A73E8", "ring_outline": "#FFFFFF",
        "caption_font": "Inter", "caption_size": 34, "caption_sub_size": 24, "caption_box": "#1E1E1E",
        "caption_text": "#FFFFFF", "fonts_dir": "/usr/share/fonts",
        "step_card": {"enabled": False, "bg": "#1F2433", "bar": "#F59E0B", "label": "#FBBF24", "text": "#FFFFFF"},
    },
    "click": {"pulse": True, "pulse_count": 2, "pulse_ms": 650, "pulse_gap_ms": 160, "pulse_scale": 2.6, "press_ms": 140},
    "captions": {
        "enabled": True,
        "auto_number": True,                       # add the step prefix when the caption does not start with one
        "mode": "bilingual",                       # "bilingual" (cap, then cap_en smaller), "id" (cap only) or "en" (cap_en only)
        "step_prefix": "Langkah {n}: ",           # {n} = 1, 2, 3 ...
        "step_prefix_en": "Step {n}: ",
    },
    "nav": {  # mini nav bar ADDED above the video (the frame grows, nothing of the recording is covered)
        "enabled": True, "height": 64, "bg": "#111827", "title": "#FFFFFF", "step": "#9CA3AF", "active": "#FFFFFF",
        "active_bg": "#1A73E8", "size": 24, "margin": 28,
    },
    "highlight": {
        "color": "#1A73E8", "width": 4, "padding": 8, "radius": 10, "shape": "both",   # "box", "circle" or "both"
        "circle_scale": 1.25, "hold_ms": 2200, "fade_ms": 250, "dim": 0.0, "when": "start",
    },
    "timing": {"pad_seconds": 0.9, "voice_lead_seconds": 0.3, "silent_cjk_chars_per_second": 4.5,
               "silent_latin_chars_per_second": 14, "silent_min_seconds": 3.0},
    "tts": {"engine": "auto", "model": "gemini-2.5-pro-preview-tts", "voice": "Aoede", "api_key_env": "GEMINI_API_KEY",
            "env_file": None, "style_prefix": "Say in a warm, clear voice, like a friendly product demo narrator: ",
            "language": "id", "macos_voice": "Damayanti"},
    "check": {"whisper_model": "small", "max_length_ratio": 1.4},
    "output": {"crf": 18},
}


def _merge(a, b):
    out = copy.deepcopy(a)
    for k, v in (b or {}).items():
        out[k] = _merge(out[k], v) if isinstance(v, dict) and isinstance(out.get(k), dict) else v
    return out


def load(path=None):
    path = path or os.environ.get("DEMO_VIDEO_CONFIG")
    if not path:
        return copy.deepcopy(DEFAULTS)
    text = open(path, encoding="utf-8").read()
    if path.lower().endswith((".yaml", ".yml")):
        try:
            import yaml
        except ImportError:
            sys.exit("PyYAML is not installed: pip install pyyaml, or give the config as JSON")
        data = yaml.safe_load(text)
    else:
        data = json.loads(text)
    return _merge(DEFAULTS, data)


def arg_config(argv):
    """Pop `--config PATH` from argv and return (config, remaining argv)."""
    argv = list(argv)
    path = None
    if "--config" in argv:
        i = argv.index("--config")
        path = argv[i + 1]
        del argv[i:i + 2]
    return load(path), argv


def rgb_hex(h):
    return h.lstrip("#").upper()


def api_key(cfg):
    """The speech API key from the environment variable tts.api_key_env, else from tts.env_file (a KEY=value file).
    Returns None when there is none. The key is never printed."""
    name = cfg["tts"]["api_key_env"]
    if os.environ.get(name):
        return os.environ[name]
    f = cfg["tts"].get("env_file")
    if f and os.path.isfile(os.path.expanduser(f)):
        for line in open(os.path.expanduser(f), encoding="utf-8"):
            m = re.match(r"\s*(?:export\s+)?%s\s*=\s*(.*)$" % re.escape(name), line)
            if m:
                v = m.group(1).strip().strip("'\"")
                if v:
                    return v
    return None


def voice_engine(cfg):
    """'gemini', 'macos-say' or None (no voice: silent video). engine 'auto' = gemini when a key exists, else none."""
    e = cfg["tts"]["engine"]
    if e in (None, "none", "off", False):
        return None
    if e == "auto":
        return "gemini" if api_key(cfg) else None
    return e


CJK = "\u3000-\u303f\u3400-\u9fff\uf900-\ufaff\uff00-\uffef"


def has_cjk(text):
    return re.search("[%s]" % CJK, text or "") is not None


def silent_seconds(cfg, text):
    """How long a step lasts without narration: the reading time of its caption."""
    t, text = cfg["timing"], text or ""
    cjk = len(re.findall("[%s]" % CJK, text))
    return max(t["silent_min_seconds"],
               cjk / t["silent_cjk_chars_per_second"] + (len(text) - cjk) / t["silent_latin_chars_per_second"])


ZH = "零一二三四五六七八九"


def zh_num(n):
    if n < 10:
        return ZH[n]
    if n < 20:
        return "十" + (ZH[n % 10] if n % 10 else "")
    if n < 100:
        return ZH[n // 10] + "十" + (ZH[n % 10] if n % 10 else "")
    return str(n)


def caption(cfg, step, n, lang="id"):
    """Caption text of step number n (intro = 0) in "id" (steps.json cap, the main language) or "en" (cap_en, or the older cap_sub), with the
    step prefix added when captions.auto_number is on and the text does not already start with a step number."""
    cap = step.get("cap", "") if lang == "id" else (step.get("cap_en") or step.get("cap_sub") or "")
    c = cfg["captions"]
    pre_t = c.get("step_prefix") if lang == "id" else c.get("step_prefix_en")
    if cap and n and c.get("auto_number") and pre_t:
        pre = pre_t.format(n=n, n_zh=zh_num(n))
        if not (cap.startswith(pre) or re.match(r"^(Langkah \d+[:.]|第.{1,3}步[：:]|Step \d+[:.])", cap, re.I)):
            cap = pre + cap
    return cap


def caption_lines(cfg, step, n):
    """(main line, smaller second line or None) for captions.mode bilingual | id | en."""
    mode = cfg["captions"].get("mode", "bilingual")
    idn, en = caption(cfg, step, n, "id"), caption(cfg, step, n, "en")
    if mode == "en":
        return (en or idn), None
    if mode in ("id", "zh"):
        return idn, None
    return (idn or en), (en if idn and en else None)
