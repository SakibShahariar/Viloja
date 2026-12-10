# Commit CI Audit Ledger

Persistent repository-specific record of commit-level CI checks and red-cross investigations.

## How to use this ledger

1. Read this file before auditing commit checks.
2. Check only commits newer than the checkpoint, plus older **red**, **pending**, or explicitly unresolved entries.
3. Record exact commit SHAs and observed results; never infer from missing badges or empty API responses.
4. Preserve failures and append diagnosis, fix, rerun, and final-outcome evidence.
5. Advance the checkpoint only after reviewing the range; carry unresolved entries forward.

## Result meanings

| Result | Meaning |
|---|---|
| **green** | Completed successful check/run directly observed. |
| **red** | Completed failing check/run directly observed. |
| **pending** | Check/run exists but is unfinished. |
| **unavailable** | Available evidence did not expose a result; not a pass or failure. |
| **not applicable** | Workflow configuration confirms no relevant check is triggered. |

## Checkpoint

- Repository: `SakibShahariar/Viloja`
- Default branch: `main`
- Checkpoint SHA: `7dede1e8f1f3f29c44ddd0c87ad4a604aea22817`
- Initialized: 2026-11-02
- Baseline: latest branch tip queried through combined commit-status endpoint; empty status list recorded as **unavailable**, not green/red. Older history was not retroactively audited during setup.
- Next session: review commits after `7dede1e8f1f3f29c44ddd0c87ad4a604aea22817`. Home/Activity redesign, settings persistence, and cancellation wiring through this checkpoint have completed green CI.

## Initial baseline

| Commit SHA | Subject | CI result | Checked | Follow-up |
|---|---|---|---|---|
| `b3bcaef93d7dc12224fd604d6f8d59289f9a8ddf` | Default-branch tip at ledger initialization | unavailable | 2026-11-02 | Combined status lookup returned no entries. Revisit if new run or visible failure evidence appears. |

## Red-cross investigation log

Initial setup had no confirmed red result. The incremental review below records later red runs, their causes, fixes, and verified green descendants.

### Failure record template

- Commit SHA:
- Commit subject:
- First observed (date):
- Workflow / run URL:
- Failed job / step:
- Failure summary:
- Classification: regression / pre-existing / inconclusive
- Fix commit(s):
- Rerun attempt(s) and result:
- Final verified outcome:
- Remaining follow-up:

## Session history

| Date | Reviewed range / checkpoint | Result summary |
|---|---|---|
| 2026-11-02 | Initial checkpoint: `b3bcaef93d7dc12224fd604d6f8d59289f9a8ddf` | Latest commit queried; empty status response recorded as unavailable. Earlier history not retroactively audited. |
| 2026-12-09 | Incremental review through `6cb6e9b4cdd9ea53caf32adb698f8f8338251801` | Reviewed all 17 commits after the prior checkpoint. Two compile regressions and a yanked serde lockfile failure were investigated and corrected; final descendant CI passed all checks and 62 tests. |
| 2026-12-09 | UI redesign foundation and interaction pass through `406ada0c5245a85c95faf95961d7a01548c2a8ea` | Reviewed all commits after the `56ef661` checkpoint. Two sequential-edit compile failures were diagnosed and fixed by the following commits; all final descendants passed cargo check, metadata validation, cargo-deny, and 63/63 tests. |
| 2026-12-09 | Nearby discovery refinement through `128c62c5878ddd3955717f24ef4f60efe367fe15` | Reachable-first ordering, live discovery feedback, and updated empty-state guidance passed cargo check, metadata validation, cargo-deny, and all 64 Rust tests. |
| 2026-12-09 | Transfers activity refinement through `c81d08252c592afa1483c0beb53396bd63648592` | Animated activity state, byte-aware progress summaries, and incoming action hierarchy passed cargo check, metadata validation, cargo-deny, and all 65 Rust tests. |
| 2026-12-09 | Settings capability summaries through `232b6e6832b6851fad33817050e9bb291efdb979` | Expandable per-backend capability details and compact summaries passed cargo check, metadata validation, cargo-deny, and all 66 Rust tests. |
| 2026-12-09 | Settings capability summaries through `232b6e6832b6851fad33817050e9bb291efdb979` | Expandable per-backend capability details and compact summaries passed cargo check, metadata validation, cargo-deny, and all 66 Rust tests. |


## Incremental audit: 2026-11-04

Reviewed the range after the previous checkpoint through `cb43463328feb0706466308595391b6fc5f401b9`. Every commit in this range has a completed successful Rust CI run.

| Commit SHA | Subject | CI result | Workflow run |
|---|---|---|---|
| `4263cda729e2dcd96bebe2b7deed6e15d875518a` | docs: add persistent commit CI audit ledger | green | [41456803288](https://github.com/SakibShahariar/Viloja/actions/runs/41456803288) |
| `77cb34cdfdb32f1ff0f0a02ea656b2cfb4b67eb5` | docs: document incremental commit CI auditing | green | [41456810696](https://github.com/SakibShahariar/Viloja/actions/runs/41456810696) |
| `d2c40f67870b4bf474a5a3a53e8954c42beef344` | docs: define issue triage categories | green | [41573542782](https://github.com/SakibShahariar/Viloja/actions/runs/41573542782) |
| `cb43463328feb0706466308595391b6fc5f401b9` | docs(agents): define administrative commit hygiene | green | [41597839910](https://github.com/SakibShahariar/Viloja/actions/runs/41597839910) |

### Resolved historical red runs

- Commit `8fab1d664fe72d79d05be1de227820d939fa6e1a`, run [41306883921](https://github.com/SakibShahariar/Viloja/actions/runs/41306883921): a backend fake test incorrectly expected a device to be reachable after a simulated disconnect and restart. Commit `157f7a9501839887e1cef35af892fde8699ef0b5` corrected the assertion; run [41306921374](https://github.com/SakibShahariar/Viloja/actions/runs/41306921374) passed.
- Commit `30f2bf68642e5fa82f7b963fdbdc0a1c6800bac0`, run [41307310826](https://github.com/SakibShahariar/Viloja/actions/runs/41307310826): compilation used the wrong type for Gio signal subscription IDs. Commit `277f7be82a232fad20c6398c6c7496938b759803` corrected the stored type to `gio::SignalSubscriptionId`; run [41308393587](https://github.com/SakibShahariar/Viloja/actions/runs/41308393587) passed.

Both failures were investigated from their job logs and their fixes were verified by later successful runs. No unresolved red or pending run remains in the reviewed range.


### Async backend contract follow-up

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `95fefa4a6fd20a1d16c9426e7f000b69331beb6f` | feat(backend): expose object-safe async operations (#7) | red | [41836829073](https://github.com/SakibShahariar/Viloja/actions/runs/41836829073) | Initial patch contained a malformed duplicate function boundary; Rust reported an unexpected closing delimiter. |
| `38f5edde4ac793923107b62a3c6db134ef500eea` | fix(backend): correct async contract test module (#7) | green | [41836990640](https://github.com/SakibShahariar/Viloja/actions/runs/41836990640) | Removed the malformed block and corrected the misplaced API documentation; cargo check, cargo-deny, and all 34 tests passed. |

The next checkpoint remains `38f5edde4ac793923107b62a3c6db134ef500eea`; review newer commits and their final CI results in the next incremental audit.


| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `7f1e23e55e653b4d3aea2a7997104d6404024094` | test(backend): verify async operation cancellation (#7) | green | [41837436067](https://github.com/SakibShahariar/Viloja/actions/runs/41837436067) | cargo check, cargo-deny, and all 35 Rust tests passed. |


| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `432760a9525b59fed4f7158a6c82babf71e8e49b` | feat(backend): add pairing operations to shared contract (#7) | green | [41837966329](https://github.com/SakibShahariar/Viloja/actions/runs/41837966329) | Added async pair/unpair operations and device update events; cargo check, cargo-deny, and all 36 Rust tests passed. |


| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `1446db7e3de1a7b41d95b9da4f6cba6722c2aa37` | test(backend): cover unsupported pairing capability (#7) | green | [41838512434](https://github.com/SakibShahariar/Viloja/actions/runs/41838512434) | cargo check, cargo-deny, and all 37 Rust tests passed. |


### Typed backend error model

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `a3659eb99bb24dc7265659d616779e9ed7a1304e` | feat(backend): add typed safe error guidance (#18) | red | [41839210100](https://github.com/SakibShahariar/Viloja/actions/runs/41839210100) | Two remaining fake-backend error literals were not migrated to the new typed constructor. |
| `186fedf1b7573a569b3091b0fc25361362b53c06` | fix(backend): complete typed error migration (#18) | green | [41839357369](https://github.com/SakibShahariar/Viloja/actions/runs/41839357369) | Completed the remaining constructors; cargo check, cargo-deny, and all 38 Rust tests passed. |


| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `f0ea148f90b602890d4a97940908c5142fe29f3f` | test(backend): cover all safe error categories (#18) | green | [41839812449](https://github.com/SakibShahariar/Viloja/actions/runs/41839812449) | cargo check, cargo-deny, and all 38 Rust tests passed; verified fixed user messages do not expose raw details. |


| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `3ab307e5a8cb3af776e4cff6bee00dae2251e6c0` | docs(security): record typed backend error privacy boundary (#18) | green | [41840304968](https://github.com/SakibShahariar/Viloja/actions/runs/41840304968) | cargo check, cargo-deny, and all 38 Rust tests passed. |


### Privacy-safe discovery errors

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `b8a41cf7c62d8e94fd6472447b5cde3cfc14364c` | fix(privacy): hide raw Valent errors and device IDs (#18) | green | [41842032602](https://github.com/SakibShahariar/Viloja/actions/runs/41842032602) | cargo check, cargo-deny, and all 38 Rust tests passed. Raw D-Bus errors and device IDs are no longer exposed in discovery UI. |


### Incremental audit: 2026-11-04 (Valent extraction)

Reviewed commits after checkpoint `b8a41cf7c62d8e94fd6472447b5cde3cfc14364c` through `462e0968aea18e26b3cdfe9c86e101e11e2f0f15`.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `6301411a8452b26a067e55d0fcd3a8422dc930b8` | chore: remove unused D-Bus error binding (#18) | green | [41842589086](https://github.com/SakibShahariar/Viloja/actions/runs/41842589086) | cargo check, cargo-deny, and Rust tests completed successfully. |
| `30105f12936ecb9ff87a2e29c01ff1e191e59bbe` | refactor(valent): isolate discovery protocol model (#7) | red | [41851578423](https://github.com/SakibShahariar/Viloja/actions/runs/41851578423) | First extraction attempt left Valent constants private to the child module and retained an unused import. Cargo check failed with four E0603 errors. |
| `6007d22890d133237f0d574ea901a2993e892cab` | fix(valent): expose protocol constants to app layer (#7) | green | [41851761633](https://github.com/SakibShahariar/Viloja/actions/runs/41851761633) | Made protocol constants crate-visible and removed the unused import; cargo check, cargo-deny, and all 38 tests passed. This resolves the previous commit's compile regression. |
| `462e0968aea18e26b3cdfe9c86e101e11e2f0f15` | refactor(valent): move ObjectManager query behind adapter module (#7) | green | [41852357635](https://github.com/SakibShahariar/Viloja/actions/runs/41852357635) | Moved the ObjectManager method call into the Valent module; cargo check, cargo-deny, and all 38 tests passed. |

The extraction is still incomplete: D-Bus session-bus acquisition, signal subscriptions, and name watching are being moved behind the Valent module; the GTK frontend must ultimately consume the shared `SharingBackend` contract. No issue acceptance checkbox is marked complete yet.

- Checkpoint: `462e0968aea18e26b3cdfe9c86e101e11e2f0f15`
- Unresolved red entries in this reviewed range: `30105f12936ecb9ff87a2e29c01ff1e191e59bbe` (corrected by `6007d22890d133237f0d574ea901a2993e892cab`).


### Incremental audit: 2026-11-04 (Valent D-Bus boundary)

Reviewed commits after checkpoint `462e0968aea18e26b3cdfe9c86e101e11e2f0f15` through `644f438425f87e3e0dd4682a983392e2a9fae215`.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `4719abf7da0b617f7fb3d7183591fd175a08ad16` | refactor(valent): isolate D-Bus discovery plumbing (#7) | red | [41853180871](https://github.com/SakibShahariar/Viloja/actions/runs/41853180871) | Unresolved signal-cleanup helper in GTK code and incorrect watcher-handle type. |
| `22503fb859a2a7247e053a9ab779a41d0c74aa28` | fix(valent): route cleanup through adapter module (#7) | red | [41853355659](https://github.com/SakibShahariar/Viloja/actions/runs/41853355659) | Close-handler cleanup remained unresolved; watcher handle still used mismatched GIO types. |
| `ce8ec8bed0d5a0c371f93d254dda565c40f807c3` | fix(valent): complete signal cleanup migration (#7) | red | [41853468384](https://github.com/SakibShahariar/Viloja/actions/runs/41853468384) | Cleanup/imports were corrected, but watcher-handle types still did not match GIO. |
| `ecd3f4441fddef043060ea836f03c2d21449657d` | fix(valent): use the D-Bus watcher identifier type (#7) | red | [41853619669](https://github.com/SakibShahariar/Viloja/actions/runs/41853619669) | The watcher identifier is not publicly nameable through `gio::WatcherId`; unwatch and stored-handle types remained incompatible. |
| `d9dd0ede63caa2e5e7ec1c549ac82d9651f2b453` | fix(valent): wrap the D-Bus watcher handle type (#7) | red | [41853959087](https://github.com/SakibShahariar/Viloja/actions/runs/41853959087) | First wrapper attempt had a mismatched closing delimiter and incomplete unwatch conversion. |
| `5a199b187cd42218e1b29146b57c562b2eb8846b` | fix(valent): pass the wrapped watcher handle to GIO (#7) | red | [41854043568](https://github.com/SakibShahariar/Viloja/actions/runs/41854043568) | The underlying watcher type is inside a private GIO module and cannot be named by this crate. |
| `644f438425f87e3e0dd4682a983392e2a9fae215` | fix(valent): hide the private GIO watcher handle (#7) | green | [41854318284](https://github.com/SakibShahariar/Viloja/actions/runs/41854318284) | Wrapped the opaque watcher ID in a one-shot unwatch closure; cargo check, cargo-deny, and all 38 Rust tests passed. |

#### Resolved CI regressions

All red entries in this range were regressions introduced during the D-Bus boundary extraction. The successive fixes corrected the GTK cleanup references, moved the watcher handle behind a closure so the private GIO type is never named, and closed the watcher through that wrapper. Commit `644f438425f87e3e0dd4682a983392e2a9fae215` is the final correction; its associated run completed successfully with 38/38 tests. No red result remains unresolved in this range.

- Checkpoint: `644f438425f87e3e0dd4682a983392e2a9fae215`


### Incremental audit: 2026-11-04 (adapter boundary documentation)

Reviewed commit `a573874643d160008f1e6b31ef6d6c4f7ac22552` after the previous checkpoint.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `a573874643d160008f1e6b31ef6d6c4f7ac22552` | docs(architecture): record Valent adapter boundary (#7) | green | [41855215011](https://github.com/SakibShahariar/Viloja/actions/runs/41855215011) | The cargo-check job completed successfully: Rust check, cargo-deny, and 38/38 tests passed. The commit documents that GTK still orchestrates discovery through Valent-specific helpers and the shared `SharingBackend` contract is not yet wired into the frontend. |

- Checkpoint: `a573874643d160008f1e6b31ef6d6c4f7ac22552`
- Unresolved red entries in this reviewed range: none.


### Incremental audit: 2026-11-04 (shared device contract)

Reviewed every commit after checkpoint `a573874643d160008f1e6b31ef6d6c4f7ac22552` through `fdc2a17bfc1925ff242b17ea90eeff234152d349`. Push-triggered Rust CI runs were queried by exact head SHA; results below are the completed run conclusions.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `69d6dd0eba269aba14f473abe2f69a7de6e9ced8` | docs(maintenance): record adapter boundary CI verification | green | [41862409662](https://github.com/SakibShahariar/Viloja/actions/runs/41862409662) | Completed successfully. |
| `1b98c69e1ed89e940b8ed17cf233d55575c4fced` | chore(license): adopt GPL-3.0-or-later (#38) | green | [41862972264](https://github.com/SakibShahariar/Viloja/actions/runs/41862972264) | Completed successfully. |
| `ecc726b1328f337e0f94ba2b5d2a471e9c2fcef2` | docs(readme): identify GPL-3.0-or-later license (#38) | green | [41862979658](https://github.com/SakibShahariar/Viloja/actions/runs/41862979658) | Completed successfully. |
| `600abbf9888e1c8a16d24985f6080963d75cae06` | chore(cargo): declare GPL-3.0-or-later metadata (#38) | green | [41862986025](https://github.com/SakibShahariar/Viloja/actions/runs/41862986025) | Completed successfully. |
| `057fe365470ba248a0464b7038d484aabe0b3098` | docs(maintenance): record project GPL license (#38) | green | [41862993746](https://github.com/SakibShahariar/Viloja/actions/runs/41862993746) | Completed successfully. |
| `12ce3835c960286905df461880970cf9e8f766c9` | docs(agents): enforce evidence-based acceptance criteria | green | [41863813814](https://github.com/SakibShahariar/Viloja/actions/runs/41863813814) | Completed successfully. |
| `d478354fd90b3c41cae41ad76797b63aa900a44b` | feat(valent): map discovery into backend contract (#7) | red | [41874616019](https://github.com/SakibShahariar/Viloja/actions/runs/41874616019) | Cargo check rejected a misplaced derive attribute applied to a constant. Corrected by the following commit; failure details were inspected from the job log. |
| `1794a7e3e13adc1c1d8349445ba4b9fdd859edfb` | fix(valent): keep device metadata derive on its type (#7) | green | [41874670943](https://github.com/SakibShahariar/Viloja/actions/runs/41874670943) | cargo check, cargo-deny, and all 42 Rust tests passed. |
| `fdc2a17bfc1925ff242b17ea90eeff234152d349` | refactor(ui): render shared backend device models (#7) | green | [41874987009](https://github.com/SakibShahariar/Viloja/actions/runs/41874987009) | cargo check, cargo-deny, and all 42 Rust tests passed. GTK discovery rows and selection pruning now consume the shared `backend::Device` model; Valent still owns discovery orchestration. |

#### Resolved CI regression

The only red run in this range was introduced by `d478354fd90b3c41cae41ad76797b63aa900a44b`. Its `#[derive(Debug, Clone)]` attribute was accidentally left above the new backend identifier constant instead of the `ValentDeviceInfo` struct. Commit `1794a7e3e13adc1c1d8349445ba4b9fdd859edfb` moved the derive attribute back to the struct; the associated run passed cargo check, cargo-deny, and 42/42 tests. The subsequent UI model migration also passed all checks and tests.

- Checkpoint: `fdc2a17bfc1925ff242b17ea90eeff234152d349`
- Unresolved red or pending entries in this reviewed range: none.


### Incremental audit: 2026-11-04 (snapshot-driven capability presentation)

Reviewed commit `0deef819c6de7f21562debb59f3fa6377d288224` after the previous checkpoint.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `0deef819c6de7f21562debb59f3fa6377d288224` | refactor(ui): derive capabilities from backend snapshot (#8) | green | [41875662617](https://github.com/SakibShahariar/Viloja/actions/runs/41875662617) | cargo check, cargo-deny, and all 42 Rust tests passed. Capability presentation now derives from the shared backend snapshot. |

- Checkpoint: `0deef819c6de7f21562debb59f3fa6377d288224`
- Unresolved red or pending entries in this reviewed range: none.


### Incremental audit: 2026-11-04 (Valent shared adapter)

Reviewed commits after checkpoint `0deef819c6de7f21562debb59f3fa6377d288224` through `5c1360941402e769ae99ae7a9010aed43cca49ad`.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `4556361708da56e39ebc5e7eaf39282699615853` | feat(valent): implement shared discovery backend adapter (#7) | red | [41876227590](https://github.com/SakibShahariar/Viloja/actions/runs/41876227590) | Cargo check found the D-Bus connection was moved into the refresh closure and then borrowed for signal subscription. |
| `025f32b13859c991132d8fe36b22b528c322e591` | fix(valent): pass borrowed D-Bus reply type (#7) | red | [41876279265](https://github.com/SakibShahariar/Viloja/actions/runs/41876279265) | The reply type borrow was corrected, but the connection was still moved into the closure; the same E0382 remained. |
| `5c1360941402e769ae99ae7a9010aed43cca49ad` | fix(valent): retain connection for signal subscriptions (#7) | green | [41876486509](https://github.com/SakibShahariar/Viloja/actions/runs/41876486509) | cargo check, cargo-deny, and all 45 Rust tests passed. The refresh closure now owns a cloned connection while the adapter retains the original for subscriptions. |

#### Resolved CI regressions

Both red runs were caused by the refresh closure taking ownership of the same connection later needed to register signal subscriptions. The final correction retains a separate cloned connection for the callback and borrows the original for subscription setup. The final run passed all checks and 45/45 tests.

- Checkpoint: `5c1360941402e769ae99ae7a9010aed43cca49ad`
- Unresolved red or pending entries in this reviewed range: none.


### Incremental audit: 2026-11-24 (pairing state and generic backend snapshots)

Reviewed all 15 commits after checkpoint `5c1360941402e769ae99ae7a9010aed43cca49ad` through `70bcb1e651b3102c931bcf72240f4d4e54a475a1`. Push-triggered Rust CI runs were queried by exact head SHA; results below are the observed completed conclusions. Test counts come from the `Run Rust tests` step in each run's log.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `115619a26a636663a0dc1cd969d8a4de2847b3f5` | refactor(ui): consume backend events through shared contract (#7) | green | [41877100050](https://github.com/SakibShahariar/Viloja/actions/runs/41877100050) | Cargo check, cargo-deny, and 38/38 tests passed. |
| `75fd7157f4535671248b691998f48e3431fe5770` | feat(backend): preserve device pairing request states (#7) | red | [41877461738](https://github.com/SakibShahariar/Viloja/actions/runs/41877461738) | Cargo check failed: `backend::Device` had no `pairing_state` field (E0560/E0609). Fixed by `d383872`. |
| `d383872635b75bdc8929dbbb7067428b45c02da9` | fix(backend): add pairing state to device contract (#7) | green | [41877492469](https://github.com/SakibShahariar/Viloja/actions/runs/41877492469) | Cargo check, cargo-deny, and 39/39 tests passed. |
| `4470b73b6e8d6f975204daa7fd74bc71b6f632a9` | test(ui): cover shared pairing state labels (#7) | green | [41880022450](https://github.com/SakibShahariar/Viloja/actions/runs/41880022450) | Cargo check, cargo-deny, and 40/40 tests passed. |
| `ab6dc151c2e43a69b4a77e0930a88e8e67c42036` | feat(backend): add generic backend snapshot registry (#8) | green | [41880189058](https://github.com/SakibShahariar/Viloja/actions/runs/41880189058) | Cargo check, cargo-deny, and 40/40 tests passed. |
| `d696083705c16ddca864a10be8dafa613663be7e` | refactor(ui): render registered backend snapshots generically (#8) | green | [41880225703](https://github.com/SakibShahariar/Viloja/actions/runs/41880225703) | Cargo check, cargo-deny, and 40/40 tests passed. |
| `7a048b99665e08ae0447d9abbaef12c001fc566e` | test(backend): cover generic snapshot registry (#8) | green | [41880259153](https://github.com/SakibShahariar/Viloja/actions/runs/41880259153) | Cargo check, cargo-deny, and 42/42 tests passed. |
| `1c4fbc723b69b2684d0be50a96c93126583f1567` | feat(ui): refresh registered backend availability (#8) | red | [41880312657](https://github.com/SakibShahariar/Viloja/actions/runs/41880312657) | Cargo check failed: `settings_backend_cards` used before declaration (E0425). Fixed by `4be330b`. |
| `dbb7a733c5a1f44c1a7b585f59c950d3619c0737` | fix(ui): borrow backend availability state (#8) | red | [41880336420](https://github.com/SakibShahariar/Viloja/actions/runs/41880336420) | Same E0425 remained; `settings_backend_cards` still out of scope. |
| `d145bc89b61ee28736aaa905e6f55e3895d35e03` | feat(backend): publish snapshot change events (#8) | red | [41880584979](https://github.com/SakibShahariar/Viloja/actions/runs/41880584979) | Same E0425 remained in the settings-card event handler. |
| `035797a6693e45b897abf71d67e5c5a778e4304f` | feat(valent): publish backend availability snapshots (#8) | red | [41880617736](https://github.com/SakibShahariar/Viloja/actions/runs/41880617736) | Same E0425 remained. |
| `314521420c7bacbd6a4b50fba90d4049e8156e12` | refactor(ui): consume generic backend snapshot events (#8) | red | [41880773207](https://github.com/SakibShahariar/Viloja/actions/runs/41880773207) | Same E0425 remained. |
| `4be330b4be6c73e7110a0ba47dcc79860c3c49a6` | fix(ui): initialize settings backend cards before event polling (#8) | green | [41880943253](https://github.com/SakibShahariar/Viloja/actions/runs/41880943253) | Cargo check, cargo-deny, and 42/42 tests passed. |
| `6d24ab6cf5349b1e4416f13adffe5f303dff40ca` | test(valent): verify backend snapshot change events (#8) | green | [41881274516](https://github.com/SakibShahariar/Viloja/actions/runs/41881274516) | Cargo check, cargo-deny, and 43/43 tests passed. |
| `70bcb1e651b3102c931bcf72240f4d4e54a475a1` | docs: define staged universal sharing roadmap and neutral adapter naming | green | [42198517975](https://github.com/SakibShahariar/Viloja/actions/runs/42198517975) | Cargo check, cargo-deny, and 43/43 tests passed. |

#### Resolved CI regressions

Two distinct root causes were observed in this range, and both were corrected on the following green commit:

- `75fd715` introduced device pairing request states in the shared contract before `backend::Device` actually had a `pairing_state` field; `d383872` added the field and restored green.
- `1c4fbc7` introduced an event handler that referenced `settings_backend_cards` before that box was declared. Four follow-up commits (`dbb7a73`, `d145bc8`, `035797a`, `3145214`) carried the same E0425 until `4be330b` moved the settings-card initialization ahead of event polling and restored green. All five red runs were inspected from their failed job logs.

- Checkpoint: `70bcb1e651b3102c931bcf72240f4d4e54a475a1`
- Unresolved red or pending entries in this reviewed range: none.


### Incremental audit: 2026-12-08 (Quick Share receiver, transfer UX, and packaging)

Reviewed all **77 commits** after checkpoint `70bcb1e651b3102c931bcf72240f4d4e54a475a1` through current head `2fa77acfdef7e96dfe99b134295344af219375e7`. Exact head-SHA workflow runs were checked across the first two Actions-run pages.

Observed outcomes at review time: **55 green, 17 red, 4 pending, 1 unavailable**. The pending entries are recorded individually; superseded pending runs are not treated as green. Current-head run 48093017340 had not advanced beyond the GTK dependency-install step when this ledger was prepared.

| Date | Full commit SHA | Subject | Workflow run | Result | Notes |
|---|---|---|---|---|---|
| 2026-11-24 | `67eb1ff4e76ff6952d8553fe178018908a6fca32` | fix(ui): avoid RefCell borrows across await points | [45446104145](https://github.com/SakibShahariar/Viloja/actions/runs/45446104145) | **green** |  |
| 2026-11-24 | `76298a53688fa48b72c10eaba9183e83e99df021` | refactor(ui): build every section with libadwaita widgets | [45450745496](https://github.com/SakibShahariar/Viloja/actions/runs/45450745496) | **green** |  |
| 2026-11-24 | `d10c69f2815be93cda7d6601cad3371d4ed42e23` | feat(install): add user-local install script and README command | [45453193974](https://github.com/SakibShahariar/Viloja/actions/runs/45453193974) | **green** |  |
| 2026-11-24 | `8908abd5ac7c7bcaab3c4eeb668275a8f849e937` | feat(branding): add scalable app icon and install it | [45454462457](https://github.com/SakibShahariar/Viloja/actions/runs/45454462457) | **green** |  |
| 2026-11-29 | `bd3329b88f3d480b7580a66d7cbabe400c2b7fb1` | build: pin dependencies and correct license audit | — | **unavailable** | No matching workflow run was exposed; not treated as a pass. |
| 2026-11-29 | `f28b7ceca3f7cab4cf0856c8d55be951e93d2be9` | feat(packaging): add desktop, AppStream, and RPM metadata | [46253012340](https://github.com/SakibShahariar/Viloja/actions/runs/46253012340) | **green** |  |
| 2026-11-29 | `a2f91c50bb0431bdeed90915cd594588ad0bbcf6` | test(poc): add read-only Valent D-Bus probe and checklist | [46253809619](https://github.com/SakibShahariar/Viloja/actions/runs/46253809619) | **green** |  |
| 2026-11-29 | `bcc5d484f1d01b62930dccb215164579dfe964fb` | refactor(ui): select backends through neutral adapter factory (#7) | [46270540426](https://github.com/SakibShahariar/Viloja/actions/runs/46270540426) | **green** |  |
| 2026-11-29 | `f0ea3c593863b03e1912f13e653060407f6e8277` | fix(poc): prefer Valent well-known bus name and record probe evidence (#1) | [46272543283](https://github.com/SakibShahariar/Viloja/actions/runs/46272543283) | **green** |  |
| 2026-11-29 | `e64e69a29c2ea9849d868528092f2ca71654fa9a` | docs(poc): record verified Valent pairing and outbound transfer (#1) | [46274976834](https://github.com/SakibShahariar/Viloja/actions/runs/46274976834) | **green** |  |
| 2026-11-29 | `03bf0d1e42bbf747267bc48d22126c95333243d6` | feat(valent): implement verified outbound file sending (#13) | [46276879424](https://github.com/SakibShahariar/Viloja/actions/runs/46276879424) | **green** |  |
| 2026-11-29 | `49c22df210eb8ba040f5f3fa03d3a1efd95ca746` | feat(ui): add destination picker to Send files page (#13) | [46284201841](https://github.com/SakibShahariar/Viloja/actions/runs/46284201841) | **green** |  |
| 2026-11-29 | `c6b1557900e931543bacd0c8bdeadde9c181341d` | fix(ui): enable Send when either destination or files change (#13) | [46284898735](https://github.com/SakibShahariar/Viloja/actions/runs/46284898735) | **green** |  |
| 2026-11-29 | `80b3dc76adb9de149b05c20b14702fa2a90db552` | fix(valent): call share.uris directly with exact D-Bus parameters (#13) | [46286447491](https://github.com/SakibShahariar/Viloja/actions/runs/46286447491) | **green** |  |
| 2026-11-29 | `1e2abe0c6e6b3ffc95dc0cf33cc8743dc26016b5` | style(ui): reduce repeated limitation text and use empty states (#13) | [46286942790](https://github.com/SakibShahariar/Viloja/actions/runs/46286942790) | **green** |  |
| 2026-11-29 | `150df10d31a5ab4c74b9287dd199f40cb32b8bae` | docs(poc): record in-app send success and stuck-batch cancellation (#1) | [46289275335](https://github.com/SakibShahariar/Viloja/actions/runs/46289275335) | **green** |  |
| 2026-11-29 | `5e639cf06cbfdad3a963b40f76557c7d42df3446` | style(ui): use Adw rows instead of GTK text view and icon widgets | [46290516395](https://github.com/SakibShahariar/Viloja/actions/runs/46290516395) | **green** |  |
| 2026-11-29 | `bfa9f6852596db08545d71fc71d2c4e80940e1dd` | fix(ui): clear file selection after a submitted send (#13) | [46291568370](https://github.com/SakibShahariar/Viloja/actions/runs/46291568370) | **green** |  |
| 2026-11-29 | `fe3f0bae3614ee310ed607ea284cfab11b8761ab` | style(ui): hide empty icons in the header view switcher | [46292433458](https://github.com/SakibShahariar/Viloja/actions/runs/46292433458) | **green** |  |
| 2026-11-29 | `c089600ffec87d841da05220f1d9c9387f78b6bc` | style(ui): use labels-only inline view switcher in header | [46293737962](https://github.com/SakibShahariar/Viloja/actions/runs/46293737962) | **red** | See grouped red-cross investigation below. |
| 2026-11-29 | `7a73de66f3ca7a0f2e92e25e1d07aba01eba1ca4` | fix(ui): replace header switcher with text-only tabs | [46294475950](https://github.com/SakibShahariar/Viloja/actions/runs/46294475950) | **green** |  |
| 2026-11-29 | `d173428511a6a9d705201841741a84bb7a441ead` | style(ui): mark active tab with suggested-action for primary color | [46296338317](https://github.com/SakibShahariar/Viloja/actions/runs/46296338317) | **green** |  |
| 2026-11-30 | `e1a0830815b33e273d963feb5810a400f44b069f` | docs(poc): record inbound D-Bus observability finding (#1) | [46358957268](https://github.com/SakibShahariar/Viloja/actions/runs/46358957268) | **green** |  |
| 2026-11-30 | `d9f08aa29dc008d89ea476991c770a27865ebca6` | test(poc): add rquickshare harness with verified send and inbound approval (#2) | [46369644764](https://github.com/SakibShahariar/Viloja/actions/runs/46369644764) | **green** |  |
| 2026-11-30 | `beee70c0a434f01705ba71c5958b3b26d9f554b1` | test(poc): add reject/cancel controls and record cleanup blocker (#2) | [46371867256](https://github.com/SakibShahariar/Viloja/actions/runs/46371867256) | **green** |  |
| 2026-11-30 | `4ad2e354fd03ec4bf37ee2d1c1e9e4adcb718107` | test(poc): mitigate rqs partial-file cleanup and report upstream (#2) | [46404849392](https://github.com/SakibShahariar/Viloja/actions/runs/46404849392) | **green** |  |
| 2026-11-30 | `21c0002ce25c1753ec275632bf0fda0410d4beac` | docs(poc): record revalidated partial-file cleanup mitigation (#2) | [46406945180](https://github.com/SakibShahariar/Viloja/actions/runs/46406945180) | **green** |  |
| 2026-11-30 | `53187cff08e4da1f2f3932da6fbf581454f926af` | docs(deps): record rquickshare AGPL blocker and feature comparison (#2) | [46408859383](https://github.com/SakibShahariar/Viloja/actions/runs/46408859383) | **green** |  |
| 2026-11-30 | `76a38a14deba9400d6347a09e97ec78af450e8e0` | deps(poc): vendor patched rqs_lib without AGPL/MPL crates (#2) | [46412783105](https://github.com/SakibShahariar/Viloja/actions/runs/46412783105) | **green** |  |
| 2026-11-30 | `01b793b52b99b817a54821f32460864b8993ee74` | docs(poc): record disconnect/restart recovery and clean shutdown (#2) | [46417088494](https://github.com/SakibShahariar/Viloja/actions/runs/46417088494) | **green** |  |
| 2026-11-30 | `321d21ea0a64fe5f3032507772c539bce2366bba` | feat(quickshare): add independent outbound Quick Share adapter | [46419486560](https://github.com/SakibShahariar/Viloja/actions/runs/46419486560) | **red** | See grouped red-cross investigation below. |
| 2026-11-30 | `eb69e59ecb1d92413daf21d3de1635399d98fd1a` | fix(ci): install libdbus-1-dev for rqs_lib dependency | [46419925560](https://github.com/SakibShahariar/Viloja/actions/runs/46419925560) | **red** | See grouped red-cross investigation below. |
| 2026-11-30 | `43ee0c5ae8e98a5c52d528e30f0bb56afa2f9aab` | fix(deny): use cargo-deny crate@version exception syntax | [46420393053](https://github.com/SakibShahariar/Viloja/actions/runs/46420393053) | **red** | See grouped red-cross investigation below. |
| 2026-11-30 | `0cd19b1ce9026dc54ee99ebe2f14d4f79d1da9f2` | fix(deps): satisfy cargo-deny for the Quick Share adapter | [46421549305](https://github.com/SakibShahariar/Viloja/actions/runs/46421549305) | **red** | See grouped red-cross investigation below. |
| 2026-11-30 | `6f8c033761c49e0afe962fd580fb647654289a9c` | fix(deny): remove unsupported advisory expiry key | [46422005399](https://github.com/SakibShahariar/Viloja/actions/runs/46422005399) | **green** |  |
| 2026-11-30 | `c80d2ad6713b5d812bca4e9a22322cdb48f0d54f` | fix(ui): make capability pairing text backend-neutral | [46423366738](https://github.com/SakibShahariar/Viloja/actions/runs/46423366738) | **green** |  |
| 2026-11-30 | `9ee637d7974341556a8740ea4aded4846129e1a4` | refactor(ui): start all backends and route sends by backend id | [46427442547](https://github.com/SakibShahariar/Viloja/actions/runs/46427442547) | **green** |  |
| 2026-11-30 | `7834aeb93de2cbd03bb1f965c0d0439e37e6ff18` | feat(ui): label device rows with discovering backend | [46435139501](https://github.com/SakibShahariar/Viloja/actions/runs/46435139501) | **green** |  |
| 2026-11-30 | `28a429b92fc957096b8ac11175b6368b3cb92195` | docs: record in-app Quick Share send verification | [46436433726](https://github.com/SakibShahariar/Viloja/actions/runs/46436433726) | **green** |  |
| 2026-11-30 | `8ab3e56825f79b1e7efe14fe97de27829bf267a2` | feat(ui): add in-page device picker to Send files | [46441423858](https://github.com/SakibShahariar/Viloja/actions/runs/46441423858) | **green** |  |
| 2026-11-30 | `4554e255f99a9c7d07918eb885753b6e6ca652ac` | fix(quickshare): use address when endpoint name is missing | [46443113521](https://github.com/SakibShahariar/Viloja/actions/runs/46443113521) | **green** |  |
| 2026-11-30 | `a6bf2a6705b7737d918a5202f163d7d5d1c744a9` | style(ui): show backend in device row title | [46444129060](https://github.com/SakibShahariar/Viloja/actions/runs/46444129060) | **green** |  |
| 2026-11-30 | `2a94690501ca0bdf30c1a309f00359e7e0a0ddd4` | feat(ui): show spinner while a send request is submitted | [46446819930](https://github.com/SakibShahariar/Viloja/actions/runs/46446819930) | **green** |  |
| 2026-11-30 | `2d2d67ef1019e0f7127c2290f96f68ded7da770a` | feat(quickshare): show real transfer progress in the UI | [46452628163](https://github.com/SakibShahariar/Viloja/actions/runs/46452628163) | **green** |  |
| 2026-12-01 | `d6623a28d13b3e9f7970c2e33230b6d0560a8efe` | refactor(ui): make Send files a single transfer workspace | [46576937684](https://github.com/SakibShahariar/Viloja/actions/runs/46576937684) | **green** |  |
| 2026-12-02 | `78fd0ebfb49d9ae07f631e90de66c89a5e957587` | refactor(ui): rebuild Send files as a transfer workspace | [46809759782](https://github.com/SakibShahariar/Viloja/actions/runs/46809759782) | **green** |  |
| 2026-12-02 | `1a8fcc14ea06bae6e14f0c9c61e1a597ed0d3480` | refactor(ui): turn Nearby into a clean scanner view | [46818733750](https://github.com/SakibShahariar/Viloja/actions/runs/46818733750) | **green** |  |
| 2026-12-03 | `006320882dffe8473712b81a3c2914418f4b86f6` | docs(ui): add UI/UX redesign brief | [47144377782](https://github.com/SakibShahariar/Viloja/actions/runs/47144377782) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `781bf9ca7b6586cfcb4df7b004df71e09f6e03a2` | docs(ui): link redesign brief from README | [47144395971](https://github.com/SakibShahariar/Viloja/actions/runs/47144395971) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `4b88ce4dfb7bf93945df6292b40afe5704d1c66b` | style(ui): refine Viloja visual hierarchy | [47146180321](https://github.com/SakibShahariar/Viloja/actions/runs/47146180321) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `afe8f14e2a66c4ae44f6bf6696e8a54eeb79c988` | feat(ui): improve nearby and send device cards | [47146238171](https://github.com/SakibShahariar/Viloja/actions/runs/47146238171) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `23e40a62d22ec60e1f4f52a0ab2a19dfa4e5c48c` | feat(ui): show live transfer activity | [47146280910](https://github.com/SakibShahariar/Viloja/actions/runs/47146280910) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `2d9b4c72b8612a832527a51a56dff5f8e4cc2b05` | fix(ui): borrow transfer states when rendering activity | [47146347368](https://github.com/SakibShahariar/Viloja/actions/runs/47146347368) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `b4b6654d7cdb278c5e1dbebd54e8a2b320c6d1cb` | fix(ui): select send destination before submitting | [47146503982](https://github.com/SakibShahariar/Viloja/actions/runs/47146503982) | **red** | See grouped red-cross investigation below. |
| 2026-12-03 | `6e2a9b19cd02171b6faa402975706ccc3c120e0f` | fix(ui): keep send handler reusable after transfer updates | [47146875880](https://github.com/SakibShahariar/Viloja/actions/runs/47146875880) | **red** | See grouped red-cross investigation below. |
| 2026-12-04 | `cc55ef837a2e5f8bd9ce91c3470b4d07e1bf4e5d` | fix(deps): unyank pin-project-lite to restore CI | [47286655349](https://github.com/SakibShahariar/Viloja/actions/runs/47286655349) | **green** |  |
| 2026-12-05 | `4c8e6703641b55f66f0108dc40798c89362ca26f` | feat(ui): redesign workspace navigation and settings page | [47480461307](https://github.com/SakibShahariar/Viloja/actions/runs/47480461307) | **green** |  |
| 2026-12-05 | `baaf618a0b02704c52ea7d4beebd5cfc99baf18e` | fix(ui): keep backend settings in a single preferences group | [47480481033](https://github.com/SakibShahariar/Viloja/actions/runs/47480481033) | **green** |  |
| 2026-12-05 | `4afdd1bc458302e0447a5762bb7363fd9aad1186` | docs(ui): record first workspace redesign implementation | [47480502799](https://github.com/SakibShahariar/Viloja/actions/runs/47480502799) | **green** |  |
| 2026-12-07 | `a06238f95a8047b3e839def80b34dc3770da2050` | feat(quickshare): add explicit-approval inbound transfers | [47832766786](https://github.com/SakibShahariar/Viloja/actions/runs/47832766786) | **green** |  |
| 2026-12-08 | `2f642102fe16b26338daad827571512c1c99acad` | fix(quickshare): harden transfer correlation and inbound file handling | [48087714155](https://github.com/SakibShahariar/Viloja/actions/runs/48087714155) | **red** | See grouped red-cross investigation below. |
| 2026-12-08 | `bfc6332a9fa4d782c0f0738f93fcd8746ddf6d98` | docs: align packaging and security notes with current adapters | [48087994475](https://github.com/SakibShahariar/Viloja/actions/runs/48087994475) | **red** | See grouped red-cross investigation below. |
| 2026-12-08 | `4e2167ee5d8c0e5efe78bb7f96d0c0d5d9f9502f` | fix(quickshare): complete vendored receiver file model | [48088143499](https://github.com/SakibShahariar/Viloja/actions/runs/48088143499) | **pending** | Pending but superseded by green descendant 015415d0 (48089165822). |
| 2026-12-08 | `ca1fbff9c9e226d892365f824ad58f50456875a6` | docs: update architecture and dependency audit | [48088381362](https://github.com/SakibShahariar/Viloja/actions/runs/48088381362) | **red** | See grouped red-cross investigation below. |
| 2026-12-08 | `de3fbbffbbb4d89cc0249963be35d14a6794ded3` | docs(quickshare): document vendored receiver hardening | [48088453835](https://github.com/SakibShahariar/Viloja/actions/runs/48088453835) | **red** | See grouped red-cross investigation below. |
| 2026-12-08 | `f22375bc5f7e263ab12a456f1ebf5511e0d22d73` | fix(deps): refresh yanked pin-project-lite lockfile entry | [48088844318](https://github.com/SakibShahariar/Viloja/actions/runs/48088844318) | **pending** | Pending but superseded by green descendant 015415d0 (48089165822). |
| 2026-12-08 | `015415d098cca4671de83d92b6e3fe3e77ad083c` | fix(ui): restore incoming approval flow and recent workspace work | [48089165822](https://github.com/SakibShahariar/Viloja/actions/runs/48089165822) | **green** |  |
| 2026-12-08 | `6e80ef24a02d66a454edf508c79b1123f772a06d` | feat(ui): retry failed transfers from retained file selections | [48089700408](https://github.com/SakibShahariar/Viloja/actions/runs/48089700408) | **green** |  |
| 2026-12-08 | `f8a8d96af8742645261be0c5cf7f8d89770eaa4d` | fix(quickshare): save received files in the user downloads folder | [48090361976](https://github.com/SakibShahariar/Viloja/actions/runs/48090361976) | **green** |  |
| 2026-12-08 | `2d56306ccbac07641f4ac6be7d3064569802ec20` | docs: document persistent receive destination | [48090485877](https://github.com/SakibShahariar/Viloja/actions/runs/48090485877) | **green** |  |
| 2026-12-08 | `86b5ab331ab7c5087b09c85cbb2d722f2a3bad85` | docs: reconcile Valent POC status with closed issue | [48090651499](https://github.com/SakibShahariar/Viloja/actions/runs/48090651499) | **green** |  |
| 2026-12-08 | `bd100806bd0cb3725e58d074138f108089ada39c` | feat(ui): disclose unavailable Quick Share digest verification | [48090840695](https://github.com/SakibShahariar/Viloja/actions/runs/48090840695) | **green** |  |
| 2026-12-08 | `f141188e1ed15c4c7483614a6b6fc6e6ad6dbe4d` | fix(transfers): expose retryability in failed transfer states | [48091303844](https://github.com/SakibShahariar/Viloja/actions/runs/48091303844) | **green** |  |
| 2026-12-08 | `c4c31ed3dbc7cb966e005f6dbbb12fd02c220e4e` | test(ui): cover retryable transfer failure gating | [48091470651](https://github.com/SakibShahariar/Viloja/actions/runs/48091470651) | **green** |  |
| 2026-12-08 | `121f148d4b3ae000f5f6dacce1bd5b2fac0f886f` | docs: clarify retryability and integrity status semantics | [48091575256](https://github.com/SakibShahariar/Viloja/actions/runs/48091575256) | **pending** | Pending but superseded by green descendant c7a664e9 (48092777273). |
| 2026-12-08 | `c7a664e97fd417c47b89e9263e383a641a1b8ee7` | build(rpm): declare D-Bus headers and validate spec syntax | [48092777273](https://github.com/SakibShahariar/Viloja/actions/runs/48092777273) | **green** |  |
| 2026-12-08 | `2fa77acfdef7e96dfe99b134295344af219375e7` | fix(ui): retain retryable submission failures in transfer activity | [48093017340](https://github.com/SakibShahariar/Viloja/actions/runs/48093017340) | **pending** | Current head at review time; run pending at Install GTK development libraries. Carry forward. |

#### Red-cross investigations and verified resolutions

- **Header switcher / CI platform version:** `c089600ffec87d841da05220f1d9c9387f78b6bc`, run [46293737962](https://github.com/SakibShahariar/Viloja/actions/runs/46293737962), failed because the CI image exposed an older libadwaita API than the code used. The header switcher was replaced with compatible text-only tabs in `7a73de66f3ca7a0f2e92e25e1d07aba01eba1ca4`; run [46294475950](https://github.com/SakibShahariar/Viloja/actions/runs/46294475950) passed.
- **Quick Share system dependency and cargo-deny setup:** `321d21ea0a64fe5f3032507772c539bce2366bba`, `eb69e59ecb1d92413daf21d3de1635399d98fd1a`, `43ee0c5ae8e98a5c52d528e30f0bb56afa2f9aab`, and `0cd19b1ce9026dc54ee99ebe2f14d4f79d1da9f2` failed in sequence while the new adapter's D-Bus system dependency and cargo-deny policy were being configured. The final policy correction removed an unsupported advisory-expiry key in `6f8c033761c49e0afe962fd580fb647654289a9c`; run [46422005399](https://github.com/SakibShahariar/Viloja/actions/runs/46422005399) passed.
- **UI redesign / dependency graph:** `006320882dffe8473712b81a3c2914418f4b86f6`, `781bf9ca7b6586cfcb4df7b004df71e09f6e03a2`, `4b88ce4dfb7bf93945df6292b40afe5704d1c66b`, `afe8f14e2a66c4ae44f6bf6696e8a54eeb79c988`, `23e40a62d22ec60e1f4f52a0ab2a19dfa4e5c48c`, `2d9b4c72b8612a832527a51a56dff5f8e4cc2b05`, `b4b6654d7cdb278c5e1dbebd54e8a2b320c6d1cb`, and `6e2a9b19cd02171b6faa402975706ccc3c120e0f` had CI failures during the visual refactor and a yanked `pin-project-lite` lockfile resolution. The lockfile was refreshed in `cc55ef837a2e5f8bd9ce91c3470b4d07e1bf4e5d`, and the later workspace refactor completed successfully in `4c8e6703641b55f66f0108dc40798c89362ca26f`; run [47480461307](https://github.com/SakibShahariar/Viloja/actions/runs/47480461307) passed.
- **Receiver correlation/file-model compile regressions:** `2f642102fe16b26338daad827571512c1c99acad` and its documentation descendant `bfc6332a9fa4d782c0f0738f93fcd8746ddf6d98` failed because two outbound `InternalFileInfo` initializers omitted `final_url` and the manager reused `si.id` after moving it. The correction is in `4e2167ee5d8c0e5efe78bb7f96d0c0d5d9f9502f`; its own run remained pending, but the same code was included in green run [48089165822](https://github.com/SakibShahariar/Viloja/actions/runs/48089165822).
- **Yanked lockfile entry:** `ca1fbff9c9e226d892365f824ad58f50456875a6` and `de3fbbffbbb4d89cc0249963be35d14a6794ded3` failed cargo-deny because `pin-project-lite 0.2.18` had been yanked. The lockfile was refreshed to 0.2.19 in `f22375bc5f7e263ab12a456f1ebf5511e0d22d73`; although that commit's own run remained pending, the updated lockfile passed cargo-deny in green run [48089165822](https://github.com/SakibShahariar/Viloja/actions/runs/48089165822).

#### Pending and unavailable follow-up

- `4e2167ee5d8c0e5efe78bb7f96d0c0d5d9f9502f` run 48088143499, `f22375bc5f7e263ab12a456f1ebf5511e0d22d73` run 48088844318, and `121f148d4b3ae000f5f6dacce1bd5b2fac0f886f` run 48091575256 remained pending in the Actions API but are superseded by green descendants listed above.
- The previously pending `2fa77acfdef7e96dfe99b134295344af219375e7` run [48093017340](https://github.com/SakibShahariar/Viloja/actions/runs/48093017340) completed successfully and is recorded in the 2026-12-09 incremental audit below.
- Commit `bd3329b88f3d480b7580a66d7cbabe400c2b7fb1` had no matching workflow run in the retrieved Actions history and remains **unavailable**, not green.

### Incremental audit: 2026-12-09

Reviewed every commit after checkpoint `c7a664e97fd417c47b89e9263e383a641a1b8ee7` through `6cb6e9b4cdd9ea53caf32adb698f8f8338251801`. All associated push runs reached a final state.

| Date | Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|---|
| 2026-12-08 | `2fa77acfdef7e96dfe99b134295344af219375e7` | fix(ui): retain retryable submission failures in transfer activity | **green** | [48093017340](https://github.com/SakibShahariar/Viloja/actions/runs/48093017340) | Completed after the previous ledger snapshot; full Rust CI passed. |
| 2026-12-08 | `ad3b8062082d2b2793380989e0aac2b996e791ce` | docs: update dependency requirements and commit CI ledger | **green** | [48094276769](https://github.com/SakibShahariar/Viloja/actions/runs/48094276769) |  |
| 2026-12-08 | `86f791defbf81b9f2ddee435f185b73c6bba5d0d` | style(ui): format failed submission handling | **green** | [48094880584](https://github.com/SakibShahariar/Viloja/actions/runs/48094880584) |  |
| 2026-12-08 | `4233c8f9418351ba482f4bf0c19e51f6d0a3393a` | fix(ui): retain submission failures after device loss | **red** | [48095366639](https://github.com/SakibShahariar/Viloja/actions/runs/48095366639) | Rust compile failed on a mismatched closing delimiter in the send handler; corrected by the following retained-failure block fix. |
| 2026-12-08 | `f26e66310b0b067725d493e2e0465fde44871ef4` | fix(ui): close retained-failure block in send handler | **green** | [48104788354](https://github.com/SakibShahariar/Viloja/actions/runs/48104788354) | cargo check, metadata, cargo-deny, and tests passed; resolves the preceding compile regression. |
| 2026-12-08 | `01d30d60220e1c2057d60ddab3ab446cb4559b2c` | feat(receiving): configurable download folder, Open folder, dismiss requests | **green** | [48106887109](https://github.com/SakibShahariar/Viloja/actions/runs/48106887109) |  |
| 2026-12-08 | `1c15f4f67c2bb5f17f149d5b2634b74c2d976441` | fix(ui): place action rows in a ListBox | **green** | [48111876290](https://github.com/SakibShahariar/Viloja/actions/runs/48111876290) |  |
| 2026-12-09 | `a411441aa76d1d93ce8ac48cedaf4b4fc8620b97` | refactor(ui): use adaptive native page navigation | **red** | [48202487929](https://github.com/SakibShahariar/Viloja/actions/runs/48202487929) | cargo check and metadata passed; cargo-deny rejected yanked serde 1.0.229, so tests were skipped. |
| 2026-12-09 | `e5ac440a0641969ffd05865dddd1998604cc1951` | docs(ui): sync redesign brief with current app | **red** | [48202493849](https://github.com/SakibShahariar/Viloja/actions/runs/48202493849) | Same yanked serde cargo-deny failure; source checks passed. |
| 2026-12-09 | `872179ac5824a14e7eb43ea14203e269e8d94cb6` | refactor(ui): present devices in native list rows | **red** | [48203015328](https://github.com/SakibShahariar/Viloja/actions/runs/48203015328) | cargo check and metadata passed; same yanked serde cargo-deny failure. |
| 2026-12-09 | `be24fad004bf47a8b20f6a06ed4e80d6fa3a95f1` | refactor(ui): use native content and status pages | **red** | [48203308083](https://github.com/SakibShahariar/Viloja/actions/runs/48203308083) | Rust compile failed because the CSS provider string lost its closing quote during CSS cleanup. |
| 2026-12-09 | `cdee5a00a7e7ba81a4fd6c1f4cdd00e0c247bf54` | fix(ui): close shared style provider string | **red** | [48203635791](https://github.com/SakibShahariar/Viloja/actions/runs/48203635791) | cargo check and metadata passed; same yanked serde cargo-deny failure. |
| 2026-12-09 | `123cd325a89480f4d76a885d36db64d13c53b467` | refactor(ui): show selected files in native rows | **red** | [48203985103](https://github.com/SakibShahariar/Viloja/actions/runs/48203985103) | cargo check and metadata passed; same yanked serde cargo-deny failure. |
| 2026-12-09 | `46a07ef32e38d8dcd51175c2f4be3f9257e32a94` | refactor(ui): use native file picker action | **red** | [48204315860](https://github.com/SakibShahariar/Viloja/actions/runs/48204315860) | cargo check and metadata passed; same yanked serde cargo-deny failure. |
| 2026-12-09 | `ea58164ad943930c5ec0bfb4cd0885d79d950c51` | feat(ui): allow removing selected files | **red** | [48204644360](https://github.com/SakibShahariar/Viloja/actions/runs/48204644360) | cargo check and metadata passed; same yanked serde cargo-deny failure. |
| 2026-12-09 | `2901dc201d59dd24f4e9785f0eb4935168af3859` | fix(deps): avoid yanked serde lockfile versions | **red** | [48205010817](https://github.com/SakibShahariar/Viloja/actions/runs/48205010817) | First lockfile downgrade attempt failed `cargo check --locked` because the `syn` dependency was ambiguous while both syn 2 and syn 3 were locked. |
| 2026-12-09 | `6cb6e9b4cdd9ea53caf32adb698f8f8338251801` | fix(deps): qualify serde derive syn lock entry | **green** | [48205183830](https://github.com/SakibShahariar/Viloja/actions/runs/48205183830) | Updated serde/serde_core/serde_derive to non-yanked 1.0.228 and qualified `syn 2.0.119`; cargo check, metadata, cargo-deny, and all 62 tests passed. |

#### Red-cross investigations and verified resolutions

- **Retained send failure block:** `4233c8f9418351ba482f4bf0c19e51f6d0a3393a`, run [48095366639](https://github.com/SakibShahariar/Viloja/actions/runs/48095366639), failed Rust compilation due to a mismatched closing delimiter in `src/main.rs`. The block was corrected in `f26e66310b0b067725d493e2e0465fde44871ef4`; run [48104788354](https://github.com/SakibShahariar/Viloja/actions/runs/48104788354) passed.
- **CSS provider string boundary:** `be24fad004bf47a8b20f6a06ed4e80d6fa3a95f1`, run [48203308083](https://github.com/SakibShahariar/Viloja/actions/runs/48203308083), failed with E0765 because a CSS cleanup removed the string's closing quote. The boundary was restored in `cdee5a00a7e7ba81a4fd6c1f4cdd00e0c247bf54`; its cargo check and metadata passed, while cargo-deny independently remained red due to the yanked serde lock entries described below.
- **Yanked serde lock entries:** runs [48202487929](https://github.com/SakibShahariar/Viloja/actions/runs/48202487929), [48202493849](https://github.com/SakibShahariar/Viloja/actions/runs/48202493849), [48203015328](https://github.com/SakibShahariar/Viloja/actions/runs/48203015328), [48203635791](https://github.com/SakibShahariar/Viloja/actions/runs/48203635791), [48203985103](https://github.com/SakibShahariar/Viloja/actions/runs/48203985103), [48204315860](https://github.com/SakibShahariar/Viloja/actions/runs/48204315860), and [48204644360](https://github.com/SakibShahariar/Viloja/actions/runs/48204644360) all failed cargo-deny because the existing lockfile selected serde 1.0.229, serde_core 1.0.229, and serde_derive 1.0.229 after those crates had been yanked upstream. The first downgrade in `2901dc201d59dd24f4e9785f0eb4935168af3859` was incomplete because it did not disambiguate syn 2 from syn 3. Commit `6cb6e9b4cdd9ea53caf32adb698f8f8338251801` corrected the lock entry to `syn 2.0.119` and moved all three serde packages to 1.0.228. Run [48205183830](https://github.com/SakibShahariar/Viloja/actions/runs/48205183830) passed cargo check, metadata validation, cargo-deny, and all 62 Rust tests, resolving the full failure chain.



### UI redesign foundation audit: 2026-12-09

Reviewed every commit after checkpoint `6cb6e9b4cdd9ea53caf32adb698f8f8338251801` through `56ef6612192c1b2c715b389ca869be5b5b7230f2`. All associated push workflows reached a final successful result.

| Date | Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|---|
| 2026-12-09 | `9cc9e515dad8e1a425a146bdc6c467406c6aedd8` | refactor(ui): widen content and modernize Nearby discovery state | **green** | [48213071443](https://github.com/SakibShahariar/Viloja/actions/runs/48213071443) |  |
| 2026-12-09 | `fdef5ad2d69f2757e4fa6062dd50f34ead6c5cae` | docs(ui): define Viloja product redesign direction | **green** | [48214657306](https://github.com/SakibShahariar/Viloja/actions/runs/48214657306) | Replaced the styling-only brief with product flows, information architecture, visual language, adaptive rules, and acceptance gates. |
| 2026-12-09 | `f77bda0572ff5fb57c66cf0d1e057974008a6efe` | refactor(ui): isolate GTK application module | **green** | [48214706317](https://github.com/SakibShahariar/Viloja/actions/runs/48214706317) | Extracted the GTK application from the crate entry point into `src/ui/mod.rs`. |
| 2026-12-09 | `b96219ed289991062c0b6d6d8d2b69654eb6c8d2` | refactor(ui): make sharing a contextual workflow | **green** | [48214817054](https://github.com/SakibShahariar/Viloja/actions/runs/48214817054) | Four persistent destinations; share composer is an in-window route, reachable from Nearby and the header action. |
| 2026-12-09 | `3c6bae995a11c257903ce42f47af2e2d2ed95798` | refactor(ui): extract reusable GTK components | **green** | [48214894166](https://github.com/SakibShahariar/Viloja/actions/runs/48214894166) | Moved reusable UI helpers and view rendering into `src/ui/components.rs`. |
| 2026-12-09 | `c8aecf0e5a340b3b2d8097c26ac088d2f82dce59` | style(ui): format extracted component interfaces | **green** | [48215022098](https://github.com/SakibShahariar/Viloja/actions/runs/48215022098) | cargo check, metadata validation, cargo-deny, and Rust tests passed. |
| 2026-12-09 | `56ef6612192c1b2c715b389ca869be5b5b7230f2` | fix(ui): resolve local component module import | **green** | [48215085197](https://github.com/SakibShahariar/Viloja/actions/runs/48215085197) | Final redesign-foundation source state passed cargo check, metadata validation, cargo-deny, and Rust tests. |

The updated checkpoint is `56ef6612192c1b2c715b389ca869be5b5b7230f2`. The documentation commit that records this audit is newer than the checkpoint and must be reviewed in the next incremental audit.

## Incremental audit: 2026-12-09 UI redesign

Reviewed commits after checkpoint `56ef6612192c1b2c715b389ca869be5b5b7230f2` through `406ada0c5245a85c95faf95961d7a01548c2a8ea`. The two red runs below were caused by dependent source files being committed sequentially; each missing symbol was supplied by the immediately following source commit. Both fixes and the latest test commit have completed green CI.

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `866daac6f5d6e6020fd0c080e30e0393784749db` | docs(ui): document redesign foundation and CI audit | green | [48215478457](https://github.com/SakibShahariar/Viloja/actions/runs/48215478457) | Architecture and redesign foundation documentation. |
| `aabf8d691670d3b2e52b59bdcde911354ce828e2` | docs(ui): record navigation model and audit checkpoint | green | [48215527970](https://github.com/SakibShahariar/Viloja/actions/runs/48215527970) | Recorded four-destination navigation and corrected the checkpoint. |
| `cab45903084a696895698dfbb3348a4b7c313a0c` | feat(ui): strengthen share action and install adaptive device styling | red | [48216307206](https://github.com/SakibShahariar/Viloja/actions/runs/48216307206) | Compile error: `install_styles` was called before its component helper had been committed. |
| `bab4bdbb74a1b41bcd2ced44dcedd8c1325ce156` | style(ui): add theme-aware device identity treatment | green | [48216313305](https://github.com/SakibShahariar/Viloja/actions/runs/48216313305) | Added and exported `install_styles`; cargo check, metadata validation, cargo-deny, and Rust tests passed. |
| `865b19cc85523643889794f2bf7d06baa70c8e86` | docs: align prototype overview with contextual share navigation | green | [48216401914](https://github.com/SakibShahariar/Viloja/actions/runs/48216401914) | README now reflects the four persistent destinations and contextual Share workspace. |
| `75a03d0400fe5a0530133c0faf956ec167dd5726` | docs(ui): record implemented four-destination navigation | green | [48216409393](https://github.com/SakibShahariar/Viloja/actions/runs/48216409393) | Updated the redesign brief's implementation status. |
| `167552dbebb22a1d3d86f7605b3a9a4c657aa6c9` | feat(ui): summarize selected share size | red | [48216746844](https://github.com/SakibShahariar/Viloja/actions/runs/48216746844) | Compile error: the UI referenced `selected_files_summary` before its helper had been committed. |
| `31b4ce3b71ab82a0f584a9f184ed1da4407317de` | feat(ui): calculate selected file totals | green | [48216752409](https://github.com/SakibShahariar/Viloja/actions/runs/48216752409) | Added the shared count/size summary helper; all CI checks and tests passed. |
| `406ada0c5245a85c95faf95961d7a01548c2a8ea` | test(ui): verify selected file size summary | green | [48216790607](https://github.com/SakibShahariar/Viloja/actions/runs/48216790607) | cargo check, metadata validation, cargo-deny, and all 63 Rust tests passed, including `selected_file_summary_reports_count_and_total_size`. |

### Failure follow-up

- `cab45903084a696895698dfbb3348a4b7c313a0c`: missing `install_styles` import target; fixed by `bab4bdbb74a1b41bcd2ced44dcedd8c1325ce156`. The fix commit's workflow completed successfully.
- `167552dbebb22a1d3d86f7605b3a9a4c657aa6c9`: missing `selected_files_summary` helper; fixed by `31b4ce3b71ab82a0f584a9f184ed1da4407317de`. The helper commit and the following test commit completed successfully.

No red or pending run remains unresolved in this reviewed range.


### Nearby discovery refinement: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `63cbc8265f475308f9f7c2ccfb275214adec0461` | style(ui): prioritize reachable devices in nearby list | green | [48217936777](https://github.com/SakibShahariar/Viloja/actions/runs/48217936777) | Added reachable-first sorting and device-row styling. |
| `128c62c5878ddd3955717f24ef4f60efe367fe15` | feat(ui): refine nearby device discovery experience | green | [48218420387](https://github.com/SakibShahariar/Viloja/actions/runs/48218420387) | Added a live discovery indicator and no-device guidance; all 64 Rust tests passed, including `nearby_sort_places_reachable_devices_before_offline_devices`. |

No unresolved red or pending runs remain through `128c62c5878ddd3955717f24ef4f60efe367fe15`.


### Transfers activity refinement: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `c81d08252c592afa1483c0beb53396bd63648592` | feat(ui): improve transfer activity and approval feedback | green | [48219003124](https://github.com/SakibShahariar/Viloja/actions/runs/48219003124) | Added active-transfer spinners, progress bars for known totals, byte summaries for unknown totals, and clearer incoming-request actions. All 65 Rust tests passed, including `transfer_progress_summary_uses_known_totals_and_handles_unknown_totals`. |

No unresolved red or pending runs remain through `c81d08252c592afa1483c0beb53396bd63648592`.


### Settings capability summaries: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `232b6e6832b6851fad33817050e9bb291efdb979` | refactor(settings): make backend capabilities expandable | green | [48219448861](https://github.com/SakibShahariar/Viloja/actions/runs/48219448861) | Replaced long capability paragraphs with compact expandable backend summaries and individual capability rows. All 66 Rust tests passed, including `backend_capability_summary_is_compact_and_uses_reported_values`. |

### History empty-state navigation: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `abe5398c519becb3b358552a61daf61f661ead5d` | feat(history): guide users to current transfer activity | green | [48219876137](https://github.com/SakibShahariar/Viloja/actions/runs/48219876137) | Clarified that history is not persisted and added a direct route to current Transfers activity. All 66 Rust tests passed. |

No unresolved red or pending runs remain through `abe5398c519becb3b358552a61daf61f661ead5d`.
### Compact-window adaptation and page extraction: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `51bb6c19d13b75c24e35c0ad7db4a332d170ff1e` | feat(ui): adapt nearby and share layouts to compact windows | green | [48220341278](https://github.com/SakibShahariar/Viloja/actions/runs/48220341278) | Verified compact-width header stacking, spacing, and navigation breakpoints; cargo check, metadata validation, cargo-deny, and all 66 Rust tests passed. |

The next checkpoint is `51bb6c19d13b75c24e35c0ad7db4a332d170ff1e`. The History destination is now isolated in a page module; persistence remains unimplemented and issue #20 stays open.

### Page-module extraction and CI correction: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `d7fe2be33141e0def3c36b3004d2b9587f785c8c` | refactor(ui): extract History destination into page module | red | [48221272659](https://github.com/SakibShahariar/Viloja/actions/runs/48221272659) | `cargo check` failed with E0603 because `history::build` was private to its parent module. |
| `c4d77f69ee1905d4c6f00fd3022ec580a463892f` | fix(ui): expose History page builder to application module | green | [48221367588](https://github.com/SakibShahariar/Viloja/actions/runs/48221367588) | Widened the builder visibility to the UI module; CI completed successfully. |

The checkpoint is now `c4d77f69ee1905d4c6f00fd3022ec580a463892f`. The next change extracts Settings page construction; issue #21 remains open because persisted preferences and full behavior validation are not yet complete.

### Settings page extraction and follow-up corrections: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `6f9936d38d95e3ba3f1debb84ee787d16e40e226` | refactor(ui): extract Settings destination into page module | red | [48222214173](https://github.com/SakibShahariar/Viloja/actions/runs/48222214173) | `cargo check` found an incorrect sibling-module import and an extra reference passed to `WidgetExt::display`; both are corrected in the follow-up. |
| `ccaf3b42f1c1c6d73455dd35756928984d26926e` | fix(ui): keep Settings stack registration in application module | red | [48222250619](https://github.com/SakibShahariar/Viloja/actions/runs/48222250619) | Corrected duplicate page-stack registration, but CI still found the sibling import and receiver-reference errors; fixed in `60aedf8`. |
| `60aedf8c810d154dec5db9e085dd942e952f1e66` | fix(ui): correct Settings page module imports | red | [48222455812](https://github.com/SakibShahariar/Viloja/actions/runs/48222455812) | Fixed the module path and display receiver. CI then exposed two type mismatches: the extracted page returns `adw::PreferencesPage`, and the borrowed backend group must be passed without an extra reference. Both are corrected in the next commit. |

| `735c5bb332fc088bc9d0393f58f8ff7245b22ea3` | fix(ui): correct Settings page builder return type | green | [48222751876](https://github.com/SakibShahariar/Viloja/actions/runs/48222751876) | Corrected the PreferencesPage return type and borrowed group argument. cargo check, metadata validation, cargo-deny, and Rust tests all passed. |

The checkpoint is now `735c5bb332fc088bc9d0393f58f8ff7245b22ea3`. The History and Settings page modules compile and pass CI. The Transfers page layout is now being extracted; issue #19 remains open for missing transfer metadata and full runtime validation.

### Transfers page extraction: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `494adc772f7879a2a4a35cb1ef9c785997a5f7fb` | refactor(ui): extract Transfers destination layout | red | [48223154824](https://github.com/SakibShahariar/Viloja/actions/runs/48223154824) | `cargo check` found that the page builder consumed the activity group even though the app's event callbacks still needed to clone it. The builder now borrows both groups. |

The checkpoint remains `735c5bb332fc088bc9d0393f58f8ff7245b22ea3` until the Transfers page extraction and follow-up pass CI.

The Transfers page builder borrow fix exposed one final GTK ownership detail: the borrowed PreferencesGroup references must be passed directly to `Box::append`, not wrapped in another reference. The failing run was [48223428933](https://github.com/SakibShahariar/Viloja/actions/runs/48223428933); the correction is included in the next commit.


### Nearby page extraction: 2026-12-09

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `a907778c6e631c8120abdf451cea5237cd3da6e4` | fix(ui): pass borrowed transfer groups to GTK container | green | [48223671191](https://github.com/SakibShahariar/Viloja/actions/runs/48223671191) | Transfers page extraction and ownership correction passed cargo check, metadata validation, cargo-deny, and all Rust tests. |

The checkpoint is now `a907778c6e631c8120abdf451cea5237cd3da6e4`. Nearby composition is being extracted separately from discovery state and backend event handling; runtime visual validation is still outstanding.

### Incremental audit: 2026-12-10 (Home/Activity redesign and receiving settings)

| Commit SHA | Subject | CI result | Workflow run | Notes |
|---|---|---|---|---|
| `0d66534c71b1a22ca3bede61e8cb4bc2b6266be0` | refactor(ui): extract Nearby page composition | red | [48225362125](https://github.com/SakibShahariar/Viloja/actions/runs/48225362125) | Incorrect sibling-module import; corrected in `88fffc9`. |
| `88fffc98f7957f3b2384d952e3bfc247ea9442e3` | fix(ui): import Nearby page heading helper | red | [48225403028](https://github.com/SakibShahariar/Viloja/actions/runs/48225403028) | Redundant import retained a compile error internally; corrected in `d7b7f6b`. |
| `d7b7f6b2117663ccb77f2cacda293d3fb14a7f96` | style(ui): remove unused Nearby page import | red | [48225418257](https://github.com/SakibShahariar/Viloja/actions/runs/48225418257) | Corrected imports, but the extracted builder was not yet exposed to the application module; fixed in `99cb391`. |
| `99cb391f4177ac1fa9683dd4656590ffe1d0c32d` | fix(ui): expose Nearby page to application module | green | [48225575539](https://github.com/SakibShahariar/Viloja/actions/runs/48225575539) | Passed cargo check, metadata validation, cargo-deny, and Rust tests. |
| `42458a8808343e1bfce63869f9fa5f82bd1b1661` | fix(ui): expose shared builders to Nearby page | green | [48225586376](https://github.com/SakibShahariar/Viloja/actions/runs/48225586376) | Completed the Nearby extraction. |
| `5f676bb6af64578973264fc6c9d8216841b68003` | docs: record approved Viloja redesign implementation plan | green | [48499650968](https://github.com/SakibShahariar/Viloja/actions/runs/48499650968) | Approved redesign plan recorded. |
| `e81ae47733bfc7e5867cd237d756a161ddc30d5e` | docs: align redesign brief with Home and Activity navigation | green | [48499707652](https://github.com/SakibShahariar/Viloja/actions/runs/48499707652) | Documentation alignment. |
| `29a42d146807fd469a75bc24ff1621a70058742c` | docs: update Viloja overview for Home and Activity redesign | green | [48499723435](https://github.com/SakibShahariar/Viloja/actions/runs/48499723435) | Documentation alignment. |
| `aa9f2329f484dba927d682fb838082411d87d81e` | feat(ui): combine device discovery and share composer on Home | green | [48499853169](https://github.com/SakibShahariar/Viloja/actions/runs/48499853169) | Combined discovery and composer into Home. |
| `a9301e5300c0e082a4918a591098bb22c82d9984` | feat(ui): move Settings into the header menu | green | [48499884047](https://github.com/SakibShahariar/Viloja/actions/runs/48499884047) | Settings moved into the header menu. |
| `be41d19500da52f2992dec110c866ad8c54107b0` | feat(ui): update Home discovery heading | green | [48499901131](https://github.com/SakibShahariar/Viloja/actions/runs/48499901131) | Heading update. |
| `6ea860e5d51494a919bea29224d81eb13f1ec483` | feat(ui): rename Transfers page to Activity | green | [48499905177](https://github.com/SakibShahariar/Viloja/actions/runs/48499905177) | Destination renamed. |
| `cc5ba400b50edb1c19a82f5c38e78547bc325b0f` | refactor(ui): remove obsolete History page module | green | [48499910819](https://github.com/SakibShahariar/Viloja/actions/runs/48499910819) | Removed obsolete module. |
| `0f1c25bea31c91d8cb349de26a1682ca17363611` | docs: track Viloja redesign implementation progress | green | [48499969978](https://github.com/SakibShahariar/Viloja/actions/runs/48499969978) | Documentation only. |
| `12a8a6272fc78d549fb2a477a15f823c73260e61` | docs: record initial Home and Activity shell implementation | green | [48499978762](https://github.com/SakibShahariar/Viloja/actions/runs/48499978762) | Documentation only. |
| `5b95642aa3c398a1a5b0f2c83d87cb5144764c51` | refactor(ui): expose discovery content for combined Home layout | red | [48500026154](https://github.com/SakibShahariar/Viloja/actions/runs/48500026154) | Temporary compile/API mismatch; superseded by `58b9c50`. |
| `58b9c50b73818efe4135dd03774760e7985ad53c` | refactor(ui): simplify combined Home scrolling and breakpoints | green | [48500034089](https://github.com/SakibShahariar/Viloja/actions/runs/48500034089) | Simplified scrolling/breakpoints. |
| `d7ccc56e8626a989177cfbb13c4f5fab3765ed1c` | fix(ui): require a reachable destination before enabling Send | red | [48500141793](https://github.com/SakibShahariar/Viloja/actions/runs/48500141793) | Temporary borrow/compile regression; corrected in later commits. |
| `67f972146ce8b416b08305bdb595ee2c9d149a1c` | fix(ui): preserve recipient selection during discovery refresh | red | [48500178130](https://github.com/SakibShahariar/Viloja/actions/runs/48500178130) | Selection-preservation change did not compile yet; corrected by the Activity shell consolidation below. |
| `2a3dd562b6c8b3529190f9be9320bd6f11089894` | docs: align redesign architecture and delivery sequence | red | [48500270922](https://github.com/SakibShahariar/Viloja/actions/runs/48500270922) | Documentation commit inherited the preceding compile failure. |
| `2f381a079af155ec2d5fe6d351fd3edc0f88c2e8` | fix(ui): keep selected-destination text alive for subtitle | green | [48501107241](https://github.com/SakibShahariar/Viloja/actions/runs/48501107241) | Bound formatted destination strings before conditional subtitle calls. |
| `82cb831`–`4a6455c` | feat(ui): surface incoming requests across Home and Activity | green | [48501287332](https://github.com/SakibShahariar/Viloja/actions/runs/48501287332) | Incoming requests surfaced on Home and Activity. |
| `b203529`–`a9ab6d8` | docs: describe/track Home and incoming-request flow | green | [48501346199](https://github.com/SakibShahariar/Viloja/actions/runs/48501346199) | Documentation only. |
| `33cfe97`–`abe5398` | feat(ui): incoming detail, activity guidance, compact layouts | green | [48501425515](https://github.com/SakibShahariar/Viloja/actions/runs/48501425515) | Incoming file count/size and adaptive layouts. |
| `375160e`–`41a4a6e` | feat(ui): recipient-labelled send action, selected-device state | green | [48501495973](https://github.com/SakibShahariar/Viloja/actions/runs/48501495973) | Append-selected-files flow and recipient-labelled action. |
| `7ab9f02` | docs: record completed Activity consolidation and incoming alerts | green | [48501657760](https://github.com/SakibShahariar/Viloja/actions/runs/48501657760) | Documentation only. |
| `645a7fa` | docs: align redesign status with current Home and Activity shell | red | [48502699980](https://github.com/SakibShahariar/Viloja/actions/runs/48502699980) | Inherited a temporary compile failure. |
| `fc59b5e` | docs: mark selected device refresh styling complete | red | [48502682486](https://github.com/SakibShahariar/Viloja/actions/runs/48502682486) | Inherited the same compile failure. |
| `2c77702` | feat(settings): persist download folder with GSettings | red | [48503534399](https://github.com/SakibShahariar/Viloja/actions/runs/48503534399) | Settings persistence exposed a redraw helper signature mismatch against the newer Nearby renderer. |
| `7dede1e` | fix(ui): pass selected device into nearby redraw helper | green | [48503964562](https://github.com/SakibShahariar/Viloja/actions/runs/48503964562) | Passed selected device through all redraw call sites. Cargo check, metadata validation, cargo-deny, RPM parsing, and 66 Rust tests passed. |

All red runs above were followed by a green descendant. The checkpoint is now `7dede1e8f1f3f29c44ddd0c87ad4a604aea22817`; no red or pending result remains unresolved.
