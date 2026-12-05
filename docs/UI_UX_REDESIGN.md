# Viloja UI/UX redesign brief

> **Audience:** Hy4 Flash (AI coding agent) and human contributors  
> **Status:** Design direction and implementation brief; not a claim that planned features exist.

## Goal

Bring Viloja's existing GTK4/libadwaita interface to a cohesive, polished GNOME experience. Improve hierarchy, navigation, spacing, visual consistency, responsive behavior, and feedback without changing backend semantics or implying unsupported capabilities.

The visual direction is **dark-first GNOME/libadwaita with restrained teal or mint accents**. Prefer native GTK4/libadwaita widgets over custom imitations. Keep the UI compact but comfortable, respect system appearance, and avoid excessive gradients, glow, glass effects, oversized cards, or decorative controls.

## Before implementation

1. Read `AGENTS.md`, `README.md`, `docs/ARCHITECTURE.md`, and the current UI source.
2. Map each page to its current state, signals, backend data, and supported actions.
3. Preserve the existing backend-neutral architecture and truthful capability reporting.
4. Do not introduce fake devices, fake transfers, fake progress, or controls that do nothing.
5. Keep the five existing destinations. Do not add a new navigation model solely to match a mockup.

## Page-by-page design direction

### 1. Nearby

- Make discovery/scanning state immediately understandable.
- Show discovered devices in compact rows/cards with name, device type/platform, and only those status/capability details actually exposed by the backend.
- Make the selected device and primary action obvious.
- Provide a clear rescan action.
- Design distinct states for scanning, no devices found, discovery unavailable, permission/backend errors, and stale devices.
- Avoid decorative radar graphics unless they communicate real discovery state.

### 2. Send files

- Make the sequence obvious: **choose files → choose destination → send**.
- Provide a clear drop target and native file chooser action.
- Show selected files with filename, file type/icon, size, and remove action.
- Make destination selection explicit.
- Disable Send until required inputs are valid.
- Report submission failures visibly; distinguish “submitted” from “delivered” or “completed”.

### 3. Transfers

- Separate active and terminal transfers (completed, failed, cancelled) using sections or filters.
- Show filename, direction, peer, status, and byte progress only when the backend actually provides them.
- Make supported actions such as cancel/retry discoverable, but do not display unsupported actions.
- For Valent, preserve the current submitted-only semantics when no progress/completion events are exposed.
- Explain errors in actionable language without hiding the underlying failure.

### 4. History

- Design a chronological list with useful file, peer, direction, timestamp, and outcome details when such records exist.
- Include sensible empty and unavailable states.
- Do not present mock records as real activity.
- Persistent history is not currently implemented; treat this page as a future-facing design until storage exists.

### 5. Settings

Group controls into clear sections, only when supported:
- General preferences
- Backend availability, selection, and capabilities
- Diagnostics
- Receiving/privacy preferences (future capability; do not imply implemented receiving)
- About

Explain backend limitations plainly. Do not add toggles or selectors that are not wired to real application state.

## Shared interaction and visual rules

- Use native libadwaita patterns: header bars, navigation, preferences groups, status pages, dialogs, toasts, and rows where appropriate.
- Use consistent spacing, typography, icon sizes, corner radii, and alignment.
- Reserve the accent color for selection, focus, progress, and primary actions.
- Keep destructive actions visually distinct and confirm only when the action warrants it.
- Provide keyboard navigation, accessible labels, visible focus, and adequate contrast.
- Ensure layouts remain usable at narrow window widths and laptop-sized windows.
- Prefer meaningful empty/error/loading states over blank pages.
- Avoid duplicated status text and redundant cards.
- Use symbolic icons from the GNOME icon theme where possible.

## Implementation sequence

1. **Audit:** inspect the existing widget tree and state flow for all five pages. Record which elements are functional, partial, or planned.
2. **Design system:** establish shared spacing, typography, page header, row/card, status, and action patterns.
3. **Nearby + Send files:** redesign the two core workflows first and validate them against the real backend state.
4. **Transfers:** align progress, submitted-only, error, and terminal states with backend capabilities.
5. **History + Settings:** implement only the portions backed by real data/settings; otherwise provide honest explanatory empty states.
6. **Validation:** run formatting, `cargo check`, tests, and CI. Inspect the real app at multiple window sizes and with scanning, empty, error, selected-device, and transfer states.

## Current implementation status

The first workspace redesign pass is committed on `main`:

- Replaced the linked top-row tabs with a persistent icon-and-label left navigation for the five existing destinations.
- Made Nearby the initial page.
- Established a stronger shared page heading hierarchy and refined the drop target, device cards, and navigation styling.
- Reorganized Settings into backend status/capabilities, diagnostics, and About sections. Unsupported receiving, download-location, and privacy controls are intentionally not represented as functional preferences.
- Kept the existing backend capability reporting and submitted-only transfer semantics unchanged.

This is a source-level implementation pass, not a completed visual sign-off. The app has not yet been inspected in a live GNOME session at narrow and laptop widths. Transfers and History retain their honest prototype/empty states, and real persisted general preferences remain future work.

## Acceptance checklist

- [ ] All five existing pages use one coherent visual language.
- [ ] No backend behavior or transfer semantics were weakened to simplify the UI.
- [ ] No fake devices, transfer records, progress, or functional-looking inert controls.
- [ ] Each page has appropriate loading, empty, error, and normal states where applicable.
- [ ] Keyboard navigation, focus, labels, and contrast have been reviewed.
- [ ] Narrow and laptop-sized window layouts have been inspected.
- [ ] Real GNOME/GTK runtime screenshots have been reviewed after implementation.
- [ ] Formatting, build, tests, and CI results are recorded.

## Design reference images

The generated visual concepts discussed with the repository owner are intended as inspiration, not exact specifications. They show a dark GNOME-like layout with teal accents, compact nearby-device rows, a clear file-selection flow, honest transfer states, and grouped settings.

**The original generated image files still need to be added to `docs/images/ui-redesign/` before this section can embed them.** Do not replace that missing evidence with screenshots of mock data or claim the mockups are implemented.

Once added, embed the overview sheet and the Nearby-page concept here, and link the remaining page concepts below it.

## Important product truth

At the time this brief was written, Viloja is an early prototype. Outbound sending exists through separate adapters; Quick Share exposes byte-based progress, while Valent reports submitted-only. Inbound reception, persistent history, and cancellation are not implemented or not verified. The UI must communicate these limitations honestly.
