#!/usr/bin/env bash
# test-walk.sh [TRANSCRIPTS]: the walk's first half against stand-ins, behind the tripwire.
#
# No test touches a real disk. Each case has a world folder: a scratch root the walk
# reads and writes under (WALK_ROOT), and the stand-in machine's disks, cards, network,
# terminal and uid. Stand-ins answer for lsblk, wipefs, mkfs.ext4, blkid, mount,
# umount, findmnt, nvidia-smi, mokutil, ip, tty, id, stat (a path's owner), df, getent, setpriv,
# chown, ldd, nmcli, sleep, systemctl and journalctl. Each world's MANIFEST is written before each walk, as the seal writes it,
# over the files the walk checks (seal, below), unless the case keeps its own.
# The box commands (gate-con, admin-con), the survey, and, for the agent's step,
# create-agent.sh and weaver-admin stand in the scratch root, where the walk looks for them. A second guard folder stands
# behind them, so a call that slips past a stand-in fails and is logged. The suite's
# tripwire stands behind both.
#
# TRANSCRIPTS, where given, receives the walk's whole console text: clean-pass.txt and
# one file per refusal or stop. Where none is given, the run writes them in its scratch
# folder and compares them with deploy/appliance/transcripts by diff -r, and any
# difference fails: a sentence the walk prints that changed fails the suite until its
# transcripts are written again, by a run given a folder, and copied in. A copy of the
# tests with no transcripts folder beside them, as the perturbation drivers make,
# compares nothing.
set -uo pipefail
ROOT=$(dirname -- "$(dirname -- "$(realpath -e -- "${BASH_SOURCE[0]}")")")
# The deploy folder that holds this appliance's, found upward, since a breakage's copy of
# the walk runs from a scratch folder below it: create-agent.sh, whose judgment of the
# confirmed values is run beside the walk's reader's, and admin-service.sh, whose judgment
# of a models place the walk asks.
DEPLOY=$ROOT
until { [ -f "$DEPLOY/create-agent.sh" ] && [ -f "$DEPLOY/admin-service.sh" ]; } || [ "$DEPLOY" = / ]; do DEPLOY=$(dirname -- "$DEPLOY"); done
[ "$DEPLOY" != / ] || { echo "no deploy folder with create-agent.sh and admin-service.sh above $ROOT" >&2; exit 2; }
TRIP=${TRIPWIRE:?set TRIPWIRE to the folder whose bin holds the tripwire}
[ -x "$TRIP/bin/sudo" ] || { echo "no tripwire at $TRIP/bin" >&2; exit 2; }
# Its cases of files nobody can read need an account that cannot read them, so not root.
[ "$(id -u)" != 0 ] || { echo "test-walk.sh runs as an account, not as root: its unreadable-file cases need an account that mode 000 stops." >&2; exit 2; }
mkdir -p "$ROOT/runs" && S=$(mktemp -d "$ROOT/runs/test-walk-XXXXXX") && [ -n "$S" ] || { echo "no scratch folder under $ROOT/runs" >&2; exit 2; }
T=${1:-$S/transcripts}; mkdir -p "$T"; T_GIVEN=${1:+1}
# The scans at the end read this run's transcripts alone, those it wrote: each file whose
# name, inode, modification time or size is not as this mark lists it, so a file left in a
# folder the caller names is neither read nor counted, whatever its time.
touch "$S/started"
tx_stat() { find "$T" -maxdepth 1 -type f -name '*.txt' -printf '%f/%i/%T@/%s\n' | LC_ALL=C sort; }
tx_stat >"$S/tx-before"
cleanup() { pkill -f "$S/" 2>/dev/null; [ "${KEEP:-0}" = 1 ] || rm -rf -- "$S"; }
trap cleanup EXIT
trap 'exit 143' TERM; trap 'exit 130' INT
trips() { local n; n=$(grep -c TRIP "$TRIP/calls.log" 2>/dev/null); printf '%s' "${n:-0}"; }
TRIPS_BEFORE=$(trips)
FAILS=0 N=0
ok() { N=$((N + 1)); printf 'ok    %s\n' "$*"; }
bad() { N=$((N + 1)); FAILS=$((FAILS + 1)); printf 'FAIL  %s\n' "$*"; }
# alive PID: PID names a process that has not ended. kill -0 answers for a zombie too,
# which has ended and waits for its reaper.
alive() { local st; st=$(cat -- "/proc/$1/stat" 2>/dev/null) || return 1; st=${st##*) }; [ "${st%% *}" != Z ]; }

# ---------------------------------------------------------------- stand-ins
B=$S/bin G=$S/guard; mkdir -p "$B" "$G"
for n in lsblk wipefs mkfs.ext4 blkid mount umount findmnt nvidia-smi mokutil ip tty id stat df getent setpriv runuser su lspci parted sgdisk fdisk mkfs mkfs.xfs nmcli nmtui sleep; do
    cat >"$G/$n" <<EOF
#!/bin/bash
echo "GUARD \$(basename "\$0") \$*" >>"$S/guard.log"; echo "guard: \$(basename "\$0") has no stand-in" >&2; exit 97
EOF
done
cat >"$B/lsblk" <<'EOF'
#!/usr/bin/python3 -I
# stand-in lsblk: the world's disks as lsblk -J prints them. The world's file serial-at,
# "N DISK SERIAL", gives DISK the serial SERIAL from the Nth call on, as a disk swapped
# under the same name between two readings. Its file parts-at, "N DISK FSTYPES", gives
# DISK those partitions from the Nth call on, as one made between two readings.
import json, os, sys
w = os.environ["WALK_WORLD"]
cp = os.path.join(w, "lsblk-count")
n = int(open(cp).read()) + 1 if os.path.exists(cp) else 1
open(cp, "w").write(str(n))
sa = os.path.join(w, "serial-at")
if os.path.exists(sa):
    at, disk, serial = open(sa).read().split()
    if n >= int(at):
        open(os.path.join(w, "disks", disk, "serial"), "w").write(serial + "\n")
pa = os.path.join(w, "parts-at")
if os.path.exists(pa):
    at, disk, parts = open(pa).read().split()
    if n >= int(at):
        open(os.path.join(w, "disks", disk, "parts"), "w").write(parts + "\n")
def rd(d, f):
    p = os.path.join(d, f)
    return open(p).read().strip() if os.path.exists(p) else None
out = []
for name in sorted(os.listdir(os.path.join(w, "disks"))):
    d = os.path.join(w, "disks", name)
    dev = {"name": name, "path": "/dev/" + name, "type": "disk", "size": int(rd(d, "size")),
           "model": rd(d, "model"), "serial": rd(d, "serial"), "fstype": rd(d, "fstype"),
           "label": rd(d, "label"), "uuid": rd(d, "uuid"), "mountpoints": [None]}
    kids = []
    if rd(d, "system"):
        kids.append({"name": name + "2", "type": "part", "fstype": "xfs", "mountpoints": ["/"]})
    if rd(d, "inuse"):
        kids.append({"name": name + "1", "type": "part", "fstype": "ext4", "mountpoints": [rd(d, "inuse")]})
    if rd(d, "swap"):
        kids.append({"name": name + "3", "type": "part", "fstype": "swap", "mountpoints": ["[SWAP]"]})
    if rd(d, "part-uuid"):
        kids.append({"name": name + "9", "type": "part", "fstype": "ext4", "uuid": rd(d, "part-uuid"), "mountpoints": [None]})
    if rd(d, "loop-uuid"):
        out.append({"name": "loop0", "path": "/dev/loop0", "type": "loop", "size": 1, "fstype": "ext4", "uuid": rd(d, "loop-uuid"), "mountpoints": [None]})
    if rd(d, "nested"):
        lv = {"name": "vg0-data", "type": "lvm", "fstype": "ext4", "mountpoints": [rd(d, "nested")]}
        kids.append({"name": name + "4", "type": "part", "fstype": "LVM2_member", "mountpoints": [None], "children": [lv]})
    for i, fs in enumerate((rd(d, "parts") or "").split(",")):
        if fs:
            kids.append({"name": "%s%d" % (name, i + 5), "type": "part", "fstype": fs, "mountpoints": [None]})
    if kids:
        dev["children"] = kids
    out.append(dev)
out.append({"name": "sr0", "path": "/dev/sr0", "type": "rom", "size": 1, "mountpoints": [None]})
print(json.dumps({"blockdevices": out}, indent=3))
EOF
cat >"$B/wipefs" <<'EOF'
#!/bin/bash
echo "wipefs $*" >>"$WALK_WORLD/calls"
d=$WALK_WORLD/disks/$(basename -- "${@: -1}"); [ -d "$d" ] || exit 1
rm -f "$d/fstype" "$d/label" "$d/uuid" "$d/parts" "$d/project"
EOF
cat >"$B/mkfs.ext4" <<'EOF'
#!/bin/bash
echo "mkfs.ext4 $*" >>"$WALK_WORLD/calls"
[ -e "$WALK_WORLD/mkfs-fails" ] && exit 1
# -O quota,project: the filesystem carries project quotas, kept in the disk's file project
label= feat=; while [ $# -gt 1 ]; do case $1 in -L) label=$2; shift ;; -O) feat=$2; shift ;; esac; shift; done
d=$WALK_WORLD/disks/$(basename -- "$1"); [ -d "$d" ] || exit 1
echo ext4 >"$d/fstype"; echo "$label" >"$d/label"
rm -f "$d/project"; case ,$feat, in *,quota,*) case ,$feat, in *,project,*) : >"$d/project" ;; esac ;; esac
h=$(printf '%s' "$(basename -- "$1")" | sha256sum | cut -c1-12); echo "0000aaaa-0000-4000-8000-$h" >"$d/uuid"
EOF
cat >"$B/blkid" <<'EOF'
#!/bin/bash
cat "$WALK_WORLD/disks/$(basename -- "${@: -1}")/uuid" 2>/dev/null
EOF
cat >"$B/mount" <<'EOF'
#!/bin/bash
echo "mount $*" >>"$WALK_WORLD/calls"
args=(); ro=0 bind=0 opts=; while [ $# -gt 0 ]; do case $1 in -o) opts=$2; case $2 in ro | ro,*) ro=1 ;; esac; shift ;; --bind) bind=1 ;; --) ;; *) args+=("$1") ;; esac; shift; done
src=${args[0]} dir=${args[1]}
# --bind SRC DIR: DIR becomes a link to SRC, so the two read as one file, and the mount is
# recorded with the UUID of the disk whose place holds SRC, or the system disk's
if [ "$bind" = 1 ]; then
    [ -e "$WALK_WORLD/mount-fails" ] && exit 32
    [ -d "$src" ] || exit 32
    on=$(awk -F'\t' -v t="$src" 'index(t "/", $1 "/") == 1 && length($1) >= b { b = length($1); u = $2 } END { print u }' "$WALK_WORLD/mounts" 2>/dev/null)
    rmdir -- "$dir" && ln -s -- "$src" "$dir" || exit 32
    printf '%s\t%s\n' "$dir" "${on:-system}" >>"$WALK_WORLD/mounts"
    exit 0
fi
if [ "$ro" = 1 ]; then
    d=$WALK_WORLD/disks/$(basename -- "$src"); mkdir -p "$d/content"; rmdir -- "$dir" && ln -s "$d/content" "$dir"; exit
fi
# A world with a console log level records the level each mount meets.
p=$WALK_WORLD/root/proc/sys/kernel/printk
[ ! -f "$p" ] || echo "console-level-at-mount $(cut -f1 "$p")" >>"$WALK_WORLD/calls"
[ -e "$WALK_WORLD/mount-fails" ] && exit 32
u=${src#UUID=}; grep -lqx "$u" "$WALK_WORLD"/disks/*/uuid 2>/dev/null || exit 32
# A filesystem without the project feature refuses prjquota, as ext4 does. The mount's
# options are kept in a third field, which the survey reads.
case ,$opts, in *,prjquota,*)
    f=$(grep -lx -- "$u" "$WALK_WORLD"/disks/*/uuid 2>/dev/null); f=${f%%$'\n'*}
    [ -e "${f%/uuid}/project" ] || exit 32 ;;
esac
printf '%s\t%s\t%s\n' "$dir" "$u" "$opts" >>"$WALK_WORLD/mounts"
# A world's disk-owners are the owners that its disks' own top folders bring with the mount.
[ ! -f "$WALK_WORLD/disk-owners" ] || grep -- "^$dir " "$WALK_WORLD/disk-owners" >>"$WALK_WORLD/owners"
# A world's net-after-mount stands for a card whose address changes while the disks are set up.
[ ! -f "$WALK_WORLD/net-after-mount" ] || mv -f "$WALK_WORLD/net-after-mount" "$WALK_WORLD/net"
EOF
cat >"$B/umount" <<'EOF'
#!/bin/bash
echo "umount $*" >>"$WALK_WORLD/calls"
dir=${@: -1}
if [ -L "$dir" ]; then rm -- "$dir" && mkdir -- "$dir"; exit; fi
grep -v "^$dir	" "$WALK_WORLD/mounts" >"$WALK_WORLD/mounts.new" 2>/dev/null; mv "$WALK_WORLD/mounts.new" "$WALK_WORLD/mounts"
EOF
cat >"$B/findmnt" <<'EOF'
#!/bin/bash
dir= col=TARGET; while [ $# -gt 0 ]; do case $1 in -M) dir=$2; shift ;; -o) col=$2; shift ;; esac; shift; done
line=$(awk -F'\t' -v d="$dir" '$1 == d' "$WALK_WORLD/mounts" 2>/dev/null | tail -n 1)
[ -n "$line" ] || exit 1
if [ "$col" = UUID ]; then cut -f2 <<<"$line"; else cut -f1 <<<"$line"; fi
EOF
cat >"$B/nvidia-smi" <<'EOF'
#!/bin/bash
[ -f "$WALK_WORLD/gpus" ] || exit 9
cat "$WALK_WORLD/gpus"
EOF
cat >"$B/mokutil" <<'EOF'
#!/bin/bash
cat "$WALK_WORLD/sb" 2>/dev/null || echo "SecureBoot disabled"
EOF
cat >"$B/ip" <<'EOF'
#!/usr/bin/python3 -I
# stand-in ip: the world's cards (its file net) and default route (its file route), as
# `ip -br addr show scope global`, `ip route show default`, `ip -j addr show` and
# `ip -j route show default` print them. net holds a line `card NAME HW up|down`, then a
# line `addr ADDRESS/PREFIX [FLAG...]` for each of its addresses, where a flag is
# temporary, deprecated, tentative, dadfailed, dynamic or scope=link. It also answers
# `ip -j route get ADDRESS from SOURCE` as the real one did on the build machine
# (2026-11-25): the card whose network holds the address, else the default route's, else
# "Network is unreachable" (2); this machine's own address is local, on lo. The world's
# net-at N makes its file net-next the cards from the Nth `ip -j addr show` on, as a lease
# that changes between two readings.
import ipaddress, json, os, sys
w = os.environ["WALK_WORLD"]
def rd(f):
    p = os.path.join(w, f)
    return open(p).read() if os.path.exists(p) else ""
if sys.argv[1:3] == ["-j", "addr"] and rd("net-at"):
    n = int(rd("addr-count") or 0) + 1
    open(os.path.join(w, "addr-count"), "w").write("%d\n" % n)
    if n == int(rd("net-at")):
        os.replace(os.path.join(w, "net-next"), os.path.join(w, "net"))
cards = [{"ifindex": 1, "ifname": "lo", "operstate": "UNKNOWN", "link_type": "loopback", "address": "00:00:00:00:00:00",
          "addr_info": [{"family": "inet", "local": "127.0.0.1", "prefixlen": 8, "scope": "host", "label": "lo"}]}]
for ln in rd("net").splitlines():
    f = ln.split()
    if not f:
        continue
    if f[0] == "card":
        cards.append({"ifindex": len(cards) + 1, "ifname": f[1], "operstate": "UP" if f[3] == "up" else "DOWN",
                      "link_type": "ether", "address": f[2], "addr_info": []})
    elif f[0] == "addr":
        a, p = f[1].split("/")
        info = {"family": "inet6" if ":" in a else "inet", "local": a, "prefixlen": int(p), "scope": "global"}
        for flag in f[2:]:
            if flag.startswith("scope="):
                info["scope"] = flag[6:]
            else:
                info[flag] = True
        cards[-1]["addr_info"].append(info)
route = rd("route").split()
argv = sys.argv[1:]
if argv[:3] == ["-j", "route", "get"]:
    dst, src = argv[3], (argv[argv.index("from") + 1] if "from" in argv else None)
    try:
        d = ipaddress.ip_address(dst)
    except ValueError:
        print('Error: any valid prefix is expected rather than "%s".' % dst, file=sys.stderr); sys.exit(1)
    if src and ipaddress.ip_address(src).version != d.version:
        print('Error: inet%s prefix is expected rather than "%s".' % ("6" if d.version == 6 else "", src), file=sys.stderr); sys.exit(1)
    head = {"dst": dst}
    if src:
        head["from"] = src
    own = [(c, ipaddress.ip_interface("%s/%d" % (i["local"], i["prefixlen"]))) for c in cards[1:] for i in c["addr_info"] if i["scope"] == "global"]
    if any(n.ip == d for c, n in own):
        print(json.dumps([dict(type="local", **head, dev="lo", flags=[], uid=0, cache=["local"])])); sys.exit(0)
    hit = [c for c, n in own if c["operstate"] == "UP" and n.version == d.version and d in n.network]
    if hit:
        print(json.dumps([dict(**head, dev=hit[0]["ifname"], flags=[], uid=0, cache=[])])); sys.exit(0)
    if route and d.version == 4:
        print(json.dumps([dict(**head, gateway=route[route.index("via") + 1], dev=route[route.index("dev") + 1], flags=[], uid=0, cache=[])])); sys.exit(0)
    print("RTNETLINK answers: Network is unreachable", file=sys.stderr); sys.exit(2)
if argv[:1] == ["-j"]:
    if argv[1:2] == ["addr"]:
        print(json.dumps(cards))
    else:
        r = []
        if route:
            d = {"dst": "default", "gateway": route[route.index("via") + 1], "dev": route[route.index("dev") + 1], "flags": []}
            if "src" in route:
                d["prefsrc"] = route[route.index("src") + 1]
            r.append(d)
        print(json.dumps(r))
elif argv[:1] == ["-br"]:
    for c in cards:
        a = [i["local"] + "/" + str(i["prefixlen"]) for i in c["addr_info"] if i["scope"] == "global"]
        print("%-16s %-14s %s " % (c["ifname"], c["operstate"], " ".join(a)))
elif argv[:1] == ["route"]:
    sys.stdout.write(rd("route"))
EOF
cat >"$B/nmcli" <<'NMEOF'
#!/usr/bin/python3 -I
# stand-in nmcli: the world's connections, one JSON file a connection in its folder nm,
# each holding the settings `connection add` was given. It answers `-g NAME connection
# show`, `connection delete [id] NAME...`, `connection add type ethernet con-name NAME
# ifname CARD SETTING VALUE...`, `connection modify [id] NAME connection.id NEW` and
# `[--wait N] connection up [id] NAME`. A connection is named as nmcli 1.58.1 names it
# (measured 2026-12-12): `id` takes the next word as the name, and a bare `--` is itself
# a name, which no connection holds, so `delete -- X` deletes X and still fails (10).
# The world's nm-delete-fails and nm-modify-fails refuse a delete or a modify of each
# connection the file names, one a line, or of every connection where it is empty, with
# nothing changed (1). Bringing a connection up
# gives its card the address it names, or for ipv4.method auto the lease the world's dhcp
# file names for the card (CARD ADDRESS/PREFIX), and sets the default route to a gateway it
# names. A card that is down, or a lease the world does not hold, fails as NetworkManager's
# does (4), and the card then holds no address. The world's nm-add-fails refuses every add,
# and its nm-up-fails fails every bringing up (4) with the card left as it was, as where
# another connection still holds the card. Its nm-up-silent brings a connection up (0)
# with no address on the card yet, as a lease still on its way.
# Each call is logged.
import json, os, sys
w = os.environ["WALK_WORLD"]; nm = os.path.join(w, "nm")
os.makedirs(nm, exist_ok=True)
a = sys.argv[1:]
with open(os.path.join(w, "calls"), "a") as f:
    f.write("nmcli %s\n" % " ".join(a))
if a[:1] == ["--wait"]:
    a = a[2:]
def rd(name):
    p = os.path.join(w, name)
    return open(p).read() if os.path.exists(p) else ""
if a == ["-g", "NAME", "connection", "show"]:
    sys.stdout.write("".join(n + "\n" for n in sorted(os.listdir(nm)))); sys.exit(0)
def names(words):
    out = []
    while words:
        if words[0] == "id" and len(words) > 1:
            out.append(words[1]); words = words[2:]
        else:
            out.append(words[0]); words = words[1:]
    return out
def refused(flag, name):
    p = os.path.join(w, flag)
    if not os.path.exists(p):
        return False
    listed = [l for l in open(p).read().split("\n") if l]
    return not listed or name in listed
def unknown(name):
    print("Error: unknown connection '%s'." % name, file=sys.stderr); sys.exit(10)
if a[:2] == ["connection", "delete"]:
    gone = [n for n in names(a[2:]) if not os.path.exists(os.path.join(nm, n))]
    for n in names(a[2:]):
        if n in gone:
            continue
        if refused("nm-delete-fails", n):
            print("Error: Connection deletion failed: the stand-in refuses '%s'." % n, file=sys.stderr); sys.exit(1)
        os.remove(os.path.join(nm, n))
    if gone:
        for n in gone:
            print("Error: unknown connection '%s'." % n, file=sys.stderr)
        sys.exit(10)
    sys.exit(0)
if a[:2] == ["connection", "add"]:
    if os.path.exists(os.path.join(w, "nm-add-fails")):
        print("Error: Failed to add 'stand-in' connection: the stand-in refuses", file=sys.stderr); sys.exit(2)
    kv = a[2:]
    d = dict(zip(kv[::2], kv[1::2]))
    json.dump(d, open(os.path.join(nm, d["con-name"]), "w")); sys.exit(0)
def selected(words):
    # one connection and what follows it
    if words[:1] == ["id"] and len(words) > 1:
        return words[1], words[2:]
    return (words[0], words[1:]) if words else ("", [])
if a[:2] == ["connection", "modify"]:
    n, rest = selected(a[2:])
    if not os.path.exists(os.path.join(nm, n)):
        unknown(n)
    if rest[:1] != ["connection.id"] or len(rest) != 2:
        print("Error: the stand-in answers connection.id alone", file=sys.stderr); sys.exit(2)
    if refused("nm-modify-fails", n):
        print("Error: Failed to modify connection '%s': the stand-in refuses" % n, file=sys.stderr); sys.exit(1)
    p, q = os.path.join(nm, n), os.path.join(nm, rest[1])
    d = json.load(open(p)); d["con-name"] = rest[1]
    json.dump(d, open(q, "w")); os.remove(p); sys.exit(0)
if a[:2] == ["connection", "up"]:
    n, rest = selected(a[2:])
    if not os.path.exists(os.path.join(nm, n)):
        unknown(n)
    if os.path.exists(os.path.join(w, "nm-up-silent")):
        sys.exit(0)
    if os.path.exists(os.path.join(w, "nm-up-fails")):
        print("Error: Connection activation failed: the stand-in refuses", file=sys.stderr); sys.exit(4)
    d = json.load(open(os.path.join(nm, n)))
    card = d["ifname"]
    blocks = []
    for l in rd("net").splitlines():
        f = l.split()
        if f and f[0] == "card":
            blocks.append([l, []])
        elif f and blocks:
            blocks[-1][1].append(l)
    got = None
    for b in blocks:
        f = b[0].split()
        if f[1] != card:
            continue
        if f[3] == "up":
            if d.get("ipv4.method") == "auto":
                got = next((l.split()[1] for l in rd("dhcp").splitlines() if l.split()[:1] == [card]), None)
            else:
                got = d.get("ipv4.addresses") or d.get("ipv6.addresses")
        b[1] = ["addr " + got] if got else []
    open(os.path.join(w, "net"), "w").write("".join(b[0] + "\n" + "".join(x + "\n" for x in b[1]) for b in blocks))
    if not got:
        print("Error: Connection activation failed: IP configuration could not be reserved (no available address, timeout, etc.).", file=sys.stderr)
        sys.exit(4)
    gw = d.get("ipv4.gateway") or d.get("ipv6.gateway")
    if gw:
        open(os.path.join(w, "route"), "w").write("default via %s dev %s proto static\n" % (gw, card))
    sys.exit(0)
print("Error: the stand-in nmcli does not know this call", file=sys.stderr); sys.exit(2)
NMEOF
cat >"$B/sleep" <<'SLEEPEOF'
#!/bin/bash
# stand-in sleep: logged, and over at once. The world's uptime goes on by the time asked.
echo "sleep $*" >>"$WALK_WORLD/calls"
u=$WALK_WORLD/root/proc/uptime
# The walk's own short sleeps may run beside each other, so each writes a file of its own.
[ ! -f "$u" ] || { awk -v s="$1" '{ printf "%.2f 0.00\n", $1 + s }' "$u" >"$u.$$" && mv -f "$u.$$" "$u"; }
SLEEPEOF
# The system's own timeout, found before the stand-ins lead the PATH.
REAL_TIMEOUT=$(command -v timeout) && [[ $REAL_TIMEOUT == /* ]] || { echo "test-walk: no timeout on this machine" >&2; exit 2; }
cat >"$B/timeout" <<'TOEOF'
#!/bin/bash
# stand-in timeout: the system's own. Where the world's file quick-bounds stands, each
# bound is cut to one second, so a case of a program that outlives its bound takes two
# seconds and not a minute. The options and the signals are the walk's own. Each bound on a
# look for the link's admission is noted in the world's file bounds, after its uptime.
real=REAL_TIMEOUT
case $* in *InvocationID* | *_SYSTEMD_INVOCATION_ID=*) read -r u _ <"$WALK_WORLD/root/proc/uptime" && echo "${u%.*} $1" >>"$WALK_WORLD/bounds" ;; esac
[ -e "$WALK_WORLD/quick-bounds" ] || exec "$real" "$@"
args=()
while [ $# -gt 0 ]; do
    case $1 in
    -k) args+=(-k 1); shift 2 ;;
    [0-9]*) args+=(1); shift; break ;;
    *) args+=("$1"); shift ;;
    esac
done
exec "$real" "${args[@]}" "$@"
TOEOF
sed -i "s|^real=REAL_TIMEOUT\$|real=$REAL_TIMEOUT|" "$B/timeout"
cat >"$B/systemctl" <<'SCEOF'
#!/usr/bin/python3 -I
# stand-in systemctl: the calls the walk makes for admin-con's instances, each logged,
# over the world's folder units: UNIT.enabled, UNIT.active, and UNIT.runs, the unit's
# invocations one a line, the last the run standing. A run's lines go to the world's
# folder journal, a file an invocation, each line headed as admin-con's log format heads
# it, with colour escapes (tracing-subscriber 0.3.23). The world chooses, in its folder
# link: outcome (admitted, the default; silent; late N, the admission written at the Nth
# read of the run's lines), enable-refuses and start-refuses. A start reads what the unit
# would: the template laid, and admin-con's config at the path %i names, the instance as written.
# The file slow is the seconds the world's uptime goes on at each read of the run standing and
# of its lines.
import hashlib, os, sys
w = os.environ["WALK_WORLD"]; r = os.environ.get("WALK_ROOT", "")
args = sys.argv[1:]
with open(os.path.join(w, "calls"), "a") as f:
    f.write("systemctl %s\n" % " ".join(args))
units = os.path.join(w, "units"); journal = os.path.join(w, "journal"); link = os.path.join(w, "link")
os.makedirs(units, exist_ok=True); os.makedirs(journal, exist_ok=True)
def world(n, d=None):
    p = os.path.join(link, n)
    return open(p).read().strip() if os.path.exists(p) else d
def slow():
    up = os.path.join(w, "root", "proc", "uptime")
    if world("slow"):
        now = float(open(up).read().split()[0]) + int(world("slow"))
        open(up, "w").write("%.2f 0.00\n" % now)
TEMPLATE = "weaver-web-admin-con@.service"
verb = next((a for a in args if not a.startswith("-")), "")
unit = args[-1]
# The weaver-admin service's two units, laid when the appliance is made: enabled and
# active as files, as admin-con's instances are. The world's folder service chooses
# enable-refuses and start-refuses.
# The walk's read of both units at once: each one's state a line, in order, 3 where none
# is active. A unit whose start the world's service/exits-at-start let answer 0
# reads failed.
if verb == "is-active" and "--quiet" not in args and args[-2:] == ["weaver-admin.socket", "weaver-admin.service"]:
    def state(u):
        if os.path.exists(os.path.join(units, u + ".active")):
            return "active"
        return "failed" if os.path.exists(os.path.join(units, u + ".failed")) else "inactive"
    st = [state(u) for u in args[-2:]]
    # systemctl answers 0 where any unit named is active, as systemd 262 does.
    print("\n".join(st)); sys.exit(0 if "active" in st else 3)
if unit in ("weaver-admin.socket", "weaver-admin.service"):
    sv = os.path.join(w, "service")
    def g(n):
        return os.path.join(units, unit + "." + n)
    if not os.path.isfile(r + "/etc/systemd/system/" + unit):
        print("Failed to %s unit: Unit %s does not exist" % (verb, unit), file=sys.stderr); sys.exit(1 if verb == "enable" else 5)
    if verb == "is-enabled":
        e = os.path.exists(g("enabled")); print("enabled" if e else "disabled"); sys.exit(0 if e else 1)
    if verb == "is-active":
        sys.exit(0 if os.path.exists(g("active")) else 3)
    if verb == "enable":
        if os.path.exists(os.path.join(sv, "enable-refuses")):
            print("Failed to enable unit: Access denied", file=sys.stderr); sys.exit(1)
        open(g("enabled"), "w").close(); sys.exit(0)
    if verb == "start":
        if os.path.exists(os.path.join(sv, "start-refuses")):
            print("Job for %s failed because the control process exited with error code." % unit, file=sys.stderr); sys.exit(1)
        if os.path.exists(os.path.join(sv, "exits-at-start")) and unit == "weaver-admin.service":
            open(g("failed"), "w").close(); sys.exit(0)
        open(g("active"), "w").close(); sys.exit(0)
    print("the stand-in systemctl does not know this call for %s" % unit, file=sys.stderr); sys.exit(2)
if not (unit.startswith("weaver-web-admin-con@") and unit.endswith(".service")) or unit == TEMPLATE:
    print("the stand-in systemctl knows only admin-con's instances, not %s" % unit, file=sys.stderr); sys.exit(2)
inst = unit[len("weaver-web-admin-con@"):-len(".service")]
def f(n):
    return os.path.join(units, unit + "." + n)
def runs():
    return open(f("runs")).read().split() if os.path.exists(f("runs")) else []
laid = os.path.isfile(r + "/etc/systemd/system/" + TEMPLATE)
HEAD = "\x1b[2m2027-01-05T09:00:01.000000Z\x1b[0m \x1b[%sm%5s\x1b[0m \x1b[2m%s\x1b[0m\x1b[2m:\x1b[0m "
if verb == "enable":
    if not laid:
        print("Failed to enable unit: Unit %s does not exist" % TEMPLATE, file=sys.stderr); sys.exit(1)
    if world("enable-refuses"):
        print("Failed to enable unit: Access denied", file=sys.stderr); sys.exit(1)
    open(f("enabled"), "w").close(); sys.exit(0)
if verb == "is-enabled":
    e = os.path.exists(f("enabled")); print("enabled" if e else "disabled"); sys.exit(0 if e else 1)
if verb == "is-active":
    a = os.path.exists(f("active"))
    if "--quiet" not in args:
        print("active" if a else "inactive")
    sys.exit(0 if a else 3)
if verb == "show" and args[:4] == ["show", "-p", "InvocationID", "--value"]:
    slow(); print(runs()[-1] if runs() and os.path.exists(f("active")) else ""); sys.exit(0)
if verb == "stop":
    if os.path.exists(os.path.join(link, "stop-refuses")):
        print("Failed to stop %s: Access denied" % unit, file=sys.stderr); sys.exit(1)
    if os.path.exists(f("active")):
        os.remove(f("active"))
    open(f("stopped"), "w").close()
    sys.exit(0)
if verb in ("start", "restart"):
    if not laid:
        print("Failed to %s %s: Unit %s not found." % (verb, unit, unit), file=sys.stderr); sys.exit(5)
    if world("start-refuses") or (os.path.exists(os.path.join(link, "again-refuses")) and os.path.exists(f("stopped"))):
        print("Job for %s failed because the control process exited with error code." % unit, file=sys.stderr); sys.exit(1)
    if verb == "start" and os.path.exists(f("active")):
        sys.exit(0)
    inv = hashlib.sha256(("%s %d" % (unit, len(runs()) + 1)).encode()).hexdigest()[:32]
    open(f("runs"), "a").write(inv + "\n"); open(f("active"), "w").close()
    cfg = "/etc/weaver-web/connectors/%s/admin/admin-con.toml" % inst
    lines = []
    # The config read as admin-con's AdminConConfig::load_unkeyed reads it (WeaverWeb
    # src/link/admin_con.rs and client.rs at e63ef31c): TOML that does not parse, a retired
    # member, a key inline, or a local_address that is not an IP literal is refused, and a
    # member it does not know is read past (no deny_unknown_fields). Each member read past
    # is noted in the world's link folder as read-past.
    why = None
    if os.path.isfile(r + cfg):
        import tomllib, ipaddress
        try:
            table = tomllib.loads(open(r + cfg).read())
        except tomllib.TOMLDecodeError:
            why = "%s: the config does not parse" % cfg; table = {}
        known = {"server", "server_name", "agent", "agent_id", "plane", "server_certificate", "certificate",
                 "key_file", "local_address", "admin_socket", "verb_bound_secs", "stop_grace_secs"}
        for m in ("weaver_admin", "trace_socket", "admin_log"):
            if why is None and m in table:
                why = "%s: %s is retired; admin-con asks the service at admin_socket" % (cfg, m)
        if why is None and "key" in table:
            why = "%s: the config carries its key inline (key)" % cfg
        if why is None and "local_address" in table:
            try:
                ipaddress.ip_address(str(table["local_address"]))
            except ValueError:
                why = "%s: the config does not parse: the member local_address is not an IP literal" % cfg
        if why is None:
            os.makedirs(link, exist_ok=True)
            with open(os.path.join(link, "read-past"), "a") as rp:
                for m in sorted(set(table) - known):
                    rp.write("%s %s\n" % (inst, m))
    if not os.path.isfile(r + cfg):
        lines.append(HEAD % ("31", "ERROR", "admin_con") + "Error: %s: No such file or directory (os error 2)" % cfg)
    elif why is not None:
        lines.append(HEAD % ("31", "ERROR", "admin_con") + "Error: " + why)
    else:
        agent = str(table.get("agent", inst))
        sock = [str(table["admin_socket"])] if "admin_socket" in table else []
        if sock:
            lines.append(HEAD % ("32", "INFO", "admin_con") + "admin-con for %s, server weaver-web.example:7443: asking the service at %s" % (agent, sock[0]))
        else:
            lines.append(HEAD % ("32", "INFO", "admin_con") + "admin-con for %s, server weaver-web.example:7443: no agent is laid: the config names no admin_socket" % agent)
        admit = HEAD % ("32", "INFO", "weaver_web::link::client") + "%s (admin): admitted by weaver-web.example:7443, cadence 15s" % agent
        outcome = world("outcome", "admitted")
        if outcome == "admitted":
            lines.append(admit)
        elif outcome.startswith("late "):
            open(os.path.join(journal, inv + ".late"), "w").write(outcome.split()[1] + "\n" + admit + "\n")
        else:
            lines.append(HEAD % ("33", "WARN", "weaver_web::link::client") + "%s (admin): Connection refused (os error 111); reconnecting in 1.4s" % agent)
    open(os.path.join(journal, inv), "w").write("".join(l + "\n" for l in lines))
    sys.exit(0)
print("the stand-in systemctl does not know this call", file=sys.stderr); sys.exit(2)
SCEOF
cat >"$B/journalctl" <<'JCEOF'
#!/usr/bin/python3 -I
# stand-in journalctl -a -o cat --no-pager [-n N] _SYSTEMD_INVOCATION_ID=ID | -u UNIT: the
# lines of one invocation, or of every run of the unit, from the world's folder journal.
# A line holding an escape is printed as blob data unless -a is given, as journalctl does.
# A run whose admission comes late (the stand-in systemctl's outcome late N) is given it
# at the Nth read of its lines. The world's link/slow is the systemctl stand-in's. With
# link/restarts the unit is started anew, its new run silent, after the first read of a run.
# With --grep, the lines the pattern finds are all there is, and 1 is the status where there
# is none, as on systemd 262. The world's link/unreadable makes that read fail.
import os, re, sys
w = os.environ["WALK_WORLD"]
args = sys.argv[1:]
with open(os.path.join(w, "calls"), "a") as f:
    f.write("journalctl %s\n" % " ".join(args))
journal = os.path.join(w, "journal"); units = os.path.join(w, "units")
ids = [a.split("=", 1)[1] for a in args if a.startswith("_SYSTEMD_INVOCATION_ID=")]
if "-u" in args:
    p = os.path.join(units, args[args.index("-u") + 1] + ".runs")
    ids = open(p).read().split() if os.path.exists(p) else []
lines = []
for i in ids:
    p = os.path.join(journal, i)
    if os.path.exists(p + ".late"):
        n = int(open(p + ".reads").read()) + 1 if os.path.exists(p + ".reads") else 1
        open(p + ".reads", "w").write("%d\n" % n)
        due, admit = open(p + ".late").read().split("\n")[:2]
        if n >= int(due):
            open(p, "a").write(admit + "\n"); os.remove(p + ".late")
    if os.path.exists(p):
        lines += open(p).read().splitlines()
link = os.path.join(w, "link")
if ids and "-u" not in args and os.path.exists(os.path.join(link, "slow")):
    up = os.path.join(w, "root", "proc", "uptime")
    now = float(open(up).read().split()[0]) + int(open(os.path.join(link, "slow")).read())
    open(up, "w").write("%.2f 0.00\n" % now)
if ids and "-u" not in args and os.path.exists(os.path.join(link, "restarts")):
    os.remove(os.path.join(link, "restarts"))
    for n in os.listdir(units):
        if n.endswith(".runs") and ids[0] in open(os.path.join(units, n)).read().split():
            open(os.path.join(units, n), "a").write("f" * 32 + "\n")
if "--grep" in args:
    if os.path.exists(os.path.join(link, "unreadable")):
        print("Failed to open the journal: Input/output error", file=sys.stderr); sys.exit(1)
    pattern = re.sub(r"\\Q(.*?)\\E", lambda m: re.escape(m[1]), args[args.index("--grep") + 1])
    lines = [l for l in lines if re.search(pattern, l)]
    if not lines:
        sys.exit(1)
if "-n" in args:
    lines = lines[-int(args[args.index("-n") + 1]):]
for l in lines:
    print(l if "\x1b" not in l or "-a" in args else "[%dB blob data]" % len(l.encode()))
JCEOF
cat >"$B/agetty" <<'EOF'
#!/bin/bash
# stand-in agetty: --reload alone, logged
echo "agetty $*" >>"$WALK_WORLD/calls"
EOF
cat >"$B/tty" <<'EOF'
#!/bin/bash
t=$(cat "$WALK_WORLD/tty" 2>/dev/null || echo /dev/tty1)
[ "$t" = none ] && { echo "not a tty"; exit 1; }
echo "$t"
EOF
cat >"$B/stat" <<'STATEOF'
#!/bin/bash
# stand-in stat: the owner the world names for a path, else root's, and the filesystem
# the world names for it, else one for every path. A mode is the real stat's, but fails
# for a path the world's modeless file names. Any other format is the real stat's.
case "$1 $2" in
"-c %u") f=owners d=0 ;;
"-c %U") f=owners d=root ;;
"-c %a") grep -qxF -- "${@: -1}" "$WALK_WORLD/modeless" 2>/dev/null && exit 1; exec /usr/bin/stat "$@" ;;
"-c %d") f=devices d=2049 ;;
*) exec /usr/bin/stat "$@" ;;
esac
p=${@: -1}; u=$(awk -v p="$p" '$1 == p { u = $2 } END { print u }' "$WALK_WORLD/$f" 2>/dev/null)
[ -e "$p" ] || exit 1
echo "${u:-$d}"
STATEOF
cat >"$B/df" <<'DFEOF'
#!/bin/bash
# stand-in df -B1 --output=avail DIR: the free bytes the world names for the disk seen there.
# A place on no disk of the world's is on the system's own disk, whose free bytes the
# world's system-avail names, 100 GiB where it names none.
d=$(realpath -- "${@: -1}"); d=${d%/content}
if [ ! -f "$d/size" ]; then echo "     Avail"; cat "$WALK_WORLD/system-avail" 2>/dev/null || echo 107374182400; exit 0; fi
echo "     Avail"; cat "$d/avail" 2>/dev/null || cat "$d/size"
DFEOF
cat >"$B/id" <<'EOF'
#!/bin/bash
[ "$1" = -u ] && { cat "$WALK_WORLD/uid" 2>/dev/null || echo 0; exit; }
# -g -- NAME: the account's primary group, from the world's accounts (NAME [UID GID ...]),
# 1000 for one that names no GID, and 1 for one the world does not hold.
if [ "$1" = -g ] && [ $# -gt 1 ]; then
    n=${!#}; l=$(awk -v n="$n" '$1 == n' "$WALK_WORLD/accounts" 2>/dev/null | head -n 1)
    [ -n "$l" ] || { echo "id: '$n': no such user" >&2; exit 1; }
    set -- $l; echo "${3:-1000}"; exit 0
fi
exec /usr/bin/id "$@"
EOF
cat >"$B/getent" <<'GETEOF'
#!/usr/bin/python3 -I
# stand-in getent passwd|group [KEY]: the accounts the world holds, one a line as
# NAME [UID GID SHELL], each with a primary group of its own, unless the world's groups
# file names the groups (NAME:x:GID:MEMBERS). ahostsv4|ahostsv6 NAME: the world's hosts
# file (NAME ADDRESS...), printed in the shape the real one printed on the build machine
# (2026-11-25), 2 for a name it does not hold. Any other database is the real getent's.
import ipaddress, os, sys
w = os.environ["WALK_WORLD"]
db, key = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else None)
if db in ("ahostsv4", "ahostsv6"):
    fam = 4 if db == "ahostsv4" else 6
    p = os.path.join(w, "hosts")
    for l in (open(p).read().split("\n") if os.path.exists(p) else []):
        f = l.split()
        if f and f[0] == key:
            got = [a for a in f[1:] if ipaddress.ip_address(a).version == fam]
            if not got:
                sys.exit(2)
            for n, a in enumerate(got):
                print("%-15s STREAM %s\n%-15s DGRAM  \n%-15s RAW    " % (a, key if n == 0 else "", a, a))
            sys.exit(0)
    sys.exit(2)
if db not in ("passwd", "group"):
    os.execv("/usr/bin/getent", ["getent"] + sys.argv[1:])
UIDS = {"weaver-gatecon": 981, "weaver-admincon": 982, "weaver-pair": 983, "weaver-admin": 984, "nobody": 65534}
accounts = []
p = os.path.join(w, "accounts")
for l in (open(p).read().split("\n") if os.path.exists(p) else []):
    f = l.split()
    if f:
        uid = int(f[1]) if len(f) > 1 else UIDS.get(f[0], 990)
        accounts.append((f[0], uid, int(f[2]) if len(f) > 2 else uid, f[3] if len(f) > 3 else "/usr/sbin/nologin"))
if db == "passwd":
    rows = ["%s:x:%d:%d::/:%s" % a for a in accounts]
else:
    g = os.path.join(w, "groups")
    rows = [l for l in open(g).read().split("\n") if l] if os.path.exists(g) else ["%s:x:%d:" % (a[0], a[2]) for a in accounts]
hit = [r for r in rows if key is None or r.split(":")[0] == key or r.split(":")[2] == key]
print("\n".join(hit)) if hit else sys.exit(2)
GETEOF
cat >"$B/setpriv" <<'SETEOF'
#!/bin/bash
# stand-in setpriv: logs the account a command would run under, then runs it as the
# tests' own user, marked with that account. --reset-env gives the PATH the world's file
# reset-path names, where it has one, as the real one gives the account's own PATH.
acct= reset=; while [ $# -gt 0 ]; do case $1 in --reuid=*) acct=${1#--reuid=} ;; --reset-env) reset=1 ;; --) shift; break ;; esac; shift; done
echo "as $acct: $(basename -- "$1") ${*:2}" >>"$WALK_WORLD/calls"
# What the command reads, and whether it leads a session of its own, one line a call in
# the world's as-io: ACCOUNT PROGRAM STDIN LEADER, STDIN /dev/null, pipe, file or tty.
fd0=$(readlink /proc/$$/fd/0); [ -t 0 ] && fd0=tty; case $fd0 in pipe:*) fd0=pipe ;; /dev/null | tty) ;; *) fd0=file ;; esac
sid=$(awk '{ print $6 }' /proc/$$/stat); [ "$sid" = $$ ] && lead=leader || lead=no-session
echo "$acct $(basename -- "$1") $fd0 $lead" >>"$WALK_WORLD/as-io"
# Each that holds the walk's lock (fd 9), one line a call in the world's as-fd9.
[ ! -e /proc/$$/fd/9 ] || echo "$acct $(basename -- "$1")" >>"$WALK_WORLD/as-fd9"
[ -z "$reset" ] || [ ! -f "$WALK_WORLD/reset-path" ] || PATH=$(cat "$WALK_WORLD/reset-path")
WALK_AS=$acct exec "$@"
SETEOF
cat >"$B/chown" <<'CHOWNEOF'
#!/bin/bash
# stand-in chown OWNER -- PATH: logged, and the owner kept in the world's owners file, which
# the stand-in stat reads. The tests do not run as root. The world's chown-fails-once makes
# the next call fail, and goes.
echo "chown $*" >>"$WALK_WORLD/calls"
if [ -e "$WALK_WORLD/chown-fails-once" ]; then rm -f "$WALK_WORLD/chown-fails-once"; echo "chown: changing ownership: Operation not permitted" >&2; exit 1; fi
# A place bound from a folder (the stand-in mount's link) is the folder: the folder's owner
# changes, and the folder under the bind stays as it was.
p=${@: -1}; [ ! -L "$p" ] || p=$(readlink -- "$p")
printf '%s %s\n' "$p" "${1%%:*}" >>"$WALK_WORLD/owners"
CHOWNEOF
cat >"$B/restorecon" <<'LABELEOF'
#!/bin/bash
# stand-in restorecon -R -- PATH: logged. The world's restorecon-fails-once makes the next
# call fail with the real one's words, and goes.
echo "restorecon $*" >>"$WALK_WORLD/calls"
if [ -e "$WALK_WORLD/restorecon-fails-once" ]; then rm -f "$WALK_WORLD/restorecon-fails-once"; echo "restorecon: Could not set context for ${@: -1}:  Operation not supported" >&2; exit 255; fi
LABELEOF
cat >"$B/ldd" <<'LDDEOF'
#!/bin/bash
# stand-in ldd FILE: the libraries the world's libs file names for FILE, one line
# "PROGRAM LIBRARY" or "PROGRAM not-found NAME", each path as the machine names it, printed
# as glibc's ldd prints them (2026-11-26). A file it names nothing for is not dynamic (1).
# "PROGRAM broken LIBRARY" is a library the loader refuses: the line glibc 2.44's ldd
# printed on the build machine for a library of 200 bytes that are no ELF file, on
# standard output, and exit 1. "PROGRAM raw TEXT" is a line printed as written, after a
# tab, @R@ in it the world's root. "PROGRAM via LIBRARY" is a library in a folder no loader
# entry names: found only where LD_LIBRARY_PATH names its folder, under the world's root,
# and printed "NAME => not found" otherwise, as the loader prints it.
# The walk's reader gives ldd no environment of its own (read-lines.py, libraries), so the
# world is found from FILE's path, $S/w/WORLD/root/..., and each call is logged there. A
# file outside every world is no program of the world's.
f=$1
case $f in */w/*/root/*) W=${f%%/root/*} ;; *) echo "	not a dynamic executable" >&2; exit 1 ;; esac
R=$W/root m=${f#"$R"} n=0
# The tests' setpriv keeps WALK_WORLD, so an ldd given the caller's environment shows it.
echo "ldd $m${LD_LIBRARY_PATH:+ with ${LD_LIBRARY_PATH#"$R"}}${WALK_WORLD:+ given WALK_WORLD}" >>"$W/calls"
while read -r prog lib name; do
    [ "$prog" = "$m" ] || continue
    n=$((n + 1))
    if [ "$lib" = broken ]; then
        printf '%s: error while loading shared libraries: %s: invalid ELF header\n' "$f" "$R$name"; exit 1
    elif [ "$lib" = raw ]; then printf '\t%s\n' "${name//@R@/$R}"
    elif [ "$lib" = not-found ]; then printf '\t%s => not found\n' "$name"
    elif [ "$lib" = via ]; then
        # A folder named with a slash at its end is the same folder, as the loader reads it.
        lp=${LD_LIBRARY_PATH:-}
        case ":${lp%/}:" in
        *":$R${name%/*}:"*)
            if [ -e "$R$name" ]; then printf '\t%s => %s (0x00007f0000001000)\n' "${name##*/}" "$R$name"
            else printf '\t%s => not found\n' "${name##*/}"
            fi ;;
        *) printf '\t%s => not found\n' "${name##*/}" ;;
        esac
    else printf '\t%s => %s (0x00007f0000001000)\n' "${lib##*/}" "$R$lib"
    fi
done < <(cat "$W/libs" 2>/dev/null)
[ "$n" -gt 0 ] || { echo "	not a dynamic executable" >&2; exit 1; }
LDDEOF
cat >"$S/connector" <<'CONEOF'
#!/usr/bin/python3 -I
# stand-in gate-con and admin-con: request, pair, adopt and setup, each printing the
# lines and taking the exit status WeaverWeb's own command does at
# 4263a2dbd0f0c6e5cf81f029c1cb0d984fb375be, and request and adopt as its main has them at
# 46cfbd5ed4b2802c579a5500a2a2b209e05fae1d. Every line is cited where it is printed.
# The walk asks one setup command, setup describe, at the agent's step (the operator's
# ruling of 2026-12-22), in the shape WeaverWeb's main had at
# a90b3854f7cf444df26093a9a3c5cc246f879d35, answered here beside the live link, as its
# weaver-web-Spec section 8.3 has it at 63354bf5. It asks no pull and no report. The world
# chooses the outcome: web/pair-outcomes (one per dial), web/agent, web/adopt-refuses,
# web/adopt-writes, web/request-bad and web/describe (below).
import json, os, sys
w = os.environ["WALK_WORLD"]
web = os.path.join(w, "web")
me = os.path.basename(sys.argv[0])
plane = "gate" if me == "gate-con" else "admin"
args = sys.argv[1:]
cmd = args[0] if args else ""
if cmd == "setup" and len(args) > 1:
    cmd = "setup " + args[1]
with open(os.path.join(w, "calls"), "a") as f:
    f.write("%s %s as=%s %s\n" % (me, cmd, os.environ.get("WALK_AS") or "root", " ".join(args[1:])))
def opt(name):
    return args[args.index(name) + 1] if name in args else None
def world(name, default=None):
    p = os.path.join(web, name)
    return open(p).read().strip() if os.path.exists(p) else default
def line(event, **members):
    # src/link/box_line.rs:69-75 and :126-131: the event first, one object per line
    print(json.dumps(dict(event=event, **members), separators=(",", ":")), flush=True)
def ended(status, code, why):
    # src/link/box_line.rs:160-165: the reason on standard error, a line named by the status
    print("%s %s: %s" % (me, cmd, why), file=sys.stderr)
    line(status); sys.exit(code)
AGENT = world("agent", "first")
AGENT_ID = "ag-0123456789abcdef"
# Sixteen different groups each, so a row printed twice or out of its place shows.
FP_AUTH = "8f3a5c01e722b4d906a1c3d5f7e9b2c41d3f5b7a9c0e2f46a8b6c4d2e0f1937b"
FP_GATE = "11a222b333c444d555e666f777088819992aaa3bbb4ccc5ddd6eee7fff800091"
FP_ADMIN = "a001b102c203d304e405f506060717082809390a4a0b5b0c6c0d7e0e8f0f9010"
def grouped(fp):
    # src/link/pair_code.rs:122-129
    return " ".join(fp[i:i + 4] for i in range(0, 64, 4))
def adopted_config(path):
    # src/link/box_commands.rs:454-462: setup_link reads the config's members, so a
    # config that holds only its key is usage (2)
    return os.path.exists(path) and "certificate" in open(path).read()

if cmd == "request":
    # main's src/link/box_commands.rs:220-244, src/link/key_config.rs:190-240: run as root,
    # the key file made new, root's, of the named group, 0640 by descriptor
    key, group = opt("--key-file"), opt("--group")
    if not key or not group:
        ended("usage", 2, "the following required arguments were not provided: --key-file --group")
    if os.path.lexists(key):
        ended("usage", 2, "%s exists: request makes a new key into a new file" % key)
    fd = os.open(key, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    os.fchmod(fd, 0o640)
    os.write(fd, b"-----BEGIN PRIVATE KEY-----\nstand-in\n-----END PRIVATE KEY-----\n"); os.close(fd)
    with open(os.path.join(w, "calls"), "a") as f:
        f.write("key %s group %s\n" % (key, group))
    if world("request-bad"):
        line("request", request="not a request"); sys.exit(0)
    line("request", request="-----BEGIN CERTIFICATE REQUEST-----\nMIIBstandin%s\n-----END CERTIFICATE REQUEST-----\n" % plane)
    sys.exit(0)

if cmd == "pair":
    # src/link/box_commands.rs:61-85, :251-282 and :345-452 at
    # 4c76a06690fea62ee56dfb58f713efc6e678bcd4, the head of WeaverWeb's survey reader:
    # --console, --admin-request, --report, --local-address, --answer and --box, and the
    # report read before any dial, never through a link, one JSON object within 64 KiB
    for bad in ("--gate-request", "--drives-report"):
        if bad in args:
            ended("usage", 2, "unexpected argument '%s'" % bad)
    rp = opt("--report")
    try:
        fd = os.open(rp or "", os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        st = os.fstat(fd); body = os.read(fd, 65537); os.close(fd)
        import stat as st_mod
        if not st_mod.S_ISREG(st.st_mode) or len(body) > 65536 or not isinstance(json.loads(body.decode("utf-8")), dict):
            raise ValueError()
    except (OSError, ValueError):
        ended("usage", 2, "%s is not one JSON object within 65536 bytes" % rp)
    r = opt("--admin-request")
    if not (r and os.path.isfile(r) and open(r).read().startswith('{"event":"request"')):
        ended("usage", 2, "%s is not the request line a connector's request printed" % r)  # :278-281
    answer = opt("--answer")
    if os.path.lexists(answer):
        ended("usage", 2, "%s exists: the answer is written to a new file" % answer)  # :357-365
    outcomes = (world("pair-outcomes", "") or "paired").split("\n")
    first, rest = outcomes[0], outcomes[1:]
    if rest:
        open(os.path.join(web, "pair-outcomes"), "w").write("\n".join(rest) + "\n")
    else:
        open(os.path.join(web, "pair-outcomes"), "w").write("paired\n")
    console, box, local = opt("--console"), opt("--box"), opt("--local-address")
    with open(os.path.join(w, "calls"), "a") as f:
        f.write("dialed %s box %s from %s outcome %s\n" % (console, box, local, first))
    if first == "unreachable":
        # :308-317: a reason on standard error, then the address dialed (3)
        print("%s %s: %s: Connection refused (os error 111)" % (me, cmd, console), file=sys.stderr)  # measured
        line("unreachable", address=console); sys.exit(3)
    if first == "refused:busy":
        line("refused", reason="busy"); sys.exit(4)  # :319, refused at the dial
    # Refused at the first frame, before the waiting line (src/link/frames.rs:686-712)
    for r in ("frame_refused", "no_report", "report_refused", "format_refused"):
        if first == "refused:" + r:
            line("refused", reason=r); sys.exit(4)
    open(os.path.join(w, "report-pairing"), "wb").write(body)
    def write_answer(agent):
        # src/link/key_config.rs:168-210: JSON, mode 0644
        fd = os.open(answer, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o644)
        os.write(fd, (json.dumps({"server": console, "server_name": "weaver-web.example",
                                  "agent": agent, "agent_id": AGENT_ID, "box": box,
                                  "authority": "-----BEGIN CERTIFICATE-----", "gate": "g",
                                  "admin": "a"}, indent=2) + "\n").encode()); os.close(fd)
    # :390-406: one waiting line with the code, the authority's fingerprint and the life left
    line("waiting", code="HWX5R 0F74A", fingerprint=grouped(FP_AUTH), expires_in_secs=600)
    if first == "expired":
        line("expired"); sys.exit(5)  # :330
    if first == "hang":
        # Nobody enters the code: the call waits out the test, its pid left in the world.
        open(os.path.join(w, "pair-pid"), "w").write("%d\n" % os.getpid())
        import time; time.sleep(60); line("expired"); sys.exit(5)
    if first.startswith("refused:"):
        line("refused", reason=first.split(":", 1)[1]); sys.exit(4)  # :331
    if first == "fault":
        ended("fault", 1, "the console closed the connection with no word")  # :332-335
    if first == "unknown":
        # :425-433: the answer written, then no word: unknown with both fingerprints (6)
        write_answer(AGENT)
        print("%s %s: the box's word may not have reached the console: compare the two fingerprints with the pairing page's" % (me, cmd), file=sys.stderr)
        line("unknown", admin=grouped(FP_ADMIN)); sys.exit(6)
    agent = "../escape" if first == "evil" else AGENT
    write_answer(agent)
    line("paired", agent=agent, agent_id=AGENT_ID, box=box); sys.exit(0)  # :434-443

if cmd == "adopt":
    # main's src/link/box_commands.rs:278-300, src/link/key_config.rs:450-530: the request
    # line, the answer, the key file named and never opened, and a config written new
    req, answer, key, out = opt("--request"), opt("--answer"), opt("--key-file"), opt("--out")
    if not key or not key.startswith("/"):
        ended("usage", 2, "%s: key_file is not an absolute path" % key)
    if not (req and os.path.isfile(req) and open(req).read().startswith('{"event":"request"')):
        ended("usage", 2, "%s is not the request line a connector's request printed" % req)
    if not os.path.isfile(answer):
        ended("usage", 2, "opening %s: No such file or directory (os error 2)" % answer)  # measured
    if os.path.lexists(out):
        ended("usage", 2, "%s exists: adopt writes a new config" % out)
    if world("adopt-refuses"):
        line("refused", reason="key_mismatch"); sys.exit(4)
    a = json.load(open(answer))
    # The world's adopt-writes, link, hardlink or fifo, makes the config's name in the
    # exchange a link to a whole config elsewhere, a second name of one, or a FIFO, as a
    # process of weaver-pair's could make it between adopt and root's read.
    how = world("adopt-writes", "").strip()
    real = os.path.join(w, "elsewhere.toml") if how in ("link", "hardlink") else out
    if how == "fifo":
        os.mkfifo(out)
    else:
        open(real, "w").write('server = "%s"\nserver_name = "weaver-web.example"\nagent = "%s"\nagent_id = "%s"\nplane = "admin"\n'
                              'server_certificate = "stand-in"\ncertificate = "stand-in"\nkey_file = "%s"\n'
                              % (a["server"], a["agent"], a["agent_id"], key) + world("adopt-extra", ""))
    if how == "link":
        os.symlink(real, out)
    elif how == "hardlink":
        os.link(real, out)
    line("adopted", agent=a["agent"], agent_id=a["agent_id"], plane=plane); sys.exit(0)

if cmd == "setup describe":
    # src/link/box_commands.rs:534-595 at a90b3854: setup_link reads the config, then one
    # outcome line and its status. web/describe holds one answer a line, "STATUS LINE",
    # taken first to last, the last kept for every later ask. With no such file the
    # answer is the confirmed choices (src/link/frames.rs:673-700).
    cfg = opt("--config")
    if not cfg or not adopted_config(cfg):
        ended("usage", 2, "%s: not a config of admin-con's" % cfg)
    answers = os.path.join(web, "describe")
    if os.path.exists(answers):
        rows = open(answers).read().splitlines()
        if len(rows) > 1:
            open(answers, "w").write("\n".join(rows[1:]) + "\n")
        code, text = rows[0].split(" ", 1)
        print(text, flush=True)
        sys.exit(int(code))
    # The answer holds a made-up SSH key, as Weaver Web's may: the walk reads it past.
    line("described", agent=AGENT, agent_id=AGENT_ID, replacement=False, bytes=0,
         ssh_keys=["ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIMadeUpForTheTestsOnly0000000000000000000 someone@example"],
         laying={"tuple": "dt-0123456789abcdef",
                 "artifact": "models--ibm-granite--granite-3.3-8b-instruct/snapshots/"
                             "0123456789abcdef0123456789abcdef01234567/model-bf16.gguf",
                 "sha256": "5" * 64, "file_type": "bf16", "devices": [0],
                 "context_capacity": 8192, "turn_context": "continuous"})
    sys.exit(0)

ended("usage", 2, "no such command")
CONEOF
cat >"$S/create-agent" <<'CAEOF'
#!/bin/bash
# stand-in create-agent.sh: its arguments and the account it runs as logged, then what the
# world's file create names (made where it names nothing), each as WeaverAgent's
# create-agent.sh ends (its exit trap's STANDS MADE line and its REFUSED lines):
#   made       the config root made, its words on standard output, 0
#   stopped    the config root made, then a later step failed with the weaver-admin service
#              left stopped: STANDS MADE on standard error, 1
#   refused    nothing made: REFUSED on standard error, 1
#   refused0   nothing made, and 0: words on standard output alone
#   signal     the config root made, then killed by SIGKILL, 137
#   linkdown   as made, and the management link's service ends while it runs
#   noisy      the config root made, then 40 lines, a line of 600 bytes and one with control
#              bytes on standard error, 1
# What its standard input is goes to the world's create-stdin in every case.
# The world's file create-stops-walk, where it stands, kills the walk that started it once
# the config root is made, as a walk killed outright ends, and goes.
echo "create-agent as=${WALK_AS:-root} $*" >>"$WALK_WORLD/calls"
echo "stack of create-agent: agent-directory=$(cat "$WALK_WORLD/root/etc/weaver/stack/agent-directory" 2>/dev/null) models-root=$(cat "$WALK_WORLD/root/etc/weaver/stack/models-root" 2>/dev/null)" >>"$WALK_WORLD/calls"
echo "settings of create-agent: WEAVER_ADMIN_CONFIG=${WEAVER_ADMIN_CONFIG-unset} WEAVER_STACK_RECORD=${WEAVER_STACK_RECORD-unset}" >>"$WALK_WORLD/calls"
root=$WALK_WORLD/root/etc/weaver/admin/$1
readlink /proc/$$/fd/0 >"$WALK_WORLD/create-stdin"
case $(cat "$WALK_WORLD/create" 2>/dev/null || echo made) in
made) mkdir -p "$root"; echo "plan   the agent $1"; echo "Made $1." ;;
linkdown) mkdir -p "$root"; echo "Made $1."; rm -f "$WALK_WORLD/units/weaver-web-admin-con@$1.service.active" ;;
stopped) mkdir -p "$root"; echo "made the accounts"; rm -f "$WALK_WORLD/units/weaver-admin.service.active"
    echo "FAILED: systemctl exited 1" >&2
    echo "STANDS MADE: $1 was admitted before this run stopped, and needs no take-down. Finish by hand: systemctl restart weaver-admin.service" >&2; exit 1 ;;
refused) echo "REFUSED: --context-capacity 2048 is below the max-tokens-per-turn of 4096" >&2; exit 1 ;;
refused0) echo "nothing to do" ;;
signal) mkdir -p "$root"; echo "made the accounts"; kill -KILL $$ ;;
noisy) mkdir -p "$root"; for i in $(seq 1 40); do echo "step $i failed" >&2; done
    printf 'x%.0s' $(seq 1 600) >&2; echo >&2; printf '\t\033[31mred\n' >&2; exit 1 ;;
esac
# Root's walk runs it as its own child, so the walk is its parent.
if [ -e "$WALK_WORLD/create-stops-walk" ]; then rm -f "$WALK_WORLD/create-stops-walk"; kill -KILL "$PPID"; fi
CAEOF
cat >"$S/admin" <<'ADEOF'
#!/bin/bash
# stand-in weaver-admin VERB AGENT: its call logged with the account, what it reads and
# the base setting it was given, then for validate what the world's file validate holds,
# one answer a line, "STATUS LINE", taken first to last, the last kept for every later
# ask. With no such file it answers as WeaverAgent's weaver-admin answers validate for a
# new agent with no loop (weaver-admin-operator-contract section 8, version 8): the
# refusal config_invalid naming loop, and 1. A line of standard error goes with it, as
# admin writes a refusal's reason there. The row hang is a validate that waits behind
# another verb: it ignores SIGTERM, as weaver-admin does from its first instruction, waits
# four seconds, then leaves the world's file validate-outlived and answers.
fd0=$(readlink /proc/$$/fd/0); [ -t 0 ] && fd0=tty
echo "weaver-admin as=${WALK_AS:-root} $* stdin=$fd0 WEAVER_ADMIN_CONFIG=${WEAVER_ADMIN_CONFIG-unset}" >>"$WALK_WORLD/calls"
[ "$1" = validate ] && [ $# = 2 ] || { echo '{"kind":"malformed"}'; exit 1; }
f=$WALK_WORLD/validate
if [ -f "$f" ]; then
    row=$(head -n 1 -- "$f"); [ "$(wc -l <"$f")" -le 1 ] || sed -i 1d "$f"
    if [ "$row" = hang ]; then
        trap '' TERM
        /usr/bin/python3 -I -c 'import time; time.sleep(4)'
        : >"$WALK_WORLD/validate-outlived"; echo '{"kind":"validated"}'; exit 0
    fi
    printf '%s\n' "${row#* }"; exit "${row%% *}"
fi
echo "weaver-admin: $2 holds no loop" >&2
echo '{"kind":"config_invalid","field":"loop"}'; exit 1
ADEOF
chmod 0755 "$S/create-agent" "$S/admin"
cat >"$S/survey" <<'SURVEOF'
#!/usr/bin/python3 -I
# stand-in weaver-survey: weaver-survey/2 as WeaverTools' draft pull request 57 has it
# (1415dea092d53f5bee2cb85bbd704fbb63e4f057, guest/ready/weaver-survey:31-36 and :393-425):
# the six options in any order, each once, a usage error exits 2 with nothing on standard
# output, and a value or a source it cannot read exits 1 with nothing on standard output.
# Its members are cut to those the walk compares, each read from the world.
import hashlib, json, os, sys
R, w = os.environ.get("WALK_ROOT", ""), os.environ["WALK_WORLD"]
OPTIONS = ("--stage", "--state-at", "--models-at", "--management", "--data", "--planes")
USAGE = ("usage: weaver-survey --stage pairing --state-at <place> --models-at <place> "
         "--management <address>/<prefix length> --data <address>/<prefix length> --planes separate|shared")
def fail(why):
    sys.stderr.write("weaver-survey: no report: %s\n" % why); sys.exit(1)
def rd(f, default=""):
    p = os.path.join(w, f)
    return open(p).read().strip() if os.path.exists(p) else default
a, given = sys.argv[1:], {}
if len(a) != 12 or any(n not in OPTIONS or n in given or given.setdefault(n, v) is None for n, v in zip(a[::2], a[1::2])) \
        or given["--stage"] != "pairing" or given["--planes"] not in ("separate", "shared"):
    sys.stderr.write(USAGE + "\n"); sys.exit(2)
# The real survey reads the stamp and the MANIFEST first (guest/ready/weaver-survey:83-92).
try:
    stamp = open(R + "/etc/weaver-appliance/stamp").read()
except OSError:
    fail("the stamp (/etc/weaver-appliance/stamp) could not be read: No such file or directory")  # measured
version = [l.split(" = ")[1] for l in stamp.splitlines() if l.startswith("appliance.version = ")]
if len(version) != 1:
    fail("the stamp holds %d appliance.version lines, not one" % len(version))
try:
    mf = hashlib.sha256(open(R + "/etc/weaver-appliance/MANIFEST", "rb").read()).hexdigest()
except OSError:
    fail("the MANIFEST could not be read: No such file or directory")
# The world's survey-fails stands for a source it cannot read, such as a drive's findmnt.
# Its survey-print stands for a report the reader must refuse, printed as it stands.
if os.path.exists(os.path.join(w, "survey-print")):
    sys.stdout.write(rd("survey-print") + "\n"); sys.exit(0)
if os.path.exists(os.path.join(w, "survey-fails")):
    fail("findmnt at %s exited 2" % given["--models-at"])
# A mount's line is its place, its UUID and, where the walk gave any, its options.
mounts, quotas = {}, {}
for l in rd("mounts").splitlines():
    f = l.split("\t")
    if len(f) >= 2:
        mounts[f[0]] = f[1]
        quotas[f[0]] = "prjquota" in (f[2].split(",") if len(f) > 2 else [])
drives = []
for role, place in (("state", given["--state-at"]), ("models", given["--models-at"])):
    u = mounts.get(R + place)
    disk = [d for d in sorted(os.listdir(os.path.join(w, "disks"))) if rd("disks/%s/uuid" % d) == u] if u else []
    if not disk:
        drives.append({"role": role, "mount_point": place, "mounted": False}); continue
    size = int(rd("disks/%s/size" % disk[0]))
    drives.append({"role": role, "mount_point": place, "mounted": True, "label": rd("disks/%s/label" % disk[0]),
                   "filesystem": "ext4", "bytes": size, "free_bytes": int(rd("disks/%s/avail" % disk[0], str(size))),
                   "project_quota": quotas.get(R + place, False)})
# Each address must be listed with global scope and its prefix length on a card that is up.
cards, card, net = {}, None, {}
for l in rd("net").splitlines():
    f = l.split()
    if f and f[0] == "card":
        card = (f[1], f[3])
    elif f and f[0] == "addr" and card and card[1] == "up" and not any(x.startswith("scope=") for x in f[2:]):
        cards[f[1]] = card[0]
for plane in ("management", "data"):
    v = given["--" + plane]
    if v not in cards:
        fail("network.%s.address %s is not listed with global scope and the prefix length %s on a card that is up"
             % (plane, v.rsplit("/", 1)[0], v.rsplit("/", 1)[-1]))
    net[plane] = {"address": v.rsplit("/", 1)[0], "prefix_length": int(v.rsplit("/", 1)[1])}
if given["--planes"] == "separate" and cards[given["--management"]] == cards[given["--data"]]:
    fail("the planes are separate, but both addresses are on the card %s" % cards[given["--data"]])
net["planes"] = given["--planes"]
report = {"format": "weaver-survey/2", "stage": "pairing", "taken": rd("taken", "2027-01-05T09:00:00Z"),
          "image": {"version": version[0], "manifest_sha256": mf},
          "memory": {"bytes": int(rd("memory", "68719476736"))},
          "cards": [{"name": l.rsplit(",", 1)[0].strip()} for l in rd("gpus").splitlines()],
          "drives": drives, "network": net}
sys.stdout.write(json.dumps(report, ensure_ascii=True, indent=1) + "\n")
SURVEOF
chmod +x "$S/connector" "$S/survey"
chmod +x "$B"/* "$G"/*

P=$B:$G:$TRIP/bin:/usr/bin:/bin
# link_up WORLDDIR AGENT: AGENT's link service runs, and Weaver Web admitted it in this run
link_up() {
    local u=weaver-web-admin-con@$2.service id=0123456789abcdef0123456789abcdef
    mkdir -p "$1/units" "$1/journal"; : >"$1/units/$u.enabled"; : >"$1/units/$u.active"; echo $id >"$1/units/$u.runs"
    printf '\033[2m2027-01-05T08:00:00.000000Z\033[0m \033[32m INFO\033[0m weaver_web::link::client: %s (admin): admitted by weaver-web.example:7443, cadence 15s\n' "$2" >"$1/journal/$id"
}

# ---------------------------------------------------------------- walks and worlds
# kit NAME RUNNER SECOND: a copy of the walk with its settings filled (empty: as shipped)
kit() {
    local k=$S/kit-$1; mkdir -p "$k"; cp -p "$ROOT"/walk/* "$k/"
    [ -z "$2" ] || sed -i "s/^WALK_RUNNER=.*/WALK_RUNNER=$2/; s/^SECOND_RUN=.*/SECOND_RUN=$3/" "$k/settings"
}
kit shipped "" ""; kit root root stop; kit ask root ask; kit sudo sudo stop
GIB=1073741824
# The network step's answers on the default world: both cards' addresses confirmed and the
# first card the management plane. The second card is given the data plane, the one left.
# They come before the disks.
NETY=$'yes\nmanagement\nyes\n'
# disk WORLD NAME GIB SERIAL [KEY=VALUE...]
disk() {
    local d=$S/w/$1/disks/$2; mkdir -p "$d"; echo $(($3 * GIB)) >"$d/size"; echo "QEMU HARDDISK" >"$d/model"; echo "$4" >"$d/serial"
    shift 4; local kv; for kv in "$@"; do printf '%s\n' "${kv#*=}" >"$d/${kv%%=*}"; done
}
# world NAME: a machine as setup meets it, with a system disk, two spare disks, an NVIDIA
# card, and the default path of the network: two cards on two networks, each with an
# address, and the default route on the second
world() {
    local w=$S/w/$1; rm -rf "$w"; mkdir -p "$w/root/etc" "$w/root/sys/module/nvidia" "$w/root/sys/bus/pci/devices/0000:01:00.0"
    mkdir -p "$w/root/proc/sys/kernel/random"; echo 6f1c2a3e-0000-4000-8000-000000000001 >"$w/root/proc/sys/kernel/random/boot_id"
    echo "100.00 0.00" >"$w/root/proc/uptime"
    echo 0x10de >"$w/root/sys/bus/pci/devices/0000:01:00.0/vendor"; echo 0x030000 >"$w/root/sys/bus/pci/devices/0000:01:00.0/class"
    printf '# the system\nUUID=1111 / xfs defaults 0 0\n' >"$w/root/etc/fstab"
    mkdir -p "$w/root/etc/weaver-setup"; printf '8.6\n8.9\n12.0\n12.1\n' >"$w/root/etc/weaver-setup/card-capabilities"
    echo "NVIDIA RTX A6000, 8.6" >"$w/gpus"
    mkdir -p "$w/root/etc/weaver-web/pairing/gate" "$w/root/etc/weaver-web/pairing/admin" "$w/root/etc/weaver-web/pairing/exchange" \
        "$w/root/etc/weaver-web/connectors" "$w/root/opt/weaver-web/bin" "$w/root/opt/weaver-appliance/bin" "$w/web"
    cp "$S/connector" "$w/root/opt/weaver-web/bin/gate-con"; cp "$S/connector" "$w/root/opt/weaver-web/bin/admin-con"
    cp "$S/survey" "$w/root/opt/weaver-appliance/bin/weaver-survey"
    mkdir -p "$w/root/etc/systemd/system"; printf '[Service]\nUser=weaver-admincon\n' >"$w/root/etc/systemd/system/weaver-web-admin-con@.service"
    # The weaver-admin service's units, laid, enabled and started when the appliance is made.
    for u in weaver-admin.socket weaver-admin.service; do
        printf '[Unit]\nDescription=%s\n' "$u" >"$w/root/etc/systemd/system/$u"
        mkdir -p "$w/units"; : >"$w/units/$u.enabled"; : >"$w/units/$u.active"
    done
    mkdir -p "$w/root/etc/weaver/stack" "$w/root/opt/weaver/bin"
    for b in worker weaver-spu weaver-gate weaver-state; do printf '#!/bin/sh\nexit 0\n' >"$w/root/opt/weaver/bin/$b"; chmod 0755 "$w/root/opt/weaver/bin/$b"; done
    cp "$S/admin" "$w/root/opt/weaver/bin/weaver-admin"
    echo /opt/weaver/bin/worker >"$w/root/etc/weaver/stack/worker-binary"; echo /opt/weaver/bin/weaver-spu >"$w/root/etc/weaver/stack/spu-binary"
    echo /opt/weaver/bin/weaver-gate >"$w/root/etc/weaver/stack/gate-binary"; echo /run >"$w/root/etc/weaver/stack/coordination-root"
    # The deploy copy under the stack's prefix, as install-carry.sh lays it, with a
    # stand-in create-agent.sh, the real admin-service.sh, whose judgment of a models place
    # the walk asks, stand-ins for the other three files it sources, and the install's default
    # agent-directory, which the walk moves to the state disk's place.
    echo /opt/weaver >"$w/root/etc/weaver/stack/prefix"; echo /var/lib/weaver-agent >"$w/root/etc/weaver/stack/agent-directory"
    mkdir -p "$w/root/opt/weaver/deploy"; cp "$S/create-agent" "$w/root/opt/weaver/deploy/create-agent.sh"
    cp "$DEPLOY/admin-service.sh" "$w/root/opt/weaver/deploy/admin-service.sh"
    for f in retired-python.sh selinux.sh account-drop.sh; do printf '# %s, as the deploy copy carries it\n' "$f" >"$w/root/opt/weaver/deploy/$f"; done
    mkdir -p "$w/root/etc/weaver-appliance"; echo "appliance.version = 1.0" >"$w/root/etc/weaver-appliance/stamp"
    mkdir -p "$w/root/usr/lib64"; echo "a library" >"$w/root/usr/lib64/libweaver-model.so.1"
    echo "/opt/weaver/bin/weaver-spu /usr/lib64/libweaver-model.so.1" >"$w/libs"
    # The stack's own folder, which no loader entry names, and its record: the six libraries
    # the first real run found missing on 2026-11-27, found only through the record's folder.
    echo /opt/weaver/lib >"$w/root/etc/weaver/stack/library-path"; mkdir -p "$w/root/opt/weaver/lib"
    # Each is a link to a versioned file beside it, as on the build target (2026-11-27).
    for l in libcudart.so.13 libcublas.so.13 libcurand.so.10 libggml-base.so.0 libggml.so.0 libllama.so.0; do
        echo "the library $l" >"$w/root/opt/weaver/lib/$l.0.1"; ln -s "$l.0.1" "$w/root/opt/weaver/lib/$l"
        echo "/opt/weaver/bin/weaver-spu via /opt/weaver/lib/$l" >>"$w/libs"
    done
    printf 'weaver-gatecon\nweaver-admincon\nweaver-admin\nweaver-pair\nnobody\nweaver 1000 1000 /bin/bash\n' >"$w/accounts"
    chmod 0755 "$w/root/etc/weaver-web" "$w/root/etc/weaver-web/pairing" "$w/root/etc/weaver-web/connectors" "$w/root/etc/weaver-web/pairing/exchange"
    chmod 0700 "$w/root/etc/weaver-web/pairing/gate" "$w/root/etc/weaver-web/pairing/admin"
    printf '%s 981\n%s 983\n' "$w/root/etc/weaver-web/pairing/gate" "$w/root/etc/weaver-web/pairing/exchange" >"$w/owners"
    printf 'card enp1s0 52:54:00:aa:01:01 up\naddr 192.0.2.10/24 dynamic\naddr 2001:db8::10/64\naddr fe80::10/64 scope=link\n' >"$w/net"
    printf 'card enp2s0 52:54:00:aa:02:02 up\naddr 198.51.100.10/24\n' >>"$w/net"
    echo "default via 198.51.100.1 dev enp2s0 proto dhcp" >"$w/route"
    echo "weaver-web.example 192.0.2.5" >"$w/hosts"
    : >"$w/mounts"; : >"$w/calls"
    disk "$1" sda 40 drive-scsi0 system=1
    disk "$1" sdb 120 drive-scsi1
    disk "$1" sdc 500 drive-scsi2 fstype=ext4 label=old uuid=2222cccc-0000-4000-8000-000000000002
}
# tool_parts WORLD: the parts the agent's tools need, as the stack's list names them and
# create-agent.sh asks for them. A world without them stands for an appliance that has none.
tool_parts() {
    local r=$S/w/$1/root
    mkdir -p "$r/opt/weaver/lib/weaver-shell-con-python/bin"
    printf '#!/bin/sh\nexit 0\n' | tee "$r/opt/weaver/bin/brush" "$r/opt/weaver/bin/weaver-shell-con" >"$r/opt/weaver/lib/weaver-shell-con-python/bin/python3.10"
    chmod 0755 "$r/opt/weaver/bin/brush" "$r/opt/weaver/bin/weaver-shell-con" "$r/opt/weaver/lib/weaver-shell-con-python/bin/python3.10"
    echo ls >"$r/opt/weaver/bin/brush.applets"; echo tree >"$r/opt/weaver/lib/weaver-shell-con-python.manifest"
    echo /opt/weaver/bin/brush >"$r/etc/weaver/stack/shell-binary"; echo /opt/weaver/bin/weaver-shell-con >"$r/etc/weaver/stack/shell-con-binary"
    echo /opt/weaver/lib/weaver-shell-con-python/bin/python3.10 >"$r/etc/weaver/stack/python-interpreter"
}
# seal WORLD: the world's MANIFEST, in the seal's form (make/seal): every regular file
# under its root, less the MANIFEST, then the files outside it that the walk calls there
# (the kits, the stand-ins and the system's programs, by the PATH the walk runs with),
# each by the path it is read at, then the links' marker. A case that keeps its own
# MANIFEST leaves a file keep-manifest in its world.
PROGRAMS=$(sed -n 's/^PROGRAMS="\(.*\)"$/\1/p' "$ROOT/walk/weaver-setup")
OUTSIDE=$S/manifest-outside
for n in $PROGRAMS bash nvidia-smi mokutil; do
    f=$(PATH=$P command -v "$n") && [[ $f == /* ]] && sha256sum -- "$(realpath -- "$f")"
done | LC_ALL=C sort -u -k2 >"$OUTSIDE"
seal() {
    local w=$S/w/$1
    [ -e "$w/keep-manifest" ] && return 0
    [ -d "$w/root/etc/weaver-appliance" ] || return 0
    { ( cd "$w/root" && find . -type f -not -path ./etc/weaver-appliance/MANIFEST -not -path './proc/*' -print0 \
          | LC_ALL=C sort -z | xargs -0 -r sha256sum | sed 's|  \./|  /|' )
      sha256sum -- "$S"/kit-*/weaver-setup "$S"/kit-*/read-*.py 2>/dev/null
      cat "$OUTSIDE"
      echo '# links: path TAB target, C-locale order'
    } >"$w/manifest.new" && mv -f -- "$w/manifest.new" "$w/root/etc/weaver-appliance/MANIFEST"
}
# walk KIT WORLD CASE-FILE DESC [VAR=VALUE...]: runs the walk; answers on standard input
walk() {
    local k=$S/kit-$1 w=$S/w/$2 c=$3 f=$T/$3.txt d=$4
    seal "$2"; shift 4
    { printf '## %s\n## %s\n\n' "$c" "$d"; } >"$f"
    # The interrupt at its default, as a login shell starts the walk: a script that runs
    # this test with & starts it with the interrupt ignored, which no shell can undo.
    env -i --default-signal=INT HOME="$S" LANG=C.UTF-8 PATH="$P" WALK_ROOT="$w/root" WALK_WORLD="$w" "$@" \
        bash "$k/weaver-setup" >>"$f" 2>&1
}
# walk_more KIT WORLD CASE-FILE DESC [VAR=VALUE...]: the walk run again in the same world,
# its screen written after the case's earlier one, under DESC
walk_more() {
    local k=$S/kit-$1 w=$S/w/$2 f=$T/$3.txt d=$4
    seal "$2"; shift 4
    printf '\n## %s\n\n' "$d" >>"$f"
    env -i --default-signal=INT HOME="$S" LANG=C.UTF-8 PATH="$P" WALK_ROOT="$w/root" WALK_WORLD="$w" "$@" \
        bash "$k/weaver-setup" >>"$f" 2>&1
}
# prompt WORLD: W0, the login snippet, sourced by an interactive shell
prompt() {
    local w=$S/w/$1
    env -i HOME="$S" PATH="$P" WALK_ROOT="$w/root" WALK_WORLD="$w" bash --norc --noprofile -i -c ". '$ROOT/walk/setup-prompt.sh'" 2>/dev/null
}
# installed WORLD LINE...: the installed walk's settings, which the prompt reads
installed() {
    local d=$S/w/$1/root/opt/weaver-appliance/libexec/weaver-setup; shift
    mkdir -p "$d"; printf '%s\n' "$@" >"$d/settings"
}
# want DESC CASE RC REGEX...: the case's exit status, and each regex in its transcript
want() {
    local d=$1 c=$2 rc=$3 got=$4 miss=; shift 4
    local rx; for rx in "$@"; do grep -qE -- "$rx" "$T/$c.txt" || miss="$miss /$rx/"; done
    if [ "$got" = "$rc" ] && [ -z "$miss" ]; then ok "$d"
    else bad "$d: exit $got (wanted $rc)${miss:+, NOT found:$miss}"; tail -n 20 "$T/$c.txt" | sed 's/^/      | /'; fi
}
lacks() { # lacks DESC CASE REGEX: the transcript does not hold REGEX
    if grep -qE -- "$3" "$T/$2.txt"; then bad "$1: /$3/ found"; else ok "$1"; fi
}
# last CHECK DESC CASE ...: want or lacks, on the last run alone of a case that holds more
# than one (walk_more), so a sentence of an earlier run never answers for it
last() {
    local check=$1; shift; mkdir -p "$S/last"
    awk '/^## /{ b = "" } { b = b $0 ORS } END { printf "%s", b }' "$T/$2.txt" >"$S/last/$2.txt"
    T=$S/last "$check" "$@"
}
calls() { grep -c "^$2" "$S/w/$1/calls" 2>/dev/null || true; }
# before_agent WORLD: the world's calls before create-agent.sh ran, all of them where it did not
before_agent() { awk '/^create-agent / { exit } { print }' "$S/w/$1/calls"; }
# start_calls WORLD: the world's calls before the survey ran, the start check's among them
# and none of the agent's step's
start_calls() { awk '/^as nobody: weaver-survey / { exit } { print }' "$S/w/$1/calls"; }
rc_of() { "$@"; echo $?; }
# block DESC CASE AFTER LINE...: the lines that follow the line matching AFTER, past one
# blank line, are exactly LINE..., in order
block() {
    local d=$1 c=$2 after=$3 got want; shift 3
    want=$(printf '%s\n' "$@")
    got=$(awk -v rx="$after" -v n="$#" 'f && NF == 0 && !k { next } f && k < n { print; k++ } $0 ~ rx { f = 1 }' "$T/$c.txt")
    if [ "$got" = "$want" ]; then ok "$d"; else bad "$d"; printf '%s\n' "$got" | sed 's/^/      | /'; fi
}
FP_ADMIN_ROWS=('      a001 b102 c203 d304' '      e405 f506 0607 1708' '      2809 390a 4a0b 5b0c' '      6c0d 7e0e 8f0f 9010')

# printk WORLD: the world's console log levels, as /proc/sys/kernel/printk holds them on
# a Fedora appliance whose kernel line has no quiet (7 at the console, 2026-11-28)
printk() { mkdir -p "$S/w/$1/root/proc/sys/kernel"; printf '7\t4\t1\t7\n' >"$S/w/$1/root/proc/sys/kernel/printk"; }
# ---------------------------------------------------------------- the clean pass, W0 to W5
world clean; tool_parts clean; echo /dev/tty1 >"$S/w/clean/tty"; echo 1000 >"$S/w/clean/uid"; printk clean
installed clean WALK_RUNNER=sudo
{ printf '## clean-pass\n## A new machine: the prompt at login, then the walk from start to end.\n\n'
  printf '## (W0: the login at the console, as the account the machine came with)\n'; prompt clean; printf '## (the person types sudo weaver-setup)\n'; } >"$T/clean-pass.w0"
rm -f "$S/w/clean/uid"
rc=$(rc_of walk sudo clean clean-pass "" SUDO_USER=weaver SUDO_TTY=/dev/tty1 \
    < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\nweaver-web.example:7443\nappliance-one\nboth\nyes\n'))
{ cat "$T/clean-pass.w0"; sed '1,3d' "$T/clean-pass.txt"; } >"$T/clean-pass.new" && mv "$T/clean-pass.new" "$T/clean-pass.txt"; rm -f "$T/clean-pass.w0"
want "the clean pass runs from start to end" clean-pass 0 "$rc" \
    'This machine is not set up yet' 'Type sudo weaver-setup to finish' 'This machine.s network cards:$' \
    '^  enp1s0  52:54:00:aa:01:01  link up  holds 192\.0\.2\.10/24 and 2001:db8::10/64$' '^  enp2s0  52:54:00:aa:02:02  link up  holds 198\.51\.100\.10/24$' \
    '^Is this address correct for enp1s0\? Type yes, no to give enp1s0 another, or unused to leave it serving neither plane: yes$' \
    '^Which plane does enp1s0 serve\? Type management, data or both: management$' \
    '^The management plane is on enp1s0, so enp2s0 serves the data plane\.$' \
    '^Weaver Web reaches this machine at 192\.0\.2\.10, on enp1s0\.$' '^The agent reaches the world outside at 198\.51\.100\.10, on enp2s0\.$' \
    '^The two planes are on separate cards and networks, as recommended\.$' 'Card: NVIDIA RTX A6000' 'The state disk is formatted' \
    'holds ext4, label old' 'Type erase to erase it' 'The models disk is formatted' \
    'The state disk is mounted at /mnt/weaver/state' 'The models are mounted at /mnt/weaver/models. Their disk holds 500 GiB' \
    'with 10 GB to spare' '^Setup calls Weaver Web at weaver-web\.example, port 7443, from 192\.0\.2\.10\.$' \
    '^In Weaver Web, open the page "Make an agent", at its first step, "Pair"\.$' \
    '^Compare the fingerprint there with this, four rows of four groups, and tick its box:$' \
    '^Then, under "Appliances waiting", pick this machine, appliance-one\.$' \
    '^Type the agent.s name in "Name the agent", and this code in "Code on the console":$' \
    '^      HWX5R 0F74A$' '^Then press "Pair"\.$' 'The code is good for 10 more minutes' \
    '^This screen goes on by itself once this machine is paired\.$' \
    '^Type shell, python or both, or press Enter for no tools: both$' '^The agent.s tools: this machine.s shell \(sh\), and write files and run Python \(write_file, run_python\)\.$' \
    'Weaver Web paired this machine, appliance-one, as the agent first' \
    '^Setup waits up to 30 seconds for Weaver Web to admit the management link\.$' '^The management link to Weaver Web is up: Weaver Web admitted it\.$' \
    '^The survey of this machine, /etc/weaver/survey\.json, reached Weaver Web with the pairing\.$' \
    '^Setup.s files and the programs it calls are as this appliance was made\.$' \
    '^Weaver Web lists this machine under "Appliances waiting" by the name typed here\.' \
    '^Its survey is in /etc/weaver/survey\.json\.$' \
    'paired with Weaver Web at weaver-web.example:7443, as the agent first' \
    '^The weaver-admin service is running\. The management link asks it on /run/weaver-admin\.sock\.$' \
    '^In Weaver Web, pick the agent.s model and press "Use this model"\. Pick its cards and press "Use this placement"\. Then press "Build it"\.$' \
    '^The model then moves onto the models disk at /mnt/weaver/models over the management link\. Weaver Web shows its progress, and says when it is done\.$' \
    '^If Weaver Web says the move failed or ended, press "Build it" there again, and it resumes\.$' \
    '^Once the model is on this machine, setup sets up the agent from what you chose in Weaver Web\.$' \
    '^Weaver Web confirmed the agent.s setup\.$' '^The agent.s folder goes on the state disk, at /mnt/weaver/state\.$' \
    '^create-agent\.sh runs as weaver, and asks for that account.s password through sudo where sudo needs it\.$' \
    '^create-agent\.sh ended with 0\. Its last words:$' '^  Made first\.$' \
    '^Weaver Web finds the agent by itself, in about a minute, and then checks its model\.$' \
    '^If its page says that a part failed, press the button there again\.$' \
    '^Setup asked weaver-admin to validate the agent first\. It answers config_invalid, naming loop: the agent has no loop yet\.$' \
    '^A new agent answers so\. Its state and its loop come from Weaver Web.s pages\.$' '^The agent first is set up\.$' \
    '^The agent.s folder is under /mnt/weaver/state\.$' \
    '^The agent.s state and its loop come from Weaver Web.s pages\. Setup brings neither, and loads nothing\.$'
lacks "Done: the walk says nothing of SSH's passwords or keys, since the appliance ships with SSH off" clean-pass 'ssh-copy-id|Password login|sshd'
lacks "  and no longer says the link only holds its certificate" clean-pass 'holds its certificate'
! grep -q 'sshd' "$S/w/clean/calls" && [ -z "$(grep '^systemctl ' "$S/w/clean/calls" | grep -vE -- ' -- (weaver-web-admin-con@first\.service|weaver-admin\.socket|weaver-admin\.service|weaver-admin\.socket weaver-admin\.service)$')" ] \
    && ok "  and calls systemctl for admin-con's instance and the weaver-admin service's units alone, and never touches sshd" || bad "the walk touched SSH, or another unit"
FP_AUTH_ROWS=('      8f3a 5c01 e722 b4d9' '      06a1 c3d5 f7e9 b2c4' '      1d3f 5b7a 9c0e 2f46' '      a8b6 c4d2 e0f1 937b')
block "W7: the code screen shows Weaver Web's fingerprint whole, four rows of four groups in their order, before the code" clean-pass \
    'with this, four rows of four groups, and tick its box:$' "${FP_AUTH_ROWS[@]}" '' 'Then, under "Appliances waiting", pick this machine, appliance-one.'
# The code's screen in the page's order, top to bottom: open the page, compare the
# fingerprint and tick its box, pick the appliance, name, code, button. Each line is
# found on its own, so the list is in the page's order, not the file's.
cs=""
for pat in '^In Weaver Web, open the page' '^Compare the fingerprint' '^      8f3a' '^Then, under "Appliances' '^Type the agent' '^      HWX5R' '^Then press "Pair"'; do
    n=$(grep -nE -m1 -- "$pat" "$T/clean-pass.txt" | cut -d: -f1); cs+="${n:-0} "
done
[[ " $cs" != *" 0 "* ]] && [ "$cs" = "$(tr ' ' '\n' <<<"$cs" | grep . | sort -n | tr '\n' ' ')" ] \
    && ok "W7: the code screen follows the page: compare the fingerprint and tick its box, pick the appliance, name the agent, enter the code, press the button" \
    || bad "W7: the code screen's order: lines $cs"
lacks "  and nothing is clicked beside the appliance" clean-pass 'Click|beside it'
grep -q "^Weaver Web's fingerprint, as the call saw it: 8f3a5c01e722b4d9" "$S/w/clean/root/var/lib/weaver-setup/pair.log" \
    && ok "W7: Weaver Web's fingerprint goes to the log too" || bad "W7: Weaver Web's fingerprint goes to the log"
lacks "W7: an address and port pasted in one piece asks no port" clean-pass 'Type the port'
# The question for Weaver Web's address says no prefix is wanted, and each of its lines,
# the prompt with it, stays within 80 columns (points 3 and 5 of the walk at the console).
block "W7: the question for Weaver Web's address says that no prefix is wanted" clean-pass '^Where is Weaver Web.$' \
    'Type its address on the management network, with no prefix such as /24,' \
    'or its address and port as Weaver Web shows them, such as 192.0.2.5:7443.' \
    "Weaver Web's address: weaver-web.example:7443"
wide=$(awk '/^Where is Weaver Web\?$/ { f = 1 } f { sub(/^Weaver Web.s address: .*/, "Weaver Web'"'"'s address: "); if (length($0) > 80) print } /^Weaver Web.s address: / { f = 0 }' "$T/clean-pass.txt")
[ -z "$wide" ] && ok "W7: each line of the question for Weaver Web's address is within 80 columns" || { bad "W7: lines of the question past 80 columns:"; sed 's/^/      | /' <<<"$wide"; }
# The console's kernel messages, quieted at the console for the walk's run (point 4): the
# clean pass runs at /dev/tty1, where the mount stand-in reads the level the walk set.
lv=$(sed -n 's/^console-level-at-mount //p' "$S/w/clean/calls" | sort -u | tr '\n' ' ')
[ "$lv" = "1 " ] && ok "the console's kernel messages are quieted at the console while the walk runs: the level is 1 at every mount" \
    || bad "the console's kernel messages are quieted at the console while the walk runs: levels at mount '$lv'"
[ "$(cut -f1 "$S/w/clean/root/proc/sys/kernel/printk")" = 7 ] \
    && grep -qx 'The console log level was 7, set to 1 for the walk.' "$S/w/clean/root/var/lib/weaver-setup/start.log" \
    && grep -qx 'The console log level is 7 again.' "$S/w/clean/root/var/lib/weaver-setup/start.log" \
    && ok "  and the level read before is set back when the walk ends, and the log says both" \
    || bad "the console's level after the walk: $(tr '\t' ' ' <"$S/w/clean/root/proc/sys/kernel/printk") | $(tr '\n' '|' <"$S/w/clean/root/var/lib/weaver-setup/start.log")"
a=$(grep -n "^Type its address on the management network" "$T/clean-pass.txt" | head -n 1 | cut -d: -f1); b=$(grep -n "Type this machine's name" "$T/clean-pass.txt" | head -n 1 | cut -d: -f1)
c=$(grep -n '^Setup calls Weaver Web at ' "$T/clean-pass.txt" | head -n 1 | cut -d: -f1)
[ -n "$a" ] && [ -n "$b" ] && [ -n "$c" ] && [ "$a" -lt "$b" ] && [ "$b" -lt "$c" ] \
    && ok "W7: Weaver Web's address is asked first, then the name, then the call" || bad "W7: Weaver Web's address is asked first, then the name, then the call ($a $b $c)"
order=$(grep -nE '^== .* ==$' "$T/clean-pass.txt" | cut -d: -f2- | tr '\n' '|')
[ "$order" = "== This machine ==|== The network ==|== The disks ==|== Where the disks are mounted ==|== The disks are ready ==|== The survey ==|== This machine's key ==|== Pairing with Weaver Web ==|== After pairing ==|== The model ==|== The agent ==|== Done ==|" ] \
    && ok "the steps come in the order the person meets them" || bad "the steps' order: $order"
F=$S/w/clean/root/etc/fstab
grep -qx 'UUID=0000aaaa-0000-4000-8000-[0-9a-f]* /mnt/weaver/state auto defaults,nofail,prjquota 0 2' "$F" \
    && grep -qx 'UUID=0000aaaa-0000-4000-8000-[0-9a-f]* /mnt/weaver/models auto defaults,nofail 0 2' "$F" \
    && grep -qx 'UUID=1111 / xfs defaults 0 0' "$F" \
    && ok "fstab: both disks by UUID with nofail, the state disk setup formatted with prjquota, and the system's own line kept" || { bad "fstab lines (nofail)"; sed 's/^/      | /' "$F"; }
# The state disk the walk formats carries project quotas, and it alone (the operator's
# approval of 2026-12-24): its format, its record, its mount now and its line in fstab.
[ "$(calls clean mkfs.ext4)" = 2 ] && grep -qx 'mkfs.ext4 -q -F -O quota,project -L weaver-state -- /dev/sdb' "$S/w/clean/calls" \
    && grep -qx 'mkfs.ext4 -q -F -L weaver-models -- /dev/sdc' "$S/w/clean/calls" \
    && ok "two disks formatted, each with its label, the state disk alone with project quotas" || bad "the formatting calls: $(grep '^mkfs' "$S/w/clean/calls" | tr '\n' '|')"
grep -qx "mount -o prjquota -- UUID=$(cat "$S/w/clean/disks/sdb/uuid") $S/w/clean/root/mnt/weaver/state" "$S/w/clean/calls" \
    && grep -qx "mount -- UUID=$(cat "$S/w/clean/disks/sdc/uuid") $S/w/clean/root/mnt/weaver/models" "$S/w/clean/calls" \
    && ok "  and the state disk is mounted with project quotas at once, the models disk as before" || bad "the mount calls: $(grep '^mount' "$S/w/clean/calls" | tr '\n' '|')"
grep -qx 'quota=project' "$S/w/clean/root/var/lib/weaver-setup/disk-state" && ! grep -q '^quota=' "$S/w/clean/root/var/lib/weaver-setup/disk-models" \
    && ok "  and the state disk's record says so, and the models disk's does not" || bad "the disks' records of project quotas: $(tr '\n' ' ' <"$S/w/clean/root/var/lib/weaver-setup/disk-state")"
[ "$(python3 -I -c 'import json, sys; print([(d["role"], d["project_quota"]) for d in json.load(open(sys.argv[1]))["drives"]])' "$S/w/clean/root/etc/weaver/survey.json" 2>&1)" = "[('state', True), ('models', False)]" ] \
    && ok "  and the survey reads project_quota true for the state drive, false for the models drive" || bad "the survey's project_quota"
lacks "  and the walk says nothing of project quotas where the state disk has them" clean-pass 'project quotas|shell-con'
[ -d "$S/w/clean/root/mnt/weaver/state" ] && [ -d "$S/w/clean/root/mnt/weaver/models" ] && [ "$(wc -l <"$S/w/clean/mounts")" = 2 ] \
    && ok "both places made under the scratch root and mounted" || bad "the places or mounts"
grep -qx 'state=/mnt/weaver/state' "$S/w/clean/root/var/lib/weaver-setup/directories" && grep -qx 'models=/mnt/weaver/models' "$S/w/clean/root/var/lib/weaver-setup/directories" \
    && ok "the walk's record names both places" || bad "the record of the places"
[ "$(tr '\n' ' ' <"$S/w/clean/root/var/lib/weaver-setup/planes")" = "management=192.0.2.10/24 management_card=enp1s0 data=198.51.100.10/24 data_card=enp2s0 layout=separate " ] \
    && ok "W2: two cards on two networks, each confirmed: the planes on separate cards and networks" || bad "W2: two cards on two networks, each confirmed: the planes on separate cards and networks: $(tr '\n' ' ' <"$S/w/clean/root/var/lib/weaver-setup/planes")"
[ ! -e "$S/w/clean/root/var/lib/weaver-setup/cards" ] && ! grep -q '^nmcli ' "$S/w/clean/calls" \
    && ok "W2: addresses confirmed are written nowhere: no connection, and no card in the record" || bad "W2: a confirmed address was written"
# the same machine again: the result stands, so nothing is asked and nothing changes
world clean2
rc=$(rc_of walk root clean2 rerun-first "A first run whose answers end at the pairing." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\n'))
cp "$S/w/clean2/root/etc/fstab" "$S/clean2-fstab"; n=$(calls clean2 mount)
rc=$(rc_of walk root clean2 rerun-done "The walk run again on a machine whose disks are set up, not yet paired: the cards confirmed again." < <(printf %s "$NETY"))
want "a run on a machine whose disks are set up says so and goes on to the pairing" rerun-done 1 "$rc" 'The disks were set up before' \
    '^Which plane does enp1s0 serve\? Type management, data or both, or press Enter for management, as set before: management$' \
    '^The two planes are on separate cards and networks, as recommended\.$' "Type its address on the management network"
lacks "  and asks for no disk" rerun-done 'Which disk is'
[ "$(calls clean2 mkfs.ext4)" = 2 ] && ok "  and formats nothing more" || bad "a set-up machine was formatted again"
grep -q 'defaults,nofail,prjquota 0 2$' "$S/clean2-fstab" && cmp -s "$S/clean2-fstab" "$S/w/clean2/root/etc/fstab" && [ "$(calls clean2 mount)" = "$n" ] \
    && ok "  and the state disk's line with prjquota is matched as it stands: fstab is not written again, and nothing is mounted" || bad "a set-up machine's fstab or mounts changed on a rerun"
lacks "  and says nothing of project quotas" rerun-done 'project quotas|shell-con'
# The same machine as the setup before project quotas left it: the state disk's line and
# record without them. The line is matched as that setup wrote it. Nothing is written,
# formatted or mounted again, and the walk says what the machine lacks.
sed -i 's/defaults,nofail,prjquota 0 2$/defaults,nofail 0 2/' "$S/w/clean2/root/etc/fstab"; sed -i '/^quota=/d' "$S/w/clean2/root/var/lib/weaver-setup/disk-state"
cut -f1,2 "$S/w/clean2/mounts" >"$S/w/clean2/mounts.new"; mv "$S/w/clean2/mounts.new" "$S/w/clean2/mounts"
rm -f "$S/w/clean2/disks/sdb/project"; cp "$S/w/clean2/root/etc/fstab" "$S/clean2-fstab"
rc=$(rc_of walk root clean2 rerun-earlier-setup "The walk run again on a machine an earlier setup made, whose state disk has no project quotas." < <(printf %s "$NETY"))
want "a machine an earlier setup made, its state disk without project quotas, is found set up and told what it lacks" rerun-earlier-setup 1 "$rc" 'The disks were set up before' \
    '^State here has no project quotas: setup gives them only to a state disk it formats\.$' \
    "^Only a limit on an agent's home folder needs them\\. Setup goes on\\.\$" "Type its address on the management network"
lacks "  and asks for no disk and no place" rerun-earlier-setup 'Which disk is|will be mounted at'
cmp -s "$S/clean2-fstab" "$S/w/clean2/root/etc/fstab" && [ "$(calls clean2 mount)" = "$n" ] && [ "$(calls clean2 mkfs.ext4)" = 2 ] \
    && ! grep -q '^quota=' "$S/w/clean2/root/var/lib/weaver-setup/disk-state" \
    && ok "  and its line is left as that setup wrote it: nothing is written, formatted or mounted" || bad "a machine an earlier setup made was changed on a rerun"
# The console's level at an SSH login, after a walk that stops, and after a termination.
# An SSH login's terminal receives no kernel message, so its walk leaves the level alone.
world kq1; echo /dev/pts/0 >"$S/w/kq1/tty"; printk kq1
rc=$(rc_of walk root kq1 console-level-ssh "Over SSH: the walk runs to the pairing's first question, then stops without an answer." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\n'))
lv=$(sed -n 's/^console-level-at-mount //p' "$S/w/kq1/calls" | sort -u | tr '\n' ' ')
[ "$rc" = 1 ] && [ "$lv" = "7 " ] && [ "$(cat "$S/w/kq1/root/proc/sys/kernel/printk")" = $'7\t4\t1\t7' ] \
    && ! grep -q 'console log level' "$S/w/kq1/root/var/lib/weaver-setup/start.log" 2>/dev/null \
    && ok "the console's level is not touched by a walk over SSH" || bad "the console's level over SSH: exit $rc, levels at mount '$lv'"
# A walk at the console that stops without an answer sets the level back on its way out.
world kq2; echo /dev/tty1 >"$S/w/kq2/tty"; printk kq2
rc=$(rc_of walk root kq2 console-level-stopped "At the console: the walk runs to the pairing's first question, then stops without an answer." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\n'))
lv=$(sed -n 's/^console-level-at-mount //p' "$S/w/kq2/calls" | sort -u | tr '\n' ' ')
[ "$rc" = 1 ] && [ "$lv" = "1 " ] && [ "$(cut -f1 "$S/w/kq2/root/proc/sys/kernel/printk")" = 7 ] \
    && ok "the console's level is set back when a walk at the console stops" || bad "the console's level after a stop: exit $rc, levels at mount '$lv', now $(tr '\t' ' ' <"$S/w/kq2/root/proc/sys/kernel/printk")"
# A walk at the console terminated while it waits at a question sets the level back too.
world kq3; echo /dev/tty1 >"$S/w/kq3/tty"; printk kq3; seal kq3; mkfifo "$S/kq3.fifo"
printf '## console-level-terminated\n## At the console: the walk is terminated while it waits at its first question.\n\n' >"$T/console-level-terminated.txt"
( env -i HOME="$S" LANG=C.UTF-8 PATH="$P" WALK_ROOT="$S/w/kq3/root" WALK_WORLD="$S/w/kq3" bash "$S/kit-root/weaver-setup" \
    <"$S/kq3.fifo" >>"$T/console-level-terminated.txt" 2>&1; echo $? >"$S/kq3.rc" ) &
kq3=$!; exec 7>"$S/kq3.fifo"
for i in $(seq 100); do grep -q '^Is this address correct for enp1s0' "$T/console-level-terminated.txt" && break; sleep 0.1; done
lv=$(cut -f1 "$S/w/kq3/root/proc/sys/kernel/printk")
kill -TERM "$(pgrep -P "$kq3")" 2>/dev/null; exec 7>&-; wait "$kq3"
[ "$lv" = 1 ] && [ "$(cat "$S/kq3.rc")" = 143 ] && [ "$(cut -f1 "$S/w/kq3/root/proc/sys/kernel/printk")" = 7 ] \
    && ok "the console's level is set back when a walk at the console is terminated at a question" \
    || bad "the console's level after a termination: level while waiting $lv, exit $(cat "$S/kq3.rc"), now $(tr '\t' ' ' <"$S/w/kq3/root/proc/sys/kernel/printk")"

# ---------------------------------------------------------------- W0: the prompt
world w0; installed w0 WALK_RUNNER=root
out=$(prompt w0); grep -q 'This machine is not set up yet' <<<"$out" && grep -q 'Type weaver-setup' <<<"$out" && ok "W0: the prompt shows at the console while not paired" || bad "W0: no prompt"
echo 1000 >"$S/w/w0/uid"; out=$(prompt w0); grep -q 'Type weaver-setup' <<<"$out" && ok "W0: under WALK_RUNNER=root an account's login is told no sudo" || bad "W0: WALK_RUNNER=root names: $out"
installed w0 WALK_RUNNER=sudo SECOND_RUN=stop
out=$(prompt w0); grep -q 'Type sudo weaver-setup' <<<"$out" && ok "W0: an account's login is told to type sudo weaver-setup" || bad "W0: the account's prompt"
echo /dev/pts/0 >"$S/w/w0/tty"; out=$(prompt w0); grep -q 'Type sudo weaver-setup' <<<"$out" && ok "W0: the prompt shows over SSH" || bad "W0: the prompt shows over SSH"
rm -f "$S/w/w0/uid"; echo none >"$S/w/w0/tty"; out=$(prompt w0); [ -z "$out" ] && ok "W0: no prompt without a terminal" || bad "W0: a prompt without a terminal"
rm -f "$S/w/w0/tty"; mkdir -p "$S/w/w0/root/var/lib/weaver-setup"; echo console=x >"$S/w/w0/root/var/lib/weaver-setup/paired"
out=$(prompt w0); [ -z "$out" ] && ok "W0: no prompt once paired" || bad "W0: a prompt on a paired machine"
# The command is named from the setting, read as data, and none where it cannot be read.
rm -f "$S/w/w0/root/var/lib/weaver-setup/paired"
unnamed() { out=$(prompt w0); grep -q 'This machine is not set up yet' <<<"$out" && ! grep -q 'Type ' <<<"$out"; }
rm -rf "$S/w/w0/root/opt/weaver-appliance/libexec"
unnamed && ok "W0: with no settings file the prompt names no command" || bad "W0: no settings file: $out"
installed w0 WALK_RUNNER= SECOND_RUN=stop
unnamed && ok "W0: with the setting empty the prompt names no command" || bad "W0: an empty setting: $out"
installed w0 "touch $S/w/w0/sourced" 'WALK_RUNNER=$(touch '"$S/w/w0/sourced"')'
unnamed && [ ! -e "$S/w/w0/sourced" ] && ok "W0: the settings are read as data and never run" || bad "W0: the settings were run, or a command was named: $out"
installed w0 WALK_RUNNER=sudo
out=$(env -i PATH="$P" WALK_ROOT="$S/w/w0/root" WALK_WORLD="$S/w/w0" bash --posix --norc --noprofile -i -c "set -eu; . '$ROOT/walk/setup-prompt.sh'; echo after" 2>/dev/null)
grep -q 'Type sudo weaver-setup' <<<"$out" && grep -qx after <<<"$out" && ok "W0: a POSIX shell under set -eu goes on after the prompt" || bad "W0: a POSIX shell: $out"

# ---------------------------------------------------------------- W1: the start
world w1
rc=$(rc_of walk shipped w1 refused-settings-empty "The walk as shipped, with its two unruled settings empty." </dev/null)
want "W1: an empty setting stops the start" refused-settings-empty 2 "$rc" 'These settings are empty: WALK_RUNNER SECOND_RUN'
lacks "  and nothing runs" refused-settings-empty '== The network =='
mv "$S/w/w1/root/etc/weaver-setup/card-capabilities" "$S/w/w1/cards.aside"
rc=$(rc_of walk root w1 refused-cards-missing "The file listing the cards the appliance can use is missing." </dev/null)
want "W1: without the list of cards the walk does not start" refused-cards-missing 2 "$rc" 'It has no list of the cards it can use'
lacks "  and nothing runs" refused-cards-missing '== The network =='
printf '8.6\nsm_89\n' >"$S/w/w1/root/etc/weaver-setup/card-capabilities"
rc=$(rc_of walk root w1 refused-cards-malformed "The list of cards holds a line that is not a compute capability." </dev/null)
want "W1: a list of cards with a malformed line does not start" refused-cards-malformed 2 "$rc" 'not a compute capability: sm_89'
printf '8.6\nsm_89' >"$S/w/w1/root/etc/weaver-setup/card-capabilities"
rc=$(rc_of walk root w1 refused-cards-malformed-last "The list of cards ends in a line that is not a compute capability, with no newline after it." </dev/null)
want "W1: a malformed last line with no newline is read, and does not start" refused-cards-malformed-last 2 "$rc" 'not a compute capability: sm_89'
mv "$S/w/w1/cards.aside" "$S/w/w1/root/etc/weaver-setup/card-capabilities"
echo 1000 >"$S/w/w1/uid"
rc=$(rc_of walk root w1 refused-not-root "WALK_RUNNER=root; an account, not root, types weaver-setup." </dev/null)
want "W1: root's walk refuses an account" refused-not-root 1 "$rc" '^Setup runs as root\.$' 'Log in as root'
rm -f "$S/w/w1/uid"
rc=$(rc_of walk root w1 refused-root-through-sudo "WALK_RUNNER=root; an account types sudo weaver-setup." SUDO_USER=someone </dev/null)
want "W1: root's walk refuses sudo from an account" refused-root-through-sudo 1 "$rc" '^Setup runs as root\.$'
rc=$(rc_of walk sudo w1 refused-sudo-not-through-sudo "WALK_RUNNER=sudo; root types weaver-setup with no sudo." </dev/null)
want "W1: the sudo walk refuses root's own login" refused-sudo-not-through-sudo 1 "$rc" 'through sudo' 'type sudo weaver-setup'
echo /dev/pts/3 >"$S/w/w1/tty"
rc=$(rc_of walk root w1 ssh-root "Root logs in over SSH and types weaver-setup; stopped at the first question." </dev/null)
want "W1: the walk runs over SSH" ssh-root 1 "$rc" '== The network ==' 'stopped without an answer' 'Type weaver-setup to go on'
rc=$(rc_of walk sudo w1 sudo-over-ssh "WALK_RUNNER=sudo over SSH: sudo names the login's pseudo-terminal (SUDO_TTY); stopped at the first question." SUDO_USER=weaver SUDO_TTY=/dev/pts/0 </dev/null)
want "W1: the walk runs over SSH through sudo" sudo-over-ssh 1 "$rc" '== The network ==' 'Type sudo weaver-setup to go on'
echo none >"$S/w/w1/tty"
rc=$(rc_of walk root w1 refused-no-terminal "No terminal at all: typed through ssh without -t, or from a script." </dev/null)
want "W1: the walk refuses without a terminal" refused-no-terminal 1 "$rc" '^Setup asks questions, so it needs a terminal\.$' '^Log in at the VM.s console or over SSH, then type weaver-setup\.$'
lacks "  and nothing runs" refused-no-terminal '== The disks =='
rc=$(rc_of walk sudo w1 sudo-at-console "WALK_RUNNER=sudo through sudo's own terminal, typed at the console (SUDO_TTY); stopped at the first question." SUDO_USER=someone SUDO_TTY=/dev/tty1 </dev/null)
want "W1: through sudo, the console is the terminal sudo names" sudo-at-console 1 "$rc" '== The network ==' 'stopped without an answer' 'Type sudo weaver-setup to go on'
rm -f "$S/w/w1/tty"
mkdir -p "$S/w/w1/root/var/lib/weaver-setup"
# The holder says it holds the lock only once flock has taken it, and the second walk
# starts only once that word has come, within 10 seconds: elapsed time is no evidence.
rm -f -- "$S/lock-held"; mkfifo "$S/lock-held"
( exec 9>>"$S/w/w1/root/var/lib/weaver-setup/lock"; flock 9 && echo held >"$S/lock-held"; exec sleep 30 ) & HOLDER=$!
# Opened for reading and writing, so the open never waits for the holder and the read's
# own bound holds.
exec 8<>"$S/lock-held"; held=; read -r -t 10 -u 8 held || true; exec 8<&-
if [ "$held" = held ]; then
    rc=$(rc_of walk root w1 refused-lock-held "A second walk while another holds the lock." </dev/null)
    want "W1: the lock holds a second walk out" refused-lock-held 1 "$rc" '^Setup is already running on this machine\.$'
else bad "W1: the lock's holder did not say it held the lock within 10 seconds"; fi
kill "$HOLDER" 2>/dev/null; wait "$HOLDER" 2>/dev/null; rm -f -- "$S/lock-held"
rc=$(rc_of walk root w1 stopped-no-answer "The person gives no answer at the first question." </dev/null)
want "W1: no answer stops the walk, and says how to go on" stopped-no-answer 1 "$rc" 'Setup stopped without an answer' 'Type weaver-setup to go on from here'

# ---------------------------------------------------------------- W1: a half-done machine resumes
world half
rc=$(rc_of walk root half half-done-first "Cut short: the state disk is laid, then no answer for the models disk." < <(printf %s "$NETY"$'2\nsdb\n'))
want "half-done: the first run lays the state disk, then stops" half-done-first 1 "$rc" 'The state disk is formatted' 'stopped without an answer'
rc=$(rc_of walk root half resumed-at-models "The walk again: it goes on at the models disk." < <(printf %s "$NETY"$'3\nerase\nsdc\n\n\n'))
want "half-done: the walk resumes at the first step whose result is absent" resumed-at-models 1 "$rc" "Type its address on the management network" \
    'started on this machine before' 'The state disk was chosen before: sdb' 'Which disk is the models disk' 'The models disk is mounted'
lacks "  and does not ask for the state disk again" resumed-at-models 'Which disk is the state disk'
[ "$(calls half mkfs.ext4)" = 2 ] && ok "  and each disk was formatted once" || bad "half-done: the formatting count is $(calls half mkfs.ext4)"
world half2
rc=$(rc_of walk root half2 half-done-places "Cut short after both disks: no answer for the state disk's place." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n'))
rc=$(rc_of walk root half2 resumed-at-places "The walk again: it goes on at the places." < <(printf %s "$NETY"$'\n\n'))
want "half-done: with both disks laid, the walk resumes at the places" resumed-at-places 1 "$rc" "Type its address on the management network" 'The models disk was chosen before: sdc' 'The state disk is mounted at /mnt/weaver/state'
lacks "  and asks for no disk" resumed-at-places 'Which disk is'

# ---------------------------------------------------------------- W9: the second run
world paired; mkdir -p "$S/w/paired/root/var/lib/weaver-setup"
printf 'console=weaver-web.example:7443\nagent=first\nsince=2027-01-05\n' >"$S/w/paired/root/var/lib/weaver-setup/paired"
# Its agent was set up before, so each second run here says so in one line. The agent's
# step on a second run has its own worlds (the agent, at Confirm, below).
printf 'confirmed=dt-0123456789abcdef\nexit=0\noutcome=made\nvalidate=loop\nsince=2027-01-05\n' >"$S/w/paired/root/var/lib/weaver-setup/made"
# the records the survey needs, so it would write a file here if the walk let it
printf 'state=/mnt/weaver/state\nmodels=/mnt/weaver/models\n' >"$S/w/paired/root/var/lib/weaver-setup/directories"
printf '%s\n' management=192.0.2.10/24 management_card=enp1s0 data=198.51.100.10/24 data_card=enp2s0 layout=separate separable=yes \
    >"$S/w/paired/root/var/lib/weaver-setup/planes"
mkdir -p "$S/w/paired/root/etc/weaver-web/connectors/first/admin" "$S/w/paired/root/mnt/weaver/models"
printf 'certificate = "c"\nkey_file = "/etc/weaver-web/connectors/first/admin/admin-con.key"\nadmin_socket = "/run/weaver-admin.sock"\n' \
    >"$S/w/paired/root/etc/weaver-web/connectors/first/admin/admin-con.toml"
rc=$(rc_of walk root paired second-run-stop "SECOND_RUN=stop on a paired machine whose link's service was never enabled." < <(printf '\n'))
want "W9: under stop, the second run says so and stops" second-run-stop 0 "$rc" 'This machine is paired with Weaver Web at weaver-web.example:7443, as the agent first' 'stops here'
want "W9: a paired machine's second run enables and starts the link's service where it is not running, and says so" second-run-stop 0 "$rc" \
    "^The management link's service, weaver-web-admin-con@first\\.service, was not enabled\\. Setup enabled it, so it starts at every boot\\.$" \
    "^The management link's service, weaver-web-admin-con@first\\.service, was not running\\. Setup starts it\\.$" \
    '^The management link to Weaver Web is up: Weaver Web admitted it\.$'
grep -qx 'systemctl enable --quiet -- weaver-web-admin-con@first.service' "$S/w/paired/calls" && grep -qx 'systemctl start -- weaver-web-admin-con@first.service' "$S/w/paired/calls" \
    && ! grep -q '^systemctl restart' "$S/w/paired/calls" && ok "  and starts it, not restarts it" || bad "the second run's link calls: $(grep '^systemctl' "$S/w/paired/calls" | tr '\n' '|')"
lacks "  and checks nothing more" second-run-stop '== The network =='
n_start=$(grep -c '^systemctl \(start\|restart\|enable\) ' "$S/w/paired/calls"); n_stop=$(grep -c '^systemctl stop ' "$S/w/paired/calls")
rc=$(rc_of walk ask paired second-run-ask "SECOND_RUN=ask on a paired machine." < <(printf '\n'))
want "W9: a link's service that runs is left as it is" second-run-ask 0 "$rc" "^The management link's service, weaver-web-admin-con@first\\.service, is running\\.$"
[ "$(grep -c '^systemctl \(start\|restart\|enable\) ' "$S/w/paired/calls")" = "$n_start" ] && [ "$(grep -c '^systemctl stop ' "$S/w/paired/calls")" = "$n_stop" ] \
    && ok "  and it is neither enabled again, started nor stopped" || bad "a running link's service was started again, or stopped"
want "W9: under ask, the network and the card are checked again" second-run-ask 0 "$rc" 'checks the network and the card again' '== The card ==' 'Nothing else changes' \
    '^This machine has no survey file, /etc/weaver/survey\.json\. Setup does not write it on a paired machine\.$'
[ ! -e "$S/w/paired/root/etc/weaver/survey.json" ] && [ "$(grep -c '^as nobody: weaver-survey ' "$S/w/paired/calls")" = 1 ] \
    && ok "  and a paired machine with no survey file is surveyed, and not given one" || bad "the second run wrote a survey file, or did not survey"
lacks "  and no SSH key is brought" second-run-ask 'SSH key'
lacks "  and the disks are left alone" second-run-ask '== The disks =='
# The link of a service that runs, by its last link line in the run standing (#786).
LU=weaver-web-admin-con@first.service; lj=$S/w/paired/journal/$(tail -n 1 "$S/w/paired/units/$LU.runs")
cp "$lj" "$S/link-lines"
want "W9: a running link's last line is shown as it was recorded, with its time" second-run-ask 0 "$rc" '^Weaver Web admitted the management link\. The last line its service wrote of it:$' \
    "^  $(sed -n 's/\x1b\[[0-9;]*m//g; s/ *INFO.*(admin): admitted by .*//p' "$lj" | tail -n 1) +INFO .*first \(admin\): admitted by weaver-web\.example:7443, cadence 15s$"
for i in $(seq 300); do echo "another line of the service, $i"; done >>"$lj"
rc=$(rc_of walk root paired second-run-link-long "SECOND_RUN=stop where the link was admitted long ago, and the service wrote much since." < <(printf '\n'))
want "W9: an admission far back in the service's run is found" second-run-link-long 0 "$rc" '\(admin\): admitted by weaver-web\.example:7443, cadence 15s$' 'stops here'
LOST='; reconnecting in 1.4s'
for down in "Connection refused (os error 111)$LOST" "refused unknown-key$LOST" 'refused revoked: the key is gone. Install it again. Retrying at the cap, in 60s' "admitted by nobody$LOST"; do
    case $down in Conn*) n=lost ;; *unknown*) n=refused ;; *cap*) n=cap ;; *) n=words ;; esac
    cp "$S/link-lines" "$lj"; [ $n = words ] && : >"$lj" && down="the peer said first (admin): $down"
    printf '\033[2m2027-01-05T09:00:00.000000Z\033[0m \033[33m WARN\033[0m weaver_web::link::client: first (admin): %s\n' "$down" >>"$lj"
    rc=$(rc_of walk root paired "second-run-link-$n" "SECOND_RUN=stop where the service runs and its link is down: $n." < <(printf '\n'))
    want "W9: a running service whose link is down is said, and the run stops: $n" "second-run-link-$n" 1 "$rc" '^The management link to Weaver Web is not up\. The last line its service wrote of it:$' \
        '^  2027-01-05T09:00:00\.000000Z  WARN weaver_web::link::client: first \(admin\): ' 'The service tries again by itself\.'
    lacks "  and no button is named" "second-run-link-$n" 'press "Build it"'
done
printf 'first (admin): admitted by \001\033[2Jhost now\n' >"$lj"
rc=$(rc_of walk root paired second-run-link-bytes "SECOND_RUN=stop where the link's last line holds bytes no console should be sent." < <(printf '\n'))
want "W9: the line's other bytes do not reach the console" second-run-link-bytes 0 "$rc" '^  first \(admin\): admitted by \?\?\[2Jhost now$'
echo 'admin-con for first, server weaver-web.example:7443: asking the service at /run/weaver-admin.sock' >"$lj"
rc=$(rc_of walk root paired second-run-link-no-line "SECOND_RUN=stop where the service runs and wrote no link line yet." < <(printf '\n'))
want "W9: a service that wrote no link line is said so, and nothing is claimed" second-run-link-no-line 0 "$rc" '^Its service has written no line of the management link yet, so setup does not know whether the link is up\.$' 'stops here'
lacks "  and the link is not said to be up" second-run-link-no-line 'admitted the management link'
mkdir -p "$S/w/paired/link"; : >"$S/w/paired/link/unreadable"; cp "$S/link-lines" "$lj"
rc=$(rc_of walk root paired second-run-link-unread "SECOND_RUN=stop where the journal cannot be read." < <(printf '\n'))
want "W9: a journal that cannot be read is not said to hold no line" second-run-link-unread 0 "$rc" "^The service's journal could not be read, so setup does not know whether the link is up\.$" 'stops here'
rm -rf "$S/w/paired/link"
rm -f "$S/w/paired/units/weaver-web-admin-con@first.service.active"
rc=$(rc_of walk root paired second-run-link-stopped "SECOND_RUN=stop on a paired machine whose link's service is enabled and stopped." < <(printf '\n'))
want "W9: an enabled link's service that is not running is started" second-run-link-stopped 0 "$rc" \
    "^The management link's service, weaver-web-admin-con@first\\.service, was not running\\. Setup starts it\\.$" '^The management link to Weaver Web is up: Weaver Web admitted it\.$' 'stops here'
lacks "  and is not said to be enabled again" second-run-link-stopped 'was not enabled'
rm -f "$S/w/paired/units/weaver-web-admin-con@first.service.active"; mkdir -p "$S/w/paired/link"; echo silent >"$S/w/paired/link/outcome"
rc=$(rc_of walk root paired second-run-link-silent "SECOND_RUN=stop on a paired machine whose link Weaver Web does not admit." < <(printf '\n'))
want "W9: a link started on a second run and not admitted is a refusal" second-run-link-silent 1 "$rc" '^Weaver Web did not admit the management link within 30 seconds\.$' 'link\.log'
lacks "  and the run does not reach its stop" second-run-link-silent 'stops here'
rm -rf "$S/w/paired/link"

# ---------------------------------------------------------------- W2: the network
# The step comes before the disks, so each case stops at the first disk question unless
# it is refused first.
net() { local w=$1; shift; printf '%s\n' "$@" >"$S/w/$w/net"; }  # net WORLD LINE...: the world's cards
planes() { tr '\n' ' ' <"$S/w/$1/root/var/lib/weaver-setup/planes" 2>/dev/null; }
cards() { tr '\n' ' ' <"$S/w/$1/root/var/lib/weaver-setup/cards" 2>/dev/null; }
C1='card enp1s0 52:54:00:aa:01:01 up' C2='card enp2s0 52:54:00:aa:02:02 up' C3='card enp3s0 52:54:00:aa:03:03 up'
L1='^On one network, the agent.s traffic and Weaver Web.s management of this machine travel together\.$'
ADD='nmcli connection add type ethernet con-name'
# Two cards with no address, both typed: one with a gateway and two name servers, one with neither.
world nt; net nt "$C1" "$C2"; : >"$S/w/nt/route"
rc=$(rc_of walk root nt net-both-typed "Two cards with no address, at the console: each given an address typed, the first with a gateway and name servers." \
    < <(printf %s $'192.0.2.10/24\n192.0.2.1\n192.0.2.53 192.0.2.54\nyes\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: two cards with no address, each typed: written, shown, and given a plane" net-both-typed 1 "$rc" \
    '^  enp1s0  52:54:00:aa:01:01  link up  holds no address$' '^enp1s0 has no address\.$' \
    '^How does enp1s0 get its address\? Type dhcp to take one from the network, an address with its prefix such as 192\.0\.2\.10/24, or unused to leave enp1s0 as it is: 192\.0\.2\.10/24$' \
    '^Setup writes this for enp1s0, through NetworkManager:$' '^  the address 192\.0\.2\.10/24$' '^  the gateway 192\.0\.2\.1$' \
    '^  the name servers 192\.0\.2\.53, 192\.0\.2\.54$' '^Write this for enp1s0\? Type yes to write it, or no to choose again: yes$' \
    '^enp1s0 now holds 192\.0\.2\.10/24\.$' '^  no gateway$' '^  no name server$' '^enp2s0 now holds 198\.51\.100\.10/24\.$' \
    '^The management plane is on enp1s0, so enp2s0 serves the data plane\.$' \
    '^The two planes are on separate cards and networks, as recommended\.$' '== The disks =='
grep -qx "$ADD setup-new-enp1s0 ifname enp1s0 connection.autoconnect yes connection.autoconnect-priority 100 ipv4.method manual ipv4.addresses 192.0.2.10/24 ipv6.method disabled ipv4.gateway 192.0.2.1 ipv4.dns 192.0.2.53,192.0.2.54" "$S/w/nt/calls" \
    && grep -qx "$ADD setup-new-enp2s0 ifname enp2s0 connection.autoconnect yes connection.autoconnect-priority 100 ipv4.method manual ipv4.addresses 198.51.100.10/24 ipv6.method disabled" "$S/w/nt/calls" \
    && grep -qx 'nmcli --wait 30 connection up id weaver-enp1s0' "$S/w/nt/calls" && grep -qx 'nmcli --wait 30 connection up id weaver-enp2s0' "$S/w/nt/calls" \
    && ok "  and each card's connection is written through NetworkManager as typed, then brought up" || { bad "the typed connections: $(grep '^nmcli' "$S/w/nt/calls" | tr '\n' '|')"; }
[ "$(cards nt)" = "enp1s0=typed enp2s0=typed " ] && [ "$(planes nt)" = "management=192.0.2.10/24 management_card=enp1s0 data=198.51.100.10/24 data_card=enp2s0 layout=separate " ] \
    && ok "  and the record names each card set and each plane" || bad "the record after two typed cards: $(cards nt)| $(planes nt)"
# The same machine again: what the first run wrote is shown and confirmed, and the plane's Enter is the plane before.
rc=$(rc_of walk root nt net-second-run "The same machine again: each card's address confirmed, the first card's plane by Enter." < <(printf %s $'yes\n\nyes\n'))
want "W2: a second run shows what the first run wrote and asks to confirm it" net-second-run 1 "$rc" \
    '^Setup gave enp1s0 its address before, as typed then\.$' '^Setup gave enp2s0 its address before, as typed then\.$' \
    '^Is this address correct for enp1s0\? Type yes, no to give enp1s0 another, or unused to leave it serving neither plane: yes$' \
    '^Which plane does enp1s0 serve\? Type management, data or both, or press Enter for management, as set before: $' \
    '^The two planes are on separate cards and networks, as recommended\.$' '== The disks =='
[ "$(grep -c "^$ADD " "$S/w/nt/calls")" = 2 ] && ok "  and writes nothing again" || bad "a second run wrote a connection again"
# One card by DHCP, one typed
world nh; net nh "$C1" "$C2"; : >"$S/w/nh/route"; echo "enp1s0 192.0.2.50/24" >"$S/w/nh/dhcp"
rc=$(rc_of walk root nh net-dhcp-and-typed "Two cards with no address: the first takes one from the network (DHCP), the second is typed." \
    < <(printf %s $'dhcp\nyes\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: a card given an address by DHCP holds the network's address" net-dhcp-and-typed 1 "$rc" \
    '^  an address from the network.s own address server \(DHCP\)$' '^enp1s0 now holds 192\.0\.2\.50/24\.$' \
    '^Weaver Web reaches this machine at 192\.0\.2\.50, on enp1s0\.$' '== The disks =='
grep -qx "$ADD setup-new-enp1s0 ifname enp1s0 connection.autoconnect yes connection.autoconnect-priority 100 ipv4.method auto ipv6.method disabled" "$S/w/nh/calls" \
    && [ "$(cards nh)" = "enp1s0=dhcp enp2s0=typed " ] && ok "  and its connection takes its address from the network, recorded as dhcp" || bad "the DHCP connection: $(cards nh)"
# Two cards with addresses: the first confirmed, the second not
world ncn
rc=$(rc_of walk root ncn net-confirmed-and-not "Two cards with addresses: the first confirmed, the second not, and given another typed." \
    < <(printf %s $'yes\nmanagement\nno\n198.51.100.20/24\n\n\nyes\n'))
want "W2: an address not confirmed goes through the loop" net-confirmed-and-not 1 "$rc" \
    '^Is this address correct for enp2s0\? Type yes, no to give enp2s0 another, or unused to leave it serving neither plane: no$' \
    '^enp2s0 now holds 198\.51\.100\.20/24\.$' '^The agent reaches the world outside at 198\.51\.100\.20, on enp2s0\.$'
! grep -q 'weaver-enp1s0' "$S/w/ncn/calls" && grep -q "^$ADD setup-new-enp2s0 " "$S/w/ncn/calls" && [ "$(cards ncn)" = "enp2s0=typed " ] \
    && ok "  and the card confirmed is not changed" || bad "a confirmed card was changed: $(grep '^nmcli' "$S/w/ncn/calls" | tr '\n' '|')"
# One card, both planes on purpose
world nsh; net nsh "$C1" 'addr 192.0.2.10/24'
rc=$(rc_of walk root nsh net-shared-on-purpose "One card with an address: confirmed, both planes, then the word." < <(printf %s $'yes\nboth\nshared\n'))
want "W2: both planes on one card go on only on the word, and are shown" net-shared-on-purpose 1 "$rc" \
    '^Both planes would share enp1s0\.$' "$L1" '^A second card on a second network keeps them apart\. That is the setup we recommend\.$' \
    '^Type shared to put both planes on enp1s0, or press Enter to choose its plane again: shared$' '^Both planes share enp1s0, as you chose\.$' \
    '^The agent reaches the world outside at the same address\.$' '^The two planes share one card, as you chose\.$' '== The disks =='
[ "$(planes nsh)" = "management=192.0.2.10/24 management_card=enp1s0 data=192.0.2.10/24 data_card=enp1s0 layout=shared " ] \
    && ok "  and the record says shared on one card" || bad "the record of one card shared: $(planes nsh)"
world nsb; net nsb "$C1" 'addr 192.0.2.10/24'
rc=$(rc_of walk root nsb refused-no-data-plane "One card: both, then Enter at the word, then management alone." < <(printf %s $'yes\nboth\n\nmanagement\n'))
want "W2: Enter at the word asks the plane again, and no card for the data plane is refused" refused-no-data-plane 1 "$rc" \
    '^Which plane does enp1s0 serve\? Type management, data or both: management$' \
    '^No card serves the data plane, so the agent cannot reach the world outside\.$' \
    '^Type weaver-setup to go through the cards again\. To put both planes on one card, type both at its plane\.$'
[ ! -e "$S/w/nsb/root/var/lib/weaver-setup/planes" ] && [ "$(calls nsb mkfs.ext4)" = 0 ] && ok "  and no plane is recorded, and no disk is touched" || bad "no data plane: a plane recorded or a disk touched"
world nsm; net nsm "$C1" 'addr 192.0.2.10/24'
rc=$(rc_of walk root nsm refused-no-management-plane "One card: data alone." < <(printf %s $'yes\ndata\n'))
want "W2: no card for the management plane is refused" refused-no-management-plane 1 "$rc" '^No card serves the management plane, so Weaver Web cannot reach this machine\.$'
# A card that gets no address, then the loop again
world nna; net nna "$C1" "$C2"; : >"$S/w/nna/route"
rc=$(rc_of walk root nna net-no-address-got "Two cards: the first by DHCP gets no address, then is typed; the second typed." \
    < <(printf %s $'dhcp\nyes\n192.0.2.10/24\n\n\nyes\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: a card that gets no address says so and offers the loop again" net-no-address-got 1 "$rc" \
    '^enp1s0 got no address within 30 seconds\.$' '^Check its network in the hypervisor, then choose again, or type unused\.$' \
    '^enp1s0 now holds 192\.0\.2\.10/24\.$' '== The disks =='
[ "$(grep -c '^How does enp1s0 get its address' "$T/net-no-address-got.txt")" = 2 ] && [ "$(grep -c '^sleep 1$' "$S/w/nna/calls")" = 0 ] \
    && ok "  and a connection NetworkManager could not bring up is answered at once, with no wait" || bad "the connection that did not come up: $(grep -c '^sleep' "$S/w/nna/calls") sleeps"
# A connection that comes up with no address yet is waited for, five looks a second apart.
world nnb; net nnb "$C1"; : >"$S/w/nnb/route"; touch "$S/w/nnb/nm-up-silent"
rc=$(rc_of walk root nnb net-no-address-waited "One card: DHCP comes up with no address within the wait, then the card is left unused." < <(printf %s $'dhcp\nyes\nunused\n'))
want "W2: a connection up with no address is waited for, then said" net-no-address-waited 1 "$rc" '^enp1s0 got no address within 30 seconds\.$'
[ "$(grep -c '^sleep 1$' "$S/w/nnb/calls")" = 4 ] && ok "  and the wait is bounded: five looks, a second apart" || bad "the wait for an address: $(grep -c '^sleep' "$S/w/nnb/calls") sleeps"
a2=$(grep -n "^$ADD setup-new-enp1s0 " "$S/w/nna/calls" | sed -n 2p | cut -d: -f1)
o=$(grep -nx 'nmcli connection modify id weaver-enp1s0 connection.id setup-old-enp1s0' "$S/w/nna/calls" | cut -d: -f1)
m=$(grep -nx 'nmcli connection modify id setup-new-enp1s0 connection.id weaver-enp1s0' "$S/w/nna/calls" | sed -n 2p | cut -d: -f1)
d=$(grep -nx 'nmcli connection delete id setup-old-enp1s0' "$S/w/nna/calls" | cut -d: -f1)
[ -n "$a2" ] && [ -n "$o" ] && [ -n "$m" ] && [ -n "$d" ] && [ "$a2" -lt "$o" ] && [ "$o" -lt "$m" ] && [ "$m" -lt "$d" ] \
    && [ "$(ls "$S/w/nna/nm" | tr '\n' ' ')" = "weaver-enp1s0 weaver-enp2s0 " ] \
    && ok "  and the first attempt's connection steps aside once the second is written, which then takes its name, and only then goes" || bad "the first attempt's connection: $(grep -E '^nmcli connection (delete|modify)' "$S/w/nna/calls" | tr '\n' '|')"
# nmcli reads a bare -- as a connection's name (1.58.1, measured 2026-12-12), and the
# stand-in does too: no call names a connection after it.
! grep -hE '^nmcli .*connection (delete|modify|up) -- ' "$S"/w/*/calls && ok "  and every connection is named by id, never after --" || bad "a connection named after --"
# Questions answered wrong, each asked again
world nq; net nq "$C1" "$C2"; : >"$S/w/nq/route"
rc=$(rc_of walk root nq net-words-refused "Each answer of the loop given wrong first: an address without its prefix, a network's own address, a link-local address, a gateway off the network, a name server of the other kind, Enter at write, a plane not named." \
    < <(printf %s $'192.0.2.10\n192.0.2.0/24\nfe80::1/64\n192.0.2.10/24\n198.51.100.1\n\n2001:db8::53\n\n\nwrite\nno\n192.0.2.10/24\n\n\nyes\nmgmt\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: each wrong answer of the step is said and asked again" net-words-refused 1 "$rc" \
    '^That is not an address with its prefix: 192\.0\.2\.10\.$' '^That is not an address with its prefix: 192\.0\.2\.0/24\.$' \
    '^That is not an address with its prefix: fe80::1/64\.$' \
    '^That is not a gateway on the network of 192\.0\.2\.10/24: 198\.51\.100\.1\.$' \
    '^Those are not one to three name servers of the address.s kind: 2001:db8::53\.$' \
    '^Enter alone answers nothing here, so nothing is written yet\.$' '^That is not yes or no\.$' \
    '^Nothing was written for enp1s0\.$' '^That is not management, data or both\.$' '== The disks =='
[ "$(grep -c "^$ADD setup-new-enp1s0 " "$S/w/nq/calls")" = 1 ] && ok "  and nothing is written until write is typed" || bad "a connection written before write"
# Enter at the write question, twice, as at the console on 2026-11-28: neither a yes nor
# a no. The question is asked again, the loop is not, and yes then writes.
world nen; net nen "$C1" "$C2"; : >"$S/w/nen/route"
rc=$(rc_of walk root nen net-enter-at-write "Two cards with no address: Enter pressed twice at the write question, then yes." \
    < <(printf %s $'192.0.2.10/24\n\n\n\n\nyes\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: Enter at the write question answers nothing, and the question is asked again" net-enter-at-write 1 "$rc" \
    '^Write this for enp1s0\? Type yes to write it, or no to choose again: $' '^enp1s0 now holds 192\.0\.2\.10/24\.$' '== The disks =='
[ "$(grep -c '^Enter alone answers nothing here, so nothing is written yet\.$' "$T/net-enter-at-write.txt")" = 2 ] \
    && [ "$(grep -c '^How does enp1s0 get its address' "$T/net-enter-at-write.txt")" = 1 ] \
    && ! grep -q '^Nothing was written for enp1s0' "$T/net-enter-at-write.txt" && [ "$(grep -c "^$ADD setup-new-enp1s0 " "$S/w/nen/calls")" = 1 ] \
    && ok "  and Enter is taken for neither a yes nor a no: each Enter says so, the loop is not asked again, and yes writes once" \
    || bad "W2: Enter at the write question: $(grep -c '^Enter alone' "$T/net-enter-at-write.txt") said, $(grep -c '^How does enp1s0' "$T/net-enter-at-write.txt") loops, $(grep -c "^$ADD setup-new-enp1s0 " "$S/w/nen/calls") written"
# A stray character around an answer, as a paste or a stray key leaves it, is taken off:
# the answer is what the person meant (point 1 of the walk at the console, 2026-11-28).
# Each answer is shown in the transcript as typed, a tab as ^I and a carriage return as ^M.
world nst; net nst "$C1" "$C2"; : >"$S/w/nst/route"
rc=$(rc_of walk root nst net-stray-taken "Two cards with no address, each answer with a stray space, tab or carriage return around it." \
    < <(printf %s $'192.0.2.10/24 \n 192.0.2.1\n\t192.0.2.53 192.0.2.54\t\nyes\r\nmanagement\n198.51.100.10/24\r\n\n\nyes\n'))
want "W2: answers with a stray space, tab or carriage return around them are taken" net-stray-taken 1 "$rc" \
    '^How does enp1s0 get its address\? .*: 192\.0\.2\.10/24 $' '^Type the gateway.s address, or press Enter for none:  192\.0\.2\.1$' \
    '^Type the name servers. addresses, separated by spaces, or press Enter for none: \^I192\.0\.2\.53 192\.0\.2\.54\^I$' \
    '^Write this for enp1s0\? Type yes to write it, or no to choose again: yes\^M$' '^How does enp2s0 get its address\? .*: 198\.51\.100\.10/24\^M$' \
    '^enp1s0 now holds 192\.0\.2\.10/24\.$' '^enp2s0 now holds 198\.51\.100\.10/24\.$' '== The disks =='
lacks "  and none of them is refused" net-stray-taken '^That (is|are) not|^Those are not|^That answer holds'
grep -q "^$ADD setup-new-enp1s0 .* ipv4.addresses 192.0.2.10/24 " "$S/w/nst/calls" \
    && ok "W2: an address with a space after it is taken as the address" || bad "W2: an address with a space after it is taken as the address"
grep -q "^$ADD setup-new-enp1s0 .* ipv4.gateway 192.0.2.1 " "$S/w/nst/calls" \
    && ok "W2: a gateway with a space before it is taken as the gateway" || bad "W2: a gateway with a space before it is taken as the gateway"
grep -q "^$ADD setup-new-enp1s0 .* ipv4.dns 192.0.2.53,192.0.2.54$" "$S/w/nst/calls" \
    && ok "W2: name servers with a tab before and after are taken as the name servers" || bad "W2: name servers with a tab before and after are taken as the name servers"
grep -q "^$ADD setup-new-enp2s0 .* ipv4.addresses 198.51.100.10/24 " "$S/w/nst/calls" \
    && ok "W2: an address with a carriage return after it is taken as the address" || bad "W2: an address with a carriage return after it is taken as the address"
# Any other character outside printable ASCII is named, and the question asked again. It
# never reaches the console: an arrow key's escape printed back moves the cursor up.
world nsn; net nsn "$C1" "$C2"; : >"$S/w/nsn/route"
rc=$(rc_of walk root nsn net-stray-named "Two cards with no address: the first answer begins with an arrow key's escape, the second ends in a non-breaking space a paste carried, the third holds a tab inside it, then the address alone." \
    < <(printf %s $'\e[A192.0.2.10/24\n192.0.2.10/24\xc2\xa0\n192.0.2.10\t/24\n192.0.2.10/24\n\n\nyes\nmanagement\n198.51.100.10/24\n\n\nyes\n'))
want "W2: an answer holding another character outside printable ASCII is named and asked again" net-stray-named 1 "$rc" \
    '^How does enp1s0 get its address\? .*: \^\[\[A192\.0\.2\.10/24$' \
    '^That answer holds an escape \(ESC\), as an arrow key types\.$' \
    '^That answer holds a character that is not plain ASCII, such as one a paste brings\.$' '^That answer holds a tab\.$' \
    '^Type it again\. Backspace corrects a mistake here, and the arrow keys do not\.$' '^enp1s0 now holds 192\.0\.2\.10/24\.$' '== The disks =='
[ "$(grep -c '^How does enp1s0 get its address' "$T/net-stray-named.txt")" = 4 ] && [ "$(grep -c "^$ADD setup-new-enp1s0 " "$S/w/nsn/calls")" = 1 ] \
    && ! LC_ALL=C grep -q $'\e' "$T/net-stray-named.txt" \
    && ok "  and the escape never reaches the console, and only the address alone is written" || bad "W2: an answer holding an escape: printed or written"
world nqc
rc=$(rc_of walk root nqc net-confirm-word "A word that is not yes, no or unused at the confirmation, then yes." < <(printf %s $'maybe\nyes\nmanagement\nyes\n'))
want "W2: a word at the confirmation other than yes, no or unused is asked again" net-confirm-word 1 "$rc" '^That is not yes, no or unused\.$' '== The disks =='
# Three cards: one left unused, a card left once both planes have theirs, a card that is down
world n3; net n3 "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 192.0.2.99/24' "$C3" 'addr 198.51.100.10/24' 'card enp4s0 52:54:00:aa:04:04 up'
rc=$(rc_of walk root n3 net-three-cards "Four cards: the second left unused, the third confirmed for the data plane, the fourth left as it is." < <(printf %s $'yes\nmanagement\nunused\nyes\n'))
want "W2: a card left unused says so, and a card past both planes is left as it is" net-three-cards 1 "$rc" \
    '^enp2s0 is left unused\. Setup gives it no plane and changes nothing on it\.$' \
    '^The management plane is on enp1s0, so enp3s0 serves the data plane\.$' \
    '^Both planes have their card, so setup leaves enp4s0 as it is\.$' '== The disks =='
lacks "  and the card past both planes is not asked about" net-three-cards 'How does enp4s0'
world nlu; net nlu "$C1" "$C2" 'addr 198.51.100.10/24'
rc=$(rc_of walk root nlu net-loop-unused "Two cards: the first, with no address, left unused, then the second takes both planes." < <(printf %s $'unused\nyes\nboth\nshared\n'))
want "W2: unused at the loop leaves a card with no address as it is" net-loop-unused 1 "$rc" '^enp1s0 is left unused\. Setup gives it no plane and changes nothing on it\.$' '== The disks =='
! grep -q '^nmcli' "$S/w/nlu/calls" && ok "  and nothing is written" || bad "a card left unused was written"
world ndn; net ndn 'card enp1s0 52:54:00:aa:01:01 down' 'addr 192.0.2.10/24' "$C2" 'addr 198.51.100.10/24'
rc=$(rc_of walk root ndn net-card-down "The first card is down with an address; the second takes both planes." < <(printf %s $'yes\nboth\nshared\n'))
want "W2: a card that is down serves neither plane, and is left as it is" net-card-down 1 "$rc" \
    '^  enp1s0  52:54:00:aa:01:01  link down  holds 192\.0\.2\.10/24$' '^enp1s0 is down, so it can serve neither plane\. Setup leaves it as it is\.$' \
    '^To use it, connect it in the hypervisor, then type weaver-setup again\.$' '^Both planes share enp2s0, as you chose\.$'
# Two cards on one network: Enter goes through the cards again, then the word
world n2s; net n2s "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 192.0.2.20/24'
rc=$(rc_of walk root n2s net-same-network "Two cards on one network: Enter goes through the cards again, then the word." < <(printf %s $'yes\nmanagement\nyes\n\nyes\nmanagement\nyes\nshared\n'))
want "W2: two cards on one network go on only on the word, and the shared network is said" net-same-network 1 "$rc" \
    '^Both addresses are on the network 192\.0\.2\.0/24\.$' "$L1" '^A second network keeps them apart\. That is the setup we recommend\.$' \
    '^Type shared to keep both planes on one network, or press Enter to go through the cards again: shared$' '^The two planes share one network, as you chose\.$'
[ "$(grep -c '^Is this address correct for enp1s0' "$T/net-same-network.txt")" = 2 ] && [ "$(planes n2s)" = "management=192.0.2.10/24 management_card=enp1s0 data=192.0.2.20/24 data_card=enp2s0 layout=shared " ] \
    && ok "  and Enter went through the cards again" || bad "two cards on one network: $(planes n2s)"
# NetworkManager refuses the setting
world nmf; net nmf "$C1"; : >"$S/w/nmf/route"; touch "$S/w/nmf/nm-add-fails"
rc=$(rc_of walk root nmf refused-nm-refuses "One card with no address: NetworkManager refuses the setting, then the card is left unused." < <(printf %s $'dhcp\nyes\nunused\n'))
want "W2: a setting NetworkManager refuses is said, and the loop offered again" refused-nm-refuses 1 "$rc" \
    '^NetworkManager did not take the setting for enp1s0, so its connections stand as they were\.$' '^Its reason is in /var/lib/weaver-setup/network\.log\. Choose again, or type unused\.$' \
    '^No card serves the management plane, so Weaver Web cannot reach this machine\.$'
grep -q 'the stand-in refuses' "$S/w/nmf/root/var/lib/weaver-setup/network.log" && ok "  and NetworkManager's words are in the log" || bad "NetworkManager's refusal not logged"
# A connection that does not come up, on a card that still holds an address from before:
# that address is not read as the new connection's.
world nuf; net nuf "$C1" 'addr 192.0.2.77/24 dynamic'; touch "$S/w/nuf/nm-up-fails"
rc=$(rc_of walk root nuf net-up-fails "One card with an address: the operator asks for DHCP, the connection does not come up, then the card is left unused." \
    < <(printf %s $'no\ndhcp\nyes\nunused\n'))
want "W2: a connection that does not come up is said, though the card holds an address from before" net-up-fails 1 "$rc" \
    '^enp1s0 got no address within 30 seconds\.$' '^No card serves the management plane, so Weaver Web cannot reach this machine\.$'
lacks "  and the address from before is not taken as the new connection's" net-up-fails '^enp1s0 now holds'
[ -z "$(cards nuf)" ] && ok "  and no card is recorded" || bad "a connection that did not come up was recorded: $(cards nuf)"
want "  and unused says the card keeps the connection written for it" net-up-fails 1 "$rc" \
    '^enp1s0 is left unused\. Setup gives it no plane\. It keeps the connection setup wrote for it, weaver-enp1s0\.$'
lacks "  and does not say nothing changed on it" net-up-fails 'changes nothing on it'
# A setting NetworkManager refuses on a card whose earlier connection holds its address:
# the new one is added first, so the refusal takes nothing away, and unused is true.
world nkp; net nkp "$C1" 'addr 192.0.2.77/24 dynamic'; touch "$S/w/nkp/nm-add-fails"; mkdir -p "$S/w/nkp/nm"
printf '{"con-name": "weaver-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' >"$S/w/nkp/nm/weaver-enp1s0"
rc=$(rc_of walk root nkp net-refused-keeps "One card with the address its earlier connection holds: the new setting is refused, then the card is left unused." \
    < <(printf %s $'no\ndhcp\nyes\nunused\n'))
want "W2: a setting refused on a card with a connection leaves that connection standing" net-refused-keeps 1 "$rc" \
    '^NetworkManager did not take the setting for enp1s0, so its connections stand as they were\.$' \
    '^enp1s0 is left unused\. Setup gives it no plane and changes nothing on it\.$'
[ "$(ls "$S/w/nkp/nm" | tr '\n' ' ')" = "weaver-enp1s0 " ] && grep -q '"ipv4.method": "auto"' "$S/w/nkp/nm/weaver-enp1s0" \
    && ok "  and the earlier connection stands as it was" || bad "a refused setting took the earlier connection away: $(ls "$S/w/nkp/nm" | tr '\n' ' ')"
# Each step NetworkManager refuses puts back the steps before it, so the card's
# connections stand as they were: a first write whose new connection cannot take its
# name, and a write over an earlier connection that will not step aside, whose aside name
# the new one cannot take, or which cannot be deleted. nm_case WORLD CASE FLAG NAME
# [EARLIER]: EARLIER, where given, is the card's connection before the walk.
nm_before() { local f; for f in "$S/w/$1/nm"/*; do [ -e "$f" ] && printf '%s=%s\n' "${f##*/}" "$(cat "$f")"; done; }
nm_case() {
    local w=$1 c=$2 flag=$3 nm=$4 earlier=${5:-} before
    world "$w"; mkdir -p "$S/w/$w/nm"; printf '%s\n' $nm >"$S/w/$w/$flag"
    if [ -n "$earlier" ]; then
        net "$w" "$C1" 'addr 192.0.2.77/24 dynamic'
        printf '{"con-name": "%s", "ifname": "enp1s0", "ipv4.method": "auto"}' "$earlier" >"$S/w/$w/nm/$earlier"
        before=$(nm_before "$w" | sed "s/$earlier/weaver-enp1s0/g")
        rc=$(rc_of walk root "$w" "$c" "One card whose earlier connection is $earlier: NetworkManager refuses $flag of $nm, then the card is left unused." \
            < <(printf %s $'no\ndhcp\nyes\nunused\n'))
    else
        net "$w" "$C1"; : >"$S/w/$w/route"; before=
        rc=$(rc_of walk root "$w" "$c" "One card with no connection: NetworkManager refuses $flag of $nm, then the card is left unused." \
            < <(printf %s $'dhcp\nyes\nunused\n'))
    fi
    want "W2: $c: the refusal is said, and the card's connections stand as they were" "$c" 1 "$rc" \
        '^NetworkManager did not take the setting for enp1s0, so its connections stand as they were\.$' \
        '^enp1s0 is left unused\. Setup gives it no plane and changes nothing on it\.$'
    [ "$(nm_before "$w")" = "$before" ] && ok "  and they do: $(nm_before "$w" | cut -d= -f1 | tr '\n' ' ')" \
        || bad "$c: the card's connections are now: $(nm_before "$w" | tr '\n' '|'), not: $(printf %s "$before" | tr '\n' '|')"
}
nm_case nrf net-rename-refused-first nm-modify-fails setup-new-enp1s0
nm_case nas net-aside-refused nm-modify-fails weaver-enp1s0 weaver-enp1s0
nm_case nrr net-rename-refused-replace nm-modify-fails setup-new-enp1s0 weaver-enp1s0
nm_case ndr net-delete-refused-replace nm-delete-fails setup-old-enp1s0 weaver-enp1s0
# A walk stopped between two steps left the earlier connection aside, as setup-old-CARD:
# it takes its name back, though the new setting is then refused.
world nso; mkdir -p "$S/w/nso/nm"; touch "$S/w/nso/nm-add-fails"; net nso "$C1" 'addr 192.0.2.77/24 dynamic'
printf '{"con-name": "setup-old-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' >"$S/w/nso/nm/setup-old-enp1s0"
rc=$(rc_of walk root nso net-aside-left "One card whose earlier connection a stopped walk left aside as setup-old-enp1s0: the new setting is refused, then the card is left unused." \
    < <(printf %s $'no\ndhcp\nyes\nunused\n'))
want "W2: an earlier connection a stopped walk left aside takes its name back" net-aside-left 1 "$rc" \
    '^NetworkManager did not take the setting for enp1s0, so its connections stand as they were\.$'
[ "$(nm_before nso)" = 'weaver-enp1s0={"con-name": "weaver-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' ] \
    && ok "  and it stands as weaver-enp1s0" || bad "the connection left aside: $(nm_before nso | tr '\n' '|')"
# A refusal that cannot be put back is said as it is, and unused does not say nothing changed.
world npb; mkdir -p "$S/w/npb/nm"; net npb "$C1"; : >"$S/w/npb/route"
echo setup-new-enp1s0 >"$S/w/npb/nm-modify-fails"; echo setup-new-enp1s0 >"$S/w/npb/nm-delete-fails"
rc=$(rc_of walk root npb net-put-back-refused "One card with no connection: the new connection can neither take its name nor be deleted, then the card is left unused." \
    < <(printf %s $'dhcp\nyes\nunused\n'))
want "W2: a refusal NetworkManager will not let setup put back is said as it is" net-put-back-refused 1 "$rc" \
    '^NetworkManager refused to put enp1s0.s connections back as they were, and still holds setup-new-enp1s0\.$' \
    '^Its reasons are in /var/lib/weaver-setup/network\.log\. Choose again, or type unused\.$' \
    '^enp1s0 is left unused\. Setup gives it no plane\. Its connections are not as they were: /var/lib/weaver-setup/network\.log names what NetworkManager refused\.$'
lacks "  and does not say its connections stand as they were" net-put-back-refused 'stand as they were'
# A refused delete of the new connection does not keep the earlier one aside: it takes its
# name back all the same, at the start of a run after a stopped walk, and where the new
# one cannot take the name. kept_case WORLD CASE DESC INPUT LEFT: after the walk the card
# holds weaver-enp1s0 as the earlier one was, and setup-new-enp1s0, which is left.
kept_case() {
    local w=$1 c=$2 d=$3 in=$4
    rc=$(rc_of walk root "$w" "$c" "$d" < <(printf %s "$in"))
    want "W2: $c: the walk names the connection left, and no other" "$c" 1 "$rc" \
        '^NetworkManager refused to put enp1s0.s connections back as they were, and still holds setup-new-enp1s0\.$' \
        '^Its reasons are in /var/lib/weaver-setup/network\.log\. Choose again, or type unused\.$' \
        '^enp1s0 is left unused\. Setup gives it no plane\. Its connections are not as they were: /var/lib/weaver-setup/network\.log names what NetworkManager refused\.$'
    lacks "  and does not say they stand as they were" "$c" 'stand as they were'
    [ "$(ls "$S/w/$w/nm" | tr '\n' ' ')" = "setup-new-enp1s0 weaver-enp1s0 " ] && grep -q '"ipv4.method": "auto"' "$S/w/$w/nm/weaver-enp1s0" \
        && ok "  and the earlier connection has its name back" || bad "$c: the card's connections are now: $(nm_before "$w" | tr '\n' '|')"
}
world nsk; mkdir -p "$S/w/nsk/nm"; net nsk "$C1" 'addr 192.0.2.77/24 dynamic'
printf '{"con-name": "setup-old-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' >"$S/w/nsk/nm/setup-old-enp1s0"
printf '{"con-name": "setup-new-enp1s0", "ifname": "enp1s0", "ipv4.method": "manual"}' >"$S/w/nsk/nm/setup-new-enp1s0"
echo setup-new-enp1s0 >"$S/w/nsk/nm-delete-fails"
kept_case nsk net-new-kept-first "A stopped walk left both setup-new-enp1s0 and setup-old-enp1s0, and the new one cannot be deleted, then the card is left unused." \
    $'no\ndhcp\nyes\nunused\n'
! grep -q "^$ADD " "$S/w/nsk/calls" && ok "  and nothing is added over the one left" || bad "a connection added though setup-new-enp1s0 stands"
world nrk; mkdir -p "$S/w/nrk/nm"; net nrk "$C1" 'addr 192.0.2.77/24 dynamic'
printf '{"con-name": "weaver-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' >"$S/w/nrk/nm/weaver-enp1s0"
echo setup-new-enp1s0 >"$S/w/nrk/nm-modify-fails"; echo setup-new-enp1s0 >"$S/w/nrk/nm-delete-fails"
kept_case nrk net-new-kept-rename "One card with an earlier connection: the new one can neither take its name nor be deleted, then the card is left unused." \
    $'no\ndhcp\nyes\nunused\n'
# The other step refused: the earlier connection cannot take its name back, and is named.
world nok; mkdir -p "$S/w/nok/nm"; net nok "$C1" 'addr 192.0.2.77/24 dynamic'
printf '{"con-name": "setup-old-enp1s0", "ifname": "enp1s0", "ipv4.method": "auto"}' >"$S/w/nok/nm/setup-old-enp1s0"
echo setup-old-enp1s0 >"$S/w/nok/nm-modify-fails"
rc=$(rc_of walk root nok net-old-kept-aside "A stopped walk left setup-old-enp1s0, and it cannot take its name back, then the card is left unused." \
    < <(printf %s $'no\ndhcp\nyes\nunused\n'))
want "W2: an earlier connection that cannot take its name back is named as left" net-old-kept-aside 1 "$rc" \
    '^NetworkManager refused to put enp1s0.s connections back as they were, and still holds setup-old-enp1s0\.$'
lacks "  and does not say its connections stand as they were" net-old-kept-aside 'stand as they were'
# A typed IPv6 address
world n6; net n6 "$C1"; : >"$S/w/n6/route"
rc=$(rc_of walk root n6 net-typed-ipv6 "One card given an IPv6 address typed, with a link-local gateway and a name server, then both planes." \
    < <(printf %s $'2001:db8::10/64\nfe80::1\n2001:db8::53\nyes\nboth\nshared\n'))
want "W2: a typed IPv6 address is written with its gateway and name server" net-typed-ipv6 1 "$rc" '^enp1s0 now holds 2001:db8::10/64\.$' '== The disks =='
grep -qx "$ADD setup-new-enp1s0 ifname enp1s0 connection.autoconnect yes connection.autoconnect-priority 100 ipv6.method manual ipv6.addresses 2001:db8::10/64 ipv4.method disabled ipv6.gateway fe80::1 ipv6.dns 2001:db8::53" "$S/w/n6/calls" \
    && ok "  and its connection is IPv6 alone" || bad "the IPv6 connection: $(grep "^$ADD" "$S/w/n6/calls")"
# No card at all
world nn0; : >"$S/w/nn0/net"; : >"$S/w/nn0/route"
rc=$(rc_of walk root nn0 refused-no-card "No network card on the machine." </dev/null)
want "W2: a machine with no network card is refused" refused-no-card 1 "$rc" '^  none$' '^This machine has no network card\.$' \
    '^Give this VM a network card in the hypervisor, then type weaver-setup again\.$'
# Before the survey, each plane's address is read again on its card
world nam; printf '%s\n' "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 198.51.100.77/24' >"$S/w/nam/net-after-mount"
rc=$(rc_of walk root nam refused-plane-moved "The data plane's address changes while the disks are set up." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\n'))
want "W6: a plane's address gone from its card before the survey is refused" refused-plane-moved 1 "$rc" \
    '^An address chosen for a plane is no longer on its card, or the card is down\.$' '^Type weaver-setup to go through the network again\. The disks stay as they are\.$'
lacks "  and the survey does not run" refused-plane-moved '== The survey =='

# The record holds the address the person confirmed. moved WORLD N LINE...: the world's
# cards are LINE... from the Nth reading on.
moved() { local w=$S/w/$1; echo "$2" >"$w/net-at"; shift 2; printf '%s\n' "$@" >"$w/net-next"; }
planes_rec() { grep -E '^(management|data)=' "$S/w/$1/root/var/lib/weaver-setup/planes" 2>/dev/null | tr '\n' ' '; }
AGAIN='^A card chosen for a plane no longer holds the address you confirmed, or is down\.$'
world rn1; moved rn1 3 "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 198.51.100.77/24'
rc=$(rc_of walk root rn1 net-lease-moved "The data plane's lease changes while its card is answered for." < <(printf %s "$NETY$NETY"))
want "W2: an address changed after its confirmation is asked again" net-lease-moved 1 "$rc" "$AGAIN" \
    '^Is this address correct for enp2s0\? .*: yes$' '^Weaver Web reaches this machine at 192\.0\.2\.10, on enp1s0\.$' '== The disks =='
[ "$(grep -c '^Is this address correct for enp2s0?' "$T/net-lease-moved.txt")" = 2 ] \
    && [ "$(planes_rec rn1)" = "management=192.0.2.10/24 data=198.51.100.77/24 " ] \
    && ok "  and the record holds the address confirmed the second time" || bad "a moved lease's record: $(planes_rec rn1)"
world rn2; net rn2 "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 192.0.2.20/24'
moved rn2 4 "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 192.0.2.77/24'
rc=$(rc_of walk root rn2 net-lease-moved-shared "A lease changes while the word on one network is asked." < <(printf %s "$NETY"$'shared\n'"$NETY"$'shared\n'))
want "W2: an address changed while one network is asked about is asked again" net-lease-moved-shared 1 "$rc" "$AGAIN" '== The disks =='
[ "$(planes_rec rn2)" = "management=192.0.2.10/24 data=192.0.2.77/24 " ] \
    && ok "  and the record holds the new address once confirmed" || bad "a lease moved at the shared word: $(planes_rec rn2)"
world rn3; moved rn3 3 "$C1" 'addr 192.0.2.10/24' "$C2" 'addr 198.51.100.77/24' 'addr 198.51.100.10/24'
rc=$(rc_of walk root rn3 net-address-added "The data plane's card gains an address and keeps the confirmed one." < <(printf %s "$NETY"))
want "W2: a card that keeps its confirmed address is not asked again" net-address-added 1 "$rc" \
    '^The agent reaches the world outside at 198\.51\.100\.10, on enp2s0\.$' '== The disks =='
lacks "  and nothing says it changed" net-address-added "$AGAIN"
[ "$(planes_rec rn3)" = "management=192.0.2.10/24 data=198.51.100.10/24 " ] \
    && ok "  and the record holds the confirmed address, not the card's first" || bad "an added address: $(planes_rec rn3)"

# A card whose state reads UNKNOWN is not up: the survey and the console's lines keep an
# address only on a card that is UP, so the walk's reader does too.
got=$(printf '%s' '[{"ifindex": 2, "ifname": "enp9s0", "operstate": "UNKNOWN", "link_type": "ether", "address": "52:54:00:aa:09:09",
  "addr_info": [{"family": "inet", "local": "192.0.2.99", "prefixlen": 24, "scope": "global"}]}]' | python3 -I -B "$ROOT/walk/read-net.py" '[]' 2>&1 | sed -n 1p)
[ "$got" = "$(printf 'card\tenp9s0\t52:54:00:aa:09:09\tdown')" ] && ok "W2: a card whose state reads UNKNOWN is read down, as the survey reads it" || bad "W2: an UNKNOWN card: $got"

# ---------------------------------------------------------------- W3: the card and the driver
world w3f; echo "NVIDIA RTX A6000, 8.6" >"$S/w/w3f/gpus"; printf '8.9\n12.0\n' >"$S/w/w3f/root/etc/weaver-setup/card-capabilities"
rc=$(rc_of walk root w3f refused-card-not-listed "A card the list does not name: the walk reads the list, not a list of its own." </dev/null)
want "W3: the card is judged by the list the file holds" refused-card-not-listed 1 "$rc" 'cannot use the card NVIDIA RTX A6000' 'compute capability 8.9, 12.0\.'
world w3a; rm -rf "$S/w/w3a/root/sys/bus/pci/devices/"*
rc=$(rc_of walk root w3a refused-no-card "No NVIDIA card passed through." </dev/null)
want "W3: no card is refused" refused-no-card 1 "$rc" '^This machine has no NVIDIA card\.$' 'Pass the card through'
world w3b; rmdir "$S/w/w3b/root/sys/module/nvidia"; echo "SecureBoot enabled" >"$S/w/w3b/sb"
rc=$(rc_of walk root w3b refused-secure-boot "The driver not loaded, with Secure Boot on." </dev/null)
want "W3: the driver not loaded under Secure Boot is refused, naming it" refused-secure-boot 1 "$rc" 'not loaded, because Secure Boot is on' 'Turn Secure Boot off'
world w3c; rmdir "$S/w/w3c/root/sys/module/nvidia"
rc=$(rc_of walk root w3c refused-driver-not-loaded "The driver not loaded, Secure Boot off." </dev/null)
want "W3: the driver not loaded is refused" refused-driver-not-loaded 1 "$rc" '^The NVIDIA driver is not loaded\.$'
world w3d; rm -f "$S/w/w3d/gpus"
rc=$(rc_of walk root w3d refused-driver-silent "The driver loaded, but nvidia-smi does not answer." </dev/null)
want "W3: a driver that does not answer is refused" refused-driver-silent 1 "$rc" '^The NVIDIA driver does not answer\.$'
world w3e; echo "Tesla T4, 7.5" >"$S/w/w3e/gpus"; printf '# the engine is built for these\n8.6\n8.9\n12.0\n12.1\n' >"$S/w/w3e/root/etc/weaver-setup/card-capabilities"
rc=$(rc_of walk root w3e refused-card-kind "A card of a generation the engine is not built for." </dev/null)
want "W3: a card the engine is not built for is refused, by its name" refused-card-kind 1 "$rc" 'cannot use the card Tesla T4' '8.6, 8.9, 12.0, 12.1'

# ---------------------------------------------------------------- W4: the disks
# fstab_of WORLD: the world's fstab
fstab_of() { cat "$S/w/$1/root/etc/fstab" 2>/dev/null; }
world w4a; rm -rf "$S/w/w4a/disks/sdc"
rc=$(rc_of walk root w4a one-disk "Only one disk besides the system's own: state on it, the models in a folder on the system's disk." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: with one spare disk, one use goes in a folder, which is bind-mounted at its place" one-disk 1 "$rc" \
    '^This machine has one disk besides this system.s own, so one of the two goes in a folder\.' \
    '^The models go in a folder on this system.s own disk, /srv/weaver-models\. That disk is never erased\.$' \
    '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
fstab_of w4a | grep -qxF '/srv/weaver-models /mnt/weaver/models none bind,nofail 0 0' && fstab_of w4a | grep -qxF '# weaver-setup: the models folder' \
    && [ "$(stat -c %a "$S/w/w4a/root/srv/weaver-models")" = 755 ] \
    && ok "  and fstab binds the folder with bind,nofail under its mark, and the folder is made 0755" || bad "W4: the folder's fstab line: $(fstab_of w4a | tr '\n' '|')"
[ "$(calls w4a mkfs.ext4)" = 1 ] && ok "  and only the state disk is formatted" || bad "the folder's disk was formatted"
world w4b
rc=$(rc_of walk root w4b system-disk-back "The person picks the system's own disk for state, then goes back." < <(printf %s "$NETY"$'1\nback\n'))
want "W4: the system's own disk is offered as a folder, never erased" system-disk-back 1 "$rc" \
    '^State goes in a folder on this system.s own disk, /srv/weaver-state\. That disk is never erased\.$' '^Type folder to use it, or back to choose again:'
[ "$(calls w4b mkfs)" = 0 ] && [ "$(calls w4b wipefs)" = 0 ] && [ ! -e "$S/w/w4b/root/var/lib/weaver-setup/disk-state" ] \
    && ok "  and nothing is erased or recorded" || bad "the root disk was touched, or the folder recorded on back"
world wfp; rm -rf "$S/w/wfp/disks/sdb" "$S/w/wfp/disks/sdc"
rc=$(rc_of walk root wfp no-disk "No disk besides the system's own: both uses in folders on it." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n\n'))
want "W4: with no spare disk, both uses go in folders on the system's own disk" no-disk 1 "$rc" \
    '^This machine has no disk besides this system.s own, so both go in folders on it\.' \
    '^What state holds can fill this system.s own disk, which the machine runs from\.$' \
    '^The state folder /srv/weaver-state is mounted at /mnt/weaver/state\.$' '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
[ "$(calls wfp mkfs)" = 0 ] && [ "$(calls wfp wipefs)" = 0 ] && fstab_of wfp | grep -qxF '/srv/weaver-state /mnt/weaver/state none bind,nofail 0 0' \
    && ok "  and nothing is erased, and both binds are in fstab" || bad "W4: no-disk's fstab: $(fstab_of wfp | tr '\n' '|')"
[ "$(stat -c %a "$S/w/wfp/root/srv/weaver-state")" = 755 ] && ok "  and the state folder is 0755, as the models step leaves it alone" || bad "W4: the state folder's mode: $(stat -c %a "$S/w/wfp/root/srv/weaver-state")"
want "W4: state in a folder on the system's own disk is told once that it has no project quotas" no-disk 1 "$rc" \
    '^State here has no project quotas: setup gives them only to a state disk it formats\.$' \
    "^Only a limit on an agent's home folder needs them\\. Setup goes on\\.\$" "Type its address on the management network"
[ "$(grep -c '^State here has no project quotas' "$T/no-disk.txt")" = 1 ] && ok "  and says it once" || bad "W4: the count of the folder's line on project quotas"
rc=$(rc_of walk root wfp no-disk-again "The walk again, after both folders are mounted: the cards confirmed again." < <(printf %s "$NETY"))
want "W4: a walk resumed after the folders finds them set up" no-disk-again 1 "$rc" '^The disks were set up before\. State is at /mnt/weaver/state, the models at /mnt/weaver/models\.$'
block "  and says again, after that line, that state has no project quotas" no-disk-again '^The disks were set up before\.' \
    'State here has no project quotas: setup gives them only to a state disk it formats.' "Only a limit on an agent's home folder needs them. Setup goes on."
[ "$(calls wfp 'mount --bind')" = 2 ] && ok "  and binds nothing again" || bad "W4: the folders were bound again: $(calls wfp 'mount --bind')"
world wfq; rm -rf "$S/w/wfq/disks/sdb" "$S/w/wfq/disks/sdc"; echo $((5 * GIB)) >"$S/w/wfq/system-avail"
rc=$(rc_of walk root wfq state-folder-small "State in a folder on a system disk with 5 GiB free: warned, and passed." < <(printf %s "$NETY"$'1\ngo on\nfolder\n'))
want "W4: state in a folder under 10 GiB free is a warning the person may pass" state-folder-small 1 "$rc" \
    '^This system.s own disk has 5\.0 GiB free, under the 10 GiB setup suggests for state\.$' '^State goes in a folder\.$'
world w4c; disk w4c sdd 300 drive-scsi3 inuse=/data
rc=$(rc_of walk root w4c refused-in-use "The person picks a disk with a mounted partition." < <(printf %s "$NETY"$'4\n'))
want "W4: a disk with a mounted partition is refused" refused-in-use 1 "$rc" 'Part of that disk is in use, mounted at /data'
world w4m; disk w4m sdd 300 drive-scsi3 swap=1
rc=$(rc_of walk root w4m refused-in-use-swap "The person picks a disk holding active swap." < <(printf %s "$NETY"$'4\n'))
want "W4: a disk with active swap is in use, and said to be so" refused-in-use-swap 1 "$rc" '\(in use as swap\)' '^Part of that disk is in use as swap\.$'
lacks "  and no mount at [SWAP] is printed" refused-in-use-swap 'SWAP'
world w4n; disk w4n sdd 300 drive-scsi3 nested=/srv/data
rc=$(rc_of walk root w4n refused-in-use-nested "The person picks a disk whose volume, inside a group inside a partition, is mounted." < <(printf %s "$NETY"$'4\n'))
want "W4: a disk mounted two levels down is in use" refused-in-use-nested 1 "$rc" '^Part of that disk is in use, mounted at /srv/data\.$'
world w4d
rc=$(rc_of walk root w4d same-disk "The person picks the state disk again for the models: a folder on it." < <(printf %s "$NETY"$'2\nsdb\n2\nfolder\n\n\n'))
want "W4: the state disk picked for the models holds them in a folder on it" same-disk 1 "$rc" \
    '^The models go in a folder on the state disk, \.weaver-models at its place\. The state disk is not erased\.$' \
    '^The models folder /mnt/weaver/state/\.weaver-models is mounted at /mnt/weaver/models\.$'
[ "$(calls w4d mkfs.ext4)" = 1 ] && fstab_of w4d | grep -qxF '/mnt/weaver/state/.weaver-models /mnt/weaver/models none bind,nofail 0 0' \
    && ok "  and it is not formatted twice, and fstab binds the folder" || bad "W4: same-disk: $(fstab_of w4d | tr '\n' '|')"
n1=$(fstab_of w4d | grep -n '^UUID=.* /mnt/weaver/state ' | cut -d: -f1); n2=$(fstab_of w4d | grep -n ' /mnt/weaver/models none bind' | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ "$n1" -lt "$n2" ] && ok "  and the state disk's line comes first" || bad "W4: the order in fstab: $n1 $n2"
world w4e; disk w4e sdb 8 drive-scsi1
rc=$(rc_of walk root w4e state-small "The person picks an 8 GiB disk for state, is warned, and goes back." < <(printf %s "$NETY"$'2\nback\n'))
want "W4: a state disk below 10 GiB is a warning, and back chooses again" state-small 1 "$rc" \
    '^This disk holds 8\.0 GiB, under the 10 GiB setup suggests for state\.$' '^Type go on to use it, or back to choose again:'
[ "$(calls w4e mkfs)" = 0 ] && ok "  and nothing is formatted" || bad "a small disk was formatted on back"
[ "$(grep -o 'Which disk is the state disk' "$T/state-small.txt" | wc -l)" = 2 ] && ok "  and back shows the disks again" || bad "W4: back after the warning does not choose again"
# the folder's place, mounted with something else: not taken for the folder bound there
world wft; rm -rf "$S/w/wft/disks/sdb" "$S/w/wft/disks/sdc"
rc=$(rc_of walk root wft moved-first "Both uses in folders, then the models place's bind is lost and another mount stands there." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n\n'))
rm -f -- "$S/w/wft/root/mnt/weaver/models"; mkdir -p "$S/w/wft/root/mnt/weaver/models"
rc=$(rc_of walk root wft moved-again "The walk again, with another mount at the models place." < <(printf %s "$NETY"$'\n'))
want "W4: a place where the folder is not bound is not taken as set up" moved-again 1 "$rc" \
    '^Setup was started on this machine before\. It goes on where it stopped\.$' '^The models folder will be mounted at /mnt/weaver/models\.$'
# the models' bind gone, as an unmount leaves it: the folder, handed over before, is bound again
world wfb; rm -rf "$S/w/wfb/disks/sdb" "$S/w/wfb/disks/sdc"
rc=$(rc_of walk root wfb unbound-first "Both uses in folders, then the models place is unmounted." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n\n'))
rm -f -- "$S/w/wfb/root/mnt/weaver/models"; mkdir -p "$S/w/wfb/root/mnt/weaver/models"
grep -v "^$S/w/wfb/root/mnt/weaver/models	" "$S/w/wfb/mounts" >"$S/w/wfb/mounts.new"; mv "$S/w/wfb/mounts.new" "$S/w/wfb/mounts"
grep -qx "$S/w/wfb/root/srv/weaver-models weaver-admincon" "$S/w/wfb/owners" && ok "W4: the models folder is handed over with its place" || bad "W4: the models folder's owner: $(grep srv "$S/w/wfb/owners" | tr '\n' '|')"
rc=$(rc_of walk root wfb unbound-again "The walk again, with nothing mounted at the models place." < <(printf %s "$NETY"$'\n'))
want "W4: the models folder, handed over before, is bound again" unbound-again 1 "$rc" '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
# the other use's folder typed as a place
world wfv; rm -rf "$S/w/wfv/disks/sdb" "$S/w/wfv/disks/sdc"
rc=$(rc_of walk root wfv other-folder-as-place "Both uses in folders on the system's disk, and the models folder typed as state's place." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n/srv/weaver-models\n\n\n'))
want "W4: a place is never the other use's folder, nor inside it" other-folder-as-place 1 "$rc" \
    '^That place cannot hold the folder: it is the models folder, or inside it\.' '^The state folder /srv/weaver-state is mounted at /mnt/weaver/state\.$'
# a models folder recorded on a state disk that is no longer the state disk
world wfw; u=$(cat "$S/w/wfw/disks/sdc/uuid"); mkdir -p "$S/w/wfw/root/var/lib/weaver-setup"
printf 'name=sdc\nuuid=%s\nsize=%s\n' "$u" "$(cat "$S/w/wfw/disks/sdc/size")" >"$S/w/wfw/root/var/lib/weaver-setup/disk-state"
printf 'shape=folder\non=state\nhost=0000ffff-0000-4000-8000-00000000dead\n' >"$S/w/wfw/root/var/lib/weaver-setup/disk-models"
rc=$(rc_of walk root wfw folder-host-gone "The models' folder names a state disk that is no longer the state disk." < <(printf %s "$NETY"))
want "W4: a folder on a disk that is no longer the state disk is chosen again" folder-host-gone 1 "$rc" \
    '^The state disk was chosen before: sdc\.$' 'Which disk is the models disk'
# the state disk, mounted at its place on a resumed walk, picked for the models
world wfu; echo /mnt/weaver/state >"$S/w/wfu/disks/sdc/inuse"; u=$(cat "$S/w/wfu/disks/sdc/uuid"); mkdir -p "$S/w/wfu/root/var/lib/weaver-setup"
printf 'name=sdc\nuuid=%s\nsize=%s\n' "$u" $((500 * GIB)) >"$S/w/wfu/root/var/lib/weaver-setup/disk-state"
rc=$(rc_of walk root wfu state-disk-in-use "A resumed walk: the state disk mounted at its place, and picked for the models." < <(printf %s "$NETY"$'3\n'))
want "W4: the state disk, mounted at its place, still takes the models in a folder" state-disk-in-use 1 "$rc" \
    '^The models go in a folder on the state disk, \.weaver-models at its place\.'
lacks "  and is not refused as in use" state-disk-in-use 'Part of that disk is'
want "  and the disks for the default are said, the state disk counted as the state's" state-disk-in-use 1 "$rc" \
    '^Setup.s default is a disk for each, and this machine has the disks for it\.$'
# a use's disk told by its UUID alone: a disk that took the other use's recorded device
# name after a reboot is another disk, laid as any
world wfn; echo /mnt/weaver/state >"$S/w/wfn/disks/sdc/inuse"; u=$(cat "$S/w/wfn/disks/sdc/uuid"); mkdir -p "$S/w/wfn/root/var/lib/weaver-setup"
printf 'name=sdb\nuuid=%s\nsize=%s\n' "$u" $((500 * GIB)) >"$S/w/wfn/root/var/lib/weaver-setup/disk-state"
rc=$(rc_of walk root wfn state-name-taken "A resumed walk: the state disk is now sdc, and sdb, another disk, is picked for the models." < <(printf %s "$NETY"$'2\n'))
want "W4: a disk that took the state disk's recorded name is laid as any" state-name-taken 1 "$rc" '^Disk sdb: '
lacks "  and is not offered as the state disk's folder" state-name-taken 'on the state disk, \.weaver-models'
want "  and the state disk is named as it stands now" state-name-taken 1 "$rc" '^The state disk was chosen before: sdc\.$'
world wfm; echo /mnt/weaver/models >"$S/w/wfm/disks/sdc/inuse"; u=$(cat "$S/w/wfm/disks/sdc/uuid"); mkdir -p "$S/w/wfm/root/var/lib/weaver-setup"
printf 'name=sdb\nuuid=%s\nsize=%s\n' "$u" $((300 * GIB)) >"$S/w/wfm/root/var/lib/weaver-setup/disk-models"
rc=$(rc_of walk root wfm models-name-taken "A walk again: the models disk is now sdc, and sdb, another disk, is picked for the state." < <(printf %s "$NETY"$'2\n'))
want "W4: a disk that took the models disk's recorded name is laid as any" models-name-taken 1 "$rc" '^Disk sdb: '
lacks "  and is not refused as the models disk" models-name-taken 'already the models disk'
# the disks for the default: a disk in use for something else holds no use
world wfi; echo /data >"$S/w/wfi/disks/sdb/inuse"
rc=$(rc_of walk root wfi spare-in-use "One spare disk is in use for something else." < <(printf %s "$NETY"))
want "W4: a disk in use for something else is not counted for the default" spare-in-use 1 "$rc" \
    '^This machine has one disk besides this system.s own, so one of the two goes in a folder\.'
# a free space that cannot be read is said, and asked about as a small one
world wfd; rm -rf "$S/w/wfd/disks/sdb" "$S/w/wfd/disks/sdc"; echo unknown >"$S/w/wfd/system-avail"
rc=$(rc_of walk root wfd state-folder-unread "State in a folder on a system disk whose free space cannot be read: said, and passed." < <(printf %s "$NETY"$'1\ngo on\nfolder\n'))
want "W4: a system disk's free space that cannot be read is said and asked about" state-folder-unread 1 "$rc" \
    '^Setup cannot read how much this system.s own disk has free\. It may be under the 10 GiB setup suggests for state\.$' '^State goes in a folder\.$'
# a folder's path that is a link, a part of it that is a link, open, or of a mode unread
world wfx; rm -rf "$S/w/wfx/disks/sdc"; mkdir -p "$S/w/wfx/root/srv" "$S/w/wfx/elsewhere"; ln -s "$S/w/wfx/elsewhere" "$S/w/wfx/root/srv/weaver-models"
rc=$(rc_of walk root wfx folder-is-link "The models folder's path stands as a link." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: a folder's path that is a link is refused" folder-is-link 1 "$rc" '^Setup cannot use the folder /srv/weaver-models: /srv/weaver-models is a link\.$'
[ "$(calls wfx 'mount --bind')" = 0 ] && ok "  and nothing is bound" || bad "W4: a link was bound"
world wfy; rm -rf "$S/w/wfy/disks/sdc"; mkdir -p "$S/w/wfy/elsewhere"; rm -rf "$S/w/wfy/root/srv"; ln -s "$S/w/wfy/elsewhere" "$S/w/wfy/root/srv"
rc=$(rc_of walk root wfy folder-parent-link "The models folder's parent, /srv, stands as a link." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: a folder whose parent is a link is refused" folder-parent-link 1 "$rc" '^Setup cannot use the folder /srv/weaver-models: /srv is a link\.$'
[ ! -e "$S/w/wfy/elsewhere/weaver-models" ] && ok "  and nothing is made through the link" || bad "W4: a folder was made through a link"
world wfz; rm -rf "$S/w/wfz/disks/sdc"; mkdir -p "$S/w/wfz/root/srv"; chmod 1777 "$S/w/wfz/root/srv"
rc=$(rc_of walk root wfz folder-parent-open "The models folder's parent, /srv, is writable by every account." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: a folder under a part any account may write in is refused" folder-parent-open 1 "$rc" '^Setup cannot use the folder /srv/weaver-models: accounts other than root can write in /srv\.$'
[ ! -e "$S/w/wfz/root/srv/weaver-models" ] && ok "  and the folder is not made" || bad "W4: a folder was made under an open part"
chmod 0755 "$S/w/wfz/root/srv"
world wfk; rm -rf "$S/w/wfk/disks/sdc"; mkdir -p "$S/w/wfk/root/srv"; echo "$S/w/wfk/root/srv" >"$S/w/wfk/modeless"
rc=$(rc_of walk root wfk folder-mode-unread "The mode of the models folder's parent, /srv, cannot be read." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: a part whose mode cannot be read is refused" folder-mode-unread 1 "$rc" '^Setup cannot use the folder /srv/weaver-models: the mode of /srv cannot be read\.$'
# under umask 0000, every part the walk makes, and its record, are open to no account
world wfo; rm -rf "$S/w/wfo/disks/sdb" "$S/w/wfo/disks/sdc" "$S/w/wfo/root/srv" "$S/w/wfo/root/mnt"
rc=$(umask 0000; rc_of walk root wfo umask-open "Both uses in folders on the system's disk, the walk started under umask 0000." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n\n'))
want "W4: under a permissive umask the walk still sets both folders up" umask-open 1 "$rc" '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
m=$(stat -c %a "$S/w/wfo/root/srv" "$S/w/wfo/root/mnt" "$S/w/wfo/root/mnt/weaver" 2>&1 | tr '\n' ' ')
[ "$m" = "755 755 755 " ] && ok "  and every part it made is 0755" || bad "W4: the parts the walk made under umask 0000: $m"
m=$(stat -c %a "$S/w/wfo/root/var/lib/weaver-setup" "$S/w/wfo/root/var/lib/weaver-setup/disk-models" 2>&1 | tr '\n' ' ')
[ "$m" = "755 644 " ] && ok "  and its record is open to no account's writing" || bad "W4: the walk's record under umask 0000: $m"
# a state folder an account owns, the management link's account among them, is refused
world wfj; rm -rf "$S/w/wfj/disks/sdb" "$S/w/wfj/disks/sdc"; mkdir -p "$S/w/wfj/root/srv/weaver-state"
printf '%s weaver-admincon\n' "$S/w/wfj/root/srv/weaver-state" >>"$S/w/wfj/owners"
rc=$(rc_of walk root wfj folder-not-roots "The state folder stands, the management link's account's." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n'))
want "W4: a state folder an account owns is refused" folder-not-roots 1 "$rc" '^Setup cannot use the folder /srv/weaver-state: /srv/weaver-state belongs to an account, not to root\.$'
[ "$(calls wfj 'mount --bind')" = 0 ] && ok "  and nothing is bound" || bad "W4: an account's state folder was bound"
world wfg; rm -rf "$S/w/wfg/disks/sdc"; mkdir -p "$S/w/wfg/root/srv/weaver-models"; chmod 1777 "$S/w/wfg/root/srv/weaver-models"
rc=$(rc_of walk root wfg folder-open "The models folder stands, open to every account's writing." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W4: a folder open to every account's writing is refused" folder-open 1 "$rc" '^Setup cannot use the folder /srv/weaver-models: accounts other than root can write in /srv/weaver-models\.$'
chmod 0755 "$S/w/wfg/root/srv/weaver-models"
# under umask 0077, every part the walk makes is still 0755, so the agent can pass them
world wfc; rm -rf "$S/w/wfc/disks/sdb" "$S/w/wfc/disks/sdc" "$S/w/wfc/root/srv" "$S/w/wfc/root/mnt"
rc=$(umask 0077; rc_of walk root wfc umask-closed "Both uses in folders on the system's disk, the walk started under umask 0077." < <(printf %s "$NETY"$'1\nfolder\n1\nfolder\n\n\n'))
want "W4: under a closed umask the walk still sets both folders up" umask-closed 1 "$rc" '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
m=$(stat -c %a "$S/w/wfc/root/srv" "$S/w/wfc/root/mnt" "$S/w/wfc/root/mnt/weaver" 2>&1 | tr '\n' ' ')
[ "$m" = "755 755 755 " ] && ok "  and every part it made is 0755" || bad "W4: the parts the walk made under umask 0077: $m"
# the folder typed as its own place
world wfs; rm -rf "$S/w/wfs/disks/sdc"
rc=$(rc_of walk root wfs folder-as-place "The models in a folder on the system's disk, and the folder typed as their place." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n/srv/weaver-models\n\n'))
want "W4: a folder's place is never the folder, nor inside it" folder-as-place 1 "$rc" \
    '^That place cannot hold the folder: it is the models folder, or inside it\.' '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
world wfr; disk wfr sdb 8 drive-scsi1
rc=$(rc_of walk root wfr state-small-passed "The person picks an 8 GiB disk for state, and goes on." < <(printf %s "$NETY"$'2\ngo on\nsdb\n'))
want "W4: a state disk below 10 GiB is used when the person goes on" state-small-passed 1 "$rc" '^The state disk is formatted\.$'
world w4f
rc=$(rc_of walk root w4f refused-wrong-name "The person types another name where the disk's name is asked." < <(printf %s "$NETY"$'3\nerase\nsdb\n'))
want "W4: erasing needs the typed name" refused-wrong-name 1 "$rc" "^That is not this disk's name, so nothing was changed\.$"
[ "$(calls w4f mkfs)" = 0 ] && [ "$(calls w4f wipefs)" = 0 ] && ok "  and nothing is erased" || bad "a disk was erased without its name"
world w4g
rc=$(rc_of walk root w4g refused-keep-no-folder "The person keeps a filled disk as the state disk; it holds no agent's folder." < <(printf %s "$NETY"$'3\nkeep\n'))
want "W4: a kept state disk without an agent's folder is refused" refused-keep-no-folder 1 "$rc" 'holds no agent.s folder, so it cannot be kept'
[ ! -L "$S/w/w4g/root/var/lib/weaver-setup/look" ] && ok "  and its look is unmounted" || bad "the look was left mounted"
world w4h; mkdir -p "$S/w/w4h/disks/sdc/content/first/weaver-first"
rc=$(rc_of walk root w4h kept-state-disk "The person keeps a state disk that holds an agent's folder, then formats the models disk; no answer at the pairing." < <(printf %s "$NETY"$'3\nkeep\n2\nsdb\n\n\n'))
want "W4: a kept state disk with an agent's folder is kept, not formatted" kept-state-disk 1 "$rc" 'The state disk is kept as it is' \
    '^The state disk is mounted at /mnt/weaver/state\.$' "Type its address on the management network"
! grep -q '^mkfs.ext4 .* /dev/sdc$' "$S/w/w4h/calls" && [ "$(calls w4h mkfs.ext4)" = 1 ] && ok "  and not formatted" || bad "a kept disk was formatted"
# A kept disk is never altered: its line and its mount are as before, with no project
# quotas, whatever the disk holds, and the walk says once what the machine lacks.
want "W4: a kept state disk is told once that it has no project quotas, and the walk goes on" kept-state-disk 1 "$rc" \
    '^State here has no project quotas: setup gives them only to a state disk it formats\.$' \
    "^Only a limit on an agent's home folder needs them\\. Setup goes on\\.\$"
[ "$(grep -c '^State here has no project quotas' "$T/kept-state-disk.txt")" = 1 ] && ok "  and says it once" || bad "W4: the count of the line on project quotas: $(grep -c '^State here has no project quotas' "$T/kept-state-disk.txt")"
grep -qx 'UUID=2222cccc-0000-4000-8000-000000000002 /mnt/weaver/state auto defaults,nofail 0 2' "$S/w/w4h/root/etc/fstab" \
    && grep -qx "mount -- UUID=2222cccc-0000-4000-8000-000000000002 $S/w/w4h/root/mnt/weaver/state" "$S/w/w4h/calls" \
    && ! grep -q '^quota=' "$S/w/w4h/root/var/lib/weaver-setup/disk-state" \
    && ok "  and the kept disk's line and mount hold no prjquota" || bad "W4: a kept state disk's line or mount: $(grep 'weaver/state' "$S/w/w4h/root/etc/fstab")"
# A walk that ended between the state disk's format and that disk's record: the format's
# own record holds the use and its quotas, so the disk, kept by the next run, is mounted
# with the quotas it was formatted with.
cut_format() { # cut_format WORLD WALK: the state disk formatted, its record not written
    world "$1"; mkdir -p "$S/w/$1/root/var/lib/weaver-setup/disk-state.new"
    rc=$(rc_of "$2" root "$1" state-cut-after-format "Cut short: the state disk is formatted, and its record cannot be written." < <(printf %s "$NETY"$'2\nsdb\n'))
    rmdir "$S/w/$1/root/var/lib/weaver-setup/disk-state.new"
}
w4_quota() { grep -c '^quota=project$' "$S/w/$1/root/var/lib/weaver-setup/disk-$2"; }
cut_format w4ca walk
u=$(cat "$S/w/w4ca/disks/sdb/uuid")
want "W4: a walk that ends after the state disk's format, before its record, stops" state-cut-after-format 1 "$rc" '^Setup cannot write its record on this machine\.$'
[ "$(cat "$S/w/w4ca/root/var/lib/weaver-setup/formatted")" = "$u=state quota=project" ] && [ ! -e "$S/w/w4ca/root/var/lib/weaver-setup/disk-state" ] \
    && ok "  and the format's record holds the disk's use and its quotas" || bad "W4: the format's record: $(cat "$S/w/w4ca/root/var/lib/weaver-setup/formatted" 2>&1)"
rc=$(rc_of walk_more root w4ca state-cut-after-format "The walk again: the person keeps the state disk that walk formatted." < <(printf %s "$NETY"$'2\nkeep\n3\nerase\nsdc\n\n\n'))
last want "W4: a state disk the walk formatted and is kept after a cut is kept with its quotas" state-cut-after-format 1 "$rc" \
    '^The state disk is kept as it is\.$' "Type its address on the management network"
last lacks "  and the walk does not say that state has no project quotas" state-cut-after-format 'has no project quotas'
[ "$(w4_quota w4ca state)" = 1 ] && fstab_of w4ca | grep -qxF "UUID=$u /mnt/weaver/state auto defaults,nofail,prjquota 0 2" \
    && grep -qx "mount -o prjquota -- UUID=$u $S/w/w4ca/root/mnt/weaver/state" "$S/w/w4ca/calls" \
    && ok "  and its record, its line and its mount hold them" || bad "W4: the quotas after a cut: $(fstab_of w4ca | tr '\n' '|')"
# The record of a format an earlier setup wrote names the use alone: nothing is taken from it.
cut_format w4cb walk_more; sed -i 's/ quota=project$//' "$S/w/w4cb/root/var/lib/weaver-setup/formatted"
rc=$(rc_of walk_more root w4cb state-cut-after-format "The walk again: the state disk's format was recorded by an earlier setup, with no word of quotas." < <(printf %s "$NETY"$'2\nkeep\n3\nerase\nsdc\n\n\n'))
last want "W4: a state disk whose format's record names no quotas is kept without them" state-cut-after-format 1 "$rc" \
    '^State here has no project quotas: setup gives them only to a state disk it formats\.$' "Type its address on the management network"
[ "$(w4_quota w4cb state)" = 0 ] && ! fstab_of w4cb | grep -q prjquota && ok "  and its record and its line hold none" || bad "W4: quotas taken from an earlier setup's record"
# Kept for the other use, the disk's record holds no quotas: they are the state disk's alone.
cut_format w4cc walk_more
rc=$(rc_of walk_more root w4cc state-cut-after-format "The walk again: the disk formatted for state is kept for the models." < <(printf %s "$NETY"$'3\nerase\nsdc\n2\nkeep\n\n\n'))
last want "W4: a disk formatted for state is kept for the models" state-cut-after-format 1 "$rc" '^The models disk is kept as it is\.$' "Type its address on the management network"
[ "$(w4_quota w4cc models)" = 0 ] && [ "$(w4_quota w4cc state)" = 1 ] && ok "  and its record holds no quotas" || bad "W4: a disk kept for the models was recorded with quotas"
world w4o; echo $((320 * GIB)) >"$S/w/w4o/disks/sdc/avail"
rc=$(rc_of walk root w4o kept-models-disk "The person keeps a filled ext4 disk as the models disk; its free space is shown." < <(printf %s "$NETY"$'2\nsdb\n3\nkeep\n\n\n'))
want "W4: a kept models disk shows its free space beside its size" kept-models-disk 1 "$rc" "Type its address on the management network" 'The models disk is kept as it is' '^It holds 500 GiB, with 320 GiB free\.$'
[ "$(calls w4o mkfs.ext4)" = 1 ] && [ ! -L "$S/w/w4o/root/var/lib/weaver-setup/look" ] && ok "  and it is not formatted, and its look is unmounted" || bad "the kept models disk was formatted or left mounted"
# A kept disk is mounted by its filesystem's UUID, so one whose UUID another disk shares,
# a copy of it attached beside it, is not kept.
world w4v; disk w4v sdd 500 drive-scsi3 fstype=ext4 label=old uuid=2222cccc-0000-4000-8000-000000000002
rc=$(rc_of walk root w4v refused-keep-twin "The person keeps a disk whose filesystem's UUID a copy of it beside it shares." < <(printf %s "$NETY"$'2\nsdb\n3\nkeep\n'))
want "W4: a kept disk whose UUID another disk shares is refused, naming both" refused-keep-twin 1 "$rc" \
    '^sdc and sdd hold filesystems with the same UUID, so setup cannot tell them apart\.$' '^Detach the other in the hypervisor, erase sdc, or type stop\.$'
[ ! -e "$S/w/w4v/root/var/lib/weaver-setup/disk-models" ] && ok "  and no models disk is recorded" || bad "a disk with a twin was recorded"
# The same where the twin is a partition of another disk, or a loop device.
world w4p; echo 2222cccc-0000-4000-8000-000000000002 >"$S/w/w4p/disks/sda/part-uuid"
rc=$(rc_of walk root w4p refused-keep-twin-part "The person keeps a disk whose filesystem's UUID a partition of the system disk shares." < <(printf %s "$NETY"$'2\nsdb\n3\nkeep\n'))
want "W4: a kept disk whose UUID a partition elsewhere shares is refused, naming it" refused-keep-twin-part 1 "$rc" \
    '^sdc and sda9 hold filesystems with the same UUID, so setup cannot tell them apart\.$'
world w4l; echo 2222cccc-0000-4000-8000-000000000002 >"$S/w/w4l/disks/sda/loop-uuid"
rc=$(rc_of walk root w4l refused-keep-twin-loop "The person keeps a disk whose filesystem's UUID a loop device shares." < <(printf %s "$NETY"$'2\nsdb\n3\nkeep\n'))
want "W4: a kept disk whose UUID a loop device shares is refused, naming it" refused-keep-twin-loop 1 "$rc" \
    '^sdc and loop0 hold filesystems with the same UUID, so setup cannot tell them apart\.$'
[ ! -e "$S/w/w4p/root/var/lib/weaver-setup/disk-models" ] && [ ! -e "$S/w/w4l/root/var/lib/weaver-setup/disk-models" ] \
    && ok "  and no models disk is recorded" || bad "a disk with a partition or loop twin was recorded"
world w4i; disk w4i sdc 500 drive-scsi2 fstype=vfat label=STICK uuid=AAAA-BBBB
rc=$(rc_of walk root w4i refused-keep-vfat "The person keeps a disk holding vfat." < <(printf %s "$NETY"$'2\nsdb\n3\nkeep\n'))
want "W4: a kept disk must hold ext4 or XFS" refused-keep-vfat 1 "$rc" 'Only a disk that holds ext4 or XFS can be kept'
world w4j; touch "$S/w/w4j/mkfs-fails"
rc=$(rc_of walk root w4j refused-format-fails "Formatting fails." < <(printf %s "$NETY"$'2\nsdb\n'))
want "W4: a format that fails is refused" refused-format-fails 1 "$rc" 'could not be formatted'
world w4k; disk w4k sdd 300 drive-scsi3 parts=ntfs,ntfs
rc=$(rc_of walk root w4k shown-partitions "A disk with partitions is shown with them before any erase; then no answer." < <(printf %s "$NETY"$'4\n'))
want "W4: a disk holding partitions is shown first, and erasing is asked" shown-partitions 1 "$rc" 'holds partitions: ntfs, ntfs' 'Type erase to erase it'
world w4l
rc=$(rc_of walk root w4l refused-bad-number "The person types a number no disk has." < <(printf %s "$NETY"$'9\n'))
want "W4: a number no disk has is refused" refused-bad-number 1 "$rc" '^There is no disk with that number\.$'
world w4p; mkdir -p "$S/w/w4p/disks/sdc/content/first/weaver-first"
rc=$(rc_of walk root w4p erase-agent-state "The person erases, as the state disk, a disk that holds an agent's folder, then types another name." < <(printf %s "$NETY"$'3\nerase\nsdb\n'))
want "W4: erasing a disk that holds an agent's folder says whose, for the state disk" erase-agent-state 1 "$rc" \
    '^This disk holds the folder of the agent first\.$' '^Erasing removes everything that agent keeps on it\.$' "^That is not this disk's name, so nothing was changed\.$"
w=$(grep -n '^This disk holds the folder of the agent first' "$T/erase-agent-state.txt" | cut -d: -f1); a=$(grep -n "type the disk's name, sdc:" "$T/erase-agent-state.txt" | cut -d: -f1)
[ -n "$w" ] && [ -n "$a" ] && [ "$w" -lt "$a" ] && ok "  and the typed name is still asked, after it" || bad "the warning does not come before the typed name"
[ "$(calls w4p mkfs)" = 0 ] && [ "$(calls w4p wipefs)" = 0 ] && [ ! -L "$S/w/w4p/root/var/lib/weaver-setup/look" ] && ok "  and nothing is erased, and its look is unmounted" || bad "the disk was erased, or its look left mounted"
world w4q; for a in alpha beta gamma delta 'bad name;x'; do mkdir -p "$S/w/w4q/disks/sdc/content/$a/weaver-$a"; done
mkdir -p "$S/w/w4q/disks/sdc/content/lone"
rc=$(rc_of walk root w4q erase-agents-models "The person erases, as the models disk, a disk with five agents' folders, one name outside the grammar; then no answer." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\n'))
want "W4: erasing a disk with several agents' folders names three and counts the rest, for the models disk" erase-agents-models 1 "$rc" \
    '^This disk holds the folders of these agents: alpha, beta, delta, and 2 more\.$' '^Erasing removes everything those agents keep on it\.$' "type the disk's name, sdc:"
lacks "  and a name outside the grammar is not shown" erase-agents-models 'bad name'
# A disk swapped under the same name between the choice and the erase is not erased: the
# disks are read again just before it.
world w4t; echo "2 sdb drive-scsi9" >"$S/w/w4t/serial-at"
rc=$(rc_of walk root w4t refused-disk-swapped "The disk chosen is swapped for another of the same name before its name is typed." < <(printf %s "$NETY"$'2\nsdb\n'))
want "W4: a disk not as it was shown is not erased, and is chosen again" refused-disk-swapped 1 "$rc" \
    '^The disk sdb is not as it was shown, so nothing was changed\.$' '^Choose the disk again, or type stop\.$' 'serial drive-scsi9'
[ "$(calls w4t mkfs)" = 0 ] && [ "$(calls w4t wipefs)" = 0 ] && ok "  and nothing is erased" || bad "a swapped disk was erased"
# A partition made on the chosen disk between the choice and the erase: its name, size,
# serial and filesystem are as shown, its contents are not, so it is not erased.
world w4u; echo "2 sdb ext4" >"$S/w/w4u/parts-at"
rc=$(rc_of walk root w4u refused-disk-parted "A partition is made on the disk chosen before its name is typed." < <(printf %s "$NETY"$'2\nsdb\n'))
want "W4: a disk whose partitions changed since it was shown is not erased" refused-disk-parted 1 "$rc" \
    '^The disk sdb is not as it was shown, so nothing was changed\.$' '^Choose the disk again, or type stop\.$' 'holds partitions: ext4'
[ "$(calls w4u mkfs)" = 0 ] && [ "$(calls w4u wipefs)" = 0 ] && ok "  and nothing is erased" || bad "a disk whose partitions changed was erased"
# Every refusal of a disk offers stop, so an operator who meets only these is told the way out.
for c in refused-bad-number refused-keep-vfat refused-keep-twin refused-keep-no-folder refused-wrong-name refused-disk-swapped refused-disk-parted; do
    a=$(grep -A1 -E "^(There is no disk with that number|Only a disk that holds ext4|sdc and sdd hold|This disk holds no agent|That is not this disk|The disk [a-z0-9]+ is not as it was shown)" "$T/$c.txt" | sed -n 2p)
    case $a in *", or type stop.") ok "W4: $c offers stop: $a" ;; *) bad "W4: $c does not offer stop: ${a:-no hint}" ;; esac
done
# The look into a disk replays no journal: ext4 and XFS are mounted read-only with norecovery.
grep -q '^mount -o ro,norecovery -- ' "$S/w/w4p/calls" && ! grep -q '^mount -o ro -- ' "$S/w/w4p/calls" \
    && ok "W4: a disk is looked into read-only, with no journal replayed" || bad "W4: the look's mount: $(grep '^mount -o' "$S/w/w4p/calls")"
# The number is read as decimal: 08 is the eighth disk and 010 the tenth.
world w4r; for n in d e f g h i j; do disk w4r "sd$n" 50 "drive-scsi-$n"; done
rc=$(rc_of walk root w4r chosen-decimal "Ten disks: the person types 08, then another name, then 010." < <(printf %s "$NETY"$'08\nno\n010\n'))
want "W4: a number with a leading zero is read as decimal" chosen-decimal 1 "$rc" "type the disk's name, sdh:" "type the disk's name, sdj:"
# The disk of the other use is refused whichever use is chosen second.
world w4s; mkdir -p "$S/w/w4s/root/var/lib/weaver-setup"
printf 'name=sdc\nuuid=2222cccc-0000-4000-8000-000000000002\nsize=%s\n' $((500 * GIB)) >"$S/w/w4s/root/var/lib/weaver-setup/disk-models"
rc=$(rc_of walk root w4s refused-models-disk-for-state "The models disk was chosen before; the person picks it for the state." < <(printf %s "$NETY"$'3\n'))
want "W4: the models disk is refused as the state disk" refused-models-disk-for-state 1 "$rc" '^That disk is already the models disk\.$' '^Choose a different disk for the state, or type stop\.$'
# A machine where no disk is left that fits: the state disk taken, the other disk in use.
# Each refusal offers stop, and stop ends the walk with how to go on.
world w4w; disk w4w sdc 500 drive-scsi2 inuse=/data
rc=$(rc_of walk root w4w stopped-no-disk-fits "The state disk is chosen; the only other disk is in use, so the person types stop." < <(printf %s "$NETY"$'2\nsdb\n3\nstop\n'))
want "W4: stop at the disk question ends the walk where no disk fits" stopped-no-disk-fits 1 "$rc" \
    '^Part of that disk is in use, mounted at /data\.$' '^Choose another disk, or type stop\.$' '^Setup stopped at the models disk\.$' \
    '^Attach a disk that fits in the hypervisor, then type weaver-setup to go on from here\.$'
lacks "  and stop is not read as no answer" stopped-no-disk-fits 'stopped without an answer'

# ---------------------------------------------------------------- W5: the places
lay=$NETY$'2\nsdb\n3\nerase\nsdc\n'
world w5a
rc=$(rc_of walk root w5a refused-place-relative "The person types a place that does not start with /." < <(printf %s "${lay}weaver/state"$'\n'))
want "W5: a place not starting with / is refused" refused-place-relative 1 "$rc" 'cannot hold the disk: it does not start with /'
world w5b; mkdir -p "$S/w/w5b/root/srv/real"; ln -s real "$S/w/w5b/root/srv/models"
rc=$(rc_of walk root w5b refused-place-link "The person types a place through a link, then takes the default." < <(printf %s "${lay}"$'\n/srv/models\n\n'))
want "W5: a place through a link is refused, and the place is asked again" refused-place-link 1 "$rc" "Type its address on the management network" 'cannot hold the disk: /srv/models is a link'
world w5c; mkdir -p "$S/w/w5c/root/mnt/weaver/state"; touch "$S/w/w5c/root/mnt/weaver/state/x"
rc=$(rc_of walk root w5c refused-place-not-empty "The default place already holds a file." < <(printf %s "${lay}"$'\n'))
want "W5: a place that is not empty is refused" refused-place-not-empty 1 "$rc" 'cannot hold the disk: it is not empty'
world w5d
rc=$(rc_of walk root w5d refused-place-nested "The models place typed inside the state disk's place, then the default taken." < <(printf %s "${lay}"$'\n/mnt/weaver/state/models\n\n'))
want "W5: the models place inside the state place is refused, and asked again" refused-place-nested 1 "$rc" "Type its address on the management network" "it is the state disk's place, or inside it"
# A place create-agent.sh would refuse for the models is asked again at the question. The
# judgment is the deploy copy's own, on the state disk's place as the agents' folder.
world w5u
rc=$(rc_of walk root w5u models-place "The person types places create-agent.sh does not take for the models, then takes the default." < <(printf %s "${lay}/srv/weaver-state"$'\n/root/models\n/var/lib/weaver/models\n/mnt/weaver\n\n'))
want "W5: a place create-agent.sh does not take for the models is refused at the question, and asked again" models-place 1 "$rc" \
    '^That place cannot hold the disk: create-agent\.sh does not take it\. It says: the models root /root/models is, lies inside or holds /root, which check-model would read as root\.$' \
    'the models root /var/lib/weaver/models is, lies inside or holds /var/lib/weaver,' 'the models root /mnt/weaver is, lies inside or holds /mnt/weaver/state,' \
    '^The models disk is mounted at /mnt/weaver/models\.$' "Type its address on the management network"
[ ! -e "$S/w/w5u/root/root/models" ] && [ ! -e "$S/w/w5u/root/var/lib/weaver/models" ] && [ "$(fstab_of w5u | grep -c '^UUID=.* auto ')" = 2 ] \
    && ok "  and nothing is made, mounted or recorded at a refused place" || bad "W5: a refused models place left something: $(fstab_of w5u | tr '\n' '|')"
world w5v; echo '# no judgment' >"$S/w/w5v/root/opt/weaver/deploy/admin-service.sh"
rc=$(rc_of walk_more root w5v models-place "The judgment of a models place cannot be asked." < <(printf %s "${lay}"$'\n\n'))
last want "W5: a models place that cannot be judged stops the walk, never taken unjudged" models-place 1 "$rc" \
    '^Setup cannot check a place for the models\.$' '^Its reason is in /var/lib/weaver-setup/places\.log\. Type weaver-setup to try again\.$'
[ -s "$S/w/w5v/root/var/lib/weaver-setup/places.log" ] && ok "  and places.log holds the reason" || bad "W5: places.log is empty"
world w5e
rc=$(rc_of walk root w5e refused-place-system "The person types a place inside the system's own." < <(printf %s "${lay}/etc/weaver"$'\n'))
want "W5: a place inside the system's own is refused" refused-place-system 1 "$rc" "inside one of this system's own places"
world w5f; touch "$S/w/w5f/mount-fails"
rc=$(rc_of walk root w5f refused-mount-fails "The disk does not mount." < <(printf %s "${lay}"$'\n'))
want "W5: a disk that does not mount is refused" refused-mount-fails 1 "$rc" 'could not be mounted at /mnt/weaver/state'
world w5g
rc=$(rc_of walk root w5g other-places "The person chooses other places for both disks." < <(printf %s "${lay}/srv/weaver-state"$'\n/srv/weaver-models\n'))
want "W5: places other than the defaults are taken" other-places 1 "$rc" "Type its address on the management network" 'mounted at /srv/weaver-state' 'mounted at /srv/weaver-models'
grep -q ' /srv/weaver-models auto defaults,nofail 0 2' "$S/w/w5g/root/etc/fstab" && ok "  and fstab names them" || bad "fstab: other places"
# The walk stops at the pairing here, so the place step's hand-over is read alone.
grep -qx "$S/w/w5g/root/srv/weaver-models weaver-admincon" "$S/w/w5g/owners" && [ "$(stat -L -c %a "$S/w/w5g/root/srv/weaver-models")" = 755 ] \
    && ! grep -q "^$S/w/w5g/root/srv/weaver-state " "$S/w/w5g/owners" \
    && ok "  and the models place is weaver-admincon's, 0755, from the place step, and the state place is not handed over" \
    || bad "the place step's hand-over: $(grep srv "$S/w/w5g/owners" | tr '\n' '|') mode $(stat -L -c %a "$S/w/w5g/root/srv/weaver-models")"

# A hand-over that failed after the mount is finished on the next run, at the place the
# step mounted, never refused as a place already mounted.
world w5r; touch "$S/w/w5r/chown-fails-once"
rc=$(rc_of walk root w5r refused-handover-fails "The models disk mounts, and its hand-over to the management link's account fails." < <(printf %s "${lay}"$'\n\n'))
want "W5: a hand-over that fails is refused" refused-handover-fails 1 "$rc" "^Setup cannot hand the models disk at /mnt/weaver/models to the management link.s account\.$"
rc=$(rc_of walk root w5r resumed-handover "The walk run again after the hand-over failed: the models disk's step is finished where it stopped." < <(printf %s "$NETY"))
want "W5: the next run finishes the hand-over at the place mounted before" resumed-handover 1 "$rc" \
    '^The models disk is mounted at /mnt/weaver/models from before\. Setup finishes its step there\.$' '^The models disk is mounted at /mnt/weaver/models\.$' \
    "Type its address on the management network"
grep -qx "$S/w/w5r/root/mnt/weaver/models weaver-admincon" "$S/w/w5r/owners" && grep -qx 'models=/mnt/weaver/models' "$S/w/w5r/root/var/lib/weaver-setup/directories" \
    && [ "$(grep -c "^mount -- UUID=.* $S/w/w5r/root/mnt/weaver/models\$" "$S/w/w5r/calls")" = 1 ] \
    && ok "  and the disk is handed over and recorded, mounted once" || bad "the resumed hand-over: $(grep -c '^mount -- ' "$S/w/w5r/calls") mounts"
# SELinux on: the models disk is labelled with its hand-over, and a label refused stops the
# step, which the next run finishes. Every other world has SELinux off, and labels nothing.
! grep -q '^restorecon' "$S/w/w5r/calls" && ok "  and with SELinux off nothing is labelled" || bad "W5: a label with SELinux off"
world w5l; mkdir -p "$S/w/w5l/root/sys/fs/selinux"; echo 1 >"$S/w/w5l/root/sys/fs/selinux/enforce"; touch "$S/w/w5l/restorecon-fails-once"
rc=$(rc_of walk root w5l refused-label-fails "SELinux is on, and the models disk cannot be labelled." < <(printf %s "${lay}"$'\n\n'))
want "W5: a models disk that takes no label is refused" refused-label-fails 1 "$rc" \
    '^Setup cannot label the models disk at /mnt/weaver/models for SELinux\.$' '^Its reason is in /var/lib/weaver-setup/places\.log\. Type weaver-setup to try again\.$'
grep -q 'Operation not supported' "$S/w/w5l/root/var/lib/weaver-setup/places.log" && ok "  and places.log holds restorecon's own words" || bad "W5: places.log does not say why the label failed"
rc=$(rc_of walk root w5l resumed-label "The walk run again: the models disk is labelled, and its step finished." < <(printf %s "$NETY"))
want "W5: the next run labels it and goes on" resumed-label 1 "$rc" '^The models disk is mounted at /mnt/weaver/models\.$' "Type its address on the management network"
[ "$(grep -c "^restorecon -R -- $S/w/w5l/root/mnt/weaver/models\$" "$S/w/w5l/calls")" = 2 ] && ! grep -q '^restorecon.*state' "$S/w/w5l/calls" \
    && ok "  and the models disk alone is labelled, whole" || bad "W5: labelled: $(grep '^restorecon' "$S/w/w5l/calls" | tr '\n' '|')"
# The same at a place that is recorded and handed over already, its disk unmounted since: the
# folder under it is root's, and the disk brings its owner back with its mount. Setup makes it
# root's until its label holds, so the next run does not take it as done with no label.
echo "$S/w/w5l/root/mnt/weaver/models weaver-admincon" >"$S/w/w5l/disk-owners"
grep -v "^$S/w/w5l/root/mnt/weaver/models " "$S/w/w5l/owners" >"$S/w/w5l/owners.new"; mv "$S/w/w5l/owners.new" "$S/w/w5l/owners"
grep -v "^$S/w/w5l/root/mnt/weaver/models	" "$S/w/w5l/mounts" >"$S/w/w5l/mounts.new"; mv "$S/w/w5l/mounts.new" "$S/w/w5l/mounts"
touch "$S/w/w5l/restorecon-fails-once"
rc=$(rc_of walk root w5l refused-relabel-fails "The walk again: the recorded models disk is mounted again, and cannot be labelled." < <(printf %s "$NETY"$'\n'))
want "W5: a recorded models place that takes no label is refused" refused-relabel-fails 1 "$rc" \
    '^Setup cannot label the models disk at /mnt/weaver/models for SELinux\.$'
rc=$(rc_of walk root w5l resumed-relabel "The walk run again: the recorded models place is labelled, and its step finished." < <(printf %s "$NETY"))
want "W5: the next run labels the recorded place too" resumed-relabel 1 "$rc" '^The models disk is mounted at /mnt/weaver/models\.$' "Type its address on the management network"
lacks "  and the disks are not said to be set up before" resumed-relabel 'The disks were set up before'
[ "$(grep -c "^restorecon -R -- $S/w/w5l/root/mnt/weaver/models\$" "$S/w/w5l/calls")" = 4 ] \
    && [ "$(tail -n 1 <<<"$(grep "^$S/w/w5l/root/mnt/weaver/models " "$S/w/w5l/owners")")" = "$S/w/w5l/root/mnt/weaver/models weaver-admincon" ] \
    && ok "  and it is labelled again and handed over" || bad "W5: the recorded place's label: $(grep -c '^restorecon' "$S/w/w5l/calls") calls"
# A models folder bound at a place recorded before, and the walk stopped before its
# hand-over: the next run does not take the place as done, and finishes the hand-over there.
world w5s; rm -rf "$S/w/w5s/disks/sdc"
rc=$(rc_of walk root w5s handover-folder-first "State on its disk, the models in a folder on the system's disk." < <(printf %s "$NETY"$'2\nsdb\n1\nfolder\n\n\n'))
want "W5: the models folder is placed and handed over" handover-folder-first 1 "$rc" '^The models folder /srv/weaver-models is mounted at /mnt/weaver/models\.$'
sed -i "\|^$S/w/w5s/root/srv/weaver-models weaver-admincon\$|d" "$S/w/w5s/owners"
rc=$(rc_of walk root w5s handover-folder-resumed "The walk again: the models folder bound at its recorded place, and not handed over." < <(printf %s "$NETY"))
want "W5: a models place recorded and bound but not handed over is finished, not taken as done" handover-folder-resumed 1 "$rc" \
    '^The models folder is mounted at /mnt/weaver/models from before\. Setup finishes its step there\.$' "Type its address on the management network"
lacks "  and the disks are not said to be set up before" handover-folder-resumed 'The disks were set up before'
grep -qx "$S/w/w5s/root/srv/weaver-models weaver-admincon" "$S/w/w5s/owners" && [ "$(stat -c %a "$S/w/w5s/root/srv/weaver-models")" = 755 ] \
    && ok "  and the models folder is weaver-admincon's again, 0755" || bad "W5: the resumed folder's hand-over: $(grep weaver-models "$S/w/w5s/owners" | tr '\n' '|')"
chmod 0700 "$S/w/w5s/root/srv/weaver-models"
rc=$(rc_of walk root w5s handover-folder-closed "The walk again: the models folder handed over, then closed to 0700." < <(printf %s "$NETY"))
want "W5: a models place handed over closed is handed over again" handover-folder-closed 1 "$rc" \
    '^The models folder is mounted at /mnt/weaver/models from before\. Setup finishes its step there\.$'
[ "$(stat -c %a "$S/w/w5s/root/srv/weaver-models")" = 755 ] && ok "  and the models folder is 0755 again" || bad "W5: the closed folder's mode: $(stat -c %a "$S/w/w5s/root/srv/weaver-models")"
world w5h; mkdir -p "$S/w/w5h/root/srv/shared"; printf '%s 1000\n' "$S/w/w5h/root/srv/shared" >>"$S/w/w5h/owners"
rc=$(rc_of walk root w5h refused-place-not-roots "The person types a place inside a folder an account owns." < <(printf %s "${lay}"$'\n/srv/shared/models\n'))
want "W5: a place an account owns is refused" refused-place-not-roots 1 "$rc" 'cannot hold the disk: /srv/shared belongs to an account, not to root'
world w5o; mkdir -p "$S/w/w5o/root/srv/shared"; chmod 1777 "$S/w/w5o/root/srv/shared"
rc=$(rc_of walk root w5o refused-place-open "The person types a place inside a folder every account may write in." < <(printf %s "${lay}"$'\n/srv/shared/models\n'))
want "W5: a place under a part any account may write in is refused" refused-place-open 1 "$rc" 'cannot hold the disk: accounts other than root can write in /srv/shared'
chmod 0755 "$S/w/w5o/root/srv/shared"


# ---------------------------------------------------------------- W6 and W7: the survey and the pairing
# Each case runs the first part with the same answers, then answers the pairing.
DISKS=$NETY$'2\nsdb\n3\nerase\nsdc\n\n\n'
# PAIR answers the pairing's two questions. The model step asks nothing.
PAIR=$'weaver-web.example:7443\nappliance-one\n'
world w5t
rc=$(rc_of walk root w5t other-models-place "The person types another place for the models disk, and the walk goes to its end." < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n/srv/weaver-models\n'"$PAIR"))
want "W5: a models disk at a typed place is handed to weaver-admincon there" other-models-place 0 "$rc" 'mounted at /srv/weaver-models' '== Done =='
grep -qx "chown weaver-admincon:weaver-admincon -- $S/w/w5t/root/srv/weaver-models" "$S/w/w5t/calls" \
    && [ "$(grep -c '^models_dir = "/srv/weaver-models"$' "$S/w/w5t/root/etc/weaver-web/connectors/first/admin/admin-con.toml")" = 1 ] \
    && ok "  and admin-con's config names that place as models_dir" || bad "the typed place: $(grep models_dir "$S/w/w5t/root/etc/weaver-web/connectors/first/admin/admin-con.toml" 2>&1)"
# A record of the pairing that cannot be written stops the walk, which does not say it is done.
world rp; mkdir -p "$S/w/rp/root/var/lib/weaver-setup/paired.new"
rc=$(rc_of walk root rp refused-paired-record "The machine pairs, and its record of the pairing cannot be written." < <(printf %s "$DISKS$PAIR"))
want "W7: a record of the pairing that cannot be written stops the walk" refused-paired-record 1 "$rc" '^Setup cannot write its record on this machine\.$'
lacks "  and the walk does not say it is done" refused-paired-record '== Done =='
EX=root/etc/weaver-web/pairing
# untouched WORLD: after a pairing that did not finish, admin-con's key stands where
# request made it, and nothing is in the agent's folder
untouched() {
    [ -f "$S/w/$1/$EX/admin/admin-con.key" ] && [ -z "$(ls -A "$S/w/$1/root/etc/weaver-web/connectors")" ]
}

# The clean pass's pairing part, read from its world
C=$S/w/clean
! grep -q '^as [a-z-]*: admin-con request' "$C/calls" && grep -qx "admin-con request as=root --key-file $C/$EX/admin/admin-con.key --group weaver-admincon" "$C/calls" \
    && ok "W7: admin-con's request runs as root, the key in pairing/admin, of admin-con's group (WeaverWeb main)" || bad "W7: the key's account: $(grep 'admin-con request' "$C/calls")"
! grep -q '^gate-con ' "$C/calls" && [ ! -e "$C/$EX/gate/gate-con.toml" ] && [ ! -e "$C/$EX/exchange/gate.req" ] \
    && ok "W7: gate-con makes no key, sends no request and adopts nothing in the walk" || bad "W7: gate-con was called in the walk"
grep -q '^admin-con pair as=weaver-pair ' "$C/calls" \
    && grep -qx "admin-con adopt as=weaver-pair --request $C/$EX/exchange/admin.req --answer $C/$EX/exchange/answer --key-file /etc/weaver-web/connectors/first/admin/admin-con.key --out $C/$EX/exchange/admin-con.toml" "$C/calls" \
    && ok "W7: pair runs as weaver-pair, and the adopt too, which reads no key file, naming the key at its place" || bad "W7: the commands' accounts: $(grep 'admin-con adopt' "$C/calls")"
# Every stand-in that logs its account, by the ones that ran as root: request, and
# weaver-admin at the agent's step, which this walk's own checks look at (below).
rooted=$(sed -n 's/^\([^ ]* .*as=root\) .*/\1/p' "$C/calls" | tr '\n' '|')
[ "$rooted" = "admin-con request as=root|weaver-admin as=root|" ] && ok "  and no box command but request runs as root" || bad "a box command ran as root: $rooted"
! grep -q 'setup report' "$C/calls" && ok "W7: no report is sent after the pairing" || bad "W7: a report sent after the pairing"
n_pair=$(grep -c '^as nobody: python3 -I .*/read-lines.py pair$' "$C/calls"); n_adopt=$(grep -c '^as nobody: python3 -I .*/read-lines.py adopt ' "$C/calls")
# One pair line is read at the start, by the start check, before any disk is touched.
[ "$n_pair $n_adopt" = "2 1" ] && ok "W7: what the console sent is read as nobody, never as root" || bad "W7: what the console sent is read as nobody (pair $n_pair, adopt $n_adopt)"
# No process without privilege holds the terminal root types at: each leads a session of
# its own, the survey and the connectors read /dev/null, and read-lines.py reads what it
# is handed, never a terminal.
# create-agent.sh, run as the person through sudo's walk, is no such command: it asks sudo
# for each root step, so it keeps the person's terminal for sudo's question, and it keeps
# the walk's lock while it runs. It still reads /dev/null.
io=$(awk '$2 == "create-agent.sh" { next } $4 != "leader" || $3 == "tty" || ($2 != "python3" && $3 != "/dev/null")' "$C/as-io")
[ -s "$C/as-io" ] && [ -z "$io" ] && grep -q '^weaver-pair admin-con /dev/null leader$' "$C/as-io" && grep -q '^nobody python3 pipe leader$' "$C/as-io" \
    && grep -q '^weaver-admincon admin-con /dev/null leader$' "$C/as-io" \
    && ok "W7: every command run without privilege leads a session of its own, and reads no terminal" \
    || { bad "W7: a command without privilege kept the terminal or read it:"; sed 's/^/      | /' <<<"${io:-$(head -n 3 "$C/as-io" 2>&1)}"; }
[ "$(grep -c ' create-agent.sh ' "$C/as-io")" = 1 ] && grep -qx 'weaver create-agent.sh /dev/null no-session' "$C/as-io" \
    && ok "  and create-agent.sh, run as the person, reads /dev/null and keeps the person's session, for sudo's question" || bad "create-agent.sh's session and input: $(grep ' create-agent.sh ' "$C/as-io")"
[ "$(sort -u "$C/as-fd9" 2>/dev/null)" = 'weaver create-agent.sh' ] && ok "W7: no command run without privilege holds the walk's lock, and create-agent.sh holds it while it runs" \
    || bad "W7: commands without privilege hold the walk's lock: $(sort -u "$C/as-fd9" 2>/dev/null | tr '\n' '|')"
SF=$C/root/etc/weaver/survey.json
[ "$(grep -c '^as nobody: weaver-survey ' "$C/calls")" = 1 ] \
    && grep -qx 'as nobody: weaver-survey --stage pairing --state-at /mnt/weaver/state --models-at /mnt/weaver/models --management 192.0.2.10/24 --data 198.51.100.10/24 --planes separate' "$C/calls" \
    && ok "W6: the survey runs once, as nobody, with the two places and the two planes chosen" || bad "W6: the survey's run: $(grep '^as nobody: weaver-survey' "$C/calls")"
[ -f "$SF" ] && [ ! -L "$SF" ] && [ "$(stat -c %a "$SF")" = 644 ] && grep -q '"format": "weaver-survey/2"' "$SF" \
    && grep -q '"mount_point": "/mnt/weaver/models"' "$SF" && grep -q '"planes": "separate"' "$SF" \
    && grep -qE "^chown 0:0 -- $C/root/etc/weaver/\.survey\.json\.[A-Za-z0-9]{6}$" "$C/calls" \
    && [ -z "$(find "$C/root/etc/weaver" -maxdepth 1 -name '.survey.json.*')" ] \
    && ok "W6: /etc/weaver/survey.json holds the report, root's by chown, 0644, renamed into place with no file of its own left" || bad "W6: the survey file, its owner or its mode"
cmp -s "$C/report-pairing" "$SF" && [ "$(sha256sum <"$C/report-pairing")" = "$(sha256sum <"$SF")" ] \
    && grep -qE "^admin-con pair as=weaver-pair .* --report $C/root/etc/weaver/survey\.json$" "$C/calls" \
    && ok "W7: the call carries the survey file itself, so one digest names the file and what Weaver Web holds" || bad "W7: the report the call carried"
! grep -qE -- '--drives-report|survey-pairing|survey-drives' "$C/calls" && [ ! -e "$C/root/var/lib/weaver-setup/survey-pairing.json" ] \
    && [ -z "$(ls "$C/$EX/exchange" | grep survey)" ] \
    && ok "W7: the call carries no drives report, and no copy of a report is kept or handed over" || bad "W7: a drives report or a copy of a report"
# The files are compared three times in this walk: at the start, just before create-agent.sh
# and just before weaver-admin. Each is looked for on its own, between the calls it stands
# between, so none passes for another.
grep -qE '^as nobody: python3 -I .*/read-lines.py manifest ' <(start_calls clean) && [[ $(head -n 1 "$C/root/var/lib/weaver-setup/files.log") =~ ^checked\ [0-9]+$ ]] \
    && ok "W3: the files are checked against the MANIFEST as nobody" || bad "W3: the check of the files as nobody"
mr=$(sed -n -e 's/^as nobody: python3 -I .*\/read-lines\.py manifest .*/manifest/p' -e 's/^admin-con setup describe .*/describe/p' -e 's/^\(create-agent\|weaver-admin\) as=.*/\1/p' "$C/calls" \
    | sed -n '/^describe$/,$p' | tr '\n' '|')
[ "$mr" = "describe|manifest|create-agent|manifest|weaver-admin|" ] && [ "$(grep -cE '^checked [0-9]+$' "$C/root/var/lib/weaver-setup/files.log")" = 3 ] \
    && ok "The agent: the files are checked as nobody twice more, before create-agent.sh and before weaver-admin" || bad "The agent: the readings of the files as nobody: $mr"
grep -qx 'dialed weaver-web.example:7443 box appliance-one from 192.0.2.10 outcome paired' "$C/calls" \
    && ok "W7: pair calls the address and port pasted, from the management plane's address, with the box's name typed" || bad "W7: the call's address, source or box"
order=$(grep -nE '^admin-con (pair|adopt|setup) ' "$C/calls" | cut -d' ' -f1-3 | cut -d: -f2 | tr '\n' '|')
n1=$(grep -n '^admin-con setup describe ' "$C/calls" | cut -d: -f1); n2=$(grep -n "^journalctl " "$C/calls" | head -n 1 | cut -d: -f1)
[ "$order" = "admin-con pair as=weaver-pair|admin-con adopt as=weaver-pair|admin-con setup describe|" ] \
    && [ "$(grep -E '^admin-con setup ' "$C/calls" | cut -d' ' -f4)" = as=weaver-admincon ] && [ -n "$n2" ] && [ "$n1" -gt "$n2" ] \
    && ok "W7: the adopt runs only after paired, then one setup describe, as weaver-admincon, after the link's admission is read" || bad "W7: the calls after paired: $order ($n1 $n2)"
AF=$C/root/etc/weaver-web/connectors/first/admin
[ ! -e "$C/$EX/admin/admin-con.key" ] && [ -f "$AF/admin-con.key" ] && [ "$(stat -c %a "$AF/admin-con.key")" = 640 ] \
    && ok "W7: admin-con's key moves by rename into its folder in the agent's, and keeps its mode, 0640" || bad "W7: the key's move"
grep -qx "chown root:weaver-admincon -- $AF" "$C/calls" && [ "$(stat -c %a "$AF")" = 750 ] && [ "$(stat -c %a "$C/root/etc/weaver-web/connectors/first")" = 755 ] \
    && ok "W7: admin-con's folder is root's, of its group, 0750, in the agent's folder, 0755" || bad "W7: admin-con's folder: $(stat -c %a "$AF")"
grep -qE "^chown root:weaver-admincon -- $AF/\.admin-con\.toml\.[A-Za-z0-9]{6}$" "$C/calls" && [ "$(stat -c %a "$AF/admin-con.toml")" = 640 ] \
    && [ -z "$(find "$AF" -name '.admin-con.toml.*')" ] && [ ! -e "$C/$EX/exchange/admin-con.toml" ] \
    && grep -qx 'key_file = "/etc/weaver-web/connectors/first/admin/admin-con.key"' "$AF/admin-con.toml" \
    && ok "W7: root lays adopt's config root's, of admin-con's group, 0640, renamed into place, and the exchange's copy goes" || bad "W7: the config's laying"
[ "$(grep -c '^local_address = "192.0.2.10"$' "$AF/admin-con.toml")" = 1 ] && [ "$(grep -c '^admin_socket = "/run/weaver-admin.sock"$' "$AF/admin-con.toml")" = 1 ] \
    && ok "W7: admin-con's config names the management address and the service's socket once each" || bad "W7: local_address and admin_socket in admin-con's config"
# a1, for the transfer at Confirm (the operator's ruling of 2026-11-29): the models disk is
# admin-con's account's from its mount, and the config names its place as models_dir.
[ "$(grep -c '^models_dir = "/mnt/weaver/models"$' "$AF/admin-con.toml")" = 1 ] \
    && python3 -I -c 'import sys, tomllib; t = tomllib.load(open(sys.argv[1], "rb")); sys.exit(t.get("models_dir") != "/mnt/weaver/models")' "$AF/admin-con.toml" \
    && ok "W7: admin-con's config names the models disk's place as recorded, models_dir, once, and parses as TOML" || bad "W7: models_dir in admin-con's config: $(grep models_dir "$AF/admin-con.toml")"
grep -qx 'first models_dir' "$C/link/read-past" 2>/dev/null && grep -q '(admin): admitted by ' "$C/journal/$(sed -n 1p "$C/units/weaver-web-admin-con@first.service.runs")" \
    && ok "  and today's admin-con, reading its config as the real one does, reads models_dir past and starts, admitted" || bad "today's admin-con on models_dir: $(cat "$C/link/read-past" 2>&1)"
n1=$(grep -n "^chown weaver-admincon:weaver-admincon -- $C/root/mnt/weaver/models\$" "$C/calls" | head -n 1 | cut -d: -f1)
n0=$(grep -n "^mount -- UUID=.* $C/root/mnt/weaver/models\$" "$C/calls" | head -n 1 | cut -d: -f1)
n2=$(grep -n '^admin-con ' "$C/calls" | head -n 1 | cut -d: -f1)
[ -n "$n0" ] && [ -n "$n1" ] && [ -n "$n2" ] && [ "$n0" -lt "$n1" ] && [ "$n1" -lt "$n2" ] && [ "$(stat -L -c %a "$C/root/mnt/weaver/models")" = 755 ] \
    && ! grep -q "^chown [^ ]* -- $C/root/mnt/weaver/state\$" "$C/calls" \
    && ok "W5: the models disk is handed to weaver-admincon, 0755, right after its mount, before any admin-con call, and the state disk is not" \
    || bad "W5: the models disk's hand-over: mount $n0, chown $n1, admin-con $n2, mode $(stat -L -c %a "$C/root/mnt/weaver/models")"
[ ! -e "$C/root/root/.ssh" ] && [ -z "$(grep -rlF 'MadeUpForTheTestsOnly' "$C/root/root" "$C/root/etc" "$C/root/var/lib/weaver-setup" 2>/dev/null)" ] \
    && ok "W7: root's SSH keys are not written, and the keys Weaver Web's answer holds are read past (72 x)" || bad "W7: root's SSH keys were written"
grep -qx 'agent=first' "$C/root/var/lib/weaver-setup/paired" && grep -qx 'console=weaver-web.example:7443' "$C/root/var/lib/weaver-setup/paired" \
    && ok "W7: the paired record is written last, naming the console and the agent" || bad "W7: the paired record"
out=$(prompt clean); [ -z "$out" ] && ok "W0: after the clean pass the login shows no prompt" || bad "W0: a prompt after the clean pass"

world p1; printf 'expired\npaired\n' >"$S/w/p1/web/pair-outcomes"
rc=$(rc_of walk root p1 pair-expired "The code expires before anyone enters it; the person asks for a new one." < <(printf %s "$DISKS$PAIR"$'\n\n'))
want "W7: an expired code offers a new one" pair-expired 0 "$rc" 'The code expired before it was entered' 'Press Enter for a new code' 'Weaver Web paired this machine, appliance-one, as the agent first'
[ "$(grep -c '^dialed ' "$S/w/p1/calls")" = 2 ] && ok "  and the new code is a new call" || bad "an expired code: the calls"
# Ctrl-C at the pairing code: the terminal's interrupt reaches the walk's process group,
# not admin-con's session, so the walk's end ends that session, and the walk typed again
# is not held out. The walk runs as a job of its own, as a login shell runs it.
world pi; echo hang >"$S/w/pi/web/pair-outcomes"
( set -m
  walk root pi pair-interrupted "Ctrl-C at the pairing code, while the call waits for it to be entered." < <(printf %s "$DISKS$PAIR") &
  j=$!
  for i in $(seq 100); do grep -q '^This screen goes on by itself once this machine is paired\.$' "$T/pair-interrupted.txt" 2>/dev/null && [ -s "$S/w/pi/pair-pid" ] && break; sleep 0.1; done
  kill -INT -- "-$j"; wait "$j"; echo "$?" >"$S/w/pi/walk-rc" )
# A walk that outlived the interrupt waits out the call, which ends by itself, so the
# call's end below is read only where the interrupt ended the walk at the code.
if [ "$(cat "$S/w/pi/walk-rc" 2>/dev/null)" = 130 ] && ! grep -q '^The code expired before it was entered\.$' "$T/pair-interrupted.txt"; then
    ok "W7: Ctrl-C at the pairing code ends the walk there"
else bad "W7: the walk outlived Ctrl-C at the pairing code (exit $(cat "$S/w/pi/walk-rc" 2>/dev/null)), so the call's end proves nothing"; fi
pp=$(cat "$S/w/pi/pair-pid" 2>/dev/null)
for i in $(seq 30); do [ -n "$pp" ] && alive "$pp" || break; sleep 0.1; done
if [ -n "$pp" ] && ! alive "$pp"; then ok "  and ends the call waiting for it"
else bad "W7: the call waiting for the code outlived the walk (${pp:-no pid})"; fi
rc=$(rc_of walk root pi pair-interrupted-again "The walk typed again after Ctrl-C at the pairing code; stopped at its first question." </dev/null)
lacks "  and the walk typed again is not held out" pair-interrupted-again 'already running'
[ -z "$pp" ] || kill "$pp" 2>/dev/null
# A walk killed outright at the code runs no EXIT trap, so the call outlives it. The walk
# typed again ends that call, since its walk is gone, before it goes on.
world pk; echo hang >"$S/w/pk/web/pair-outcomes"
( set -m
  walk root pk pair-killed "The walk is killed outright at the pairing code, while the call waits for it to be entered." < <(printf %s "$DISKS$PAIR") &
  j=$!
  for i in $(seq 100); do grep -q '^This screen goes on by itself once this machine is paired\.$' "$T/pair-killed.txt" 2>/dev/null && [ -s "$S/w/pk/pair-pid" ] && break; sleep 0.1; done
  kill -KILL -- "-$j"; wait "$j" )
pp=$(cat "$S/w/pk/pair-pid" 2>/dev/null)
if [ -n "$pp" ] && alive "$pp"; then ok "W7: a walk killed outright leaves the call waiting for the code"
else bad "W7: the call did not outlive a walk killed outright (${pp:-no pid}), so the next check proves nothing"; fi
rc=$(rc_of walk root pk pair-killed-again "The walk typed again after it was killed outright at the pairing code; stopped at its first question." </dev/null)
for i in $(seq 30); do [ -n "$pp" ] && alive "$pp" || break; sleep 0.1; done
if [ -n "$pp" ] && ! alive "$pp" && grep -q "^A command an earlier walk left running, pid $pp, was ended\.$" "$S/w/pk/root/var/lib/weaver-setup/start.log"; then
    ok "  and the walk typed again ends it, and logs so"
else bad "  the walk typed again left the call an earlier walk left (${pp:-no pid})"; fi
[ -z "$pp" ] || kill "$pp" 2>/dev/null
# The record outlives a reboot, and a start time counts from the boot: a pid and start
# time recorded in an earlier boot may name another process now. Here a session stands
# whose pid and start time are the ones recorded, and the boot recorded is another.
world pb; mkdir -p "$S/w/pb/root/var/lib/weaver-setup/children"
setsid sleep 60 </dev/null >/dev/null 2>&1 & sp=$!
for i in $(seq 30); do [ "$(awk '{ print $6 }' "/proc/$sp/stat" 2>/dev/null)" = "$sp" ] && break; sleep 0.1; done
st=$(cat "/proc/$sp/stat" 2>/dev/null); read -ra sf <<<"${st##*) }"
printf '%s\n%s\n' "${sf[19]:-}" 6f1c2a3e-0000-4000-8000-0000000000ff >"$S/w/pb/root/var/lib/weaver-setup/children/$sp"
rc=$(rc_of walk root pb pair-other-boot "The walk typed after a reboot, where a pid an earlier walk recorded names another process now; stopped at its first question." </dev/null)
if alive "$sp" && ! grep -q '^A command an earlier walk left running' "$S/w/pb/root/var/lib/weaver-setup/start.log" 2>/dev/null; then
    ok "W7: a pid recorded in another boot is not signalled, though its start time matches"
else bad "W7: the walk typed after a reboot signalled pid $sp, recorded in another boot"; fi
kill "$sp" 2>/dev/null; wait "$sp" 2>/dev/null
# A walk killed after a child read its record and before the child ran setsid leaves a
# record of a process whose pid no group bears. Here a sleep in this script's own group,
# orphaned as such a child is, stands in for it.
world pw; mkdir -p "$S/w/pw/root/var/lib/weaver-setup/children"
( sleep 60 </dev/null >/dev/null 2>&1 & echo $! >"$S/pw-pid" ); sp=$(cat "$S/pw-pid")
st=$(cat "/proc/$sp/stat" 2>/dev/null); read -ra sf <<<"${st##*) }"
printf '%s\n%s\n' "${sf[19]:-}" 6f1c2a3e-0000-4000-8000-000000000001 >"$S/w/pw/root/var/lib/weaver-setup/children/$sp"
rc=$(rc_of walk root pw pair-no-session-yet "The walk typed after one was killed outright while a command it started did not yet lead its own session; stopped at its first question." </dev/null)
if ! alive "$sp" && grep -qx "A command an earlier walk left running, pid $sp, was ended\." "$S/w/pw/root/var/lib/weaver-setup/start.log" \
    && [ ! -e "$S/w/pw/root/var/lib/weaver-setup/children/$sp" ]; then
    ok "W7: a record of a command not yet in its own session: the walk typed again ends it"
else bad "W7: a record of a command not yet in its own session: the walk typed again left pid $sp"; fi
kill "$sp" 2>/dev/null
# The record stays while its process does. take_lock, run alone, with a kill that reaches
# nothing, so the process stands: then with the kill the shell has, and it goes.
mkdir -p "$S/tl/state/children"
tl_fns=$(awk '/^started\(\) \{/,/^}/; /^boot_id\(\) \{/,/^}/; /^take_lock\(\) \{/,/^}/; /^end_children\(\) \{/,/^}/' "$ROOT/walk/weaver-setup")
tl_out=$(STATE=$S/tl/state LOGS=$S/tl BOOT_ID=/proc/sys/kernel/random/boot_id bash -c "$tl_fns"'
refuse() { echo refused; exit 1; }
sleep 60 </dev/null >/dev/null 2>&1 & p=$!
for i in $(seq 30); do [ -n "$(started "$p")" ] && break; sleep 0.1; done
printf "%s\n%s\n" "$(started "$p")" "$(boot_id)" >"$STATE/children/$p"
kill() { return 0; }
take_lock; trap - EXIT
[ -e "$STATE/children/$p" ] && echo kept || echo removed
grep -qx "A command an earlier walk left running, pid $p, did not end\. Its record is kept\." "$LOGS/start.log" && echo logged
unset -f kill; end_children
[ -e "$STATE/children/$p" ] && echo kept || echo removed
kill -KILL "$p" 2>/dev/null')
[ "$tl_out" = "$(printf 'kept\nlogged\nremoved')" ] \
    && ok "W7: the record is kept while its process stands, and goes once it has gone" \
    || bad "W7: the record of a process that stands: $(tr '\n' ' ' <<<"$tl_out")"
# A command the walk starts in the instant before an interrupt does not yet lead its own
# session, so no group bears its pid. end_children, run alone, ends one: here a child of the
# shell that runs it, in that shell's own group, stands in for it, and its record goes
# once it is gone. A record whose start time is not the pid's now, as where the kernel gave
# the pid to another process, is not signalled by the pid.
mkdir -p "$S/ec"
ec_fns=$(awk '/^started\(\) \{/,/^}/; /^end_children\(\) \{/,/^}/' "$ROOT/walk/weaver-setup")
ec_out=$(CHILDREN=$S/ec bash -c "$ec_fns"'
sleep 60 </dev/null >/dev/null 2>&1 & p=$!
for i in $(seq 30); do [ -n "$(started "$p")" ] && break; sleep 0.1; done
started "$p" >"$CHILDREN/$p"
end_children
if kill -0 "$p" 2>/dev/null; then echo "standing"; kill -KILL "$p"; else echo "gone"; fi
[ -e "$CHILDREN/$p" ] && echo "kept" || echo "removed"
sleep 60 </dev/null >/dev/null 2>&1 & q=$!; echo 1 >"$CHILDREN/$q"
end_children
if kill -0 "$q" 2>/dev/null; then echo "standing"; kill -KILL "$q"; else echo "gone"; fi')
[ "$ec_out" = "$(printf 'gone\nremoved\nstanding')" ] \
    && ok "W7: a command not yet leading its own session is ended by its pid at the walk's end, its record going with it, and a pid whose start time is not the recorded one is left alone" \
    || bad "W7: end_children and a command outside its own session: $(tr '\n' ' ' <<<"$ec_out")"
# A command as_fed starts does not run until its record stands. Where the record cannot be
# written the command never runs and the call fails, and where the walk is killed between
# the fork and the record the child gives up, so no command runs without a record. A
# stand-in setpriv runs the command as it is.
mkdir -p "$S/af/bin" "$S/af/ro" "$S/af/rw"
printf '%s\n' '#!/bin/bash' 'while [ "$1" != -- ]; do shift; done; shift; exec "$@"' >"$S/af/bin/setpriv"; chmod 0755 "$S/af/bin/setpriv"
chmod 0555 "$S/af/ro"
af_fns=$(awk '/^say\(\) \{/; /^started\(\) \{/,/^}/; /^boot_id\(\) \{/,/^}/; /^as_fed\(\) \{/,/^}/' "$ROOT/walk/weaver-setup")
af_out=$(PATH=$S/af/bin:$PATH CHILDREN=$S/af/ro M=$S/af/ran BOOT_ID=/proc/sys/kernel/random/boot_id bash -c "$af_fns"'
as_fed "$(id -un)" touch "$M" </dev/null >/dev/null; echo "rc=$?"; sleep 0.3; [ -e "$M" ] && echo ran || echo "not run"')
[ "$af_out" = "$(printf 'rc=1\nnot run')" ] && ok "W7: a command whose record cannot be written is never run, and the call fails" \
    || bad "W7: as_fed with no record: $(tr '\n' ' ' <<<"$af_out")"
PATH=$S/af/bin:$PATH CHILDREN=$S/af/rw M=$S/af/ran2 BOOT_ID=/proc/sys/kernel/random/boot_id bash -c "$af_fns"'
started() { : >"$CHILDREN/forked"; sleep 1; }; echo $$ >"$CHILDREN/walk"; as_fed "$(id -un)" touch "$M" </dev/null' >/dev/null 2>&1 &
af_bg=$!
# The walk is killed only once it has forked, which started, run after the fork and
# before the record, says: a kill before the fork would prove nothing.
for i in $(seq 100); do [ -e "$S/af/rw/forked" ] && [ -s "$S/af/rw/walk" ] && break; sleep 0.05; done
if [ -e "$S/af/rw/forked" ]; then
    kill -KILL "$(cat "$S/af/rw/walk")" 2>/dev/null; wait "$af_bg" 2>/dev/null; sleep 1.2
    [ ! -e "$S/af/ran2" ] && ok "W7: a walk killed between the fork and the record leaves no command running" \
        || bad "W7: a walk killed before the record: the command ran"
else kill -KILL "$af_bg" 2>/dev/null; wait "$af_bg" 2>/dev/null; bad "W7: the walk never forked, so a kill before the record proves nothing"; fi
chmod 0755 "$S/af/ro"
world p2; printf 'expired\n' >"$S/w/p2/web/pair-outcomes"
rc=$(rc_of walk root p2 pair-expired-stop "The code expires, and the person stops." < <(printf %s "$DISKS$PAIR"$'stop\n'))
want "W7: after an expired code the person may stop" pair-expired-stop 1 "$rc" 'Setup stopped before pairing' 'Type weaver-setup to pair later'
untouched p2 && ok "  and nothing moves" || bad "an expired pairing moved something"
world pm; printf 'refused:code_missed\npaired\n' >"$S/w/pm/web/pair-outcomes"
rc=$(rc_of walk root pm pair-code-missed "The code is entered wrong three times on the page (code_missed); the person asks for a new one." < <(printf %s "$DISKS$PAIR"$'\n\n'))
want "W7: a code entered wrong three times offers a new one, as after expired" pair-code-missed 0 "$rc" \
    '^The code was entered wrong three times, so it no longer works\.$' 'Press Enter for a new code' 'Weaver Web paired this machine'
[ "$(grep -c '^dialed ' "$S/w/pm/calls")" = 2 ] && ok "  and the new code is a new call" || bad "code_missed: the calls"
for r in busy box_and_name_live setup_closed request_refused frame_refused no_report report_refused format_refused code_misses something_new; do
    world "pr-$r"; printf 'refused:%s\n' "$r" >"$S/w/pr-$r/web/pair-outcomes"
    rc=$(rc_of walk root "pr-$r" "pair-refused-$r" "Weaver Web refuses the pairing: $r." < <(printf %s "$DISKS$PAIR"))
    want "W7: a pairing refused ($r) says what is wrong and what to do" "pair-refused-$r" 1 "$rc" '^(Weaver Web|The setup)' 'weaver-setup|appliance file'
    untouched "pr-$r" && ok "  on a refused pairing the key stays where it was made" \
        || bad "on a refused pairing the key stays where it was made ($r)"
done
grep -q '^Another name for the agent or for this machine is enough\.' "$T/pair-refused-box_and_name_live.txt" && ! grep -qi 'retire' "$T/pair-refused-box_and_name_live.txt" \
    && ok "  box_and_name_live asks for another name and offers no retire" || bad "box_and_name_live's next step"
grep -q "^Weaver Web did not receive this machine's survey\.$" "$T/pair-refused-no_report.txt" && grep -q "^Weaver Web refused this machine's survey\.$" "$T/pair-refused-report_refused.txt" \
    && ok "  no_report and report_refused each name the survey" || bad "no_report or report_refused"
block "  frame_refused says Weaver Web did not take the call as a pairing, and what to check" pair-refused-frame_refused '^Setup calls Weaver Web at ' \
    "Weaver Web did not take this machine's call as a pairing." 'Check that this Weaver Web pairs appliances of this version, then type weaver-setup.'
block "  format_refused says no survey version it reads was found, which holds for every cause, and what to check" pair-refused-format_refused '^Setup calls Weaver Web at ' \
    "Weaver Web found no survey version it reads in this machine's survey." \
    'Check which survey version this Weaver Web reads. The survey is in /etc/weaver/survey.json. Then type weaver-setup.'
block "  a word the walk does not know, code_misses among them, takes the last branch" pair-refused-code_misses 'The code is good for' \
    'This screen goes on by itself once this machine is paired.' '' 'Weaver Web refused the pairing.' 'The page "Make an agent" in Weaver Web says why. Then type weaver-setup.'
block "  setup_closed sends the operator to the page Make an agent, which says why" pair-refused-setup_closed 'The code is good for' \
    'This screen goes on by itself once this machine is paired.' '' 'Weaver Web did not take this pairing.' 'The page "Make an agent" in Weaver Web says why. Then type weaver-setup.'
! grep -qE 'pairing page|past its pairing step' "$T"/pair-refused-*.txt && ok "  and no refusal sends the operator to a setup's pairing page" \
    || bad "a refusal sends the operator to a setup's pairing page"
world p3; printf 'unreachable\npaired\n' >"$S/w/p3/web/pair-outcomes"
rc=$(rc_of walk root p3 pair-unreachable "Weaver Web does not answer at the address pasted; the person types another, with no port." < <(printf %s "$DISKS$PAIR"$'192.0.2.7\n7443\n\n'))
want "W7: an unreachable console is said so, the address is asked again, and a port is asked where none was typed" pair-unreachable 0 "$rc" \
    'Weaver Web did not answer at weaver-web.example, port 7443' '^Type the port Weaver Web listens on for machines: 7443$' 'Weaver Web paired this machine'
grep -qx 'dialed 192.0.2.7:7443 box appliance-one from 192.0.2.10 outcome paired' "$S/w/p3/calls" && ok "  and the second call goes to the new address" || bad "unreachable: the second address"
world p4; printf 'unknown\n' >"$S/w/p4/web/pair-outcomes"
rc=$(rc_of walk root p4 pair-unknown-yes "The connection ends before Weaver Web's last word; the page shows the same fingerprint." < <(printf %s "$DISKS$PAIR"$'yes\n\n'))
want "W7: an unknown pairing shows admin-con's fingerprint and goes on when the person confirms it" pair-unknown-yes 0 "$rc" \
    'The pairing may not have finished' 'Does the page show this same fingerprint' 'as the agent first'
block "  and the fingerprint is shown whole, in its order" pair-unknown-yes 'It must be this:$' "${FP_ADMIN_ROWS[@]}"
lacks "Done: nothing is said of SSH's passwords" pair-unknown-yes 'still takes a password'
world p5; printf 'unknown\npaired\n' >"$S/w/p5/web/pair-outcomes"
rc=$(rc_of walk root p5 pair-unknown-no "The connection ends before Weaver Web's last word; the page shows another fingerprint." < <(printf %s "$DISKS$PAIR"$'no\n\n'))
want "W7: an unknown pairing the person does not confirm is paired again" pair-unknown-no 0 "$rc" 'This machine pairs again' 'Weaver Web paired this machine'
[ -f "$S/w/p5/$EX/exchange/answer.set-aside.1" ] && [ "$(grep -c '^dialed ' "$S/w/p5/calls")" = 2 ] \
    && ok "  and the unconfirmed answer is set aside, never removed" || bad "unknown, not confirmed: the answer set aside"
world p6; printf 'evil\n' >"$S/w/p6/web/pair-outcomes"
rc=$(rc_of walk root p6 pair-answer-unreadable "Weaver Web's answer names an agent outside the register's grammar." < <(printf %s "$DISKS$PAIR"))
want "W7: an agent name outside its grammar never reaches root" pair-answer-unreadable 1 "$rc" "Weaver Web's answer could not be read"
[ ! -e "$S/w/p6/root/etc/weaver-web/escape" ] && [ ! -e "$S/w/p6/root/var/lib/weaver-setup/answered" ] && untouched p6 \
    && ok "  and nothing is made from it" || bad "an agent name outside its grammar reached root"
world p7; printf 'fault\n' >"$S/w/p7/web/pair-outcomes"
rc=$(rc_of walk root p7 pair-fault "The pairing ends on a fault of this machine's own." < <(printf %s "$DISKS$PAIR"))
want "W7: a fault says where its reason is" pair-fault 1 "$rc" 'Its reason is in /var/lib/weaver-setup/pair.log'
grep -q 'closed the connection' "$S/w/p7/root/var/lib/weaver-setup/pair.log" && ok "  and the reason is there, not on the screen" || bad "the fault's reason"
lacks "  and pair's own words stay off the screen" pair-fault 'closed the connection'
world p8
rc=$(rc_of walk root p8 pair-input-refused "The person mistypes the name, the address and the port before typing them right, and gives the address with a prefix first." \
    < <(printf %s "$DISKS"$'192.0.2.5/24\nweaver web\nweaver-web.example:70000\nweaver-web.example:7443\nappliance one\nappliance-one\n\n'))
want "W7: a name, an address or a port that cannot be used is asked again" pair-input-refused 0 "$rc" \
    'That name cannot be used: appliance one' 'That is not an address: weaver web' 'That is not a port: 70000' 'Weaver Web paired this machine'
want "W7: Weaver Web's address with a prefix is refused by name, and asked again" pair-input-refused 0 "$rc" \
    "^Weaver Web's address: 192\.0\.2\.5/24$" "^Weaver Web's address takes no prefix: 192\.0\.2\.5/24\.$" \
    '^Type it without the prefix, such as 192\.0\.2\.5 or 192\.0\.2\.5:7443\.$'

# The check before the call: the way to Weaver Web leaves by the management plane's card.
world rt1; echo "weaver-web.example 203.0.113.5" >"$S/w/rt1/hosts"
rc=$(rc_of walk root rt1 route-other-card "Weaver Web's name gives an address reached only by the default route, on the data plane's card; then its management address." \
    < <(printf %s "$DISKS"$'weaver-web.example:7443\n192.0.2.5:7443\nappliance-one\n\n'))
want "W7: an address reached through another card than the management plane's is refused before any call" route-other-card 0 "$rc" \
    "^Weaver Web at 203\.0\.113\.5 is reached through enp2s0, not the management plane.s card, enp1s0\.$" \
    '^Give enp1s0 a route to it with nmtui, or type Weaver Web.s address on the management network\.$' 'Weaver Web paired this machine'
[ "$(grep -c '^dialed ' "$S/w/rt1/calls")" = 1 ] && grep -qx 'dialed 192.0.2.5:7443 box appliance-one from 192.0.2.10 outcome paired' "$S/w/rt1/calls" \
    && ok "  and only the address that passes is called" || bad "route check: the calls"
world rt2; echo "weaver-web.example 192.0.2.5 203.0.113.5" >"$S/w/rt2/hosts"
rc=$(rc_of walk root rt2 route-name-two-addresses "Weaver Web's name gives two addresses, one of them off the management network; then its address." \
    < <(printf %s "$DISKS"$'weaver-web.example:7443\n192.0.2.5:7443\nappliance-one\n\n'))
want "W7: every address a name gives is checked" route-name-two-addresses 0 "$rc" "^Weaver Web at 203\.0\.113\.5 is reached through enp2s0"
world rt3
rc=$(rc_of walk root rt3 route-refusals "An unknown name, an IPv6 address from an IPv4 plane, this machine's own address, then the right one." \
    < <(printf %s "$DISKS"$'nowhere.example:7443\n[2001:db8::5]:7443\n192.0.2.10:7443\n198.51.100.10\n192.0.2.5:7443\nappliance-one\n\n'))
want "W7: a name not found, the other family and this machine's own address are each refused" route-refusals 0 "$rc" \
    '^This machine cannot find the address of nowhere\.example\.$' \
    '^Setup calls from 192\.0\.2\.10, so Weaver Web.s address must be an IPv4 address too\.$' \
    '^192\.0\.2\.10 is this machine.s own address\.$' '^198\.51\.100\.10 is this machine.s own address\.$' 'Weaver Web paired this machine'
lacks "  and no port is asked before the address passes" route-refusals 'Type the port'
world rt4; : >"$S/w/rt4/route"
rc=$(rc_of walk root rt4 route-none "No default route: an address on no network of this machine, then the management one." \
    < <(printf %s "$DISKS"$'203.0.113.5:7443\n192.0.2.5:7443\nappliance-one\n\n'))
want "W7: an address with no way to it is refused" route-none 0 "$rc" '^This machine has no way to reach 203\.0\.113\.5\.$' 'Weaver Web paired this machine'
world rt6; sed -i '/^addr 192\.0\.2\.10\/24/d' "$S/w/rt6/net"
rc=$(rc_of walk root rt6 route-ipv6 "The management card holds an IPv6 address alone: Weaver Web at an IPv6 address in brackets." \
    < <(printf %s "$NETY"$'2\nsdb\n3\nerase\nsdc\n\n\n[2001:db8::5]:7443\nappliance-one\n\n'))
want "W2 and W7: a card with an IPv6 address alone gives the IPv6 plane, and a bracketed IPv6 entry is called from it" route-ipv6 0 "$rc" \
    '^Weaver Web reaches this machine at 2001:db8::10, on enp1s0\.$' \
    '^Setup calls Weaver Web at 2001:db8::5, port 7443, from 2001:db8::10\.$'
grep -qx 'dialed \[2001:db8::5\]:7443 box appliance-one from 2001:db8::10 outcome paired' "$S/w/rt6/calls" \
    && ok "  and the call names the address in brackets with its port" || bad "an IPv6 call: $(grep '^dialed' "$S/w/rt6/calls")"

world p12; echo key_mismatch >"$S/w/p12/web/adopt-refuses"
rc=$(rc_of walk root p12 adopt-refused "admin-con's adopt refuses the certificate." < <(printf %s "$DISKS$PAIR"))
want "W7: a refused adopt says so" adopt-refused 1 "$rc" 'does not fit this machine.s key \(key_mismatch\)'
rm -f "$S/w/p12/web/adopt-refuses"
rc=$(rc_of walk root p12 resumed-after-pairing "The walk again, once the refusal is cleared: it goes on after the pairing." </dev/null)
want "W7: a machine paired before goes on after the pairing, asking nothing" resumed-after-pairing 0 "$rc" 'Weaver Web paired this machine before, as the agent first' \
    '^The survey of this machine, /etc/weaver/survey\.json, reached Weaver Web with the pairing\.$' \
    '^In Weaver Web, pick the agent.s model and press "Use this model"\. Pick its cards and press "Use this placement"\. Then press "Build it"\.$' '== Done =='
[ "$(grep -c '^dialed ' "$S/w/p12/calls")" = 1 ] && ok "  and it does not pair again" || bad "a paired-before machine paired again"
[ "$(grep -c '^models_dir = "/mnt/weaver/models"$' "$S/w/p12/root/etc/weaver-web/connectors/first/admin/admin-con.toml")" = 1 ] \
    && ok "  and the config laid on the walk again names models_dir from the record" || bad "models_dir on a resumed walk"
world p13; echo key_mismatch >"$S/w/p13/web/adopt-refuses"
rc=$(rc_of walk root p13 adopt-refused-again "admin-con's adopt refuses the certificate." < <(printf %s "$DISKS$PAIR"))
rm -f "$S/w/p13/web/adopt-refuses"; sed -i 's/^models=.*/models=/' "$S/w/p13/root/var/lib/weaver-setup/directories"
rc=$(rc_of walk root p13 config-no-models-place "The walk again, with no models disk's place on record." < <(printf '\n'))
want "W7: a config is not laid with no models disk's place on record" config-no-models-place 1 "$rc" \
    "^Setup has no models disk.s place on record for the config of admin-con\.$"
[ ! -e "$S/w/p13/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] && ok "  and no config is laid" || bad "a config laid with no models place"

# ---------------------------------------------------------------- W7: the management link
# admin-con's unit (the appliance's part I6) is rendered from deploy/units and tested in
# deploy/test_plans.py. The walk's side: the config it lays where the unit reads it.
grep -qxF 'CONNECTORS=$WEB/connectors' "$ROOT/walk/weaver-setup" && grep -qxF 'WEB=$R/etc/weaver-web' "$ROOT/walk/weaver-setup" \
    && ok "I6: the walk lays admin-con's config under /etc/weaver-web/connectors, where the unit reads it" \
    || bad "I6: the walk's config place for admin-con's unit"
# After the adopt and the management address, admin-con's instance is enabled and started,
# and the walk waits a bounded time for Weaver Web's admission, read from admin-con's own
# line in the journal, for the run standing alone.
U1='weaver-web-admin-con@first.service'
# after WORLD PATTERN: the world's calls after the last one matching PATTERN
after() { awk -v rx="$2" '{ l[NR] = $0 } $0 ~ rx { k = NR } END { for (i = k + 1; i <= NR; i++) print l[i] }' "$S/w/$1/calls"; }
# link_step WORLD: the world's calls after the pairing's start of the link, before the
# agent's step asks Weaver Web, all that follow where it did not. The last of them are
# the short waits of the ask's own start (as), which are no look at the link.
link_step() { awk -v rx="^systemctl restart -- $U1\$" '/^admin-con setup describe / { exit } f { print } $0 ~ rx { f = 1 }' "$S/w/$1/calls"; }
lc=$(before_agent clean | grep -nE "^admin-con adopt |^systemctl |^journalctl " | cut -d' ' -f1-2 | cut -d: -f2 | uniq | tr '\n' '|')
[ "$lc" = "admin-con adopt|systemctl is-enabled|systemctl is-active|systemctl is-enabled|systemctl is-active|systemctl enable|systemctl restart|systemctl show|journalctl -a|systemctl show|" ] \
    && grep -qx "systemctl enable --quiet -- $U1" "$C/calls" && grep -qx "systemctl restart -- $U1" "$C/calls" \
    && grep -qx "systemctl is-active --quiet -- weaver-admin.service" <(before_agent clean) \
    && ok "W7: after the adopt, the weaver-admin service's units are read, then admin-con's instance for the agent is enabled, started again, and its admission read" || bad "W7: the link's calls: $lc"
inv=$(sed -n 1p "$C/units/$U1.runs")
grep -qx "journalctl -a -o cat --no-pager -n 200 _SYSTEMD_INVOCATION_ID=$inv" "$C/calls" \
    && ok "  and the admission is read with -a among the lines of the run standing, by its invocation" || bad "the journal read: $(grep '^journalctl' "$C/calls")"
[ -n "$(link_step clean)" ] && [ -z "$(link_step clean | grep -x 'sleep 1')" ] && ok "  and an admission at the first look waits no more" || bad "an admission at the first look waited"
n1=$(grep -n "^The management link to Weaver Web is up" "$T/clean-pass.txt" | head -n 1 | cut -d: -f1); n2=$(grep -n '^The survey of this machine, /etc/weaver/survey.json, reached' "$T/clean-pass.txt" | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ "$n1" -lt "$n2" ] && ok "  and the link is said up before the survey's line and the end" || bad "the order of the link's line"
world lk1; echo my-agent >"$S/w/lk1/web/agent"
rc=$(rc_of walk root lk1 link-dashed "The agent's name holds a -: its instance is the name as written." < <(printf %s "$DISKS$PAIR"))
# The pairing and the link take the name. The walk refuses it before the model step:
# create-agent.sh takes no - in a name, so the walk ends there with 1.
want "W7: an agent name with a - names its instance as written, and the unit reads the config at the agent's folder" link-dashed 1 "$rc" \
    '^The management link to Weaver Web is up: Weaver Web admitted it\.$' 'as the agent my-agent' \
    '^This machine is paired as the agent my-agent, a name create-agent\.sh does not take, so setup cannot set the agent up\.$'
grep -qx 'systemctl enable --quiet -- weaver-web-admin-con@my-agent.service' "$S/w/lk1/calls" \
    && grep -qx 'systemctl restart -- weaver-web-admin-con@my-agent.service' "$S/w/lk1/calls" && [ -f "$S/w/lk1/root/etc/weaver-web/connectors/my-agent/admin/admin-con.toml" ] \
    && ok "  and the instance is weaver-web-admin-con@my-agent.service" || bad "the instance: $(grep '^systemctl' "$S/w/lk1/calls")"
world lk2; mkdir -p "$S/w/lk2/link"; echo "late 3" >"$S/w/lk2/link/outcome"
rc=$(rc_of walk root lk2 link-late "Weaver Web admits the link at the third look." < <(printf %s "$DISKS$PAIR"))
want "W7: an admission that comes later in the bound is waited for" link-late 0 "$rc" '^The management link to Weaver Web is up: Weaver Web admitted it\.$' '== Done =='
[ "$(link_step lk2 | grep -c '^sleep 1$')" = 2 ] && [ "$(link_step lk2 | grep -c '^systemctl show -p InvocationID --value')" = 4 ] \
    && ok "  and it looks once a second, reading the run standing at each look" || bad "the waits: $(link_step lk2 | tr '\n' '|')"
world lk3; mkdir -p "$S/w/lk3/link"; echo silent >"$S/w/lk3/link/outcome"
rc=$(rc_of walk root lk3 link-silent "Weaver Web never admits the link." < <(printf %s "$DISKS$PAIR"))
want "W7: no admission within the bound is a refusal that says where its reason is" link-silent 1 "$rc" \
    '^Weaver Web did not admit the management link within 30 seconds\.$' \
    "^Its reason is in /var/lib/weaver-setup/link\\.log, and in the journal: journalctl -u '$U1'\\. Type weaver-setup to try again\\.$"
lacks "  and does not say the link is up" link-silent 'is up'
[ "$(after lk3 "^systemctl restart -- $U1\$" | grep -c '^sleep 1$')" = 30 ] && ok "  and the bound is 30 looks a second apart" || bad "the bound: $(after lk3 "^systemctl restart" | grep -c '^sleep')"
L3=$S/w/lk3/root/var/lib/weaver-setup/link.log
grep -q "no admission within 30 seconds. The last lines of $U1:" "$L3" && grep -q 'first (admin): Connection refused (os error 111)' "$L3" \
    && ok "  and link.log keeps the service's own last lines" || bad "link.log: $(cat "$L3" 2>/dev/null)"
[ ! -e "$S/w/lk3/root/var/lib/weaver-setup/paired" ] && [ -e "$S/w/lk3/root/var/lib/weaver-setup/answered" ] \
    && ok "  and the machine is not recorded as paired" || bad "a link never admitted was recorded as paired"
! grep -qE '^(admin-con setup |create-agent |weaver-admin )' "$S/w/lk3/calls" && [ ! -e "$S/w/lk3/root/var/lib/weaver-setup/making" ] \
    && ok "  and a walk that stops before the machine is paired asks nothing about the agent and makes none" || bad "a walk that stopped before the machine was paired asked about the agent or made it"
rm -f "$S/w/lk3/link/outcome"
rc=$(rc_of walk root lk3 link-resumed "The walk again, once Weaver Web admits the link: it does the link's step again." < <(printf '\n'))
want "W7: a walk started again after no admission does the step again" link-resumed 0 "$rc" 'Weaver Web paired this machine before, as the agent first' \
    '^The management link to Weaver Web is up: Weaver Web admitted it\.$' '== Done =='
want "W7: a walk resumed after the pairing makes the agent, after the model's step" link-resumed 0 "$rc" '^== The model ==$' '^== The agent ==$' '^The agent first is set up\.$'
[ "$(grep -c "^systemctl restart -- $U1\$" "$S/w/lk3/calls")" = 2 ] && grep -qx 'agent=first' "$S/w/lk3/root/var/lib/weaver-setup/paired" \
    && ok "  and starts the instance anew, then records the machine as paired" || bad "the resumed link step"
world lk4; mkdir -p "$S/w/lk4/link" "$S/w/lk4/units" "$S/w/lk4/journal"; echo silent >"$S/w/lk4/link/outcome"
echo 0123456789abcdef0123456789abcdef >"$S/w/lk4/units/$U1.runs"
printf '\033[2m2027-01-05T08:00:00.000000Z\033[0m \033[32m INFO\033[0m first (admin): admitted by weaver-web.example:7443, cadence 15s\n' >"$S/w/lk4/journal/0123456789abcdef0123456789abcdef"
rc=$(rc_of walk root lk4 link-earlier-run "An earlier run of the service was admitted, and the one started now is not." < <(printf %s "$DISKS$PAIR"))
want "W7: an admission in an earlier run of the service is not read as this one's" link-earlier-run 1 "$rc" '^Weaver Web did not admit the management link within 30 seconds\.$'
# The bound is a time, not a count of looks. within WORLD: each look's bound ends inside the
# 30 seconds that began at its first look.
within() { awk 'NR == 1 { end = $1 + 30 } $1 + $2 > end { bad = 1 } END { exit bad || !NR }' "$S/w/$1/bounds"; }
world lk8; mkdir -p "$S/w/lk8/link"; echo silent >"$S/w/lk8/link/outcome"; echo 8 >"$S/w/lk8/link/slow"
rc=$(rc_of walk root lk8 link-slow "Weaver Web never admits the link, and each look takes eight seconds." < <(printf %s "$DISKS$PAIR"))
want "W7: slow looks do not stretch the bound" link-slow 1 "$rc" '^Weaver Web did not admit the management link within 30 seconds\.$'
[ "$(after lk8 "^systemctl restart -- $U1\$" | grep -c '^sleep 1$')" -le 2 ] && within lk8 \
    && ok "  and each look is bounded by the time left" || bad "slow looks: $(tr '\n' '|' <"$S/w/lk8/bounds")"
world lk9; mkdir -p "$S/w/lk9/link"; : >"$S/w/lk9/link/restarts"
rc=$(rc_of walk root lk9 link-restarted "The service is started anew between the read of its run and of its lines." < <(printf %s "$DISKS$PAIR"))
want "W7: an admission of a run no longer standing is not taken" link-restarted 1 "$rc" \
    '^Weaver Web did not admit the management link within 30 seconds\.$'
world lk5; mkdir -p "$S/w/lk5/link"; echo yes >"$S/w/lk5/link/enable-refuses"
rc=$(rc_of walk root lk5 link-enable-refused "systemd refuses to enable admin-con's instance." < <(printf %s "$DISKS$PAIR"))
want "W7: an instance that cannot be enabled is refused, saying where its reason is" link-enable-refused 1 "$rc" \
    "^Setup cannot enable the management link's service, $U1\\.$" '^Its reason is in /var/lib/weaver-setup/link\.log\. Type weaver-setup to try again\.$'
grep -q 'Access denied' "$S/w/lk5/root/var/lib/weaver-setup/link.log" && ! grep -q '^systemctl restart' "$S/w/lk5/calls" \
    && ok "  and systemd's reason is in link.log, and nothing is started" || bad "a refused enable"
world lk6; mkdir -p "$S/w/lk6/link"; echo yes >"$S/w/lk6/link/start-refuses"
rc=$(rc_of walk root lk6 link-start-refused "systemd cannot start admin-con's instance." < <(printf %s "$DISKS$PAIR"))
want "W7: an instance that does not start is refused, saying where its reason is" link-start-refused 1 "$rc" \
    "^The management link's service, $U1, did not start\\.$" '^Its reason is in /var/lib/weaver-setup/link\.log\. Type weaver-setup to try again\.$'
grep -q 'control process exited with error code' "$S/w/lk6/root/var/lib/weaver-setup/link.log" && ok "  and systemd's reason is in link.log" || bad "a refused start's reason"
world lk7; rm -f "$S/w/lk7/root/etc/systemd/system/weaver-web-admin-con@.service"
rc=$(rc_of walk root lk7 refused-link-unit-missing "The appliance file lacks admin-con's unit." </dev/null)
want "W1: an appliance file without admin-con's unit does not start" refused-link-unit-missing 2 "$rc" 'It lacks:' "admin-con's unit, /etc/systemd/system/weaver-web-admin-con@\.service"
# ---------------------------------------------------------------- the weaver-admin service
# Laid, enabled and started when the appliance is made. The walk enables a unit that is
# not enabled, starts one that is not running, says each, and leaves one that runs.
world sv1; rm -f "$S/w/sv1/units/weaver-admin.socket.enabled" "$S/w/sv1/units/weaver-admin.service.active"
rc=$(rc_of walk root sv1 service-started "The weaver-admin service's socket is not enabled and the service is not running." < <(printf %s "$DISKS$PAIR"))
want "W7: a unit of the weaver-admin service not enabled is enabled, one not running is started, and each is said" service-started 0 "$rc" \
    "^The weaver-admin service's unit, weaver-admin\.socket, was not enabled\. Setup enabled it, so it starts at every boot\.$" \
    "^The weaver-admin service's unit, weaver-admin\.service, was not running\. Setup started it\.$" \
    '^The weaver-admin service is running\. The management link asks it on /run/weaver-admin\.sock\.$' '== Done =='
lacks "  and a unit that runs is left as it is" service-started "weaver-admin\.socket, was not running"
n1=$(grep -n '^systemctl start -- weaver-admin.service$' "$S/w/sv1/calls" | cut -d: -f1); n2=$(grep -n "^systemctl restart -- $U1\$" "$S/w/sv1/calls" | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ "$n1" -lt "$n2" ] && ok "  and the service starts before admin-con's instance" || bad "the service's start and the link's: $n1 $n2"
world sv2; rm -f "$S/w/sv2/units/weaver-admin.service.active"; mkdir -p "$S/w/sv2/service"; : >"$S/w/sv2/service/start-refuses"
rc=$(rc_of walk root sv2 service-start-refused "systemd cannot start the weaver-admin service." < <(printf %s "$DISKS$PAIR"))
want "W7: a weaver-admin service that does not start is refused, saying where its reason is" service-start-refused 1 "$rc" \
    "^The weaver-admin service's unit, weaver-admin\.service, did not start\.$" \
    "^Its reason is in /var/lib/weaver-setup/service\.log, and in the journal: journalctl -u 'weaver-admin\.service'\. Type weaver-setup to try again\.$"
grep -q 'control process exited with error code' "$S/w/sv2/root/var/lib/weaver-setup/service.log" && ! grep -q "^systemctl restart -- $U1" "$S/w/sv2/calls" \
    && [ ! -e "$S/w/sv2/root/var/lib/weaver-setup/paired" ] \
    && ok "  and systemd's reason is in service.log, the link is not started, and the machine is not recorded as paired" || bad "a refused service start"
world sv5; rm -f "$S/w/sv5/units/weaver-admin.service.active"; mkdir -p "$S/w/sv5/service"; : >"$S/w/sv5/service/exits-at-start"
rc=$(rc_of walk root sv5 service-exits-at-start "The weaver-admin service starts and exits at once: its start answers 0." < <(printf %s "$DISKS$PAIR"))
want "W7: a weaver-admin service that starts and does not stay running is refused, naming the journal" service-exits-at-start 1 "$rc" \
    "^The weaver-admin service's unit, weaver-admin\.service, was not running\. Setup started it\.$" \
    "^The weaver-admin service is not running: weaver-admin\.socket is active, weaver-admin\.service is failed\.$" \
    "^Its reason is in the journal: journalctl -u weaver-admin\.service\. Type weaver-setup to try again\.$"
lacks "  and does not say it runs" service-exits-at-start 'The weaver-admin service is running\.'
grep -qx 'systemctl is-active -- weaver-admin.socket weaver-admin.service' "$S/w/sv5/calls" && ! grep -q "^systemctl restart -- $U1" "$S/w/sv5/calls" \
    && [ ! -e "$S/w/sv5/root/var/lib/weaver-setup/paired" ] \
    && ok "  and both units are read at once, the link is not started, and the machine is not recorded as paired" || bad "a service that exits at start"

world sv3; rm -f "$S/w/sv3/root/etc/systemd/system/weaver-admin.socket"
rc=$(rc_of walk root sv3 refused-service-unit-missing "The appliance file lacks the weaver-admin service's socket unit." </dev/null)
want "W1: an appliance file without the weaver-admin service's unit does not start" refused-service-unit-missing 2 "$rc" 'It lacks:' \
    "the weaver-admin service's unit, /etc/systemd/system/weaver-admin\.socket"
world sv4; sed -i '/^weaver-admin$/d' "$S/w/sv4/accounts"
rc=$(rc_of walk root sv4 refused-service-account-missing "The appliance file lacks the weaver-admin account." </dev/null)
want "W1: an appliance file without the weaver-admin account does not start" refused-service-account-missing 2 "$rc" 'It lacks:' '^  the account weaver-admin$'
# ---------------------------------------------------------------- W7: the config root lays
world cf1; printf 'key = "inline"\n' >"$S/w/cf1/web/adopt-extra"
rc=$(rc_of walk root cf1 refused-config-key-inline "adopt's config carries a key of its own." < <(printf %s "$DISKS$PAIR"))
want "W7: a config adopt wrote with a key of its own is not laid" refused-config-key-inline 1 "$rc" "^The config adopt wrote for admin-con is not one setup lays\.$"
[ ! -e "$S/w/cf1/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] && ok "  and no config is laid" || bad "a config with a key inline was laid"
world cf2; printf 'models_dir = "/elsewhere"\n' >"$S/w/cf2/web/adopt-extra"
rc=$(rc_of walk root cf2 refused-config-models-dir "adopt's config names a models place of its own." < <(printf %s "$DISKS$PAIR"))
want "W7: a config adopt wrote with a models_dir of its own is not laid" refused-config-models-dir 1 "$rc" "^The config adopt wrote for admin-con is not one setup lays\.$"
[ ! -e "$S/w/cf2/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] && ok "  and no config is laid" || bad "a config with its own models_dir was laid"
# The config is read by its parsed TOML names, so a quoted name is the name it quotes, and
# the box facts go at the document's root, so a table it ends with never takes them.
world cf3; printf '"key" = "inline"\n' >"$S/w/cf3/web/adopt-extra"
rc=$(rc_of walk root cf3 refused-config-quoted-name "adopt's config carries a key of its own, its name quoted." < <(printf %s "$DISKS$PAIR"))
want "W7: a config adopt wrote with a quoted key of its own is not laid" refused-config-quoted-name 1 "$rc" "^The config adopt wrote for admin-con is not one setup lays\.$"
[ ! -e "$S/w/cf3/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] && ok "  and no config is laid" || bad "a config with a quoted key was laid"
world cf4; printf '[future]\nwhatever = 1\n' >"$S/w/cf4/web/adopt-extra"
rc=$(rc_of walk root cf4 config-ends-in-table "adopt's config ends with a table of its own." < <(printf %s "$DISKS$PAIR"))
want "W7: a config adopt wrote that ends with a table is laid" config-ends-in-table 0 "$rc" '== Done =='
python3 -I -c 'import sys, tomllib
t = tomllib.load(open(sys.argv[1], "rb"))
sys.exit(not (t.get("local_address") == "192.0.2.10" and t.get("admin_socket") == "/run/weaver-admin.sock"
              and t.get("models_dir") == "/mnt/weaver/models" and t.get("future") == {"whatever": 1}))' \
    "$S/w/cf4/root/etc/weaver-web/connectors/first/admin/admin-con.toml" \
    && ok "  and the three box facts stand at the document's root, the table keeping its own" \
    || bad "the box facts of a config ending in a table: $(cat "$S/w/cf4/root/etc/weaver-web/connectors/first/admin/admin-con.toml" 2>&1 | tr '\n' '|')"
# Root reads the exchange's config by one open that follows no link, and only a regular
# file with one name: a link, a second name of a file elsewhere, or a FIFO is not laid.
for how in link hardlink fifo; do
    world "cx$how"; echo "$how" >"$S/w/cx$how/web/adopt-writes"
    rc=$(rc_of walk root "cx$how" "refused-config-$how" "adopt's config in the exchange is a $how." < <(printf %s "$DISKS$PAIR"))
    want "W7: a config in the exchange that is a $how is not laid" "refused-config-$how" 1 "$rc" \
        "^The config for admin-con in the exchange is not a file adopt wrote, so setup does not use it\.$"
    [ ! -e "$S/w/cx$how/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] \
        && [ -z "$(find "$S/w/cx$how/root/etc/weaver-web/connectors/first/admin" -name '.admin-con.toml.*')" ] \
        && ok "  and no config is laid, and root's own copy is removed" || bad "a config in the exchange that is a $how was laid, or root's copy left"
done
# A config past 64 KiB is not read whole, and not laid.
world cxbig; awk 'BEGIN { for (i = 0; i < 1100; i++) printf "# %060d\n", i }' >"$S/w/cxbig/web/adopt-extra"
rc=$(rc_of walk root cxbig refused-config-big "adopt's config in the exchange is past 64 KiB." < <(printf %s "$DISKS$PAIR"))
want "W7: a config in the exchange past 64 KiB is not laid" refused-config-big 1 "$rc" \
    "^The config for admin-con in the exchange is not a file adopt wrote, so setup does not use it\.$"
grep -q 'admin-con.toml: more than 64 KiB' "$S/w/cxbig/root/var/lib/weaver-setup/adopt.log" \
    && [ ! -e "$S/w/cxbig/root/etc/weaver-web/connectors/first/admin/admin-con.toml" ] \
    && ok "  and the log says why, and no config is laid" || bad "a config past 64 KiB: $(tail -n 2 "$S/w/cxbig/root/var/lib/weaver-setup/adopt.log" 2>&1)"
# ---------------------------------------------------------------- the model, at Confirm
# The model moves at Weaver Web's Confirm, over the live link (the ruling of
# 2026-12-01). The walk neither stops the link nor asks admin-con anything for it: it says
# so, after the link is admitted, and the link stands at its end. The agent's step asks
# setup describe beside the live link, and leaves the link as it is (the operator's ruling
# of 2026-12-25), so its one start is the pairing's.
! grep -qE '^admin-con setup (pull|status|report)' "$C/calls" && ! grep -q "^systemctl stop -- $U1\$" "$C/calls" && [ -f "$C/units/$U1.active" ] \
    && [ "$(before_agent clean | grep -c "^systemctl \(start\|restart\) -- $U1\$")" = 1 ] && [ "$(grep -c "^systemctl \(start\|restart\) -- $U1\$" "$C/calls")" = 1 ] \
    && ok "The model: the walk asks admin-con for no pull, never stops the link, starts it once, before the agent is made, and the link stands at the end" \
    || bad "the model step's calls: $(grep -E "^(admin-con setup|systemctl (stop|start|restart) -- $U1)" "$C/calls" | tr '\n' '|')"
n2=$(grep -n '^== The model ==$' "$T/clean-pass.txt" | cut -d: -f1)
n1=$(awk -v n="$n2" 'NR < n && /^The management link to Weaver Web is up/ { k = NR } END { print k }' "$T/clean-pass.txt")
n3=$(grep -n '^If Weaver Web says the move failed or ended, press "Build it" there again, and it resumes\.$' "$T/clean-pass.txt" | cut -d: -f1)
n4=$(grep -n '^== Done ==$' "$T/clean-pass.txt" | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ -n "$n3" ] && [ -n "$n4" ] && [ "$n1" -lt "$n2" ] && [ "$n2" -lt "$n3" ] && [ "$n3" -lt "$n4" ] \
    && ok "  and the model step comes after the link is admitted, and ends on the button pressed again before Done" || bad "the model step's place: $n1 $n2 $n3 $n4"
lacks "  and asks for no Enter" clean-pass 'press Enter here'
lacks "  and says no pull and no pause of the link" clean-pass 'pauses while the model|Each file.s line|SHA-256 checked'
[ "$(stat -L -c %a "$C/root/mnt/weaver/models")" = 755 ] && grep -qx "$C/root/mnt/weaver/models weaver-admincon" "$C/owners" \
    && ok "  and the models disk stands admin-con's account's, 0755, for the transfer" || bad "the models disk at the end: $(grep models "$C/owners") $(stat -L -c %a "$C/root/mnt/weaver/models")"
want "W9: a paired machine's second run says the model moves at Confirm, after the link" second-run-stop 0 0 \
    '^In Weaver Web, pick the agent.s model and press "Use this model"\. Pick its cards and press "Use this placement"\. Then press "Build it"\.$' '^If Weaver Web says the move failed or ended, press "Build it" there again, and it resumes\.$'
lacks "  and asks for no Enter" second-run-stop 'press Enter here'
world p13; touch "$S/w/p13/survey-fails"
rc=$(rc_of walk root p13 refused-survey "The survey cannot read the machine." < <(printf %s "$DISKS"))
want "W6: a survey that does not finish is refused" refused-survey 1 "$rc" 'The survey of this machine did not finish' 'survey.log'
world p14; echo '# made before' >"$S/w/p14/$EX/admin/admin-con.key"
rc=$(rc_of walk root p14 refused-key-half-made "admin-con's key stands without its request." < <(printf %s "$DISKS"))
want "W7: a key left half made is refused, and says what clears it" refused-key-half-made 1 "$rc" 'The key for admin-con was left half made' 'Remove /etc/weaver-web/pairing/admin/admin-con.key as root'
[ "$(cat "$S/w/p14/$EX/admin/admin-con.key")" = '# made before' ] && ok "  and nothing is removed" || bad "a half-made key was changed"
world p15; sed -i '/weaver-pair/d' "$S/w/p15/accounts"; rm -f "$S/w/p15/root/opt/weaver-web/bin/gate-con"
rc=$(rc_of walk root p15 refused-parts-missing "The appliance file lacks an account and a command the pairing and the loop's install need." </dev/null)
want "W1: an appliance file without the pairing's parts does not start" refused-parts-missing 2 "$rc" 'It lacks:' 'the account weaver-pair' '/opt/weaver-web/bin/gate-con'
lacks "  and nothing runs" refused-parts-missing '== The network =='

# ---------------------------------------------------------------- the agent, at Confirm
# The agent's step (the operator's ruling of 2026-12-22): after the pairing and only then,
# setup describe asked until Confirm stands, its answer checked, create-agent.sh run once
# with --no-schema, the link left as it is, validate asked and shown, and the record made
# written last. No report is sent. Each world below is a paired machine whose link's
# service runs, met by a second run.
agent_world() {
    local w=$S/w/$1 v=$S/w/$1/root/var/lib/weaver-setup
    world "$1"; mkdir -p "$v" "$w/root/etc/weaver-web/connectors/first/admin" "$w/root/mnt/weaver/models" "$w/root/mnt/weaver/state"
    printf 'console=weaver-web.example:7443\nagent=first\nsince=2027-01-05\n' >"$v/paired"
    printf 'state=/mnt/weaver/state\nmodels=/mnt/weaver/models\n' >"$v/directories"
    printf '%s\n' management=192.0.2.10/24 management_card=enp1s0 data=198.51.100.10/24 data_card=enp2s0 layout=separate separable=yes >"$v/planes"
    printf 'certificate = "c"\nkey_file = "/etc/weaver-web/connectors/first/admin/admin-con.key"\nadmin_socket = "/run/weaver-admin.sock"\n' \
        >"$w/root/etc/weaver-web/connectors/first/admin/admin-con.toml"
    link_up "$w" first
}
V=/var/lib/weaver-setup
DESC='{"event":"described","agent":"first","agent_id":"ag-0123456789abcdef","replacement":false,"bytes":0,"ssh_keys":[]'
ARTIFACT=models--ibm-granite--granite-3.3-8b-instruct/snapshots/0123456789abcdef0123456789abcdef01234567/model-bf16.gguf
CHOSEN='"laying":{"tuple":"dt-0123456789abcdef","artifact":"'$ARTIFACT'","sha256":"5555555555555555555555555555555555555555555555555555555555555555","file_type":"bf16","devices":[0],"context_capacity":8192,"turn_context":"continuous"}'
D_NONE="0 $DESC,\"laying\":null}"; D_OK="0 $DESC,$CHOSEN}"
ca_line() { grep '^create-agent ' "$S/w/$1/calls"; }
# asked WORLD: how often the world's Weaver Web was asked, create-agent.sh run, the link
# started, started again or stopped, and validate asked, as "describe create link validate".
# The link runs in every such world, so the third is 0 in each.
asked() {
    echo "$(calls "$1" 'admin-con setup describe ') $(calls "$1" 'create-agent ') $(grep -cE "^systemctl (start|restart|stop) .*-- $U1\$" "$S/w/$1/calls") $(calls "$1" 'weaver-admin ')"
}

# The default: Confirm stands at the first ask, and create-agent.sh makes the agent, as root.
agent_world ag1
rc=$(rc_of walk root ag1 agent-made "Confirm stands, and root runs the walk." WEAVER_ADMIN_CONFIG=/elsewhere/admin WEAVER_STACK_RECORD=/elsewhere/stack </dev/null)
want "The agent: Confirm standing, the agent is made, the link is left as it is, and validate's answer is shown" agent-made 0 "$rc" \
    '^== The agent ==$' '^Once the model is on this machine, setup sets up the agent from what you chose in Weaver Web\.$' \
    '^Weaver Web confirmed the agent.s setup\.$' '^The agent.s folder goes on the state disk, at /mnt/weaver/state\.$' \
    '^Setup runs create-agent\.sh, which makes the agent.s accounts and its folder\. This takes a minute\.$' \
    '^create-agent\.sh ended with 0\. Its last words:$' '^  Made first\.$' \
    '^Weaver Web finds the agent by itself, in about a minute, and then checks its model\.$' \
    '^If its page says that a part failed, press the button there again\.$' \
    '^The agent first is set up\.$' '^Setup runs once on a paired machine, so it stops here\.$'
block "The agent: the weaver-admin service is looked at once create-agent.sh has ended, then the link's words, then validate's answer for a new agent with what it means" agent-made '^  Made first\.$' \
    'The weaver-admin service is running. The management link asks it on /run/weaver-admin.sock.' \
    'Weaver Web finds the agent by itself, in about a minute, and then checks its model.' \
    'If its page says that a part failed, press the button there again.' \
    'Setup asked weaver-admin to validate the agent first. It answers config_invalid, naming loop: the agent has no loop yet.' \
    "A new agent answers so. Its state and its loop come from Weaver Web's pages." 'The agent first is set up.'
lacks "  and no wait for the link follows" agent-made 'Setup waits up to'
[ "$(ca_line ag1)" = "create-agent as=root first --artifact /mnt/weaver/models/$ARTIFACT --sha256 5555555555555555555555555555555555555555555555555555555555555555 --file-type bf16 --devices 0 --context-capacity 8192 --turn-context continuous --no-schema --connector-role operator --apply --root-operator" ] \
    && ok "  and root's walk runs create-agent.sh once, as root, with --root-operator, the confirmed choices and the models disk's place" || bad "create-agent.sh's call: $(ca_line ag1)"
ca_line ag1 | grep -q -- ' --no-schema ' && ! ca_line ag1 | grep -qE -- '--schema|--home-quota' \
    && ok "  and with --no-schema, so the walk lays no state schema" || bad "The agent: create-agent.sh is not given --no-schema alone: $(ca_line ag1)"
grep -qx 'settings of create-agent: WEAVER_ADMIN_CONFIG=unset WEAVER_STACK_RECORD=unset' "$S/w/ag1/calls" \
    && ok "  and root's settings for another base and stack do not reach create-agent.sh" || bad "The agent: create-agent.sh's settings: $(grep '^settings of' "$S/w/ag1/calls")"
grep -qx "admin-con setup describe as=weaver-admincon describe --config $S/w/ag1/root/etc/weaver-web/connectors/first/admin/admin-con.toml" "$S/w/ag1/calls" \
    && grep -qE '^as nobody: python3 -I .*/read-lines.py describe first$' "$S/w/ag1/calls" \
    && ok "  and setup describe is asked as weaver-admincon, on the agent's config, and its answer read as nobody" || bad "The agent: the describe ask: $(grep 'describe' "$S/w/ag1/calls" | tr '\n' '|')"
grep -qx 'weaver-admin as=root validate first stdin=/dev/null WEAVER_ADMIN_CONFIG=unset' "$S/w/ag1/calls" \
    && grep -qE '^as nobody: python3 -I .*/read-lines.py validate$' "$S/w/ag1/calls" \
    && ok "  and validate is asked as root, of the agent, on the base the walk looks at, and its answer read as nobody" \
    || bad "The agent: the validate ask: $(grep -E '^weaver-admin |read-lines.py validate' "$S/w/ag1/calls" | tr '\n' '|')"
o=$(grep -nE "^(admin-con setup describe |create-agent |systemctl (start|restart|stop|enable) |systemctl is-active -- |weaver-admin )" "$S/w/ag1/calls" | cut -d: -f2 | cut -d' ' -f1-2 | tr '\n' '|')
[ "$o" = "systemctl is-active|admin-con setup|create-agent as=root|systemctl is-active|weaver-admin as=root|" ] \
    && ok "  and the order is the ask, create-agent.sh, the look at the service, then validate, each once, and no unit is started or stopped" || bad "The agent: the step's order: $o"
! grep -qE '^admin-con setup (report|pull|status)' "$S/w/ag1/calls" && ok "  and no report is sent, and nothing is pulled" || bad "The agent: a report was sent, or a pull asked"
grep -qx 'confirmed=dt-0123456789abcdef' "$S/w/ag1/root$V/made" && grep -qx 'outcome=made' "$S/w/ag1/root$V/made" && grep -qx 'validate=loop' "$S/w/ag1/root$V/made" \
    && grep -qE '^since=[0-9]{4}-[0-9]{2}-[0-9]{2}$' "$S/w/ag1/root$V/made" && [ ! -e "$S/w/ag1/root$V/making" ] \
    && ok "  and the record made is written last, with the choices' identity, the outcome and validate's answer, and the record making goes" \
    || bad "The agent: the records: $(ls "$S/w/ag1/root$V" | tr '\n' ' ') $(cat "$S/w/ag1/root$V/made" 2>&1 | tr '\n' ' ')"
[ "$(head -n 1 "$S/w/ag1/root/etc/weaver/stack/agent-directory")" = /mnt/weaver/state ] && [ "$(stat -c %a "$S/w/ag1/root/etc/weaver/stack/agent-directory")" = 644 ] \
    && [ -z "$(find "$S/w/ag1/root/etc/weaver/stack" -name '.agent-directory.*')" ] && grep -q "^chown root:root -- $S/w/ag1/root/etc/weaver/stack/.agent-directory" "$S/w/ag1/calls" \
    && ok "  and the stack's agent-directory names the state disk's place, root's, 0644, with no file of its own left" || bad "The agent: agent-directory: $(cat "$S/w/ag1/root/etc/weaver/stack/agent-directory")"
[ "$(cat "$S/w/ag1/root/etc/weaver/stack/models-root")" = /mnt/weaver/models ] && [ "$(stat -c %a "$S/w/ag1/root/etc/weaver/stack/models-root")" = 644 ] \
    && [ -z "$(find "$S/w/ag1/root/etc/weaver/stack" -name '.models-root.*')" ] && grep -q "^chown root:root -- $S/w/ag1/root/etc/weaver/stack/.models-root" "$S/w/ag1/calls" \
    && grep -qx 'stack of create-agent: agent-directory=/mnt/weaver/state models-root=/mnt/weaver/models' "$S/w/ag1/calls" \
    && ok "  and its models-root names the models' place, root's, 0644, and both stand before create-agent.sh runs" || bad "The agent: models-root: $(grep '^stack of' "$S/w/ag1/calls")"
grep -q -- '--- its standard output' "$S/w/ag1/root$V/create-agent.log" && grep -q ' --apply, exit 0$' "$S/w/ag1/root$V/create-agent.log" && grep -qx 'Made first.' "$S/w/ag1/root$V/create-agent.log" \
    && ok "  and create-agent.log keeps the run's arguments, its status and its whole output" || bad "The agent: create-agent.log"
grep -qx 'weaver-admin: first holds no loop' "$S/w/ag1/root$V/validate.log" && ! grep -q 'holds no loop' "$T/agent-made.txt" \
    && ok "  and what weaver-admin wrote on standard error is in validate.log, not on the console" || bad "The agent: validate.log"
sed -i 's/^since=.*/since=2027-01-05/' "$S/w/ag1/root$V/made"; n=$(asked ag1)
rc=$(rc_of walk root ag1 agent-made-again "The walk again, once the agent is set up." </dev/null)
want "The agent: once the agent is set up, a later run says so" agent-made-again 0 "$rc" '^The agent first was set up on 2027-01-05\.$'
lacks "  and shows nothing more of the step" agent-made-again '== The agent =='
[ "$(asked ag1)" = "$n" ] && [ "$n" = "1 1 0 1" ] && ok "  and it neither asks Weaver Web, runs create-agent.sh, starts the link nor asks validate" || bad "The agent: a later run did the step again: $(asked ag1)"

# ---- the agent's tools: asked once, shown back, recorded before create-agent.sh runs
# tools_args WORLD: what create-agent.sh's last call was given for the tools
tools_args() { ca_line "$1" | tail -n 1 | grep -oE -- ' --turn-context continuous.* --no-schema' | sed 's/^ --turn-context continuous//; s/ *--no-schema$//; s/^ //'; }
tools_rec() { grep '^tools=' "$S/w/$1/root$V/$2" 2>/dev/null; }
for row in "both|both|sh,run_python,write_file|--tools sh,run_python,write_file --shell-con|this machine's shell \\(sh\\), and write files and run Python \\(write_file, run_python\\)" \
    "shell|shell|sh|--tools sh|this machine's shell \\(sh\\)" \
    "python|python|run_python,write_file|--tools run_python,write_file --shell-con|write files and run Python \\(write_file, run_python\\)" \
    "none||none||no tools"; do
    IFS='|' read -r n typed rec opts words <<<"$row"
    agent_world "agt-$n"; tool_parts "agt-$n"
    rc=$(rc_of walk root "agt-$n" "agent-tools-$n" "This machine holds every tool's parts, and the person answers ${typed:-with Enter alone}." < <(printf '%s\nyes\n' "$typed"))
    want "The agent's tools: the answer ${typed:-Enter} is shown back, and the agent is made so" "agent-tools-$n" 0 "$rc" \
        '^The agent can only talk, unless you give it tools\. Once it is made, it keeps what you choose here\.$' \
        '^  shell    it may run commands in this machine.s shell$' '^  python   it may write files and run Python programs$' '^  both     it may do both$' \
        "^Type shell, python or both, or press Enter for no tools: $typed\$" "^The agent's tools: $words\.\$" \
        '^Is this right\? Type yes to make the agent so, or no to choose again: yes$' '^The agent first is set up\.$'
    [ "$(tools_args "agt-$n")" = "$opts" ] && [ "$(tools_rec "agt-$n" made)" = "tools=$rec" ] \
        && ok "  and create-agent.sh is given ${opts:-neither option}, and the record made says $rec" || bad "The agent's tools: $n gave [$(tools_args "agt-$n")] and [$(tools_rec "agt-$n" made)]"
done
agent_world agt-again; tool_parts agt-again
rc=$(rc_of walk root agt-again agent-tools-again "The person types a word that is no choice, a slash, Enter where a yes is asked, another word there, then chooses again." \
    < <(printf 'Python3\n/\nboth\n\nmaybe\nno\nshell\nyes\n'))
want "The agent's tools: a word that is no choice is asked again, and no answer stands before a yes" agent-tools-again 0 "$rc" \
    '^That is not one of the choices\.$' '^Enter alone answers nothing here, so nothing is made yet\.$' '^That is not yes or no\.$'
[ "$(grep -c '^That is not one of the choices\.$' "$T/agent-tools-again.txt") $(tools_args agt-again) $(calls agt-again 'create-agent ')" = "2 --tools sh 1" ] \
    && ok "  and the agent is made once, with the answer the yes stood for" || bad "The agent's tools: chosen again gave $(tools_args agt-again)"
# No agent made: a file create-agent.sh sources differs, then create-agent.sh refuses. Each
# next run shows the recorded answer and asks again, and the newest yes is what counts.
making() { tr '\n' '|' <"$S/w/$1/root$V/making" 2>/dev/null; }
agent_world agt-cut; tool_parts agt-cut
seal agt-cut; : >"$S/w/agt-cut/keep-manifest"; echo '# changed' >>"$S/w/agt-cut/root/opt/weaver/deploy/account-drop.sh"
rc=$(rc_of walk root agt-cut agent-tools-cut "The person chooses, and setup stops before it makes the agent." < <(printf 'python\nyes\n'))
want "The agent's tools: a stop between the answer and the making leaves the answer recorded" agent-tools-cut 1 "$rc" '^The agent.s programs are not as this appliance was made'
[ "$(making agt-cut)" = 'tools=run_python,write_file|' ] && [ "$(calls agt-cut 'create-agent ')" = 0 ] \
    && ok "  alone in the record making, and create-agent.sh has not run" || bad "The agent's tools: the record after the stop: $(making agt-cut)"
rm -f "$S/w/agt-cut/keep-manifest"; echo refused >"$S/w/agt-cut/create"
rc=$(rc_of walk_more root agt-cut agent-tools-cut "The walk again: the person asks for both, and create-agent.sh refuses." < <(printf 'both\nyes\n'))
last want "The agent's tools: where no agent was made, the next run shows the recorded answer and asks again" agent-tools-cut 1 "$rc" \
    '^The tools recorded before: write files and run Python \(write_file, run_python\)\. No agent was made with them\.$' \
    '^Type shell, python or both, or press Enter for no tools: both$' '^  REFUSED: --context-capacity 2048'
[ "$(tools_args agt-cut)" = "--tools sh,run_python,write_file --shell-con" ] && [ "$(making agt-cut)" = 'tools=sh,run_python,write_file|' ] \
    && ok "  and the new answer goes to create-agent.sh, and stands alone in the record after its refusal" || bad "The agent's tools: after a refused making: [$(tools_args agt-cut)] $(making agt-cut)"
rc=$(rc_of walk_more root agt-cut agent-tools-cut "The walk again: the console's input ends at the question." </dev/null)
last want "The agent's tools: asked again and not answered, the recorded answer stands" agent-tools-cut 1 "$rc" '^Setup stopped without an answer\.$'
[ "$(making agt-cut)" = 'tools=sh,run_python,write_file|' ] && ok "  as it was" || bad "The agent's tools: asked again with no answer: $(making agt-cut)"
mv "$S/w/agt-cut/root/opt/weaver/bin/weaver-shell-con" "$S/w/agt-cut/shell-con.aside"; rm -f "$S/w/agt-cut/create"
rc=$(rc_of walk_more root agt-cut agent-tools-cut "The walk again: shell-con's program is gone, and the person takes the shell alone." < <(printf 'shell\nyes\n'))
last want "The agent's tools: asked again, a part that is gone is named and its tool not offered, and the agent is made" agent-tools-cut 0 "$rc" \
    "^This machine lacks shell-con's program, so the agent cannot be given Python\.\$" '^Type shell, or press Enter for no tools: shell$' '^The agent first is set up\.$'
[ "$(calls agt-cut 'create-agent ') $(tools_args agt-cut) $(tools_rec agt-cut made)" = "2 --tools sh tools=sh" ] \
    && ok "  with the last answer" || bad "The agent's tools: the last run gave $(tools_args agt-cut)"
agent_world agt-gone; echo tools=sh >"$S/w/agt-gone/root$V/making"
rc=$(rc_of walk root agt-gone agent-tools-gone "The shell is recorded, no agent was made, and the machine now holds no tool's part." </dev/null)
want "The agent's tools: an answer that no part is left for stops the run, and does not turn into none" agent-tools-gone 1 "$rc" \
    "^The tools recorded before: this machine's shell \(sh\)\. No agent was made with them\.\$" '^So no tool that was recorded before can be given\.$'
[ "$(making agt-gone) $(calls agt-gone 'create-agent ')" = 'tools=sh| 0' ] && ok "  and the record stands, and nothing is made" || bad "The agent's tools: with no part left: $(making agt-gone)"
# An agent that may stand: the walk is killed while create-agent.sh runs, before a config
# root stands. The answer is then fixed.
agent_world agt-may; tool_parts agt-may; echo refused0 >"$S/w/agt-may/create"; : >"$S/w/agt-may/create-stops-walk"
rc=$(rc_of walk root agt-may agent-tools-fixed "The person chooses Python, and the walk is killed while create-agent.sh runs, with no config root yet." < <(printf 'python\nyes\n'))
[ "$rc" = 137 ] && [ "$(making agt-may)" = 'tools=run_python,write_file|confirmed=dt-0123456789abcdef|' ] && [ ! -e "$S/w/agt-may/root/etc/weaver/admin/first" ] \
    && ok "The agent's tools: a walk killed while create-agent.sh runs leaves the answer beside the choices' identity" || bad "The agent's tools: the walk killed in the making: exit $rc, $(making agt-may)"
mv "$S/w/agt-may/root/opt/weaver/bin/weaver-shell-con" "$S/w/agt-may/shell-con.aside"; rm -f "$S/w/agt-may/create"
rc=$(rc_of walk_more root agt-may agent-tools-fixed "The walk again: shell-con's program is gone." < <(printf 'shell\nyes\n'))
last want "The agent's tools: a fixed tool whose part is gone stops the run, and is not dropped" agent-tools-fixed 1 "$rc" \
    '^This machine lacks shell-con.s program, which those tools need\.$' '^Make this machine again from an appliance file that holds it\.$'
mv "$S/w/agt-may/shell-con.aside" "$S/w/agt-may/root/opt/weaver/bin/weaver-shell-con"
rc=$(rc_of walk_more root agt-may agent-tools-fixed "The walk again, with another answer typed: the part stands." < <(printf 'both\nyes\n'))
last want "The agent's tools: where an agent may stand, the recorded answer is said and nobody is asked" agent-tools-fixed 0 "$rc" \
    '^An earlier run of setup recorded the agent.s tools: write files and run Python \(write_file, run_python\)\.$' '^The agent first is set up\.$'
last lacks "  and shows no question" agent-tools-fixed 'Is this right|press Enter for no tools|No agent was made with them'
[ "$(calls agt-may 'create-agent ') $(tools_args agt-may) $(tools_rec agt-may made)" = "2 --tools run_python,write_file --shell-con tools=run_python,write_file" ] \
    && ok "  and the agent is made with it" || bad "The agent's tools: a fixed answer gave $(tools_args agt-may)"
agent_world agt-down; tool_parts agt-down; printf 'tools=sh\nconfirmed=dt-0123456789abcdef\nexit=0\noutcome=made\n' >"$S/w/agt-down/root$V/making"
rc=$(rc_of walk root agt-down agent-tools-down "The agent was made with the shell, and its config root is gone." < <(printf 'both\nyes\n'))
want "The agent's tools: an agent that stood keeps its answer where it is made again" agent-tools-down 0 "$rc" "^An earlier run of setup recorded the agent's tools: this machine's shell \(sh\)\.\$"
[ "$(tools_args agt-down)" = '--tools sh' ] && ok "  and create-agent.sh is given it" || bad "The agent's tools: an agent made again was given $(tools_args agt-down)"
# An answer cut short, and a config root made by hand after one, are neither recorded nor
# taken for a making.
agent_world agt-eof; tool_parts agt-eof
rc=$(rc_of walk root agt-eof agent-tools-unanswered "The person chooses, and the console's input ends before the yes." < <(printf 'both\n'))
want "The agent's tools: an answer with no yes after it is not recorded" agent-tools-unanswered 1 "$rc" '^Setup stopped without an answer\.$'
[ ! -e "$S/w/agt-eof/root$V/making" ] && ok "  so the next run asks" || bad "The agent's tools: recorded without a yes: $(cat "$S/w/agt-eof/root$V/making")"
echo tools=sh >"$S/w/agt-eof/root$V/making"; mkdir -p "$S/w/agt-eof/root/etc/weaver/admin/first"
rc=$(rc_of walk_more root agt-eof agent-tools-unanswered "The walk again: the tools are recorded, and a config root was made by hand." </dev/null)
last want "The agent's tools: a config root met with the answer alone recorded is refused" agent-tools-unanswered 1 "$rc" '^The agent.s config root, /etc/weaver/admin/first, stood before this run'
last lacks "  and create-agent.sh is not said to have run" agent-tools-unanswered 'stopped while create-agent'
# A record of a making from before the question: its agent had no tools, and gets none.
agent_world agt-old; tool_parts agt-old; echo confirmed=dt-0123456789abcdef >"$S/w/agt-old/root$V/making"
rc=$(rc_of walk root agt-old agent-tools-old "An earlier setup, which asked for no tools, stopped before the agent was made." < <(printf 'both\nyes\n'))
want "The agent's tools: a record of the making from before the question counts as no tools" agent-tools-old 0 "$rc" '^An earlier setup, which gave no agent tools, began to make this one\. It gets no tools\.$'
lacks "  and nothing is asked" agent-tools-old 'press Enter for no tools'
[ -z "$(tools_args agt-old)" ] && [ "$(tools_rec agt-old made)" = tools=none ] && ok "  and create-agent.sh is given neither option" || bad "The agent's tools: an old record gave $(tools_args agt-old)"
agent_world agt-bad; tool_parts agt-bad; echo tools=sh,curl >"$S/w/agt-bad/root$V/making"
rc=$(rc_of walk root agt-bad agent-tools-bad "The record names a tool setup never offers." </dev/null)
want "The agent's tools: a recorded value setup never writes stops the run" agent-tools-bad 1 "$rc" '^Setup cannot read which tools its record gives this agent\.$'
# A missing part: named before the question, and its tool not offered, each part alone.
for row in "shell-binary|opt/weaver/bin/brush|the shell's program, with its list of commands|shell|python" "applets|opt/weaver/bin/brush.applets|the shell's program, with its list of commands|shell|python" \
    "shell-key|etc/weaver/stack/shell-binary|the shell's program, with its list of commands|shell|python" \
    "shell-con|opt/weaver/bin/weaver-shell-con|shell-con's program|python|shell" "shell-con-key|etc/weaver/stack/shell-con-binary|shell-con's program|python|shell" \
    "manifest|opt/weaver/lib/weaver-shell-con-python.manifest|shell-con's Python|python|shell" "python|opt/weaver/lib/weaver-shell-con-python/bin/python3.10|shell-con's Python|python|shell" \
    "python-key|etc/weaver/stack/python-interpreter|shell-con's Python|python|shell"; do
    IFS='|' read -r n part words gone left <<<"$row"; c=agent-tools-lack-$gone
    agent_world "agl-$n"; tool_parts "agl-$n"; rm -- "$S/w/agl-$n/root/$part"
    runs=walk; [ ! -f "$T/$c.txt" ] || [ ! "$T/$c.txt" -nt "$S/started" ] || runs=walk_more
    rc=$(rc_of "$runs" root "agl-$n" "$c" "This machine lacks /$part, and the person asks for both, then $gone, then $left." < <(printf 'both\n%s\n%s\nyes\n' "$gone" "$left"))
    [ "$gone" = shell ] && g="the shell" || g=Python
    last want "The agent's tools: without /$part the machine's lack is named" "$c" 0 "$rc" "^This machine lacks $words, so the agent cannot be given $g\.\$" "^Type $left, or press Enter for no tools: $left\$"
    last lacks "  and its tool is not offered" "$c" "^  ($gone|both) "
    [ "$(grep -c 'That is not one of the choices' "$S/last/$c.txt")" = 2 ] && { [ "$left" = shell ] && w="--tools sh" || w="--tools run_python,write_file --shell-con"; [ "$(tools_args "agl-$n")" = "$w" ]; } \
        && ok "  nor taken when typed, and the other one is" || bad "The agent's tools: without /$part: $(tools_args "agl-$n")"
done
agent_world agl-link; tool_parts agl-link; f=$S/w/agl-link/root/opt/weaver/bin/weaver-shell-con; mv "$f" "$f.real"; ln -s weaver-shell-con.real "$f"
rc=$(rc_of walk_more root agl-link agent-tools-lack-python "A link stands where shell-con's program does, and the person presses Enter." < <(printf '\nyes\n'))
last want "The agent's tools: a link in a part's place is no part" agent-tools-lack-python 0 "$rc" "^This machine lacks shell-con's program, so the agent cannot be given Python\\.\$"
lacks "The agent's tools: a machine with no part of any tool asks nothing" agent-made 'press Enter for no tools|Is this right'
want "  and says what it lacks, and that the agent is made with none" agent-made 0 0 "^This machine lacks the shell's program, with its list of commands, so the agent cannot be given the shell\.\$" \
    "^This machine lacks shell-con's program, so the agent cannot be given Python\.\$" '^The agent is made with no tools\.$'
[ "$(tools_rec ag1 made)" = tools=none ] && ok "  and the record made says so" || bad "The agent's tools: the record made of a machine with no parts: $(tools_rec ag1 made)"

# Through sudo, create-agent.sh runs as the person, without --root-operator.
agent_world ag2; printf '%s\n' '0 {"kind":"validated"}' >"$S/w/ag2/validate"
rc=$(rc_of walk sudo ag2 agent-sudo "sudo weaver-setup by weaver, and validate answers validated." SUDO_USER=weaver SUDO_TTY=/dev/tty1 </dev/null)
want "The agent: through sudo, create-agent.sh runs as the person, who is told so" agent-sudo 0 "$rc" \
    '^create-agent\.sh runs as weaver, and asks for that account.s password through sudo where sudo needs it\.$' '^The agent first is set up\.$'
ca_line ag2 | grep -q '^create-agent as=weaver first ' && ! ca_line ag2 | grep -q -- '--root-operator' && ca_line ag2 | grep -q -- ' --no-schema --connector-role operator --apply$' \
    && grep -qx 'as weaver: create-agent.sh first --artifact /mnt/weaver/models/'"$ARTIFACT"' --sha256 5555555555555555555555555555555555555555555555555555555555555555 --file-type bf16 --devices 0 --context-capacity 8192 --turn-context continuous --no-schema --connector-role operator --apply' "$S/w/ag2/calls" \
    && ok "  and without --root-operator, with --no-schema" || bad "create-agent.sh through sudo: $(ca_line ag2)"
grep -qx 'weaver-admin as=root validate first stdin=/dev/null WEAVER_ADMIN_CONFIG=unset' "$S/w/ag2/calls" && ok "  and validate is still asked as root" || bad "The agent: validate through sudo: $(grep '^weaver-admin ' "$S/w/ag2/calls")"
# validate's answer once Weaver Web's pages have brought a loop and the state
want "The agent: an agent that validates is shown so" agent-sudo 0 "$rc" \
    '^Setup asked weaver-admin to validate the agent first\. It answers validated, so the agent can be loaded\.$' '^The agent first is set up\.$'

# Under ask, the checks of the network and the card come before the step, which may wait or stop.
# Here the confirmed choices hold an adapter, whose four reach create-agent.sh as its options
# take them, and validate answers as for an agent with a loop and no state schema.
agent_world ag-ask; printf '%s\n' '1 {"kind":"config_invalid","field":"state-schema"}' >"$S/w/ag-ask/validate"
printf '%s\n' "0 $DESC,${CHOSEN%\}},\"adapter\":{\"artifact\":\"models--ibm-granite--granite-lora/snapshots/89abcdef0123456789abcdef0123456789abcdef/adapter.safetensors\",\"sha256\":\"6666666666666666666666666666666666666666666666666666666666666666\",\"base_blake3\":\"7777777777777777777777777777777777777777777777777777777777777777\",\"scale\":1}}}" >"$S/w/ag-ask/web/describe"
rc=$(rc_of walk ask ag-ask agent-ask "SECOND_RUN=ask on a paired machine whose agent is not made: its choices hold an adapter, and validate names the state schema." </dev/null)
want "The agent: under ask, the agent is made after the checks" agent-ask 0 "$rc" '^The agent first is set up\.$' '^Nothing else changes on a paired machine in this version of setup\.$'
n1=$(grep -n '^The network and the card are as setup needs them\.$' "$T/agent-ask.txt" | cut -d: -f1); n2=$(grep -n '^== The agent ==$' "$T/agent-ask.txt" | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ "$n1" -lt "$n2" ] && ok "  and the network and the card are checked before the agent's step waits" || bad "The agent: under ask, the step's place: $n1 $n2"
ca_line ag-ask | grep -q -- ' --turn-context continuous --adapter /mnt/weaver/models/models--ibm-granite--granite-lora/snapshots/89abcdef0123456789abcdef0123456789abcdef/adapter.safetensors --adapter-sha256 6666666666666666666666666666666666666666666666666666666666666666 --base-blake3 7777777777777777777777777777777777777777777777777777777777777777 --adapter-scale 1.0 --no-schema ' \
    && ok "  and the adapter's four options follow the base's, under the models disk's place" || bad "The agent: the adapter's options: $(ca_line ag-ask)"
want "The agent: an agent with a loop and no state schema is shown so, and the walk goes on" agent-ask 0 "$rc" \
    '^Setup asked weaver-admin to validate the agent first\. It answers config_invalid, naming state-schema: the agent has no state schema yet\.$' \
    '^An agent with a loop and no state answers so\. Its state comes from Weaver Web.s pages\.$' '^The agent first is set up\.$'
grep -qx 'validate=state-schema' "$S/w/ag-ask/root$V/made" && ok "  and the record keeps that answer" || bad "The agent: the record of validate's answer"

# Waiting for Confirm: an answer with no choices, an ask Weaver Web does not answer and a
# busy refusal are each waited on, then the choices come, at the person's Enter. The
# console's input is a pipe here, which neither create-agent.sh nor weaver-admin reads.
agent_world ag3; printf '%s\n' "$D_NONE" "$D_NONE" '3 {"event":"unreachable"}' '4 {"event":"refused","reason":"busy"}' "$D_OK" >"$S/w/ag3/web/describe"
rc=$(rc_of walk root ag3 agent-wait "Weaver Web has no choices at two asks, does not answer one, is busy at one, and has them at the fifth." < <(printf '\n\n\n\ntyped at the console\n'))
want "The agent: before Confirm the walk says so and asks again" agent-wait 0 "$rc" \
    '^The agent.s model is not in place yet\. Setup asks again every 15 seconds, or at once when you press Enter\.$' '^The agent first is set up\.$'
[ "$(calls ag3 'admin-con setup describe ')" = 5 ] && [ "$(grep -c '^The agent.s model is not in place yet' "$T/agent-wait.txt")" = 1 ] \
    && ok "  and asks five times, and says once that it waits for Confirm" || bad "The agent: the asks while waiting: $(calls ag3 'admin-con setup describe ')"
want "The agent: an ask Weaver Web does not answer is asked again" agent-wait 0 "$rc" \
    '^Weaver Web did not answer\. Setup asks again every 15 seconds, or at once when you press Enter\.$'
want "The agent: a busy answer is waited on" agent-wait 0 "$rc" \
    '^Weaver Web is answering another question about this setup\. Setup asks again every 15 seconds, or at once when you press Enter\.$'
n1=$(grep -n '^admin-con setup describe ' "$S/w/ag3/calls" | tail -n 1 | cut -d: -f1); n2=$(grep -n '^create-agent ' "$S/w/ag3/calls" | cut -d: -f1)
[ -n "$n1" ] && [ -n "$n2" ] && [ "$n1" -lt "$n2" ] && ok "  and create-agent.sh runs only after the answer that holds the choices" || bad "The agent: create-agent.sh ran before Confirm stood: $n1 $n2"
[ "$(cat "$S/w/ag3/create-stdin" 2>&1)" = /dev/null ] && ok "The agent: create-agent.sh reads /dev/null, never the console" || bad "The agent: create-agent.sh's standard input: $(cat "$S/w/ag3/create-stdin" 2>&1)"
grep -qx 'weaver-admin as=root validate first stdin=/dev/null WEAVER_ADMIN_CONFIG=unset' "$S/w/ag3/calls" && ok "  and weaver-admin reads /dev/null too" || bad "The agent: weaver-admin's standard input: $(grep '^weaver-admin ' "$S/w/ag3/calls")"
# The store that cannot be read is waited on as busy is, 20 answers in a row at most, and an
# answer between two of them starts the count anew.
D_STORE='4 {"event":"refused","reason":"store_unavailable"}'
agent_world ag-store; { for i in $(seq 19); do printf '%s\n' "$D_STORE"; done; printf '%s\n' "$D_NONE" "$D_STORE" "$D_OK"; } >"$S/w/ag-store/web/describe"
rc=$(rc_of walk root ag-store agent-store "Weaver Web's store cannot be read at 19 asks, then at one more after another answer, then the choices come." < <(for i in $(seq 21); do printf '\n'; done))
want "The agent: a store that cannot be read is asked again" agent-store 0 "$rc" \
    '^Weaver Web cannot read its own records at this moment\. Setup asks again every 15 seconds, or at once when you press Enter\.$' '^The agent first is set up\.$'
[ "$(calls ag-store 'admin-con setup describe ')" = 22 ] && [ "$(grep -c '^Weaver Web cannot read its own records' "$T/agent-store.txt")" = 2 ] \
    && ok "  and it is said once for each run of them" || bad "The agent: the asks over a store that cannot be read: $(calls ag-store 'admin-con setup describe ')"
agent_world ag-never; for i in $(seq 25); do printf '%s\n' "$D_STORE"; done >"$S/w/ag-never/web/describe"
rc=$(rc_of walk root ag-never agent-store-ends "Weaver Web's store cannot be read at any ask." < <(for i in $(seq 25); do printf '\n'; done))
want "The agent: a store that is never read stops the walk" agent-store-ends 1 "$rc" '^Weaver Web could not read its own records, 20 times in a row\.$' \
    '^Setup changed nothing at this step\. Its reason is in /var/lib/weaver-setup/describe\.log\. Wait a few minutes, then type weaver-setup to ask again\.$'
[ "$(asked ag-never)" = "20 0 0 0" ] && [ ! -e "$S/w/ag-never/root$V/making" ] && [ ! -e "$S/w/ag-never/root/etc/weaver/admin" ] \
    && ok "  and it is asked 20 times, and nothing is made, started or recorded" || bad "The agent: a store never read: $(asked ag-never)"
agent_world ag4; printf '%s\n' "$D_NONE" >"$S/w/ag4/web/describe"
rc=$(rc_of walk root ag4 agent-wait-ends "No Confirm, and the console's input ends." </dev/null)
want "The agent: a wait whose input ends stops, and says how to wait again" agent-wait-ends 1 "$rc" '^Setup stopped waiting for the agent.s model\.$' '^Type weaver-setup to wait again\.$'
[ "$(asked ag4)" = "1 0 0 0" ] && [ ! -e "$S/w/ag4/root$V/making" ] && [ ! -e "$S/w/ag4/root$V/made" ] && [ ! -e "$S/w/ag4/root/etc/weaver/admin" ] \
    && ok "  and nothing is made, started or recorded" || bad "The agent: a wait that ended made or recorded: $(asked ag4)"
agent_world ag6; printf '%s\n' "0 ${DESC/\"first\"/\"second\"},$CHOSEN}" >"$S/w/ag6/web/describe"
rc=$(rc_of walk root ag6 agent-other "Weaver Web answers for another agent." </dev/null)
want "The agent: an answer for another agent stops the walk" agent-other 1 "$rc" '^Weaver Web answered for another agent, not first\.$' \
    '^Its answer is in /var/lib/weaver-setup/describe\.log\. Make this machine again from the appliance file, and pair it again\.$'
agent_world ag7; printf '%s\n' '4 {"event":"refused","reason":"already_connected"}' "$D_OK" >"$S/w/ag7/web/describe"
rc=$(rc_of walk root ag7 agent-ask-refused "Weaver Web refuses the ask while the link stands." < <(printf '\n'))
want "The agent: a refused ask stops the walk, naming the reason" agent-ask-refused 1 "$rc" \
    '^Weaver Web would not say how to set up the agent: it refused the question \(already_connected\)\.$' \
    '^Its reason is in /var/lib/weaver-setup/describe\.log\. Type weaver-setup to try again\.$'
agent_world ag19; printf '%s\n' "0 ${DESC},$CHOSEN,\"laying\":null}" >"$S/w/ag19/web/describe"
rc=$(rc_of walk root ag19 agent-unreadable "Weaver Web's answer names its choices twice." </dev/null)
want "The agent: an answer outside the grammar stops the walk" agent-unreadable 1 "$rc" '^Setup cannot read what Weaver Web said about the agent\.$' \
    '^Its reason is in /var/lib/weaver-setup/describe\.log\. Type weaver-setup to try again\.$'
grep -qx 'read-lines: fault in describe: Bad' "$S/w/ag19/root$V/describe.log" && ok "  and describe.log names the fault" || bad "The agent: describe.log on an unreadable answer"
for w in ag6 ag7 ag19; do [ "$(asked "$w")" = "1 0 0 0" ] && [ ! -e "$S/w/$w/root$V/making" ] || break; w=; done
[ -z "$w" ] && ok "The agent: an answer the walk stops on is asked once, and nothing is made, started or recorded" || bad "The agent: the world $w went on after an answer that stops the walk: $(asked "$w")"

# Choices create-agent.sh cannot take: the walk stops before it runs.
agent_world ag8; printf '%s\n' "0 $DESC,${CHOSEN/\"file_type\":\"bf16\"/\"file_type\":null}}" >"$S/w/ag8/web/describe"
rc=$(rc_of walk root ag8 agent-unusable "The confirmed choices name no file type." </dev/null)
want "The agent: confirmed choices with no file type stop the walk, which says to make a new setup" agent-unusable 1 "$rc" \
    '^The confirmed choices name no file type that create-agent\.sh takes, so the agent cannot be set up from them\.$' '^Make a new setup in Weaver Web, then type weaver-setup\.$'
printf '%s\n' "0 $DESC,${CHOSEN/snapshots\/0123456789abcdef0123456789abcdef01234567\/model-bf16.gguf/snapshots\/0123456789abcdef0123456789abcdef01234567\/..\/model-bf16.gguf}}" >"$S/w/ag8/web/describe"
rc=$(rc_of walk_more root ag8 agent-unusable "The walk again: the confirmed model's path climbs out of its snapshot." </dev/null)
want "The agent: a model's path that climbs out of its snapshot stops the walk" agent-unusable 1 "$rc" \
    '^The confirmed model.s path is not one setup passes to create-agent\.sh, so the agent cannot be set up from it\.$'
printf '%s\n' "0 $DESC,${CHOSEN/\"devices\":\[0\]/\"devices\":[0,-1]}}" >"$S/w/ag8/web/describe"
rc=$(rc_of walk_more root ag8 agent-unusable "The walk again: the confirmed devices hold a negative ordinal." </dev/null)
want "The agent: a value create-agent.sh does not take stops the walk, naming its member" agent-unusable 1 "$rc" \
    '^The confirmed choices hold a value that create-agent\.sh does not take, in devices\.$'
[ "$(asked ag8)" = "3 0 0 0" ] && [ ! -e "$S/w/ag8/root$V/making" ] && [ ! -e "$S/w/ag8/root/etc/weaver/admin" ] \
    && ok "  and in none of the three is create-agent.sh run or anything recorded" || bad "The agent: unusable choices reached create-agent.sh: $(asked ag8)"

# The reader and create-agent.sh judge each confirmed value alike: the reader's answer for
# the value beside the real create-agent.sh's, run without --apply where no stack stands,
# so it judges its options, makes nothing and stops at the stack's list. Every value here
# is taken by both or refused by both, the reader naming its member and the script its
# option. The walk's own narrower bounds (64 digests, 64 devices, an artifact's spelling)
# are not among them.
held=$(env -i PATH="$TRIP/bin:/usr/bin:/bin" HOME="$S" USER=weaver LANG=C.UTF-8 WEAVER_STACK_RECORD="$S/no-stack" WEAVER_ADMIN_CONFIG="$S/no-admin" \
    python3 -I - "$DEPLOY/create-agent.sh" "$ROOT/walk/read-lines.py" "$DESC" 2>&1 <<'HOLDEOF'
import decimal, json, subprocess, sys
script, reader, desc = sys.argv[1:]
five = "5" * 64
base = {"tuple": "dt-0123456789abcdef", "sha256": five, "file_type": "bf16", "devices": [0], "context_capacity": 8192,
        "turn_context": "continuous", "artifact": "models--o--n/snapshots/" + "0" * 40 + "/m.gguf"}
adapter = {"artifact": "models--o--n/snapshots/" + "0" * 40 + "/a", "sha256": five, "base_blake3": five, "scale": 1}
option = {"sha256": "--sha256", "file_type": "--file-type", "devices": "--devices", "context_capacity": "--context-capacity",
          "turn_context": "--turn-context", "scale": "--adapter-scale", "adapter sha256": "--adapter-sha256", "base_blake3": "--base-blake3"}
most = 3.4028234663852886e38
digests = [five, five[:-1], five + "5", "A" * 64, "g" * 64, "", None]
values = {
    "scale": [0, 0.0, -0.0, 1, 0.7, 1e-7, 5e-324, 2 ** 63, most, 3.402823466385289e38, 3.5e38, 1e39, 10 ** 400, -0.7, -1, -5e-324],
    "devices": [[0], [0, 1], [1, 0], [0, 0], [1, 0, 1], [], [-1], [0.5], [2 ** 31 - 1], [2 ** 31], [2 ** 32 - 1], [2 ** 32]],
    "context_capacity": [4096, 4095, 4097, 1, 0, -4096, 8192.5, 2 ** 32 - 1, 2 ** 32, None],
    "turn_context": ["continuous", "independent", "Continuous", "none", ""],
    "file_type": ["bf16", "f16", "q8_0", "BF16", "f32", "", None],
    "sha256": digests + [[five], [five, "6" * 64], [five, five], [five, ""], ["", five], []],
    "adapter sha256": digests, "base_blake3": digests,
}
def text(v):
    if v is None: return ""
    if isinstance(v, list): return ",".join(text(x) for x in v)
    if isinstance(v, float):
        t = format(decimal.Decimal(repr(v)), "f")
        return t if "." in t else t + ".0"
    return str(v)
def flags(lay):
    out = [script, "first", "--artifact", "/m/" + lay["artifact"], "--no-schema"]
    for k in ("sha256", "file_type", "devices", "context_capacity", "turn_context"):
        out += [option[k], text(lay[k])]
    ad = lay.get("adapter")
    if ad:
        # A whole number reaches the script with a point, as the reader writes it.
        out += ["--adapter", "/m/" + ad["artifact"], "--adapter-sha256", text(ad["sha256"]), "--base-blake3", text(ad["base_blake3"]),
                "--adapter-scale", text(ad["scale"]) + ("" if isinstance(ad["scale"], float) else ".0")]
    return out
for member, tried in values.items():
    wrong = []
    for v in tried:
        lay = dict(base)
        if member in ("scale", "adapter sha256", "base_blake3"): lay["adapter"] = dict(adapter, **{member.split()[-1]: v})
        else: lay[member] = v
        line = desc + ',"laying":' + json.dumps(lay) + "}\nexit 0\n"
        said = subprocess.run(["python3", "-I", reader, "describe", "first"], input=line, capture_output=True, text=True).stdout.split()
        ran = subprocess.run(flags(lay), stdin=subprocess.DEVNULL, capture_output=True, text=True)
        told = (ran.stdout + ran.stderr).strip()
        named = "adapter" if "adapter" in lay else member
        r = "taken" if said[:1] == ["confirmed"] else "refused" if said[:1] == ["unusable"] and said[2:] == [named] else "unread: %s" % said
        if "no stack record at" in told: c = "taken"
        elif told.startswith("REFUSED:") and (option[member] in told or (text(v) == "" and "missing: " + option[member] in told)): c = "refused"
        elif member == "scale" and told.startswith("REFUSED:") and "--adapter-scale" in told: c = "refused"
        else: c = "unread: %s" % told[:200]
        if r != c or r.startswith("unread"): wrong.append("%s (reader %s, create-agent.sh %s)" % (json.dumps(v)[:60], r, c))
    if wrong: print("bad the reader and create-agent.sh part on %s: %s" % (member, "; ".join(wrong)))
    else: print("ok the reader and create-agent.sh judge %s alike, over %d values" % (member, len(tried)))
print("ok every member was judged by both")
HOLDEOF
)
while read -r how what; do
    case $how in ok) ok "The agent: $what" ;; *) bad "The agent: $what" ;; esac
done <<<"$held"
[ "$(grep -c '^ok ' <<<"$held")" = 9 ] || bad "The agent: the two judgments did not run to their end"

# A name the pairing admits and create-agent.sh does not take: refused before Weaver Web is
# asked, so it never reaches create-agent.sh's command line.
agent_world agn; sed -i 's/^agent=first$/agent=Agent1/' "$S/w/agn/root$V/paired"; link_up "$S/w/agn" Agent1
rc=$(rc_of walk root agn agent-name "The machine is paired under a name create-agent.sh does not take." </dev/null)
want "The agent: a paired name create-agent.sh does not take stops the walk before Weaver Web is asked" agent-name 1 "$rc" \
    '^This machine is paired as the agent Agent1, a name create-agent\.sh does not take, so setup cannot set the agent up\.$' \
    '^It takes 2 to 16 lowercase letters and digits that begin with a letter, and no reserved word\. Make this machine again from the appliance file, and pair it under such a name\.$'
sed -i 's/^agent=Agent1$/agent=admin1/' "$S/w/agn/root$V/paired"; link_up "$S/w/agn" admin1
rc=$(rc_of walk_more root agn agent-name "The walk again: the machine is paired under a reserved word." </dev/null)
want "The agent: a paired name that is a reserved word stops the walk as well" agent-name 1 "$rc" \
    '^This machine is paired as the agent admin1, a name create-agent\.sh does not take, so setup cannot set the agent up\.$'
sed -i 's/^agent=admin1$/agent=pair/' "$S/w/agn/root$V/paired"; : >"$S/w/agn/units/${U1/first/pair}.enabled"; : >"$S/w/agn/units/${U1/first/pair}.active"
rc=$(rc_of walk_more root agn agent-name "The walk again: the machine is paired under the name of the pairing's own account." </dev/null)
want "The agent: a paired name whose account is the pairing's own stops the walk as well" agent-name 1 "$rc" \
    '^This machine is paired as the agent pair, a name create-agent\.sh does not take, so setup cannot set the agent up\.$'
lacks "  and the operator is not told to press the button that would start the model's move" agent-name '== The model ==|Build it|== The agent =='
[ "$(calls agn 'admin-con setup describe ') $(calls agn 'create-agent ') $(calls agn 'weaver-admin ')" = "0 0 0" ] && [ ! -e "$S/w/agn/root$V/making" ] \
    && ok "  and neither asks Weaver Web nor runs create-agent.sh" || bad "The agent: a name create-agent.sh does not take went on: $(grep -c . "$S/w/agn/calls") calls"

# The files the step runs with privilege are compared with the appliance's record again in
# every run, just before they run: the start check compares them in a first run alone.
# The world keeps the MANIFEST of the files as they were made.
agent_world agf; seal agf; touch "$S/w/agf/keep-manifest"; cp "$S/w/agf/root/opt/weaver/deploy/account-drop.sh" "$S/agf-part"; echo "changed" >>"$S/w/agf/root/opt/weaver/deploy/account-drop.sh"
before=$(cat "$S/w/agf/root/etc/weaver/stack/agent-directory")
rc=$(rc_of walk root agf agent-files-differ "On a paired machine, a file create-agent.sh sources differs from the appliance's record." </dev/null)
want "The agent: a file of create-agent.sh's that differs stops a second run before create-agent.sh" agent-files-differ 1 "$rc" \
    '^Weaver Web confirmed the agent.s setup\.$' '^The agent.s programs are not as this appliance was made, so setup does not run them\.$' \
    '^Each file is named in /var/lib/weaver-setup/files\.log\. Make this machine again from the appliance file\.$'
[ "$(asked agf)" = "1 0 0 0" ] && [ "$(cat "$S/w/agf/root$V/making")" = tools=none ] && [ "$(cat "$S/w/agf/root/etc/weaver/stack/agent-directory")" = "$before" ] \
    && grep -qx 'differs /opt/weaver/deploy/account-drop.sh' "$S/w/agf/root$V/files.log" \
    && ok "  and create-agent.sh is not run, nothing is written for the agent, and files.log names the file" || bad "The agent: a differing file of create-agent.sh's: $(asked agf) $(tail -n 3 "$S/w/agf/root$V/files.log" | tr '\n' '|')"
# The same before validate, in a run that goes on after the agent was made.
cp "$S/agf-part" "$S/w/agf/root/opt/weaver/deploy/account-drop.sh"; echo "changed" >>"$S/w/agf/root/opt/weaver/bin/weaver-admin"
mkdir -p "$S/w/agf/root/etc/weaver/admin/first"; printf 'confirmed=dt-0123456789abcdef\nexit=0\noutcome=made\n' >"$S/w/agf/root$V/making"
rc=$(rc_of walk_more root agf agent-files-differ "The walk again, after the agent was made: weaver-admin differs from the appliance's record." </dev/null)
want "The agent: a weaver-admin that differs stops a run that goes on at validate" agent-files-differ 1 "$rc" '^Setup made the agent first before, and stopped before its last step\. Setup goes on from there\.$'
[ "$(grep -c "^The agent.s programs are not as this appliance was made" "$T/agent-files-differ.txt")" = 2 ] && [ "$(asked agf)" = "1 0 0 0" ] && [ ! -e "$S/w/agf/root$V/made" ] \
    && grep -qx 'differs /opt/weaver/bin/weaver-admin' "$S/w/agf/root$V/files.log" \
    && ok "  and weaver-admin is not run, and the agent is not recorded as made" || bad "The agent: a differing weaver-admin: $(asked agf) $(tail -n 3 "$S/w/agf/root$V/files.log" | tr '\n' '|')"
# The record itself cut short: no run of the walk can mend it, so the walk does not say to
# type it again.
printf 'cut short\n' >"$S/w/agf/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of walk_more root agf agent-files-differ "The walk again: the appliance's record of its files is cut short." </dev/null)
want "The agent: a record of the files that is damaged stops the step, and says to make the machine again" agent-files-differ 1 "$rc" \
    "^This appliance.s record of its files, /etc/weaver-appliance/MANIFEST, is missing or damaged, so setup cannot check the agent.s programs\\.\$"
[ "$(grep -c '^Make this machine again from the appliance file\.$' "$T/agent-files-differ.txt")" = 1 ] && ! grep -q 'Setup cannot check the agent.s programs against' "$T/agent-files-differ.txt" && [ "$(asked agf)" = "1 0 0 0" ] \
    && ok "  and it does not say to type weaver-setup again, and weaver-admin is not run" || bad "The agent: a damaged record of the files: $(asked agf) $(tail -n 2 "$T/agent-files-differ.txt" | tr '\n' '|')"

# The link's service ends before the agent stands: the walk says so, says nothing of a move
# that goes on, and starts nothing. A walk started again starts it (link_again).
agent_world ag-linkdown; echo linkdown >"$S/w/ag-linkdown/create"
rc=$(rc_of walk root ag-linkdown agent-link-down "The management link's service ends while create-agent.sh runs." </dev/null)
want "The agent: a link that does not run once the agent is made is said" agent-link-down 0 "$rc" \
    "^The management link's service, weaver-web-admin-con@first\\.service, is not running now, so Weaver Web cannot reach the agent\\.$" \
    '^Type weaver-setup again once this run has ended, and setup starts it\.$' '^The agent first is set up\.$'
lacks "  and Weaver Web is not said to find the agent" agent-link-down 'finds the agent by itself'
[ "$(asked ag-linkdown)" = "1 1 0 1" ] && ok "  and the link is not started" || bad "The agent: a link that does not run: $(asked ag-linkdown)"

# create-agent.sh's endings, as its exit trap and its refusals end it.
for m in stopped refused refused0 signal noisy; do agent_world "ag-$m"; echo "$m" >"$S/w/ag-$m/create"; done
rc=$(rc_of walk root ag-stopped agent-stopped "create-agent.sh makes the agent, then a later step fails." </dev/null)
want "The agent: an agent made before create-agent.sh failed stands, and the walk goes on, saying so" agent-stopped 0 "$rc" \
    '^create-agent\.sh ended with 1\. Its last words:$' '^  STANDS MADE: first was admitted' \
    '^The agent first stands, and create-agent\.sh stopped before its last steps\. All it said is in /var/lib/weaver-setup/create-agent\.log\.$' \
    "^The weaver-admin service's unit, weaver-admin\\.service, was not running\\. Setup started it\\.$" \
    '^Setup asked weaver-admin to validate the agent first\.' '^The agent first stands, as create-agent\.sh left it\.$'
lacks "  and is not said to be set up" agent-stopped '^The agent first is set up\.$'
grep -qx 'outcome=stopped' "$S/w/ag-stopped/root$V/made" && [ "$(asked ag-stopped)" = "1 1 0 1" ] && ok "  and the record says stopped, after validate" || bad "The agent: the stopped record: $(cat "$S/w/ag-stopped/root$V/made" 2>&1 | tr '\n' ' ')"
sed -i 's/^since=.*/since=2027-01-05/' "$S/w/ag-stopped/root$V/made"
rc=$(rc_of walk root ag-stopped agent-stopped-again "The walk again, on an agent create-agent.sh left before its last steps." </dev/null)
want "The agent: a later run says that create-agent.sh stopped before its last steps" agent-stopped-again 0 "$rc" \
    '^The agent first was made on 2027-01-05, and create-agent\.sh stopped before its last steps\. What it said is in /var/lib/weaver-setup/create-agent\.log\.$'
rc=$(rc_of walk root ag-refused agent-refused "create-agent.sh refuses before it makes anything." </dev/null)
want "The agent: a refusal by create-agent.sh stops the walk, with its words" agent-refused 1 "$rc" \
    '^create-agent\.sh ended with 1\. Its last words:$' '^  REFUSED: --context-capacity 2048' '^The agent was not set up: create-agent\.sh made no config root for it\.$' \
    '^What stopped it is above, and all of it is in /var/lib/weaver-setup/create-agent\.log\. Correct it, then type weaver-setup, and setup asks Weaver Web again\.$'
[ "$(asked ag-refused)" = "1 1 0 0" ] && [ "$(cat "$S/w/ag-refused/root$V/making")" = tools=none ] && [ ! -e "$S/w/ag-refused/root$V/made" ] \
    && ok "  and validate is not asked, and the record holds the tools alone" || bad "The agent: after a refusal: $(asked ag-refused) $(ls "$S/w/ag-refused/root$V" | tr '\n' ' ')"
rm -f "$S/w/ag-refused/create"
rc=$(rc_of walk root ag-refused agent-refused-again "The walk again, once what create-agent.sh refused is corrected." </dev/null)
want "The agent: after a refusal, a rerun asks Weaver Web again and makes the agent" agent-refused-again 0 "$rc" '^Weaver Web confirmed the agent.s setup\.$' \
    '^The agent.s folder goes on the state disk, at /mnt/weaver/state\.$' '^The agent first is set up\.$'
[ "$(asked ag-refused)" = "2 2 0 1" ] && ok "  and create-agent.sh runs again, since no config root stood" || bad "The agent: the rerun after a refusal: $(asked ag-refused)"
rc=$(rc_of walk root ag-refused0 agent-refused0 "create-agent.sh ends 0 and makes nothing." </dev/null)
want "The agent: create-agent.sh ending 0 with no config root is refused by the look, not the status" agent-refused0 1 "$rc" \
    '^create-agent\.sh ended with 0\. Its last words:$' '^  nothing to do$' '^The agent was not set up: create-agent\.sh made no config root for it\.$'
[ "$(asked ag-refused0)" = "1 1 0 0" ] && [ ! -e "$S/w/ag-refused0/root$V/made" ] && ok "  and nothing follows it" || bad "The agent: after an ending 0 with no config root: $(asked ag-refused0)"
rc=$(rc_of walk root ag-signal agent-signal "create-agent.sh is killed after it makes the config root." </dev/null)
want "The agent: create-agent.sh killed after the config root stands leaves the agent standing, its status 128 and the signal" agent-signal 0 "$rc" \
    '^create-agent\.sh ended with 137\. Its last words:$' '^The agent first stands, as create-agent\.sh left it\.$'
grep -q ' Killed ' "$S/w/ag-signal/root$V/create-agent.log" && grep -qx 'exit=137' "$S/w/ag-signal/root$V/made" && grep -qx 'outcome=stopped' "$S/w/ag-signal/root$V/made" \
    && ! grep -q 'Killed' "$T/agent-signal.txt" && ok "  and the shell's notice of the death is in create-agent.log, not on the console" || bad "The agent: the signal's record: $(tail -n 3 "$S/w/ag-signal/root$V/create-agent.log" | tr '\n' '|')"
rc=$(rc_of walk root ag-noisy agent-noisy "create-agent.sh fails with 42 lines, one long, one with control bytes." </dev/null)
want "The agent: a long output is shown in its last lines, each byte outside printable ASCII as ?" agent-noisy 0 "$rc" '^  \?\?\[31mred$'
[ "$(sed -n '/^create-agent\.sh ended with 1\. Its last words:$/,/^The agent first stands, and/p' "$T/agent-noisy.txt" | grep -c '^  ')" = 12 ] \
    && ok "  and the console shows 12 lines" || bad "The agent: the lines shown of a long output"

# A config root that stood before this run: create-agent.sh is never run over it.
agent_world ag9; mkdir -p "$S/w/ag9/root/etc/weaver/admin/first"; echo /mnt/weaver/state >"$S/w/ag9/root/etc/weaver/stack/agent-directory"
rc=$(rc_of walk root ag9 agent-stood "The agent's config root stands before the walk runs create-agent.sh." </dev/null)
want "The agent: a config root that stood is not run over" agent-stood 1 "$rc" \
    '^The agent.s config root, /etc/weaver/admin/first, stood before this run, so setup did not run create-agent\.sh over it\.$' \
    '^To set it up again, take the agent down first, by WeaverAgent.s deploy/HowToDeployANewAgent\.md section 7\. Then type weaver-setup\.$'
lacks "  and no earlier run is blamed where setup left no record" agent-stood 'An earlier run of setup'
[ "$(asked ag9)" = "1 0 0 0" ] && [ ! -e "$S/w/ag9/root$V/made" ] && ok "  and create-agent.sh is not run, and the agent is not recorded as made" || bad "The agent: a config root that stood: $(asked ag9)"
# The walk ended outright while create-agent.sh ran, after the config root was made: its
# record holds no outcome, and the next run does not run create-agent.sh over the root.
agent_world ag10; : >"$S/w/ag10/create-stops-walk"
rc=$( { rc_of walk root ag10 agent-cut "The walk is killed while create-agent.sh runs, once the config root is made." </dev/null; } 2>/dev/null)
[ "$rc" = 137 ] && [ "$(cat "$S/w/ag10/root$V/making" 2>&1)" = $'tools=none\nconfirmed=dt-0123456789abcdef' ] && [ -d "$S/w/ag10/root/etc/weaver/admin/first" ] \
    && ok "The agent: the record making stands, with the tools and the choices' identity alone, before create-agent.sh starts" || bad "The agent: the record before create-agent.sh: exit $rc, $(cat "$S/w/ag10/root$V/making" 2>&1 | tr '\n' ' ')"
rc=$(rc_of walk root ag10 agent-cut-again "The walk again, after one that was killed while create-agent.sh ran." </dev/null)
want "The agent: a run that stopped while create-agent.sh ran is said, and its root is not run over" agent-cut-again 1 "$rc" \
    '^An earlier run of setup stopped while create-agent\.sh ran\. What it said is in /var/lib/weaver-setup/create-agent\.log\.$' \
    '^The agent.s config root, /etc/weaver/admin/first, stood before this run, so setup did not run create-agent\.sh over it\.$'
[ "$(asked ag10)" = "2 1 0 0" ] && ok "  and create-agent.sh ran once in the two runs" || bad "The agent: create-agent.sh ran twice over one root: $(asked ag10)"
agent_world ag11; mkdir -p "$S/w/ag11/root/etc/weaver/admin/other"
rc=$(rc_of walk root ag11 agent-elsewhere "Another agent stands, made under the install's folder." </dev/null)
want "The agent: where another agent stands, setup does not move where agents go" agent-elsewhere 1 "$rc" \
    '^An agent already stands on this machine, under /var/lib/weaver-agent, so setup does not move where agents go\.$' \
    '^To set up this agent here, take that agent down first, by WeaverAgent.s deploy/HowToDeployANewAgent\.md section 7\. Then type weaver-setup\.$'
[ "$(cat "$S/w/ag11/root/etc/weaver/stack/agent-directory")" = /var/lib/weaver-agent ] && [ "$(asked ag11)" = "1 0 0 0" ] \
    && ok "  and the stack's agent-directory is left as it was, and create-agent.sh is not run" || bad "The agent: agent-directory moved under a standing agent: $(asked ag11)"
agent_world ag23; rm -f "$S/w/ag23/root/etc/weaver/stack/agent-directory"; mkdir "$S/w/ag23/root/etc/weaver/stack/agent-directory"
rc=$(rc_of walk root ag23 agent-place-refused "The stack's agent-directory cannot be written." </dev/null)
want "The agent: a place for agents that cannot be recorded stops the walk" agent-place-refused 1 "$rc" \
    "^Setup cannot record where the agent's folder goes\\.\$" '^Type weaver-setup to try again\.$'
[ -z "$(find "$S/w/ag23/root/etc/weaver/stack" -name '.agent-directory.*')" ] && [ "$(asked ag23)" = "1 0 0 0" ] \
    && ok "  and leaves no file of its own, and create-agent.sh is not run" || bad "The agent: a place that cannot be recorded: $(asked ag23) $(ls -A "$S/w/ag23/root/etc/weaver/stack" | tr '\n' ' ')"
# The models at a typed place: the stack's list names it, so the agent's root holds the
# place its model stands under, and not the default.
models_at() { sed -i "s|^models=.*|models=$2|" "$S/w/$1/root$V/directories"; }
agent_world ag30; models_at ag30 /srv/weaver-models
rc=$(rc_of walk_more root ag30 models-place "The models are at a place the person typed." </dev/null)
last want "The agent: a typed models place is where the agent's model is read" models-place 0 "$rc" \
    "^The agent's model is read from the models' place, /srv/weaver-models\\.\$" '^The agent first is set up\.$'
grep -qx 'stack of create-agent: agent-directory=/mnt/weaver/state models-root=/srv/weaver-models' "$S/w/ag30/calls" && ca_line ag30 | grep -q -- " --artifact /srv/weaver-models/$ARTIFACT " \
    && ok "  and the stack's models-root names it before create-agent.sh is given the model under it" || bad "The agent: the typed models place: $(grep '^stack of' "$S/w/ag30/calls")"
# Another agent stands, made with its models at the default place, which no key names.
agent_world ag31; models_at ag31 /srv/weaver-models; mkdir -p "$S/w/ag31/root/etc/weaver/admin/other"; echo /mnt/weaver/state >"$S/w/ag31/root/etc/weaver/stack/agent-directory"
rc=$(rc_of walk_more root ag31 models-place "Another agent stands, with its models at another place." </dev/null)
last want "The agent: where another agent stands, setup does not move where models are read" models-place 1 "$rc" \
    '^An agent already stands on this machine, with its models under /mnt/weaver/models, so setup does not move where models are read\.$' \
    '^To set up this agent here, take that agent down first, by WeaverAgent.s deploy/HowToDeployANewAgent\.md section 7\. Then type weaver-setup\.$'
[ ! -e "$S/w/ag31/root/etc/weaver/stack/models-root" ] && [ "$(asked ag31)" = "1 0 0 0" ] \
    && ok "  and no models-root is written, and create-agent.sh is not run" || bad "The agent: models-root moved under a standing agent: $(asked ag31)"
# The same where both agents' models are at one place: nothing moves, and the walk goes on.
agent_world ag32; mkdir -p "$S/w/ag32/root/etc/weaver/admin/other"; echo /mnt/weaver/state >"$S/w/ag32/root/etc/weaver/stack/agent-directory"
rc=$(rc_of walk_more root ag32 models-place "Another agent stands, with its models at this place." </dev/null)
last want "The agent: another agent whose models are at the same place holds nothing up" models-place 0 "$rc" '^The agent first is set up\.$'
agent_world ag33; mkdir "$S/w/ag33/root/etc/weaver/stack/models-root"
rc=$(rc_of walk_more root ag33 models-place "The stack's models-root cannot be written." </dev/null)
last want "The agent: a models place that cannot be recorded stops the walk" models-place 1 "$rc" \
    '^Setup cannot record where the models are read\.$' '^Type weaver-setup to try again\.$'
[ -z "$(find "$S/w/ag33/root/etc/weaver/stack" -name '.models-root.*')" ] && [ "$(asked ag33)" = "1 0 0 0" ] \
    && ok "  and leaves no file of its own, and create-agent.sh is not run" || bad "The agent: a models place that cannot be recorded: $(asked ag33)"
# A place an earlier setup took, whose question did not judge it.
agent_world ag34; models_at ag34 /root/models
rc=$(rc_of walk_more root ag34 models-place "The models are at a place an earlier setup took, which create-agent.sh does not take." </dev/null)
last want "The agent: a models place create-agent.sh does not take stops the walk before it runs" models-place 1 "$rc" \
    '^The models are at /root/models, which create-agent\.sh does not take: the models root /root/models is, lies inside or holds /root, which check-model would read as root\.$' \
    '^Make this machine again from the appliance file, and choose another place for the models\.$'
[ ! -e "$S/w/ag34/root/etc/weaver/stack/models-root" ] && [ "$(asked ag34)" = "1 0 0 0" ] \
    && ok "  and no models-root is written, and create-agent.sh is not run" || bad "The agent: a models place that is unfit was recorded: $(asked ag34)"
# The state disk's place is judged with the script's own list: here it is a typed one, which
# that list does not hold, and the models' place lies inside it.
agent_world ag35; printf 'state=/srv/weaver-state\nmodels=/srv/weaver-state/models\n' >"$S/w/ag35/root$V/directories"
rc=$(rc_of walk_more root ag35 models-place "The models are inside a state place the person typed, by an earlier setup's record." </dev/null)
last want "The agent: a models place inside a typed state place stops the walk before create-agent.sh runs" models-place 1 "$rc" \
    '^The models are at /srv/weaver-state/models, which create-agent\.sh does not take: the models root /srv/weaver-state/models is, lies inside or holds /srv/weaver-state, which check-model would read as root\.$'
[ ! -e "$S/w/ag35/root/etc/weaver/stack/models-root" ] && [ "$(asked ag35)" = "1 0 0 0" ] \
    && ok "  and no models-root is written, and create-agent.sh is not run" || bad "The agent: a models place inside the state place was recorded: $(asked ag35)"
# The record making is written before create-agent.sh starts: where it cannot be, nothing runs.
# The tools are recorded before, so the write that fails is the one just before it runs.
# The record holds a confirmed setup already, so the tools' step writes nothing before it.
agent_world ag12; mkdir -p "$S/w/ag12/root$V/making.new"
printf 'tools=none\nconfirmed=dt-0123456789abcdef\n' >"$S/w/ag12/root$V/making"
rc=$(rc_of walk root ag12 agent-record-refused "The record of the agent's step cannot be written." </dev/null)
want "The agent: a record that cannot be written stops the walk before create-agent.sh" agent-record-refused 1 "$rc" \
    "^An earlier run of setup recorded the agent's tools: no tools\\.$" '^Setup cannot write its record on this machine\.$'
[ "$(asked ag12)" = "1 0 0 0" ] && ok "  and create-agent.sh is not run" || bad "The agent: create-agent.sh ran with no record: $(asked ag12)"
agent_world ag12t; tool_parts ag12t; mkdir -p "$S/w/ag12t/root$V/making.new"
rc=$(rc_of walk_more root ag12t agent-record-refused "The answer on the agent's tools cannot be written." < <(printf 'shell\nyes\n'))
last want "The agent's tools: an answer that cannot be recorded stops the walk" agent-record-refused 1 "$rc" '^Setup cannot write its record on this machine\.$'
last lacks "  before anything more is done" agent-record-refused "The agent.s folder goes on"

# A rerun goes on at the first part whose result is absent.
agent_world ag15; printf '%s\n' '1 {"kind":"invocation_in_flight"}' '1 {"kind":"config_invalid","field":"loop"}' >"$S/w/ag15/validate"
rc=$(rc_of walk root ag15 agent-validate-refused "validate refuses for another reason than a new agent's." </dev/null)
want "The agent: a refusal a new agent does not owe stops the walk, shown with its kind" agent-validate-refused 1 "$rc" \
    '^Setup asked weaver-admin to validate the agent first, and it refuses: invocation_in_flight\.$' \
    '^Its reason is in /var/lib/weaver-setup/validate\.log, or in the agent.s own admin\.log\. Correct it, then type weaver-setup, and setup asks again\.$'
grep -qx 'outcome=made' "$S/w/ag15/root$V/making" && grep -qx 'exit=0' "$S/w/ag15/root$V/making" && [ ! -e "$S/w/ag15/root$V/made" ] \
    && ok "  and the record keeps create-agent.sh's status and outcome, and the agent is not recorded as made" || bad "The agent: the record after validate refused: $(cat "$S/w/ag15/root$V/making" 2>&1 | tr '\n' ' ')"
rc=$(rc_of walk root ag15 agent-validate-again "The walk again: validate answers as a new agent owes." </dev/null)
want "The agent: a rerun after the agent was made goes on at validate, saying again what is said of the link" agent-validate-again 0 "$rc" \
    '^Setup made the agent first before, and stopped before its last step\. Setup goes on from there\.$' \
    '^Weaver Web finds the agent by itself, in about a minute, and then checks its model\.$' \
    '^If its page says that a part failed, press the button there again\.$' \
    '^The agent first is set up\.$'
lacks "  and asks Weaver Web nothing" agent-validate-again 'Once the model is on|Weaver Web confirmed'
[ "$(asked ag15)" = "1 1 0 2" ] && grep -qx 'confirmed=dt-0123456789abcdef' "$S/w/ag15/root$V/made" && grep -qx 'outcome=made' "$S/w/ag15/root$V/made" \
    && ok "  and runs no create-agent.sh and starts no link, and the record made keeps the first run's identity and outcome" || bad "The agent: the rerun at validate: $(asked ag15) $(cat "$S/w/ag15/root$V/made" 2>&1 | tr '\n' ' ')"
agent_world ag16; printf '%s\n' '1 {"kind":"config_invalid","field":"declaration"}' >"$S/w/ag16/validate"
rc=$(rc_of walk root ag16 agent-validate-field "validate refuses, naming another field than the loop or the state schema." </dev/null)
want "The agent: a refusal naming another field stops the walk, with the field" agent-validate-field 1 "$rc" \
    '^Setup asked weaver-admin to validate the agent first, and it refuses: config_invalid, naming declaration\.$'
agent_world ag21; printf '%s\n' '0 {"kind":"config_invalid","field":"loop"}' >"$S/w/ag21/validate"
rc=$(rc_of walk root ag21 agent-validate-unreadable "validate prints a refusal and exits 0." </dev/null)
want "The agent: an answer whose status denies it stops the walk" agent-validate-unreadable 1 "$rc" \
    '^Setup cannot read what weaver-admin answered when asked to validate the agent first\.$' '^Its reason is in /var/lib/weaver-setup/validate\.log\. Type weaver-setup to ask again\.$'
# weaver-admin ignores SIGTERM, so the bound on validate ends it with SIGKILL. The world's
# bounds are cut to a second each (the timeout stand-in).
agent_world agh; echo hang >"$S/w/agh/validate"; : >"$S/w/agh/quick-bounds"
rc=$(rc_of walk root agh agent-validate-outlives "validate waits past its bound, and ignores the signal that ends it." </dev/null)
want "The agent: a validate that outlives its bound and ignores SIGTERM is ended, and the walk stops" agent-validate-outlives 1 "$rc" \
    '^Setup cannot read what weaver-admin answered when asked to validate the agent first\.$' '^Its reason is in /var/lib/weaver-setup/validate\.log\. Type weaver-setup to ask again\.$'
[ ! -e "$S/w/agh/validate-outlived" ] && [ ! -e "$S/w/agh/root$V/made" ] && [ "$(asked agh)" = "1 1 0 1" ] && ! grep -qi 'killed' "$T/agent-validate-outlives.txt" \
    && ok "  and it does not outlive the bound, the shell's notice stays off the console, and the agent is not recorded as made" \
    || bad "The agent: a validate past its bound: outlived=$([ -e "$S/w/agh/validate-outlived" ] && echo yes || echo no) $(asked agh) $(grep -i killed "$T/agent-validate-outlives.txt" | head -n 1)"
[ ! -e "$S/w/ag21/root$V/made" ] && [ ! -e "$S/w/ag16/root$V/made" ] && ok "  and neither it nor a refusal leaves the agent recorded as made" || bad "The agent: made was recorded after an answer that stops the walk"
# A record the disk denies: the outcome stands and the config root is gone. The walk
# starts at the wait again.
agent_world ag22; printf 'confirmed=dt-0123456789abcdef\nexit=0\noutcome=made\n' >"$S/w/ag22/root$V/making"
rc=$(rc_of walk root ag22 agent-record-denied "The record says the agent was made, and its config root is gone." </dev/null)
want "The agent: a recorded outcome the disk denies is not trusted" agent-record-denied 0 "$rc" '^Weaver Web confirmed the agent.s setup\.$' \
    '^create-agent\.sh ended with 0\. Its last words:$' '^The agent first is set up\.$'
[ "$(asked ag22)" = "1 1 0 1" ] && ok "  and the whole step runs" || bad "The agent: a record the disk denies: $(asked ag22)"

# ---------------------------------------------------------------- the start check: the readers
world p16; rm -f "$S/w/p16/root/etc/weaver-appliance/stamp"
rc=$(rc_of walk root p16 refused-no-stamp "The appliance file lacks its stamp, which the survey reads at the end." </dev/null)
want "Before W4: without the appliance's stamp the walk does not start, and names it" refused-no-stamp 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  /etc/weaver-appliance/stamp  \(missing, or not readable\)$' '^Make this machine again from the appliance file\.$'
lacks "  and no disk is touched" refused-no-stamp '== The disks =='
world p17; rm -f "$S/w/p17/root/etc/weaver-appliance/MANIFEST"; touch "$S/w/p17/keep-manifest"
rc=$(rc_of walk root p17 refused-no-manifest "The appliance file lacks its MANIFEST, which records it as made." </dev/null)
want "Before W4: without the appliance's MANIFEST the walk does not start" refused-no-manifest 2 "$rc" 'It lacks:' \
    '^  /etc/weaver-appliance/MANIFEST, which records the appliance as it was made$'
lacks "  and no disk is touched" refused-no-manifest '== The disks =='

# ---------------------------------------------------------------- W3: present and as expected
# mf WORLD: the world sealed now, kept as it stands for the walk that follows
mf() { seal "$1"; touch "$S/w/$1/keep-manifest"; }
world d1; mf d1; echo "changed" >>"$S/w/d1/root/opt/weaver/bin/weaver-spu"
rc=$(rc_of walk root d1 refused-file-differs "The model's program differs from the appliance's record." </dev/null)
want "W3: a program that differs from the MANIFEST is refused, by its name" refused-file-differs 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  /opt/weaver/bin/weaver-spu  \(its contents changed\)$' '^Make this machine again from the appliance file\.$'
lacks "  and no disk is touched" refused-file-differs '== The disks =='
lacks "  and only that file is named" refused-file-differs 'libweaver-model|gate-con|weaver-survey'
! grep -q '^ldd /opt/weaver/bin/weaver-spu' "$S/w/d1/calls" && grep -q '^ldd /opt/weaver/bin/worker with /opt/weaver/lib$' "$S/w/d1/calls" \
    && ok "  and the program that differs is never run, though the others are listed" || bad "ldd ran on a program that differs, or on none"
world d2; mf d2; echo "changed" >>"$S/w/d2/root/usr/lib64/libweaver-model.so.1"
rc=$(rc_of walk root d2 refused-library-differs "A library the model's program needs differs from the appliance's record." </dev/null)
want "W3: a library that differs is refused, by its name" refused-library-differs 2 "$rc" '^  /usr/lib64/libweaver-model\.so\.1  \(its contents changed\)$'
world d3; printf '%s not-found libcuda.so.1\n' /opt/weaver/bin/worker /opt/weaver/bin/weaver-spu >>"$S/w/d3/libs"
rc=$(rc_of walk root d3 refused-library-unfound "A library the worker needs is not found." </dev/null)
want "W3: a library a program needs and lacks is refused, by its name" refused-library-unfound 2 "$rc" '^  libcuda\.so\.1  \(a library a program needs, not found\)$'
[ "$(grep -c 'libcuda' "$T/refused-library-unfound.txt")" = 1 ] && ok "  and a library two programs lack is named once" || bad "a library two programs lack, named more than once"
world d4; mf d4; sed -i '\#/opt/weaver-web/bin/gate-con$#d' "$S/w/d4/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of walk root d4 refused-file-unlisted "gate-con is not in the appliance's record." </dev/null)
want "W3: a file the MANIFEST does not list is refused, by its name" refused-file-unlisted 2 "$rc" '^  /opt/weaver-web/bin/gate-con  \(not in the appliance.s record\)$'
world d5; mf d5; for f in /opt/weaver/bin/weaver-gate /opt/weaver-web/bin/gate-con /opt/weaver-web/bin/admin-con \
    /opt/weaver-appliance/bin/weaver-survey /etc/weaver-appliance/stamp /usr/lib64/libweaver-model.so.1; do echo x >>"$S/w/d5/root$f"; done
for n in 1 2 3 4 5 6; do echo "/opt/weaver/bin/worker not-found libgone$n.so.1" >>"$S/w/d5/libs"; done
rc=$(rc_of walk root d5 refused-files-many "Six files differ and six libraries are not found." </dev/null)
want "W3: many files not as made: ten named, the rest counted, all in the log" refused-files-many 2 "$rc" '^  and 2 more, listed in /var/lib/weaver-setup/files\.log$'
[ "$(grep -cE '^  /|^  libgone' "$T/refused-files-many.txt")" = 10 ] && [ "$(grep -cE '^(differs|unfound) ' "$S/w/d5/root/var/lib/weaver-setup/files.log")" = 12 ] \
    && ok "  and the log holds all twelve" || bad "many files not as made: the count shown or logged"
world d6; mf d6; sed -i 's#^[0-9a-f]\{64\}  /usr/bin/sed$#0000000000000000000000000000000000000000000000000000000000000000  /usr/bin/sed#' "$S/w/d6/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of walk root d6 refused-program-differs "A program the walk calls, sed, differs from the appliance's record." </dev/null)
want "W3: a program the walk calls that differs is refused, by its name" refused-program-differs 2 "$rc" '^  /usr/bin/sed  \(its contents changed\)$'

# ldd and bash are compared before anything named runs, and nothing runs where either differs
zero=0000000000000000000000000000000000000000000000000000000000000000
world d7; mf d7; L=$(realpath -- "$B/ldd"); sed -i "s#^[0-9a-f]\{64\}  $L\$#$zero  $L#" "$S/w/d7/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of walk root d7 refused-ldd-differs "ldd, which lists each program's libraries, differs from the appliance's record." </dev/null)
sed -i "s#$S/#SCRATCH/#g" "$T/refused-ldd-differs.txt"
want "W3: where ldd differs, it is named" refused-ldd-differs 2 "$rc" '^  SCRATCH/bin/ldd  \(its contents changed\)$'
! grep -q '^ldd ' "$S/w/d7/calls" && ok "  and ldd runs on nothing" || bad "ldd ran though ldd differs"
world d8; mf d8; L=$(realpath -- "$(PATH=$P command -v bash)"); sed -i "s#^[0-9a-f]\{64\}  $L\$#$zero  $L#" "$S/w/d8/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of walk root d8 refused-bash-differs "bash, which ldd's script runs under, differs from the appliance's record." </dev/null)
want "W3: where bash differs, it is named" refused-bash-differs 2 "$rc" "^  ${L//./\\.}  \\(its contents changed\\)\$"
! grep -q '^ldd ' "$S/w/d8/calls" && ok "  and ldd runs on nothing though bash differs" || bad "ldd ran though bash differs"
# the ldd that runs is the one the walk checked, never one on nobody's PATH
world d9; mkdir -p "$S/w/d9/decoy"; printf '#!/bin/bash\necho "decoy ldd $*" >>"$WALK_WORLD/calls"\necho "	not a dynamic executable" >&2\nexit 1\n' >"$S/w/d9/decoy/ldd"
chmod +x "$S/w/d9/decoy/ldd"; printf '%s' "$S/w/d9/decoy:/usr/bin:/bin" >"$S/w/d9/reset-path"
rc=$(rc_of walk root d9 files-checked-ldd "nobody's PATH holds another ldd first." </dev/null)
want "W3: the ldd that runs is the one the walk checked" files-checked-ldd 1 "$rc" '^Setup.s files and the programs it calls are as this appliance was made\.$'
! grep -q '^decoy ldd' "$S/w/d9/calls" && grep -q '^ldd /opt/weaver/bin/weaver-spu with /opt/weaver/lib$' "$S/w/d9/calls" \
    && ok "  and the other ldd on nobody's PATH never runs" || bad "the ldd on nobody's PATH ran, not the one checked"
# a dynamic program whose libraries the loader refuses is named, never taken for a script
world d10; printf 'no ELF\n' >"$S/w/d10/root/usr/lib64/libweaver-model.so.1"
echo "/opt/weaver/bin/weaver-spu broken /usr/lib64/libweaver-model.so.1" >"$S/w/d10/libs"
rc=$(rc_of walk root d10 refused-library-unloadable "A library the model's program needs is no ELF file, so the loader refuses it." </dev/null)
want "W3: a program whose libraries do not load is refused, by its name" refused-library-unloadable 2 "$rc" \
    '^  /opt/weaver/bin/weaver-spu  \(a program whose libraries do not load\)$' '^Make this machine again from the appliance file\.$'
lacks "  and no disk is touched" refused-library-unloadable '== The disks =='
grep -q 'read-lines: ldd exited 1 on .*weaver-spu: .*invalid ELF header' "$S/w/d10/root/var/lib/weaver-setup/files.log" \
    && ok "  and what ldd printed is in the log" || bad "an unloadable program: ldd's words not in the log"
# every row ldd prints is read, and a row of no shape it prints is never passed over
SPU=/opt/weaver/bin/weaver-spu AT='(0x00007f0000001000)'
world r1; mkdir -p "$S/w/r1/root/usr/lib64/a b"; echo "a library" >"$S/w/r1/root/usr/lib64/a b/libodd.so.1"
echo "$SPU raw libodd.so.1 => @R@/usr/lib64/a b/libodd.so.1 $AT" >>"$S/w/r1/libs"
mf r1; echo changed >>"$S/w/r1/root/usr/lib64/a b/libodd.so.1"
rc=$(rc_of walk root r1 refused-library-path-space "A library whose path holds a space differs from the appliance's record." </dev/null)
want "W3: a library whose path holds a space is compared, and refused where it differs" refused-library-path-space 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  and 1 more, listed in /var/lib/weaver-setup/files\.log$'
world r2; echo "$SPU raw libodd.so.1 => @R@/usr/lib64/libweaver-model.so.1" >>"$S/w/r2/libs"
rc=$(rc_of walk root r2 refused-library-row "ldd prints a row for the model's program that is of no shape it prints." </dev/null)
want "W3: a program with a row of no shape ldd prints is refused, by its name" refused-library-row 2 "$rc" \
    '^  /opt/weaver/bin/weaver-spu  \(a program whose libraries do not load\)$'
grep -q 'read-lines: ldd printed a row of no known shape for .*weaver-spu: .*libodd' "$S/w/r2/root/var/lib/weaver-setup/files.log" \
    && ok "  and the row is in the log" || bad "an unread row of ldd: not in the log"
world r3; for row in "linux-vdso.so.1 $AT" "@R@/usr/lib64/libweaver-model.so.1 $AT" "statically linked"; do echo "$SPU raw $row"; done >>"$S/w/r3/libs"
rc=$(rc_of walk root r3 files-checked-rows "ldd prints its vdso, its loader by its path and a static program's line." </dev/null)
want "W3: the vdso's row, the loader's and a static program's are read" files-checked-rows 1 "$rc" \
    '^Setup.s files and the programs it calls are as this appliance was made\.$'

# the list of cards, and the three programs beside the worker
world d11; mf d11; echo 8.6 >"$S/w/d11/root/etc/weaver-setup/card-capabilities"
rc=$(rc_of walk root d11 refused-cards-differ "The list of cards differs from the appliance's record." </dev/null)
want "W3: a list of cards that differs is refused, by its name" refused-cards-differ 2 "$rc" '^  /etc/weaver-setup/card-capabilities  \(its contents changed\)$'
world d12; mf d12; echo changed >>"$S/w/d12/root/opt/weaver/bin/weaver-state"
rc=$(rc_of walk root d12 refused-member-differs "The state member's program, beside the worker, differs." </dev/null)
want "W3: a program beside the worker that differs is refused, by its name" refused-member-differs 2 "$rc" '^  /opt/weaver/bin/weaver-state  \(its contents changed\)$'
# The stack's own folder, which no loader entry names (the first real run, 2026-11-27):
# ldd finds the agent's libraries only through the folder the stack's record names.
C=$S/w/clean
grep -qx 'ldd /opt/weaver/bin/weaver-spu with /opt/weaver/lib' "$C/calls" && grep -qx 'ldd /opt/weaver/bin/weaver-admin with /opt/weaver/lib' <(start_calls clean) \
    && grep -qx 'ldd /opt/weaver-web/bin/gate-con' "$C/calls" && ! grep -qE 'lib(cudart|cublas|curand|ggml|llama)' "$T/clean-pass.txt" \
    && [[ $(head -n 1 "$C/root/var/lib/weaver-setup/files.log") =~ ^checked\ [0-9]+$ ]] && ! grep -q '^ldd .* given ' "$C/calls" \
    && ok "W3: the agent's programs find their libraries through the folder the stack's record names, only they are given it, and ldd gets no environment of the caller's" \
    || bad "W3: the agent's programs find their libraries through the folder the stack's record names: $(grep '^ldd ' "$C/calls" | tr '\n' '|')"
world lp1; echo /opt/weaver/other >"$S/w/lp1/root/etc/weaver/stack/library-path"; mkdir -p "$S/w/lp1/root/opt/weaver/other"
rc=$(rc_of walk root lp1 refused-library-path-elsewhere "The stack's record, as made, names a folder that does not hold the agent's libraries." </dev/null)
want "W3: a library in neither the record's folder nor the loader's places is refused, by its name" refused-library-path-elsewhere 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  libcudart\.so\.13  \(a library a program needs, not found\)$' '^  libllama\.so\.0  \(a library a program needs, not found\)$'
[ "$(grep -c '(a library a program needs, not found)' "$T/refused-library-path-elsewhere.txt")" = 6 ] && ok "  and all six are named" || bad "the record's folder elsewhere: the six not named"
for c in "lp2 missing is-missing" "lp3 empty is-empty" "lp4 relative does-not-name-one-folder-by-its-full-path" "lp5 two does-not-name-one-folder-by-its-full-path"; do
    set -- $c; w=$1 kind=$2 words=${3//-/ }
    world "$w"; f=$S/w/$w/root/etc/weaver/stack/library-path
    case $kind in missing) rm -f "$f" ;; empty) : >"$f" ;; relative) echo opt/weaver/lib >"$f" ;; two) printf '/opt/weaver/lib\n/usr/lib64\n' >"$f" ;; esac
    rc=$(rc_of walk root "$w" "refused-library-path-$kind" "The stack's record of the agent's libraries' folder: $kind." </dev/null)
    want "W3: a record of the libraries' folder that is $kind is refused, and never read as no folder" "refused-library-path-$kind" 2 "$rc" \
        "^This appliance.s record of where the agent.s libraries are, /etc/weaver/stack/library-path, $words\.\$" '^Make this machine again from the appliance file\.$'
    ! grep -q '^ldd ' "$S/w/$w/calls" && ! grep -q 'read-lines.py manifest' "$S/w/$w/calls" && ok "  and nothing is run or compared" || bad "a $kind record: ldd ran, or the files were compared"
done
world lp6; mf lp6; echo /usr/lib64 >"$S/w/lp6/root/etc/weaver/stack/library-path"
rc=$(rc_of walk root lp6 refused-library-path-differs "The stack's record of the libraries' folder differs from the appliance's record." </dev/null)
want "W3: a record of the libraries' folder that differs is refused, by its name" refused-library-path-differs 2 "$rc" '^  /etc/weaver/stack/library-path  \(its contents changed\)$'
! grep -q '^ldd ' "$S/w/lp6/calls" && ok "  and ldd runs on nothing" || bad "ldd ran though the record of the libraries' folder differs"
# a link in the folder is followed to its file: a versioned file that changed is named
world lk1; mf lk1; echo changed >>"$S/w/lk1/root/opt/weaver/lib/libllama.so.0.0.1"
rc=$(rc_of walk root lk1 refused-library-link-target-differs "A library in the stack's folder, reached through its link, differs from the appliance's record." </dev/null)
want "W3: a library reached through a link in the stack's folder is compared as the file it names" refused-library-link-target-differs 2 "$rc" \
    '^  /opt/weaver/lib/libllama\.so\.0\.0\.1  \(its contents changed\)$'
# a link in the folder to a file outside it is refused, though that file is as made
world lk2; mf lk2
ln -sfn "$S/w/lk2/root/usr/lib64/libweaver-model.so.1" "$S/w/lk2/root/opt/weaver/lib/libllama.so.0"
rc=$(rc_of walk root lk2 refused-library-link-leaves "A link in the stack's folder names a file outside it." </dev/null)
want "W3: a link in the stack's folder to a file outside it is refused, by its name" refused-library-link-leaves 2 "$rc" \
    '^  /opt/weaver/lib/libllama\.so\.0  \(a link in the agent.s libraries. folder to a file outside it\)$' '^Make this machine again from the appliance file\.$'
# the same, where the record names the folder with a slash at its end
world lk3; echo /opt/weaver/lib/ >"$S/w/lk3/root/etc/weaver/stack/library-path"; mf lk3
ln -sfn "$S/w/lk3/root/usr/lib64/libweaver-model.so.1" "$S/w/lk3/root/opt/weaver/lib/libllama.so.0"
rc=$(rc_of walk root lk3 refused-library-link-leaves-slash "A link in the stack's folder names a file outside it, and the record names the folder with a slash at its end." </dev/null)
want "W3: a link to a file outside the stack's folder is refused where the record ends in a slash" refused-library-link-leaves-slash 2 "$rc" \
    '^  /opt/weaver/lib/libllama\.so\.0  \(a link in the agent.s libraries. folder to a file outside it\)$'
# a MANIFEST that stands and cannot be read whole is damaged, not lacking
world d13; mf d13; sed -i '/^# links:/d' "$S/w/d13/root/etc/weaver-appliance/MANIFEST"
truncate -s -1 "$S/w/d13/root/etc/weaver-appliance/MANIFEST"  # cut short after a whole row, so no empty line follows
world d14; mf d14; sed -i '1i not a row' "$S/w/d14/root/etc/weaver-appliance/MANIFEST"
world d15; mf d15; sed -i '1p' "$S/w/d15/root/etc/weaver-appliance/MANIFEST"
for c in "d13 manifest-no-marker no links' marker" "d14 manifest-bad-row a row outside its form" "d15 manifest-twice a path named in two rows"; do
    set -- $c; w=$1 cf=$2; shift 2
    rc=$(rc_of walk root "$w" "refused-$cf" "The MANIFEST holds $*." </dev/null)
    want "W3: a MANIFEST with $* is damaged" "refused-$cf" 2 "$rc" \
        '^This appliance.s record of its files, /etc/weaver-appliance/MANIFEST, is damaged, so setup cannot check them\.$' '^Make this machine again from the appliance file\.$'
    lacks "  and is not said as lacking" "refused-$cf" 'It lacks'
done
# a count from the reader reaches arithmetic only as digits
kit hid root stop
python3 -I - "$S/kit-hid/read-lines.py" <<'HIDEOF'
import sys
p = sys.argv[1]; s = open(p).read()
old = '    if hidden:\n        emit("hidden", str(hidden))\n'
assert s.count(old) == 1
open(p, "w").write(s.replace(old, '    emit("hidden", "a[$(touch " + os.environ["WALK_WORLD"] + "/pwned)]")\n'))
HIDEOF
world d16
rc=$(rc_of walk hid d16 refused-hidden-not-digits "The reader's count of hidden lines is not digits." </dev/null)
want "W3: a count that is not digits is refused before arithmetic" refused-hidden-not-digits 1 "$rc" '^Setup cannot check its files against the appliance.s record\.$'
[ ! -e "$S/w/d16/pwned" ] && ok "  and nothing in it runs" || bad "a count from the reader ran a command"

kit noread root stop; chmod 000 "$S/kit-noread/read-lines.py"
world p18
rc=$(rc_of walk noread p18 refused-reader-unreadable "The walk's reader of what the console sends cannot be read by nobody." </dev/null)
want "W1: a reader nobody cannot read stops the start" refused-reader-unreadable 2 "$rc" 'The account nobody cannot read setup.s own files'
lacks "  and nothing runs" refused-reader-unreadable '== The network =='

# ---------------------------------------------------------------- the start check: accounts and folders
WW=etc/weaver-web
world p19; sed -i 's#^weaver-pair$#weaver-pair 983 983 /bin/bash#' "$S/w/p19/accounts"
rc=$(rc_of walk root p19 refused-account-shape "The account weaver-pair takes a login shell." </dev/null)
want "W1: an account with a login shell stops the start" refused-account-shape 2 "$rc" 'It lacks:' 'the account weaver-pair, as a system account with no login and a group of its own'
lacks "  and nothing runs" refused-account-shape '== The network =='
world p19b; printf 'weaver-gatecon:x:981:\nweaver-admincon:x:982:weaver-gatecon\nweaver-pair:x:983:\nnobody:x:65534:\n' >"$S/w/p19b/groups"
rc=$(rc_of walk root p19b refused-account-group "The admin connector's own group has a member." </dev/null)
want "W1: an account whose group has a member stops the start" refused-account-group 2 "$rc" 'the account weaver-admincon, as a system account'
world p19c; sed -i 's#^weaver-gatecon$#weaver-gatecon 1001 1001#' "$S/w/p19c/accounts"
rc=$(rc_of walk root p19c refused-account-uid "The gate connector's account is a person's, above the system range." </dev/null)
want "W1: an account above the system range stops the start" refused-account-uid 2 "$rc" 'the account weaver-gatecon, as a system account'
world p20; chmod 0755 "$S/w/p20/root/$WW/pairing/gate"
rc=$(rc_of walk root p20 refused-folder-mode "The gate connector's folder is open to others." </dev/null)
want "W1: a pairing folder with the wrong mode stops the start" refused-folder-mode 2 "$rc" 'the folder /etc/weaver-web/pairing/gate, owned by weaver-gatecon, mode 0700'
lacks "  and nothing runs" refused-folder-mode '== The network =='
world p21; sed -i '/exchange/d' "$S/w/p21/owners"
rc=$(rc_of walk root p21 refused-folder-owner "The exchange folder is root's, not weaver-pair's." </dev/null)
want "W1: a pairing folder with the wrong owner stops the start" refused-folder-owner 2 "$rc" 'the folder /etc/weaver-web/pairing/exchange, owned by weaver-pair, mode 0755'
world p22; printf '%s 2050\n' "$S/w/p22/root/$WW/connectors" >"$S/w/p22/devices"
rc=$(rc_of walk root p22 refused-folder-disk "The connectors' folder is on a disk of its own." </dev/null)
want "W1: a pairing folder on another disk stops the start" refused-folder-disk 2 "$rc" 'the folder /etc/weaver-web/connectors, on the same disk as /etc/weaver-web'
lacks "  and nothing runs" refused-folder-disk '== The network =='

world p27; chmod 0775 "$S/w/p27/root/etc/weaver"
rc=$(rc_of walk root p27 refused-weaver-folder "/etc/weaver, which holds the survey file, is open to its group." </dev/null)
want "W1: /etc/weaver with the wrong mode stops the start" refused-weaver-folder 2 "$rc" 'the folder /etc/weaver, owned by root, mode 0755'
lacks "  and nothing runs" refused-weaver-folder '== The network =='

# ---------------------------------------------------------------- the start check: the programs
# nopath NAME: a PATH with NAME nowhere on it, the stand-ins and the system's programs less NAME
nopath() {
    local d=$S/without-$1 f; mkdir -p "$d/b" "$d/g" "$d/sys"
    cp -p "$B"/* "$d/b/"; cp -p "$G"/* "$d/g/"; rm -f "$d/b/$1" "$d/g/$1"
    for f in /usr/bin/*; do [ "${f##*/}" = "$1" ] || ln -s "$f" "$d/sys/${f##*/}"; done
    printf '%s' "$d/b:$d/g:$TRIP/bin:$d/sys"
}
world p23
rc=$(rc_of walk root p23 refused-program-missing "The appliance file lacks mkfs.ext4, which formats the disks." PATH="$(nopath mkfs.ext4)" </dev/null)
want "W1: a missing program stops the start" refused-program-missing 2 "$rc" 'It lacks:' 'the program mkfs.ext4'
lacks "  and nothing runs" refused-program-missing '== The network =='

# ---------------------------------------------------------------- the start check: the agent's programs
world p24; rm -r -- "$S/w/p24/root/etc/weaver/stack"
rc=$(rc_of walk root p24 refused-no-agent-programs "The appliance file holds no installed agent." </dev/null)
want "W1: without the agent's programs the walk does not start" refused-no-agent-programs 2 "$rc" 'It lacks:' "the agent's programs and create-agent.sh, with their list in /etc/weaver/stack"
lacks "  and nothing runs" refused-no-agent-programs '== The network =='
world p25; rm -f -- "$S/w/p25/root/opt/weaver/bin/weaver-spu"
rc=$(rc_of walk root p25 refused-agent-program-missing "The list names the model's program, and it is not there." </dev/null)
want "W1: a program the list names but lacks stops the start" refused-agent-program-missing 2 "$rc" "the agent's programs and create-agent.sh, with their list in /etc/weaver/stack"
lacks "  and nothing runs" refused-agent-program-missing '== The network =='
# create-agent.sh, which the agent's step runs from the deploy copy under the list's
# prefix, and each file it sources there are looked for at the start, and compared with
# the appliance's record.
world p25a; rm -f -- "$S/w/p25a/root/etc/weaver/stack/prefix"
rc=$(rc_of walk root p25a refused-no-prefix "The list does not name the folder the install went under." </dev/null)
want "W1: a list with no prefix stops the start" refused-no-prefix 2 "$rc" "the agent's programs and create-agent.sh, with their list in /etc/weaver/stack"
world p25b; chmod 0644 "$S/w/p25b/root/opt/weaver/deploy/create-agent.sh"
rc=$(rc_of walk root p25b refused-create-agent-not-run "create-agent.sh is in the deploy copy, and is no program." </dev/null)
want "W1: a create-agent.sh that cannot be run stops the start" refused-create-agent-not-run 2 "$rc" "the agent's programs and create-agent.sh, with their list in /etc/weaver/stack"
world p25c; rm -f -- "$S/w/p25c/root/opt/weaver/deploy/account-drop.sh"
rc=$(rc_of walk root p25c refused-create-agent-part "The deploy copy lacks a file create-agent.sh reads." </dev/null)
want "W1: a deploy copy without a file create-agent.sh sources stops the start" refused-create-agent-part 2 "$rc" "the agent's programs and create-agent.sh, with their list in /etc/weaver/stack"
for c in refused-no-prefix refused-create-agent-not-run refused-create-agent-part; do grep -q '== The network ==' "$T/$c.txt" && break; c=; done
[ -z "$c" ] && ok "  and nothing runs in any of the three" || bad "W1: the walk went on without create-agent.sh or its parts: $c"
world p25d; mf p25d; echo "# changed" >>"$S/w/p25d/root/opt/weaver/deploy/create-agent.sh"
rc=$(rc_of walk root p25d refused-create-agent-differs "create-agent.sh differs from the appliance's record." </dev/null)
want "W3: a create-agent.sh that differs from the MANIFEST is refused, by its name" refused-create-agent-differs 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  /opt/weaver/deploy/create-agent\.sh  \(its contents changed\)$'
world p25e; mf p25e; echo "# changed" >>"$S/w/p25e/root/opt/weaver/deploy/admin-service.sh"
rc=$(rc_of walk root p25e refused-create-agent-part-differs "A file create-agent.sh sources differs from the appliance's record." </dev/null)
want "W3: a file create-agent.sh sources that differs is refused, by its name" refused-create-agent-part-differs 2 "$rc" \
    '^  /opt/weaver/deploy/admin-service\.sh  \(its contents changed\)$'

# ---------------------------------------------------------------- a walk resumed after the address
# The power goes after the management address is appended and before paired is written:
# the paired record is removed after a whole pass, and the walk is run again.
world p26
rc=$(rc_of walk root p26 pairs-before-a-stop "A whole pass, before the paired record is taken away." < <(printf %s "$DISKS$PAIR"))
want "W7: the pass before the stop pairs" pairs-before-a-stop 0 "$rc" '== Done =='
rm -f "$S/w/p26/root/var/lib/weaver-setup/paired"
sed -i 's/^since=.*/since=2027-01-05/' "$S/w/p26/root/var/lib/weaver-setup/made"
rc=$(rc_of walk root p26 resumed-before-paired "The walk again: admin-con's config already names the management address, and paired is not written." < <(printf '\n'))
want "W7: a walk resumed after the address was appended goes on to the end" resumed-before-paired 0 "$rc" '== Done =='
[ "$(grep -c '^local_address = ' "$S/w/p26/root/etc/weaver-web/connectors/first/admin/admin-con.toml")" = 1 ] \
    && ok "W7: a resumed walk names the management address once in admin-con's config" || bad "W7: a resumed walk names the management address once: $(grep -c '^local_address = ' "$S/w/p26/root/etc/weaver-web/connectors/first/admin/admin-con.toml")"

# ---------------------------------------------------------------- --check: the readings alone
# check KIT WORLD CASE DESC [VAR=VALUE...]: weaver-setup --check, with TMPDIR in the world's
# own tmp, so the scratch folder can be looked for after. Its name, which mktemp chooses,
# is written in the transcript as XXXXXX, so the transcripts are the same on every run.
check() {
    local k=$S/kit-$1 w=$S/w/$2 c=$3 f=$T/$3.txt d=$4 rc
    seal "$2"; shift 4; mkdir -p "$w/tmp"
    { printf '## %s\n## %s\n\n' "$c" "$d"; } >"$f"
    env -i HOME="$S" LANG=C.UTF-8 PATH="$P" WALK_ROOT="$w/root" WALK_WORLD="$w" TMPDIR="$w/tmp" "$@" \
        bash "$k/weaver-setup" --check >>"$f" 2>&1 </dev/null; rc=$?
    sed -i "s#$w/tmp/weaver-setup-check\.[A-Za-z0-9]\{6\}#/tmp/weaver-setup-check.XXXXXX#g" "$f"
    return "$rc"
}
# snap WORLD: every path under the world's root with its kind, mode, size, time and link,
# and every file's digest
snap() {
    ( cd "$S/w/$1/root" && find . -printf '%p %y %m %s %T@ %l\n' | LC_ALL=C sort && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 -r sha256sum )
}
world ck; echo none >"$S/w/ck/tty"; mf ck; snap ck >"$S/w/ck/snap.before"
rc=$(rc_of check sudo ck check-clean "weaver-setup --check as root, with no terminal, under WALK_RUNNER=sudo, on a new machine.")
snap ck >"$S/w/ck/snap.after"
want "--check: every reading before the first change is made and printed, and it ends where setup would go on" check-clean 0 "$rc" \
    '^This check reads this machine as setup does before its first change, and changes nothing\.$' \
    '^Setup.s logs go to /tmp/weaver-setup-check\.XXXXXX for the check, which removes it at its end\.$' \
    '^== This machine ==$' '^Setup.s files and the programs it calls are as this appliance was made\.$' \
    '^  enp1s0  52:54:00:aa:01:01  link up  holds 192\.0\.2\.10/24 and 2001:db8::10/64$' '^Card: NVIDIA RTX A6000$' '^== The network ==$' \
    '^The check stops here, before setup.s first question\. Nothing was changed\.$' \
    '^The check.s scratch folder, /tmp/weaver-setup-check\.XXXXXX, is removed\.$'
cmp -s "$S/w/ck/snap.before" "$S/w/ck/snap.after" && [ ! -e "$S/w/ck/root/var/lib/weaver-setup" ] \
    && ok "--check: the root is the same before and after, and setup's record is not made" || { bad "--check changed the root"; diff "$S/w/ck/snap.before" "$S/w/ck/snap.after" | head -n 8 | sed 's/^/      | /'; }
[ -z "$(ls -A "$S/w/ck/tmp")" ] && ok "  and its scratch folder is removed" || bad "--check left its scratch folder: $(ls -A "$S/w/ck/tmp")"
! grep -qE '^(wipefs|mkfs|mount|umount|nmcli|chown|admin-con|gate-con|dialed|create-agent|weaver-admin |as nobody: weaver-survey|as weaver)' "$S/w/ck/calls" \
    && ok "  and it formats, mounts, writes no connection, makes no key, surveys and dials nothing" || bad "--check called: $(grep -E '^(wipefs|mkfs|mount|umount|nmcli|chown|admin-con|gate-con|dialed|as )' "$S/w/ck/calls" | head -n 3 | tr '\n' '|')"
lacks "  and asks nothing" check-clean 'Is this address correct|Which disk|Type '
world ckd; mf ckd; echo changed >>"$S/w/ckd/root/opt/weaver/bin/weaver-spu"; snap ckd >"$S/w/ckd/snap.before"
rc=$(rc_of check root ckd check-refused "weaver-setup --check where the model's program differs from the appliance's record.")
snap ckd >"$S/w/ckd/snap.after"
want "--check: a refusal is printed as setup prints it, with its exit status, and the readings' logs shown" check-refused 2 "$rc" \
    '^  /opt/weaver/bin/weaver-spu  \(its contents changed\)$' '^Make this machine again from the appliance file\.$' \
    '^What setup.s readings wrote to files\.log, which setup keeps in /var/lib/weaver-setup:$' '^  differs /opt/weaver/bin/weaver-spu$' \
    '^The check.s scratch folder, /tmp/weaver-setup-check\.XXXXXX, is removed\.$'
cmp -s "$S/w/ckd/snap.before" "$S/w/ckd/snap.after" && [ -z "$(ls -A "$S/w/ckd/tmp")" ] \
    && ok "  and the root is the same and the scratch folder removed after a refusal" || bad "--check after a refusal changed the root or left its folder"
world cku; echo 1000 >"$S/w/cku/uid"
rc=$(rc_of check root cku check-not-root "weaver-setup --check typed by an account, not root.")
want "--check: it runs as root, as setup does" check-not-root 1 "$rc" '^The check runs as root, as setup does\.$' '^Type sudo weaver-setup --check, or weaver-setup --check as root\.$'
world ckx
{ printf '## check-usage\n## weaver-setup typed with a word it does not know.\n\n'
  env -i HOME="$S" LANG=C.UTF-8 PATH="$P" WALK_ROOT="$S/w/ckx/root" WALK_WORLD="$S/w/ckx" bash "$S/kit-root/weaver-setup" --chek </dev/null 2>&1; echo "(exit $?)"; } >"$T/check-usage.txt"
want "--check: a word setup does not know is refused with its use, exit 2" check-usage 0 0 \
    '^Use: weaver-setup, or weaver-setup --check to read this machine as setup does and change nothing\.$' '^\(exit 2\)$'
# --check on a build target: neither the stamp nor the MANIFEST stands, so nothing is
# compared, and every other reading is made
unseal() { touch "$S/w/$1/keep-manifest"; rm -f "$S/w/$1/root/etc/weaver-appliance/stamp" "$S/w/$1/root/etc/weaver-appliance/MANIFEST"; }
world bt; unseal bt; snap bt >"$S/w/bt/snap.before"
rc=$(rc_of check root bt check-build-target "weaver-setup --check on a build target, which holds neither the stamp nor the MANIFEST.")
snap bt >"$S/w/bt/snap.after"
want "--check: a build target is read with its files compared with nothing, and every other reading made" check-build-target 0 "$rc" \
    '^This machine is not sealed: it holds neither the appliance.s stamp nor its MANIFEST\.$' \
    '^The check compares no file with a record, and reads this machine as a build target\.$' \
    '^The programs setup calls and the agent.s programs find every library they need\. Their files were not compared\.$' \
    '^  enp1s0  52:54:00:aa:01:01  link up  holds 192\.0\.2\.10/24 and 2001:db8::10/64$' '^  2  sdb       120 GiB' '^Card: NVIDIA RTX A6000$' \
    '^The driver is loaded and answers\.$' '^== The network ==$' '^The check stops here, before setup.s first question\. Nothing was changed\.$'
grep -qx 'ldd /opt/weaver/bin/weaver-spu with /opt/weaver/lib' "$S/w/bt/calls" && grep -qx 'ldd /opt/weaver-web/bin/gate-con' "$S/w/bt/calls" \
    && cmp -s "$S/w/bt/snap.before" "$S/w/bt/snap.after" \
    && ok "  and ldd lists every program's libraries, the agent's through the record's folder, and the root is the same after" \
    || bad "a build target: ldd's calls or the root: $(grep '^ldd ' "$S/w/bt/calls" | tr '\n' '|')"
world bt2; unseal bt2; rm -f "$S/w/bt2/root/opt/weaver/lib/libllama.so.0"
rc=$(rc_of check root bt2 check-build-target-library-missing "weaver-setup --check on a build target whose folder of libraries lacks one the model's program needs.")
want "--check: on a build target a library missing through the record's folder is refused, in setup's words" check-build-target-library-missing 2 "$rc" \
    '^These files are not as this appliance was made:$' '^  libllama\.so\.0  \(a library a program needs, not found\)$' '^Make this machine again from the appliance file\.$'
world bt6; unseal bt6; rm -f "$S/w/bt6/root/opt/weaver/bin/weaver-state"
rc=$(rc_of check root bt6 check-build-target-file-missing "weaver-setup --check on a build target that lacks the state member's program.")
want "--check: on a build target a file setup needs that is missing is refused, in setup's words" check-build-target-file-missing 2 "$rc" \
    '^  /opt/weaver/bin/weaver-state  \(missing, or not readable\)$'
world bt3; unseal bt3
rc=$(rc_of walk root bt3 refused-build-target "Setup itself on a machine that holds neither the stamp nor the MANIFEST." </dev/null)
want "setup itself on a build target is refused as a machine with no MANIFEST, as before" refused-build-target 2 "$rc" \
    '^This setup is not complete\. It lacks:$' '^  /etc/weaver-appliance/MANIFEST, which records the appliance as it was made$'
lacks "  and says nothing of a build target" refused-build-target 'not sealed'
world bt4; touch "$S/w/bt4/keep-manifest"; rm -f "$S/w/bt4/root/etc/weaver-appliance/MANIFEST"
rc=$(rc_of check root bt4 check-stamp-alone "weaver-setup --check on a machine that holds the stamp and no MANIFEST.")
want "--check: a stamp with no MANIFEST is a damaged seal, refused as setup refuses it" check-stamp-alone 2 "$rc" \
    '^This setup is not complete\. It lacks:$' '^  /etc/weaver-appliance/MANIFEST, which records the appliance as it was made$'
lacks "  and is not read as a build target" check-stamp-alone 'not sealed'
world bt5; mf bt5; rm -f "$S/w/bt5/root/etc/weaver-appliance/stamp"
rc=$(rc_of check root bt5 check-manifest-alone "weaver-setup --check on a machine that holds the MANIFEST and no stamp.")
want "--check: a MANIFEST with no stamp is a damaged seal, refused as setup refuses it" check-manifest-alone 2 "$rc" \
    '^  /etc/weaver-appliance/stamp  \(missing, or not readable\)$'
lacks "  and is not read as a build target" check-manifest-alone 'not sealed'

# ---------------------------------------------------------------- W9: the second run against the survey file
world sr
rc=$(rc_of walk root sr paired-for-second-run "A whole pass, before the second run." < <(printf %s "$DISKS$PAIR"))
want "W9: a whole pass before the second run" paired-for-second-run 0 "$rc" '== Done =='
# the dates the records paired and made name, fixed, so the transcripts are the same on
# every day
sed -i 's/^since=.*/since=2027-01-05/' "$S/w/sr/root/var/lib/weaver-setup/paired" "$S/w/sr/root/var/lib/weaver-setup/made"
touch "$S/w/sr/keep-manifest"; cp -p "$S/w/sr/root/etc/weaver/survey.json" "$S/w/sr/survey.before"
rc=$(rc_of walk ask sr second-run-same "SECOND_RUN=ask on a machine the walk paired: the machine is as its survey file says." < <(printf '\n'))
want "W9: the second run compares the machine with its survey file, and says it is the same" second-run-same 0 "$rc" \
    '^This machine is as its survey file, /etc/weaver/survey\.json, says\.$'
echo 34359738368 >"$S/w/sr/memory"; echo $((200 * GIB)) >"$S/w/sr/disks/sdc/avail"; echo renamed >"$S/w/sr/disks/sdc/label"
rc=$(rc_of walk ask sr second-run-differs "The same machine with less memory and the models drive's label changed. Its free space changed too, which is never compared." < <(printf '\n'))
want "W9: where the machine differs from its survey file, the second run says so and names what differs, never the free space" second-run-differs 0 "$rc" \
    '^This machine differs from its survey file, /etc/weaver/survey\.json, in these: the memory, the models drive.s label\.$' \
    '^Weaver Web holds the survey sent at the pairing\. This version of setup neither writes the file again nor sends it\.$'
echo 68719476736 >"$S/w/sr/memory"; mv "$S/w/sr/mounts" "$S/w/sr/mounts.aside"; grep -v '/mnt/weaver/models' "$S/w/sr/mounts.aside" >"$S/w/sr/mounts"
rc=$(rc_of walk ask sr second-run-unmounted "The models drive is not mounted now, and its label was changed before." < <(printf '\n'))
want "W9: a drive not mounted now is named as such" second-run-unmounted 0 "$rc" '^This machine differs from its survey file, /etc/weaver/survey\.json, in one thing: whether the models drive is mounted\.$'
mv "$S/w/sr/mounts.aside" "$S/w/sr/mounts"
cmp -s "$S/w/sr/survey.before" "$S/w/sr/root/etc/weaver/survey.json" \
    && [ "$(stat -c %Y "$S/w/sr/survey.before")" = "$(stat -c %Y "$S/w/sr/root/etc/weaver/survey.json")" ] \
    && [ "$(grep -c '^chown 0:0 -- .*/\.survey\.json\.' "$S/w/sr/calls")" = 1 ] && [ "$(grep -c '^as nobody: weaver-survey ' "$S/w/sr/calls")" = 4 ] \
    && ok "W9: the second run surveys again, and never writes the survey file again" || bad "W9: the second run wrote the survey file again"
[ "$(grep -c '^dialed ' "$S/w/sr/calls")" = 1 ] && ok "  and it sends nothing to Weaver Web" || bad "the second run dialed Weaver Web"
sed 's/"bytes": 68719476736$/"bytes": NaN/' "$S/w/sr/survey.before" >"$S/w/sr/survey-print"
grep -q '"bytes": NaN' "$S/w/sr/survey-print" || bad "the NaN case's report was not made"
rc=$(rc_of walk ask sr second-run-nan "The survey prints NaN for the memory." < <(printf '\n'))
want "W9: a report holding NaN is refused, not compared" second-run-nan 0 "$rc" '^The survey of this machine does not finish now, so it cannot be compared with /etc/weaver/survey\.json\.$'
printf '{"format": "weaver-survey/2", "stage": "pairing", "drives": 1}' >"$S/w/sr/survey-print"
rc=$(rc_of walk ask sr second-run-drives-number "The survey prints its drives as a number." < <(printf '\n'))
want "W9: a report the reader cannot read is said so" second-run-drives-number 0 "$rc" '^The survey of this machine does not finish now, so it cannot be compared'
lacks "  and the reader's errors never reach the console" second-run-drives-number 'Traceback|read-lines'
! grep -q 'Traceback' "$S/w/sr/root/var/lib/weaver-setup/survey.log" && grep -q '^read-lines: fault in report' "$S/w/sr/root/var/lib/weaver-setup/survey.log" \
    && ok "  and any error of the reader is a fault, named in the log" || bad "the reader printed a traceback, or no fault line, in survey.log"
rm -f "$S/w/sr/survey-print"
# A member no version of setup knows, the same in the file and the survey now, is no
# difference. One whose value differs is.
cp -p "$S/w/sr/root/etc/weaver/survey.json" "$S/w/sr/survey.aside"
python3 -I -c 'import json, sys; d = json.load(open(sys.argv[1])); d["later"] = 1; json.dump(d, open(sys.argv[2], "w"))' \
    "$S/w/sr/survey.aside" "$S/w/sr/root/etc/weaver/survey.json"
cp "$S/w/sr/root/etc/weaver/survey.json" "$S/w/sr/survey-print"
rc=$(rc_of walk ask sr second-run-unknown-same "The survey file and the survey now hold the same member this setup does not know." < <(printf '\n'))
want "W9: a member no version knows, the same on both sides, is no difference" second-run-unknown-same 0 "$rc" '^This machine is as its survey file, /etc/weaver/survey\.json, says\.$'
sed -i 's/"later": 1/"later": 2/' "$S/w/sr/survey-print"
rc=$(rc_of walk ask sr second-run-unknown-differs "The member this setup does not know has another value now." < <(printf '\n'))
want "W9: a member no version knows, with another value now, is a difference" second-run-unknown-differs 0 "$rc" '^This machine differs from its survey file, /etc/weaver/survey\.json, in '
# true where the file has 1: JSON's two kinds, which Python's == reads as equal.
sed -i 's/"later": 2/"later": true/' "$S/w/sr/survey-print"
rc=$(rc_of walk ask sr second-run-unknown-kind "The member this setup does not know is 1 in the file and true now." < <(printf '\n'))
want "W9: a member no version knows, 1 in the file and true now, is a difference" second-run-unknown-kind 0 "$rc" '^This machine differs from its survey file, /etc/weaver/survey\.json, in '
# 1.0 where the file has 1: a whole number and a fraction are two kinds.
sed -i 's/"later": true/"later": 1.0/' "$S/w/sr/survey-print"
rc=$(rc_of walk ask sr second-run-unknown-fraction "The member this setup does not know is 1 in the file and 1.0 now." < <(printf '\n'))
want "W9: a member no version knows, 1 in the file and 1.0 now, is a difference" second-run-unknown-fraction 0 "$rc" '^This machine differs from its survey file, /etc/weaver/survey\.json, in '
# Two fractions a float reads as one number.
sed -i 's/"later": 1\b/"later": 9007199254740992.0/' "$S/w/sr/root/etc/weaver/survey.json"
sed -i 's/"later": 1\.0/"later": 9007199254740993.0/' "$S/w/sr/survey-print"
grep -q '"later": 9007199254740992\.0' "$S/w/sr/root/etc/weaver/survey.json" && grep -q '"later": 9007199254740993\.0' "$S/w/sr/survey-print" \
    || bad "the two fractions' file and report were not made"
rc=$(rc_of walk ask sr second-run-unknown-precision "The member this setup does not know is a fraction that differs past a float's precision." < <(printf '\n'))
want "W9: two fractions that differ past a float's precision are a difference" second-run-unknown-precision 0 "$rc" '^This machine differs from its survey file, /etc/weaver/survey\.json, in '
rm -f "$S/w/sr/survey-print"; mv -f "$S/w/sr/survey.aside" "$S/w/sr/root/etc/weaver/survey.json"
cp -p "$S/w/sr/net" "$S/w/sr/net.aside"
sed -i 's#^addr 192\.0\.2\.10/24 dynamic$#addr 192.0.2.11/24 dynamic#' "$S/w/sr/net"
rc=$(rc_of walk ask sr second-run-address-gone "The management plane's address is gone from its card." < <(printf '\n'))
want "W9: a recorded address gone from its card is named as a difference in that plane's address" second-run-address-gone 0 "$rc" \
    '^The management plane.s address, 192\.0\.2\.10/24, is no longer on its card, enp1s0\.$' \
    '^This machine differs from its survey file, /etc/weaver/survey\.json, in one thing: the management plane.s address\.$' \
    '^The survey does not finish with the recorded addresses, so the rest of this machine was not compared\.$' \
    '^The card is as setup needs it\. The network is not as it was at the pairing, as said above\.$'
lacks "  and the second run does not say the network is as setup needs it" second-run-address-gone 'The network and the card are as setup needs them'
cp -p "$S/w/sr/net.aside" "$S/w/sr/net"; sed -i 's#^card enp1s0 52:54:00:aa:01:01 up$#card enp1s0 52:54:00:aa:01:01 down#' "$S/w/sr/net"
rc=$(rc_of walk ask sr second-run-card-down "The management plane's card is down." < <(printf '\n'))
want "W9: a recorded address on a card that is down is named" second-run-card-down 0 "$rc" '^The management plane.s card, enp1s0, is down\.$' \
    'in one thing: the management plane.s address\.$'
cp -p "$S/w/sr/net.aside" "$S/w/sr/net"; sed -i 's#^addr 192\.0\.2\.10/24 dynamic$#addr 192.0.2.10/16 dynamic#' "$S/w/sr/net"
rc=$(rc_of walk ask sr second-run-prefix "The management plane's address has another prefix length." < <(printf '\n'))
want "W9: a recorded address with another prefix length is named" second-run-prefix 0 "$rc" \
    '^The management plane.s address, 192\.0\.2\.10, has the prefix length 16 now, not 24\.$' 'in one thing: the management plane.s address\.$'
cp -p "$S/w/sr/net.aside" "$S/w/sr/net"; sed -i '/enp2s0/d; /198\.51\.100\.10/d' "$S/w/sr/net"
rc=$(rc_of walk ask sr second-run-card-gone "The data plane's card is gone." < <(printf '\n'))
want "W9: a recorded card that is gone is named" second-run-card-gone 0 "$rc" '^The data plane.s card, enp2s0, is gone from this machine\.$' \
    'in one thing: the data plane.s address\.$'
cp -p "$S/w/sr/net.aside" "$S/w/sr/net"

# ---------------------------------------------------------------- W6: the survey file stays whole
world sf
rc=$(rc_of walk root sf survey-file-first "A first run that writes the survey file, stopped at the pairing's first question." < <(printf %s "$DISKS"))
cp -p "$S/w/sf/root/etc/weaver/survey.json" "$S/w/sf/survey.before"; touch "$S/w/sf/survey-fails"
rc=$(rc_of walk root sf survey-file-kept "The walk again, the cards confirmed again, and now the survey fails." < <(printf %s "$NETY"))
want "W6: a survey that fails is refused" survey-file-kept 1 "$rc" '^The survey of this machine did not finish\.$' 'survey.log'
cmp -s "$S/w/sf/survey.before" "$S/w/sf/root/etc/weaver/survey.json" && [ -z "$(find "$S/w/sf/root/etc/weaver" -maxdepth 1 -name '.survey.json.*')" ] \
    && ok "  and the survey file stands as it was, with no file of its own left beside it" || bad "W6: a failed survey changed the survey file or left a file beside it"
world sl; printf 'left by a dropped session\n' >"$S/w/sl/root/etc/weaver/.survey.json.Ab12Cd"
rc=$(rc_of walk root sl survey-leftover "A dropped session left the survey's file of its own beside the survey file." < <(printf %s "$DISKS"))
[ -s "$S/w/sl/root/etc/weaver/survey.json" ] && [ -z "$(find "$S/w/sl/root/etc/weaver" -maxdepth 1 -name '.survey.json.*')" ] \
    && ok "W6: a file a dropped survey left beside the survey file is removed" || bad "W6: a dropped survey's file stands beside the survey file"

# ---------------------------------------------------------------- the console's address lines
# issue WORLD CASE DESC ACTION [CARD]: address-issue as NetworkManager's dispatcher calls it,
# or as its unit does at boot, with the card "-". The issue file it leaves, or "(no file)",
# is the case's transcript.
issue() {
    local w=$S/w/$1 f=$T/$2.txt
    env -i PATH="$P" WALK_ROOT="$w/root" WALK_WORLD="$w" bash "$ROOT/walk/address-issue" "${5:-enp1s0}" "$4" >/dev/null 2>&1
    { printf '## %s\n## %s\n\n' "$2" "$3"
      if [ -f "$w/root/run/issue.d/50-weaver-address.issue" ]; then cat "$w/root/run/issue.d/50-weaver-address.issue"; else echo "(no file)"; fi
    } >"$f"
}
world i1; issue i1 issue-two-cards "Two cards up, each with an address, before setup." up
block "Issue: each card that is up shows its addresses of global scope, and the way to set up" issue-two-cards '^## Two cards' \
    "This machine's network addresses:" '  enp1s0  192.0.2.10/24' '  enp1s0  2001:db8::10/64' '  enp2s0  198.51.100.10/24' \
    'Log in at this console as weaver, then type sudo weaver-setup.'
[ "$(stat -c %a "$S/w/i1/root/run/issue.d/50-weaver-address.issue")" = 644 ] && [ -z "$(ls -A "$S/w/i1/root/run/issue.d" | grep -v '^50-weaver-address.issue$')" ] \
    && grep -qx 'agetty --reload' "$S/w/i1/calls" \
    && ok "  the file is written whole, 0644, with no temporary file left, and agetty is asked to print it again" || bad "issue: the file's mode, a leftover, or agetty"
world i2; net i2 "card enp1s0 52:54:00:aa:01:01 up" 'addr fe80::10/64 scope=link' 'addr 2001:db8::7/64 tentative' "card enp2s0 52:54:00:aa:02:02 down" 'addr 198.51.100.10/24'
issue i2 issue-no-address "One card with a link-local and a tentative address, and one card down." dhcp4-change
block "Issue: with no address of global scope on a card that is up, it says weaver-setup sets one" issue-no-address '^## One card' \
    'No card has a network address yet.' "Log in here as weaver, then type sudo weaver-setup, which sets the cards' addresses."
world i3; net i3 "card enp1s0 52:54:00:aa:01:01 up" 'addr 192.0.2.10/24' 'addr 192.0.2.99/24 deprecated'
mkdir -p "$S/w/i3/root/var/lib/weaver-setup"; : >"$S/w/i3/root/var/lib/weaver-setup/paired"
issue i3 issue-paired "A paired machine, one card, with one address deprecated." up
block "Issue: on a paired machine it gives the login alone, and a deprecated address is left out" issue-paired '^## A paired' \
    "This machine's network addresses:" '  enp1s0  192.0.2.10/24' 'Log in at this console as weaver.'
world i4; issue i4 issue-other-action "NetworkManager's dispatcher calls it for another action." connectivity-change
want "Issue: another action writes nothing" issue-other-action 0 0 '^\(no file\)$'
! grep -q '^agetty' "$S/w/i4/calls" && ok "  and asks agetty for nothing" || bad "issue: agetty was asked on another action"
world i5; net i5 "card enp1s0 52:54:00:aa:01:01 down" "card enp2s0 52:54:00:aa:02:02 down"
issue i5 issue-boot "At boot, before NetworkManager starts, with no card up." boot -
block "Issue: at boot, with no card up, it says weaver-setup sets one" issue-boot '^## At boot' \
    'No card has a network address yet.' "Log in here as weaver, then type sudo weaver-setup, which sets the cards' addresses."
# The unit has bash run the script as installed, with the action boot, before NetworkManager
# and before getty-pre.target, which the consoles' gettys are ordered after, and is wanted at
# boot. No test of the kit can see the SELinux label that makes bash needed (the appliance's
# part I8): these lines hold the measured fix's words.
u=$ROOT/walk/weaver-address-issue.service
[ "$(grep -c '^ExecStart=' "$u")" = 1 ] && grep -qx 'ExecStart=/usr/bin/bash /etc/NetworkManager/dispatcher.d/50-weaver-address - boot' "$u" \
    && grep -qx 'Type=oneshot' "$u" && grep -qx 'WantedBy=multi-user.target' "$u" && grep -qx 'Wants=getty-pre.target' "$u" \
    && grep '^Before=' "$u" | tr ' =' '\n\n' | grep -qx NetworkManager.service && grep '^Before=' "$u" | tr ' =' '\n\n' | grep -qx getty-pre.target \
    && ok "Issue: its unit has bash run the installed script once at boot with the action boot, before NetworkManager and getty-pre.target, which it wants" \
    || { bad "Issue: the unit's lines"; sed 's/^/      | /' "$u"; }
# The tmpfiles line makes /run/issue.d with the policy's label, which the console on the
# display needs to read the lines (the appliance's part I8, measured): its one line, as measured.
t=$ROOT/walk/weaver-address-issue-tmpfiles.conf
[ "$(grep -vE '^[[:space:]]*(#|$)' "$t")" = 'd /run/issue.d 0755 root root -' ] \
    && ok "Issue: the tmpfiles line makes /run/issue.d, root's, 0755, and nothing else" || { bad "Issue: the tmpfiles line"; sed 's/^/      | /' "$t"; }

# ---------------------------------------------------------------- the words
mapfile -t TX < <(tx_stat | LC_ALL=C comm -13 "$S/tx-before" - | cut -d/ -f1 | LC_ALL=C sort -u | sed "s|^|$T/|")
# Rule 2: the walk never says these. Read over every transcript and every file of the walk.
# One line is exempt: read-lines.py's ID_MEMBER, the name of a member on the wire, which
# nothing the walk prints shows.
hits=$(grep -rniE 'carry|build box|developer|tuple|stack record' "${TX[@]}" "$ROOT/walk" | grep -vE '/walk/read-lines\.py:[0-9]+:ID_MEMBER = "tuple"  # the wire.s member name$' | head)
[ -z "$hits" ] && ok "no printed or shipped text says carry, build box, developer, tuple or stack record" || { bad "forbidden words:"; sed 's/^/      | /' <<<"$hits"; }
# The person reads "set up", never lay, laid or laying. The ## lines are the cases' notes.
laid=$(grep -hvE '^##' "${TX[@]}" | grep -inwE 'lay|laid|laying' | head)
[ -z "$laid" ] && ok "no printed sentence says lay, laid or laying" || { bad "lay, laid or laying printed:"; sed 's/^/      | /' <<<"$laid"; }
# Every printed sentence ends at a full stop, a question or a colon: no semicolon. One line
# is not the walk's own: the link's last line, shown as admin-con wrote it, with its time.
semi=$(grep -hvE '^##|^  [0-9T:.-]+Z +[A-Z]+ weaver_web::link::client: first \(admin\): ' "${TX[@]}" | grep -F ';' | head)
[ -z "$semi" ] && ok "no printed line holds a semicolon" || { bad "a printed line holds a semicolon:"; sed 's/^/      | /' <<<"$semi"; }
# The names of Weaver Web's pages and buttons stand once each, in the walk's one list, so
# one edit follows a page that is renamed. Every other line takes a name from the list: no
# line holds one of two words or more, or tells the person to press or open a name typed
# in place. No printed line says Confirm, which no page of the Workbench shows.
walk=$ROOT/walk/weaver-setup; twice=
while IFS= read -r name; do
    [ "$(grep -cF -- "$name" "$walk")" = 1 ] || twice+="$name; "
done < <(sed -nE 's/^PAGE_[A-Z]+="([^$"]* [^$"]*)"$/\1/p' "$walk")
[ "$(grep -cE '^PAGE_[A-Z]+=' "$walk")" -ge 10 ] && [ -z "$twice" ] \
    && ok "the names of Weaver Web's pages stand in one place in the walk" || bad "a page's name stands elsewhere too, or the list is gone: $twice"
typed=$(grep -nE '^[^#]*(press|page|step|under|in) \\"[^$]' "$walk" | head)
[ -z "$typed" ] && ok "every page and button the walk names comes from the list" || { bad "a name typed in place:"; sed 's/^/      | /' <<<"$typed"; }
old=$(grep -hvE '^##' "${TX[@]}" | grep -E 'Confirm|New agent|awaiting final|Finalize|SSH session' | sort -u | head)
[ -z "$old" ] && ok "no printed line holds a name of the older pages" || { bad "a name of the older pages printed:"; sed 's/^/      | /' <<<"$old"; }
# page-names.sh, over a checkout made here: all there is 0, one renamed is 1 and named, and
# a folder with no Workbench is 2.
pn=$S/web/src/surfaces; mkdir -p "$pn/templates" "$pn/setup"
sed -nE '/^PAGE_AGENT/d; s/^PAGE_[A-Z]+="([^$"]*)"$/<b>\1<\/b>/p' "$walk" >"$pn/templates/workbench_pair.html"; : >"$pn/setup/workbench.rs"
bash "$ROOT/tests/page-names.sh" "$S/web" >"$S/names" 2>&1; rc=$?
sed -i 's/Build it/Make it/' "$pn/templates/workbench_pair.html"
said=$(bash "$ROOT/tests/page-names.sh" "$S/web" 2>&1); rc2=$?
bash "$ROOT/tests/page-names.sh" "$S/none" >/dev/null 2>&1; rc3=$?
[ "$rc $rc2 $rc3" = "0 1 2" ] && [ "$(grep '^missing' <<<"$said")" = 'missing  Build it (PAGE_BUILD)' ] \
    && ok "page-names.sh: a button renamed in Weaver Web is named" || bad "page-names.sh: exits $rc $rc2 $rc3: $said"
# No transcript holds a control character but the newline: no escape and no carriage
# return reaches the console, where it would move the cursor over earlier lines (point 3
# of the walk at the console, 2026-11-28).
ctl=$(LC_ALL=C grep -lP '[\x00-\x09\x0b-\x1f\x7f]' "${TX[@]}" | head)
[ -z "$ctl" ] && ok "no transcript holds a control character but the newline" || { bad "a transcript holds a control character:"; sed 's/^/      | /' <<<"$ctl"; }
nonascii=$(LC_ALL=C grep -rnP '[^\x00-\x7f]' "${TX[@]}" "$ROOT/walk" | head)
[ -z "$nonascii" ] && ok "every transcript and file of the walk is ASCII" || { bad "non-ASCII:"; sed 's/^/      | /' <<<"$nonascii"; }
long=$(grep -hvE '^##|^ {2}[0-9]|^ {2}(lo|enp)' "${TX[@]}" | grep -E '^[A-Z]' | awk '{ n = split($0, a, /[.?:] /); for (i = 1; i <= n; i++) if (split(a[i], w, " ") > 24) { print; break } }' | sort -u | head)
[ -z "$long" ] && ok "no printed sentence runs past 24 words" || { bad "long sentences:"; sed 's/^/      | /' <<<"$long"; }

# ---------------------------------------------------------------- the driver's anchor check
# perturb-walk.sh refuses a row whose text to change does not stand exactly once, by name,
# before any row runs: in a copy where one row's text stands twice, its check names that
# row and the count, and no row is run.
mkdir -p "$S/anchors" && cp -rp "$ROOT"/{walk,tests} "$S/anchors/"
printf '# %s\n' 'NET_LOOKS=5' >>"$S/anchors/walk/weaver-setup"
said=$(PERTURB_ANCHORS_ONLY=1 bash "$S/anchors/tests/perturb-walk.sh" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    the wait looks once: its text to change stands 2 times in walk/weaver-setup' <<<"$said" \
    && ! grep -qE '^(CAUGHT|MISSED|NOT RUN) ' <<<"$said"; then
    ok "perturb-walk.sh: a row whose text to change stands twice is refused by name, and no row runs"
else bad "perturb-walk.sh: a row standing twice: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# The same in an ordinary run of that row, which refuses before it, so no row runs: a run
# past the bound would be the row running.
said=$(timeout 120 bash "$S/anchors/tests/perturb-walk.sh" "the wait looks once" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    the wait looks once: its text to change stands 2 times in walk/weaver-setup' <<<"$said" \
    && ! grep -qE '^(CAUGHT|MISSED|NOT RUN) ' <<<"$said"; then
    ok "perturb-walk.sh: an ordinary run of a row whose text stands twice refuses before any row runs"
else bad "perturb-walk.sh: an ordinary run of a stale row: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# A NAME no row has is refused, never read as zero rows checked.
said=$(PERTURB_ANCHORS_ONLY=1 bash "$S/anchors/tests/perturb-walk.sh" "no such row" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qxF 'STALE    no such row: no row has that name' <<<"$said"; then
    ok "perturb-walk.sh: a row name no row has is refused by name"
else bad "perturb-walk.sh: a row name no row has: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
# A row the cap ends is its own outcome, not judged, apart from the misses, and the run
# still fails. In a copy whose suite is a stand-in and whose cap is one second, a row whose
# suite runs past the cap is not judged, and one whose suite ends on its own is missed.
mkdir -p "$S/cap" && cp -rp "$ROOT"/{walk,tests} "$S/cap/"
sed -i 's/^CAP=.*/CAP=1/' "$S/cap/tests/perturb-walk.sh"
echo 'sleep 30' >"$S/cap/tests/test-walk.sh"
said=$(timeout 120 bash "$S/cap/tests/perturb-walk.sh" "the lock holds nothing" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qE '^NOT JUDGED   the lock holds nothing \(the cap of 1 s ended it; its output kept in ' <<<"$said" \
    && grep -qxF '== 1 run, 0 missed or not run, 1 not judged' <<<"$said" && ! grep -qE '^(CAUGHT|MISSED) ' <<<"$said"; then
    ok "perturb-walk.sh: a row the cap ends is not judged, apart from the misses, and the run fails"
else bad "perturb-walk.sh: a row the cap ends: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi
: >"$S/cap/tests/test-walk.sh"
said=$(timeout 120 bash "$S/cap/tests/perturb-walk.sh" "the lock holds nothing" 2>&1); rc=$?
if [ "$rc" = 1 ] && grep -qE '^MISSED   the lock holds nothing \(exit 0' <<<"$said" && grep -qxF '== 1 run, 1 missed or not run, 0 not judged' <<<"$said"; then
    ok "perturb-walk.sh: a row whose suite ends on its own without the catch is missed"
else bad "perturb-walk.sh: a row that is missed: exit $rc"; sed 's/^/      | /' <<<"$said" | head -5; fi

# ---------------------------------------------------------------- the driver's rows side by side
# The driver in a copy, with a table of its own and a stand-in suite. Row N changes its own
# line of walk/stand, which is how the stand-in knows its row, and then does what log/plan
# says for that row. What the stand-ins saw is in log/.
SD=$S/side SL=$S/side/log
mkdir -p "$SD/tests" "$SD/walk" "$SD/make"
unset JOBS
# side ROWS [CAP [BESIDE]]: the copy's driver with ROWS rows, and its caps where they are given.
side() {
    local i
    rm -rf -- "$SL" "$SD/runs"; mkdir -p "$SL/running"; : >"$SD/walk/stand"
    { sed '/^P=(/,$d' "$ROOT/tests/perturb-walk.sh"
      echo 'P=('
      for ((i = 1; i <= $1; i++)); do
          echo "row $i" >>"$SD/walk/stand"
          printf ' "row %s@@walk/stand@@row %s@@ran %s@@want %s."\n' "$i" "$i" "$i" "$i"
      done
      echo ')'
      sed -n '/^# \*\*Every row/,$p' "$ROOT/tests/perturb-walk.sh"; } >"$SD/tests/perturb-walk.sh"
    [ -z "${2:-}" ] || sed -i "s/^CAP=.*/CAP=$2/" "$SD/tests/perturb-walk.sh"
    [ -z "${3:-}" ] || sed -i "s/^CAP_BESIDE=.*/CAP_BESIDE=$3/" "$SD/tests/perturb-walk.sh"
}
cat >"$SD/tests/test-walk.sh" <<'EOF'
H=$(dirname -- "$(realpath -e -- "$0")"); L=$H/../../../log
n=$(sed -n 's/^ran //p' "$H/../walk/stand")
now() { ls "$L/running" | wc -l; }
caught() { echo "FAIL  want $n."; echo "== 3 checks, 1 wrong"; exit 1; }
# await FILE: until FILE stands, ten seconds at the most
await() { local i; for ((i = 0; i < 100; i++)); do [ ! -e "$1" ] || return 0; sleep 0.1; done; return 1; }
trap 'rm -f -- "$L/running/$n"; : >"$L/ended.$n"' EXIT
trap ': >"$L/asked.$n"; exit 143' TERM
echo "${JOBS-unset}" >>"$L/jobs"
echo "$n" >>"$L/ran"
: >"$L/running/$n"
now >>"$L/seen"
. "$L/plan"
EOF
# side_run [VAR=VALUE]: the copy's driver, its lines in said and its status in rc, the
# random name of a kept output taken out.
side_run() { said=$(env "$@" timeout 120 bash "$SD/tests/perturb-walk.sh" 2>&1); rc=$?; said=$(sed 's/kept in [^)]*)/kept in X)/' <<<"$said"); }

# Five rows, three at once: the first ends last of the first three, the second is missed.
side 5
cat >"$SL/plan" <<'EOF'
[ "$(now)" -lt 3 ] || : >"$L/full"
await "$L/full"
now >>"$L/seen"
case $n in
    1) await "$L/ended.2" && await "$L/ended.3" || exit 0; caught ;;
    2) sleep 0.3; echo "FAIL  the text of row 2"; echo "== 3 checks, 1 wrong"; exit 1 ;;
    *) sleep 0.5; caught ;;
esac
EOF
side_run JOBS=3
want='CAUGHT   row 1: FAIL  want 1.
MISSED   row 2 (exit 1; its output kept in X)
         FAIL  the text of row 2
         == 3 checks, 1 wrong
CAUGHT   row 3: FAIL  want 3.
CAUGHT   row 4: FAIL  want 4.
CAUGHT   row 5: FAIL  want 5.
== 5 run, 1 missed or not run, 0 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] \
    && ok "perturb-walk.sh: side by side, the lines come in the rows' order, a missed row's text under its own" \
    || { bad "perturb-walk.sh: rows side by side: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }
[ "$(sort -n "$SL/seen" | tail -n 1)" = 3 ] \
    && ok "perturb-walk.sh: JOBS=3 runs three rows at once and never more" \
    || bad "perturb-walk.sh: JOBS=3: rows seen at once: $(tr '\n' ' ' <"$SL/seen")"
[ "$(sort -u "$SL/jobs")" = unset ] \
    && ok "perturb-walk.sh: a row's suite is not given JOBS" \
    || bad "perturb-walk.sh: a row's suite was given JOBS: $(sort -u "$SL/jobs" | tr '\n' ' ')"

# The caps, two at once: 6 seconds beside others and 2 alone. Row 1 takes 3 and is not
# ended. Row 2 is ended the first time only and passes where it then runs alone, after row
# 3, which is still running when the cap ends row 2. Row 4 is ended both times, and its line
# names the cap it met last.
side 4 2 6
cat >"$SL/plan" <<'EOF'
case $n in
    1) sleep 3 ;;
    2) if [ ! -e "$L/first" ]; then echo "$$" >"$L/first"; sleep 60; fi
       [ "$(now)" = 1 ] && [ -e "$L/ended.3" ] || exit 0 ;;
    3) await "$L/first"; for i in {1..100}; do kill -0 "$(<"$L/first")" 2>/dev/null || break; sleep 0.1; done; sleep 0.5 ;;
    4) sleep 60 ;;
esac
caught
EOF
side_run JOBS=2
alone='[run again alone: the cap ended it beside other rows]'
want="CAUGHT   row 1: FAIL  want 1.
CAUGHT   row 2: FAIL  want 2. $alone
CAUGHT   row 3: FAIL  want 3.
NOT JUDGED   row 4 (the cap of 2 s ended it; its output kept in X) $alone
== 4 run, 0 missed or not run, 1 not judged"
[ "$rc" = 1 ] && [ "$said" = "$want" ] \
    && ok "perturb-walk.sh: a row the cap ends beside others runs again alone, after them, and that verdict counts, and beside others the cap is the longer one" \
    || { bad "perturb-walk.sh: a capped row run again: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }
# One row at a time, the cap's verdict stands and the row runs once.
side 2 2
echo '[ "$n" = 1 ] || sleep 60; caught' >"$SL/plan"
side_run JOBS=1
want='CAUGHT   row 1: FAIL  want 1.
NOT JUDGED   row 2 (the cap of 2 s ended it; its output kept in X)
== 2 run, 0 missed or not run, 1 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] && [ "$(tr '\n' ' ' <"$SL/ran")" = '1 2 ' ] \
    && ok "perturb-walk.sh: with JOBS=1 a row the cap ends is not run again" \
    || { bad "perturb-walk.sh: a capped row at JOBS=1: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }

# A row that plants nothing wants a suite that passes, and one that fails there is missed,
# whatever it says.
side 2
sed -i 's/@@want [12]\."$/@@-"/' "$SD/tests/perturb-walk.sh"
echo '[ "$n" = 1 ] && exit 0; echo "FAIL  - of row 2"; echo "== 3 checks, 1 wrong"; exit 1' >"$SL/plan"
side_run JOBS=1
want='SOUND    row 1: the suite passes in a copy
MISSED   row 2 (exit 1; its output kept in X)
         FAIL  - of row 2
         == 3 checks, 1 wrong
== 2 run, 1 missed or not run, 0 not judged'
[ "$rc" = 1 ] && [ "$said" = "$want" ] \
    && ok "perturb-walk.sh: a row that plants nothing passes with its suite, and is missed where that fails" \
    || { bad "perturb-walk.sh: a row that plants nothing: exit $rc"; sed 's/^/      | /' <<<"$said" | head -12; }

# A JOBS that is no whole number from 1 to 16 is refused by name, and no row runs.
side 2
echo caught >"$SL/plan"
wrong=
for v in 0 17 x '' 01 -1 '2 '; do
    said=$(JOBS=$v timeout 30 bash "$SD/tests/perturb-walk.sh" 2>&1); rc=$?
    [ "$rc" = 2 ] && [ "$said" = "REFUSED  JOBS is '$v', and it takes a whole number from 1 to 16, so no row runs" ] \
        && [ ! -e "$SL/ran" ] || wrong+=" '$v'(exit $rc)"
done
side_run JOBS=16
[ "$rc" = 0 ] || wrong+=" 16(exit $rc)"
[ -z "$wrong" ] && ok "perturb-walk.sh: a JOBS outside 1 to 16 is refused by name before any row runs" \
    || bad "perturb-walk.sh: JOBS read wrongly:$wrong"

# A driver that is ended takes its rows with it. Each stand-in starts two children, one in
# a session of its own, and where log/deaf stands row 1 one that heeds no termination.
cat >"$SD/hold" <<'EOF'
sleep 60 & echo "$!" >>"$L/pids"
setsid sleep 61 & echo "$!" >>"$L/pids"
[ "$n" != 1 ] || [ ! -e "$L/deaf" ] || { bash -c 'trap "" TERM; exec sleep 62' & echo "$!" >>"$L/pids"; sleep 0.3; }
echo "$$" >>"$L/pids"
: >"$L/up.$n"
wait
EOF
# side_left: what the rows left, processes and folders, after the driver ended
side_left() {
    local p st left=
    while read -r p; do
        read -r st 2>/dev/null <"/proc/$p/stat" || continue
        st=${st##*) }; [ "${st%% *}" = Z ] || { left+=" process $p"; kill -KILL "$p" 2>/dev/null; }
    done <"$SL/pids"
    [ -z "$(ls -A "$SD/runs")" ] || left+=" $(ls -A "$SD/runs" | tr '\n' ' ')"
    printf '%s' "$left"
}
# side_end NAME SIGNAL TARGET STATUS: three rows of four run, then SIGNAL goes to the
# driver, to its group where TARGET is -, as a terminal sends it.
side_end() {
    local d i left
    side 4
    cp "$SD/hold" "$SL/plan"
    [ "$2" != TERM ] || : >"$SL/deaf"
    set -m
    JOBS=3 bash "$SD/tests/perturb-walk.sh" >"$SL/said" 2>&1 &
    d=$!
    set +m
    for ((i = 0; i < 200; i++)); do [ -e "$SL/up.1" ] && [ -e "$SL/up.2" ] && [ -e "$SL/up.3" ] && break; sleep 0.1; done
    kill -s "$2" -- "$3$d"
    for ((i = 0; i < 300; i++)); do kill -0 "$d" 2>/dev/null || break; sleep 0.1; done
    kill -KILL "$d" 2>/dev/null
    wait "$d"; rc=$?
    left=$(side_left)
    [ "$rc" = "$4" ] && [ -z "$left" ] && [ -e "$SL/asked.1" ] && [ -e "$SL/asked.2" ] && [ -e "$SL/asked.3" ] && [ ! -e "$SL/up.4" ] \
        && ok "perturb-walk.sh: $1 ends every row that runs, leaving no process and no copy" \
        || { bad "perturb-walk.sh: $1: exit $rc, left:$left, rows asked to end: $(cd "$SL" && echo asked.*)"; head -n 5 "$SL/said" | sed 's/^/      | /'; }
}
side_end "a termination" TERM '' 143
side_end "a terminal's interrupt" INT - 130
# The same where the reader of the lines has gone: the first line cannot be printed.
side 3
{ echo 'if [ "$n" = 1 ]; then await "$L/up.2"; await "$L/go"; caught; fi'; cat "$SD/hold"; } >"$SL/plan"
JOBS=2 timeout 60 bash "$SD/tests/perturb-walk.sh" 2>/dev/null | { for ((i = 0; i < 200; i++)); do [ -e "$SL/up.2" ] && break; sleep 0.1; done; exec <&-; : >"$SL/go"; }
rc=${PIPESTATUS[0]}
left=$(side_left)
[ "$rc" = 141 ] && [ -z "$left" ] \
    && ok "perturb-walk.sh: a closed output ends every row that runs, leaving no process and no copy" \
    || bad "perturb-walk.sh: a closed output: exit $rc, left:$left"

# ---------------------------------------------------------------- no wire tripped
[ -s "$S/guard.log" ] && { bad "a call slipped past the stand-ins:"; sed 's/^/      | /' "$S/guard.log"; } || ok "no call slipped past the stand-ins"
[ "$(trips)" = "$TRIPS_BEFORE" ] && ok "the tripwire was not tripped" || bad "the tripwire was tripped"
# No transcript holds a shell's error line or this run's own folder, so a run's output is
# what an operator would see and the same on every run.
leaks=$(grep -lE ": line [0-9]+: " "${TX[@]}"; grep -lF -- "$S" "${TX[@]}")
[ -z "$leaks" ] && ok "no transcript holds a shell error line or the run's own folder" \
    || { bad "transcripts hold a shell error line or the run's folder:"; sort -u <<<"$leaks" | sed 's/^/      | /'; }
# The one date a transcript shows is the one these worlds' records are given, never the
# day of the run, which would make the comparison below fail from the next day on.
days=$(grep -oE '20[0-9]{2}-[0-9]{2}-[0-9]{2}' "${TX[@]}" | grep -v ':2027-01-05$' | sort -u)
[ -z "$days" ] && ok "no transcript shows the day of the run" || { bad "transcripts show the day of the run:"; sed 's/^/      | /' <<<"$days"; }
# ---------------------------------------------------------------- the transcripts as committed
# same_transcripts A B OUT: 0 where folders A and B hold the same files with the same text.
same_transcripts() { diff -r -- "$1" "$2" >"$3" 2>&1; }
# The comparison's own check, in every run: two folders of this run's transcripts, one
# with a line added to one file, differ, and the same folder twice does not.
mkdir -p "$S/tx-one" && cp -- "${TX[@]:0:3}" "$S/tx-one/" && cp -r -- "$S/tx-one" "$S/tx-two" \
    && f=$(ls "$S/tx-two" | head -n 1) && echo "one line more" >>"$S/tx-two/$f"
if ! same_transcripts "$S/tx-two" "$S/tx-one" "$S/tx-two.diff" && grep -q '^< one line more$' "$S/tx-two.diff" \
    && same_transcripts "$S/tx-one" "$S/tx-one" "$S/tx-one.diff"; then
    ok "the transcripts' comparison fails on a transcript one line longer, and passes the same folder"
else bad "the transcripts' comparison reads a changed transcript as the same"; fi
if [ -z "$T_GIVEN" ] && [ -d "$ROOT/transcripts" ]; then
    if same_transcripts "$T" "$ROOT/transcripts" "$S/tx.diff"; then
        ok "this run's transcripts are the committed ones, deploy/appliance/transcripts, file for file"
    else bad "this run's transcripts differ from deploy/appliance/transcripts:"; head -n 20 "$S/tx.diff" | sed 's/^/      | /'; fi
fi
echo "== $N checks, $FAILS wrong; transcripts: ${#TX[@]} files"
[ "$FAILS" = 0 ]
