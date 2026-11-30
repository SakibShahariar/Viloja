# Dependency and license audit

Last reviewed: 2026-11-29

This document records the current dependency policy and known adoption gates. It is an engineering audit, not legal advice.

## Viloja's own license

The root \`LICENSE\` file contains the complete GNU General Public License version 3 text. \`README.md\` and the \`license\` field in \`Cargo.toml\` both declare Viloja as \`GPL-3.0-or-later\`. Earlier revisions of this document described the license as an unresolved placeholder; that statement is outdated and must not be used to block packaging under the declared license. The \`publish = false\` setting means Viloja is not published as a crates.io library; it does not change the application's license or forbid distributing binaries.

## Direct Rust dependencies

The manifest currently declares these direct dependencies:

| Manifest name | Crate name | Version requirement | Version observed in CI on 2026-10-30 | Crate license | Source |
| --- | --- | --- | --- | --- | --- |
| \`adw\` | \`libadwaita\` | \`0.7\` | \`0.7.2\` | MIT | crates.io |
| \`gio\` | \`gio\` | \`0.20\` | \`0.20.12\` | MIT | crates.io |
| \`glib\` | \`glib\` | \`0.20\` | \`0.20.12\` | MIT | crates.io |
| \`gtk\` | \`gtk4\` | \`0.9\` | \`0.9.7\` | MIT | crates.io |

The resolved versions above were observed in the 2026-10-30 GitHub Actions build and in the locally reviewed \`Cargo.lock\` generated on 2026-11-29. The lockfile is now tracked, so the transitive graph is pinned for reproducible builds. Regenerate and review it when dependency requirements change; the CI audit runs against the committed graph.

Package metadata and license references:
- [libadwaita 0.7.2](https://docs.rs/crate/libadwaita/0.7.2)
- [gio 0.20.12](https://docs.rs/crate/gio/0.20.12)
- [glib 0.20.12](https://docs.rs/crate/glib/0.20.12)
- [gtk4 0.9.7](https://docs.rs/crate/gtk4/0.9.7)

## Automated policy

The root \`deny.toml\` is the machine-enforced dependency policy. GitHub Actions runs \`cargo-deny\` after Cargo has resolved the graph. The unpublished Viloja workspace package is excluded from third-party dependency license evaluation via \`[licenses.private] ignore = true\`; its own license remains unresolved and distribution remains blocked as described above.

- **Licenses:** only Apache-2.0, MIT, and Unicode-3.0 (including permitted combinations of those terms) are explicitly accepted in the current dependency graph. Unknown, unrecognized, GPL, AGPL, LGPL, or other unapproved license expressions fail the check until reviewed and deliberately added.
- **Advisories:** the RustSec advisory database is checked. Vulnerable, yanked, or unmaintained dependencies are not silently ignored.
- **Bans:** wildcard dependency requirements are denied; duplicate versions are reported as warnings for review.
- **Sources:** dependencies from unknown registries or Git sources are denied. The crates.io registry is the only approved source.
- **Exceptions:** there are currently no license exceptions or ignored security advisories.

The workflow output is the authoritative per-run record of the resolved transitive packages, their license findings, and advisory findings. A passing audit means the resolved graph met this policy at that run; it is not a permanent guarantee about future versions.

## Backend candidates that are not dependencies

These projects are research candidates only. None is currently listed in \`Cargo.toml\`.

| Candidate | License information found | Decision |
| --- | --- | --- |
| [Valent](https://github.com/andyholmes/valent) | GPL-3.0-or-later, as recorded in the feasibility research | Do not link, copy, or package it until the intended integration boundary and license obligations are reviewed. |
| [rquickshare](https://github.com/Martichou/rquickshare) | Upstream pinned `rqs_lib` v0.11.5 has a GPLv3 `LICENSE` file but no manifest `license` field. Its `sys_metrics` dependency is AGPL-3.0. The POC now uses a small vendored fork at `vendor/rqs_lib/` that replaces `sys_metrics` with the MIT-licensed `hostname` crate and replaces `directories` (MPL-2.0 via `option-ext`) with `home` (MIT/Apache). | **Adopted as an independent outbound adapter after review.** The patched graph has no AGPL or MPL packages. `deny.toml` now carries a version-scoped GPL-3.0 exception for the vendored fork and an allowlisted Git source for the maintainer's `mdns-sd` fork. Both exceptions are documented in that file. The adapter is outbound-only; inbound approval is not in Viloja. |
| [Packet](https://github.com/nozwock/packet) | GPL-3.0, as recorded in the feasibility research | Reference only; do not reuse code before review. |
| [GnomeQS](https://github.com/weversonl/gnome-quick-share) | Its README declares AGPL-3.0, while the checked-in \`LICENSE\` begins with the GNU GPL version 3 text. | **Blocked:** do not use or copy its code until its maintainers clarify the discrepancy and the repository's licensing is consistent. |

The GnomeQS discrepancy is external to Viloja and cannot be resolved by changing Viloja's files. The upstream maintainers must clarify whether AGPL-3.0 or GPL-3.0 applies. Until then, GnomeQS is not an approved source or dependency.

### rquickshare POC dependency details (2026-11-30)

The upstream pinned graph initially resolved 228 packages. After the owner chose to patch out the AGPL dependency, the harness uses a small vendored fork at `vendor/rqs_lib/` and resolves 220 packages. The relevant findings are:

- `rqs_lib` v0.11.5: upstream `LICENSE` is GPLv3; the vendored fork adds `license = "GPL-3.0"` to make metadata explicit. The fork changes only dependency wiring: `sys_metrics` → `hostname`, `directories` → `home`, and three hostname call sites. Its upstream LICENSE is retained.
- `sys_metrics` v0.2.7: AGPL-3.0 upstream; **removed** from the patched graph.
- `option-ext` v0.2.0: MPL-2.0 upstream; **removed** from the patched graph by replacing `directories` with `home`.
- `mdns-sd` v0.10.4: Apache-2.0 OR MIT, but still sourced from a maintainer Git fork, which the current `[sources]` policy denies.
- Feature comparison: with the upstream default features enabled, the graph adds `bluer` v0.17.4 (BlueZ/D-Bus Bluetooth support). With `default-features = false`, `bluer` is absent but `btleplug` v0.11.8 is still compiled because the pinned revision declares it unconditionally. Both configurations build on this machine; no Bluetooth controller is available to test runtime behavior.

The patched fork was smoke-tested on the live peer: mDNS advertised as `Dell` and resolved the paired phone endpoint again. The vendored fork is now also a Viloja dependency for the independent Quick Share adapter. The harness remains a separate crate.

The reviewed `deny.toml` changes are:

- a version-scoped GPL-3.0-only license exception for `rqs_lib@0.11.5`;
- `allow-git` for the pinned `mdns-sd` maintainer fork with `required-git-spec = "branch"`;
- BSD-2-Clause and BSD-3-Clause added to the general allow list for transitive crates (`jni-utils`, `subtle`, and others);
- `unmaintained = "workspace"` so transitive unmaintained crates (`chrono`, `gcc`) do not fail the check while direct dependencies still do;
- a documented, reason-only ignore for `RUSTSEC-2026-0387` (`crypto-bigint` constant-time issues). An upgrade to the patched 0.7.6 requires a p256 0.14 API migration that breaks the pinned fork; the ignore must be revisited when the fork is updated. The CI action's cargo-deny version does not support advisory expiries, so no automatic expiry is configured.

All other policy settings are unchanged. The Quick Share adapter is outbound-only; inbound approval is not in Viloja.

## Maintenance and security review limits

The automated advisory check detects published RustSec advisories and dependency maintenance/yank notices available to cargo-deny. It does not replace a manual review of upstream release activity, maintainer responsiveness, project governance, protocol security, or the security of code vendored outside Cargo. Reassess those factors before adopting each new backend or non-Cargo component.

## Re-running the audit

The audit runs on every push to \`main\` and every pull request through the Rust CI workflow. For a local audit against the committed graph, run:

\`\`\`sh
cargo check --locked
cargo deny check --all-features
\`\`\`

When changing dependencies, inspect the complete cargo-deny output. Do not add a license exception, advisory ignore, registry, or Git source merely to make CI green; record the reason and review the affected dependency first.

## Remaining gates

- Keep Viloja's own license notices and distribution materials consistent with `GPL-3.0-or-later`.
- Keep the reviewed \`Cargo.lock\` in sync with \`Cargo.toml\` and re-run the audit when dependencies change.
- Obtain upstream clarification of GnomeQS's README/LICENSE mismatch before any GnomeQS use.
- Reassess the license and security implications before adopting Valent, rquickshare, Packet, or another backend.
