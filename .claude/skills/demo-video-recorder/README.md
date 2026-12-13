# demo-video-recorder

Record a demo video of the DariDanKe web dashboards (`/seller`, `/admin`) automatically: Playwright clicks through one user
story on the local dev stack, then ffmpeg adds a title card, click ring, highlights, nav bar, Indonesian captions and an
optional Gemini voice-over. Method and rules: [SKILL.md](SKILL.md). Mobile apps are out of scope (use `adb screenrecord` or Maestro).

| Path | What it is |
|---|---|
| [`SKILL.md`](SKILL.md) | the method the agent follows (start here) |
| [`config.example.yaml`](config.example.yaml) | copy to `config.yaml` beside it (git-ignored) |
| [`scripts/`](scripts/) | `record.py`, `compose.py`, `tts.py`, `check_voice.py`, `_cfg.py` |
| [`templates/`](templates/) | `start-local.example.sh` (API + web + demo accounts), `steps.example.json`, `flow.example.py`, `config.example.json` |

Quick start (from the repo root):

```bash
docker compose -f infra/docker-compose.yml up -d
bash .claude/skills/demo-video-recorder/templates/start-local.example.sh
V=videos/01-seller-login; mkdir -p $V
cp .claude/skills/demo-video-recorder/templates/steps.example.json $V/steps.json
cp .claude/skills/demo-video-recorder/templates/flow.example.py $V/flow.py
cp .claude/skills/demo-video-recorder/config.example.yaml .claude/skills/demo-video-recorder/config.yaml
S=.claude/skills/demo-video-recorder; C=$S/config.yaml
uv run --with playwright --with pyyaml python $S/scripts/record.py $V --dry --config $C
```
