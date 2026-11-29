# Valent D-Bus proof-of-concept checklist

Status: **not executed**. This checklist supports issue #1. It requires an
installed Valent build, a live GNOME session, and a paired Android device, none
of which were available when this document was written. No box may be checked
from source inspection, a successful build, or a probe against an unrelated
service.

## Preconditions

- [ ] A trusted Fedora package/source provides Valent; record its exact version and commit.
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

The harness was syntax-checked with `bash -n`/`shellcheck` and exercised against
an unrelated GNOME service to verify its discovery and parsing code. On the
development machine used to write it, Valent was not installed, so the real
probe exited with `BLOCKED`. That is not evidence about Valent.

## Investigation checklist

Use the service name and object paths printed by the probe. Do not assume the
values from Viloja's source or from a reference project are the installed ones.

- [ ] Install/enable Valent from a trusted source, pair an Android device manually, and verify a file transfer in Valent first.
- [ ] Discover the actual session-bus service name and object-manager path at runtime (`busctl --user list`, `busctl --user tree`, `gdbus introspect`).
- [ ] Enumerate device objects and identify which exported property/state means paired and connected in this exact build.
- [ ] On a device object, list exported actions (`org.gtk.Actions.List`) and record each action's enabled state and parameter signature (`org.gtk.Actions.Describe`). Confirm that a share action actually exists.
- [ ] Send the harmless test file using only the signatures observed above; confirm the Android device received it.
- [ ] Send a file from Android to the laptop and document whether incoming-transfer state is observable over D-Bus or only through Valent's UI/notifications.
- [ ] Repeat with an unpaired device, a disconnected device, a rejected transfer, a missing file, and a Valent restart; confirm Viloja can detect each case and recover without crashing.
- [ ] Record package version, commands, redacted logs, and pass/fail results in `docs/POC_PLAN.md` using the result log template there.

## Evidence standard

- Mark a scenario **pass** only with an observed end-to-end result on a paired device.
- Mark it **blocked** when the service, device, or runtime environment is missing; record exactly what was missing.
- Mark it **not tested** rather than inferring success from source code or a fake backend.
- Keep device names, IDs, addresses, tokens, and personal file paths out of committed logs.

Do not implement a Valent send path from guessed action names or signatures. Do
not close issue #1 until every box above is checked with recorded evidence.
