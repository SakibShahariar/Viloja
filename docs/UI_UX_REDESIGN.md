# Viloja product and interface redesign

> **Status:** Approved design direction and implementation contract. This document describes the target experience; it does not claim that planned UI or backend features already exist.

## Product direction

Viloja is a cross-device sharing workspace, not merely a file picker with a device list. Its interface should make the complete exchange understandable: discover a peer, choose what to share, confirm the recipient, transfer safely, and know what happened on both sides.

The design should have a recognizable Viloja identity. GNOME HIG and libadwaita are important platform references, not mandatory answers to every product question. Borrow useful ideas from Material 3 Expressive, Android adaptive layouts, KDE, Fluent, and macOS when they improve clarity or interaction. Do not copy their component appearance wholesale or imitate mobile patterns that are awkward with a desktop pointer and keyboard.

### Product principles

1. **The share is the primary object.** A user starts with what they want to exchange or with a nearby recipient; both routes converge on one clear share flow.
2. **Recipient and content remain visible together.** Never make users guess which device will receive the current selection.
3. **Submission is not delivery.** Status wording must reflect the evidence exposed by the selected backend.
4. **Trust is explicit.** Incoming requests require approval. Backend-specific pairing and trust guarantees must remain visible and must not be conflated.
5. **One coherent workflow, multiple protocols.** The UI is protocol-neutral, but capability and security differences remain explicit.
6. **Useful at every window size.** Adapt to the actual application window, not the physical device category.
7. **Distinctive without decoration.** Use expressive hierarchy, shape, and motion only when they reinforce meaning or feedback.

## Research references and how to apply them

These are reference systems, not dependencies or pixel-perfect templates.

- **Material 3 / Material 3 Expressive:** semantic color roles, tonal surfaces, typography hierarchy, meaningful shape variation, adaptive components, and restrained motion. Translate principles into GTK styling and native widgets; do not port Compose components.
  - https://m3.material.io/
  - https://developer.android.com/develop/ui/compose/designsystems/material3
- **Android adaptive design:** classify the space available to the app window and change layout composition as it changes. The Android breakpoints are useful starting evidence, not GTK breakpoint values to copy.
  - https://developer.android.com/develop/adaptive-apps/guides/use-window-size-classes
- **KDE HIG / Kirigami:** desktop information density, explicit actions, and adaptive navigation patterns.
  - https://develop.kde.org/hig/
- **Microsoft Fluent 2:** consistent hierarchy, alignment, input feedback, and motion restraint.
  - https://fluent2.microsoft.design/
- **Apple Human Interface Guidelines:** toolbar organization, discoverability, and window-level interaction.
  - https://developer.apple.com/design/human-interface-guidelines/
- **LocalSend, Warpinator, and KDE Connect:** study discovery, trust, receive approval, transfer feedback, and recovery as product workflows. Their protocol and security decisions are not interchangeable with Viloja's adapters.
  - https://github.com/localsend/localsend
  - https://github.com/linuxmint/warpinator
  - https://github.com/KDE/kdeconnect-kde

### AI-assisted design workflow

Use external Agent Skills as structured review checklists, not as authorities or implementation frameworks. The initial reference is the implementation-agnostic Product Design and UX skill:
https://github.com/magnus919/agent-skills/tree/main/product-design-and-ux

Apply its useful methods to this GTK project:
- Trace interface decisions to actual user tasks, backend evidence, and product constraints.
- Define task flows including rejection, interruption, retry, cancellation, and re-entry.
- Specify interface states and responsive behavior before changing widgets.
- Use design critiques to identify concrete, testable problems rather than subjective adjectives.
- Keep the design decision record and acceptance evidence in this repository.

A web/React/Tailwind-specific skill is not an implementation specification for Rust/GTK. Review downloaded skill content before adopting it; do not run arbitrary scripts, install dependencies, or copy code from skill repositories into the application.

## Information architecture

The target application has **two persistent destinations**:

1. **Home** — nearby devices, file selection, and the send composer in one continuous workspace.
2. **Activity** — incoming approvals, active transfers, and recent session outcomes.

**Settings** opens from the header menu as a focused dialog/window. It is not a persistent destination. There is no separate History destination until durable history exists; Activity must clearly state that records are kept only until Viloja closes.

**The Home workflow combines Nearby and Share.** Users may start by choosing a recipient or by adding files. Neither action depends on the other being completed first. The selected recipient and selected files remain visible together. Refreshing discovery must not silently discard files or clear a still-valid recipient. Send requires an explicit action and a valid reachable recipient plus valid files.

**Incoming requests are global attention items.** They must be discoverable from either destination, queued safely, and require explicit Accept/Reject. Notifications and approval dialogs must respect GNOME focus behavior and actual backend capabilities.

**Implementation status:** the current main branch now has two persistent destinations (Home and Activity). Nearby discovery and file composition share one Home workspace; Settings opens from the header menu in a separate Preferences window. Incoming requests are surfaced globally and reviewed in Activity. The remaining work includes a dedicated approval surface, safe multi-request queue/re-entry, a tested drop target, and visual/adaptive polish. The seven visual mockups are references, not screenshots of the running app. See [the master implementation plan](REDESIGN_IMPLEMENTATION_PLAN.md) for complete flows, mockup inventory, acceptance checklist, and decision log.

## Global shell

- App header: Viloja identity, current destination title, contextual primary action, and navigation appropriate to the available width.
- Wide windows: use a compact top-level navigation or a two-pane layout only when it creates a real browsing benefit. Do not force a sidebar solely to fill space.
- Medium windows: retain clear destination navigation while giving the main content a useful width.
- Narrow windows: use a bottom navigation pattern or native compact navigation; keep primary actions reachable and avoid horizontal overflow.
- Secondary actions belong in contextual menus/toolbars, not a row of unrelated icon buttons.
- The selected navigation item, focus, hover, pressed, disabled, and destructive states must be visually distinct.

## Core journeys

### Home — send to a nearby device

1. Home shows discovery state and nearby devices.
2. The user may add files before, during, or after discovery.
3. The user may choose a device before or after adding files.
4. Recipient and file selection remain visible together.
5. The composer shows filenames, sizes, count, total size, and remove actions when metadata is available.
6. Send is enabled only when the recipient is reachable and all selected files are valid.
7. The user explicitly presses Send. Status updates only from backend events.

### Receive from a nearby device

1. An incoming request is surfaced regardless of the current destination and may trigger a GNOME notification when supported.
2. Show sender identity as reported by the backend, filenames/count, total size when known, and exact destination folder.
3. Accept and Reject are explicit actions. Never auto-accept.
4. Queue multiple requests safely. Dialog presentation must not steal focus unexpectedly or bury another request.
5. Dismissal must have defined semantics; do not silently leave a peer request pending without a return path.
6. Show received/completed only after the backend confirms the corresponding event and file finalization succeeds.
7. Provide Open Folder/reveal only when the target path is known and the action is wired.

### Activity and recovery

Activity combines pending approvals, active transfers, and recent session outcomes. Keep failed transfers visible with safe reasons. Offer Retry only when the backend says it is retryable and the original source selection remains available. If a device disappears, distinguish peer unavailability from a local file error. Do not invent progress, percentage, ETA, completion, or cancellation. Valent remains submitted-only because its tested interface exposes no progress or completion. State clearly that activity is session-only until persistence is implemented.

## Page contracts

### Home

Purpose: discover a recipient and compose a share without navigating to another destination.

Content order:
1. Page title and concise explanation.
2. Backend/discovery state and Scan again action.
3. Nearby devices in a compact, scannable list.
4. File composer: Add files/drop target when empty; file count, total size, Add files, and removable file rows after selection.
5. A bottom Send summary/action when recipient and files are ready.

Users can add files while scanning or when no devices are found. Device selection and file selection are independent. Preserve both across refreshes and harmless navigation. If a selected device becomes unavailable, keep the selection visible but disable Send with a clear reason. Revalidate file existence/readability before submission. Drag-and-drop is shown only after implementation and validation. The bottom action must remain reachable without covering content at short heights.

States: starting, scanning, devices found, no devices, backend unavailable, discovery error, stale/disconnected device, selected recipient, no files, files selected, invalid/vanished file, and ready to send.

### Activity

Purpose: answer “what needs my attention?” and “what is happening now?”

Use clear sections:
- Needs your attention — incoming approvals.
- In progress — active/queued work.
- Finished — completed, failed, and submitted-only session outcomes.

Each item shows direction, peer, file summary, truthful state, and progress only when available. Use a progress bar for actual determinate byte progress; use an indeterminate activity indicator for real work without a known total; do not animate fake progress. Keep Retry/Cancel/Reveal actions contextual and capability-gated. State that items are retained only until Viloja closes.

Valent's tested interface exposes submission but not transfer progress or completion. The UI must retain submitted-only wording for Valent. Quick Share events expose progress/terminal states, but real-device validation remains a separate gate.

### Settings

Purpose: configure real preferences and understand installed backends. Open from the header menu in a focused Adw dialog/window.

Keep the interface concise:
- Receiving folder and Change action.
- Backend availability and capability details.
- Diagnostics and log controls.
- About, version, license, and support links.

Do not add speculative preferences, generic toggles, duplicate explanations, or large stacks of PreferencesGroups. Settings should feel calm and scannable, not like a debug console.

### History

There is no separate History destination in the approved navigation. Do not add persistent-history search/filter/clear UI until durable storage exists. Activity is session-only and must say so.

## Visual language: Viloja

### Character

**Clear, confident, warm, and quietly expressive.** Viloja should feel like a modern sharing tool, not a stock settings utility and not a mobile app stretched across a desktop.

### Color

Use semantic roles rather than isolated hex values:
- Base window and page surfaces.
- Raised/contained surfaces for grouped content.
- Primary accent for the main action, selection, focus, and meaningful progress.
- Secondary accent for supporting information, not competing calls to action.
- Success, warning, and error roles with sufficient contrast.

Keep system light/dark preference support. The initial visual direction may emphasize a deep neutral dark palette with a distinctive teal/mint accent, but do not hard-code a dark-only app. Accent color should be restrained; status colors must not be used decoratively. Dynamic/system accent integration can be evaluated after the base palette is coherent.

### Typography

- One clear page title.
- Compact but readable section titles.
- Body text for descriptions and status.
- Secondary metadata visibly quieter.
- Use tabular numerals for byte counts, percentages, and timestamps where possible.
- Avoid oversized marketing-style headlines inside a utility window.

### Shape and surfaces

- Use a small, consistent shape scale.
- Reserve stronger rounding for primary actions, selection containers, and meaningful grouped surfaces.
- Avoid every row becoming a separate floating card.
- Prefer tonal separation and spacing over heavy borders, shadows, blur, or glass effects.
- Avoid decorative gradients and glow. Any illustration or animation must explain a real state.

### Interaction and motion

- Every interactive control needs coherent hover, keyboard focus, pressed, disabled, and (where relevant) checked/selected states.
- Hover must not introduce a bright ring or outline inconsistent with the rest of the control family.
- Pointer and keyboard users must receive equivalent affordances.
- Use short, purposeful transitions for navigation, insertion/removal, and status changes. Respect reduced-motion settings and never animate false progress.
- Destructive actions should be clearly separated and confirmed only when the consequence warrants it.
- Use native GTK/Adwaita semantics where they provide accessibility, input behavior, and system integration. Custom styling must not break them.

## Adaptive behavior

Use available window width and height as inputs to layout decisions. Android's compact/medium/expanded model is a useful conceptual reference, but determine actual breakpoints from Viloja's content and GTK sizing.

- **Compact:** one primary column, compact navigation, stacked recipient/content flow, no side-by-side panels.
- **Medium:** one primary column with wider content; secondary details may move into a pane or sheet only if they remain discoverable.
- **Expanded:** use a two-pane layout when it improves device browsing or transfer inspection; do not stretch lists and forms across the entire window.
- **Short height:** reduce decorative vertical spacing and keep primary actions reachable without hiding content.
- **Text scaling/localization:** long device names, translated labels, and larger fonts must not clip actions or force horizontal scrolling.

Use AdwBreakpoint and adaptive libadwaita widgets where appropriate, but validate the actual window behavior at representative widths. A breakpoint alone is not an adaptive design.

## Architecture and implementation boundaries

The current UI orchestration is concentrated in src/ui/mod.rs. The redesign should reduce coupling incrementally rather than deepen the monolith.

Target organization:
- src/ui/mod.rs: application shell, navigation, lifecycle, coordination.
- src/ui/state.rs (or equivalent): explicit UI state and update/event ownership, introduced incrementally.
- src/ui/pages/home.rs: discovery and file composer presentation.
- src/ui/pages/activity.rs: incoming approvals and session activity.
- src/ui/pages/settings.rs: Settings content/dialog.
- src/ui/components/: reusable device row, file row, transfer row, empty/error state, and status indicator.

Keep GTK presentation out of backend adapters. Keep protocol-specific trust, progress, cancellation, and capability semantics out of generic visual components. Shared view models must preserve backend identity and evidence. Do not attempt a risky all-at-once rewrite.

## Delivery sequence

1. **Decision and design record:** preserve the approved mockups, flows, constraints, and acceptance checklist in [REDESIGN_IMPLEMENTATION_PLAN.md](REDESIGN_IMPLEMENTATION_PLAN.md).
2. **Home and shell:** combine discovery and file composition; allow file-first/device-first workflows; introduce Home/Activity navigation and header-menu Settings.
3. **Activity:** consolidate incoming approvals, active progress, and recent session outcomes with truthful backend-specific labels.
4. **Incoming attention:** safely queue requests, present approvals without focus theft, and add GNOME notifications with re-entry behavior.
5. **Settings and architecture:** simplify Settings and decompose UI state/page responsibilities.
6. **Visual/adaptive polish:** align hierarchy, tonal surfaces, compact layout, keyboard/focus, text scaling, light/dark appearance, and short-height behavior.
7. **Verification:** automated checks plus manual Fedora/GNOME and real Android Quick Share send/receive validation.

Each phase must remain buildable and keep existing backend behavior intact. Do not combine a UI redesign with speculative protocol changes.

## Verification and acceptance

### Automated
- `cargo fmt --check`
- `cargo check --locked`
- `cargo test --locked`
- Existing metadata, dependency, and packaging checks in CI.
- Tests for selection preservation, capability-gated actions, state labels, and transfer-state rendering where practical.

### Manual on Fedora/GNOME
- Inspect compact, medium, and expanded application window widths, plus short-height behavior.
- Inspect both system light and dark appearance and larger text scaling.
- Test keyboard-only navigation and visible focus.
- Test scanning, no devices, backend unavailable, device selected, no files, files selected, incoming approval, active progress, submitted-only Valent state, failure, retry, and completed receive.
- Validate with a real Android peer for Quick Share send and receive. Source-level tests and CI do not replace this.
- Check that no horizontal overflow, clipped actions, duplicate navigation controls, false progress, or inconsistent hover/focus rings remain.

### Current truth boundary

The application shell now exposes Home and Activity. Home combines the Nearby device list and file composer in one scrolling workspace; selecting a device no longer navigates away from the composer. Settings opens from the header menu in a PreferencesWindow. The previous separate History destination and Share route have been removed from navigation. The implementation is an initial structural pass: selected-device presentation, file-first interaction polish, global incoming-request attention, and further state/page decomposition remain in progress. The GTK orchestration is still concentrated in `src/ui/mod.rs` and will be decomposed incrementally. Quick Share supports outbound transfers with byte progress/terminal events and incoming requests requiring explicit approval; its receive path still needs live-device validation. Valent discovery and outbound submission remain experimental; its tested D-Bus interface does not expose progress or completion. Persistent history, cancellation, resume, and alternative router-free transports are not implemented or verified. The target design must preserve these limits until implementation and evidence change them. The approved two-destination flow, mockup inventory, architecture boundaries, implementation phases, and acceptance checklist are maintained in [REDESIGN_IMPLEMENTATION_PLAN.md](REDESIGN_IMPLEMENTATION_PLAN.md).

## Design decision log

- **DD-001 — Platform guidelines are inputs, not a ceiling.** Viloja may establish a distinctive visual language while retaining native GTK accessibility and interaction semantics.
- **DD-002 — Two persistent destinations.** Home and Activity. Settings opens from the header menu; there is no separate History destination until durable history exists. Home combines nearby devices and file composition, and users may start with either. This supersedes the earlier four-destination proposal.
- **DD-003 — Honest transfer semantics.** Display only states and progress supported by the selected backend.
- **DD-004 — Adaptive by available window.** Use responsive composition rather than device-type assumptions or copied Android breakpoints.
- **DD-005 — AI skills are review aids.** Use implementation-agnostic UX methods after inspecting their contents; do not import framework-specific code or executable tooling.
