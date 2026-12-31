#!/bin/sh
# Make a real macOS application out of the build, ready to drop in
# /Applications:
#
#   ./pack/macos.sh                 build and make dist/DocPerfect.app
#   ./pack/macos.sh --universal     also include the Intel code (x86_64)
#   ./pack/macos.sh --install       copy the app into /Applications
#   ./pack/macos.sh --cli           add a `docperfect` command to a bin folder
#   ./pack/macos.sh --dmg           also write a disk image to hand to others
#   ./pack/macos.sh --no-build      reuse what is already compiled
#
# Flags combine: ./pack/macos.sh --universal --install --cli
#
# Everything DocPerfect needs (fonts, word lists, thesaurus) is compiled into
# the executable, so the bundle holds one file and needs no installer.

set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
DIST="$ROOT/dist"
APP="$DIST/DocPerfect.app"
INSTALLED="/Applications/DocPerfect.app"
ICON="$ROOT/assets/icon/icon_1024.png"
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"

universal=no want_install=no want_cli=no want_dmg=no do_build=yes

for flag in "$@"; do
	case "$flag" in
		--universal) universal=yes ;;
		--install) want_install=yes ;;
		--cli) want_cli=yes ;;
		--dmg) want_dmg=yes ;;
		--no-build) do_build=no ;;
		-h|--help) sed -n '2,15p' "$0" | cut -c 3-; exit 0 ;;
		*) echo "pack/macos.sh: unknown flag $flag (try --help)" >&2; exit 2 ;;
	esac
done

say() { printf '==> %s\n' "$1"; }
die() { printf '!! %s\n' "$1" >&2; exit 1; }

[ "$(uname -s)" = Darwin ] || die "This script makes a macOS bundle; run it on a Mac."
command -v cargo >/dev/null 2>&1 || die "cargo was not found. Install Rust from https://rustup.rs"

version=$(sed -n 's/^version *= *"\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -1)
build=$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 1)
say "DocPerfect $version (build $build)"

tmproot=$(mktemp -d)
cleanup() { rm -rf "$tmproot"; }
trap cleanup EXIT INT TERM

# ----- compile ----------------------------------------------------------

if [ "$do_build" = yes ]; then
	if ! rustup target list --installed | grep -qx aarch64-apple-darwin; then
		die "The Apple Silicon target is not installed. Add it with:  rustup target add aarch64-apple-darwin"
	fi
	say "cargo build --release --target aarch64-apple-darwin"
	( cd "$ROOT" && cargo build --release --target aarch64-apple-darwin )

	if [ "$universal" = yes ]; then
		if ! rustup target list --installed | grep -qx x86_64-apple-darwin; then
			die "The Intel target is not installed. Add it with:  rustup target add x86_64-apple-darwin"
		fi
		say "cargo build --release --target x86_64-apple-darwin"
		( cd "$ROOT" && cargo build --release --target x86_64-apple-darwin )
	fi
fi

BIN="$ROOT/target/aarch64-apple-darwin/release/docperfect"
[ -f "$BIN" ] || die "$BIN is missing. Run this without --no-build."
BINS="$BIN"
if [ "$universal" = yes ]; then
	BIN2="$ROOT/target/x86_64-apple-darwin/release/docperfect"
	[ -f "$BIN2" ] || die "$BIN2 is missing. Run this without --no-build."
	BINS="$BIN $BIN2"
fi

# ----- the icon ---------------------------------------------------------

[ -f "$ICON" ] || die "$ICON is missing. Draw it with:  python3 pack/make_icon.py"
iconset="$tmproot/AppIcon.iconset"
mkdir -p "$iconset"
for px in 16 32 128 256 512; do
	sips -s format png -z "$px" "$px" "$ICON" --out "$iconset/icon_${px}x${px}.png" >/dev/null
	doubled=$(expr "$px" \* 2)
	sips -s format png -z "$doubled" "$doubled" "$ICON" --out "$iconset/icon_${px}x${px}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$tmproot/AppIcon.icns"

# ----- the bundle -------------------------------------------------------

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

if [ "$universal" = yes ]; then
	# shellcheck disable=SC2086
	lipo -create $BINS -output "$APP/Contents/MacOS/docperfect"
else
	cp "$BIN" "$APP/Contents/MacOS/docperfect"
fi
chmod +x "$APP/Contents/MacOS/docperfect"
cp "$tmproot/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"

sed -e "s/@VERSION@/$version/" -e "s/@BUILD@/$build/" "$ROOT/pack/Info.plist" \
	> "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

# Sign with CODESIGN_IDENTITY (Developer ID) when provided, otherwise ad-hoc.
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
	codesign --force --options runtime --timestamp --sign "$CODESIGN_IDENTITY" "$APP"
	say "signed with Developer ID: $CODESIGN_IDENTITY"
elif codesign --force --sign - "$APP" >/dev/null 2>&1; then
	say "ad-hoc signed"
else
	say "ad-hoc signing skipped (the app still runs on this computer)"
fi

say "built $APP"
say "arches: $(lipo -archs "$APP/Contents/MacOS/docperfect")"
say "size:   $(du -sh "$APP" | cut -f1)"

# ----- install ----------------------------------------------------------

if [ "$want_install" = yes ]; then
	[ -w /Applications ] || die "/Applications is not writable here. Rerun as:  sudo ./pack/macos.sh --install"
	rm -rf "$INSTALLED"
	ditto "$APP" "$INSTALLED"
	[ -x "$LSREGISTER" ] && "$LSREGISTER" -f "$INSTALLED"
	say "installed $INSTALLED"
fi

if [ "$want_cli" = yes ]; then
	if [ -d "$INSTALLED" ]; then target="$INSTALLED"; else target="$APP"; fi
	for dir in /usr/local/bin "$HOME/.local/bin" "$HOME/bin"; do
		[ -d "$dir" ] || continue
		[ -w "$dir" ] || continue
		mkdir -p "$dir"
		printf '#!/bin/sh\n# Runs DocPerfect, with any document named on the command line.\nexec "%s/Contents/MacOS/docperfect" "$@"\n' "$target" \
			> "$dir/docperfect"
		chmod +x "$dir/docperfect"
		say "command line: $dir/docperfect  (docperfect study.wpd)"
		cli_done=yes
		break
	done
	if [ "${cli_done:-no}" != yes ]; then
		mkdir -p "$HOME/.local/bin"
		printf '#!/bin/sh\n# Runs DocPerfect, with any document named on the command line.\nexec "%s/Contents/MacOS/docperfect" "$@"\n' "$target" \
			> "$HOME/.local/bin/docperfect"
		chmod +x "$HOME/.local/bin/docperfect"
		say "command line: ~/.local/bin/docperfect (add it to PATH)"
	fi
fi

# ----- disk image -------------------------------------------------------

if [ "$want_dmg" = yes ]; then
	stage="$tmproot/stage"
	mkdir -p "$stage"
	cp -R "$APP" "$stage/"
	ln -s /Applications "$stage/Applications"
	out="$DIST/DocPerfect-$version.dmg"
	hdiutil create -quiet -volname DocPerfect -srcfolder "$stage" -ov -format UDZO "$out"
	say "disk image: $out"
	if [ -n "${NOTARY_PROFILE:-}" ]; then
		say "notarizing with keychain profile: $NOTARY_PROFILE"
		xcrun notarytool submit "$out" --keychain-profile "$NOTARY_PROFILE" --wait
		xcrun stapler staple "$out"
		say "notarized and stapled: $out"
	fi
fi
