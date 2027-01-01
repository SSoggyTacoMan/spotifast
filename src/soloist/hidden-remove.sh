# Run as root by pkexec (hidden.rs). Undoes hidden-install.sh.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
uid=$PKEXEC_UID
case $uid in '' | *[!0-9]*) exit 2 ;; esac
nft=$(command -v nft) || exit 3
unit=rustispot-hide-soloist-$uid.service
table=rustispot_$uid

# Asks for every table, so that not being able to look is not taken for there
# being nothing to remove.
drop_table() {
    tables=$("$nft" list tables inet)
    case "
$tables
" in *"
table inet $table
"*) "$nft" delete table inet "$table" ;; esac
}

# First the leave to start the unit, then a start already under way, so that
# neither puts the rule back. The unit goes last: it is what Settings looks
# for, so a removal that fails part way can be tried again.
rm -f "/etc/polkit-1/rules.d/60-rustispot-hide-soloist-$uid.rules"
systemctl stop "$unit" || true
case $(systemctl show -p ActiveState --value "$unit") in
inactive | failed) ;;
*) exit 4 ;;
esac
drop_table
rm -f "/etc/systemd/system/$unit"
systemctl daemon-reload
drop_table
