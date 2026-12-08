# Dependency and license audit

Last reviewed: 2026-12-08

This is an engineering dependency and licensing review, not legal advice.

## Viloja license

The root `LICENSE`, `Cargo.toml`, README, desktop metadata, and RPM spec declare Viloja as `GPL-3.0-or-later`. The complete GPLv3 text is checked in. `publish = false` means the application is not published as a crates.io library; it does not prevent distributing the application under its declared license.

## Direct Rust dependencies

The application manifest declares:

| Manifest name | Package | Version requirement | Role |
|---|---|---:|---|
| `adw` | `libadwaita` | `0.7` | GNOME/libadwaita UI |
| `gio` | `gio` | `0.20` | D-Bus and GIO integration |
| `glib` | `glib` | `0.20` | GLib main-context integration |
| `gtk` | `gtk4` | `0.9` | GTK application UI |
| `rqs_lib` | vendored `rqs_lib` | `0.11.5` | Quick Share protocol adapter |
| `tokio` | `tokio` | `1.43` | Quick Share worker runtime |

`Cargo.lock` pins the resolved dependency graph. Re-run the automated audit whenever the manifest, lockfile, vendored source, or source allowlist changes.

## Machine-enforced policy

`deny.toml` is authoritative. CI runs `cargo-deny check --all-features`.

- Allowed dependency licenses: Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, MIT, and Unicode-3.0.
- Unknown license expressions fail for third-party dependencies.
- Wildcard dependency requirements are denied; duplicate versions are warnings.
- Unknown registries and Git sources are denied. crates.io is the only allowed registry.
- The pinned `mdns-sd` maintainer fork is explicitly allowlisted because the vendored library uses its `register_resend` API.
- The vendored `rqs_lib@0.11.5` has a version-scoped `GPL-3.0-only` exception. Its upstream GPL license is retained; Viloja's GPL-3.0-or-later license is compatible with selecting GPL-3.0 terms for the combined distribution.
- `RUSTSEC-2026-0387` is explicitly ignored for the pinned `crypto-bigint` dependency because the patched 0.7.6 release requires a `p256` 0.14 API migration that breaks the pinned fork. This is a known, documented exception, not a clean advisory result. Revisit it when updating the vendored library.
- The lockfile pins `pin-project-lite` at 0.2.19. Version 0.2.18 was yanked upstream on 2026-12-02; the lockfile was refreshed to the non-yanked 0.2.19 release after CI began rejecting the old pin. See the [upstream release history](https://github.com/taiki-e/pin-project-lite/blob/main/CHANGELOG.md).
- `unmaintained = "workspace"` allows reviewed unmaintained transitive packages in the vendored graph while still applying the policy to direct dependencies.

A passing cargo-deny run means the resolved graph met this policy at that run. It is not a permanent guarantee about future versions or a substitute for manual review.

## Backend integration and licensing

| Integration | Boundary | License / decision |
|---|---|---|
| Valent | Runtime session-D-Bus integration; Viloja does not link Valent libraries | Valent remains a separate runtime application. Pairing/trust and its protocol security are delegated to the installed service. |
| Quick Share / rquickshare | Vendored `rqs_lib` v0.11.5 | Upstream is GPL-3.0-only. The upstream LICENSE is retained; the version-scoped cargo-deny exception and vendored changes are documented. |
| Packet | Reference only | GPL-3.0; do not copy or adopt code without a separate review. |
| GnomeQS | Blocked reference | README declares AGPL-3.0 while the checked-in LICENSE begins with GPLv3. Do not use or copy its code until upstream clarifies the discrepancy. |

## Vendored rqs_lib details

The local fork began as a dependency-only patch to remove an AGPL-3.0 `sys_metrics` dependency and an MPL-2.0 `option-ext` transitive dependency:

- `sys_metrics` was replaced by the MIT-licensed `hostname` crate.
- `directories` was replaced by `home`.
- The upstream GPL license is retained and the manifest declares `GPL-3.0-only`.
- `mdns-sd` remains sourced from the maintainer's pinned Git branch and is explicitly allowlisted.

Viloja now also carries application integration and safety changes in the vendored receiver. These include bounded incoming request validation, exclusive private temporary-file creation, no-overwrite finalization, received-size checks, and explicit disconnect events for outbound connection failures. These are behavioral patches, not dependency-only changes; see `vendor/rqs_lib/PATCHES.md`.

The pinned graph observed during the 2026-11-30 review contained 220 packages after the dependency substitutions. With default features disabled, `bluer` is absent but `btleplug` remains compiled because the pinned revision declares it unconditionally. No Bluetooth controller was available for runtime testing. Viloja does not claim Bluetooth file-transfer support.

## Fedora RPM system build requirements

The RPM spec declares the native build requirements used by the application and vendored Quick Share adapter:

- `rust` and `cargo` for the Rust application.
- `protobuf-compiler` for the vendored protocol code.
- `pkgconfig(dbus-1)` for the `libdbus-sys` system binding used by the vendored adapter.
- `pkgconfig(gtk4)` and `pkgconfig(libadwaita-1)` for the GNOME application.

CI runs `rpmspec -P packaging/viloja.spec` to validate spec syntax and metadata. This does not build or install an RPM; Fedora 45 `rpmbuild` and desktop-install validation remain tracked by issue #27.

## Automated and manual review limits

The RustSec advisory check detects published advisories and cargo-deny maintenance/yank notices. It does not review upstream governance, protocol security, peer identity, transport encryption, or the security of vendored source. The Quick Share protocol and Valent runtime service require separate manual review.

## Re-running the audit

```sh
cargo check --locked
cargo deny check --all-features
cargo test --locked --all-targets
```

Inspect the full cargo-deny output. Do not add a license exception, advisory ignore, registry, or Git source merely to make CI green; document and review each exception first.

## Remaining gates

- Reassess `RUSTSEC-2026-0387` when upgrading `rqs_lib` / `p256`.
- Review the exact upstream Quick Share protocol revision and security implications before distribution.
- Obtain upstream clarification of the GnomeQS README/LICENSE discrepancy before any use.
- Keep `Cargo.lock`, `deny.toml`, this audit, and `vendor/rqs_lib/PATCHES.md` synchronized.
