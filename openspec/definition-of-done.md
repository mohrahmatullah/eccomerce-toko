# Definition of Done

Verdicts: PASS / FAIL / NEEDS-HUMAN / N/A (N/A needs a reason). Every FAIL carries a cause tag
(code, spec, test, data, environment). Evidence ladder: live run > code > spec > earlier report.
No evidence = not checked = not done. A right API state with a wrong screen is a FAIL.

## Gate 0 (before code)
- [ ] Actors, role matrix, refusals (status, code, message), data model, API table, events decided in design.md
- [ ] Test data per scenario step listed; names, ids and codes checked for clashes
- [ ] Pages block and browser journey written; no open question left

## Chapter A: machine-checkable
- [ ] A1 Spec valid (`openspec validate --strict` or manual header check); every requirement has WHEN/THEN
- [ ] A2 Every requirement maps to a test; tests were written first and seen failing
- [ ] A3 Unit + service/database tests green on a fresh database
- [ ] A4 Contracts (API/event schemas) regenerated and current
- [ ] A5 Playwright: C/N/E/M scenarios per the proposal, green twice, traces on failure, no sleeps
- [ ] A6 Each role reaches its actions on a named page; forbidden pages and controls refused on screen and by the API
- [ ] A5m Mobile (if platform has android/ios): debug build succeeds per platform; Maestro flows C/N/E/M green twice on emulator/simulator, located by stable ids, clean state per scenario, failure screenshots kept; iOS cell is PASS only if run on macOS/CI, else NEEDS-HUMAN
- [ ] A6m Mobile specifics covered when in the FRD: permissions, offline/reconnect, deep link/push, background-foreground, small/large screen
- [ ] A7a Styling follows the profile: tokens only, one approach, states and contrast checked, Playwright locators free of CSS classes; visual baselines current (if a design reference exists)
- [ ] A7 Lint, type-check, migration-head check clean; no new skip/xfail/ignore/weakened assertion
- [ ] A8 Docs updated (module doc, permissions, contracts)

## Chapter B: human-only
- [ ] B1 Legal/business rulings signed by the owner
- [ ] B2 Screens read as the real role (clarity, wording)
- [ ] B3 Review and merge; deploy at the owner's go
- [ ] B4 Mobile: screens read on a real device as the real role; release build signed with CI-held keys; Play Console / TestFlight submission at the owner's go

## Appendix: cause tags
code-bug · spec-gap · test-bug · data-fixture · environment · flaky (flaky is never accepted: fix or quarantine with a ticket)
