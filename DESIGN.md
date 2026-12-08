# Recurrency — Current Design System

> **Baseline:** `main` at v0.55.16, plus the theme catalogue on
> `redesign/ui-v2`.
> This document describes the interface that ships on this branch. It is not a
> redesign proposal and it does not describe the Aurora exploration. Any v2
> branch starts by preserving the behaviour documented here.
>
> **Living document.** Every design detail the product owner asks for — order,
> size, spacing, colour, token, state, motion, behaviour, wording, mobile vs
> desktop — is recorded here *while* it is implemented, together with the
> decisions that were tried and dropped. If the code and this document
> disagree, the document wins until the owner changes it here.

Recurrency is a self-hosted subscription, expense and debt tracker. The product
is built around one question: **what do I need to transfer this month, and what
is still pending from today?**

The interface is a monthly ledger, not a generic dashboard. It should feel calm,
factual and fast to scan: money first, explanation second, decoration last.

Reference captures (current UI):

| Dashboard | Money |
| --- | --- |
| ![Dashboard](assets/dashboard.png) | ![Money](assets/money.png) |

| Calendar | Reports |
| --- | --- |
| ![Calendar](assets/calendar.png) | ![Reports](assets/reports.png) |

| Categories view | Payment hover → account |
| --- | --- |
| ![Categories](design/dashboard-categories.png) | ![Hover](design/dashboard-hover.png) |

---

## 1. Principles

1. **Ledger before dashboard.** Show real charges and real pending amounts, not
   averages or invented forecasts.
2. **One accent per theme.** The primary colour is for the main action, active
   navigation and progress. Status colours are reserved for status.
3. **Dense, not cramped.** The UI favours compact rows, tabular numbers and
   clear alignment over oversized cards.
4. **State is always visible.** Loading, empty, over-budget, pending and
   up-to-date states have their own treatment.
5. **Privacy is a mode.** Any visible amount can be blurred without hiding the
   rest of the interface.
6. **The same product on every surface.** Web, desktop and Android share the
   same routes, data and controls; only navigation density changes.
7. **No dead controls.** If a button is visible it performs the action it
   promises.

---

## 2. Themes

Themes are persisted in `localStorage` under `recurrency-theme` and in
`theme.txt` on native builds. In server mode the chosen theme is also stored in
the user's server preferences and synchronised across devices. There is no
automatic system-theme mode. The default is `mocha`.

The theme picker is available in two places:

- **Settings → Appearance**: full grid, grouped into Dark and Light.
- **Top-bar theme button**: compact popover for quick switching.

Both use the catalogue in `frontend/src/theme/catalog.rs`; selecting a theme
applies it immediately, saves it on this device and writes it to the server
preferences. The shell polls the server theme on mount and every 60 seconds, so
a change made on web appears on desktop/mobile and vice versa. Offline mode keeps
the choice local. Theme switching never changes the data or the route.

### Catalogue

Both pickers group the catalogue into **Dark** and **Light**; the two lists are
never mixed. The default is Catppuccin Mocha.

| Theme | Mode | Character | Background | Card | Primary | Foreground |
| --- | --- | --- | --- | --- | --- | --- |
| `mocha` (default) | Dark | Soft lavender night | `#1E1E2E` | `#181825` | `#B4BEFE` | `#CDD6F4` |
| `frappe` | Dark | Muted winter blue | `#303446` | `#292C3C` | `#CA9EE6` | `#C6D0F5` |
| `macchiato` | Dark | Deep violet dusk | `#24273A` | `#1E2030` | `#C6A0F6` | `#CAD3F5` |
| `mocha-bloom` | Dark | Catppuccin with louder accents | `#221A2E` | `#2B213A` | `#F5A9E6` | `#F4ECFF` |
| `dracula` | Dark | Purple night, pink accents | `#282A36` | `#21222C` | `#BD93F9` | `#F8F8F2` |
| `nord` | Dark | Arctic blue | `#2E3440` | `#3B4252` | `#88C0D0` | `#ECEFF4` |
| `tokyo-night` | Dark | Deep blue city | `#1A1B26` | `#16161E` | `#7AA2F7` | `#C0CAF5` |
| `gruvbox` | Dark | Warm retro | `#282828` | `#32302F` | `#FABD2F` | `#EBDBB2` |
| `rose-pine` | Dark | Muted rose | `#191724` | `#1F1D2E` | `#C4A7E7` | `#E0DEF4` |
| `one-dark` | Dark | Editor classic | `#282C34` | `#21252B` | `#61AFEF` | `#ABB2BF` |
| `kanagawa` | Dark | Ink and wave blue | `#1F1F28` | `#16161D` | `#7E9CD8` | `#DCD7BA` |
| `everforest` | Dark | Mossy green night | `#2D353B` | `#272E33` | `#A7C080` | `#D3C6AA` |
| `github-dark` | Dark | GitHub's dark canvas | `#0D1117` | `#161B22` | `#58A6FF` | `#E6EDF3` |
| `dark` | Dark | Near-black with amber | `#0D0D11` | `#131117` | `#E9900C` | `#EDEDED` |
| `latte` | Light | Pastel daylight | `#EFF1F5` | `#FFFFFF` | `#8839EF` | `#4C4F69` |
| `solarized-light` | Light | Low-contrast daylight | `#FDF6E3` | `#FFFBF0` | `#268BD2` | `#586E75` |
| `github-light` | Light | GitHub's paper canvas | `#FFFFFF` | `#F6F8FA` | `#0969DA` | `#1F2328` |
| `light` | Light | Warm paper with ink primary | `#FAF9F2` | `#FFFFFF` | `#212121` | `#212121` |

**Mocha Bloom** is the colourful Catppuccin Mocha variant: the same dark
rhythm, but with a plum ground, a pink primary and a warmer destructive tone.
It is intentionally not a new layout or a second accent system.

| Theme menu | Appearance settings |
| --- | --- |
| ![Theme menu](design/themes/theme-menu.png) | ![Theme picker](design/themes/theme-picker.png) |

![Mocha Bloom](design/themes/mocha-bloom.png)

Secondary roles for the original three themes (each catalogue theme defines
its own values in CSS):

| Role | Mocha | Dark | Light |
| --- | --- | --- | --- |
| Muted surface | `#454759` | `#24212B` | `#F2F2F2` |
| Muted text | `#949AB3` | `#9591A1` | `#707070` |
| Accent surface | `#313244` | `#3A2403` | `#F3F1E7` |
| Destructive | `#F38CA9` | `#A52727` | `#DC2828` |
| Border | `#454759` | `#211E29` | `#DEDEDE` |

Hex values are approximations of the HSL custom properties in
`dioxus/assets/styles/tailwind.src.css`. **The HSL variables are the source of
truth.** Components consume them through Tailwind (`bg-background`, `text-muted-foreground`,
`border-border`, etc.), never through raw hex values.

Theme classes applied to `<html>`:

```text
mocha           → class="mocha dark"
frappe          → class="frappe dark"
macchiato       → class="macchiato dark"
mocha-bloom     → class="mocha-bloom dark"
latte           → class="latte light"
dracula         → class="dracula dark"
nord            → class="nord dark"
tokyo-night     → class="tokyo-night dark"
gruvbox         → class="gruvbox dark"
rose-pine       → class="rose-pine dark"
one-dark        → class="one-dark dark"
kanagawa        → class="kanagawa dark"
everforest      → class="everforest dark"
github-dark     → class="github-dark dark"
solarized-light → class="solarized-light light"
github-light    → class="github-light light"
dark            → class="dark"
light           → class="light"
```

The specific palette class is paired with the generic `dark` or `light` class
for Tailwind variants and the loader. CSS order keeps the specific palette
above the generic one. Do not rename or collapse these keys without migrating
stored preferences.

Theme side effects:

- `<meta name="theme-color">` is updated.
- The native window background follows the theme.
- Android system bars are updated through the `RecurrencyAndroid` bridge.
- The pre-WASM loader uses the same background and foreground as the active
  theme.
- The inline `<html>` background/foreground is updated as well, so the page
  does not flash the previous palette while the CSS swaps.

---

## 3. Typography

| Role | Family | Notes |
| --- | --- | --- |
| Interface, display and numbers | **Inter** | Self-hosted woff2, weights 400/500/600/700/800. |

Rules:

- Amounts keep `font-mono tabular-nums`, but `mono` now resolves to Inter with
  tabular figures, so every figure in the app shares one face. This replaced the
  bundled JetBrains Mono; the class kept its meaning for data without adding a
  second typeface.
- Headings use bold weights and tight tracking (`tracking-tighter`, around
  `-0.05em`).
- Micro labels are uppercase, 10–12px, with wide tracking
  (`0.14em`–`0.18em`). They are labels, not content.
- Body copy is 14px (`text-sm`); secondary copy is 12px (`text-xs`).
- Do not use a separate monospace face; Inter's tabular figures carry the data
  role. Decorative monospace is a costume.

Observed scale:

| Token | Size | Usage |
| --- | --- | --- |
| `text-[10px]` / `text-[11px]` | 10–11px | table headers, counts, hints |
| `text-xs` | 12px | metadata, secondary copy |
| `text-sm` | 14px | body, controls, rows |
| `text-base` | 16px | compact section values |
| `text-lg` | 18px | card titles, dialogs |
| `text-2xl` | 24px | auth title, compact metrics |
| `text-3xl` | 30px | dashboard title on mobile |
| `text-4xl` | 36px | dashboard title, page header on mobile |
| `text-5xl` | 48px | page header on desktop |
| `text-6xl` | 60px | dashboard hero amount on desktop |

Fonts are registered as Dioxus assets in `frontend/src/lib.rs`, not imported
from a CDN. The web loader does not wait for fonts; bundled faces use
`font-display: optional` to avoid a late layout shift on a cold load.
`font-display: block` avoids a late swap reflowing the interface after mount.

---

## 4. Layout

### Desktop and tablet

- Sticky top bar: **56px** (`h-14`), full width, `max-w-7xl` content (1280px).
- Left: logo, wordmark, primary navigation.
- Right: AI assistant, privacy, theme, profile/settings avatar.
- Primary navigation appears from **900px** (§15.1), icon-only until `lg`,
  where the labels appear.
- Page content: `max-w-7xl`, page padding `p-4` on mobile and `md:p-8` on
  desktop. List/detail pages generally add `pb-24` to clear the mobile bar.
- Dashboard uses a wider reading rhythm: a two-column monthly plan, then
  upcoming payments on the left and the transfer ledger on the right.

### Mobile

- Top bar remains 56px with the wordmark hidden below `sm`. Below **900px**
  the primary navigation leaves it for the bottom bar.
- Compact means below **900px** (§15.1). The bottom bar is a 56px row inset
  12px from each edge (`bottom-3 left-3 right-3`, `rounded-2xl`) holding four
  destinations — `Home · Money · Cal · Reports` — with the create button at its
  right end, in the same row.
- Settings is not a tab at either width: it is reached from the avatar in the
  top bar.
- The bottom bar hides on scroll down and reappears on scroll up.
- The create button is that row's right-hand control and is hidden from 900px
  up. Its tray opens 8px above it, flush right, reading Amortization, Debt,
  One-off payment, Budget, Subscription. It rides in that row, so it hides and
  returns with the bar.
- The assistant is a top-bar button on compact; the floating assistant button
  (`bottom-6 right-6`) appears from 900px, when the assistant is configured.

### Settings

- Desktop: a 208px settings sidebar sticky at `top-20`, grouped into
  **Personal / Configuration / System**, plus log out and version.
- Appearance is its own section under **Personal**, next to Account; it is not
  part of General.
- Mobile: a horizontally scrollable tab strip sticky at `top-14`.
- Settings content sits in the remaining column, capped by the `max-w-7xl`
  shell.

### Auth

- Centered card, `max-w-md`, on a full-viewport background.
- Native builds add a compact server row above the form.
- The form is the same on web and mobile; the desktop shell is not duplicated.

### Dialogs

- Backdrop: neutral black at 50% opacity.
- Desktop: centered card, `max-w-lg`, `max-h-[85vh]`, 8px radius.
- Mobile: full viewport, square corners, full-height scrollable body.
- Backdrop click closes the dialog; clicks inside the card do not. The body
  scrolls independently. Escape closes it, and closes whatever is open above it
  first; while it is open the focus stays inside the card (§9).
- Destructive confirmations use the destructive button treatment, never the
  primary action.

---

## 5. Surfaces, spacing and shape

- Base radius: **8px** (`--radius: 0.5rem`).
- Cards: `rounded-xl` (12px), 1px border at `border-border/60`, `bg-card`.
- Settings cards: `rounded-xl`, `bg-card/80`, `border-border/40`.
- Hero plan: `rounded-2xl`, split into two columns by a hairline border.
- Row separators: `divide-y divide-border/50`.
- Pills and status badges: `rounded-full` or `rounded-md`.
- Dialog cards: `rounded-none` on mobile, `sm:rounded-lg` on desktop.
- Spacing follows Tailwind's 4px scale. Common rhythm: 4, 6, 8, 12, 16, 20,
  24, 32px. There is no separate spacing-token layer.
- Surfaces are flat. No gradients, glass panels, orbiting decorations or
  ornamental charts.

### Dashboard hierarchy

1. **Page heading** — greeting, title, one-line explanation, create actions.
2. **Monthly plan** — dominant surface, split into:
   - transfer this month (largest number);
   - pending from today, payment count, days left, progress bar.
3. **Upcoming payments** — the next five subscriptions and future one-time
   transactions, merged into one chronological list on the left.
4. **Transfer ledger** — on the right, with the large **Accounts** / **Categories**
   segmented control acting as the section title. Accounts is the default;
   categories show this month's charges and pending grouped by category. Both
   use the same table language and a month-total footer. Hovering a payment
   highlights its account row, and hovering an account highlights its payments.

The per-account row is the core unit. It shows account identity, subscription
and manual counts, budget, recurring share and pending state. Amounts stay in a
fixed right-aligned column with tabular numerals.

---

## 6. Components

### Buttons

- Primary: `bg-primary text-primary-foreground`, hover at 90% opacity.
- Secondary: `border border-border bg-card`, hover `bg-accent`.
- Ghost/icon: transparent, muted icon, hover text/accent.
- Height: 32px for icon actions, 36–40px for standard buttons, 40px in forms.
- Radius: 6px (`rounded-md`) for controls, 8px (`rounded-lg`) for page-level
  CTAs.
- Press feedback: `active:scale-[0.97]`, 200ms transition.
- Destructive actions are isolated and use destructive/red styling.

### Inputs and selects

- Height 36–40px.
- `rounded-md`, 1px border, `bg-background`, `text-sm`.
- Focus: 2px ring using `--ring` and a ring offset matching the background.
- Labels sit above the field, 14px medium.
- Error text uses `text-destructive`; the field is not replaced by an alert.
- Native pickers are preferred where possible.

### Navigation

- Active desktop nav: muted accent pill, accent-foreground text.
- Inactive desktop nav: muted text; hover reveals accent background.
- Active mobile tab: primary icon and label; inactive: muted text.
- Icon stroke: 2px, round caps and joins, 18–24px depending on context.
- Navigation always scrolls the new route to the top.

### Cards and panels

- One level of card nesting only.
- Section headers use a 10–12px uppercase label plus a short explanatory line.
- Cards do not float with heavy shadows; separation comes from borders and
  surface colour.
- Hover is limited to interactive rows/cards and uses a muted accent surface or
  a small translate/scale.

### Dialogs and forms

- Dialog title: 18px semibold.
- Footer actions align right on desktop and remain reachable above the mobile
  keyboard.
- Scroll belongs to the dialog body, not the backdrop.
- Form validation is shown near the affected field or at the top of the form
  for submit-time errors.

### Theme picker

- Full picker: grouped grid in Settings → Appearance.
- Compact picker: popover from the top-bar theme button.
- Each option shows a three-colour swatch (background, card, primary), its
  catalogue label and a short description.
- The selected option uses a primary border, a subtle primary wash and a check
  mark; it is never indicated by colour alone.
- Themes apply instantly, persist on the device, sync through server preferences
  and never require a reload. Offline mode keeps the choice local.
- Keep the pre-WASM loader in sync with the selected theme.

### Feedback

- **Loading:** skeletons mirror the final layout (dashboard rows, report cards,
  donut/table) instead of a full-page spinner.
- **Empty:** muted icon in a circle, short title, one sentence of guidance and a
  primary action when an action can fix the state.
- **Toasts:** transient success/error feedback; errors are generic and never
  expose internal browser or server details.
- **Inline status:** pending amounts, overdue badges and payment counts stay
  visible in the row or card they describe.

### Charts

Reports use the shared SVG chart components in
`frontend/src/components/organisms/chart.rs`:

- line chart for spending trends;
- donut for category distribution;
- horizontal bars where a ranked comparison is clearer.

Charts use the fixed category palette:

```text
#6366f1  #f59e0b  #10b981  #ef4444  #8b5cf6  #06b6d4
#f97316  #ec4899  #14b8a6  #84cc16  #e11d48  #64748b
```

Category colours come from the user's category records and are reused in the
calendar, ledger and chart legend. Never assign a new palette colour per render.

### Auth surfaces

- Single centered card; no separate marketing page or branded side panel.
- The browser title and pre-WASM loader carry the brand on this screen.
- Demo login is a secondary action and only appears when the server enables it.
- Registration is hidden when the server administrator disables it.
- Local mode explains that the account lives on the device.

### Loader

The loader is part of the product surface. Web, Android, desktop and
`AppLoader` use the same presentation:

- full-screen theme background; on the web its initial background and text
  colors stay fixed while the application stylesheet arrives;
- one 40 px foreground ring with a 2 px stroke and a 900 ms rotation, static
  for reduced motion; the wordmark follows after 16 px, with `Loading…` 6 px below;
- system font for the loader; no image, font or window-load wait before the
  first styled render. The previous dual rings and animated tagline dots made
  the screen busier and the style handoff could flash a different theme.

---

## 7. Data display

- **Currency:** display-only, using the user's selected currency and configured
  exchange rates. No conversion is invented at render time.
- **Amounts:** right-aligned, Inter with tabular figures. The hero amount may be 36–60px; the
  ledger uses 12–16px.
- **Dates:** configurable format and first day of week. Relative labels such as
  `Today`, `Tomorrow`, `3 days` are supplementary, not replacements for the
  actual date.
- **Account colour:** user-selected colour is used for the icon tile and dot;
  fall back to neutral grey, never a random colour.
- **Category colour/icon:** user-defined, reused consistently across views.
- **Privacy mode:** `.amount-sensitive` applies a 12px blur, disables pointer
  events on the amount and transitions over 120ms. Every rendered amount must
  carry this class or it will leak through privacy mode. This includes Reports'
  account/type totals, individual charges, and the Spending Trends' numeric axis;
  the axis keeps its labels and blurs them rather than substituting bullets.
  Dates, counts and percentages stay legible. Money still truncates long amounts
  when visible, but releases that text clip while blurred so the 12 px blur can
  fade past the text bounds, rather than forming a hard-edged rectangle.

---

## 8. Motion

- Controls: 150–200ms colour/transform transitions.
- Cards: up to 300ms for hover scale/translate.
- Page entry: opacity-only `page-enter` over 160ms. Never animate a transform on
  the page root: it creates a containing block and makes fixed dialogs jump.
- Dialogs: backdrop fades in over 150ms; the card fades/translates/scales in over
  190ms. The animation lives on the fixed card, not on the page root.
- Buttons: `active:scale-[0.97]`.
- Progress bars: width transition only.
- No parallax, no bouncing, no decorative looping motion.
- `prefers-reduced-motion: reduce` disables page and dialog entry animations.

---

## 9. Accessibility

Present today:

- Skip link to `#main-content`.
- Semantic `header`, `nav`, `main`, `aside` and heading levels.
- `aria-label` on icon-only controls and navigation regions.
- The browser's default focus-visible outline is suppressed globally; the app
  supplies rings and surface changes where focus needs to be visible.
- Visible focus rings on form controls.
- Backdrop dismissal for dialogs.
- Dialogs are a `role="dialog"` card with `aria-modal="true"`, named by their
  own title, and take the focus on their first focusable control when they
  open: the first the keyboard can reach, skipping disabled controls, controls
  with no box, controls inside an `inert` subtree and controls hidden from
  assistive technology, whether the attribute `aria-hidden="true"` sits on
  the control or on a container up to the card. The card itself takes the
  focus when the dialog holds none.
- Tab wraps inside the topmost dialog: from its last control to the first and
  from the first back to the last, so the focus never leaves the card. When no
  control can take the focus the card keeps it, and the next Tab enters the
  first control that becomes focusable.
- Escape closes the overlay opened last, the dialog included: a select open
  above it goes first. The back button, a backdrop click and Escape share that
  one stack.
- Loader uses `role="status"` and `aria-live="polite"`.
- Status is not conveyed by colour alone in the ledger (text labels accompany
  pending/covered states).

Known gaps for v2:

- Not every icon-only button has a bespoke `focus-visible` style.
- Some contrast pairs should be rechecked after any palette change; do not
  assume a token rename preserves AA contrast.

Settled here, kept for the record:

- **Dialogs keep the focus and Escape closes them.** This list used to read
  "Dialogs do not implement a full focus trap" and "The Escape key listener is
  not wired back to the dialog close callback". The listener existed only as a
  document script that never sent the key back to the close callback, so it
  closed nothing: the card announced no role, had no focus target and Tab walked
  out of it into the page behind.
- **What the browser does is not what the tests observe.** The frontend tests
  drive a real `VirtualDom` and prove the keydown reaches the close callback and
  that both scripts are wired; the browser moves the focus itself, so that half
  is checked by hand. Manual check: open any dialog and press Tab until the last
  control of the footer — the focus returns to the first control of the card
  (Close, except in the calendar's day dialog, where the day action comes
  first); Shift+Tab from that first control reaches the last one again; Escape
  closes the dialog, and with a select open inside it the first Escape closes
  only the select.

---

## 10. Responsive and platform behaviour

| Area | Web | Desktop | Android |
| --- | --- | --- | --- |
| Shell | top bar + mobile bottom bar | top bar, frameless option | top bar + bottom bar |
| Create | FAB below `md` | page actions | FAB |
| Dialogs | full-screen below `sm` | centered | full-screen |
| File pickers | browser input | native dialog | SAF bridge |
| Theme | localStorage | localStorage + native window bg | localStorage + system bars |
| Auth | server or local | server or local | server or local |

Breakpoints in use: `sm` 640px, `md` 768px, `lg` 1024px, and the compact
threshold of **900px** (§15.1). The top navigation appears at 900px and shows
its labels at `lg`; the bottom bar and its create button disappear at 900px.

The app must remain usable at 390px width with the bottom bar present and at
1280px with the full desktop navigation. No horizontal scrolling is allowed
except inside explicitly scrollable tab strips.

---

## 11. Content and copy

- UI language is English.
- Actions use sentence case: `Add subscription`, `Save changes`, `View all`.
- Micro labels may be uppercase with tracking.
- Prefer concrete nouns: `Transfer this month`, `Pending from today`,
  `Upcoming payments`, `Accounts / Categories`, `Pending from today`.
- Empty states explain what will appear and how to create it.
- Errors are short and generic. Never mention a specific browser, internal URL,
  raw SQL error or stack trace.
- Currency symbols follow the user's currency; do not hardcode `$`.

---

## 12. Implementation map

| Concern | Source |
| --- | --- |
| Colour tokens, loader, privacy | `dioxus/assets/styles/tailwind.src.css` |
| Tailwind theme scale | `dioxus/tailwind.config.js` |
| Theme names/native colours | `frontend/src/theme/hooks.rs` |
| Theme catalogue and labels | `frontend/src/theme/catalog.rs` |
| Theme server sync | `frontend/src/layout/app_layout.rs`, `frontend/src/components/organisms/theme_picker.rs` |
| Server preference payload | `backend/src/preferences/models.rs`, `backend/src/preferences/service.rs` |
| Theme picker UI | `frontend/src/components/organisms/theme_picker.rs` |
| Appearance settings card | `frontend/src/pages/settings_page/appearance_card.rs` |
| Fonts and reveal sequence | `frontend/src/lib.rs` |
| Desktop/mobile shell | `frontend/src/layout/app_layout.rs` |
| Settings shell | `frontend/src/layout/settings_layout.rs` |
| Shared page header | `frontend/src/components/organisms/page_header.rs` |
| Shared dialog | `frontend/src/components/organisms/dialog.rs` |
| Charts and palette | `frontend/src/components/organisms/chart.rs` |
| Dashboard | `frontend/src/pages/dashboard.rs` |
| Money card | `frontend/src/components/organisms/money_card.rs` |
| Reports | `frontend/src/pages/reports_page.rs` |
| Calendar | `frontend/src/pages/calendar_page.rs` |
| Auth | `frontend/src/auth/login.rs`, `register.rs`, `server_settings.rs` |
| Current reference captures | `assets/dashboard.png`, `assets/money.png`, `assets/calendar.png`, `assets/reports.png` |

---

## 13. Current debt to settle in v2

These are observed inconsistencies in the shipped interface, not requirements
for the redesign:

1. **Mixed radii.** `rounded-md`, `rounded-lg`, `rounded-xl` and `rounded-2xl`
   are all used for similar surfaces.
2. **Hardcoded status and chart colours.** Emerald, amber and red Tailwind
   classes exist outside the semantic tokens; the chart palette is a separate
   constant.
3. **Repeated summary patterns.** Dashboard, calendar and reports each render
   their own variation of budget/pending cards.
4. **Title scale drift.** `PageHeader` reaches 48px while the dashboard title
   stops at 36px; both are valid but the hierarchy is not documented in code.
5. **Mixed label case.** Uppercase micro labels coexist with sentence-case
   section titles.
6. **No formal spacing token layer.** The 4px Tailwind scale is the only rhythm.
7. **Top navigation density.** Six primary items plus utilities compete for
   space between `md` and `lg`.
8. **Auth surface is generic.** The centered card has no brand element beyond
    the browser title and the pre-WASM loader.

---

## 14. Non-negotiables for v2

A redesign may change the visual language, but it must keep:

- every existing route, action, form field, API call and keyboard path;
- every stored theme key in the catalogue, including `light`, `dark`, `mocha`,
  `mocha-bloom`, `latte` and the popular palettes;
- the privacy contract: every amount keeps an `amount-sensitive` hook;
- `#main-content` for the skip link;
- the mobile bottom bar and create FAB;
- the settings groups and the admin visibility rule;
- full-screen dialogs on mobile;
- the self-hosted font approach and offline-first asset loading;
- the current data semantics: actual monthly charges, pending from today, and
  per-account budgets;
- no fabricated financial values and no decorative controls.

When in doubt, preserve the ledger and remove the decoration.

---

## 15. Settled details

Everything the product owner asked for, grouped by where it lives. Each one is implemented and must not be re-litigated without a
new instruction here.

### 15.1 Shell, navigation and bar

- **One bar, five destinations**: Dashboard, Money, Calendar, Reports, and the
  settings sheet reached from the avatar. `#subscriptions`, `#transactions` and
  `#debts` resolve to Money; the routes are hash-based.
- **Compact means a 900 px viewport**: below it the navigation lives in the
  bottom bar, above it in the top bar. The bottom row is 56 px.
- **The floating bar hides under any overlay** (dialog, menu, select, picker,
  keyboard) and hides on scroll down; it returns on scroll up, at the bottom of
  the page and at the top. Threshold 24 px, step 6 px.
- **The create FAB opens a tray above itself**, anchored 8 px over the button
  and flush right, and the same button toggles it closed. Its rows start at the
  left edge, icon then label 10 px apart, and read Amortization, Debt, One-off
  payment, Budget, Subscription. Inside the same panel, over the +, two round shortcuts sit side
  by side: Search and the assistant.
- **Every menu uses the app-wide host**, never a component-local popover, so the
  bar and the overlays cannot disagree about order.
- **The AI assistant sits beside the privacy eye, the theme picker and the
  avatar**, in that order, right of the navigation.
- **Money's search lives in the top bar**, halfway between the navigation and
  the assistant: a 248 × 34 pill with a magnifier, the placeholder `Search` and a
  quiet `/` hint. On compact (below 900 px), the search trigger is a bare 19 px
  magnifier on a transparent 35 × 35 px button with a 6 px radius, immediately
  before the assistant, privacy, theme, and avatar controls. It and the FAB
  shortcut open Money and replace the top row with the search bar below the safe
  area: background token, 1 px bottom border, 56 px row, 16 px gutters, and an
  8 px gap. The 34 px field grows and keeps the card fill, 14 px magnifier,
  13 px text; the 34 px close button has an 18 px X. The boxed `/` hint is
  desktop-only, inset 12 px from the field's right edge. Focus moves to the
  field on open and back to the top magnifier on X. Escape clears the query
  without closing or blurring the field at either width; previously the desktop
  field did not handle Escape and the compact field originally closed.
  `/` and Ctrl+K can also open it. Previously the compact trigger used an outlined
  button and could target the hidden desktop field; the bare control and focused
  top row are the approved treatment.
- **Android back**: the keyboard first, then whatever overlay is open (dialog,
  picker, search, Add payment menu or the small label card), then Settings
  returns to the screen it was opened from, otherwise the first press asks for a
  second one within 3 s (*Press back again to exit*). Android 13+ registers an
  `OnBackInvokedCallback` enabled by the manifest (older versions use
  `onBackPressed`). Both ask the native WebView directly. The activity owns the
  3 s confirmation window, so even without a loaded page the first press shows
  the native toast rather than immediately finishing. The previous APK opted out
  of the callback and expected a function from the browser-only `index.html`.

### 15.2 Money

- **One screen for every cost**: Subscription, Budget, One-off payment and Debt
  share one filter row and one sort. Below 900 px, Money only shows the grid:
  the view switch and page-level `Add` button are hidden, and the FAB is the
  way to create an item. Wider screens keep the list and the page-level button.
- **Filters are chips** under the header (`All n`, `Subscriptions n`, …),
  without the previous middle dot. Every count follows the view: the eyes show
  Active or Inactive numbers, never both. All totals every payment type in view.
  A non-empty search looks through both views, so an inactive item is still found
  without toggling the eye. The status, selection and sort controls stay on
  the right of the same line, with the view switch from 900 px. Below 900 px,
  the pills stay in one horizontally scrollable strip to their left instead of
  wrapping. At desktop widths the previous wrapping behavior is retained.
- **Grid/List are two 36 px square buttons** with 8 px corners, a 4 px gap and
  16 px icons; the selected view uses the primary fill and the other is outlined.
  These replace the previous shared pill. Grid and List render the same set of
  32 px icon buttons in the same order: debt history and Pay if available, then
  Notes, Play/Pause, Edit, Duplicate and Delete. List lays the same card out as
  a compact row, and phones keep the grid without rendering a second card.
  Cards transition colors over 150 ms, not size or position (the former 1.02×
  hover scale could move a card under a stationary pointer on reload).
  The bulk status actions use 15 px
  Pause and Play icons rather than eyes; the separate visibility filter keeps its eye.
- **Add payment** is shared by desktop Money and Dashboard: a 44 px primary
  button with 12 px corners, 20 px plus, 14 px label and 14 px menu chevron.
  It replaces the 32 px `Add` button. Below 900 px creation stays in the FAB.
  Add and the view buttons use the shared hover and press colors; switching
  views replaces the layout immediately. On first load, existing card or row
  skeletons fill the results area instead of showing an empty-state card.
- **Inactive items are hidden until asked for**: an eye at the start of the
  controls shows them, and the page always opens on what is still running.
  A one-off payment counts as Active in its recorded calendar month only and
  moves to Inactive automatically outside it. A separate, saved pause state
  drives the Play/Pause action on every Money card and in bulk. A paused badge
  and a confirmation toast make the state change visible even on past payments.
  A server that does not confirm the update gets an error toast instead.
  Resuming a one-off does not move it to the current month or remove it from
  paid history. In both Money views, a one-off
  from an earlier day that still counts for this month is drawn at 70% opacity
  over a 40% card fill and carries a sky **Paid** badge instead of Active; it only
  becomes Inactive the following month. Grid cards keep
  their normal opaque hover fill. Previously all active
  payments shared the same fill. Subscriptions and budgets are inactive if
  paused or past their end date; paid-off debts are inactive too.
  The previous Money view marked one-off payments Active regardless of date.
- **Grid breakpoints follow Tailwind**: one column, then 2 at 640 px, 3 at
  1024 px and 4 at 1280 px, measured from the page width.
- **Cards look like the Dioxus frontend**: a 48 px logo tile on the left with the
  type badge and the status badge on the right of the same row, the name at
  14 px semibold with its date under it, the amount at 24 px bold, the account
  and category as chips, and a row of icon actions (notes, edit, pause or play,
  delete). A debt adds **Payment history** and **Pay**: in the grid they sit at
  the right end of the account/category chip row; in list they sit immediately
  before the type and status badges. Only one placement is visible per width.
  Grid cards are 288 px tall, with 16 px gutters and a consistent footer. Long
  names, metadata and amount notes stay on one line rather than growing a card.
  At 900 px and wider, List rows are 84 px tall with no border, logo wash,
  account strip or bottom-edge progress. The 36 px logo and name/date lead;
  the amount has an aligned 104–144 px column and actions have a 208 px
  column. Debt progress is a 4 px rounded meter below the date inside the row,
  up to 112 px wide. The account name stays beside the date. Previously List
  inherited the grid card's two edge strips and its content-driven height.
- **Recurring payment position**: below the next date, both Grid and List show
  `Payment 1/3` (11 px, medium, `text-primary`, 2 px top margin) when the billing
  schedule has a numbered next charge. The unified card previously omitted it.
  The shared editor opens with the saved billing interval and dates (e.g.
  `20 May · 20 November` under the yearly schedule), not the new-item monthly preset.
- **Annual dates**: the shared schedule editor again offers **Day**, **Month**
  and **Amount (optional)**, with 8 px gaps. Below 640 px, Day and Month share
  a row and Amount spans both columns; at 640 px and above all three share a
  row. The amount uses the item’s currency; **Same amount** means use the base
  amount. If the next charge has a different amount, the card's main amount
  shows that charge and the 12 px `text-muted-foreground` note below reads
  `Usual amount: €10.00`. Previously only the base amount appeared. With no
  **First payment**, the **First charge** preview and save both choose the
  first scheduled date on or after today (local calendar date); the interval
  starts there. The old preview showed today and the save assumed monthly days.
  A date chip shows its override as `20 November · 12.50`. Selecting
  the chip fills the fields; **Update annual date** applies the edit to that
  date, or clears its override when Amount is empty. Changes to the chips
  appear immediately; no new animation. The unified editor previously showed
  only Day and Month.
- **The card's colour comes from its logo only** — a wash at 0.72 opacity over a
  0.55 veil — and the account colour is a 3 px strip along the top edge. There
  is no stand-in tint when there is no logo and no gradient border; a card
  without a logo stays plain.
- **A logo is drawn without a tile** behind it: the image itself, at 85 % of the
  box, on a neutral tile only as a fallback.
- **Money's search and filters are the page's, the sort is per device** and
  defaults to Upcoming payments, Ascending (the closest payment first).
  `Sort by` offers Upcoming payments, Name, Amount and Last modified, plus a
  separate Ascending/Descending switch. Upcoming payments replaces the label
  Date without resetting the saved sort. In the active view's ascending order,
  one-off payments from earlier in the current month
  stay visible for accounting but sort after today's and upcoming charges.
  Items with no next date come last. Descending and the Inactive view keep
  their chronological date ordering. Previously, a payment from day 1 could
  appear before the next charge on day 3.
  The compact bottom sheet uses 16 px gutters, a 16 px top radius, a dimmed
  backdrop, 48 px rows, and 24 px plus the safe area at the bottom. The wide
  layout anchors a 210 px popover to the sort trigger with 34 px field rows.
  This replaces the old three-option `Upcoming` dropdown.
- **Debt-linked subscriptions stay out of Money**: the debt represents them.
- **Selection is whole-card**, never per-row checkboxes, and the cards that are
  not selected dim to 0.55.
- **The bulk bar pins to the top of the page** and the grid scrolls under it.
  It is a two-line card: a count badge with *selected*, `Select all`, `Clear` and
  the way out on the first line; five tiles the thumb reaches — Account,
  Category, Inactive, Active and a destructive Delete — on the second. Its
  contents start on the same gutters as the chips above and the icons beside.
- **Pause and reactivate** apply to subscriptions, budgets, one-off payments
  and unpaid debts, not to paid-off debts. Successful status changes clear
  those items from the selection. Pausing an automatic debt also pauses its
  linked subscription; resuming schedules the next installment without catching
  up on dates skipped while paused.
- **Add/Edit title** uses the primary text token for the money type and the
  chevron at rest, next to the neutral verb. Hover underlines the type instead
  of being required to reveal its accent color.
- **The kind in the title is editable, including while editing.** A subscription
  and a budget are the same table row, so switching between them saves in place
  and only the `kind` changes. Saving as a one-off payment or a debt writes the
  new record first and then deletes the old one; a debt becomes the charge its
  monthly payment describes, and its recorded payments are left with the deleted
  debt. Switching keeps everything already typed in the form; before, changing
  the kind refilled the fields from the record it opened with.
- **One editor**: Calendar opens the same `EntityDialog` as Money, including the
  shared billing schedule, and refreshes its month after save. Account and
  Category in that editor are the searchable comboboxes with icon, colour dot and
  inline create; they replace the plain `SelectMenu`. In the Calendar day dialog,
  a 32 px **Add payment** button with a 14 px plus sits immediately before Close.
  It replaces the day dialog with the shared editor, prefilled with that date
  and its day of the month for the default subscription. The empty calendar day
  and its per-cell plus use the same preset. No extra overlay or animation.
- **No transitions on the first paint**: `lib.rs` adds `recurrency-settled` to
  `<html>` one frame after reveal. Without it, every card's 1 px border animated
  from preflight's `currentColor` (near-white) to the theme border on reload.
- **One account and category editor everywhere**: `LabelDialog` is the editor for
  adding and editing, shared by the dashboard rows, Settings ▸ Accounts &
  categories, and the inline `Create "…"` of a picker. It is the shared `Dialog`:
  full screen on a phone, a centred 512 px card above a dimmed backdrop on a wide
  screen, with header, scrolling body and the actions in the footer (Save above
  Cancel on a phone). Name and Icon are `Field`s with explicit `for`/`id`, and the
  Colour caption is a paragraph rather than an orphan `<label>`; there are no
  unassociated labels left. The editor paints first and then renders 48 icons at a
  time as the reader approaches the end of the grid; search still matches the full
  catalogue. Previously all 922 icons were constructed inside the opening click,
  which could stall it for over a second. Saving selects the new record in the form
  that opened it. The form fields are filled only when the editor's target changes,
  so refreshing the account list cannot undo that selection. A picker's editor sits
  above the form that opened it and closing it leaves that form untouched.
- **The date picker's month heading is a button**: clicking `June 2026` swaps the
  day grid for a year arrow pair and the twelve months, exactly like the month
  control on Calendar and Reports.
- **Amounts accept a comma or a dot.** `utils::format::parse_amount` normalizes
  `9,99`, `9.99`, `1.234,56` and `1,234.56` (a lone `,` with exactly three digits
  is thousands) and every money input uses it, including the amortization amount
  and the annual per-date amount. No input rejects a comma.
- **Debt payments are amortizations.** The Money sub-filter under Debts, the row
  badge, the card action, its dialog and the dashboard all say *Amortization*;
  the recorded expense is named `Amortization: <debt>`.
- **Calendar rows carry the grid card's type badge.** The chip is the same
  `MoneyTypeBadge` a Money card draws (11 px, `rounded-md`, primary tint), next to
  the account chip; a plan adds its frequency as plain text (`Subscription
  Monthly`), an expense shows only the badge (One-off payment, Amortization).
  Every row offers Edit and Delete, and Edit opens that record: a plan, an
  expense, or the amortization as itself.
- **An amortization is a kind of money in the editor.** *Add Amortization*
  (and the kind menu on any record) shows four fields only: **Debt** (required
  select of the debts that still owe something, `Choose a debt` until one is
  picked), **Amount**, **Paid on** and **Notes**. Save stays disabled until a
  debt is chosen. Below Amount a caption reads the effect before saving —
  `Remaining: €10,937.50 → €10,930.00` — and refuses an amount over the balance
  or one that is not positive. Opened from a debt card, that debt is already
  picked; opened from Calendar it is not.
- **Editing an amortization edits the payment, not the plan**: changing the
  amount moves only the difference on the debt, and the expense keeps its row.
- **Any record can become an amortization**, including a debt. The record it
  replaces is rewritten rather than duplicated: a plan or an expense disappears,
  and a converted debt stops being a debt (its schedule goes with it) while the
  expenses its past payments produced stay in the ledger. The editor says so
  above the amount.
- **The month picker's shortcut is Today**, not "This month".
- **First payment is the first charge, then the schedule takes over.** A new
  record leaves it empty and shows *Add first payment*; saving without one
  infers the next agreed day (the schedule's next day-of-month, or the first day
  of next month). A first payment dated later than this month's schedule day
  still appears in Upcoming Payments, and nothing before it is listed: with the
  first payment on the 15th and a day-1 schedule, this month shows only the 15th.
- **A debt payment is also an expense**, manual or automatic: recording it
  creates a one-off payment for the same amount, keeps the two linked (deleting
  either removes the other), and that row shows the *Amortization* badge and
  opens the amortization editor on itself. These rows are their own **Debt payments** type: they
  never appear among the one-off cards, have no history button, and are only
  Active in their own month. The five primary filters are always available,
  with 8 px gaps. Below 900 px their single scrollable line uses 12 px type and
  12 px horizontal padding. **Payments** is hidden until **Debts** is
  selected and stays visible while **Payments** is selected. On reveal, the
  strip scrolls to its right edge without moving the page, smoothly unless
  reduced motion is enabled. Then they form an
  inseparable 36 px-high pair on one rounded track: the active segment has a
  full pill outline on top of the track, like the Spotify reference, and the
  track uses the existing primary tint when selected. The old strip hid other
  filters and clipped the overlap; there is no slide animation now, only a
  150 ms color transition. The debt card counts its payments in a 32 px-high
  disclosure button next to its action icons. Both the button and the card
  toggle the deck beneath it; the button exposes its expanded state and uses
  the existing chevron rotation. Previously only the card toggled it. Selecting any filter other than All shows a leading
  X that returns to All. **Amortize** on a debt card opens the shared editor as
  *Add Amortization* with that debt already picked, its date today by default,
  so an earlier payment can be recorded where it belongs; the deck's own
  **Add payment** button does the same for that debt. An automatic debt also shows two amounts:
  the monthly instalment large and `Pending €…` small below it, which is what is
  still owed rather than the original total. An early
  amortisation therefore adds its own expense on top of the plan. The Pay and history icons use the same
  foreground colour as every other card action.
- **Horizontal strips show their edges**: Money's filter chips and Settings'
  section nav fade under an 8 px gradient arrow on each side that can still
  scroll (left, right or both), driven from JavaScript so scrolling never
  re-renders the strip. The page-level Add payment menu closes on any click
  outside it.
- **Form labels wrap their control**, so every field is associated without
  threading ids through each screen.
- **Debt date fields say `First payment`** for both manual and automatic debts;
  the earlier split label made the same date look like two different fields.
- **Bulk account and category changes open the sort menu's bottom sheet on a
  phone** — dimmed page, 18 px title with an X, 48 px rows with a chevron, a
  Close at the bottom — and the same rows inside a dialog on a wide screen.
- **Nothing is called a "transaction"** in the interface: the noun is *one-off
  payment* everywhere a person reads it (page, buttons, dialogs, counters, backup
  copy, assistant). API paths and table names stay as they are.

### 15.3 Dashboard

- **The month is the title.** There is no "plan for" line above it.
- **A month with nothing in it says so**: *No money items yet / Add a
  subscription, budget, one-off payment or debt*, with the Add button — the same
  card Money shows when a filter hides everything.
- **The ledger sits on the right and the upcoming payments on the left.**
  Accounts are the default grouping; categories are optional.
- **The hero is a simple bar**, not a chart: an 8 px rounded track at most
  280 px wide, filled with the share already paid (primary; warning when over
  budget), still visible at 0%. The line under it reads `38% paid` only, since
  the amount still owed is already the big number above and repeating it there
  was redundant. This replaces the sine `WaveBar` and its path,
  clip and constants, and exposes the same meter role and values.
- **Upcoming payments**: the whole current month, ordered by date, but the
  collapsed list starts at today and shows up to five charges. When the month
  holds more (earlier paid charges or more than five), a full-width 44 px
  button below the last row shows a 20 px down chevron; expanding reveals the
  rest immediately, dims already-paid rows and labels them *Paid*, and moves
  the control below them with an up chevron. Subscriptions, budgets, one-off
  payments, manual debts and automatic-debt instalments all appear; an
  automatic debt without a computed next date uses its first payment. A manual debt
  uses its first payment date; automatic installments use the debt's schedule
  without duplicating its linked subscription. At 900 px and wider, every type
  has an 11 px badge in its own 112 px column immediately before the 112 px
  amount column; below that breakpoint the type column is hidden. Previously
  only some types had badges, inline below the name.
- **Pending totals** in the hero, accounts and categories use the month's
  scheduled charges due today or later. Recorded one-off payments are expenses
  of their month whether or not the day has passed. An **automatic** debt's
  monthly instalments are plans and count in both *To transfer* and *Pending*
  (due today or later); an amortisation is an extra expense on top. A **manual**
  debt has no monthly plan: only its recorded payments move money, so an
  amortisation raises *To transfer* by that amount. Paused rows stay out of
  pending.
  The five lists load together instead of progressively reflowing the dashboard;
  upcoming rows use placeholders before the first load.
- **Rows open the editor in place** — the account row opens the account editor,
  the category row the category editor, an upcoming payment the linked form —
  without leaving the dashboard.

### 15.4 Calendar

- **Reports and the calendar share one navigation**: the arrows and the month
  pill. There is no separate Today button: the pill's picker offers *Today*,
  and one job keeps one control.
- **The month selector carries its arrows inside the pill**: previous, the
  month, next, one rounded border. Its dropdown is the same width and hangs
  directly from the control, so the panel reads as an extension of it. On a
  phone it still takes the full width, and no arrows sit beside it.
- **Calendar month navigation**: below 768 px the 40 px pill fills the page
  gutters directly, with no second card, border, or 8 px padding around it.
  At 768 px and wider the pill is 256 px wide, right-aligned in the calendar
  header with 16 px gutters. Previously it was nested in a card on mobile and
  stretched across the desktop header. Reports keeps its own layout unchanged.
- **The Calendar month picker** remains as wide as its pill and opens directly
  below it with a 6 px gap. Arrows, focus behavior and motion are unchanged.
- **A day cell clips the name with an ellipsis** and keeps its amount from
  shrinking.

### 15.5 Reports and exports

- **The header keeps the month group and Export on one line** on wide screens.
  On a phone Export is right-aligned on its own row above the full-width month
  group, replacing the left-aligned row below it. The menu aligns to its right edge.
- **Export offers PDF and CSV**, right-aligned and never clipped to "Exp".
- **The report is complete, not just a category ring**: totals, trends, the
  category donut, *By Account* and *By Type* bars, and an *All Charges* table
  with date, name, type, account, category and amount for every charge of the
  month. Every category the user has appears, including those with no charges
  yet (0%), so the set is complete rather than only what happened to be used;
  items on the system category honestly show *Uncategorized*.
- **The summary cards are Total Spending, vs Last Month, Per Day and Top
  Category.** The old Subscriptions, One-time and Avg / Month cards went: the
  yearly projection said nothing useful for weekly or annual plans, and an
  average over a window of mostly empty months read as noise. The new three come
  from data the report already carries: the month before it (with its percentage
  change), the month's total split over its days, and the category with the
  largest share. `utils/report_insights.rs` computes them once for the screen,
  the PDF and the print view.
- **The PDF is a paginated report**, not a dashboard screenshot: page one carries
  Total Spending plus the same three insights as a row of smaller tiles, the
  complete Category Breakdown, By Account and a nine-month Spending Trends chart
  with the selected month centered and marked. By Type starts the next
  page; All Charges starts on its own following page and may continue there. Each
  category section stays together on a page rather than splitting its rows, with
  compact in-page spacing when needed. The on-screen chart uses the same nine
  months and center mark. Changing the selected period recenters both. Reports
  shows the skeleton only on the first load. During a period change, the
  previous report stays visible with its original period until the new data
  replaces it; exports wait for the selected period.

### 15.6 Dialogs, forms and pickers

- **One dialog shell** for every add, edit, notes, bulk and confirm flow. No page
  builds its own.
- **A sheet on a phone, a card on a wide screen**, decided by the room available
  (`width + 96 px`), never by a second breakpoint.
- **The primary action sits on top on a phone**, where the thumb lands, with the
  neutral one under it; on a wide screen they are side by side, right-aligned.
  Cancel and Close are neutral, accepting is primary, deleting is destructive.
  The `Dialog` footer itself lays the actions out (`dialog-actions
  flex-col-reverse … sm:flex-row`): dialogs pass Cancel first and a primary
  second, and none wraps them in its own flex row.
- **An open dialog keeps its scroll position** through any re-render (a select
  closing, a picker opening). The remembered offset is cleared when a dialog
  opens, never when it redraws.
- **Every select is the same component**, with a search box that focuses itself
  when it has one, and its options open as a panel anchored to the field, flipping
  up when fewer than 240 px remain below. A press outside closes it through the
  shell: the first click or tap outside dismisses only the list, even beyond
  the editor card. The dialog stays open and the selected value is unchanged.
- **Dropped:** native date popups — they cannot be styled, so the date picker is
  drawn by the app.
- **Forms live in the shell's dialog**, so opening one from a menu, a card or the
  FAB cannot be cancelled by the button that opened it going away.

### 15.7 Surfaces, type and colour

- **Page entry is opacity only**: no slide, no scale.
- **Focus is a border, never a ring**: no `:focus-visible` outline anywhere.
- **Eighteen themes plus the required keys** `light`, `dark` and `mocha`;
  `mocha` is the default and there is no "system" theme. The chosen theme syncs
  across devices.
- **The privacy eye masks every amount** while it is on and starts visible on
  each launch.
- **The theme button wears a paintbrush**, not a palette.
- **The assistant always opens the chat**, even without a key: the missing
  connection is a card inside the panel that leads to the settings, never a
  silent jump to another screen.
- **A page subtitle wraps** instead of being clipped; the title block takes the
  remaining width beside the actions.
- **Column form fields never grow vertically**: they are full width inside a row
  item.

### 15.8 Mobile and platform

- **Every sheet keeps the safe-area insets** at the status bar and the gesture
  bar, including the last row of a page.
- **A phone gets the same data and the same words** as a wide screen: the
  difference is layout only.
- **The Android launch screen is a solid colour**, the app's background, not a
  logo animation.
- **No loading card between screens**: the data is already cached when a screen
  opens, and a refresh happens behind it.
- **The keyboard outranks the back press** while it is up.

### 15.9 Copy

- **Money's subtitle** describes the four kinds: *Subscriptions, budgets,
  one-off payments and debts in one place.*
- **Dates follow the format chosen in Settings**, and the week starts on the
  chosen day.
- **Every destructive action says what it removes** — and how many, when a bulk
  selection is behind it — and every failure says what failed without leaking
  anything.

### 15.10 Components

- **Everything is shared and atomic**: `atoms/` (button, logo, avatar, icons),
  `molecules/` (select, date picker, logo wash, entity form, toast, optional
  date, chips) and `organisms/` (dialog, page header, theme picker, sort menu,
  logo search, FAB menu, dropdown, notification centre). No page keeps its own
  copy of a button, a card, a dialog or a list row.
- **One select for every choice**, with three adapters over the same body, and
  one date picker.
- **Every pressable shows a pointer cursor**, and every icon inside a button
  ignores the pointer so the button gets the press.
- **A picker sits above its neighbours** while it is open (`relative` field,
  `z_index`, `absolute` options), and never pushes the layout.
- **A dialog that a component opens is owned by the shell**, so a menu or a row
  that goes away cannot take the dialog with it.
- **Notes appear in a bubble on hover** beside the row's title, never as a
  permanent block.
- **Two ways to view a list: cards or rows**, remembered per device, and the same
  content in both.

### 15.11 Data the interface shows

- **All 178 active ISO 4217 currencies**, with EUR first and a searchable picker.
- **A searchable IANA timezone picker** wherever a timezone is a setting.
- **Amounts show converted values** beside the original when a rate exists, and
  never a made-up rate.
- **A subscription may bill on several annual dates**, and the next one is what
  the card shows.
- **Sorting** covers date, name, amount and last modified, both ways, wherever
  the list has them.
- **A debt's payment history can be corrected**: each entry carries a trash, a
  confirm asks first, and deleting it gives the money back to the balance. The
  one-off payment the *Pay* produced is linked to the entry both ways — delete
  either one and the other goes with it, the debt owing that amount again.
- **A new account, category or entity starts at `#6b7280`** and can take a colour
  and an icon chosen from the shared pickers.
