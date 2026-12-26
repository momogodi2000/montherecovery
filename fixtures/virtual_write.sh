#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Destructive tests on a loop device created here, on a CI runner only.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true ]]
work=$(mktemp -d)
image="$work/synthetic.img"
truncate -s 128M "$image"
device=$(sudo losetup --find --show "$image")
[[ "$device" =~ ^/dev/loop[0-9]+$ ]]
old_group=$(stat -c %g "$device")
old_mode=$(stat -c %a "$device")
restore() {
    sudo chmod "$old_mode" "$device"
    sudo chgrp "$old_group" "$device"
    sudo losetup --detach "$device"
    rm -rf "$work"
}
trap restore EXIT
sudo chgrp "$(id -g)" "$device"
sudo chmod g+rw "$device"
for test in format_a_new_loop_device erase_io_on_a_new_loop_device; do
    MONTHE_TEST_LOOP="$device" cargo test --locked -p privileged-helper \
        --features device-write,device-format --lib "$test" -- --ignored --nocapture \
        2>&1 | tee "$work/log" || { echo "::error::$test%0A$(tail -15 "$work/log" | sed ':a;N;$!ba;s/\n/%0A/g')"; exit 1; }
done
echo "loop device format and overwrite passed"
