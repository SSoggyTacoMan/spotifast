# Run as root by pkexec (hidden.rs). Undoes hidden-install.sh.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
uid=$PKEXEC_UID
case $uid in '' | *[!0-9]*) exit 2 ;; esac
nft=$(command -v nft) || exit 3
unit=spotifast-hide-soloist-$uid.service
table=spotifast_$uid

drop_table() {
    if "$nft" list table inet "$table" >/dev/null 2>&1; then
        "$nft" delete table inet "$table"
    fi
}

# First the leave to start the unit, then a start already under way, so that
# neither puts the rule back. The unit goes last: it is what Settings looks
# for, so a removal that fails part way can be tried again.
rm -f "/etc/polkit-1/rules.d/60-spotifast-hide-soloist-$uid.rules"
systemctl stop "$unit" || true
drop_table
rm -f "/etc/systemd/system/$unit"
systemctl daemon-reload
drop_table
