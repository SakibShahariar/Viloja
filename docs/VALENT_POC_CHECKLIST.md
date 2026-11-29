# Valent D-Bus proof-of-concept checklist

Status: **partial**. This checklist supports issue #1. The runtime probe ran on
2026-11-29 against an installed Valent service, but no Android device was
paired, so no transfer behavior has been observed. No box may be checked from
source inspection, a successful build, or a probe against an unrelated service.

## Preconditions

- [x] A trusted source provides Valent. Fedora 45 has no Valent package, so this used the signed nightly Flatpak ref published by the upstream maintainer at `https://valent.andyholmes.ca/valent.flatpakref`: app `ca.andyholmes.Valent`, branch `master`, version `1.0.0.alpha.49`. It is an alpha/nightly build, not a stable release.
- [ ] Valent starts in the live GNOME session and a file transfer works in Valent's own UI first.
- [ ] An Android device is paired with Valent and is reachable on the test network.
- [ ] A harmless, non-sensitive test file is available on the laptop.

## Run the read-only runtime probe

`scripts/probe-valent-dbus.sh` discovers the service name and object paths at
runtime, then reports exported interfaces, device states, and action signatures.
It never activates a D-Bus action and never transfers a file. It replaces device
object paths with stable hashes and redacts network identifiers; review the
report before sharing it because host or device names may still be identifying.

```sh
bash scripts/probe-valent-dbus.sh -o valent-probe.txt
```

The harness was syntax-checked with `bash -n`/`shellcheck`, exercised against
an unrelated GNOME service, then run against the installed Valent service. The
first real run exposed a bug: the harness selected the transient `:1.x` bus
connection name instead of the well-known name because both lines in `busctl
list` mention "valent". It now filters out connection names; the corrected run
reported the well-known name below.

## Investigation checklist

Use the service name and object paths printed by the probe. Do not assume the
values from Viloja's source or from a reference project are the installed ones.

- [ ] Install/enable Valent from a trusted source, pair an Android device manually, and verify a file transfer in Valent first. (Installation done; pairing and transfer still pending.)
- [x] Discover the actual session-bus service name and object-manager path at runtime (`busctl --user list`, `busctl --user tree`, `gdbus introspect`). Observed: `ca.andyholmes.Valent` and `/ca/andyholmes/Valent`.
- [ ] Enumerate device objects and identify which exported property/state means paired and connected in this exact build.
- [ ] On a device object, list exported actions (`org.gtk.Actions.List`) and record each action's enabled state and parameter signature (`org.gtk.Actions.Describe`). Confirm that a share action actually exists.
- [ ] Send the harmless test file using only the signatures observed above; confirm the Android device received it.
- [ ] Send a file from Android to the laptop and document whether incoming-transfer state is observable over D-Bus or only through Valent's UI/notifications.
- [ ] Repeat with an unpaired device, a disconnected device, a rejected transfer, a missing file, and a Valent restart; confirm Viloja can detect each case and recover without crashing.
- [ ] Record package version, commands, redacted logs, and pass/fail results in `docs/POC_PLAN.md` using the result log template there.

## Observed result (2026-11-29, partial)

- Backend: Valent `1.0.0.alpha.49`, official nightly Flatpak (`ca.andyholmes.Valent`, branch `master`) from the upstream maintainer's signed ref.
- Environment: Fedora 45, live GNOME session, user session bus.
- Probe result: well-known name `ca.andyholmes.Valent` present and activatable; ObjectManager path `/ca/andyholmes/Valent` answered `GetManagedObjects`; **0 managed objects** because no device is paired.
- Action signatures, state bits, incoming-transfer behavior, and error paths: **not tested** — no device objects exist to introspect.
- Conclusion: the first two investigation steps are evidenced; every transfer-dependent step remains blocked on a paired Android device.

## Evidence standard

- Mark a scenario **pass** only with an observed end-to-end result on a paired device.
- Mark it **blocked** when the service, device, or runtime environment is missing; record exactly what was missing.
- Mark it **not tested** rather than inferring success from source code or a fake backend.
- Keep device names, IDs, addresses, tokens, and personal file paths out of committed logs.

Do not implement a Valent send path from guessed action names or signatures. Do
not close issue #1 until every box above is checked with recorded evidence.
