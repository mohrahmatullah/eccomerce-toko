## 0. Gate 0
- [ ] 0.1 Gate 0 decisions complete in design.md
## 1. <CODE SECTION: e.g. Data model and migration>
- [ ] 1.1 TEST <what> in `<test file>`: see it fail. Then implement `<file>`: green
## 2. <CODE SECTION: e.g. API>
- [ ] 2.1 TEST ... then implement ...
## 3. After code
- [ ] 3.1 Docs, permissions, regenerated contracts
## 4. Test data
- [ ] 4.1 Fixtures/seed per scenario, owned by the scenario
## 5. E2E (Playwright)
- [ ] 5.1 `e2e/tests/<change>/*.spec.ts`: C/N/E/M scenarios from the spec, role fixtures
- [ ] 5.2 Run twice: `<E2E_ALL>` green
  - Verified <date> on <commit>: <n>/<n> PASS, twice
## 5m. Mobile (only if platform has android/ios)
- [ ] 5m.1 Add stable ids (testTag/testID/accessibilityIdentifier) to the screens in design.md › Screens
- [ ] 5m.2 `<BUILD_ANDROID_DEBUG>` succeeds; `<BUILD_IOS_SIM>` succeeds (macOS/CI, else NEEDS-HUMAN)
- [ ] 5m.3 `<MOBILE_E2E_DIR>`: C/N/E/M flows/specs from the spec, one file per scenario id, clean state per scenario
- [ ] 5m.4 Run twice on emulator/simulator: `<MOBILE_E2E_ALL>` green
  - Verified <date> on <commit>: <n>/<n> PASS, twice, <android|ios>
## 6. Local gate
- [ ] 6.1 Full backend + frontend suites, lint, type-check, migration check, contracts check
## 7. Deploy
- [ ] 7.1 At the owner's go
- [ ] 7.2 Mobile: `<BUILD_ANDROID_RELEASE>` / `<BUILD_IOS_RELEASE>` with CI-held signing; upload to Play internal track / TestFlight
## 8. Definition of Done
- [ ] 8.1 openspec/definition-of-done.md passes with evidence
