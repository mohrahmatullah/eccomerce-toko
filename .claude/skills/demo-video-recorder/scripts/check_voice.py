"""Transcribe every audio/<id>.wav with local faster-whisper and print it next to the intended line, so a line that read
extra words (a style note) or skipped words is caught. Homophones and names are the transcriber's, not the voice's.
Usage: python check_voice.py <video dir> [--config config.yaml]
Needs `faster-whisper` (for example: uv run --with faster-whisper --with 'av<16' python check_voice.py <dir>)."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _cfg  # noqa: E402
from faster_whisper import WhisperModel  # noqa: E402

cfg, argv = _cfg.arg_config(sys.argv[1:])
V = argv[0]
m = WhisperModel(cfg["check"]["whisper_model"], device="cpu", compute_type="int8")
for s in json.load(open(os.path.join(V, "steps.json"), encoding="utf-8")):
    wav = os.path.join(V, "audio", s["id"] + ".wav")
    if not os.path.isfile(wav):
        print("%-6s no audio (silent step)" % s["id"])
        continue
    segs, info = m.transcribe(wav, language=cfg["tts"]["language"])
    heard = "".join(x.text for x in segs)
    flag = "  <-- LONGER THAN THE LINE" if len(heard) > len(s["say"]) * cfg["check"]["max_length_ratio"] else ""
    print("%-6s %5.1fs  want: %s\n%15sheard: %s%s" % (s["id"], info.duration, s["say"], "", heard, flag))
