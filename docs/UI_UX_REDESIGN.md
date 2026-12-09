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

The target application has four persistent destinations:

1. **Nearby** — discover and choose a recipient; primary starting point.
2. **Transfers** — incoming approvals, active work, and recent session activity.
3. **History** — durable, searchable past exchanges once persistence exists.
4. **Settings** — receiving location, backend information, diagnostics, and real preferences.

**Send files is a task flow, not a permanent destination.** Start it from Nearby or the global Share action. The composer can be a dedicated in-window page/route so Back returns to the previous context. It must not become a modal maze or lose the selected recipient when users go back to add files.

**Implementation status:** the current `main` branch uses four persistent destinations (Nearby, Transfers, History, Settings) and a named in-window `share` route. Nearby device selection opens the composer, the global Share action opens it directly, and Back returns to Nearby. The composer shows the selected recipient, allows another recipient to be chosen from the available-device list, uses a native suggested-action Send button, and summarizes selected file count and total size when file metadata is readable. Device identity icons use the active GTK accent roles rather than fixed light/dark colors. Nearby keeps a discovery indicator visible while waiting for peers, explains the no-device state without assuming both devices share Wi-Fi, and sorts reachable devices ahead of offline paired devices. Automated tests cover reachability ordering. The Transfers view now uses animated activity indicators for in-progress work, compact progress bars when totals are known, and byte summaries when only transferred bytes are available. Incoming approval actions have a clearer primary/destructive/secondary hierarchy. Settings now presents each backend as a compact expandable summary with individual capability details, keeping technical information available without filling the page with long paragraphs. The History destination now explains that records are not persisted yet and links directly to current Transfers activity instead of leaving users at a dead end. The Nearby header and Share workspace also switch to tighter spacing and a stacked refresh action below 500sp, while the existing bottom navigation remains active for narrow windows. Persistent history and several proposed composer enhancements remain incomplete; visual acceptance still requires inspection in a live GNOME session.

### Global shell

- App header: Viloja identity, current destination title, contextual primary action, and navigation appropriate to the available width.
- Wide windows: use a compact top-level navigation or a two-pane layout only when it creates a real browsing benefit. Do not force a sidebar solely to fill space.
- Medium windows: retain clear destination navigation while giving the main content a useful width.
- Narrow windows: use a bottom navigation pattern or native compact navigation; keep primary actions reachable and avoid horizontal overflow.
- Secondary actions belong in contextual menus/toolbars, not a row of unrelated icon buttons.
- The selected navigation item, focus, hover, pressed, disabled, and destructive states must be visually distinct.

## Core journeys

### A. Send to a nearby device

1. Nearby shows backend availability and current discovery state.
2. The user chooses a device. The selected recipient becomes a persistent, visible part of the share flow.
3. The user adds files through the native file chooser. Drag-and-drop is shown only after it is implemented and validated.
4. The composer displays selected file names, sizes, count, and removable items; it validates inaccessible or vanished files before submission.
5. The user confirms Send. The app immediately communicates that the request was submitted, then updates only from backend events.
6. The user can navigate to Transfers without losing the transfer record or confusing it with delivery confirmation.

### B. Receive from a nearby device

1. An incoming request appears as a distinct, high-priority item in Transfers and may trigger a notification when that capability is implemented.
2. Show sender identity as reported by the backend, file names/count, total size when known, and exact destination folder.
3. Accept and Reject are explicit actions. Never auto-accept.
4. Explain the consequence before an irreversible decision when needed. Dismiss must have defined remote semantics; do not silently leave a peer request pending.
5. Show received/completed only after the backend confirms the corresponding event and file finalization succeeds.
6. Provide an Open Folder or reveal action only when the target path is known and the action is wired.

### C. Recover from failure

- Keep a failed transfer visible with a safe, actionable reason.
- Offer Retry only when the backend says the failure is retryable and the original source selection is still available.
- If a device disappears, retain the transfer outcome and distinguish peer unavailability from a local file error.
- Do not invent progress, percentage, ETA, completion, or cancellation.
- If an outcome is uncertain, say so and provide a safe next step rather than automatically resending.

## Page contracts

### Nearby

Purpose: find a recipient and begin a share.

Content order:
1. Page title and concise explanation.
2. Backend/discovery state and a clear Scan again action.
3. Nearby devices in a compact, scannable list.
4. Helpful empty/error state with actionable recovery.
5. Optional manual/QR connection entry only after a real implementation exists.

Device rows should prioritize device name, device type, availability/reachability, and backend identity when multiple backends can expose the same peer. Do not show fake signal strength, distance, online indicators, or platform metadata the backend does not provide. The selected row must be unmistakable without relying on color alone.

States: starting, scanning, devices found, no devices, backend unavailable, discovery error, stale/disconnected device, and selected recipient.

### Share composer

Purpose: confirm what is being shared and where it is going.

- Show recipient identity at the top with a Change recipient action.
- Make Add files the clear primary input action.
- Use a clean file list with filename, readable size, file-type icon, and a per-item remove action.
- Show total file count and total size when they can be computed.
- Keep Send disabled until recipient and valid content are both present.
- Explain unsupported content or backend capability before the user submits.
- Use a clear Back action that preserves the current selection.

The composer is an in-window workflow. A modal is reserved for a focused confirmation or decision, not for the entire multi-step task.

### Transfers

Purpose: answer “what is happening now?” and “what needs my attention?”

Use clear sections or filters for:
- Needs your approval
- Active / queued
- Recently finished

Each transfer item should show direction, peer, file summary, truthful state, and progress only when available. Use a progress bar for actual determinate byte progress; use an indeterminate activity indicator for real work without a known total; do not animate a fake transfer. Keep Retry/Cancel/Reveal actions contextual and capability-gated.

Valent's tested interface exposes submission but not transfer progress or completion. The UI must retain submitted-only wording for Valent. Quick Share events expose progress/terminal states, but real-device validation remains a separate gate.

### History

Purpose: find a past exchange and understand its outcome.

Target records: timestamp, direction, peer, file summary, backend, outcome, and safe failure details. Search/filter/clear controls are appropriate once local persistence is implemented. Until then, show an honest not-yet-available state; never turn the in-memory session list into a claim of persistent history.

### Settings

Purpose: configure real application preferences and understand installed backends.

Keep the page focused:
- Receiving folder and Open Folder action.
- Backend availability and capability details.
- Privacy/visibility controls only when a backend can actually apply and persist them.
- Diagnostics and log controls.
- About, version, license, and support links.

Do not add speculative preferences, generic toggles, duplicate explanations, or large stacks of PreferencesGroups. Settings should feel calm and scannable, not like a debug console.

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

The current UI is concentrated in `src/main.rs`; backend contracts and adapters live separately. The redesign should reduce UI coupling rather than deepen the monolith.

Target organization (introduce incrementally, without a risky rewrite):
- `src/ui/mod.rs`: application shell, navigation, shared UI state.
- `src/ui/pages/nearby.rs`: discovery and device selection.
- `src/ui/pages/share.rs`: composer and file selection.
- `src/ui/pages/transfers.rs`: approvals and transfer activity.
- `src/ui/pages/history.rs`: persistent history presentation.
- `src/ui/pages/settings.rs`: preferences and backend information.
- `src/ui/components/`: reusable device row, file row, transfer row, empty/error state, and status indicator.

Keep GTK presentation out of backend adapters. Keep protocol-specific trust, progress, cancellation, and capability semantics out of generic visual components. Introduce shared view models only when they preserve source evidence and backend identity.

## Delivery sequence

1. **Foundation and visual system:** document tokens, components, navigation, and responsive rules. Identify the existing state/signal ownership before moving widgets.
2. **Shell and Nearby:** establish the new four-destination shell and the device discovery/selection experience.
3. **Share composer:** turn Send files into a contextual in-window flow without losing selected recipient or files.
4. **Transfers:** consolidate incoming approval, active progress, and recent session activity into a truthful, actionable view.
5. **History:** implement durable storage before presenting a real history list.
6. **Settings:** simplify into task-oriented groups and expose only wired preferences.
7. **Polish:** keyboard/focus, accessibility, text scaling, light/dark appearance, motion, and packaging.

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

The application now exposes four persistent destinations (Nearby, Transfers, History, Settings); the share composer is an in-window route opened from Nearby or the global Share action. The GTK page implementation remains concentrated in `src/ui/mod.rs` and will be decomposed incrementally. Quick Share supports outbound transfers with byte progress/terminal events and incoming requests requiring explicit approval; its receive path still needs live-device validation. Valent discovery and outbound submission remain experimental; its tested D-Bus interface does not expose progress or completion. Persistent history, cancellation, resume, and alternative router-free transports are not implemented or verified. The target design must preserve these limits until implementation and evidence change them.

## Design decision log

- **DD-001 — Platform guidelines are inputs, not a ceiling.** Viloja may establish a distinctive visual language while retaining native GTK accessibility and interaction semantics.
- **DD-002 — Four persistent destinations.** Nearby, Transfers, History, Settings. Sending is a contextual workflow launched from Nearby or Share, not a permanent top-level destination.
- **DD-003 — Honest transfer semantics.** Display only states and progress supported by the selected backend.
- **DD-004 — Adaptive by available window.** Use responsive composition rather than device-type assumptions or copied Android breakpoints.
- **DD-005 — AI skills are review aids.** Use implementation-agnostic UX methods after inspecting their contents; do not import framework-specific code or executable tooling.
