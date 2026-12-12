# CLAUDE.md

Guidance for Claude Code in this repository. Scope source of truth: `FRD.md` (v1.0, 2026-12-02). Do not invent requirements; gaps go to `openspec/frd-review.md`.

## Stack Profile
- Project: DariDanKe: hyperlocal marketplace, radius-based discovery, seller delivers, COD payment only (platform holds no money).
- Backend: Rust / Axum + SQLx + Tokio (cargo workspace in `backend/`); tests: `cargo test` + `sqlx::test`
- Frontend: SvelteKit / TypeScript (`web/`: `/seller` PWA, `/admin`); unit tests: vitest
- Styling: Tailwind CSS; design tokens in `web/tailwind.config.ts` (PROPOSED), derived from `design-system/daridanke/tokens.json` (three-layer; regenerate `tokens.css`, never hand-edit). Logo files: `design-system/daridanke/logo/`. Flutter apps: `ThemeData` in `lib/core/theme/`
- Database: PostgreSQL 16 + PostGIS 3 via SQLx; migrations: `sqlx migrate` (`backend/migrations/`). Redis 7 (cache, rate limit, pub/sub only), S3-compatible storage (RustFS in dev; MinIO image can no longer be pulled, checked 2026-12-03; prod is free: R2/S3)
- Package manager / runner: cargo, npm (`web/`), flutter pub
- Platform(s): web + android (iOS is out of scope v1, FRD §7.8)
- Mobile app: Flutter ×2, app ids `com.daridanke.buyer` (`mobile-buyer/`) and `com.daridanke.seller` (`mobile-seller/`), minSdk 26, separate keystores
- E2E: **Playwright** for web/API (fixed); **Maestro** for the two Flutter apps
- Spec language: Indonesian prose; keywords SHALL/WHEN/THEN, error codes and ids stay English [ASSUMPTION]

## Commands
Backend commands were verified 2026-12-03 (`backend/Cargo.toml` exists; `backend/scripts/check.sh` runs lint + tests twice). Web commands verified 2026-12-05 (`web/` scaffolded: SvelteKit 3, Svelte 5, Tailwind 3, vitest, adapter-node; Svelte config lives inside the `sveltekit()` plugin in `vite.config.ts`, there is no `svelte.config.js`). Mobile commands verified 2026-12-05 except release AABs (need CI keystores).
```bash
docker compose -f infra/docker-compose.yml up -d        # postgres+postgis (host port 5433), redis, rustfs S3 (9000/9001)
cargo fetch --manifest-path backend/Cargo.toml
(cd web && npm ci)
cargo run -p api -- --mode all                          # dev API+worker
(cd web && npm run dev)
cargo fmt --check && cargo clippy --all-targets -- -D warnings   # backend lint
(cd web && npm run lint && npm run check)               # web lint + svelte-check
cargo test --workspace                                  # backend, everything
cargo test -p <crate> <test_name>                       # backend, one test
(cd web && npm run test)                                # vitest
sqlx migrate run --source backend/migrations            # apply migrations
sqlx migrate add <name> --source backend/migrations     # new migration; forward-only, so no `-r` (no down files)
cargo sqlx prepare --check --workspace                  # query metadata matches migrations
cargo run -p api -- openapi > openapi/openapi.json      # regenerate contract
git diff --exit-code openapi/openapi.json               # contract check after regenerate
cargo build --release -p api
(cd web && npm run build)
npm i -D @playwright/test && npx playwright install --with-deps chromium   # once per machine
npx playwright test                                     # all web/API E2E
npx playwright test e2e/tests/<change>/<id>.spec.ts --headed   # one scenario
```

## Mobile app (android, Flutter, Maestro)
- Flavors: `dev` (throwaway backend, Play Integrity stub), `staging`, `prod`; API base URL via `--dart-define=API_BASE_URL=...`, never hardcoded
- Signing: debug keystore local; `buyer.jks` / `seller.jks` come from CI secrets, never committed
- Mobile E2E: **Maestro** (`.maestro/`); Playwright is never used to drive a native app. Scaffold smoke flows: `maestro test --include-tags=scaffold .maestro/` (verified 2026-12-05, 2x)
- Flutter 3.50 template uses `package:material_ui/material_ui.dart` (not `flutter/material.dart`); find Semantics ids in widget tests with `find.bySemanticsIdentifier`. `applicationId` is the same in every flavor (no suffix); only `dev` allows cleartext HTTP (`src/dev/AndroidManifest.xml`). Release builds need `android/key.properties` from CI and fail without it (no debug-key fallback)
- Dart API models: `source ~/development/env.sh && python3 openapi/gen_dart_api.py mobile-buyer mobile-seller` after any `openapi.json` change (`--check` verifies; never hand-edit `lib/core/api/api_models.dart`; add schema names to `MODELS` in the script). The OpenAPI Generator jar is not used (needs a download)
- Dart design tokens: `python3 design-system/daridanke/scripts/gen_dart_tokens.py mobile-buyer mobile-seller` (from `tokens.css`; never hand-edit `app_tokens.dart`). Inter is bundled in `assets/fonts/` (400/500/600/700, SIL OFL licence next to the files; source: npm `@expo-google-fonts/inter`)
```bash
(cd mobile-buyer && flutter pub get) && (cd mobile-seller && flutter pub get)
(cd mobile-buyer && flutter build apk --debug --flavor dev --dart-define=API_BASE_URL=http://10.0.2.2:8080/api/v1)   # APK 1; the app needs API_BASE_URL at runtime (10.0.2.2 = host from the emulator) -> build/app/outputs/flutter-apk/app-dev-debug.apk (first build ~12 min: Gradle downloads)
(cd mobile-seller && flutter build apk --debug --flavor dev --dart-define=API_BASE_URL=http://10.0.2.2:8080/api/v1)   # APK 2 (tanpa define app berhenti di spinner; `flutter build` tidak punya `--no-daemon`: pakai `GRADLE_OPTS="-Xmx1g -Dorg.gradle.daemon=false"`)
(cd mobile-buyer && flutter build appbundle --release --flavor prod)                     # TODO(verify) release AAB, CI keys
(cd mobile-seller && flutter build appbundle --release --flavor prod)                    # TODO(verify)
emulator -avd daridanke_api35 -no-snapshot               # AVD verified 2026-12-05
adb install -r <apk>
(cd mobile-buyer && flutter analyze && flutter test) && (cd mobile-seller && flutter analyze && flutter test)
maestro test .maestro/                                  # all flows
maestro test .maestro/flows/<change>/<id>.yaml          # one flow
maestro test --include-tags=<change> .maestro/          # one change (auth flows need the E2E backend: `bash e2e/support/start-api.sh &` first, :8080; flows seed their own accounts via `.maestro/scripts/seed-account.js`; APKs built with API_BASE_URL=http://10.0.2.2:8080/api/v1)
```
- Maestro subflows need a config header (`appId:` + `---`) too. Per-IP OTP limit is 10/h and the emulator shares one IP: restart the E2E backend (resets Redis) if flows hit `RATE_LIMITED`
- Locate by stable id (`Semantics(identifier:)`), text only to check wording; never coordinates or index. Clean state per flow (`launchApp: clearState: true`), no fixed sleeps.
- Tooling on this host (installed 2026-12-05, user-level, no sudo): Flutter 3.50.2 stable (`~/development/flutter`), Android SDK 35/36 + build-tools 28.0.3/35.0.0 (`~/Android/Sdk`), Maestro 2.13.0 (`~/.maestro-install/maestro`). Run `source ~/development/env.sh` first. AVD `daridanke_api35` (Pixel 6, API 35 google_apis x86_64, KVM works): `emulator -avd daridanke_api35 -no-snapshot -no-audio -gpu swiftshader_indirect -no-window &` (drop `-no-window` for a GUI). `flutter doctor`: Linux desktop toolchain is intentionally missing (out of scope).

## Testing: what to run when
| When | Run |
|---|---|
| After each task | only the test files the task wrote or touched |
| End of a tasks section | suites of the changed crates/packages + lint on changed files |
| Before merge request | full backend + web suites + Playwright twice; mobile: debug build + Maestro flows twice on an emulator |

## Architecture (PROPOSED, from FRD §8; monorepo)
- `backend/crates/`: `domain` (pure logic: `OrderStateMachine` T1–T21, pricing, geo, fee, strikes, pin; no I/O), `db` (SQLx repositories), `services` (transactional use cases), `integrations` (WhatsApp, FCM, Play Integrity, S3), `cache` (Redis keys registry), `worker` (jobs, outbox), `dto` (serde + utoipa), `api` (Axum routes, extractors, middleware), `cli`.
- `web/`: SvelteKit; route groups `(seller)/seller` and `(admin)/admin`; API client generated from OpenAPI.
- `mobile-buyer/`, `mobile-seller/`: Flutter, Riverpod, per feature `data / domain / presentation`.
- Ownership: every object query filters by `buyer_id` / `store_id` of the caller (IDOR rule); other people's objects return 404.
- Config from environment (`.env.example`); errors via `AppError` → envelope with stable code (FRD §6.1); auth via extractors `AuthBuyer` / `AuthSeller` / `AuthAdmin(perm)`.
- PostgreSQL is the source of truth; Redis loss degrades to DB (critical limits fail closed).

## Rules that are easy to break
- Money is `BIGINT` Rupiah, never float; JSON integers (why: rounding bugs).
- Order status changes only through `OrderStateMachine` and the DB trigger; each writes `order_status_history` in the same transaction (why: audit + race safety).
- Handover PIN never goes to WhatsApp, the seller, or logs; seller gets only a verify endpoint (why: COD fraud protection, FRD §3.5).
- Buyer phone and address stay hidden from the seller until `ACCEPTED` (why: privacy and safety, SEC-25/27).
- WhatsApp messages never carry PIN, token or buyer phone; business actions only via authenticated app (why: SYS-02).
- Token audience (`aud`/`role`/`app_pkg`) is checked on every route; `X-App-Id` is defence in depth only (why: header can be forged).
- Checkout and discovery never trust client price or cached discovery results; recompute server-side (why: FRD §1.5, BUY-CART-01).
- Migrations are forward-only; every schema change has a migration and a test on a fresh database. `admin_audit_logs`, `order_status_history`, `system_settings_history` are append-only.
- Every endpoint/page checks authorization; a refused action is refused on screen and in the API, with a stable error code and message, and changes nothing.
- Every limit and threshold comes from `system_settings` (FRD §4.0), not a literal in code. A new number not in the FRD is marked `[DERIVED]` and added to settings.
- Secrets, keystores and provisioning files are never committed; configuration comes from the environment.
- UI work: read `design-system/daridanke/MASTER.md` and the matching screen in `design-system/daridanke/mockups.html` first; run the `ui-ux-pro-max` skill for any new screen not in the mockups and add it to the mockups. Orange only for the single main action; app cards use soft shadow without borders, admin uses hairlines and a dark-green sidebar; status = dot + text; Inter only (weights 400-700).
- Styling: use only tokens in `web/tailwind.config.ts` (no raw hex or magic sizes); Tailwind utilities only, no inline `style` except dynamic values; extract shared pieces into components; every control has hover/focus-visible/disabled/error states; WCAG AA contrast.
- E2E locators: role, label, text or `data-testid`, never CSS classes. Mobile: stable ids only.
- A change to routes/DTOs regenerates `openapi/openapi.json` and the clients.
- No Cypress/Selenium. One mobile E2E tool (Maestro).

## How work is done
- Spec-driven: `openspec/` holds the rules; one change per feature `<area>-<feature>` (16 planned, see `openspec/frd-traceability.md`).
- Lifecycle: propose → Gate 0 decisions in `design.md` → apply (test first, see it fail, then code) → verify → archive (`openspec validate --strict`, `openspec archive`).
- Every spec requirement has a WHEN/THEN scenario; every user-facing scenario has an E2E test (Playwright web/API, Maestro mobile). Scenario ids `<change>-<C|N|E|M><nn>`.
- Branches: `feature/<change>` → `develop` → `main` (every feature PR targets `develop`; CI runs only on the `develop` → `main` PR, on push to `main`, and nightly). Commits: Conventional Commits. Tasks ≤ 2 h; PRs small.
- Done means `openspec/definition-of-done.md` passes with evidence ("no evidence = not done").
- Open FRD questions and decisions: `openspec/frd-review.md`.
