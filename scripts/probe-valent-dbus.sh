#!/usr/bin/env bash
# Read-only runtime probe for a Valent-style service on the user session bus.
#
# This harness never activates actions, sends files, or writes received data.
# It discovers the service name and object paths at runtime, reports exported
# interfaces, device states, and action signatures, and redacts object paths
# and network identifiers from its report.
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: probe-valent-dbus.sh [-b BUS_NAME] [-o REPORT_FILE] [--help]

Discover a Valent-style service on the user session bus and print a redacted
report. The probe is read-only: no D-Bus action is activated.

  -b BUS_NAME   Probe an explicit bus name instead of searching for names
                containing "valent". Useful for verifying the discovery code.
  -o FILE       Also write the report to FILE.
  -h, --help    Show this help.

Requires: busctl, gdbus, python3, and a user session bus.
EOF
}

bus_override=""
report_file=""

while (($#)); do
    case "$1" in
        -b)
            (($# >= 2)) || { echo "error: -b needs a bus name" >&2; exit 2; }
            bus_override="$2"
            shift 2
            ;;
        -o)
            (($# >= 2)) || { echo "error: -o needs a file path" >&2; exit 2; }
            report_file="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

for tool in busctl gdbus python3; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "error: required tool not found: $tool" >&2
        exit 3
    fi
done

if ! busctl --user --no-pager list >/dev/null 2>&1; then
    echo "error: no accessible user session bus" >&2
    exit 3
fi

lines=()
say() { lines+=("$*"); }

redact() {
    sed -E \
        -e "s#(/[^ '\"()<>]*)+#[object-path]#g" \
        -e "s/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+/[email-redacted]/g" \
        -e "s/([0-9]{1,3}\.){3}[0-9]{1,3}/[ip-redacted]/g"
}

path_hash() {
    printf '%s' "$1" | sha256sum | cut -c1-12
}

say "# Valent-style session D-Bus probe"
say "Date (UTC): $(date -u +'%Y-%m-%dT%H:%M:%SZ')"
say "Host: $(hostname | redact)"
say "Probe: read-only; no action was activated and no file was transferred."
say ""

service_line=""
service_name="$bus_override"
if [[ -z "$service_name" ]]; then
    # Prefer well-known names: a running service also has a transient :1.x
    # connection name whose process label contains "valent".
    service_line="$(busctl --user --no-pager list | awk 'NR > 1 {print}' \
        | grep -i valent | grep -v '^:' | head -n 1 || true)"
    if [[ -z "$service_line" ]]; then
        say "Status: no Valent-style service found on the session bus."
        say "Result: BLOCKED - install Valent and pair an Android device before continuing."
        if [[ -n "$report_file" ]]; then
            printf '%s\n' "${lines[@]}" > "$report_file"
        fi
        printf '%s\n' "${lines[@]}"
        exit 2
    fi
    service_name="$(printf '%s\n' "$service_line" | awk '{print $1}')"
else
    service_line="$(busctl --user --no-pager list | awk -v name="$service_name" '$1 == name {print}' | head -n 1 || true)"
fi

say "Status: service found."
say "Service name (discovered at runtime): $service_name"
if [[ -n "$service_line" ]]; then
    say "Bus owner details: $(printf '%s\n' "$service_line" | redact)"
fi
say ""

manager_path=""
declare -a node_paths=()
while IFS= read -r path; do
    [[ -n "$path" ]] && node_paths+=("$path")
done < <(busctl --user --no-pager tree "$service_name" 2>/dev/null | awk 'NF {print $NF}' | grep '^/' || true)

for candidate in "${node_paths[@]}"; do
    if gdbus call --session --timeout=5 --dest "$service_name" \
        --object-path "$candidate" \
        --method org.freedesktop.DBus.ObjectManager.GetManagedObjects \
        >/dev/null 2>&1; then
        manager_path="$candidate"
        break
    fi
done

if [[ -z "$manager_path" ]]; then
    say "ObjectManager: none of the ${#node_paths[@]} discovered object paths answered GetManagedObjects."
    say "Result: BLOCKED - confirm the installed service exports org.freedesktop.DBus.ObjectManager."
    if [[ -n "$report_file" ]]; then
        printf '%s\n' "${lines[@]}" > "$report_file"
    fi
    printf '%s\n' "${lines[@]}"
    exit 2
fi

say "ObjectManager path (discovered at runtime): $manager_path"
managed="$(gdbus call --session --timeout=5 --dest "$service_name" \
    --object-path "$manager_path" \
    --method org.freedesktop.DBus.ObjectManager.GetManagedObjects 2>/dev/null || true)"

declare -a managed_paths=()
while IFS= read -r path; do
    [[ -n "$path" ]] && managed_paths+=("$path")
done < <(printf '%s\n' "$managed" | grep -o "objectpath '[^']*'" | sed -E "s/objectpath '([^']*)'/\1/" || true)

say "Managed objects: ${#managed_paths[@]}"
say "Device object paths are replaced with stable 12-character hashes to avoid leaking device IDs."
say ""

index=0
for path in "${managed_paths[@]}"; do
    index=$((index + 1))
    hash="$(path_hash "$path")"
    say "Managed object $index (path hash $hash):"

    xml="$(gdbus introspect --session --dest "$service_name" --object-path "$path" --xml 2>/dev/null || true)"

    mapfile -t interfaces < <(printf '%s\n' "$xml" | python3 -c '
import sys
import xml.etree.ElementTree as ElementTree

try:
    root = ElementTree.fromstring(sys.stdin.read())
except ElementTree.ParseError:
    sys.exit(0)

names = sorted({item.get("name", "") for item in root.iter("interface") if item.get("name")})
print("\n".join(names))
' 2>/dev/null || true)
    say "  Interfaces (discovered): ${interfaces[*]:-none}"

    for interface in "${interfaces[@]}"; do
        state="$(gdbus call --session --timeout=5 --dest "$service_name" \
            --object-path "$path" --method org.freedesktop.DBus.Properties.Get \
            "$interface" State 2>/dev/null || true)"
        if [[ -n "$state" ]]; then
            say "  State via $interface: $state (map bits against the installed version; do not assume)"
        fi
    done

    if printf '%s\n' "${interfaces[@]}" | grep -Fxq 'org.gtk.Actions'; then
        action_list="$(gdbus call --session --timeout=5 --dest "$service_name" \
            --object-path "$path" --method org.gtk.Actions.List 2>/dev/null || true)"
        mapfile -t actions < <(printf '%s\n' "$action_list" | grep -o "'[^']*'" | tr -d "'" || true)
        say "  Exported actions: ${#actions[@]}"
        for action in "${actions[@]}"; do
            description="$(gdbus call --session --timeout=5 --dest "$service_name" \
                --object-path "$path" --method org.gtk.Actions.Describe "$action" 2>/dev/null || true)"
            say "    $action -> $(printf '%s' "$description" | redact)"
        done
    else
        say "  Exported actions: none exposed through org.gtk.Actions on this path"
    fi
    say ""
done

say "Note: action signatures and state bit meanings must be confirmed against the installed"
say "Valent version before Viloja implements a send path. Do not activate a share action from"
say "this harness; use the checklist in docs/VALENT_POC_CHECKLIST.md with a paired device."
say "Result: READ-ONLY DATA COLLECTED - no device transfer was attempted."

if [[ -n "$report_file" ]]; then
    printf '%s\n' "${lines[@]}" > "$report_file"
fi
printf '%s\n' "${lines[@]}"
