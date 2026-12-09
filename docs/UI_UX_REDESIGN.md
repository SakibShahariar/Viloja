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
- Provide a clear native file chooser action. Add drag-and-drop only when the interaction is implemented and validated.
- Show selected files as native rows with filename, a file icon, size, and a per-file remove action.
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

The current `main` branch has five destinations: Nearby, Send files, Transfers, History, and Settings.

- Navigation uses a shared `AdwViewStack` with Libadwaita's `AdwViewSwitcher` in the header on wide windows and `AdwViewSwitcherBar` at the bottom on narrow windows. An `AdwBreakpoint` switches between them; there is no hand-built sidebar or manually synchronized toggle-button state.
- Nearby and Send destination pickers use native `GtkListBox` + `AdwActionRow` layouts instead of custom device-card grids. Device names, backend identity, and connection state remain visible in compact rows.
- Send files uses a native suggested-action file chooser button. Selected files appear in a boxed list with a filename, file icon, size, and per-file remove action; removing the final file disables destination selection and sending. Drag-and-drop and folder sending are not implemented, so the UI does not advertise them.
- Transfers uses a regular scrolled/clamped content page for incoming requests and backend-reported transfer activity. History uses a direct `AdwStatusPage` empty state; persistent history is not implemented.
- Settings remains an `AdwPreferencesPage` and exposes backend capabilities, receiving-folder controls, diagnostics, and About. General preferences and broader privacy/visibility controls are not implemented.
- Page headings use GTK's native `title-1` and `dim-label` styles. The custom application CSS provider was removed so hover, focus, active, and disabled states come from GTK/Libadwaita.

Quick Share inbound requests require explicit Accept/Reject. The receiving folder is configurable in Settings, and the folder can be opened from there. The receive path still needs live-device validation.

These are source-level changes. The app still needs a real GNOME visual, keyboard/focus, and accessibility review at narrow and laptop widths; CI cannot validate those behaviors.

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

Viloja remains an early prototype with separate backend adapters. Quick Share supports outbound transfers with byte-based progress and completion events, plus inbound requests that require explicit approval. Its receive path uses private temporary files and no-overwrite finalization, but live-device validation and cryptographic digest verification are still outstanding. Valent discovery and outbound submission are experimental; its tested D-Bus interface does not expose progress or completion, so the UI must say “submitted” rather than imply delivery. Persistent history, cancellation, resume, and router-free transports are not implemented or verified. The UI must communicate these backend-specific limits honestly.
