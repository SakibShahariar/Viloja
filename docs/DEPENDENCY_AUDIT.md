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
| [rquickshare](https://github.com/Martichou/rquickshare) | The pinned `rqs_lib` v0.11.5 commit has a GPLv3 `LICENSE` file but no `license` field in its manifest. Its transitive dependency `sys_metrics` (a Git fork pinned by `rqs_lib`) declares `AGPL-3.0` in both its manifest and `LICENSE`. Another transitive Git fork, `mdns-sd`, declares Apache-2.0 OR MIT. One transitive registry crate declares MPL-2.0, which the current `deny.toml` does not allow. | **Blocked pending owner decision.** An AGPL-3.0 dependency cannot be combined into a GPL-3.0-or-later application without relicensing or replacing that dependency. Adoption would also require reviewed policy exceptions for Git sources and non-allowlisted licenses. No `deny.toml` change has been made. |
| [Packet](https://github.com/nozwock/packet) | GPL-3.0, as recorded in the feasibility research | Reference only; do not reuse code before review. |
| [GnomeQS](https://github.com/weversonl/gnome-quick-share) | Its README declares AGPL-3.0, while the checked-in \`LICENSE\` begins with the GNU GPL version 3 text. | **Blocked:** do not use or copy its code until its maintainers clarify the discrepancy and the repository's licensing is consistent. |

The GnomeQS discrepancy is external to Viloja and cannot be resolved by changing Viloja's files. The upstream maintainers must clarify whether AGPL-3.0 or GPL-3.0 applies. Until then, GnomeQS is not an approved source or dependency.

### rquickshare POC dependency details (2026-11-30)

The disposable harness under `pocs/rquickshare/` resolved 228 packages (including the harness itself) from the pinned `rqs_lib` v0.11.5 graph. The relevant findings are:

- `rqs_lib` v0.11.5: upstream `LICENSE` is GPLv3; its manifest has no `license` field, so automated metadata reports it as unknown.
- `sys_metrics` v0.2.7: **AGPL-3.0** in both manifest and `LICENSE`. This is incompatible with Viloja's declared `GPL-3.0-or-later` unless the application is relicensed or the dependency is replaced.
- `mdns-sd` v0.10.4: Apache-2.0 OR MIT, but sourced from a maintainer Git fork, which the current `[sources]` policy denies.
- `option-ext` v0.2.0: MPL-2.0, not in the current `[licenses.allow]` list.
- Feature comparison: with the upstream default features enabled, the graph adds `bluer` v0.17.4 (BlueZ/D-Bus Bluetooth support). With `default-features = false`, `bluer` is absent but `btleplug` v0.11.8 is still compiled because the pinned revision declares it unconditionally. Both configurations build on this machine; no Bluetooth controller is available to test runtime behavior.

These findings are recorded for the owner's decision. The harness is not part of Viloja's workspace, build, CI, or published dependencies.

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
