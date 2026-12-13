"""Narration for each step. Usage: tts.py <video dir> [step id ...] [--config config.yaml]

Reads steps.json "say" lines and writes audio/<id>.wav. Engines (config tts.engine):
  auto        (default) gemini when the key is found (env var tts.api_key_env, else the KEY=value file tts.env_file);
              with no key it writes nothing and exits 0: record.py and compose.py then make a silent video with captions.
  none        never any voice (silent video).
  gemini      Gemini speech API. The API key is read from the environment variable named in tts.api_key_env (never printed).
              The style prefix (tts.style_prefix) steers accent and tone; run check_voice.py to make sure the model did not
              read the prefix aloud. Model, voice and language are config values.
  macos-say   the macOS `say` command with tts.macos_voice, converted to wav with ffmpeg. No key, no network.
Only the text of the steps is sent to the speech service; never put secrets or personal data in `say` lines.
"""
import base64
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
import wave

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _cfg  # noqa: E402

cfg, argv = _cfg.arg_config(sys.argv[1:])
if len(argv) < 1 or argv[0] in ("-h", "--help"):
    sys.exit(__doc__.strip())
V, only = argv[0], argv[1:]
T = cfg["tts"]
ENGINE = _cfg.voice_engine(cfg)
if ENGINE is None:
    print("no voice: engine %r and no %s found; the video will be silent with captions" % (T["engine"], T["api_key_env"]))
    sys.exit(0)
os.makedirs(os.path.join(V, "audio"), exist_ok=True)


def gemini(text, out):
    key = _cfg.api_key(cfg)
    if not key:
        sys.exit("set the environment variable %s (or tts.env_file) to the speech API key" % T["api_key_env"])
    body = json.dumps({"contents": [{"parts": [{"text": T["style_prefix"] + text}]}],
                       "generationConfig": {"responseModalities": ["AUDIO"], "speechConfig": {"voiceConfig": {
                           "prebuiltVoiceConfig": {"voiceName": T["voice"]}}}}}).encode()
    d, err = None, ""
    for _ in range(3):
        try:
            req = urllib.request.Request("https://generativelanguage.googleapis.com/v1beta/models/%s:generateContent" % T["model"],
                                         body, {"x-goog-api-key": key, "Content-Type": "application/json"})
            d = json.load(urllib.request.urlopen(req, timeout=180))
            break
        except urllib.error.HTTPError as e:
            err = "%s %s" % (e.code, e.read()[:200])
            time.sleep(5)
    if d is None:
        return err
    part = d["candidates"][0]["content"]["parts"][0]["inlineData"]
    raw = base64.b64decode(part["data"])
    if raw[:4] == b"RIFF":
        open(out, "wb").write(raw)
    else:
        mt = part.get("mimeType", "")
        rate = int(mt.split("rate=")[-1].split(";")[0]) if "rate=" in mt else 24000
        with wave.open(out, "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(raw)


def macos_say(text, out):
    aiff = out + ".aiff"
    subprocess.run(["say", "-v", T["macos_voice"], "-o", aiff, text], check=True)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", aiff, "-ar", "24000", "-ac", "1", out], check=True)
    os.remove(aiff)


engine = {"gemini": gemini, "macos-say": macos_say}[ENGINE]
for s in json.load(open(os.path.join(V, "steps.json"), encoding="utf-8")):
    if only and s["id"] not in only:
        continue
    out = os.path.join(V, "audio", s["id"] + ".wav")
    err = engine(s["say"], out)
    if err:
        print("FAIL", s["id"], err)
        continue
    with wave.open(out) as w:
        print(s["id"], round(w.getnframes() / w.getframerate(), 1), "s")
