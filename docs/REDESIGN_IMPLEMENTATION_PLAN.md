# Viloja UI/UX Redesign — Master Plan

> **Status:** Approved direction; implementation in progress.
> **Source of truth:** Preserve the agreed product flow, visual references, constraints, decisions, implementation sequence, and acceptance checklist here. Update this file whenever a decision changes or a phase is completed.
> **Mockup status:** The seven reference screens are design mockups, not screenshots of the running application.

## 1. Product outcome

Viloja should feel like a focused, modern GNOME sharing tool. Users choose a nearby device, add files, confirm the destination, and send without navigating to a separate Share destination. Incoming requests must be prominent and require explicit approval. Activity explains current and recent session work.

Visual direction: deep neutral surfaces, restrained teal/mint accent, expressive but calm hierarchy, rounded grouped surfaces, clear selected states, and a strong Send action when ready. Mockups guide composition, not web-style controls or abandonment of GTK/libadwaita behavior.

## 2. Approved information architecture

Only two persistent destinations:
1. **Home** — nearby devices, file selection/drop area, selected files, and send composer in one continuous workspace.
2. **Activity** — incoming approvals, active transfers, and recently completed/failed/submitted session activity.

**Settings** opens from the header menu as a focused dialog/window. It is not a persistent destination. There is no separate History destination while durable history is not implemented. Activity is session-only until persistence exists; never imply it survives closing Viloja.

Global header: Viloja identity, Home/Activity navigation, and a menu for Settings and genuinely global actions. Compact windows use bottom navigation. Never show duplicate top and bottom navigation simultaneously.

## 3. Core Home flow

### Layout order
1. Page title: **Send to a nearby device** with concise helper text.
2. Discovery state and Scan again action.
3. Nearby device list.
4. File composer: before selection, clear Add files action and drop target; after selection, file count/total size, Add files action, and grouped removable file list.
5. Bottom action area when useful, summarizing recipient, file count, total size, and explicit Send action.

### Interaction rules
- Users can add files before discovery finishes and when no device is available.
- Users can select a device before or after adding files.
- Selected recipient stays visible and unmistakable; selection never relies on color alone.
- Refreshing discovery must not discard selected files or silently clear a still-valid recipient. If recipient becomes unavailable, preserve it as unavailable and disable Send with an explanation.
- Send is enabled only with a valid reachable recipient and at least one valid selected file.
- Revalidate file existence/readability before submission; handle files that disappear after selection.
- Never send automatically. Explicit Send is always required.
- Provide native file chooser and drag-and-drop only where drag-and-drop is implemented and tested.
- Bottom Send area must not cover file rows or become unreachable in short windows. Use GTK layout/scroll behavior, not a web-style fixed overlay.
- Show truthful backend identity/capability labels; Quick Share and Valent are not equivalent.

## 4. Incoming request flow

- Surface incoming requests regardless of the current page.
- Notify the user when supported by GNOME and permitted by runtime state.
- If Viloja is active, present an approval surface without unexpectedly stealing focus. Queue requests; do not stack dialogs uncontrollably.
- If inactive, notification should open/focus Viloja and reveal the pending request.
- Queue multiple requests safely; never lose or overwrite one.
- Show sender identity as reported by backend, filenames, count, total size when known, and exact save destination.
- Accept and Reject remain explicit. Never auto-accept.
- Dismissal must have defined behavior and must not imply rejection or acceptance. If backend cannot dismiss, keep pending and provide a clear return path.
- Report receipt/completion only after backend confirmation and successful finalization.
- Do not claim notifications/dialog behavior until implemented and tested on GNOME.

## 5. Activity

One page answers “what needs my attention?” and “what is happening?” Suggested groups:
- **Needs your attention** — pending incoming approvals.
- **In progress** — active transfers with real determinate progress or honest indeterminate state.
- **Finished** — completed, failed, or submitted-only items from this app session.

Each row communicates direction, peer, file summary, truthful state, and only supported actions. Quick Share may show byte progress and terminal states when reported. Valent must say **Submitted** because its tested interface exposes no progress or completion. Never invent ETA, percentage, delivery, cancellation, distance, or signal strength. Retry only when supported and source files remain available. Clearly state activity is kept only until Viloja closes.

## 6. Settings

Open Settings from the header menu in a focused Adw dialog/window. Keep concise groups: Receiving folder and Change; sharing methods/backend availability and capability summary; diagnostics/log action; About/version/license. Only show wired and persisted preferences. Avoid speculative toggles and long paragraphs.

## 7. Seven approved mockup references

1. **01 — Home, devices found:** Home/Activity header, title/discovery state, grouped device list, drop target/Add files; no Send before recipient and files are ready.
2. **02 — Home, ready to send:** selected device has clear teal outline/check; file count/size and removable rows; bottom summary and primary Send.
3. **03 — Incoming request:** focused approval dialog with sender/device, file list/sizes, destination, Reject and Accept.
4. **04 — Activity:** real in-progress progress; finished items distinguish Received, Submitted, Failed; contextual Open folder/Retry.
5. **05 — Settings:** compact dialog with Receiving, Sharing methods, Support, About.
6. **06 — Compact window:** one-column content, selected device/files visible, Send reachable, Home/Activity at bottom.
7. **07 — No devices:** calm actionable discovery empty state with Scan again; file selection remains possible.

### Styling rules
- Use semantic GTK/libadwaita roles and support system light/dark; mockups show dark direction, not dark-only.
- Deep neutral base, subtly raised grouped surfaces, restrained teal/mint accent.
- Clear typography hierarchy without oversized marketing text.
- Prefer spacing and tonal separation over a solid slab background, excessive borders, shadows, blur, or glow.
- Device rows form one coherent list, not unrelated floating cards.
- Selected state combines shape/border/check/icon treatment; not color alone.
- Status colors are semantic only: success, warning/submitted, error.
- Hover, focus, pressed, selected, disabled states stay consistent; avoid the unwanted bright white hover ring.
- Use native GTK4/libadwaita controls and accessibility semantics.
- Respect text scaling, localization, keyboard navigation, reduced motion, and window height.

## 8. Adaptive behavior

- **Expanded:** centered content with sensible maximum width; do not stretch lists. Use secondary pane only when it improves a real task.
- **Medium:** one primary column with clear hierarchy and visible actions.
- **Compact:** single column and bottom navigation; stack content/metadata; no horizontal overflow.
- **Short height:** keep Send reachable without hiding content.
- Long device names, large file counts, long filenames, translations, and larger text must not clip actions.
- Derive breakpoints from actual GTK content measurements; do not copy Android breakpoints mechanically.

## 9. Architecture boundaries

The current UI orchestration in src/ui/mod.rs is large and shares mutable widget state. Refactor incrementally; do not create another monolithic function or attempt an all-at-once rewrite.

Target direction:
- src/ui/mod.rs: app shell, navigation, lifecycle, coordination.
- src/ui/state.rs or equivalent: explicit UI state and update/event ownership, introduced incrementally.
- src/ui/pages/home.rs: device discovery presentation and Home composition.
- src/ui/pages/activity.rs: incoming approvals and session activity.
- src/ui/pages/settings.rs: Settings content/dialog.
- src/ui/components/: reusable device row, file row, transfer row, status and empty-state components.

Keep protocol-specific semantics in backend adapters. Shared UI models retain backend identity and evidence. Keep GTK presentation out of backend modules. Preserve Quick Share and Valent behavior while reorganizing presentation.

## 10. Backend truth and safety

- Quick Share currently supports outbound sends with byte progress and terminal states, plus inbound requests requiring explicit approval. Receive flow still needs live-device validation.
- Valent currently supports discovery and outbound submission through the tested D-Bus interface; it exposes no transfer progress or completion. Display submitted-only status.
- Pairing/trust semantics are backend-specific.
- Persistent history, cancellation, resume, and alternative router-free transport must not be presented as implemented unless separately implemented and verified.
- Never overwrite received files; preserve safe receive/finalization behavior.
- Validate notifications, request queuing, dismissal semantics against actual backend events and GNOME behavior.

## 11. Implementation phases

- [x] **Phase 0 — Record decisions:** update UI_UX_REDESIGN.md, this plan, and README navigation summary; mark old four-destination decision superseded.
- [x] **Phase 1 — Shell and Home structure:** replace four destinations with Home/Activity; move Settings behind header menu; combine Nearby and Share composer while preserving the existing send path.
- [~] **Phase 2 — Home state/composer (in progress):** file-first/device-first flows, persistent recipient selection, reachable-device gating, file removal, and responsive Send summary. Native GTK file-list drag-and-drop is now wired to the same append/deduplicate/render path as the chooser; it accepts local regular files only. CI and manual GNOME drag/drop validation are still pending.
- [x] **Phase 3 — Activity consolidation:** one Activity destination now contains incoming approvals and session transfer activity; History was removed because durable persistence is not implemented. Continue visual cleanup in Phase 6.
- [~] **Phase 4 — Incoming attention (partial):** global in-app banner and GNOME notification announce requests; Activity contains explicit Accept/Reject controls; request rows show backend, sender, file count/names, and total size when available. Pending requests cannot be dismissed from the UI. Incoming requests are held in an arrival-ordered in-memory queue; duplicate events refresh metadata in place rather than moving an older request behind newer ones. GNOME notification activation opens Activity, where the full pending queue and request-specific Accept/Reject actions are shown. Approval decisions for the same backend are serialized FIFO; duplicate clicks for a queued or in-flight transfer are ignored, while the controls remain available for retry if another backend operation temporarily owns the adapter. Retry actions now retain their saved request details until the adapter is successfully acquired, so a temporarily busy backend does not consume the retry. A dedicated approval dialog and live GNOME notification validation remain outstanding.
- [x] **Phase 5 — Settings dialog:** implemented as a focused PreferencesWindow with receiving-folder selection/open action, backend capability information, diagnostics controls, About details, and persisted help-text/log-verbosity preferences. Remaining visual refinement belongs to Phase 6.
- [ ] **Phase 6 — Visual/adaptive polish:** mockup hierarchy, tonal surfaces, compact layout, keyboard/focus, text scaling, light/dark, short-height behavior.
- [ ] **Phase 7 — Verification:** formatting, locked check/tests and CI; manual Fedora/GNOME and real Android Quick Share send/receive.

## 12. Acceptance checklist

### Home
- [ ] Add files before selecting a device.
- [ ] Add files while scanning and with zero discovered devices.
- [ ] Select device before/after files.
- [x] Selected recipient remains in application state during discovery refresh; Send is disabled until reachability is confirmed again.
- [x] Selected-row styling is restored after a discovery redraw.
- [ ] Offline/disappeared recipient disables Send without discarding files.
- [ ] File removal, duplicates, large files, inaccessible/vanished files handled.
- [ ] Send requires explicit action and valid recipient/files.
- [x] Native file-list drop target appends local files through the shared composer path; folders/remote URIs are ignored and duplicate paths are not added. Manual Fedora/GNOME validation remains pending.

### Incoming
- [ ] Request visible while on Home and Activity.
- [x] Multiple requests queued in arrival order; duplicate events refresh in place.
- [x] New incoming requests reveal a global in-app banner and send a GNOME notification.
- [x] Accept/Reject callbacks capture the corresponding backend and transfer IDs for each request row; decisions are serialized per backend and duplicate decisions for the same transfer are blocked while queued/in flight.
- [ ] Dismiss/re-entry semantics clear.
- [x] Notification activation opens Activity with the pending-request queue; the request remains individually addressable by its ID.
- [ ] Destination/file details accurate.
- [ ] Received only after successful finalization.

### Activity
- [ ] Pending approvals, active work, finished outcomes in one place.
- [ ] Progress only when supplied by backend.
- [ ] Valent remains Submitted.
- [ ] Failures/retry actions capability- and source-gated.
- [ ] Session-only retention explicit.

### Settings and shell
- [ ] Home/Activity only persistent destinations.
- [x] Settings reachable from header menu.
- [x] Settings includes a persistent Show help text preference; disabling it hides page-level explanatory descriptions.
- [ ] No duplicate navigation.
- [ ] No horizontal overflow at compact widths.
- [ ] Send reachable at short heights.
- [ ] Keyboard focus and screen-reader labels meaningful.

### Engineering
- [ ] cargo fmt --check
- [ ] cargo check --locked
- [ ] cargo test --locked
- [ ] Existing CI checks pass.
- [ ] Manual Fedora GNOME visual/backend validation completed.
- [ ] Verify Quick Share mDNS advertisement is present immediately after startup and visible from an Android phone (issue [#57](https://github.com/SakibShahariar/Viloja/issues/57)); source-level startup registration fix is committed, live-device validation remains pending.
- [ ] Verify Android-to-Fedora transfer with firewalld enabled in the active Wi-Fi zone; document only narrowly scoped firewall requirements.
- [x] Home workspace composition is isolated in `src/ui/pages/home.rs`; app/backend state remains owned by the coordinator.
- [ ] No speculative protocol behavior introduced.

## 13. Decision log

- **DD-001 — Platform guidelines are inputs, not a ceiling.** Retain native GTK accessibility/interaction while establishing Viloja's visual language.
- **DD-002 — Two persistent destinations.** Home and Activity only. Settings is a header-menu dialog; no separate History destination until persistence exists. Supersedes the earlier four-destination proposal.
- **DD-003 — Honest transfer semantics.** Display only states/progress supported by the selected backend.
- **DD-004 — Adaptive by available window.** Base composition on actual window space, not device category.
- **DD-005 — AI skills are review aids.** UX methods may inform critique; do not import framework-specific code or arbitrary scripts.
- **DD-006 — One combined Home workflow.** Device selection and file composition coexist; users may start with either.
- **DD-007 — Incoming requests are global attention items.** Surface them regardless of current page without stealing focus or losing queued requests.
- **DD-008 — Activity is session-only for now.** Do not imply durable history until persistence exists.
- **DD-009 — Incremental architecture refactor.** Decompose UI orchestration into page/state/component modules without a risky rewrite.

### Settings persistence follow-up
- [x] Download-folder changes persist before runtime state changes; persistence failures leave the previous folder active and are surfaced by Settings.
