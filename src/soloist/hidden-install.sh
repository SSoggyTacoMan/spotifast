# Run as root by pkexec (hidden.rs). Lets one user keep their own Soloist from
# sending mDNS: a unit that sets one nftables rule, and leave to start it.
set -eu
umask 022
PATH=/usr/sbin:/usr/bin:/sbin:/bin
uid=$PKEXEC_UID
case $uid in '' | *[!0-9]*) exit 2 ;; esac
user=$(id -un "$uid")
case $user in '' | *[!A-Za-z0-9._-]*) exit 2 ;; esac
nft=$(command -v nft) || exit 3
unit=spotifast-hide-soloist-$uid.service
table=spotifast_$uid
slice=user.slice/user-$uid.slice/user@$uid.service/spotifastsoloist.slice

cat >"/etc/systemd/system/$unit" <<EOF
# Written by Spotifast. Remove it from Settings, Spotify Soloist.
[Unit]
Description=Keep $user's Spotify Soloist off the local network

[Service]
Type=oneshot
ExecStart=$nft 'add table inet $table; delete table inet $table; table inet $table { chain output { type filter hook output priority 0; policy accept; socket cgroupv2 level 4 "$slice" udp dport 5353 drop; }; }'
EOF

mkdir -p /etc/polkit-1/rules.d
cat >"/etc/polkit-1/rules.d/60-spotifast-hide-soloist-$uid.rules" <<EOF
// Written by Spotifast. Remove it from Settings, Spotify Soloist.
polkit.addRule(function (action, subject) {
    if (action.id == "org.freedesktop.systemd1.manage-units" &&
        action.lookup("unit") == "$unit" &&
        action.lookup("verb") == "start" &&
        subject.user == "$user") {
        return polkit.Result.YES;
    }
});
EOF
systemctl daemon-reload
