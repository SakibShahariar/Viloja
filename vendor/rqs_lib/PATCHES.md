# Local patches to upstream rqs_lib v0.11.5

Source: `Martichou/rquickshare`, revision `v0.11.5` (`2c5feed9`).
The upstream GPLv3 `LICENSE` is retained in this directory. The vendored
crate is declared as `GPL-3.0-only`; Viloja's license and the scoped
`cargo-deny` exception are documented in `docs/DEPENDENCY_AUDIT.md`.

The local changes fall into two groups: dependency/license substitutions and
Viloja integration/security fixes. They are not a dependency-only patch.

## Dependency and license substitutions

1. `Cargo.toml`
   - Removed `sys_metrics` (AGPL-3.0, Git fork).
   - Added `hostname = "0.4"` (MIT).
   - Replaced `directories = "5.0"` with `home = "0.5"` (MIT/Apache) to avoid
     `option-ext` (MPL-2.0).
   - Added `license = "GPL-3.0"` so metadata matches the upstream LICENSE.

2. `src/utils.rs`
   - Added `get_hostname()`, backed by the `hostname` crate, returning an owned
     `String` with the same signature as the removed upstream helper.
   - Replaced the `directories::UserDirs` fallback with `home::home_dir()` plus a
     `Downloads` child path.

3. `src/hdl/mdns.rs` and `src/hdl/outbound.rs`
   - Replaced three `sys_metrics::host::get_hostname()?` calls with
     `crate::utils::get_hostname()?`.

The remaining Git-sourced `mdns-sd` fork is unchanged because the pinned
revision uses its `register_resend` API. It is explicitly allowlisted in
`deny.toml` with the branch requirement recorded in `Cargo.lock`.

## Viloja integration and receiver hardening

These changes were added after the original harness POC when `rqs_lib` became
an application dependency:

1. `src/hdl/info.rs`
   - Records the exact temporary basename list separately from final display
     names.
   - Tracks each incoming file's temporary path and final destination path.

2. `src/hdl/inbound.rs`
   - Rejects unsafe/empty file names, excessive file counts, negative sizes,
     overflowed totals, and requests above the aggregate-size limit before
     creating destination paths.
   - Selects a non-existing final name without following a symlink.
   - Creates randomly named temporary files exclusively with mode 0600.
   - Removes newly created temporary files if acceptance setup fails.
   - Verifies the actual received byte count against the advertised size,
     syncs the file, then publishes it with a same-directory hard link. The
     hard link fails rather than overwriting a destination created after
     consent.
   - Emits no success state before a file has reached its expected byte count
     and been finalized.

3. `src/manager.rs`
   - Emits a typed outbound disconnect event when a connection or handshake
     fails, including failures before the transfer state leaves Initial.
   - Tags inbound disconnect events with the inbound transfer direction.
   - Uses the stable peer ID consistently for outbound events.

4. `src/hdl/outbound.rs`
   - Initializes the shared internal file record's final-path field for
     outbound-only uses of that record.

The application adapter in `src/backends/quickshare.rs` additionally defaults
the receive directory to `~/Downloads/Viloja`, restricts that directory to
mode 0700, keeps incoming and outgoing correlation separate, queues outgoing
local IDs per peer, and removes tracked partial files after
failure/cancellation/disconnect/shutdown.

## Security and protocol limitations

- The received byte count is checked, but this patch does **not** add a
  cryptographic digest to the Quick Share protocol. See issue #42.
- The hard-link finalization strategy intentionally fails safely on filesystems
  that do not support hard links; it does not silently fall back to an
  overwriting rename.
- The vendored protocol implementation has not received an independent
  cryptographic/security audit.
- The receive flow and failure cleanup still require real Android/Fedora
  validation. Source tests are not a substitute for that validation.
