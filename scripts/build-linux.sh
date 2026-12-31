#!/usr/bin/env bash
# Builds build/linux/SelfRemote-Hilfe-Linux.AppImage: one file without installation.
# It belongs to the server it is downloaded from, see container/src/server-block.js.
#
# Runs in a fresh almalinux:8 container, so the program also starts on older systems:
#   docker run --rm -v "$PWD:/src" -v "$PWD/build/linux-cache:/cache" almalinux:8 bash /src/scripts/build-linux.sh
#
# CACHE keeps downloads and libraries, WORK the Rust build. Arguments: "deps" stops after the libraries, "test", "lock".
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CACHE="${CACHE:-/cache}"
WORK="${WORK:-$CACHE/target}"
OUT="$ROOT/build/linux"
PREFIX="$CACHE/prefix"
JOBS="${JOBS:-$(nproc)}"
[ "$(uname -m)" = x86_64 ] || { echo "Only x86_64 is supported"; exit 1; }
mkdir -p "$CACHE/dl" "$WORK" "$OUT" "$PREFIX"

if ! command -v nasm >/dev/null; then
  dnf install -y -q dnf-plugins-core >/dev/null
  dnf config-manager --set-enabled powertools
  dnf install -y -q xz make nasm pkgconf-pkg-config squashfs-tools patch libva-devel pipewire-devel pulseaudio-libs-devel libxkbcommon-x11 file \
    gcc-toolset-13-gcc gcc-toolset-13-gcc-c++ gcc-toolset-13-libstdc++-devel >/dev/null
fi
set +u; . /opt/rh/gcc-toolset-13/enable; set -u

# name, sha256, address
fetch() {
  local file="$CACHE/dl/$1"
  [ -s "$file" ] || curl -fsSL --retry 3 -o "$file" "$3"
  echo "$2  $file" | sha256sum -c --quiet
}
fetch ffmpeg.tar.xz 089bc60fb59d6aecc5d994ff530fd0dcb3ee39aa55867849a2bbc4e555f9c304 https://ffmpeg.org/releases/ffmpeg-7.1.2.tar.xz
fetch openh264.tar.gz 558544ad358283a7ab2930d69a9ceddf913f4a51ee9bf1bfb9e377322af81a69 https://github.com/cisco/openh264/archive/refs/tags/v2.6.0.tar.gz
fetch nv.tar.gz 2974b91062197e0527dffa3aadd8fe3bfa6681ae45f5ff9181bc0ca6479abd59 https://github.com/FFmpeg/nv-codec-headers/releases/download/n11.1.5.3/nv-codec-headers-11.1.5.3.tar.gz
fetch runtime 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64

if [ ! -e "$PREFIX/.done" ]; then
  T="$(mktemp -d)"
  tar -xf "$CACHE/dl/openh264.tar.gz" -C "$T"; tar -xf "$CACHE/dl/nv.tar.gz" -C "$T"; tar -xf "$CACHE/dl/ffmpeg.tar.xz" -C "$T"
  mkdir -p "$PREFIX/licenses"
  make -s -C "$T"/nv-codec-headers-* install PREFIX="$PREFIX"
  make -s -C "$T"/openh264-* -j"$JOBS" OS=linux ARCH=x86_64 PREFIX="$PREFIX" install-static >/dev/null
  cp "$T"/openh264-*/LICENSE "$PREFIX/licenses/openh264.txt"
  # LGPL parts only: hardware encoders, sound and the conversion of colors.
  ( cd "$T"/ffmpeg-* && PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig" ./configure --prefix="$PREFIX" --quiet \
      --disable-everything --disable-autodetect --disable-programs --disable-doc --disable-network \
      --disable-avdevice --disable-avformat --disable-avfilter --disable-swresample --disable-postproc \
      --enable-pic --enable-vaapi --enable-ffnvcodec --enable-nvenc \
      --enable-encoder=h264_vaapi,h264_nvenc,aac
    make -s -j"$JOBS" >/dev/null && make -s install >/dev/null && cp COPYING.LGPLv2.1 "$PREFIX/licenses/ffmpeg.txt" )
  rm -rf "$T"; touch "$PREFIX/.done"
fi
# The window layer does not notice its new size under Wayland.
fetch iced_winit.crate 7589888c8e951899cc688247a69933bb7a0511f0b4b2e122ac3fcd5dacb37f72 https://static.crates.io/crates/iced_winit/iced_winit-0.14.1.crate
rm -rf "$CACHE/iced_winit"; mkdir "$CACHE/iced_winit"
tar -xf "$CACHE/dl/iced_winit.crate" -C "$CACHE/iced_winit" --strip-components=1
patch -s -p1 -d "$CACHE/iced_winit" < "$ROOT/crates/selfremote-linux/patches/iced-winit-resize.patch"
[ "${1:-}" != deps ] || exit 0

if ! command -v cargo >/dev/null; then
  export RUSTUP_HOME="$CACHE/rustup" CARGO_HOME="$CACHE/cargo" PATH="$CACHE/cargo/bin:$PATH"
  command -v cargo >/dev/null || curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain 1.92.0 --no-modify-path
fi
VERSION="$(sed -n '/\[workspace.package\]/,/^version/s/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml")"
CRATE="$ROOT/crates/selfremote-linux"
export NATIVE_PREFIX="$PREFIX" SELFREMOTE_ANY_SERVER=1 CARGO_TARGET_DIR="$WORK"
FLAGS=(--config "patch.crates-io.iced_winit.path='$CACHE/iced_winit'" --release -j "$JOBS")
cd "$CRATE"
# "lock" renews Cargo.lock, which belongs to the changed crate above.
if [ "${1:-}" = lock ]; then exec cargo check "${FLAGS[@]}"; fi
if [ "${1:-}" = test ]; then exec cargo test --locked "${FLAGS[@]}"; fi
cargo build --locked "${FLAGS[@]}"

# The AppImage: runtime, compressed folder, 64 bytes version, 512 bytes server.
DIR="$(mktemp -d)"
install -Dm755 "$WORK/release/selfremote-hilfe" "$DIR/usr/bin/selfremote-hilfe"
for lib in libxcb-xkb.so.1 libxkbcommon.so.0 libxkbcommon-x11.so.0; do
  install -Dm755 "/usr/lib64/$lib" "$DIR/usr/lib/$lib"
done
install -Dm644 "$CRATE/assets/selfremote-hilfe.desktop" "$DIR/selfremote-hilfe.desktop"
sed -i "s/@VERSION@/$VERSION/" "$DIR/selfremote-hilfe.desktop"
install -Dm644 "$ROOT/apps/windows/Admin/Resources/AppIcon.png" "$DIR/selfremote-hilfe.png"
ln -s selfremote-hilfe.png "$DIR/.DirIcon"
ln -s usr/bin/selfremote-hilfe "$DIR/AppRun"
install -Dm644 "$ROOT/LICENSE" "$DIR/usr/share/doc/selfremote-hilfe/LICENSE"
install -m644 /usr/share/licenses/libxkbcommon/LICENSE "$DIR/usr/share/doc/selfremote-hilfe/libxkbcommon.txt"
install -m644 "$CRATE/assets/libxcb-license.txt" "$DIR/usr/share/doc/selfremote-hilfe/libxcb.txt"
install -m644 "$PREFIX"/licenses/* "$ROOT/apps/windows/Admin/Resources/Fonts/OFL.txt" "$DIR/usr/share/doc/selfremote-hilfe/"
RESULT="$OUT/SelfRemote-Hilfe-Linux.AppImage"
mksquashfs "$DIR" "$WORK/app.squashfs" -all-root -noappend -no-xattrs -comp gzip -b 128K -no-progress >/dev/null
{
  cat "$CACHE/dl/runtime" "$WORK/app.squashfs"
  printf '%-64s' "SELFREMOTE-VERSION-1
$VERSION
"
  printf '%-512s' "SELFREMOTE-SERVER-1


"
} > "$RESULT"
chmod 755 "$RESULT"
rm -rf "$DIR"
[ "$(tail -c 512 "$RESULT" | head -c 19)" = SELFREMOTE-SERVER-1 ] || { echo "The server block is not at the end"; exit 1; }
echo "$RESULT $VERSION $(stat -c %s "$RESULT") bytes"
