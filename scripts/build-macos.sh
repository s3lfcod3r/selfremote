#!/usr/bin/env bash
# Builds build/macos/SelfRemote-Hilfe-Mac.zip and SelfRemote-Admin-Mac.zip on a Mac: the help program and the
# program of the person who helps, for macOS 14 and newer and both processor types, signed ad hoc. They belong to
# nobody until a server writes its address into them.
#   scripts/build-macos.sh [core|swift|package]    without a word everything
#   scripts/build-macos.sh tools                   afterwards: what only the tests need, never part of the zip
# Needs Xcode 16, Rust and Node 24.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="1.7.0"
OUT="$ROOT/build/macos"
MAC="$ROOT/apps/macos"
PLACE="Contents/Resources/en.lproj/locversion.plist"
FONTS="$ROOT/apps/windows/Admin/Resources/Fonts"
CARGO_OUT="${CARGO_TARGET_DIR:-$ROOT/target}"
export MACOSX_DEPLOYMENT_TARGET=14.0
STEP="${1:-all}"

# All that differs between the two programs.
choose() {
  case "$1" in
    help) NAME="SelfRemote-Hilfe"; PRODUCT="SelfRemoteHilfe"; ID="com.selfremote.help"; TEXTS="$MAC"; WORDS="help-mac" ;;
    admin) NAME="SelfRemote-Admin"; PRODUCT="SelfRemoteAdmin"; ID="com.selfremote.admin"; TEXTS="$MAC/admin"; WORDS="admin-mac" ;;
  esac
  APP="$OUT/$NAME.app"
  ZIP="$OUT/$NAME-Mac.zip"
}

say() { printf '\n==> %s\n' "$*"; }
stop() { echo "ERROR: $*" >&2; exit 1; }
tool() { node "$MAC/tools/package.mjs" "$@"; }

# $1: name of the library, then what cargo gets in addition
build_library() {
  local name="$1" target made=()
  shift
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    # ANY_SERVER belongs to the server it is downloaded from.
    SELFREMOTE_ANY_SERVER=1 cargo rustc --locked --manifest-path "$ROOT/Cargo.toml" -p selfremote-core \
      --release --lib --crate-type staticlib --target "$target" "$@"
    # Both kinds have the same name for cargo.
    cp "$CARGO_OUT/$target/release/libselfremote_core.a" "$OUT/core/$name-$target.a"
    made+=("$OUT/core/$name-$target.a")
  done
  lipo -create "${made[@]}" -output "$OUT/core/lib$name.a"
  rm -f "${made[@]}"
}

build_core() {
  mkdir -p "$OUT/core"
  say "Core of the help program: can be controlled and controls nobody"
  build_library selfremote_core --features help
  say "Core of the admin program"
  build_library selfremote_admin_core
}

build_swift() {
  say "$NAME for both processor types"
  local arch folder made=()
  for arch in arm64 x86_64; do
    folder="$(swift build --package-path "$MAC" -c release --arch "$arch" --show-bin-path)"
    # Swift does not notice a new core.
    rm -f "$folder/$PRODUCT"
    swift build --package-path "$MAC" -c release --arch "$arch" --product "$PRODUCT"
    made+=("$folder/$PRODUCT")
  done
  lipo -create "${made[@]}" -output "$OUT/$NAME"
  lipo "$OUT/$NAME" -verify_arch arm64 x86_64
}

make_icon() {
  local set="$OUT/AppIcon.iconset" size
  rm -rf "$set"; mkdir -p "$set"
  for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$ROOT/assets/logo.png" --out "$set/icon_${size}x${size}.png" >/dev/null
    sips -z "$((size * 2))" "$((size * 2))" "$ROOT/assets/logo.png" --out "$set/icon_${size}x${size}@2x.png" >/dev/null
  done
  iconutil -c icns "$set" -o "$APP/Contents/Resources/AppIcon.icns"
  rm -rf "$set"
}

make_bundle() {
  local strings place
  say "$NAME.app"
  rm -rf "$APP"
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/Fonts"
  cp "$OUT/$NAME" "$APP/Contents/MacOS/$NAME"
  strip -x "$APP/Contents/MacOS/$NAME"
  cp "$ROOT/apps/windows/Admin/Resources/AppIcon.png" "$APP/Contents/Resources/Logo.png"
  cp "$FONTS"/Exo2-*.ttf "$FONTS/IBMPlexMono-Medium.ttf" "$FONTS/SelfWordmark-Bold.ttf" "$FONTS/OFL.txt" "$APP/Contents/Resources/Fonts/"
  cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE.txt"
  make_icon
  sed "s/@VERSION@/$VERSION/g" "$TEXTS/Info.plist" > "$APP/Contents/Info.plist"
  for strings in "$TEXTS"/*.strings; do
    place="$APP/Contents/Resources/$(basename "$strings" .strings).lproj"
    mkdir -p "$place"; cp "$strings" "$place/InfoPlist.strings"
  done
  cp "$ROOT/languages/$WORDS.tsv" "$APP/Contents/Resources/languages.tsv"
  plutil -lint "$APP/Contents/Info.plist" "$APP"/Contents/Resources/*.lproj/InfoPlist.strings
  # The rules of codesign leave out exactly this name, so a server can fill it later.
  tool empty "$APP/$PLACE"
  chmod -R u=rwX,go=rX "$APP"
  xattr -cr "$APP"
}

check_signature() { codesign --verify --deep --strict --verbose=2 "$1" || stop "the signature of $1 is broken"; }

# Throwaway address and key, only to see that nothing breaks.
TEST_ADDRESS="https://help.example.net"
TEST_KEY="$(printf 'ab%.0s' $(seq 32))"

sign_bundle() {
  say "Signature, before and after a server was entered"
  codesign --force --sign - --options runtime --identifier "$ID" "$APP"
  check_signature "$APP"
  local copy="$OUT/check/$NAME.app"
  rm -rf "$OUT/check"; mkdir -p "$OUT/check"
  ditto "$APP" "$copy"
  tool block "$copy/$PLACE" "$TEST_ADDRESS" "$TEST_KEY"
  check_signature "$copy"
  # The other way round: every other file has to be sealed, otherwise the check above says nothing.
  echo " " >> "$copy/Contents/Resources/LICENSE.txt"
  if codesign --verify --deep --strict "$copy" 2>/dev/null; then stop "changed files are not noticed"; fi
  rm -rf "$OUT/check"
}

# Unpacks in both usual ways and compares with the folder `$2`.
check_unpacking() {
  local zip="$1" expected="$2" way
  for way in ditto unzip; do
    rm -rf "$OUT/check/$way"; mkdir -p "$OUT/check/$way"
    if [ "$way" = ditto ]; then ditto -xk "$zip" "$OUT/check/$way"; else unzip -q "$zip" -d "$OUT/check/$way"; fi
    diff -r "$expected" "$OUT/check/$way/$NAME.app" || stop "$way unpacks something else"
    [ -x "$OUT/check/$way/$NAME.app/Contents/MacOS/$NAME" ] || stop "$way loses the permission to start"
    check_signature "$OUT/check/$way/$NAME.app"
  done
}

make_zip() {
  say "$(basename "$ZIP")"
  rm -f "$ZIP"
  # -n: files with this ending are stored as they are, the server writes into one of them.
  (cd "$OUT" && zip -q -X -y -r -n .plist "$ZIP" "$NAME.app")
  tool finish "$ZIP" "$VERSION"
  rm -rf "$OUT/check"; mkdir -p "$OUT/check"
  check_unpacking "$ZIP" "$APP"

  cp "$ZIP" "$OUT/check/filled.zip"
  tool fill "$OUT/check/filled.zip" "$TEST_ADDRESS" "$TEST_KEY"
  [ "$(stat -f %z "$ZIP")" = "$(stat -f %z "$OUT/check/filled.zip")" ] || stop "a filled zip has another size"
  ditto "$APP" "$OUT/check/expected.app"
  tool block "$OUT/check/expected.app/$PLACE" "$TEST_ADDRESS" "$TEST_KEY"
  check_unpacking "$OUT/check/filled.zip" "$OUT/check/expected.app"
  rm -rf "$OUT/check"
  shasum -a 256 "$ZIP"
}

build_tools() {
  say "Tools for the tests"
  local tools="$OUT/test" copy="$ROOT/build/preview" kind folder preview
  rm -rf "$tools" "$copy"; mkdir -p "$tools/preview" "$copy"
  # Its own core, because no program for the Mac offers a command line.
  SELFREMOTE_ANY_SERVER=1 cargo rustc --locked --manifest-path "$ROOT/Cargo.toml" -p selfremote-core \
    --release --lib --crate-type staticlib --target aarch64-apple-darwin --features help,test-terminal
  cp "$CARGO_OUT/aarch64-apple-darwin/release/libselfremote_core.a" "$OUT/core/libselfremote_stand_in.a"
  clang -arch arm64 -mmacosx-version-min=14.0 -I "$ROOT/crates/selfremote-core/include" "$MAC/tools/core-check.c" \
    -L "$OUT/core" -lselfremote_stand_in -liconv -framework Security -framework SystemConfiguration \
    -framework CoreFoundation -framework IOKit -framework AppKit -o "$tools/core-check"
  swiftc -O -swift-version 5 -target arm64-apple-macosx14.0 "$MAC/tools/session/desk.swift" -o "$tools/desk"

  # The same pages with another start. As deep as apps/macos, so that the paths in Package.swift still fit.
  cp "$MAC/Package.swift" "$copy/"
  cp -R "$MAC/Sources" "$MAC/Tests" "$copy/"
  cp "$MAC/tools/preview/main.swift" "$copy/Sources/Hilfe/main.swift"
  cp "$MAC/tools/preview/admin.swift" "$copy/Sources/Admin/main.swift"
  # Made-up values have to be put in from outside. Only in this copy.
  sed -i '' 's/private(set) var/var/' "$copy"/Sources/Admin/*Session.swift "$copy"/Sources/Admin/*Model.swift
  for kind in help admin; do
    choose "$kind"
    preview="$tools/preview/$NAME.app"
    swift build --package-path "$copy" -c release --arch arm64 --product "$PRODUCT"
    folder="$(swift build --package-path "$copy" -c release --arch arm64 --show-bin-path)"
    ditto "$APP" "$preview"
    cp "$folder/$PRODUCT" "$preview/Contents/MacOS/$NAME"
    codesign --force --sign - "$preview"
  done
}

both() {
  local kind step
  for kind in help admin; do
    choose "$kind"
    for step in "$@"; do "$step"; done
  done
}

[ "$(uname -s)" = Darwin ] || stop "this needs a Mac"
case "$STEP" in
  all) build_core; both build_swift make_bundle sign_bundle make_zip ;;
  core) build_core ;;
  swift) both build_swift ;;
  package) both make_bundle sign_bundle make_zip ;;
  tools) build_tools ;;
  *) stop "unknown step: $STEP" ;;
esac
