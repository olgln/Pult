#!/bin/sh
# Builds Pult.app (ad-hoc signed, no updater), verifies its signature and installs it into
# /Applications. Run with --help for the options.
set -eu

PATH="$HOME/.cargo/bin:$PATH"
export PATH
cd "$(dirname "$0")/.."

IDENTIFIER="app.pult.desktop"
BUILT="target/release/bundle/macos/Pult.app"
DEST="/Applications/Pult.app"
STAGING="/Applications/Pult.app.installing"
PREVIOUS="/Applications/Pult.app.previous"
EXECUTABLE="Contents/MacOS/pult-app"

log() {
    printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*"
}

fail() {
    log "error: $*" >&2
    exit 1
}

usage() {
    cat <<'EOF'
Usage: scripts/bundle.sh [--no-install]

Builds target/release/bundle/macos/Pult.app with `npm run tauri build`, checks that it is
ad-hoc signed as app.pult.desktop, and installs it as /Applications/Pult.app.

  --no-install   build and verify only; leave /Applications untouched
  -h, --help     show this help

Installing refuses to run while Pult is open; quit Pult first.
EOF
}

install=1
for arg in "$@"; do
    case "$arg" in
        --no-install) install=0 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            usage >&2
            exit 2
            ;;
    esac
done

pult_running() {
    /bin/ps -axo comm= | grep -Fqx "$DEST/$EXECUTABLE"
}

# Refuse early, before a long build, if the installed app is open.
if [ "$install" -eq 1 ] && pult_running; then
    fail "Pult is running from $DEST; quit it and run this again."
fi

log "==> npm run tauri build (app bundle only)"
rm -rf "$BUILT"
npm run tauri build -- --bundles app

[ -x "$BUILT/$EXECUTABLE" ] || fail "no executable at $BUILT/$EXECUTABLE"

log "==> verifying the signature of $BUILT"
codesign --verify --deep --strict "$BUILT" || fail "codesign --verify failed for $BUILT"
signed_as=$(codesign -dv "$BUILT" 2>&1 | sed -n 's/^Identifier=//p')
[ "$signed_as" = "$IDENTIFIER" ] ||
    fail "bundle is signed as '$signed_as', expected '$IDENTIFIER'"
log "signed as $signed_as"

if [ "$install" -eq 0 ]; then
    log "Built $BUILT (not installed)."
    exit 0
fi

# Check again: the app may have been opened during the build.
if pult_running; then
    fail "Pult is running from $DEST; quit it and run this again."
fi

log "==> installing into $DEST"
rm -rf "$STAGING" "$PREVIOUS"
if ! ditto "$BUILT" "$STAGING"; then
    rm -rf "$STAGING"
    fail "copying into $STAGING failed; $DEST is unchanged"
fi
if [ -e "$DEST" ]; then
    mv "$DEST" "$PREVIOUS"
fi
if ! mv "$STAGING" "$DEST"; then
    if [ -e "$PREVIOUS" ]; then
        mv "$PREVIOUS" "$DEST"
    fi
    fail "moving the new bundle into $DEST failed; the previous app was restored"
fi
rm -rf "$PREVIOUS"

version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$DEST/Contents/Info.plist")
log "Installed Pult $version at $DEST."
