# Run as root by pkexec (hidden.rs). Undoes hidden-install.sh.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
uid=$PKEXEC_UID
case $uid in '' | *[!0-9]*) exit 2 ;; esac
rm -f "/etc/polkit-1/rules.d/60-spotifast-hide-soloist-$uid.rules" \
    "/etc/systemd/system/spotifast-hide-soloist-$uid.service"
nft delete table inet "spotifast_$uid" 2>/dev/null || true
systemctl daemon-reload
