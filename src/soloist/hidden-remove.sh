# Run as root by pkexec (hidden.rs). Undoes hidden-install.sh.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
uid=$PKEXEC_UID
case $uid in '' | *[!0-9]*) exit 2 ;; esac
# The rule itself first: were it left behind, nothing would still say so.
nft=$(command -v nft) || exit 3
if "$nft" list table inet "spotifast_$uid" >/dev/null 2>&1; then
    "$nft" delete table inet "spotifast_$uid"
fi
rm -f "/etc/polkit-1/rules.d/60-spotifast-hide-soloist-$uid.rules" \
    "/etc/systemd/system/spotifast-hide-soloist-$uid.service"
systemctl daemon-reload
