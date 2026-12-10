#!/usr/bin/env bash
# Build Viloja in release mode and install it for the current user.
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
prefix="${VILOJA_PREFIX:-$HOME/.local}"
destdir="${DESTDIR:-}"
desktop_id="io.github.SakibShahariar.Viloja"

if [[ ! -f "$repo_root/Cargo.toml" ]]; then
    echo "error: cannot find Cargo.toml next to scripts/install-user.sh" >&2
    exit 1
fi

echo "Building Viloja (release)..."
cargo build --release --locked --manifest-path "$repo_root/Cargo.toml"

install -Dm755 "$repo_root/target/release/viloja" "$destdir$prefix/bin/viloja"

icon_source=""
for candidate in "$repo_root"/data/viloja.*; do
    if [[ -f "$candidate" ]]; then
        icon_source="$candidate"
        break
    fi
done

if [[ -n "$icon_source" ]]; then
    icon_ext="${icon_source##*.}"
    case "$icon_ext" in
        svg) icon_dir="$destdir$prefix/share/icons/hicolor/scalable/apps" ;;
        *) icon_dir="$destdir$prefix/share/icons/hicolor/512x512/apps" ;;
    esac
    install -Dm644 "$icon_source" "$icon_dir/$desktop_id.$icon_ext"
fi

desktop_dir="$destdir$prefix/share/applications"
install -Dm644 "$repo_root/data/$desktop_id.desktop" "$desktop_dir/$desktop_id.desktop"
# The shipped entry uses Exec=viloja; point it at the effective install prefix.
sed -i "s|^Exec=.*|Exec=\"$prefix/bin/viloja\"|" "$desktop_dir/$desktop_id.desktop"

metainfo_dir="$destdir$prefix/share/metainfo"
install -Dm644 "$repo_root/data/$desktop_id.metainfo.xml" \
  "$metainfo_dir/$desktop_id.metainfo.xml"

gschema_dir="$destdir$prefix/share/glib-2.0/schemas"
install -Dm644 "$repo_root/data/$desktop_id.gschema.xml" \
  "$gschema_dir/$desktop_id.gschema.xml"
if [[ -z "$destdir" ]] && command -v glib-compile-schemas >/dev/null 2>&1; then
  glib-compile-schemas "$prefix/share/glib-2.0/schemas" >/dev/null 2>&1 || true
fi

if [[ -z "$destdir" ]]; then
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
    fi
    if [[ -n "$icon_source" ]] && command -v gtk4-update-icon-cache >/dev/null 2>&1; then
        gtk4-update-icon-cache -q -f "$prefix/share/icons/hicolor" >/dev/null 2>&1 || true
    fi
fi

echo "Installed $prefix/bin/viloja"
echo "Installed $prefix/share/applications/$desktop_id.desktop"
echo "Installed $prefix/share/metainfo/$desktop_id.metainfo.xml"
if [[ -n "$icon_source" ]]; then
    echo "Installed $prefix/share/icons/hicolor/*/apps/$desktop_id.$icon_ext"
fi
echo "Launch it from GNOME Activities or run: $prefix/bin/viloja"
