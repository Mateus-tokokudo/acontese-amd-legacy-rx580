#!/usr/bin/env bash
# compilar.sh <pasta de trabalho>: baixa o Mesa 26.3.3, aplica radv-acontese.patch e compila só o driver Vulkan da AMD (RADV).
# A libdrm e as partes dri3 e present da libxcb entram dentro do driver: as do Ubuntu 24.04 e do Debian 12 e 13 são velhas demais para ele.
# Precisa de: gcc, make, ninja, meson, python (mako, pyyaml, packaging), glslang, xcb-proto e os cabeçalhos de libelf, expat, zstd, xcb e libudev.
set -euo pipefail
AQUI=$(cd "$(dirname "$0")" && pwd); V=26.3.3; SHA=36d5dd6f96244ceb3ab27e93cd20da63c8c57800151d032955d4d7adc81df025
mkdir -p "${1:?uso: compilar.sh <pasta de trabalho>}"; cd "$1"
pega() { [[ -s ${1##*/} ]] || curl -fLO "$1"; echo "$2  ${1##*/}" | sha256sum -c -; }
if [[ ! -d mesa-$V ]]; then
  pega https://archive.mesa3d.org/mesa-$V.tar.xz $SHA
  tar xf mesa-$V.tar.xz; patch -d mesa-$V -p1 < "$AQUI/radv-acontese.patch"
  # Só serve para a tecla de captura do Mesa, e várias distribuições não instalam a libxcb-keysyms junto com o driver delas.
  sed -i "s/dependency('xcb-keysyms', required : false)/null_dep/" mesa-$V/meson.build
fi
# -mtls-dialect=gnu: sem isso o Mesa escolhe a forma nova, e o driver passa a exigir a glibc do sistema em que foi compilado.
F=$PWD/mesa-$V; C="-march=x86-64-v3 -mtls-dialect=gnu -include $AQUI/glibc_antiga.h -ffile-prefix-map=$F=mesa -ffile-prefix-map=$PWD=. -ffile-prefix-map=$AQUI=."
cc -O2 -fPIC -c "$AQUI/glibc_antiga.c" -o glibc_antiga.o
DRM=libdrm-2.4.134; XCB=libxcb-1.17.0
if [[ ! -f pc/xcb-present.pc ]]; then
  pega https://dri.freedesktop.org/libdrm/$DRM.tar.xz ac5e74d157830eb8bee44c6a6bf3ad49774ef0dd2a72bdad74a8f20308b52a95
  pega https://xorg.freedesktop.org/archive/individual/lib/$XCB.tar.xz 599ebf9996710fea71622e6e184f3a8ad5b43d0e5fa8c4e407123c88a59a6d55
  rm -rf $DRM $XCB drm pc fixas; tar xf $DRM.tar.xz; tar xf $XCB.tar.xz; mkdir -p pc fixas/xcb
  meson setup drm $DRM --prefix=/usr -Dbuildtype=release -Ddefault_library=static -Dauto_features=disabled -Damdgpu=enabled -Dtests=false -Dc_args="$C"
  ninja -C drm ${JOBS:+-j $JOBS}
  (cd $XCB && ./configure --prefix=/usr --enable-static --disable-shared --with-pic --disable-devel-docs CFLAGS="-O2 $C" && make -C src -j "${JOBS:-4}")
  cp $XCB/src/*.h fixas/xcb/
  for x in dri3 present; do
    cp $XCB/src/.libs/libxcb-$x.a fixas/
    printf 'Name: xcb-%s\nDescription: xcb-%s\nVersion: %s\nRequires: xcb\nLibs: -L%s -lxcb-%s\nCflags: -I%s\n' $x $x ${XCB#*-} "$PWD/fixas" $x "$PWD/fixas" > pc/xcb-$x.pc
  done
fi
export PKG_CONFIG_PATH=$PWD/drm/meson-uninstalled:$PWD/pc${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}
[[ -f obra/build.ninja ]] || meson setup obra "$F" --prefix=/usr -Dbuildtype=release -Dvulkan-drivers=amd -Dgallium-drivers= -Dllvm=disabled -Dplatforms=x11 \
  -Dopengl=false -Dgles1=disabled -Dgles2=disabled -Degl=disabled -Dglx=disabled -Dgbm=disabled -Dvideo-codecs= -Dvulkan-layers= -Dtools= \
  -Dbuild-tests=false -Dvalgrind=disabled -Dlibunwind=disabled -Ddisplay-info=disabled -Dspirv-tools=disabled \
  -Dc_args="$C" -Dcpp_args="$C" -Dc_link_args=-static-libgcc -Dcpp_link_args="-static-libstdc++ -static-libgcc $PWD/glibc_antiga.o"
ninja -C obra ${JOBS:+-j $JOBS} src/amd/vulkan/libvulkan_radeon.so
cp obra/src/amd/vulkan/libvulkan_radeon.so . && strip --strip-unneeded libvulkan_radeon.so
sha256sum libvulkan_radeon.so
