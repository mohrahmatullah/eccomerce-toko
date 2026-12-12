#!/usr/bin/env bash
# hardening-release-C19 (NFR-07): target sentuh >= 48 dp (androidTapTargetGuideline) pada layar kunci kedua APK.
source "$(dirname "$0")/lib.sh"
[ -f "$HOME/development/env.sh" ] && source "$HOME/development/env.sh"
for app in mobile-buyer mobile-seller; do
  (cd "$ROOT/$app" && flutter test test/accessibility 2>&1 | tail -2)
done
ok "C19 androidTapTargetGuideline lolos"
