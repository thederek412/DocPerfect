#!/bin/sh
# Package or install DocPerfect on Linux:
#
#   ./pack/linux.sh --install       build (unless --no-build) and install to ~/.local
#   ./pack/linux.sh --deb           build dist/docperfect_<version>_amd64.deb via dpkg-deb
#   ./pack/linux.sh --no-build      reuse app/target/release/docperfect
#
# Flags combine: ./pack/linux.sh --no-build --install

set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
DIST="$ROOT/dist"
ICON="$ROOT/assets/icon/icon_1024.png"

want_install=no
want_deb=no
do_build=yes

for flag in "$@"; do
	case "$flag" in
		--install) want_install=yes ;;
		--deb) want_deb=yes ;;
		--no-build) do_build=no ;;
		-h|--help) sed -n '2,9p' "$0" | cut -c 3-; exit 0 ;;
		*) echo "pack/linux.sh: unknown flag $flag (try --help)" >&2; exit 2 ;;
	esac
done

say() { printf '==> %s\n' "$1"; }
die() { printf '!! %s\n' "$1" >&2; exit 1; }

[ "$want_install" = yes ] || [ "$want_deb" = yes ] || die "Specify --install and/or --deb (try --help)."

version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -1)
say "DocPerfect $version"

if [ "$do_build" = yes ]; then
	command -v cargo >/dev/null 2>&1 || die "cargo was not found. Install Rust from https://rustup.rs"
	say "cargo build --release"
	( cd "$ROOT" && cargo build --release )
fi

BIN="$ROOT/target/release/docperfect"
[ -f "$BIN" ] || die "$BIN is missing. Run without --no-build."
[ -f "$ICON" ] || die "$ICON is missing. Generate it with: python3 pack/make_icon.py"

write_desktop() {
	dest="$1"
	exec_cmd="$2"
	cat > "$dest" <<EOF
[Desktop Entry]
Type=Application
Name=DocPerfect
GenericName=Word Processor
Comment=Classic character-style word processor with OpenDocument and PDF export
Exec=$exec_cmd
Icon=docperfect
Terminal=false
Categories=Office;WordProcessor;
MimeType=application/vnd.oasis.opendocument.text;text/plain;
StartupWMClass=docperfect
EOF
}

resize_icon() {
	px="$1"
	out="$2"
	if command -v python3 >/dev/null 2>&1 && python3 -c "from PIL import Image" >/dev/null 2>&1; then
		python3 - "$ICON" "$px" "$out" <<'PY'
import sys
from PIL import Image
src, px, dst = sys.argv[1], int(sys.argv[2]), sys.argv[3]
Image.open(src).convert("RGBA").resize((px, px), Image.LANCZOS).save(dst)
PY
	else
		cp "$ICON" "$out"
	fi
}

if [ "$want_install" = yes ]; then
	prefix="$HOME/.local"
	mkdir -p "$prefix/bin" "$prefix/share/applications"
	install -m 755 "$BIN" "$prefix/bin/docperfect"
	for px in 64 128 256 512; do
		idir="$prefix/share/icons/hicolor/${px}x${px}/apps"
		mkdir -p "$idir"
		resize_icon "$px" "$idir/docperfect.png"
	done
	write_desktop "$prefix/share/applications/docperfect.desktop" "$prefix/bin/docperfect %U"
	if command -v update-desktop-database >/dev/null 2>&1; then
		update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
	fi
	if command -v gtk-update-icon-cache >/dev/null 2>&1; then
		gtk-update-icon-cache -f -t "$prefix/share/icons/hicolor" >/dev/null 2>&1 || true
	fi
	say "installed $prefix/bin/docperfect and desktop entry"
fi

if [ "$want_deb" = yes ]; then
	command -v dpkg-deb >/dev/null 2>&1 || die "dpkg-deb is not installed; install dpkg or run --deb on Debian/Ubuntu."
	stage=$(mktemp -d)
	trap 'rm -rf "$stage"' EXIT INT TERM
	pkgroot="$stage/docperfect_${version}_amd64"
	mkdir -p "$pkgroot/DEBIAN" \
		"$pkgroot/usr/bin" \
		"$pkgroot/usr/share/applications" \
		"$pkgroot/usr/share/icons/hicolor/256x256/apps" \
		"$pkgroot/usr/share/icons/hicolor/512x512/apps"
	install -m 755 "$BIN" "$pkgroot/usr/bin/docperfect"
	resize_icon 256 "$pkgroot/usr/share/icons/hicolor/256x256/apps/docperfect.png"
	resize_icon 512 "$pkgroot/usr/share/icons/hicolor/512x512/apps/docperfect.png"
	write_desktop "$pkgroot/usr/share/applications/docperfect.desktop" "/usr/bin/docperfect %U"
	cat > "$pkgroot/DEBIAN/control" <<EOF
Package: docperfect
Version: $version
Section: editors
Priority: optional
Architecture: amd64
Maintainer: DocPerfect Contributors
Description: Classic character-style word processor
 DocPerfect is a portable character-style word processor with OpenDocument
 (.odt), Markdown, and PDF export support.
EOF
	mkdir -p "$DIST"
	out="$DIST/docperfect_${version}_amd64.deb"
	dpkg-deb --build --root-owner-group "$pkgroot" "$out" >/dev/null
	say "built $out"
fi
