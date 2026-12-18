#!/data/data/com.termux/files/usr/bin/sh
# Turns on the termux-services Termux should run. A package installs its
# service switched off with a `down` file, so this runs after the DSC user
# document installs the packages.
#
# Removing `down` is what enables a service: runsvdir starts one without it at
# its next scan. `sv up` only starts it now, and fails harmlessly while
# runsvdir hasn't picked up a newly installed service.
set -eu
rm -f "$PREFIX/var/service/privoxy/down"
sv up "$PREFIX/var/service/privoxy" 2>/dev/null || :
