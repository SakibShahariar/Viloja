# Local patches to upstream rqs_lib v0.11.5

Source: `Martichou/rquickshare`, revision `v0.11.5` (`2c5feed9`).
Upstream `LICENSE` (GPLv3) is retained in this directory.

These changes are **dependency-only** and were made for the Viloja POC harness after
a transitive license review found AGPL-3.0 and MPL-2.0 crates. No protocol,
cryptographic, transfer, or UI logic was modified.

1. `Cargo.toml`
   - Removed `sys_metrics` (AGPL-3.0, Git fork).
   - Added `hostname = "0.4"` (MIT).
   - Replaced `directories = "5.0"` with `home = "0.5"` (MIT/Apache) to avoid
     `option-ext` (MPL-2.0).
   - Added `license = "GPL-3.0"` so metadata matches the upstream LICENSE file.

2. `src/utils.rs`
   - Added `get_hostname()`, backed by the `hostname` crate, returning an owned
     `String` with the same signature as the removed upstream helper.
   - Replaced the `directories::UserDirs` fallback with `home::home_dir()` plus a
     `Downloads` child path.

3. `src/hdl/mdns.rs` and `src/hdl/outbound.rs`
   - Replaced three `sys_metrics::host::get_hostname()?` calls with
     `crate::utils::get_hostname()?`.
   - Advertise as `viloja-<hostname>` so the app is distinguishable from other
     local sharing services using the same machine hostname.

The remaining Git-sourced `mdns-sd` fork is unchanged because the pinned
revision uses its `register_resend` API. Adoption into Viloja would still need
reviewed `deny.toml` exceptions for that Git source and for this GPL-3.0 crate.
