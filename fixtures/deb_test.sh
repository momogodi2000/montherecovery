#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Installs, starts, reinstalls and removes the Debian package on a disposable CI runner.
# usage: deb_test.sh <package.deb>
set -euo pipefail
deb=$(realpath "$1")
sudo apt-get install -y "$deb" xvfb
package=$(dpkg-deb -f "$deb" Package)
for file in /usr/bin/monthe-recovery /usr/bin/monthe-preview \
  /usr/lib/monthe-recovery/monthe-reader /usr/lib/monthe-recovery/monthe-formatter \
  /usr/share/polkit-1/actions/com.monthenetwork.recovery.policy; do
  test -f "$file"
  test "$(stat -c %u "$file")" = 0
done
test -x /usr/lib/monthe-recovery/monthe-reader
test -x /usr/lib/monthe-recovery/monthe-formatter
if /usr/lib/monthe-recovery/monthe-formatter /tmp/nothing 1; then exit 1; fi
# The reader refuses to serve an unprivileged caller.
if /usr/lib/monthe-recovery/monthe-reader /tmp/nothing 1; then exit 1; fi
# The application must still be running when the timeout ends it.
status=0
xvfb-run -a timeout 20 /usr/bin/monthe-recovery || status=$?
test "$status" = 124
mkdir -p "$HOME/.local/share/monthe-recovery"
touch "$HOME/.local/share/monthe-recovery/deb-test.marker"
sudo apt-get install -y --reinstall "$deb"
sudo apt-get remove -y "$package"
test ! -e /usr/bin/monthe-recovery
test ! -e /usr/lib/monthe-recovery/monthe-reader
test -f "$HOME/.local/share/monthe-recovery/deb-test.marker"
echo "deb install, launch, reinstall and removal passed"
