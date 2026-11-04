#!/bin/sh
# Builds the file manager the Apps shelf's Files diskette hands the screen over to: DinguxCommander
# (https://github.com/od-contrib/commander, GPL-3.0, the commit below), from its source, against
# the SDL scripts/build-psp.sh builds for PPSSPP (the handhelds' Mali video driver), with FreeType
# and SDL_image (stb only, so no more libraries) built in. Run from the repository root, with
# docker:
#
#   EGL_STUB=libEGL.so.1 scripts/build-files.sh OUT
#
# writes OUT/System/commander/ for the card's System/: DinguxCommander and its res/. It runs on
# the SDL in System/psp/, which build-psp.sh puts there.
set -eu

COMMANDER=a6ef30e
SDL_IMAGE=release-2.8.2
FREETYPE=VER-2-13-2
KNULLI=7dabcbbfaa93512530e99a130e40ab1e4166987a
PATCHES="0001-add-video-malifb-driver 0002-enable_no_signal_handlers 0002-mali-fbdev-Implemented-MALI-Zero-Copy-fbdev-rotation 0003-No-need-to-set-glClearColor-at-all 0004-Rework-blitter-thread-sync 0005-additional-mali-fixes 0006-refactoring 0007-no-MSAA 0008-add-sRGB 0009-memleak-fix 0010-blitter-only-with-rotation"

out="${1:?usage: build-files.sh OUT}"
here="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT HUP INT TERM

if [ -z "${EGL_STUB:-}" ]; then
	echo "build-files: EGL_STUB, a libEGL.so.1 from the handheld (adb pull /usr/lib/libEGL.so.1), is needed to link" >&2
	exit 1
fi
cp "$EGL_STUB" "$work/libEGL.so"
cp "$here/third_party/psp/sdl-cartridge.patch" "$work/"

cat > "$work/build.sh" <<EOF
set -e
sed -i "/security/d" /etc/apt/sources.list
dpkg --add-architecture arm64
apt-get update -qq >/dev/null
apt-get install -y -qq gcc-aarch64-linux-gnu g++-aarch64-linux-gnu make git curl patch python3 >/dev/null
# cmake 3.21 or later for DinguxCommander: bullseye's is older
curl -fsSL https://github.com/Kitware/CMake/releases/download/v3.27.9/cmake-3.27.9-linux-x86_64.tar.gz | tar xz -C /opt
export PATH=/opt/cmake-3.27.9-linux-x86_64/bin:\$PATH
mkdir -p /sysroot /tmp/d && cd /tmp/d
apt-get download libasound2:arm64 libasound2-dev:arm64 >/dev/null
for f in *.deb; do dpkg -x \$f /sysroot; done
P=/work/prefix
TC="-DCMAKE_SYSTEM_NAME=Linux -DCMAKE_SYSTEM_PROCESSOR=aarch64 -DCMAKE_C_COMPILER=aarch64-linux-gnu-gcc -DCMAKE_CXX_COMPILER=aarch64-linux-gnu-g++ -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX=\$P -DCMAKE_PREFIX_PATH=\$P -DCMAKE_FIND_ROOT_PATH=\$P"

cd /work
git clone -q --depth 1 --branch release-2.30.6 https://github.com/libsdl-org/SDL.git SDL
cd SDL
for p in $PATCHES; do
  curl -fsSL https://raw.githubusercontent.com/knulli-cfw/knulli-linux/$KNULLI/board/allwinner/h700/patches/sdl2/\$p.patch | patch -p1 -s
done
patch -p1 -s < /work/sdl-cartridge.patch
mkdir -p build && cd build
cmake .. \$TC \\
  -DCMAKE_C_FLAGS="-I/work/SDL/src/video/khronos -I/sysroot/usr/include" \\
  -DCMAKE_SHARED_LINKER_FLAGS=-L/work \\
  -DSDL_MALI=ON -DVIDEO_MALI=ON -DSDL_X11=OFF -DSDL_WAYLAND=OFF -DSDL_KMSDRM=OFF -DSDL_VIVANTE=OFF \\
  -DSDL_OPENGL=OFF -DSDL_OPENGLES=ON -DSDL_VULKAN=OFF -DSDL_PULSEAUDIO=OFF -DSDL_JACK=OFF \\
  -DSDL_PIPEWIRE=OFF -DSDL_SNDIO=OFF -DSDL_ALSA=ON -DSDL_ALSA_SHARED=ON -DSDL_STATIC=OFF \\
  -DSDL_TEST=OFF -DSDL_LIBUDEV=OFF -DSDL_DBUS=OFF -DSDL_IBUS=OFF -DSDL_RPATH=OFF \\
  -DALSA_INCLUDE_DIR=/sysroot/usr/include -DALSA_LIBRARY=/sysroot/usr/lib/aarch64-linux-gnu/libasound.so.2 >/dev/null
make -j8 >/dev/null && make install >/dev/null

cd /work
git clone -q --depth 1 --branch $FREETYPE https://gitlab.freedesktop.org/freetype/freetype.git
cmake -S freetype -B freetype/build \$TC -DBUILD_SHARED_LIBS=OFF -DCMAKE_POSITION_INDEPENDENT_CODE=ON \\
  -DFT_DISABLE_ZLIB=ON -DFT_DISABLE_BZIP2=ON -DFT_DISABLE_PNG=ON -DFT_DISABLE_HARFBUZZ=ON -DFT_DISABLE_BROTLI=ON >/dev/null
cmake --build freetype/build -j8 >/dev/null && cmake --install freetype/build >/dev/null

git clone -q --depth 1 --branch $SDL_IMAGE https://github.com/libsdl-org/SDL_image.git
cmake -S SDL_image -B SDL_image/build \$TC -DBUILD_SHARED_LIBS=OFF -DSDL2IMAGE_BACKEND_STB=ON \\
  -DSDL2IMAGE_VENDORED=OFF -DSDL2IMAGE_SAMPLES=OFF -DSDL2IMAGE_AVIF=OFF -DSDL2IMAGE_JXL=OFF \\
  -DSDL2IMAGE_TIF=OFF -DSDL2IMAGE_WEBP=OFF -DSDL2IMAGE_DEPS_SHARED=OFF >/dev/null
cmake --build SDL_image/build -j8 >/dev/null && cmake --install SDL_image/build >/dev/null

git clone -q https://github.com/od-contrib/commander.git
cd commander && git checkout -q $COMMANDER
# upstream names the image viewer's gamepad hold as the commander's, which does not compile
sed -i 's/^bool CCommander::gamepadHold/bool ImageViewer::gamepadHold/' image_viewer.cpp
cmake -S . -B build \$TC -DTARGET_PLATFORM=host -DWITH_SYSTEM_SDL_TTF=OFF \\
  -DFREETYPE_LIBRARY=\$P/lib/libfreetype.a -DFREETYPE_INCLUDE_DIRS=\$P/include/freetype2 \\
  -DSDL2_IMAGE_LIBRARY=\$P/lib/libSDL2_image.a -DSDL2_IMAGE_INCLUDE_DIR=\$P/include/SDL2 \\
  -DPATH_DEFAULT='"/mnt/sdcard"' -DPATH_DEFAULT_RIGHT='"/mnt/sdcard"' -DFILE_SYSTEM='"/dev/mmcblk0p7"' \\
  -DCMAKE_EXE_LINKER_FLAGS="-Wl,--unresolved-symbols=ignore-in-shared-libs" >/dev/null
cmake --build build -j8 >/dev/null
aarch64-linux-gnu-strip build/commander
cp build/commander /work/DinguxCommander
cp -R res /work/res
chown -R $(id -u):$(id -g) /work
EOF
docker run --rm --platform linux/amd64 -v "$work":/work -w /work rust:1-bullseye sh /work/build.sh

dest="$out/System/commander"
mkdir -p "$dest"
cp "$work/DinguxCommander" "$dest/"
cp -R "$work/res" "$dest/"
echo "build-files: wrote $dest"
