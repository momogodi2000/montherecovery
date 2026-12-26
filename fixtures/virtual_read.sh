#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
[[ "$GITHUB_ACTIONS" == true ]]
work=$(mktemp -d)
image="$work/synthetic.img"
truncate -s 64M "$image"
before=$(sha256sum "$image")
device=$(sudo losetup --find --show --read-only "$image")
trap 'sudo losetup --detach "$device"' EXIT
[[ "$device" =~ ^/dev/loop[0-9]+$ ]]
old_group=$(stat -c %g "$device")
old_mode=$(stat -c %a "$device")
restore() {
    sudo chmod "$old_mode" "$device"
    sudo chgrp "$old_group" "$device"
    sudo losetup --detach "$device"
}
trap restore EXIT
sudo chgrp "$(id -g)" "$device"
sudo chmod g+r "$device"
MONTHE_TEST_LOOP="$device" cargo test --locked -p monthe-reader --test virtual_media -- --ignored
[[ "$(sha256sum "$image")" == "$before" ]]
