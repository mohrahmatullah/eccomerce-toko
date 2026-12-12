# Design System Master File

> **LOGIC:** When building a specific page, first check `design-system/pages/[page-name].md`.
> If that file exists, its rules **override** this Master file.
> If not, strictly follow the rules below.

---

**Project:** DariDanKe
**Generated:** 2026-12-02 19:16:57
**Category:** Hyperlocal Services
**Token files:** `tokens.json` (W3C Design Tokens Community Group JSON).
**CSS variables:** `tokens.css` (`:root` custom properties).
Token files are master-level only; `--page` overrides do not emit tokens.

---

## Project overrides (revisi 2026-12-02, versi "bersih")
Source of truth: `tokens.json` (primitive / semantic / component; `tokens.css` is generated: `node .claude/skills/design-system/scripts/generate-tokens.cjs --config design-system/daridanke/tokens.json -o design-system/daridanke/tokens.css`), `logo/` (see `logo/README.md`) and `mockups.html` (screens, table component). They win over the generated tables below.
- Direction (ui-ux-pro-max): Minimalism & Swiss for structure, Soft UI Evolution for depth. Warm-white surfaces, one green, orange only for the single main action per screen.
- Depth: app cards use soft elevation (`--shadow-md`) and no border; admin uses 1 px hairlines and `--shadow-sm`. Never both on one element.
- Colour: primary `#047857` (white text 5.5:1); CTA `#C2410C` (white text 5.2:1); background `#F6F9F7`; surface `#FFFFFF`; text `#0F1F18`; secondary text `#55655D`; border `#E0E7E3`; info/focus `#0369A1`.
- Type: Inter only. Scale 12 / 14 / 16 / 22 / 28; weights 400, 500, 600, 700 (no 800). Tabular numerals for money, counts and times.
- Spacing 4/8 rhythm: content gutter 16, card padding 14-16, gap between cards 12, between sections 24. Radius: card 12, button 12, chip pill.
- Status: dot + text (never colour only). Filled badges only for critical states.
- Admin: dark-green sidebar (`--sidebar-bg` = green-900, text `#CFE9DC`, active item = green-700 with white text, group labels `#8FC9AE`, user block at the bottom), top bar with breadcrumb, search, bell and avatar, content on `--color-surface-admin`. Table: header 40 px, row 52 px (compact 40 px), money right-aligned, sticky header, hairline between rows, secondary actions as text buttons, "sisa waktu" bar 4 px.
- Touch targets 44 px minimum; SVG line icons, one stroke width (1.75); no emoji; light and dark both defined for web chrome, mobile mockups are light-first (dark theme: derive from tokens when implemented) [DERIVED].
- Mobile shell (mobile-ui-polish, 2026-12-12): bottom `NavigationBar` (penjual 5 tab, pembeli 4 tab, label selalu tampil), konten dibatasi lebar 640 (`DdkViewport`), komponen bersama `lib/core/widgets/ddk_layout.dart` (`DdkStatCard`, `DdkActionTile`, `DdkStatusPill`, `DdkOrderTile`, `DdkEmptyState`), tema lengkap di `app_theme.dart` (`themeFor`). Satu aksi oranye per layar.
- Layar auth (mobile-auth-ui-polish, 2026-12-12): `AuthShell` (merek di atas, judul, satu kartu form, tautan sekunder di luar kartu, lebar maks 640, dapat digulir), kolom berlabel dengan galat per kolom dan tombol lihat password, spanduk galat berikon, lencana "Langkah n dari m", logo `DdkLogoMark` (CustomPaint). Satu aksi oranye per layar.
- Screens: `mockups.html` (buyer 0-5, seller 1-5, admin 1-3, autentikasi A1-A5 / B1-B2 / W1-W3). Published: https://claude.ai/artifact/9ULbJ7mPi89AEaMN5MD8J3

---

## Component Specs

### Buttons

```css
/* Primary Button */
.btn-primary {
  background: #EA580C;
  color: #000000;
  padding: 12px 24px;
  border-radius: 8px;
  font-weight: 600;
  transition: all 200ms ease;
  cursor: pointer;
}

.btn-primary:hover {
  opacity: 0.9;
  transform: translateY(-1px);
}

/* Secondary Button */
.btn-secondary {
  background: transparent;
  color: #064E3B;
  border: 2px solid #059669;
  padding: 12px 24px;
  border-radius: 8px;
  font-weight: 600;
  transition: all 200ms ease;
  cursor: pointer;
}
```

### Cards

```css
.card {
  background: #ECFDF5;
  border-radius: 12px;
  padding: 24px;
  box-shadow: var(--shadow-md);
  transition: all 200ms ease;
  cursor: pointer;
}

.card:hover {
  box-shadow: var(--shadow-lg);
  transform: translateY(-2px);
}
```

### Inputs

```css
.input {
  padding: 12px 16px;
  border: 1px solid #E2E8F0;
  border-radius: 8px;
  font-size: 16px;
  transition: border-color 200ms ease;
}

.input:focus {
  border-color: #059669;
  outline: none;
  box-shadow: 0 0 0 3px #05966920;
}
```

### Modals

```css
.modal-overlay {
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(4px);
}

.modal {
  background: white;
  border-radius: 16px;
  padding: 32px;
  box-shadow: var(--shadow-xl);
  max-width: 500px;
  width: 90%;
}
```

---

## Style Guidelines

**Style:** Minimalism & Swiss Style

**Keywords:** Clean, simple, spacious, functional, white space, high contrast, geometric, sans-serif, grid-based, essential

**Best For:** Enterprise apps, dashboards, documentation sites, SaaS platforms, professional tools

**Key Effects:** Subtle hover (200-250ms), smooth transitions, sharp shadows if any, clear type hierarchy, fast loading

### Page Pattern

**Pattern Name:** Funnel (3-Step Conversion)

- **Conversion Strategy:** Progressive disclosure. Show only essential info per step. Use progress indicators. Multiple CTAs.
- **CTA Placement:** Each step: mini-CTA. Final: main CTA
- **Section Order:** Hero > Step 1 (problem) > Step 2 (solution) > Step 3 (action) > CTA progression

---

## Anti-Patterns (Do NOT Use)

- ❌ No map
- ❌ Hidden reviews

### Additional Forbidden Patterns

- ❌ **Emojis as icons** — Use SVG icons (Heroicons, Lucide, Simple Icons)
- ❌ **Missing cursor:pointer** — All clickable elements must have cursor:pointer
- ❌ **Layout-shifting hovers** — Avoid scale transforms that shift layout
- ❌ **Low contrast text** — Maintain 4.5:1 minimum contrast ratio
- ❌ **Instant state changes** — Always use transitions (150-300ms)
- ❌ **Invisible focus states** — Focus states must be visible for a11y

---

## Pre-Delivery Checklist

Before delivering any UI code, verify:

- [ ] No emojis used as icons (use SVG instead)
- [ ] All icons from consistent icon set (Heroicons/Lucide)
- [ ] `cursor-pointer` on all clickable elements
- [ ] Hover states with smooth transitions (150-300ms)
- [ ] Light mode: text contrast 4.5:1 minimum
- [ ] Focus states visible for keyboard navigation
- [ ] `prefers-reduced-motion` respected
- [ ] Responsive: 375px, 768px, 1024px, 1440px
- [ ] No content hidden behind fixed navbars
- [ ] No horizontal scroll on mobile
