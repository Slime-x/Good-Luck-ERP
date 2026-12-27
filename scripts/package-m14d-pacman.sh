#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Package an already built Tauri executable with a fixed set of install paths.
binary=$(realpath "${1:?Pass the built x86-64 desktop executable}")
release=${2:?Pass package release 1 for published M13 or 2 for the M14d candidate}
destination=$(realpath -m "${3:?Pass the output directory}")
[[ $release =~ ^[1-2]$ ]]
readelf -h "$binary" | rg -q 'Machine:.*X86-64'
# makepkg records its absolute build directory in the archive. Use one stable path
# for repeated packaging and fail if it is already in use.
stage=/tmp/glf-m14d-pacman-build
mkdir -m700 "$stage"
trap 'rm -rf -- "$stage"' EXIT
install -m755 "$binary" "$stage/good-luck-footwear-erp"
install -m644 src-tauri/icons/128x128.png "$stage/erp.png"
cat > "$stage/good-luck-footwear-erp.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=Good Luck Footwear ERP
Exec=good-luck-footwear-erp
Icon=good-luck-footwear-erp
Terminal=false
Categories=Office;
EOF
cat > "$stage/PKGBUILD" <<EOF
pkgname=good-luck-footwear-erp
pkgver=0.1.0
pkgrel=$release
pkgdesc='Offline desktop workspace for Good Luck Footwear'
arch=('x86_64')
depends=('webkit2gtk-4.1' 'gtk3' 'glibc' 'gcc-libs' 'hicolor-icon-theme')
options=('!strip' '!debug')
package() {
  install -Dm755 ../good-luck-footwear-erp "\$pkgdir/usr/bin/good-luck-footwear-erp"
  install -Dm644 ../erp.png "\$pkgdir/usr/share/icons/hicolor/128x128/apps/good-luck-footwear-erp.png"
  install -Dm644 ../good-luck-footwear-erp.desktop "\$pkgdir/usr/share/applications/good-luck-footwear-erp.desktop"
}
EOF
mkdir -p "$destination"
# Pin the archive timestamps and compressor options. The compiler's ELF input is checked separately.
cp /etc/makepkg.conf "$stage/makepkg.conf"
cat >> "$stage/makepkg.conf" <<'EOF'
PKGEXT='.pkg.tar.zst'
COMPRESSZST=(zstd -c -T1 -19 -)
EOF
cd "$stage"
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-1798156800} PKGDEST="$destination" \
  makepkg --config "$stage/makepkg.conf" --nodeps --noconfirm
