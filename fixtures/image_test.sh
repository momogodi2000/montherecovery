#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-or-later
# Crée une image EXT4 de 64 Mio contenant une photo et un schéma supprimés.
# Usage : sh scripts/image_test.sh photo.jpg schema.png
set -eu
[ $# -eq 2 ] || { echo "usage : $0 photo.jpg schema.png" >&2; exit 2; }
[ ! -e usb.img ] || { echo "usb.img existe deja" >&2; exit 1; }
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
cp "$1" "$d/photo.jpg"; cp "$2" "$d/schema.png"
sha256sum "$d/photo.jpg" "$d/schema.png"
dd if=/dev/zero of=usb.img bs=1M count=64 status=none
mkfs.ext4 -q -F -d "$d" usb.img
debugfs -w -R "rm photo.jpg" usb.img
debugfs -w -R "rm schema.png" usb.img
sha256sum usb.img
